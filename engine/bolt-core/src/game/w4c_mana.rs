//! Core lane W4 mana: mana that can only be spent on certain things ("Spend this mana only to cast
//! legendary spells"), mana with a rider ("When you spend this mana to cast ..."), and lands and
//! permanents that make more when tapped (Overgrowth, Mana Reflection).
//!
//! Such mana lies in its own pool, [`W4cManaState::pool`], one [`W4cManaUnit`] each. Every payment goes
//! through `can_pay_for` and `pay_mana_for_inner`; both first take this lane's mana off the cost
//! with the same plan ([`Game::w4cmana_plan`]), so what's offered is what can be paid:
//! - mana whose restriction or rider fits what's being paid for goes first (it's good for nothing
//!   else), colored pips before generic;
//! - mana whose rider doesn't fit is spent only when the ordinary floating mana can't pay, and
//!   before anything is tapped;
//! - mana that may not pay for this is left alone and never counted.
//!
//! Every hook in game.rs sits behind [`W4cManaState::on`], `doubles` or `auras`, which only this
//! lane's card definitions set.

use std::cell::Cell;

use super::*;
use crate::effect::{W4cManaCount, W4cManaEffect, W4cManaRider, W4cManaUse};
use crate::mana::PAIRS;

/// One floating mana with a restriction or a rider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct W4cManaUnit {
    pub player: PlayerId,
    pub mana: ManaSource,
    /// What it may pay for (`None`: anything).
    pub use_: Option<W4cManaUse>,
    /// What happens when it's spent on the right spell.
    pub rider: Option<W4cManaRider>,
    /// The permanent that made it (its triggered ability is the rider's).
    pub source: ObjId,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cManaState {
    /// Some object has been a card of this lane's; with it false every hook is inert.
    pub on: bool,
    /// Some object has been a Mana Reflection.
    pub doubles: bool,
    /// Some object has been an Aura of the Overgrowth kind.
    pub auras: bool,
    /// Floating mana with a restriction or rider. It empties with the mana pools.
    pub pool: Vec<W4cManaUnit>,
    /// Rider mana spent on a spell being cast: (rider, source, activator, spell), one per mana (CR
    /// 106.6a), until the spell is cast.
    pub spent: Vec<(W4cManaRider, ObjId, PlayerId, ObjId)>,
    /// The pools as a {T} mana ability began to resolve, for what it adds to be doubled.
    watch: Option<Watch>,
    /// Victory Chimes' question has been asked.
    asked: bool,
    /// Neheb: the hand (card, zcc) before "you may discard any number of cards".
    hand: Vec<(ObjId, u32)>,
}

/// Mana kept as numbers beside the pools, each with the turn and step it was added.
#[derive(Clone, Debug, PartialEq)]
struct SidePools {
    creature: (u32, u32, Step),
    creature_color: ([u32; 5], u32, Step),
    creature_ability: ([u32; 5], u32, Step),
    big_spell: ([u32; 5], u32, Step, u32),
    ability: ([u32; 5], u32, Step),
    colored_spell: (u32, u32, Step),
    until_eot: (u32, u32),
}

#[derive(Clone, Debug)]
struct Watch {
    player: PlayerId,
    source: ObjId,
    /// Each player's pool length, then this lane's and the restricted pools' lengths.
    pools: Vec<usize>,
    mine: usize,
    restricted: usize,
    side: SidePools,
}

/// A linked group: units that one ability made, all of one type ("one mana of any color", doubled).
type Groups = Vec<Option<ObjId>>;

/// One way of paying part of a cost.
#[derive(Clone)]
struct Part {
    rest: ManaCost,
    paid: ManaCost,
    used: Vec<usize>,
}

thread_local! {
    /// The activated ability whose cost is being checked or paid: `PayFor::Ability` names only the
    /// source, and "activate an equip ability" needs to know which.
    static ABILITY: Cell<Option<(ObjId, usize)>> = const { Cell::new(None) };
}

fn any_color(m: &mut ManaSource) {
    m.colors = [true; 5];
}

const C: ManaSource = ManaSource {
    colors: [false; 5],
    colorless: true,
};

/// Whether a unit can pay the pip of kind `k` (0-4 a color, 5 colorless).
fn makes(m: &ManaSource, k: usize) -> bool {
    if k == 5 {
        m.colorless
    } else {
        m.colors[k]
    }
}

/// Whether a spell with this mana cost is of color `k` (CR 202.2).
fn cost_has_color(c: &ManaCost, k: usize) -> bool {
    c.colored[k] + c.twobrid[k] > 0
        || (0..10).any(|j| c.hybrid[j] > 0 && (PAIRS[j].0 == k || PAIRS[j].1 == k))
}

fn only(k: usize) -> ManaSource {
    if k == 5 {
        C
    } else {
        ManaSource::of(&[crate::Color::ALL[k]])
    }
}

/// Every way `units` (each a mana, and whether it may pay generic costs) can pay toward `cost`, each
/// unit used if it can pay anything left. Colored pips are tried before generic; most used first.
fn parts(cost: &ManaCost, units: &[(usize, ManaSource, bool)]) -> Vec<Part> {
    let mut states: Vec<Part> = cost
        .twobrid_options()
        .into_iter()
        .map(|rest| Part {
            rest,
            paid: ManaCost::default(),
            used: Vec::new(),
        })
        .collect();
    for &(i, m, generic) in units {
        let mut next: Vec<Part> = Vec::new();
        let mut add = |part: Part| {
            if !next.iter().any(|q| q.rest == part.rest) {
                next.push(part);
            }
        };
        for s in states {
            let mut hit = false;
            let mut take = |f: &dyn Fn(&mut ManaCost) -> &mut u8| {
                let mut n = s.clone();
                *f(&mut n.rest) -= 1;
                *f(&mut n.paid) += 1;
                n.used.push(i);
                hit = true;
                add(n);
            };
            for k in 0..5 {
                if m.colors[k] && s.rest.colored[k] > 0 {
                    take(&|c| &mut c.colored[k]);
                }
            }
            if m.colorless && s.rest.colorless > 0 {
                take(&|c| &mut c.colorless);
            }
            for (j, &(a, b)) in PAIRS.iter().enumerate() {
                if (m.colors[a] || m.colors[b]) && s.rest.hybrid[j] > 0 {
                    take(&|c| &mut c.hybrid[j]);
                }
            }
            if generic && s.rest.generic > 0 {
                take(&|c| &mut c.generic);
            }
            if !hit {
                add(s);
            }
        }
        states = next;
    }
    states.sort_by_key(|s| std::cmp::Reverse(s.used.len()));
    states
}

