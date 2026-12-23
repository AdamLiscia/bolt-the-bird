//! Cards push 4, engine lane fill4: the last precon cards that need a piece of their own. Scripts in
//! bolt-cards/src/scripts/w4_c_fill4.rs, tests in bolt-cards/tests/w4_c_fill4.rs.
//!
//! - C.A.M.P.: Fortification (CR 301.6), and "whenever fortified land is tapped for mana" with the
//!   color of the mana the land produced ([`W4cFill4Tapped`]).
//! - Harold and Bob, First Numens: a creature that returns as an Aura.
//! - Clara Oswald: a color chosen before the game begins, and being that color.
//! - Space Beleren: space sculptor and sectors (CR 702.158).
//!
//! Every hook in the rest of the engine sits behind [`W4cFill4State::on`], set when a card with
//! [`W4cFill4Ext::uses`] is added to the game, so any other game runs exactly as before. Questions are
//! `Decision::LpPbAsk` with `LpPbWhy::W4cFill4Pick`; Clara's is `Decision::ChooseColor`.

use super::*;
use crate::effect::W3cRider;

/// This lane's static pieces of a card (`ManaExt::w4c_fill4`, boxed: every card definition has it).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cFill4Ext {
    /// The card uses this lane's hooks.
    pub uses: bool,
    /// "If [this] is your commander, choose a color before the game begins. [This] is the chosen
    /// color." (Clara Oswald)
    pub commander_chooses_color: bool,
    /// Space sculptor (CR 702.158).
    pub space_sculptor: bool,
}

/// This lane's effects ([`Effect::LaneW4cFill4`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFill4Effect {
    /// "If [the creature in this slot] shares a color with the mana that land produced, create a
    /// [token]." (after `W4cFill4When::FortifiedLandTappedForMana`)
    IfSharesManaColorCreate { slot: u8, def: usize },
    /// "Return it to the battlefield. It's an Aura enchantment with [the rider's abilities]. It loses
    /// all other abilities.", from its own dies trigger. The rider adds the abilities to a card with
    /// none.
    ReturnAsAura(W3cRider),
    /// "Creatures in each sector can be blocked this turn only by creatures in the same sector."
    BlockedOnlyInSector,
    /// "Put a +1/+1 counter on each creature in the sector of your choice."
    CounterOnSector,
    /// "Destroy all creatures in the sector of your choice."
    DestroySector,
}

/// This lane's trigger events (`When::W4cFill4`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFill4When {
    /// "Whenever fortified land is tapped for mana" (C.A.M.P.). `StackItem::amount` is the colors of
    /// the mana the land produced, a bit each in the order white 1, blue 2, black 4, red 8, green 16
    /// (none: colorless).
    FortifiedLandTappedForMana,
}

/// This lane's questions (`LpPbWhy::W4cFill4Pick`), one value each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFill4Ask {
    /// C.A.M.P., when automatic payment left it open which color the fortified land (`source`)
    /// produced: `Mode(colors)`, a bit each: white 1, blue 2, black 4, red 8, green 16, colorless 0.
    ManaColor,
    /// `Pick`: the Forest the returning Aura (`source`) enters attached to.
    Forest,
    /// `Mode`: the sector of the creature `source`: 0 alpha, 1 beta, 2 gamma.
    SectorOf,
    /// `Mode`: the sector each of whose creatures gets a +1/+1 counter, numbered the same.
    CounterSector,
    /// `Mode`: the sector whose creatures are destroyed, numbered the same.
    DestroySector,
}

impl W4cFill4Ask {
    /// Asked before a player gets priority, not while something resolves.
    pub(super) fn before_priority(self) -> bool {
        matches!(self, W4cFill4Ask::ManaColor | W4cFill4Ask::SectorOf)
    }
}

/// A fortified land tapped for mana in a payment.
#[derive(Clone, Debug)]
struct W4cFill4Tapped {
    land: ObjId,
    /// What its waiting triggers (`Game::w4c_fill4_taps`) have as their amount until the colors are
    /// known: below zero.
    key: i32,
    /// Its mana, in [`W4cFill4Paid::units`].
    units: Vec<usize>,
    /// All its mana is of one kind ("two mana of any one color").
    same: bool,
    /// The payment used only part of it: the rest is in the pool.
    floats: bool,
}

