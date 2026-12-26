//! Push 5 core, lane attack: combat and graveyard pieces parked cards asked for. Nothing here is
//! read by a card that doesn't opt in, so no existing card or game changes; every choice is the
//! player's, through decisions that already exist.
//!
//! - **Target restrictions** (`Filter::w5c_attack`, a [`W5cAttackOnly`]; `Any` for every existing
//!   filter, and nothing is checked then):
//!   - [`W5cAttackOnly::Cards`]: a card (or permanent) of any of these kinds: "target artifact or
//!     enchantment card", "creature or planeswalker card", "Plant, Treefolk, or land card", "Aura
//!     or Equipment card" (the card types and subtypes are "any of", with the filter's other
//!     restrictions such as `max_mana_value` still applying);
//!   - [`W5cAttackOnly::BasicLand`]: "target basic land card" (the core's `basic_only` isn't read
//!     for graveyard cards, and isn't changed: this is a new restriction beside it);
//!   - [`W5cAttackOnly::DealtDamageThisTurn`]: "any target that was dealt damage this turn", for
//!     players as well as permanents: damage dealt to it this turn (an `Event::Damage` of 1 or more
//!     since the turn began), to this object since it last changed zones (CR 400.7).
//! - **Picks**: `Pick::W5cAttackMust(p)`: the pick `p`, and taking one isn't optional when one can
//!   be taken (`Decision::LookPick` without `No`): "return a creature card from your graveyard"
//!   (not targeted, chosen on resolution).
//! - **Payments during resolution**: `W3cBAct::W5cAttack` with a [`W5cAttackAct`], through lane B's
//!   `May` (`Decision::May` / `Decision::MayPay`, then `Decision::SacrificeOneOf`):
//!   - [`W5cAttackAct::SacrificeAnother`]: "you may sacrifice another creature or artifact";
//!   - [`W5cAttackAct::PayAndSacrificeToken`]: "you may pay {2} and sacrifice a token".
//! - **Triggers** ([`When::LaneW5cAttack`] with a [`W5cAttackWhen`]): "Whenever this creature deals
//!   combat damage to a creature" (once for each creature it dealt combat damage to in a step, that
//!   creature the triggering object).
//! - **Effects** ([`Effect::LaneW5cAttack`] with a [`W5cAttackEffect`]):
//!   - `DestroyAtEndOfCombat`: "destroy that creature at end of combat" (a delayed triggered
//!     ability, CR 603.7, put on the stack as the end of combat step begins, through the same list
//!     as Sosuke's; "that creature" isn't targeted);
//!   - `Surveil`: surveil X, X a lane-A count taken as it resolves (surveil 0 is no surveil,
//!     CR 701.25c);
//!   - `ToBattlefield`: put the card in a slot from your graveyard onto the battlefield; an Aura card
//!     gets the object it enters attached to from its owner (CR 303.4f, lane T's question), or stays
//!     in the graveyard with nothing it could enchant (CR 303.4g);
//!   - `ReturnCreatureToBattlefield`: "return a creature card from your graveyard to the
//!     battlefield" (a must pick, above);
//!   - `DestroyOpponentsCreaturesDealtDamage`: "destroy each creature you don't control that was
//!     dealt damage this turn".

use super::*;
use crate::effect::W3cBAct;
use crate::game::w3c_a::W3cACount;
use crate::game::w5c_small::W5cSmallKinds;

/// A target restriction (`Filter::w5c_attack`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W5cAttackOnly {
    /// No restriction (every existing filter).
    #[default]
    Any,
    /// A card or permanent of any of these kinds.
    Cards(W5cSmallKinds),
    /// A basic land card or permanent.
    BasicLand,
    /// A player or permanent that was dealt damage this turn.
    DealtDamageThisTurn,
}

/// A payment lane B's `May` asks for (`W3cBAct::W5cAttack`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cAttackAct {
    /// "Sacrifice another [kinds]" (not the source), the player's choice.
    SacrificeAnother(W5cSmallKinds),
    /// "Pay `cost` and sacrifice a token", the token of the player's choice.
    PayAndSacrificeToken(crate::mana::ManaCost),
}

