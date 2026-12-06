//! Lane H, Polukranos, Hail Hydra (NL 130): the pieces its cards need. Reached only by these
//! cards' scripts (`Effect::LaneLpH`), the decisions they ask and the flags they set, so no other
//! card's behaviour depends on them.
//!
//! - Cleansing Meditation (`LpHEffect::CleansingMeditation`): threshold checked on resolution; the
//!   destroyed cards now in your graveyard come back together (Auras pick a host as Retether's do).
//! - Ecological Appreciation (`LpHEffect::EcologicalAppreciation`, `Decision::LpHAppreciationSearch`,
//!   `Decision::LpHAppreciationOpponentChooses`).
//! - Genesis Hydra's cast trigger (`LpHEffect::GenesisHydraReveal`, `Decision::LpHGenesisPick`).
//! - Hungering Hydra's "can't be blocked by more than one creature" (`ZonesExt::lph_max_one_blocker`,
//!   read by `Game::can_block`).
//! - Monstrosity (`LpHEffect::MonstrosityX`, `LpHState::monstrous`, `When::LpHBecomesMonstrous`) and
//!   Hydra Broodmaster's X/X tokens (`LpHEffect::CreateXxTokensAmount`).
//! - Modified creatures (CR 700.9, `Game::lph_is_modified`): Kodama of the West Tree's
//!   `Scope::LpHModifiedYourCreatures` and `When::LpHModifiedYourCreatureDealsCombatDamageToPlayer`.
//! - Moorland Rescuer (`LpHEffect::MoorlandRescuer`, `Decision::LpHRescuerPick`).
//! - Oblivion Ring's two linked triggers (`LpHEffect::ORingExile`, `LpHEffect::ORingReturn`,
//!   `LpHState::oring`).
//! - Ondu Inversion (`LpHEffect::DestroyAllNonland`).
//! - Polukranos, Engine of Ruin's dies trigger: other nontoken Hydras
//!   (`When::LpHAnotherNontokenHydraYouControlDies`) and its own death while transformed
//!   (`When::LpHDiedTransformed`, on the front face, fired once the card is front face up again).

use super::*;
use crate::effect::LpHEffect;

/// Lane H's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpHState {
    /// Monstrous permanents (CR 701.37b), by object and zone-change count.
    pub monstrous: Vec<(ObjId, u32)>,
    /// Oblivion Ring: (source, the source's zcc while it was the permanent whose enters trigger
    /// exiled the card, the exiled card, its zcc in exile).
    pub oring: Vec<(ObjId, u32, ObjId, u32)>,
}

