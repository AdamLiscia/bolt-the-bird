//! Lane U, The Ur-Dragon (NL 100): the pieces its Dragons need. Reached only by these cards'
//! scripts (`Effect::LaneLpU`, the `When::LpU*` triggers, `Scope::LpUOtherYourCreaturesOfChosenType`,
//! `Filter::lpu_toughness_at_most_x`, `CardDef::lp_u`) and the decisions they ask, so no other
//! card's behaviour depends on them.
//!
//! - Bladewing the Risen: "Dragon creatures get +1/+1 until end of turn", every player's
//!   (`LpUEffect::PumpAllSubtypeEot`).
//! - Dromoka, the Eternal: bolster (`LpUEffect::Bolster`, `Decision::LpUBolster` for ties).
//! - Herald's Horn: the upkeep look at the top card (`LpUEffect::StopUnlessTopIsCreatureOfChosenType`,
//!   `LpUEffect::TopCardToHand`).
//! - Kindred Discovery: a creature of the chosen type enters or attacks (`lpu_entered`,
//!   `lpu_creature_attacks`).
//! - The Ur-Dragon: one or more Dragons attack, the count as the amount (`lpu_attacked`); its
//!   eminence discount from the command zone or the battlefield (`lpu_spell_discount`).
//! - Morophon, the Boundless: {W}{U}{B}{R}{G} off spells of the chosen type (`lpu_spell_discount`),
//!   +1/+1 to the others of that type.
//! - Scalelord Reckoner: a Dragon you control targeted by an opponent (`lpu_targeted_by_opponent`).
//! - O-Kagachi, Vengeful Kami: the damaged player attacked you during their last turn
//!   (`LpUState`, `lpu_hit_players`).
//! - Ramos, Dragon Engine: counters per color of the spell cast.
//! - Mirror of the Forebears, Scion of the Ur-Dragon: becoming a copy until end of turn.
//! - Finale of Eternity: "with toughness X or less" targets, and the X ≥ 10 rider.
//! - Carnelian Orb of Dragonkind: haste for a Dragon creature spell its mana pays for (in
//!   `Game::note_haste_mana`).

use super::*;
use crate::effect::LpUEffect;

/// Lane U's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpUState {
    /// The number of the turn each player last began (0: none yet).
    pub turn_began: Seats<u32>,
    /// The number of the turn each player last declared an attacker attacking the other player
    /// (not a planeswalker); 0: never.
    pub attacked_player_turn: Seats<u32>,
    /// More than two players: who attacked whom on which turn (attacking player, attacked player,
    /// turn), for O-Kagachi's "if that player attacked you during their last turn".
    pub attacked_whom: Vec<(PlayerId, PlayerId, u32)>,
    /// Carnelian Orb of Dragonkind: Dragon spells its mana paid for, with the zcc they'll enter with;
    /// each gains haste until end of turn as it enters.
    pub eot_haste_from_mana: Vec<(ObjId, u32)>,
}

impl Game {
    pub(super) fn lpu_effect(&mut self, item: &StackItem, legal: &[bool], e: LpUEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpUEffect::PumpAllSubtypeEot {
                sub,
                power,
                toughness,
            } => {
                let ids: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature && self.has_subtype(c, sub))
                    .collect();
                for id in ids {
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
            LpUEffect::Bolster(n) => {
                let tied = self.lpu_least_toughness(p);
                match tied.len() {
                    0 => {}
                    1 => self.add_counters(tied[0], n),
                    _ => self.ask(p, Decision::LpUBolster { tied, n }),
                }
            }
            LpUEffect::StopUnlessTopIsCreatureOfChosenType => {
                let hit = self.players[p]
                    .library
                    .last()
                    .is_some_and(|&c| self.types_of(c).creature && self.lpu_of_chosen_type(src, c));
                if !hit {
                    self.resolving.as_mut().expect("resolving").remaining.clear();
                }
            }
            LpUEffect::TopCardToHand => {
                if let Some(&c) = self.players[p].library.last() {
                    self.move_to(c, Zone::Hand);
                }
            }
            LpUEffect::CountersSelfPerExtraColors => {
                if let Some(spell) = item.extra {
                    let n = self.colors_of(spell).iter().filter(|&&k| k).count() as i32;
                    if self.obj(src).zone == Zone::Battlefield {
                        self.add_counters(src, n);
                    }
                }
            }
            LpUEffect::BecomeCopyOfSlotUntilEotArtifact(slot) => {
                if let Some(card) = Game::slot_object(item, legal, slot) {
                    if self.obj(src).zone == Zone::Battlefield {
                        self.lpu_copy_until_eot(src, card, true);
                    }
                }
            }
            LpUEffect::ScionSearch => {
                if self.lpu_library_dragon_permanents(p).is_empty() {
                    self.shuffle_library(p);
                } else {
                    self.ask(p, Decision::LpUScionSearch);
                }
            }
            LpUEffect::ReanimateAllIfXAtLeast(n) => {
                if item.x >= n {
                    let all = Effect::ReanimateAll {
                        all_graveyards: false,
                        max_mana_value: None,
                    };
                    self.run_effect(item, legal, all);
                }
            }
        }
    }

