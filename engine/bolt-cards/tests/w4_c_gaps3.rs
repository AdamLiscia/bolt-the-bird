//! Push 4 core, lane gaps3: Oona, Blightwing Bandit, Emissary of Grudges, Summons of Saruman and
//! Abstract Performance. Scripts in src/scripts/w4_c_gaps3.rs, engine in
//! bolt-core/src/game/w4c_gaps3.rs. Helpers copied from w4_c_exilecast.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Event, Game, Keywords, LpPbWhy, ObjId, Pending, PlayerId,
    SecretChoice, Step, Target, W4cGaps3Why, Zone,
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
    // No opening hands or draw: each test deals its own.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Whether any action now casts or plays `c`.
fn castable(g: &Game, c: ObjId) -> bool {
    g.legal_actions().iter().any(|a| {
        matches!(*a,
            Action::Cast(x)
            | Action::PlayLand(x)
            | Action::CastKicked(x)
            | Action::CastX(x, _)
            | Action::CastAlternative(x)
            | Action::CastFlashback(x)
            | Action::CastFromGraveyard(x)
            | Action::CastFromGraveyardAs(x, _)
            | Action::CastWith(x, _)
            | Action::CastModal(x, _) if x == c)
    })
}

/// The first of lane E's ways to cast `c` offered now.
fn way(g: &Game, c: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
}

fn use_way(g: &mut Game, c: ObjId) {
    let a = way(g, c).unwrap_or_else(|| panic!("no way to cast {c:?}: {:?}", g.legal_actions()));
    act(g, a);
}

/// `c` attacks seat `q` alone.
fn attack(g: &mut Game, c: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| match *a {
            Action::Attack(x) => x == c,
            Action::AttackPlayer(x, r) => x == c && r == q,
            _ => false,
        })
        .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
    act(g, a);
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
}

/// Passes to a cast window, answering any target asked for on the way with `want`.
fn to_window(g: &mut Game, want: Vec<Target>) {
    let mut f = pick(want);
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 100, "no window: {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            f(g)
        };
        act(g, a);
    }
}

fn next_turn(g: &mut Game) {
    let turn = g.turn;
    advance(g, |g| {
        g.turn > turn && g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
    });
}

fn target_player(q: usize) -> impl FnMut(&Game) -> Action {
    pick(vec![Target::Player(q)])
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.obj(x).tapped && g.def_of(x).types.land)
        .count()
}

/// Seat 0 kills `c`.
fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    let mut f = pick(vec![Target::Object(c)]);
    run(g, |g| if can(g, Action::Yes) { Action::Yes } else { f(g) });
}

/// Plays on to `done`, answering what isn't priority or combat with `f`.
fn drive(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) | Pending::FreeCast(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn window(g: &Game) -> bool {
    matches!(g.pending, Pending::FreeCast(_))
}

fn quiet(g: &Game) -> bool {
    g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_))
}

/// Seat 0's second main phase this turn, with nothing on the stack.
fn main2(g: &Game) -> bool {
    g.step == Step::Main2 && quiet(g) && g.pending == Pending::Priority(0)
}

/// Seat `p`'s library is these cards, the last on top. The others go to their graveyard.
fn only_library(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    for c in std::mem::take(&mut g.players[p].library) {
        g.objects[c.0 as usize].zone = Zone::Graveyard;
        g.players[p].graveyard.push(c);
    }
    names.iter().map(|n| library(g, p, n)).collect()
}

const CARDS: [&str; 5] = [
    "Oona, Queen of the Fae",
    "Blightwing Bandit",
    "Emissary of Grudges",
    "Summons of Saruman",
    "Abstract Performance",
];

/// This lane's question, if it's asked now, and of whom.
fn mine(g: &Game) -> Option<(W4cGaps3Why, Pending)> {
    match g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cGaps3(why),
            ..
        }) => Some((why, g.pending)),
        _ => None,
    }
}