/// `mana::pay` with the given orders, where the units of one group all make one type. Returns the
/// units used and each group's type, where a pip settled it.
#[allow(clippy::type_complexity)]
fn linked_pay(
    cost: &ManaCost,
    units: &[ManaSource],
    groups: &Groups,
    pip_order: &[usize],
    generic_order: &[usize],
) -> Option<(Vec<usize>, Vec<(ObjId, usize)>)> {
    for c in cost.twobrid_options() {
        let mut pips: Vec<Vec<usize>> = Vec::new();
        for k in 0..5 {
            pips.extend(std::iter::repeat_n(vec![k], c.colored[k] as usize));
        }
        pips.extend(std::iter::repeat_n(vec![5], c.colorless as usize));
        for (j, &(a, b)) in PAIRS.iter().enumerate() {
            pips.extend(std::iter::repeat_n(vec![a, b], c.hybrid[j] as usize));
        }
        if pips.len() + c.generic as usize > units.len() {
            continue;
        }
        let mut used = vec![false; units.len()];
        let mut chosen = Vec::new();
        let mut types: Vec<(ObjId, usize)> = Vec::new();
        if !linked_pips(
            &pips,
            units,
            groups,
            pip_order,
            &mut used,
            &mut chosen,
            &mut types,
        ) {
            continue;
        }
        let mut left = c.generic as usize;
        for &i in generic_order {
            if left > 0 && !used[i] {
                used[i] = true;
                chosen.push(i);
                left -= 1;
            }
        }
        if left == 0 {
            return Some((chosen, types));
        }
    }
    None
}

fn linked_pips(
    pips: &[Vec<usize>],
    units: &[ManaSource],
    groups: &Groups,
    order: &[usize],
    used: &mut [bool],
    chosen: &mut Vec<usize>,
    types: &mut Vec<(ObjId, usize)>,
) -> bool {
    let Some((kinds, rest)) = pips.split_first() else {
        return true;
    };
    let mut tried: Vec<(ManaSource, Option<ObjId>)> = Vec::new();
    for &i in order {
        if used[i] || tried.contains(&(units[i], groups[i])) {
            continue;
        }
        tried.push((units[i], groups[i])); // the same unit again would fail the same way
        for &k in kinds {
            if !makes(&units[i], k) {
                continue;
            }
            let set = groups[i]
                .and_then(|g| types.iter().find(|t| t.0 == g))
                .map(|t| t.1);
            if set.is_some_and(|t| t != k) {
                continue;
            }
            let settles = set.is_none() && groups[i].is_some();
            if settles {
                types.push((groups[i].expect("a group"), k));
            }
            used[i] = true;
            chosen.push(i);
            if linked_pips(rest, units, groups, order, used, chosen, types) {
                return true;
            }
            chosen.pop();
            used[i] = false;
            if settles {
                types.pop();
            }
        }
    }
    false
}

