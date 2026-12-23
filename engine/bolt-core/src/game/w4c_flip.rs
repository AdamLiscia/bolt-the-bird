//! Push 4 core, lane FLIP: flip cards (CR 710). Scripts in bolt-cards/src/scripts/w4_c_flip.rs, tests
//! in bolt-cards/tests/w4_c_flip.rs.
//!
//! The flipped half is its own definition (`LpPbExt::w4c_flip`, from the pool row's "flip"), with the
//! card's cost and colors (CR 710.1c). A permanent's `Object::w4c_flipped` is its flipped status:
//! `Game::def_of` then answers with that half, so the name, types, text, power and toughness are its.
//! It isn't a double-faced card: `CardDef::back` stays empty, so nothing that transforms sees it. The
//! status isn't copiable (CR 707.2), isn't undone while it stays (CR 710.4), and is forgotten as the
//! permanent leaves.
//!
//! A half with a trigger, or with a piece that another lane watches for as a card enters the game,
//! needs more than this: `Game::note_def_gates` looks only at the upper half.

use super::*;

/// This lane's effects ([`crate::Effect::LaneW4cFlip`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFlipEffect {
    /// After the card in this slot was exiled from a graveyard: if no cards are in that graveyard, flip
    /// the source.
    FlipIfGraveyardEmpty(u8),
    /// If you control this many lands or more, flip the source.
    FlipIfLandsAtLeast(u8),
}

/// Added to the number of an ability on the stack once its source has flipped.
const FROM_UPPER_HALF: usize = 1000;

impl Game {
    pub(super) fn w4c_flip_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cFlipEffect) {
        match e {
            W4cFlipEffect::FlipIfGraveyardEmpty(slot) => {
                let Some(card) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let owner = self.obj(card).owner; // a card is only ever in its owner's graveyard
                if self.players[owner].graveyard.is_empty() && self.still_same_source(item) {
                    self.w4c_flip(item.source);
                }
            }
            W4cFlipEffect::FlipIfLandsAtLeast(n) => {
                let lands = self
                    .permanents(item.controller)
                    .filter(|&x| self.types_of(x).land)
                    .count();
                if lands >= n as usize && self.still_same_source(item) {
                    self.w4c_flip(item.source);
                }
            }
        }
    }

    /// Flips `id`, if it's a permanent with a flipped half and shows its upper one.
    fn w4c_flip(&mut self, id: ObjId) {
        if self.obj(id).zone != Zone::Battlefield || self.def_of(id).lp_pb.w4c_flip.is_none() {
            return;
        }
        // Abilities of the upper half still on the stack stay that: under a number the flipped half's
        // own can't take (`ability_of` looks for the ability as it was activated).
        let mut kept = Vec::new();
        for i in &mut self.items {
            if let (true, StackKind::Activated(n)) = (i.source == id, i.kind) {
                i.kind = StackKind::Activated(n + FROM_UPPER_HALF);
                kept.push(n);
            }
        }
        for n in kept {
            let was = self
                .activated_snapshots
                .iter()
                .rev()
                .find(|e| e.0 == id && e.1 == n)
                .map(|e| e.2.clone());
            if let Some(a) = was {
                self.activated_snapshots
                    .retain(|e| (e.0, e.1) != (id, n + FROM_UPPER_HALF));
                self.activated_snapshots.push((id, n + FROM_UPPER_HALF, a));
            }
        }
        self.obj_mut(id).w4c_flipped = true;
        self.resync_static_source(id); // the other half's statics
    }
}
