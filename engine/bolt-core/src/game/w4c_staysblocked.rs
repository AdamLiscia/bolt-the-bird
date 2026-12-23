//! Push 4, lane staysblocked: what leaves combat because it isn't what it was (CR 506.4), beside
//! lane bugs' [`Combat::stay_blocked`] (game/w4c_bugs.rs).
//!
//! - An attacking or blocking creature that stops being a creature is removed from combat: a God
//!   without the devotion, a crewed Vehicle or animated land whose effect is gone, what Bello
//!   animated once he is. What it was blocking stays blocked (CR 509.1h). It doesn't come back if it's
//!   a creature again later.
//! - An attacked planeswalker or battle that stops being one, changes controller, phases out or
//!   leaves is removed too: its attackers stay in combat and attack nothing (CR 506.4c,
//!   [`Combat::not_attacked`]).
//! - One that is attacked and also blocks loses only the part that's over (CR 506.4d).

use super::*;

impl Combat {
    /// `x` is removed from combat as something that is attacked.
    pub(super) fn w4sb_not_attacked(&mut self, x: ObjId) {
        if self.at_planeswalker.iter().any(|&(_, w)| w == x) && !self.not_attacked.contains(&x) {
            self.not_attacked.push(x);
        }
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

impl Game {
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
