//! Push 4 core, lane rest2: small pieces for precon cards built on lane type's changes
//! (game/w4c_type.rs) and lane p1's "dies" triggers (game/w4c_p1.rs).
//!
//! - [`W4cRest2Effect`]: resolved effects. The ones that change what a permanent is are lane type's
//!   own changes, so they follow its timestamps.
//! - A spell that became a color this turn ([`W4cRest2State::spells`]): read by `Game::w4ty_colors`,
//!   which lane type's `on` guards. The permanent it becomes stays that color (CR 400.7a).
//! - A card that returns to its owner's hand at the next end step, and whose trigger that is
//!   ([`W4cRest2State::returns`]).
//! - Every Aura on a player who has left goes to the graveyard (`Game::rest2_auras_on_no_one`).
//! - `When::W4cRest2CreatureBlocksThis`, a card's own or one that lane p2 gives (game/w4c_p2.rs).
//!
//! Nothing else here runs in a game without this lane's effects.

use super::w4c_type::{W4cBecome, W4cTypeEffect, W4cTypeWho};
use super::*;
use crate::W4cP2Gives;

/// This lane's effects ([`Effect::LaneW4cRest2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRest2Effect {
    /// Each target becomes this, with no duration ("Any number of target ... have base power and
    /// toughness 4/4").
    TargetsBecome(W4cBecome),
    /// "Nonland permanents your opponents control lose [keywords] until end of turn." The group is
    /// fixed as this resolves (CR 611.2c).
    OpponentsNonlandsLose(Keywords),
    /// "Destroy all nonland permanents", all at once (CR 608.2f): what was indestructible or had umbra
    /// armor as it began stays, even if what made it so is destroyed too.
    DestroyNonlands,
    /// "Each creature with power `power` or greater you control deals damage equal to its power to"
    /// the permanent in `slot`.
    EachStrongDamages { slot: u8, power: i32 },
    /// "Mill `n` cards. You gain 1 life for each land card milled this way."
    MillGainPerLand(u8),
    /// The permanent in `slot` gains protection from this color (WUBRG index) until end of turn.
    ProtectionFromColor { slot: u8, color: u8 },
    /// The spell or permanent in `slot` becomes this color (WUBRG index) until end of turn.
    BecomesColor { slot: u8, color: u8 },
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cRest2State {
    /// Spells with a color until end of turn: (the spell, its zone-change count, the turn, colors).
    /// The newest is last.
    spells: Vec<(ObjId, u32, u32, [bool; 5])>,
    /// Some card in the game has, or gives, a `When::W4cRest2CreatureBlocksThis` trigger.
    pub blocked: bool,
    /// Cards to return to their owners' hands at the beginning of the next end step: (the card, its
    /// zone-change count, whose delayed trigger it is).
    returns: Vec<(ObjId, u32, PlayerId)>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn rest2_note_def(&mut self, def: usize) {
        let wanted = |w: When| w == When::W4cRest2CreatureBlocksThis;
        let d = &self.defs[def];
        self.rest2.blocked |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            let ext = &f.mana_ext.w4c_p2;
            let given = ext.grants.iter().map(|g| &g.gives);
            f.triggers.iter().any(|t| wanted(t.when))
                || given
                    .chain(ext.gifts.iter().map(|g| &g.1))
                    .any(|g| matches!(&**g, W4cP2Gives::Trigger(t) if wanted(t.when)))
        });
    }

    /// The Aura with umbra armor on `id` that would be destroyed in its place (CR 702.89a).
    pub(super) fn rest2_umbra_on(&self, id: ObjId) -> Option<ObjId> {
        let here = Some((id, self.obj(id).zcc));
        self.battlefield.iter().copied().find(|&a| {
            self.obj(a).attached_to == here
                && (self.def_of(a).umbra_armor || self.lpt_granted_umbra_armor(a, id))
                && !self.lost_abilities(a)
        })
    }

    /// CR 704.5m: Auras whose enchanted player has left the game go to the graveyard.
    pub(super) fn rest2_auras_on_no_one(&self, dies: &mut Vec<ObjId>) {
        for &x in &self.battlefield {
            let gone = self.obj(x).enchanted_player.is_some_and(|q| self.has_left(q));
            if gone && !dies.contains(&x) {
                dies.push(x);
            }
        }
    }

    /// `p`'s delayed trigger: `c` returns to its owner's hand at the beginning of the next end step.
    pub(super) fn rest2_return_at_end(&mut self, c: ObjId, p: PlayerId) {
        let zcc = self.obj(c).zcc;
        self.rest2.returns.push((c, zcc, p));
    }

    /// The beginning of the end step. A player who has left has no triggers any more (CR 800.4d).
    pub(super) fn rest2_returns_to_hand(&mut self) {
        for (c, zcc, p) in std::mem::take(&mut self.rest2.returns) {
            let o = self.obj(c);
            if (o.zone, o.zcc) == (Zone::Graveyard, zcc) && !self.has_left(p) {
                self.move_to(c, Zone::Hand);
            }
        }
    }

    /// Blockers have been declared, every defending player's: `When::W4cRest2CreatureBlocksThis`.
    pub(super) fn rest2_blocks_declared(&mut self) {
        let blocks = self.combat.as_ref().map_or(Vec::new(), |c| c.blocks.clone());
        for (blocker, attacker) in blocks {
            if self.lost_abilities(attacker) {
                continue;
            }
            let you = self.obj(attacker).controller;
            let whens: Vec<When> = self.def_of(attacker).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if w == When::W4cRest2CreatureBlocksThis {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(blocker),
                        amount: self.obj(blocker).zcc as i32,
                        ..Game::casting(attacker, you)
                    });
                }
            }
        }
    }

    /// The colors an effect gave `id`, a spell on the stack, this turn.
    pub(super) fn rest2_spell_colors(&self, id: ObjId) -> Option<[bool; 5]> {
        let zcc = self.obj(id).zcc;
        self.rest2
            .spells
            .iter()
            .rfind(|e| e.0 == id && e.1 == zcc && e.2 == self.turn)
            .map(|e| e.3)
    }

    pub(super) fn rest2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cRest2Effect) {
        let p = item.controller;
        match e {
            W4cRest2Effect::TargetsBecome(how) => {
                for n in 0..item.targets.len() {
                    let become_ = W4cTypeEffect::Become {
                        who: W4cTypeWho::Slot(n as u8),
                        how,
                        for_good: true,
                    };
                    self.w4ty_effect(item, legal, become_);
                }
            }
            W4cRest2Effect::OpponentsNonlandsLose(keywords) => {
                let ids: Vec<ObjId> = self
                    .opponents_permanents(p)
                    .filter(|&x| !self.types_of(x).land)
                    .collect();
                self.w4ty_lose_keywords(&ids, keywords);
            }
            W4cRest2Effect::DestroyNonlands => {
                let mut doomed: Vec<(ObjId, u32)> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| !self.types_of(x).land)
                    .filter(|&x| !self.keywords(x).has(Keywords::INDESTRUCTIBLE))
                    .map(|x| (x, self.obj(x).zcc))
                    .collect();
                // It's one event: umbra armor replaces it for the permanent although the Aura is
                // destroyed too. One after another, those permanents come before their Auras.
                doomed.sort_by_key(|&(x, _)| self.rest2_umbra_on(x).is_none());
                for (x, zcc) in doomed {
                    // Not an Aura that went in its permanent's place just now.
                    if (self.obj(x).zone, self.obj(x).zcc) == (Zone::Battlefield, zcc) {
                        self.destroy(x);
                    }
                }
            }
            W4cRest2Effect::EachStrongDamages { slot, power } => {
                let Some(t) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let zcc = self.obj(t).zcc;
                let strong: Vec<(ObjId, i32)> = self
                    .creatures(p)
                    .map(|c| (c, self.power(c)))
                    .filter(|&(_, n)| n >= power)
                    .collect();
                for (c, n) in strong {
                    if self.obj(t).zone == Zone::Battlefield && self.obj(t).zcc == zcc {
                        self.deal_damage(c, Target::Object(t), n);
                    }
                }
            }
            W4cRest2Effect::MillGainPerLand(n) => {
                let milled = self.mill(p, n as usize);
                let lands = milled.iter().filter(|&&c| self.def_of(c).types.land).count();
                if lands > 0 {
                    self.gain_life(p, lands as i32);
                }
            }
            W4cRest2Effect::ProtectionFromColor { slot, color } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let mut colors = [false; 5];
                colors[color as usize] = true;
                let (zcc, turn) = (self.obj(id).zcc, self.turn);
                self.protection_grants.retain(|g| g.3 == turn);
                self.protection_grants.push((id, zcc, colors, turn));
            }
            W4cRest2Effect::BecomesColor { slot, color } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let mut colors = [false; 5];
                colors[color as usize] = true;
                let how = W4cBecome {
                    colors: Some(colors),
                    ..W4cBecome::default()
                };
                if self.obj(id).zone == Zone::Stack {
                    let (zcc, turn) = (self.obj(id).zcc, self.turn);
                    self.rest2.spells.retain(|e| e.2 == turn);
                    self.rest2.spells.push((id, zcc, turn, colors));
                    // CR 400.7a: the permanent it becomes, its next object, is still that color. In any
                    // other zone type changes aren't read.
                    self.w4ty_becomes_later(item, id, how);
                } else {
                    let become_ = W4cTypeEffect::Become {
                        who: W4cTypeWho::Slot(slot),
                        how,
                        for_good: false,
                    };
                    self.w4ty_effect(item, legal, become_);
                }
            }
        }
    }
}
