//! Nombre d'actions permises sur une duree glissante.

use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Limites(HashMap<String, (Duration, VecDeque<Instant>)>);

impl Limites {
    pub fn passe(&mut self, cle: &str, max: usize, duree: Duration) -> bool {
        let (_, dates) = self.0.entry(cle.into()).or_insert_with(|| (duree, VecDeque::new()));
        while dates.front().is_some_and(|d| d.elapsed() > duree) {
            dates.pop_front();
        }
        if dates.len() >= max {
            return false;
        }
        dates.push_back(Instant::now());
        true
    }

    pub fn balayer(&mut self) {
        self.0.retain(|_, (duree, dates)| dates.back().is_some_and(|d| d.elapsed() <= *duree));
    }
}
