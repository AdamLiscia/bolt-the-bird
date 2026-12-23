//! Push 4 core, lane fill3.
//!
//! **Ashling, the Limitless.**
//! - The evoke {4} she gives is a way to cast a card from hand (`W3cEFrom::W4cFill3HandEvoke`), offered
//!   beside the card's own costs as lane E's ways are (game/w3c_e.rs). The spell keeps what evoke does
//!   after she has left. A copy of the spell isn't cast, so nothing gives it evoke (CR 707.2).
//! - "Whenever you sacrifice a nontoken Elemental" looks back (CR 603.10a): what the permanent was, its
//!   copiable values included, is noted as it leaves the battlefield ([`W4cFill3State::left`]), and an
//!   Ashling that's sacrificed herself, or together with others, still sees it.
//! - "At the beginning of your next end step, sacrifice it unless you pay" is a delayed trigger for each
//!   token (`Decision::PayUpkeep`).
//!
//! **Havengul Lich.** The card targeted may be cast from the graveyard it's in this turn, as one of lane
//! E's ways ([`Game::w4cf3_castable`]), for its costs and with its timing, either half of an Adventure
//! included. "When you cast it this turn" is a delayed trigger, pushed as it's cast, whatever
//! permission it was cast with; what it gives is lane borrow's (game/w4c_borrow.rs).
//!
//! Nothing here runs until a card with one of these pieces is in the game ([`W4cFill3State::on`]).

use super::w3c_e::W3cEFrom;
use super::w4c_borrow::{W4cAnyColor, W4cBorrowEffect, W4cBorrowOf};
use super::w4c_p2::{W4cP2To, W4cP2Until};
use super::*;

/// This lane's trigger conditions ([`When::W4cFill3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFill3When {
    /// "Whenever you sacrifice a nontoken Elemental".
    YouSacrificeNontokenElemental,
}

/// This lane's effects ([`Effect::LaneW4cFill3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFill3Effect {
    /// "Create a token that's a copy of it. The token gains haste until end of turn. At the beginning of
    /// your next end step, sacrifice it unless you pay {W}{U}{B}{R}{G}."
    AshlingsCopy,
    /// That delayed trigger; the token is its `extra`, the token's zone-change count its `amount`.
    SacrificeUnlessWubrg,
    /// "You may cast target creature card in a graveyard this turn. When you cast it this turn, this
    /// creature gains all activated abilities of that card until end of turn." The card is in slot 0.
    MayCastThenGain,
    /// Evoke's "when this permanent enters, if its evoke cost was paid, its controller sacrifices it".
    SacrificeEvoked,
}

/// A permanent's copiable values (CR 707.2).
#[derive(Clone, Copy, Debug)]
pub struct W4cFill3Values {
    pub def: usize,
    /// `W3cObj::form`.
    pub form: u32,
    /// Its back face was up.
    pub back: bool,
    /// Abilities copy exceptions gave it (`Object::sacrifice_when_targeted`, `upkeep_copy_token`).
    pub sacrifice: bool,
    pub upkeep: bool,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cFill3State {
    /// A card with one of this lane's pieces has been in the game (never cleared).
    pub on: bool,
    /// Spells cast for an evoke cost Ashling gave: the card, its zone-change count on the stack.
    evoked: Vec<(ObjId, u32)>,
    /// Nontoken Elementals that left the battlefield in this event: their zone-change count there.
    left: Vec<(ObjId, u32, W4cFill3Values)>,
    /// Permanents with this lane's triggers that left in this event: the ability and its controller.
    gone: Vec<(ObjId, PlayerId, Ability)>,
    /// What the Elementals sacrificed this turn were, by the number a trigger has in `amount`.
    sacrificed: Vec<(i32, u32, W4cFill3Values)>,
    next: i32,
    /// Tokens to sacrifice or pay for at the beginning of a player's next end step: the token, its
    /// zone-change count, the player, the ability's source.
    tokens: Vec<(ObjId, u32, PlayerId, ObjId)>,
    /// Graveyard cards that may be cast this turn (Havengul Lich).
    castable: Vec<Castable>,
}

/// "You may cast target creature card in a graveyard this turn", and what happens when it's cast.
#[derive(Clone, Debug)]
struct Castable {
    card: ObjId,
    /// The card's zone-change count in the graveyard.
    zcc: u32,
    player: PlayerId,
    turn: u32,
    source: ObjId,
    source_zcc: u32,
}

impl Game {
    pub(super) fn w4cf3_note_def(&mut self, def: usize) {
        let has = |d: &CardDef| {
            d.triggers.iter().any(|t| matches!(t.when, When::W4cFill3(_)))
                || d.zones
                    .w3c_e
                    .ways
                    .iter()
                    .any(|w| w.from == W3cEFrom::W4cFill3HandEvoke)
        };
        let d = &self.defs[def];
        self.w4cf3.on |= has(d) || d.back.as_deref().is_some_and(has);
    }

