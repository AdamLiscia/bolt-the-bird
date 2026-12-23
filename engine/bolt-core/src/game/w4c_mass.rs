//! Cards push 4, core lane mass: effects on every permanent (or graveyard card) that passes a list
//! of tests. The set is worked out once, as the effect happens, and everything in it is changed at
//! the same time: permanents that leave together see each other leave (CR 603.10a), permanents that
//! enter together see each other enter (CR 603.6a). Scripts in bolt-cards/src/scripts/w4_c_mass.rs,
//! tests in bolt-cards/tests/w4_c_mass.rs.
//!
//! Nothing here runs unless a card's script uses [`Effect::LaneW4cMass`] or one of this lane's two
//! flags (`LpPbExt::w4c_mass_fresh_kind_counters`, `Activated::w4c_mass_remove_x_kind_counters`).

use super::w4c_bugs18::W4Bugs18Leave;
use super::*;
use crate::effect::{
    W4cMassAct, W4cMassCards, W4cMassCmp, W4cMassEffect, W4cMassKind, W4cMassNum, W4cMassTest, W4cMassWho,
};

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
    /// "Until end of turn, whenever a [subtype] attacks": the source, its trigger, its controller,
    /// the turn, the subtypes.
    pub attack_watch: Vec<(ObjId, usize, PlayerId, u32, &'static [&'static str])>,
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
                self.w4cmass.attack_watch.push((src, trigger, p, turn, subtypes));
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
            W4cMassTest::NotSource => x != item.source,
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
            W4cMassTest::NotChosenType => self
                .w4cmass
                .chosen_type
                .as_ref()
                .is_some_and(|s| s.is_empty() || !self.has_subtype(x, s)),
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
    /// modal double-faced card.
    pub(super) fn w4cmass_mana_value(&self, x: ObjId) -> i32 {
        let o = self.obj(x);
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
                    self.w4cmass_leave_how(doomed, W4Bugs18Leave::Destroyed);
                }
                W4cMassAct::DestroyNoRegeneration => {
                    let doomed = self.w4cmass_not_saved(now, false, stripped);
                    self.w4cmass_leave_how(doomed, W4Bugs18Leave::Destroyed);
                }
                W4cMassAct::Exile => self.w4cmass_leave(now, Zone::Exile),
                W4cMassAct::ExileUntilSourceLeaves => {
                    // CR 610.3c: if the source already left, nothing is exiled.
                    if self.obj(src).zone == Zone::Battlefield {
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
                W4cMassAct::GainControlUntilEot | W4cMassAct::GainControl => {
                    let turn = self.turn;
                    for x in now {
                        let (before, zcc) = (self.obj(x).controller, self.obj(x).zcc);
                        if before == p {
                            continue;
                        }
                        if act == W4cMassAct::GainControlUntilEot {
                            self.control_until_eot.push((x, zcc, before));
                        }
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
    pub(super) fn w4cmass_not_saved(
        &mut self,
        set: Vec<ObjId>,
        regenerates: bool,
        stripped: bool,
    ) -> Vec<ObjId> {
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

    /// Moves every permanent of `set` to `to` at the same time. The engine moves one at a time, so
    /// the ones whose going would change how the others go (their statics and replacement effects)
    /// go last, and a trigger-holder that already went still gets the triggers for the ones after it:
    /// the same move is made on a copy of the game from before anything left, and the triggers that
    /// watcher has there are taken over (CR 603.10a: leaves-the-battlefield triggers look back).
    pub(super) fn w4cmass_leave(&mut self, set: Vec<ObjId>, to: Zone) {
        self.w4cmass_leave_how(set, W4Bugs18Leave::To(to));
    }

    /// The same, for each way to leave (lane bugs18).
    pub(super) fn w4cmass_leave_how(&mut self, mut set: Vec<ObjId>, how: W4Bugs18Leave) {
        set.retain(|&x| self.obj(x).zone == Zone::Battlefield);
        set.sort_by_key(|&x| self.w4cmass_leave_rank(x));
        if set.len() < 2 {
            for x in set {
                self.w4cmass_leave_one(x, how);
            }
            return;
        }
        let watchers: Vec<ObjId> = set
            .iter()
            .copied()
            .filter(|&x| self.w4bugs18_watches(x) && !self.lost_abilities(x))
            .collect();
        // The game from before is needed only if a watcher goes before another permanent.
        let early = set[..set.len() - 1].iter().any(|x| watchers.contains(x));
        let pre = early.then(|| self.w4bugs18_copy());
        // As they last existed, before any of them left (CR 608.2h).
        let last: Vec<(ObjId, i32, i32, bool, String)> = set
            .iter()
            .map(|&x| {
                let name = match watchers.contains(&x) {
                    true => self.def_of(x).name.clone(),
                    false => String::new(),
                };
                (x, self.power(x), self.toughness(x), self.lost_abilities(x), name)
            })
            .collect();
        let mut gone: Vec<ObjId> = Vec::new();
        // The same for those that are other cards once they have left (game/w4c_bugs73.rs).
        let mut changed: Vec<ObjId> = Vec::new();
        for (x, power, toughness, lost_abilities, name) in last {
            if self.obj(x).zone != Zone::Battlefield {
                continue; // it already went with something else (an Aura's creature)
            }
            let before = self.w4bugs73_own_last(x);
            let any = !(gone.is_empty() && changed.is_empty());
            let look_back = pre.as_ref().filter(|_| any).map(|pre| {
                let mut g = pre.w4bugs18_copy();
                g.triggered = self.triggered.clone();
                g.triggered_once_turn = self.triggered_once_turn.clone();
                for &w in gone.iter().chain(&changed) {
                    let used = self.obj(w).once_each_turn;
                    g.obj_mut(w).once_each_turn = used;
                }
                g.w4bugs73_numbers_from(self);
                g
            });
            self.w4cmass_leave_one(x, how);
            if self.obj(x).zone == Zone::Battlefield {
                continue;
            }
            let o = self.obj_mut(x);
            o.last_power = power;
            o.last_toughness = toughness;
            if lost_abilities {
                self.w4cmass_drop_own_triggers(x, before);
            }
            if let Some(mut g) = look_back {
                g.w4cmass_leave_one(x, how);
                self.w4cmass_take_triggers(&g, &gone, before);
                self.w4bugs73_take_abilities(&g, &gone, before); // game/w4c_bugs73.rs
                self.w4bugs73_take_as_it_was(&g, &changed, before);
                self.w4bugs73_numbers_from(&mut g);
                self.w4bugs2_take_doubled(&g, &gone); // "only once each turn", doubled
                self.w4bugs2_take_doubled(&g, &changed);
            }
            // A permanent that isn't the same card any more once it left (a copy, a back face) needs
            // its triggers' abilities kept.
            if watchers.contains(&x) {
                if self.def_of(x).name == name {
                    gone.push(x);
                } else {
                    changed.push(x);
                }
            }
        }
    }

    /// One permanent of a mass move leaves.
    pub(super) fn w4cmass_leave_one(&mut self, x: ObjId, how: W4Bugs18Leave) {
        match how {
            W4Bugs18Leave::Destroyed => {
                let before = (self.obj(x).controller, self.types_of(x).creature);
                self.move_to(x, Zone::Graveyard);
                self.fire_destroyed_by_opponent(x, before);
            }
            W4Bugs18Leave::To(Zone::Library) => self.put_on_bottom(x),
            W4Bugs18Leave::To(to) => self.move_to(x, to),
            W4Bugs18Leave::Shuffled { tokens_cease } => {
                self.move_to(x, Zone::Library);
                let token = self.is_token(x) || self.obj(x).card_copy;
                if tokens_cease && token && self.obj(x).zone == Zone::Library {
                    self.move_to(x, Zone::Gone); // CR 111.7
                }
            }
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
    /// one that works from the graveyard ("from anywhere").
    fn w4cmass_drop_own_triggers(&mut self, x: ObjId, before: usize) {
        let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
        let new = self.triggered.split_off(before);
        self.triggered.extend(new.into_iter().filter(|t| {
            t.source != x
                || match t.kind {
                    StackKind::Trigger(n) => whens.get(n) == Some(&When::PutIntoGraveyardFromAnywhere),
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
        if !auras.is_empty() {
            // Their controller chooses what each enters attached to, then all enter together.
            return self.lpt_graveyard_permanents_enter(auras, others, Vec::new(), false);
        }
        let entered = self.w4cmass_enter(others, p, how.tapped);
        if how.haste {
            for c in entered {
                self.w4cmass_until_eot(c, 0, 0, Keywords::HASTE);
            }
        }
    }

    /// Puts `cards` onto the battlefield under `p`'s control at the same time, tapped with
    /// `tapped`, and returns the ones that entered. The ones that make triggers happen again
    /// or not at all go first and the ones with statics last; a trigger-holder that entered after another card still
    /// gets its triggers for it, found on a copy of the game where it entered first.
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
        let enter = |g: &mut Game, c: ObjId| {
            if tapped {
                g.grpd.enter_tapped.push(c);
            }
            g.move_to_under(c, p);
            if tapped {
                g.grpd.enter_tapped.retain(|&x| x != c);
            }
            g.obj(c).zone == Zone::Battlefield
        };
        let watches = |g: &Game, c: ObjId| {
            let own = [When::Enters, When::Dies, When::Attacks];
            g.def_of(c).triggers.iter().any(|t| !own.contains(&t.when))
        };
        let pre = (cards.len() > 1 && cards.iter().any(|&c| watches(self, c))).then(|| self.clone());
        let mut entered = Vec::new();
        for &c in &cards {
            if enter(self, c) {
                entered.push(c);
            }
        }
        self.entered_together(&entered);
        let Some(pre) = pre else { return entered };
        for (i, &x) in entered.iter().enumerate() {
            let later: Vec<ObjId> = entered[i + 1..]
                .iter()
                .copied()
                .filter(|&w| watches(self, w))
                .collect();
            if later.is_empty() {
                continue;
            }
            let mut g = pre.clone();
            g.triggered = self.triggered.clone();
            g.triggered_once_turn = self.triggered_once_turn.clone();
            let known = g.triggered.len();
            for &w in &later {
                enter(&mut g, w);
            }
            let before: Vec<StackItem> = g.triggered.clone();
            enter(&mut g, x);
            for (k, t) in g.triggered.iter().enumerate() {
                let StackKind::Trigger(n) = t.kind else { continue };
                let when = g.def_of(t.source).triggers.get(n).map(|t| t.when);
                if !later.contains(&t.source)
                    || when == Some(When::OtherCreaturesYouControlEnterFromGraveyardOnceEachTurn)
                {
                    continue; // `entered_together` did that one
                }
                let more = before.get(k).map(|b| t.amount - b.amount);
                match more {
                    None => self.triggered.push(t.clone()),
                    Some(0) => {}
                    Some(d) if k < known => self.triggered[k].amount += d,
                    Some(d) => self.triggered.push(StackItem {
                        amount: d,
                        ..t.clone()
                    }),
                }
            }
            for e in &g.triggered_once_turn {
                if later.contains(&e.0) && !self.triggered_once_turn.contains(e) {
                    self.triggered_once_turn.push(*e);
                }
            }
        }
        entered
    }

    // ---- choices ----

    /// Every creature type a creature on the battlefield has, then "" for a type none of them has
    /// (any other type does exactly the same).
    fn w4cmass_creature_types(&self) -> Vec<String> {
        let mut options: Vec<String> = Vec::new();
        for &x in &self.battlefield {
            if !self.types_of(x).creature {
                continue;
            }
            let o = self.obj(x);
            let printed = self.def_of(x).subtypes.iter().map(|s| s.as_str());
            let more = o.extra_subtypes.iter().map(|s| s as &str);
            let changed = self.type_changes(x).flat_map(|c| c.subtypes.iter().copied());
            for s in printed.chain(more).chain(changed) {
                if !NONCREATURE_SUBTYPES.contains(&s) && !options.iter().any(|t| t == s) {
                    options.push(s.to_string());
                }
            }
        }
        options.sort();
        options.truncate(254);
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
        for (source, n, controller, t, subtypes) in self.w4cmass.attack_watch.clone() {
            if t != turn || self.has_left(controller) {
                continue;
            }
            for &a in &attackers {
                if subtypes.iter().any(|s| self.has_subtype(a, s)) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(a),
                        ..Game::casting(source, controller)
                    });
                }
            }
        }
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
