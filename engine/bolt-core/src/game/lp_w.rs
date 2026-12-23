//! Lane W, Witherbloom, the Balancer (NL 608): the pieces its deck's cards need. Reached only by
//! these cards' scripts (`Effect::LaneLpW`, the lane-W `Filter`, `ZonesExt` and `Reduction` fields,
//! `When::LpWBecomesTargetOfOpponent`), so no other card's behaviour depends on them.
//!
//! - Plague Wind, In Garruk's Wake: destroy all creatures (and planeswalkers) you don't control.
//! - Diabolic Revelation: search for up to X cards of any kind (`Decision::Search`).
//! - Eternal Scourge: cast from exile (`ZonesExt::cast_from_exile`), and "When this creature becomes
//!   the target of a spell or ability an opponent controls, exile this creature."
//! - Lifestream's Blessing: X fixed as it's cast (`ZonesExt::amount_greatest_power_on_cast`), life
//!   if it was cast from exile.
//! - Agadeem's Awakening: targets with different mana values (`Filter::different_mana_value`).
//! - Verdant Command: "target loyalty ability of a planeswalker" (`Filter::loyalty_ability`), and
//!   "Target player creates two tapped ... tokens".
//! - Szat's Will: exile the opponents' graveyards, tokens per the greatest power exiled.
//! - Tend the Pests: tokens per the sacrificed creature's power.
//! - Hagra Mauling's cost reduction, Witherbloom's affinity for instants and sorceries (in
//!   `Game::mana_ext_discount`), Sprout Swarm's buyback for mana, the Pilot token's crew bonus
//!   (`Game::crew_power`).

use super::*;
use crate::effect::LpWEffect;

