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
}
