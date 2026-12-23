//! Push 4 core, lane cond2: more conditions, for game/w4c_cond.rs's places ([`W4cCond::Cond2`],
//! `W4cCondCount::Cond2`, `W4cCondEffect::Cond2`, `W4cCondExt::cond2`).
//!
//! - Tests about the source's attachments and counters, whose turn it is of the game, combat, and the
//!   player a trigger is about.
//! - Statics with an "as long as" that `Static` can't say: not a creature unless, base power and
//!   toughness by the number of Auras, can't attack or block unless, damage to the equipped creature.
//! - Damage a source dealt this turn, and a power change that lasts until its player's next turn begins,
//!   whichever turn that is.
//! - "Whenever [this] deals combat damage to a player who [...]": the test is made only as the damage
//!   is dealt, since it isn't an intervening "if" (CR 603.4): `When::W4cCond2HitsPlayerIf`.
//!
//! Everything is behind `W4cCondState::on`: a card here sets `W4cCondExt::card`.

use super::w3c_e::W3cEPlay;
use super::w4c_cond::W4cCond;
use super::*;

/// The lane's tests ([`W4cCond::Cond2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCond2 {
    YouCastANoncreatureSpell,
    /// The player the trigger is about controls more lands than you.
    ThatPlayerControlsMoreLands,
    /// It's your turn, and one of your first this many of the game.
    InYourFirstTurns(u32),
    /// The source is enchanted by at least `min` and at most `max` Auras.
    SourceEnchantedBy {
        min: usize,
        max: usize,
    },
    SourceEquipped,
    /// The source has a counter of any kind on it.
    SourceHasACounter,
    DuringCombat,
    LifeAtLeastStarting,
    /// The source has dealt at least this much damage this turn, all together.
    SourceDealtDamageAtLeast(i32),
    /// The land returned to pay for the ability (its `extra`) had a nonbasic land type (CR 205.3i).
    ThatLandHadANonbasicType,
}

/// The lane's numbers (`W4cCondCount::Cond2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCond2Count {
    /// Permanents with this subtype.
    Subtype(&'static str),
    ArtifactOrCreatureCardsInGraveyard,
    /// Permanents they control but don't own.
    PermanentsNotOwned,
    ColorsAmongPermanents,
    /// Card types among permanents they control and cards in their graveyard, together.
    CardTypesAmongPermanentsAndGraveyard,
}

/// The lane's effects (`W4cCondEffect::Cond2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCond2Effect {
    /// "Put a +1/+1 counter on [this]. When you do, [the source's trigger number `trigger`]." Nothing
    /// more happens if no counter was put (CR 603.12).
    CounterThenReflexive { trigger: usize },
    /// "Return [this] to its owner's hand. If you do, [the rest]."
    ReturnSourceToHandIfYouDo,
    /// On an Equipment: "Put a +1/+1 counter on equipped creature if it's [this color]" (WUBRG index).
    /// If the Equipment has left, the creature it last equipped (CR 608.2h).
    CounterOnHostIfColor(u8),
    /// The target in `slot` gets +power/+toughness until your next turn, whenever that is.
    PumpUntilYourNextTurn { slot: u8, power: i32, toughness: i32 },
    /// "[This] deals `n` damage to each opponent. Each player dealt damage this way gets an emblem with
    /// 'At the beginning of your upkeep, [the source's trigger number `trigger`].'"
    DamageOpponentsUpkeepEmblem { n: i32, trigger: usize },
    /// "Exile the bottom card of each opponent's library face down"; you may play them as `play` says.
    ExileBottomOfOpponents { play: W3cEPlay },
}

/// The lane's statics (`W4cCondExt::cond2`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct W4cCond2Ext {
    /// "[This] isn't a creature unless [this]."
    pub creature_only_while: Option<&'static W4cCond>,
    /// "As long as [test], this creature has base power and toughness N/N": the first that holds.
    pub base_pt_while: &'static [(W4cCond, (i32, i32))],
    /// "[This] can't attack or block unless [this]."
    pub fights_only_if: Option<&'static W4cCond>,
    /// "As long as [this], prevent all damage that would be dealt to equipped creature."
    pub no_damage_to_host_while: Option<&'static W4cCond>,
}

