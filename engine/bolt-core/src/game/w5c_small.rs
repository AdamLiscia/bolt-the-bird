//! Push 5 core, lane small: small additive pieces that parked cards asked for. Nothing here is
//! read by a card that doesn't opt in, so no existing card or game changes:
//!
//! - **Blocking** ([`W5cSmallExt`], hooked into `Game::can_block` behind [`W5cSmallState::on`]):
//!   - `block_only_fliers`: "This creature can block only creatures with flying." (the Drone and
//!     Faerie tokens of Desculpting Blast, Pinnacle Emissary, Station Monitor, Faerie Slumber Party);
//!   - `unblockable_except_fly_reach`: "This creature can't be blocked except by creatures with
//!     flying or reach." (Signal Pest);
//!   - `attached_unblockable_except_fly_reach`: the same for the creature this Aura or Equipment is
//!     attached to ("Enchanted creature can't be blocked except by ...", Canopy Cover).
//! - **Conditions** ([`Condition::W5cSmall`] with a [`W5cSmallCond`]): delirium, the creature with
//!   the greatest toughness, a permanent with mana value N or greater, a creature with power greater
//!   than its base power. They also work in `CardDef::enters_counters` ("enters with a +1/+1
//!   counter on it if you control a permanent with mana value 4 or greater"), where the entering
//!   permanent itself doesn't count (it isn't on the battlefield yet, CR 614.12).
//! - **Triggers** ([`When::LaneW5cSmall`] with a [`W5cSmallWhen`]): "Whenever this creature deals
//!   combat damage to a player or planeswalker" (once for each player or planeswalker it dealt
//!   combat damage to; amount: that damage; `about`: the player, at three or more seats), and
//!   "Whenever you attack with one or more [A]s and/or [B]s" (once, however many attack).
//! - **Effects** ([`Effect::LaneW5cSmall`] with a [`W5cSmallEffect`]): "Untap all tokens you
//!   control."
//! - Elsewhere, each an additive variant: `Pick::W5cSmallCreature` (a creature card);
//!   `W3cACount::Minus` ("the number of cards in your hand minus 4": may be negative, which a life
//!   gain or draw reads as none) and `W3cACount::Domain` (basic land types among lands you
//!   control); `Scope::W5cSmallYourEither` ("Insects and Spiders you control", "Goblins and/or
//!   Orcs") and `Scope::W5cSmallYourSubtypeOrToken` ("creatures you control that are Zombies
//!   and/or tokens"), each counting a creature once however many of its parts it matches.
//!
//! Lane small2 (the same rules: each piece is read only by a card that opts in):
//! - `W5cSmallExt::enters_tapped_unless_life_at_most`: "This land enters tapped unless a player
//!   has 13 or less life." (the Duskmourn and Murders lands), checked as it enters, any player
//!   still in the game.
//! - `W5cSmallExt::unblockable_by_power_at_least`: "This creature can't be blocked by creatures
//!   with power N or greater." (Goldmeadow Dodger, Beloved Princess); behind the blocking gate.
//! - Effects: sacrifice the tokens just created at end of combat, or exile them at the beginning
//!   of the next end step, for any created token (not only lane C's copies); the target loses all
//!   abilities until end of turn; protection from a fixed color until end of turn; "creatures
//!   can't block this turn" (every creature, including ones that enter later this turn, CR
//!   611.2c: it changes no characteristic); and "if this spell was bargained" as a branch.
//!
//! Lane small3 (the same rules: each piece is read only by a card that opts in):
//! - **Snow**: `W3cAWhat::snow` / `nonsnow` (counts and groups: "the number of snow lands you
//!   control", "all nonsnow creatures"); a count condition, `W5cSmallCond::CountAtLeast` ("if you
//!   control three or more snow permanents") and `StaticCondition::W5cSmallCountAtLeast` ("as long
//!   as you control at least three other snow permanents"), for any `W3cACount`.
//! - **Hand picks**: [`W5cSmallEffect::ChooseDiscard`], "You choose a [kind] card from it. That
//!   player discards that card." with the kind fixed by the card ([`W5cSmallDiscard`]: any card,
//!   lands included; nonland with mana value N or less; a nonland permanent card; artifact or
//!   creature ...). It asks the existing `Decision::PickDiscard`, offering only those cards.
//! - **Card kinds** ([`W5cSmallKinds`]): `Pick::W5cSmallAnyOf` (look-at-top and graveyard picks:
//!   "an enchantment or land card") and `SearchFor::W5cSmallAnyOf` ("up to two planeswalker cards").
//! - **Triggers**: "Whenever this creature blocks a creature with flying" (once for each such
//!   creature it blocks, flying as blockers are declared), and "Whenever equipped creature attacks
//!   alone" (the creature is `extra` and slot 0 if `triggering`).
//! - **Detain** (CR 701.35): [`W5cSmallEffect::Detain`] and `DetainOpponentsNonlandMvAtMost`: until
//!   the detaining player's next turn, it can't attack or block and its activated abilities (mana
//!   abilities included) can't be activated. A permanent that leaves and returns is a new object.
//! - `Scope::W5cSmallYourAnyOf`: "Skeletons, Vampires, and Zombies you control", each once.

