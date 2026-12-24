use leptos::{html, prelude::*, task::spawn_local};
use serde_json::{json, Value};
use wasm_bindgen::prelude::Closure;

use crate::{
    api::{self, clock, Card, Kind, Track},
    artists::{Artists, Follow},
    lrc,
    eq::Equalizer,
    friends::{Erase, Friends},
    i18n::{self, tf, tr, txt},
    language,
    player::{disc, Disc},
    peek::Peek,
    search::Finder,
    social::Shared,
    state::{app, Route, Words, SHORTCUTS},
    theme::{self, Theme, FONTS, PRESETS, VINYLS},
    words::{self, Writer},
};

#[component]
pub fn Icon(name: &'static str) -> impl IntoView {
    let path = match name {
        "home" => "<path d='M3 11l9-8 9 8v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z'/>",
        "search" => "<circle cx='11' cy='11' r='7'/><path d='M20 20l-4-4'/>",
        "library" => "<path d='M5 4v16M10 4v16M14 5l5 14'/>",
        "artists" => "<rect x='9' y='3' width='6' height='11' rx='3'/><path d='M5.500 11a6.500 6.500 0 0 0 13 0M12 17.500V21M8.500 21h7'/>",
        "heart" => "<path class='fill' d='M12 20s-8-5-8-11a4.5 4.5 0 0 1 8-2.8A4.5 4.5 0 0 1 20 9c0 6-8 11-8 11z'/>",
        "lyrics" => "<path d='M4 6h16M4 12h11M4 18h14'/>",
        "equalizer" => "<path d='M5 10v4M9 6v12M13 9v6M17 4v16M21 10v4'/>",
        "settings" => "<path d='M4 8h10M18 8h2M4 16h2M10 16h10'/><circle cx='16' cy='8' r='2'/><circle cx='8' cy='16' r='2'/>",
        "play" => "<path class='fill-always' d='M8 5l11 7-11 7z'/>",
        "pause" => "<rect class='solid' x='6' y='4' width='4.200' height='16' rx='1.400'/><rect class='solid' x='13.800' y='4' width='4.200' height='16' rx='1.400'/>",
        "next" => "<path class='fill-always' d='M13 6l8 6-8 6zM3 6l8 6-8 6z'/>",
        "previous" => "<path class='fill-always' d='M11 6l-8 6 8 6zM21 6l-8 6 8 6z'/>",
        "shuffle" => "<path d='M4 6h3l10 12h3M4 18h3l3-4M14 10l3-4h3M18 4l2 2-2 2M18 16l2 2-2 2'/>",
        "repeat" => "<path d='M17 3l3 3-3 3M4 11V9a3 3 0 0 1 3-3h13M7 21l-3-3 3-3M20 13v2a3 3 0 0 1-3 3H4'/>",
        "queue" => "<path d='M4 6h12M4 12h12M4 18h7M17 15v6M14 18h6'/>",
        "device" => "<rect x='6' y='3' width='12' height='18' rx='2'/><circle cx='12' cy='14' r='3'/>",
        "mini" => "<rect x='3' y='5' width='18' height='14' rx='3'/><rect class='solid' x='11.500' y='11.500' width='7' height='5' rx='1.400'/>",
        "full" => "<path d='M4 9V6a2 2 0 0 1 2-2h3M15 4h3a2 2 0 0 1 2 2v3M20 15v3a2 2 0 0 1-2 2h-3M9 20H6a2 2 0 0 1-2-2v-3'/>",
        "expand" => "<path d='M13 5h6v6M19 5l-7 7M11 6H7a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2v-4'/>",
        "add" => "<path d='M12 5v14M5 12h14'/>",
        "friends" => "<circle cx='9' cy='8' r='3.500'/><path d='M2.500 20c0-4 3-6.500 6.500-6.500s6.500 2.500 6.500 6.500M15.500 4.800a3.500 3.500 0 0 1 0 6.400M18 14c2.200.9 3.500 3 3.500 6'/>",
        "send" => "<path d='M20.500 3.500 10 14M20.500 3.500l-6.500 17-4-6.500-6.500-4z'/>",
        "smile" => "<circle cx='12' cy='12' r='9'/><path d='M8 14q4 4.500 8 0M9 9.500v.01M15 9.500v.01'/>",
        "note" => "<path d='M9 18V6l11-2.500V15.500'/><circle cx='6.500' cy='18' r='2.500'/><circle cx='17.500' cy='15.500' r='2.500'/>",
        "eye" => "<path d='M2.500 12S6 5.500 12 5.500 21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12z'/><circle cx='12' cy='12' r='2.800'/>",
        "check" => "<path d='m5 12.500 5 5L19.500 7'/>",
        "close" => "<path d='M6 6l12 12M18 6 6 18'/>",
        "more" => "<path d='M5 12v.01M12 12v.01M19 12v.01' stroke-width='3'/>",
        "headphones" => "<path d='M4 15v-2.500a8 8 0 0 1 16 0V15'/><rect x='3' y='14' width='4.500' height='7' rx='2'/><rect x='16.500' y='14' width='4.500' height='7' rx='2'/>",
        "globe" => "<circle cx='12' cy='12' r='9'/><path d='M3 12h18M12 3q-8 9 0 18 8-9 0-18z'/>",
        "back" => "<path d='m14.500 5-7 7 7 7'/>",
        _ => "",
    };
    view! { <svg viewBox="0 0 24 24" aria-hidden="true" inner_html=path></svg> }
}

// ---- Connexion ----

/// Page que Lagon affiche dans le navigateur a la fin de la connexion.
pub fn login_texts() -> Value {
    json!({
        "lang": i18n::lang(),
        "done": [txt("C'est bon !"), txt("Tu es connecté. Tu peux fermer cet onglet et revenir dans Lagon.")],
        "refused": [txt("Connexion refusée"), txt("Reviens dans Lagon pour réessayer.")],
        "nothing": [txt("Rien ici"), txt("Reviens dans Lagon.")],
    })
}

const REDIRECT: &str = "http://127.0.0.1:8888/callback";

/// Retrouve le Client ID (32 caracteres hexadecimaux) dans un texte colle.
fn client_id(text: &str) -> Option<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .find(|word| word.len() == 32 && word.chars().all(|c| c.is_ascii_hexdigit()))
        .map(str::to_lowercase)
}

/// Texte dont les passages entre etoiles sont en gras.
fn rich(key: &'static str) -> impl IntoView {
    let parts = txt(key).split('*').enumerate();
    parts.map(|(i, part)| if i % 2 == 1 { view! { <b>{part}</b> }.into_any() } else { part.into_any() }).collect_view()
}

