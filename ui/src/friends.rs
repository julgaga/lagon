//! Page Amis : ID, demandes, conversations, stickers et partage de musique.

use leptos::{html, prelude::*, task::spawn_local};
use serde_json::json;

use crate::{
    api::{self, Card, Track},
    i18n::{self, halves, tf, txt},
    pages::{failure, waiting, Icon},
    peek::{Extract, Peek},
    search::Finder,
    social::{listed, pretty, summary, Friend, Link, Message, Person, Shared},
    state::{app, Route},
    stickers::{Sticker, STICKERS},
};

/// Pastille de couleur, toujours la meme pour une personne.
#[component]
pub fn Face(id: String, #[prop(into)] name: Signal<String>, #[prop(optional, into)] online: Signal<bool>) -> impl IntoView {
    let hue = id.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b.into())) % 360;
    let letter = move || name.with(|n| n.chars().next().map_or("?".into(), |c| c.to_uppercase().to_string()));
    view! { <span class="face" class:online=online style:--h=hue.to_string() aria-hidden="true">{letter}</span> }
}

pub fn named(name: &str) -> String {
    if name.is_empty() { txt("Sans pseudo").into() } else { name.into() }
}

#[component]
pub fn Friends() -> impl IntoView {
    let app = app();
    let social = app.social;
    // Un simple changement de pseudo ne doit pas tout redessiner.
    let step = Memo::new(move |_| if social.on.get() == Some(false) { 5 } else { match (social.link.get(), social.me.with(|me| me.as_ref().map(|me| me.name.is_empty()))) {
        (Link::Lost, _) => 0,
        (Link::Off, None) => 1,
        (_, None) => 2,
        (_, Some(true)) => 3,
        _ => 4,
    } });
    move || match step.get() {
        0 => view! {
            <div class="social-note rise">
                <Sticker name="triste"/>
                <h1 class="title">{txt("Ton ID n'est plus reconnu")}</h1>
                <p class="muted">{txt("Le serveur ne trouve plus ton compte. Tu peux repartir avec un nouvel ID, mais il faudra rajouter tes amis.")}</p>
                <button class="primary" on:click=move |_| social.reset(app, true)>{txt("Créer un nouvel ID")}</button>
            </div>
        }.into_any(),
        1 => view! {
            <div class="social-note rise">
                <Sticker name="dodo"/>
                <h1 class="title">{txt("Le serveur des amis dort")}</h1>
                <p class="muted">{txt("Lagon réessaie tout seul. Ta musique, elle, marche toujours.")}</p>
            </div>
        }.into_any(),
        2 => waiting(),
        3 => view! { <Welcome/> }.into_any(),
        5 => view! {
            <div class="social-note rise">
                <Sticker name="danse"/>
                <h1 class="title">{txt("Écoute avec tes amis")}</h1>
                <p class="muted">{txt("Discutez, et envoyez-vous des titres, des playlists et des stickers. En activant cette page, tu reçois un ID Lagon à donner à tes amis.")}</p>
                <button class="primary" on:click=move |_| social.choose(true)>{txt("Activer les amis")}</button>
                <p class="muted small">{txt("Ton pseudo, ta liste d'amis et tes messages sont alors gardés sur le serveur de Lagon, sans chiffrement de bout en bout. Tu peux tout effacer dans Apparence.")}</p>
            </div>
        }.into_any(),
        _ => view! { <Home/> }.into_any(),
    }
}