/// Passes until this lane's question, answering anything else with the first legal action.
fn to_question(g: &mut Game) -> (W4cGaps3Why, Pending) {
    advance(g, |g| mine(g).is_some());
    mine(g).unwrap()
}

fn player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

fn object(c: ObjId) -> Action {
    Action::Target(Target::Object(c))
}

/// Everyone passes on an empty stack until seat `q` has priority, all in the same step.
fn priority_to(g: &mut Game, q: usize) {
    let step = g.step;
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
        assert_eq!(g.step, step);
    }
}

#[test]
fn every_lane_gaps3_card_is_supported() {
    for name in CARDS {
        supported(name);
    }
}

/// Random play with none of the lane's cards is the same with its hooks on as off.
#[test]
fn other_cards_play_the_same_with_the_lanes_hooks_on() {
    let pool = [
        "Faithless Looting",
        "Think Twice",
        "Treasure Cruise",
        "Muldrotha, the Gravetide",
        "Gravecrawler",
        "Bloodbraid Elf",
        "Light Up the Stage",
        "Counterspell",
        "Lightning Bolt",
        "Ragavan, Nimble Pilferer",
        "Grizzly Bears",
        "Swab Goblin",
        "Behold the Multiverse",
        "Mind Stone",
        "Reanimate",
        "Forest",
        "Island",
        "Swamp",
        "Mountain",
    ];
    let set = set("CMD").unwrap();
    let known: Vec<usize> = pool
        .iter()
        .filter_map(|n| set.index_of(n))
        .filter(|&d| set.supported[d])
        .collect();
    assert!(known.len() >= 14, "{} cards", known.len());
    for (seats, seed) in [(2, 1u64), (2, 2), (4, 3), (4, 4)] {
        let mut g = multi(seats);
        for p in 0..seats {
            for (i, &d) in known.iter().enumerate() {
                let zone = [Zone::Hand, Zone::Graveyard, Zone::Library][(i + p) % 3];
                g.add_card(p, d, zone);
            }
        }
        let mut on = g.clone();
        on.w4g3.on = true;
        let mut roll = seed;
        for _ in 0..500 {
            if g.is_over() {
                break;
            }
            let (a, b) = (g.legal_actions(), on.legal_actions());
            assert_eq!(a, b);
            roll = roll
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let pick = a[(roll >> 33) as usize % a.len()];
            act(&mut g, pick);
            act(&mut on, pick);
            let state = |g: &Game| {
                let o: Vec<_> = g.objects.iter().map(|o| (o.zone, o.zcc, o.def)).collect();
                (o, life(g))
            };
            assert_eq!(state(&g), state(&on), "after {pick:?}");
        }
        assert!(!g.w4g3.on, "set only by the lane's own cards");
    }
}

// ----- Oona, Queen of the Fae -----

