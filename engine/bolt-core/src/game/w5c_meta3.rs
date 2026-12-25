//! Push 5 core, lane meta3: small filters, conditions and replacements that parked Standard and
//! Modern meta cards need. Nothing here is read by a card that doesn't opt in, so no existing card
//! or game changes; every choice is the player's, through decisions that already exist.
//!
//! - **Target filters** ([`W5cMeta3Only`] in `Filter::w5c_meta3`): "target green or white
//!   creature" (a permanent or spell of either of two colors), "creature or enchantment spell".
//! - **Planeswalker exiled instead of dying** ([`W5cMeta3Effect::ExileIfDiesThisTurn`]): "If that
//!   permanent would die this turn, exile it instead" for a creature or planeswalker (the creature
//!   half is the existing `Effect::ExileIfDiesThisTurn`).
//! - **Discard choice limited to noncreature, nonland cards**
//!   ([`W5cMeta3Effect::ChooseDiscardNoncreatureNonland`], Duress): `Decision::PickDiscard`, its
//!   options cut down while this lane's flag is up.
//! - **Counter unless they pay, exiled** ([`W5cMeta3Effect::CounterUnlessPaysExile`], No More
//!   Lies): `Decision::PayOrCountered`; declined, the spell goes to exile instead of its owner's
//!   graveyard.
//! - **Draw plus one** ([`W5cMeta3Ext::draw_plus_one`], Quantum Riddler): "As long as you have one
//!   or fewer cards in hand, if you would draw one or more cards, you draw that many cards plus one
//!   instead." Draws are made one card at a time, so the replacement applies to the first draw of
//!   an event made while the hand holds one card or fewer (that draw becomes two, after which the
//!   hand holds two or more and the rest of the event is unchanged: the same total).
//! - **Destroy all tapped / untapped creatures** ([`W5cMeta3Effect::DestroyAllCreaturesTapped`]).
//! - **Can't attack or block this turn** ([`W5cMeta3Effect::CantAttackOrBlockThisTurn`]).
//! - **Can block only creatures with flying** ([`W5cMeta3Ext::blocks_only_fliers`]).
//! - **Instant and sorcery spells you control can't be countered**
//!   ([`W5cMeta3Ext::your_instants_sorceries_uncounterable`]).
//! - **Islands don't untap during their controllers' untap steps** ([`W5cMeta3Ext::choke`]).
//! - **Whenever you cast a spell that's [one of several colors]** (`When::W5cMeta3YouCastColors`,
//!   WUBRG bits): one trigger, however many of the colors the spell has.
//! - **Whenever a player casts a spell with mana value N or less**
//!   (`When::W5cMeta3AnyPlayerCastsMvAtMost`, any player, about them) with
//!   [`W5cMeta3Effect::DamageThatPlayer`] (Eidolon of the Great Revel).
//! - **Each opponent sacrifices a creature with flying** (`W4cP3What::W5cCreatureWithFlying`, in
//!   game/w4c_p3.rs).
//! - **Loses all abilities for as long as the source remains on the battlefield**
//!   ([`W5cMeta3Effect::LosesAbilitiesWhileSource`], The Wondrous Wasp), as a resolved effect's loss.
//! - **Scopes**: other creatures of a subtype, anyone's (`Scope::W5cMeta3OtherSubtypeCreatures`,
//!   printed types as `Scope::LpJSubtypeCreatures`, and changeling cards); creature tokens, anyone's
//!   (`Scope::W5cMeta3CreatureTokens`); creatures of the source's chosen type your opponents
//!   control (`Scope::W5cMeta3OpponentsCreaturesOfChosenType`, a changeling card included).
//! - **Choose a creature type** an opponent's creatures have ([`W5cMeta3Ext::choose_any_seen_type`]).
//! - **Look-at picks**: a colorless card (`Pick::W5cMeta3Colorless`).
//!
//! Caps: Quantum Riddler applies to a whole draw instruction before any replacement of a single
//! card's draw (its ruling: "draw two" becomes three, each then doubled by Thought Reflection), as
//! the first check in `Game::draw_now`; its extra draws skip the dredge queue (`Game::draw`, which
//! would replace them again), and inside the draw step they're the draw step's draw to the
//! Archive-style doublers (both skipped). The chosen-type scope counts a changeling card's every
//! creature type even if it has lost its abilities. Plague Engineer may name only a creature type
//! it has seen (its controller's cards, creatures on the battlefield, creature cards in
//! graveyards; opponents' battlefield types first if more than 64), not any existing type. An
//! Adventure half on the stack has its card's colors and mana value (the engine's, from before
//! this lane): Seek the Beast is a green spell to Questing Druid.

