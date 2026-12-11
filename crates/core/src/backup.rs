//! The original value of everything the Afinador changed, saved before the change. Undo reads it back.
//! Stored in `<data>\backup.json`. An entry leaves the file only when its undo succeeded.

use crate::paths;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    /// unix seconds
    pub at: u64,
    /// app version that made the change
    pub version: String,
    pub saved: serde_json::Value,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    pub items: BTreeMap<String, Entry>,
    /// changes made from the background list (keyed by `startup::Change::key`)
    #[serde(default)]
    pub startup: BTreeMap<String, Entry>,
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Store {
    pub fn load() -> Store {
        let p = paths::file("backup.json");
        match std::fs::read(&p) {
            Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|_| {
                // never lose a damaged backup: keep it aside and start a new one
                let _ = std::fs::copy(&p, paths::file(&format!("backup-damaged-{}.json", now())));
                Store::default()
            }),
            Err(_) => Store::default(),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        paths::write_atomic(&paths::file("backup.json"), &bytes).map_err(|e| e.to_string())
    }

    pub fn entry(saved: serde_json::Value) -> Entry {
        Entry { at: now(), version: env!("CARGO_PKG_VERSION").to_string(), saved }
    }
}
