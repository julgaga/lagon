use std::time::Duration;

use leptos::prelude::*;
use serde_json::Value;

use crate::{
    i18n::{tr, txt},
    api::{self, clock, Track},
    pages::{Icon, People},
    social::Shared,
    state::{app, Panel, Route},
    together::TogetherPanel,
};

/// Retournement du disque quand le titre change.
#[derive(Clone, Copy, PartialEq)]
enum Turn {
    Still,
    Leaving,
    Arriving,
}

/// Disque ou cassette d'un style donne, avec la pochette du titre en cours.
/// Le style est pose sur le disque lui-meme : les apercus de la page Apparence
/// restent ainsi independants du style choisi.
pub fn disc(style: &str, thumb: bool, spin: impl Fn() -> bool + Copy + Send + 'static) -> AnyView {
    let app = app();
    let pick = move |t: &Track| (if thumb { t.thumb.clone() } else { t.cover.clone() }, t.name.clone());
    // Pochette et nom visibles : ils ne changent que vus par la tranche.
    let shown = RwSignal::new(app.track.with_untracked(|t| t.as_ref().map(pick)));
    let turn = RwSignal::new(Turn::Still);
    let back = RwSignal::new(false);
    let next = Memo::new(move |_| app.track.with(|t| t.as_ref().map(pick)));
    let swap = move || {
        // Le dernier titre connu : plusieurs ont pu s'enchainer entre-temps.
        if turn.try_get_untracked() == Some(Turn::Leaving) {
            shown.set(next.get_untracked());
            back.update(|b| *b = !*b);
            turn.set(Turn::Arriving);
        }
    };
    Effect::new(move |_| {
        let new = next.get();
        let old = shown.get_untracked();
        if new == old {
            return;
        }
        let flips = new.is_some() && old.is_some() && app.theme.with_untracked(|t| t.motion);
        if !flips {
            turn.set(Turn::Still);
            return shown.set(new);
        }
        // La nouvelle pochette se charge pendant que l'ancienne tourne.
        if let (Some((url, _)), Ok(image)) = (&new, document().create_element("img")) {
            let _ = image.set_attribute("src", url);
        }
        if turn.get_untracked() != Turn::Leaving {
            turn.set(Turn::Leaving);
            // Fenetre cachee : l'animation ne finit pas, la pochette doit changer quand meme.
            set_timeout(swap, Duration::from_millis(1500));
        }
    });
    let on_end = move |event: leptos::ev::AnimationEvent| match event.animation_name().as_str() {
        "turn-out" => swap(),
        "turn-in" if turn.get_untracked() == Turn::Arriving => turn.set(Turn::Still),
        _ => {}
    };
    let leaving = move || turn.get() == Turn::Leaving;
    let arriving = move || turn.get() == Turn::Arriving;
    let side = move || if back.get() { "B" } else { "A" };
    let art = move || shown.with(|s| s.as_ref().map(|(url, _)| view! { <img src=url.clone() alt=""/> }));
    if style != "tape" {
        return view! {
            <span class=format!("disc v-{style}") class:spin=spin class:leaving=leaving class:arriving=arriving on:animationend=on_end>{art}<i class="side" aria-hidden="true">{side}</i></span>
        }.into_any();
    }
    // La bande passe d'une bobine a l'autre au fil du titre.
    let played = Memo::new(move |_| {
        let length = app.track.with(|t| t.as_ref().map_or(0.0, |t| t.duration));
        if length > 0.0 { (app.position.get() / length * 100.0).clamp(0.0, 100.0).round() / 100.0 } else { 0.0 }
    });
    view! {
        <span class="disc tape" class:spin=spin class:leaving=leaving class:arriving=arriving on:animationend=on_end>
            <span class="label">
                {art}
                <b>{move || shown.with(|s| s.as_ref().map(|(_, name)| name.clone()))}</b>
            </span>
            <span class="reels" style:--wound=move || played.get().to_string()><i></i><i></i></span>
            <i class="side" aria-hidden="true">{side}</i>
        </span>
    }.into_any()
}

#[component]
pub fn Disc() -> impl IntoView {
    let app = app();
    let style = Memo::new(move |_| app.theme.with(|t| t.vinyl.clone()));
    move || disc(&style.get(), false, move || app.playing.get())
}

