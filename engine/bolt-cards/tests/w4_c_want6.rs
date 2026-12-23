//! Push 4 core, lane want6: fourteen cards. Scripts in src/scripts/w4_c_want6.rs, engine in
//! bolt-core/src/game/w4c_want6.rs. Helpers copied from tests/w4_c_fill1.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{Outcome, MAX_SEATS};
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ManaSource, ObjId, Pending, Step, Target, Zone,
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

/// Seat 0's next attack: `attackers` at seat `q`, each blocked as in `blocks` (blocker, attacker), then
/// on to the second main phase. Triggers and decisions are answered with `f`.
fn fight(
    g: &mut Game,
    q: usize,
    attackers: &[ObjId],
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    declare(g, q, attackers);
    let mut left = blocks.to_vec();
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => match left.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            _ => f(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "every block was made");
}

fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// `p` casts Lightning Bolt at `t`: the active player, with an empty stack.
fn bolt(g: &mut Game, p: usize, t: Target) {
    let card = hand(g, p, "Lightning Bolt");
    cast_with(g, card, pick(vec![t]));
}

/// The life seat `p` loses to `f`.
fn lost(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> i32 {
    let before = g.players[p].life;
    f(g);
    before - g.players[p].life
}

fn equip_to(g: &mut Game, gear: ObjId, on: ObjId) {
    act(g, Action::Activate(gear, 0));
    run(g, pick(vec![Target::Object(on)]));
    let zcc = g.obj(on).zcc;
    assert_eq!(g.obj(gear).attached_to, Some((on, zcc)));
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// The change of each player's life by `f`.
fn change(g: &mut Game, f: impl FnOnce(&mut Game)) -> Vec<i32> {
    let before = life(g);
    f(g);
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

/// Puts the Aura or Equipment `name` of player `p` on `host`.
fn put_on(g: &mut Game, p: usize, name: &str, host: ObjId) -> ObjId {
    let x = put(g, p, name);
    let zcc = g.obj(host).zcc;
    g.objects[x.0 as usize].attached_to = Some((host, zcc));
    x
}

/// Passes until the stack's top entry has resolved, with triggers waiting for a target answered by `f`.
fn resolve_one(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let top = g.items.last().expect("something to resolve").clone();
    while g.items.contains(&top) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = f(g);
        act(g, a);
    }
}

/// Gives player `q` priority now, in the active player's turn.
fn pass_to(g: &mut Game, q: usize) {
    advance(g, |g| g.pending == Pending::Priority(q));
}

/// A creature `owner` owns and `controller` controls.
fn stolen(g: &mut Game, owner: usize, controller: usize, name: &str) -> ObjId {
    let id = put(g, owner, name);
    g.objects[id.0 as usize].controller = controller;
    id
}

fn activate(g: &mut Game, x: ObjId, at: ObjId) {
    act(g, Action::Activate(x, 0));
    run(g, pick(vec![obj(at)]));
}

fn to_step(g: &mut Game, turn: u32, step: Step) {
    let mut guard = 0;
    while (g.turn, g.step) != (turn, step)
        || !g.items.is_empty()
        || !g.triggered.is_empty()
        || !matches!(g.pending, Pending::Priority(_))
    {
        guard += 1;
        assert!(guard < 3000 && g.turn <= turn, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(g),
        };
        act(g, a);
    }
}

fn aim(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn choose(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    }
}

fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

const RED: [bool; 5] = [false, false, false, true, false];

fn size(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn on(x: ObjId) -> Target {
    Target::Object(x)
}

fn lands(g: &Game, p: usize) -> (usize, usize) {
    let all: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    (all.len(), all.iter().filter(|&&x| g.obj(x).tapped).count())
}

fn untap(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// `p` casts `name` with an empty stack, in someone's turn.
fn cast(g: &mut Game, p: usize, name: &str, targets: Vec<Target>) -> ObjId {
    pass_to(g, p);
    let card = hand(g, p, name);
    cast_with(g, card, choose(targets));
    card
}

/// The ability the Aura `aura` on `host` gives it.
fn granted(g: &Game, aura: ObjId, host: ObjId) -> Option<Action> {
    let mine = |a: &Action| matches!(a, Action::Activate(x, _) if *x == aura || *x == host);
    g.legal_actions().into_iter().find(mine)
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Library);
    assert_eq!(g.players[p].library.last(), Some(&id), "the top card");
    id
}

fn has(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn face_downs(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.obj(x).face_down).collect()
}

#[test]
fn every_lane_want6_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_WANT6_SCRIPTED {
        supported(name);
    }
    assert_eq!(bolt_cards::scripts::W4_C_WANT6_SCRIPTED.len(), 14);
}

/// Answers with the first of `want` offered as a target or a pick, then `Yes`/`No` as `yes`.
fn reply(want: Vec<ObjId>, yes: bool) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .flat_map(|&x| [Action::Target(on(x)), Action::Pick(x)])
            .find(|a| l.contains(a))
            .unwrap_or_else(|| if yes { yes_or_first(g) } else { no_or_first(g) })
    }
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Seat 0's `k`th turn after the first, at its first main phase.
fn my_turn(g: &mut Game, k: u32) {
    let n = g.n_players() as u32;
    turn_of(g, 3 + k * n, 0);
}

/// In the end step of turn `turn`, with nothing resolved yet.
fn at_end_step(g: &mut Game, turn: u32) {
    advance(g, |g| {
        (g.turn, g.step) == (turn, Step::End) && matches!(g.pending, Pending::Priority(_))
    });
}

fn entered_now(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].entered_turn = g.turn;
}

// ---- Boomerang Basics ----

