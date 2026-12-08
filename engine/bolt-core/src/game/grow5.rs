//! pool-grow round 5 (pb): the engine pieces for grow_rounds.json[4]'s cards (scripts in
//! bolt-cards/src/scripts/pg_grow_r5_pb.rs, tests in bolt-cards/tests/pg_grow_r5_pb.rs). Choices are
//! `Decision::LpPbAsk` with `LpPbWhy::G5Pick`; every hook is gated by a per-game seen bit set in
//! `Game::lppb_note_def`.

use super::*;
use crate::card::G5Hook;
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
    /// A `LpPbExt::g5_hook` of `NoncombatDamaged` was ever in this game.
    pub damage_seen: bool,
    /// A `LpPbExt::g5_hook` on spells cast was ever in this game.
    pub cast_seen: bool,
    /// Keywords may be granted here: Zurgo and Ojutai was in this game, or Kyodai's indestructible
    /// was given.
    pub kw_seen: bool,
    /// Sivitri's attack tax: (the player it protects, the turn it ends: their next one).
    pub life_tax: Vec<(PlayerId, u32)>,
    /// Kyodai: (permanent, its zcc, source, its zcc, controller) indestructible while the
    /// controller controls the source.
    pub held: Vec<(ObjId, u32, ObjId, u32, PlayerId)>,
}

