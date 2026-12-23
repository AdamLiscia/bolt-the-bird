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
//! - "This ability triggers only once each turn" (`Effect::OnlyOnceEachTurn`; the words are defined
//!   nowhere, and CR 702.179d uses them): a later event the same turn doesn't trigger it, even if the
//!   first trigger was countered. It used to trigger and do nothing. An additional time it triggers for
//!   the same event (CR 603.2d) is no later event, so it acts. "Do this only once each turn" (an
//!   optional ability with that effect) is CR 603.2h: "This ability triggers only if its source’s
//!   controller has not yet taken the indicated action that turn."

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

    /// Takes out the waiting triggers of abilities that trigger only once each turn and already have,
    /// and notes the others in `Game::triggered_once_turn`. Each trigger is looked at once, before the
    /// additional times it triggers are added.
    pub(super) fn w4bugs55_only_once(&mut self) {
        let mut i = self.triggered_scanned;
        while i < self.triggered.len() {
            if !self.w4bugs55_triggered_before(i) {
                i += 1;
                continue;
            }
            self.triggered.remove(i);
            for (from, to, _) in &mut self.lppa.veyran {
                // Veyran's ranges index `triggered`.
                *from -= usize::from(*from > i);
                *to -= usize::from(*to > i);
            }
        }
    }

    /// Whether the waiting trigger `triggered[i]` is of an ability that has had its one trigger this
    /// turn. If this is that one, notes it.
    fn w4bugs55_triggered_before(&mut self, i: usize) -> bool {
        let item = &self.triggered[i];
        let StackKind::Trigger(n) = item.kind else {
            return false;
        };
        let ability = self.ability_of(item);
        if !ability.effects.contains(&Effect::OnlyOnceEachTurn) {
            return false;
        }
        if !self.condition_holds(ability, item.controller, item.source)
            || !self.mppa_condition_ok(ability, item)
        {
            return false; // it doesn't trigger (CR 603.4), so this isn't its one time
        }
        let (src, turn, optional) = (item.source, self.turn, ability.optional);
        let o = self.obj(src);
        // The object it was as it triggered. One that had left the battlefield looks back: it's the
        // object it was there, also if its card has returned since (lane bugs60).
        let zcc = item.source_zcc.unwrap_or(o.zcc);
        let left = zcc != o.zcc || o.zone != Zone::Battlefield;
        let before = self
            .triggered_once_turn
            .iter()
            .any(|&(x, z, k, t)| (x, k, t) == (src, n, turn) && (z == zcc || (left && z + 1 == zcc)));
        if !before && !optional {
            self.triggered_once_turn.retain(|e| e.3 == turn);
            self.triggered_once_turn.push((src, zcc, n, turn));
        }
        before // for "do this only once", noted as it's done
    }
}
