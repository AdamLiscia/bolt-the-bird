//! Push 4, lane paychoice: the player chooses how each {2/W}-type symbol is paid. Helpers copied from
//! tests/w4_c_bugs72.rs.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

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
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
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

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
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

/// The seat pointed at: the only opponent, or seat 2 of four.
fn seat(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// `p`'s lands are tapped, but for new ones: `names`, untapped (mana rocks and creatures too).
fn only_mana(g: &mut Game, p: usize, names: &[&str]) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        if g.types_of(x).land {
            g.objects[x.0 as usize].tapped = true;
        }
    }
    for n in names {
        supported(n);
        put(g, p, n);
    }
}

/// How much mana seat 0 has spent on spells this turn (what expend counts, CR 700.14).
fn spent(g: &Game) -> u32 {
    let (turn, n) = g.mana_spent_on_spells[0];
    assert_eq!(turn, g.turn);
    n
}

/// `p` casts `spell`; its symbols are paid as `answers` says, one question each, and nothing more
/// is asked before it's on the stack.
fn cast_paying(g: &mut Game, p: usize, spell: &str, answers: &[u8]) -> ObjId {
    supported(spell);
    let c = hand(g, p, spell);
    act(g, Action::Cast(c));
    for &k in answers {
        assert_eq!(g.pending, Pending::Decide(p), "{spell}: asked");
        act(g, Action::Amount(k));
    }
    assert_eq!(g.pending, Pending::Priority(p), "{spell}: {:?}", g.decision);
    assert_eq!(g.obj(c).zone, Zone::Stack);
    c
}

/// The numbers offered.
fn offered(g: &Game) -> Vec<Action> {
    assert!(matches!(g.pending, Pending::Decide(_)), "{:?}", g.pending);
    g.legal_actions()
}

fn amounts(v: &[u8]) -> Vec<Action> {
    v.iter().map(|&k| Action::Amount(k)).collect()
}

/// `p`'s lands named `name` that are untapped.
fn untapped(g: &Game, p: usize, name: &str) -> usize {
    let up = |&x: &ObjId| g.def_of(x).name == name && !g.obj(x).tapped;
    g.permanents(p).filter(up).count()
}

// CR 107.4e: "a monocolored hybrid symbol such as {2/B} can be paid with either one black mana or two
// mana of any type." CR 601.2b: "If a cost that will be paid as the spell is being cast includes hybrid
// mana symbols, the player announces the nonhybrid equivalent cost they intend to pay."

#[test]
fn a_player_chooses_how_many_are_paid_with_the_color() {
    for n in [2, 4] {
        for (k, left) in [(3u8, 3), (2, 2), (1, 1), (0, 0)] {
            let mut g = game_n(n);
            only_mana(
                &mut g,
                0,
                &["Plains", "Plains", "Plains", "Island", "Island", "Island"],
            );
            supported("Spectral Procession");
            let c = hand(&mut g, 0, "Spectral Procession");
            act(&mut g, Action::Cast(c));
            assert_eq!(offered(&g), amounts(&[3, 2, 1, 0]), "{n} seats");
            act(&mut g, Action::Amount(k));
            assert_eq!(g.obj(c).zone, Zone::Stack);
            // k of them one mana each, the rest two each
            assert_eq!(spent(&g), 6 - u32::from(k), "{n} seats: {k} with {{W}}");
            let (plains, islands) = (untapped(&g, 0, "Plains"), untapped(&g, 0, "Island"));
            assert_eq!(plains + islands, left, "{n} seats: {k} with {{W}}");
            run(&mut g, first);
            assert_eq!(g.obj(c).zone, Zone::Graveyard);
        }
    }
}

#[test]
fn only_what_can_be_paid_is_offered() {
    for n in [2, 4] {
        for (mana, want) in [
            (&["Plains"; 4][..], &[3u8, 2][..]),
            (&["Plains"; 5][..], &[3, 2, 1][..]),
            (
                &["Plains", "Plains", "Island", "Island", "Island"][..],
                &[2, 1][..],
            ),
        ] {
            let mut g = game_n(n);
            only_mana(&mut g, 0, mana);
            let c = hand(&mut g, 0, "Spectral Procession");
            act(&mut g, Action::Cast(c));
            assert_eq!(offered(&g), amounts(want), "{n} seats: {mana:?}");
        }
    }
}

