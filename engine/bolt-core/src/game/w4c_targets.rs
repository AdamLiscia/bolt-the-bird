//! Push 4 core, lane targets: target lists (CR 115.1, 115.3, 601.2c, 601.2d, 608.2b).
//!
//! A [`W4cTargetsRule`] on a target slot ([`Filter::w4c`]) says how that slot goes with the
//! ability's other targets. A "target" word with several targets is, as everywhere in this engine,
//! the same filter repeated once per possible target, with `Ability::min_targets` for "up to" and
//! "any number of" (CR 601.2c: zero is a legal number for both). The rule is part of the filter, so
//! every slot of a word carries it.
//!
//! - [`W4cTargetsRule::other_than`]: "another target", "any other target": not the object or player
//!   in that earlier slot. The earlier slot only offers choices that leave this one a legal choice,
//!   and the spell or ability needs such a pair to be cast, activated or put on the stack.
//! - [`W4cTargetsRule::at_most`]: "up to X target ...", X a [`W4cTargetsCount`] ("up to X" with the
//!   X paid for has `Filter::up_to_x` already).
//! - [`W4cTargetsRule::total`]: "... with total power / total mana value N or less".
//! - [`W4cTargetsRule::different_names`]: "... with different names".
//! - [`W4cTargetsRule::divide`]: "X damage divided as you choose among": the total, a
//!   [`W4cTargetsDivide`], instead of `Ability::divide` (use it with `Effect::DividedDamage` or
//!   `Effect::DividedCounters`). Each target gets at least 1 (CR 601.2d), so there are never more
//!   targets than the total.
//! - [`W4cTargetsRule::skippable`]: "up to one target A ... up to one target B": `Action::No` on
//!   this word goes on to the next word instead of ending the choice. The slots left empty hold a
//!   placeholder, the ability's controller, which is never a legal target of a word that can't
//!   target players (so a skippable word must not). If nothing at all is chosen the placeholders
//!   are dropped: the spell has no targets and resolves (CR 608.2b).
//! - [`W4cTargetsRule::exiled_with_source`]: "target card exiled with this creature": a card its
//!   source exiled until it leaves the battlefield (`Game::links`).
//! - [`W4cTargetsRule::creature_or_planeswalker_card`]: such a card in a graveyard.
//!
//! One target for each opponent or player is lane PD's `Filter::lp_pd_slot`; it isn't repeated here.
//!
//! # When a number is read
//! As the targets are chosen, before costs are paid (CR 601.2c, 601.2h), and never again: a target
//! list that has grown too long or too big by the time it resolves is still all legal, and each
//! target is checked alone (CR 608.2b).
//! For a permanent's triggered abilities, X and the times it was kicked are the ones it entered with
//! (CR 107.3m, 702.33), remembered in [`W4cTargetsState`] in case it has left by then.
//!
//! Every hook in game.rs is behind [`W4cTargetsState::on`] or a rule field that's off by default.

use super::*;
use std::borrow::Cow;

/// How many targets "up to X target ..." allows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cTargetsCount {
    /// No limit but the number of slots.
    #[default]
    Any,
    /// The number of times the source was kicked (Marshal's Anthem).
    TimesKicked,
    /// The number of opponents you have (Rot Hulk).
    Opponents,
    /// The trigger's amount (The Wise Mothman, Vitality Hunter).
    Amount,
    /// The number of permanents with this subtype you control (Endurance Bobblehead).
    YouControl(&'static str),
    /// The number of counters of its own kind on the source (Vile Requiem).
    KindCountersOnSource,
}

/// What the targets of one word may add up to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cTargetsTotal {
    #[default]
    Any,
    /// "with total power N or less" (Reunion of the House).
    PowerAtMost(i32),
    /// "with total mana value N or less" (Scout for Survivors).
    ManaValueAtMost(u8),
    /// "with total mana value X or less" (Rampaging Yao Guai).
    ManaValueAtMostX,
}

