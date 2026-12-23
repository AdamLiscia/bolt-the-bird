//! 4-player sweep lane X3: already-scripted cards of lanes S7, S8, S9 and S14 whose text depends on
//! the players, at 4 seats and aimed at seat 2 (not adjacent to seat 0). Helpers copied from
//! tests/w3_s7.rs.

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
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

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// Each player's hand size.
fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

fn at(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// A Grizzly Bears for each seat.
fn bears(g: &mut Game) -> Vec<ObjId> {
    (0..4).map(|p| put(g, p, "Grizzly Bears")).collect()
}

/// Seat 0 attacks with each creature at its seat; no blocks; decisions answered with `f`, up to
/// the second main phase.
fn attack(g: &mut Game, who: &[(ObjId, usize)], f: impl Fn(&Game) -> Action) {
    while !matches!(g.pending, Pending::DeclareAttackers(0)) {
        act(g, Action::PassPriority);
    }
    for &(c, q) in who {
        act(g, Action::AttackPlayer(c, q));
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Casts a new copy of `name` from seat 0's hand.
fn cast_new(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    run(g, f);
    c
}

/// Seat 0 kills `c` with Murder, answering the rest with `f`.
fn kill(g: &mut Game, c: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(c)));
    run(g, f);
    assert_ne!(at(g, c), Zone::Battlefield);
}

/// Targets seat 2, checking that seat 0 is offered only when `any_player`, and all opponents are.
fn seat_two(any_player: bool) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let on = |q| can(g, Action::Target(Target::Player(q)));
        if on(2) {
            assert_eq!([on(0), on(1), on(3)], [any_player, true, true]);
            return Action::Target(Target::Player(2));
        }
        yes_or_first(g)
    }
}

/// Seat 2 is the one asked to sacrifice, and picks `x`.
fn seat_two_gives_up(x: ObjId, any_player: bool) -> impl FnMut(&Game) -> Action {
    let mut target = seat_two(any_player);
    move |g: &Game| {
        if can(g, Action::Pick(x)) {
            assert_eq!(g.pending, Pending::Decide(2), "its controller chooses");
            return Action::Pick(x);
        }
        target(g)
    }
}

// ---- S7

#[test]
fn rules_of_acquisition_trades_with_seat_two() {
    let mut g = game_n(4);
    let b = bears(&mut g);
    let c = hand(&mut g, 0, "Rules of Acquisition");
    let h = hands(&g);
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![obj(b[2])]));
    let owners: Vec<_> = b.iter().map(|&x| g.obj(x).controller).collect();
    assert_eq!(owners, vec![0, 1, 0, 3]);
    assert_eq!(hands(&g), vec![h[0] - 1, h[1], h[2] + 3, h[3]]);

    let mut g = game_n(4);
    let b = bears(&mut g);
    let c = hand(&mut g, 0, "Rules of Acquisition");
    let h = hands(&g);
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, |g: &Game| {
        assert!(!can(g, Action::Target(Target::Player(0))), "an opponent");
        pick(vec![Target::Player(2), obj(b[0])])(g)
    });
    let owners: Vec<_> = b.iter().map(|&x| g.obj(x).controller).collect();
    assert_eq!(owners, vec![2, 1, 2, 3]);
    assert_eq!(hands(&g), vec![h[0] - 1 + 3, h[1], h[2], h[3]]);
}

#[test]
fn captain_burnham_pings_all_three_opponents() {
    let mut g = game_n(4);
    let c = put(&mut g, 0, "Captain Michael Burnham");
    let power = g.power(c);
    for n in 1..=3 {
        let l = hand(&mut g, 0, "Plains");
        g.players[0].lands_played = 0;
        act(&mut g, Action::PlayLand(l));
        settle(&mut g);
        assert_eq!(life(&g), vec![40, 40 - n, 40 - n, 40 - n]);
        // Only the second resolution grows her, however many opponents were hit.
        assert_eq!(g.power(c), power + i32::from(n >= 2));
    }
}

