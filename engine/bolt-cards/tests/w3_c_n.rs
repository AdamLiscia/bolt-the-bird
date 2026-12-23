//! Push 3 core, lane N: start your engines!, speed and max speed. Scripts in src/scripts/w3_c_n.rs, engine
//! in bolt-core/src/game/w3c_n.rs. Helpers copied from tests/w3_s18.rs.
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

#[test]
fn every_lane_w3_c_n_card_is_supported() {
    // Parked: none. (Speed isn't in the encoding: see the lane's report.)
    for name in bolt_cards::scripts::W3_C_N_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn t(id: ObjId) -> Vec<Target> {
    vec![Target::Object(id)]
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes to the declare attackers step, then attacks each `(creature, seat)`, stopping there.
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance_to_attacks(g);
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn advance_to_attacks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// `declare`, unblocked, answering with `f`, up to Main2.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    declare(g, attacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn murder(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
}

/// A modal trigger's mode `m`, then the targets, else the first action.
fn mode_then(m: u8, want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if can(g, Action::Mode(m)) {
            Action::Mode(m)
        } else {
            p(g)
        }
    }
}

/// Declines optional targets and questions.
fn none(g: &Game) -> Action {
    let l = g.legal_actions();
    for a in [Action::No, Action::PassPriority] {
        if l.contains(&a) {
            return a;
        }
    }
    panic!("nothing to decline: {l:?}")
}

fn crew_with(g: &mut Game, vehicle: ObjId, ability: usize, c: ObjId) {
    act(g, Action::ActivateWith(vehicle, ability, c));
    settle(g);
    assert!(g.obj(c).tapped);
    assert!(g.types_of(vehicle).creature && g.types_of(vehicle).artifact);
}

fn station_with(g: &mut Game, craft: ObjId, c: ObjId, n: i32) {
    act(g, Action::ActivateWith(craft, 0, c));
    settle(g);
    assert!(g.obj(c).tapped);
    assert_eq!(g.obj(craft).kind_counters, n);
}

/// To the end step of seat 0's turn, everything there resolved.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
}

// ---- this lane's helpers

fn speeds(g: &Game) -> Vec<u8> {
    (0..g.n_players()).map(|p| g.speed(p)).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| hand_len(g, p)).collect()
}

/// Shock to seat `q`'s face, cast by seat `by`, resolved with everything it triggers.
fn shock(g: &mut Game, by: usize, q: usize) {
    let c = hand(g, by, "Shock");
    cast_with(g, c, pick(vec![Target::Player(q)]));
}

/// A creature that came under its controller's control this turn.
fn fresh(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].since_turn = g.turn;
    id
}

/// Seat 0's main phase with only `lands` in play for it.
fn poor(lands: &[&str]) -> Game {
    let mut g = game_with(2, 0);
    for l in lands {
        put(&mut g, 0, l);
    }
    g
}

fn untapped_token(g: &Game, p: usize, name: &str) -> ObjId {
    let v = tokens(g, p, name);
    assert_eq!(v.len(), 1, "{name}");
    assert!(!g.obj(v[0]).tapped);
    v[0]
}

// ---- the mechanic

#[test]
fn only_this_lanes_cards_carry_its_pieces_and_a_game_without_them_never_turns_it_on() {
    let ours = bolt_cards::scripts::W3_C_N_SCRIPTED;
    for code in ["FDN", "TDM", "BLC", "CMD"] {
        for d in set(code).unwrap().defs.iter() {
            if !ours.contains(&d.name.as_str()) {
                assert_eq!(d.zones.w3c_n, Default::default(), "{}", d.name);
                assert!(
                    d.activated.iter().all(|a| !a.w3cn_creature_or_vehicle),
                    "{}",
                    d.name
                );
            }
        }
    }
    // Damage, life loss, draws and combat over some turns: the state stays untouched.
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    shock(&mut g, 0, 2);
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    attack(&mut g, &[(bear, 1)], first);
    turn_of(&mut g, 4, 1);
    shock(&mut g, 1, 0);
    assert!(!g.w3cn.on && !g.w3cn.max_any);
    assert_eq!(speeds(&g), vec![0; 4]);
    assert_eq!(life(&g), vec![38, 38, 38, 40]);
}

#[test]
fn speed_starts_at_one_and_rises_once_on_each_of_your_turns() {
    let mut g = game2();
    shock(&mut g, 0, 1);
    assert_eq!(speeds(&g), vec![0, 0], "no speed, so nothing increases it");
    let b = hand(&mut g, 0, "Burnout Bashtronaut");
    cast_with(&mut g, b, first);
    assert_eq!(speeds(&g), vec![1, 0]);
    // The increase is a triggered ability on the stack, controlled by the player.
    let c = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(life(&g)[1], 36);
    assert_eq!(speeds(&g), vec![1, 0], "still on the stack");
    assert_eq!(g.items.len(), 1);
    assert_eq!(g.items[0].controller, 0);
    settle(&mut g);
    assert_eq!(speeds(&g), vec![2, 0]);
    shock(&mut g, 0, 1);
    assert_eq!(speeds(&g), vec![2, 0], "once each turn");
    turn_of(&mut g, 4, 1);
    let theirs = hand(&mut g, 0, "Shock");
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    cast_with(&mut g, theirs, pick(vec![Target::Player(1)]));
    assert_eq!(speeds(&g), vec![2, 0], "only on your turn");
    turn_of(&mut g, 5, 0);
    shock(&mut g, 0, 0);
    assert_eq!(speeds(&g), vec![2, 0], "your own loss doesn't count");
    shock(&mut g, 0, 1);
    assert_eq!(speeds(&g), vec![3, 0]);
    turn_of(&mut g, 7, 0);
    shock(&mut g, 0, 1);
    assert_eq!(speeds(&g), vec![4, 0]);
    turn_of(&mut g, 9, 0);
    shock(&mut g, 0, 1);
    assert_eq!(speeds(&g), vec![4, 0], "4 is the most");
}

