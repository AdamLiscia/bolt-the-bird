//! Cards push 4, core lane mass: effects on every permanent (or graveyard card) that passes a list
//! of tests. The set is worked out once, as the effect happens, and everything in it is changed at
//! the same time: permanents that leave together see each other leave (CR 603.10a), permanents that
//! enter together see each other enter (CR 603.6a). Scripts in bolt-cards/src/scripts/w4_c_mass.rs,
//! tests in bolt-cards/tests/w4_c_mass.rs.
//!
//! Nothing here runs unless a card's script uses [`Effect::LaneW4cMass`] or one of this lane's two
//! flags (`LpPbExt::w4c_mass_fresh_kind_counters`, `Activated::w4c_mass_remove_x_kind_counters`).

use super::*;
use crate::effect::{
    W4cMassAct, W4cMassCards, W4cMassCmp, W4cMassEffect, W4cMassKind, W4cMassNum, W4cMassTest, W4cMassWho,
};

/// Artifact and enchantment types (CR 205.3g, 205.3h) that `NONCREATURE_SUBTYPES` doesn't have:
/// never a creature type to choose.
const MORE_NONCREATURE_SUBTYPES: [&str; 26] = [
    "Attraction",
    "Background",
    "Blood",
    "Bobblehead",
    "Book",
    "Cartouche",
    "Case",
    "Communicator",
    "Contraption",
    "Fortification",
    "Gold",
    "Heartwood",
    "Incubator",
    "Infinity",
    "Junk",
    "Lander",
    "Map",
    "Mutagen",
    "Plan",
    "Powerstone",
    "Role",
    "Room",
    "Rune",
    "Shard",
    "Spacecraft",
    "Vibranium",
];

/// Stands for a creature type no card names: only what is every creature type has it.
const ANY_OTHER_TYPE: &str = "(any other creature type)";

/// Cards a `Reanimate` is about to put onto the battlefield together, while `player` chooses what
/// each Aura among them will enchant (CR 303.4f).
#[derive(Clone, Debug)]
pub struct W4cMassReturning {
    player: PlayerId,
    how: W4cMassCards,
    /// The Aura asked about now.
    asked: Option<ObjId>,
    /// The Auras still to ask about.
    auras: Vec<ObjId>,
    /// The cards that aren't Auras.
    others: Vec<ObjId>,
    chosen: Vec<(ObjId, Chosen)>,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cMassState {
    /// The spell or ability source that asked for a creature type or color as it resolves.
    pub asked: Option<ObjId>,
    /// The creature type chosen ("" for one that no creature on the battlefield has).
    pub chosen_type: Option<String>,
    /// The color chosen (WUBRG, 0-4).
    pub chosen_color: Option<u8>,
    /// Odd (`true`) or even was chosen.
    pub chosen_odd: Option<bool>,
    /// Cards put on the bottom of their owners' libraries together, each owner's still to be
    /// ordered.
    pub tucked: Vec<(PlayerId, Vec<ObjId>)>,
    /// "Until end of turn, whenever a [subtype] attacks": the source, the ability that triggers
    /// (kept here: a source that was a copy is its own card again once it leaves), its controller,
    /// the turn, the subtypes.
    pub attack_watch: Vec<(ObjId, Ability, PlayerId, u32, &'static [&'static str])>,
    /// A mass move to the graveyard destroys what it moves (else it's sacrificed, or a state-based
    /// action's): Karmic Justice looks for that.
    pub destroying: bool,
    /// The Auras' hosts are being chosen.
    pub returning: Option<W4cMassReturning>,
    /// "You control enchanted creature" Auras a later, lasting control effect overrides: the Aura,
    /// its zone-change count, the creature, its zone-change count (CR 613.7).
    pub outranked: Vec<(ObjId, u32, ObjId, u32)>,
}

impl W4cMassCmp {
    fn holds(self, a: i32, b: i32) -> bool {
        match self {
            W4cMassCmp::Less => a < b,
            W4cMassCmp::AtMost => a <= b,
            W4cMassCmp::Equal => a == b,
            W4cMassCmp::AtLeast => a >= b,
            W4cMassCmp::More => a > b,
        }
    }
}

impl Game {
    pub(super) fn w4cmass_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cMassEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cMassEffect::All { who, tests, acts } => {
                let set = self.w4cmass_set(item, legal, who, tests);
                self.w4cmass_acts(item, legal, set, acts);
            }
            W4cMassEffect::DamageEachPlayer(n) => {
                let n = self.w4cmass_num(item, legal, n).unwrap_or(0);
                if n > 0 {
                    for q in std::iter::once(p).chain(self.opponents(p)) {
                        self.deal_damage(src, Target::Player(q), n);
                    }
                }
            }
            W4cMassEffect::Reanimate(cards) => self.w4cmass_reanimate(item, legal, cards),
            W4cMassEffect::GraveyardToHand { tests } => {
                for c in self.w4cmass_graveyard(item, legal, false, tests) {
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cMassEffect::NoMaximumHandSize => {
                let has =
                    |&(q, k, _): &(PlayerId, EmblemKind, ObjId)| q == p && k == EmblemKind::NoMaxHandSize;
                if !self.emblems.iter().any(has) {
                    self.emblems.push((p, EmblemKind::NoMaxHandSize, src));
                }
            }
            W4cMassEffect::WatchAttacks { subtypes, trigger } => {
                let turn = self.turn;
                self.w4cmass.attack_watch.retain(|w| w.3 == turn);
                if let Some(ability) = self.w4cmass_watch_ability(src, trigger, e) {
                    self.w4cmass.attack_watch.push((src, ability, p, turn, subtypes));
                }
            }
            W4cMassEffect::ChooseCreatureType => {
                self.w4cmass.asked = Some(src);
                self.w4cmass.chosen_type = None;
                let options = self.w4cmass_creature_types();
                self.ask(p, Decision::ChooseCreatureType { card: src, options });
            }
            W4cMassEffect::ChooseColor => {
                self.w4cmass.asked = Some(src);
                self.w4cmass.chosen_color = None;
                self.ask(p, Decision::ChooseColor { card: src });
            }
            W4cMassEffect::ChooseOddOrEven => {
                self.w4cmass.chosen_odd = None;
                self.ask(
                    p,
                    Decision::LpPbAsk {
                        source: src,
                        player: p,
                        why: LpPbWhy::W4cMassOddOrEven,
                    },
                );
            }
            W4cMassEffect::OrderTucked => {
                if self.w4cmass.tucked.is_empty() {
                    return;
                }
                let (q, cards) = self.w4cmass.tucked.remove(0);
                if !self.w4cmass.tucked.is_empty() {
                    self.w4cmass_next(Effect::LaneW4cMass(W4cMassEffect::OrderTucked));
                }
                let there: Vec<ObjId> = cards
                    .into_iter()
                    .filter(|&c| self.obj(c).zone == Zone::Library)
                    .collect();
                self.bottom_in_order(q, there);
            }
            W4cMassEffect::CascadeWithX => self.w4cmass_cascade(item),
        }
    }

