//! Push 4 core, lane want8: Equipment and planeswalkers. Behind the per-game [`W4cWant8State::on`]
//! gate, set by a card with [`W4cWant8Ext::card`]: without one, every hook here does nothing.
//!
//! - "One or more" batches: creatures dying (Chainsaw), and creatures you control or creature cards
//!   in your graveyard going to exile (Kaya, Spirits' Justice). What moves together is one event; a
//!   batch closes as state-based actions are next checked, so each check's own deaths are a batch
//!   apart. A limit: two instructions of one resolution that each move something are two events (CR
//!   603.2c) but count as one batch here. Closing it between two `Effect`s would be wrong as well: a
//!   script may spell one instruction as several (Rise of the Witch-king's "each player sacrifices").
//! - Damage: doubled for the equipped creature (Mjölnir) or for sources of the chosen type
//!   (Collective Inferno), plus Hawkeye's power (after all doublers, Gisela's too: never worse for
//!   whoever is damaged, whose choice the order is, CR 616.1), all prevented on the
//!   equipped creature (Caduceus).
//! - Choices are `Decision::LpPbAsk` with [`LpPbWhy::W4cWant8Pick`]. Where each player chooses, they
//!   all choose first, in turn order, and then everything happens at once (CR 101.4).

use super::*;
use crate::effect::{W3cCEffect, W3cObjs, W3cRider, W3cUntil};

/// Lane want8's part of a card ([`crate::card::ManaExt::w4c_want8`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cWant8Ext {
    /// This lane's card: turns the lane's hooks on for the game.
    pub card: bool,
    /// "Double all damage equipped creature would deal." (Mjölnir, Hammer of Thor)
    pub doubles_equipped: bool,
    /// "Double all damage that sources you control of the chosen type would deal." (Collective
    /// Inferno)
    pub doubles_chosen_type: bool,
    /// "If a source you control would deal noncombat damage to an opponent or a permanent an opponent
    /// controls, instead it deals that much damage plus X, where X is [this]'s power." (Hawkeye)
    pub noncombat_plus_power: bool,
    /// "As long as you have 30 or more life, equipped creature has 'Prevent all damage that would be
    /// dealt to this creature.'" (Caduceus, Staff of Hermes)
    pub shields_equipped_at_30: bool,
    /// "Enchanted creature is legendary in addition to its other types." (Super-Soldier Serum)
    pub makes_legendary: bool,
}

/// Lane want8's triggers ([`When::W4cWant8`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant8When {
    /// "Whenever one or more creatures die". (Chainsaw)
    CreaturesDie,
    /// "Whenever one or more creatures you control and/or creature cards in your graveyard are put
    /// into exile". The trigger's amount is the number of its batch. (Kaya, Spirits' Justice)
    YoursExiled,
    /// "Whenever equipped creature becomes blocked by a creature", once for each blocker (CR 509.3d).
    /// (Infiltration Lens)
    EquippedBlockedByCreature,
    /// "Whenever enchanted creature attacks or blocks": it's the trigger's `extra`, its zone-change
    /// count the amount. (Super-Soldier Serum)
    EnchantedAttacksOrBlocks,
    /// "Whenever a creature you control that's enchanted or equipped attacks", in target slot 0 if
    /// that's `triggering`. (Reyav, Master Smith)
    YourEnchantedOrEquippedAttacks,
    /// "Whenever a Mountain you control enters", for an emblem. (Koth, Fire of Resistance)
    MountainEntersForEmblem,
}

