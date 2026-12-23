//! Lane V, Edgar Markov's Vampires (NL 96): the pieces its deck's cards need. Reached only by these
//! cards' scripts (`Effect::LaneLpV`, the lane-V `When`, `Scope`, `Scale` and `StaticCondition`
//! variants, `CardDef::lp_v` and `Activated::lp_v`), so no other card's behaviour depends on them.
//!
//! - Bloodthirst (CR 702.54): `LpVExt::bloodthirst` (Bloodlord of Vaasgoth) and the bloodthirst
//!   its cast trigger grants a Vampire creature spell (`LpVEffect::GrantBloodthirstToExtra`), both
//!   applied as the creature enters (`Game::lpv_entered`). "Dealt damage" is read from
//!   `Game::damage_to_player_turn`.
//! - Eminence (Edgar Markov): `When::LpVEminenceYouCastAnotherSubtype`, fired from the command zone
//!   and the battlefield by `Game::lpv_spell_cast`.
//! - Door of Destinies' "spell of the chosen type" and Bloodlord's "Vampire creature spell" cast
//!   triggers (`Game::lpv_spell_cast`).
//! - Coat of Arms: `Scope::LpVEachCreature` with `Scale::LpVPerOtherCreatureSharingTypeWithIt`.
//! - Shared Animosity: `When::LpVCreatureYouControlAttacksIt` (`Game::lpv_attackers_declared`).
//! - Stensia Masquerade: `When::LpVYourSubtypeDealsCombatDamageToPlayerIt`.
//! - Welcoming Vampire: `When::LpVOtherCreaturesPowerAtMostEnterOnceEachTurn`.
//! - Blood Baron of Vizkopa and Vampire Nocturnus: `StaticCondition::LpVLifeAtLeastOpponentAtMost`
//!   and `StaticCondition::LpVTopOfLibraryBlack`.
//! - Nighthawk Scavenger's power (`LpVExt::power_one_plus_opponents_graveyard_types`).
//! - Bloodline Keeper's "five or more Vampires", Guul Draz Assassin's LEVEL 2-3 cap and Etchings of
//!   the Chosen's "Sacrifice a creature of the chosen type" (`LpVActivated`).
//! - Olivia Voldaren's "becomes a Vampire" (`LpVEffect::SlotBecomesSubtypes`).
//! - Pact of the Serpent's type, named as it resolves (`Decision::LpVPactCreatureType`).
//! - Patron of the Vein's "exile it": `When::LpVOpponentCreatureDiesIt` with the card in `extra`,
//!   so a dying token (no card left to exile) still puts the counters.

use super::*;
use crate::card::LpVActivated;
use crate::effect::LpVEffect;

/// Lane V's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpVState {
    /// Bloodthirst granted to spells (Bloodlord of Vaasgoth): (the spell, the zcc it will have on
    /// the battlefield, N), one entry per instance.
    pub bloodthirst_grants: Vec<(ObjId, u32, u8)>,
}

