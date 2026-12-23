//! Cards push 4, core lane bugs55: three rules fixes.
//!
//! - An Aura card a search puts onto the battlefield (`SearchTo::Battlefield`: Planar Bridge, Zur the
//!   Enchanter) enters attached to what its controller chooses. CR 303.4f: "If an Aura is entering the
//!   battlefield under a player’s control by any means other than by resolving as an Aura spell, and
//!   the effect putting it onto the battlefield doesn’t specify the object or player the Aura will
//!   enchant, that player chooses what it will enchant as the Aura enters the battlefield." CR 303.4g:
//!   "If an Aura is entering the battlefield and there is no legal object or player for it to enchant,
//!   the Aura remains in its current zone, unless that zone is the stack." The question is lane
//!   bugs8's (game/w4c_bugs8.rs), `Decision::AuraEntersAttachedTo`.
//! - "Whenever this creature attacks" (`When::Attacks`) doesn't trigger for a creature that lost its
//!   abilities: a condition in `Game::declare_attacker`, as every other attack trigger has.

use super::*;

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs55State {
    /// The search that goes on once the Aura it found has entered: who searches, what for, where to,
    /// how many cards were left with this one, and this one.
    search: Option<(PlayerId, SearchFor, SearchTo, u8, ObjId)>,
}

impl Game {
    /// `p`'s search found `c`. An Aura card going onto the battlefield is taken care of here: true,
    /// and the search goes on in [`Game::w4bugs55_search_on`].
    pub(super) fn w4bugs55_found_aura(
        &mut self,
        p: PlayerId,
        what: SearchFor,
        to: SearchTo,
        left: u8,
        c: ObjId,
    ) -> bool {
        let SearchTo::Battlefield { tapped } = to else {
            return false;
        };
        if !self.def_of(c).aura || self.resolving.is_none() || self.oa_controller_for(p).is_some() {
            return false; // Opposition Agent exiles what is found
        }
        self.w4bugs55.search = Some((p, what, to, left, c));
        self.w4c_bugs8_found(c, p, tapped);
        true
    }

    /// From `continue_resolving`: goes on with a search whose Aura has entered, or stayed in the
    /// library. Whether there was one.
    pub(super) fn w4bugs55_search_on(&mut self) -> bool {
        let Some((p, what, to, left, c)) = self.w4bugs55.search.take() else {
            return false;
        };
        if left > 1 && !self.library_matches(p, what).is_empty() {
            let left = left - 1;
            self.ask(p, Decision::Search { what, to, left });
        } else {
            self.finish_search(p, to, Some(c));
        }
        true
    }
}
