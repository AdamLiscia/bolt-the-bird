//! Cards push 5, lane kwt2: the cards core lane kwt2's pieces unlock (src/scripts/w5_kwt2.rs).
//! Helpers copied from tests/w5_post1.rs. tests/w5_core_kwt2.rs plays the pieces themselves on
//! made-up cards.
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
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::act;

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
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

/// Answers targets with the first offered of `want` (else yes, else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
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

fn settle(g: &mut Game) {
    run(g, first);
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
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

/// Passes to the declare-attackers step of this turn (or its second main phase, when nothing can
/// attack and the step offers no declaration).
fn to_attacks(g: &mut Game) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
}

/// Whether `a` may attack now (at declare attackers).
fn may_attack(g: &Game, a: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|x| matches!(*x, Action::Attack(c) | Action::AttackPlayer(c, _) if c == a))
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat damage, answering with `f`.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    to_attacks(g);
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if legal(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

/// Casts `card` from hand, answering with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Player 0 casts Lightning Bolt at `t` and resolves it.
fn bolt(g: &mut Game, t: Target) {
    let b = hand(g, 0, "Lightning Bolt");
    cast_with(g, b, pick(vec![t]));
}

/// Picks a card when asked to (a search), else the first legal action.
fn pick_card(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(_)))
        .unwrap_or(l[0])
}

fn wolf_token(g: &Game) -> usize {
    g.defs
        .iter()
        .position(|d| d.token && d.name == "Wolf" && d.colors == [false, false, false, false, true])
        .expect("green Wolf token")
}

/// Declares `a` as an attacker of seat `q` (two players: just an attacker).
fn declare(g: &mut Game, a: ObjId, q: usize) {
    let at = Action::AttackPlayer(a, q);
    act(g, if legal(g, at) { at } else { Action::Attack(a) });
}

fn obj(x: ObjId) -> Target {
    Target::Object(x)
}

