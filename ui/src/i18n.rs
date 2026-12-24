//! Langues de l'interface. Le code est ecrit avec les textes francais : chacun
//! sert de cle, et `lang/xx.txt` donne sa traduction a la meme ligne que
//! `lang/fr.txt`.

use std::{cell::RefCell, collections::HashMap, fmt::Display};

use leptos::prelude::document;

use crate::theme;

const FRENCH: &str = include_str!("../lang/fr.txt");

/// Code, nom dans la langue, textes.
pub const LANGS: [(&str, &str, &str); 15] = [
    ("en", "English", include_str!("../lang/en.txt")),
    ("zh", "中文", include_str!("../lang/zh.txt")),
    ("hi", "हिन्दी", include_str!("../lang/hi.txt")),
    ("es", "Español", include_str!("../lang/es.txt")),
    ("ar", "العربية", include_str!("../lang/ar.txt")),
    ("fr", "Français", FRENCH),
    ("bn", "বাংলা", include_str!("../lang/bn.txt")),
    ("pt", "Português", include_str!("../lang/pt.txt")),
    ("ru", "Русский", include_str!("../lang/ru.txt")),
    ("id", "Bahasa Indonesia", include_str!("../lang/id.txt")),
    ("ur", "اردو", include_str!("../lang/ur.txt")),
    ("de", "Deutsch", include_str!("../lang/de.txt")),
    ("ja", "日本語", include_str!("../lang/ja.txt")),
    ("mr", "मराठी", include_str!("../lang/mr.txt")),
    ("vi", "Tiếng Việt", include_str!("../lang/vi.txt")),
];

struct Table {
    lang: &'static str,
    /// Vide en francais.
    texts: HashMap<&'static str, &'static str>,
}

thread_local! {
    static TABLE: RefCell<Table> = RefCell::new(Table { lang: "fr", texts: HashMap::new() });
}

/// Une langue inconnue donne l'anglais.
pub fn set(code: &str) -> &'static str {
    let (lang, _, texts) = *LANGS.iter().find(|(c, ..)| *c == code).unwrap_or(&LANGS[0]);
    let texts = if lang == "fr" { HashMap::new() } else { FRENCH.lines().zip(texts.lines()).collect() };
    TABLE.with_borrow_mut(|t| *t = Table { lang, texts });
    lang
}

pub fn lang() -> &'static str {
    TABLE.with_borrow(|t| t.lang)
}

/// Langue au demarrage, et vrai s'il faut encore la demander. Une nouvelle
/// installation commence en anglais ; celles d'avant la 0.11 restent en francais.
/// A appeler avant que l'appli n'enregistre ses reglages.
pub fn start() -> (&'static str, bool) {
    let asking = match theme::storage("lang") {
        Some(_) => theme::storage("lang-asked").is_none(),
        None => {
            let known = ["tour", "shortcuts", "clientId"].iter().any(|k| theme::storage(k).is_some());
            theme::store("lang", if known { "fr" } else { "en" });
            if known {
                theme::store("lang-asked", "1");
            }
            !known
        }
    };
    let lang = set(&theme::storage("lang").unwrap_or_default());
    mark(lang);
    (lang, asking)
}

/// Indique la langue a la page : le navigateur choisit ses caracteres avec.
pub fn mark(lang: &str) {
    if let Some(root) = document().document_element() {
        let _ = root.set_attribute("lang", lang);
    }
}

pub fn txt(key: &'static str) -> &'static str {
    TABLE.with_borrow(|t| t.texts.get(key).copied().unwrap_or(key))
}

/// Phrase a trous : `{}` dans l'ordre, ou `{1}`, `{2}` si la langue les inverse.
pub fn tf(key: &'static str, values: &[&dyn Display]) -> String {
    fill(txt(key), values)
}

fn fill(text: &str, values: &[&dyn Display]) -> String {
    let mut out = String::new();
    let mut rest = text;
    let mut turn = 0;
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let (name, after) = after.split_once('}').unwrap_or((after, ""));
        let at = name.parse::<usize>().map_or(turn, |n| n.saturating_sub(1));
        turn += 1;
        if let Some(value) = values.get(at) {
            out.push_str(&value.to_string());
        }
        rest = after;
    }
    out + rest
}

/// Texte connu seulement a l'execution : erreurs du programme, du relais ou du
/// lecteur, nom d'un prereglage. Un texte inconnu ressort tel quel.
pub fn tr(text: &str) -> String {
    TABLE.with_borrow(|t| {
        if let Some(found) = t.texts.get(text) {
            return found.to_string();
        }
        for key in ERRORS {
            if let (Some(found), Some(values)) = (t.texts.get(key), read(key, text)) {
                let values: Vec<&dyn Display> = values.iter().map(|v| v as &dyn Display).collect();
                return fill(found, &values);
            }
        }
        text.to_string()
    })
}

/// Erreurs a trous venues du programme (src-tauri).
const ERRORS: [&str; 9] = [
    "Spotify injoignable : {}",
    "Connexion refusée ({}) : {}",
    "Impossible d'ouvrir le navigateur : {}",
    "Spotify a refusé : {}",
    "Trop de demandes à Spotify, réessaie dans {} secondes",
    "Spotify {} : sans détail",
    "Coffre-fort de Windows illisible : {}",
    "Le service de paroles a répondu {}",
    "La mise à jour a échoué : {}",
];

