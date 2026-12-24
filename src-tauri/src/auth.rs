//! Connexion OAuth PKCE. Le refresh token est garde dans le coffre-fort de
//! Windows et ne quitte jamais le Rust.

use std::time::{Duration, Instant};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Mutex,
    time::timeout,
};
use url::Url;

const TOKEN_URL: &str = "https://accounts.spotify.com/api/token";
const DASHBOARD_URL: &str = "https://developer.spotify.com/dashboard/create";
const SCOPES: &str = "streaming user-read-email user-read-private \
                      user-read-playback-state user-modify-playback-state \
                      user-read-recently-played user-top-read \
                      user-library-read user-library-modify \
                      playlist-read-private playlist-read-collaborative \
                      playlist-modify-private playlist-modify-public \
                      user-follow-read user-follow-modify";
/// Prefixe reconnu par l'interface pour revenir a l'ecran de connexion.
const EXPIRED: &str = "SESSION_EXPIREE";
const LOGIN_TIMEOUT: Duration = Duration::from_secs(180);

pub struct Auth {
    pub http: reqwest::Client,
    session: Mutex<Option<Session>>,
}

impl Default for Auth {
    fn default() -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(20))
                .build()
                .expect("client HTTP"),
            session: Mutex::new(None),
        }
    }
}

struct Session {
    client_id: String,
    access: String,
    refresh: String,
    expires: Instant,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    client_id: String,
    refresh: String,
}

fn vault() -> Result<keyring::Entry, String> {
    keyring::Entry::new("spotify-rust", "session").map_err(|e| e.to_string())
}

fn save(session: &Session) {
    let saved = Saved {
        client_id: session.client_id.clone(),
        refresh: session.refresh.clone(),
    };
    let result = vault().and_then(|entry| {
        let json = serde_json::to_string(&saved).map_err(|e| e.to_string())?;
        entry.set_password(&json).map_err(|e| e.to_string())
    });
    // Sans coffre-fort l'appli marche quand meme : il faudra se reconnecter.
    if let Err(error) = result {
        eprintln!("session non enregistree : {error}");
    }
}

fn forget() {
    if let Ok(entry) = vault() {
        let _ = entry.delete_credential();
    }
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
}

impl Auth {
    /// Jeton valide, renouvele si besoin. Le verrou est garde pendant le
    /// renouvellement pour ne pas utiliser deux fois le meme refresh token.
    pub async fn token(&self) -> Result<String, String> {
        let mut guard = self.session.lock().await;
        let session = guard.as_mut().ok_or(EXPIRED)?;
        if Instant::now() < session.expires {
            return Ok(session.access.clone());
        }
        let result = request_token(
            &self.http,
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", &session.refresh),
                ("client_id", &session.client_id),
            ],
        )
        .await;
        if matches!(&result, Err(e) if e.contains("invalid_grant")) {
            *guard = None;
            forget();
            return Err(EXPIRED.into());
        }
        let new = result?;
        session.access = new.access_token;
        session.expires = expiry(new.expires_in);
        if let Some(refresh) = new.refresh_token {
            session.refresh = refresh;
            save(session);
        }
        Ok(session.access.clone())
    }
}

fn expiry(seconds: u64) -> Instant {
    Instant::now() + Duration::from_secs(seconds.saturating_sub(60))
}

fn random_string() -> Result<String, String> {
    let mut bytes = [0u8; 48];
    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier))
}

async fn request_token(
    http: &reqwest::Client,
    form: &[(&str, &str)],
) -> Result<TokenResponse, String> {
    let response = http
        .post(TOKEN_URL)
        .form(form)
        .send()
        .await
        .map_err(|e| format!("Spotify injoignable : {e}"))?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(format!("Connexion refusée ({status}) : {body}"));
    }
    response.json().await.map_err(|e| e.to_string())
}

/// Titre et phrase de la page affichee dans le navigateur, dans la langue choisie.
#[derive(Deserialize)]
pub struct Texts {
    lang: String,
    done: (String, String),
    refused: (String, String),
    nothing: (String, String),
}

#[tauri::command]
pub async fn login(
    app: AppHandle,
    auth: State<'_, Auth>,
    client_id: String,
    texts: Texts,
) -> Result<(), String> {
    let client_id = client_id.trim().to_string();
    if client_id.is_empty() {
        return Err("Il manque le Client ID".into());
    }

    // Port libre au hasard : Spotify l'accepte en PKCE si le chemin
    // /callback correspond a celui enregistre dans le dashboard.
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect = format!("http://127.0.0.1:{port}/callback");
    let verifier = random_string()?;
    let state = random_string()?;

    let url = Url::parse_with_params(
        "https://accounts.spotify.com/authorize",
        &[
            ("client_id", client_id.as_str()),
            ("response_type", "code"),
            ("redirect_uri", &redirect),
            ("state", &state),
            ("scope", SCOPES),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge(&verifier)),
        ],
    )
    .map_err(|e| e.to_string())?;
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|e| format!("Impossible d'ouvrir le navigateur : {e}"))?;

    let code = timeout(LOGIN_TIMEOUT, wait_for_code(&listener, &state, &texts))
        .await
        .map_err(|_| "Connexion abandonnée après 3 minutes".to_string())??;

    let tokens = request_token(
        &auth.http,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &redirect),
            ("client_id", &client_id),
            ("code_verifier", &verifier),
        ],
    )
    .await?;
    let session = Session {
        client_id,
        access: tokens.access_token,
        refresh: tokens.refresh_token.ok_or("Spotify n'a pas donné de refresh token")?,
        expires: expiry(tokens.expires_in),
    };
    save(&session);
    *auth.session.lock().await = Some(session);
    // Ramene Lagon devant le navigateur.
    crate::desktop::show_main(&app);
    Ok(())
}

