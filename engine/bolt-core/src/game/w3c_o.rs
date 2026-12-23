//! Cards push 3, core lane O: saddled Mounts (CR 702.171), read and made. Every hook sits behind
//! `W3cOState::on`, set by `Game::w3co_note_def` when a card definition with one of this lane's
//! triggers or its [`W3cOExt`] is added to the game, so a game without one runs exactly as before.
//!
//! - **Reading "saddled"** ([`Game::is_saddled`]): a Mount a resolved saddle ability made saddled
//!   (`Game::saddled`, with its riders) or an effect did (`W3cOState::saddled`, no riders). It lasts
//!   until end of turn or until the permanent leaves the battlefield (CR 702.171b).
//! - **"Whenever this attacks while saddled"** (`When::W3cOAttacksWhileSaddled`): checked only as the
//!   attacker is declared (CR 508.3a, 603.2): it isn't an intervening "if", so what happens to the
//!   Mount afterwards doesn't stop the ability.
//! - **"This creature saddles a Mount or crews a Vehicle during your main phase"**
//!   (`When::W3cORidesInMainPhase`): as the cost is paid (CR 702.122c, 702.171c), so it resolves
//!   before the crew or saddle ability. The player may tap more riders than the cost needs when one
//!   of them has this trigger (`Decision::CrewTap`, as when one rider isn't enough).
//! - An entering Mount or Vehicle (`When::W3cOSubtypeYouControlEnters`; `SubtypeYouControlEnters`
//!   sees creatures only), crewing and saddling with toughness ([`W3cOExt`]), and a library search
//!   that puts any nonland permanent card onto the battlefield, an Aura card attached to what the
//!   player chooses (`SearchTo::W3cOBattlefield`, CR 303.4f).

use super::*;
use crate::card::W3cOExt;
use crate::effect::W3cOEffect;

#[derive(Clone, Debug, Default)]
pub struct W3cOState {
    /// A card with one of this lane's hooked pieces is in the game.
    pub on: bool,
    /// Permanents an effect made saddled: (permanent, its zcc, turn). Kept apart from
    /// `Game::saddled`, which lists riders ("a creature that saddled it this turn").
    pub saddled: Vec<(ObjId, u32, u32)>,
}