    /// A new event begins: what left before it didn't leave together with what leaves next.
    pub(super) fn w4cf3_new_event(&mut self) {
        self.w4cf3.left.clear();
        self.w4cf3.gone.clear();
    }

    // ----- Evoke -----

    /// Whether this casting action can be paid for with an evoke cost Ashling gives: not one that has an
    /// alternative cost of its own (CR 118.9a), an X greater than 0, or that casts another half.
    pub(super) fn w4cf3_evoke_allows(&self, a: &Action) -> bool {
        match *a {
            Action::Cast(_) | Action::CastKicked(_) => true,
            // Without an {X} in the mana cost it's how often another cost is paid (squad).
            Action::CastX(c, x) => x == 0 || self.def_of(c).cost.x == 0,
            Action::CastWith(c, _) => {
                let d = self.def_of(c);
                d.pitch_not_your_turn.is_none()
                    && d.mana_ext.pitch_with_life.is_none()
                    && d.gr_pc.pitch_blue == 0
                    && d.mana_ext.alt_sacrifice_nontoken_color.is_none()
            }
            _ => false,
        }
    }

    /// `card` is being cast for an evoke cost Ashling gave; `zcc` is its zone-change count as a spell.
    pub(super) fn w4cf3_evoked(&mut self, card: ObjId, zcc: u32) {
        // Those still on the stack: a countered one doesn't become a permanent.
        let objects = &self.objects;
        self.w4cf3.evoked.retain(|&(c, z)| {
            let o = &objects[c.0 as usize];
            c != card && o.zone == Zone::Stack && o.zcc == z
        });
        self.w4cf3.evoked.push((card, zcc));
    }

    /// The spell `id` has become a permanent (its enters triggers are being gathered).
    pub(super) fn w4cf3_entered(&mut self, id: ObjId) {
        let zcc = self.obj(id).zcc;
        let Some(i) = self.w4cf3.evoked.iter().position(|e| e.0 == id) else {
            return;
        };
        let (_, spell) = self.w4cf3.evoked.remove(i);
        if spell + 1 == zcc && !self.lost_abilities(id) {
            let evoke = vec![Effect::LaneW4cFill3(W4cFill3Effect::SacrificeEvoked)];
            self.w4cf3_push_trigger(id, self.obj(id).controller, Ability::new(vec![], evoke));
        }
    }

    // ----- Havengul Lich -----

    /// The graveyard cards `p` may cast this turn. A land isn't cast (CR 305.9), so a Dryad Arbor isn't
    /// one of them, and playing it is left to whatever else allows that.
    pub(super) fn w4cf3_castable(&self, p: PlayerId) -> Vec<ObjId> {
        let mut v: Vec<ObjId> = Vec::new();
        for e in &self.w4cf3.castable {
            let there = self.obj(e.card).zone == Zone::Graveyard && self.obj(e.card).zcc == e.zcc;
            let nonland = !self.def_of(e.card).types.land;
            if there && nonland && e.player == p && e.turn == self.turn && !v.contains(&e.card) {
                v.push(e.card);
            }
        }
        v
    }

    pub(super) fn w4cf3_may_cast(&self, p: PlayerId, c: ObjId) -> bool {
        self.w4cf3_castable(p).contains(&c)
    }

    /// `p` has just cast `card`: "when you cast it this turn", for each time the ability resolved.
    pub(super) fn w4cf3_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        let (turn, spell) = (self.turn, self.obj(card).zcc);
        let cast = |e: &Castable| (e.card, e.zcc + 1, e.player, e.turn) == (card, spell, p, turn);
        let due: Vec<Castable> = self.w4cf3.castable.iter().filter(|e| cast(e)).cloned().collect();
        self.w4cf3.castable.retain(|e| !cast(e));
        for e in due {
            if self.obj(e.source).zcc != e.source_zcc {
                continue; // "this creature" has left the battlefield: it gains nothing (CR 400.7)
            }
            let gain = Effect::LaneW4cBorrow(W4cBorrowEffect::Gain {
                to: W4cP2To::Source,
                of: W4cBorrowOf::Extra,
                any_color: W4cAnyColor::None,
                until: W4cP2Until::EndOfTurn,
            });
            self.w4cf3_push_trigger(e.source, p, Ability::new(vec![], vec![gain]));
            if let Some(t) = self.triggered.last_mut() {
                t.extra = Some(card);
            }
        }
    }

    // ----- Sacrifices -----

