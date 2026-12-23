//! Core lane last1: Noble Quarry and Hostility (scripts/w4_c_last1.rs; bolt-core game/w4c_last1.rs).
//! Helpers from tests/w4_c_defender.rs.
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

#[test]
fn every_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_LAST1_SCRIPTED {
        supported(name);
    }
}

// ---- Noble Quarry ----

/// Seat 0's `lure` attacks seat 2, which has two creatures able to block and a tapped one: both must.
fn both_must_block(g: &mut Game, lure: ObjId) {
    let able = [0, 1].map(|_| put(g, 2, "Grizzly Bears"));
    let tapped = put(g, 2, "Grizzly Bears");
    let elsewhere = put(g, 3, "Grizzly Bears");
    let other = put(g, 0, "Grizzly Bears");
    attack(g, &[(lure, 2), (other, 2)]);
    settle(g);
    g.objects[tapped.0 as usize].tapped = true;
    to_blocks(g);
    assert!(!legal(g, Action::FinishBlocks), "two are able to block");
    block(g, able[0], lure);
    assert!(!legal(g, Action::FinishBlocks), "the other one too");
    block(g, able[1], lure);
    act(g, Action::FinishBlocks);
    assert!(!g.obj(elsewhere).tapped);
    to_main2(g);
    assert_eq!(life(g)[2], 38, "the other attacker isn't blocked");
}

#[test]
fn noble_quarry_as_a_creature_draws_every_blocker() {
    let mut g = multi(4);
    let quarry = put(&mut g, 0, "Noble Quarry");
    assert_eq!(
        (g.power(quarry), g.toughness(quarry)),
        (1, 1),
        "attached to nothing"
    );
    both_must_block(&mut g, quarry);
}

#[test]
fn noble_quarry_bestowed_makes_the_enchanted_creature_draw_them() {
    let mut g = multi(4);
    let wurm = put(&mut g, 0, "Wurmcoil Engine");
    let quarry = hand(&mut g, 0, "Noble Quarry");
    act(&mut g, Action::CastAlternative(quarry));
    act(&mut g, Action::Target(at(wurm)));
    settle(&mut g);
    assert!(!g.types_of(quarry).creature, "an Aura");
    assert_eq!((g.power(wurm), g.toughness(wurm)), (7, 7));
    both_must_block(&mut g, wurm);
}

// ---- Hostility ----

fn shamans(g: &Game) -> Vec<usize> {
    (0..g.n_players())
        .map(|p| tokens(g, p, "Elemental Shaman").len())
        .collect()
}

#[test]
fn hostility_turns_a_spells_damage_to_an_opponent_into_shamans() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Hostility");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Player(n - 1)]));
        assert_eq!(life(&g), vec![40; n]);
        assert_eq!(shamans(&g)[0], 3);
        let t = tokens(&g, 0, "Elemental Shaman")[0];
        assert_eq!((g.power(t), g.toughness(t)), (3, 1));
        assert!(g.keywords(t).has(Keywords::HASTE) && g.def_of(t).colors[3]);
    }
}

#[test]
fn hostility_prevents_a_spells_damage_to_each_opponent() {
    let mut g = multi(4);
    put(&mut g, 0, "Hostility");
    let breath = hand(&mut g, 0, "Breath of Malfegor");
    cast_with(&mut g, breath, first);
    assert_eq!(life(&g), [40; 4]);
    assert_eq!(shamans(&g), [15, 0, 0, 0]);
}

#[test]
fn hostility_leaves_other_damage_alone() {
    let mut g = multi(4);
    put(&mut g, 0, "Hostility");
    // To yourself, by a spell of yours.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(0)]));
    assert_eq!(life(&g), [37, 40, 40, 40]);
    // To an opponent's creature.
    let bears = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![at(bears)]));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    // By an ability of a permanent.
    let goblin = put(&mut g, 0, "Goblin Bombardment");
    let memnite = put(&mut g, 0, "Memnite");
    let fire = g
        .legal_actions()
        .into_iter()
        .find(|a| match a {
            Action::Activate(x, _) => *x == goblin,
            Action::ActivateWith(x, _, with) => (*x, *with) == (goblin, memnite),
            _ => false,
        })
        .expect("Goblin Bombardment");
    act(&mut g, fire);
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Target(Target::Player(2)), Action::Pick(memnite)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(life(&g), [37, 40, 39, 40]);
    assert_eq!(zone(&g, memnite), Zone::Graveyard);
    // By an opponent's spell, to you and to another player.
    for q in [0, 3] {
        let before = life(&g)[q];
        let bolt = hand(&mut g, 1, "Lightning Bolt");
        while g.pending != Pending::Priority(1) {
            act(&mut g, Action::PassPriority);
        }
        cast_with(&mut g, bolt, pick(vec![Target::Player(q)]));
        assert_eq!(life(&g)[q], before - 3);
    }
    assert_eq!(shamans(&g), [0; 4]);
}

#[test]
fn hostility_prevents_the_damage_before_it_is_tripled() {
    let mut g = multi(4);
    put(&mut g, 0, "Fiery Emancipation");
    put(&mut g, 0, "Hostility");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(2)]));
    assert_eq!(
        (life(&g)[2], shamans(&g)[0]),
        (40, 3),
        "seat 2 orders the replacements"
    );
}

#[test]
fn hostility_makes_nothing_of_damage_that_cant_be_prevented() {
    let mut g = multi(4);
    put(&mut g, 0, "Hostility");
    put(&mut g, 3, "Leyline of Punishment");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(2)]));
    assert_eq!((life(&g)[2], shamans(&g)[0]), (37, 0));
}

#[test]
fn hostility_goes_back_into_its_owners_library() {
    let mut g = multi(4);
    let hostility = put(&mut g, 0, "Hostility");
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![at(hostility)]));
    assert_eq!(zone(&g, hostility), Zone::Library);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(2)]));
    assert_eq!((life(&g)[2], shamans(&g)[0]), (37, 0));
}