#[test]
fn boomerang_basics_draws_only_for_what_you_controlled() {
    for n in [2, 4] {
        let q = aim(n);
        // (owner, controller, whether a card is drawn)
        for (owner, controller) in [(0, 0), (q, q), (0, q), (q, 0)] {
            let mut g = multi(n);
            let x = stolen(&mut g, owner, controller, "Mind Stone");
            let before = hands(&g);
            cast(&mut g, 0, "Boomerang Basics", vec![on(x)]);
            assert_eq!(zone(&g, x), Zone::Hand);
            assert!(g.players[owner].hand.contains(&x), "its owner's hand");
            let mut want = before;
            want[owner] += 1;
            want[0] += (controller == 0) as usize;
            assert_eq!(hands(&g), want, "{n} seats, {owner} owns, {controller} controls");
        }
    }
}

#[test]
fn boomerang_basics_targets_any_nonland_permanent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Glorious Anthem");
        let theirs = put(&mut g, aim(n), "Grizzly Bears");
        let card = hand(&mut g, 0, "Boomerang Basics");
        act(&mut g, Action::Cast(card));
        let mut offered = object_targets(&g);
        offered.sort_by_key(|x| x.0);
        assert_eq!(offered, vec![mine, theirs], "no lands");
        assert!(!g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Target(Target::Player(_)))));
    }
}

// ---- Dour Port-Mage ----

/// The cards seat 0 draws from `f` with Dour Port-Mages and other permanents set up by it: cards gained
/// in hand that came from the library.
fn drawn(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> usize {
    let before = g.players[p].library.len();
    f(g);
    before - g.players[p].library.len()
}

#[test]
fn dour_port_mage_draws_when_it_returns_another() {
    for n in [2, 4] {
        let mut g = multi(n);
        let dour = put(&mut g, 0, "Dour Port-Mage");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, aim(n), "Grizzly Bears");
        act(&mut g, Action::Activate(dour, 0));
        // With one legal target the engine may take it at once.
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert_eq!(object_targets(&g), vec![bears], "another creature you control");
        }
        let k = drawn(&mut g, 0, |g| run(g, reply(vec![bears], true)));
        assert_eq!((zone(&g, bears), k), (Zone::Hand, 1));
        assert!(alive(&g, theirs) && g.obj(dour).tapped);
    }
}

#[test]
fn dour_port_mage_draws_once_for_creatures_that_leave_together() {
    for n in [2, 4] {
        let q = aim(n);
        for sweeper in ["Evacuation", "Final Judgment", "Engulf the Shore"] {
            let mut g = multi(n);
            put(&mut g, 0, "Dour Port-Mage");
            put(&mut g, 0, "Grizzly Bears");
            put(&mut g, 0, "Savannah Lions");
            put(&mut g, q, "Grizzly Bears");
            cast(&mut g, 0, "Dragon Fodder", vec![]);
            untap(&mut g, 0);
            // The Port-Mage leaves at the same time and still sees the others.
            let k = drawn(&mut g, 0, |g| {
                cast(g, 0, sweeper, vec![]);
            });
            assert_eq!(k, 1, "{sweeper}, {n} seats");
            assert!(g.permanents(0).all(|x| !g.types_of(x).creature), "{sweeper}");
        }
    }
}

#[test]
fn each_dour_port_mage_draws_for_the_other() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Dour Port-Mage");
        put(&mut g, 0, "Dour Port-Mage");
        put(&mut g, 0, "Grizzly Bears");
        let k = drawn(&mut g, 0, |g| {
            cast(g, 0, "Engulf the Shore", vec![]);
        });
        assert_eq!(k, 2, "one card for each Port-Mage, {n} seats");
    }
}

#[test]
fn dour_port_mage_counts_events_not_creatures_and_ignores_the_rest() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let dour = put(&mut g, 0, "Dour Port-Mage");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        let c = put(&mut g, 0, "Grizzly Bears");
        let stone = put(&mut g, 0, "Mind Stone");
        let theirs = put(&mut g, q, "Grizzly Bears");
        for (x, spell, cards) in [
            (a, "Unsummon", 1),
            (b, "Swords to Plowshares", 1), // a second event
            (c, "Murder", 0),               // it died
            (theirs, "Unsummon", 0),        // not yours
            (stone, "Boomerang Basics", 1), // its own card; not a creature
            (dour, "Unsummon", 0),          // not another creature
        ] {
            untap(&mut g, 0);
            let k = drawn(&mut g, 0, |g| {
                cast(g, 0, spell, vec![on(x)]);
            });
            assert_eq!(k, cards, "{spell}, {n} seats");
            assert!(!alive(&g, x));
        }
    }
}

// ---- Engulf the Shore ----

#[test]
fn engulf_the_shore_counts_your_islands() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        for _ in 0..4 {
            put(&mut g, q, "Island"); // not yours: they don't count
        }
        let turtle = put(&mut g, q, "Aegis Turtle"); // toughness 5
        let hulk = put(&mut g, q, "Professor Hulk"); // toughness 6
        let bears = put(&mut g, 0, "Grizzly Bears");
        let taken = stolen(&mut g, q, 0, "Savannah Lions");
        let stone = put(&mut g, q, "Mind Stone");
        cast(&mut g, 0, "Engulf the Shore", vec![]);
        assert!(alive(&g, hulk) && alive(&g, stone));
        assert!(g.players[q].hand.contains(&turtle) && g.players[q].hand.contains(&taken));
        assert!(g.players[0].hand.contains(&bears));

        // A sixth Island.
        put(&mut g, 0, "Island");
        untap(&mut g, 0);
        cast(&mut g, 0, "Engulf the Shore", vec![]);
        assert!(g.players[q].hand.contains(&hulk), "{n} seats");
    }
}

// ---- Fblthp ----

#[test]
fn fblthp_draws_two_and_is_shuffled_away() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let fblthp = put(&mut g, 0, "Fblthp, Impossibly Lost");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        let (hand, lib) = (g.players[0].hand.len(), g.players[0].library.len());
        fight(&mut g, q, &[a, b], &[], first);
        assert_eq!(g.players[q].life, 36);
        assert_eq!(g.players[0].hand.len(), hand + 2, "once for the damage of both");
        assert_eq!(g.players[0].library.len(), lib - 2 + 1);
        assert!(g.players[0].library.contains(&fblthp));
        assert!(!g.is_over());
    }
}

