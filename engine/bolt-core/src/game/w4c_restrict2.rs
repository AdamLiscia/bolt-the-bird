//! Push 4 core, lane restrict2: more rules on attacking and blocking. They extend lane restrict's
//! ([`super`]: its `W4cRestrictRule` and the rest have this lane's variants too) and sit
//! behind the same flag, `W4cRestrictState::on`, so a game without these cards runs as before.
//!
//! - Who can't block what: by colour, power or missing keywords (`W4cRestrictWhich`), "creatures ...
//!   can't block creatures ..." (`W4cRestrictRule::CantBlockThese`), and what an attacker can't be
//!   blocked by (`W4cRestrictBlockers`).
//! - Attacks: "can't attack its owner" (`CantAttackOwner`: their planeswalkers stay attackable),
//!   "can't attack unless defending player controls an Island" (`NeedsDefenderToControl`), "each
//!   opponent must attack with at least one creature" (`OneMustAttack`), "as though it didn't have
//!   defender" (`IgnoresDefender`), and requirements aimed at a target player.
//! - Effects ([`W4cRestrict2Effect`]) and triggers that name the creature they're about: flanking, an
//!   Equipment's "whenever equipped creature attacks", "whenever you put counters on a creature".

use super::*;
use crate::effect::{LpHEffect, W3cHEffect};
use crate::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAWho};

/// Kinds of counters for "move a counter", by numbers `Game::w3ch_counters` doesn't use: a vow counter
/// (Promise of Loyalty) and a duty counter (Immortal Obligation).
const VOW: u8 = 24;
const DUTY: u8 = 25;

/// The lane's effects ([`W4cRestrictEffect::Two`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRestrict2Effect {
    /// Create `n` of this token; they gain haste until end of turn and attack this combat if able
    /// (Legion Warboss).
    TokensAttackThisCombat { def: usize, n: u8 },
    /// The creature in this slot blocks the trigger's creature this turn if able (Grappling Hook).
    BlocksEventCreature(u8),
    /// The trigger's creature gets +`power`/+`toughness` until end of turn (flanking).
    PumpEventCreature { power: i32, toughness: i32 },
    /// Bushido X, X the number of attacking creatures (CR 702.45a, Fumiko the Lowblood), counted on
    /// resolution (CR 608.2h).
    PumpSourcePerAttacker,
    /// "Monstrosity N" (CR 701.37), as `LpHEffect::MonstrosityX` with X = N.
    Monstrosity(u8),
    /// "Move a counter from [slot] onto [slot]" (CR 122.5): you choose which kind, vow and duty
    /// counters included. KNOWN GAP: a card's own named counters (`Object::kind_counters`: charge,
    /// level, age, ...) are kept without their name, so one that moves counts as whatever the
    /// receiving card calls its own.
    MoveCounter { from: u8, to: u8 },
    /// The trigger's creature's controller loses this much life.
    EventControllerLoses(i32),
    /// Creatures without any of these keywords controlled by the controller of the permanent in `slot`
    /// can't block this turn (The Motherlode: "destroy target nonbasic land defending player controls,
    /// and creatures that player controls without flying can't block"; before the land goes).
    SlotsControllerCantBlockWithout { slot: u8, keywords: Keywords },
    /// `Effect::Reflexive` ("when you do") that keeps the defending player its ability remembers (CR
    /// 508.5, 603.12). The source's own attack triggers with it get that player as they trigger
    /// (`Game::w4rs2_attack_triggers`).
    Reflexive(usize),
}

