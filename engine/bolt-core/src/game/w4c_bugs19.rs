//! Push 4 core, lane bugs19: permanents that enter at the same time see each other enter (CR 603.6a:
//! "all permanents on the battlefield (including the newcomers) are checked"), in either order. The
//! engine puts them there one at a time, so an earlier one sees a later one enter by itself; what a
//! later one misses is found by [`Game::w4cmass_see_each_other`] (game/w4c_mass.rs).
//! Tests in bolt-cards/tests/w4_c_bugs19.rs.
//!
//! What one effect puts onto the battlefield enters at the same time: `continue_resolving` says where
//! each effect ends, its choices included (a search for two cards), and
//! - an effect that does it one after the other says so with [`Game::w4b19_event_over`] in between:
//!   Primal Surge ("repeat this process"), `Decision::LandTappedDrawRepeat`, Delina (each roll),
//!   Coiling Rebirth ("Then ..."), Unfinished Business ("then return"), Thieves' Auction (each
//!   pick), Warp World (creatures and lands, enchantments, the rest) and Glimpse of Tomorrow (the
//!   Auras come last). Verdant Mastery needs none: basic lands only, which don't watch;
//! - "return two target cards" is two effects in a script, joined by [`Game::w4b19_effect_next`], but
//!   not those of modes chosen separately (CR 700.2d) or of two instructions (Geth's Summons);
//! - outside a resolving effect, a group is put between [`Game::w4b19_new_event`] and
//!   [`Game::w4b19_event_over`].

use super::*;

/// Lane bugs19's part of the game.
#[derive(Clone, Debug, Default)]
pub struct W4Bugs19State {
    /// Where in `Game::entered_pending` what's entering now began.
    from: usize,
    /// An effect of the spell or ability that's resolving has begun.
    running: bool,
    /// The last effect, for one that only is a part of it with the next ("return two target cards").
    last: Option<Effect>,
    /// How long the lists of delayed returns were as this resolution began.
    waiting: [usize; 5],
    /// What one spell or ability exiled to return later, as those objects: they return together.
    later: Vec<Vec<(ObjId, u32)>>,
}

impl W4Bugs19State {
    pub(super) fn running(&self) -> bool {
        self.running
    }
}

impl Game {
    /// `continue_resolving` is about to run the next effect, if any is left.
    pub(super) fn w4b19_effect_next(&mut self) {
        let next = self.resolving.as_ref().and_then(|r| r.remaining.front().copied());
        if !self.w4b19.running {
            self.w4b19.from = self.entered_pending.len();
            self.w4b19.waiting = self.w4b19_waiting().map(|w| w.len());
        } else if !self.w4b19_one_event(next) {
            self.w4b19_event_over();
        }
        self.w4b19.last = next;
        self.w4b19.running = next.is_some();
        if next.is_none() {
            self.w4b19_note_later();
        }
    }

    /// Priority comes next: nothing is entering any more.
    pub(super) fn w4b19_done(&mut self) {
        self.w4b19.from = 0;
        self.w4b19.running = false;
    }

    /// What enters from here on enters at another time than what did before.
    pub(super) fn w4b19_new_event(&mut self) {
        if self.w4b19.running {
            self.w4b19_event_over();
        } else {
            self.w4b19.from = self.entered_pending.len();
        }
    }

    /// Everything that entered since the last event did so at the same time.
    pub(super) fn w4b19_event_over(&mut self) {
        let to = self.entered_pending.len();
        let from = std::mem::replace(&mut self.w4b19.from, to);
        if to >= from + 2 {
            let cards: Vec<ObjId> = self.entered_pending[from..]
                .iter()
                .filter(|e| self.obj(e.0).zcc == e.1)
                .map(|e| e.0)
                .collect();
            self.w4cmass_see_each_other(&cards);
        }
    }

