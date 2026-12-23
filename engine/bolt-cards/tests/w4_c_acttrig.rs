//! Push 4 core, lane acttrig: triggers on what players do (surveil, scry, search, shuffle, energy),
//! evolve, exert, and River Song's draws. Scripts in src/scripts/w4_c_acttrig.rs, engine in
//! bolt-core/src/game/w4c_acttrig.rs. Helpers copied from tests/w3_c_k.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{LpPbWhy, StackKind, MAX_SEATS};
use bolt_core::{
    Action, CommanderOptions, Decision, Event, Game, Keywords, ObjId, Pending, Step, Target, W4cActtrigAsk,
    Zone,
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// Answers the first of `want` offered; once none is, stops choosing optional targets (No, or
/// passing) if it can, else the first legal answer.
fn only(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .or_else(|| {
                [Action::No, Action::PassPriority]
                    .into_iter()
                    .find(|a| l.contains(a))
            })
            .unwrap_or(l[0])
    }
}

/// Casts `name` from seat `p`'s hand with `f` answering, and resolves everything.
fn play(g: &mut Game, p: usize, name: &str, f: impl FnMut(&Game) -> Action) {
    let c = hand(g, p, name);
    cast_with(g, c, f);
}

/// Answers `Yes` if offered, else the first of `want` offered, else the first legal answer.
fn yes_and(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut f = pick(want);
    move |g: &Game| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            f(g)
        }
    }
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.obj(id).counters
}

/// Passes to the declare attackers step of the turn going on.
fn to_attackers(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
}

fn attack(g: &mut Game, c: ObjId, q: usize) {
    if g.multi_combat {
        act(g, Action::AttackPlayer(c, q));
    } else {
        act(g, Action::Attack(c));
    }
}

fn can_attack(g: &Game, c: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Attack(x) | Action::AttackPlayer(x, _) if *x == c))
}

#[test]
fn every_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_ACTTRIG_SCRIPTED {
        supported(name);
    }
}

// ---- Surveil ----

#[test]
fn whispering_snitch_triggers_on_your_first_surveil_each_turn() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        put(&mut g, 0, "Whispering Snitch");
        play(&mut g, 0, "Curate", first);
        let mut want = vec![39; seats];
        want[0] = 41;
        assert_eq!(life(&g), want, "{seats} seats: each opponent, and you gain 1");
        play(&mut g, 0, "Curate", first);
        assert_eq!(life(&g), want, "{seats} seats: only the first time each turn");
        turn_of(&mut g, 4, seats - 1);
        play(&mut g, seats - 1, "Curate", first);
        assert_eq!(life(&g), want, "{seats} seats: another player surveiled");
        turn_of(&mut g, 8, 0);
        play(&mut g, 0, "Curate", first);
        assert_eq!(g.players[0].life, 42, "{seats} seats: a new turn");
    }
}

#[test]
fn whispering_snitch_counts_each_player_apart() {
    let mut g = multi(4);
    put(&mut g, 0, "Whispering Snitch");
    put(&mut g, 2, "Whispering Snitch");
    // Seat 2 surveils on seat 0's turn, before seat 0 does: each player's first.
    let theirs = hand(&mut g, 2, "Consider");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(2));
    cast_with(&mut g, theirs, first);
    assert_eq!(life(&g), [39, 39, 41, 39]);
    turn_of(&mut g, 7, 0);
    play(&mut g, 0, "Curate", first);
    assert_eq!(life(&g), [40, 38, 40, 38]);
}

/// Ruling: a surveil from before it entered was the first one that turn.
#[test]
fn whispering_snitch_entering_later_missed_the_first_surveil() {
    let mut g = multi(4);
    let snitch = hand(&mut g, 0, "Whispering Snitch");
    play(&mut g, 0, "Curate", first);
    cast_with(&mut g, snitch, first);
    assert_eq!(g.obj(snitch).zone, Zone::Battlefield);
    play(&mut g, 0, "Curate", first);
    assert_eq!(life(&g), [40; 4], "it was the second time this turn");
}

#[test]
fn thoughtbound_phantasm_grows_and_attacks_at_three_counters() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let ph = put(&mut g, 0, "Thoughtbound Phantasm");
        put(&mut g, 0, "Grizzly Bears"); // so there is an attack to declare
        g.objects[ph.0 as usize].counters = 1;
        play(&mut g, 0, "Curate", first);
        assert_eq!(counters(&g, ph), 2);
        to_attackers(&mut g);
        assert!(!can_attack(&g, ph), "{seats} seats: two counters, defender");
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.step == Step::Main2);
        turn_of(&mut g, 7, 0);
        play(&mut g, 0, "Curate", first);
        assert_eq!(counters(&g, ph), 3);
        to_attackers(&mut g);
        assert!(can_attack(&g, ph), "{seats} seats: three counters");
        attack(&mut g, ph, seats - 1);
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.players[seats - 1].life, 35, "{seats} seats");
    }
}

/// Ruling: with an empty library you still surveiled.
#[test]
fn surveil_with_an_empty_library_still_counts() {
    let mut g = multi(4);
    let ph = put(&mut g, 0, "Thoughtbound Phantasm");
    let sewers = hand(&mut g, 0, "Undercity Sewers");
    g.players[0].library.clear();
    act(&mut g, Action::PlayLand(sewers));
    settle(&mut g);
    assert_eq!(counters(&g, ph), 1);
}

#[test]
fn mirko_grows_and_returns_a_smaller_creature_with_a_finality_counter() {
    let mut g = multi(4);
    let mirko = put(&mut g, 0, "Mirko, Obsessive Theorist");
    let before = counters(&g, mirko);
    play(&mut g, 0, "Curate", first);
    assert_eq!(counters(&g, mirko), before + 1);
    g.objects[mirko.0 as usize].counters = 3;
    let small = graveyard(&mut g, 0, "Grizzly Bears");
    let small2 = graveyard(&mut g, 0, "Grizzly Bears");
    let big = graveyard(&mut g, 0, "Colossal Dreadmaw");
    let theirs = graveyard(&mut g, 2, "Grizzly Bears");
    let mut offered = Vec::new();
    advance(&mut g, |g| g.step == Step::End);
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = object_targets(g);
        }
        yes_and(vec![Target::Object(small2)])(g)
    });
    assert!(offered.contains(&small) && offered.contains(&small2));
    assert!(!offered.contains(&big), "not less power than Mirko's");
    assert!(!offered.contains(&theirs), "your graveyard");
    assert_eq!(g.obj(small2).zone, Zone::Battlefield);
    assert_eq!(g.obj(small2).controller, 0);
    assert!(g.obj(small2).finality);
    assert_eq!(g.obj(small).zone, Zone::Graveyard);
}

/// CR 122.6, 122.6a: the creature enters with a counter that Mirko's controller puts on it. That
/// triggers what looks for it, once, beside what looks for it entering. All Will Be One deals as much
/// damage as counters were put; an opponent's Vorinclex makes it none.
#[test]
fn mirkos_finality_counter_is_a_counter_you_put_on_the_creature() {
    let cases = [
        (
            vec!["Impact Tremors", "All Will Be One"],
            None,
            true,
            [40, 39, 38, 39],
        ),
        (
            vec!["Impact Tremors", "The Great Goblin"],
            None,
            true,
            [40, 39, 37, 39],
        ),
        (
            vec!["All Will Be One", "Doubling Season"],
            None,
            true,
            [40, 40, 38, 40],
        ),
        (
            vec!["All Will Be One", "The Great Goblin"],
            Some("Vorinclex, Monstrous Raider"),
            false,
            [40; 4],
        ),
    ];
    for (mine, theirs, finality, lives) in cases {
        let mut g = multi(4);
        let mirko = put(&mut g, 2, "Mirko, Obsessive Theorist"); // borrowed
        g.objects[mirko.0 as usize].controller = 0;
        g.objects[mirko.0 as usize].counters = 3;
        for name in &mine {
            put(&mut g, 0, name);
        }
        if let Some(name) = theirs {
            put(&mut g, 1, name);
        }
        let goblin = graveyard(&mut g, 0, "Goblin Piledriver");
        advance(&mut g, |g| g.step == Step::End);
        run(&mut g, yes_and(vec![Target::Object(goblin), Target::Player(2)]));
        assert_eq!(g.obj(goblin).zone, Zone::Battlefield, "{mine:?}, {theirs:?}");
        assert_eq!(g.obj(goblin).finality, finality, "{mine:?}, {theirs:?}");
        assert_eq!(life(&g), lives, "{mine:?}, {theirs:?}");
    }
}