use super::*;
use crate::game::w3c_a::W3cACount;

/// Lane small3: card kinds a pick or search accepts, any of them ("an artifact, creature, or land
/// card"; subtypes: "a Mutant, Ninja, Turtle, or land card").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cSmallKinds {
    pub land: bool,
    pub creature: bool,
    pub artifact: bool,
    pub enchantment: bool,
    pub planeswalker: bool,
    pub instant: bool,
    pub sorcery: bool,
    /// A card with any of these subtypes also counts.
    pub subtypes: &'static [&'static str],
}

impl W5cSmallKinds {
    /// Whether card `d` is one of these kinds.
    pub fn matches(&self, d: &CardDef) -> bool {
        let t = &d.types;
        (self.land && t.land)
            || (self.creature && t.creature)
            || (self.artifact && t.artifact)
            || (self.enchantment && t.enchantment)
            || (self.planeswalker && t.planeswalker)
            || (self.instant && t.instant)
            || (self.sorcery && t.sorcery)
            || self.subtypes.iter().any(|&s| {
                d.subtypes.iter().any(|x| x == s) || (d.changeling && !NONCREATURE_SUBTYPES.contains(&s))
            })
    }
}

/// Lane small3: which card [`W5cSmallEffect::ChooseDiscard`] lets you choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cSmallDiscard {
    /// Any card, lands included (Mind Slash).
    Any,
    /// A nonland card with mana value N or less (Inquisition of Kozilek: 3).
    NonlandManaValueAtMost(u8),
    /// A nonland permanent card (Auntie's Sentence).
    NonlandPermanent,
    /// A card of any of these kinds (Divest: artifact or creature).
    Kinds(W5cSmallKinds),
}

/// The lane's text on a card (`LpPbExt::w5c_small`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W5cSmallExt {
    /// "This creature can block only creatures with flying."
    pub block_only_fliers: bool,
    /// "This creature can't be blocked except by creatures with flying or reach."
    pub unblockable_except_fly_reach: bool,
    /// "Enchanted / equipped creature can't be blocked except by creatures with flying or reach."
    pub attached_unblockable_except_fly_reach: bool,
    /// Lane small2: "This land enters tapped unless a player has N or less life."
    pub enters_tapped_unless_life_at_most: Option<i32>,
    /// Lane small2: "This creature can't be blocked by creatures with power N or greater."
    pub unblockable_by_power_at_least: Option<i32>,
}

impl W5cSmallExt {
    fn any(&self) -> bool {
        self.block_only_fliers
            || self.unblockable_except_fly_reach
            || self.attached_unblockable_except_fly_reach
            || self.unblockable_by_power_at_least.is_some()
    }
}

