//! Push 4 core, lane bugs19 (bolt-core game/w4c_bugs19.rs): permanents that enter at the same time see
//! each other enter (CR 603.6a), at two and four seats. Helpers copied from tests/w4_c_convoke.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::rng::Rng;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::{act, obj};
use std::sync::Arc;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 5)
}

/// `game_n` with `k` of each basic land per player.
fn game_with(n: usize, k: usize) -> Game {
    game_of(set("CMD").unwrap().defs.clone(), n, k)
}

/// `game_with` on the cards `defs`, the CMD pool's with some changed.
fn game_of(defs: Arc<Vec<CardDef>>, n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..k {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn game2() -> Game {
    game_n(2)
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
}

fn settle(g: &mut Game) {
    run(g, first);
}

/// The objects offered as targets now.
fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// The active player attacks seat `q` with `attackers`.
fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        if g.multi_combat {
            act(g, Action::AttackPlayer(a, q));
        } else {
            act(g, Action::Attack(a));
        }
    }
    act(g, Action::FinishAttacks);
}

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// The change of each player's life by `f`.
fn change(g: &mut Game, f: impl FnOnce(&mut Game)) -> Vec<i32> {
    let before = life(g);
    f(g);
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

/// `amount` for player `p`, nothing for the others.
fn only(g: &Game, p: usize, amount: i32) -> Vec<i32> {
    (0..g.n_players())
        .map(|q| if q == p { amount } else { 0 })
        .collect()
}

/// Picks or targets the cards of `want`, each once and in this order, then stops.
fn take(want: &[ObjId]) -> impl FnMut(&Game) -> Action {
    let mut left = want.to_vec();
    move |g: &Game| {
        let l = g.legal_actions();
        for i in 0..left.len() {
            for a in [Action::Pick(left[i]), Action::Target(obj(left[i]))] {
                if l.contains(&a) {
                    left.remove(i);
                    return a;
                }
            }
        }
        no_or_first(g)
    }
}

/// Seat 0 casts `name` and everything resolves.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) {
    supported(name);
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    run(g, f);
}

/// `names` in every order.
fn orders(names: &[&'static str]) -> Vec<Vec<&'static str>> {
    if names.is_empty() {
        return vec![Vec::new()];
    }
    let mut all = Vec::new();
    for i in 0..names.len() {
        let mut rest = names.to_vec();
        let first = rest.remove(i);
        for mut o in orders(&rest) {
            o.insert(0, first);
            all.push(o);
        }
    }
    all
}

fn yard(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    names.iter().map(|n| graveyard(g, p, n)).collect()
}

#[track_caller]
fn all_there(g: &Game, cards: &[ObjId]) {
    for &c in cards {
        assert_eq!(g.obj(c).zone, Zone::Battlefield, "{}", g.def_of(c).name);
    }
}

/// `run`, and how many abilities of `source` went on the stack at most at once.
fn run_counting(g: &mut Game, source: ObjId, mut f: impl FnMut(&Game) -> Action) -> usize {
    let mut most = 0;
    let mut guard = 0;
    loop {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let there = g.items.iter().filter(|i| i.source == source).count();
        most = most.max(there);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ if g.items.is_empty() && g.triggered.is_empty() => return most,
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

// ---- one list of cards ----

#[test]
fn soul_warden_sees_the_three_returned_with_it_wherever_it_is_among_them() {
    for n in [2, 4] {
        for order in orders(&["Soul Warden", "Savannah Lions", "Grizzly Bears", "Llanowar Elves"]) {
            let mut g = game_n(n);
            let cards = yard(&mut g, 0, &order);
            let c = change(&mut g, |g| cast(g, "Raise the Past", first));
            all_there(&g, &cards);
            assert_eq!(c, only(&g, 0, 3), "{order:?} at {n} seats");
        }
    }
}

#[test]
fn two_that_watch_see_each_other_and_the_rest() {
    for n in [2, 4] {
        for order in orders(&["Soul Warden", "Essence Warden", "Grizzly Bears"]) {
            let mut g = game_n(n);
            let cards = yard(&mut g, 0, &order);
            let c = change(&mut g, |g| cast(g, "Raise the Past", first));
            all_there(&g, &cards);
            assert_eq!(c, only(&g, 0, 4), "{order:?} at {n} seats: two each");
        }
    }
}

#[test]
fn one_that_was_there_already_sees_each_of_them_once() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, n / 2, "Soul Warden");
        yard(&mut g, 0, &["Savannah Lions", "Soul Warden", "Grizzly Bears"]);
        let c = change(&mut g, |g| cast(g, "Raise the Past", first));
        let mut want = only(&g, 0, 2);
        want[n / 2] = 3;
        assert_eq!(c, want, "{n} seats");
    }
}

#[test]
fn living_deaths_creatures_of_every_player_see_each_other() {
    for n in [2, 4] {
        for bears_first in [false, true] {
            let mut g = game_n(n);
            let q = n / 2;
            let mut cards = Vec::new();
            for p in 0..n {
                let mut names = vec!["Soul Warden"];
                if p == 0 || p == q {
                    names.insert(usize::from(!bears_first), "Grizzly Bears");
                }
                cards.extend(yard(&mut g, p, &names));
            }
            let c = change(&mut g, |g| cast(g, "Living Death", first));
            all_there(&g, &cards);
            // Each Warden: the other players' Wardens and two Bears.
            assert_eq!(c, vec![n as i32 + 1; n], "{n} seats, Bears first: {bears_first}");
        }
    }
}

#[test]
fn a_creature_you_control_isnt_one_another_player_returns() {
    // Corpse Knight: "another creature you control enters".
    for n in [2, 4] {
        for order in orders(&["Corpse Knight", "Grizzly Bears"]) {
            let mut g = game_n(n);
            let q = n / 2;
            yard(&mut g, 0, &["Savannah Lions", "Grizzly Bears"]);
            yard(&mut g, q, &order);
            let c = change(&mut g, |g| cast(g, "Living Death", first));
            let want: Vec<i32> = (0..n).map(|p| if p == q { 0 } else { -1 }).collect();
            assert_eq!(c, want, "{order:?} at {n} seats");
        }
    }
}

#[test]
fn exhumes_creatures_see_each_other() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let cards: Vec<ObjId> = (0..n).map(|p| graveyard(&mut g, p, "Soul Warden")).collect();
        let c = change(&mut g, |g| cast(g, "Exhume", take(&cards)));
        all_there(&g, &cards);
        assert_eq!(c, vec![n as i32 - 1; n]);
    }
}

