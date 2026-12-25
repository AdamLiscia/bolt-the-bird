//! Cards push 5, lane E. Scripts in src/scripts/w5_e.rs. Helpers copied from handoff/push4/test_helpers.rs
//! (and w4_c_p910's).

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

// ---- This lane's helpers ----

fn o(x: ObjId) -> Target {
    Target::Object(x)
}

/// Declares each attacker against its seat, leaving the triggers to resolve.
fn declare(g: &mut Game, attackers: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(a, q) in attackers {
        let action = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, action);
    }
    act(g, Action::FinishAttacks);
}

/// `declare`, then every trigger resolves (`yes_or_first`).
fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    declare(g, attackers);
    run(g, yes_or_first);
}

/// Passes until seat `p` has priority, in this same step.
fn priority(g: &mut Game, p: usize) {
    let step = (g.turn, g.step);
    while g.pending != Pending::Priority(p) {
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
        act(g, Action::PassPriority);
        assert_eq!((g.turn, g.step), step, "the step ended first");
    }
}

/// Seat `p` casts a new `name` at `targets` (as offered in order), and everything resolves; every
/// other question is answered yes, or with the first legal action.
fn cast(g: &mut Game, p: usize, name: &str, targets: &[ObjId]) -> ObjId {
    let c = hand(g, p, name);
    priority(g, p);
    act(g, Action::Cast(c));
    let mut want = targets.to_vec();
    run(g, |g| {
        if let Pending::ChooseTarget(_) = g.pending {
            if let Some(i) = want.iter().position(|&x| can(g, Action::Target(o(x)))) {
                return Action::Target(o(want.remove(i)));
            }
        }
        yes_or_first(g)
    });
    c
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn hand_size(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Passes to the next step or phase, resolving anything on the stack.
fn until_step(g: &mut Game, step: Step) {
    advance(g, |g| {
        g.step == step && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn permanents(g: &Game, p: usize) -> usize {
    g.permanents(p).count()
}

#[test]
fn every_lane_w5_e_card_is_supported() {
    // Parked, one line per card:
    for name in bolt_cards::scripts::W5_E_SCRIPTED {
        supported(name);
    }
}

#[test]
fn tragedy_feaster_sacrifices_unless_you_gained_life() {
    let mut g = game2();
    put(&mut g, 0, "Tragedy Feaster");
    let before = permanents(&g, 0);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(permanents(&g, 0), before - 1, "a permanent of your choice");
    // Life gained this turn: nothing.
    let mut g = game2();
    put(&mut g, 0, "Tragedy Feaster");
    cast(&mut g, 0, "Break Under Pressure", &[]);
    assert_eq!(life(&g)[0], 42);
    let before = permanents(&g, 0);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(permanents(&g, 0), before);
}

#[test]
fn exdeath_gains_life_and_transforms_with_six_permanent_cards() {
    let mut g = game2();
    let x = cast(
        &mut g,
        0,
        "Exdeath, Void Warlock // Neo Exdeath, Dimension's End",
        &[],
    );
    assert_eq!(life(&g)[0], 43);
    for _ in 0..5 {
        graveyard(&mut g, 0, "Plains");
    }
    graveyard(&mut g, 0, "Shock");
    turn_of(&mut g, 4, 1);
    assert!(!g.obj(x).transformed, "five permanent cards and an instant");
    graveyard(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 5, 0);
    advance(&mut g, |g| g.turn == 6);
    assert!(g.obj(x).transformed);
    let permanent_cards = g.players[0]
        .graveyard
        .iter()
        .filter(|&&c| {
            let t = g.def_of(c).types;
            t.land || t.creature || t.artifact || t.enchantment || t.planeswalker
        })
        .count() as i32;
    assert!(permanent_cards >= 6 && g.players[0].graveyard.len() as i32 > permanent_cards);
    assert_eq!(
        pt(&g, x),
        (permanent_cards, 3),
        "power: the permanent cards in your graveyard"
    );
    assert!(g.keywords(x).has(Keywords::TRAMPLE));
}

#[test]
fn break_under_pressure_hits_the_target_opponent_at_four_seats() {
    let mut g = game_n(4);
    let small = put(&mut g, 2, "Grizzly Bears");
    let big = put(&mut g, 2, "Serra Angel");
    let other = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Break Under Pressure");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(
        (zone(&g, small), zone(&g, big), zone(&g, other)),
        (Zone::Battlefield, Zone::Graveyard, Zone::Battlefield)
    );
    assert_eq!(life(&g), [42, 40, 40, 40]);
}

#[test]
fn heroes_hangout_patrol_night_and_date_night_at_four_seats() {
    let mut g = game_n(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Heroes' Hangout");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![o(a), o(b)]));
    for x in [a, b] {
        assert_eq!(pt(&g, x), (3, 2));
        assert!(g.keywords(x).has(Keywords::FIRST_STRIKE));
    }
    let (deep, top) = (library(&mut g, 0, "Lightning Bolt"), library(&mut g, 0, "Shock"));
    let c = hand(&mut g, 0, "Heroes' Hangout");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, |g| {
        assert!(can(g, Action::Pick(deep)) && can(g, Action::Pick(top)));
        Action::Pick(deep)
    });
    assert_eq!((zone(&g, deep), zone(&g, top)), (Zone::Exile, Zone::Exile));
    assert!(can(&g, Action::Cast(deep)) && !can(&g, Action::Cast(top)));
    turn_of(&mut g, 7, 0);
    assert!(can(&g, Action::Cast(deep)), "still, on your next turn");
    turn_of(&mut g, 8, 1);
    priority(&mut g, 0);
    assert!(!can(&g, Action::Cast(deep)));
}

#[test]
fn risky_research_surveils_draws_and_loses_life() {
    let mut g = game2();
    let n = hand_size(&g, 0);
    cast(&mut g, 0, "Risky Research", &[]);
    assert_eq!((hand_size(&g, 0), life(&g)[0]), (n + 2, 38));
}

#[test]
fn hydra_troopers_token_or_mill() {
    let mut g = game2();
    let lib = g.players[0].library.len();
    cast(&mut g, 0, "HYDRA Troopers", &[]);
    assert_eq!(g.players[0].library.len(), lib - 2, "milled two");
    assert!(tokens(&g, 0, "Villain").is_empty());
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Serra Angel");
    let lib = g.players[0].library.len();
    cast(&mut g, 0, "HYDRA Troopers", &[]);
    let v = tokens(&g, 0, "Villain");
    assert_eq!((v.len(), g.players[0].library.len()), (1, lib));
    assert!(g.obj(v[0]).tapped && g.keywords(v[0]).has(Keywords::MENACE));
    assert_eq!(pt(&g, v[0]), (2, 1));
}

#[test]
fn thoughtweft_charge_draws_if_a_creature_entered() {
    let mut g = game2();
    let x = put(&mut g, 1, "Grizzly Bears");
    let n = hand_size(&g, 0);
    cast(&mut g, 0, "Thoughtweft Charge", &[x]);
    assert_eq!((pt(&g, x), hand_size(&g, 0)), ((5, 5), n));
    cast(&mut g, 0, "Grizzly Bears", &[]);
    let n = hand_size(&g, 0);
    cast(&mut g, 0, "Thoughtweft Charge", &[x]);
    assert_eq!((pt(&g, x), hand_size(&g, 0)), ((8, 8), n + 1));
}

#[test]
fn restless_bloodseeker_makes_blood_and_transforms() {
    let mut g = game_n(4);
    let x = put(&mut g, 0, "Restless Bloodseeker // Bloodsoaked Reveler");
    advance(&mut g, |g| g.turn == 4);
    assert!(tokens(&g, 0, "Blood").is_empty(), "no life gained");
    turn_of(&mut g, 7, 0);
    cast(&mut g, 0, "Break Under Pressure", &[]);
    advance(&mut g, |g| g.turn == 8);
    assert_eq!(tokens(&g, 0, "Blood").len(), 1);
    turn_of(&mut g, 11, 0);
    cast(&mut g, 0, "Break Under Pressure", &[]);
    advance(&mut g, |g| g.turn == 12);
    turn_of(&mut g, 15, 0);
    let blood = tokens(&g, 0, "Blood");
    assert_eq!(blood.len(), 2);
    act(&mut g, Action::ActivateWith(x, 0, blood[0]));
    settle(&mut g);
    assert!(g.obj(x).transformed);
    assert!(tokens(&g, 0, "Blood").is_empty(), "both sacrificed");
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(life(&g), [46, 38, 38, 38]);
}

#[test]
fn toph_the_blind_bandit_earthbends_and_counts_land_counters() {
    let mut g = game2();
    let land = g.permanents(0).find(|&x| g.def_of(x).name == "Forest").unwrap();
    let t = cast(&mut g, 0, "Toph, the Blind Bandit", &[land]);
    assert_eq!(counters(&g, land), 2);
    assert_eq!(pt(&g, t), (2, 3));
}

#[test]
fn divert_disaster_counters_or_makes_a_lander() {
    for pays in [false, true] {
        let mut g = game2();
        let shock = hand(&mut g, 1, "Shock");
        priority(&mut g, 1);
        act(&mut g, Action::Cast(shock));
        act(&mut g, Action::Target(Target::Player(0)));
        priority(&mut g, 0);
        let c = hand(&mut g, 0, "Divert Disaster");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(o(shock)));
        let mut asked = None;
        run(&mut g, |g| {
            if matches!(g.decision, Some(Decision::MayPay { .. })) {
                asked = Some(g.pending);
                return if pays { Action::Yes } else { Action::No };
            }
            first(g)
        });
        assert_eq!(asked, Some(Pending::Decide(1)));
        assert_eq!(tokens(&g, 0, "Lander").len(), usize::from(pays));
        assert_eq!(life(&g)[0], if pays { 38 } else { 40 });
    }
}

#[test]
fn warmaker_gunship_deals_damage_per_artifact() {
    let mut g = game2();
    put(&mut g, 0, "Memnite");
    put(&mut g, 0, "Memnite");
    let angel = put(&mut g, 1, "Serra Angel");
    cast(&mut g, 0, "Warmaker Gunship", &[angel]);
    assert_eq!(g.obj(angel).damage, 3, "two Memnites and itself");
}

#[test]
fn root_manipulation_pumps_and_grants_an_attack_trigger() {
    let mut g = game2();
    let x = put(&mut g, 0, "Grizzly Bears");
    cast(&mut g, 0, "Root Manipulation", &[]);
    assert_eq!(pt(&g, x), (4, 4));
    assert!(g.keywords(x).has(Keywords::MENACE));
    let late = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(x, 1), (late, 1)]);
    assert_eq!(life(&g)[0], 41, "only the creature it gave the trigger to");
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, x), (2, 2));
}