fn hand_size(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

/// Kills a Grizzly Bears of seat `q` with player 0's Lightning Bolt: a nonland permanent left the
/// battlefield this turn (void).
fn make_void(g: &mut Game, q: usize) {
    let bear = put(g, q, "Grizzly Bears");
    bolt(g, obj(bear));
    assert_eq!(zone(g, bear), Zone::Graveyard);
    assert!(g.w5ckwt2_void());
}

/// Passes to seat 1's next turn (through player 0's end step), answering with the first action.
fn past_end_step(g: &mut Game) {
    let n = g.n_players();
    turn_of(g, 4, 1 % n);
}

/// Saddles `mount` (its activated ability `n`) by tapping `rider`, and resolves it.
fn saddle(g: &mut Game, mount: ObjId, n: usize, rider: ObjId) {
    act(g, Action::ActivateWith(mount, n, rider));
    settle(g);
    assert!(tapped(g, rider), "saddling taps it");
    assert!(g.w5ckwt2_saddled(mount));
}

/// Passes until `done`, answering target choices with the first offered of `want`.
fn advance_picking(g: &mut Game, want: Vec<Target>, done: impl Fn(&Game) -> bool) {
    let mut f = pick(want);
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Seat 0 attacks seat `q` with `attackers`, answering target choices with `want`, through combat.
fn attack_picking(g: &mut Game, attackers: &[ObjId], q: usize, want: Vec<Target>) {
    to_attacks(g);
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if legal(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    advance_picking(g, want, |g| g.step == Step::Main2);
}

// ---- void ----

#[test]
fn plasma_bolt_deals_three_with_void() {
    supported("Plasma Bolt");
    // Four players, aimed at the non-adjacent opponent.
    let mut g = game_with(4, 3);
    let p = hand(&mut g, 0, "Plasma Bolt");
    cast_with(&mut g, p, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 38, 40], "2 damage without void");
    make_void(&mut g, 3);
    let p = hand(&mut g, 0, "Plasma Bolt");
    cast_with(&mut g, p, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 35, 40], "3 damage instead");
}

#[test]
fn hymn_of_the_faller_draws_another_with_void() {
    supported("Hymn of the Faller");
    let mut g = game_with(2, 3);
    let h = hand(&mut g, 0, "Hymn of the Faller");
    let before = hand_size(&g, 0) - 1;
    cast_with(&mut g, h, first);
    assert_eq!(hand_size(&g, 0), before + 1);
    assert_eq!(g.players[0].life, 39);
    make_void(&mut g, 1);
    let h = hand(&mut g, 0, "Hymn of the Faller");
    let before = hand_size(&g, 0) - 1;
    cast_with(&mut g, h, first);
    assert_eq!(hand_size(&g, 0), before + 2, "another card");
    assert_eq!(g.players[0].life, 38);
}

#[test]
fn decode_transmissions_drains_each_opponent_with_void() {
    supported("Decode Transmissions");
    let mut g = game_with(4, 3);
    let c = hand(&mut g, 0, "Decode Transmissions");
    let before = hand_size(&g, 0) - 1;
    cast_with(&mut g, c, first);
    assert_eq!(hand_size(&g, 0), before + 2);
    assert_eq!(life(&g), vec![38, 40, 40, 40]);
    make_void(&mut g, 2);
    let c = hand(&mut g, 0, "Decode Transmissions");
    let before = hand_size(&g, 0) - 1;
    cast_with(&mut g, c, first);
    assert_eq!(hand_size(&g, 0), before + 2);
    assert_eq!(life(&g), vec![38, 38, 38, 38], "each opponent loses 2 instead");
}

#[test]
fn voidforged_titan_draws_at_end_step_only_with_void() {
    supported("Voidforged Titan");
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Voidforged Titan");
    let lib = library(&g, 0);
    past_end_step(&mut g);
    assert_eq!(
        (library(&g, 0), g.players[0].life),
        (lib, 40),
        "no void, no trigger"
    );
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Voidforged Titan");
    make_void(&mut g, 1);
    let lib = library(&g, 0);
    past_end_step(&mut g);
    assert_eq!((library(&g, 0), g.players[0].life), (lib - 1, 39));
}

#[test]
fn skittermaw_and_skywarden_grow_at_end_step_with_void() {
    for name in ["Insatiable Skittermaw", "Kavaron Skywarden"] {
        supported(name);
        let mut g = game_with(2, 2);
        let c = put(&mut g, 0, name);
        past_end_step(&mut g);
        assert_eq!(counters(&g, c), 0, "{name}");
        let mut g = game_with(2, 2);
        let c = put(&mut g, 0, name);
        make_void(&mut g, 1);
        past_end_step(&mut g);
        assert_eq!(counters(&g, c), 1, "{name}");
    }
}

#[test]
fn interceptor_mechan_returns_an_artifact_and_grows_with_void() {
    supported("Interceptor Mechan");
    let mut g = game_with(2, 3);
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let m = hand(&mut g, 0, "Interceptor Mechan");
    cast_with(&mut g, m, pick(vec![obj(ring)]));
    assert_eq!(zone(&g, ring), Zone::Hand);
    make_void(&mut g, 1);
    past_end_step(&mut g);
    assert_eq!(counters(&g, m), 1);
}

#[test]
fn hylderblade_attaches_itself_at_end_step_with_void() {
    supported("Hylderblade");
    let mut g = game_with(2, 2);
    let blade = put(&mut g, 0, "Hylderblade");
    put(&mut g, 0, "Grizzly Bears");
    past_end_step(&mut g);
    assert_eq!(g.objects[blade.0 as usize].attached_to, None, "no void");
    let mut g = game_with(2, 2);
    let blade = put(&mut g, 0, "Hylderblade");
    let bear = put(&mut g, 0, "Grizzly Bears");
    make_void(&mut g, 1);
    advance_picking(&mut g, vec![obj(bear)], |g| g.turn == 4);
    let zcc = g.objects[bear.0 as usize].zcc;
    assert_eq!(g.objects[blade.0 as usize].attached_to, Some((bear, zcc)));
    assert_eq!((g.power(bear), g.toughness(bear)), (5, 3));
}

#[test]
fn roving_actuator_casts_a_cheap_graveyard_spell_with_void() {
    supported("Roving Actuator");
    let mut g = game_with(2, 3);
    let shock = graveyard(&mut g, 0, "Shock");
    let r = hand(&mut g, 0, "Roving Actuator");
    cast_with(&mut g, r, first);
    assert_eq!(zone(&g, shock), Zone::Graveyard, "no void, no trigger");
    let mut g = game_with(2, 3);
    let shock = graveyard(&mut g, 0, "Shock");
    let pricey = graveyard(&mut g, 0, "Divination"); // mana value 3
    let r = hand(&mut g, 0, "Roving Actuator");
    make_void(&mut g, 1);
    act(&mut g, Action::Cast(r));
    let mut guard = 0;
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        guard += 1;
        assert!(guard < 50, "{:?}", g.pending);
        let a = match g.pending {
            Pending::Decide(_) => yes_or_first(&g),
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert!(!legal(&g, Action::Target(obj(pricey))), "mana value 2 or less");
    act(&mut g, Action::Target(obj(shock)));
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 50, "{:?}", g.pending);
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(zone(&g, shock), Zone::Exile);
    let copy = g
        .legal_actions()
        .into_iter()
        .find_map(|a| match a {
            Action::Cast(c) => Some(c),
            _ => None,
        })
        .expect("the copy can be cast");
    act(&mut g, Action::Cast(copy));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].life, 38);
}