/// The lane's state (in `W4cCondState`).
#[derive(Clone, Debug, Default)]
pub struct W4cCond2State {
    /// What each of the lane's cards that left the battlefield was last attached to: the card, its
    /// zone-change count then, and the permanent.
    hosts: Vec<(ObjId, u32, (ObjId, u32))>,
    /// The turn, and the damage dealt in it: the source, its zone-change count, who was dealt how much.
    dealt: (u32, Vec<(ObjId, u32, Target, i32)>),
    /// Lands that had a nonbasic land type as they last left the battlefield.
    nonbasic_types: Vec<ObjId>,
    /// "Until your next turn" power and toughness: the creature, its zone-change count, how much, whose.
    until_turn_of: Vec<(ObjId, u32, (i32, i32), PlayerId)>,
}

/// The card types (CR 300.1) in `t`, `kindred` aside, as bits.
fn type_bits(t: &Types, kindred: bool) -> u16 {
    [
        t.artifact,
        t.battle,
        t.creature,
        t.enchantment,
        t.instant,
        t.land,
        t.planeswalker,
        t.sorcery,
        kindred,
    ]
    .iter()
    .enumerate()
    .fold(0, |bits, (i, &has)| bits | (u16::from(has) << i))
}

impl Game {
    /// `W4cCond::Cond2`. `None`: it needs the stack entry and there's none.
    pub(super) fn w4c_cond2_test(
        &self,
        c: W4cCond2,
        p: PlayerId,
        source: ObjId,
        item: Option<&StackItem>,
    ) -> Option<bool> {
        let lands = |q: PlayerId| self.permanents(q).filter(|&x| self.types_of(x).land).count();
        Some(match c {
            W4cCond2::YouCastANoncreatureSpell => {
                let (turn, n) = self.noncreature_casts[p];
                turn == self.turn && n > 0
            }
            W4cCond2::ThatPlayerControlsMoreLands => item?.about.is_some_and(|q| lands(q) > lands(p)),
            W4cCond2::InYourFirstTurns(n) => self.active == p && self.lpf.turns_begun[p] <= n,
            W4cCond2::SourceEnchantedBy { min, max } => {
                let n = self.w4c_cond2_auras(source);
                min <= n && n <= max
            }
            W4cCond2::SourceEquipped => self.lpf_equipped(source),
            W4cCond2::SourceHasACounter => self.has_counter(source) || !self.w3ch_counters(source).is_empty(),
            W4cCond2::DuringCombat => matches!(
                self.step,
                Step::BeginCombat
                    | Step::DeclareAttackers
                    | Step::DeclareBlockers
                    | Step::FirstStrikeDamage
                    | Step::CombatDamage
                    | Step::EndCombat
            ),
            W4cCond2::LifeAtLeastStarting => self.players[p].life >= self.starting_life,
            W4cCond2::SourceDealtDamageAtLeast(n) => {
                let zcc = self.obj(source).zcc;
                let by = self.w4c_cond2_dealt_now().iter();
                by.filter(|e| (e.0, e.1) == (source, zcc))
                    .map(|e| e.3)
                    .sum::<i32>()
                    >= n
            }
            W4cCond2::ThatLandHadANonbasicType => {
                let land = item?.extra;
                land.is_some_and(|l| self.w4ccond.cond2.nonbasic_types.contains(&l))
            }
        })
    }

    pub(super) fn w4c_cond2_count(&self, q: PlayerId, count: W4cCond2Count) -> usize {
        match count {
            W4cCond2Count::Subtype(s) => self.permanents(q).filter(|&x| self.has_subtype(x, s)).count(),
            W4cCond2Count::ArtifactOrCreatureCardsInGraveyard => {
                let types = self.players[q].graveyard.iter().map(|&c| self.def_of(c).types);
                types.filter(|t| t.artifact || t.creature).count()
            }
            W4cCond2Count::PermanentsNotOwned => {
                self.permanents(q).filter(|&x| self.obj(x).owner != q).count()
            }
            W4cCond2Count::ColorsAmongPermanents => (0..5)
                .filter(|&c| self.permanents(q).any(|x| self.colors_of(x)[c]))
                .count(),
            W4cCond2Count::CardTypesAmongPermanentsAndGraveyard => {
                let kindred = |x: ObjId| self.def_of(x).lp_pa.kindred;
                let here = self
                    .permanents(q)
                    .fold(0, |bits, x| bits | type_bits(&self.types_of(x), kindred(x)));
                let there = self.players[q].graveyard.iter();
                let all = there.fold(here, |bits, &c| {
                    bits | type_bits(&self.def_of(c).types, kindred(c))
                });
                all.count_ones() as usize
            }
        }
    }

