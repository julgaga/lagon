//! Artistes suivis : l'abonnement est celui de Spotify, donc le meme partout.

use std::collections::HashMap;

use gloo_timers::future::TimeoutFuture;
use leptos::{prelude::*, task::spawn_local};
use serde_json::{json, Value};

use crate::{
    api::{self, Card},
    i18n::{tf, txt},
    pages::{failure, sleeves, waiting, Icon},
    palette::plain,
    picker::{denied, Allow},
    search::Finder,
    state::{app, App, Route},
    theme,
};

const NEWS: &str = "news";
/// Les sorties d'un artiste sont redemandees au bout de 12 heures.
const FRESH: f64 = 12.0 * 3600.0 * 1000.0;
/// Artistes verifies a chaque visite : Spotify bloque les applis trop bavardes.
const BATCH: usize = 30;
const DAY: f64 = 24.0 * 3600.0 * 1000.0;

/// Sorties deja vues : artiste -> (heure, albums).
type News = HashMap<String, (f64, Vec<Value>)>;

#[derive(Clone, Copy)]
pub struct Fans {
    /// `None` tant que Spotify n'a pas donne la liste.
    list: RwSignal<Option<Vec<Card>>>,
    error: RwSignal<Option<String>>,
    /// La connexion date d'avant cette page : il manque une autorisation.
    locked: RwSignal<bool>,
    /// Abonnement a terminer une fois l'autorisation donnee.
    pending: StoredValue<Option<Card>>,
    news: RwSignal<News>,
    searching: StoredValue<bool>,
    loading: StoredValue<bool>,
}

/// Jour `ago` jours avant maintenant, comme Spotify l'ecrit.
fn day(ago: f64) -> String {
    let date = js_sys::Date::new(&(js_sys::Date::now() - ago * DAY).into());
    String::from(date.to_iso_string()).chars().take(10).collect()
}

/// Garde les vraies sorties de l'artiste, reduites a ce qui est affiche.
fn releases(found: &Value, artist: &str, since: &str) -> Vec<Value> {
    let list = found["albums"]["items"].as_array().into_iter().flatten();
    list.filter(|a| a["release_date"].as_str().is_some_and(|d| d >= since))
        .filter(|a| a["album_type"] != "compilation" && a["artists"].as_array().is_some_and(|l| l.iter().any(|p| p["id"] == artist)))
        .map(|a| {
            json!({
                "id": a["id"], "uri": a["uri"], "name": a["name"], "type": "album",
                "release_date": a["release_date"], "images": a["images"],
                "artists": a["artists"].as_array().into_iter().flatten().map(|p| json!({ "uri": p["uri"], "name": p["name"] })).collect::<Vec<_>>(),
            })
        })
        .collect()
}

/// Les sorties des artistes suivis, la plus recente d'abord.
fn latest(news: &News, artists: &[Card], since: &str) -> Vec<Card> {
    let mut all: Vec<&Value> = artists.iter().filter_map(|a| news.get(&a.id)).flat_map(|(_, l)| l).collect();
    let date = |v: &Value| v["release_date"].as_str().unwrap_or_default().to_string();
    all.retain(|v| date(v).as_str() >= since);
    all.sort_by_key(|v| std::cmp::Reverse(date(v)));
    let mut seen = std::collections::HashSet::new();
    all.retain(|v| seen.insert(v["id"].as_str().unwrap_or_default()));
    all.into_iter().take(12).filter_map(Card::parse).collect()
}

impl Fans {
    pub fn new() -> Self {
        let news = theme::storage(NEWS).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Self {
            list: RwSignal::new(None),
            error: RwSignal::new(None),
            locked: RwSignal::new(false),
            pending: StoredValue::new(None),
            news: RwSignal::new(news),
            searching: StoredValue::new(false),
            loading: StoredValue::new(false),
        }
    }

    /// Un autre compte peut se connecter ensuite.
    pub fn reset(self) {
        self.list.set(None);
        self.error.set(None);
        self.locked.set(false);
        self.pending.set_value(None);
        self.news.set(News::new());
        theme::forget(NEWS);
    }

    fn load(self) {
        if self.loading.get_value() {
            return;
        }
        self.loading.set_value(true);
        spawn_local(async move {
            let result = Self::fetch().await;
            self.loading.set_value(false);
            match result {
                Ok(list) => {
                    self.error.set(None);
                    self.locked.set(false);
                    self.list.set(Some(list));
                    self.look().await;
                }
                Err(e) if denied(&e) => self.locked.set(true),
                Err(e) => self.error.set(Some(e)),
            }
        });
    }

