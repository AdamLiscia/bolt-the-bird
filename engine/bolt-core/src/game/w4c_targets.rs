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
//!   targets than the total. Slots of an earlier word without the rule get none of it, and its
//!   player may be chosen again here ("... among any number of targets. Target opponent ...",
//!   CR 115.3); `W4cTargetsEffect::DividedDamageFrom` deals it.
//! - [`W4cTargetsRule::exactly_x`]: "X target ...", the last word of an ability, after any others.
//!   `Ability::min_targets` counts the words before it. An X with too few legal targets can't be
//!   chosen, and neither can an earlier target that leaves too few (`W4cP11Check::GraveyardOf`).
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
use crate::W4cP11Check;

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

/// Among what an effect distributes counters without targeting (CR 608.2d: chosen as it resolves).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTargetsAmong {
    /// "any number of creatures you control" (Vastwood Hydra).
    YourCreatures,
    /// "it and any number of commanders", the source and anyone's (Stumpsquall Hydra).
    SourceAndCommanders,
}

/// How many counters [`W4cTargetsEffect::Distribute`] distributes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTargetsNumber {
    /// X, the source's as it entered for its trigger.
    X,
    /// The +1/+1 counters the source had as it left the battlefield (CR 603.10a).
    LastPlusCountersOnSource,
}

/// The choice an effect of this lane waits for. The decisions are existing ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum W4cTargetsAsk {
    /// `Decision::ChooseNumber`: X, for "you may pay {X}{X}" (0: don't).
    PayTwiceX { source: ObjId, trigger: usize },
    /// `Decision::PickOneOf`: the creature to exile until `source` leaves.
    ExileUntilLeaves { source: ObjId, trigger: usize },
    /// `Decision::DistributeCounters`: where the next counter goes.
    /// (`source` is `None` once it has left).
    Distribute {
        source: Option<ObjId>,
        among: W4cTargetsAmong,
    },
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
    /// A printed number (Fiery Justice), for a word that isn't the ability's only one.
    Fixed(u8),
    /// The trigger's amount (Yannik).
    Amount,
    /// "up to that many", the life you gained this turn (Lathiel): the last target's share is chosen
    /// too.
    UpToLifeGained,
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
    pub exactly_x: bool,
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
        exactly_x: false,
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
    /// The source deals the divided damage to the targets from slot `.0` on (Fiery Justice).
    DividedDamageFrom(u8),
    /// Exile the cards in the slots from `first` on. For each card exiled this way, the player in
    /// `player` loses 1 life and you gain 1 life (Suffer the Past).
    ExileCardsDrain { player: u8, first: u8 },
    /// A +1/+1 counter on the permanent in the slot if it's a creature, and a loyalty counter if it's
    /// a planeswalker (Forge of Heroes).
    CounterByType(u8),
    /// Put `n` +1/+1 counters on the permanent in `slot`. When you do, the source's trigger of this
    /// index (CR 603.12; Dimension X Pizzasaur).
    CountersThen { slot: u8, n: i32, trigger: usize },
    /// "You may pay {X}{X}. When you do, ...": the source's trigger of this index, with that X (Numa).
    MayPayTwiceXThen(usize),
    /// Exile another creature you control until the source leaves the battlefield. When you do, the
    /// source's trigger of this index, its amount the creature's power as it last existed (Yannik).
    ExileAnotherUntilLeavesThen(usize),
    /// Distribute that many +1/+1 counters, one at a time chosen by you, all put as one for each
    /// permanent. `may`: "you may".
    Distribute {
        among: W4cTargetsAmong,
        n: W4cTargetsNumber,
        may: bool,
    },
    /// Exile the targets. For each one exiled this way, its controller creates a `def` token (Curse of
    /// the Swine).
    ExileTargetsTokenEach(usize),
    /// The targets' owners shuffle them into their libraries. Each player who controlled one exiles
    /// cards from the top of their library until a nonland card, puts the rest on the bottom in a
    /// random order, and may cast that card without paying its mana cost, in turn order (CR 101.4;
    /// Guff Rewrites History).
    ShuffleAwayThenFreeCasts,
}

