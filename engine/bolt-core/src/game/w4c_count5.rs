//! Push 4 core, lane count5: the pieces the last four of lanes count2's and count4's cards lacked.
//!
//! - [`W4cCount5Ext::enters_with_mana_spent`]: "enters with a number of +1/+1 counters on it equal to
//!   the amount of mana spent to cast it" (Gyrus). `Object::mana_spent` outlives the spell, so it only
//!   counts for a permanent that enters from the stack; one put onto the battlefield, or a token,
//!   wasn't cast and gets none.
//! - [`W4cCount5Ext::divides_greatest_hit`]: "X damage divided as you choose ..., where X is the
//!   greatest amount of damage dealt by a source to a permanent or player this turn" (Impact
//!   Resonance), as the total `Effect::DividedDamage` divides. See [`W4cCount5State::greatest`].
//! - [`W4cCount5Ext::graveyard_target_life_lost`]: its targets in a graveyard have mana value at most
//!   the life its controller lost this turn (Betor), checked again on resolution (CR 608.2b).
//! - [`W4cCount5Ext::host_has_attack_triggers`]: its `When::EquippedAttacks` triggers are abilities
//!   the equipped creature has (Conformer Shuriken): that creature's controller controls them, and
//!   "this creature" is that one even if the Equipment moves.
//!
//! Hooks in game.rs are behind [`W4cCount5State`]'s flags, which only a card with a [`W4cCount5Ext`]
//! sets: any other game runs exactly as before.

use super::*;

/// This lane's effects ([`Effect::LaneW4cCount5`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCount5Effect {
    /// "If that creature [slot 0] has greater power than this creature, put a number of +1/+1 counters
    /// on this creature equal to the difference", in a `host_has_attack_triggers` ability.
    CountersToMatchTarget,
}

/// This lane's pieces of a [`CardDef`] (`CardDef::subsystems`'s `w4c_count5`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cCount5Ext {
    pub enters_with_mana_spent: bool,
    pub divides_greatest_hit: bool,
    pub graveyard_target_life_lost: bool,
    pub host_has_attack_triggers: bool,
}

/// This lane's state on [`Game`]. The flags: some object has been a card with that piece (never
/// cleared; `Game::note_def_gates`).
#[derive(Clone, Debug, Default)]
pub struct W4cCount5State {
    pub mana_spent: bool,
    pub hits: bool,
    pub life_lost: bool,
    pub grants: bool,
    /// (turn, the greatest amount of damage a source dealt to a permanent or player at one time that
    /// turn).
    ///
    /// The official ruling on Impact Resonance (Gatherer, 2014-11-07): "Impact Resonance looks at the
    /// entire turn to see the greatest amount of damage dealt from a single source to a single
    /// permanent or player." It doesn't say whether two hits by one source on one recipient are added
    /// up. That they aren't is a judge forum moderator's answer, not an official ruling (C. Milne,
    /// 2015-04-07, apps.magicjudges.org/forum/post/112273): "Impact Resonance looks for the greatest
    /// single instance of damage dealt by a single source"; "In the case of the 4/4 double striker, X
    /// would be 4."
    pub greatest: (u32, i32),
}

impl Game {
    /// Sets this lane's gates for card `def` and its back (`Game::note_def_gates`).
    pub(super) fn w4c_count5_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for e in std::iter::once(d)
            .chain(d.back.as_deref())
            .filter_map(|d| d.subsystems.w4c_count5.as_deref())
        {
            let s = &mut self.w4c_count5;
            s.mana_spent |= e.enters_with_mana_spent;
            s.hits |= e.divides_greatest_hit;
            s.life_lost |= e.graveyard_target_life_lost;
            s.grants |= e.host_has_attack_triggers;
        }
    }

    /// Whether `id`'s card has this piece.
    fn w4c_count5_has(&self, id: ObjId, piece: fn(&W4cCount5Ext) -> bool) -> bool {
        self.def_of(id)
            .subsystems
            .w4c_count5
            .as_deref()
            .is_some_and(piece)
    }

    /// The spell `id` is entering the battlefield (CR 614.1c).
    pub(super) fn w4c_count5_enters_with(&mut self, id: ObjId) {
        if self.w4c_count5_has(id, |e| e.enters_with_mana_spent) {
            let n = self.obj(id).mana_spent as i32;
            self.enter_add_counters(id, n);
        }
    }

    /// A source dealt `amount` damage to a permanent or player.
    pub(super) fn w4c_count5_dealt(&mut self, amount: i32) {
        let turn = self.turn;
        let g = &mut self.w4c_count5.greatest;
        if g.0 != turn {
            *g = (turn, 0);
        }
        g.1 = g.1.max(amount);
    }

    /// The total `item` divides, if it's Impact Resonance's X. Taken while it's being cast, when the
    /// division is chosen (CR 601.2d): damage dealt later doesn't change it.
    pub(super) fn w4c_count5_divide(&self, item: &StackItem) -> Option<u8> {
        let spell = matches!(item.kind, StackKind::Spell | StackKind::SpellCopy);
        if !spell || !self.w4c_count5_has(item.source, |e| e.divides_greatest_hit) {
            return None;
        }
        let (turn, n) = self.w4c_count5.greatest;
        let n = if turn == self.turn { n } else { 0 };
        Some(n.clamp(0, u8::MAX as i32) as u8)
    }

    /// Whether `x` may be a target of `item` as far as `graveyard_target_life_lost` goes.
    pub(super) fn w4c_count5_slot_ok(&self, item: &StackItem, x: ObjId) -> bool {
        self.obj(x).zone != Zone::Graveyard
            || !self.w4c_count5_has(item.source, |e| e.graveyard_target_life_lost)
            || self.def_of(x).cost.mana_value() as i64 <= self.life_lost_now(item.controller) as i64
    }

    /// `c` attacked and the triggers of what it's equipped with were just put in `triggered`: those
    /// `c` has itself are its controller's. `extra` is `c`, `amount` its zone-change count.
    pub(super) fn w4c_count5_host_attacks(&mut self, before: usize, c: ObjId) {
        let (controller, zcc) = (self.obj(c).controller, self.obj(c).zcc);
        let defending = (self.n_players() > 2).then(|| self.defending_player(c));
        for i in before..self.triggered.len() {
            if self.w4c_count5_has(self.triggered[i].source, |e| e.host_has_attack_triggers) {
                let t = &mut self.triggered[i];
                t.controller = controller;
                t.extra = Some(c);
                t.amount = zcc as i32;
                t.about = defending;
            }
        }
    }

    pub(super) fn w4c_count5_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCount5Effect) {
        match e {
            W4cCount5Effect::CountersToMatchTarget => {
                let (Some(target), Some(c)) = (Game::slot_object(item, legal, 0), item.extra) else {
                    return;
                };
                let o = self.obj(c);
                if o.zone != Zone::Battlefield || o.zcc as i32 != item.amount {
                    return; // it's gone: nothing to put counters on
                }
                let more = self.power(target).saturating_sub(self.power(c));
                if more > 0 {
                    self.add_counters(c, more);
                }
            }
        }
    }
}