#[test]
fn one_way_to_pay_is_no_question() {
    for n in [2, 4] {
        for (spell, mana, want) in [
            ("Spectral Procession", &["Plains"; 3][..], 3),
            (
                "Spectral Procession",
                &["Plains", "Plains", "Island", "Island"][..],
                4,
            ),
            ("Spectral Procession", &["Island"; 6][..], 6),
            ("Karn, Gilded Guardian", &["Plains"; 9][..], 9),
            // No such symbols: {2}{B} and {1}{G/W}{G/W}.
            ("Painful Truths", &["Swamp"; 6][..], 3),
            ("Kitchen Finks", &["Forest", "Plains", "Forest", "Plains"][..], 3),
        ] {
            let mut g = game_n(n);
            only_mana(&mut g, 0, mana);
            cast_paying(&mut g, 0, spell, &[]);
            assert_eq!(spent(&g), want, "{n} seats: {spell} with {mana:?}");
        }
    }
}

#[test]
fn each_color_is_a_question_of_its_own() {
    // Karn: {2/W}{2/U}{2/B}{2/R}{2/G}
    let six = ["Plains", "Island", "Swamp", "Mountain", "Forest", "Plains"];
    for n in [2, 4] {
        // Two for the {2/W}: the other four lands pay for the other four, one way only.
        let mut g = game_n(n);
        only_mana(&mut g, 0, &six);
        cast_paying(&mut g, 0, "Karn, Gilded Guardian", &[0]);
        assert_eq!(spent(&g), 6, "{n} seats");
        // One color each, down to the last.
        let mut g = game_n(n);
        only_mana(&mut g, 0, &six);
        cast_paying(&mut g, 0, "Karn, Gilded Guardian", &[1, 1, 1, 1, 1]);
        assert_eq!((spent(&g), untapped(&g, 0, "Plains")), (5, 1), "{n} seats");
        // The {2/R} with two.
        let mut g = game_n(n);
        only_mana(&mut g, 0, &six);
        cast_paying(&mut g, 0, "Karn, Gilded Guardian", &[1, 1, 1, 0]);
        assert_eq!(spent(&g), 6, "{n} seats");
    }
}

#[test]
fn the_choice_counts_for_what_was_spent() {
    // "Whenever you expend 4, this creature deals 2 damage to each opponent."
    supported("Teapot Slinger");
    for n in [2, 4] {
        for (k, by) in [(3, 0), (2, 2)] {
            let mut g = game_n(n);
            let slinger = put(&mut g, 0, "Teapot Slinger");
            g.objects[slinger.0 as usize].tapped = true;
            only_mana(&mut g, 0, &["Plains"; 4]);
            cast_paying(&mut g, 0, "Spectral Procession", &[k]);
            run(&mut g, first);
            let mut want = vec![40 - by; n];
            want[0] = 40;
            assert_eq!(life(&g), want, "{n} seats: {k} with {{W}}");
        }
    }
}

#[test]
fn a_reduction_takes_from_the_two() {
    // CR 601.2b, then 601.2f: the {2} is generic mana as the reduction is applied.
    supported("Jet Medallion"); // "Black spells you cast cost {1} less to cast."
    for n in [2, 4] {
        for (k, want) in [(3, 3), (2, 3), (0, 5)] {
            let mut g = game_n(n);
            put(&mut g, 0, "Jet Medallion");
            only_mana(&mut g, 0, &["Swamp"; 6]);
            cast_paying(&mut g, 0, "Beseech the Queen", &[k]);
            assert_eq!(spent(&g), want, "{n} seats: {k} with {{B}}");
        }
    }
}

#[test]
fn krrik_pays_a_symbol_announced_as_black() {
    // "For each {B} in a cost, you may pay 2 life rather than pay that mana."
    supported("K'rrik, Son of Yawgmoth");
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "K'rrik, Son of Yawgmoth");
        only_mana(&mut g, 0, &["Swamp"; 6]);
        cast_paying(&mut g, 0, "Beseech the Queen", &[3, 2]); // all as {B}, two of them with life
        assert_eq!((life(&g)[0], spent(&g)), (36, 1), "{n} seats");
        assert_eq!(untapped(&g, 0, "Swamp"), 5);
        let mut g = game_n(n);
        put(&mut g, 0, "K'rrik, Son of Yawgmoth");
        only_mana(&mut g, 0, &["Swamp"; 6]);
        cast_paying(&mut g, 0, "Beseech the Queen", &[0]); // no {B} left to pay with life
        assert_eq!((life(&g)[0], spent(&g)), (40, 6), "{n} seats");
    }
}

