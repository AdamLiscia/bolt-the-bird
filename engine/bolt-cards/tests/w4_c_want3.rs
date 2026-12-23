//! Push 4 core, lane want3: new cards (bolt-core/src/game/w4c_want3.rs): nontoken creatures exiled
//! instead of dying and brought back, red mana that stays, amass by a creature's controller, a leave
//! trigger that asks for {X}, indestructible counters on each other creature.
//! Helpers copied from w4_c_bugs43.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Ability, Effect, EmblemKind, When, Who};
use bolt_core::game::MAX_SEATS;
use bolt_core::game::{Chosen, StackItem, StackKind};
use bolt_core::{
    Action, Color, CommanderOptions, Decision, Game, Keywords, ManaSource, ObjId, Pending, Step, Target, Zone,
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
/// turn 3, every player with twelve of each basic land: enough for every spell a test casts in one
/// turn, however the generic mana is paid. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 12)
}

/// `game_n` with `k` of each basic land per player.
fn game_with(n: usize, k: usize) -> Game {
    game_seeded(n, k, 7)
}

fn game_seeded(n: usize, k: usize, seed: u64) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, seed, 0);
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

// ---- this lane's helpers ----

/// Answers with the first of `want` that's legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn aim(x: ObjId) -> Action {
    Action::Target(obj(x))
}

fn seat(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// Seat 0 casts `name` from hand (targets and choices from `want`), and everything resolves.
fn cast(g: &mut Game, name: &str, want: Vec<Action>) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, prefer(want));
    c
}

/// Seat 0 kills `c` with Murder; the triggers' choices come from `want`.
fn murder(g: &mut Game, c: ObjId, want: Vec<Action>) {
    let mut w = vec![aim(c)];
    w.extend(want);
    cast(g, "Murder", w);
}

/// Every creature dies at once.
fn wrath(g: &mut Game, want: Vec<Action>) {
    cast(g, "Day of Judgment", want);
}

/// A creature token of the pool's named `name`.
fn put_token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.name == name && d.types.creature)
        .unwrap_or_else(|| panic!("no {name} token"));
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn attach(g: &mut Game, a: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[a.0 as usize].attached_to = Some((to, zcc));
}

/// Goes to the declare attackers step and attacks with `who` (seat 1, or the last seat).
fn attack(g: &mut Game, who: &[ObjId], f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, 2)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn grave_len(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

/// Answers `want` in order, one each, and declines (or takes the first legal action) after that.
fn in_order(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut want = want.into_iter();
    move |g: &Game| match want.next() {
        Some(a) => {
            assert!(g.legal_actions().contains(&a), "{a:?} of {:?}", g.legal_actions());
            a
        }
        None => no_or_first(g),
    }
}

fn hurt(g: &mut Game, x: ObjId, counters: i32) {
    g.objects[x.0 as usize].counters = counters;
}

// ---- this lane's tests ----

const CRYSTAL: &str = "The Darkness Crystal";
const ELECTRO: &str = "Electro, Assaulting Battery";
const KNIGHTS: &str = "Summon: Knights of Round";
const AZOG: &str = "Azog, Moria's Ruin";

/// The last opponent: seat 1 of 2, seat 2 of 4.
fn far(g: &Game) -> usize {
    g.n_players() / 2
}

fn tapped(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.obj(x).tapped).count()
}

/// The colors of `p`'s unspent mana, sorted (WUBRG, `C` for colorless).
fn mana(g: &Game, p: usize) -> Vec<String> {
    let mut v: Vec<String> = g.players[p]
        .pool
        .iter()
        .map(|m| {
            let mut s: String = "WUBRG"
                .chars()
                .zip(m.colors)
                .filter(|c| c.1)
                .map(|c| c.0)
                .collect();
            if m.colorless {
                s.push('C');
            }
            s
        })
        .collect();
    v.sort();
    v
}

fn add_mana(g: &mut Game, p: usize, colors: &[Color]) {
    g.players[p].pool.push(ManaSource::of(colors));
}