#[component]
pub fn PlayerBar() -> impl IntoView {
    let app = app();
    let name = move || app.track.with(|t| t.as_ref().map_or(txt("Rien en lecture").into(), |t| t.name.clone()));
    let artists = move || match app.track.get() {
        Some(t) => view! { <People list=t.people/> }.into_any(),
        None => view! { <span>{txt("Choisis un titre pour commencer")}</span> }.into_any(),
    };
    let duration = Memo::new(move |_| app.track.with(|t| t.as_ref().map_or(0.0, |t| t.duration)));
    // Pendant le glissement, le curseur suit la main et pas la lecture.
    let drag = RwSignal::new(None::<f64>);
    // Deux pas par seconde suffisent, et evitent de redessiner la barre sans arret.
    let now = Memo::new(move |_| (app.position.get() / 500.0).floor() * 500.0);
    let shown = move || drag.get().unwrap_or_else(|| now.get());
    let ratio = move || if duration.get() > 0.0 { shown() / duration.get() * 100.0 } else { 0.0 };
    let idle = move || app.track.with(Option::is_none);
    let panel = move |p| move || app.panel.get() == p;

    view! {
        <footer class="player glass" data-glass="" aria-label=txt("Lecteur")>
            <button class="disc-button" title=txt("Paroles") aria-label=txt("Ouvrir les paroles") on:click=move |_| app.go(Route::Lyrics)>
                <Disc/>
            </button>
            <div class="now">
                <strong>{name}</strong>
                {artists}
            </div>
            <div class="transport">
                <div class="buttons">
                    <button class="icon" class:on=move || app.shuffle.get() disabled=idle title=txt("Aléatoire") aria-label=txt("Aléatoire") aria-pressed=move || app.shuffle.get().to_string() on:click=move |_| app.toggle_shuffle()><Icon name="shuffle"/></button>
                    <button class="icon" disabled=idle title=txt("Précédent") aria-label=txt("Précédent") on:click=move |_| app.previous()><Icon name="previous"/></button>
                    <button class="icon play" disabled=idle aria-label=move || if app.playing.get() { txt("Pause") } else { txt("Lecture") } on:click=move |_| app.toggle()>
                        {move || if app.playing.get() { view! { <Icon name="pause"/> } } else { view! { <Icon name="play"/> } }}
                    </button>
                    <button class="icon" disabled=idle title=txt("Suivant") aria-label=txt("Suivant") on:click=move |_| app.next()><Icon name="next"/></button>
                    <button class="icon" class:on=move || { app.repeat.get() > 0 } class:one=move || app.repeat.get() == 2 disabled=idle title=txt("Répéter") aria-label=move || [txt("Répétition désactivée"), txt("Répéter la liste"), txt("Répéter le titre")][app.repeat.get().min(2) as usize] on:click=move |_| app.cycle_repeat()><Icon name="repeat"/></button>
                </div>
                <div class="seek">
                    <time>{move || clock(shown())}</time>
                    <input type="range" min="0" max=move || duration.get().max(1.0) step="1000" disabled=idle
                        aria-label=txt("Position dans le titre") aria-valuetext=move || clock(shown())
                        style:--v=move || format!("{:.2}%", ratio())
                        prop:value=move || shown().to_string()
                        on:input:target=move |ev| drag.set(ev.target().value().parse().ok())
                        on:change:target=move |ev| {
                            if let Ok(ms) = ev.target().value().parse() { app.seek(ms); }
                            drag.set(None);
                        }/>
                    <time>{move || clock(duration.get())}</time>
                </div>
            </div>
            <div class="extras">
                <button class="icon heart" class:on=move || app.liked.get() disabled=idle title=txt("J'aime") aria-label=txt("J'aime") aria-pressed=move || app.liked.get().to_string() on:click=move |_| app.toggle_like()><Icon name="heart"/></button>
                <button class="icon" disabled=idle title=txt("Ajouter à une playlist") aria-label=txt("Ajouter à une playlist") on:click=move |_| app.adding.set(app.track.get_untracked())><Icon name="add"/></button>
                <button class="icon" disabled=idle title=txt("Envoyer à un ami") aria-label=txt("Envoyer à un ami") on:click=move |_| app.social.sharing.set(app.track.get_untracked().map(Shared::Track))><Icon name="send"/></button>
                <button class="icon" class:on=panel(Panel::Queue) title=txt("File d'attente") aria-label=txt("File d'attente") on:click=move |_| app.toggle_panel(Panel::Queue)><Icon name="queue"/></button>
                <button class="icon" class:on=panel(Panel::Devices) title=txt("Appareils") aria-label=txt("Appareils") on:click=move |_| app.toggle_panel(Panel::Devices)><Icon name="device"/></button>
                <button class="icon" title=txt("Mini-lecteur") aria-label=txt("Mini-lecteur") on:click=move |_| app.open_mini()><Icon name="mini"/></button>
                <button class="icon" class:on=move || app.full.get() title=txt("Plein écran (F11)") aria-label=txt("Plein écran") on:click=move |_| app.set_full(!app.full.get_untracked())><Icon name="full"/></button>
                <input class="volume" type="range" min="0" max="1" step="0.01" aria-label=txt("Volume") title=txt("Volume")
                    style:--v=move || format!("{:.0}%", app.volume.get() * 100.0)
                    prop:value=move || app.volume.get().to_string()
                    on:input:target=move |ev| if let Ok(v) = ev.target().value().parse() { app.set_volume(v, false) }
                    on:change:target=move |ev| if let Ok(v) = ev.target().value().parse() { app.set_volume(v, true) }/>
            </div>
        </footer>
    }
}