    /// How many Auras are attached to `id`.
    fn w4c_cond2_auras(&self, id: ObjId) -> usize {
        let host = Some((id, self.obj(id).zcc));
        let on = self
            .battlefield
            .iter()
            .filter(|&&a| self.obj(a).attached_to == host);
        on.filter(|&&a| {
            let d = self.def_of(a);
            d.aura || d.reanimating_aura || self.obj(a).bestowed
        })
        .count()
    }

    // ---- Statics ----

    /// Whether `id`, a permanent, isn't a creature now by its own text. It changes a type (layer 4),
    /// so it applies even if `id` then loses its abilities (CR 613.6).
    pub(super) fn w4c_cond2_not_a_creature(&self, id: ObjId) -> bool {
        let only = self.def_of(id).mana_ext.w4c_cond.cond2.creature_only_while;
        only.is_some_and(|w| !self.w4c_cond_holds(w, self.obj(id).controller, id))
    }

    /// The base power and toughness `id` has from its own text now.
    pub(super) fn w4c_cond2_base_pt(&self, id: ObjId) -> Option<(i32, i32)> {
        let list = self.def_of(id).mana_ext.w4c_cond.cond2.base_pt_while;
        let o = self.obj(id);
        if list.is_empty() || o.zone != Zone::Battlefield || self.lost_abilities(id) {
            return None;
        }
        let holds = |w: &W4cCond| self.w4c_cond_holds(w, o.controller, id);
        list.iter().find(|(w, _)| holds(w)).map(|&(_, pt)| pt)
    }

    /// "[This] can't attack or block unless".
    pub(super) fn w4c_cond2_cant_fight(&self, id: ObjId) -> bool {
        let only = self.def_of(id).mana_ext.w4c_cond.cond2.fights_only_if;
        only.is_some_and(|w| !self.lost_abilities(id) && !self.w4c_cond_holds(w, self.obj(id).controller, id))
    }

    /// Whether an Equipment on `id` prevents all damage to it.
    pub(super) fn w4c_cond2_no_damage(&self, id: ObjId) -> bool {
        let host = Some((id, self.obj(id).zcc));
        self.battlefield.iter().any(|&e| {
            let while_ = self.def_of(e).mana_ext.w4c_cond.cond2.no_damage_to_host_while;
            while_.is_some_and(|w| {
                self.obj(e).attached_to == host
                    && !self.lost_abilities(e)
                    && self.w4c_cond_holds(w, self.obj(e).controller, e)
            })
        })
    }

    // ---- Events ----

    /// `id` is about to leave the battlefield.
    pub(super) fn w4c_cond2_leaving(&mut self, id: ObjId) {
        self.w4ccond.cond2.nonbasic_types.retain(|&x| x != id);
        if self.types_of(id).land {
            // `NONBASIC_LAND_TYPES` was written before Planet (CR 205.3i).
            let mut types = NONBASIC_LAND_TYPES.iter().chain(&["Planet"]);
            if types.any(|t| self.has_subtype(id, t)) {
                self.w4ccond.cond2.nonbasic_types.push(id);
            }
        }
        if !self.def_of(id).mana_ext.w4c_cond.card {
            return;
        }
        let o = self.obj(id);
        if let Some(host) = o.attached_to {
            let last = (id, o.zcc, host);
            self.w4ccond.cond2.hosts.retain(|e| e.0 != id);
            self.w4ccond.cond2.hosts.push(last);
        }
    }

    /// Attacker `a` dealt `amount` combat damage to the player it attacked.
    pub(super) fn w4c_cond2_hit_player(&mut self, a: ObjId, amount: i32) {
        if self.lost_abilities(a) {
            return;
        }
        let (p, hit) = (self.obj(a).controller, self.defending_player(a));
        for n in 0..self.def_of(a).triggers.len() {
            let When::W4cCond2HitsPlayerIf(w) = self.def_of(a).triggers[n].when else {
                continue;
            };
            let item = StackItem {
                kind: StackKind::Trigger(n),
                about: Some(hit),
                amount,
                ..Game::casting(a, p)
            };
            if self.w4c_cond_item_ok(w, &item) {
                self.triggered.push(item);
            }
        }
    }

    /// `source` deals `amount` damage to `target`: what is really dealt, more than 0.
    pub(super) fn w4c_cond2_dealt(&mut self, source: ObjId, target: Target, amount: i32) {
        let (zcc, turn) = (self.obj(source).zcc, self.turn);
        let (t, dealt) = &mut self.w4ccond.cond2.dealt;
        if *t != turn {
            *t = turn;
            dealt.clear();
        }
        dealt.push((source, zcc, target, amount));
    }

