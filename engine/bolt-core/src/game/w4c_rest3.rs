//! Push 4 core, lane rest3: one small piece each for the last missing precon cards. Everything else
//! they need is other lanes'. Tests in bolt-cards/tests/w4_c_rest3.rs.
//!
//! - [`When::W4cRest3TargetOfSpell`] and [`W4cRest3Effect::DamageAboutPlayer`]: damage to the controller
//!   of the spell that targeted this (Bonecrusher Giant).
//! - [`W4cRest3Effect::MayAttachTaken`]: "If an Equipment is put onto the battlefield this way, you may
//!   attach it to a creature you control", after lane p4's look (Armored Skyhunter).
//! - `W4cRestrictRule::CantAttackYouAlone`: "can't attack you", planeswalkers not included (Fealty to
//!   the Realm).
//! - `W4cP2Who::w4c_rest3_not_creature_or_equipment`: "noncreature, non-Equipment" (Dan Lewis).

use super::w4c_p2::W4cP2Gives;
use super::*;

/// Lane rest3's effects ([`Effect::LaneW4cRest3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRest3Effect {
    /// The source deals this much damage to the player the trigger is about.
    DamageAboutPlayer(i32),
    /// You may attach the Equipment the last `W4cP4Effect::Look` put onto the battlefield (one card at
    /// most) to a creature you control.
    MayAttachTaken,
}

/// Lane rest3's part of the game.
#[derive(Clone, Debug, Default)]
pub struct W4cRest3State {
    /// Some object has been a card with [`When::W4cRest3TargetOfSpell`].
    pub on: bool,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4c_rest3_note_def(&mut self, def: usize) {
        self.w4c_rest3.on |= self.defs[def]
            .triggers
            .iter()
            .any(|t| t.when == When::W4cRest3TargetOfSpell);
    }

    /// The permanent `id` became the target of a spell `caster` controls (`Game::ward_check`).
    pub(super) fn w4c_rest3_targeted(&mut self, id: ObjId, caster: PlayerId) {
        let before = self.triggered.len();
        self.fire_source(id, When::W4cRest3TargetOfSpell);
        for t in &mut self.triggered[before..] {
            t.about = Some(caster);
        }
    }

    pub(super) fn w4c_rest3_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cRest3Effect) {
        match e {
            W4cRest3Effect::DamageAboutPlayer(amount) => {
                if let Some(q) = item.about.filter(|&q| !self.has_left(q)) {
                    let hit = Effect::Damage {
                        amount,
                        kicked: None,
                        to: Recipient::Seat(q as u8),
                    };
                    self.run_effect(item, legal, hit);
                }
            }
            W4cRest3Effect::MayAttachTaken => {
                let p = item.controller;
                for what in self.w4p4_taken().to_vec() {
                    let o = self.obj(what);
                    let mine = o.zone == Zone::Battlefield && o.controller == p;
                    let ask = Decision::LpFAttachEach {
                        what,
                        rest: Vec::new(),
                    };
                    // Not asked with no creature it could be attached to.
                    if mine && self.has_subtype(what, "Equipment") && self.lpf_answers(p, &ask).len() > 1 {
                        self.ask(p, ask);
                        return;
                    }
                }
            }
        }
    }

    /// Whether `x` is a noncreature, non-Equipment permanent as `source`'s static ability starts to
    /// apply (CR 613.6, 613.7): being made an Equipment by that ability itself doesn't count, by an
    /// earlier one it does.
    pub(super) fn w4c_rest3_could_equip(&self, source: ObjId, x: ObjId) -> bool {
        if self.types_of(x).creature || self.w4cp2_base(x).subtypes.iter().any(|s| s == "Equipment") {
            return false;
        }
        let time = (self.w4cp2_static_time(source), source.0);
        !self.battlefield.iter().any(|&g| {
            let grants = &self.w4cp2_base(g).mana_ext.w4c_p2.grants;
            g != source
                && grants.iter().any(|k| {
                    matches!(&*k.gives, W4cP2Gives::Subtype("Equipment"))
                        && (self.w4cp2_static_time(g), g.0) < time
                        && !self.lost_abilities(g)
                        && self.w4cp2_is(k.who, self.obj(g).controller, g, x)
                })
        })
    }
}
