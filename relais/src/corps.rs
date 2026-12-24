//! Contenu des messages : seuls les champs connus passent, a une taille raisonnable.

use serde_json::{json, Value};

/// Une seule ligne, sans caracteres de controle ni inversion du sens d'ecriture.
pub fn ligne(texte: &str, max: usize) -> String {
    let propre: String = texte.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| visible(*c)).collect();
    propre.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect::<String>().trim().to_string()
}

fn visible(c: char) -> bool {
    !c.is_control() && !matches!(c, '\u{200b}'..='\u{200c}' | '\u{200e}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

fn champ(v: &Value, nom: &str, max: usize) -> String {
    ligne(v[nom].as_str().unwrap_or_default(), max)
}

/// Une image venue d'ailleurs donnerait l'adresse IP de l'ami a son serveur.
fn image(v: &Value, nom: &str) -> String {
    let url = v[nom].as_str().unwrap_or_default();
    let hote = url.strip_prefix("https://").and_then(|r| r.split('/').next()).unwrap_or_default();
    let connu = (hote.ends_with(".scdn.co") || hote.ends_with(".spotifycdn.com")) && hote.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    if connu && url.len() <= 300 { url.into() } else { String::new() }
}

pub fn code(texte: &str) -> bool {
    !texte.is_empty() && texte.len() <= 40 && texte.chars().all(|c| c.is_ascii_alphanumeric())
}

pub fn nettoyer(genre: &str, corps: &Value) -> Option<Value> {
    match genre {
        "text" => {
            let texte: String = corps["text"].as_str()?.chars().filter(|c| *c == '\n' || visible(*c)).take(2000).collect();
            let texte = texte.trim();
            (!texte.is_empty()).then(|| json!({ "text": texte }))
        }
        "sticker" => {
            let nom = corps["name"].as_str()?;
            let bon = !nom.is_empty() && nom.len() <= 24 && nom.chars().all(|c| c.is_ascii_lowercase() || c == '-');
            bon.then(|| json!({ "name": nom }))
        }
        "track" => {
            let id = corps["uri"].as_str()?.strip_prefix("spotify:track:").filter(|id| code(id))?;
            let gens: Vec<Value> = corps["people"].as_array().into_iter().flatten().take(10)
                .map(|p| {
                    let id = p[0].as_str().filter(|id| code(id)).unwrap_or_default();
                    json!([id, ligne(p[1].as_str().unwrap_or_default(), 120)])
                })
                .collect();
            let album = corps["album_id"].as_str().filter(|id| code(id)).unwrap_or_default();
            Some(json!({
                "uri": format!("spotify:track:{id}"), "id": id, "name": champ(corps, "name", 200), "people": gens,
                "album": champ(corps, "album", 200), "album_id": album,
                "cover": image(corps, "cover"), "thumb": image(corps, "thumb"),
                "duration": corps["duration"].as_f64().unwrap_or(0.0).clamp(0.0, 1e8),
            }))
        }
        "playlist" | "album" => {
            let id = corps["id"].as_str().filter(|id| code(id))?;
            let mut propre = json!({ "id": id, "name": champ(corps, "name", 200), "sub": champ(corps, "sub", 120), "cover": image(corps, "cover") });
            // Apercu : Spotify ne montrerait pas le contenu a l'ami.
            let titres: Vec<Value> = corps["tracks"].as_array().into_iter().flatten().take(10).filter_map(|t| nettoyer("track", t)).collect();
            if !titres.is_empty() {
                propre["total"] = corps["total"].as_u64().unwrap_or(0).min(100_000).into();
                propre["tracks"] = titres.into();
            }
            Some(propre)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seulement_le_connu() {
        assert_eq!(nettoyer("text", &json!({ "text": "  a\nb \u{202e}", "x": 1 })), Some(json!({ "text": "a\nb" })));
        assert!(nettoyer("text", &json!({ "text": " \n " })).is_none());
        assert!(nettoyer("html", &json!({ "text": "a" })).is_none());
        assert!(nettoyer("sticker", &json!({ "name": "../x" })).is_none());
        assert!(nettoyer("track", &json!({ "uri": "spotify:track:a/b" })).is_none());
        let p = nettoyer("playlist", &json!({ "id": "p", "total": 40, "tracks": [{ "uri": "spotify:track:a", "x": 1 }, { "uri": "http://a" }] })).unwrap();
        assert_eq!((p["total"].as_u64(), p["tracks"].as_array().map(Vec::len), p["tracks"][0]["x"].is_null()), (Some(40), Some(1), true));
        assert!(nettoyer("playlist", &json!({ "id": "p", "total": 40 })).unwrap()["tracks"].is_null());
        let t = nettoyer("track", &json!({ "uri": "spotify:track:abc", "cover": "https://pirate.fr/i.scdn.co/", "thumb": "https://i.scdn.co/image/a" })).unwrap();
        assert_eq!((t["cover"].as_str(), t["thumb"].as_str()), (Some(""), Some("https://i.scdn.co/image/a")));
    }
}
