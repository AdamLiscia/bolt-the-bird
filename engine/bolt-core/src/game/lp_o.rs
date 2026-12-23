//! Lane O, RuricMo's goad deck (NL 1602, Nelly Borca, Impulsive Accuser): the pieces its cards
//! need. Each is reached only through these cards' flags, effects, triggers and state, so every
//! other card plays as before.
//!
//! - Suspect (CR 701.60): `LpOState::suspected`; a suspected creature has menace
//!   (`Game::keywords`) and can't block (`Game::can_block`) for as long as it's suspected.
//! - Goad that lasts (CR 701.38): Hot Pursuit's "as long as this enchantment remains on the
//!   battlefield" (`LpOState::goaded_while`) and Immortal Obligation's duty counter
//!   (`LpOState::duty`), read by `Game::is_goaded`. Two players: a goaded creature attacks each
//!   combat if able.
//! - Attack restrictions ("can't attack you or planeswalkers you control"; two players: it can't
//!   attack at all): Vow of Duty and Vow of Lightning (`LpOExt::enchanted_cant_attack_you`), Rite
//!   of the Raging Storm (`LpOExt::named_cant_attack_you`), Orzhov Advokist
//!   (`LpOState::cant_attack_until`) and the duty counter, in `Game::attack_candidates`.
//! - Damage: Fiendish Duo's doubling (`LpOExt::doubles_any_damage_to_opponents`, in
//!   `Game::damage_doubling`), Gideon's Sacrifice's redirection (`LpOState::redirect`), Take the
//!   Bait's and Comeuppance's prevention (`LpOState::prevent_combat`, `LpOState::comeuppance`),
//!   "whenever you're dealt damage" (Darien) and the creatures that dealt damage to a player this
//!   turn (Otherworldly Escort), all in `Game::deal_damage`.
//! - Trouble in Pairs: an opponent's extra turn is skipped (`Game::begin_next_turn`).

use super::*;
use crate::effect::LpOEffect;

/// Lane O's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpOState {
    /// Suspected creatures: (creature, zcc).
    pub suspected: Vec<(ObjId, u32)>,
    /// Hot Pursuit: (creature, zcc, the enchantment, its zcc): goaded while the enchantment remains.
    pub goaded_while: Vec<(ObjId, u32, ObjId, u32)>,
    /// Orzhov Advokist: (attacking player, protected player, the protected player's next turn):
    /// creatures the first controls can't attack the second until then.
    pub cant_attack_until: Vec<(PlayerId, PlayerId, u32)>,
    /// Immortal Obligation: (creature, zcc, the player who returned it): while it has its duty
    /// counter it's goaded, can't attack that player and can't block creatures they control.
    pub duty: Vec<(ObjId, u32, PlayerId)>,
    /// Creatures that dealt damage to a player: (creature, zcc, the player, the turn).
    pub dealt_damage_to: Vec<(ObjId, u32, PlayerId, u32)>,
    /// Gideon's Sacrifice: (player, permanent, its zcc, turn), as lane E's Saving Grace, but the
    /// permanent may be a planeswalker.
    pub redirect: Vec<(PlayerId, ObjId, u32, u32)>,
    /// Prisoner's Dilemma, more than two players: each opponent's secret choice so far
    /// (player, chose silence).
    pub dilemma: Vec<(PlayerId, bool)>,
    /// Take the Bait: (player, turn): combat damage to them and their planeswalkers is prevented.
    pub prevent_combat: Vec<(PlayerId, u32)>,
    /// Comeuppance: (player, the Comeuppance card, turn).
    pub comeuppance: Vec<(PlayerId, ObjId, u32)>,
    /// Otherworldly Escort returned this way: (permanent, zcc): a Spirit Detective.
    pub spirit_detectives: Vec<(ObjId, u32)>,
    /// Cloaked permanents: (permanent, zcc): ward {2} while face down.
    pub cloaked: Vec<(ObjId, u32)>,
    /// Lands that entered under each player's control: (turn, count) (Smuggler's Share).
    pub lands_entered: Seats<(u32, u32)>,
}

