//! Apercu d'une playlist ou d'un album, sans quitter la page.

use leptos::{html, prelude::*};
use serde_json::{json, Value};

use crate::{
    api::{self, clock, Card, Kind, Track},
    pages::{waiting, Icon},
    social::Shared,
    state::app,
};

/// Titres joints a un message : assez pour donner envie, sans l'alourdir.
const SENT: usize = 10;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Extract {
    pub tracks: Vec<Track>,
    pub total: u64,
}

#[derive(Clone, PartialEq)]
pub struct Peek {
    pub card: Card,
    /// Deja connu quand un ami l'a envoye avec la playlist.
    pub extract: Option<Extract>,
}

pub async fn load(card: &Card) -> Result<Extract, String> {
    let id = &card.id;
    if card.kind != Kind::Album {
        let v = api::get(&format!("/playlists/{id}/items"), &[("limit", "30".into())]).await.map_err(|e| {
            if e.contains("Spotify 404") || e.contains("Spotify 403") {
                "Spotify ne montre pas le contenu de cette playlist aux autres applis. Tu peux quand même l'écouter.".into()
            } else {
                e
            }
        })?;
        return Ok(Extract { tracks: Track::list(&v["items"]), total: v["total"].as_u64().unwrap_or(0) });
    }
    let v = api::get(&format!("/albums/{id}"), &[]).await?;
    let mut tracks = Track::list(&v["tracks"]["items"]);
    for t in &mut tracks {
        t.album = card.name.clone();
        t.album_id = id.clone();
        t.cover = card.cover.clone();
        t.thumb = card.cover.clone();
    }
    Ok(Extract { tracks, total: v["tracks"]["total"].as_u64().or(v["total_tracks"].as_u64()).unwrap_or(0) })
}

impl Extract {
    /// Ajoute l'apercu au corps d'un message.
    pub fn attach(mut self, body: &mut Value) {
        self.tracks.truncate(SENT);
        for t in &mut self.tracks {
            t.people.truncate(4);
            t.cover = String::new();
        }
        body["tracks"] = json!(self.tracks);
        body["total"] = self.total.into();
    }

    pub fn read(body: &Value) -> Option<Self> {
        let mut tracks: Vec<Track> = serde_json::from_value(body["tracks"].clone()).ok()?;
        tracks.iter_mut().for_each(|t| t.cover = t.thumb.clone());
        let total = body["total"].as_u64().unwrap_or(0).max(tracks.len() as u64);
        (!tracks.is_empty()).then_some(Self { tracks, total })
    }

    pub fn count(&self) -> String {
        if self.total > 1 { format!("{} titres", self.total) } else { format!("{} titre", self.total) }
    }
}

#[component]
pub fn Peeker(peek: Peek) -> impl IntoView {
    let app = app();
    let Peek { card, extract } = peek;
    let close = move || app.peek.set(None);
    let button = NodeRef::<html::Button>::new();
    Effect::new(move |_| {
        if let Some(button) = button.get() {
            let _ = button.focus();
        }
    });
    let source = StoredValue::new((card.clone(), extract));
    let data = LocalResource::new(move || async move {
        match source.get_value() {
            (_, Some(extract)) => Ok(extract),
            (card, None) => load(&card).await,
        }
    });
    let uri = StoredValue::new(card.uri.clone());
    let route = card.route();
    let shared = Shared::List(card.clone());
    let by = if card.sub.is_empty() { card.kind.label().to_string() } else { format!("{} de {}", card.kind.label(), card.sub) };
    let count = move || data.get().and_then(Result::ok).filter(|e| e.total > 0).map(|e| format!(" · {}", e.count()));
    let list = move || data.get().map_or_else(waiting, |result| match result {
        Err(e) => view! { <p class="muted">{e}</p> }.into_any(),
        Ok(extract) if extract.tracks.is_empty() => view! { <p class="muted">"Il n'y a encore rien dedans."</p> }.into_any(),
        Ok(extract) => {
            let more = extract.total.saturating_sub(extract.tracks.len() as u64);
            view! {
                {extract.tracks.into_iter().enumerate().map(|(i, t)| {
                    let (own, from) = (t.uri.clone(), t.uri.clone());
                    let on = move || app.track.with(|c| c.as_ref().is_some_and(|c| c.uri == own));
                    view! {
                        <button class="mini rise" class:on=on style:--i=i.min(14).to_string() aria-label=format!("Écouter {}", t.name)
                            on:click=move |_| app.play_context(uri.get_value(), Some(from.clone()))>
                            <img src=t.thumb.clone() alt="" loading="lazy"/>
                            <div class="now"><strong>{t.name.clone()}</strong><span>{t.artists()}</span></div>
                            <time>{clock(t.duration)}</time>
                        </button>
                    }
                }).collect_view()}
                {(more > 0).then(|| view! { <p class="muted">{if more > 1 { format!("et {more} autres titres") } else { "et 1 autre titre".into() }}</p> })}
            }.into_any()
        }
    });
    view! {
        <div class="palette-veil peek-veil" on:click=move |_| close()>
            <div class="palette peek glass" data-glass="" role="dialog" aria-label=format!("Aperçu de {}", card.name) on:click=|e| e.stop_propagation()>
                <header>
                    <div class="hero-art"><span class="sleeve-disc"></span><img src=card.cover alt=""/></div>
                    <div class="peek-text">
                        <h2>{card.name.clone()}</h2>
                        <p class="muted">{by}{count}</p>
                        <div class="peek-actions">
                            <button class="primary" node_ref=button on:click=move |_| app.play_context(uri.get_value(), None)><Icon name="play"/>"Écouter"</button>
                            <button class="soft" on:click=move |_| { close(); app.go(route.clone()) }>"Ouvrir"</button>
                            <button class="icon" title="Envoyer à un ami" aria-label="Envoyer à un ami"
                                on:click=move |_| { close(); app.social.sharing.set(Some(shared.clone())) }><Icon name="send"/></button>
                        </div>
                    </div>
                    <button class="icon peek-close" title="Fermer" aria-label="Fermer l'aperçu" on:click=move |_| close()><Icon name="close"/></button>
                </header>
                <div class="palette-list">{list}</div>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour() {
        let track = Track { uri: "spotify:track:a".into(), name: "A".into(), thumb: "t".into(), cover: "c".into(), ..Track::default() };
        let mut body = json!({ "id": "x" });
        Extract { tracks: vec![track; 30], total: 42 }.attach(&mut body);
        let read = Extract::read(&body).unwrap();
        assert_eq!((read.tracks.len(), read.total, read.tracks[0].cover.as_str()), (10, 42, "t"));
        // Un message d'une ancienne version n'a pas d'apercu.
        assert!(Extract::read(&json!({ "id": "x" })).is_none());
    }
}
