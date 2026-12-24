//! Amis et messages : parle au relais de Lagon. L'ID est cree quand on active
//! la page Amis ; son secret reste dans le coffre-fort de Windows.

use std::time::Duration;

use reqwest::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::State;
use tokio::sync::Mutex;

use crate::auth::Auth;

const RELAY: &str = "https://serveur.tail7d5b8d.ts.net/lagon";
/// Mots reconnus par l'interface.
const OFFLINE: &str = "HORS_LIGNE";
const UNKNOWN: &str = "ID_INCONNU";

#[derive(Default)]
pub struct Social(Mutex<Option<Account>>);

#[derive(Clone, Serialize, Deserialize)]
struct Account {
    id: String,
    secret: String,
}

fn vault() -> Result<keyring::Entry, String> {
    keyring::Entry::new("spotify-rust", "social").map_err(|e| e.to_string())
}

impl Social {
    async fn account(&self, http: &reqwest::Client) -> Result<Account, String> {
        // Le verrou reste pris : deux appels en meme temps ne creent qu'un ID.
        let mut guard = self.0.lock().await;
        if let Some(account) = &*guard {
            return Ok(account.clone());
        }
        let account = match vault()?.get_password() {
            Ok(text) => serde_json::from_str(&text).map_err(|e| e.to_string())?,
            Err(keyring::Error::NoEntry) => {
                let new = answer(http.post(format!("{RELAY}/register")).json(&json!({}))).await?;
                let account: Account = serde_json::from_value(new).map_err(|e| e.to_string())?;
                let text = serde_json::to_string(&account).map_err(|e| e.to_string())?;
                vault()?.set_password(&text).map_err(|_| "Windows n'a pas pu garder ton ID".to_string())?;
                account
            }
            Err(e) => return Err(format!("Coffre-fort de Windows illisible : {e}")),
        };
        *guard = Some(account.clone());
        Ok(account)
    }
}

async fn answer(request: reqwest::RequestBuilder) -> Result<Value, String> {
    // Plus long que l'attente de nouvelles du relais.
    let response = request.timeout(Duration::from_secs(45)).send().await.map_err(|_| OFFLINE.to_string())?;
    let status = response.status();
    let json: Option<Value> = response.text().await.ok().and_then(|t| serde_json::from_str(&t).ok());
    match json {
        Some(v) if status.is_success() => Ok(v),
        _ if status == StatusCode::UNAUTHORIZED => Err(UNKNOWN.into()),
        Some(v) if v["error"].is_string() => Err(v["error"].as_str().unwrap_or_default().into()),
        // Relais eteint : Tailscale repond a sa place.
        _ => Err(OFFLINE.into()),
    }
}

fn valid_path(path: &str) -> bool {
    path.starts_with('/') && path.chars().all(|c| c.is_ascii_alphanumeric() || "/?&=-".contains(c))
}

#[tauri::command]
pub async fn social(
    auth: State<'_, Auth>,
    social: State<'_, Social>,
    method: String,
    path: String,
    body: Option<Value>,
) -> Result<Value, String> {
    if !valid_path(&path) {
        return Err("Chemin refusé".into());
    }
    let method = Method::from_bytes(method.as_bytes()).map_err(|e| e.to_string())?;
    let account = social.account(&auth.http).await?;
    let mut request = auth
        .http
        .request(method, format!("{RELAY}{path}"))
        .bearer_auth(format!("{}.{}", account.id, account.secret));
    if let Some(body) = body {
        request = request.json(&body);
    }
    answer(request).await
}

/// Vrai si cette installation a deja un ID.
#[tauri::command]
pub fn social_exists() -> bool {
    vault().is_ok_and(|v| v.get_password().is_ok())
}

/// Oublie l'ID : le prochain appel en creera un autre.
#[tauri::command]
pub async fn social_forget(social: State<'_, Social>) -> Result<(), String> {
    let mut guard = social.0.lock().await;
    match vault()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {
            *guard = None;
            Ok(())
        }
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::valid_path;

    #[test]
    fn chemins() {
        assert!(valid_path("/sync?rev=12&after=3"));
        assert!(!valid_path("@pirate.fr/") && !valid_path("/../x") && !valid_path("/a#b"));
    }
}