/// Mana that was spent, and the fortified lands that made some of it.
#[derive(Clone, Debug)]
struct W4cFill4Paid {
    player: PlayerId,
    cost: ManaCost,
    /// What each mana may have been.
    units: Vec<ManaSource>,
    lands: Vec<W4cFill4Tapped>,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cFill4State {
    /// Whether any object of this game has been a card of this lane. Never cleared.
    pub on: bool,
    /// Who gets priority after a question asked before it (`W4cFill4Ask::before_priority`).
    then: PlayerId,
    /// How many fortified lands have been tapped for mana ([`W4cFill4Tapped::key`]).
    taps: i32,
    /// Payments whose fortified lands' colors aren't settled yet.
    paid: Vec<W4cFill4Paid>,
    /// A mana ability of a fortified land that is resolving: who, the land, their mana before it.
    making: Option<(PlayerId, ObjId, Vec<ManaSource>)>,
    /// Creatures of this lane as they leave the battlefield: (it, its zcc there).
    leaving: Vec<(ObjId, u32)>,
    /// Cards that returned as Auras: (the card, its zcc there, its form before).
    auras: Vec<(ObjId, u32, u32)>,
    /// The Aura about to return: (the card, its zcc in the graveyard, the rider, its Forests).
    returning: Option<(ObjId, u32, W3cRider, Vec<ObjId>)>,
    /// Commanders whose color is still to be chosen before the game begins, and each player's dealt
    /// hand, on top of their library until then.
    choosing: Vec<ObjId>,
    dealt: Vec<Vec<ObjId>>,
    /// Sector designations: (the permanent, its zcc, 0 alpha, 1 beta or 2 gamma).
    sectors: Vec<(ObjId, u32, u8)>,
    /// The turn `W4cFill4Effect::BlockedOnlyInSector` holds.
    sector_blocks: Option<u32>,
}

const COLORLESS: ManaSource = ManaSource {
    colors: [false; 5],
    colorless: true,
};

/// Mana of this kind only: a color's number, or 5 for colorless.
fn one_kind(kind: usize) -> ManaSource {
    match kind {
        5 => COLORLESS,
        c => ManaSource::of(&[crate::Color::ALL[c]]),
    }
}

/// The kinds this mana may be.
fn kinds(m: ManaSource) -> impl Iterator<Item = usize> {
    (0..6).filter(move |&k| if k == 5 { m.colorless } else { m.colors[k] })
}

/// The colors of this mana as `W4cFill4When::FortifiedLandTappedForMana` has them.
fn color_bits(m: ManaSource) -> u8 {
    (0..5).filter(|&c| m.colors[c]).map(|c| 1 << c).sum()
}

fn either(a: ManaSource, b: ManaSource) -> ManaSource {
    ManaSource {
        colors: std::array::from_fn(|c| a.colors[c] || b.colors[c]),
        colorless: a.colorless || b.colorless,
    }
}

/// One more way the mana can have been, with these colors.
fn add_option(options: &mut Vec<(u8, Vec<ManaSource>)>, bits: u8, units: Vec<ManaSource>) {
    match options.iter_mut().find(|o| o.0 == bits) {
        Some(o) => {
            for (a, b) in o.1.iter_mut().zip(units) {
                *a = either(*a, b);
            }
        }
        None => options.push((bits, units)),
    }
}

impl W4cFill4Paid {
    fn pays(&self, units: &[ManaSource]) -> bool {
        mana::pay(&self.cost, units).is_some()
    }

    /// The colors its first land's mana can have been, each with what every mana may then have been.
    fn options(&self) -> Vec<(u8, Vec<ManaSource>)> {
        let land = &self.lands[0];
        let mut out: Vec<(u8, Vec<ManaSource>)> = Vec::new();
        if land.same {
            let could = |k: usize| land.units.iter().all(|&u| kinds(self.units[u]).any(|x| x == k));
            for k in (0..6).filter(|&k| could(k)) {
                let mut units = self.units.clone();
                for &u in &land.units {
                    units[u] = one_kind(k);
                }
                if self.pays(&units) {
                    add_option(&mut out, color_bits(one_kind(k)), units);
                }
            }
            if out.is_empty() {
                // Some of this mana is another ability's with the same choice (Regal Behemoth): one of
                // them at least is the land's.
                for &u in &land.units {
                    for k in kinds(self.units[u]) {
                        let mut units = self.units.clone();
                        units[u] = one_kind(k);
                        if self.pays(&units) {
                            add_option(&mut out, color_bits(one_kind(k)), units);
                        }
                    }
                }
            }
        } else {
            // Every way to choose each of its mana.
            let mut ways = vec![(0u8, self.units.clone())];
            for &u in &land.units {
                ways = ways
                    .into_iter()
                    .flat_map(|(bits, units)| {
                        kinds(self.units[u]).map(move |k| {
                            let mut units = units.clone();
                            units[u] = one_kind(k);
                            (bits | color_bits(units[u]), units)
                        })
                    })
                    .collect();
            }
            for (bits, units) in ways {
                if self.pays(&units) {
                    add_option(&mut out, bits, units);
                }
            }
        }
        out
    }
}

impl Game {
    pub(super) fn w4c_fill4_note_def(&mut self, def: usize) {
        self.w4cf4.on |= self.defs[def].mana_ext.w4c_fill4.uses;
    }

