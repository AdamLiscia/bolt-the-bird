//! Push 4 core, lane gaps5: Path of the Pyromancer and Path of the Schemer.
//! Scripts in src/scripts/w4_c_gaps5.rs, engine in bolt-core/src/game/w4c_gaps5.rs. Helpers copied from
//! w4_c_permit.rs.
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
    Action, CommanderOptions, Decision, Game, Keywords, LpPbWhy, ObjId, Pending, Step, Target, Zone,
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

fn settle(g: &mut Game) {
    run(g, first);
}

/// Seat 0's basic lands untap, so that each spell a test casts can be paid for.
fn untap_basics(g: &mut Game) {
    let mine: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).basic).collect();
    for x in mine {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// Seat 0 casts `spell` at `t` and everything resolves.
fn zap(g: &mut Game, spell: &str, t: ObjId) {
    untap_basics(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(t)));
    settle(g);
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

/// Passes until something is asked, a window opens or the stack is empty.
fn until_asked(g: &mut Game) {
    while matches!(g.pending, Pending::Priority(_)) && !(g.items.is_empty() && g.triggered.is_empty()) {
        act(g, Action::PassPriority);
    }
}

fn picks(g: &Game) -> Vec<ObjId> {
    let pick = |a| match a {
        Action::Pick(x) => Some(x),
        _ => None,
    };
    g.legal_actions().into_iter().filter_map(pick).collect()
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

#[test]
fn every_lane_w4_c_gaps5_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_GAPS5_SCRIPTED {
        supported(name);
    }
}

#[test]
fn path_of_the_pyromancer_pays_back_red_mana_and_draws_one_more() {
    for n in [2, 4] {
        for k in [0, 3] {
            let mut g = multi(n);
            let others: Vec<ObjId> = (1..n).map(|q| hand(&mut g, q, "Lightning Bolt")).collect();
            let cards: Vec<ObjId> = (0..k).map(|_| hand(&mut g, 0, "Grizzly Bears")).collect();
            for _ in 0..k + 1 {
                library(&mut g, 0, "Forest");
            }
            let path = hand(&mut g, 0, "Path of the Pyromancer");
            act(&mut g, Action::Cast(path));
            settle(&mut g);
            assert!(cards.iter().all(|&c| zone(&g, c) == Zone::Graveyard));
            assert_eq!(g.players[0].pool.iter().filter(|m| m.colors[3]).count(), k);
            assert_eq!(hand_len(&g, 0), k + 1, "with no cards, still one");
            for (q, &c) in (1..n).zip(&others) {
                assert_eq!(g.players[q].hand, [c], "only yours");
            }
        }
    }
}

#[test]
fn path_of_the_schemer_takes_a_creature_card_from_any_graveyard_as_an_artifact() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, 0, "Reckless Fireweaver");
        let mine = graveyard(&mut g, 0, "Grizzly Bears");
        graveyard(&mut g, 0, "Lightning Bolt");
        // Milled by the spell itself.
        let angel = library(&mut g, q, "Serra Angel");
        let libraries: Vec<usize> = g.players.iter().map(|p| p.library.len()).collect();
        let before = life(&g);
        let path = hand(&mut g, 0, "Path of the Schemer");
        act(&mut g, Action::Cast(path));
        until_asked(&mut g);
        assert_eq!(g.pending, Pending::Decide(0));
        for p in 0..n {
            assert_eq!(g.players[p].library.len(), libraries[p] - 2, "each player");
        }
        assert!(picks(&g).contains(&mine) && picks(&g).contains(&angel));
        let not_a_creature = |c: &ObjId| !g.types_of(*c).creature;
        assert!(!picks(&g).iter().any(not_a_creature));
        assert!(!g.legal_actions().contains(&Action::No), "you put one");
        act(&mut g, Action::Pick(angel));
        settle(&mut g);
        assert_eq!((zone(&g, angel), g.obj(angel).controller), (Zone::Battlefield, 0));
        let t = g.types_of(angel);
        assert!(t.artifact && t.creature);
        // An artifact as it entered: Reckless Fireweaver saw it.
        let want: Vec<i32> = (0..n).map(|p| before[p] - (p > 0) as i32).collect();
        assert_eq!(life(&g), want);
        assert!(!g.types_of(mine).artifact);
        // For good, and only this object: returned from a graveyard again, it's a creature alone.
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(g.types_of(angel).artifact);
        for name in ["Murder", "Reanimate"] {
            zap(&mut g, name, angel);
        }
        assert_eq!(zone(&g, angel), Zone::Battlefield);
        assert!(!g.types_of(angel).artifact && g.types_of(angel).creature);
    }
}

