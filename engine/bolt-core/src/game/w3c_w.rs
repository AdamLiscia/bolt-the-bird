//! Push 3 core, lane W: teamwork.
//!
//! "Teamwork N (As an additional cost to cast this spell, you may tap any number of creatures you
//! control with total power N or more.)" A card has it through `ZonesExt::w3c_w_teamwork` (N);
//! everything here is reached only through that number, this lane's effects, trigger and decisions,
//! so no other card's behaviour depends on it.
//!
//! - **Two ways to cast.** The plain action (`Action::Cast`, or `Action::CastModal` for one mode) is
//!   the spell without teamwork. `Action::CastKicked` casts it using teamwork, and is offered only
//!   when some set of creatures can pay for it with the mana still payable. Its text then is
//!   `CardDef::kicked_spell` ("choose both instead" is both modes' targets and effects), so the
//!   choice comes before the targets (CR 601.2b, 601.2c), and the item's `kicked` is the "was cast
//!   using teamwork" memory, which a copy of the spell keeps (CR 707.10).
//! - **It isn't a kicker.** `Object::kicked` stays false, so "whenever you cast a kicked spell"
//!   doesn't see it.
//! - **Which creatures** is the player's: `Decision::W3cWTeamwork`. Any untapped creature the player
//!   controls may be tapped, summoning-sick or not (no {T} symbol, CR 302.6), of any power, and
//!   more than are needed.
//! - **One creature pays once.** The chosen creatures are tapped before the mana is paid, and
//!   `Game::payment_sources` leaves them out from the moment they're chosen. A creature named for
//!   another part of the cost (harmonize) isn't offered, and convoke's question leaves the chosen
//!   ones out (`Game::w3cw_asks_convoke`).
//! - **Every other way to cast** (flashback, an alternative cost, a graveyard permission) reaches
//!   `Game::cast` without a `CastKicked` beside it, so the same decision is asked there; `No` then
//!   casts the spell without teamwork. A copy of a card cast from exile (Isochron Scepter) is cast
//!   from a free-cast window, so it's offered both ways like any other card.
//!
//! Known caps, all accepted:
//! - From a graveyard (flashback, harmonize, a permission), a spell whose only legal target needs
//!   teamwork isn't offered (`Game::w3cw_alt_can_target`).
//! - The search for creatures that leave the mana payable stops after [`MAX_SETS`] sets, so on an
//!   extreme board teamwork may not be offered though it could be paid.
//! - Creatures put onto the battlefield together (Earth's Mightiest Heroes) enter one after another
//!   (`Game::w3cw_put_creatures`).

use super::*;

/// Lane W's effects ([`Effect::LaneW3cW`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cWEffect {
    /// The source deals `n` damage to the controller of the creature in `slot` (Repulsor Blast).
    DamageSlotController { slot: u8, n: i32 },
    /// "Reveal the top `n` cards of your library. Put any number of creature cards from among them
    /// onto the battlefield. Put the rest into your graveyard." (Earth's Mightiest Heroes;
    /// `Decision::W3cWPutCreatures`)
    RevealTopPutCreatures { n: u8 },
}

/// Lane W's state on [`Game`]: plain data, so a cloned, saved or replayed game carries it.
#[derive(Clone, Debug, Default)]
pub struct W3cWState {
    /// The card a plain cast action just named, if casting it using teamwork was offered beside it:
    /// the player has already chosen.
    pub listed: Option<ObjId>,
    /// The spell being cast using teamwork, and the creatures chosen to tap for it.
    pub paying: Option<(ObjId, Vec<ObjId>)>,
    /// The card just cast without teamwork by answering `No`: it isn't asked again.
    pub declined: Option<ObjId>,
    /// The decision was asked from a free-cast window, which backing out returns to.
    pub window: bool,
}

/// What makes two creatures interchangeable as teamwork's payment: whether one could pay mana
/// instead, its power, and the mana.
type Worth = (bool, std::cmp::Reverse<i32>, Vec<([bool; 5], bool)>);

