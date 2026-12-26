//! Lane S, round 16: the pieces Nezahal, Titans' Nest, Rally the Galadhrim, Lae'zel and Faerie
//! Artisans need. Reached only by these cards' scripts (and Lae'zel's flag).
//!
//! - "Choose N objects to pay a cost", modelled on crew: `Action::ActivateWith` or
//!   `Action::CastWith` names the first object, then `Decision::PayWithObjects` picks the rest with
//!   `Pick` (`No`: nothing is paid). Nezahal's "Discard three cards" (`Activated::discard_cards`)
//!   and conspire's second creature (`ZonesExt::conspire`).
//! - Titans' Nest's restricted {C} (`S16State::colored_spell_mana`, spent in
//!   `after_creature_mana` on a spell that's one or more colors without {X}).
//! - Lae'zel's "that many plus one of each kind" (`ZonesExt::your_counters_plus_one`), read where
//!   counters are scaled (`add_counters`, entering counters, loyalty, proliferate, energy).
//! - `When::CreatureOpponentControlsEnters` carries the entering creature (Faerie Artisans' "that
//!   creature"), and the tokens each Artisans created are remembered.

use super::*;
use crate::effect::S16Effect;

/// What a `Decision::PayWithObjects` pays for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectsCost {
    /// Activated ability `n` of the source (Nezahal: "Discard three cards").
    Activate(usize),
    /// Conspire: the second untapped creature you control sharing a color with the source spell.
    Conspire,
    /// Lane EC: the creatures to sacrifice for the source spell's alternative cost (Demon of Death's
    /// Gate: three black creatures, game/lp_ec.rs).
    LpEcAltSacrifice,
    /// Lane EC: the creatures to tap for it (Sephara: four with flying).
    LpEcAltTap,
    /// Lane EC: the permanents to return to hand for it (Gush, Thwart, Ensnare: Islands).
    LpEcAltReturn,
    /// Lane PA: the artifact to sacrifice as the source spell's additional cost, cast with this X
    /// (Reshape, game/lp_pa.rs).
    LpPaSacrificeForX(u8),
    /// Pool-grow round 2 (lane PC): the artifacts and creatures tapped to help pay the Unagi's
    /// ward—waterbend, each paying {1} (game/gr_pc.rs).
    GrPcWaterbend,
    /// Push 5 core, lane std1: the creatures tapped for the source spell's teamwork; `need` is the
    /// total power N (game/w5c_std1.rs).
    W5cStd1Teamwork,
    /// Push 5 core, lane meta4: the objects for the source spell's object cost; `need` is how many
    /// or their total mana value (game/w5c_meta4.rs).
    W5cMeta4,
    /// Push 5 core, lane cost2: the artifacts and creatures tapped to help pay the source's waterbend,
    /// each paying {1} (game/w5c_cost2.rs).
    W5cCost2Waterbend,
}

/// Lane S's round-16 state on [`Game`].
#[derive(Clone, Debug)]
pub struct S16State {
    /// The other objects a `Decision::PayWithObjects` picked for an activation, paid with its named
    /// one (as `Game::crew_extra`).
    pub cost_extra: Vec<ObjId>,
    /// Titans' Nest's {C}, spendable only on a spell that's one or more colors without {X}: per
    /// player, the amount and the turn and step it was added in (it empties with the pool).
    pub colored_spell_mana: Seats<(u32, u32, Step)>,
    /// Faerie Artisans: (the Artisans, its zone-change count, a token it created).
    pub artisans_tokens: Vec<(ObjId, u32, ObjId)>,
}

impl Default for S16State {
    fn default() -> Self {
        S16State {
            cost_extra: Vec::new(),
            colored_spell_mana: [(0, 0, Step::PreGame); MAX_SEATS],
            artisans_tokens: Vec::new(),
        }
    }
}

