//! Paroles synchronisees via LRCLIB, une base ouverte.

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::auth::Auth;

const API: &str = "https://lrclib.net/api";
const AGENT: &str = concat!("spotify-rust/", env!("CARGO_PKG_VERSION"));

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all(deserialize = "camelCase"))]
pub struct Lyrics {
    #[serde(default)]
    track_name: String,
    #[serde(default)]
    artist_name: String,
    #[serde(default)]
    duration: f64,
    #[serde(default)]
    instrumental: bool,
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
}

/// `None` : paroles introuvables.
#[tauri::command]
pub async fn lyrics(
    auth: State<'_, Auth>,
    track: String,
    artist: String,
    album: String,
    seconds: u32,
) -> Result<Option<Lyrics>, String> {
    find(&auth.http, &track, &artist, &album, seconds).await
}

async fn find(
    http: &reqwest::Client,
    track: &str,
    artist: &str,
    album: &str,
    seconds: u32,
) -> Result<Option<Lyrics>, String> {
    let duration = seconds.to_string();
    let query = [("track_name", track), ("artist_name", artist), ("album_name", album), ("duration", &duration)];
    let mut found: Vec<Lyrics> = Vec::new();
    if let Some(text) = fetch(http, "/get", &query).await? {
        let exact: Lyrics = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        if exact.instrumental || exact.synced_lyrics.is_some() {
            return Ok(Some(exact));
        }
        found.push(exact);
    }
    // De la recherche la plus precise a la plus large.
    let short = short_title(track);
    let wide = format!("{short} {artist}");
    let mut queries = vec![vec![("track_name", track), ("artist_name", artist)]];
    if short != track {
        queries.push(vec![("track_name", short), ("artist_name", artist)]);
    }
    queries.push(vec![("q", wide.as_str())]);
    for query in queries {
        // LRCLIB demande une petite pause entre deux requetes.
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        match fetch(http, "/search", &query).await {
            Ok(Some(text)) => {
                let list: Vec<Lyrics> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                found.extend(list.into_iter().filter(|l| same_song(l, track, artist)));
            }
            Ok(None) => {}
            // Ce qui est deja trouve vaut mieux qu'une erreur.
            Err(_) if !found.is_empty() => break,
            Err(e) => return Err(e),
        }
        if found.iter().any(|l| l.synced_lyrics.is_some() && gap(l, seconds) <= 4.0) {
            break;
        }
    }
    Ok(closest(found, seconds))
}

/// Titre sans les precisions qui ne changent pas les paroles :
/// "Titre (feat. X) - Remastered 2011" devient "Titre".
fn short_title(title: &str) -> &str {
    const EXTRAS: [&str; 14] = [
        "feat", "ft.", "ft ", "featuring", "with ", "avec ", "remaster", "bonus", "radio edit", "single version",
        "album version", "deluxe", "explicit", "mono",
    ];
    let mut title = title.trim();
    loop {
        let cut = [" - ", " (", " ["].iter().filter_map(|mark| title.rfind(mark)).max();
        let Some(cut) = cut.filter(|cut| *cut > 0) else { return title };
        let extra = title[cut..].trim_start_matches([' ', '-', '(', '[']).to_lowercase();
        // "2011 Remaster" : l'annee peut passer devant.
        let extra = extra.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ');
        if !EXTRAS.iter().any(|e| extra.starts_with(e)) {
            return title;
        }
        title = title[..cut].trim_end();
    }
}

/// Lettres et chiffres seulement, sans accents ni majuscules.
fn plain(text: &str) -> String {
    let fold = |c| match c {
        'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' => 'i',
        'ô' | 'ö' | 'ó' | 'õ' => 'o',
        'û' | 'ü' | 'ù' | 'ú' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        c => c,
    };
    text.to_lowercase().chars().filter(|c| c.is_alphanumeric()).map(fold).collect()
}

fn same_song(found: &Lyrics, track: &str, artist: &str) -> bool {
    // Un titre fait de symboles n'a rien a comparer une fois nettoye.
    let key = |title: &str| match plain(short_title(title)) {
        key if key.is_empty() => title.trim().to_string(),
        key => key,
    };
    let (theirs, ours) = (plain(&found.artist_name), plain(artist));
    key(&found.track_name) == key(track) && (theirs.contains(&ours) || (!theirs.is_empty() && ours.contains(&theirs)))
}