#[test]
fn oona_makes_a_token_for_each_card_of_the_color() {
    for seats in [2, 4] {
        let q = seats - 1;
        let mut g = multi(seats);
        let oona = put(&mut g, 0, "Oona, Queen of the Fae");
        let deeper = library(&mut g, q, "Divination");
        let exiled: Vec<ObjId> = ["Opt", "Island", "Baleful Strix", "Grizzly Bears"]
            .iter()
            .map(|n| library(&mut g, q, n))
            .collect();
        let activate = |x: u8| Action::ActivateX {
            id: oona,
            n: 0,
            victim: None,
            x,
        };
        act(&mut g, activate(4));
        assert!(!can(&g, player(0)), "an opponent");
        act(&mut g, player(q));
        let why = to_question(&mut g);
        assert_eq!(why, (W4cGaps3Why::Color, Pending::Decide(0)));
        assert_eq!(g.legal_actions(), (0..5).map(Action::Mode).collect::<Vec<_>>());
        assert!(
            exiled.iter().all(|&c| zone(&g, c) == Zone::Library),
            "the color first"
        );

        let mut white = g.clone();
        act(&mut white, Action::Mode(0));
        settle(&mut white);
        assert_eq!(tokens(&white, 0, "Faerie Rogue").len(), 0);
        assert_eq!(zone(&white, exiled[0]), Zone::Exile);

        act(&mut g, Action::Mode(1)); // blue: Opt and Baleful Strix, not the Island
        settle(&mut g);
        assert!(exiled.iter().all(|&c| zone(&g, c) == Zone::Exile));
        assert_eq!(zone(&g, deeper), Zone::Library);
        let made = tokens(&g, 0, "Faerie Rogue");
        assert_eq!(made.len(), 2, "{seats} seats");
        for t in made {
            assert_eq!(g.colors_of(t), [false, true, true, false, false]);
            assert_eq!((g.power(t), g.toughness(t)), (1, 1));
            assert!(g.keywords(t).has(Keywords::FLYING));
        }
        assert_eq!(tapped_lands(&g, 0), 5);

        // X can be 0: nothing is exiled.
        act(&mut g, activate(0));
        act(&mut g, player(q));
        to_question(&mut g);
        act(&mut g, Action::Mode(1));
        settle(&mut g);
        assert_eq!(zone(&g, deeper), Zone::Library);
        assert_eq!(tokens(&g, 0, "Faerie Rogue").len(), 2);
    }
}

// ----- Blightwing Bandit -----

#[test]
fn blightwing_bandit_takes_the_active_opponents_top_card_face_down() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        put(&mut g, 0, "Blightwing Bandit");
        let mine = library(&mut g, 0, "Mind Stone");
        // Not on your own turn.
        let shock = hand(&mut g, 0, "Shock");
        cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
        assert_eq!(zone(&g, mine), Zone::Library);

        turn_of(&mut g, 4, 1);
        let next = library(&mut g, 1, "Opt");
        let bears = library(&mut g, 1, "Grizzly Bears");
        let shocks = [hand(&mut g, 0, "Shock"), hand(&mut g, 0, "Shock")];
        priority_to(&mut g, 0);
        act(&mut g, Action::Cast(shocks[0]));
        act(&mut g, player(1));
        settle(&mut g);
        assert_eq!(zone(&g, bears), Zone::Exile, "{seats} seats");
        assert!(!g.exile_hidden_from(0, bears));
        assert!((1..seats).all(|q| g.exile_hidden_from(q, bears)), "its owner too");
        // Only the first spell that turn.
        priority_to(&mut g, 0);
        act(&mut g, Action::Cast(shocks[1]));
        act(&mut g, player(1));
        settle(&mut g);
        assert_eq!(zone(&g, next), Zone::Library);

        // For as long as it stays exiled, at its own timing, with mana of any type.
        assert!(!castable(&g, bears), "a creature spell on another player's turn");
        turn_of(&mut g, 3 + seats as u32, 0);
        for x in named(&g, 0, "Forest") {
            g.objects[x.0 as usize].tapped = true;
        }
        act(&mut g, Action::Cast(bears));
        settle(&mut g);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
        assert_eq!(g.obj(bears).controller, 0);
    }
}

/// "Your first spell during each opponent's turn": again on the next opponent's.
#[test]
fn blightwing_bandit_works_on_each_opponents_turn_and_plays_lands() {
    let mut g = multi(4);
    put(&mut g, 0, "Blightwing Bandit");
    let mut taken = Vec::new();
    for (turn, q) in [(4, 1), (5, 2)] {
        turn_of(&mut g, turn, q);
        taken.push(library(&mut g, q, "Island"));
        let shock = hand(&mut g, 0, "Shock");
        priority_to(&mut g, 0);
        act(&mut g, Action::Cast(shock));
        act(&mut g, player(3)); // whoever it targets
        settle(&mut g);
    }
    assert!(taken.iter().all(|&c| zone(&g, c) == Zone::Exile));
    turn_of(&mut g, 7, 0);
    act(&mut g, Action::PlayLand(taken[1]));
    assert_eq!(g.obj(taken[1]).controller, 0);
    assert!(!can(&g, Action::PlayLand(taken[0])), "one land a turn");
}

