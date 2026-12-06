//! Lane EC (engine-wide): the player, not the engine, chooses how a cost is paid where the rules
//! give them the choice. Adam's standing rule: never let the engine choose for the player.
//!
//! - K'rrik, Son of Yawgmoth: "For each {B} in a cost, you may pay 2 life rather than pay that
//!   mana." Each {B} is the player's choice, mana or 2 life (CR 601.2f-h, 602.2b, 107.4f's
//!   wording for the same choice on Phyrexian pips). The {B} are interchangeable, so the choice is
//!   how many: `Decision::LpEcPipsAsLife` (`phyrexian: false`), answered with `Amount(k)`. Asked
//!   as the spell's costs are paid (`finish_cast`, after its targets, CR 601.2h) and before an
//!   activated ability's are (`pay_activation`'s callers); `pay_mana_for` pays the chosen `k`.
//! - Phyrexian mana in activated abilities (CR 107.4f): each pip is its colored mana or 2 life.
//!   The same decision with `phyrexian: true`, asked before K'rrik's (a {B/P} pip paid with mana
//!   is then a {B} K'rrik can pay). Spells keep their existing choice: `Action::Cast` pays the
//!   Phyrexian pips with mana and `Action::CastAlternative` with life.
//! - Demon of Death's Gate: "You may pay 6 life and sacrifice three black creatures rather than pay
//!   this spell's mana cost." The player picks the three with `Decision::PayWithObjects`
//!   (`ObjectsCost::LpEcAltSacrifice`), before the spell is cast; they're sacrificed as its costs
//!   are paid (CR 601.2h).
//!
//! A choice with one legal answer isn't asked (the engine pays the only way it can). The choices
//! are remembered in [`LpEcState`] while the cast or activation resumes, and used up by the payment.

use super::*;

/// Where a cast or activation picks up once `Decision::LpEcPipsAsLife` is answered.
#[derive(Clone, Debug)]
pub(crate) enum PipResume {
    /// The spell's `finish_cast`, with this stack entry.
    Cast(StackItem),
    /// An activated ability's payment.
    Ability(AbilityResume),
}

/// An activation waiting on its pips: what `pay_activation` pays, then what follows it.
#[derive(Clone, Debug)]
pub(crate) struct AbilityResume {
    pub p: PlayerId,
    pub id: ObjId,
    pub n: usize,
    pub victim: Option<ObjId>,
    pub x: u8,
    pub item: StackItem,
    /// A mana ability: it resolves at once.
    pub mana: bool,
    /// Who gets priority once it's on the stack.
    pub then: PlayerId,
    /// Its targets were chosen: ward and crimes are checked as it goes on the stack.
    pub checks: bool,
}

impl AbilityResume {
    pub(crate) fn new(
        p: PlayerId,
        id: ObjId,
        n: usize,
        victim: Option<ObjId>,
        x: u8,
        item: &StackItem,
        mana: bool,
    ) -> AbilityResume {
        AbilityResume {
            p,
            id,
            n,
            victim,
            x,
            item: item.clone(),
            mana,
            then: p,
            checks: false,
        }
    }
}

/// Lane EC's state on [`Game`]: choices made for a payment that hasn't happened yet.
#[derive(Clone, Debug, Default)]
pub(crate) struct LpEcState {
    /// K'rrik: what the mana pays for, and how many of its {B} the player chose to pay with life.
    pub(super) black_life: Option<(PayFor, u8)>,
    /// Phyrexian pips of ability `n` of an object paid with life: (object, n, how many).
    pub(super) phyrexian_life: Option<(ObjId, usize, u8)>,
    /// Demon of Death's Gate: (the spell, the creatures the player picked to sacrifice).
    pub(super) alt_sacrifice: Option<(ObjId, Vec<ObjId>)>,
    /// The cast or activation waiting on `Decision::LpEcPipsAsLife`.
    pub(super) resume: Option<PipResume>,
}

impl Game {
    /// Whether `p` controls a K'rrik whose ability works.
    fn lpec_krrik(&self, p: PlayerId) -> bool {
        self.permanents(p)
            .any(|x| self.def_of(x).mana_ext.black_pips_for_life && !self.lost_abilities(x))
    }