    async fn fetch() -> Result<Vec<Card>, String> {
        let mut list = Vec::new();
        let mut after = String::new();
        // 1000 artistes au plus.
        for _ in 0..20 {
            let mut query = vec![("type", "artist".to_string()), ("limit", "50".into())];
            if !after.is_empty() {
                query.push(("after", after));
            }
            let v = api::get("/me/following", &query).await?;
            let page = &v["artists"];
            list.extend(Card::list(&page["items"]));
            match page["cursors"]["after"].as_str().filter(|_| !page["next"].is_null()) {
                Some(next) => after = next.to_string(),
                None => break,
            }
        }
        list.sort_by_cached_key(|c| plain(&c.name));
        Ok(list)
    }

    /// Cherche les sorties recentes, un artiste apres l'autre.
    async fn look(self) {
        if self.searching.get_value() {
            return;
        }
        self.searching.set_value(true);
        let artists = self.list.get_untracked().unwrap_or_default();
        let now = js_sys::Date::now();
        let seen = |id: &str| self.news.with_untracked(|n| n.get(id).map_or(0.0, |(at, _)| *at));
        let mut old: Vec<Card> = artists.iter().filter(|a| now - seen(&a.id) > FRESH).cloned().collect();
        old.sort_by(|a, b| seen(&a.id).total_cmp(&seen(&b.id)));
        let since = day(90.0);
        let years = format!("{}-{}", &since[..4], &day(0.0)[..4]);
        for artist in old.into_iter().take(BATCH) {
            let query = [
                ("q", format!("artist:\"{}\" year:{years}", artist.name.replace('"', ""))),
                ("type", "album".into()),
                ("limit", "10".into()),
            ];
            // Au moindre refus, on n'insiste pas : ce sera pour la prochaine visite.
            let Ok(found) = api::get("/search", &query).await else { break };
            let list = releases(&found, &artist.id, &since);
            self.news.update(|n| {
                n.insert(artist.id, (now, list));
            });
            TimeoutFuture::new(150).await;
        }
        self.searching.set_value(false);
        if let Some(list) = self.list.get_untracked() {
            self.news.update_untracked(|n| n.retain(|id, _| list.iter().any(|a| a.id == *id)));
        }
        if let Ok(text) = self.news.with_untracked(serde_json::to_string) {
            theme::store(NEWS, &text);
        }
    }

    fn place(self, artist: &Card, on: bool) {
        self.list.update(|list| {
            let Some(list) = list else { return };
            list.retain(|a| a.id != artist.id);
            if on {
                list.push(artist.clone());
                list.sort_by_cached_key(|c| plain(&c.name));
            }
        });
    }

    /// S'abonne ou se desabonne ; `state` est le bouton touche.
    fn follow(self, app: App, artist: Card, on: bool, state: RwSignal<Option<bool>>) {
        state.set(Some(on));
        self.place(&artist, on);
        spawn_local(async move {
            let method = if on { "PUT" } else { "DELETE" };
            match api::call(method, "/me/library", &[("uris", artist.uri.clone())], None).await {
                Ok(_) if on => {
                    app.say(tf("Abonné à {}", &[&artist.name]));
                    if self.list.with_untracked(Option::is_some) {
                        self.look().await;
                    } else if app.route.get_untracked() == Route::Artists {
                        self.load();
                    }
                }
                Ok(_) => app.say(tf("Tu ne suis plus {}", &[&artist.name])),
                Err(e) => {
                    state.try_set(Some(!on));
                    self.place(&artist, !on);
                    if denied(&e) {
                        self.pending.set_value(on.then_some(artist));
                        self.locked.set(true);
                        app.go(Route::Artists);
                    } else {
                        app.fail(e);
                        if self.list.with_untracked(Option::is_none) && app.route.get_untracked() == Route::Artists {
                            self.load();
                        }
                    }
                }
            }
        });
    }
}

