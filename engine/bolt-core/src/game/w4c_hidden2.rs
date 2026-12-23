//! Push 4 core, lane hidden2: a secretly chosen opponent (Stalking Leonin) is a secret from the bots'
//! search too. Tests: bolt-cards/tests/w4_c_hidden2.rs.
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

    pub(super) fn w4c_hidden2_revealed(&mut self, source: ObjId, zcc: u32) {
        for s in &mut self.mppb.secrets {
            s.revealed |= s.source == source && s.zcc == zcc;
        }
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
