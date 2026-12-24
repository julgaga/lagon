use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

use crate::{i18n::txt, state::Route};

#[wasm_bindgen(js_namespace = ["window", "bridge"])]
extern "C" {
    #[wasm_bindgen(js_name = invoke, catch)]
    async fn js_invoke(command: &str, args: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = startPlayer)]
    pub fn start_player(volume: f64);
    #[wasm_bindgen(js_name = stopPlayer)]
    pub fn stop_player();
    #[wasm_bindgen(js_name = command, catch)]
    async fn js_command(name: &str, value: JsValue) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = refreshGlass)]
    pub fn refresh_glass();
    /// Eclaire un element et place la carte de la visite a cote.
    pub fn spotlight(light: &web_sys::HtmlElement, card: &web_sys::HtmlElement, selector: &str);
    /// Dessine le son autour du disque tant que `canvas` est a l'ecran.
    pub fn visualize(canvas: &web_sys::HtmlCanvasElement, playing: &Closure<dyn Fn() -> bool>);
    #[wasm_bindgen(js_name = setEqualizer)]
    pub fn set_equalizer(json: &str);
    /// Relaie un evenement Tauri vers la page.
    pub fn forward(name: &str);
    pub fn send(target: &str, name: &str, payload: &str);
    #[wasm_bindgen(js_name = isMini)]
    pub fn is_mini() -> bool;
    #[wasm_bindgen(js_name = isSlow)]
    pub fn is_slow() -> bool;
    /// `false` dans un navigateur, en mode demo.
    #[wasm_bindgen(js_name = isApp)]
    pub fn is_app() -> bool;
    #[wasm_bindgen(js_name = pixels, catch)]
    async fn js_pixels(url: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = copy, catch)]
    async fn js_copy(text: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = keyNames, catch)]
    async fn js_key_names(codes: &str) -> Result<JsValue, JsValue>;
}

fn message(error: JsValue) -> String {
    error
        .as_string()
        .or_else(|| js_sys::Reflect::get(&error, &"message".into()).ok()?.as_string())
        .unwrap_or_else(|| txt("Erreur inconnue").into())
}

pub async fn pixels(url: &str) -> Option<Vec<u8>> {
    js_pixels(url).await.ok().map(|v| js_sys::Uint8Array::new(&v).to_vec())
}

/// Lettre gravee sur chaque touche physique, si le systeme la connait.
pub async fn key_names(codes: &[&str]) -> Option<Vec<String>> {
    let found = js_key_names(&codes.join(",")).await.ok()?.as_string()?;
    let names: Vec<String> = found.split('\n').map(|n| n.to_uppercase()).collect();
    (names.len() == codes.len()).then_some(names)
}

pub async fn copy(text: &str) -> bool {
    js_copy(text).await.is_ok()
}