    /// Whether the next effect is one event with the last: "return two target cards to the battlefield"
    /// (one effect for each target), "search for any number of Dragon cards" (one for each).
    fn w4b19_one_event(&self, next: Option<Effect>) -> bool {
        let (Some(last), Some(next), Some(r)) = (self.w4b19.last, next, self.resolving.as_ref()) else {
            return false;
        };
        if w4b19_modal(&r.item) {
            return false;
        }
        let returned = |e| match e {
            Effect::Reanimate(slot) | Effect::ReanimateTapped(slot) => Some(slot as usize),
            _ => None,
        };
        if let (Some(a), Some(b)) = (returned(last), returned(next)) {
            // "Return [a card] from your graveyard" and "put [a card] from that player's graveyard
            // onto the battlefield" are two instructions (Geth's Summons; CR 608.2c).
            let targets = &self.ability_of(&r.item).targets;
            return match (targets.get(a), targets.get(b)) {
                (Some(a), Some(b)) => a.controller == b.controller,
                _ => true,
            };
        }
        last == next && matches!(next, Effect::Search { .. })
    }

    /// "Exile two target creatures, then return those cards" is one `BlinkSlot` a target in a
    /// script (`to_owner`: one `BlinkSlotToOwner`): takes the ones that follow `slot`'s off the list
    /// and returns the slots of all of them, so that they're all exiled before any returns.
    pub(super) fn w4b19_blinked_together(&mut self, slot: u8, to_owner: bool) -> Vec<u8> {
        let mut slots = vec![slot];
        if w4b19_off() {
            return slots;
        }
        if let Some(r) = self.resolving.as_mut().filter(|r| !w4b19_modal(&r.item)) {
            while let Some(&e) = r.remaining.front() {
                match e {
                    Effect::BlinkSlot(n) if !to_owner => slots.push(n),
                    Effect::BlinkSlotToOwner(n) if to_owner => slots.push(n),
                    _ => break,
                }
                r.remaining.pop_front();
            }
        }
        slots
    }

    // ---- returns at a later time ----

    /// The cards waiting in each list of delayed returns.
    fn w4b19_waiting(&self) -> [Vec<(ObjId, u32)>; 5] {
        [
            self.delayed_returns.iter().map(|e| (e.0, e.1)).collect(),
            self.delayed_returns_yours.iter().map(|e| (e.0, e.1)).collect(),
            self.delayed_returns_tapped.iter().map(|e| (e.0, e.1)).collect(),
            self.delayed_returns_plus_counter
                .iter()
                .map(|e| (e.0, e.1))
                .collect(),
            self.lppa.legion.iter().map(|e| (e.0, e.1)).collect(),
        ]
    }

    /// A spell or ability has resolved: what it exiled to return later returns together.
    fn w4b19_note_later(&mut self) {
        let was = self.w4b19.waiting;
        let mut new = Vec::new();
        for (cards, was) in self.w4b19_waiting().iter().zip(was) {
            new.extend_from_slice(cards.get(was..).unwrap_or(&[]));
        }
        if new.len() > 1 {
            self.w4b19.later.push(new);
        }
    }

    /// Delayed returns were just carried out, one card at a time: the cards of each spell or
    /// ability that came back entered at the same time.
    pub(super) fn w4b19_returned(&mut self) {
        for group in std::mem::take(&mut self.w4b19.later) {
            if group.iter().any(|&(c, zcc)| self.obj(c).zcc == zcc) {
                self.w4b19.later.push(group); // still waiting
                continue;
            }
            let back: Vec<ObjId> = group
                .iter()
                .filter(|&&(c, zcc)| self.obj(c).zcc == zcc + 1)
                .map(|e| e.0)
                .collect();
            self.w4cmass_see_each_other(&back);
        }
    }
}

/// Whether `item`'s effects are those of modes chosen separately: a mode chosen twice happens twice, in
/// sequence (CR 700.2d; Moment of Reckoning, Verdant Confluence), and a set of modes is one `mode` here.
/// No script has one mode that returns two cards with two effects; one that does isn't joined.
fn w4b19_modal(item: &StackItem) -> bool {
    item.mode.is_some_and(|m| m != OMEN_MODE)
}

#[cfg(not(test))]
pub(super) fn w4b19_off() -> bool {
    false
}