/// Passes until the next step.
fn next_step(g: &mut Game) {
    let was = (g.turn, g.step);
    advance(g, |g| (g.turn, g.step) != was);
}

/// Seat 0 kills `c`, and everyone passes until `p` is asked whose exile it was.
fn kill_until_asked(g: &mut Game, c: ObjId, p: usize) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, aim(c));
    run_until(g, first, |g| g.pending == Pending::Decide(p));
}

/// Answers with `f` (passing priority) until `done`.
fn run_until(g: &mut Game, mut f: impl FnMut(&Game) -> Action, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn crystal_back(g: &mut Game, crystal: ObjId, card: ObjId) {
    act(g, Action::Activate(crystal, 0));
    run(g, prefer(vec![aim(card)]));
}

#[test]
fn all_four_are_supported() {
    for c in [CRYSTAL, ELECTRO, KNIGHTS, AZOG] {
        supported(c);
    }
}

// ---- The Darkness Crystal ----

#[test]
fn black_spells_cost_one_less() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, CRYSTAL);
        let q = far(&g);
        let (a, b) = (put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Grizzly Bears"));
        murder(&mut g, a, vec![]);
        assert_eq!(tapped(&g, 0), 2, "{n} seats: Murder for {{B}}{{B}}");
        cast(&mut g, "Swords to Plowshares", vec![aim(b)]);
        assert_eq!(tapped(&g, 0), 3, "{n} seats: a white spell costs what it says");
    }
}

#[test]
fn an_opponents_nontoken_creature_is_exiled_and_two_life_gained() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, CRYSTAL);
        let q = far(&g);
        let theirs = put(&mut g, q, "Grizzly Bears");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let token = put_token(&mut g, q, "Zombie");
        let before = life(&g);
        wrath(&mut g, vec![]);
        assert_eq!(zone(&g, theirs), Zone::Exile, "{n} seats");
        assert_eq!(zone(&g, mine), Zone::Graveyard, "{n} seats: not an opponent's");
        assert_ne!(zone(&g, token), Zone::Battlefield, "{n} seats");
        assert_eq!(life(&g)[0], before[0] + 2, "{n} seats: once, not for the token");
        assert_eq!(life(&g)[1..], before[1..], "{n} seats");
    }
}

#[test]
fn it_puts_back_only_what_it_exiled() {
    for n in [2, 4] {
        let mut g = multi(n);
        let crystal = put(&mut g, 0, CRYSTAL);
        let q = far(&g);
        let dead = put(&mut g, q, "Serra Angel");
        let other = put(&mut g, q, "Grizzly Bears");
        cast(&mut g, "Swords to Plowshares", vec![aim(other)]);
        assert!(
            !g.legal_actions().contains(&Action::Activate(crystal, 0)),
            "{n} seats"
        );
        murder(&mut g, dead, vec![]);
        assert_eq!(zone(&g, dead), Zone::Exile);
        act(&mut g, Action::Activate(crystal, 0));
        assert_eq!(
            object_targets(&g),
            vec![dead],
            "{n} seats: Swords exiled the other"
        );
        run(&mut g, prefer(vec![aim(dead)]));
        assert_eq!(zone(&g, dead), Zone::Battlefield, "{n} seats");
        let o = g.obj(dead);
        assert_eq!(
            (o.controller, o.owner, o.tapped, o.counters),
            (0, q, true, 2),
            "{n} seats"
        );
        assert_eq!((g.power(dead), g.toughness(dead)), (6, 6));
    }
}

#[test]
fn the_ability_still_works_after_the_crystal_has_left() {
    for n in [2, 4] {
        let mut g = multi(n);
        let crystal = put(&mut g, 0, CRYSTAL);
        let q = far(&g);
        let dead = put(&mut g, q, "Serra Angel");
        murder(&mut g, dead, vec![]);
        act(&mut g, Action::Activate(crystal, 0));
        act(&mut g, aim(dead));
        let d = hand(&mut g, 0, "Disenchant");
        act(&mut g, Action::Cast(d));
        run(&mut g, prefer(vec![aim(crystal)]));
        assert_eq!(zone(&g, crystal), Zone::Graveyard);
        assert_eq!(zone(&g, dead), Zone::Battlefield, "{n} seats");
        assert_eq!(g.obj(dead).counters, 2);
    }
}