    fn w4c_fill4_ask(&mut self, player: PlayerId, source: ObjId, ask: W4cFill4Ask) {
        let why = LpPbWhy::W4cFill4Pick(ask);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    // ---- C.A.M.P.: fortify, and fortified land tapped for mana ----

    /// Hook of state-based actions: what `id`, a Fortification or a card that returned as an Aura, may
    /// stay attached to. `None`: another lane's to say. "Fortifications can be attached only to lands"
    /// (CR 301.6); one that's also a creature can't fortify (CR 301.5c, 301.6). An Aura that isn't
    /// attached to what its enchant ability allows goes to the graveyard (CR 303.4c).
    pub(super) fn w4c_fill4_fits(&self, id: ObjId, t: ObjId) -> Option<bool> {
        if self.w4c_fill4_became_aura(id) {
            return Some(self.could_enchant(id, t, self.obj(id).controller));
        }
        self.has_subtype(id, "Fortification")
            .then(|| self.types_of(t).land && !self.types_of(id).creature)
    }

    /// "Whenever fortified land is tapped for mana" triggers for each Fortification on `land` with it,
    /// with this amount. Returns whether any did.
    fn w4c_fill4_fire(&mut self, land: ObjId, amount: i32) -> bool {
        let before = self.triggered.len();
        // Its activation may have sacrificed the land: nothing has unattached the Fortification yet.
        let on: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.obj(x).attached_to.is_some_and(|(c, _)| c == land))
            .collect();
        for x in on {
            self.fire_source(x, When::W4cFill4(W4cFill4When::FortifiedLandTappedForMana));
        }
        for t in &mut self.triggered[before..] {
            t.amount = amount;
        }
        self.triggered.len() > before
    }

    /// Whether anything on `id`, a land, triggers when it's tapped for mana.
    fn w4c_fill4_fortified(&self, id: ObjId) -> bool {
        self.types_of(id).land
            && self.battlefield.iter().any(|&x| {
                let on = When::W4cFill4(W4cFill4When::FortifiedLandTappedForMana);
                self.obj(x).attached_to == Some((id, self.obj(id).zcc))
                    && self.def_of(x).triggers.iter().any(|t| t.when == on)
                    && !self.lost_abilities(x)
            })
    }

    /// Hook of `Game::tap_for_mana`, before `id` is tapped: `c` is a color, 5 colorless (or each color
    /// it makes one of), 6 the black mana of Liliana's emblem.
    pub(super) fn w4c_fill4_tapped(&mut self, p: PlayerId, id: ObjId, c: u8) {
        if !self.w4c_fill4_fortified(id) {
            return;
        }
        let bits = match c {
            6 => 1 << crate::Color::Black as u8,
            5 if self.def_of(id).vivid_mana => {
                let made = self.untapped_sources(p).into_iter().filter(|s| s.0 == id);
                made.fold(0, |b, s| b | color_bits(s.1))
            }
            5 => 0,
            c => 1 << c,
        };
        self.w4c_fill4_fire(id, bits as i32);
    }

    /// What the mana ability of `id` itself makes, among the mana `made` of it (other abilities add to
    /// it: Wild Growth's kind).
    fn w4c_fill4_own(&self, p: PlayerId, id: ObjId, made: &[ManaSource]) -> ManaSource {
        let own = self
            .single_sources(p)
            .into_iter()
            .find(|s| s.0 == id)
            .map(|s| s.1);
        match own {
            Some(m) if made.contains(&m) => m,
            _ => made.last().copied().unwrap_or(COLORLESS),
        }
    }

    /// Notes a fortified land about to be tapped for `cost`: its triggers wait for the color.
    fn w4c_fill4_note(
        &mut self,
        paid: &mut W4cFill4Paid,
        land: ObjId,
        units: Vec<usize>,
        same: bool,
        floats: bool,
    ) {
        self.w4cf4.taps += 1;
        let key = -self.w4cf4.taps;
        if self.w4c_fill4_fire(land, key) {
            paid.lands.push(W4cFill4Tapped {
                land,
                key,
                units,
                same,
                floats,
            });
        }
    }