impl Game {
    pub(super) fn s16_effect(&mut self, item: &StackItem, legal: &[bool], e: S16Effect) {
        let p = item.controller;
        let src = item.source;
        match e {
            S16Effect::ExileSelfReturnTappedAtEnd => {
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    self.move_to(src, Zone::Exile);
                    if self.obj(src).zone == Zone::Exile && !self.is_token(src) {
                        let zcc = self.obj(src).zcc;
                        self.delayed_returns_tapped.push((src, zcc));
                    }
                }
            }
            S16Effect::AddColorlessForColoredSpells => {
                let (now, turn, step) = self.s16.colored_spell_mana[p];
                let now = if turn == self.turn && step == self.step {
                    now
                } else {
                    0
                };
                self.s16.colored_spell_mana[p] = (now + 1, self.turn, self.step);
            }
            S16Effect::CopyIfConspired => {
                let snap = self
                    .cast_snapshots
                    .iter()
                    .rev()
                    .find(|s| s.source == src)
                    .cloned();
                if let Some(snap) = snap.filter(|s| s.extra.is_some()) {
                    let copy = StackItem {
                        kind: StackKind::SpellCopy,
                        controller: p,
                        ..snap.clone()
                    };
                    // "You may choose a new target for the copy" (CR 707.10c).
                    self.pending_copies.push(copy);
                    self.copied_or_cast_instant_sorcery(p, snap.source);
                }
            }
            S16Effect::ArtifactCopyExileOthers(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let def = self.obj(c).def;
                let made: Vec<ObjId> = (0..self.token_doubling(p))
                    .map(|_| {
                        let id = self.add_card(p, def, Zone::Hand);
                        self.obj_mut(id).copy_token = true;
                        self.obj_mut(id).also_artifact = true;
                        self.move_to(id, Zone::Battlefield);
                        self.obj_mut(id).also_artifact = true;
                        id
                    })
                    .collect();
                self.last_created = made.clone();
                let zcc = self.obj(src).zcc;
                // "Then exile all other tokens created with this creature."
                let others: Vec<ObjId> = self
                    .s16
                    .artisans_tokens
                    .iter()
                    .filter(|e| e.0 == src && e.1 == zcc && !made.contains(&e.2))
                    .map(|e| e.2)
                    .filter(|&t| self.obj(t).zone == Zone::Battlefield)
                    .collect();
                for t in others {
                    self.move_to(t, Zone::Exile);
                }
                let s = &mut self.s16.artisans_tokens;
                s.retain(|e| e.0 != src || e.1 != zcc);
                s.extend(made.into_iter().map(|t| (src, zcc, t)));
            }
        }
    }

    /// Whether `c` has conspire.
    pub(super) fn s16_conspires(&self, c: ObjId) -> bool {
        self.def_of(c).zones.conspire
    }

    /// The objects `p` could pick next for `cost` of `source`, with `chosen` picked already.
    pub(super) fn s16_cost_objects(
        &self,
        p: PlayerId,
        source: ObjId,
        cost: ObjectsCost,
        chosen: &[ObjId],
    ) -> Vec<ObjId> {
        match cost {
            ObjectsCost::Activate(n) => {
                if self.grpc.on && self.grpc7_is_craft(source, n) {
                    return self.grpc7_craft_materials(p, source, chosen); // craft (game/gr_pc7.rs)
                }
                if let Some(v) = self.lppa_cost_objects(p, source, n, chosen) {
                    return v; // Baba Lysaga (game/lp_pa.rs)
                }
                if self.w5ccost1.on {
                    if let Some(v) = self.w5ccost1_cost_objects(p, source, n, chosen) {
                        return v; // an object cost (game/w5c_cost1.rs)
                    }
                }
                if self.w5cm6.on {
                    if let Some(mut v) = self.w5cm6_cost_objects(p, source, n, chosen) {
                        if self.w5cmod1.on {
                            v.retain(|&c| self.w5cmod1_graveyard_cost_ok(source, c));
                            // game/w5c_mod1.rs
                        }
                        return v; // "Exile N cards from your graveyard" (game/w5c_meta6.rs)
                    }
                }
                if let Some(v) = self.lphz_cost_objects(p, source, n, chosen) {
                    return v; // Thornvault Forager's forage (game/lp_hz.rs)
                }
                if let Some(v) = self.lpgu_cost_objects(p, source, n, chosen) {
                    return v; // Kuldotha Forgemaster (game/lp_gu.rs)
                }
                if self.activated_of(source, n).discard_cards == 0 {
                    return Vec::new();
                }
                self.players[p]
                    .hand
                    .iter()
                    .copied()
                    .filter(|&c| c != source && !chosen.contains(&c))
                    .collect()
            }
            ObjectsCost::Conspire => {
                let colors = self.colors_of(source);
                let raw: Vec<ObjId> = self
                    .creatures(p)
                    .filter(|&c| c != source && !chosen.contains(&c) && !self.obj(c).tapped)
                    .filter(|&c| (0..5).any(|k| colors[k] && self.colors_of(c)[k]))
                    .collect();
                // Cheap first: with every candidate tapped too, any pick leaves it payable.
                let all: Vec<ObjId> = chosen.iter().chain(raw.iter()).copied().collect();
                if all.is_empty() || self.s16_conspire_affordable(p, source, &all) {
                    return raw;
                }
                raw.into_iter()
                    .filter(|&c| {
                        let mut tapped = chosen.to_vec();
                        tapped.push(c);
                        self.s16_conspire_affordable(p, source, &tapped)
                    })
                    .collect()
            }
            ObjectsCost::LpEcAltSacrifice => self.lpec_alt_options(p, source, 0, chosen),
            ObjectsCost::LpEcAltTap => self.lpec_alt_options(p, source, 1, chosen),
            ObjectsCost::LpEcAltReturn => self.lpec_alt_options(p, source, 2, chosen),
            ObjectsCost::LpPaSacrificeForX(x) => self.lppa_x_sacrifice_options(p, source, x), // Reshape
            ObjectsCost::GrPcWaterbend => self.grpc_waterbend_options(p, chosen),             // the Unagi
            ObjectsCost::W5cStd1Teamwork => self.w5cstd1_teamwork_options(p, source, chosen), // teamwork
            ObjectsCost::W5cMeta4 => self.w5cm4_options(p, source, chosen), // game/w5c_meta4.rs
            ObjectsCost::W5cCost2Waterbend => self.w5cc2_options(p, chosen), // game/w5c_cost2.rs
        }
    }

    /// Whether `c` can still be cast with `tapped` tapped for conspire: tapping a creature that
    /// makes mana can leave the spell unpaid.
    fn s16_conspire_affordable(&self, p: PlayerId, c: ObjId, tapped: &[ObjId]) -> bool {
        if !self.untapped_sources(p).iter().any(|s| tapped.contains(&s.0)) {
            return true;
        }
        let mut g = self.clone();
        for &t in tapped {
            g.obj_mut(t).tapped = true;
        }
        g.mode_affordable(p, c, CastMode::with(tapped[0]))
    }

    /// Conspire: each plain cast of `c` may also tap two creatures (`Action::CastWith` naming the
    /// first, when a second is there to pick).
    pub(super) fn s16_with_conspire(
        &self,
        p: PlayerId,
        c: ObjId,
        mut modes: Vec<(Action, CastMode)>,
    ) -> Vec<(Action, CastMode)> {
        if !self.s16_conspires(c) || !modes.iter().any(|m| m.0 == Action::Cast(c)) {
            return modes;
        }
        let firsts = self.s16_cost_objects(p, c, ObjectsCost::Conspire, &[]);
        if firsts.len() < 2 {
            return modes; // two creatures to tap, or no conspire
        }
        for x in firsts {
            if !self
                .s16_cost_objects(p, c, ObjectsCost::Conspire, &[x])
                .is_empty()
            {
                modes.push((Action::CastWith(c, x), CastMode::with(x)));
            }
        }
        modes
    }

    /// Answers `Decision::PayWithObjects`: `Pick` adds an object (paying once `need` are picked),
    /// anything else pays nothing.
    pub(super) fn s16_answer_pay_with_objects(
        &mut self,
        p: PlayerId,
        source: ObjId,
        cost: ObjectsCost,
        mut chosen: Vec<ObjId>,
        need: u8,
        a: Action,
    ) {
        if a == Action::Yes
            && (self.lppa_up_to_cost(source, cost) || (self.grpc.on && self.grpc7_craft_cost(source, cost)))
        {
            // Baba Lysaga: "up to three", paid with the ones picked (game/lp_pa.rs).
            if let ObjectsCost::Activate(n) = cost {
                self.s16.cost_extra = chosen[1..].to_vec();
                self.activate(p, source, n, Some(chosen[0]));
            }
            return;
        }
        let Action::Pick(x) = a else {
            self.lp_ec.alt_chosen = None; // lane EC: an alternative cost's picks are dropped too
            self.give_priority(p); // not paid: nothing happened
            return;
        };
        chosen.push(x);
        if chosen.len() < need as usize {
            self.ask(
                p,
                Decision::PayWithObjects {
                    source,
                    cost,
                    chosen,
                    need,
                },
            );
            return;
        }
        match cost {
            ObjectsCost::Activate(n) => {
                self.s16.cost_extra = chosen[1..].to_vec();
                self.activate(p, source, n, Some(chosen[0]));
            }
            ObjectsCost::Conspire => {
                for &c in &chosen {
                    self.become_tapped(c);
                }
                self.cast(p, source, CastMode::with(chosen[0]));
            }
            ObjectsCost::LpEcAltSacrifice => self.lpec_alt_picked(p, source, 0, chosen),
            ObjectsCost::LpEcAltTap => self.lpec_alt_picked(p, source, 1, chosen),
            ObjectsCost::LpEcAltReturn => self.lpec_alt_picked(p, source, 2, chosen),
            ObjectsCost::LpPaSacrificeForX(x) => self.lppa_cast_x_with(p, source, x, chosen[0]),
            ObjectsCost::GrPcWaterbend => {}     // answered in game/gr_pc.rs
            ObjectsCost::W5cStd1Teamwork => {}   // answered in game/w5c_std1.rs
            ObjectsCost::W5cMeta4 => {}          // answered in game/w5c_meta4.rs
            ObjectsCost::W5cCost2Waterbend => {} // answered in game/w5c_cost2.rs
        }
    }

    /// Titans' Nest's {C} `p` has now for `spell`: only a spell that's one or more colors without
    /// {X} in its mana cost.
    pub(super) fn s16_colored_spell_mana_for(&self, p: PlayerId, spell: PayFor) -> u32 {
        let (n, turn, step) = self.s16.colored_spell_mana[p];
        if n == 0 || turn != self.turn || step != self.step {
            return 0;
        }
        match spell {
            PayFor::Spell(c) if self.colors_of(c).iter().any(|&b| b) && self.def_of(c).cost.x == 0 => n,
            _ => 0,
        }
    }

    /// How many Lae'zels `p` controls: each adds one counter of each kind `p` puts on a creature or
    /// planeswalker they control or on themselves.
    pub(super) fn s16_laezels(&self, p: PlayerId) -> i32 {
        self.permanents(p)
            .filter(|&x| self.def_of(x).zones.your_counters_plus_one && !self.lost_abilities(x))
            .count() as i32
    }

    /// Lae'zel's extra counters when `putter` puts counters on `on`: one per Lae'zel, if `on` is a
    /// creature or planeswalker `putter` controls.
    pub(super) fn s16_laezel_plus(&self, putter: PlayerId, on: ObjId) -> i32 {
        let t = self.types_of(on);
        if self.obj(on).controller != putter || !(t.creature || t.planeswalker) {
            return 0;
        }
        self.s16_laezels(putter)
    }
}
