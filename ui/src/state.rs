use std::time::Duration;

use gloo_timers::future::TimeoutFuture;
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};
use wasm_bindgen::JsCast;

use crate::{
    i18n::{self, tf, tr, txt},
    api::{self, Track},
    color::{self, Tint},
    eq::Eq,
    lrc, mini,
    peek::Peek,
    social::Social,
    artists::Fans,
    theme::{self, Theme},
    together::Together,
    words,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Route {
    Home,
    Search,
    Library,
    Liked,
    Playlist(String),
    Album(String),
    Artist(String),
    Artists,
    Lyrics,
    Equalizer,
    Friends,
    Settings,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Panel {
    None,
    Queue,
    Devices,
    Together,
}

#[derive(Clone, PartialEq)]
pub enum Words {
    Off,
    Loading,
    Synced(Vec<lrc::Line>),
    Plain(String),
    Instrumental,
    Missing,
    Failed(String),
}

#[derive(Clone, Copy)]
pub struct App {
    /// `None` tant que la session precedente n'est pas verifiee.
    pub lang: RwSignal<&'static str>,
    /// Nouvelle installation : la langue n'est pas encore choisie.
    pub choosing: RwSignal<bool>,
    pub logged: RwSignal<Option<bool>>,
    pub route: RwSignal<Route>,
    history: RwSignal<Vec<Route>>,
    pub query: RwSignal<String>,
    pub panel: RwSignal<Panel>,
    pub toast: RwSignal<Option<(u32, String)>>,
    pub theme: RwSignal<Theme>,
    pub eq: RwSignal<Eq>,
    /// Vrai quand les filtres sont branches sur le son du titre.
    pub eq_live: RwSignal<bool>,

    pub track: RwSignal<Option<Track>>,
    pub playing: RwSignal<bool>,
    pub position: RwSignal<f64>,
    /// Position connue et instant (horloge de la page) ou elle etait vraie.
    anchor: StoredValue<(f64, f64)>,
    pub shuffle: RwSignal<bool>,
    pub repeat: RwSignal<u8>,
    pub volume: RwSignal<f64>,
    pub liked: RwSignal<bool>,

    local: RwSignal<Option<String>>,
    /// Appareil externe pilote a la place du lecteur integre.
    remote: RwSignal<Option<String>>,

    pub tint: RwSignal<Option<Tint>>,
    pub palette: RwSignal<bool>,
    /// Titre a ranger dans une playlist : ouvre la fenetre de choix.
    pub adding: RwSignal<Option<Track>>,
    /// Playlist ou album regarde en apercu.
    pub peek: RwSignal<Option<Peek>>,
    pub visual: RwSignal<bool>,
    /// Visite guidee ouverte.
    pub tour: RwSignal<bool>,
    pub full: RwSignal<bool>,
    mini: RwSignal<bool>,
    /// Change a chaque saut dans le titre.
    jumps: RwSignal<u32>,
    pub update: RwSignal<Option<String>>,
    pub updating: RwSignal<bool>,
    /// L'installation a echoue : on propose de telecharger a la main.
    pub update_failed: RwSignal<bool>,
    pub shortcuts: RwSignal<Vec<(String, String)>>,
    pub refused: RwSignal<Vec<String>>,
    pub discord: RwSignal<bool>,

    pub social: Social,
    pub together: Together,
    pub fans: Fans,
    /// Titre demande, quand Spotify en joue une copie disponible dans ce pays.
    linked: StoredValue<Option<String>>,
    pub words_on: RwSignal<bool>,
    pub words: RwSignal<Words>,
    /// Paroles en cours d'ecriture.
    pub writing: RwSignal<Option<words::Draft>>,
}

pub fn app() -> App {
    expect_context()
}

fn listen(app: App, name: &'static str, action: fn(App, Value)) {
    let handle = window_event_listener_untyped(name, move |event| {
        let detail = event.unchecked_into::<web_sys::CustomEvent>().detail().as_string();
        let value = detail.and_then(|d| serde_json::from_str(&d).ok()).unwrap_or(Value::Null);
        action(app, value);
    });
    on_cleanup(move || handle.remove());
}

/// Action, nom affiche, combinaison par defaut.
pub const SHORTCUTS: [(&str, &str, &str); 7] = [
    ("toggle", "Lecture ou pause", "Control+Alt+Space"),
    ("next", "Titre suivant", "Control+Alt+KeyN"),
    ("previous", "Titre précédent", "Control+Alt+KeyB"),
    ("louder", "Monter le son", "Control+Alt+PageUp"),
    ("quieter", "Baisser le son", "Control+Alt+PageDown"),
    ("like", "J'aime", "Control+Alt+KeyJ"),
    ("mini", "Mini-lecteur", "Control+Alt+KeyM"),
];

fn load_shortcuts() -> Vec<(String, String)> {
    let saved: Vec<(String, String)> =
        theme::storage("shortcuts").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let keys = |action: &str, default: &str| {
        saved.iter().find(|(a, _)| a == action).map_or(default.to_string(), |(_, k)| k.clone())
    };
    SHORTCUTS.iter().map(|(action, _, default)| (action.to_string(), keys(action, default))).collect()
}

pub fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

impl App {
    pub fn new() -> Self {
        let (lang, choosing) = i18n::start();
        let volume = theme::storage("volume").and_then(|v| v.parse().ok()).unwrap_or(0.6);
        Self {
            lang: RwSignal::new(lang),
            choosing: RwSignal::new(choosing && !api::is_mini()),
            logged: RwSignal::new(None),
            route: RwSignal::new(Route::Home),
            history: RwSignal::new(Vec::new()),
            query: RwSignal::new(String::new()),
            panel: RwSignal::new(Panel::None),
            toast: RwSignal::new(None),
            theme: RwSignal::new(theme::load()),
            eq: RwSignal::new(Eq::load()),
            eq_live: RwSignal::new(false),
            track: RwSignal::new(None),
            playing: RwSignal::new(false),
            position: RwSignal::new(0.0),
            anchor: StoredValue::new((0.0, 0.0)),
            shuffle: RwSignal::new(false),
            repeat: RwSignal::new(0),
            volume: RwSignal::new(volume),
            liked: RwSignal::new(false),
            local: RwSignal::new(None),
            remote: RwSignal::new(None),
            tint: RwSignal::new(None),
            palette: RwSignal::new(false),
            adding: RwSignal::new(None),
            peek: RwSignal::new(None),
            tour: RwSignal::new(crate::tour::is_due()),
            visual: RwSignal::new(theme::storage("visual").as_deref() != Some("0")),
            full: RwSignal::new(false),
            mini: RwSignal::new(false),
            jumps: RwSignal::new(0),
            update: RwSignal::new(None),
            updating: RwSignal::new(false),
            update_failed: RwSignal::new(false),
            shortcuts: RwSignal::new(load_shortcuts()),
            refused: RwSignal::new(Vec::new()),
            discord: RwSignal::new(theme::storage("discord").is_none_or(|v| !v.is_empty() && v != "0")),
            social: Social::new(),
            together: Together::new(),
            fans: Fans::new(),
            linked: StoredValue::new(None),
            words_on: RwSignal::new(theme::storage("lyrics").as_deref() == Some("1")),
            words: RwSignal::new(Words::Off),
            writing: RwSignal::new(None),
        }
    }

    /// Le son sort d'un autre appareil que Lagon.
    pub fn is_remote(self) -> bool {
        self.remote.read().is_some()
    }

    pub fn speak(self, code: &str) {
        let lang = i18n::set(code);
        i18n::mark(lang);
        theme::store("lang", lang);
        self.lang.set(lang);
    }

    pub fn go(self, route: Route) {
        self.panel.set(Panel::None);
        let current = self.route.get_untracked();
        if current != route {
            self.history.update(|h| h.push(current));
            self.route.set(route);
        }
    }

    pub fn back(self) {
        if let Some(previous) = self.history.try_update(Vec::pop).flatten() {
            self.route.set(previous);
        }
    }

    pub fn can_go_back(self) -> bool {
        !self.history.read().is_empty()
    }

    pub fn say(self, message: impl Into<String>) {
        let id = self.toast.get_untracked().map_or(0, |(id, _)| id) + 1;
        self.toast.set(Some((id, message.into())));
        set_timeout(
            move || {
                if self.toast.get_untracked().is_some_and(|(shown, _)| shown == id) {
                    self.toast.set(None);
                }
            },
            Duration::from_secs(5),
        );
    }

    pub fn fail(self, error: String) {
        if error.contains("SESSION_EXPIREE") {
            api::stop_player();
            self.logged.set(Some(false));
            self.say(txt("Ta session Spotify a expiré, reconnecte-toi"));
        } else {
            self.say(tr(&error));
        }
    }

    pub fn toggle_panel(self, panel: Panel) {
        self.panel.update(|p| *p = if *p == panel { Panel::None } else { panel });
    }

    // ---- Commandes de lecture ----

    fn is_local(self) -> bool {
        self.remote.get_untracked().is_none() && self.local.get_untracked().is_some()
    }

    fn device(self) -> Vec<(&'static str, String)> {
        let id = self.remote.get_untracked().or(self.local.get_untracked());
        id.map(|id| ("device_id", id)).into_iter().collect()
    }

    /// Commande via l'API, puis relecture de l'etat si l'appareil est externe.
    fn send(self, method: &'static str, path: &'static str, extra: Vec<(&'static str, String)>) {
        spawn_local(async move {
            let mut query = self.device();
            query.extend(extra);
            match api::call(method, path, &query, None).await {
                Ok(_) if !self.is_local() => {
                    TimeoutFuture::new(400).await;
                    self.poll().await;
                }
                Ok(_) => {}
                Err(e) => self.fail(e),
            }
        });
    }

    fn sdk(self, name: &'static str, value: Option<f64>) {
        spawn_local(async move {
            if let Err(e) = api::sdk(name, value).await {
                self.fail(e);
            }
        });
    }

    /// Lance un album ou une playlist, a partir d'un titre si `from` est donne.
    pub fn play_context(self, context: String, from: Option<String>) {
        let mut body = json!({ "context_uri": context });
        if let Some(uri) = from {
            body["offset"] = json!({ "uri": uri });
        }
        self.play(body);
    }

    pub fn play_tracks(self, tracks: &[Track], from: usize) {
        let uris: Vec<&str> = tracks.iter().skip(from).take(100).map(|t| t.uri.as_str()).collect();
        if !uris.is_empty() {
            self.play(json!({ "uris": uris }));
        }
    }

    fn play(self, body: Value) {
        self.together.touch();
        self.launch(body);
    }

    fn launch(self, body: Value) {
        spawn_local(async move {
            let query = self.device();
            let mut result = api::call("PUT", "/me/player/play", &query, Some(body.clone())).await;
            // Juste apres le demarrage, Spotify ne connait pas encore l'appareil.
            if matches!(&result, Err(e) if e.contains("Spotify 404")) {
                TimeoutFuture::new(1000).await;
                result = api::call("PUT", "/me/player/play", &query, Some(body)).await;
            }
            match result {
                Ok(_) if !self.is_local() => {
                    TimeoutFuture::new(500).await;
                    self.poll().await;
                }
                Ok(_) => {}
                Err(e) if e.contains("Spotify 404") => {
                    self.say(txt("Aucun appareil prêt : ouvre l'appli Spotify, puis choisis-la ici"));
                    self.panel.set(Panel::Devices);
                }
                Err(e) => self.fail(e),
            }
        });
    }

    pub fn toggle(self) {
        if self.track.read_untracked().is_none() {
            return;
        }
        self.together.touch();
        if self.is_local() {
            // L'affichage n'attend pas la fin du fondu.
            self.playing.update(|p| *p = !*p);
            self.sdk("togglePlay", None);
        } else {
            let path = if self.playing.get_untracked() { "/me/player/pause" } else { "/me/player/play" };
            self.send("PUT", path, vec![]);
        }
    }

    pub fn next(self) {
        if self.together.steer(self, "next") {
            return;
        }
        self.together.touch();
        if self.is_local() { self.sdk("nextTrack", None) } else { self.send("POST", "/me/player/next", vec![]) }
    }

    pub fn previous(self) {
        if self.position.get_untracked() > 4000.0 {
            return self.seek(0.0);
        }
        if self.together.steer(self, "previous") {
            return;
        }
        self.together.touch();
        if self.is_local() {
            self.sdk("previousTrack", None);
        } else {
            self.send("POST", "/me/player/previous", vec![]);
        }
    }

    pub fn seek(self, ms: f64) {
        self.together.touch();
        let ms = ms.max(0.0).round();
        self.set_position(ms);
        if self.is_local() {
            self.sdk("seek", Some(ms));
        } else {
            self.send("PUT", "/me/player/seek", vec![("position_ms", ms.to_string())]);
        }
    }

    // ---- Pour l'ecoute a plusieurs : sans compter comme un geste ----

    /// Le titre `uri` est celui qu'on entend.
    pub fn hears(self, uri: &str) -> bool {
        self.track.with_untracked(|t| t.as_ref().is_some_and(|t| t.uri == uri)) || self.linked.with_value(|l| l.as_deref() == Some(uri))
    }

    pub fn follow(self, uri: &str, position: f64) {
        self.launch(json!({ "uris": [uri], "position_ms": position.max(0.0).round() as u64 }));
    }

    /// Commande directe au lecteur de Lagon.
    pub fn quiet(self, name: &'static str, value: Option<f64>) {
        if let Some(ms) = value {
            self.set_position(ms);
        }
        self.sdk(name, value.map(|v| v.max(0.0).round()));
    }

    /// Le son revient dans Lagon.
    pub fn play_here(self) {
        self.remote.set(None);
    }

    /// `commit` : fin du glissement. Un appareil externe n'est prevenu qu'a ce moment.
    pub fn set_volume(self, volume: f64, commit: bool) {
        self.volume.set(volume);
        if self.is_local() {
            self.sdk("setVolume", Some(volume));
        } else if commit {
            let percent = (volume * 100.0).round().to_string();
            self.send("PUT", "/me/player/volume", vec![("volume_percent", percent)]);
        }
        if commit {
            theme::store("volume", &volume.to_string());
        }
    }

    pub fn toggle_shuffle(self) {
        let on = !self.shuffle.get_untracked();
        self.shuffle.set(on);
        self.send("PUT", "/me/player/shuffle", vec![("state", on.to_string())]);
    }

    pub fn cycle_repeat(self) {
        let mode = (self.repeat.get_untracked() + 1) % 3;
        self.repeat.set(mode);
        let state = ["off", "context", "track"][mode as usize];
        self.send("PUT", "/me/player/repeat", vec![("state", state.into())]);
    }

    pub fn enqueue(self, track: Track) {
        spawn_local(async move {
            let mut query = self.device();
            query.push(("uri", track.uri));
            match api::call("POST", "/me/player/queue", &query, None).await {
                Ok(_) => self.say(tf("« {} » ajouté à la file", &[&track.name])),
                Err(e) => self.fail(e),
            }
        });
    }

    pub fn set_visual(self, on: bool) {
        theme::store("visual", if on { "1" } else { "0" });
        self.visual.set(on);
    }

    pub fn toggle_like(self) {
        let Some(track) = self.track.get_untracked() else { return };
        let like = !self.liked.get_untracked();
        self.liked.set(like);
        spawn_local(async move {
            let method = if like { "PUT" } else { "DELETE" };
            if let Err(e) = api::call(method, "/me/library", &[("uris", track.uri)], None).await {
                self.liked.set(!like);
                self.fail(e);
            }
        });
    }

    pub fn transfer(self, id: String) {
        self.panel.set(Panel::None);
        spawn_local(async move {
            let body = json!({ "device_ids": [&id], "play": self.playing.get_untracked() });
            match api::call("PUT", "/me/player", &[], Some(body)).await {
                Ok(_) => {
                    let own = self.local.get_untracked().as_ref() == Some(&id);
                    if !own && self.together.inside() {
                        // La synchronisation precise ne marche qu'avec le lecteur de Lagon.
                        self.together.leave(self);
                        self.say(txt("L'écoute à plusieurs se fait dans Lagon : tu l'as quittée"));
                    }
                    self.remote.set((!own).then_some(id));
                    TimeoutFuture::new(600).await;
                    self.poll().await;
                }
                Err(e) => self.fail(e),
            }
        });
    }

    // ---- Etat venant de Spotify ----

    pub fn set_position(self, ms: f64) {
        self.anchor.set_value((ms, now()));
        self.position.set(ms);
        self.jumps.update(|j| *j = j.wrapping_add(1));
    }

    pub fn set_track(self, track: Option<Track>) {
        let same = self.track.with_untracked(|t| t.as_ref().map(|t| &t.uri) == track.as_ref().map(|t| &t.uri));
        if !same {
            self.track.set(track);
        }
    }

    fn on_sdk_state(self, state: Value) {
        if self.remote.read_untracked().is_some() {
            return;
        }
        if state.is_null() {
            self.playing.set(false);
            return;
        }
        self.linked.set_value(state["track"]["linked_from"]["uri"].as_str().map(str::to_string));
        let mut track = Track::parse(&state["track"]);
        if let Some(track) = &mut track {
            track.duration = state["duration"].as_f64().unwrap_or(track.duration);
        }
        self.set_track(track);
        self.playing.set(state["paused"] == false);
        self.set_position(state["position"].as_f64().unwrap_or(0.0));
        self.shuffle.set(state["shuffle"] == true);
        self.repeat.set(state["repeat"].as_u64().unwrap_or(0) as u8);
    }

    async fn poll(self) {
        let state = match api::get("/me/player", &[]).await {
            Ok(state) => state,
            Err(e) => return self.fail(e),
        };
        if self.is_local() {
            return;
        }
        if state.is_null() {
            self.playing.set(false);
            return;
        }
        self.set_track(Track::parse(&state["item"]));
        self.playing.set(state["is_playing"] == true);
        self.set_position(state["progress_ms"].as_f64().unwrap_or(0.0));
        self.shuffle.set(state["shuffle_state"] == true);
        self.repeat.set(match state["repeat_state"].as_str() {
            Some("context") => 1,
            Some("track") => 2,
            _ => 0,
        });
        if let Some(volume) = state["device"]["volume_percent"].as_f64() {
            self.volume.set(volume / 100.0);
        }
    }

    /// Fait avancer la position entre deux nouvelles de Spotify.
    fn clock(self) {
        let _ = set_interval_with_handle(
            move || {
                if self.playing.get_untracked() {
                    let (position, at) = self.anchor.get_value();
                    let end = self.track.with_untracked(|t| t.as_ref().map_or(0.0, |t| t.duration));
                    self.position.set((position + now() - at).min(end));
                }
            },
            Duration::from_millis(100),
        );
    }

    pub fn current_position(self) -> f64 {
        self.jumps.with(|_| ());
        let (position, at) = self.anchor.get_value();
        if self.playing.get() { position + now() - at } else { position }
    }

    pub fn shown_theme(self) -> Theme {
        let tint = self.tint.get();
        self.theme.with(|t| t.tinted(tint))
    }

    // ---- Fenetres, raccourcis, Discord, mises a jour ----

    fn command(self, name: &'static str, args: Value) {
        spawn_local(async move {
            if let Err(e) = api::invoke(name, args).await {
                self.fail(e);
            }
        });
    }

    pub fn open_mini(self) {
        if !api::is_app() {
            return self.say(txt("Le mini-lecteur existe seulement dans l'appli Windows"));
        }
        self.set_full(false);
        self.command("open_mini", json!({}));
    }

    pub fn set_full(self, on: bool) {
        if self.full.get_untracked() == on {
            return;
        }
        if on {
            self.go(Route::Lyrics);
        }
        self.full.set(on);
        self.command("set_fullscreen", json!({ "on": on }));
    }

    /// Action venue d'un raccourci global ou du mini-lecteur.
    fn act(self, action: &str) {
        match action {
            "toggle" => self.toggle(),
            "next" => self.next(),
            "previous" => self.previous(),
            "like" => self.toggle_like(),
            "louder" => self.set_volume((self.volume.get_untracked() + 0.05).min(1.0), true),
            "quieter" => self.set_volume((self.volume.get_untracked() - 0.05).max(0.0), true),
            "mini" if self.mini.get_untracked() => self.command("close_mini", json!({})),
            "mini" => self.open_mini(),
            // Le mini-lecteur vient de s'ouvrir et attend l'etat.
            "hello" => {
                self.mini.set(false);
                self.mini.set(true);
            }
            _ => {}
        }
    }

    fn desktop(self) {
        listen(self, "remote-action", |app, v| app.act(v.as_str().unwrap_or_default()));
        listen(self, "mini-closed", |app, _| app.mini.set(false));
        api::forward("remote-action");
        api::forward("mini-closed");

        Effect::new(move |_| {
            if self.mini.get() {
                api::send("mini", "mini-state", &mini::snapshot(self).to_string());
            }
        });
        Effect::new(move |_| {
            let list = self.shortcuts.get();
            if let Ok(json) = serde_json::to_string(&list) {
                theme::store("shortcuts", &json);
            }
            let list: Vec<_> = list.into_iter().filter(|(_, keys)| !keys.is_empty()).collect();
            spawn_local(async move {
                match api::invoke("set_shortcuts", json!({ "list": list })).await {
                    Ok(v) => self.refused.set(serde_json::from_value(v).unwrap_or_default()),
                    Err(e) => self.fail(e),
                }
            });
        });
        Effect::new(move |_| {
            if let Ok(json) = self.eq.with(serde_json::to_string) {
                if !self.eq.with(|e| e.dj) {
                    theme::store("eq", &json);
                }
                api::set_equalizer(&json);
            }
        });
        // Couleurs de la pochette.
        Effect::new(move |_| {
            let on = self.theme.with(|t| t.auto);
            let Some(track) = self.track.get().filter(|_| on) else { return self.tint.set(None) };
            spawn_local(async move {
                let tint = api::pixels(&track.thumb).await.and_then(|p| color::tint(&p));
                if self.is_current(&track) {
                    self.tint.set(tint);
                }
            });
        });
        self.start_discord();
        set_timeout(move || self.check_update(false), Duration::from_secs(4));
        // Lagon reste souvent ouvert des heures : on regarde aussi de temps en temps.
        let _ = set_interval_with_handle(
            move || {
                if !self.updating.get_untracked() && self.update.read_untracked().is_none() {
                    self.check_update(false);
                }
            },
            Duration::from_secs(20 * 60),
        );
    }

    fn start_discord(self) {
        // Un saut ou une pause change les heures affichees. On attend une
        // seconde de calme : Discord limite les changements rapproches.
        let turn = StoredValue::new(0u32);
        let used = StoredValue::new(false);
        Effect::new(move |_| {
            let on = self.discord.get();
            let track = self.track.get();
            let playing = self.playing.get();
            let position = self.current_position();
            turn.update_value(|t| *t += 1);
            let mine = turn.get_value();
            if !on && !used.get_value() {
                return;
            }
            used.set_value(on);
            let start = (js_sys::Date::now() - position) / 1000.0;
            let song = track.filter(|_| on && playing).map(|t| json!({
                "title": t.name, "artists": t.artists(), "album": t.album, "cover": t.cover,
                "url": format!("https://open.spotify.com/track/{}", t.uri.rsplit(':').next().unwrap_or_default()),
                "button": Some(txt("Ouvrir dans Spotify")).filter(|b| b.len() <= 32).unwrap_or("Spotify"), "start": start as i64, "end": (start + t.duration / 1000.0) as i64,
            }));
            spawn_local(async move {
                TimeoutFuture::new(1000).await;
                if turn.get_value() == mine {
                    let _ = api::invoke("discord", json!({ "song": song })).await;
                }
            });
        });
    }

    /// `loud` : demande par l'utilisateur, donc on repond toujours.
    pub fn check_update(self, loud: bool) {
        spawn_local(async move {
            match api::invoke("check_update", json!({})).await {
                Ok(v) => {
                    let version = v.as_str().map(str::to_string);
                    if version.is_none() && loud {
                        self.say(txt("Lagon est à jour"));
                    }
                    self.update.set(version);
                }
                Err(_) if loud => self.say(txt("Impossible de vérifier les mises à jour pour l'instant")),
                Err(_) => {}
            }
        });
    }

    pub fn install_update(self) {
        self.updating.set(true);
        spawn_local(async move {
            if let Err(e) = api::invoke("install_update", json!({})).await {
                self.updating.set(false);
                self.update_failed.set(true);
                self.say(tf("La mise à jour a échoué : {}", &[&tr(&e)]));
            }
        });
    }

    pub fn download_update(self) {
        self.command("open_release", json!({}));
    }

    /// Fenetre du mini-lecteur : elle affiche l'etat recu, rien d'autre.
    pub fn start_mini(self) {
        listen(self, "mini-state", mini::receive);
        api::forward("mini-state");
        self.clock();
        // Laisse le temps a l'ecoute de se mettre en place.
        set_timeout(|| api::send("main", "remote-action", "\"hello\""), Duration::from_millis(150));
    }

    /// Branche les evenements du lecteur, l'horloge et les effets globaux.
    pub fn start(self) {
        listen(self, "sp-ready", |app, v| app.local.set(v["device_id"].as_str().map(str::to_string)));
        listen(self, "sp-state", App::on_sdk_state);
        listen(self, "sp-error", |app, v| app.fail(v["message"].as_str().unwrap_or(txt("Erreur du lecteur")).into()));
        listen(self, "eq-status", |app, v| {
            let status = v.as_str().unwrap_or_default();
            app.eq_live.set(status == "active");
            if status == "silent" {
                // Mieux vaut le son sans egaliseur que l'inverse.
                app.eq.update(|e| e.on = false);
                app.set_visual(false);
                api::stop_player();
                api::start_player(app.volume.get_untracked());
                app.say(txt("L'égaliseur et le visualiseur coupaient le son : ils sont désactivés, relance ton titre"));
            }
        });
        listen(self, "sp-fail", |app, v| {
            app.local.set(None);
            app.say(match v["type"].as_str() {
                Some("account_error") => txt("Spotify Premium est nécessaire pour écouter ici"),
                Some("authentication_error") => txt("Spotify a refusé le lecteur, reconnecte-toi"),
                _ => txt("Le son ne peut pas sortir d'ici : ouvre l'appli Spotify, je la piloterai"),
            });
        });

        self.clock();
        self.desktop();
        self.social.start(self);
        self.together.start(self);
        // Un appareil externe ne previent pas : on le consulte.
        let _ = set_interval_with_handle(
            move || {
                if self.logged.get_untracked() == Some(true) && !self.is_local() {
                    spawn_local(self.poll());
                }
            },
            Duration::from_secs(4),
        );

        Effect::new(move |_| {
            let tint = self.tint.get();
            self.theme.with(|t| theme::apply(t, tint, true));
        });
        Effect::new(move |_| {
            if self.logged.get() == Some(true) {
                api::start_player(self.volume.get_untracked());
            }
        });
        Effect::new(move |_| {
            let Some(track) = self.track.get() else { return };
            spawn_local(async move {
                let result = api::get("/me/library/contains", &[("uris", track.uri.clone())]).await;
                if self.is_current(&track) {
                    self.liked.set(result.is_ok_and(|v| v[0] == true));
                }
            });
        });
        Effect::new(move |_| {
            let on = self.words_on.get();
            let track = self.track.get();
            match track {
                Some(track) => self.load_words(track, on),
                None => self.words.set(Words::Off),
            }
        });
        spawn_local(async move {
            match api::invoke("restore", json!({})).await {
                Ok(ok) => self.logged.set(Some(ok == true)),
                Err(e) => {
                    self.logged.set(Some(false));
                    self.fail(e);
                }
            }
        });
    }

    pub fn is_current(self, track: &Track) -> bool {
        self.track.with_untracked(|t| t.as_ref().is_some_and(|t| t.uri == track.uri))
    }

    pub fn refresh_words(self, track: &Track) {
        if self.is_current(track) {
            self.load_words(track.clone(), self.words_on.get_untracked());
        }
    }

    /// Les paroles de l'utilisateur passent avant celles de LRCLIB.
    fn load_words(self, track: Track, online: bool) {
        if let Some(words) = words::saved(&track) {
            return self.words.set(words);
        }
        if !online {
            return self.words.set(Words::Off);
        }
        self.words.set(Words::Loading);
        spawn_local(async move {
            let artist = track.people.first().map(|(_, name)| name.as_str()).unwrap_or_default();
            let args = json!({
                "track": track.name, "artist": artist, "album": track.album,
                "seconds": (track.duration / 1000.0).round() as u32,
            });
            let result = api::invoke("lyrics", args).await;
            // Entre-temps, l'utilisateur a pu enregistrer les siennes.
            if !self.is_current(&track) || !self.words_on.get_untracked() || words::saved(&track).is_some() {
                return;
            }
            self.words.set(match result {
                Err(e) => Words::Failed(e),
                Ok(v) if v["instrumental"] == true => Words::Instrumental,
                Ok(v) => {
                    let lines = v["synced_lyrics"].as_str().map(lrc::parse).unwrap_or_default();
                    if !lines.is_empty() {
                        Words::Synced(lines)
                    } else if let Some(text) = v["plain_lyrics"].as_str().filter(|t| !t.is_empty()) {
                        Words::Plain(text.to_string())
                    } else {
                        Words::Missing
                    }
                }
            });
        });
    }
}