#[component]
fn Welcome() -> impl IntoView {
    let app = app();
    let name = RwSignal::new(String::new());
    spawn_local(async move {
        let me = api::get("/me", &[]).await.unwrap_or_default();
        if let Some(found) = me["display_name"].as_str() {
            // On ne remplace pas ce qui est deja tape.
            name.try_update(|n| if n.is_empty() { *n = found.chars().take(24).collect() });
        }
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        app.social.rename(app, name.get_untracked(), || ());
    };
    let id = move || app.social.me.with(|me| me.as_ref().map(|me| pretty(&me.id)));
    let (before, after) = halves("Ton ID Lagon est {}. Choisis le pseudo que tes amis verront.");
    view! {
        <form class="social-note rise" on:submit=submit>
            <Sticker name="salut"/>
            <h1 class="title">{txt("Écoute avec tes amis")}</h1>
            <p class="muted">{before} <strong class="code">{id}</strong> {after}</p>
            <label class="search">
                <input placeholder=txt("Ton pseudo") aria-label=txt("Ton pseudo") maxlength="24" spellcheck="false" prop:value=name
                    on:input:target=move |ev| name.set(ev.target().value())/>
            </label>
            <button class="primary" disabled=move || name.with(|n| n.trim().is_empty())>{txt("C'est parti")}</button>
            <p class="muted small">{txt("Tes messages passent par le serveur de Lagon et y sont gardés. Ils ne sont pas chiffrés de bout en bout : n'y mets rien de secret.")}</p>
        </form>
    }
}

#[component]
fn Home() -> impl IntoView {
    let app = app();
    let social = app.social;
    let ids = Memo::new(move |_| social.friends.with(|f| f.iter().map(|f| f.id.clone()).collect::<Vec<_>>()));
    let asks = move || {
        let list = social.incoming.get();
        list.into_iter().map(|p| {
            let (yes, no) = (p.id.clone(), p.id.clone());
            view! {
                <div class="mini ask">
                    <Face id=p.id.clone() name=p.name.clone()/>
                    <div class="now"><strong>{p.name.clone()}</strong><span>{txt("veut t'ajouter")}</span></div>
                    <button class="icon yes" title=txt("Accepter") aria-label=tf("Accepter {}", &[&p.name]) on:click=move |_| social.add(app, yes.clone(), || ())><Icon name="check"/></button>
                    <button class="icon" title=txt("Refuser") aria-label=tf("Refuser {}", &[&p.name]) on:click=move |_| social.remove(app, no.clone(), false)><Icon name="close"/></button>
                </div>
            }
        }).collect_view()
    };
    let sent = move || {
        let list = social.outgoing.get();
        list.into_iter().map(|p| {
            let id = p.id.clone();
            view! {
                <div class="mini waiting-friend">
                    <Face id=p.id.clone() name=String::new()/>
                    <div class="now"><strong>{pretty(&p.id)}</strong><span>{txt("Demande envoyée")}</span></div>
                    <button class="icon" title=txt("Annuler la demande") aria-label=txt("Annuler la demande") on:click=move |_| social.remove(app, id.clone(), false)><Icon name="close"/></button>
                </div>
            }
        }).collect_view()
    };
    let alone = move || ids.with(Vec::is_empty) && social.incoming.with(Vec::is_empty) && social.outgoing.with(Vec::is_empty);
    view! {
        <div class="social">
            <section class="social-side rise">
                <Badge/>
                <Adder/>
                <div class="social-list">
                    {asks}
                    <For each=move || ids.get() key=|id| id.clone() let(id)><Contact id/></For>
                    {sent}
                    {move || alone().then(|| view! { <p class="muted">{txt("Personne pour l'instant. Donne ton ID à un ami, ou entre le sien.")}</p> })}
                </div>
            </section>
            {move || match social.open.get() {
                Some(id) => view! { <Talk id/> }.into_any(),
                None => view! {
                    <section class="talk sheet empty rise">
                        <Sticker name="danse"/>
                        <p class="muted">{txt("Choisis quelqu'un pour discuter et lui envoyer de la musique.")}</p>
                    </section>
                }.into_any(),
            }}
        </div>
    }
}

/// Mon ID, a copier d'un clic, et mon pseudo.
#[component]
fn Badge() -> impl IntoView {
    let app = app();
    let social = app.social;
    let me = move || social.me.get().unwrap_or(Person { id: String::new(), name: String::new() });
    let editing = RwSignal::new(None::<String>);
    let copied = RwSignal::new(false);
    let copy = move |_| {
        let id = pretty(&untrack(me).id);
        spawn_local(async move {
            if !api::copy(&id).await {
                return app.say(txt("Impossible de copier l'ID"));
            }
            copied.set(true);
            gloo_timers::future::TimeoutFuture::new(1600).await;
            copied.try_set(false);
        });
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if let Some(name) = editing.get_untracked() {
            social.rename(app, name, move || { editing.try_set(None); });
        }
    };
    let field = NodeRef::<html::Input>::new();
    Effect::new(move |_| {
        if let Some(input) = field.get() {
            let _ = input.focus();
        }
    });
    let wanted = Memo::new(move |_| editing.with(Option::is_some));
    let id = untrack(me).id;
    view! {
        <div class="badge sheet">
            <Face id name=Signal::derive(move || me().name) online=Signal::derive(move || social.link.get() == Link::On)/>
            <div class="badge-text">
                {move || if wanted.get() {
                    view! {
                        <form on:submit=submit>
                            <input node_ref=field class="badge-name" aria-label=txt("Ton pseudo") maxlength="24" spellcheck="false" prop:value=move || editing.get().unwrap_or_default()
                                on:keydown=move |e| if e.key() == "Escape" { editing.set(None) }
                                on:input:target=move |ev| editing.set(Some(ev.target().value()))/>
                            <button class="icon" title=txt("Enregistrer") aria-label=txt("Enregistrer le pseudo")><Icon name="check"/></button>
                        </form>
                    }.into_any()
                } else {
                    view! { <button class="badge-name" title=txt("Changer de pseudo") on:click=move |_| editing.set(Some(untrack(me).name))>{move || me().name}</button> }.into_any()
                }}
                <button class="code" class:copied=copied title=txt("Copier mon ID") on:click=copy>
                    {move || if copied.get() { txt("ID copié !").to_string() } else { pretty(&me().id) }}
                </button>
            </div>
        </div>
        {move || (social.link.get() == Link::Off).then(|| view! { <p class="social-off">{txt("Hors ligne, nouvel essai bientôt…")}</p> })}
    }
}

#[component]
fn Adder() -> impl IntoView {
    let app = app();
    let id = RwSignal::new(String::new());
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        app.social.add(app, id.get_untracked(), move || { id.try_set(String::new()); });
    };
    view! {
        <form class="adder" on:submit=submit>
            <input placeholder=txt("ID d'un ami") aria-label=txt("ID d'un ami à ajouter") maxlength="20" spellcheck="false" autocomplete="off" prop:value=id
                on:input:target=move |ev| id.set(ev.target().value().to_uppercase())/>
            <button class="icon" title=txt("Ajouter") aria-label=txt("Ajouter cet ami") disabled=move || id.with(|i| i.trim().is_empty())><Icon name="add"/></button>
        </form>
    }
}

