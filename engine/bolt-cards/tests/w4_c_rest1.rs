//! Cards push 4, core lane rest1 (bolt-core's game/w4c_rest1.rs). Helpers from tests/w4_c_attack2.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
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

fn at(id: ObjId) -> Target {
    Target::Object(id)
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Cards in the graveyards of seats 1, 2 and 3.
fn yards(g: &Game) -> Vec<usize> {
    (1..4).map(|q| g.players[q].graveyard.len()).collect()
}

/// Cards in the hands of seats 1, 2 and 3.
fn hands(g: &Game) -> Vec<usize> {
    (1..4).map(|q| g.players[q].hand.len()).collect()
}

/// Seat 0 attacks: each creature the player given. The attack triggers are on the stack after.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in attacks {
        let a = if g.n_players() == 2 {
            Action::Attack(c)
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Passes (no blocks) until something is on the stack: a combat damage trigger, say.
fn until_stack(g: &mut Game) {
    advance(g, |g| {
        !g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(g.pending, Pending::Priority(0));
}

/// Seat 0 casts the instant `name` at `to` and only it resolves: what was on the stack stays.
fn respond(g: &mut Game, name: &str, to: ObjId) {
    assert_eq!(g.pending, Pending::Priority(0));
    let below = g.items.len();
    assert!(below > 0, "nothing to respond to");
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    act(g, Action::Target(at(to)));
    while g.items.len() > below {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), below, "{name} resolved alone");
}

/// To seat 0's second main phase without blocks, the first legal answer to anything asked.
fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2);
}

fn to_attacks(g: &mut Game, p: usize) {
    advance(g, |g| {
        g.active == p && matches!(g.pending, Pending::DeclareAttackers(_))
    });
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// A nonland card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// `run`, choosing player `q` wherever one can be chosen.
fn choosing(q: usize) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let a = Action::ChoosePlayer(q);
        if l.contains(&a) {
            a
        } else {
            l[0]
        }
    }
}

fn block(g: &mut Game, blocker: ObjId, attacker: ObjId) {
    act(g, Action::Block { blocker, attacker });
}

fn to_blocks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(g, Action::PassPriority);
    }
}

// ---- this lane ----

use bolt_core::game::w4c_sunburst::W4cSunburstAsk;

const DESERT: &str = "Ifnir Deadlands";
const DALEK: &str = "Dalek";

fn ask(g: &Game) -> Option<W4cSunburstAsk> {
    match &g.decision {
        Some(Decision::LaneW4cSunburst { ask, .. }) => Some((**ask).clone()),
        _ => None,
    }
}

/// A creature with `n` +1/+1 counters.
fn put_with(g: &mut Game, p: usize, name: &str, n: i32) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].counters = n;
    c
}

/// Targets each of `want` as it's offered, else `No` if that's an answer, else the first.
fn aim(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&c| Action::Target(at(c)))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    }
}

/// Seat 0 casts `name` with X = `x`, and everything resolves.
fn cast_x(g: &mut Game, name: &str, x: u8, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::CastX(c, x));
    run(g, f);
    c
}

#[test]
fn every_lane_w4_c_rest1_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_REST1_SCRIPTED {
        supported(name);
    }
}

// ---- Radiant Flames ----

/// Four seats; seat 0 has only `lands`, everyone a 6/6 Wurmcoil Engine.
fn flames(lands: &[&str]) -> (Game, Vec<ObjId>) {
    let mut g = game_with(4, 0);
    for l in lands {
        put(&mut g, 0, l);
    }
    let engines = (0..4).map(|p| put(&mut g, p, "Wurmcoil Engine")).collect();
    (g, engines)
}

#[test]
fn radiant_flames_asks_when_fewer_colors_are_possible() {
    let lands = ["Plains", "Island", "Mountain", "Mountain", "Mountain"];
    let (mut g, engines) = flames(&lands);
    let c = hand(&mut g, 0, "Radiant Flames");
    act(&mut g, Action::Cast(c));
    assert_eq!(g.pending, Pending::Decide(0));
    let Some(W4cSunburstAsk::Colors { sets }) = ask(&g) else {
        panic!("not asked: {:?}", g.decision);
    };
    let mut sizes: Vec<u32> = sets.iter().map(|s| s.count_ones()).collect();
    sizes.sort_unstable();
    sizes.dedup();
    assert_eq!(sizes, [1, 2, 3], "one to three colors: {sets:?}");
    for (i, set) in sets.iter().enumerate() {
        let mut g = g.clone();
        act(&mut g, Action::Mode(i as u8));
        settle(&mut g);
        for &e in &engines {
            assert_eq!(g.obj(e).damage, set.count_ones() as i32, "{set:b}");
        }
        assert_eq!(life(&g), [40; 4]);
    }
}

