//! Push 5, core lane meta2: card tests for src/scripts/w5_meta2.rs (W5_META2_SCRIPTED). Helpers from
//! handoff/push4/test_helpers.rs.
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

fn decide_now(g: &Game) -> bool {
    matches!(g.pending, Pending::Decide(_))
}

/// The objects offered as `Pick`s now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

// ---- Birthing Ritual ----

#[test]
fn birthing_ritual_sacrifices_for_a_creature_up_to_one_more_mana_value() {
    let mut g = game2();
    put(&mut g, 0, "Birthing Ritual");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let hoof = top(&mut g, 0, "Craterhoof Behemoth");
    let bears = top(&mut g, 0, "Grizzly Bears");
    advance(&mut g, decide_now);
    assert_eq!(g.step, Step::End);
    let before = g.players[0].library.len();
    assert_eq!(g.legal_actions(), vec![Action::Pick(elves), Action::No]);
    act(&mut g, Action::Pick(elves));
    assert_eq!(g.obj(elves).zone, Zone::Graveyard, "sacrificed");
    assert_eq!(
        g.legal_actions(),
        vec![Action::Pick(bears), Action::No],
        "mana value 2 or less only"
    );
    act(&mut g, Action::Pick(bears));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    let lib = &g.players[0].library;
    let at = lib.iter().position(|&c| c == hoof).expect("in the library");
    assert!(at < 6, "the other six on the bottom (at {at})");
    assert_eq!(lib.len(), before - 1, "only the one put left the library");
}

#[test]
fn birthing_ritual_without_a_sacrifice_puts_all_seven_on_the_bottom() {
    let mut g = game2();
    put(&mut g, 0, "Birthing Ritual");
    put(&mut g, 0, "Llanowar Elves");
    let bears = top(&mut g, 0, "Grizzly Bears");
    advance(&mut g, decide_now);
    act(&mut g, Action::No);
    assert_eq!(g.obj(bears).zone, Zone::Library);
    let at = g.players[0]
        .library
        .iter()
        .position(|&c| c == bears)
        .expect("in the library");
    assert!(at < 7, "on the bottom (at {at})");
    assert_eq!(g.creatures(0).count(), 1, "nothing sacrificed");
}

#[test]
fn birthing_ritual_does_nothing_without_a_creature() {
    let mut g = game2();
    put(&mut g, 0, "Birthing Ritual");
    let bears = top(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| g.active == 1 || decide_now(g));
    assert_eq!(g.active, 1, "no question at the end step");
    assert_eq!(
        g.players[0].library.last(),
        Some(&bears),
        "nothing looked at or moved"
    );
}

// ---- Salt Vampire ----

#[test]
fn salt_vampire_exiles_a_chosen_nonland_card_then_that_player_draws_at_four_seats() {
    let mut g = multi(4);
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    let plains = hand(&mut g, 2, "Plains");
    let before = g.players[2].hand.len();
    let v = hand(&mut g, 0, "Salt Vampire");
    cast_with(&mut g, v, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(2))) {
            Action::Target(Target::Player(2))
        } else {
            assert!(!l.contains(&Action::Pick(plains)), "nonland only");
            Action::Pick(bolt)
        }
    });
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
    assert_eq!(g.players[2].hand.len(), before, "one exiled, one drawn");
    assert_eq!(
        g.players[1].hand.len(),
        g.players[3].hand.len(),
        "no one else touched"
    );
}

#[test]
fn salt_vampire_choosing_nothing_draws_nothing() {
    let mut g = game2();
    hand(&mut g, 1, "Lightning Bolt");
    let before = g.players[1].hand.len();
    let v = hand(&mut g, 0, "Salt Vampire");
    cast_with(&mut g, v, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    });
    assert_eq!(g.players[1].hand.len(), before, "no card chosen: no draw");
}

// ---- Chalice of the Void ----

#[test]
fn chalice_of_the_void_enters_with_x_and_counters_spells_of_that_mana_value() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Chalice of the Void");
    act(&mut g, Action::CastX(c, 1));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(g.obj(c).kind_counters, 1, "X = 1 charge counter");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].life, 40, "countered");
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "mana value 2 resolves");
}

#[test]
fn chalice_of_the_void_counters_any_players_spell_at_four_seats() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Chalice of the Void");
    g.objects[c.0 as usize].kind_counters = 1;
    turn_of(&mut g, 5, 2);
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(
        life(&g),
        vec![40, 40, 40, 40],
        "seat 2's spell, countered by seat 0's Chalice"
    );
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
}

// ---- Devourer of Destiny ----