#[component]
pub fn Login() -> impl IntoView {
    let app = app();
    let client = RwSignal::new(theme::storage("clientId").and_then(|id| client_id(&id)));
    let busy = RwSignal::new(false);
    // Seule la derniere tentative compte : rouvrir la page abandonne la precedente.
    let attempt = StoredValue::new(0);
    let connect = move || {
        let Some(id) = client.get_untracked() else { return };
        attempt.update_value(|n| *n += 1);
        let mine = attempt.get_value();
        busy.set(true);
        spawn_local(async move {
            let result = api::invoke("login", json!({ "clientId": id, "texts": login_texts() })).await;
            match result {
                Ok(_) => {
                    theme::store("clientId", &id);
                    app.logged.set(Some(true));
                }
                Err(e) if attempt.try_get_value() == Some(mine) => {
                    busy.set(false);
                    app.fail(e);
                }
                Err(_) => {}
            }
        });
    };
    let change = move |_| {
        attempt.update_value(|n| *n += 1);
        busy.set(false);
        client.set(None);
    };
    let dashboard = move |_| spawn_local(async move {
        if let Err(e) = api::invoke("open_dashboard", json!({})).await {
            app.say(e);
        }
    });
    let copy = move |_| spawn_local(async move {
        app.say(if api::copy(REDIRECT).await { txt("Adresse copiée") } else { txt("Copie impossible, sélectionne l'adresse à la main") });
    });
    view! {
        <main class="login">
            <section class="login-card glass" data-glass="" class:guide=move || client.with(Option::is_none)>
                <div class="disc spin"></div>
                <h1>"Lagon"</h1>
                {move || if client.with(Option::is_some) {
                    view! {
                        <p>{move || if busy.get() {
                            txt("La page de connexion Spotify est ouverte dans ton navigateur. Clique sur Accepter, Lagon revient tout seul.")
                        } else {
                            txt("Connecte ton compte Spotify Premium. Tu n'auras à le faire qu'une fois.")
                        }}</p>
                        <button class="primary" on:click=move |_| connect()>
                            {move || if busy.get() { txt("Rouvrir la page") } else { txt("Se connecter avec Spotify") }}
                        </button>
                        <button class="link" on:click=change>{txt("Changer de Client ID")}</button>
                    }.into_any()
                } else {
                    view! {
                        <p>{txt("Première fois : Spotify demande une clé personnelle, gratuite. Ça prend deux minutes.")}</p>
                        <ol class="steps">
                            <li>
                                <span>{rich("Ouvre la page Spotify. Mets Lagon comme nom, une description, et coche *Web API* et *Web Playback SDK*.")}</span>
                                <button class="soft" on:click=dashboard>{txt("Ouvrir la page Spotify")}</button>
                            </li>
                            <li>
                                <span>{rich("Dans *Redirect URIs*, colle cette adresse, clique sur Add, puis enregistre.")}</span>
                                <span class="copy"><code>{REDIRECT}</code><button class="soft" on:click=copy>{txt("Copier")}</button></span>
                            </li>
                            <li>
                                <label for="client-id">{rich("Copie le *Client ID* affiché et colle-le ici. La connexion s'ouvre toute seule.")}</label>
                                <input id="client-id" spellcheck="false" autocomplete="off" placeholder="Client ID"
                                    on:input:target=move |ev| if let Some(id) = client_id(&ev.target().value()) {
                                        client.set(Some(id));
                                        connect();
                                    }/>
                            </li>
                        </ol>
                    }.into_any()
                }}
            </section>
        </main>
    }
}

#[cfg(test)]
mod tests {
    use super::client_id;

    #[test]
    fn client_id_dans_un_texte_colle() {
        let id = "0123456789abcdef0123456789abcdef";
        assert_eq!(client_id(id).as_deref(), Some(id));
        assert_eq!(client_id(&format!(" Client ID: {id}\n")).as_deref(), Some(id));
        assert_eq!(client_id("0123456789abcdef"), None);
        assert_eq!(client_id(&format!("{id}0")), None);
    }
}

// ---- Navigation ----

pub const ITEMS: [(&str, &str, Route); 9] = [
    ("home", "Accueil", Route::Home),
    ("search", "Recherche", Route::Search),
    ("library", "Playlists", Route::Library),
    ("artists", "Artistes", Route::Artists),
    ("heart", "Titres likés", Route::Liked),
    ("lyrics", "Paroles", Route::Lyrics),
    ("friends", "Amis", Route::Friends),
    ("equalizer", "Égaliseur", Route::Equalizer),
    ("settings", "Apparence", Route::Settings),
];

#[component]
pub fn Nav() -> impl IntoView {
    let app = app();
    let active = move || {
        let route = match app.route.get() {
            Route::Playlist(_) => Route::Library,
            Route::Artist(_) => Route::Artists,
            other => other,
        };
        ITEMS.iter().position(|(_, _, r)| *r == route)
    };
    view! {
        <nav class="nav glass" data-glass="" aria-label=txt("Pages")>
            <span class="pill" class:hidden=move || active().is_none()
                style:--at=move || active().unwrap_or(0).to_string()></span>
            {ITEMS.into_iter().enumerate().map(|(i, (icon, label, route))| view! {
                <button class="nav-item" class:on=move || active() == Some(i)
                    aria-current=move || (active() == Some(i)).then_some("page")
                    on:click=move |_| app.go(route.clone())>
                    <Icon name=icon/><span>{txt(label)}</span>
                    {(icon == "friends").then(|| move || Some(app.social.badge()).filter(|n| *n > 0).map(|n| view! { <b class="count">{n.min(99)}</b> }))}
                </button>
            }).collect_view()}
        </nav>
    }
}

#[component]
pub fn Page() -> impl IntoView {
    let app = app();
    move || {
        let route = app.route.get();
        let lyrics = route == Route::Lyrics;
        let friends = route == Route::Friends;
        let content = match route {
            Route::Home => view! { <Home/> }.into_any(),
            Route::Search => view! { <Search/> }.into_any(),
            Route::Library => view! { <Library/> }.into_any(),
            Route::Liked => view! { <Collection source=Source::Liked/> }.into_any(),
            Route::Playlist(id) => view! { <Collection source=Source::Playlist(id)/> }.into_any(),
            Route::Album(id) => view! { <Collection source=Source::Album(id)/> }.into_any(),
            Route::Artist(id) => view! { <Artist id/> }.into_any(),
            Route::Artists => view! { <Artists/> }.into_any(),
            Route::Lyrics => view! { <Lyrics/> }.into_any(),
            Route::Equalizer => view! { <Equalizer/> }.into_any(),
            Route::Friends => view! { <Friends/> }.into_any(),
            Route::Settings => view! { <Settings/> }.into_any(),
        };
        view! {
            <main class="page" class:page-lyrics=lyrics class:page-friends=friends>
                {app.can_go_back().then(|| view! {
                    <button class="icon back" title=txt("Retour") aria-label=txt("Retour") on:click=move |_| app.back()><Icon name="back"/></button>
                })}
                {content}
            </main>
        }
    }
}