#[test]
fn radiant_flames_asks_nothing_with_one_number_of_colors() {
    for (lands, n) in [
        (["Mountain", "Mountain", "Mountain"], 1),
        (["Plains", "Island", "Mountain"], 3),
    ] {
        let (mut g, engines) = flames(&lands);
        let c = hand(&mut g, 0, "Radiant Flames");
        act(&mut g, Action::Cast(c));
        assert!(ask(&g).is_none(), "{:?}", g.decision);
        settle(&mut g);
        assert!(engines.iter().all(|&e| g.obj(e).damage == n));
    }
}

// ---- Kurbis, Harvest Celebrant ----

#[test]
fn kurbis_enters_with_a_counter_for_each_mana_spent() {
    for x in [0, 3] {
        let mut g = multi(4);
        let k = cast_x(&mut g, "Kurbis, Harvest Celebrant", x, first);
        assert_eq!(g.obj(k).counters, i32::from(x) + 2, "X and {{G}}{{G}}");
        assert_eq!(g.power(k), i32::from(x) + 2);
    }
    // Put onto the battlefield, no mana was spent on it: a 0/0.
    let mut g = multi(4);
    let k = graveyard(&mut g, 0, "Kurbis, Harvest Celebrant");
    let r = hand(&mut g, 0, "Reanimate");
    cast_with(&mut g, r, pick(vec![at(k)]));
    assert_eq!(zone(&g, k), Zone::Graveyard);
}

#[test]
fn a_creature_cast_to_enter_as_kurbis_counts_its_own_mana() {
    // CR 707.5: the copied card's "enters with" applies to it. Phantasmal Image costs {1}{U}.
    let mut g = multi(4);
    let kurbis = put_with(&mut g, 1, "Kurbis, Harvest Celebrant", 5);
    let image = hand(&mut g, 0, "Phantasmal Image");
    cast_with(&mut g, image, |g| {
        let pick = Action::Pick(kurbis);
        if legal(g, pick) {
            pick
        } else {
            first(g)
        }
    });
    assert_eq!(g.def_of(image).name, "Kurbis, Harvest Celebrant");
    assert_eq!((zone(&g, image), g.obj(image).counters), (Zone::Battlefield, 2));
    assert_eq!(g.obj(kurbis).counters, 5);
}

#[test]
fn kurbis_shields_another_creature_with_a_counter() {
    let mut g = multi(4);
    let k = cast_x(&mut g, "Kurbis, Harvest Celebrant", 1, first);
    let friend = put_with(&mut g, 2, "Grizzly Bears", 1);
    let plain = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(k, 0));
    assert_eq!(
        object_targets(&g),
        [friend],
        "not Kurbis, nor one without a counter"
    );
    act(&mut g, Action::Target(at(friend)));
    settle(&mut g);
    assert_eq!(g.obj(k).counters, 2);
    // All damage, more than once; the others aren't shielded.
    for _ in 0..2 {
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![at(friend)]));
        assert_eq!((zone(&g, friend), g.obj(friend).damage), (Zone::Battlefield, 0));
    }
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![at(plain)]));
    assert_eq!(zone(&g, plain), Zone::Graveyard);
    // Only this turn.
    turn_of(&mut g, 7, 0);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![at(friend)]));
    assert_eq!(zone(&g, friend), Zone::Graveyard);
}

// ---- Cataclysmic Prospecting ----

#[test]
fn cataclysmic_prospecting_makes_a_tapped_treasure_for_each_desert_mana() {
    // {2}{R}{R} from exactly these: both Deserts have to be used.
    let (mut g, engines) = flames(&["Mountain", "Mountain", DESERT, DESERT]);
    cast_x(&mut g, "Cataclysmic Prospecting", 2, |g| {
        assert!(ask(g).is_none(), "{:?}", g.decision);
        first(g)
    });
    assert!(engines.iter().all(|&e| g.obj(e).damage == 2));
    let made = tokens(&g, 0, "Treasure");
    assert_eq!(made.len(), 2);
    assert!(made.iter().all(|&t| g.obj(t).tapped));
    assert!((1..4).all(|q| tokens(&g, q, "Treasure").is_empty()));
    assert_eq!(life(&g), [40; 4], "creatures only");
    // Without a Desert: none.
    let (mut g, engines) = flames(&["Mountain"; 5]);
    cast_x(&mut g, "Cataclysmic Prospecting", 3, first);
    assert!(engines.iter().all(|&e| g.obj(e).damage == 3));
    assert!(tokens(&g, 0, "Treasure").is_empty());
}