    /// Hook of automatic payment, before anything is tapped: `paid` are the mana used, numbered in the
    /// pool and then `sources`, and `units` what each of them may be (a pain land that did no damage
    /// made {C}).
    pub(super) fn w4c_fill4_paying(
        &mut self,
        p: PlayerId,
        cost: &ManaCost,
        paid: &[usize],
        units: &[ManaSource],
        pool: usize,
        sources: &[(ObjId, ManaSource)],
    ) {
        let mut note = W4cFill4Paid {
            player: p,
            cost: *cost,
            units: units.to_vec(),
            lands: Vec::new(),
        };
        let mut seen: Vec<ObjId> = Vec::new();
        for &i in paid.iter().filter(|&&i| i >= pool) {
            let id = sources[i - pool].0;
            if seen.contains(&id) || self.obj(id).tapped || !self.w4c_fill4_fortified(id) {
                continue;
            }
            seen.push(id);
            let made: Vec<ManaSource> = sources.iter().filter(|s| s.0 == id).map(|s| s.1).collect();
            let vivid = self.def_of(id).vivid_mana;
            let own = self.w4c_fill4_own(p, id, &made);
            let mut mine: Vec<usize> = (0..paid.len())
                .filter(|&k| paid[k] >= pool && sources[paid[k] - pool].0 == id)
                .filter(|&k| vivid || sources[paid[k] - pool].1 == own)
                .collect();
            if vivid {
                mine.clear();
                for m in made {
                    mine.push(note.units.len());
                    note.units.push(m); // one of each, spent or not
                }
            } else if mine.is_empty() {
                // Only the mana another ability added was spent. No damage: the land's own was {C}.
                mine.push(note.units.len());
                let pain = self.def_of(id).pain_colored && own.colorless;
                note.units.push(if pain { COLORLESS } else { own });
            }
            self.w4c_fill4_note(&mut note, id, mine, !vivid, false);
        }
        if !note.lands.is_empty() {
            self.w4cf4.paid.push(note);
        }
    }

    /// The same for a payment through lands that make two mana (karoos, filter lands; `used`), whose
    /// mana comes last in `all`.
    pub(super) fn w4c_fill4_paying_through(
        &mut self,
        p: PlayerId,
        used: &[ObjId],
        cost: &ManaCost,
        all: &[(Option<ObjId>, ManaSource)],
        paid: &[usize],
        pool: usize,
    ) {
        let mut note = W4cFill4Paid {
            player: p,
            cost: *cost,
            units: paid.iter().map(|&i| all[i].1).collect(),
            lands: Vec::new(),
        };
        let mut seen: Vec<ObjId> = Vec::new();
        for id in paid.iter().filter_map(|&i| all[i].0) {
            if seen.contains(&id) || self.obj(id).tapped || !self.w4c_fill4_fortified(id) {
                continue;
            }
            seen.push(id);
            let made: Vec<ManaSource> = all.iter().filter(|s| s.0 == Some(id)).map(|s| s.1).collect();
            let own = self.w4c_fill4_own(p, id, &made);
            let vivid = self.def_of(id).vivid_mana;
            let mut mine: Vec<usize> = (0..paid.len())
                .filter(|&k| all[paid[k]].0 == Some(id) && (vivid || all[paid[k]].1 == own))
                .collect();
            if mine.is_empty() {
                mine.push(note.units.len());
                note.units.push(own);
            }
            self.w4c_fill4_note(&mut note, id, mine, !vivid, false);
        }
        let mut next = pool + all[pool..].iter().filter(|s| s.0.is_some()).count();
        for &id in used {
            let d = self.def_of(id);
            let two = d.paid_mana.map_or(0, |(_, m)| {
                m.into_iter().filter(|&m| kinds(m).count() > 0).count()
            });
            let n = if d.gr_pd.commander_identity_mana { 1 } else { two };
            let outputs = next..(next + n).min(all.len());
            next += n;
            if !self.w4c_fill4_fortified(id) {
                continue;
            }
            let mut mine = Vec::new();
            let mut floats = false;
            for i in outputs {
                match paid.iter().position(|&x| x == i) {
                    Some(k) => mine.push(k),
                    None => {
                        floats = true;
                        mine.push(note.units.len());
                        note.units.push(all[i].1);
                    }
                }
            }
            self.w4c_fill4_note(&mut note, id, mine, false, floats);
        }
        if !note.lands.is_empty() {
            self.w4cf4.paid.push(note);
        }
    }

    /// All mana `p` has, restricted mana included.
    fn w4c_fill4_mana(&self, p: PlayerId) -> Vec<ManaSource> {
        let mut v = self.players[p].pool.clone();
        for e in self.rmana.pool.iter().filter(|e| e.0 == p) {
            let m = ManaSource {
                colors: e.2,
                colorless: false,
            };
            v.extend(std::iter::repeat_n(m, e.3 as usize));
        }
        let by_color = [
            self.creature_color_mana_now(p),
            self.creature_ability_color_mana_now(p),
            self.big_spell_color_mana_now(p),
            self.s13_ability_mana_for(p, PayFor::Ability(ObjId(0))),
        ];
        for now in by_color {
            for (c, &n) in now.iter().enumerate() {
                v.extend(std::iter::repeat_n(one_kind(c), n as usize));
            }
        }
        let any = self.creature_spell_mana[p];
        if any.1 == self.turn && any.2 == self.step {
            v.extend(std::iter::repeat_n(
                ManaSource::of(&crate::Color::ALL),
                any.0 as usize,
            ));
        }
        v
    }

