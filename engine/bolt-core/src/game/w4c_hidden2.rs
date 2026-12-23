//! Push 4 core, lane hidden2: a secretly chosen opponent (Stalking Leonin) is a secret from the bots'
//! search too. Tests: bolt-cards/tests/w4_c_hidden2.rs.
use super::w4c_gaps3::W4cGaps3Effect;
use super::*;

/// Who knows an entry of `MpPbState::chosen`, and what else it could have been.
#[derive(Clone, Debug)]
pub struct W4cHidden2Secret {
    pub source: ObjId,
    pub zcc: u32,
    /// The player who chose: they know, whoever controls the permanent now.
    pub chooser: PlayerId,
    /// The players they could choose, as they chose.
    pub options: Vec<PlayerId>,
    /// Revealed since: everyone knows.
    pub revealed: bool,
}

impl Game {
    /// `chooser` secretly chose an opponent for `source`.
    pub(super) fn w4c_hidden2_chosen(&mut self, chooser: PlayerId, source: ObjId, zcc: u32) {
        let options = self.opponents(chooser).collect();
        self.mppb.secrets.retain(|s| s.source != source);
        self.mppb.secrets.push(W4cHidden2Secret {
            source,
            zcc,
            chooser,
            options,
            revealed: false,
        });
    }

    /// "Reveal the player you chose" in `a`'s cost can't be paid by `p` for `source`: no player has been
    /// chosen for it yet, or not by `p` (CR 118.3). Two players: nothing is kept, and nothing asked.
    pub(super) fn w4c_hidden2_cant_reveal(&self, p: PlayerId, source: ObjId, a: &Activated) -> bool {
        if self.n_players() <= 2 || !Game::w4c_hidden2_reveals(&a.ability) {
            return false;
        }
        let zcc = self.obj(source).zcc;
        let mine = |s: &W4cHidden2Secret| (s.source, s.zcc, s.chooser) == (source, zcc, p);
        !self.mppb.secrets.iter().any(mine)
    }

    /// Whether `a`'s cost has "Reveal the player you chose".
    fn w4c_hidden2_reveals(a: &Ability) -> bool {
        let reveals = |e: &Effect| {
            matches!(
                e,
                Effect::MpPb(crate::effect::MpPbEffect::ExileSlotIfChosenPlayers(_))
                    | Effect::LaneW4cGaps3(W4cGaps3Effect::NewTargetsIfChosenPlayers)
            )
        };
        a.effects.iter().any(reveals)
    }

    /// "Reveal the player you chose" in the cost of `item`, just paid for (CR 602.1a): public from now.
    /// The ability keeps that player (`StackItem::about`), whatever becomes of its source (CR 113.7a).
    pub(super) fn w4c_hidden2_reveal_cost(&mut self, item: &mut StackItem) {
        let source = item.source;
        let zcc = self.obj(source).zcc;
        let known = self.mppb.chosen.iter().find(|c| (c.0, c.1) == (source, zcc));
        let Some(&(_, _, q)) = known else {
            return;
        };
        if !Game::w4c_hidden2_reveals(self.ability_of(item)) {
            return;
        }
        for s in &mut self.mppb.secrets {
            s.revealed |= s.source == source && s.zcc == zcc;
        }
        item.about = Some(q);
        self.mpmd_reveal_one(source, item.controller, SecretChoice::Player(q));
    }

    /// `determinize`: each opponent chosen secretly from `viewer` is guessed, every player it could
    /// have been as likely as any other. Nothing seen since then counts.
    pub(super) fn w4c_hidden2_guess(&mut self, viewer: PlayerId, rng: &mut Rng) {
        let mp_pb::MpPbState { chosen, secrets, .. } = &mut self.mppb;
        for s in secrets.iter().filter(|s| s.chooser != viewer && !s.revealed) {
            for c in chosen.iter_mut().filter(|c| (c.0, c.1) == (s.source, s.zcc)) {
                c.2 = s.options[rng.below(s.options.len())];
            }
        }
    }
}