#[test]
fn make_it_so_draws_for_seat_two() {
    let mut g = game_n(4);
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Make It So");
    let h = hands(&g);
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![obj(b), Target::Player(2)]));
    assert!(!g.obj(b).tapped);
    assert_eq!(hands(&g), vec![h[0] - 1, h[1], h[2] + 2, h[3]]);
}

#[test]
fn extended_absence_exiles_from_seat_two_and_pings_everyone_else() {
    let mut g = game_n(4);
    let b = bears(&mut g);
    cast_new(&mut g, "Extended Absence", pick(vec![obj(b[2])]));
    let zones: Vec<_> = b.iter().map(|&x| at(&g, x)).collect();
    let field = Zone::Battlefield;
    assert_eq!(zones, vec![field, field, Zone::Exile, field]);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
}

#[test]
fn gollum_exiles_from_seat_twos_graveyard_and_drains_all_three() {
    let mut g = game_n(4);
    let x: Vec<ObjId> = (0..4).map(|p| graveyard(&mut g, p, "Grizzly Bears")).collect();
    let mut offered = vec![];
    cast_new(&mut g, "Gollum the Abandoned", |g: &Game| {
        if offered.is_empty() {
            offered = object_targets(g);
        }
        pick(vec![obj(x[2])])(g)
    });
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, x[1..], "any opponent's graveyard, not yours");
    let zones: Vec<_> = x.iter().map(|&x| at(&g, x)).collect();
    let yard = Zone::Graveyard;
    assert_eq!(zones, vec![yard, yard, Zone::Exile, yard]);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
}

// ---- S8

#[test]
fn antagonist_incorporator_makes_borg_for_hits_on_seats_two_and_three() {
    for pay in [true, false] {
        let mut g = multi(4);
        let a = put(&mut g, 0, "Antagonist Incorporator");
        let m = put(&mut g, 0, "Memnite");
        let b = put(&mut g, 0, "Grizzly Bears");
        // Seat 2's own artifact creature isn't one of yours.
        put(&mut g, 2, "Memnite");
        attack(
            &mut g,
            &[(m, 2), (a, 3), (b, 2)],
            if pay { yes_or_first } else { no_or_first },
        );
        let l = life(&g);
        assert!(l[0] == 40 && l[1] == 40 && l[2] == 37 && l[3] < 40, "{l:?}");
        let borg: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Borg").len()).collect();
        assert_eq!(borg, vec![if pay { 2 } else { 0 }, 0, 0, 0]);
    }
}

#[test]
fn phlox_draws_for_a_countered_creature_hitting_seat_two() {
    let mut g = multi(4);
    put(&mut g, 0, "Phlox, Unorthodox Doctor");
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    g.objects[a.0 as usize].counters = 1;
    let h = hands(&g);
    attack(&mut g, &[(a, 2), (b, 3)], first);
    assert_eq!(life(&g), vec![40, 40, 37, 38]);
    assert_eq!(
        hands(&g),
        vec![h[0] + 1, h[1], h[2], h[3]],
        "only the first Bears"
    );
}

#[test]
fn stinging_vitriol_hits_and_strips_seat_two() {
    let mut g = game_n(4);
    let cards: Vec<[ObjId; 3]> = (0..4)
        .map(|p| ["Grizzly Bears", "Shock", "Forest"].map(|n| hand(&mut g, p, n)))
        .collect();
    let h = hands(&g);
    let mut target = seat_two(false);
    cast_new(&mut g, "Stinging Vitriol", |g: &Game| {
        if can(g, Action::Pick(cards[2][1])) {
            assert_eq!(g.pending, Pending::Decide(0), "you choose");
            assert!(can(g, Action::Pick(cards[2][0])) && !can(g, Action::Pick(cards[2][2])));
            return Action::Pick(cards[2][1]);
        }
        target(g)
    });
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(hands(&g), vec![h[0], h[1], h[2] - 1, h[3]]);
    assert_eq!(at(&g, cards[2][1]), Zone::Graveyard);
}