    /// `cost` with `k` of its Phyrexian pips (`phyrexian`, by WUBRG color) taken out, in WUBRG
    /// order. Every Phyrexian activated ability has pips of one color only, so which ones is no
    /// choice.
    pub(super) fn lpec_without_phyrexian(cost: &ManaCost, phyrexian: &[u8; 5], k: u8) -> ManaCost {
        let mut c = *cost;
        let mut left = k;
        for (i, &n) in phyrexian.iter().enumerate() {
            let take = n.min(left).min(c.colored[i]);
            c.colored[i] -= take;
            left -= take;
        }
        c
    }

    /// K'rrik: how many {B} of `cost` (for `spell`, before Food Chain and the like) `p` could pay
    /// with 2 life each, the rest with mana, while `extra` more life is paid for the same costs
    /// (CR 119.4). Empty without K'rrik or a {B}.
    fn lpec_black_options(
        &self,
        p: PlayerId,
        cost: &ManaCost,
        exclude: Option<ObjId>,
        spell: PayFor,
        extra: i32,
    ) -> Vec<u8> {
        let (cost, ..) = self.after_creature_mana(p, cost, spell);
        if cost.colored[2] == 0 || !self.lpec_krrik(p) {
            return Vec::new();
        }
        (0..=cost.colored[2])
            .filter(|&k| {
                let mut c = cost;
                c.colored[2] -= k;
                self.players[p].life >= 2 * k as i32 + extra && self.can_pay_mana(p, &c, exclude, spell)
            })
            .collect()
    }

    /// The {B} of `cost` (after Food Chain and the like) to pay with life for `spell`, if the
    /// player chose a number for it and it still pays; `None` leaves it to `pay_mana_for`'s old
    /// rule (used where there was nothing to choose).
    pub(super) fn lpec_take_black_life(
        &mut self,
        p: PlayerId,
        cost: &ManaCost,
        exclude: Option<ObjId>,
        spell: PayFor,
    ) -> Option<u8> {
        match self.lp_ec.black_life {
            Some((s, _)) if s == spell => {}
            _ => return None,
        }
        let (_, k) = self.lp_ec.black_life.take().expect("chosen");
        let k = k.min(cost.colored[2]);
        let mut c = *cost;
        c.colored[2] -= k;
        (self.players[p].life >= 2 * k as i32 && self.can_pay_mana(p, &c, exclude, spell)).then_some(k)
    }

    /// As a spell's costs are about to be paid (`finish_cast`): asks how many {B} K'rrik pays with
    /// life, when there's more than one way. True if it asked (`finish_cast` resumes once it's
    /// answered).
    pub(super) fn lpec_ask_spell_pips(&mut self, item: &StackItem) -> bool {
        if self.lp_ec.black_life.is_some() {
            return false; // answered: resuming
        }
        let (p, card) = (item.controller, item.source);
        if !self.lpec_krrik(p) {
            return false;
        }
        let mode = CastMode {
            x: item.x,
            alt: item.alt,
            kicked: item.kicked,
            flashback: item.flashback,
            extra: item.extra,
            mode: item.mode,
        };
        let cost = self.spell_cost(p, card, mode, &item.targets);
        let harmonized = item
            .extra
            .filter(|_| item.flashback && (self.def_of(card).harmonize || self.obj(card).harmonize_eot));
        // The life the same costs pay besides: Terror of the Peaks' tax, Phyrexian pips cast for
        // life, an alternative cost's life, "pay X life".
        let def = self.def_of(card);
        let mut extra = self.targeted_life_tax(item);
        if item.alt {
            if let Some(alt) = def.mana_ext.alt_cost_ext {
                extra += alt.life;
            } else if def.alt_cost.is_none() {
                extra += 2 * Game::phyrexian_pips(def) as i32;
            }
        }
        if def.mana_ext.pay_x_life {
            extra += item.x as i32;
        }
        let spell = pay_for_spell(card, item.mode);
        let options = self.lpec_black_options(p, &cost, harmonized, spell, extra);
        if options.len() < 2 {
            return false;
        }
        self.lp_ec.resume = Some(PipResume::Cast(item.clone()));
        self.ask(
            p,
            Decision::LpEcPipsAsLife {
                card,
                phyrexian: false,
                options,
            },
        );
        true
    }