    /// Hook of `Game::resolve_mana_ability`, its costs paid: to tap a permanent for mana is to activate
    /// a mana ability of it with {T} in its cost (CR 106.12), and the trigger is on the mana it
    /// produces (CR 106.12a). An ability an Aura gives a land is the land's.
    pub(super) fn w4c_fill4_mana_ability(&mut self, p: PlayerId, item: &StackItem) {
        let StackKind::Activated(n) = item.kind else {
            return;
        };
        let a = self.activated_of(item.source, n);
        let land = match item.extra {
            Some(land) if a.granted_to_attached => a.tap_attached.then_some(land),
            _ => a.tap.then_some(item.source),
        };
        let Some(land) = land else { return };
        let on = |g: &Game, x: ObjId| g.obj(x).attached_to.is_some_and(|(c, _)| c == land);
        if self
            .battlefield
            .iter()
            .any(|&x| on(self, x) && self.has_subtype(x, "Fortification"))
        {
            self.w4cf4.making = Some((p, land, self.w4c_fill4_mana(p)));
        }
    }

    /// That ability has resolved: its mana is what `p` has now and didn't before.
    fn w4c_fill4_made(&mut self) {
        let Some((p, land, before)) = self.w4cf4.making.take() else {
            return;
        };
        let mut new = self.w4c_fill4_mana(p);
        for m in before {
            if let Some(i) = new.iter().position(|&x| x == m) {
                new.remove(i);
            }
        }
        if new.is_empty() {
            return; // no mana, so it wasn't tapped for mana
        }
        // Mana that may still be spent as any of several colors: the same question, with nothing paid.
        let mut note = W4cFill4Paid {
            player: p,
            cost: ManaCost::default(),
            units: Vec::new(),
            lands: Vec::new(),
        };
        let fixed = new.iter().filter(|&&m| kinds(m).count() == 1);
        let fixed = fixed.fold(ManaSource::default(), |a, &b| either(a, b));
        let open: Vec<ManaSource> = new.into_iter().filter(|&m| kinds(m).count() > 1).collect();
        if open.is_empty() {
            self.w4c_fill4_fire(land, color_bits(fixed) as i32);
            return;
        }
        note.units = kinds(fixed)
            .map(one_kind)
            .chain(open.into_iter().take(5))
            .collect();
        let all = (0..note.units.len()).collect();
        self.w4c_fill4_note(&mut note, land, all, false, false);
        if !note.lands.is_empty() {
            self.w4cf4.paid.push(note);
        }
    }

    /// Whether the waiting trigger is a "whenever fortified land is tapped for mana" ability: no other's
    /// amount is a [`W4cFill4Tapped::key`], whatever it is.
    fn w4c_fill4_taps(&self, t: &StackItem) -> bool {
        let StackKind::Trigger(n) = t.kind else {
            return false;
        };
        let on = When::W4cFill4(W4cFill4When::FortifiedLandTappedForMana);
        self.def_of(t.source)
            .triggers
            .get(n)
            .is_some_and(|x| x.when == on)
    }

    /// The first unsettled land's mana had these colors: its triggers can go on the stack.
    fn w4c_fill4_settle(&mut self, bits: u8, units: Vec<ManaSource>) {
        let paid = &mut self.w4cf4.paid[0];
        let land = paid.lands.remove(0);
        let was = std::mem::replace(&mut paid.units, units);
        let p = paid.player;
        if land.floats {
            // What's left of it in the pool is what was said.
            for &u in &land.units {
                let (from, to) = (was[u], paid.units[u]);
                if from != to {
                    if let Some(m) = self.players[p].pool.iter_mut().find(|m| **m == from) {
                        *m = to;
                    }
                }
            }
        }
        if self.w4cf4.paid[0].lands.is_empty() {
            self.w4cf4.paid.remove(0);
        }
        for i in 0..self.triggered.len() {
            let t = &self.triggered[i];
            if t.amount == land.key && self.w4c_fill4_taps(t) {
                self.triggered[i].amount = bits as i32;
            }
        }
    }

    // ---- before priority ----

