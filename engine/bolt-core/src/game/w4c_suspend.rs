//! Push 4, lane suspend: suspend, vanishing, time counters and time travel (CR 702.62, 702.63,
//! 701.56). Every hook elsewhere sits behind [`W4cSuspendState::on`], set once a card with
//! [`W4cSuspendExt::card`] is in the game, so other games run exactly as before.
//!
//! Suspend and vanishing are two triggered abilities each: one at the upkeep that removes a counter,
//! and one for the last counter that casts the card or sacrifices the permanent. The engine's older
//! cards do both at once without the stack. Which way a card goes is one question,
//! [`Game::w4c_suspend_stacked`], asked by the entry points both kinds share (`SuspendSource`,
//! `VanishingTick`, the upkeep step).
//!
//! Every time counter that's put or removed is reported to [`Game::w4c_suspend_put`] and
//! [`Game::w4c_suspend_removed`], which fire this lane's triggers.

use super::*;

/// A card's lane suspend pieces (`ManaExt::w4c_suspend`). A trigger or ability number is an index
/// into the card's own `triggers` (written with `When::Never`) or `activated`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cSuspendExt {
    /// One of this lane's cards: its suspend and vanishing use the stack.
    pub card: bool,
    /// "Suspend X", X at least 1: its `SuspendSource(0)` puts X counters.
    pub suspend_x: bool,
    /// Enters with this many time counters (not vanishing).
    pub enters_with: u8,
    /// "Whenever a time counter is removed from this card while it's exiled": once for each.
    pub each_removed_in_exile: Option<usize>,
    /// Its `each_removed_in_exile` is "whenever you remove": only when its owner does.
    pub only_you_remove: bool,
    /// "Whenever one or more time counters are removed from this permanent."
    pub removed_batch: Option<usize>,
    /// "Whenever you put one or more time counters on a permanent you control."
    pub you_put: Option<usize>,
    /// "When this leaves the battlefield", for its last controller.
    pub left: Option<usize>,
    /// "Whenever an opponent casts a spell, if this card is suspended."
    pub opponent_casts_in_exile: Option<usize>,
    /// "Whenever a card is put into an opponent's graveyard, if this card is suspended."
    pub opponents_graveyard_in_exile: Option<usize>,
    /// The activated ability that works only while the card is suspended.
    pub while_suspended: Option<usize>,
    /// Its "sacrifice an artifact or creature" cost takes a land too.
    pub sacrifices_lands_too: bool,
    /// "No more than one creature can attack you each combat."
    pub one_attacker: bool,
    /// "Once each turn, you may pay {0} rather than pay the mana cost for a spell you cast with mana
    /// value X or less", X its time counters.
    pub free_by_counters: bool,
    /// "Whenever one or more other permanents phase out."
    pub phased_out: Option<usize>,
    /// "Whenever one or more other cards are put into exile from anywhere."
    pub exiled: Option<usize>,
}

/// Whose hand or library an effect looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSuspendWho {
    You,
    /// The player targeted in this slot.
    Slot(u8),
}

/// Lane suspend's effects ([`Effect::LaneW4cSuspend`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSuspendEffect {
    /// The upkeep trigger of a suspended card: remove a time counter.
    UpkeepTick,
    /// The last time counter was removed: the owner may cast the card free, or the controller
    /// sacrifices the permanent.
    LastRemoved,
    /// Time travel, this many times.
    TimeTravel(u8),
    /// That player draws `n` cards.
    Draws { who: W4cSuspendWho, n: u8 },
    /// "You may exile a [nonland] card from your hand with time counters equal to its mana value."
    MayExileFromHand { who: W4cSuspendWho, nonland: bool },
    /// Exile from the top until a nonland card, which gets `n` time counters.
    ExileUntilNonland { n: u8 },
    /// Reveal from the top until a nonland card with mana value `min` or more: exiled with `n` time
    /// counters, the rest on the bottom in a random order.
    RevealUntilManaValue { min: u8, n: u8 },
    /// Exile the top `n` cards; each nonland one gets time counters equal to its mana value.
    ExileTopByManaValue(u8),
    /// Exile the top `n` cards to play this turn; those with suspend get `time` time counters.
    ExileTopToPlay { n: u8, time: u8 },
    /// Exile from the top until a land card: it enters, the rest go to the bottom in a random order.
    LandFromTop,
    /// "Choose a suspended card you own and remove that many time counters from it."
    RemoveThatManyFromSuspended,
    /// Remove a time counter from this card if it's suspended.
    RemoveFromSuspendedSource,
    /// The source, a spell on the stack, is exiled with `n` time counters.
    ExileOwnSpell(u8),
    /// Put `n` time counters on this permanent.
    PutOnSource(u8),
    /// Look at the top X cards, X the source's time counters: you may put a nonland permanent card
    /// with mana value `max` or less onto the battlefield; the rest on the bottom at random.
    LookForPermanent { max: u8 },
    /// Attacking creatures get +X/+X, X the time counters among permanents you control.
    PumpAttackersByCounters,
    /// Add {C} for each time counter on the source.
    AddColorlessPerCounter,
    /// "You may cast a spell with suspend from your hand", for its suspend cost.
    CastFromHandForSuspendCost,
    /// "You may exile [this card, which died] and put `n` time counters on it. If you do, exile" the
    /// slot's creature with `n` too. The "may" is the ability's own.
    ExileDeadSourceAndSlot { slot: u8, n: u8 },
    /// Add {R} for each card in that player's hand, kept until end of turn.
    AddRedPerCardInHand { slot: u8 },
    /// Return a creature card from your graveyard to the battlefield with a finality counter.
    ReturnCreatureWithFinality,
    /// X damage to each opponent and each creature they control, X 1 plus the spells you've cast this
    /// turn from anywhere but your hand.
    DamagePerSpellFromElsewhere,
    /// "Then if this has no time counters on it, exile it. When you do," the trigger with this number.
    ExileSourceIfEmptyThen(usize),
    /// Damage equal to the source's time counters; a creature it's dealt to is exiled if it would die
    /// this turn.
    DamageByCounters { slot: u8 },
    /// The creature in `slot` has these creature types in addition until end of turn.
    AlsoSubtypeThisTurn {
        slot: u8,
        subtype: &'static [&'static str],
    },
    /// `n` damage to the creature in `slot` and each other creature that shares a creature type with it.
    DamageAllSharingType { slot: u8, n: i32 },
    /// "Choose a counter on" the permanent or suspended card in `slot`: remove it, or put another.
    ChooseCounter { slot: u8 },
}

/// Lane suspend's intervening "if" clauses ([`crate::effect::Condition::W4cSuspend`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSuspendIf {
    /// The source was cast from anywhere other than exile.
    NotCastFromExile,
}

/// The triggers that a card with suspend or vanishing has without writing them
/// ([`StackKind::W4cSuspend`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSuspendTrigger {
    Upkeep,
    LastRemoved,
}

