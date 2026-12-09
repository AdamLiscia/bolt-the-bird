//! Part 3, Mac lane PA: reconfigure (CR 702.151) and Komainu Battle Armor (Adam's Marisi, NL 132).
//! Engine pieces: bolt-core/src/game/lp_pa.rs. Tested at 2 and 4 seats.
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
            for _ in 0..5 {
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

fn game4() -> Game {
    game_n(4)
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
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

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn decision(g: &Game) -> Decision {
    g.decision
        .clone()
        .unwrap_or_else(|| panic!("no decision: {:?}", g.pending))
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

/// Resolves everything, picking `c` whenever it's offered (else the first answer).
fn run_picking(g: &mut Game, cs: &[ObjId]) {
    let cs = cs.to_vec();
    run(g, |g| {
        let l = g.legal_actions();
        cs.iter()
            .map(|&c| Action::Pick(c))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
}

/// The cards the current search offers.
fn offered(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(c),
            _ => None,
        })
        .collect()
}

/// Casts `c` with `cast` and resolves it up to the first search, returning what it offers.
fn cast_to_search(g: &mut Game, cast: Action) -> Vec<ObjId> {
    act(g, cast);
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::Search { .. })) {
        guard += 1;
        assert!(guard < 100, "no search: {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Decide(_) | Pending::ChooseTarget(_) => first(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    offered(g)
}

fn lib_top(g: &Game, p: usize, k: usize) -> ObjId {
    let lib = &g.players[p].library;
    lib[lib.len() - 1 - k]
}

/// Answers targets with `t` when offered, else `pick_any`-style defaults.
fn targeting(ts: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        ts.iter()
            .copied()
            .find(|a| l.contains(a))
            .or_else(|| l.contains(&Action::Yes).then_some(Action::Yes))
            .unwrap_or(l[0])
    }
}

fn cast_resolve(g: &mut Game, name: &str, ts: Vec<Action>) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    run(g, targeting(ts));
    c
}

/// From player 0's first main phase: declares `attacks` (two players: `Attack`; more, under
/// multi_combat: `AttackPlayer`) and finishes.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &(c, q) in attacks {
        if g.n_players() == 2 {
            act(g, Action::Attack(c));
        } else {
            act(g, Action::AttackPlayer(c, q));
        }
    }
    act(g, Action::FinishAttacks);
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

#[test]
fn every_reconfig_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_RECONFIG_SCRIPTED {
        supported(name);
    }
}

fn lands(g: &mut Game, p: usize, n: usize) {
    for _ in 0..n {
        put(g, p, "Mountain");
    }
}

/// Activates Komainu's reconfigure ability `n` (0: attach to `to`, 1: unattach) and resolves it.
fn reconfigure(g: &mut Game, k: ObjId, n: usize, to: Option<ObjId>) {
    act(g, Action::Activate(k, n));
    let ts = to
        .map(|c| vec![Action::Target(Target::Object(c))])
        .unwrap_or_default();
    run(g, targeting(ts));
}

#[test]
fn reconfigure_attaches_and_stops_being_a_creature_then_unattaches() {
    for n in [2, 4] {
        let mut g = game_n(n);
        lands(&mut g, 0, 8);
        let k = put(&mut g, 0, "Komainu Battle Armor");
        let lions = put(&mut g, 0, "Savannah Lions");
        assert!(g.types_of(k).creature, "unattached: a 2/2 creature");
        let l = g.legal_actions();
        assert!(l.contains(&Action::Activate(k, 0)));
        assert!(
            !l.contains(&Action::Activate(k, 1)),
            "unattach only while attached"
        );
        act(&mut g, Action::Activate(k, 0));
        let l = g.legal_actions();
        assert!(l.contains(&Action::Target(Target::Object(lions))));
        assert!(
            !l.contains(&Action::Target(Target::Object(k))),
            "another creature"
        );
        run(&mut g, targeting(vec![Action::Target(Target::Object(lions))]));
        assert_eq!(g.obj(k).attached_to.map(|a| a.0), Some(lions), "{n} seats");
        assert!(!g.types_of(k).creature, "CR 702.151b");
        assert!(g.types_of(k).artifact);
        assert!(!g.creatures(0).any(|c| c == k));
        assert_eq!((g.power(lions), g.toughness(lions)), (4, 3));
        assert!(g.keywords(lions).has(Keywords::MENACE));
        // Unattach: a creature again.
        assert!(g.legal_actions().contains(&Action::Activate(k, 1)));
        reconfigure(&mut g, k, 1, None);
        assert_eq!(g.obj(k).attached_to, None);
        assert!(g.types_of(k).creature);
        assert_eq!((g.power(lions), g.toughness(lions)), (2, 1));
    }
}

#[test]
fn reconfigure_is_sorcery_speed_and_survives_the_creature_dying() {
    let mut g = game2();
    lands(&mut g, 0, 8);
    let k = put(&mut g, 0, "Komainu Battle Armor");
    let lions = put(&mut g, 0, "Savannah Lions");
    reconfigure(&mut g, k, 0, Some(lions));
    assert!(!g.types_of(k).creature);
    g.move_card(lions, Zone::Graveyard);
    act(&mut g, Action::PassPriority); // SBAs run as priority moves on
    settle(&mut g);
    assert_eq!(g.obj(k).zone, Zone::Battlefield);
    assert_eq!(g.obj(k).attached_to, None, "CR 704.5n: unattached");
    assert!(g.types_of(k).creature, "a creature again");
    // Not at instant speed: an opponent's turn.
    put(&mut g, 0, "Savannah Lions");
    advance(&mut g, |g| g.active == 1 && g.pending == Pending::Priority(0));
    assert!(!g.legal_actions().contains(&Action::Activate(k, 0)));
}

#[test]
fn komainu_goads_the_damaged_players_creatures() {
    for n in [2, 4] {
        // Attached: the equipped creature's damage.
        let mut g = multi(n);
        lands(&mut g, 0, 8);
        let k = put(&mut g, 0, "Komainu Battle Armor");
        let lions = put(&mut g, 0, "Savannah Lions");
        reconfigure(&mut g, k, 0, Some(lions));
        let q = n - 1;
        let theirs = put(&mut g, q, "Llanowar Elves");
        let other = put(&mut g, 1, "Llanowar Elves");
        attack(&mut g, &[(lions, q)]);
        advance(&mut g, |g| g.players[q].life < 40);
        settle(&mut g);
        assert_eq!(g.players[q].life, 36);
        assert!(g.is_goaded(theirs), "{n} seats: that player's creatures");
        if n > 2 {
            assert!(!g.is_goaded(other), "only that player's");
        }
        // Unattached: its own damage.
        let mut g = multi(n);
        let k = put(&mut g, 0, "Komainu Battle Armor");
        let theirs = put(&mut g, q, "Llanowar Elves");
        attack(&mut g, &[(k, q)]);
        advance(&mut g, |g| g.players[q].life < 40);
        settle(&mut g);
        assert_eq!(g.players[q].life, 38);
        assert!(g.is_goaded(theirs));
        assert!(!g.is_goaded(k), "not its controller's");
    }
}
