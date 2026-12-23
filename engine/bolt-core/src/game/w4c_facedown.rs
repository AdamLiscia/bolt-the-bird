//! Push 4 core, lane facedown: manifest, megamorph, and triggers for permanents turned face up.
//!
//! Built on what's there: `Object::face_down`, `Game::manifest`, morph's face-down cast and the "turn face
//! up" special action. This file adds
//!
//! - [`W4cFacedownExt`]: megamorph's counter, "as this is turned face up, put N counters on it", and
//!   "creatures with greater power can't block it";
//! - [`W4cFacedownWhen`]: triggers about permanents turned face up, face-down creatures entering, and
//!   creatures you control but don't own;
//! - [`W4cFacedownEffect`]: manifesting (any library, a hand, manifest dread) and what the triggers do.
//!
//! **Hidden information.** Nothing here names a face-down card. A trigger about a face-down permanent
//! carries no reference to it (`StackItem::extra` would pin its identity in `Game::determinize`); the
//! triggers that do refer to a permanent refer to one just turned face up. A manifested or cloaked
//! permanent may be any card, so `Game::hidden_face_down` says `FaceDownSlot::Any` for it, even if it has
//! morph, and it has no disguise ward (CR 702.168a: only if it was cast face down). What a card everyone
//! saw go onto the battlefield face down is (Deathmist Raptor), everyone knows.
//!
//! **Turning up what was manifested** (CR 701.40b, 701.40c, 701.58b-d): a creature card for its mana cost,
//! one with morph for either cost. `Action::Activate(id, 0)` is the morph cost if it has one, else the
//! mana cost; `Action::ActivateX { n: 0, x }` is the mana cost of a creature card with morph or with
//! {X} in its cost (CR 107.3d: X is chosen by the player; it's 0 afterwards). A permanent that lost its
//! abilities would have no morph cost face up, so only its mana cost is left (CR 702.37e).
//!
//! Every hook is behind [`W4cFacedownState::on`], set by a card with a piece of this lane or by the first
//! manifest, so a game without face-down permanents runs as before.

use super::*;

/// What a card of this lane has besides its triggers and effects (`ManaExt::w4c_facedown`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cFacedownExt {
    /// Set on every card that uses a piece of this lane: turns the hooks on.
    pub card: bool,
    /// Its morph cost is a megamorph cost (CR 702.37b): a +1/+1 counter if that cost was paid.
    pub megamorph: bool,
    /// "As this creature is turned face up, put N +1/+1 counters on it." (Hooded Hydra)
    pub face_up_counters: u8,
    /// "Creatures with power greater than this creature's power can't block it." (Silumgar Assassin)
    pub not_blocked_by_greater_power: bool,
}

/// This lane's trigger conditions ([`When::W4cFacedown`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFacedownWhen {
    /// "Whenever a permanent you control is turned face up": `creature`, only if it's a creature;
    /// `another`, not this one; `once`, "this ability triggers only once each turn". The permanent is
    /// "that" for the lane's effects.
    YoursTurnedUp {
        creature: bool,
        another: bool,
        once: bool,
    },
    /// The same, for a card in its owner's graveyard (Deathmist Raptor).
    YoursTurnedUpFromGraveyard,
    /// "Whenever you turn a permanent face up" (Growing Dread).
    YouTurnUp,
    /// "Whenever a face-down creature you control enters". It doesn't say which.
    FaceDownCreatureEnters,
    /// "Whenever a creature you control but don't own dies" (Thieving Amalgam); `about` is its owner.
    UnownedCreatureDies,
    /// "Whenever a creature you control that was turned face up this turn deals combat damage to a
    /// player" (Kaust, Eyes of the Glade).
    TurnedUpCreatureHitsPlayer,
    /// "Whenever one or more colorless creatures you control deal combat damage to a player" (Glitch
    /// Interpreter): once for each player.
    ColorlessCreaturesHitPlayer,
    /// Never on its own: the ability [`W4cFacedownEffect::GrantOnDeath`] gives (Whisperwood Elemental).
    Granted,
}

/// Whose library is manifested from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFacedownWho {
    You,
    ActivePlayer,
    /// The player a combat damage trigger is about.
    DamagedPlayer,
}