impl Game {
    pub(super) fn lpv_effect(&mut self, item: &StackItem, legal: &[bool], e: LpVEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpVEffect::GrantBloodthirstToExtra(n) => {
                if let Some(c) = item.extra.filter(|&c| self.obj(c).zone == Zone::Stack) {
                    let zcc = self.obj(c).zcc + 1;
                    self.lpv.bloodthirst_grants.push((c, zcc, n));
                }
            }
            LpVEffect::EminenceToken { def } => {
                if matches!(self.obj(src).zone, Zone::Command | Zone::Battlefield) {
                    self.create_token(p, def);
                }
            }
            LpVEffect::SlotBecomesSubtypes(slot, subs) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Battlefield {
                        let change = TypeChange {
                            turn: u32::MAX,
                            subtypes: subs,
                            ..TypeChange::default()
                        };
                        self.add_type_change(id, change);
                    }
                }
            }
            LpVEffect::PumpExtraPerOtherAttackerSharingType => {
                let Some(a) = item.extra.filter(|&a| self.obj(a).zone == Zone::Battlefield) else {
                    return;
                };
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                let n = attackers
                    .iter()
                    .filter(|&&x| x != a && self.lpv_shares_creature_type(a, x))
                    .count() as i32;
                if n > 0 {
                    let zcc = self.obj(a).zcc;
                    self.until_eot.push(Modifier {
                        obj: a,
                        zcc,
                        power: n,
                        toughness: 0,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            LpVEffect::CounterOnExtra => {
                if let Some(c) = item.extra.filter(|&c| self.obj(c).zone == Zone::Battlefield) {
                    self.add_counters(c, 1);
                }
            }
            LpVEffect::ExileExtraFromGraveyard => {
                if let Some(c) = item.extra {
                    let o = self.obj(c);
                    if o.zone == Zone::Graveyard && o.zcc as i32 == item.amount {
                        self.move_to(c, Zone::Exile);
                    }
                }
            }
            LpVEffect::ChooseTypeTargetDrawsAndLosesPerCreature => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(0))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                let mut options = self.creature_types_known_to(p);
                let theirs: Vec<String> = self
                    .creatures(q)
                    .flat_map(|c| self.def_of(c).subtypes.clone())
                    .filter(|s| !NONCREATURE_SUBTYPES.contains(&s.as_str()))
                    .collect();
                options.extend(theirs);
                options.sort();
                options.dedup();
                options.truncate(64);
                if !options.is_empty() {
                    self.ask(p, Decision::LpVPactCreatureType { player: q, options });
                }
            }
        }
    }

    /// Pact of the Serpent, the type named (`None`: an out-of-range answer, nothing happens):
    /// `q` draws X cards and loses X life, X the creatures `q` controls of that type.
    pub(super) fn lpv_pact_type_chosen(&mut self, q: PlayerId, t: Option<&str>) {
        let Some(t) = t else {
            return;
        };
        let n = self.creatures(q).filter(|&c| self.has_subtype(c, t)).count();
        for _ in 0..n {
            self.draw(q);
        }
        if n > 0 {
            self.lose_life(q, n as i32);
        }
    }

    /// Nighthawk Scavenger: 1 plus the card types among cards in its controller's opponents'
    /// graveyards, on its power only (its printed power, "1+*", is read as 0).
    pub(super) fn lpv_power_bonus(&self, id: ObjId) -> i32 {
        if !self.def_of(id).lp_v.power_one_plus_opponents_graveyard_types {
            return 0;
        }
        let opps = self.opponents(self.obj(id).controller);
        let mut kinds = [false; 8];
        for &c in opps.flat_map(|q| self.players[q].graveyard.iter()) {
            let t = self.def_of(c).types;
            let flags = [
                t.land,
                t.creature,
                t.artifact,
                t.enchantment,
                t.instant,
                t.sorcery,
                t.planeswalker,
                t.battle,
            ];
            for (k, f) in kinds.iter_mut().zip(flags) {
                *k |= f;
            }
        }
        1 + kinds.iter().filter(|&&k| k).count() as i32
    }

    /// Lane V's activation restrictions: Bloodline Keeper's "Activate only if you control five or
    /// more Vampires", a leveler's capped tier (Guul Draz Assassin's LEVEL 2-3).
    pub(super) fn lpv_activation_blocked(&self, p: PlayerId, id: ObjId, a: &LpVActivated) -> bool {
        if let Some((sub, n)) = a.min_subtype {
            if self.permanents(p).filter(|&x| self.has_subtype(x, sub)).count() < n as usize {
                return true;
            }
        }
        a.max_kind_counters > 0 && self.obj(id).kind_counters > a.max_kind_counters as i32
    }

    /// Etchings of the Chosen: with `sacrifice_of_chosen_type`, only a creature of `src`'s chosen
    /// type may be sacrificed for the cost.
    pub(super) fn lpv_sacrifice_ok(&self, src: ObjId, a: &LpVActivated, c: ObjId) -> bool {
        !a.sacrifice_of_chosen_type
            || self
                .obj(src)
                .chosen_type
                .as_deref()
                .is_some_and(|t| self.has_subtype(c, t))
    }

    /// `p` cast `card` (after its "whenever you cast" triggers): Door of Destinies' chosen type,
    /// Bloodlord of Vaasgoth's Vampire creature spell, and eminence from the command zone or the
    /// battlefield (Edgar Markov).
    pub(super) fn lpv_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        let on_field: Vec<ObjId> = self.permanents(p).filter(|&x| !self.lost_abilities(x)).collect();
        let in_command: Vec<ObjId> = self
            .command
            .iter()
            .copied()
            .filter(|&x| self.obj(x).owner == p && self.obj(x).zone == Zone::Command)
            .collect();
        let creature = self.types_of(card).creature;
        for (x, battlefield) in on_field
            .into_iter()
            .map(|x| (x, true))
            .chain(in_command.into_iter().map(|x| (x, false)))
        {
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|tr| tr.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                let (fires, extra) = match w {
                    When::LpVYouCastSpellOfChosenType if battlefield => {
                        let chosen = self.obj(x).chosen_type.clone();
                        (chosen.is_some_and(|t| self.has_subtype(card, &t)), None)
                    }
                    When::LpVYouCastSubtypeCreatureSpell(sub) if battlefield => {
                        (creature && self.has_subtype(card, sub), Some(card))
                    }
                    When::LpVEminenceYouCastAnotherSubtype(sub) => {
                        (x != card && self.has_subtype(card, sub), None)
                    }
                    _ => (false, None),
                };
                if fires {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra,
                        ..Game::casting(x, p)
                    });
                }
            }
        }
    }

    /// Permanent `id` entered the battlefield: bloodthirst, then Welcoming Vampire.
    pub(super) fn lpv_entered(&mut self, id: ObjId) {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return;
        }
        let (p, zcc) = (o.controller, o.zcc);
        // Bloodthirst: each instance on its own (CR 702.54c), the printed one and any granted.
        let mut instances: Vec<u8> = Vec::new();
        let printed = self.def_of(id).lp_v.bloodthirst;
        if printed > 0 {
            instances.push(printed);
        }
        if !self.lpv.bloodthirst_grants.is_empty() {
            instances.extend(
                self.lpv
                    .bloodthirst_grants
                    .iter()
                    .filter(|e| e.0 == id && e.1 == zcc)
                    .map(|e| e.2),
            );
            self.lpv.bloodthirst_grants.retain(|e| e.0 != id);
        }
        if !instances.is_empty() {
            let hurt = |q: PlayerId| {
                let (t, total) = self.damage_to_player_turn[q];
                t == self.turn && total > 0
            };
            if self.opponents(p).any(hurt) {
                for n in instances {
                    self.add_counters(id, n as i32);
                }
            }
        }
        // Welcoming Vampire: "one or more other creatures you control with power N or less".
        let welcomers: Vec<(ObjId, usize, i32)> = self
            .permanents(p)
            .filter(|&x| x != id && !self.lost_abilities(x))
            .flat_map(|x| {
                self.def_of(x)
                    .triggers
                    .iter()
                    .enumerate()
                    .filter_map(move |(n, tr)| match tr.when {
                        When::LpVOtherCreaturesPowerAtMostEnterOnceEachTurn(max) => Some((x, n, max)),
                        _ => None,
                    })
            })
            .collect();
        if welcomers.is_empty() || !self.types_of(id).creature {
            return;
        }
        let power = self.power(id);
        for (x, n, max) in welcomers {
            if power <= max && self.first_trigger_this_turn(x, n) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// Attackers were declared: "Whenever a creature you control attacks" with the attacker in
    /// `extra` (Shared Animosity), once for each.
    pub(super) fn lpv_attackers_declared(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        for a in attackers {
            let q = self.obj(a).controller;
            for x in self.permanents(q).collect::<Vec<_>>() {
                if self.lost_abilities(x) {
                    continue;
                }
                let whens: Vec<When> = self.def_of(x).triggers.iter().map(|tr| tr.when).collect();
                for (n, w) in whens.into_iter().enumerate() {
                    if w == When::LpVCreatureYouControlAttacksIt {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            extra: Some(a),
                            ..Game::casting(x, q)
                        });
                    }
                }
            }
        }
    }

    /// Creature `a` dealt combat damage to a player: "Whenever a [subtype] you control deals combat
    /// damage to a player" with `a` in `extra` (Stensia Masquerade).
    pub(super) fn lpv_combat_damage_to_player(&mut self, a: ObjId) {
        let p = self.obj(a).controller;
        for x in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|tr| tr.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if let When::LpVYourSubtypeDealsCombatDamageToPlayerIt(sub) = w {
                    if self.has_subtype(a, sub) {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            extra: Some(a),
                            ..Game::casting(x, p)
                        });
                    }
                }
            }
        }
    }

    /// Creature `id`, last controlled by `last_controller`, died: its opponent's "whenever a
    /// creature an opponent controls dies" triggers with `id` in `extra` (Patron of the Vein).
    pub(super) fn lpv_opponent_creature_died(&mut self, id: ObjId, last_controller: PlayerId) {
        let zcc = self.obj(id).zcc as i32;
        for x in self.opponents_permanents(last_controller).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            let p = self.obj(x).controller;
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|tr| tr.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if w == When::LpVOpponentCreatureDiesIt {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(id),
                        amount: zcc,
                        ..Game::casting(x, p)
                    });
                }
            }
        }
    }

    /// Lane V's static conditions, for a source its `controller` controls.
    pub(super) fn lpv_condition(&self, c: StaticCondition, controller: PlayerId) -> bool {
        match c {
            StaticCondition::LpVLifeAtLeastOpponentAtMost(mine, theirs) => {
                self.players[controller].life >= mine
                    && self.opponents(controller).any(|q| self.players[q].life <= theirs)
            }
            StaticCondition::LpVTopOfLibraryBlack => self.players[controller]
                .library
                .last()
                .is_some_and(|&top| self.colors_of(top)[2]),
            _ => false,
        }
    }

    /// Coat of Arms: the other creatures on the battlefield that share a creature type with `id`.
    pub(super) fn lpv_others_sharing_type(&self, id: ObjId) -> usize {
        self.battlefield
            .iter()
            .filter(|&&x| x != id && self.types_of(x).creature && self.lpv_shares_creature_type(id, x))
            .count()
    }

    /// `id`'s creature types (printed, gained and from type changes), not counting changeling.
    fn lpv_creature_types(&self, id: ObjId) -> Vec<&str> {
        let o = self.obj(id);
        let mut v: Vec<&str> = self.def_of(id).subtypes.iter().map(String::as_str).collect();
        v.extend(o.extra_subtypes.iter().copied());
        for c in self.type_changes(id) {
            v.extend(c.subtypes.iter().copied());
        }
        if let Some(t) = o.chosen_type.as_deref() {
            if self.has_base_subtype(id, t) {
                v.push(t); // Roaming Throne, Metallic Mimic
            }
        }
        v.retain(|s| !NONCREATURE_SUBTYPES.contains(s));
        if self.w4ty.on {
            v = self.w4ty_creature_types(id, v); // game/w4c_type.rs
        }
        v
    }

    /// Whether `a` and `b` share a creature type (CR 205.3; changeling, CR 702.73a, is every
    /// creature type). Read without statics, so a static can ask it (Coat of Arms).
    pub(super) fn lpv_shares_creature_type(&self, a: ObjId, b: ObjId) -> bool {
        if self.w4c_becomes2.on && self.w4c_becomes2_share(a, b) {
            return true; // game/w4c_becomes2.rs
        }
        let every = |x: ObjId| {
            (self.def_of(x).changeling || self.obj(x).copy_changeling)
                || self.type_changes(x).any(|c| c.all_creature_types)
        };
        let every = |x: ObjId| {
            let all = every(x);
            if self.w4ty.on {
                self.w4ty_every(x, all)
            } else {
                all
            } // game/w4c_type.rs
        };
        let (ta, tb) = (self.lpv_creature_types(a), self.lpv_creature_types(b));
        if every(a) {
            return every(b) || !tb.is_empty();
        }
        if every(b) {
            return !ta.is_empty();
        }
        ta.iter().any(|t| self.has_base_subtype(b, t)) || tb.iter().any(|t| self.has_base_subtype(a, t))
    }
}
