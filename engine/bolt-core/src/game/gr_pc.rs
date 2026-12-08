//! Pool-grow round 2 (lane PC): the engine pieces the round's 55 cards need (card text:
//! assets/CMD_oracle_ext.json; scripts: bolt-cards/src/scripts/pg_grow_r2_pc.rs; tests:
//! bolt-cards/tests/pg_grow_r2_pc.rs). Every static hook sits behind the per-game gate
//! [`GrowPcState::on`], which only a card with a [`crate::card::GrowPcExt`] piece turns on, so games
//! without these cards play exactly as before. Effects ([`GrowPcEffect`]) run only from these
//! cards' abilities.

use super::*;
use crate::card::GrowPcExt;
use crate::effect::GrowPcEffect;

/// Pool-grow round 2's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct GrowPcState {
    /// A card with a round 2 piece has been in this game (any zone, either face).
    pub on: bool,
}

impl Game {
    /// An object is now card `def` (through `Game::note_def_gates`): turns on the gate for a card
    /// with a round 2 piece, either face.
    pub(super) fn grpc_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let has = |f: &crate::card::CardDef| f.gr_pc != GrowPcExt::default();
        self.grpc.on |= has(d) || d.back.as_deref().is_some_and(has);
    }

    /// The round 2 permanents on the battlefield whose abilities apply, with `f` true.
    fn grpc_any(&self, f: impl Fn(&GrowPcExt) -> bool) -> bool {
        self.battlefield
            .iter()
            .any(|&x| f(&self.def_of(x).gr_pc) && !self.lost_abilities(x))
    }

    pub(super) fn grpc_effect(&mut self, item: &StackItem, legal: &[bool], e: GrowPcEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            GrowPcEffect::DamageEachCreaturePerCreature => {
                // Chain Reaction: X is counted as it resolves (CR 608.2h).
                let x = self.battlefield.iter().filter(|&&c| self.types_of(c).creature).count() as i32;
                let to = Recipient::EachCreature { without_flying: false };
                self.run_effect(item, legal, Effect::Damage { amount: x, kicked: None, to });
            }
            GrowPcEffect::GainsInfectEot(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Battlefield {
                        let (zcc, turn) = (self.obj(id).zcc, self.turn);
                        self.infect_until_eot.push((id, zcc, turn));
                    }
                }
            }
            GrowPcEffect::TapOpponentsCreatures => {
                let theirs: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature && self.obj(x).controller != p)
                    .collect();
                for c in theirs {
                    self.become_tapped(c);
                }
            }
            GrowPcEffect::LoyaltyEachPlaneswalkerYouControl => {
                for w in self.permanents(p).collect::<Vec<_>>() {
                    if self.types_of(w).planeswalker {
                        let n = self.doubling(p);
                        self.obj_mut(w).loyalty += n;
                        self.counters_placed(p, n);
                    }
                }
            }
            GrowPcEffect::TokenWithCounters { def, n } => {
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    self.add_counters(t, n as i32);
                }
            }
            GrowPcEffect::LandBecomesElementalPerEnchantment(slot) => {
                // Destiny Spinner: X is counted as it resolves (CR 608.2h) and doesn't change after.
                let x = self.permanents(p).filter(|&c| self.types_of(c).enchantment).count() as i32;
                let e = Effect::SlotBecomesCreatureUntilEot {
                    slot,
                    power: x,
                    toughness: x,
                    subtype: "Elemental",
                    keywords: Keywords::TRAMPLE.with(Keywords::HASTE),
                };
                self.run_effect(item, legal, e);
            }
            GrowPcEffect::EshkiCast => {
                // "That spell's power": the creature spell's, as it is (on the stack) or was last.
                let power = item.extra.map_or(0, |s| self.power(s));
                self.run_effect(item, legal, Effect::CountersSelf { n: 1 });
                if power >= 4 {
                    self.run_effect(item, legal, Effect::Draw { who: Who::You, n: 1 });
                }
                if power >= 6 {
                    // Eshki's power after its counter (or as it last existed, CR 608.2h).
                    let amount = self.power(src);
                    let to = Recipient::EachOpponent;
                    self.run_effect(item, legal, Effect::Damage { amount, kicked: None, to });
                }
            }
            GrowPcEffect::RevealUntilOntoBattlefield { creature } => {
                // Raph & Mikey (a creature, tapped and attacking, CR 506.3a) and The Regalia (a land,
                // tapped); the rest on the bottom in a random order.
                let mut revealed = Vec::new();
                let mut found = None;
                while let Some(&c) = self.players[p].library.last() {
                    self.players[p].library.pop();
                    let t = self.def_of(c).types;
                    if (creature && t.creature) || (!creature && t.land) {
                        found = Some(c);
                        break;
                    }
                    revealed.push(c);
                }
                if let Some(c) = found {
                    self.players[p].library.push(c);
                    self.move_to(c, Zone::Battlefield);
                    if self.obj(c).zone == Zone::Battlefield {
                        self.obj_mut(c).tapped = true;
                        if creature && self.combat.is_some() && self.types_of(c).creature {
                            if let Some(cb) = self.combat.as_mut() {
                                cb.attackers.push(c);
                            }
                            self.mppa_token_attacks(c, item); // more than two players: whom it attacks
                        }
                    }
                }
                self.rng.shuffle(&mut revealed);
                for c in revealed {
                    self.players[p].library.insert(0, c);
                }
            }
            GrowPcEffect::DiscoverSpellManaValue => {
                // Monstrous Vortex: "that spell's mana value" (CR 202.3: X counted on the stack).
                let Some(s) = item.extra else {
                    return;
                };
                let x = self.items.iter().find(|i| i.source == s && i.kind == StackKind::Spell).map_or(0, |i| i.x);
                let cost = self.def_of(s).cost;
                let mv = cost.mana_value() + cost.x as u32 * x as u32;
                self.discover(p, mv);
            }
            GrowPcEffect::CounterThenSpentIfWizard(slot) => {
                // Mana Sculpt: the mana spent to cast it (CR 601.2h), added at your next main phase
                // if you control a Wizard as it resolves.
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let wizard = self.permanents(p).any(|x| self.has_subtype(x, "Wizard"));
                    let spent = self.obj(id).mana_spent;
                    if wizard && spent > 0 {
                        let (turn, step) = (self.turn, self.step);
                        self.next_main_colorless.push((p, spent, turn, step));
                    }
                }
                self.run_effect(item, legal, Effect::Counter(slot));
            }
        }
    }

    /// Mox Opal (metalcraft, CR 207.2c): `id`'s mana ability can't be activated with fewer
    /// artifacts than it asks for.
    pub(super) fn grpc_mana_blocked(&self, id: ObjId) -> bool {
        let need = self.def_of(id).gr_pc.mana_only_with_artifacts as usize;
        need > 0 && {
            let p = self.obj(id).controller;
            self.permanents(p).filter(|&x| self.types_of(x).artifact).count() < need
        }
    }

    /// Leyline of Punishment ("Damage can't be prevented.") and Frenzied Baloth ("Combat damage
    /// can't be prevented."), CR 615.12: prevention effects don't apply to this damage.
    pub(super) fn grpc_unpreventable(&self) -> bool {
        self.grpc_any(|g| g.damage_cant_be_prevented)
            || (self.in_combat_damage && self.grpc_any(|g| g.combat_damage_cant_be_prevented))
    }

    /// Destiny Spinner: "Creature and enchantment spells you control can't be countered." (the
    /// enchantment half; the creature half is `your_creature_spells_uncounterable`).
    pub(super) fn grpc_uncounterable(&self, id: ObjId) -> bool {
        self.types_of(id).enchantment
            && self
                .permanents(self.obj(id).controller)
                .any(|x| self.def_of(x).gr_pc.your_enchantment_spells_uncounterable && !self.lost_abilities(x))
    }

    /// Hexing Squelcher: "Other creatures you control have 'Ward—Pay 2 life.'" (CR 702.21a): the
    /// ward life costs granted to creature `id`, one for each Squelcher.
    pub(super) fn grpc_granted_ward_life(&self, id: ObjId) -> Vec<i32> {
        if !self.types_of(id).creature {
            return Vec::new();
        }
        self.permanents(self.obj(id).controller)
            .filter(|&x| x != id && !self.lost_abilities(x))
            .map(|x| self.def_of(x).gr_pc.others_ward_life as i32)
            .filter(|&n| n > 0)
            .collect()
    }

    /// Sandwurm Convergence: "Creatures with flying can't attack you or planeswalkers you control."
    /// (CR 508.1c) Whether `attacker` may attack player `q` (or a planeswalker `q` controls).
    pub(super) fn grpc_cant_attack(&self, attacker: ObjId, q: PlayerId) -> bool {
        self.keywords(attacker).has(Keywords::FLYING)
            && self
                .permanents(q)
                .any(|x| self.def_of(x).gr_pc.flyers_cant_attack_you && !self.lost_abilities(x))
    }

    /// Vishgraz, the Doomhive: "+1/+1 for each poison counter your opponents have."
    pub(super) fn grpc_pt_bonus(&self, id: ObjId) -> i32 {
        if !self.def_of(id).gr_pc.pt_per_opponents_poison || self.lost_abilities(id) {
            return 0;
        }
        let c = self.obj(id).controller;
        self.opponents(c).map(|q| self.players[q].poison as i32).sum()
    }

    /// Stranglehold: "Your opponents can't search libraries." A search decision `d` asked of `p`
    /// while an opponent of `p` controls one: the search finds nothing (as an unpaid Leonin
    /// Arbiter's), and "then shuffle" still happens.
    pub(super) fn grpc_search_locked(&mut self, p: PlayerId, d: &Decision) {
        if self.lppd_searched_library(p, d).is_none() {
            return;
        }
        let locked = self.opponents(p).any(|q| {
            self.permanents(q)
                .any(|x| self.def_of(x).gr_pc.opponents_cant_search && !self.lost_abilities(x))
        });
        if locked {
            self.lppd.arbiter_refused = Some(self.lppd_search_key(p));
        }
    }

    /// A permanent just entered: Slumbering Trudge's stun counters ("three minus X") and tapped
    /// entry (X ≤ 2), CR 614.1c.
    pub(super) fn grpc_entered(&mut self, id: ObjId) {
        if self.def_of(id).gr_pc.enters_stunned_three_minus_x {
            let x = self.obj(id).x as i32;
            let o = self.obj_mut(id);
            o.stun += (3 - x).max(0);
            if x <= 2 {
                o.tapped = true;
            }
        }
    }

    /// Tinder Wall: "target creature it's blocking" — `x` is blocked by `source` this combat.
    pub(super) fn grpc_blocked_by(&self, source: ObjId, x: ObjId) -> bool {
        self.combat
            .as_ref()
            .is_some_and(|c| c.blocks.iter().any(|&(b, a)| b == source && a == x))
    }
}
