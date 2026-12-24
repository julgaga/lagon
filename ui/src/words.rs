//! Paroles ajoutees a la main : on colle le texte, puis Espace cale chaque
//! phrase pendant la musique. Tout reste sur l'ordinateur.

use leptos::prelude::*;

use crate::{
    api::Track,
    i18n::{tf, txt},
    lrc,
    state::{app, App, Words},
    theme,
};

#[derive(Clone)]
pub struct Draft {
    pub track: Track,
    pub text: String,
    /// Debut de chaque phrase deja calee ; `None` tant qu'on ecrit.
    pub marks: Option<Vec<f64>>,
}

fn key(track: &Track) -> String {
    format!("words:{}", track.uri)
}

pub fn saved(track: &Track) -> Option<Words> {
    let text = theme::storage(&key(track))?;
    let lines = lrc::parse(&text);
    Some(if lines.is_empty() { Words::Plain(text) } else { Words::Synced(lines) })
}

/// Phrases a caler, sans les temps, les lignes vides et les reperes comme [Refrain].
fn phrases(text: &str) -> Vec<String> {
    let timed = lrc::parse(text);
    let lines: Vec<String> = if timed.is_empty() {
        text.lines().map(|l| l.trim().to_string()).collect()
    } else {
        timed.into_iter().map(|l| l.text).collect()
    };
    lines.into_iter().filter(|l| !l.is_empty() && !(l.starts_with('[') && l.ends_with(']'))).collect()
}

/// Associe phrases et temps. Celles qui restent suivent la derniere, pour ne
/// pas perdre leur texte.
fn assemble(phrases: &[String], marks: &[f64]) -> String {
    let last = marks.last().copied().unwrap_or(0.0);
    let lines = phrases.iter().enumerate().map(|(i, text)| {
        let start = marks.get(i).copied().unwrap_or(last + 3000.0 * (i + 1).saturating_sub(marks.len()) as f64);
        (start, text.as_str())
    });
    lrc::write(lines)
}

/// Ouvre l'editeur sur le titre en cours, avec les paroles deja connues.
pub fn open(app: App) {
    let Some(track) = app.track.get_untracked() else { return };
    let text = app.words.with_untracked(|w| match w {
        Words::Synced(lines) => lrc::write(lines.iter().map(|l| (l.start, l.text.as_str()))),
        Words::Plain(text) => text.clone(),
        _ => String::new(),
    });
    app.writing.set(Some(Draft { track, text, marks: None }));
}

fn save(app: App, track: &Track, text: &str) {
    if !theme::try_store(&key(track), text) {
        return app.say(txt("Impossible d'enregistrer ces paroles : la mémoire de l'appli est pleine"));
    }
    app.writing.set(None);
    app.refresh_words(track);
    app.say(txt("Paroles enregistrées"));
}

#[component]
pub fn Writer() -> impl IntoView {
    let app = app();
    let tapping = Memo::new(move |_| app.writing.with(|w| w.as_ref().is_some_and(|d| d.marks.is_some())));
    // Quitter la page garde le texte, mais arrete le calage.
    on_cleanup(move || {
        if tapping.try_get_untracked().unwrap_or(false) {
            app.writing.update(|w| if let Some(d) = w { d.marks = None });
        }
    });
    move || if tapping.get() { view! { <Tapper/> }.into_any() } else { view! { <Editor/> }.into_any() }
}

#[component]
fn Editor() -> impl IntoView {
    let app = app();
    let Some(draft) = app.writing.get_untracked() else { return ().into_any() };
    let track = StoredValue::new(draft.track.clone());
    let text = move || app.writing.with(|w| w.as_ref().map(|d| d.text.clone()).unwrap_or_default());
    let empty = move || phrases(&text()).is_empty();
    let own = theme::storage(&key(&draft.track)).is_some();
    let remove = move |_| {
        let track = track.get_value();
        theme::forget(&key(&track));
        app.writing.set(None);
        app.refresh_words(&track);
        app.say(txt("Tes paroles sont supprimées"));
    };
    view! {
        <div class="writer rise">
            <h2>{tf("Paroles de « {} »", &[&draft.track.name])}</h2>
            <p class="muted">{txt("Colle le texte ou écris-le, une phrase par ligne. Ensuite, cale chaque phrase sur la musique avec Espace.")}</p>
            <textarea spellcheck="false" aria-label=txt("Paroles") placeholder=txt("Une phrase par ligne") prop:value=text
                on:input:target=move |ev| app.writing.update(|w| if let Some(d) = w { d.text = ev.target().value() })></textarea>
            <div class="writer-row">
                <button class="primary" disabled=empty on:click=move |_| begin(app)>{txt("Caler avec Espace")}</button>
                <button class="soft" disabled=empty on:click=move |_| save(app, &track.get_value(), text().trim())>{txt("Enregistrer")}</button>
                <button class="soft" on:click=move |_| app.writing.set(None)>{txt("Annuler")}</button>
                {own.then(|| view! { <button class="soft" on:click=remove>{txt("Supprimer")}</button> })}
            </div>
        </div>
    }.into_any()
}

/// (Re)part du debut du titre.
fn begin(app: App) {
    let Some(track) = app.writing.with_untracked(|w| w.as_ref().map(|d| d.track.clone())) else { return };
    app.writing.update(|w| if let Some(d) = w { d.marks = Some(Vec::new()) });
    if app.is_current(&track) {
        app.seek(0.0);
        if !app.playing.get_untracked() {
            app.toggle();
        }
    } else {
        app.play_tracks(&[track], 0);
    }
}