#[test]
fn speed_outlives_the_permanent_and_several_engines_are_one_speed() {
    let mut g = game2();
    let a = put(&mut g, 0, "Walking Sarcophagus");
    put(&mut g, 0, "Walking Sarcophagus");
    // On an opponent's turn (CR 702.179), their loss leaves it at 1.
    let mut h = g.clone();
    turn_of(&mut h, 4, 1);
    advance(&mut h, |h| h.pending == Pending::Priority(0));
    assert_eq!((h.turn, h.active, speeds(&h)), (4, 1, vec![1, 0]));
    let before = life(&h)[1];
    shock(&mut h, 0, 1);
    assert_eq!((h.active, life(&h)[1]), (1, before - 2));
    assert_eq!(speeds(&h), vec![1, 0], "not your turn");
    // On your own turn: speed is 1, from the state-based action, while Shock waits to resolve.
    let c = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(1)));
    assert_eq!(
        (g.active, g.items.len(), life(&g)[1]),
        (0, 1, 40),
        "Shock is on the stack"
    );
    assert_eq!(speeds(&g), vec![1, 0], "just before Shock resolves");
    settle(&mut g);
    assert_eq!((g.active, life(&g)[1]), (0, 38));
    assert_eq!(
        speeds(&g),
        vec![2, 0],
        "one trigger, whatever the number of engines"
    );
    shock(&mut g, 0, 1);
    assert_eq!((g.active, life(&g)[1]), (0, 36), "a second loss in the same turn");
    assert_eq!(speeds(&g), vec![2, 0], "once each turn");
    murder(&mut g, a);
    for x in named(&g, 0, "Walking Sarcophagus") {
        murder(&mut g, x);
    }
    assert_eq!(speeds(&g)[0], 2);
    turn_of(&mut g, 5, 0);
    shock(&mut g, 0, 1);
    assert_eq!(speeds(&g)[0], 3, "with no engine left");
}

#[test]
fn at_four_seats_each_player_has_their_own_speed_and_any_opponent_counts() {
    let mut g = multi(4);
    put(&mut g, 0, "Walking Sarcophagus");
    put(&mut g, 2, "Walking Sarcophagus");
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    turn_of(&mut g, 5, 2);
    assert_eq!(speeds(&g), vec![1, 0, 1, 0]);
    // Seat 2's turn: seat 0's loss raises seat 2's speed only.
    shock(&mut g, 2, 0);
    assert_eq!(speeds(&g), vec![1, 0, 2, 0]);
    shock(&mut g, 2, 1);
    assert_eq!(speeds(&g), vec![1, 0, 2, 0]);
    turn_of(&mut g, 7, 0);
    // An opponent's own payment is a loss of life too: any opponent, any reason.
    let gm = put(&mut g, 2, "Mana Confluence");
    advance(&mut g, |g| g.pending == Pending::Priority(2));
    let l = life(&g)[2];
    let tap = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::TapForMana(x, _) | Action::Activate(x, _) if *x == gm));
    if let Some(a) = tap {
        act(&mut g, a);
        settle(&mut g);
        assert_eq!(life(&g)[2], l - 1);
        assert_eq!(speeds(&g), vec![2, 0, 2, 0]);
    } else {
        // (Not offered on its own: a spell paid with it does the same.)
        shock(&mut g, 2, 3);
        assert_eq!(speeds(&g), vec![2, 0, 2, 0]);
    }
}

#[test]
fn several_opponents_losing_life_together_is_one_increase() {
    let mut g = multi(4);
    let f = put(&mut g, 0, "Far Fortune, End Boss");
    advance_to_attacks(&mut g);
    assert_eq!(speeds(&g)[0], 1);
    declare(&mut g, &[(f, 2)]);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
    assert_eq!(speeds(&g), vec![2, 0, 0, 0]);
}

#[test]
fn a_player_leaving_keeps_everyone_elses_speed() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Burnout Bashtronaut");
    put(&mut g, 1, "Walking Sarcophagus");
    g.set_speed(1, 4);
    g.set_speed(0, 3);
    let c = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(speeds(&g)[..2], [4, 4]);
    g.concede(1);
    assert!(g.keywords(b).has(Keywords::DOUBLE_STRIKE));
    assert_eq!(g.speed(0), 4);
    turn_of(&mut g, 4, 2); // seat 1 is skipped
    assert!(g.keywords(b).has(Keywords::DOUBLE_STRIKE));
    // The active player leaves with their speed trigger on the stack: it goes with them.
    put(&mut g, 2, "Walking Sarcophagus");
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    turn_of(&mut g, 7, 2);
    let c = hand(&mut g, 2, "Shock");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(3)));
    while g.items.iter().any(|i| i.kind == bolt_core::StackKind::Spell) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), 1);
    g.concede(2);
    assert!(g.items.is_empty() && !g.is_over());
    advance(&mut g, |g| g.active == 3 || g.active == 0);
    assert_eq!(g.speed(0), 4);
}

#[test]
fn a_copy_and_a_stolen_permanent_use_their_controllers_speed() {
    let mut g = multi(4);
    let stolen = put(&mut g, 2, "Burnout Bashtronaut");
    let cm = hand(&mut g, 0, "Control Magic");
    cast_with(&mut g, cm, pick(t(stolen)));
    assert_eq!(g.obj(stolen).controller, 0);
    assert_eq!(speeds(&g), vec![1, 0, 1, 0], "both have controlled it");
    g.set_speed(2, 4);
    assert!(!g.keywords(stolen).has(Keywords::DOUBLE_STRIKE));
    g.set_speed(0, 4);
    assert!(g.keywords(stolen).has(Keywords::DOUBLE_STRIKE));
    // A token copy of it has the abilities as well.
    let cc = hand(&mut g, 0, "Cackling Counterpart");
    cast_with(&mut g, cc, pick(t(stolen)));
    let copy = named(&g, 0, "Burnout Bashtronaut")
        .into_iter()
        .find(|&x| x != stolen)
        .expect("a copy");
    assert!(g.is_token(copy) && g.keywords(copy).has(Keywords::DOUBLE_STRIKE));
    g.set_speed(0, 3);
    assert!(!g.keywords(copy).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn losing_all_abilities_loses_both_halves() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Walking Sarcophagus");
    cast_with(&mut g, w, first);
    g.set_speed(0, 4);
    assert_eq!(pt(&g, w), (3, 3));
    let f = hand(&mut g, 0, "Witness Protection");
    cast_with(&mut g, f, pick(t(w)));
    assert_eq!(pt(&g, w), (1, 1), "a 1/1 with no max speed bonus");
}

#[test]
fn a_cloned_game_keeps_its_speed() {
    let mut g = game2();
    let w = put(&mut g, 0, "Walking Sarcophagus");
    g.set_speed(0, 3);
    let mut h = g.clone();
    shock(&mut h, 0, 1);
    assert_eq!((g.speed(0), h.speed(0)), (3, 4));
    assert_eq!((pt(&g, w), pt(&h, w)), ((2, 1), (3, 3)));
}

// ---- the cards

#[test]
fn aether_syphon_mills_each_opponent_two() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Aether Syphon");
    let lib = |g: &Game| (0..4).map(|p| g.players[p].library.len()).collect::<Vec<_>>();
    let (l, h) = (lib(&g), hands(&g));
    g.set_speed(0, 3);
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(lib(&g), vec![l[0] - 1, l[1], l[2], l[3]]);
    g.set_speed(0, 4);
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!(
        lib(&g),
        vec![l[0] - 3, l[1] - 4, l[2] - 4, l[3] - 4],
        "two for each card"
    );
    assert_eq!(hands(&g), vec![h[0] + 3, h[1], h[2], h[3]]);
}

