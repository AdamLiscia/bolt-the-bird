//! Push 4 core, lane bugs101: a permanent whose size the effect that makes it gives has that size as it
//! enters. CR 111.3: "The spell or ability that creates a token may define the values of any number of
//! characteristics for the token." Enters triggers look at the permanents on the battlefield (CR 603.6a),
//! so what asks for the power (Garruk's Uprising, Elemental Bond, Welcoming Vampire) has to find it there.
//! Tests in bolt-cards/tests/w4_c_bugs101.rs.
//!
//! - "Create an X/X ... token": [`Game::w4b101_create_token_sized`]. Never write `Object::copy_base_pt`
//!   after `Game::create_token`: the token has entered by then.
//! - A copy that is 4/4 (eternalize, The Scarab God) and a crafted Wretched Bonemass are given their size
//!   before they're moved to the battlefield.

use super::*;

impl Game {
    /// [`Game::create_token`] for a token with the base power and toughness `size`: every token `def` this
    /// makes (doubled too) enters with it. A token created instead (Draconic Visitor, Fisher's Talent) or as
    /// well (Chatterfang, Academy Manufactor) has its own size.
    pub(super) fn w4b101_create_token_sized(&mut self, p: PlayerId, def: usize, size: (i32, i32)) {
        self.w4b101_size = Some(size);
        self.create_token(p, def); // which takes it at once
    }
}
