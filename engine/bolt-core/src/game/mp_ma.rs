//! Multiplayer lane MA: cards that still played a two-player approximation at more than two seats
//! on p2-r5 (census: ~/bolt-handoff/merger/phase2/mp_census_p2r5.md). Each piece is read only with
//! more than two players (or is a no-op with two), so two-player games play exactly as before.
//!
//! - Deadly Brew: "Each player sacrifices a creature or planeswalker." Each player chooses in turn
//!   order, then all the chosen permanents are sacrificed at once (CR 101.4, 701.21a), so a later
//!   chooser doesn't see the earlier ones already gone ([`MpMaState::brew_picks`]).
//! - Archangel of Tithes' block tax (game/lp_tax.rs): each defending player pays for the blockers
//!   they control (CR 509.1d), checked against their own mana.
//! - Myriad (CR 702.116a): each copy attacks "that player or a planeswalker they control", the
//!   controller's choice (`Decision::MaMyriadAttack`), asked only when they control one.
//! - Notion Thief: with Thieves under two or more different opponents, the drawing player chooses
//!   which replacement applies (CR 616.1, `Decision::MaNotionThief`). Asked for draws in a
//!   resolution (queued through game/t9.rs) and in the draw step. Remaining approximations: a draw
//!   outside both (Arcane Denial's upkeep draw, a Thief's own chained draw) and a draw that also
//!   faces dredge take the first Thief in turn order.

use super::*;

/// Lane MA's multiplayer state on [`Game`]. Only written with more than two players.
#[derive(Clone, Debug, Default)]
pub struct MpMaState {
    /// Deadly Brew: the permanents chosen so far, sacrificed together after the last pick (with two
    /// players too).
    pub brew_picks: Vec<ObjId>,
    /// Notion Thief: the opponent whose Thief the drawing player chose for the draw being made.
    pub thief_pick: Option<PlayerId>,
}

impl Game {
    /// Notion Thief, more than two players: the opponents of `p` (not already replacing this draw)
    /// who control a Notion Thief with its abilities, when two or more do and this isn't `p`'s
    /// first draw of their draw step (`draw_step`). Then `p` chooses which replacement applies
    /// (CR 616.1): `Decision::MaNotionThief`. Empty otherwise (always with two players).
    pub(super) fn mpma_thief_options(&self, p: PlayerId, draw_step: bool) -> Vec<PlayerId> {
        if self.n_players() <= 2 {
            return Vec::new();
        }
        let first_in_draw_step = draw_step
            && self.step == Step::Draw
            && self.active == p
            && self.lp_c.draw_step_first_turn != self.turn;
        if first_in_draw_step {
            return Vec::new();
        }
        let v: Vec<PlayerId> = self
            .opponents(p)
            .filter(|&q| {
                !self.lp_c.thief_chain.contains(&q)
                    && !self.players[q].lost
                    && self.permanents(q).any(|x| {
                        self.def_of(x).mana_ext.steals_opponents_extra_draws && !self.lost_abilities(x)
                    })
            })
            .collect();
        if v.len() >= 2 {
            v
        } else {
            Vec::new()
        }
    }

    /// `Decision::MaNotionThief` answered: `q`'s Notion Thief replaces `player`'s draw (read by
    /// `Game::lpc_thief_takes_draw`), then the rest of the draws go on.
    pub(super) fn mpma_thief_chosen(
        &mut self,
        player: PlayerId,
        q: PlayerId,
        left: u32,
        more: Vec<(PlayerId, u32)>,
        draw_step: bool,
    ) {
        self.mpma.thief_pick = Some(q);
        self.in_draw_step_draw = draw_step;
        self.draw_now(player);
        self.in_draw_step_draw = false;
        self.mpma.thief_pick = None;
        self.after_draw_replacement(player, left, more, draw_step);
    }

    /// The planeswalkers `q` controls that a myriad copy could attack.
    fn mpma_walkers(&self, q: PlayerId) -> Vec<ObjId> {
        self.permanents(q)
            .filter(|&w| self.types_of(w).planeswalker && !self.lpcl_cant_be_attacked(w))
            .collect()
    }

    /// `Decision::MaMyriadAttack`'s answers: the player, or one of their planeswalkers.
    pub(super) fn mpma_myriad_actions(&self, q: PlayerId) -> Vec<Action> {
        std::iter::once(Action::ChoosePlayer(q))
            .chain(self.mpma_walkers(q).into_iter().map(Action::Pick))
            .collect()
    }

    /// After a myriad copy of `source` was made attacking `q`: if `q` controls a planeswalker, ask
    /// `p` which the copy attacks (returns true: asked; `rest` is asked after).
    pub(super) fn mpma_ask_myriad_attack(
        &mut self,
        p: PlayerId,
        source: ObjId,
        token: Option<ObjId>,
        q: PlayerId,
        rest: &[PlayerId],
    ) -> bool {
        let Some(token) = token else {
            return false;
        };
        if self.obj(token).zone != Zone::Battlefield || self.mpma_walkers(q).is_empty() {
            return false;
        }
        let rest = rest.to_vec();
        self.ask(
            p,
            Decision::MaMyriadAttack {
                source,
                token,
                player: q,
                rest,
            },
        );
        true
    }

    /// `Decision::MaMyriadAttack` answered: `Pick(w)` moves the copy onto planeswalker `w`; then
    /// the next opponent's `MyriadCopy`.
    pub(super) fn mpma_myriad_attack(
        &mut self,
        p: PlayerId,
        source: ObjId,
        token: ObjId,
        q: PlayerId,
        mut rest: Vec<PlayerId>,
        a: Action,
    ) {
        if let Action::Pick(w) = a {
            if self.obj(w).zone == Zone::Battlefield && self.obj(w).controller == q {
                if let Some(c) = self.combat.as_mut() {
                    c.at_planeswalker.retain(|e| e.0 != token);
                    c.at_planeswalker.push((token, w));
                }
            }
        }
        if !rest.is_empty() {
            let to = rest.remove(0);
            self.ask(p, Decision::MyriadCopy { source, to, rest });
        }
    }
}