#[test]
fn devourer_of_destiny_cast_trigger_exiles_a_colored_permanent() {
    let mut g = game2();
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 1, "Sol Ring");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let d = hand(&mut g, 0, "Devourer of Destiny");
    act(&mut g, Action::Cast(d));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(object_targets(&g), vec![elves], "colored permanents only");
    act(&mut g, Action::Target(Target::Object(elves)));
    settle(&mut g);
    assert_eq!(g.obj(elves).zone, Zone::Exile);
    assert_eq!(g.obj(d).zone, Zone::Battlefield);
}

/// A two-player game on the CMD pool (60 Plains each), player 0 starting, before the keeps;
/// `devourers` puts one Devourer of Destiny in each named player's opening hand.
fn opening(devourers: &[usize]) -> (Game, Vec<ObjId>) {
    let plains = vec![cid("Plains"); 60];
    let mut g = Game::new(set("CMD").unwrap().defs.clone(), [&plains, &plains], 7, 0);
    g.auto_pass = false;
    let v = devourers
        .iter()
        .map(|&p| g.add_card(p, cid("Devourer of Destiny"), Zone::Hand))
        .collect();
    (g, v)
}

#[test]
fn devourer_of_destiny_revealed_looks_at_four_at_the_first_upkeep() {
    let (mut g, _) = opening(&[0]);
    let bears = top(&mut g, 0, "Grizzly Bears");
    let elves = top(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Keep);
    act(&mut g, Action::Keep);
    assert_eq!(g.pending, Pending::Decide(0), "asked before the first turn");
    assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
    act(&mut g, Action::Yes);
    advance(&mut g, decide_now);
    assert_eq!((g.turn, g.active, g.step), (1, 0, Step::Upkeep));
    let offered = picks(&g);
    assert_eq!(offered.len(), 4, "the top four");
    assert!(offered.contains(&bears) && offered.contains(&elves));
    assert!(g.legal_actions().contains(&Action::No));
    let before = g.players[0].library.len();
    act(&mut g, Action::Pick(bears));
    assert_eq!(g.players[0].library.last(), Some(&bears), "back on top");
    assert_eq!(g.obj(elves).zone, Zone::Exile);
    assert_eq!(g.players[0].library.len(), before - 3, "the other three exiled");
}

#[test]
fn devourer_of_destiny_not_revealed_asks_nothing_at_upkeep() {
    let (mut g, _) = opening(&[1]);
    act(&mut g, Action::Keep);
    act(&mut g, Action::Keep);
    assert_eq!(g.pending, Pending::Decide(1), "the other player is asked too");
    act(&mut g, Action::No);
    advance(&mut g, |g| g.turn == 2 && g.step == Step::Main1 || decide_now(g));
    assert_eq!(
        (g.turn, g.step),
        (2, Step::Main1),
        "no upkeep look for either player"
    );
}

// ---- Wrath of the Skies ----

fn energy_question(g: &Game) -> bool {
    decide_now(g) && g.legal_actions().iter().any(|a| matches!(a, Action::Mode(_)))
}

fn wrath_board(g: &mut Game) -> Vec<ObjId> {
    [
        "Ornithopter",
        "Llanowar Elves",
        "Sol Ring",
        "Grizzly Bears",
        "Rhystic Study",
    ]
    .iter()
    .map(|n| put(g, 1, n))
    .collect()
}

#[test]
fn wrath_of_the_skies_destroys_up_to_the_energy_paid() {
    let mut g = game2();
    let v = wrath_board(&mut g);
    let w = hand(&mut g, 0, "Wrath of the Skies");
    act(&mut g, Action::CastX(w, 2));
    advance(&mut g, energy_question); // Rhystic Study's question first
    assert_eq!(g.players[0].energy, 2, "X energy first");
    assert_eq!(
        g.legal_actions(),
        vec![Action::Mode(1), Action::Mode(2), Action::No],
        "the player chooses the amount"
    );
    act(&mut g, Action::Mode(1));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 1);
    let zones: Vec<Zone> = v.iter().map(|&x| g.obj(x).zone).collect();
    use Zone::{Battlefield as B, Graveyard as G};
    assert_eq!(zones, vec![G, G, G, B, B], "mana value 1 or less");
    assert_eq!(
        g.permanents(1).filter(|&x| g.types_of(x).land).count(),
        25,
        "lands stay"
    );
}

#[test]
fn wrath_of_the_skies_paying_none_destroys_mana_value_zero() {
    let mut g = game2();
    let v = wrath_board(&mut g);
    let w = hand(&mut g, 0, "Wrath of the Skies");
    act(&mut g, Action::CastX(w, 1));
    advance(&mut g, energy_question); // Rhystic Study's question first
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.players[0].energy, 1, "kept");
    assert_eq!(g.obj(v[0]).zone, Zone::Graveyard, "Ornithopter");
    assert!(v[1..].iter().all(|&x| g.obj(x).zone == Zone::Battlefield));
}

