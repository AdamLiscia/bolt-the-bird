//! Push 4 core, lane bugs20: which players were attacked this combat, as attackers were declared (CR
//! 508.6), for melee (CR 702.121a). `Combat::attackers` isn't that: an attacker may have left combat
//! since, and a creature that entered attacking was never declared.
//!
//! And Equipment that are creatures (CR 301.5c).

use super::*;

/// Lane bugs20's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs20State {
    /// The players attacked in the last combat with attackers, each once; not for their planeswalkers
    /// or the battles they protect.
    attacked: Vec<PlayerId>,
}

impl Game {
    /// Attackers were just declared, at least one.
    pub(super) fn w4c_bugs20_attackers_declared(&mut self) {
        let Some(c) = self.combat.as_ref() else { return };
        let mut attacked: Vec<PlayerId> = c
            .attackers
            .iter()
            .filter(|&&a| !c.at_planeswalker.iter().any(|w| w.0 == a))
            .map(|&a| self.defending_player(a))
            .collect();
        attacked.sort_unstable();
        attacked.dedup();
        self.w4c_bugs20.attacked = attacked;
    }

    /// The players attacked this combat, in seat order, even those who have left the game since.
    pub(super) fn w4c_bugs20_attacked(&self) -> &[PlayerId] {
        &self.w4c_bugs20.attacked
    }

    /// CR 301.5c: `x` is an Equipment that's also a creature, without reconfigure, so it can't be
    /// attached to anything; an effect that would attach it doesn't move it (CR 701.3b).
    pub(super) fn w4c_bugs20_cant_equip(&self, x: ObjId) -> bool {
        !self.def_of(x).lp_pa.reconfigure && self.types_of(x).creature && self.has_subtype(x, "Equipment")
    }

    /// CR 704.5p: `x`, attached to something, is a creature. Not an Aura, which would go to the
    /// graveyard instead; with reconfigure it isn't one while it's attached (CR 702.151b).
    pub(super) fn w4c_bugs20_attached_creature(&self, x: ObjId) -> bool {
        let d = self.def_of(x);
        !d.aura && !d.reanimating_aura && !self.obj(x).bestowed && self.types_of(x).creature
    }

    /// Melee of `c`, controlled by `p`: +1/+1 until end of turn for each opponent `p` attacked this
    /// combat (ruling on Adriana, Captain of the Guard: whether or not the attackers or that opponent are still there).
    pub(super) fn w4c_bugs20_melee(&mut self, p: PlayerId, c: ObjId) {
        let n = self.w4c_bugs20_attacked().iter().filter(|&&q| q != p).count() as i32;
        if n > 0 && self.obj(c).zone == Zone::Battlefield {
            self.until_eot.push(Modifier {
                obj: c,
                zcc: self.obj(c).zcc,
                power: n,
                toughness: n,
                keywords: Keywords::NONE,
                dies: None,
            });
        }
    }
}