// ---- tokens ----

#[test]
fn token_copies_created_at_once_see_each_other() {
    for n in [2, 4] {
        // Orthion: five copies of Soul Warden. It sees five, each copy the four others.
        let mut g = game_n(n);
        let warden = put(&mut g, 0, "Soul Warden");
        let orthion = put(&mut g, 0, "Orthion, Hero of Lavabrink");
        let c = change(&mut g, |g| {
            act(g, Action::Activate(orthion, 1));
            run(g, take(&[warden]));
        });
        assert_eq!(tokens(&g, 0, "Soul Warden").len(), 5);
        assert_eq!(c, only(&g, 0, 5 + 5 * 4), "{n} seats");
        // Anointed Procession: "twice that many" are created at once too.
        let mut g = game_n(n);
        let warden = put(&mut g, 0, "Soul Warden");
        put(&mut g, 0, "Anointed Procession");
        let c = change(&mut g, |g| cast(g, "Cackling Counterpart", take(&[warden])));
        assert_eq!(tokens(&g, 0, "Soul Warden").len(), 2);
        assert_eq!(c, only(&g, 0, 2 + 2), "{n} seats");
    }
}

// ---- one choice after another ----

#[test]
fn lands_a_search_finds_see_each_other_enter() {
    // Eight names with them: Field of the Dead makes a Zombie for itself and for each other land.
    for n in [2, 4] {
        for order in orders(&["Field of the Dead", "Krosan Verge", "Myriad Landscape"]) {
            let mut g = game_n(n);
            put(&mut g, 0, "Terramorphic Expanse");
            put(&mut g, 0, "Evolving Wilds");
            let cards: Vec<ObjId> = order
                .iter()
                .map(|name| g.add_card(0, cid(name), Zone::Library))
                .collect();
            cast(&mut g, "Reshape the Earth", take(&cards));
            all_there(&g, &cards);
            assert_eq!(tokens(&g, 0, "Zombie").len(), 3, "{order:?} at {n} seats");
        }
    }
}