#[component]
fn Contact(id: String) -> impl IntoView {
    let app = app();
    let social = app.social;
    let key = StoredValue::new(id.clone());
    let friend = Memo::new(move |_| social.friends.with(|l| l.iter().find(|f| key.with_value(|k| *k == f.id)).cloned()));
    let get = move |f: fn(&Friend) -> String| friend.with(|x| x.as_ref().map(f).unwrap_or_default());
    let unread = move || friend.with(|f| f.as_ref().map_or(0, |f| f.unread));
    let last = move || friend.with(|f| match f.as_ref().and_then(|f| f.last.as_ref()) {
        Some(m) if key.with_value(|k| *k != m.from) => tf("Toi : {}", &[&summary(m)]),
        Some(m) => summary(m),
        None => txt("Dis bonjour !").into(),
    });
    view! {
        <button class="mini contact rise" class:on=move || social.open.with(|o| key.with_value(|k| o.as_ref() == Some(k)))
            on:click=move |_| social.show(app, key.get_value())>
            <Face id name=Signal::derive(move || get(|f| f.name.clone())) online=Signal::derive(move || friend.with(|f| f.as_ref().is_some_and(|f| f.online)))/>
            <div class="now" class:unread=move || { unread() > 0 }><strong>{move || named(&get(|f| f.name.clone()))}</strong><span>{last}</span></div>
            {move || (unread() > 0).then(|| view! { <b class="count">{unread().min(99)}</b> })}
        </button>
    }
}

// ---- Conversation ----

