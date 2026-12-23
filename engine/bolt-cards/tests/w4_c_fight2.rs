//! Cards push 4, engine lane fight2. Scripts in src/scripts/w4_c_fight2.rs. Helpers as in
//! w4_c_restrict.rs.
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

// ---------------------------------------------------------------- this lane's helpers

/// `n` seats with these permanents for each seat, at seat 0's first main phase.
fn table(n: usize, board: &[(usize, &str)]) -> (Game, Vec<ObjId>) {
    let mut g = multi(n);
    let ids = board.iter().map(|&(p, name)| put(&mut g, p, name)).collect();
    (g, ids)
}

/// Plays on until `done`, declaring as little as the rules allow.
fn on_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?} on turn {}", g.pending, g.turn);
        let l = g.legal_actions();
        let a = [
            Action::FinishAttacks,
            Action::FinishBlocks,
            Action::PassPriority,
            Action::No,
        ]
        .into_iter()
        .find(|a| l.contains(a))
        .unwrap_or(l[0]);
        act(g, a);
    }
}

/// Seat `p` declares attackers on turn `turn`.
fn attacks_on(g: &mut Game, turn: u32, p: usize) -> Vec<Action> {
    on_until(g, |g| {
        assert!(g.turn <= turn, "seat {p} never declared attackers on turn {turn}");
        g.turn == turn && g.pending == Pending::DeclareAttackers(p)
    });
    g.legal_actions()
}

/// Seat `p` declares blockers now.
fn blocks_of(g: &mut Game, p: usize) -> Vec<Action> {
    on_until(g, |g| {
        assert!(g.combat.is_some(), "no blocks to declare");
        g.pending == Pending::DeclareBlockers(p)
    });
    g.legal_actions()
}

fn at(c: ObjId, q: usize) -> Action {
    Action::AttackPlayer(c, q)
}

fn block(blocker: ObjId, attacker: ObjId) -> Action {
    Action::Block { blocker, attacker }
}