#[component]
pub fn Panels() -> impl IntoView {
    let app = app();
    move || match app.panel.get() {
        Panel::None => ().into_any(),
        Panel::Queue => view! { <Queue/> }.into_any(),
        Panel::Devices => view! { <Devices/> }.into_any(),
        Panel::Together => view! { <TogetherPanel/> }.into_any(),
    }
}

#[component]
fn Queue() -> impl IntoView {
    let app = app();
    let data = LocalResource::new(move || {
        app.track.with(|_| ());
        api::get("/me/player/queue", &[])
    });
    view! {
        <aside class="panel glass" data-glass="" aria-label=txt("File d'attente")>
            <h2>{txt("À suivre")}</h2>
            {move || data.get().map(|result| match result {
                Err(e) => view! { <p class="muted">{tr(&e)}</p> }.into_any(),
                Ok(v) => {
                    let tracks = Track::list(&v["queue"]);
                    if tracks.is_empty() {
                        return view! { <p class="muted">{txt("La file est vide. Ajoute un titre avec le bouton file d'attente d'une liste.")}</p> }.into_any();
                    }
                    tracks.into_iter().enumerate().map(|(i, t)| view! {
                        <div class="mini rise" style:--i=i.to_string()>
                            <img src=t.thumb.clone() alt=""/>
                            <div class="now"><strong>{t.name.clone()}</strong><span>{t.artists()}</span></div>
                        </div>
                    }).collect_view().into_any()
                }
            })}
        </aside>
    }
}

#[component]
fn Devices() -> impl IntoView {
    let app = app();
    let data = LocalResource::new(|| api::get("/me/player/devices", &[]));
    let row = move |(i, device): (usize, &Value)| {
        let id = device["id"].as_str()?.to_string();
        let name = device["name"].as_str().unwrap_or(txt("Appareil")).to_string();
        let active = device["is_active"] == true;
        Some(view! {
            <button class="mini rise" class:on=active style:--i=i.to_string() on:click=move |_| app.transfer(id.clone())>
                <Icon name="device"/>
                <div class="now"><strong>{name}</strong><span>{if active { txt("En cours") } else { txt("Écouter ici") }}</span></div>
            </button>
        })
    };
    view! {
        <aside class="panel glass" data-glass="" aria-label=txt("Appareils")>
            <h2>{txt("Écouter sur")}</h2>
            {move || data.get().map(|result| match result {
                Err(e) => view! { <p class="muted">{tr(&e)}</p> }.into_any(),
                Ok(v) => {
                    let list = v["devices"].as_array().cloned().unwrap_or_default();
                    let rows = list.iter().enumerate().filter_map(row).collect::<Vec<_>>();
                    if rows.is_empty() {
                        return view! { <p class="muted">{txt("Aucun appareil. Ouvre l'appli Spotify sur ton PC ou ton téléphone, puis rouvre ce menu.")}</p> }.into_any();
                    }
                    rows.into_any()
                }
            })}
        </aside>
    }
}
