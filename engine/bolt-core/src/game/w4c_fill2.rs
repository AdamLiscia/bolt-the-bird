//! Push 4 core, lane fill2: an emblem's "Whenever a creature attacks you" (Garruk, Apex Predator), and
//! moving an Aura that is the source of the ability (Prison Term: `LpFEffect::AttachSourceToSlot`, in
//! game/lp_f.rs). Everything else its cards need is other lanes'. Tests in
//! bolt-cards/tests/w4_c_fill2.rs.

use super::*;

impl Game {
    /// `c` was declared as an attacker (`Game::declare_attacker`): the emblems whose owner it attacks
    /// (not their planeswalker or battle) with `When::W4cRestrictCreatureAttacksYou`, lane restrict2's
    /// trigger, which that lane looks for on permanents only. The attacker is "it".
    pub(super) fn w4fl_creature_attacks(&mut self, c: ObjId) {
        if self.emblems.is_empty() {
            return;
        }
        let walker = self.attacking_planeswalker
            || self
                .combat
                .as_ref()
                .is_some_and(|f| f.at_planeswalker.iter().any(|e| e.0 == c));
        if walker {
            return;
        }
        let (you, power) = (self.defending_player(c), self.power(c));
        let before = self.triggered.len();
        for (q, kind, card) in self.emblems.clone() {
            if let EmblemKind::Triggered {
                when: When::W4cRestrictCreatureAttacksYou(n),
                trigger,
            } = kind
            {
                if q == you && power >= n {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(trigger),
                        extra: Some(c),
                        about: Some(self.obj(c).controller),
                        ..Game::casting(card, q)
                    });
                }
            }
        }
        self.fill_triggering(before, c);
    }
}
