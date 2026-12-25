//! Cards push 5, lane V: the cards it scripted (src/scripts/w5_v.rs). Helpers from handoff/push4/test_helpers.rs.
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

/// Kills `victim` with player 0's Murder, then resolves the whole stack.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(victim)));
    run(g, f);
}

/// Declares `attackers` at player `q` (or at the only defender), then resolves the triggers.
fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

/// Through combat damage to the second main phase, no blocks, triggers answered with the first choice.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
}

fn mode(m: u8) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let legal = g.legal_actions();
        if legal.contains(&Action::Mode(m)) {
            Action::Mode(m)
        } else {
            first(g)
        }
    }
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

// ---- Batch 1 ----

#[test]
fn platoon_dispenser_draws_with_two_others_and_makes_soldiers() {
    for (others, drawn) in [(1, 0), (2, 1)] {
        let mut g = game2();
        put(&mut g, 0, "Platoon Dispenser");
        for _ in 0..others {
            put(&mut g, 0, "Grizzly Bears");
        }
        let before = lib(&g, 0);
        turn_of(&mut g, 4, 1);
        assert_eq!(before - lib(&g, 0), drawn, "{others} other creatures");
    }
    let mut g = game2();
    let p = put(&mut g, 0, "Platoon Dispenser");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    let soldiers = tokens(&g, 0, "Soldier");
    assert_eq!(soldiers.len(), 1);
    assert!(g.types_of(soldiers[0]).artifact);
    assert_eq!((g.power(soldiers[0]), g.toughness(soldiers[0])), (1, 1));
    assert_eq!(g.def_of(soldiers[0]).colors, [false; 5]);
    // Unearth from the graveyard.
    let mut g = game2();
    let p = graveyard(&mut g, 0, "Platoon Dispenser");
    act(&mut g, Action::Activate(p, 1));
    settle(&mut g);
    assert_eq!(g.obj(p).zone, Zone::Battlefield);
}

#[test]
fn vapor_snag_bounces_and_its_controller_loses_one_at_four_seats() {
    let mut g = game_n(4);
    let b = put(&mut g, 2, "Grizzly Bears");
    let v = hand(&mut g, 0, "Vapor Snag");
    cast_with(&mut g, v, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

#[test]
fn hurricane_hits_fliers_and_each_player() {
    let mut g = game_n(4);
    let flier = put(&mut g, 1, "Healer's Hawk");
    let bear = put(&mut g, 2, "Grizzly Bears");
    let h = hand(&mut g, 0, "Hurricane");
    act(&mut g, Action::CastX(h, 2));
    settle(&mut g);
    assert_eq!(life(&g), vec![38, 38, 38, 38]);
    assert_eq!(g.obj(flier).zone, Zone::Graveyard);
    assert_eq!(g.obj(bear).damage, 0);
}

#[test]
fn pressure_point_taps_and_draws() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let before = lib(&g, 0);
    let p = hand(&mut g, 0, "Pressure Point");
    cast_with(&mut g, p, pick(vec![obj(b)]));
    assert!(g.obj(b).tapped);
    assert_eq!(lib(&g, 0), before - 1);
}

#[test]
fn knights_of_dol_amroth_grow_on_the_second_draw() {
    let mut g = game2();
    let k = put(&mut g, 0, "Knights of Dol Amroth");
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!(g.obj(k).counters, 1);
    assert_eq!(g.power(k), 4);
}

#[test]
fn sunbeam_spellbomb_gains_five_or_draws() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sunbeam Spellbomb");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, 45);
    let mut g = game2();
    let s = put(&mut g, 0, "Sunbeam Spellbomb");
    let before = lib(&g, 0);
    act(&mut g, Action::Activate(s, 1));
    settle(&mut g);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(lib(&g, 0), before - 1);
}

