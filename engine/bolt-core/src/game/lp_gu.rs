//! Lane GU: the pieces Adam's Gears of Urza deck (NL 5, Urza, Chief Artificer) needs. Each is
//! reached only through its own effect, variant or flag, so every other card plays as before.
//!
//! - Vedalken Humiliator's untargeted "creatures your opponents control lose all abilities and
//!   have base power and toughness 1/1 until end of turn" ([`LpGuEffect::OpponentsCreaturesLoseAbilitiesBaseEot`]),
//!   in the same type-changing store as Sudden Spoiling's (CR 613.1f, 613.4b).
//! - `Scope::LpGuYourArtifacts` (Darksteel Forge, Indomitable Archangel), an arm of `statics_on`.
//! - `Reduction::LpGuPerArtifactCreatureYouControl`: affinity for artifact creatures (CR 702.41a,
//!   Urza, Chief Artificer).
//! - `Condition::LpGuControlNoArtifacts` (Glimmervoid) and `Condition::LpGuYourUpkeep`
//!   (Scourglass's activation restriction, CR 602.5b).
//! - Steel Overseer's counters, Scourglass's wrath, Memnarch's "becomes an artifact" (a
//!   `TypeChange` lasting while it's the same object, CR 400.7, 611.2c), March of Progress's
//!   overloaded copies, Arcum Dagsson's sacrifice and search.
//! - Emergency Regeneration: an until-end-of-turn grant to each artifact you control as it
//!   resolves (`LpGuEffect::GrantYourArtifactsEot`), noncreature artifacts included.
//! - Metalworker: a mana ability (CR 605.1a) whose player picks the artifact cards to reveal, one at
//!   a time (`Decision::LpGuRevealArtifacts`); {C}{C} for each.
//! - Myr Battlesphere's attack trigger: the player picks the untapped Myr to tap, one at a time
//!   (`Decision::LpGuTapMyr`); X is how many. +X/+0 until end of turn, and X damage to the player
//!   or planeswalker it's attacking if it's still attacking.
//! - Muzzio: X counted as it resolves (CR 608.2h); `Decision::LookPick` with `Pick::LpGuArtifact`
//!   (optional) and `LookRest::LpGuBottomAnyOrder` (the player orders the rest, `BottomOrder`).

use super::*;
use crate::effect::LpGuEffect;

/// Lane GU's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpGuState {
    /// The turn each player last cast a nonartifact spell (0: never), for Ethersworn Canonist. Kept
    /// for every spell cast, since "has cast ... this turn" counts spells cast before a Canonist
    /// arrived too.
    pub nonartifact_cast_turn: Seats<u32>,
    /// Losheel's "triggers only once each turn": (source, its zcc, the turn it triggered).
    pub once_triggered: Vec<(ObjId, u32, u32)>,
}