#[test]
fn a_new_crystal_knows_nothing_of_the_old_ones_cards() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, CRYSTAL);
        let q = far(&g);
        let dead = put(&mut g, q, "Serra Angel");
        murder(&mut g, dead, vec![]);
        let second = put(&mut g, 0, CRYSTAL);
        assert!(
            !g.legal_actions().contains(&Action::Activate(second, 0)),
            "{n} seats"
        );
    }
}

#[test]
fn hardened_scales_adds_to_the_two_counters() {
    for n in [2, 4] {
        let mut g = multi(n);
        let crystal = put(&mut g, 0, CRYSTAL);
        put(&mut g, 0, "Hardened Scales");
        let q = far(&g);
        let dead = put(&mut g, q, "Grizzly Bears");
        murder(&mut g, dead, vec![]);
        crystal_back(&mut g, crystal, dead);
        assert_eq!(g.obj(dead).counters, 3, "{n} seats");
    }
}

#[test]
fn a_crystal_that_goes_with_the_creatures_still_exiles_them() {
    for n in [2, 4] {
        let mut g = multi(n);
        let crystal = put(&mut g, 0, CRYSTAL);
        let q = far(&g);
        let theirs = put(&mut g, q, "Grizzly Bears");
        let before = life(&g)[0];
        cast(&mut g, "Akroma's Vengeance", vec![]);
        assert_eq!(zone(&g, crystal), Zone::Graveyard);
        assert_eq!(
            zone(&g, theirs),
            Zone::Exile,
            "{n} seats: they leave at the same time"
        );
        assert_eq!(life(&g)[0], before + 2, "{n} seats");
        let late = put(&mut g, q, "Grizzly Bears");
        murder(&mut g, late, vec![]);
        assert_eq!(zone(&g, late), Zone::Graveyard, "{n} seats: it's gone now");
    }
}

#[test]
fn the_dying_creatures_controller_says_which_crystal() {
    for (n, first_one) in [(2, true), (2, false), (4, true), (4, false)] {
        let mut g = multi(n);
        // Two seats: both are seat 0's; four: seat 0's and seat 1's.
        let other_seat = if n == 4 { 1 } else { 0 };
        let a = put(&mut g, 0, CRYSTAL);
        let b = put(&mut g, other_seat, CRYSTAL);
        if n == 2 {
            // One of them would go for the legend rule: keep both.
            for x in [a, b] {
                g.objects[x.0 as usize].not_legendary = true;
            }
        }
        let q = far(&g);
        let dead = put(&mut g, q, "Serra Angel");
        let before = life(&g);
        kill_until_asked(&mut g, dead, q);
        let l = g.legal_actions();
        assert_eq!(l, vec![Action::Pick(a), Action::Pick(b)], "{n} seats");
        let (mine, seat_of) = if first_one { (a, 0) } else { (b, other_seat) };
        act(&mut g, Action::Pick(mine));
        settle(&mut g);
        for p in 0..n {
            assert_eq!(
                life(&g)[p],
                before[p] + if p == seat_of { 2 } else { 0 },
                "{n} seats, seat {p}"
            );
        }
        pass_to_main(&mut g);
        let l = g.legal_actions();
        assert_eq!(l.contains(&Action::Activate(a, 0)), first_one, "{n} seats");
        if n == 2 {
            assert_eq!(l.contains(&Action::Activate(b, 0)), !first_one);
        }
    }
}

/// Seat 0 has priority with an empty stack.
fn pass_to_main(g: &mut Game) {
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(g.items.is_empty());
}

