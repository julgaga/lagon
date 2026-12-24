//! Ecouter ensemble : chacun joue la musique avec son propre compte Spotify, et
//! le relais ne transmet que le titre, la position et la pause.

use gloo_timers::future::TimeoutFuture;
use leptos::{prelude::*, task::spawn_local};
use serde::Deserialize;
use serde_json::json;

use crate::{
    friends::{named, Face},
    i18n::{tf, txt},
    pages::Icon,
    social::{call, readable, Link, Person, Social},
    state::{now, App, Panel, Route},
};

/// Ecart audible entre deux personnes : en dessous, on n'y touche pas.
const LOOSE: f64 = 250.0;
/// Retard a partir duquel celui qui mene recale les autres sur lui.
const STEP: f64 = 400.0;
/// Au-dela, c'est un vrai saut et non un simple retard.
const JUMP: f64 = 1500.0;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Playing {
    uri: String,
    playing: bool,
    position: f64,
    /// Heure du relais a laquelle `position` etait vraie.
    at: f64,
    by: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Ask {
    n: u64,
    action: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Room {
    room: String,
    /// Celui dont la file d'attente fait avancer la musique.
    lead: String,
    seq: u64,
    pub members: Vec<Person>,
    invited: Vec<Person>,
    ask: Ask,
    state: Option<Playing>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Invite {
    room: String,
    from: Person,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tune {
    Settling,
    Synced,
    /// Ce titre ne se lance pas ici.
    Stuck,
}

/// Correction en cours, pour apprendre combien de temps elle prend.
#[derive(Clone, Copy, PartialEq)]
enum Fix {
    Start,
    Seek,
}

/// Ce qu'il faut faire pour rejoindre les autres.
#[derive(Debug, PartialEq)]
enum Step {
    Fine,
    Wait,
    /// Un geste d'ici a raconter aux autres.
    Tell,
    Start(f64),
    Resume,
    Pause,
    Seek(f64),
}

/// Ce qu'on entend ici, a l'instant.
struct Here {
    same: bool,
    playing: bool,
    position: f64,
    /// Duree du titre commun, infinie si on ne l'a pas encore eu ici.
    duration: f64,
    lead: bool,
    /// Deja cale sur le dernier etat recu.
    settled: bool,
    /// Deja en lecture ou en pause comme demande : un changement vient d'ici.
    agreed: bool,
    /// Un bouton vient d'etre touche.
    intent: bool,
}

/// `server` : heure estimee du relais.
fn decide(here: &Here, wanted: &Playing, server: f64) -> Step {
    let target = if wanted.playing { wanted.position + (server - wanted.at).max(0.0) } else { wanted.position };
    let drift = here.position - target;
    // Celui qui mene fait foi : meme un petit retard chez lui se dit aux autres.
    let jump = if here.lead && here.settled { STEP } else { JUMP };
    let differs = !here.same || here.playing != wanted.playing || drift.abs() > jump;
    // Fin du titre : celui qui mene va annoncer la suite.
    let ending = wanted.playing && target > here.duration - 700.0;
    if here.intent {
        return if differs { Step::Tell } else { Step::Wait };
    }
    // La pause d'une touche du clavier ou d'un casque compte aussi.
    let toggled = here.agreed && here.same && here.playing != wanted.playing && !ending;
    if toggled || (here.lead && here.settled && differs) {
        return Step::Tell;
    }
    if ending {
        return Step::Wait;
    }
    if !here.same {
        return Step::Start(target);
    }
    if here.playing != wanted.playing {
        return if wanted.playing { Step::Resume } else { Step::Pause };
    }
    let limit = if wanted.playing { LOOSE } else { STEP };
    if here.lead && here.settled {
        return Step::Fine;
    }
    if drift.abs() > limit { Step::Seek(target) } else { Step::Fine }
}

#[derive(Clone, Copy)]
pub struct Together {
    pub room: RwSignal<Option<Room>>,
    pub invites: RwSignal<Vec<Invite>>,
    pub tune: RwSignal<Tune>,
    /// Heure du relais moins horloge de la page ; `None` tant qu'elle est inconnue.
    offset: StoredValue<Option<f64>>,
    /// Fin de validite du dernier geste.
    intent: StoredValue<f64>,
    /// Pas de nouvelle correction avant cette heure.
    hold: StoredValue<f64>,
    fix: StoredValue<Option<Fix>>,
    /// Retards appris : lancer un titre, et sauter dans un titre.
    lags: StoredValue<(f64, f64)>,
    settled: StoredValue<u64>,
    agreed: StoredValue<u64>,
    /// Pauses vues d'affilee sans bouton : une seule peut etre un titre qui charge.
    doubt: StoredValue<u32>,
    asked: StoredValue<u64>,
    tries: StoredValue<u32>,
    telling: StoredValue<bool>,
    /// Dernier titre commun entendu ici, et sa duree.
    length: StoredValue<(String, f64)>,
}

impl Together {
    pub fn new() -> Self {
        Self {
            room: RwSignal::new(None),
            invites: RwSignal::new(Vec::new()),
            tune: RwSignal::new(Tune::Settling),
            offset: StoredValue::new(None),
            intent: StoredValue::new(0.0),
            hold: StoredValue::new(0.0),
            fix: StoredValue::new(None),
            lags: StoredValue::new((500.0, 120.0)),
            settled: StoredValue::new(0),
            agreed: StoredValue::new(0),
            doubt: StoredValue::new(0),
            asked: StoredValue::new(0),
            tries: StoredValue::new(0),
            telling: StoredValue::new(false),
            length: StoredValue::new(Default::default()),
        }
    }

    pub fn start(self, app: App) {
        let _ = set_interval_with_handle(move || self.tick(app), std::time::Duration::from_millis(400));
        // L'horloge du PC derive : on la recale de temps en temps.
        let inside = Memo::new(move |_| self.room.with(|r| r.as_ref().map(|r| r.room.clone())));
        Effect::new(move |_| {
            let Some(room) = inside.get() else { return };
            spawn_local(async move {
                while self.room.with_untracked(|r| r.as_ref().is_some_and(|r| r.room == room)) {
                    self.set_clock().await;
                    TimeoutFuture::new(if self.offset.get_value().is_some() { 60_000 } else { 3000 }).await;
                }
            });
        });
    }

    /// Le plus court de plusieurs allers-retours donne l'heure la plus juste.
    async fn set_clock(self) {
        let mut best = None::<(f64, f64)>;
        for _ in 0..5 {
            let before = now();
            let Ok(v) = call("GET", "/listen/clock", None).await else { continue };
            let after = now();
            if let Some(server) = v["now"].as_f64() {
                let trip = after - before;
                if best.is_none_or(|(t, _)| trip < t) {
                    best = Some((trip, server - (before + after) / 2.0));
                }
            }
        }
        if let Some((_, offset)) = best {
            self.offset.set_value(Some(offset));
        }
    }

    pub fn inside(self) -> bool {
        self.room.read_untracked().is_some()
    }

    /// Deja dans l'ecoute, ou invite.
    pub fn has(self, friend: &str) -> bool {
        self.room.with(|r| r.as_ref().is_some_and(|r| r.members.iter().chain(&r.invited).any(|p| p.id == friend)))
    }

    fn me(app: App) -> String {
        app.social.me.with_untracked(|m| m.as_ref().map(|m| m.id.clone()).unwrap_or_default())
    }

    // ---- Gestes ----

    /// L'utilisateur vient de toucher a la musique.
    pub fn touch(self) {
        if self.inside() {
            self.intent.set_value(now() + 6000.0);
            self.tries.set_value(0);
        }
    }

    /// « Suivant » et « precedent » se jouent chez celui qui a la file d'attente.
    /// `true` : la demande est partie, rien a faire ici.
    pub fn steer(self, app: App, action: &'static str) -> bool {
        let me = Self::me(app);
        if self.room.with_untracked(|r| r.as_ref().is_none_or(|r| r.lead == me || r.state.is_none())) {
            return false;
        }
        spawn_local(async move {
            if let Err(e) = call("POST", "/listen/ask", Some(json!({ "action": action }))).await {
                app.say(readable(e));
            }
        });
        true
    }

    pub fn invite(self, app: App, friend: String) {
        spawn_local(async move {
            match call("POST", "/listen/invite", Some(json!({ "id": friend }))).await {
                Ok(v) => {
                    self.enter(app, serde_json::from_value(v).ok());
                    app.say(txt("Invitation envoyée"));
                }
                Err(e) => app.say(readable(e)),
            }
        });
    }

    fn answer(self, app: App, room: String, yes: bool) {
        self.invites.update(|l| l.retain(|i| i.room != room));
        spawn_local(async move {
            let path = if yes { "/listen/join" } else { "/listen/decline" };
            match call("POST", path, Some(json!({ "room": room }))).await {
                Ok(v) if yes => {
                    app.play_here();
                    self.enter(app, serde_json::from_value(v).ok());
                }
                Ok(_) => {}
                Err(e) => app.say(readable(e)),
            }
        });
    }

    pub fn leave(self, app: App) {
        if !self.inside() {
            return;
        }
        self.enter(app, None);
        if app.panel.get_untracked() == Panel::Together {
            app.panel.set(Panel::None);
        }
        spawn_local(async move {
            let _ = call("POST", "/listen/leave", Some(json!({}))).await;
        });
    }

    // ---- Nouvelles du relais ----

    pub fn receive(self, app: App, room: Option<Room>, invites: Vec<Invite>) {
        if self.invites.with_untracked(|old| *old != invites) {
            self.invites.set(invites);
        }
        let had = self.inside();
        if had && room.is_none() {
            app.say(txt("L'écoute à plusieurs est terminée"));
            if app.panel.get_untracked() == Panel::Together {
                app.panel.set(Panel::None);
            }
        }
        self.enter(app, room);
    }

    fn enter(self, app: App, room: Option<Room>) {
        let old = self.room.get_untracked();
        if old == room {
            return;
        }
        let me = Self::me(app);
        match (&old, &room) {
            (Some(old), Some(new)) if old.room == new.room => {
                // Deux reponses peuvent se croiser.
                if new.seq < old.seq {
                    return;
                }
                self.tell_changes(app, old, new, &me);
                if new.lead == me && new.ask.n > self.asked.get_value() {
                    self.asked.set_value(new.ask.n);
                    if new.ask.action == "next" { app.next() } else { app.previous() }
                }
                self.asked.update_value(|n| *n = (*n).max(new.ask.n));
            }
            (_, Some(new)) => {
                self.asked.set_value(new.ask.n);
                self.settled.set_value(0);
                self.agreed.set_value(0);
                self.intent.set_value(0.0);
                self.tune.set(Tune::Settling);
            }
            _ => {}
        }
        if old.as_ref().map(|r| r.seq) != room.as_ref().map(|r| r.seq) {
            self.tries.set_value(0);
        }
        self.room.set(room);
        self.tick(app);
    }

    /// Dit ce que les autres viennent de faire.
    fn tell_changes(self, app: App, old: &Room, new: &Room, me: &str) {
        let name = |id: &str| new.members.iter().find(|p| p.id == id).map(|p| named(&p.name)).unwrap_or_default();
        for p in new.members.iter().filter(|p| !old.members.contains(p) && p.id != me) {
            app.say(tf("{} écoute avec toi", &[&named(&p.name)]));
        }
        for p in old.members.iter().filter(|p| !new.members.iter().any(|n| n.id == p.id)) {
            app.say(tf("{} a quitté l'écoute", &[&named(&p.name)]));
        }
        if let (Some(a), Some(b)) = (&old.state, &new.state) {
            if b.by != me && a.uri == b.uri && a.playing != b.playing {
                let who = name(&b.by);
                app.say(if b.playing { tf("{} relance la musique", &[&who]) } else { tf("{} a mis en pause", &[&who]) });
            } else if b.by != me && a.uri != b.uri && old.lead != new.lead {
                app.say(tf("{} choisit la musique", &[&name(&b.by)]));
            }
        }
    }

    // ---- Synchronisation ----

    fn tick(self, app: App) {
        let time = now();
        let (Some(room), Some(offset)) = (self.room.get_untracked(), self.offset.get_value()) else { return };
        if let Some(wanted) = &room.state {
            if app.hears(&wanted.uri) && app.playing.get_untracked() == wanted.playing {
                self.agreed.set_value(room.seq);
            }
        }
        if self.telling.get_value() || time < self.hold.get_value() {
            return;
        }
        let lead = room.lead == Self::me(app);
        let Some(wanted) = room.state else {
            // Personne n'a encore rien annonce : celui qui invite commence.
            if lead && app.track.read_untracked().is_some() {
                self.tell(app, room.seq, true, true);
            }
            return;
        };
        let same = app.hears(&wanted.uri);
        if same {
            let duration = app.track.with_untracked(|t| t.as_ref().map_or(0.0, |t| t.duration));
            self.length.set_value((wanted.uri.clone(), duration));
        }
        let here = Here {
            same,
            playing: app.playing.get_untracked(),
            position: untrack(|| app.current_position()),
            duration: self.length.with_value(|(uri, ms)| if *uri == wanted.uri { *ms } else { f64::INFINITY }),
            lead,
            settled: self.settled.get_value() == room.seq,
            agreed: self.agreed.get_value() == room.seq,
            intent: time < self.intent.get_value(),
        };
        let server = time + offset;
        let step = decide(&here, &wanted, server);
        // La correction precedente a-t-elle vise juste ?
        if let Some(fix) = self.fix.try_update_value(Option::take).flatten().filter(|_| here.same && here.playing && wanted.playing) {
            let drift = here.position - (wanted.position + server - wanted.at);
            if drift.abs() < 3000.0 {
                self.lags.update_value(|(start, seek)| {
                    let lag = if fix == Fix::Start { start } else { seek };
                    *lag = (*lag - drift * 0.7).clamp(0.0, 2500.0);
                });
            }
        }
        if step == Step::Tell && !here.intent && !here.playing && wanted.playing {
            self.doubt.update_value(|n| *n += 1);
            if self.doubt.get_value() < 3 {
                return;
            }
        }
        self.doubt.set_value(0);
        let wait = |ms: f64| self.hold.set_value(time + ms);
        match step {
            Step::Fine => {
                self.settled.set_value(room.seq);
                self.tries.set_value(0);
                self.set_tune(Tune::Synced);
            }
            Step::Wait => {}
            Step::Tell => {
                // Changer de titre, c'est prendre la main sur la suite.
                self.tell(app, room.seq, lead || !here.same, here.intent);
            }
            Step::Start(target) => {
                if self.tries.get_value() >= 3 {
                    return self.set_tune(Tune::Stuck);
                }
                self.tries.update_value(|n| *n += 1);
                self.set_tune(Tune::Settling);
                self.fix.set_value(Some(Fix::Start));
                wait(3000.0);
                app.follow(&wanted.uri, target + if wanted.playing { self.lags.get_value().0 } else { 0.0 });
            }
            Step::Resume | Step::Pause => {
                self.set_tune(Tune::Settling);
                wait(700.0);
                app.quiet(if step == Step::Resume { "resume" } else { "pause" }, None);
            }
            Step::Seek(target) => {
                self.set_tune(Tune::Settling);
                self.fix.set_value(Some(Fix::Seek));
                wait(if wanted.playing { 1600.0 } else { 600.0 });
                app.quiet("seek", Some(target + if wanted.playing { self.lags.get_value().1 } else { 0.0 }));
            }
        }
    }

    fn set_tune(self, tune: Tune) {
        if self.tune.get_untracked() != tune {
            self.tune.set(tune);
        }
    }

    /// Annonce ce qu'on entend ici.
    fn tell(self, app: App, seq: u64, lead: bool, forced: bool) {
        let Some(uri) = app.track.with_untracked(|t| t.as_ref().map(|t| t.uri.clone())) else { return };
        let position = untrack(|| app.current_position());
        let at = (now() + self.offset.get_value().unwrap_or(0.0)).round() as i64;
        let body = json!({
            "seq": seq, "uri": uri, "playing": app.playing.get_untracked(), "position": position, "at": at, "lead": lead, "forced": forced,
        });
        self.telling.set_value(true);
        self.intent.set_value(0.0);
        spawn_local(async move {
            let result = call("POST", "/listen/state", Some(body)).await;
            self.telling.set_value(false);
            match result {
                Ok(v) => {
                    if let Ok(room) = serde_json::from_value::<Room>(v) {
                        // Si l'annonce a ete ecartee, il faut se caler sur les autres.
                        if room.seq == seq + 1 && room.state.as_ref().is_some_and(|s| s.by == Self::me(app)) {
                            self.settled.set_value(room.seq);
                            self.set_tune(Tune::Synced);
                        }
                        self.enter(app, Some(room));
                    }
                }
                Err(_) => self.hold.set_value(now() + 2000.0),
            }
        });
    }
}

// ---- Affichage ----

#[component]
pub fn Invites() -> impl IntoView {
    let app = crate::state::app();
    let together = app.together;
    move || together.invites.get().into_iter().next().map(|invite| {
        let (yes, no) = (invite.room.clone(), invite.room);
        view! {
            <aside class="update invite glass" data-glass="" role="status">
                <Face id=invite.from.id name=invite.from.name.clone() online=true/>
                <span>{tf("{} t'invite à écouter ensemble", &[&named(&invite.from.name)])}<small>{txt("Vous entendrez et commanderez la même musique")}</small></span>
                <button class="primary" on:click=move |_| together.answer(app, yes.clone(), true)>{txt("Rejoindre")}</button>
                <button class="soft" on:click=move |_| together.answer(app, no.clone(), false)>{txt("Non")}</button>
            </aside>
        }
    })
}

/// Bulle au-dessus du lecteur, tant qu'on ecoute a plusieurs.
#[component]
pub fn Bubble() -> impl IntoView {
    let app = crate::state::app();
    let together = app.together;
    let inside = Memo::new(move |_| together.room.with(Option::is_some));
    let people = Memo::new(move |_| together.room.with(|r| r.as_ref().map(|r| r.members.clone()).unwrap_or_default()));
    let label = move || match (people.with(Vec::len), together.tune.get()) {
        (0 | 1, _) => txt("En attente de tes amis…"),
        (_, Tune::Synced) => txt("Vous écoutez ensemble"),
        (_, Tune::Settling) => txt("On se cale…"),
        (_, Tune::Stuck) => txt("Ce titre ne se lance pas chez toi"),
    };
    move || inside.get().then(|| view! {
        <button class="together-bubble glass" data-glass="" class:synced={move || together.tune.get() == Tune::Synced && people.with(Vec::len) > 1}
            on:click=move |_| app.toggle_panel(Panel::Together)>
            <span class="faces">
                <For each=move || people.get().into_iter().take(4) key=|p| p.id.clone() let(p)>
                    <Face id=p.id name=p.name/>
                </For>
            </span>
            <span aria-live="polite">{label}</span>
            <i class="waves" class:paused=move || !app.playing.get() aria-hidden="true"><b></b><b></b><b></b></i>
        </button>
    })
}

#[component]
pub fn TogetherPanel() -> impl IntoView {
    let app = crate::state::app();
    let (together, social): (Together, Social) = (app.together, app.social);
    let room = move || together.room.get();
    let me = move || social.me.with(|m| m.as_ref().map(|m| m.id.clone()).unwrap_or_default());
    let line = |p: Person, sub: &'static str| view! {
        <div class="mini rise"><Face id=p.id name=p.name.clone()/><div class="now"><strong>{named(&p.name)}</strong><span>{sub}</span></div></div>
    };
    let members = move || room().map(|r| {
        let lead = r.lead.clone();
        let here = r.members.into_iter().map(|p| {
            let sub = match (p.id == me(), p.id == lead) {
                (true, true) => txt("Toi, tu mènes la musique"),
                (true, false) => txt("Toi"),
                (false, true) => txt("Mène la musique"),
                _ => txt("Écoute avec toi"),
            };
            line(p, sub)
        }).collect_view();
        view! { {here}{r.invited.into_iter().map(|p| line(p, txt("Invitation envoyée"))).collect_view()} }
    });
    let free = Memo::new(move |_| {
        let busy: Vec<String> = room().map(|r| r.members.into_iter().chain(r.invited).map(|p| p.id).collect()).unwrap_or_default();
        social.friends.with(|f| f.iter().filter(|f| f.online && !busy.contains(&f.id)).map(|f| Person { id: f.id.clone(), name: f.name.clone() }).collect::<Vec<_>>())
    });
    let ready = Memo::new(move |_| social.on.get() == Some(true) && social.link.get() == Link::On);
    view! {
        <aside class="panel together glass" data-glass="" aria-label=txt("Écouter ensemble")>
            <h2>{txt("Écouter ensemble")}</h2>
            {move || room().is_none().then(|| view! {
                <p class="muted">{txt("La même musique, au même moment, chacun avec son compte Spotify Premium. Tout le monde peut mettre en pause, passer au titre suivant ou en choisir un autre.")}</p>
            })}
            {members}
            {move || if !ready.get() {
                view! {
                    <p class="muted">{txt("Active d'abord la page Amis.")}</p>
                    <button class="soft" on:click=move |_| { app.set_full(false); app.go(Route::Friends) }>{txt("Ouvrir la page Amis")}</button>
                }.into_any()
            } else if free.with(Vec::is_empty) {
                view! { <p class="muted">{txt("Aucun autre ami en ligne pour l'instant.")}</p> }.into_any()
            } else {
                view! {
                    <h3 class="panel-sub">{txt("Inviter")}</h3>
                    {free.get().into_iter().enumerate().map(|(i, p)| {
                        let id = p.id.clone();
                        view! {
                            <button class="mini rise" style:--i=i.to_string() on:click=move |_| together.invite(app, id.clone())>
                                <Face id=p.id name=p.name.clone() online=true/>
                                <div class="now"><strong>{named(&p.name)}</strong><span>{txt("En ligne")}</span></div>
                                <Icon name="add"/>
                            </button>
                        }
                    }).collect_view()}
                }.into_any()
            }}
            {move || room().is_some().then(|| view! {
                <button class="soft leave" on:click=move |_| together.leave(app)>{txt("Quitter l'écoute")}</button>
            })}
        </aside>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wanted(playing: bool) -> Playing {
        Playing { uri: "u".into(), playing, position: 10_000.0, at: 1000.0, by: "a".into() }
    }
    fn here(position: f64) -> Here {
        Here { same: true, playing: true, position, duration: 200_000.0, lead: false, settled: true, agreed: true, intent: false }
    }

    #[test]
    fn se_cale_sur_les_autres() {
        // A l'heure 3000, le titre en est a 12 secondes.
        assert_eq!(decide(&here(12_200.0), &wanted(true), 3000.0), Step::Fine);
        assert_eq!(decide(&here(12_600.0), &wanted(true), 3000.0), Step::Seek(12_000.0));
        assert_eq!(decide(&Here { same: false, ..here(0.0) }, &wanted(true), 3000.0), Step::Start(12_000.0));
        assert_eq!(decide(&Here { settled: false, agreed: false, ..here(12_000.0) }, &wanted(false), 3000.0), Step::Pause);
        assert_eq!(decide(&Here { settled: false, agreed: false, playing: false, ..here(12_000.0) }, &wanted(true), 3000.0), Step::Resume);
    }

    #[test]
    fn raconte_ses_gestes() {
        let paused = || Here { playing: false, ..here(12_000.0) };
        assert_eq!(decide(&Here { intent: true, ..paused() }, &wanted(true), 3000.0), Step::Tell);
        // Touche pause d'un casque, sans passer par Lagon.
        assert_eq!(decide(&paused(), &wanted(true), 3000.0), Step::Tell);
        // Meme avant d'etre cale a la milliseconde.
        assert_eq!(decide(&Here { settled: false, ..paused() }, &wanted(true), 3000.0), Step::Tell);
        // Le geste n'a pas encore d'effet : on ne le corrige pas.
        assert_eq!(decide(&Here { intent: true, ..here(12_100.0) }, &wanted(true), 3000.0), Step::Wait);
        // Enchainement chez celui qui mene ; chez un autre, on revient au titre commun.
        let other = || Here { same: false, ..here(0.0) };
        assert_eq!(decide(&Here { lead: true, ..other() }, &wanted(true), 3000.0), Step::Tell);
        assert_eq!(decide(&other(), &wanted(true), 3000.0), Step::Start(12_000.0));
        // Celui qui mene annonce ses retards, mais se cale d'abord sur le geste d'un autre.
        assert_eq!(decide(&Here { lead: true, ..here(11_500.0) }, &wanted(true), 3000.0), Step::Tell);
        assert_eq!(decide(&Here { lead: true, ..here(11_700.0) }, &wanted(true), 3000.0), Step::Fine);
        assert_eq!(decide(&Here { lead: true, settled: false, ..here(11_000.0) }, &wanted(true), 3000.0), Step::Seek(12_000.0));
    }

    #[test]
    fn attend_la_suite_a_la_fin() {
        let end = Here { playing: false, duration: 12_300.0, ..here(0.0) };
        assert_eq!(decide(&end, &wanted(true), 3000.0), Step::Wait);
        // Spotify a enchaine tout seul sur autre chose : on ne relance pas l'ancien.
        assert_eq!(decide(&Here { same: false, playing: true, ..end }, &wanted(true), 3000.0), Step::Wait);
        let end = Here { playing: false, duration: 12_300.0, ..here(0.0) };
        // Chez celui qui mene, la fin de sa file se dit aux autres.
        assert_eq!(decide(&Here { lead: true, ..end }, &wanted(true), 3000.0), Step::Tell);
    }
}
