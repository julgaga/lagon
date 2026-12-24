//! Relais de Lagon : identifiants, amis et messages. Il n'ecoute que sur la
//! machine ; c'est Tailscale Funnel qui le rend joignable.

mod base;
mod corps;
mod limites;

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use axum::{
    extract::{DefaultBodyLimit, FromRequestParts, Path, Query, State},
    http::{request::Parts, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use base::Base;
use limites::Limites;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::watch;

/// Duree d'une attente de nouvelles, puis delai avant d'etre vu hors ligne.
const ATTENTE: Duration = Duration::from_secs(25);
const ABSENCE: Duration = Duration::from_secs(45);

pub struct Erreur(StatusCode, String);

impl Erreur {
    pub fn new(code: StatusCode, texte: &str) -> Self {
        Self(code, texte.into())
    }
}
impl From<rusqlite::Error> for Erreur {
    fn from(e: rusqlite::Error) -> Self {
        eprintln!("base : {e}");
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "Le serveur de Lagon a eu un souci")
    }
}
impl IntoResponse for Erreur {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}
type Reponse = Result<Json<Value>, Erreur>;

fn refus(texte: &str) -> Erreur {
    Erreur::new(StatusCode::BAD_REQUEST, texte)
}

struct Relais {
    base: Mutex<Base>,
    limites: Mutex<Limites>,
    /// Numero de version de ce que chacun voit ; il change a chaque nouveaute.
    versions: Mutex<HashMap<String, watch::Sender<u64>>>,
    presents: Mutex<HashMap<String, Instant>>,
    depart: u64,
}
type Etat = Arc<Relais>;

fn verrou<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Relais {
    fn suivre(&self, id: &str) -> watch::Receiver<u64> {
        // L'heure de depart : apres un redemarrage, chacun relit tout une fois.
        verrou(&self.versions).entry(id.into()).or_insert_with(|| watch::channel(self.depart).0).subscribe()
    }

    fn prevenir(&self, id: &str) {
        if let Some(v) = verrou(&self.versions).get(id) {
            v.send_modify(|n| *n += 1);
        }
    }

    fn prevenir_amis(&self, id: &str) -> Result<(), Erreur> {
        let amis = verrou(&self.base).amis(id)?;
        for ami in amis {
            self.prevenir(&ami);
        }
        Ok(())
    }

    fn present(&self, id: &str) -> Result<(), Erreur> {
        if verrou(&self.presents).insert(id.into(), Instant::now()).is_none() {
            self.prevenir_amis(id)?;
        }
        Ok(())
    }

    fn limiter(&self, action: &str, qui: &str, max: usize, duree: u64) -> Result<(), Erreur> {
        if verrou(&self.limites).passe(&format!("{action} {qui}"), max, Duration::from_secs(duree)) {
            return Ok(());
        }
        Err(Erreur::new(StatusCode::TOO_MANY_REQUESTS, "Doucement ! Réessaie dans un petit moment"))
    }

    /// Oublie les absents et previent leurs amis.
    fn balayer(&self) {
        let partis: Vec<String> = {
            let mut presents = verrou(&self.presents);
            let partis: Vec<_> = presents.iter().filter(|(_, vu)| vu.elapsed() > ABSENCE).map(|(id, _)| id.clone()).collect();
            partis.iter().for_each(|id| { presents.remove(id); });
            partis
        };
        for id in partis {
            let _ = self.prevenir_amis(&id);
        }
        verrou(&self.versions).retain(|_, v| v.receiver_count() > 0 || *v.borrow() != self.depart);
        verrou(&self.limites).balayer();
    }
}

/// Utilisateur reconnu par `Authorization: Bearer ID.secret`.
struct Moi(String);

impl FromRequestParts<Etat> for Moi {
    type Rejection = Erreur;
    async fn from_request_parts(parts: &mut Parts, etat: &Etat) -> Result<Self, Erreur> {
        let inconnu = || Erreur::new(StatusCode::UNAUTHORIZED, "ID_INCONNU");
        let jeton = parts.headers.get("authorization").and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer "));
        let (id, secret) = jeton.and_then(|j| j.split_once('.')).ok_or_else(inconnu)?;
        if !verrou(&etat.base).reconnait(id, secret)? {
            return Err(inconnu());
        }
        etat.limiter("tout", id, 240, 60)?;
        Ok(Moi(id.into()))
    }
}

async fn inscription(State(etat): State<Etat>, entetes: HeaderMap) -> Reponse {
    // Le dernier element est ajoute par Tailscale, les autres sont declaratifs.
    let origine = entetes.get("x-forwarded-for").and_then(|v| v.to_str().ok()).and_then(|v| v.rsplit(',').next()).unwrap_or("local");
    etat.limiter("inscription", origine.trim(), 10, 3600)?;
    etat.limiter("inscription", "", 300, 86400)?;
    let (id, secret) = verrou(&etat.base).inscrire()?;
    Ok(Json(json!({ "id": id, "secret": secret })))
}

#[derive(Deserialize)]
struct Depuis {
    #[serde(default)]
    rev: u64,
    /// Dernier message recu ; absent au premier appel.
    after: Option<i64>,
}

async fn nouvelles(State(etat): State<Etat>, Moi(id): Moi, Query(q): Query<Depuis>) -> Reponse {
    let mut suivi = etat.suivre(&id);
    etat.present(&id)?;
    if q.rev != 0 && *suivi.borrow_and_update() == q.rev {
        let _ = tokio::time::timeout(ATTENTE, suivi.changed()).await;
        etat.present(&id)?;
    }
    // Lu avant la base : une nouveaute arrivee entre les deux sera renvoyee.
    let rev = *suivi.borrow_and_update();
    let presents: Vec<String> = verrou(&etat.presents).keys().cloned().collect();
    let mut vue = verrou(&etat.base).vue(&id, &presents, q.after)?;
    vue["rev"] = rev.into();
    Ok(Json(vue))
}

#[derive(Deserialize)]
struct Profil {
    name: String,
}

async fn profil(State(etat): State<Etat>, Moi(id): Moi, Json(p): Json<Profil>) -> Reponse {
    let nom = corps::ligne(&p.name, 24);
    if nom.is_empty() {
        return Err(refus("Il faut au moins une lettre"));
    }
    verrou(&etat.base).renommer(&id, &nom)?;
    etat.prevenir(&id);
    etat.prevenir_amis(&id)?;
    Ok(Json(json!({ "name": nom })))
}

async fn supprimer_compte(State(etat): State<Etat>, Moi(id): Moi) -> Reponse {
    let proches = verrou(&etat.base).supprimer(&id)?;
    verrou(&etat.presents).remove(&id);
    // Libere aussi sa propre attente.
    etat.prevenir(&id);
    for p in proches {
        etat.prevenir(&p);
    }
    Ok(Json(Value::Null))
}

#[derive(Deserialize)]
struct Cible {
    id: String,
}

async fn ajouter(State(etat): State<Etat>, Moi(id): Moi, Json(c): Json<Cible>) -> Reponse {
    etat.limiter("ajout", &id, 20, 600)?;
    let autre = base::identifiant(&c.id).ok_or_else(|| refus("Un ID fait 8 lettres et chiffres, comme 7KQ4-M2XD"))?;
    if autre == id {
        return Err(refus("C'est ton propre ID"));
    }
    let amis = verrou(&etat.base).demander(&id, &autre)?;
    etat.prevenir(&id);
    etat.prevenir(&autre);
    Ok(Json(json!({ "friends": amis })))
}

#[derive(Deserialize)]
struct Retrait {
    #[serde(default)]
    block: bool,
}

/// Refuse, annule, retire ou bloque.
async fn retirer(State(etat): State<Etat>, Moi(id): Moi, Path(autre): Path<String>, Query(r): Query<Retrait>) -> Reponse {
    let autre = base::identifiant(&autre).ok_or_else(|| refus("ID invalide"))?;
    verrou(&etat.base).retirer(&id, &autre, r.block)?;
    etat.prevenir(&id);
    etat.prevenir(&autre);
    Ok(Json(Value::Null))
}

#[derive(Deserialize)]
struct Historique {
    with: String,
    before: Option<i64>,
}

async fn historique(State(etat): State<Etat>, Moi(id): Moi, Query(h): Query<Historique>) -> Reponse {
    Ok(Json(verrou(&etat.base).historique(&id, &h.with, h.before.unwrap_or(i64::MAX))?))
}

#[derive(Deserialize)]
struct Envoi {
    to: String,
    kind: String,
    body: Value,
    /// Choisi par l'appli : renvoyer deux fois ne cree qu'un message.
    nonce: String,
}

async fn envoyer(State(etat): State<Etat>, Moi(id): Moi, Json(e): Json<Envoi>) -> Reponse {
    etat.limiter("message", &id, 20, 10)?;
    if e.nonce.is_empty() || e.nonce.len() > 40 {
        return Err(refus("Message invalide"));
    }
    let contenu = corps::nettoyer(&e.kind, &e.body).ok_or_else(|| refus("Ce message ne peut pas être envoyé"))?;
    let message = verrou(&etat.base).envoyer(&id, &e.to, &e.kind, &contenu, &e.nonce, maintenant())?;
    etat.prevenir(&id);
    etat.prevenir(&e.to);
    Ok(Json(message))
}

async fn lu(State(etat): State<Etat>, Moi(id): Moi, Json(c): Json<Cible>) -> Reponse {
    if verrou(&etat.base).lire(&id, &c.id)? {
        etat.prevenir(&id);
    }
    Ok(Json(Value::Null))
}

fn maintenant() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

#[tokio::main]
async fn main() {
    let dossier = PathBuf::from(std::env::var("LAGON_DONNEES").unwrap_or_else(|_| "donnees".into()));
    let port: u16 = std::env::var("LAGON_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8752);
    std::fs::create_dir_all(&dossier).expect("dossier des donnees");
    let etat = Arc::new(Relais {
        base: Mutex::new(Base::ouvrir(&dossier.join("lagon.db")).expect("base de donnees")),
        limites: Mutex::default(),
        versions: Mutex::default(),
        presents: Mutex::default(),
        depart: maintenant() as u64,
    });
    let menage = etat.clone();
    tokio::spawn(async move {
        let mut tour = 0u64;
        loop {
            menage.balayer();
            // Une copie de secours toutes les 12 heures.
            if tour % 2880 == 0 {
                if let Err(e) = verrou(&menage.base).copier(&dossier.join("lagon-secours.db")) {
                    eprintln!("copie de secours : {e}");
                }
            }
            tour += 1;
            tokio::time::sleep(Duration::from_secs(15)).await;
        }
    });
    let routes = Router::new()
        .route("/register", post(inscription))
        .route("/sync", get(nouvelles))
        .route("/me", post(profil).delete(supprimer_compte))
        .route("/friends", post(ajouter))
        .route("/friends/{id}", axum::routing::delete(retirer))
        .route("/messages", get(historique).post(envoyer))
        .route("/read", post(lu))
        .layer(DefaultBodyLimit::max(32 * 1024))
        .with_state(etat);
    let app = Router::new().nest("/lagon", routes.clone()).merge(routes);
    let ecoute = tokio::net::TcpListener::bind(("127.0.0.1", port)).await.expect("port deja pris");
    println!("relais sur 127.0.0.1:{port}");
    axum::serve(ecoute, app).await.expect("serveur");
}
