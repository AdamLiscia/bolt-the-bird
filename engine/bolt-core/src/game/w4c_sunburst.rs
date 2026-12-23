//! Push 4 core, lane "sunburst": what mana was spent on a spell, and new kinds of protection.
//!
//! **Mana spent.** `Object::mana_spent` is the cost's mana value, so it counts convoke; and
//! `Game::colors_spent` counts convoking creatures and the mana that paid for a Signet. This lane
//! keeps its own record of each cast ([`W4cSunburstSpent`]): the colors of the mana that really paid
//! for the spell (CR 601.2h, 106.1), how much of it there was, and how much came from artifacts and
//! from Deserts. It's read as the
//! permanent enters and while the spell or its trigger resolves:
//! - sunburst, printed or given to the spell on the stack (CR 702.44), and converge;
//! - Coin of Mastery's counters for mana from artifacts.
//!
//! What isn't mana isn't counted: convoke and improvise (CR 702.51a, 702.126a), delve, and life paid
//! for Phyrexian mana (CR 107.4f). A copy of a spell was never cast, so nothing was spent on it
//! (CR 702.44b, 707.10 and the converge rulings), nor on a permanent that wasn't a spell.
//!
//! **Which mana.** The engine pays automatically. When a spell that cares about colors could be paid
//! with more colors than that spends, or fewer, its caster is asked which colors to spend
//! ([`W4cSunburstAsk::Colors`]); with a Coin of Mastery, which artifacts to use
//! ([`W4cSunburstAsk::Artifacts`]). Each choice is tried on a copy of the game first, so what's
//! offered is what gets paid. The choice reaches the payer as a [`W4cSunburstPlan`]: generic and
//! hybrid pips turned into pips of the chosen colors, and sources left out.
//!
//! **Protection** from multicolored, from creatures, and from each color until end of turn, all in
//! `Game::protected_from_but`, which targeting, damage, blocking and the Aura and Equipment
//! state-based check share. A source that has left is judged as it last was (CR 608.2h).
//!
//! Every hook is behind [`W4cSunburstState::on`] or `prot`, set only by a card with one of these
//! pieces, so any other game runs exactly as before.

use super::*;
use crate::mana::PAIRS;

/// This lane's part of a card definition (in [`crate::card::ZonesExt`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cSunburstExt {
    /// Sunburst, this many times (CR 702.44d: each works on its own).
    pub sunburst: u8,
    /// "Converge — This creature enters with a +1/+1 counter on it for each color of mana spent to
    /// cast it."
    pub converge_counters: bool,
    /// Another converge ability: its caster gets a say in the colors.
    pub converge: bool,
    /// Counts how much mana was spent on it (Gyrus, Kurbis): [`W4cSunburstSpent::total`].
    pub counts_mana_spent: bool,
    /// "For each mana from a Desert spent to cast this spell": [`W4cSunburstSpent::desert`]. Its caster
    /// is asked about Deserts that would be left out.
    pub counts_desert_mana: bool,
    /// "Whenever you cast an artifact creature spell, it gains sunburst." (its trigger's effect is
    /// [`W4cSunburstEffect::GrantSunburst`])
    pub artifact_creature_spells_gain: bool,
    /// Tapped for mana: "When you next cast an artifact spell this turn, that spell gains sunburst."
    pub next_artifact_spell_gains: bool,
    /// "Each creature you control enters with an additional +1/+1 counter on it for each mana from an
    /// artifact source spent to cast it."
    pub counters_for_artifact_mana: bool,
    /// "Remove a +1/+1 counter from this creature: Add one mana of any color."
    pub plus_counter_mana: bool,
    pub protection_from_multicolored: bool,
    pub protection_from_creatures: bool,
}

/// This lane's triggers ([`When::LaneW4cSunburst`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSunburstWhen {
    /// "Whenever this creature or another creature you control dies, if it had a +1/+1 counter on it".
    YourCreatureWithPlusCounterDies,
    /// "Whenever a creature deals combat damage to you": the creature in `extra`, its zone-change
    /// count in `amount`.
    CreatureDealsCombatDamageToYou,
}

/// This lane's conditions ([`Condition::LaneW4cSunburst`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSunburstCondition {
    /// "If there are N or more counters among artifacts and creatures you control".
    CountersAmongArtifactsAndCreaturesAtLeast(u8),
}

/// This lane's effects ([`Effect::LaneW4cSunburst`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSunburstEffect {
    /// The spell in `extra` (zone-change count in `amount`) gains sunburst, if it's still there.
    GrantSunburst,
    /// "Destroy that creature": the one in `extra`, if it's still that object. It isn't targeted.
    DestroyThatCreature,
    /// The creature in the slot, or each creature you control, gains protection from each color until
    /// end of turn.
    ProtectionFromEachColor(Option<u8>),
    /// Converge: this deals damage to each creature equal to the number of colors spent on this spell.
    DamageEachCreaturePerColor,
}

/// What this lane asks ([`Decision::LaneW4cSunburst`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum W4cSunburstAsk {
    /// `Mode(i)`: spend mana of exactly the colors `sets[i]` (WUBRG bits). `sets[0]` is what the
    /// automatic payment spends, and `Mode(0)` pays that way; the others, each payable, have more
    /// colors or fewer, the most first.
    Colors { sets: Vec<u8> },
    /// `Pick(a)`: spend mana from artifact `a`, one of `options`, too; `No`: no more, the rest is paid
    /// automatically.
    Artifacts { chosen: Vec<ObjId>, options: Vec<ObjId> },
    /// The same for Deserts.
    Deserts { chosen: Vec<ObjId>, options: Vec<ObjId> },
}

/// What was spent to cast a spell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cSunburstSpent {
    pub card: ObjId,
    /// Its zone-change count on the stack; the permanent it becomes has one more.
    pub zcc: u32,
    /// The colors of the mana spent, WUBRG bits.
    pub colors: u8,
    /// How much of the mana came from artifact sources.
    pub artifact: u32,
    /// How much of it came from Deserts.
    pub desert: u32,
    /// How much mana was spent: what the spell cost, less what convoke, improvise and life paid for.
    pub total: u32,
}

/// Where one mana came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Origin {
    artifact: bool,
    desert: bool,
}

/// The sources that something counts the mana of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Artifact,
    Desert,
}

impl Origin {
    fn is(self, kind: Kind) -> bool {
        match kind {
            Kind::Artifact => self.artifact,
            Kind::Desert => self.desert,
        }
    }

    fn any(self) -> bool {
        self.artifact || self.desert
    }
}

/// What a payment spent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Tally {
    colors: u8,
    artifact: u32,
    desert: u32,
}

impl Tally {
    fn of(colors: u8, units: &[Unit]) -> Tally {
        let n = |kind| units.iter().filter(|u| u.mana && u.origin.is(kind)).count() as u32;
        Tally {
            colors,
            artifact: n(Kind::Artifact),
            desert: n(Kind::Desert),
        }
    }

    /// The more the better: the mana of the kind that counts with the colors, then the colors.
    fn score(self, want: Option<Kind>, have: u8) -> (u32, u32) {
        let c = (self.colors | have).count_ones();
        match want {
            Some(Kind::Artifact) => (c + self.artifact, c),
            Some(Kind::Desert) => (c + self.desert, c),
            None => (c, self.artifact),
        }
    }
}

/// One mana that paid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Unit {
    m: ManaSource,
    /// False for a creature or artifact tapped for convoke or improvise.
    mana: bool,
    origin: Origin,
    /// Made by this one of [`Payment::inputs`]' Signets or filter lands.
    from: Option<usize>,
}

/// One payment for the spell being cast.
#[derive(Clone, Debug, PartialEq)]
struct Payment {
    card: ObjId,
    cost: ManaCost,
    /// What the Signets and filter lands used cost: mana spent on them, not on the spell.
    inputs: Vec<ManaCost>,
    units: Vec<Unit>,
    /// A Devotee turned one of the mana into this color: (the color, what the Devotee is).
    devotee: Option<(u8, Origin)>,
    /// The permanents tapped or used.
    used: Vec<ObjId>,
}

/// How a spell being cast is to be paid.
#[derive(Clone, Debug, PartialEq)]
struct Plan {
    card: ObjId,
    /// Spend mana of exactly these colors; `None`: as the automatic payment does.
    colors: Option<u8>,
    /// Don't use these.
    hidden: Vec<ObjId>,
    colors_done: bool,
    picked: Vec<ObjId>,
    picked_done: bool,
}

impl Plan {
    fn automatic(card: ObjId) -> Plan {
        Plan {
            card,
            colors: None,
            hidden: Vec::new(),
            colors_done: false,
            picked: Vec::new(),
            picked_done: false,
        }
    }
}

