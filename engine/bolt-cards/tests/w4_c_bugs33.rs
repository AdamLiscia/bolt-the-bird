//! Push 4, lane bugs33: the legend rule after its exemption is lost, priority in the cleanup step
//! after state-based actions, and Karmic Justice's own destruction. Helpers copied from
//! handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::{act, obj, resolve_all};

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

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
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

/// The seat pointed at: the only opponent, or seat 2 of four.
fn seat(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// A legendary creature whose ability doesn't matter here.
const LEGEND: &str = "Bruvac the Grandiloquent";

/// The seat asked for the "legend rule" now, and what it may keep.
fn asked(g: &Game) -> Option<(usize, Vec<Action>)> {
    let Some(Decision::LpPbAsk { player, why, .. }) = &g.decision else {
        return None;
    };
    assert_eq!(g.pending, Pending::Decide(*player));
    (format!("{why:?}") == "W4Legend").then(|| (*player, g.legal_actions()))
}

/// A priority stop, before which the state-based actions are checked: seat 0 casts an instant.
fn check(g: &mut Game) {
    let c = hand(g, 0, "Opt");
    act(g, Action::Cast(c));
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn on(g: &Game, all: &[ObjId]) -> bool {
    all.iter().all(|&x| zone(g, x) == Zone::Battlefield)
}

/// Seat 0 casts `spell` at `x`.
fn at(g: &mut Game, spell: &str, x: ObjId) {
    supported(spell);
    let c = hand(g, 0, spell);
    act(g, Action::Cast(c));
    act(g, Action::Target(Target::Object(x)));
}

/// A permanent that lost its abilities doesn't turn the "legend rule" off any more (CR 613.1f).
#[test]
fn a_mirror_box_without_abilities_doesnt_stop_the_legend_rule() {
    for n in [2, 4] {
        for (source, aura) in [
            ("Mirror Box", "Song of the Dryads"),
            ("Sakashima of a Thousand Faces", "Darksteel Mutation"),
        ] {
            supported(source);
            let mut g = multi(n);
            let source = put(&mut g, 0, source);
            let pair = [put(&mut g, 0, LEGEND), put(&mut g, 0, LEGEND)];
            check(&mut g);
            settle(&mut g);
            assert!(on(&g, &pair), "it works until then");
            at(&mut g, aura, source);
            advance(&mut g, |g| asked(g).is_some());
            assert!(on(&g, &[source, pair[0], pair[1]]));
            act(&mut g, Action::Pick(pair[0]));
            assert_eq!(
                (zone(&g, pair[0]), zone(&g, pair[1])),
                (Zone::Battlefield, Zone::Graveyard)
            );
        }
    }
}

/// A Sakashima that entered as a copy keeps its own other ability, until it loses its abilities.
#[test]
fn a_copying_sakashima_without_abilities_doesnt_stop_the_legend_rule() {
    for n in [2, 4] {
        let mut g = multi(n);
        let legend = put(&mut g, 0, LEGEND);
        let saka = hand(&mut g, 0, "Sakashima of a Thousand Faces");
        cast_with(&mut g, saka, |g| {
            let l = g.legal_actions();
            let copy = Action::Pick(legend);
            if l.contains(&copy) {
                copy
            } else {
                yes_or_first(g)
            }
        });
        assert_eq!(g.name_of(saka), LEGEND);
        assert!(on(&g, &[legend, saka]));
        // An Aura that leaves the name and the legendary supertype alone.
        at(&mut g, "Darksteel Mutation", saka);
        advance(&mut g, |g| asked(g).is_some());
        act(&mut g, Action::Pick(legend));
        assert_eq!(
            (zone(&g, legend), zone(&g, saka)),
            (Zone::Battlefield, Zone::Graveyard)
        );
    }
}

/// Whether a player has priority in the cleanup step.
fn in_cleanup(g: &Game) -> bool {
    g.step == Step::Cleanup && matches!(g.pending, Pending::Priority(_))
}

fn next_turn(g: &Game) -> bool {
    g.turn == 4 && matches!(g.pending, Pending::Priority(_))
}

/// CR 514.3a: a state-based action in the cleanup step is enough for the active player to get
/// priority, and another cleanup step follows.
#[test]
fn a_creature_that_dies_in_cleanup_gives_the_players_priority() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, seat(n), "Grizzly Bears");
        at(&mut g, "Giant Growth", bears);
        settle(&mut g);
        g.objects[bears.0 as usize].counters = -3; // 2/2 as soon as the +3/+3 ends
        advance(&mut g, in_cleanup);
        assert_eq!((g.turn, g.pending), (3, Pending::Priority(0)), "{n} seats");
        assert_eq!(zone(&g, bears), Zone::Graveyard);
        assert!(g.items.is_empty(), "nothing had triggered");
        // An instant now, then the next cleanup step: down to seven cards again.
        let opt = hand(&mut g, 0, "Opt");
        while g.players[0].hand.len() < 10 {
            hand(&mut g, 0, "Plains");
        }
        act(&mut g, Action::Cast(opt));
        advance(&mut g, next_turn);
        assert_eq!((zone(&g, opt), g.players[0].hand.len()), (Zone::Graveyard, 7));
    }
}