/// This lane's effects ([`Effect::LaneW4cFacedown`]). "That" is the permanent the trigger is about, if it's
/// still the same object on the battlefield.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFacedownEffect {
    /// Manifest the top card of a player's library, under your control.
    ManifestTop(W4cFacedownWho),
    /// Manifest a card from your hand (`Decision::W4cFacedownFromHand`).
    ManifestFromHand,
    /// Manifest dread (CR 701.62; `Decision::ManifestDread`).
    ManifestDread,
    /// Turn the permanent in this slot face up, if it's face down.
    TurnUpSlot(u8),
    /// Return the source from its owner's graveyard to the battlefield face up or face down, or don't
    /// (`Decision::W4cFacedownReturn`).
    ReturnSourceUpOrDown,
    /// If that's a creature, it gets +N/+N until end of turn.
    PumpThat { power: i32, toughness: i32 },
    /// Put N +1/+1 counters on that (`if_creature`: if it's a creature).
    CountersThat { n: i32, if_creature: bool },
    /// Put +1/+1 counters on that equal to its power.
    CountersThatEqualPower,
    /// If that's a creature, it fights the creature in this slot.
    FightThat(u8),
    /// The player the trigger is about loses N life and you gain N life.
    OwnerLosesYouGain(i32),
    /// The creature in this slot deals damage equal to its power to each other creature.
    SlotDealsPowerToEachOther(u8),
    /// Until end of turn, each face-up nontoken creature you control gains the source's trigger
    /// `trigger` as "when this creature dies".
    GrantOnDeath { trigger: usize },
}

/// Lane facedown's state. Untouched (and `on` false) in a game without its cards or a manifest.
#[derive(Clone, Debug, Default)]
pub struct W4cFacedownState {
    pub on: bool,
    /// The manifested and cloaked permanents, as (object, zone-change count).
    manifested: Vec<(ObjId, u32)>,
    /// The cards everyone saw enter face down, from a graveyard: (object, zone-change count).
    seen: Vec<(ObjId, u32)>,
    /// The permanents turned face up this turn: (object, zone-change count, turn).
    turned_up: Vec<(ObjId, u32, u32)>,
    /// "Triggers only once each turn": (source, zone-change count, turn) that have.
    once: Vec<(ObjId, u32, u32)>,
    /// Sources of `UnownedCreatureDies` that left the battlefield in the event going on, which look
    /// back in time (CR 603.10a): (source, trigger, its controller).
    left: Vec<(ObjId, usize, PlayerId)>,
}

impl Game {
    /// Turns the hooks on for a card of this lane (`note_def_gates`).
    pub(super) fn w4cfd_note_def(&mut self, def: usize) {
        self.w4cfd.on |= self.defs[def].mana_ext.w4c_facedown.card;
    }

    /// A new event begins: what left before it didn't leave with what leaves next.
    pub(super) fn w4cfd_new_event(&mut self) {
        self.w4cfd.left.clear();
    }

    // ---------------------------------------------------------------- manifesting

    fn w4cfd_manifested(&self, id: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.obj(id).face_down && self.w4cfd.manifested.contains(&(id, zcc))
    }

    /// `id` was just manifested or cloaked (`manifest`): noted if it's there, and the hooks are on.
    pub(super) fn w4cfd_mark(&mut self, id: ObjId) {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield || !o.face_down {
            return;
        }
        self.w4cfd.on = true;
        let o = self.obj(id);
        let entry = (id, o.zcc);
        let objects = &self.objects;
        self.w4cfd.manifested.retain(|&(x, z)| {
            let o = &objects[x.0 as usize];
            x != entry.0 && o.zcc == z && o.face_down
        });
        self.w4cfd.manifested.push(entry);
    }

    /// `hidden_face_down`: a manifested permanent may be any card, whatever it is; one everyone saw enter
    /// isn't hidden.
    pub(super) fn w4cfd_slot(&self, id: ObjId, slot: FaceDownSlot) -> Option<FaceDownSlot> {
        let o = self.obj(id);
        if o.zone == Zone::Battlefield && self.w4cfd.seen.contains(&(id, o.zcc)) {
            None
        } else if self.w4cfd_manifested(id) {
            Some(FaceDownSlot::Any)
        } else {
            Some(slot)
        }
    }