// ---- River Song ----

#[test]
fn river_song_draws_from_the_bottom() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let foe = seats - 1;
        put(&mut g, foe, "River Song");
        turn_of(&mut g, 4, foe);
        let bottom: Vec<ObjId> = g.players[foe].library[..2].to_vec();
        let top = *g.players[foe].library.last().unwrap();
        let n = g.players[foe].library.len();
        play(&mut g, foe, "Night's Whisper", first);
        for c in bottom {
            assert_eq!(g.obj(c).zone, Zone::Hand, "{seats} seats: the bottom two");
        }
        assert_eq!(g.players[foe].library.last(), Some(&top), "the top stays");
        assert_eq!(g.players[foe].library.len(), n - 2);
        // Anyone else still draws from the top.
        turn_of(&mut g, 8, 0);
        let top = *g.players[0].library.last().unwrap();
        play(&mut g, 0, "Night's Whisper", first);
        assert_eq!(g.obj(top).zone, Zone::Hand, "{seats} seats");
    }
}

#[test]
fn river_song_hits_an_opponent_who_scries_surveils_or_searches() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let foe = seats / 2; // not next to seat 0 with four players
        let river = put(&mut g, 0, "River Song");
        play(&mut g, 0, "Curate", first);
        play(&mut g, 0, "Rampant Growth", first);
        assert_eq!(counters(&g, river), 0, "{seats} seats: not an opponent");
        turn_of(&mut g, 4, foe);
        let mut left = 40;
        for (n, name) in ["Curate", "Opt", "Rampant Growth"].into_iter().enumerate() {
            play(&mut g, foe, name, first);
            let n = n as i32 + 1;
            left -= 2 + n; // its power with the new counter
            assert_eq!(counters(&g, river), n, "{seats} seats: {name}");
            assert_eq!(g.players[foe].life, left, "{seats} seats: {name}");
        }
        for q in (0..seats).filter(|&q| q != foe) {
            assert_eq!(g.players[q].life, 40, "{seats} seats: that player only");
        }
    }
}

/// Every kind of search is one search, whatever it finds.
#[test]
fn river_song_sees_each_search_once() {
    for name in [
        "Demonic Tutor",
        "Vampiric Tutor",
        "Worldly Tutor", // the library has no creature
        "Lay of the Land",
        "Cultivate",
        "Attune with Aether",
        "Realms Uncharted",
        "Intuition",
    ] {
        let mut g = multi(4);
        let river = put(&mut g, 0, "River Song");
        turn_of(&mut g, 4, 2);
        play(&mut g, 2, name, first);
        assert_eq!(counters(&g, river), 1, "{name}");
    }
    for name in ["Evolving Wilds", "Scion of the Ur-Dragon"] {
        let mut g = multi(4);
        let river = put(&mut g, 0, "River Song");
        let c = put(&mut g, 2, name);
        turn_of(&mut g, 4, 2);
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        assert_eq!(counters(&g, river), 1, "{name}");
    }
}

#[test]
fn river_song_sees_a_search_someone_else_caused() {
    let mut g = multi(4);
    let river = put(&mut g, 0, "River Song");
    let bears = put(&mut g, 2, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    play(&mut g, 1, "Path to Exile", yes_and(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert_eq!(counters(&g, river), 1);
    assert_eq!(life(&g), [40, 40, 37, 40], "the player who searched");
}

#[test]
fn river_song_ignores_searches_that_did_not_happen_or_of_another_library() {
    let mut g = multi(4);
    let river = put(&mut g, 0, "River Song");
    put(&mut g, 0, "Stranglehold");
    turn_of(&mut g, 4, 2);
    play(&mut g, 2, "Rampant Growth", first);
    assert_eq!(counters(&g, river), 0, "they can't search");

    let mut g = multi(4);
    let river = put(&mut g, 0, "River Song");
    g.add_card(1, cid("Grizzly Bears"), Zone::Library);
    turn_of(&mut g, 4, 2);
    play(&mut g, 2, "Bribery", pick(vec![Target::Player(1)]));
    assert_eq!(counters(&g, river), 0, "not their library");
}

// ---- Widespread Panic ----

/// Resolves everything, returning the seats asked to put a card from hand on top.
fn panicked(g: &mut Game, mut f: impl FnMut(&Game) -> Action) -> Vec<usize> {
    let mut asked = Vec::new();
    run(g, |g| {
        if let (Some(Decision::HandToTop { .. }), Pending::Decide(q)) = (&g.decision, g.pending) {
            asked.push(q);
        }
        f(g)
    });
    asked
}

#[test]
fn widespread_panic_makes_the_shuffler_put_a_card_on_top() {
    for seats in [2, 4] {
        let foe = seats / 2;
        let mut g = multi(seats);
        put(&mut g, 0, "Widespread Panic");
        turn_of(&mut g, 4, foe);
        let c = hand(&mut g, foe, "Rampant Growth");
        let keep = hand(&mut g, foe, "Grizzly Bears");
        let n = g.players[foe].hand.len();
        act(&mut g, Action::Cast(c));
        let asked = panicked(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Pick(keep)) {
                Action::Pick(keep) // a card of their choice
            } else {
                l[0]
            }
        });
        assert_eq!(asked, [foe], "{seats} seats");
        assert_eq!(g.players[foe].library.last(), Some(&keep), "{seats} seats");
        assert_eq!(g.players[foe].hand.len(), n - 2, "{seats} seats");
    }
}

#[test]
fn widespread_panic_applies_to_its_own_controller_and_needs_a_card() {
    let mut g = multi(4);
    put(&mut g, 0, "Widespread Panic");
    let c = hand(&mut g, 0, "Rampant Growth");
    act(&mut g, Action::Cast(c));
    assert_eq!(panicked(&mut g, first), [0]);
    g.players[0].hand.clear();
    let c = hand(&mut g, 0, "Rampant Growth");
    act(&mut g, Action::Cast(c));
    assert!(panicked(&mut g, first).is_empty(), "no card in hand");
}

#[test]
fn widespread_panic_ignores_a_shuffle_another_players_spell_caused() {
    let mut g = multi(4);
    put(&mut g, 0, "Widespread Panic");
    let bears = put(&mut g, 2, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    let c = hand(&mut g, 1, "Path to Exile");
    act(&mut g, Action::Cast(c));
    let asked = panicked(&mut g, yes_and(vec![Target::Object(bears)]));
    assert!(asked.is_empty(), "seat 2 shuffled, but seat 1's spell caused it");
    // Timetwister: each player shuffles, one of them its controller.
    turn_of(&mut g, 5, 2);
    let c = hand(&mut g, 2, "Timetwister");
    act(&mut g, Action::Cast(c));
    assert_eq!(panicked(&mut g, first), [2]);
}

#[test]
fn widespread_panic_sees_a_spell_shuffle_itself_in() {
    let mut g = multi(4);
    put(&mut g, 0, "Widespread Panic");
    turn_of(&mut g, 4, 2);
    let c = hand(&mut g, 2, "Blue Sun's Zenith");
    act(&mut g, Action::CastX(c, 1));
    assert_eq!(panicked(&mut g, pick(vec![Target::Player(2)])), [2]);
}

// ---- Energy ----

#[test]
fn brotherhood_scribe_needs_metalcraft_and_pumps_on_your_turn() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let scribe = put(&mut g, 0, "Brotherhood Scribe");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, seats - 1, "Grizzly Bears");
        put(&mut g, 0, "Sol Ring");
        put(&mut g, 0, "Sol Ring");
        assert!(!g.legal_actions().contains(&Action::Activate(scribe, 0)));
        put(&mut g, 0, "Sol Ring");
        act(&mut g, Action::Activate(scribe, 0));
        settle(&mut g);
        assert_eq!(g.players[0].energy, 1);
        assert_eq!((g.power(bears), g.toughness(bears)), (3, 3), "{seats} seats");
        assert_eq!((g.power(scribe), g.toughness(scribe)), (2, 4), "{seats} seats");
        assert_eq!(g.power(theirs), 2, "{seats} seats: creatures you control");
        play(&mut g, 0, "Attune with Aether", first);
        assert_eq!(g.players[0].energy, 3);
        assert_eq!(g.power(bears), 4, "{seats} seats: two {{E}} at once, one trigger");
    }
}