    /// Before a player gets priority and triggers go on the stack: the colors of fortified lands'
    /// mana, then the sectors of creatures without one. Asks at most one question; `true` if it did.
    pub(super) fn w4c_fill4_before_priority(&mut self, then: PlayerId) -> bool {
        self.w4c_fill4_made();
        while let Some(paid) = self.w4cf4.paid.first() {
            let (p, land) = (paid.player, paid.lands[0].land);
            let mut options = paid.options();
            if options.len() > 1 && !self.has_left(p) {
                self.w4cf4.then = then;
                self.w4c_fill4_ask(p, land, W4cFill4Ask::ManaColor);
                return true;
            }
            let units = paid.units.clone();
            let (bits, units) = options.pop().unwrap_or((0, units));
            self.w4c_fill4_settle(bits, units);
        }
        let Some((p, c)) = self.w4c_fill4_unassigned() else {
            return false;
        };
        self.w4cf4.then = then;
        self.w4c_fill4_ask(p, c, W4cFill4Ask::SectorOf);
        true
    }

    /// The answer to one of those questions.
    pub(super) fn w4c_fill4_answered(&mut self, source: ObjId, ask: W4cFill4Ask, a: Action) {
        match (ask, a) {
            (W4cFill4Ask::ManaColor, Action::Mode(bits)) => {
                let options = self.w4cf4.paid.first().map(|paid| paid.options());
                let chosen = options.into_iter().flatten().find(|o| o.0 == bits);
                if let Some((bits, units)) = chosen {
                    self.w4c_fill4_settle(bits, units);
                }
            }
            (W4cFill4Ask::SectorOf, Action::Mode(s)) => {
                let zcc = self.obj(source).zcc;
                self.w4cf4.sectors.push((source, zcc, s));
            }
            _ => {}
        }
        self.give_priority(self.w4cf4.then);
    }

    // ---- Harold and Bob, First Numens ----

    /// Whether `id` is a card that returned as an Aura.
    fn w4c_fill4_became_aura(&self, id: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.w4cf4.auras.iter().any(|a| (a.0, a.1) == (id, zcc))
    }

    /// Hook of `Game::move_to`, off the battlefield, before anything about `id` changes: "if it was a
    /// creature" looks at it as it last was (CR 603.10a), and so does whether it had the ability.
    pub(super) fn w4c_fill4_leaving(&mut self, id: ObjId) {
        self.w4cf4.leaving.retain(|e| e.0 != id);
        if self.types_of(id).creature && !self.lost_abilities(id) {
            self.w4cf4.leaving.push((id, self.obj(id).zcc));
        }
    }

    /// Hook of `Game::zone_triggers_once`, `id` having left the battlefield: its "return it" trigger is
    /// about the card it is now (CR 400.7), and there's none if it wasn't a creature. An Aura is its
    /// own card again.
    pub(super) fn w4c_fill4_left(&mut self, id: ObjId) {
        let now = self.obj(id).zcc;
        let was_creature = self.w4cf4.leaving.contains(&(id, now - 1));
        self.w4cf4.leaving.retain(|e| e.0 != id);
        let returns = |g: &Game, t: &StackItem| {
            let is = |e: &Effect| matches!(e, Effect::LaneW4cFill4(W4cFill4Effect::ReturnAsAura(_)));
            let own = t.source == id && t.source_zcc.is_none() && matches!(t.kind, StackKind::Trigger(_));
            own && g.ability_of(t).effects.iter().any(is)
        };
        let mine: Vec<bool> = self.triggered.iter().map(|t| returns(self, t)).collect();
        if mine.contains(&true) {
            let waiting = std::mem::take(&mut self.triggered);
            for (mut t, mine) in waiting.into_iter().zip(mine) {
                if mine {
                    t.source_zcc = Some(now);
                }
                if !mine || was_creature {
                    self.triggered.push(t);
                }
            }
        }
        if let Some(i) = self.w4cf4.auras.iter().position(|a| (a.0, a.1) == (id, now - 1)) {
            let (_, _, form) = self.w4cf4.auras.remove(i);
            self.obj_mut(id).w3cc.form = form;
        }
    }

    /// `id`'s card as the Aura it returns as.
    fn w4c_fill4_aura_form(&mut self, id: ObjId, rider: W3cRider) -> u32 {
        let d = self.def_of(id);
        let mut aura = CardDef::creature(&d.name, "", 0, 0, Keywords::NONE);
        aura.cost = d.cost;
        aura.colors = d.colors;
        aura.color_identity = d.color_identity;
        aura.types = crate::card::Types {
            enchantment: true,
            legendary: d.types.legendary,
            snow: d.types.snow,
            ..Default::default()
        };
        aura.subtypes = vec!["Aura".to_string()];
        aura.aura = true;
        aura.mana_ext.w4c_fill4.uses = true;
        (rider.0)(&mut aura);
        self.w3cc_changed_form(aura)
    }