impl Game {
    pub(super) fn lpgu_effect(&mut self, item: &StackItem, legal: &[bool], e: LpGuEffect) {
        let p = item.controller;
        match e {
            LpGuEffect::OpponentsCreaturesLoseAbilitiesBaseEot(power, toughness) => {
                for q in self.opponents(p) {
                    self.creatures_lose_abilities_base_eot(q, power, toughness);
                }
            }
            LpGuEffect::CountersOnEachYourArtifactCreature => {
                let mine: Vec<ObjId> = self.creatures(p).filter(|&c| self.types_of(c).artifact).collect();
                for c in mine {
                    self.add_counters(c, 1);
                }
            }
            LpGuEffect::DestroyAllExceptArtifactsAndLands => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let t = self.types_of(c);
                        !t.artifact && !t.land
                    })
                    .collect();
                for c in all {
                    self.destroy(c);
                }
            }
            LpGuEffect::SlotBecomesArtifact(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let change = TypeChange {
                        turn: u32::MAX,
                        artifact: true,
                        ..TypeChange::default()
                    };
                    self.add_type_change(c, change);
                }
            }
            LpGuEffect::TokenCopyOfEachYourArtifactCreature => {
                // "For each creature chosen this way": the ones you control as it resolves.
                let mine: Vec<ObjId> = self.creatures(p).filter(|&c| self.types_of(c).artifact).collect();
                for c in mine {
                    self.token_copy_of_slot(p, c, None, false);
                }
            }
            LpGuEffect::ControllerSacrificesSlotMaySearchNoncreatureArtifact(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let q = self.obj(c).controller;
                if self.obj(c).zone == Zone::Battlefield && !self.cant_be_sacrificed_by(c, p) {
                    self.move_to(c, Zone::Graveyard);
                    self.sacrificed(c, q);
                }
                // "That player may search" (a `No` finds nothing), whether or not it was sacrificed.
                self.ask(
                    q,
                    Decision::Search {
                        what: SearchFor::LpGuNoncreatureArtifact,
                        to: SearchTo::Battlefield { tapped: false },
                        left: 1,
                    },
                );
            }
            LpGuEffect::GrantYourArtifactsEot(keywords) => {
                let mine: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&c| self.types_of(c).artifact)
                    .collect();
                for c in mine {
                    let zcc = self.obj(c).zcc;
                    self.until_eot.push(Modifier {
                        obj: c,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords,
                        dies: None,
                    });
                }
            }
            LpGuEffect::MayPutArtifactFromHand => {
                if !self.lpgu_artifacts_in_hand(p).is_empty() {
                    self.ask(p, Decision::LpGuArtifactFromHand);
                }
            }
            LpGuEffect::ActivePlayerAddsColorlessPerArtifact => {
                let q = self.active;
                let n = self.permanents(q).filter(|&x| self.types_of(x).artifact).count();
                for _ in 0..n {
                    self.players[q].pool.push(ManaSource {
                        colorless: true,
                        ..ManaSource::default()
                    });
                }
            }
            LpGuEffect::RevealArtifactsAddTwoColorlessEach => {
                if !self.lpgu_reveal_options(p, &[]).is_empty() {
                    let source = item.source;
                    self.ask(
                        p,
                        Decision::LpGuRevealArtifacts {
                            source,
                            chosen: Vec::new(),
                        },
                    );
                }
            }
            LpGuEffect::MayTapMyrPumpAndDamageDefender => {
                if !self.lpgu_myr_options(p, &[]).is_empty() {
                    let source = item.source;
                    self.ask(
                        p,
                        Decision::LpGuTapMyr {
                            source,
                            chosen: Vec::new(),
                        },
                    );
                }
            }
            LpGuEffect::LookTopGreatestArtifactMvMayPutArtifact => {
                let x = self
                    .permanents(p)
                    .filter(|&a| self.types_of(a).artifact)
                    .map(|a| self.def_of(a).cost.mana_value())
                    .max()
                    .unwrap_or(0);
                let cards: Vec<ObjId> = self.players[p]
                    .library
                    .iter()
                    .rev()
                    .take(x as usize)
                    .copied()
                    .collect();
                if !cards.is_empty() {
                    let look = Decision::LookPick {
                        cards,
                        pick: Pick::LpGuArtifact,
                        to: LookTo::Battlefield,
                        rest: Some(LookRest::LpGuBottomAnyOrder),
                    };
                    self.ask(p, look);
                }
            }
        }
    }

    /// Metalworker: the artifact cards in `p`'s hand not yet `chosen`.
    fn lpgu_reveal_options(&self, p: PlayerId, chosen: &[ObjId]) -> Vec<ObjId> {
        self.players[p]
            .hand
            .iter()
            .copied()
            .filter(|&c| self.def_of(c).types.artifact && !chosen.contains(&c))
            .collect()
    }

    /// Myr Battlesphere: the untapped Myr `p` controls not yet `chosen`.
    fn lpgu_myr_options(&self, p: PlayerId, chosen: &[ObjId]) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&c| !self.obj(c).tapped && self.has_subtype(c, "Myr") && !chosen.contains(&c))
            .collect()
    }

    pub(super) fn lpgu_answers(&self, p: PlayerId, d: &Decision) -> Vec<Action> {
        let (options, chosen) = match d {
            Decision::LpGuRevealArtifacts { chosen, .. } => (self.lpgu_reveal_options(p, chosen), chosen),
            Decision::LpGuTapMyr { chosen, .. } => (self.lpgu_myr_options(p, chosen), chosen),
            Decision::LpGuArtifactFromHand => {
                let mut v: Vec<Action> = self
                    .lpgu_artifacts_in_hand(p)
                    .into_iter()
                    .map(Action::Pick)
                    .collect();
                v.push(Action::No);
                return v;
            }
            _ => return Vec::new(),
        };
        let mut v: Vec<Action> = options.into_iter().map(Action::Pick).collect();
        if !chosen.is_empty() {
            v.push(Action::Yes);
        }
        v.push(Action::No);
        v
    }

    pub(super) fn lpgu_decide(&mut self, p: PlayerId, d: Decision, a: Action) {
        match (d, a) {
            (Decision::LpGuArtifactFromHand, Action::Pick(c)) => self.move_to_under(c, p),
            // "You may put": No (offered by lpgu_answers) puts nothing. It used to fall to the unreachable! below.
            (Decision::LpGuArtifactFromHand, Action::No) => {}
            (Decision::LpGuRevealArtifacts { source, mut chosen }, Action::Pick(c)) => {
                chosen.push(c);
                self.ask(p, Decision::LpGuRevealArtifacts { source, chosen });
            }
            (Decision::LpGuTapMyr { source, mut chosen }, Action::Pick(c)) => {
                chosen.push(c);
                self.ask(p, Decision::LpGuTapMyr { source, chosen });
            }
            (Decision::LpGuRevealArtifacts { chosen, .. }, Action::Yes) => {
                for _ in 0..2 * chosen.len() {
                    self.players[p].pool.push(ManaSource {
                        colorless: true,
                        ..ManaSource::default()
                    });
                }
            }
            (Decision::LpGuTapMyr { source, chosen }, Action::Yes) => {
                let mut x = 0;
                for c in chosen {
                    // Still an untapped Myr of yours (nothing else acts mid-resolution).
                    if self.obj(c).zone == Zone::Battlefield && !self.obj(c).tapped {
                        if self.w4ctc.on {
                            self.w4ctc_tapped(c); // game/w4c_trigcond.rs
                        }
                        self.obj_mut(c).tapped = true;
                        x += 1;
                    }
                }
                if x == 0 {
                    return;
                }
                if self.obj(source).zone == Zone::Battlefield {
                    let zcc = self.obj(source).zcc;
                    self.until_eot.push(Modifier {
                        obj: source,
                        zcc,
                        power: x,
                        toughness: 0,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
                let attacking = self.combat.as_ref().and_then(|c| {
                    c.attackers.contains(&source).then(|| {
                        c.at_planeswalker
                            .iter()
                            .find(|(a, _)| *a == source)
                            .map(|&(_, pw)| pw)
                    })
                });
                match attacking {
                    Some(Some(pw)) => self.deal_damage(source, Target::Object(pw), x),
                    Some(None) => self.deal_damage(source, Target::Player(self.defending_player(source)), x),
                    None => {} // no longer attacking: nothing to deal damage to
                }
            }
            (Decision::LpGuRevealArtifacts { .. } | Decision::LpGuTapMyr { .. }, Action::No) => {}
            (d, a) => unreachable!("legal action {a:?} unhandled for {d:?}"),
        }
    }

    /// `p`'s permanent `x`'s static discount for casting `c` (`creature`: as a creature spell, not
    /// an Omen half): "Artifact spells you cast cost {1} less to cast." and Mycosynth Golem's
    /// affinity for artifacts for artifact creature spells. 0 for every card without them.
    pub(super) fn lpgu_spell_discount_from(&self, p: PlayerId, x: ObjId, c: ObjId, creature: bool) -> usize {
        let e = &self.def_of(x).lp_gu;
        if e.artifact_spell_discount == 0 && !e.artifact_creature_spells_affinity {
            return 0;
        }
        let t = self.def_of(c).types;
        if !t.artifact {
            return 0;
        }
        let mut n = e.artifact_spell_discount as usize;
        if e.artifact_creature_spells_affinity && creature {
            n += self.permanents(p).filter(|&a| self.types_of(a).artifact).count();
        }
        n
    }

    /// Chief Engineer: `c`, cast by `p`, is an artifact spell and `p` controls a permanent giving
    /// artifact spells convoke (CR 702.51a; more than one instance is redundant, CR 702.51c).
    pub(super) fn lpgu_artifact_convoke(&self, p: PlayerId, c: ObjId) -> bool {
        self.def_of(c).types.artifact
            && self
                .permanents(p)
                .any(|x| self.def_of(x).lp_gu.artifact_spells_convoke && !self.lost_abilities(x))
    }

    /// Bronze Guardian: the ward costs artifact `id` has from other permanents of its controller with
    /// "Other artifacts you control have ward {N}" (CR 702.21a; each instance triggers separately,
    /// CR 702.21b). Empty for every permanent without one.
    pub(super) fn lpgu_granted_ward(&self, id: ObjId) -> Vec<ManaCost> {
        let p = self.obj(id).controller;
        let grants: Vec<u8> = self
            .permanents(p)
            .filter(|&x| x != id && self.def_of(x).lp_gu.other_artifacts_ward > 0 && !self.lost_abilities(x))
            .map(|x| self.def_of(x).lp_gu.other_artifacts_ward)
            .collect();
        if grants.is_empty() || !self.types_of(id).artifact {
            return Vec::new();
        }
        grants
            .into_iter()
            .map(|n| ManaCost {
                generic: n,
                ..ManaCost::default()
            })
            .collect()
    }

    /// Unwinding Clock, during another player's untap step (CR 502.3): `o`, a player who isn't the
    /// active player, untaps all artifacts they control if they control one with the ability. A
    /// stun counter is removed instead (CR 122.1d). "Doesn't untap during its controller's untap
    /// step" effects don't apply: this isn't its controller's untap step.
    pub(super) fn lpgu_untap_artifacts_on_others_untap(&mut self, o: PlayerId) {
        let clock = self
            .permanents(o)
            .any(|x| self.def_of(x).lp_gu.untaps_artifacts_on_others_untap && !self.lost_abilities(x));
        if !clock {
            return;
        }
        let tapped: Vec<ObjId> = self
            .permanents(o)
            .filter(|&x| self.obj(x).tapped && self.types_of(x).artifact)
            .collect();
        for id in tapped {
            if self.obj(id).stun > 0 {
                self.obj_mut(id).stun -= 1;
            } else {
                self.obj_mut(id).tapped = false;
                self.became_untapped(id);
            }
        }
    }

    /// As the active player's precombat main phase begins (CR 505.1, 603.2): each Blinkmoth Urn's
    /// trigger, whoever controls it, if the Urn is untapped (an intervening "if", CR 603.4: its
    /// `Condition::SourceUntapped` is checked again as it resolves).
    pub(super) fn lpgu_first_main(&mut self) {
        let urns: Vec<(ObjId, usize)> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| !self.lost_abilities(x) && !self.obj(x).tapped)
            .filter_map(|x| self.def_of(x).lp_gu.each_first_main_trigger.map(|n| (x, n)))
            .collect();
        for (x, n) in urns {
            let p = self.obj(x).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(x, p)
            });
        }
    }

    /// The cast path's hook: `p` cast `card`; a nonartifact spell is remembered for this turn.
    pub(super) fn lpgu_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        if !self.types_of(card).artifact {
            self.lpgu.nonartifact_cast_turn[p] = self.turn;
        }
    }

    /// Ethersworn Canonist (CR 101.2: a "can't" wins): with one on the battlefield, anyone's, `p`
    /// can't cast another nonartifact spell once they've cast one this turn.
    pub(super) fn lpgu_nonartifact_locked(&self, p: PlayerId) -> bool {
        self.turn > 0
            && self.lpgu.nonartifact_cast_turn[p] == self.turn
            && self
                .battlefield
                .iter()
                .any(|&x| self.def_of(x).lp_gu.nonartifact_spell_limit && !self.lost_abilities(x))
    }

    /// The enter path's hook for an artifact that entered (`id`): if it's a creature, its
    /// controller's "whenever one or more artifact creatures you control enter" triggers, once per
    /// batch (`batch_trigger`) and only once each turn per source (CR 603.2h: a new object, a new
    /// ability).
    pub(super) fn lpgu_artifact_creature_entered(&mut self, id: ObjId) {
        if !self.types_of(id).creature {
            return;
        }
        let c = self.obj(id).controller;
        let turn = self.turn;
        for src in self.permanents(c).collect::<Vec<_>>() {
            if self.lost_abilities(src) {
                continue;
            }
            let Some(n) = self
                .def_of(src)
                .triggers
                .iter()
                .position(|t| t.when == When::LpGuArtifactCreaturesYouControlEnterOnceEachTurn)
            else {
                continue;
            };
            let zcc = self.obj(src).zcc;
            self.lpgu.once_triggered.retain(|e| e.2 == turn);
            if self.lpgu.once_triggered.iter().any(|e| e.0 == src && e.1 == zcc) {
                continue;
            }
            self.lpgu.once_triggered.push((src, zcc, turn));
            self.batch_trigger(src, n, c);
        }
    }

    /// Losheel (CR 615.1): combat damage to `id`, an attacking artifact creature whose controller
    /// controls a permanent preventing it, is prevented.
    pub(super) fn lpgu_prevents_combat_damage_to(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield || !self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id)) {
            return false;
        }
        let t = self.types_of(id);
        t.artifact
            && t.creature
            && self.permanents(o.controller).any(|x| {
                self.def_of(x)
                    .lp_gu
                    .prevent_combat_damage_to_attacking_artifact_creatures
                    && !self.lost_abilities(x)
            })
    }

    /// River of Tears' one mana ability (CR 605.1a): {B} if `p` played a land this turn, else {U}.
    /// Lands are played only in their controller's own turn (CR 305.2), and `lands_played` is
    /// reset as that turn begins, so it's "this turn" only while `p` is the active player.
    pub(super) fn lpgu_land_mana(&self, p: PlayerId) -> ManaSource {
        let played = self.active == p && self.players[p].lands_played > 0;
        ManaSource::of(&[if played {
            crate::Color::Black
        } else {
            crate::Color::Blue
        }])
    }

    /// The named cost of ability `n` of `id`, if it has one (only lane GU's cards do).
    pub(super) fn lpgu_cost(&self, id: ObjId, n: usize) -> Option<crate::card::LpGuCost> {
        self.def_of(id).lp_gu.named_cost.filter(|e| e.0 == n).map(|e| e.1)
    }

    /// The artifacts `p` could sacrifice for a cost (CR 701.21a: their controller's own).
    fn lpgu_sacrificeable_artifacts(&self, p: PlayerId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&c| self.types_of(c).artifact && !self.cant_be_sacrificed(c))
            .collect()
    }

    /// The `Action::ActivateWith`s for ability `n` of `id`, a named cost: the first artifact to
    /// sacrifice (with enough to sacrifice), or the artifact to return. The costs are paid after
    /// any mana abilities (CR 602.2b, 601.2g-h), so an artifact may make mana and then be returned.
    pub(super) fn lpgu_cost_actions(&self, p: PlayerId, id: ObjId, n: usize) -> Vec<Action> {
        use crate::card::LpGuCost;
        let victims: Vec<ObjId> = match self.lpgu_cost(id, n) {
            Some(LpGuCost::SacrificeArtifacts(k)) => {
                let v = self.lpgu_sacrificeable_artifacts(p);
                if v.len() < k as usize {
                    return Vec::new(); // CR 602.2: a cost that can't be paid can't be activated
                }
                v
            }
            Some(LpGuCost::ReturnArtifact) => self
                .permanents(p)
                .filter(|&c| self.types_of(c).artifact)
                .collect(),
            None => return Vec::new(),
        };
        victims
            .into_iter()
            .map(|c| Action::ActivateWith(id, n, c))
            .collect()
    }

    /// For `Action::ActivateWith(id, n, _)`: how many objects the named cost needs in all, when
    /// more than the one named are picked next (`Decision::PayWithObjects`).
    pub(super) fn lpgu_cost_needs_more(&self, id: ObjId, n: usize) -> Option<u8> {
        match self.lpgu_cost(id, n) {
            Some(crate::card::LpGuCost::SacrificeArtifacts(k)) if k > 1 => Some(k),
            _ => None,
        }
    }

    /// For `Decision::PayWithObjects` on ability `n` of `source`, a named sacrifice: the artifacts
    /// `p` could pick next (not one already `chosen`). `None` for any other ability.
    pub(super) fn lpgu_cost_objects(
        &self,
        p: PlayerId,
        source: ObjId,
        n: usize,
        chosen: &[ObjId],
    ) -> Option<Vec<ObjId>> {
        if !matches!(
            self.lpgu_cost(source, n),
            Some(crate::card::LpGuCost::SacrificeArtifacts(_))
        ) {
            return None;
        }
        Some(
            self.lpgu_sacrificeable_artifacts(p)
                .into_iter()
                .filter(|c| !chosen.contains(c))
                .collect(),
        )
    }

    /// Pays ability `n` of `id`'s named cost with `victim` (and, for a sacrifice, the others picked:
    /// `S16State::cost_extra`). Nothing for any other ability. The victim is moved here, so the
    /// shared victim handling after it finds it gone.
    pub(super) fn lpgu_pay_cost(&mut self, p: PlayerId, id: ObjId, n: usize, victim: Option<ObjId>) {
        let Some(cost) = self.lpgu_cost(id, n) else {
            return;
        };
        let Some(v) = victim else {
            return;
        };
        match cost {
            crate::card::LpGuCost::SacrificeArtifacts(_) => {
                let extra = std::mem::take(&mut self.s16.cost_extra);
                for c in std::iter::once(v).chain(extra) {
                    if self.obj(c).zone == Zone::Battlefield {
                        self.move_to(c, Zone::Graveyard); // CR 701.21a
                        self.sacrificed(c, p);
                    }
                }
            }
            crate::card::LpGuCost::ReturnArtifact => {
                if self.obj(v).zone == Zone::Battlefield {
                    self.move_to(v, Zone::Hand); // its owner's hand
                }
            }
        }
    }

    /// The artifact cards in `p`'s hand.
    fn lpgu_artifacts_in_hand(&self, p: PlayerId) -> Vec<ObjId> {
        self.players[p]
            .hand
            .iter()
            .copied()
            .filter(|&c| self.def_of(c).types.artifact)
            .collect()
    }

    /// Affinity for artifact creatures: the artifact creatures `p` controls.
    pub(super) fn lpgu_artifact_creatures(&self, p: PlayerId) -> u8 {
        self.creatures(p)
            .filter(|&c| self.types_of(c).artifact)
            .count()
            .min(255) as u8
    }

    /// Lane GU's conditions, for `controller`.
    pub(super) fn lpgu_condition(&self, c: &Condition, controller: PlayerId) -> bool {
        match c {
            Condition::LpGuControlNoArtifacts => {
                !self.permanents(controller).any(|x| self.types_of(x).artifact)
            }
            Condition::LpGuYourUpkeep => self.active == controller && self.step == Step::Upkeep,
            _ => false,
        }
    }
}
