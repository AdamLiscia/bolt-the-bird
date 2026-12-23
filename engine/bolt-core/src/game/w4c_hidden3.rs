//! Push 4 core, lane hidden3: the choices already made in an open secret vote (game/mp_md.rs) are a
//! secret from the bots' search too. Tests: bolt-cards/tests/w4_c_hidden3.rs.
use super::*;

impl Game {
    /// What `p` could have chosen instead of `c`, as they choose it: what they were offered.
    pub(super) fn w4c_hidden3_options(&self, p: PlayerId, c: SecretChoice) -> Vec<SecretChoice> {
        let words = |w: [&'static str; 2]| w.map(SecretChoice::Word).to_vec();
        match c {
            SecretChoice::Word("silence" | "snitch") => words(["silence", "snitch"]),
            SecretChoice::Word(_) => words(["truth", "consequences"]),
            // Círdan: any player. Mob Verdict: another player.
            SecretChoice::Player(_) if self.lppb.pd_vote.is_some() => {
                self.pdv_players().into_iter().map(SecretChoice::Player).collect()
            }
            SecretChoice::Player(_) => self.opponents(p).map(SecretChoice::Player).collect(),
            // Wheel of Misfortune: up to the most they were offered (`lppb_number_next`).
            SecretChoice::Number(n) => {
                let max = self.lppb.numbers.as_ref().map_or(n, |r| r.asked_max);
                (0..=max).map(SecretChoice::Number).collect()
            }
            // Malik: a creature of the player asked first.
            SecretChoice::Object(_) => {
                let victim = self.mpmd.vote.as_ref().and_then(|v| v.voters.first().copied());
                let theirs = self.creatures(victim.unwrap_or(p));
                theirs.map(SecretChoice::Object).collect()
            }
        }
    }

    /// `determinize`: each choice of the open vote but `viewer`'s own is guessed, everything the voter
    /// could have chosen as likely as anything else, in the vote and in the card's own record alike.
    pub(super) fn w4c_hidden3_guess(&mut self, viewer: PlayerId, rng: &mut Rng) {
        let Some(mut vote) = self.mpmd.vote.take() else {
            return;
        };
        for (c, options) in vote.choices.iter_mut().zip(&vote.options) {
            if c.0 != viewer && !options.is_empty() {
                let guess = options[rng.below(options.len())];
                self.w4c_hidden3_record(c.0, c.1, guess);
                c.1 = guess;
            }
        }
        self.mpmd.vote = Some(vote);
    }

    /// `voter` chose `new`, not `old`, in the record the asking card counts from.
    fn w4c_hidden3_record(&mut self, voter: PlayerId, old: SecretChoice, new: SecretChoice) {
        match (old, new) {
            // Prisoner's Dilemma (game/lp_o.rs).
            (SecretChoice::Word("silence" | "snitch"), SecretChoice::Word(w)) => {
                for e in self.lpo.dilemma.iter_mut().filter(|e| e.0 == voter) {
                    e.1 = w == "silence";
                }
            }
            // Truth or Consequences (game/w3c_g.rs): counted, truth first.
            (SecretChoice::Word(o), SecretChoice::Word(n)) => {
                self.w3cg.votes[(o == "consequences") as usize] -= 1;
                self.w3cg.votes[(n == "consequences") as usize] += 1;
            }
            (SecretChoice::Player(o), SecretChoice::Player(n)) => match self.lppb.pd_vote.as_mut() {
                // Círdan (game/pd_vote.rs): counted per player.
                Some(v) => {
                    v.received[o] -= 1;
                    v.received[n] += 1;
                }
                // Mob Verdict (game/mp_pb.rs).
                None => {
                    for e in self.mppb.votes.iter_mut().filter(|e| e.0 == voter) {
                        e.1 = n;
                    }
                }
            },
            // Wheel of Misfortune (game/lp_pb.rs).
            (SecretChoice::Number(_), SecretChoice::Number(n)) => {
                if let Some(r) = self.lppb.numbers.as_mut() {
                    for e in r.chosen.iter_mut().filter(|e| e.0 == voter) {
                        e.1 = n;
                    }
                }
            }
            // Malik: the question to the second chooser holds the first choice.
            (SecretChoice::Object(_), SecretChoice::Object(x)) => {
                if let Some(Decision::SecretlyChooseCreature { theirs, .. }) = self.decision.as_mut() {
                    if theirs.is_some() {
                        *theirs = Some(x);
                    }
                }
            }
            _ => unreachable!("a guess is of the same kind"),
        }
    }
}