// ---- Elements partages ----

pub fn failure(error: String) -> AnyView {
    if error.contains("SESSION_EXPIREE") {
        app().fail(error);
        return ().into_any();
    }
    view! { <p class="muted notice">{tr(&error)}</p> }.into_any()
}

pub fn waiting() -> AnyView {
    view! { <div class="waiting" aria-label=txt("Chargement")><i></i><i></i><i></i></div> }.into_any()
}

/// Pochette d'ou le vinyle glisse au survol.
#[component]
fn Sleeve(card: Card, index: usize) -> impl IntoView {
    let app = app();
    let route = card.route();
    let artist = card.kind == Kind::Artist;
    let uri = card.uri.clone();
    let label = tf("Écouter {}", &[&card.name]);
    let seen = card.clone();
    view! {
        <article class="sleeve rise" class:round=artist style:--i=index.min(14).to_string()>
            <div class="sleeve-art tilt">
                {(!artist).then(|| view! { <span class="sleeve-disc"></span> })}
                <img src=card.cover alt="" loading="lazy"/>
                <button class="sleeve-play" aria-label=label on:click=move |_| app.play_context(uri.clone(), None)><Icon name="play"/></button>
                {(!artist).then(|| view! {
                    <button class="sleeve-peek" title=txt("Aperçu") aria-label=tf("Aperçu de {}", &[&seen.name])
                        on:click=move |_| app.peek.set(Some(Peek { card: seen.clone(), extract: None }))><Icon name="eye"/></button>
                })}
            </div>
            <button class="sleeve-name" on:click=move |_| app.go(route.clone())>
                <strong>{card.name}</strong><span>{card.sub}</span>
            </button>
        </article>
    }
}

pub fn sleeves(cards: Vec<Card>) -> impl IntoView {
    view! {
        <div class="grid">
            {cards.into_iter().enumerate().map(|(index, card)| view! { <Sleeve card index/> }).collect_view()}
        </div>
    }
}

/// Noms d'artistes, chacun menant a sa page.
#[component]
pub fn People(list: Vec<(String, String)>) -> impl IntoView {
    let app = app();
    view! {
        <span class="people">
            {list.into_iter().enumerate().map(|(i, (id, name))| view! {
                {(i > 0).then_some(", ")}
                <button disabled=id.is_empty() on:click=move |_| app.go(Route::Artist(id.clone()))>{name}</button>
            }).collect_view()}
        </span>
    }
}

#[component]
fn Row(track: Track, index: usize, #[prop(into)] play: Callback<usize>) -> impl IntoView {
    let app = app();
    let uri = track.uri.clone();
    let current = Memo::new(move |_| app.track.with(|t| t.as_ref().is_some_and(|t| t.uri == uri)));
    let queued = track.clone();
    let added = track.clone();
    let shared = track.clone();
    let album = Route::Album(track.album_id.clone());
    view! {
        <div class="row rise" class:on=current style:--i=index.min(14).to_string()>
            <div class="row-main">
                <button class="row-play" aria-label=tf("Écouter {}", &[&track.name]) on:click=move |_| play.run(index)>
                <span class="row-number">
                    {move || if current.get() {
                        view! { <span class="bars" class:paused=move || !app.playing.get()><i></i><i></i><i></i></span> }.into_any()
                    } else {
                        (index + 1).into_any()
                    }}
                </span>
                <img src=track.thumb alt="" loading="lazy"/>
                </button>
                <div class="now">
                    <button class="row-title" tabindex="-1" on:click=move |_| play.run(index)><strong>{track.name}</strong></button>
                    <People list=track.people/>
                </div>
            </div>
            <button class="row-album" on:click=move |_| app.go(album.clone())>{track.album}</button>
            <time>{clock(track.duration)}</time>
            <button class="icon" title=txt("Ajouter à la file") aria-label=txt("Ajouter à la file") on:click=move |_| app.enqueue(queued.clone())><Icon name="queue"/></button>
            <button class="icon" title=txt("Ajouter à une playlist") aria-label=txt("Ajouter à une playlist") on:click=move |_| app.adding.set(Some(added.clone()))><Icon name="add"/></button>
            <button class="icon" title=txt("Envoyer à un ami") aria-label=txt("Envoyer à un ami") on:click=move |_| app.social.sharing.set(Some(Shared::Track(shared.clone())))><Icon name="send"/></button>
        </div>
    }
}

/// Liste libre : on enchaine les titres affiches.
fn rows(tracks: Vec<Track>) -> impl IntoView {
    let app = app();
    let list = StoredValue::new(tracks.clone());
    let play = Callback::new(move |i: usize| list.with_value(|l| app.play_tracks(l, i)));
    view! {
        <div class="rows">
            {tracks.into_iter().enumerate().map(|(index, track)| view! { <Row track index play/> }).collect_view()}
        </div>
    }
}

// ---- Accueil ----