    /// Whether an activation of ability `n` of `id` by `p` may have pips to choose: Phyrexian
    /// ones, or a {B} with K'rrik. (A cheap check before `lpec_ask_activation_pips`.)
    pub(super) fn lpec_may_ask(&self, p: PlayerId, id: ObjId, n: usize) -> bool {
        let a = self.activated_of(id, n);
        a.phyrexian != [0; 5] || (a.mana.colored[2] > 0 && self.lpec_krrik(p))
    }

    /// Before an activated ability's costs are paid: asks how many Phyrexian pips are paid with
    /// life, then how many {B} K'rrik pays with life, each when there's more than one way. True if
    /// it asked (the activation resumes once it's answered).
    pub(super) fn lpec_ask_activation_pips(&mut self, r: AbilityResume) -> bool {
        let (p, id, n) = (r.p, r.id, r.n);
        let a = self.activated_of(id, n).clone();
        let pips: u8 = a.phyrexian.iter().sum();
        let phy_set = matches!(self.lp_ec.phyrexian_life, Some((s, k, _)) if s == id && k == n);
        if pips > 0 && a.mana.x == 0 && !phy_set && self.lp_ec.black_life.is_none() {
            let options: Vec<u8> = (0..=pips)
                .filter(|&k| {
                    let (cost, exclude, source, life) =
                        self.activation_bill(p, id, &a, r.victim, r.x, Some(k));
                    self.players[p].life >= life + a.life
                        && self.can_pay_for(p, &cost, exclude, PayFor::Ability(source))
                })
                .collect();
            match options.len() {
                0 => {}
                1 => self.lp_ec.phyrexian_life = Some((id, n, options[0])), // the only way
                _ => {
                    self.lp_ec.resume = Some(PipResume::Ability(r));
                    self.ask(
                        p,
                        Decision::LpEcPipsAsLife {
                            card: id,
                            phyrexian: true,
                            options,
                        },
                    );
                    return true;
                }
            }
        }
        if self.lp_ec.black_life.is_some() {
            return false; // answered: resuming
        }
        let phy = match self.lp_ec.phyrexian_life {
            Some((s, k, life)) if s == id && k == n => Some(life),
            _ => None,
        };
        let (cost, exclude, source, life) = self.activation_bill(p, id, &a, r.victim, r.x, phy);
        let options = self.lpec_black_options(p, &cost, exclude, PayFor::Ability(source), life + a.life);
        if options.len() < 2 {
            return false;
        }
        self.lp_ec.resume = Some(PipResume::Ability(r));
        self.ask(
            p,
            Decision::LpEcPipsAsLife {
                card: id,
                phyrexian: false,
                options,
            },
        );
        true
    }

    /// `Decision::LpEcPipsAsLife` answered with `Amount(k)`: remembers `k` and resumes the cast or
    /// activation.
    pub(super) fn lpec_pips_answered(&mut self, card: ObjId, phyrexian: bool, k: u8) {
        match self.lp_ec.resume.take().expect("a payment waiting on its pips") {
            PipResume::Cast(item) => {
                self.lp_ec.black_life = Some((pay_for_spell(card, item.mode), k));
                self.finish_cast(item);
            }
            PipResume::Ability(r) => {
                if phyrexian {
                    self.lp_ec.phyrexian_life = Some((r.id, r.n, k));
                } else {
                    let a = self.activated_of(r.id, r.n).clone();
                    let phy = match self.lp_ec.phyrexian_life {
                        Some((s, m, life)) if s == r.id && m == r.n => Some(life),
                        _ => None,
                    };
                    let (_, _, source, _) = self.activation_bill(r.p, r.id, &a, r.victim, r.x, phy);
                    self.lp_ec.black_life = Some((PayFor::Ability(source), k));
                }
                self.lpec_resume_activation(r);
            }
        }
    }