fn declare(g: &mut Game, attacks: &[Action]) {
    for &a in attacks {
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn can(l: &[Action], c: ObjId) -> bool {
    l.iter().any(|a| match *a {
        Action::Attack(x) | Action::AttackPlayer(x, _) | Action::AttackPlaneswalker(x, _) => x == c,
        _ => false,
    })
}

/// The opponents of the attacker that `c` can attack.
fn whom(l: &[Action], c: ObjId) -> Vec<usize> {
    l.iter()
        .filter_map(|a| match *a {
            Action::AttackPlayer(x, q) if x == c => Some(q),
            _ => None,
        })
        .collect()
}

/// Casts `name` for seat 0 from hand, answering with `f`.
fn cast_new(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

fn activate(g: &mut Game, c: ObjId, n: usize, want: Vec<Target>) {
    act(g, Action::Activate(c, n));
    run(g, pick(want));
}

// Test creatures: vanilla bodies from the pool.
const BEAR: &str = "Grizzly Bears"; // 2/2
const BIG: &str = "Colossal Dreadmaw"; // 6/6 trample

const FLIER: &str = "Serra Angel"; // 4/4 flying, white
const HAWK: &str = "Suntail Hawk"; // 1/1 flying, white
const WALL: &str = "Wall of Omens"; // 0/4 defender

/// Answers the first target offered of `want`, else yes, else the first legal action.
fn aim(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .chain([Action::Yes])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn walker(g: &mut Game, p: usize) -> ObjId {
    let c = put(g, p, "Jace Beleren");
    g.objects[c.0 as usize].loyalty = 4;
    c
}

/// Plays to the second main phase; nobody may ever declare `b` blocking `a`.
fn never_blocks(g: &mut Game, b: ObjId, a: ObjId) {
    on_until(g, |g| {
        if matches!(g.pending, Pending::DeclareBlockers(_)) {
            assert!(!g.legal_actions().contains(&block(b, a)));
        }
        g.step == Step::Main2
    });
}

/// Passes until nothing is on the stack.
fn quiet(g: &mut Game) {
    on_until(g, |g| g.items.is_empty() && g.triggered.is_empty());
}

// ---------------------------------------------------------------- the cards

#[test]
fn shielding_plax() {
    for n in [2, 4] {
        let foe = n / 2;
        let (mut g, v) = table(n, &[(0, BEAR), (0, BIG)]);
        let before = g.players[0].hand.len();
        let aura = cast_new(&mut g, "Shielding Plax", pick(vec![obj(v[0])]));
        assert_eq!(g.obj(aura).attached_to.map(|a| a.0), Some(v[0]));
        assert_eq!(g.players[0].hand.len(), before + 1);
        // Its controller can target the Bear; an opponent can't.
        let growth = hand(&mut g, 0, "Giant Growth");
        act(&mut g, Action::Cast(growth));
        assert!(object_targets(&g).contains(&v[0]));
        run(&mut g, pick(vec![obj(v[0])]));
        turn_of(&mut g, 3 + foe as u32, foe);
        let bolt = hand(&mut g, foe, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        let l = object_targets(&g);
        assert!(!l.contains(&v[0]) && l.contains(&v[1]), "{n} seats");
    }
}

#[test]
fn angler_turtle() {
    for n in [2, 4] {
        let foe = n / 2;
        let (mut g, v) = table(n, &[(0, "Angler Turtle"), (0, BEAR), (foe, BEAR), (foe, WALL)]);
        assert!(g.keywords(v[0]).has(Keywords::HEXPROOF));
        assert!(attacks_on(&mut g, 3, 0).contains(&Action::FinishAttacks)); // not its own side
        let l = attacks_on(&mut g, 3 + foe as u32, foe);
        assert!(
            can(&l, v[2]) && !can(&l, v[3]) && !l.contains(&Action::FinishAttacks),
            "{n} seats"
        );
        let a = l.into_iter().find(|a| can(&[*a], v[2])).unwrap();
        act(&mut g, a);
        assert!(g.legal_actions().contains(&Action::FinishAttacks));
    }
}

#[test]
fn shifting_sliver() {
    // Everyone's Slivers, whoever controls Shifting Sliver.
    let board = [
        (0, "Shifting Sliver"),
        (0, "Necrotic Sliver"),
        (0, BEAR),
        (2, "Necrotic Sliver"),
        (2, BEAR),
    ];
    let (mut g, v) = table(4, &board);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 2), at(v[1], 2), at(v[2], 2)]);
    let l = blocks_of(&mut g, 2);
    for sliver in [v[0], v[1]] {
        assert!(l.contains(&block(v[3], sliver)) && !l.contains(&block(v[4], sliver)));
    }
    assert!(l.contains(&block(v[4], v[2])));
    // An opponent's Sliver, two seats.
    let (mut g, v) = table(2, &[(0, "Shifting Sliver"), (1, "Necrotic Sliver"), (0, BEAR)]);
    attacks_on(&mut g, 4, 1);
    declare(&mut g, &[Action::Attack(v[1])]);
    let l = blocks_of(&mut g, 0);
    assert!(l.contains(&block(v[0], v[1])) && !l.contains(&block(v[2], v[1])));
}

/// `by` crews `c` alone, with its first ability.
fn crew(g: &mut Game, c: ObjId, by: ObjId) {
    act(g, Action::ActivateWith(c, 0, by));
    run(g, yes_or_first);
    quiet(g);
    assert!(g.types_of(c).creature, "crewed");
}

#[test]
fn deluxe_dragster() {
    for n in [2, 4] {
        let foe = n / 2;
        let board = [
            (0, "Deluxe Dragster"),
            (0, BEAR),
            (foe, BEAR),
            (foe, "Smuggler's Copter"),
        ];
        let (mut g, v) = table(n, &board);
        let bolt = graveyard(&mut g, foe, "Lightning Bolt");
        graveyard(&mut g, foe, BEAR); // not a creature card
        graveyard(&mut g, 0, "Lightning Bolt");
        if n == 4 {
            graveyard(&mut g, 1, "Lightning Bolt"); // not that player's
        }
        crew(&mut g, v[0], v[1]);
        attacks_on(&mut g, 3, 0);
        let a = if n == 2 {
            Action::Attack(v[0])
        } else {
            at(v[0], foe)
        };
        declare(&mut g, &[a]);
        on_until(&mut g, |g| {
            if matches!(g.pending, Pending::DeclareBlockers(_)) {
                assert!(!g.legal_actions().contains(&block(v[2], v[0])));
            }
            matches!(g.pending, Pending::ChooseTarget(0))
        });
        assert_eq!(object_targets(&g), [bolt], "{n} seats");
        act(&mut g, Action::Target(obj(bolt)));
        let mut guard = 0;
        while g.pending != Pending::FreeCast(0) {
            guard += 1;
            assert!(guard < 50, "no free cast: {:?}", g.pending);
            act(&mut g, Action::PassPriority);
        }
        let before = g.players[foe].life;
        act(&mut g, Action::Cast(bolt));
        run(&mut g, pick(vec![Target::Player(foe)]));
        quiet(&mut g);
        assert_eq!(g.players[foe].life, before - 3);
        assert_eq!(g.obj(bolt).zone, Zone::Exile);
    }
    // A crewed Vehicle can block it.
    let board = [
        (0, "Deluxe Dragster"),
        (0, BEAR),
        (2, BEAR),
        (2, "Smuggler's Copter"),
    ];
    let (mut g, v) = table(4, &board);
    crew(&mut g, v[0], v[1]);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 2)]);
    on_until(&mut g, |g| g.pending == Pending::Priority(2));
    crew(&mut g, v[3], v[2]);
    assert!(blocks_of(&mut g, 2).contains(&block(v[3], v[0])));
}

