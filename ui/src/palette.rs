use leptos::{html, prelude::*};
use serde_json::Value;

use crate::{
    api::{Card, Track},
    eq::PRESETS,
    pages::{waiting, Icon},
    search::Finder,
    social::Shared,
    state::{app, App, Panel, Route},
};

#[derive(Clone)]
struct Entry {
    /// Icone, ou pochette si elle n'est pas vide.
    icon: &'static str,
    cover: String,
    title: String,
    sub: String,
    run: Callback<()>,
}

fn action(icon: &'static str, title: &str, sub: &str, run: impl Fn() + Send + Sync + 'static) -> Entry {
    Entry { icon, cover: String::new(), title: title.into(), sub: sub.into(), run: Callback::new(move |()| run()) }
}

fn actions(app: App) -> Vec<Entry> {
    let mut list = vec![
        action("play", "Lecture ou pause", "Espace", move || app.toggle()),
        action("next", "Titre suivant", "N", move || app.next()),
        action("previous", "Titre précédent", "P", move || app.previous()),
        action("shuffle", "Lecture aléatoire", "Activer ou couper", move || app.toggle_shuffle()),
        action("repeat", "Répéter", "Changer de mode", move || app.cycle_repeat()),
        action("heart", "J'aime ce titre", "Ajouter ou retirer", move || app.toggle_like()),
        action("add", "Ajouter ce titre à une playlist", "Titre en cours", move || app.adding.set(app.track.get_untracked())),
        action("send", "Envoyer ce titre à un ami", "Titre en cours", move || app.social.sharing.set(app.track.get_untracked().map(Shared::Track))),
        action("equalizer", "Visualiseur", "Activer ou couper", move || app.set_visual(!app.visual.get_untracked())),
        action("mini", "Mini-lecteur", "Toujours au premier plan", move || app.open_mini()),
        action("full", "Plein écran", "F11", move || app.set_full(true)),
        action("queue", "File d'attente", "Voir la suite", move || app.panel.set(Panel::Queue)),
        action("device", "Changer d'appareil", "Écouter ailleurs", move || app.panel.set(Panel::Devices)),
        action("home", "Accueil", "Page", move || app.go(Route::Home)),
        action("library", "Playlists", "Page", move || app.go(Route::Library)),
        action("heart", "Titres likés", "Page", move || app.go(Route::Liked)),
        action("lyrics", "Paroles", "L", move || app.go(Route::Lyrics)),
        action("friends", "Amis", "Page", move || app.go(Route::Friends)),
        action("equalizer", "Égaliseur", "Page", move || app.go(Route::Equalizer)),
        action("full", "Revoir la visite", "Les bases de Lagon", move || app.tour.set(true)),
        action("settings", "Apparence et réglages", "Page", move || app.go(Route::Settings)),
    ];
    list.extend(PRESETS.iter().map(|(name, _)| {
        action("equalizer", name, "Égaliseur", move || app.eq.update(|e| e.choose(name)))
    }));
    list
}

fn found(app: App, v: &Value) -> Vec<Entry> {
    let tracks = Track::list(&v["tracks"]["items"]).into_iter().map(|t| {
        let (title, sub, cover) = (t.name.clone(), format!("Titre · {}", t.artists()), t.thumb.clone());
        let run = Callback::new(move |()| app.play_tracks(std::slice::from_ref(&t), 0));
        Entry { icon: "play", cover, title, sub, run }
    });
    let cards = ["artists", "albums", "playlists"].into_iter().flat_map(|key| Card::list(&v[key]["items"])).map(|c| {
        let route = c.route();
        let sub = if c.sub.is_empty() { c.kind.label().to_string() } else { format!("{} · {}", c.kind.label(), c.sub) };
        Entry { icon: "library", cover: c.cover, title: c.name, sub, run: Callback::new(move |()| app.go(route.clone())) }
    });
    tracks.chain(cards).collect()
}