#[test]
fn amonkhet_raceway_gives_haste() {
    let mut g = game2();
    let r = put(&mut g, 0, "Amonkhet Raceway");
    let b = fresh(&mut g, 0, "Grizzly Bears");
    g.set_speed(0, 3);
    assert!(!can(&g, Action::Activate(r, 0)));
    g.set_speed(0, 4);
    act(&mut g, Action::Activate(r, 0));
    run(&mut g, pick(t(b)));
    assert!(g.obj(r).tapped && g.keywords(b).has(Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(b).has(Keywords::HASTE));
}

#[test]
fn avishkar_raceway_loots() {
    let mut g = game2();
    let r = put(&mut g, 0, "Avishkar Raceway");
    let c = hand(&mut g, 0, "Shock");
    let n = hand_len(&g, 0);
    g.set_speed(0, 3);
    assert!(!can(&g, Action::ActivateWith(r, 0, c)));
    g.set_speed(0, 4);
    act(&mut g, Action::ActivateWith(r, 0, c));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);
    assert!(g.obj(r).tapped);
}

#[test]
fn burnout_bashtronaut_pumps_and_strikes_twice() {
    let mut g = game2();
    let b = put(&mut g, 0, "Burnout Bashtronaut");
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert_eq!(pt(&g, b), (2, 1));
    assert!(g.keywords(b).has(Keywords::MENACE));
    g.set_speed(0, 3);
    assert!(!g.keywords(b).has(Keywords::DOUBLE_STRIKE));
    g.set_speed(0, 4);
    attack(&mut g, &[(b, 1)], first);
    assert_eq!(life(&g), vec![40, 36]);
}

#[test]
fn embalmed_ascendant_drains_for_each_death_even_its_own() {
    let mut g = multi(4);
    let e = hand(&mut g, 0, "Embalmed Ascendant");
    cast_with(&mut g, e, first);
    let z = untapped_token(&g, 0, "Zombie");
    assert_eq!(pt(&g, z), (2, 2));
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    murder(&mut g, b);
    assert_eq!(life(&g), vec![40; 4], "not at max speed");
    g.set_speed(0, 4);
    murder(&mut g, theirs);
    assert_eq!(life(&g), vec![40; 4], "not yours");
    let mut g2 = g.clone();
    shock_creature(&mut g2, z);
    assert_eq!(life(&g2), vec![41, 39, 39, 39]);
    shock_creature(&mut g, e);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
}

fn shock_creature(g: &mut Game, x: ObjId) {
    let c = hand(g, 0, "Shock");
    cast_with(g, c, pick(t(x)));
}

#[test]
fn endrider_catalyzer_taps_for_two_red() {
    let mut g = poor(&[]);
    let c = put(&mut g, 0, "Endrider Catalyzer");
    let p = hand(&mut g, 0, "Goblin Piledriver");
    g.set_speed(0, 3);
    assert!(!can(&g, Action::Cast(p)));
    g.set_speed(0, 4);
    act(&mut g, Action::Cast(p));
    settle(&mut g);
    assert!(g.obj(c).tapped);
    assert_eq!(g.obj(p).zone, Zone::Battlefield);
    // Summoning sick, it can't tap.
    let mut g = poor(&[]);
    fresh(&mut g, 0, "Endrider Catalyzer");
    let p = hand(&mut g, 0, "Goblin Piledriver");
    g.set_speed(0, 4);
    assert!(!can(&g, Action::Cast(p)));
}

#[test]
fn endrider_spikespitter_exiles_a_card_to_play() {
    for (speed, exiled) in [(3, false), (4, true)] {
        let mut g = game2();
        put(&mut g, 0, "Endrider Spikespitter");
        let s = top(&mut g, 0, "Shock");
        g.set_speed(0, speed);
        turn_of(&mut g, 4, 1);
        assert_eq!(g.obj(s).zone, Zone::Library, "only your own upkeep");
        turn_of(&mut g, 5, 0);
        assert_eq!(g.obj(s).zone == Zone::Exile, exiled);
        if exiled {
            act(&mut g, Action::Cast(s));
            run(&mut g, pick(vec![Target::Player(1)]));
            assert_eq!(life(&g)[1], 38);
            let s = top(&mut g, 0, "Shock");
            turn_of(&mut g, 7, 0);
            assert_eq!(g.obj(s).zone, Zone::Exile);
            turn_of(&mut g, 8, 1);
            advance(&mut g, |g| g.pending == Pending::Priority(0));
            assert!(!can(&g, Action::Cast(s)), "only that turn");
        }
    }
}

#[test]
fn far_fortune_adds_one_to_damage_to_opponents_and_their_permanents() {
    let mut g = multi(4);
    put(&mut g, 0, "Far Fortune, End Boss");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.set_speed(0, 3);
    // The attack trigger's 1 damage each brings max speed before combat damage: 2 + 1.
    attack(&mut g, &[(b, 2)], first);
    assert_eq!(life(&g), vec![40, 39, 36, 39]);
    assert_eq!(g.speed(0), 4);
    shock(&mut g, 0, 3);
    shock(&mut g, 0, 0);
    assert_eq!(life(&g), vec![38, 39, 36, 36], "3 to an opponent, 2 to yourself");
    let theirs = put(&mut g, 1, "Endrider Spikespitter"); // 3/4
    let mine = put(&mut g, 0, "Risen Necroregent");
    shock_creature(&mut g, theirs);
    shock_creature(&mut g, mine);
    assert_eq!((g.obj(theirs).damage, g.obj(mine).damage), (3, 2));
    // Others' damage isn't changed.
    turn_of(&mut g, 4, 1);
    shock(&mut g, 1, 2);
    assert_eq!(life(&g)[2], 34);
}