// ---- Overlord of the Balemurk ----

#[test]
fn overlord_of_the_balemurk_impending_mills_and_may_return_non_avatar() {
    let mut g = game2();
    let ugin = graveyard(&mut g, 0, "Ugin, the Ineffable");
    top(&mut g, 0, "Plains");
    let elves = top(&mut g, 0, "Llanowar Elves");
    let other = top(&mut g, 0, "Overlord of the Balemurk");
    top(&mut g, 0, "Plains");
    let o = hand(&mut g, 0, "Overlord of the Balemurk");
    act(&mut g, Action::CastAlternative(o));
    advance(&mut g, decide_now);
    assert_eq!(g.obj(o).time_counters, 5);
    assert!(!g.types_of(o).creature, "impending");
    assert_eq!(g.obj(other).zone, Zone::Graveyard, "milled four");
    let offered = picks(&g);
    assert!(offered.contains(&ugin) && offered.contains(&elves), "{offered:?}");
    assert!(!offered.contains(&other), "an Avatar");
    assert_eq!(offered.len(), 2);
    assert!(g.legal_actions().contains(&Action::No), "may");
    act(&mut g, Action::Pick(elves));
    settle(&mut g);
    assert_eq!(g.obj(elves).zone, Zone::Hand);
}

#[test]
fn overlord_of_the_balemurk_attack_trigger_may_decline() {
    let mut g = game2();
    let o = put(&mut g, 0, "Overlord of the Balemurk");
    let elves = graveyard(&mut g, 0, "Llanowar Elves");
    let before = g.players[0].graveyard.len();
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(o));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, decide_now);
    assert_eq!(g.players[0].graveyard.len(), before + 4, "milled four");
    act(&mut g, Action::No);
    assert_eq!(g.obj(elves).zone, Zone::Graveyard);
}

// ---- Unholy Heat ----

fn heat(with_instant: bool) -> (Game, ObjId) {
    let mut g = game2();
    for n in ["Plains", "Llanowar Elves", "Sol Ring"] {
        graveyard(&mut g, 0, n);
    }
    if with_instant {
        graveyard(&mut g, 0, "Lightning Bolt");
    }
    let hoof = put(&mut g, 1, "Craterhoof Behemoth");
    let h = hand(&mut g, 0, "Unholy Heat");
    cast_with(&mut g, h, pick(vec![Target::Object(hoof)]));
    (g, hoof)
}

#[test]
fn unholy_heat_deals_two_or_six_with_delirium() {
    let (g, hoof) = heat(false);
    assert_eq!(g.obj(hoof).zone, Zone::Battlefield, "three card types: 2 damage");
    let (g, hoof) = heat(true);
    assert_eq!(g.obj(hoof).zone, Zone::Graveyard, "four card types: 6 damage");
}

// ---- Splinter Twin ----

#[test]
fn splinter_twin_copies_the_enchanted_creature_with_haste_until_the_end_step() {
    let mut g = game2();
    let mite = put(&mut g, 0, "Pestermite");
    let twin = hand(&mut g, 0, "Splinter Twin");
    cast_with(&mut g, twin, pick(vec![Target::Object(mite)]));
    assert_eq!(g.obj(twin).zone, Zone::Battlefield);
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == twin || *x == mite))
        .expect("the granted {T} ability");
    act(&mut g, a);
    // The copy's Pestermite trigger untaps the original.
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(mite))) {
            Action::Target(Target::Object(mite))
        } else if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    let copies: Vec<ObjId> = named(&g, 0, "Pestermite")
        .into_iter()
        .filter(|&x| g.is_token(x))
        .collect();
    assert_eq!(copies.len(), 1, "a token copy");
    assert!(g.keywords(copies[0]).has(Keywords::HASTE));
    assert!(!g.obj(mite).tapped, "untapped by the copy's trigger");
    advance(&mut g, |g| g.active == 1);
    assert!(
        named(&g, 0, "Pestermite").iter().all(|&x| !g.is_token(x)),
        "exiled at the end step"
    );
}

// ---- Enlightened Confidant ----

/// Seat 0 with Enlightened Confidant, `gained` life gained this turn and `name` on top, at its end
/// step trigger's surveil (if it triggers).
fn confidant(gained: i32, name: &str) -> (Game, ObjId) {
    let mut g = game2();
    put(&mut g, 0, "Enlightened Confidant");
    let c = top(&mut g, 0, name);
    g.life_gained_this_turn[0] = gained;
    advance(&mut g, |g| g.active == 1 || decide_now(g));
    (g, c)
}