#[test]
fn fblthp_wins_with_an_empty_library() {
    for n in [2, 4] {
        for (cards, wins) in [(0, true), (1, true), (2, true), (3, false)] {
            let mut g = multi(n);
            put(&mut g, 0, "Fblthp, Impossibly Lost");
            let bears = put(&mut g, 0, "Grizzly Bears");
            declare(&mut g, aim(n), &[bears]);
            let lib = g.players[0].library.len();
            g.players[0].library.drain(..lib - cards);
            let mut guard = 0;
            while !g.is_over() && g.step != Step::Main2 {
                guard += 1;
                assert!(guard < 300, "stuck at {:?}", g.pending);
                let a = match g.pending {
                    Pending::DeclareBlockers(_) => Action::FinishBlocks,
                    Pending::Priority(_) => Action::PassPriority,
                    _ => first(&g),
                };
                act(&mut g, a);
            }
            let want = if wins { Some(Outcome::Winner(0)) } else { None };
            assert_eq!(g.result, want, "{cards} cards, {n} seats");
        }
    }
}

#[test]
fn fblthp_goes_to_his_owners_library() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let fblthp = stolen(&mut g, q, 0, "Fblthp, Impossibly Lost");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let (mine, theirs) = (g.players[0].hand.len(), g.players[q].library.len());
        fight(&mut g, q, &[bears], &[], first);
        assert_eq!(g.players[0].hand.len(), mine + 2, "his controller draws");
        assert_eq!(g.players[q].library.len(), theirs + 1);
        assert!(g.players[q].library.contains(&fblthp));
    }
}

#[test]
fn fblthp_waits_for_your_turn_and_for_combat_damage() {
    let mut g = multi(4);
    let fblthp = put(&mut g, 0, "Fblthp, Impossibly Lost");
    let bears = put(&mut g, 1, "Grizzly Bears");
    bolt(&mut g, 0, Target::Player(2));
    assert!(alive(&g, fblthp), "not combat damage");
    turn_of(&mut g, 4, 1);
    let hand = g.players[0].hand.len();
    fight(&mut g, 2, &[bears], &[], first);
    assert_eq!(g.players[2].life, 35);
    assert!(alive(&g, fblthp), "not your turn");
    assert_eq!(g.players[0].hand.len(), hand);
}

#[test]
fn an_opponents_fblthp_sees_you_dealt_damage_only_in_their_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let fblthp = put(&mut g, 1, "Fblthp, Impossibly Lost");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        fight(&mut g, 1, &[bears], &[], first);
        assert!(alive(&g, fblthp));
        turn_of(&mut g, 4, 1);
        let hand = g.players[1].hand.len();
        fight(&mut g, 0, &[theirs], &[], first);
        assert!(!alive(&g, fblthp), "{n} seats");
        assert_eq!(g.players[1].hand.len(), hand + 2);
    }
}

// ---- Force of Despair ----

#[test]
fn force_of_despair_destroys_what_entered_this_turn() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let old = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Savannah Lions");
        let juggernaut = put(&mut g, 0, "Darksteel Juggernaut");
        let stone = put(&mut g, 0, "Mind Stone");
        for x in [theirs, juggernaut, stone] {
            entered_now(&mut g, x);
        }
        let new = cast(&mut g, 0, "Llanowar Elves", vec![]);
        cast(&mut g, 0, "Dragon Fodder", vec![]);
        let force = hand(&mut g, q, "Force of Despair");
        let black = hand(&mut g, q, "Murder");
        let white = hand(&mut g, q, "Swords to Plowshares");
        pass_to(&mut g, q);
        let l = g.legal_actions();
        assert!(l.contains(&Action::CastWith(force, black)));
        assert!(!l.contains(&Action::CastWith(force, white)));
        act(&mut g, Action::CastWith(force, black));
        settle(&mut g);
        assert_eq!(zone(&g, black), Zone::Exile);
        assert_eq!(lands(&g, q).1, 0, "no mana paid");
        assert_eq!(zone(&g, new), Zone::Graveyard);
        assert_eq!(zone(&g, theirs), Zone::Graveyard, "every player's");
        assert!(tokens(&g, 0, "Goblin").is_empty());
        assert!(alive(&g, old), "it was there before");
        assert!(
            alive(&g, juggernaut) && alive(&g, stone),
            "indestructible, no creature"
        );
    }
}

#[test]
fn force_of_despair_costs_mana_in_your_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let new = put(&mut g, aim(n), "Grizzly Bears");
        entered_now(&mut g, new);
        let force = hand(&mut g, 0, "Force of Despair");
        let black = hand(&mut g, 0, "Murder");
        let l = g.legal_actions();
        assert!(!l.contains(&Action::CastWith(force, black)) && l.contains(&Action::Cast(force)));
        cast_with(&mut g, force, first);
        assert_eq!(lands(&g, 0).1, 3);
        assert!(!alive(&g, new) && zone(&g, black) == Zone::Hand);
    }
}

// ---- Get Lost ----

#[test]
fn get_lost_gives_its_controller_two_maps() {
    for n in [2, 4] {
        let q = aim(n);
        for name in ["Grizzly Bears", "Glorious Anthem", "Darksteel Juggernaut"] {
            for controller in [0, q] {
                let mut g = multi(n);
                let x = stolen(&mut g, q, controller, name);
                cast(&mut g, 0, "Get Lost", vec![on(x)]);
                assert_eq!(alive(&g, x), name == "Darksteel Juggernaut", "indestructible");
                for p in 0..n {
                    let maps = if p == controller { 2 } else { 0 };
                    assert_eq!(tokens(&g, p, "Map").len(), maps, "{name}, seat {p} of {n}");
                }
            }
        }
    }
}