// ---- attacks while saddled ----

#[test]
fn guardian_sunmare_searches_a_cheap_nonland_permanent_while_saddled() {
    supported("Guardian Sunmare");
    let mut g = game_with(2, 2);
    let s = put(&mut g, 0, "Guardian Sunmare");
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
    attack_seat(&mut g, &[s], 1);
    assert_eq!(zone(&g, ring), Zone::Library, "not saddled: no trigger");
    let mut g = game_with(2, 2);
    let s = put(&mut g, 0, "Guardian Sunmare");
    let rider = put(&mut g, 0, "Serra Angel");
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
    let angel = g.add_card(0, cid("Serra Angel"), Zone::Library);
    saddle(&mut g, s, 0, rider);
    to_attacks(&mut g);
    declare(&mut g, s, 1);
    act(&mut g, Action::FinishAttacks);
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        for a in g.legal_actions() {
            if let Action::Pick(c) = a {
                offered.push(c);
            }
        }
        pick_card(g)
    });
    assert!(!offered.contains(&angel), "mana value 3 or less");
    assert!(offered.iter().all(|&c| !g.types_of(c).land), "nonland");
    assert_eq!(zone(&g, ring), Zone::Battlefield);
}

#[test]
fn autarch_mammoth_makes_elephants_on_entering_and_saddled_attacks() {
    supported("Autarch Mammoth");
    let mut g = game_with(2, 2);
    let m = hand(&mut g, 0, "Autarch Mammoth");
    cast_with(&mut g, m, first);
    assert_eq!(tokens(&g, 0, "Elephant").len(), 1, "on entering");
    let m = put(&mut g, 0, "Autarch Mammoth");
    let rider = put(&mut g, 0, "Colossal Dreadmaw");
    saddle(&mut g, m, 0, rider);
    attack_seat(&mut g, &[m], 1);
    assert_eq!(tokens(&g, 0, "Elephant").len(), 2, "and attacking while saddled");
}

#[test]
fn dracosaur_auxiliary_deals_two_while_saddled() {
    supported("Dracosaur Auxiliary");
    let mut g = game_with(4, 2);
    let d = put(&mut g, 0, "Dracosaur Auxiliary");
    let rider = put(&mut g, 0, "Serra Angel");
    saddle(&mut g, d, 0, rider);
    attack_picking(&mut g, &[d], 2, vec![Target::Player(2)]);
    assert_eq!(life(&g), vec![40, 40, 34, 40], "2 from the trigger, 4 combat");
}

#[test]
fn gloryheath_lynx_finds_a_plains_while_saddled() {
    supported("Gloryheath Lynx");
    let mut g = game_with(2, 2);
    let l = put(&mut g, 0, "Gloryheath Lynx");
    let before = hand_size(&g, 0);
    attack_seat(&mut g, &[l], 1);
    assert_eq!(hand_size(&g, 0), before, "not saddled");
    let mut g = game_with(2, 2);
    let l = put(&mut g, 0, "Gloryheath Lynx");
    let rider = put(&mut g, 0, "Grizzly Bears");
    saddle(&mut g, l, 0, rider);
    let before = hand_size(&g, 0);
    to_attacks(&mut g);
    declare(&mut g, l, 1);
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick_card);
    assert_eq!(hand_size(&g, 0), before + 1);
    let last = *g.players[0].hand.last().unwrap();
    assert_eq!(g.def_of(last).name, "Plains");
}