#[component]
fn Home() -> impl IntoView {
    let app = app();
    let recent = LocalResource::new(|| async { api::get("/me/player/recently-played", &[("limit", "30".into())]).await });
    let playlists = LocalResource::new(|| async { api::get("/me/playlists", &[("limit", "10".into())]).await });
    let top = LocalResource::new(|| async { api::get("/me/top/tracks", &[("limit", "10".into()), ("time_range", "short_term".into())]).await });
    let hour = js_sys::Date::new_0().get_hours();
    let hello = match hour {
        5..=17 => txt("Bonjour"),
        _ => txt("Bonsoir"),
    };
    let quick = move || recent.get().map(|result| match result {
        Err(e) => failure(e),
        Ok(v) => {
            let mut tracks = Track::list(&v["items"]);
            let mut seen = std::collections::HashSet::new();
            tracks.retain(|t| seen.insert(t.uri.clone()));
            tracks.truncate(6);
            if tracks.is_empty() {
                return view! { <p class="muted">{txt("Tes dernières écoutes s'afficheront ici.")}</p> }.into_any();
            }
            let list = StoredValue::new(tracks.clone());
            view! {
                <div class="quick">
                    {tracks.into_iter().enumerate().map(|(i, t)| view! {
                        <button class="quick-item tilt rise" style:--i=i.to_string() on:click=move |_| list.with_value(|l| app.play_tracks(l, i))>
                            <img src=t.cover.clone() alt=""/>
                            <span class="now"><strong>{t.name.clone()}</strong><span>{t.artists()}</span></span>
                        </button>
                    }).collect_view()}
                </div>
            }.into_any()
        }
    });
    view! {
        <h1 class="title">{hello}</h1>
        {move || quick().unwrap_or_else(waiting)}
        <h2>{txt("Tes playlists")}</h2>
        {move || playlists.get().map_or_else(waiting, |r| match r {
            Ok(v) => sleeves(Card::list(&v["items"])).into_any(),
            Err(e) => failure(e),
        })}
        {move || recent.get().and_then(Result::ok).map(|v| {
            let plays = v["items"].as_array().cloned().unwrap_or_default();
            let mut albums: Vec<Card> = plays.iter().filter_map(|p| Card::parse(&p["track"]["album"])).collect();
            let mut seen = std::collections::HashSet::new();
            albums.retain(|a| seen.insert(a.id.clone()));
            albums.truncate(10);
            (!albums.is_empty()).then(|| view! { <h2>{txt("Écoutés récemment")}</h2> {sleeves(albums)} })
        })}
        <h2>{txt("En boucle ce mois-ci")}</h2>
        {move || top.get().map_or_else(waiting, |r| match r {
            Ok(v) => rows(Track::list(&v["items"])).into_any(),
            Err(e) => failure(e),
        })}
    }
}

// ---- Recherche ----

#[component]
fn Search() -> impl IntoView {
    let app = app();
    let field = NodeRef::<html::Input>::new();
    Effect::new(move |_| {
        if let Some(input) = field.get() {
            let _ = input.focus();
        }
    });
    let Finder { results, busy } = Finder::new(move || app.query.get(), 1, 10);
    view! {
        <label class="search">
            <Icon name="search"/>
            <input node_ref=field type="search" placeholder=txt("Titre, artiste, album ou playlist") aria-label=txt("Rechercher")
                spellcheck="false" maxlength="200" prop:value=app.query
                on:input:target=move |ev| app.query.set(ev.target().value())/>
        </label>
        <div class="found" class:stale=busy aria-busy=move || busy.get().to_string()>
        {move || match results.get() {
            None if busy.get() => waiting(),
            None => view! { <p class="muted notice">{txt("Tape quelques lettres pour chercher dans tout Spotify.")}</p> }.into_any(),
            Some(Err(e)) => failure(e),
            Some(Ok(v)) => {
                let tracks = Track::list(&v["tracks"]["items"]);
                let albums = Card::list(&v["albums"]["items"]);
                let playlists = Card::list(&v["playlists"]["items"]);
                let mut artists = Card::list(&v["artists"]["items"]);
                artists.truncate(6);
                if tracks.is_empty() && artists.is_empty() && albums.is_empty() && playlists.is_empty() {
                    return view! { <p class="muted notice">{txt("Aucun résultat. Vérifie l'orthographe ou essaie le nom de l'artiste.")}</p> }.into_any();
                }
                view! {
                    {(!tracks.is_empty()).then(|| view! { <h2>{txt("Titres")}</h2> {rows(tracks)} })}
                    {(!artists.is_empty()).then(|| view! { <h2>{txt("Artistes")}</h2> {sleeves(artists)} })}
                    {(!albums.is_empty()).then(|| view! { <h2>{txt("Albums")}</h2> {sleeves(albums)} })}
                    {(!playlists.is_empty()).then(|| view! { <h2>{txt("Playlists")}</h2> {sleeves(playlists)} })}
                }.into_any()
            }
        }}
        </div>
    }
}

// ---- Playlists ----

#[component]
fn Library() -> impl IntoView {
    let pages = Pages::new(|offset| async move {
        let v = api::get("/me/playlists", &[("limit", "50".into()), ("offset", offset.to_string())]).await?;
        Ok((Card::list(&v["items"]), next(&v)))
    });
    view! {
        <h1 class="title">{txt("Playlists")}</h1>
        {move || sleeves(pages.items.get())}
        {pages.footer(txt("Tu n'as pas encore de playlist sur Spotify."))}
    }
}

/// Liste chargee page par page.
struct Pages<T: Send + Sync + 'static> {
    items: RwSignal<Vec<T>>,
    next: RwSignal<Option<u64>>,
    busy: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    load: Callback<()>,
}

impl<T: Send + Sync> Clone for Pages<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: Send + Sync> Copy for Pages<T> {}

impl<T: Clone + Send + Sync + 'static> Pages<T> {
    fn new<F, Fut>(fetch: F) -> Self
    where
        F: Fn(u64) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = Result<(Vec<T>, Option<u64>), String>> + 'static,
    {
        let items = RwSignal::new(Vec::new());
        let next = RwSignal::new(Some(0));
        let busy = RwSignal::new(false);
        let error = RwSignal::new(None);
        let load = Callback::new(move |()| {
            let Some(offset) = next.get_untracked() else { return };
            if busy.get_untracked() {
                return;
            }
            busy.set(true);
            error.set(None);
            let request = fetch(offset);
            // try_* : la page a pu etre quittee entre-temps.
            spawn_local(async move {
                let result = request.await;
                busy.try_set(false);
                match result {
                    Ok((more, after)) => {
                        next.try_set(after);
                        items.try_update(|list| list.extend(more));
                    }
                    Err(e) => {
                        error.try_set(Some(e));
                    }
                }
            });
        });
        load.run(());
        Self { items, next, busy, error, load }
    }

    fn footer(self, empty: &'static str) -> impl IntoView {
        move || {
            if self.busy.get() {
                return waiting();
            }
            if let Some(e) = self.error.get() {
                return view! {
                    {failure(e)}
                    <button class="soft" on:click=move |_| self.load.run(())>{txt("Réessayer")}</button>
                }.into_any();
            }
            if self.next.get().is_some() {
                return view! { <button class="soft" on:click=move |_| self.load.run(())>{txt("Afficher la suite")}</button> }.into_any();
            }
            self.items.read().is_empty().then(|| view! { <p class="muted notice">{empty}</p> }).into_any()
        }
    }
}

fn next(page: &Value) -> Option<u64> {
    page["next"].as_str()?;
    Some(page["offset"].as_u64()? + page["limit"].as_u64()?)
}

// ---- Album, playlist, titres likes ----