/// Page ou l'on cree l'application Spotify qui donne le Client ID.
#[tauri::command]
pub fn open_dashboard(app: AppHandle) -> Result<(), String> {
    app.opener()
        .open_url(DASHBOARD_URL, None::<&str>)
        .map_err(|e| format!("Impossible d'ouvrir le navigateur : {e}"))
}

/// Page affichee dans le navigateur a la fin de la connexion.
fn result_page(lang: &str, (title, text): &(String, String)) -> String {
    format!(
        "<!doctype html><html lang=\"{lang}\"><meta charset=\"utf-8\"><title>Lagon</title>\
         <style>body{{margin:0;height:100vh;display:grid;place-content:center;text-align:center;\
         font:17px/1.5 'Segoe UI',system-ui,sans-serif;color:#a3adb2;\
         background:radial-gradient(circle at 50% 30%,#345c62,#050708 65%)}}\
         h1{{margin:0 0 8px;font-size:40px;color:#f2f4f5}}p{{margin:0}}</style>\
         <h1>{title}</h1><p>{text}</p></html>"
    )
}

/// Reprend la session precedente. `false` : il faut se connecter.
#[tauri::command]
pub async fn restore(auth: State<'_, Auth>) -> Result<bool, String> {
    let saved = vault()
        .ok()
        .and_then(|entry| entry.get_password().ok())
        .and_then(|json| serde_json::from_str::<Saved>(&json).ok());
    let Some(saved) = saved else {
        return Ok(false);
    };
    *auth.session.lock().await = Some(Session {
        client_id: saved.client_id,
        access: String::new(),
        refresh: saved.refresh,
        expires: Instant::now(),
    });
    match auth.token().await {
        Ok(_) => Ok(true),
        Err(e) if e == EXPIRED => Ok(false),
        Err(e) => Err(e),
    }
}

#[tauri::command]
pub async fn logout(auth: State<'_, Auth>) -> Result<(), String> {
    *auth.session.lock().await = None;
    forget();
    Ok(())
}

/// Necessaire au lecteur officiel, qui demande un jeton a la page.
#[tauri::command]
pub async fn access_token(auth: State<'_, Auth>) -> Result<String, String> {
    auth.token().await
}

async fn wait_for_code(listener: &TcpListener, state: &str, texts: &Texts) -> Result<String, String> {
    loop {
        let (mut stream, _) = listener.accept().await.map_err(|e| e.to_string())?;
        // Une connexion muette du navigateur ne doit pas bloquer la suivante.
        let request = timeout(Duration::from_secs(5), read_request_line(&mut stream)).await;
        let result = match request {
            Ok(Some(line)) => parse_callback(&line, state),
            _ => None,
        };
        let (status, text) = match &result {
            Some(Ok(_)) => ("200 OK", result_page(&texts.lang, &texts.done)),
            Some(Err(_)) => ("400 Bad Request", result_page(&texts.lang, &texts.refused)),
            None => ("404 Not Found", result_page(&texts.lang, &texts.nothing)),
        };
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{text}",
            text.len()
        );
        let _ = stream.write_all(response.as_bytes()).await;
        let _ = stream.shutdown().await;
        if let Some(result) = result {
            return result;
        }
    }
}

async fn read_request_line(stream: &mut TcpStream) -> Option<String> {
    let mut data = Vec::new();
    let mut chunk = [0u8; 2048];
    while data.len() < 16 * 1024 {
        let n = stream.read(&mut chunk).await.ok()?;
        if n == 0 {
            return None;
        }
        data.extend_from_slice(&chunk[..n]);
        if data.windows(4).any(|w| w == b"\r\n\r\n") {
            let text = String::from_utf8_lossy(&data);
            return text.lines().next().map(str::to_string);
        }
    }
    None
}

/// `None` : requete sans rapport ou mauvais `state`, on continue d'attendre.
fn parse_callback(line: &str, state: &str) -> Option<Result<String, String>> {
    let path = line.strip_prefix("GET ")?.split(' ').next()?;
    let url = Url::parse("http://127.0.0.1").ok()?.join(path).ok()?;
    if url.path() != "/callback" {
        return None;
    }
    let get = |key: &str| {
        url.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    };
    if get("state")? != state {
        return None;
    }
    match get("code") {
        Some(code) => Some(Ok(code)),
        None => Some(Err(format!(
            "Spotify a refusé : {}",
            get("error").unwrap_or_else(|| "raison inconnue".into())
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn challenge_suit_la_rfc_7636() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn verifier_a_une_longueur_valide() {
        assert!((43..=128).contains(&random_string().unwrap().len()));
    }

    #[test]
    fn callback() {
        let ok = parse_callback("GET /callback?code=abc&state=s HTTP/1.1", "s");
        assert_eq!(ok, Some(Ok("abc".into())));
        assert_eq!(parse_callback("GET /callback?code=abc&state=x HTTP/1.1", "s"), None);
        assert_eq!(parse_callback("GET /favicon.ico HTTP/1.1", "s"), None);
        let refus = parse_callback("GET /callback?error=access_denied&state=s HTTP/1.1", "s");
        assert!(matches!(refus, Some(Err(_))));
    }

    /// Entree separee : le test ne touche pas a la vraie session.
    #[test]
    fn coffre_fort() {
        let entry = keyring::Entry::new("spotify-rust-test", "test").unwrap();
        entry.set_password("bonjour").unwrap();
        assert_eq!(entry.get_password().unwrap(), "bonjour");
        entry.delete_credential().unwrap();
        assert!(entry.get_password().is_err());
    }
}