#[test]
fn lagorin_puts_counters_on_two_mounts_or_vehicles_while_saddled() {
    supported("Lagorin, Soul of Alacria");
    let mut g = game_with(2, 2);
    let l = put(&mut g, 0, "Lagorin, Soul of Alacria");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let rider = put(&mut g, 0, "Memnite");
    saddle(&mut g, l, 0, rider);
    to_attacks(&mut g);
    declare(&mut g, l, 1);
    act(&mut g, Action::FinishAttacks);
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        offered.extend(g.legal_actions());
        pick(vec![obj(l), obj(copter)])(g)
    });
    assert!(
        !offered.contains(&Action::Target(obj(bear))),
        "Mounts and Vehicles only"
    );
    assert_eq!((counters(&g, l), counters(&g, copter)), (1, 1));
}

#[test]
fn unswerving_sloth_untaps_your_creatures_while_saddled() {
    supported("Unswerving Sloth");
    let mut g = game_with(2, 2);
    let s = put(&mut g, 0, "Unswerving Sloth");
    let rider = put(&mut g, 0, "Serra Angel");
    saddle(&mut g, s, 0, rider);
    attack_seat(&mut g, &[s], 1);
    assert!(
        !tapped(&g, rider) && !tapped(&g, s),
        "untap all creatures you control"
    );
    assert!(g.keywords(s).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn saddled_pumps_jaguar_glider_lagac() {
    for (name, rider, p, t, k) in [
        ("Alacrian Jaguar", "Memnite", 6, 6, Keywords::NONE),
        ("Brightfield Glider", "Serra Angel", 2, 3, Keywords::FLYING),
        ("Venomsac Lagac", "Grizzly Bears", 2, 4, Keywords::NONE),
    ] {
        supported(name);
        let mut g = game_with(2, 2);
        let m = put(&mut g, 0, name);
        attack_seat(&mut g, &[m], 1);
        let base = (g.power(m), g.toughness(m));
        let mut g = game_with(2, 2);
        let m = put(&mut g, 0, name);
        let r = put(&mut g, 0, rider);
        saddle(&mut g, m, 0, r);
        attack_seat(&mut g, &[m], 1);
        assert_ne!(base, (p, t), "{name}: not saddled, no pump");
        assert_eq!((g.power(m), g.toughness(m)), (p, t), "{name}");
        assert!(g.keywords(m).has(k), "{name}");
    }
}

#[test]
fn brightfield_mustang_untaps_and_grows_while_saddled() {
    supported("Brightfield Mustang");
    let mut g = game_with(2, 2);
    let m = put(&mut g, 0, "Brightfield Mustang");
    let r = put(&mut g, 0, "Memnite");
    saddle(&mut g, m, 0, r);
    attack_seat(&mut g, &[m], 1);
    assert!(!tapped(&g, m));
    assert_eq!(counters(&g, m), 1);
}

#[test]
fn gilded_ghoda_makes_a_treasure_while_saddled() {
    supported("Gilded Ghoda");
    let mut g = game_with(2, 2);
    let m = put(&mut g, 0, "Gilded Ghoda");
    attack_seat(&mut g, &[m], 1);
    assert!(tokens(&g, 0, "Treasure").is_empty());
    let mut g = game_with(2, 2);
    let m = put(&mut g, 0, "Gilded Ghoda");
    let r = put(&mut g, 0, "Memnite");
    saddle(&mut g, m, 0, r);
    attack_seat(&mut g, &[m], 1);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

// ---- becomes saddled / an artifact creature ----

#[test]
fn kolodin_saddles_entering_mounts_and_animates_entering_vehicles_with_haste() {
    supported("Kolodin, Triumph Caster");
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Kolodin, Triumph Caster");
    let ghoda = hand(&mut g, 0, "Gilded Ghoda");
    cast_with(&mut g, ghoda, first);
    assert!(g.w5ckwt2_saddled(ghoda), "it becomes saddled");
    let copter = hand(&mut g, 0, "Smuggler's Copter");
    cast_with(&mut g, copter, first);
    assert!(g.types_of(copter).creature && g.types_of(copter).artifact);
    assert_eq!((g.power(copter), g.toughness(copter)), (3, 3));
    to_attacks(&mut g);
    assert!(may_attack(&g, ghoda) && may_attack(&g, copter), "haste");
    declare(&mut g, ghoda, 1);
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "attacked while saddled");
    past_end_step(&mut g);
    assert!(!g.types_of(copter).creature, "until end of turn");
}

#[test]
fn alacrian_armory_saddles_a_mount_at_beginning_of_combat() {
    supported("Alacrian Armory");
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Alacrian Armory");
    let ghoda = put(&mut g, 0, "Gilded Ghoda");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.toughness(bear), 3);
    assert!(g.keywords(bear).has(Keywords::VIGILANCE));
    advance_picking(&mut g, vec![obj(ghoda)], |g| {
        matches!(g.pending, Pending::DeclareAttackers(_))
    });
    assert!(g.w5ckwt2_saddled(ghoda));
    declare(&mut g, ghoda, 1);
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    // A Vehicle becomes an artifact creature instead.
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Alacrian Armory");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    advance_picking(&mut g, vec![obj(copter)], |g| {
        matches!(g.pending, Pending::DeclareAttackers(_))
    });
    assert!(g.types_of(copter).creature);
    assert!(!g.w5ckwt2_saddled(copter), "not a Mount");
}