fn day(at: f64) -> (i32, String) {
    let local = |ms: f64| {
        let date = js_sys::Date::new(&ms.into());
        let number = ((ms - date.get_timezone_offset() * 60_000.0) / 86_400_000.0).floor() as i32;
        (number, date)
    };
    let (number, date) = local(at);
    let (today, _) = local(js_sys::Date::now());
    let label = match today - number {
        0 => txt("Aujourd'hui").into(),
        1 => txt("Hier").into(),
        _ => {
            let style = js_sys::Object::new();
            for (key, value) in [("day", "numeric"), ("month", "short")] {
                let _ = js_sys::Reflect::set(&style, &key.into(), &value.into());
            }
            date.to_locale_date_string(i18n::lang(), &style).into()
        }
    };
    (number, label)
}

fn hour(at: f64) -> String {
    let date = js_sys::Date::new(&at.into());
    format!("{:02}:{:02}", date.get_hours(), date.get_minutes())
}

#[component]
fn Talk(id: String) -> impl IntoView {
    let app = app();
    let social = app.social;
    let key = StoredValue::new(id.clone());
    let friend = Memo::new(move |_| social.friends.with(|l| l.iter().find(|f| key.with_value(|k| *k == f.id)).map(|f| (f.name.clone(), f.online))));
    let name = Signal::derive(move || named(&friend.get().map(|f| f.0).unwrap_or_default()));
    let online = Signal::derive(move || friend.get().is_some_and(|f| f.1));
    let chat = move |f: fn(&crate::social::Chat) -> bool| social.chats.with(|c| key.with_value(|k| c.get(k).is_some_and(f)));
    // Chaque message, avec la date si le jour change.
    let items = move || {
        let mut list = social.chats.with(|c| key.with_value(|k| c.get(k).map(|c| c.messages.clone()).unwrap_or_default()));
        social.outbox.with(|o| list.extend(o.iter().filter(|p| key.with_value(|k| *k == p.message.to)).map(|p| p.message.clone())));
        let mut previous = None;
        list.into_iter().map(|m| {
            let (number, label) = day(m.at);
            let label = (previous != Some(number)).then_some(label);
            previous = Some(number);
            (label, m)
        }).collect::<Vec<_>>()
    };
    let nothing = move || chat(|c| c.loaded && c.messages.is_empty()) && social.outbox.with(|o| !o.iter().any(|p| key.with_value(|k| *k == p.message.to)));
    let menu = RwSignal::new(None::<Option<bool>>);
    let log = NodeRef::<html::Div>::new();
    let send = Callback::new(move |(kind, body): (&'static str, serde_json::Value)| {
        social.send(app, key.get_value(), kind, body);
        // La liste est inversee : zero, c'est le bas.
        if let Some(log) = log.get_untracked() {
            log.set_scroll_top(0);
        }
    });
    view! {
        <section class="talk sheet">
            <header>
                <Face id name=name online=online/>
                <div class="now"><strong>{name}</strong><span>{move || if online.get() { txt("En ligne") } else { txt("Hors ligne") }}</span></div>
                {move || (online.get() && !key.with_value(|k| app.together.has(k))).then(|| view! {
                    <button class="soft together-start" title=txt("Écouter ensemble") on:click=move |_| app.together.invite(app, key.get_value())>
                        <Icon name="headphones"/><span>{txt("Écouter ensemble")}</span>
                    </button>
                })}
                {move || match menu.get() {
                    None => view! { <button class="icon" title=txt("Options") aria-label=txt("Options") on:click=move |_| menu.set(Some(None))><Icon name="more"/></button> }.into_any(),
                    Some(None) => view! {
                        <div class="talk-menu">
                            <button class="soft" on:click=move |_| menu.set(Some(Some(false)))>{txt("Retirer")}</button>
                            <button class="soft" on:click=move |_| menu.set(Some(Some(true)))>{txt("Bloquer")}</button>
                            <button class="icon" title=txt("Fermer") aria-label=txt("Fermer les options") on:click=move |_| menu.set(None)><Icon name="close"/></button>
                        </div>
                    }.into_any(),
                    Some(Some(block)) => view! {
                        <div class="talk-menu">
                            <span>{move || if block { tf("Bloquer {} ?", &[&name.get()]) } else { tf("Retirer {} ?", &[&name.get()]) }}</span>
                            <button class="soft" on:click=move |_| { menu.set(None); social.remove(app, key.get_value(), block) }>{txt("Oui")}</button>
                            <button class="soft" on:click=move |_| menu.set(None)>{txt("Non")}</button>
                        </div>
                    }.into_any(),
                }}
            </header>
            <div class="log" node_ref=log>
                <div class="log-in" role="log">
                    {move || if chat(|c| c.busy) { waiting() } else {
                        (chat(|c| c.more) || !chat(|c| c.loaded)).then(|| view! {
                            <button class="soft older" on:click=move |_| social.history(app, key.get_value())>{txt("Messages d'avant")}</button>
                        }).into_any()
                    }}
                    {move || nothing().then(|| view! {
                        <button class="hello rise" title=txt("Envoyer ce sticker") on:click=move |_| send.run(("sticker", json!({ "name": "salut" })))>
                            <Sticker name="salut"/><span class="muted">{txt("Premier message ? Envoie-lui un salut.")}</span>
                        </button>
                    })}
                    <For each=items key=|(label, m)| (m.from.clone(), m.nonce.clone(), label.clone()) let((label, message))>
                        {label.map(|l| view! { <p class="day">{l}</p> })}
                        <Bubble message/>
                    </For>
                </div>
            </div>
            <Composer send/>
        </section>
    }
}