/// A run of `Pick`s from `cards` (each at most once), up to `max`, with `No` to stop when
/// `may_stop`; then `kind` says what happens to the chosen cards.
#[derive(Clone, Debug)]
pub struct G5Pick {
    pub kind: G5PickKind,
    /// The ability's source and controller.
    pub src: ObjId,
    pub controller: PlayerId,
    /// The player asked now.
    pub player: PlayerId,
    pub cards: Vec<ObjId>,
    pub chosen: Vec<ObjId>,
    pub max: u8,
    pub may_stop: bool,
    /// Show and Tell: the players still to choose, in APNAP order.
    pub next: Vec<PlayerId>,
    /// Aetherspouts: the cards put on the bottom.
    pub bottom: Vec<ObjId>,
    /// Intuition: the opponent who chooses.
    pub other: PlayerId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum G5PickKind {
    /// Sarkhan's ultimates: the chosen library cards enter the battlefield together, then the
    /// library is shuffled.
    LibraryToBattlefield,
    /// Dragon Arch: the chosen card enters from your hand.
    HandToBattlefield,
    /// Zurgo and Ojutai: the chosen Dragon returns to its owner's hand.
    BounceOne,
    /// Aetherspouts: each card in `cards` in turn, its owner answers `Yes` (top) or `No` (bottom).
    TopOrBottom,
    /// Show and Tell: each player in turn may pick one card from their hand; then all enter.
    ShowAndTell,
    /// Intuition: the controller picks up to three library cards.
    IntuitionSearch,
    /// Intuition: `other` picks the one that goes to the hand.
    IntuitionGive,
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
                self.g5_begin_pick(src, p, p, G5PickKind::LibraryToBattlefield, cards, u8::MAX, true);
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
            G5Effect::LifeAttackTaxUntilYourNextTurn => {
                let until = self.next_turn_of(p);
                let turn = self.turn;
                self.lppb.g5.life_tax.retain(|e| turn < e.1);
                self.lppb.g5.life_tax.push((p, until));
            }
            G5Effect::IndestructibleWhileYouControlSource(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let (zcc, szcc) = (self.obj(id).zcc, self.obj(src).zcc);
                    self.lppb.g5.held.push((id, zcc, src, szcc, p));
                    self.lppb.g5.kw_seen = true;
                }
            }
            G5Effect::AboutPlayerLosesLife(n) => {
                if let Some(q) = item.about {
                    self.lose_life(q, n as i32);
                }
            }
            G5Effect::MajesticGenesis => {
                let x = self.commanders[p]
                    .iter()
                    .chain(self.partners[p].iter())
                    .copied()
                    .filter(|&c| {
                        let o = self.obj(c);
                        o.owner == p && matches!(o.zone, Zone::Battlefield | Zone::Command)
                    })
                    .map(|c| self.def_of(c).cost.mana_value())
                    .max()
                    .unwrap_or(0);
                let cards: Vec<ObjId> = self.players[p]
                    .library
                    .iter()
                    .rev()
                    .take(x as usize)
                    .copied()
                    .collect();
                if !cards.is_empty() {
                    self.ask(
                        p,
                        Decision::PutFromAmong {
                            cards,
                            left: u8::MAX,
                            noncreature_nonland: false,
                            max_mv: None,
                            rest_to_hand: false,
                        },
                    );
                }
            }
            G5Effect::BattleAngels(treasure) => {
                // "Then": each comparison made as it's reached (CR 608.2c).
                let q = self.damaged_player(item);
                if self.g5_most(q, |g, x| g.players[x].hand.len() as i64) {
                    self.draw(p);
                }
                if self.g5_most(q, |g, x| {
                    g.permanents(x).filter(|&c| g.types_of(c).land).count() as i64
                }) {
                    self.create_token(p, treasure);
                }
                if self.g5_most(q, |g, x| g.players[x].life as i64) {
                    self.gain_life(p, 3);
                }
            }
            G5Effect::MayPutMulticoloredCreatureFromHand => {
                let cards: Vec<ObjId> = self.players[p]
                    .hand
                    .iter()
                    .copied()
                    .filter(|&c| {
                        self.def_of(c).types.creature && self.colors_of(c).iter().filter(|&&b| b).count() >= 2
                    })
                    .collect();
                self.g5_begin_pick(src, p, p, G5PickKind::HandToBattlefield, cards, 1, true);
            }
            G5Effect::MayBounceDragonThatHit => {
                let turn = self.turn;
                let cards: Vec<ObjId> = self
                    .combat_damaged_player
                    .iter()
                    .filter(|e| e.2 == turn)
                    .filter(|e| {
                        let o = self.obj(e.0);
                        o.zcc == e.1
                            && o.zone == Zone::Battlefield
                            && o.controller == p
                            && self.has_subtype(e.0, "Dragon")
                    })
                    .map(|e| e.0)
                    .collect();
                self.g5_begin_pick(src, p, p, G5PickKind::BounceOne, cards, 1, true);
            }
            G5Effect::SourceOnTopOfLibrary => {
                let o = self.obj(src);
                if o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc) {
                    self.move_to(src, Zone::Library);
                }
            }
            G5Effect::AttackersTopOrBottom => {
                let cards = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                self.g5_begin_pick(src, p, p, G5PickKind::TopOrBottom, cards, u8::MAX, false);
            }
            G5Effect::ShowAndTell => {
                self.lppb.g5.pick = Some(G5Pick {
                    kind: G5PickKind::ShowAndTell,
                    src,
                    controller: p,
                    player: p,
                    cards: Vec::new(),
                    chosen: Vec::new(),
                    max: 1,
                    may_stop: true,
                    next: self.apnap().into_iter().collect(),
                    bottom: Vec::new(),
                    other: p,
                });
                self.g5_show_advance();
            }
            G5Effect::Intuition(slot) => {
                let other = match (item.targets.get(slot as usize), legal.get(slot as usize)) {
                    (Some(&Chosen::Player(q)), Some(true)) => q,
                    _ => self.opponents(p).next().unwrap_or(p),
                };
                let cards = self.players[p].library.clone();
                self.g5_begin_pick(src, p, p, G5PickKind::IntuitionSearch, cards, 3, true);
                if let Some(k) = self.lppb.g5.pick.as_mut() {
                    k.other = other;
                }
            }
        }
    }

    /// Starts a `G5Pick` asked of `player` (or finishes at once when there's nothing to pick).
    #[allow(clippy::too_many_arguments)]
    fn g5_begin_pick(
        &mut self,
        src: ObjId,
        controller: PlayerId,
        player: PlayerId,
        kind: G5PickKind,
        cards: Vec<ObjId>,
        max: u8,
        may_stop: bool,
    ) {
        self.lppb.g5.pick = Some(G5Pick {
            kind,
            src,
            controller,
            player,
            cards,
            chosen: Vec::new(),
            max,
            may_stop,
            next: Vec::new(),
            bottom: Vec::new(),
            other: controller,
        });
        self.g5_pick_next();
    }

    /// Aetherspouts: the next card still to be put on top or bottom.
    fn g5_tob_next(k: &G5Pick) -> Option<ObjId> {
        k.cards
            .iter()
            .copied()
            .find(|c| !k.chosen.contains(c) && !k.bottom.contains(c))
    }

    /// Show and Tell: the cards in `q`'s hand they may put onto the battlefield.
    fn g5_show_cards(&self, q: PlayerId) -> Vec<ObjId> {
        self.players[q]
            .hand
            .iter()
            .copied()
            .filter(|&c| {
                let t = self.def_of(c).types;
                t.artifact || t.creature || t.enchantment || t.land
            })
            .collect()
    }

    fn g5_ask(&mut self, player: PlayerId) {
        let src = self.lppb.g5.pick.as_ref().map_or(ObjId(0), |k| k.src);
        if let Some(k) = self.lppb.g5.pick.as_mut() {
            k.player = player;
        }
        self.ask(
            player,
            Decision::LpPbAsk {
                source: src,
                player,
                why: LpPbWhy::G5Pick,
            },
        );
    }

    /// Asks the next question of the pick in progress, or finishes it.
    fn g5_pick_next(&mut self) {
        let Some(k) = self.lppb.g5.pick.as_ref() else {
            return;
        };
        let asked = match k.kind {
            G5PickKind::TopOrBottom => Game::g5_tob_next(k).map(|c| self.obj(c).owner),
            _ => {
                let more = (k.chosen.len() as u8) < k.max && k.cards.iter().any(|c| !k.chosen.contains(c));
                more.then_some(k.player)
            }
        };
        match asked {
            Some(q) => self.g5_ask(q),
            None => self.g5_pick_done(),
        }
    }

    /// Show and Tell: on to the next player with a card they could put, else everything enters.
    fn g5_show_advance(&mut self) {
        loop {
            let next = self
                .lppb
                .g5
                .pick
                .as_mut()
                .and_then(|k| (!k.next.is_empty()).then(|| k.next.remove(0)));
            let Some(q) = next else {
                return self.g5_pick_done();
            };
            let cards = self.g5_show_cards(q);
            if cards.is_empty() {
                continue;
            }
            if let Some(k) = self.lppb.g5.pick.as_mut() {
                k.cards = cards;
            }
            return self.g5_ask(q);
        }
    }

    fn g5_pick_done(&mut self) {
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
                self.shuffle_library(k.controller);
            }
            G5PickKind::HandToBattlefield | G5PickKind::ShowAndTell => {
                for c in k.chosen {
                    if self.obj(c).zone == Zone::Hand {
                        self.move_to(c, Zone::Battlefield);
                    }
                }
            }
            G5PickKind::BounceOne => {
                for c in k.chosen {
                    if self.obj(c).zone == Zone::Battlefield {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            G5PickKind::TopOrBottom => {
                for c in k.chosen {
                    if self.obj(c).zone == Zone::Battlefield {
                        self.move_to(c, Zone::Library); // the top
                    }
                }
                for c in k.bottom {
                    if self.obj(c).zone == Zone::Battlefield {
                        self.put_on_bottom(c);
                    }
                }
            }
            G5PickKind::IntuitionSearch => {
                if k.chosen.is_empty() {
                    self.shuffle_library(k.controller);
                    return;
                }
                let other = k.other;
                self.lppb.g5.pick = Some(G5Pick {
                    kind: G5PickKind::IntuitionGive,
                    player: other,
                    cards: k.chosen,
                    chosen: Vec::new(),
                    max: 1,
                    may_stop: false,
                    ..k
                });
                self.g5_pick_next();
            }
            G5PickKind::IntuitionGive => {
                for &c in &k.cards {
                    if self.obj(c).zone == Zone::Library {
                        let to = if k.chosen.contains(&c) {
                            Zone::Hand
                        } else {
                            Zone::Graveyard
                        };
                        self.move_to(c, to);
                    }
                }
                self.shuffle_library(k.controller);
            }
        }
    }

    /// `LpPbWhy::G5Pick`'s answers.
    pub(super) fn g5_legal(&self, _p: PlayerId) -> Vec<Action> {
        let Some(k) = self.lppb.g5.pick.as_ref() else {
            return vec![Action::No];
        };
        if k.kind == G5PickKind::TopOrBottom {
            return vec![Action::Yes, Action::No]; // top, bottom
        }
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

    pub(super) fn g5_decide(&mut self, _src: ObjId, _p: PlayerId, a: Action) {
        let Some(kind) = self.lppb.g5.pick.as_ref().map(|k| k.kind) else {
            return;
        };
        match (kind, a) {
            (G5PickKind::TopOrBottom, a) => {
                if let Some(k) = self.lppb.g5.pick.as_mut() {
                    if let Some(c) = Game::g5_tob_next(k) {
                        if a == Action::Yes {
                            k.chosen.push(c);
                        } else {
                            k.bottom.push(c);
                        }
                    }
                }
                self.g5_pick_next();
            }
            (G5PickKind::ShowAndTell, a) => {
                if let (Action::Pick(c), Some(k)) = (a, self.lppb.g5.pick.as_mut()) {
                    k.chosen.push(c);
                }
                self.g5_show_advance();
            }
            (_, Action::Pick(c)) => {
                if let Some(k) = self.lppb.g5.pick.as_mut() {
                    k.chosen.push(c);
                }
                self.g5_pick_next();
            }
            _ => self.g5_pick_done(),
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

    /// Whether `q` has more of `f` than each other player still in the game (Battle Angels).
    fn g5_most(&self, q: PlayerId, f: impl Fn(&Game, PlayerId) -> i64) -> bool {
        let v = f(self, q);
        self.seats()
            .into_iter()
            .filter(|&o| o != q && !self.has_left(o))
            .all(|o| v > f(self, o))
    }

    /// Sivitri: the life the active player pays for one more attacker at the defending player (or
    /// their planeswalker): 2 for each of that player's taxes still running.
    pub(super) fn g5_life_tax(&self) -> i32 {
        if self.lppb.g5.life_tax.is_empty() || self.attacking_battle {
            return 0;
        }
        let (q, turn) = (self.defender(), self.turn);
        2 * self
            .lppb
            .g5
            .life_tax
            .iter()
            .filter(|e| e.0 == q && turn < e.1)
            .count() as i32
    }

    /// Whether `p` can pay Sivitri's life tax (CR 119.4, 119.8).
    pub(super) fn g5_life_tax_payable(&self, p: PlayerId) -> bool {
        let n = self.g5_life_tax();
        n == 0 || (!self.life_locked(p) && self.players[p].life >= n)
    }

    /// Kyodai's indestructible and Zurgo and Ojutai's hexproof (`G5State::kw_seen`).
    pub(super) fn g5_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return k;
        }
        let mut k = k;
        if self.def_of(id).lp_pb.g5_hexproof_entered_turn && o.since_turn == self.turn {
            k = k.with(Keywords::HEXPROOF);
        }
        let held = self.lppb.g5.held.iter().any(|&(x, xz, s, sz, p)| {
            let so = self.obj(s);
            x == id && xz == o.zcc && so.zone == Zone::Battlefield && so.zcc == sz && so.controller == p
        });
        if held {
            k = k.with(Keywords::INDESTRUCTIBLE);
        }
        k
    }

    /// Smaug: `id` was dealt `amount` noncombat damage (`G5State::damage_seen`).
    pub(super) fn g5_damaged(&mut self, id: ObjId, amount: i32) {
        if amount <= 0 || self.in_combat_damage || self.lost_abilities(id) {
            return;
        }
        if let Some((G5Hook::NoncombatDamaged, n)) = self.def_of(id).lp_pb.g5_hook {
            let p = self.obj(id).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                amount,
                ..Game::casting(id, p)
            });
        }
    }

    /// `p` cast `card` (mana value `mv`): Imoti, Dragonlord Kolaghan, Helga (`G5State::cast_seen`).
    pub(super) fn g5_spell_cast(&mut self, p: PlayerId, card: ObjId, mv: u32) {
        let d = self.def_of(card);
        let (creature, walker) = (d.types.creature, d.types.planeswalker);
        let hooked: Vec<(ObjId, G5Hook, usize)> = self
            .battlefield
            .iter()
            .copied()
            .filter_map(|x| self.def_of(x).lp_pb.g5_hook.map(|(h, n)| (x, h, n)))
            .filter(|&(x, _, _)| !self.lost_abilities(x))
            .collect();
        for (x, h, n) in hooked {
            let q = self.obj(x).controller;
            let fire = match h {
                G5Hook::NoncombatDamaged => false,
                G5Hook::YourSpellMvSixCascade => q == p && mv >= 6,
                G5Hook::YouCastCreatureMvFour => q == p && creature && mv >= 4,
                G5Hook::OpponentCastsGraveyardName => {
                    let name = &self.def_of(card).name;
                    q != p
                        && (creature || walker)
                        && self.players[p]
                            .graveyard
                            .iter()
                            .any(|&g| &self.def_of(g).name == name)
                }
            };
            if fire {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(card),
                    about: Some(p),
                    ..Game::casting(x, q)
                });
            }
        }
    }
}
