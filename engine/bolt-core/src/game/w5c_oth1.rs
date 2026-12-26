//! Push 5 core, lane oth1: triggers, blocking and attack rules, activation conditions and a few
//! effects that parked cards asked for. Nothing here is read by a card that doesn't opt in, so no
//! existing card or game changes: every hook in shared code sits behind [`W5cOth1State::on`], which
//! only a card with one of this lane's pieces turns on (`Game::w5co1_note_def`). Every choice is the
//! player's, through decisions that already exist.
//!
//! - **Triggers** ([`When::LaneW5cOth1`] with a [`W5cOth1When`]):
//!   - "Whenever this creature or another nontoken [subtype] you control dies" (as it last existed;
//!     the source's own death included), "whenever one or more artifact creatures you control die
//!     (once each turn)", "whenever one or more other creatures die" (every batch, anyone's);
//!   - "whenever an opponent becomes the monarch, if you were the monarch as the turn began" (the
//!     new monarch is `StackItem::about`, `Who::ThatPlayer`);
//!   - "whenever another creature you control with power N or less enters" (its power as it
//!     enters, after its enters-with counters; slot 0 is the creature when the first filter is
//!     `triggering`); "whenever another [subtype] and/or artifact you control enters" (once for a
//!     permanent that is both);
//!   - attacks: "whenever equipped creature and at least one other creature attack", "whenever a
//!     creature you control with [keyword] attacks" (once for each), "whenever this creature attacks
//!     while saddled";
//!   - "whenever a creature you control explores", "whenever an opponent casts a [color] or
//!     [color] spell", "whenever you cast your first enchantment spell each turn", "whenever this
//!     creature deals damage to a player" (you included), "whenever one or more opponents are dealt
//!     noncombat damage" (batched), "whenever a player loses the game" (once for each),
//!     "whenever you activate a loyalty ability", and "whenever this creature becomes tapped" that
//!     triggers only once each turn.
//! - **Blocking and attacking** ([`W5cOth1Ext`]): "can't be blocked by creatures the monarch
//!   controls", "can't be blocked by tokens", "each creature you control with power N or greater
//!   can't be blocked by more than one creature" (checked blocker by blocker as Hungering Hydra's),
//!   "creatures can't attack you" (no creature can attack that player; their planeswalkers still
//!   can be), and "as long as you've cast a noncreature spell this turn, this creature can attack as
//!   though it didn't have defender".
//! - **Conditions** ([`Condition::W5cOth1`] with a [`W5cOth1If`]), intervening "if"s and
//!   "activate only if"s: another creature entered under your control this turn; you descended
//!   this turn (a permanent card was put into your graveyard from anywhere); the source's abilities
//!   were activated fewer than N times this turn ("activate no more than twice each turn"); an
//!   opponent was dealt combat damage by a legendary creature this turn.
//! - **Mill** ([`W5cOth1Ext::opponents_mill_plus`]): "If an opponent would mill one or more cards,
//!   they mill that many cards plus N instead", applied after Bruvac's doubling (the milled player
//!   orders replacements, CR 616.1, and this order mills the fewest).
//! - **Effects** ([`Effect::LaneW5cOth1`] with a [`W5cOth1Effect`]): "its owner shuffles it into
//!   their library"; "each player loses N life; put a +1/+1 counter on this creature for each 1
//!   life lost this way"; "you have no maximum hand size until your next turn" (the existing
//!   `Game::no_max_hand_turn`: cleanup only checks the active player, so of the turns before your
//!   next one only this turn's cleanup is yours, an extra turn of yours included as your next turn).
//!
//! Caps: a creature's types and "artifact" as it died are its card's (the engine's dies
//! convention, `Game::types_of` after the move; an artifact that left as one counts through
//! `Object::left_as_artifact`). A creature with a "whenever one or more other creatures die"
//! trigger that dies in the same event as others sees only the deaths processed before its own.
//! Likewise a "whenever this creature or another nontoken [subtype] you control dies" creature
//! (Locthwain Lancer) that dies at the same time as other such creatures triggers for those that
//! the engine moved before it, not all of them as CR 603.10a's look-back would.

