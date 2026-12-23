//! Push 4 core, lane bugs34.
//!
//! A trigger's number is its place in its source's definition, but not always: lanes P and F number
//! triggers of their own from `1 << 24` and `1 << 25` (`Game::trigger_snapshots`), and a source that was
//! a copy has another definition once it has left. [`Game::ability_of`] knows them all; the code that
//! looks at triggers as a spell is cast asks it instead of indexing the definition.

use super::*;

impl Game {
    /// The condition of a trigger waiting to go on the stack, whatever its number.
    pub(super) fn w4cb34_trigger_condition(&self, t: &StackItem) -> Option<Condition> {
        match t.kind {
            StackKind::Trigger(_) => self.ability_of(t).condition.clone(),
            _ => None,
        }
    }
}