/// Ce que contiennent les trous de `key` dans `text`.
fn read<'a>(key: &str, text: &'a str) -> Option<Vec<&'a str>> {
    let mut parts = key.split("{}");
    let mut rest = text.strip_prefix(parts.next()?)?;
    let mut values = Vec::new();
    for part in parts {
        let end = if part.is_empty() { rest.len() } else { rest.find(part)? };
        values.push(&rest[..end]);
        rest = &rest[end + part.len()..];
    }
    rest.is_empty().then_some(values)
}

/// Les deux moities d'une phrase dont le trou est un element de la page.
pub fn halves(key: &'static str) -> (&'static str, &'static str) {
    txt(key).split_once("{}").unwrap_or((txt(key), ""))
}

/// « 1,5 » ou « 1.5 ».
pub fn comma() -> bool {
    ["fr", "es", "pt", "ru", "id", "de", "vi"].contains(&lang())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holes(text: &str) -> Vec<usize> {
        let mut found: Vec<usize> = text
            .split('{')
            .skip(1)
            .enumerate()
            .map(|(i, part)| part.split_once('}').and_then(|(n, _)| n.parse().ok()).unwrap_or(i + 1))
            .collect();
        found.sort();
        found
    }

    #[test]
    fn langues_completes() {
        let count = FRENCH.lines().count();
        let unique: std::collections::HashSet<_> = FRENCH.lines().collect();
        assert_eq!(unique.len(), count, "cle en double");
        for (code, _, texts) in LANGS {
            assert_eq!(texts.lines().count(), count, "{code}");
            for (i, (key, text)) in FRENCH.lines().zip(texts.lines()).enumerate() {
                let at = format!("{code}.txt:{}", i + 1);
                assert!(!text.trim().is_empty() && text.trim() == text, "{at}");
                assert_eq!(holes(key), holes(text), "{at} : {text}");
                assert_eq!(key.matches('*').count(), text.matches('*').count(), "{at} : {text}");
            }
        }
    }

    /// Chaque texte du code a sa ligne dans fr.txt, et aucune ligne ne sert a rien.
    #[test]
    fn textes_connus() {
        let mut used = std::collections::HashSet::new();
        for file in std::fs::read_dir("src").unwrap() {
            let path = file.unwrap().path();
            let code = std::fs::read_to_string(&path).unwrap();
            for start in ["txt(\"", "tf(\"", "halves(\"", "rich(\""] {
                for (at, _) in code.match_indices(start) {
                    if code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let key = code[at + start.len()..].split_once('"').unwrap().0;
                    assert!(FRENCH.lines().any(|l| l == key), "{path:?} : {key}");
                    used.insert(key.to_string());
                }
            }
        }
        let tables = crate::state::SHORTCUTS.iter().map(|s| s.1)
            .chain(crate::eq::PRESETS.iter().map(|p| p.0))
            .chain([crate::eq::CUSTOM])
            .chain(crate::theme::VINYLS.iter().map(|v| v.1))
            .chain(crate::theme::PRESETS.iter().map(|p| p.0))
            .chain(crate::stickers::STICKERS.iter().map(|s| s.1))
            .chain(crate::pages::ITEMS.iter().map(|i| i.1))
            .chain(crate::tour::texts());
        for key in tables {
            assert!(FRENCH.lines().any(|l| l == key), "{key}");
            used.insert(key.to_string());
        }
        // Le reste vient du programme, du relais et de bridge.js.
        let outside: String = ["../src-tauri/src/auth.rs", "../src-tauri/src/spotify.rs", "../src-tauri/src/social.rs", "../relais/src/salons.rs",
            "../src-tauri/src/lyrics.rs", "../src-tauri/src/desktop.rs", "../relais/src/main.rs", "../relais/src/base.rs", "bridge.js"]
            .iter().map(|f| std::fs::read_to_string(f).unwrap()).collect();
        for key in FRENCH.lines().filter(|l| !used.contains(*l) && !ERRORS.contains(l)) {
            assert!(outside.contains(&format!("\"{key}\"")), "inutile : {key}");
        }
    }

    #[test]
    fn trous() {
        assert_eq!(fill("{} de {}", &[&"Album", &"Zoé {x}"]), "Album de Zoé {x}");
        assert_eq!(fill("{2} ({1})", &[&1, &2]), "2 (1)");
        assert_eq!(read("Connexion refusée ({}) : {}", "Connexion refusée (400) : a : b"), Some(vec!["400", "a : b"]));
        assert_eq!(read("Spotify {} : sans détail", "Spotify 500 : autre"), None);
    }

    #[test]
    fn traduit_les_erreurs() {
        set("en");
        assert_eq!(tr("Vous êtes déjà amis"), "You're already friends");
        assert!(tr("Trop de demandes à Spotify, réessaie dans 12 secondes").contains("12"));
        assert_eq!(tr("autre chose"), "autre chose");
        assert_eq!(set("xx"), "en");
        set("fr");
    }
}