#[test]
fn cosmic_hunger_bites_another_target() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Cosmic Hunger");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(mine)));
    let offered = object_targets(&g);
    assert!(!offered.contains(&mine), "another target");
    assert!(offered.contains(&theirs));
    act(&mut g, Action::Target(obj(theirs)));
    settle(&mut g);
    assert_eq!(g.obj(theirs).damage, 2);
    assert_eq!(g.obj(mine).damage, 0, "one-sided");
}

#[test]
fn go_forth_finds_a_basic_or_pumps() {
    let mut g = game2();
    let gf = hand(&mut g, 0, "Go Forth");
    let (cards, before) = (g.players[0].hand.len(), lib(&g, 0));
    act(&mut g, Action::CastModal(gf, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), cards, "the spell out, a Plains in");
    assert_eq!(lib(&g, 0), before - 1);
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let gf = hand(&mut g, 0, "Go Forth");
    act(&mut g, Action::CastModal(gf, 1));
    run(&mut g, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (4, 4));
}

#[test]
fn howling_moon_pumps_a_wolf_and_wolfs_on_an_opponents_second_spell() {
    let mut g = game_n(4);
    put(&mut g, 0, "Howling Moon");
    let wolf = put(&mut g, 0, "Ambush Wolf");
    let other = put(&mut g, 0, "Ambush Wolf");
    let elf = put(&mut g, 0, "Llanowar Elves");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let offered = object_targets(&g);
    assert!(offered.contains(&wolf) && offered.contains(&other) && !offered.contains(&elf));
    act(&mut g, Action::Target(obj(wolf)));
    settle(&mut g);
    assert_eq!(g.power(wolf), 6);
    // Your own two spells: nothing. Seat 2's two spells on its turn: one Wolf.
    let mut g = game_n(4);
    put(&mut g, 0, "Howling Moon");
    for _ in 0..2 {
        let o = hand(&mut g, 0, "Opt");
        cast_with(&mut g, o, first);
    }
    assert!(tokens(&g, 0, "Wolf").is_empty(), "your own spells");
    turn_of(&mut g, 5, 2);
    for _ in 0..2 {
        let o = hand(&mut g, 2, "Opt");
        cast_with(&mut g, o, first);
    }
    let wolves = tokens(&g, 0, "Wolf");
    assert_eq!(wolves.len(), 1);
    assert_eq!((g.power(wolves[0]), g.toughness(wolves[0])), (2, 2));
    assert_eq!(g.def_of(wolves[0]).colors, [false, false, false, false, true]);
}

#[test]
fn terrarion_enters_tapped_and_cycles_into_two_mana() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Terrarion");
    cast_with(&mut g, t, first);
    assert!(g.obj(t).tapped);
    let mut g = game2();
    let t = put(&mut g, 0, "Terrarion");
    let before = lib(&g, 0);
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
    assert_eq!(lib(&g, 0), before - 1, "the draw");
}

#[test]
fn dune_mover_has_toxic_and_tops_a_basic() {
    let mut g = game2();
    let d = hand(&mut g, 0, "Dune Mover");
    let before = lib(&g, 0);
    cast_with(&mut g, d, yes_or_first);
    assert_eq!(g.obj(d).zone, Zone::Battlefield);
    assert_eq!(g.def_of(d).toxic, 1);
    assert_eq!(lib(&g, 0), before);
}

#[test]
fn daru_warchief_pumps_soldiers_and_discounts_them() {
    let mut g = game_with(2, 0);
    let w = put(&mut g, 0, "Daru Warchief");
    assert_eq!((g.power(w), g.toughness(w)), (2, 3));
    let guard = hand(&mut g, 0, "Maritime Guard");
    put(&mut g, 0, "Island");
    assert!(
        g.legal_actions().contains(&Action::Cast(guard)),
        "{{1}}{{U}} for {{U}}"
    );
    cast_with(&mut g, guard, first);
    assert_eq!((g.power(guard), g.toughness(guard)), (2, 5));
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(bear), 2);
}

#[test]
fn every_lane_w5_v_card_is_supported() {
    for name in bolt_cards::scripts::W5_V_SCRIPTED {
        supported(name);
    }
    // Parks (one line per card: what core is missing):
}
