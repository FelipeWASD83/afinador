//! What an optimization item is. The list itself lives in `catalog.rs`.

use crate::reg::Hive;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

pub type S = Cow<'static, str>;

/// A sentence in both languages of the app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Txt {
    pub pt: String,
    pub en: String,
}

impl Txt {
    pub fn new(pt: impl Into<String>, en: impl Into<String>) -> Txt {
        Txt { pt: pt.into(), en: en.into() }
    }
    pub fn get(&self, en: bool) -> &str {
        if en {
            &self.en
        } else {
            &self.pt
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Category {
    Games,
    Background,
    Apps,
    Privacy,
    Cleanup,
}

impl Category {
    pub const ALL: [Category; 5] =
        [Category::Games, Category::Background, Category::Apps, Category::Privacy, Category::Cleanup];
    pub fn id(self) -> &'static str {
        match self {
            Category::Games => "games",
            Category::Background => "background",
            Category::Apps => "apps",
            Category::Privacy => "privacy",
            Category::Cleanup => "cleanup",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Benefit {
    Fps,
    Background,
    Ram,
    Privacy,
    Disk,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Risk {
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Restart {
    None,
    /// sign out and in again (or restart Explorer)
    SignOut,
    Reboot,
}

/// The four texts every item shows.
pub struct Text {
    pub name: S,
    pub what: S,
    pub why: S,
    pub risk: S,
}

#[derive(Clone, Copy, Debug)]
pub enum Want {
    Dword(u32),
    Str(&'static str),
    /// the value must not exist
    Absent,
    /// this number, or no value at all (when "no value" already means the same to Windows)
    DwordOrAbsent(u32),
}

/// One registry value an item sets. `default` is what Windows has out of the box: used to undo an item that
/// was already applied before the Afinador saw it (no snapshot to go back to).
#[derive(Clone, Copy, Debug)]
pub struct RegSet {
    pub hive: Hive,
    pub path: &'static str,
    pub name: &'static str,
    pub want: Want,
    pub default: Want,
}

/// A service whose start type an item changes. Start types: 2 automatic, 3 manual, 4 disabled.
#[derive(Clone, Copy, Debug)]
pub struct SvcSet {
    pub name: &'static str,
    pub want: u32,
    pub default: u32,
}

/// A Store app the item removes (for the user and from provisioning, so a new account does not get it).
#[derive(Clone, Copy, Debug)]
pub struct AppSpec {
    /// package name (the part of the family name before the `_`)
    pub package: &'static str,
    /// Microsoft Store product id, to reinstall on undo; empty if the Store does not have it
    pub store_id: &'static str,
    pub pt: &'static str,
    pub en: &'static str,
    /// checked by default (conservative list)
    pub default_on: bool,
}

pub type CheckFn = fn() -> State;
pub type ApplyFn = fn() -> Result<serde_json::Value, String>;
pub type UndoFn = fn(Option<&serde_json::Value>) -> Result<(), String>;

#[derive(Clone, Copy)]
pub struct Custom {
    pub check: CheckFn,
    pub apply: ApplyFn,
    pub undo: Option<UndoFn>,
}

#[derive(Clone, Copy)]
pub enum Kind {
    Reg(&'static [RegSet]),
    Services(&'static [SvcSet]),
    App(&'static AppSpec),
    Custom(Custom),
}

pub struct Item {
    pub id: S,
    pub category: Category,
    pub benefits: &'static [Benefit],
    pub risk: Risk,
    /// applied by "Optimize all"
    pub recommended: bool,
    pub admin: bool,
    pub restart: Restart,
    pub pt: Text,
    pub en: Text,
    pub kind: Kind,
    /// optional extra check: `Some(reason)` means this item does not apply to this PC
    pub applies: Option<fn() -> Option<Txt>>,
    /// replaces the standard check (for values where "absent" or another value also counts)
    pub check: Option<CheckFn>,
    /// a link to the source that backs the item (docs/pesquisa-otimizacoes.md has the full list)
    pub source: &'static str,
    /// cannot be undone (cleanup): the window says so before running it
    pub one_way: bool,
    /// an extra line under the item (size that would be freed, what was found)
    pub detail: Option<fn() -> Option<Txt>>,
}

impl Item {
    pub fn text(&self, en: bool) -> &Text {
        if en {
            &self.en
        } else {
            &self.pt
        }
    }
    pub fn undoable(&self) -> bool {
        match self.kind {
            Kind::Custom(c) => c.undo.is_some(),
            _ => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    Applied,
    NotApplied,
    Partial,
    NotApplicable(Txt),
    Error(Txt),
}

impl State {
    pub fn id(&self) -> &'static str {
        match self {
            State::Applied => "applied",
            State::NotApplied => "not_applied",
            State::Partial => "partial",
            State::NotApplicable(_) => "not_applicable",
            State::Error(_) => "error",
        }
    }
}
