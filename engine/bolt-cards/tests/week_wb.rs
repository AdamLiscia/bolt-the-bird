//! Cards week 12-20, lane WB. Scripts in src/scripts/week_wb.rs. Helpers copied from
//! tests/wanted_a.rs.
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with the first legal one.
fn attack(g: &mut Game, attacker: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// The top `n` cards of `p`'s library (top first).
fn top_cards(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    g.players[p].library.iter().rev().take(n).copied().collect()
}

// Parked (need bolt-core pieces; see the lane report): every other card of Temur Roar, Magda,
// World Shaper and Jurassic Park on the 12-20 list.
#[test]
fn every_lane_week_wb_card_is_supported() {
    for &name in bolt_cards::scripts::WEEK_WB_SCRIPTED {
        supported(name);
    }
}

#[test]
fn gaze_of_granite_destroys_each_nonland_permanent_with_mana_value_x_or_less() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let seal = put(&mut g, 1, "Seal of Primordium");
    let oko = put(&mut g, 1, "Oko, Thief of Crowns");
    let fiend = put(&mut g, 0, "Mycosynth Fiend");
    let regent = put(&mut g, 1, "Thunderbreak Regent");
    let lands_before = g.permanents(1).filter(|&x| g.types_of(x).land).count();
    let gaze = hand(&mut g, 0, "Gaze of Granite");
    act(&mut g, Action::CastX(gaze, 3));
    settle(&mut g);
    for x in [ring, seal, oko, fiend] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard, "{}", g.def_of(x).name);
    }
    assert_eq!(
        g.obj(regent).zone,
        Zone::Battlefield,
        "mana value 4 survives X = 3"
    );
    assert_eq!(
        g.permanents(1).filter(|&x| g.types_of(x).land).count(),
        lands_before,
        "lands stay"
    );
}

#[test]
fn grinning_ignus_returns_itself_for_ccr_only_as_a_sorcery() {
    let mut g = game2();
    let ignus = put(&mut g, 0, "Grinning Ignus");
    assert!(g.legal_actions().contains(&Action::Activate(ignus, 0)));
    act(&mut g, Action::Activate(ignus, 0));
    settle(&mut g);
    assert_eq!(g.obj(ignus).zone, Zone::Hand, "returned as the cost");
    assert!(g.items.is_empty(), "a mana ability: no stack");
    assert_eq!(g.players[0].pool.len(), 3, "{{C}}{{C}}{{R}}");
    // Not at instant speed: with a spell on the stack it can't be activated.
    let ignus2 = put(&mut g, 0, "Grinning Ignus");
    let bolt = hand(&mut g, 0, "Seal of Primordium");
    act(&mut g, Action::Cast(bolt));
    assert!(!g.items.is_empty());
    assert!(!g.legal_actions().contains(&Action::Activate(ignus2, 0)));
}

/// Kills `victim` with player 0's Murder, answering the dies trigger with `f`.
fn murder(g: &mut Game, victim: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, |g: &Game| f(g));
}

#[test]
fn hammer_of_purphoros_gives_haste_and_sacrifices_the_players_land_for_a_golem() {
    let mut g = game2();
    let hammer = put(&mut g, 0, "Hammer of Purphoros");
    let fresh = g.add_card(0, cid("Mycosynth Fiend"), Zone::Battlefield);
    assert!(
        g.keywords(fresh).has(Keywords::HASTE),
        "creatures you control have haste"
    );
    let theirs = put(&mut g, 1, "Mycosynth Fiend");
    assert!(!g.keywords(theirs).has(Keywords::HASTE));
    let forest = named(&g, 0, "Forest")[0];
    let island = named(&g, 0, "Island")[0];
    let legal = g.legal_actions();
    assert!(
        legal.contains(&Action::ActivateWith(hammer, 0, forest))
            && legal.contains(&Action::ActivateWith(hammer, 0, island))
    );
    act(&mut g, Action::ActivateWith(hammer, 0, island));
    settle(&mut g);
    assert_eq!(g.obj(island).zone, Zone::Graveyard);
    assert!(g.obj(hammer).tapped);
    let golems = tokens(&g, 0, "Golem");
    assert_eq!(golems.len(), 1);
    let ty = g.types_of(golems[0]);
    assert!(ty.creature && ty.artifact && ty.enchantment);
    assert_eq!((g.power(golems[0]), g.toughness(golems[0])), (3, 3));
    assert!(g.keywords(golems[0]).has(Keywords::HASTE));
}

#[test]
fn omnath_makes_a_5_5_on_landfall_and_burns_when_an_elemental_dies() {
    let mut g = game2();
    put(&mut g, 0, "Omnath, Locus of Rage");
    let land = hand(&mut g, 0, "Mountain");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    let elementals = tokens(&g, 0, "Elemental");
    assert_eq!(elementals.len(), 1);
    let e = elementals[0];
    assert_eq!((g.power(e), g.toughness(e)), (5, 5));
    assert_eq!(
        g.def_of(e).colors,
        [false, false, false, true, true],
        "red and green"
    );
    let before = life(&g);
    murder(&mut g, e, pick(vec![Target::Player(1)]));
    assert_eq!(
        life(&g)[1],
        before[1] - 3,
        "another Elemental died: 3 to the chosen target"
    );
}

#[test]
fn omnath_itself_dying_deals_3_to_any_target() {
    let mut g = game2();
    let omnath = put(&mut g, 0, "Omnath, Locus of Rage");
    let fiend = put(&mut g, 1, "Thunderbreak Regent");
    murder(&mut g, omnath, pick(vec![Target::Object(fiend)]));
    assert_eq!(g.obj(fiend).damage, 3);
}

#[test]
fn verix_bladewing_makes_karox_only_when_kicked() {
    let mut g = game2();
    let v = hand(&mut g, 0, "Verix Bladewing");
    cast_with(&mut g, v, first);
    assert!(named(&g, 0, "Karox Bladewing").is_empty(), "not kicked: no Karox");
    let mut g = game2();
    let v = hand(&mut g, 0, "Verix Bladewing");
    act(&mut g, Action::CastKicked(v));
    run(&mut g, first);
    let karox = named(&g, 0, "Karox Bladewing");
    assert_eq!(karox.len(), 1);
    let k = karox[0];
    assert!(g.is_token(k) && g.types_of(k).legendary);
    assert!(g.keywords(k).has(Keywords::FLYING));
    assert_eq!((g.power(k), g.toughness(k)), (4, 4));
    assert_eq!(g.def_of(k).colors, [false, false, false, true, false]);
}