    /// `id` is about to leave the battlefield.
    pub(super) fn w4cf3_leaving(&mut self, id: ObjId) {
        let (zcc, controller) = (self.obj(id).zcc, self.obj(id).controller);
        if !self.lost_abilities(id) {
            let triggers = self.def_of(id).triggers.iter();
            let own: Vec<Ability> = triggers
                .filter(|t| matches!(t.when, When::W4cFill3(_)))
                .map(|t| t.ability.clone())
                .collect();
            let own = own.into_iter().map(|a| (id, controller, a));
            self.w4cf3.gone.extend(own);
        }
        if !self.is_token(id) && self.has_subtype(id, "Elemental") {
            let values = self.w4cf3_values(id);
            self.w4cf3.left.push((id, zcc, values));
        }
    }

    /// `p` sacrificed `id`, which has already left the battlefield.
    pub(super) fn w4cf3_sacrificed(&mut self, id: ObjId, p: PlayerId) {
        let mut left = self.w4cf3.left.iter().rev();
        let Some(&(_, _, values)) = left.find(|e| e.0 == id && e.1 < self.obj(id).zcc) else {
            return;
        };
        let turn = self.turn;
        let number = self.w4cf3.next;
        self.w4cf3.next = number.wrapping_add(1);
        self.w4cf3.sacrificed.retain(|e| e.1 == turn);
        self.w4cf3.sacrificed.push((number, turn, values));
        let before = self.triggered.len();
        let when = When::W4cFill3(W4cFill3When::YouSacrificeNontokenElemental);
        for x in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            let triggers = self.def_of(x).triggers.iter().enumerate();
            let own: Vec<usize> = triggers.filter(|t| t.1.when == when).map(|t| t.0).collect();
            for n in own {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    source_zcc: Some(self.obj(x).zcc),
                    ..Game::casting(x, p)
                });
            }
        }
        for (x, q, ability) in self.w4cf3.gone.clone() {
            if q == p {
                self.w4cf3_push_trigger(x, p, ability);
            }
        }
        for t in &mut self.triggered[before..] {
            t.amount = number;
        }
    }

    /// The end step begins: the active player's "at the beginning of your next end step".
    pub(super) fn w4cf3_end_step(&mut self) {
        self.w4cf3_new_event();
        let active = self.active;
        let tokens = std::mem::take(&mut self.w4cf3.tokens);
        let (due, later): (Vec<_>, Vec<_>) = tokens.into_iter().partition(|e| e.2 == active);
        self.w4cf3.tokens = later;
        for (token, zcc, p, source) in due {
            let pay = vec![Effect::LaneW4cFill3(W4cFill3Effect::SacrificeUnlessWubrg)];
            self.w4cf3_push_trigger(source, p, Ability::new(vec![], pay));
            if let Some(t) = self.triggered.last_mut() {
                (t.extra, t.amount) = (Some(token), zcc as i32);
            }
        }
    }

    pub(super) fn w4cf3_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cFill3Effect) {
        let p = item.controller;
        match e {
            W4cFill3Effect::AshlingsCopy => {
                let was = self.w4cf3.sacrificed.iter().find(|e| e.0 == item.amount);
                let Some(&(_, _, values)) = was else { return };
                let made = self.w4cf3_token_copies(p, values);
                for &token in &made {
                    let zcc = self.obj(token).zcc;
                    self.until_eot.push(Modifier {
                        obj: token,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords: Keywords::HASTE,
                        dies: None,
                    });
                    self.w4cf3.tokens.push((token, zcc, p, item.source));
                }
                self.last_created = made;
            }
            W4cFill3Effect::MayCastThenGain => {
                let Some(card) = Game::slot_object(item, legal, 0) else {
                    return;
                };
                if self.obj(card).zone != Zone::Graveyard {
                    return;
                }
                let turn = self.turn;
                self.w4cf3.castable.retain(|e| e.turn == turn);
                (self.w4cf3.on, self.w3ce.on) = (true, true);
                self.w4cf3.castable.push(Castable {
                    card,
                    zcc: self.obj(card).zcc,
                    player: p,
                    turn,
                    source: item.source,
                    source_zcc: item.source_zcc.unwrap_or(self.obj(item.source).zcc),
                });
            }
            W4cFill3Effect::SacrificeUnlessWubrg => {
                let Some(token) = item.extra else { return };
                let o = self.obj(token);
                // Another player's permanent can't be sacrificed by `p` (CR 701.21a).
                if o.zone == Zone::Battlefield && o.zcc as i32 == item.amount && o.controller == p {
                    let cost = ManaCost::parse("{W}{U}{B}{R}{G}").expect("WUBRG");
                    self.ask(p, Decision::PayUpkeep { cost, source: token });
                }
            }
            W4cFill3Effect::SacrificeEvoked => {
                let (id, o) = (item.source, self.obj(item.source));
                let there = o.zone == Zone::Battlefield && Some(o.zcc) == item.source_zcc;
                if there && !self.cant_be_sacrificed(id) {
                    let by = o.controller;
                    self.move_to(id, Zone::Graveyard);
                    self.sacrificed(id, by);
                }
            }
        }
    }
}