impl Game {
    pub(super) fn lph_effect(&mut self, item: &StackItem, _legal: &[bool], e: LpHEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpHEffect::CleansingMeditation => {
                let threshold = self.players[p].graveyard.len() >= 7;
                let doomed: Vec<(ObjId, u32)> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).enchantment)
                    .map(|x| (x, self.obj(x).zcc))
                    .collect();
                for &(x, _) in &doomed {
                    self.destroy(x);
                }
                if !threshold {
                    return;
                }
                // "All cards in your graveyard destroyed this way": each one that went from the
                // battlefield straight to your graveyard (not a token, not regenerated or saved).
                let mut auras = Vec::new();
                let mut others = Vec::new();
                for (x, zcc) in doomed {
                    let o = self.obj(x);
                    if o.zone != Zone::Graveyard || o.zcc != zcc + 1 || o.owner != p {
                        continue;
                    }
                    let d = self.def_of(x);
                    if d.aura || d.reanimating_aura {
                        auras.push(x);
                    } else {
                        others.push(x);
                    }
                }
                self.lpt_graveyard_permanents_enter(auras, others, Vec::new(), false);
            }
            LpHEffect::EcologicalAppreciation => {
                let d = Decision::LpHAppreciationSearch {
                    source: src,
                    x: item.x,
                    found: Vec::new(),
                };
                self.lph_appreciation_next(p, d);
            }
            LpHEffect::MonstrosityX => {
                let zcc = self.obj(src).zcc;
                if self.obj(src).zone != Zone::Battlefield || self.lph.monstrous.contains(&(src, zcc)) {
                    return;
                }
                let x = item.x as i32;
                if x > 0 {
                    self.add_counters(src, x);
                }
                self.lph.monstrous.push((src, zcc));
                let before = self.triggered.len();
                self.fire_source(src, When::LpHBecomesMonstrous);
                for t in &mut self.triggered[before..] {
                    t.amount = x;
                }
            }
            LpHEffect::CreateXxTokensAmount { def } => {
                let x = item.amount.max(0);
                for _ in 0..x {
                    self.create_token(p, def);
                    for t in self.last_created.clone() {
                        self.obj_mut(t).copy_base_pt = Some((x, x));
                    }
                }
            }
            LpHEffect::MoorlandRescuer => {
                let left = self.obj(src).last_power;
                let d = Decision::LpHRescuerPick {
                    source: src,
                    left,
                    chosen: Vec::new(),
                };
                self.lph_rescuer_next(p, d);
            }
            LpHEffect::ORingExile(slot) => {
                if let Some(x) = Game::slot_object(item, _legal, slot) {
                    if self.obj(x).zone == Zone::Battlefield {
                        let src_zcc = self.obj(src).zcc;
                        self.move_to(x, Zone::Exile);
                        if self.obj(x).zone == Zone::Exile {
                            let card_zcc = self.obj(x).zcc;
                            self.lph.oring.push((src, src_zcc, x, card_zcc));
                        }
                    }
                }
            }
            LpHEffect::ORingReturn => {
                // The source has left: its zcc is one past the permanent's.
                let now = self.obj(src).zcc;
                let (back, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.lph.oring)
                    .into_iter()
                    .partition(|&(s, z, ..)| s == src && z + 1 == now);
                self.lph.oring = keep;
                for (_, _, c, czcc) in back {
                    if self.obj(c).zone == Zone::Exile && self.obj(c).zcc == czcc {
                        let owner = self.obj(c).owner;
                        self.move_to_under(c, owner);
                    }
                }
            }
            LpHEffect::DestroyAllNonland => {
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| !self.types_of(x).land)
                    .collect();
                for x in doomed {
                    self.destroy(x);
                }
            }
            LpHEffect::GenesisHydraReveal => {
                let x = self
                    .cast_snapshots
                    .iter()
                    .rev()
                    .find(|s| s.source == src)
                    .map_or(0, |s| s.x);
                let lib = &self.players[p].library;
                let cards: Vec<ObjId> = lib.iter().rev().take(x as usize).copied().collect();
                let d = Decision::LpHGenesisPick { cards, x };
                if self.lph_answers(&d).len() > 1 {
                    self.ask(p, d);
                } else {
                    self.shuffle_library(p);
                }
            }
        }
    }

    /// The answers to lane H's decisions.
    pub(super) fn lph_answers(&self, d: &Decision) -> Vec<Action> {
        let mut v: Vec<Action> = match d {
            Decision::LpHAppreciationSearch { source, x, found } => {
                let p = self.obj(*source).owner;
                self.lph_appreciation_candidates(p, *x, found)
                    .into_iter()
                    .map(Action::Pick)
                    .collect()
            }
            Decision::LpHAppreciationOpponentChooses { found, chosen, .. } => {
                return found
                    .iter()
                    .copied()
                    .filter(|c| !chosen.contains(c))
                    .map(Action::Pick)
                    .collect();
            }
            Decision::LpHGenesisPick { cards, x } => cards
                .iter()
                .copied()
                .filter(|&c| {
                    let d = self.def_of(c);
                    self.obj(c).zone == Zone::Library
                        && d.types.is_permanent()
                        && !d.types.land
                        && d.cost.mana_value() <= *x as u32
                })
                .map(Action::Pick)
                .collect(),
            Decision::LpHRescuerPick { source, left, chosen } => {
                let p = self.obj(*source).owner;
                self.lph_rescuer_candidates(p, *source, *left, chosen)
                    .into_iter()
                    .map(Action::Pick)
                    .collect()
            }
            _ => unreachable!("not a lane H decision: {d:?}"),
        };
        v.push(Action::No);
        v
    }

    pub(super) fn lph_decide(&mut self, p: PlayerId, d: Decision, a: Action) {
        match d {
            Decision::LpHAppreciationSearch { source, x, mut found } => match a {
                Action::Pick(c) => {
                    found.push(c);
                    self.lph_appreciation_next(p, Decision::LpHAppreciationSearch { source, x, found });
                }
                _ => self.lph_appreciation_found(p, found),
            },
            Decision::LpHAppreciationOpponentChooses {
                caster,
                found,
                mut chosen,
            } => {
                if let Action::Pick(c) = a {
                    chosen.push(c);
                }
                if chosen.len() < 2 {
                    self.ask(
                        p,
                        Decision::LpHAppreciationOpponentChooses {
                            caster,
                            found,
                            chosen,
                        },
                    );
                } else {
                    self.lph_appreciation_finish(caster, found, chosen);
                }
            }
            Decision::LpHGenesisPick { .. } => {
                if let Action::Pick(c) = a {
                    self.move_to_under(c, p);
                }
                self.shuffle_library(p);
            }
            Decision::LpHRescuerPick {
                source,
                left,
                mut chosen,
            } => match a {
                Action::Pick(c) => {
                    let left = left - self.lph_card_power(c);
                    chosen.push(c);
                    self.lph_rescuer_next(p, Decision::LpHRescuerPick { source, left, chosen });
                }
                _ => self.lph_rescuer_finish(p, source, chosen),
            },
            _ => unreachable!("not a lane H decision: {d:?}"),
        }
    }

    /// A creature card's power in the graveyard: its printed power (no less than 0).
    fn lph_card_power(&self, c: ObjId) -> i32 {
        self.def_of(c).power.max(0)
    }

    /// Moorland Rescuer's choices: other creature cards in `p`'s graveyard with power `left` or
    /// less, not yet chosen.
    fn lph_rescuer_candidates(&self, p: PlayerId, source: ObjId, left: i32, chosen: &[ObjId]) -> Vec<ObjId> {
        self.players[p]
            .graveyard
            .iter()
            .copied()
            .filter(|&c| {
                c != source
                    && !chosen.contains(&c)
                    && self.def_of(c).types.creature
                    && self.lph_card_power(c) <= left
            })
            .collect()
    }

    /// Asks for Moorland Rescuer's next card, or returns the chosen ones when nothing else fits.
    fn lph_rescuer_next(&mut self, p: PlayerId, d: Decision) {
        let Decision::LpHRescuerPick { source, left, chosen } = &d else {
            unreachable!()
        };
        if self.lph_rescuer_candidates(p, *source, *left, chosen).is_empty() {
            let (source, chosen) = (*source, chosen.clone());
            self.lph_rescuer_finish(p, source, chosen);
        } else {
            self.ask(p, d);
        }
    }

    /// The chosen creature cards return together; then "Exile this card." (if it's still in the
    /// graveyard).
    fn lph_rescuer_finish(&mut self, p: PlayerId, source: ObjId, chosen: Vec<ObjId>) {
        let back: Vec<ObjId> = chosen
            .into_iter()
            .filter(|&c| self.obj(c).zone == Zone::Graveyard)
            .collect();
        for &c in &back {
            self.move_to_under(c, p);
        }
        self.entered_together(&back);
        if self.obj(source).zone == Zone::Graveyard {
            self.move_to(source, Zone::Exile);
        }
    }

    /// CR 700.9: a creature with a counter on it, equipped, or enchanted by an Aura its controller
    /// controls. Only printed Aura and Equipment status counts (no statics read here, so a static
    /// scoped to modified creatures doesn't depend on other statics).
    pub(super) fn lph_is_modified(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return false;
        }
        if self.has_counter(id) {
            return true;
        }
        let (zcc, controller) = (o.zcc, o.controller);
        self.battlefield.iter().any(|&a| {
            let x = self.obj(a);
            if x.attached_to != Some((id, zcc)) {
                return false;
            }
            let d = self.def_of(a);
            let aura = d.aura || d.reanimating_aura || x.bestowed;
            d.subtypes.iter().any(|s| s == "Equipment") || (aura && x.controller == controller)
        })
    }

    /// Polukranos, Engine of Ruin: "Whenever ... another nontoken Hydra you control dies" (the
    /// creature `id` just died under `last_controller`; checked as it last existed).
    pub(super) fn lph_nontoken_hydra_died(&mut self, id: ObjId, last_controller: PlayerId) {
        if self.is_token(id) {
            return;
        }
        let hydra = self.def_of(id).subtypes.iter().any(|s| s == "Hydra")
            || self.obj(id).last_subtypes.contains(&"Hydra")
            || self.def_of(id).changeling;
        if !hydra {
            return;
        }
        for any in self.permanents(last_controller).collect::<Vec<_>>() {
            if self.lost_abilities(any) {
                continue;
            }
            let whens: Vec<When> = self.def_of(any).triggers.iter().map(|tr| tr.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if w == When::LpHAnotherNontokenHydraYouControlDies {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(any, last_controller)
                    });
                }
            }
        }
    }

    /// The card `id` died while transformed and is front face up again: its front face's
    /// `When::LpHDiedTransformed` triggers (Polukranos's "Whenever Polukranos ... dies").
    pub(super) fn lph_died_transformed(&mut self, id: ObjId, last_controller: PlayerId) {
        let whens: Vec<When> = self.def_of(id).triggers.iter().map(|tr| tr.when).collect();
        for (n, w) in whens.into_iter().enumerate() {
            if w == When::LpHDiedTransformed {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(id, last_controller)
                });
            }
        }
    }

    /// Ecological Appreciation's choices: creature cards in `p`'s library and graveyard with mana
    /// value `x` or less, named differently from each `found` card.
    fn lph_appreciation_candidates(&self, p: PlayerId, x: u8, found: &[ObjId]) -> Vec<ObjId> {
        let pl = &self.players[p];
        pl.library
            .iter()
            .chain(pl.graveyard.iter())
            .copied()
            .filter(|&c| {
                let d = self.def_of(c);
                d.types.creature
                    && d.cost.mana_value() <= x as u32
                    && !found.contains(&c)
                    && !found.iter().any(|&f| self.def_of(f).name == d.name)
            })
            .collect()
    }

    /// Asks for the next Ecological Appreciation card, or finishes the search (four found, or
    /// nothing more to find).
    fn lph_appreciation_next(&mut self, p: PlayerId, d: Decision) {
        let Decision::LpHAppreciationSearch { x, found, .. } = &d else {
            unreachable!()
        };
        if found.len() >= 4 || self.lph_appreciation_candidates(p, *x, found).is_empty() {
            let found = found.clone();
            self.lph_appreciation_found(p, found);
        } else {
            self.ask(p, d);
        }
    }

    /// The cards are revealed; an opponent chooses two of them (all of them, if two or fewer).
    fn lph_appreciation_found(&mut self, p: PlayerId, found: Vec<ObjId>) {
        if found.len() <= 2 {
            let chosen = found.clone();
            self.lph_appreciation_finish(p, found, chosen);
        } else {
            self.ask(
                opponent(p),
                Decision::LpHAppreciationOpponentChooses {
                    caster: p,
                    found,
                    chosen: Vec::new(),
                },
            );
        }
    }

    /// "Shuffle the chosen cards into your library and put the rest onto the battlefield."
    fn lph_appreciation_finish(&mut self, p: PlayerId, found: Vec<ObjId>, chosen: Vec<ObjId>) {
        for &c in &chosen {
            if self.obj(c).zone == Zone::Graveyard {
                self.move_to(c, Zone::Library);
            }
        }
        let rest: Vec<ObjId> = found
            .into_iter()
            .filter(|c| !chosen.contains(c))
            .filter(|&c| matches!(self.obj(c).zone, Zone::Library | Zone::Graveyard))
            .collect();
        for &c in &rest {
            self.move_to_under(c, p);
        }
        self.entered_together(&rest);
        self.shuffle_library(p);
    }

    /// Hungering Hydra: "This creature can't be blocked by more than one creature." Whether
    /// `attacker` (with that ability) already has a blocker other than `blocker`.
    pub(super) fn lph_blocker_limit_reached(&self, blocker: ObjId, attacker: ObjId) -> bool {
        self.def_of(attacker).zones.lph_max_one_blocker
            && !self.lost_abilities(attacker)
            && self
                .combat
                .as_ref()
                .is_some_and(|c| c.blockers_of(attacker).any(|b| b != blocker))
    }
}
