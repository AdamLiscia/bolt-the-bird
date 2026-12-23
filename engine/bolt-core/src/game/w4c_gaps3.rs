//! Push 4 core, lane gaps3: the last pieces of five precon cards, on top of lanes exilecast, foretell
//! and addcost. Scripts: bolt-cards/src/scripts/w4_c_gaps3.rs. Tests: bolt-cards/tests/w4_c_gaps3.rs.
//!
//! - Oona, Queen of the Fae: a color, then a token for each exiled card of that color.
//! - Abstract Performance: two piles, one of them face down, and an opponent's choice between them.
//! - Emissary of Grudges: an opponent chosen secretly as it enters (however it enters), and new targets
//!   for what that player controls.
//! - Summons of Saruman: the X of a flashback cost that exiles X cards.
//!
//! The hooks before priority and as a permanent enters are behind [`W4cGaps3State::on`], set only by a
//! card with [`crate::card::ManaExt::w4c_secret_opponent`], so other games are untouched.

use super::seats::AfterChoice;
use super::w4c_addcost::W4cCount;
use super::*;
use crate::effect::Who;

/// This lane's effects ([`Effect::LaneW4cGaps3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps3Effect {
    /// "Choose a color."
    ChooseColor,
    /// The player in slot 0 exiles the top X cards of their library. A `def` token for each card of
    /// the color chosen exiled this way.
    ExileTopXTokenPerChosenColor { def: usize },
    /// Exile the top `n` cards of your library in a face-down pile, then the next `n` face up.
    TwoPiles { n: u8 },
    /// "An opponent chooses one of those piles." It goes to your graveyard; you look at the other,
    /// which is what lane exilecast's `Offer` then offers.
    OpponentPicksPile,
    /// What is left of the other pile goes to your hand.
    PileToHand,
    /// "Choose new targets for [slot 0] if it's controlled by the chosen player and if it targets you
    /// or a permanent you control."
    NewTargetsIfChosenPlayers,
}

/// What a question is about ([`LpPbWhy::W4cGaps3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps3Why {
    /// A color: `Mode(0..5)`, WUBRG.
    Color,
    /// Which pile goes to the graveyard: `Yes` the face-up one, `No` the face-down one.
    Pile,
}

#[derive(Clone, Debug, Default)]
pub struct W4cGaps3State {
    /// A card with a secretly chosen opponent is in the game.
    pub on: bool,
    /// The color last chosen.
    color: u8,
    face_down: Vec<(ObjId, u32)>,
    face_up: Vec<(ObjId, u32)>,
    /// The pile that wasn't chosen.
    kept: Vec<(ObjId, u32)>,
    /// (permanent, its zone-change count, the opponent chosen as it entered). More than two players.
    secret: Vec<(ObjId, u32, PlayerId)>,
    /// The permanents there as anyone last got priority.
    seen: Vec<(ObjId, u32)>,
}