#[test]
fn creatures_put_from_your_hand_one_by_one_see_each_other() {
    for n in [2, 4] {
        for order in orders(&["Soul Warden", "Grizzly Bears"]) {
            let mut g = game_n(n);
            let cards: Vec<ObjId> = order.iter().map(|name| hand(&mut g, 0, name)).collect();
            let tooth = hand(&mut g, 0, "Tooth and Nail");
            let c = change(&mut g, |g| {
                act(g, Action::CastModal(tooth, 1));
                run(g, take(&cards));
            });
            all_there(&g, &cards);
            assert_eq!(c, only(&g, 0, 1), "{order:?} at {n} seats");
        }
    }
}

// ---- two effects in the script for one sentence ----

#[test]
fn two_target_cards_return_together() {
    for n in [2, 4] {
        for order in orders(&["Soul Warden", "Grizzly Bears"]) {
            let mut g = game_n(n);
            let lions = put(&mut g, 0, "Savannah Lions");
            let cards = yard(&mut g, 0, &order);
            let want = [cards[0], cards[1], lions];
            let c = change(&mut g, |g| cast(g, "Victimize", take(&want)));
            all_there(&g, &cards);
            assert_eq!(c, only(&g, 0, 1), "Victimize, {order:?} at {n} seats");
        }
        // Reveillark, exiled by its controller (who gains 4 life).
        let mut g = game_n(n);
        let lark = put(&mut g, 0, "Reveillark");
        let cards = yard(&mut g, 0, &["Soul Warden", "Essence Warden"]);
        let want = [lark, cards[0], cards[1]];
        let c = change(&mut g, |g| cast(g, "Swords to Plowshares", take(&want)));
        all_there(&g, &cards);
        assert_eq!(c, only(&g, 0, 4 + 2), "Reveillark at {n} seats");
    }
}

/// Moment of Reckoning's mode with no destroys and this many returns.
fn reckoning_returns(returns: u8) -> u8 {
    // A mode for each number of destroys, from the total down, for the totals 4, 3, 2, 1 and 0.
    (returns..=4).map(|total| total + 1).sum::<u8>() - 1
}

#[test]
fn a_mode_chosen_twice_returns_one_card_after_the_other() {
    // CR 700.2d: as if that mode appeared that many times in sequence. So the first card back is
    // there as the second enters, and the second isn't as the first does.
    for n in [2, 4] {
        for (order, gained) in [
            (["Soul Warden", "Grizzly Bears"], 1),
            (["Grizzly Bears", "Soul Warden"], 0),
            (["Soul Warden", "Essence Warden"], 1),
        ] {
            let mut g = game_n(n);
            supported("Moment of Reckoning");
            let cards = yard(&mut g, 0, &order);
            let spell = hand(&mut g, 0, "Moment of Reckoning");
            let c = change(&mut g, |g| {
                act(g, Action::CastModal(spell, reckoning_returns(2)));
                run(g, take(&cards));
            });
            all_there(&g, &cards);
            assert_eq!(c, only(&g, 0, gained), "{order:?} at {n} seats");
        }
    }
}

#[test]
fn geths_summons_returns_your_card_first_and_then_the_opponents_together() {
    // Two instructions, followed in the order written (CR 608.2c); the second is one event.
    for n in [2, 4] {
        for (mine, theirs, gained) in [
            ("Soul Warden", "Grizzly Bears", 1),
            ("Grizzly Bears", "Soul Warden", 0),
        ] {
            let mut g = game_n(n);
            g.players[n - 1].poison = 3;
            let cards = [graveyard(&mut g, 0, mine), graveyard(&mut g, n - 1, theirs)];
            let c = change(&mut g, |g| cast(g, "Geth's Summons", take(&cards)));
            all_there(&g, &cards);
            assert_eq!(c, only(&g, 0, gained), "{mine}, then {theirs} at {n} seats");
        }
    }
    for order in orders(&["Soul Warden", "Grizzly Bears"]) {
        let mut g = game_n(4);
        let mut cards = vec![graveyard(&mut g, 0, "Savannah Lions")];
        for (q, name) in [1, 2].into_iter().zip(&order) {
            g.players[q].poison = 3;
            cards.push(graveyard(&mut g, q, name));
        }
        let c = change(&mut g, |g| cast(g, "Geth's Summons", take(&cards)));
        all_there(&g, &cards);
        assert_eq!(c, only(&g, 0, 1), "{order:?}: each other, not the Lions");
    }
}

