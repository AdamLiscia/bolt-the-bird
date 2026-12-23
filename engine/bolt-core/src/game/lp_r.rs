//! Lane R, K'rrik, Son of Yawgmoth (NL 99): the pieces its deck's cards need. Reached only by these
//! cards' scripts (`Effect::LaneLpR` and the lane-R `CardDef::lp_r` flags), so no other card's
//! behaviour depends on them.
//!
//! - Gix's Command: destroy each creature with power 2 or less; its "up to one creature" and "up
//!   to two creature cards" chosen on resolution (`Decision::LpRCountersLifelinkUpToOne`,
//!   `Decision::LpRReturnCreatureCardsUpTo`), not targeted.
//! - Geth, Lord of the Vault: an artifact or creature card target (`Filter::artifact_or_creature_card`)
//!   with mana value X, put onto the battlefield tapped under your control; its owner mills X.
//! - Grave Betrayal: "return it" at the beginning of the next end step (`LpRState::betrayal_returns`,
//!   `When::OpponentCreatureDies` now fills a triggering slot with the creature), a black Zombie.
//! - Lord of the Void: exile the top seven, a creature card among them enters under your control
//!   (`Decision::LpRPutExiledCreature`).
//! - Lake of the Dead: played, it sacrifices a Swamp or goes to the graveyard (as Scorched Ruins,
//!   `LpRExt::enters_sacrificing_a_swamp`, `Decision::LpRSacrificeSwamp`).
//! - Throne of Eldraine: its mana only for monocolored spells of the chosen color, and its draw
//!   ability paid only with mana of that color (`LpRExt::mana_only_monocolored_chosen_color`,
//!   `LpRExt::abilities_chosen_color_mana_only`, both in `payment_sources`). Mana already floating
//!   in the pool isn't checked (as the engine's other restrictions).
//! - Midnight Banshee: a -1/-1 counter on each nonblack creature.
//! - Myojin of Night's Reach: each opponent discards their hand, and its divinity counter as it
//!   enters cast from your hand (`LpRExt::enters_with_kind_counter_if_cast_from_hand`).
//! - Midnight Banshee's wither (`LpRExt::wither`): its damage to a creature is -1/-1 counters, in
//!   its own arm of `deal_damage` (after infect's).

use super::*;
use crate::effect::LpREffect;

/// Lane R's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpRState {
    /// Grave Betrayal: (card, its zcc in the graveyard, who it returns under) at the beginning of
    /// the next end step.
    pub betrayal_returns: Vec<(ObjId, u32, PlayerId)>,
}