#[test]
fn willie_lumpkin_postman() {
    for n in [2, 4] {
        let foe = n / 2;
        for draws in [true, false] {
            let (mut g, v) = table(n, &[(0, "Willie Lumpkin, Postman"), (foe, BEAR)]);
            let theirs = walker(&mut g, 0);
            attacks_on(&mut g, 3, 0);
            let a = if n == 2 {
                Action::Attack(v[0])
            } else {
                at(v[0], foe)
            };
            declare(&mut g, &[a]);
            let hands = |g: &Game| (g.players[0].hand.len(), g.players[foe].hand.len());
            let before = hands(&g);
            on_until(&mut g, |g| {
                if matches!(g.pending, Pending::DeclareBlockers(_)) {
                    assert!(!g.legal_actions().contains(&block(v[1], v[0])));
                }
                g.pending == Pending::Decide(foe)
            });
            assert_eq!(hands(&g), (before.0 + 1, before.1));
            act(&mut g, if draws { Action::Yes } else { Action::No });
            quiet(&mut g);
            assert_eq!(hands(&g), (before.0 + 1, before.1 + usize::from(draws)));
            // Their next turn: not seat 0 nor its planeswalker, if they drew.
            let turn = 3 + foe as u32;
            on_until(&mut g, |g| {
                g.turn > turn
                    || (g.turn == turn && matches!(g.pending, Pending::DeclareAttackers(_)))
                    || (g.turn == turn && g.step == Step::Main2)
            });
            assert_eq!(g.turn, turn);
            let l = match g.pending {
                Pending::DeclareAttackers(_) => g.legal_actions(),
                _ => vec![],
            };
            let hits_zero = l.contains(&Action::Attack(v[1]))
                || l.contains(&at(v[1], 0))
                || l.contains(&Action::AttackPlaneswalker(v[1], theirs));
            assert_eq!(hits_zero, !draws, "{n} seats");
            if n == 4 {
                assert!(l.contains(&at(v[1], 1)) && l.contains(&at(v[1], 3)));
            }
            // The turn after that, they can again.
            let l = attacks_on(&mut g, turn + n as u32, foe);
            assert!(l.contains(&Action::Attack(v[1])) || l.contains(&at(v[1], 0)));
        }
    }
}

#[test]
fn trench_behemoth() {
    for n in [2, 4] {
        let foe = n / 2;
        let (mut g, v) = table(n, &[(0, "Trench Behemoth"), (foe, BEAR), (foe, BIG)]);
        let land = hand(&mut g, 0, "Island");
        act(&mut g, Action::PlayLand(land));
        assert!(!object_targets(&g).contains(&v[0])); // an opponent's creature
        run(&mut g, pick(vec![obj(v[1])]));
        // "Return a land you control": untaps it, with hexproof until end of turn.
        g.objects[v[0].0 as usize].tapped = true;
        let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
        let island = named(&g, 0, "Island")[0];
        act(&mut g, Action::ActivateWith(v[0], 0, island));
        run(&mut g, first);
        assert_eq!(g.obj(island).zone, Zone::Hand);
        assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands - 1);
        assert!(!g.obj(v[0]).tapped && g.keywords(v[0]).has(Keywords::HEXPROOF));
        // Not a requirement for anyone before that; then the Bear attacks, the Dreadmaw needn't.
        let turn = 3 + foe as u32;
        assert!(attacks_on(&mut g, 3, 0).contains(&Action::FinishAttacks));
        let l = attacks_on(&mut g, turn, foe);
        assert!(!g.keywords(v[0]).has(Keywords::HEXPROOF));
        assert!(!l.contains(&Action::FinishAttacks), "{n} seats");
        let a = l.into_iter().find(|a| can(&[*a], v[1])).unwrap();
        act(&mut g, a);
        assert!(g.legal_actions().contains(&Action::FinishAttacks));
        act(&mut g, Action::FinishAttacks);
        // Only that one combat phase.
        assert!(attacks_on(&mut g, turn + n as u32, foe).contains(&Action::FinishAttacks));
    }
}

#[test]
fn call_for_aid() {
    let board = [(2, BEAR), (2, BIG), (1, BEAR), (0, HAWK), (0, "Viscera Seer")];
    let (mut g, v) = table(4, &board);
    g.objects[v[0].0 as usize].tapped = true;
    let theirs = walker(&mut g, 2);
    cast_new(&mut g, "Call for Aid", pick(vec![Target::Player(2)]));
    for x in [v[0], v[1]] {
        assert_eq!(g.obj(x).controller, 0);
        assert!(!g.obj(x).tapped && g.keywords(x).has(Keywords::HASTE));
    }
    assert_eq!(g.obj(v[2]).controller, 1);
    // Viscera Seer can eat the Hawk, not what was borrowed.
    let l = g.legal_actions();
    let eats = |x: ObjId| l.contains(&Action::ActivateWith(v[4], 0, x));
    assert!(eats(v[3]) && !eats(v[0]) && !eats(v[1]));
    // Seat 2 can't be attacked by anything of seat 0's; its planeswalker can.
    let l = attacks_on(&mut g, 3, 0);
    assert_eq!(whom(&l, v[0]), [1, 3]);
    assert!(l.contains(&Action::AttackPlaneswalker(v[0], theirs)));
    declare(&mut g, &[at(v[0], 1)]);
    turn_of(&mut g, 5, 2);
    assert_eq!((g.obj(v[0]).controller, g.obj(v[1]).controller), (2, 2));
    let l = attacks_on(&mut g, 7, 0);
    assert_eq!(whom(&l, v[3]), [1, 2, 3]); // "this turn"

    // Two seats: nobody to attack.
    let (mut g, v) = table(2, &[(1, BEAR)]);
    cast_new(&mut g, "Call for Aid", pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(v[0]).controller, 0);
    on_until(&mut g, |g| {
        if matches!(g.pending, Pending::DeclareAttackers(0)) {
            assert!(!can(&g.legal_actions(), v[0]));
        }
        g.step == Step::Main2
    });
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(v[0]).controller, 1);
}