#[derive(Clone, PartialEq)]
enum Source {
    Liked,
    Playlist(String),
    Album(String),
}

#[component]
fn Collection(source: Source) -> impl IntoView {
    let app = app();
    let header = RwSignal::new(None::<Card>);
    let kind = match &source {
        Source::Liked => txt("Ta collection"),
        Source::Playlist(_) => txt("Playlist"),
        Source::Album(_) => txt("Album"),
    };
    if source == Source::Liked {
        header.set(Some(Card {
            kind: Kind::Playlist,
            people: Vec::new(),
            id: String::new(),
            uri: String::new(),
            name: txt("Titres likés").into(),
            sub: String::new(),
            cover: String::new(),
        }));
    }
    let origin = source.clone();
    if let Source::Playlist(id) = source.clone() {
        spawn_local(async move {
            match api::get(&format!("/playlists/{id}"), &[("fields", "id,uri,name,type,images,owner".into())]).await {
                Ok(v) => {
                    header.try_set(Card::parse(&v));
                }
                Err(e) => app.fail(e),
            }
        });
    }
    let pages = Pages::new(move |offset| {
        let source = source.clone();
        async move {
            let at = ("offset", offset.to_string());
            match source {
                Source::Liked => {
                    let v = api::get("/me/tracks", &[("limit", "50".into()), at]).await?;
                    Ok((Track::list(&v["items"]), next(&v)))
                }
                Source::Playlist(id) => {
                    let path = format!("/playlists/{id}/items");
                    let v = api::get(&path, &[("limit", "100".into()), at]).await.map_err(|e| {
                        if e.contains("Spotify 404") || e.contains("Spotify 403") {
                            txt("Spotify ne partage pas le contenu de cette playlist avec les autres applis. Tu peux quand même la lancer avec Écouter.").into()
                        } else {
                            e
                        }
                    })?;
                    Ok((Track::list(&v["items"]), next(&v)))
                }
                Source::Album(id) => {
                    let page = if offset == 0 {
                        let v = api::get(&format!("/albums/{id}"), &[]).await?;
                        header.try_set(Card::parse(&v));
                        v["tracks"].clone()
                    } else {
                        api::get(&format!("/albums/{id}/tracks"), &[("limit", "50".into()), at]).await?
                    };
                    // Les titres d'un album n'ont ni pochette ni nom d'album.
                    let mut tracks = Track::list(&page["items"]);
                    if let Some(card) = header.try_get_untracked().flatten() {
                        for t in &mut tracks {
                            t.album = card.name.clone();
                            t.album_id = card.id.clone();
                            t.cover = card.cover.clone();
                            t.thumb = card.cover.clone();
                        }
                    }
                    Ok((tracks, next(&page)))
                }
            }
        }
    });
    let liked = origin == Source::Liked;
    let play = Callback::new(move |i: usize| {
        if liked {
            return pages.items.with_untracked(|l| app.play_tracks(l, i));
        }
        let from = pages.items.with_untracked(|l| l.get(i).map(|t| t.uri.clone()));
        if let Some(card) = header.get_untracked() {
            app.play_context(card.uri, from);
        }
    });
    let start = move |_| {
        if liked {
            play.run(0);
        } else if let Some(card) = header.get_untracked() {
            app.play_context(card.uri, None);
        }
    };
    view! {
        {move || header.get().map_or_else(waiting, |card| view! {
            <header class="hero rise">
                <div class="hero-art" class:hero-liked=liked>
                    <span class="sleeve-disc"></span>
                    {if liked { view! { <Icon name="heart"/> }.into_any() } else { view! { <img src=card.cover alt=""/> }.into_any() }}
                </div>
                <div>
                    <p class="muted hero-by">
                        {if card.sub.is_empty() { kind.into_any() } else {
                            // Les noms d'artistes sont des liens : on coupe la phrase autour.
                            let by = tf("{} de {}", &[&kind, &'\0']);
                            let (before, after) = by.split_once('\0').unwrap_or((&by, ""));
                            let who = if card.people.is_empty() { card.sub.into_any() } else { view! { <People list=card.people/> }.into_any() };
                            view! { {before.to_string()}{who}{after.to_string()} }.into_any()
                        }}
                    </p>
                    <h1 class="title">{card.name}</h1>
                    <div class="hero-actions">
                        <button class="primary" on:click=start><Icon name="play"/>{txt("Écouter")}</button>
                        {(!liked).then(|| view! {
                            <button class="icon" title=txt("Envoyer à un ami") aria-label=txt("Envoyer à un ami")
                                on:click=move |_| app.social.sharing.set(header.get_untracked().map(Shared::List))><Icon name="send"/></button>
                        })}
                    </div>
                </div>
            </header>
        }.into_any())}
        <div class="rows">
            <For each=move || pages.items.get().into_iter().enumerate() key=|(i, t)| (*i, t.uri.clone()) let((index, track))>
                <Row track index play/>
            </For>
        </div>
        {pages.footer(txt("Rien ici pour l'instant."))}
    }
}

// ---- Artiste ----

#[component]
fn Artist(id: String) -> impl IntoView {
    let app = app();
    let path = StoredValue::new(format!("/artists/{id}"));
    let artist = LocalResource::new(move || async move { api::get(&path.get_value(), &[]).await });
    // Spotify ne donne plus les titres populaires aux applis perso : on passe
    // par la recherche, en gardant seulement ceux de cet artiste.
    let id = StoredValue::new(id);
    let songs = LocalResource::new(move || async move {
        let name = artist.await?["name"].as_str().unwrap_or_default().replace('"', "");
        let query = [("q", format!("artist:\"{name}\"")), ("type", "track".into()), ("limit", "10".into())];
        let found = api::get("/search", &query).await?;
        let mut list = Track::list(&found["tracks"]["items"]);
        list.retain(|t| t.people.iter().any(|(other, _)| *other == id.get_value()));
        Ok::<_, String>(list)
    });
    let albums = Pages::new(move |offset| async move {
        let query = [("include_groups", "album,single".into()), ("limit", "10".into()), ("offset", offset.to_string())];
        let v = api::get(&format!("{}/albums", path.get_value()), &query).await?;
        Ok((Card::list(&v["items"]), next(&v)))
    });
    view! {
        {move || artist.get().map_or_else(waiting, |r| match r.map(|v| Card::parse(&v)) {
            Err(e) => failure(e),
            Ok(None) => failure(txt("Artiste introuvable").into()),
            Ok(Some(card)) => {
                let uri = card.uri.clone();
                let fan = card.clone();
                view! {
                    <header class="hero artist rise">
                        <div class="hero-art"><img src=card.cover alt=""/></div>
                        <div>
                            <p class="muted">{txt("Artiste")}</p>
                            <h1 class="title">{card.name}</h1>
                            <div class="hero-actions">
                                <button class="primary" on:click=move |_| app.play_context(uri.clone(), None)><Icon name="play"/>{txt("Écouter")}</button>
                                <Follow artist=fan/>
                            </div>
                        </div>
                    </header>
                }.into_any()
            }
        })}
        {move || songs.get().and_then(Result::ok).filter(|l| !l.is_empty()).map(|list| view! { <h2>{txt("À écouter")}</h2> {rows(list)} })}
        <h2>{txt("Albums et singles")}</h2>
        {move || sleeves(albums.items.get())}
        {albums.footer(txt("Aucun album disponible."))}
    }
}

