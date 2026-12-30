//! What the last check found, in two numbers, for the control panel (Leme) to show without opening the Afinador.
//! `summary.json` in the data folder: `{"v":1,"done":7,"pending":3,"at":<seconds since 1970>}`, recommended items only.
//! Nothing reads it back here, and nobody can ask the Afinador to apply anything through it.

use crate::model::State;
use crate::{backup, paths};
use serde_json::json;

/// `(done, pending)` of the items given.
pub fn count<'a>(states: impl Iterator<Item = &'a State>) -> (u32, u32) {
    states.fold((0, 0), |(done, pending), s| match s {
        State::Applied => (done + 1, pending),
        State::NotApplied | State::Partial => (done, pending + 1),
        State::NotApplicable(_) | State::Error(_) => (done, pending),
    })
}

pub fn save<'a>(states: impl Iterator<Item = &'a State>) {
    let (done, pending) = count(states);
    let told = json!({ "v": 1, "done": done, "pending": pending, "at": backup::now() });
    let _ = paths::write_atomic(&paths::file("summary.json"), told.to_string().as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Txt;

    #[test]
    fn half_done_is_pending_and_what_does_not_apply_is_nothing() {
        let states = [State::Applied, State::Partial, State::NotApplied, State::NotApplicable(Txt::new("a", "a")), State::Error(Txt::new("b", "b")), State::Applied];
        assert_eq!(count(states.iter()), (2, 2));
    }
}