use super::*;

/// The lane's text on a card (`LpPbExt::w5c_meta3`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W5cMeta3Ext {
    /// Quantum Riddler: "As long as you have one or fewer cards in hand, if you would draw one or
    /// more cards, you draw that many cards plus one instead."
    pub draw_plus_one: bool,
    /// "This creature can block only creatures with flying."
    pub blocks_only_fliers: bool,
    /// "Instant and sorcery spells you control can't be countered."
    pub your_instants_sorceries_uncounterable: bool,
    /// Choke: "Islands don't untap during their controllers' untap steps."
    pub choke: bool,
    /// "As this creature enters, choose a creature type" naming an opponent's type (Plague
    /// Engineer): the choices also hold every creature type among creatures on the battlefield
    /// and creature cards in graveyards (`Game::creature_types_known_to` has only its controller's).
    pub choose_any_seen_type: bool,
}

impl W5cMeta3Ext {
    fn any(&self) -> bool {
        self.draw_plus_one
            || self.blocks_only_fliers
            || self.your_instants_sorceries_uncounterable
            || self.choke
            || self.choose_any_seen_type
    }
}

/// One more target restriction (`Filter::w5c_meta3`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W5cMeta3Only {
    #[default]
    Any,
    /// A permanent or spell of at least one of these colors (WUBRG bits): "green or white".
    Colors(u8),
    /// A creature or enchantment spell (with `Filter::spells`).
    CreatureOrEnchantmentSpell,
}

/// The lane's effects ([`Effect::LaneW5cMeta3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMeta3Effect {
    /// "If that permanent would die this turn, exile it instead" for the creature or planeswalker
    /// in `slot`.
    ExileIfDiesThisTurn(u8),
    /// "Target opponent reveals their hand. You choose a noncreature, nonland card from it. That
    /// player discards that card." (the player in `slot`).
    ChooseDiscardNoncreatureNonland(u8),
    /// "Counter target spell unless its controller pays {n}. If that spell is countered this way,
    /// exile it instead of putting it into its owner's graveyard."
    CounterUnlessPaysExile { slot: u8, n: u8 },
    /// "Destroy all tapped creatures." (true) / "Destroy all untapped creatures." (false)
    DestroyAllCreaturesTapped(bool),
    /// "Target creature can't attack or block this turn."
    CantAttackOrBlockThisTurn(u8),
    /// "This creature deals `n` damage to that player" (the player the trigger is about).
    DamageThatPlayer(i32),
    /// "It loses all abilities for as long as [this permanent] remains on the battlefield" for the
    /// permanent in `slot`.
    LosesAbilitiesWhileSource(u8),
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cMeta3State {
    /// A card with `W5cMeta3Ext` text is in the game.
    pub on: bool,
    /// The `Decision::PickDiscard` being asked is Duress's (noncreature, nonland cards only).
    pub discard_noncreature: bool,
    /// The `Decision::PayOrCountered` being asked is No More Lies' (exiled if countered).
    pub exile_if_countered: Option<ObjId>,
    /// Quantum Riddler's replacement is being applied (its extra draws aren't replaced again).
    riddling: bool,
    /// Permanents exiled instead of dying this turn: (permanent, zone-change count, turn).
    pub exile_if_dies: Vec<(ObjId, u32, u32)>,
    /// "It loses all abilities for as long as [the source] remains on the battlefield": (permanent,
    /// its zone-change count, source, the source's zone-change count).
    pub lose_while: Vec<(ObjId, u32, ObjId, u32)>,
}

