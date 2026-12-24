use leptos::prelude::*;
use crate::color::Tint;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub accent: String,
    pub back: String,
    pub glow: String,
    pub ink: String,
    /// Fond : pochette du titre en cours, ou degrade.
    pub cover: bool,
    /// Couleurs tirees de la pochette.
    pub auto: bool,
    pub vinyl: String,
    pub glass: f64,
    pub blur: f64,
    pub refraction: f64,
    pub radius: f64,
    pub font: String,
    pub lyric: f64,
    pub tilt: f64,
    pub nav_right: bool,
    pub player_top: bool,
    pub motion: bool,
    /// Sans flou ni fond anime, pour les PC modestes.
    pub light: bool,
    pub css: String,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            accent: "#8fc9c0".into(),
            back: "#050708".into(),
            glow: "#345c62".into(),
            ink: "#f2f4f5".into(),
            cover: true,
            auto: true,
            vinyl: "classic".into(),
            glass: 10.0,
            blur: 30.0,
            refraction: 60.0,
            radius: 28.0,
            font: FONTS[0].1.into(),
            lyric: 34.0,
            tilt: 1.3,
            nav_right: false,
            player_top: false,
            motion: true,
            light: false,
            css: String::new(),
        }
    }
}

pub const FONTS: [(&str, &str); 6] = [
    ("Inter", "'SF Pro Display', Inter, 'Segoe UI', system-ui, sans-serif"),
    ("Segoe", "'Segoe UI Variable Display', 'Segoe UI', system-ui, sans-serif"),
    ("Bahnschrift", "Bahnschrift, 'DIN Alternate', sans-serif"),
    ("Trebuchet", "'Trebuchet MS', sans-serif"),
    ("Georgia", "Georgia, serif"),
    ("Cascadia", "'Cascadia Code', Consolas, monospace"),
];

pub const VINYLS: [(&str, &str); 5] = [
    ("classic", "Classique"),
    ("color", "Coloré"),
    ("clear", "Transparent"),
    ("picture", "Illustré"),
    ("tape", "Cassette"),
];

/// Nom, accent, fond, lueur, texte.
pub const PRESETS: [(&str, &str, &str, &str, &str); 5] = [
    ("Lagon", "#8fc9c0", "#050708", "#345c62", "#f2f4f5"),
    ("Braise", "#e0a08f", "#080506", "#6b3644", "#f2f4f5"),
    ("Verger", "#a9cf9a", "#050806", "#365f45", "#f2f4f5"),
    ("Minuit", "#a3aee6", "#05060a", "#3a4380", "#f2f4f5"),
    ("Givre", "#c3dbe3", "#06080a", "#5d7077", "#f2f4f5"),
];

pub fn storage(key: &str) -> Option<String> {
    window().local_storage().ok()??.get_item(key).ok()?
}

pub fn store(key: &str, value: &str) {
    try_store(key, value);
}

/// `false` si rien n'a pu etre enregistre.
pub fn try_store(key: &str, value: &str) -> bool {
    matches!(window().local_storage(), Ok(Some(storage)) if storage.set_item(key, value).is_ok())
}

pub fn forget(key: &str) {
    if let Ok(Some(storage)) = window().local_storage() {
        let _ = storage.remove_item(key);
    }
}

pub fn load() -> Theme {
    let mut theme = read();
    // Une seule fois : sans carte graphique, on commence en mode leger.
    if crate::api::is_app() && storage("light").is_none() {
        let slow = crate::api::is_slow();
        store("light", if slow { "1" } else { "0" });
        theme.light |= slow;
    }
    theme
}

fn read() -> Theme {
    if let Some(theme) = storage("theme-v3").and_then(|t| serde_json::from_str(&t).ok()) {
        return theme;
    }
    // Avant la 0.3 : nouveau style, mais on garde la disposition choisie.
    let old: Theme = storage("theme").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    Theme {
        nav_right: old.nav_right,
        player_top: old.player_top,
        motion: old.motion,
        css: old.css,
        ..Theme::default()
    }
}

/// Texte sombre ou clair selon la luminosite de la couleur d'accent.
fn readable_on(color: &str) -> &'static str {
    let channel = |i: usize| {
        let hex = color.get(i..i + 2).unwrap_or("ff");
        u8::from_str_radix(hex, 16).unwrap_or(255) as f64
    };
    let light = channel(1) * 0.299 + channel(3) * 0.587 + channel(5) * 0.114;
    if light > 140.0 { "#081216" } else { "#ffffff" }
}

impl Theme {
    /// Theme reellement affiche : l'ambiance de la pochette remplace les
    /// couleurs choisies, sans les effacer.
    pub fn tinted(&self, tint: Option<Tint>) -> Theme {
        let mut theme = self.clone();
        if let Some(tint) = tint.filter(|_| self.auto) {
            theme.accent = tint.accent;
            theme.back = tint.back;
            theme.glow = tint.glow;
            theme.ink = "#f2f4f5".into();
        }
        theme
    }
}

pub fn apply(saved: &Theme, tint: Option<Tint>, save: bool) {
    let theme = &saved.tinted(tint);
    let Some(root) = document().document_element() else { return };
    let vars = format!(
        "--accent:{};--on-accent:{};--back:{};--glow:{};--ink:{};--glass:{}%;--blur:{}px;\
         --refraction:{};--radius:{}px;--font:{};--lyric:{}px;--tilt:{}deg",
        theme.accent, readable_on(&theme.accent), theme.back, theme.glow, theme.ink, theme.glass,
        theme.blur, theme.refraction, theme.radius, theme.font, theme.lyric, theme.tilt,
    );
    let _ = root.set_attribute("style", &vars);
    let vinyl = format!("v-{}", theme.vinyl);
    let mut classes = vec![vinyl.as_str()];
    for (on, name) in [
        (theme.nav_right, "nav-right"),
        (theme.player_top, "player-top"),
        (!theme.motion, "still"),
        (theme.light, "light"),
    ] {
        if on {
            classes.push(name);
        }
    }
    let _ = root.set_attribute("class", &classes.join(" "));
    if save {
        if let Ok(json) = serde_json::to_string(saved) {
            store("theme-v3", &json);
        }
    }
    crate::api::refresh_glass();
}