/// What a [`LpPbWhy::W4cSuspend`] question is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSuspendAsk {
    /// Time travel, about `source`: `Mode(0)` leave it, `Mode(1)` add a time counter, `Mode(2)`
    /// remove one. All answers are collected first.
    Travel,
    /// Two abilities of `source` triggered together: `Mode(0)` its own ability resolves first,
    /// `Mode(1)` the cast or sacrifice for the last time counter does.
    Order,
    /// `Pick` a card in `player`'s hand to exile, or `No`.
    HandCard { nonland: bool },
    /// `Pick` a suspended card you own to remove `n` time counters from.
    SuspendedCard { n: u8 },
    /// `Pick` a creature card in your graveyard to return.
    ReturnCreature,
    /// Casting `source`: `Yes` to pay {0} rather than its mana cost (As Foretold), `No`.
    PayZero,
    /// `Pick` which As Foretold pays, when several can.
    PayZeroWith,
    /// `Mode(kind)`: a kind of counter on `on` (`Game::w3ch_counters`' codes). Asked only when there
    /// are several.
    CounterKind { on: ObjId },
    /// `Mode(0)`: remove a counter of this kind from `on`; `Mode(1)`: put another on it.
    CounterAct { on: ObjId, kind: u8 },
}

/// A time travel in progress.
#[derive(Clone, Debug)]
pub struct W4cSuspendTravel {
    pub player: PlayerId,
    /// Times left after this one.
    pub more: u8,
    pub objects: Vec<ObjId>,
    /// The answers so far, in `objects`' order.
    pub answers: Vec<u8>,
}

/// Lane suspend's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cSuspendState {
    /// One of this lane's cards is, or was, in the game.
    pub on: bool,
    /// Cards this lane's effects suspended: (card, its zcc in exile).
    pub stacked: Vec<(ObjId, u32)>,
    pub travel: Option<W4cSuspendTravel>,
    /// Triggers waiting for their order: (whose, their own, the last counter's).
    pub orders: Vec<(PlayerId, Vec<StackItem>, StackItem)>,
    /// Who gets priority after the order question.
    pub order_then: PlayerId,
    /// Cards offered by the last counter's trigger, until the cast window closes.
    pub window: Vec<ObjId>,
    /// Cards castable for their suspend cost, until the cast window closes (The Face of Boe).
    pub for_suspend_cost: Vec<ObjId>,
    /// The time counters permanents had as they left: (permanent, zcc, how many).
    pub last: Vec<(ObjId, u32, i32)>,
    /// (turn, spells this player cast that turn from anywhere but their hand).
    pub from_elsewhere: Seats<(u32, u32)>,
    /// As Foretold: the ones used (which, zcc, turn).
    pub zero_used: Vec<(ObjId, u32, u32)>,
    /// The spell being cast for {0}, and the As Foretold that allows it.
    pub zero_paying: Option<(ObjId, ObjId)>,
    /// The cast waiting for its As Foretold question.
    pub zero_ask: Option<(PlayerId, ObjId, CastMode)>,
    /// The spell (and its zcc) whose question was just answered.
    pub zero_answered: Option<(ObjId, u32)>,
    /// Set on a scratch copy, to price a spell without As Foretold.
    pub zero_off: bool,
    /// The number of the event under way, for "one or more" triggers (CR 603.2c): what one instruction
    /// does is one event, but "exile cards until ..." exiles them one at a time, each its own event
    /// (Laelia, the Blade Reforged's ruling of 2024-06-07, on cascade and discover too).
    pub event: u32,
    /// The War Doctor: (who, which trigger, the last event it triggered for).
    pub heard: Vec<(ObjId, usize, u32)>,
}

/// The ability of a [`StackKind::W4cSuspend`] entry.
pub(super) fn w4c_suspend_ability(t: W4cSuspendTrigger) -> &'static Ability {
    static UPKEEP: std::sync::OnceLock<Ability> = std::sync::OnceLock::new();
    static LAST: std::sync::OnceLock<Ability> = std::sync::OnceLock::new();
    let make = |e| Ability::new(Vec::new(), vec![Effect::LaneW4cSuspend(e)]);
    match t {
        W4cSuspendTrigger::Upkeep => UPKEEP.get_or_init(|| make(W4cSuspendEffect::UpkeepTick)),
        W4cSuspendTrigger::LastRemoved => LAST.get_or_init(|| make(W4cSuspendEffect::LastRemoved)),
    }
}