#[test]
fn another_effects_exile_may_be_chosen_instead() {
    for n in [2, 4] {
        for crystals in [true, false] {
            let mut g = multi(n);
            let crystal = put(&mut g, 0, CRYSTAL);
            put(&mut g, 0, "Rest in Peace");
            let q = far(&g);
            let dead = put(&mut g, q, "Serra Angel");
            let before = life(&g)[0];
            kill_until_asked(&mut g, dead, q);
            assert_eq!(
                g.legal_actions(),
                vec![Action::Pick(crystal), Action::No],
                "{n} seats"
            );
            act(
                &mut g,
                if crystals {
                    Action::Pick(crystal)
                } else {
                    Action::No
                },
            );
            settle(&mut g);
            assert_eq!(zone(&g, dead), Zone::Exile);
            assert_eq!(life(&g)[0], before + if crystals { 2 } else { 0 }, "{n} seats");
            assert_eq!(
                g.legal_actions().contains(&Action::Activate(crystal, 0)),
                crystals
            );
        }
    }
}

#[test]
fn gisa_or_the_crystal_has_the_card_not_both() {
    for n in [2, 4] {
        for crystals in [true, false] {
            let mut g = multi(n);
            let crystal = put(&mut g, 0, CRYSTAL);
            let gisa = put(&mut g, 0, "Gisa, Glorious Resurrector");
            let q = far(&g);
            let dead = put(&mut g, q, "Serra Angel");
            kill_until_asked(&mut g, dead, q);
            act(
                &mut g,
                if crystals {
                    Action::Pick(crystal)
                } else {
                    Action::No
                },
            );
            settle(&mut g);
            let links: Vec<ObjId> = g
                .exiled_with
                .iter()
                .filter(|e| e.2 == dead)
                .map(|e| e.0)
                .collect();
            assert_eq!(links, vec![if crystals { crystal } else { gisa }], "{n} seats");
        }
    }
}

#[test]
fn a_colossus_is_exiled_or_shuffled_as_its_controller_says() {
    for n in [2, 4] {
        for crystals in [true, false] {
            let mut g = multi(n);
            let crystal = put(&mut g, 0, CRYSTAL);
            let q = far(&g);
            let c = put(&mut g, q, "Darksteel Colossus");
            let before = life(&g)[0];
            hurt(&mut g, c, -11);
            act(&mut g, Action::PassPriority);
            run_until(&mut g, first, |g| g.pending == Pending::Decide(q));
            act(
                &mut g,
                if crystals {
                    Action::Pick(crystal)
                } else {
                    Action::No
                },
            );
            assert_eq!(
                zone(&g, c),
                if crystals { Zone::Exile } else { Zone::Library },
                "{n} seats"
            );
            assert_eq!(life(&g)[0], before + if crystals { 2 } else { 0 }, "{n} seats");
        }
    }
}

// ---- Electro ----

#[test]
fn red_mana_stays_and_only_red() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, ELECTRO);
        let q = far(&g);
        add_mana(&mut g, 0, &[Color::Red]);
        add_mana(&mut g, 0, &[Color::Green]);
        add_mana(&mut g, q, &[Color::Red]);
        next_step(&mut g);
        assert_eq!(mana(&g, 0), ["R"], "{n} seats");
        assert!(mana(&g, q).is_empty(), "{n} seats: only his controller's");
        // Into the next turn, and the ones after it.
        let next = g.turn + 1;
        advance(&mut g, |g| g.turn == next && g.step == Step::Main1);
        assert_eq!(mana(&g, 0), ["R"], "{n} seats");
    }
}

#[test]
fn mana_that_could_be_red_stays_as_red() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, ELECTRO);
        add_mana(&mut g, 0, &Color::ALL);
        add_mana(&mut g, 0, &[Color::White, Color::Blue]);
        next_step(&mut g);
        assert_eq!(mana(&g, 0), ["R"], "{n} seats");
    }
}

#[test]
fn red_mana_with_other_keepers() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, ELECTRO);
        put(&mut g, 0, "Omnath, Locus of Mana");
        for c in [Color::Red, Color::Green, Color::Blue] {
            add_mana(&mut g, 0, &[c]);
        }
        next_step(&mut g);
        assert_eq!(mana(&g, 0), ["G", "R"], "{n} seats");
        put(&mut g, 0, "Horizon Stone");
        add_mana(&mut g, 0, &[Color::Blue]);
        next_step(&mut g);
        assert_eq!(
            mana(&g, 0),
            ["C", "G", "R"],
            "{n} seats: the rest becomes colorless"
        );
    }
}