// ---- saddles or crews ----

#[test]
fn canyon_vaulter_gives_the_vehicle_it_crews_flying() {
    supported("Canyon Vaulter");
    let mut g = game_with(2, 2);
    let v = put(&mut g, 0, "Canyon Vaulter");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    act(&mut g, Action::ActivateWith(copter, 0, v));
    settle(&mut g);
    assert!(g.types_of(copter).creature, "crewed");
    assert!(g.keywords(copter).has(Keywords::FLYING));
}

#[test]
fn reckless_velocitaur_pumps_the_mount_it_saddles() {
    supported("Reckless Velocitaur");
    let mut g = game_with(2, 2);
    let v = put(&mut g, 0, "Reckless Velocitaur");
    let ghoda = put(&mut g, 0, "Gilded Ghoda");
    saddle(&mut g, ghoda, 0, v);
    assert_eq!(g.power(ghoda), 4);
    assert!(g.keywords(ghoda).has(Keywords::TRAMPLE));
}

// ---- exhaust ----

#[test]
fn adrenaline_jockey_grows_when_you_activate_an_exhaust_ability() {
    supported("Adrenaline Jockey");
    let mut g = game_with(2, 2);
    let j = put(&mut g, 0, "Adrenaline Jockey");
    let p = put(&mut g, 0, "Pacesetter Paragon");
    let n = g.def_of(p).activated.iter().position(|a| a.exhaust).unwrap();
    act(&mut g, Action::Activate(p, n));
    settle(&mut g);
    assert_eq!(counters(&g, j), 1);
    assert_eq!(counters(&g, p), 1, "the exhaust ability resolved too");
    // Your own spell on your own turn: no damage.
    bolt(&mut g, Target::Player(1));
    assert_eq!(g.players[0].life, 40);
}

#[test]
fn rangers_aetherhive_makes_a_thopter_when_you_activate_an_exhaust_ability() {
    supported("Rangers' Aetherhive");
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Rangers' Aetherhive");
    let p = put(&mut g, 0, "Pacesetter Paragon");
    let n = g.def_of(p).activated.iter().position(|a| a.exhaust).unwrap();
    act(&mut g, Action::Activate(p, n));
    settle(&mut g);
    let t = tokens(&g, 0, "Thopter");
    assert_eq!(t.len(), 1);
    assert!(g.keywords(t[0]).has(Keywords::FLYING));
}

// ---- firebending ----