#[test]
fn gas_guzzler_sacrifices_another_creature_or_vehicle() {
    let mut g = game2();
    let gg = hand(&mut g, 0, "Gas Guzzler");
    cast_with(&mut g, gg, first);
    assert!(g.obj(gg).tapped, "enters tapped");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.set_speed(0, 3);
    assert!(!can(&g, Action::ActivateWith(gg, 0, bear)));
    g.set_speed(0, 4);
    for (x, ok) in [
        (bear, true),
        (copter, true),
        (ring, false),
        (gg, false),
        (theirs, false),
    ] {
        assert_eq!(can(&g, Action::ActivateWith(gg, 0, x)), ok, "{x:?}");
    }
    let n = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(gg, 0, copter));
    settle(&mut g);
    assert_eq!(g.obj(copter).zone, Zone::Graveyard);
    act(&mut g, Action::ActivateWith(gg, 0, bear));
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 2);
}

#[test]
fn gastal_raider_takes_an_instant_or_sorcery() {
    let mut g = multi(4);
    let cards: Vec<ObjId> = ["Shock", "Divination", "Grizzly Bears", "Sol Ring", "Plains"]
        .iter()
        .map(|n| hand(&mut g, 2, n))
        .collect();
    let r = hand(&mut g, 0, "Gastal Raider");
    act(&mut g, Action::Cast(r));
    let before = hands(&g);
    // Decision::W3cNPickDiscard: exactly those two, and each answer is taken.
    let mut asked = 0;
    run(&mut g, |g| match g.pending {
        Pending::Decide(p) => {
            asked += 1;
            assert_eq!(p, 0, "the Raider's controller chooses");
            assert_eq!(g.decision, Some(Decision::W3cNPickDiscard { victim: 2 }));
            let l = g.legal_actions();
            assert_eq!(l, vec![Action::Pick(cards[0]), Action::Pick(cards[1])]);
            for &a in &l {
                let mut h = g.clone();
                act(&mut h, a);
                let Action::Pick(c) = a else { panic!() };
                assert_eq!(h.obj(c).zone, Zone::Graveyard);
            }
            l[1]
        }
        _ => {
            let l = g.legal_actions();
            assert!(!l.contains(&Action::Target(Target::Player(0))), "an opponent");
            Action::Target(Target::Player(2))
        }
    });
    assert_eq!(asked, 1);
    assert_eq!(g.obj(cards[1]).zone, Zone::Graveyard);
    assert_eq!(hands(&g), vec![before[0], before[1], before[2] - 1, before[3]]);
    // Nothing to choose: no question.
    let mut g = game2();
    let r = hand(&mut g, 0, "Gastal Raider");
    act(&mut g, Action::Cast(r));
    run(&mut g, |g| {
        assert!(!matches!(g.pending, Pending::Decide(_)));
        first(g)
    });
    assert_eq!(pt(&g, r), (2, 1));
    g.set_speed(0, 4);
    assert_eq!(pt(&g, r), (3, 2));
    assert!(g.keywords(r).has(Keywords::MENACE));
}

#[test]
fn gastal_thrillseeker_drains_one_opponent() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Gastal Thrillseeker");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![41, 40, 39, 40]);
    assert_eq!(g.speed(0), 2, "the engines started first");
    assert!(!g.keywords(c).has(Keywords::HASTE));
    g.set_speed(0, 4);
    assert!(g.keywords(c).has(Keywords::DEATHTOUCH) && g.keywords(c).has(Keywords::HASTE));
}

#[test]
fn the_surveyors_draw_from_the_graveyard_at_max_speed() {
    for (name, n) in [
        ("Glitch Ghost Surveyor", 0),
        ("Goblin Surveyor", 0),
        ("Leonin Surveyor", 0),
        ("Loxodon Surveyor", 0),
        ("Mutant Surveyor", 1),
    ] {
        let mut g = game2();
        let c = graveyard(&mut g, 0, name);
        let alive = put(&mut g, 0, name);
        g.set_speed(0, 3);
        g.set_speed(1, 4);
        assert!(!can(&g, Action::Activate(c, n)), "{name} at speed 3");
        g.set_speed(0, 4);
        assert!(
            !can(&g, Action::Activate(alive, n)),
            "{name}: from the graveyard only"
        );
        let h = hand_len(&g, 0);
        act(&mut g, Action::Activate(c, n));
        assert_eq!(g.obj(c).zone, Zone::Exile);
        // Its speed can drop while the ability waits: it still resolves.
        g.set_speed(0, 3);
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), h + 1, "{name}");
    }
}

#[test]
fn leonin_surveyor_strikes_first_on_your_turn_and_mutant_surveyor_pumps() {
    let mut g = game2();
    let l = put(&mut g, 0, "Leonin Surveyor");
    let m = put(&mut g, 0, "Mutant Surveyor");
    assert!(g.keywords(l).has(Keywords::FIRST_STRIKE));
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(pt(&g, m), (3, 4));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(l).has(Keywords::FIRST_STRIKE));
    assert_eq!(pt(&g, m), (2, 3));
}

#[test]
fn hazoret_fights_only_at_max_speed() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hazoret, Godseeker");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let big = put(&mut g, 0, "Endrider Spikespitter");
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, |g| {
        let o = object_targets(g);
        assert!(o.contains(&bear) && !o.contains(&big));
        Action::Target(Target::Object(bear))
    });
    assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
    g.set_speed(0, 3);
    let mut g = game2();
    let h = put(&mut g, 0, "Hazoret, Godseeker");
    let mine = put(&mut g, 1, "Hazoret, Godseeker");
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.set_speed(0, 3);
    advance_to_attacks(&mut g);
    assert!(!can(&g, Action::Attack(h)));
    g.set_speed(0, 4);
    assert!(can(&g, Action::Attack(h)));
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        if g.step != Step::DeclareAttackers && g.step != Step::DeclareBlockers {
            break;
        }
        act(&mut g, Action::PassPriority);
    }
    let block = Action::Block {
        blocker: mine,
        attacker: bear,
    };
    assert!(!matches!(g.pending, Pending::DeclareBlockers(_)) || !can(&g, block));
    // With max speed for the defender it may.
    let mut g = game2();
    let mine = put(&mut g, 1, "Hazoret, Godseeker");
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.set_speed(1, 4);
    declare(&mut g, &[(bear, 1)]);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let block = Action::Block {
        blocker: mine,
        attacker: bear,
    };
    assert!(can(&g, block));
}

