//! Prepare (Secrets of Strixhaven), a shared core piece: "While it's prepared, you may cast a copy
//! of its spell. Doing so unprepares it."
//!
//! A prepare card's spell half is its `CardDef::omen`, with `CardDef::prepare.card` set so the half
//! is never cast from hand. A prepared permanent offers `Action::CastOmen(permanent)` (no new
//! Action kind); taking it unprepares the permanent and casts a copy of the spell half (CR 707.12:
//! a copy of a card cast as a spell; CR 707.10f: it ceases to exist outside the stack). Its costs
//! are paid as usual, with the spell half's timing. Prepared is a designation of the permanent
//! (CR 700.x-style status): it ends when the permanent leaves the battlefield (a new object, CR
//! 400.7).
//!
//! Everything here runs only while `PrepareState::on` (a prepare card has been in this game).

use super::*;

#[derive(Clone, Debug, Default)]
pub struct PrepareState {
    /// A prepare card has been in this game (any zone).
    pub on: bool,
    /// The prepared permanents: (the permanent, its zcc).
    pub prepared: Vec<(ObjId, u32)>,
    /// "Whenever that creature deals combat damage to a player this combat, this creature becomes
    /// prepared" (Stensian Sanguinist): (that creature, its zcc, the source, its zcc, the turn).
    pub on_hit: Vec<(ObjId, u32, ObjId, u32, u32)>,
}

impl Game {
    /// Whether `id` is prepared.
    pub fn is_prepared(&self, id: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.obj(id).zone == Zone::Battlefield
            && self.prepare.prepared.iter().any(|&(x, z)| x == id && z == zcc)
    }

    /// `id` becomes prepared (no effect if it already is, or isn't a permanent with a prepare
    /// spell).
    pub fn become_prepared(&mut self, id: ObjId) {
        if self.obj(id).zone != Zone::Battlefield || !self.def_of(id).prepare.card || self.is_prepared(id) {
            return;
        }
        self.prepare.on = true;
        let zcc = self.obj(id).zcc;
        self.prepare
            .prepared
            .retain(|&(x, z)| self.objects[x.0 as usize].zcc == z);
        self.prepare.prepared.push((id, zcc));
    }

    fn unprepare(&mut self, id: ObjId) {
        self.prepare.prepared.retain(|&(x, _)| x != id);
    }

    /// A permanent entered: "This creature enters prepared."
    pub(super) fn prepare_entered(&mut self, id: ObjId) {
        if self.def_of(id).prepare.enters_prepared {
            self.become_prepared(id);
        }
    }

    /// `p`'s prepared permanents whose spell they may cast now: `Action::CastOmen(permanent)`.
    pub(super) fn prepare_actions(&self, p: PlayerId, sorcery_timing: bool, v: &mut Vec<Action>) {
        if self.prepare.prepared.is_empty() || self.cant_cast_now(p) {
            return;
        }
        let flash_all = self.flash_all(p);
        let mode = CastMode {
            mode: Some(OMEN_MODE),
            ..CastMode::default()
        };
        for &(id, _) in &self.prepare.prepared {
            if !self.is_prepared(id) || self.obj(id).controller != p {
                continue;
            }
            let Some(o) = &self.def_of(id).omen else {
                continue;
            };
            let flash_all = flash_all || (self.w4casting.on && self.w4casting_half_flash(p)); // game/w4c_casting.rs
            let castable = (sorcery_timing || flash_all || o.instant)
                && self.trigger_can_target(&Game::casting(id, p), &o.spell)
                && self.mode_affordable(p, id, mode);
            if castable && !v.contains(&Action::CastOmen(id)) {
                v.push(Action::CastOmen(id));
            }
        }
    }

    /// `Action::CastOmen(c)`: for a prepared permanent, unprepares it and returns the copy of its
    /// spell to cast; any other card is cast itself.
    pub(super) fn prepare_cast_copy(&mut self, p: PlayerId, c: ObjId) -> ObjId {
        if !(self.obj(c).zone == Zone::Battlefield && self.def_of(c).prepare.card) {
            return c;
        }
        self.unprepare(c);
        let def = self.obj(c).def;
        let copy = self.add_card(p, def, Zone::Exile);
        let o = self.obj_mut(copy);
        o.card_copy = true;
        o.controller = p;
        copy
    }

    /// Stensian Sanguinist: `creature` in slot `slot` — when it deals combat damage to a player
    /// this combat, `source` becomes prepared.
    pub fn prepare_mark_on_hit(&mut self, creature: ObjId, source: ObjId) {
        let entry = (
            creature,
            self.obj(creature).zcc,
            source,
            self.obj(source).zcc,
            self.turn,
        );
        let turn = self.turn;
        self.prepare.on_hit.retain(|e| e.4 == turn);
        self.prepare.on_hit.push(entry);
    }

    /// Creature `a` dealt combat damage to a player.
    pub(super) fn prepare_combat_hit(&mut self, a: ObjId) {
        if self.prepare.on_hit.is_empty() {
            return;
        }
        let zcc = self.obj(a).zcc;
        let turn = self.turn;
        let sources: Vec<(ObjId, u32)> = self
            .prepare
            .on_hit
            .iter()
            .filter(|e| e.0 == a && e.1 == zcc && e.4 == turn)
            .map(|e| (e.2, e.3))
            .collect();
        for (s, sz) in sources {
            if self.obj(s).zcc == sz {
                self.become_prepared(s);
            }
        }
    }
}