impl Game {
    pub(super) fn w4c_suspend_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let back = d.back.as_ref();
        self.w4csuspend.on |=
            d.mana_ext.w4c_suspend.card || back.is_some_and(|b| b.mana_ext.w4c_suspend.card);
    }

    fn w4c_suspend_ext(&self, id: ObjId) -> W4cSuspendExt {
        self.def_of(id).mana_ext.w4c_suspend
    }

    /// Whether `id`'s suspend or vanishing uses the stack: one of this lane's cards, or a card one of
    /// its effects suspended.
    ///
    /// To move one of the older cards over, set `mana_ext.w4c_suspend.card` in its script; nothing
    /// else in the script changes. To move all of them, make this return true and delete the two old
    /// branches (the sacrifice inside `Effect::VanishingTick`, the free casts in the upkeep step). Flesh Duplicate also needs its
    /// vanishing moved from `kind_counters` to `time_counters`, and `grpc11_upkeep` dropped. Expect
    /// new priority points and decisions: golden games must be recorded again.
    pub(super) fn w4c_suspend_stacked(&self, id: ObjId) -> bool {
        self.w4csuspend.on
            && (self.w4c_suspend_ext(id).card || self.w4csuspend.stacked.contains(&(id, self.obj(id).zcc)))
    }

    // ---- counting ----

    /// Flesh Duplicate's vanishing keeps its time counters in `kind_counters` (game/gr_pc11.rs).
    fn w4c_suspend_in_kind_counters(&self, id: ObjId) -> bool {
        self.grpc.vanishing.contains(&(id, self.obj(id).zcc))
    }

    /// The time counters on `id`.
    fn w4c_suspend_count(&self, id: ObjId) -> i32 {
        let o = self.obj(id);
        let kept = if self.w4c_suspend_in_kind_counters(id) {
            o.kind_counters.max(0)
        } else {
            0
        };
        i32::from(o.time_counters) + kept
    }

    /// Every permanent and card in exile with time counters on it, and how many: public information,
    /// for a view of the game.
    pub fn w4c_suspend_time_counters(&self) -> Vec<(ObjId, i32)> {
        let all = self.battlefield.iter().chain(self.exile.iter());
        all.map(|&c| (c, self.w4c_suspend_count(c)))
            .filter(|e| e.1 > 0)
            .collect()
    }

    /// In exile with a time counter: every way to put one there also gives suspend (CR 702.62b).
    pub(super) fn w4c_suspend_is_suspended(&self, id: ObjId) -> bool {
        self.obj(id).zone == Zone::Exile && self.obj(id).time_counters > 0
    }

    fn w4c_suspend_owned(&self, p: PlayerId) -> Vec<ObjId> {
        self.exile
            .iter()
            .copied()
            .filter(|&c| self.obj(c).owner == p && self.w4c_suspend_is_suspended(c))
            .collect()
    }

    /// The source's time counters, or what it had as it left the battlefield (CR 608.2h).
    fn w4c_suspend_source_count(&self, item: &StackItem) -> i32 {
        let src = item.source;
        let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
        if self.obj(src).zcc == zcc {
            return self.w4c_suspend_count(src);
        }
        self.w4csuspend
            .last
            .iter()
            .find(|e| e.0 == src && e.1 == zcc)
            .map_or(0, |e| e.2)
    }

    /// Whether the entry's source is still the object it was (CR 400.7).
    fn w4c_suspend_same(&self, item: &StackItem) -> bool {
        item.source_zcc.is_none_or(|z| z == self.obj(item.source).zcc)
    }

    fn w4c_suspend_trigger(source: ObjId, p: PlayerId, n: usize) -> StackItem {
        StackItem {
            kind: StackKind::Trigger(n),
            ..Game::casting(source, p)
        }
    }

    // ---- putting and removing ----

    /// `by` put `n` time counters on the permanent `id` at once.
    pub(super) fn w4c_suspend_put(&mut self, id: ObjId, n: i32, by: PlayerId) {
        if !self.w4csuspend.on || n <= 0 {
            return;
        }
        let o = self.obj(id);
        if o.zone != Zone::Battlefield || o.controller != by {
            return;
        }
        for x in self.permanents(by).collect::<Vec<_>>() {
            if let (Some(k), false) = (self.w4c_suspend_ext(x).you_put, self.lost_abilities(x)) {
                self.triggered.push(Game::w4c_suspend_trigger(x, by, k));
            }
        }
    }

    /// `n` time counters were removed from `id` at once. `legacy`: by code that casts or sacrifices
    /// for the last one itself, so that trigger isn't wanted.
    pub(super) fn w4c_suspend_removed(&mut self, id: ObjId, n: i32, legacy: bool) {
        // Other lanes' code takes counters from cards in exile only in their owner's upkeep.
        self.w4c_suspend_removed_by(id, n, legacy, self.obj(id).owner);
    }

    /// `w4c_suspend_removed`, by the player `by`.
    fn w4c_suspend_removed_by(&mut self, id: ObjId, n: i32, legacy: bool, by: PlayerId) {
        if !self.w4csuspend.on || n <= 0 {
            return;
        }
        let (zone, owner, controller) = (self.obj(id).zone, self.obj(id).owner, self.obj(id).controller);
        // Never for one whose cast or sacrifice is a trigger, whatever took the counter (game/w3c_h.rs).
        let legacy = legacy && !self.w4c_suspend_stacked(id);
        let ext = self.w4c_suspend_ext(id);
        let mut own = Vec::new();
        let p = match zone {
            Zone::Exile => {
                if let Some(k) = ext
                    .each_removed_in_exile
                    .filter(|_| !ext.only_you_remove || by == owner)
                {
                    own.extend((0..n).map(|_| Game::w4c_suspend_trigger(id, owner, k)));
                }
                owner
            }
            Zone::Battlefield => {
                if let (Some(k), false) = (ext.removed_batch, self.lost_abilities(id)) {
                    own.push(Game::w4c_suspend_trigger(id, controller, k));
                }
                controller
            }
            _ => return,
        };
        let has_last = zone == Zone::Exile
            || ((self.def_of(id).vanishing > 0 || self.w4c_suspend_in_kind_counters(id))
                && !self.lost_abilities(id));
        if legacy || !has_last || self.w4c_suspend_count(id) > 0 {
            self.triggered.extend(own);
            return;
        }
        let last = StackItem {
            kind: StackKind::W4cSuspend(W4cSuspendTrigger::LastRemoved),
            ..Game::casting(id, p)
        };
        if own.is_empty() {
            self.triggered.push(last);
        } else {
            self.w4csuspend.orders.push((p, own, last)); // their order is asked before priority
        }
    }

    /// `by` takes up to `n` time counters off `id`.
    fn w4c_suspend_take(&mut self, id: ObjId, n: i32, by: PlayerId) {
        let n = n.min(self.w4c_suspend_count(id));
        if n <= 0 {
            return;
        }
        let o = self.obj_mut(id);
        let first = n.min(i32::from(o.time_counters));
        o.time_counters -= first as u8;
        o.kind_counters -= n - first;
        self.w4c_suspend_removed_by(id, n, false, by);
    }

    /// `by` puts `n` time counters on `id`, a permanent or a card in exile.
    fn w4c_suspend_add(&mut self, id: ObjId, n: i32, by: PlayerId) {
        if self.obj(id).zone != Zone::Battlefield {
            let o = self.obj_mut(id);
            o.time_counters = (i32::from(o.time_counters) + n).clamp(0, 255) as u8;
            return;
        }
        if self.cant_have_counters(id) {
            return;
        }
        let n = self.vorinclex_scale(by, n * self.doubling(self.obj(id).controller));
        if n <= 0 {
            return;
        }
        let kept = self.w4c_suspend_in_kind_counters(id);
        let o = self.obj_mut(id);
        if kept {
            o.kind_counters += n;
        } else {
            o.time_counters = (i32::from(o.time_counters) + n).clamp(0, 255) as u8;
        }
        self.counters_placed(by, n);
        self.counter_put_on(id);
        self.w4c_suspend_put(id, n, by);
    }

    /// `id`, just exiled, gets `n` time counters, and suspend if it doesn't have it. With none it
    /// isn't suspended (CR 702.62b). Tokens and copies aren't cards.
    fn w4c_suspend_give(&mut self, id: ObjId, n: i32) {
        if n <= 0 || self.obj(id).zone != Zone::Exile || self.is_token(id) {
            return;
        }
        let zcc = self.obj(id).zcc;
        let objects = &self.objects;
        self.w4csuspend
            .stacked
            .retain(|&(c, z)| c != id && objects[c.0 as usize].zcc == z);
        self.w4csuspend.stacked.push((id, zcc));
        self.obj_mut(id).time_counters = n.min(255) as u8;
    }

    fn w4c_suspend_exile(&mut self, id: ObjId, n: i32) {
        self.move_to(id, Zone::Exile);
        self.w4c_suspend_give(id, n);
    }

    /// `id` just entered: a permanent with vanishing has its counters already.
    pub(super) fn w4c_suspend_entered(&mut self, id: ObjId) {
        let p = self.obj(id).controller;
        if self.def_of(id).vanishing > 0 {
            let n = i32::from(self.obj(id).time_counters);
            self.w4c_suspend_put(id, n, p);
        }
        let n = self.w4c_suspend_ext(id).enters_with;
        if n > 0 {
            self.w4c_suspend_add(id, i32::from(n), p);
        }
    }

    /// `id` is about to go from `from` to `to`: time counters stay behind, and are remembered for a
    /// permanent whose ability still counts them.
    pub(super) fn w4c_suspend_leaving(&mut self, id: ObjId, from: Zone, to: Zone) {
        if from == to {
            return;
        }
        if from == Zone::Battlefield {
            let (zcc, n) = (self.obj(id).zcc, self.w4c_suspend_count(id));
            self.w4csuspend.last.retain(|e| e.0 != id);
            if n > 0 {
                self.w4csuspend.last.push((id, zcc, n));
            }
        }
        if from == Zone::Exile {
            self.obj_mut(id).time_counters = 0;
        }
        if from == Zone::Stack && to != Zone::Battlefield {
            self.obj_mut(id).suspend_haste = false;
        }
    }

    /// `id` left the battlefield, where `p` last controlled it.
    pub(super) fn w4c_suspend_left(&mut self, id: ObjId, p: PlayerId) {
        if let Some(k) = self.w4c_suspend_ext(id).left {
            self.triggered.push(Game::w4c_suspend_trigger(id, p, k));
        }
    }

    // ---- the upkeep, and suspending ----

    /// `p`'s upkeep began: the suspended cards they own that use the stack trigger (CR 702.62a).
    pub(super) fn w4c_suspend_upkeep(&mut self, p: PlayerId) {
        for c in self.w4c_suspend_owned(p) {
            if self.w4c_suspend_stacked(c) {
                self.triggered.push(StackItem {
                    kind: StackKind::W4cSuspend(W4cSuspendTrigger::Upkeep),
                    ..Game::casting(c, p)
                });
            }
        }
    }

    /// `a`, scripted as an activated ability, is suspend: a special action (CR 116.2f), not an ability,
    /// as foretell and plot are in game/w4c_foretell.rs. The older cards' too.
    pub(super) fn w4c_suspend_special(a: &crate::Activated) -> bool {
        let mut effects = a.ability.effects.iter();
        a.plot && effects.any(|e| matches!(e, Effect::SuspendSource(_)))
    }

    /// What the mana for `a` of `source` is spent on: mana for abilities alone doesn't pay for a
    /// special action (CR 106.6).
    pub(super) fn w4c_suspend_pay_for(a: &crate::Activated, source: ObjId) -> PayFor {
        if Game::w4c_suspend_special(a) {
            PayFor::Other
        } else {
            PayFor::Ability(source)
        }
    }

    /// Ability `n` of `id`, just paid for with this X, is suspend: the counters go on at once and `p`
    /// has priority again. False: it isn't.
    pub(super) fn w4c_suspend_now(&mut self, p: PlayerId, id: ObjId, n: usize, x: u8) -> bool {
        let a = self.activated_of(id, n);
        let time = a.ability.effects.iter().find_map(|e| match e {
            Effect::SuspendSource(k) => Some(*k),
            _ => None,
        });
        let (true, Some(k)) = (a.plot, time) else {
            return false;
        };
        let k = if self.w4c_suspend_ext(id).suspend_x { x } else { k };
        self.suspend_source(id, k);
        self.passes = 0;
        self.give_priority(p);
        true
    }

    /// Suspend X with X = 0 isn't allowed.
    pub(super) fn w4c_suspend_no_zero(&self, id: ObjId, x: u8) -> bool {
        x == 0 && self.w4c_suspend_ext(id).suspend_x
    }

    // ---- while suspended ----

    /// The suspended cards `p` owns with an ability to activate from exile.
    pub(super) fn w4c_suspend_with_ability(&self, p: PlayerId) -> Vec<ObjId> {
        let mut v = self.w4c_suspend_owned(p);
        v.retain(|&c| self.w4c_suspend_ext(c).while_suspended.is_some());
        v
    }

    /// Ability `n` of `id` doesn't work where `id` is: one that needs it suspended when it isn't, or
    /// another ability of a card in exile.
    pub(super) fn w4c_suspend_ability_off(&self, id: ObjId, n: usize) -> bool {
        if self.w4c_suspend_ext(id).while_suspended == Some(n) {
            !self.w4c_suspend_is_suspended(id)
        } else {
            self.obj(id).zone == Zone::Exile
        }
    }

    /// `x`, a land, can pay for `id`'s "sacrifice an artifact, creature, or land".
    pub(super) fn w4c_suspend_land_pays(&self, id: ObjId, x: ObjId) -> bool {
        self.w4c_suspend_ext(id).sacrifices_lands_too && self.types_of(x).land
    }

    /// Triggers of suspended cards about something `q` did, for each card an opponent of `q` owns.
    fn w4c_suspend_fire_exiled(&mut self, q: PlayerId, which: impl Fn(&W4cSuspendExt) -> Option<usize>) {
        for c in self.exile.clone() {
            let owner = self.obj(c).owner;
            if owner == q || self.has_left(owner) || !self.w4c_suspend_is_suspended(c) {
                continue;
            }
            if let Some(k) = which(&self.w4c_suspend_ext(c)) {
                self.triggered.push(Game::w4c_suspend_trigger(c, owner, k));
            }
        }
    }

    /// `p` cast the spell `card`.
    pub(super) fn w4c_suspend_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        if !self.obj(card).from_hand {
            let turn = self.turn;
            let e = &mut self.w4csuspend.from_elsewhere[p];
            *e = (turn, if e.0 == turn { e.1 + 1 } else { 1 });
        }
        self.w4c_suspend_fire_exiled(p, |e| e.opponent_casts_in_exile);
    }

    /// The card `id` was put into its owner's graveyard.
    pub(super) fn w4c_suspend_to_graveyard(&mut self, id: ObjId) {
        let owner = self.obj(id).owner;
        self.w4c_suspend_fire_exiled(owner, |e| e.opponents_graveyard_in_exile);
    }

    // ---- other permanents' hooks ----

    /// Judoon Enforcers: a creature is already attacking `q` (CR 508.1c), as Crawlspace counts them.
    pub(super) fn w4c_suspend_attack_you_full(&self, q: PlayerId) -> bool {
        let limited = self
            .permanents(q)
            .any(|x| self.w4c_suspend_ext(x).one_attacker && !self.lost_abilities(x));
        limited
            && self.combat.as_ref().is_some_and(|c| {
                c.attackers
                    .iter()
                    .any(|&a| !c.at_planeswalker.iter().any(|e| e.0 == a) && self.defending_player(a) == q)
            })
    }

    /// The next instruction, or the next card of an "exile cards until ...": a separate event for "one
    /// or more" triggers.
    pub(super) fn w4c_suspend_next_event(&mut self) {
        if self.w4csuspend.on {
            self.w4csuspend.event = self.w4csuspend.event.wrapping_add(1);
        }
    }

    /// "One or more other ..." triggers about `about`: once for each event.
    fn w4c_suspend_fire_about(&mut self, about: &[ObjId], which: impl Fn(&W4cSuspendExt) -> Option<usize>) {
        for x in self.battlefield.clone() {
            if about.iter().all(|&y| y == x) || self.lost_abilities(x) {
                continue;
            }
            if let Some(k) = which(&self.w4c_suspend_ext(x)) {
                let event = self.w4csuspend.event;
                let waiting = |t: &StackItem| t.source == x && t.kind == StackKind::Trigger(k);
                let heard = self.w4csuspend.heard.contains(&(x, k, event));
                if heard && self.triggered.iter().any(waiting) {
                    continue; // the same event
                }
                self.w4csuspend.heard.retain(|e| (e.0, e.1) != (x, k));
                self.w4csuspend.heard.push((x, k, event));
                let p = self.obj(x).controller;
                self.triggered.push(Game::w4c_suspend_trigger(x, p, k));
            }
        }
    }

    /// The permanent `id` phased out. The War Doctor doesn't trigger for others that phase out at the
    /// same time as him (his ruling): those that went just before him in this event are taken back, and
    /// for those after him he is already gone.
    pub(super) fn w4c_suspend_phased_out(&mut self, id: ObjId) {
        if let Some(k) = self.w4c_suspend_ext(id).phased_out {
            let this = (id, k, self.w4csuspend.event);
            if self.w4csuspend.heard.contains(&this) {
                let own = |t: &StackItem| t.source == id && t.kind == StackKind::Trigger(k);
                let last = self.triggered.iter().rposition(own);
                if let Some(i) = last {
                    self.triggered.remove(i);
                }
                self.w4csuspend.heard.retain(|e| *e != this);
            }
        }
        self.w4c_suspend_fire_about(&[id], |e| e.phased_out);
    }

    /// The card `id` was put into exile.
    pub(super) fn w4c_suspend_exiled(&mut self, id: ObjId) {
        self.w4c_suspend_fire_about(&[id], |e| e.exiled);
    }

    pub(super) fn w4c_suspend_condition(&self, c: W4cSuspendIf, source: ObjId) -> bool {
        match c {
            W4cSuspendIf::NotCastFromExile => !self.obj(source).from_exile,
        }
    }

    // ---- cast windows ----

    /// The cast window closes: a card not cast is just an exiled card (no haste if it's cast later
    /// another way).
    pub(super) fn w4c_suspend_window_closing(&mut self) {
        self.w4csuspend.for_suspend_cost.clear();
        for c in std::mem::take(&mut self.w4csuspend.window) {
            if self.obj(c).zone == Zone::Exile {
                self.obj_mut(c).suspend_haste = false;
            }
        }
    }

    /// The other half of `c`, a split card, Adventure or Omen on offer for its last time counter, can
    /// be cast now instead (CR 709.3, 702.62a: without paying its mana cost).
    pub(super) fn w4c_suspend_half_castable(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        let Some(o) = d.omen.as_ref().filter(|_| !d.aftermath && !d.prepare.card) else {
            return false;
        };
        let mode = CastMode {
            mode: Some(OMEN_MODE),
            ..CastMode::default()
        };
        self.w4csuspend.window.contains(&c)
            && self.trigger_can_target(&Game::casting(c, p), &o.spell)
            && self.mode_affordable(p, c, mode)
    }

    /// `c` is being cast from such a window: X is 0 (CR 107.3b).
    pub(super) fn w4c_suspend_no_x(&self, c: ObjId) -> bool {
        self.w4csuspend.window.contains(&c)
    }

    /// A printed suspend ability's cost.
    fn w4c_suspend_printed_cost(&self, c: ObjId) -> Option<ManaCost> {
        let suspend = |a: &&crate::Activated| Game::w4c_suspend_special(a);
        self.def_of(c).activated.iter().find(suspend).map(|a| a.mana)
    }

    /// What `c` costs with this X while The Face of Boe lets it be cast for its suspend cost.
    pub(super) fn w4c_suspend_cost_for(&self, c: ObjId, x: u8) -> Option<ManaCost> {
        if !self.w4csuspend.for_suspend_cost.contains(&c) {
            return None;
        }
        self.w4c_suspend_printed_cost(c).map(|m| m.with_x(x))
    }

    /// The ways in `v` to cast `c` when it's for its suspend cost: no other alternative cost (CR
    /// 118.9a), and X only where the suspend cost has it (at least 1, as for suspending it).
    pub(super) fn w4c_suspend_cost_modes(
        &self,
        p: PlayerId,
        c: ObjId,
        mut v: Vec<(Action, CastMode)>,
    ) -> Vec<(Action, CastMode)> {
        if !self.w4csuspend.for_suspend_cost.contains(&c) {
            return v;
        }
        v.retain(|(_, m)| !m.alt && !m.flashback && m.x == 0);
        if self.w4c_suspend_ext(c).suspend_x && !v.is_empty() {
            let with = |x| CastMode {
                x,
                ..CastMode::default()
            };
            v = (1..=self.cast_x_max(p))
                .map(|x| (Action::CastX(c, x), with(x)))
                .collect();
        }
        v
    }

    /// `c` has no mana cost (CR 202.1b) but may be cast now for its suspend cost or for {0}.
    pub(super) fn w4c_suspend_castable_without_cost(&self, p: PlayerId, c: ObjId) -> bool {
        let zero = |g: &Game| g.w4c_suspend_zero_from(p, c, CastMode::default()).is_some();
        self.w4csuspend.for_suspend_cost.contains(&c) || self.w4c_suspend_pays_zero(c) || zero(self)
    }

    // ---- As Foretold ----

    /// An As Foretold with which `p` could pay {0} for `c` cast this way.
    fn w4c_suspend_zero_from(&self, p: PlayerId, c: ObjId, mode: CastMode) -> Option<ObjId> {
        self.w4c_suspend_zero_sources(p, c, mode).first().copied()
    }

    /// Every one of them.
    fn w4c_suspend_zero_sources(&self, p: PlayerId, c: ObjId, mode: CastMode) -> Vec<ObjId> {
        let st = &self.w4csuspend;
        if st.zero_off || st.zero_paying.is_some() || st.for_suspend_cost.contains(&c) {
            return Vec::new();
        }
        // CR 118.9a, 107.3b: one alternative cost at most, and X is 0.
        if mode.alt || mode.flashback || mode.x > 0 || self.obj(c).cast_free {
            return Vec::new();
        }
        let d = self.def_of(c);
        let cost = match (&d.omen, d.subsystems.left_cost) {
            (Some(half), _) if mode.mode == Some(OMEN_MODE) => half.cost,
            (_, Some(left)) => left,
            _ => d.cost,
        };
        let mv = cost.mana_value() as i32;
        let usable = self.permanents(p).filter(|&x| {
            self.w4c_suspend_ext(x).free_by_counters
                && self.w4c_suspend_count(x) >= mv
                && !st.zero_used.contains(&(x, self.obj(x).zcc, self.turn))
                && !self.lost_abilities(x)
        });
        let v: Vec<ObjId> = usable.collect();
        // Nothing to save on a spell that costs nothing this way already.
        if v.is_empty() || (!d.zones.no_mana_cost && self.spell_cost(p, c, mode, &[]) == ManaCost::default())
        {
            return Vec::new();
        }
        v
    }

    /// `c` can be cast this way by paying {0} rather than its mana cost.
    pub(super) fn w4c_suspend_zero_affords(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        let Some(source) = self.w4c_suspend_zero_from(p, c, mode) else {
            return false;
        };
        let mut g = self.clone();
        g.w4csuspend.zero_paying = Some((c, source));
        g.mode_affordable(p, c, mode)
    }

    /// The modal double-faced card `c`'s back face can be cast from hand by paying {0}.
    pub(super) fn w4c_suspend_zero_back(&self, p: PlayerId, c: ObjId) -> bool {
        let mut g = self.clone();
        g.obj_mut(c).transformed = true; // as casting it does (CR 712.11b)
        g.w4c_suspend_zero_affords(p, c, CastMode::default())
    }

    /// `card` is being paid for with {0} rather than its mana cost.
    pub(super) fn w4c_suspend_pays_zero(&self, card: ObjId) -> bool {
        self.w4csuspend.zero_paying.is_some_and(|(c, _)| c == card)
    }

    /// `p` begins to cast `card`: whether to use As Foretold is asked when there's a choice. True: the
    /// question is open, and the cast goes on once it's answered.
    pub(super) fn w4c_suspend_zero_offer(&mut self, p: PlayerId, card: ObjId, mode: CastMode) -> bool {
        if self.w4csuspend.zero_answered == Some((card, self.obj(card).zcc)) {
            return false;
        }
        self.w4csuspend.zero_paying = None;
        let sources = self.w4c_suspend_zero_sources(p, card, mode);
        if sources.is_empty() {
            return false;
        }
        let mut g = self.clone();
        g.w4csuspend.zero_off = true;
        let only_way = self.def_of(card).zones.no_mana_cost || !g.mode_affordable(p, card, mode);
        if let ([source], true) = (&sources[..], only_way) {
            self.w4csuspend.zero_paying = Some((card, *source));
            return false;
        }
        self.w4csuspend.zero_ask = Some((p, card, mode));
        let ask = if only_way {
            W4cSuspendAsk::PayZeroWith
        } else {
            W4cSuspendAsk::PayZero
        };
        self.w4c_suspend_ask(p, card, ask);
        true
    }

    /// `card`'s costs were paid.
    pub(super) fn w4c_suspend_cost_paid(&mut self, card: ObjId) {
        if let Some((c, source)) = self.w4csuspend.zero_paying.take() {
            if c == card {
                let (zcc, turn) = (self.obj(source).zcc, self.turn);
                self.w4csuspend.zero_used.retain(|e| e.2 == turn);
                self.w4csuspend.zero_used.push((source, zcc, turn));
            }
        }
        self.w4csuspend.zero_answered = None;
    }

    // ---- questions ----

    fn w4c_suspend_ask(&mut self, player: PlayerId, source: ObjId, k: W4cSuspendAsk) {
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cSuspend(k),
            },
        );
    }

    fn w4c_suspend_hand_cards(&self, p: PlayerId, nonland: bool) -> Vec<ObjId> {
        let mut v = self.players[p].hand.clone();
        v.retain(|&c| !nonland || !self.def_of(c).types.land);
        v
    }

    fn w4c_suspend_dead_creatures(&self, p: PlayerId) -> Vec<ObjId> {
        let mut v = self.players[p].graveyard.clone();
        v.retain(|&c| self.def_of(c).types.creature && !self.is_token(c));
        v
    }

    pub(super) fn w4c_suspend_legal(&self, player: PlayerId, k: W4cSuspendAsk) -> Vec<Action> {
        let picks = |v: Vec<ObjId>| v.into_iter().map(Action::Pick).collect::<Vec<_>>();
        match k {
            W4cSuspendAsk::Travel => vec![Action::Mode(0), Action::Mode(1), Action::Mode(2)],
            W4cSuspendAsk::Order => vec![Action::Mode(0), Action::Mode(1)],
            W4cSuspendAsk::PayZero => vec![Action::Yes, Action::No],
            W4cSuspendAsk::PayZeroWith => {
                let ask = self.w4csuspend.zero_ask;
                picks(ask.map_or(Vec::new(), |(p, c, mode)| {
                    self.w4c_suspend_zero_sources(p, c, mode)
                }))
            }
            W4cSuspendAsk::HandCard { nonland } => {
                let mut v = picks(self.w4c_suspend_hand_cards(player, nonland));
                v.push(Action::No);
                v
            }
            W4cSuspendAsk::SuspendedCard { .. } => picks(self.w4c_suspend_owned(player)),
            W4cSuspendAsk::ReturnCreature => picks(self.w4c_suspend_dead_creatures(player)),
            W4cSuspendAsk::CounterKind { on } => {
                let kinds = self.w4c_suspend_kinds(on);
                kinds.into_iter().map(Action::Mode).collect()
            }
            W4cSuspendAsk::CounterAct { .. } => vec![Action::Mode(0), Action::Mode(1)],
        }
    }

    /// An answer given while something resolves.
    pub(super) fn w4c_suspend_decide(&mut self, player: PlayerId, k: W4cSuspendAsk, a: Action) {
        match (k, a) {
            (W4cSuspendAsk::Travel, Action::Mode(m)) => {
                if let Some(t) = self.w4csuspend.travel.as_mut() {
                    t.answers.push(m);
                }
                self.w4c_suspend_travel_next();
            }
            (W4cSuspendAsk::HandCard { .. }, Action::Pick(c)) => {
                let n = self.def_of(c).cost.mana_value() as i32;
                self.w4c_suspend_exile(c, n);
            }
            (W4cSuspendAsk::SuspendedCard { n }, Action::Pick(c)) => {
                self.w4c_suspend_take(c, i32::from(n), player);
            }
            (W4cSuspendAsk::ReturnCreature, Action::Pick(c)) => self.w4c_suspend_return(player, c),
            (W4cSuspendAsk::CounterKind { on }, Action::Mode(kind)) => {
                self.w4c_suspend_ask(player, on, W4cSuspendAsk::CounterAct { on, kind });
            }
            (W4cSuspendAsk::CounterAct { on, kind }, Action::Mode(m)) => {
                self.w4c_suspend_counter(player, on, kind, m == 0);
            }
            _ => {}
        }
    }

    /// An answer given outside a resolution: before priority, or as a spell is cast.
    pub(super) fn w4c_suspend_decide_outside(&mut self, k: W4cSuspendAsk, a: Action) {
        if matches!(k, W4cSuspendAsk::PayZero | W4cSuspendAsk::PayZeroWith) {
            let Some((p, card, mode)) = self.w4csuspend.zero_ask.take() else {
                return;
            };
            self.w4csuspend.zero_paying = None;
            match a {
                Action::Yes => match self.w4c_suspend_zero_sources(p, card, mode)[..] {
                    [] => {}
                    [source] => self.w4csuspend.zero_paying = Some((card, source)),
                    _ => {
                        self.w4csuspend.zero_ask = Some((p, card, mode));
                        return self.w4c_suspend_ask(p, card, W4cSuspendAsk::PayZeroWith);
                    }
                },
                Action::Pick(source) => self.w4csuspend.zero_paying = Some((card, source)),
                _ => {}
            }
            self.w4csuspend.zero_answered = Some((card, self.obj(card).zcc));
            return self.cast(p, card, mode);
        }
        if !self.w4csuspend.orders.is_empty() {
            let (_, own, last) = self.w4csuspend.orders.remove(0);
            // The one put on the stack last resolves first.
            if a == Action::Mode(1) {
                self.triggered.extend(own);
                self.triggered.push(last);
            } else {
                self.triggered.push(last);
                self.triggered.extend(own);
            }
        }
        let then = self.w4csuspend.order_then;
        self.give_priority(then);
    }

    /// Before `then` gets priority: the order of two abilities of one permanent or card that
    /// triggered together on its last time counter (CR 603.3b). True: a question is open.
    pub(super) fn w4c_suspend_before_priority(&mut self, then: PlayerId) -> bool {
        self.w4csuspend.zero_paying = None;
        self.w4csuspend.zero_answered = None;
        while !self.w4csuspend.orders.is_empty() {
            let (p, source) = (self.w4csuspend.orders[0].0, self.w4csuspend.orders[0].2.source);
            if self.has_left(p) {
                self.w4csuspend.orders.remove(0); // CR 800.4d
                continue;
            }
            self.w4csuspend.order_then = then;
            self.w4c_suspend_ask(p, source, W4cSuspendAsk::Order);
            return true;
        }
        false
    }

    // ---- time travel ----

    /// Time travel (CR 701.56a): each suspended card `p` owns and each permanent `p` controls with a
    /// time counter, one question each.
    fn w4c_suspend_travel(&mut self, p: PlayerId, times: u8) {
        self.w4csuspend.travel = None;
        if times == 0 {
            return;
        }
        let mut objects: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| self.w4c_suspend_count(x) > 0)
            .collect();
        objects.extend(self.w4c_suspend_owned(p));
        self.w4csuspend.travel = Some(W4cSuspendTravel {
            player: p,
            more: times - 1,
            objects,
            answers: Vec::new(),
        });
        self.w4c_suspend_travel_next();
    }

    fn w4c_suspend_travel_next(&mut self) {
        let Some(t) = self.w4csuspend.travel.take() else {
            return;
        };
        let p = t.player;
        if t.objects.is_empty() || self.has_left(p) {
            return; // and nothing for the times after this one
        }
        if let Some(&x) = t.objects.get(t.answers.len()) {
            self.w4csuspend.travel = Some(t);
            return self.w4c_suspend_ask(p, x, W4cSuspendAsk::Travel);
        }
        for (&x, &m) in t.objects.iter().zip(&t.answers) {
            match m {
                1 => self.w4c_suspend_add(x, 1, p),
                2 => self.w4c_suspend_take(x, 1, p),
                _ => {}
            }
        }
        self.w4c_suspend_travel(p, t.more);
    }

    // ---- effects ----

    fn w4c_suspend_who(&self, item: &StackItem, legal: &[bool], who: W4cSuspendWho) -> Option<PlayerId> {
        match who {
            W4cSuspendWho::You => Some(item.controller),
            W4cSuspendWho::Slot(n) => match item.targets.get(n as usize) {
                Some(&Chosen::Player(q)) if legal[n as usize] => Some(q),
                _ => None,
            },
        }
    }

    /// The kinds of counters on `id`; only time counters matter on a card in exile.
    fn w4c_suspend_kinds(&self, id: ObjId) -> Vec<u8> {
        let all = self.w3ch_counters(id).into_iter().map(|(k, _)| k);
        let there = self.obj(id).zone == Zone::Battlefield;
        all.filter(|&k| there || k == 11).collect()
    }

    /// `p` removes a counter of this kind from `id`, or puts another on it.
    fn w4c_suspend_counter(&mut self, p: PlayerId, id: ObjId, kind: u8, remove: bool) {
        let time = kind == 11 || (kind == 9 && self.w4c_suspend_in_kind_counters(id));
        match (time, remove) {
            (true, true) => self.w4c_suspend_take(id, 1, p),
            (true, false) => self.w4c_suspend_add(id, 1, p),
            (false, true) => {
                self.w3ch_remove(id, kind, 1);
            }
            (false, false) => self.w3ch_put(p, id, kind, 1),
        }
    }

    /// The top `n` cards of `p`'s library, the top one first.
    fn w4c_suspend_top(&self, p: PlayerId, n: usize) -> Vec<ObjId> {
        self.players[p].library.iter().rev().take(n).copied().collect()
    }

    fn w4c_suspend_return(&mut self, p: PlayerId, c: ObjId) {
        self.move_to_under(c, p);
        if self.obj(c).zone == Zone::Battlefield {
            self.obj_mut(c).finality = true;
            self.counters_placed(p, 1);
            self.counter_put_on(c);
        }
    }

    /// The last time counter's trigger resolves.
    fn w4c_suspend_last_removed(&mut self, item: &StackItem) {
        let (src, p) = (item.source, item.controller);
        if !self.w4c_suspend_same(item) {
            return;
        }
        if self.obj(src).zone == Zone::Exile {
            let o = self.obj_mut(src);
            o.cast_free = true;
            o.suspend_haste = true;
            self.free_casts.push(src);
            self.free_caster = p;
            self.w4csuspend.window.push(src);
        } else if self.obj(src).zone == Zone::Battlefield
            && self.obj(src).controller == p
            && !self.cant_be_sacrificed(src)
        {
            self.move_to(src, Zone::Graveyard);
            self.sacrificed(src, p);
        }
    }

    pub(super) fn w4c_suspend_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cSuspendEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            W4cSuspendEffect::UpkeepTick | W4cSuspendEffect::RemoveFromSuspendedSource => {
                if self.w4c_suspend_same(item) && self.w4c_suspend_is_suspended(src) {
                    self.w4c_suspend_take(src, 1, p);
                }
            }
            W4cSuspendEffect::LastRemoved => self.w4c_suspend_last_removed(item),
            W4cSuspendEffect::TimeTravel(times) => self.w4c_suspend_travel(p, times),
            W4cSuspendEffect::Draws { who, n } => {
                if let Some(q) = self.w4c_suspend_who(item, legal, who) {
                    for _ in 0..n {
                        self.draw(q);
                    }
                }
            }
            W4cSuspendEffect::MayExileFromHand { who, nonland } => {
                if let Some(q) = self.w4c_suspend_who(item, legal, who) {
                    if !self.w4c_suspend_hand_cards(q, nonland).is_empty() {
                        self.w4c_suspend_ask(q, src, W4cSuspendAsk::HandCard { nonland });
                    }
                }
            }
            W4cSuspendEffect::ExileUntilNonland { n } => {
                for c in self.w4c_suspend_top(p, usize::MAX) {
                    self.w4c_suspend_next_event(); // one card at a time
                    self.move_to(c, Zone::Exile);
                    if !self.def_of(c).types.land {
                        self.w4c_suspend_give(c, i32::from(n));
                        break;
                    }
                }
            }
            W4cSuspendEffect::RevealUntilManaValue { min, n } => {
                let mut rest = Vec::new();
                for c in self.w4c_suspend_top(p, usize::MAX) {
                    let d = self.def_of(c);
                    if !d.types.land && d.cost.mana_value() >= u32::from(min) {
                        self.w4c_suspend_exile(c, i32::from(n));
                        break;
                    }
                    rest.push(c);
                }
                self.put_among_rest(p, rest, false);
            }
            W4cSuspendEffect::ExileTopByManaValue(n) => {
                for c in self.w4c_suspend_top(p, n as usize) {
                    let d = self.def_of(c);
                    let mv = d.cost.mana_value() as i32;
                    let time = if d.types.land { 0 } else { mv };
                    self.w4c_suspend_exile(c, time);
                }
            }
            W4cSuspendEffect::ExileTopToPlay { n, time } => {
                let turn = self.turn;
                for c in self.w4c_suspend_top(p, n as usize) {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        self.obj_mut(c).playable = Some((p, turn));
                        if self.w4c_suspend_printed_cost(c).is_some() {
                            self.w4c_suspend_give(c, i32::from(time));
                        }
                    }
                }
            }
            W4cSuspendEffect::LandFromTop => {
                let mut rest = Vec::new();
                for c in self.w4c_suspend_top(p, usize::MAX) {
                    self.w4c_suspend_next_event(); // one card at a time
                    self.move_to(c, Zone::Exile);
                    if self.def_of(c).types.land {
                        self.move_to_under(c, p);
                        break;
                    }
                    rest.push(c);
                }
                rest.retain(|&c| self.obj(c).zone == Zone::Exile);
                for &c in &rest {
                    self.move_to(c, Zone::Library);
                }
                self.put_among_rest(p, rest, false);
            }
            W4cSuspendEffect::RemoveThatManyFromSuspended => {
                let n = item.amount.clamp(0, 255) as u8;
                match self.w4c_suspend_owned(p)[..] {
                    [] => {}
                    [only] => self.w4c_suspend_take(only, i32::from(n), p),
                    _ => self.w4c_suspend_ask(p, src, W4cSuspendAsk::SuspendedCard { n }),
                }
            }
            W4cSuspendEffect::ExileOwnSpell(n) => {
                let spell = |i: &StackItem| i.kind == StackKind::Spell && i.source == src;
                if self.obj(src).zone == Zone::Stack && self.items.iter().any(spell) {
                    self.items.retain(|i| !spell(i));
                    self.w4c_suspend_exile(src, i32::from(n));
                }
            }
            W4cSuspendEffect::PutOnSource(n) => {
                if self.obj(src).zone == Zone::Battlefield && self.w4c_suspend_same(item) {
                    self.w4c_suspend_add(src, i32::from(n), p);
                }
            }
            W4cSuspendEffect::LookForPermanent { max } => {
                let x = self.w4c_suspend_source_count(item).max(0) as usize;
                let cards = self.w4c_suspend_top(p, x);
                if !cards.is_empty() {
                    let look = Decision::LookPick {
                        cards,
                        pick: Pick::W4cSuspendNonlandPermanentMvAtMost(u32::from(max)),
                        to: LookTo::Battlefield,
                        rest: Some(LookRest::BottomRandom),
                    };
                    self.ask(p, look);
                }
            }
            W4cSuspendEffect::PumpAttackersByCounters => {
                let n: i32 = self.permanents(p).map(|x| self.w4c_suspend_count(x)).sum();
                let combat = self.combat.as_ref();
                for c in combat.map_or(Vec::new(), |c| c.attackers.clone()) {
                    let zcc = self.obj(c).zcc;
                    self.until_eot.push(Modifier {
                        obj: c,
                        zcc,
                        power: n,
                        toughness: n,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W4cSuspendEffect::AddColorlessPerCounter => {
                let n = self.w4c_suspend_source_count(item).clamp(0, 255) as u8;
                if n > 0 {
                    self.run_effect(item, legal, Effect::AddColorless(n));
                }
            }
            W4cSuspendEffect::CastFromHandForSuspendCost => {
                let mut cards = self.players[p].hand.clone();
                cards.retain(|&c| self.w4c_suspend_printed_cost(c).is_some());
                if !cards.is_empty() {
                    self.w4csuspend.for_suspend_cost = cards.clone();
                    self.free_casts = cards;
                    self.free_casts_one = true;
                    self.free_caster = p;
                }
            }
            W4cSuspendEffect::ExileDeadSourceAndSlot { slot, n } => {
                let there = self.obj(src).zone == Zone::Graveyard && self.w4c_suspend_same(item);
                if !there || self.is_token(src) {
                    return;
                }
                self.w4c_suspend_exile(src, i32::from(n));
                if self.obj(src).zone == Zone::Exile {
                    if let Some(c) = Game::slot_object(item, legal, slot) {
                        self.w4c_suspend_next_event(); // "If you do, exile ..."
                        self.w4c_suspend_exile(c, i32::from(n));
                    }
                }
            }
            W4cSuspendEffect::AddRedPerCardInHand { slot } => {
                if let Some(q) = self.w4c_suspend_who(item, legal, W4cSuspendWho::Slot(slot)) {
                    let red = Effect::LaneLpD(crate::effect::LpDEffect::AddRedUntilEndOfTurn);
                    for _ in 0..self.players[q].hand.len() {
                        self.run_effect(item, legal, red);
                    }
                }
            }
            W4cSuspendEffect::ReturnCreatureWithFinality => match self.w4c_suspend_dead_creatures(p)[..] {
                [] => {}
                [only] => self.w4c_suspend_return(p, only),
                _ => self.w4c_suspend_ask(p, src, W4cSuspendAsk::ReturnCreature),
            },
            W4cSuspendEffect::DamagePerSpellFromElsewhere => {
                let (turn, k) = self.w4csuspend.from_elsewhere[p];
                let x = 1 + if turn == self.turn { k as i32 } else { 0 };
                let mut hit = Vec::new();
                for q in self.opponents(p) {
                    hit.push(Target::Player(q));
                    hit.extend(self.creatures(q).map(Target::Object));
                }
                for t in hit {
                    self.deal_damage(src, t, x);
                }
            }
            W4cSuspendEffect::ExileSourceIfEmptyThen(k) => {
                let there = self.obj(src).zone == Zone::Battlefield && self.w4c_suspend_same(item);
                if there && self.w4c_suspend_count(src) == 0 {
                    self.move_to(src, Zone::Exile);
                    if self.obj(src).zone == Zone::Exile {
                        self.triggered.push(Game::w4c_suspend_trigger(src, p, k));
                    }
                }
            }
            W4cSuspendEffect::DamageByCounters { slot } => {
                let n = self.w4c_suspend_source_count(item);
                let t = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) => Target::Player(q),
                    Some(&Chosen::Object(c, _)) => Target::Object(c),
                    _ => return,
                };
                if n <= 0 || !legal[slot as usize] {
                    return;
                }
                if let Target::Object(c) = t {
                    if self.types_of(c).creature {
                        let (zcc, turn) = (self.obj(c).zcc, self.turn);
                        self.obj_mut(c).exile_if_dies = Some((zcc, turn));
                    }
                }
                self.deal_damage(src, t, n);
            }
            W4cSuspendEffect::DamageAllSharingType { slot, n } => {
                if let Some(t) = Game::slot_object(item, legal, slot) {
                    let all = self.battlefield.iter().copied();
                    let hit: Vec<ObjId> = all
                        .filter(|&c| self.types_of(c).creature)
                        .filter(|&c| c == t || self.lpv_shares_creature_type(c, t))
                        .collect();
                    for c in hit {
                        self.deal_damage(src, Target::Object(c), n);
                    }
                }
            }
            W4cSuspendEffect::ChooseCounter { slot } => {
                if let Some(on) = Game::slot_object(item, legal, slot) {
                    match self.w4c_suspend_kinds(on)[..] {
                        [] => {}
                        [kind] => self.w4c_suspend_ask(p, on, W4cSuspendAsk::CounterAct { on, kind }),
                        _ => self.w4c_suspend_ask(p, on, W4cSuspendAsk::CounterKind { on }),
                    }
                }
            }
            W4cSuspendEffect::AlsoSubtypeThisTurn { slot, subtype } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let change = TypeChange {
                        turn: self.turn,
                        subtypes: subtype,
                        ..TypeChange::default()
                    };
                    self.add_type_change(c, change);
                }
            }
        }
    }
}