#[test]
fn brotherhood_scribe_sees_proliferated_energy_only_on_your_turn() {
    fn energy(g: &Game) -> Action {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::Proliferate { .. })) {
            if l.contains(&Action::Mode(0)) {
                Action::Mode(0)
            } else {
                Action::Yes
            }
        } else {
            l[0]
        }
    }
    let mut g = multi(4);
    put(&mut g, 0, "Brotherhood Scribe");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.players[0].energy = 2;
    play(&mut g, 0, "Contentious Plan", energy);
    assert_eq!(g.players[0].energy, 3);
    assert_eq!(g.power(bears), 3);
    turn_of(&mut g, 4, 2);
    play(&mut g, 2, "Contentious Plan", energy);
    assert_eq!(g.players[0].energy, 4);
    assert_eq!(g.power(bears), 2, "not your turn");
}

// ---- Evolve ----

#[test]
fn watchful_radstag_copies_itself_as_it_evolves() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let stag = put(&mut g, 0, "Watchful Radstag");
        for _ in 0..3 {
            put(&mut g, 0, "Forest");
        }
        play(&mut g, 0, "Llanowar Elves", first);
        assert_eq!(counters(&g, stag), 0, "{seats} seats: not bigger");
        play(&mut g, 0, "Serra Angel", first);
        assert_eq!(counters(&g, stag), 1, "{seats} seats");
        let copies = tokens(&g, 0, "Watchful Radstag");
        assert_eq!(copies.len(), 1, "{seats} seats");
        assert_eq!(counters(&g, copies[0]), 0, "a copy has no counters");
        // The copy evolves too, and each makes another.
        play(&mut g, 0, "Colossal Dreadmaw", first);
        assert_eq!(counters(&g, stag), 2, "{seats} seats");
        assert_eq!(counters(&g, copies[0]), 1, "{seats} seats");
        assert_eq!(tokens(&g, 0, "Watchful Radstag").len(), 3, "{seats} seats");
        // Another player's creature is nothing to it.
        turn_of(&mut g, 4, seats - 1);
        play(&mut g, seats - 1, "Colossal Dreadmaw", first);
        assert_eq!(counters(&g, stag), 2, "{seats} seats");
    }
}

/// Rulings: evolve uses the last known stats of a creature that left; the token is still made if the
/// Radstag is gone.
#[test]
fn watchful_radstag_uses_last_known_information() {
    let mut g = multi(4);
    let stag = put(&mut g, 0, "Watchful Radstag");
    for _ in 0..2 {
        put(&mut g, 0, "Plains");
    }
    let angel = hand(&mut g, 0, "Serra Angel");
    let swords = hand(&mut g, 0, "Swords to Plowshares");
    act(&mut g, Action::Cast(angel));
    advance(&mut g, |g| {
        g.obj(angel).zone == Zone::Battlefield && g.items.len() == 1 && g.pending == Pending::Priority(0)
    });
    act(&mut g, Action::Cast(swords));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Exile);
    assert_eq!(counters(&g, stag), 1, "it was 4/4");
    assert_eq!(tokens(&g, 0, "Watchful Radstag").len(), 1);

    // Gone with "whenever this creature evolves" on the stack: copied as it last was.
    let (mut g, stag) = evolved_copy("Synth Infiltrator", false);
    play(
        &mut g,
        0,
        "Swords to Plowshares",
        pick(vec![Target::Object(stag)]),
    );
    assert_eq!(g.obj(stag).zone, Zone::Exile);
    assert_eq!(g.def_of(stag).name, "Synth Infiltrator", "its card again");
    let made = tokens(&g, 0, "Watchful Radstag");
    assert_eq!(made.len(), 1);
    assert!(is_synth(&g, made[0]), "with the copy's exceptions");

    // A copy effect lane C didn't make.
    let (mut g, stag) = evolved_copy("Phyrexian Metamorph", false);
    play(
        &mut g,
        0,
        "Swords to Plowshares",
        pick(vec![Target::Object(stag)]),
    );
    assert_eq!(g.def_of(stag).name, "Phyrexian Metamorph");
    assert_eq!(tokens(&g, 0, "Watchful Radstag").len(), 1);
}

/// Casts `name` for seat 0 as a copy of `of`.
fn enter_as(g: &mut Game, name: &str, of: ObjId) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, choosing(of));
    assert_eq!(g.def_of(c).name, g.def_of(of).name, "{name}");
    untap_lands(g, 0);
    c
}

/// Picks `x` if offered, else the first legal answer.
fn choosing(x: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(x)) {
            Action::Pick(x)
        } else {
            l[0]
        }
    }
}

fn untap_lands(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        if g.types_of(x).land {
            g.objects[x.0 as usize].tapped = false;
        }
    }
}

fn is_synth(g: &Game, id: ObjId) -> bool {
    g.types_of(id).artifact && g.has_subtype(id, "Synth")
}

/// Seat 0's `name`, a copy of seat 2's Watchful Radstag (or the card itself), has just evolved: only
/// its copy trigger is on the stack. `taq`: seat 0 has Ojer Taq.
fn evolved_copy(name: &str, taq: bool) -> (Game, ObjId) {
    let mut g = multi(4);
    let stag = if name == "Watchful Radstag" {
        put(&mut g, 0, name)
    } else {
        let theirs = put(&mut g, 2, "Watchful Radstag");
        enter_as(&mut g, name, theirs)
    };
    if taq {
        put(
            &mut g,
            0,
            "Ojer Taq, Deepest Foundation // Temple of Civilization",
        );
    }
    let dreadmaw = hand(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::Cast(dreadmaw));
    advance(&mut g, |g| {
        g.obj(stag).counters == 1 && g.items.len() == 1 && g.pending == Pending::Priority(0)
    });
    untap_lands(&mut g, 0);
    (g, stag)
}

/// "Three times that many of those tokens are created instead", whether or not the source is still
/// there.
#[test]
fn ojer_taq_triples_the_tokens_of_a_source_that_stayed_left_or_came_back() {
    for name in ["Watchful Radstag", "Synth Infiltrator"] {
        for answer in ["", "Swords to Plowshares", "Cloudshift"] {
            let (mut g, stag) = evolved_copy(name, true);
            let bears = put(&mut g, 3, "Grizzly Bears");
            if answer.is_empty() {
                settle(&mut g);
            } else {
                let c = hand(&mut g, 0, answer);
                act(&mut g, Action::Cast(c));
                act(&mut g, Action::Target(Target::Object(stag)));
                run(&mut g, choosing(bears)); // what Synth Infiltrator comes back as
            }
            let made = tokens(&g, 0, "Watchful Radstag");
            assert_eq!(made.len(), 3, "{name}, {answer}");
            for t in made {
                assert_eq!(is_synth(&g, t), name == "Synth Infiltrator", "{name}, {answer}");
            }
        }
    }
}

/// CR 400.7: what comes back is a new object, here a copy of something else. The token is still a copy
/// of what evolved.
#[test]
fn a_radstag_copy_that_came_back_as_something_else_is_copied_as_it_was() {
    let (mut g, stag) = evolved_copy("Synth Infiltrator", false);
    let bears = put(&mut g, 3, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cloudshift");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(stag)));
    run(&mut g, choosing(bears));
    assert_eq!(g.def_of(stag).name, "Grizzly Bears");
    let made = tokens(&g, 0, "Watchful Radstag");
    assert_eq!(made.len(), 1);
    assert!(is_synth(&g, made[0]));
}

#[test]
fn a_counter_from_elsewhere_is_not_evolving() {
    let mut g = multi(4);
    let stag = put(&mut g, 0, "Watchful Radstag");
    g.objects[stag.0 as usize].counters = 1;
    play(&mut g, 0, "Contentious Plan", |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(stag)) {
            Action::Pick(stag)
        } else if matches!(g.decision, Some(Decision::Proliferate { .. })) {
            Action::Yes
        } else {
            l[0]
        }
    });
    assert_eq!(counters(&g, stag), 2);
    assert!(tokens(&g, 0, "Watchful Radstag").is_empty());
}