#[test]
fn red_mana_empties_once_he_has_left() {
    for n in [2, 4] {
        let mut g = multi(n);
        let e = put(&mut g, 0, ELECTRO);
        add_mana(&mut g, 0, &[Color::Red]);
        next_step(&mut g);
        g.players[0].pool.clear();
        murder(&mut g, e, vec![Action::No]);
        add_mana(&mut g, 0, &[Color::Red]);
        next_step(&mut g);
        assert!(mana(&g, 0).is_empty(), "{n} seats");
    }
}

#[test]
fn casting_an_instant_adds_red_through_the_stack() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, ELECTRO);
        let q = far(&g);
        let c = hand(&mut g, 0, "Shock");
        act(&mut g, Action::Cast(c));
        run_until(&mut g, prefer(vec![seat(q)]), |g| {
            g.pending == Pending::Priority(0)
        });
        assert_eq!(g.items.len(), 2, "{n} seats: his trigger over the spell");
        assert!(mana(&g, 0).is_empty());
        settle(&mut g);
        assert_eq!(mana(&g, 0), ["R"], "{n} seats");
        cast(&mut g, "Grizzly Bears", vec![]);
        assert!(
            mana(&g, 0).is_empty(),
            "{n} seats: spent on the creature, and no more made"
        );
    }
}

#[test]
fn he_leaves_x_is_paid_and_a_new_trigger_deals_it() {
    for n in [2, 4] {
        let mut g = multi(n);
        let e = put(&mut g, 0, ELECTRO);
        let q = far(&g);
        let u = hand(&mut g, 0, "Unsummon");
        act(&mut g, Action::Cast(u));
        run_until(&mut g, prefer(vec![aim(e)]), |g| g.pending == Pending::Decide(0));
        assert_eq!(zone(&g, e), Zone::Hand);
        let l = g.legal_actions();
        assert!(l.contains(&Action::No) && l.contains(&Action::Amount(0)) && l.contains(&Action::Amount(5)));
        let (was, before) = (tapped(&g, 0), life(&g));
        act(&mut g, Action::Amount(5));
        // "When you do": a trigger of its own, with its target chosen now (CR 603.12).
        run_until(&mut g, prefer(vec![seat(q)]), |g| {
            g.pending == Pending::Priority(0)
        });
        assert_eq!(g.items.len(), 1, "{n} seats");
        // The {R} his other trigger made is in the pool still, or was spent here.
        assert!(tapped(&g, 0) + 1 >= was + 5, "{n} seats");
        assert_eq!(life(&g), before);
        settle(&mut g);
        for p in 0..n {
            assert_eq!(
                life(&g)[p],
                before[p] - if p == q { 5 } else { 0 },
                "{n} seats, seat {p}"
            );
        }
    }
}

#[test]
fn x_is_not_paid_and_nothing_happens() {
    for n in [2, 4] {
        let mut g = multi(n);
        let e = put(&mut g, 0, ELECTRO);
        let before = life(&g);
        murder(&mut g, e, vec![Action::No]);
        assert_eq!(life(&g), before, "{n} seats");
        assert_eq!(zone(&g, e), Zone::Graveyard);
    }
}

#[test]
fn a_copy_of_him_deals_its_damage_too() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let e = put(&mut g, q, ELECTRO);
        let copy = hand(&mut g, 0, "Phyrexian Metamorph");
        cast_with(&mut g, copy, prefer(vec![Action::Yes, Action::Pick(e)]));
        assert_eq!(g.def_of(copy).name, ELECTRO);
        let before = life(&g);
        murder(&mut g, copy, vec![Action::Amount(4), seat(q)]);
        assert_eq!(zone(&g, copy), Zone::Graveyard);
        assert_eq!(life(&g)[q], before[q] - 4, "{n} seats");
    }
}

// ---- Summon: Knights of Round ----

