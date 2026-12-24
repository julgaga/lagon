//! La base SQLite. Une amitie est rangee dans les deux sens.

use std::path::Path;

use axum::http::StatusCode;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::Erreur;

const SCHEMA: &str = "
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
PRAGMA busy_timeout = 5000;
CREATE TABLE IF NOT EXISTS gens (id TEXT PRIMARY KEY, secret BLOB NOT NULL, nom TEXT NOT NULL DEFAULT '', cree INTEGER NOT NULL DEFAULT (unixepoch()));
CREATE TABLE IF NOT EXISTS amis (
  a TEXT NOT NULL REFERENCES gens ON DELETE CASCADE, b TEXT NOT NULL REFERENCES gens ON DELETE CASCADE,
  lu INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (a, b)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS demandes (
  de TEXT NOT NULL REFERENCES gens ON DELETE CASCADE, a TEXT NOT NULL REFERENCES gens ON DELETE CASCADE,
  PRIMARY KEY (de, a)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS demandes_a ON demandes (a);
CREATE TABLE IF NOT EXISTS blocages (
  par TEXT NOT NULL REFERENCES gens ON DELETE CASCADE, qui TEXT NOT NULL REFERENCES gens ON DELETE CASCADE,
  PRIMARY KEY (par, qui)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS messages (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  de TEXT NOT NULL REFERENCES gens ON DELETE CASCADE, a TEXT NOT NULL REFERENCES gens ON DELETE CASCADE,
  genre TEXT NOT NULL, corps TEXT NOT NULL, date INTEGER NOT NULL, nonce TEXT NOT NULL, UNIQUE (de, nonce));
CREATE INDEX IF NOT EXISTS messages_paire ON messages (de, a, id);
CREATE INDEX IF NOT EXISTS messages_a ON messages (a, id);
";

/// Sans 0, O, 1, I ni L, faciles a confondre.
const LETTRES: &[u8; 31] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
const AMIS_MAX: i64 = 300;
const CHAMPS: &str = "id, de, a, genre, corps, date, nonce";

pub struct Base(Connection);
type Res<T> = Result<T, Erreur>;

/// Lit un ID tape a la main : tirets, espaces et minuscules acceptes.
pub fn identifiant(texte: &str) -> Option<String> {
    let id: String = texte.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect();
    (id.len() == 8 && id.bytes().all(|c| LETTRES.contains(&c))).then_some(id)
}

fn hasard<const N: usize>() -> [u8; N] {
    let mut octets = [0; N];
    getrandom::fill(&mut octets).expect("hasard du systeme");
    octets
}

fn nouvel_id() -> String {
    // 248 = 8 x 31 : au-dela, certaines lettres sortiraient plus souvent.
    let mut id = String::new();
    while id.len() < 8 {
        id.extend(hasard::<16>().iter().filter(|o| **o < 248).map(|o| LETTRES[(*o % 31) as usize] as char).take(8 - id.len()));
    }
    id
}

fn empreinte(secret: &str) -> Vec<u8> {
    Sha256::digest(secret.as_bytes()).to_vec()
}

fn message(l: &Row) -> rusqlite::Result<Value> {
    let corps: String = l.get(4)?;
    Ok(json!({
        "id": l.get::<_, i64>(0)?, "from": l.get::<_, String>(1)?, "to": l.get::<_, String>(2)?, "kind": l.get::<_, String>(3)?,
        "body": serde_json::from_str::<Value>(&corps).unwrap_or(Value::Null), "at": l.get::<_, i64>(5)?, "nonce": l.get::<_, String>(6)?,
    }))
}

impl Base {
    pub fn ouvrir(chemin: &Path) -> rusqlite::Result<Self> {
        let c = Connection::open(chemin)?;
        c.execute_batch(SCHEMA)?;
        Ok(Self(c))
    }

    pub fn copier(&self, chemin: &Path) -> rusqlite::Result<()> {
        let neuf = chemin.with_extension("neuf");
        let _ = std::fs::remove_file(&neuf);
        self.0.execute("VACUUM INTO ?1", [neuf.to_string_lossy()])?;
        std::fs::rename(&neuf, chemin).map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))
    }

    pub fn inscrire(&self) -> Res<(String, String)> {
        let secret: String = hasard::<32>().iter().map(|o| format!("{o:02x}")).collect();
        loop {
            let id = nouvel_id();
            if self.0.execute("INSERT OR IGNORE INTO gens (id, secret) VALUES (?1, ?2)", params![id, empreinte(&secret)])? == 1 {
                return Ok((id, secret));
            }
        }
    }

    pub fn reconnait(&self, id: &str, secret: &str) -> Res<bool> {
        let garde: Option<Vec<u8>> = self.0.prepare_cached("SELECT secret FROM gens WHERE id = ?1")?.query_row([id], |l| l.get(0)).optional()?;
        Ok(garde == Some(empreinte(secret)))
    }

    pub fn renommer(&self, id: &str, nom: &str) -> Res<()> {
        self.0.execute("UPDATE gens SET nom = ?2 WHERE id = ?1", [id, nom])?;
        Ok(())
    }

    pub fn nom(&self, id: &str) -> String {
        self.0.query_row("SELECT nom FROM gens WHERE id = ?1", [id], |l| l.get(0)).unwrap_or_default()
    }

    /// Un nom au hasard, impossible a deviner.
    pub fn code_salon() -> String {
        hasard::<16>().iter().map(|o| format!("{o:02x}")).collect()
    }

    /// L'un des deux a bloque l'autre.
    pub fn faches(&self, a: &str, b: &str) -> Res<bool> {
        self.existe("SELECT 1 FROM blocages WHERE (par = ?1 AND qui = ?2) OR (par = ?2 AND qui = ?1)", a, b)
    }

    fn liste(&self, sql: &str, id: &str) -> Res<Vec<String>> {
        let mut r = self.0.prepare_cached(sql)?;
        let ids = r.query_map([id], |l| l.get(0))?.collect::<Result<_, _>>()?;
        Ok(ids)
    }

    pub fn amis(&self, id: &str) -> Res<Vec<String>> {
        self.liste("SELECT b FROM amis WHERE a = ?1", id)
    }

    /// Efface tout, et rend les personnes a prevenir.
    pub fn supprimer(&self, id: &str) -> Res<Vec<String>> {
        let proches = self.liste("SELECT b FROM amis WHERE a = ?1 UNION SELECT a FROM demandes WHERE de = ?1 UNION SELECT de FROM demandes WHERE a = ?1", id)?;
        self.0.execute("DELETE FROM gens WHERE id = ?1", [id])?;
        Ok(proches)
    }

    fn existe(&self, sql: &str, a: &str, b: &str) -> Res<bool> {
        Ok(self.0.prepare_cached(sql)?.exists([a, b])?)
    }

    pub fn sont_amis(&self, a: &str, b: &str) -> Res<bool> {
        self.existe("SELECT 1 FROM amis WHERE a = ?1 AND b = ?2", a, b)
    }

    /// Demande en ami. Si l'autre l'avait deja fait, c'est accepte : `true`.
    pub fn demander(&mut self, moi: &str, autre: &str) -> Res<bool> {
        let refus = |code, texte| Err(Erreur::new(code, texte));
        let nom: String = self.0.query_row("SELECT nom FROM gens WHERE id = ?1", [moi], |l| l.get(0))?;
        if nom.is_empty() {
            return refus(StatusCode::BAD_REQUEST, "Choisis d'abord ton pseudo");
        }
        if self.sont_amis(moi, autre)? {
            return refus(StatusCode::CONFLICT, "Vous êtes déjà amis");
        }
        // Meme reponse que pour un ID inconnu : on n'apprend pas qu'on est bloque.
        let connu = self.0.query_row("SELECT 1 FROM gens WHERE id = ?1", [autre], |_| Ok(())).optional()?.is_some();
        let bloque = self.existe("SELECT 1 FROM blocages WHERE par = ?2 AND qui = ?1", moi, autre)?;
        if !connu || bloque {
            return refus(StatusCode::NOT_FOUND, "Personne n'a cet ID, vérifie-le");
        }
        let nombre = |id| self.0.query_row("SELECT (SELECT count(*) FROM amis WHERE a = ?1) + (SELECT count(*) FROM demandes WHERE de = ?1)", [id], |l| l.get::<_, i64>(0));
        if nombre(moi)? >= AMIS_MAX {
            return refus(StatusCode::BAD_REQUEST, "Ta liste d'amis est pleine");
        }
        let t = self.0.transaction()?;
        t.execute("DELETE FROM blocages WHERE par = ?1 AND qui = ?2", [moi, autre])?;
        let croise = t.execute("DELETE FROM demandes WHERE de = ?2 AND a = ?1", [moi, autre])? == 1;
        if croise {
            t.execute("DELETE FROM demandes WHERE de = ?1 AND a = ?2", [moi, autre])?;
            // Une amitie renouee ne doit pas ressortir d'anciens messages non lus.
            t.execute("INSERT OR IGNORE INTO amis SELECT ?1, ?2, ifnull(max(id), 0) FROM messages UNION ALL SELECT ?2, ?1, ifnull(max(id), 0) FROM messages", [moi, autre])?;
        } else {
            t.execute("INSERT OR IGNORE INTO demandes VALUES (?1, ?2)", [moi, autre])?;
        }
        t.commit()?;
        Ok(croise)
    }

    pub fn retirer(&mut self, moi: &str, autre: &str, bloquer: bool) -> Res<()> {
        let t = self.0.transaction()?;
        t.execute("DELETE FROM amis WHERE (a = ?1 AND b = ?2) OR (a = ?2 AND b = ?1)", [moi, autre])?;
        t.execute("DELETE FROM demandes WHERE (de = ?1 AND a = ?2) OR (de = ?2 AND a = ?1)", [moi, autre])?;
        if bloquer {
            t.execute("INSERT OR IGNORE INTO blocages SELECT ?1, id FROM gens WHERE id = ?2", [moi, autre])?;
        }
        t.commit()?;
        Ok(())
    }

    /// Tout ce que l'appli affiche, et les messages arrives apres `apres`.
    pub fn vue(&self, moi: &str, presents: &[String], apres: Option<i64>) -> Res<Value> {
        let nom: String = self.0.query_row("SELECT nom FROM gens WHERE id = ?1", [moi], |l| l.get(0))?;
        let mut r = self.0.prepare_cached(&format!(
            "SELECT {CHAMPS}, g_id, g_nom, non_lus FROM (
               SELECT g.id g_id, g.nom g_nom,
                 (SELECT count(*) FROM messages m WHERE m.de = amis.b AND m.a = amis.a AND m.id > amis.lu) non_lus,
                 max(ifnull((SELECT max(id) FROM messages WHERE de = amis.a AND a = amis.b), 0),
                     ifnull((SELECT max(id) FROM messages WHERE de = amis.b AND a = amis.a), 0)) dernier
               FROM amis JOIN gens g ON g.id = amis.b WHERE amis.a = ?1)
             LEFT JOIN messages ON id = dernier ORDER BY dernier DESC, g_nom COLLATE NOCASE"
        ))?;
        let amis: Vec<Value> = r.query_map([moi], |l| {
            let id: String = l.get(7)?;
            let mut dernier = l.get::<_, Option<i64>>(0)?.map(|_| message(l)).transpose()?;
            // Un resume suffit dans la liste d'amis.
            if let Some(corps) = dernier.as_mut().and_then(|m| m["body"].as_object_mut()) {
                corps.remove("tracks");
            }
            Ok(json!({ "online": presents.contains(&id), "id": id, "name": l.get::<_, String>(8)?, "unread": l.get::<_, i64>(9)?, "last": dernier }))
        })?.collect::<Result<_, _>>()?;
        let gens = |sql: &str| -> Res<Vec<Value>> {
            let mut r = self.0.prepare_cached(sql)?;
            let v = r.query_map([moi], |l| Ok(json!({ "id": l.get::<_, String>(0)?, "name": l.get::<_, String>(1)? })))?.collect::<Result<_, _>>()?;
            Ok(v)
        };
        let recues = gens("SELECT id, nom FROM demandes JOIN gens ON id = de WHERE a = ?1")?;
        // Le nom d'une personne reste cache tant qu'elle n'a pas accepte.
        let envoyees = gens("SELECT id, '' FROM demandes JOIN gens ON id = a WHERE de = ?1")?;
        let messages: Vec<Value> = match apres {
            None => Vec::new(),
            Some(apres) => {
                let mut r = self.0.prepare_cached(&format!(
                    "SELECT {CHAMPS} FROM messages WHERE id > ?2 AND ((a = ?1 AND de IN (SELECT b FROM amis WHERE a = ?1)) OR (de = ?1 AND a IN (SELECT b FROM amis WHERE a = ?1))) ORDER BY id LIMIT 200"
                ))?;
                let v = r.query_map(params![moi, apres], message)?.collect::<Result<_, _>>()?;
                v
            }
        };
        let fin: i64 = match (messages.last(), apres) {
            (Some(m), _) => m["id"].as_i64().unwrap_or(0),
            (None, Some(apres)) => apres,
            (None, None) => self.0.query_row("SELECT ifnull(max(id), 0) FROM messages", [], |l| l.get(0))?,
        };
        Ok(json!({
            "me": { "id": moi, "name": nom }, "friends": amis, "incoming": recues, "outgoing": envoyees,
            "more": messages.len() == 200, "messages": messages, "last": fin,
        }))
    }

    /// Les 50 messages d'avant `avant`, du plus ancien au plus recent.
    pub fn historique(&self, moi: &str, autre: &str, avant: i64) -> Res<Value> {
        if !self.sont_amis(moi, autre)? {
            return Err(Erreur::new(StatusCode::FORBIDDEN, "Vous n'êtes plus amis"));
        }
        let mut r = self.0.prepare_cached(&format!(
            "SELECT {CHAMPS} FROM messages WHERE id < ?3 AND ((de = ?1 AND a = ?2) OR (de = ?2 AND a = ?1)) ORDER BY id DESC LIMIT 50"
        ))?;
        let mut liste: Vec<Value> = r.query_map(params![moi, autre, avant], message)?.collect::<Result<_, _>>()?;
        liste.reverse();
        Ok(json!({ "more": liste.len() == 50, "messages": liste }))
    }

    pub fn envoyer(&self, moi: &str, autre: &str, genre: &str, corps: &Value, nonce: &str, date: i64) -> Res<Value> {
        if !self.sont_amis(moi, autre)? {
            return Err(Erreur::new(StatusCode::FORBIDDEN, "Vous n'êtes plus amis"));
        }
        self.0.execute(
            "INSERT OR IGNORE INTO messages (de, a, genre, corps, date, nonce) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![moi, autre, genre, corps.to_string(), date, nonce],
        )?;
        let sql = format!("SELECT {CHAMPS} FROM messages WHERE de = ?1 AND nonce = ?2");
        Ok(self.0.query_row(&sql, [moi, nonce], message)?)
    }

    /// `true` si des messages etaient non lus.
    pub fn lire(&self, moi: &str, autre: &str) -> Res<bool> {
        let dernier: i64 = self.0.query_row("SELECT ifnull(max(id), 0) FROM messages WHERE de = ?2 AND a = ?1", [moi, autre], |l| l.get(0))?;
        Ok(self.0.execute("UPDATE amis SET lu = ?3 WHERE a = ?1 AND b = ?2 AND lu < ?3", params![moi, autre, dernier])? == 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiants() {
        assert_eq!(identifiant(" 7kq4-m2xd ").as_deref(), Some("7KQ4M2XD"));
        assert!(identifiant("7KQ4M2X").is_none() && identifiant("0000-0000").is_none());
        assert_eq!(identifiant(&nouvel_id()).map(|i| i.len()), Some(8));
    }
}