#[test]
fn enlightened_confidant_takes_back_a_binned_card_up_to_the_life_gained() {
    let (mut g, bears) = confidant(2, "Grizzly Bears");
    assert_eq!((g.step, g.pending), (Step::End, Pending::Decide(0)), "surveil 1");
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Hand, "mana value 2, 2 life gained");
}

#[test]
fn enlightened_confidant_leaves_a_costlier_card_in_the_graveyard() {
    let (mut g, bears) = confidant(1, "Grizzly Bears");
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

#[test]
fn enlightened_confidant_keeping_it_on_top_takes_nothing() {
    let (mut g, bears) = confidant(5, "Grizzly Bears");
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.players[0].library.last(), Some(&bears));
}

#[test]
fn enlightened_confidant_needs_life_gained_this_turn() {
    let (g, bears) = confidant(0, "Grizzly Bears");
    assert_eq!(g.active, 1, "no trigger");
    assert_eq!(g.players[0].library.last(), Some(&bears));
}

// ---- Prismatic Ending ----

fn cast_x0(g: &Game, c: ObjId) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::CastX(c, 0)) {
        Action::CastX(c, 0)
    } else {
        Action::Cast(c)
    }
}

#[test]
fn prismatic_ending_exiles_up_to_the_colors_spent() {
    let mut g = game2();
    let study = put(&mut g, 1, "Rhystic Study");
    let elves = put(&mut g, 1, "Llanowar Elves");
    // X = 0: {W}, one color: Rhystic Study (mana value 3) stays.
    let pe = hand(&mut g, 0, "Prismatic Ending");
    let a = cast_x0(&g, pe);
    act(&mut g, a);
    run(&mut g, pick(vec![Target::Object(study)]));
    assert_eq!(g.obj(study).zone, Zone::Battlefield, "one color spent");
    let pe = hand(&mut g, 0, "Prismatic Ending");
    let a = cast_x0(&g, pe);
    act(&mut g, a);
    run(&mut g, pick(vec![Target::Object(elves)]));
    assert_eq!(g.obj(elves).zone, Zone::Exile, "mana value 1, one color");
}

// ---- Phelia, Exuberant Shepherd ----

#[test]
fn phelia_returns_an_opponents_permanent_to_its_owner_without_a_counter() {
    let mut g = game2();
    let phelia = put(&mut g, 0, "Phelia, Exuberant Shepherd");
    let study = put(&mut g, 1, "Rhystic Study");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(phelia));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![Target::Object(study)]));
    assert_eq!(g.obj(study).zone, Zone::Exile);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(study).controller, 1, "under its owner's control");
    assert_eq!(
        g.obj(phelia).counters,
        0,
        "it entered under the opponent's control"
    );
}

#[test]
fn phelia_blinking_your_own_permanent_grows_phelia() {
    let mut g = game2();
    let phelia = put(&mut g, 0, "Phelia, Exuberant Shepherd");
    let ring = put(&mut g, 0, "Sol Ring");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(phelia));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert_eq!(g.obj(phelia).counters, 1, "a +1/+1 counter");
}

// ---- review fixes: free casts, converge, resolution checks, Phelia edges ----

/// Casts Bloodbraid Elf for seat 0 and casts the cascaded `hit` (on top of the library) free,
/// targeting `target` if it asks.
fn cascade_into(g: &mut Game, hit: ObjId, target: Option<ObjId>) {
    put(g, 0, "Mountain");
    let elf = hand(g, 0, "Bloodbraid Elf");
    act(g, Action::Cast(elf));
    let mut guard = 0;
    while !g.items.is_empty() || !g.triggered.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 300, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let a = if l.contains(&Action::Cast(hit)) {
            Action::Cast(hit)
        } else if let Some(t) = target.filter(|&t| l.contains(&Action::Target(Target::Object(t)))) {
            Action::Target(Target::Object(t))
        } else if l.contains(&Action::CastX(hit, 0)) {
            Action::CastX(hit, 0)
        } else if l.contains(&Action::PassPriority) {
            Action::PassPriority
        } else {
            no_or_first(g)
        };
        act(g, a);
    }
}