#[test]
fn crude_bent_blade_makes_seat_two_choose_a_sacrifice() {
    let mut g = game_n(4);
    let b = bears(&mut g);
    let elf = put(&mut g, 2, "Llanowar Elves");
    cast_new(&mut g, "Crude Bent Blade", seat_two_gives_up(elf, false));
    assert_eq!(at(&g, elf), Zone::Graveyard);
    assert!(b.iter().all(|&x| at(&g, x) == Zone::Battlefield));
}

#[test]
fn stony_voiced_goblins_make_all_three_opponents_discard() {
    let mut g = game_n(4);
    for p in 0..4 {
        hand(&mut g, p, "Forest");
        hand(&mut g, p, "Grizzly Bears");
    }
    let h = hands(&g);
    cast_new(&mut g, "Stony-Voiced Goblins", first);
    assert_eq!(hands(&g), vec![h[0], h[1] - 1, h[2] - 1, h[3] - 1]);
    let yards: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    assert_eq!(yards, vec![0, 1, 1, 1]);
}

// ---- S9

#[test]
fn boggart_cursecrafter_pings_all_three_opponents() {
    let mut g = game_n(4);
    put(&mut g, 0, "Boggart Cursecrafter");
    let mine = put(&mut g, 0, "Skirk Prospector");
    let theirs = put(&mut g, 2, "Skirk Prospector");
    kill(&mut g, theirs, first);
    assert_eq!(life(&g), vec![40; 4], "seat 2's Goblin isn't yours");
    kill(&mut g, mine, first);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
}

// ---- S14

#[test]
fn corrupt_court_official_makes_seat_two_discard() {
    let mut g = game_n(4);
    for p in 0..4 {
        hand(&mut g, p, "Forest");
    }
    let h = hands(&g);
    cast_new(&mut g, "Corrupt Court Official", seat_two(false));
    assert_eq!(hands(&g), vec![h[0], h[1], h[2] - 1, h[3]]);
}

#[test]
fn how_to_start_a_riot_pumps_seat_twos_creatures_only() {
    let mut g = game_n(4);
    let b = bears(&mut g);
    let m = put(&mut g, 2, "Memnite");
    let c = hand(&mut g, 0, "How to Start a Riot");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(b[3])));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    let menace: Vec<bool> = b.iter().map(|&x| g.keywords(x).has(Keywords::MENACE)).collect();
    assert_eq!(menace, vec![false, false, false, true]);
    let powers: Vec<i32> = b.iter().map(|&x| g.power(x)).collect();
    assert_eq!(powers, vec![2, 2, 4, 2]);
    assert_eq!((g.power(m), g.toughness(m)), (3, 1));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(b[2]), 2, "until end of turn");
}

#[test]
fn merciless_enforcers_pings_all_three_opponents() {
    let mut g = game_n(4);
    let e = put(&mut g, 0, "Merciless Enforcers");
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![43, 39, 39, 39], "lifelink for each");
}

#[test]
fn jecht_hits_seat_two_and_braskas_final_aeon_hits_every_opponent() {
    let mut g = multi(4);
    let j = put(&mut g, 0, "Jecht, Reluctant Guardian // Braska's Final Aeon");
    for p in 0..4 {
        for _ in 0..3 {
            put(&mut g, p, "Grizzly Bears");
        }
        hand(&mut g, p, "Forest");
        hand(&mut g, p, "Forest");
    }
    let count = |g: &Game| -> Vec<usize> { (0..4).map(|p| named(g, p, "Grizzly Bears").len()).collect() };
    let h = hands(&g);
    attack(&mut g, &[(j, 2)], yes_or_first);
    let l = life(&g);
    assert!(l[2] < 40 && [l[0], l[1], l[3]] == [40; 3], "{l:?}");
    assert_eq!(
        (g.def_of(j).name.as_str(), g.obj(j).controller),
        ("Braska's Final Aeon", 0)
    );
    assert_eq!(
        hands(&g),
        vec![h[0] + 1, h[1] - 1, h[2] - 1, h[3] - 1],
        "chapter I"
    );
    // Counted after seat 0's draw for the turn, just before chapter II.
    advance(&mut g, |g| {
        (g.turn, g.step, g.pending) == (7, Step::Draw, Pending::Priority(0))
    });
    assert_eq!(g.obj(j).lore, 1);
    let h = hands(&g);
    turn_of(&mut g, 7, 0);
    assert_eq!(g.obj(j).lore, 2);
    assert_eq!(
        hands(&g),
        vec![h[0] + 1, h[1] - 1, h[2] - 1, h[3] - 1],
        "chapter II"
    );
    assert_eq!(count(&g), vec![3; 4]);
    turn_of(&mut g, 11, 0);
    assert_eq!(count(&g), vec![3, 1, 1, 1], "chapter III");
    assert_eq!(at(&g, j), Zone::Graveyard);
}

