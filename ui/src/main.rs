mod api;
mod artists;
mod color;
mod dj;
mod eq;
mod friends;
mod i18n;
mod language;
mod lrc;
mod mini;
mod pages;
mod palette;
mod peek;
mod picker;
mod player;
mod search;
mod social;
mod state;
mod stickers;
mod theme;
mod together;
mod tour;
mod words;

use i18n::{tf, txt};
use leptos::prelude::*;
use pages::{Login, Nav, Page};
use player::{Panels, PlayerBar};
use state::App;

fn main() {
    console_error_panic_hook::set_once();
    if api::is_mini() {
        leptos::mount::mount_to_body(MiniRoot);
    } else {
        leptos::mount::mount_to_body(Root);
    }
}

#[component]
fn MiniRoot() -> impl IntoView {
    let app = App::new();
    provide_context(app);
    app.start_mini();
    move || {
        app.lang.track();
        view! { <mini::Mini/> }
    }
}

#[component]
fn Root() -> impl IntoView {
    let app = App::new();
    provide_context(app);
    app.start();
    shortcuts(app);

    view! {
        <Backdrop/>
        {move || if app.choosing.get() { view! { <language::Chooser/> }.into_any() } else { app.lang.track(); match app.logged.get() {
            None => view! { <div class="boot"><div class="disc spin"></div></div> }.into_any(),
            Some(false) => view! { <Login/> }.into_any(),
            Some(true) => view! {
                <div class="shell" class:full=move || app.full.get()>
                    <Nav/>
                    <Page/>
                    <PlayerBar/>
                    <Panels/>
                    <together::Bubble/>
                </div>
                {move || app.palette.get().then(|| view! { <palette::Palette/> })}
                {move || app.adding.get().map(|track| view! { <picker::Picker track/> })}
                {move || app.peek.get().map(|peek| view! { <peek::Peeker peek/> })}
                {move || app.social.sharing.get().map(|shared| view! { <friends::Sharer shared/> })}
                <UpdateBanner/>
                <together::Invites/>
                {move || app.tour.get().then(|| view! { <tour::Tour/> })}
            }.into_any(),
        } }}
        <div class="toasts" role="status">
            {move || app.toast.get().map(|(_, text)| view! { <p class="toast">{text}</p> })}
        </div>
        <style>{move || app.theme.with(|t| t.css.clone())}</style>
    }
}

#[component]
fn UpdateBanner() -> impl IntoView {
    let app = state::app();
    let hidden = RwSignal::new(false);
    move || app.update.get().filter(|_| !hidden.get()).map(|version| view! {
        <aside class="update glass" data-glass="" role="status">
            {move || if app.update_failed.get() {
                view! {
                    <span>{txt("Windows a bloqué l'installation")}</span>
                    <button class="primary" on:click=move |_| app.download_update()>{txt("Télécharger à la main")}</button>
                }.into_any()
            } else {
                view! {
                    <span>{tf("Lagon {} est prête", &[&version])}</span>
                    <button class="primary" disabled=move || app.updating.get() on:click=move |_| app.install_update()>
                        {move || if app.updating.get() { txt("Installation…") } else { txt("Mettre à jour") }}
                    </button>
                }.into_any()
            }}
            <button class="soft" on:click=move |_| hidden.set(true)>{txt("Plus tard")}</button>
        </aside>
    })
}

/// Fond anime : la pochette floutee, en fondu d'un titre a l'autre.
#[component]
pub fn Backdrop() -> impl IntoView {
    let app = state::app();
    let layers = RwSignal::new(Vec::<(u32, String)>::new());
    Effect::new(move |count: Option<u32>| {
        let id = count.unwrap_or(0) + 1;
        let on = app.theme.with(|t| t.cover);
        let cover = app.track.with(|t| t.as_ref().map(|t| t.thumb.clone())).filter(|_| on);
        let current = layers.with_untracked(|l| l.last().map(|(_, url)| url.clone()));
        if cover != current {
            match cover {
                Some(url) => layers.update(|l| l.push((id, url))),
                None => layers.set(Vec::new()),
            }
            set_timeout(
                move || layers.update(|l| { let extra = l.len().saturating_sub(1); l.drain(..extra); }),
                std::time::Duration::from_millis(1800),
            );
        }
        id
    });
    view! {
        <div class="backdrop" aria-hidden="true">
            <For each=move || layers.get() key=|(id, _)| *id let((_, url))>
                <img class="backdrop-cover" src=url alt=""/>
            </For>
            <i class="blob one"></i>
            <i class="blob two"></i>
            <i class="veil"></i>
        </div>
    }
}

fn shortcuts(app: App) {
    let handle = window_event_listener(leptos::ev::keydown, move |event| {
        if app.logged.get_untracked() != Some(true) {
            return;
        }
        // La visite gere elle-meme ses touches.
        if app.tour.get_untracked() {
            return;
        }
        let key = event.key();
        if event.ctrl_key() && key == "k" {
            event.prevent_default();
            return app.palette.update(|open| *open = !*open);
        }
        if key == "F11" {
            event.prevent_default();
            return app.set_full(!app.full.get_untracked());
        }
        if app.adding.read_untracked().is_some() {
            if key == "Escape" {
                app.adding.set(None);
            }
            return;
        }
        if app.social.sharing.read_untracked().is_some() {
            if key == "Escape" {
                app.social.sharing.set(None);
            }
            return;
        }
        if app.peek.read_untracked().is_some() {
            if key == "Escape" {
                app.peek.set(None);
            }
            return;
        }
        if app.palette.get_untracked() {
            return;
        }
        if event.ctrl_key() && key == "f" {
            event.prevent_default();
            return app.go(state::Route::Search);
        }
        // En mode DJ, les lettres et les fleches jouent de l'egaliseur.
        if app.eq.with_untracked(|e| e.dj) && key != " " {
            return;
        }
        // Pendant le calage des paroles, Espace marque les phrases.
        let tapping = app.writing.with_untracked(|w| w.as_ref().is_some_and(|d| d.marks.is_some()));
        if tapping {
            return;
        }
        if key == "Escape" {
            app.set_full(false);
            return app.panel.set(state::Panel::None);
        }
        // Laisse le clavier aux champs, et aux boutons atteints avec Tab.
        let focus = document().active_element();
        let is = |selector: &str| focus.as_ref().is_some_and(|e| e.matches(selector).unwrap_or(false));
        let typing = is("textarea, select, input:not([type=range])");
        let using = is("button:focus-visible") || (is("input[type=range]") && key != " ");
        if event.ctrl_key() || event.alt_key() || typing || using {
            return;
        }
        match key.as_str() {
            " " => app.toggle(),
            "ArrowRight" => app.seek(app.position.get_untracked() + 10_000.0),
            "ArrowLeft" => app.seek(app.position.get_untracked() - 10_000.0),
            "n" => app.next(),
            "p" => app.previous(),
            "l" => app.go(state::Route::Lyrics),
            _ => return,
        }
        event.prevent_default();
    });
    on_cleanup(move || handle.remove());
}