// ---- Exert ----

#[test]
fn glorybringer_is_exerted_as_it_attacks() {
    for seats in [2, 4] {
        let foe = seats / 2;
        let mut g = multi(seats);
        let gb = put(&mut g, 0, "Glorybringer");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, foe, "Serra Angel");
        let dragon = put(&mut g, foe, "Shivan Dragon");
        let far = put(&mut g, seats - 1, "Colossal Dreadmaw");
        to_attackers(&mut g);
        attack(&mut g, gb, foe);
        act(&mut g, Action::FinishAttacks);
        assert_eq!(
            g.pending,
            Pending::Decide(0),
            "{seats} seats: asked before priority"
        );
        assert!(matches!(
            g.decision,
            Some(Decision::LaneW4cActtrig(W4cActtrigAsk::Exert { .. }))
        ));
        assert_eq!(g.legal_actions(), [Action::Pick(gb), Action::No]);
        act(&mut g, Action::Pick(gb));
        let mut offered = Vec::new();
        run(&mut g, |g| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                offered = object_targets(g);
            }
            pick(vec![Target::Object(angel)])(g)
        });
        assert!(
            offered.contains(&angel) && offered.contains(&far),
            "{seats} seats"
        );
        assert!(!offered.contains(&dragon) && !offered.contains(&bears) && !offered.contains(&gb));
        assert_eq!(g.obj(angel).zone, Zone::Graveyard, "{seats} seats: 4 damage");
        advance(&mut g, |g| g.step == Step::Main2);
        // The other players' untap steps don't matter; its controller's next one does.
        turn_of(&mut g, 4, foe);
        turn_of(&mut g, 7, 0);
        assert!(g.obj(gb).tapped, "{seats} seats: not in the next untap step");
        turn_of(&mut g, 11, 0);
        assert!(!g.obj(gb).tapped, "{seats} seats: only the next one");
    }
}

#[test]
fn exerting_can_be_declined_and_is_asked_once_per_attacker() {
    let mut g = multi(4);
    let gb = put(&mut g, 0, "Glorybringer");
    let droid = put(&mut g, 0, "Clockwork Droid");
    let home = put(&mut g, 0, "Clockwork Droid");
    let angel = put(&mut g, 2, "Serra Angel");
    to_attackers(&mut g);
    attack(&mut g, gb, 2);
    attack(&mut g, droid, 3);
    act(&mut g, Action::FinishAttacks);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Pick(gb)) && l.contains(&Action::Pick(droid)));
    assert!(!l.contains(&Action::Pick(home)), "it didn't attack");
    act(&mut g, Action::Pick(droid));
    assert_eq!(g.legal_actions(), [Action::Pick(gb), Action::No]);
    act(&mut g, Action::No);
    let mut scried = 0;
    run(&mut g, |g| {
        scried += matches!(g.decision, Some(Decision::Scry { .. })) as u32;
        first(g)
    });
    assert_eq!(scried, 1);
    assert!(g.keywords(droid).has(Keywords::UNBLOCKABLE));
    assert_eq!(g.obj(angel).damage, 0, "Glorybringer wasn't exerted");
    advance(&mut g, |g| g.step == Step::Main2);
    turn_of(&mut g, 7, 0);
    assert!(g.obj(droid).tapped);
    assert!(!g.obj(gb).tapped);
}

/// Ruling: a creature you exert may be exerted with nothing to target.
#[test]
fn glorybringer_may_be_exerted_without_a_target() {
    let mut g = multi(4);
    let gb = put(&mut g, 0, "Glorybringer");
    let dragon = put(&mut g, 2, "Shivan Dragon");
    to_attackers(&mut g);
    attack(&mut g, gb, 2);
    act(&mut g, Action::FinishAttacks);
    act(&mut g, Action::Pick(gb));
    settle(&mut g);
    assert_eq!(g.obj(dragon).damage, 0);
    advance(&mut g, |g| g.step == Step::Main2);
    turn_of(&mut g, 7, 0);
    assert!(g.obj(gb).tapped);
}

/// Ruling: if you exert a creature you don't own and its owner gets it back, it untaps during that
/// player's untap step.
#[test]
fn an_exerted_borrowed_creature_untaps_for_its_owner() {
    let mut g = multi(4);
    let gb = put(&mut g, 2, "Glorybringer");
    g.objects[gb.0 as usize].controller = 0;
    to_attackers(&mut g);
    attack(&mut g, gb, 3);
    act(&mut g, Action::FinishAttacks);
    assert_eq!(g.pending, Pending::Decide(0), "its controller's choice");
    act(&mut g, Action::Pick(gb));
    settle(&mut g);
    advance(&mut g, |g| g.step == Step::Main2);
    assert!(g.obj(gb).tapped);
    g.objects[gb.0 as usize].controller = 2;
    turn_of(&mut g, 5, 2);
    assert!(
        !g.obj(gb).tapped,
        "seat 0 exerted it, so seat 2's untap step untaps it"
    );
}

/// CR 701.43c, 800.4a: the owner of a borrowed attacker concedes while its controller is asked. It left
/// with them, so it can't be exerted; the game goes on.
#[test]
fn a_creature_whose_owner_concedes_is_no_longer_offered_to_exert() {
    for alone in [true, false] {
        let mut g = multi(4);
        let gb = put(&mut g, 2, "Glorybringer");
        g.objects[gb.0 as usize].controller = 0;
        let mine = put(&mut g, 0, "Glorybringer");
        let angel = put(&mut g, 3, "Serra Angel");
        to_attackers(&mut g);
        attack(&mut g, gb, 3);
        if !alone {
            attack(&mut g, mine, 3);
        }
        act(&mut g, Action::FinishAttacks);
        assert!(g.legal_actions().contains(&Action::Pick(gb)));
        g.concede(2);
        assert_eq!(g.pending, Pending::Decide(0), "still asked");
        if alone {
            assert_eq!(g.legal_actions(), [Action::No]);
            act(&mut g, Action::No);
        } else {
            assert_eq!(g.legal_actions(), [Action::Pick(mine), Action::No]);
            act(&mut g, Action::Pick(mine)); // and nothing more is asked
            run(&mut g, pick(vec![Target::Object(angel)]));
            assert_eq!(g.obj(angel).zone, Zone::Graveyard);
        }
        assert_eq!(g.pending, Pending::Priority(0));
        advance(&mut g, |g| g.step == Step::Main2);
    }
}

// ---- Nothing changes without these cards ----

/// A game with this lane's hooks off, and the same one with them forced on, run move for move alike.
#[test]
fn the_hooks_are_inert_without_the_cards() {
    fn log(on: bool, seats: usize) -> (Vec<String>, String) {
        let mut g = multi(seats);
        assert!(!g.w4cacttrig.on, "no card of the lane is in this game");
        g.w4cacttrig.on = on;
        let mut out = Vec::new();
        let bears = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Gyre Sage");
        for name in [
            "Curate",
            "Opt",
            "Rampant Growth",
            "Attune with Aether",
            "Contentious Plan",
            "Serra Angel",
        ] {
            let c = hand(&mut g, 0, name);
            out.push(format!("{:?}", act(&mut g, Action::Cast(c))));
            let mut guard = 0;
            while !g.items.is_empty() || !g.triggered.is_empty() || !matches!(g.pending, Pending::Priority(_))
            {
                guard += 1;
                assert!(guard < 500, "{name}");
                out.push(format!("{:?} {:?}", g.decision, g.legal_actions()));
                let a = if matches!(g.pending, Pending::Priority(_)) {
                    Action::PassPriority
                } else {
                    first(&g)
                };
                out.push(format!("{:?}", act(&mut g, a)));
            }
        }
        to_attackers(&mut g);
        attack(&mut g, bears, seats - 1);
        out.push(format!("{:?}", act(&mut g, Action::FinishAttacks)));
        assert_eq!(g.pending, Pending::Priority(0), "nothing asks to exert");
        turn_of(&mut g, 7, 0);
        let end = format!(
            "{:?} {:?} {:?}",
            life(&g),
            g.players[0].library,
            g.players[0].hand
        );
        (out, end)
    }
    for seats in [2, 4] {
        assert_eq!(log(false, seats), log(true, seats), "{seats} seats");
    }
}

