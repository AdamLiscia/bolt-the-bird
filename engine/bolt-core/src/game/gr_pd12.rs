//! Pool-grow round 12 (lane PD): the engine pieces the round's 55 cards need (card text:
//! assets/CMD_oracle_ext.json; scripts: bolt-cards/src/scripts/pg_grow_r12_pd.rs; tests:
//! bolt-cards/tests/pg_grow_r12_pd.rs). Round 3's module (game/gr_pd.rs) owns the per-game gate
//! [`super::gr_pd::GrowPdState::on`]: every hook here sits behind it, and the round 12 state lives
//! in its `r12` field.
//!
//! The choices (recruit's discard, Barrowgoyf's mill, Faramir's and Shinryu's opponent, Invoke
//! Despair's sacrifices, Killing Wave's life, Psychic Rebuttal's copy, Teferi's −12, Thought Lash's
//! upkeep, Zenos's creature) are asked as lane PB's `Decision::LpPbAsk` with the `LpPbWhy::GrPd*`
//! reasons, one player at a time.

use super::gr_pd::GrPdAsk;
use super::*;
use crate::effect::GrowPdEffect;

/// Pool-grow round 12's state (see [`super::gr_pd::GrowPdState::r12`]).
#[derive(Clone, Debug, Default)]
pub struct GrowPd12State {
    /// Bubbling Muck: (turn, how many) extra {B} a Swamp adds this turn.
    pub swamp_tide: (u32, u32),
    /// Faramir: (source, trigger, controller, chosen opponent, turn chosen) until that opponent's
    /// next end step.
    pub faramir: Vec<(ObjId, u8, PlayerId, PlayerId, u32)>,
    /// Who attacked whom this turn, while a Faramir watch is pending: (attacker, defender, turn).
    pub attacks: Vec<(PlayerId, PlayerId, u32)>,
    /// Urborg: (creature, zcc, turn) that lost first strike.
    pub no_first_strike: Vec<(ObjId, u32, u32)>,
    /// Zenos yae Galvus: (Zenos, its zcc, its trigger, the chosen creature).
    pub zenos: Vec<(ObjId, u32, u8, ObjId)>,
    /// Shinryu: (it, its zcc, the chosen opponent).
    pub shinryu: Vec<(ObjId, u32, PlayerId)>,
    /// Psychic Rebuttal: the countered spell, kept to copy it.
    pub rebuttal: Option<StackItem>,
    /// Killing Wave: the creatures not paid for, sacrificed together at the end.
    pub doomed: Vec<ObjId>,
}

/// `GrPdAsk::defs[0]` for a discard that makes no token (Aclazotz's).
const NO_TOKEN: usize = usize::MAX;

/// The card types (CR 300.1) for Barrowgoyf.
fn card_types(t: crate::card::Types) -> u16 {
    let mut m = 0u16;
    for (i, b) in [
        t.artifact,
        t.battle,
        t.creature,
        t.enchantment,
        t.instant,
        t.land,
        t.planeswalker,
        t.sorcery,
    ]
    .into_iter()
    .enumerate()
    {
        if b {
            m |= 1 << i;
        }
    }
    m
}

impl Game {
    // ---- static hooks (each call site checks `self.grpd.on` first) ----

    /// Barrowgoyf: the card types among cards in all graveyards, for its power and toughness.
    pub(super) fn grpd12_pt_bonus(&self, id: ObjId) -> i32 {
        if !self.def_of(id).gr_pd.pt_card_types_in_graveyards || self.lost_abilities(id) {
            return 0;
        }
        let m = self
            .seats()
            .flat_map(|q| self.players[q].graveyard.iter())
            .fold(0u16, |m, &c| m | card_types(self.def_of(c).types));
        m.count_ones() as i32
    }

    /// Bard's Company: "You may cast this spell as though it had flash if you control a Human."
    pub(super) fn grpd12_flash(&self, p: PlayerId, c: ObjId) -> bool {
        self.def_of(c).gr_pd.flash_if_control_human
            && self.permanents(p).any(|x| self.has_subtype(x, "Human"))
    }

    /// Infernal Darkness: lands tapped for mana produce {B} instead.
    pub(super) fn grpd12_lands_black(&self) -> bool {
        self.grpd_with12(|e| e.lands_produce_black).next().is_some()
    }

    /// Bubbling Muck: the extra {B} each Swamp adds this turn.
    pub(super) fn grpd12_swamp_tide(&self) -> usize {
        let (turn, n) = self.grpd.r12.swamp_tide;
        if turn == self.turn {
            n as usize
        } else {
            0
        }
    }

    /// Black Panther: "Prevent all damage that would be dealt to Black Panther."
    pub(super) fn grpd12_damage_prevented_to(&self, target: Target) -> bool {
        match target {
            Target::Object(id) => {
                self.obj(id).zone == Zone::Battlefield
                    && self.def_of(id).gr_pd.prevent_all_damage_to_self
                    && !self.lost_abilities(id)
            }
            Target::Player(_) => false,
        }
    }

    /// Benevolent Geist: "Noncreature spells you control can't be countered."
    pub(super) fn grpd12_uncounterable(&self, id: ObjId) -> bool {
        !self.types_of(id).creature
            && self.permanents(self.obj(id).controller).any(|x| {
                self.def_of(x).gr_pd.your_noncreature_spells_uncounterable && !self.lost_abilities(x)
            })
    }

