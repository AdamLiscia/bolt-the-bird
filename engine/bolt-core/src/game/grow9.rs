//! pool-grow round 9 (pb): the engine pieces for grow_rounds.json[8]'s cards (scripts in
//! bolt-cards/src/scripts/pg_grow_r9_pb.rs, tests in bolt-cards/tests/pg_grow_r9_pb.rs). Every hook
//! is gated by a per-game seen bit set in `Game::lppb_note_def`, so games without these cards run
//! exactly as before.

use super::*;
use crate::card::G9Hook;
use crate::effect::{EmblemKind, G9Effect};

/// Round 9's state, in [`LpPbState`].
#[derive(Clone, Debug, Default)]
pub struct G9State {
    /// Keywords change here: an Archetype ("lose ... and can't have or gain") or Domri Rade (its
    /// emblem) was in this game.
    pub kw_seen: bool,
    /// A cast hook (`G9Hook::PlayerCastsNoncreature`, `PlayerCastsOffTurn`,
    /// `FirstNoncreatureOfTurn`) was in this game.
    pub cast_seen: bool,
    /// Nullstone Gargoyle: the last turn a noncreature spell was cast ("the first ... of a turn").
    pub noncreature_turn: u32,
    /// Runic Armasaur was in this game.
    pub activate_seen: bool,
    /// Alibou was in this game.
    pub attack_seen: bool,
    /// Radagast or Yeva was in this game.
    pub flash_seen: bool,
    /// Nikya of the Old Ways was in this game.
    pub nikya_seen: bool,
    /// Draconic Visitor was in this game.
    pub visitor_seen: bool,
    /// Giant Ankheg was in this game.
    pub ward_seen: bool,
    /// "Until end of turn, you don't lose this mana as steps and phases end" (Grand Warlord Radha,
    /// Savage Ventmaw): (player, the mana, how much is kept, the turn).
    pub keep: Vec<(PlayerId, ManaSource, u32, u32)>,
}