#[test]
fn hour_of_victory_tutors_as_a_sorcery() {
    let mut g = game2();
    let e = hand(&mut g, 0, "Hour of Victory");
    cast_with(&mut g, e, first);
    untapped_token(&g, 0, "Zombie");
    let want = g.add_card(0, cid("Murder"), Zone::Library);
    g.set_speed(0, 3);
    assert!(!can(&g, Action::Activate(e, 0)));
    g.set_speed(0, 4);
    act(&mut g, Action::Activate(e, 0));
    assert_eq!(g.obj(e).zone, Zone::Graveyard);
    run(&mut g, |g| {
        assert!(can(g, Action::Pick(want)));
        Action::Pick(want)
    });
    assert_eq!(g.obj(want).zone, Zone::Hand);
    // Not at instant speed.
    let mut g = game2();
    let e = put(&mut g, 0, "Hour of Victory");
    g.set_speed(0, 4);
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert!(!can(&g, Action::Activate(e, 0)));
}

#[test]
fn howlsquad_heavys_goblin_must_attack() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Howlsquad Heavy");
    let p = fresh(&mut g, 0, "Goblin Piledriver");
    assert!(g.keywords(p).has(Keywords::HASTE) && !g.keywords(h).has(Keywords::HASTE));
    advance_to_attacks(&mut g);
    let gob = untapped_token(&g, 0, "Goblin");
    assert_eq!(pt(&g, gob), (1, 1));
    assert_eq!(g.colors_of(gob), [false, false, false, true, false]);
    assert!(!can(&g, Action::FinishAttacks), "that token attacks if able");
    act(&mut g, Action::AttackPlayer(gob, 2));
    assert!(can(&g, Action::FinishAttacks), "the others needn't");
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    // Only that combat: next turn it stays home, and the new token has to go.
    turn_of(&mut g, 4, 1);
    turn_of(&mut g, 7, 0);
    advance_to_attacks(&mut g);
    let new = *tokens(&g, 0, "Goblin")
        .iter()
        .find(|&&x| x != gob)
        .expect("a second");
    assert!(!can(&g, Action::FinishAttacks));
    act(&mut g, Action::AttackPlayer(new, 1));
    assert!(can(&g, Action::FinishAttacks));
}

#[test]
fn howlsquad_heavy_taps_for_each_goblin() {
    let mut g = poor(&[]);
    let h = put(&mut g, 0, "Howlsquad Heavy");
    for _ in 0..2 {
        put(&mut g, 0, "Goblin Piledriver");
    }
    put(&mut g, 1, "Goblin Piledriver");
    let (three, four) = (
        hand(&mut g, 0, "Howlsquad Heavy"),
        hand(&mut g, 0, "Endrider Spikespitter"),
    );
    g.set_speed(0, 3);
    assert!(!can(&g, Action::Cast(three)));
    g.set_speed(0, 4);
    assert!(
        can(&g, Action::Cast(three)) && !can(&g, Action::Cast(four)),
        "three Goblins: {{R}}{{R}}{{R}}"
    );
    act(&mut g, Action::Cast(three));
    settle(&mut g);
    assert!(g.obj(h).tapped);
}

#[test]
fn kickoff_celebrations_rummages_then_gives_haste() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Shock");
    let k = hand(&mut g, 0, "Kickoff Celebrations");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(k));
    run(&mut g, |g| {
        assert!(can(g, Action::No) && can(g, Action::Discard(c)));
        Action::Discard(c)
    });
    assert_eq!(hand_len(&g, 0), n - 2 + 2);
    let bear = fresh(&mut g, 0, "Grizzly Bears");
    let copter = fresh(&mut g, 0, "Smuggler's Copter");
    let theirs = fresh(&mut g, 1, "Grizzly Bears");
    g.set_speed(0, 3);
    assert!(!can(&g, Action::Activate(k, 0)));
    g.set_speed(0, 4);
    act(&mut g, Action::Activate(k, 0));
    settle(&mut g);
    assert_eq!(g.obj(k).zone, Zone::Graveyard);
    for (x, has) in [(bear, true), (copter, true), (theirs, false)] {
        assert_eq!(g.keywords(x).has(Keywords::HASTE), has);
    }
    let late = fresh(&mut g, 0, "Grizzly Bears");
    assert!(
        !g.keywords(late).has(Keywords::HASTE),
        "only those there as it resolved"
    );
    // Declined: nothing drawn.
    let mut g = game2();
    let k = hand(&mut g, 0, "Kickoff Celebrations");
    let n = hand_len(&g, 0);
    cast_with(&mut g, k, no_or_first);
    assert_eq!(hand_len(&g, 0), n - 1);
}

#[test]
fn lightwheel_enhancements_rides_and_comes_back() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    let ring = put(&mut g, 0, "Sol Ring");
    let e = hand(&mut g, 0, "Lightwheel Enhancements");
    act(&mut g, Action::Cast(e));
    run(&mut g, |g| {
        let o = object_targets(g);
        assert!(o.contains(&bear) && o.contains(&copter) && !o.contains(&ring));
        Action::Target(Target::Object(copter))
    });
    assert_eq!(
        g.obj(e).attached_to.map(|a| a.0),
        Some(copter),
        "stays on a Vehicle"
    );
    assert_eq!(g.speed(0), 1);
    assert!(g.keywords(copter).has(Keywords::VIGILANCE));
    assert_eq!(pt(&g, copter), (4, 4));
    // On something that's neither, it goes to the graveyard.
    let zcc = g.obj(ring).zcc;
    g.objects[e.0 as usize].attached_to = Some((ring, zcc));
    shock(&mut g, 0, 0);
    assert_eq!(g.obj(e).zone, Zone::Graveyard);
    g.set_speed(0, 3);
    assert!(!can(&g, Action::Cast(e)));
    g.set_speed(0, 4);
    act(&mut g, Action::Cast(e));
    run(&mut g, pick(t(bear)));
    assert_eq!(g.obj(e).zone, Zone::Battlefield);
    assert_eq!(pt(&g, bear), (3, 3));
    // It isn't exiled afterwards: it can be cast again.
    murder(&mut g, bear);
    assert_eq!(g.obj(e).zone, Zone::Graveyard);
    assert!(can(&g, Action::Cast(e)));
}

#[test]
fn mendicant_core_copies_artifact_spells_for_one() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mendicant Core, Guidelight");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 1, "Sol Ring");
    assert_eq!(pt(&g, m), (2, 3));
    g.set_speed(0, 3);
    let a = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, a, |_| panic!("no question below max speed"));
    g.set_speed(0, 4);
    let a = hand(&mut g, 0, "Memnite");
    act(&mut g, Action::Cast(a));
    let mut asked = 0;
    run(&mut g, |g| {
        asked += 1;
        assert!(can(g, Action::Yes) && can(g, Action::No));
        Action::Yes
    });
    assert_eq!((asked, tokens(&g, 0, "Memnite").len()), (1, 1));
    assert_eq!(
        pt(&g, m),
        (5, 3),
        "the Core, the Ring, two Memnites and the token"
    );
    let a = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, a, no_or_first);
    assert_eq!(tokens(&g, 0, "Memnite").len(), 1, "declined");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, |_| panic!("not an artifact"));
}