    /// The damage dealt this turn.
    fn w4c_cond2_dealt_now(&self) -> &[(ObjId, u32, Target, i32)] {
        let (turn, dealt) = &self.w4ccond.cond2.dealt;
        if *turn == self.turn {
            dealt
        } else {
            &[]
        }
    }

    /// The "until your next turn" power and toughness on `id`.
    pub(super) fn w4c_cond2_until_turn(&self, id: ObjId) -> (i32, i32) {
        let o = self.obj(id);
        let all = self.w4ccond.cond2.until_turn_of.iter();
        all.filter(|e| (e.0, e.1) == (id, o.zcc) && o.zone == Zone::Battlefield)
            .fold((0, 0), |(p, t), e| (p + e.2 .0, t + e.2 .1))
    }

    /// `p`'s turn begins, or would have begun if they hadn't left (CR 800.4k).
    pub(super) fn w4c_cond2_turn_of(&mut self, p: PlayerId) {
        self.w4ccond.cond2.until_turn_of.retain(|e| e.3 != p);
    }

    /// The end of combat step begins.
    pub(super) fn w4c_cond2_end_of_combat(&mut self) {
        if !self.has_left(self.active) {
            self.fire(self.active, When::W4cCond2EndOfCombatYourTurn, None);
        }
    }

    // ---- Effects ----

    pub(super) fn w4c_cond2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCond2Effect) {
        let src = item.source;
        let here = self.w4c_cond_item_ok(&W4cCond::SourceStillHere, item);
        match e {
            W4cCond2Effect::CounterThenReflexive { trigger } => {
                if !here {
                    return;
                }
                let before = self.obj(src).counters;
                self.add_counters(src, 1);
                if self.obj(src).counters > before {
                    self.run_effect(item, legal, Effect::Reflexive(trigger));
                }
            }
            W4cCond2Effect::ReturnSourceToHandIfYouDo => {
                if here {
                    self.move_to(src, Zone::Hand);
                }
                let did = here && self.obj(src).zone == Zone::Hand;
                if let Some(r) = self.resolving.as_mut().filter(|_| !did) {
                    r.remaining.clear();
                }
            }
            W4cCond2Effect::PumpUntilYourNextTurn {
                slot,
                power,
                toughness,
            } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let e = (x, self.obj(x).zcc, (power, toughness), item.controller);
                    self.w4ccond.cond2.until_turn_of.push(e);
                }
            }
            W4cCond2Effect::DamageOpponentsUpkeepEmblem { n, trigger } => {
                let before = self.w4c_cond2_dealt_now().len();
                for q in self.opponents(item.controller).collect::<Vec<_>>() {
                    self.deal_damage(src, Target::Player(q), n);
                }
                let mut hit: Vec<PlayerId> = Vec::new();
                for e in &self.w4c_cond2_dealt_now()[before..] {
                    if let (true, Target::Player(q)) = (e.0 == src, e.2) {
                        if !hit.contains(&q) {
                            hit.push(q);
                        }
                    }
                }
                let when = When::Upkeep { your_turn_only: true };
                let kind = EmblemKind::Triggered { when, trigger };
                self.emblems.extend(hit.into_iter().map(|q| (q, kind, src)));
            }
            W4cCond2Effect::ExileBottomOfOpponents { play } => {
                let mut cards = Vec::new();
                for q in self.opponents(item.controller).collect::<Vec<_>>() {
                    if let Some(&c) = self.players[q].library.first() {
                        self.move_to(c, Zone::Exile);
                        cards.push(c);
                    }
                }
                self.w3ce_permit(item.controller, &cards, play);
            }
            W4cCond2Effect::CounterOnHostIfColor(color) => {
                let host = if here {
                    self.obj(src).attached_to
                } else {
                    let same = |z: u32| item.source_zcc.is_none_or(|w| w == z);
                    let last = self.w4ccond.cond2.hosts.iter();
                    last.filter(|e| e.0 == src && same(e.1)).map(|e| e.2).next_back()
                };
                let Some((x, zcc)) = host else { return };
                let o = self.obj(x);
                if o.zone == Zone::Battlefield && o.zcc == zcc && self.colors_of(x)[color as usize] {
                    self.add_counters(x, 1);
                }
            }
        }
    }
}