#[test]
fn two_exiled_and_returned_are_gone_and_come_back_together() {
    for n in [2, 4] {
        for spell in ["Ghostly Flicker", "Displace"] {
            for order in orders(&["Soul Warden", "Grizzly Bears"]) {
                let mut g = game_n(n);
                let cards: Vec<ObjId> = order.iter().map(|name| put(&mut g, 0, name)).collect();
                let c = change(&mut g, |g| cast(g, spell, take(&cards)));
                all_there(&g, &cards);
                assert_eq!(c, only(&g, 0, 1), "{spell}, {order:?} at {n} seats");
            }
        }
    }
}

// ---- later ----

#[test]
fn what_returns_at_the_end_step_returns_together() {
    for n in [2, 4] {
        for order in orders(&["Soul Warden", "Essence Warden", "Grizzly Bears"]) {
            let mut g = game_n(n);
            let cards: Vec<ObjId> = order.iter().map(|name| put(&mut g, 0, name)).collect();
            let c = change(&mut g, |g| {
                cast(g, "Ghostway", first);
                assert!(cards.iter().all(|&x| g.obj(x).zone == Zone::Exile));
                advance(g, |g| g.turn == 4);
            });
            all_there(&g, &cards);
            assert_eq!(c, only(&g, 0, 4), "{order:?} at {n} seats");
        }
    }
}

#[test]
fn what_was_exiled_until_something_leaves_returns_together() {
    // Grasp of Fate: a permanent of each opponent.
    let mut g = game_n(4);
    let cards = [
        put(&mut g, 1, "Soul Warden"),
        put(&mut g, 2, "Grizzly Bears"),
        put(&mut g, 3, "Essence Warden"),
    ];
    cast(&mut g, "Grasp of Fate", take(&cards));
    assert!(cards.iter().all(|&x| g.obj(x).zone == Zone::Exile));
    let grasp = named(&g, 0, "Grasp of Fate");
    let c = change(&mut g, |g| cast(g, "Disenchant", take(&grasp)));
    all_there(&g, &cards);
    assert_eq!(c, [0, 2, 0, 2]);
}

// ---- one after the other ----

#[test]
fn primal_surge_puts_them_there_one_after_the_other() {
    for n in [2, 4] {
        for (first_card, second, gained) in [
            ("Soul Warden", "Grizzly Bears", 1),
            ("Grizzly Bears", "Soul Warden", 0),
        ] {
            let mut g = game_n(n);
            // The last one added is on top.
            for name in ["Think Twice", second, first_card] {
                g.add_card(0, cid(name), Zone::Library);
            }
            let c = change(&mut g, |g| cast(g, "Primal Surge", yes_or_first));
            assert_eq!(named(&g, 0, second).len(), 1);
            assert_eq!(c, only(&g, 0, gained), "{first_card} first, at {n} seats");
        }
    }
}

#[test]
fn coiling_rebirths_copy_comes_after_the_creature() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let warden = graveyard(&mut g, 0, "Soul Warden");
        let spell = hand(&mut g, 0, "Coiling Rebirth");
        let c = change(&mut g, |g| {
            act(g, Action::CastKicked(spell)); // the gift is promised
            run(g, take(&[warden]));
        });
        assert_eq!(tokens(&g, 0, "Soul Warden").len(), 1);
        // The card sees the copy; the copy wasn't there for the card.
        assert_eq!(c, only(&g, 0, 1), "{n} seats");
    }
}

#[test]
fn unfinished_businesss_equipment_comes_after_the_creature() {
    // Hero's Blade: "whenever a legendary creature you control enters".
    for n in [2, 4] {
        let mut g = game_n(n);
        let cards = yard(&mut g, 0, &["Thalia, Guardian of Thraben", "Hero's Blade"]);
        let spell = hand(&mut g, 0, "Unfinished Business");
        act(&mut g, Action::Cast(spell));
        let triggers = run_counting(&mut g, cards[1], take(&cards));
        all_there(&g, &cards);
        assert_eq!(triggers, 0, "{n} seats");
        assert_eq!(g.obj(cards[1]).attached_to, Some((cards[0], g.obj(cards[0]).zcc)));
    }
}

#[test]
fn thieves_auction_puts_each_card_there_after_the_one_before() {
    for n in [2, 4] {
        let mut g = game_with(n, 3);
        // Chosen in this order, seat 0 first; then the lands.
        let cards = [
            put(&mut g, 0, "Soul Warden"),
            put(&mut g, n - 1, "Grizzly Bears"),
            put(&mut g, 0, "Essence Warden"),
            put(&mut g, n / 2, "Savannah Lions"),
        ];
        let c = change(&mut g, |g| cast(g, "Thieves' Auction", take(&cards)));
        all_there(&g, &cards);
        for (i, &x) in cards.iter().enumerate() {
            assert_eq!(g.obj(x).controller, i % n, "{n} seats");
        }
        let mut want = vec![0; n];
        want[0] += 3; // Soul Warden: the three after it
        want[2 % n] += 1; // Essence Warden: only the Lions
        assert_eq!(c, want, "{n} seats");
    }
}