#[test]
fn get_lost_targets_creatures_enchantments_and_planeswalkers() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let anthem = put(&mut g, q, "Glorious Anthem");
        let jace = walker(&mut g, q, "Jace Beleren", 3);
        put(&mut g, q, "Mind Stone");
        let card = hand(&mut g, 0, "Get Lost");
        act(&mut g, Action::Cast(card));
        let mut offered = object_targets(&g);
        offered.sort_by_key(|x| x.0);
        assert_eq!(offered, vec![bears, anthem, jace]);
        assert_eq!(g.legal_actions().len(), 3, "no players");
        run(&mut g, reply(vec![jace], true));
        assert!(!alive(&g, jace));

        // A Map works.
        turn_of(&mut g, 3 + q as u32, q);
        let elves = put(&mut g, q, "Llanowar Elves");
        let map = tokens(&g, q, "Map")[0];
        act(&mut g, Action::Activate(map, 0));
        run(&mut g, reply(vec![elves], true));
        assert_eq!(tokens(&g, q, "Map").len(), 1);
    }
}

// ---- Mass Calcify ----

#[test]
fn mass_calcify_spares_white_creatures() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mut white = Vec::new();
        let mut other = Vec::new();
        for p in 0..n {
            white.push(put(&mut g, p, "Serra Angel"));
            white.push(put(&mut g, p, "Mind Stone")); // no creature
            other.push(put(&mut g, p, "Grizzly Bears"));
            other.push(put(&mut g, p, "Ornithopter")); // colorless
        }
        cast(&mut g, 0, "Mass Calcify", vec![]);
        assert!(white.iter().all(|&x| alive(&g, x)), "{n} seats");
        assert!(other.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
    }
}

// ---- Phelia ----

/// Phelia attacks seat `q` and exiles `x` if there is one; at the second main phase.
fn phelia_exiles(g: &mut Game, q: usize, x: Option<ObjId>) -> ObjId {
    let phelia = put(g, 0, "Phelia, Exuberant Shepherd");
    fight(g, q, &[phelia], &[], reply(x.into_iter().collect(), false));
    if let Some(x) = x {
        assert_eq!(zone(g, x), Zone::Exile);
    }
    phelia
}

#[test]
fn phelia_returns_the_card_at_the_end_step_and_grows_for_yours() {
    for n in [2, 4] {
        let q = aim(n);
        // (owner, controller): the counter goes with the owner, under whose control it returns.
        for (owner, controller) in [(0, 0), (q, q), (q, 0), (0, q)] {
            let mut g = multi(n);
            let x = stolen(&mut g, owner, controller, "Mind Stone");
            let phelia = phelia_exiles(&mut g, q, Some(x));
            assert_eq!(g.obj(phelia).counters, 0);
            at_end_step(&mut g, 3);
            assert_eq!(g.items.len(), 1, "a triggered ability on the stack");
            assert_eq!((g.items[0].controller, zone(&g, x)), (0, Zone::Exile));
            settle(&mut g);
            assert!(alive(&g, x));
            assert_eq!(g.obj(x).controller, owner, "under its owner's control");
            let counters = if owner == 0 { 1 } else { 0 };
            assert_eq!(g.obj(phelia).counters, counters, "{owner} owns, {n} seats");
            assert_eq!(g.obj(x).counters, 0);
        }
    }
}

#[test]
fn phelia_may_exile_nothing_and_never_herself_or_a_land() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let phelia = put(&mut g, 0, "Phelia, Exuberant Shepherd");
        let stone = put(&mut g, q, "Mind Stone");
        declare(&mut g, q, &[phelia]);
        assert!(matches!(g.pending, Pending::ChooseTarget(0)), "{:?}", g.pending);
        assert_eq!(object_targets(&g), vec![stone]);
        assert!(g.legal_actions().contains(&Action::No), "up to one");
        run(&mut g, no_or_first);
        assert!(alive(&g, stone));
        at_end_step(&mut g, 3);
        assert!(g.items.is_empty());
    }
}

#[test]
fn phelias_tokens_dont_return_and_the_card_does_without_her() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        cast(&mut g, 0, "Dragon Fodder", vec![]);
        let goblin = tokens(&g, 0, "Goblin")[0];
        let phelia = put(&mut g, 0, "Phelia, Exuberant Shepherd");
        fight(&mut g, q, &[phelia], &[], reply(vec![goblin], false));
        to_step(&mut g, 3, Step::End);
        assert_eq!(tokens(&g, 0, "Goblin").len(), 1, "the other one");
        assert_eq!(g.obj(phelia).counters, 0);

        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let phelia = phelia_exiles(&mut g, q, Some(bears));
        cast(&mut g, 0, "Murder", vec![on(phelia)]);
        to_step(&mut g, 3, Step::End);
        assert!(alive(&g, bears), "it returns without her");
        assert_eq!(zone(&g, phelia), Zone::Graveyard);
    }
}

#[test]
fn phelia_as_a_new_object_gets_no_counter() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let phelia = phelia_exiles(&mut g, aim(n), Some(bears));
        cast(&mut g, 0, "Splash Portal", vec![on(phelia)]);
        assert!(alive(&g, phelia));
        to_step(&mut g, 3, Step::End);
        assert!(alive(&g, bears));
        assert_eq!(g.obj(phelia).counters, 0, "CR 400.7");
    }
}

// ---- Settle the Wreckage ----

/// Seat 0 attacks `q` with two Bears and a Goblin token; `q` casts Settle the Wreckage at seat 0 and
/// stops at the question.
fn wreckage(n: usize) -> (Game, Vec<ObjId>, ObjId) {
    let q = aim(n);
    let mut g = multi(n);
    let home = put(&mut g, 0, "Serra Angel");
    cast(&mut g, 0, "Dragon Fodder", vec![]);
    untap(&mut g, 0);
    let goblin = tokens(&g, 0, "Goblin")[0];
    g.objects[goblin.0 as usize].since_turn = 0;
    let taken = stolen(&mut g, q, 0, "Savannah Lions");
    let attackers = vec![put(&mut g, 0, "Grizzly Bears"), taken, goblin];
    declare(&mut g, q, &attackers);
    pass_to(&mut g, q);
    let card = hand(&mut g, q, "Settle the Wreckage");
    act(&mut g, Action::Cast(card));
    let mut guard = 0;
    while !matches!(g.pending, Pending::Decide(_)) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) => Action::Target(Target::Player(0)),
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    (g, attackers, home)
}

