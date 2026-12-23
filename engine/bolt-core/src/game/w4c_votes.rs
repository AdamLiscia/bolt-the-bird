//! Push 4 core, lane votes: what the other players secretly chose, for a search.
//!
//! CR 701.38c and the cards of game/mp_md.rs: each player chooses without knowing the choices made before
//! theirs. [`Game::determinize`] replaces what a player can't see with a guess, so a search doesn't use it;
//! the choices are part of that. Every other player's is guessed uniformly among those they could have
//! made. The viewer's own stays, and so do revealed ones, which are no longer kept here.
//!
//! The guess changes what each card counts later together with [`SecretVote`], entry by entry:
//! [`Game::w4cv_set`] lists the places.

use super::mp_md::SecretVote;
use super::w3c_g::{W3cGAsk, W3cGEffect};
use super::*;

/// The opponent a permanent's controller secretly chose (Stalking Leonin), as `MpPbState::chosen` has it.
#[derive(Clone, Debug)]
struct Opponent {
    source: ObjId,
    zcc: u32,
    /// Who chose, and from whom.
    chooser: PlayerId,
    among: Vec<PlayerId>,
    revealed: bool,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cVotesState {
    /// Truth or Consequences' votes, who cast which, unless lane MD's vote has them (it does with lane
    /// bugs16).
    truth: Option<SecretVote>,
    opponents: Vec<Opponent>,
}

const TRUTH: [&str; 2] = ["truth", "consequences"];
const DILEMMA: [&str; 2] = ["silence", "snitch"];

impl Game {
    /// `p` answers `ask` (game/w3c_g.rs). A vote of Truth or Consequences is noted first, with who cast it.
    pub(super) fn w4cv_answer(&mut self, p: PlayerId, ask: W3cGAsk, a: Action) {
        if ask == W3cGAsk::TruthOrConsequences {
            self.w4cv_truth(p, a);
        }
        self.w3cg_decide(p, ask, a);
    }

    fn w4cv_truth(&mut self, p: PlayerId, a: Action) {
        let Some(source) = self.resolving.as_ref().map(|r| r.item.source) else {
            return;
        };
        if self.mpmd_is_open(source) {
            return; // noted there
        }
        if self.w3cg.votes == [0, 0] {
            self.w4cv.truth = None; // the first vote
        }
        let vote = self.w4cv.truth.get_or_insert_with(|| SecretVote {
            source,
            voters: Vec::new(),
            choices: Vec::new(),
        });
        let word = TRUTH[usize::from(a == Action::Mode(1))];
        vote.choices.push((p, SecretChoice::Word(word)));
    }

    /// `p` secretly chose an opponent for `source`, which has just been noted in `MpPbState::chosen`.
    pub(super) fn w4cv_opponent_chosen(&mut self, source: ObjId, p: PlayerId) {
        self.w4cv.opponents.retain(|o| o.source != source);
        let among: Vec<PlayerId> = self.opponents(p).collect();
        self.w4cv.opponents.push(Opponent {
            source,
            zcc: self.obj(source).zcc,
            chooser: p,
            among,
            revealed: false,
        });
    }

    /// The opponent chosen for `source` is revealed.
    pub(super) fn w4cv_opponent_revealed(&mut self, source: ObjId) {
        for o in &mut self.w4cv.opponents {
            o.revealed |= o.source == source;
        }
    }

    /// The secret choices being made now by what's resolving, those already made in order.
    fn w4cv_open(&self) -> Option<SecretVote> {
        let r = self.resolving.as_ref()?;
        // Its next step waits among the effects as long as anyone is asked; then the votes are counted.
        let asking = |e: &Effect| matches!(e, Effect::LaneW3cG(W3cGEffect::TruthOrConsequences { .. }));
        let truth = self.w4cv.truth.as_ref();
        let truth = truth.filter(|_| r.remaining.iter().any(asking));
        let votes = [self.mpmd.vote.as_ref(), truth];
        let mut votes = votes.into_iter().flatten();
        votes.find(|v| v.source == r.item.source).cloned()
    }

    /// Part of `determinize`: what `viewer` doesn't know of the others' secret choices is guessed. Takes no
    /// random number if there's nothing to guess.
    pub(super) fn w4cv_guess(&mut self, viewer: PlayerId, rng: &mut Rng) {
        if let Some(v) = self.w4cv_open() {
            for (k, &(p, was)) in v.choices.iter().enumerate() {
                if p == viewer {
                    continue;
                }
                let could = self.w4cv_could(v.source, p, was);
                if could.len() > 1 {
                    let now = could[rng.below(could.len())];
                    self.w4cv_set(v.source, k, p, was, now);
                }
            }
        }
        for i in 0..self.w4cv.opponents.len() {
            let o = &self.w4cv.opponents[i];
            let known = o.revealed || o.chooser == viewer;
            if known || o.among.len() < 2 || self.obj(o.source).zcc != o.zcc {
                continue;
            }
            let (source, zcc, q) = (o.source, o.zcc, o.among[rng.below(o.among.len())]);
            for c in &mut self.mppb.chosen {
                if (c.0, c.1) == (source, zcc) {
                    c.2 = q;
                }
            }
        }
    }

