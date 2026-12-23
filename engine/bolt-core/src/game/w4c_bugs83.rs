//! Push 4 core, lane bugs83: a prototype card cast by an effect may be prototyped.
//!
//! "A player who casts a spell with prototype can choose to cast that card 'prototyped.'" (CR 702.160a):
//! from any zone, and it's a choice of characteristics, not an alternative cost, so it goes together with
//! "without paying its mana cost" and with paying something else instead. It was offered from hand only,
//! and always for the prototype's cost. While casting it, only the prototype's mana cost counts (CR 719.3a):
//! "a spell with mana value 3 or less" lets a {6} card with prototype {2}{G} be cast. Anywhere else the card
//! has its normal characteristics (CR 719.4), so cascade and searches look at those.
//!
//! What an effect lets be cast is asked in game/w4c_freecast.rs, where the prototype is one more face
//! (`FreeFace::Prototype`). The action is the one from hand, `Action::CastAlternative`.
//!
//! Not covered: static permissions that don't say it there (the top of the library without Bolas's
//! Citadel, a graveyard with Muldrotha and the like) still offer the card's normal way only.

use super::*;

impl Game {
    /// The mana value of `c` cast prototyped, if it can be: a prototype card whose `CastAlternative` is that.
    pub(super) fn w4cb83_mv(&self, c: ObjId) -> Option<u32> {
        let d = self.def_of(c);
        let cost = d.mana_ext.prototype.filter(|_| d.alt_cost.is_none())?.0;
        Some(cost.mana_value())
    }

    /// Whether `mode` casts `c` prototyped.
    fn w4cb83_prototyped(&self, c: ObjId, mode: CastMode) -> bool {
        mode.alt && !mode.flashback && mode.extra.is_none() && self.w4cb83_mv(c).is_some()
    }

    /// The ways to cast `c`, a prototype card (`Game::cast_modes`): prototyped from another zone than the
    /// hand too, and not the normal way if only the prototype is within what the effect allows.
    pub(super) fn w4cb83_modes(&self, p: PlayerId, c: ObjId, v: &mut Vec<(Action, CastMode)>) {
        let Some(mv) = self.w4cb83_mv(c) else {
            return;
        };
        let for_life = self.citadel_top(p, c);
        let life = |mv: u32| self.players[p].life >= mv as i32;
        let alternative = Action::CastAlternative(c);
        let here = if for_life {
            life(mv)
        } else {
            self.obj(c).zone != Zone::Hand && self.w4fc_ok(c, FreeFace::Prototype)
        };
        if here && !v.iter().any(|e| e.0 == alternative) {
            v.push((
                alternative,
                CastMode {
                    alt: true,
                    ..CastMode::default()
                },
            ));
        }
        let whole = self.w4fc_ok(c, FreeFace::Front) && (!for_life || life(self.def_of(c).cost.mana_value()));
        if !whole {
            v.retain(|e| e.0 == alternative);
        }
    }

    /// Whether `c`, cast by `p` as `mode` says, is prototyped and costs no mana (`Game::spell_cost`):
    /// `other` is what else makes it free, `in_hand` whether it's cast from hand.
    pub(super) fn w4cb83_free(
        &self,
        p: PlayerId,
        c: ObjId,
        mode: CastMode,
        in_hand: bool,
        other: bool,
    ) -> bool {
        self.w4cb83_prototyped(c, mode)
            && (other
                || self.obj(c).cast_free
                || (in_hand
                    && (self.lppa.cast_from_hand_free[p]
                        || self.permanents(p).any(|x| self.def_of(x).free_from_hand))))
    }

    /// What's paid for `c`, cast prototyped, rather than its mana cost: {2} if it was airbent, or what one
    /// of lane E's ways says.
    pub(super) fn w4cb83_instead(&self, c: ObjId, mode: CastMode) -> Option<ManaCost> {
        if !self.w4cb83_prototyped(c, mode) {
            return None;
        }
        let way = || self.w3ce.on.then(|| self.w3ce_base_cost(c)).flatten();
        self.lppc_airbend_cost(c).or_else(way)
    }

    /// Bolas's Citadel, Valgavoth: whether `p` has the life for `c` prototyped.
    pub(super) fn w4cb83_life(&self, p: PlayerId, c: ObjId) -> bool {
        self.w4cb83_mv(c)
            .is_some_and(|mv| self.players[p].life >= mv as i32)
    }
}