    /// `src` becomes a copy of `card` until end of turn (as `Effect::BecomeCopyOfSlotUntilEot`);
    /// with `artifact`, it's an artifact in addition to its other types.
    fn lpu_copy_until_eot(&mut self, src: ObjId, card: ObjId, artifact: bool) {
        let (zcc, before, of) = (self.obj(src).zcc, self.obj(src).def, self.obj(card).def);
        self.copy_until_eot.push((src, zcc, before));
        self.become_copy(src, of);
        if artifact {
            let turn = self.turn;
            self.obj_mut(src).type_changes.push(TypeChange {
                zcc,
                turn,
                artifact: true,
                ..TypeChange::default()
            });
        }
    }

    /// Whether `id` has `src`'s chosen creature type (`Object::chosen_type`), changelings included.
    pub(super) fn lpu_of_chosen_type(&self, src: ObjId, id: ObjId) -> bool {
        let Some(t) = self.obj(src).chosen_type.as_deref() else {
            return false;
        };
        if self.obj(id).zone != Zone::Battlefield {
            return self.w4c_bugs9_card(id, t);
        }
        self.has_base_subtype(id, t) || self.def_of(id).changeling || self.obj(id).copy_changeling
    }

    /// The creatures `p` controls with the least toughness among them (bolster's choices).
    fn lpu_least_toughness(&self, p: PlayerId) -> Vec<ObjId> {
        let all: Vec<ObjId> = self.creatures(p).collect();
        let Some(least) = all.iter().map(|&c| self.toughness(c)).min() else {
            return Vec::new();
        };
        all.into_iter().filter(|&c| self.toughness(c) == least).collect()
    }

    /// The Dragon permanent cards in `p`'s library (Scion of the Ur-Dragon's choices).
    fn lpu_library_dragon_permanents(&self, p: PlayerId) -> Vec<ObjId> {
        self.players[p]
            .library
            .iter()
            .copied()
            .filter(|&c| {
                let d = self.def_of(c);
                d.types.is_permanent() && (d.subtypes.iter().any(|s| s == "Dragon") || d.changeling)
            })
            .collect()
    }

    /// Kindred Discovery: `id` entered; each permanent its controller controls with
    /// `When::LpUYourCreatureOfChosenTypeEntersOrAttacks` whose chosen type it has triggers.
    pub(super) fn lpu_entered(&mut self, id: ObjId) {
        if self.obj(id).zone != Zone::Battlefield || !self.types_of(id).creature {
            return;
        }
        let q = self.obj(id).controller;
        self.lpu_chosen_type_creature_trigger(q, id);
    }

    /// The attacker `c` was declared: Kindred Discovery's "or attacks", and O-Kagachi's record of
    /// who attacked whom.
    pub(super) fn lpu_creature_attacks(&mut self, c: ObjId) {
        let q = self.obj(c).controller;
        if !self.attacking_planeswalker {
            self.lpu.attacked_player_turn[q] = self.turn;
            if self.n_players() > 2 {
                let e = (q, self.defending_player(c), self.turn);
                if !self.lpu.attacked_whom.contains(&e) {
                    self.lpu.attacked_whom.push(e);
                }
            }
        }
        self.lpu_chosen_type_creature_trigger(q, c);
    }