#[component]
fn Tapper() -> impl IntoView {
    let app = app();
    let Some(draft) = app.writing.get_untracked() else { return ().into_any() };
    let lines = StoredValue::new(phrases(&draft.text));
    let total = lines.with_value(Vec::len);
    let name = draft.track.name.clone();
    let track = StoredValue::new(draft.track);
    let here = Memo::new(move |_| app.track.with(|t| t.as_ref().is_some_and(|t| track.with_value(|own| own.uri == t.uri))));
    let marks = move || app.writing.with(|w| w.as_ref().and_then(|d| d.marks.clone()).unwrap_or_default());
    let edit = move |change: &dyn Fn(&mut Vec<f64>)| {
        app.writing.update(|w| if let Some(marks) = w.as_mut().and_then(|d| d.marks.as_mut()) { change(marks) });
    };
    let keep = move || {
        let text = lines.with_value(|l| assemble(l, &untrack(marks)));
        save(app, &track.get_value(), &text);
    };
    let tap = move || {
        if !here.get_untracked() || !app.playing.get_untracked() {
            return;
        }
        let now = untrack(|| app.current_position());
        // Avant la phrase precedente : on est revenu en arriere, on attend.
        if untrack(marks).last().is_some_and(|last| now <= *last) {
            return;
        }
        edit(&|m| m.push(now));
        if untrack(marks).len() >= total {
            keep();
        }
    };
    let undo = move || {
        let Some(last) = untrack(marks).last().copied() else { return };
        edit(&|m| { m.pop(); });
        if here.get_untracked() {
            let before = untrack(marks).last().copied().unwrap_or(0.0);
            app.seek((last - 4000.0).max(before));
        }
    };
    let back = move || app.writing.update(|w| if let Some(d) = w { d.marks = None });

    let handle = window_event_listener(leptos::ev::keydown, move |event| {
        let busy = app.palette.get_untracked() || app.adding.read_untracked().is_some() || app.tour.get_untracked();
        if busy || event.ctrl_key() || event.alt_key() || event.meta_key() {
            return;
        }
        let action: &dyn Fn() = match event.key().as_str() {
            " " => &tap,
            "ArrowLeft" => &undo,
            "p" | "P" => &move || app.toggle(),
            "Escape" => &back,
            _ => return,
        };
        event.prevent_default();
        if !event.repeat() {
            action();
        }
    });
    on_cleanup(move || handle.remove());

    let shown = move || {
        let done = marks().len();
        lines.with_value(|l| {
            let line = |i: Option<usize>, class: &'static str| {
                let text = i.and_then(|i| l.get(i)).cloned().unwrap_or_default();
                view! { <p class=class>{text}</p> }
            };
            view! {
                <div class="tap-lines">
                    {line(done.checked_sub(1), "tap-past")}
                    {line(Some(done), "tap-next")}
                    {line(Some(done + 1), "tap-after")}
                    {line(Some(done + 2), "tap-after far")}
                </div>
            }
        })
    };
    let hint = move || match (app.playing.get(), marks().len()) {
        (false, _) => txt("En pause : appuie sur P pour reprendre"),
        (_, 0) => txt("Appuie sur Espace pile quand cette phrase commence"),
        _ => txt("Espace au début de chaque phrase"),
    };
    view! {
        <div class="writer rise">
            <p class="muted tap-count">{move || tf("{} sur {}", &[&marks().len(), &total])}</p>
            {move || if here.get() {
                view! { {shown} <button class="tap-key" on:click=move |_| tap()>{txt("Espace")}</button> <p class="muted">{hint}</p> }.into_any()
            } else {
                view! {
                    <h2>{tf("« {} » n'est plus en lecture", &[&name])}</h2>
                    <p class="muted">{txt("Relance-le pour caler les phrases depuis le début, ou garde ce qui est déjà fait.")}</p>
                }.into_any()
            }}
            <div class="writer-row">
                {move || here.get().then(|| view! {
                    <button class="soft" on:click=move |_| undo()>{txt("← Phrase d'avant")}</button>
                    <button class="soft" on:click=move |_| app.toggle()>{move || if app.playing.get() { txt("Pause (P)") } else { txt("Reprendre (P)") }}</button>
                })}
                <button class="soft" on:click=move |_| begin(app)>{txt("Recommencer")}</button>
                {move || (!here.get() && !marks().is_empty()).then(|| view! { <button class="soft" on:click=move |_| keep()>{txt("Garder")}</button> })}
                <button class="soft" on:click=move |_| back()>{txt("Revoir le texte")}</button>
            </div>
        </div>
    }.into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn garde_les_phrases() {
        let list = phrases("[Couplet 1]\n  Un \n\nDeux\n[Refrain : X]\nTrois");
        assert_eq!(list, ["Un", "Deux", "Trois"]);
        assert_eq!(phrases("[00:01.00] a\n[00:02.00]\n[00:03.00] b"), ["a", "b"]);
    }

    #[test]
    fn assemble_et_relit() {
        let list: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
        let lines = lrc::parse(&assemble(&list, &[1000.0, 62340.0]));
        let read: Vec<_> = lines.iter().map(|l| (l.start.round(), l.text.as_str())).collect();
        assert_eq!(read, [(1000.0, "a"), (62340.0, "b"), (65340.0, "c"), (68340.0, "d")]);
    }
}
