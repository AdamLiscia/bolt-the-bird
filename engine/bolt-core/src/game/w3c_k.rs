//! Push 3 core, lane K: bug fixes found by the card lanes. Each fix is reached only by the cards
//! it names, so every other game plays as before.
//!
//! - Alternative costs that cost no life (CR 118.9): `finish_cast` pays 2 life per Phyrexian pip
//!   (or Defiler of Vigor's 2) for any alternative cost it doesn't recognise. Madness, mayhem,
//!   sneak, web-slinging, miracle, Darksteel Monolith's {0} and Commandeer's pitch are named
//!   here, so they no longer pay it.
//! - "Defending player controls more lands than you" (Aerial Surveyor):
//!   `Condition::W3cKDefendingPlayerControlsMoreLands`, the player the source attacks, not any
//!   opponent (`OpponentControlsMoreLands`, which stays "an opponent").
//! - Each target a different player (`LpPbExt::distinct_player_targets`): `trigger_can_target` no
//!   longer passes a "target player" word with fewer legal players than slots, so a mode or a
//!   mode set needing more different players than there are is not offered (Vindictive Lich,
//!   Call the Coppercoats).
//! - `W3cKEffect::AttachAnyNumberToSource`: Heavenly Blademaster's enters trigger attaches to the
//!   source itself, which no target slot can name. `W3cKEffect::ShieldCounterOnSlot`: a shield
//!   counter on a target permanent.
//! - `Effect::ExileTopToPlayAll` at more than two players: "until the end of your next turn" is
//!   the number of the controller's next turn (`Game::next_turn_of`), not two turns on.
//! - `When::W3cKPlayerSacrificesAPermanent` (Mayhem Devil): every permanent's, and the
//!   sacrificed one's own (CR 603.10a: it looks back in time, so it sees itself leave).
//! - More than two players: "whenever one or more [subtype]s / artifact creatures you control
//!   deal combat damage to a player" triggers once for each player dealt damage, with that player
//!   as `about` (Thopter Spy Network, The Odd Acorn Gang, ...). Two players: unchanged.
//! - Tribal lords (`Scope::OtherYourSubtype`, `OtherYourSubtypePermanents`,
//!   `YourUntappedSubtype`) read base subtypes (no statics: game/subtype_depth.rs's loop guard)
//!   and now count changeling too, printed or copied (CR 702.73a), which reads no static.
//! - Surveil 2+: the cards kept go back on top in any order (CR 701.25a), asked as scry's
//!   `Decision::ScryOrder` once two or more are kept.
//! - Cast triggers and cast-type checks (`finish_cast`) read an Omen, Adventure or prepared
//!   half's own types (CR 715.3, 702.181): that instant or sorcery, not the card's creature.
//! - `ZonesExt::enchanted_cant_attack_or_block` works on an Aura with no static ability (Cage of
//!   Hands): every permanent attached to the creature is checked, not only static sources.
//! - A copy of a card ceasing to exist in a graveyard (CR 704.5e: a resolved copy of a prepare
//!   spell) isn't a card leaving it: no "cards leave your graveyard" (Kirol, Owlin Historian).
//! - `When::AnotherYouControlEntersWithSubtype` fills a first `triggering` slot with the entering
//!   permanent (Be'lakor), as `SubtypeYouControlEnters` does. No live card's first slot is one.

use super::*;
use crate::effect::W3cKEffect;

/// Lane K's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W3cKState {
    /// The cards kept on top so far in the surveil being answered (`Decision::Surveil`).
    pub surveil_kept: Vec<ObjId>,
    /// How many lands each player who left the game controlled as they left (CR 800.4: last known
    /// information about them). More than two players only.
    lands_as_left: Seats<u32>,
}

impl Game {
    /// Whether `item`, cast for an alternative cost, used one of the costs `spell_cost` prices
    /// with no life (the arms of its `mode.alt` match ahead of the Phyrexian and Defiler ones).
    pub(super) fn w3ck_alt_costs_no_life(&self, item: &StackItem) -> bool {
        let (p, c) = (item.controller, item.source);
        let d = self.def_of(c);
        // Commandeer: two blue cards exiled rather than its mana cost.
        (d.gr_pc.pitch_blue > 0 && item.extra.is_some() && !item.flashback)
            || d.lp_pb.sneak.is_some()
            || (self.grpd.web && self.grpd_web_cost(p, c).is_some())
            || d.lp_pb.mayhem.is_some()
            || d.mana_ext.madness.is_some()
            || d.lp_ns.miracle.is_some()
            || (Game::phyrexian_pips(d) == 0 && self.monolith_alt(p, c))
    }

