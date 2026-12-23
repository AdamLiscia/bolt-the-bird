//! Cards push 4, lane BUGS74: exalted and "attacks alone" are settled as attackers are declared. Helpers
//! copied from w4_c_grants3.rs.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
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

fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn to_attackers(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
}

fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    to_attackers(g);
    for &(c, q) in attackers {
        let a = if g.n_players() == 2 {
            Action::Attack(c)
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn cast_at(g: &mut Game, p: usize, name: &str, at: &[ObjId]) {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    for &t in at {
        act(g, Action::Target(obj(t)));
    }
    run(g, first);
}

fn choose(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// The live cards with exalted, or its words.
const EXALTED: [&str; 5] = [
    "Agents of S.H.I.E.L.D.",
    "Ignoble Hierarch",
    "Noble Hierarch",
    "Qasali Pridemage",
    "Sovereigns of Lost Alara",
];

fn waiting(g: &Game) -> usize {
    g.items.len() + g.triggered.len()
}

/// CR 702.83b: "A creature "attacks alone" if it's the only creature declared as an attacker in a given
/// combat phase."
#[test]
fn one_of_two_attackers_isnt_alone_once_the_other_is_gone() {
    for n in [2, 4] {
        for name in EXALTED {
            let q = far(n);
            let mut g = multi(n);
            put(&mut g, 0, name);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let elemental = put(&mut g, 0, "Fire Elemental");
            let aura = on_top(&mut g, 0, "Wingspan Stride");
            attack(&mut g, &[(bears, q), (elemental, 1)]);
            assert_eq!(waiting(&g), 0, "{name}: nothing triggers");
            cast_at(&mut g, 0, "Murder", &[elemental]);
            let c = g.combat.as_ref().unwrap();
            assert_eq!(c.attackers, [bears]);
            assert_eq!((g.power(bears), g.toughness(bears)), (2, 2), "{name} {n}");
            assert_eq!(g.obj(aura).zone, Zone::Library, "{name} {n}");
        }
    }
}

#[test]
fn a_lone_attacker_is_exalted() {
    for n in [2, 4] {
        for name in EXALTED {
            let q = far(n);
            let mut g = multi(n);
            put(&mut g, 0, name);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let aura = on_top(&mut g, 0, "Wingspan Stride");
            attack(&mut g, &[(bears, q)]);
            let sovereigns = name == "Sovereigns of Lost Alara";
            assert_eq!(waiting(&g), if sovereigns { 2 } else { 1 }, "{name} {n}");
            // Another object isn't the creature that attacked.
            let mut h = g.clone();
            cast_at(&mut h, 0, "Cloudshift", &[bears]);
            assert_eq!((h.obj(bears).zone, h.power(bears)), (Zone::Battlefield, 2));
            assert_eq!(h.obj(aura).zone, Zone::Library, "{name} {n}");

            run(&mut g, choose(vec![Action::Pick(aura)]));
            // "Enchanted creature gets +1/+1 and has flying."
            let power = if sovereigns { 4 } else { 3 };
            assert_eq!(g.power(bears), power, "{name} {n}");
            assert_eq!(g.obj(aura).zone == Zone::Battlefield, sovereigns, "{name} {n}");
        }
    }
}

/// Creatures put onto the battlefield attacking weren't declared as attackers (CR 508.4).
#[test]
fn tokens_that_join_the_attack_change_nothing() {
    for n in [2, 4] {
        for name in ["Noble Hierarch", "Sovereigns of Lost Alara"] {
            let q = far(n);
            let mut g = multi(n);
            put(&mut g, 0, name);
            // "Whenever this creature attacks, create two 1/1 white Soldier creature tokens that are
            // tapped and attacking."
            let hero = put(&mut g, 0, "Hero of Bladehold");
            let aura = on_top(&mut g, 0, "Wingspan Stride");
            attack(&mut g, &[(hero, q)]);
            // Every order of the triggers: the tokens may be there first.
            run(&mut g, choose(vec![Action::Pick(aura)]));
            let c = g.combat.as_ref().unwrap();
            assert_eq!(c.attackers.len(), 3);
            let attached = name == "Sovereigns of Lost Alara";
            assert_eq!(g.power(hero), if attached { 5 } else { 4 }, "{name} {n}");
            assert_eq!(g.obj(aura).zone == Zone::Battlefield, attached, "{name} {n}");
        }
    }
}
