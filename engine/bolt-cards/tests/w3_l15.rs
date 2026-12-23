//! Cards push 3, lane L15. Scripts in src/scripts/w3_l15.rs. Helpers copied from
//! tests/w2_l8.rs (from tests/trc_tb.rs).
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

#[test]
fn every_lane_w3_l15_card_is_supported() {
    // Parked (each needs a bolt-core piece or a new token):
    for name in bolt_cards::scripts::W3_L15_SCRIPTED {
        supported(name);
    }
}

#[test]
fn fiery_confluence_two_pings_and_a_burn() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fiery Confluence");
    act(&mut g, Action::CastModal(c, 1)); // 1 to each creature twice, 2 to each opponent
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 38]);
}

#[test]
fn riddles_in_the_dark_splits_four_cards() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Riddles in the Dark");
    let before = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    let after = hand_len(&g, 0) + g.players[0].graveyard.len();
    assert_eq!(
        after,
        before - 1 + 4 + 1,
        "four cards split, Riddles in the graveyard"
    );
}

#[test]
fn vampiric_dragon_grows_when_its_ping_kills() {
    let mut g = game2();
    let dragon = put(&mut g, 0, "Vampiric Dragon");
    let elf = put(&mut g, 1, "Llanowar Elves");
    act(&mut g, Action::Activate(dragon, 0));
    run(&mut g, pick(vec![Target::Object(elf)]));
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    assert_eq!(g.power(dragon), 6);
}

#[test]
fn venomcrawler_grows_when_another_creature_dies() {
    let mut g = game2();
    let v = put(&mut g, 0, "Venomcrawler");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(bear)]));
    assert_eq!(g.power(v), 3);
    assert!(g.keywords(v).has(Keywords::LIFELINK));
}

#[test]
fn skittering_invasion_makes_five_spawn() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Skittering Invasion");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 5);
}

#[test]
fn cruel_revival_kills_and_returns_a_zombie() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let ghoul = graveyard(&mut g, 0, "Diregraf Ghoul");
    let c = hand(&mut g, 0, "Cruel Revival");
    cast_with(&mut g, c, pick(vec![Target::Object(bear), Target::Object(ghoul)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(ghoul).zone, Zone::Hand);
}

#[test]
fn sarah_jane_smith_investigates_once_a_turn() {
    let mut g = game2();
    put(&mut g, 0, "Sarah Jane Smith");
    let a = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, a, first);
    let b = hand(&mut g, 0, "Mind Stone");
    cast_with(&mut g, b, first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn deepfire_elemental_destroys_mana_value_x() {
    let mut g = game2();
    let e = put(&mut g, 0, "Deepfire Elemental");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(
        &mut g,
        Action::ActivateX {
            id: e,
            n: 0,
            victim: None,
            x: 2,
        },
    );
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}

#[test]
fn root_elemental_unmorphs_and_puts_a_creature() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Root Elemental");
    act(&mut g, Action::CastAlternative(r)); // face down for {3}
    run(&mut g, first);
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(r, 0)); // turn it face up for {5}{G}{G}
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    assert_eq!(g.power(r), 6);
}

#[test]
fn aeronaut_admiral_gives_vehicles_flying() {
    let mut g = game2();
    put(&mut g, 0, "Aeronaut Admiral");
    let v = put(&mut g, 0, "Cultivator's Caravan");
    assert!(g.keywords(v).has(Keywords::FLYING));
}
