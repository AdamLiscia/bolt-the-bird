//! Lane TAX: attack and block taxes beyond `CardDef::attack_tax` (Ghostly Prison, Propaganda,
//! Sphere of Safety), read from [`crate::card::LpTaxExt`]. Each hook below adds nothing for a game
//! without these cards, so every other card's behaviour is unchanged.
//!
//! - Norn's Annex: "Creatures can't attack you or planeswalkers you control unless their
//!   controller pays {W/P} for each of those creatures." Each {W/P} is paid with {W} or 2 life,
//!   the attacking player's choice (CR 107.4f, 601.2f): `Decision::LpTaxPhyrexianPip`, asked
//!   whenever both are possible.
//! - Archangel of Tithes: the attack tax while it's untapped (`Game::lptax_attack_generic`, added
//!   into `Game::attack_tax`) and the block tax while it's attacking (`Game::lptax_block_tax`).
//!
//! The engine declares attackers one at a time; each attacker's share of the tax is locked in and
//! paid as it's declared (CR 508.1g-h), and a creature whose share can't be paid can't be declared
//! (CR 508.1d). Blockers are paid for together when the declaration is finished (CR 509.1c-d): a
//! block is offered only while the tax for all the blockers so far plus it stays payable, and the
//! declaration is legal only if the total is. A requirement ("attacks each combat if able",
//! "must be blocked if able") never obliges a player to pay a tax (CR 508.1d, 509.1c).

use super::*;

impl Game {
    /// Archangel of Tithes: {N} per attacker for each untapped one `defender` controls (it taxes
    /// attacks on them and on their planeswalkers alike). Part of `Game::attack_tax`.
    pub(super) fn lptax_attack_generic(&self, defender: PlayerId) -> u32 {
        self.permanents(defender)
            .filter(|&x| self.def_of(x).lp_tax.attack_tax_while_untapped > 0)
            .filter(|&x| !self.lost_abilities(x) && !self.obj(x).tapped)
            .map(|x| self.def_of(x).lp_tax.attack_tax_while_untapped as u32)
            .sum()
    }

    /// Norn's Annex: the {W/P} pips `p` pays for each creature attacking `p`'s opponent (or, with
    /// `at_planeswalker`, one of their planeswalkers). None for an attack on a battle.
    pub(super) fn lptax_attack_pips(&self, p: PlayerId, _at_planeswalker: bool) -> u8 {
        if self.attacking_battle {
            return 0; // attacking a battle isn't attacking a player or planeswalker
        }
        self.permanents(self.defender_of(p))
            .filter(|&x| self.def_of(x).lp_tax.attack_tax_phyrexian_white > 0)
            .filter(|&x| !self.lost_abilities(x))
            .map(|x| self.def_of(x).lp_tax.attack_tax_phyrexian_white as u32)
            .sum::<u32>()
            .min(u8::MAX as u32) as u8
    }

    /// Whether `p` can pay `n` life (CR 119.4: no more than their life total; CR 119.8: none while
    /// their life total can't change).
    fn lptax_can_pay_life(&self, p: PlayerId, n: i32) -> bool {
        n == 0 || (!self.life_locked(p) && self.players[p].life >= n)
    }

    /// The mana part of an attack tax: `generic` plus `white` {W}.
    fn lptax_mana(generic: u8, white: u8) -> ManaCost {
        let mut cost = ManaCost {
            generic,
            ..ManaCost::default()
        };
        cost.colored[0] = white;
        cost
    }

    /// Whether `p` can pay an attack tax of `generic` plus Phyrexian pips: `mana` already chosen
    /// to be paid with {W}, `life` with 2 life each, and `free` still to choose either way.
    pub(super) fn lptax_pips_payable(&self, p: PlayerId, generic: u8, mana: u8, life: u8, free: u8) -> bool {
        (0..=free).any(|s| {
            let cost = Game::lptax_mana(generic, mana + s);
            let mana_ok = cost == ManaCost::default() || self.can_pay(p, &cost, None);
            mana_ok && self.lptax_can_pay_life(p, 2 * (life + free - s) as i32)
        })
    }

