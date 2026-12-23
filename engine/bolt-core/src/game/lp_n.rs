//! Lane N, Phenax mill (NL 65): the pieces its cards need. Reached only by these cards' scripts
//! (`Effect::LaneLpN`, the `When::LpN*` triggers, the `Scale::LpN*` scales and the two
//! `ZonesExt::lpn_*` fields), so no other card's behaviour depends on them.
//!
//! - Mill triggers: "Whenever one or more nonland cards are milled" (Mirelurk Queen, Screeching
//!   Scorchbeast) and "Whenever a player mills one or more creature cards" (Zellix). Cards that go
//!   from a library to a graveyard are counted in `move_to` ([`Game::lpn_milled`]) and fired as
//!   triggers are next put on the stack ([`Game::lpn_flush_milled`]), one event for the cards
//!   moved since, as the engine's other "one or more cards" triggers.
//! - Half-library mills (Traumatize, Terisian Mindbreaker), Mind Grind's reveal, Mindcrank.
//! - Rad counters from a target player or each player (Mirelurk Queen, Scorchbeast), as Nuclear
//!   Fallout's (`T8State::rad`).
//! - "Whenever a creature attacks you or a planeswalker you control" (Riddlekeeper,
//!   [`Game::lpn_creature_attacks`]).
//! - Tree of Perdition's exchange of life total and toughness ([`LpNState::toughness`], read by
//!   `base_pt`).
//! - Phenax's granted ability, Uchuulon's copy, Visions of Beyond, Memory Plunder's free cast.

use super::*;
use crate::effect::LpNEffect;

/// Lane N's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpNState {
    /// Nonland cards milled (any player's) since triggers were last put on the stack.
    pub nonland_milled: u32,
    /// Players who milled creature cards since triggers were last put on the stack.
    pub creatures_milled: Seats<bool>,
    /// Set while cards move from a library to a graveyard without being milled (Mind Grind's
    /// reveal), so the mill triggers don't see them.
    pub not_milling: bool,
    /// Once-each-turn uses: (permanent, its zcc, turn, which). `which` 0: Mirelurk Queen's trigger
    /// triggered; 1: Scorchbeast's tokens were created.
    pub once: Vec<(ObjId, u32, u32, u8)>,
    /// Toughness set by Tree of Perdition's exchange (CR 701.12, layer 7b): (creature, zcc,
    /// toughness), latest last.
    pub toughness: Vec<(ObjId, u32, i32)>,
}

impl Game {
    /// `c` (not a token) went from `owner`'s library to their graveyard (`move_to`).
    pub(super) fn lpn_milled(&mut self, c: ObjId, owner: PlayerId) {
        if self.lpn.not_milling || !self.w4b14.milling {
            return; // surveil and the like only "put" it there (game/w4c_bugs14.rs)
        }
        let t = self.def_of(c).types;
        if !t.land {
            self.lpn.nonland_milled += 1;
        }
        if t.creature {
            self.lpn.creatures_milled[owner] = true;
        }
    }

    /// Whether `x` used its once-each-turn `which` this turn; if not, marks it used.
    fn lpn_once(&mut self, x: ObjId, which: u8) -> bool {
        let (zcc, turn) = (self.obj(x).zcc, self.turn);
        self.lpn.once.retain(|e| e.2 == turn);
        if self.lpn.once.contains(&(x, zcc, turn, which)) {
            return true;
        }
        self.lpn.once.push((x, zcc, turn, which));
        false
    }