    /// `e` happens next, before the rest of what is resolving.
    fn w4cmass_next(&mut self, e: Effect) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.push_front(e);
        }
    }

    // ---- the set ----

    /// The permanents that pass every test, in battlefield order. Phased-out permanents aren't on
    /// the battlefield list (CR 702.26b). A test about a target that is no longer legal, or about a
    /// choice nobody made, passes nothing.
    pub(super) fn w4cmass_set(
        &self,
        item: &StackItem,
        legal: &[bool],
        who: W4cMassWho,
        tests: &[W4cMassTest],
    ) -> Vec<ObjId> {
        let p = item.controller;
        self.battlefield
            .iter()
            .copied()
            .filter(|&x| match who {
                W4cMassWho::Everyone => true,
                W4cMassWho::You => self.obj(x).controller == p,
                W4cMassWho::Opponents => self.opponents(p).any(|q| self.obj(x).controller == q),
            })
            .filter(|&x| tests.iter().all(|&t| self.w4cmass_test(item, legal, x, t)))
            .collect()
    }

    fn w4cmass_test(&self, item: &StackItem, legal: &[bool], x: ObjId, t: W4cMassTest) -> bool {
        let compare = |a: i32, c: W4cMassCmp, n: W4cMassNum| {
            self.w4cmass_num(item, legal, n).is_some_and(|b| c.holds(a, b))
        };
        match t {
            W4cMassTest::OneOf(kinds) => kinds.iter().any(|&k| self.w4cmass_is(x, k)),
            W4cMassTest::NoneOf(kinds) => !kinds.iter().any(|&k| self.w4cmass_is(x, k)),
            W4cMassTest::Power(c, n) => compare(self.power(x), c, n),
            W4cMassTest::Toughness(c, n) => compare(self.toughness(x), c, n),
            W4cMassTest::ManaValue(c, n) => compare(self.w4cmass_mana_value(x), c, n),
            // A source that left and came back is another object (CR 400.7).
            W4cMassTest::NotSource => x != item.source || !self.still_same_source(item),
            W4cMassTest::NotReturned(slot) => self.w4cmass_returned(item, slot).is_some_and(|c| c != x),
            W4cMassTest::NotEnteredThisTurn => self.obj(x).entered_turn != self.turn,
            W4cMassTest::NamedLikeSlot(slot) => Game::slot_object(item, legal, slot).is_some_and(|y| {
                // An object without a name shares it with nothing but itself (CR 201.2a).
                x == y || (!self.name_of(y).is_empty() && self.name_of(x) == self.name_of(y))
            }),
            W4cMassTest::ChosenColor => self
                .w4cmass
                .chosen_color
                .is_some_and(|c| self.colors_of(x)[c as usize]),
            W4cMassTest::NotChosenType => self.w4cmass.chosen_type.as_ref().is_some_and(|s| {
                if s.is_empty() {
                    !self.w4cmass_every_type(x) // else it has the type named, whichever it is
                } else {
                    !self.has_subtype(x, s)
                }
            }),
            W4cMassTest::ChosenParity => self
                .w4cmass
                .chosen_odd
                .is_some_and(|odd| (self.w4cmass_mana_value(x) % 2 == 1) == odd),
        }
    }

    /// Whether `x`, a permanent or a graveyard card, is a `k` now.
    fn w4cmass_is(&self, x: ObjId, k: W4cMassKind) -> bool {
        let t = self.types_of(x);
        match k {
            W4cMassKind::Permanent => t.is_permanent(),
            W4cMassKind::Creature => t.creature,
            W4cMassKind::Planeswalker => t.planeswalker,
            W4cMassKind::Artifact => t.artifact,
            W4cMassKind::Enchantment => t.enchantment,
            W4cMassKind::Land => t.land,
            W4cMassKind::BasicLand => t.land && t.basic,
            W4cMassKind::Legendary => t.legendary,
            W4cMassKind::Subtype(s) => self.has_subtype(x, s),
            W4cMassKind::Color(c) => self.colors_of(x)[c as usize],
            W4cMassKind::Multicolored => self.colors_of(x).iter().filter(|&&c| c).count() >= 2,
            W4cMassKind::AllColors => self.colors_of(x).iter().all(|&c| c),
            W4cMassKind::Flier => t.creature && self.keywords(x).has(Keywords::FLYING),
            W4cMassKind::NonFlier => t.creature && !self.keywords(x).has(Keywords::FLYING),
            W4cMassKind::Token => self.is_token(x),
            W4cMassKind::Commander => self.is_commander(x),
        }
    }

    /// A number a test or an amount uses, or `None` if what it's about isn't there.
    fn w4cmass_num(&self, item: &StackItem, legal: &[bool], n: W4cMassNum) -> Option<i32> {
        match n {
            W4cMassNum::N(k) => Some(k),
            W4cMassNum::XPlus(k) => Some(item.x as i32 + k),
            W4cMassNum::SlotPower(slot) => Game::slot_object(item, legal, slot).map(|x| self.power(x)),
            W4cMassNum::RevealedManaValue => item.extra.map(|c| self.w4cmass_mana_value(c)),
            W4cMassNum::CardsInHand => Some(self.players[item.controller].hand.len() as i32),
        }
    }

    /// The mana value of `x` now: X is 0 off the stack, a token that isn't a copy has no mana cost,
    /// and a permanent with its back face up has its front face's (CR 202.3b, 202.3d) unless it's a
    /// modal double-faced card. A prototyped permanent has its prototype cost (CR 719.3b).
    pub(super) fn w4cmass_mana_value(&self, x: ObjId) -> i32 {
        let o = self.obj(x);
        if o.zone == Zone::Battlefield && o.prototyped {
            if let Some((cost, ..)) = self.def_of(x).mana_ext.prototype {
                return cost.mana_value() as i32;
            }
        }
        let front = &self.defs[o.def];
        let d = if o.zone == Zone::Battlefield && o.transformed && !front.modal_back {
            front
        } else {
            self.def_of(x)
        };
        d.cost.mana_value() as i32
    }

    /// The creature a `Reanimate` of target `slot` put onto the battlefield earlier in this
    /// resolution, if it's there.
    fn w4cmass_returned(&self, item: &StackItem, slot: u8) -> Option<ObjId> {
        match item.targets.get(slot as usize) {
            Some(&Chosen::Object(c, z)) => {
                let o = self.obj(c);
                (o.zone == Zone::Battlefield && o.zcc == z + 1).then_some(c)
            }
            _ => None,
        }
    }

    // ---- what happens to the set ----

    fn w4cmass_acts(&mut self, item: &StackItem, legal: &[bool], set: Vec<ObjId>, acts: &[W4cMassAct]) {
        let (p, src) = (item.controller, item.source);
        let mut stripped = false;
        let here = |g: &Game| -> Vec<ObjId> {
            set.iter()
                .copied()
                .filter(|&x| g.obj(x).zone == Zone::Battlefield)
                .collect()
        };
        for &act in acts {
            let now = here(self);
            match act {
                W4cMassAct::Destroy => {
                    let doomed = self.w4cmass_not_saved(now, true, stripped);
                    self.w4cmass_destroy(doomed);
                }
                W4cMassAct::DestroyNoRegeneration => {
                    let doomed = self.w4cmass_not_saved(now, false, stripped);
                    self.w4cmass_destroy(doomed);
                }
                W4cMassAct::Exile => self.w4cmass_leave(now, Zone::Exile),
                W4cMassAct::ExileUntilSourceLeaves => {
                    // CR 610.3b: if the source already left, nothing is exiled, even if its card
                    // is back as a new object (CR 400.7).
                    if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                        let cards: Vec<ObjId> = now.iter().copied().filter(|&x| !self.is_token(x)).collect();
                        let zcc = self.obj(src).zcc;
                        self.w4cmass_leave(now, Zone::Exile);
                        for c in cards {
                            if self.obj(c).zone == Zone::Exile {
                                self.links.push((src, zcc, c));
                            }
                        }
                    }
                }
                W4cMassAct::ReturnToHand => self.w4cmass_leave(now, Zone::Hand),
                W4cMassAct::LibraryBottom => {
                    let cards: Vec<ObjId> = now.iter().copied().filter(|&x| !self.is_token(x)).collect();
                    self.w4cmass_leave(now, Zone::Library);
                    // Each owner orders their own, in turn order (CR 401.4, 101.4).
                    self.w4cmass.tucked = self
                        .apnap()
                        .map(|q| {
                            let own = cards
                                .iter()
                                .copied()
                                .filter(|&c| self.obj(c).owner == q && self.obj(c).zone == Zone::Library)
                                .collect::<Vec<_>>();
                            (q, own)
                        })
                        .filter(|(_, own)| !own.is_empty())
                        .collect();
                    self.w4cmass_next(Effect::LaneW4cMass(W4cMassEffect::OrderTucked));
                }
                W4cMassAct::Damage(n) => {
                    let n = self.w4cmass_num(item, legal, n).unwrap_or(0);
                    if n > 0 {
                        for x in now {
                            self.deal_damage(src, Target::Object(x), n);
                        }
                    }
                }
                W4cMassAct::DamageItselfByPower => {
                    let hits: Vec<(ObjId, i32)> = now.iter().map(|&x| (x, self.power(x))).collect();
                    for (x, n) in hits {
                        if n > 0 {
                            self.deal_damage(x, Target::Object(x), n);
                        }
                    }
                }
                W4cMassAct::DamageByReturned(slot) => {
                    if let Some(c) = self.w4cmass_returned(item, slot) {
                        let n = self.power(c);
                        if n > 0 {
                            for x in now {
                                self.deal_damage(c, Target::Object(x), n);
                            }
                        }
                    }
                }
                W4cMassAct::Pump(power, toughness) => {
                    for x in now {
                        self.w4cmass_until_eot(x, power, toughness, Keywords::NONE);
                    }
                }
                W4cMassAct::Haste => {
                    for x in now {
                        self.w4cmass_until_eot(x, 0, 0, Keywords::HASTE);
                    }
                }
                W4cMassAct::Tap => {
                    for x in now {
                        self.become_tapped(x);
                    }
                }
                W4cMassAct::Untap => {
                    for x in now {
                        self.untap_by_effect(x);
                    }
                }
                W4cMassAct::StunCounter => {
                    for x in now {
                        let c = self.obj(x).controller;
                        let n = self.doubling(c);
                        self.obj_mut(x).stun += n;
                        self.counters_placed(c, n);
                        self.counter_put_on(x);
                    }
                }
                W4cMassAct::GainControl => {
                    for x in now {
                        self.w4cmass_control_for_good(x);
                        self.lppd_give_control(x, p);
                    }
                }
                W4cMassAct::GainControlUntilEot => {
                    let turn = self.turn;
                    for x in now {
                        let (before, zcc) = (self.obj(x).controller, self.obj(x).zcc);
                        if before == p {
                            continue;
                        }
                        self.control_until_eot.push((x, zcc, before));
                        let o = self.obj_mut(x);
                        o.controller = p;
                        o.since_turn = turn; // CR 302.6
                    }
                }
                W4cMassAct::LoseAbilities => {
                    stripped = true;
                    let turn = self.turn;
                    for x in now {
                        let zcc = self.obj(x).zcc;
                        // Keywords given to it earlier this turn are lost too (CR 613.7).
                        for m in self.until_eot.0.get_mut(&x).into_iter().flatten() {
                            if m.zcc == zcc {
                                m.keywords = Keywords::NONE;
                            }
                        }
                        self.add_type_change(
                            x,
                            TypeChange {
                                turn,
                                lose_abilities: true,
                                ..TypeChange::default()
                            },
                        );
                    }
                }
            }
        }
    }

    /// `x` is about to be controlled by someone for good, perhaps by its controller now: no older
    /// effect takes it away again (CR 613.7).
    fn w4cmass_control_for_good(&mut self, x: ObjId) {
        self.control_until_eot.retain(|e| e.0 != x);
        self.control_until_your_next_turn.retain(|e| e.0 != x);
        self.control_while.retain(|e| e.0 != x);
        self.control_while_shielded.retain(|e| e.0 != x);
        self.lppa.control_while_on_battlefield.retain(|e| e.0 != x);
        let zcc = self.obj(x).zcc;
        for &a in &self.battlefield {
            if self.def_of(a).controls_enchanted && self.obj(a).attached_to == Some((x, zcc)) {
                let older = (a, self.obj(a).zcc, x, zcc);
                if !self.w4cmass.outranked.contains(&older) {
                    self.w4cmass.outranked.push(older);
                }
            }
        }
    }

    /// Whether the Aura `a` ("You control enchanted creature") is overridden for `x` by a later
    /// control effect without a duration.
    pub(super) fn w4cmass_outranks(&self, a: ObjId, x: ObjId) -> bool {
        let pair = (a, self.obj(a).zcc, x, self.obj(x).zcc);
        self.w4cmass.outranked.contains(&pair)
    }

    fn w4cmass_until_eot(&mut self, x: ObjId, power: i32, toughness: i32, keywords: Keywords) {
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

    /// The permanents of `set` a destroy effect really destroys: not the indestructible ones, nor
    /// the ones a shield counter, regeneration or umbra armor saves. With `stripped` they just lost
    /// all abilities, so anything that made one indestructible before is gone.
    fn w4cmass_not_saved(&mut self, set: Vec<ObjId>, regenerates: bool, stripped: bool) -> Vec<ObjId> {
        let hit: Vec<ObjId> = set
            .into_iter()
            .filter(|&x| stripped || !self.keywords(x).has(Keywords::INDESTRUCTIBLE))
            .collect();
        hit.into_iter()
            .filter(|&x| {
                let saved = self.use_shield_counter(x)
                    || (regenerates && self.use_regen_shield(x))
                    || self.use_umbra_armor(x);
                !saved
            })
            .collect()
    }

    // ---- leaving together ----

    /// Destroys every permanent of `set` at the same time; what could save one was looked at already.
    fn w4cmass_destroy(&mut self, set: Vec<ObjId>) {
        self.w4cmass.destroying = true;
        self.w4cmass_leave(set, Zone::Graveyard);
        self.w4cmass.destroying = false;
    }

    /// Moves every permanent of `set` to `to` at the same time. To the graveyard that's no
    /// destruction by itself (a sacrifice isn't one, CR 701.21a): see `w4cmass_destroy`. The engine moves one at a time, so
    /// the ones whose going would change how the others go (their statics and replacement effects)
    /// go last, and a trigger-holder that already went still gets the triggers for the ones after it:
    /// the same move is made on a copy of the game from before anything left, and the triggers that
    /// watcher has there are taken over (CR 603.10a: leaves-the-battlefield triggers look back).
    pub(super) fn w4cmass_leave(&mut self, mut set: Vec<ObjId>, to: Zone) {
        set.retain(|&x| self.obj(x).zone == Zone::Battlefield);
        set.sort_by_key(|&x| self.w4cmass_leave_rank(x));
        if set.len() < 2 {
            for x in set {
                self.w4cmass_leave_one(x, to);
            }
            return;
        }
        let watchers: Vec<ObjId> = set
            .iter()
            .copied()
            .filter(|&x| !self.def_of(x).triggers.is_empty() && !self.lost_abilities(x))
            .collect();
        let pre = self.clone();
        let mut gone: Vec<ObjId> = Vec::new();
        for &x in &set {
            if self.obj(x).zone != Zone::Battlefield {
                continue; // it already went with something else (an Aura's creature)
            }
            let before = self.triggered.len();
            let look_back = (!gone.is_empty()).then(|| {
                let mut g = pre.clone();
                g.triggered = self.triggered.clone();
                g.triggered_once_turn = self.triggered_once_turn.clone();
                for &w in &gone {
                    let used = self.obj(w).once_each_turn;
                    g.obj_mut(w).once_each_turn = used;
                }
                g
            });
            self.w4cmass_leave_one(x, to);
            if self.obj(x).zone == Zone::Battlefield {
                continue;
            }
            // As it last existed, before any of them left (CR 608.2h).
            let (power, toughness) = (pre.power(x), pre.toughness(x));
            let o = self.obj_mut(x);
            o.last_power = power;
            o.last_toughness = toughness;
            if pre.lost_abilities(x) {
                self.w4cmass_drop_own_triggers(x, before);
            }
            if let Some(mut g) = look_back {
                g.w4cmass_leave_one(x, to);
                self.w4cmass_take_triggers(&g, &gone, before);
                self.w4bugs2_take_doubled(&g, &gone); // "only once each turn", doubled
            }
            // A permanent that isn't the same card any more once it left (a copy, a back face) has
            // no such trigger to put on the stack.
            let same = self.def_of(x).name == pre.def_of(x).name;
            if watchers.contains(&x) && same {
                gone.push(x);
            }
        }
    }

    /// One permanent of a mass move goes to `to`.
    fn w4cmass_leave_one(&mut self, x: ObjId, to: Zone) {
        let before = (self.obj(x).controller, self.types_of(x).creature);
        if to == Zone::Library {
            self.put_on_bottom(x);
        } else {
            self.move_to(x, to);
        }
        if self.w4cmass.destroying {
            self.fire_destroyed_by_opponent(x, before);
        }
    }

    /// The order a mass move uses: permanents with no abilities that look at others first, then
    /// trigger-holders, then statics and trigger doublers, then what replaces where cards go.
    pub(super) fn w4cmass_leave_rank(&self, x: ObjId) -> u8 {
        let d = self.def_of(x);
        if d.opponents_cards_exiled_with_void
            || d.opponents_creatures_die_exiled
            || d.exiles_opponents_cards_to_play
            || d.lp_pb.all_graveyard_exiled
            || d.lp_pb.opponents_cards_exiled
            || d.gr_pc.own_graveyard_exiled
        {
            3
        } else if !d.statics.is_empty()
            || !d.types.creature
            || d.suppresses_triggers.is_some()
            || d.lp_pd.teysa
            || d.lp_pd.gandalf
        {
            2
        } else if !d.triggers.is_empty() {
            1
        } else {
            0
        }
    }

    /// `x` had lost all abilities as it left: its own triggers since `before` don't exist, except
    /// one that works from the graveyard ("from anywhere"). One pushed with its own ability and
    /// number isn't its card's: whoever gave it looked at what it lost since (CR 613.7).
    fn w4cmass_drop_own_triggers(&mut self, x: ObjId, before: usize) {
        let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
        let new = self.triggered.split_off(before);
        self.triggered.extend(new.into_iter().filter(|t| {
            t.source != x
                || match t.kind {
                    StackKind::Trigger(n) => {
                        n >= lp_p::OWN_TRIGGERS || whens.get(n) == Some(&When::PutIntoGraveyardFromAnywhere)
                    }
                    _ => true,
                }
        }));
    }

    /// Makes the triggers of `from` since `before` the ones they have in `g`, where they were still
    /// on the battlefield for the same event.
    fn w4cmass_take_triggers(&mut self, g: &Game, from: &[ObjId], before: usize) {
        let new = self.triggered.split_off(before);
        self.triggered
            .extend(new.into_iter().filter(|t| !from.contains(&t.source)));
        for i in 0..before {
            if from.contains(&self.triggered[i].source) {
                self.triggered[i].amount = g.triggered[i].amount; // one more in the same batch
            }
        }
        let theirs = g.triggered[before..].iter().filter(|t| from.contains(&t.source));
        self.triggered.extend(theirs.cloned());
        for e in &g.triggered_once_turn {
            if from.contains(&e.0) && !self.triggered_once_turn.contains(e) {
                self.triggered_once_turn.push(*e);
            }
        }
        for &w in from {
            let used = g.obj(w).once_each_turn;
            self.obj_mut(w).once_each_turn = used;
        }
    }

    // ---- entering together ----

    /// The cards in your graveyard (or every graveyard) that pass every test.
    fn w4cmass_graveyard(
        &self,
        item: &StackItem,
        legal: &[bool],
        all: bool,
        tests: &[W4cMassTest],
    ) -> Vec<ObjId> {
        let p = item.controller;
        std::iter::once(p)
            .chain(self.opponents(p).filter(|_| all))
            .flat_map(|q| self.players[q].graveyard.iter().copied())
            .filter(|&c| tests.iter().all(|&t| self.w4cmass_test(item, legal, c, t)))
            .collect()
    }

    fn w4cmass_reanimate(&mut self, item: &StackItem, legal: &[bool], how: W4cMassCards) {
        let p = item.controller;
        let cards = self.w4cmass_graveyard(item, legal, how.all_graveyards, how.tests);
        if how.black_zombies {
            for &c in &cards {
                // It enters as one (CR 614.12), so it's there before anything looks at it.
                let mut colors = self.colors_of(c);
                colors[2] = true;
                let (zcc, turn) = (self.obj(c).zcc + 1, self.turn);
                let o = self.obj_mut(c);
                o.type_changes
                    .retain(|t| t.zcc + 1 == zcc && (t.turn == turn || t.turn == u32::MAX));
                o.type_changes.push(TypeChange {
                    zcc,
                    turn: u32::MAX,
                    colors: Some(colors),
                    subtypes: &["Zombie"],
                    ..TypeChange::default()
                });
            }
        }
        let (auras, others): (Vec<ObjId>, Vec<ObjId>) = cards
            .iter()
            .copied()
            .partition(|&c| self.def_of(c).aura && !self.types_of(c).creature);
        self.w4cmass_return(W4cMassReturning {
            player: p,
            how,
            asked: None,
            auras,
            others,
            chosen: Vec::new(),
        });
    }

    /// Asks what the next Aura will enchant; once all are answered, every card enters together. An
    /// Aura with nothing to enchant stays where it is (CR 303.4g).
    fn w4cmass_return(&mut self, mut r: W4cMassReturning) {
        let p = r.player;
        while !r.auras.is_empty() {
            let aura = r.auras.remove(0);
            if self.w4cmass_aura_hosts(p, aura, &r.others).is_empty() {
                continue;
            }
            let on_objects = r.chosen.iter().filter_map(|&(a, to)| match to {
                Chosen::Object(x, zcc) => Some((a, x, zcc)),
                Chosen::Player(_) => None,
            });
            let ask = Decision::GraveyardAuraEntersAttachedTo {
                aura,
                auras: r.auras.clone(),
                others: r.others.clone(),
                chosen: on_objects.collect(),
                creatures_only: false,
            };
            r.asked = Some(aura);
            self.w4cmass.returning = Some(r);
            self.ask(p, ask);
            return;
        }
        let mut cards = r.others;
        cards.extend(r.chosen.iter().map(|c| c.0));
        let entered = self.w4cmass_enter(cards, p, r.how.tapped);
        for (aura, to) in r.chosen {
            if !entered.contains(&aura) {
                continue;
            }
            match to {
                Chosen::Player(q) => self.obj_mut(aura).enchanted_player = Some(q),
                Chosen::Object(c, _) if self.def_of(aura).reanimating_aura => {
                    // Animate Dead: its enters trigger, done at once as when it's cast.
                    self.w4b19_event_over(); // before the creature enters (game/w4c_bugs19.rs)
                    self.reanimate_attach(aura, c, p);
                    if self.obj(aura).attached_to.is_none() {
                        self.move_to(aura, Zone::Graveyard); // it enchants nothing (CR 704.5m)
                    }
                }
                Chosen::Object(x, zcc) => self.obj_mut(aura).attached_to = Some((x, zcc)),
            }
        }
        if r.how.haste {
            for c in entered {
                self.w4cmass_until_eot(c, 0, 0, Keywords::HASTE);
            }
        }
    }

    /// What the Aura card `aura` could enchant as it enters under `p`'s control (CR 303.4f), as
    /// answers: permanents, for Animate Dead and its like creature cards in graveyards, and
    /// players. It targets nothing, so hexproof doesn't matter; protection does. `entering`, the
    /// cards entering with it, can't be chosen.
    fn w4cmass_aura_hosts(&self, p: PlayerId, aura: ObjId, entering: &[ObjId]) -> Vec<Action> {
        let d = self.def_of(aura);
        let Some(f) = d.spell.as_ref().and_then(|s| s.targets.first()).copied() else {
            return Vec::new();
        };
        let everyone = || std::iter::once(p).chain(self.opponents(p));
        if d.reanimating_aura {
            let f = Filter {
                triggering: true, // not targeting
                ..f
            };
            return everyone()
                .flat_map(|q| self.players[q].graveyard.iter().copied())
                .filter(|&c| c != aura && !entering.contains(&c) && self.target_ok(&f, p, Target::Object(c)))
                .map(Action::Pick)
                .collect();
        }
        let hosts = self.aura_hosts(aura, p).into_iter().map(Action::Pick);
        let players = everyone().filter(|&q| {
            f.players
                && Game::controller_ok(f.controller, p, q)
                && self.player_protected_until[q].is_none_or(|until| self.turn >= until)
                && !self.lpl_player_protected(q, p)
                && !(self.grpd.on && self.grpd_player_protected(q, p))
        });
        hosts.chain(players.map(Action::ChoosePlayer)).collect()
    }

    /// The answers to this lane's question about `aura`, or `None` if it isn't this lane's.
    pub(super) fn w4cmass_aura_answers(&self, aura: ObjId) -> Option<Vec<Action>> {
        let r = self.w4cmass.returning.as_ref()?;
        (r.asked == Some(aura)).then(|| self.w4cmass_aura_hosts(r.player, aura, &r.others))
    }

    /// What an Aura will enchant was chosen. Returns whether it was this lane's question.
    pub(super) fn w4cmass_aura_answered(&mut self, d: &Decision, a: Action) -> bool {
        let Decision::GraveyardAuraEntersAttachedTo { aura, .. } = d else {
            return false;
        };
        let to = match a {
            Action::Pick(x) => Chosen::Object(x, self.obj(x).zcc),
            Action::ChoosePlayer(q) => Chosen::Player(q),
            _ => return false,
        };
        match self.w4cmass.returning.take() {
            Some(mut r) if r.asked == Some(*aura) => {
                r.chosen.push((*aura, to));
                self.w4cmass_return(r);
                true
            }
            _ => false,
        }
    }

    /// Puts `cards` onto the battlefield under `p`'s control at the same time, tapped with
    /// `tapped`, and returns the ones that entered. The ones that make triggers happen again
    /// or not at all go first and the ones with statics last.
    fn w4cmass_enter(&mut self, mut cards: Vec<ObjId>, p: PlayerId, tapped: bool) -> Vec<ObjId> {
        cards.sort_by_key(|&c| {
            let d = self.def_of(c);
            if d.entering_triggers_again.is_some() || d.suppresses_triggers.is_some() {
                0
            } else if !d.triggers.is_empty() && d.statics.is_empty() {
                1
            } else if d.statics.is_empty() {
                2
            } else {
                3
            }
        });
        let mut entered = Vec::new();
        let mut had = Vec::new();
        for c in cards {
            if tapped {
                self.grpd.enter_tapped.push(c);
            }
            self.move_to_under(c, p);
            if tapped {
                self.grpd.enter_tapped.retain(|&x| x != c);
            }
            if self.obj(c).zone == Zone::Battlefield {
                entered.push(c);
                had.push(self.w4cmass_enters_abilities(c));
            }
        }
        self.entered_together(&entered);
        self.w4cmass_gained_enters(&entered, had);
        entered
    }

    /// `cards` about to enter at the same time, in an order of their own: the ones that make
    /// triggers happen again or not at all go first, so that they do for the others (CR 603.6a).
    pub(super) fn w4cmass_order(&self, cards: &mut [ObjId]) {
        let first = |&c: &ObjId| {
            let d = self.def_of(c);
            d.entering_triggers_again.is_none() && d.suppresses_triggers.is_none()
        };
        if !w4c_bugs19::w4b19_off() && cards.iter().any(|c| !first(c)) {
            cards.sort_by_key(first);
        }
    }

    /// `cards` entered at the same time, one after another in this order (CR 603.6a: they all see
    /// each other enter). Each one's triggers for the ones before it, which it wasn't there for,
    /// are found on a copy of the game in which that one enters with all of them there.
    pub(super) fn w4cmass_see_each_other(&mut self, cards: &[ObjId]) {
        if w4c_bugs19::w4b19_off() {
            return;
        }
        let there = |g: &Game, c: ObjId| g.obj(c).zone == Zone::Battlefield;
        // What only looks at the permanent itself has nothing to see.
        let own = [When::Enters, When::EntersUntapped, When::Dies, When::Attacks];
        let watches = |g: &Game, c: ObjId| g.def_of(c).triggers.iter().any(|t| !own.contains(&t.when));
        for (i, &x) in cards.iter().enumerate() {
            let later: Vec<ObjId> = cards[i + 1..]
                .iter()
                .copied()
                .filter(|&w| w != x && there(self, w) && watches(self, w))
                .collect();
            if later.is_empty() {
                return; // nor for the ones after it
            }
            if !there(self, x) {
                continue;
            }
            if self.w4bugs2_clones.held.iter().any(|h| h.card == x) {
                continue; // it enters once what it copies is chosen: `w4bugs2_release`
            }
            #[cfg(test)]
            w4c_bugs19::tests::COPIES.with(|c| c.set(c.get() + 1));
            let mut g = self.clone();
            // As a new object, and not to be asked about again.
            let o = g.obj_mut(x);
            (o.counters, o.kind_counters, o.stun, o.time_counters) = (0, 0, 0, 0);
            let (from, last) = (o.w4b19_from, o.owner);
            g.lpjn.not_created = true;
            g.w4bugs2_clones.releasing = true;
            g.zone_triggers(x, from, Zone::Battlefield, last);
            let known = self.triggered.len();
            for (k, t) in g.triggered.iter().enumerate() {
                if !later.contains(&t.source) {
                    continue;
                }
                if k >= known {
                    self.triggered.push(t.clone());
                } else if self.triggered[k].source == t.source {
                    self.triggered[k].amount = t.amount; // "one or more": one trigger for all
                }
            }
            for e in &g.triggered_once_turn {
                if later.contains(&e.0) && !self.triggered_once_turn.contains(e) {
                    self.triggered_once_turn.push(*e);
                }
            }
            for &w in &later {
                let used = g.obj(w).once_each_turn;
                self.obj_mut(w).once_each_turn = used;
            }
            for (k, b) in g.token_enter_batches.iter().enumerate() {
                if !later.contains(&b.0) {
                    continue;
                }
                match self.token_enter_batches.get_mut(k) {
                    Some(mine) if (mine.0, mine.1, mine.2) == (b.0, b.1, b.2) => mine.3.clone_from(&b.3),
                    _ => self.token_enter_batches.push(b.clone()),
                }
            }
        }
    }

    /// The "when this enters" abilities `x` has now, with their trigger numbers.
    fn w4cmass_enters_abilities(&self, x: ObjId) -> Vec<(usize, Ability)> {
        let triggers = self.def_of(x).triggers.iter().enumerate();
        triggers
            .filter(|(_, t)| t.when == When::Enters)
            .map(|(n, t)| (n, t.ability.clone()))
            .collect()
    }

    /// `entered` came together from graveyards, one after another in this order; `had` are the "when
    /// this enters" abilities each had as it did. One that a later one gives it (two Slivers)
    /// triggers too: all of them were there as they entered (CR 603.6a). Only a lane whose permanents
    /// give others triggered abilities changes a definition this way.
    ///
    /// LIMIT: a clone among them that becomes a Harmonic Sliver gives its ability too late for a Sliver
    /// that entered with it: what it copies is chosen after this.
    fn w4cmass_gained_enters(&mut self, entered: &[ObjId], had: Vec<Vec<(usize, Ability)>>) {
        for (&x, mut had) in entered.iter().zip(had) {
            if self.obj(x).zone != Zone::Battlefield {
                continue;
            }
            if self.w4bugs2_clones.held.iter().any(|h| h.card == x) {
                continue; // it enters once what it copies is chosen: `w4bugs2_release`
            }
            let mut gained = Vec::new();
            for (n, ability) in self.w4cmass_enters_abilities(x) {
                match had.iter().position(|h| h.1 == ability) {
                    Some(k) => drop(had.remove(k)),
                    None => gained.push(n),
                }
            }
            if gained.is_empty() {
                continue;
            }
            // Found on a copy in which it enters with all of them there, so that what stops or
            // repeats such triggers does so here too.
            let mut g = self.clone();
            let known = g.triggered.len();
            let owner = g.obj(x).owner;
            g.lpjn.not_created = true; // not to be asked about again
            g.w4bugs2_clones.releasing = true; // a clone has already entered as what it copies
            g.zone_triggers(x, Zone::Graveyard, Zone::Battlefield, owner);
            let its = |t: &&StackItem| {
                t.source == x && matches!(t.kind, StackKind::Trigger(n) if gained.contains(&n))
            };
            self.triggered
                .extend(g.triggered.iter().skip(known).filter(its).cloned());
        }
    }

    // ---- choices ----

    /// Whether `x` is every creature type (changeling, Maskwood Nexus, "all creature types").
    fn w4cmass_every_type(&self, x: ObjId) -> bool {
        self.has_subtype(x, ANY_OTHER_TYPE)
    }

    /// Every creature type a creature on the battlefield has, whatever gives it, then "" for any
    /// other type (they all do the same: only what is every creature type has it). A creature that
    /// is every type adds only its printed ones.
    fn w4cmass_creature_types(&self) -> Vec<String> {
        let creatures: Vec<(ObjId, bool)> = self
            .battlefield
            .iter()
            .filter(|&&x| self.types_of(x).creature)
            .map(|&x| (x, self.w4cmass_every_type(x)))
            .collect();
        // Every type a card or an effect names, then only those `has_subtype` finds.
        let mut known: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        known.extend(["Citizen", "Detective", "Elemental", "Spirit"]); // named in `has_base_subtype`
        for d in self.defs.iter() {
            if d.types.creature || !d.types.planeswalker {
                known.extend(d.subtypes.iter().map(|s| s.as_str()));
            }
            known.extend(d.statics.iter().filter_map(|s| s.subtype));
            known.extend(d.stages.iter().flat_map(|s| s.subtypes.iter().copied()));
            known.extend(d.lp_b.equipped_subtype);
        }
        for &(x, _) in &creatures {
            let o = self.obj(x);
            known.extend(o.extra_subtypes.iter().copied());
            known.extend(o.subtype_override);
            known.extend(o.eot_subtype.map(|e| e.1));
            known.extend(o.chosen_type.as_deref());
            known.extend(self.eot_creature(x).map(|e| e.3));
            known.extend(self.attached_creature_type(x));
            for c in self.type_changes(x) {
                known.extend(c.subtypes.iter().copied());
                known.extend(c.creature_form);
            }
        }
        let has = |x: ObjId, every: bool, s: &str| {
            if every {
                self.def_of(x).subtypes.iter().any(|t| t == s)
            } else {
                self.has_subtype(x, s)
            }
        };
        let mut options: Vec<String> = known
            .into_iter()
            .filter(|&s| !s.is_empty())
            .filter(|&s| !NONCREATURE_SUBTYPES.contains(&s) && !MORE_NONCREATURE_SUBTYPES.contains(&s))
            .filter(|&s| creatures.iter().any(|&(x, every)| has(x, every, s)))
            .take(254)
            .map(String::from)
            .collect();
        options.push(String::new());
        options
    }

    /// The answer to a creature type or color this lane asked for: kept for the next effect.
    /// Returns whether it was this lane's question.
    pub(super) fn w4cmass_chosen(&mut self, d: &Decision, a: Action) -> bool {
        let Action::Mode(i) = a else { return false };
        match d {
            Decision::ChooseCreatureType { card, options } if self.w4cmass.asked == Some(*card) => {
                self.w4cmass.chosen_type = Some(options[i as usize].clone());
            }
            Decision::ChooseColor { card } if self.w4cmass.asked == Some(*card) => {
                self.w4cmass.chosen_color = Some(i);
            }
            _ => return false,
        }
        self.w4cmass.asked = None;
        true
    }

    // ---- hooks ----

    /// Attackers were declared: "until end of turn, whenever a [subtype] attacks".
    pub(super) fn w4cmass_attackers_declared(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        let turn = self.turn;
        for (source, ability, controller, t, subtypes) in self.w4cmass.attack_watch.clone() {
            if t != turn || self.has_left(controller) {
                continue;
            }
            for &a in &attackers {
                if subtypes.iter().any(|s| self.has_subtype(a, s)) {
                    // It resolves as written, whatever the source is by then (CR 603.7e).
                    self.lpp_push_trigger(source, controller, ability.clone(), Some(a));
                }
            }
        }
    }

    /// The ability `WatchAttacks` `e` waits with: trigger number `trigger` of the card that says so.
    /// That's the source, unless it was a copy and has left since.
    fn w4cmass_watch_ability(&self, src: ObjId, trigger: usize, e: W4cMassEffect) -> Option<Ability> {
        let find = |d: &CardDef| {
            let says = |t: &crate::effect::Trigger| t.ability.effects.contains(&Effect::LaneW4cMass(e));
            if !d.triggers.iter().any(says) {
                return None;
            }
            d.triggers.get(trigger).map(|t| t.ability.clone())
        };
        find(self.def_of(src)).or_else(|| self.defs.iter().find_map(find))
    }

    /// Cascade (CR 702.85a) for a spell with {X} in its cost: on the stack X is the number chosen,
    /// so the spell's mana value includes it (CR 202.3e).
    fn w4cmass_cascade(&mut self, item: &StackItem) {
        let Some(spell) = item.extra else { return };
        let cost = self.def_of(spell).cost;
        let mv = cost.mana_value() + cost.x as u32 * self.obj(spell).x as u32;
        let p = item.controller;
        let (mut exiled, mut hit) = (Vec::new(), None);
        while let Some(&c) = self.players[p].library.last() {
            self.move_to(c, Zone::Exile);
            if !self.def_of(c).types.land && self.def_of(c).cost.mana_value() < mv {
                hit = Some(c);
                break;
            }
            exiled.push(c);
        }
        if self.lppc.chaos_game && self.lppc_averna_cascade(p, &exiled, hit) {
            return; // Averna: a land first (game/lp_pc.rs)
        }
        for &c in &exiled {
            self.move_to(c, Zone::Library);
        }
        self.put_among_rest(p, exiled, false);
        if let Some(c) = hit {
            self.obj_mut(c).cast_free = true;
            self.free_casts.push(c);
            self.free_caster = p;
            self.free_casts_to_bottom = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::Color;

    fn land_with(when: When) -> CardDef {
        let mut land = CardDef::basic_land("Plains", Color::White);
        let ability = Ability::default();
        land.triggers.push(crate::effect::Trigger { when, ability });
        land
    }

    /// A creature that lost its abilities, was given a "when this dies" ability afterwards and dies
    /// in a mass move keeps only that one (Clavileño).
    #[test]
    fn a_trigger_given_after_the_loss_stays() {
        let mut g = Game::empty(Arc::new(vec![land_with(When::Dies)]), 1, 0);
        let x = g.add_card(0, 0, Zone::Battlefield);
        g.triggered.clear();
        g.triggered.push(StackItem {
            kind: StackKind::Trigger(0),
            ..Game::casting(x, 0)
        });
        g.lpp_push_trigger(x, 0, Ability::default(), None);
        g.w4cmass_drop_own_triggers(x, 0);
        let left: Vec<StackKind> = g.triggered.iter().map(|t| t.kind).collect();
        assert!(matches!(left[..], [StackKind::Trigger(n)] if n >= lp_p::OWN_TRIGGERS));
    }

    /// An enters ability a permanent has only since another entered with it triggers once; one it
    /// had as it entered doesn't trigger again (CR 603.6a; two Slivers).
    #[test]
    fn an_enters_ability_gained_from_one_entering_too_triggers() {
        let mut g = Game::empty(Arc::new(vec![land_with(When::Enters)]), 1, 0);
        let x = g.add_card(0, 0, Zone::Battlefield);
        g.triggered.clear();
        let now = g.w4cmass_enters_abilities(x);
        assert_eq!(now.len(), 1);
        g.w4cmass_gained_enters(&[x], vec![now]);
        assert!(g.triggered.is_empty(), "had it already");
        g.w4cmass_gained_enters(&[x], vec![Vec::new()]);
        assert_eq!(g.triggered.iter().filter(|t| t.source == x).count(), 1);
    }

    /// A clone that still waits for what it copies hasn't had its enters event: an enters ability it
    /// gained meanwhile triggers in `w4bugs2_release`, not here as well.
    #[test]
    fn a_held_clone_doesnt_trigger_before_it_is_a_copy() {
        for seats in [2, 4] {
            let mut g = Game::empty(Arc::new(vec![land_with(When::Enters)]), 1, 0);
            g.n_players = seats;
            let owner = usize::from(seats / 2);
            let x = g.add_card(owner, 0, Zone::Battlefield);
            let zcc = g.obj(x).zcc;
            g.w4bugs2_clones.held.push(w4c_bugs2::W4Bugs2Held {
                card: x,
                zcc,
                from: Zone::Graveyard,
                last: owner,
                tapped: false,
                of: Vec::new(),
            });
            g.triggered.clear();
            g.w4cmass_gained_enters(&[x], vec![Vec::new()]);
            assert!(g.triggered.is_empty(), "{seats} seats: held");
            g.w4bugs2_clones.held.clear();
            g.w4cmass_gained_enters(&[x], vec![Vec::new()]);
            assert_eq!(g.triggered.len(), 1, "{seats} seats: not held");
        }
    }

    /// Karmic Justice's event: a mass destruction is one, permanents sacrificed together aren't
    /// (CR 701.21a).
    #[test]
    fn only_a_mass_destruction_counts_as_destroying() {
        for destroys in [false, true] {
            let land = land_with(When::OpponentDestroysYourNoncreature);
            let mut g = Game::empty(Arc::new(vec![land]), 1, 0);
            let source = g.add_card(0, 0, Zone::Battlefield);
            let watcher = g.add_card(1, 0, Zone::Battlefield);
            let set: Vec<ObjId> = (0..2).map(|_| g.add_card(1, 0, Zone::Battlefield)).collect();
            let item = Game::casting(source, 0);
            g.resolving = Some(Resolving {
                item: item.clone(),
                legal: Vec::new(),
                remaining: Default::default(),
                acts: true,
            });
            g.triggered.clear();
            if destroys {
                g.w4cmass_acts(&item, &[], set.clone(), &[W4cMassAct::Destroy]);
            } else {
                g.w4cmass_leave(set.clone(), Zone::Graveyard);
            }
            assert!(set.iter().all(|&x| g.obj(x).zone == Zone::Graveyard));
            let seen = g.triggered.iter().filter(|t| t.source == watcher).count();
            assert_eq!(seen, if destroys { 2 } else { 0 });
        }
    }
}