#[test]
fn darkness_descends_puts_two_counters_on_each_creature() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Serra Angel"), put(&mut g, 1, "Serra Angel"));
    let bears = put(&mut g, 1, "Grizzly Bears");
    cast(&mut g, 0, "Darkness Descends", &[]);
    assert_eq!((pt(&g, a), pt(&g, b)), ((2, 2), (2, 2)));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

#[test]
fn hapatra_shrinks_one_creature_per_opponent_at_four_seats() {
    let mut g = game_n(4);
    graveyard(&mut g, 0, "Shock");
    graveyard(&mut g, 0, "Grizzly Bears");
    let mine = put(&mut g, 0, "Serra Angel");
    let angels: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Serra Angel")).collect();
    let spare = put(&mut g, 2, "Serra Angel");
    cast(&mut g, 0, "Hapatra, the Desert Fang", &angels);
    for &a in &angels {
        assert_eq!(
            pt(&g, a),
            (2, 2),
            "X = 2, the greatest mana value in your graveyard"
        );
    }
    assert_eq!((pt(&g, mine), pt(&g, spare)), ((4, 4), (4, 4)));
}

#[test]
fn tonberry_enters_stunned_and_has_its_knife_on_your_turn() {
    let mut g = game2();
    let x = cast(&mut g, 0, "Tonberry", &[]);
    assert!(g.obj(x).tapped);
    assert_eq!(g.obj(x).stun, 1);
    assert!(g.keywords(x).has(Keywords::FIRST_STRIKE) && g.keywords(x).has(Keywords::DEATHTOUCH));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(x).has(Keywords::FIRST_STRIKE) && !g.keywords(x).has(Keywords::DEATHTOUCH));
    assert!(g.obj(x).tapped, "the stun counter kept it tapped");
}

#[test]
fn loch_mare_removes_counters_to_draw_and_stun() {
    let mut g = game2();
    let x = cast(&mut g, 0, "Loch Mare", &[]);
    assert_eq!(pt(&g, x), (1, 2));
    let n = hand_size(&g, 0);
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!((pt(&g, x), hand_size(&g, 0)), ((2, 3), n + 1));
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(x, 1));
    run(&mut g, pick(vec![o(bears)]));
    assert_eq!(pt(&g, x), (4, 5));
    assert!(g.obj(bears).tapped);
    assert_eq!(g.obj(bears).stun, 1);
}