/// Whether mana `m` can be colorless or one of `colors`.
fn can_be(m: &ManaSource, colors: u8) -> bool {
    m.colorless || (0..5).any(|c| m.colors[c] && colors >> c & 1 == 1)
}

/// The payment tried on a copy of the game.
struct Trial {
    colors: u8,
    used: Vec<ObjId>,
}

/// A permanent as it left the battlefield.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Left {
    id: ObjId,
    zcc: u32,
    colors: [bool; 5],
    creature: bool,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cSunburstState {
    /// Some object has been a card that counts mana spent, or one with this lane's triggers.
    pub on: bool,
    /// Some object has been a card with, or that gives, one of this lane's protections.
    pub prot: bool,
    /// What was spent on each card's latest cast.
    pub spent: Vec<W4cSunburstSpent>,
    now: Vec<Payment>,
    /// Mana of any color that isn't in the pool (Food Chain, Klauth) paying for the spell being cast:
    /// how many colors it can be.
    wild: u32,
    /// How much mana that isn't in the pool, that included, is paying for it.
    apart: u32,
    devotee: Option<(u8, Origin)>,
    plan: Option<Box<Plan>>,
    /// Floating mana of other colors than the chosen ones, out of the pool while the spell is paid for.
    aside: Vec<ManaSource>,
    resume: Option<Box<StackItem>>,
    /// Solar Array's delayed triggers: (player, the Array, turn).
    next_artifact: Vec<(PlayerId, ObjId, u32)>,
    /// Sunburst given to a spell: (the spell, its zone-change count on the stack), one per instance.
    granted: Vec<(ObjId, u32)>,
    /// Floating mana from artifacts and Deserts: (player, mana, turn, step, which).
    pool: Vec<(PlayerId, ManaSource, u32, Step, Origin)>,
    /// The mana ability of one of those began: what the pool holds past this length is its mana.
    watch: Option<(PlayerId, usize, u32, Step, Origin)>,
    /// Protection from each color: (creature, its zone-change count, turn).
    each_color: Vec<(ObjId, u32, u32)>,
    left: Vec<Left>,
    /// Creatures with the "dies with a +1/+1 counter" trigger that left since the last state-based
    /// check: they see what left with them (CR 603.10a). (creature, controller, trigger, its ability).
    watchers_left: Vec<(ObjId, PlayerId, usize, Ability)>,
}

const DIES: When = When::LaneW4cSunburst(W4cSunburstWhen::YourCreatureWithPlusCounterDies);
const HITS_YOU: When = When::LaneW4cSunburst(W4cSunburstWhen::CreatureDealsCombatDamageToYou);

/// Every way to write `cost` so that each color in `want` has a pip of its own: one it has already,
/// else a generic or hybrid one turned into that color.
fn bills(cost: &ManaCost, want: u8) -> Vec<ManaCost> {
    fn go(cost: ManaCost, want: u8, from: usize, out: &mut Vec<ManaCost>) {
        if out.len() >= 64 {
            return;
        }
        let Some(c) = (from..5).find(|&c| want >> c & 1 == 1) else {
            if !out.contains(&cost) {
                out.push(cost);
            }
            return;
        };
        if cost.colored[c] > 0 {
            go(cost, want, c + 1, out);
            return;
        }
        for k in taking(&cost, c) {
            let mut k = k;
            k.colored[c] += 1;
            go(k, want, c + 1, out);
        }
    }
    let mut out = Vec::new();
    for k in cost.twobrid_options() {
        go(k, want, 0, &mut out);
    }
    out
}

/// `cost` with one pip that a mana of color `c` can pay taken off, each way: generic, then hybrid.
fn taking(cost: &ManaCost, c: usize) -> Vec<ManaCost> {
    let mut v = Vec::new();
    if cost.generic > 0 {
        let mut k = *cost;
        k.generic -= 1;
        v.push(k);
    }
    for (i, &(a, b)) in PAIRS.iter().enumerate() {
        if cost.hybrid[i] > 0 && (a == c || b == c) {
            let mut k = *cost;
            k.hybrid[i] -= 1;
            v.push(k);
        }
    }
    v
}

/// Whether `units` pay `cost` with each color in `want` made by some real mana among them.
fn fits(cost: &ManaCost, units: &[Unit], want: u8) -> bool {
    let Some(c) = (0..5).find(|&c| want >> c & 1 == 1) else {
        let plain: Vec<ManaSource> = units.iter().map(|u| u.m).collect();
        return mana::pay(cost, &plain).is_some();
    };
    let mut costs = Vec::new();
    if cost.colored[c] > 0 {
        let mut k = *cost;
        k.colored[c] -= 1;
        costs.push(k);
    }
    costs.extend(taking(cost, c));
    let mut tried: Vec<ManaSource> = Vec::new();
    for (i, u) in units.iter().enumerate() {
        if !u.mana || !u.m.colors[c] || tried.contains(&u.m) {
            continue;
        }
        tried.push(u.m);
        let mut rest = units.to_vec();
        rest.remove(i);
        if costs.iter().any(|k| fits(k, &rest, want & !(1 << c))) {
            return true;
        }
    }
    false
}

/// The most colors, with the ones in `have`, that `units`, exactly what paid `cost`, can have been.
/// The payment fixes which sources paid; the color of one that makes several is the player's choice
/// (CR 106.1b).
fn most_colors(cost: &ManaCost, units: &[Unit], have: u8) -> u8 {
    let any = units
        .iter()
        .filter(|u| u.mana)
        .flat_map(|u| (0..5).filter(move |&c| u.m.colors[c]))
        .fold(0u8, |m, c| m | 1 << c);
    let real = units.iter().filter(|u| u.mana).count() as u32;
    let mut masks: Vec<u8> = (1u8..32)
        .filter(|m| m & !any == 0 && m.count_ones() <= real)
        .collect();
    masks.sort_by_key(|m| std::cmp::Reverse((m | have).count_ones()));
    let costs = cost.twobrid_options();
    masks
        .into_iter()
        .find(|&m| costs.iter().any(|k| fits(k, units, m)))
        .unwrap_or(0)
}

/// What a payment spent, the best split between the spell and the Signets and Devotee that were paid
/// for along the way, with the colors in `have` spent already.
fn best_split(p: &Payment, want: Option<Kind>, have: u8) -> Tally {
    fn go(p: &Payment, i: usize, units: &[Unit], want: Option<Kind>, have: u8, best: &mut Option<Tally>) {
        let mut offer = |t: Tally| {
            if best.is_none_or(|b| t.score(want, have) > b.score(want, have)) {
                *best = Some(t);
            }
        };
        let Some(input) = p.inputs.get(i) else {
            let Some((c, origin)) = p.devotee else {
                offer(Tally::of(most_colors(&p.cost, units, have), units));
                return;
            };
            // One mana pays the Devotee, which makes color `c`.
            let mut cost = p.cost;
            cost.generic = cost.generic.saturating_sub(1);
            let mut tried: Vec<Unit> = Vec::new();
            for (k, u) in units.iter().enumerate() {
                if !u.mana || tried.contains(u) {
                    continue;
                }
                tried.push(*u);
                let mut rest = units.to_vec();
                rest.remove(k);
                let plain: Vec<ManaSource> = rest.iter().map(|u| u.m).collect();
                if mana::pay(&cost, &plain).is_some() {
                    let colors = most_colors(&cost, &rest, have | 1 << c) | 1 << c;
                    let mut t = Tally::of(colors, &rest);
                    t.artifact += u32::from(origin.artifact);
                    t.desert += u32::from(origin.desert);
                    offer(t);
                }
            }
            return;
        };
        if input.mana_value() == 0 {
            go(p, i + 1, units, want, have, best);
            return;
        }
        // Every input there is costs one mana.
        let mut tried: Vec<Unit> = Vec::new();
        for (k, u) in units.iter().enumerate() {
            let own = u.from.is_some_and(|f| f >= i);
            if !u.mana || own || tried.contains(u) || mana::pay(input, &[u.m]).is_none() {
                continue;
            }
            tried.push(*u);
            let mut rest = units.to_vec();
            rest.remove(k);
            go(p, i + 1, &rest, want, have, best);
        }
    }
    let mut best = None;
    go(p, 0, &p.units, want, have, &mut best);
    best.unwrap_or_else(|| Tally::of(most_colors(&p.cost, &p.units, have), &p.units))
}

fn paid_card(spell: PayFor) -> Option<ObjId> {
    match spell {
        PayFor::Spell(c) | PayFor::OmenSpell(c) => Some(c),
        PayFor::Ability(_) | PayFor::Other => None,
    }
}

