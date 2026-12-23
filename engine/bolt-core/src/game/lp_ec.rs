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
//!   are paid (CR 601.2h). The same for the other extended alternative costs: Sephara's four
//!   fliers to tap (`LpEcAltTap`, only picks that leave its {W} payable) and the Islands Gush,
//!   Thwart and Ensnare return (`LpEcAltReturn`).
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

/// The parts of an alternative cost picked so far: (part, the objects picked for it).
pub(crate) type AltPicks = Vec<(u8, Vec<ObjId>)>;

/// Lane EC's state on [`Game`]: choices made for a payment that hasn't happened yet.
#[derive(Clone, Debug, Default)]
pub(crate) struct LpEcState {
    /// K'rrik: what the mana pays for, and how many of its {B} the player chose to pay with life.
    pub(super) black_life: Option<(PayFor, u8)>,
    /// Phyrexian pips of ability `n` of an object paid with life: (object, n, how many).
    pub(super) phyrexian_life: Option<(ObjId, usize, u8)>,
    /// An extended alternative cost's objects the player picked: (the spell, (part, objects)) with
    /// part 0 sacrifices (Demon of Death's Gate), 1 taps (Sephara), 2 returns (Gush, Thwart,
    /// Ensnare).
    pub(super) alt_chosen: Option<(ObjId, AltPicks)>,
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
        if a.w3c_m_power_up {
            return true; // its price may need a pick (game/w3c_m.rs)
        }
        a.phyrexian != [0; 5] || (a.mana.colored[2] > 0 && self.lpec_krrik(p))
    }

    /// Before an activated ability's costs are paid: asks how many Phyrexian pips are paid with
    /// life, then how many {B} K'rrik pays with life, each when there's more than one way. True if
    /// it asked (the activation resumes once it's answered).
    pub(super) fn lpec_ask_activation_pips(&mut self, r: AbilityResume) -> bool {
        if self.w3cm_ask_price(&r) {
            return true; // a power-up ability's price (game/w3c_m.rs)
        }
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

    /// The objects `card`'s alternative cost could use for `kind` (0: sacrifice, 1: tap, 2: return
    /// to hand), in the engine's old order (sacrifices: tokens, then the lowest mana value; taps:
    /// creatures that can't make mana first; returns: tapped ones first).
    fn lpec_alt_all(&self, p: PlayerId, card: ObjId, alt: &crate::card::AltCostExt, kind: u8) -> Vec<ObjId> {
        let mut v = match kind {
            0 => self.alt_ext_creatures(p, alt).0,
            1 => {
                let (_, mut tap) = self.alt_ext_creatures(p, alt);
                let sources: Vec<ObjId> = self.untapped_sources(p).into_iter().map(|s| s.0).collect();
                tap.sort_by_key(|x| sources.contains(x));
                tap
            }
            _ => match alt.return_subtype {
                Some(sub) => {
                    let mut v: Vec<ObjId> =
                        self.permanents(p).filter(|&x| self.has_subtype(x, sub)).collect();
                    v.sort_by_key(|&x| !self.obj(x).tapped);
                    v
                }
                None => Vec::new(),
            },
        };
        v.retain(|&x| x != card);
        v
    }

    /// How many objects `kind` of an alternative cost uses.
    fn lpec_alt_need(alt: &crate::card::AltCostExt, kind: u8) -> u8 {
        [alt.sacrifice, alt.tap, alt.return_lands][kind as usize]
    }

    /// `card`'s extended alternative cost, when `Action::CastAlternative` pays it.
    fn lpec_alt_of(&self, card: ObjId) -> Option<crate::card::AltCostExt> {
        let d = self.def_of(card);
        d.mana_ext.alt_cost_ext.filter(|_| d.alt_cost.is_none())
    }

    /// The objects `p` could still pick for `kind` of `card`'s alternative cost, with `chosen`
    /// picked already. Taps: only picks that leave the spell's mana payable (Sephara's {W}), with the
    /// rest of the taps made from creatures that can't make mana first.
    pub(super) fn lpec_alt_options(
        &self,
        p: PlayerId,
        card: ObjId,
        kind: u8,
        chosen: &[ObjId],
    ) -> Vec<ObjId> {
        let Some(alt) = self.lpec_alt_of(card) else {
            return Vec::new();
        };
        let all = self.lpec_alt_all(p, card, &alt, kind);
        let rest: Vec<ObjId> = all.iter().copied().filter(|x| !chosen.contains(x)).collect();
        if kind != 1 {
            return rest;
        }
        let need = alt.tap as usize;
        let mode = CastMode {
            alt: true,
            ..CastMode::default()
        };
        rest.iter()
            .copied()
            .filter(|&c| {
                let mut tapped: Vec<ObjId> = chosen.to_vec();
                tapped.push(c);
                for &x in &rest {
                    if tapped.len() >= need {
                        break;
                    }
                    if !tapped.contains(&x) {
                        tapped.push(x);
                    }
                }
                let mut g = self.clone();
                for t in tapped {
                    g.obj_mut(t).tapped = true;
                }
                g.mode_affordable_now(p, card, mode)
            })
            .collect()
    }

    /// The next part of `card`'s alternative cost `p` picks objects for (0: sacrifice, 1: tap, 2:
    /// return), with the parts in `picked` done: one with more to choose from than it uses.
    fn lpec_alt_next(&self, p: PlayerId, card: ObjId, picked: &[(u8, Vec<ObjId>)]) -> Option<u8> {
        let alt = self.lpec_alt_of(card)?;
        (0..3u8).find(|&kind| {
            let need = Game::lpec_alt_need(&alt, kind) as usize;
            need > 0
                && !picked.iter().any(|e| e.0 == kind)
                && self.lpec_alt_options(p, card, kind, &[]).len() > need
        })
    }

    /// Whether casting `card` for its alternative cost asks `p` which objects it uses: some part
    /// (sacrifices, taps, returns) has more to choose from than it uses (else they all go).
    pub(super) fn lpec_alt_asks(&self, p: PlayerId, card: ObjId) -> bool {
        self.lpec_alt_next(p, card, &[]).is_some()
    }

    /// `Action::CastAlternative` for a card whose alternative cost has objects to pick: starts
    /// picking them.
    pub(super) fn lpec_alt_begin(&mut self, p: PlayerId, card: ObjId) {
        self.lp_ec.alt_chosen = Some((card, Vec::new()));
        self.lpec_alt_continue(p, card);
    }

    /// Asks for the next part of the alternative cost, or casts the spell once all are picked.
    fn lpec_alt_continue(&mut self, p: PlayerId, card: ObjId) {
        let picked = match &self.lp_ec.alt_chosen {
            Some((c, v)) if *c == card => v.clone(),
            _ => Vec::new(),
        };
        let Some(kind) = self.lpec_alt_next(p, card, &picked) else {
            self.cast(
                p,
                card,
                CastMode {
                    alt: true,
                    ..CastMode::default()
                },
            );
            return;
        };
        let alt = self.lpec_alt_of(card).expect("an alternative cost");
        let cost = match kind {
            0 => s16::ObjectsCost::LpEcAltSacrifice,
            1 => s16::ObjectsCost::LpEcAltTap,
            _ => s16::ObjectsCost::LpEcAltReturn,
        };
        self.ask(
            p,
            Decision::PayWithObjects {
                source: card,
                cost,
                chosen: Vec::new(),
                need: Game::lpec_alt_need(&alt, kind),
            },
        );
    }

    /// `Decision::PayWithObjects` for part `kind` of `card`'s alternative cost is complete.
    pub(super) fn lpec_alt_picked(&mut self, p: PlayerId, card: ObjId, kind: u8, chosen: Vec<ObjId>) {
        match &mut self.lp_ec.alt_chosen {
            Some((c, v)) if *c == card => v.push((kind, chosen)),
            _ => self.lp_ec.alt_chosen = Some((card, vec![(kind, chosen)])),
        }
        self.lpec_alt_continue(p, card);
    }

    /// The objects part `kind` of `card`'s alternative cost uses as it's paid: the ones `p` picked
    /// (still usable), topped up from `default` (the engine's, used whole when nothing was asked).
    pub(super) fn lpec_alt_list(
        &self,
        p: PlayerId,
        card: ObjId,
        kind: u8,
        default: Vec<ObjId>,
    ) -> Vec<ObjId> {
        let Some((_, picked)) = self.lp_ec.alt_chosen.as_ref().filter(|e| e.0 == card) else {
            return default;
        };
        let Some((_, chosen)) = picked.iter().find(|e| e.0 == kind) else {
            return default;
        };
        let need = self
            .lpec_alt_of(card)
            .map_or(0, |a| Game::lpec_alt_need(&a, kind)) as usize;
        let ok = |x: ObjId| {
            let o = self.obj(x);
            o.zone == Zone::Battlefield
                && o.controller == p
                && match kind {
                    0 => !self.cant_be_sacrificed(x),
                    1 => !o.tapped,
                    _ => true,
                }
        };
        let mut v: Vec<ObjId> = chosen.iter().copied().filter(|&x| ok(x)).collect();
        // One that left or changed as the mana was paid: the rest in the engine's order.
        for x in default {
            if v.len() >= need {
                break;
            }
            if !v.contains(&x) {
                v.push(x);
            }
        }
        v
    }
}

impl Game {
    /// Push 3 core, lane M: goes on with a power-up activation whose price is picked (game/w3c_m.rs).
    pub(super) fn w3cm_resume_activation(&mut self, r: AbilityResume) {
        self.lpec_resume_activation(r);
        self.lpf.equip_target = None; // as after a payment that isn't paused
    }
}