    fn lpu_chosen_type_creature_trigger(&mut self, q: PlayerId, c: ObjId) {
        for x in self.permanents(q).collect::<Vec<_>>() {
            if self.lost_abilities(x) || !self.lpu_of_chosen_type(x, c) {
                continue;
            }
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if w == When::LpUYourCreatureOfChosenTypeEntersOrAttacks {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(c),
                        ..Game::casting(x, q)
                    });
                }
            }
        }
    }

    /// Attackers are declared: "Whenever one or more [subtype]s you control attack" (The
    /// Ur-Dragon), once, with the number of them as the amount.
    pub(super) fn lpu_attacked(&mut self) {
        let p = self.active;
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        for x in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if let When::LpUYourSubtypeAttackCount(sub) = w {
                    let count = attackers
                        .iter()
                        .filter(|&&a| self.obj(a).controller == p && self.has_subtype(a, sub))
                        .count();
                    if count > 0 {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            amount: count as i32,
                            ..Game::casting(x, p)
                        });
                    }
                }
            }
        }
    }

    /// Scalelord Reckoner: each [subtype] permanent `item` targets that an opponent of its
    /// controller controls fires its controller's "Whenever a [subtype] you control becomes the
    /// target of a spell or ability an opponent controls".
    pub(super) fn lpu_targeted_by_opponent(&mut self, item: &StackItem) {
        let mut seen = Vec::new();
        for &t in &item.targets {
            let Chosen::Object(id, _) = t else { continue };
            let o = self.obj(id);
            if o.zone != Zone::Battlefield || o.controller == item.controller || seen.contains(&id) {
                continue;
            }
            seen.push(id);
            let q = o.controller;
            for x in self.permanents(q).collect::<Vec<_>>() {
                if self.lost_abilities(x) {
                    continue;
                }
                let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
                for (n, w) in whens.into_iter().enumerate() {
                    if let When::LpUSubtypeYouControlTargetedByOpponent(sub) = w {
                        if self.has_subtype(id, sub) {
                            // More than two players: "that player" is the one whose spell or
                            // ability targets it.
                            let about = (self.n_players() > 2).then_some(item.controller);
                            self.triggered.push(StackItem {
                                kind: StackKind::Trigger(n),
                                extra: Some(id),
                                about,
                                ..Game::casting(x, q)
                            });
                        }
                    }
                }
            }
        }
    }

    /// Combat damage was dealt to players (`hit`: attacker, amount): O-Kagachi's trigger, for an
    /// attacker whose damaged player (its controller's opponent) attacked that controller during
    /// their last turn.
    pub(super) fn lpu_hit_players(&mut self, hit: &[(ObjId, i32)]) {
        for &(a, amount) in hit {
            let q = self.defending_player(a); // the damaged player
            let last = self.lpu.turn_began[q];
            if last == 0 || self.lpu.attacked_player_turn[q] != last {
                continue;
            }
            // More than two players: they attacked *you* (O-Kagachi's controller) that turn.
            let you = self.obj(a).controller;
            if self.n_players() > 2 && !self.lpu.attacked_whom.contains(&(q, you, last)) {
                continue;
            }
            let before = self.triggered.len();
            self.fire_source(a, When::LpUDealsCombatDamageToPlayerWhoAttackedYouLastTurn);
            for t in &mut self.triggered[before..] {
                t.amount = amount;
            }
        }
    }

    /// Spell-cost reductions: The Ur-Dragon's eminence ("other [subtype] spells you cast cost {N}
    /// less", from the command zone or the battlefield) and Morophon's {W}{U}{B}{R}{G} off spells
    /// of its chosen type (colored mana only).
    pub(super) fn lpu_spell_discount(&self, p: PlayerId, c: ObjId, mode: CastMode, cost: &mut ManaCost) {
        if mode.mode == Some(OMEN_MODE) {
            return;
        }
        let mut sources: Vec<ObjId> = self.permanents(p).filter(|&x| !self.lost_abilities(x)).collect();
        sources.extend(self.command.iter().copied().filter(|&x| self.obj(x).owner == p));
        let mut generic = 0u8;
        let mut wubrg = 0u8;
        for x in sources {
            let e = &self.def_of(x).lp_u;
            if let Some((sub, less)) = e.eminence_subtype_discount {
                if x != c && self.has_subtype(c, sub) {
                    generic = generic.saturating_add(less);
                }
            }
            if e.chosen_type_wubrg_discount
                && self.obj(x).zone == Zone::Battlefield
                && self
                    .obj(x)
                    .chosen_type
                    .as_deref()
                    .is_some_and(|t| self.w4c_bugs9_spell(p, c, t))
            {
                wubrg = wubrg.saturating_add(1);
            }
        }
        cost.generic = cost.generic.saturating_sub(generic);
        for k in &mut cost.colored {
            *k = k.saturating_sub(wubrg);
        }
    }

    pub(super) fn lpu_answers(&self, p: PlayerId, d: &Decision) -> Vec<Action> {
        match d {
            Decision::LpUBolster { tied, .. } => tied.iter().copied().map(Action::Pick).collect(),
            Decision::LpUScionSearch => {
                let mut v: Vec<Action> = self
                    .lpu_library_dragon_permanents(p)
                    .into_iter()
                    .map(Action::Pick)
                    .collect();
                v.push(Action::No);
                v
            }
            _ => unreachable!("not a lane U decision: {d:?}"),
        }
    }

    pub(super) fn lpu_decide(&mut self, p: PlayerId, d: Decision, a: Action) {
        match (d, a) {
            (Decision::LpUBolster { n, .. }, Action::Pick(c)) => self.add_counters(c, n),
            (Decision::LpUScionSearch, a) => {
                let src = self.resolving.as_ref().map(|r| r.item.source);
                if let Action::Pick(c) = a {
                    self.move_to(c, Zone::Graveyard);
                    if let Some(src) = src {
                        if self.obj(c).zone == Zone::Graveyard && self.obj(src).zone == Zone::Battlefield {
                            self.lpu_copy_until_eot(src, c, false);
                        }
                    }
                }
                self.shuffle_library(p);
            }
            (d, a) => unreachable!("legal action {a:?} unhandled for {d:?}"),
        }
    }
}