/// Lane want8's effects ([`Effect::LaneW4cWant8`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant8Effect {
    /// "Put a rev counter on this Equipment", if it's still the same object.
    RevCounterOnThis,
    /// "If it's an artifact creature, it gets +P/+T until end of turn", the permanent in `slot`.
    PumpIfArtifactCreature { slot: u8, power: i32, toughness: i32 },
    /// The creature in `slot` gets +P/+T until your next turn, at any number of players.
    PumpUntilYourNextTurn { slot: u8, power: i32, toughness: i32 },
    /// "Each player sacrifices a creature of their choice. If you sacrificed a creature this way,
    /// create" this token.
    EachSacrificesCreatureThenToken { def: usize },
    /// "Each opponent discards two cards. For each opponent who didn't discard two nonland cards this
    /// way, you draw a card."
    EachOpponentDiscardsTwo,
    /// "You may choose a creature card from among them. Until end of turn, target token you control
    /// becomes a copy of it, except it has flying."
    TokenBecomesExiledCard,
    /// "Exile a card from a graveyard."
    ExileCardFromAGraveyard,
    /// Damage to the target in `slot` equal to the number of Mountains you control.
    DamagePerMountain { slot: u8 },
    /// "Attach any number of target Equipment you control to it": every legal target, to the creature
    /// the trigger is about.
    AttachTargetsToThatCreature,
    /// "Artifacts you control become artifact creatures with base power and toughness P/T until end of
    /// turn."
    YourArtifactsBecomeCreatures { power: i32, toughness: i32 },
    /// "Until end of turn, this Equipment gains" the card's trigger number `trigger` (written with
    /// `When::Never`): "Whenever equipped creature deals combat damage to a player, ...".
    GainsCombatDamageTrigger { trigger: usize },
}

/// What [`LpPbWhy::W4cWant8Pick`] asks, answered with `Action::Pick`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant8Ask {
    /// The creature you sacrifice.
    Sacrifice,
    /// The next card you discard.
    Discard,
    /// The exiled creature card the token becomes a copy of; `No`: none.
    CopyExiled,
    /// The card in any graveyard to exile.
    ExileFromGraveyard,
}

/// A choice in progress.
#[derive(Clone, Debug)]
struct Pick {
    ask: W4cWant8Ask,
    source: ObjId,
    /// The effect's controller, and the token it makes.
    controller: PlayerId,
    token: usize,
    player: PlayerId,
    options: Vec<ObjId>,
    left: u8,
    /// Who still has to choose.
    queue: Vec<PlayerId>,
    chosen: Vec<(PlayerId, ObjId)>,
}

/// A "one or more" trigger whose batch is still open.
#[derive(Clone, Debug)]
struct Open {
    /// What triggers, as it saw this.
    by: Watcher,
    /// The exiled cards with their zone-change count in exile.
    cards: Vec<(ObjId, u32)>,
}

/// A permanent with a trigger: (it, its zone-change count, its controller, the trigger's number).
type Watcher = (ObjId, u32, PlayerId, usize);

/// Lane want8's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cWant8State {
    /// A card of this lane is in the game.
    pub on: bool,
    /// One that makes creatures legendary is.
    legendary: bool,
    pick: Option<Pick>,
    open: Vec<Open>,
    /// Permanents with a `YoursExiled` trigger that left since the last batch closed: such a trigger
    /// looks back (CR 603.10a), so it sees what's exiled along with them.
    left: Vec<Watcher>,
    /// The number of the last closed batch of exiled cards, and the ones a trigger still needs.
    batch: i32,
    batches: Vec<(i32, Vec<(ObjId, u32)>)>,
    /// Equipment with a gained trigger: (it, its zone-change count, the turn, the trigger).
    gained: Vec<(ObjId, u32, u32, usize)>,
    /// The creatures Caduceus shields in this combat damage step.
    step_shields: Vec<ObjId>,
}

fn flying(d: &mut CardDef) {
    d.keywords = d.keywords.with(Keywords::FLYING);
}

impl Game {
    pub(super) fn w4c_want8_note_def(&mut self, def: usize) {
        let x = self.defs[def].mana_ext.w4c_want8;
        self.w4c_want8.on |= x.card;
        self.w4c_want8.legendary |= x.makes_legendary;
    }

    /// This lane's part of `id`, a permanent with its abilities.
    fn w4c_want8_ext(&self, id: ObjId) -> W4cWant8Ext {
        let x = self.def_of(id).mana_ext.w4c_want8;
        if x.card && !self.lost_abilities(id) {
            x
        } else {
            W4cWant8Ext::default()
        }
    }