/// How many different sets of creatures [`Game::w3cw_feasible`] prices before giving up. Only a
/// board where most creatures are needed for the mana gets past the first few.
///
/// Cap: if the only sets that work come later than this, teamwork isn't offered. Never the other way
/// round: what is offered can always be paid (test `the_search_gives_up_after_max_sets`).
const MAX_SETS: u32 = 256;

impl Game {
    fn w3cw_n(&self, c: ObjId) -> i32 {
        self.def_of(c).zones.w3c_w_teamwork as i32
    }

    /// `mode` with teamwork: "choose both instead" replaces a chosen mode.
    fn w3cw_mode_of(mode: CastMode) -> CastMode {
        CastMode {
            kicked: true,
            mode: None,
            ..mode
        }
    }

    /// The untapped creatures `p` could still tap for `c`'s teamwork cost.
    fn w3cw_candidates(&self, p: PlayerId, mode: CastMode, chosen: &[ObjId]) -> Vec<ObjId> {
        self.creatures(p)
            .filter(|&x| !self.obj(x).tapped && Some(x) != mode.extra && !chosen.contains(&x))
            .collect()
    }

    fn w3cw_worth(&self, x: ObjId, sources: &[(ObjId, ManaSource)]) -> Worth {
        let mana: Vec<([bool; 5], bool)> = sources
            .iter()
            .filter(|s| s.0 == x)
            .map(|s| (s.1.colors, s.1.colorless))
            .collect();
        (!mana.is_empty(), std::cmp::Reverse(self.power(x)), mana)
    }

    /// Whether `c`, cast by `p` in `mode` (with teamwork), can be paid for with `chosen` tapped for
    /// teamwork and, if their power isn't enough yet, more creatures too.
    fn w3cw_feasible(&self, p: PlayerId, c: ObjId, mode: CastMode, chosen: &[ObjId]) -> bool {
        let need = self.w3cw_n(c);
        let have: i32 = chosen.iter().map(|&x| self.power(x)).sum();
        let sources = self.payment_sources(p, None, pay_for_spell(c, mode.mode));
        let mut pool: Vec<(Worth, i32, ObjId)> = self
            .w3cw_candidates(p, mode, chosen)
            .into_iter()
            .map(|x| (self.w3cw_worth(x, &sources), self.power(x), x))
            .filter(|e| e.1 > 0)
            .collect();
        if have + pool.iter().map(|e| e.1).sum::<i32>() < need {
            return false;
        }
        let payable = |more: &[ObjId]| {
            let mut g = self.clone();
            for &t in chosen.iter().chain(more) {
                g.obj_mut(t).tapped = true;
            }
            g.mode_affordable(p, c, mode)
        };
        // Tapping more creatures never makes the mana easier.
        if !payable(&[]) {
            return false;
        }
        if have >= need {
            return true;
        }
        // Creatures that make no mana first, the strongest first, so the first set is nearly always
        // the one that works.
        pool.sort();
        let mut budget = MAX_SETS;
        Game::w3cw_search(&pool, need - have, &mut Vec::new(), &mut budget, &payable)
    }

    /// Whether some of `pool` with total power `need` or more leaves the spell payable.
    fn w3cw_search(
        pool: &[(Worth, i32, ObjId)],
        need: i32,
        taps: &mut Vec<ObjId>,
        budget: &mut u32,
        payable: &impl Fn(&[ObjId]) -> bool,
    ) -> bool {
        if need <= 0 {
            *budget = budget.saturating_sub(1);
            return payable(taps);
        }
        for (i, e) in pool.iter().enumerate() {
            if *budget == 0 || pool[i..].iter().map(|e| e.1).sum::<i32>() < need {
                return false;
            }
            if i > 0 && e.0 == pool[i - 1].0 {
                continue; // the same as the one just tried
            }
            taps.push(e.2);
            let found = Game::w3cw_search(&pool[i + 1..], need - e.1, taps, budget, payable);
            taps.pop();
            if found {
                return true;
            }
        }
        false
    }

