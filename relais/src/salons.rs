//! Ecoute a plusieurs : qui est dans quel salon, et ou en est la musique.
//! Rien n'est ecrit sur le disque ; un salon vide disparait.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::Erreur;

const PLACES: usize = 8;
const VALIDITE: Duration = Duration::from_secs(600);

#[derive(Deserialize)]
pub struct Annonce {
    /// Dernier etat connu de l'appli.
    seq: u64,
    uri: String,
    playing: bool,
    position: f64,
    /// Heure du relais a laquelle `position` etait vraie.
    at: i64,
    /// La file d'attente est chez moi : je mene la musique.
    lead: bool,
    /// Geste de l'utilisateur, prioritaire sur un simple enchainement.
    forced: bool,
}

struct Etat {
    uri: String,
    joue: bool,
    position: f64,
    a: i64,
    par: String,
}

struct Invite {
    qui: String,
    par: String,
    depuis: Instant,
}

struct Salon {
    membres: Vec<String>,
    invites: Vec<Invite>,
    meneur: String,
    seq: u64,
    etat: Option<Etat>,
    /// « Suivant » ou « precedent » demande a celui qui mene.
    demande: (u64, String),
}

impl Salon {
    fn tous(&self) -> Vec<String> {
        self.membres.iter().chain(self.invites.iter().map(|i| &i.qui)).cloned().collect()
    }
}

/// Les methodes rendent les personnes a prevenir.
#[derive(Default)]
pub struct Salons(HashMap<String, Salon>);
type Prevenir = Vec<String>;

fn refus<T>(texte: &str) -> Result<T, Erreur> {
    Err(Erreur::new(StatusCode::CONFLICT, texte))
}

impl Salons {
    fn de(&self, id: &str) -> Option<String> {
        self.0.iter().find(|(_, s)| s.membres.iter().any(|m| m == id)).map(|(k, _)| k.clone())
    }

    fn le_mien(&mut self, id: &str) -> Result<&mut Salon, Erreur> {
        match self.0.values_mut().find(|s| s.membres.iter().any(|m| m == id)) {
            Some(s) => Ok(s),
            None => refus("Cette écoute est terminée"),
        }
    }

    /// `code` sert de nom si un salon doit naitre.
    pub fn inviter(&mut self, moi: &str, autre: &str, code: String) -> Result<Prevenir, Erreur> {
        let cle = self.de(moi).unwrap_or(code);
        let salon = self.0.entry(cle).or_insert_with(|| Salon {
            membres: vec![moi.into()],
            invites: Vec::new(),
            meneur: moi.into(),
            seq: 1,
            etat: None,
            demande: (0, String::new()),
        });
        if salon.membres.iter().any(|m| m == autre) {
            return Ok(Vec::new());
        }
        salon.invites.retain(|i| i.qui != autre);
        if salon.membres.len() + salon.invites.len() >= PLACES {
            return refus("Vous êtes déjà 8, c'est complet");
        }
        salon.invites.push(Invite { qui: autre.into(), par: moi.into(), depuis: Instant::now() });
        Ok(salon.tous())
    }

    pub fn membres(&self, cle: &str) -> Vec<String> {
        self.0.get(cle).map(|s| s.membres.clone()).unwrap_or_default()
    }

    pub fn ensemble(&self, a: &str, b: &str) -> bool {
        self.0.values().any(|s| [a, b].iter().all(|x| s.membres.iter().any(|m| m == x)))
    }

    pub fn rejoindre(&mut self, moi: &str, cle: &str) -> Result<Prevenir, Erreur> {
        if !self.0.get(cle).is_some_and(|s| s.invites.iter().any(|i| i.qui == moi)) {
            return refus("Cette écoute est terminée");
        }
        let mut prevenir = self.quitter(moi);
        if let Some(salon) = self.0.get_mut(cle) {
            salon.invites.retain(|i| i.qui != moi);
            salon.membres.push(moi.into());
            prevenir.extend(salon.tous());
        }
        Ok(prevenir)
    }

