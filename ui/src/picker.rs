//! Fenetre « Ajouter a une playlist ».

use leptos::{html, prelude::*, task::spawn_local};
use serde_json::{json, Value};

use crate::{
    api::{self, Track},
    i18n::{tf, txt},
    pages::{failure, login_texts, waiting, Icon},
    palette::plain,
    peek::songs,
    state::app,
    theme,
};

#[derive(Clone, Debug, PartialEq)]
struct Target {
    id: String,
    name: String,
    cover: String,
    total: u64,
}

/// Playlists que `me` peut modifier : les siennes et les collaboratives.
fn editable(page: &Value, me: &str) -> Vec<Target> {
    let list = page["items"].as_array().into_iter().flatten();
    list.filter(|p| p["owner"]["id"] == me || p["collaborative"] == true)
        .filter_map(|p| {
            Some(Target {
                id: p["id"].as_str()?.into(),
                name: p["name"].as_str().unwrap_or(txt("Sans nom")).into(),
                cover: p["images"][0]["url"].as_str().unwrap_or_default().into(),
                total: p["items"]["total"].as_u64().or(p["tracks"]["total"].as_u64()).unwrap_or(0),
            })
        })
        .collect()
}

async fn load() -> Result<Vec<Target>, String> {
    let me = api::get("/me", &[]).await?;
    let me = me["id"].as_str().unwrap_or_default();
    let mut list = Vec::new();
    // 500 playlists au plus : au-dela, la liste serait trop lente a charger.
    for page in 0..10 {
        let query = [("limit", "50".into()), ("offset", (page * 50).to_string())];
        let v = api::get("/me/playlists", &query).await?;
        list.extend(editable(&v, me));
        if v["next"].is_null() {
            break;
        }
    }
    Ok(list)
}

/// Spotify demande une nouvelle autorisation.
pub fn denied(error: &str) -> bool {
    error.contains("Spotify 403") && error.to_lowercase().contains("scope")
}

/// Redonne la main a Spotify pour une autorisation qui manque.
#[component]
pub fn Allow(why: &'static str, #[prop(into)] done: Callback<()>) -> impl IntoView {
    let app = app();
    let busy = RwSignal::new(false);
    // Seule la derniere page ouverte compte.
    let attempt = StoredValue::new(0);
    let allow = move |_| {
        attempt.update_value(|n| *n += 1);
        let mine = attempt.get_value();
        busy.set(true);
        spawn_local(async move {
            let id = theme::storage("clientId").unwrap_or_default();
            let result = api::invoke("login", json!({ "clientId": id, "texts": login_texts() })).await;
            let left = attempt.try_get_value();
            if result.is_err() && left != Some(mine) {
                return;
            }
            busy.try_set(false);
            match result {
                Ok(_) if left.is_some() => done.run(()),
                Ok(_) => {}
                Err(e) => app.fail(e),
            }
        });
    };
    view! {
        <div class="picker-lock">
            <h2>{txt("Une autorisation à donner")}</h2>
            <p class="muted">{why}</p>
            <button class="primary" on:click=allow>
                {move || if busy.get() { txt("Rouvrir la page Spotify") } else { txt("Autoriser dans Spotify") }}
            </button>
        </div>
    }
}