use super::*;

/// The lane's triggers ([`When::LaneW5cOth1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cOth1When {
    /// "Whenever this creature or another nontoken [subtype] you control dies" (the source counts
    /// when it's a nontoken creature with the subtype).
    NontokenSubtypeYouControlDies(&'static str),
    /// "Whenever one or more artifact creatures you control die, ... This ability triggers only once
    /// each turn."
    ArtifactCreaturesYouControlDieOnceEachTurn,
    /// "Whenever one or more other creatures die" (anyone's; once for each event).
    OtherCreaturesDie,
    /// "Whenever an opponent becomes the monarch, if you were the monarch as the turn began" (the
    /// new monarch in `StackItem::about`).
    OpponentBecomesMonarchIfYouWere,
    /// "Whenever another creature you control with power N or less enters".
    AnotherCreatureYouControlEntersWithPowerAtMost(i32),
    /// "Whenever another [subtype] and/or artifact you control enters".
    AnotherSubtypeOrArtifactYouControlEnters(&'static str),
    /// "Whenever equipped creature and at least one other creature attack" (an Equipment's).
    EquippedAndAnotherAttack,
    /// "Whenever a creature you control with [keyword] attacks" (the attacker in `extra`, and slot 0
    /// when the first filter is `triggering`).
    CreatureYouControlWithKeywordAttacks(Keywords),
    /// "Whenever this creature attacks while saddled".
    AttacksWhileSaddled,
    /// "Whenever a creature you control explores".
    CreatureYouControlExplores,
    /// "Whenever an opponent casts a spell" of any of these colors (bit k: `Color` k).
    OpponentCastsColors(u8),
    /// "Whenever you cast your first enchantment spell each turn".
    YouCastFirstEnchantmentEachTurn,
    /// "Whenever this creature deals damage to a player" (any player, you included).
    DealsDamageToPlayer,
    /// "Whenever one or more opponents are dealt noncombat damage" (once for each event).
    OpponentsDealtNoncombatDamage,
    /// "Whenever a player loses the game" (once for each player).
    PlayerLosesGame,
    /// "Whenever you activate a loyalty ability".
    YouActivateLoyalty,
    /// "Whenever this creature becomes tapped, ... This ability triggers only once each turn."
    BecomesTappedOnceEachTurn,
}

/// The lane's conditions ([`Condition::W5cOth1`]), about the ability's controller ("you") and its
/// source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cOth1If {
    /// "if another creature entered the battlefield under your control this turn".
    AnotherCreatureEnteredUnderYouThisTurn,
    /// "if you descended this turn" (a permanent card was put into your graveyard from anywhere).
    YouDescendedThisTurn,
    /// The source's activated abilities were activated fewer than this many times this turn
    /// ("Activate no more than twice each turn": 2).
    SourceActivatedFewerThan(u8),
    /// "if an opponent was dealt combat damage by a legendary creature this turn".
    OpponentDealtCombatDamageByLegendaryThisTurn,
}

/// The lane's text on a card (`LpPbExt::w5c_oth1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cOth1Ext {
    /// "This creature can't be blocked by creatures the monarch controls."
    pub unblockable_by_monarch: bool,
    /// "This creature can't be blocked by tokens."
    pub unblockable_by_tokens: bool,
    /// "Each creature you control with power N or greater can't be blocked by more than one
    /// creature." (N; 0: none)
    pub yours_power_at_least_max_one_blocker: i32,
    /// "Creatures can't attack you."
    pub creatures_cant_attack_you: bool,
    /// "As long as you've cast a noncreature spell this turn, this creature can attack as though it
    /// didn't have defender."
    pub attacks_despite_defender_if_cast_noncreature: bool,
    /// "If an opponent would mill one or more cards, they mill that many cards plus N instead."
    pub opponents_mill_plus: u8,
}

