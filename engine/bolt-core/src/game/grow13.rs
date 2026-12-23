//! pool-grow round 13 (pf): the engine pieces for grow_rounds.json[12]'s cards (scripts in
//! bolt-cards/src/scripts/pg_grow_r13_pb.rs, tests in bolt-cards/tests/pg_grow_r13_pb.rs). Choices
//! are `Decision::LpPbAsk` with `LpPbWhy::G13Pick`; every hook is gated by a per-game seen bit set
//! in `Game::lppb_note_def` (`g13_note`), so games without these cards run exactly as before.

use super::*;
use crate::card::G13Hook;
use crate::effect::G13Effect;
use crate::game::LpPbWhy;

/// `Action::Activate(land, G13_LAND_CC)`: Emrakul, the Exigent Doom's granted "{T}: Add {C}{C}"
/// (a mana ability, CR 605.1a).
pub const G13_LAND_CC: usize = 210;

/// Round 13's state, in [`LpPbState`].
#[derive(Clone, Debug, Default)]
pub struct G13State {
    /// A `G13Hook::PlayerCastsCreature` (Bloodbond March) was in this game.
    pub cast_seen: bool,
    /// Dollmaker's Shop, Doran or Persistent Marshstalker was in this game (attackers declared).
    pub attack_seen: bool,
    /// Doran was in this game (blockers declared).
    pub block_seen: bool,
    /// Karumonix was in this game.
    pub toxic_seen: bool,
    /// Doran's discount was in this game.
    pub doran_seen: bool,
    /// Mirror Box was in this game.
    pub mirror_seen: bool,
    /// Porcelain Gallery was in this game.
    pub gallery_seen: bool,
    /// Realmwalker was in this game.
    pub top_seen: bool,
    /// Rat King, Pale Piper was in this game.
    pub leave_seen: bool,
    /// Echoing Deeps was in this game.
    pub copy_seen: bool,
    /// Excavation was in this game.
    pub any_seen: bool,
    /// Talon Gates of Madara was in this game.
    pub hand_seen: bool,
    /// Rat King, Verminister was in this game (gates `left_under`).
    pub disappear_seen: bool,
    /// Minn was in this game.
    pub minn_seen: bool,
    /// Each player's last turn a permanent left the battlefield under their control.
    pub left_under: [u32; MAX_SEATS],
    /// Hall of Echoes: (player, turn) the "legend rule" doesn't apply to their permanents.
    pub no_legend: Vec<(PlayerId, u32)>,
    /// Emrakul: (land, its zcc, the exiled card, its zcc): the land has "{T}: Add {C}{C}" while the
    /// card stays in exile.
    pub emrakul: Vec<(ObjId, u32, ObjId, u32)>,
    /// The choice in progress (`LpPbWhy::G13Pick`).
    pub pick: Option<G13Pick>,
}

/// What a round-13 pick is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum G13PickKind {
    /// Ashcoat, Pair o' Dice Lost: graveyard cards to your hand.
    GraveyardToHand,
    /// Karumonix: revealed Rat cards to your hand; `rest` to the bottom in a random order.
    LibraryToHandRestBottom,
    /// Remembrance: a library card to your hand, then shuffle.
    LibraryToHand,
    /// Doubling Chant: library cards onto the battlefield (one per creature of that name you
    /// control), then shuffle.
    LibraryToBattlefield,
    /// Minn: a permanent card from your hand onto the battlefield.
    HandToBattlefield,
    /// Spelunking: a land card from your hand onto the battlefield (a Cave gains 4 life).
    SpelunkingLand,
    /// Recruit: the card to discard (a nonland one makes the token).
    RecruitDiscard,
    /// Kindred Dominance: `Mode(i)` of `options`, the creature type that lives.
    ChooseType,
    /// Plague of Vermin: `Mode(i)`, how much life `player` pays this time around.
    PayLife,
    /// Empower Jace: the Jace token you control that gets the loyalty counters.
    JaceToken,
}

/// A run of `Pick`s from `cards` (each at most once), up to `max`, with `No` to stop when
/// `may_stop`; or one `Mode(i)` answer for `ChooseType` and `PayLife`.
#[derive(Clone, Debug)]
pub struct G13Pick {
    pub kind: G13PickKind,
    pub src: ObjId,
    pub controller: PlayerId,
    /// The player asked now.
    pub player: PlayerId,
    pub cards: Vec<ObjId>,
    pub chosen: Vec<ObjId>,
    pub max: u8,
    pub may_stop: bool,
    /// Karumonix: the looked-at cards not on offer.
    pub rest: Vec<ObjId>,
    /// Kindred Dominance: the creature types offered.
    pub options: Vec<String>,
    /// Pair o' Dice Lost: the total mana value allowed (X).
    pub budget: u32,
    /// Doubling Chant: how many cards of each name may still be found.
    pub quota: Vec<(String, u8)>,
    /// Recruit, Plague of Vermin: the token to create.
    pub token: usize,
    /// Plague of Vermin: the life each player paid in all, whether anyone paid this time around,
    /// and the seats still to answer this time around.
    pub paid: Vec<i32>,
    pub any_paid: bool,
    pub next: Vec<PlayerId>,
    /// Empower Jace: the loyalty counters to put.
    pub n: u8,
}