/// The total a word divides among its targets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cTargetsDivide {
    /// Not divided by this rule.
    #[default]
    No,
    /// X (Fire Covenant).
    X,
    /// The greatest power among creatures you control (Monstrous Onslaught).
    GreatestPowerYouControl,
}

/// How a target slot goes with the others (see the module doc).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cTargetsRule {
    pub other_than: Option<u8>,
    pub at_most: W4cTargetsCount,
    pub total: W4cTargetsTotal,
    pub different_names: bool,
    pub divide: W4cTargetsDivide,
    pub skippable: bool,
    pub exiled_with_source: bool,
    pub creature_or_planeswalker_card: bool,
}

impl W4cTargetsRule {
    /// No rule: every filter's default.
    pub const NONE: W4cTargetsRule = W4cTargetsRule {
        other_than: None,
        at_most: W4cTargetsCount::Any,
        total: W4cTargetsTotal::Any,
        different_names: false,
        divide: W4cTargetsDivide::No,
        skippable: false,
        exiled_with_source: false,
        creature_or_planeswalker_card: false,
    };
}

/// Lane targets' effects ([`Effect::LaneW4cTargets`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTargetsEffect {
    /// Return every target card (still in a graveyard) to the battlefield under your control, as one
    /// event.
    ReturnTargets,
    /// Put the card in `slot`, exiled with the source, into its owner's graveyard (Bronzebeak
    /// Foragers).
    ExiledCardToGraveyard(u8),
    /// The permanent in `slot` becomes an artifact creature until end of turn; if it's not a
    /// Vehicle, with base power and toughness 1/1 (Katsumasa).
    BecomesArtifactCreature(u8),
    /// The players in slots `a` and `b` each reveal the top card of their library, each lose life
    /// equal to the mana value of the card the other revealed, then each put the card they revealed
    /// into their hand (Parker Luck).
    RevealTopsLoseOthersManaValue { a: u8, b: u8 },
    /// The creature in `from` deals damage equal to its power to the creature, planeswalker, battle
    /// or player in `to`, then you sacrifice it (Special Move).
    SlotDealsPowerThenSacrificed { from: u8, to: u8 },
}

/// Lane targets' state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cTargetsState {
    /// Some object in the game has an ability with a [`W4cTargetsRule`] (never cleared).
    pub on: bool,
    /// Permanents that entered with an X or kicked, the latest entry of each: (the permanent, X, the
    /// times it was kicked).
    entered: Vec<(ObjId, u8, u8)>,
}

/// Whether `a` has a target slot with a rule.
fn has_rule(a: &Ability) -> bool {
    a.targets.iter().any(|f| f.w4c != W4cTargetsRule::NONE) || a.modes.iter().any(has_rule)
}

/// Whether a card has an ability with a rule.
fn def_has_rule(d: &CardDef) -> bool {
    std::iter::once(d).chain(d.back.as_deref()).any(|f| {
        let spells = [&f.spell, &f.kicked_spell, &f.overload_spell];
        spells.into_iter().flatten().any(has_rule)
            || f.modes.iter().any(has_rule)
            || f.omen.as_ref().is_some_and(|o| has_rule(&o.spell))
            || f.triggers.iter().any(|t| has_rule(&t.ability))
            || f.activated.iter().any(|a| has_rule(&a.ability))
            || f.loyalty_abilities.iter().any(|a| has_rule(&a.1))
    })
}