    /// The next of `left` {W/P} pips of `attacker`'s tax (`pips` in all, `life` of them paid with
    /// life so far). The active player chooses {W} or 2 life for each when both leave the whole
    /// tax payable (`Decision::LpTaxPhyrexianPip`); when only one does, there's no choice. With
    /// none left, the tax is paid and `attacker` declared (CR 508.1g-h).
    pub(super) fn lptax_next_pip(&mut self, attacker: ObjId, generic: u8, pips: u8, left: u8, life: u8) {
        let p = self.active;
        if left == 0 {
            let cost = Game::lptax_mana(generic, pips - life);
            if cost != ManaCost::default() {
                self.pay_mana(p, &cost, None);
            }
            if life > 0 {
                self.lose_life(p, 2 * life as i32);
            }
            // Back from `Decision::LpTaxPhyrexianPip`, if one was asked.
            self.pending = Pending::DeclareAttackers(p);
            self.declare_attacker(attacker);
            return;
        }
        let mana = pips - left - life;
        let by_life = self.lptax_pips_payable(p, generic, mana, life + 1, left - 1);
        let by_mana = self.lptax_pips_payable(p, generic, mana + 1, life, left - 1);
        match (by_life, by_mana) {
            (true, true) => self.ask(
                p,
                Decision::LpTaxPhyrexianPip {
                    attacker,
                    generic,
                    pips,
                    left,
                    life,
                },
            ),
            (true, false) => self.lptax_next_pip(attacker, generic, pips, left - 1, life + 1),
            _ => self.lptax_next_pip(attacker, generic, pips, left - 1, life),
        }
    }

    /// Whether `p` could attack without paying any tax: on a battle, on the player, or on a
    /// planeswalker. A requirement to attack applies only then (CR 508.1d).
    pub(super) fn lptax_attack_free(&self, p: PlayerId, walkers: &[ObjId], battles: &[ObjId]) -> bool {
        let free =
            |pw: bool| self.attack_tax(self.defender_of(p), pw) == 0 && self.lptax_attack_pips(p, pw) == 0;
        !battles.is_empty() || free(false) || (!walkers.is_empty() && free(true))
    }

    /// Archangel of Tithes: {N} per blocking creature for each attacking one (CR 509.1c-d).
    pub(super) fn lptax_block_tax(&self, combat: &Combat) -> u32 {
        combat
            .attackers
            .iter()
            .copied()
            .filter(|&a| self.def_of(a).lp_tax.block_tax_while_attacking > 0)
            .filter(|&a| self.obj(a).zone == Zone::Battlefield && !self.lost_abilities(a))
            .map(|a| self.def_of(a).lp_tax.block_tax_while_attacking as u32)
            .chain(self.w4c_attack2.on.then(|| self.w4c_attack2_block_tax())) // War Cadence
            .sum()
    }

    /// The block tax for the distinct blockers in `blocks` plus `extra` more (0 with no block tax).
    /// More than two players (multi_combat): only `payer`'s own blockers count, since each
    /// defending player pays for the creatures they control (CR 509.1d) and the earlier
    /// defenders' blocks stand, already paid for. Two players and combat-lite: every blocker.
    fn lptax_block_total(
        &self,
        combat: &Combat,
        blocks: &[(ObjId, ObjId)],
        extra: u32,
        payer: PlayerId,
    ) -> u32 {
        let tax = self.lptax_block_tax(combat);
        if tax == 0 {
            return 0;
        }
        let per_player = self.multi_combat_now();
        let mut blockers: Vec<ObjId> = blocks
            .iter()
            .map(|b| b.0)
            .filter(|&b| !per_player || self.obj(b).controller == payer)
            .collect();
        blockers.sort_unstable();
        blockers.dedup();
        tax * (blockers.len() as u32 + extra)
    }

    /// The block tax as a cost of generic mana.
    fn lptax_generic(total: u32) -> ManaCost {
        ManaCost {
            generic: total as u8,
            ..ManaCost::default()
        }
    }

    /// Whether the defending player can pay the block tax for `blocks` plus `extra` more blockers
    /// (always, with no block tax).
    pub(super) fn lptax_blocks_payable(
        &self,
        combat: &Combat,
        blocks: &[(ObjId, ObjId)],
        extra: u32,
    ) -> bool {
        let payer = self.lptax_block_payer();
        let total = self.lptax_block_total(combat, blocks, extra, payer);
        total == 0 || (total <= u8::MAX as u32 && self.can_pay(payer, &Game::lptax_generic(total), None))
    }

    /// Who pays the block tax being checked: the defending player now declaring blockers under
    /// multi_combat (lane MA; CR 509.1d, each pays for their own), else `Game::defender`.
    fn lptax_block_payer(&self) -> PlayerId {
        match self.pending {
            Pending::DeclareBlockers(p) if self.multi_combat_now() => self.block_side(p),
            _ => self.defender(),
        }
    }

    /// CR 509.1d: the defending player `p` pays the block tax for the declared blockers.
    pub(super) fn lptax_pay_block_tax(&mut self, p: PlayerId) {
        let Some(combat) = self.combat.as_ref() else {
            return;
        };
        let total = self.lptax_block_total(combat, &combat.blocks, 0, p);
        if total > 0 {
            self.pay_mana(p, &Game::lptax_generic(total), None);
        }
    }
}