/// Lane targets' state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cTargetsState {
    /// Some object in the game has an ability with a [`W4cTargetsRule`] (never cleared).
    pub on: bool,
    /// Permanents that entered with an X or kicked: (the permanent, its zone-change count, X, the times
    /// it was kicked). An older entry of the same card stays while one of its abilities waits.
    entered: Vec<(ObjId, u32, u8, u8)>,
    /// The choice being made for one of this lane's effects.
    ask: Option<W4cTargetsAsk>,
    /// Exiled cards still to be offered, one player after another: (who may cast it, the card, its
    /// zone-change count).
    free_casts: Vec<(PlayerId, ObjId, u32)>,
    /// Whose free-cast window of this lane is open.
    window: Option<PlayerId>,
}

/// Whether `a` has a target slot with a rule, or one of this lane's effects.
fn has_rule(a: &Ability) -> bool {
    a.targets
        .iter()
        .any(|f| f.w4c != W4cTargetsRule::NONE || f.w4c_p11.contains(&W4cP11Check::BlockingEquipped))
        || a.effects.iter().any(|e| matches!(e, Effect::LaneW4cTargets(_)))
        || a.modes.iter().any(has_rule)
}

/// The first slot of `filters`' "X target ..." word, if it ends in one.
fn exact_word(filters: &[Filter]) -> Option<usize> {
    let last = filters.len().checked_sub(1)?;
    filters[last].w4c.exactly_x.then(|| word(filters, last).start)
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
        let resolving = self.resolving.as_ref().map(|r| &r.item);
        let mut waiting = self.items.iter().chain(&self.triggered).chain(resolving);
        if !waiting.any(|i| i.source == id) {
            self.w4ct.entered.retain(|e| e.0 != id);
        }
        if x > 0 || kicks > 0 || self.w4ct.entered.iter().any(|e| e.0 == id) {
            let zcc = self.obj(id).zcc;
            self.w4ct.entered.push((id, zcc, x, kicks));
        }
    }

    /// The X and kicks `item`'s source entered with: the object it triggered as, not one that came
    /// back since (CR 400.7).
    fn w4ct_entry(&self, item: &StackItem) -> (u8, u8) {
        let mut all = self.w4ct.entered.iter().rev().filter(|e| e.0 == item.source);
        // It may have left before the trigger went on the stack, so its count can be a later one.
        let its = all.find(|e| item.source_zcc.is_none_or(|z| e.1 <= z));
        its.map_or((0, 0), |e| (e.2, e.3))
    }

    /// `item`'s X: its own, or for a trigger without one, its source's as it entered.
    fn w4ct_x(&self, item: &StackItem) -> u32 {
        if item.x > 0 || !matches!(item.kind, StackKind::Trigger(_)) {
            return item.x as u32;
        }
        self.w4ct_entry(item).0 as u32
    }

    /// The most targets a word with this limit may have, now.
    fn w4ct_most(&self, item: &StackItem, n: W4cTargetsCount) -> usize {
        let p = item.controller;
        match n {
            W4cTargetsCount::Any => usize::MAX,
            W4cTargetsCount::TimesKicked => {
                if matches!(item.kind, StackKind::Trigger(_)) {
                    self.w4ct_entry(item).1 as usize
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

    /// How many targets `item` must have, with "X target ...".
    fn w4ct_required(&self, item: &StackItem, ability: &Ability) -> usize {
        match exact_word(&ability.targets) {
            Some(first) => first + self.w4ct_x(item) as usize,
            None => ability.min_targets.unwrap_or(ability.targets.len()),
        }
    }

    /// The rule `item`'s ability divides a total by.
    fn w4ct_divide_rule(&self, item: &StackItem) -> W4cTargetsDivide {
        let mut rules = self.ability_of(item).targets.iter().map(|f| f.w4c.divide);
        rules.find(|&d| d != W4cTargetsDivide::No).unwrap_or_default()
    }

    /// The total `item` divides, if it has such a rule (`Game::divide_total`).
    pub(super) fn w4ct_divide(&self, item: &StackItem) -> Option<u8> {
        let n = match self.w4ct_divide_rule(item) {
            W4cTargetsDivide::No => return None,
            W4cTargetsDivide::Fixed(n) => n as i32,
            W4cTargetsDivide::Amount => item.amount,
            W4cTargetsDivide::UpToLifeGained => self.life_gained_this_turn[item.controller],
            W4cTargetsDivide::X => self.w4ct_x(item) as i32,
            W4cTargetsDivide::GreatestPowerYouControl => {
                let powers = self.creatures(item.controller).map(|c| self.power(c));
                powers.max().unwrap_or(0)
            }
        };
        Some(n.clamp(0, u8::MAX as i32) as u8)
    }

    /// All targets are chosen (`Game::finish_choosing`): the slots before the divided word get
    /// nothing. Whether another share must be asked for: with "up to that many", the last one too.
    pub(super) fn w4ct_ask_share(&self, item: &mut StackItem) -> bool {
        let rule = self.w4ct_divide_rule(item);
        if rule == W4cTargetsDivide::No {
            return false;
        }
        let filters = &self.ability_of(item).targets;
        let undivided = |i: usize| {
            filters
                .get(i)
                .is_some_and(|f| f.w4c.divide == W4cTargetsDivide::No)
        };
        while item.division.len() < item.targets.len() && undivided(item.division.len()) {
            item.division.push(0);
        }
        rule == W4cTargetsDivide::UpToLifeGained && item.division.len() < item.targets.len()
    }

    /// A target was just chosen. "Blocking equipped creature" means the one equipped now, even if the
    /// Equipment moves or leaves (its ruling). Returns whether "X target ..." has them all.
    pub(super) fn w4ct_target_chosen(&mut self) -> bool {
        let Some(c) = self.choosing.as_ref() else {
            return false;
        };
        let (item, ability) = (&c.item, self.ability_of(&c.item));
        let done =
            exact_word(&ability.targets).is_some() && item.targets.len() >= self.w4ct_required(item, ability);
        let blocking = |f: &Filter| f.w4c_p11.contains(&W4cP11Check::BlockingEquipped);
        if ability.targets.iter().any(blocking) {
            let host = self.obj(item.source).attached_to.map(|a| a.0);
            self.choosing.as_mut().expect("choosing targets").item.extra = host;
        }
        done
    }

    /// "X target ...": whether choosing can't stop yet.
    pub(super) fn w4ct_must_continue(&self, c: &Choosing) -> bool {
        let ability = self.ability_of(&c.item);
        exact_word(&ability.targets).is_some() && c.item.targets.len() < self.w4ct_required(&c.item, ability)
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
        if slot >= required {
            return true;
        }
        let Some(f) = filters.get(slot) else {
            return false; // more than there are slots
        };
        let same = Game::same_word_slots(filters, slot);
        if f.w4c.exactly_x {
            // The last word, any of its targets as good as another: count them.
            let taken = |t| {
                same.iter()
                    .any(|&i| item.targets.get(i) == Some(&self.w4ct_chosen(t)))
            };
            let mut legal = self.candidates(f, item.controller);
            legal.retain(|&t| self.slot_ok(item, f, t) && !taken(t));
            return legal.len() >= required - slot;
        }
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

    /// Whether `card` can be cast by `p` with this X: always, unless it has "X target ..." and too few
    /// are legal.
    pub(super) fn w4ct_x_ok(&self, p: PlayerId, card: ObjId, x: u8) -> bool {
        let spell = self.def_of(card).spell.as_ref();
        spell
            .filter(|a| exact_word(&a.targets).is_some())
            .is_none_or(|a| {
                let item = StackItem {
                    x,
                    ..Game::casting(card, p)
                };
                self.w4ct_can_choose(&item, a)
            })
    }

    /// Whether `ability`'s required targets have a legal choice together, if it has "another target"
    /// or "X target ..." among them (for `Game::trigger_can_target`).
    pub(super) fn w4ct_can_choose(&self, item: &StackItem, ability: &Ability) -> bool {
        let filters = &ability.targets;
        let required = self.w4ct_required(item, ability);
        let first = &filters[..required.min(filters.len())];
        (first.iter().all(|f| f.w4c.other_than.is_none()) && exact_word(filters).is_none())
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
        let start = word(filters, slot).start;
        if rule.divide != W4cTargetsDivide::No {
            // A player who is another word's target can be this one's too (CR 115.3).
            let (others, mine) = item.targets.split_at(start);
            for t in self.candidates(f, item.controller) {
                if let Target::Player(q) = t {
                    let q = Chosen::Player(q);
                    if others.contains(&q)
                        && !mine.contains(&q)
                        && !options.contains(&t)
                        && self.slot_ok(item, f, t)
                        && !matches!(t, Target::Player(q) if self.protects_from_chosen_type(q, item.source))
                    {
                        options.insert(0, t);
                    }
                }
            }
        }
        let most = if rule.exactly_x {
            self.w4ct_x(item) as usize
        } else {
            self.w4ct_most(item, rule.at_most)
        };
        if slot - start >= most {
            options.clear();
        }
        // CR 601.2d: each target gets at least 1.
        if rule.divide != W4cTargetsDivide::No && slot - start >= self.divide_total(item) as usize {
            options.clear();
        }
        options.retain(|&t| self.w4ct_goes_with(item, filters, slot, t));
        let required = self.w4ct_required(item, ability);
        let exact = exact_word(filters).is_some_and(|first| slot < first);
        let last = required.min(filters.len());
        if exact || (slot < last && filters[slot..last].iter().any(|g| g.w4c.other_than.is_some())) {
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
            W4cTargetsEffect::DividedDamageFrom(first) => {
                for i in first as usize..item.division.len() {
                    let target = match item.targets.get(i) {
                        Some(&Chosen::Player(q)) if legal[i] => Some(Target::Player(q)),
                        _ => Game::slot_object(item, legal, i as u8).map(Target::Object),
                    };
                    if let Some(t) = target {
                        self.deal_damage(item.source, t, item.division[i] as i32);
                    }
                }
            }
            W4cTargetsEffect::ExileCardsDrain { player, first } => {
                let mut n = 0;
                for slot in first..item.targets.len() as u8 {
                    if let Some(c) = Game::slot_object(item, legal, slot) {
                        self.move_to(c, Zone::Exile);
                        n += i32::from(self.obj(c).zone == Zone::Exile);
                    }
                }
                if n > 0 {
                    for q in self.players_for(item, legal, Who::TargetPlayer(player)) {
                        self.lose_life(q, n);
                    }
                    self.gain_life(p, n);
                }
            }
            W4cTargetsEffect::CounterByType(slot) => {
                let on = Game::slot_object(item, legal, slot);
                let Some(id) = on.filter(|&x| self.obj(x).zone == Zone::Battlefield) else {
                    return;
                };
                let t = self.types_of(id);
                if t.creature {
                    self.add_counters(id, 1);
                }
                if t.planeswalker && !self.cant_have_counters(id) {
                    // As every loyalty counter an effect puts (CR 122.6): doublers apply.
                    let n = self.doubling(self.obj(id).controller);
                    self.obj_mut(id).loyalty += n;
                    self.counters_placed(p, n);
                    self.counter_put_on(id);
                }
            }
            W4cTargetsEffect::CountersThen { slot, n, trigger } => {
                let on = Game::slot_object(item, legal, slot);
                let Some(id) = on.filter(|&x| self.obj(x).zone == Zone::Battlefield) else {
                    return;
                };
                let before = self.obj(id).counters;
                self.add_counters(id, n);
                if self.obj(id).counters > before {
                    self.w4ct_when_you_do(item.source, p, trigger, 0, 0);
                }
            }
            W4cTargetsEffect::MayPayTwiceXThen(trigger) => {
                let twice = |x: u8| ManaCost {
                    generic: 2 * x,
                    ..ManaCost::default()
                };
                let max = (1..=60).take_while(|&x| self.can_pay_for(p, &twice(x), None, PayFor::Other));
                let max = max.count() as u8;
                if max > 0 {
                    let source = item.source;
                    self.w4ct.ask = Some(W4cTargetsAsk::PayTwiceX { source, trigger });
                    let (card, min) = (source, 0);
                    self.ask(p, Decision::ChooseNumber { card, min, max });
                }
            }
            W4cTargetsEffect::ExileAnotherUntilLeavesThen(trigger) => {
                let source = item.source;
                let zcc = item.source_zcc.unwrap_or(self.obj(source).zcc);
                if self.obj(source).zone != Zone::Battlefield || self.obj(source).zcc != zcc {
                    return; // CR 610.3c
                }
                let cards: Vec<ObjId> = self.creatures(p).filter(|&c| c != source).collect();
                match cards[..] {
                    [] => {}
                    [c] => self.w4ct_exile_until_leaves(source, p, c, trigger),
                    _ => {
                        self.w4ct.ask = Some(W4cTargetsAsk::ExileUntilLeaves { source, trigger });
                        let to_hand = false;
                        self.ask(p, Decision::PickOneOf { cards, to_hand });
                    }
                }
            }
            W4cTargetsEffect::Distribute { among, n, may } => {
                if self.has_left(p) {
                    return; // conceded at "you may": this was to run again
                }
                let left = match n {
                    W4cTargetsNumber::X => self.w4ct_x(item) as i32,
                    W4cTargetsNumber::LastPlusCountersOnSource => self.obj(item.source).last_counters.0,
                };
                let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
                let o = self.obj(item.source);
                let here = o.zone == Zone::Battlefield && o.zcc == zcc;
                let source = here.then_some(item.source);
                if left <= 0 || self.w4ct_among(p, source, among).is_empty() {
                    return;
                }
                // "Any number of" may be none: unless the source itself is there to get them.
                let optional = may || (among == W4cTargetsAmong::SourceAndCommanders && !here);
                let asked = matches!(self.w4ct.ask, Some(W4cTargetsAsk::Distribute { .. }));
                self.w4ct.ask = Some(W4cTargetsAsk::Distribute { source, among });
                if let (true, Some(r)) = (optional && !asked, self.resolving.as_mut()) {
                    r.remaining.push_front(Effect::LaneW4cTargets(e));
                    r.remaining.push_front(Effect::MayContinue);
                    return;
                }
                let left = left.min(u8::MAX as i32) as u8;
                self.ask(p, Decision::DistributeCounters { left });
            }
            W4cTargetsEffect::ExileTargetsTokenEach(def) => {
                let mut exiled: Vec<PlayerId> = Vec::new();
                for slot in 0..item.targets.len() as u8 {
                    let Some(c) = Game::slot_object(item, legal, slot) else {
                        continue;
                    };
                    let (q, token) = (self.obj(c).controller, self.is_token(c));
                    self.move_to(c, Zone::Exile);
                    let zone = self.obj(c).zone;
                    // A token is exiled too, and then ceases to exist (CR 111.7).
                    if zone == Zone::Exile || (token && zone != Zone::Battlefield) {
                        exiled.push(q);
                    }
                }
                for q in self.apnap() {
                    let n = exiled.iter().filter(|&&x| x == q).count();
                    if n > 0 {
                        let theirs = StackItem {
                            targets: vec![Chosen::Player(q)],
                            ..item.clone()
                        };
                        let who = Who::TargetPlayer(0);
                        self.run_effect(
                            &theirs,
                            &[true],
                            Effect::CreateToken {
                                who,
                                def,
                                n: n.min(u8::MAX as usize) as u8,
                            },
                        );
                    }
                }
            }
            W4cTargetsEffect::ShuffleAwayThenFreeCasts => {
                let (mut owners, mut had, mut tokens) = (Vec::new(), Vec::new(), Vec::new());
                for slot in 0..item.targets.len() as u8 {
                    if let Some(c) = Game::slot_object(item, legal, slot) {
                        owners.push(self.obj(c).owner);
                        had.push(self.obj(c).controller);
                        self.move_to(c, Zone::Library);
                        if self.is_token(c) && self.obj(c).zone == Zone::Library {
                            tokens.push(c);
                        }
                    }
                }
                // A token is no card and can't be exiled from there (CR 111.8): it's gone before anyone
                // looks for one. Its owner's library is still shuffled.
                for c in tokens {
                    self.move_to(c, Zone::Gone);
                }
                for q in self.apnap() {
                    if owners.contains(&q) {
                        self.shuffle_library(q);
                    }
                }
                self.w4ct.free_casts.clear();
                for q in self.apnap() {
                    if !had.contains(&q) {
                        continue;
                    }
                    let mut lands = Vec::new();
                    while let Some(&c) = self.players[q].library.last() {
                        self.move_to(c, Zone::Exile);
                        let exiled = self.obj(c).zone == Zone::Exile;
                        if !self.def_of(c).types.land {
                            if exiled {
                                self.w4ct.free_casts.push((q, c, self.obj(c).zcc));
                            }
                            break;
                        }
                        if exiled {
                            lands.push(c);
                        }
                    }
                    for &c in &lands {
                        self.move_to(c, Zone::Library);
                    }
                    self.put_among_rest(q, lands, false);
                }
                self.w4ct_next_free_cast(); // the window opens as this finishes resolving
            }
        }
    }

    /// The next player's card is the one that may be cast now. False if none is left.
    fn w4ct_next_free_cast(&mut self) -> bool {
        while !self.w4ct.free_casts.is_empty() {
            let (q, c, zcc) = self.w4ct.free_casts.remove(0);
            if self.has_left(q) || self.obj(c).zone != Zone::Exile || self.obj(c).zcc != zcc {
                continue;
            }
            self.obj_mut(c).cast_free = true;
            self.free_casts.push(c);
            self.free_caster = q;
            self.w4ct.window = Some(q);
            return true;
        }
        false
    }

    /// A free-cast window closed (`Game::close_free_casts`): the next player's opens, if there is one.
    pub(super) fn w4ct_opens_free_cast(&mut self) -> bool {
        self.w4ct.window = None;
        let next = self.w4ct_next_free_cast();
        if next {
            self.open_free_casts();
        }
        next
    }

    /// `q`, who was to act, conceded (`Game::after_concede`). If it was in their window, that closes and
    /// the next player's opens. Returns whether it was.
    pub(super) fn w4ct_window_left(&mut self, q: PlayerId) -> bool {
        if self.w4ct.window != Some(q) {
            return false;
        }
        self.choosing = None;
        self.decision = None;
        self.close_free_casts();
        true
    }

    /// `Game::after_concede`: whoever was asked something has left. A choice of this lane's is over, and
    /// the next question isn't taken for it.
    pub(super) fn w4ct_asked_left(&mut self) {
        if let Some(W4cTargetsAsk::Distribute { .. }) = self.w4ct.ask.take() {
            self.w4b12.placing.clear(); // the counters chosen so far
        }
    }

    /// Whether `ability`, about to go on the stack as `item`, says "Do this only once each turn" and that
    /// was done this turn: then it doesn't trigger (CR 603.2h). For every card with
    /// `Effect::StopIfDoneThisTurn`, which still stops one that was on the stack before it was done.
    pub(super) fn w4ct_done_this_turn(&self, item: &StackItem, ability: &Ability) -> bool {
        let once = matches!(ability.effects.first(), Some(Effect::StopIfDoneThisTurn));
        let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
        once && self.done_once_turn.contains(&(item.source, zcc, self.turn))
    }

    /// "When you do, ...": `source`'s trigger `n` (CR 603.12a).
    fn w4ct_when_you_do(&mut self, source: ObjId, p: PlayerId, n: usize, x: u8, amount: i32) {
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            x,
            amount,
            ..Game::casting(source, p)
        });
    }

    fn w4ct_exile_until_leaves(&mut self, source: ObjId, p: PlayerId, c: ObjId, trigger: usize) {
        let power = self.power(c).max(0);
        self.move_to(c, Zone::Exile);
        if self.obj(c).zone == Zone::Exile {
            self.links.push((source, self.obj(source).zcc, c));
        }
        if self.obj(c).zone != Zone::Battlefield {
            self.w4ct_when_you_do(source, p, trigger, 0, power);
        }
    }

    /// The permanents `among` names, for `p`. Nothing is targeted.
    fn w4ct_among(&self, p: PlayerId, source: Option<ObjId>, among: W4cTargetsAmong) -> Vec<ObjId> {
        match among {
            W4cTargetsAmong::YourCreatures => self.creatures(p).collect(),
            W4cTargetsAmong::SourceAndCommanders => {
                let is = |&x: &ObjId| Some(x) == source || self.is_commander(x);
                self.battlefield.iter().copied().filter(is).collect()
            }
        }
    }

    /// `Decision::DistributeCounters`' answers for this lane's effect, with `left` counters to go.
    /// "Among it and any number of commanders": the source is always one of those that get counters, and
    /// each gets at least one (CR 608.2d), so the last counter is the source's if it has none yet.
    pub(super) fn w4ct_distribute_options(&self, p: PlayerId, left: u8) -> Option<Vec<Action>> {
        let Some(W4cTargetsAsk::Distribute { source, among }) = self.w4ct.ask else {
            return None;
        };
        let mut to = self.w4ct_among(p, source, among);
        if let (1, W4cTargetsAmong::SourceAndCommanders, Some(source)) = (left, among, source) {
            if !self.w4b12.placing.contains(&source) {
                to.retain(|&x| x == source);
            }
        }
        Some(to.into_iter().map(Action::Pick).collect())
    }

    /// The answer to a choice of this lane's effects: true if it was one and it's done here.
    pub(super) fn w4ct_decide(&mut self, p: PlayerId, d: &Decision, a: Action) -> bool {
        match (self.w4ct.ask, d, a) {
            (Some(W4cTargetsAsk::PayTwiceX { source, trigger }), Decision::ChooseNumber { .. }, a) => {
                self.w4ct.ask = None;
                if let (Action::Amount(x), true) = (a, a != Action::Amount(0)) {
                    let cost = ManaCost {
                        generic: 2 * x,
                        ..ManaCost::default()
                    };
                    self.pay_mana(p, &cost, None);
                    self.w4ct_when_you_do(source, p, trigger, x, 0);
                }
                true
            }
            (
                Some(W4cTargetsAsk::ExileUntilLeaves { source, trigger }),
                Decision::PickOneOf { .. },
                Action::Pick(c),
            ) => {
                self.w4ct.ask = None;
                self.w4ct_exile_until_leaves(source, p, c, trigger);
                true
            }
            // The last counter is chosen: `Game::decide` puts them all.
            (Some(W4cTargetsAsk::Distribute { .. }), Decision::DistributeCounters { left: 1 }, _)
            // "You may": no.
            | (Some(W4cTargetsAsk::Distribute { .. }), Decision::May, Action::No) => {
                self.w4ct.ask = None;
                false
            }
            _ => false,
        }
    }
}