    pub fn refuser(&mut self, moi: &str, cle: &str) -> Prevenir {
        let Some(salon) = self.0.get_mut(cle) else { return Vec::new() };
        let avant = salon.invites.len();
        salon.invites.retain(|i| i.qui != moi);
        if salon.invites.len() == avant {
            return Vec::new();
        }
        let mut prevenir = salon.tous();
        prevenir.push(moi.into());
        self.fermer_si_seul(cle);
        prevenir
    }

    pub fn quitter(&mut self, moi: &str) -> Prevenir {
        let Some(cle) = self.de(moi) else { return Vec::new() };
        let Some(salon) = self.0.get_mut(&cle) else { return Vec::new() };
        let prevenir = salon.tous();
        salon.membres.retain(|m| m != moi);
        if salon.meneur == moi {
            if let Some(m) = salon.membres.first() {
                salon.meneur = m.clone();
                salon.seq += 1;
            }
        }
        self.fermer_si_seul(&cle);
        prevenir
    }

    /// Compte efface : ni membre, ni invite.
    pub fn oublier(&mut self, moi: &str) -> Prevenir {
        let mut prevenir = self.quitter(moi);
        let cles: Vec<String> = self.0.keys().cloned().collect();
        for cle in cles {
            prevenir.extend(self.refuser(moi, &cle));
        }
        prevenir
    }

    fn fermer_si_seul(&mut self, cle: &str) {
        if self.0.get(cle).is_some_and(|s| s.membres.is_empty() || s.membres.len() + s.invites.len() < 2) {
            self.0.remove(cle);
        }
    }

    pub fn annoncer(&mut self, moi: &str, a: Annonce, maintenant: i64) -> Result<Prevenir, Erreur> {
        let id = a.uri.strip_prefix("spotify:track:").unwrap_or_default();
        if !crate::corps::code(id) || !a.position.is_finite() {
            return refus("Ce titre ne peut pas être partagé");
        }
        let salon = self.le_mien(moi)?;
        // Quelqu'un est passe avant : l'appli relira l'etat et s'y calera.
        let perime = a.seq != salon.seq && !a.forced;
        let autre_titre = salon.etat.as_ref().is_some_and(|e| e.uri != a.uri);
        if perime || (autre_titre && !a.lead) {
            return Ok(Vec::new());
        }
        salon.seq += 1;
        if a.lead {
            salon.meneur = moi.into();
        }
        salon.etat = Some(Etat {
            uri: a.uri,
            joue: a.playing,
            position: a.position.clamp(0.0, 1e8),
            a: a.at.clamp(maintenant - 5000, maintenant),
            par: moi.into(),
        });
        Ok(salon.membres.clone())
    }

    pub fn demander(&mut self, moi: &str, action: &str) -> Result<Prevenir, Erreur> {
        if !["next", "previous"].contains(&action) {
            return refus("Action inconnue");
        }
        let salon = self.le_mien(moi)?;
        salon.demande = (salon.demande.0 + 1, action.into());
        Ok(vec![salon.meneur.clone()])
    }

    /// Invitations oubliees.
    pub fn balayer(&mut self) -> Prevenir {
        let mut prevenir = Vec::new();
        for salon in self.0.values_mut() {
            if salon.invites.iter().any(|i| i.depuis.elapsed() > VALIDITE) {
                prevenir.extend(salon.tous());
                salon.invites.retain(|i| i.depuis.elapsed() <= VALIDITE);
            }
        }
        let cles: Vec<String> = self.0.keys().cloned().collect();
        cles.iter().for_each(|c| self.fermer_si_seul(c));
        prevenir
    }