/// Bouton « S'abonner » d'un artiste.
#[component]
pub fn Follow(artist: Card) -> impl IntoView {
    let app = app();
    let fans = app.fans;
    let state = RwSignal::new(None::<bool>);
    let (id, uri) = (artist.id.clone(), artist.uri.clone());
    let known = Memo::new(move |_| fans.list.with(|l| l.as_ref().map(|l| l.iter().any(|a| a.id == id))));
    Effect::new(move |_| match known.get() {
        Some(on) => state.set(Some(on)),
        None => {
            let uri = uri.clone();
            spawn_local(async move {
                // Sans l'autorisation, le bouton reste la et la demandera.
                let on = api::get("/me/library/contains", &[("uris", uri)]).await.is_ok_and(|v| v[0] == true);
                if state.try_get_untracked() == Some(None) {
                    state.try_set(Some(on));
                }
            });
        }
    });
    let on = Memo::new(move |_| state.get() == Some(true));
    let name = artist.name.clone();
    let artist = StoredValue::new(artist);
    view! {
        <button class="follow" class:on=on disabled=move || state.get().is_none() aria-pressed=move || on.get().to_string()
            aria-label=move || if on.get() { tf("Se désabonner de {}", &[&name]) } else { tf("S'abonner à {}", &[&name]) }
            on:click=move |_| fans.follow(app, artist.get_value(), !on.get_untracked(), state)>
            {move || if on.get() {
                view! { <Icon name="check"/><span>{txt("Abonné")}</span> }.into_any()
            } else {
                view! { <Icon name="add"/><span>{txt("S'abonner")}</span> }.into_any()
            }}
        </button>
    }
}

#[component]
fn Fan(artist: Card, index: usize) -> impl IntoView {
    let app = app();
    let (route, uri) = (artist.route(), artist.uri.clone());
    view! {
        <article class="sleeve round fan rise" style:--i=index.min(14).to_string()>
            <div class="sleeve-art tilt">
                <img src=artist.cover.clone() alt="" loading="lazy"/>
                <button class="sleeve-play" aria-label=tf("Écouter {}", &[&artist.name]) on:click=move |_| app.play_context(uri.clone(), None)><Icon name="play"/></button>
            </div>
            <button class="sleeve-name" on:click=move |_| app.go(route.clone())><strong>{artist.name.clone()}</strong></button>
            <Follow artist/>
        </article>
    }
}

fn grid(list: Vec<Card>) -> impl IntoView {
    view! { <div class="grid">{list.into_iter().enumerate().map(|(index, artist)| view! { <Fan artist index/> }).collect_view()}</div> }
}