/// Makes the game's next random numbers `below(n) == want`, in order (as in w3_c_g.rs).
fn force(g: &mut Game, draws: &[(usize, usize)]) {
    let seed = (0..20_000_000u64)
        .find(|&s| {
            let mut r = bolt_core::rng::Rng::new(s);
            draws.iter().all(|&(n, want)| r.below(n) == want)
        })
        .expect("a seed for these draws");
    g.w3cg_seed(seed);
}

#[test]
fn speed_young_avenger() {
    for n in [2, 4] {
        let foe = n / 2;
        let board = [
            (0, "Speed, Young Avenger"),
            (0, BIG),
            (foe, BEAR),
            (foe, "Speed, Young Avenger"),
        ];
        let (mut g, v) = table(n, &board);
        assert!(g.keywords(v[0]).has(Keywords::HASTE) && g.keywords(v[3]).has(Keywords::HASTE));
        // No: nothing more happens. Yes: only a creature with haste can be chosen.
        cast_new(&mut g, "Opt", |g| {
            if matches!(g.decision, Some(Decision::MayPay { .. })) {
                return Action::No;
            }
            assert!(!g.legal_actions().contains(&Action::Target(obj(v[0]))));
            first(g)
        });
        let mut asked = false;
        cast_new(&mut g, "Opt", |g| {
            let l = object_targets(g);
            if l.is_empty() {
                return yes_or_first(g);
            }
            asked = true;
            assert!(l.contains(&v[0]) && l.contains(&v[3]) && !l.contains(&v[1]) && !l.contains(&v[2]));
            Action::Target(obj(v[0]))
        });
        assert!(asked, "{n} seats");
        attacks_on(&mut g, 3, 0);
        let a = if n == 2 {
            Action::Attack(v[0])
        } else {
            at(v[0], foe)
        };
        declare(&mut g, &[a]);
        let l = blocks_of(&mut g, foe);
        assert!(
            l.contains(&block(v[3], v[0])) && !l.contains(&block(v[2], v[0])),
            "{n} seats"
        );
        // "This turn", and a creature spell doesn't trigger it.
        turn_of(&mut g, 3 + n as u32, 0);
        cast_new(&mut g, BEAR, |g| {
            assert!(!matches!(g.decision, Some(Decision::MayPay { .. })));
            first(g)
        });
        attacks_on(&mut g, 3 + n as u32, 0);
        let a = if n == 2 {
            Action::Attack(v[0])
        } else {
            at(v[0], foe)
        };
        declare(&mut g, &[a]);
        assert!(blocks_of(&mut g, foe).contains(&block(v[2], v[0])));
    }
}

#[test]
fn leitmotif_composer() {
    for n in [2, 4] {
        let foe = n / 2;
        let name = "Leitmotif Composer";
        let (mut g, v) = table(n, &[(0, name), (0, BEAR), (foe, BEAR)]);
        let copies = |g: &Game| named(g, 0, name).len();
        cast_new(&mut g, "Lightning Bolt", pick(vec![Target::Player(foe)])); // mana value 1
        assert_eq!(copies(&g), 1);
        activate(&mut g, v[0], 0, vec![]);
        cast_new(&mut g, "Tidings", first); // a sorcery with mana value 5
        assert_eq!(copies(&g), 2);
        cast_new(&mut g, "Serra Angel", first); // 5, but a creature
        assert_eq!(copies(&g), 2);
        // The original attacks: it can't be blocked, the Bear can.
        attacks_on(&mut g, 3, 0);
        let go = |c| if n == 2 { Action::Attack(c) } else { at(c, foe) };
        declare(&mut g, &[go(v[0]), go(v[1])]);
        let l = blocks_of(&mut g, foe);
        assert!(
            l.contains(&block(v[2], v[1])) && !l.contains(&block(v[2], v[0])),
            "{n} seats"
        );
        let before = g.players[0].hand.len();
        on_until(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.players[0].hand.len(), before + 1);
        // Next turn the original and the copy can be blocked again; with the ability a second one,
        // both can't: every creature with that name.
        let copy = named(&g, 0, name).into_iter().find(|&x| x != v[0]).unwrap();
        turn_of(&mut g, 3 + n as u32, 0);
        activate(&mut g, copy, 0, vec![]);
        attacks_on(&mut g, 3 + n as u32, 0);
        declare(&mut g, &[go(v[0]), go(copy), go(v[1])]);
        let l = blocks_of(&mut g, foe);
        assert!(!l.contains(&block(v[2], v[0])) && !l.contains(&block(v[2], copy)));
        assert!(l.contains(&block(v[2], v[1])));
    }
}