    /// CR 303.4f: it enters attached to what its controller chooses among what it could enchant; if
    /// there's nothing, it stays in the graveyard (CR 303.4g).
    fn w4c_fill4_return(&mut self, item: &StackItem, rider: W3cRider) {
        let (id, p) = (item.source, item.controller);
        let zcc = self.obj(id).zcc;
        if self.obj(id).zone != Zone::Graveyard || !self.still_same_source(item) {
            return;
        }
        let was = self.obj(id).w3cc.form;
        let form = self.w4c_fill4_aura_form(id, rider);
        self.obj_mut(id).w3cc.form = form;
        let forests = self.aura_hosts(id, p);
        self.obj_mut(id).w3cc.form = was;
        let one = (forests.len() == 1).then(|| forests[0]);
        if forests.is_empty() {
            return;
        }
        self.w4cf4.returning = Some((id, zcc, rider, forests));
        match one {
            Some(forest) => self.w4c_fill4_return_onto(p, forest),
            None => self.w4c_fill4_ask(p, id, W4cFill4Ask::Forest),
        }
    }

    fn w4c_fill4_return_onto(&mut self, p: PlayerId, forest: ObjId) {
        let Some((id, zcc, rider, _)) = self.w4cf4.returning.take() else {
            return;
        };
        if self.obj(id).zone != Zone::Graveyard || self.obj(id).zcc != zcc {
            return;
        }
        let was = self.obj(id).w3cc.form;
        let form = self.w4c_fill4_aura_form(id, rider);
        self.obj_mut(id).w3cc.form = form;
        // Before it moves: it enters as what it is.
        self.w4cf4.auras.push((id, zcc + 1, was));
        let there = self.obj(forest).zcc;
        if !self.put_aura_attached(id, forest, there, p) {
            self.w4cf4.auras.retain(|a| a.0 != id);
            self.obj_mut(id).w3cc.form = was;
        }
    }

    // ---- Clara Oswald ----

    /// Hook of `Game::new_commander_seats`, every hand dealt: the colors of commanders that choose one
    /// are chosen first (CR 607.2p, 903.4b), so the hands go back on top of the libraries until then.
    pub(super) fn w4c_fill4_choose_colors(&mut self) {
        let (n, first) = (self.n_players(), self.first);
        let seats = (0..n).map(|k| (first + k) % n);
        let chooses = |g: &Game, c: ObjId| g.def_of(c).mana_ext.w4c_fill4.commander_chooses_color;
        self.w4cf4.choosing = seats
            .flat_map(|p| [self.commanders[p], self.partners[p]])
            .flatten()
            .filter(|&c| chooses(self, c))
            .collect();
        if self.w4cf4.choosing.is_empty() {
            return;
        }
        for p in 0..self.n_players() {
            let dealt = std::mem::take(&mut self.players[p].hand);
            for &c in dealt.iter().rev() {
                self.obj_mut(c).zone = Zone::Library;
                self.players[p].library.push(c);
            }
            self.w4cf4.dealt.push(dealt);
        }
        self.w4c_fill4_next_color();
    }

    fn w4c_fill4_next_color(&mut self) {
        if let Some(&card) = self.w4cf4.choosing.first() {
            self.ask(self.obj(card).owner, Decision::ChooseColor { card });
            return;
        }
        for (p, dealt) in std::mem::take(&mut self.w4cf4.dealt).into_iter().enumerate() {
            let left = self.players[p].library.len() - dealt.len();
            self.players[p].library.truncate(left);
            for &c in &dealt {
                self.obj_mut(c).zone = Zone::Hand;
            }
            self.players[p].hand = dealt;
        }
        self.pending = Pending::Mulligan(self.first);
    }

    /// Hook of the answer to `Decision::ChooseColor`: whether it was one of these. "[This] is the
    /// chosen color": wherever the card is, its color identity included, but not what a copy of it is
    /// (it isn't a copiable value, CR 707.2).
    pub(super) fn w4c_fill4_color_chosen(&mut self, card: ObjId, c: u8) -> bool {
        if self.w4cf4.choosing.first() != Some(&card) {
            return false;
        }
        self.w4cf4.choosing.remove(0);
        let mut d = self.def_of(card).clone();
        d.colors = std::array::from_fn(|i| i == c as usize);
        d.color_identity = d.colors;
        let form = self.w3cc_changed_form(d);
        self.obj_mut(card).w3cc.form = form;
        self.w4c_fill4_next_color();
        true
    }

    // ---- Space Beleren ----

