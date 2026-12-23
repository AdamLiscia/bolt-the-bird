//! Push 4, lane staysblocked: what leaves combat because it isn't what it was (CR 506.4), beside
//! lane bugs' [`Combat::stay_blocked`] (game/w4c_bugs.rs).
//!
//! - An attacking or blocking creature that stops being a creature is removed from combat: a God
//!   without the devotion, a crewed Vehicle or animated land whose effect is gone, what Bello
//!   animated once he is. What it was blocking stays blocked (CR 509.1h). It doesn't come back if it's
//!   a creature again later.
//! - An attacked planeswalker or battle that stops being one, changes controller, phases out or
//!   leaves is removed too: its attackers stay in combat and attack nothing (CR 506.4c,
//!   [`Combat::not_attacked`]). What starts attacking it later in the combat, back on the battlefield
//!   or under its new controller, does attack it. Control changes: those through
//!   `lppd_give_control`; the others with lane control's `w4c_control_out_of_combat`.
//! - One that is attacked and also blocks loses only the part that's over (CR 506.4d).

use super::*;

impl Combat {
    /// `x` is removed from combat as something that is attacked.
    pub(super) fn w4sb_not_attacked(&mut self, x: ObjId) {
        let over = self.at_planeswalker.iter().filter(|e| e.1 == x);
        let new: Vec<_> = over
            .filter(|&e| !self.not_attacked.contains(e))
            .copied()
            .collect();
        self.not_attacked.extend(new);
    }

    /// Attacker `a` was attacking a planeswalker or battle that has been removed from combat.
    pub(super) fn w4sb_attacks_nothing(&self, a: ObjId) -> bool {
        self.attackers.contains(&a) && self.not_attacked.iter().any(|e| e.0 == a)
    }

    /// `a` is put onto the battlefield attacking: what it attacked before it left is over (CR 400.7).
    pub(super) fn w4sb_attacks_anew(&mut self, a: ObjId) {
        self.not_attacked.retain(|e| e.0 != a);
        self.at_planeswalker.retain(|e| e.0 != a);
    }

    /// `x` is no longer an attacking or blocking creature. The attackers it blocked stay blocked; a
    /// creature that was blocking `x` is still a blocking creature.
    fn w4sb_not_fighting(&mut self, x: ObjId) {
        self.w4bugs_removed(x);
        self.blocks.retain(|b| b.0 != x);
        self.attackers.retain(|&a| a != x);
        self.at_planeswalker.retain(|e| e.0 != x);
        self.attacked.retain(|e| e.0 != x);
        self.unblocked_damage.retain(|&a| a != x);
    }
}

/// What the creature returned for ninjutsu was attacking, if not a player (CR 702.49c).
#[derive(Clone, Copy, Debug)]
pub struct W4sbAttacked {
    what: ObjId,
    zcc: u32,
    controller: PlayerId,
    /// It had been removed from combat already.
    gone: bool,
}

impl Game {
    /// What `attacker` is attacking, for `w4sb_attacks_the_same`; `None` for a player.
    pub(super) fn w4sb_attacked_by(&self, attacker: ObjId) -> Option<W4sbAttacked> {
        let c = self.combat.as_ref()?;
        let what = c.at_planeswalker.iter().find(|e| e.0 == attacker)?.1;
        let o = self.obj(what);
        let gone = c.w4sb_attacks_nothing(attacker);
        Some(W4sbAttacked {
            what,
            zcc: o.zcc,
            controller: o.controller,
            gone,
        })
    }

    /// `ninja` attacks what `e` says, or nothing if that was removed from combat before or since.
    pub(super) fn w4sb_attacks_the_same(&mut self, ninja: ObjId, e: W4sbAttacked) {
        let (o, t) = (self.obj(e.what), self.types_of(e.what));
        let there = o.zcc == e.zcc
            && o.controller == e.controller
            && self.battlefield.contains(&e.what)
            && (t.planeswalker || t.battle);
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        if c.attackers.contains(&ninja) {
            c.at_planeswalker.push((ninja, e.what));
            if e.gone || !there {
                c.not_attacked.push((ninja, e.what));
            }
        }
    }

    /// Removes from combat what stopped being a creature, a planeswalker or a battle. Done as
    /// things settle, before anyone gets priority and so before damage.
    pub(super) fn w4sb_leave_combat(&mut self) {
        let Some(c) = &self.combat else {
            return;
        };
        let here = |x: ObjId| self.obj(x).zone == Zone::Battlefield;
        let blockers = c.blocks.iter().map(|b| b.0).filter(|&b| c.is_blocking(b));
        let fighting = c.attackers.iter().copied().chain(blockers);
        let not_creatures: Vec<ObjId> = fighting
            .filter(|&x| here(x) && !self.types_of(x).creature)
            .collect();
        let attacked = c.at_planeswalker.iter().map(|e| e.1);
        let not_walkers: Vec<ObjId> = attacked
            .filter(|&w| {
                let t = self.types_of(w);
                here(w) && !t.planeswalker && !t.battle
            })
            .collect();
        if not_creatures.is_empty() && not_walkers.is_empty() {
            return;
        }
        let c = self.combat.as_mut().expect("in combat");
        for x in not_creatures {
            c.w4sb_not_fighting(x);
        }
        for w in not_walkers {
            c.w4sb_not_attacked(w);
        }
    }
}