/// An Equipment that becomes unattached, and the "legend rule", are state-based actions too.
#[test]
fn other_state_based_actions_in_cleanup_give_priority_once() {
    for n in [2, 4] {
        let mut g = multi(n);
        let land = put(&mut g, 0, "Mutavault");
        act(&mut g, Action::Activate(land, 0));
        settle(&mut g);
        assert!(g.types_of(land).creature);
        let axe = put(&mut g, 0, "Bonesplitter");
        g.objects[axe.0 as usize].attached_to = Some((land, g.obj(land).zcc));
        advance(&mut g, in_cleanup);
        assert_eq!((g.turn, g.pending), (3, Pending::Priority(0)));
        assert_eq!(g.obj(axe).attached_to, None);
        for _ in 0..n {
            assert!(in_cleanup(&g));
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(
            (g.turn, g.step),
            (4, Step::Upkeep),
            "the second cleanup step has nothing"
        );

        let q = seat(n);
        let mut g = multi(n);
        let old = put(&mut g, q, LEGEND);
        at(&mut g, "Claim the Firstborn", old);
        settle(&mut g);
        put(&mut g, q, LEGEND);
        advance(&mut g, |g| asked(g).is_some());
        assert_eq!(g.step, Step::Cleanup);
        act(&mut g, Action::Pick(old));
        assert!(in_cleanup(&g));
        assert_eq!(g.pending, Pending::Priority(0));
        advance(&mut g, next_turn);
    }
}

#[test]
fn an_ordinary_cleanup_step_gives_no_priority() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        at(&mut g, "Giant Growth", bears);
        advance(&mut g, |g| in_cleanup(g) || next_turn(g));
        assert_eq!(g.turn, 4);
        assert!(on(&g, &[bears]));
    }
}

/// Ending the turn checks state-based actions before the cleanup step (CR 725.1c): the copy of a
/// spell it exiles ceases to exist there, which gives nobody priority.
#[test]
fn ending_the_turn_with_a_copy_on_the_stack_gives_no_priority_in_cleanup() {
    for spell in ["Lightning Bolt", "Reverberate", "Time Stop"] {
        supported(spell);
    }
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_with(n, 10);
        g.multi_combat = n > 2;
        let before = life(&g)[q];
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(q)));
        at(&mut g, "Reverberate", bolt);
        let mut guard = 0;
        while g.items.len() != 2
            || g.items
                .iter()
                .any(|i| g.def_of(i.source).name != "Lightning Bolt")
        {
            guard += 1;
            assert!(guard < 50, "{:?}", g.pending);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => pick(vec![Target::Player(q)])(&g),
            };
            act(&mut g, a);
        }
        while g.pending != Pending::Priority(0) {
            let a = pick(vec![Target::Player(q)])(&g);
            act(&mut g, a);
        }
        let stop = hand(&mut g, 0, "Time Stop");
        act(&mut g, Action::Cast(stop));
        advance(&mut g, |g| in_cleanup(g) || next_turn(g));
        assert_eq!((g.turn, life(&g)[q]), (4, before), "{n} seats");
        assert_eq!((zone(&g, bolt), zone(&g, stop)), (Zone::Exile, Zone::Exile));
    }
}

/// Seat `q`'s turn, seat 0 with a Karmic Justice and a Sol Ring.
fn justice(n: usize, early: bool) -> (Game, ObjId, ObjId) {
    supported("Karmic Justice");
    let mut g = multi(n);
    let mut ring = ObjId(0);
    if !early {
        ring = put(&mut g, 0, "Sol Ring");
    }
    let karmic = put(&mut g, 0, "Karmic Justice");
    if early {
        ring = put(&mut g, 0, "Sol Ring");
    }
    let q = seat(n);
    turn_of(&mut g, 3 + q as u32, q);
    (g, karmic, ring)
}