// ---- Every search hook, once each ----

/// The first legal answer, but a "may search" with nothing to find is searched (`Yes`), not declined.
fn searching(g: &Game) -> Action {
    let l = g.legal_actions();
    if l == [Action::No, Action::Yes] {
        Action::Yes
    } else {
        l[0]
    }
}

/// Seat 2 searches its library with `search` while seat 0 has River Song and seat 3 Archivist of
/// Oghma ("whenever an opponent searches their library, you gain 1 life and draw a card"): one trigger
/// of each, for seat 2, with nothing to find (`found` left out) and with `found` in the library.
fn searches_once(label: &str, found: &[&str], search: impl Fn(&mut Game)) {
    for lib in [&[][..], found] {
        let mut g = multi(4);
        let river = put(&mut g, 0, "River Song");
        put(&mut g, 3, "Archivist of Oghma");
        turn_of(&mut g, 4, 2);
        for name in lib {
            g.add_card(2, cid(name), Zone::Library);
        }
        let cards = g.players[3].hand.len();
        search(&mut g);
        run(&mut g, searching);
        assert_eq!(counters(&g, river), 1, "{label}, {lib:?}: one search");
        assert_eq!(
            life(&g),
            [40, 40, 37, 41],
            "{label}, {lib:?}: seat 2's, once each"
        );
        assert_eq!(g.players[3].hand.len(), cards + 1, "{label}, {lib:?}: Archivist");
    }
}

/// Cards whose "you may search" is one question with what to find, each with a card it finds.
const MAY_SEARCH: [(&str, &str); 3] = [
    ("Sovereigns of Lost Alara", "Wingspan Stride"),
    ("Remembrance", "Grizzly Bears"),
    ("Doubling Chant", "Grizzly Bears"),
];

/// Seat 2 has `name` ask its "may search" once what's on the stack resolves.
fn start_may_search(g: &mut Game, name: &str) {
    let bears = put(g, 2, "Grizzly Bears");
    match name {
        // The attack is on hold: nobody has been dealt combat damage yet.
        "Sovereigns of Lost Alara" => {
            put(g, 2, name);
            to_attackers(g);
            attack(g, bears, 1);
            act(g, Action::FinishAttacks);
        }
        "Remembrance" => {
            put(g, 2, name);
            let c = hand(g, 2, "Murder");
            act(g, Action::Cast(c));
            act(g, Action::Target(Target::Object(bears)));
        }
        _ => {
            let c = hand(g, 2, name);
            act(g, Action::Cast(c));
        }
    }
}

/// `Game::finish_search`, the search most cards use.
#[test]
fn river_song_and_archivist_see_a_land_search_once() {
    searches_once("Rampant Growth", &["Forest"], |g| {
        let c = hand(g, 2, "Rampant Growth");
        act(g, Action::Cast(c));
    });
}

/// `ask_attach_aura`.
#[test]
fn river_song_sees_the_aura_search_once() {
    let (name, aura) = MAY_SEARCH[0];
    searches_once(name, &[aura], |g| start_may_search(g, name));
}

/// CR 701.23: declining a "may search" isn't searching, and nothing is shuffled. Searching and finding
/// nothing is a search, and shuffles.
#[test]
fn a_declined_search_is_no_search_and_no_shuffle() {
    for (name, card) in MAY_SEARCH {
        for (answer, n) in [(Action::No, 0), (Action::Yes, 1)] {
            let mut g = multi(4);
            let river = put(&mut g, 0, "River Song");
            put(&mut g, 0, "Widespread Panic");
            put(&mut g, 3, "Archivist of Oghma");
            turn_of(&mut g, 4, 2);
            let found = g.add_card(2, cid(card), Zone::Library);
            start_may_search(&mut g, name);
            let order = g.players[2].library.clone();
            let mut offered = 0;
            let panic = panicked(&mut g, |g| {
                let l = g.legal_actions();
                if l.contains(&Action::Pick(found)) && l.contains(&Action::Yes) {
                    offered += 1;
                    assert!(l.contains(&answer), "{name}: {l:?}");
                    return answer;
                }
                l[0]
            });
            assert_eq!(offered, 1, "{name}, {answer:?}: asked once");
            assert_eq!(g.obj(found).zone, Zone::Library, "{name}, {answer:?}");
            assert_eq!(counters(&g, river), n, "{name}, {answer:?}: River Song");
            assert_eq!(life(&g), [40, 40, 40 - 3 * n, 40 + n], "{name}, {answer:?}");
            assert_eq!(panic, vec![2; n as usize], "{name}, {answer:?}: Widespread Panic");
            if n == 0 {
                assert_eq!(g.players[2].library, order, "{name}: not shuffled");
            }
        }
    }
}

/// "Search your library and/or graveyard": only the graveyard is searched, so the library isn't
/// shuffled and nobody sees a library search.
#[test]
fn finale_of_devastation_searching_only_the_graveyard_is_no_library_search() {
    let mut g = multi(4);
    let river = put(&mut g, 0, "River Song");
    put(&mut g, 0, "Widespread Panic");
    put(&mut g, 3, "Archivist of Oghma");
    turn_of(&mut g, 4, 2);
    let deep = g.add_card(2, cid("Grizzly Bears"), Zone::Library);
    let dead = graveyard(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 2, "Finale of Devastation");
    let order = g.players[2].library.clone();
    act(&mut g, Action::CastX(c, 2));
    let mut asked = 0;
    let panic = panicked(&mut g, |g| {
        if let Some(Decision::LpPbAsk {
            why: LpPbWhy::SearchLibraryToo,
            ..
        }) = g.decision
        {
            asked += 1;
            return Action::No;
        }
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(deep)), "the library isn't searched");
        l[0]
    });
    assert_eq!(asked, 1);
    assert_eq!(g.obj(dead).zone, Zone::Battlefield);
    assert_eq!(g.players[2].library, order, "not shuffled");
    assert_eq!(counters(&g, river), 0);
    assert_eq!(life(&g), [40; 4]);
    assert!(panic.is_empty(), "Widespread Panic");
}

#[test]
fn river_song_sees_the_monocolored_search_once() {
    let found = ["Serra Angel", "Shivan Dragon", "Curate"];
    searches_once("Emergent Ultimatum", &found, |g| {
        play(g, 2, "Emergent Ultimatum", first);
    });
}

#[test]
fn river_song_sees_the_total_mana_value_search_once() {
    searches_once("Protean Hulk", &["Grizzly Bears", "Llanowar Elves"], |g| {
        let hulk = put(g, 2, "Protean Hulk");
        play(g, 2, "Murder", pick(vec![Target::Object(hulk)]));
        assert_eq!(g.obj(hulk).zone, Zone::Graveyard);
    });
}

/// `BasicsTapped`. A die never shows 0: game/w4c_acttrig.rs tests a search for no lands.
#[test]
fn river_song_sees_wild_endeavors_search_once() {
    searches_once("Wild Endeavor", &["Forest"], |g| {
        play(g, 2, "Wild Endeavor", first);
    });
}

#[test]
fn river_song_sees_the_different_names_search_once() {
    searches_once("Gifts Ungiven", &["Grizzly Bears", "Curate"], |g| {
        play(g, 2, "Gifts Ungiven", first);
    });
    // Nothing at all to find: it finishes without asking.
    searches_once("Gifts Ungiven, no library", &[], |g| {
        g.players[2].library.clear();
        play(g, 2, "Gifts Ungiven", first);
    });
}

/// game/grow13.rs: a card to hand (Remembrance), cards onto the battlefield (Doubling Chant).
#[test]
fn river_song_sees_the_grow13_searches_once() {
    for &(name, card) in &MAY_SEARCH[1..] {
        searches_once(name, &[card], |g| start_may_search(g, name));
    }
}

/// game/grow5.rs: any number of Dragons onto the battlefield.
#[test]
fn river_song_sees_sarkhans_search_once() {
    searches_once("Sarkhan Unbroken", &["Shivan Dragon"], |g| {
        let s = put(g, 2, "Sarkhan Unbroken");
        g.objects[s.0 as usize].loyalty = 8;
        act(g, Action::Loyalty(s, 2));
    });
}