    /// A face-down permanent's disguise ward: not for a manifested one.
    pub(super) fn w4cfd_disguise_ward(&self, id: ObjId, ward: Option<ManaCost>) -> Option<ManaCost> {
        ward.filter(|_| !self.w4cfd_manifested(id))
    }

    // ---------------------------------------------------------------- turning face up

    /// What `Action::Activate(id, 0)` pays to turn the face-down `id` face up, and whether that's its
    /// morph cost: the morph cost if it would have one face up (CR 702.37e), else a manifested creature
    /// card's mana cost without {X} (CR 701.40b).
    pub(super) fn w4cfd_turn_up_cost(&self, id: ObjId) -> Option<(ManaCost, bool)> {
        let d = &self.defs[self.obj(id).def];
        if let Some(cost) = d.morph.filter(|_| !self.lost_abilities(id)) {
            return Some((cost, true));
        }
        (self.w4cfd_has_mana_cost(id) && d.cost.x == 0).then_some((d.cost, false))
    }

    /// Whether `id` is manifested and a creature card with a mana cost (none: CR 118.6, Dryad Arbor).
    fn w4cfd_has_mana_cost(&self, id: ObjId) -> bool {
        let d = &self.defs[self.obj(id).def];
        self.w4cfd_manifested(id) && d.types.creature && !d.types.land && !d.zones.no_mana_cost
    }

    /// The other ways to turn a manifested permanent face up, after `Activate(id, 0)`.
    pub(super) fn w4cfd_turn_up_options(&self, p: PlayerId, v: &mut Vec<Action>) {
        for id in self.permanents(p).filter(|&x| self.w4cfd_has_mana_cost(x)) {
            let d = &self.defs[self.obj(id).def];
            let morph = d.morph.is_some() && !self.lost_abilities(id);
            if d.cost.x == 0 && !morph {
                continue; // `Activate(id, 0)`
            }
            let max = if d.cost.x > 0 { self.cast_x_max(p) } else { 0 };
            for x in 0..=max {
                if !self.can_pay_for(p, &d.cost.with_x(x), None, PayFor::Ability(id)) {
                    break;
                }
                v.push(Action::ActivateX {
                    id,
                    n: 0,
                    victim: None,
                    x,
                });
            }
        }
    }

    /// Whether `ActivateX` on `id` turns it face up for its mana cost.
    pub(super) fn w4cfd_turns_up(&self, id: ObjId) -> bool {
        self.w4cfd.on && self.w4cfd_manifested(id)
    }

    /// The special action: pay `id`'s mana cost with this X and turn it face up (CR 701.40b).
    pub(super) fn w4cfd_turn_up_for_mana(&mut self, p: PlayerId, id: ObjId, x: u8) {
        let cost = self.defs[self.obj(id).def].cost.with_x(x);
        self.pay_mana_for(p, &cost, None, PayFor::Ability(id));
        self.w4cfd_turn_up(id, p);
        self.passes = 0;
        self.give_priority(p);
    }

    /// `p` turns `id` face up other than for a morph cost.
    fn w4cfd_turn_up(&mut self, id: ObjId, p: PlayerId) {
        self.obj_mut(id).face_down = false;
        self.resync_static_source(id);
        self.w4cfd_turning_up(id, false);
        self.turned_face_up(id);
        self.w4cfd_turned_up(id, p);
    }

    /// As `id` turns face up, before anything triggers: its counters (CR 614.1e, 702.37b).
    pub(super) fn w4cfd_turning_up(&mut self, id: ObjId, morph_cost_paid: bool) {
        if self.lost_abilities(id) {
            return;
        }
        let ext = self.def_of(id).mana_ext.w4c_facedown;
        let n = i32::from(ext.face_up_counters) + i32::from(ext.megamorph && morph_cost_paid);
        if n > 0 {
            self.add_counters(id, n);
        }
    }

    /// `id` was just turned face up. If it isn't a creature now, it's no longer attacking or blocking (CR
    /// 506.4); an attacker it blocked stays blocked (CR 509.1h).
    pub(super) fn w4cfd_leave_combat(&mut self, id: ObjId) {
        let fighting = |c: &Combat| c.attackers.contains(&id) || c.is_blocking(id);
        if !self.combat.as_ref().is_some_and(fighting) || self.types_of(id).creature {
            return;
        }
        let c = self.combat.as_mut().expect("in combat");
        if c.is_blocking(id) {
            c.turned_noncreature.push(id);
        }
        c.attackers.retain(|&a| a != id);
        c.blocks.retain(|b| b.1 != id);
        c.at_planeswalker.retain(|e| e.0 != id);
        c.attacked.retain(|e| e.0 != id);
        c.unblocked_damage.retain(|&a| a != id);
    }