/// The tests run the same game with and without this lane.
#[cfg(test)]
pub(super) fn w4b19_off() -> bool {
    tests::OFF.with(|c| c.get())
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::*;
    use crate::{CardDef, SearchFor, SearchTo, Trigger};
    use std::cell::Cell;

    thread_local! {
        /// This lane's code does nothing.
        pub(in crate::game) static OFF: Cell<bool> = const { Cell::new(false) };
        /// How often a game was copied for permanents that entered together.
        pub(in crate::game) static COPIES: Cell<usize> = const { Cell::new(0) };
    }

    const LAND: usize = 0;
    const BEAR: usize = 1;
    const WOLF: usize = 2;
    const ENTERS: usize = 3; // gains life as it enters
    const DIES: usize = 4; // gains life as it dies
    const DEVICE: usize = 5; // an artifact that does nothing
    const WATCHER: usize = 6; // gains life whenever another creature you control enters
    const SAGA: usize = 7; // its first chapter gains life
    const HYDRA: usize = 8; // enters with X +1/+1 counters
    const SPELLS: usize = 9; // the effects below, a sorcery each

    fn trigger(when: When) -> Trigger {
        Trigger {
            when,
            ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]),
        }
    }

    /// What puts several cards there: from the graveyard, the hand or the library.
    fn spells() -> Vec<CardDef> {
        let card = Filter {
            players: false,
            creatures: false,
            planeswalkers: false,
            graveyard: Some(true),
            controller: crate::Controller::You,
            ..Filter::ANY
        };
        let search = Effect::Search {
            what: SearchFor::CreatureMvAtLeast(0),
            to: SearchTo::Battlefield { tapped: false },
            n: 3,
            kicked_n: None,
        };
        let all = Effect::ReanimateAll {
            all_graveyards: false,
            max_mana_value: None,
        };
        [
            (vec![], vec![all]),
            (vec![], vec![Effect::LivingDeath]),
            (vec![], vec![Effect::EachPlayerReturnsCreatureCard]),
            (vec![], vec![Effect::CreaturesFromHandUpTo(2)]),
            (vec![], vec![search]),
            (vec![card, card], vec![Effect::Reanimate(0), Effect::Reanimate(1)]),
        ]
        .into_iter()
        .map(|(targets, fx)| CardDef::spell("Several", "{0}", false, Ability::new(targets, fx)))
        .collect()
    }

    const N_SPELLS: usize = 6;

    /// `n` seats at seat 0's first main phase, each with a library of lands.
    fn game(n: usize, seed: u64) -> Game {
        let k = Keywords::NONE;
        let land = CardDef::basic_land("Plains", crate::Color::White);
        let bear = CardDef::creature("Bear", "{1}{W}", 2, 2, k);
        let wolf = CardDef::creature("Wolf", "{2}{G}", 3, 2, Keywords::TRAMPLE);
        let mut enters = CardDef::creature("Enters", "{W}", 1, 1, k);
        enters.triggers.push(trigger(When::Enters));
        let mut dies = CardDef::creature("Dies", "{B}", 1, 1, k);
        dies.triggers.push(trigger(When::Dies));
        let mut device = CardDef::creature("Device", "{3}", 1, 1, k);
        device.types.artifact = true;
        let mut watcher = CardDef::creature("Watcher", "{1}{B}", 1, 1, k);
        watcher
            .triggers
            .push(trigger(When::AnotherCreatureYouControlEnters));
        let mut saga = CardDef::creature("Saga", "{1}{B}", 1, 1, k);
        saga.types.enchantment = true;
        saga.subtypes.push("Saga".to_string());
        saga.triggers.push(trigger(When::Chapter(1)));
        saga.triggers.push(trigger(When::Chapter(2)));
        let mut hydra = CardDef::creature("Hydra", "{X}{G}", 1, 1, k);
        hydra.enters_with_x_counters = true;
        let mut defs = vec![land, bear, wolf, enters, dies, device, watcher, saga, hydra];
        assert_eq!(defs.len(), SPELLS);
        defs.extend(spells());
        assert_eq!(defs.len(), SPELLS + N_SPELLS);
        let deck = vec![LAND; 60];
        let decks: Vec<&[usize]> = (0..n).map(|_| deck.as_slice()).collect();
        let cmd: Vec<&[usize]> = (0..n).map(|_| &[BEAR][..]).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(Arc::new(defs), &decks, &cmd, options, seed, 0);
        g.auto_pass = false;
        g.start_turn(3, 0);
        while g.step != Step::Main1 {
            g.apply(Action::PassPriority).unwrap();
        }
        g
    }

    /// A game about to cast `spell`, with `cards` where it takes them from (in turn for each seat
    /// where every player's count).
    fn ready(n: usize, seed: u64, spell: usize, cards: &[usize]) -> (Game, ObjId) {
        let mut g = game(n, seed);
        for (i, &def) in cards.iter().enumerate() {
            let (p, zone) = match spell {
                1 | 2 => (i % n, Zone::Graveyard),
                3 => (0, Zone::Hand),
                4 => (0, Zone::Library),
                _ => (0, Zone::Graveyard),
            };
            g.add_card(p, def, zone);
        }
        let c = g.add_card(0, SPELLS + spell, Zone::Hand);
        (g, c)
    }

    fn without_lane<T>(f: impl FnOnce() -> T) -> T {
        OFF.with(|c| c.set(true));
        let r = f();
        OFF.with(|c| c.set(false));
        r
    }

    /// The same actions with and without this lane, everything about both games the same all along:
    /// the state, the events, the random numbers to come. Returns how many entered at once at most.
    fn lockstep(g: Game, cast: ObjId, what: &str) -> usize {
        let (mut old, mut new) = (g.clone(), g);
        let mut most = 0;
        for step in 0..60usize {
            assert_eq!(format!("{old:?}"), format!("{new:?}"), "{what}, step {step}");
            if old.is_over() {
                break;
            }
            let legal = old.legal_actions();
            assert_eq!(legal, new.legal_actions(), "{what}, step {step}");
            let a = match step {
                0 => Action::Cast(cast),
                // Everything the spell offers first; then not always the first action.
                _ if step < 24 => legal[0],
                _ => legal[(step * 7) % legal.len()],
            };
            let before = new.battlefield.len();
            let x = without_lane(|| old.apply(a));
            let y = new.apply(a);
            assert_eq!(format!("{x:?}"), format!("{y:?}"), "{what}, step {step}");
            if step < 24 {
                most += new.battlefield.len().saturating_sub(before);
            }
        }
        most
    }

    fn copies() -> usize {
        COPIES.with(|c| c.get())
    }

    #[test]
    fn without_a_watcher_every_game_is_byte_identical() {
        for n in [2, 4] {
            for spell in 0..N_SPELLS {
                for seed in 0..5usize {
                    let cards: Vec<usize> = (0..8)
                        .map(|i| [BEAR, WOLF, ENTERS, DIES, DEVICE][(seed * 3 + i * i + spell) % 5])
                        .collect();
                    let (g, c) = ready(n, seed as u64, spell, &cards);
                    let made = copies();
                    let what = format!("spell {spell}, {n} seats, seed {seed}");
                    let entered = lockstep(g, c, &what);
                    assert!(entered >= 2, "{what}: {entered} entered");
                    assert_eq!(copies(), made, "{what}: nothing watches");
                }
            }
        }
    }

    #[test]
    fn a_watcher_that_enters_first_changes_nothing_either() {
        for n in [2, 4] {
            let (g, c) = ready(n, 7, 0, &[WATCHER, BEAR, ENTERS, DIES]);
            let made = copies();
            assert_eq!(lockstep(g, c, &format!("{n} seats")), 4);
            assert_eq!(copies(), made, "it sees them all enter");
        }
    }

    #[test]
    fn looking_again_adds_triggers_and_changes_nothing_else() {
        for n in [2, 4] {
            let mut g = game(n, 5);
            let cards: Vec<ObjId> = [ENTERS, SAGA, HYDRA, DEVICE, DIES, WATCHER]
                .into_iter()
                .map(|d| g.add_card(0, d, Zone::Graveyard))
                .collect();
            g.obj_mut(cards[2]).x = 2;
            for &c in &cards {
                g.move_to_under(c, 0);
            }
            let mut before = g.clone();
            let made = copies();
            g.w4cmass_see_each_other(&cards);
            assert_eq!(copies(), made + 5, "one for each that the watcher missed");
            let new: Vec<ObjId> = g.triggered[before.triggered.len()..]
                .iter()
                .map(|t| t.source)
                .collect();
            assert_eq!(new, vec![cards[5]; 5], "{n} seats");
            before.triggered = g.triggered.clone();
            assert_eq!(format!("{before:?}"), format!("{g:?}"), "{n} seats");
        }
    }
}