#[test]
fn settle_the_wreckage_exiles_the_attackers_for_basic_lands() {
    for n in [2, 4] {
        let (mut g, attackers, home) = wreckage(n);
        assert!(attackers[..2].iter().all(|&x| zone(&g, x) == Zone::Exile));
        assert_eq!(tokens(&g, 0, "Goblin").len(), 1, "the one that stayed home");
        assert!(alive(&g, home), "it doesn't attack");
        assert_eq!(g.pending, Pending::Decide(0), "the attacking player decides");
        assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
        let (all, tapped) = lands(&g, 0);
        run(&mut g, yes_or_first);
        assert_eq!(lands(&g, 0), (all + 3, tapped + 3), "three, the token too");
        for p in 1..n {
            assert_eq!(lands(&g, p).0, 25);
        }
    }
}

#[test]
fn settle_the_wreckage_may_find_fewer_or_not_search() {
    for n in [2, 4] {
        // One land, then no more.
        let (mut g, _, _) = wreckage(n);
        let all = lands(&g, 0).0;
        act(&mut g, Action::Yes);
        let a = first(&g);
        assert!(matches!(a, Action::Pick(_)));
        act(&mut g, a);
        assert!(g.legal_actions().contains(&Action::No));
        run(&mut g, no_or_first);
        assert_eq!(lands(&g, 0).0, all + 1);

        // No search: no land and no shuffle.
        let (mut g, _, _) = wreckage(n);
        let library = g.players[0].library.clone();
        act(&mut g, Action::No);
        assert!(!matches!(g.pending, Pending::Decide(_)), "nothing more is asked");
        assert_eq!(g.players[0].library, library);
        assert_eq!(lands(&g, 0).0, all);
    }
}

#[test]
fn settle_the_wreckage_without_attackers_can_still_shuffle() {
    for n in [2, 4] {
        for yes in [true, false] {
            let q = aim(n);
            let mut g = multi(n);
            let bears = put(&mut g, q, "Grizzly Bears");
            let library = g.players[q].library.clone();
            let card = hand(&mut g, 0, "Settle the Wreckage");
            cast_with(&mut g, card, |g: &Game| {
                let at = Action::Target(Target::Player(q));
                match (g.legal_actions().contains(&at), yes) {
                    (true, _) => at,
                    (_, true) => yes_or_first(g),
                    _ => no_or_first(g),
                }
            });
            assert!(alive(&g, bears));
            assert_eq!(lands(&g, q).0, 25);
            assert_eq!(g.players[q].library != library, yes, "{n} seats");
        }
    }
}

// ---- Silent Hallcreeper ----

/// Seat 0's Hallcreeper hits seat `q`: chooses mode `m`, aimed at `x`. Returns the modes offered.
fn hallcreeper_hits(g: &mut Game, q: usize, h: ObjId, m: u8, x: Option<ObjId>) -> Vec<Action> {
    let mut offered = Vec::new();
    let mut aim = reply(x.into_iter().collect(), true);
    fight(g, q, &[h], &[], |g: &Game| {
        let l = g.legal_actions();
        if l.iter().any(|a| matches!(a, Action::Mode(_))) {
            offered = l;
            return Action::Mode(m);
        }
        aim(g)
    });
    offered
}

#[test]
fn silent_hallcreeper_chooses_each_mode_once() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let h = put(&mut g, 0, "Silent Hallcreeper");
        put(&mut g, q, "Grizzly Bears"); // not yours: it can't be copied
        let l = hallcreeper_hits(&mut g, q, h, 0, None);
        assert_eq!(l, vec![Action::Mode(0), Action::Mode(1)], "nothing to copy");
        assert_eq!((g.players[q].life, size(&g, h)), (39, (3, 3)));
        my_turn(&mut g, 1);
        let k = drawn(&mut g, 0, |g| {
            assert_eq!(hallcreeper_hits(g, q, h, 1, None), vec![Action::Mode(1)]);
        });
        assert_eq!((k, g.players[q].life), (1, 36));
        my_turn(&mut g, 2);
        let l = hallcreeper_hits(&mut g, q, h, 1, None);
        assert!(l.is_empty(), "no mode left: no ability");
        assert_eq!((g.players[q].life, size(&g, h)), (33, (3, 3)));
    }
}

#[test]
fn silent_hallcreeper_cant_be_blocked() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let h = put(&mut g, 0, "Silent Hallcreeper");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let blocker = put(&mut g, q, "Grizzly Bears");
        declare(&mut g, q, &[h, bears]);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
        let l = g.legal_actions();
        assert!(l.contains(&Action::Block {
            blocker,
            attacker: bears
        }));
        assert!(!l.contains(&Action::Block { blocker, attacker: h }));
    }
}

#[test]
fn silent_hallcreeper_becomes_a_copy_for_good() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let h = put(&mut g, 0, "Silent Hallcreeper");
        let angel = put(&mut g, 0, "Serra Angel");
        put(&mut g, q, "Grizzly Bears");
        hallcreeper_hits(&mut g, q, h, 0, None);
        my_turn(&mut g, 1);
        let l = hallcreeper_hits(&mut g, q, h, 2, Some(angel));
        assert_eq!(l, vec![Action::Mode(1), Action::Mode(2)]);
        assert_eq!(g.def_of(h).name, "Serra Angel");
        assert_eq!(size(&g, h), (6, 6), "it keeps its counters");
        my_turn(&mut g, 2);
        assert_eq!(g.def_of(h).name, "Serra Angel", "not only this turn");
        assert!(!has(&g, h, Keywords::UNBLOCKABLE));
    }
}

