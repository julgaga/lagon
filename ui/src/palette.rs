use leptos::{html, prelude::*};
use serde_json::Value;

use crate::{
    api::{Card, Track},
    eq::PRESETS,
    i18n::{tf, txt},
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
        action("play", txt("Lecture ou pause"), txt("Espace"), move || app.toggle()),
        action("next", txt("Titre suivant"), "N", move || app.next()),
        action("previous", txt("Titre précédent"), "P", move || app.previous()),
        action("shuffle", txt("Lecture aléatoire"), txt("Activer ou couper"), move || app.toggle_shuffle()),
        action("repeat", txt("Répéter"), txt("Changer de mode"), move || app.cycle_repeat()),
        action("heart", txt("J'aime ce titre"), txt("Ajouter ou retirer"), move || app.toggle_like()),
        action("add", txt("Ajouter ce titre à une playlist"), txt("Titre en cours"), move || app.adding.set(app.track.get_untracked())),
        action("send", txt("Envoyer ce titre à un ami"), txt("Titre en cours"), move || app.social.sharing.set(app.track.get_untracked().map(Shared::Track))),
        action("equalizer", txt("Visualiseur"), txt("Activer ou couper"), move || app.set_visual(!app.visual.get_untracked())),
        action("mini", txt("Mini-lecteur"), txt("Toujours au premier plan"), move || app.open_mini()),
        action("full", txt("Plein écran"), "F11", move || app.set_full(true)),
        action("queue", txt("File d'attente"), txt("Voir la suite"), move || app.panel.set(Panel::Queue)),
        action("device", txt("Changer d'appareil"), txt("Écouter ailleurs"), move || app.panel.set(Panel::Devices)),
        action("headphones", txt("Écouter ensemble"), txt("Avec un ami, en même temps"), move || app.panel.set(Panel::Together)),
        action("home", txt("Accueil"), txt("Page"), move || app.go(Route::Home)),
        action("library", txt("Playlists"), txt("Page"), move || app.go(Route::Library)),
        action("artists", txt("Artistes"), txt("Page"), move || app.go(Route::Artists)),
        action("heart", txt("Titres likés"), txt("Page"), move || app.go(Route::Liked)),
        action("lyrics", txt("Paroles"), "L", move || app.go(Route::Lyrics)),
        action("friends", txt("Amis"), txt("Page"), move || app.go(Route::Friends)),
        action("equalizer", txt("Égaliseur"), txt("Page"), move || app.go(Route::Equalizer)),
        action("full", txt("Revoir la visite"), txt("Les bases de Lagon"), move || app.tour.set(true)),
        action("settings", txt("Apparence et réglages"), txt("Page"), move || app.go(Route::Settings)),
    ];
    list.extend(PRESETS.iter().map(|(name, _)| {
        action("equalizer", txt(name), txt("Égaliseur"), move || app.eq.update(|e| e.choose(name)))
    }));
    list
}

fn found(app: App, v: &Value) -> Vec<Entry> {
    let tracks = Track::list(&v["tracks"]["items"]).into_iter().map(|t| {
        let (title, sub, cover) = (t.name.clone(), tf("Titre · {}", &[&t.artists()]), t.thumb.clone());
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
    let split = String::from(js_sys::JsString::from(text.to_lowercase()).normalize("NFD"));
    split.chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(|c| if c == 'đ' { 'd' } else { c }).collect()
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
            <div class="palette glass" data-glass="" role="dialog" aria-label=txt("Palette rapide") on:click=|e| e.stop_propagation()>
                <label class="palette-field">
                    <Icon name="search"/>
                    <input node_ref=field placeholder=txt("Un titre, un artiste, une action…") aria-label=txt("Rechercher ou lancer une action")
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
                            return view! { <p class="muted">{txt("Rien pour l'instant. Continue d'écrire ou change de mot.")}</p> }.into_any();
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
