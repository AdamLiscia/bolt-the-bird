//! pool-grow round 5 (pb): the engine pieces for grow_rounds.json[4]'s cards (scripts in
//! bolt-cards/src/scripts/pg_grow_r5_pb.rs, tests in bolt-cards/tests/pg_grow_r5_pb.rs). Choices are
//! `Decision::LpPbAsk` with `LpPbWhy::G5Pick`; every hook is gated by a per-game seen bit set in
//! `Game::lppb_note_def`.

use super::*;
use crate::effect::G5Effect;
use crate::game::LpPbWhy;

/// Round 5's state, in [`LpPbState`].
#[derive(Clone, Debug, Default)]
pub struct G5State {
    /// A City of Traitors was ever in this game (gates `Game::g5_land_played`).
    pub traitors_seen: bool,
    /// Orim's Chant (kicked): the turn creatures can't attack.
    pub no_attacks_turn: u32,
    /// The choice in progress (`LpPbWhy::G5Pick`).
    pub pick: Option<G5Pick>,
}

/// A run of `Pick`s from `cards` (each at most once), up to `max`, with `No` to stop when
/// `may_stop`; then `kind` says what happens to the chosen cards.
#[derive(Clone, Debug)]
pub struct G5Pick {
    pub kind: G5PickKind,
    pub cards: Vec<ObjId>,
    pub chosen: Vec<ObjId>,
    pub max: u8,
    pub may_stop: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum G5PickKind {
    /// Sarkhan's ultimates: the chosen library cards enter the battlefield together, then the
    /// library is shuffled.
    LibraryToBattlefield,
}

impl Game {
    /// The number of Plains `p` controls (Lay Down Arms).
    pub(super) fn g5_plains(&self, p: PlayerId) -> usize {
        self.permanents(p)
            .filter(|&x| self.has_subtype(x, "Plains"))
            .count()
    }

    pub(super) fn g5_effect(&mut self, item: &StackItem, legal: &[bool], e: G5Effect) {
        let p = item.controller;
        let src = item.source;
        match e {
            G5Effect::DestroyArtifactsEnchantmentsNoRegen => {
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| {
                        let t = self.types_of(x);
                        t.artifact || t.enchantment
                    })
                    .collect();
                for x in doomed {
                    self.destroy_no_regen(x);
                }
            }
            G5Effect::CantCastKickedNoAttacks(slot) => {
                if let (Some(&Chosen::Player(q)), true) = (
                    item.targets.get(slot as usize),
                    legal.get(slot as usize).copied().unwrap_or(false),
                ) {
                    self.no_more_spells_turn[q] = self.turn;
                }
                if item.kicked {
                    self.lppb.g5.no_attacks_turn = self.turn;
                }
            }
            G5Effect::StubbornDenial(slot) => {
                // Ferocious (CR 207.2c: an ability word): checked as it resolves.
                let ferocious = self.creatures(p).any(|c| self.power(c) >= 4);
                let e = if ferocious {
                    Effect::Counter(slot)
                } else {
                    Effect::CounterUnlessPays(slot, 1, 1)
                };
                self.run_effect(item, legal, e);
            }
            G5Effect::SubtypeCreaturesToBattlefield(sub) => {
                let cards: Vec<ObjId> = self.players[p]
                    .library
                    .iter()
                    .copied()
                    .filter(|&c| {
                        self.def_of(c).types.creature && self.def_of(c).subtypes.iter().any(|s| s == sub)
                    })
                    .collect();
                self.g5_begin_pick(src, p, G5PickKind::LibraryToBattlefield, cards, u8::MAX, true);
            }
            G5Effect::ReturnLegendaryPermanents => {
                let cards: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let t = self.def_of(c).types;
                        t.legendary && t.is_permanent()
                    })
                    .collect();
                for c in cards {
                    self.move_to(c, Zone::Battlefield);
                }
            }
        }
    }

    /// Starts a `G5Pick` (or finishes at once when there's nothing to pick).
    fn g5_begin_pick(
        &mut self,
        src: ObjId,
        p: PlayerId,
        kind: G5PickKind,
        cards: Vec<ObjId>,
        max: u8,
        may_stop: bool,
    ) {
        self.lppb.g5.pick = Some(G5Pick {
            kind,
            cards,
            chosen: Vec::new(),
            max,
            may_stop,
        });
        self.g5_pick_next(src, p);
    }

    fn g5_pick_next(&mut self, src: ObjId, p: PlayerId) {
        let more =
            self.lppb.g5.pick.as_ref().is_some_and(|k| {
                (k.chosen.len() as u8) < k.max && k.cards.iter().any(|c| !k.chosen.contains(c))
            });
        if more {
            self.ask(
                p,
                Decision::LpPbAsk {
                    source: src,
                    player: p,
                    why: LpPbWhy::G5Pick,
                },
            );
        } else {
            self.g5_pick_done(p);
        }
    }

    fn g5_pick_done(&mut self, p: PlayerId) {
        let Some(k) = self.lppb.g5.pick.take() else {
            return;
        };
        match k.kind {
            G5PickKind::LibraryToBattlefield => {
                for c in k.chosen {
                    if self.obj(c).zone == Zone::Library {
                        self.move_to(c, Zone::Battlefield);
                    }
                }
                self.shuffle_library(p);
            }
        }
    }

    /// `LpPbWhy::G5Pick`'s answers.
    pub(super) fn g5_legal(&self, _p: PlayerId) -> Vec<Action> {
        let Some(k) = self.lppb.g5.pick.as_ref() else {
            return vec![Action::No];
        };
        let mut v: Vec<Action> = k
            .cards
            .iter()
            .filter(|c| !k.chosen.contains(c))
            .map(|&c| Action::Pick(c))
            .collect();
        if k.may_stop || v.is_empty() {
            v.push(Action::No);
        }
        v
    }

    pub(super) fn g5_decide(&mut self, src: ObjId, p: PlayerId, a: Action) {
        match a {
            Action::Pick(c) => {
                if let Some(k) = self.lppb.g5.pick.as_mut() {
                    k.chosen.push(c);
                }
                self.g5_pick_next(src, p);
            }
            _ => self.g5_pick_done(p),
        }
    }

    /// City of Traitors: `p` played the land `c`; each other City of Traitors of theirs triggers.
    pub(super) fn g5_land_played(&mut self, p: PlayerId, c: ObjId) {
        let cities: Vec<(ObjId, usize)> = self
            .permanents(p)
            .filter(|&x| x != c && !self.lost_abilities(x))
            .filter_map(|x| self.def_of(x).lp_pb.g5_on_other_land_played.map(|n| (x, n)))
            .collect();
        for (x, n) in cities {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(x, p)
            });
        }
    }
}