fn red_floating(g: &Game, p: usize) -> usize {
    g.players[p].pool.len()
}

#[test]
fn zuko_firebending_mana_lasts_until_end_of_combat() {
    supported("Zuko, Exiled Prince");
    let mut g = game_with(2, 2);
    let z = put(&mut g, 0, "Zuko, Exiled Prince");
    to_attacks(&mut g);
    declare(&mut g, z, 1);
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)
    });
    assert_eq!(red_floating(&g, 0), 3, "past the declare attackers step");
    // Spend one of it: a Lightning Bolt paid from the pool.
    let lands_untapped = g
        .permanents(0)
        .filter(|&x| g.types_of(x).land && !tapped(&g, x))
        .count();
    bolt(&mut g, Target::Player(1));
    assert_eq!(red_floating(&g, 0), 2);
    assert_eq!(
        g.permanents(0)
            .filter(|&x| g.types_of(x).land && !tapped(&g, x))
            .count(),
        lands_untapped,
        "paid with the firebending mana"
    );
    advance(&mut g, |g| {
        g.step == Step::EndCombat && g.pending == Pending::Priority(0)
    });
    assert_eq!(red_floating(&g, 0), 2, "until end of combat");
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(red_floating(&g, 0), 0, "gone after combat");
    // Its {3}: exile the top card, playable this turn.
    let lib = library(&g, 0);
    act(&mut g, Action::Activate(z, 0));
    settle(&mut g);
    assert_eq!(library(&g, 0), lib - 1);
}

#[test]
fn sun_warriors_firebending_counts_your_creatures() {
    supported("Sun Warriors");
    let mut g = game_with(2, 2);
    let w = put(&mut g, 0, "Sun Warriors");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Memnite");
    put(&mut g, 1, "Grizzly Bears");
    to_attacks(&mut g);
    declare(&mut g, w, 1);
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::EndCombat && g.pending == Pending::Priority(0)
    });
    assert_eq!(red_floating(&g, 0), 3, "three creatures you control");
    advance(&mut g, |g| g.step == Step::Main2);
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Ally").len(), 1);
}

/// Red mana only (Savage Ventmaw also adds green).
fn red_only(g: &Game, p: usize) -> usize {
    let red = bolt_core::ManaSource::of(&[bolt_core::Color::Red]);
    g.players[p].pool.iter().filter(|&&m| m == red).count()
}

/// Seat 0 attacks with `attackers` and stops at priority in the declare blockers step.
fn attack_to_blockers(g: &mut Game, attackers: &[ObjId]) {
    to_attacks(g);
    for &a in attackers {
        declare(g, a, 1);
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)
    });
}

fn to_end_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::EndCombat && g.pending == Pending::Priority(0)
    });
}

#[test]
fn firebending_with_a_grow9_keeper_keeps_both_and_spends_the_combat_mana_first() {
    supported("Savage Ventmaw");
    // Nothing spent: Ventmaw's RRR and firebending's RRR all stay through combat.
    let mut g = game_with(2, 2);
    let z = put(&mut g, 0, "Zuko, Exiled Prince");
    let v = put(&mut g, 0, "Savage Ventmaw");
    attack_to_blockers(&mut g, &[z, v]);
    assert_eq!(red_only(&g, 0), 6, "RRR + RRR");
    to_end_combat(&mut g);
    assert_eq!(red_only(&g, 0), 6, "neither keeper tops up over the other");
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(red_only(&g, 0), 3, "Ventmaw's until end of turn");
    // One red spent: it was the firebending mana.
    let mut g = game_with(2, 2);
    let z = put(&mut g, 0, "Zuko, Exiled Prince");
    let v = put(&mut g, 0, "Savage Ventmaw");
    attack_to_blockers(&mut g, &[z, v]);
    bolt(&mut g, Target::Player(1));
    assert_eq!(red_only(&g, 0), 5);
    to_end_combat(&mut g);
    assert_eq!(red_only(&g, 0), 5, "RRR + RR");
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(red_only(&g, 0), 3, "all of Ventmaw's red is left");
}