impl Game {
    /// An object is now card `def` (`Game::note_def_gates`).
    pub(super) fn w4c_sunburst_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let mut on = false;
        let mut prot = false;
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            let e = &f.zones.w4c_sunburst;
            let guards = |a: &Ability| {
                a.effects.iter().any(|e| {
                    matches!(
                        e,
                        Effect::LaneW4cSunburst(W4cSunburstEffect::ProtectionFromEachColor(_))
                    )
                })
            };
            prot |= e.protection_from_multicolored
                || e.protection_from_creatures
                || f.spell.as_ref().is_some_and(guards);
            let mana_only = W4cSunburstExt {
                protection_from_multicolored: false,
                protection_from_creatures: false,
                ..*e
            };
            on |= mana_only != W4cSunburstExt::default()
                || f.triggers
                    .iter()
                    .any(|t| matches!(t.when, When::LaneW4cSunburst(_)));
        }
        self.w4c_sunburst.on |= on;
        self.w4c_sunburst.prot |= prot;
    }

    fn w4c_sunburst_ext(&self, id: ObjId) -> &W4cSunburstExt {
        &self.def_of(id).zones.w4c_sunburst
    }

    /// The permanents `p` controls with a piece `f` of this lane that works now.
    fn w4c_sunburst_with(&self, p: PlayerId, f: impl Fn(&W4cSunburstExt) -> bool) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| f(self.w4c_sunburst_ext(x)) && !self.lost_abilities(x))
            .collect()
    }

    fn w4c_sunburst_origin(&self, id: ObjId) -> Origin {
        Origin {
            artifact: self.types_of(id).artifact,
            desert: self.has_subtype(id, "Desert"),
        }
    }

    // ---- Recording what paid ----

    /// Crystalline Crawler: a source of one mana for each +1/+1 counter, no {T} (after
    /// `untapped_sources`' own).
    pub(super) fn w4c_sunburst_counter_mana(&self, p: PlayerId, out: &mut Vec<(ObjId, ManaSource)>) {
        for x in self.w4c_sunburst_with(p, |e| e.plus_counter_mana) {
            if self.activation_stopped(x) || self.abolished(p, x) {
                continue;
            }
            // Its own ability only: a "{T}: Add" that something grants it would be paid for with a
            // counter too.
            out.retain(|s| s.0 != x);
            let n = self.obj(x).counters.max(0) as usize;
            out.extend(std::iter::repeat_n((x, ManaSource::of(&crate::Color::ALL)), n));
        }
    }

    /// The mana the last artifact's mana ability added is in the pool now: notes it.
    fn w4c_sunburst_settle_pool(&mut self) {
        let now = (self.turn, self.step);
        self.w4c_sunburst.pool.retain(|e| (e.2, e.3) == now); // CR 106.4: the rest emptied
        if let Some((p, len, turn, step, origin)) = self.w4c_sunburst.watch.take() {
            if (turn, step) == now {
                let made: Vec<ManaSource> = self.players[p].pool.iter().skip(len).copied().collect();
                self.w4c_sunburst
                    .pool
                    .extend(made.into_iter().map(|m| (p, m, turn, step, origin)));
            }
        }
    }

    /// `src`'s mana ability is about to add mana to `p`'s pool.
    pub(super) fn w4c_sunburst_mana_ability(&mut self, p: PlayerId, src: ObjId) {
        self.w4c_sunburst_settle_pool();
        let origin = self.w4c_sunburst_origin(src);
        if origin.any() {
            let len = self.players[p].pool.len();
            self.w4c_sunburst.watch = Some((p, len, self.turn, self.step, origin));
        }
    }

    /// `src` is being tapped (or a counter removed from it) for mana by its player's own move.
    pub(super) fn w4c_sunburst_tapped(&mut self, p: PlayerId, src: ObjId) {
        self.w4c_sunburst_mana_ability(p, src);
        self.w4c_sunburst_used(p, &[src]);
        self.w4c_sunburst_counter_spent(src);
    }

    /// `src` makes one mana, if it's this lane's counter mana: one +1/+1 counter less. That mana goes
    /// through `counter_mana_no_tap`, which takes a charge counter for it afterwards: one is lent for
    /// that. Without its own abilities, what it makes is a "{T}: Add" it was given: it taps.
    fn w4c_sunburst_counter_spent(&mut self, src: ObjId) {
        let e = *self.w4c_sunburst_ext(src);
        if !e.plus_counter_mana && !(e.sunburst > 0 && self.def_of(src).mana_ext.counter_mana_no_tap) {
            return;
        }
        if self.lost_abilities(src) {
            if !self.obj(src).tapped {
                self.become_tapped(src);
            }
        } else if e.plus_counter_mana {
            let o = self.obj_mut(src);
            o.counters -= 1;
            o.kind_counters += 1;
        }
    }

    /// Solar Array: `used` were tapped for mana, each once.
    fn w4c_sunburst_used(&mut self, p: PlayerId, used: &[ObjId]) {
        let turn = self.turn;
        for &x in used {
            if self.w4c_sunburst_ext(x).next_artifact_spell_gains && !self.lost_abilities(x) {
                self.w4c_sunburst.next_artifact.retain(|e| e.2 == turn);
                self.w4c_sunburst.next_artifact.push((p, x, turn));
            }
        }
    }

    /// Where a floating mana like `m` of `p`'s came from, and takes it off the list. Floating mana of
    /// one kind is alike but for that: `want`'s is spent first, then what else is listed.
    fn w4c_sunburst_take_pool(&mut self, p: PlayerId, m: ManaSource, want: Option<Kind>) -> Origin {
        let pool = &mut self.w4c_sunburst.pool;
        let like = |e: &(PlayerId, ManaSource, u32, Step, Origin)| e.0 == p && e.1 == m;
        pool.iter()
            .position(|e| like(e) && want.is_some_and(|k| e.4.is(k)))
            .or_else(|| pool.iter().position(like))
            .map_or(Origin::default(), |i| pool.remove(i).4)
    }

    fn w4c_sunburst_unit(&self, id: ObjId, m: ManaSource, tapped_only: &[ObjId]) -> Unit {
        Unit {
            m,
            mana: !tapped_only.contains(&id),
            origin: self.w4c_sunburst_origin(id),
            from: None,
        }
    }

    /// The creatures and artifacts convoke and improvise can tap, which make no mana.
    fn w4c_sunburst_tapped_only(&self, p: PlayerId, exclude: Option<ObjId>, spell: PayFor) -> Vec<ObjId> {
        self.convoke_sources(p, exclude, spell)
            .into_iter()
            .map(|s| s.0)
            .collect()
    }

    /// Counters removed for mana, delayed triggers, and the payment itself if it's for a spell.
    fn w4c_sunburst_note(&mut self, p: PlayerId, spell: PayFor, mut pay: Payment) {
        for &x in &pay.used {
            self.w4c_sunburst_counter_spent(x); // `used` has it once for each mana
        }
        pay.used.sort_unstable();
        pay.used.dedup();
        self.w4c_sunburst_used(p, &pay.used);
        if paid_card(spell).is_some() {
            self.w4c_sunburst.now.push(pay);
        }
    }

    /// `paid` (indices into the pool, then `sources`) pays `cost`; `made` is what each made.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn w4c_sunburst_paid(
        &mut self,
        p: PlayerId,
        exclude: Option<ObjId>,
        spell: PayFor,
        cost: &ManaCost,
        made: &[ManaSource],
        paid: &[usize],
        sources: &[(ObjId, ManaSource)],
    ) {
        self.w4c_sunburst_settle_pool();
        let floating = self.players[p].pool.len();
        let want = paid_card(spell).and_then(|c| self.w4c_sunburst_wants(p, c));
        let tapped_only = self.w4c_sunburst_tapped_only(p, exclude, spell);
        let mut units = Vec::new();
        let mut used = Vec::new();
        for (&i, &m) in paid.iter().zip(made) {
            if i < floating {
                units.push(Unit {
                    m,
                    mana: true,
                    origin: self.w4c_sunburst_take_pool(p, m, want),
                    from: None,
                });
            } else {
                let id = sources[i - floating].0;
                units.push(self.w4c_sunburst_unit(id, m, &tapped_only));
                used.push(id);
            }
        }
        let devotee = self.w4c_sunburst.devotee.take();
        let pay = Payment {
            card: paid_card(spell).unwrap_or(ObjId(0)),
            cost: *cost,
            inputs: Vec::new(),
            units,
            devotee,
            used,
        };
        self.w4c_sunburst_note(p, spell, pay);
    }

    /// `paid` (indices into `all`: the pool, the sources, then what the Signets and filter lands
    /// `filters` made) pays `cost` and the filters' own costs (`Game::paid_mana_plan`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn w4c_sunburst_paid_filtered(
        &mut self,
        p: PlayerId,
        exclude: Option<ObjId>,
        spell: PayFor,
        cost: &ManaCost,
        filters: &[ObjId],
        all: &[(Option<ObjId>, ManaSource)],
        paid: &[usize],
    ) {
        self.w4c_sunburst_settle_pool();
        self.w4c_sunburst.devotee = None;
        let floating = self.players[p].pool.len();
        let want = paid_card(spell).and_then(|c| self.w4c_sunburst_wants(p, c));
        let tapped_only = self.w4c_sunburst_tapped_only(p, exclude, spell);
        // Which filter made each of the last entries of `all`, in the order the plan added them.
        let mut inputs = Vec::new();
        let mut made_by: Vec<usize> = Vec::new();
        for (k, &f) in filters.iter().enumerate() {
            let (input, mut outputs) = self.def_of(f).paid_mana.expect("a two-mana source");
            if self.grpd.on && self.def_of(f).gr_pd.commander_identity_mana {
                outputs = [self.grpd_palace_output(p), ManaSource::default()];
            }
            inputs.push(input);
            let n = outputs
                .iter()
                .filter(|m| m.colorless || m.colors.iter().any(|&c| c))
                .count();
            made_by.extend(std::iter::repeat_n(k, n));
        }
        let first_made = all.len() - made_by.len();
        let mut units = Vec::new();
        let mut used = filters.to_vec();
        for &i in paid {
            let (id, m) = all[i];
            let unit = match id {
                _ if i < floating => Unit {
                    m,
                    mana: true,
                    origin: self.w4c_sunburst_take_pool(p, m, want),
                    from: None,
                },
                Some(id) => {
                    used.push(id);
                    self.w4c_sunburst_unit(id, m, &tapped_only)
                }
                None => {
                    let k = made_by[i - first_made];
                    Unit {
                        from: Some(k),
                        ..self.w4c_sunburst_unit(filters[k], m, &[])
                    }
                }
            };
            units.push(unit);
        }
        // What the bill didn't need floats.
        let (turn, step) = (self.turn, self.step);
        for (i, &k) in (first_made..).zip(&made_by) {
            let origin = self.w4c_sunburst_origin(filters[k]);
            if !paid.contains(&i) && origin.any() {
                self.w4c_sunburst.pool.push((p, all[i].1, turn, step, origin));
            }
        }
        let pay = Payment {
            card: paid_card(spell).unwrap_or(ObjId(0)),
            cost: *cost,
            inputs,
            units,
            devotee: None,
            used,
        };
        self.w4c_sunburst_note(p, spell, pay);
    }

    /// Mana that may pay only for some things (game/restricted_mana.rs) paid what's missing from
    /// `after` of what `cost` leaves once other mana of its own kind has paid; `amounts` of each.
    pub(super) fn w4c_sunburst_restricted(
        &mut self,
        p: PlayerId,
        spell: PayFor,
        cost: &ManaCost,
        after: &ManaCost,
        amounts: &[u32],
    ) {
        let Some(card) = paid_card(spell) else { return };
        let (before, ..) = self.after_creature_mana(p, cost, spell);
        let mut paid = ManaCost {
            generic: before.generic - after.generic,
            ..ManaCost::default()
        };
        for (c, pips) in paid.colored.iter_mut().enumerate() {
            // A {2/R} pip it pays, it pays with {R}.
            *pips = before.colored[c] - after.colored[c] + before.twobrid[c] - after.twobrid[c];
        }
        for (i, pips) in paid.hybrid.iter_mut().enumerate() {
            *pips = before.hybrid[i] - after.hybrid[i];
        }
        let mut units = Vec::new();
        for (e, &n) in self.rmana.pool.iter().zip(amounts) {
            let unit = Unit {
                m: ManaSource {
                    colors: e.2,
                    colorless: false,
                },
                mana: true,
                origin: Origin::default(),
                from: None,
            };
            units.extend(std::iter::repeat_n(unit, n as usize));
        }
        if !units.is_empty() {
            self.w4c_sunburst.now.push(Payment {
                card,
                cost: paid,
                inputs: Vec::new(),
                units,
                devotee: None,
                used: Vec::new(),
            });
        }
    }

    /// The colors its caster chose to spend on `card`, being cast.
    fn w4c_sunburst_chosen(&self, card: ObjId) -> Option<u8> {
        let plan = self.w4c_sunburst.plan.as_ref()?;
        plan.colors.filter(|_| plan.card == card)
    }

    /// What has been spent on `card` by the payments noted so far.
    fn w4c_sunburst_total(&self, p: PlayerId, card: ObjId, pools: u8) -> W4cSunburstSpent {
        let want = self.w4c_sunburst_wants(p, card);
        let only = self.w4c_sunburst_chosen(card);
        let mut colors = pools;
        let (mut artifact, mut desert) = (0, 0);
        let mut total = self.w4c_sunburst.apart;
        // Mana kept apart from the pool is noted first and is the most flexible: it's counted last.
        for pay in self.w4c_sunburst.now.iter().rev().filter(|e| e.card == card) {
            let mut pay = pay.clone();
            for u in pay.units.iter_mut().filter(|u| u.mana) {
                // A source that makes several colors made a chosen one.
                if let Some(only) = only.filter(|&o| can_be(&u.m, o)) {
                    for (c, makes) in u.m.colors.iter_mut().enumerate() {
                        *makes &= only >> c & 1 == 1;
                    }
                }
            }
            let t = best_split(&pay, want, colors);
            colors |= t.colors;
            artifact += t.artifact;
            desert += t.desert;
            // What went into a Signet wasn't spent on the spell; what came out was.
            let real = pay.units.iter().filter(|u| u.mana).count() as u32;
            let inputs: u32 = pay.inputs.iter().map(|i| i.mana_value()).sum();
            total += real.saturating_sub(inputs);
        }
        for _ in 0..self.w4c_sunburst.wild {
            let missing = |of: u8| (0..5).find(|c| of >> c & 1 == 1 && colors >> c & 1 == 0);
            let c = match only {
                Some(only) if only != 0 => missing(only),
                _ => missing(31),
            };
            colors |= c.map_or(0, |c| 1 << c);
        }
        W4cSunburstSpent {
            card,
            zcc: self.obj(card).zcc,
            colors,
            artifact,
            desert,
            total,
        }
    }

    /// `card`'s costs are paid: keeps what was spent. `pools`: the colors of mana from pools of its
    /// own kind (`Game::spent_mana`).
    pub(super) fn w4c_sunburst_record(&mut self, p: PlayerId, card: ObjId) {
        let pools = self
            .spent_mana
            .iter()
            .find(|e| e.0 == card)
            .map_or(0, |e| (e.1).1);
        let spent = self.w4c_sunburst_total(p, card, pools);
        let aside = std::mem::take(&mut self.w4c_sunburst.aside);
        self.players[p].pool.extend(aside);
        let s = &mut self.w4c_sunburst;
        s.now.clear();
        s.wild = 0;
        s.apart = 0;
        s.plan = None;
        s.spent.retain(|e| e.card != card);
        s.spent.push(spent);
    }

    /// What was spent on the spell `card` is or, with `entered`, was as it became this permanent.
    pub fn w4c_sunburst_spent_on(&self, card: ObjId, entered: bool) -> Option<W4cSunburstSpent> {
        let zcc = self.obj(card).zcc;
        self.w4c_sunburst
            .spent
            .iter()
            .copied()
            .find(|e| e.card == card && e.zcc + u32::from(entered) == zcc)
    }

    /// What was spent on the spell that `item` is, or on the spell that became the permanent whose
    /// ability `item` is. `None` for a copy, which wasn't cast (CR 707.10), and for what never was a
    /// spell.
    pub fn w4c_sunburst_spent_by(&self, item: &StackItem) -> Option<W4cSunburstSpent> {
        if item.kind == StackKind::SpellCopy {
            return None;
        }
        let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
        self.w4c_sunburst
            .spent
            .iter()
            .copied()
            .find(|e| e.card == item.source && (e.zcc == zcc || e.zcc + 1 == zcc))
    }

    // ---- The payer's side of a choice ----

    /// The cost to pay, with the chosen colors as pips of their own if there's a choice and it can
    /// still be paid. `chain` and `any`: mana of any one color and of any colors already paying
    /// (Food Chain, Klauth); `known`: how much of known colors or none is (Somberwald Sage, Titans'
    /// Nest).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn w4c_sunburst_bill(
        &mut self,
        p: PlayerId,
        cost: &ManaCost,
        exclude: Option<ObjId>,
        spell: PayFor,
        chain: u32,
        any: u32,
        known: u32,
    ) -> ManaCost {
        let card = paid_card(spell);
        if card.is_some() {
            self.w4c_sunburst.wild += chain.min(1) + any;
            self.w4c_sunburst.apart += chain + any + known;
        }
        let chosen = card.and_then(|c| self.w4c_sunburst_chosen(c));
        if let Some(only) = chosen {
            let pool = std::mem::take(&mut self.players[p].pool);
            let (keep, aside): (Vec<_>, Vec<_>) = pool.into_iter().partition(|m| can_be(m, only));
            self.players[p].pool = keep;
            self.w4c_sunburst.aside.extend(aside);
        }
        let mask = chosen.unwrap_or(0) & !self.spent_mana_now.1;
        let bill = bills(cost, mask)
            .into_iter()
            .filter(|_| mask != 0)
            .find(|k| self.can_pay_mana(p, k, exclude, spell))
            .unwrap_or(*cost);
        self.w4c_sunburst.devotee = None;
        if !self.can_pay_direct(p, &bill, exclude, spell) {
            if let Some((d, fixed)) = self.devotee_fix(p, &bill, exclude, spell) {
                let c = (0..5).find(|&c| fixed.colored[c] < bill.colored[c]).unwrap_or(0);
                self.w4c_sunburst.devotee = Some((c as u8, self.w4c_sunburst_origin(d)));
            }
        }
        bill
    }

    /// Leaves the sources a choice set aside out of a payment.
    pub(super) fn w4c_sunburst_hide(&self, sources: &mut Vec<(ObjId, ManaSource)>, spell: PayFor) {
        if let Some(plan) = &self.w4c_sunburst.plan {
            if Some(plan.card) == paid_card(spell) {
                sources.retain(|s| !plan.hidden.contains(&s.0));
            }
        }
    }

    // ---- Asking ----

    /// A Coin of Mastery `p` controls would count artifact mana spent on `card`.
    fn w4c_sunburst_coin(&self, p: PlayerId, card: ObjId) -> bool {
        self.types_of(card).creature
            && !self
                .w4c_sunburst_with(p, |e| e.counters_for_artifact_mana)
                .is_empty()
    }

    /// The kind of source something counts the mana of, if `p` casts `card`.
    fn w4c_sunburst_wants(&self, p: PlayerId, card: ObjId) -> Option<Kind> {
        if self.w4c_sunburst_coin(p, card) {
            Some(Kind::Artifact)
        } else if self.w4c_sunburst_ext(card).counts_desert_mana {
            Some(Kind::Desert)
        } else {
            None
        }
    }

    /// Whether the number of colors spent on the spell `item` matters to something now.
    fn w4c_sunburst_colors_matter(&self, item: &StackItem) -> bool {
        let (p, card) = (item.controller, item.source);
        if item.mode == Some(OMEN_MODE) || (item.alt && self.def_of(card).morph.is_some()) {
            return false;
        }
        let e = self.w4c_sunburst_ext(card);
        let t = self.types_of(card);
        e.sunburst > 0
            || e.converge
            || e.converge_counters
            || (t.artifact
                && self
                    .w4c_sunburst
                    .next_artifact
                    .iter()
                    .any(|n| n.0 == p && n.2 == self.turn))
            || (t.artifact
                && t.creature
                && !self
                    .w4c_sunburst_with(p, |e| e.artifact_creature_spells_gain)
                    .is_empty())
    }

    /// What the mana of the spell `item` costs, what can't pay for it, and what it's for, as
    /// `finish_cast` pays them.
    fn w4c_sunburst_price(&self, item: &StackItem) -> (ManaCost, Option<ObjId>, PayFor) {
        let card = item.source;
        let mode = CastMode {
            x: item.x,
            alt: item.alt,
            kicked: item.kicked,
            flashback: item.flashback,
            extra: item.extra,
            mode: item.mode,
        };
        let cost = self.spell_cost(item.controller, card, mode, &item.targets);
        let exclude = self.harmonize_creature(card, mode);
        (cost, exclude, pay_for_spell(card, item.mode))
    }

    /// Pays for `item` by `plan` on a copy of the game: what that spends, or `None` if it can't.
    fn w4c_sunburst_try(&self, item: &StackItem, plan: &Plan) -> Option<Trial> {
        let p = item.controller;
        let (cost, exclude, spell) = self.w4c_sunburst_price(item);
        let mut g = self.clone();
        // A payment that fails says so instead of panicking while there's something to roll back to.
        let blank = Game::empty(self.defs.clone(), 0, 0);
        g.cast_snapshot = Some((Box::new(blank), Action::PassPriority));
        g.cast_guard = true;
        g.fail_next_payment = false;
        g.w4c_sunburst.plan = Some(Box::new(plan.clone()));
        g.w4c_sunburst.now.clear();
        g.w4c_sunburst.wild = 0;
        g.w4c_sunburst.apart = 0;
        g.spent_mana_now = (Vec::new(), 0);
        if !g.can_pay_for(p, &cost, exclude, spell) {
            return None;
        }
        g.pay_mana_for(p, &cost, exclude, spell);
        if g.pay_failed.is_some() {
            return None;
        }
        let used = g
            .w4c_sunburst
            .now
            .iter()
            .flat_map(|e| e.used.iter().copied())
            .collect();
        // Counted with the permanents there were as it was paid (a Coin of Mastery stays one).
        let mut before = self.clone();
        before.w4c_sunburst.now = std::mem::take(&mut g.w4c_sunburst.now);
        before.w4c_sunburst.wild = g.w4c_sunburst.wild;
        before.w4c_sunburst.plan = Some(Box::new(plan.clone()));
        let colors = before
            .w4c_sunburst_total(p, item.source, g.spent_mana_now.1)
            .colors;
        Some(Trial { colors, used })
    }

    /// The payment that spends exactly `colors`, with nothing convoked if that's what it takes. It has
    /// been tried: it pays.
    fn w4c_sunburst_color_plan(&self, item: &StackItem, colors: u8) -> Option<Plan> {
        let p = item.controller;
        let (_, exclude, spell) = self.w4c_sunburst_price(item);
        let tapped_only = self.w4c_sunburst_tapped_only(p, exclude, spell);
        let mut plan = Plan {
            colors: Some(colors),
            colors_done: true,
            hidden: self
                .payment_sources(p, exclude, spell)
                .into_iter()
                .filter(|(id, m)| !tapped_only.contains(id) && !can_be(m, colors))
                .map(|s| s.0)
                .collect(),
            ..Plan::automatic(item.source)
        };
        let exact = |plan: &Plan| {
            self.w4c_sunburst_try(item, plan)
                .is_some_and(|t| t.colors == colors)
        };
        if exact(&plan) {
            return Some(plan);
        }
        plan.hidden.extend(&tapped_only);
        (!tapped_only.is_empty() && exact(&plan)).then_some(plan)
    }

    /// If `item` could be paid for with more or fewer colors than the automatic payment spends: that
    /// payment's colors, then each set of another size that can be spent.
    fn w4c_sunburst_color_sets(&self, item: &StackItem) -> Vec<u8> {
        let Some(auto) = self.w4c_sunburst_try(item, &Plan::automatic(item.source)) else {
            return Vec::new();
        };
        let array = self.types_of(item.source).artifact
            && auto
                .used
                .iter()
                .any(|&x| self.w4c_sunburst_ext(x).next_artifact_spell_gains);
        if !array && !self.w4c_sunburst_colors_matter(item) {
            return Vec::new();
        }
        let (cost, exclude, spell) = self.w4c_sunburst_price(item);
        let p = item.controller;
        let any = self
            .payment_sources(p, exclude, spell)
            .iter()
            .map(|s| s.1)
            .chain(self.players[p].pool.iter().copied())
            .chain(
                self.permanents(p)
                    .filter_map(|x| self.def_of(x).paid_mana)
                    .flat_map(|m| m.1),
            )
            .chain(
                self.permanents(p)
                    .filter_map(|x| self.def_of(x).filter_mana)
                    .map(|colors| ManaSource {
                        colors,
                        colorless: false,
                    }),
            )
            .flat_map(|m| (0..5).filter(move |&c| m.colors[c]))
            .fold(auto.colors, |m, c| m | 1 << c);
        let most = cost.mana_value().min(5);
        let size = auto.colors.count_ones();
        let mut sets: Vec<u8> = (0u8..32)
            .filter(|m| m & !any == 0 && m.count_ones() <= most && m.count_ones() != size)
            .filter(|&m| self.w4c_sunburst_color_plan(item, m).is_some())
            .collect();
        if !sets.is_empty() {
            sets.sort_by_key(|m| (std::cmp::Reverse(m.count_ones()), *m));
            sets.insert(0, auto.colors);
        }
        sets
    }

    /// `plan`, with every source set aside that isn't needed once mana from `picked` pays: other
    /// permanents' first, then others of the kind that counts.
    fn w4c_sunburst_forced(&self, item: &StackItem, plan: &Plan, picked: &[ObjId]) -> Plan {
        let p = item.controller;
        let want = self.w4c_sunburst_wants(p, item.source);
        let (cost, exclude, spell) = self.w4c_sunburst_price(item);
        let (cost, ..) = self.after_creature_mana(p, &cost, spell);
        let bills = bills(&cost, plan.colors.unwrap_or(0));
        let spendable = |m: &ManaSource| plan.colors.is_none_or(|c| can_be(m, c));
        let floating = self.players[p]
            .pool
            .iter()
            .filter(|m| spendable(m))
            .map(|&m| (None, m));
        let sources: Vec<(Option<ObjId>, ManaSource)> = floating
            .chain(
                self.payment_sources(p, exclude, spell)
                    .into_iter()
                    .map(|(id, m)| (Some(id), m)),
            )
            .collect();
        let mut others: Vec<(bool, std::cmp::Reverse<usize>, ObjId)> = sources
            .iter()
            .filter_map(|&(id, m)| {
                let id = id.filter(|id| !picked.contains(id) && !plan.hidden.contains(id))?;
                let breadth = m.colors.iter().filter(|&&c| c).count() + usize::from(m.colorless);
                let counts = want.is_some_and(|k| self.w4c_sunburst_origin(id).is(k));
                Some((counts, std::cmp::Reverse(breadth), id))
            })
            .collect();
        others.sort_unstable();
        others.dedup_by_key(|o| o.2);
        let mut plan = Plan {
            picked: picked.to_vec(),
            ..plan.clone()
        };
        let direct = |hidden: &[ObjId]| {
            let left: Vec<ManaSource> = sources
                .iter()
                .filter(|s| s.0.is_none_or(|id| !hidden.contains(&id)))
                .map(|s| s.1)
                .collect();
            bills.iter().any(|k| mana::pay(k, &left).is_some())
        };
        let filtered = picked.iter().any(|&x| self.def_of(x).paid_mana.is_some());
        if !filtered && direct(&plan.hidden) {
            for (_, _, id) in others {
                plan.hidden.push(id);
                if !direct(&plan.hidden) {
                    plan.hidden.pop();
                }
            }
            return plan;
        }
        // Signets or a Devotee are needed: ask the payer.
        let mut g = self.clone();
        for (_, _, id) in others {
            plan.hidden.push(id);
            g.w4c_sunburst.plan = Some(Box::new(plan.clone()));
            if !bills.iter().any(|k| g.can_pay_mana(p, k, exclude, spell)) {
                plan.hidden.pop();
            }
        }
        plan
    }

    /// The sources of this kind whose mana could pay for `item` besides `plan.picked`'s, if one of them
    /// would otherwise go unused.
    fn w4c_sunburst_kind_options(&self, item: &StackItem, plan: &Plan, kind: Kind) -> Vec<ObjId> {
        let p = item.controller;
        let (_, exclude, spell) = self.w4c_sunburst_price(item);
        let Some(now) = self.w4c_sunburst_try(item, plan) else {
            return Vec::new();
        };
        let tapped_only = self.w4c_sunburst_tapped_only(p, exclude, spell);
        let mut all: Vec<ObjId> =
            self.payment_sources(p, exclude, spell)
                .into_iter()
                .map(|s| s.0)
                .filter(|x| !tapped_only.contains(x))
                .chain(self.permanents(p).filter(|&x| {
                    self.def_of(x).paid_mana.is_some() && !self.obj(x).tapped && Some(x) != exclude
                }))
                .filter(|&x| self.w4c_sunburst_origin(x).is(kind) && !plan.picked.contains(&x))
                .collect();
        all.sort_unstable();
        all.dedup();
        all.retain(|&x| {
            let mut picked = plan.picked.clone();
            picked.push(x);
            let forced = self.w4c_sunburst_forced(item, plan, &picked);
            self.w4c_sunburst_try(item, &forced)
                .is_some_and(|t| picked.iter().all(|x| t.used.contains(x)))
        });
        if all.iter().all(|x| now.used.contains(x)) {
            all.clear();
        }
        all
    }

    /// As a spell's costs are about to be paid (`finish_cast`): asks which colors, then which
    /// artifacts' or Deserts' mana, to spend, when it matters and could differ from the automatic
    /// payment. True if it asked (`finish_cast` resumes once it's answered).
    pub(super) fn w4c_sunburst_ask(&mut self, item: &StackItem) -> bool {
        self.w4c_sunburst.now.clear();
        self.w4c_sunburst.wild = 0;
        self.w4c_sunburst.apart = 0;
        let (p, card) = (item.controller, item.source);
        let mode = CastMode {
            alt: item.alt,
            flashback: item.flashback,
            extra: item.extra,
            ..CastMode::default()
        };
        if self.alt_ext_tapping(card, mode).is_some() {
            return false; // its creatures are tapped before its mana is paid
        }
        self.w4c_sunburst_settle_pool();
        let mut plan = match self.w4c_sunburst.plan.take() {
            Some(plan) if plan.card == card => *plan,
            _ => Plan::automatic(card),
        };
        let mut ask = None;
        if !plan.colors_done {
            plan.colors_done = true;
            let sets = self.w4c_sunburst_color_sets(item);
            if !sets.is_empty() {
                ask = Some(W4cSunburstAsk::Colors { sets });
            }
        }
        let want = self
            .w4c_sunburst_wants(p, card)
            .filter(|_| ask.is_none() && !plan.picked_done);
        if let Some(kind) = want {
            let floats = self.w4c_sunburst.pool.iter().any(|e| e.0 == p && e.4.is(kind));
            if plan.picked.is_empty() && floats {
                plan = self.w4c_sunburst_forced(item, &plan, &[]); // floating mana first
            }
            let options = self.w4c_sunburst_kind_options(item, &plan, kind);
            let chosen = plan.picked.clone();
            ask = match kind {
                _ if options.is_empty() => {
                    plan.picked_done = true;
                    None
                }
                Kind::Artifact => Some(W4cSunburstAsk::Artifacts { chosen, options }),
                Kind::Desert => Some(W4cSunburstAsk::Deserts { chosen, options }),
            };
        }
        self.w4c_sunburst.plan = Some(Box::new(plan));
        let Some(ask) = ask else { return false };
        self.w4c_sunburst.resume = Some(Box::new(item.clone()));
        self.ask(
            p,
            Decision::LaneW4cSunburst {
                card,
                ask: Box::new(ask),
            },
        );
        true
    }

    pub(super) fn w4c_sunburst_legal(ask: &W4cSunburstAsk) -> Vec<Action> {
        match ask {
            W4cSunburstAsk::Colors { sets } => (0..sets.len() as u8).map(Action::Mode).collect(),
            W4cSunburstAsk::Artifacts { options, .. } | W4cSunburstAsk::Deserts { options, .. } => options
                .iter()
                .copied()
                .map(Action::Pick)
                .chain([Action::No])
                .collect(),
        }
    }

    /// `Decision::LaneW4cSunburst` answered: the cast goes on.
    pub(super) fn w4c_sunburst_answered(&mut self, ask: W4cSunburstAsk, a: Action) {
        let item = *self.w4c_sunburst.resume.take().expect("a spell being paid for");
        let mut plan = *self.w4c_sunburst.plan.take().expect("its payment");
        match (ask, a) {
            (W4cSunburstAsk::Colors { sets }, Action::Mode(i)) => {
                let set = sets.get(i as usize).filter(|_| i > 0);
                if let Some(chosen) = set.and_then(|&c| self.w4c_sunburst_color_plan(&item, c)) {
                    plan = chosen;
                }
            }
            (W4cSunburstAsk::Artifacts { .. } | W4cSunburstAsk::Deserts { .. }, Action::Pick(x)) => {
                let mut picked = plan.picked.clone();
                picked.push(x);
                plan = self.w4c_sunburst_forced(&item, &plan, &picked);
            }
            (W4cSunburstAsk::Artifacts { .. } | W4cSunburstAsk::Deserts { .. }, _) => plan.picked_done = true,
            (ask @ W4cSunburstAsk::Colors { .. }, _) => {
                unreachable!("only a mode answers {ask:?}")
            }
        }
        self.w4c_sunburst.plan = Some(Box::new(plan));
        self.finish_cast(item);
    }

    // ---- Cast, resolving, entering ----

    /// The trigger of `src` that gives a spell sunburst.
    fn w4c_sunburst_grant_trigger(&self, src: ObjId) -> Option<usize> {
        let grant = Effect::LaneW4cSunburst(W4cSunburstEffect::GrantSunburst);
        self.def_of(src)
            .triggers
            .iter()
            .position(|t| t.ability.effects.contains(&grant))
    }

    /// `p` cast `card`: Lux Artillery's trigger, and each Solar Array's delayed one.
    pub(super) fn w4c_sunburst_cast(&mut self, p: PlayerId, card: ObjId) {
        let t = self.types_of(card);
        if !t.artifact {
            return;
        }
        let turn = self.turn;
        let mut sources: Vec<ObjId> = Vec::new();
        self.w4c_sunburst.next_artifact.retain(|&(q, src, n)| {
            let now = q == p && n == turn;
            if now {
                sources.push(src);
            }
            n == turn && !now
        });
        if t.creature {
            sources.extend(self.w4c_sunburst_with(p, |e| e.artifact_creature_spells_gain));
        }
        let zcc = self.obj(card).zcc as i32;
        for src in sources {
            if let Some(n) = self.w4c_sunburst_grant_trigger(src) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(card),
                    amount: zcc,
                    ..Game::casting(src, p)
                });
            }
        }
    }

    /// `id` is entering: the counters it enters with for the mana spent on it.
    pub(super) fn w4c_sunburst_entered(&mut self, id: ObjId, from: Zone) {
        let zcc = self.obj(id).zcc;
        let granted = self
            .w4c_sunburst
            .granted
            .iter()
            .filter(|e| e.0 == id && e.1 + 1 == zcc)
            .count() as i32;
        self.w4c_sunburst.granted.retain(|e| e.0 != id);
        if from != Zone::Stack {
            return; // CR 702.44b
        }
        let Some(spent) = self.w4c_sunburst_spent_on(id, true) else {
            return;
        };
        let e = if self.obj(id).face_down {
            W4cSunburstExt::default()
        } else {
            *self.w4c_sunburst_ext(id)
        };
        let colors = spent.colors.count_ones() as i32;
        let sunburst = (e.sunburst as i32 + granted) * colors;
        // CR 702.44a: a creature "ignoring any type-changing effects".
        let creature = self.def_of(id).types.creature;
        let controller = self.obj(id).controller;
        let coins = if self.types_of(id).creature {
            self.w4c_sunburst_with(controller, |e| e.counters_for_artifact_mana)
                .into_iter()
                .filter(|&x| x != id)
                .count() as i32
        } else {
            0
        };
        let mut plus = coins * spent.artifact as i32;
        if e.converge_counters {
            plus += colors;
        }
        if creature {
            plus += sunburst;
        } else if sunburst > 0 && !self.cant_have_counters(id) {
            let n = self.vorinclex_scale(controller, sunburst * self.doubling(controller));
            self.obj_mut(id).kind_counters += n; // charge counters
            self.counters_placed(controller, n);
            self.counter_put_on(id);
        }
        if plus > 0 {
            self.enter_add_counters(id, plus);
        }
    }

    /// Counters of every kind on `id`.
    fn w4c_sunburst_counters_on(&self, id: ObjId) -> i32 {
        const KEYWORDS: [Keywords; 12] = [
            Keywords::FLYING,
            Keywords::FIRST_STRIKE,
            Keywords::DOUBLE_STRIKE,
            Keywords::DEATHTOUCH,
            Keywords::HASTE,
            Keywords::HEXPROOF,
            Keywords::INDESTRUCTIBLE,
            Keywords::LIFELINK,
            Keywords::MENACE,
            Keywords::REACH,
            Keywords::TRAMPLE,
            Keywords::VIGILANCE,
        ];
        let o = self.obj(id);
        let t = self.types_of(id);
        let loyalty = if t.planeswalker { o.loyalty } else { 0 };
        let defense = if t.battle { o.defense } else { 0 };
        let many: i32 = [
            o.counters.abs(),
            o.stun,
            o.incubation,
            o.soul,
            o.revival,
            o.fellowship,
            o.bait,
            o.quest,
            o.kind_counters,
            o.slime,
            loyalty,
            defense,
        ]
        .iter()
        .map(|&n| n.max(0))
        .sum();
        let few = o.lore as i32 + o.time_counters as i32 + o.shield_counters as i32;
        let single = [o.finality, o.decayed, o.corpse_counter, o.void_counter]
            .iter()
            .filter(|&&b| b)
            .count() as i32;
        let keywords = KEYWORDS.iter().filter(|&&k| o.keyword_counters.has(k)).count() as i32;
        many + few + single + keywords
    }

    pub(super) fn w4c_sunburst_condition(&self, c: W4cSunburstCondition, p: PlayerId) -> bool {
        match c {
            W4cSunburstCondition::CountersAmongArtifactsAndCreaturesAtLeast(n) => {
                let total: i32 = self
                    .permanents(p)
                    .filter(|&x| {
                        let t = self.types_of(x);
                        t.artifact || t.creature
                    })
                    .map(|x| self.w4c_sunburst_counters_on(x))
                    .sum();
                total >= n as i32
            }
        }
    }

    pub(super) fn w4c_sunburst_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cSunburstEffect) {
        let p = item.controller;
        match e {
            W4cSunburstEffect::GrantSunburst => {
                if let Some(card) = item.extra {
                    let o = self.obj(card);
                    if o.zone == Zone::Stack && o.zcc as i32 == item.amount {
                        let zcc = o.zcc;
                        self.w4c_sunburst.granted.push((card, zcc));
                    }
                }
            }
            W4cSunburstEffect::DestroyThatCreature => {
                if let Some(c) = item.extra {
                    let o = self.obj(c);
                    if o.zone == Zone::Battlefield && o.zcc as i32 == item.amount {
                        self.destroy(c);
                    }
                }
            }
            W4cSunburstEffect::DamageEachCreaturePerColor => {
                let colors = self.w4c_sunburst_spent_by(item).map_or(0, |e| e.colors);
                let all: Vec<ObjId> = self.battlefield.clone();
                for c in all.into_iter().filter(|_| colors != 0) {
                    if self.obj(c).zone == Zone::Battlefield && self.types_of(c).creature {
                        self.deal_damage(item.source, Target::Object(c), colors.count_ones() as i32);
                    }
                }
            }
            W4cSunburstEffect::ProtectionFromEachColor(slot) => {
                let who: Vec<ObjId> = match slot {
                    Some(n) => Game::slot_object(item, legal, n).into_iter().collect(),
                    None => self.creatures(p).collect(),
                };
                let turn = self.turn;
                self.w4c_sunburst.prot = true;
                self.w4c_sunburst.each_color.retain(|g| g.2 == turn);
                for c in who {
                    if self.obj(c).zone == Zone::Battlefield {
                        let zcc = self.obj(c).zcc;
                        self.w4c_sunburst.each_color.push((c, zcc, turn));
                    }
                }
            }
        }
    }

    // ---- Triggers ----

    /// A state-based check begins: what left before it left earlier.
    pub(super) fn w4c_sunburst_new_event(&mut self) {
        self.w4c_sunburst.watchers_left.clear();
    }

    /// Creature `id` died, last controlled by `p`.
    pub(super) fn w4c_sunburst_died(&mut self, id: ObjId, p: PlayerId) {
        if self.obj(id).last_counters.0 <= 0 {
            return;
        }
        self.fire(p, DIES, Some(id));
        for (src, q, n, ability) in self.w4c_sunburst.watchers_left.clone() {
            if q != p || self.obj(src).zone == Zone::Battlefield {
                continue;
            }
            let zcc = self.obj(src).zcc;
            if self.def_of(src).triggers.get(n).is_none_or(|t| t.when != DIES) {
                // It was a copy, and its card doesn't have the ability (`Game::ability_of`).
                self.trigger_snapshots.retain(|e| !(e.0 == src && e.2 == n));
                self.trigger_snapshots.push((src, zcc, n, ability));
            }
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                source_zcc: Some(zcc),
                ..Game::casting(src, q)
            });
        }
    }

    /// Creature `source` dealt combat damage to `p`.
    pub(super) fn w4c_sunburst_hit(&mut self, p: PlayerId, source: ObjId) {
        let before = self.triggered.len();
        self.fire(p, HITS_YOU, None);
        let zcc = self.obj(source).zcc as i32;
        for t in &mut self.triggered[before..] {
            t.extra = Some(source);
            t.amount = zcc;
        }
    }

    /// `id` is about to leave the battlefield: what it was (CR 608.2h, 603.10a).
    pub(super) fn w4c_sunburst_leaving(&mut self, id: ObjId) {
        if self.w4c_sunburst.prot {
            let left = Left {
                id,
                zcc: self.obj(id).zcc,
                colors: self.colors_of(id),
                creature: self.types_of(id).creature,
            };
            self.w4c_sunburst.left.retain(|e| e.id != id);
            self.w4c_sunburst.left.push(left);
        }
        if self.w4c_sunburst.on && !self.lost_abilities(id) {
            let q = self.obj(id).controller;
            let mine: Vec<(usize, Ability)> = self
                .def_of(id)
                .triggers
                .iter()
                .enumerate()
                .filter(|(_, t)| t.when == DIES)
                .map(|(n, t)| (n, t.ability.clone()))
                .collect();
            for (n, ability) in mine {
                self.w4c_sunburst.watchers_left.push((id, q, n, ability));
            }
        }
    }

    // ---- Protection ----

    /// `source`'s colors and whether it's a creature: now, or as it last was if the ability or damage
    /// comes from a permanent that has left (CR 608.2h).
    fn w4c_sunburst_look(&self, source: ObjId) -> ([bool; 5], bool) {
        let o = self.obj(source);
        let from = self
            .resolving
            .as_ref()
            .filter(|r| r.item.source == source)
            .and_then(|r| r.item.source_zcc);
        let zcc = match from {
            Some(z) if z != o.zcc => Some(z),
            Some(_) => None,
            // A trigger choosing its targets after its source left.
            None if !matches!(o.zone, Zone::Battlefield | Zone::Stack) => o.zcc.checked_sub(1),
            None => None,
        };
        let left = zcc.and_then(|z| {
            self.w4c_sunburst
                .left
                .iter()
                // (A token has changed zones once more by the time it has ceased to exist.)
                .find(|e| e.id == source && (e.zcc == z || o.zone == Zone::Gone))
        });
        match left {
            Some(e) => (e.colors, e.creature),
            None => (self.colors_of(source), self.types_of(source).creature),
        }
    }

    /// Whether one of this lane's protections of `id` covers `source` (CR 702.16).
    pub(super) fn w4c_sunburst_protected(&self, id: ObjId, source: ObjId) -> bool {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return false;
        }
        let e = self.w4c_sunburst_ext(id);
        let own = (e.protection_from_multicolored || e.protection_from_creatures) && !self.lost_abilities(id);
        let each = self
            .w4c_sunburst
            .each_color
            .iter()
            .any(|g| *g == (id, o.zcc, self.turn));
        if !own && !each {
            return false;
        }
        let (colors, creature) = self.w4c_sunburst_look(source);
        let n = colors.iter().filter(|&&c| c).count();
        (own && e.protection_from_multicolored && n >= 2)
            || (own && e.protection_from_creatures && creature)
            || (each && n >= 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::CardDef;
    use crate::Color::{self, *};

    fn unit(colors: &[Color]) -> Unit {
        Unit {
            m: ManaSource::of(colors),
            mana: true,
            origin: Origin::default(),
            from: None,
        }
    }

    fn colorless() -> Unit {
        let mut u = unit(&[]);
        u.m.colorless = true;
        u
    }

    /// The colors and the artifact mana.
    fn split(p: &Payment) -> (u8, u32) {
        let t = best_split(p, None, 0);
        (t.colors, t.artifact)
    }

    fn cost(s: &str) -> ManaCost {
        ManaCost::parse(s).expect("a cost")
    }

    fn bits(colors: &[Color]) -> u8 {
        colors.iter().fold(0, |m, &c| m | 1 << c as u8)
    }

    fn payment(c: &str, inputs: &[&str], units: Vec<Unit>) -> Payment {
        Payment {
            card: ObjId(0),
            cost: cost(c),
            inputs: inputs.iter().map(|s| cost(s)).collect(),
            units,
            devotee: None,
            used: Vec::new(),
        }
    }

    #[test]
    fn a_color_counts_once_and_colorless_not_at_all() {
        let units = [unit(&[Red]), unit(&[Red]), unit(&[Green]), colorless()];
        assert_eq!(most_colors(&cost("{4}"), &units, 0), bits(&[Red, Green]));
        assert_eq!(most_colors(&cost("{2}"), &[colorless(), colorless()], 0), 0);
        assert_eq!(most_colors(&cost(""), &[], 0), 0);
    }

    #[test]
    fn a_flexible_source_makes_one_color_and_a_pip_fixes_it() {
        let any = [White, Blue, Black, Red, Green];
        let two = [unit(&any), unit(&any)];
        assert_eq!(most_colors(&cost("{2}"), &two, 0).count_ones(), 2);
        assert_eq!(most_colors(&cost("{G}{G}"), &two, 0), bits(&[Green]));
        // {W/U}: one pip, one color.
        assert_eq!(most_colors(&cost("{W/U}"), &[unit(&any)], 0).count_ones(), 1);
    }

    #[test]
    fn convoke_isn_t_mana() {
        let mut elf = unit(&[Green]);
        elf.mana = false;
        assert_eq!(most_colors(&cost("{2}"), &[elf, unit(&[Red])], 0), bits(&[Red]));
        // It can pay {G} while the Forest pays the generic.
        let units = [elf, unit(&[Green])];
        assert_eq!(most_colors(&cost("{1}{G}"), &units, 0), bits(&[Green]));
    }

    #[test]
    fn mana_spent_on_a_signet_isn_t_spent_on_the_spell() {
        let made = |c| Unit {
            origin: Origin {
                artifact: true,
                desert: false,
            },
            from: Some(0),
            ..unit(&[c])
        };
        // {2} from a Forest, through an Izzet Signet: blue and red, both from the artifact.
        let p = payment("{2}", &["{1}"], vec![made(Blue), made(Red), unit(&[Green])]);
        assert_eq!(split(&p), (bits(&[Blue, Red]), 2));
        // {3} from a Forest and an Island: the Island's blue isn't new, so it pays the Signet.
        let units = vec![made(Blue), made(Red), unit(&[Green]), unit(&[Blue])];
        let p = payment("{3}", &["{1}"], units);
        assert_eq!(split(&p), (bits(&[Blue, Red, Green]), 2));
    }

    #[test]
    fn a_devotee_changes_the_color_of_one_mana() {
        // {W} from a Forest through a Devotee: white, not green.
        let mut p = payment("{1}", &[], vec![unit(&[Green])]);
        p.devotee = Some((White as u8, Origin::default()));
        assert_eq!(split(&p), (bits(&[White]), 0));
    }

    /// A 1/1 with this lane's protections, a colorless artifact and a mono-red creature, on the
    /// battlefield (turn 1).
    fn protection_game() -> (Game, [ObjId; 3]) {
        let mut guard = CardDef::creature("Guard", "{W}", 1, 1, Keywords::NONE);
        guard.zones.w4c_sunburst.protection_from_creatures = true;
        guard.zones.w4c_sunburst.protection_from_multicolored = true;
        let mut relic = CardDef::creature("Relic", "{2}", 0, 0, Keywords::NONE);
        relic.types.creature = false;
        relic.types.artifact = true;
        let mut hat = relic.clone();
        hat.name = "Hat".into();
        hat.colors[Red as usize] = true;
        let mut g = Game::empty(std::sync::Arc::new(vec![guard, relic, hat]), 1, 0);
        g.turn = 1;
        let ids = [0, 1, 2].map(|d| g.add_card(0, d, Zone::Battlefield));
        assert!(g.w4c_sunburst.prot);
        (g, ids)
    }

    #[test]
    fn a_source_that_left_is_judged_as_it_last_was() {
        let (g, [guard, relic, hat]) = protection_game();
        for (animated, colors, covered) in [
            (false, None, false),
            (true, None, true),
            (false, Some([true, true, false, false, false]), true),
            (false, Some([false, true, false, false, false]), false),
        ] {
            for x in [relic, hat] {
                let mut g = g.clone();
                let (zcc, turn) = (g.obj(x).zcc, g.turn);
                g.obj_mut(x).type_changes.push(TypeChange {
                    zcc,
                    turn,
                    colors,
                    creature: animated,
                    base_pt: Some((3, 3)),
                    ..TypeChange::default()
                });
                assert_eq!(
                    g.protected_from(guard, x),
                    covered,
                    "there: {animated} {colors:?}"
                );
                g.move_to(x, Zone::Graveyard);
                assert_eq!(g.protected_from(guard, x), covered, "gone: {animated} {colors:?}");
                g.deal_damage(x, Target::Object(guard), 3);
                assert_eq!(g.obj(guard).damage, if covered { 0 } else { 3 });
            }
        }
    }

    #[test]
    fn bills_give_each_wanted_color_a_pip() {
        let v = bills(&cost("{2}{G}"), bits(&[Red, Green]));
        assert_eq!(v, vec![cost("{1}{R}{G}")]);
        assert!(bills(&cost("{G}"), bits(&[Red])).is_empty());
        // {2/R}: red, or two generic that can be two other colors.
        assert_eq!(bills(&cost("{2/R}"), bits(&[White, Blue])), vec![cost("{W}{U}")]);
        assert_eq!(bills(&cost("{2/R}"), bits(&[Red]))[0], cost("{R}"));
    }
}