/// The lane's conditions ([`Condition::W5cSmall`]), about the ability's controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cSmallCond {
    /// Delirium: four or more card types among cards in your graveyard.
    Delirium,
    /// "You control the creature with the greatest toughness or tied for the greatest toughness."
    ControlGreatestToughness,
    /// "You control a permanent with mana value N or greater."
    ControlPermanentManaValueAtLeast(u8),
    /// "You control a creature with power greater than its base power."
    ControlCreaturePowerAboveBase,
    /// Lane small3: the count is at least N ("if you control three or more snow permanents"); taken
    /// as the condition is checked, `other` meaning not the source.
    CountAtLeast(&'static W3cACount, i32),
}

/// The lane's triggers ([`When::LaneW5cSmall`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cSmallWhen {
    /// "Whenever this creature deals combat damage to a player or planeswalker."
    CombatDamageToPlayerOrPlaneswalker,
    /// "Whenever you attack with one or more [A]s and/or [B]s."
    YouAttackWithEither(&'static str, &'static str),
    /// Lane small3: "Whenever this creature blocks a creature with flying", once for each.
    BlocksCreatureWithFlying,
    /// Lane small3: "Whenever equipped creature attacks alone" (of an Equipment or Aura): the
    /// creature is `extra`, and slot 0 if `triggering`.
    AttachedAttacksAlone,
}

/// The lane's effects ([`Effect::LaneW5cSmall`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cSmallEffect {
    /// "Untap all tokens you control."
    UntapAllYourTokens,
    /// Lane small2: "Sacrifice that token at end of combat." (the tokens just created; Kavaron
    /// Harrier, Mordor Trebuchet).
    SacrificeCreatedAtEndOfCombat,
    /// Lane small2: "Exile it at the beginning of the next end step." (the tokens just created;
    /// Daring Piracy, Valduk).
    ExileCreatedAtEnd,
    /// Lane small2: the creature in `slot` loses all abilities until end of turn (Merfolk
    /// Trickster).
    LoseAllAbilitiesEot(u8),
    /// Lane small2: the creature in `slot` (the source, with `None`) gains protection from this
    /// color (WUBRG index) until end of turn (Keeper of Kookus).
    ProtectionFromColorEot { slot: Option<u8>, color: u8 },
    /// Lane small2: "Creatures can't block this turn." (Barrage of Boulders).
    CreaturesCantBlockThisTurn,
    /// Lane small2: "If this spell was bargained, `then`; otherwise `otherwise`." The branch runs
    /// next, before the rest of the spell, with the same targets (Torch the Tower, Rowan's Grim
    /// Search).
    IfBargained {
        then: &'static [Effect],
        otherwise: &'static [Effect],
    },
    /// Lane small3: "Target player reveals their hand. You choose a [kind] card from it. That
    /// player discards that card." The player in `slot`; nothing if no such card.
    ChooseDiscard { slot: u8, what: W5cSmallDiscard },
    /// Lane small3: detain the permanent in `slot` (CR 701.35).
    Detain(u8),
    /// Lane small3: "detain each nonland permanent your opponents control with mana value N or
    /// less" (Lavinia of the Tenth).
    DetainOpponentsNonlandMvAtMost(u8),
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cSmallState {
    /// A card with one of the blocking texts or the combat damage trigger is in the game.
    pub on: bool,
    /// Lane small2: the turn creatures can't block in ("Creatures can't block this turn").
    pub no_blocks_turn: Option<u32>,
    /// Lane small3: the kind of card the `Decision::PickDiscard` being asked offers (`None`: the
    /// core's nonland card).
    pub discard_pick: Option<W5cSmallDiscard>,
    /// Lane small3: detained permanents: (it, its zone-change count, the turn the detain ends).
    pub detained: Vec<(ObjId, u32, u32)>,
}

