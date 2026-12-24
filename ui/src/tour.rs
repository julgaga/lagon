//! Visite guidee du premier lancement.

use leptos::{html, prelude::*};

use crate::{
    api,
    i18n::txt,
    state::{app, Route},
    theme,
};

struct Step {
    /// Page a ouvrir et element a eclairer ; vide : carte au centre.
    route: Route,
    target: &'static str,
    title: &'static str,
    text: &'static str,
    keys: &'static [(&'static str, &'static str)],
}

const STEPS: [Step; 8] = [
    Step {
        route: Route::Home,
        target: "",
        title: "Bienvenue dans Lagon",
        text: "Ta musique Spotify, dans une appli à ton goût. On fait le tour en une minute ?",
        keys: &[],
    },
    Step {
        route: Route::Home,
        target: ".nav",
        title: "Tout part d'ici",
        text: "Ton accueil, la recherche, tes playlists, tes artistes et tes titres likés. Le reste, on le visite tout de suite.",
        keys: &[],
    },
    Step {
        route: Route::Home,
        target: ".player",
        title: "Le lecteur",
        text: "Il te suit sur toutes les pages. Le + range le titre dans une playlist, et tu peux aussi voir la suite, changer d'appareil ou ouvrir le mini-lecteur.",
        keys: &[("Espace", "lecture ou pause")],
    },
    Step {
        route: Route::Lyrics,
        target: ".stage-disc",
        title: "Le vinyle et les paroles",
        text: "Le disque s'anime avec la musique. Les paroles défilent à côté si tu les actives.",
        keys: &[("F11", "plein écran")],
    },
    Step {
        route: Route::Friends,
        target: ".nav-item:nth-of-type(7)",
        title: "Tes amis",
        text: "Si tu actives cette page, tu reçois ton ID Lagon. Échange-le avec un ami pour discuter, et envoyez-vous des titres, des playlists et des stickers.",
        keys: &[],
    },
    Step {
        route: Route::Equalizer,
        target: ".eq",
        title: "Ton son",
        text: "Choisis un préréglage, comme Basses amplifiées ou Gaming, ou bouge les curseurs. Ton réglage est gardé dans Perso.",
        keys: &[],
    },
    Step {
        route: Route::Settings,
        target: ".vinyls",
        title: "À ton image",
        text: "Vinyle ou cassette, couleurs, verre, disposition : tout se change ici. Plus bas, tu peux aussi couper le statut Discord, qui montre à tes amis ce que tu écoutes.",
        keys: &[],
    },
    Step {
        route: Route::Home,
        target: "",
        title: "À toi de jouer",
        text: "Deux raccourcis à retenir. Tu pourras revoir cette visite dans Apparence.",
        keys: &[("Ctrl + K", "trouver un titre ou une action"), ("Ctrl + Alt + Espace", "pause depuis n'importe quelle appli")],
    },
];

/// Textes a traduire ; les noms de touches sans Espace restent tels quels.
#[cfg(test)]
pub fn texts() -> impl Iterator<Item = &'static str> {
    STEPS.iter().flat_map(|s| {
        let keys = s.keys.iter().flat_map(|(key, what)| [*key, *what]).filter(|k| !["F11", "Ctrl + K"].contains(k));
        [s.title, s.text].into_iter().chain(keys)
    })
}

/// Vrai une seule fois : au premier lancement d'une nouvelle installation.
/// A appeler avant que l'appli n'enregistre ses reglages.
pub fn is_due() -> bool {
    match theme::storage("tour") {
        Some(state) => state == "todo",
        None => {
            let new = theme::storage("shortcuts").is_none() && theme::storage("clientId").is_none();
            theme::store("tour", if new { "todo" } else { "done" });
            new
        }
    }
}

#[component]
pub fn Tour() -> impl IntoView {
    let app = app();
    let at = RwSignal::new(0usize);
    let light = NodeRef::<html::Div>::new();
    let card = NodeRef::<html::Section>::new();
    let button = NodeRef::<html::Button>::new();
    app.panel.set(crate::state::Panel::None);
    app.set_full(false);

    let end = move || {
        theme::store("tour", "done");
        app.go(Route::Home);
        app.tour.set(false);
    };
    let next = move || if at.get_untracked() + 1 < STEPS.len() { at.update(|i| *i += 1) } else { end() };
    let previous = move || at.update(|i| *i = i.saturating_sub(1));

    Effect::new(move |_| {
        let step = &STEPS[at.get()];
        app.go(step.route.clone());
        if let (Some(light), Some(card)) = (light.get(), card.get()) {
            api::spotlight(&light, &card, step.target);
        }
        if let Some(button) = button.get() {
            let _ = button.focus();
        }
    });
    let on_key = move |event: leptos::ev::KeyboardEvent| {
        match event.key().as_str() {
            "Escape" => end(),
            "ArrowRight" => next(),
            "ArrowLeft" => previous(),
            _ => return,
        }
        event.prevent_default();
        event.stop_propagation();
    };
    view! {
        <div class="tour" role="dialog" aria-modal="true" aria-label=txt("Visite de Lagon") on:keydown=on_key>
            <div class="tour-light" node_ref=light></div>
            <section class="tour-card" node_ref=card aria-live="polite">
                {move || {
                    let step = &STEPS[at.get()];
                    view! {
                        <div class="tour-text">
                            <h2>{txt(step.title)}</h2>
                            <p>{txt(step.text)}</p>
                            {step.keys.iter().map(|(key, what)| view! { <p class="tour-key"><kbd>{txt(key)}</kbd>{txt(what)}</p> }).collect_view()}
                        </div>
                    }
                }}
                <footer>
                    <span class="tour-dots" aria-hidden="true">
                        {(0..STEPS.len()).map(|i| view! { <i class:on=move || at.get() == i></i> }).collect_view()}
                    </span>
                    {move || {
                        let i = at.get();
                        if i == 0 {
                            view! { <button class="soft" on:click=move |_| end()>{txt("Passer")}</button> }.into_any()
                        } else {
                            view! { <button class="soft" on:click=move |_| previous()>{txt("Retour")}</button> }.into_any()
                        }
                    }}
                    <button class="primary" node_ref=button on:click=move |_| next()>
                        {move || match at.get() {
                            0 => txt("C'est parti"),
                            i if i + 1 == STEPS.len() => txt("Terminer"),
                            _ => txt("Suivant"),
                        }}
                    </button>
                </footer>
            </section>
            <button class="link tour-skip" class:hidden=move || at.get() == 0 || at.get() + 1 == STEPS.len() on:click=move |_| end()>{txt("Passer la visite")}</button>
        </div>
    }
}
