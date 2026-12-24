//! Mode DJ de l'egaliseur : une touche par ligne, et on joue en direct.

use std::time::Duration;

use leptos::{prelude::*, task::spawn_local};

use crate::{
    i18n::{tf, txt},
    api,
    eq::{Eq, Gains, LIMIT},
    pages::Visualizer,
    player::Disc,
    state::app,
};

/// Touches physiques, donc la meme rangee sur tous les claviers. Les deux
/// dernieres : tout choisir, et revenir au depart.
const CODES: [&str; 12] =
    ["KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL", "Semicolon", "KeyQ", "KeyR"];
const AZERTY: [&str; 12] = ["Q", "S", "D", "F", "G", "H", "J", "K", "L", "M", "A", "R"];
/// Au-dela, garder la touche enfoncee ne choisit la ligne que pendant l'appui.
const HOLD: f64 = 350.0;
/// Vitesse des fleches, en decibels par seconde.
const SPEED: f64 = 20.0;
const FAST: f64 = 55.0;

#[derive(Clone, Default, PartialEq)]
pub struct Deck {
    pub selected: [bool; 10],
    /// Instant de l'appui, et si la ligne etait deja choisie.
    pressed: [Option<(f64, bool)>; 10],
    up: bool,
    down: bool,
    /// Reglage a retrouver au relachement, et niveau impose en attendant.
    punch: Option<(Gains, f64)>,
}

impl Deck {
    fn press(&mut self, band: usize, now: f64) {
        self.pressed[band] = Some((now, self.selected[band]));
        self.selected[band] = true;
    }

    /// Appui bref : la ligne reste choisie, ou ne l'est plus si elle l'etait.
    fn release(&mut self, band: usize, now: f64) {
        if let Some((since, before)) = self.pressed[band].take() {
            self.selected[band] = !before && now - since < HOLD;
        }
    }

    fn toggle_all(&mut self) {
        let all = self.selected.iter().all(|s| *s);
        self.selected = [!all; 10];
    }

    fn any(&self) -> bool {
        self.selected.contains(&true)
    }

    fn punch(&mut self, gains: &Gains, level: f64) {
        let saved = self.punch.map_or(*gains, |(saved, _)| saved);
        self.punch = Some((saved, level));
    }

    /// Nouveau reglage apres `seconds`.
    fn step(&self, gains: &Gains, seconds: f64, speed: f64) -> Gains {
        let way = f64::from(u8::from(self.up)) - f64::from(u8::from(self.down));
        std::array::from_fn(|i| match (self.punch, self.selected[i]) {
            (Some((_, level)), true) => level,
            (Some((saved, _)), false) => saved[i],
            (None, true) => (gains[i] + way * seconds * speed).clamp(-LIMIT, LIMIT),
            (None, false) => gains[i],
        })
    }

    /// Plus aucune touche tenue, par exemple quand la fenetre perd le clavier.
    fn let_go(&mut self) -> Option<Gains> {
        (self.up, self.down, self.pressed) = (false, false, [None; 10]);
        self.punch.take().map(|(saved, _)| saved)
    }
}

/// Deplace la ligne `band` a la souris, et avec elle les autres lignes choisies.
pub fn drag(deck: RwSignal<Deck>, eq: RwSignal<Eq>, band: usize, gain: f64) {
    let selected = deck.with_untracked(|d| d.selected);
    eq.update(|e| {
        let delta = gain - e.gains[band];
        for i in 0..10 {
            if i == band || (selected[band] && selected[i]) {
                e.gains[i] = (e.gains[i] + delta).clamp(-LIMIT, LIMIT);
            }
        }
    });
}

fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

/// Nom des touches sur le clavier de l'utilisateur.
pub fn key_names() -> RwSignal<Vec<String>> {
    let names = RwSignal::new(AZERTY.map(String::from).to_vec());
    spawn_local(async move {
        if let Some(found) = api::key_names(&CODES).await {
            names.try_set(found);
        }
    });
    names
}