    /// The numbers of `id`'s triggers with `when`, if it has its abilities.
    fn w4c_want8_triggers(&self, id: ObjId, when: W4cWant8When) -> Vec<usize> {
        let d = self.def_of(id);
        if !d.mana_ext.w4c_want8.card || self.lost_abilities(id) {
            return Vec::new();
        }
        let hit = |(n, t): (usize, &crate::effect::Trigger)| (t.when == When::W4cWant8(when)).then_some(n);
        d.triggers.iter().enumerate().filter_map(hit).collect()
    }

    /// Every permanent with a `when` trigger.
    fn w4c_want8_watchers(&self, when: W4cWant8When) -> Vec<Watcher> {
        let mut v = Vec::new();
        for &x in &self.battlefield {
            for n in self.w4c_want8_triggers(x, when) {
                v.push((x, self.obj(x).zcc, self.obj(x).controller, n));
            }
        }
        v
    }

    /// What's attached to `id` now.
    fn w4c_want8_attached(&self, id: ObjId) -> Vec<ObjId> {
        let at = Some((id, self.obj(id).zcc));
        let on = |x: &ObjId| self.obj(*x).attached_to == at;
        self.battlefield.iter().copied().filter(on).collect()
    }

    // ---- batches ----

    /// `id` is about to go from `from` to `to`.
    pub(super) fn w4c_want8_moving(&mut self, id: ObjId, from: Zone, to: Zone) {
        if from == to {
            return;
        }
        let creature = from == Zone::Battlefield && self.types_of(id).creature;
        if creature && to == Zone::Graveyard {
            for w in self.w4c_want8_watchers(W4cWant8When::CreaturesDie) {
                self.w4c_want8_note(w, None);
            }
        }
        // A creature its controller loses, or a creature card from its owner's graveyard.
        let whose = if to != Zone::Exile {
            None
        } else if creature {
            Some(self.obj(id).controller)
        } else if from == Zone::Graveyard && !self.is_token(id) && self.def_of(id).types.creature {
            Some(self.obj(id).owner)
        } else {
            None
        };
        if let Some(q) = whose {
            let card = (id, self.obj(id).zcc + 1);
            let mut watching = self.w4c_want8_watchers(W4cWant8When::YoursExiled);
            watching.extend(self.w4c_want8.left.iter().copied());
            for w in watching.into_iter().filter(|w| w.2 == q) {
                self.w4c_want8_note(w, Some(card));
            }
        }
        if from == Zone::Battlefield {
            let (p, zcc) = (self.obj(id).controller, self.obj(id).zcc);
            for n in self.w4c_want8_triggers(id, W4cWant8When::YoursExiled) {
                self.w4c_want8.left.push((id, zcc, p, n));
            }
            if self.def_of(id).mana_ext.w4c_want8.card {
                self.obj_mut(id).kind_counters = 0; // CR 122.2: Chainsaw's cease to exist
            }
        }
    }

    /// One more event for that trigger's open batch.
    fn w4c_want8_note(&mut self, by: Watcher, card: Option<(ObjId, u32)>) {
        let open = &mut self.w4c_want8.open;
        match open.iter_mut().find(|o| o.by == by) {
            Some(o) => o.cards.extend(card),
            None => open.push(Open {
                by,
                cards: card.into_iter().collect(),
            }),
        }
    }

