//! Push 4 core, lane fill1: the last pieces of six precon cards.
//!
//! - [`W4cFill1Effect::ShareKeywords`]: each keyword of a list your creatures have, all of them gain
//!   until end of turn, skulk too (Odric, Lunarch Marshal).
//! - [`W4cFill1Effect::DestroyTargetsThenOoze`]: the total mana value of the permanents destroyed this
//!   way (Convert to Slime).
//! - [`W4cFill1Effect::MillTwoSacrificeIfTypesShared`]: "two cards that share all their card types"
//!   (Demonic Covenant).
//! - [`W4cFill1Effect::ExilePileManifest`]: a shuffled face-down pile (Jeskai Infiltrator).
//! - [`When::W4cFill1LandYouControlEnters`] and [`W4cFill1Effect::DamageByLand`]: whether the land that
//!   entered is a Mountain, or was as it last existed (Akoum Hellkite).
//!
//! The Warring Triad needs nothing here: lanes cond2 (not a creature unless) and actcost (a mill in the
//! cost, mana for the target player) have it.
//!
//! Every hook in game.rs is behind [`W4cFill1State::on`], set only by a card with one of these effects.

use super::w4c_cond::{W4cCond, W4cCondCount, W4cCondWho};
use super::*;

/// Lane fill1's effects ([`Effect::LaneW4cFill1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFill1Effect {
    /// "Creatures you control gain first strike until end of turn if a creature you control has first
    /// strike. The same is true for flying, deathtouch, double strike, haste, hexproof, indestructible,
    /// lifelink, menace, reach, skulk, trample, and vigilance."
    ShareKeywords,
    /// Destroy the legal targets. "Then if there are four or more card types among cards in your
    /// graveyard, create an X/X [`ooze`], where X is the total mana value of permanents destroyed this
    /// way."
    DestroyTargetsThenOoze { ooze: usize },
    /// "Mill two cards. If two cards that share all their card types were milled this way, sacrifice
    /// this."
    MillTwoSacrificeIfTypesShared,
    /// "Exile [this] and the top card of your library in a face-down pile, shuffle that pile, then
    /// manifest those cards."
    ExilePileManifest,
    /// "This deals 1 damage to [the target in slot 0]. If that land is a [subtype], this deals 2 damage
    /// instead."
    DamageByLand { subtype: &'static str },
}

/// The land types a [`W4cFill1Effect::DamageByLand`] may ask about: what's remembered of lands that left.
const LAND_TYPES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// Odric's keywords, skulk aside (it isn't one of [`Keywords`]).
const SHARED: [Keywords; 12] = [
    Keywords::FIRST_STRIKE,
    Keywords::FLYING,
    Keywords::DEATHTOUCH,
    Keywords::DOUBLE_STRIKE,
    Keywords::HASTE,
    Keywords::HEXPROOF,
    Keywords::INDESTRUCTIBLE,
    Keywords::LIFELINK,
    Keywords::MENACE,
    Keywords::REACH,
    Keywords::TRAMPLE,
    Keywords::VIGILANCE,
];

/// Lane fill1's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cFill1State {
    /// A card using this lane was added to the game (never cleared).
    pub on: bool,
    /// One of them asks about a land that entered.
    lands: bool,
    /// Lands that left the battlefield while something was on the stack: the land, its zone-change count
    /// on the battlefield, and its basic land types ([`LAND_TYPES`]) as the event that took it began.
    left: Vec<(ObjId, u32, [bool; 5])>,
    /// The token being created and its X/X size ([`Game::w4cfill1_size_token`]).
    sized: Option<(usize, i32)>,
}