/// Ecoute le clavier tant que le mode DJ est affiche.
#[component]
pub fn Booth(deck: RwSignal<Deck>, names: RwSignal<Vec<String>>, #[prop(into)] quit: Callback<()>) -> impl IntoView {
    let app = app();
    let eq = app.eq;
    let start = eq.with_untracked(|e| e.gains);
    let fast = StoredValue::new(false);
    // Le clavier doit aller au mode DJ, pas au bouton qui l'a ouvert.
    if let Some(focused) = document().active_element() {
        use wasm_bindgen::JsCast;
        if let Some(element) = focused.dyn_ref::<web_sys::HtmlElement>() {
            let _ = element.blur();
        }
    }
    let let_go = move || {
        let saved = deck.try_update(Deck::let_go).flatten();
        if let Some(saved) = saved {
            eq.update(|e| e.gains = saved);
        }
    };
    let busy = move || app.palette.get_untracked() || app.adding.read_untracked().is_some() || app.tour.get_untracked();

    let down = window_event_listener(leptos::ev::keydown, move |event| {
        if busy() || event.ctrl_key() || event.alt_key() || event.meta_key() {
            return;
        }
        fast.set_value(event.shift_key());
        let code = event.code();
        let band = CODES.iter().position(|c| *c == code);
        let known = band.is_some() || ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "Escape"].contains(&code.as_str());
        if !known {
            return;
        }
        event.prevent_default();
        if event.repeat() {
            return;
        }
        let gains = eq.with_untracked(|e| e.gains);
        match (band, code.as_str()) {
            (Some(10), _) => deck.update(Deck::toggle_all),
            (Some(11), _) => {
                deck.update(|d| d.punch = None);
                eq.update(|e| e.gains = start);
            }
            (Some(band), _) => deck.update(|d| d.press(band, now())),
            (_, "ArrowUp") => deck.update(|d| d.up = true),
            (_, "ArrowDown") => deck.update(|d| d.down = true),
            (_, "ArrowRight") => deck.update(|d| d.punch(&gains, LIMIT)),
            (_, "ArrowLeft") => deck.update(|d| d.punch(&gains, -LIMIT)),
            _ => quit.run(()),
        }
    });
    let up = window_event_listener(leptos::ev::keyup, move |event| {
        fast.set_value(event.shift_key());
        let code = event.code();
        if let Some(band) = CODES[..10].iter().position(|c| *c == code) {
            return deck.update(|d| d.release(band, now()));
        }
        match code.as_str() {
            "ArrowUp" => deck.update(|d| d.up = false),
            "ArrowDown" => deck.update(|d| d.down = false),
            "ArrowLeft" | "ArrowRight" => {
                if let Some((saved, _)) = deck.try_update(|d| d.punch.take()).flatten() {
                    eq.update(|e| e.gains = saved);
                }
            }
            _ => {}
        }
    });
    let blur = window_event_listener(leptos::ev::blur, move |_| let_go());
    let last = StoredValue::new(now());
    let clock = set_interval_with_handle(
        move || {
            let time = now();
            let seconds = ((time - last.get_value()) / 1000.0).min(0.1);
            last.set_value(time);
            let speed = if fast.get_value() { FAST } else { SPEED };
            let before = eq.with_untracked(|e| e.gains);
            let after = deck.with_untracked(|d| d.step(&before, seconds, speed));
            if after != before {
                eq.update(|e| e.gains = after);
            }
        },
        Duration::from_millis(16),
    );
    on_cleanup(move || {
        down.remove();
        up.remove();
        blur.remove();
        if let Ok(clock) = clock {
            clock.clear();
        }
    });

    let name = move |i: usize| names.with(|n| n[i].clone());
    view! {
        <section class="booth sheet rise">
            <div class="visual"><Visualizer/><Disc/></div>
            <div class="booth-keys">
                <p class="booth-now" class:live=move || deck.with(Deck::any)>{move || {
                    let count = deck.with(|d| d.selected.iter().filter(|s| **s).count());
                    match count {
                        0 => txt("Choisis une ligne pour commencer").to_string(),
                        1 => txt("1 ligne en main").to_string(),
                        n => tf("{} lignes en main", &[&n]),
                    }
                }}</p>
                <dl>
                    <dt><kbd>{move || name(0)}</kbd>" – "<kbd>{move || name(9)}</kbd></dt><dd>{txt("Choisir une ligne ou la lâcher. Touche gardée : juste le temps de l'appui.")}</dd>
                    <dt><kbd>"↑"</kbd><kbd>"↓"</kbd></dt><dd>{txt("Monter ou descendre. Avec Maj, ça va plus vite.")}</dd>
                    <dt><kbd>"←"</kbd><kbd>"→"</kbd></dt><dd>{txt("Couper ou pousser à fond tant que tu appuies.")}</dd>
                    <dt><kbd>{move || name(10)}</kbd><kbd>{move || name(11)}</kbd></dt><dd>{txt("Tout choisir, ou revenir au réglage de départ.")}</dd>
                    <dt><kbd>{txt("Échap")}</kbd></dt><dd>{txt("Quitter et retrouver ton réglage.")}</dd>
                </dl>
            </div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appui_bref_ou_long() {
        let mut deck = Deck::default();
        deck.press(0, 0.0);
        deck.release(0, 100.0);
        assert!(deck.selected[0]);
        deck.press(0, 200.0);
        deck.release(0, 300.0);
        assert!(!deck.selected[0]);
        deck.press(1, 0.0);
        assert!(deck.selected[1]);
        deck.release(1, 900.0);
        assert!(!deck.selected[1]);
    }

    #[test]
    fn plusieurs_lignes_montent_ensemble() {
        let mut deck = Deck::default();
        deck.press(0, 0.0);
        deck.press(2, 0.0);
        deck.up = true;
        let gains = deck.step(&[0.0; 10], 0.1, 20.0);
        assert_eq!(gains[..4], [2.0, 0.0, 2.0, 0.0]);
        assert_eq!(deck.step(&[11.5; 10], 1.0, 20.0)[0], LIMIT);
    }

    #[test]
    fn la_coupure_rend_le_reglage() {
        let mut deck = Deck::default();
        let start = [3.0; 10];
        deck.press(0, 0.0);
        deck.punch(&start, -LIMIT);
        let cut = deck.step(&start, 0.01, 20.0);
        assert_eq!((cut[0], cut[1]), (-LIMIT, 3.0));
        // Enchainer sur l'autre fleche garde le vrai depart.
        deck.punch(&cut, LIMIT);
        assert_eq!(deck.let_go(), Some(start));
    }
}
