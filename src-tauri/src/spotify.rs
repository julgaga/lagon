use reqwest::{Method, StatusCode};
use serde_json::Value;
use tauri::State;

use crate::auth::Auth;

const API: &str = "https://api.spotify.com/v1";

/// Appel a l'API Spotify pour l'interface. Le chemin reste toujours sous
/// api.spotify.com/v1 : le jeton ne peut pas partir ailleurs.
#[tauri::command]
pub async fn api(
    auth: State<'_, Auth>,
    method: String,
    path: String,
    query: Vec<(String, String)>,
    body: Option<Value>,
) -> Result<Value, String> {
    if !valid_path(&path) {
        return Err("Chemin d'API refusé".into());
    }
    let method = Method::from_bytes(method.as_bytes()).map_err(|e| e.to_string())?;
    let mut request = auth
        .http
        .request(method.clone(), format!("{API}{path}"))
        .query(&query)
        .bearer_auth(auth.token().await?);
    if let Some(body) = body {
        request = request.json(&body);
    } else if method != Method::GET {
        // Spotify exige un Content-Length, meme pour un corps vide.
        request = request.header("Content-Length", "0");
    }
    let response = request
        .send()
        .await
        .map_err(|_| "Spotify est injoignable, vérifie ta connexion".to_string())?;
    let status = response.status();
    let wait = response
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let text = response.text().await.map_err(|e| e.to_string())?;
    // Les commandes de lecture repondent sans JSON.
    let json: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if status.is_success() {
        return Ok(json);
    }
    if status == StatusCode::TOO_MANY_REQUESTS {
        let wait = wait.unwrap_or_else(|| "quelques".into());
        return Err(format!("Trop de demandes à Spotify, réessaie dans {wait} secondes"));
    }
    let detail = json["error"]["message"].as_str().unwrap_or("sans détail");
    Err(format!("Spotify {} : {detail}", status.as_u16()))
}

fn valid_path(path: &str) -> bool {
    path.starts_with('/')
        && !path.contains("..")
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/-_".contains(c))
}

#[cfg(test)]
mod tests {
    use super::valid_path;

    #[test]
    fn chemins() {
        assert!(valid_path("/me/player/recently-played"));
        assert!(!valid_path("@example.com/"));
        assert!(!valid_path("/../autre"));
        assert!(!valid_path("/me?x=1"));
    }
}