// ----- Emissary of Grudges -----

/// Seat 0's main phase with an Emissary just cast. Its opponent is `chosen` with more than two seats.
fn emissary(seats: usize, chosen: usize) -> (Game, ObjId) {
    let mut g = multi(seats);
    let e = hand(&mut g, 0, "Emissary of Grudges");
    act(&mut g, Action::Cast(e));
    if seats > 2 {
        advance(&mut g, |g| {
            matches!(g.decision, Some(Decision::ChooseOpponent { .. }))
        });
        assert_eq!(zone(&g, e), Zone::Battlefield);
        assert_eq!(g.pending, Pending::Decide(0));
        assert!(
            g.items.is_empty() && g.triggered.is_empty(),
            "not a triggered ability"
        );
        let all: Vec<Action> = (1..seats).map(Action::ChoosePlayer).collect();
        assert_eq!(g.legal_actions(), all);
        act(&mut g, Action::ChoosePlayer(chosen));
    }
    settle(&mut g);
    assert_eq!(g.pending, Pending::Priority(0));
    (g, e)
}

/// Seat `q` casts a Lightning Bolt at `target`, then seat 0 answers it with the Emissary.
fn bolt_answered(g: &mut Game, e: ObjId, q: usize, target: Action) -> ObjId {
    let bolt = hand(g, q, "Lightning Bolt");
    priority_to(g, q);
    act(g, Action::Cast(bolt));
    act(g, target);
    priority_to(g, 0);
    act(g, Action::Activate(e, 0));
    act(g, object(bolt));
    bolt
}

fn new_target(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::ChooseNewTarget { .. }))
}

#[test]
fn emissary_of_grudges_turns_the_chosen_players_spell() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let (mut g, e) = emissary(seats, q);
        let before = life(&g);
        bolt_answered(&mut g, e, q, player(0));
        advance(&mut g, new_target);
        assert_eq!(g.pending, Pending::Decide(0));
        act(&mut g, player(q));
        settle(&mut g);
        assert_eq!(life(&g)[0], before[0], "{seats} seats");
        assert_eq!(life(&g)[q], before[q] - 3);
        // Only once.
        let bolt = hand(&mut g, q, "Lightning Bolt");
        priority_to(&mut g, q);
        act(&mut g, Action::Cast(bolt));
        act(&mut g, player(0));
        priority_to(&mut g, 0);
        assert!(!can(&g, Action::Activate(e, 0)));
    }
}

#[test]
fn emissary_of_grudges_protects_your_permanents_too() {
    for (seats, q) in [(2, 1), (4, 3)] {
        let (mut g, e) = emissary(seats, q);
        let theirs = put(&mut g, q, "Grizzly Bears");
        let yours = put(&mut g, 0, "Grizzly Bears");
        bolt_answered(&mut g, e, q, object(yours));
        advance(&mut g, new_target);
        act(&mut g, object(theirs));
        settle(&mut g);
        assert_eq!(zone(&g, yours), Zone::Battlefield, "{seats} seats");
        assert_eq!(zone(&g, theirs), Zone::Graveyard);
    }
}

#[test]
fn emissary_of_grudges_does_nothing_about_anything_else() {
    // Another opponent's spell.
    let (mut g, e) = emissary(4, 2);
    let before = life(&g);
    bolt_answered(&mut g, e, 1, player(0));
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    assert_eq!(life(&g)[0], before[0] - 3);
    // The chosen player's, not aimed at you.
    for (seats, q) in [(2, 1), (4, 2)] {
        let (mut g, e) = emissary(seats, q);
        let before = life(&g);
        bolt_answered(&mut g, e, q, player(q));
        run(&mut g, |g| panic!("asked {:?}", g.decision));
        assert_eq!(life(&g)[q], before[q] - 3);
        assert!(!can(&g, Action::Activate(e, 0)), "used up all the same");
    }
}