    /// Whether `source`'s vote is Círdan's (game/pd_vote.rs).
    fn w4cv_council(&self, source: ObjId) -> bool {
        self.lppb
            .pd_vote
            .as_ref()
            .is_some_and(|v| v.source == Some(source))
    }

    /// Everything `p` could have chosen where they chose `was`. (While players choose, nothing else changes,
    /// so that's what they could choose now.)
    fn w4cv_could(&self, source: ObjId, p: PlayerId, was: SecretChoice) -> Vec<SecretChoice> {
        match was {
            SecretChoice::Word(w) => {
                let words = [TRUTH, DILEMMA].into_iter().find(|words| words.contains(&w));
                words.map_or(Vec::new(), |words| words.map(SecretChoice::Word).to_vec())
            }
            SecretChoice::Player(_) if self.w4cv_council(source) => {
                self.pdv_players().into_iter().map(SecretChoice::Player).collect()
            }
            SecretChoice::Player(_) => self.opponents(p).map(SecretChoice::Player).collect(),
            // The same numbers the next player is offered (game/lp_pb.rs).
            SecretChoice::Number(_) => match self.decision {
                Some(Decision::ChooseNumber { min, max, .. }) => {
                    (min..=max).map(SecretChoice::Number).collect()
                }
                _ => Vec::new(),
            },
            SecretChoice::Object(_) => match self.decision {
                Some(Decision::SecretlyChooseCreature { victim, .. }) => {
                    self.creatures(victim).map(SecretChoice::Object).collect()
                }
                _ => Vec::new(),
            },
        }
    }

    /// Choice number `k` of `source`'s vote, `p`'s, is `now` instead of `was`, wherever it's kept.
    fn w4cv_set(&mut self, source: ObjId, k: usize, p: PlayerId, was: SecretChoice, now: SecretChoice) {
        let council = self.w4cv_council(source);
        let open = [self.mpmd.vote.as_mut(), self.w4cv.truth.as_mut()];
        for v in open.into_iter().flatten().filter(|v| v.source == source) {
            if let Some(c) = v.choices.get_mut(k).filter(|c| **c == (p, was)) {
                c.1 = now;
            }
        }
        match (was, now) {
            // Círdan (game/pd_vote.rs): votes received.
            (SecretChoice::Player(old), SecretChoice::Player(new)) if council => {
                if let Some(v) = self.lppb.pd_vote.as_mut() {
                    v.received[old] = v.received[old].saturating_sub(1);
                    v.received[new] += 1;
                }
            }
            // Mob Verdict (game/mp_pb.rs).
            (_, SecretChoice::Player(new)) => {
                if let Some(v) = self.mppb.votes.get_mut(k).filter(|v| v.0 == p) {
                    v.1 = new;
                }
            }
            // Truth or Consequences (game/w3c_g.rs): votes for each.
            (SecretChoice::Word(old), SecretChoice::Word(new)) if TRUTH.contains(&new) => {
                let votes = &mut self.w3cg.votes;
                let (old, new) = (usize::from(old == TRUTH[1]), usize::from(new == TRUTH[1]));
                votes[old] = votes[old].saturating_sub(1);
                votes[new] += 1;
            }
            // Prisoner's Dilemma (game/lp_o.rs).
            (_, SecretChoice::Word(new)) => {
                if let Some(v) = self.lpo.dilemma.get_mut(k).filter(|v| v.0 == p) {
                    v.1 = new == DILEMMA[0];
                }
            }
            // Wheel of Misfortune (game/lp_pb.rs).
            (_, SecretChoice::Number(new)) => {
                let numbers = self.lppb.numbers.as_mut();
                if let Some(v) = numbers.and_then(|n| n.chosen.get_mut(k)).filter(|v| v.0 == p) {
                    v.1 = new;
                }
            }
            // Malik (game.rs): it's in the question the second player is asked.
            (_, SecretChoice::Object(new)) => {
                if let Some(Decision::SecretlyChooseCreature { theirs: Some(t), .. }) = &mut self.decision {
                    *t = new;
                }
            }
        }
    }
}