/// "Search your library and/or graveyard", with the library searched too (the first answer, `Yes`).
#[test]
fn river_song_sees_the_library_or_graveyard_searches_once() {
    for name in [
        "Finale of Devastation",
        "Invasion of Ikoria // Zilortha, Apex of Ikoria",
    ] {
        searches_once(name, &["Grizzly Bears"], |g| {
            let c = hand(g, 2, name);
            act(g, Action::CastX(c, 2));
        });
    }
}

/// The same card resolving again is another search, even with no shuffle after the first.
#[test]
fn river_song_sees_the_same_spell_search_twice_in_a_turn() {
    let mut g = multi(4);
    let river = put(&mut g, 0, "River Song");
    turn_of(&mut g, 4, 2);
    let c = hand(&mut g, 2, "Finale of Devastation");
    for n in 1..=2 {
        act(&mut g, Action::CastX(c, 1));
        settle(&mut g);
        assert_eq!(counters(&g, river), n);
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        g.players[2].graveyard.retain(|&x| x != c);
        g.players[2].hand.push(c);
        g.objects[c.0 as usize].zone = Zone::Hand;
    }
}

// ---- What a search shows the other players ----

/// What every player but seat 2 sees now: the public zones, everyone's counts, the stack with all a
/// trigger carries, and any question put to one of them.
fn seen_by_the_others(g: &Game) -> String {
    let players: Vec<String> = g.players[..g.n_players()]
        .iter()
        .enumerate()
        .map(|(p, pl)| {
            let own = (p != 2).then(|| pl.hand.clone());
            format!(
                "{} {} {} {own:?} {:?}",
                pl.life,
                pl.library.len(),
                pl.hand.len(),
                pl.graveyard
            )
        })
        .collect();
    let field: Vec<String> = g
        .battlefield
        .iter()
        .map(|&x| format!("{x:?} {} {}", g.obj(x).counters, g.obj(x).tapped))
        .collect();
    let theirs = !matches!(
        g.pending,
        Pending::Decide(2) | Pending::Priority(2) | Pending::ChooseTarget(2)
    );
    let asked = theirs.then(|| format!("{:?} {:?}", g.decision, g.legal_actions()));
    format!(
        "{players:?} {field:?} {:?} {:?} {:?} {:?} {asked:?}",
        g.exile, g.items, g.triggered, g.pending
    )
}

/// Seat 2 finds one of two cards, by `pick`, with a tutor that doesn't reveal it. The other seats
/// see the same game either way, River Song's trigger included, and can't work out the card.
#[test]
fn river_song_shows_nobody_what_was_found() {
    fn search(tutor: &str, want: &str) -> Vec<String> {
        let mut g = multi(4);
        let river = put(&mut g, 0, "River Song");
        turn_of(&mut g, 4, 2);
        let two = ["Grizzly Bears", "Shivan Dragon"].map(|n| g.add_card(2, cid(n), Zone::Library));
        let found = two[usize::from(want == "Shivan Dragon")];
        let c = hand(&mut g, 2, tutor);
        let mut out = vec![format!("{:?}", act(&mut g, Action::Cast(c)))];
        let mut on_stack = false;
        for _ in 0..200 {
            if g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_)) {
                break;
            }
            let l = g.legal_actions();
            let a = if l.contains(&Action::Pick(found)) {
                Action::Pick(found)
            } else if matches!(g.pending, Pending::Priority(_)) {
                Action::PassPriority
            } else {
                l[0]
            };
            // The log names each card that moves, for every seat, whatever this lane does: a card
            // moved, but which one isn't compared.
            let log: Vec<String> = act(&mut g, a)
                .iter()
                .map(|e| match e {
                    Event::Moved { card, from, to } if two.contains(card) => format!("{from:?} {to:?}"),
                    e => format!("{e:?}"),
                })
                .collect();
            out.push(format!("{log:?} {}", seen_by_the_others(&g)));
            if g.items.iter().any(|i| i.source == river) {
                on_stack = true;
                let fixed = |viewer: usize| {
                    (0..20).all(|seed| {
                        let mut h = g.clone();
                        h.determinize(viewer, seed);
                        h.def_of(found).name == want
                    })
                };
                for q in [0, 1, 3] {
                    assert!(!fixed(q), "{tutor}: seat {q} can't tell it was {want}");
                }
            }
        }
        assert!(on_stack, "{tutor}: it triggered");
        assert_eq!(counters(&g, river), 1, "{tutor}");
        let zone = if tutor == "Demonic Tutor" {
            Zone::Hand
        } else {
            Zone::Library
        };
        assert_eq!(g.obj(found).zone, zone, "{tutor} found {want}");
        out
    }
    for tutor in ["Demonic Tutor", "Vampiric Tutor"] {
        assert_eq!(
            search(tutor, "Grizzly Bears"),
            search(tutor, "Shivan Dragon"),
            "{tutor}"
        );
    }
}

// ---- Widespread Panic and "shuffle it into its owner's library instead" ----

/// The shuffle is caused by the Colossus's own ability, whoever's spell put it there, so its
/// controller has to be the player who shuffles. No ruling covers the pair (Scryfall, 2026-12-23).
/// The nearest is Nexus of Fate's (2018-07-13): its "last ability applies if it would be put into a
/// graveyard in any way, including while it's resolving."
#[test]
fn widespread_panic_and_a_blightsteel_colossus() {
    // Seat `by` makes seat `holder` sacrifice seat 2's Colossus.
    fn asked(by: usize, holder: usize) -> Vec<usize> {
        let mut g = multi(4);
        put(&mut g, 0, "Widespread Panic");
        let bot = put(&mut g, 2, "Blightsteel Colossus");
        g.objects[bot.0 as usize].controller = holder;
        turn_of(&mut g, 4, by);
        let c = hand(&mut g, by, "Diabolic Edict");
        act(&mut g, Action::Cast(c));
        let asked = panicked(&mut g, pick(vec![Target::Player(holder)]));
        // On top of the library or shuffled away: never in the graveyard.
        assert_eq!(g.obj(bot).zone, Zone::Library, "seat {by}, seat {holder}");
        asked
    }
    assert_eq!(asked(1, 2), [2], "another player's spell, seat 2's own Colossus");
    assert_eq!(asked(2, 2), [2], "seat 2's spell and Colossus: one shuffle");
    assert!(asked(1, 1).is_empty(), "seat 1 controls it, seat 2 shuffles");
    assert!(asked(2, 1).is_empty(), "seat 2's spell isn't what shuffles");
}

#[test]
fn widespread_panic_sees_nexus_of_fate_shuffle_itself_in() {
    let mut g = multi(4);
    put(&mut g, 0, "Widespread Panic");
    turn_of(&mut g, 4, 2);
    let c = hand(&mut g, 2, "Nexus of Fate");
    act(&mut g, Action::Cast(c));
    assert_eq!(panicked(&mut g, first), [2], "while it resolves");
    assert_eq!(g.obj(c).zone, Zone::Library);
}

/// Psychic Surgery's ruling (2011-06-01): Green Sun's Zenith "instructs you to shuffle your library
/// twice", and an ability like this "will still trigger twice".
#[test]
fn widespread_panic_sees_green_suns_zenith_shuffle_twice() {
    let mut g = multi(4);
    put(&mut g, 0, "Widespread Panic");
    turn_of(&mut g, 4, 2);
    let c = hand(&mut g, 2, "Green Sun's Zenith");
    act(&mut g, Action::CastX(c, 1));
    assert_eq!(panicked(&mut g, first), [2, 2]);
}

// ---- Energy from an exchange and from doubling ----

#[test]
fn brotherhood_scribe_sees_volatile_stormdrakes_energy_once() {
    let mut g = multi(4);
    let scribe = put(&mut g, 0, "Brotherhood Scribe");
    let theirs = put(&mut g, 2, "Brotherhood Scribe");
    let bears = put(&mut g, 2, "Grizzly Bears");
    play(
        &mut g,
        0,
        "Volatile Stormdrake",
        yes_and(vec![Target::Object(bears)]),
    );
    assert_eq!(g.obj(bears).controller, 0);
    assert_eq!(g.players[0].energy, 2, "four, less the Bears' mana value");
    assert_eq!((g.power(scribe), g.toughness(scribe)), (2, 4), "once");
    assert_eq!(g.power(theirs), 1, "seat 2 got none");
}