/// The lane's triggers ([`When::LaneW5cAttack`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cAttackWhen {
    /// "Whenever this creature deals combat damage to a creature": the creature is the triggering
    /// object (slot 0 with a `triggering` filter).
    DealsCombatDamageToCreature,
}

/// The lane's effects ([`Effect::LaneW5cAttack`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cAttackEffect {
    /// "Destroy that creature at end of combat": the creature in `slot`, by the source's delayed
    /// trigger number `trigger` (a `When::Never` trigger destroying its slot 0).
    DestroyAtEndOfCombat { slot: u8, trigger: usize },
    /// Surveil X, X the count.
    Surveil(&'static W3cACount),
    /// Put the card in `slot` from your graveyard onto the battlefield (an Aura attached to what its
    /// owner chooses).
    ToBattlefield(u8),
    /// "Return a creature card from your graveyard to the battlefield": you choose one, if any.
    ReturnCreatureToBattlefield,
    /// "Destroy each creature you don't control that was dealt damage this turn."
    DestroyOpponentsCreaturesDealtDamage,
    /// The mana of a [`W5cAttackAct::PayAndSacrificeToken`], paid once the token is sacrificed
    /// (pushed by the payment itself; no card uses it).
    PayMana(crate::mana::ManaCost),
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cAttackState {
    /// A card with one of the lane's triggers is in the game.
    pub on: bool,
    /// A card that asks what was dealt damage this turn is in the game (Needle Drop, Swift Demise).
    pub watch: bool,
    /// What was dealt damage this turn while `watch` is on: players, and objects with their zone
    /// change count (a permanent that changed zones since is a new object, CR 400.7).
    pub damaged: Vec<(u32, Target, u32)>,
}

/// Whether `a` asks what was dealt damage this turn: a target restriction or the destroy effect.
fn asks_damage(a: &Ability) -> bool {
    a.targets
        .iter()
        .any(|f| f.w5c_attack == W5cAttackOnly::DealtDamageThisTurn)
        || a.effects.iter().any(|e| {
            matches!(
                e,
                Effect::LaneW5cAttack(W5cAttackEffect::DestroyOpponentsCreaturesDealtDamage)
            )
        })
}

/// A permanent `ty`/`has` describes is one of `k`'s kinds (current types; `has` the subtype test).
fn kinds_match(k: &W5cSmallKinds, ty: &crate::card::Types, has: impl Fn(&str) -> bool) -> bool {
    (k.land && ty.land)
        || (k.creature && ty.creature)
        || (k.artifact && ty.artifact)
        || (k.enchantment && ty.enchantment)
        || (k.planeswalker && ty.planeswalker)
        || (k.instant && ty.instant)
        || (k.sorcery && ty.sorcery)
        || k.subtypes.iter().any(|s| has(s))
}

impl Game {
    pub(super) fn w5ca_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let when = When::LaneW5cAttack(W5cAttackWhen::DealsCombatDamageToCreature);
        self.w5ca.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.triggers.iter().any(|t| t.when == when));
        self.w5ca.watch |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.spell
                .iter()
                .chain(f.kicked_spell.iter())
                .chain(f.modes.iter())
                .any(asks_damage)
                || f.triggers.iter().any(|t| asks_damage(&t.ability))
                || f.activated.iter().any(|a| asks_damage(&a.ability))
        });
    }

    /// `target` was dealt damage (`watch` on): noted for "dealt damage this turn".
    pub(super) fn w5ca_note_damage(&mut self, target: Target) {
        let turn = self.turn;
        let zcc = match target {
            Target::Object(id) => self.obj(id).zcc,
            Target::Player(_) => 0,
        };
        self.w5ca.damaged.retain(|e| e.0 == turn);
        if !self.w5ca.damaged.contains(&(turn, target, zcc)) {
            self.w5ca.damaged.push((turn, target, zcc));
        }
    }

    /// Whether object `id` passes the restriction `only` (`Filter::w5c_attack`, not `Any`).
    pub(super) fn w5ca_object_ok(&self, only: W5cAttackOnly, id: ObjId) -> bool {
        let on_battlefield = self.obj(id).zone == Zone::Battlefield;
        match only {
            W5cAttackOnly::Any => true,
            W5cAttackOnly::Cards(k) if on_battlefield => {
                kinds_match(&k, &self.types_of(id), |s| self.has_subtype(id, s))
            }
            W5cAttackOnly::Cards(k) => k.matches(self.def_of(id)),
            W5cAttackOnly::BasicLand if on_battlefield => {
                let ty = self.types_of(id);
                ty.land && ty.basic
            }
            W5cAttackOnly::BasicLand => {
                let ty = &self.def_of(id).types;
                ty.land && ty.basic
            }
            W5cAttackOnly::DealtDamageThisTurn => self.w5ca_dealt_damage_this_turn(Target::Object(id)),
        }
    }

    /// Whether player `p` passes the restriction `only` (`Filter::w5c_attack`).
    pub(super) fn w5ca_player_ok(&self, only: W5cAttackOnly, p: PlayerId) -> bool {
        match only {
            W5cAttackOnly::Any => true,
            W5cAttackOnly::DealtDamageThisTurn => self.w5ca_dealt_damage_this_turn(Target::Player(p)),
            W5cAttackOnly::Cards(_) | W5cAttackOnly::BasicLand => false,
        }
    }

    /// Whether `t` was dealt damage this turn: a player, or an object since it last changed zones
    /// (a new object, CR 400.7).
    fn w5ca_dealt_damage_this_turn(&self, t: Target) -> bool {
        let zcc = match t {
            Target::Object(id) => self.obj(id).zcc,
            Target::Player(_) => 0,
        };
        self.w5ca.damaged.contains(&(self.turn, t, zcc))
    }

    /// Combat damage was dealt since `events_before`: "whenever this creature deals combat damage
    /// to a creature", once for each (source, creature) pair.
    pub(super) fn w5ca_combat_damage(&mut self, events_before: usize) {
        let when = When::LaneW5cAttack(W5cAttackWhen::DealsCombatDamageToCreature);
        let mut pairs: Vec<(ObjId, ObjId)> = Vec::new();
        for e in &self.events[events_before..] {
            if let Event::Damage {
                source,
                target: Target::Object(id),
                amount,
            } = *e
            {
                if amount > 0
                    && self.types_of(id).creature
                    && self.def_of(source).triggers.iter().any(|t| t.when == when)
                    && !pairs.contains(&(source, id))
                {
                    pairs.push((source, id));
                }
            }
        }
        for (source, hit) in pairs {
            let before = self.triggered.len();
            self.fire_source(source, when);
            self.fill_triggering(before, hit);
        }
    }

    /// Lane B's `May` with this lane's payment: whether `p` can make it now (mana is checked by
    /// `Decision::MayPay`'s own `Yes`).
    pub(super) fn w5ca_act_can(&self, item: &StackItem, p: PlayerId, a: W5cAttackAct) -> bool {
        !self.w5ca_act_victims(item, p, a).is_empty()
    }

    /// The mana the payment costs, if any.
    pub(super) fn w5ca_act_mana(&self, a: W5cAttackAct) -> Option<crate::mana::ManaCost> {
        match a {
            W5cAttackAct::SacrificeAnother(_) => None,
            W5cAttackAct::PayAndSacrificeToken(cost) => Some(cost),
        }
    }

    /// "Yes" to lane B's `May` with this lane's payment. The sacrifice is asked first; a token is
    /// offered only if the mana can still be paid without it (a Treasure can't be both), and the
    /// mana is paid after it. With nothing to sacrifice the payment isn't made: `otherwise` runs.
    pub(super) fn w5ca_yes(
        &mut self,
        item: &StackItem,
        p: PlayerId,
        a: W5cAttackAct,
        then: &'static [Effect],
        otherwise: &'static [Effect],
    ) {
        let cards = self.w5ca_act_victims(item, p, a);
        let mut front: Vec<Effect> = Vec::new();
        if !cards.is_empty() {
            if let Some(cost) = self.w5ca_act_mana(a) {
                front.push(Effect::LaneW5cAttack(W5cAttackEffect::PayMana(cost)));
            }
            front.extend(then.iter().copied());
        } else {
            front.extend(otherwise.iter().copied());
        }
        if let Some(r) = self.resolving.as_mut() {
            for e in front.into_iter().rev() {
                r.remaining.push_front(e);
            }
        }
        if !cards.is_empty() {
            self.ask(p, Decision::SacrificeOneOf { cards });
        }
    }

    /// Makes the payment (the `Must` form): the sacrifice is asked.
    pub(super) fn w5ca_act_do(&mut self, item: &StackItem, p: PlayerId, a: W5cAttackAct) {
        let cards = self.w5ca_act_victims(item, p, a);
        if !cards.is_empty() {
            self.ask(p, Decision::SacrificeOneOf { cards });
        }
    }

    /// What `p` could sacrifice for the payment.
    fn w5ca_act_victims(&self, item: &StackItem, p: PlayerId, a: W5cAttackAct) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| !self.cant_be_sacrificed_by(x, p))
            .filter(|&x| match a {
                W5cAttackAct::SacrificeAnother(k) => {
                    x != item.source && kinds_match(&k, &self.types_of(x), |s| self.has_subtype(x, s))
                }
                // A token the mana can still be paid without (CR 601.2h: it can't pay and be
                // sacrificed both).
                W5cAttackAct::PayAndSacrificeToken(cost) => {
                    self.is_token(x) && self.can_pay(p, &cost, Some(x))
                }
            })
            .collect()
    }

    pub(super) fn w5ca_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cAttackEffect) {
        let p = item.controller;
        match e {
            W5cAttackEffect::DestroyAtEndOfCombat { slot, trigger } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Battlefield {
                        let zcc = self.obj(id).zcc;
                        self.lppb
                            .destroy_at_end_of_combat
                            .push((item.source, trigger, id, zcc));
                    }
                }
            }
            W5cAttackEffect::PayMana(cost) => self.pay_mana(p, &cost, None),
            W5cAttackEffect::Surveil(c) => {
                let n = self.w3ca_count_for_w5ca(*c, item, legal);
                if n > 0 {
                    self.run_effect(item, legal, Effect::Surveil { n: n.min(255) as u8 });
                }
            }
            W5cAttackEffect::ToBattlefield(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(id).zone != Zone::Graveyard {
                    return;
                }
                if self.def_of(id).aura {
                    self.lpt_graveyard_permanents_enter(vec![id], Vec::new(), Vec::new(), false);
                } else {
                    self.move_to_under(id, p);
                }
            }
            W5cAttackEffect::ReturnCreatureToBattlefield => {
                let pick = Pick::W5cAttackMust(&Pick::W5cSmallCreature);
                let cards: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| self.picks(c, pick))
                    .collect();
                if !cards.is_empty() {
                    self.ask(
                        p,
                        Decision::LookPick {
                            cards,
                            pick,
                            to: LookTo::Battlefield,
                            rest: None,
                        },
                    );
                }
            }
            W5cAttackEffect::DestroyOpponentsCreaturesDealtDamage => {
                let hit: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| {
                        self.obj(x).controller != p
                            && self.types_of(x).creature
                            && self.w5ca_dealt_damage_this_turn(Target::Object(x))
                    })
                    .collect();
                for x in hit {
                    self.destroy(x);
                }
            }
        }
    }
}

/// Lane B's payment kinds, so `W3cBAct` can name this lane's.
impl From<W5cAttackAct> for W3cBAct {
    fn from(a: W5cAttackAct) -> W3cBAct {
        W3cBAct::W5cAttack(a)
    }
}