#[test]
fn onakke_oathkeeper() {
    let (mut g, v) = table(4, &[(2, "Onakke Oathkeeper"), (0, BEAR), (0, HAWK)]);
    let (theirs, other) = (walker(&mut g, 2), walker(&mut g, 1));
    let untapped = |g: &Game| {
        g.permanents(0)
            .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
            .count()
    };
    let l = attacks_on(&mut g, 3, 0);
    assert!(l.contains(&Action::AttackPlaneswalker(v[1], theirs)));
    let before = untapped(&g);
    act(&mut g, Action::AttackPlaneswalker(v[1], theirs));
    assert_eq!(untapped(&g), before - 1);
    act(&mut g, at(v[2], 2)); // the player is free
    assert_eq!(untapped(&g), before - 1);
    act(&mut g, Action::FinishAttacks);
    // Without mana: not that planeswalker, but the player and another one.
    turn_of(&mut g, 7, 0);
    for x in g.permanents(0).collect::<Vec<_>>() {
        if g.types_of(x).land {
            g.objects[x.0 as usize].tapped = true;
        }
    }
    let l = attacks_on(&mut g, 7, 0);
    assert!(!l.contains(&Action::AttackPlaneswalker(v[1], theirs)));
    assert!(l.contains(&at(v[1], 2)) && l.contains(&Action::AttackPlaneswalker(v[1], other)));

    // From the graveyard, two seats: exiled for the cost, and only your planeswalker cards.
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Onakke Oathkeeper");
    let jace = graveyard(&mut g, 0, "Jace Beleren");
    let bear = graveyard(&mut g, 0, BEAR);
    let not_mine = graveyard(&mut g, 1, "Jace Beleren");
    act(&mut g, Action::Activate(c, 0));
    let l = object_targets(&g);
    assert!(l.contains(&jace) && !l.contains(&bear) && !l.contains(&not_mine));
    run(&mut g, pick(vec![obj(jace)]));
    assert_eq!(
        (g.obj(c).zone, g.obj(jace).zone),
        (Zone::Exile, Zone::Battlefield)
    );
    assert_eq!(g.obj(jace).controller, 0);
}

#[test]
fn champions_of_minas_tirith() {
    for n in [2, 4] {
        let foe = n / 2;
        for pays in [true, false] {
            let (mut g, v) = table(n, &[(foe, BEAR)]);
            let mine = walker(&mut g, 0);
            cast_new(&mut g, "Champions of Minas Tirith", first);
            assert_eq!(g.monarch.map(|m| m.0), Some(0));
            let turn = 3 + foe as u32;
            turn_of(&mut g, turn, foe);
            let lands = |g: &Game| {
                g.permanents(foe)
                    .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
                    .count()
            };
            while g.players[foe].hand.len() > 2 {
                let c = g.players[foe].hand[0];
                g.players[foe].hand.retain(|&x| x != c);
                g.players[foe].library.push(c);
                g.objects[c.0 as usize].zone = Zone::Library;
            }
            let (cards, before) = (g.players[foe].hand.len(), lands(&g));
            advance(&mut g, |g| g.pending == Pending::Decide(foe));
            assert_eq!(g.step, Step::BeginCombat);
            act(&mut g, if pays { Action::Yes } else { Action::No });
            assert_eq!(lands(&g), before - if pays { cards } else { 0 });
            advance(&mut g, |g| {
                matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
            });
            let l = match g.pending {
                Pending::DeclareAttackers(_) => g.legal_actions(),
                _ => vec![],
            };
            assert_eq!(
                l.contains(&Action::Attack(v[0])) || l.contains(&at(v[0], 0)),
                pays,
                "{n} seats"
            );
            // "Attack you": the planeswalker can still be attacked.
            assert!(l.contains(&Action::AttackPlaneswalker(v[0], mine)));
            if n == 4 {
                assert!(l.contains(&at(v[0], 1)) && l.contains(&at(v[0], 3)));
            }
        }
    }
    // Not the monarch: no question.
    let (mut g, v) = table(2, &[(0, "Champions of Minas Tirith"), (1, BEAR)]);
    assert!(g.monarch.is_none());
    assert!(attacks_on(&mut g, 4, 1).contains(&Action::Attack(v[1])));
}

#[test]
fn overencumbered() {
    for n in [2, 4] {
        let foe = n / 2;
        for pays in [true, false] {
            let (mut g, v) = table(n, &[(foe, BEAR), (0, BEAR)]);
            let l = {
                let c = hand(&mut g, 0, "Overencumbered");
                act(&mut g, Action::Cast(c));
                let l = g.legal_actions();
                run(&mut g, pick(vec![Target::Player(foe)]));
                l
            };
            assert!(!l.contains(&Action::Target(Target::Player(0))));
            for t in ["Clue", "Food", "Junk"] {
                assert_eq!(tokens(&g, foe, t).len(), 1, "{t}");
                assert!(tokens(&g, 0, t).is_empty());
            }
            assert!(can(&attacks_on(&mut g, 3, 0), v[1])); // not on its controller's turn
            let turn = 3 + foe as u32;
            turn_of(&mut g, turn, foe);
            let lands = |g: &Game| {
                g.permanents(foe)
                    .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
                    .count()
            };
            let before = lands(&g);
            advance(&mut g, |g| g.pending == Pending::Decide(foe));
            act(&mut g, if pays { Action::Yes } else { Action::No });
            assert_eq!(lands(&g), before - if pays { 3 } else { 0 });
            advance(&mut g, |g| {
                matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
            });
            let l = match g.pending {
                Pending::DeclareAttackers(_) => g.legal_actions(),
                _ => vec![],
            };
            assert_eq!(can(&l, v[0]), pays, "{n} seats");
        }
    }
}

