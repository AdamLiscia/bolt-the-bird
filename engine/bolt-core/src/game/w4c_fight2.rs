//! Push 4 core, lane fight2: a third helping of attack and block rules, on top of lane restrict's
//! ([`super`], [`super::w4c_restrict2`]) and behind the same flag, `W4cRestrictState::on`.
//!
//! - "Can't attack that player this turn" (`W4cRestrictRule::CantAttackPlayer`), "can't sacrifice those
//!   creatures this turn", "attacks during its controller's next combat phase if able"
//!   (`W4cRestrictEnds::NextCombat`), "that player may draw a card. If they do, ...".
//! - Attack taxes for planeswalkers only (`AttackTaxWalkers`) and for each counter on the attacker
//!   (`AttackTaxPerCounter`); "must be blocked by exactly one creature if able"
//!   (`BlockedByExactlyOne`, in the block solver).
//! - "Choose any number of creatures. They block this turn if able", and a spell cast only before
//!   blockers are declared (`W4cRestrictExt::cast_before_blocks`).
//! - A creature that changes sides as it blocks: what it blocked stays blocked (CR 509.1h).

use super::*;

/// The lane's effects ([`W4cRestrictEffect::Fight2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFight2Effect {
    /// "That player may draw a card" (`Decision::MayDrawCard`); `CantAttackYouIfDrew` comes next.
    ThatPlayerMayDraw,
    /// "If they do, that player can't attack you or permanents you control during their next turn."
    CantAttackYouIfDrew,
    /// Gain control of all creatures the player in this slot controls until end of turn, untap them, and
    /// they gain haste. You can't attack that player or sacrifice those creatures this turn (Call for
    /// Aid).
    BorrowTheirCreatures(u8),
    /// The creature in this slot attacks during its controller's next combat phase if able (Trench
    /// Behemoth).
    AttacksNextCombat(u8),
    /// That rule for this combat only.
    ThisCombat(W4cRestrictRule),
    /// "They can't attack you this combat", they being the active player (Champions of Minas Tirith).
    ActiveCantAttackYouThisCombat,
    /// The player the source enchants creates one of each of these tokens.
    EnchantedPlayerCreates(&'static [usize]),
    /// "Choose any number of creatures. They block this turn if able." (Berserker's Frenzy)
    ChooseCreaturesToBlock,
    /// "Choose left or right. Until your next turn, each player may attack only the nearest opponent in
    /// the last chosen direction and planeswalkers controlled by that opponent." (Teyo)
    ChooseDirection,
    /// The player in this slot gains control of the source; whatever it blocked stays blocked.
    SlotPlayerGainsSource(u8),
}