impl Game {
    pub(in crate::game) fn w4rs2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cRestrict2Effect) {
        let p = item.controller;
        match e {
            W4cRestrict2Effect::TokensAttackThisCombat { def, n } => {
                let from = self.battlefield.len();
                for _ in 0..n {
                    self.create_token(p, def);
                }
                let made: Vec<ObjId> = self.battlefield.iter().skip(from).copied().collect();
                for x in made {
                    if !self.is_token(x) || self.obj(x).controller != p {
                        continue;
                    }
                    self.w4rs2_pump(x, 0, 0, Keywords::HASTE);
                    let must = W4cRestrictRule::MustAttack(W4cRestrictWho::THIS, W4cRestrictGoal::Any);
                    self.w4rs_this_combat(item, must, x);
                }
            }
            W4cRestrict2Effect::BlocksEventCreature(slot) => {
                let (Some(b), Some(a)) = (Game::slot_object(item, legal, slot), self.w4rs2_event(item))
                else {
                    return;
                };
                let pair = (b, self.obj(b).zcc, a, self.obj(a).zcc, self.turn);
                self.w4rs.pairs.push(pair);
            }
            W4cRestrict2Effect::PumpEventCreature { power, toughness } => {
                if let Some(x) = self.w4rs2_event(item) {
                    self.w4rs2_pump(x, power, toughness, Keywords::NONE);
                }
            }
            W4cRestrict2Effect::PumpSourcePerAttacker => {
                let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
                if zcc == self.obj(item.source).zcc {
                    let x = self.combat.as_ref().map_or(0, |c| c.attackers.len()) as i32;
                    self.w4rs2_pump(item.source, x, x, Keywords::NONE);
                }
            }
            W4cRestrict2Effect::Monstrosity(n) => {
                let with_n = StackItem { x: n, ..item.clone() };
                self.run_effect(&with_n, legal, Effect::LaneLpH(LpHEffect::MonstrosityX));
            }
            W4cRestrict2Effect::EventControllerLoses(n) => {
                let now = self.w4rs2_event(item).map(|x| self.obj(x).controller);
                let about = StackItem {
                    about: now.or(item.about),
                    ..item.clone()
                };
                let lose = W3cAEffect::Run(W3cACount::Fixed(n), W3cADo::LoseLife(W3cAWho::About));
                self.run_effect(&about, legal, lose.effect());
            }
            W4cRestrict2Effect::SlotsControllerCantBlockWithout { slot, keywords } => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let whose = W4cRestrictWhose::Player(self.obj(x).controller as u8);
                let who = W4cRestrictWho::that(whose, W4cRestrictWhich::WithNone(keywords));
                self.w4rs.turn_rules.push(W4cRestrictTurnRule {
                    rule: W4cRestrictRule::CantBlock(who, W4cRestrictWhom::Anyone),
                    source: (item.source, self.obj(item.source).zcc),
                    p,
                    object: None,
                    ends: W4cRestrictEnds::Turn(self.turn),
                    after_odric: None,
                });
            }
            W4cRestrict2Effect::Reflexive(n) => self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                about: item.about,
                source_zcc: item.source_zcc,
                ..Game::casting(item.source, p)
            }),
            W4cRestrict2Effect::MoveCounter { from, to } => {
                let (Some(a), Some(b)) = (
                    Game::slot_object(item, legal, from),
                    Game::slot_object(item, legal, to),
                ) else {
                    return; // CR 122.5: both have to be there
                };
                let kinds = self.w4rs2_movable(a, b);
                match kinds[..] {
                    [] => {}
                    [k] => self.w4rs2_move_counter(p, a, b, k),
                    _ => {
                        self.w4rs.moving = Some((p, a, b));
                        self.ask(
                            p,
                            Decision::LpPbAsk {
                                source: a,
                                player: p,
                                why: LpPbWhy::W4cRestrictPick(W4cRestrictAsk::CounterToMove),
                            },
                        );
                        if self.has_left(p) {
                            self.w4rs.moving = None; // nobody to ask (CR 800.4a)
                        }
                    }
                }
            }
        }
    }

    fn w4rs2_pump(&mut self, x: ObjId, power: i32, toughness: i32, keywords: Keywords) {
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

    /// The creature one of this lane's triggers is about, if it's still the same object (CR 400.7: its
    /// zone-change count came along as the amount).
    pub(in crate::game) fn w4rs2_event(&self, item: &StackItem) -> Option<ObjId> {
        item.extra
            .filter(|&x| self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc as i32 == item.amount)
    }

    /// `rule` with "that player" and "target opponent" read as the effect resolves; `None` if that
    /// target is illegal.
    pub(in crate::game) fn w4rs2_aim(
        &self,
        item: &StackItem,
        legal: &[bool],
        rule: W4cRestrictRule,
    ) -> Option<W4cRestrictRule> {
        let W4cRestrictRule::MustAttack(who, goal) = rule else {
            return Some(rule);
        };
        let q = match goal {
            W4cRestrictGoal::ThatPlayer => self.that_player(item),
            W4cRestrictGoal::SlotPlayer(n) => match item.targets.get(n as usize) {
                Some(&Chosen::Player(q)) if legal[n as usize] => q,
                _ => return None,
            },
            _ => return Some(rule),
        };
        Some(W4cRestrictRule::MustAttack(who, W4cRestrictGoal::Player(q as u8)))
    }

    // ---- counters ----

    /// The kinds of counters on `a` that `b` can get (CR 122.5: a counter that can't be put there isn't
    /// moved).
    pub(in crate::game) fn w4rs2_movable(&self, a: ObjId, b: ObjId) -> Vec<u8> {
        if a == b || self.cant_have_counters(b) {
            return Vec::new();
        }
        self.w3ch_counters(a)
            .into_iter()
            .map(|e| e.0)
            .filter(|&k| k != 1 || !self.cant_pay_minus_counters_on(b))
            .chain([VOW, DUTY].into_iter().filter(|&k| self.w4rs2_marks(a, k) > 0))
            .collect()
    }

    /// How many vow or duty counters `id` has: one for each restriction made with one, and those moved
    /// on or off since (`W4cRestrictState::marks`).
    fn w4rs2_marks(&self, id: ObjId, k: u8) -> i32 {
        let at = (id, self.obj(id).zcc);
        let made = if k == VOW { &self.vows } else { &self.lpo.duty };
        let made = made.iter().filter(|e| (e.0, e.1) == at).count() as i32;
        let moved = self
            .w4rs
            .marks
            .iter()
            .filter(|m| (m.0, m.1, m.2) == (at.0, at.1, k));
        made + moved.map(|m| m.3).sum::<i32>()
    }

    /// `id` has a vow or duty counter that moved there.
    pub(in crate::game) fn w4rs2_has_moved_mark(&self, id: ObjId) -> bool {
        !self.w4rs.marks.is_empty() && [VOW, DUTY].into_iter().any(|k| self.w4rs2_marks(id, k) > 0)
    }

    /// Moves a vow or duty counter. What it restricts is the creature the spell chose, "for as long as
    /// it has" the counter: with its last one gone that's over for good (CR 611.2b), and the creature
    /// that gets the counter isn't restricted.
    fn w4rs2_move_mark(&mut self, p: PlayerId, a: ObjId, b: ObjId, k: u8) {
        let (za, zb) = (self.obj(a).zcc, self.obj(b).zcc);
        let put = self
            .vorinclex_scale(p, 1)
            .saturating_mul(self.doubling(self.obj(b).controller));
        self.w4rs.marks.push((a, za, k, -1));
        if self.w4rs2_marks(a, k) <= 0 {
            let made = if k == VOW {
                &mut self.vows
            } else {
                &mut self.lpo.duty
            };
            made.retain(|e| (e.0, e.1) != (a, za));
            self.w4rs.marks.retain(|m| (m.0, m.1, m.2) != (a, za, k));
        }
        if put > 0 {
            self.w4rs.marks.push((b, zb, k, put));
            self.counters_placed(p, put);
            self.counter_put_on(b);
        }
    }

    fn w4rs2_move_counter(&mut self, p: PlayerId, a: ObjId, b: ObjId, k: u8) {
        if k == VOW || k == DUTY {
            return self.w4rs2_move_mark(p, a, b, k);
        }
        if self.w3ch_remove(a, k, 1) > 0 {
            self.w3ch_put(p, b, k, 1);
        }
    }

    /// The answer to `W4cRestrictAsk::CounterToMove`, if that was asked.
    pub(in crate::game) fn w4rs2_decide(&mut self, a: Action) -> bool {
        let Action::Mode(k) = a else {
            return false;
        };
        let Some((p, x, y)) = self.w4rs.moving.take() else {
            return false;
        };
        self.w4rs2_move_counter(p, x, y, k);
        if self.decision.is_none() {
            self.continue_resolving();
        }
        true
    }

    // ---- triggers ----

    /// Pushes `x`'s triggers with `when`, about the creature `about`.
    fn w4rs2_fire(&mut self, x: ObjId, when: When, about: ObjId) {
        let before = self.triggered.len();
        self.fire_source(x, when);
        let zcc = self.obj(about).zcc as i32;
        for t in &mut self.triggered[before..] {
            t.extra = Some(about);
            t.amount = zcc;
        }
    }

    /// `p` put one or more counters on the creature `id` (`Game::counter_put_on`, and damage from a
    /// source with infect or wither).
    pub(in crate::game) fn w4rs2_counters_put(&mut self, p: PlayerId, id: ObjId) {
        for x in self.permanents(p).collect::<Vec<_>>() {
            self.w4rs2_fire(x, When::W4cRestrictYouPutCountersOnCreature, id);
        }
    }

    /// The Equipment `e`'s creature `c` was declared as an attacker.
    pub(in crate::game) fn w4rs2_equipped_attacks(&mut self, e: ObjId, c: ObjId) {
        self.w4rs2_fire(e, When::W4cRestrictEquippedCreatureAttacks, c);
    }

    /// Blockers were declared. Flanking (CR 702.25a): once for each creature without flanking that
    /// blocks.
    pub(in crate::game) fn w4rs2_blocks_declared(&mut self) {
        let blocks = self.combat.as_ref().map(|c| c.blocks.clone()).unwrap_or_default();
        for (b, a) in blocks {
            if !self.w4rs2_has_flanking(b) {
                self.w4rs2_fire(a, When::W4cRestrictFlanking, b);
            }
        }
    }

    /// `c` was declared as an attacker (`Game::declare_attacker`).
    pub(in crate::game) fn w4rs2_creature_attacks(&mut self, c: ObjId) {
        let (power, p) = (self.power(c), self.obj(c).controller);
        let walker = self.attacking_planeswalker
            || self
                .combat
                .as_ref()
                .is_some_and(|f| f.at_planeswalker.iter().any(|e| e.0 == c));
        let you = (!walker).then(|| self.defending_player(c));
        for x in self.battlefield.iter().copied().collect::<Vec<_>>() {
            let q = self.obj(x).controller;
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (k, when) in whens.iter().enumerate() {
                let fires = match *when {
                    When::W4cRestrictYourCreatureAttacks(n) => q == p && power <= n,
                    When::W4cRestrictCreatureAttacksYou(n) => you == Some(q) && power >= n,
                    _ => false,
                };
                if !fires || whens[..k].contains(when) {
                    continue; // `fire_source` fires every trigger with this `when`
                }
                let before = self.triggered.len();
                self.w4rs2_fire(x, *when, c);
                for t in &mut self.triggered[before..] {
                    t.about = Some(p);
                }
            }
        }
    }

    /// `c`'s own attack triggers just made (those since `before`) remember the defending player if
    /// their "when you do" needs it: the creature may have left combat by then (CR 508.5).
    pub(in crate::game) fn w4rs2_attack_triggers(&mut self, c: ObjId, before: usize) {
        let q = self.defending_player(c);
        let needs = |e: &Effect| match *e {
            Effect::LaneW3cH(W3cHEffect::MayPayEnergy { then, .. }) => then.iter().any(|x| {
                matches!(
                    x,
                    Effect::LaneW4cRestrict(W4cRestrictEffect::Two(W4cRestrict2Effect::Reflexive(_)))
                )
            }),
            _ => false,
        };
        for i in before..self.triggered.len() {
            let t = &self.triggered[i];
            if t.source == c && self.ability_of(t).effects.iter().any(needs) {
                self.triggered[i].about = Some(q);
            }
        }
    }

    /// The activated ability `item`'s X, counted as it's activated (Agility Bobblehead).
    pub(in crate::game) fn w4rs2_activation_x(&self, item: &mut StackItem) {
        let Some((n, sub)) = self.def_of(item.source).mana_ext.w4c_restrict.activation_x else {
            return;
        };
        if item.kind == StackKind::Activated(n as usize) {
            let x = self
                .permanents(item.controller)
                .filter(|&x| self.has_subtype(x, sub))
                .count();
            item.x = x.min(255) as u8;
        }
    }

    fn w4rs2_has_flanking(&self, x: ObjId) -> bool {
        !self.lost_abilities(x)
            && self
                .def_of(x)
                .triggers
                .iter()
                .any(|t| t.when == When::W4cRestrictFlanking)
    }

    // ---- attacking ----

    /// `id` can't attack `Game::defender`, nor a planeswalker of theirs (Slipstream Eel).
    pub(in crate::game) fn w4rs2_cant_attack_here(&self, id: ObjId) -> bool {
        let q = self.defender();
        self.w4rs_rules(|r| matches!(r, W4cRestrictRule::NeedsDefenderToControl(..)))
            .iter()
            .any(|r| {
                matches!(r.rule, W4cRestrictRule::NeedsDefenderToControl(who, sub)
                    if self.w4rs_in(r, who, id) && !self.permanents(q).any(|x| self.has_subtype(x, sub)))
            })
    }

    /// `id` can't attack player `q` themselves (Alexios: its owner).
    pub(in crate::game) fn w4rs2_cant_attack_player(&self, id: ObjId, q: PlayerId) -> bool {
        self.obj(id).owner == q
            && self.w4rs_any(id, |r| match r {
                W4cRestrictRule::CantAttackOwner(who) => Some(who),
                _ => None,
            })
    }

    /// `id` can attack as though it didn't have defender.
    pub(in crate::game) fn w4rs2_ignores_defender(&self, id: ObjId) -> bool {
        self.w4rs_any(id, |r| match r {
            W4cRestrictRule::IgnoresDefender(who) => Some(who),
            _ => None,
        })
    }

    /// `p` has to attack with at least one creature if able (Seeker of Slaanesh).
    pub(in crate::game) fn w4rs2_one_must_attack(&self, p: PlayerId) -> bool {
        self.w4rs_rules(|r| matches!(r, W4cRestrictRule::OneMustAttack(_)))
            .iter()
            .any(|r| matches!(r.rule, W4cRestrictRule::OneMustAttack(who) if self.w4rs_player(r, who, p)))
    }

    /// Encore's token `c` has to attack player `q` this turn (CR 702.141a; `Game::w3cf_encore_attacks`
    /// says so itself while lane restrict doesn't list the attacks).
    pub(in crate::game) fn w4rs2_encored(&self, p: PlayerId, c: ObjId, q: PlayerId) -> bool {
        let o = self.obj(c);
        o.controller == p
            && o.attacks_turn.0 != self.turn
            && self
                .w3cf
                .encored
                .iter()
                .any(|e| (e.token, e.zcc, e.turn, e.attacks) == (c, o.zcc, self.turn, q))
    }

    // ---- blocking and damage ----

    /// "[These] can't block [those]" (`Game::w4rs_cant_block`).
    pub(in crate::game) fn w4rs2_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        self.w4rs_rules(|r| matches!(r, W4cRestrictRule::CantBlockThese(..)))
            .iter()
            .any(|r| {
                matches!(r.rule, W4cRestrictRule::CantBlockThese(these, those)
                    if self.w4rs_in(r, these, blocker) && self.w4rs_in(r, those, attacker))
            })
    }

    /// The defending player of `attacker` controls the most creatures or is tied for the most.
    pub(in crate::game) fn w4rs2_defender_has_most_creatures(&self, attacker: ObjId) -> bool {
        let n = |q: PlayerId| self.creatures(q).count();
        let theirs = n(self.defending_player(attacker));
        self.seats().into_iter().all(|q| n(q) <= theirs)
    }

    /// `a` attacks its owner or a permanent its owner controls.
    pub(in crate::game) fn w4rs2_attacks_its_owner(&self, a: ObjId) -> bool {
        let walker = self
            .combat
            .as_ref()
            .and_then(|c| c.at_planeswalker.iter().find(|e| e.0 == a));
        let q = match walker {
            Some(&(_, w)) => self.obj(w).controller,
            None => self.defending_player(a),
        };
        self.obj(a).owner == q
    }

    /// Some "blocks it this turn if able" is live.
    pub(in crate::game) fn w4rs2_pairs_live(&self) -> bool {
        self.w4rs.pairs.iter().any(|e| e.4 == self.turn)
    }

    /// How many effects say `b` blocks `a` this turn if able.
    pub(in crate::game) fn w4rs2_pairs(&self, b: ObjId, a: ObjId) -> i64 {
        let pair = (b, self.obj(b).zcc, a, self.obj(a).zcc, self.turn);
        self.w4rs.pairs.iter().filter(|&&e| e == pair).count() as i64
    }

    /// `a` assigns combat damage equal to its toughness (Walking Bulwark).
    pub(in crate::game) fn w4rs2_by_toughness(&self, a: ObjId) -> bool {
        self.w4rs_any(a, |r| match r {
            W4cRestrictRule::AssignsByToughness(who) => Some(who),
            _ => None,
        })
    }

    /// `W4cRestrictHolds::DuringCombat`.
    pub(in crate::game) fn w4rs2_in_combat_phase(&self) -> bool {
        matches!(
            self.step,
            Step::BeginCombat
                | Step::DeclareAttackers
                | Step::DeclareBlockers
                | Step::FirstStrikeDamage
                | Step::CombatDamage
                | Step::EndCombat
        )
    }
}