#[test]
fn momentum_breaker_takes_a_ride_from_each_opponent_or_a_card() {
    let mut g = multi(4);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let copter = put(&mut g, 1, "Smuggler's Copter");
    put(&mut g, 2, "Sol Ring");
    let only = put(&mut g, 3, "Smuggler's Copter");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 2, "Shock");
    let m = hand(&mut g, 0, "Momentum Breaker");
    act(&mut g, Action::Cast(m));
    let h = hands(&g);
    let mut asked = Vec::new();
    run(&mut g, |g| {
        let Pending::Decide(p) = g.pending else {
            panic!("{:?}", g.pending)
        };
        asked.push(p);
        let l = g.legal_actions();
        match p {
            1 => {
                assert_eq!(l, vec![Action::Pick(bear), Action::Pick(copter)]);
                Action::Pick(copter)
            }
            2 => {
                assert_eq!(g.obj(only).zone, Zone::Graveyard, "the discards come after");
                assert!(!l.contains(&Action::No));
                Action::Discard(c)
            }
            _ => panic!("seat {p} asked"),
        }
    });
    assert_eq!(asked, vec![1, 2]);
    assert_eq!(
        (g.obj(copter).zone, g.obj(c).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(
        (g.obj(bear).zone, g.obj(mine).zone),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert_eq!(hands(&g), vec![h[0], h[1], h[2] - 1, h[3]]);
    g.set_speed(0, 3);
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![43, 40, 40, 40]);
}

#[test]
fn muraganda_raceway_taps_for_two() {
    let mut g = poor(&["Muraganda Raceway"]);
    let r = named(&g, 0, "Muraganda Raceway")[0];
    let w = hand(&mut g, 0, "Walking Sarcophagus");
    g.set_speed(0, 3);
    assert!(!can(&g, Action::Cast(w)));
    g.set_speed(0, 4);
    assert!(can(&g, Action::Cast(w)));
    // The first ability is still a choice.
    let mut h = g.clone();
    act(&mut h, Action::Activate(r, 0));
    settle(&mut h);
    assert_eq!(h.players[0].pool.len(), 1);
    act(&mut g, Action::Cast(w));
    settle(&mut g);
    assert_eq!(g.obj(w).zone, Zone::Battlefield);
}

#[test]
fn nesting_bot_leaves_a_servo() {
    let mut g = game2();
    let n = put(&mut g, 0, "Nesting Bot");
    assert_eq!(pt(&g, n), (1, 1));
    g.set_speed(0, 4);
    assert_eq!(pt(&g, n), (2, 1));
    murder(&mut g, n);
    let s = untapped_token(&g, 0, "Servo");
    assert_eq!(pt(&g, s), (1, 1));
    assert!(g.types_of(s).artifact && g.types_of(s).creature);
    assert_eq!(g.colors_of(s), [false; 5]);
}

#[test]
fn outpace_oblivion_hits_each_player_without_max_speed() {
    let mut g = multi(4);
    let b = put(&mut g, 2, "Endrider Spikespitter");
    let o = hand(&mut g, 0, "Outpace Oblivion");
    cast_with(&mut g, o, pick(t(b)));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    g.set_speed(2, 4);
    g.set_speed(1, 3);
    let mut h = g.clone();
    act(&mut g, Action::Activate(o, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![38, 38, 40, 38]);
    h.set_speed(0, 4);
    act(&mut h, Action::Activate(o, 0));
    settle(&mut h);
    assert_eq!(life(&h), vec![40, 38, 40, 38]);
    // Up to one target.
    let mut g = game2();
    let mine = put(&mut g, 0, "Endrider Spikespitter");
    let o = hand(&mut g, 0, "Outpace Oblivion");
    cast_with(&mut g, o, none);
    assert_eq!(g.obj(mine).damage, 0);
}

#[test]
fn perilous_snare_exiles_and_adds_counters() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Sol Ring");
    let s = hand(&mut g, 0, "Perilous Snare");
    cast_with(&mut g, s, pick(t(theirs)));
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    let s2 = put(&mut g, 0, "Perilous Snare");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let his = put(&mut g, 1, "Grizzly Bears");
    g.set_speed(0, 3);
    assert!(!can(&g, Action::Activate(s2, 0)));
    g.set_speed(0, 4);
    act(&mut g, Action::Activate(s2, 0));
    run(&mut g, |g| {
        let o = object_targets(g);
        assert!(o.contains(&bear) && o.contains(&copter) && !o.contains(&ring) && !o.contains(&his));
        Action::Target(Target::Object(copter))
    });
    assert_eq!(counters(&g, copter), 1);
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert!(!can(&g, Action::Activate(s2, 0)), "sorcery speed");
}

/// The card comes back when the Snare leaves, to its owner, not to the player it was taken from.
#[test]
fn perilous_snare_gives_the_card_back_to_its_owner() {
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    let cm = hand(&mut g, 1, "Control Magic");
    cast_with(&mut g, cm, pick(t(bear)));
    assert_eq!((g.obj(bear).owner, g.obj(bear).controller), (2, 1));
    turn_of(&mut g, 7, 0);
    let s = hand(&mut g, 0, "Perilous Snare");
    cast_with(&mut g, s, pick(t(bear)));
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    assert_eq!(g.obj(cm).zone, Zone::Graveyard, "it enchanted nothing");
    let p = hand(&mut g, 0, "Putrefy");
    cast_with(&mut g, p, pick(t(s)));
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    assert_eq!(
        (g.obj(bear).owner, g.obj(bear).controller),
        (2, 2),
        "its owner's control"
    );
}

#[test]
fn point_the_way_finds_as_many_basics_as_your_speed() {
    for (speed, stop, found) in [(3, false, 3), (3, true, 1), (1, false, 1)] {
        let mut g = game2();
        let p = put(&mut g, 0, "Point the Way");
        g.set_speed(0, speed);
        let before = named(&g, 0, "Plains");
        act(&mut g, Action::Activate(p, 0));
        let mut picks = 0;
        run(&mut g, |g| {
            if stop && picks == 1 {
                return Action::No;
            }
            picks += 1;
            first(g)
        });
        let new: Vec<ObjId> = named(&g, 0, "Plains")
            .into_iter()
            .filter(|x| !before.contains(x))
            .collect();
        assert_eq!(new.len(), found, "speed {speed}");
        assert!(new.iter().all(|&x| g.obj(x).tapped));
        assert_eq!(g.obj(p).zone, Zone::Graveyard);
    }
}

#[test]
fn pride_of_the_road_gives_double_strike_at_combat() {
    let mut g = game2();
    put(&mut g, 0, "Pride of the Road");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let mut h = g.clone();
    advance_to_attacks(&mut h);
    assert!(!h.keywords(bear).has(Keywords::DOUBLE_STRIKE));
    g.set_speed(0, 4);
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    let o = object_targets(&g);
    assert!(o.contains(&bear) && o.contains(&copter) && !o.contains(&theirs));
    act(&mut g, Action::Target(Target::Object(bear)));
    attack(&mut g, &[(bear, 1)], first);
    assert_eq!(life(&g)[1], 36);
}

#[test]
fn racers_scoreboard_draws_and_discounts() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Racers' Scoreboard");
    let n = hand_len(&g, 0);
    cast_with(&mut g, r, first);
    assert_eq!(hand_len(&g, 0), n - 1 + 2 - 1);
    let mut g = poor(&["Forest"]);
    put(&mut g, 0, "Racers' Scoreboard");
    let b = hand(&mut g, 0, "Grizzly Bears");
    g.set_speed(0, 3);
    assert!(!can(&g, Action::Cast(b)));
    g.set_speed(0, 4);
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
}