pub async fn invoke(command: &str, args: Value) -> Result<Value, String> {
    let result = js_invoke(command, &args.to_string()).await.map_err(message)?;
    let text = result.as_string().unwrap_or_else(|| "null".into());
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Commande au lecteur integre.
pub async fn sdk(name: &str, value: Option<f64>) -> Result<(), String> {
    let value = value.map_or(JsValue::NULL, JsValue::from_f64);
    js_command(name, value).await.map(|_| ()).map_err(message)
}

pub async fn call(
    method: &str,
    path: &str,
    query: &[(&str, String)],
    body: Option<Value>,
) -> Result<Value, String> {
    invoke("api", json!({ "method": method, "path": path, "query": query, "body": body })).await
}

pub async fn get(path: &str, query: &[(&str, String)]) -> Result<Value, String> {
    call("GET", path, query, None).await
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Track {
    pub uri: String,
    pub id: String,
    pub name: String,
    /// Identifiant et nom de chaque artiste.
    pub people: Vec<(String, String)>,
    pub album: String,
    pub album_id: String,
    pub cover: String,
    pub thumb: String,
    pub duration: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Album,
    Playlist,
    Artist,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Album => txt("Album"),
            Kind::Playlist => txt("Playlist"),
            Kind::Artist => txt("Artiste"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub kind: Kind,
    pub people: Vec<(String, String)>,
    pub id: String,
    pub uri: String,
    pub name: String,
    pub sub: String,
    pub cover: String,
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

fn people(artists: &Value) -> Vec<(String, String)> {
    let list = artists.as_array().into_iter().flatten();
    list.map(|a| {
        // Le lecteur integre ne donne que l'URI.
        let uri = a["uri"].as_str().unwrap_or_default();
        (uri.rsplit(':').next().unwrap_or_default().to_string(), text(&a["name"]))
    })
    .collect()
}

fn names(people: &[(String, String)]) -> String {
    people.iter().map(|(_, name)| name.as_str()).collect::<Vec<_>>().join(", ")
}

/// Plus grande image, ou la plus petite d'au moins `min` pixels.
fn image(images: &Value, min: Option<u64>) -> String {
    let list: Vec<&Value> = images.as_array().into_iter().flatten().collect();
    let width = |i: &&&Value| i["width"].as_u64().unwrap_or(640);
    let pick = match min {
        Some(min) => list.iter().filter(|i| width(i) >= min).min_by_key(width),
        None => list.iter().max_by_key(width),
    };
    pick.or(list.first()).map(|i| text(&i["url"])).unwrap_or_default()
}

impl Track {
    /// `None` pour les titres retires du catalogue ou les fichiers locaux.
    pub fn parse(value: &Value) -> Option<Self> {
        let uri = value["uri"].as_str().filter(|u| u.starts_with("spotify:track:"))?;
        let album = &value["album"];
        let album_uri = album["uri"].as_str().unwrap_or_default();
        Some(Self {
            uri: uri.to_string(),
            id: text(&value["id"]),
            name: text(&value["name"]),
            people: people(&value["artists"]),
            album: text(&album["name"]),
            album_id: album_uri.rsplit(':').next().unwrap_or_default().to_string(),
            cover: image(&album["images"], None),
            thumb: image(&album["images"], Some(64)),
            duration: value["duration_ms"].as_f64().unwrap_or(0.0),
        })
    }

    pub fn artists(&self) -> String {
        names(&self.people)
    }

    /// Accepte un titre nu, ou enveloppe dans `item` (playlist) ou `track`.
    pub fn list(items: &Value) -> Vec<Self> {
        let list = items.as_array().into_iter().flatten();
        list.filter_map(|v| {
            let inner = if v["item"].is_object() {
                &v["item"]
            } else if v["track"].is_object() {
                &v["track"]
            } else {
                v
            };
            Self::parse(inner)
        })
        .collect()
    }
}

impl Card {
    pub fn route(&self) -> Route {
        let id = self.id.clone();
        match self.kind {
            Kind::Album => Route::Album(id),
            Kind::Playlist => Route::Playlist(id),
            Kind::Artist => Route::Artist(id),
        }
    }

    pub fn parse(value: &Value) -> Option<Self> {
        let kind = match value["type"].as_str()? {
            "album" => Kind::Album,
            "artist" => Kind::Artist,
            _ => Kind::Playlist,
        };
        let people = people(&value["artists"]);
        let sub = match kind {
            Kind::Album => names(&people),
            Kind::Playlist => text(&value["owner"]["display_name"]),
            Kind::Artist => String::new(),
        };
        Some(Self {
            kind,
            people,
            id: value["id"].as_str()?.to_string(),
            uri: text(&value["uri"]),
            name: text(&value["name"]),
            sub,
            cover: image(&value["images"], Some(300)),
        })
    }

    pub fn list(items: &Value) -> Vec<Self> {
        items.as_array().into_iter().flatten().filter_map(Self::parse).collect()
    }
}

pub fn clock(ms: f64) -> String {
    let seconds = (ms / 1000.0).max(0.0) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