impl G13Pick {
    fn new(
        kind: G13PickKind,
        src: ObjId,
        p: PlayerId,
        cards: Vec<ObjId>,
        max: u8,
        may_stop: bool,
    ) -> G13Pick {
        G13Pick {
            kind,
            src,
            controller: p,
            player: p,
            cards,
            chosen: Vec::new(),
            max,
            may_stop,
            rest: Vec::new(),
            options: Vec::new(),
            budget: 0,
            quota: Vec::new(),
            token: 0,
            paid: Vec::new(),
            any_paid: false,
            next: Vec::new(),
            n: 0,
        }
    }
}

/// Sets round 13's seen bits for a card in the game (`Game::lppb_note_def`).
pub(super) fn g13_note(st: &mut G13State, f: &CardDef) {
    let x = &f.lp_pb;
    match x.g13_hook {
        Some((G13Hook::PlayerCastsCreature, _)) => st.cast_seen = true,
        Some((G13Hook::CreatureYouControlAttacksOrBlocks, _)) => {
            st.attack_seen = true;
            st.block_seen = true;
        }
        Some(_) => st.attack_seen = true,
        None => {}
    }
    st.toxic_seen |= x.g13_other_rats_toxic;
    st.doran_seen |= x.g13_doran_discount;
    st.mirror_seen |= x.g13_mirror_box;
    st.gallery_seen |= x.g13_gallery;
    st.top_seen |= x.g13_top_chosen_type;
    st.leave_seen |= x.g13_leaves_nontoken_only;
    st.copy_seen |= x.g13_copy_graveyard_land;
    st.any_seen |= x.g13_any_player_activates;
    st.hand_seen |= x.g13_from_hand.is_some();
    st.disappear_seen |= x.g13_disappear;
    st.minn_seen |= x.g13_minn;
}

impl Game {
    fn g13_ask(&mut self) {
        let Some(k) = self.lppb.g13.pick.as_ref() else {
            return;
        };
        let (src, player) = (k.src, k.player);
        self.ask(
            player,
            Decision::LpPbAsk {
                source: src,
                player,
                why: LpPbWhy::G13Pick,
            },
        );
    }

    /// Starts `k`: asks its first question, or finishes at once when there's nothing to choose.
    fn g13_start(&mut self, k: G13Pick) {
        self.lppb.g13.pick = Some(k);
        self.g13_pick_next();
    }

    /// The cards of the pick in progress that may be picked now.
    fn g13_offer(&self, k: &G13Pick) -> Vec<ObjId> {
        let spent: u32 = k.chosen.iter().map(|&c| self.def_of(c).cost.mana_value()).sum();
        k.cards
            .iter()
            .copied()
            .filter(|c| !k.chosen.contains(c))
            .filter(|&c| match k.kind {
                G13PickKind::GraveyardToHand if k.budget > 0 => {
                    spent + self.def_of(c).cost.mana_value() <= k.budget
                }
                G13PickKind::LibraryToBattlefield => {
                    let name = &self.def_of(c).name;
                    k.quota.iter().any(|(n, q)| n == name && *q > 0)
                }
                _ => true,
            })
            .collect()
    }

    fn g13_pick_next(&mut self) {
        let Some(k) = self.lppb.g13.pick.as_ref() else {
            return;
        };
        let more = match k.kind {
            G13PickKind::ChooseType | G13PickKind::PayLife => true,
            // "You may search" is asked even with nothing to find (game/w4c_bugs5.rs).
            G13PickKind::LibraryToHand | G13PickKind::LibraryToBattlefield
                if k.chosen.is_empty() && self.w4b5_may_search(k.player) =>
            {
                true
            }
            _ => (k.chosen.len() as u8) < k.max && !self.g13_offer(k).is_empty(),
        };
        if more {
            self.g13_ask();
        } else {
            self.g13_pick_done();
        }
    }

    /// `LpPbWhy::G13Pick`'s answers.
    pub(super) fn g13_legal(&self) -> Vec<Action> {
        let Some(k) = self.lppb.g13.pick.as_ref() else {
            return vec![Action::No];
        };
        match k.kind {
            G13PickKind::ChooseType => {
                return (0..k.options.len().min(256))
                    .map(|i| Action::Mode(i as u8))
                    .collect();
            }
            G13PickKind::PayLife => {
                // Any amount up to their life total, ten at a time at most: the auction repeats
                // until no one pays, so every total can be reached.
                let life = self.players[k.player].life.clamp(0, 10);
                return (0..=life).map(|i| Action::Mode(i as u8)).collect();
            }
            _ => {}
        }
        let mut v: Vec<Action> = self.g13_offer(k).into_iter().map(Action::Pick).collect();
        if k.may_stop || v.is_empty() {
            v.push(Action::No);
        }
        v
    }