#[test]
fn convoke_pays_for_the_symbols_as_announced() {
    // Chief Engineer: "Artifact spells you cast have convoke." Both creatures are blue.
    for n in [2, 4] {
        let mut g = game_n(n);
        let lands = ["Plains", "Swamp", "Mountain", "Forest"];
        only_mana(&mut g, 0, &lands);
        supported("Chief Engineer");
        supported("Snapcaster Mage");
        let engineer = put(&mut g, 0, "Chief Engineer");
        let mage = put(&mut g, 0, "Snapcaster Mage");
        supported("Karn, Gilded Guardian");
        let c = hand(&mut g, 0, "Karn, Gilded Guardian");
        act(&mut g, Action::Cast(c));
        // Each land's own color with that color, the {2/U} with {2}: both creatures tap.
        let mut guard = 0;
        while let Pending::Decide(_) = g.pending {
            guard += 1;
            assert!(guard < 20);
            let l = g.legal_actions();
            let blue = format!("{:?}", g.decision).contains("color: 1,");
            let a = if blue { Action::Amount(0) } else { l[0] };
            assert!(l.contains(&a));
            act(&mut g, a);
        }
        assert_eq!(g.obj(c).zone, Zone::Stack);
        assert!(g.obj(engineer).tapped && g.obj(mage).tapped, "{n} seats");
        assert_eq!(spent(&g), 4, "{n} seats: the lands");
    }
}

#[test]
fn a_free_spell_has_no_symbols_to_pay() {
    supported("Omniscience"); // "You may cast spells from your hand without paying their mana costs."
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Omniscience");
        cast_paying(&mut g, 0, "Spectral Procession", &[]);
        assert_eq!(spent(&g), 0, "{n} seats");
    }
}

#[test]
fn another_player_chooses_for_their_own_spell() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        turn_of(&mut g, 3 + q as u32, q);
        only_mana(&mut g, q, &["Plains"; 4]);
        cast_paying(&mut g, q, "Spectral Procession", &[2]);
        assert_eq!(g.mana_spent_on_spells[q], (g.turn, 4), "{n} seats");
    }
}

#[test]
fn a_choice_isnt_kept_for_the_next_cast() {
    // The same card again, with one way to pay it: the first answer is forgotten.
    for n in [2, 4] {
        let mut g = game_n(n);
        only_mana(&mut g, 0, &["Plains"; 4]);
        let c = cast_paying(&mut g, 0, "Spectral Procession", &[2]);
        run(&mut g, first);
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        let c = cast_after_return(&mut g, c);
        assert_eq!(g.obj(c).zone, Zone::Stack);
        assert_eq!(spent(&g), 4 + 3, "{n} seats");
    }
}

/// Regrowth brings `c` back, and it's cast again with three Plains.
fn cast_after_return(g: &mut Game, c: ObjId) -> ObjId {
    supported("Regrowth");
    only_mana(g, 0, &["Forest", "Forest"]);
    let r = hand(g, 0, "Regrowth");
    g.mana_spent_on_spells[0].1 -= 2; // (Regrowth's own mana left out of the count)
    act(g, Action::Cast(r));
    run(g, |g| {
        let a = Action::Target(Target::Object(c));
        assert!(g.legal_actions().contains(&a));
        a
    });
    assert_eq!(g.obj(c).zone, Zone::Hand);
    only_mana(g, 0, &["Plains"; 3]);
    act(g, Action::Cast(c));
    c
}

#[test]
fn players_who_leave_while_the_payment_is_chosen() {
    // Another player leaves: the caster still chooses, and the spell is cast.
    let mut g = game_n(4);
    only_mana(&mut g, 0, &["Plains"; 4]);
    let c = hand(&mut g, 0, "Spectral Procession");
    act(&mut g, Action::Cast(c));
    g.concede(2);
    assert_eq!(offered(&g), amounts(&[3, 2]));
    act(&mut g, Action::Amount(2));
    assert_eq!((g.obj(c).zone, spent(&g)), (Zone::Stack, 4));
    // The caster leaves: the spell leaves with them, and the others play on.
    let mut g = game_n(4);
    only_mana(&mut g, 0, &["Plains"; 4]);
    let c = hand(&mut g, 0, "Spectral Procession");
    act(&mut g, Action::Cast(c));
    g.concede(0);
    assert_ne!(g.obj(c).zone, Zone::Stack);
    turn_of(&mut g, 4, 1);
    only_mana(&mut g, 1, &["Plains"; 4]);
    cast_paying(&mut g, 1, "Spectral Procession", &[3]);
}