#[component]
pub fn Artists() -> impl IntoView {
    let app = app();
    let fans = app.fans;
    fans.load();
    let query = RwSignal::new(String::new());
    let Finder { results, busy } = Finder::new(move || query.get(), 2, 10);
    let typing = Memo::new(move |_| query.with(|q| q.trim().chars().count() >= 2));
    let news = Memo::new(move |_| {
        let since = day(90.0);
        fans.list.with(|l| fans.news.with(|n| latest(n, l.as_deref().unwrap_or_default(), &since)))
    });
    let top = LocalResource::new(|| async {
        let query = [("limit", "20".into()), ("time_range", "medium_term".into())];
        api::get("/me/top/artists", &query).await.map(|v| Card::list(&v["items"])).unwrap_or_default()
    });
    // Choisies une fois : s'abonner ne fait pas disparaitre la carte sous la souris.
    let ideas = Memo::new(move |old: Option<&Vec<Card>>| {
        if let Some(old) = old.filter(|o| !o.is_empty()) {
            return old.clone();
        }
        let (Some(top), true) = (top.get(), fans.list.with(Option::is_some)) else { return Vec::new() };
        let known = |a: &Card| fans.list.with_untracked(|l| l.as_ref().is_some_and(|l| l.iter().any(|b| a.id == b.id)));
        top.into_iter().filter(|a| !known(a)).take(6).collect()
    });
    let allowed = move || {
        fans.locked.set(false);
        // L'abonnement d'abord : la liste demandee ensuite le contiendra.
        match fans.pending.try_update_value(Option::take).flatten() {
            Some(artist) => fans.follow(app, artist, true, RwSignal::new(None)),
            None => fans.load(),
        }
    };
    let found = move || match results.get() {
        None => waiting(),
        Some(Err(e)) => failure(e),
        Some(Ok(v)) => {
            let list = Card::list(&v["artists"]["items"]);
            if list.is_empty() {
                view! { <p class="muted notice">{txt("Aucun artiste à ce nom.")}</p> }.into_any()
            } else {
                grid(list).into_any()
            }
        }
    };
    // Une carte dont on vient de se desabonner reste jusqu'a la prochaine visite.
    let shown = Memo::new(move |old: Option<&Option<Vec<Card>>>| {
        let mut list = fans.list.get()?;
        let gone = old.and_then(Option::as_ref).into_iter().flatten().filter(|a| !list.iter().any(|b| a.id == b.id));
        let gone: Vec<Card> = gone.cloned().collect();
        list.extend(gone);
        list.sort_by_cached_key(|c| plain(&c.name));
        Some(list)
    });
    let state = Memo::new(move |_| shown.with(|l| l.as_ref().map(Vec::is_empty)));
    let mine = move || match state.get() {
        Some(true) => view! {
            <p class="muted notice">{txt("Tu ne suis encore personne. Cherche un artiste au-dessus et abonne-toi : ses nouveautés arriveront ici.")}</p>
        }.into_any(),
        Some(false) => view! {
            <div class="grid">
                <For each=move || shown.get().unwrap_or_default().into_iter().enumerate() key=|(_, a)| a.id.clone() let((index, artist))>
                    <Fan artist index/>
                </For>
            </div>
        }.into_any(),
        None => match fans.error.get() {
            Some(e) => view! {
                {failure(e)}
                <button class="soft" on:click=move |_| { fans.error.set(None); fans.load() }>{txt("Réessayer")}</button>
            }.into_any(),
            None => waiting(),
        },
    };
    view! {
        <h1 class="title">{txt("Artistes")}</h1>
        {move || if fans.locked.get() {
            view! {
                <div class="allow glass" data-glass="">
                    <Allow why=txt("Pour voir et changer tes abonnements, Spotify a besoin de ton accord. La page s'ouvre dans ton navigateur, et c'est une seule fois.") done=allowed/>
                </div>
            }.into_any()
        } else {
            view! {
                <label class="search">
                    <Icon name="search"/>
                    <input type="search" placeholder=txt("Trouver un artiste à suivre") aria-label=txt("Trouver un artiste à suivre")
                        spellcheck="false" maxlength="100" prop:value=query on:input:target=move |ev| query.set(ev.target().value())/>
                </label>
                {move || if typing.get() {
                    view! { <div class="found" class:stale=busy>{found}</div> }.into_any()
                } else {
                    view! {
                        {move || Some(news.get()).filter(|l| !l.is_empty()).map(|l| view! {
                            <h2>{txt("Nouveautés")}</h2>
                            <p class="muted sub">{txt("Les sorties de tes artistes, ces trois derniers mois.")}</p>
                            {sleeves(l)}
                        })}
                        <h2>{txt("Tes abonnements")}</h2>
                        {mine}
                        {move || Some(ideas.get()).filter(|l| !l.is_empty()).map(|l| view! {
                            <h2>{txt("Tu les écoutes souvent")}</h2>
                            {grid(l)}
                        })}
                    }.into_any()
                }}
            }.into_any()
        }}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn album(id: &str, artist: &str, date: &str) -> Value {
        json!({ "id": id, "uri": format!("spotify:album:{id}"), "name": id, "type": "album", "album_type": "single",
            "release_date": date, "artists": [{ "id": artist, "uri": format!("spotify:artist:{artist}"), "name": artist }] })
    }

    #[test]
    fn seulement_ses_sorties_recentes() {
        let found = json!({ "albums": { "items": [album("a", "x", "2026-12-01"), album("b", "autre", "2026-12-02"), album("c", "x", "2026-01-01"), album("d", "x", "2026")] } });
        let list = releases(&found, "x", "2026-09-25");
        assert_eq!(list.iter().map(|a| a["id"].as_str().unwrap()).collect::<Vec<_>>(), ["a"]);
    }

    #[test]
    fn nouveautes_triees_sans_doublon() {
        let card = |id: &str| Card::parse(&json!({ "type": "artist", "id": id, "uri": "u", "name": id })).unwrap();
        let mut news = News::new();
        news.insert("x".into(), (0.0, vec![album("a", "x", "2026-12-01"), album("duo", "x", "2026-12-20")]));
        news.insert("y".into(), (0.0, vec![album("duo", "x", "2026-12-20"), album("vieux", "y", "2026-01-01")]));
        news.insert("z".into(), (0.0, vec![album("quitte", "z", "2026-12-22")]));
        let list = latest(&news, &[card("x"), card("y")], "2026-09-25");
        assert_eq!(list.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["duo", "a"]);
    }
}