impl Game {
    pub(super) fn lpo_effect(&mut self, item: &StackItem, legal: &[bool], e: LpOEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpOEffect::Suspect(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    self.lpo_suspect(id);
                }
            }
            LpOEffect::GoadAllSuspected => {
                let until = self.next_turn_of(p);
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.lpo_suspected(c))
                    .collect();
                for c in all {
                    let zcc = self.obj(c).zcc;
                    self.goaded.push((c, zcc, until, p));
                }
            }
            LpOEffect::SuspectAndGoadWhileSource(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone != Zone::Battlefield {
                        return;
                    }
                    self.lpo_suspect(id);
                    if self.obj(src).zone == Zone::Battlefield {
                        let (z, sz) = (self.obj(id).zcc, self.obj(src).zcc);
                        self.lpo.goaded_while.push((id, z, src, sz));
                    }
                }
            }
            LpOEffect::EachPlayerMayPutTwoCounters { goad } => {
                let next = self.chain_begin(p);
                self.lpo_ask_counters(p, p, next, goad);
            }
            LpOEffect::GoadSlotCountersEqualPower(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Battlefield {
                        let (zcc, until) = (self.obj(id).zcc, self.next_turn_of(p));
                        self.goaded.push((id, zcc, until, p));
                        let x = self.power(id).max(0);
                        if x > 0 && self.obj(src).zone == Zone::Battlefield {
                            self.add_counters(src, x);
                        }
                    }
                }
            }
            LpOEffect::DoubleStrikeCounterAndGoad(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    self.lpo_double_strike_counter_and_goad(p, &[id]);
                }
            }
            LpOEffect::DoubleStrikeCounterAndGoadEach => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature)
                    .collect();
                self.lpo_double_strike_counter_and_goad(p, &all);
            }
            LpOEffect::DestroyAllUnenchantedNoRegen => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature && !self.lpo_enchanted(c))
                    .collect();
                self.w4bugs18_destroy_all(all, false);
            }
            LpOEffect::RemoveFromCombat(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if let Some(c) = self.combat.as_mut() {
                        c.attackers.retain(|&a| a != id);
                        c.blocks.retain(|&(b, a)| a != id && b != id);
                        c.at_planeswalker.retain(|&(a, _)| a != id);
                    }
                }
            }
            LpOEffect::ExileEnchanted => {
                let o = self.obj(src);
                if o.zone != Zone::Battlefield {
                    return;
                }
                if let Some((c, z)) = o.attached_to {
                    if self.obj(c).zone == Zone::Battlefield && self.obj(c).zcc == z {
                        self.move_to(c, Zone::Exile);
                    }
                }
            }
            LpOEffect::ExtraDealsOneToItsController => {
                if let Some(c) = item.extra {
                    // The amount is its zone-change count as it attacked. Once it has left, its last
                    // controller (CR 608.2h).
                    let q = self.w4c_lastpower_controller(c, Some(item.amount as u32));
                    self.deal_damage(c, Target::Player(q), 1);
                }
            }
            LpOEffect::RedirectToChosenThisTurn => {
                let options = self.lpo_redirect_options(p);
                if !options.is_empty() {
                    self.ask(p, Decision::LpOChoosePermanentForDamage);
                }
            }
            LpOEffect::ReturnWithDutyCounter(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Graveyard && self.types_of(id).creature {
                        let owner = self.obj(id).owner;
                        self.move_to_under(id, owner);
                        if self.obj(id).zone == Zone::Battlefield {
                            let zcc = self.obj(id).zcc;
                            self.lpo.duty.push((id, zcc, p));
                        }
                    }
                }
            }
            LpOEffect::PrisonersDilemma => {
                // Each opponent secretly chooses, in turn order (the choices aren't shown).
                self.lpo.dilemma.clear();
                let voters: Vec<PlayerId> = self.opponents(p).collect();
                self.mpmd_open(src, voters); // hidden until revealed together (game/mp_md.rs)
                let first = self.chain_begin(p).unwrap_or(p);
                self.ask(first, Decision::LpOSilenceOrSnitch { caster: p, card: src });
            }
            LpOEffect::PreventCombatDamageUntapGoadAttackers => {
                let turn = self.turn;
                self.lpo.prevent_combat.push((p, turn));
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                let until = self.next_turn_of(p);
                for a in attackers {
                    self.untap_by_effect(a);
                    let zcc = self.obj(a).zcc;
                    self.goaded.push((a, zcc, until, p));
                }
            }
            LpOEffect::Comeuppance => {
                let turn = self.turn;
                self.lpo.comeuppance.push((p, src, turn));
            }
            LpOEffect::ReturnAsSpiritDetective => {
                let o = self.obj(src);
                if o.zone != Zone::Graveyard || o.last_subtypes.contains(&"Spirit") {
                    return;
                }
                let owner = o.owner;
                self.move_to_under(src, owner);
                if self.obj(src).zone == Zone::Battlefield {
                    let o = self.obj_mut(src);
                    o.kind_counters = 4; // charge counters
                                         // Kept as the override too, so it's remembered as a Spirit when it leaves.
                    o.subtype_override = Some("Spirit");
                    let zcc = o.zcc;
                    self.lpo.spirit_detectives.push((src, zcc));
                }
            }
            LpOEffect::SmugglersShare { def } => {
                // For each opponent who drew two or more / had two or more lands enter.
                for q in self.opponents(p) {
                    if self.draws_this_turn[q] >= 2 {
                        self.draw(p);
                    }
                }
                for q in self.opponents(p) {
                    let (t, n) = self.lpo.lands_entered[q];
                    if t == self.turn && n >= 2 {
                        self.create_token(p, def);
                    }
                }
            }
            LpOEffect::GrantYourAttackersEot(keywords) => {
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                for id in attackers {
                    if self.obj(id).controller != p || self.obj(id).zone != Zone::Battlefield {
                        continue;
                    }
                    let zcc = self.obj(id).zcc;
                    self.until_eot.push(Modifier {
                        obj: id,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords,
                        dies: None,
                    });
                }
            }
            LpOEffect::CloakTop => {
                if let Some(&c) = self.players[p].library.last() {
                    self.manifest(p, c);
                    if self.obj(c).zone == Zone::Battlefield {
                        let zcc = self.obj(c).zcc;
                        self.lpo.cloaked.push((c, zcc));
                    }
                }
            }
            LpOEffect::GoldForYouAndAttackingOpponent { def } => {
                self.create_token(p, def);
                // "Each opponent attacking that player does the same": the attacking player, if
                // they're your opponent.
                if self.active != p {
                    let a = self.active;
                    self.create_token(a, def);
                }
            }
        }
    }

    fn lpo_suspect(&mut self, id: ObjId) {
        if self.obj(id).zone == Zone::Battlefield && !self.lpo_suspected(id) {
            let zcc = self.obj(id).zcc;
            self.lpo.suspected.push((id, zcc));
        }
    }

    /// Whether `id` is suspected now (CR 701.60).
    pub fn lpo_suspected(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield && self.lpo.suspected.iter().any(|&(x, z)| x == id && z == o.zcc)
    }

    /// Hot Pursuit's and Immortal Obligation's goad (`Game::is_goaded`).
    pub(super) fn lpo_goaded(&self, id: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.lpo.goaded_while.iter().any(|&(x, z, s, sz)| {
            x == id && z == zcc && self.obj(s).zone == Zone::Battlefield && self.obj(s).zcc == sz
        }) || self.lpo_duty_player(id).is_some()
    }

    /// The player whose duty counter `id` carries (Immortal Obligation), while it's on the
    /// battlefield as that object.
    fn lpo_duty_player(&self, id: ObjId) -> Option<PlayerId> {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return None;
        }
        self.lpo
            .duty
            .iter()
            .find(|&&(x, z, _)| x == id && z == o.zcc)
            .map(|e| e.2)
    }

    /// Whether `id` can't attack (its only defenders are its controller's opponent and their
    /// planeswalkers) because of a lane O restriction.
    pub(super) fn lpo_cant_attack(&self, id: ObjId) -> bool {
        let p = self.obj(id).controller;
        let defender = self.defender_of(p);
        if self.lpo_duty_player(id) == Some(defender) {
            return true;
        }
        let turn = self.turn;
        if self
            .lpo
            .cant_attack_until
            .iter()
            .any(|&(a, d, until)| a == p && d == defender && turn < until)
        {
            return true;
        }
        let zcc = self.obj(id).zcc;
        let name = &self.def_of(id).name;
        self.permanents(defender).any(|x| {
            let d = &self.def_of(x).lp_o;
            if self.lost_abilities(x) {
                return false;
            }
            (d.enchanted_cant_attack_you && self.obj(x).attached_to == Some((id, zcc)))
                || d.named_cant_attack_you.is_some_and(|n| n == name)
        })
    }

    /// Whether `blocker` can't block `attacker` because of a lane O rule: suspected creatures
    /// can't block; a creature with a duty counter can't block creatures that player controls.
    pub(super) fn lpo_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        if self.lpo_suspected(blocker) {
            return true;
        }
        self.lpo_duty_player(blocker) == Some(self.obj(attacker).controller)
    }

    /// Whether `c` is enchanted (an Aura is attached to it).
    fn lpo_enchanted(&self, c: ObjId) -> bool {
        let zcc = self.obj(c).zcc;
        self.battlefield.iter().any(|&a| {
            self.obj(a).attached_to == Some((c, zcc))
                && (self.def_of(a).aura || self.def_of(a).reanimating_aura || self.has_subtype(a, "Aura"))
        })
    }

    fn lpo_double_strike_counter_and_goad(&mut self, p: PlayerId, ids: &[ObjId]) {
        let until = self.next_turn_of(p);
        for &id in ids {
            if self.obj(id).zone != Zone::Battlefield {
                continue;
            }
            let o = self.obj_mut(id);
            o.keyword_counters = o.keyword_counters.with(Keywords::DOUBLE_STRIKE);
            self.counters_placed(p, 1);
            self.counter_put_on(id);
            let zcc = self.obj(id).zcc;
            self.goaded.push((id, zcc, until, p));
        }
    }

    /// Asks `voter` whether to put two +1/+1 counters on a creature they control (if they have
    /// one); otherwise moves on to `next`.
    fn lpo_ask_counters(&mut self, src: PlayerId, voter: PlayerId, next: Option<PlayerId>, goad: bool) {
        if self.creatures(voter).next().is_some() {
            self.ask(
                voter,
                Decision::LpOPutTwoCounters {
                    controller: src,
                    voter,
                    next,
                    goad,
                },
            );
        } else if let Some(n) = next {
            let after = self.chain_after(n);
            self.lpo_ask_counters(src, n, after, goad);
        }
    }

    /// Gideon's Sacrifice's choices: creatures and planeswalkers `p` controls.
    fn lpo_redirect_options(&self, p: PlayerId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| self.types_of(x).creature || self.types_of(x).planeswalker)
            .collect()
    }

    pub(super) fn lpo_answers(&self, p: PlayerId, d: &Decision) -> Vec<Action> {
        match d {
            Decision::LpOPutTwoCounters { voter, .. } => {
                let mut v: Vec<Action> = self.creatures(*voter).map(Action::Pick).collect();
                v.push(Action::No);
                v
            }
            Decision::LpOChoosePermanentForDamage => self
                .lpo_redirect_options(p)
                .into_iter()
                .map(Action::Pick)
                .collect(),
            Decision::LpOSilenceOrSnitch { .. } => vec![Action::Yes, Action::No],
            _ => Vec::new(),
        }
    }

    pub(super) fn lpo_decide(&mut self, p: PlayerId, d: Decision, a: Action) {
        match (d, a) {
            (
                Decision::LpOPutTwoCounters {
                    controller,
                    voter,
                    next,
                    goad,
                },
                a,
            ) => {
                if let Action::Pick(c) = a {
                    self.add_counters(c, 2);
                    if goad {
                        let (zcc, until) = (self.obj(c).zcc, self.next_turn_of(controller));
                        self.goaded.push((c, zcc, until, controller));
                    } else if voter != controller {
                        // Orzhov Advokist: that player's creatures can't attack you until your
                        // next turn (yours never could).
                        let until = self.next_turn_of(controller);
                        self.lpo.cant_attack_until.push((voter, controller, until));
                    }
                }
                if let Some(n) = next {
                    let after = self.chain_after(n);
                    self.lpo_ask_counters(controller, n, after, goad);
                }
            }
            (Decision::LpOChoosePermanentForDamage, Action::Pick(c)) => {
                let (zcc, turn) = (self.obj(c).zcc, self.turn);
                self.lpo.redirect.retain(|r| r.3 == turn);
                self.lpo.redirect.push((p, c, zcc, turn));
            }
            (Decision::LpOSilenceOrSnitch { caster, card }, a) => {
                let word = if a == Action::Yes { "silence" } else { "snitch" };
                self.mpmd_voted(p, SecretChoice::Word(word));
                if self.n_players() == 2 {
                    self.mpmd_reveal();
                    // Two players: silence is 4 damage, snitch 8.
                    let n = if a == Action::Yes { 4 } else { 8 };
                    self.deal_damage(card, Target::Player(p), n);
                    return;
                }
                self.lpo.dilemma.push((p, a == Action::Yes));
                if let Some(n) = self.chain_after(p) {
                    self.ask(n, Decision::LpOSilenceOrSnitch { caster, card });
                    return;
                }
                // All silence: 4 to each; all snitch: 8 to each; else 12 to each who chose silence.
                self.mpmd_reveal();
                let all = std::mem::take(&mut self.lpo.dilemma);
                let silent = all.iter().filter(|e| e.1).count();
                for (q, s) in all.iter().copied() {
                    let n = if silent == all.len() {
                        4
                    } else if silent == 0 {
                        8
                    } else if s {
                        12
                    } else {
                        0
                    };
                    if n > 0 && !self.has_left(q) {
                        self.deal_damage(card, Target::Player(q), n);
                    }
                }
            }
            (d, a) => unreachable!("legal action {a:?} unhandled for {d:?}"),
        }
    }

    /// Vengeful Ancestor: the attacker `c` was just declared; if it's goaded, each "Whenever a
    /// goaded creature attacks" ability triggers (the attacker in `extra`).
    pub(super) fn lpo_attacker_declared(&mut self, c: ObjId) {
        if !self.is_goaded(c) {
            return;
        }
        let watchers: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| !self.lost_abilities(x))
            .collect();
        for x in watchers {
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (k, w) in whens.into_iter().enumerate() {
                if w == When::LpOGoadedCreatureAttacks {
                    let q = self.obj(x).controller;
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(k),
                        extra: Some(c),
                        amount: self.obj(c).zcc as i32,
                        ..Game::casting(x, q)
                    });
                }
            }
        }
    }

    /// The player attacker `x` is attacking, if it's attacking a player rather than a planeswalker
    /// or battle (CR 506.2, 508.1b).
    pub(super) fn lpo_attacked_player(&self, x: ObjId) -> Option<PlayerId> {
        let c = self.combat.as_ref()?;
        if !c.attackers.contains(&x) || c.at_planeswalker.iter().any(|e| e.0 == x) {
            return None;
        }
        if self.multi_combat_now() {
            c.attacked.iter().find(|e| e.0 == x).map(|e| e.1)
        } else {
            Some(self.defender())
        }
    }

    /// Curse of Opulence: attackers were declared. A player is attacked only by creatures
    /// attacking them, not their planeswalkers (CR 506.2; the curse's ruling).
    pub(super) fn lpo_attacks_declared(&mut self) {
        let defenders: Vec<PlayerId> = match self.combat.as_ref() {
            Some(c) => c
                .attackers
                .iter()
                .filter_map(|&a| self.lpo_attacked_player(a))
                .collect(),
            None => Vec::new(),
        };
        let curses: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| {
                self.obj(x)
                    .enchanted_player
                    .is_some_and(|q| defenders.contains(&q))
                    && !self.lost_abilities(x)
            })
            .collect();
        for x in curses {
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (k, w) in whens.into_iter().enumerate() {
                if w == When::LpOEnchantedPlayerAttacked {
                    let q = self.obj(x).controller;
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(k),
                        ..Game::casting(x, q)
                    });
                }
            }
        }
    }

    /// Gideon's Sacrifice: where damage that would be dealt to `target` goes instead.
    pub(super) fn lpo_redirect(&self, target: Target) -> Target {
        if self.lpo.redirect.is_empty() {
            return target;
        }
        let (who, already) = match target {
            Target::Player(p) => (p, None),
            Target::Object(id) => {
                if self.obj(id).zone != Zone::Battlefield {
                    return target;
                }
                (self.obj(id).controller, Some(id))
            }
        };
        let turn = self.turn;
        self.lpo
            .redirect
            .iter()
            .find(|r| {
                let o = self.obj(r.1);
                r.0 == who
                    && r.3 == turn
                    && Some(r.1) != already
                    && o.zone == Zone::Battlefield
                    && o.zcc == r.2
                    && o.controller == who
            })
            .map_or(target, |r| Target::Object(r.1))
    }

    /// Take the Bait's and Comeuppance's prevention of `amount` damage from `source` to `target`;
    /// Comeuppance deals the prevented damage back. Whether it was prevented.
    pub(super) fn lpo_prevents(&mut self, source: ObjId, target: Target, amount: i32) -> bool {
        if self.lpo.prevent_combat.is_empty() && self.lpo.comeuppance.is_empty() {
            return false;
        }
        let who = match target {
            Target::Player(p) => p,
            Target::Object(id) if self.types_of(id).planeswalker && !self.types_of(id).creature => {
                self.obj(id).controller
            }
            Target::Object(_) => return false,
        };
        let turn = self.turn;
        if self.in_combat_damage && self.lpo.prevent_combat.contains(&(who, turn)) {
            return true;
        }
        if self.w4lk_controller(source) == who {
            return false;
        }
        let Some(&(_, card, _)) = self.lpo.comeuppance.iter().find(|e| e.0 == who && e.2 == turn) else {
            return false;
        };
        if self.w4lk_from(source).is_some_and(|e| e.deals.types.creature) {
            return true; // that creature is gone: nothing to deal it to
        }
        // "Comeuppance deals that much damage to that creature" / "to the source's controller":
        // dealt now, as part of the prevention, and not as combat damage.
        let to = if self.types_of(source).creature && self.obj(source).zone == Zone::Battlefield {
            Target::Object(source)
        } else {
            Target::Player(self.w4lk_controller(source))
        };
        let combat = std::mem::replace(&mut self.in_combat_damage, false);
        self.deal_damage(card, to, amount);
        self.in_combat_damage = combat;
        true
    }

    /// Fiendish Duo: damage to a player is doubled once for each Duo their opponent controls.
    pub(super) fn lpo_duo_doubling(&self, target: Target) -> i32 {
        let Target::Player(p) = target else {
            return 1;
        };
        let n = self
            .opponents_permanents(p)
            .filter(|&x| self.def_of(x).lp_o.doubles_any_damage_to_opponents && !self.lost_abilities(x))
            .count();
        1 << n.min(10)
    }

    /// `source` dealt `amount` (> 0) damage to player `p`: remembered (Otherworldly Escort), and
    /// "Whenever you're dealt damage" triggers (Darien, King of Kjeldor).
    pub(super) fn lpo_player_dealt_damage(&mut self, source: ObjId, p: PlayerId, amount: i32) {
        let turn = self.turn;
        if self.w4lk_types(source).creature {
            let zcc = self.w4lk_zcc(source);
            self.lpo.dealt_damage_to.retain(|e| e.3 == turn);
            self.lpo.dealt_damage_to.push((source, zcc, p, turn));
        }
        let before = self.triggered.len();
        self.fire(p, When::LpOYoureDealtDamage, None);
        for t in &mut self.triggered[before..] {
            t.amount = amount;
        }
    }

    /// The lane O target words (`Filter::lpo_*`) for `x`, chosen by `p`.
    pub(super) fn lpo_target_ok(&self, f: &Filter, p: PlayerId, x: ObjId) -> bool {
        if f.lpo_attacking_or_blocking {
            let in_combat = self
                .combat
                .as_ref()
                .is_some_and(|c| c.attackers.contains(&x) || c.blocks.iter().any(|&(b, _)| b == x));
            if !in_combat {
                return false;
            }
        }
        if f.lpo_attacking_you && self.lpo_attacked_player(x) != Some(p) {
            return false;
        }
        if f.lpo_dealt_damage_to_you_this_turn {
            let (zcc, turn) = (self.obj(x).zcc, self.turn);
            if !self
                .lpo
                .dealt_damage_to
                .iter()
                .any(|&(c, z, q, t)| c == x && z == zcc && q == p && t == turn)
            {
                return false;
            }
        }
        true
    }

    /// Trouble in Pairs: drops the extra turns about to begin for players whose opponent controls
    /// it (CR 614.10: that player skips that turn).
    pub(super) fn lpo_skip_extra_turns(&mut self) {
        while let Some(&q) = self.extra_turns.last() {
            let skip = self
                .opponents_permanents(q)
                .any(|x| self.def_of(x).lp_o.opponents_skip_extra_turns && !self.lost_abilities(x));
            if !skip {
                break;
            }
            self.extra_turns.pop();
        }
    }

    /// A land entered under `p`'s control (Smuggler's Share).
    pub(super) fn lpo_land_entered(&mut self, p: PlayerId) {
        let turn = self.turn;
        let e = &mut self.lpo.lands_entered[p];
        if e.0 != turn {
            *e = (turn, 0);
        }
        e.1 += 1;
    }

    /// Otherworldly Escort's new creature types, if `id` is one returned that way: whether it has
    /// `s` (Spirit and Detective only).
    pub(super) fn lpo_spirit_detective(&self, id: ObjId, s: &str) -> Option<bool> {
        let o = self.obj(id);
        (o.zone == Zone::Battlefield && self.lpo.spirit_detectives.contains(&(id, o.zcc)))
            .then_some(s == "Spirit" || s == "Detective")
    }

    /// A cloaked permanent's ward {2}, while it's face down (CR 701.58a).
    pub(super) fn lpo_cloak_ward(&self, id: ObjId) -> Option<ManaCost> {
        let o = self.obj(id);
        (o.face_down && self.lpo.cloaked.contains(&(id, o.zcc))).then(|| ManaCost {
            generic: 2,
            ..ManaCost::default()
        })
    }

    /// Anya, Merciless Angel: an opponent of `p` has less than half their starting life.
    pub(super) fn lpo_opponent_below_half(&self, p: PlayerId) -> bool {
        self.opponents(p)
            .any(|q| self.players[q].life * 2 < self.starting_life)
    }
}