    /// `Condition::W3cKDefendingPlayerControlsMoreLands`: the defending player of `source`
    /// controls more lands than `controller`.
    pub(super) fn w3ck_defending_player_more_lands(&self, controller: PlayerId, source: ObjId) -> bool {
        self.w3ck_player_more_lands(controller, self.defending_player(source))
    }

    /// Whether `q` controls more lands than `controller`, or did as they left the game.
    pub(super) fn w3ck_player_more_lands(&self, controller: PlayerId, q: PlayerId) -> bool {
        let theirs = if self.n_players() > 2 && self.has_left(q) {
            self.w3ck.lands_as_left[q]
        } else {
            self.w3ck_lands(q)
        };
        q != controller && theirs > self.w3ck_lands(controller)
    }

    fn w3ck_lands(&self, q: PlayerId) -> u32 {
        self.permanents(q).filter(|&x| self.types_of(x).land).count() as u32
    }

    /// `who` are about to leave the game.
    pub(super) fn w3ck_note_lands(&mut self, who: &[PlayerId]) {
        for &q in who {
            self.w3ck.lands_as_left[q] = self.w3ck_lands(q);
        }
    }

    /// Whether every player target of `item` must be a different player, so a word of N player
    /// slots needs N legal players (`LpPbExt::distinct_player_targets`, game/lp_pb.rs).
    pub(super) fn w3ck_players_must_differ(&self, item: &StackItem) -> bool {
        self.def_of(item.source).lp_pb.distinct_player_targets
    }

