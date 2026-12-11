//! Check, apply and undo one item. Apply always saves the original first (into `backup.json`), undo puts it
//! back exactly. An item that was already applied before the Afinador saw it (no saved original) undoes to the
//! Windows default written in the catalog.

use crate::backup::Store;
use crate::model::*;
use crate::reg::{self, Raw};
use crate::{pkg, svc};
use serde::{Deserialize, Serialize};
use serde_json::json;

fn matches(want: Want, cur: &Option<Raw>) -> bool {
    match want {
        Want::Dword(v) => cur.as_ref().and_then(|r| r.as_dword()) == Some(v),
        Want::Str(s) => cur.as_ref().and_then(|r| r.as_string()).as_deref() == Some(s),
        Want::Absent => cur.is_none(),
        Want::DwordOrAbsent(v) => cur.is_none() || cur.as_ref().and_then(|r| r.as_dword()) == Some(v),
    }
}

fn write_want(set: &RegSet, want: Want) -> Result<(), String> {
    let r = match want {
        Want::Dword(v) | Want::DwordOrAbsent(v) => reg::write(set.hive, set.path, set.name, &Raw::dword(v)),
        Want::Str(s) => reg::write(set.hive, set.path, set.name, &Raw::sz(s)),
        Want::Absent => reg::delete(set.hive, set.path, set.name),
    };
    r.map_err(|e| format!("{}\\{}\\{}: {e}", set.hive.label(), set.path, set.name))
}

fn count(states: &[bool]) -> State {
    let n = states.iter().filter(|b| **b).count();
    if states.is_empty() {
        State::NotApplicable(Txt::new("Nada para mudar neste PC.", "Nothing to change on this PC."))
    } else if n == states.len() {
        State::Applied
    } else if n == 0 {
        State::NotApplied
    } else {
        State::Partial
    }
}

pub fn check(item: &Item) -> State {
    if let Some(f) = item.applies {
        if let Some(reason) = f() {
            return State::NotApplicable(reason);
        }
    }
    if let Some(f) = item.check {
        return f();
    }
    match item.kind {
        Kind::Reg(sets) => {
            let v: Vec<bool> = sets.iter().map(|s| matches(s.want, &reg::read(s.hive, s.path, s.name))).collect();
            count(&v)
        }
        Kind::Services(sets) => {
            let v: Vec<bool> = sets
                .iter()
                .filter_map(|s| svc::start_type(s.name).map(|(start, _)| start == s.want))
                .collect();
            if v.is_empty() {
                return State::NotApplicable(Txt::new("Este serviço não existe neste Windows.", "This service does not exist on this Windows."));
            }
            count(&v)
        }
        Kind::App(spec) => app_state(spec),
        Kind::Custom(c) => (c.check)(),
    }
}

#[derive(Serialize, Deserialize)]
struct RegSaved {
    hive: reg::Hive,
    path: String,
    name: String,
    before: Option<Raw>,
}

#[derive(Serialize, Deserialize)]
struct SvcSaved {
    name: String,
    start: u32,
    delayed: bool,
}

pub fn apply(item: &Item, store: &mut Store) -> Result<(), String> {
    let id = item.id.to_string();
    let had_backup = store.items.contains_key(&id);
    match item.kind {
        Kind::Reg(sets) => {
            if !had_backup {
                let saved: Vec<RegSaved> = sets
                    .iter()
                    .map(|s| RegSaved { hive: s.hive, path: s.path.into(), name: s.name.into(), before: reg::read(s.hive, s.path, s.name) })
                    .collect();
                store.items.insert(id.clone(), Store::entry(json!(saved)));
                store.save()?;
            }
            for s in sets {
                write_want(s, s.want)?;
            }
        }
        Kind::Services(sets) => {
            if !had_backup {
                let saved: Vec<SvcSaved> = sets
                    .iter()
                    .filter_map(|s| svc::start_type(s.name).map(|(start, delayed)| SvcSaved { name: s.name.into(), start, delayed }))
                    .collect();
                store.items.insert(id.clone(), Store::entry(json!(saved)));
                store.save()?;
            }
            let mut errs = vec![];
            for s in sets {
                if svc::exists(s.name) {
                    if let Err(e) = svc::set_start(s.name, s.want, false) {
                        errs.push(e);
                    }
                }
            }
            if !errs.is_empty() {
                return Err(errs.join("; "));
            }
        }
        Kind::App(spec) => {
            if !had_backup {
                store.items.insert(id.clone(), Store::entry(json!({"package": spec.package, "store_id": spec.store_id})));
                store.save()?;
            }
            let r = pkg::remove_everywhere(spec.package);
            crate::custom::forget_installed();
            r?;
        }
        Kind::Custom(c) => {
            let saved = (c.apply)()?;
            if !had_backup {
                store.items.insert(id.clone(), Store::entry(saved));
                store.save()?;
            }
        }
    }
    Ok(())
}

pub fn undo(item: &Item, store: &mut Store) -> Result<(), String> {
    let id = item.id.to_string();
    let entry = store.items.get(&id).cloned();
    match item.kind {
        Kind::Reg(sets) => match entry {
            Some(e) => {
                let saved: Vec<RegSaved> = serde_json::from_value(e.saved).map_err(|e| e.to_string())?;
                for s in saved {
                    reg::restore(s.hive, &s.path, &s.name, &s.before).map_err(|e| format!("{}\\{}: {e}", s.path, s.name))?;
                }
            }
            None => {
                for s in sets {
                    write_want(s, s.default)?;
                }
            }
        },
        Kind::Services(sets) => match entry {
            Some(e) => {
                let saved: Vec<SvcSaved> = serde_json::from_value(e.saved).map_err(|e| e.to_string())?;
                for s in saved {
                    svc::set_start(&s.name, s.start, s.delayed)?;
                }
            }
            None => {
                for s in sets {
                    if svc::exists(s.name) {
                        svc::set_start(s.name, s.default, false)?;
                    }
                }
            }
        },
        Kind::App(spec) => {
            pkg::open_store_page(spec.store_id, spec.en)?;
        }
        Kind::Custom(c) => match c.undo {
            Some(f) => f(entry.as_ref().map(|e| &e.saved))?,
            None => return Err("this item cannot be undone".into()),
        },
    }
    store.items.remove(&id);
    store.save()?;
    Ok(())
}

const APPX: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Appx\\AppxAllUserStore";

/// Installed for this user = not applied. Gone for this user: applied when it was taken out of provisioning too,
/// partial when new accounts would still get it, and "not applicable" when it was never on this PC.
pub fn app_state(spec: &AppSpec) -> State {
    if crate::custom::has_package(spec.package) {
        return State::NotApplied;
    }
    let prefix = format!("{}_", spec.package.to_ascii_lowercase());
    let under = |sub: &str| reg::subkeys(reg::Hive::Lm, &format!("{APPX}\\{sub}")).iter().any(|k| k.to_ascii_lowercase().starts_with(&prefix));
    if under("Applications") {
        State::Partial
    } else if under("Deprovisioned") {
        State::Applied
    } else {
        State::NotApplicable(Txt::new("Não está instalado neste PC.", "Not installed on this PC."))
    }
}
