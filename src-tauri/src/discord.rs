//! Statut « Écoute … » sur Discord, via l'application Discord du PC.

use std::sync::{Arc, Mutex};

use discord_rich_presence::{
    activity::{Activity, ActivityType, Assets, Button, StatusDisplayType, Timestamps},
    DiscordIpc, DiscordIpcClient,
};
use serde::Deserialize;
use tauri::State;

/// Application Discord de Lagon, la meme pour tout le monde. Ce n'est pas un secret.
const APP_ID: &str = include_str!("../discord-app-id.txt").trim_ascii();

#[derive(Default)]
pub struct Discord(Arc<Mutex<Option<DiscordIpcClient>>>);

#[derive(Deserialize)]
pub struct Song {
    title: String,
    artists: String,
    album: String,
    cover: String,
    url: String,
    /// Texte du bouton, dans la langue choisie.
    button: String,
    /// Debut et fin, en secondes Unix.
    start: i64,
    end: i64,
}

/// `song: None` efface le statut. Renvoie `false` si Discord n'est pas ouvert.
#[tauri::command]
pub async fn discord(state: State<'_, Discord>, song: Option<Song>) -> Result<bool, String> {
    let slot = state.0.clone();
    // La connexion a Discord est bloquante : jamais sur le fil principal.
    tauri::async_runtime::spawn_blocking(move || {
        let mut slot = slot.lock().map_err(|e| e.to_string())?;
        if APP_ID.is_empty() {
            return Ok(false);
        }
        if let Some(client) = slot.as_mut() {
            if show(client, song.as_ref()) {
                return Ok(true);
            }
        }
        // Premiere fois, ou Discord a redemarre.
        *slot = None;
        if song.is_none() {
            return Ok(false);
        }
        let mut client = DiscordIpcClient::new(APP_ID);
        if client.connect().is_err() || !show(&mut client, song.as_ref()) {
            return Ok(false);
        }
        *slot = Some(client);
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn show(client: &mut DiscordIpcClient, song: Option<&Song>) -> bool {
    let Some(song) = song else {
        return client.clear_activity().is_ok();
    };
    let mut activity = Activity::new()
        .activity_type(ActivityType::Listening)
        .status_display_type(StatusDisplayType::Details)
        .details(fit(&song.title))
        .state(fit(&song.artists))
        .timestamps(Timestamps::new().start(song.start).end(song.end))
        .buttons(vec![Button::new(song.button.clone(), song.url.clone())]);
    if song.cover.starts_with("https://") {
        activity = activity.assets(Assets::new().large_image(song.cover.clone()).large_text(fit(&song.album))
            // Image `lagon` deposee dans l'application Discord ; absente, rien ne s'affiche.
            .small_image("lagon").small_text("Lagon"));
    }
    client.set_activity(activity).is_ok()
}

/// Discord refuse les textes de moins de 2 ou de plus de 128 caracteres.
fn fit(text: &str) -> String {
    let mut out: String = text.chars().take(128).collect();
    while out.chars().count() < 2 {
        out.push('\u{200b}');
    }
    out
}

#[cfg(test)]
mod tests {
    /// Vide tant que l'application n'est pas creee, sinon un identifiant Discord.
    #[test]
    fn identifiant() {
        let id = super::APP_ID;
        assert!(id.is_empty() || ((17..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())));
    }

    #[test]
    fn longueur_des_textes() {
        assert_eq!(super::fit("X").chars().count(), 2);
        assert_eq!(super::fit(&"é".repeat(300)).chars().count(), 128);
    }
}