#[test]
fn nils_discipline_enforcer() {
    for n in [2, 4] {
        let foe = n / 2;
        let (mut g, v) = table(n, &[(0, "Nils, Discipline Enforcer"), (foe, BEAR), (foe, HAWK)]);
        let mine = walker(&mut g, 0);
        g.objects[v[1].0 as usize].counters = 1;
        // The end step: one counter on up to one creature of each player.
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
        run(&mut g, |g| {
            let l = g.legal_actions();
            [v[0], v[1]]
                .into_iter()
                .map(|x| Action::Target(obj(x)))
                .find(|a| l.contains(a))
                .unwrap_or_else(|| *l.last().unwrap())
        });
        assert_eq!((g.obj(v[0]).counters, g.obj(v[1]).counters), (1, 2), "{n} seats");
        assert_eq!(g.obj(v[2]).counters, 0);
        let untapped = |g: &Game| {
            g.permanents(foe)
                .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
                .collect::<Vec<_>>()
        };
        let go = |c| if n == 2 { Action::Attack(c) } else { at(c, 0) };
        // {2} for the Bear, nothing for the Hawk.
        let turn = 3 + foe as u32;
        let l = attacks_on(&mut g, turn, foe);
        assert!(l.contains(&go(v[1])) && l.contains(&go(v[2])));
        assert!(l.contains(&Action::AttackPlaneswalker(v[1], mine)));
        let before = untapped(&g).len();
        act(&mut g, go(v[2]));
        assert_eq!(untapped(&g).len(), before);
        act(&mut g, go(v[1]));
        assert_eq!(untapped(&g).len(), before - 2);
        act(&mut g, Action::FinishAttacks);
        // With one land untapped the Bear can't attack seat 0 or its planeswalker.
        let turn = turn + n as u32;
        turn_of(&mut g, turn, foe);
        g.objects[v[1].0 as usize].counters = 2;
        for x in untapped(&g).into_iter().skip(1) {
            g.objects[x.0 as usize].tapped = true;
        }
        let l = attacks_on(&mut g, turn, foe);
        assert!(!l.contains(&go(v[1])) && !l.contains(&Action::AttackPlaneswalker(v[1], mine)));
        assert!(l.contains(&go(v[2])));
        if n == 4 {
            assert!(l.contains(&at(v[1], 1)) && l.contains(&at(v[1], 3)));
        }
    }
}

#[test]
fn goblin_cadets() {
    for n in [2, 4] {
        let foe = n / 2;
        let go = |c, q| if n == 2 { Action::Attack(c) } else { at(c, q) };
        // It blocks a Bear: seat `foe` gets it, and the Bear stays blocked (CR 509.1h).
        let (mut g, v) = table(n, &[(0, BEAR), (0, HAWK), (foe, "Goblin Cadets")]);
        attacks_on(&mut g, 3, 0);
        declare(&mut g, &[go(v[0], foe), go(v[1], foe)]);
        blocks_of(&mut g, foe);
        act(&mut g, block(v[2], v[0]));
        act(&mut g, Action::FinishBlocks);
        run(&mut g, pick(vec![Target::Player(0)]));
        assert_eq!(g.obj(v[2]).controller, 0);
        let c = g.combat.as_ref().unwrap();
        assert!(!c.is_blocking(v[2]) && c.is_blocked(v[0]) && !c.is_blocked(v[1]));
        let before = g.players[foe].life;
        on_until(&mut g, |g| g.step == Step::Main2);
        assert_eq!(
            g.players[foe].life,
            before - 1,
            "{n} seats: only the Hawk's damage"
        );
        assert_eq!(g.obj(v[2]).zone, Zone::Battlefield);
        // It attacks and becomes blocked: it leaves combat unharmed.
        let (mut g, v) = table(n, &[(0, "Goblin Cadets"), (foe, BEAR)]);
        attacks_on(&mut g, 3, 0);
        declare(&mut g, &[go(v[0], foe)]);
        blocks_of(&mut g, foe);
        act(&mut g, block(v[1], v[0]));
        act(&mut g, Action::FinishBlocks);
        run(&mut g, pick(vec![Target::Player(foe)]));
        assert_eq!(g.obj(v[0]).controller, foe);
        on_until(&mut g, |g| g.step == Step::Main2);
        assert_eq!(
            (g.obj(v[0]).zone, g.obj(v[1]).zone),
            (Zone::Battlefield, Zone::Battlefield)
        );
    }
}