// ---- Paroles ----

/// Barres animees par le son, autour du disque.
#[component]
pub fn Visualizer() -> impl IntoView {
    let app = app();
    let canvas = NodeRef::<leptos::html::Canvas>::new();
    let playing = StoredValue::new_local(Closure::<dyn Fn() -> bool>::new(move || app.playing.try_get_untracked().unwrap_or(false)));
    Effect::new(move |_| {
        if let Some(canvas) = canvas.get() {
            playing.with_value(|playing| api::visualize(&canvas, playing));
        }
    });
    move || (app.visual.get() && app.theme.with(|t| t.motion)).then(|| view! { <canvas node_ref=canvas aria-hidden="true"></canvas> })
}

#[component]
fn Lyrics() -> impl IntoView {
    let app = app();
    let enable = move |_| {
        theme::store("lyrics", "1");
        app.words_on.set(true);
    };
    let name = move || app.track.with(|t| t.as_ref().map(|t| (t.name.clone(), t.people.clone())));
    let writing = Memo::new(move |_| app.writing.with(Option::is_some));
    let edit_label = move || {
        if writing.get() || app.track.with(Option::is_none) {
            return None;
        }
        app.words.with(|w| match w {
            Words::Loading => None,
            Words::Synced(_) => Some(txt("Modifier les paroles")),
            Words::Plain(_) => Some(txt("Caler les paroles")),
            _ => Some(txt("Ajouter les paroles")),
        })
    };
    let message = |title: &'static str, text: String| {
        view! { <div class="words-note rise"><h2>{title}</h2><p class="muted">{text}</p></div> }.into_any()
    };
    view! {
        <section class="stage">
            <div class="stage-disc rise">
                <div class="visual"><Visualizer/><Disc/></div>
                {move || name().map(|(name, artists)| view! { <h1>{name}</h1><p class="muted"><People list=artists/></p> })}
                {move || edit_label().map(|label| view! { <button class="soft words-edit" on:click=move |_| words::open(app)>{label}</button> })}
            </div>
            {move || {
                if writing.get() {
                    return view! { <Writer/> }.into_any();
                }
                if !app.words_on.get() && app.words.with(|w| *w == Words::Off) {
                    return view! {
                        <div class="words-note rise">
                            <h2>{txt("Afficher les paroles ?")}</h2>
                            <p class="muted">{txt("Elles viennent de LRCLIB, une base ouverte et gratuite. Le titre, l'artiste, l'album et la durée de chaque morceau écouté lui seront envoyés.")}</p>
                            <p class="muted">{txt("À savoir : les règles de Spotify pour les développeurs interdisent d'ajouter des paroles venues d'un autre service.")}</p>
                            <button class="primary" on:click=enable>{txt("Activer les paroles")}</button>
                        </div>
                    }.into_any();
                }
                match app.words.get() {
                    Words::Off => message(txt("Aucune musique en cours"), txt("Lance un titre et ses paroles s'afficheront ici.").into()),
                    Words::Loading => waiting(),
                    Words::Synced(lines) => view! { <Synced lines/> }.into_any(),
                    Words::Plain(text) => view! { <div class="words plain"><p class="muted">{txt("Paroles non synchronisées")}</p><p>{text}</p></div> }.into_any(),
                    Words::Instrumental => message(txt("Instrumental"), txt("Pas de paroles, profite de la musique.").into()),
                    Words::Missing => message(txt("Paroles introuvables"), txt("LRCLIB n'a pas encore ce titre. Tu peux ajouter ses paroles avec le bouton sous le disque.").into()),
                    Words::Failed(e) => message(txt("Paroles indisponibles"), tr(&e)),
                }
            }}
        </section>
    }
}

#[component]
fn Synced(lines: Vec<lrc::Line>) -> impl IntoView {
    let app = app();
    let list = NodeRef::<html::Div>::new();
    let lines = StoredValue::new(lines);
    // Une petite avance compense la duree de l'animation.
    let position = move || app.position.get() + 150.0;
    let active = Memo::new(move |_| lines.with_value(|l| lrc::active(l, position())));
    let progress = move || {
        lines.with_value(|l| active.get().and_then(|i| l.get(i)).map_or(0.0, |line| lrc::progress(line, position())))
    };
    // Apres un defilement a la main, on laisse lire 4 secondes.
    let touched = StoredValue::new(f64::MIN);
    Effect::new(move |_| {
        let index = active.get().unwrap_or(0);
        let Some(list) = list.get() else { return };
        if js_sys::Date::now() - touched.get_value() < 4000.0 {
            return;
        }
        if let Some(line) = list.children().item(index as u32) {
            let options = web_sys::ScrollIntoViewOptions::new();
            options.set_behavior(web_sys::ScrollBehavior::Smooth);
            options.set_block(web_sys::ScrollLogicalPosition::Center);
            line.scroll_into_view_with_scroll_into_view_options(&options);
        }
    });
    view! {
        <div class="words" node_ref=list on:wheel=move |_| touched.set_value(js_sys::Date::now())>
            {lines.get_value().into_iter().enumerate().map(|(i, line)| {
                let distance = move || i as i32 - active.get().map_or(-1, |a| a as i32);
                let empty = line.text.is_empty();
                view! {
                    <button class="word-line" class:on=move || distance() == 0 class:past=move || { distance() < 0 }
                        // Sur la seule ligne chantee : la page entiere n'a pas a suivre.
                        style:--p=move || (distance() == 0).then(|| format!("{:.1}%", progress() * 100.0))
                        style:--d=move || distance().clamp(-6, 8).to_string()
                        style:--far=move || distance().abs().min(6).to_string()
                        on:click=move |_| { touched.set_value(f64::MIN); app.seek(line.start) }>
                        <span>{if empty { "♪".to_string() } else { line.text }}</span>
                    </button>
                }
            }).collect_view()}
        </div>
    }
}

