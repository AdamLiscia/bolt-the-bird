//! Push 4 core, lane bugs61: the card types among cards in a graveyard (delirium, Emrakul, the Promised
//! End).
//!
//! CR 205.2a: "The card types are artifact, battle, conspiracy, creature, dungeon, enchantment, instant,
//! kindred, land, phenomenon, plane, planeswalker, scheme, sorcery, and vanguard." (Those of the
//! supplementary decks and conspiracies aren't in the engine.)
//!
//! CR 111.7: "A token that's in a zone other than the battlefield ceases to exist. This is a
//! state-based action". So until that check a token is in the graveyard, but CR 111.6: "A token isn't
//! a card", and CR 108.2b: "Tokens aren't considered cards".

use super::*;

/// The card types (CR 205.2a) of `d`, as bits.
fn type_bits(d: &CardDef) -> u16 {
    let t = &d.types;
    [
        t.artifact,
        t.battle,
        t.creature,
        t.enchantment,
        t.instant,
        t.land,
        t.planeswalker,
        t.sorcery,
        d.lp_pa.kindred,
    ]
    .iter()
    .enumerate()
    .fold(0, |bits, (i, &has)| bits | (u16::from(has) << i))
}

impl Game {
    /// The cards in `p`'s graveyard: no token that is still there (CR 111.6, 111.7).
    pub(super) fn w4c_bugs61_cards(&self, p: PlayerId) -> impl Iterator<Item = ObjId> + '_ {
        let there = self.players[p].graveyard.iter().copied();
        there.filter(|&c| !self.is_token(c))
    }

    /// The card types among cards in `p`'s graveyard, as bits.
    pub(super) fn w4c_bugs61_graveyard_types(&self, p: PlayerId) -> u16 {
        self.w4c_bugs61_cards(p)
            .fold(0, |bits, c| bits | type_bits(self.def_of(c)))
    }
}