#[test]
fn four_chapters_of_knights_and_then_the_end() {
    for n in [2, 4] {
        let mut g = multi(n);
        cast(&mut g, KNIGHTS, vec![]);
        let saga = named(&g, 0, KNIGHTS)[0];
        assert!(g.keywords(saga).has(Keywords::INDESTRUCTIBLE), "{n} seats");
        assert_eq!(tokens(&g, 0, "Knight").len(), 3, "{n} seats");
        for k in 1..4 {
            turn_of(&mut g, 3 + (n * k) as u32, 0);
            settle(&mut g);
            assert_eq!(
                tokens(&g, 0, "Knight").len(),
                3 * (k + 1),
                "{n} seats, chapter {}",
                k + 1
            );
        }
        let q = far(&g);
        let theirs = put(&mut g, q, "Grizzly Bears");
        let mine = put(&mut g, 0, "Grizzly Bears");
        turn_of(&mut g, 3 + (n * 4) as u32, 0);
        settle(&mut g);
        assert_eq!(zone(&g, saga), Zone::Graveyard, "{n} seats: sacrificed after V");
        let late = put(&mut g, 0, "Grizzly Bears");
        let all = tokens(&g, 0, "Knight");
        assert_eq!(all.len(), 12);
        for x in all.into_iter().chain([mine]) {
            assert_eq!((g.power(x), g.toughness(x)), (4, 4), "{n} seats");
            assert!(
                g.obj(x).keyword_counters.has(Keywords::INDESTRUCTIBLE),
                "{n} seats"
            );
        }
        for x in [theirs, late] {
            assert_eq!(g.power(x), 2, "{n} seats: not yours, or not there yet");
            assert!(!g.keywords(x).has(Keywords::INDESTRUCTIBLE));
        }
        wrath(&mut g, vec![]);
        assert_eq!(tokens(&g, 0, "Knight").len(), 12, "{n} seats");
        assert_eq!(
            (zone(&g, mine), zone(&g, late)),
            (Zone::Battlefield, Zone::Graveyard)
        );
        // The counters stay; +2/+2 is until end of turn.
        let next = g.turn + 1;
        advance(&mut g, |g| g.turn == next && g.step == Step::Main1);
        assert_eq!(g.power(mine), 2, "{n} seats");
        assert!(g.keywords(mine).has(Keywords::INDESTRUCTIBLE), "{n} seats");
    }
}

// ---- Azog ----

#[test]
fn azog_kills_and_its_controller_amasses() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let c = put(&mut g, q, "Serra Angel");
        hurt(&mut g, c, 1);
        let cards = hand_len(&g, 0);
        cast(&mut g, AZOG, vec![aim(c)]);
        assert_eq!(zone(&g, c), Zone::Graveyard, "{n} seats");
        let army = tokens(&g, q, "Goblin Army");
        assert_eq!(army.len(), 1, "{n} seats");
        assert_eq!(g.power(army[0]), 5, "{n} seats: its power as it last was");
        assert!(g.has_subtype(army[0], "Goblin") && g.has_subtype(army[0], "Army"));
        assert_eq!(hand_len(&g, 0), cards, "{n} seats: it wasn't yours, no card");
        for p in (0..n).filter(|&p| p != q) {
            assert!(tokens(&g, p, "Goblin Army").is_empty(), "{n} seats, seat {p}");
        }
    }
}

#[test]
fn azog_on_your_own_creature_draws() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = put(&mut g, 0, "Grizzly Bears");
        let cards = hand_len(&g, 0);
        cast(&mut g, AZOG, vec![aim(c)]);
        let army = tokens(&g, 0, "Goblin Army");
        assert_eq!((army.len(), g.power(army[0])), (1, 2), "{n} seats");
        assert_eq!(hand_len(&g, 0), cards + 1, "{n} seats");
    }
}