/// Seat `q` casts `spell` at `x` (if it has a target); each time Karmic Justice asks seat 0, it takes
/// a land of seat `q`. Returns how often.
fn destroyed_back(g: &mut Game, q: usize, spell: &str, x: ObjId) -> usize {
    supported(spell);
    let lands = |g: &Game| g.permanents(q).filter(|&x| g.types_of(x).land).count();
    let before = lands(g);
    let c = hand(g, q, spell);
    act(g, Action::Cast(c));
    let mut times = 0;
    run(g, |g| match g.pending {
        Pending::ChooseTarget(0) => {
            times += 1;
            let l = object_targets(g);
            assert!(l.iter().all(|&t| g.obj(t).controller == q), "that opponent's");
            let land = l.into_iter().find(|&t| g.types_of(t).land).unwrap();
            Action::Target(Target::Object(land))
        }
        Pending::ChooseTarget(_) => Action::Target(Target::Object(x)),
        _ => yes_or_first(g),
    });
    assert_eq!(lands(g), before - times);
    times
}

/// The ruling of 2023-09-01: "If a spell or ability an opponent controls destroys Karmic Justice,
/// Karmic Justice's ability will trigger." (CR 603.10a)
#[test]
fn karmic_justice_sees_its_own_destruction() {
    for n in [2, 4] {
        let q = seat(n);
        let (mut g, karmic, _) = justice(n, true);
        assert_eq!(destroyed_back(&mut g, q, "Disenchant", karmic), 1);
        assert_eq!(zone(&g, karmic), Zone::Graveyard);
        // Something else of yours: once, as ever.
        let (mut g, karmic, ring) = justice(n, true);
        assert_eq!(destroyed_back(&mut g, q, "Disenchant", ring), 1);
        assert!(on(&g, &[karmic]));
        // With the Ring, whichever goes first.
        for early in [true, false] {
            let (mut g, karmic, ring) = justice(n, early);
            assert_eq!(
                destroyed_back(&mut g, q, "Akroma's Vengeance", karmic),
                2,
                "{early}"
            );
            assert_eq!(
                (zone(&g, karmic), zone(&g, ring)),
                (Zone::Graveyard, Zone::Graveyard)
            );
        }
    }
}

#[test]
fn karmic_justice_doesnt_trigger_for_your_own_spell_or_without_abilities() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let karmic = put(&mut g, 0, "Karmic Justice");
        at(&mut g, "Disenchant", karmic);
        run(&mut g, |g| panic!("asked: {:?}", g.pending));
        assert_eq!(zone(&g, karmic), Zone::Graveyard);
        // As a Forest it has lost its ability.
        let (mut g, karmic, _) = justice(n, true);
        let song = hand(&mut g, q, "Song of the Dryads");
        cast_with(&mut g, song, pick(vec![Target::Object(karmic)]));
        assert!(g.types_of(karmic).land);
        assert_eq!(destroyed_back(&mut g, q, "Vindicate", karmic), 0);
        assert_eq!(zone(&g, karmic), Zone::Graveyard);
    }
}

/// Exiled instead of put into the graveyard, it has been destroyed all the same. Ruling on Fumigate,
/// 2024-11-08: "Creatures destroyed this way count toward the life gained even if they're put into a
/// zone other than a graveyard."
#[test]
fn karmic_justice_counts_what_is_destroyed_but_exiled() {
    supported("Rest in Peace");
    for n in [2, 4] {
        let q = seat(n);
        let (mut g, karmic, ring) = justice(n, true);
        put(&mut g, q, "Rest in Peace");
        assert_eq!(destroyed_back(&mut g, q, "Disenchant", ring), 1);
        assert_eq!(
            (zone(&g, karmic), zone(&g, ring)),
            (Zone::Battlefield, Zone::Exile)
        );
        assert_eq!(destroyed_back(&mut g, q, "Disenchant", karmic), 1, "itself");
        assert_eq!(zone(&g, karmic), Zone::Exile);
        for early in [true, false] {
            let (mut g, karmic, ring) = justice(n, early);
            put(&mut g, q, "Rest in Peace");
            assert_eq!(
                destroyed_back(&mut g, q, "Akroma's Vengeance", karmic),
                2,
                "{early}"
            );
            assert_eq!((zone(&g, karmic), zone(&g, ring)), (Zone::Exile, Zone::Exile));
        }
        // What can't be destroyed hasn't been.
        let (mut g, _, _) = justice(n, true);
        let citadel = put(&mut g, 0, "Darksteel Citadel");
        assert_eq!(destroyed_back(&mut g, q, "Vindicate", citadel), 0);
        assert!(on(&g, &[citadel]));
    }
}