impl Game {
    pub(super) fn w3co_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let has = |f: &crate::card::CardDef| {
            f.mana_ext.w3c_o != W3cOExt::default() || f.triggers.iter().any(|t| Game::w3co_when(t.when))
        };
        self.w3co.on |= has(d) || d.back.as_deref().is_some_and(has);
    }

    /// Whether `w` is one of this lane's trigger events.
    fn w3co_when(w: When) -> bool {
        matches!(
            w,
            When::W3cOAttacksWhileSaddled | When::W3cORidesInMainPhase | When::W3cOSubtypeYouControlEnters(_)
        )
    }

    /// Whether `id` is saddled now (CR 702.171b).
    pub fn is_saddled(&self, id: ObjId) -> bool {
        let (o, turn) = (self.obj(id), self.turn);
        o.zone == Zone::Battlefield
            && (self.saddled.iter().any(|e| (e.0, e.1, e.4) == (id, o.zcc, turn))
                || self.w3co.saddled.contains(&(id, o.zcc, turn)))
    }

    pub(super) fn w3co_effect(&mut self, item: &StackItem, legal: &[bool], e: W3cOEffect) {
        let turn = self.turn;
        match e {
            W3cOEffect::StopIfThisLeft => {
                let here = self.obj(item.source).zone == Zone::Battlefield && self.still_same_source(item);
                if let (false, Some(r)) = (here, self.resolving.as_mut()) {
                    r.remaining.clear();
                }
            }
            W3cOEffect::SlotBecomesSaddled { slot, if_mount } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let zcc = self.obj(c).zcc;
                    if self.obj(c).zone == Zone::Battlefield && (!if_mount || self.has_subtype(c, "Mount")) {
                        self.w3co.saddled.retain(|e| e.2 == turn && e.0 != c);
                        self.w3co.saddled.push((c, zcc, turn));
                    }
                }
            }
            W3cOEffect::SlotBecomesArtifactCreature { slot, if_vehicle } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Battlefield
                        && (!if_vehicle || self.has_subtype(c, "Vehicle"))
                    {
                        // Both types in addition (layer 4); its power and toughness are its own.
                        let change = TypeChange {
                            turn,
                            artifact: true,
                            creature: true,
                            ..TypeChange::default()
                        };
                        self.add_type_change(c, change);
                    }
                }
            }
        }
    }

    /// `c` was just declared as an attacker.
    pub(super) fn w3co_attacks(&mut self, c: ObjId) {
        if self.is_saddled(c) {
            self.fire_source(c, When::W3cOAttacksWhileSaddled);
        }
    }

    /// `id` entered the battlefield (its enters triggers are being gathered).
    pub(super) fn w3co_entered(&mut self, id: ObjId) {
        let p = self.obj(id).controller;
        for x in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if matches!(w, When::W3cOSubtypeYouControlEnters(sub) if self.has_subtype(id, sub)) {
                    let before = self.triggered.len();
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(x, p)
                    });
                    self.fill_triggering(before, id);
                }
            }
        }
    }

    fn w3co_main_phase_of(&self, p: PlayerId) -> bool {
        self.active == p && matches!(self.step, Step::Main1 | Step::Main2)
    }

    /// `first` and `more`, creatures `p` controls, were just tapped to crew or saddle `mount`.
    pub(super) fn w3co_rode(&mut self, p: PlayerId, mount: ObjId, first: ObjId, more: &[ObjId]) {
        if !self.w3co_main_phase_of(p) {
            return;
        }
        let before = self.triggered.len();
        for &c in std::iter::once(&first).chain(more) {
            self.fire_source(c, When::W3cORidesInMainPhase);
        }
        self.fill_triggering(before, mount);
    }

    /// Whether to ask for more riders though `victim` alone pays to crew or saddle `id`: "tap any
    /// number of" creatures, and another one here triggers on riding.
    pub(super) fn w3co_more_riders(&self, p: PlayerId, id: ObjId, n: usize, victim: ObjId) -> bool {
        if !self.w3co.on || !self.w3co_main_phase_of(p) {
            return false;
        }
        let a = self.activated_of(id, n);
        let need = a.crew.max(a.saddle) as i32;
        need > 0
            && self.crew_power(victim) >= need
            && self.crew_candidates(p, id, &[victim]).into_iter().any(|c| {
                let rides = |t: &crate::effect::Trigger| t.when == When::W3cORidesInMainPhase;
                !self.lost_abilities(c) && self.def_of(c).triggers.iter().any(rides)
            })
    }

    /// Interface Ace: the toughness `c` crews Vehicles and saddles Mounts with, in place of its
    /// power (`None` for every other creature).
    pub(super) fn w3co_crew_toughness(&self, c: ObjId) -> Option<i32> {
        (self.def_of(c).mana_ext.w3c_o.rides_with_toughness && !self.lost_abilities(c))
            .then(|| self.toughness(c).max(0))
    }

    /// A search found `c`: onto the battlefield, untapped. An Aura card enters attached to an object
    /// the player chooses (CR 303.4f), or stays in the library if it could enchant nothing
    /// (CR 303.4g).
    pub(super) fn w3co_search_put(&mut self, p: PlayerId, c: ObjId) {
        let d = self.def_of(c);
        if !(d.aura || d.reanimating_aura) {
            self.move_to(c, Zone::Battlefield);
        } else if !self.aura_hosts(c, p).is_empty() {
            let ask = Decision::AuraEntersAttachedTo {
                aura: c,
                auras: Vec::new(),
                rest: Vec::new(),
            };
            self.ask(p, ask);
        }
    }
}