// ---- Apparence ----

#[component]
fn Slider(
    label: &'static str,
    min: f64,
    max: f64,
    step: f64,
    get: fn(&Theme) -> f64,
    set: fn(&mut Theme, f64),
) -> impl IntoView {
    let theme = app().theme;
    let value = move || theme.with(get);
    view! {
        <label class="setting">
            <span>{label}</span>
            <input type="range" min=min max=max step=step prop:value=move || value().to_string()
                style:--v=move || format!("{:.1}%", (value() - min) / (max - min) * 100.0)
                on:input:target=move |ev| if let Ok(v) = ev.target().value().parse() { theme.update(|t| set(t, v)) }/>
        </label>
    }
}

#[component]
fn Color(label: &'static str, get: fn(&Theme) -> String, set: fn(&mut Theme, String)) -> impl IntoView {
    let theme = app().theme;
    view! {
        <label class="setting color">
            <span>{label}</span>
            <input type="color" prop:value=move || theme.with(get) on:input:target=move |ev| theme.update(|t| set(t, ev.target().value()))/>
        </label>
    }
}

#[component]
fn Switch(label: &'static str, get: fn(&Theme) -> bool, set: fn(&mut Theme, bool)) -> impl IntoView {
    let theme = app().theme;
    view! {
        <label class="setting switch">
            <span>{label}</span>
            <input type="checkbox" role="switch" prop:checked=move || theme.with(get)
                on:change:target=move |ev| theme.update(|t| set(t, ev.target().checked()))/>
        </label>
    }
}

#[component]
fn Settings() -> impl IntoView {
    let app = app();
    let theme = app.theme;
    let shared = RwSignal::new(String::new());
    let version = LocalResource::new(|| async { api::invoke("version", json!({})).await.ok()?.as_str().map(str::to_string) });
    let import = move |_| match serde_json::from_str::<Theme>(&shared.get_untracked()) {
        Ok(new) => {
            theme.set(new);
            app.say(txt("Thème appliqué"));
        }
        Err(_) => app.say(txt("Ce texte n'est pas un thème valide")),
    };
    let export = move |_| {
        let text = theme.with_untracked(|t| serde_json::to_string(t).unwrap_or_default());
        let _ = window().navigator().clipboard().write_text(&text);
        shared.set(text);
        app.say(txt("Thème copié"));
    };
    let logout = move |_| {
        spawn_local(async move {
            api::stop_player();
            match api::invoke("logout", json!({})).await {
                Ok(_) => {
                    app.together.leave(app);
                    app.fans.reset();
                    app.track.set(None);
                    app.playing.set(false);
                    app.logged.set(Some(false));
                }
                Err(e) => app.fail(e),
            }
        });
    };
    view! {
        <header class="settings-head">
            <h1 class="title">{txt("Apparence")}</h1>
            <language::Selector/>
        </header>
        <div class="presets">
            {PRESETS.into_iter().enumerate().map(|(i, (name, accent, back, glow, ink))| view! {
                <button class="preset tilt rise" style:--i=i.to_string()
                    class:on=move || theme.with(|t| !t.auto && t.accent == accent && t.back == back)
                    style:background=format!("linear-gradient(150deg, {glow}, {back})") style:color=ink
                    on:click=move |_| theme.update(|t| {
                        t.accent = accent.into(); t.back = back.into(); t.glow = glow.into(); t.ink = ink.into(); t.auto = false;
                    })>
                    {txt(name)}
                </button>
            }).collect_view()}
        </div>
        <h2>{txt("Ton vinyle")}</h2>
        <div class="vinyls" role="radiogroup" aria-label=txt("Style de vinyle")>
            {VINYLS.into_iter().enumerate().map(|(i, (key, name))| view! {
                <button class="vinyl rise" style:--i=i.to_string() role="radio"
                    aria-checked=move || theme.with(|t| t.vinyl == key).to_string()
                    class:on=move || theme.with(|t| t.vinyl == key)
                    on:click=move |_| theme.update(|t| t.vinyl = key.into())>
                    {disc(key, true, || true)}
                    {txt(name)}
                </button>
            }).collect_view()}
        </div>
        <div class="settings">
            <section class="rise" style:--i="1">
                <h2>{txt("Couleurs")}</h2>
                <Color label=txt("Accent") get=|t| t.accent.clone() set=|t, v| t.accent = v/>
                <Color label=txt("Fond") get=|t| t.back.clone() set=|t, v| t.back = v/>
                <Color label=txt("Lueur") get=|t| t.glow.clone() set=|t, v| t.glow = v/>
                <Color label=txt("Texte") get=|t| t.ink.clone() set=|t, v| t.ink = v/>
                <Switch label=txt("Ambiance automatique") get=|t| t.auto set=|t, v| t.auto = v/>
                <Switch label=txt("Pochette en fond") get=|t| t.cover set=|t, v| t.cover = v/>
            </section>
            <section class="rise" style:--i="2">
                <h2>{txt("Verre")}</h2>
                <Slider label=txt("Teinte") min=0.0 max=40.0 step=1.0 get=|t| t.glass set=|t, v| t.glass = v/>
                <Slider label=txt("Flou") min=0.0 max=54.0 step=1.0 get=|t| t.blur set=|t, v| t.blur = v/>
                <Slider label=txt("Effet loupe") min=0.0 max=140.0 step=5.0 get=|t| t.refraction set=|t, v| t.refraction = v/>
                <Slider label=txt("Arrondi") min=0.0 max=43.0 step=1.0 get=|t| t.radius set=|t, v| t.radius = v/>
            </section>
            <section class="rise" style:--i="3">
                <h2>{txt("Texte et paroles")}</h2>
                <label class="setting">
                    <span>{txt("Police")}</span>
                    <select on:change:target=move |ev| theme.update(|t| t.font = ev.target().value())>
                        {FONTS.into_iter().map(|(name, value)| view! {
                            <option value=value selected=move || theme.with(|t| t.font == value)>{name}</option>
                        }).collect_view()}
                    </select>
                </label>
                <Slider label=txt("Taille des paroles") min=20.0 max=60.0 step=1.0 get=|t| t.lyric set=|t, v| t.lyric = v/>
                <Slider label=txt("Inclinaison") min=0.0 max=4.0 step=0.1 get=|t| t.tilt set=|t, v| t.tilt = v/>
                <label class="setting switch">
                    <span>{txt("Paroles (LRCLIB)")}</span>
                    <input type="checkbox" role="switch" prop:checked=app.words_on on:change:target=move |ev| {
                        let on = ev.target().checked();
                        theme::store("lyrics", if on { "1" } else { "0" });
                        app.words_on.set(on);
                    }/>
                </label>
            </section>
            <section class="rise" style:--i="4">
                <h2>{txt("Disposition")}</h2>
                <Switch label=txt("Menu à droite") get=|t| t.nav_right set=|t, v| t.nav_right = v/>
                <Switch label=txt("Lecteur en haut") get=|t| t.player_top set=|t, v| t.player_top = v/>
                <label class="setting switch">
                    <span>{txt("Visualiseur")}</span>
                    <input type="checkbox" role="switch" prop:checked=app.visual on:change:target=move |ev| app.set_visual(ev.target().checked())/>
                </label>
                <Switch label=txt("Animations") get=|t| t.motion set=|t, v| t.motion = v/>
                <Switch label=txt("Mode léger (PC lent)") get=|t| t.light set=|t, v| t.light = v/>
            </section>
            <Shortcuts/>
            <DiscordStatus/>
            <section class="wide rise" style:--i="5">
                <h2>{txt("Ton CSS")}</h2>
                <textarea rows="6" spellcheck="false" aria-label=txt("CSS personnalisé") placeholder=".player { border-radius: 0 }"
                    prop:value=move || theme.with(|t| t.css.clone())
                    on:input:target=move |ev| theme.update(|t| t.css = ev.target().value())></textarea>
            </section>
            <section class="wide rise" style:--i="6">
                <h2>{txt("Partager un thème")}</h2>
                <textarea rows="3" spellcheck="false" aria-label=txt("Thème à importer") placeholder=txt("Colle un thème ici")
                    prop:value=shared on:input:target=move |ev| shared.set(ev.target().value())></textarea>
                <div class="actions">
                    <button class="soft" on:click=export>{txt("Copier mon thème")}</button>
                    <button class="soft" on:click=import>{txt("Appliquer ce thème")}</button>
                    <button class="soft" on:click=move |_| theme.set(Theme::default())>{txt("Tout réinitialiser")}</button>
                </div>
            </section>
            <section class="wide rise" style:--i="7">
                <h2>{txt("Compte et version")}</h2>
                <div class="actions">
                    <button class="soft" on:click=move |_| app.check_update(true)>{txt("Chercher une mise à jour")}</button>
                    <button class="soft" on:click=move |_| app.tour.set(true)>{txt("Revoir la visite")}</button>
                    <button class="soft" on:click=logout>{txt("Se déconnecter de Spotify")}</button>
                    <Erase/>
                </div>
                <p class="muted version">"Lagon " {move || version.get()}</p>
            </section>
        </div>
    }
}