#[test]
fn a_hallcreeper_that_copies_a_hallcreeper_remembers_its_modes() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let h = put(&mut g, 0, "Silent Hallcreeper");
        let other = put(&mut g, 0, "Silent Hallcreeper");
        hallcreeper_hits(&mut g, q, h, 2, Some(other));
        my_turn(&mut g, 1);
        let l = hallcreeper_hits(&mut g, q, h, 0, None);
        assert_eq!(l, vec![Action::Mode(0), Action::Mode(1)]);
        // The other one has chosen nothing.
        my_turn(&mut g, 2);
        let l = hallcreeper_hits(&mut g, q, other, 0, None);
        assert_eq!(l.len(), 3);
    }
}

#[test]
fn a_hallcreeper_that_became_another_card_has_all_of_its_modes() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let gandalf = put(&mut g, 0, "Gandalf the Grey");
        let h = put(&mut g, 0, "Silent Hallcreeper");
        hallcreeper_hits(&mut g, q, h, 1, None);
        my_turn(&mut g, 1);
        hallcreeper_hits(&mut g, q, h, 2, Some(gandalf));
        assert_eq!(g.def_of(h).name, "Gandalf the Grey");
        assert!(alive(&g, h) && !alive(&g, gandalf), "the legend rule");
        let mut offered = Vec::new();
        let card = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, card, |g: &Game| {
            let l = g.legal_actions();
            if l.iter().any(|a| matches!(a, Action::Mode(_))) {
                offered = l.clone();
                return Action::Mode(1); // 3 damage to each opponent
            }
            let at = Action::Target(Target::Player(q));
            if l.contains(&at) {
                at
            } else {
                l[0]
            }
        });
        assert_eq!(offered, (0..4).map(Action::Mode).collect::<Vec<_>>(), "{n} seats");
    }
}

/// Lazav, who keeps his name, as a Silent Hallcreeper.
#[test]
fn a_hallcreeper_with_another_name_chooses_each_mode_once() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let lazav = put(&mut g, 0, "Lazav, the Multifarious");
        let card = graveyard(&mut g, 0, "Silent Hallcreeper");
        let gandalf = graveyard(&mut g, 0, "Gandalf the Grey");
        let become_it = |g: &mut Game, card: ObjId, x: u8| {
            let a = Action::ActivateX {
                id: lazav,
                n: 0,
                victim: None,
                x,
            };
            act(g, a);
            run(g, reply(vec![card], true));
        };
        become_it(&mut g, card, 2);
        assert!(has(&g, lazav, Keywords::UNBLOCKABLE), "a Hallcreeper");
        let l = hallcreeper_hits(&mut g, q, lazav, 1, None);
        assert_eq!(l, vec![Action::Mode(0), Action::Mode(1)]);
        my_turn(&mut g, 1);
        let l = hallcreeper_hits(&mut g, q, lazav, 0, None);
        assert_eq!(l, vec![Action::Mode(0)], "{n} seats: a card was drawn already");

        // As Gandalf he has other modes, though his name is the same.
        become_it(&mut g, gandalf, 5);
        let mut offered = Vec::new();
        let card = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, card, |g: &Game| {
            let l = g.legal_actions();
            if l.iter().any(|a| matches!(a, Action::Mode(_))) {
                offered = l.clone();
                return Action::Mode(1);
            }
            let at = Action::Target(Target::Player(q));
            if l.contains(&at) {
                at
            } else {
                l[0]
            }
        });
        assert_eq!(offered.len(), 4, "{n} seats");
    }
}

#[test]
fn a_blinked_hallcreeper_is_another_creature() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let h = put(&mut g, 0, "Silent Hallcreeper");
        let angel = put(&mut g, 0, "Serra Angel");
        declare(&mut g, q, &[h]);
        let mut guard = 0;
        while g.items.is_empty() {
            guard += 1;
            assert!(guard < 100, "stuck at {:?}", g.pending);
            let l = g.legal_actions();
            let a = match g.pending {
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ if l.contains(&Action::Mode(2)) => Action::Mode(2),
                _ => reply(vec![angel], true)(&g),
            };
            act(&mut g, a);
        }
        pass_to(&mut g, 0);
        assert_eq!(g.items.len(), 1, "the copy trigger waits");
        let card = hand(&mut g, 0, "Ephemerate");
        cast_with(&mut g, card, reply(vec![h], true));
        assert!(alive(&g, h));
        assert_eq!(g.def_of(h).name, "Silent Hallcreeper", "{n} seats: CR 400.7");
    }
}

// ---- Splash Portal ----

#[test]
fn splash_portal_draws_for_birds_frogs_otters_and_rats() {
    for n in [2, 4] {
        for (name, cards) in [
            ("Birds of Paradise", 1),
            ("Dour Port-Mage", 1), // a Frog
            ("Grizzly Bears", 0),
        ] {
            let mut g = multi(n);
            let x = put(&mut g, 0, name);
            g.objects[x.0 as usize].counters = 2;
            let k = drawn(&mut g, 0, |g| {
                cast(g, 0, "Splash Portal", vec![on(x)]);
            });
            assert!(alive(&g, x));
            assert_eq!((g.obj(x).counters, g.obj(x).entered_turn), (0, g.turn), "new");
            assert_eq!(k, cards, "{name}, {n} seats");
        }
    }
}

#[test]
fn splash_portal_returns_it_to_its_owner() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let birds = stolen(&mut g, q, 0, "Birds of Paradise");
        put(&mut g, q, "Birds of Paradise");
        let card = hand(&mut g, 0, "Splash Portal");
        let before = hands(&g);
        act(&mut g, Action::Cast(card));
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert_eq!(object_targets(&g), vec![birds], "a creature you control");
        }
        run(&mut g, reply(vec![birds], true));
        assert_eq!((zone(&g, birds), g.obj(birds).controller), (Zone::Battlefield, q));
        // One card cast, one drawn, by the caster.
        assert_eq!(hands(&g), before);
    }
}