impl W5cOth1Ext {
    fn any(&self) -> bool {
        *self != W5cOth1Ext::default()
    }
}

/// The lane's effects ([`Effect::LaneW5cOth1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cOth1Effect {
    /// "Its owner shuffles it into their library." (the permanent in the slot)
    OwnerShufflesSlotIntoLibrary(u8),
    /// "Each player loses N life. Put a +1/+1 counter on this creature for each 1 life lost this
    /// way."
    EachPlayerLosesCountersPerLoss(i32),
    /// "You have no maximum hand size until your next turn."
    NoMaxHandSizeUntilYourNextTurn,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cOth1State {
    /// Some card in the game has one of this lane's pieces (never cleared).
    pub on: bool,
    /// The monarch as this turn began.
    monarch_at_start: Option<PlayerId>,
    /// The turn (plus 1) each player last descended (0: never).
    descended: Seats<u32>,
    /// Enchantment spells each player cast this turn: (turn, count).
    enchantments_cast: Seats<(u32, u32)>,
    /// Activations this turn: (source, its zcc, turn, count).
    activations: Vec<(ObjId, u32, u32, u8)>,
    /// The turn (plus 1) each player was last dealt combat damage by a legendary creature.
    legend_combat_hit: Seats<u32>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5co1_note_def(&mut self, def: usize) {
        fn mine(c: &Option<Condition>) -> bool {
            matches!(c, Some(Condition::W5cOth1(_)))
        }
        let d = &self.defs[def];
        self.w5co1.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_oth1.any()
                || f.triggers
                    .iter()
                    .any(|t| matches!(t.when, When::LaneW5cOth1(_)) || mine(&t.ability.condition))
                || f.activated.iter().any(|a| mine(&a.lpa_only_if))
        });
    }

    /// The lane's text on `id`, if it still has its abilities.
    fn w5co1_ext(&self, id: ObjId) -> Option<W5cOth1Ext> {
        let e = self.def_of(id).lp_pb.w5c_oth1;
        (e.any() && !self.lost_abilities(id)).then_some(e)
    }

    /// The indexes of `id`'s triggers that `hit` accepts (none if it lost its abilities).
    fn w5co1_hits(&self, id: ObjId, hit: impl Fn(W5cOth1When) -> bool) -> Vec<usize> {
        if self.lost_abilities(id) {
            return Vec::new();
        }
        self.def_of(id)
            .triggers
            .iter()
            .enumerate()
            .filter(|(_, t)| matches!(t.when, When::LaneW5cOth1(w) if hit(w)))
            .map(|(n, _)| n)
            .collect()
    }

    /// Puts trigger `n` of `src` (controlled by `p`) into the waiting list, with `extra` and, for
    /// an ability whose first filter is `triggering`, that object in slot 0.
    fn w5co1_push(&mut self, src: ObjId, p: PlayerId, n: usize, extra: Option<ObjId>) {
        let before = self.triggered.len();
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            extra,
            ..Game::casting(src, p)
        });
        if let Some(x) = extra {
            self.fill_triggering(before, x);
        }
    }

    /// Whether trigger `n` of `src` (controlled by `p`) is still waiting to go on the stack.
    fn w5co1_waiting(&self, src: ObjId, p: PlayerId, n: usize) -> bool {
        self.triggered
            .iter()
            .any(|t| t.source == src && t.kind == StackKind::Trigger(n) && t.controller == p)
    }

    /// A new turn begins (`Game::begin_next_turn`).
    pub(super) fn w5co1_turn_began(&mut self) {
        self.w5co1.monarch_at_start = self.monarch.map(|m| m.0);
    }

    /// `id` moved from `from` to `to` (`Game::zone_triggers`); `last` controlled it.
    pub(super) fn w5co1_moved(&mut self, id: ObjId, from: Zone, to: Zone, last: PlayerId) {
        if to == Zone::Graveyard
            && from != Zone::Graveyard
            && !self.is_token(id)
            && self.def_of(id).types.is_permanent()
        {
            let owner = self.obj(id).owner;
            self.w5co1.descended[owner] = self.turn + 1; // descend (CR 700.11)
        }
        if from == Zone::Battlefield && to == Zone::Graveyard && self.types_of(id).creature {
            self.w5co1_died(id, last);
        }
        if to == Zone::Battlefield && from != Zone::Battlefield {
            self.w5co1_entered(id);
        }
    }

    /// Creature `id` died under `last`'s control.
    fn w5co1_died(&mut self, id: ObjId, last: PlayerId) {
        let token = self.is_token(id);
        let artifact = self.types_of(id).artifact || self.obj(id).left_as_artifact;
        let last_subs = self.obj(id).last_subtypes.clone();
        let had = |g: &Game, s: &str| {
            g.def_of(id).subtypes.iter().any(|x| x == s) || last_subs.contains(&s) || g.def_of(id).changeling
        };
        // "this creature or another nontoken [subtype] you control": the dying one's own first.
        let mut watchers: Vec<ObjId> = vec![id];
        watchers.extend(self.permanents(last));
        for x in watchers {
            if x == id && self.lpc_dressed_down(id) {
                continue;
            }
            let hits = if x == id {
                // Its own death: as it last existed (it's in the graveyard now).
                self.def_of(id)
                    .triggers
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| {
                        matches!(
                            t.when,
                            When::LaneW5cOth1(W5cOth1When::NontokenSubtypeYouControlDies(_))
                        )
                    })
                    .map(|(n, _)| n)
                    .collect()
            } else {
                self.w5co1_hits(x, |w| matches!(w, W5cOth1When::NontokenSubtypeYouControlDies(_)))
            };
            for n in hits {
                let When::LaneW5cOth1(W5cOth1When::NontokenSubtypeYouControlDies(sub)) =
                    self.def_of(x).triggers[n].when
                else {
                    continue;
                };
                if !token && had(self, sub) {
                    self.w5co1_push(x, last, n, None);
                }
            }
        }
        if artifact {
            for x in self.permanents(last).collect::<Vec<_>>() {
                for n in self.w5co1_hits(x, |w| {
                    w == W5cOth1When::ArtifactCreaturesYouControlDieOnceEachTurn
                }) {
                    if !self.w5co1_waiting(x, last, n) && self.first_trigger_this_turn(x, n) {
                        self.w5co1_push(x, last, n, None);
                    }
                }
            }
        }
        for q in self.seats().collect::<Vec<_>>() {
            for x in self.permanents(q).collect::<Vec<_>>() {
                for n in self.w5co1_hits(x, |w| w == W5cOth1When::OtherCreaturesDie) {
                    self.batch_trigger(x, n, q);
                }
            }
        }
    }

    /// `id` entered the battlefield.
    fn w5co1_entered(&mut self, id: ObjId) {
        let p = self.obj(id).controller;
        let artifact = self.types_of(id).artifact;
        for x in self.permanents(p).filter(|&x| x != id).collect::<Vec<_>>() {
            let hits = self.w5co1_hits(x, |w| {
                matches!(w, W5cOth1When::AnotherSubtypeOrArtifactYouControlEnters(_))
            });
            for n in hits {
                let When::LaneW5cOth1(W5cOth1When::AnotherSubtypeOrArtifactYouControlEnters(sub)) =
                    self.def_of(x).triggers[n].when
                else {
                    continue;
                };
                if artifact || self.has_subtype(id, sub) {
                    self.w5co1_push(x, p, n, Some(id));
                }
            }
        }
    }

    /// The creature-enters loop's arm (`When::LaneW5cOth1` there): whether `any`'s trigger `w` fires
    /// for creature `id` entering with `power`.
    pub(super) fn w5co1_enters_hit(&self, w: W5cOth1When, any: ObjId, id: ObjId, power: i32) -> bool {
        match w {
            W5cOth1When::AnotherCreatureYouControlEntersWithPowerAtMost(n) => {
                any != id && power <= n && !self.lost_abilities(any)
            }
            _ => false,
        }
    }

    /// Attackers were declared (`Action::FinishAttacks`).
    pub(super) fn w5co1_attacks_declared(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        if attackers.is_empty() {
            return;
        }
        let p = self.active;
        // "Whenever equipped creature and at least one other creature attack."
        if attackers.len() >= 2 {
            for &a in &attackers {
                let zcc = self.obj(a).zcc;
                let gear: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.obj(x).attached_to == Some((a, zcc)))
                    .collect();
                for x in gear {
                    let q = self.obj(x).controller;
                    for n in self.w5co1_hits(x, |w| w == W5cOth1When::EquippedAndAnotherAttack) {
                        self.w5co1_push(x, q, n, Some(a));
                    }
                }
            }
        }
        // "Whenever a creature you control with [keyword] attacks."
        for x in self.permanents(p).collect::<Vec<_>>() {
            let hits = self.w5co1_hits(x, |w| {
                matches!(w, W5cOth1When::CreatureYouControlWithKeywordAttacks(_))
            });
            for n in hits {
                let When::LaneW5cOth1(W5cOth1When::CreatureYouControlWithKeywordAttacks(k)) =
                    self.def_of(x).triggers[n].when
                else {
                    continue;
                };
                for &a in &attackers {
                    if self.obj(a).controller == p && self.keywords(a).has(k) {
                        self.w5co1_push(x, p, n, Some(a));
                    }
                }
            }
        }
        // "Whenever this creature attacks while saddled."
        let turn = self.turn;
        for &a in &attackers {
            let zcc = self.obj(a).zcc;
            let saddled = self.saddled.iter().any(|e| e.0 == a && e.1 == zcc && e.4 == turn);
            if !saddled {
                continue;
            }
            let q = self.obj(a).controller;
            for n in self.w5co1_hits(a, |w| w == W5cOth1When::AttacksWhileSaddled) {
                self.w5co1_push(a, q, n, Some(a));
            }
        }
    }

    /// Creature `id` explored under `p`'s control.
    pub(super) fn w5co1_explored(&mut self, id: ObjId, p: PlayerId) {
        for x in self.permanents(p).collect::<Vec<_>>() {
            for n in self.w5co1_hits(x, |w| w == W5cOth1When::CreatureYouControlExplores) {
                self.w5co1_push(x, p, n, Some(id));
            }
        }
    }

    /// `p` cast `card` (its types as cast: `enchantment`).
    pub(super) fn w5co1_cast(&mut self, p: PlayerId, card: ObjId, enchantment: bool) {
        let colors = self.colors_of(card);
        let mask = (0..5).filter(|&k| colors[k]).fold(0u8, |m, k| m | (1 << k));
        for q in self.opponents(p).collect::<Vec<_>>() {
            for x in self.permanents(q).collect::<Vec<_>>() {
                let hits = self.w5co1_hits(
                    x,
                    |w| matches!(w, W5cOth1When::OpponentCastsColors(c) if c & mask != 0),
                );
                for n in hits {
                    let before = self.triggered.len();
                    self.w5co1_push(x, q, n, Some(card));
                    self.triggered[before].about = Some(p);
                }
            }
        }
        if enchantment {
            let turn = self.turn;
            let e = &mut self.w5co1.enchantments_cast[p];
            *e = (turn, if e.0 == turn { e.1 + 1 } else { 1 });
            if e.1 == 1 {
                for x in self.permanents(p).collect::<Vec<_>>() {
                    for n in self.w5co1_hits(x, |w| w == W5cOth1When::YouCastFirstEnchantmentEachTurn) {
                        self.w5co1_push(x, p, n, Some(card));
                    }
                }
            }
        }
    }

    /// `source` dealt `amount` (more than 0) damage to player `p`.
    pub(super) fn w5co1_player_dealt(&mut self, source: ObjId, p: PlayerId, amount: i32) {
        if amount <= 0 {
            return;
        }
        if self.in_combat_damage && self.types_of(source).creature && self.types_of(source).legendary {
            self.w5co1.legend_combat_hit[p] = self.turn + 1;
        }
        let controller = self.obj(source).controller;
        if self.obj(source).zone == Zone::Battlefield {
            for n in self.w5co1_hits(source, |w| w == W5cOth1When::DealsDamageToPlayer) {
                let before = self.triggered.len();
                self.w5co1_push(source, controller, n, None);
                self.triggered[before].about = Some(p);
            }
        }
        if !self.in_combat_damage {
            for q in self.opponents(p).collect::<Vec<_>>() {
                for x in self.permanents(q).collect::<Vec<_>>() {
                    for n in self.w5co1_hits(x, |w| w == W5cOth1When::OpponentsDealtNoncombatDamage) {
                        self.batch_trigger(x, n, q);
                    }
                }
            }
        }
    }

    /// These players just left the game, having lost (`Game::leave_game`, more than one player
    /// still in it).
    pub(super) fn w5co1_players_lost(&mut self, who: &[PlayerId]) {
        for q in self.seats().collect::<Vec<_>>() {
            for x in self.permanents(q).collect::<Vec<_>>() {
                for n in self.w5co1_hits(x, |w| w == W5cOth1When::PlayerLosesGame) {
                    for &l in who {
                        let before = self.triggered.len();
                        self.w5co1_push(x, q, n, None);
                        self.triggered[before].about = Some(l);
                    }
                }
            }
        }
    }

    /// `p` activated a loyalty ability (`Game::pay_loyalty`).
    pub(super) fn w5co1_loyalty_activated(&mut self, p: PlayerId) {
        for x in self.permanents(p).collect::<Vec<_>>() {
            for n in self.w5co1_hits(x, |w| w == W5cOth1When::YouActivateLoyalty) {
                self.w5co1_push(x, p, n, None);
            }
        }
    }

    /// `id` became tapped (`Game::become_tapped`).
    pub(super) fn w5co1_tapped(&mut self, id: ObjId) {
        let p = self.obj(id).controller;
        for n in self.w5co1_hits(id, |w| w == W5cOth1When::BecomesTappedOnceEachTurn) {
            if self.first_trigger_this_turn(id, n) {
                self.w5co1_push(id, p, n, None);
            }
        }
    }

    /// The monarch was `old` and may have changed.
    pub(super) fn w5co1_monarch_moved(&mut self, old: Option<(PlayerId, ObjId)>) {
        let (Some((q, _)), old) = (self.monarch, old.map(|m| m.0)) else {
            return;
        };
        if old == Some(q) {
            return;
        }
        for p in self.opponents(q).collect::<Vec<_>>() {
            if self.w5co1.monarch_at_start != Some(p) {
                continue;
            }
            for x in self.permanents(p).collect::<Vec<_>>() {
                for n in self.w5co1_hits(x, |w| w == W5cOth1When::OpponentBecomesMonarchIfYouWere) {
                    let before = self.triggered.len();
                    self.w5co1_push(x, p, n, None);
                    self.triggered[before].about = Some(q);
                }
            }
        }
    }

    /// `id`'s ability is being activated (`Game::pay_activation`).
    pub(super) fn w5co1_activated(&mut self, id: ObjId) {
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        self.w5co1.activations.retain(|e| e.2 == turn);
        match self
            .w5co1
            .activations
            .iter_mut()
            .find(|e| e.0 == id && e.1 == zcc)
        {
            Some(e) => e.3 = e.3.saturating_add(1),
            None => self.w5co1.activations.push((id, zcc, turn, 1)),
        }
    }

    /// The lane's [`W5cOth1If`] for player `p` and the ability's source.
    pub(super) fn w5co1_condition(&self, c: W5cOth1If, p: PlayerId, source: ObjId) -> bool {
        let turn = self.turn;
        match c {
            W5cOth1If::AnotherCreatureEnteredUnderYouThisTurn => {
                let mine = |e: &&(PlayerId, ObjId, u32)| e.0 == p && e.2 == turn;
                let n = self.creature_entries.iter().filter(mine).count();
                // The source's own entry (this object, under you, this turn) isn't another.
                let own = self.obj(source).entered_turn == turn
                    && self.obj(source).zone == Zone::Battlefield
                    && self.creature_entries.iter().filter(mine).any(|e| e.1 == source);
                n > usize::from(own)
            }
            W5cOth1If::YouDescendedThisTurn => self.w5co1.descended[p] == turn + 1,
            W5cOth1If::SourceActivatedFewerThan(k) => {
                let zcc = self.obj(source).zcc;
                let used = self
                    .w5co1
                    .activations
                    .iter()
                    .find(|e| e.0 == source && e.1 == zcc && e.2 == turn)
                    .map_or(0, |e| e.3);
                used < k
            }
            W5cOth1If::OpponentDealtCombatDamageByLegendaryThisTurn => self
                .opponents(p)
                .any(|q| self.w5co1.legend_combat_hit[q] == turn + 1),
        }
    }

    /// Whether this lane's texts stop `blocker` from blocking `attacker`.
    pub(super) fn w5co1_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        if let Some(e) = self.w5co1_ext(attacker) {
            if e.unblockable_by_monarch && self.monarch.is_some_and(|m| m.0 == self.obj(blocker).controller) {
                return true;
            }
            if e.unblockable_by_tokens && self.is_token(blocker) {
                return true;
            }
        }
        let p = self.obj(attacker).controller;
        let limited = self.permanents(p).any(|x| {
            self.w5co1_ext(x).is_some_and(|e| {
                e.yours_power_at_least_max_one_blocker > 0
                    && self.power(attacker) >= e.yours_power_at_least_max_one_blocker
            })
        });
        limited
            && self
                .combat
                .as_ref()
                .is_some_and(|c| c.blockers_of(attacker).any(|b| b != blocker))
    }

    /// "Creatures can't attack you": whether `q` controls such a permanent.
    pub(super) fn w5co1_cant_be_attacked(&self, q: PlayerId) -> bool {
        self.permanents(q)
            .any(|x| self.w5co1_ext(x).is_some_and(|e| e.creatures_cant_attack_you))
    }

    /// Whether `id` may attack as though it didn't have defender now.
    pub(super) fn w5co1_defender_ignored(&self, id: ObjId) -> bool {
        let p = self.obj(id).controller;
        self.w5co1_ext(id)
            .is_some_and(|e| e.attacks_despite_defender_if_cast_noncreature)
            && self.noncreature_casts[p].0 == self.turn
            && self.noncreature_casts[p].1 > 0
    }

    /// How many cards `p` mills for `n` after Bruvac's doubling: plus N for each "plus N" an
    /// opponent of `p` controls.
    pub(super) fn w5co1_mill_plus(&self, p: PlayerId, n: usize) -> usize {
        let plus: usize = self
            .opponents_permanents(p)
            .filter_map(|x| self.w5co1_ext(x))
            .map(|e| e.opponents_mill_plus as usize)
            .sum();
        n.saturating_add(plus)
    }

    /// The lane's effects, from `run_effect`.
    pub(super) fn w5co1_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cOth1Effect) {
        let p = item.controller;
        match e {
            W5cOth1Effect::OwnerShufflesSlotIntoLibrary(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let owner = self.obj(id).owner;
                self.move_to(id, Zone::Library);
                self.shuffle_library(owner);
            }
            W5cOth1Effect::EachPlayerLosesCountersPerLoss(n) => {
                let mut lost = 0;
                for q in self.seats().collect::<Vec<_>>() {
                    let before = self.players[q].life;
                    self.lose_life(q, n);
                    lost += (before - self.players[q].life).max(0);
                }
                let src = item.source;
                if self.obj(src).zone == Zone::Battlefield {
                    self.add_counters(src, lost);
                }
            }
            W5cOth1Effect::NoMaxHandSizeUntilYourNextTurn => {
                self.no_max_hand_turn[p] = self.turn;
            }
        }
    }
}