#[test]
fn brotherhood_scribe_sees_doubled_energy_once() {
    for had in [3, 0] {
        let mut g = multi(4);
        let scribe = put(&mut g, 0, "Brotherhood Scribe");
        let theirs = put(&mut g, 2, "Brotherhood Scribe");
        let a = put(&mut g, 0, "Aetheric Amplifier");
        g.players[0].energy = had;
        g.players[0].poison = 1;
        g.players[2].energy = 3;
        act(&mut g, Action::Activate(a, 1));
        settle(&mut g);
        assert_eq!((g.players[0].energy, g.players[0].poison), (2 * had, 2));
        assert_eq!(g.players[2].energy, 3);
        assert_eq!(g.power(scribe), if had > 0 { 2 } else { 1 }, "{had} energy");
        assert_eq!(g.power(theirs), 1);
    }
}

// ---- Cards the precon lanes parked for this piece ----

/// Pays `n` energy when asked how much, the first legal answer to anything else.
fn pay_energy(n: u8) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
            if n == 0 {
                Action::No
            } else {
                assert!(l.contains(&Action::Mode(n)) && !l.contains(&Action::Mode(0)));
                Action::Mode(n)
            }
        } else {
            l[0]
        }
    }
}

#[test]
fn territorial_aetherkite_deals_the_energy_paid() {
    for (had, paid) in [(0, 2), (0, 1), (3, 5), (0, 0)] {
        let mut g = multi(4);
        g.players[0].energy = had;
        let mine = put(&mut g, 0, "Colossal Dreadmaw");
        let far = put(&mut g, 2, "Colossal Dreadmaw");
        let bears = put(&mut g, 3, "Grizzly Bears");
        let kite = hand(&mut g, 0, "Territorial Aetherkite");
        cast_with(&mut g, kite, pay_energy(paid));
        let n = i32::from(paid);
        assert_eq!(g.players[0].energy, had + 2 - u32::from(paid), "{had}, {paid}");
        assert_eq!((g.obj(mine).damage, g.obj(far).damage), (n, n), "{had}, {paid}");
        assert_eq!(g.obj(kite).damage, 0, "each other creature");
        let dead = g.obj(bears).zone == Zone::Graveyard;
        assert_eq!(dead, paid >= 2, "{had}, {paid}");
        assert_eq!(life(&g), [40; 4], "creatures only");
    }
}

/// A copy (Synth Infiltrator) that left with its enters ability on the stack: "when you do" still
/// triggers, though the card no longer has it.
#[test]
fn a_territorial_aetherkite_copy_that_left_still_deals_its_damage() {
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Territorial Aetherkite");
    let copy = hand(&mut g, 0, "Synth Infiltrator");
    act(&mut g, Action::Cast(copy));
    let mut choose = choosing(theirs);
    let mut guard = 0;
    while !(g.pending == Pending::Priority(0)
        && g.items.last().is_some_and(|i| i.kind == StackKind::Trigger(0)))
    {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => choose(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(g.def_of(copy).name, "Territorial Aetherkite");
    untap_lands(&mut g, 0);
    let swords = hand(&mut g, 0, "Swords to Plowshares");
    act(&mut g, Action::Cast(swords));
    act(&mut g, Action::Target(Target::Object(copy)));
    run(&mut g, pay_energy(2));
    assert_eq!(g.obj(copy).zone, Zone::Exile);
    assert_eq!(g.players[0].energy, 0);
    assert_eq!(g.obj(theirs).damage, 2);
}

/// CR 603.2d: more triggers of an ability a creature has, not of the "when you do" it creates. With
/// Roaming Throne the enters ability triggers twice, and each payment deals its damage once.
#[test]
fn roaming_throne_does_not_double_territorial_aetherkites_when_you_do() {
    let mut g = multi(4);
    let throne = put(&mut g, 0, "Roaming Throne");
    g.objects[throne.0 as usize].chosen_type = Some("Dragon".to_string());
    let far = put(&mut g, 2, "Colossal Dreadmaw");
    let kite = hand(&mut g, 0, "Territorial Aetherkite");
    cast_with(&mut g, kite, pay_energy(1));
    assert_eq!(g.players[0].energy, 2, "2 twice, 1 paid each time");
    assert_eq!(g.obj(far).damage, 2, "1 for each payment");
}

/// The card's rulings: once for each nonland card milled, also right after a nonland card was explored
/// (by a script that has a mill for the explored card, and by one that hasn't).
#[test]
fn glowing_one_sees_a_dredge_after_an_explore() {
    let ways = [
        ("Captain Kathryn Janeway", Action::Yes),
        ("Path of Discovery", Action::No),
        ("Path of Discovery", Action::Yes),
    ];
    for (name, answer) in ways {
        let mut g = multi(4);
        put(&mut g, 3, "Glowing One");
        put(&mut g, 0, name);
        explore(&mut g, 0, "Curate", |g| {
            let l = g.legal_actions();
            if l.contains(&answer) {
                answer
            } else {
                l[0]
            }
        });
        assert_eq!(life(&g), [40; 4], "{name}, {answer:?}: explored, not milled");
        // Nothing resolves until seat 1 dredges in its draw step.
        let loam = graveyard(&mut g, 1, "Life from the Loam");
        for card in ["Plains", "Curate", "Opt"] {
            g.add_card(1, cid(card), Zone::Library);
        }
        g.start_turn(4, 1);
        advance(&mut g, |g| matches!(g.decision, Some(Decision::Dredge { .. })));
        act(&mut g, Action::Pick(loam));
        settle(&mut g);
        assert_eq!(g.obj(loam).zone, Zone::Hand);
        assert_eq!(
            life(&g),
            [40, 40, 40, 42],
            "{name}, {answer:?}: two nonland cards"
        );
    }
}

#[test]
fn glowing_one_gains_for_each_nonland_card_anyone_mills() {
    let mut g = multi(4);
    put(&mut g, 0, "Glowing One");
    for name in ["Plains", "Curate", "Opt"] {
        g.add_card(2, cid(name), Zone::Library); // the last on top
    }
    play(&mut g, 0, "Thought Scour", pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), [42, 40, 40, 40], "two nonland cards, one event");
    play(&mut g, 0, "Thought Scour", pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), [42, 40, 40, 40], "two lands");
    // A surveil isn't a mill.
    g.add_card(0, cid("Opt"), Zone::Library);
    g.add_card(0, cid("Opt"), Zone::Library);
    let n = g.players[0].graveyard.len();
    play(&mut g, 0, "Curate", yes_or_first);
    assert_eq!(
        g.players[0].graveyard.len(),
        n + 3,
        "both surveiled away, and Curate"
    );
    assert_eq!(life(&g), [42, 40, 40, 40]);
}

#[test]
fn glowing_one_gives_rad_counters_to_the_player_it_hits() {
    let mut g = multi(4);
    let one = put(&mut g, 0, "Glowing One");
    to_attackers(&mut g);
    attack(&mut g, one, 2);
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    let rad = |g: &Game| [0, 1, 2, 3].map(|q| g.t8.rad[q].0);
    assert_eq!(rad(&g), [0, 0, 4, 0]);
    // Seat 2 mills four as its main phase begins: two lands, two nonland cards.
    for name in ["Plains", "Curate", "Plains", "Opt", "Plains"] {
        g.add_card(2, cid(name), Zone::Library); // the last is drawn first
    }
    turn_of(&mut g, 4, 2);
    settle(&mut g);
    assert_eq!(rad(&g), [0, 0, 2, 0], "one comes off for each nonland card");
    assert_eq!(life(&g), [42, 40, 36, 40], "2 combat damage, 2 from rad");
}