    /// Whether `p` controls a permanent with space sculptor.
    fn w4c_fill4_sculpts(&self, p: PlayerId) -> bool {
        self.permanents(p)
            .any(|x| self.def_of(x).mana_ext.w4c_fill4.space_sculptor && !self.lost_abilities(x))
    }

    /// The next creature to be given a sector, and by whom (CR 702.158c): first those of players who
    /// control no permanent with space sculptor. Designations end once nobody controls such a permanent
    /// or an ability of one (CR 702.158b).
    fn w4c_fill4_unassigned(&mut self) -> Option<(PlayerId, ObjId)> {
        let sculpted = self.seats().any(|p| self.w4c_fill4_sculpts(p));
        if !sculpted {
            let of_one = |i: &StackItem| {
                !matches!(i.kind, StackKind::Spell | StackKind::SpellCopy)
                    && self.def_of(i.source).mana_ext.w4c_fill4.space_sculptor
            };
            if !self.items.iter().chain(&self.triggered).any(of_one) {
                self.w4cf4.sectors.clear();
            }
            return None;
        }
        let (first, rest): (Vec<_>, Vec<_>) = self.apnap().partition(|&p| !self.w4c_fill4_sculpts(p));
        first.into_iter().chain(rest).find_map(|p| {
            let mut mine = self.creatures(p);
            mine.find(|&c| self.w4c_fill4_sector(c).is_none()).map(|c| (p, c))
        })
    }

    /// The sector `id` is in: 0 alpha, 1 beta, 2 gamma.
    pub fn w4c_fill4_sector(&self, id: ObjId) -> Option<u8> {
        let zcc = self.obj(id).zcc;
        let mut all = self.w4cf4.sectors.iter();
        all.find(|e| (e.0, e.1) == (id, zcc)).map(|e| e.2)
    }

    /// Hook of `Game::can_block`: only a creature in the same sector (CR 702.158e) can block one that's
    /// in a sector.
    pub(super) fn w4c_fill4_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        self.w4cf4.sector_blocks == Some(self.turn)
            && self
                .w4c_fill4_sector(attacker)
                .is_some_and(|s| self.w4c_fill4_sector(blocker) != Some(s))
    }

    fn w4c_fill4_in_sector(&self, s: u8) -> Vec<ObjId> {
        let all = self.battlefield.iter().copied();
        all.filter(|&c| self.types_of(c).creature && self.w4c_fill4_sector(c) == Some(s))
            .collect()
    }

    // ---- effects and questions ----

    pub(super) fn w4c_fill4_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cFill4Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cFill4Effect::IfSharesManaColorCreate { slot, def } => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let colors = self.colors_of(c);
                if (0..5).any(|k| colors[k] && item.amount & (1 << k) != 0) {
                    self.create_token(p, def);
                }
            }
            W4cFill4Effect::ReturnAsAura(rider) => self.w4c_fill4_return(item, rider),
            W4cFill4Effect::BlockedOnlyInSector => self.w4cf4.sector_blocks = Some(self.turn),
            W4cFill4Effect::CounterOnSector => self.w4c_fill4_ask(p, src, W4cFill4Ask::CounterSector),
            W4cFill4Effect::DestroySector => self.w4c_fill4_ask(p, src, W4cFill4Ask::DestroySector),
        }
    }

    pub(super) fn w4c_fill4_legal(&self, ask: W4cFill4Ask) -> Vec<Action> {
        match ask {
            W4cFill4Ask::ManaColor => {
                let options = self.w4cf4.paid.first().map(|paid| paid.options());
                let options = options.into_iter().flatten();
                options.map(|o| Action::Mode(o.0)).collect()
            }
            W4cFill4Ask::Forest => {
                let forests = self.w4cf4.returning.iter().flat_map(|r| &r.3);
                forests.map(|&f| Action::Pick(f)).collect()
            }
            W4cFill4Ask::SectorOf | W4cFill4Ask::CounterSector | W4cFill4Ask::DestroySector => {
                (0..3).map(Action::Mode).collect()
            }
        }
    }

    /// The answer to a question asked as something resolves.
    pub(super) fn w4c_fill4_decide(&mut self, player: PlayerId, ask: W4cFill4Ask, a: Action) {
        match (ask, a) {
            (W4cFill4Ask::Forest, Action::Pick(f)) => self.w4c_fill4_return_onto(player, f),
            (W4cFill4Ask::CounterSector, Action::Mode(s)) => {
                for c in self.w4c_fill4_in_sector(s) {
                    self.add_counters(c, 1);
                }
            }
            (W4cFill4Ask::DestroySector, Action::Mode(s)) => {
                for c in self.w4c_fill4_in_sector(s) {
                    self.destroy(c);
                }
            }
            _ => {} // `w4c_fill4_answered`
        }
    }
}