impl Game {
    pub(super) fn g9_effect(&mut self, item: &StackItem, legal: &[bool], e: G9Effect) {
        let p = item.controller;
        let src = item.source;
        match e {
            G9Effect::AlibouDamageScry(slot) => {
                // X is counted as it resolves: tapped artifacts you control.
                let x = self
                    .permanents(p)
                    .filter(|&a| self.types_of(a).artifact && self.obj(a).tapped)
                    .count() as i32;
                if x > 0 {
                    let mut it = item.clone();
                    it.amount = x;
                    self.run_effect(&it, legal, Effect::DamageAmountToAny(slot));
                    self.run_effect(&it, legal, Effect::Scry { n: x.min(255) as u8 });
                }
            }
            G9Effect::PumpYoursPerArtifactGrant(k) => {
                let x = self.permanents(p).filter(|&a| self.types_of(a).artifact).count() as i32;
                for c in self.creatures(p).collect::<Vec<_>>() {
                    self.run_effect(
                        &StackItem {
                            targets: vec![Chosen::Object(c, self.obj(c).zcc)],
                            ..item.clone()
                        },
                        &[true],
                        Effect::Pump {
                            slot: 0,
                            power: x,
                            toughness: 0,
                        },
                    );
                    self.run_effect(
                        &StackItem {
                            targets: vec![Chosen::Object(c, self.obj(c).zcc)],
                            ..item.clone()
                        },
                        &[true],
                        Effect::Grant { slot: 0, keywords: k },
                    );
                }
            }
            G9Effect::RadhaMana => {
                // "that much mana": one for each attacking creature you control.
                let n = self.combat.as_ref().map_or(0, |c| {
                    c.attackers
                        .iter()
                        .filter(|&&a| self.obj(a).controller == p)
                        .count()
                }) as u32;
                let rg = ManaSource::of(&[crate::Color::Red, crate::Color::Green]);
                self.g9_add_kept(p, rg, n);
            }
            G9Effect::VentmawMana => {
                self.g9_add_kept(p, ManaSource::of(&[crate::Color::Red]), 3);
                self.g9_add_kept(p, ManaSource::of(&[crate::Color::Green]), 3);
            }
            G9Effect::DamageCaster { n, per_noncreature } => {
                let Some(q) = item.about else { return };
                let amount = if per_noncreature {
                    let (t, k) = self.noncreature_casts[q];
                    if t == self.turn {
                        k as i32
                    } else {
                        0
                    }
                } else {
                    n as i32
                };
                if amount > 0 && !self.has_left(q) {
                    self.deal_damage(src, Target::Player(q), amount);
                }
            }
            G9Effect::CounterExtraSpell => {
                let Some(id) = item.extra else { return };
                if let Some(pos) = self
                    .items
                    .iter()
                    .position(|i| i.kind == StackKind::Spell && i.source == id)
                {
                    if self.uncounterable(id) {
                        return;
                    }
                    let countered = self.items.remove(pos);
                    self.leave_stack(id, countered.flashback);
                }
            }
            G9Effect::KindCountersOn(slot, n) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Battlefield {
                        let n = self.w4c_doublers_effect_puts(item.controller, c, n as i32);
                        self.obj_mut(c).kind_counters += n;
                        self.counters_placed(item.controller, n);
                    }
                }
            }
            G9Effect::StopUnlessTopCreature => {
                let creature = self.players[p]
                    .library
                    .last()
                    .is_some_and(|&c| self.def_of(c).types.creature);
                if !creature {
                    self.resolving.as_mut().expect("resolving").remaining.clear();
                }
            }
            G9Effect::TopToHand => {
                if let Some(&c) = self.players[p].library.last() {
                    self.move_to(c, Zone::Hand);
                }
            }
            G9Effect::GrantOthersPowerAtLeast(min, k) => {
                let them: Vec<ObjId> = self
                    .creatures(p)
                    .filter(|&c| c != src && self.power(c) >= min)
                    .collect();
                for c in them {
                    self.run_effect(
                        &StackItem {
                            targets: vec![Chosen::Object(c, self.obj(c).zcc)],
                            ..item.clone()
                        },
                        &[true],
                        Effect::Grant { slot: 0, keywords: k },
                    );
                }
            }
        }
    }

    /// Mana that stays until end of turn (CR 106.4's exception, as Birgi's).
    fn g9_add_kept(&mut self, p: PlayerId, m: ManaSource, n: u32) {
        if n == 0 {
            return;
        }
        let turn = self.turn;
        self.lppb.g9.keep.retain(|e| e.3 == turn);
        self.players[p].pool.extend(std::iter::repeat_n(m, n as usize));
        if let Some(e) = self.lppb.g9.keep.iter_mut().find(|e| e.0 == p && e.1 == m) {
            e.2 += n;
        } else {
            self.lppb.g9.keep.push((p, m, n, turn));
        }
    }

    /// As a step ends: how much of the kept mana is still in each pool (spent mana is taken to be
    /// it last), to put back after the pools empty.
    pub(super) fn g9_mana_keep(&mut self) -> Vec<(PlayerId, ManaSource, u32)> {
        if self.lppb.g9.keep.is_empty() {
            return Vec::new();
        }
        let turn = self.turn;
        self.lppb.g9.keep.retain(|e| e.3 == turn);
        let mut out = Vec::new();
        for i in 0..self.lppb.g9.keep.len() {
            let (q, m, n, _) = self.lppb.g9.keep[i];
            let have = self.players[q].pool.iter().filter(|&&x| x == m).count() as u32;
            let k = n.min(have);
            self.lppb.g9.keep[i].2 = k;
            out.push((q, m, k));
        }
        out
    }

    pub(super) fn g9_mana_restore(&mut self, keep: Vec<(PlayerId, ManaSource, u32)>) {
        for (q, m, k) in keep {
            let have = self.players[q].pool.iter().filter(|&&x| x == m).count() as u32;
            for _ in have..k {
                self.players[q].pool.push(m);
            }
        }
    }

    /// Keywords after round 9's changes: Domri Rade's emblem, then the Archetypes' "creatures your
    /// opponents control lose ... and can't have or gain ..." (applied last, CR 613.1f with the
    /// "can't have" winning, CR 101.2).
    pub(super) fn g9_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield || !self.types_of(id).creature {
            return k;
        }
        let mut k = k;
        if self.has_emblem(id, EmblemKind::G9DomriRade) {
            k = k
                .with(Keywords::DOUBLE_STRIKE)
                .with(Keywords::TRAMPLE)
                .with(Keywords::HEXPROOF)
                .with(Keywords::HASTE);
        }
        let lose = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.obj(x).controller != o.controller && !self.lost_abilities(x))
            .filter(|&x| self.n_players() == 2 || !self.has_left(self.obj(x).controller))
            .fold(Keywords::NONE, |acc, x| {
                acc.with(self.def_of(x).lp_pb.g9_opp_lose)
            });
        if lose != Keywords::NONE {
            k = k.without(lose);
        }
        k
    }

    /// Giant Ankheg: "Other creatures you control have ... ward {2}."
    pub(super) fn g9_granted_ward(&self, id: ObjId) -> Option<ManaCost> {
        if !self.lppb.g9.ward_seen || !self.types_of(id).creature {
            return None;
        }
        let p = self.obj(id).controller;
        let n = self
            .permanents(p)
            .filter(|&x| x != id && !self.lost_abilities(x))
            .map(|x| self.def_of(x).lp_pb.g9_others_ward)
            .max()
            .unwrap_or(0);
        (n > 0).then(|| ManaCost {
            generic: n,
            ..ManaCost::default()
        })
    }

    /// Spells cast: Magebane Lizard, Ruric Thar (any player's noncreature spells), Scytheclaw
    /// Raptor (a spell cast off its caster's turn), Nullstone Gargoyle (the first noncreature spell
    /// of a turn).
    pub(super) fn g9_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        let noncreature = !self.types_of(card).creature;
        let first = noncreature && self.lppb.g9.noncreature_turn != self.turn;
        if noncreature {
            self.lppb.g9.noncreature_turn = self.turn;
        }
        let hooked: Vec<(ObjId, G9Hook, usize)> = self
            .battlefield
            .iter()
            .copied()
            .filter_map(|x| self.def_of(x).lp_pb.g9_hook.map(|(h, n)| (x, h, n)))
            .filter(|&(x, _, _)| !self.lost_abilities(x))
            .collect();
        for (x, h, n) in hooked {
            let fire = match h {
                G9Hook::PlayerCastsNoncreature => noncreature,
                G9Hook::PlayerCastsOffTurn => p != self.active,
                G9Hook::FirstNoncreatureOfTurn => first,
                G9Hook::ArtifactCreaturesAttack | G9Hook::OpponentActivatesCreatureOrLand => false,
            };
            if fire {
                let q = self.obj(x).controller;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(card),
                    about: Some(p),
                    ..Game::casting(x, q)
                });
            }
        }
    }

    /// Runic Armasaur: `p` activated a non-mana ability of `id`.
    pub(super) fn g9_activated(&mut self, p: PlayerId, id: ObjId) {
        let t = self.types_of(id);
        if !(t.creature || t.land) {
            return;
        }
        let saurs: Vec<(ObjId, usize)> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.obj(x).controller != p && !self.lost_abilities(x))
            .filter_map(|x| match self.def_of(x).lp_pb.g9_hook {
                Some((G9Hook::OpponentActivatesCreatureOrLand, n)) => Some((x, n)),
                _ => None,
            })
            .collect();
        for (x, n) in saurs {
            let q = self.obj(x).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(id),
                about: Some(p),
                ..Game::casting(x, q)
            });
        }
    }

    /// Alibou: "Whenever one or more artifact creatures you control attack".
    pub(super) fn g9_attacks_declared(&mut self) {
        let a = self.active;
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        let any = attackers.iter().any(|&x| {
            let t = self.types_of(x);
            t.artifact && t.creature && self.obj(x).controller == a
        });
        if !any {
            return;
        }
        let hooked: Vec<(ObjId, usize)> = self
            .permanents(a)
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| match self.def_of(x).lp_pb.g9_hook {
                Some((G9Hook::ArtifactCreaturesAttack, n)) => Some((x, n)),
                _ => None,
            })
            .collect();
        for (x, n) in hooked {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(x, a)
            });
        }
    }

    /// Radagast ("the first creature spell you cast each turn ... as though it had flash") and
    /// Yeva ("green creature spells as though they had flash"): `c` may be cast at instant speed.
    pub(super) fn g9_flash(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        if !d.types.creature {
            return false;
        }
        self.permanents(p).filter(|&x| !self.lost_abilities(x)).any(|x| {
            let e = &self.def_of(x).lp_pb;
            (e.g9_green_creature_flash && d.colors[4])
                || (e.g9_first_creature_flash && !self.cast_creature_noncreature[p][0])
        })
    }

    /// Nikya of the Old Ways: "You can't cast noncreature spells."
    pub(super) fn g9_cant_cast_noncreature(&self, p: PlayerId) -> bool {
        self.lppb.g9.nikya_seen
            && self
                .permanents(p)
                .any(|x| self.def_of(x).lp_pb.g9_cant_cast_noncreature && !self.lost_abilities(x))
    }

    /// Augur of Autumn's coven: three or more creatures with different powers.
    pub(super) fn g9_coven(&self, p: PlayerId) -> bool {
        let mut powers: Vec<i32> = self.creatures(p).map(|c| self.power(c)).collect();
        powers.sort_unstable();
        powers.dedup();
        powers.len() >= 3
    }

    /// Draconic Visitor: "If one or more artifact tokens would be created under your control, that
    /// many 5/5 red Dragon creature tokens with flying are created instead." (CR 614.1a)
    pub(super) fn g9_token_instead(&self, p: PlayerId, def: usize) -> usize {
        if !self.defs[def].types.artifact {
            return def;
        }
        self.permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .find_map(|x| self.def_of(x).lp_pb.g9_artifact_tokens_instead)
            .unwrap_or(def)
    }

    /// Topiary Stomper: "can't attack or block unless you control seven or more lands."
    pub(super) fn g9_fights_ok(&self, id: ObjId) -> bool {
        let n = self.def_of(id).lp_pb.g9_fight_min_lands;
        n == 0 || {
            let p = self.obj(id).controller;
            self.permanents(p).filter(|&x| self.types_of(x).land).count() >= n as usize
        }
    }

    /// Spellbreaker Behemoth: "Creature spells you control with power 5 or greater can't be
    /// countered."
    pub(super) fn g9_power5_uncounterable(&self, d: &CardDef, id: ObjId) -> bool {
        d.lp_pb.g9_power5_uncounterable && self.types_of(id).creature && self.power(id) >= 5
    }
}