    pub(super) fn g13_decide(&mut self, a: Action) {
        let Some(kind) = self.lppb.g13.pick.as_ref().map(|k| k.kind) else {
            return;
        };
        match (kind, a) {
            (G13PickKind::ChooseType, Action::Mode(i)) => {
                if let Some(k) = self.lppb.g13.pick.as_mut() {
                    let t = k.options.get(i as usize).cloned().unwrap_or_default();
                    k.options = vec![t];
                }
                self.g13_pick_done();
            }
            (G13PickKind::PayLife, Action::Mode(i)) => {
                let Some(q) = self.lppb.g13.pick.as_ref().map(|k| k.player) else {
                    return;
                };
                let n = (i as i32).min(self.players[q].life.max(0));
                if n > 0 {
                    self.pay_life(q, n);
                }
                if let Some(k) = self.lppb.g13.pick.as_mut() {
                    k.paid[q] += n;
                    k.any_paid |= n > 0;
                }
                self.g13_plague_next();
            }
            (_, Action::Pick(c)) => {
                if let Some(k) = self.lppb.g13.pick.as_mut() {
                    k.chosen.push(c);
                    if k.kind == G13PickKind::LibraryToBattlefield {
                        let name = self.defs[self.objects[c.0 as usize].def].name.clone();
                        if let Some(e) = k.quota.iter_mut().find(|e| e.0 == name) {
                            e.1 -= 1;
                        }
                    }
                }
                self.g13_pick_next();
            }
            _ => self.g13_pick_done(),
        }
    }

    /// Plague of Vermin: the next seat in turn order asked this time around, or another time
    /// around if anyone paid, else the tokens.
    fn g13_plague_next(&mut self) {
        loop {
            let Some(k) = self.lppb.g13.pick.as_mut() else {
                return;
            };
            if k.next.is_empty() {
                if !k.any_paid {
                    return self.g13_pick_done();
                }
                k.any_paid = false;
                let start = k.controller;
                let order = self.g13_turn_order_from(start);
                if let Some(k) = self.lppb.g13.pick.as_mut() {
                    k.next = order;
                }
                continue;
            }
            let q = k.next.remove(0);
            if self.has_left(q) || self.players[q].life <= 0 {
                continue;
            }
            if let Some(k) = self.lppb.g13.pick.as_mut() {
                k.player = q;
            }
            return self.g13_ask();
        }
    }

    /// The seats still in the game in turn order, starting with `p`.
    fn g13_turn_order_from(&self, p: PlayerId) -> Vec<PlayerId> {
        let mut v = vec![p];
        let mut q = self.next_seat(p);
        while q != p && v.len() < MAX_SEATS {
            v.push(q);
            q = self.next_seat(q);
        }
        v.retain(|&q| !self.has_left(q));
        v
    }

