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
            (RestrictedManaUse::W4cTrekYourCommander(p), PayFor::Spell(c) | PayFor::OmenSpell(c)) => {
                self.w4c_trek_own_commander(p, c)
            }
            (
                RestrictedManaUse::W4cTrekCreatureSpell | RestrictedManaUse::W4cTrekCreatureSpellOrAbility,
                PayFor::Spell(c),
            ) => self.def_of(c).types.creature,
            (RestrictedManaUse::W4cTrekCreatureSpellOrAbility, PayFor::Ability(s)) => {
                self.types_of(s).creature
            }
            (RestrictedManaUse::W4cTrekSpellOfManaValue(mv), PayFor::Spell(c)) => {
                self.w4c_trek_spell_mana_value(c) >= mv
            }
            (RestrictedManaUse::W4cTrekAbility, PayFor::Ability(_)) => true,
            (RestrictedManaUse::W4cTrekColoredSpell, PayFor::Spell(c)) => {
                self.colors_of(c).iter().any(|&b| b) && self.def_of(c).cost.x == 0
            }
            (RestrictedManaUse::W4cTrekSpell, PayFor::Spell(_) | PayFor::OmenSpell(_)) => true,
            (RestrictedManaUse::CreatureMvFourOrX, PayFor::Spell(c)) => {
                let d = self.def_of(c);
                d.types.creature && (d.cost.mana_value() >= 4 || d.cost.x > 0)
            }
            (RestrictedManaUse::W4cForetell, spell) => self.w4c_oneoff2_foretell_mana_ok(spell),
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
            take(&mut cost.colorless, mask == [false; 5]); // colorless mana (game/w4c_trek.rs)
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