/// The slots of the same "target" word as `slot`: the run of its filter around it.
fn word(filters: &[Filter], slot: usize) -> std::ops::Range<usize> {
    let f = &filters[slot];
    let before = filters[..slot].iter().rev().take_while(|g| *g == f).count();
    let after = filters[slot..].iter().take_while(|g| *g == f).count();
    slot - before..slot + after
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4ct_note_def(&mut self, def: usize) {
        if !self.w4ct.on {
            self.w4ct.on = def_has_rule(&self.defs[def]);
        }
    }

    /// State-based actions put permanents into graveyards: control "for as long as this Saga remains
    /// on the battlefield" (The Super Hero Civil War) ends as the Saga leaves (CR 611.2b, 714.4), before
    /// anyone gets priority. Only for this lane's cards: for others it ends the next time state-based
    /// actions are checked, as before.
    pub(super) fn w4ct_control_ends(&mut self) {
        let all = std::mem::take(&mut self.lppa.control_while_on_battlefield);
        let (mine, others): (Vec<_>, Vec<_>) = all.into_iter().partition(|e| def_has_rule(self.def_of(e.2)));
        self.lppa.control_while_on_battlefield = mine;
        self.lppa_control_while();
        self.lppa.control_while_on_battlefield.extend(others);
    }

    /// `id` entered the battlefield: its X and kicks, for its triggers (CR 107.3m).
    pub(super) fn w4ct_entered(&mut self, id: ObjId) {
        let (x, kicks) = (self.obj(id).x, self.times_kicked(id));
        self.w4ct.entered.retain(|e| e.0 != id);
        if x > 0 || kicks > 0 {
            self.w4ct.entered.push((id, x, kicks));
        }
    }

    /// `item`'s X: its own, or for a trigger without one, its source's as it entered.
    fn w4ct_x(&self, item: &StackItem) -> u32 {
        if item.x > 0 || !matches!(item.kind, StackKind::Trigger(_)) {
            return item.x as u32;
        }
        let entered = self.w4ct.entered.iter().find(|e| e.0 == item.source);
        entered.map_or(0, |e| e.1 as u32)
    }

    /// The most targets a word with this limit may have, now.
    fn w4ct_most(&self, item: &StackItem, n: W4cTargetsCount) -> usize {
        let p = item.controller;
        match n {
            W4cTargetsCount::Any => usize::MAX,
            W4cTargetsCount::TimesKicked => {
                if matches!(item.kind, StackKind::Trigger(_)) {
                    let entered = self.w4ct.entered.iter().find(|e| e.0 == item.source);
                    entered.map_or(0, |e| e.2 as usize)
                } else {
                    self.times_kicked(item.source) as usize
                }
            }
            W4cTargetsCount::Opponents => self.opponents(p).count(),
            W4cTargetsCount::Amount => item.amount.max(0) as usize,
            W4cTargetsCount::YouControl(sub) => {
                self.permanents(p).filter(|&x| self.has_subtype(x, sub)).count()
            }
            W4cTargetsCount::KindCountersOnSource => self.obj(item.source).kind_counters.max(0) as usize,
        }
    }

    /// The total `item`'s first word divides, if it has such a rule (`Game::divide_total`).
    pub(super) fn w4ct_divide(&self, item: &StackItem) -> Option<u8> {
        let n = match self.ability_of(item).targets.first()?.w4c.divide {
            W4cTargetsDivide::No => return None,
            W4cTargetsDivide::X => self.w4ct_x(item) as i32,
            W4cTargetsDivide::GreatestPowerYouControl => {
                let powers = self.creatures(item.controller).map(|c| self.power(c));
                powers.max().unwrap_or(0)
            }
        };
        Some(n.clamp(0, u8::MAX as i32) as u8)
    }

    /// `t` as it's recorded once chosen.
    fn w4ct_chosen(&self, t: Target) -> Chosen {
        match t {
            Target::Player(q) => Chosen::Player(q),
            Target::Object(x) => Chosen::Object(x, self.obj(x).zcc),
        }
    }

    /// Whether `t` in `slot` goes with `item`'s other targets: "another", the total and the names.
    fn w4ct_goes_with(&self, item: &StackItem, filters: &[Filter], slot: usize, t: Target) -> bool {
        let Some(f) = filters.get(slot) else {
            return true;
        };
        let rule = f.w4c;
        if let Some(first) = rule.other_than {
            if item.targets.get(first as usize) == Some(&self.w4ct_chosen(t)) {
                return false; // CR 115.3
            }
        }
        if rule.total == W4cTargetsTotal::Any && !rule.different_names {
            return true;
        }
        let Target::Object(x) = t else { return true };
        let others: Vec<ObjId> = word(filters, slot)
            .filter(|&i| i != slot)
            .filter_map(|i| match item.targets.get(i) {
                Some(&Chosen::Object(o, _)) => Some(o),
                _ => None,
            })
            .collect();
        if rule.different_names && others.iter().any(|&o| self.def_of(o).name == self.def_of(x).name) {
            return false;
        }
        let all = || others.iter().copied().chain(std::iter::once(x));
        let mana = || all().map(|o| self.def_of(o).cost.mana_value()).sum::<u32>();
        match rule.total {
            W4cTargetsTotal::Any => true,
            W4cTargetsTotal::PowerAtMost(n) => all().map(|o| self.grow_power_of(o)).sum::<i32>() <= n,
            W4cTargetsTotal::ManaValueAtMost(n) => mana() <= n as u32,
            W4cTargetsTotal::ManaValueAtMostX => mana() <= self.w4ct_x(item),
        }
    }

    /// Whether the slots of `filters` before `required` that `item` hasn't filled can all be (CR
    /// 601.2c), each with a target the later ones can go with.
    fn w4ct_can_finish(&self, item: &StackItem, filters: &[Filter], required: usize) -> bool {
        let slot = item.targets.len();
        if slot >= required.min(filters.len()) {
            return true;
        }
        let f = &filters[slot];
        let same = Game::same_word_slots(filters, slot);
        self.candidates(f, item.controller).into_iter().any(|t| {
            let chosen = self.w4ct_chosen(t);
            if !self.slot_ok(item, f, t)
                || same.iter().any(|&i| item.targets.get(i) == Some(&chosen))
                || !self.w4ct_goes_with(item, filters, slot, t)
            {
                return false;
            }
            let mut next = item.clone();
            next.targets.push(chosen);
            self.w4ct_can_finish(&next, filters, required)
        })
    }

    /// Whether an "another target" among `ability`'s required targets has a legal choice (for
    /// `Game::trigger_can_target`).
    pub(super) fn w4ct_can_choose(&self, item: &StackItem, ability: &Ability) -> bool {
        let filters = &ability.targets;
        let required = ability.min_targets.unwrap_or(filters.len()).min(filters.len());
        filters[..required].iter().all(|f| f.w4c.other_than.is_none())
            || self.w4ct_can_finish(item, filters, required)
    }

    /// While choosing targets: only those the next slot's rule allows with the ones chosen so far.
    pub(super) fn w4ct_options(&self, c: &Choosing, options: &mut Vec<Target>) {
        let (item, ability) = (&c.item, self.ability_of(&c.item));
        let (filters, slot) = (&ability.targets, c.item.targets.len());
        let Some(f) = filters.get(slot) else {
            return;
        };
        let rule = f.w4c;
        if slot - word(filters, slot).start >= self.w4ct_most(item, rule.at_most) {
            options.clear();
        }
        // CR 601.2d: each target gets at least 1.
        if rule.divide != W4cTargetsDivide::No && slot >= self.divide_total(item) as usize {
            options.clear();
        }
        options.retain(|&t| self.w4ct_goes_with(item, filters, slot, t));
        let required = ability.min_targets.unwrap_or(filters.len()).min(filters.len());
        if slot < required && filters[slot..required].iter().any(|g| g.w4c.other_than.is_some()) {
            options.retain(|&t| {
                let mut next = item.clone();
                next.targets.push(self.w4ct_chosen(t));
                self.w4ct_can_finish(&next, filters, required)
            });
        }
    }

    /// Changing a target (CR 115.7): whether `t` may be the new target in `slot` of `item`.
    pub(super) fn w4ct_new_target_ok(&self, item: &StackItem, slot: usize, t: Target) -> bool {
        !self.w4ct.on
            || (!self.w4ct_is_skipped(item, slot)
                && self.w4ct_goes_with(item, &self.ability_of(item).targets, slot, t))
    }

    /// Whether `slot` of `item` holds a skipped word's placeholder.
    fn w4ct_is_skipped(&self, item: &StackItem, slot: usize) -> bool {
        self.ability_of(item)
            .targets
            .get(slot)
            .is_some_and(|f| f.w4c.skippable)
            && matches!(item.targets.get(slot), Some(Chosen::Player(_)))
    }

    /// How many of `item`'s targets are placeholders.
    pub(super) fn w4ct_skipped(&self, item: &StackItem) -> usize {
        if !self.w4ct.on {
            return 0;
        }
        (0..item.targets.len())
            .filter(|&i| self.w4ct_is_skipped(item, i))
            .count()
    }

    /// The slots of `item` that hold a chosen target, if its ability has a skippable word: a skipped
    /// slot is no target (CR 115.1), so "targets only", "a single target" and the like go by these.
    /// `None`, almost always: every slot does.
    fn w4ct_chosen_slots(&self, item: &StackItem) -> Option<Vec<usize>> {
        if !self.w4ct.on || !self.ability_of(item).targets.iter().any(|f| f.w4c.skippable) {
            return None;
        }
        let slots = 0..item.targets.len();
        Some(slots.filter(|&i| !self.w4ct_is_skipped(item, i)).collect())
    }

    /// `item`'s targets, without the placeholders of skipped slots.
    pub(super) fn w4ct_real_targets<'a>(&self, item: &'a StackItem) -> Cow<'a, [Chosen]> {
        match self.w4ct_chosen_slots(item) {
            None => Cow::Borrowed(&item.targets),
            Some(slots) => slots.into_iter().map(|i| item.targets[i]).collect(),
        }
    }

    /// What the targets of `item` must be, for a new target every one of them could be: the filters of
    /// the slots with a target, if it has a skippable word (`None`: the caller's own).
    pub(super) fn w4ct_real_filters(&self, item: &StackItem) -> Option<Vec<Filter>> {
        let filters = &self.ability_of(item).targets;
        let slots = self.w4ct_chosen_slots(item)?;
        Some(
            slots
                .into_iter()
                .filter_map(|i| filters.get(i).copied())
                .collect(),
        )
    }

    /// The targets of a copy of `item` that targets only `t`: a slot skipped for the original is
    /// skipped for the copy (CR 707.10: the number of targets isn't changed).
    pub(super) fn w4ct_all_to(&self, item: &StackItem, t: Chosen) -> Vec<Chosen> {
        let mut targets = vec![t; item.targets.len()];
        for (i, new) in targets.iter_mut().enumerate() {
            if self.w4ct.on && self.w4ct_is_skipped(item, i) {
                *new = item.targets[i];
            }
        }
        targets
    }

    /// The one slot of `item` with a target, if it has a single target.
    pub(super) fn w4ct_single_slot(&self, item: &StackItem) -> Option<usize> {
        match self.w4ct_chosen_slots(item) {
            None => (item.targets.len() == 1).then_some(0),
            Some(slots) => (slots.len() == 1).then(|| slots[0]),
        }
    }

    /// `Action::No` while choosing targets. On a skippable word with another word after it: on to
    /// that word (returns true). Otherwise choosing is over, and if nothing was chosen the
    /// placeholders go.
    pub(super) fn w4ct_next_word(&mut self) -> bool {
        let Some(c) = self.choosing.as_ref() else {
            return false;
        };
        let (filters, slot) = (&self.ability_of(&c.item).targets, c.item.targets.len());
        let next = filters
            .get(slot)
            .filter(|f| f.w4c.skippable)
            .map(|_| word(filters, slot).end)
            .filter(|&n| n < filters.len());
        let nothing = slot > 0 && self.w4ct_skipped(&c.item) == slot;
        let c = self.choosing.as_mut().expect("choosing targets");
        if let Some(n) = next {
            let placeholder = Chosen::Player(c.item.controller);
            c.item.targets.resize(n, placeholder);
            return true;
        }
        if nothing {
            c.item.targets.clear();
        }
        false
    }

    /// The exiled cards `f` may target (for `Game::candidates`).
    pub(super) fn w4ct_exiled(&self, f: &Filter) -> Vec<Target> {
        if !f.w4c.exiled_with_source {
            return Vec::new();
        }
        self.exile.iter().map(|&c| Target::Object(c)).collect()
    }

    /// Whether `id` is a card a permanent on the battlefield exiled until it leaves (for
    /// `Game::target_ok`; `w4ct_card_ok` checks which permanent).
    pub(super) fn w4ct_exiled_ok(&self, id: ObjId) -> bool {
        self.obj(id).zone == Zone::Exile && self.links.iter().any(|l| l.2 == id)
    }

    /// The rules about a card alone (for `Game::slot_ok`).
    pub(super) fn w4ct_card_ok(&self, item: &StackItem, f: &Filter, x: ObjId) -> bool {
        if f.w4c.creature_or_planeswalker_card {
            let t = self.def_of(x).types;
            if !(t.creature || t.planeswalker) {
                return false;
            }
        }
        if f.w4c.exiled_with_source {
            let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
            return self.links.contains(&(item.source, zcc, x));
        }
        true
    }

    pub(super) fn w4ct_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cTargetsEffect) {
        let p = item.controller;
        match e {
            W4cTargetsEffect::ReturnTargets => {
                let cards: Vec<ObjId> = (0..item.targets.len() as u8)
                    .filter_map(|n| Game::slot_object(item, legal, n))
                    // An instant or sorcery card (a kindred one) stays where it is (CR 304.4, 307.4).
                    .filter(|&c| self.obj(c).zone == Zone::Graveyard && self.def_of(c).types.is_permanent())
                    .collect();
                for &c in &cards {
                    self.move_to_under(c, p);
                }
                self.entered_together(&cards);
            }
            W4cTargetsEffect::ExiledCardToGraveyard(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone == Zone::Exile {
                    self.links.retain(|l| l.2 != c);
                    self.move_to(c, Zone::Graveyard);
                }
            }
            W4cTargetsEffect::BecomesArtifactCreature(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(id).zone != Zone::Battlefield {
                    return;
                }
                // CR 301.7b: a Vehicle that becomes a creature has its printed power and toughness.
                let (power, toughness) = if self.has_subtype(id, "Vehicle") {
                    let d = self.def_of(id);
                    (d.power, d.toughness)
                } else {
                    (1, 1)
                };
                let turn = self.turn;
                self.obj_mut(id).eot_creature = Some((turn, power, toughness, "", Keywords::NONE));
            }
            W4cTargetsEffect::RevealTopsLoseOthersManaValue { a, b } => {
                let player = |slot: u8| match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) if legal[slot as usize] => Some(q),
                    _ => None,
                };
                let players = [player(a), player(b)];
                let cards = players.map(|q| q.and_then(|q| self.players[q].library.last().copied()));
                let mana = cards.map(|c| c.map_or(0, |c| self.def_of(c).cost.mana_value() as i32));
                for (q, n) in [(players[0], mana[1]), (players[1], mana[0])] {
                    if let (Some(q), true) = (q, n > 0) {
                        self.lose_life(q, n);
                    }
                }
                for c in cards.into_iter().flatten() {
                    if self.obj(c).zone == Zone::Library {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            W4cTargetsEffect::SlotDealsPowerThenSacrificed { from, to } => {
                let Some(c) = Game::slot_object(item, legal, from) else {
                    return;
                };
                if self.obj(c).zone != Zone::Battlefield {
                    return;
                }
                let target = match item.targets.get(to as usize) {
                    Some(&Chosen::Player(q)) if legal[to as usize] => Some(Target::Player(q)),
                    _ => Game::slot_object(item, legal, to).map(Target::Object),
                };
                let power = self.power(c);
                if let (Some(t), true) = (target, power > 0) {
                    self.deal_damage(c, t, power);
                }
                let mine = self.obj(c).zone == Zone::Battlefield && self.obj(c).controller == p;
                if mine && !self.cant_be_sacrificed(c) {
                    self.move_to(c, Zone::Graveyard);
                    self.sacrificed(c, p);
                }
            }
        }
    }
}