#[test]
fn azog_may_have_no_target_and_never_himself() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let c = put(&mut g, q, "Grizzly Bears");
        let a = hand(&mut g, 0, AZOG);
        act(&mut g, Action::Cast(a));
        run_until(&mut g, first, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        assert!(!object_targets(&g).contains(&a), "{n} seats: other");
        assert!(g.legal_actions().contains(&Action::No), "{n} seats: up to one");
        run(&mut g, prefer(vec![Action::No]));
        assert_eq!(zone(&g, c), Zone::Battlefield);
        assert!(
            (0..n).all(|p| tokens(&g, p, "Goblin Army").is_empty()),
            "{n} seats"
        );
    }
}

#[test]
fn azog_and_a_creature_that_cant_be_destroyed() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let c = put(&mut g, q, "Darksteel Colossus");
        cast(&mut g, AZOG, vec![aim(c)]);
        assert_eq!(zone(&g, c), Zone::Battlefield);
        let army = tokens(&g, q, "Goblin Army");
        assert_eq!(
            (army.len(), g.power(army[0])),
            (1, 11),
            "{n} seats: still that creature's"
        );
    }
}

#[test]
fn the_creatures_controller_picks_the_army() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let c = put(&mut g, q, "Grizzly Bears");
        let (a, b) = (
            put_token(&mut g, q, "Zombie Army"),
            put_token(&mut g, q, "Zombie Army"),
        );
        hurt(&mut g, a, 1);
        hurt(&mut g, b, 1);
        let z = hand(&mut g, 0, AZOG);
        act(&mut g, Action::Cast(z));
        run_until(&mut g, prefer(vec![aim(c)]), |g| {
            matches!(g.pending, Pending::Decide(_))
        });
        assert_eq!(g.pending, Pending::Decide(q), "{n} seats");
        act(&mut g, Action::Pick(b));
        settle(&mut g);
        assert_eq!((g.power(a), g.power(b)), (1, 3), "{n} seats");
        assert!(
            g.has_subtype(b, "Goblin") && !g.has_subtype(a, "Goblin"),
            "{n} seats"
        );
        assert!(tokens(&g, q, "Goblin Army").is_empty(), "{n} seats");
    }
}

#[test]
fn two_armies_at_once_and_its_controller_picks_one() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        put(&mut g, q, "Parallel Lives");
        let c = put(&mut g, q, "Grizzly Bears");
        let z = hand(&mut g, 0, AZOG);
        act(&mut g, Action::Cast(z));
        run_until(&mut g, prefer(vec![aim(c)]), |g| {
            matches!(g.pending, Pending::Decide(_))
        });
        assert_eq!(g.pending, Pending::Decide(q), "{n} seats");
        assert_eq!(g.legal_actions().len(), 2, "{n} seats");
        settle(&mut g);
        let army = tokens(&g, q, "Goblin Army");
        assert_eq!(
            (army.len(), g.power(army[0])),
            (1, 2),
            "{n} seats: the 0/0 is gone"
        );
    }
}

#[test]
fn the_creatures_controller_puts_the_counters() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        put(&mut g, q, "Vorinclex, Monstrous Raider");
        let c = put(&mut g, q, "Grizzly Bears");
        cast(&mut g, AZOG, vec![aim(c)]);
        let army = tokens(&g, q, "Goblin Army");
        assert_eq!(
            (army.len(), g.power(army[0])),
            (1, 4),
            "{n} seats: twice that many, not half"
        );
    }
}

#[test]
fn azog_beside_the_crystal() {
    for n in [2, 4] {
        let mut g = multi(n);
        let crystal = put(&mut g, 0, CRYSTAL);
        let q = far(&g);
        let c = put(&mut g, q, "Serra Angel");
        let before = life(&g)[0];
        cast(&mut g, AZOG, vec![aim(c)]);
        assert_eq!(zone(&g, c), Zone::Exile, "{n} seats");
        assert_eq!(life(&g)[0], before + 2, "{n} seats");
        assert_eq!(g.power(tokens(&g, q, "Goblin Army")[0]), 4, "{n} seats");
        crystal_back(&mut g, crystal, c);
        assert_eq!(
            (zone(&g, c), g.obj(c).controller),
            (Zone::Battlefield, 0),
            "{n} seats"
        );
    }
}
