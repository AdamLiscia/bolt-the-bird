//! Push 4, lane bugs72: how much mana was spent on a spell, for its {2/W}-type symbols and with assist.
//!
//! "A monocolored hybrid symbol such as {2/B} can be paid with either one black mana or two mana of
//! any type" (CR 107.4e). Its mana value is 2 however it's paid (CR 202.3f), so the mana spent on the
//! spell is its cost's mana value less one for each of them that one mana (or one creature
//! convoking) paid. Every other symbol is as much mana as its mana value, so nothing is counted for
//! a cost without them.
//!
//! Assist: "the player you chose may pay for any amount of the generic mana in the spell's total
//! cost" (CR 702.132a). That mana was spent to cast the spell too, but the helper spent it: it counts
//! for what the helper expends ("the amount of mana that player spent this turn to cast spells", CR
//! 700.14) and not for what its caster does, nor for increment ("the amount of mana you spent").
use super::*;

/// What another player paid for a spell with assist, kept until the card is cast again.
#[derive(Clone, Debug)]
pub(super) struct W4Bugs72Help {
    spell: ObjId,
    helper: PlayerId,
    mana: u32,
    /// The sources that paid (`Game::paid_now`), what they made (`Game::spent_mana_now`), how much
    /// of it was snow mana and only colorless mana, and whether a Treasure made any of it.
    paid: Vec<ManaSource>,
    made: SpentMana,
    snow: u32,
    colorless: u32,
    treasure: bool,
}

impl Game {
    /// Assist: `q` pays `cost`, generic mana of `spell`'s total cost.
    pub(super) fn w4bugs72_help_pay(&mut self, q: PlayerId, spell: ObjId, cost: &ManaCost) {
        self.paid_now.clear();
        self.spent_mana_now = (Vec::new(), 0);
        (self.snow_paid, self.colorless_paid) = (0, 0);
        let treasures: Vec<ObjId> = self
            .permanents(q)
            .filter(|&x| self.has_subtype(x, "Treasure") && !self.obj(x).tapped)
            .collect();
        self.pay_mana(q, cost, None);
        let used = |&x: &ObjId| self.obj(x).tapped || self.obj(x).zone != Zone::Battlefield;
        let treasure = treasures.iter().any(used);
        self.w4bugs72_help.retain(|h| h.spell != spell);
        let help = W4Bugs72Help {
            spell,
            helper: q,
            mana: cost.mana_value(),
            paid: std::mem::take(&mut self.paid_now),
            made: std::mem::take(&mut self.spent_mana_now),
            snow: std::mem::take(&mut self.snow_paid),
            colorless: std::mem::take(&mut self.colorless_paid),
            treasure,
        };
        self.w4bugs72_help.push(help);
    }

    /// `card` is being paid for: the helper's mana is some of what's spent on it. Without help, what
    /// was paid for an earlier cast of it is forgotten.
    pub(super) fn w4bugs72_add_help(&mut self, card: ObjId) {
        if self.w4bugs72_help.is_empty() {
            return;
        }
        if self.lppb_assist_credit(card) == 0 {
            return self.w4bugs72_help.retain(|h| h.spell != card);
        }
        let Some(h) = self.w4bugs72_help.iter().find(|h| h.spell == card).cloned() else {
            return;
        };
        self.paid_now.extend(h.paid);
        self.spent_mana_now.0.extend(h.made.0);
        self.spent_mana_now.1 |= h.made.1;
        self.snow_paid += h.snow;
        self.colorless_paid += h.colorless;
        if h.treasure {
            self.treasure_spent.push(card);
        }
    }

    /// How much of the mana spent to cast `card` a helper paid.
    pub(super) fn w4bugs72_helped(&self, card: ObjId) -> u32 {
        let help = self.w4bugs72_help.iter().find(|h| h.spell == card);
        help.map_or(0, |h| h.mana)
    }

    /// The mana `p` spent to cast `spell`, whose caster `p` is ("the amount of mana you spent").
    pub(super) fn w4bugs72_spent_by(&self, p: PlayerId, spell: ObjId) -> u32 {
        let help = self
            .w4bugs72_help
            .iter()
            .find(|h| h.spell == spell && h.helper != p);
        self.obj(spell)
            .mana_spent
            .saturating_sub(help.map_or(0, |h| h.mana))
    }

    /// Expend, for the player who helped to pay for `card` (CR 700.14).
    pub(super) fn w4bugs72_helper_expends(&mut self, card: ObjId) {
        let Some(h) = self.w4bugs72_help.iter().find(|h| h.spell == card) else {
            return;
        };
        let (q, mana, turn) = (h.helper, h.mana, self.turn);
        let (t, before) = self.mana_spent_on_spells[q];
        let before = if t == turn { before } else { 0 };
        self.mana_spent_on_spells[q] = (turn, before + mana);
        for k in [4u8, 6, 8] {
            if before < u32::from(k) && before + mana >= u32::from(k) {
                self.fire(q, When::Expend(k), None);
            }
        }
    }

    /// Mana that only some spells take (Food Chain, Somberwald Sage, restricted mana) paid `cost`
    /// down to `left`: it pays a {2/W} with one mana, never half of one.
    pub(super) fn w4bugs72_pool_paid(&mut self, cost: &ManaCost, left: &ManaCost) {
        let symbols = |k: &ManaCost| k.twobrid.iter().map(|&n| u32::from(n)).sum::<u32>();
        self.w4bugs72_saved_now += symbols(cost).saturating_sub(symbols(left));
    }

    /// `units` mana (and creatures convoking, artifacts improvising) paid all of `cost`.
    pub(super) fn w4bugs72_paid(&mut self, cost: &ManaCost, units: usize) {
        self.w4bugs72_convoked(cost, &ManaCost::default(), units);
    }

    /// `units` creatures picked to convoke paid `cost` down to `left`: each a {1}, a colored mana, a
    /// {2/W} of its color, or half of one (CR 702.51a).
    pub(super) fn w4bugs72_convoked(&mut self, cost: &ManaCost, left: &ManaCost, units: usize) {
        let paid = cost.mana_value().saturating_sub(left.mana_value());
        self.w4bugs72_saved_now += paid.saturating_sub(units as u32);
    }
}