    /// Le salon ou je suis et les invitations recues ; `nom` donne un pseudo.
    pub fn vue(&self, moi: &str, nom: impl Fn(&str) -> String) -> (Value, Value) {
        let personne = |id: &String| json!({ "id": id, "name": nom(id) });
        let salon = self.0.iter().find(|(_, s)| s.membres.iter().any(|m| m == moi)).map(|(cle, s)| {
            json!({
                "room": cle, "lead": s.meneur, "seq": s.seq,
                "members": s.membres.iter().map(personne).collect::<Vec<_>>(),
                "invited": s.invites.iter().map(|i| personne(&i.qui)).collect::<Vec<_>>(),
                "ask": { "n": s.demande.0, "action": s.demande.1 },
                "state": s.etat.as_ref().map(|e| json!({ "uri": e.uri, "playing": e.joue, "position": e.position, "at": e.a, "by": e.par })),
            })
        });
        let invitations = self.0.iter().flat_map(|(cle, s)| {
            s.invites.iter().filter(|i| i.qui == moi).map(move |i| json!({ "room": cle, "from": personne(&i.par) }))
        });
        (salon.unwrap_or(Value::Null), invitations.collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn annonce(seq: u64, uri: &str, lead: bool, forced: bool) -> Annonce {
        Annonce { seq, uri: format!("spotify:track:{uri}"), playing: true, position: 10.0, at: 9_999, lead, forced }
    }
    fn vue(s: &Salons, id: &str) -> Value {
        s.vue(id, str::to_lowercase).0
    }

    #[test]
    fn une_ecoute_complete() {
        let mut s = Salons::default();
        assert_eq!(s.inviter("A", "B", "x".into()).unwrap(), ["A", "B"]);
        assert!(s.rejoindre("C", "x").is_err());
        assert_eq!(s.vue("B", str::to_lowercase).1, json!([{ "room": "x", "from": { "id": "A", "name": "a" } }]));
        s.rejoindre("B", "x").unwrap();
        assert_eq!(s.annoncer("A", annonce(1, "t1", true, false), 10_000).unwrap(), ["A", "B"]);
        // Un enchainement en retard ne remplace pas un choix plus recent.
        s.annoncer("B", annonce(2, "t2", true, true), 10_000).unwrap();
        assert!(s.annoncer("A", annonce(2, "t3", true, false), 10_000).unwrap().is_empty());
        // Sans mener, on ne change pas de titre.
        assert!(s.annoncer("A", annonce(3, "t3", false, true), 10_000).unwrap().is_empty());
        let v = vue(&s, "A");
        assert_eq!((v["lead"].as_str(), v["state"]["uri"].as_str(), v["seq"].as_u64()), (Some("B"), Some("spotify:track:t2"), Some(3)));
        assert_eq!(s.demander("A", "next").unwrap(), ["B"]);
        assert!(s.demander("A", "rm").is_err() && s.demander("C", "next").is_err());
        // Celui qui mene s'en va : il ne reste personne avec qui ecouter.
        assert_eq!(s.quitter("B"), ["A", "B"]);
        assert!(vue(&s, "A").is_null() && s.0.is_empty());
    }

    #[test]
    fn heure_et_titre_verifies() {
        let mut s = Salons::default();
        s.inviter("A", "B", "x".into()).unwrap();
        assert!(s.annoncer("A", annonce(1, "a/b", true, true), 0).is_err());
        s.annoncer("A", Annonce { at: 99_999, ..annonce(1, "t", true, true) }, 50_000).unwrap();
        assert_eq!(vue(&s, "A")["state"]["at"], 50_000);
        s.annoncer("A", Annonce { at: 1, ..annonce(2, "t", true, true) }, 50_000).unwrap();
        assert_eq!(vue(&s, "A")["state"]["at"], 45_000);
    }

    #[test]
    fn refus_et_places() {
        let mut s = Salons::default();
        s.inviter("A", "B", "x".into()).unwrap();
        assert_eq!(s.refuser("B", "x"), ["A", "B"]);
        assert!(vue(&s, "A").is_null());
        for i in 0..7 {
            s.inviter("A", &format!("I{i}"), "y".into()).unwrap();
        }
        assert!(s.inviter("A", "Z", "y".into()).is_err());
        // Changer de salon quitte l'ancien.
        s.rejoindre("I0", "y").unwrap();
        s.inviter("D", "I0", "z".into()).unwrap();
        s.rejoindre("I0", "z").unwrap();
        assert_eq!((s.membres("y"), s.membres("z")), (vec!["A".to_string()], vec!["D".to_string(), "I0".to_string()]));
        s.oublier("I0");
        assert!(s.membres("z").is_empty());
    }
}