    /// `p` turned `id` face up: the triggers of everything else about it.
    pub(super) fn w4cfd_turned_up(&mut self, id: ObjId, p: PlayerId) {
        let (turn, zcc, controller) = (self.turn, self.obj(id).zcc, self.obj(id).controller);
        if self.obj(id).zone != Zone::Battlefield {
            return;
        }
        self.w4cfd.turned_up.retain(|e| e.2 == turn);
        self.w4cfd.turned_up.push((id, zcc, turn));
        self.w4cfd.once.retain(|e| e.2 == turn);
        let is_creature = self.types_of(id).creature;
        let that = |source: ObjId, n: usize, q: PlayerId| StackItem {
            kind: StackKind::Trigger(n),
            extra: Some(id),
            amount: zcc as i32,
            ..Game::casting(source, q)
        };
        for (source, n, w) in self.w4cfd_sources(controller) {
            let W4cFacedownWhen::YoursTurnedUp {
                creature,
                another,
                once,
            } = w
            else {
                continue;
            };
            if (creature && !is_creature) || (another && source == id) {
                continue;
            }
            if once {
                let entry = (source, self.obj(source).zcc, turn);
                if self.w4cfd.once.contains(&entry) {
                    continue;
                }
                self.w4cfd.once.push(entry);
            }
            self.triggered.push(that(source, n, controller));
        }
        for (source, n, w) in self.w4cfd_sources(p) {
            if w == W4cFacedownWhen::YouTurnUp {
                self.triggered.push(that(source, n, p));
            }
        }
        for c in self.players[controller].graveyard.clone() {
            for n in self.w4cfd_triggers(c, W4cFacedownWhen::YoursTurnedUpFromGraveyard) {
                self.triggered.push(StackItem {
                    source_zcc: Some(self.obj(c).zcc),
                    ..that(c, n, controller)
                });
            }
        }
    }

    // ---------------------------------------------------------------- triggers

    /// This lane's triggers among the permanents `p` controls.
    fn w4cfd_sources(&self, p: PlayerId) -> Vec<(ObjId, usize, W4cFacedownWhen)> {
        let mut out = Vec::new();
        for id in self.permanents(p) {
            for (n, t) in self.def_of(id).triggers.iter().enumerate() {
                if let When::W4cFacedown(w) = t.when {
                    if !self.lost_abilities(id) {
                        out.push((id, n, w));
                    }
                }
            }
        }
        out
    }

    /// The indices of `id`'s triggers on `w`.
    fn w4cfd_triggers(&self, id: ObjId, w: W4cFacedownWhen) -> Vec<usize> {
        self.def_of(id)
            .triggers
            .iter()
            .enumerate()
            .filter(|(_, t)| t.when == When::W4cFacedown(w))
            .map(|(n, _)| n)
            .collect()
    }