#[test]
fn cataclysmic_prospecting_lets_its_caster_use_the_deserts() {
    let (mut g, _) = flames(&["Mountain", "Mountain", "Mountain", "Mountain", DESERT, DESERT]);
    cast_x(&mut g, "Cataclysmic Prospecting", 2, |g| match ask(g) {
        Some(W4cSunburstAsk::Deserts { options, .. }) => Action::Pick(options[0]),
        None => first(g),
        other => panic!("asked {other:?}"),
    });
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

// ---- Knickknack Ouphe ----

#[test]
fn knickknack_ouphe_puts_small_auras_onto_the_battlefield() {
    let mut g = multi(4);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let below = on_top(&mut g, 0, "Rancor"); // the fifth card
    let big = on_top(&mut g, 0, "Faith's Fetters"); // mana value 4
    let bear = on_top(&mut g, 0, "Grizzly Bears");
    let gift = on_top(&mut g, 0, "Angelic Gift");
    let pacifism = on_top(&mut g, 0, "Pacifism");
    let ouphe = hand(&mut g, 0, "Knickknack Ouphe");
    // X = 3 reveals Pacifism, Angelic Gift and Grizzly Bears.
    let mut offered = Vec::new();
    act(&mut g, Action::CastX(ouphe, 3));
    run(&mut g, |g| {
        let l = g.legal_actions();
        for a in &l {
            if let Action::Pick(c) = a {
                offered.push(*c);
            }
        }
        [Action::Pick(pacifism), Action::Pick(gift), Action::Pick(bears)]
            .into_iter()
            .chain([Action::Target(at(bears))])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!((g.obj(ouphe).counters, g.power(ouphe)), (3, 4));
    assert!(!offered.contains(&bear) && !offered.contains(&big) && !offered.contains(&below));
    for aura in [pacifism, gift] {
        assert_eq!(zone(&g, aura), Zone::Battlefield);
        assert_eq!(g.obj(aura).controller, 0);
        assert_eq!(g.obj(aura).attached_to.map(|e| e.0), Some(bears));
    }
    let library = &g.players[0].library;
    assert_eq!(library[0], bear, "the rest on the bottom");
    assert_eq!(library.last(), Some(&big), "the fourth card stays on top");
    assert_eq!(zone(&g, below), Zone::Library);
}

#[test]
fn knickknack_ouphe_needs_auras_of_at_most_x_and_may_take_none() {
    // X = 4: Faith's Fetters is offered, and nothing has to be taken.
    let mut g = multi(4);
    let gift = on_top(&mut g, 0, "Angelic Gift");
    let big = on_top(&mut g, 0, "Faith's Fetters");
    let mut asked = false;
    let o = cast_x(&mut g, "Knickknack Ouphe", 4, |g| {
        let l = g.legal_actions();
        asked |= l.contains(&Action::Pick(big)) && l.contains(&Action::Pick(gift));
        no_or_first(g)
    });
    assert!(asked);
    assert_eq!(g.obj(o).counters, 4);
    for c in [gift, big] {
        assert_eq!(zone(&g, c), Zone::Library);
        assert!(g.players[0].library[..4].contains(&c));
    }
    // X = 1 reveals Angelic Gift, which costs too much.
    let mut g = multi(4);
    let gift = on_top(&mut g, 0, "Angelic Gift");
    cast_x(&mut g, "Knickknack Ouphe", 1, |g| {
        assert!(!legal(g, Action::Pick(gift)));
        first(g)
    });
    assert_eq!(g.players[0].library[0], gift);
}

// ---- The Goose Mother ----

#[test]
fn the_goose_mother_makes_food_and_eats_it() {
    for (x, foods) in [(0, 0), (1, 1), (3, 2), (4, 2)] {
        let mut g = multi(4);
        let goose = cast_x(&mut g, "The Goose Mother", x, first);
        assert_eq!(g.power(goose), 2 + i32::from(x));
        assert_eq!(tokens(&g, 0, "Food").len(), foods, "X = {x}");
    }
    for eats in [true, false] {
        let mut g = multi(4);
        let goose = cast_x(&mut g, "The Goose Mother", 3, first);
        g.objects[goose.0 as usize].since_turn = 0;
        attack(&mut g, &[(goose, 2)]);
        let cards = g.players[0].hand.len();
        let foods = tokens(&g, 0, "Food");
        let mut asked = 0;
        run(&mut g, |g| {
            asked += 1;
            let l = g.legal_actions();
            assert!(
                l.contains(&Action::No) && l.contains(&Action::Pick(foods[1])),
                "{l:?}"
            );
            if eats {
                Action::Pick(foods[1])
            } else {
                Action::No
            }
        });
        assert_eq!(asked, 1);
        assert_eq!(tokens(&g, 0, "Food").len(), 2 - usize::from(eats));
        assert_eq!(g.players[0].hand.len(), cards + usize::from(eats));
    }
    // No Food: nothing is asked, nothing drawn.
    let mut g = multi(4);
    let goose = put(&mut g, 0, "The Goose Mother");
    attack(&mut g, &[(goose, 1)]);
    let cards = g.players[0].hand.len();
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    assert_eq!(g.players[0].hand.len(), cards);
}

// ---- Kinetic Ooze ----

#[test]
fn kinetic_ooze_destroys_a_small_artifact_or_enchantment() {
    let mut g = multi(4);
    let ring = put(&mut g, 2, "Sol Ring");
    let engine = put(&mut g, 1, "Wurmcoil Engine");
    let ooze = hand(&mut g, 0, "Kinetic Ooze");
    act(&mut g, Action::CastX(ooze, 1));
    let cards = g.players[0].hand.len();
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(object_targets(&g), [ring], "mana value 1 or less");
    run(&mut g, aim(vec![ring]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(zone(&g, engine), Zone::Battlefield);
    assert_eq!(g.obj(ooze).counters, 1);
    assert_eq!(g.players[0].hand.len(), cards, "X is less than 5");
}

#[test]
fn kinetic_ooze_draws_and_doubles_without_a_first_target() {
    for (x, artifact) in [(4, true), (5, true), (9, true), (10, true), (10, false)] {
        let mut g = multi(4);
        let ring = artifact.then(|| put(&mut g, 2, "Sol Ring"));
        let mine = put_with(&mut g, 0, "Grizzly Bears", 2);
        let theirs = put_with(&mut g, 3, "Grizzly Bears", 3);
        let left_out = put_with(&mut g, 1, "Grizzly Bears", 1);
        let bare = put(&mut g, 1, "Grizzly Bears");
        let ooze = hand(&mut g, 0, "Kinetic Ooze");
        let cards = g.players[0].hand.len() - 1;
        act(&mut g, Action::CastX(ooze, x));
        // The artifact is passed on; the creatures are still offered, the Ooze itself isn't.
        run(&mut g, |g| {
            assert!(!legal(g, Action::Target(at(ooze))));
            aim(vec![mine, theirs, bare])(g)
        });
        if let Some(ring) = ring {
            assert_eq!(zone(&g, ring), Zone::Battlefield);
        }
        let n = |c: ObjId| g.obj(c).counters;
        let k = if x >= 10 { 2 } else { 1 };
        assert_eq!(
            [n(mine), n(theirs), n(left_out), n(bare)],
            [2 * k, 3 * k, 1, 0],
            "X = {x}"
        );
        assert_eq!(n(ooze), i32::from(x), "not its own");
        assert_eq!(g.players[0].hand.len(), cards + usize::from(x >= 5), "X = {x}");
    }
}

// ---- Genesis of the Daleks ----

/// Seat 0 has cast Genesis of the Daleks and has had its first three chapters: at the villainous
/// choice's target, on turn 15. `then` runs once chapter III has resolved.
fn genesis(then: impl Fn(&mut Game)) -> (Game, ObjId) {
    let mut g = multi(4);
    let saga = hand(&mut g, 0, "Genesis of the Daleks");
    cast_with(&mut g, saga, first);
    assert_eq!(tokens(&g, 0, DALEK).len(), 1);
    turn_of(&mut g, 7, 0);
    assert_eq!(tokens(&g, 0, DALEK).len(), 3);
    turn_of(&mut g, 11, 0);
    assert_eq!(tokens(&g, 0, DALEK).len(), 6);
    then(&mut g);
    advance(&mut g, |g| {
        g.turn == 15 && matches!(g.pending, Pending::ChooseTarget(0))
    });
    (g, saga)
}

#[test]
fn genesis_of_the_daleks_has_an_opponent_choose() {
    let (mut g, saga) = genesis(|_| {});
    let bears = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let l = g.legal_actions();
    assert!(
        !l.contains(&Action::Target(Target::Player(0))),
        "an opponent: {l:?}"
    );
    act(&mut g, Action::Target(Target::Player(2)));
    let before = life(&g);
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::Decide(2), "the target chooses");
    assert!(matches!(g.decision, Some(Decision::W4cP3Villainous)));
    // The Daleks die: six of power 3, and each opponent of seat 0 loses 18.
    let mut a = g.clone();
    act(&mut a, Action::Mode(0));
    settle(&mut a);
    assert!(tokens(&a, 0, DALEK).is_empty());
    assert_eq!(
        (zone(&a, bears), zone(&a, mine)),
        (Zone::Battlefield, Zone::Battlefield)
    );
    let lost: Vec<i32> = before.iter().zip(life(&a)).map(|(b, n)| b - n).collect();
    assert_eq!(lost, [0, 18, 18, 18]);
    assert_eq!(zone(&a, saga), Zone::Graveyard);
    // Or all the others do.
    act(&mut g, Action::Mode(1));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, DALEK).len(), 6);
    assert_eq!(
        (zone(&g, bears), zone(&g, mine)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(life(&g), before);
}

#[test]
fn genesis_of_the_daleks_counts_every_dalek_that_died_this_turn() {
    // One died on turn 11: not this turn. One more dies in response.
    let (mut g, _) = genesis(|g| {
        let dalek = tokens(g, 0, DALEK)[0];
        let murder = hand(g, 0, "Murder");
        cast_with(g, murder, pick(vec![at(dalek)]));
        assert_eq!(tokens(g, 0, DALEK).len(), 5);
    });
    act(&mut g, Action::Target(Target::Player(3)));
    let before = life(&g);
    let dalek = tokens(&g, 0, DALEK)[0];
    respond(&mut g, "Murder", dalek);
    assert_eq!(tokens(&g, 0, DALEK).len(), 4);
    run(&mut g, |g| {
        assert_eq!(g.pending, Pending::Decide(3));
        Action::Mode(0)
    });
    let lost: Vec<i32> = before.iter().zip(life(&g)).map(|(b, n)| b - n).collect();
    assert_eq!(lost, [0, 15, 15, 15], "the four and the one before them");
}

#[test]
fn genesis_of_the_daleks_counts_its_counters_after_it_left() {
    let mut g = multi(4);
    let saga = hand(&mut g, 0, "Genesis of the Daleks");
    act(&mut g, Action::Cast(saga));
    while zone(&g, saga) != Zone::Battlefield || g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), 1, "chapter I waits");
    g.objects[saga.0 as usize].lore = 2;
    respond(&mut g, "Disenchant", saga);
    assert_eq!(zone(&g, saga), Zone::Graveyard);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, DALEK).len(), 2);
}