impl Game {
    pub(super) fn w5cs_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let watched = [
            When::LaneW5cSmall(W5cSmallWhen::CombatDamageToPlayerOrPlaneswalker),
            When::LaneW5cSmall(W5cSmallWhen::BlocksCreatureWithFlying), // lane small3
            When::LaneW5cSmall(W5cSmallWhen::AttachedAttacksAlone),     // lane small3
        ];
        self.w5cs.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w5c_small.any() || f.triggers.iter().any(|t| watched.contains(&t.when)));
    }

    /// Whether this lane's texts stop `blocker` from blocking `attacker`.
    pub(super) fn w5cs_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        let ext = |x: ObjId| &self.def_of(x).lp_pb.w5c_small;
        if self.w5cs.no_blocks_turn == Some(self.turn) {
            return true; // Barrage of Boulders
        }
        if !self.w5cs.detained.is_empty() && self.w5cs_detained(blocker) {
            return true; // detain (lane small3)
        }
        if ext(attacker)
            .unblockable_by_power_at_least
            .is_some_and(|n| !self.lost_abilities(attacker) && self.power(blocker) >= n)
        {
            return true; // Goldmeadow Dodger
        }
        if ext(blocker).block_only_fliers
            && !self.lost_abilities(blocker)
            && !self.keywords(attacker).has(Keywords::FLYING)
        {
            return true;
        }
        let b = self.keywords(blocker);
        if b.has(Keywords::FLYING) || b.has(Keywords::REACH) {
            return false;
        }
        if ext(attacker).unblockable_except_fly_reach && !self.lost_abilities(attacker) {
            return true;
        }
        let zcc = self.obj(attacker).zcc;
        self.battlefield.iter().any(|&x| {
            self.obj(x).attached_to == Some((attacker, zcc))
                && ext(x).attached_unblockable_except_fly_reach
                && !self.lost_abilities(x)
        })
    }

    /// `cond` for `p`, of `source`; `entering`: a permanent that isn't counted (it's still entering).
    pub(super) fn w5cs_condition(
        &self,
        cond: W5cSmallCond,
        p: PlayerId,
        source: ObjId,
        entering: Option<ObjId>,
    ) -> bool {
        match cond {
            W5cSmallCond::CountAtLeast(c, n) => self.w3ca_count_now(c, p, source) >= n,
            W5cSmallCond::Delirium => self.graveyard_card_types(p) >= 4,
            W5cSmallCond::ControlGreatestToughness => {
                let max = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| Some(c) != entering && self.types_of(c).creature)
                    .map(|c| self.toughness(c))
                    .max();
                max.is_some_and(|m| {
                    self.creatures(p)
                        .any(|c| Some(c) != entering && self.toughness(c) == m)
                })
            }
            W5cSmallCond::ControlPermanentManaValueAtLeast(n) => self
                .permanents(p)
                .any(|x| Some(x) != entering && self.def_of(x).cost.mana_value() >= u32::from(n)),
            W5cSmallCond::ControlCreaturePowerAboveBase => self
                .creatures(p)
                .any(|c| Some(c) != entering && self.power(c) > self.lppa_base_power(c)),
        }
    }

    /// "This land enters tapped unless a player has N or less life": whether `id` enters tapped.
    pub(super) fn w5cs_enters_tapped(&self, id: ObjId) -> bool {
        self.def_of(id)
            .lp_pb
            .w5c_small
            .enters_tapped_unless_life_at_most
            .is_some_and(|n| !self.seats().any(|q| self.players[q].life <= n))
    }

    pub(super) fn w5cs_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cSmallEffect) {
        let p = item.controller;
        match e {
            W5cSmallEffect::SacrificeCreatedAtEndOfCombat => {
                for id in self.last_created.clone() {
                    if self.obj(id).zone == Zone::Battlefield {
                        self.obj_mut(id).sacrifice_end_combat = true;
                    }
                }
            }
            W5cSmallEffect::ExileCreatedAtEnd => {
                for id in self.last_created.clone() {
                    if self.obj(id).zone == Zone::Battlefield {
                        self.obj_mut(id).exile_at_end = true;
                    }
                }
            }
            W5cSmallEffect::LoseAllAbilitiesEot(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Battlefield {
                        let change = TypeChange {
                            turn: self.turn,
                            lose_abilities: true,
                            ..TypeChange::default()
                        };
                        self.add_type_change(id, change);
                    }
                }
            }
            W5cSmallEffect::ProtectionFromColorEot { slot, color } => {
                let target = match slot {
                    Some(n) => Game::slot_object(item, legal, n),
                    None => Some(item.source),
                };
                if let Some(t) = target.filter(|&t| self.obj(t).zone == Zone::Battlefield) {
                    let mut colors = [false; 5];
                    colors[usize::from(color) % 5] = true;
                    let (zcc, turn) = (self.obj(t).zcc, self.turn);
                    self.protection_grants.retain(|g| g.3 == turn);
                    self.protection_grants.push((t, zcc, colors, turn));
                }
            }
            W5cSmallEffect::CreaturesCantBlockThisTurn => {
                self.w5cs.no_blocks_turn = Some(self.turn);
                self.w5cs.on = true;
            }
            W5cSmallEffect::IfBargained { then, otherwise } => {
                let branch = if item.extra.is_some() { then } else { otherwise };
                if let Some(r) = self.resolving.as_mut() {
                    for &e in branch.iter().rev() {
                        r.remaining.push_front(e);
                    }
                }
            }
            W5cSmallEffect::ChooseDiscard { slot, what } => {
                if let Some(victim) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next()
                {
                    let ok = |c: &ObjId| Game::w5cs_discard_kind(self, *c, what);
                    if self.players[victim].hand.iter().any(ok) {
                        self.w5cs.discard_pick = Some(what);
                        self.ask(p, Decision::PickDiscard { victim });
                    }
                }
            }
            W5cSmallEffect::Detain(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    self.w5cs_detain(p, &[id]);
                }
            }
            W5cSmallEffect::DetainOpponentsNonlandMvAtMost(n) => {
                let ids: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| {
                        let o = self.obj(x);
                        o.controller != p
                            && !self.types_of(x).land
                            && self.def_of(x).cost.mana_value() <= u32::from(n)
                    })
                    .collect();
                self.w5cs_detain(p, &ids);
            }
            W5cSmallEffect::UntapAllYourTokens => {
                let tokens: Vec<ObjId> = self.permanents(p).filter(|&x| self.is_token(x)).collect();
                for x in tokens {
                    self.untap_by_effect(x);
                }
            }
        }
    }

    /// Whether `w` is this lane's attack trigger and fires for these attackers.
    pub(super) fn w5cs_attack_fires(&self, w: When, attackers: &[ObjId]) -> bool {
        match w {
            When::LaneW5cSmall(W5cSmallWhen::YouAttackWithEither(a, b)) => attackers
                .iter()
                .any(|&x| self.has_subtype(x, a) || self.has_subtype(x, b)),
            _ => false,
        }
    }

    /// Combat damage was just dealt (the events from `from` on): "whenever this creature deals
    /// combat damage to a player or planeswalker", once for each one it dealt damage to.
    pub(super) fn w5cs_combat_hits(&mut self, from: usize) {
        let mut hits: Vec<(ObjId, Target, i32)> = Vec::new();
        for e in &self.events[from..] {
            if let Event::Damage {
                source,
                target,
                amount,
            } = *e
            {
                let counts = amount > 0
                    && match target {
                        Target::Player(_) => true,
                        Target::Object(w) => self.types_of(w).planeswalker,
                    };
                if !counts {
                    continue;
                }
                match hits.iter_mut().find(|h| h.0 == source && h.1 == target) {
                    Some(h) => h.2 = h.2.saturating_add(amount),
                    None => hits.push((source, target, amount)),
                }
            }
        }
        let when = When::LaneW5cSmall(W5cSmallWhen::CombatDamageToPlayerOrPlaneswalker);
        for (source, target, amount) in hits {
            if !self.def_of(source).triggers.iter().any(|t| t.when == when) {
                continue;
            }
            let before = self.triggered.len();
            self.fire_source(source, when);
            let about = match target {
                Target::Player(q) if self.n_players() > 2 => Some(q),
                _ => None,
            };
            for t in &mut self.triggered[before..] {
                t.amount = amount;
                t.about = about;
            }
        }
    }

    /// Lane small3: whether `c` may be chosen for the `Decision::PickDiscard` being asked.
    pub(super) fn w5cs_discard_pickable(&self, c: ObjId) -> bool {
        match self.w5cs.discard_pick {
            None => !self.types_of(c).land,
            Some(what) => self.w5cs_discard_kind(c, what),
        }
    }

    fn w5cs_discard_kind(&self, c: ObjId, what: W5cSmallDiscard) -> bool {
        let t = self.types_of(c);
        match what {
            W5cSmallDiscard::Any => true,
            W5cSmallDiscard::NonlandManaValueAtMost(n) => {
                !t.land && self.def_of(c).cost.mana_value() <= u32::from(n)
            }
            W5cSmallDiscard::NonlandPermanent => !t.land && t.is_permanent(),
            W5cSmallDiscard::Kinds(k) => k.matches(self.def_of(c)),
        }
    }

    /// Lane small3: `p` detains these permanents until `p`'s next turn (CR 701.35a).
    fn w5cs_detain(&mut self, p: PlayerId, ids: &[ObjId]) {
        let (turn, until) = (self.turn, self.next_turn_of(p));
        self.w5cs.detained.retain(|e| e.2 > turn);
        self.cant_attack_until.retain(|e| e.2 > turn);
        for &id in ids {
            if self.obj(id).zone != Zone::Battlefield {
                continue;
            }
            let zcc = self.obj(id).zcc;
            self.w5cs.detained.push((id, zcc, until));
            self.cant_attack_until.push((id, zcc, until));
        }
        self.w5cs.on = true;
    }

    /// Lane small3: whether `id` is detained now.
    pub(super) fn w5cs_detained(&self, id: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.w5cs
            .detained
            .iter()
            .any(|&(x, z, until)| x == id && z == zcc && self.turn < until)
    }

    /// Lane small3: `b` was declared as a blocker: "whenever this creature blocks a creature with
    /// flying", once for each such creature it blocks.
    pub(super) fn w5cs_blocks(&mut self, b: ObjId) {
        let when = When::LaneW5cSmall(W5cSmallWhen::BlocksCreatureWithFlying);
        if !self.def_of(b).triggers.iter().any(|t| t.when == when) {
            return;
        }
        let fliers = self.combat.as_ref().map_or(0, |c| {
            c.blocks
                .iter()
                .filter(|e| e.0 == b && self.keywords(e.1).has(Keywords::FLYING))
                .count()
        });
        for _ in 0..fliers {
            self.fire_source(b, when);
        }
    }

    /// Lane small3: attackers were declared: "whenever equipped creature attacks alone".
    pub(super) fn w5cs_attacks_declared(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        let &[a] = attackers.as_slice() else {
            return;
        };
        let zcc = self.obj(a).zcc;
        let when = When::LaneW5cSmall(W5cSmallWhen::AttachedAttacksAlone);
        let watchers: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.obj(x).attached_to == Some((a, zcc)) && !self.lost_abilities(x))
            .collect();
        for x in watchers {
            let p = self.obj(x).controller;
            let hits: Vec<usize> = self
                .def_of(x)
                .triggers
                .iter()
                .enumerate()
                .filter(|(_, t)| t.when == when)
                .map(|(n, _)| n)
                .collect();
            for n in hits {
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