#[test]
fn berserkers_frenzy() {
    let name = "Berserker's Frenzy";
    for n in [2, 4] {
        let foe = n / 2;
        let go = |c| if n == 2 { Action::Attack(c) } else { at(c, foe) };
        let board = [(0, BIG), (0, BEAR), (foe, BEAR), (foe, BEAR), (foe, BEAR)];
        // 14 and 3: seat 0 chooses two of the three Bears.
        let (mut g, v) = table(n, &board);
        force(&mut g, &[(20, 2), (20, 13)]);
        let mut left = vec![v[2], v[3]];
        cast_new(&mut g, name, |g| {
            assert!(!g.legal_actions().contains(&Action::Yes));
            left.pop().map_or(Action::No, Action::Pick)
        });
        assert!(left.is_empty());
        attacks_on(&mut g, 3, 0);
        declare(&mut g, &[go(v[0]), go(v[1])]);
        let l = blocks_of(&mut g, foe);
        assert!(!l.contains(&Action::FinishBlocks), "{n} seats");
        act(&mut g, block(v[2], v[0]));
        assert!(!g.legal_actions().contains(&Action::FinishBlocks));
        act(&mut g, block(v[3], v[1]));
        assert!(g.legal_actions().contains(&Action::FinishBlocks)); // not the third
                                                                    // 2 and 15: seat 0 declares seat `foe`'s blocks.
        let (mut g, v) = table(n, &board);
        force(&mut g, &[(20, 14), (20, 1)]);
        cast_new(&mut g, name, first);
        attacks_on(&mut g, 3, 0);
        declare(&mut g, &[go(v[0]), go(v[1])]);
        on_until(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        assert_eq!(g.pending, Pending::DeclareBlockers(0), "{n} seats");
        assert!(g.legal_actions().contains(&block(v[2], v[0])));
        // Only before blockers.
        let (mut g, _) = table(n, &board);
        let c = hand(&mut g, 0, name);
        let castable = |g: &Game| g.legal_actions().contains(&Action::Cast(c));
        assert!(castable(&g));
        on_until(&mut g, |g| {
            g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
        });
        assert!(castable(&g));
        on_until(&mut g, |g| {
            g.step == Step::Main2 && g.pending == Pending::Priority(0)
        });
        assert!(!castable(&g));
        let theirs = 3 + foe as u32;
        on_until(&mut g, |g| g.turn == theirs && g.pending == Pending::Priority(0));
        assert!(castable(&g), "on another player's turn");
    }
}

#[test]
fn nacatl_war_pride() {
    // Seat 2 has three creatures: three copies, each blocked by exactly one of them if able.
    let board = [
        (0, "Nacatl War-Pride"),
        (2, BEAR),
        (2, BEAR),
        (2, BEAR),
        (1, BEAR),
    ];
    let (mut g, v) = table(4, &board);
    attacks_on(&mut g, 3, 0);
    act(&mut g, at(v[0], 2));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, |g| {
        // Each copy: attacking whom. Seat 2.
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Target(Target::Player(2)) | Action::ChoosePlayer(2)))
            .unwrap_or(l[0])
    });
    let all = named(&g, 0, "Nacatl War-Pride");
    assert_eq!(all.len(), 4);
    assert!(all.iter().all(|&x| g.obj(x).tapped));
    assert!(all
        .iter()
        .all(|x| g.combat.as_ref().unwrap().attackers.contains(x)));
    let l = blocks_of(&mut g, 2);
    assert!(!l.contains(&Action::FinishBlocks));
    act(&mut g, block(v[1], all[0]));
    act(&mut g, block(v[2], all[0]));
    act(&mut g, block(v[3], all[1]));
    // Two on one: three requirements could be obeyed, this obeys one.
    assert!(!g.legal_actions().contains(&Action::FinishBlocks));
    act(&mut g, Action::ResetBlocks);
    for k in 0..3 {
        act(&mut g, block(v[1 + k], all[k]));
    }
    assert!(g.legal_actions().contains(&Action::FinishBlocks));
    act(&mut g, Action::FinishBlocks);
    on_until(&mut g, |g| g.turn == 4);
    assert_eq!(named(&g, 0, "Nacatl War-Pride").len(), 1);

    // Two seats, one creature, nothing else.
    let (mut g, v) = table(2, &[(0, "Nacatl War-Pride"), (1, BEAR)]);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[Action::Attack(v[0])]);
    settle(&mut g);
    assert_eq!(named(&g, 0, "Nacatl War-Pride").len(), 2);
    let l = blocks_of(&mut g, 1);
    assert!(l.contains(&block(v[1], v[0])) && !l.contains(&Action::FinishBlocks));
}

