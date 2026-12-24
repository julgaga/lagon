//! Amis et messages : l'etat, et l'echange avec le relais.

use std::collections::HashMap;

use gloo_timers::future::TimeoutFuture;
use leptos::{prelude::*, task::spawn_local};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    i18n::{tf, tr, txt},
    api::{self, Card, Kind, Track},
    peek,
    state::{App, Route},
    theme,
    together::{Invite, Room},
};

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Person {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Friend {
    pub id: String,
    pub name: String,
    pub online: bool,
    pub unread: u32,
    pub last: Option<Message>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Message {
    pub id: i64,
    pub from: String,
    pub to: String,
    pub kind: String,
    pub body: Value,
    pub at: f64,
    pub nonce: String,
}

/// Message pas encore confirme par le relais.
#[derive(Clone, PartialEq)]
pub struct Pending {
    pub message: Message,
    pub failed: bool,
}

#[derive(Clone, Default)]
pub struct Chat {
    pub messages: Vec<Message>,
    /// L'historique a ete demande au moins une fois.
    pub loaded: bool,
    pub more: bool,
    pub busy: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Link {
    Connecting,
    On,
    Off,
    /// Le relais ne connait plus notre ID.
    Lost,
}

/// Musique a envoyer a quelqu'un.
#[derive(Clone, PartialEq)]
pub enum Shared {
    Track(Track),
    List(Card),
}

impl Shared {
    pub fn body(&self) -> (&'static str, Value) {
        match self {
            Shared::Track(t) => ("track", serde_json::to_value(t).unwrap_or_default()),
            Shared::List(c) => {
                let kind = if c.kind == Kind::Album { "album" } else { "playlist" };
                (kind, json!({ "id": c.id, "name": c.name, "sub": c.sub, "cover": c.cover }))
            }
        }
    }
}

#[derive(Deserialize)]
struct View {
    rev: u64,
    me: Person,
    friends: Vec<Friend>,
    incoming: Vec<Person>,
    outgoing: Vec<Person>,
    messages: Vec<Message>,
    last: i64,
    more: bool,
    /// Absents d'un relais plus ancien.
    #[serde(default)]
    listen: Option<Room>,
    #[serde(default)]
    invites: Vec<Invite>,
}

#[derive(Clone, Copy)]
pub struct Social {
    /// Choix de l'utilisateur ; `None` tant qu'on ne le connait pas. Rien ne part
    /// vers le relais avant `Some(true)`.
    pub on: RwSignal<Option<bool>>,
    pub me: RwSignal<Option<Person>>,
    pub friends: RwSignal<Vec<Friend>>,
    pub incoming: RwSignal<Vec<Person>>,
    pub outgoing: RwSignal<Vec<Person>>,
    pub chats: RwSignal<HashMap<String, Chat>>,
    pub outbox: RwSignal<Vec<Pending>>,
    pub open: RwSignal<Option<String>>,
    pub link: RwSignal<Link>,
    pub sharing: RwSignal<Option<Shared>>,
    focused: RwSignal<bool>,
    started: StoredValue<bool>,
    sending: StoredValue<bool>,
    /// Compte en cours d'effacement : l'ancien ID va etre refuse, c'est normal.
    erasing: StoredValue<bool>,
}

pub async fn call(method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
    api::invoke("social", json!({ "method": method, "path": path, "body": body })).await
}

pub fn readable(error: String) -> String {
    match error.as_str() {
        "HORS_LIGNE" => txt("Le serveur des amis est injoignable, réessaie dans un moment").into(),
        "ID_INCONNU" => txt("Ton ID n'est plus reconnu").into(),
        _ => tr(&error),
    }
}

/// `7KQ4M2XD` devient `7KQ4-M2XD`, plus facile a dicter.
pub fn pretty(id: &str) -> String {
    match (id.get(..4), id.get(4..)) {
        (Some(a), Some(b)) if !b.is_empty() => format!("{a}-{b}"),
        _ => id.to_string(),
    }
}

pub fn summary(message: &Message) -> String {
    let name = message.body["name"].as_str().unwrap_or_default();
    match message.kind.as_str() {
        "text" => message.body["text"].as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" "),
        "sticker" => txt("Sticker").into(),
        "track" => format!("♪ {name}"),
        "playlist" => format!("{} · {name}", Kind::Playlist.label()),
        "album" => format!("{} · {name}", Kind::Album.label()),
        _ => txt("Message d'une version plus récente de Lagon").into(),
    }
}

/// La playlist ou l'album que contient un message.
pub fn listed(message: &Message) -> Option<Card> {
    let kind = match message.kind.as_str() {
        "album" => Kind::Album,
        "playlist" => Kind::Playlist,
        _ => return None,
    };
    let text = |key: &str| message.body[key].as_str().unwrap_or_default().to_string();
    let id = text("id");
    Some(Card { kind, people: Vec::new(), uri: format!("spotify:{}:{id}", message.kind), id, name: text("name"), sub: text("sub"), cover: text("cover") })
}

/// Ajoute sans doublon, dans l'ordre du relais.
fn merge(list: &mut Vec<Message>, new: Vec<Message>) {
    for message in new {
        if let Err(at) = list.binary_search_by_key(&message.id, |m| m.id) {
            list.insert(at, message);
        }
    }
}

impl Social {
    pub fn new() -> Self {
        Self {
            on: RwSignal::new(theme::storage("friends").map(|v| v == "1")),
            me: RwSignal::new(None),
            friends: RwSignal::new(Vec::new()),
            incoming: RwSignal::new(Vec::new()),
            outgoing: RwSignal::new(Vec::new()),
            chats: RwSignal::new(HashMap::new()),
            outbox: RwSignal::new(Vec::new()),
            open: RwSignal::new(None),
            link: RwSignal::new(Link::Connecting),
            sharing: RwSignal::new(None),
            focused: RwSignal::new(true),
            started: StoredValue::new(false),
            sending: StoredValue::new(false),
            erasing: StoredValue::new(false),
        }
    }

    pub fn badge(self) -> usize {
        self.friends.with(|f| f.iter().map(|f| f.unread as usize).sum::<usize>()) + self.incoming.with(Vec::len)
    }

    pub fn start(self, app: App) {
        for (event, on) in [("focus", true), ("blur", false)] {
            let handle = window_event_listener_untyped(event, move |_| self.focused.set(on));
            on_cleanup(move || handle.remove());
        }
        Effect::new(move |_| {
            if app.logged.get() != Some(true) {
                return;
            }
            if self.on.get().is_none() {
                // Avant la 0.10, l'ID etait cree d'office : on garde ces comptes actifs.
                spawn_local(async move {
                    let known = api::invoke("social_exists", json!({})).await;
                    self.choose(known.is_ok_and(|v| v == true));
                });
            }
            if self.on.get() == Some(true) && !self.started.get_value() {
                self.started.set_value(true);
                spawn_local(self.listen(app));
            }
        });
        // Une conversation regardee est lue.
        let seen = Memo::new(move |_| {
            let id = self.open.get().filter(|_| app.route.get() == Route::Friends && self.focused.get())?;
            self.friends.with(|f| f.iter().any(|f| f.id == id && f.unread > 0)).then_some(id)
        });
        Effect::new(move |_| {
            if let Some(id) = seen.get() {
                self.friends.update(|f| f.iter_mut().filter(|f| f.id == id).for_each(|f| f.unread = 0));
                spawn_local(async move {
                    let _ = call("POST", "/read", Some(json!({ "id": id }))).await;
                });
            }
        });
    }

    pub fn choose(self, on: bool) {
        theme::store("friends", if on { "1" } else { "0" });
        self.on.set(Some(on));
    }

    /// Le relais garde chaque demande jusqu'a ce qu'il y ait du neuf.
    async fn listen(self, app: App) {
        let (mut rev, mut last, mut pause) = (0, None::<i64>, 3);
        loop {
            if self.on.get_untracked() != Some(true) {
                self.started.set_value(false);
                return;
            }
            let after = last.map(|n| format!("&after={n}")).unwrap_or_default();
            let result = call("GET", &format!("/sync?rev={rev}{after}"), None).await;
            match result.and_then(|v| serde_json::from_value::<View>(v).map_err(|e| e.to_string())) {
                Ok(view) => {
                    rev = if view.more { 0 } else { view.rev };
                    last = Some(view.last);
                    pause = 3;
                    self.receive(app, view);
                    self.link.set(Link::On);
                    self.pump(app);
                    TimeoutFuture::new(150).await;
                }
                Err(_) if self.erasing.get_value() => {
                    rev = 0;
                    last = None;
                    TimeoutFuture::new(300).await;
                }
                Err(e) => {
                    let lost = e == "ID_INCONNU";
                    self.link.set(if lost { Link::Lost } else { Link::Off });
                    rev = 0;
                    TimeoutFuture::new(pause * 1000).await;
                    pause = (pause * 2).min(60);
                }
            }
        }
    }

    fn receive(self, app: App, view: View) {
        let first = self.me.with_untracked(Option::is_none);
        let name = |id: &str| view.friends.iter().find(|f| f.id == id).map(|f| f.name.clone());
        if !first {
            for p in &view.incoming {
                if !self.incoming.with_untracked(|l| l.iter().any(|o| o.id == p.id)) {
                    app.say(tf("{} veut t'ajouter en ami", &[&p.name]));
                }
            }
            for f in &view.friends {
                let asked = self.outgoing.with_untracked(|l| l.iter().any(|o| o.id == f.id));
                if asked {
                    app.say(tf("{} est maintenant ton ami·e", &[&f.name]));
                }
            }
        }
        let watching = self.open.get_untracked().filter(|_| app.route.get_untracked() == Route::Friends && self.focused.get_untracked());
        if let Some(m) = view.messages.iter().rev().find(|m| m.from != view.me.id && watching.as_ref() != Some(&m.from)) {
            let text: String = summary(m).chars().take(80).collect();
            app.say(format!("{} : {text}", name(&m.from).unwrap_or_default()));
        }
        self.store(&view.me.id, view.messages);
        app.together.receive(app, view.listen, view.invites);
        // On ne quitte pas une conversation sans raison, mais un ami retire disparait.
        if self.open.get_untracked().is_some_and(|id| !view.friends.iter().any(|f| f.id == id)) {
            self.open.set(None);
        }
        let set = |signal: RwSignal<Vec<Person>>, new: Vec<Person>| {
            if signal.with_untracked(|old| *old != new) {
                signal.set(new);
            }
        };
        set(self.incoming, view.incoming);
        set(self.outgoing, view.outgoing);
        if self.friends.with_untracked(|old| *old != view.friends) {
            self.friends.set(view.friends);
        }
        if self.me.with_untracked(|old| old.as_ref() != Some(&view.me)) {
            self.me.set(Some(view.me));
        }
    }

    /// Range des messages, chacun dans sa conversation.
    fn store(self, me: &str, messages: Vec<Message>) {
        if messages.is_empty() {
            return;
        }
        let mine: Vec<String> = messages.iter().filter(|m| m.from == me).map(|m| m.nonce.clone()).collect();
        self.chats.update(|chats| {
            for m in messages {
                let other = if m.from == me { m.to.clone() } else { m.from.clone() };
                merge(&mut chats.entry(other).or_default().messages, vec![m]);
            }
        });
        if self.outbox.with_untracked(|o| o.iter().any(|p| mine.contains(&p.message.nonce))) {
            self.outbox.update(|o| o.retain(|p| !mine.contains(&p.message.nonce)));
        }
    }

    pub fn show(self, app: App, id: String) {
        let loaded = self.chats.with_untracked(|c| c.get(&id).is_some_and(|c| c.loaded));
        self.open.set(Some(id.clone()));
        if !loaded {
            self.history(app, id);
        }
    }

    /// Charge les messages plus anciens que ceux deja la.
    pub fn history(self, app: App, id: String) {
        let chat = self.chats.with_untracked(|c| c.get(&id).cloned()).unwrap_or_default();
        if chat.busy {
            return;
        }
        let before = chat.messages.first().filter(|_| chat.loaded).map(|m| format!("&before={}", m.id)).unwrap_or_default();
        self.chats.update(|c| c.entry(id.clone()).or_default().busy = true);
        spawn_local(async move {
            let result = call("GET", &format!("/messages?with={id}{before}"), None).await;
            self.chats.update(|chats| {
                let chat = chats.entry(id).or_default();
                chat.busy = false;
                if let Ok(v) = &result {
                    chat.loaded = true;
                    chat.more = v["more"] == true;
                    merge(&mut chat.messages, serde_json::from_value(v["messages"].clone()).unwrap_or_default());
                }
            });
            if let Err(e) = result {
                app.say(readable(e));
            }
        });
    }

    pub fn send(self, app: App, to: String, kind: &str, body: Value) {
        let Some(me) = self.me.get_untracked() else { return };
        let at = js_sys::Date::now();
        let nonce = format!("{:x}-{:x}", at as u64, (js_sys::Math::random() * 1e15) as u64);
        let message = Message { id: i64::MAX, from: me.id, to, kind: kind.into(), body, at, nonce };
        self.outbox.update(|o| o.push(Pending { message, failed: false }));
        self.pump(app);
    }

    pub fn retry(self, app: App, nonce: &str) {
        self.outbox.update(|o| o.iter_mut().filter(|p| p.message.nonce == nonce).for_each(|p| p.failed = false));
        self.pump(app);
    }

    /// Envoie un message a la fois, pour garder leur ordre.
    fn pump(self, app: App) {
        if self.sending.get_value() {
            return;
        }
        self.sending.set_value(true);
        spawn_local(async move {
            while let Some(p) = self.outbox.with_untracked(|o| o.iter().find(|p| !p.failed).cloned()) {
                let mut m = p.message;
                if let Some(card) = listed(&m).filter(|_| m.body["tracks"].is_null()) {
                    // Sans apercu, la playlist part quand meme.
                    if let Ok(extract) = peek::load(&card).await {
                        extract.attach(&mut m.body);
                        self.outbox.update(|o| o.iter_mut().filter(|p| p.message.nonce == m.nonce).for_each(|p| p.message.body = m.body.clone()));
                    }
                }
                let body = json!({ "to": m.to, "kind": m.kind, "body": m.body, "nonce": m.nonce });
                let result = call("POST", "/messages", Some(body)).await;
                match result.and_then(|v| serde_json::from_value::<Message>(v).map_err(|e| e.to_string())) {
                    Ok(sent) => {
                        self.store(&m.from, vec![sent]);
                        // Quoi qu'il arrive, ne pas renvoyer en boucle.
                        self.outbox.update(|o| o.retain(|p| p.message.nonce != m.nonce));
                    }
                    Err(e) => {
                        self.outbox.update(|o| o.iter_mut().filter(|p| p.message.nonce == m.nonce).for_each(|p| p.failed = true));
                        app.say(readable(e));
                    }
                }
            }
            self.sending.set_value(false);
        });
    }

    /// Action simple ; `done` est appele si elle a reussi.
    fn act(self, app: App, method: &'static str, path: String, body: Option<Value>, done: impl FnOnce(Value) + 'static) {
        spawn_local(async move {
            match call(method, &path, body).await {
                Ok(v) => done(v),
                Err(e) => app.say(readable(e)),
            }
        });
    }

    pub fn rename(self, app: App, name: String, done: impl FnOnce() + 'static) {
        self.act(app, "POST", "/me".into(), Some(json!({ "name": name })), move |v| {
            let name = v["name"].as_str().unwrap_or_default().to_string();
            self.me.update(|me| if let Some(me) = me { me.name = name });
            done();
        });
    }

    pub fn add(self, app: App, id: String, done: impl FnOnce() + 'static) {
        self.act(app, "POST", "/friends".into(), Some(json!({ "id": id })), move |v| {
            if v["friends"] != true {
                app.say(txt("Demande envoyée"));
            }
            done();
        });
    }

    pub fn remove(self, app: App, id: String, block: bool) {
        let path = format!("/friends/{id}?block={block}");
        self.act(app, "DELETE", path, None, move |_| {
            self.chats.update(|c| { c.remove(&id); });
            self.outbox.update(|o| o.retain(|p| p.message.to != id));
        });
    }

    /// Efface le compte du relais (s'il existe encore). `again` : repart avec un
    /// autre ID ; sinon la page Amis se desactive.
    pub fn reset(self, app: App, again: bool) {
        self.erasing.set_value(true);
        app.together.leave(app);
        app.together.invites.set(Vec::new());
        // Avant tout : une demande de plus recreerait un ID.
        self.choose(again);
        spawn_local(async move {
            let result = match call("DELETE", "/me", None).await {
                Err(e) if e != "ID_INCONNU" => Err(e),
                _ => api::invoke("social_forget", json!({})).await,
            };
            self.erasing.set_value(false);
            if let Err(e) = result {
                self.choose(true);
                return app.say(readable(e));
            }
            self.open.set(None);
            self.chats.set(HashMap::new());
            self.outbox.set(Vec::new());
            self.friends.set(Vec::new());
            self.incoming.set(Vec::new());
            self.outgoing.set(Vec::new());
            self.me.set(None);
            self.link.set(Link::Connecting);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(id: i64, kind: &str, body: Value) -> Message {
        Message { id, from: "a".into(), to: "b".into(), kind: kind.into(), body, at: 0.0, nonce: id.to_string() }
    }

    #[test]
    fn range_sans_doublon() {
        let text = |id| message(id, "text", json!({ "text": "x" }));
        let mut list = vec![text(4), text(6)];
        merge(&mut list, vec![text(6), text(5), text(1), text(9)]);
        assert_eq!(list.iter().map(|m| m.id).collect::<Vec<_>>(), [1, 4, 5, 6, 9]);
    }

    #[test]
    fn resumes() {
        assert_eq!(summary(&message(1, "text", json!({ "text": "a\n b" }))), "a b");
        assert_eq!(summary(&message(1, "track", json!({ "name": "Titre" }))), "♪ Titre");
        assert_eq!(pretty("7KQ4M2XD"), "7KQ4-M2XD");
        assert_eq!(pretty(""), "");
    }
}
