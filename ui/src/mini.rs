//! Mini-lecteur : une seconde fenetre qui recoit l'etat de la principale.

use leptos::prelude::*;
use serde_json::{json, Value};

use crate::{
    api,
    i18n::txt,
    lrc,
    pages::Icon,
    player::Disc,
    state::{app, App, Words},
    theme::{self, Theme},
    Backdrop,
};

/// Etat envoye par la fenetre principale.
pub fn snapshot(app: App) -> Value {
    let lines = app.words.with(|w| match w {
        Words::Synced(lines) => lines.iter().map(|l| (l.start, l.end, l.text.clone())).collect(),
        _ => Vec::new(),
    });
    json!({
        "lang": app.lang.get(),
        "track": app.track.get(),
        "playing": app.playing.get(),
        "liked": app.liked.get(),
        "position": app.current_position(),
        "lines": lines,
        "theme": app.shown_theme(),
    })
}

pub fn receive(app: App, v: Value) {
    if let Some(lang) = v["lang"].as_str().filter(|l| *l != app.lang.get_untracked()) {
        app.speak(lang);
    }
    let theme = serde_json::from_value::<Theme>(v["theme"].clone()).unwrap_or_default();
    if app.theme.with_untracked(|t| *t != theme) {
        app.theme.set(theme);
    }
    app.set_track(serde_json::from_value(v["track"].clone()).ok().flatten());
    app.playing.set(v["playing"] == true);
    app.liked.set(v["liked"] == true);
    app.set_position(v["position"].as_f64().unwrap_or(0.0));
    let lines: Vec<(f64, f64, String)> = serde_json::from_value(v["lines"].clone()).unwrap_or_default();
    let words = Words::Synced(lines.into_iter().map(|(start, end, text)| lrc::Line { start, end, text }).collect());
    if app.words.with_untracked(|w| *w != words) {
        app.words.set(words);
    }
}

fn act(action: &'static str) -> impl Fn(leptos::ev::MouseEvent) {
    move |_| api::send("main", "remote-action", &json!(action).to_string())
}

#[component]
pub fn Mini() -> impl IntoView {
    let app = app();
    Effect::new(move |_| app.theme.with(|t| theme::apply(t, None, false)));
    let line = Memo::new(move |_| {
        let position = app.position.get() + 150.0;
        app.words.with(|w| match w {
            Words::Synced(lines) => lrc::active(lines, position).map(|i| lines[i].clone()),
            _ => None,
        })
    });
    let progress = move || line.get().map_or(0.0, |l| lrc::progress(&l, app.position.get() + 150.0) * 100.0);
    let played = move || {
        let length = app.track.with(|t| t.as_ref().map_or(0.0, |t| t.duration));
        if length > 0.0 { app.position.get() / length * 100.0 } else { 0.0 }
    };
    view! {
        <div class="mini-window" data-tauri-drag-region="">
            <Backdrop/>
            <Disc/>
            <div class="mini-body" data-tauri-drag-region="">
                <div class="now" data-tauri-drag-region="">
                    <strong>{move || app.track.with(|t| t.as_ref().map_or(txt("Rien en lecture").into(), |t| t.name.clone()))}</strong>
                    <span>{move || app.track.with(|t| t.as_ref().map(|t| t.artists()))}</span>
                </div>
                <p class="mini-line" style:--p=move || format!("{:.1}%", progress())>
                    {move || line.get().filter(|l| !l.text.is_empty()).map(|l| view! { <span>{l.text}</span> })}
                </p>
                <div class="buttons">
                    <button class="icon" aria-label=txt("Précédent") on:click=act("previous")><Icon name="previous"/></button>
                    <button class="icon play" aria-label=move || if app.playing.get() { txt("Pause") } else { txt("Lecture") } on:click=act("toggle")>
                        {move || if app.playing.get() { view! { <Icon name="pause"/> } } else { view! { <Icon name="play"/> } }}
                    </button>
                    <button class="icon" aria-label=txt("Suivant") on:click=act("next")><Icon name="next"/></button>
                    <button class="icon heart" class:on=move || app.liked.get() aria-label=txt("J'aime") on:click=act("like")><Icon name="heart"/></button>
                    <button class="icon" title=txt("Revenir à Lagon") aria-label=txt("Revenir à Lagon") on:click=act("mini")><Icon name="expand"/></button>
                </div>
            </div>
            <i class="mini-progress" style:width=move || format!("{:.2}%", played())></i>
        </div>
    }
}