#[component]
fn Bubble(message: Message) -> impl IntoView {
    let app = app();
    let social = app.social;
    let mine = social.me.with_untracked(|me| me.as_ref().is_some_and(|me| me.id == message.from));
    let nonce = StoredValue::new(message.nonce.clone());
    // `None` : envoye. Sinon, vrai si l'envoi a echoue.
    let state = Memo::new(move |_| {
        if !mine {
            return None;
        }
        social.outbox.with(|o| nonce.with_value(|n| o.iter().find(|p| p.message.nonce == *n).map(|p| p.failed)))
    });
    // Seuls les messages tout neufs arrivent avec un rebond.
    let fresh = js_sys::Date::now() - message.at < 8000.0;
    let time = hour(message.at);
    let content = match message.kind.as_str() {
        "sticker" => view! { <Sticker name=message.body["name"].as_str().unwrap_or_default()/> }.into_any(),
        "text" => view! { <p class="said">{message.body["text"].as_str().unwrap_or_default().to_string()}</p> }.into_any(),
        "track" => match serde_json::from_value::<Track>(message.body.clone()) {
            Ok(track) => song(track),
            Err(_) => view! { <p class="said">{txt("Titre illisible")}</p> }.into_any(),
        },
        "playlist" | "album" => record(&message),
        _ => view! { <p class="said">{summary(&message)}</p> }.into_any(),
    };
    view! {
        <div class="bubble" class:mine=mine class:fresh=fresh class:sending=move || state.get() == Some(false)>
            {content}
            {move || match state.get() {
                Some(true) => view! { <button class="retry" on:click=move |_| social.retry(app, &nonce.get_value())>{txt("Pas envoyé. Réessayer")}</button> }.into_any(),
                _ => view! { <time>{time.clone()}</time> }.into_any(),
            }}
        </div>
    }
}

fn song(track: Track) -> AnyView {
    let app = app();
    let uri = track.uri.clone();
    let current = Memo::new(move |_| app.track.with(|t| t.as_ref().is_some_and(|t| t.uri == uri)));
    let on = move || current.get() && app.playing.get();
    let (one, queued, added) = (track.clone(), track.clone(), track.clone());
    let play = move |_| if current.get_untracked() { app.toggle() } else { app.play_tracks(std::slice::from_ref(&one), 0) };
    let artists = track.artists();
    view! {
        <div class="gift" class:playing=on>
            <button class="gift-art" aria-label=tf("Écouter {}", &[&track.name]) on:click=play>
                <span class="sleeve-disc"></span>
                <img src=track.cover alt=""/>
                <span class="gift-play">{move || if on() { view! { <Icon name="pause"/> } } else { view! { <Icon name="play"/> } }}</span>
            </button>
            <div class="now"><strong>{track.name}</strong><span>{artists}</span>
                <div class="gift-more">
                    <button class="icon" title=txt("Ajouter à la file") aria-label=txt("Ajouter à la file") on:click=move |_| app.enqueue(queued.clone())><Icon name="queue"/></button>
                    <button class="icon" title=txt("Ajouter à une playlist") aria-label=txt("Ajouter à une playlist") on:click=move |_| app.adding.set(Some(added.clone()))><Icon name="add"/></button>
                </div>
            </div>
        </div>
    }.into_any()
}