#[test]
fn teyo_geometric_tactician() {
    for right in [false, true] {
        let (mut g, v) = table(4, &[(0, BEAR), (1, BEAR), (2, BEAR), (3, BEAR)]);
        let walkers: Vec<ObjId> = (1..4).map(|p| walker(&mut g, p)).collect();
        let teyo = cast_new(&mut g, "Teyo, Geometric Tactician", first);
        let wall = tokens(&g, 0, "Wall")[0];
        assert_eq!((g.power(wall), g.toughness(wall)), (0, 4));
        assert_eq!(g.colors_of(wall), [true, false, false, false, false]);
        assert!(g.keywords(wall).has(Keywords::DEFENDER) && g.keywords(wall).has(Keywords::FLYING));
        act(&mut g, Action::Loyalty(teyo, 1));
        run(&mut g, |_| if right { Action::No } else { Action::Yes });
        assert_eq!(g.obj(teyo).loyalty, 1);
        // Left is the next seat in turn order; everyone's attacks, planeswalkers too.
        for p in 0..4usize {
            let near = if right { (p + 3) % 4 } else { (p + 1) % 4 };
            let l = attacks_on(&mut g, 3 + p as u32, p);
            assert_eq!(whom(&l, v[p]), [near], "seat {p}");
            for (k, &w) in walkers.iter().enumerate() {
                let q = k + 1;
                if q != p {
                    assert_eq!(l.contains(&Action::AttackPlaneswalker(v[p], w)), q == near);
                }
            }
        }
        // Until seat 0's next turn.
        assert_eq!(whom(&attacks_on(&mut g, 7, 0), v[0]).len(), 3);
    }
    // Two seats: +1, then -2, which asks nothing.
    let (mut g, v) = table(2, &[(0, BEAR), (1, BEAR)]);
    let teyo = cast_new(&mut g, "Teyo, Geometric Tactician", first);
    let hands = |g: &Game| (g.players[0].hand.len(), g.players[1].hand.len());
    let before = hands(&g);
    act(&mut g, Action::Loyalty(teyo, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(hands(&g), (before.0 + 1, before.1 + 1));
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Loyalty(teyo, 1));
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    assert!(attacks_on(&mut g, 5, 0).contains(&Action::Attack(v[0])));
}

/// The same random game twice, with the lane's flag off and on.
fn same_with_the_flag_on(mut off: Game, seed: u64) -> (usize, usize) {
    let mut on = off.clone();
    on.w4rs.on = true;
    assert!(!off.w4rs.on);
    let mut rng = bolt_core::rng::Rng::new(seed);
    let (mut attacks, mut blocks) = (0, 0);
    for _ in 0..1200 {
        if off.result.is_some() {
            break;
        }
        let l = off.legal_actions();
        assert_eq!(
            l,
            on.legal_actions(),
            "seed {seed}, turn {}, {:?}",
            off.turn,
            off.pending
        );
        attacks += usize::from(matches!(off.pending, Pending::DeclareAttackers(_)));
        blocks += usize::from(matches!(off.pending, Pending::DeclareBlockers(_)));
        let a = l[rng.below(l.len())];
        assert_eq!(
            act(&mut off, a),
            act(&mut on, a),
            "seed {seed}, turn {}",
            off.turn
        );
    }
    (attacks, blocks)
}

/// Live cards at the hooks (attacks, blocks, sacrifices, combat beginning).
const LIVE: [&[&str]; 4] = [
    &["Gravedigger", WALL, "Juggernaut", FLIER],
    &["Danny Pink", BEAR, BIG, HAWK],
    &[
        "Soltari Foot Soldier",
        "Dauthi Voidwalker",
        BEAR,
        "Silent Arbiter",
    ],
    &["Memnite", "Ghostly Prison", "Jace Beleren", BIG],
];

fn unchanged(n: usize) {
    let (mut attacks, mut blocks) = (0, 0);
    for seed in 0..10u64 {
        let mut g = multi(n);
        for p in 0..n {
            for name in LIVE[(p + seed as usize) % LIVE.len()] {
                let c = put(&mut g, p, name);
                if g.types_of(c).planeswalker {
                    g.objects[c.0 as usize].loyalty = 3;
                } else if g.types_of(c).creature {
                    let hook = put(&mut g, p, "Bonesplitter");
                    g.objects[hook.0 as usize].attached_to = Some((c, g.obj(c).zcc));
                }
            }
        }
        let got = same_with_the_flag_on(g, seed);
        attacks += got.0;
        blocks += got.1;
    }
    assert!(attacks > 50 && blocks > 20, "{attacks} attacks, {blocks} blocks");
}

#[test]
fn live_cards_are_unchanged_with_two_players() {
    unchanged(2);
}

#[test]
fn live_cards_are_unchanged_with_four_players() {
    unchanged(4);
}

#[test]
fn every_lane_w4_c_fight2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_FIGHT2_SCRIPTED {
        supported(name);
    }
    // Parked:
    // The Eternal Wanderer: [needs:token=samurai_2_2_white_double_strike] that token; "return it at the beginning of
    // that player's next end step"; lane p3's "choose a creature for each player"; at most one attacker for it.
    // Master Warcraft: [needs:other] an attack declaration split between two players: its caster chooses which
    // creatures attack, their controller still chooses whom each attacks.
    // Ace's Baseball Bat: [needs:other] "must be blocked by a Dalek if able", in the block solver.
    // Last Night Together: [needs:other] "Only the chosen creatures can attack during that combat phase", with lane
    // phases' additional combat.
}
