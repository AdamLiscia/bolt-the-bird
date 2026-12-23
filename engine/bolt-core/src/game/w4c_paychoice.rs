//! Push 4, lane paychoice: how each {2/W}-type symbol of a spell is paid.
//!
//! "A monocolored hybrid symbol such as {2/B} can be paid with either one black mana or two mana of
//! any type" (CR 107.4e), and "if a cost that will be paid as the spell is being cast includes hybrid
//! mana symbols, the player announces the nonhybrid equivalent cost they intend to pay" (CR 601.2b).
//! Symbols alike are interchangeable, so the choice is how many of a color's are paid with that
//! color: `Decision::W4PayChoice`, answered with `Amount(k)`, one color after the other. It's asked
//! only where more than one number can be paid; the most colored way, which the engine used to take,
//! is offered first.
//!
//! The choice replaces the symbols before anything else is added to or taken from the cost: {2}
//! paid for a symbol is generic mana that a cost reduction can lower (CR 601.2f), and {B} is one
//! that K'rrik's controller may pay with life.
use super::*;

/// The choices for the spell being cast, until its cost is known.
#[derive(Clone, Debug)]
pub(super) struct W4PayChoice {
    card: ObjId,
    /// By color (WUBRG): how many of its {2/C} symbols are paid with that color, once chosen.
    colored: [Option<u8>; 5],
    /// The cast waiting on `Decision::W4PayChoice`.
    item: Option<StackItem>,
}

impl Game {
    /// `cost`, a mana or alternative cost of `c`, with the {2/C} symbols chosen so far as the mana
    /// that pays them.
    pub(super) fn w4paychoice_cost(&self, c: ObjId, mut cost: ManaCost) -> ManaCost {
        let Some(w) = self.w4paychoice.as_ref().filter(|w| w.card == c) else {
            return cost;
        };
        for (k, chosen) in w.colored.iter().enumerate() {
            if let Some(n) = *chosen {
                let n = n.min(cost.twobrid[k]);
                cost.colored[k] += n;
                cost.generic += 2 * (cost.twobrid[k] - n);
                cost.twobrid[k] = 0;
            }
        }
        cost
    }

    /// As a spell is about to be paid for (`finish_cast`, before K'rrik's and convoke's questions):
    /// asks how its {2/C} symbols are paid, where there's more than one way. True if it asked
    /// (`finish_cast` resumes once it's answered).
    pub(super) fn w4paychoice_asks(&mut self, item: &StackItem) -> bool {
        let card = item.source;
        let symbols = self.def_of(card).cost.twobrid;
        let before = self.w4paychoice.take().filter(|w| w.card == card);
        if symbols == [0; 5] {
            return false;
        }
        let mut colored = before.map_or([None; 5], |w| w.colored);
        for k in (0..5).filter(|&k| symbols[k] > 0) {
            if colored[k].is_some() {
                continue;
            }
            // Cast without paying its mana cost, or for another cost: no symbols to pay.
            let mut priced = |n: u8| {
                colored[k] = Some(n);
                self.w4paychoice_price(item, colored)
            };
            if priced(0) == priced(symbols[k]) {
                continue;
            }
            let options: Vec<u8> = (0..=symbols[k])
                .rev()
                .filter(|&n| {
                    colored[k] = Some(n);
                    self.w4paychoice_payable(item, colored, &symbols)
                })
                .collect();
            colored[k] = None;
            if options.len() > 1 {
                self.w4paychoice = Some(W4PayChoice {
                    card,
                    colored,
                    item: Some(item.clone()),
                });
                let color = k as u8;
                self.ask(item.controller, Decision::W4PayChoice { card, color, options });
                return true;
            }
            let Some(&only) = options.first() else {
                return false; // (the engine pays as it can)
            };
            colored[k] = Some(only);
        }
        self.w4paychoice = Some(W4PayChoice {
            card,
            colored,
            item: None,
        });
        false
    }

    /// What `item` costs, its {2/C} symbols paid as `colored` says.
    fn w4paychoice_price(&mut self, item: &StackItem, colored: [Option<u8>; 5]) -> ManaCost {
        let mode = CastMode {
            x: item.x,
            alt: item.alt,
            kicked: item.kicked,
            flashback: item.flashback,
            extra: item.extra,
            mode: item.mode,
        };
        self.w4paychoice = Some(W4PayChoice {
            card: item.source,
            colored,
            item: None,
        });
        let cost = self.spell_cost(item.controller, item.source, mode, &item.targets);
        self.w4paychoice = None;
        cost
    }

    /// Whether `item`'s controller can pay for it with the symbols as `colored` says, and those not
    /// chosen yet in some way.
    fn w4paychoice_payable(
        &mut self,
        item: &StackItem,
        mut colored: [Option<u8>; 5],
        symbols: &[u8; 5],
    ) -> bool {
        if let Some(k) = (0..5).find(|&k| symbols[k] > 0 && colored[k].is_none()) {
            return (0..=symbols[k]).rev().any(|n| {
                colored[k] = Some(n);
                self.w4paychoice_payable(item, colored, symbols)
            });
        }
        let (p, card) = (item.controller, item.source);
        let cost = self.w4paychoice_price(item, colored);
        // As `finish_cast`: a creature tapped for harmonize or New Blood can't also pay.
        let exclude = item
            .extra
            .filter(|_| item.flashback && (self.def_of(card).harmonize || self.obj(card).harmonize_eot))
            .or_else(|| self.lpjn_tapped_for_cost(card, item.extra));
        self.can_pay_for(p, &cost, exclude, pay_for_spell(card, item.mode))
    }

    /// `Decision::W4PayChoice` answered with `Amount(n)`: `n` symbols of `color` are paid with it.
    pub(super) fn w4paychoice_answered(&mut self, color: u8, n: u8) {
        let w = self.w4paychoice.as_mut().expect("a cast waiting on its symbols");
        w.colored[color as usize] = Some(n);
        let item = w.item.take().expect("the cast");
        self.finish_cast(item);
    }
}