impl Game {
    /// Object definitions of this lane turn its gates on (never off again).
    pub(super) fn w4cmana_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let w = &d.mana_ext.w4c_mana;
        let mine = |a: &crate::effect::Ability| a.effects.iter().any(|e| matches!(e, Effect::LaneW4cMana(_)));
        let on = *w != crate::card::W4cManaExt::default()
            || d.activated.iter().any(|a| mine(&a.ability))
            || d.triggers.iter().any(|t| mine(&t.ability));
        self.w4cmana.on |= on;
        self.w4cmana.doubles |= w.doubles_mana;
        self.w4cmana.auras |= w.land_aura.is_some();
    }

    // ---- what mana may pay for ----

    /// Ability `n` of `id` is being checked or paid for (see [`ABILITY`]).
    #[inline]
    pub(super) fn w4cmana_ability(&self, id: ObjId, n: usize) {
        if self.w4cmana.on {
            ABILITY.with(|a| a.set(Some((id, n))));
        }
    }

    /// Whether what's being paid for with `PayFor::Ability(src)` is an activated ability at all:
    /// turning a face-down permanent up and unlocking a Room's door are special actions (CR 116.2).
    fn w4cmana_is_ability(&self, src: ObjId) -> bool {
        !self.obj(src).face_down && !(self.def_of(src).zones.room && self.def_of(src).activated.is_empty())
    }

    /// Whether the ability of `src` being paid for is an equip ability.
    fn w4cmana_is_equip(&self, src: ObjId) -> bool {
        if !self.has_subtype(src, "Equipment") || !self.w4cmana_is_ability(src) {
            return false;
        }
        match ABILITY.with(Cell::get) {
            Some((id, n)) if id == src => self.lpf_is_equip(src, self.activated_of(src, n)),
            // Not known which: only if it can't be another.
            _ => {
                let mut with_mana = self
                    .def_of(src)
                    .activated
                    .iter()
                    .filter(|a| a.mana != ManaCost::default())
                    .peekable();
                with_mana.peek().is_some() && with_mana.all(|a| self.lpf_is_equip(src, a))
            }
        }
    }

    /// Whether a spell being paid for is an instant or sorcery spell (an Omen, Adventure or split
    /// half is one; a Room's door isn't).
    fn w4cmana_instant_sorcery(&self, spell: PayFor) -> bool {
        match spell {
            PayFor::Spell(c) => self.types_of(c).instant || self.types_of(c).sorcery,
            PayFor::OmenSpell(c) => !self.def_of(c).zones.room,
            _ => false,
        }
    }

    /// Whether `p`'s mana from `source` with this restriction may pay for `spell` (CR 106.6).
    fn w4cmana_may_pay(&self, p: PlayerId, source: ObjId, use_: W4cManaUse, spell: PayFor) -> bool {
        let spell_of =
            |subs: &[&str]| matches!(spell, PayFor::Spell(c) if subs.iter().any(|s| self.has_subtype(c, s)));
        match use_ {
            W4cManaUse::NotGeneric => true, // which pips it pays is `w4cmana_plan`'s matter
            W4cManaUse::SubtypeSpells(subs) => spell_of(subs),
            W4cManaUse::SubtypeSpellsOrAbilities(subs) => {
                spell_of(subs)
                    || matches!(spell, PayFor::Ability(s)
                        if self.w4cmana_is_ability(s) && subs.iter().any(|t| self.has_subtype(s, t)))
            }
            W4cManaUse::LegendarySpells => {
                matches!(spell, PayFor::Spell(c) if self.types_of(c).legendary)
            }
            W4cManaUse::EquipmentSpellsOrEquip => {
                spell_of(&["Equipment"]) || matches!(spell, PayFor::Ability(s) if self.w4cmana_is_equip(s))
            }
            W4cManaUse::MvAtLeastOrXSpells(n) => {
                let cost = match spell {
                    PayFor::Spell(c) => self.def_of(c).cost,
                    PayFor::OmenSpell(c) => match &self.def_of(c).omen {
                        Some(o) => o.cost,
                        None => return false,
                    },
                    _ => return false,
                };
                cost.x > 0 || cost.mana_value() >= n as u32
            }
            W4cManaUse::InstantSorceryOrSubtypeSpells(subs) => {
                self.w4cmana_instant_sorcery(spell) || spell_of(subs)
            }
            W4cManaUse::ArtifactSpells => matches!(spell, PayFor::Spell(c) if self.types_of(c).artifact),
            W4cManaUse::ArtifactSpellsOrAnyAbility => match spell {
                PayFor::Spell(c) => self.types_of(c).artifact,
                PayFor::Ability(s) => self.w4cmana_is_ability(s),
                _ => false,
            },
            W4cManaUse::Abilities => matches!(spell, PayFor::Ability(s) if self.w4cmana_is_ability(s)),
            W4cManaUse::ArtifactAbilities => {
                matches!(spell, PayFor::Ability(s) if self.w4cmana_is_ability(s) && self.types_of(s).artifact)
            }
            W4cManaUse::CreatureAbilities => {
                matches!(spell, PayFor::Ability(s) if self.w4cmana_is_ability(s) && self.types_of(s).creature)
            }
            W4cManaUse::PlaneswalkerSpells => {
                matches!(spell, PayFor::Spell(c) if self.types_of(c).planeswalker)
            }
            W4cManaUse::MulticoloredSpells => match spell {
                PayFor::Spell(c) => self.colors_of(c).iter().filter(|&&b| b).count() > 1,
                PayFor::OmenSpell(c) => self.def_of(c).omen.as_ref().is_some_and(|o| {
                    let colors = (0..5).filter(|&k| cost_has_color(&o.cost, k));
                    colors.count() > 1
                }),
                _ => false,
            },
            W4cManaUse::SpellsYouDontOwn => {
                matches!(spell, PayFor::Spell(c) | PayFor::OmenSpell(c) if self.obj(c).owner != p)
            }
            W4cManaUse::ChosenTypeCreatureSpells => {
                let chosen = self.obj(source).chosen_type.as_deref();
                matches!(spell, PayFor::Spell(c)
                    if self.types_of(c).creature && chosen.is_some_and(|t| self.has_subtype(c, t)))
            }
        }
    }

    /// Whether spending mana with this rider, made for `p`, on `spell` does something. Returns the
    /// spell's card.
    pub(super) fn w4cmana_rider_applies(
        &self,
        p: PlayerId,
        rider: W4cManaRider,
        spell: PayFor,
    ) -> Option<ObjId> {
        if let (W4cManaRider::LaneW4cFill6Copy, PayFor::Ability(s)) = (rider, spell) {
            return self.w4c_fill6_pays_ability().then_some(s); // game/w4c_fill6.rs
        }
        let (PayFor::Spell(c) | PayFor::OmenSpell(c)) = spell else {
            return None;
        };
        let omen = matches!(spell, PayFor::OmenSpell(_));
        let ok = match rider {
            W4cManaRider::LaneW4cFill6Copy => true,
            W4cManaRider::CreatureHaste => !omen && self.types_of(c).creature,
            W4cManaRider::ScryCommanderCasts => self.is_commander(c) && self.obj(c).owner == p,
            W4cManaRider::CopyRedInstantSorcery => {
                let red = if omen {
                    let omen = self.def_of(c).omen.as_ref();
                    omen.is_some_and(|o| cost_has_color(&o.cost, 3))
                } else {
                    self.colors_of(c)[3]
                };
                red && self.w4cmana_instant_sorcery(spell)
            }
        };
        ok.then_some(c)
    }

    // ---- paying with floating mana ----

    /// The part of `cost` this lane's floating mana pays: (what's left, what it paid, the units).
    /// `None` when it pays nothing. Of the equally large ways to spend it, one that leaves a payable
    /// rest is taken when there is one.
    fn w4cmana_plan(
        &self,
        p: PlayerId,
        cost: &ManaCost,
        exclude: Option<ObjId>,
        spell: PayFor,
    ) -> Option<Part> {
        // Sunken Palace's mana isn't spent on what it wouldn't copy while other mana can pay.
        let held: Vec<usize> = (0..self.w4cmana.pool.len())
            .filter(|&i| self.w4c_fill6_holds(p, &self.w4cmana.pool[i], spell))
            .collect();
        if !held.is_empty() {
            let part = self.w4cmana_plan_without(p, cost, exclude, spell, &held);
            let rest = part.as_ref().map_or(*cost, |w| w.rest);
            if self.can_pay_mana(p, &rest, exclude, spell) {
                return part;
            }
        }
        self.w4cmana_plan_without(p, cost, exclude, spell, &[])
    }

    /// [`Game::w4cmana_plan`] with the units `held` left out.
    fn w4cmana_plan_without(
        &self,
        p: PlayerId,
        cost: &ManaCost,
        exclude: Option<ObjId>,
        spell: PayFor,
        held: &[usize],
    ) -> Option<Part> {
        let (mut first, mut second) = (Vec::new(), Vec::new());
        for (i, u) in self.w4cmana.pool.iter().enumerate() {
            if u.player != p
                || held.contains(&i)
                || u.use_
                    .is_some_and(|w| !self.w4cmana_may_pay(p, u.source, w, spell))
            {
                continue;
            }
            let generic = u.use_ != Some(W4cManaUse::NotGeneric);
            let rides = u
                .rider
                .is_some_and(|r| self.w4cmana_rider_applies(p, r, spell).is_some());
            if u.use_.is_some() || rides {
                first.push((i, u.mana, generic, !rides));
            } else {
                second.push((i, u.mana, generic));
            }
        }
        if first.is_empty() && second.is_empty() {
            return None;
        }
        let breadth = |m: &ManaSource| (0..6).filter(|&k| makes(m, k)).count();
        first.sort_by_key(|u| (u.3, u.2, breadth(&u.1), u.0));
        second.sort_by_key(|u| (breadth(&u.1), u.0));
        let first: Vec<(usize, ManaSource, bool)> = first.into_iter().map(|u| (u.0, u.1, u.2)).collect();
        let mut ways: Vec<Part> = Vec::new();
        for a in parts(cost, &first) {
            if second.is_empty() || mana::pay(&a.rest, &self.players[p].pool).is_some() {
                ways.push(a);
                continue;
            }
            for b in parts(&a.rest, &second) {
                let mut used = a.used.clone();
                used.extend(b.used);
                ways.push(Part {
                    rest: b.rest,
                    paid: add_costs(&a.paid, &b.paid),
                    used,
                });
            }
        }
        let payable = ways
            .iter()
            .position(|w| self.can_pay_mana(p, &w.rest, exclude, spell))
            .or_else(|| {
                ways.iter()
                    .position(|w| self.black_pips_as_life(p, &w.rest, exclude, spell).is_some())
            });
        Some(ways.swap_remove(payable.unwrap_or(0))).filter(|w| !w.used.is_empty())
    }

    /// `can_pay_for`: takes what this lane's floating mana pays off `cost`.
    pub(super) fn w4cmana_reduce(
        &self,
        p: PlayerId,
        cost: &mut ManaCost,
        exclude: Option<ObjId>,
        spell: PayFor,
    ) {
        if let Some(part) = self.w4cmana_plan(p, cost, exclude, spell) {
            *cost = part.rest;
        }
    }

    /// `pay_mana_for_inner`: the same, and the mana is spent.
    pub(super) fn w4cmana_spend(
        &mut self,
        p: PlayerId,
        cost: &mut ManaCost,
        exclude: Option<ObjId>,
        spell: PayFor,
    ) {
        let Some(part) = self.w4cmana_plan(p, cost, exclude, spell) else {
            return;
        };
        *cost = part.rest;
        let units: Vec<W4cManaUnit> = part.used.iter().map(|&i| self.w4cmana.pool[i]).collect();
        let mut gone = part.used;
        gone.sort_unstable_by(|a, b| b.cmp(a));
        for i in gone {
            self.w4cmana.pool.remove(i);
        }
        for u in &units {
            self.paid_now.push(u.mana);
            if Game::only_colorless(&u.mana) {
                self.colorless_paid += 1;
            }
            if let Some(r) = u.rider {
                self.w4cmana_rider_spent(p, r, u.source, spell);
            }
        }
        let units = units.iter().map(|u| u.mana).collect();
        self.spent_mana_now.0.push((part.paid, units));
    }

    /// One mana with rider `r` from `source` was spent on `spell`.
    fn w4cmana_rider_spent(&mut self, p: PlayerId, r: W4cManaRider, source: ObjId, spell: PayFor) {
        let Some(c) = self.w4cmana_rider_applies(p, r, spell) else {
            return;
        };
        if r == W4cManaRider::LaneW4cFill6Copy {
            self.w4c_fill6_spent(p, source, spell); // game/w4c_fill6.rs
        } else if r == W4cManaRider::CreatureHaste {
            // "It gains haste until end of turn": as Carnelian Orb of Dragonkind's.
            let zcc = self.obj(c).zcc + 1;
            self.lpu.eot_haste_from_mana.retain(|e| e.0 != c);
            self.lpu.eot_haste_from_mana.push((c, zcc));
        } else {
            self.w4cmana.spent.push((r, source, p, c));
        }
    }

    /// `card` was cast: the "when you spend this mana" triggers of the mana that paid for it.
    pub(super) fn w4cmana_cast(&mut self, card: ObjId) {
        if self.w4cmana.spent.is_empty() {
            return;
        }
        let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4cmana.spent)
            .into_iter()
            .partition(|e| e.3 == card);
        self.w4cmana.spent = rest;
        for (_, source, p, _) in mine {
            let n = self
                .def_of(source)
                .triggers
                .iter()
                .position(|t| t.when == When::LpPbManaSpent);
            if let Some(n) = n {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(card),
                    ..Game::casting(source, p)
                });
            }
        }
    }

    /// How much of `p`'s floating mana here could go into {X}.
    pub(super) fn w4cmana_floating(&self, p: PlayerId) -> usize {
        self.w4cmana.pool.iter().filter(|u| u.player == p).count()
    }

    /// The pools empty (CR 500.4), with the permanents that change that.
    pub(super) fn w4cmana_empty(&mut self, omnath: &[bool], kruphix: &[bool], ozai: &[bool]) {
        self.w4cmana.pool.retain_mut(|u| {
            let q = u.player;
            let green = Game::is_green_mana(&u.mana);
            if ozai[q] {
                u.mana = only(3);
            } else if kruphix[q] {
                if !(omnath[q] && green) {
                    u.mana = C;
                }
            } else {
                return omnath[q] && green;
            }
            true
        });
    }

    // ---- untapped sources ----

    /// Mana Reflections `p` controls ("If you tap a permanent for mana").
    fn w4cmana_reflections(&self, p: PlayerId) -> u32 {
        if !self.w4cmana.doubles {
            return 0;
        }
        self.permanents(p)
            .filter(|&x| self.def_of(x).mana_ext.w4c_mana.doubles_mana && !self.lost_abilities(x))
            .count()
            .min(6) as u32
    }

    /// Mana Reflection: `n` mana from tapping `id` becomes twice as much for each.
    pub(super) fn w4cmana_times(&self, p: PlayerId, id: ObjId, n: usize) -> usize {
        let twice = 1usize << self.w4cmana_reflections(p);
        // Vorinclex's additional mana is his trigger's, not the land's (counted in `n` already).
        let extra = self.types_of(id).land
            && !self.def_of(id).mana_per_enchantment
            && n.is_multiple_of(2)
            && self.permanents(p).any(|x| self.def_of(x).vorinclex);
        if extra {
            n / 2 * twice + n / 2
        } else {
            n * twice
        }
    }

    /// Whether using `id` for mana doesn't tap it.
    fn w4cmana_no_tap(&self, id: ObjId) -> bool {
        let e = &self.def_of(id).mana_ext;
        e.sac_mana_no_tap || e.counter_mana_no_tap
    }

    /// "Whenever enchanted land is tapped for mana, its controller adds an additional ...": what
    /// the Auras on `id` add (Overgrowth, Dawn's Reflection). A triggered mana ability (CR 605.1b):
    /// no stack, and it's the land's controller's mana whoever controls the Aura.
    fn w4cmana_aura_units(&self, id: ObjId) -> Vec<ManaSource> {
        if !self.w4cmana.auras || !self.types_of(id).land || self.w4cmana_no_tap(id) {
            return Vec::new();
        }
        let zcc = self.obj(id).zcc;
        self.battlefield
            .iter()
            .filter(|&&a| self.obj(a).attached_to == Some((id, zcc)))
            .filter_map(|&a| {
                self.def_of(a)
                    .mana_ext
                    .w4c_mana
                    .land_aura
                    .filter(|_| !self.lost_abilities(a))
            })
            .flat_map(|(m, n)| std::iter::repeat_n(m, n as usize))
            .collect()
    }

    /// `untapped_sources`: Faeburrow Elder's kind doubled, and the land Auras' mana, always the last
    /// entries of its land.
    pub(super) fn w4cmana_more_sources(&self, p: PlayerId, out: &mut Vec<(ObjId, ManaSource)>) {
        let more = (1usize << self.w4cmana_reflections(p)) - 1;
        if more > 0 {
            let vivid: Vec<(ObjId, ManaSource)> = out
                .iter()
                .copied()
                .filter(|s| self.def_of(s.0).vivid_mana)
                .collect();
            for _ in 0..more {
                out.extend(vivid.iter().copied());
            }
        }
        let mut seen: Vec<ObjId> = Vec::new();
        for k in 0..out.len() {
            let id = out[k].0;
            if !seen.contains(&id) {
                seen.push(id);
                out.extend(self.w4cmana_aura_units(id).into_iter().map(|m| (id, m)));
            }
        }
    }

    /// `payment_sources`: what this lane's sources may do for `spell`.
    pub(super) fn w4cmana_sources(
        &self,
        p: PlayerId,
        exclude: Option<ObjId>,
        spell: PayFor,
        v: &mut Vec<(ObjId, ManaSource)>,
    ) {
        // The land Auras' mana isn't the land's: no restriction or widening of the land's applies.
        if self.w4cmana.auras {
            let all = self.untapped_sources(p);
            let mut seen: Vec<ObjId> = Vec::new();
            for &(id, _) in &all {
                if Some(id) == exclude || seen.contains(&id) {
                    continue;
                }
                seen.push(id);
                let extra = self.w4cmana_aura_units(id);
                if extra.is_empty() {
                    continue;
                }
                let own = all.iter().filter(|s| s.0 == id).count() - extra.len();
                let mut k = 0;
                v.retain(|s| {
                    k += (s.0 == id) as usize;
                    s.0 != id || k <= own || k > own + extra.len()
                });
                v.extend(extra.into_iter().map(|m| (id, m)));
            }
        }
        let auras = |id: ObjId| self.w4cmana_aura_units(id).len();
        let mut limited: Vec<(ObjId, bool, bool, usize)> = Vec::new(); // (source, allowed, widens, own entries)
        for &(id, _) in v.iter() {
            let w = &self.def_of(id).mana_ext.w4c_mana;
            if limited.iter().any(|e| e.0 == id) || (w.use_.is_none() && w.any_color_for.is_none()) {
                continue;
            }
            if self.lost_abilities(id) || self.blood_mooned(id) || self.toxic_land(id) {
                continue; // what it makes then isn't its own ability's
            }
            let own = v.iter().filter(|s| s.0 == id).count() - auras(id);
            let use_ = w.use_.or(w.any_color_for).expect("one of them");
            let allowed = self.w4cmana_may_pay(p, id, use_, spell);
            limited.push((id, allowed, w.any_color_for.is_some(), own));
        }
        if !limited.is_empty() {
            let mut k = vec![0usize; limited.len()];
            v.retain_mut(|s| {
                let Some(i) = limited.iter().position(|e| e.0 == s.0) else {
                    return true;
                };
                k[i] += 1;
                let (id, allowed, widens, own) = limited[i];
                let printed = self.def_of(id).mana.unwrap_or_default();
                if k[i] > own {
                    return true; // an Aura's
                }
                if widens {
                    // (With Urborg and its kin the entry has the land's further colors too.)
                    if allowed && (0..6).all(|k| !makes(&printed, k) || makes(&s.1, k)) {
                        any_color(&mut s.1);
                    }
                    return true;
                }
                allowed || s.1 != printed // another ability's (Cryptolith Rite) is unrestricted
            });
        }
        // Mana Reflection: Eldrazi Temple's kind makes its further mana apart from the rest.
        let more = (1usize << self.w4cmana_reflections(p)) - 1;
        if more > 0 {
            let mut extra = self.lppb_extra_sources(p, exclude, spell);
            extra.extend(self.eldrazi_temple_extra(p, exclude, spell));
            for _ in 0..more {
                v.extend(extra.iter().copied());
            }
        }
    }

    // ---- choosing sources ----

    /// Which of `sources` (in order) come from a land's Aura rather than the land.
    fn w4cmana_from_aura(&self, sources: &[(ObjId, ManaSource)]) -> Vec<bool> {
        let mut out = vec![false; sources.len()];
        if !self.w4cmana.auras {
            return out;
        }
        let mut seen: Vec<ObjId> = Vec::new();
        for &(id, _) in sources {
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            let n = self.w4cmana_aura_units(id).len();
            let at: Vec<usize> = (0..sources.len()).filter(|&i| sources[i].0 == id).collect();
            for &i in at.iter().rev().take(n) {
                out[i] = true;
            }
        }
        out
    }

    /// `pay_mana_for_inner`'s pain lands: entry `i` is an Aura's mana, which hurts nobody.
    pub(super) fn w4cmana_is_aura_mana(&self, sources: &[(ObjId, ManaSource)], i: usize) -> bool {
        self.w4cmana.auras && self.w4cmana_from_aura(sources)[i]
    }

    /// The units of `sources` that must be of one type: Mana Reflection makes "twice as much of that
    /// mana", so a doubled Command Tower makes {W}{W} or {U}{U}, not {W}{U}. Empty when nothing is linked.
    fn w4cmana_groups(&self, p: PlayerId, sources: &[(ObjId, ManaSource)]) -> Groups {
        if self.w4cmana_reflections(p) == 0 {
            return Vec::new();
        }
        let aura = self.w4cmana_from_aura(sources);
        let mana: Vec<(ObjId, ManaSource)> = self.untapped_sources(p);
        let groups: Groups = sources
            .iter()
            .enumerate()
            .map(|(i, &(id, m))| {
                let d = self.def_of(id);
                // One activation of these makes several mana already (any combination, for the engine).
                let several = d.mana_amount > 1
                    || d.mana_per_subtype.is_some()
                    || d.mana_equal_power
                    || d.mana_per_creature
                    || d.mana_per_enchantment
                    || d.vivid_mana
                    || d.lp_pb.mana_per_counter
                    || d.mana_ext.mana_per_kind_counter;
                let flexible = (0..6).filter(|&k| makes(&m, k)).count() > 1;
                (!aura[i] && !several && flexible && mana.iter().any(|s| s.0 == id)).then_some(id)
            })
            .collect();
        if groups.iter().any(Option::is_some) {
            groups
        } else {
            Vec::new()
        }
    }

    /// `can_pay_direct` when some units are linked; `None`: the usual check does.
    pub(super) fn w4cmana_can_pay(
        &self,
        p: PlayerId,
        cost: &ManaCost,
        exclude: Option<ObjId>,
        spell: PayFor,
    ) -> Option<bool> {
        if !self.w4cmana.doubles || self.w4cmana_reflections(p) == 0 {
            return None;
        }
        let sources = self.payment_sources(p, exclude, spell);
        let groups = self.w4cmana_groups(p, &sources);
        if groups.is_empty() {
            return None;
        }
        let pool = &self.players[p].pool;
        let units: Vec<ManaSource> = pool.iter().copied().chain(sources.iter().map(|s| s.1)).collect();
        let groups: Groups = std::iter::repeat_n(None, pool.len()).chain(groups).collect();
        let order: Vec<usize> = (0..units.len()).collect();
        Some(linked_pay(cost, &units, &groups, &order, &order).is_some())
    }

    /// Which sources pay: as `usual`, except that a land or creature whose mana is only good for
    /// this goes right after the floating mana (never one that costs life), and linked units agree.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn w4cmana_choose(
        &self,
        p: PlayerId,
        usual: Option<Vec<usize>>,
        cost: &ManaCost,
        all: &[ManaSource],
        sources: &[(ObjId, ManaSource)],
        spell: PayFor,
    ) -> Option<Vec<usize>> {
        let floating = all.len() - sources.len();
        let aura = self.w4cmana_from_aura(sources);
        let first: Vec<bool> = sources
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let e = &self.def_of(s.0).mana_ext;
                !aura[i]
                    && !e.colored_life_cost
                    && e.w4c_mana
                        .use_
                        .or(e.w4c_mana.any_color_for)
                        .is_some_and(|u| self.w4cmana_may_pay(p, s.0, u, spell))
            })
            .collect();
        let groups = self.w4cmana_groups(p, sources);
        if groups.is_empty() && !first.contains(&true) {
            return usual;
        }
        let groups: Groups = if groups.is_empty() {
            vec![None; all.len()]
        } else {
            std::iter::repeat_n(None, floating).chain(groups).collect()
        };
        let keep = if self.smart_pay {
            self.keep_weights(p, all, spell)
        } else {
            vec![0; all.len()]
        };
        let class = |i: usize| {
            if i < floating {
                0
            } else if first[i - floating] {
                1
            } else {
                2
            }
        };
        let breadth = |i: usize| (0..6).filter(|&k| makes(&all[i], k)).count();
        let mut pips: Vec<usize> = (0..all.len()).collect();
        pips.sort_by_key(|&i| (class(i), breadth(i), keep[i], i));
        let mut generic: Vec<usize> = (0..all.len()).collect();
        generic.sort_by_key(|&i| (class(i), keep[i], breadth(i), i));
        linked_pay(cost, all, &groups, &pips, &generic).map(|r| r.0)
    }

    /// The Signet plan's outputs: Signet `f`'s two mana again for each Mana Reflection, and what an
    /// Aura on it adds.
    pub(super) fn w4cmana_plan_outputs(
        &self,
        p: PlayerId,
        f: ObjId,
        outputs: usize,
        all: &mut Vec<(Option<ObjId>, ManaSource)>,
    ) {
        let more = (1usize << self.w4cmana_reflections(p)) - 1;
        let made: Vec<_> = all[all.len() - outputs..].to_vec();
        for _ in 0..more {
            all.extend(made.iter().copied());
        }
        all.extend(self.w4cmana_aura_units(f).into_iter().map(|m| (None, m)));
    }

    /// The Signet plan: linked units narrowed to one type that pays `bill`; with none, no units.
    pub(super) fn w4cmana_same_type(
        &self,
        p: PlayerId,
        bill: &ManaCost,
        all: &mut Vec<(Option<ObjId>, ManaSource)>,
    ) {
        if self.w4cmana_reflections(p) == 0 {
            return;
        }
        let at: Vec<usize> = (0..all.len()).filter(|&i| all[i].0.is_some()).collect();
        let sources: Vec<(ObjId, ManaSource)> = at
            .iter()
            .map(|&i| (all[i].0.expect("a source"), all[i].1))
            .collect();
        let found = self.w4cmana_groups(p, &sources);
        if found.is_empty() {
            return;
        }
        let mut groups: Groups = vec![None; all.len()];
        for (&i, g) in at.iter().zip(found) {
            groups[i] = g;
        }
        let units: Vec<ManaSource> = all.iter().map(|s| s.1).collect();
        let order: Vec<usize> = (0..units.len()).collect();
        let Some((_, types)) = linked_pay(bill, &units, &groups, &order, &order) else {
            all.clear();
            return;
        };
        for (i, g) in groups.iter().enumerate() {
            let Some(g) = g else { continue };
            let k = types.iter().find(|t| t.0 == *g).map(|t| t.1);
            let k = k.or_else(|| (0..6).find(|&k| makes(&all[i].1, k)));
            all[i].1 = only(k.expect("a type"));
        }
    }

    /// Study Hall used by the Signet plan: its rider, as when its mana floats.
    pub(super) fn w4cmana_plan_riders(&mut self, p: PlayerId, used: &[ObjId], spell: PayFor) {
        for &f in used {
            if let Some(r) = self.def_of(f).mana_ext.w4c_mana.paid_rider {
                for _ in 0..1usize << self.w4cmana_reflections(p) {
                    self.w4cmana_rider_spent(p, r, f, spell);
                }
            }
        }
    }

    /// Automatic payment taps a doubled permanent or an enchanted land for part of its mana: the rest
    /// floats, as it does when tapped by hand. `ids` and `all`: every unit, the floating ones first with no id.
    pub(super) fn w4cmana_float_rest(
        &mut self,
        p: PlayerId,
        cost: &ManaCost,
        ids: &[Option<ObjId>],
        all: &[ManaSource],
        paid: &[usize],
    ) {
        if !self.w4cmana.doubles && !self.w4cmana.auras {
            return;
        }
        let doubled = self.w4cmana_reflections(p) > 0;
        let at: Vec<usize> = (0..all.len()).filter(|&i| ids[i].is_some()).collect();
        let sources: Vec<(ObjId, ManaSource)> =
            at.iter().map(|&i| (ids[i].expect("a source"), all[i])).collect();
        let aura = self.w4cmana_from_aura(&sources);
        let groups = self.w4cmana_groups(p, &sources);
        // The type each linked permanent made, as a payment by just these units settles it.
        let types = if groups.is_empty() {
            Vec::new()
        } else {
            let units: Vec<ManaSource> = paid.iter().map(|&i| all[i]).collect();
            let linked: Groups = paid
                .iter()
                .map(|i| at.iter().position(|j| j == i).and_then(|k| groups[k]))
                .collect();
            let order: Vec<usize> = (0..units.len()).collect();
            linked_pay(cost, &units, &linked, &order, &order).map_or(Vec::new(), |r| r.1)
        };
        let untapped = self.untapped_sources(p);
        // Sources whose own mana may pay for anything (the ones a player may tap by hand).
        let free: Vec<ObjId> = self
            .mana_moves(p)
            .into_iter()
            .filter_map(|a| match a {
                Action::TapForMana(id, _) => Some(id),
                _ => None,
            })
            .collect();
        for (k, &(id, m)) in sources.iter().enumerate() {
            let tapped = paid.iter().any(|&i| ids[i] == Some(id));
            if !tapped || paid.contains(&at[k]) || self.w4cmana_no_tap(id) {
                continue;
            }
            if aura[k] {
                self.players[p].pool.push(m);
                continue;
            }
            if !(doubled || aura.iter().zip(&sources).any(|(&a, s)| a && s.0 == id))
                || !untapped.iter().any(|s| s.0 == id)
            {
                continue; // as before this lane: the rest of a permanent's mana isn't kept
            }
            let d = self.def_of(id);
            let w = d.mana_ext.w4c_mana.clone();
            let kind = types.iter().find(|t| t.0 == id).map(|t| t.1);
            if let Some(use_) = w.use_.or(w.any_color_for) {
                // Its own restricted ability made it, unless only {C} was needed.
                let restricted = w.use_.is_some() || kind.is_some_and(|k| k < 5);
                if restricted {
                    self.w4cmana.pool.push(W4cManaUnit {
                        player: p,
                        mana: kind.map_or(m, only),
                        use_: Some(use_),
                        rider: None,
                        source: id,
                    });
                } else {
                    self.players[p].pool.push(C);
                }
                continue;
            }
            if !free.contains(&id) {
                continue; // an older restricted source: its spare mana is lost, as before
            }
            let hurts = d.mana_ext.pain_colors;
            let left = if let Some(k) = kind {
                only(k)
            } else if d.pain_colored
                || d.mana_ext.colored_gives_opponent_life
                || d.mana_ext.colored_life_cost
                || d.mana_ext.colored_removes_kind_counter
            {
                C // the mana that costs nothing
            } else if hurts.iter().any(|&b| b) {
                let mut m = m;
                for (c, &h) in m.colors.iter_mut().zip(&hurts) {
                    *c &= !h;
                }
                m
            } else {
                m
            };
            self.players[p].pool.push(left);
        }
    }

    /// `tap_for_mana`: the Auras' mana on `id` is of their own colors, not the one it's tapped for.
    pub(super) fn w4cmana_tap_extras(&mut self, p: PlayerId, id: ObjId, made: &mut Vec<ManaSource>) {
        let extra = self.w4cmana_aura_units(id);
        made.truncate(made.len().saturating_sub(extra.len()));
        self.players[p].pool.extend(extra);
    }

    // ---- activated mana abilities ----

    fn w4cmana_side_pools(&self, p: PlayerId) -> SidePools {
        SidePools {
            creature: self.creature_spell_mana[p],
            creature_color: self.creature_color_mana[p],
            creature_ability: self.creature_ability_color_mana[p],
            big_spell: self.big_spell_color_mana[p],
            ability: self.s13.ability_mana[p],
            colored_spell: self.s16.colored_spell_mana[p],
            until_eot: self.spell_mana_eot[p],
        }
    }

    /// A mana ability is about to resolve: remembers the pools if a permanent was tapped for it.
    pub(super) fn w4cmana_watch(&mut self, p: PlayerId, item: &StackItem) {
        self.w4cmana.watch = None;
        let StackKind::Activated(n) = item.kind else {
            return;
        };
        if !self.activated_of(item.source, n).tap {
            return;
        }
        self.w4cmana.watch = Some(Watch {
            player: p,
            source: item.source,
            pools: self.players.iter().map(|q| q.pool.len()).collect(),
            mine: self.w4cmana.pool.len(),
            restricted: self.rmana.pool.len(),
            side: self.w4cmana_side_pools(p),
        });
    }

    /// A mana ability has resolved: Mana Reflection doubles what it added, then a land's Auras add
    /// theirs.
    pub(super) fn w4cmana_ability_done(&mut self) {
        let Some(w) = self.w4cmana.watch.take() else {
            return;
        };
        let p = w.player;
        let more = (1u32 << self.w4cmana_reflections(p)) - 1;
        if more > 0 {
            for (q, &before) in w.pools.iter().enumerate() {
                let made = self.players[q].pool[before.min(self.players[q].pool.len())..].to_vec();
                for _ in 0..more {
                    self.players[q].pool.extend(made.iter().copied());
                }
            }
            let made = self.w4cmana.pool[w.mine.min(self.w4cmana.pool.len())..].to_vec();
            for _ in 0..more {
                self.w4cmana.pool.extend(made.iter().copied());
            }
            for e in self.rmana.pool.iter_mut().skip(w.restricted) {
                e.3 *= more + 1;
            }
            // The numbers: what's new since then, in the same step (an older step's was gone).
            let old = w.side;
            let now = self.w4cmana_side_pools(p);
            let more1 =
                |new: u32, old: u32, same: bool| new + more * (new - if same { old.min(new) } else { 0 });
            let more5 = |new: [u32; 5], old: [u32; 5], same: bool| -> [u32; 5] {
                std::array::from_fn(|k| more1(new[k], old[k], same))
            };
            let (n, o) = (now.creature, old.creature);
            if n != o {
                self.creature_spell_mana[p].0 = more1(n.0, o.0, (n.1, n.2) == (o.1, o.2));
            }
            let (n, o) = (now.creature_color, old.creature_color);
            if n != o {
                self.creature_color_mana[p].0 = more5(n.0, o.0, (n.1, n.2) == (o.1, o.2));
            }
            let (n, o) = (now.creature_ability, old.creature_ability);
            if n != o {
                self.creature_ability_color_mana[p].0 = more5(n.0, o.0, (n.1, n.2) == (o.1, o.2));
            }
            let (n, o) = (now.big_spell, old.big_spell);
            if n != o {
                self.big_spell_color_mana[p].0 = more5(n.0, o.0, (n.1, n.2) == (o.1, o.2));
            }
            let (n, o) = (now.ability, old.ability);
            if n != o {
                self.s13.ability_mana[p].0 = more5(n.0, o.0, (n.1, n.2) == (o.1, o.2));
            }
            let (n, o) = (now.colored_spell, old.colored_spell);
            if n != o {
                self.s16.colored_spell_mana[p].0 = more1(n.0, o.0, (n.1, n.2) == (o.1, o.2));
            }
            let (n, o) = (now.until_eot, old.until_eot);
            if n != o {
                self.spell_mana_eot[p].0 = more1(n.0, o.0, n.1 == o.1);
            }
        }
        if self.obj(w.source).zone == Zone::Battlefield {
            let extra = self.w4cmana_aura_units(w.source);
            let q = self.obj(w.source).controller;
            self.players[q].pool.extend(extra);
        }
    }

    // ---- effects ----

    pub(super) fn w4cmana_effect(&mut self, item: &StackItem, e: W4cManaEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cManaEffect::Add { mana, n, use_, rider } => {
                let n = self.w4cmana_count(item, n);
                if use_.is_none() && rider.is_none() {
                    self.players[p].pool.extend(std::iter::repeat_n(mana, n));
                } else {
                    let unit = W4cManaUnit {
                        player: p,
                        mana,
                        use_,
                        rider,
                        source: src,
                    };
                    self.w4cmana.pool.extend(std::iter::repeat_n(unit, n));
                }
            }
            W4cManaEffect::AddKept(mana, n) => {
                let n = self.w4cmana_count(item, n) as u32;
                self.w4cmana_add_kept(p, mana, n);
            }
            W4cManaEffect::ChosenPlayerAdds(mana) => {
                if std::mem::take(&mut self.w4cmana.asked) {
                    if let Some(q) = self.chosen_player.take() {
                        self.players[q].pool.push(mana);
                    }
                    return;
                }
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining.push_front(Effect::LaneW4cMana(e));
                }
                self.w4cmana.asked = true;
                self.chosen_player = None;
                let purpose = PlayerPurpose::Player;
                self.ask(p, Decision::ChoosePlayer { purpose });
            }
            W4cManaEffect::CopySpentSpell => {
                let Some(c) = item.extra else { return };
                // The spell on the stack, or as it last was there (CR 608.2h).
                let spell = self
                    .items
                    .iter()
                    .rev()
                    .find(|i| i.kind == StackKind::Spell && i.source == c)
                    .or_else(|| self.cast_snapshots.iter().rev().find(|i| i.source == c))
                    .cloned();
                if let Some(spell) = spell {
                    self.pending_copies.push(StackItem {
                        kind: StackKind::SpellCopy,
                        controller: p,
                        ..spell
                    });
                    self.copied_or_cast_instant_sorcery(p, c);
                }
            }
            W4cManaEffect::ScryCommanderCasts => {
                let n = item.extra.map_or(0, |c| self.obj(c).command_zone_casts);
                if let (true, Some(r)) = (n > 0, self.resolving.as_mut()) {
                    r.remaining.push_front(Effect::Scry { n });
                }
            }
            W4cManaEffect::NoteHand => {
                self.w4cmana.hand = self.players[p]
                    .hand
                    .iter()
                    .map(|&c| (c, self.obj(c).zcc))
                    .collect();
            }
            W4cManaEffect::AddKeptPerDiscard(mana) => {
                // Only a discard moves a card of the noted hand while this resolves.
                let hand = std::mem::take(&mut self.w4cmana.hand);
                let n = hand.iter().filter(|&&(c, z)| self.obj(c).zcc != z).count() as u32;
                self.w4cmana_add_kept(p, mana, n);
            }
            // Its count is a loop: each time is an investigation of its own (CR 701.36).
            W4cManaEffect::InvestigateX { def } => {
                self.run_effect(item, &[], Effect::Investigate { def, n: item.x });
            }
        }
    }

    fn w4cmana_count(&self, item: &StackItem, n: W4cManaCount) -> usize {
        match n {
            W4cManaCount::Fixed(n) => n as usize,
            W4cManaCount::SourcePower => self.power(item.source).max(0) as usize,
            W4cManaCount::SourceKindCounters => self.obj(item.source).kind_counters.max(0) as usize,
            W4cManaCount::YourArtifacts => {
                let mine = self.permanents(item.controller);
                mine.filter(|&x| self.types_of(x).artifact).count()
            }
            W4cManaCount::Amount => item.amount.max(0) as usize,
        }
    }

    /// "Until end of turn, you don't lose this mana as steps and phases end": as Radha's (game/grow9.rs).
    fn w4cmana_add_kept(&mut self, p: PlayerId, m: ManaSource, n: u32) {
        if n == 0 {
            return;
        }
        let turn = self.turn;
        self.lppb.g9.keep.retain(|e| e.3 == turn);
        self.players[p].pool.extend(std::iter::repeat_n(m, n as usize));
        match self.lppb.g9.keep.iter_mut().find(|e| e.0 == p && e.1 == m) {
            Some(e) => e.2 += n,
            None => self.lppb.g9.keep.push((p, m, n, turn)),
        }
    }
}
