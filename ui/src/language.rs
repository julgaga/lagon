//! Choix de la langue : ecran du premier lancement et liste de la page Apparence.

use leptos::{html, prelude::*};

use crate::{
    i18n::{txt, LANGS},
    pages::Icon,
    state::app,
    theme,
};

#[component]
pub fn Chooser() -> impl IntoView {
    let app = app();
    let done = move |_| {
        theme::store("lang-asked", "1");
        app.choosing.set(false);
    };
    let button = NodeRef::<html::Button>::new();
    Effect::new(move |_| {
        if let Some(button) = button.get() {
            let _ = button.focus();
        }
    });
    // Seuls les textes changent : la carte reste en place pendant qu'on essaie.
    view! {
        <main class="login">
            <section class="login-card langs-card glass" data-glass="">
                <div class="disc spin"></div>
                {move || {
                    app.lang.track();
                    view! {
                        <div class="langs-text">
                            <h1>{txt("Choisis ta langue")}</h1>
                            <p>{txt("Tu pourras la changer quand tu veux dans Apparence.")}</p>
                        </div>
                    }
                }}
                <div class="langs" role="radiogroup" aria-label=move || { app.lang.track(); txt("Langue") }>
                    {LANGS.into_iter().enumerate().map(|(i, (code, name, _))| view! {
                        <button class="lang rise" style:--i=i.to_string() lang=code role="radio" class:on=move || app.lang.get() == code
                            aria-checked=move || (app.lang.get() == code).to_string() on:click=move |_| app.speak(code)>{name}</button>
                    }).collect_view()}
                </div>
                <button class="primary" node_ref=button on:click=done>{move || { app.lang.track(); txt("Continuer") }}</button>
            </section>
        </main>
    }
}

#[component]
pub fn Selector() -> impl IntoView {
    let app = app();
    view! {
        <label class="lang-select" title=txt("Langue")>
            <Icon name="globe"/>
            <select aria-label=txt("Langue") on:change:target=move |ev| app.speak(&ev.target().value())>
                {LANGS.into_iter().map(|(code, name, _)| view! {
                    <option value=code lang=code selected=app.lang.get_untracked() == code>{name}</option>
                }).collect_view()}
            </select>
        </label>
    }
}