    /// Closes the open batches: each triggers once.
    pub(super) fn w4c_want8_flush(&mut self) {
        self.w4c_want8.left.clear();
        for o in std::mem::take(&mut self.w4c_want8.open) {
            let mut amount = 0;
            if !o.cards.is_empty() {
                // Forget the batches whose triggers are gone.
                let waiting: Vec<i32> = self
                    .items
                    .iter()
                    .chain(self.triggered.iter())
                    .chain(self.resolving.as_ref().map(|r| &r.item))
                    .chain(self.choosing.as_ref().map(|c| &c.item))
                    .map(|i| i.amount)
                    .collect();
                let st = &mut self.w4c_want8;
                st.batches.retain(|b| waiting.contains(&b.0));
                st.batch += 1;
                amount = st.batch;
                st.batches.push((amount, o.cards));
            }
            let (source, zcc, player, trigger) = o.by;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(trigger),
                amount,
                source_zcc: Some(zcc),
                ..Game::casting(source, player)
            });
        }
    }

    // ---- combat ----

    /// `c` was just declared an attacker.
    pub(super) fn w4c_want8_attacks(&mut self, c: ObjId) {
        self.w4c_want8_attacks_or_blocks(c);
        if !self.lpf_enchanted_or_equipped(c) {
            return;
        }
        let (p, zcc) = (self.obj(c).controller, self.obj(c).zcc);
        for (x, _, q, n) in self.w4c_want8_watchers(W4cWant8When::YourEnchantedOrEquippedAttacks) {
            if q == p {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    targets: vec![Chosen::Object(c, zcc)],
                    extra: Some(c),
                    ..Game::casting(x, q)
                });
            }
        }
    }

    /// `c` attacks, or is declared a blocker.
    pub(super) fn w4c_want8_attacks_or_blocks(&mut self, c: ObjId) {
        let zcc = self.obj(c).zcc;
        for x in self.w4c_want8_attached(c) {
            for n in self.w4c_want8_triggers(x, W4cWant8When::EnchantedAttacksOrBlocks) {
                let q = self.obj(x).controller;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(c),
                    amount: zcc as i32,
                    ..Game::casting(x, q)
                });
            }
        }
    }

    /// Blockers were declared.
    pub(super) fn w4c_want8_blocked(&mut self) {
        let blocks = self.combat.as_ref().map(|c| c.blocks.clone()).unwrap_or_default();
        for (b, a) in blocks {
            for x in self.w4c_want8_attached(a) {
                for n in self.w4c_want8_triggers(x, W4cWant8When::EquippedBlockedByCreature) {
                    let q = self.obj(x).controller;
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(b),
                        ..Game::casting(x, q)
                    });
                }
            }
        }
    }

    /// The creature `e` is attached to dealt combat damage to `q`.
    pub(super) fn w4c_want8_hit(&mut self, e: ObjId, q: PlayerId, amount: i32) {
        let (zcc, turn) = (self.obj(e).zcc, self.turn);
        for (x, z, t, n) in self.w4c_want8.gained.clone() {
            if (x, z, t) == (e, zcc, turn) && !self.lost_abilities(e) {
                let p = self.obj(e).controller;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    amount,
                    about: Some(q),
                    ..Game::casting(e, p)
                });
            }
        }
    }

    // ---- statics ----

    /// `id` just entered the battlefield.
    pub(super) fn w4c_want8_entered(&mut self, id: ObjId) {
        if self.has_subtype(id, "Mountain") {
            let p = self.obj(id).controller;
            self.fire_subsystems(p, When::W4cWant8(W4cWant8When::MountainEntersForEmblem));
        }
    }

    /// Whether an Aura makes `id` legendary.
    pub(super) fn w4c_want8_legendary(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        self.w4c_want8.legendary
            && o.zone == Zone::Battlefield
            && self.static_sources.iter().any(|&x| {
                self.obj(x).attached_to == Some((id, o.zcc)) && self.w4c_want8_ext(x).makes_legendary
            })
    }

    /// Whether `id` is a legendary non-Villain that's red and/or white ("worthy").
    pub(super) fn w4c_want8_worthy(&self, id: ObjId) -> bool {
        let c = self.colors_of(id);
        self.types_of(id).legendary && (c[0] || c[3]) && !self.has_subtype(id, "Villain")
    }

    /// What this lane multiplies the damage `source` deals by.
    pub(super) fn w4c_want8_doubling(&self, source: ObjId) -> i32 {
        let o = self.obj(source);
        let mut n = 0;
        if o.zone == Zone::Battlefield {
            let hammer = |x: &ObjId| self.w4c_want8_ext(*x).doubles_equipped;
            let on_it = self.w4c_want8_attached(source);
            n += on_it.into_iter().filter(hammer).count();
        }
        n += self
            .permanents(o.controller)
            .filter(|&x| self.w4c_want8_ext(x).doubles_chosen_type)
            .filter(|&x| {
                let ty = self.obj(x).chosen_type.as_deref();
                ty.is_some_and(|t| self.has_subtype(source, t))
            })
            .count();
        1 << n.min(10)
    }

    /// `amount` damage from `source` to `target`, with every Hawkeye's power added.
    pub(super) fn w4c_want8_plus(&self, source: ObjId, target: Target, amount: i32) -> i32 {
        let p = self.obj(source).controller;
        let victim = match target {
            Target::Player(q) => q,
            Target::Object(x) => self.obj(x).controller,
        };
        if self.in_combat_damage || amount <= 0 || victim == p {
            return amount;
        }
        let more: i32 = self
            .permanents(p)
            .filter(|&x| self.w4c_want8_ext(x).noncombat_plus_power)
            .map(|x| self.power(x).max(0))
            .sum();
        amount.saturating_add(more)
    }

    /// Combat damage is about to be dealt, all at once (CR 510.2): who's shielded is decided now, not
    /// by the life gained or lost in between.
    pub(super) fn w4c_want8_note_shields(&mut self) {
        let on: Vec<ObjId> = self.battlefield.clone();
        self.w4c_want8.step_shields = on.into_iter().filter(|&x| self.w4c_want8_shield(x)).collect();
    }

    /// Whether all damage to `id` is prevented (Caduceus, Staff of Hermes).
    pub(super) fn w4c_want8_shielded(&self, id: ObjId) -> bool {
        if self.in_combat_damage {
            self.w4c_want8.step_shields.contains(&id)
        } else {
            self.w4c_want8_shield(id)
        }
    }

    fn w4c_want8_shield(&self, id: ObjId) -> bool {
        self.obj(id).zone == Zone::Battlefield
            && self.w4c_want8_attached(id).into_iter().any(|x| {
                self.w4c_want8_ext(x).shields_equipped_at_30
                    && self.players[self.obj(x).controller].life >= 30
            })
    }

    // ---- effects ----

    pub(super) fn w4c_want8_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cWant8Effect) {
        let p = item.controller;
        let on_battlefield = |g: &Game, slot: u8| {
            Game::slot_object(item, legal, slot).filter(|&x| g.obj(x).zone == Zone::Battlefield)
        };
        match e {
            W4cWant8Effect::RevCounterOnThis => {
                if self.still_same_source(item) {
                    self.run_effect(item, legal, Effect::KindCounterSelf(1));
                }
            }
            W4cWant8Effect::PumpIfArtifactCreature {
                slot,
                power,
                toughness,
            } => {
                let Some(id) = on_battlefield(self, slot) else {
                    return;
                };
                let t = self.types_of(id);
                if t.artifact && t.creature {
                    let zcc = self.obj(id).zcc;
                    self.until_eot.push(Modifier {
                        obj: id,
                        zcc,
                        power,
                        toughness,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W4cWant8Effect::PumpUntilYourNextTurn {
                slot,
                power,
                toughness,
            } => {
                if let Some(id) = on_battlefield(self, slot) {
                    let (zcc, ends) = (self.obj(id).zcc, self.next_turn_of(p));
                    self.next_turn_pt.push((id, zcc, power, toughness, ends));
                }
            }
            W4cWant8Effect::EachSacrificesCreatureThenToken { def } => {
                let queue = self.apnap().collect();
                self.w4c_want8_start(W4cWant8Ask::Sacrifice, item, def, queue);
            }
            W4cWant8Effect::EachOpponentDiscardsTwo => {
                let queue = self.apnap().filter(|&q| q != p).collect();
                self.w4c_want8_start(W4cWant8Ask::Discard, item, 0, queue);
            }
            W4cWant8Effect::TokenBecomesExiledCard => {
                self.w4c_want8_start(W4cWant8Ask::CopyExiled, item, 0, vec![p]);
            }
            W4cWant8Effect::ExileCardFromAGraveyard => {
                self.w4c_want8_start(W4cWant8Ask::ExileFromGraveyard, item, 0, vec![p]);
            }
            W4cWant8Effect::DamagePerMountain { slot } => {
                if let Some(id) = on_battlefield(self, slot) {
                    let mountains = self.permanents(p).filter(|&x| self.has_subtype(x, "Mountain"));
                    let n = mountains.count() as i32;
                    if n > 0 {
                        self.deal_damage(item.source, Target::Object(id), n);
                    }
                }
            }
            W4cWant8Effect::AttachTargetsToThatCreature => {
                let Some(to) = item.extra.filter(|&c| self.obj(c).zcc as i32 == item.amount) else {
                    return; // the creature that attacked or blocked is gone
                };
                for slot in 0..item.targets.len() as u8 {
                    let Some(x) = on_battlefield(self, slot) else {
                        continue;
                    };
                    if self.lpf_can_attach(x, to, p) {
                        let zcc = self.obj(to).zcc;
                        self.obj_mut(x).attached_to = Some((to, zcc));
                    }
                }
            }
            W4cWant8Effect::YourArtifactsBecomeCreatures { power, toughness } => {
                let artifact = |x: &ObjId| self.types_of(*x).artifact;
                let ids: Vec<ObjId> = self.permanents(p).filter(artifact).collect();
                for id in ids {
                    let change = TypeChange {
                        turn: self.turn,
                        base_pt: Some((power, toughness)),
                        artifact: true,
                        creature: true,
                        ..TypeChange::default()
                    };
                    self.add_type_change(id, change);
                }
            }
            W4cWant8Effect::GainsCombatDamageTrigger { trigger } => {
                let src = item.source;
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    let (zcc, turn) = (self.obj(src).zcc, self.turn);
                    self.w4c_want8.gained.retain(|g| g.2 == turn);
                    self.w4c_want8.gained.push((src, zcc, turn, trigger));
                }
            }
        }
    }

    // ---- choices ----

    fn w4c_want8_start(&mut self, ask: W4cWant8Ask, item: &StackItem, token: usize, queue: Vec<PlayerId>) {
        self.w4c_want8.pick = Some(Pick {
            ask,
            source: item.source,
            controller: item.controller,
            token,
            player: item.controller,
            options: Vec::new(),
            left: 0,
            queue,
            chosen: Vec::new(),
        });
        self.w4c_want8_next();
    }

    /// Asks the next player who has a choice, or goes through with what was chosen.
    fn w4c_want8_next(&mut self) {
        while let Some(mut k) = self.w4c_want8.pick.take() {
            if k.queue.is_empty() {
                self.w4c_want8_finish(k);
                return;
            }
            let p = k.queue.remove(0);
            if self.has_left(p) {
                self.w4c_want8.pick = Some(k);
                continue;
            }
            k.player = p;
            k.options = self.w4c_want8_options(k.ask, p);
            k.left = if k.ask == W4cWant8Ask::Discard { 2 } else { 1 };
            let may = k.ask == W4cWant8Ask::CopyExiled;
            if k.options.is_empty() || (!may && k.options.len() <= k.left as usize) {
                let all = std::mem::take(&mut k.options);
                k.chosen.extend(all.into_iter().map(|c| (p, c)));
                self.w4c_want8.pick = Some(k);
                continue;
            }
            self.w4c_want8.pick = Some(k);
            self.w4c_want8_ask();
            return;
        }
    }

    /// The player being asked has left the game: the round goes on with the others.
    pub(super) fn w4c_want8_conceded(&mut self) {
        if self.resolving.is_some() {
            self.w4c_want8_next();
        } else {
            self.w4c_want8.pick = None;
        }
    }

    fn w4c_want8_ask(&mut self) {
        if let Some(k) = &self.w4c_want8.pick {
            let (player, source, why) = (k.player, k.source, LpPbWhy::W4cWant8Pick(k.ask));
            self.ask(player, Decision::LpPbAsk { source, player, why });
        }
    }

    fn w4c_want8_options(&self, ask: W4cWant8Ask, p: PlayerId) -> Vec<ObjId> {
        match ask {
            W4cWant8Ask::Sacrifice => self
                .creatures(p)
                .filter(|&c| !self.cant_be_sacrificed(c))
                .collect(),
            W4cWant8Ask::Discard => self.players[p].hand.clone(),
            W4cWant8Ask::ExileFromGraveyard => self
                .apnap()
                .flat_map(|q| self.players[q].graveyard.iter().copied())
                .filter(|&c| self.lppa_graveyard_exile_ok(c))
                .collect(),
            // Only a card that's still in exile (Kaya's ruling, 2024-02-02), so no token.
            W4cWant8Ask::CopyExiled => {
                let batch = self.resolving.as_ref().map_or(0, |r| r.item.amount);
                let cards = self.w4c_want8.batches.iter().find(|b| b.0 == batch);
                cards
                    .into_iter()
                    .flat_map(|b| b.1.iter())
                    .filter(|c| self.obj(c.0).zone == Zone::Exile && self.obj(c.0).zcc == c.1)
                    .map(|c| c.0)
                    .filter(|&c| !self.is_token(c) && self.def_of(c).types.creature)
                    .collect()
            }
        }
    }

    pub(super) fn w4c_want8_legal(&self) -> Vec<Action> {
        let Some(k) = &self.w4c_want8.pick else {
            return vec![Action::No];
        };
        let taken = |c: &ObjId| k.chosen.iter().any(|x| x.1 == *c);
        // A card may have left the game with its owner while the question was open.
        let there = |c: &ObjId| self.obj(*c).zone != Zone::Left;
        let open = k.options.iter().copied().filter(|c| !taken(c) && there(c));
        let mut v: Vec<Action> = open.map(Action::Pick).collect();
        if v.is_empty() || k.ask == W4cWant8Ask::CopyExiled {
            v.push(Action::No);
        }
        v
    }

    pub(super) fn w4c_want8_decide(&mut self, a: Action) {
        let Some(k) = self.w4c_want8.pick.as_mut() else {
            return;
        };
        k.left -= 1;
        if let Action::Pick(c) = a {
            k.chosen.push((k.player, c));
            if k.left > 0 {
                return self.w4c_want8_ask();
            }
        }
        self.w4c_want8_next();
    }

    /// Everyone has chosen.
    fn w4c_want8_finish(&mut self, mut k: Pick) {
        // What left the game with a player since they chose stays out of it (CR 800.4a).
        k.chosen
            .retain(|&(p, c)| !self.has_left(p) && self.obj(c).zone != Zone::Left);
        match k.ask {
            W4cWant8Ask::Sacrifice => {
                for &(p, c) in &k.chosen {
                    self.move_to(c, Zone::Graveyard);
                    self.sacrificed(c, p);
                }
                if k.chosen.iter().any(|x| x.0 == k.controller) {
                    self.create_token(k.controller, k.token);
                }
            }
            W4cWant8Ask::Discard => {
                let nonland = |c: &ObjId| !self.def_of(*c).types.land;
                let spells: Vec<PlayerId> = k.chosen.iter().filter(|x| nonland(&x.1)).map(|x| x.0).collect();
                let short = self
                    .opponents(k.controller)
                    .filter(|q| spells.iter().filter(|s| *s == q).count() < 2)
                    .count();
                for &(_, c) in &k.chosen {
                    self.move_to(c, Zone::Graveyard);
                }
                if self.has_left(k.controller) {
                    return;
                }
                for _ in 0..short {
                    self.draw(k.controller);
                }
            }
            W4cWant8Ask::ExileFromGraveyard => {
                for &(_, c) in &k.chosen {
                    self.move_to(c, Zone::Exile);
                }
            }
            W4cWant8Ask::CopyExiled => {
                let Some(&(_, card)) = k.chosen.first() else {
                    return;
                };
                let Some((item, legal)) = self.resolving.as_ref().map(|r| (r.item.clone(), r.legal.clone()))
                else {
                    return;
                };
                let Some(token) = Game::slot_object(&item, &legal, 0) else {
                    return;
                };
                // Lane C's copy, of the card as it is in exile (not of what it was a copy of).
                let at = |x: ObjId| Chosen::Object(x, self.obj(x).zcc);
                let targets = vec![at(token), at(card)];
                let copy = W3cCEffect::Become {
                    who: W3cObjs::Slot(0),
                    of: W3cObjs::Slot(1),
                    rider: Some(W3cRider(flying)),
                    until: W3cUntil::EndOfTurn,
                };
                self.w3cc_effect(&StackItem { targets, ..item }, &[true, true], copy);
            }
        }
    }
}
