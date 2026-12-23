//! Push 4 core, lane cmdr3: precon commanders no other lane had. Scripts in
//! bolt-cards/src/scripts/w4_c_cmdr3.rs, tests in bolt-cards/tests/w4_c_cmdr3.rs.
//!
//! - [`W4cCmdr3Ext`], a card's own pieces, in `ManaExt::w4c_cmdr3`.
//!
//! Every hook in the rest of the engine sits behind [`W4cCmdr3State::on`], set only when a card with
//! one of these pieces is added to the game, so any other game runs exactly as before.

use super::*;

/// A card's lane cmdr3 pieces (see [`crate::card::ManaExt::w4c_cmdr3`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cCmdr3Ext {
    /// "This creature's power and toughness are each equal to the number of experience counters you
    /// have." (Daxos the Returned's Spirits)
    pub pt_your_experience: bool,
}

/// The lane's triggers ([`When::W4cCmdr3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr3When {
    /// "Whenever [this] ... deals combat damage to a player", only while this isn't a nontoken
    /// [subtype] itself: for "[this] or another nontoken [subtype] you control", whose other trigger
    /// covers it then (Millicent copied by a token, or no longer a Spirit).
    HitsAPlayerNotAsNontoken(&'static str),
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCmdr3State {
    /// A card using this lane was added to the game (never cleared).
    pub on: bool,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4cmdr3_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4cmdr3.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.mana_ext.w4c_cmdr3.is_some() || f.triggers.iter().any(|t| matches!(t.when, When::W4cCmdr3(_)))
        });
    }

    /// The lane's pieces of `id` as it is now, unless it lost its abilities.
    fn w4cmdr3_ext(&self, id: ObjId) -> Option<&W4cCmdr3Ext> {
        let ext = self.def_of(id).mana_ext.w4c_cmdr3.as_deref();
        ext.filter(|_| !self.lost_abilities(id))
    }

    /// Added to `id`'s printed 0/0.
    pub(super) fn w4cmdr3_pt_bonus(&self, id: ObjId) -> i32 {
        match self.w4cmdr3_ext(id) {
            Some(x) if x.pt_your_experience => {
                let n = self.grpd.experience[self.obj(id).controller];
                n.min(i32::MAX as u32) as i32
            }
            _ => 0,
        }
    }

    /// Combat damage was dealt to players: (source, how much, player).
    pub(super) fn w4cmdr3_combat_hits(&mut self, hits: &[(ObjId, i32, PlayerId)]) {
        for &(x, _, q) in hits {
            if self.lost_abilities(x) {
                continue;
            }
            let nontoken = !self.is_token(x);
            let found = self.def_of(x).triggers.iter().position(|t| match t.when {
                When::W4cCmdr3(W4cCmdr3When::HitsAPlayerNotAsNontoken(sub)) => {
                    !(nontoken && self.has_subtype(x, sub))
                }
                _ => false,
            });
            if let Some(n) = found {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    about: Some(q),
                    ..Game::casting(x, self.obj(x).controller)
                });
            }
        }
    }
}