/// "As this creature enters", whatever puts it onto the battlefield, and anew each time.
#[test]
fn emissary_of_grudges_chooses_again_when_it_comes_back() {
    let (mut g, e) = emissary(4, 2);
    let (murder, back) = (hand(&mut g, 0, "Murder"), hand(&mut g, 0, "Reanimate"));
    cast_with(&mut g, murder, pick(vec![Target::Object(e)]));
    assert_eq!(zone(&g, e), Zone::Graveyard);
    act(&mut g, Action::Cast(back));
    act(&mut g, object(e));
    advance(&mut g, |g| {
        matches!(g.decision, Some(Decision::ChooseOpponent { .. }))
    });
    assert_eq!(zone(&g, e), Zone::Battlefield);
    act(&mut g, Action::ChoosePlayer(1));
    settle(&mut g);
    let before = life(&g);
    bolt_answered(&mut g, e, 1, player(0));
    advance(&mut g, new_target);
    act(&mut g, player(3));
    settle(&mut g);
    assert_eq!((life(&g)[0], life(&g)[3]), (before[0], before[3] - 3));
}

fn revealed(events: &[Event]) -> Vec<(PlayerId, SecretChoice)> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::SecretChoiceRevealed { player, choice, .. } => Some((player, choice)),
            _ => None,
        })
        .collect()
}

/// The opponents the search of `viewer` has for the Emissary, over many seeds.
fn guesses(g: &Game, e: ObjId, viewer: usize) -> Vec<PlayerId> {
    let zcc = g.obj(e).zcc;
    let mut v: Vec<PlayerId> = (0..40)
        .filter_map(|seed| {
            let mut h = g.clone();
            h.determinize(viewer, seed);
            h.mppb.chosen.iter().find(|c| (c.0, c.1) == (e, zcc)).map(|c| c.2)
        })
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// "Reveal the player you chose: ..." is the cost (CR 602.1a): public as it's activated, before anyone
/// can respond, and until then a secret from the others' search too.
#[test]
fn emissary_of_grudges_reveals_the_player_as_a_cost() {
    let (mut g, e) = emissary(4, 2);
    assert_eq!(guesses(&g, e, 0), [2], "you know");
    assert_eq!(guesses(&g, e, 1), [1, 2, 3], "still secret");
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    priority_to(&mut g, 2);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, player(0));
    priority_to(&mut g, 0);
    let mut events = act(&mut g, Action::Activate(e, 0));
    events.extend(act(&mut g, object(bolt)));
    assert_eq!(g.items.len(), 2, "on the stack");
    assert_eq!(revealed(&events), [(0, SecretChoice::Player(2))]);
    assert_eq!(guesses(&g, e, 1), [2]);
    let mut later = Vec::new();
    while !new_target(&g) {
        later.extend(act(&mut g, Action::PassPriority));
    }
    assert!(revealed(&later).is_empty(), "once");
}

/// CR 113.7a: the ability is independent of its source. The Emissary killed in response, the player
/// revealed still counts.
#[test]
fn emissary_of_grudges_ability_outlasts_it() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let (mut g, e) = emissary(seats, q);
        let before = life(&g);
        let murder = hand(&mut g, 0, "Murder");
        bolt_answered(&mut g, e, q, player(0));
        priority_to(&mut g, 0);
        act(&mut g, Action::Cast(murder));
        act(&mut g, object(e));
        advance(&mut g, new_target);
        assert_eq!(zone(&g, e), Zone::Graveyard);
        act(&mut g, player(q));
        settle(&mut g);
        assert_eq!(
            (life(&g)[0], life(&g)[q]),
            (before[0], before[q] - 3),
            "{seats} seats"
        );
    }
}