    /// `Game::cast_modes`: beside a teamwork card's plain ways to cast, the one using teamwork, if
    /// it can be paid. Its targets are checked with every other way's (`Game::mode_can_target`). Not
    /// beside a flashback cast, whose cost `Action::CastKicked` doesn't carry: `Game::cast` asks there.
    pub(super) fn w3cw_cast_mode(&self, p: PlayerId, c: ObjId, v: &mut Vec<(Action, CastMode)>) {
        let plain = v
            .iter()
            .any(|(a, m)| matches!(a, Action::Cast(_) | Action::CastModal(..)) && !m.flashback);
        let mode = Game::w3cw_mode_of(CastMode::default());
        if plain && self.w3cw_feasible(p, c, mode, &[]) {
            v.push((Action::CastKicked(c), mode));
        }
    }

    /// `Game::mode_can_target`, for an alternative cost: a spell with no legal target of its own may
    /// have one with teamwork ("instead exile target creature"), asked as it's cast.
    ///
    /// Cap: only for an alternative cost. Cast from a graveyard (flashback, harmonize, a permission),
    /// a spell whose only legal target needs teamwork isn't offered.
    pub(super) fn w3cw_alt_can_target(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        let with = Game::w3cw_mode_of(mode);
        self.mode_can_target(p, c, with) && self.w3cw_feasible(p, c, with, &[])
    }

    /// A plain cast action was taken: notes whether casting it using teamwork was offered beside it.
    pub(super) fn w3cw_note(&mut self, a: Action) {
        let (Action::Cast(c) | Action::CastModal(c, _)) = a else {
            return;
        };
        self.w3cw.listed =
            (self.w3cw_n(c) > 0 && self.legal_actions().contains(&Action::CastKicked(c))).then_some(c);
    }

    /// `Game::cast` of a teamwork card: asks which creatures to tap (true), unless they're chosen
    /// already or the player cast it without teamwork or can't pay for it.
    pub(super) fn w3cw_offer(&mut self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        let listed = self.w3cw.listed.take() == Some(c) && !mode.alt && !mode.flashback;
        if self.w3cw.declined.take() == Some(c) {
            return false;
        }
        if mode.kicked && self.w3cw.paying.as_ref().is_some_and(|e| e.0 == c) {
            return false; // chosen
        }
        self.w3cw.paying = None;
        if !mode.kicked {
            let with = Game::w3cw_mode_of(mode);
            if listed || !self.mode_can_target(p, c, with) || !self.w3cw_feasible(p, c, with, &[]) {
                return false;
            }
        }
        self.w3cw.window = matches!(self.pending, Pending::FreeCast(_));
        self.ask(
            p,
            Decision::W3cWTeamwork {
                card: c,
                mode,
                chosen: Vec::new(),
            },
        );
        true
    }