#[test]
fn firebending_with_birgi_keeps_both_and_spends_the_combat_mana_first() {
    supported("Birgi, God of Storytelling // Harnfel, Horn of Bounty");
    // Nothing spent: Birgi's R and firebending's RRR.
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Birgi, God of Storytelling // Harnfel, Horn of Bounty");
    let z = put(&mut g, 0, "Zuko, Exiled Prince");
    let m = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, m, first);
    assert_eq!(red_only(&g, 0), 1, "Birgi");
    attack_to_blockers(&mut g, &[z]);
    assert_eq!(red_only(&g, 0), 4);
    to_end_combat(&mut g);
    assert_eq!(red_only(&g, 0), 4);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(red_only(&g, 0), 1, "Birgi's until end of turn");
    // One red spent in combat (Birgi adds another for that spell): the spent one was firebending's.
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Birgi, God of Storytelling // Harnfel, Horn of Bounty");
    let z = put(&mut g, 0, "Zuko, Exiled Prince");
    let m = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, m, first);
    attack_to_blockers(&mut g, &[z]);
    bolt(&mut g, Target::Player(1));
    assert_eq!(red_only(&g, 0), 4, "1 + 3 - 1 + 1");
    to_end_combat(&mut g);
    assert_eq!(red_only(&g, 0), 4);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(red_only(&g, 0), 2, "both of Birgi's red are left");
}

// ---- -1/-1 counters ----

#[test]
fn the_scorpion_god_draws_when_a_creature_with_a_minus_counter_dies() {
    supported("The Scorpion God");
    let mut g = game_with(2, 3);
    let god = put(&mut g, 0, "The Scorpion God");
    let plain = put(&mut g, 1, "Grizzly Bears");
    let lib = library(&g, 0);
    bolt(&mut g, obj(plain));
    assert_eq!(library(&g, 0), lib, "no -1/-1 counter on it");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(god, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(g.toughness(bear), 1, "a -1/-1 counter");
    bolt(&mut g, obj(bear));
    assert_eq!(library(&g, 0), lib - 1, "draws a card");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(god)]));
    assert_eq!(zone(&g, god), Zone::Graveyard);
    past_end_step(&mut g);
    assert_eq!(zone(&g, god), Zone::Hand, "back at the next end step");
}

#[test]
fn the_reaper_takes_one_dying_creature_with_a_minus_counter_each_turn() {
    supported("The Reaper, King No More");
    let mut g = game_with(2, 3);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let r = hand(&mut g, 0, "The Reaper, King No More");
    cast_with(&mut g, r, pick(vec![obj(a), obj(b)]));
    assert_eq!(
        (g.toughness(a), g.toughness(b)),
        (1, 1),
        "a -1/-1 counter on each"
    );
    bolt(&mut g, obj(a));
    assert_eq!(zone(&g, a), Zone::Battlefield, "put onto the battlefield");
    assert_eq!(g.obj(a).controller, 0, "under your control");
    bolt(&mut g, obj(b));
    assert_eq!(zone(&g, b), Zone::Graveyard, "only once each turn");
}

#[test]
fn every_lane_w5_kwt2_card_is_supported() {
    for name in bolt_cards::scripts::W5_KWT2_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Alpharael, Stonechosen: [needs:other] "Ward—Discard a card at random" (ward discards are chosen).
    // Chorale of the Void: [needs:other] an Aura's "put target creature card from defending player's
    //   graveyard onto the battlefield under your control tapped and attacking".
    // Rangers' Refueler: [needs:other] "This Vehicle becomes an artifact creature" for good.
    // Jeong Jeong, the Deserter: [needs:copy] "When you next cast a Lesson spell this turn, copy it"
    //   (firebending is here; the delayed copy takes any spell).
    // Flourishing Defenses: [needs:keyword-trigger] "Whenever a -1/-1 counter is put on a creature".
    // Gas Guzzler, Momentum Breaker: post1's parks ([needs:cost], [needs:other]).
}

#[test]
fn only_lane_w5_kwt2_cards_use_the_kwt2_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_KWT2_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_kwt2 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell, f.kicked_spell, f.modes, f.triggers, f.activated, f.statics, f.loyalty_abilities
                );
                s.contains("W5cKwt2")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane kwt2's pieces",
                d.name
            );
        }
    }
}