    /// `id` changed zones (`zone_triggers`), before its face-down status and copied values are gone.
    pub(super) fn w4cfd_zone(&mut self, id: ObjId, from: Zone, to: Zone, last_controller: PlayerId) {
        let o = self.obj(id);
        let (owner, controller, face_down) = (o.owner, o.controller, o.face_down);
        if to == Zone::Battlefield && from != Zone::Battlefield && face_down && self.types_of(id).creature {
            for (source, n, w) in self.w4cfd_sources(controller) {
                if w == W4cFacedownWhen::FaceDownCreatureEnters {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(source, controller)
                    });
                }
            }
        }
        if from != Zone::Battlefield || to == Zone::Battlefield {
            return;
        }
        if !self.lost_abilities(id) {
            for n in self.w4cfd_triggers(id, W4cFacedownWhen::UnownedCreatureDies) {
                self.w4cfd.left.push((id, n, last_controller));
            }
        }
        if to != Zone::Graveyard || owner == last_controller || !self.types_of(id).creature {
            return;
        }
        let here = self
            .w4cfd_sources(last_controller)
            .into_iter()
            .filter(|&(_, _, w)| w == W4cFacedownWhen::UnownedCreatureDies)
            .map(|(source, n, _)| (source, n));
        // One that was a copy is its own card again by now, without the ability.
        let gone = self
            .w4cfd
            .left
            .iter()
            .filter(|&&(source, n, q)| {
                q == last_controller
                    && self
                        .w4cfd_triggers(source, W4cFacedownWhen::UnownedCreatureDies)
                        .contains(&n)
            })
            .map(|&(source, n, _)| (source, n));
        for (source, n) in here.chain(gone).collect::<Vec<_>>() {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                about: Some(owner),
                ..Game::casting(source, last_controller)
            });
        }
    }

    /// Combat damage was dealt to players: `hits` are the creatures that dealt it.
    pub(super) fn w4cfd_hits(&mut self, hits: &[(ObjId, i32)]) {
        let multi = self.multi_combat_now();
        let hit_by = |g: &Game, a: ObjId| {
            if multi {
                g.defending_player(a)
            } else {
                g.defender_of(g.obj(a).controller)
            }
        };
        let mut groups: Vec<(PlayerId, PlayerId)> = Vec::new();
        for &(a, _) in hits {
            let (p, q) = (self.obj(a).controller, hit_by(self, a));
            let fresh = (a, self.obj(a).zcc, self.turn);
            if self.w4cfd.turned_up.contains(&fresh) {
                self.w4cfd_hit(p, q, W4cFacedownWhen::TurnedUpCreatureHitsPlayer);
            }
            if self.colors_of(a) == [false; 5] && !groups.contains(&(p, q)) {
                groups.push((p, q));
            }
        }
        for (p, q) in groups {
            self.w4cfd_hit(p, q, W4cFacedownWhen::ColorlessCreaturesHitPlayer);
        }
    }

    fn w4cfd_hit(&mut self, p: PlayerId, q: PlayerId, when: W4cFacedownWhen) {
        for (source, n, w) in self.w4cfd_sources(p) {
            if w == when {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    about: Some(q),
                    ..Game::casting(source, p)
                });
            }
        }
    }

    /// "Creatures with power greater than this creature's power can't block it."
    pub(super) fn w4cfd_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        self.def_of(attacker)
            .mana_ext
            .w4c_facedown
            .not_blocked_by_greater_power
            && !self.lost_abilities(attacker)
            && self.power(blocker) > self.power(attacker)
    }

    // ---------------------------------------------------------------- effects

    /// The permanent `item`'s trigger is about, if it's still there.
    fn w4cfd_that(&self, item: &StackItem, creature: bool) -> Option<ObjId> {
        item.extra.filter(|&x| {
            let o = self.obj(x);
            o.zone == Zone::Battlefield
                && o.zcc as i32 == item.amount
                && (!creature || self.types_of(x).creature)
        })
    }

    /// Resolves this lane's effects (`run_effect`).
    pub(super) fn w4cfd_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cFacedownEffect) {
        let p = item.controller;
        match e {
            W4cFacedownEffect::ManifestTop(who) => {
                let q = match who {
                    W4cFacedownWho::You => p,
                    W4cFacedownWho::ActivePlayer => self.active,
                    W4cFacedownWho::DamagedPlayer => self.damaged_player(item),
                };
                if let Some(&c) = self.players[q].library.last() {
                    self.manifest(p, c);
                }
            }
            W4cFacedownEffect::ManifestFromHand => {
                if !self.players[p].hand.is_empty() {
                    self.ask(p, Decision::W4cFacedownFromHand);
                }
            }
            W4cFacedownEffect::ManifestDread => {
                let cards: Vec<ObjId> = self.players[p].library.iter().rev().take(2).copied().collect();
                match cards.len() {
                    0 => {}
                    1 => self.manifest(p, cards[0]),
                    _ => self.ask(p, Decision::ManifestDread { cards }),
                }
            }
            W4cFacedownEffect::TurnUpSlot(n) => {
                if let Some(x) = Game::slot_object(item, legal, n) {
                    if self.can_turn_face_up(x) {
                        self.w4cfd_turn_up(x, p);
                    }
                }
            }
            W4cFacedownEffect::ReturnSourceUpOrDown => {
                let card = item.source;
                if self.obj(card).zone == Zone::Graveyard && self.still_same_source(item) {
                    self.ask(p, Decision::W4cFacedownReturn { card });
                }
            }
            W4cFacedownEffect::PumpThat { power, toughness } => {
                if let Some(obj) = self.w4cfd_that(item, true) {
                    let zcc = self.obj(obj).zcc;
                    self.until_eot.push(Modifier {
                        obj,
                        zcc,
                        power,
                        toughness,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W4cFacedownEffect::CountersThat { n, if_creature } => {
                if let Some(x) = self.w4cfd_that(item, if_creature) {
                    self.add_counters(x, n);
                }
            }
            W4cFacedownEffect::CountersThatEqualPower => {
                if let Some(x) = self.w4cfd_that(item, false) {
                    let n = self.power(x);
                    if n > 0 {
                        self.add_counters(x, n);
                    }
                }
            }
            W4cFacedownEffect::FightThat(n) => {
                let it = self.w4cfd_that(item, true);
                if let (Some(a), Some(b)) = (it, Game::slot_object(item, legal, n)) {
                    let (x, y) = (self.power(a), self.power(b));
                    if x > 0 {
                        self.deal_damage(a, Target::Object(b), x);
                    }
                    if y > 0 {
                        self.deal_damage(b, Target::Object(a), y);
                    }
                }
            }
            W4cFacedownEffect::OwnerLosesYouGain(n) => {
                if let Some(q) = item.about.filter(|&q| !self.has_left(q)) {
                    self.lose_life(q, n);
                }
                self.gain_life(p, n);
            }
            W4cFacedownEffect::SlotDealsPowerToEachOther(n) => {
                let Some(x) = Game::slot_object(item, legal, n) else {
                    return;
                };
                if !self.types_of(x).creature {
                    return; // turned face up as something else: it has no power (CR 208.3)
                }
                let power = self.power(x);
                if power <= 0 {
                    return;
                }
                let others: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| c != x && self.types_of(c).creature)
                    .collect();
                for c in others {
                    self.deal_damage(x, Target::Object(c), power);
                }
            }
            W4cFacedownEffect::GrantOnDeath { trigger } => {
                // A copy sacrificed for this is its own card again by now: nothing to point at.
                let there = self.def_of(item.source).triggers.get(trigger).map(|t| t.when);
                if there != Some(When::W4cFacedown(W4cFacedownWhen::Granted)) {
                    return;
                }
                for obj in self.creatures(p).collect::<Vec<_>>() {
                    if self.obj(obj).face_down || self.is_token(obj) {
                        continue;
                    }
                    let zcc = self.obj(obj).zcc;
                    self.until_eot.push(Modifier {
                        obj,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords: Keywords::NONE,
                        dies: Some((item.source, trigger, p)),
                    });
                }
            }
        }
    }

    // ---------------------------------------------------------------- decisions

    /// The answers to this lane's decisions.
    pub(super) fn w4cfd_answers(&self, p: PlayerId, d: &Decision) -> Vec<Action> {
        match d {
            Decision::W4cFacedownFromHand => self.players[p].hand.iter().map(|&c| Action::Pick(c)).collect(),
            _ => vec![Action::Mode(0), Action::Mode(1), Action::No],
        }
    }

    pub(super) fn w4cfd_decide(&mut self, p: PlayerId, d: Decision, a: Action) {
        match (d, a) {
            (Decision::W4cFacedownFromHand, Action::Pick(c)) => self.manifest(p, c),
            (Decision::W4cFacedownReturn { card }, Action::Mode(0)) => self.move_to_under(card, p),
            // Face down, but not manifested: only its morph cost turns it face up. Everyone saw it.
            (Decision::W4cFacedownReturn { card }, Action::Mode(_)) => {
                self.enter_face_down(p, card);
                let (o, objects) = (self.obj(card), &self.objects);
                let entry = (card, o.zcc);
                let there = o.zone == Zone::Battlefield;
                self.w4cfd
                    .seen
                    .retain(|&(x, z)| x != card && objects[x.0 as usize].zcc == z);
                if there {
                    self.w4cfd.seen.push(entry);
                }
            }
            _ => {}
        }
    }
}