fn record(message: &Message) -> AnyView {
    let app = app();
    let social = app.social;
    let Some(card) = listed(message) else { return ().into_any() };
    let (mine, nonce, other) = (message.from.clone(), message.nonce.clone(), [message.from.clone(), message.to.clone()]);
    // L'apercu arrive juste apres l'affichage quand c'est nous qui envoyons.
    let known = Extract::read(&message.body);
    let extract = Memo::new(move |_| {
        if known.is_some() {
            return known.clone();
        }
        let same = |m: &Message| m.nonce == nonce && m.from == mine;
        let waiting = social.outbox.with(|o| o.iter().find(|p| same(&p.message)).and_then(|p| Extract::read(&p.message.body)));
        waiting.or_else(|| social.chats.with(|c| other.iter().filter_map(|id| c.get(id)).flat_map(|c| c.messages.iter().rev()).find(|m| same(m)).and_then(|m| Extract::read(&m.body))))
    });
    let label = card.kind.label();
    let sub = if card.sub.is_empty() { label.to_string() } else { tf("{} de {}", &[&label, &card.sub]) };
    let uri = card.uri.clone();
    let (name, cover) = (card.name.clone(), card.cover.clone());
    let peek = move |_| app.peek.set(Some(Peek { card: card.clone(), extract: extract.get_untracked() }));
    view! {
        <div class="gift list">
            <div class="gift-top">
                <button class="gift-art" aria-label=tf("Écouter {}", &[&name]) on:click=move |_| app.play_context(uri.clone(), None)>
                    <span class="sleeve-disc"></span>
                    <img src=cover alt=""/>
                    <span class="gift-play"><Icon name="play"/></span>
                </button>
                <div class="now"><strong>{name}</strong><span>{sub}</span>
                    <span>{move || extract.with(|e| e.as_ref().map(Extract::count))}</span>
                    <div class="gift-more"><button class="soft" on:click=peek><Icon name="eye"/>{txt("Aperçu")}</button></div>
                </div>
            </div>
            {move || extract.get().map(|e| view! {
                <ol class="gift-list">
                    {e.tracks.iter().take(3).enumerate().map(|(i, t)| view! {
                        <li class="rise" style:--i=i.to_string()><img src=t.thumb.clone() alt=""/><span><b>{t.name.clone()}</b>" · "{t.artists()}</span></li>
                    }).collect_view()}
                </ol>
            })}
        </div>
    }.into_any()
}

#[derive(Clone, Copy, PartialEq)]
enum Tray {
    None,
    Stickers,
    Music,
}