#[test]
fn genesis_of_the_daleks_chapters_count_the_counters_of_their_own_saga() {
    // Exiled and returned twice, it's a new object each time (CR 400.7). The first one's chapter counts the
    // two counters it had, though the second one has left since with one.
    let mut g = multi(4);
    let saga = hand(&mut g, 0, "Genesis of the Daleks");
    act(&mut g, Action::Cast(saga));
    while zone(&g, saga) != Zone::Battlefield || g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    g.objects[saga.0 as usize].lore = 2;
    for waiting in [2, 3] {
        let flicker = hand(&mut g, 0, "Flicker of Fate");
        act(&mut g, Action::Cast(flicker));
        act(&mut g, Action::Target(at(saga)));
        while zone(&g, flicker) == Zone::Stack || g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!((zone(&g, saga), g.obj(saga).lore), (Zone::Battlefield, 1));
        assert_eq!(g.items.len(), waiting, "and its own chapter I");
    }
    settle(&mut g);
    assert_eq!(tokens(&g, 0, DALEK).len(), 2 + 1 + 1);
}

// ---- Profane Transfusion ----

#[test]
fn profane_transfusion_exchanges_two_players_life_totals() {
    let mut g = multi(4);
    g.players[1].life = 12;
    g.players[2].life = 30;
    let c = hand(&mut g, 0, "Profane Transfusion");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(1)));
    assert!(!legal(&g, Action::Target(Target::Player(1))), "two players");
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(life(&g), [40, 30, 12, 40]);
    let made = tokens(&g, 0, "Horror");
    assert_eq!(made.len(), 1);
    assert_eq!((g.power(made[0]), g.toughness(made[0])), (18, 18));
    assert!(g.types_of(made[0]).artifact && !g.has_subtype(made[0], "Phyrexian"));
    assert!((1..4).all(|q| tokens(&g, q, "Horror").is_empty()));
    // The same life total: a 0/0, which dies.
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Profane Transfusion");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), [40; 4]);
    assert!((0..4).all(|q| tokens(&g, q, "Horror").is_empty()));
}