#[test]
fn ultimecia_taps_three_boards_and_draws_for_a_hit_on_seat_two() {
    let mut g = multi(4);
    let b = bears(&mut g);
    cast_new(&mut g, "Ultimecia, Temporal Threat", first);
    let tapped: Vec<bool> = b.iter().map(|&x| g.obj(x).tapped).collect();
    assert_eq!(tapped, vec![false, true, true, true]);
    let h = hands(&g);
    attack(&mut g, &[(b[0], 2)], first);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(hands(&g), vec![h[0] + 1, h[1], h[2], h[3]]);
}

#[test]
fn mysidian_elders_wizard_pings_all_three_opponents() {
    let mut g = game_n(4);
    cast_new(&mut g, "Mysidian Elder", first);
    let wizards: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Wizard").len()).collect();
    assert_eq!(wizards, vec![1, 0, 0, 0]);
    cast_new(&mut g, "Grizzly Bears", first);
    assert_eq!(life(&g), vec![40; 4], "a creature spell");
    cast_new(&mut g, "Sol Ring", first);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
}

#[test]
fn pactdoll_terror_drains_all_three_opponents_for_one_life() {
    let mut g = game_n(4);
    cast_new(&mut g, "Pactdoll Terror", first);
    assert_eq!(life(&g), vec![41, 39, 39, 39], "one life, not one for each");
    cast_new(&mut g, "Sol Ring", first);
    assert_eq!(life(&g), vec![42, 38, 38, 38]);
}

#[test]
fn kalastria_highborn_drains_seat_two() {
    let mut g = game_n(4);
    let k = put(&mut g, 0, "Kalastria Highborn");
    let v = put(&mut g, 0, "Lightless Evangel");
    let theirs = put(&mut g, 2, "Lightless Evangel");
    kill(&mut g, theirs, seat_two(true));
    assert_eq!(life(&g), vec![40; 4], "seat 2's Vampire isn't yours");
    // Five Swamps: Murder twice is {B}{B}{B}{B}, so the last {B} pays for the trigger.
    kill(&mut g, v, seat_two(true));
    assert_eq!(life(&g), vec![42, 40, 38, 40]);
    turn_of(&mut g, 7, 0);
    kill(&mut g, k, seat_two(true));
    assert_eq!(life(&g), vec![44, 40, 36, 40], "its own death too");
}

#[test]
fn gatekeeper_of_malakir_makes_seat_two_choose_a_sacrifice() {
    for kicked in [false, true] {
        let mut g = game_n(4);
        let b = bears(&mut g);
        let elf = put(&mut g, 2, "Llanowar Elves");
        let k = hand(&mut g, 0, "Gatekeeper of Malakir");
        act(
            &mut g,
            if kicked {
                Action::CastKicked(k)
            } else {
                Action::Cast(k)
            },
        );
        run(&mut g, seat_two_gives_up(elf, true));
        assert_eq!(at(&g, elf) == Zone::Graveyard, kicked);
        assert!(b.iter().all(|&x| at(&g, x) == Zone::Battlefield));
        assert_eq!(at(&g, k), Zone::Battlefield);
    }
}