#[test]
fn splash_portal_on_a_token_brings_nothing_back_and_a_bird_draws() {
    for n in [2, 4] {
        let mut g = multi(n);
        cast(&mut g, 0, "Migratory Route", vec![]);
        let birds = tokens(&g, 0, "Bird");
        assert_eq!(birds.len(), 4);
        let k = drawn(&mut g, 0, |g| {
            cast(g, 0, "Splash Portal", vec![on(birds[0])]);
        });
        assert_eq!((tokens(&g, 0, "Bird").len(), k), (3, 1), "CR 111.8, 608.2h");

        cast(&mut g, 0, "Dragon Fodder", vec![]);
        let goblin = tokens(&g, 0, "Goblin")[0];
        let k = drawn(&mut g, 0, |g| {
            cast(g, 0, "Splash Portal", vec![on(goblin)]);
        });
        assert_eq!((tokens(&g, 0, "Goblin").len(), k), (1, 0), "{n} seats");
    }
}

#[test]
fn splash_portal_looks_at_what_a_clone_became() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, aim(n), "Grizzly Bears");
        let birds = put(&mut g, aim(n), "Birds of Paradise");
        for (was, now, cards) in [(bears, birds, 1), (birds, bears, 0)] {
            untap(&mut g, 0);
            let clone = hand(&mut g, 0, "Clever Impersonator");
            cast_with(&mut g, clone, reply(vec![was], true));
            assert_eq!(g.def_of(clone).name, g.def_of(was).name);
            let portal = hand(&mut g, 0, "Splash Portal");
            let k = drawn(&mut g, 0, |g| {
                act(g, Action::Cast(portal));
                run(g, |g: &Game| {
                    let l = g.legal_actions();
                    [Action::Target(on(clone)), Action::Pick(now)]
                        .into_iter()
                        .find(|a| l.contains(a))
                        .unwrap_or_else(|| yes_or_first(g))
                });
            });
            assert_eq!(g.def_of(clone).name, g.def_of(now).name);
            assert_eq!(k, cards, "it returned as {}, {n} seats", g.def_of(now).name);
        }
    }
}

// ---- Split Up ----

#[test]
fn split_up_destroys_the_tapped_or_the_untapped() {
    for n in [2, 4] {
        for mode in [0, 1] {
            let mut g = multi(n);
            let mut tapped = Vec::new();
            let mut untapped = Vec::new();
            for p in 0..n {
                let x = put(&mut g, p, "Grizzly Bears");
                g.objects[x.0 as usize].tapped = true;
                tapped.push(x);
                untapped.push(put(&mut g, p, "Grizzly Bears"));
            }
            let stone = put(&mut g, 0, "Mind Stone");
            let card = hand(&mut g, 0, "Split Up");
            act(&mut g, Action::CastModal(card, mode));
            settle(&mut g);
            assert!(tapped.iter().all(|&x| alive(&g, x) == (mode == 1)), "{n} seats");
            assert!(untapped.iter().all(|&x| alive(&g, x) == (mode == 0)), "{n} seats");
            assert!(alive(&g, stone));
        }
    }
}

// ---- Teferi's Time Twist ----

#[test]
fn time_twist_returns_a_creature_with_a_counter() {
    for n in [2, 4] {
        let q = aim(n);
        for (owner, name, counters) in [
            (0, "Grizzly Bears", 1),
            (q, "Grizzly Bears", 1),
            (0, "Mind Stone", 0),
            (0, "Island", 0),
        ] {
            let mut g = multi(n);
            let x = stolen(&mut g, owner, 0, name);
            cast(&mut g, 0, "Teferi's Time Twist", vec![on(x)]);
            assert_eq!(zone(&g, x), Zone::Exile);
            at_end_step(&mut g, 3);
            assert_eq!((g.items.len(), zone(&g, x)), (1, Zone::Exile));
            settle(&mut g);
            assert_eq!((zone(&g, x), g.obj(x).controller), (Zone::Battlefield, owner));
            assert_eq!(g.obj(x).counters, counters, "{name}, {n} seats");
        }
    }
}

#[test]
fn time_twist_in_an_end_step_waits_for_the_next_one() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        to_step(&mut g, 3, Step::End);
        cast(&mut g, 0, "Teferi's Time Twist", vec![on(bears)]);
        assert_eq!((g.turn, g.step), (3, Step::End));
        turn_of(&mut g, 4, 1);
        assert_eq!(zone(&g, bears), Zone::Exile);
        to_step(&mut g, 4, Step::End);
        assert!(alive(&g, bears), "{n} seats");
        assert_eq!(g.obj(bears).counters, 1);
    }
}

#[test]
fn time_twist_targets_your_permanents_and_an_aura_finds_a_host() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Serra Angel");
        let aura = put_on(&mut g, 0, "Spectral Flight", bears);
        let card = hand(&mut g, 0, "Teferi's Time Twist");
        act(&mut g, Action::Cast(card));
        let offered = object_targets(&g);
        assert!(offered.contains(&aura) && offered.contains(&bears) && !offered.contains(&theirs));
        run(&mut g, reply(vec![aura], true));
        assert_eq!((zone(&g, aura), size(&g, bears)), (Zone::Exile, (2, 2)));
        at_end_step(&mut g, 3);
        run(&mut g, reply(vec![theirs], true));
        assert!(alive(&g, aura));
        assert_eq!(
            g.obj(aura).attached_to.map(|a| a.0),
            Some(theirs),
            "its owner chose"
        );
        assert_eq!((size(&g, theirs), g.obj(aura).counters), ((6, 6), 0));
    }
}

#[test]
fn a_time_twisted_clone_gets_the_counter_for_what_it_becomes() {
    for n in [2, 4] {
        for (name, counters) in [("Grizzly Bears", 1), ("Mind Stone", 0)] {
            let mut g = multi(n);
            let was = put(&mut g, aim(n), "Serra Angel");
            let now = put(&mut g, aim(n), name);
            let clone = hand(&mut g, 0, "Clever Impersonator");
            cast_with(&mut g, clone, reply(vec![was], true));
            assert_eq!(g.def_of(clone).name, "Serra Angel");
            cast(&mut g, 0, "Teferi's Time Twist", vec![on(clone)]);
            at_end_step(&mut g, 3);
            run(&mut g, reply(vec![now], true));
            assert_eq!(g.def_of(clone).name, name);
            assert_eq!(g.obj(clone).counters, counters, "as {name}, {n} seats");
            assert_eq!(g.obj(now).counters, 0);
        }
    }
}