impl Game {
    /// Token `id` is about to enter (`Game::create_token`): if it's the X/X being created, and not
    /// another token instead of it, it has its size from the start (CR 111.3).
    pub(super) fn w4cfill1_size_token(&mut self, id: ObjId) {
        if let Some((def, x)) = self.w4cfill1.sized {
            if self.obj(id).def == def {
                self.obj_mut(id).copy_base_pt = Some((x, x));
            }
        }
    }

    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4cfill1_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            let abilities = f.triggers.iter().map(|t| &t.ability).chain(&f.spell);
            for e in abilities.flat_map(|a| &a.effects) {
                let Effect::LaneW4cFill1(e) = e else { continue };
                self.w4cfill1.on = true;
                match e {
                    W4cFill1Effect::DamageByLand { .. } => {
                        self.w4cfill1.lands = true;
                        self.w4p1.on = true; // the battlefield as the event began (game/w4c_p1.rs)
                    }
                    W4cFill1Effect::ShareKeywords => self.w4c_dmgtrig2.on = true, // skulk for a turn
                    W4cFill1Effect::ExilePileManifest => self.w4cfd.on = true,    // game/w4c_facedown.rs
                    _ => {}
                }
            }
        }
    }

    /// Whether lane p1 should remember the battlefield, with every basic land type, whatever leaves.
    pub(super) fn w4cfill1_land_types_asked(&self) -> &'static [&'static str] {
        if self.w4cfill1.lands {
            &LAND_TYPES
        } else {
            &[]
        }
    }

    /// `land` entered the battlefield under `p`'s control: "that land" is the trigger's `extra`, the
    /// object it is now its amount (CR 400.7).
    pub(super) fn w4cfill1_land_entered(&mut self, p: PlayerId, land: ObjId) {
        let (before, zcc) = (self.triggered.len(), self.obj(land).zcc);
        self.fire(p, When::W4cFill1LandYouControlEnters, None);
        for t in &mut self.triggered[before..] {
            t.extra = Some(land);
            t.amount = zcc as i32;
        }
    }

    /// `id` is leaving the battlefield (`Game::move_to`), after lane p1 looked.
    pub(super) fn w4cfill1_leaving(&mut self, id: ObjId) {
        if !self.w4cfill1.lands {
            return;
        }
        if self.items.is_empty() && self.triggered.is_empty() && self.resolving.is_none() {
            self.w4cfill1.left.clear(); // nothing can ask about them any more
        }
        let zcc = self.obj(id).zcc;
        let types = std::array::from_fn(|i| {
            // As the event began: what made it that type may be leaving too (CR 608.2h).
            self.w4cp1_seen_subtype(id, zcc, LAND_TYPES[i])
                .unwrap_or_else(|| self.has_subtype(id, LAND_TYPES[i]))
        });
        self.w4cfill1.left.push((id, zcc, types));
    }

    /// Whether the land the trigger is about has this basic land type, or had as it last existed.
    fn w4cfill1_that_land_is(&self, item: &StackItem, subtype: &str) -> bool {
        let Some(land) = item.extra else { return false };
        let o = self.obj(land);
        if o.zone == Zone::Battlefield && o.zcc as i32 == item.amount {
            return self.has_subtype(land, subtype);
        }
        let mut last = self.w4cfill1.left.iter().rev();
        last.find(|e| e.0 == land && e.1 as i32 == item.amount)
            .is_some_and(|e| (0..5).any(|i| e.2[i] && LAND_TYPES[i] == subtype))
    }

    pub(super) fn w4cfill1_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cFill1Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cFill1Effect::ShareKeywords => {
                // Which creatures is settled now (CR 611.2c), and so is which keywords.
                let mine: Vec<ObjId> = self.creatures(p).collect();
                let gained = SHARED
                    .into_iter()
                    .filter(|&k| mine.iter().any(|&c| self.keywords(c).has(k)))
                    .fold(Keywords::NONE, Keywords::with);
                let skulk = mine.iter().any(|&c| self.w4c_dmgtrig2_has_skulk(c));
                let turn = self.turn;
                for c in mine {
                    let zcc = self.obj(c).zcc;
                    if gained != Keywords::NONE {
                        self.until_eot.push(Modifier {
                            obj: c,
                            zcc,
                            power: 0,
                            toughness: 0,
                            keywords: gained,
                            dies: None,
                        });
                    }
                    if skulk {
                        let list = &mut self.w4c_dmgtrig2.skulk;
                        list.retain(|e| e.2 == turn && e.0 != c);
                        list.push((c, zcc, turn));
                    }
                }
            }
            W4cFill1Effect::DestroyTargetsThenOoze { ooze } => {
                let mut all: Vec<(ObjId, u32, u32)> = Vec::new();
                for slot in 0..item.targets.len() {
                    let Some(x) = Game::slot_object(item, legal, slot as u8) else {
                        continue;
                    };
                    // One permanent may be two of the targets (CR 115.3); it's destroyed once. All at
                    // once: what makes another indestructible still does if it's destroyed too.
                    let safe = self.keywords(x).has(Keywords::INDESTRUCTIBLE);
                    if !safe && !all.iter().any(|a| a.0 == x) {
                        let o = self.obj(x);
                        let value = if o.face_down || o.eternalized {
                            0 // no mana cost (CR 202.3a)
                        } else {
                            self.w4c_dmgmod_mana_value(x)
                        };
                        all.push((x, self.obj(x).zcc, value));
                    }
                }
                let mut total = 0;
                for (x, zcc, value) in all {
                    self.destroy(x);
                    if self.obj(x).zcc != zcc {
                        total += value;
                    }
                }
                let delirium = W4cCond::AtLeast(W4cCondWho::You, W4cCondCount::GraveyardCardTypes, 4);
                if self.w4c_cond_holds(&delirium, p, src) {
                    self.w4cfill1.sized = Some((ooze, total as i32));
                    self.create_token(p, ooze);
                    self.w4cfill1.sized = None;
                }
            }
            W4cFill1Effect::MillTwoSacrificeIfTypesShared => {
                let milled = self.mill(p, 2);
                // A milled card is found where it went if that's a public zone (CR 701.17c).
                let types: Vec<u16> = milled
                    .into_iter()
                    .filter(|&c| !matches!(self.obj(c).zone, Zone::Library | Zone::Hand))
                    .map(|c| self.w4c_cond2_card_types(c))
                    .collect();
                let shared = types.iter().enumerate().any(|(i, t)| types[..i].contains(t));
                let here = self.obj(src).zone == Zone::Battlefield
                    && self.still_same_source(item)
                    && self.obj(src).controller == p;
                if shared && here && !self.cant_be_sacrificed(src) {
                    self.move_to(src, Zone::Graveyard);
                    self.sacrificed(src, p);
                }
            }
            W4cFill1Effect::ExilePileManifest => {
                let mut pile: Vec<ObjId> = Vec::new();
                let top = self.players[p].library.last().copied();
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    let token = self.is_token(src); // no card: it can't be manifested (CR 701.40a)
                    self.move_to(src, Zone::Exile);
                    if !token && self.obj(src).zone == Zone::Exile {
                        self.obj_mut(src).face_down = true;
                        pile.push(src);
                    }
                }
                if let Some(c) = top.filter(|&c| self.obj(c).zone == Zone::Library) {
                    self.obj_mut(c).face_down = true; // nobody sees it
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        self.obj_mut(c).face_down = true;
                        pile.push(c);
                    } else {
                        self.obj_mut(c).face_down = false;
                    }
                }
                self.w4c_bugs57_shuffle_pile(&mut pile); // CR 701.24a (game/w4c_bugs57.rs)
                for c in pile {
                    self.w4cfd_manifest(p, c); // one at a time (CR 701.40e)
                }
            }
            W4cFill1Effect::DamageByLand { subtype } => {
                let amount = 1 + i32::from(self.w4cfill1_that_land_is(item, subtype));
                let to = Recipient::Target(0);
                let hit = Effect::Damage {
                    amount,
                    kicked: None,
                    to,
                };
                self.run_effect(item, legal, hit);
            }
        }
    }
}
