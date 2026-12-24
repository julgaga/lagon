//! Recherche au fil de la frappe, partagee par la page Recherche et la palette.

use gloo_timers::future::TimeoutFuture;
use leptos::{prelude::*, task::spawn_local};
use serde_json::Value;

use crate::api;

#[derive(Clone, Copy)]
pub struct Finder {
    /// Derniers resultats recus, gardes a l'ecran pendant la recherche suivante.
    pub results: RwSignal<Option<Result<Value, String>>>,
    pub busy: RwSignal<bool>,
}

impl Finder {
    /// Cherche `query` des qu'elle fait `min` lettres. Chaque frappe lance sa
    /// propre tache et seule la derniere a le droit d'ecrire : une demande lente
    /// ou perdue ne bloque jamais les suivantes.
    pub fn new(query: impl Fn() -> String + Send + Sync + 'static, min: usize, limit: u32) -> Self {
        let finder = Self { results: RwSignal::new(None), busy: RwSignal::new(false) };
        let latest = StoredValue::new(0u32);
        let query = Memo::new(move |_| query().trim().to_string());
        Effect::new(move |_| {
            let text = query.get();
            latest.update_value(|n| *n += 1);
            let mine = latest.get_value();
            if text.chars().count() < min {
                finder.results.set(None);
                finder.busy.set(false);
                return;
            }
            finder.busy.set(true);
            spawn_local(async move {
                let current = move || latest.try_get_value() == Some(mine);
                TimeoutFuture::new(250).await;
                if !current() {
                    return;
                }
                let kinds = "track,artist,album,playlist".to_string();
                let found = api::get("/search", &[("q", text), ("type", kinds), ("limit", limit.to_string())]).await;
                if current() {
                    finder.results.try_set(Some(found));
                    finder.busy.try_set(false);
                }
            });
        });
        finder
    }
}