impl Game {
    pub(super) fn lpw_effect(&mut self, item: &StackItem, legal: &[bool], e: LpWEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpWEffect::DestroyAllYouDontControl {
                planeswalkers,
                no_regen,
            } => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.obj(c).controller != p)
                    .filter(|&c| {
                        let t = self.types_of(c);
                        t.creature || (planeswalkers && t.planeswalker)
                    })
                    .collect();
                for c in all {
                    if no_regen {
                        self.destroy_no_regen(c);
                    } else {
                        self.destroy(c);
                    }
                }
            }
            LpWEffect::SearchAnyUpToX => {
                if item.x > 0 {
                    self.ask(
                        p,
                        Decision::Search {
                            what: SearchFor::Any,
                            to: SearchTo::Hand,
                            left: item.x,
                        },
                    );
                } else {
                    self.finish_search(p, SearchTo::Hand, None); // "then shuffle"
                }
            }
            LpWEffect::ExileSource => {
                if self.still_same_source(item) && self.obj(src).zone == Zone::Battlefield {
                    self.move_to(src, Zone::Exile);
                }
            }
            LpWEffect::DrawAmountGainTwiceIfCastFromExile => {
                let x = item.amount.max(0);
                for _ in 0..x {
                    self.draw(p);
                }
                let from_exile = self.obj(src).zone == Zone::Stack && self.obj(src).from_exile;
                if from_exile && item.kind == StackKind::Spell && x > 0 {
                    self.gain_life(p, 2 * x);
                }
            }
            LpWEffect::TargetPlayerCreatesTapped { slot, def, n } => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    for _ in 0..n {
                        self.create_token(q, def);
                        for t in self.last_created.clone() {
                            self.obj_mut(t).tapped = true;
                        }
                    }
                }
            }
            LpWEffect::ExileOpponentsGraveyardsTokensPerGreatestPower { def } => {
                let mut greatest = 0;
                for q in self.opponents(p) {
                    for c in self.players[q].graveyard.clone() {
                        self.move_to(c, Zone::Exile);
                        if self.obj(c).zone == Zone::Exile && self.def_of(c).types.creature {
                            greatest = greatest.max(self.def_of(c).power);
                        }
                    }
                }
                for _ in 0..greatest.max(0) {
                    self.create_token(p, def);
                }
            }
            LpWEffect::CopySourceSpellPerSacrificed => {
                // As replicate's copies (`Effect::CopySourceSpellPerReplicate`): onto the stack
                // with the spell's choices; each is a copy for magecraft.
                let snap = self
                    .cast_snapshots
                    .iter()
                    .rev()
                    .find(|s| s.source == src)
                    .cloned();
                if let Some(snap) = snap {
                    for _ in 0..snap.x {
                        let copy = StackItem {
                            kind: StackKind::SpellCopy,
                            controller: p,
                            ..snap.clone()
                        };
                        self.push_item(copy);
                        self.copied_or_cast_instant_sorcery(p, snap.source);
                    }
                }
            }
            LpWEffect::TokensPerSacrificedPower { def } => {
                let n = item.extra.map_or(0, |v| self.obj(v).last_power).max(0);
                for _ in 0..n {
                    self.create_token(p, def);
                }
            }
        }
    }

    /// Plumb the Forbidden: the creatures `p` could still sacrifice for `card`'s additional cost,
    /// with `chosen` picked already.
    pub(super) fn lpw_more_creatures(&self, p: PlayerId, card: ObjId, chosen: &[ObjId]) -> Vec<ObjId> {
        self.creatures(p)
            .filter(|&c| c != card && !chosen.contains(&c) && !self.cant_be_sacrificed(c))
            .collect()
    }

    /// Plumb the Forbidden, cast with `chosen` (at least one) to sacrifice: asks for more while
    /// there are more, else casts it.
    pub(super) fn lpw_sacrifice_more(&mut self, p: PlayerId, card: ObjId, chosen: Vec<ObjId>) {
        if self.lpw_more_creatures(p, card, &chosen).is_empty() {
            self.lpw_cast_sacrificing(p, card, chosen);
        } else {
            self.ask(p, Decision::LpWSacrificeMoreCreatures { card, chosen });
        }
    }

    /// `Decision::LpWSacrificeMoreCreatures` answered: `Pick` adds a creature, `Yes` casts.
    pub(super) fn lpw_sacrifice_more_answered(
        &mut self,
        p: PlayerId,
        card: ObjId,
        mut chosen: Vec<ObjId>,
        a: Action,
    ) {
        match a {
            Action::Pick(c) => {
                chosen.push(c);
                self.lpw_sacrifice_more(p, card, chosen);
            }
            _ => self.lpw_cast_sacrificing(p, card, chosen),
        }
    }

    /// Casts `card` with the first of `chosen` as its additional cost's creature (sacrificed as
    /// casualty's is) and X the number chosen; the others are sacrificed as the cost is paid.
    fn lpw_cast_sacrificing(&mut self, p: PlayerId, card: ObjId, chosen: Vec<ObjId>) {
        let mode = CastMode {
            x: chosen.len().min(u8::MAX as usize) as u8,
            ..CastMode::with(chosen[0])
        };
        self.cast(p, card, mode);
        if self.pay_failed.is_some() {
            return; // `apply` rolls the cast back
        }
        for &c in &chosen[1..] {
            if self.obj(c).zone == Zone::Battlefield && self.obj(c).controller == p {
                self.move_to(c, Zone::Graveyard);
                self.sacrificed(c, p);
            }
        }
    }

    /// Hagra Mauling: whether `p`'s opponent controls no basic lands.
    pub(super) fn lpw_opponent_controls_no_basic_land(&self, p: PlayerId) -> bool {
        self.opponents(p).any(|q| {
            !self
                .permanents(q)
                .any(|x| self.types_of(x).land && self.types_of(x).basic)
        })
    }

    /// `Filter::different_mana_value` (Agadeem's Awakening): `x` doesn't share a mana value with
    /// another target of the item chosen for a slot with that flag. While choosing, `x` isn't among
    /// the targets yet; on resolution it is, and is skipped.
    pub(super) fn lpw_different_mana_value_ok(&self, item: &StackItem, x: ObjId) -> bool {
        let mv = self.def_of(x).cost.mana_value();
        let filters = &self.ability_of(item).targets;
        !item.targets.iter().enumerate().any(|(i, &c)| {
            filters.get(i).is_some_and(|g| g.different_mana_value)
                && matches!(c, Chosen::Object(y, _) if y != x && self.def_of(y).cost.mana_value() == mv)
        })
    }

    /// `Filter::loyalty_ability` (Verdant Command): the topmost ability of `id` on the stack is a
    /// loyalty ability (of a planeswalker, CR 606).
    pub(super) fn lpw_loyalty_ability_on_stack(&self, id: ObjId) -> bool {
        self.ability_on_stack(id)
            .is_some_and(|i| matches!(self.items[i].kind, StackKind::Loyalty(_)))
    }

    /// Eternal Scourge: each permanent `item` targets that an opponent of its controller controls
    /// fires its "When this creature becomes the target of a spell or ability an opponent controls"
    /// (once per spell or ability, however many of its targets it is).
    pub(super) fn lpw_targeted_by_opponent(&mut self, item: &StackItem) {
        let mut seen = Vec::new();
        for &t in &item.targets {
            if let Chosen::Object(id, _) = t {
                let o = self.obj(id);
                if o.zone == Zone::Battlefield && o.controller != item.controller && !seen.contains(&id) {
                    seen.push(id);
                    self.fire_source(id, When::LpWBecomesTargetOfOpponent);
                }
            }
        }
    }

    /// Lifestream's Blessing: the spell's amount as `card` is cast by `p`, the greatest power among
    /// creatures `p` controls (`ZonesExt::amount_greatest_power_on_cast`); 0 for every other spell.
    pub(super) fn lpw_cast_amount(&self, p: PlayerId, card: ObjId) -> i32 {
        if !self.def_of(card).zones.amount_greatest_power_on_cast {
            return 0;
        }
        self.creatures(p).map(|c| self.power(c)).max().unwrap_or(0).max(0)
    }

    /// The power `c` crews Vehicles and saddles Mounts with (CR 702.122a, 702.171a): its power,
    /// plus the Pilot token's "as though its power were 2 greater"; never below 0.
    pub(super) fn crew_power(&self, c: ObjId) -> i32 {
        if let Some(n) = self.w3co.on.then(|| self.w3co_crew_toughness(c)).flatten() {
            return n; // Interface Ace (game/w3c_o.rs)
        }
        let plus = if self.lost_abilities(c) {
            0
        } else {
            self.def_of(c).zones.crews_as_power_plus
        };
        (self.power(c) + plus).max(0)
    }
}