    /// The answers to lane W's decisions.
    pub(super) fn w3cw_answers(&self, p: PlayerId, d: &Decision) -> Vec<Action> {
        match d {
            Decision::W3cWTeamwork { card, mode, chosen } => {
                let with = Game::w3cw_mode_of(*mode);
                let sources = self.payment_sources(p, None, pay_for_spell(*card, with.mode));
                let mut seen: Vec<(Worth, bool)> = Vec::new();
                let mut v = Vec::new();
                for x in self.w3cw_candidates(p, with, chosen) {
                    let worth = self.w3cw_worth(x, &sources);
                    let ok = match seen.iter().find(|e| e.0 == worth) {
                        Some(e) => e.1,
                        None => {
                            let mut more = chosen.clone();
                            more.push(x);
                            let ok = self.w3cw_feasible(p, *card, with, &more);
                            seen.push((worth, ok));
                            ok
                        }
                    };
                    if ok {
                        v.push(Action::Pick(x));
                    }
                }
                let power: i32 = chosen.iter().map(|&x| self.power(x)).sum();
                if !chosen.is_empty() && power >= self.w3cw_n(*card) {
                    v.push(Action::Yes);
                }
                v.push(Action::No);
                v
            }
            Decision::W3cWPutCreatures { cards, chosen } => cards
                .iter()
                .copied()
                .filter(|x| self.def_of(*x).types.creature && !chosen.contains(x))
                .map(Action::Pick)
                .chain(std::iter::once(Action::Yes))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// `Decision::W3cWTeamwork` answered, before the spell is cast.
    pub(super) fn w3cw_teamwork_answered(
        &mut self,
        p: PlayerId,
        card: ObjId,
        mode: CastMode,
        mut chosen: Vec<ObjId>,
        a: Action,
    ) {
        match a {
            Action::Pick(x) => {
                chosen.push(x);
                self.ask(p, Decision::W3cWTeamwork { card, mode, chosen });
            }
            Action::Yes => {
                self.w3cw.paying = Some((card, chosen));
                self.cast(p, card, Game::w3cw_mode_of(mode));
            }
            // Asked on the way to a plain cast: without teamwork, if it has a legal target.
            _ if !mode.kicked && self.w3cw_plain_ok(p, card, mode) => {
                self.w3cw.declined = Some(card);
                self.cast(p, card, mode);
            }
            // Not cast: nothing was paid.
            _ if self.w3cw.window => self.pending = Pending::FreeCast(p),
            _ => self.give_priority(p),
        }
    }

    /// Whether the spell has a legal target without teamwork.
    fn w3cw_plain_ok(&self, p: PlayerId, card: ObjId, mode: CastMode) -> bool {
        let item = StackItem {
            alt: mode.alt,
            ..Game::casting(card, p)
        };
        match (mode.mode, &self.def_of(card).spell) {
            (None, Some(a)) => self.trigger_can_target(&item, a),
            _ => true,
        }
    }

    /// As the spell's costs are paid, before its mana: taps the creatures chosen for teamwork.
    pub(super) fn w3cw_pay(&mut self, card: ObjId) {
        let Some((_, taps)) = self.w3cw.paying.take().filter(|e| e.0 == card) else {
            return;
        };
        for x in taps {
            if self.obj(x).zone == Zone::Battlefield && !self.obj(x).tapped {
                self.become_tapped(x);
                self.fire_source(x, When::W3cWTappedForTeamwork); // Agent Maria Hill
            }
        }
    }

    /// `Game::w3cp_asks_convoke` for `item`, a spell that may be cast using teamwork: the creatures
    /// chosen for teamwork, tapped only as the costs are paid, count as tapped while it looks for
    /// creatures to convoke with, since one creature can't pay both.
    pub(super) fn w3cw_asks_convoke(&mut self, item: &StackItem) -> bool {
        let mut taps = match &self.w3cw.paying {
            Some((card, taps)) if *card == item.source => taps.clone(),
            _ => Vec::new(),
        };
        taps.retain(|&x| !self.obj(x).tapped);
        for &x in &taps {
            self.obj_mut(x).tapped = true;
        }
        let asked = self.w3cp_asks_convoke(item);
        for &x in &taps {
            self.obj_mut(x).tapped = false;
        }
        asked
    }

    /// Leaves the creatures chosen for the teamwork cost of the spell on the stack out of `v`, the
    /// sources that could pay its mana.
    pub(super) fn w3cw_reserve(&self, spell: PayFor, v: &mut Vec<(ObjId, ManaSource)>) {
        if let (Some((card, taps)), PayFor::Spell(c)) = (&self.w3cw.paying, spell) {
            if c == *card && self.obj(c).zone == Zone::Stack {
                v.retain(|s| !taps.contains(&s.0));
            }
        }
    }

    pub(super) fn w3cw_effect(&mut self, item: &StackItem, legal: &[bool], e: W3cWEffect) {
        let p = item.controller;
        match e {
            W3cWEffect::DamageSlotController { slot, n } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let q = self.obj(x).controller;
                    self.deal_damage(item.source, Target::Player(q), n);
                }
            }
            W3cWEffect::RevealTopPutCreatures { n } => {
                let library = &self.players[p].library;
                let cards: Vec<ObjId> = library.iter().rev().take(n as usize).copied().collect();
                if cards.iter().any(|&c| self.def_of(c).types.creature) {
                    let chosen = Vec::new();
                    self.ask(p, Decision::W3cWPutCreatures { cards, chosen });
                } else {
                    for c in cards {
                        self.move_to(c, Zone::Graveyard);
                    }
                }
            }
        }
    }

