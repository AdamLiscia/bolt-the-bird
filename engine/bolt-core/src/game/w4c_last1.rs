//! Push 4 core, lane last1: "If a spell you control would deal damage to an opponent, prevent that
//! damage. Create a [token] for each 1 damage prevented this way." (Hostility;
//! [`W4cLast1Ext::spell_damage_to_opponents_becomes`]).
//!
//! - The damage of a spell: its source is the spell or copy that's resolving. A permanent's or an
//!   ability's isn't, nor is that of a creature a spell makes deal damage.
//! - Order (CR 616.1): the player who would be dealt the damage chooses, and wants the fewest tokens, so
//!   this comes before "deals double that damage" and other increases. It isn't asked, as nothing in
//!   `Game::deal_damage` is.
//! - Damage that can't be prevented is dealt, and nothing is created (CR 615.12).
//! - With several such permanents the first prevents it all.
//!
//! The hook in game.rs runs only while [`W4cLast1State::on`], which only a card with the piece turns on.

use super::*;

/// Lane last1's piece on a card (`ManaExt::w4c_last1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cLast1Ext {
    /// Damage a spell you control would deal to an opponent is prevented, and you create this token for
    /// each 1 prevented.
    pub spell_damage_to_opponents_becomes: Option<usize>,
}

/// Lane last1's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cLast1State {
    /// Some object in the game has been a card with a [`W4cLast1Ext`] piece (never cleared).
    pub on: bool,
}

impl Game {
    /// An object is now card `def` (`Game::note_def_gates`).
    pub(super) fn w4c_last1_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4c_last1.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.mana_ext.w4c_last1 != W4cLast1Ext::default());
    }

    /// Whether `amount` preventable damage from `source` to player `q` is prevented by a permanent of
    /// the resolving spell's controller; its tokens are created.
    pub(super) fn w4c_last1_prevents(&mut self, source: ObjId, q: PlayerId, amount: i32) -> bool {
        let spell = self
            .resolving
            .as_ref()
            .map(|r| &r.item)
            .filter(|i| i.source == source && matches!(i.kind, StackKind::Spell | StackKind::SpellCopy));
        let Some(p) = spell.map(|i| i.controller) else {
            return false;
        };
        if amount <= 0 || self.in_combat_damage || q == p {
            return false;
        }
        let token = self
            .permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .find_map(|x| {
                self.def_of(x)
                    .mana_ext
                    .w4c_last1
                    .spell_damage_to_opponents_becomes
            });
        let Some(token) = token else {
            return false;
        };
        // What the spell itself created stays "the tokens created this way".
        let created = std::mem::take(&mut self.last_created);
        for _ in 0..amount {
            self.create_token(p, token);
        }
        self.last_created = created;
        self.lpns_damage_prevented(Target::Player(q), amount);
        true
    }
}
