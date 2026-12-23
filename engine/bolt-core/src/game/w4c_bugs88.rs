//! Push 4, lane bugs88: what has left the battlefield. A token doesn't come back (CR 111.8),
//! and Teysa Karlov and Gandalf the White still double what their own leaving triggers (CR 603.10a).

use super::*;

/// What a permanent was just before it left the battlefield, for lane PD's doublers: by the time its
/// triggers are collected a copy is its own card again, and its owner's.
#[derive(Clone, Copy, Debug, Default)]
pub struct W4cBugs88Left {
    /// Teysa Karlov, Gandalf the White: with their abilities.
    pub teysa: bool,
    pub gandalf: bool,
    pub legendary: bool,
}

impl Game {
    /// A token that has left the battlefield can't come back onto it: it stays where it is, until it
    /// ceases to exist (CR 111.8, 704.5d). That's what a blinked one does. Tokens are made in a hand
    /// or on the battlefield, and copies of permanent spells come from the stack, so none of those is
    /// meant.
    pub(super) fn w4b88_token_stays_away(&self, id: ObjId) -> bool {
        matches!(
            self.obj(id).zone,
            Zone::Exile | Zone::Graveyard | Zone::Library | Zone::Command
        ) && self.is_token(id)
    }

    /// `id` is about to leave the battlefield, in a game with a Teysa or a Gandalf.
    pub(super) fn w4b88_leaving(&mut self, id: ObjId) {
        let d = &self.def_of(id).lp_pd;
        let (teysa, gandalf) = (d.teysa, d.gandalf);
        let able = (teysa || gandalf) && !self.lost_abilities(id);
        self.lppd.w4b88_left = W4cBugs88Left {
            teysa: able && teysa,
            gandalf: able && gandalf,
            legendary: self.types_of(id).legendary,
        };
    }
}