    /// Lane K's effects, from `run_effect`.
    pub(super) fn w3ck_effect(&mut self, item: &StackItem, legal: &[bool], e: W3cKEffect) {
        let p = item.controller;
        match e {
            W3cKEffect::AttachAnyNumberToSource => {
                let src = item.source;
                let o = self.obj(src);
                if o.zone != Zone::Battlefield || o.controller != p {
                    return;
                }
                let to = Chosen::Object(src, o.zcc);
                if !self.lpf_attach_any_options(p, to).is_empty() {
                    self.ask(p, Decision::LpFAttachAnyNumber { to });
                }
            }
            W3cKEffect::ShieldCounterOnSlot(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Battlefield && self.add_counter_kind(id, 12) > 0 {
                        self.counters_placed(p, 1);
                        self.counter_put_on(id);
                    }
                }
            }
        }
    }

    /// More than two players: the number of `p`'s next turn, the last turn "until the end of your
    /// next turn" lasts (CR 611.2c).
    pub(super) fn w3ck_until_end_of_your_next_turn(&self, p: PlayerId) -> u32 {
        self.next_turn_of(p)
    }

    /// `id` was just sacrificed by `p` (already moved): `When::W3cKPlayerSacrificesAPermanent`
    /// triggers of every permanent, then of `id` itself, as it last existed.
    pub(super) fn w3ck_sacrificed(&mut self, id: ObjId, p: PlayerId) {
        let when = When::W3cKPlayerSacrificesAPermanent;
        for q in self.seats() {
            self.fire(q, when, None);
        }
        let own: Vec<usize> = self
            .def_of(id)
            .triggers
            .iter()
            .enumerate()
            .filter(|(_, t)| t.when == when)
            .map(|(n, _)| n)
            .collect();
        for n in own {
            self.triggered.push(StackItem {
                source: id,
                controller: p,
                kind: StackKind::Trigger(n),
                targets: Vec::new(),
                kicked: false,
                flashback: false,
                extra: None,
                mode: None,
                amount: 0,
                alt: false,
                x: 0,
                division: Vec::new(),
                source_zcc: None,
                about: None,
            });
        }
    }

    /// The players `hits` (attacker, amount, the player it hit) dealt combat damage to, in seat
    /// order, each with the attackers that hit them.
    fn w3ck_hit_groups(
        &self,
        hits: &[(ObjId, i32, PlayerId)],
        of: impl Fn(ObjId) -> bool,
    ) -> Vec<(PlayerId, Vec<(ObjId, i32)>)> {
        let mut out: Vec<(PlayerId, Vec<(ObjId, i32)>)> = Vec::new();
        for q in self.seats() {
            let these: Vec<(ObjId, i32)> = hits
                .iter()
                .filter(|&&(a, _, to)| to == q && of(a))
                .map(|&(a, n, _)| (a, n))
                .collect();
            if !these.is_empty() {
                out.push((q, these));
            }
        }
        out
    }

    /// More than two players: `When::YourArtifactCreaturesDealCombatDamageToPlayer` once for each
    /// (controller, player hit) pair, `about` the player hit.
    pub(super) fn w3ck_artifact_hitters(&mut self, hits: &[(ObjId, i32, PlayerId)]) {
        for p in self.seats() {
            let groups =
                self.w3ck_hit_groups(hits, |a| self.types_of(a).artifact && self.obj(a).controller == p);
            for (q, _) in groups {
                let before = self.triggered.len();
                self.fire(p, When::YourArtifactCreaturesDealCombatDamageToPlayer, None);
                for t in &mut self.triggered[before..] {
                    t.about = Some(q);
                }
            }
        }
    }

    /// More than two players: `p`'s "one or more [subtype]s deal (combat) damage to a player"
    /// triggers once for each player `p`'s attackers hit, `about` that player and `amount` the
    /// damage those of the subtype dealt them.
    pub(super) fn w3ck_subtype_hitters(&mut self, p: PlayerId, hits: &[(ObjId, i32, PlayerId)]) {
        let groups = self.w3ck_hit_groups(hits, |a| self.obj(a).controller == p);
        for (q, these) in groups {
            let sources: Vec<ObjId> = these.iter().map(|&(a, _)| a).collect();
            let first = self.triggered.len();
            self.subtype_dealt_damage_to_player(p, &sources);
            let before = self.triggered.len();
            self.subtype_dealt_combat_damage_to_player(p, &sources);
            for i in before..self.triggered.len() {
                let t = &self.triggered[i];
                let StackKind::Trigger(n) = t.kind else { continue };
                let When::YourSubtypeDealCombatDamageToPlayer(sub) = self.def_of(t.source).triggers[n].when
                else {
                    continue;
                };
                let total: i32 = these
                    .iter()
                    .filter(|&&(a, _)| self.has_subtype(a, sub))
                    .map(|&(_, amount)| amount)
                    .sum();
                self.triggered[i].amount = total;
            }
            for t in &mut self.triggered[first..] {
                t.about = Some(q);
            }
        }
    }

    /// A lord's subtype test: `has_base_subtype` (no statics, so no loop through other lords),
    /// plus changeling's every creature type. Changeling is read as printed (or copied), not
    /// through `lost_abilities`, which would read statics again.
    pub(super) fn w3ck_lord_subtype(&self, id: ObjId, sub: &str) -> bool {
        const NOT_CREATURE_TYPES: [&str; 8] = [
            "Plains",
            "Island",
            "Swamp",
            "Mountain",
            "Forest",
            "Saga",
            "Equipment",
            "Aura",
        ];
        self.has_base_subtype(id, sub)
            || ((self.def_of(id).changeling || self.obj(id).copy_changeling)
                && !NOT_CREATURE_TYPES.contains(&sub)
                && !NONCREATURE_SUBTYPES.contains(&sub))
    }

    /// The last surveil card was answered: two or more kept are ordered as scry's are.
    pub(super) fn w3ck_surveil_done(&mut self, p: PlayerId) {
        let kept = std::mem::take(&mut self.w3ck.surveil_kept);
        if kept.len() > 1 {
            self.ask(
                p,
                Decision::ScryOrder {
                    kept,
                    placed: Vec::new(),
                },
            );
        }
    }

    /// The card types `card` has as the spell being cast with `mode`: an Omen, Adventure or
    /// prepared half (`OMEN_MODE`) is an instant or a sorcery only; a Room's door, a split card's
    /// right half and every other spell keep `types_of`.
    pub(super) fn w3ck_cast_types(&self, card: ObjId, mode: Option<u8>) -> Types {
        let d = self.def_of(card);
        match &d.omen {
            Some(o) if mode == Some(OMEN_MODE) && !d.zones.room && !d.subsystems.split_card => Types {
                instant: o.instant,
                sorcery: !o.instant,
                ..Types::default()
            },
            _ => self.types_of(card),
        }
    }

    /// `id` is enchanted by a permanent with `ZonesExt::enchanted_cant_attack_or_block` that has
    /// its abilities.
    pub(super) fn w3ck_enchanted_cant_attack_or_block(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield
            && self.battlefield.iter().any(|&a| {
                self.def_of(a).zones.enchanted_cant_attack_or_block
                    && self.obj(a).attached_to == Some((id, o.zcc))
                    && !self.lost_abilities(a)
            })
    }

    /// `id`, a copy of a card, ceases to exist (`to` is `Zone::Gone`; CR 704.5e): not a card
    /// leaving its zone.
    pub(super) fn w3ck_copy_ceases(&self, id: ObjId, to: Zone) -> bool {
        to == Zone::Gone && self.obj(id).card_copy
    }

    /// The targets a trigger `n` of `source` starts with when `entering` caused it: the entering
    /// permanent if its first slot is `triggering` ("that creature"), else none.
    pub(super) fn w3ck_triggering_slot(&self, source: ObjId, n: usize, entering: ObjId) -> Vec<Chosen> {
        let refers = self.def_of(source).triggers[n]
            .ability
            .targets
            .first()
            .is_some_and(|f| f.triggering);
        if refers {
            vec![Chosen::Object(entering, self.obj(entering).zcc)]
        } else {
            Vec::new()
        }
    }
}