    /// Urborg: the keywords of `id` without first strike, if it lost it this turn.
    pub(super) fn grpd12_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        if self.grpd.r12.no_first_strike.contains(&(id, zcc, turn)) {
            k.without(Keywords::FIRST_STRIKE)
        } else {
            k
        }
    }

    /// Infernal Darkness: `Decision::PayUpkeep` from `source` also costs one life per age counter
    /// (0 for any other source).
    pub(super) fn grpd12_upkeep_life(&self, source: ObjId) -> i32 {
        if self.def_of(source).gr_pd.cumulative_upkeep_life {
            self.obj(source).kind_counters.max(0)
        } else {
            0
        }
    }

    fn grpd_with12<'a>(
        &'a self,
        f: impl Fn(&crate::card::GrowPdExt) -> bool + 'a,
    ) -> impl Iterator<Item = ObjId> + 'a {
        self.battlefield
            .iter()
            .copied()
            .filter(move |&x| f(&self.def_of(x).gr_pd) && !self.lost_abilities(x))
    }

    fn grpd12_trigger(&mut self, x: ObjId, k: u8, about: Option<PlayerId>) {
        let c = self.obj(x).controller;
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(k as usize),
            about,
            ..Game::casting(x, c)
        });
    }

    // ---- event hooks ----

    /// `p` drew a card: Alandra's fifth card, The Council of Four's second card on their turn.
    pub(super) fn grpd12_drew(&mut self, p: PlayerId) {
        let n = self.draws_this_turn[p];
        if n == 5 {
            let xs: Vec<(ObjId, u8)> = self
                .grpd_with12(|e| e.draw_fifth_trigger.is_some())
                .filter(|&x| self.obj(x).controller == p)
                .filter_map(|x| self.def_of(x).gr_pd.draw_fifth_trigger.map(|k| (x, k)))
                .collect();
            for (x, k) in xs {
                self.grpd12_trigger(x, k, None);
            }
        }
        if n == 2 && p == self.active {
            let xs: Vec<(ObjId, u8)> = self
                .grpd_with12(|e| e.second_draw_on_own_turn_trigger.is_some())
                .filter_map(|x| {
                    self.def_of(x)
                        .gr_pd
                        .second_draw_on_own_turn_trigger
                        .map(|k| (x, k))
                })
                .collect();
            for (x, k) in xs {
                self.grpd12_trigger(x, k, Some(p));
            }
        }
    }

    /// `p` cast their second spell this turn: The Council of Four, if it's their turn.
    pub(super) fn grpd12_second_spell(&mut self, p: PlayerId) {
        if p != self.active {
            return;
        }
        let xs: Vec<(ObjId, u8)> = self
            .grpd_with12(|e| e.second_spell_on_own_turn_trigger.is_some())
            .filter_map(|x| {
                self.def_of(x)
                    .gr_pd
                    .second_spell_on_own_turn_trigger
                    .map(|k| (x, k))
            })
            .collect();
        for (x, k) in xs {
            self.grpd12_trigger(x, k, Some(p));
        }
    }

    /// Permanent `id` left the battlefield: Super Shredder's counters, Zenos's chosen creature.
    pub(super) fn grpd12_left_battlefield(&mut self, id: ObjId) {
        let xs: Vec<(ObjId, u8)> = self
            .grpd_with12(|e| e.another_permanent_leaves_trigger.is_some())
            .filter(|&x| x != id)
            .filter_map(|x| {
                self.def_of(x)
                    .gr_pd
                    .another_permanent_leaves_trigger
                    .map(|k| (x, k))
            })
            .collect();
        for (x, k) in xs {
            self.grpd12_trigger(x, k, None);
        }
        if self.grpd.r12.zenos.is_empty() {
            return;
        }
        let gone: Vec<(ObjId, u32, u8, ObjId)> = self
            .grpd
            .r12
            .zenos
            .iter()
            .copied()
            .filter(|e| e.3 == id)
            .collect();
        self.grpd.r12.zenos.retain(|e| e.3 != id && e.0 != id);
        for (z, zcc, k, _) in gone {
            if self.obj(z).zone == Zone::Battlefield && self.obj(z).zcc == zcc {
                self.grpd12_trigger(z, k, None);
            }
        }
    }

    /// Creature `c` was declared an attacker: who it attacks, while Faramir watches.
    pub(super) fn grpd12_attacked(&mut self, c: ObjId) {
        if self.grpd.r12.faramir.is_empty() {
            return;
        }
        let q = self
            .combat
            .as_ref()
            .and_then(|k| k.attacked.iter().find(|e| e.0 == c).map(|e| e.1))
            .unwrap_or_else(|| self.defender());
        let e = (self.active, q, self.turn);
        self.grpd.r12.attacks.retain(|x| x.2 == e.2);
        if !self.grpd.r12.attacks.contains(&e) {
            self.grpd.r12.attacks.push(e);
        }
    }

    /// An end step began: Faramir's delayed triggers for the active player.
    pub(super) fn grpd12_end_step(&mut self) {
        let (a, turn) = (self.active, self.turn);
        let due: Vec<(ObjId, u8, PlayerId, PlayerId, u32)> = self
            .grpd
            .r12
            .faramir
            .iter()
            .copied()
            .filter(|e| e.3 == a && e.4 < turn)
            .collect();
        if due.is_empty() {
            return;
        }
        self.grpd.r12.faramir.retain(|e| !(e.3 == a && e.4 < turn));
        for (x, k, c, q, _) in due {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(k as usize),
                about: Some(q),
                ..Game::casting(x, c)
            });
        }
    }

    /// Players lost the game: Shinryu's controller wins if its chosen player did.
    pub(super) fn grpd12_players_lost(&mut self) {
        let winners: Vec<PlayerId> = self
            .grpd
            .r12
            .shinryu
            .iter()
            .filter(|&&(x, zcc, q)| {
                let o = self.obj(x);
                o.zone == Zone::Battlefield
                    && o.zcc == zcc
                    && self.players[q].lost
                    && self.def_of(x).gr_pd.chosen_player_loses_you_win
                    && !self.lost_abilities(x)
            })
            .map(|&(x, _, _)| self.obj(x).controller)
            .filter(|&p| !self.players[p].lost)
            .collect();
        for p in winners {
            if !self.is_over() {
                self.win_game(p);
            }
        }
    }

    // ---- effects ----

    pub(super) fn grpd_effect12(&mut self, item: &StackItem, legal: &[bool], e: GrowPdEffect) {
        let p = item.controller;
        let src = item.source;
        let start = || GrPdAsk {
            source: Some(src),
            controller: p,
            ..GrPdAsk::default()
        };
        match e {
            GrowPdEffect::OpponentsDiscardDrawPerCant => {
                let opps: Vec<PlayerId> = self.opponents(p).collect();
                let cant = opps.iter().filter(|&&q| self.players[q].hand.is_empty()).count();
                for _ in 0..cant {
                    self.draw(p);
                }
                // Each opponent with a card discards one, in turn order (their choices).
                let mut a = start();
                a.left = self
                    .grpd_from(p)
                    .into_iter()
                    .filter(|q| opps.contains(q))
                    .collect();
                a.defs = [NO_TOKEN, 0];
                self.grpd.ask = Some(a);
                self.grpd12_next_discard();
            }
            GrowPdEffect::TokenIfSlotLand { slot, def } => {
                let card = item.targets.get(slot as usize).and_then(|t| match *t {
                    Chosen::Object(x, _) => Some(x),
                    Chosen::Player(_) => None,
                });
                if card.is_some_and(|c| self.def_of(c).types.land) {
                    self.create_token(p, def);
                }
            }
            GrowPdEffect::PumpSelfAndSubtypeHandSize(sub) => {
                let x = self.players[p].hand.len() as i32;
                let mut who: Vec<ObjId> = self.creatures(p).filter(|&c| self.has_subtype(c, sub)).collect();
                if self.obj(src).zone == Zone::Battlefield && !who.contains(&src) {
                    who.push(src);
                }
                for c in who {
                    self.grpd_pump(c, x, x);
                }
            }
            GrowPdEffect::Recruit { def } => {
                self.draw(p);
                self.w4c_bugs47_after_draws(W4cBugs47Step::RecruitDiscard { p, src, def });
            }
            GrowPdEffect::MayMillAmountTakeCreature => {
                if item.amount > 0 && !self.players[p].library.is_empty() {
                    let mut a = start();
                    a.mv = item.amount as u32;
                    self.grpd.ask = Some(a);
                    self.grpd_ask(p, LpPbWhy::GrPdBarrowMill);
                }
            }
            GrowPdEffect::MinusCountersEachCreatureX => {
                let x = item.x as i32;
                if x > 0 {
                    let all: Vec<ObjId> = self
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&c| self.types_of(c).creature)
                        .collect();
                    for c in all {
                        let n = self.minus_counters_for(c, x); // Vizier of Remedies, Melira
                        self.obj_mut(c).counters -= n;
                    }
                }
            }
            GrowPdEffect::LosesHalfGainIfKicked(slot) => {
                if let Some(Target::Player(q)) = Game::grpd_slot_target(item, legal, slot) {
                    let before = self.players[q].life;
                    let n = (before.max(0) + 1) / 2;
                    self.lose_life(q, n);
                    let lost = (before - self.players[q].life).max(0);
                    if item.kicked && lost > 0 {
                        self.gain_life(p, lost);
                    }
                }
            }
            GrowPdEffect::SwampsAddExtraBlackThisTurn => {
                let turn = self.turn;
                let n = self.grpd12_swamp_tide() as u32;
                self.grpd.r12.swamp_tide = (turn, n + 1);
            }
            GrowPdEffect::ReanimatePayingEnergy(slot) => {
                let Some(card) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let mv = self.def_of(card).cost.mana_value();
                if self.players[p].energy < mv {
                    return;
                }
                self.players[p].energy -= mv;
                // "Return this enchantment to its owner's hand" (a cost, paid here).
                if self.obj(src).zone == Zone::Battlefield {
                    self.move_to(src, Zone::Hand);
                }
                if self.obj(card).zone == Zone::Graveyard {
                    self.move_to_under(card, p);
                }
            }
            GrowPdEffect::CounterbalanceReveal => {
                let (Some(spell), Some(&top)) = (item.extra, self.players[p].library.last()) else {
                    return;
                };
                let Some(pos) = self
                    .items
                    .iter()
                    .position(|i| i.kind == StackKind::Spell && i.source == spell)
                else {
                    return;
                };
                let it = self.items[pos].clone();
                let cost = self.cast_mana_cost(&it);
                let mv = cost.mana_value() + cost.x as u32 * it.x as u32;
                if mv == self.def_of(top).cost.mana_value() && !self.uncounterable(spell) {
                    let countered = self.items.remove(pos);
                    self.leave_stack(spell, countered.flashback);
                }
            }
            GrowPdEffect::CourtOfAmbition => {
                let monarch = self.monarch.is_some_and(|(q, _)| q == p);
                let (n, life) = if monarch { (2, 6) } else { (1, 3) };
                let mut a = start();
                a.left = self
                    .grpd_from(p)
                    .into_iter()
                    .filter(|&q| q != p && !self.has_left(q))
                    .collect();
                a.defs = [n, life];
                self.grpd.ask = Some(a);
                self.grpd12_next_court();
            }
            GrowPdEffect::LifelinkIfTokenPowerSix(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Battlefield && self.is_token(c) && self.power(c) >= 6 {
                        let zcc = self.obj(c).zcc;
                        self.until_eot.push(Modifier {
                            obj: c,
                            zcc,
                            power: 0,
                            toughness: 0,
                            keywords: Keywords::LIFELINK,
                            dies: None,
                        });
                    }
                }
            }
            GrowPdEffect::FaramirChoose { trigger } => {
                let opps: Vec<PlayerId> = self.opponents(p).collect();
                match opps.as_slice() {
                    [] => {}
                    [q] => self.grpd.r12.faramir.push((src, trigger, p, *q, self.turn)),
                    _ => {
                        let mut a = start();
                        a.mv = trigger as u32;
                        self.grpd.ask = Some(a);
                        self.grpd_ask(p, LpPbWhy::GrPdFaramirOpponent);
                    }
                }
            }
            GrowPdEffect::FaramirResolve { def } => {
                let q = self.that_player(item);
                let turn = self.turn;
                if self.grpd.r12.attacks.contains(&(q, p, turn)) {
                    for _ in 0..3 {
                        self.create_token(p, def);
                    }
                } else {
                    self.draw(p);
                }
            }
            GrowPdEffect::EachPlayerMillsX => {
                let x = item.x as usize;
                for q in self.grpd_from(p) {
                    if !self.has_left(q) {
                        self.mill(q, x);
                    }
                }
            }
            GrowPdEffect::LookXTakeOne => {
                let n = item.x;
                if n > 0 {
                    let look = Effect::LookAtTop {
                        n,
                        pick: Pick::Any,
                        chosen_to: LookTo::Hand,
                        rest_to: LookRest::BottomRandom,
                    };
                    self.run_effect(item, legal, look);
                }
            }
            GrowPdEffect::ManifestCreatureCardsFrom(slot) => {
                let Some(Target::Player(q)) = Game::grpd_slot_target(item, legal, slot) else {
                    return;
                };
                let mut pile: Vec<ObjId> = self.players[q]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| self.def_of(c).types.creature)
                    .collect();
                for &c in &pile {
                    self.move_to(c, Zone::Exile);
                }
                pile.retain(|&c| self.obj(c).zone == Zone::Exile);
                self.rng.shuffle(&mut pile);
                for c in pile {
                    self.manifest(p, c);
                }
            }
            GrowPdEffect::GreatUncleanOne { def } => {
                let opps: Vec<PlayerId> = self.opponents(p).collect();
                for &q in &opps {
                    self.lose_life(q, 2);
                }
                let mine = self.players[p].life;
                let n = opps
                    .iter()
                    .filter(|&&q| !self.has_left(q) && self.players[q].life < mine)
                    .count();
                for _ in 0..n {
                    self.create_token(p, def);
                }
            }
            GrowPdEffect::InvokeDespair(slot) => {
                let Some(Target::Player(q)) = Game::grpd_slot_target(item, legal, slot) else {
                    return;
                };
                let mut a = start();
                a.left = vec![q];
                a.mv = 0;
                self.grpd.ask = Some(a);
                self.grpd12_next_despair();
            }
            GrowPdEffect::WinIfLibraryEmpty => {
                if self.players[p].library.is_empty() {
                    self.win_game(p);
                }
            }
            GrowPdEffect::JaceMillThenDraw(slot) => {
                if let Some(Target::Player(q)) = Game::grpd_slot_target(item, legal, slot) {
                    self.mill(q, 3);
                }
                let big = self.seats().any(|q| self.players[q].graveyard.len() >= 20);
                for _ in 0..if big { 3 } else { 1 } {
                    self.draw(p);
                }
            }
            GrowPdEffect::MillThreeTimesX(slot) => {
                if let Some(Target::Player(q)) = Game::grpd_slot_target(item, legal, slot) {
                    self.mill(q, 3 * item.x as usize);
                }
            }
            GrowPdEffect::KillingWave => {
                let mut a = start();
                a.mv = item.x as u32;
                a.left = self
                    .grpd_from(self.active)
                    .into_iter()
                    .filter(|&q| !self.has_left(q))
                    .collect();
                self.grpd.ask = Some(a);
                self.grpd.r12.doomed.clear();
                self.grpd12_next_wave();
            }
            GrowPdEffect::ExileYourLibrary => {
                for c in self.players[p].library.clone() {
                    self.move_to(c, Zone::Exile);
                }
            }
            GrowPdEffect::ThatPlayerRevealsUntilLands(x) => {
                let q = self.damaged_player(item);
                let mut revealed = Vec::new();
                let mut lands = 0;
                for &c in self.players[q].library.iter().rev() {
                    if lands >= x {
                        break;
                    }
                    revealed.push(c);
                    if self.def_of(c).types.land {
                        lands += 1;
                    }
                }
                for c in revealed {
                    if self.obj(c).zone == Zone::Library {
                        self.move_to(c, Zone::Graveyard);
                    }
                }
            }
            GrowPdEffect::CounterMasteryMayCopy(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let Some(pos) = self
                    .items
                    .iter()
                    .position(|i| i.kind == StackKind::Spell && i.source == id)
                else {
                    return;
                };
                if self.uncounterable(id) {
                    return;
                }
                let mastery = self.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&c| {
                        let t = self.def_of(c).types;
                        t.instant || t.sorcery
                    })
                    .count()
                    >= 2;
                let countered = self.items.remove(pos);
                self.leave_stack(id, countered.flashback);
                if mastery {
                    self.grpd.r12.rebuttal = Some(countered);
                    self.grpd.ask = Some(start());
                    self.grpd_ask(p, LpPbWhy::GrPdMasteryCopy);
                }
            }
            GrowPdEffect::ShuffleGraveyardTargetMillsThatMany(slot) => {
                let cards = self.players[p].graveyard.clone();
                for &c in &cards {
                    self.move_to(c, Zone::Library);
                }
                let n = cards
                    .iter()
                    .filter(|&&c| self.obj(c).zone == Zone::Library)
                    .count();
                self.shuffle_library(p);
                if let Some(Target::Player(q)) = Game::grpd_slot_target(item, legal, slot) {
                    self.mill(q, n);
                }
            }
            GrowPdEffect::DrawHandPlusOneNoMaxHandSize => {
                let n = self.players[p].hand.len() + 1;
                for _ in 0..n {
                    self.draw(p);
                }
                if !self
                    .emblems
                    .iter()
                    .any(|&(q, k, _)| q == p && k == EmblemKind::NoMaxHandSize)
                {
                    self.emblems.push((p, EmblemKind::NoMaxHandSize, src));
                }
            }
            GrowPdEffect::PreventNextOneToYou => {
                // "Exile the top card of your library" is the cost, paid here.
                let Some(&top) = self.players[p].library.last() else {
                    return;
                };
                self.move_to(top, Zone::Exile);
                self.grpd.player_shields.push((p, 1, self.turn));
            }
            GrowPdEffect::ThoughtLashUpkeep => {
                if self.obj(src).zone != Zone::Battlefield {
                    return;
                }
                self.obj_mut(src).kind_counters += 1; // an age counter
                self.counters_placed(p, 1);
                let age = self.obj(src).kind_counters.max(0) as u32;
                let mut a = start();
                a.mv = age;
                self.grpd.ask = Some(a);
                self.grpd_ask(p, LpPbWhy::GrPdThoughtLash);
            }
            GrowPdEffect::TeferiUltimate(slot) => {
                let Some(Target::Player(q)) = Game::grpd_slot_target(item, legal, slot) else {
                    return;
                };
                if self.permanents(q).next().is_some() {
                    let mut a = start();
                    a.left = vec![q];
                    self.grpd.ask = Some(a);
                    self.grpd_ask(q, LpPbWhy::GrPdTeferiReturn);
                } else {
                    self.grpd12_teferi_shuffle(q);
                }
            }
            GrowPdEffect::ThatPlayerLosesHalfLife => {
                let q = self.damaged_player(item);
                let n = (self.players[q].life.max(0) + 1) / 2;
                self.lose_life(q, n);
            }
            GrowPdEffect::ReturnTappedStunnedIfNoCounters => {
                let o = self.obj(src);
                if o.zone != Zone::Graveyard || o.last_counters != (0, 0, Keywords::NONE) {
                    return;
                }
                self.grpd.enter_tapped.push(src);
                self.move_to(src, Zone::Battlefield);
                self.grpd.enter_tapped.clear();
                if self.obj(src).zone == Zone::Battlefield {
                    self.obj_mut(src).stun += 2;
                    self.counters_placed(p, 2);
                }
            }
            GrowPdEffect::LosesFirstStrikeEot(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let (zcc, turn) = (self.obj(c).zcc, self.turn);
                    self.grpd.r12.no_first_strike.retain(|e| e.2 == turn);
                    self.grpd.r12.no_first_strike.push((c, zcc, turn));
                }
            }
            GrowPdEffect::ZenosChoose { trigger } => {
                let opts: Vec<ObjId> = self
                    .opponents(p)
                    .flat_map(|q| self.creatures(q).collect::<Vec<_>>())
                    .collect();
                match opts.as_slice() {
                    [] => self.grpd12_zenos_chosen(src, trigger, None),
                    [c] => self.grpd12_zenos_chosen(src, trigger, Some(*c)),
                    _ => {
                        let mut a = start();
                        a.mv = trigger as u32;
                        self.grpd.ask = Some(a);
                        self.grpd_ask(p, LpPbWhy::GrPdZenosPick);
                    }
                }
            }
            GrowPdEffect::ZenosTransform => {
                if self.obj(src).zone != Zone::Battlefield || self.obj(src).transformed {
                    return;
                }
                self.run_effect(item, legal, Effect::TransformSelf);
                if !self.obj(src).transformed {
                    return;
                }
                // "As this creature transforms into Shinryu, choose an opponent."
                let opps: Vec<PlayerId> = self.opponents(p).collect();
                match opps.as_slice() {
                    [] => {}
                    [q] => {
                        let zcc = self.obj(src).zcc;
                        self.grpd.r12.shinryu.push((src, zcc, *q));
                    }
                    _ => {
                        self.grpd.ask = Some(start());
                        self.grpd_ask(p, LpPbWhy::GrPdShinryuOpponent);
                    }
                }
            }
            GrowPdEffect::CumulativeUpkeepBlackAndLife => {
                if self.obj(src).zone != Zone::Battlefield {
                    return;
                }
                self.obj_mut(src).kind_counters += 1; // an age counter
                self.counters_placed(p, 1);
                let age = self.obj(src).kind_counters.clamp(0, 255) as u8;
                let mut cost = ManaCost::default();
                cost.colored[crate::Color::Black as usize] = age;
                self.ask(p, Decision::PayUpkeep { cost, source: src });
            }
            _ => {}
        }
    }

    /// Recruit, once its draw is done: `p` discards a card; a nonland one makes the token `def`.
    pub(super) fn w4c_bugs47_recruit_discard(&mut self, p: PlayerId, src: ObjId, def: usize) {
        self.grpd.ask = Some(GrPdAsk {
            source: Some(src),
            controller: p,
            left: vec![p],
            defs: [def, 0],
            ..GrPdAsk::default()
        });
        self.grpd12_next_discard();
    }

    /// Recruit, Aclazotz: the next player with a card discards one (their choice).
    fn grpd12_next_discard(&mut self) {
        loop {
            let Some(g) = self.grpd.ask.as_mut() else { return };
            if g.left.is_empty() {
                self.grpd.ask = None;
                return;
            }
            let q = g.left.remove(0);
            if !self.players[q].hand.is_empty() {
                return self.grpd_ask(q, LpPbWhy::GrPdRecruitDiscard);
            }
        }
    }

    /// Court of Ambition: the next opponent discards `defs[0]` cards or loses `defs[1]` life (a
    /// player with fewer cards than that can't discard enough and loses the life).
    fn grpd12_next_court(&mut self) {
        loop {
            let Some(g) = self.grpd.ask.as_mut() else { return };
            let (n, life) = (g.defs[0], g.defs[1] as i32);
            if g.left.is_empty() {
                self.grpd.ask = None;
                return;
            }
            let q = g.left.remove(0);
            g.mv = n as u32;
            g.extra_vote = false;
            if self.players[q].hand.len() >= n {
                return self.grpd_ask(q, LpPbWhy::GrPdCourtDiscard);
            }
            self.lose_life(q, life);
        }
    }

    fn grpd12_zenos_chosen(&mut self, z: ObjId, trigger: u8, chosen: Option<ObjId>) {
        let others: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&c| self.types_of(c).creature && c != z && Some(c) != chosen)
            .collect();
        for c in others {
            self.grpd_pump(c, -2, -2);
        }
        if let (Some(c), true) = (chosen, self.obj(z).zone == Zone::Battlefield) {
            let zcc = self.obj(z).zcc;
            self.grpd.r12.zenos.push((z, zcc, trigger, c));
        }
    }

    /// Invoke Despair: the next of creature (`mv` 0), enchantment (1), planeswalker (2).
    fn grpd12_next_despair(&mut self) {
        loop {
            let Some(g) = self.grpd.ask.as_ref() else { return };
            let (kind, q, p) = (g.mv, g.left.first().copied(), g.controller);
            let Some(q) = q.filter(|_| kind < 3) else {
                self.grpd.ask = None;
                return;
            };
            let opts = self.grpd12_despair_options(q, kind);
            if let Some(g) = self.grpd.ask.as_mut() {
                g.mv += 1;
            }
            match opts.as_slice() {
                [] => {
                    self.lose_life(q, 2);
                    self.w4calms_new_instruction(); // "repeat this process" (game/w4c_alms.rs)
                    self.draw(p);
                }
                [x] => self.sacrifice_chosen(q, &[*x]),
                _ => {
                    if let Some(g) = self.grpd.ask.as_mut() {
                        g.cards = opts;
                    }
                    return self.grpd_ask(q, LpPbWhy::GrPdInvokeDespair);
                }
            }
        }
    }

    fn grpd12_despair_options(&self, q: PlayerId, kind: u32) -> Vec<ObjId> {
        self.permanents(q)
            .filter(|&x| {
                let t = self.types_of(x);
                (match kind {
                    0 => t.creature,
                    1 => t.enchantment,
                    _ => t.planeswalker,
                }) && !self.cant_be_sacrificed(x)
            })
            .collect()
    }

    /// Killing Wave: the next creature (in turn order, each player's in turn) to pay for or
    /// sacrifice; at the end, the unpaid ones are sacrificed together.
    fn grpd12_next_wave(&mut self) {
        loop {
            let Some(g) = self.grpd.ask.as_mut() else { return };
            if g.cards.is_empty() {
                let Some(q) = (!g.left.is_empty()).then(|| g.left.remove(0)) else {
                    self.grpd.ask = None;
                    let doomed: Vec<(ObjId, PlayerId)> = std::mem::take(&mut self.grpd.r12.doomed)
                        .into_iter()
                        .filter(|&x| self.obj(x).zone == Zone::Battlefield && !self.cant_be_sacrificed(x))
                        .map(|x| (x, self.obj(x).controller))
                        .collect();
                    for &(x, _) in &doomed {
                        self.move_to(x, Zone::Graveyard);
                    }
                    for (x, q) in doomed {
                        self.sacrificed(x, q);
                    }
                    return;
                };
                let mine: Vec<ObjId> = self.creatures(q).collect();
                let g = self.grpd.ask.as_mut().expect("asking");
                g.cards = mine;
                g.chosen = vec![q];
                continue;
            }
            let (x, life) = (g.cards[0], g.mv as i32);
            let q = g.chosen.first().copied().unwrap_or(g.controller);
            if self.obj(x).zone != Zone::Battlefield {
                self.grpd.ask.as_mut().expect("asking").cards.remove(0);
                continue;
            }
            if self.players[q].life >= life {
                return self.grpd_ask(q, LpPbWhy::GrPdKillingWave);
            }
            self.grpd.ask.as_mut().expect("asking").cards.remove(0);
            self.grpd.r12.doomed.push(x); // can't pay (CR 119.4)
        }
    }

    fn grpd12_teferi_shuffle(&mut self, q: PlayerId) {
        let mine: Vec<ObjId> = self.permanents(q).filter(|&x| !self.types_of(x).land).collect();
        let mut owners: Vec<PlayerId> = Vec::new();
        for x in mine {
            let owner = self.obj(x).owner;
            self.move_to(x, Zone::Library);
            if !owners.contains(&owner) {
                owners.push(owner);
            }
        }
        for o in owners {
            self.shuffle_library(o);
        }
    }

    // ---- choices ----

    pub(super) fn grpd_why12(why: LpPbWhy) -> bool {
        matches!(
            why,
            LpPbWhy::GrPdRecruitDiscard
                | LpPbWhy::GrPdBarrowMill
                | LpPbWhy::GrPdBarrowTake
                | LpPbWhy::GrPdFaramirOpponent
                | LpPbWhy::GrPdInvokeDespair
                | LpPbWhy::GrPdKillingWave
                | LpPbWhy::GrPdMasteryCopy
                | LpPbWhy::GrPdTeferiReturn
                | LpPbWhy::GrPdThoughtLash
                | LpPbWhy::GrPdZenosPick
                | LpPbWhy::GrPdShinryuOpponent
                | LpPbWhy::GrPdCourtDiscard
        )
    }

    pub(super) fn grpd_legal12(&self, player: PlayerId, why: LpPbWhy) -> Vec<Action> {
        let g = self.grpd.ask.as_ref();
        let cards = g.map_or(Vec::new(), |a| a.cards.clone());
        let controller = g.map_or(player, |a| a.controller);
        match why {
            LpPbWhy::GrPdRecruitDiscard => self.players[player]
                .hand
                .iter()
                .copied()
                .map(Action::Pick)
                .collect(),
            LpPbWhy::GrPdCourtDiscard => {
                let started = g.is_some_and(|a| a.extra_vote);
                let mut v: Vec<Action> = self.players[player]
                    .hand
                    .iter()
                    .copied()
                    .map(Action::Pick)
                    .collect();
                if !started {
                    v.push(Action::No); // lose the life
                }
                v
            }
            LpPbWhy::GrPdBarrowMill
            | LpPbWhy::GrPdKillingWave
            | LpPbWhy::GrPdMasteryCopy
            | LpPbWhy::GrPdThoughtLash => vec![Action::Yes, Action::No],
            LpPbWhy::GrPdBarrowTake => cards
                .into_iter()
                .filter(|&c| self.obj(c).zone == Zone::Graveyard)
                .map(Action::Pick)
                .chain(std::iter::once(Action::No))
                .collect(),
            LpPbWhy::GrPdFaramirOpponent | LpPbWhy::GrPdShinryuOpponent => {
                self.opponents(controller).map(Action::ChoosePlayer).collect()
            }
            LpPbWhy::GrPdInvokeDespair => cards
                .into_iter()
                .filter(|&x| self.obj(x).zone == Zone::Battlefield)
                .map(Action::Pick)
                .collect(),
            LpPbWhy::GrPdTeferiReturn => self.permanents(player).map(Action::Pick).collect(),
            LpPbWhy::GrPdZenosPick => self
                .opponents(controller)
                .flat_map(|q| self.creatures(q).collect::<Vec<_>>())
                .map(Action::Pick)
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(super) fn grpd_answer12(&mut self, player: PlayerId, why: LpPbWhy, a: Action) {
        match why {
            LpPbWhy::GrPdRecruitDiscard => {
                let Some(g) = self.grpd.ask.as_ref() else { return };
                let (def, controller) = (g.defs[0], g.controller);
                if let Action::Pick(c) = a {
                    let nonland = !self.def_of(c).types.land;
                    self.move_to(c, Zone::Graveyard); // discarded
                    if nonland && def != NO_TOKEN {
                        self.create_token(controller, def); // recruit's Human Soldier
                    }
                }
                self.grpd12_next_discard();
            }
            LpPbWhy::GrPdBarrowMill => {
                let Some(mut g) = self.grpd.ask.take() else { return };
                if a != Action::Yes {
                    return;
                }
                let milled = self.mill(player, g.mv as usize);
                g.cards = milled
                    .into_iter()
                    .filter(|&c| self.obj(c).zone == Zone::Graveyard && self.def_of(c).types.creature)
                    .collect();
                if !g.cards.is_empty() {
                    self.grpd.ask = Some(g);
                    self.grpd_ask(player, LpPbWhy::GrPdBarrowTake);
                }
            }
            LpPbWhy::GrPdCourtDiscard => {
                let Some(g) = self.grpd.ask.as_mut() else { return };
                let life = g.defs[1] as i32;
                let Action::Pick(c) = a else {
                    self.lose_life(player, life);
                    return self.grpd12_next_court();
                };
                g.extra_vote = true;
                g.mv = g.mv.saturating_sub(1);
                let more = g.mv > 0;
                self.move_to(c, Zone::Graveyard); // discarded
                if more && !self.players[player].hand.is_empty() {
                    return self.grpd_ask(player, LpPbWhy::GrPdCourtDiscard);
                }
                self.grpd12_next_court();
            }
            LpPbWhy::GrPdBarrowTake => {
                self.grpd.ask = None;
                if let Action::Pick(c) = a {
                    self.move_to(c, Zone::Hand);
                }
            }
            LpPbWhy::GrPdFaramirOpponent => {
                let Some(g) = self.grpd.ask.take() else { return };
                if let (Action::ChoosePlayer(q), Some(src)) = (a, g.source) {
                    let turn = self.turn;
                    self.grpd
                        .r12
                        .faramir
                        .push((src, g.mv as u8, g.controller, q, turn));
                }
            }
            LpPbWhy::GrPdShinryuOpponent => {
                let Some(g) = self.grpd.ask.take() else { return };
                if let (Action::ChoosePlayer(q), Some(src)) = (a, g.source) {
                    let zcc = self.obj(src).zcc;
                    self.grpd.r12.shinryu.push((src, zcc, q));
                }
            }
            LpPbWhy::GrPdZenosPick => {
                let Some(g) = self.grpd.ask.take() else { return };
                let chosen = match a {
                    Action::Pick(c) => Some(c),
                    _ => None,
                };
                if let Some(src) = g.source {
                    self.grpd12_zenos_chosen(src, g.mv as u8, chosen);
                }
            }
            LpPbWhy::GrPdInvokeDespair => {
                if let Action::Pick(x) = a {
                    self.sacrifice_chosen(player, &[x]);
                }
                self.grpd12_next_despair();
            }
            LpPbWhy::GrPdKillingWave => {
                let Some(g) = self.grpd.ask.as_mut() else { return };
                if g.cards.is_empty() {
                    return;
                }
                let (x, life) = (g.cards.remove(0), g.mv as i32);
                if a == Action::Yes {
                    self.pay_life(player, life);
                } else {
                    self.grpd.r12.doomed.push(x);
                }
                self.grpd12_next_wave();
            }
            LpPbWhy::GrPdMasteryCopy => {
                let Some(g) = self.grpd.ask.take() else { return };
                let spell = self.grpd.r12.rebuttal.take();
                if let (Action::Yes, Some(spell)) = (a, spell) {
                    let card = spell.source;
                    self.pending_copies.push(StackItem {
                        kind: StackKind::SpellCopy,
                        controller: g.controller,
                        ..spell
                    });
                    self.copied_or_cast_instant_sorcery(g.controller, card);
                }
            }
            LpPbWhy::GrPdTeferiReturn => {
                self.grpd.ask = None;
                if let Action::Pick(x) = a {
                    if self.obj(x).zone == Zone::Battlefield {
                        self.move_to(x, Zone::Hand);
                    }
                }
                self.grpd12_teferi_shuffle(player);
            }
            LpPbWhy::GrPdThoughtLash => {
                let Some(g) = self.grpd.ask.take() else { return };
                let Some(src) = g.source else { return };
                let n = g.mv as usize;
                if a == Action::Yes && self.players[player].library.len() >= n {
                    for _ in 0..n {
                        if let Some(&top) = self.players[player].library.last() {
                            self.move_to(top, Zone::Exile);
                        }
                    }
                    return;
                }
                // Not paid: sacrifice it (CR 702.24a), and "When a player doesn't pay this
                // enchantment's cumulative upkeep, that player exiles all cards from their library."
                if self.obj(src).zone == Zone::Battlefield && !self.cant_be_sacrificed(src) {
                    self.sacrifice_chosen(player, &[src]);
                }
                for c in self.players[player].library.clone() {
                    self.move_to(c, Zone::Exile);
                }
            }
            _ => {}
        }
    }
}