impl Game {
    pub(super) fn lpr_effect(&mut self, item: &StackItem, legal: &[bool], e: LpREffect) {
        let p = item.controller;
        match e {
            LpREffect::DestroyAllCreaturesPowerAtMost(n) => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature && self.power(c) <= n)
                    .collect();
                self.w4bugs18_destroy_all(all, true);
            }
            LpREffect::MinusCounterEachNonblack => {
                let ids: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature && !self.colors_of(c)[2])
                    .collect();
                let n = ids.len() as i32;
                let one = self.vorinclex_scale(p, 1); // lane T: Vorinclex
                for id in ids {
                    let m = self.minus_counters_for(id, one); // Vizier of Remedies
                    self.obj_mut(id).counters -= m;
                }
                if n > 0 {
                    self.counters_placed(p, n);
                }
            }
            LpREffect::EachOpponentDiscardsHand => {
                for q in self.opponents(p) {
                    for c in self.players[q].hand.clone() {
                        self.move_to(c, Zone::Graveyard);
                    }
                }
            }
            LpREffect::TwoCountersLifelinkUpToOne => {
                if self.battlefield.iter().any(|&c| self.types_of(c).creature) {
                    self.ask(p, Decision::LpRCountersLifelinkUpToOne);
                }
            }
            LpREffect::ReanimateTappedThenOwnerMillsX(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let owner = self.obj(c).owner;
                if self.obj(c).zone == Zone::Graveyard {
                    self.move_to_under(c, p);
                    self.obj_mut(c).tapped = true; // as `Effect::ReanimateTapped`
                }
                self.mill(owner, item.x as usize); // game/lp_mill.rs
            }
            LpREffect::ReturnAtNextEndStepAsBlackZombie(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let o = self.obj(c);
                    if o.zone == Zone::Graveyard && !self.is_token(c) {
                        self.lpr.betrayal_returns.push((c, o.zcc, p));
                    }
                }
            }
            LpREffect::ExileTopSevenPutCreature => {
                let q = self.damaged_player(item); // Lord of the Void: "that player"
                let mut exiled = Vec::new();
                for _ in 0..7 {
                    let Some(&c) = self.players[q].library.last() else {
                        break;
                    };
                    self.move_to(c, Zone::Exile);
                    exiled.push(c);
                }
                let cards = self.lpr_exiled_creatures(&exiled);
                if !cards.is_empty() {
                    self.ask(p, Decision::LpRPutExiledCreature { cards });
                }
            }
            LpREffect::ReturnCreatureCardsUpTo(n) => {
                if n > 0 && !self.lpr_graveyard_creatures(p).is_empty() {
                    self.ask(p, Decision::LpRReturnCreatureCardsUpTo { left: n - 1 });
                }
            }
        }
    }

    /// Grave Betrayal's returns, at the beginning of the end step (CR 603.7): each card still in
    /// the graveyard comes back under its returner's control with a +1/+1 counter, a black Zombie
    /// in addition to its other colors and types (for as long as it stays on the battlefield).
    pub(super) fn lpr_end_step_returns(&mut self) {
        for (c, zcc, p) in std::mem::take(&mut self.lpr.betrayal_returns) {
            let o = self.obj(c);
            if o.zcc != zcc || o.zone != Zone::Graveyard {
                continue;
            }
            self.move_to_under(c, p);
            if self.obj(c).zone != Zone::Battlefield {
                continue;
            }
            self.add_counters(c, 1); // its replacements (Hardened Scales, doublers) apply
            let mut colors = self.colors_of(c);
            colors[2] = true;
            let change = TypeChange {
                turn: u32::MAX,
                colors: Some(colors),
                subtypes: &["Zombie"],
                ..TypeChange::default()
            };
            self.add_type_change(c, change);
        }
    }

    /// The creature cards in `p`'s graveyard (Gix's Command's choices).
    fn lpr_graveyard_creatures(&self, p: PlayerId) -> Vec<ObjId> {
        self.players[p]
            .graveyard
            .iter()
            .copied()
            .filter(|&c| self.types_of(c).creature)
            .collect()
    }

    /// The Swamps `p` could sacrifice (Lake of the Dead).
    fn lpr_swamps(&self, p: PlayerId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| self.has_subtype(x, "Swamp") && !self.cant_be_sacrificed(x))
            .collect()
    }

    /// Lake of the Dead is played (CR 305.1, the land play is used): "If this land would enter,
    /// sacrifice a Swamp instead." Without a Swamp it goes to the graveyard (CR 614.12: the
    /// replacement can't be done); otherwise the player picks one. As Scorched Ruins.
    pub(super) fn lpr_play_lake(&mut self, p: PlayerId, c: ObjId, from_window: bool) {
        self.players[p].lands_played += 1;
        self.passes = 0;
        if from_window {
            self.close_free_casts();
        }
        if self.lpr_swamps(p).is_empty() {
            self.move_to(c, Zone::Graveyard);
            for q in self.seats() {
                self.fire(q, When::PlayerPlaysLand, None);
            }
            self.give_priority(p);
            return;
        }
        self.ask(p, Decision::LpRSacrificeSwamp { card: c });
    }

    /// The answer to `Decision::LpRSacrificeSwamp`: sacrifice it, and Lake of the Dead enters.
    pub(super) fn lpr_lake_answer(&mut self, p: PlayerId, card: ObjId, a: Action) {
        let Action::Pick(swamp) = a else {
            unreachable!("only Pick is offered");
        };
        if self.obj(swamp).zone == Zone::Battlefield && !self.cant_be_sacrificed(swamp) {
            self.move_to(swamp, Zone::Graveyard);
            self.sacrificed(swamp, p);
        }
        if matches!(
            self.obj(card).zone,
            Zone::Hand | Zone::Graveyard | Zone::Exile | Zone::Library
        ) {
            self.move_to(card, Zone::Battlefield);
        }
        for q in self.seats() {
            self.fire(q, When::PlayerPlaysLand, None);
        }
        self.give_priority(p);
    }

    /// The creature cards among `cards` still in exile (Lord of the Void's choices).
    fn lpr_exiled_creatures(&self, cards: &[ObjId]) -> Vec<ObjId> {
        cards
            .iter()
            .copied()
            .filter(|&c| self.obj(c).zone == Zone::Exile && self.types_of(c).creature)
            .collect()
    }

    /// The answers to a lane R decision `d` for `p`.
    pub(super) fn lpr_answers(&self, p: PlayerId, d: &Decision) -> Vec<Action> {
        let mut v: Vec<Action> = match d {
            Decision::LpRCountersLifelinkUpToOne => self
                .battlefield
                .iter()
                .copied()
                .filter(|&c| self.types_of(c).creature)
                .map(Action::Pick)
                .collect(),
            Decision::LpRReturnCreatureCardsUpTo { .. } => self
                .lpr_graveyard_creatures(p)
                .into_iter()
                .map(Action::Pick)
                .collect(),
            Decision::LpRSacrificeSwamp { .. } => {
                return self.lpr_swamps(p).into_iter().map(Action::Pick).collect();
            }
            Decision::LpRPutExiledCreature { cards } => {
                // "A creature card": not optional.
                return self
                    .lpr_exiled_creatures(cards)
                    .into_iter()
                    .map(Action::Pick)
                    .collect();
            }
            _ => unreachable!("not a lane R decision: {d:?}"),
        };
        v.push(Action::No);
        v
    }

    /// `p` answered the lane R decision `d` with `a`.
    pub(super) fn lpr_decide(&mut self, p: PlayerId, d: Decision, a: Action) {
        match (d, a) {
            (Decision::LpRCountersLifelinkUpToOne, Action::Pick(c)) => {
                self.add_counters(c, 2);
                let zcc = self.obj(c).zcc;
                self.until_eot.push(Modifier {
                    obj: c,
                    zcc,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::LIFELINK,
                    dies: None,
                });
            }
            (Decision::LpRReturnCreatureCardsUpTo { left }, Action::Pick(c)) => {
                self.move_to(c, Zone::Hand);
                if left > 0 && !self.lpr_graveyard_creatures(p).is_empty() {
                    self.ask(p, Decision::LpRReturnCreatureCardsUpTo { left: left - 1 });
                }
            }
            (Decision::LpRPutExiledCreature { .. }, Action::Pick(c)) => self.move_to_under(c, p),
            _ => {} // `No`: none (or no more)
        }
    }

    /// Myojin of Night's Reach: one divinity counter (its kind counter) if it entered as the
    /// resolving spell cast from its owner's hand.
    pub(super) fn lpr_enters_with_kind_counter_if_cast_from_hand(&mut self, id: ObjId, from: Zone) {
        if from == Zone::Stack && self.obj(id).from_hand {
            let n = self.vorinclex_scale(self.obj(id).controller, 1); // lane T: Vorinclex
            self.obj_mut(id).kind_counters += n;
            self.counters_placed(self.obj(id).controller, n);
        }
    }

    /// Whether `source` has wither (Midnight Banshee).
    pub(super) fn lpr_wither(&self, source: ObjId) -> bool {
        if self.w4c_dmgmod.on && self.w4c_dmgmod_withers() {
            return true; // Everlasting Torment (game/w4c_dmgmod.rs)
        }
        match self.w4lk_from(source) {
            Some(e) => e.deals.wither, // as it last was (game/w4c_lastknown.rs)
            None => self.def_of(source).lp_r.wither && !self.lost_abilities(source),
        }
    }

    /// Wither (CR 702.80): `amount` damage from `source` to the creature `id` is dealt as that many
    /// -1/-1 counters, not marked damage; deathtouch and "is dealt damage" still apply.
    pub(super) fn lpr_wither_damage(&mut self, source: ObjId, id: ObjId, amount: i32, deathtouch: bool) {
        if amount <= 0 {
            return;
        }
        let by = self.w4lk_controller(source);
        let n = self.vorinclex_scale(by, amount); // lane T: Vorinclex
        let n = self.minus_counters_for(id, n); // Vizier of Remedies
        self.obj_mut(id).counters -= n;
        self.counters_placed(by, n);
        if self.w3ch.on && n > 0 {
            self.w3ch_put_on_creature(by, id); // game/w3c_h.rs
        }
        let turn = self.turn;
        let o = self.obj_mut(id);
        if o.damage_by.0 != turn {
            o.damage_by = (turn, [0; MAX_SEATS]);
        }
        o.damage_by.1[by] += amount;
        o.deathtouched |= deathtouch;
        let before = self.triggered.len();
        self.fire_source(id, When::DealtDamage);
        for t in &mut self.triggered[before..] {
            t.amount = amount;
            t.extra = t.extra.or(Some(source));
        }
        self.w4c_lastpower_about(before, source);
        if self.lppb.g5.damage_seen {
            self.g5_damaged(id, amount); // Smaug (game/grow5.rs)
        }
        if self.w4c_dmgmod.on {
            self.w4c_dmgmod_withered(id, amount); // game/w4c_dmgmod.rs
        }
    }

    /// Throne of Eldraine's mana (`LpRExt::mana_only_monocolored_chosen_color`): only for a
    /// monocolored spell of the chosen color. Every other source may pay as before.
    pub(super) fn lpr_mana_may_pay(&self, source: ObjId, spell: PayFor) -> bool {
        if !self.def_of(source).lp_r.mana_only_monocolored_chosen_color {
            return true;
        }
        let Some(chosen) = self.obj(source).chosen_color else {
            return false;
        };
        match spell {
            PayFor::Spell(c) => {
                let colors = self.colors_of(c);
                colors.iter().filter(|&&b| b).count() == 1 && colors[chosen as usize]
            }
            PayFor::Ability(_) | PayFor::Other | PayFor::OmenSpell(_) => false,
        }
    }

    /// Throne of Eldraine's "Spend only mana of the chosen color to activate this ability."
    /// (`LpRExt::abilities_chosen_color_mana_only`): paying for its ability, a source counts only
    /// for the chosen color, and one that can't make it doesn't pay. Anything else: unchanged.
    pub(super) fn lpr_chosen_color_only(
        &self,
        id: ObjId,
        m: ManaSource,
        spell: PayFor,
    ) -> Option<(ObjId, ManaSource)> {
        let PayFor::Ability(src) = spell else {
            return Some((id, m));
        };
        if !self.def_of(src).lp_r.abilities_chosen_color_mana_only {
            return Some((id, m));
        }
        let c = self.obj(src).chosen_color? as usize;
        m.colors[c].then(|| (id, ManaSource::of(&[crate::Color::ALL[c]])))
    }
}