#[test]
fn risen_necroregent_raises_a_zombie_each_end_step() {
    let mut g = game2();
    put(&mut g, 0, "Risen Necroregent");
    g.set_speed(0, 3);
    let mut h = g.clone();
    turn_of(&mut h, 4, 1);
    assert!(tokens(&h, 0, "Zombie").is_empty());
    g.set_speed(0, 4);
    turn_of(&mut g, 4, 1);
    untapped_token(&g, 0, "Zombie");
    turn_of(&mut g, 5, 0);
    untapped_token(&g, 0, "Zombie"); // not at the opponent's
}

#[test]
fn samut_counts_your_speed() {
    let mut g = multi(4);
    let s = hand(&mut g, 0, "Samut, the Driving Force");
    cast_with(&mut g, s, first);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    assert_eq!(
        (pt(&g, s), pt(&g, bear), pt(&g, theirs)),
        ((4, 5), (3, 2), (2, 2))
    );
    g.set_speed(2, 4);
    g.set_speed(0, 3);
    assert_eq!(
        (pt(&g, s), pt(&g, bear), pt(&g, theirs)),
        ((4, 5), (5, 2), (2, 2))
    );
    let mut g = poor(&["Island"]);
    put(&mut g, 0, "Samut, the Driving Force");
    let d = hand(&mut g, 0, "Divination");
    let c = hand(&mut g, 0, "Glitch Ghost Surveyor");
    g.set_speed(0, 1);
    assert!(!can(&g, Action::Cast(d)));
    g.set_speed(0, 2);
    assert!(can(&g, Action::Cast(d)));
    assert!(!can(&g, Action::Cast(c)), "a creature spell costs the same");
    g.set_speed(0, 4);
    assert!(can(&g, Action::Cast(d)), "never below its {{U}}");
}

#[test]
fn slick_imitator_copies_your_spell() {
    let mut g = multi(4);
    let i = put(&mut g, 0, "Slick Imitator");
    g.set_speed(0, 4);
    assert!(!can(&g, Action::Activate(i, 0)), "no spell to copy");
    let c = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::Activate(i, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        for a in [
            Action::Target(Target::Object(c)),
            Action::Target(Target::Player(2)),
            Action::Yes,
        ] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(g.obj(i).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 38, 38, 40], "the copy's new target is seat 2");
    // A permanent spell's copy becomes a token.
    let mut g = game2();
    let i = put(&mut g, 0, "Slick Imitator");
    g.set_speed(0, 4);
    let b = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Activate(i, 0));
    run(&mut g, pick(t(b)));
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 2);
}

#[test]
fn spikeshell_harrier_slows_the_fastest_player() {
    for (start, end) in [
        ([1, 2, 3, 0], [1, 2, 2, 0]),
        ([1, 3, 3, 0], [1, 3, 3, 0]),
        ([3, 0, 3, 0], [3, 0, 3, 0]),
        ([0, 0, 1, 0], [0, 0, 1, 0]),
        ([0, 0, 0, 0], [0, 0, 0, 0]),
        ([3, 3, 4, 3], [3, 3, 3, 3]),
    ] {
        let mut g = multi(4);
        let copter = put(&mut g, 2, "Smuggler's Copter");
        let ring = put(&mut g, 2, "Sol Ring");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let s = hand(&mut g, 0, "Spikeshell Harrier");
        for (p, &n) in start.iter().enumerate() {
            g.set_speed(p, n);
        }
        act(&mut g, Action::Cast(s));
        run(&mut g, |g| {
            let o = object_targets(g);
            assert!(o.contains(&copter) && !o.contains(&ring) && !o.contains(&mine));
            Action::Target(Target::Object(copter))
        });
        assert_eq!(g.obj(copter).zone, Zone::Hand);
        assert_eq!(speeds(&g), end.to_vec(), "from {start:?}");
    }
    // Without "Start your engines!", it gives nobody speed.
    assert!(
        !set("CMD").unwrap().defs[cid("Spikeshell Harrier")]
            .zones
            .w3c_n
            .start_engines
    );
}