impl Game {
    pub(in crate::game) fn w4f2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cFight2Effect) {
        let me = item.controller;
        match e {
            W4cFight2Effect::ThatPlayerMayDraw => {
                let q = self.that_player(item);
                self.w4rs.asked_draw = None;
                if !self.players[q].lost {
                    self.w4rs.asked_draw = Some((q, self.draws_this_turn[q]));
                    self.ask(q, Decision::MayDrawCard { source: item.source });
                }
            }
            W4cFight2Effect::CantAttackYouIfDrew => {
                // As The Second Doctor (game/lp_pd.rs).
                if let Some((q, before)) = self.w4rs.asked_draw.take() {
                    if self.draws_this_turn[q] > before {
                        let (turn, until) = (self.turn, self.next_turn_of(q));
                        self.lppd.cant_attack.retain(|e| e.2 >= turn);
                        self.lppd.cant_attack.push((q, me, until));
                    }
                }
            }
            W4cFight2Effect::BorrowTheirCreatures(slot) => {
                let q = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) if legal[slot as usize] => q,
                    _ => return,
                };
                let turn = self.turn;
                let all: Vec<ObjId> = self.creatures(q).collect();
                for &x in &all {
                    let zcc = self.obj(x).zcc;
                    if q != me {
                        self.control_until_eot.push((x, zcc, q));
                        let o = self.obj_mut(x);
                        o.controller = me;
                        o.since_turn = turn; // CR 302.6
                    }
                    self.w4rs.kept.push((x, zcc, me, turn));
                }
                for &x in &all {
                    self.untap_by_effect(x);
                    let zcc = self.obj(x).zcc;
                    self.until_eot.push(Modifier {
                        obj: x,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords: Keywords::HASTE,
                        dies: None,
                    });
                }
                self.w4rs.turn_rules.push(W4cRestrictTurnRule {
                    rule: W4cRestrictRule::CantAttackPlayer(W4cRestrictWho::YOURS, q as u8),
                    source: (item.source, self.obj(item.source).zcc),
                    p: me,
                    object: None,
                    ends: W4cRestrictEnds::Turn(turn),
                    after_odric: None,
                });
            }
            W4cFight2Effect::AttacksNextCombat(slot) => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                self.w4rs.turn_rules.push(W4cRestrictTurnRule {
                    rule: W4cRestrictRule::MustAttack(W4cRestrictWho::THIS, W4cRestrictGoal::Any),
                    source: (item.source, self.obj(item.source).zcc),
                    p: me,
                    object: Some((x, self.obj(x).zcc)),
                    ends: W4cRestrictEnds::NextCombat,
                    after_odric: None,
                });
            }
            W4cFight2Effect::ThisCombat(rule) => self.w4rs_this_combat(item, rule, item.source),
            W4cFight2Effect::ActiveCantAttackYouThisCombat => {
                let theirs = W4cRestrictWho::all(W4cRestrictWhose::Player(self.active as u8));
                let rule = W4cRestrictRule::CantAttackPlayer(theirs, me as u8);
                self.w4rs_this_combat(item, rule, item.source);
            }
            W4cFight2Effect::EnchantedPlayerCreates(defs) => {
                let x = item.source;
                let here = item.source_zcc.is_none_or(|z| self.obj(x).zcc == z);
                let now = self.obj(x).enchanted_player.filter(|_| here);
                // Gone already: the player it enchanted last (CR 608.2h).
                let last = self.w4rs.enchanted.iter().find(|e| e.0 == x).map(|e| e.1);
                if let Some(q) = now.or(last).filter(|&q| !self.has_left(q)) {
                    for &def in defs {
                        self.create_token(q, def);
                    }
                }
            }
            W4cFight2Effect::ChooseCreaturesToBlock => {
                self.w4rs.picking = Some((me, item.source, Vec::new()));
                self.w4f2_ask_creature();
            }
            W4cFight2Effect::ChooseDirection => {
                let source = item.source;
                let zcc = item.source_zcc.unwrap_or(self.obj(source).zcc);
                self.w4rs.turning = Some((me, source, zcc));
                if self.n_players() == 2 || self.has_left(me) {
                    self.w4f2_turned(false); // both ways are the one opponent
                    return;
                }
                let why = LpPbWhy::W4cRestrictPick(W4cRestrictAsk::LeftOrRight);
                self.ask(
                    me,
                    Decision::LpPbAsk {
                        source,
                        player: me,
                        why,
                    },
                );
            }
            W4cFight2Effect::SlotPlayerGainsSource(slot) => {
                let q = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) if legal[slot as usize] => q,
                    _ => return,
                };
                let x = item.source;
                if item.source_zcc.is_some_and(|z| self.obj(x).zcc != z) {
                    return; // another object now (CR 400.7)
                }
                let blocked: Vec<ObjId> = self.combat.as_ref().map_or(Vec::new(), |c| {
                    c.blocks.iter().filter(|b| b.0 == x).map(|b| b.1).collect()
                });
                if self.lppd_give_control(x, q) {
                    if let Some(c) = self.combat.as_mut() {
                        c.w4f2_blocked.extend(blocked);
                    }
                }
            }
        }
    }

    // ---- left or right ----

    fn w4f2_turned(&mut self, right: bool) {
        let Some((p, source, zcc)) = self.w4rs.turning.take() else {
            return;
        };
        // "The last chosen direction": this one instead of the same permanent's earlier choice.
        self.w4rs.turn_rules.retain(|t| {
            !(t.source == (source, zcc) && matches!(t.rule, W4cRestrictRule::AttackNearestOnly(_)))
        });
        self.w4rs.turn_rules.push(W4cRestrictTurnRule {
            rule: W4cRestrictRule::AttackNearestOnly(right),
            source: (source, zcc),
            p,
            object: None,
            ends: W4cRestrictEnds::NextTurnOf(p),
            after_odric: None,
        });
    }

    /// The directions players may attack in now, one for each such effect (`true`: right).
    pub(in crate::game) fn w4f2_directions(&self) -> Vec<bool> {
        self.w4rs_rules(|r| matches!(r, W4cRestrictRule::AttackNearestOnly(_)))
            .iter()
            .map(|r| r.rule == W4cRestrictRule::AttackNearestOnly(true))
            .collect()
    }

    // ---- "choose any number of creatures" ----

    /// The creatures left to pick, and `No` to stop.
    pub(in crate::game) fn w4f2_pickable(&self) -> Vec<Action> {
        let Some((_, _, picked)) = &self.w4rs.picking else {
            return vec![Action::No];
        };
        self.battlefield
            .iter()
            .copied()
            .filter(|&x| self.types_of(x).creature && !self.phased_out_now(x) && !picked.contains(&x))
            .map(Action::Pick)
            .chain([Action::No])
            .collect()
    }

    fn w4f2_ask_creature(&mut self) {
        let Some((p, source, _)) = self.w4rs.picking else {
            return;
        };
        if self.has_left(p) || self.w4f2_pickable().len() == 1 {
            return self.w4f2_picked();
        }
        let why = LpPbWhy::W4cRestrictPick(W4cRestrictAsk::CreaturesToBlock);
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why,
            },
        );
    }

    /// Those picked block this turn if able.
    fn w4f2_picked(&mut self) {
        let Some((p, source, picked)) = self.w4rs.picking.take() else {
            return;
        };
        for x in picked {
            self.w4rs.turn_rules.push(W4cRestrictTurnRule {
                rule: W4cRestrictRule::MustBlock(W4cRestrictWho::THIS),
                source: (source, self.obj(source).zcc),
                p,
                object: Some((x, self.obj(x).zcc)),
                ends: W4cRestrictEnds::Turn(self.turn),
                after_odric: None,
            });
        }
    }

    /// The answer to `W4cRestrictAsk::LeftOrRight` or `CreaturesToBlock`, if that was asked.
    pub(in crate::game) fn w4f2_decide(&mut self, a: Action) -> bool {
        if self.w4rs.turning.is_some() {
            self.w4f2_turned(a == Action::No); // Teyo
            if self.decision.is_none() {
                self.continue_resolving();
            }
            return true;
        }
        let Some((_, _, picked)) = self.w4rs.picking.as_mut() else {
            return false;
        };
        match a {
            Action::Pick(x) => {
                picked.push(x);
                self.w4f2_ask_creature();
            }
            Action::No => self.w4f2_picked(),
            _ => return false,
        }
        if self.decision.is_none() {
            self.continue_resolving();
        }
        true
    }

    // ---- casting only before blockers ----

    /// "Cast this spell only before combat or during combat before blockers are declared": with several
    /// combat phases, only the turn's first one counts.
    pub(in crate::game) fn w4f2_too_late(&self, c: ObjId) -> bool {
        self.def_of(c).mana_ext.w4c_restrict.cast_before_blocks
            && !match self.step {
                Step::Untap | Step::Upkeep | Step::Draw | Step::Main1 => self.combats_this_turn == 0,
                Step::BeginCombat | Step::DeclareAttackers => self.combats_this_turn <= 1,
                _ => false,
            }
    }

    pub(in crate::game) fn w4f2_drop_late(&self, v: &mut Vec<Action>) {
        v.retain(|a| match *a {
            Action::Cast(c)
            | Action::CastKicked(c)
            | Action::CastWith(c, _)
            | Action::CastFlashback(c)
            | Action::CastAlternative(c)
            | Action::CastX(c, _)
            | Action::CastFromGraveyard(c)
            | Action::CastFromGraveyardAs(c, _)
            | Action::CastHarmonize(c, _) => !self.w4f2_too_late(c),
            _ => true,
        });
    }

    // ---- attack taxes ----

    pub(in crate::game) fn w4f2_walker_tax(&self, defender: PlayerId) -> u32 {
        self.w4rs_rules(|r| matches!(r, W4cRestrictRule::AttackTaxWalkers(_)))
            .iter()
            .filter(|r| r.p == defender)
            .map(|r| match r.rule {
                W4cRestrictRule::AttackTaxWalkers(n) => n as u32,
                _ => 0,
            })
            .sum()
    }

    /// What `c` itself has to pay to attack `q` or a planeswalker `q` controls.
    pub(in crate::game) fn w4f2_creature_tax(&self, c: ObjId, q: PlayerId) -> u32 {
        let rules = self
            .w4rs_rules(|r| matches!(r, W4cRestrictRule::AttackTaxPerCounter(_)))
            .iter()
            .filter(|r| {
                r.p == q
                    && matches!(r.rule, W4cRestrictRule::AttackTaxPerCounter(who) if self.w4rs_in(r, who, c))
            })
            .count() as u32;
        if rules == 0 {
            return 0;
        }
        rules * self.w4f2_counters(c)
    }

    /// The counters on `id`, all kinds, the ones only some lanes keep included.
    fn w4f2_counters(&self, id: ObjId) -> u32 {
        let zcc = self.obj(id).zcc;
        let listed: i32 = self.w3ch_counters(id).iter().map(|k| k.1.max(0)).sum();
        let vows = self.vows.iter().filter(|e| (e.0, e.1) == (id, zcc)).count();
        let duty = self.lpo.duty.iter().filter(|e| (e.0, e.1) == (id, zcc)).count();
        listed as u32 + (vows + duty) as u32
    }

    /// `tax` with `c`'s own, as it's declared attacking `Game::defender` (not a battle).
    pub(in crate::game) fn w4f2_taxed(&self, c: ObjId, mut tax: ManaCost) -> ManaCost {
        if !self.attacking_battle {
            let own = self.w4f2_creature_tax(c, self.defender());
            tax.generic = (tax.generic as u32 + own).min(u8::MAX as u32) as u8;
        }
        tax
    }

    /// `Game::attack_tax_payable` with `own` more to pay.
    pub(in crate::game) fn w4f2_payable(&self, p: PlayerId, own: u32, at_planeswalker: bool) -> bool {
        if !self.g5_life_tax_payable(p) {
            return false;
        }
        let mut cost = self.attack_tax_cost(p, at_planeswalker);
        cost.generic = (cost.generic as u32 + own).min(u8::MAX as u32) as u8;
        let pips = self.lptax_attack_pips(p, at_planeswalker);
        if pips > 0 {
            return self.lptax_pips_payable(p, cost.generic, 0, 0, pips);
        }
        self.can_pay(p, &cost, None)
    }

    // ---- the rest ----

    /// How many effects say attacker `a` must be blocked by exactly one creature.
    pub(in crate::game) fn w4f2_exactly_one(&self, a: ObjId) -> i64 {
        self.w4rs_rules(|r| matches!(r, W4cRestrictRule::BlockedByExactlyOne(_)))
            .iter()
            .filter(
                |r| matches!(r.rule, W4cRestrictRule::BlockedByExactlyOne(who) if self.w4rs_in(r, who, a)),
            )
            .count() as i64
    }

    pub(in crate::game) fn w4f2_enchants_active(&self, x: ObjId) -> bool {
        let last = self.w4rs.enchanted.iter().find(|e| e.0 == x).map(|e| e.1);
        self.obj(x).enchanted_player.or(last) == Some(self.active)
    }

    /// `id` leaves the battlefield: remembers the player it enchanted.
    pub(in crate::game) fn w4f2_left(&mut self, id: ObjId) {
        if let Some(q) = self.obj(id).enchanted_player {
            self.w4rs.enchanted.retain(|e| e.0 != id);
            self.w4rs.enchanted.push((id, q));
        }
    }

    /// A combat phase begins (`Game::combats_this_turn` is counted already): "its controller's next
    /// combat phase" is this one for the active player's creatures.
    pub(in crate::game) fn w4f2_combat_began(&mut self) {
        let now = W4cRestrictEnds::Combat(self.turn, self.combats_this_turn);
        let mut rules = std::mem::take(&mut self.w4rs.turn_rules);
        for t in &mut rules {
            if t.ends != W4cRestrictEnds::NextCombat {
                continue;
            }
            if let Some((x, z)) = t.object {
                if self.obj(x).zcc == z && self.obj(x).controller == self.active {
                    t.ends = now;
                }
            }
        }
        self.w4rs.turn_rules = rules;
    }

    /// Its controller can't sacrifice `id` this turn (`Game::unsacrificeable`).
    pub(in crate::game) fn w4f2_unsacrificeable(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        self.w4rs.kept.contains(&(id, o.zcc, o.controller, self.turn))
    }
}