impl Game {
    pub(super) fn w4g3_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4g3.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.mana_ext.w4c_secret_opponent);
    }

    pub(super) fn w4g3_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cGaps3Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cGaps3Effect::ChooseColor => self.w4g3_ask(p, src, W4cGaps3Why::Color),
            W4cGaps3Effect::ExileTopXTokenPerChosenColor { def } => {
                let mut n = 0;
                for q in self.players_for(item, legal, Who::TargetPlayer(0)) {
                    for c in self.w4g3_exile_top(q, item.x) {
                        n += self.colors_of(c)[self.w4g3.color as usize] as u8;
                    }
                }
                if n > 0 {
                    let who = Who::You;
                    self.run_effect(item, legal, Effect::CreateToken { who, def, n });
                }
            }
            W4cGaps3Effect::TwoPiles { n } => {
                self.w4g3.kept.clear();
                let down = self.w4g3_exile_top(p, n);
                for &c in &down {
                    self.w4bugs_exiled_face_down(c, None, None); // nobody may look yet
                }
                let up = self.w4g3_exile_top(p, n);
                self.w4g3.face_down = self.w4g3_ids(&down);
                self.w4g3.face_up = self.w4g3_ids(&up);
            }
            W4cGaps3Effect::OpponentPicksPile => {
                if self.w4g3.face_down.is_empty() && self.w4g3.face_up.is_empty() {
                    return self.w4g3_keep(p, Vec::new());
                }
                let Some(q) = self.effect_opponent(p, Effect::LaneW4cGaps3(e)) else {
                    return; // asked which opponent; runs again with the answer
                };
                self.w4g3_ask(q, src, W4cGaps3Why::Pile);
            }
            W4cGaps3Effect::PileToHand => {
                let kept = std::mem::take(&mut self.w4g3.kept);
                for c in self.w4g3_still_exiled(&kept) {
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cGaps3Effect::NewTargetsIfChosenPlayers => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let chosen = if self.n_players() == 2 {
                    self.opponents(p).next()
                } else {
                    let entry = self.w4g3.secret.iter().find(|s| (s.0, s.1) == (src, zcc));
                    entry.map(|s| s.2)
                };
                let Some(chosen) = chosen else {
                    return; // it entered with nobody to choose
                };
                if self.n_players() > 2 {
                    self.mpmd_reveal_one(src, p, SecretChoice::Player(chosen));
                }
                let Some(i) = Game::slot_object(item, legal, 0).and_then(|x| self.targeted_item(x)) else {
                    return;
                };
                let yours = |t: &Chosen| match *t {
                    Chosen::Player(q) => q == p,
                    Chosen::Object(x, z) => {
                        let o = self.obj(x);
                        (o.zone, o.zcc, o.controller) == (Zone::Battlefield, z, p)
                    }
                };
                if self.items[i].controller == chosen && self.items[i].targets.iter().any(yours) {
                    self.ask_new_target(p, i, 0);
                }
            }
        }
    }

    fn w4g3_ids(&self, cards: &[ObjId]) -> Vec<(ObjId, u32)> {
        cards.iter().map(|&c| (c, self.obj(c).zcc)).collect()
    }

    fn w4g3_still_exiled(&self, cards: &[(ObjId, u32)]) -> Vec<ObjId> {
        let there = |e: &&(ObjId, u32)| self.obj(e.0).zone == Zone::Exile && self.obj(e.0).zcc == e.1;
        cards.iter().filter(there).map(|e| e.0).collect()
    }

    /// Exiles the top `n` cards of `q`'s library: those that are in exile now.
    fn w4g3_exile_top(&mut self, q: PlayerId, n: u8) -> Vec<ObjId> {
        let mut out = Vec::new();
        for _ in 0..n {
            let Some(&c) = self.players[q].library.last() else {
                break;
            };
            self.move_to(c, Zone::Exile);
            if self.obj(c).zone == Zone::Exile {
                out.push(c);
            }
        }
        out
    }

    /// The pile `p` keeps, to look at and cast from.
    fn w4g3_keep(&mut self, p: PlayerId, pile: Vec<(ObjId, u32)>) {
        for c in self.w4g3_still_exiled(&pile) {
            if self.exiled_face_down(c) {
                self.w4bugs_exiled_face_down(c, Some(p), None);
            }
        }
        self.w4cx_offer_from(pile.clone()); // game/w4c_exilecast.rs
        self.w4g3.kept = pile;
    }

    // ----- Questions -----

    fn w4g3_ask(&mut self, player: PlayerId, source: ObjId, why: W4cGaps3Why) {
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cGaps3(why),
            },
        );
    }

    pub(super) fn w4g3_legal(&self, why: W4cGaps3Why) -> Vec<Action> {
        match why {
            W4cGaps3Why::Color => (0..5).map(Action::Mode).collect(),
            W4cGaps3Why::Pile => vec![Action::Yes, Action::No],
        }
    }

    pub(super) fn w4g3_decide(&mut self, a: Action) {
        if let Action::Mode(color) = a {
            self.w4g3.color = color;
            return;
        }
        let Some(p) = self.resolving.as_ref().map(|r| r.item.controller) else {
            return;
        };
        let down = std::mem::take(&mut self.w4g3.face_down);
        let up = std::mem::take(&mut self.w4g3.face_up);
        let (chosen, other) = if a == Action::Yes { (up, down) } else { (down, up) };
        for c in self.w4g3_still_exiled(&chosen) {
            self.move_to(c, Zone::Graveyard);
        }
        self.w4g3_keep(p, other);
    }

    // ----- "As this enters, secretly choose an opponent" -----

    /// Before state-based actions and priority: each permanent that entered since has its opponent
    /// chosen. True if its controller is asked. Two players: nothing to choose.
    pub(super) fn w4g3_before_priority(&mut self, then: PlayerId) -> bool {
        if self.n_players() == 2 || self.is_over() {
            return false;
        }
        for x in self.battlefield.clone() {
            let id = (x, self.obj(x).zcc);
            if self.w4g3.seen.contains(&id) {
                continue;
            }
            self.w4g3.seen.push(id);
            if !self.def_of(x).mana_ext.w4c_secret_opponent || self.lost_abilities(x) {
                continue;
            }
            let p = self.obj(x).controller;
            let opponents: Vec<PlayerId> = self.opponents(p).collect();
            match opponents[..] {
                [] => {}
                [q] => self.w4g3_secret(id.0, id.1, q),
                _ => {
                    self.after_choice = Some((AfterChoice::W4cGaps3Secret(id.0, id.1), then));
                    self.mpmd_open(x, vec![p]); // secret until it's revealed (game/mp_md.rs)
                    let purpose = PlayerPurpose::Opponent;
                    self.ask(p, Decision::ChooseOpponent { purpose });
                    return true;
                }
            }
        }
        self.w4g3.seen = self.battlefield.iter().map(|&x| (x, self.obj(x).zcc)).collect();
        false
    }

    /// `q` was chosen for the permanent as it entered.
    pub(super) fn w4g3_secret(&mut self, x: ObjId, zcc: u32, q: PlayerId) {
        if self.mpmd_is_open(x) {
            self.mpmd_close();
        }
        self.w4g3.secret.retain(|s| s.0 != x);
        self.w4g3.secret.push((x, zcc, q));
    }

    // ----- "Flashback—..., Exile X cards from your graveyard." -----

    /// The most X can be, for a card whose flashback cost has an X that isn't mana.
    pub(super) fn w4g3_flashback_x(&self, p: PlayerId, c: ObjId) -> Option<u8> {
        let objects = self.def_of(c).mana_ext.w4c_addcost.flashback_objects?;
        let others = self.players[p].graveyard.iter().filter(|&&x| x != c).count();
        (objects.count == W4cCount::X).then_some(others.min(30) as u8)
    }
}