#[test]
fn path_of_the_schemer_without_a_creature_card_changes_nothing_later() {
    let mut g = multi(4);
    for p in 0..4 {
        library(&mut g, p, "Forest");
        library(&mut g, p, "Forest");
    }
    let path = hand(&mut g, 0, "Path of the Schemer");
    act(&mut g, Action::Cast(path));
    until_asked(&mut g);
    assert!(matches!(g.pending, Pending::Priority(_)) && g.items.is_empty());
    // The next card picked the same way, by Extract from Darkness, is no artifact.
    let bears = graveyard(&mut g, 2, "Grizzly Bears");
    untap_basics(&mut g);
    let extract = hand(&mut g, 0, "Extract from Darkness");
    act(&mut g, Action::Cast(extract));
    until_asked(&mut g);
    act(&mut g, Action::Pick(bears));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert!(!g.types_of(bears).artifact);
}

/// The caster leaves the game while choosing (CR 800.4a): what another player's Extract from Darkness puts
/// onto the battlefield later is no artifact.
#[test]
fn path_of_the_schemer_ends_with_a_caster_who_leaves() {
    let mut g = multi(4);
    let elves = graveyard(&mut g, 1, "Llanowar Elves");
    let bears = graveyard(&mut g, 2, "Grizzly Bears");
    let path = hand(&mut g, 0, "Path of the Schemer");
    act(&mut g, Action::Cast(path));
    until_asked(&mut g);
    assert_eq!(g.pending, Pending::Decide(0));
    g.concede(0);
    turn_of(&mut g, 4, 1);
    assert_eq!(
        (zone(&g, elves), zone(&g, bears)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    let extract = hand(&mut g, 1, "Extract from Darkness");
    act(&mut g, Action::Cast(extract));
    until_asked(&mut g);
    assert_eq!(g.pending, Pending::Decide(1));
    act(&mut g, Action::Pick(bears));
    settle(&mut g);
    assert_eq!((zone(&g, bears), g.obj(bears).controller), (Zone::Battlefield, 1));
    assert!(!g.types_of(bears).artifact);
}

/// A card that can't enter stays a card in the graveyard: returned by another spell once it can, it's no
/// artifact.
#[test]
fn path_of_the_schemer_leaves_a_card_that_could_not_enter_as_it_was() {
    for (n, q) in [(2, 1), (4, 2)] {
        for lock in ["Grafdigger's Cage", "Soulless Jailer"] {
            let mut g = multi(n);
            let lock = put(&mut g, q, lock);
            let bears = graveyard(&mut g, 0, "Grizzly Bears");
            let path = hand(&mut g, 0, "Path of the Schemer");
            act(&mut g, Action::Cast(path));
            until_asked(&mut g);
            act(&mut g, Action::Pick(bears));
            settle(&mut g);
            assert_eq!(zone(&g, bears), Zone::Graveyard);
            zap(&mut g, "Disenchant", lock);
            assert_eq!(zone(&g, lock), Zone::Graveyard);
            zap(&mut g, "Reanimate", bears);
            assert_eq!(zone(&g, bears), Zone::Battlefield);
            assert!(!g.types_of(bears).artifact && g.types_of(bears).creature);
        }
    }
}