/// A new controller chose nobody, so they can't reveal anybody (CR 118.3).
#[test]
fn emissary_of_grudges_works_only_for_the_player_who_chose() {
    let (mut g, e) = emissary(4, 2);
    turn_of(&mut g, 4, 1);
    let magic = hand(&mut g, 1, "Control Magic");
    cast_with(&mut g, magic, pick(vec![Target::Object(e)]));
    assert_eq!(g.obj(e).controller, 1);
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    priority_to(&mut g, 2);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, player(1));
    priority_to(&mut g, 1);
    assert!(!can(&g, Action::Activate(e, 0)));
}

// ----- Summons of Saruman -----

fn army(g: &Game) -> Vec<(i32, i32)> {
    g.permanents(0)
        .filter(|&x| g.has_subtype(x, "Army"))
        .map(|x| (g.power(x), g.toughness(x)))
        .collect()
}

#[test]
fn summons_of_saruman_casts_a_milled_spell_up_to_x() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let drawn = library(&mut g, 0, "Mind Stone");
        let milled: Vec<ObjId> = ["Divination", "Think Twice"]
            .iter()
            .map(|n| library(&mut g, 0, n))
            .collect();
        let summons = hand(&mut g, 0, "Summons of Saruman");
        act(&mut g, Action::CastX(summons, 2));
        advance(&mut g, window);
        assert_eq!(army(&g), [(2, 2)], "{seats} seats");
        assert!(milled.iter().all(|&c| zone(&g, c) == Zone::Graveyard));
        assert!(
            castable(&g, milled[1]) && !castable(&g, milled[0]),
            "3 is more than X"
        );
        act(&mut g, Action::Cast(milled[1]));
        settle(&mut g);
        assert_eq!(zone(&g, drawn), Zone::Hand);
        assert_eq!(zone(&g, milled[1]), Zone::Graveyard);
        assert_eq!((zone(&g, summons), tapped_lands(&g, 0)), (Zone::Graveyard, 4));
    }
}

#[test]
fn summons_of_sarumans_flashback_exiles_x_cards() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let summons = graveyard(&mut g, 0, "Summons of Saruman");
        let fuel: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 0, "Mind Stone")).collect();
        let (deeper, bears, shock) = (
            library(&mut g, 0, "Divination"),
            library(&mut g, 0, "Grizzly Bears"),
            library(&mut g, 0, "Shock"),
        );
        act(&mut g, Action::CastFlashback(summons));
        assert_eq!(g.legal_actions(), (0..=3).map(Action::Amount).collect::<Vec<_>>());
        act(&mut g, Action::Amount(2));
        // Which two is the player's choice.
        assert_eq!(
            g.legal_actions(),
            fuel.iter().map(|&c| Action::Pick(c)).collect::<Vec<_>>()
        );
        act(&mut g, Action::Pick(fuel[2]));
        act(&mut g, Action::Pick(fuel[0]));
        let zones: Vec<Zone> = fuel.iter().map(|&c| zone(&g, c)).collect();
        assert_eq!(
            zones,
            [Zone::Exile, Zone::Graveyard, Zone::Exile],
            "{seats} seats"
        );
        assert_eq!(tapped_lands(&g, 0), 5, "X isn't mana");
        advance(&mut g, window);
        assert_eq!(army(&g), [(2, 2)]);
        assert_eq!(
            (zone(&g, bears), zone(&g, deeper)),
            (Zone::Graveyard, Zone::Library)
        );
        assert!(
            castable(&g, shock) && !castable(&g, fuel[1]),
            "only the cards milled"
        );
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        assert_eq!(
            (zone(&g, shock), zone(&g, summons)),
            (Zone::Graveyard, Zone::Exile)
        );
    }
}

/// With nothing else in the graveyard X can only be 0.
#[test]
fn summons_of_sarumans_flashback_with_an_empty_graveyard() {
    let mut g = game2();
    let summons = graveyard(&mut g, 0, "Summons of Saruman");
    act(&mut g, Action::CastFlashback(summons));
    assert_eq!(g.legal_actions(), [Action::Amount(0)]);
    act(&mut g, Action::Amount(0));
    settle(&mut g);
    assert_eq!(zone(&g, summons), Zone::Exile);
    assert!(army(&g).is_empty(), "a 0/0");
}

