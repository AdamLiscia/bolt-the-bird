//! Push 4, lane bugs88: what has left the battlefield. A token doesn't come back (CR 111.8).

use super::*;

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
}