/// Minuscules sans accents, pour que « repeter » trouve « Répéter ».
pub fn plain(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' => 'a',
            'î' | 'ï' => 'i',
            'ô' => 'o',
            'û' | 'ù' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

#[component]
pub fn Palette() -> impl IntoView {
    let app = app();
    let query = RwSignal::new(String::new());
    let chosen = RwSignal::new(0usize);
    let field = NodeRef::<html::Input>::new();
    Effect::new(move |_| {
        if let Some(input) = field.get() {
            let _ = input.focus();
        }
    });
    let Finder { results, busy } = Finder::new(move || query.get(), 2, 4);
    let entries = Signal::derive(move || {
        let text = plain(query.get().trim());
        let mut list = actions(app);
        list.retain(|e| plain(&e.title).contains(&text));
        if !text.is_empty() {
            list.truncate(4);
            list.extend(results.get().and_then(Result::ok).map(|v| found(app, &v)).unwrap_or_default());
        }
        list
    });
    let run = move |entry: Option<Entry>| {
        if let Some(entry) = entry {
            app.palette.set(false);
            entry.run.run(());
        }
    };
    let on_key = move |event: leptos::ev::KeyboardEvent| {
        let last = entries.with_untracked(Vec::len).saturating_sub(1);
        match event.key().as_str() {
            "ArrowDown" => chosen.update(|c| *c = if *c >= last { 0 } else { *c + 1 }),
            "ArrowUp" => chosen.update(|c| *c = if *c == 0 { last } else { *c - 1 }),
            "Enter" => run(entries.with_untracked(|e| e.get(chosen.get_untracked()).cloned())),
            "Escape" => app.palette.set(false),
            _ => return,
        }
        event.prevent_default();
        event.stop_propagation();
    };
    Effect::new(move |_| {
        chosen.get();
        request_animation_frame(|| {
            if let Ok(Some(line)) = document().query_selector(".palette .on") {
                let options = web_sys::ScrollIntoViewOptions::new();
                options.set_block(web_sys::ScrollLogicalPosition::Nearest);
                line.scroll_into_view_with_scroll_into_view_options(&options);
            }
        });
    });
    view! {
        <div class="palette-veil" on:click=move |_| app.palette.set(false)>
            <div class="palette glass" data-glass="" role="dialog" aria-label="Palette rapide" on:click=|e| e.stop_propagation()>
                <label class="palette-field">
                    <Icon name="search"/>
                    <input node_ref=field placeholder="Un titre, un artiste, une action…" aria-label="Rechercher ou lancer une action"
                        spellcheck="false" maxlength="200" on:keydown=on_key
                        on:input:target=move |ev| { query.set(ev.target().value()); chosen.set(0); }/>
                </label>
                <div class="palette-list">
                    {move || {
                        let list = entries.get();
                        if list.is_empty() && busy.get() {
                            return waiting();
                        }
                        if list.is_empty() {
                            return view! { <p class="muted">"Rien pour l'instant. Continue d'écrire ou change de mot."</p> }.into_any();
                        }
                        list.into_iter().enumerate().map(|(i, entry)| {
                            let click = entry.clone();
                            view! {
                                <button class="mini" tabindex="-1" class:on=move || chosen.get() == i
                                    on:pointermove=move |_| if chosen.get_untracked() != i { chosen.set(i) }
                                    on:click=move |_| run(Some(click.clone()))>
                                    {if entry.cover.is_empty() {
                                        view! { <span class="mini-icon"><Icon name=entry.icon/></span> }.into_any()
                                    } else {
                                        view! { <img src=entry.cover alt=""/> }.into_any()
                                    }}
                                    <div class="now"><strong>{entry.title}</strong><span>{entry.sub}</span></div>
                                </button>
                            }
                        }).collect_view().into_any()
                    }}
                </div>
            </div>
        </div>
    }
}