// ----- Abstract Performance -----

/// Cast by seat 0 and resolving, seat `q` about to choose: (the game, the face-down pile, the
/// face-up pile).
fn piles(seats: usize, q: usize) -> (Game, Vec<ObjId>, Vec<ObjId>) {
    let mut g = multi(seats);
    let mut top = |names: [&str; 4]| -> Vec<ObjId> { names.iter().map(|n| library(&mut g, 0, n)).collect() };
    let up = top(["Shock", "Forest", "Grizzly Bears", "Mind Stone"]);
    let down = top(["Divination", "Island", "Baleful Strix", "Opt"]);
    let spell = hand(&mut g, 0, "Abstract Performance");
    act(&mut g, Action::Cast(spell));
    if seats > 2 {
        advance(&mut g, |g| {
            matches!(g.decision, Some(Decision::ChooseOpponent { .. }))
        });
        assert_eq!(g.pending, Pending::Decide(0));
        act(&mut g, Action::ChoosePlayer(q));
    }
    let why = to_question(&mut g);
    assert_eq!(why, (W4cGaps3Why::Pile, Pending::Decide(q)));
    assert!(up.iter().chain(&down).all(|&c| zone(&g, c) == Zone::Exile));
    for viewer in 0..seats {
        assert!(
            down.iter().all(|&c| g.exile_hidden_from(viewer, c)),
            "nobody may look yet"
        );
        assert!(up.iter().all(|&c| !g.exile_hidden_from(viewer, c)));
    }
    (g, down, up)
}

fn all_in(g: &Game, cards: &[ObjId], want: Zone) -> bool {
    cards.iter().all(|&c| zone(g, c) == want)
}

#[test]
fn abstract_performance_with_the_face_up_pile_chosen() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let (mut g, down, up) = piles(seats, q);
        act(&mut g, Action::Yes);
        assert!(window(&g));
        assert!(all_in(&g, &up, Zone::Graveyard), "{seats} seats");
        assert!(down.iter().all(|&c| !g.exile_hidden_from(0, c)), "you look at it");
        assert!(down.iter().all(|&c| g.exile_hidden_from(q, c)));
        assert!(castable(&g, down[0]) && !castable(&g, down[1]) && !castable(&g, up[0]));
        act(&mut g, Action::Cast(down[2]));
        assert_eq!(zone(&g, down[2]), Zone::Stack);
        assert!(
            all_in(&g, &[down[0], down[1], down[3]], Zone::Hand),
            "the rest, one spell only"
        );
        settle(&mut g);
        assert_eq!(zone(&g, down[2]), Zone::Battlefield);
        assert_eq!(tapped_lands(&g, 0), 6);
    }
}

#[test]
fn abstract_performance_with_the_face_down_pile_chosen() {
    for (seats, q) in [(2, 1), (4, 3)] {
        let (mut g, down, up) = piles(seats, q);
        act(&mut g, Action::No);
        assert!(window(&g));
        assert!(all_in(&g, &down, Zone::Graveyard), "{seats} seats");
        act(&mut g, Action::PassPriority); // "you may"
        settle(&mut g);
        assert!(all_in(&g, &up, Zone::Hand));
    }
}

/// Four cards or fewer in the library: the face-up pile is empty.
#[test]
fn abstract_performance_with_a_short_library() {
    let mut g = game2();
    let cards = only_library(&mut g, 0, &["Opt", "Shock"]);
    let spell = hand(&mut g, 0, "Abstract Performance");
    act(&mut g, Action::Cast(spell));
    to_question(&mut g);
    act(&mut g, Action::Yes);
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert!(all_in(&g, &cards, Zone::Hand));
}
