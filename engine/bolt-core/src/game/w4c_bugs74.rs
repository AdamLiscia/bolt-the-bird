//! Push 4 core, lane bugs74: "attacks alone". CR 506.5: "A creature attacks alone if it's the only
//! creature declared as an attacker during the declare attackers step." So it's settled as attackers are
//! declared: later changes to who is attacking don't matter (CR 702.83b).
//!
//! For another "whenever a creature you control attacks alone" ability: a `When::YouAttack` trigger whose
//! effect is in [`Game::w4cb74_needs_alone`] and takes the creature from [`Game::w4cb74_attacked_alone`].

use super::*;

impl Game {
    /// Attackers were declared: notes the only one.
    pub(super) fn w4cb74_note_alone(&mut self) {
        self.attacked_alone = match self.combat.as_ref().map(|c| &c.attackers[..]) {
            Some(&[a]) => Some((a, self.obj(a).zcc)),
            _ => None,
        };
    }

    /// Whether the trigger `t` is one of "whenever a creature you control attacks alone".
    fn w4cb74_needs_alone(&self, t: &StackItem) -> bool {
        matches!(t.kind, StackKind::Trigger(_))
            && self
                .ability_of(t)
                .effects
                .iter()
                .any(|e| matches!(e, Effect::Exalted | Effect::SearchAuraForLoneAttacker))
    }

    /// Of the "whenever you attack" triggers from `before` on, those that need a lone attacker didn't
    /// trigger if there isn't one.
    pub(super) fn w4cb74_only_alone(&mut self, before: usize) {
        if self.attacked_alone.is_some() {
            return;
        }
        let new = self.triggered.split_off(before);
        for t in new {
            if !self.w4cb74_needs_alone(&t) {
                self.triggered.push(t);
            }
        }
    }

    /// The creature that attacked alone this combat, if it's still on the battlefield.
    pub(super) fn w4cb74_attacked_alone(&self) -> Option<(ObjId, u32)> {
        self.attacked_alone.filter(|&(a, zcc)| {
            let o = self.obj(a);
            o.zone == Zone::Battlefield && o.zcc == zcc
        })
    }
}