#[test]
fn a_time_twisted_token_doesnt_return() {
    for n in [2, 4] {
        let mut g = multi(n);
        cast(&mut g, 0, "Dragon Fodder", vec![]);
        let goblin = tokens(&g, 0, "Goblin")[0];
        cast(&mut g, 0, "Teferi's Time Twist", vec![on(goblin)]);
        to_step(&mut g, 3, Step::End);
        assert_eq!(tokens(&g, 0, "Goblin").len(), 1, "{n} seats");
    }
}

#[test]
fn a_twist_and_phelia_wait_side_by_side() {
    for n in [2, 4] {
        let mut g = multi(n);
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        let phelia = phelia_exiles(&mut g, aim(n), Some(a));
        cast(&mut g, 0, "Teferi's Time Twist", vec![on(b)]);
        at_end_step(&mut g, 3);
        assert_eq!(g.items.len(), 2);
        settle(&mut g);
        assert!(alive(&g, a) && alive(&g, b));
        let counters = [a, b, phelia].map(|x| g.obj(x).counters);
        assert_eq!(counters, [0, 1, 1], "{n} seats");
    }
}

// ---- The Reality Chip ----

#[test]
fn the_reality_chip_plays_the_top_card_while_attached() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        let chip = put(&mut g, 0, "The Reality Chip");
        let bears = put(&mut g, 0, "Grizzly Bears");
        library(&mut g, 0, "Mind Stone");
        let island = library(&mut g, 0, "Island");
        let theirs = library(&mut g, q, "Opt");
        let plays = |g: &Game, x: ObjId| {
            let l = g.legal_actions();
            l.contains(&Action::Cast(x)) || l.contains(&Action::PlayLand(x))
        };
        assert!(g.types_of(chip).creature && size(&g, chip) == (0, 4));
        assert!(!plays(&g, island), "not attached");
        act(&mut g, Action::Activate(chip, 0));
        run(&mut g, reply(vec![bears], true));
        assert_eq!(g.obj(chip).attached_to.map(|a| a.0), Some(bears));
        assert!(!g.types_of(chip).creature, "CR 702.151b");
        assert!(plays(&g, island));
        act(&mut g, Action::PlayLand(island));
        let stone = *g.players[0].library.last().unwrap();
        assert!(alive(&g, island) && plays(&g, stone), "and casts spells");
        assert!(!plays(&g, theirs), "your library");
        act(&mut g, Action::Cast(stone));
        settle(&mut g);
        assert!(alive(&g, stone));

        // Its host is gone: it's a creature again and gives nothing.
        let more = library(&mut g, 0, "Mind Stone");
        untap(&mut g, 0);
        assert!(plays(&g, more));
        cast(&mut g, 0, "Unsummon", vec![on(bears)]);
        assert!(!plays(&g, more) && g.types_of(chip).creature, "{n} seats");
    }
}

#[test]
fn the_reality_chip_unattaches() {
    for n in [2, 4] {
        let mut g = multi(n);
        let chip = put(&mut g, 0, "The Reality Chip");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let top = library(&mut g, 0, "Mind Stone");
        assert!(!g.legal_actions().contains(&Action::Activate(chip, 1)));
        act(&mut g, Action::Activate(chip, 0));
        run(&mut g, reply(vec![bears], true));
        assert!(g.legal_actions().contains(&Action::Cast(top)));
        act(&mut g, Action::Activate(chip, 1));
        settle(&mut g);
        assert_eq!(g.obj(chip).attached_to, None);
        assert!(!g.legal_actions().contains(&Action::Cast(top)), "{n} seats");
    }
}

/// Two games in lockstep, the second with this lane's cards in exile (so every hook they use is on) where
/// the first has Plains: existing cards play exactly the same.
fn my_cards_change_nothing(n: usize, seed: u64) {
    let start = |mine: bool| {
        let mut g = game_with(n, 4);
        g.multi_combat = n > 2;
        for p in 0..n {
            for c in [
                "Grizzly Bears",
                "Serra Angel",
                "Wall of Omens",
                "Mind Stone",
                "Llanowar Elves",
            ] {
                put(&mut g, p, c);
            }
            walker(&mut g, p, "Jace Beleren", 3);
            for c in [
                "Murder",
                "Giant Growth",
                "Lightning Bolt",
                "Disenchant",
                "Rancor",
                "Unsummon",
            ] {
                hand(&mut g, p, c);
            }
        }
        for name in bolt_cards::scripts::W4_C_WANT6_SCRIPTED {
            let card = if mine { cid(name) } else { cid("Plains") };
            g.add_card(0, card, Zone::Exile);
        }
        g
    };
    let (mut a, mut b) = (start(false), start(true));
    let mut x = seed;
    for step in 0..500 {
        assert_eq!(a.pending, b.pending, "step {step}");
        assert_eq!(a.items, b.items, "step {step}");
        assert_eq!(life(&a), life(&b), "step {step}");
        if a.is_over() {
            break;
        }
        let l = a.legal_actions();
        assert_eq!(l, b.legal_actions(), "step {step}");
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let choice = l[(x >> 33) as usize % l.len()];
        assert_eq!(
            act(&mut a, choice),
            act(&mut b, choice),
            "step {step}: {choice:?}"
        );
        for (o, q) in a.objects.iter().zip(&b.objects) {
            assert_eq!(
                (o.zone, o.zcc, o.counters, o.tapped, o.controller),
                (q.zone, q.zcc, q.counters, q.tapped, q.controller),
                "step {step}"
            );
        }
    }
}

#[test]
fn games_without_my_cards_stay_the_same() {
    for seed in 41..=44 {
        my_cards_change_nothing(2, seed);
    }
    for seed in 51..=52 {
        my_cards_change_nothing(4, seed);
    }
}
