//! Push 4 core, lane ready5: two small pieces for cards built on lanes p2 and mass.
//!
//! - [`W4cReady5Effect::AddManaNextSpellCascades`]: "Target player adds N mana of any one color. The next
//!   spell they cast this turn has cascade." (Bigger on the Inside)
//! - `Scope::W4cReady5OtherYourLegendaryCreatures`: "Other legendary creatures you control" (Arvad the
//!   Cursed), an arm of `Game::statics_on_giving`.
//!
//! Nothing here runs unless a card uses one of them: the cast hook looks at nothing while
//! [`W4cReady5State::next_cascades`] is empty. Scripts in bolt-cards/src/scripts/w4_c_ready5.rs, tests in
//! bolt-cards/tests/w4_c_ready5.rs.

use super::*;
use crate::effect::W4cMassEffect;

/// Lane ready5's effects ([`Effect::LaneW4cReady5`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cReady5Effect {
    /// The player in target `slot` adds `n` mana of any one color, which they choose
    /// (`Decision::ManaOfOneColor`), and the next spell they cast this turn has cascade.
    AddManaNextSpellCascades { slot: u8, n: u8 },
}

/// Lane ready5's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cReady5State {
    /// "The next spell they cast this turn has cascade": the player and the turn, once for each effect
    /// that said so.
    pub next_cascades: Vec<(PlayerId, u32)>,
}

impl Game {
    pub(super) fn w4cready5_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cReady5Effect) {
        match e {
            W4cReady5Effect::AddManaNextSpellCascades { slot, n } => {
                let turn = self.turn;
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    self.w4cready5.next_cascades.push((q, turn));
                    let source = item.source;
                    self.ask(q, Decision::ManaOfOneColor { source, n });
                }
            }
        }
    }

    /// `p` cast the spell `card`, now on the stack: if it's the next one an effect waits for, it has
    /// cascade, once for each such effect, and each instance triggers (CR 702.85a, 702.85c). The trigger
    /// is the spell's own, numbered after those its definition lists and kept in
    /// `Game::trigger_snapshots`, so it resolves whatever becomes of the spell.
    pub(super) fn w4cready5_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        let turn = self.turn;
        let waiting = std::mem::take(&mut self.w4cready5.next_cascades);
        let (now, later): (Vec<_>, Vec<_>) = waiting
            .into_iter()
            .filter(|w| w.1 == turn)
            .partition(|w| w.0 == p);
        self.w4cready5.next_cascades = later;
        let zcc = self.obj(card).zcc;
        let first = self.def_of(card).triggers.len();
        for k in 0..now.len() {
            // X counts in the mana value of a spell on the stack (CR 202.3e).
            let cascade = Effect::LaneW4cMass(W4cMassEffect::CascadeWithX);
            let ability = Ability::new(Vec::new(), vec![cascade]);
            self.trigger_snapshots.push((card, zcc, first + k, ability));
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(first + k),
                extra: Some(card),
                source_zcc: Some(zcc),
                ..Game::casting(card, p)
            });
        }
    }
}
