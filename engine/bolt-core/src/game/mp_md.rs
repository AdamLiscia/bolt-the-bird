//! Lane MD: secret choices (CR 701.38c secret council, and every "secretly chooses" card). Each
//! voter chooses without knowing the earlier choices; all are revealed together after the last one.
//!
//! The engine never showed a vote in the observation or the event log; the service's action log did
//! (every move's label). This module tracks which secret choice is open ([`SecretVote`]: who has
//! chosen, who is still to choose, never what), so the observation's `vote` key and the service can
//! say "waiting for votes" and mask the moves, and emits one [`Event::SecretChoiceRevealed`] per
//! voter at the reveal. The counting stays in each card's own state, exactly as before.
//!
//! - Prisoner's Dilemma (game/lp_o.rs): each opponent, silence or snitch.
//! - Mob Verdict (game/mp_pb.rs), more than two players: each player votes for another player.
//! - Círdan the Shipwright (game/pd_vote.rs): each player votes for a player.
//! - Truth or Consequences (game/w3c_g.rs): each player, truth or consequences.
//! - Wheel of Misfortune (game/lp_pb.rs): each player, a number.
//! - Malik, Grim Manipulator: that player and you each choose a creature that player controls.
//! - Stalking Leonin (game/mp_pb.rs), more than two players: the opponent chosen as it enters,
//!   revealed when its exile ability resolves (with two players there is nothing to choose).
//!
//! Nothing here changes what a player may do or what is counted: the same decisions are asked in the
//! same order, and play is byte-identical at every table size.

use super::*;

/// One voter's secret choice, as revealed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretChoice {
    /// A word the card names (Prisoner's Dilemma: "silence" or "snitch").
    Word(&'static str),
    /// A player (seat).
    Player(PlayerId),
    /// A number (Wheel of Misfortune).
    Number(u8),
    /// An object (Malik: a creature).
    Object(ObjId),
}

/// A secret choice in progress.
#[derive(Clone, Debug)]
pub struct SecretVote {
    /// The spell or ability asking.
    pub source: ObjId,
    /// Everyone who chooses, in the order they are asked.
    pub voters: Vec<PlayerId>,
    /// The choices so far, in order (never shown before the reveal).
    pub choices: Vec<(PlayerId, SecretChoice)>,
    /// For each of `choices`, everything that voter could have chosen (game/w4c_hidden3.rs).
    pub options: Vec<Vec<SecretChoice>>,
}

impl SecretVote {
    /// The voters who have chosen.
    pub fn voted(&self) -> Vec<PlayerId> {
        self.choices.iter().map(|e| e.0).collect()
    }

    /// The voters still to choose, in order.
    pub fn waiting(&self) -> Vec<PlayerId> {
        let done = self.voted();
        self.voters
            .iter()
            .copied()
            .filter(|q| !done.contains(q))
            .collect()
    }
}

/// Lane MD's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct MpMdState {
    /// The secret choice being made, if any.
    pub vote: Option<SecretVote>,
}

impl Game {
    /// A secret choice by `voters` (in order) for `source` begins.
    pub(super) fn mpmd_open(&mut self, source: ObjId, voters: Vec<PlayerId>) {
        self.mpmd.vote = Some(SecretVote {
            source,
            voters,
            choices: Vec::new(),
            options: Vec::new(),
        });
    }

    /// Whether `source`'s secret choice is open.
    pub(super) fn mpmd_is_open(&self, source: ObjId) -> bool {
        self.mpmd.vote.as_ref().is_some_and(|v| v.source == source)
    }

    /// `p` made their secret choice `c` (ignored when no choice is open).
    pub(super) fn mpmd_voted(&mut self, p: PlayerId, c: SecretChoice) {
        if self.mpmd.vote.is_none() {
            return;
        }
        let options = self.w4c_hidden3_options(p, c);
        if let Some(v) = self.mpmd.vote.as_mut() {
            if !v.voters.contains(&p) {
                v.voters.push(p);
            }
            v.choices.push((p, c));
            v.options.push(options);
        }
    }

    /// Every choice is revealed at once: one `Event::SecretChoiceRevealed` per voter, in voting
    /// order. Does nothing when no choice is open.
    pub(super) fn mpmd_reveal(&mut self) {
        let Some(v) = self.mpmd.vote.take() else {
            return;
        };
        for (player, choice) in v.choices {
            self.events.push(Event::SecretChoiceRevealed {
                source: v.source,
                player,
                choice,
            });
        }
    }

    /// The choice is made but stays secret (Stalking Leonin): the open vote ends without a reveal.
    pub(super) fn mpmd_close(&mut self) {
        self.mpmd.vote = None;
    }

    /// Stalking Leonin's chosen player is revealed (its exile ability's cost).
    pub(super) fn mpmd_reveal_one(&mut self, source: ObjId, player: PlayerId, choice: SecretChoice) {
        self.events.push(Event::SecretChoiceRevealed {
            source,
            player,
            choice,
        });
    }
}