    /// The mill triggers for the cards milled since triggers were last put on the stack.
    pub(super) fn lpn_flush_milled(&mut self) {
        let n = std::mem::take(&mut self.lpn.nonland_milled);
        let creatures = std::mem::take(&mut self.lpn.creatures_milled);
        if n == 0 && creatures == [false; MAX_SEATS] {
            return;
        }
        let watchers: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| !self.lost_abilities(x))
            .collect();
        for x in watchers {
            let q = self.obj(x).controller;
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (k, w) in whens.into_iter().enumerate() {
                let times = match w {
                    When::LpNNonlandCardsMilled if n > 0 => 1,
                    When::LpNNonlandCardsMilledOnceEachTurn if n > 0 => {
                        if self.lpn_once(x, 0) {
                            0
                        } else {
                            1
                        }
                    }
                    When::LpNPlayerMillsCreatureCards => creatures.iter().filter(|&&b| b).count(),
                    _ => 0,
                };
                for _ in 0..times {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(k),
                        amount: n as i32,
                        ..Game::casting(x, q)
                    });
                }
            }
        }
    }

    /// Riddlekeeper: the attacker `c` was declared; it attacks its controller's opponent or one of
    /// their planeswalkers, whose "Whenever a creature attacks you or a planeswalker you control"
    /// abilities trigger (the attacker in `extra`).
    pub(super) fn lpn_creature_attacks(&mut self, c: ObjId) {
        let q = self.defending_player(c);
        let about = (self.n_players() > 2).then(|| self.obj(c).controller); // "that player"
        let watchers: Vec<ObjId> = self.permanents(q).filter(|&x| !self.lost_abilities(x)).collect();
        for x in watchers {
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (k, w) in whens.into_iter().enumerate() {
                if w == When::LpNCreatureAttacksYou {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(k),
                        extra: Some(c),
                        about,
                        ..Game::casting(x, q)
                    });
                }
            }
        }
    }

    /// A `Scale::LpN*` count for the static ability of `src`.
    pub(super) fn lpn_scale(&self, scale: Scale, src: ObjId) -> usize {
        let so = self.obj(src);
        match scale {
            Scale::LpNCreatureCardsInAllGraveyards => self
                .players
                .iter()
                .flat_map(|pl| pl.graveyard.iter())
                .filter(|&&c| self.types_of(c).creature)
                .count(),
            Scale::LpNCardsInChosenPlayersGraveyard => {
                let q = if so.chosen_mode == Some(1) {
                    so.controller
                } else {
                    // Sewer Nemesis: the opponent chosen as it entered (more than two players,
                    // game/mp_pd.rs); two players, or none chosen yet: the next opponent.
                    self.mppd_chosen_opponent(src)
                        .unwrap_or_else(|| self.next_seat(so.controller))
                };
                self.players[q].graveyard.len()
            }
            Scale::LpNCrabsOozesHorrorsYouControl => self
                .permanents(so.controller)
                .filter(|&x| ["Crab", "Ooze", "Horror"].iter().any(|s| self.has_subtype(x, s)))
                .count(),
            _ => 0,
        }
    }

    /// The toughness Tree of Perdition's exchange set for `id`, if any (its latest).
    pub(super) fn lpn_set_toughness(&self, id: ObjId) -> Option<i32> {
        if self.lpn.toughness.is_empty() {
            return None;
        }
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return None;
        }
        self.lpn
            .toughness
            .iter()
            .rev()
            .find(|e| e.0 == id && e.1 == o.zcc)
            .map(|e| e.2)
    }

    /// `p` mills `n` cards (CR 701.13), through [`Game::mill`] (game/lp_mill.rs).
    fn lpn_mill(&mut self, p: PlayerId, n: usize) {
        self.mill(p, n);
    }

    pub(super) fn lpn_effect(&mut self, item: &StackItem, legal: &[bool], e: LpNEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpNEffect::MillHalfLibrary { who, round_up } => {
                for q in self.players_for(item, legal, who) {
                    let len = self.players[q].library.len();
                    let n = if round_up { len.div_ceil(2) } else { len / 2 };
                    self.lpn_mill(q, n);
                }
            }
            LpNEffect::OpponentsRevealUntilXLandsToGraveyard => {
                for q in self.opponents(p) {
                    let x = item.x as usize;
                    let mut revealed = Vec::new();
                    let mut lands = 0;
                    for &c in self.players[q].library.iter().rev() {
                        if lands >= x {
                            break;
                        }
                        revealed.push(c);
                        if self.types_of(c).land {
                            lands += 1;
                        }
                    }
                    self.lpn.not_milling = true;
                    for c in revealed {
                        if self.obj(c).zone == Zone::Library {
                            self.move_to(c, Zone::Graveyard);
                        }
                    }
                    self.lpn.not_milling = false;
                }
            }
            LpNEffect::OpponentMillsAmount => {
                let n = item.amount.max(0) as usize;
                self.lpn_mill(self.that_player(item), n); // Mindcrank: "that player"
            }
            LpNEffect::GetRad {
                who,
                each_player,
                n,
                trigger,
            } => {
                let players = if each_player && self.n_players() == 2 {
                    vec![0, 1]
                } else if each_player {
                    self.apnap().collect() // each player at the table
                } else {
                    self.players_for(item, legal, who)
                };
                for q in players {
                    let r = &mut self.t8.rad[q];
                    r.0 += n;
                    r.1 = Some((src, trigger));
                }
            }
            LpNEffect::CreateAmountTokensOnceEachTurn { def } => {
                if item.amount <= 0 || self.lpn_once(src, 1) {
                    return;
                }
                let n = item.amount.min(u8::MAX as i32) as u8;
                self.run_effect(
                    item,
                    legal,
                    Effect::CreateToken {
                        who: Who::You,
                        def,
                        n,
                    },
                );
            }
            LpNEffect::TargetMillsSourceToughness(slot) => {
                let t = if self.obj(src).zone == Zone::Battlefield {
                    self.toughness(src)
                } else {
                    self.obj(src).last_toughness
                };
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    self.lpn_mill(q, t.max(0) as usize);
                }
            }
            LpNEffect::ExchangeLifeWithSourceToughness(slot) => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                // CR 701.12a: no exchange if either part can't happen (the creature is gone, or the
                // life total can't change).
                if self.obj(src).zone != Zone::Battlefield || self.life_locked(q) {
                    return;
                }
                let toughness = self.toughness(src);
                let life = self.players[q].life;
                // It's another object now (CR 400.7), or the exchange would give life to a player who
                // can't gain any (CR 119.7; game/w4c_bugs14.rs).
                if !self.still_same_source(item) || (toughness > life && self.w4c_bugs14_cant_gain_life(q)) {
                    return;
                }
                if toughness > life {
                    self.gain_life(q, toughness - life);
                } else if toughness < life {
                    self.lose_life(q, life - toughness);
                }
                let zcc = self.obj(src).zcc;
                self.lpn.toughness.retain(|e| e.0 != src || e.1 == zcc);
                self.lpn.toughness.push((src, zcc, life));
            }
            LpNEffect::ExileSlotThenCopySource(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Graveyard {
                    return;
                }
                self.move_to(c, Zone::Exile);
                if self.obj(c).zone == Zone::Exile {
                    let copy = Effect::CopyToken {
                        slot: None,
                        haste_and_sacrifice: false,
                        extra_subtype: None,
                    };
                    self.run_effect(item, legal, copy);
                }
            }
            LpNEffect::DrawOneOrThreeIfAGraveyardHasTwenty => {
                let n = if self.players.iter().any(|pl| pl.graveyard.len() >= 20) {
                    3
                } else {
                    1
                };
                self.run_effect(item, legal, Effect::Draw { who: Who::You, n });
            }
            LpNEffect::CastSlotFree(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone == Zone::Graveyard {
                    // A one-card free-cast window that reaches graveyards (`free_casts_one`);
                    // "you may": pass to decline.
                    self.obj_mut(c).cast_free = true;
                    self.free_casts.push(c);
                    self.free_casts_one = true;
                    self.free_caster = p;
                }
            }
        }
    }
}
