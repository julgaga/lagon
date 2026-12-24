//! Egaliseur : prereglages, page de reglage. Les filtres eux-memes vivent dans
//! le cadre du lecteur Spotify (src-tauri/src/equalizer.js).

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    dj::{self, Booth, Deck},
    i18n::{self, tf, tr, txt},
    state::app,
    theme,
};

pub const BANDS: [&str; 10] = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
pub const LIMIT: f64 = 12.0;
pub const CUSTOM: &str = "Perso";

pub type Gains = [f64; 10];

pub const PRESETS: [(&str, Gains); 12] = [
    ("Neutre", [0.0; 10]),
    ("Basses amplifiées", [8.0, 7.0, 5.0, 2.5, 0.0, 0.0, 0.0, 0.0, 0.5, 1.0]),
    ("Basses extrêmes", [12.0, 11.0, 8.0, 4.0, 0.0, -1.0, 0.0, 0.5, 1.0, 1.5]),
    ("Gaming", [3.0, 3.0, 1.0, -2.0, -1.5, 1.0, 4.0, 5.5, 4.0, 2.0]),
    ("Voix claires", [-5.0, -4.0, -2.0, 0.0, 2.0, 4.0, 4.5, 3.5, 1.0, 0.0]),
    ("Aigus clairs", [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.5, 4.5, 6.0, 7.0]),
    ("Rap", [6.0, 6.0, 4.0, 1.0, -1.5, -0.5, 1.5, 2.0, 2.5, 3.0]),
    ("Électro", [6.0, 5.0, 2.0, -1.0, -2.0, 0.5, 1.5, 3.0, 4.5, 5.0]),
    ("Rock", [4.5, 3.5, 2.0, -0.5, -1.5, 0.5, 2.5, 3.5, 4.0, 4.0]),
    ("Pop", [-1.0, 1.0, 2.5, 2.0, 0.5, 1.0, 2.5, 3.0, 2.0, 1.0]),
    ("Acoustique", [2.0, 2.5, 2.0, 1.0, 1.5, 1.5, 2.5, 3.0, 2.5, 1.5]),
    ("Nuit", [-7.0, -5.0, -2.5, 0.0, 1.5, 2.0, 1.5, 0.0, -2.0, -3.0]),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Eq {
    pub on: bool,
    pub name: String,
    pub gains: Gains,
    /// Dernier reglage fait a la main, garde quand on essaie un prereglage.
    custom: Gains,
    /// Mode DJ en cours : reglage provisoire, jamais enregistre.
    pub dj: bool,
}

impl Default for Eq {
    fn default() -> Self {
        Self { on: false, name: "Neutre".into(), gains: [0.0; 10], custom: [0.0; 10], dj: false }
    }
}

impl Eq {
    pub fn load() -> Self {
        theme::storage("eq").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn choose(&mut self, name: &str) {
        let gains = PRESETS.iter().find(|(n, _)| *n == name).map(|(_, g)| *g);
        self.gains = gains.unwrap_or(self.custom);
        self.name = name.into();
        self.on = true;
    }

    /// Garde le reglage du moment comme reglage perso.
    fn keep(&mut self) {
        self.gains = self.gains.map(|g| (g * 2.0).round() / 2.0);
        self.custom = self.gains;
        self.name = CUSTOM.into();
        self.dj = false;
    }

    fn set_band(&mut self, band: usize, gain: f64) {
        self.gains[band] = gain.clamp(-LIMIT, LIMIT);
        self.custom = self.gains;
        self.name = CUSTOM.into();
        self.on = true;
    }
}

/// Courbe lisse passant par les dix bandes, dans un cadre `width` x `height`.
fn curve(gains: &Gains, width: f64, height: f64) -> String {
    let step = width / 10.0;
    let point = |i: usize| (step * (i as f64 + 0.5), height / 2.0 * (1.0 - gains[i] / LIMIT * 0.9));
    let (_, first) = point(0);
    let mut path = format!("M0 {first:.1} L{:.1} {first:.1}", step / 2.0);
    for i in 1..10 {
        let ((x0, y0), (x1, y1)) = (point(i - 1), point(i));
        let middle = (x0 + x1) / 2.0;
        path += &format!(" C{middle:.1} {y0:.1} {middle:.1} {y1:.1} {x1:.1} {y1:.1}");
    }
    path + &format!(" H{width:.1}")
}

fn label(gain: f64) -> String {
    let gain = (gain * 10.0).round() / 10.0;
    if gain == 0.0 { "0".into() } else { format!("{gain:+.1}").replace(".0", "").replace('.', if i18n::comma() { "," } else { "." }) }
}

#[component]
pub fn Equalizer() -> impl IntoView {
    let app = app();
    let eq = app.eq;
    let deck = RwSignal::new(Deck::default());
    let names = dj::key_names();
    let live = Memo::new(move |_| eq.with(|e| e.dj));
    // Reglage a retrouver en quittant le mode DJ.
    let before = StoredValue::new(None::<Eq>);
    let play = move || {
        before.set_value(Some(eq.get_untracked()));
        deck.set(Deck::default());
        eq.update(|e| (e.dj, e.on) = (true, true));
    };
    let quit = move || {
        if let Some(saved) = before.try_update_value(Option::take).flatten() {
            eq.set(saved);
        }
    };
    let keep = move || {
        before.set_value(None);
        eq.update(Eq::keep);
    };
    on_cleanup(quit);
    let line = move || eq.with(|e| curve(&e.gains, 1000.0, 200.0));
    view! {
        <h1 class="title">{txt("Égaliseur")}</h1>
        <section class="eq sheet rise" class:off=move || eq.with(|e| !e.on) class:dj=live>
            <header>
                <h2>{move || eq.with(|e| if e.dj { txt("Mode DJ").into() } else if e.on { tr(&e.name) } else { txt("Désactivé").into() })}</h2>
                <span class="eq-status" class:live=move || app.eq_live.get()>{move || eq.with(|e| e.on).then(|| {
                    if app.eq_live.get() { txt("Actif sur ta musique") } else { txt("En attente d'un titre") }
                })}</span>
                {move || if live.get() {
                    view! {
                        <button class="soft" on:click=move |_| keep()>{txt("Garder ce réglage")}</button>
                        <button class="soft" on:click=move |_| quit()>{txt("Quitter")}</button>
                    }.into_any()
                } else {
                    view! {
                        <button class="soft dj-button" on:click=move |_| play()>{txt("Mode DJ")}</button>
                        <button class="soft" on:click=move |_| eq.update(|e| e.choose("Neutre"))>{txt("Remettre à zéro")}</button>
                        <input type="checkbox" role="switch" aria-label=txt("Activer l'égaliseur") prop:checked=move || eq.with(|e| e.on)
                            on:change:target=move |ev| eq.update(|e| e.on = ev.target().checked())/>
                    }.into_any()
                }}
            </header>
            <div class="eq-board">
                <svg viewBox="0 0 1000 200" preserveAspectRatio="none" aria-hidden="true">
                    <path class="eq-zero" d="M0 100H1000"/>
                    <path class="eq-area" d=move || line() + " V200 H0 Z"/>
                    <path class="eq-line" d=line/>
                </svg>
                {BANDS.into_iter().enumerate().map(|(i, name)| view! {
                    <label class="band" class:held=move || live.get() && deck.with(|d| d.selected[i])>
                        <output>{move || label(eq.with(|e| e.gains[i]))}</output>
                        <input type="range" min=-LIMIT max=LIMIT step="0.1" aria-label=tf("{} hertz", &[&name])
                            prop:value=move || eq.with(|e| e.gains[i]).to_string()
                            on:input:target=move |ev| if let Ok(v) = ev.target().value().parse() {
                                if live.get_untracked() { dj::drag(deck, eq, i, v) } else { eq.update(|e| e.set_band(i, (v * 2.0).round() / 2.0)) }
                            }
                            on:dblclick=move |_| if !live.get_untracked() { eq.update(|e| e.set_band(i, 0.0)) }/>
                        <span>{name}</span>
                        {move || live.get().then(|| view! {
                            <button class="band-key" tabindex="-1" aria-pressed=move || deck.with(|d| d.selected[i]).to_string()
                                on:click=move |ev| { ev.prevent_default(); deck.update(|d| d.selected[i] = !d.selected[i]) }>
                                {move || names.with(|n| n[i].clone())}
                            </button>
                        })}
                    </label>
                }).collect_view()}
            </div>
            {move || app.is_remote().then(|| view! {
                <p class="muted hint">{txt("Tu écoutes sur un autre appareil : l'égaliseur agit seulement sur le son joué par Lagon.")}</p>
            })}
        </section>
        {move || if live.get() { view! { <Booth deck names quit=move |()| quit()/> }.into_any() } else { view! {
        <h2>{txt("Préréglages")}</h2>
        <div class="eq-presets" role="radiogroup" aria-label=txt("Préréglages")>
            {PRESETS.iter().map(|(name, _)| *name).chain([CUSTOM]).enumerate().map(|(i, name)| {
                let on = move || eq.with(|e| e.on && e.name == name);
                let shape = move || {
                    let gains = PRESETS.iter().find(|(n, _)| *n == name).map(|(_, g)| *g);
                    curve(&gains.unwrap_or_else(|| eq.with(|e| e.custom)), 100.0, 40.0)
                };
                view! {
                    <button class="eq-preset sheet rise" class:on=on style:--i=i.to_string() role="radio"
                        aria-checked=move || on().to_string() on:click=move |_| eq.update(|e| e.choose(name))>
                        <svg viewBox="0 0 100 40" preserveAspectRatio="none" aria-hidden="true"><path class="eq-line" d=shape/></svg>
                        {txt(name)}
                    </button>
                }
            }).collect_view()}
        </div>
        }.into_any() }}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prereglages_dans_les_limites() {
        assert!(PRESETS.iter().all(|(_, g)| g.iter().all(|v| v.abs() <= LIMIT)));
    }

    #[test]
    fn le_reglage_perso_survit_a_un_prereglage() {
        let mut eq = Eq::default();
        eq.set_band(2, 20.0);
        assert_eq!((eq.name.as_str(), eq.gains[2], eq.on), (CUSTOM, LIMIT, true));
        eq.choose("Gaming");
        assert_eq!(eq.gains, PRESETS[3].1);
        eq.choose(CUSTOM);
        assert_eq!(eq.gains[2], LIMIT);
    }

    #[test]
    fn garder_le_reglage_du_mode_dj() {
        let mut eq = Eq { on: true, dj: true, gains: [3.26; 10], ..Eq::default() };
        eq.keep();
        assert_eq!((eq.name.as_str(), eq.dj, eq.custom), (CUSTOM, false, [3.5; 10]));
    }

    #[test]
    fn etiquettes() {
        assert_eq!([label(0.0), label(3.0), label(-2.5), label(-0.04)], ["0", "+3", "-2,5", "0"]);
    }
}
