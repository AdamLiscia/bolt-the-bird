//! Restricted mana kept apart from the mana pool: "Add N mana in any combination of colors. Spend
//! this mana only to cast Dragon spells" and its kin (pool-grow: Crucible of the Spirit Dragon,
//! Desolation of Smaug, Rivaz of the Claw, Helga). Added by `Effect::AddRestrictedMana` (or
//! `Game::add_restricted_mana`), spent by `pay_mana_for` and counted by `can_pay_for` after Food
//! Chain's and Klauth's mana, only for what its `RestrictedManaUse` allows. Like any mana it
//! empties at the end of each step (CR 106.4). With none added, every hook is one `is_empty`.

use super::*;
use crate::effect::RestrictedManaUse;

/// The restricted mana not yet spent.
#[derive(Clone, Debug, Default)]
pub struct RestrictedManaState {
    /// (player, what it may pay for, the colors each mana may be, amount, turn, step added).
    pub pool: Vec<(PlayerId, RestrictedManaUse, [bool; 5], u32, u32, Step)>,
}

impl Game {
    /// `n` mana for `p`, each of any one color in `mask`, spendable only as `use_` allows.
    pub(super) fn add_restricted_mana(
        &mut self,
        p: PlayerId,
        use_: RestrictedManaUse,
        mask: [bool; 5],
        n: u32,
    ) {
        if n == 0 {
            return;
        }
        let (turn, step) = (self.turn, self.step);
        self.rmana.pool.retain(|e| e.4 == turn && e.5 == step); // CR 106.4: the rest emptied
        self.rmana.pool.push((p, use_, mask, n, turn, step));
    }

    /// Whether `c`, about to be cast in `mode`, has to be priced as the Aura spell it will be
    /// (bestow), because there is mana only for noncreature spells.
    pub(super) fn w4cw1_price_bestowed(&self, c: ObjId, mode: CastMode) -> bool {
        mode.alt
            && self.def_of(c).mana_ext.bestow
            && !self.obj(c).bestowed
            && self
                .rmana
                .pool
                .iter()
                .any(|e| e.1 == RestrictedManaUse::W4cWant1NoncreatureSpell)
    }

    /// Whether `use_` mana may pay for `spell`.
    fn restricted_mana_ok(&self, use_: RestrictedManaUse, spell: PayFor) -> bool {
        match (use_, spell) {
            (RestrictedManaUse::DragonSpell | RestrictedManaUse::DragonSpellOrAbility, PayFor::Spell(c)) => {
                self.has_subtype(c, "Dragon")
            }
            (RestrictedManaUse::DragonCreatureSpell, PayFor::Spell(c)) => {
                self.def_of(c).types.creature && self.has_subtype(c, "Dragon")
            }
            (RestrictedManaUse::DragonSpellOrAbility, PayFor::Ability(s)) => self.has_subtype(s, "Dragon"),
            (RestrictedManaUse::G13BlackCreatureSpell, PayFor::Spell(c)) => self.def_of(c).types.creature,
            // An Omen or Adventure half is an instant or sorcery spell.
            (RestrictedManaUse::W4cWant1NoncreatureSpell, PayFor::OmenSpell(_)) => true,
            // A card cast bestowed is an Aura spell (CR 702.103b).
            (RestrictedManaUse::W4cWant1NoncreatureSpell, PayFor::Spell(c)) => {
                !self.def_of(c).types.creature || self.obj(c).bestowed
            }
            (RestrictedManaUse::CreatureMvFourOrX, PayFor::Spell(c)) => {
                let d = self.def_of(c);
                d.types.creature && (d.cost.mana_value() >= 4 || d.cost.x > 0)
            }
            _ => false,
        }
    }

    /// Applies `p`'s restricted mana that may pay for `spell` to `cost` (colored pips its colors
    /// allow, hybrid and {2/C} pips, then generic). Returns how much of each pool entry was used.
    pub(super) fn apply_restricted_mana(&self, p: PlayerId, cost: &mut ManaCost, spell: PayFor) -> Vec<u32> {
        let (turn, step) = (self.turn, self.step);
        let mut used = vec![0; self.rmana.pool.len()];
        for (i, e) in self.rmana.pool.iter().enumerate() {
            if e.0 != p || e.4 != turn || e.5 != step || !self.restricted_mana_ok(e.1, spell) {
                continue;
            }
            let (mask, mut left) = (e.2, e.3);
            let mut take = |pips: &mut u8, ok: bool| {
                if ok {
                    let n = (*pips as u32).min(left);
                    *pips -= n as u8;
                    left -= n;
                }
            };
            for (k, pips) in cost.colored.iter_mut().enumerate() {
                take(pips, mask[k]);
            }
            for (j, &(a, b)) in crate::mana::PAIRS.iter().enumerate() {
                take(&mut cost.hybrid[j], mask[a] || mask[b]);
            }
            for (k, pips) in cost.twobrid.iter_mut().enumerate() {
                take(pips, mask[k]);
            }
            take(&mut cost.generic, true);
            used[i] = e.3 - left;
        }
        used
    }

    /// Spends what `apply_restricted_mana` used.
    pub(super) fn spend_restricted_mana(&mut self, used: &[u32]) {
        for (e, &n) in self.rmana.pool.iter_mut().zip(used) {
            e.3 -= n;
        }
    }
}