/// `Control+Alt+KeyN` devient `Ctrl + Alt + N`.
fn readable(keys: &str) -> String {
    if keys.is_empty() {
        return txt("Aucun").into();
    }
    let name = |part: &str| match part {
        "Control" => "Ctrl".to_string(),
        "Shift" => txt("Maj").to_string(),
        "Super" => "Win".to_string(),
        "Space" => txt("Espace").to_string(),
        "ArrowUp" => "↑".to_string(),
        "ArrowDown" => "↓".to_string(),
        "ArrowLeft" => "←".to_string(),
        "ArrowRight" => "→".to_string(),
        "PageUp" => txt("Page haut").to_string(),
        "PageDown" => txt("Page bas").to_string(),
        other => other.trim_start_matches("Key").trim_start_matches("Digit").to_string(),
    };
    keys.split('+').map(name).collect::<Vec<_>>().join(" + ")
}

#[component]
fn Shortcuts() -> impl IntoView {
    let app = app();
    let recording = RwSignal::new(None::<usize>);
    let press = move |event: leptos::ev::KeyboardEvent| {
        let Some(row) = recording.get_untracked() else { return };
        event.prevent_default();
        event.stop_propagation();
        let code = event.code();
        let set = |keys: String| {
            app.shortcuts.update(|l| l[row].1 = keys);
            recording.set(None);
        };
        if code == "Escape" {
            return recording.set(None);
        }
        if code == "Backspace" || code == "Delete" {
            return set(String::new());
        }
        // Attend la touche finale, apres Ctrl, Alt ou Maj.
        if ["Control", "Alt", "Shift", "Meta"].iter().any(|m| code.starts_with(m)) {
            return;
        }
        let mut keys = Vec::new();
        for (on, name) in [(event.ctrl_key(), "Control"), (event.alt_key(), "Alt"), (event.shift_key(), "Shift")] {
            if on {
                keys.push(name.to_string());
            }
        }
        // Une lettre seule serait volee a tous les autres logiciels.
        if !event.ctrl_key() && !event.alt_key() {
            return app.say(txt("Ajoute Ctrl ou Alt à la combinaison"));
        }
        keys.push(code);
        set(keys.join("+"));
    };
    view! {
        <section class="rise" style:--i="4">
            <h2>{txt("Raccourcis partout dans Windows")}</h2>
            {SHORTCUTS.into_iter().enumerate().map(|(i, (action, label, _))| view! {
                <div class="setting color">
                    <span>{txt(label)}
                        {move || app.refused.read().iter().any(|a| a == action).then(|| view! { <small>{txt("Déjà pris par un autre logiciel")}</small> })}
                    </span>
                    <button class="soft keys" class:recording=move || recording.get() == Some(i)
                        on:click=move |_| recording.set(Some(i)) on:keydown=press on:blur=move |_| recording.set(None)>
                        {move || if recording.get() == Some(i) { txt("Appuie sur les touches…").to_string() } else { app.shortcuts.with(|l| readable(&l[i].1)) }}
                    </button>
                </div>
            }).collect_view()}
            <p class="muted hint">{txt("Clique puis tape ta combinaison. Retour arrière la supprime, Échap annule.")}</p>
        </section>
    }
}

#[component]
fn DiscordStatus() -> impl IntoView {
    let app = app();
    view! {
        <section class="rise" style:--i="4">
            <h2>{txt("Statut Discord")}</h2>
            <label class="setting switch">
                <span>{txt("Afficher ce que j'écoute")}</span>
                <input type="checkbox" role="switch" prop:checked=app.discord on:change:target=move |ev| {
                    let on = ev.target().checked();
                    theme::store("discord", if on { "1" } else { "0" });
                    app.discord.set(on);
                }/>
            </label>
            <p class="muted hint">{txt("Ton titre apparaît sur ton profil quand Discord est ouvert sur ce PC.")}</p>
        </section>
    }
}