    /// `Decision::W3cWPutCreatures` answered: `Pick` one more, or `Yes` puts the chosen ones onto
    /// the battlefield and the rest into the graveyard.
    ///
    /// Cap: they should enter at the same time, but they enter one after another, then
    /// `entered_together`. A trigger that looks at what entered with it may see them separately.
    pub(super) fn w3cw_put_creatures(
        &mut self,
        p: PlayerId,
        cards: Vec<ObjId>,
        mut chosen: Vec<ObjId>,
        a: Action,
    ) {
        if let Action::Pick(c) = a {
            chosen.push(c);
            return self.ask(p, Decision::W3cWPutCreatures { cards, chosen });
        }
        for &c in &chosen {
            self.move_to(c, Zone::Battlefield);
        }
        self.entered_together(&chosen);
        for c in cards {
            if !chosen.contains(&c) {
                self.move_to(c, Zone::Graveyard);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn creature(id: u32, power: i32, mana: Option<usize>) -> (Worth, i32, ObjId) {
        let mana: Vec<([bool; 5], bool)> = mana
            .map(|k| (std::array::from_fn(|i| i == k), false))
            .into_iter()
            .collect();
        (
            (!mana.is_empty(), std::cmp::Reverse(power), mana),
            power,
            ObjId(id),
        )
    }

    fn search(
        mut pool: Vec<(Worth, i32, ObjId)>,
        need: i32,
        spare: impl Fn(&[ObjId]) -> bool,
    ) -> (bool, u32) {
        pool.sort();
        let mut budget = MAX_SETS;
        let found = Game::w3cw_search(&pool, need, &mut Vec::new(), &mut budget, &spare);
        (found, MAX_SETS - budget)
    }

    #[test]
    fn a_creature_without_mana_is_tried_first() {
        let pool = vec![creature(1, 3, Some(4)), creature(2, 3, None)];
        assert_eq!(search(pool, 3, |t| t == [ObjId(2)]), (true, 1));
    }

    #[test]
    fn every_kind_of_set_is_tried() {
        // Only the green source and the white one together leave the mana payable.
        let pool = vec![
            creature(1, 2, Some(4)),
            creature(2, 2, Some(0)),
            creature(3, 3, Some(1)),
            creature(4, 1, Some(2)),
        ];
        let ok = |t: &[ObjId]| t.contains(&ObjId(1)) && t.contains(&ObjId(2)) && t.len() == 2;
        assert!(search(pool.clone(), 4, ok).0);
        assert!(!search(pool, 5, ok).0, "their power isn't enough");
    }

    /// The cap: five creatures must be tapped, all differ, and only the five weakest, tried last,
    /// leave the mana payable. Of ten creatures that's the 252nd set, and it's found; of eleven it's
    /// the 462nd, and the search has given up.
    #[test]
    fn the_search_gives_up_after_max_sets() {
        let pool = |n: u32| -> Vec<_> { (0..n).map(|i| creature(i, 100 + i as i32, None)).collect() };
        let weakest = |t: &[ObjId]| t.len() == 5 && t.iter().all(|x| x.0 < 5);
        assert_eq!(search(pool(10), 510, weakest), (true, 252));
        assert_eq!(search(pool(11), 510, weakest), (false, MAX_SETS));
    }

    #[test]
    fn interchangeable_creatures_are_priced_once() {
        let pool: Vec<_> = (0..60).map(|i| creature(i, 1, Some(4))).collect();
        assert_eq!(search(pool, 10, |_| false), (false, 1));
    }
}