    fn g13_pick_done(&mut self) {
        let Some(k) = self.lppb.g13.pick.take() else {
            return;
        };
        let p = k.controller;
        match k.kind {
            G13PickKind::GraveyardToHand => {
                for c in k.chosen {
                    if self.obj(c).zone == Zone::Graveyard {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            G13PickKind::LibraryToHandRestBottom => {
                for &c in &k.chosen {
                    if self.obj(c).zone == Zone::Library {
                        self.move_to(c, Zone::Hand);
                    }
                }
                let rest: Vec<ObjId> = k
                    .cards
                    .iter()
                    .chain(k.rest.iter())
                    .copied()
                    .filter(|c| !k.chosen.contains(c) && self.obj(*c).zone == Zone::Library)
                    .collect();
                self.put_among_rest(p, rest, false);
            }
            G13PickKind::LibraryToHand => {
                for c in k.chosen {
                    if self.obj(c).zone == Zone::Library {
                        self.move_to(c, Zone::Hand);
                    }
                }
                self.w4b5_search_finished(p);
                self.shuffle_library(p);
            }
            G13PickKind::LibraryToBattlefield => {
                for c in k.chosen {
                    if self.obj(c).zone == Zone::Library {
                        self.move_to(c, Zone::Battlefield);
                    }
                }
                self.w4b5_search_finished(p);
                self.shuffle_library(p);
            }
            G13PickKind::HandToBattlefield => {
                for c in k.chosen {
                    if self.obj(c).zone == Zone::Hand {
                        self.move_to(c, Zone::Battlefield);
                    }
                }
            }
            G13PickKind::SpelunkingLand => {
                for c in k.chosen {
                    if self.obj(c).zone == Zone::Hand {
                        self.move_to(c, Zone::Battlefield);
                        if self.obj(c).zone == Zone::Battlefield && self.has_subtype(c, "Cave") {
                            self.gain_life(p, 4);
                        }
                    }
                }
            }
            G13PickKind::RecruitDiscard => {
                if let Some(&c) = k.chosen.first() {
                    if self.obj(c).zone == Zone::Hand {
                        let nonland = !self.def_of(c).types.land;
                        self.move_to(c, Zone::Graveyard); // discarded, as connive's
                        if nonland {
                            self.create_token(p, k.token);
                        }
                    }
                }
            }
            G13PickKind::ChooseType => {
                let t = k.options.first().cloned().unwrap_or_default();
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature && (t.is_empty() || !self.has_subtype(x, &t)))
                    .collect();
                for x in doomed {
                    self.destroy(x);
                }
            }
            G13PickKind::PayLife => {
                for q in self.g13_turn_order_from(p) {
                    for _ in 0..k.paid[q].max(0) {
                        if self.is_over() {
                            break;
                        }
                        self.create_token(q, k.token);
                    }
                }
            }
            G13PickKind::JaceToken => {
                if let Some(&j) = k.chosen.first() {
                    if self.obj(j).zone == Zone::Battlefield {
                        self.obj_mut(j).loyalty += k.n as i32;
                    }
                }
            }
        }
    }

    pub(super) fn g13_effect(&mut self, item: &StackItem, legal: &[bool], e: G13Effect) {
        let p = item.controller;
        let src = item.source;
        match e {
            G13Effect::PumpOthersPerSubtype(sub) => {
                let x = self.permanents(p).filter(|&c| self.has_subtype(c, sub)).count() as i32;
                let others: Vec<ObjId> = self
                    .creatures(p)
                    .filter(|&c| c != src && self.has_subtype(c, sub))
                    .collect();
                for c in others {
                    self.g13_pump(item, c, x, x);
                }
            }
            G13Effect::ReturnSubtypeCreaturesUpTo(sub, n) => {
                let cards: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| self.def_of(c).types.creature && self.has_subtype(c, sub))
                    .collect();
                self.g13_start(G13Pick::new(G13PickKind::GraveyardToHand, src, p, cards, n, true));
            }
            G13Effect::TokensPerOpponent(def) => {
                let n = self
                    .opponents(p)
                    .into_iter()
                    .filter(|&q| !self.has_left(q))
                    .count();
                for _ in 0..n {
                    self.create_token(p, def);
                }
            }
            G13Effect::KindCountersSelfX => {
                if self.obj(src).zone == Zone::Battlefield {
                    self.obj_mut(src).kind_counters += item.x as i32;
                }
            }
            G13Effect::DestroyMvEqualCounters => {
                // Sacrificed as the cost: its charge counters as it last existed (kept on the card
                // until it enters the battlefield again).
                let n = self.obj(src).kind_counters.max(0) as u32;
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| !self.types_of(x).land && self.def_of(x).cost.mana_value() == n)
                    .collect();
                for x in doomed {
                    self.destroy(x);
                }
            }
            G13Effect::ReturnSpellNameFromGraveyards => {
                let Some(spell) = item.extra else { return };
                let name = self.def_of(spell).name.clone();
                for q in self.g13_turn_order_from(self.active) {
                    let cards: Vec<ObjId> = self.players[q]
                        .graveyard
                        .iter()
                        .copied()
                        .filter(|&c| self.def_of(c).name == name)
                        .collect();
                    for c in cards {
                        self.move_to_under(c, q);
                    }
                }
            }
            G13Effect::PumpDifference => {
                let Some(c) = item.extra else { return };
                if self.obj(c).zone == Zone::Battlefield {
                    let x = (self.power(c) - self.toughness(c)).abs();
                    self.g13_pump(item, c, x, x);
                }
            }
            G13Effect::DoublingChant => {
                let mut quota: Vec<(String, u8)> = Vec::new();
                for c in self.creatures(p).collect::<Vec<_>>() {
                    let name = self.def_of(c).name.clone();
                    match quota.iter_mut().find(|e| e.0 == name) {
                        Some(e) => e.1 = e.1.saturating_add(1),
                        None => quota.push((name, 1)),
                    }
                }
                let cards: Vec<ObjId> = self.players[p]
                    .library
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let d = self.def_of(c);
                        d.types.creature && quota.iter().any(|e| e.0 == d.name)
                    })
                    .collect();
                let mut k = G13Pick::new(G13PickKind::LibraryToBattlefield, src, p, cards, u8::MAX, true);
                k.quota = quota;
                self.g13_start(k);
            }
            G13Effect::ReturnSameNameToHand(slot) | G13Effect::ReturnSameNameTapped(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Graveyard {
                    return;
                }
                let name = self.def_of(c).name.clone();
                let cards: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&x| self.def_of(x).name == name)
                    .collect();
                let tapped = matches!(e, G13Effect::ReturnSameNameTapped(_));
                for x in cards {
                    if tapped {
                        self.move_to_under(x, p);
                        if self.obj(x).zone == Zone::Battlefield {
                            self.obj_mut(x).tapped = true;
                        }
                    } else {
                        self.move_to(x, Zone::Hand);
                    }
                }
            }
            G13Effect::SearchBasicTappedIfLandsAtMost(n) => {
                let lands = self.permanents(p).filter(|&x| self.types_of(x).land).count();
                if lands <= n as usize {
                    let search = Effect::Search {
                        what: crate::effect::SearchFor::BasicLand,
                        to: crate::effect::SearchTo::Battlefield { tapped: true },
                        n: 1,
                        kicked_n: None,
                    };
                    self.run_effect(item, legal, search);
                }
            }
            G13Effect::EmpowerJace { n, def } => {
                let jaces: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&x| {
                        self.is_token(x) && self.types_of(x).planeswalker && self.has_subtype(x, "Jace")
                    })
                    .collect();
                match jaces.len() {
                    0 => {
                        self.create_token(p, def);
                        let made = self.last_created.clone();
                        for j in made {
                            if self.obj(j).zone == Zone::Battlefield {
                                self.obj_mut(j).loyalty += n as i32;
                            }
                        }
                    }
                    1 => self.obj_mut(jaces[0]).loyalty += n as i32,
                    _ => {
                        let mut k = G13Pick::new(G13PickKind::JaceToken, src, p, jaces, 1, false);
                        k.n = n;
                        self.g13_start(k);
                    }
                }
            }
            G13Effect::ReanimateArtifactsCreaturesMvX => {
                let x = item.x as u32;
                let cards: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let d = self.def_of(c);
                        (d.types.artifact || d.types.creature) && d.cost.mana_value() == x
                    })
                    .collect();
                for c in cards {
                    self.move_to_under(c, p);
                }
            }
            G13Effect::Recruit(def) => {
                self.draw(p);
                let hand = self.players[p].hand.clone();
                let mut k = G13Pick::new(G13PickKind::RecruitDiscard, src, p, hand, 1, false);
                k.token = def;
                self.g13_start(k);
            }
            G13Effect::NoLegendRuleThisTurn => {
                let turn = self.turn;
                self.lppb.g13.no_legend.retain(|e| e.1 == turn);
                self.lppb.g13.no_legend.push((p, turn));
            }
            G13Effect::LoseLifeDifference { creature, player } => {
                let Some(c) = Game::slot_object(item, legal, creature) else {
                    return;
                };
                let Some(&Chosen::Player(q)) = item.targets.get(player as usize) else {
                    return;
                };
                if !legal.get(player as usize).copied().unwrap_or(false) {
                    return;
                }
                // As it last existed if it left (CR 608.2h).
                let (pw, t) = if self.obj(c).zone == Zone::Battlefield {
                    (self.power(c), self.toughness(c))
                } else {
                    (self.obj(c).last_power, self.obj(c).last_toughness)
                };
                let x = (pw - t).abs();
                if x > 0 && !self.has_left(q) {
                    self.lose_life(q, x);
                }
            }
            G13Effect::KarumonixLook => {
                let lib = &self.players[p].library;
                let top: Vec<ObjId> = lib.iter().rev().take(5).copied().collect();
                let (rats, rest): (Vec<ObjId>, Vec<ObjId>) =
                    top.into_iter().partition(|&c| self.has_subtype(c, "Rat"));
                let mut k = G13Pick::new(G13PickKind::LibraryToHandRestBottom, src, p, rats, 5, true);
                k.rest = rest;
                self.g13_start(k);
            }
            G13Effect::KindredDominance => {
                // Every creature type a creature on the battlefield has, then "" for a type none of
                // them has (any other type destroys exactly the same creatures).
                let mut options: Vec<String> = Vec::new();
                for &x in &self.battlefield {
                    if !self.types_of(x).creature {
                        continue;
                    }
                    for s in self.def_of(x).subtypes.iter().chain(
                        self.obj(x)
                            .extra_subtypes
                            .iter()
                            .map(|s| s.to_string())
                            .collect::<Vec<_>>()
                            .iter(),
                    ) {
                        if !options.contains(s) {
                            options.push(s.clone());
                        }
                    }
                }
                options.sort();
                options.truncate(255);
                options.push(String::new());
                let mut k = G13Pick::new(G13PickKind::ChooseType, src, p, Vec::new(), 1, false);
                k.options = options;
                self.g13_start(k);
            }
            G13Effect::PermanentFromHandMvAtMostAmount => {
                let x = item.amount.max(0) as u32;
                let cards: Vec<ObjId> = self.players[p]
                    .hand
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let d = self.def_of(c);
                        d.types.is_permanent() && d.cost.mana_value() <= x
                    })
                    .collect();
                self.g13_start(G13Pick::new(
                    G13PickKind::HandToBattlefield,
                    src,
                    p,
                    cards,
                    1,
                    true,
                ));
            }
            G13Effect::PairODice => {
                let x = self.roll_die(6) + self.roll_die(6);
                if self.obj(src).zone == Zone::Stack {
                    self.move_to(src, Zone::Exile); // "Exile Pair o' Dice Lost."
                }
                let cards: Vec<ObjId> = self.players[p].graveyard.clone();
                let mut k = G13Pick::new(G13PickKind::GraveyardToHand, src, p, cards, u8::MAX, true);
                k.budget = x;
                self.g13_start(k);
            }
            G13Effect::ReturnSelfAttacking => {
                if self.obj(src).zone != Zone::Graveyard || !self.still_same_source(item) {
                    return;
                }
                self.move_to_under(src, p);
                if self.obj(src).zone == Zone::Battlefield {
                    self.obj_mut(src).tapped = true;
                    self.g13_add_attacker(src, p);
                }
            }
            G13Effect::PlagueOfVermin(def) => {
                let mut k = G13Pick::new(G13PickKind::PayLife, src, p, Vec::new(), 0, false);
                k.token = def;
                k.paid = vec![0; MAX_SEATS];
                k.any_paid = true; // a first time around
                self.lppb.g13.pick = Some(k);
                self.g13_plague_next();
            }
            G13Effect::SearchSameNameAsExtra => {
                let c = Game::slot_object(item, legal, 0).or(item.extra);
                let Some(c) = c else { return };
                let name = self.def_of(c).name.clone();
                let cards: Vec<ObjId> = self.players[p]
                    .library
                    .iter()
                    .copied()
                    .filter(|&x| self.def_of(x).name == name)
                    .collect();
                // "you may search": finding nothing is always allowed (CR 701.19b).
                self.g13_start(G13Pick::new(G13PickKind::LibraryToHand, src, p, cards, 1, true));
                if self.lppb.g13.pick.is_none() {
                    // Nothing to find: the library is still searched and shuffled.
                }
            }
            G13Effect::SpelunkingLand => {
                let lands: Vec<ObjId> = self.players[p]
                    .hand
                    .iter()
                    .copied()
                    .filter(|&c| self.def_of(c).types.land)
                    .collect();
                self.g13_start(G13Pick::new(G13PickKind::SpelunkingLand, src, p, lands, 1, true));
            }
            G13Effect::CountersPerCardInHand => {
                let x = self.players[p].hand.len() as i32;
                if x > 0 {
                    for c in self.creatures(p).collect::<Vec<_>>() {
                        self.add_counters(c, x);
                    }
                }
            }
            G13Effect::EmrakulGrant(slot) => {
                let Some(land) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(src).zone != Zone::Exile || self.obj(land).zone != Zone::Battlefield {
                    return;
                }
                let (lz, cz) = (self.obj(land).zcc, self.obj(src).zcc);
                self.lppb.g13.emrakul.push((land, lz, src, cz));
            }
            G13Effect::PutSelfFromHand => {
                if self.obj(src).zone == Zone::Hand {
                    self.move_to_under(src, p);
                }
            }
            G13Effect::Disappear(def) => {
                // The intervening "if" (CR 603.4), checked as it resolves.
                if self.lppb.g13.left_under[p] == self.turn && self.turn > 0 {
                    self.create_token(p, def);
                    if self.obj(src).zone == Zone::Battlefield {
                        self.add_counters(src, 1);
                    }
                }
            }
            G13Effect::AddBlackForCreatures => {
                let mut black = [false; 5];
                black[crate::Color::Black as usize] = true;
                self.add_restricted_mana(
                    p,
                    crate::effect::RestrictedManaUse::G13BlackCreatureSpell,
                    black,
                    1,
                );
            }
        }
    }

    /// +`power`/+`toughness` until end of turn on `c`.
    fn g13_pump(&mut self, item: &StackItem, c: ObjId, power: i32, toughness: i32) {
        let it = StackItem {
            targets: vec![Chosen::Object(c, self.obj(c).zcc)],
            ..item.clone()
        };
        self.run_effect(
            &it,
            &[true],
            Effect::Pump {
                slot: 0,
                power,
                toughness,
            },
        );
    }

    /// Persistent Marshstalker: `c` joins combat attacking, the player its controller chooses among
    /// those attacked (the first one with two players). CR 508.4.
    fn g13_add_attacker(&mut self, c: ObjId, p: PlayerId) {
        let Some(combat) = self.combat.as_ref() else {
            return;
        };
        let target = combat.attacked.first().map(|e| e.1).unwrap_or_else(|| {
            self.opponents(p)
                .into_iter()
                .find(|&q| !self.has_left(q))
                .unwrap_or(p)
        });
        if let Some(combat) = self.combat.as_mut() {
            combat.attackers.push(c);
            if !combat.attacked.is_empty() {
                combat.attacked.push((c, target));
            }
        }
    }

    // ---- hooks ----

    /// Bloodbond March: `p` cast the creature spell `card`.
    pub(super) fn g13_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        if !self.types_of(card).creature {
            return;
        }
        let hooked: Vec<(ObjId, usize)> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| match self.def_of(x).lp_pb.g13_hook {
                Some((G13Hook::PlayerCastsCreature, n)) => Some((x, n)),
                _ => None,
            })
            .collect();
        for (x, n) in hooked {
            let q = self.obj(x).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(card),
                about: Some(p),
                ..Game::casting(x, q)
            });
        }
    }

    /// Attackers declared: Dollmaker's Shop, Doran, Persistent Marshstalker.
    pub(super) fn g13_attacks_declared(&mut self) {
        let a = self.active;
        let (attackers, attacked, at_pw) = self
            .combat
            .as_ref()
            .map_or((Vec::new(), Vec::new(), Vec::new()), |c| {
                (c.attackers.clone(), c.attacked.clone(), c.at_planeswalker.clone())
            });
        let hooks: Vec<(ObjId, G13Hook, usize)> = self
            .permanents(a)
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| self.def_of(x).lp_pb.g13_hook.map(|(h, n)| (x, h, n)))
            .collect();
        for (x, h, n) in hooks {
            match h {
                G13Hook::NonToyAttackPlayer => {
                    if !self.door_applies(x, 0) {
                        continue; // a Room's left door, locked (CR 709.5)
                    }
                    let nontoy: Vec<ObjId> = attackers
                        .iter()
                        .copied()
                        .filter(|&c| !self.has_subtype(c, "Toy") && !at_pw.iter().any(|e| e.0 == c))
                        .collect();
                    let mut players: Vec<PlayerId> = Vec::new();
                    for &c in &nontoy {
                        let q = attacked.iter().find(|e| e.0 == c).map_or(usize::MAX, |e| e.1);
                        if !players.contains(&q) {
                            players.push(q);
                        }
                    }
                    for _ in players {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            ..Game::casting(x, a)
                        });
                    }
                }
                G13Hook::CreatureYouControlAttacksOrBlocks => {
                    for &c in &attackers {
                        if self.obj(c).controller == a {
                            self.triggered.push(StackItem {
                                kind: StackKind::Trigger(n),
                                extra: Some(c),
                                ..Game::casting(x, a)
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        // Persistent Marshstalker, from your graveyard: "Whenever you attack with one or more Rats".
        if attackers.iter().any(|&c| self.has_subtype(c, "Rat")) {
            let cards: Vec<(ObjId, usize)> = self.players[a]
                .graveyard
                .iter()
                .copied()
                .filter_map(|c| match self.def_of(c).lp_pb.g13_hook {
                    Some((G13Hook::RatsAttackFromGraveyard, n)) => Some((c, n)),
                    _ => None,
                })
                .collect();
            for (c, n) in cards {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(c, a)
                });
            }
        }
    }

    /// Blockers declared: Doran ("Whenever a creature you control ... blocks").
    pub(super) fn g13_blocks(&mut self, b: ObjId) {
        let q = self.obj(b).controller;
        let dorans: Vec<(ObjId, usize)> = self
            .permanents(q)
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| match self.def_of(x).lp_pb.g13_hook {
                Some((G13Hook::CreatureYouControlAttacksOrBlocks, n)) => Some((x, n)),
                _ => None,
            })
            .collect();
        for (x, n) in dorans {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(b),
                ..Game::casting(x, q)
            });
        }
    }

    /// Karumonix: toxic `id` gets from other Rats' lords ("Other Rats you control have toxic 1").
    pub(super) fn g13_toxic(&self, id: ObjId) -> u8 {
        if !self.lppb.g13.toxic_seen || !self.has_subtype(id, "Rat") {
            return 0;
        }
        let p = self.obj(id).controller;
        self.permanents(p)
            .filter(|&x| x != id && self.def_of(x).lp_pb.g13_other_rats_toxic && !self.lost_abilities(x))
            .count()
            .min(255) as u8
    }

    /// Mirror Box: its +1/+1s on `id` (both the same number).
    pub(super) fn g13_pt_bonus(&self, id: ObjId) -> i32 {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield || !self.types_of(id).creature {
            return 0;
        }
        let boxes = self
            .permanents(o.controller)
            .filter(|&x| self.def_of(x).lp_pb.g13_mirror_box && !self.lost_abilities(x))
            .count() as i32;
        if boxes == 0 {
            return 0;
        }
        let mut per = 0;
        if self.types_of(id).legendary {
            per += 1;
        }
        if !self.is_token(id) {
            let name = &self.def_of(id).name;
            per += self
                .creatures(o.controller)
                .filter(|&x| x != id && &self.def_of(x).name == name)
                .count() as i32;
        }
        per * boxes
    }

    /// Porcelain Gallery: `id`'s base power and toughness, if an unlocked Gallery of its controller
    /// sets them (CR 613.4b).
    pub(super) fn g13_gallery_pt(&self, id: ObjId) -> Option<(i32, i32)> {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return None;
        }
        let p = o.controller;
        let on = self
            .permanents(p)
            .any(|x| self.def_of(x).lp_pb.g13_gallery && !self.lost_abilities(x) && self.door_applies(x, 1));
        if !on {
            return None;
        }
        // Counting creatures doesn't read power or toughness, so there's no loop.
        let n = self
            .permanents(p)
            .filter(|&x| self.def_of(x).types.creature || self.obj(x).animated.is_some())
            .count() as i32;
        Some((n, n))
    }

    /// Realmwalker: `p` may cast the creature card `c` on top of their library.
    pub(super) fn g13_top_ok(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        d.types.creature
            && self.permanents(p).any(|x| {
                self.def_of(x).lp_pb.g13_top_chosen_type
                    && !self.lost_abilities(x)
                    && self
                        .obj(x)
                        .chosen_type
                        .as_deref()
                        .is_some_and(|t| self.has_subtype(c, t))
            })
    }

    /// Rat King, Pale Piper: drops its leave triggers for tokens other than itself.
    pub(super) fn g13_leave_filter(&mut self, before: usize, id: ObjId) {
        if !self.is_token(id) {
            return;
        }
        let mut i = before;
        while i < self.triggered.len() {
            let t = &self.triggered[i];
            if t.source != id && self.def_of(t.source).lp_pb.g13_leaves_nontoken_only {
                self.triggered.remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Echoing Deeps: the land cards in every graveyard it may copy.
    pub(super) fn g13_graveyard_lands(&self) -> Vec<ObjId> {
        self.seats()
            .into_iter()
            .flat_map(|q| self.players[q].graveyard.iter().copied())
            .filter(|&c| self.def_of(c).types.land)
            .collect()
    }

    /// Hall of Echoes: whether the "legend rule" is off for `p`'s permanents this turn.
    pub(super) fn g13_no_legend(&self, p: PlayerId) -> bool {
        self.lppb
            .g13
            .no_legend
            .iter()
            .any(|&(q, t)| q == p && t == self.turn)
    }

    /// Emrakul's grant: whether `land` has "{T}: Add {C}{C}" now.
    pub(super) fn g13_land_cc(&self, land: ObjId) -> bool {
        let o = self.obj(land);
        o.zone == Zone::Battlefield
            && self.lppb.g13.emrakul.iter().any(|&(l, lz, c, cz)| {
                l == land && lz == o.zcc && self.obj(c).zone == Zone::Exile && self.obj(c).zcc == cz
            })
    }

    /// Emrakul: the card `c` exiled with its ability, which its owner `p` may cast.
    pub(super) fn g13_exile_castable(&self, p: PlayerId, c: ObjId) -> bool {
        let o = self.obj(c);
        o.owner == p
            && self
                .lppb
                .g13
                .emrakul
                .iter()
                .any(|&(_, _, x, z)| x == c && z == o.zcc)
    }

    /// The `G13_LAND_CC` mana abilities `p` may activate now.
    pub(super) fn g13_land_actions(&self, p: PlayerId) -> Vec<Action> {
        if self.lppb.g13.emrakul.is_empty() {
            return Vec::new();
        }
        self.permanents(p)
            .filter(|&l| self.g13_land_cc(l) && self.can_tap(l) && !self.activation_stopped(l))
            .map(|l| Action::Activate(l, G13_LAND_CC))
            .collect()
    }

    /// Activates Emrakul's granted "{T}: Add {C}{C}" (a mana ability: no stack, CR 605.3a).
    pub(super) fn g13_tap_cc(&mut self, p: PlayerId, land: ObjId) {
        self.passes = 0;
        self.become_tapped(land);
        let c = ManaSource {
            colorless: true,
            ..ManaSource::default()
        };
        self.players[p].pool.extend([c, c]);
        self.give_priority(p);
    }

    /// Rat King, Verminister: a permanent left the battlefield under `p`'s control.
    pub(super) fn g13_left(&mut self, p: PlayerId) {
        if p < MAX_SEATS {
            self.lppb.g13.left_under[p] = self.turn;
        }
    }

    /// Minn: the triggers from `before` on of a dying Illusion get its power as it last existed.
    pub(super) fn g13_minn_died(&mut self, before: usize, id: ObjId) {
        let power = self.obj(id).last_power;
        for t in &mut self.triggered[before..] {
            if self.defs[self.objects[t.source.0 as usize].def].lp_pb.g13_minn {
                t.amount = power;
            }
        }
    }
}