#[component]
fn Composer(send: Callback<(&'static str, serde_json::Value)>) -> impl IntoView {
    let text = RwSignal::new(String::new());
    let tray = RwSignal::new(Tray::None);
    let field = NodeRef::<html::Input>::new();
    let focus = move || if let Some(input) = field.get_untracked() { let _ = input.focus(); };
    Effect::new(move |_| {
        if let Some(input) = field.get() {
            let _ = input.focus();
        }
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let said = text.get_untracked().trim().to_string();
        if !said.is_empty() {
            send.run(("text", json!({ "text": said })));
            text.set(String::new());
        }
        tray.set(Tray::None);
        focus();
    };
    let toggle = move |to: Tray| tray.update(|t| *t = if *t == to { Tray::None } else { to });
    let give = Callback::new(move |shared: Shared| {
        send.run(shared.body());
        tray.set(Tray::None);
        focus();
    });
    view! {
        <div class="composer" on:keydown=move |e| if e.key() == "Escape" && tray.get_untracked() != Tray::None { e.stop_propagation(); tray.set(Tray::None); focus() }>
            {move || match tray.get() {
                Tray::None => ().into_any(),
                Tray::Stickers => view! {
                    <div class="tray stickers" role="group" aria-label=txt("Stickers")>
                        {STICKERS.into_iter().enumerate().map(|(i, (name, label))| view! {
                            <button title=txt(label) style:--i=i.to_string() on:click=move |_| { send.run(("sticker", json!({ "name": name }))); tray.set(Tray::None); focus() }>
                                <Sticker name/>
                            </button>
                        }).collect_view()}
                    </div>
                }.into_any(),
                Tray::Music => view! { <Music give/> }.into_any(),
            }}
            <form on:submit=submit>
                <button type="button" class="icon" class:on=move || tray.get() == Tray::Stickers title=txt("Stickers") aria-label=txt("Stickers") on:click=move |_| toggle(Tray::Stickers)><Icon name="smile"/></button>
                <button type="button" class="icon" class:on=move || tray.get() == Tray::Music title=txt("Envoyer de la musique") aria-label=txt("Envoyer de la musique") on:click=move |_| toggle(Tray::Music)><Icon name="note"/></button>
                <input node_ref=field placeholder=txt("Écris un message") aria-label=txt("Message") maxlength="2000" autocomplete="off" prop:value=text
                    on:input:target=move |ev| text.set(ev.target().value())/>
                <button class="icon send" title=txt("Envoyer") aria-label=txt("Envoyer") disabled=move || text.with(|t| t.trim().is_empty())><Icon name="send"/></button>
            </form>
        </div>
    }
}

/// Choix d'un titre, d'un album ou d'une playlist a envoyer.
#[component]
fn Music(give: Callback<Shared>) -> impl IntoView {
    let app = app();
    let query = RwSignal::new(String::new());
    let Finder { results, busy } = Finder::new(move || query.get(), 1, 6);
    let mine = LocalResource::new(|| async { api::get("/me/playlists", &[("limit", "30".into())]).await });
    let field = NodeRef::<html::Input>::new();
    Effect::new(move |_| {
        if let Some(input) = field.get() {
            let _ = input.focus();
        }
    });
    let line = move |shared: Shared| {
        let (cover, title, sub) = match &shared {
            Shared::Track(t) => (t.thumb.clone(), t.name.clone(), tf("Titre · {}", &[&t.artists()])),
            Shared::List(c) => (c.cover.clone(), c.name.clone(), if c.sub.is_empty() { c.kind.label().into() } else { format!("{} · {}", c.kind.label(), c.sub) }),
        };
        view! {
            <button type="button" class="mini" on:click=move |_| give.run(shared.clone())>
                <img src=cover alt="" loading="lazy"/>
                <div class="now"><strong>{title}</strong><span>{sub}</span></div>
                <Icon name="send"/>
            </button>
        }
    };
    let lists = move |v: &serde_json::Value| Card::list(v).into_iter().map(Shared::List).map(line).collect_view();
    view! {
        <div class="tray music" role="group" aria-label=txt("Musique à envoyer")>
            <label class="palette-field">
                <Icon name="search"/>
                <input node_ref=field placeholder=txt("Un titre, un album, une playlist") aria-label=txt("Chercher une musique à envoyer") spellcheck="false" maxlength="200"
                    on:input:target=move |ev| query.set(ev.target().value())/>
            </label>
            <div class="palette-list">
                {move || if query.with(|q| q.trim().is_empty()) {
                    view! {
                        {move || app.track.get().map(|t| view! { <p class="tray-title">{txt("En ce moment")}</p> {line(Shared::Track(t))} })}
                        <p class="tray-title">{txt("Tes playlists")}</p>
                        {move || mine.get().map_or_else(waiting, |r| match r {
                            Ok(v) => lists(&v["items"]).into_any(),
                            Err(e) => failure(e),
                        })}
                    }.into_any()
                } else {
                    match results.get() {
                        None => waiting(),
                        Some(Err(e)) => failure(e),
                        Some(Ok(v)) => {
                            let tracks = Track::list(&v["tracks"]["items"]);
                            let none = !busy.get() && tracks.is_empty() && ["albums", "playlists"].iter().all(|k| Card::list(&v[*k]["items"]).is_empty());
                            view! {
                                {none.then(|| view! { <p class="muted">{txt("Aucun résultat.")}</p> })}
                                {tracks.into_iter().map(Shared::Track).map(line).collect_view()}
                                {lists(&v["albums"]["items"])}
                                {lists(&v["playlists"]["items"])}
                            }.into_any()
                        }
                    }
                }}
            </div>
        </div>
    }
}

// ---- Partage depuis le reste de l'appli ----

#[component]
pub fn Sharer(shared: Shared) -> impl IntoView {
    let app = app();
    let social = app.social;
    let close = move || social.sharing.set(None);
    let (cover, title, sub) = match &shared {
        Shared::Track(t) => (t.thumb.clone(), t.name.clone(), t.artists()),
        Shared::List(c) => (c.cover.clone(), c.name.clone(), c.kind.label().to_string()),
    };
    let shared = StoredValue::new(shared);
    let sent = RwSignal::new(Vec::<String>::new());
    let people = social.friends.get_untracked();
    let button = NodeRef::<html::Button>::new();
    Effect::new(move |_| {
        if let Some(button) = button.get() {
            let _ = button.focus();
        }
    });
    let list = if people.is_empty() {
        view! {
            <div class="picker-lock">
                <Sticker name="salut"/>
                <h2>{txt("Ajoute d'abord un ami")}</h2>
                <p class="muted">{txt("Échangez vos ID dans la page Amis, et vous pourrez vous envoyer de la musique.")}</p>
                <button class="primary" on:click=move |_| { close(); app.set_full(false); app.go(Route::Friends) }>{txt("Ouvrir la page Amis")}</button>
            </div>
        }.into_any()
    } else {
        people.into_iter().enumerate().map(|(i, f)| {
            let id = StoredValue::new(f.id.clone());
            let done = Memo::new(move |_| sent.with(|s| id.with_value(|id| s.contains(id))));
            let give = move |_| if !done.get_untracked() {
                let (kind, body) = shared.with_value(Shared::body);
                social.send(app, id.get_value(), kind, body);
                sent.update(|s| s.push(id.get_value()));
            };
            view! {
                <button class="mini rise" class:given=done style:--i=i.min(14).to_string() on:click=give>
                    <Face id=f.id name=f.name.clone() online=f.online/>
                    <div class="now"><strong>{named(&f.name)}</strong><span>{move || if done.get() { txt("Envoyé") } else { txt("Envoyer") }}</span></div>
                    {move || if done.get() { view! { <Icon name="check"/> } } else { view! { <Icon name="send"/> } }}
                </button>
            }
        }).collect_view().into_any()
    };
    view! {
        <div class="palette-veil" on:click=move |_| close()>
            <div class="palette picker sharer glass" data-glass="" role="dialog" aria-label=txt("Envoyer à un ami") on:click=|e| e.stop_propagation()>
                <header class="mini">
                    <img src=cover alt=""/>
                    <div class="now"><strong>{title}</strong><span>{sub}</span></div>
                    <button class="soft" node_ref=button on:click=move |_| close()>{txt("Fermer")}</button>
                </header>
                <div class="palette-list">{list}</div>
            </div>
        </div>
    }
}

/// Bouton de la page Apparence : efface le compte Amis du relais.
#[component]
pub fn Erase() -> impl IntoView {
    let app = app();
    let social = app.social;
    let asking = RwSignal::new(false);
    move || if social.on.get() != Some(true) {
        ().into_any()
    } else if asking.get() {
        view! {
            <span class="muted">{txt("Effacer ton ID, tes amis et tes messages ?")}</span>
            <button class="soft" on:click=move |_| { asking.set(false); social.reset(app, false) }>{txt("Oui, tout effacer")}</button>
            <button class="soft" on:click=move |_| asking.set(false)>{txt("Non")}</button>
        }.into_any()
    } else {
        view! { <button class="soft" on:click=move |_| asking.set(true)>{txt("Supprimer mon compte Amis")}</button> }.into_any()
    }
}