#[test]
fn starting_column_makes_mana_and_loots_away() {
    let mut g = poor(&[]);
    let s = put(&mut g, 0, "Starting Column");
    let c = hand(&mut g, 0, "Shock");
    assert!(can(&g, Action::Cast(c)), "any color");
    g.set_speed(0, 3);
    assert!(!can(&g, Action::Activate(s, 0)));
    g.set_speed(0, 4);
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, |g| {
        assert!(can(g, Action::Discard(c)));
        Action::Discard(c)
    });
    assert_eq!((g.obj(s).zone, g.obj(c).zone), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn streaking_oilgorger_swiftwing_assailant_and_walking_sarcophagus_improve() {
    let mut g = game2();
    let o = put(&mut g, 0, "Streaking Oilgorger");
    let s = put(&mut g, 0, "Swiftwing Assailant");
    let w = put(&mut g, 0, "Walking Sarcophagus");
    g.set_speed(0, 3);
    assert!(!g.keywords(o).has(Keywords::LIFELINK) && !g.keywords(s).has(Keywords::VIGILANCE));
    assert_eq!((pt(&g, s), pt(&g, w)), ((3, 3), (2, 1)));
    g.set_speed(0, 4);
    assert!(g.keywords(o).has(Keywords::LIFELINK) && g.keywords(s).has(Keywords::VIGILANCE));
    assert_eq!((pt(&g, s), pt(&g, w)), ((3, 4), (3, 3)));
    attack(&mut g, &[(o, 1), (s, 1)], first);
    assert_eq!(life(&g), vec![43, 34]);
    assert!(g.obj(o).tapped && !g.obj(s).tapped);
}

#[test]
fn the_speed_demon_draws_and_pays_your_speed() {
    let mut g = game2();
    put(&mut g, 0, "The Speed Demon");
    g.set_speed(0, 3);
    let n = hand_len(&g, 0);
    end_step(&mut g);
    assert_eq!((hand_len(&g, 0), life(&g)), (n + 3, vec![37, 40]));
    turn_of(&mut g, 4, 1);
    let l = life(&g);
    turn_of(&mut g, 5, 0);
    assert_eq!(life(&g), l, "your end step only");
}

#[test]
fn vnwxt_draws_two_instead() {
    let mut g = game2();
    put(&mut g, 0, "Vnwxt, Verbose Host");
    let d = hand(&mut g, 0, "Divination");
    let n = hand_len(&g, 0);
    g.set_speed(0, 3);
    let mut h = g.clone();
    cast_with(&mut h, d, first);
    assert_eq!(hand_len(&h, 0), n - 1 + 2);
    g.set_speed(0, 4);
    cast_with(&mut g, d, first);
    assert_eq!(hand_len(&g, 0), n - 1 + 4);
    let (mine, theirs) = (hand_len(&g, 0), hand_len(&g, 1));
    turn_of(&mut g, 4, 1);
    assert_eq!(
        (hand_len(&g, 0), hand_len(&g, 1)),
        (mine, theirs + 1),
        "no maximum hand size"
    );
    turn_of(&mut g, 5, 0);
    assert_eq!(hand_len(&g, 0), mine + 2, "the draw step's too");
}

/// Each of the two draws may be dredged; those declined aren't doubled again.
#[test]
fn vnwxts_two_draws_each_face_dredge() {
    let mut g = game2();
    put(&mut g, 0, "Vnwxt, Verbose Host");
    let loam = graveyard(&mut g, 0, "Life from the Loam");
    g.set_speed(0, 4);
    let d = hand(&mut g, 0, "Divination");
    let (n, lib) = (hand_len(&g, 0), g.players[0].library.len());
    let mut h = g.clone();
    let mut asked = 0;
    cast_with(&mut h, d, |g| {
        asked += 1;
        assert!(can(g, Action::Pick(loam)));
        Action::No
    });
    assert_eq!((asked, hand_len(&h, 0)), (4, n - 1 + 4));
    // The draw step: no to the first, then dredge the second.
    turn_of(&mut g, 4, 1);
    let n = hand_len(&g, 0);
    let mut asked = 0;
    let mut guard = 0;
    while (g.turn, g.step) != (5, Step::Main1) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ if matches!(g.decision, Some(Decision::Dredge { .. })) => {
                asked += 1;
                if asked == 1 {
                    Action::No
                } else {
                    Action::Pick(loam)
                }
            }
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(asked, 2);
    assert_eq!(hand_len(&g, 0), n + 2, "a card and Life from the Loam");
    assert_eq!(g.players[0].library.len(), lib - 1 - 3);
    assert_eq!(g.obj(loam).zone, Zone::Hand);
}

/// A draw outside a resolution and the draw step (Arcane Denial's, at the next upkeep): Vnwxt doubles
/// it, and its draws are offered dredge exactly as often as ordinary ones there.
#[test]
fn vnwxt_doubles_an_upkeep_draw_and_dredge_is_offered_as_for_ordinary_draws() {
    let run_at = |speed: u8| {
        let mut g = game2();
        put(&mut g, 0, "Vnwxt, Verbose Host"); // in both games: no maximum hand size
        graveyard(&mut g, 0, "Life from the Loam");
        g.set_speed(0, speed);
        let c = hand(&mut g, 0, "Shock");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Player(1)));
        let d = hand(&mut g, 0, "Arcane Denial");
        cast_with(&mut g, d, pick(t(c)));
        assert_eq!(life(&g)[1], 40, "countered");
        let n = hand_len(&g, 0);
        let (mut offers, mut guard) = (0, 0);
        while (g.turn, g.step) != (4, Step::Main1) {
            guard += 1;
            assert!(guard < 200, "stuck at {:?}", g.pending);
            let a = match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ if matches!(g.decision, Some(Decision::Dredge { .. })) => {
                    offers += 1;
                    Action::No
                }
                _ => first(&g),
            };
            act(&mut g, a);
        }
        (hand_len(&g, 0) - n, offers)
    };
    let (ordinary, offered) = run_at(3);
    assert!(ordinary > 0, "Arcane Denial's own draw");
    assert_eq!(run_at(4), (2 * ordinary, 2 * offered));
}

#[test]
fn zahur_raises_your_nontoken_dead() {
    let mut g = game2();
    let z = put(&mut g, 0, "Zahur, Glory's Past");
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    g.set_speed(0, 3);
    assert!(!can(&g, Action::ActivateWith(z, 0, z)), "another creature");
    let mut surveils = 0;
    act(&mut g, Action::ActivateWith(z, 0, a));
    run(&mut g, |g| {
        surveils += usize::from(matches!(g.decision, Some(Decision::Surveil { .. })));
        first(g)
    });
    assert!(surveils > 0);
    assert!(tokens(&g, 0, "Zombie").is_empty());
    assert!(!can(&g, Action::ActivateWith(z, 0, b)), "once each turn");
    g.set_speed(0, 4);
    murder(&mut g, b);
    let v = tokens(&g, 0, "Zombie");
    assert_eq!(v.len(), 1);
    assert!(g.obj(v[0]).tapped);
    shock_creature(&mut g, v[0]);
    assert!(tokens(&g, 0, "Zombie").is_empty(), "a token");
    shock_creature(&mut g, z);
    assert_eq!(g.obj(z).zone, Zone::Graveyard);
    assert_eq!(
        tokens(&g, 0, "Zombie").len(),
        1,
        "Zahur itself is a nontoken creature you controlled"
    );
}
