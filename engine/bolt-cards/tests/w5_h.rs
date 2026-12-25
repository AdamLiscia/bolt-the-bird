//! Cards push 5, lane H. Scripts in src/scripts/w5_h.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Library);
    let lib = &mut g.players[p].library;
    lib.retain(|&x| x != id);
    lib.push(id);
    id
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// Passes until `step` with an empty stack and priority (no attacks or blocks), answering with `f`.
fn drive(g: &mut Game, step: Step, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != step || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers, answering with `f`.
fn attack(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// `attack`, then the rest of combat with no blocks, to the second main phase.
fn combat(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    attack(g, who, &mut f);
    drive(g, Step::Main2, f);
}

fn lands(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    named(g, p, name)
}

// ---- batch 1 ----

#[test]
fn alchemists_retrieval_bounces_yours_or_cleaved_anything() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Alchemist's Retrieval");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&mine) && !t.contains(&theirs), "uncleaved: yours only");
    act(&mut g, Action::Target(obj(mine)));
    settle(&mut g);
    assert_eq!(zone(&g, mine), Zone::Hand);
    let c2 = hand(&mut g, 0, "Alchemist's Retrieval");
    act(&mut g, Action::CastAlternative(c2));
    assert!(object_targets(&g).contains(&theirs), "cleaved: anyone's");
    act(&mut g, Action::Target(obj(theirs)));
    settle(&mut g);
    assert!(g.players[1].hand.contains(&theirs));
}

#[test]
fn tinkers_tote_makes_two_gnomes_and_sacrifices_for_life() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Tinker's Tote");
    cast_with(&mut g, c, first);
    let gnomes = tokens(&g, 0, "Gnome");
    assert_eq!(gnomes.len(), 2);
    let t = g.types_of(gnomes[0]);
    assert!(t.artifact && t.creature);
    assert_eq!((g.power(gnomes[0]), g.toughness(gnomes[0])), (1, 1));
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 43);
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn kami_of_false_hope_prevents_combat_damage() {
    let mut g = game2();
    let kami = put(&mut g, 0, "Kami of False Hope");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(kami, 0));
    settle(&mut g);
    assert_eq!(zone(&g, kami), Zone::Graveyard);
    combat(&mut g, &[(bears, 1)], first);
    assert_eq!(life(&g)[1], 40);
}

#[test]
fn ransack_the_lab_takes_one_of_three() {
    let mut g = game2();
    let t: Vec<ObjId> = (0..3).map(|_| top(&mut g, 0, "Plains")).collect();
    let c = hand(&mut g, 0, "Ransack the Lab");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert!(!g.legal_actions().contains(&Action::No), "one must be taken");
        Action::Pick(t[2])
    });
    let z: Vec<Zone> = t.iter().map(|&x| zone(&g, x)).collect();
    assert_eq!(z, vec![Zone::Graveyard, Zone::Graveyard, Zone::Hand]);
}

#[test]
fn jori_en_draws_on_the_second_spell_only() {
    let mut g = game2();
    put(&mut g, 0, "Jori En, Ruin Diver");
    let o: Vec<ObjId> = (0..3).map(|_| hand(&mut g, 0, "Ornithopter")).collect();
    let n = hand_len(&g, 0);
    cast_with(&mut g, o[0], first);
    assert_eq!(hand_len(&g, 0), n - 1);
    cast_with(&mut g, o[1], first);
    assert_eq!(hand_len(&g, 0), n - 1, "second spell: a card drawn");
    cast_with(&mut g, o[2], first);
    assert_eq!(hand_len(&g, 0), n - 2, "third: none");
}

#[test]
fn slickshot_show_off_pumps_on_noncreature_spells_and_plots() {
    let mut g = game2();
    let s = put(&mut g, 0, "Slickshot Show-Off");
    let o = hand(&mut g, 0, "Ornithopter");
    cast_with(&mut g, o, first);
    assert_eq!(g.power(s), 1, "a creature spell");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    assert_eq!(g.power(s), 3);
    let p = hand(&mut g, 0, "Slickshot Show-Off");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(zone(&g, p), Zone::Exile, "plotted");
    assert!(!g.legal_actions().contains(&Action::Cast(p)), "not this turn");
    turn_of(&mut g, 5, 0);
    assert!(g.legal_actions().contains(&Action::Cast(p)));
}

#[test]
fn candelabra_of_tawnos_untaps_x_lands() {
    let mut g = game2();
    let c = put(&mut g, 0, "Candelabra of Tawnos");
    let forests = lands(&g, 0, "Forest");
    for &f in &forests {
        g.objects[f.0 as usize].tapped = true;
    }
    for p in ["Plains", "Island", "Swamp", "Mountain"] {
        for x in lands(&g, 0, p) {
            g.objects[x.0 as usize].tapped = true;
        }
    }
    // Two untapped lands left to pay X = 2.
    g.objects[forests[0].0 as usize].tapped = false;
    g.objects[forests[1].0 as usize].tapped = false;
    let x = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::ActivateX { id, x: 2, .. } if *id == c))
        .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
    act(&mut g, x);
    let want = vec![obj(forests[2]), obj(forests[3])];
    run(&mut g, pick(want));
    assert!(g.obj(c).tapped);
    assert!(!g.obj(forests[2]).tapped && !g.obj(forests[3]).tapped);
    assert!(g.obj(forests[4]).tapped);
}

#[test]
fn dromars_cavern_returns_a_land_and_taps_for_three_colors() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Dromar's Cavern");
    let plains = lands(&g, 0, "Plains").len();
    act(&mut g, Action::PlayLand(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(x) | Action::Target(Target::Object(x)) if g.def_of(*x).name == "Plains"))
            .or_else(|| l.iter().copied().find(|a| *a == Action::Yes))
            .unwrap_or(l[0])
    });
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(lands(&g, 0, "Plains").len(), plains - 1);
    let m = g.def_of(c).mana.expect("mana");
    assert_eq!(
        m,
        bolt_core::ManaSource::of(&[
            bolt_core::Color::White,
            bolt_core::Color::Blue,
            bolt_core::Color::Black
        ])
    );
}

#[test]
fn every_lane_w5_h_card_is_supported() {
    // Parked:
    for name in bolt_cards::scripts::W5_H_SCRIPTED {
        supported(name);
    }
}