#[test]
fn veronica_makes_junk_for_the_first_nonland_discard_each_turn() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let v = put(&mut g, 0, "Veronica, Dissident Scribe");
        let junk = |g: &Game| tokens(g, 0, "Junk").len();
        // Attacking: a land first, which doesn't count.
        let (land, spell) = (hand(&mut g, 0, "Forest"), hand(&mut g, 0, "Opt"));
        let thrill = hand(&mut g, 0, "Thrill of Possibility");
        to_attackers(&mut g);
        attack(&mut g, v, seats - 1);
        act(&mut g, Action::FinishAttacks);
        let mut asked = false;
        run(&mut g, |g| {
            let l = g.legal_actions();
            let discard = Action::Discard(land);
            asked |= l.contains(&discard);
            if l.contains(&discard) {
                discard
            } else {
                l[0]
            }
        });
        assert!(asked, "{seats} seats: you may discard");
        assert_eq!(g.obj(land).zone, Zone::Graveyard);
        assert_eq!(junk(&g), 0, "{seats} seats: a land card");
        act(&mut g, Action::CastWith(thrill, spell));
        settle(&mut g);
        assert_eq!(junk(&g), 1, "{seats} seats: the first nonland one");
        let (again, other) = (hand(&mut g, 0, "Thrill of Possibility"), hand(&mut g, 0, "Opt"));
        act(&mut g, Action::CastWith(again, other));
        settle(&mut g);
        assert_eq!(junk(&g), 1, "{seats} seats: once each turn");
    }
}

/// As Whispering Snitch's ruling: what happened before it entered was the first time.
#[test]
fn veronica_entering_later_missed_the_first_discard() {
    let mut g = multi(4);
    let v = hand(&mut g, 0, "Veronica, Dissident Scribe");
    for n in 0..2 {
        let (thrill, opt) = (hand(&mut g, 0, "Thrill of Possibility"), hand(&mut g, 0, "Opt"));
        act(&mut g, Action::CastWith(thrill, opt));
        settle(&mut g);
        assert!(tokens(&g, 0, "Junk").is_empty());
        if n == 0 {
            cast_with(&mut g, v, first);
        }
    }
}

#[test]
fn copy_catchers_copies_itself_for_two_mana() {
    let mut g = multi(4);
    put(&mut g, 0, "Copy Catchers");
    play(&mut g, 0, "Consider", |g| {
        if matches!(g.decision, Some(Decision::MayPay { .. })) {
            Action::No
        } else {
            first(g)
        }
    });
    assert!(tokens(&g, 0, "Copy Catchers").is_empty(), "declined");
    play(&mut g, 0, "Consider", yes_or_first);
    assert_eq!(tokens(&g, 0, "Copy Catchers").len(), 1);
    // Ruling: it's still copied if it left before the ability resolved, here as a copy with exceptions.
    // With Ojer Taq, three times either way.
    for (taq, leaves) in [(false, true), (true, true), (true, false)] {
        let mut g = multi(4);
        let theirs = put(&mut g, 2, "Copy Catchers");
        let cc = enter_as(&mut g, "Synth Infiltrator", theirs);
        if taq {
            put(
                &mut g,
                0,
                "Ojer Taq, Deepest Foundation // Temple of Civilization",
            );
        }
        let consider = hand(&mut g, 0, "Consider");
        act(&mut g, Action::Cast(consider));
        advance(&mut g, |g| {
            g.obj(consider).zone == Zone::Graveyard && g.items.len() == 1 && g.pending == Pending::Priority(0)
        });
        if leaves {
            let swords = hand(&mut g, 0, "Swords to Plowshares");
            act(&mut g, Action::Cast(swords));
            act(&mut g, Action::Target(Target::Object(cc)));
        }
        run(&mut g, yes_or_first);
        assert_eq!(g.obj(cc).zone == Zone::Exile, leaves);
        let made = tokens(&g, 0, "Copy Catchers");
        assert_eq!(made.len(), if taq { 3 } else { 1 }, "{taq}, {leaves}");
        assert!(made.iter().all(|&t| is_synth(&g, t)), "{taq}, {leaves}");
    }
}

#[test]
fn dimir_spybug_grows_with_each_surveil_not_scry() {
    let mut g = multi(4);
    let bug = put(&mut g, 0, "Dimir Spybug");
    let theirs = put(&mut g, 2, "Dimir Spybug");
    play(&mut g, 0, "Curate", first);
    play(&mut g, 0, "Consider", first);
    assert_eq!(counters(&g, bug), 2, "one each time, however many cards");
    play(&mut g, 0, "Opt", first);
    assert_eq!(counters(&g, bug), 2, "a scry");
    assert_eq!(counters(&g, theirs), 0);
}

#[test]
fn disinformation_campaign_discards_and_returns_to_its_owner() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Disinformation Campaign");
    let before: Vec<usize> = (0..4).map(|q| g.players[q].hand.len()).collect();
    cast_with(&mut g, c, first);
    let after: Vec<usize> = (0..4).map(|q| g.players[q].hand.len()).collect();
    assert_eq!(after[0], before[0], "cast, then a card drawn");
    for q in 1..4 {
        assert_eq!(after[q], before[q] - 1, "seat {q}");
    }
    play(&mut g, 0, "Opt", first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "a scry");
    play(&mut g, 0, "Consider", first);
    assert_eq!(g.obj(c).zone, Zone::Hand);
    // Stolen: its owner's hand, when the player who controls it surveils.
    let stolen = put(&mut g, 2, "Disinformation Campaign");
    g.objects[stolen.0 as usize].controller = 0;
    play(&mut g, 0, "Consider", first);
    assert!(g.players[2].hand.contains(&stolen));
}

/// Seat `p` has a creature enter under its Path of Discovery with `top` on its library, and answers
/// the explore's question with `f`.
fn explore(g: &mut Game, p: usize, top: &str, f: impl FnMut(&Game) -> Action) -> (ObjId, ObjId) {
    let card = g.add_card(p, cid(top), Zone::Library);
    let elves = hand(g, p, "Llanowar Elves");
    cast_with(g, elves, f);
    (card, elves)
}

/// The only test here that answers Yes to an explore (the first one, "put it into your graveyard").
/// `Effect::Explore` leaves that to a following `Effect::Mill`, which Path of Discovery's script has
/// and most others lack. Lane bugs14 has the explore move the card itself: then this comment goes and
/// every assertion stays (see `explored` in game/w4c_acttrig.rs).
#[test]
fn merfolk_cave_diver_and_nicanzil_see_your_creatures_explore() {
    let mut g = multi(4);
    let diver = put(&mut g, 0, "Merfolk Cave-Diver");
    let nic = put(&mut g, 0, "Nicanzil, Current Conductor");
    put(&mut g, 0, "Path of Discovery");
    put(&mut g, 2, "Path of Discovery");
    put(&mut g, 3, "Glowing One");
    // A nonland card, put into the graveyard: explored, not milled.
    let (card, elves) = explore(&mut g, 0, "Curate", yes_or_first);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert_eq!(counters(&g, elves), 1);
    assert_eq!((g.power(diver), g.toughness(diver)), (3, 4));
    assert!(g.keywords(diver).has(Keywords::UNBLOCKABLE));
    assert_eq!(counters(&g, nic), 1);
    assert_eq!(g.players[3].life, 40, "Glowing One");
    // A land card: to hand, and it may enter tapped.
    let (land, elves) = explore(&mut g, 0, "Swamp", |g| {
        let l = g.legal_actions();
        let swamp = l
            .iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(c) if g.def_of(*c).name == "Swamp"));
        swamp.unwrap_or(l[0])
    });
    assert_eq!(counters(&g, elves), 0);
    assert_eq!(g.obj(land).zone, Zone::Battlefield);
    assert!(g.obj(land).tapped);
    assert_eq!(g.power(diver), 4);
    assert_eq!(counters(&g, nic), 1, "a land card");
    // Nothing to reveal: it explored, neither kind of card.
    g.players[0].library.clear();
    let elves = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, elves, first);
    assert_eq!(counters(&g, elves), 1);
    assert_eq!(g.power(diver), 5);
    assert_eq!(counters(&g, nic), 1);
    // Another player's creature.
    turn_of(&mut g, 4, 2);
    explore(&mut g, 2, "Curate", no_or_first);
    assert_eq!(g.power(diver), 2);
    assert_eq!(counters(&g, nic), 1);
}

#[test]
fn celeborn_grows_for_each_card_scried() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Celeborn the Wise");
    let elves = put(&mut g, 0, "Llanowar Elves");
    play(&mut g, 0, "Preordain", first);
    assert_eq!((g.power(c), g.toughness(c)), (5, 5), "two cards");
    play(&mut g, 0, "Curate", first);
    assert_eq!(g.power(c), 5, "a surveil");
    to_attackers(&mut g);
    attack(&mut g, elves, 2);
    attack(&mut g, c, 3);
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!((g.power(c), g.toughness(c)), (6, 6), "two Elves, one scry 1");
}