#[test]
fn profane_transfusions_horror_enters_with_its_size() {
    // Elemental Bond: "a creature you control with power 3 or greater enters".
    for (other, cards) in [(30, 1), (12, 0)] {
        let mut g = multi(4);
        g.players[1].life = 12;
        g.players[2].life = other;
        put(&mut g, 0, "Elemental Bond");
        let c = hand(&mut g, 0, "Profane Transfusion");
        let before = g.players[0].hand.len() - 1;
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Player(1)));
        act(&mut g, Action::Target(Target::Player(2)));
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before + cards, "12 and {other}");
    }
}

// ---- Nicol Bolas ----

/// Seat 0 has cast Nicol Bolas and turned him into a planeswalker.
fn arisen() -> (Game, ObjId) {
    let mut g = multi(4);
    let bolas = hand(&mut g, 0, "Nicol Bolas, the Ravager");
    let (mine, before) = (g.players[0].hand.len() - 1, hands(&g));
    cast_with(&mut g, bolas, first);
    let fewer: Vec<usize> = before.iter().map(|n| n - 1).collect();
    assert_eq!(hands(&g), fewer, "each opponent discards a card");
    assert_eq!(g.players[0].hand.len(), mine);
    act(&mut g, Action::Activate(bolas, 0));
    settle(&mut g);
    assert_eq!(g.def_of(bolas).name, "Nicol Bolas, the Arisen");
    assert_eq!(g.obj(bolas).loyalty, 7);
    (g, bolas)
}