    /// Pays an activation whose pips are chosen and finishes it as its caller would have.
    fn lpec_resume_activation(&mut self, r: AbilityResume) {
        if self.lpec_ask_activation_pips(r.clone()) {
            return; // K'rrik's {B} next
        }
        self.pay_activation(r.p, r.id, r.n, r.victim, r.x);
        if self.pay_failed.is_some() {
            return; // unpayable: `apply` rolls it back
        }
        if r.mana {
            self.resolve_mana_ability(r.p, r.item);
            return;
        }
        if r.checks {
            self.ward_check(&r.item);
            self.crime_check(&r.item);
        }
        self.push_item(r.item);
        self.give_priority(r.then);
    }

    /// The creatures `p` could still pick to sacrifice for `card`'s alternative cost, with `chosen`
    /// picked already.
    pub(super) fn lpec_alt_sacrifice_options(
        &self,
        p: PlayerId,
        card: ObjId,
        chosen: &[ObjId],
    ) -> Vec<ObjId> {
        let Some(alt) = self.def_of(card).mana_ext.alt_cost_ext else {
            return Vec::new();
        };
        let (sac, _) = self.alt_ext_creatures(p, &alt);
        sac.into_iter()
            .filter(|&c| c != card && !chosen.contains(&c))
            .collect()
    }

    /// Whether casting `card` for its alternative cost asks `p` which creatures to sacrifice: it
    /// sacrifices some, and there are more to choose from than it needs (else they all go).
    pub(super) fn lpec_alt_sacrifice_asks(&self, p: PlayerId, card: ObjId) -> bool {
        let def = self.def_of(card);
        match def.mana_ext.alt_cost_ext {
            Some(alt) if alt.sacrifice > 0 && def.alt_cost.is_none() => {
                self.lpec_alt_sacrifice_options(p, card, &[]).len() > alt.sacrifice as usize
            }
            _ => false,
        }
    }

    /// Asks `p` for the first creature to sacrifice for `card`'s alternative cost.
    pub(super) fn lpec_ask_alt_sacrifice(&mut self, p: PlayerId, card: ObjId) {
        let need = self.def_of(card).mana_ext.alt_cost_ext.map_or(0, |a| a.sacrifice);
        self.ask(
            p,
            Decision::PayWithObjects {
                source: card,
                cost: s16::ObjectsCost::LpEcAltSacrifice,
                chosen: Vec::new(),
                need,
            },
        );
    }

    /// The creatures are picked: casts `card` for its alternative cost, sacrificing them as it's
    /// paid.
    pub(super) fn lpec_cast_sacrificing(&mut self, p: PlayerId, card: ObjId, chosen: Vec<ObjId>) {
        self.lp_ec.alt_sacrifice = Some((card, chosen));
        self.cast(
            p,
            card,
            CastMode {
                alt: true,
                ..CastMode::default()
            },
        );
    }

    /// The creatures `card`'s alternative cost sacrifices: the ones `p` picked (still there), else
    /// all there are (there was nothing to choose).
    pub(super) fn lpec_alt_sacrifices(
        &mut self,
        p: PlayerId,
        card: ObjId,
        alt: &crate::card::AltCostExt,
    ) -> Vec<ObjId> {
        let (all, _) = self.alt_ext_creatures(p, alt);
        match self.lp_ec.alt_sacrifice.take() {
            Some((c, chosen)) if c == card => {
                let mut v: Vec<ObjId> = chosen
                    .into_iter()
                    .filter(|&x| {
                        self.obj(x).zone == Zone::Battlefield
                            && self.obj(x).controller == p
                            && !self.cant_be_sacrificed(x)
                    })
                    .collect();
                // One that left as the mana was paid: the rest from the engine's order.
                for x in all {
                    if v.len() >= alt.sacrifice as usize {
                        break;
                    }
                    if !v.contains(&x) {
                        v.push(x);
                    }
                }
                v
            }
            _ => all,
        }
    }
}
