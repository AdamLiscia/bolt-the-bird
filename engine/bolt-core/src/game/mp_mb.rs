//! Multiplayer lane MB: cards that played a two-player approximation at more than two players.
//! Nothing here runs in a two-player game (every entry point checks `n_players() > 2`, or reads
//! state only these entry points fill).
//!
//! - The Black Gate (`Effect::GrantUnblockableIfBlockersMostLife`): "Choose a player with the most
//!   life or tied for most life. Target creature can't be blocked by creatures that player controls
//!   this turn." The ability's controller chooses as it resolves, among the players tied for the
//!   most life, themselves included (CR 608.2d); one such player is chosen without asking.
//! - Illusionist's Gambit: "Each of those creatures attacks that combat if able. They can't attack
//!   you or planeswalkers you control that combat." A per-creature attack requirement for this
//!   turn (CR 508.1d), not goad: attacking another player's planeswalker or battle meets it.

use super::*;

/// Lane MB's multiplayer state (more than two players only).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MpMbState {
    /// The Black Gate: creatures that can't be blocked by creatures a player controls this turn
    /// (creature, zcc, turn, the player).
    pub unblockable_by: Vec<(ObjId, u32, u32, PlayerId)>,
    /// The Black Gate: the players offered by the `Decision::ChoosePlayer` being asked (a bit per
    /// seat); 0 while none is.
    pub offer: u8,
    /// Illusionist's Gambit: creatures that attack this turn's next combat if able (creature, zcc,
    /// turn).
    pub must_attack: Vec<(ObjId, u32, u32)>,
    /// Any number of players: the entries of `Game::must_be_blocked` that stand for the attacker's own
    /// printed "must be blocked if able" (Vinebred Brawler), gone while it has no abilities.
    pub own_lure: Vec<(ObjId, u32, u32)>,
}

impl Game {
    /// More than two players: The Black Gate's effect for the creature in `slot`. Asks its
    /// controller to choose among the players tied for the most life when there are several; the
    /// effect runs again with the answer (`chosen_player`).
    pub(super) fn mpmb_black_gate(&mut self, item: &StackItem, legal: &[bool], slot: u8) {
        let Some(id) = Game::slot_object(item, legal, slot) else {
            return;
        };
        let live: Vec<PlayerId> = self.apnap().collect();
        let most = live.iter().map(|&q| self.players[q].life).max().unwrap_or(0);
        let tied: Vec<PlayerId> = live
            .into_iter()
            .filter(|&q| self.players[q].life == most)
            .collect();
        let q = if tied.len() == 1 {
            tied[0]
        } else if self.mpmb.offer != 0 {
            self.mpmb.offer = 0;
            match self.chosen_player.take() {
                Some(q) => q,
                None => return,
            }
        } else {
            let Some(r) = self.resolving.as_mut() else {
                return;
            };
            r.remaining
                .push_front(Effect::GrantUnblockableIfBlockersMostLife(slot));
            self.mpmb.offer = tied.iter().fold(0u8, |m, &q| m | (1 << q));
            let purpose = PlayerPurpose::Player;
            self.ask(item.controller, Decision::ChoosePlayer { purpose });
            if self.decision.is_none() {
                self.mpmb.offer = 0; // nobody to ask (left the game): the effect does nothing
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining.pop_front();
                }
            }
            return;
        };
        let turn = self.turn;
        self.mpmb.unblockable_by.retain(|e| e.2 == turn);
        let zcc = self.obj(id).zcc;
        self.mpmb.unblockable_by.push((id, zcc, turn, q));
    }

    /// The players a `Decision::ChoosePlayer` offers: while The Black Gate asks, only the players
    /// tied for the most life.
    pub(super) fn mpmb_player_offered(&self, q: PlayerId) -> bool {
        self.mpmb.offer == 0 || self.mpmb.offer & (1 << q) != 0
    }

    /// The Black Gate: whether `blocker` can't block `attacker` (its controller is the chosen
    /// player).
    pub(super) fn mpmb_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        let (zcc, turn, q) = (self.obj(attacker).zcc, self.turn, self.obj(blocker).controller);
        self.mpmb
            .unblockable_by
            .iter()
            .any(|&(a, z, t, p)| a == attacker && z == zcc && t == turn && p == q)
    }

    /// Illusionist's Gambit: `id` attacks this turn's combat if able (CR 508.1d).
    pub(super) fn mpmb_must_attack(&self, id: ObjId) -> bool {
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        self.mpmb
            .must_attack
            .iter()
            .any(|&(x, z, t)| x == id && z == zcc && t == turn)
    }
}