fn gap(lyrics: &Lyrics, seconds: u32) -> f64 {
    (lyrics.duration - f64::from(seconds)).abs()
}

/// Une autre version du titre aurait des paroles decalees : au-dela de
/// 4 secondes d'ecart, on ne garde que le texte.
fn closest(list: Vec<Lyrics>, seconds: u32) -> Option<Lyrics> {
    let far = |l: &Lyrics| gap(l, seconds) > 4.0;
    let mut best = list
        .into_iter()
        .filter(|l| !far(l) || l.plain_lyrics.is_some())
        .min_by(|a, b| {
            (far(a), a.synced_lyrics.is_none(), gap(a, seconds))
                .partial_cmp(&(far(b), b.synced_lyrics.is_none(), gap(b, seconds)))
                .unwrap_or(std::cmp::Ordering::Equal)
        })?;
    if far(&best) {
        best.synced_lyrics = None;
    }
    Some(best)
}

async fn fetch(
    http: &reqwest::Client,
    path: &str,
    query: &[(&str, &str)],
) -> Result<Option<String>, String> {
    let response = http
        .get(format!("{API}{path}"))
        .header("User-Agent", AGENT)
        .query(query)
        .send()
        .await
        .map_err(|_| "Le service de paroles est injoignable".to_string())?;
    match response.status().as_u16() {
        200 => response.text().await.map(Some).map_err(|e| e.to_string()),
        404 => Ok(None),
        429 => Err("Trop de demandes de paroles, réessaie dans une minute".into()),
        code => Err(format!("Le service de paroles a répondu {code}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(name: &str, duration: f64, synced: bool) -> Lyrics {
        Lyrics {
            track_name: name.into(),
            artist_name: "Évan & Co".into(),
            duration,
            instrumental: false,
            plain_lyrics: Some("a".into()),
            synced_lyrics: synced.then(|| "[00:01.00] a".to_string()),
        }
    }

    #[test]
    fn choix_de_la_version() {
        let pick = closest(vec![make("a", 200.0, false), make("a", 203.0, true), make("a", 260.0, true)], 200);
        assert_eq!(pick.unwrap().duration, 203.0);
        // Autre duree : le texte, mais pas ses temps.
        let far = closest(vec![make("a", 260.0, true)], 200).unwrap();
        assert!(far.synced_lyrics.is_none() && far.plain_lyrics.is_some());
    }

    #[test]
    fn titres_raccourcis() {
        assert_eq!(short_title("Titre (feat. X) - Remastered 2011"), "Titre");
        assert_eq!(short_title("Titre - 2011 Remaster"), "Titre");
        assert_eq!(short_title("COUCOU (UNE DERNIÈRE FOIS) - BONUS"), "COUCOU (UNE DERNIÈRE FOIS)");
        assert_eq!(short_title("Titre - Live"), "Titre - Live");
        assert_eq!(short_title("(Titre)"), "(Titre)");
    }

    #[test]
    fn meme_chanson() {
        assert!(same_song(&make("L’Été", 1.0, true), "L'ete (feat. Y)", "Evan"));
        assert!(!same_song(&make("L’Été 2", 1.0, true), "L'été", "Evan"));
        assert!(!same_song(&make("L’Été", 1.0, true), "L'été", "Zoé"));
    }

    /// Demande Internet : cargo test -- --ignored --nocapture
    #[test]
    #[ignore]
    fn vraie_base() {
        for (track, artist, album, seconds) in [
            ("COUCOU (UNE DERNIÈRE FOIS) - BONUS", "EvanSP", "x", 107),
            ("NOYÉ DANS TES YEUX (feat. Z)", "EvanSP", "x", 158),
            ("CRY FOR ME", "EvanSP", "x", 180),
            ("Here Comes The Sun - Remastered 2009", "The Beatles", "x", 185),
            ("LE MALHEUREUX", "EvanSP", "x", 150),
        ] {
            let http = reqwest::Client::new();
            let found = tauri::async_runtime::block_on(find(&http, track, artist, album, seconds));
            println!("{track} => {:?}", found.map(|l| l.map(|l| (l.duration, l.synced_lyrics.is_some(), l.plain_lyrics.is_some()))));
        }
    }
}
