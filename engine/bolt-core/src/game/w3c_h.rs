//! Cards push 3, core lane H: counter operations (CR 122). Counters of any kind can be counted,
//! put, removed, moved and doubled, as an effect or as a cost; a permanent's counters are
//! remembered as it leaves the battlefield; and a few triggers and statics read them. Scripts in
//! bolt-cards/src/scripts/w3_c_h.rs, tests in bolt-cards/tests/w3_c_h.rs.
//!
//! Every hook in the rest of the engine sits behind [`W3cHState::on`], set only when a card whose
//! definition uses this lane (`LpPbExt::w3c_h`, `When::W3cH`) is added to the game, so any other
//! game runs exactly as before. Choices are `Decision::LpPbAsk` with `LpPbWhy::W3cHPick`.

use super::*;
use crate::effect::{W3cHCount, W3cHEffect, W3cHFrom, W3cHKinds, W3cHSet, W3cHWhen};

/// Kinds past [`Game::counter_kinds_on`]'s: the ones proliferating changes nothing about.
const FINALITY: u8 = 20;
const DECAYED: u8 = 21;
const CORPSE: u8 = 22;
/// A keyword counter (CR 122.1b): this plus its place in `Keywords::ALL`.
const KEYWORD: u8 = 32;

/// A permanent as it left the battlefield, with every counter it had (CR 603.10a, 608.2h).
#[derive(Clone, Debug)]
pub struct W3cHLast {
    pub id: ObjId,
    pub counters: Vec<(u8, i32)>,
    pub creature: bool,
    pub lost_abilities: bool,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W3cHState {
    /// A card using this lane was added to the game.
    pub on: bool,
    /// The last known counters of permanents that left the battlefield (the latest time each did).
    pub last: Vec<W3cHLast>,
    /// How many counters the last removal, move or energy payment took (`W3cHCount::Removed`).
    pub removed: i32,
    /// The choice in progress.
    pub pick: Option<W3cHPick>,
    /// The kind chosen for a "remove a counter from another creature" cost.
    pub cost_kind: Option<u8>,
    /// The counters chosen for a "remove N counters from among creatures you control" cost.
    pub cost_among: Vec<(ObjId, u8, i32)>,
    /// Phantom creatures that already lost a counter in this combat damage step (id, zcc, step).
    /// Delayed triggers for the end of combat: (source, its trigger's number, controller).
    pub end_of_combat: Vec<(ObjId, usize, PlayerId)>,
    /// The turn each player last put a counter on a creature.
    pub put_on_creature_turn: [u32; MAX_SEATS],
    pub phantom_hit: Vec<(ObjId, u32, Step)>,
}

/// What a finished pick does with the counters chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cHOp {
    /// Remove them.
    Remove,
    /// Move them onto this permanent.
    MoveTo(ObjId),
    /// Pay a "remove a counter from another creature" cost with the one chosen, activating this
    /// ability of the source.
    Cost { n: usize, victim: ObjId },
    /// Pay "remove N counters from among creatures you control" with those chosen, activating this
    /// ability of the source.
    CostAmong { n: usize },
    /// Put one counter of the kind chosen on this permanent.
    PutChoice(ObjId),
    /// Pay that much energy, then run these effects.
    Energy(&'static [Effect]),
    /// `Yes` runs these effects.
    May(&'static [Effect]),
    /// `Yes` pays this much energy, then runs these effects.
    PayEnergy(i32, &'static [Effect]),
    /// Put a counter of the source's own kind on it, or remove one.
    PutOrRemove,
    /// Put this many +1/+1 counters on the permanent picked.
    PutOn(i32),
}

/// What `LpPbWhy::W3cHPick` asks now, with what each answer means. `No` is offered only where the
/// card lets the player stop or decline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cHAsk {
    /// `Pick` the permanent the next counter comes off; `No`: no more.
    RemoveFrom,
    /// `Mode(kind)`: the kind of counter that comes off `source`; `No`: no more.
    RemoveKind,
    /// `Pick` the permanent to move counters from; `No`: no more.
    MoveFrom,
    /// `Mode(n)`: how many counters move from `source`.
    MoveHowMany,
    /// `Mode(kind)`: the kind of the next counter that moves from `source`.
    MoveKind,
    /// `Pick` the creature the next counter of a cost comes off.
    CostFrom,
    /// `Mode(kind)`: the kind of counter to take off `source`, a creature, as a cost.
    CostKind,
    /// `Mode(i)`: the i-th kind of counter the card lists goes on `source`'s target.
    PutKind,
    /// `Pick` the creature to get the counters.
    PutOn,
    /// `Mode(0)`: put a counter on `source`; `Mode(1)`: remove one; `No`: neither.
    PutOrRemove,
    /// `Mode(n)`: pay n energy; `No`: pay none.
    EnergyAmount,
    /// `Yes`: pay the energy the card asks; `No`: don't.
    PayEnergy,
    /// `Yes`: do what the card's "you may" says; `No`: don't.
    May,
}

/// A choice of counters in progress (`LpPbWhy::W3cHPick`). With more than one permanent on offer
/// `Pick` names it first; then `Mode(kind)` names the kind, or, choosing by number, `Mode(n)` how
/// many. `No` stops, where that's allowed.
#[derive(Clone, Debug)]
pub struct W3cHPick {
    pub op: W3cHOp,
    pub src: ObjId,
    pub player: PlayerId,
    pub from: Vec<ObjId>,
    pub kinds: W3cHKinds,
    pub chosen: Vec<(ObjId, u8, i32)>,
    /// How many more may be chosen.
    pub left: i32,
    pub may_stop: bool,
    /// Any number of one kind: how many come off each permanent is one answer.
    pub by_number: bool,
    /// At most one counter from each permanent.
    pub one_each: bool,
    /// The permanent named, whose kind or number is asked now.
    pub at: Option<ObjId>,
    /// The kinds offered by `W3cHOp::PutChoice`.
    pub options: Vec<u8>,
}

impl W3cHPick {
    fn new(op: W3cHOp, src: ObjId, player: PlayerId) -> W3cHPick {
        W3cHPick {
            op,
            src,
            player,
            from: Vec::new(),
            kinds: W3cHKinds::Any,
            chosen: Vec::new(),
            left: 1,
            may_stop: false,
            by_number: false,
            one_each: false,
            at: None,
            options: Vec::new(),
        }
    }
}

impl W3cHKinds {
    fn has(self, k: u8) -> bool {
        match self {
            W3cHKinds::Any => true,
            _ => self.code() == Some(k),
        }
    }

    /// The one kind this names.
    pub fn code(self) -> Option<u8> {
        match self {
            W3cHKinds::Any => None,
            W3cHKinds::One(k) => Some(k),
            W3cHKinds::Keyword(w) => Keywords::ALL
                .iter()
                .position(|(k, _)| *k == w)
                .map(|i| KEYWORD + i as u8),
        }
    }
}

fn small(n: i32) -> u8 {
    n.clamp(0, u8::MAX as i32) as u8
}

fn total(counters: &[(u8, i32)], kinds: W3cHKinds) -> i32 {
    counters
        .iter()
        .filter(|(k, _)| kinds.has(*k))
        .map(|(_, n)| *n)
        .sum()
}

/// `e` with the amount it names replaced by `n` (pumps are multiplied: "+1/+1 for each"). Effects
/// that name no amount read it as X (`StackItem::x`) or as the trigger's amount.
fn with_amount(e: Effect, n: i32) -> Effect {
    match e {
        Effect::Draw { who, .. } => Effect::Draw { who, n: small(n) },
        Effect::ActivePlayerDraws(_) => Effect::ActivePlayerDraws(small(n)),
        Effect::Mill { who, .. } => Effect::Mill { who, n: small(n) },
        Effect::GainLife { who, .. } => Effect::GainLife { who, n },
        Effect::LoseLife { who, .. } => Effect::LoseLife { who, n },
        Effect::Damage { to, .. } => Effect::Damage {
            amount: n,
            kicked: None,
            to,
        },
        Effect::Counters { slot, .. } => Effect::Counters { slot, n },
        Effect::CountersSelf { .. } => Effect::CountersSelf { n },
        Effect::CreateToken { who, def, .. } => Effect::CreateToken {
            who,
            def,
            n: small(n),
        },
        Effect::CreateTokensTappedAndAttacking { def, .. } => {
            Effect::CreateTokensTappedAndAttacking { def, n: small(n) }
        }
        Effect::Pump {
            slot,
            power,
            toughness,
        } => Effect::Pump {
            slot,
            power: power * n,
            toughness: toughness * n,
        },
        Effect::PumpSelf { power, toughness } => Effect::PumpSelf {
            power: power * n,
            toughness: toughness * n,
        },
        Effect::Energy(_) => Effect::Energy(small(n)),
        Effect::AddMana { color, .. } => Effect::AddMana { color, n: small(n) },
        Effect::AddColorless(_) => Effect::AddColorless(small(n)),
        Effect::ExileTopToPlayThisTurn(_) => Effect::ExileTopToPlayThisTurn(small(n)),
        Effect::LaneLpN(crate::effect::LpNEffect::GetRad {
            who,
            each_player,
            trigger,
            ..
        }) => Effect::LaneLpN(crate::effect::LpNEffect::GetRad {
            who,
            each_player,
            n,
            trigger,
        }),
        Effect::LaneW3cH(W3cHEffect::Put { on, kind, .. }) => {
            Effect::LaneW3cH(W3cHEffect::Put { on, kind, n })
        }
        Effect::LaneW3cH(W3cHEffect::PutEach { set, untap, .. }) => {
            Effect::LaneW3cH(W3cHEffect::PutEach { set, n, untap })
        }
        Effect::LaneW3cH(W3cHEffect::PumpEach {
            set,
            power,
            toughness,
            keywords,
        }) => Effect::LaneW3cH(W3cHEffect::PumpEach {
            set,
            power: power * n,
            toughness: toughness * n,
            keywords,
        }),
        e => e,
    }
}

impl Game {
    /// Turns the lane's hooks on for a game with a card that uses it (`Game::lppb_note_def`).
    pub(super) fn w3ch_note(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w3ch.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w3c_h.on || f.triggers.iter().any(|t| matches!(t.when, When::W3cH(_))));
    }

    // ---- counting ----

    /// Every kind of counter on `id` with how many (CR 122.1): `counter_kinds_on`'s, then the
    /// keyword, finality, decayed and corpse counters.
    pub fn w3ch_counters(&self, id: ObjId) -> Vec<(u8, i32)> {
        let o = self.obj(id);
        let mut v: Vec<(u8, i32)> = self
            .counter_kinds_on(id)
            .into_iter()
            .map(|k| {
                let n = match k {
                    0 => o.counters,
                    1 => -o.counters,
                    2 => o.stun,
                    3 => o.incubation,
                    4 => o.soul,
                    5 => o.revival,
                    6 => o.fellowship,
                    7 => o.bait,
                    8 => o.quest,
                    9 => o.kind_counters,
                    10 => o.slime,
                    11 => i32::from(o.time_counters),
                    12 => i32::from(o.shield_counters),
                    13 => o.loyalty,
                    k if k >= w4c_counters2::W4C_COUNTERS2_NAMED => self.w4c_counters2_named(id, k),
                    _ => i32::from(o.lore),
                };
                (k, n)
            })
            .collect();
        for (flag, k) in [
            (o.finality, FINALITY),
            (o.decayed, DECAYED),
            (o.corpse_counter, CORPSE),
        ] {
            if flag {
                v.push((k, 1));
            }
        }
        for (i, (k, _)) in Keywords::ALL.iter().enumerate() {
            if o.keyword_counters.has(*k) {
                v.push((KEYWORD + i as u8, 1));
            }
        }
        v
    }

    /// The counters of these kinds on `id`; its last known ones once it has left the battlefield
    /// (CR 608.2h).
    pub fn w3ch_count_on(&self, id: ObjId, kinds: W3cHKinds) -> i32 {
        if self.obj(id).zone != Zone::Battlefield {
            if let Some(l) = self.w3ch.last.iter().find(|l| l.id == id) {
                return total(&l.counters, kinds);
            }
        }
        total(&self.w3ch_counters(id), kinds)
    }

    /// Whether `x` is in `set`, for an effect of `src` controlled by `p`. Nothing is targeted, so
    /// hexproof and shroud don't matter.
    fn w3ch_in_set(&self, set: W3cHSet, p: PlayerId, src: ObjId, x: ObjId) -> bool {
        let mine = self.obj(x).controller == p;
        let creature = self.types_of(x).creature;
        match set {
            W3cHSet::Filter(f) => {
                let f = Filter {
                    triggering: true,
                    ..*f
                };
                !(f.other && x == src) && self.target_ok(&f, p, Target::Object(x))
            }
            W3cHSet::YourModifiedCreatures => mine && creature && self.lph_is_modified(x),
            W3cHSet::YourCreaturesWithPowerPaid => mine && creature && self.power(x) == self.w3ch.removed,
            W3cHSet::YourCommanderCreatures => mine && creature && self.is_commander(x),
            W3cHSet::YourColorlessCreatures => mine && creature && self.colors_of(x) == [false; 5],
            W3cHSet::YourCreaturesThatStayedBack => {
                let o = self.obj(x);
                mine && creature
                    && o.entered_turn != self.turn
                    && !self.attacked_creatures_this_turn.contains(&x)
            }
        }
    }

    fn w3ch_set(&self, set: W3cHSet, p: PlayerId, src: ObjId) -> Vec<ObjId> {
        self.battlefield
            .iter()
            .copied()
            .filter(|&x| self.w3ch_in_set(set, p, src, x))
            .collect()
    }

    /// The value of `c` now, for the spell or ability `item`.
    pub(super) fn w3ch_count(&self, c: W3cHCount, item: &StackItem, legal: &[bool]) -> i32 {
        let (p, src) = (item.controller, item.source);
        match c {
            W3cHCount::Fixed(n) => n,
            W3cHCount::PowerOfSlot(s) => Game::slot_object(item, legal, s).map_or(0, |x| {
                if self.obj(x).zone == Zone::Battlefield {
                    self.power(x)
                } else {
                    self.obj(x).last_power
                }
            }),
            W3cHCount::SlotHasSubtype(s, sub) => {
                i32::from(Game::slot_object(item, legal, s).is_some_and(|x| self.has_subtype(x, sub)))
            }
            W3cHCount::FoundAndOpponentHasMoreLands => {
                let lands = |q: PlayerId| self.permanents(q).filter(|&x| self.types_of(x).land).count();
                let more = self.opponents(p).any(|q| lands(q) > lands(p));
                i32::from(self.lppa.found.is_some() && more)
            }
            W3cHCount::SuspendedAndOtherTimed => {
                let timed = |&x: &ObjId| self.obj(x).time_counters > 0;
                let suspended = self.exile.iter().filter(|&x| self.obj(*x).owner == p && timed(x));
                let others = self.permanents(p).filter(|&x| x != src && timed(&x));
                (suspended.count() + others.count()) as i32
            }
            W3cHCount::YouPutCounterOnCreatureThisTurn => {
                i32::from(self.turn > 0 && self.w3ch.put_on_creature_turn[p] == self.turn)
            }
            W3cHCount::OnSource(k) => self.w3ch_count_on(src, k),
            W3cHCount::OnSlot(s, k) => {
                Game::slot_object(item, legal, s).map_or(0, |x| self.w3ch_count_on(x, k))
            }
            W3cHCount::OnEventObject(k) => match item.extra {
                Some(x) if self.obj(x).zcc as i32 != item.amount => {
                    // It left, and may be back as a new object (CR 400.7): as it last was.
                    let last = self.w3ch.last.iter().find(|l| l.id == x);
                    last.map_or(0, |l| total(&l.counters, k))
                }
                Some(x) => self.w3ch_count_on(x, k),
                None => 0,
            },
            W3cHCount::SourcePower => {
                if self.obj(src).zone == Zone::Battlefield {
                    self.power(src)
                } else {
                    self.obj(src).last_power
                }
            }
            W3cHCount::Experience => self.grpd.experience[p] as i32,
            W3cHCount::Energy => self.players[p].energy.min(i32::MAX as u32) as i32,
            W3cHCount::RadOfThatPlayer => self
                .players_for(item, legal, Who::DefendingPlayer)
                .iter()
                .map(|&q| self.t8.rad[q].0)
                .sum(),
            W3cHCount::X => i32::from(item.x),
            W3cHCount::HalfXRoundedUp => (i32::from(item.x) + 1) / 2,
            W3cHCount::Removed => self.w3ch.removed,
            W3cHCount::EventAmount => item.amount,
            W3cHCount::Size(set) => self.w3ch_set(set, p, src).len() as i32,
            W3cHCount::CountersAmong(set, k) => self
                .w3ch_set(set, p, src)
                .into_iter()
                .map(|x| self.w3ch_count_on(x, k))
                .sum(),
            W3cHCount::ManaValueOfSlot(s) => Game::slot_object(item, legal, s)
                .map_or(0, |x| self.def_of(x).cost.mana_value().min(255) as i32),
            W3cHCount::AttackersPastQuestCounters => {
                let n = self.combat.as_ref().map_or(0, |c| c.attackers.len()) as i32;
                n - self.obj(src).quest
            }
            W3cHCount::CounterPutOnSourceThisTurn => {
                i32::from(self.turn > 0 && self.obj(src).counters_put_turn == self.turn)
            }
            W3cHCount::CreaturesEnteredUnderYouThisTurn => {
                let (turn, n) = self.creatures_entered[p];
                if turn == self.turn {
                    n as i32
                } else {
                    0
                }
            }
        }
    }

    /// `Condition::W3cHAtLeast`.
    pub(super) fn w3ch_condition(&self, c: W3cHCount, n: i32, p: PlayerId, src: ObjId) -> bool {
        self.w3ch_count(c, &Game::casting(src, p), &[]) >= n
    }

    // ---- putting, removing, moving ----

    /// `p` puts `n` counters of kind `k` on `id`, with the usual replacements and triggers.
    pub(super) fn w3ch_put(&mut self, p: PlayerId, id: ObjId, k: u8, n: i32) {
        if n <= 0 || self.obj(id).zone != Zone::Battlefield || self.cant_have_counters(id) {
            return;
        }
        if k == 0 {
            return self.add_counters(id, n);
        }
        if k == 14 {
            let n = self.w4c_doublers_effect_puts(p, id, n);
            return self.w4c_doublers_put_lore(p, id, n); // each chapter reached triggers (CR 715.2b)
        }
        let n = if self.w4cc2.on && k == 9 {
            self.w4c_counters2_own_puts(p, id, n) // Optimization Annex (game/w4c_counters2.rs)
        } else {
            self.w4c_doublers_effect_puts(p, id, n)
        };
        if n <= 0 {
            return; // an opponent's Vorinclex: half of one is none, for a keyword counter too
        }
        if self.w4cc2.on {
            self.w4c_counters2_put_again(p, id, k, n); // game/w4c_counters2.rs
        }
        let put = if k == 1 {
            let n = self.minus_counters_for(id, n);
            self.obj_mut(id).counters -= n;
            n
        } else if k >= w4c_counters2::W4C_COUNTERS2_NAMED {
            self.w4c_counters2_add_named(id, k, n);
            n
        } else if k >= FINALITY {
            let o = self.obj_mut(id);
            match k {
                FINALITY => o.finality = true,
                DECAYED => o.decayed = true,
                CORPSE => o.corpse_counter = true,
                _ => {
                    if let Some((w, _)) = Keywords::ALL.get((k - KEYWORD) as usize) {
                        o.keyword_counters = o.keyword_counters.with(*w);
                    }
                }
            }
            n
        } else {
            let before = self.obj(id).kind_counters;
            let put = (0..n).map(|_| self.add_counter_kind(id, k)).sum();
            if k == 9 {
                self.kind_counters_reached(id, before);
            }
            put
        };
        if put > 0 {
            self.counters_placed(p, put);
            self.counter_put_on(id);
        }
    }

    /// Whether a counter of kind `k` could be put on `id` (CR 122.5: otherwise it can't be moved
    /// there, and stays where it is).
    fn w3ch_can_take(&self, id: ObjId, k: u8) -> bool {
        self.obj(id).zone == Zone::Battlefield
            && !self.cant_have_counters(id)
            && !(k == 1 && self.cant_pay_minus_counters_on(id))
    }

    /// Takes up to `n` counters of kind `k` off `id`; how many came off.
    pub(super) fn w3ch_remove(&mut self, id: ObjId, k: u8, n: i32) -> i32 {
        let have = total(&self.w3ch_counters(id), W3cHKinds::One(k));
        let n = n.min(have);
        if n <= 0 {
            return 0;
        }
        let o = self.obj_mut(id);
        match k {
            0 => o.counters -= n,
            1 => o.counters += n,
            2 => o.stun -= n,
            3 => o.incubation -= n,
            4 => o.soul -= n,
            5 => o.revival -= n,
            6 => o.fellowship -= n,
            7 => o.bait -= n,
            8 => o.quest -= n,
            9 => o.kind_counters -= n,
            10 => o.slime -= n,
            11 => o.time_counters -= n as u8,
            12 => o.shield_counters -= n as u8,
            13 => o.loyalty -= n,
            14 => o.lore = o.lore.saturating_sub(small(n)),
            FINALITY => o.finality = false,
            DECAYED => o.decayed = false,
            CORPSE => o.corpse_counter = false,
            _ if k >= w4c_counters2::W4C_COUNTERS2_NAMED => self.w4c_counters2_add_named(id, k, -n),
            _ => {
                if let Some((w, _)) = Keywords::ALL.get((k - KEYWORD) as usize) {
                    let left = Keywords::ALL
                        .iter()
                        .filter(|(x, _)| x != w && o.keyword_counters.has(*x))
                        .fold(Keywords::NONE, |a, (x, _)| a.with(*x));
                    o.keyword_counters = left;
                }
            }
        }
        if self.w4cc2.on {
            self.w4c_counters2_removed(id, k, n); // game/w4c_counters2.rs
        }
        if k == 9 && n == have {
            let c = self.obj(id).controller;
            if self.counter_putter(c) == c {
                self.fire_source(id, When::W3cH(W3cHWhen::YouRemoveLastOwnCounter));
            }
        }
        // Vanishing: "When the last is removed, sacrifice it." (CR 702.63a), done at once as the
        // engine's own upkeep tick does it.
        if k == 11
            && n == have
            && self.def_of(id).vanishing > 0
            && self.obj(id).zone == Zone::Battlefield
            && !self.cant_be_sacrificed(id)
        {
            let p = self.obj(id).controller;
            self.move_to(id, Zone::Graveyard);
            self.sacrificed(id, p);
        }
        n
    }

    pub(super) fn w3ch_remove_kinds(&mut self, id: ObjId, kinds: W3cHKinds) -> i32 {
        let all = self.w3ch_counters(id);
        all.into_iter()
            .filter(|(k, _)| kinds.has(*k))
            .map(|(k, n)| self.w3ch_remove(id, k, n))
            .sum()
    }

    /// Player `q` loses every counter they have (CR 122.1: poison, energy, experience, rad).
    fn w3ch_remove_all_from_player(&mut self, q: PlayerId) -> i32 {
        let n = self.players[q].poison
            + self.players[q].energy as i32
            + self.grpd.experience[q] as i32
            + self.t8.rad[q].0;
        self.players[q].poison = 0;
        self.players[q].energy = 0;
        self.grpd.experience[q] = 0;
        self.t8.rad[q].0 = 0;
        n
    }

    /// `p` moves `n` counters of kind `k` from `a` onto `b` (CR 122.5); how many moved.
    fn w3ch_move(&mut self, p: PlayerId, a: ObjId, b: ObjId, k: u8, n: i32) -> i32 {
        if a == b || self.obj(a).zone != Zone::Battlefield || !self.w3ch_can_take(b, k) {
            return 0;
        }
        let n = self.w3ch_remove(a, k, n);
        self.w3ch_put(p, b, k, n);
        n
    }

    /// The permanents `from` names, for a removal.
    fn w3ch_from(&self, from: W3cHFrom, item: &StackItem, legal: &[bool]) -> Vec<ObjId> {
        let v = match from {
            W3cHFrom::Source => vec![item.source],
            W3cHFrom::Slot(s) => Game::slot_object(item, legal, s).into_iter().collect(),
            W3cHFrom::Among(set) => self.w3ch_set(set, item.controller, item.source),
            // The same object still (CR 400.7), as `DestroyEventObject`.
            W3cHFrom::EventObject => item
                .extra
                .into_iter()
                .filter(|&x| self.obj(x).zcc as i32 == item.amount)
                .collect(),
            W3cHFrom::Attached => self
                .obj(item.source)
                .attached_to
                .map(|a| a.0)
                .into_iter()
                .collect(),
        };
        v.into_iter()
            .filter(|&x| self.obj(x).zone == Zone::Battlefield)
            .collect()
    }

    // ---- the choice ----

    fn w3ch_start(&mut self, k: W3cHPick) {
        self.w3ch.pick = Some(k);
        self.w3ch_next();
    }

    fn w3ch_ask(&mut self) {
        let Some(k) = self.w3ch.pick.as_ref() else {
            return;
        };
        let (source, player) = (k.at.unwrap_or(k.src), k.player);
        let named = k.at.is_some() || k.from.len() == 1;
        let source = match k.op {
            W3cHOp::Remove | W3cHOp::MoveTo(_) | W3cHOp::Cost { .. } | W3cHOp::CostAmong { .. } if named => {
                k.at.or(k.from.first().copied()).unwrap_or(source)
            }
            _ => source,
        };
        let ask = match k.op {
            W3cHOp::Remove if named => W3cHAsk::RemoveKind,
            W3cHOp::Remove => W3cHAsk::RemoveFrom,
            W3cHOp::MoveTo(_) if named && k.by_number => W3cHAsk::MoveHowMany,
            W3cHOp::MoveTo(_) if named => W3cHAsk::MoveKind,
            W3cHOp::CostAmong { .. } if !named => W3cHAsk::CostFrom,
            W3cHOp::MoveTo(_) => W3cHAsk::MoveFrom,
            W3cHOp::Cost { .. } | W3cHOp::CostAmong { .. } => W3cHAsk::CostKind,
            W3cHOp::PutChoice(_) => W3cHAsk::PutKind,
            W3cHOp::PutOn(_) => W3cHAsk::PutOn,
            W3cHOp::PutOrRemove => W3cHAsk::PutOrRemove,
            W3cHOp::Energy(_) => W3cHAsk::EnergyAmount,
            W3cHOp::PayEnergy(..) => W3cHAsk::PayEnergy,
            W3cHOp::May(_) => W3cHAsk::May,
        };
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W3cHPick(ask),
            },
        );
    }

    /// The counters still on offer on `id`: (kind, how many).
    fn w3ch_offer(&self, k: &W3cHPick, id: ObjId) -> Vec<(u8, i32)> {
        if (k.by_number || k.one_each) && k.chosen.iter().any(|c| c.0 == id) {
            return Vec::new();
        }
        self.w3ch_counters(id)
            .into_iter()
            .filter(|(c, _)| k.kinds.has(*c))
            .filter(|(c, _)| !matches!(k.op, W3cHOp::MoveTo(b) if b == id || !self.w3ch_can_take(b, *c)))
            .map(|(c, n)| {
                let gone: i32 = k
                    .chosen
                    .iter()
                    .filter(|e| e.0 == id && e.1 == c)
                    .map(|e| e.2)
                    .sum();
                (c, n - gone)
            })
            .filter(|(_, n)| *n > 0)
            .collect()
    }

    /// Asks the next question, answering by itself only when there is nothing to choose.
    fn w3ch_next(&mut self) {
        loop {
            let Some(k) = self.w3ch.pick.clone() else {
                return;
            };
            if !matches!(
                k.op,
                W3cHOp::Remove | W3cHOp::MoveTo(_) | W3cHOp::Cost { .. } | W3cHOp::CostAmong { .. }
            ) {
                return self.w3ch_ask();
            }
            let offers: Vec<(ObjId, Vec<(u8, i32)>)> = k
                .from
                .iter()
                .map(|&x| (x, self.w3ch_offer(&k, x)))
                .filter(|(_, o)| !o.is_empty())
                .collect();
            if k.left <= 0 || offers.is_empty() {
                return self.w3ch_done();
            }
            if k.may_stop {
                return self.w3ch_ask();
            }
            // No choice left: one kind on one permanent, or everything there is.
            let all: i32 = offers.iter().flat_map(|o| &o.1).map(|e| e.1).sum();
            let single = offers.len() == 1 && offers[0].1.len() == 1;
            if !single && all > k.left {
                return self.w3ch_ask();
            }
            if let Some(k) = self.w3ch.pick.as_mut() {
                for (x, o) in offers {
                    for (c, n) in o {
                        let n = n.min(k.left);
                        k.left -= n;
                        k.chosen.push((x, c, n));
                    }
                }
                k.left = 0;
            }
        }
    }

    /// `LpPbWhy::W3cHPick`'s answers.
    pub(super) fn w3ch_legal(&self) -> Vec<Action> {
        let Some(k) = self.w3ch.pick.as_ref() else {
            return vec![Action::No];
        };
        match k.op {
            W3cHOp::PutChoice(_) => {
                return (0..k.options.len()).map(|i| Action::Mode(i as u8)).collect();
            }
            W3cHOp::Energy(_) => {
                let mut v: Vec<Action> = (1..=k.left.min(255)).map(|i| Action::Mode(i as u8)).collect();
                v.push(Action::No);
                return v;
            }
            W3cHOp::May(_) | W3cHOp::PayEnergy(..) => return vec![Action::Yes, Action::No],
            W3cHOp::PutOn(_) => return k.from.iter().map(|&x| Action::Pick(x)).collect(),
            W3cHOp::PutOrRemove => {
                let mut v = vec![Action::Mode(0)];
                if self.w3ch_count_on(k.src, W3cHKinds::OWN) > 0 {
                    v.push(Action::Mode(1));
                }
                v.push(Action::No);
                return v;
            }
            _ => {}
        }
        let mut v = Vec::new();
        let at = k.at.or(match k.from[..] {
            [one] => Some(one),
            _ => None,
        });
        match at {
            Some(x) if k.by_number => {
                let n: i32 = self.w3ch_offer(k, x).iter().map(|e| e.1).sum();
                v.extend((1..=n.min(k.left).min(255)).map(|i| Action::Mode(i as u8)));
            }
            Some(x) => v.extend(self.w3ch_offer(k, x).iter().map(|e| Action::Mode(e.0))),
            None => v.extend(
                k.from
                    .iter()
                    .filter(|&&x| !self.w3ch_offer(k, x).is_empty())
                    .map(|&x| Action::Pick(x)),
            ),
        }
        if (k.may_stop && k.at.is_none()) || v.is_empty() {
            v.push(Action::No);
        }
        v
    }

    pub(super) fn w3ch_decide(&mut self, a: Action) {
        let Some(k) = self.w3ch.pick.clone() else {
            return;
        };
        match (k.op, a) {
            (W3cHOp::PutChoice(x), Action::Mode(i)) => {
                self.w3ch.pick = None;
                if let Some(&c) = k.options.get(i as usize) {
                    self.w3ch_put(k.player, x, c, 1);
                }
            }
            (W3cHOp::Energy(then), a) => {
                self.w3ch.pick = None;
                self.w3ch.removed = 0;
                if let Action::Mode(n) = a {
                    self.w3ch_pay_energy(k.player, i32::from(n));
                    self.w3ch_queue(then);
                }
            }
            (W3cHOp::PutOrRemove, a) => {
                self.w3ch.pick = None;
                match a {
                    Action::Mode(0) => self.w3ch_put(k.player, k.src, 9, 1),
                    Action::Mode(_) => {
                        self.w3ch_remove(k.src, 9, 1);
                    }
                    _ => {}
                }
            }
            (W3cHOp::PutOn(n), Action::Pick(x)) => {
                self.w3ch.pick = None;
                self.w3ch_put(k.player, x, 0, n);
            }
            (W3cHOp::May(then), a) => {
                self.w3ch.pick = None;
                if a == Action::Yes {
                    self.w3ch_queue(then);
                }
            }
            (W3cHOp::PayEnergy(n, then), a) => {
                self.w3ch.pick = None;
                self.w3ch.removed = 0;
                if a == Action::Yes {
                    self.w3ch_pay_energy(k.player, n);
                    self.w3ch_queue(then);
                }
            }
            (_, Action::Pick(x)) => {
                let offer = self.w3ch_offer(&k, x);
                if let Some(k) = self.w3ch.pick.as_mut() {
                    match offer[..] {
                        [(c, _)] if !k.by_number => {
                            k.chosen.push((x, c, 1));
                            k.left -= 1;
                        }
                        _ => {
                            k.at = Some(x);
                            return self.w3ch_ask();
                        }
                    }
                }
                self.w3ch_next();
            }
            (_, Action::Mode(m)) => {
                let Some(x) = k.at.or(k.from.first().copied()) else {
                    return;
                };
                let offer = self.w3ch_offer(&k, x);
                if let Some(k) = self.w3ch.pick.as_mut() {
                    k.at = None;
                    let (c, n) = match offer.first() {
                        Some(&(c, _)) if k.by_number => (c, i32::from(m)),
                        _ => (m, 1),
                    };
                    k.chosen.push((x, c, n));
                    k.left -= n;
                }
                self.w3ch_next();
            }
            _ => self.w3ch_done(),
        }
    }

    /// The counters are chosen: remove or move them all at once.
    fn w3ch_done(&mut self) {
        let Some(k) = self.w3ch.pick.take() else {
            return;
        };
        let mut n = 0;
        match k.op {
            W3cHOp::Remove => {
                for (x, c, m) in k.chosen {
                    n += self.w3ch_remove(x, c, m);
                }
            }
            W3cHOp::MoveTo(b) => {
                // One event per kind: "whenever one or more counters are put on" sees them together.
                let mut kinds: Vec<(u8, i32)> = Vec::new();
                for (x, c, m) in k.chosen {
                    if !self.w3ch_can_take(b, c) {
                        continue;
                    }
                    let m = self.w3ch_remove(x, c, m);
                    n += m;
                    match kinds.iter_mut().find(|e| e.0 == c) {
                        Some(e) => e.1 += m,
                        None => kinds.push((c, m)),
                    }
                }
                for (c, m) in kinds {
                    self.w3ch_put(k.player, b, c, m);
                }
            }
            W3cHOp::Cost { n, victim } => {
                self.w3ch.cost_kind = k.chosen.first().map(|c| c.1);
                return self.activate(k.player, k.src, n, Some(victim));
            }
            W3cHOp::CostAmong { n } => {
                self.w3ch.cost_among = k.chosen;
                return self.activate(k.player, k.src, n, None);
            }
            _ => {}
        }
        self.w3ch.removed = n;
    }

    /// Whether the choice in progress is a cost being paid outside a resolution.
    pub(super) fn w3ch_paying_cost(&self) -> bool {
        matches!(
            self.w3ch.pick.as_ref().map(|k| k.op),
            Some(W3cHOp::Cost { .. } | W3cHOp::CostAmong { .. })
        )
    }

    fn w3ch_pay_energy(&mut self, p: PlayerId, n: i32) {
        let n = (n.max(0) as u32).min(self.players[p].energy);
        self.players[p].energy -= n; // CR 107.14
        self.w3ch.removed = n as i32;
    }

    /// Runs `effects` next in the resolution.
    fn w3ch_queue(&mut self, effects: &'static [Effect]) {
        if let Some(r) = self.resolving.as_mut() {
            for e in effects.iter().rev() {
                r.remaining.push_front(*e);
            }
        }
    }

    // ---- effects ----

    pub(super) fn w3ch_effect(&mut self, item: &StackItem, legal: &[bool], e: W3cHEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W3cHEffect::With { count, e } => {
                let n = self.w3ch_count(count, item, legal);
                if n <= 0 {
                    return;
                }
                let item = StackItem {
                    x: small(n),
                    amount: n,
                    ..item.clone()
                };
                self.run_effect(&item, legal, with_amount(*e, n));
            }
            W3cHEffect::Tokens {
                count,
                def,
                attacking,
            } => {
                let n = small(self.w3ch_count(count, item, legal));
                if n > 0 {
                    let e = if attacking {
                        Effect::CreateTokensTappedAndAttacking { def, n }
                    } else {
                        Effect::CreateToken {
                            who: Who::You,
                            def,
                            n,
                        }
                    };
                    self.run_effect(item, legal, e);
                }
            }
            W3cHEffect::ThatPlayerLoses => {
                for q in self.players_for(item, legal, Who::ThatPlayer) {
                    if !self.g5_cant_lose(q) && !self.players[q].lost && !self.has_left(q) {
                        self.lose_game_now(q);
                    }
                }
            }
            W3cHEffect::GameIsDraw => {
                self.result = Some(Outcome::Draw);
                self.pending = Pending::GameOver;
            }
            W3cHEffect::AtEndOfCombat(n) => self.w3ch.end_of_combat.push((src, n, p)),
            W3cHEffect::PutOnChosen { set, count } => {
                let n = self.w3ch_count(count, item, legal);
                let from = self.w3ch_set(set, p, src);
                match from[..] {
                    _ if n <= 0 => {}
                    [] => {}
                    [x] => self.w3ch_put(p, x, 0, n),
                    _ => {
                        let mut k = W3cHPick::new(W3cHOp::PutOn(n), src, p);
                        k.from = from;
                        self.w3ch_start(k);
                    }
                }
            }
            W3cHEffect::PutFound { battlefield } => {
                if let Some(c) = self.lppa.found.take() {
                    if self.obj(c).zone != Zone::Library {
                    } else if battlefield {
                        self.move_to(c, Zone::Battlefield);
                        self.obj_mut(c).tapped = true;
                    } else {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            W3cHEffect::ExileSourceSuspended(n) => {
                if self.obj(src).zone == Zone::Graveyard && !self.is_token(src) {
                    self.move_to(src, Zone::Exile);
                    if self.obj(src).zone == Zone::Exile {
                        self.obj_mut(src).time_counters = n;
                    }
                }
            }
            W3cHEffect::TokenWithCounters { def, count } => {
                let n = small(self.w3ch_count(count, item, legal));
                let e = crate::effect::GrowPcEffect::TokenWithCounters { def, n };
                self.run_effect(item, legal, Effect::GrowPc(e));
            }
            W3cHEffect::ActiveMayPutOrRemoveOwn => {
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    self.w3ch_start(W3cHPick::new(W3cHOp::PutOrRemove, src, self.active));
                }
            }
            W3cHEffect::SacrificeSourceThen(n) => {
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    self.run_effect(item, legal, Effect::SacrificeSource);
                    if self.obj(src).zone != Zone::Battlefield {
                        self.run_effect(item, legal, Effect::Reflexive(n));
                    }
                }
            }
            W3cHEffect::ReflexiveAbout { slot, trigger } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let zcc = self.obj(x).zcc;
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(trigger),
                        extra: Some(x),
                        source_zcc: None,
                        amount: zcc as i32,
                        ..Game::casting(src, p)
                    });
                }
            }
            W3cHEffect::DestroyEventObject => {
                if let Some(x) = item.extra {
                    // The same object still (CR 400.7).
                    if self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc as i32 == item.amount {
                        self.destroy(x);
                    }
                }
            }
            W3cHEffect::ExileAllTokens => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.is_token(x))
                    .collect();
                for x in all {
                    self.move_to(x, Zone::Exile);
                }
            }
            W3cHEffect::ShuffleHandAndGraveyardThenDraw(n) => {
                let q = &self.players[p];
                let cards: Vec<ObjId> = q.hand.iter().chain(q.graveyard.iter()).copied().collect();
                for c in cards {
                    self.move_to(c, Zone::Library);
                }
                self.shuffle_library(p);
                self.run_effect(item, legal, Effect::Draw { who: Who::You, n });
            }
            W3cHEffect::Repeat { count, e } => {
                let n = self.w3ch_count(count, item, legal);
                if let Some(r) = self.resolving.as_mut() {
                    for _ in 0..n {
                        r.remaining.push_front(*e);
                    }
                }
            }
            W3cHEffect::If {
                count,
                at_least,
                then,
                otherwise,
            } => {
                let yes = self.w3ch_count(count, item, legal) >= at_least;
                self.w3ch_queue(if yes { then } else { otherwise });
            }
            W3cHEffect::May {
                count,
                at_least,
                then,
            } => {
                if self.w3ch_count(count, item, legal) >= at_least {
                    self.w3ch_start(W3cHPick::new(W3cHOp::May(then), src, p));
                }
            }
            W3cHEffect::MayPayEnergy { n, then } => {
                let n = self.w3ch_count(n, item, legal).max(0);
                if self.players[p].energy >= n as u32 {
                    self.w3ch_start(W3cHPick::new(W3cHOp::PayEnergy(n, then), src, p));
                }
            }
            W3cHEffect::MayPayAnyEnergy { then } => {
                self.w3ch.removed = 0;
                let have = self.players[p].energy.min(255) as i32;
                if have > 0 {
                    let mut k = W3cHPick::new(W3cHOp::Energy(then), src, p);
                    k.left = have;
                    self.w3ch_start(k);
                }
            }
            W3cHEffect::Put { on, kind, n } => {
                if let Some(k) = kind.code() {
                    for x in self.w3ch_from(on, item, legal) {
                        self.w3ch_put(p, x, k, n);
                    }
                }
            }
            W3cHEffect::PutChoice { on, kinds } => {
                if let Some(&x) = self.w3ch_from(on, item, legal).first() {
                    let mut k = W3cHPick::new(W3cHOp::PutChoice(x), src, p);
                    k.options = kinds.iter().filter_map(|k| k.code()).collect();
                    self.w3ch_start(k);
                }
            }
            W3cHEffect::PutEach { set, n, untap } => {
                for x in self.w3ch_set(set, p, src) {
                    self.add_counters(x, n);
                    if untap {
                        self.untap_by_effect(x);
                    }
                }
            }
            W3cHEffect::PumpEach {
                set,
                power,
                toughness,
                keywords,
            } => {
                for x in self.w3ch_set(set, p, src) {
                    let zcc = self.obj(x).zcc;
                    self.until_eot.push(Modifier {
                        obj: x,
                        zcc,
                        power,
                        toughness,
                        keywords,
                        dies: None,
                    });
                }
            }
            W3cHEffect::RemoveAll { from, kinds } => {
                self.w3ch.removed = 0;
                if let W3cHFrom::Slot(s) = from {
                    if let (Some(&Chosen::Player(q)), Some(true)) =
                        (item.targets.get(s as usize), legal.get(s as usize))
                    {
                        self.w3ch.removed = self.w3ch_remove_all_from_player(q);
                        return;
                    }
                }
                let mut n = 0;
                for x in self.w3ch_from(from, item, legal) {
                    n += self.w3ch_remove_kinds(x, kinds);
                }
                self.w3ch.removed = n;
            }
            W3cHEffect::Remove {
                from,
                kinds,
                n,
                up_to,
            } => {
                self.w3ch.removed = 0;
                let mut k = W3cHPick::new(W3cHOp::Remove, src, p);
                k.from = self.w3ch_from(from, item, legal);
                k.kinds = kinds;
                k.left = i32::from(n);
                k.may_stop = up_to;
                self.w3ch_start(k);
            }
            W3cHEffect::RemoveOneFromEachOfAny { set, kinds } => {
                // Chosen one permanent at a time, at most one counter each.
                self.w3ch.removed = 0;
                let mut k = W3cHPick::new(W3cHOp::Remove, src, p);
                k.from = self.w3ch_set(set, p, src);
                k.kinds = kinds;
                k.left = i32::MAX;
                k.may_stop = true;
                k.one_each = true;
                self.w3ch_start(k);
            }
            W3cHEffect::RemoveAllBut { kinds, keep } => {
                self.w3ch.removed = 0;
                let extra = self.w3ch_count_on(src, kinds) - keep;
                if let (Some(k), true) = (kinds.code(), self.obj(src).zone == Zone::Battlefield) {
                    self.w3ch.removed = self.w3ch_remove(src, k, extra);
                }
            }
            W3cHEffect::MoveAll { from, to } => {
                self.w3ch.removed = 0;
                if let (Some(a), Some(b)) = (
                    Game::slot_object(item, legal, from),
                    Game::slot_object(item, legal, to),
                ) {
                    let mut n = 0;
                    for (k, m) in self.w3ch_counters(a) {
                        n += self.w3ch_move(p, a, b, k, m);
                    }
                    self.w3ch.removed = n;
                }
            }
            W3cHEffect::MoveAnyOntoSource { set, kind } => {
                self.w3ch.removed = 0;
                if self.obj(src).zone != Zone::Battlefield {
                    return;
                }
                let mut k = W3cHPick::new(W3cHOp::MoveTo(src), src, p);
                k.from = self.w3ch_set(set, p, src);
                k.from.retain(|&x| x != src);
                k.kinds = kind;
                k.left = i32::MAX;
                k.may_stop = true;
                k.by_number = true;
                self.w3ch_start(k);
            }
            W3cHEffect::MoveOneFromSource { kind, to, becomes } => {
                self.w3ch.removed = 0;
                if let (Some(k), Some(k2), Some(b)) =
                    (kind.code(), becomes.code(), Game::slot_object(item, legal, to))
                {
                    if b != src && self.obj(src).zone == Zone::Battlefield && self.w3ch_can_take(b, k2) {
                        self.w3ch.removed = self.w3ch_remove(src, k, 1);
                        self.w3ch_put(p, b, k2, self.w3ch.removed);
                    }
                }
            }
            W3cHEffect::DoubleEachKind { on } => {
                for x in self.w3ch_from(on, item, legal) {
                    for (k, n) in self.w3ch_counters(x) {
                        self.w3ch_put(p, x, k, n);
                    }
                }
            }
            W3cHEffect::DoubleYourOwn => {
                // Each kind a player can have (CR 122.1): poison, energy, experience, rad.
                let n = self.w4c_doublers_player_puts(p, p, self.players[p].poison);
                self.gain_poison(p, n, Some(src));
                let energy = self.w4c_doublers_player_puts(p, p, self.players[p].energy as i32);
                self.players[p].energy += energy.max(0) as u32;
                let exp = self.w4c_doublers_player_puts(p, p, self.grpd.experience[p] as i32);
                self.grpd.experience[p] += exp.max(0) as u32;
                let rad = self.w4c_doublers_player_puts(p, p, self.t8.rad[p].0);
                self.t8.rad[p].0 += rad.max(0);
                self.counters_placed(p, n + energy + exp + rad);
            }
        }
    }

    // ---- costs ----

    /// Whether `p` could pay the counters `c` asks of the source `id`.
    pub(super) fn w3ch_cost_ok(&self, p: PlayerId, id: ObjId, c: &crate::card::W3cHCost) -> bool {
        c.remove
            .is_none_or(|(k, n)| total(&self.w3ch_counters(id), k) >= i32::from(n))
            && (!c.from_chosen() || !self.w3ch_cost_from(p, id, c).is_empty())
            && (c.among_creatures == 0 || self.w3ch_among_creatures(p) >= i32::from(c.among_creatures))
    }

    /// How many counters are on creatures `p` controls.
    fn w3ch_among_creatures(&self, p: PlayerId) -> i32 {
        let on = |x: ObjId| total(&self.w3ch_counters(x), W3cHKinds::Any);
        self.creatures(p).map(on).sum()
    }

    /// Activating ability `n` of `id`, whose cost removes counters from among creatures: the player
    /// names them first.
    pub(super) fn w3ch_activate_among(&mut self, p: PlayerId, id: ObjId, n: usize) {
        let mut k = W3cHPick::new(W3cHOp::CostAmong { n }, id, p);
        k.from = self.creatures(p).collect();
        k.left = i32::from(self.activated_of(id, n).w3c_h.among_creatures);
        self.w3ch_start(k);
    }

    /// `p` moves any number of counters, of any kinds, from the permanents `from` onto `to`.
    pub(super) fn w3ch_move_any_onto(&mut self, p: PlayerId, to: ObjId, from: Vec<ObjId>) {
        let mut k = W3cHPick::new(W3cHOp::MoveTo(to), to, p);
        k.from = from;
        k.left = i32::MAX;
        k.may_stop = true;
        self.w3ch_start(k);
    }

    /// Every counter `id` had as it last left the battlefield.
    pub(super) fn w3ch_last_counters(&self, id: ObjId) -> Vec<(u8, i32)> {
        let last = self.w3ch.last.iter().find(|l| l.id == id);
        last.map_or(Vec::new(), |l| l.counters.clone())
    }

    /// The permanents a counter can come off for `c`: any `p` controls, or other creatures.
    pub(super) fn w3ch_cost_from(&self, p: PlayerId, id: ObjId, c: &crate::card::W3cHCost) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| c.from_any_permanent || (x != id && self.types_of(x).creature))
            .filter(|&x| !self.w3ch_counters(x).is_empty())
            .collect()
    }

    /// The Xs `c` can be paid with: the counters to remove, or the energy to pay.
    pub(super) fn w3ch_cost_xs(&self, p: PlayerId, id: ObjId, n: usize) -> Vec<u8> {
        let c = self.activated_of(id, n).w3c_h;
        // Removing none from a mana ability adds no mana, so that isn't offered.
        let least = u8::from(self.is_mana_ability(id, n));
        if let Some(k) = c.remove_x {
            (least..=small(total(&self.w3ch_counters(id), k)).min(99)).collect()
        } else if let Some(k) = c.remove_all {
            vec![small(total(&self.w3ch_counters(id), k))]
        } else if c.energy_x {
            (least..=self.players[p].energy.min(99) as u8).collect()
        } else {
            Vec::new()
        }
    }

    /// How much less the ability costs (Exploding Barrel).
    pub(super) fn w3ch_cost_less(&self, id: ObjId, c: &crate::card::W3cHCost) -> u8 {
        c.less_per.map_or(0, |k| small(total(&self.w3ch_counters(id), k)))
    }

    /// Pays the counters and energy of an ability's cost.
    pub(super) fn w3ch_pay(
        &mut self,
        p: PlayerId,
        id: ObjId,
        c: &crate::card::W3cHCost,
        victim: Option<ObjId>,
        x: u8,
    ) {
        if let Some((k, n)) = c.remove.and_then(|(k, n)| Some((k.code()?, n))) {
            self.w3ch_remove(id, k, i32::from(n));
        }
        if let Some(k) = c.remove_x.or(c.remove_all).and_then(|k| k.code()) {
            self.w3ch_remove(id, k, i32::from(x));
        }
        if c.energy_x {
            self.w3ch_pay_energy(p, i32::from(x));
        }
        for (x, k, m) in std::mem::take(&mut self.w3ch.cost_among) {
            self.w3ch_remove(x, k, m);
        }
        if let (true, Some(v)) = (c.from_chosen(), victim) {
            let k = self
                .w3ch
                .cost_kind
                .take()
                .or_else(|| self.w3ch_counters(v).first().map(|e| e.0));
            if let Some(k) = k {
                self.w3ch_remove(v, k, 1);
            }
        }
    }

    /// Activating ability `n` of `id` by removing a counter from the creature `victim`: with several
    /// kinds on it the player names the one first.
    pub(super) fn w3ch_activate_from(&mut self, p: PlayerId, id: ObjId, n: usize, victim: ObjId) {
        self.w3ch.cost_kind = None;
        let mut k = W3cHPick::new(W3cHOp::Cost { n, victim }, id, p);
        k.from = vec![victim];
        self.w3ch_start(k);
    }

    // ---- events ----

    /// `id` is about to leave the battlefield (`Game::move_to`): remember its counters.
    pub(super) fn w3ch_leaving(&mut self, id: ObjId) {
        let l = W3cHLast {
            id,
            counters: self.w3ch_counters(id),
            creature: self.types_of(id).creature,
            lost_abilities: self.lost_abilities(id) || self.obj(id).face_down,
        };
        self.w3ch.last.retain(|e| e.id != id);
        self.w3ch.last.push(l);
        if self.def_of(id).lp_pb.w3c_h.on {
            self.obj_mut(id).kind_counters = 0; // CR 122.2: they cease to exist
        }
    }

    /// `id` left the battlefield (`Game::zone_triggers_once`), last controlled by `was`.
    pub(super) fn w3ch_left(&mut self, id: ObjId, to: Zone, was: PlayerId) {
        let Some(l) = self.w3ch.last.iter().find(|l| l.id == id).cloned() else {
            return;
        };
        let mut watchers: Vec<ObjId> = self.battlefield.clone();
        watchers.push(id); // it sees itself leave (CR 603.10a)
        for x in watchers {
            let own = x == id;
            if (own && l.lost_abilities) || (!own && self.lost_abilities(x)) {
                continue;
            }
            let p = if own { was } else { self.obj(x).controller };
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                let (kinds, hit) = match w {
                    When::W3cH(W3cHWhen::CreatureDiesWith {
                        whose,
                        nontoken,
                        kinds,
                    }) => (
                        kinds,
                        l.creature
                            && to == Zone::Graveyard
                            && Game::controller_ok(whose, p, was)
                            && !(nontoken && self.is_token(id)),
                    ),
                    When::W3cH(W3cHWhen::AnotherPermanentYouControlLeavesWithCounters) => {
                        (W3cHKinds::Any, !own && was == p)
                    }
                    _ => continue,
                };
                let count = total(&l.counters, kinds);
                if hit && count > 0 {
                    let before = self.triggered.len();
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(id),
                        amount: count,
                        x: small(count),
                        ..Game::casting(x, p)
                    });
                    self.fill_triggering(before, id);
                }
            }
        }
    }

    /// Each creature in `hits` dealt that much combat damage to a player.
    pub(super) fn w3ch_hits(&mut self, hits: &[(ObjId, i32)]) {
        for &(a, amount) in hits {
            if amount > 0 {
                let before = self.triggered.len();
                let w = When::W3cH(W3cHWhen::YourCreatureHitsPlayer);
                self.fire(self.obj(a).controller, w, None);
                let zcc = self.obj(a).zcc as i32;
                for t in &mut self.triggered[before..] {
                    t.extra = Some(a);
                    t.amount = zcc; // which object it was
                }
            }
        }
    }

    /// `p` cast the instant or sorcery spell `card`.
    pub(super) fn w3ch_cast(&mut self, p: PlayerId, card: ObjId) {
        let Some(item) = self.items.iter().rev().find(|i| i.source == card).cloned() else {
            return;
        };
        // CR 202.3e: on the stack X is the value chosen.
        let cost = self.cast_mana_cost(&item);
        let mv = (cost.mana_value() + u32::from(cost.x) * u32::from(item.x)) as i32;
        let before = self.triggered.len();
        if mv > self.grpd.experience[p] as i32 {
            let w = When::W3cH(W3cHWhen::YouCastInstantOrSorceryPastExperience);
            self.fire(p, w, None);
        }
        for q in self.seats().collect::<Vec<_>>() {
            self.fire(q, When::W3cH(W3cHWhen::PlayerCastsInstantOrSorcery), None);
        }
        for t in &mut self.triggered[before..] {
            t.amount = mv;
            t.extra = Some(card);
        }
    }

    /// `id` entered under `c`'s control.
    pub(super) fn w3ch_entered(&mut self, c: PlayerId, id: ObjId) {
        let before = self.triggered.len();
        let t = self.types_of(id);
        if t.planeswalker {
            self.fire(c, When::W3cH(W3cHWhen::PlaneswalkerYouControlEnters), None);
            self.fill_triggering(before, id);
        }
        if t.artifact || self.has_subtype(id, "Artificer") {
            let w = When::W3cH(W3cHWhen::ArtifactOrArtificerYouControlEnters);
            self.fire(c, w, None);
        }
    }

    /// Attackers were declared: "whenever a creature you control with a counter on it attacks".
    pub(super) fn w3ch_attackers_declared(&mut self) {
        self.w3ch.phantom_hit.clear();
        let p = self.active;
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        for a in attackers {
            for x in self.permanents(p).collect::<Vec<_>>() {
                if self.lost_abilities(x) {
                    continue;
                }
                let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
                for (n, w) in whens.into_iter().enumerate() {
                    let hit = match w {
                        When::W3cH(W3cHWhen::YourCreatureWithAttacks(k)) => self.w3ch_count_on(a, k) > 0,
                        When::W3cH(W3cHWhen::YourArtifactCreatureAttacks) => self.types_of(a).artifact,
                        _ => false,
                    };
                    if hit {
                        let before = self.triggered.len();
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            extra: Some(a),
                            ..Game::casting(x, p)
                        });
                        self.fill_triggering(before, a);
                    }
                }
            }
        }
    }

    /// `p` put one or more counters on the creature `id`.
    pub(super) fn w3ch_put_on_creature(&mut self, p: PlayerId, id: ObjId) {
        self.w3ch.put_on_creature_turn[p] = self.turn;
        if self.obj(id).controller != p {
            return;
        }
        let w = When::W3cH(W3cHWhen::YouPutCounterOnYourCreatureOnceEachTurn);
        let before = self.triggered.len();
        self.fire(p, w, None);
        let turn = self.turn;
        let new: Vec<StackItem> = self.triggered.drain(before..).collect();
        for t in new {
            if self.obj(t.source).once_each_turn != turn {
                self.obj_mut(t.source).once_each_turn = turn;
                self.triggered.push(t);
            }
        }
    }

    /// The end of combat step begins: this lane's delayed triggers (CR 511.2, 603.7).
    pub(super) fn w3ch_end_of_combat(&mut self) {
        for (s, n, p) in std::mem::take(&mut self.w3ch.end_of_combat) {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(s, p)
            });
        }
    }

    /// `n` +1/+1 counters were just put on the creature `id`, all at once: "whenever you put one or
    /// more +1/+1 counters on a creature you control".
    pub(super) fn w3ch_plus_put(&mut self, id: ObjId, n: i32) {
        let c = self.obj(id).controller;
        if self.counter_putter(c) != c {
            return;
        }
        let before = self.triggered.len();
        self.fire(c, When::W3cH(W3cHWhen::YouPutPlusCountersOnYourCreature), None);
        for t in &mut self.triggered[before..] {
            t.amount = n;
            t.extra = Some(id);
        }
    }

    // ---- entering, combat, damage ----

    /// The counters `id` enters with (CR 614.1c), from its own text; the +1/+1 ones are returned.
    pub(super) fn w3ch_enters(&mut self, id: ObjId, from: Zone) -> i32 {
        let x = self.def_of(id).lp_pb.w3c_h.clone();
        let p = self.obj(id).controller;
        if let Some((k, n)) = x.enters_with {
            if let Some(k) = k.code() {
                self.w3ch_put(p, id, k, i32::from(n));
            }
        }
        let from_hand = from == Zone::Stack && self.obj(id).from_hand;
        if let Some(k) = x.enters_with_if_cast_from_hand.and_then(|k| k.code()) {
            if from_hand {
                self.w3ch_put(p, id, k, 1);
            }
        }
        let mut plus = 0;
        if !from_hand {
            plus += i32::from(x.enters_plus_unless_cast_from_hand);
        }
        if x.enters_taking_all_counters {
            let all = self.battlefield.clone();
            for y in all.into_iter().filter(|&y| y != id) {
                plus += self.w3ch_remove_kinds(y, W3cHKinds::Any);
            }
        }
        plus
    }

    /// "This creature can't be blocked as long as defending player has a rad counter." The blocker's
    /// controller is the defending player.
    pub(super) fn w3ch_unblockable(&self, blocker: ObjId, attacker: ObjId) -> bool {
        self.def_of(attacker).lp_pb.w3c_h.unblockable_if_defender_has_rad
            && self.t8.rad[self.obj(blocker).controller].0 > 0
            && !self.lost_abilities(attacker)
    }

    /// "If damage would be dealt to this creature, prevent that damage. Remove a +1/+1 counter from
    /// this creature." Combat damage dealt at the same time removes one counter in all.
    pub(super) fn w3ch_phantom(&mut self, id: ObjId) -> bool {
        if !self.def_of(id).lp_pb.w3c_h.phantom
            || self.obj(id).zone != Zone::Battlefield
            || self.lost_abilities(id)
        {
            return false;
        }
        if self.in_combat_damage {
            let hit = (id, self.obj(id).zcc, self.step);
            if self.w3ch.phantom_hit.contains(&hit) {
                return true;
            }
            self.w3ch.phantom_hit.push(hit);
        }
        self.w3ch_remove(id, 0, 1);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CardDef, Controller, LpNEffect, Trigger, W3cHCost};
    use std::sync::Arc;

    const LAND: usize = 0;
    const BEAR: usize = 1;
    const SPELL: usize = 2; // a sorcery whose effects the test supplies
    const DEVICE: usize = 3; // an artifact whose abilities the test supplies
    const WARDEN: usize = 4; // "Enchanted creature can't have counters put on it."
    const WATCHER: usize = 5; // draws when a creature an opponent controls with a -1/-1 counter dies

    const YOURS: Filter = Filter {
        any_permanent: true,
        controller: Controller::You,
        ..Filter::ANY
    };

    /// `n` seats at seat 0's first main phase, each with a library of lands. `effects` are the
    /// sorcery's (one target slot, any permanent), `cost` the artifact's ability's.
    fn game(n: usize, effects: Vec<Effect>, cost: W3cHCost) -> Game {
        let k = Keywords::NONE;
        let mut land = CardDef::basic_land("Plains", crate::Color::White);
        land.types.basic = true;
        let permanent = Filter {
            any_permanent: true,
            ..Filter::ANY
        };
        let mut spell = CardDef::spell("Spell", "", false, Ability::new(vec![permanent], effects));
        spell.lp_pb.w3c_h.on = true;
        let mut device = CardDef::creature("Device", "{3}", 1, 1, k);
        device.types.creature = false;
        device.types.artifact = true;
        device.lp_pb.w3c_h.on = true;
        device.activated.push(Activated {
            w3c_h: cost,
            ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]),
            ..Activated::default()
        });
        let mut warden = CardDef::creature("Warden", "{1}", 0, 1, k);
        warden.types.creature = false;
        warden.types.enchantment = true;
        warden.aura = true;
        warden.enchanted_cant_have_counters = true;
        let mut watcher = CardDef::creature("Watcher", "{1}", 1, 4, k);
        watcher.triggers.push(Trigger {
            when: When::W3cH(W3cHWhen::CreatureDiesWith {
                whose: Controller::Opponent,
                nontoken: false,
                kinds: W3cHKinds::MINUS,
            }),
            ability: Ability::new(
                vec![],
                vec![Effect::LaneW3cH(W3cHEffect::With {
                    count: W3cHCount::EventAmount,
                    e: &Effect::GainLife { who: Who::You, n: 1 },
                })],
            ),
        });
        let bear = CardDef::creature("Bear", "{1}{W}", 2, 2, k);
        let defs = Arc::new(vec![land, bear, spell, device, warden, watcher]);
        let deck = vec![LAND; 60];
        let decks: Vec<&[usize]> = (0..n).map(|_| deck.as_slice()).collect();
        let cmd: Vec<&[usize]> = (0..n).map(|_| &[BEAR][..]).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
        g.auto_pass = false;
        g.start_turn(3, 0);
        while g.step != Step::Main1 {
            act(&mut g, Action::PassPriority);
        }
        g
    }

    fn act(g: &mut Game, a: Action) {
        g.apply(a)
            .unwrap_or_else(|e| panic!("{e}; {:?} legal: {:?}", g.pending, g.legal_actions()));
    }

    fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
        g.add_card(p, def, Zone::Battlefield)
    }

    /// Casts the sorcery at `t` and resolves until a decision or an empty stack.
    fn cast(g: &mut Game, t: ObjId) {
        let s = g.add_card(0, SPELL, Zone::Hand);
        act(g, Action::Cast(s));
        while matches!(g.pending, Pending::ChooseTarget(_)) {
            act(g, Action::Target(Target::Object(t)));
        }
        settle(g);
    }

    fn settle(g: &mut Game) {
        while !(g.items.is_empty() && g.triggered.is_empty()) && matches!(g.pending, Pending::Priority(_)) {
            act(g, Action::PassPriority);
        }
    }

    fn h(e: W3cHEffect) -> Vec<Effect> {
        vec![Effect::LaneW3cH(e)]
    }

    /// A permanent with several kinds at once: 3 +1/+1, 2 stun, 1 time, 1 flying.
    fn mixed(g: &mut Game, p: usize) -> ObjId {
        let x = put(g, p, BEAR);
        let o = g.obj_mut(x);
        o.counters = 3;
        o.stun = 2;
        o.time_counters = 1;
        o.keyword_counters = Keywords::FLYING;
        x
    }

    #[test]
    fn counters_of_every_kind_are_counted() {
        let mut g = game(2, vec![], W3cHCost::default());
        let x = mixed(&mut g, 0);
        assert_eq!(g.w3ch_count_on(x, W3cHKinds::Any), 7);
        assert_eq!(g.w3ch_count_on(x, W3cHKinds::PLUS), 3);
        assert_eq!(g.w3ch_count_on(x, W3cHKinds::MINUS), 0);
        assert_eq!(g.w3ch_count_on(x, W3cHKinds::TIME), 1);
        assert_eq!(g.w3ch_count_on(x, W3cHKinds::Keyword(Keywords::FLYING)), 1);
        assert_eq!(g.w3ch_count_on(x, W3cHKinds::Keyword(Keywords::TRAMPLE)), 0);
    }

    #[test]
    fn up_to_three_counters_come_off_by_the_controllers_choice() {
        let e = W3cHEffect::Remove {
            from: W3cHFrom::Slot(0),
            kinds: W3cHKinds::Any,
            n: 3,
            up_to: true,
        };
        let mut g = game(2, h(e), W3cHCost::default());
        let x = mixed(&mut g, 1);
        cast(&mut g, x);
        assert_eq!(g.pending, Pending::Decide(0), "the spell's controller chooses");
        let flying = W3cHKinds::Keyword(Keywords::FLYING).code().unwrap();
        let mut want = vec![
            Action::Mode(0),
            Action::Mode(2),
            Action::Mode(11),
            Action::Mode(flying),
        ];
        want.push(Action::No);
        assert_eq!(g.legal_actions(), want);
        act(&mut g, Action::Mode(flying));
        assert!(
            !g.legal_actions().contains(&Action::Mode(flying)),
            "only one of those"
        );
        act(&mut g, Action::Mode(2));
        assert_eq!(g.obj(x).stun, 2, "all at once, when the choice is done");
        act(&mut g, Action::No);
        let o = g.obj(x);
        assert_eq!((o.counters, o.stun, o.time_counters), (3, 1, 1));
        assert_eq!(o.keyword_counters, Keywords::NONE);
        assert_eq!(g.w3ch.removed, 2);
    }

    #[test]
    fn an_exact_removal_of_everything_asks_nothing() {
        let e = W3cHEffect::Remove {
            from: W3cHFrom::Slot(0),
            kinds: W3cHKinds::PLUS,
            n: 5,
            up_to: false,
        };
        let mut g = game(2, h(e), W3cHCost::default());
        let x = mixed(&mut g, 0);
        cast(&mut g, x);
        assert!(matches!(g.pending, Pending::Priority(_)));
        assert_eq!((g.obj(x).counters, g.obj(x).stun), (0, 2));
        assert_eq!(g.w3ch.removed, 3, "as many as there were");
    }

    #[test]
    fn moving_leaves_counters_that_cant_be_put_where_they_are() {
        // CR 122.5: a counter that can't be put on the second object isn't removed from the first.
        for warded in [false, true] {
            let e = W3cHEffect::MoveAnyOntoSource {
                set: W3cHSet::Filter(&YOURS),
                kind: W3cHKinds::PLUS,
            };
            let mut g = game(2, vec![], W3cHCost::default());
            let (a, b) = (mixed(&mut g, 0), put(&mut g, 0, BEAR));
            if warded {
                let w = put(&mut g, 0, WARDEN);
                let zcc = g.obj(b).zcc;
                g.obj_mut(w).attached_to = Some((b, zcc));
            }
            let n = g.w3ch_move(0, a, b, 0, 2);
            assert_eq!(n, if warded { 0 } else { 2 });
            assert_eq!(g.obj(a).counters, if warded { 3 } else { 1 });
            assert_eq!(g.obj(b).counters, if warded { 0 } else { 2 });
            assert_eq!(g.w3ch_move(0, a, a, 0, 1), 0, "onto itself: nothing");
            let _ = e;
        }
    }

    #[test]
    fn move_all_takes_every_kind_and_only_from_the_first() {
        let mut g = game(2, vec![], W3cHCost::default());
        let (a, b, c) = (mixed(&mut g, 0), put(&mut g, 0, BEAR), mixed(&mut g, 0));
        let item = StackItem {
            targets: vec![Chosen::Object(a, g.obj(a).zcc), Chosen::Object(b, g.obj(b).zcc)],
            ..Game::casting(c, 0)
        };
        g.w3ch_effect(&item, &[true, true], W3cHEffect::MoveAll { from: 0, to: 1 });
        assert_eq!(g.w3ch_count_on(a, W3cHKinds::Any), 0);
        assert_eq!(g.w3ch_count_on(b, W3cHKinds::Any), 7);
        assert_eq!(g.w3ch_count_on(c, W3cHKinds::Any), 7);
    }

    #[test]
    fn a_dead_permanents_counters_are_remembered_and_gone() {
        // CR 122.2: counters cease to exist as the object changes zones; CR 608.2h: last known.
        let mut g = game(2, vec![], W3cHCost::default());
        put(&mut g, 0, DEVICE); // turns the hooks on
        let x = mixed(&mut g, 0);
        g.move_to(x, Zone::Graveyard);
        assert_eq!(g.w3ch_count_on(x, W3cHKinds::Any), 7);
        g.move_to(x, Zone::Battlefield);
        assert_eq!(g.w3ch_count_on(x, W3cHKinds::Any), 0, "a new object");
    }

    #[test]
    fn x_counters_as_a_cost() {
        let cost = W3cHCost {
            remove_x: Some(W3cHKinds::OWN),
            ..W3cHCost::default()
        };
        let mut g = game(2, vec![], cost);
        let d = put(&mut g, 0, DEVICE);
        g.obj_mut(d).kind_counters = 2;
        g.obj_mut(d).quest = 3;
        let xs = |g: &Game| -> Vec<u8> {
            g.legal_actions()
                .into_iter()
                .filter_map(|a| match a {
                    Action::ActivateX { id, x, .. } if id == d => Some(x),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(xs(&g), vec![0, 1, 2]);
        act(
            &mut g,
            Action::ActivateX {
                id: d,
                n: 0,
                victim: None,
                x: 2,
            },
        );
        assert_eq!((g.obj(d).kind_counters, g.obj(d).quest), (0, 3), "paid at once");
        settle(&mut g);
        assert_eq!(xs(&g), vec![0]);
    }

    #[test]
    fn a_fixed_counter_cost_needs_the_counters() {
        let cost = W3cHCost {
            remove: Some((W3cHKinds::MINUS, 1)),
            ..W3cHCost::default()
        };
        let mut g = game(2, vec![], cost);
        let d = put(&mut g, 0, DEVICE);
        g.obj_mut(d).quest = 1;
        assert!(
            !g.legal_actions().contains(&Action::Activate(d, 0)),
            "not of that kind"
        );
        g.obj_mut(d).counters = -1;
        act(&mut g, Action::Activate(d, 0));
        assert_eq!(g.obj(d).counters, 0);
        assert!(!g.legal_actions().contains(&Action::Activate(d, 0)));
    }

    #[test]
    fn a_counter_from_another_creature_of_the_kind_the_player_names() {
        let cost = W3cHCost {
            from_another_creature: true,
            ..W3cHCost::default()
        };
        let mut g = game(2, vec![], cost);
        let d = put(&mut g, 0, DEVICE);
        let (x, plain, theirs) = (mixed(&mut g, 0), put(&mut g, 0, BEAR), mixed(&mut g, 1));
        let l = g.legal_actions();
        assert!(l.contains(&Action::ActivateWith(d, 0, x)));
        assert!(!l.contains(&Action::ActivateWith(d, 0, plain)));
        assert!(!l.contains(&Action::ActivateWith(d, 0, theirs)));
        act(&mut g, Action::ActivateWith(d, 0, x));
        assert_eq!(g.pending, Pending::Decide(0));
        act(&mut g, Action::Mode(11));
        assert_eq!((g.obj(x).time_counters, g.obj(x).counters), (0, 3));
        assert_eq!(g.items.len(), 1, "then it's on the stack");
        settle(&mut g);
        assert_eq!(g.players[0].life, 41);
    }

    #[test]
    fn energy_is_paid_only_when_there_is_enough() {
        const GAIN: &[Effect] = &[Effect::GainLife { who: Who::You, n: 5 }];
        let mut g = game(
            2,
            h(W3cHEffect::MayPayEnergy {
                n: W3cHCount::OnSlot(0, W3cHKinds::PLUS),
                then: GAIN,
            }),
            W3cHCost::default(),
        );
        let x = mixed(&mut g, 0);
        g.players[0].energy = 2;
        cast(&mut g, x);
        assert_eq!((g.players[0].energy, g.players[0].life), (2, 40), "not asked");
        g.players[0].energy = 4;
        cast(&mut g, x);
        act(&mut g, Action::Yes);
        assert_eq!((g.players[0].energy, g.players[0].life), (1, 45));
    }

    #[test]
    fn a_players_own_counters_double_at_four_seats() {
        let mut g = game(4, h(W3cHEffect::DoubleYourOwn), W3cHCost::default());
        for q in 0..4 {
            g.players[q].poison = 1 + q as i32;
            g.players[q].energy = 3;
            g.grpd.experience[q] = 2;
            g.t8.rad[q].0 = 5;
        }
        let x = put(&mut g, 0, BEAR);
        cast(&mut g, x);
        let of = |g: &Game, q: usize| {
            (
                g.players[q].poison,
                g.players[q].energy,
                g.grpd.experience[q],
                g.t8.rad[q].0,
            )
        };
        assert_eq!(of(&g, 0), (2, 6, 4, 10));
        for q in 1..4 {
            assert_eq!(of(&g, q), (1 + q as i32, 3, 2, 5), "seat {q}");
        }
    }

    #[test]
    fn removing_a_players_counters_touches_only_that_player_at_four_seats() {
        let mut g = game(4, vec![], W3cHCost::default());
        for q in 0..4 {
            g.players[q].poison = 1;
            g.players[q].energy = 3;
            g.grpd.experience[q] = 2;
            g.t8.rad[q].0 = 5;
        }
        let x = put(&mut g, 0, BEAR);
        let item = StackItem {
            targets: vec![Chosen::Player(2)],
            ..Game::casting(x, 0)
        };
        let e = W3cHEffect::RemoveAll {
            from: W3cHFrom::Slot(0),
            kinds: W3cHKinds::Any,
        };
        g.w3ch_effect(&item, &[true], e);
        assert_eq!(g.w3ch.removed, 11);
        for q in 0..4 {
            let left = if q == 2 { (0, 0, 0, 0) } else { (1, 3, 2, 5) };
            let now = (
                g.players[q].poison,
                g.players[q].energy,
                g.grpd.experience[q],
                g.t8.rad[q].0,
            );
            assert_eq!(now, left, "seat {q}");
        }
    }

    #[test]
    fn rad_counters_equal_to_a_count_go_to_each_opponent_at_four_seats() {
        let e = W3cHEffect::With {
            count: W3cHCount::OnSlot(0, W3cHKinds::PLUS),
            e: &Effect::LaneLpN(LpNEffect::GetRad {
                who: Who::EachOpponent,
                each_player: false,
                n: 1,
                trigger: 0,
            }),
        };
        let mut g = game(4, h(e), W3cHCost::default());
        let x = mixed(&mut g, 0);
        cast(&mut g, x);
        let rad: Vec<i32> = (0..4).map(|q| g.t8.rad[q].0).collect();
        assert_eq!(rad, vec![0, 3, 3, 3]);
    }

    #[test]
    fn dies_with_a_minus_counter_sees_the_right_seats() {
        for n in [2, 4] {
            // (its controller, its counters, your life after): only the last two gain life, once per
            // -1/-1 counter; the last dies to having 0 toughness.
            for (p, counters, want) in [(0, -1, 40), (n - 1, 1, 40), (n - 1, -1, 41), (n / 2, -2, 42)] {
                let mut g = game(n, vec![], W3cHCost::default());
                put(&mut g, 0, WATCHER);
                let x = put(&mut g, p, BEAR);
                g.obj_mut(x).counters = counters;
                if counters > -2 {
                    g.move_to(x, Zone::Graveyard);
                }
                act(&mut g, Action::PassPriority);
                settle(&mut g);
                assert_eq!(g.obj(x).zone, Zone::Graveyard);
                assert_eq!(g.players[0].life, want, "{n} seats, seat {p}, {counters}");
                assert!((1..n).all(|q| g.players[q].life == 40));
            }
        }
    }

    /// The flag is set only by `Game::note_def_gates`, from a definition that uses the lane. Without
    /// one in the game (library, hand, battlefield, token), -1/-1 counters from wither damage or an
    /// effect, a death and a move leave it off and record nothing.
    #[test]
    fn the_hooks_stay_off_without_a_lane_card() {
        for n in [2, 4] {
            let mut g = game(n, vec![], W3cHCost::default());
            assert!(!g.w3ch.on, "defined, but not in the game");
            for zone in [Zone::Library, Zone::Hand, Zone::Graveyard, Zone::Exile] {
                g.add_card(1, BEAR, zone);
            }
            let (a, b) = (put(&mut g, 0, BEAR), put(&mut g, n - 1, BEAR));
            g.create_token(0, BEAR);
            g.obj_mut(b).counters = 3;
            g.lpr_wither_damage(a, b, 2, false);
            assert_eq!((g.obj(b).counters, g.obj(b).damage), (1, 0), "two -1/-1 counters");
            assert!(g.triggered.is_empty() && !g.w3ch.on);
            g.lpr_wither_damage(a, b, 3, false);
            assert_eq!((g.obj(b).counters, g.toughness(b)), (-2, 0));
            act(&mut g, Action::PassPriority);
            assert_eq!(g.obj(b).zone, Zone::Graveyard);
            assert!(!g.w3ch.on && g.w3ch.last.is_empty(), "nothing recorded");
            for def in [SPELL, DEVICE, WATCHER] {
                let mut g = game(n, vec![], W3cHCost::default());
                g.add_card(n - 1, def, Zone::Library);
                assert!(g.w3ch.on, "a lane card, wherever it is");
            }
        }
    }

    /// Every kind of question `LpPbWhy::W3cHPick` asks, at 2 and 4 seats: each legal answer is an
    /// existing action, is accepted, and leads to the end of the choice through legal answers alone.
    #[test]
    fn every_question_is_driven_by_its_legal_answers() {
        const GAIN: &[Effect] = &[Effect::GainLife { who: Who::You, n: 1 }];
        const EITHER: &[W3cHKinds] = &[W3cHKinds::PLUS, W3cHKinds::STUN];
        let everywhere = W3cHSet::Filter(&YOURS);
        let any = W3cHKinds::Any;
        let slot = W3cHFrom::Slot(0);
        let among = W3cHFrom::Among(everywhere);
        let plus = W3cHKinds::PLUS;
        let two = W3cHCount::Fixed(2);
        // (the effect, what its first question offers: Pick, Mode, Yes, No)
        let questions = [
            (
                W3cHEffect::Remove {
                    from: slot,
                    kinds: any,
                    n: 2,
                    up_to: true,
                },
                [false, true, false, true],
            ),
            (
                W3cHEffect::Remove {
                    from: slot,
                    kinds: any,
                    n: 2,
                    up_to: false,
                },
                [false, true, false, false],
            ),
            (
                W3cHEffect::Remove {
                    from: among,
                    kinds: any,
                    n: 2,
                    up_to: false,
                },
                [true, false, false, false],
            ),
            (
                W3cHEffect::RemoveOneFromEachOfAny {
                    set: everywhere,
                    kinds: any,
                },
                [true, false, false, true],
            ),
            (
                W3cHEffect::MoveAnyOntoSource {
                    set: everywhere,
                    kind: plus,
                },
                [true, false, false, true],
            ),
            (
                W3cHEffect::PutChoice {
                    on: slot,
                    kinds: EITHER,
                },
                [false, true, false, false],
            ),
            (
                W3cHEffect::May {
                    count: two,
                    at_least: 1,
                    then: GAIN,
                },
                [false, false, true, true],
            ),
            (
                W3cHEffect::MayPayEnergy { n: two, then: GAIN },
                [false, false, true, true],
            ),
            (W3cHEffect::ActiveMayPutOrRemoveOwn, [false, true, false, true]),
            (
                W3cHEffect::PutOnChosen {
                    set: everywhere,
                    count: two,
                },
                [true, false, false, false],
            ),
            (
                W3cHEffect::MayPayAnyEnergy { then: GAIN },
                [false, true, false, true],
            ),
        ];
        for n in [2, 4] {
            for (e, offers) in questions {
                let mut g = game(n, vec![], W3cHCost::default());
                let (a, src) = (mixed(&mut g, 0), put(&mut g, 0, DEVICE));
                mixed(&mut g, 0);
                mixed(&mut g, n - 1);
                g.players[0].energy = 3;
                let item = StackItem {
                    targets: vec![Chosen::Object(a, g.obj(a).zcc)],
                    ..Game::casting(src, 0)
                };
                g.w3ch_effect(&item, &[true], e);
                let mut open = vec![g];
                let mut depth = 0;
                while let Some(g) = open.pop() {
                    assert_eq!(g.pending, Pending::Decide(0), "{e:?}: its controller's choice");
                    let legal = g.legal_actions();
                    assert!(!legal.is_empty(), "{e:?}");
                    if depth == 0 {
                        let has = |f: fn(&Action) -> bool| legal.iter().any(f);
                        let got = [
                            has(|a| matches!(a, Action::Pick(_))),
                            has(|a| matches!(a, Action::Mode(_))),
                            legal.contains(&Action::Yes),
                            legal.contains(&Action::No),
                        ];
                        assert_eq!(got, offers, "{e:?}");
                    }
                    depth += 1;
                    for x in legal {
                        assert!(
                            matches!(x, Action::Pick(_) | Action::Mode(_) | Action::Yes | Action::No),
                            "{x:?}"
                        );
                        let mut h = g.clone();
                        h.w3ch_decide(x);
                        if h.w3ch.pick.is_some() && depth < 400 {
                            open.push(h);
                        }
                    }
                }
            }
        }
    }
}
