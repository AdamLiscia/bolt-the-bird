//! Push 4 core, lane bugs34.
//!
//! A trigger's number is its place in its source's definition, but not always: lanes P and F number
//! triggers of their own from `1 << 24` and `1 << 25` (`Game::trigger_snapshots`), and a source that was
//! a copy has another definition once it has left. [`Game::ability_of`] knows them all; the code that
//! looks at triggers as a spell is cast asks it instead of indexing the definition.
//!
//! An emblem has its ability for good (CR 114), so one made by a copy (Spark Double as Venser) can't look
//! it up on that card later: it's kept here, under a number from `KEPT` up.

use super::*;

/// The first number of the abilities kept for emblems, up to `KEPT_LAST`: their block among the numbers
/// of all lanes (1 << 24 is lp_p.rs, 1 << 25 is w3c_f.rs, 1 << 20 and 1 << 26 to 1 << 31 are push 4 lanes).
const KEPT: usize = 3 << 30;
const KEPT_LAST: usize = u32::MAX as usize;

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs34State {
    /// The emblems' abilities: trigger number `KEPT + i` is entry `i`.
    kept: Vec<Ability>,
}

impl Game {
    /// The emblem `kind`, made by `src`: with its ability kept, if `src` is a copy now.
    pub(super) fn w4cb34_emblem(&mut self, mut kind: EmblemKind, src: ObjId) -> EmblemKind {
        let o = self.obj(src);
        if o.printed_def.is_none() && o.w3cc.form == 0 {
            return kind; // its card has the ability wherever it goes
        }
        if let EmblemKind::OnAnySpellCast { trigger }
        | EmblemKind::OnYourColorSpellCast { trigger, .. }
        | EmblemKind::Triggered { trigger, .. } = &mut kind
        {
            let ability = self.def_of(src).triggers.get(*trigger).map(|t| t.ability.clone());
            if let Some(a) = ability {
                *trigger = KEPT + self.w4cb34.kept.len();
                self.w4cb34.kept.push(a);
            }
        }
        kind
    }

    /// The ability kept under the trigger number `n`, if it's one of these.
    pub(super) fn w4cb34_kept(&self, n: usize) -> Option<&Ability> {
        if !(KEPT..=KEPT_LAST).contains(&n) {
            return None;
        }
        self.w4cb34.kept.get(n - KEPT)
    }

    /// The condition of a trigger waiting to go on the stack, whatever its number.
    pub(super) fn w4cb34_trigger_condition(&self, t: &StackItem) -> Option<Condition> {
        match t.kind {
            StackKind::Trigger(_) => self.ability_of(t).condition.clone(),
            _ => None,
        }
    }
}