#[test]
fn nicol_bolas_discards_then_draws_or_burns() {
    let (g, bolas) = arisen();
    let mut a = g.clone();
    let cards = a.players[0].hand.len();
    act(&mut a, Action::Loyalty(bolas, 0));
    settle(&mut a);
    assert_eq!((a.players[0].hand.len(), a.obj(bolas).loyalty), (cards + 2, 9));
    let mut b = g.clone();
    let engine = put(&mut b, 3, "Wurmcoil Engine");
    act(&mut b, Action::Loyalty(bolas, 1));
    run(&mut b, pick(vec![at(engine)]));
    assert_eq!((zone(&b, engine), b.obj(bolas).loyalty), (Zone::Graveyard, 4));
}

#[test]
fn nicol_bolas_takes_a_creature_or_planeswalker_card_from_any_graveyard() {
    let (g, bolas) = arisen();
    for walker in [false, true] {
        let mut g = g.clone();
        let jace = graveyard(&mut g, 2, "Jace, the Mind Sculptor");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let ring = graveyard(&mut g, 1, "Sol Ring");
        act(&mut g, Action::Loyalty(bolas, 2));
        let l = object_targets(&g);
        assert!(l.contains(&jace) && l.contains(&bears) && !l.contains(&ring));
        assert_eq!(l.len(), 2, "no land card: {l:?}");
        let card = if walker { jace } else { bears };
        run(&mut g, pick(vec![at(card)]));
        assert_eq!((zone(&g, card), g.obj(card).controller), (Zone::Battlefield, 0));
        assert_eq!(g.obj(bolas).loyalty, 3);
    }
}

#[test]
fn nicol_bolas_leaves_one_card_in_a_library() {
    let (mut g, bolas) = arisen();
    g.objects[bolas.0 as usize].loyalty = 12;
    let (bottom, others) = (g.players[3].library[0], g.players[1].library.len());
    act(&mut g, Action::Loyalty(bolas, 3));
    run(&mut g, pick(vec![Target::Player(3)]));
    assert_eq!(g.players[3].library, [bottom]);
    assert_eq!(g.players[1].library.len(), others);
    assert_ne!(zone(&g, bolas), Zone::Battlefield, "no loyalty left");
}