#[component]
pub fn Picker(track: Track) -> impl IntoView {
    let app = app();
    let query = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let locked = RwSignal::new(false);
    let field = NodeRef::<html::Input>::new();
    Effect::new(move |_| {
        if let Some(input) = field.get() {
            let _ = input.focus();
        }
    });
    let list = LocalResource::new(load);
    let close = move || app.adding.set(None);
    let uri = StoredValue::new(track.uri.clone());

    // `id` vide : cree d'abord la playlist.
    let add = move |id: String, name: String| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        spawn_local(async move {
            let result = async {
                let id = if id.is_empty() {
                    let body = json!({ "name": name, "public": false });
                    let new = api::call("POST", "/me/playlists", &[], Some(body)).await?;
                    new["id"].as_str().ok_or(txt("Spotify n'a pas créé la playlist"))?.to_string()
                } else {
                    id
                };
                let body = json!({ "uris": [uri.get_value()] });
                api::call("POST", &format!("/playlists/{id}/items"), &[], Some(body)).await
            }
            .await;
            busy.try_set(false);
            match result {
                Ok(_) => {
                    app.say(tf("Ajouté à {}", &[&name]));
                    app.adding.try_set(None);
                }
                Err(e) if denied(&e) => {
                    locked.try_set(true);
                }
                Err(e) => app.fail(e),
            }
        });
    };
    let choices = move || {
        let name = query.get().trim().to_string();
        let text = plain(&name);
        list.get().map(|result| match result {
            Err(e) => failure(e),
            Ok(all) => {
                let found: Vec<_> = all.into_iter().filter(|p| plain(&p.name).contains(&text)).collect();
                let create = (!name.is_empty()).then(|| {
                    let label = tf("Créer « {} »", &[&name]);
                    view! {
                        <button class="mini" disabled=busy on:click=move |_| add(String::new(), name.clone())>
                            <span class="mini-icon"><Icon name="add"/></span>
                            <div class="now"><strong>{label}</strong><span>{txt("Nouvelle playlist privée")}</span></div>
                        </button>
                    }
                });
                let empty = (found.is_empty() && create.is_none())
                    .then(|| view! { <p class="muted">{txt("Aucune playlist à toi. Écris un nom pour en créer une.")}</p> });
                view! {
                    {empty}
                    {found.into_iter().map(|p| {
                        let (id, name) = (p.id, p.name.clone());
                        let count = songs(p.total);
                        view! {
                            <button class="mini" disabled=busy on:click=move |_| add(id.clone(), name.clone())>
                                {if p.cover.is_empty() {
                                    view! { <span class="mini-icon"><Icon name="library"/></span> }.into_any()
                                } else {
                                    view! { <img src=p.cover alt="" loading="lazy"/> }.into_any()
                                }}
                                <div class="now"><strong>{p.name}</strong><span>{count}</span></div>
                            </button>
                        }
                    }).collect_view()}
                    {create}
                }.into_any()
            }
        }).unwrap_or_else(waiting)
    };
    let artists = track.artists();
    view! {
        <div class="palette-veil" on:click=move |_| close()
            on:keydown=move |e| if e.key() == "Escape" { e.stop_propagation(); close() }>
            <div class="palette picker glass" data-glass="" role="dialog" aria-label=txt("Ajouter à une playlist") on:click=|e| e.stop_propagation()>
                <header class="mini">
                    <img src=track.thumb alt=""/>
                    <div class="now"><strong>{track.name}</strong><span>{artists}</span></div>
                    <button class="soft" on:click=move |_| close()>{txt("Fermer")}</button>
                </header>
                {move || if locked.get() {
                    view! {
                        <Allow why=txt("Pour modifier tes playlists, Spotify a besoin de ton accord. La page s'ouvre dans ton navigateur, et c'est une seule fois.")
                            done=move || { locked.set(false); app.say(txt("C'est autorisé, choisis ta playlist")) }/>
                    }.into_any()
                } else {
                    view! {
                        <label class="palette-field">
                            <Icon name="search"/>
                            <input node_ref=field placeholder=txt("Cherche une playlist ou crée-en une") aria-label=txt("Chercher ou créer une playlist")
                                spellcheck="false" maxlength="100" prop:value=query
                                on:input:target=move |ev| query.set(ev.target().value())/>
                        </label>
                        <div class="palette-list">{choices}</div>
                    }.into_any()
                }}
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seulement_les_playlists_modifiables() {
        let page = json!({ "items": [
            { "id": "a", "name": "A", "owner": { "id": "moi" }, "items": { "total": 3 }, "images": null },
            { "id": "b", "name": "B", "owner": { "id": "autre" } },
            { "id": "c", "name": "C", "owner": { "id": "autre" }, "collaborative": true, "tracks": { "total": 1 } },
        ]});
        let list = editable(&page, "moi");
        assert_eq!(list.iter().map(|p| (p.id.as_str(), p.total)).collect::<Vec<_>>(), [("a", 3), ("c", 1)]);
    }

    #[test]
    fn autorisation_manquante() {
        assert!(denied("Spotify 403 : Insufficient client scope"));
        assert!(!denied("Spotify 403 : Forbidden"));
    }
}