#[test]
fn delinas_copies_come_one_roll_after_the_other() {
    for n in [2, 4] {
        let mut g = multi(n);
        let warden = put(&mut g, 0, "Soul Warden");
        let delina = put(&mut g, 0, "Delina, Wild Mage");
        let c = change(&mut g, |g| {
            declare(g, n / 2, &[delina]);
            advance(g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
            act(g, Action::Target(obj(warden)));
            // 15: a copy, and she may roll again; 14: another copy.
            let seed = (0..1_000_000u64)
                .find(|&s| {
                    let mut r = Rng::new(s);
                    r.below(20) == 14 && r.below(20) == 13
                })
                .expect("a seed for these rolls");
            g.w3cg_seed(seed);
            run(g, yes_or_first);
        });
        assert_eq!(tokens(&g, 0, "Soul Warden").len(), 2, "{n} seats");
        // The card sees both, the first copy the second.
        assert_eq!(c, only(&g, 0, 2 + 1), "{n} seats");
    }
}

/// Every permanent of every player goes into their library, which holds nothing else, and all of
/// them are revealed.
#[test]
fn warp_worlds_creatures_see_each_other_and_its_enchantments_come_after_them() {
    for n in [2, 4] {
        for k in 3..7 {
            let mut g = game_with(n, k); // other shuffles each time
            let q = n / 2;
            let mut cards: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Soul Warden")).collect();
            cards.push(put(&mut g, 0, "Grizzly Bears"));
            cards.push(put(&mut g, q, "Grizzly Bears"));
            // "Whenever a creature you control enters", for each player with Bears.
            let tremors = [put(&mut g, 0, "Impact Tremors"), put(&mut g, q, "Impact Tremors")];
            for p in 0..n {
                g.players[p].library.clear();
            }
            let c = change(&mut g, |g| cast(g, "Warp World", first));
            all_there(&g, &cards);
            all_there(&g, &tremors);
            // Each Warden: the other Wardens and two Bears. No damage: the Tremors came later.
            assert_eq!(c, vec![n as i32 + 1; n], "{n} seats, {k} of each land");
        }
    }
}

// ---- at another time of the turn ----

#[test]
fn legions_initiative_returns_them_together_at_combat() {
    for n in [2, 4] {
        for order in orders(&["Soul Warden", "Essence Warden", "Grizzly Bears"]) {
            let mut g = game_n(n);
            let init = put(&mut g, 0, "Legion's Initiative");
            let cards: Vec<ObjId> = order.iter().map(|name| put(&mut g, 0, name)).collect();
            let c = change(&mut g, |g| {
                act(g, Action::Activate(init, 0));
                settle(g);
                assert!(cards.iter().all(|&x| g.obj(x).zone == Zone::Exile));
                advance(g, |g| g.step == Step::Main2);
            });
            all_there(&g, &cards);
            assert_eq!(c, only(&g, 0, 4), "{order:?} at {n} seats");
        }
    }
}

#[test]
fn nahiris_resolve_returns_them_together_at_your_next_upkeep() {
    for n in [2, 4] {
        for order in orders(&["Soul Warden", "Essence Warden", "Grizzly Bears"]) {
            let mut g = game_n(n);
            put(&mut g, 0, "Nahiri's Resolve");
            let cards: Vec<ObjId> = order.iter().map(|name| put(&mut g, 0, name)).collect();
            let c = change(&mut g, |g| {
                advance(g, |g| g.step == Step::End);
                run(g, take(&cards));
                assert!(cards.iter().all(|&x| g.obj(x).zone == Zone::Exile));
                turn_of(g, 3 + n as u32, 0);
            });
            all_there(&g, &cards);
            assert_eq!(c, only(&g, 0, 4), "{order:?} at {n} seats");
        }
    }
}

// ---- one event, one trigger ----

#[test]
fn one_or_more_that_enter_together_are_one_trigger() {
    for n in [2, 4] {
        let names = [
            "Welcoming Vampire",
            "Grizzly Bears",
            "Savannah Lions",
            "Llanowar Elves",
        ];
        for order in orders(&names) {
            let mut g = game_n(n);
            yard(&mut g, 0, &order);
            let before = g.players[0].hand.len();
            cast(&mut g, "Rise of the Dark Realms", first);
            assert_eq!(named(&g, 0, "Welcoming Vampire").len(), 1);
            assert_eq!(g.players[0].hand.len(), before + 1, "{order:?} at {n} seats");
        }
    }
}

#[test]
fn that_much_damage_counts_all_that_entered_in_one_trigger() {
    // Ingenious Artillerist: "one or more artifacts you control enter, ... that much damage".
    for n in [2, 4] {
        let names = ["Ingenious Artillerist", "Sol Ring", "Arcane Signet", "Mind Stone"];
        for order in orders(&names) {
            let mut g = game_n(n);
            let cards = yard(&mut g, 0, &order);
            let artillerist = cards[order.iter().position(|x| *x == names[0]).unwrap()];
            let spell = hand(&mut g, 0, "Eerie Ultimatum");
            let mut triggers = 0;
            let c = change(&mut g, |g| {
                act(g, Action::Cast(spell));
                triggers = run_counting(g, artillerist, take(&cards));
            });
            all_there(&g, &cards);
            let want: Vec<i32> = (0..n).map(|p| if p == 0 { 0 } else { -3 }).collect();
            assert_eq!((c, triggers), (want, 1), "{order:?} at {n} seats");
        }
    }
}

// ---- nothing else happens twice ----

#[test]
fn seeing_each_other_does_nothing_else_a_second_time() {
    // One that draws as it enters, one that enters with counters, one that asks what it copies.
    for n in [2, 4] {
        let names = [
            "Soul Warden",
            "Elvish Visionary",
            "Triskelion",
            "Phantasmal Image",
        ];
        for order in orders(&names) {
            let mut g = game_n(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let cards = yard(&mut g, 0, &order);
            let (in_hand, library) = (g.players[0].hand.len(), g.players[0].library.len());
            let mut asked = 0;
            let c = change(&mut g, |g| {
                cast(g, "Rise of the Dark Realms", |g| {
                    if matches!(g.decision, Some(Decision::EnterAsCopy { .. })) {
                        asked += 1;
                        return Action::Pick(bears);
                    }
                    first(g)
                })
            });
            let what = format!("{order:?} at {n} seats");
            all_there(&g, &cards);
            assert_eq!(c, only(&g, 0, 3), "{what}");
            assert_eq!(asked, 1, "{what}: one question");
            assert_eq!(g.players[0].hand.len(), in_hand + 1, "{what}: one card drawn");
            assert_eq!(g.players[0].library.len(), library - 1, "{what}");
            let trike = cards[order.iter().position(|x| *x == "Triskelion").unwrap()];
            assert_eq!(g.obj(trike).counters, 3, "{what}");
            assert_eq!(named(&g, 0, "Grizzly Bears").len(), 2, "{what}: the Image is one");
        }
    }
}

// ---- triggers that happen again, or not at all ----

#[test]
fn a_doubler_or_a_suppressor_among_them_counts_for_all() {
    for n in [2, 4] {
        for (artifact, gained) in [("Panharmonicon", 4), ("Torpor Orb", 0)] {
            for order in orders(&["Soul Warden", artifact, "Grizzly Bears", "Savannah Lions"]) {
                let mut g = game_n(n);
                let cards = yard(&mut g, 0, &order);
                let c = change(&mut g, |g| cast(g, "Return to the Light Realms", first));
                all_there(&g, &cards);
                assert_eq!(c, only(&g, 0, gained), "{order:?} at {n} seats");
            }
        }
    }
}

/// Animate Dead returned with other cards returns its creature with an enters trigger, after them.
#[test]
fn a_creature_that_a_returned_animate_dead_returns_comes_after_the_others() {
    for n in [2, 4] {
        for (mine, dead, gained) in [
            ("Savannah Lions", "Soul Warden", 0),
            ("Soul Warden", "Savannah Lions", 1),
        ] {
            let mut g = game_n(n);
            let cards = yard(&mut g, 0, &[mine, "Animate Dead"]);
            let theirs = graveyard(&mut g, n / 2, dead);
            let c = change(&mut g, |g| cast(g, "Return to the Light Realms", take(&[theirs])));
            all_there(&g, &cards);
            all_there(&g, &[theirs]);
            assert_eq!(c, only(&g, 0, gained), "{dead} at {n} seats");
        }
    }
}