impl Game {
    pub(super) fn w5cm3_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5cm3.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_meta3.any()
                || f.triggers
                    .iter()
                    .any(|t| matches!(t.when, When::W5cMeta3AnyPlayerCastsMvAtMost(_)))
        });
    }

    /// `p` cast a spell with mana value `mv`: "Whenever a player casts a spell with mana value N or
    /// less" triggers of every permanent, about `p` ("that player").
    pub(super) fn w5cm3_spell_cast(&mut self, p: PlayerId, mv: u32) {
        let mut hits = Vec::new();
        for &id in &self.battlefield {
            if self.lost_abilities(id) {
                continue;
            }
            for (n, t) in self.def_of(id).triggers.iter().enumerate() {
                if matches!(t.when, When::W5cMeta3AnyPlayerCastsMvAtMost(k) if mv <= k) {
                    hits.push((id, n));
                }
            }
        }
        for (id, n) in hits {
            let controller = self.obj(id).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                about: Some(p),
                ..Game::casting(id, controller)
            });
        }
    }

    /// Permanents with the lane's text `f`, abilities intact, controlled by `p` (None: anyone).
    fn w5cm3_sources(&self, p: Option<PlayerId>, f: fn(&W5cMeta3Ext) -> bool) -> usize {
        self.battlefield
            .iter()
            .filter(|&&x| p.is_none_or(|p| self.obj(x).controller == p))
            .filter(|&&x| f(&self.def_of(x).lp_pb.w5c_meta3) && !self.lost_abilities(x))
            .count()
    }

    /// `Filter::w5c_meta3`: whether `id` passes it (checked with the filter's other restrictions).
    pub(super) fn w5cm3_target_ok(&self, only: W5cMeta3Only, id: ObjId) -> bool {
        match only {
            W5cMeta3Only::Any => true,
            W5cMeta3Only::Colors(mask) => {
                let c = self.colors_of(id);
                (0..5).any(|k| mask >> k & 1 == 1 && c[k])
            }
            W5cMeta3Only::CreatureOrEnchantmentSpell => {
                let t = self.types_of(id);
                self.obj(id).zone == Zone::Stack && (t.creature || t.enchantment)
            }
        }
    }

    /// `Decision::PickDiscard`'s options: Duress's take noncreature, nonland cards only.
    pub(super) fn w5cm3_discard_ok(&self, c: ObjId) -> bool {
        !self.w5cm3.discard_noncreature || !self.types_of(c).creature
    }

    /// Duress's card is picked: that player discards it.
    pub(super) fn w5cm3_discarded(&mut self, c: ObjId) {
        self.w5cm3.discard_noncreature = false;
        self.move_to(c, Zone::Graveyard);
    }

    /// No More Lies' `Decision::PayOrCountered` answered: paid, or countered and exiled.
    pub(super) fn w5cm3_pay_or_countered(
        &mut self,
        p: PlayerId,
        cost: &ManaCost,
        against: ObjId,
        paid: bool,
    ) {
        self.w5cm3.exile_if_countered = None;
        if paid {
            self.pay_mana(p, cost, None);
            return;
        }
        // As `counter_from`, the countered spell going to exile (CR 701.6a, 614.1a).
        if self.grpc.on && self.grpc11_nothing_countered() {
            return; // Spider-Punk (game/gr_pc11.rs)
        }
        let Some(pos) = self.items.iter().rposition(|i| i.source == against) else {
            return;
        };
        if self.items[pos].kind == StackKind::Spell && self.uncounterable(against) {
            return;
        }
        let countered = self.items.remove(pos);
        if countered.kind == StackKind::Spell {
            self.move_to(against, Zone::Exile);
            if !self.lppa.watch.is_empty() {
                // Baral (game/lp_pa.rs): the counterspell resolving now.
                if let Some(k) = self.resolving.as_ref().map(|r| r.item.controller) {
                    self.lppa_countered(k);
                }
            }
        }
        self.events.push(Event::Fizzled { source: against });
    }

    /// Quantum Riddler: replaces `p`'s draw with 1 + (one per Riddler) draws when their hand holds
    /// one card or fewer. True if it did (the draw is done).
    pub(super) fn w5cm3_draw(&mut self, p: PlayerId) -> bool {
        if self.w5cm3.riddling || self.players[p].hand.len() > 1 {
            return false;
        }
        let n = self.w5cm3_sources(Some(p), |e| e.draw_plus_one);
        if n == 0 {
            return false;
        }
        self.w5cm3.riddling = true;
        for _ in 0..=n {
            self.draw_now(p);
        }
        self.w5cm3.riddling = false;
        true
    }

    /// "This creature can block only creatures with flying."
    pub(super) fn w5cm3_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        self.def_of(blocker).lp_pb.w5c_meta3.blocks_only_fliers
            && !self.lost_abilities(blocker)
            && !self.keywords(attacker).has(Keywords::FLYING)
    }

    /// "Instant and sorcery spells you control can't be countered."
    pub(super) fn w5cm3_uncounterable(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        if o.zone != Zone::Stack {
            return false;
        }
        let t = self.types_of(id);
        (t.instant || t.sorcery)
            && self.w5cm3_sources(Some(o.controller), |e| e.your_instants_sorceries_uncounterable) > 0
    }

    /// Choke: an Island doesn't untap during its controller's untap step.
    pub(super) fn w5cm3_choked(&self, id: ObjId) -> bool {
        self.obj(id).tapped && self.has_subtype(id, "Island") && self.w5cm3_sources(None, |e| e.choke) > 0
    }

    /// A permanent marked by [`W5cMeta3Effect::ExileIfDiesThisTurn`], dying now: exiled instead.
    pub(super) fn w5cm3_exiled_instead(&self, id: ObjId) -> bool {
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        self.w5cm3.exile_if_dies.contains(&(id, zcc, turn))
    }

    /// The Wondrous Wasp's loss: `id` is on the battlefield as the object marked, and so is its
    /// source.
    pub(super) fn w5cm3_loses(&self, id: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.w5cm3.lose_while.iter().any(|&(x, xz, s, sz)| {
            x == id && xz == zcc && {
                let so = self.obj(s);
                so.zone == Zone::Battlefield && so.zcc == sz
            }
        })
    }

    /// `When::W5cMeta3YouCastColors`: a spell of `colors` hits a trigger wanting any of `mask`.
    pub(super) fn w5cm3_cast_colors_hit(mask: u8, colors: &[bool; 5]) -> bool {
        (0..5).any(|k| mask >> k & 1 == 1 && colors[k])
    }

    /// The creature-type check of `Scope::W5cMeta3OpponentsCreaturesOfChosenType`.
    pub(super) fn w5cm3_of_chosen_type(&self, src: ObjId, id: ObjId) -> bool {
        let Some(t) = self.obj(src).chosen_type.as_deref() else {
            return false;
        };
        self.has_base_subtype(id, t) || self.def_of(id).changeling || self.obj(id).copy_changeling
    }

    /// Plague Engineer's creature-type choices: opponents' battlefield creature types first, then
    /// `options` (its controller's), then creature types in graveyards and the rest of the
    /// battlefield (public); at most 64, sorted.
    pub(super) fn w5cm3_more_types(&self, source: ObjId, options: Vec<String>) -> Vec<String> {
        if !self.def_of(source).lp_pb.w5c_meta3.choose_any_seen_type {
            return options;
        }
        let me = self.obj(source).controller;
        let creatures = |z: Zone, theirs: bool| {
            (0..self.objects.len() as u32).map(ObjId).filter(move |&x| {
                let o = self.obj(x);
                o.zone == z && self.types_of(x).creature && (!theirs || o.controller != me)
            })
        };
        let mut all: Vec<String> = Vec::new();
        let ordered = creatures(Zone::Battlefield, true)
            .flat_map(|x| self.def_of(x).subtypes.iter().cloned())
            .chain(options)
            .chain(
                creatures(Zone::Graveyard, false)
                    .chain(creatures(Zone::Battlefield, false))
                    .flat_map(|x| self.def_of(x).subtypes.iter().cloned()),
            );
        for t in ordered {
            if !all.contains(&t) {
                all.push(t);
            }
        }
        all.truncate(64);
        all.sort();
        all
    }

    pub(super) fn w5cm3_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cMeta3Effect) {
        match e {
            W5cMeta3Effect::ExileIfDiesThisTurn(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let (zcc, turn) = (self.obj(id).zcc, self.turn);
                    self.w5cm3.exile_if_dies.retain(|e| e.2 == turn);
                    self.w5cm3.exile_if_dies.push((id, zcc, turn));
                }
            }
            W5cMeta3Effect::ChooseDiscardNoncreatureNonland(slot) => {
                let Some(victim) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                let any = self.players[victim].hand.iter().any(|&c| {
                    let t = self.types_of(c);
                    !t.land && !t.creature
                });
                if any {
                    self.w5cm3.discard_noncreature = true;
                    self.ask(item.controller, Decision::PickDiscard { victim });
                }
            }
            W5cMeta3Effect::CounterUnlessPaysExile { slot, n } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let Some(payer) = self
                    .items
                    .iter()
                    .rev()
                    .find(|i| i.kind == StackKind::Spell && i.source == id)
                    .map(|i| i.controller)
                else {
                    return;
                };
                if self.uncounterable(id) {
                    return;
                }
                let cost = ManaCost {
                    generic: n,
                    ..ManaCost::default()
                };
                self.w5cm3.exile_if_countered = Some(id);
                self.ask(payer, Decision::PayOrCountered { cost, against: id });
            }
            W5cMeta3Effect::DestroyAllCreaturesTapped(tapped) => {
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature && self.obj(x).tapped == tapped)
                    .collect();
                for x in doomed {
                    self.destroy(x);
                }
            }
            W5cMeta3Effect::LosesAbilitiesWhileSource(slot) => {
                let src = item.source;
                // Gone already: the duration has ended before it began (CR 611.2b).
                let (szcc, here) = (self.obj(src).zcc, self.obj(src).zone == Zone::Battlefield);
                if let (Some(id), true) = (Game::slot_object(item, legal, slot), here) {
                    let zcc = self.obj(id).zcc;
                    let live: Vec<(ObjId, u32, ObjId, u32)> = self
                        .w5cm3
                        .lose_while
                        .iter()
                        .copied()
                        .filter(|&(_, _, s, sz)| {
                            let so = self.obj(s);
                            so.zone == Zone::Battlefield && so.zcc == sz
                        })
                        .collect();
                    self.w5cm3.lose_while = live;
                    self.w5cm3.lose_while.push((id, zcc, src, szcc));
                }
            }
            W5cMeta3Effect::DamageThatPlayer(n) => {
                if let Some(q) = item.about.filter(|&q| !self.players[q].lost) {
                    self.deal_damage(item.source, Target::Player(q), n);
                }
            }
            W5cMeta3Effect::CantAttackOrBlockThisTurn(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let (zcc, until) = (self.obj(id).zcc, self.turn + 1);
                    self.cant_attack_until.push((id, zcc, until));
                    self.lppd.cant_block.push((id, zcc, until));
                }
            }
        }
    }
}