#[test]
fn chalice_of_the_void_counters_a_cascaded_spell_at_its_mana_value_with_x_zero() {
    let mut g = game2();
    let c = put(&mut g, 1, "Chalice of the Void");
    g.objects[c.0 as usize].kind_counters = 2;
    let thopter = put(&mut g, 1, "Ornithopter");
    let w = top(&mut g, 0, "Wrath of the Skies");
    cascade_into(&mut g, w, None);
    assert_eq!(
        g.obj(w).zone,
        Zone::Graveyard,
        "cast free (X = 0, mana value 2) and countered"
    );
    assert_eq!(g.obj(thopter).zone, Zone::Battlefield, "it never resolved");
}

#[test]
fn chalice_of_the_void_cast_for_x_zero_counters_mana_value_zero() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Chalice of the Void");
    let a = cast_x0(&g, c);
    act(&mut g, a);
    settle(&mut g);
    assert_eq!((g.obj(c).zone, g.obj(c).kind_counters), (Zone::Battlefield, 0));
    let o = hand(&mut g, 0, "Ornithopter");
    cast_with(&mut g, o, first);
    assert_eq!(g.obj(o).zone, Zone::Graveyard, "mana value 0, countered");
}

#[test]
fn free_prismatic_ending_has_converge_zero() {
    let mut g = game2();
    let thopter = put(&mut g, 1, "Ornithopter");
    let pe = top(&mut g, 0, "Prismatic Ending");
    cascade_into(&mut g, pe, Some(thopter));
    assert_eq!(g.obj(thopter).zone, Zone::Exile, "mana value 0 at converge 0");

    let mut g = game2();
    let elves = put(&mut g, 1, "Llanowar Elves");
    let pe = top(&mut g, 0, "Prismatic Ending");
    cascade_into(&mut g, pe, Some(elves));
    assert_eq!(
        g.obj(elves).zone,
        Zone::Battlefield,
        "no mana spent: mana value 1 stays"
    );
}

#[test]
fn prismatic_ending_counts_each_color_spent() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Plains");
    put(&mut g, 0, "Island");
    let stone = put(&mut g, 1, "Mind Stone");
    let pe = hand(&mut g, 0, "Prismatic Ending");
    act(&mut g, Action::CastX(pe, 1));
    run(&mut g, pick(vec![Target::Object(stone)]));
    assert_eq!(g.obj(stone).zone, Zone::Exile, "white and blue: converge 2");
}

#[test]
fn unholy_heat_checks_delirium_as_it_resolves() {
    let mut g = game2();
    for n in ["Plains", "Llanowar Elves", "Sol Ring"] {
        graveyard(&mut g, 0, n);
    }
    let hoof = put(&mut g, 1, "Craterhoof Behemoth");
    let h = hand(&mut g, 0, "Unholy Heat");
    act(&mut g, Action::Cast(h));
    act(&mut g, Action::Target(Target::Object(hoof)));
    graveyard(&mut g, 0, "Lightning Bolt"); // the fourth type arrives before it resolves
    settle(&mut g);
    assert_eq!(g.obj(hoof).zone, Zone::Graveyard, "6 damage");
}

fn phelia_attacks_exiling(g: &mut Game, phelia: ObjId, x: ObjId) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, Action::Attack(phelia));
    act(g, Action::FinishAttacks);
    run(g, pick(vec![Target::Object(x)]));
}

#[test]
fn phelia_gone_before_the_end_step_the_card_still_returns_without_a_counter() {
    let mut g = game2();
    let phelia = put(&mut g, 0, "Phelia, Exuberant Shepherd");
    let ring = put(&mut g, 0, "Sol Ring");
    phelia_attacks_exiling(&mut g, phelia, ring);
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    advance(&mut g, |g| g.pending == Pending::Priority(1));
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Object(phelia)));
    settle(&mut g);
    assert_eq!(g.obj(phelia).zone, Zone::Graveyard);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield, "returns anyway");
    assert_eq!(g.obj(phelia).counters, 0);
}

#[test]
fn phelia_exiling_a_token_returns_nothing_and_adds_no_counter() {
    let mut g = game2();
    let phelia = put(&mut g, 0, "Phelia, Exuberant Shepherd");
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.types.creature)
        .expect("a creature token");
    let soldier = g.add_card(0, def, Zone::Battlefield);
    assert!(g.is_token(soldier));
    phelia_attacks_exiling(&mut g, phelia, soldier);
    advance(&mut g, |g| g.active == 1);
    assert_ne!(
        g.obj(soldier).zone,
        Zone::Battlefield,
        "a token in exile ceases to exist"
    );
    assert_eq!(g.obj(phelia).counters, 0);
}

#[test]
fn every_lane_w5_meta2_card_is_supported() {
    for &name in bolt_cards::scripts::W5_META2_SCRIPTED {
        supported(name);
    }
    // Nothing parked: every card of the lane's list is scripted.
}
