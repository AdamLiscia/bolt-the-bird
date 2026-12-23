//! Cards push 3, core lane F: keyword triggers. Every hook sits behind `W3cFState::on`, set by
//! `Game::w3cf_note_def` when a card definition with one of this lane's pieces ([`W3cFExt`] or a
//! `When::W3cF...` trigger) is added to the game, so a game without one runs exactly as before.
//!
//! - **Squad** (CR 702.157a): "As an additional cost to cast this spell, you may pay [cost] any
//!   number of times" and "When this creature enters, if its squad cost was paid, create a token
//!   that's a copy of it for each time its squad cost was paid." Scripted as
//!   `ManaExt::multikicker` (the payment, `Action::CastX(card, times)`) with [`W3cFExt::squad`] and
//!   a `When::W3cFSquadEnters` trigger. The payment is no kick: `CastMode::kicked` stays false.

use super::*;
use crate::card::W3cFExt;
use crate::effect::W3cFEffect;

#[derive(Clone, Debug, Default)]
pub struct W3cFState {
    /// A card with one of this lane's pieces is in the game.
    pub on: bool,
    /// Squad payments: (the spell's object, its zone-change count as a permanent, times paid).
    pub squad: Vec<(ObjId, u32, u8)>,
}

impl Game {
    pub(super) fn w3cf_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let has = |f: &crate::card::CardDef| {
            f.mana_ext.w3c_f != W3cFExt::default() || f.triggers.iter().any(|t| Game::w3cf_when(t.when))
        };
        self.w3cf.on |= has(d) || d.back.as_deref().is_some_and(has);
    }

    /// Whether `w` is one of this lane's trigger events.
    fn w3cf_when(w: When) -> bool {
        matches!(w, When::W3cFSquadEnters | When::W3cFCreatureTokenYouControlEnters)
    }

    pub(super) fn w3cf_effect(&mut self, item: &StackItem, _legal: &[bool], e: W3cFEffect) {
        let p = item.controller;
        match e {
            W3cFEffect::SquadCopies => {
                let def = self.obj(item.source).def;
                self.last_created.clear();
                let ids = self.w3cf_copies(p, def, item.amount, |_| {});
                self.last_created = ids;
            }
            W3cFEffect::PumpYoursNamed {
                name,
                power,
                toughness,
            } => {
                let all: Vec<ObjId> = self
                    .creatures(p)
                    .filter(|&c| self.def_of(c).name == name)
                    .collect();
                for c in all {
                    self.w3cf_eot(c, power, toughness, Keywords::NONE);
                }
            }
        }
    }

    /// +P/+T and keywords on `c` until end of turn.
    fn w3cf_eot(&mut self, c: ObjId, power: i32, toughness: i32, keywords: Keywords) {
        let zcc = self.obj(c).zcc;
        self.until_eot.push(Modifier {
            obj: c,
            zcc,
            power,
            toughness,
            keywords,
            dies: None,
        });
    }

    /// `p` creates `n` token copies of the card definition `def` (CR 707.2), with the token
    /// replacement effects that apply; `set` adjusts each one just before it enters.
    fn w3cf_copies(&mut self, p: PlayerId, def: usize, n: i32, set: impl Fn(&mut Object)) -> Vec<ObjId> {
        let creature = self.defs[def].types.creature;
        let n = n * self.token_doubling(p) * self.creature_token_tripling(p, creature);
        let mut made = Vec::new();
        for _ in 0..n {
            let id = self.add_card(p, def, Zone::Hand);
            self.obj_mut(id).copy_token = !self.defs[def].token;
            set(self.obj_mut(id));
            self.move_to(id, Zone::Battlefield);
            made.push(id);
        }
        made
    }

    /// Squad: the ways to cast `c`, one per number of times its squad cost can be paid now.
    pub(super) fn w3cf_squad_modes(&self, p: PlayerId, c: ObjId) -> Vec<(Action, CastMode)> {
        let mut v = Vec::new();
        for x in 0..=30 {
            let mode = CastMode {
                x,
                ..CastMode::default()
            };
            if x > 0 && !self.mode_affordable(p, c, mode) {
                break;
            }
            v.push((Action::CastX(c, x), mode));
        }
        v
    }

    /// Whether squad spell `c`, cast in `mode`, costs no mana but its squad payments (CR 118.9d:
    /// additional costs are still paid when a spell is cast without paying its mana cost).
    /// `granted`: one of `Game::spell_cost`'s other permissions to cast it free applies.
    pub(super) fn w3cf_squad_free(&self, p: PlayerId, c: ObjId, mode: CastMode, granted: bool) -> bool {
        if !self.def_of(c).mana_ext.w3c_f.squad || mode.alt || mode.flashback {
            return false;
        }
        let o = self.obj(c);
        let in_hand = o.zone == Zone::Hand || (o.zone == Zone::Stack && o.from_hand);
        o.cast_free
            || granted
            || (in_hand
                && (self.lppa.cast_from_hand_free[p]
                    || self.permanents(p).any(|x| self.def_of(x).free_from_hand)))
    }

    /// Whether `Action::CastAlternative(c)` is the miracle cast of a card with squad (Zephyrim).
    pub(super) fn w3cf_squad_miracle(&self, c: ObjId) -> bool {
        self.w3cf.on
            && self.def_of(c).mana_ext.w3c_f.squad
            && self.def_of(c).lp_ns.miracle.is_some()
            && self.lpns.miracle_casts.contains(&c)
    }

    /// Asks how many times `p` pays `c`'s squad cost as it's cast for its miracle cost.
    pub(super) fn w3cf_ask_squad_miracle(&mut self, p: PlayerId, c: ObjId) {
        let max = self.cast_x_max(p);
        let mode = CastMode {
            alt: true,
            ..CastMode::default()
        };
        self.ask(p, Decision::ChooseCastX { card: c, mode, max });
    }

    /// The squad spell `item` was cast: how many times its squad cost was paid.
    pub(super) fn w3cf_note_squad(&mut self, item: &StackItem) {
        self.w3cf.squad.retain(|e| e.0 != item.source);
        if self.def_of(item.source).mana_ext.w3c_f.squad && item.x > 0 {
            let zcc = self.obj(item.source).zcc + 1;
            self.w3cf.squad.push((item.source, zcc, item.x));
        }
    }

    /// A copy of a squad spell is about to become the token `id` (CR 707.10f): the payments made
    /// for the original were copied with it (CR 707.10).
    pub(super) fn w3cf_squad_copy_enters(&mut self, id: ObjId, item: &StackItem) {
        if self.def_of(id).mana_ext.w3c_f.squad && item.x > 0 {
            let zcc = self.obj(id).zcc + 1;
            self.w3cf.squad.push((id, zcc, item.x));
        }
    }

    /// `id` entered the battlefield (its enters triggers are being gathered).
    pub(super) fn w3cf_entered(&mut self, id: ObjId) {
        let o = self.obj(id);
        let (zcc, c) = (o.zcc, o.controller);
        if let Some(i) = self.w3cf.squad.iter().position(|e| e.0 == id) {
            let (_, z, times) = self.w3cf.squad.remove(i);
            if z == zcc {
                let before = self.triggered.len();
                self.fire_source(id, When::W3cFSquadEnters);
                for t in &mut self.triggered[before..] {
                    t.amount = times as i32;
                }
            }
        }
        if self.is_token(id) && self.types_of(id).creature {
            let before = self.triggered.len();
            self.fire(c, When::W3cFCreatureTokenYouControlEnters, None);
            self.fill_triggering(before, id);
        }
    }
}
