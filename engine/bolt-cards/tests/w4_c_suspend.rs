//! Push 4, core lane suspend. Scripts in src/scripts/w4_c_suspend.rs; the engine pieces in
//! bolt-core's game/w4c_suspend.rs. Helpers copied from tests/w4_c_casting.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{LpPbWhy, MAX_SEATS};
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, W4cSuspendAsk, Zone,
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
fn every_lane_w4_suspend_card_is_supported() {
    // Parked:
    // Time Beetle: [needs:static] skulk, on core-w4-restrict; its time travel is ready here
    // The Moment: [needs:phasing] phases out until this leaves the battlefield, on core-w4-phases
    // The Girl in the Fireplace: [needs:token=2/2 white Horse creature with "Doctors you control have horsemanship."][needs:static] horsemanship, on core-w4-restrict; the Human Noble is on core-w4-tokens
    // Dinosaurs on a Spaceship: [needs:token=2/2 red and white Dinosaur creature with flying and haste] on core-w4-tokens
    // Idris, Soul of the TARDIS: [needs:copy] has all activated and triggered abilities of the exiled card
    for name in bolt_cards::scripts::W4_C_SUSPEND_SCRIPTED {
        supported(name);
    }
}

/// Passes until seat `p` has priority in `active`'s `step`, with the stack empty.
fn priority_at(g: &mut Game, active: usize, step: Step, p: usize) {
    advance(g, |g| {
        g.active == active && g.step == step && g.items.is_empty() && g.pending == Pending::Priority(p)
    });
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn can_cast(g: &Game, c: ObjId) -> bool {
    can(g, Action::Cast(c))
}

fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Attacks with `attackers` (each at its seat) and stops with the attack declared.
fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    let me = g.active;
    advance(g, |g| g.pending == Pending::DeclareAttackers(me));
    for &(a, q) in attackers {
        let how = if g.n_players() > 2 {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, how);
    }
    act(g, Action::FinishAttacks);
}

// ---- this lane's helpers ----

/// Every player passes once: the top of the stack resolves.
fn resolve_one(g: &mut Game) {
    for _ in 0..g.n_players() {
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

fn answer(g: &mut Game, a: Action) {
    assert!(can(g, a), "{a:?} not in {:?}", g.legal_actions());
    act(g, a);
}

/// `p`'s next upkeep (not one that's on now), with priority (upkeep triggers, if any, on the stack).
fn upkeep(g: &mut Game, p: usize) {
    advance(g, |g| g.step != Step::Upkeep);
    advance(g, |g| {
        g.active == p && g.step == Step::Upkeep && matches!(g.pending, Pending::Priority(_))
    });
}

fn library_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn time(g: &Game, id: ObjId) -> u8 {
    g.obj(id).time_counters
}

fn set_time(g: &mut Game, id: ObjId, n: u8) {
    g.objects[id.0 as usize].time_counters = n;
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && g.obj(x).tapped)
        .count()
}

fn tap_out(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        if g.def_of(x).types.land {
            g.objects[x.0 as usize].tapped = true;
        }
    }
}

/// Who is asked what now (`Decision::LpPbAsk`): (player, the object it's about, why).
fn asked(g: &Game) -> Option<(usize, ObjId, LpPbWhy)> {
    match &g.decision {
        Some(Decision::LpPbAsk { source, player, why }) => {
            assert_eq!(g.pending, Pending::Decide(*player));
            Some((*player, *source, *why))
        }
        _ => None,
    }
}

const TRAVEL: LpPbWhy = LpPbWhy::W4cSuspend(W4cSuspendAsk::Travel);
const ORDER: LpPbWhy = LpPbWhy::W4cSuspend(W4cSuspendAsk::Order);
const LEAVE: Action = Action::Mode(0);
const ADD: Action = Action::Mode(1);
const REMOVE: Action = Action::Mode(2);

/// Suspends `card` from hand, one of this lane's: no stack, and its owner has priority again.
fn suspend_now(g: &mut Game, p: usize, card: ObjId) {
    answer(g, Action::Activate(card, 0));
    assert!(g.items.is_empty(), "suspending is a special action");
    assert_eq!(g.pending, Pending::Priority(p));
    assert_eq!(zone(g, card), Zone::Exile);
}

/// Suspends one of player 0's older cards: the same special action.
fn suspend_old(g: &mut Game, card: ObjId) {
    suspend_now(g, 0, card);
    assert!(time(g, card) > 0);
}

/// A suspended card's last counter goes in `p`'s upkeep, by two triggers; stops in the cast window.
fn last_counter(g: &mut Game, p: usize, card: ObjId) {
    upkeep(g, p);
    assert_eq!(g.items.len(), 1, "the removal is a trigger");
    set_time(g, card, 1);
    resolve_one(g);
    assert_eq!((g.items.len(), time(g, card)), (1, 0), "and the cast another");
    assert!(!can_cast(g, card), "not before it resolves");
    resolve_one(g);
    assert_eq!(g.pending, Pending::FreeCast(p));
}

// ---- the older cards ----

#[test]
fn the_older_cards_play_as_before_with_or_without_this_lanes_cards() {
    for with_lane in [false, true] {
        let mut g = game2();
        let vision = hand(&mut g, 0, "Ancestral Vision");
        let wurm = put(&mut g, 0, "Waning Wurm");
        if with_lane {
            hand(&mut g, 1, "Wibbly-wobbly, Timey-wimey");
        }
        assert_eq!(g.w4csuspend.on, with_lane);
        suspend_old(&mut g, vision);
        assert_eq!(time(&g, vision), 4);
        set_time(&mut g, vision, 2);
        set_time(&mut g, wurm, 2);
        upkeep(&mut g, 0);
        assert_eq!(
            (g.items.len(), time(&g, vision)),
            (1, 1),
            "only vanishing uses the stack"
        );
        resolve_one(&mut g);
        assert_eq!((g.items.len(), time(&g, wurm)), (0, 1));
        advance(&mut g, |g| g.pending == Pending::FreeCast(0));
        assert_eq!(time(&g, vision), 0, "its last counter opens the window at once");
        answer(&mut g, Action::Cast(vision));
        act(&mut g, Action::Target(Target::Player(0)));
        while g.items.len() > 1 {
            resolve_one(&mut g);
        }
        resolve_one(&mut g);
        assert_eq!(zone(&g, wurm), Zone::Graveyard, "sacrificed as the tick resolves");
    }
}

// ---- Doctors ----

#[test]
fn the_tenth_doctor_suspends_an_older_card_and_its_last_counter_casts_it() {
    for n in [2, 4] {
        the_tenth_doctor_suspends_an_older_card_and_its_last_counter_casts_it_at(n);
    }
}

fn the_tenth_doctor_suspends_an_older_card_and_its_last_counter_casts_it_at(n: usize) {
    let mut g = multi(n);
    let doctor = put(&mut g, 0, "The Tenth Doctor");
    let vision = library_top(&mut g, 0, "Ancestral Vision");
    let land = library_top(&mut g, 0, "Plains");
    attack(&mut g, &[(doctor, 1)]);
    settle(&mut g);
    assert_eq!((zone(&g, land), time(&g, land)), (Zone::Exile, 0));
    assert_eq!((zone(&g, vision), time(&g, vision)), (Zone::Exile, 3));
    upkeep(&mut g, 1);
    assert!(g.items.is_empty(), "only in its owner's upkeep");
    upkeep(&mut g, 0);
    assert_eq!((g.items.len(), time(&g, vision)), (1, 3));
    resolve_one(&mut g);
    assert_eq!((g.items.len(), time(&g, vision)), (0, 2));
    last_counter(&mut g, 0, vision);
    let before = hand_len(&g, 0);
    answer(&mut g, Action::Cast(vision));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!(hand_len(&g, 0), before + 3);
    assert_eq!(zone(&g, vision), Zone::Graveyard);
}

#[test]
fn time_travel_asks_about_each_of_yours_and_applies_the_answers_together() {
    for n in [2, 4] {
        time_travel_asks_about_each_of_yours_and_applies_the_answers_together_at(n);
    }
}

fn time_travel_asks_about_each_of_yours_and_applies_the_answers_together_at(n: usize) {
    let mut g = multi(n);
    let doctor = put(&mut g, 0, "The Tenth Doctor");
    let wurm = put(&mut g, 0, "Waning Wurm");
    let stolen = put(&mut g, 1, "Waning Wurm");
    let lent = put(&mut g, 0, "Waning Wurm");
    let bare = put(&mut g, 0, "Waning Wurm");
    let vision = hand(&mut g, 0, "Ancestral Vision");
    let theirs = hand(&mut g, 1, "Ancestral Vision");
    for x in [wurm, stolen, lent] {
        set_time(&mut g, x, 2);
    }
    g.objects[stolen.0 as usize].controller = 0;
    g.objects[lent.0 as usize].controller = 1;
    g.apply(Action::Activate(theirs, 0)).expect_err("not their turn");
    suspend_old(&mut g, vision);
    answer(&mut g, Action::Activate(doctor, 0));
    resolve_one(&mut g);
    // First time.
    for x in [wurm, stolen, vision] {
        assert_eq!(asked(&g), Some((0, x, TRAVEL)));
        assert_eq!(g.legal_actions(), vec![LEAVE, ADD, REMOVE]);
        assert_eq!(
            (time(&g, wurm), time(&g, vision)),
            (2, 4),
            "nothing until all are answered"
        );
        answer(&mut g, if x == vision { REMOVE } else { ADD });
    }
    assert_eq!((time(&g, wurm), time(&g, stolen), time(&g, vision)), (3, 3, 3));
    // Second and third.
    for a in [LEAVE, LEAVE, REMOVE, REMOVE, REMOVE, ADD] {
        answer(&mut g, a);
    }
    assert!(asked(&g).is_none());
    assert_eq!((time(&g, wurm), time(&g, stolen), time(&g, vision)), (2, 2, 3));
    assert_eq!(
        (time(&g, lent), time(&g, bare)),
        (2, 0),
        "not yours, or none on it"
    );
}

#[test]
fn the_eleventh_doctor_exiles_a_card_from_hand_or_none() {
    for exiles in [true, false] {
        let mut g = multi(4);
        let doctor = put(&mut g, 0, "The Eleventh Doctor");
        let spell = hand(&mut g, 0, "Divination");
        let land = hand(&mut g, 0, "Plains");
        attack(&mut g, &[(doctor, 2)]);
        advance(&mut g, |g| asked(g).is_some());
        assert_eq!(asked(&g).map(|a| a.0), Some(0));
        assert!(can(&g, Action::Pick(land)) && can(&g, Action::No));
        assert!(!can(&g, Action::Mode(0)));
        answer(&mut g, if exiles { Action::Pick(spell) } else { Action::No });
        let want = if exiles { (Zone::Exile, 3) } else { (Zone::Hand, 0) };
        assert_eq!((zone(&g, spell), time(&g, spell)), want);
        assert_eq!(zone(&g, land), Zone::Hand);
    }
    // A land has mana value 0: exiled with no counters, so it isn't suspended.
    let mut g = game2();
    let doctor = put(&mut g, 0, "The Eleventh Doctor");
    let land = hand(&mut g, 0, "Plains");
    attack(&mut g, &[(doctor, 1)]);
    advance(&mut g, |g| asked(g).is_some());
    answer(&mut g, Action::Pick(land));
    assert_eq!((zone(&g, land), time(&g, land)), (Zone::Exile, 0));
    upkeep(&mut g, 0);
    assert!(g.items.is_empty());
}

#[test]
fn the_eleventh_doctor_makes_only_a_small_creature_unblockable() {
    let mut g = game2();
    let doctor = put(&mut g, 0, "The Eleventh Doctor");
    let dragon = put(&mut g, 0, "Shivan Dragon");
    answer(&mut g, Action::Activate(doctor, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&doctor) && !offered.contains(&dragon));
    act(&mut g, Action::Target(Target::Object(doctor)));
    settle(&mut g);
    assert!(g.keywords(doctor).has(Keywords::UNBLOCKABLE));
}

#[test]
fn the_war_doctor_counts_batches_and_exiles_what_he_would_kill() {
    for n in [2, 4] {
        the_war_doctor_counts_batches_and_exiles_what_he_would_kill_at(n);
    }
}

fn the_war_doctor_counts_batches_and_exiles_what_he_would_kill_at(n: usize) {
    let q = n - 1;
    let mut g = multi(n);
    let doctor = put(&mut g, 0, "The War Doctor");
    let bear = put(&mut g, q, "Runeclaw Bear");
    let beauty = hand(&mut g, 0, "Ecstatic Beauty");
    act(&mut g, Action::Cast(beauty));
    resolve_one(&mut g);
    assert_eq!(g.items.len(), 1, "three cards exiled together, one trigger");
    settle(&mut g);
    assert_eq!(time(&g, doctor), 1);
    set_time(&mut g, doctor, 2);
    attack(&mut g, &[(doctor, 1)]);
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Exile, "instead of dying");
    assert_eq!(time(&g, doctor), 3, "and that's another card in exile");
}

#[test]
fn the_face_of_boe_casts_a_suspend_card_for_its_suspend_cost() {
    for n in [2, 4] {
        the_face_of_boe_casts_a_suspend_card_for_its_suspend_cost_at(n);
    }
}

fn the_face_of_boe_casts_a_suspend_card_for_its_suspend_cost_at(n: usize) {
    let mut g = multi(n);
    let boe = put(&mut g, 0, "The Face of Boe");
    let vision = hand(&mut g, 0, "Ancestral Vision");
    let chronicler = hand(&mut g, 0, "Aeon Chronicler");
    let plain = hand(&mut g, 0, "Divination");
    answer(&mut g, Action::Activate(boe, 0));
    resolve_one(&mut g);
    assert_eq!(g.pending, Pending::FreeCast(0));
    assert!(can_cast(&g, vision) && can(&g, Action::CastX(chronicler, 1)));
    assert!(!can(&g, Action::CastX(chronicler, 0)) && !can_cast(&g, chronicler));
    assert!(!can_cast(&g, plain) && can(&g, Action::PassPriority));
    let before = hand_len(&g, 0);
    act(&mut g, Action::Cast(vision));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!(tapped_lands(&g, 0), 1, "{{U}}");
    assert_eq!(hand_len(&g, 0), before - 1 + 3);
    assert!(!can(&g, Action::CastX(chronicler, 1)), "one spell");
    assert!(can_cast(&g, chronicler), "for its mana cost again");

    // Aeon Chronicler: {X}{3}{U} with X = 2, and it's just a creature spell.
    let mut g = multi(n);
    let boe = put(&mut g, 0, "The Face of Boe");
    let chronicler = hand(&mut g, 0, "Aeon Chronicler");
    let vision = hand(&mut g, 0, "Ancestral Vision");
    answer(&mut g, Action::Activate(boe, 0));
    resolve_one(&mut g);
    answer(&mut g, Action::CastX(chronicler, 2));
    settle(&mut g);
    assert_eq!(
        (zone(&g, chronicler), tapped_lands(&g, 0)),
        (Zone::Battlefield, 6)
    );
    assert_eq!(time(&g, chronicler), 0);
    assert!(!can_cast(&g, vision), "no mana cost, and Boe is done");
}

#[test]
fn amy_pond_removes_that_many_from_the_card_you_choose() {
    let mut g = multi(4);
    let amy = put(&mut g, 0, "Amy Pond");
    let vision = hand(&mut g, 0, "Ancestral Vision");
    let wheel = hand(&mut g, 0, "Wheel of Fate");
    suspend_old(&mut g, vision);
    suspend_old(&mut g, wheel);
    attack(&mut g, &[(amy, 3)]);
    advance(&mut g, |g| asked(g).is_some());
    assert_eq!(g.legal_actions(), vec![Action::Pick(vision), Action::Pick(wheel)]);
    answer(&mut g, Action::Pick(wheel));
    assert_eq!((time(&g, vision), time(&g, wheel)), (4, 2));

    // The only one, and its last counters: the older card's cast is a trigger too.
    let mut g = game2();
    let amy = put(&mut g, 0, "Amy Pond");
    let vision = hand(&mut g, 0, "Ancestral Vision");
    suspend_old(&mut g, vision);
    set_time(&mut g, vision, 2);
    attack(&mut g, &[(amy, 1)]);
    advance(&mut g, |g| time(g, vision) == 0);
    assert_eq!(g.items.len(), 1);
    resolve_one(&mut g);
    assert!(g.pending == Pending::FreeCast(0) && can_cast(&g, vision));
}

#[test]
fn rory_williams_exiles_himself_until_hes_cast_from_exile() {
    for n in [2, 4] {
        rory_williams_exiles_himself_until_hes_cast_from_exile_at(n);
    }
}

fn rory_williams_exiles_himself_until_hes_cast_from_exile_at(n: usize) {
    let q = n - 1;
    let mut g = multi(n);
    let rory = hand(&mut g, 0, "Rory Williams");
    act(&mut g, Action::Cast(rory));
    assert_eq!(g.items.len(), 2, "the spell and its trigger");
    resolve_one(&mut g);
    assert!(g.items.is_empty());
    assert_eq!((zone(&g, rory), time(&g, rory)), (Zone::Exile, 3));
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    last_counter(&mut g, 0, rory);
    let amy = library_top(&mut g, q, "Amy Pond");
    act(&mut g, Action::Cast(rory));
    assert_eq!(g.items.len(), 1, "from exile: no trigger");
    run(&mut g, |g| {
        let l = g.legal_actions();
        let want = [Action::Target(Target::Player(q)), Action::Pick(amy)];
        want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert_eq!(zone(&g, rory), Zone::Battlefield);
    assert!(g.keywords(rory).has(Keywords::HASTE));
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    assert_eq!(
        zone(&g, amy),
        Zone::Hand,
        "partner with: the target player finds her"
    );
}

#[test]
fn wilfred_mott_looks_at_one_more_card_each_upkeep() {
    for n in [2, 4] {
        wilfred_mott_looks_at_one_more_card_each_upkeep_at(n);
    }
}

fn wilfred_mott_looks_at_one_more_card_each_upkeep_at(n: usize) {
    let mut g = multi(n);
    let wilfred = put(&mut g, 0, "Wilfred Mott");
    set_time(&mut g, wilfred, 2);
    upkeep(&mut g, 1);
    assert!(g.items.is_empty());
    let deep = library_top(&mut g, 0, "Bonesplitter");
    let dragon = library_top(&mut g, 0, "Shivan Dragon");
    let splitter = library_top(&mut g, 0, "Bonesplitter");
    let sorcery = library_top(&mut g, 0, "Divination");
    upkeep(&mut g, 0);
    resolve_one(&mut g);
    assert_eq!(time(&g, wilfred), 3);
    assert!(can(&g, Action::Pick(splitter)) && can(&g, Action::No));
    for no in [deep, dragon, sorcery] {
        assert!(!can(&g, Action::Pick(no)));
    }
    answer(&mut g, Action::Pick(splitter));
    assert_eq!(zone(&g, splitter), Zone::Battlefield);
    let lib = &g.players[0].library;
    assert!(lib[..2].contains(&dragon) && lib[..2].contains(&sorcery));
    assert_eq!(lib.last(), Some(&deep));
}

#[test]
fn kate_stewart_sees_your_time_counters_and_counts_them() {
    for n in [2, 4] {
        kate_stewart_sees_your_time_counters_and_counts_them_at(n);
    }
}

fn kate_stewart_sees_your_time_counters_and_counts_them_at(n: usize) {
    let q = n - 1;
    let mut g = multi(n);
    let kate = put(&mut g, 0, "Kate Stewart");
    let bear = put(&mut g, 0, "Runeclaw Bear");
    let wurm = put(&mut g, 0, "Waning Wurm");
    let theirs = put(&mut g, 1, "Waning Wurm");
    set_time(&mut g, wurm, 2);
    set_time(&mut g, theirs, 2);
    let trip = hand(&mut g, 0, "Wibbly-wobbly, Timey-wimey");
    let treefolk = hand(&mut g, 0, "Deadwood Treefolk");
    cast_with(&mut g, trip, |g| if can(g, ADD) { ADD } else { first(g) });
    assert_eq!(tokens(&g, 0, "Soldier").len(), 1);
    cast_with(&mut g, treefolk, first);
    assert_eq!(tokens(&g, 0, "Soldier").len(), 2, "three at once as it entered");
    attack(&mut g, &[(kate, 1), (bear, q)]);
    run(&mut g, yes_or_first);
    assert_eq!(
        (g.power(kate), g.toughness(kate)),
        (3 + 6, 3 + 6),
        "3 on the Wurm, 3 on the Treefolk"
    );
    assert_eq!((g.power(bear), g.toughness(bear)), (2 + 6, 2 + 6));
}

#[test]
fn kang_prime_suspends_as_he_enters_and_attacks() {
    for n in [2, 4] {
        kang_prime_suspends_as_he_enters_and_attacks_at(n);
    }
}

fn kang_prime_suspends_as_he_enters_and_attacks_at(n: usize) {
    let mut g = multi(n);
    let kang = hand(&mut g, 0, "Kang Prime");
    let spell = library_top(&mut g, 0, "Divination");
    library_top(&mut g, 0, "Plains");
    cast_with(&mut g, kang, first);
    assert_eq!((zone(&g, spell), time(&g, spell)), (Zone::Exile, 2));
    let mut g = multi(n);
    let kang = put(&mut g, 0, "Kang Prime");
    let bear = library_top(&mut g, 0, "Runeclaw Bear");
    attack(&mut g, &[(kang, 1)]);
    settle(&mut g);
    assert_eq!(time(&g, bear), 2);
    last_counter(&mut g, 0, bear);
    act(&mut g, Action::Cast(bear));
    settle(&mut g);
    assert!(g.keywords(bear).has(Keywords::HASTE));
}

// ---- time travel ----

#[test]
fn time_travel_takes_an_older_cards_last_counter_and_its_cast_uses_the_stack() {
    let mut g = multi(4);
    let vision = hand(&mut g, 0, "Ancestral Vision");
    let trip = hand(&mut g, 0, "Wibbly-wobbly, Timey-wimey");
    suspend_old(&mut g, vision);
    set_time(&mut g, vision, 1);
    act(&mut g, Action::Cast(trip));
    let before = hand_len(&g, 0);
    resolve_one(&mut g);
    assert_eq!(asked(&g), Some((0, vision, TRAVEL)));
    answer(&mut g, REMOVE);
    assert_eq!((g.items.len(), time(&g, vision)), (1, 0));
    assert_eq!(hand_len(&g, 0), before + 1, "Timey-wimey's own card");
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1), "each opponent may respond");
    for _ in 0..3 {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::FreeCast(0));
    answer(&mut g, Action::Cast(vision));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!(hand_len(&g, 0), before + 4);
}

#[test]
fn time_travel_takes_a_vanishing_permanents_last_counter_and_its_sacrificed() {
    for n in [2, 4] {
        time_travel_takes_a_vanishing_permanents_last_counter_and_its_sacrificed_at(n);
    }
}

fn time_travel_takes_a_vanishing_permanents_last_counter_and_its_sacrificed_at(n: usize) {
    let mut g = multi(n);
    let wurm = put(&mut g, 0, "Waning Wurm");
    set_time(&mut g, wurm, 1);
    let trip = hand(&mut g, 0, "Wibbly-wobbly, Timey-wimey");
    act(&mut g, Action::Cast(trip));
    resolve_one(&mut g);
    answer(&mut g, REMOVE);
    assert_eq!((zone(&g, wurm), g.items.len()), (Zone::Battlefield, 1));
    resolve_one(&mut g);
    assert_eq!(zone(&g, wurm), Zone::Graveyard);
}

#[test]
fn all_of_history_travels_again_for_each_spell_before_it() {
    for n in [2, 4] {
        all_of_history_travels_again_for_each_spell_before_it_at(n);
    }
}

fn all_of_history_travels_again_for_each_spell_before_it_at(n: usize) {
    let mut g = multi(n);
    let wurm = put(&mut g, 0, "Waning Wurm");
    set_time(&mut g, wurm, 2);
    let before = hand(&mut g, 0, "Divination");
    let storm = hand(&mut g, 0, "All of History, All at Once");
    cast_with(&mut g, before, first);
    cast_with(&mut g, storm, |g| if can(g, ADD) { ADD } else { first(g) });
    assert_eq!(time(&g, wurm), 4);
}

#[test]
fn coward_stops_a_block_and_killer_hits_the_whole_type() {
    let mut g = multi(4);
    let split = hand(&mut g, 0, "Coward // Killer");
    let bear = put(&mut g, 1, "Runeclaw Bear");
    let wurm = put(&mut g, 0, "Waning Wurm");
    set_time(&mut g, wurm, 2);
    act(&mut g, Action::Cast(split));
    answer(&mut g, Action::Target(Target::Object(bear)));
    resolve_one(&mut g);
    assert_eq!(asked(&g), Some((0, wurm, TRAVEL)));
    answer(&mut g, ADD);
    assert!(g.keywords(bear).has(Keywords::CANT_BLOCK));
    assert!(g.has_subtype(bear, "Coward") && g.has_subtype(bear, "Bear"));
    assert_eq!(tapped_lands(&g, 0), 2, "the left half's cost");
    upkeep(&mut g, 1);
    assert!(!g.has_subtype(bear, "Coward") && !g.keywords(bear).has(Keywords::CANT_BLOCK));

    let mut g = multi(4);
    let split = hand(&mut g, 0, "Coward // Killer");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let mine = put(&mut g, 0, "Elvish Mystic");
    let far = put(&mut g, 3, "Rift Sower");
    let bear = put(&mut g, 1, "Runeclaw Bear");
    act(&mut g, Action::CastOmen(split));
    answer(&mut g, Action::Target(Target::Object(elf)));
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 0), 4, "the right half's cost");
    for x in [elf, mine, far] {
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    assert_eq!(g.obj(bear).damage, 0);
}

#[test]
fn rotating_fireplace_makes_mana_without_the_stack() {
    for n in [2, 4] {
        rotating_fireplace_makes_mana_without_the_stack_at(n);
    }
}

fn rotating_fireplace_makes_mana_without_the_stack_at(n: usize) {
    let mut g = multi(n);
    let cast = hand(&mut g, 0, "Rotating Fireplace");
    cast_with(&mut g, cast, first);
    assert!(g.obj(cast).tapped);
    assert_eq!(time(&g, cast), 1);
    let fire = put(&mut g, 0, "Rotating Fireplace");
    set_time(&mut g, fire, 3);
    let pool = g.players[0].pool.len();
    answer(&mut g, Action::Activate(fire, 0));
    assert!(g.items.is_empty());
    assert_eq!(g.players[0].pool.len(), pool + 3);
    assert!(g.players[0].pool.iter().all(|m| m.colorless));
    // Its other ability, as a sorcery: the Fireplaces themselves are asked about.
    let mut g = multi(n);
    let fire = put(&mut g, 0, "Rotating Fireplace");
    set_time(&mut g, fire, 1);
    answer(&mut g, Action::Activate(fire, 1));
    resolve_one(&mut g);
    assert_eq!(asked(&g), Some((0, fire, TRAVEL)));
    answer(&mut g, ADD);
    assert_eq!(time(&g, fire), 2);
    priority_at(&mut g, 1, Step::Main1, 0);
    assert!(!can(&g, Action::Activate(fire, 1)));
}

#[test]
fn the_parting_of_the_ways_suspends_travels_twice_and_destroys_an_artifact_each() {
    let mut g = multi(4);
    let saga = hand(&mut g, 0, "The Parting of the Ways");
    let mine = put(&mut g, 0, "Bonesplitter");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Bonesplitter")).collect();
    let vision = library_top(&mut g, 0, "Ancestral Vision");
    let dragon = library_top(&mut g, 0, "Shivan Dragon");
    let spell = library_top(&mut g, 0, "Divination");
    let land = library_top(&mut g, 0, "Plains");
    let phthisis = library_top(&mut g, 0, "Phthisis");
    cast_with(&mut g, saga, first);
    let times = [dragon, spell, phthisis, vision, land].map(|c| time(&g, c));
    assert_eq!(times, [6, 3, 7, 0, 0], "mana value 0 isn't suspended");
    assert_eq!(zone(&g, land), Zone::Exile);
    advance(&mut g, |g| asked(g).is_some());
    let mut asks = 0;
    while asked(&g).is_some() {
        asks += 1;
        answer(&mut g, REMOVE);
    }
    assert_eq!(asks, 6, "three cards, twice");
    assert_eq!(
        [dragon, spell, phthisis].map(|c| time(&g, c)),
        [3, 0, 4],
        "after an upkeep, too"
    );
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    run(&mut g, |g| {
        let l = g.legal_actions();
        let target = l.iter().copied().find(|a| matches!(a, Action::Target(_)));
        target.unwrap_or(l[0])
    });
    assert!(theirs.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
    assert_eq!(zone(&g, mine), Zone::Battlefield);
    assert_eq!(zone(&g, saga), Zone::Graveyard);
}

#[test]
fn the_wedding_of_river_song_lets_the_opponent_do_the_same() {
    for n in [2, 4] {
        the_wedding_of_river_song_lets_the_opponent_do_the_same_at(n);
    }
}

fn the_wedding_of_river_song_lets_the_opponent_do_the_same_at(n: usize) {
    let q = n - 1;
    let mut g = multi(n);
    let wedding = hand(&mut g, 0, "The Wedding of River Song");
    let mine = hand(&mut g, 0, "Divination");
    let land = hand(&mut g, 0, "Plains");
    let dragon = hand(&mut g, q, "Shivan Dragon");
    act(&mut g, Action::Cast(wedding));
    assert!(!can(&g, Action::Target(Target::Player(0))));
    answer(&mut g, Action::Target(Target::Player(q)));
    let (h0, h2) = (hand_len(&g, 0), hand_len(&g, q));
    resolve_one(&mut g);
    assert_eq!((hand_len(&g, 0), hand_len(&g, q)), (h0 + 2, h2));
    assert_eq!(asked(&g).map(|a| a.0), Some(0));
    assert_eq!(
        g.legal_actions(),
        vec![Action::Pick(mine), Action::No],
        "nonland only"
    );
    assert!(!can(&g, Action::Pick(land)));
    answer(&mut g, Action::Pick(mine));
    assert_eq!(asked(&g).map(|a| a.0), Some(q));
    assert_eq!(hand_len(&g, q), h2 + 2);
    answer(&mut g, Action::Pick(dragon));
    assert_eq!(asked(&g), Some((0, mine, TRAVEL)), "you travel, not them");
    answer(&mut g, LEAVE);
    assert_eq!((time(&g, mine), time(&g, dragon)), (3, 6));
    last_counter(&mut g, q, dragon);
    act(&mut g, Action::Cast(dragon));
    settle(&mut g);
    assert_eq!(named(&g, q, "Shivan Dragon"), vec![dragon]);
}

// ---- vanishing ----

#[test]
fn regenerations_restored_gives_the_extra_turn_only_if_its_own_ability_is_first() {
    for n in [2, 4] {
        regenerations_restored_gives_the_extra_turn_only_if_its_own_ability_is_first_at(n);
    }
}

fn regenerations_restored_gives_the_extra_turn_only_if_its_own_ability_is_first_at(n: usize) {
    for own_first in [true, false] {
        let mut g = multi(n);
        let regen = put(&mut g, 0, "Regenerations Restored");
        set_time(&mut g, regen, 2);
        let life = g.players[0].life;
        upkeep(&mut g, 0);
        resolve_one(&mut g);
        assert_eq!(
            (g.items.len(), time(&g, regen)),
            (1, 1),
            "no question: only its own ability"
        );
        settle(&mut g);
        assert_eq!(
            (g.players[0].life, zone(&g, regen)),
            (life + 1, Zone::Battlefield)
        );
        upkeep(&mut g, 1);
        upkeep(&mut g, 0);
        resolve_one(&mut g);
        assert_eq!(asked(&g), Some((0, regen, ORDER)));
        assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
        answer(&mut g, Action::Mode(if own_first { 0 } else { 1 }));
        assert_eq!(g.items.len(), 2);
        assert_eq!(zone(&g, regen), Zone::Battlefield);
        settle(&mut g);
        assert_eq!(g.players[0].life, life + 2);
        let to = if own_first { Zone::Exile } else { Zone::Graveyard };
        assert_eq!(zone(&g, regen), to);
        advance(&mut g, |g| g.step == Step::End);
        advance(&mut g, |g| g.step == Step::Upkeep);
        assert_eq!(g.active, if own_first { 0 } else { 1 });
    }
}

#[test]
fn regenerations_restored_enters_with_twelve() {
    let mut g = game2();
    let regen = hand(&mut g, 0, "Regenerations Restored");
    cast_with(&mut g, regen, first);
    assert_eq!(time(&g, regen), 12);
}

#[test]
fn deadwood_treefolk_returns_a_card_entering_and_leaving() {
    for n in [2, 4] {
        deadwood_treefolk_returns_a_card_entering_and_leaving_at(n);
    }
}

fn deadwood_treefolk_returns_a_card_entering_and_leaving_at(n: usize) {
    let mut g = multi(n);
    let treefolk = hand(&mut g, 0, "Deadwood Treefolk");
    let mine = graveyard(&mut g, 0, "Runeclaw Bear");
    let theirs = graveyard(&mut g, 1, "Runeclaw Bear");
    let later = graveyard(&mut g, 1, "Shivan Dragon");
    act(&mut g, Action::Cast(treefolk));
    resolve_one(&mut g);
    assert_eq!(object_targets(&g), vec![mine]);
    settle(&mut g);
    assert_eq!((zone(&g, mine), time(&g, treefolk)), (Zone::Hand, 3));
    // Under another player's control, its last controller returns their own card.
    g.objects[treefolk.0 as usize].controller = 1;
    set_time(&mut g, treefolk, 1);
    upkeep(&mut g, 1);
    resolve_one(&mut g);
    assert_eq!(
        (zone(&g, treefolk), g.items.len()),
        (Zone::Battlefield, 1),
        "the sacrifice is a trigger"
    );
    resolve_one(&mut g);
    assert_eq!(zone(&g, treefolk), Zone::Graveyard);
    assert_eq!(g.pending, Pending::ChooseTarget(1));
    let mut offered = object_targets(&g);
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, vec![theirs, later]);
    run(&mut g, pick(vec![Target::Object(later)]));
    assert_eq!(zone(&g, later), Zone::Hand);
}

#[test]
fn as_foretold_pays_for_one_spell_each_turn() {
    for n in [2, 4] {
        as_foretold_pays_for_one_spell_each_turn_at(n);
    }
}

fn as_foretold_pays_for_one_spell_each_turn_at(n: usize) {
    // With a choice: asked, and used up by Yes.
    let mut g = multi(n);
    let foretold = put(&mut g, 0, "As Foretold");
    set_time(&mut g, foretold, 3);
    let divination = hand(&mut g, 0, "Divination");
    let vision = hand(&mut g, 0, "Ancestral Vision");
    assert!(can_cast(&g, vision), "no mana cost: only this way");
    act(&mut g, Action::Cast(divination));
    let why = LpPbWhy::W4cSuspend(W4cSuspendAsk::PayZero);
    assert_eq!(asked(&g), Some((0, divination, why)));
    assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
    answer(&mut g, Action::Yes);
    settle(&mut g);
    assert_eq!((zone(&g, divination), tapped_lands(&g, 0)), (Zone::Graveyard, 0));
    assert!(!can_cast(&g, vision), "used this turn");
    let another = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(another));
    assert!(asked(&g).is_none());
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 0), 3);
    upkeep(&mut g, 0);
    resolve_one(&mut g);
    assert_eq!(time(&g, foretold), 4);

    // No keeps it for another spell; a card with no mana cost needs it, so it isn't asked.
    let mut g = multi(n);
    let foretold = put(&mut g, 0, "As Foretold");
    set_time(&mut g, foretold, 3);
    let divination = hand(&mut g, 0, "Divination");
    let vision = hand(&mut g, 0, "Ancestral Vision");
    act(&mut g, Action::Cast(divination));
    answer(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 0), 3);
    answer(&mut g, Action::Cast(vision));
    assert!(asked(&g).is_none());
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!((zone(&g, vision), tapped_lands(&g, 0)), (Zone::Graveyard, 3));

    // With no mana: only up to its counters, and with nothing to ask.
    let mut g = multi(n);
    let foretold = put(&mut g, 0, "As Foretold");
    set_time(&mut g, foretold, 3);
    let divination = hand(&mut g, 0, "Divination");
    let dragon = hand(&mut g, 0, "Shivan Dragon");
    tap_out(&mut g, 0);
    assert!(can_cast(&g, divination) && !can_cast(&g, dragon));
    act(&mut g, Action::Cast(divination));
    assert!(asked(&g).is_none());
    settle(&mut g);
    assert_eq!(zone(&g, divination), Zone::Graveyard);
}

// ---- giving suspend ----

#[test]
fn sibylline_soothsayer_reveals_until_a_big_enough_card() {
    for n in [2, 4] {
        sibylline_soothsayer_reveals_until_a_big_enough_card_at(n);
    }
}

fn sibylline_soothsayer_reveals_until_a_big_enough_card_at(n: usize) {
    let mut g = multi(n);
    let seer = hand(&mut g, 0, "Sibylline Soothsayer");
    let dragon = library_top(&mut g, 0, "Shivan Dragon");
    let small = library_top(&mut g, 0, "Bonesplitter");
    let land = library_top(&mut g, 0, "Plains");
    cast_with(&mut g, seer, first);
    assert_eq!((zone(&g, dragon), time(&g, dragon)), (Zone::Exile, 3));
    let lib = &g.players[0].library;
    assert!(lib[..2].contains(&small) && lib[..2].contains(&land));
    assert_eq!(g.exile.len(), 1);
}

#[test]
fn sinister_concierge_takes_a_creature_along() {
    for n in [2, 4] {
        sinister_concierge_takes_a_creature_along_at(n);
    }
}

fn sinister_concierge_takes_a_creature_along_at(n: usize) {
    for exiles in [true, false] {
        let mut g = multi(n);
        let concierge = put(&mut g, 0, "Sinister Concierge");
        let bear = put(&mut g, 1, "Runeclaw Bear");
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        answer(&mut g, Action::Target(Target::Object(concierge)));
        run(&mut g, |g| {
            let l = g.legal_actions();
            let yes = if exiles { Action::Yes } else { Action::No };
            let bear = Action::Target(Target::Object(bear));
            [bear, yes].into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
        });
        if !exiles {
            assert_eq!(
                (zone(&g, concierge), zone(&g, bear)),
                (Zone::Graveyard, Zone::Battlefield)
            );
            continue;
        }
        assert_eq!((zone(&g, concierge), time(&g, concierge)), (Zone::Exile, 3));
        assert_eq!((zone(&g, bear), time(&g, bear)), (Zone::Exile, 3));
        last_counter(&mut g, 1, bear); // in its owner's upkeep, cast by its owner
        act(&mut g, Action::Cast(bear));
        settle(&mut g);
        assert_eq!(named(&g, 1, "Runeclaw Bear"), vec![bear]);
        assert!(g.keywords(bear).has(Keywords::HASTE));
        assert_eq!(time(&g, concierge), 3);
    }
}

#[test]
fn ecstatic_beauty_lets_you_play_three_cards_and_suspends_the_ones_that_can() {
    for n in [2, 4] {
        ecstatic_beauty_lets_you_play_three_cards_and_suspends_the_ones_that_can_at(n);
    }
}

fn ecstatic_beauty_lets_you_play_three_cards_and_suspends_the_ones_that_can_at(n: usize) {
    let mut g = multi(n);
    let beauty = hand(&mut g, 0, "Ecstatic Beauty");
    let sower = library_top(&mut g, 0, "Rift Sower");
    let vision = library_top(&mut g, 0, "Ancestral Vision");
    let spell = library_top(&mut g, 0, "Divination");
    cast_with(&mut g, beauty, first);
    assert_eq!([sower, vision, spell].map(|c| time(&g, c)), [4, 4, 0]);
    assert!(can_cast(&g, sower) && can_cast(&g, spell) && !can_cast(&g, vision));
    act(&mut g, Action::Cast(sower));
    settle(&mut g);
    assert_eq!(
        (zone(&g, sower), time(&g, sower)),
        (Zone::Battlefield, 0),
        "the counters stay behind"
    );
    assert!(!g.keywords(sower).has(Keywords::HASTE));
    upkeep(&mut g, 0);
    assert!(!can_cast(&g, spell));
    assert_eq!((g.items.len(), time(&g, vision)), (1, 4));

    let mut g = multi(n);
    let beauty = hand(&mut g, 0, "Ecstatic Beauty");
    suspend_now(&mut g, 0, beauty);
    assert_eq!((time(&g, beauty), tapped_lands(&g, 0)), (4, 1));
    assert!(!can_cast(&g, beauty));
}

// ---- suspend ----

#[test]
fn rousing_refrain_makes_mana_that_lasts_the_turn() {
    for n in [2, 4] {
        rousing_refrain_makes_mana_that_lasts_the_turn_at(n);
    }
}

fn rousing_refrain_makes_mana_that_lasts_the_turn_at(n: usize) {
    let q = n - 1;
    let mut g = multi(n);
    let refrain = hand(&mut g, 0, "Rousing Refrain");
    hand(&mut g, q, "Plains");
    hand(&mut g, q, "Divination");
    let n = hand_len(&g, q);
    act(&mut g, Action::Cast(refrain));
    answer(&mut g, Action::Target(Target::Player(q)));
    settle(&mut g);
    assert_eq!(g.players[0].pool.len(), n);
    assert_eq!((zone(&g, refrain), time(&g, refrain)), (Zone::Exile, 3));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[0].pool.len(), n);
    last_counter(&mut g, 0, refrain);
    act(&mut g, Action::Cast(refrain));
    run(&mut g, pick(vec![Target::Player(q)]));
    assert_eq!(
        (zone(&g, refrain), time(&g, refrain)),
        (Zone::Exile, 3),
        "and again"
    );
}

#[test]
fn charnel_serenade_returns_a_creature_card_you_choose() {
    for n in [2, 4] {
        charnel_serenade_returns_a_creature_card_you_choose_at(n);
    }
}

fn charnel_serenade_returns_a_creature_card_you_choose_at(n: usize) {
    let mut g = multi(n);
    let serenade = hand(&mut g, 0, "Charnel Serenade");
    let bear = graveyard(&mut g, 0, "Runeclaw Bear");
    let milled = library_top(&mut g, 0, "Shivan Dragon");
    act(&mut g, Action::Cast(serenade));
    resolve_one(&mut g);
    answer(&mut g, Action::Yes); // surveil: the Dragon into the graveyard
    while !matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
        answer(&mut g, Action::No);
    }
    assert_eq!(g.legal_actions(), vec![Action::Pick(bear), Action::Pick(milled)]);
    answer(&mut g, Action::Pick(milled));
    assert_eq!(
        (zone(&g, milled), zone(&g, bear)),
        (Zone::Battlefield, Zone::Graveyard)
    );
    assert!(g.obj(milled).finality);
    assert_eq!((zone(&g, serenade), time(&g, serenade)), (Zone::Exile, 3));
}

#[test]
fn venture_forth_finds_a_land() {
    for n in [2, 4] {
        venture_forth_finds_a_land_at(n);
    }
}

fn venture_forth_finds_a_land_at(n: usize) {
    let mut g = multi(n);
    let venture = hand(&mut g, 0, "Venture Forth");
    let land = library_top(&mut g, 0, "Forest");
    let spell = library_top(&mut g, 0, "Divination");
    cast_with(&mut g, venture, first);
    assert_eq!(zone(&g, land), Zone::Battlefield);
    assert_eq!(g.players[0].library[0], spell);
    assert_eq!((zone(&g, venture), time(&g, venture)), (Zone::Exile, 3));
}

#[test]
fn judoon_enforcers_let_one_creature_attack_you() {
    let mut g = multi(4);
    put(&mut g, 1, "Judoon Enforcers");
    let (a, b) = (put(&mut g, 0, "Runeclaw Bear"), put(&mut g, 0, "Shivan Dragon"));
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    assert!(can(&g, Action::AttackPlayer(b, 1)));
    answer(&mut g, Action::AttackPlayer(a, 1));
    assert!(!can(&g, Action::AttackPlayer(b, 1)));
    answer(&mut g, Action::AttackPlayer(b, 2));

    let mut g = game2();
    let judoon = hand(&mut g, 0, "Judoon Enforcers");
    suspend_now(&mut g, 0, judoon);
    assert_eq!(time(&g, judoon), 6);
}

#[test]
fn aeon_chronicler_draws_for_each_counter_and_x_is_never_zero() {
    for n in [2, 4] {
        aeon_chronicler_draws_for_each_counter_and_x_is_never_zero_at(n);
    }
}

fn aeon_chronicler_draws_for_each_counter_and_x_is_never_zero_at(n: usize) {
    let mut g = multi(n);
    let chronicler = hand(&mut g, 0, "Aeon Chronicler");
    let x = |x| Action::ActivateX {
        id: chronicler,
        n: 0,
        victim: None,
        x,
    };
    assert!(can(&g, x(1)) && !can(&g, x(0)));
    answer(&mut g, x(2));
    assert!(g.items.is_empty());
    assert_eq!((time(&g, chronicler), tapped_lands(&g, 0)), (2, 6));
    upkeep(&mut g, 0);
    let h = hand_len(&g, 0);
    resolve_one(&mut g);
    assert_eq!((time(&g, chronicler), g.items.len(), hand_len(&g, 0)), (1, 1, h));
    resolve_one(&mut g);
    assert_eq!(hand_len(&g, 0), h + 1);
    // The last counter: the draw or the cast first, as its owner likes.
    upkeep(&mut g, 1);
    upkeep(&mut g, 0);
    resolve_one(&mut g);
    assert_eq!(asked(&g), Some((0, chronicler, ORDER)));
    answer(&mut g, Action::Mode(1));
    resolve_one(&mut g);
    assert_eq!((g.pending, g.items.len()), (Pending::FreeCast(0), 1));
    answer(&mut g, Action::Cast(chronicler));
    settle(&mut g);
    let h = hand_len(&g, 0) as i32;
    assert_eq!((g.power(chronicler), g.toughness(chronicler)), (h, h));
    assert!(g.keywords(chronicler).has(Keywords::HASTE));
}

#[test]
fn deep_sea_kraken_hears_each_opponents_spell() {
    let mut g = multi(4);
    let kraken = hand(&mut g, 0, "Deep-Sea Kraken");
    let mine = hand(&mut g, 0, "Bonesplitter");
    let theirs = [1, 3].map(|p| (p, hand(&mut g, p, "Bonesplitter")));
    suspend_now(&mut g, 0, kraken);
    assert_eq!(time(&g, kraken), 9);
    cast_with(&mut g, mine, first);
    assert_eq!(time(&g, kraken), 9);
    for (k, (p, card)) in theirs.into_iter().enumerate() {
        priority_at(&mut g, p, Step::Main1, p);
        act(&mut g, Action::Cast(card));
        assert_eq!(g.items.len(), 2);
        assert_eq!(g.items[1].controller, 0);
        resolve_one(&mut g);
        assert_eq!(time(&g, kraken) as usize, 8 - k);
        settle(&mut g);
    }
}

#[test]
fn greater_gargadon_eats_only_while_its_suspended() {
    for n in [2, 4] {
        greater_gargadon_eats_only_while_its_suspended_at(n);
    }
}

fn greater_gargadon_eats_only_while_its_suspended_at(n: usize) {
    let mut g = multi(n);
    let gargadon = hand(&mut g, 0, "Greater Gargadon");
    let out = put(&mut g, 0, "Greater Gargadon");
    let relic = put(&mut g, 0, "Bonesplitter");
    let bear = put(&mut g, 0, "Runeclaw Bear");
    let aura = put(&mut g, 0, "As Foretold");
    let theirs = put(&mut g, 1, "Runeclaw Bear");
    let land = named(&g, 0, "Plains")[0];
    let eat = |g: ObjId, x| Action::ActivateWith(g, 1, x);
    assert!(!can(&g, eat(gargadon, bear)) && !can(&g, eat(out, bear)));
    suspend_now(&mut g, 0, gargadon);
    for x in [relic, bear, land, out] {
        assert!(can(&g, eat(gargadon, x)));
    }
    assert!(!can(&g, eat(gargadon, aura)) && !can(&g, eat(gargadon, theirs)));
    assert!(!can(&g, eat(out, bear)));
    priority_at(&mut g, 1, Step::Main1, 0); // any time
    answer(&mut g, eat(gargadon, land));
    assert_eq!((zone(&g, land), time(&g, gargadon)), (Zone::Graveyard, 10));
    settle(&mut g);
    assert_eq!(time(&g, gargadon), 9);
    set_time(&mut g, gargadon, 1);
    priority_at(&mut g, 1, Step::Main2, 0);
    answer(&mut g, eat(gargadon, bear));
    advance(&mut g, |g| g.pending == Pending::FreeCast(0));
    answer(&mut g, Action::Cast(gargadon));
    settle(&mut g);
    assert_eq!(zone(&g, gargadon), Zone::Battlefield, "on an opponent's turn");
}

#[test]
fn nihilith_may_lose_a_counter_for_a_card_in_an_opponents_graveyard() {
    for n in [2, 4] {
        nihilith_may_lose_a_counter_for_a_card_in_an_opponents_graveyard_at(n);
    }
}

fn nihilith_may_lose_a_counter_for_a_card_in_an_opponents_graveyard_at(n: usize) {
    let q = n - 1;
    let mut g = multi(n);
    let nihilith = hand(&mut g, 0, "Nihilith");
    let mine = hand(&mut g, 0, "Divination");
    let theirs = hand(&mut g, q, "Divination");
    let again = hand(&mut g, q, "Divination");
    suspend_now(&mut g, 0, nihilith);
    cast_with(&mut g, mine, yes_or_first);
    assert_eq!(time(&g, nihilith), 7, "your own graveyard doesn't count");
    priority_at(&mut g, q, Step::Main1, q);
    set_time(&mut g, nihilith, 7); // whatever player 1 discarded at end of turn
    cast_with(&mut g, theirs, yes_or_first);
    assert_eq!(time(&g, nihilith), 6);
    cast_with(&mut g, again, no_or_first);
    assert_eq!(time(&g, nihilith), 6);
}

#[test]
fn a_card_not_cast_from_suspend_stays_in_exile_without_haste() {
    for n in [2, 4] {
        a_card_not_cast_from_suspend_stays_in_exile_without_haste_at(n);
    }
}

fn a_card_not_cast_from_suspend_stays_in_exile_without_haste_at(n: usize) {
    let mut g = multi(n);
    let nihilith = hand(&mut g, 0, "Nihilith");
    suspend_now(&mut g, 0, nihilith);
    last_counter(&mut g, 0, nihilith);
    answer(&mut g, Action::PassPriority);
    assert_eq!(zone(&g, nihilith), Zone::Exile);
    assert!(!g.obj(nihilith).suspend_haste && !can_cast(&g, nihilith));
    upkeep(&mut g, 1);
    upkeep(&mut g, 0);
    assert!(g.items.is_empty(), "no longer suspended");
    // Cast, it has haste.
    let mut g = multi(n);
    let nihilith = hand(&mut g, 0, "Nihilith");
    suspend_now(&mut g, 0, nihilith);
    last_counter(&mut g, 0, nihilith);
    act(&mut g, Action::Cast(nihilith));
    settle(&mut g);
    assert!(g.keywords(nihilith).has(Keywords::HASTE) && g.keywords(nihilith).has(Keywords::FEAR));
}

#[test]
fn watcher_of_hours_surveils_for_each_counter() {
    for n in [2, 4] {
        watcher_of_hours_surveils_for_each_counter_at(n);
    }
}

fn watcher_of_hours_surveils_for_each_counter_at(n: usize) {
    let mut g = multi(n);
    let watcher = hand(&mut g, 0, "Watcher of Hours");
    suspend_now(&mut g, 0, watcher);
    assert_eq!(time(&g, watcher), 6);
    let top = library_top(&mut g, 0, "Divination");
    upkeep(&mut g, 0);
    resolve_one(&mut g);
    assert_eq!((time(&g, watcher), g.items.len()), (5, 1));
    resolve_one(&mut g);
    answer(&mut g, Action::Yes);
    assert_eq!(zone(&g, top), Zone::Graveyard);
    let out = put(&mut g, 0, "Watcher of Hours");
    assert!(g.keywords(out).has(Keywords::FLYING));
    assert!(g.def_of(out).ward.is_some());
}

#[test]
fn impending_flux_counts_spells_from_elsewhere_itself_included() {
    let mut g = multi(4);
    let flux = hand(&mut g, 0, "Impending Flux");
    let bear = put(&mut g, 2, "Runeclaw Bear");
    let mine = put(&mut g, 0, "Runeclaw Bear");
    let before = life(&g);
    cast_with(&mut g, flux, first);
    let after = life(&g);
    assert_eq!(
        (after[0], after[1], after[3]),
        (before[0], before[1] - 1, before[3] - 1)
    );
    assert_eq!((g.obj(bear).damage, g.obj(mine).damage), (1, 0));

    let mut g = multi(4);
    let flux = hand(&mut g, 0, "Impending Flux");
    answer(&mut g, Action::Activate(flux, 0));
    settle(&mut g);
    assert_eq!(zone(&g, flux), Zone::Exile);
    priority_at(&mut g, 1, Step::Main1, 1);
    priority_at(&mut g, 0, Step::Main1, 0);
    let before = life(&g);
    act(&mut g, Action::Cast(flux));
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 0), 3, "{{1}}{{R}}{{R}}");
    let after = life(&g);
    assert_eq!(
        (after[1], after[2]),
        (before[1] - 2, before[2] - 2),
        "cast from exile"
    );
}

#[test]
fn a_response_that_moves_the_permanent_leaves_its_last_trigger_with_nothing() {
    let mut g = multi(4);
    let treefolk = put(&mut g, 0, "Deadwood Treefolk");
    let wurm = put(&mut g, 0, "Waning Wurm");
    set_time(&mut g, wurm, 1);
    let swords = hand(&mut g, 1, "Swords to Plowshares");
    let trip = hand(&mut g, 0, "Wibbly-wobbly, Timey-wimey");
    act(&mut g, Action::Cast(trip));
    resolve_one(&mut g);
    answer(&mut g, REMOVE);
    assert_eq!(g.items.len(), 1);
    act(&mut g, Action::PassPriority);
    answer(&mut g, Action::Cast(swords));
    answer(&mut g, Action::Target(Target::Object(wurm)));
    settle(&mut g);
    assert_eq!(zone(&g, wurm), Zone::Exile, "exiled, and not sacrificed after");
    assert_ne!(g.pending, Pending::FreeCast(0), "nor offered from exile");
    assert!(!can_cast(&g, wurm));
    assert_eq!(zone(&g, treefolk), Zone::Battlefield);
}

#[test]
fn suspend_given_by_an_effect_ends_when_the_card_leaves_exile() {
    for n in [2, 4] {
        suspend_given_by_an_effect_ends_when_the_card_leaves_exile_at(n);
    }
}

fn suspend_given_by_an_effect_ends_when_the_card_leaves_exile_at(n: usize) {
    let mut g = multi(n);
    let kang = put(&mut g, 0, "Kang Prime");
    let bear = library_top(&mut g, 0, "Runeclaw Bear");
    let swords = hand(&mut g, 0, "Swords to Plowshares");
    attack(&mut g, &[(kang, 1)]);
    settle(&mut g);
    last_counter(&mut g, 0, bear);
    act(&mut g, Action::Cast(bear));
    settle(&mut g);
    assert!(g.keywords(bear).has(Keywords::HASTE));
    act(&mut g, Action::Cast(swords));
    answer(&mut g, Action::Target(Target::Object(bear)));
    settle(&mut g);
    assert_eq!((zone(&g, bear), time(&g, bear)), (Zone::Exile, 0));
    // A new object: with counters again, this lane's suspend doesn't come back with it.
    set_time(&mut g, bear, 2);
    upkeep(&mut g, 0);
    assert!(g.items.is_empty(), "no upkeep trigger of its own");
    assert_eq!(time(&g, bear), 1, "the older way took it");
}

#[test]
fn a_card_that_cant_be_cast_from_suspend_stays_in_exile() {
    for n in [2, 4] {
        a_card_that_cant_be_cast_from_suspend_stays_in_exile_at(n);
    }
}

fn a_card_that_cant_be_cast_from_suspend_stays_in_exile_at(n: usize) {
    let mut g = multi(n);
    let wedding = hand(&mut g, 0, "The Wedding of River Song");
    let phthisis = hand(&mut g, 0, "Phthisis"); // no creature to target
    act(&mut g, Action::Cast(wedding));
    answer(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, |g| {
        let mine = Action::Pick(phthisis);
        if can(g, mine) {
            mine
        } else if can(g, Action::No) {
            Action::No
        } else {
            first(g)
        }
    });
    assert_eq!(time(&g, phthisis), 7);
    upkeep(&mut g, 0);
    set_time(&mut g, phthisis, 1);
    resolve_one(&mut g);
    resolve_one(&mut g);
    assert!(!can_cast(&g, phthisis));
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!((zone(&g, phthisis), time(&g, phthisis)), (Zone::Exile, 0));
    assert!(!g.obj(phthisis).suspend_haste);
}

#[test]
fn clockspinning_removes_or_adds_a_counter_on_a_suspended_card_or_a_permanent() {
    for n in [2, 4] {
        clockspinning_removes_or_adds_a_counter_on_a_suspended_card_or_a_permanent_at(n);
    }
}

fn clockspinning_removes_or_adds_a_counter_on_a_suspended_card_or_a_permanent_at(n: usize) {
    let q = n - 1;
    let mut g = multi(n);
    let vision = hand(&mut g, 0, "Ancestral Vision");
    let clock = hand(&mut g, 0, "Clockspinning");
    let bear = put(&mut g, q, "Runeclaw Bear");
    let bare = library_top(&mut g, 1, "Divination");
    suspend_old(&mut g, vision);
    // With buyback, on a suspended card: one kind, so only what to do is asked.
    act(&mut g, Action::CastKicked(clock));
    let offered = object_targets(&g);
    assert!(offered.contains(&vision) && offered.contains(&bear) && !offered.contains(&bare));
    answer(&mut g, Action::Target(Target::Object(vision)));
    resolve_one(&mut g);
    let act_on = |on, kind| LpPbWhy::W4cSuspend(W4cSuspendAsk::CounterAct { on, kind });
    assert_eq!(asked(&g), Some((0, vision, act_on(vision, 11))));
    assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
    answer(&mut g, Action::Mode(1));
    settle(&mut g);
    assert_eq!((time(&g, vision), zone(&g, clock)), (5, Zone::Hand));
    // Its last counter: the cast is a trigger. Without buyback the card is spent.
    set_time(&mut g, vision, 1);
    act(&mut g, Action::Cast(clock));
    answer(&mut g, Action::Target(Target::Object(vision)));
    resolve_one(&mut g);
    answer(&mut g, Action::Mode(0));
    assert_eq!(
        (time(&g, vision), g.items.len(), zone(&g, clock)),
        (0, 1, Zone::Graveyard)
    );
    resolve_one(&mut g);
    assert!(g.pending == Pending::FreeCast(0) && can_cast(&g, vision));
}

#[test]
fn clockspinning_asks_which_counter_when_there_are_several() {
    for n in [2, 4] {
        clockspinning_asks_which_counter_when_there_are_several_at(n);
    }
}

fn clockspinning_asks_which_counter_when_there_are_several_at(n: usize) {
    for (kind, mode, want) in [(0, 0, (1, 2)), (0, 1, (3, 2)), (11, 0, (2, 1)), (11, 1, (2, 3))] {
        let mut g = multi(n);
        let clock = hand(&mut g, 0, "Clockspinning");
        let wurm = put(&mut g, 1, "Waning Wurm");
        set_time(&mut g, wurm, 2);
        g.objects[wurm.0 as usize].counters = 2;
        act(&mut g, Action::Cast(clock));
        answer(&mut g, Action::Target(Target::Object(wurm)));
        resolve_one(&mut g);
        assert_eq!(
            asked(&g),
            Some((
                0,
                wurm,
                LpPbWhy::W4cSuspend(W4cSuspendAsk::CounterKind { on: wurm })
            ))
        );
        assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(11)]);
        answer(&mut g, Action::Mode(kind));
        answer(&mut g, Action::Mode(mode));
        assert_eq!((g.obj(wurm).counters, i32::from(time(&g, wurm))), want);
        assert_eq!(zone(&g, clock), Zone::Graveyard);
    }
    // Nothing on it: nothing to choose.
    let mut g = multi(n);
    let clock = hand(&mut g, 0, "Clockspinning");
    let bear = put(&mut g, 1, "Runeclaw Bear");
    act(&mut g, Action::Cast(clock));
    answer(&mut g, Action::Target(Target::Object(bear)));
    resolve_one(&mut g);
    assert!(asked(&g).is_none() && g.items.is_empty());
}

#[test]
fn epochrasites_suspend_counts_down_as_before_and_time_travel_sees_it() {
    for n in [2, 4] {
        epochrasites_suspend_counts_down_as_before_and_time_travel_sees_it_at(n);
    }
}

fn epochrasites_suspend_counts_down_as_before_and_time_travel_sees_it_at(n: usize) {
    let mut g = multi(n);
    let rasite = put(&mut g, 0, "Epochrasite");
    g.objects[rasite.0 as usize].counters = 3;
    let murder = hand(&mut g, 0, "Murder");
    let trip = hand(&mut g, 0, "Wibbly-wobbly, Timey-wimey");
    let kate = put(&mut g, 0, "Kate Stewart");
    act(&mut g, Action::Cast(murder));
    answer(&mut g, Action::Target(Target::Object(rasite)));
    settle(&mut g);
    assert_eq!((zone(&g, rasite), time(&g, rasite)), (Zone::Exile, 3));
    assert!(
        tokens(&g, 0, "Soldier").is_empty(),
        "{kate:?}: a card in exile isn't a permanent"
    );
    set_time(&mut g, rasite, 1);
    act(&mut g, Action::Cast(trip));
    resolve_one(&mut g);
    assert_eq!(asked(&g), Some((0, rasite, TRAVEL)));
    answer(&mut g, REMOVE);
    assert_eq!(g.items.len(), 1, "the cast is a trigger");
    resolve_one(&mut g);
    assert_eq!(g.pending, Pending::FreeCast(0));
    act(&mut g, Action::Cast(rasite));
    settle(&mut g);
    assert_eq!(zone(&g, rasite), Zone::Battlefield);
    assert_eq!(g.obj(rasite).counters, 3, "not cast from hand");
}

#[test]
fn another_lanes_removal_takes_the_last_counter_too() {
    for n in [2, 4] {
        another_lanes_removal_takes_the_last_counter_too_at(n);
    }
}

fn another_lanes_removal_takes_the_last_counter_too_at(n: usize) {
    // Glissa Sunslayer's "remove up to three counters from target permanent" (game/w3c_h.rs).
    for (name, trigger) in [("Deadwood Treefolk", true), ("Waning Wurm", false)] {
        let mut g = multi(n);
        let glissa = put(&mut g, 0, "Glissa Sunslayer");
        let foe = put(&mut g, 1, name);
        set_time(&mut g, foe, 1);
        if !trigger {
            hand(&mut g, 1, "Wibbly-wobbly, Timey-wimey"); // this lane is on for both
        }
        attack(&mut g, &[(glissa, 1)]);
        let mut guard = 0;
        while time(&g, foe) > 0 {
            guard += 1;
            assert!(guard < 50, "stuck at {:?} {:?}", g.pending, g.decision);
            let want = [
                Action::Target(Target::Object(foe)),
                Action::Mode(11),
                Action::Mode(2),
            ];
            let a = match g.pending {
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => want.into_iter().find(|&a| can(&g, a)).unwrap_or(first(&g)),
            };
            act(&mut g, a);
        }
        if trigger {
            assert_eq!(
                (zone(&g, foe), g.items.len()),
                (Zone::Battlefield, 1),
                "a trigger"
            );
            resolve_one(&mut g);
        }
        assert_eq!(zone(&g, foe), Zone::Graveyard, "{name}");
    }
}

#[test]
fn kate_hears_rose_tylers_counters_once_and_only_her_own_controllers() {
    let soldiers = |g: &Game| (0..4).map(|p| tokens(g, p, "Soldier").len()).collect::<Vec<_>>();
    // Rose gets two counters at once: one Soldier, for the player who put them.
    let mut g = multi(4);
    put(&mut g, 0, "Kate Stewart");
    put(&mut g, 2, "Kate Stewart");
    let rose = put(&mut g, 0, "Rose Tyler");
    for _ in 0..2 {
        let wurm = put(&mut g, 0, "Waning Wurm");
        set_time(&mut g, wurm, 2);
    }
    attack(&mut g, &[(rose, 1)]);
    settle(&mut g);
    assert_eq!(time(&g, rose), 2);
    assert_eq!(soldiers(&g), vec![1, 0, 0, 0]);

    // Nothing else has a time counter: none are put, so no Soldier.
    let mut g = multi(4);
    put(&mut g, 0, "Kate Stewart");
    let rose = put(&mut g, 0, "Rose Tyler");
    attack(&mut g, &[(rose, 1)]);
    settle(&mut g);
    assert_eq!((time(&g, rose), soldiers(&g)), (0, vec![0; 4]));

    // On another player's permanent: neither who put it nor whose it is.
    let mut g = multi(4);
    put(&mut g, 0, "Kate Stewart");
    put(&mut g, 1, "Kate Stewart");
    let theirs = put(&mut g, 1, "Waning Wurm");
    set_time(&mut g, theirs, 2);
    let clock = hand(&mut g, 0, "Clockspinning");
    act(&mut g, Action::Cast(clock));
    answer(&mut g, Action::Target(Target::Object(theirs)));
    resolve_one(&mut g);
    answer(&mut g, ADD);
    settle(&mut g);
    assert_eq!((time(&g, theirs), soldiers(&g)), (3, vec![0; 4]));

    // An older card with vanishing: once as it enters, never as it's suspended or counts down.
    let mut g = multi(4);
    put(&mut g, 0, "Kate Stewart");
    let vision = hand(&mut g, 0, "Ancestral Vision");
    let wurm = hand(&mut g, 0, "Waning Wurm");
    suspend_old(&mut g, vision);
    assert_eq!(soldiers(&g), vec![0; 4]);
    cast_with(&mut g, wurm, first);
    assert_eq!((time(&g, wurm), soldiers(&g)), (2, vec![1, 0, 0, 0]));
    upkeep(&mut g, 0);
    settle(&mut g);
    assert_eq!((time(&g, wurm), time(&g, vision)), (1, 3));
    assert_eq!(soldiers(&g), vec![1, 0, 0, 0]);
}

// ---- after the review ----

#[test]
fn only_the_owner_removing_a_counter_surveils_for_watcher_of_hours() {
    for n in [2, 4] {
        for remover in [1, 0] {
            let mut g = multi(n);
            let watcher = hand(&mut g, 0, "Watcher of Hours");
            let clock = hand(&mut g, remover, "Clockspinning");
            suspend_now(&mut g, 0, watcher);
            if remover == 1 {
                act(&mut g, Action::PassPriority);
            }
            answer(&mut g, Action::Cast(clock));
            answer(&mut g, Action::Target(Target::Object(watcher)));
            resolve_one(&mut g);
            assert_eq!(asked(&g).map(|a| a.0), Some(remover));
            answer(&mut g, Action::Mode(0));
            assert_eq!(time(&g, watcher), 5);
            assert_eq!(g.items.len(), 1 - remover, "\"whenever you remove\"");
        }
        // Aeon Chronicler's "is removed": whoever does it.
        let mut g = multi(n);
        let chronicler = hand(&mut g, 0, "Aeon Chronicler");
        let clock = hand(&mut g, 1, "Clockspinning");
        let x = Action::ActivateX {
            id: chronicler,
            n: 0,
            victim: None,
            x: 3,
        };
        answer(&mut g, x);
        act(&mut g, Action::PassPriority);
        answer(&mut g, Action::Cast(clock));
        answer(&mut g, Action::Target(Target::Object(chronicler)));
        resolve_one(&mut g);
        answer(&mut g, Action::Mode(0));
        assert_eq!((time(&g, chronicler), g.items.len()), (2, 1));
        assert_eq!(g.items[0].controller, 0);
    }
}

#[test]
fn with_two_as_foretolds_the_player_picks_which_one_pays() {
    let with = LpPbWhy::W4cSuspend(W4cSuspendAsk::PayZeroWith);
    for n in [2, 4] {
        let mut g = multi(n);
        let big = put(&mut g, 0, "As Foretold");
        let small = put(&mut g, 0, "As Foretold");
        set_time(&mut g, big, 5);
        set_time(&mut g, small, 1);
        let relic = hand(&mut g, 0, "Bonesplitter");
        let divination = hand(&mut g, 0, "Divination");
        act(&mut g, Action::Cast(relic));
        answer(&mut g, Action::Yes);
        assert_eq!(asked(&g), Some((0, relic, with)));
        assert_eq!(g.legal_actions(), vec![Action::Pick(big), Action::Pick(small)]);
        answer(&mut g, Action::Pick(small));
        settle(&mut g);
        assert_eq!((zone(&g, relic), tapped_lands(&g, 0)), (Zone::Battlefield, 0));
        // The one with five is still there, and the only one that can pay for this: no second question.
        act(&mut g, Action::Cast(divination));
        answer(&mut g, Action::Yes);
        settle(&mut g);
        assert_eq!((zone(&g, divination), tapped_lands(&g, 0)), (Zone::Graveyard, 0));

        // No mana: they're the only way to pay, but which one is still the player's choice.
        let mut g = multi(n);
        let big = put(&mut g, 0, "As Foretold");
        let small = put(&mut g, 0, "As Foretold");
        set_time(&mut g, big, 5);
        set_time(&mut g, small, 1);
        let relic = hand(&mut g, 0, "Bonesplitter");
        tap_out(&mut g, 0);
        answer(&mut g, Action::Cast(relic));
        assert_eq!(asked(&g), Some((0, relic, with)));
        answer(&mut g, Action::Pick(big));
        settle(&mut g);
        assert_eq!(zone(&g, relic), Zone::Battlefield);
        let another = hand(&mut g, 0, "Divination");
        assert!(!can_cast(&g, another), "the one with five is used up");
        let another = hand(&mut g, 0, "Bonesplitter");
        assert!(can_cast(&g, another), "the one with one isn't");
    }
}

#[test]
fn as_foretold_works_once_on_each_players_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let foretold = put(&mut g, 0, "As Foretold");
        set_time(&mut g, foretold, 1);
        let shocks = [0; 3].map(|_| hand(&mut g, 0, "Shock"));
        let why = LpPbWhy::W4cSuspend(W4cSuspendAsk::PayZero);
        act(&mut g, Action::Cast(shocks[0]));
        assert_eq!(asked(&g), Some((0, shocks[0], why)));
        answer(&mut g, Action::Yes);
        run(&mut g, pick(vec![Target::Player(1)]));
        priority_at(&mut g, 1, Step::Main1, 0);
        act(&mut g, Action::Cast(shocks[1]));
        assert_eq!(asked(&g), Some((0, shocks[1], why)), "a new turn");
        answer(&mut g, Action::Yes);
        run(&mut g, pick(vec![Target::Player(1)]));
        assert_eq!(tapped_lands(&g, 0), 0);
        priority_at(&mut g, 1, Step::Main1, 0);
        act(&mut g, Action::Cast(shocks[2]));
        assert!(asked(&g).is_none(), "the same turn");
        run(&mut g, pick(vec![Target::Player(1)]));
        assert_eq!(tapped_lands(&g, 0), 1);
    }
}

#[test]
fn as_foretold_pays_for_a_modal_double_faced_cards_back_face() {
    for n in [2, 4] {
        let mut g = multi(n);
        let foretold = put(&mut g, 0, "As Foretold");
        let card = hand(&mut g, 0, "Wandering Archaic // Explore the Vastlands"); // {5} // {3}
        tap_out(&mut g, 0);
        set_time(&mut g, foretold, 2);
        assert!(!can(&g, Action::CastModal(card, 1)));
        set_time(&mut g, foretold, 3);
        assert!(can(&g, Action::CastModal(card, 1)) && !can_cast(&g, card));
        act(&mut g, Action::CastModal(card, 1));
        settle(&mut g);
        assert_eq!(zone(&g, card), Zone::Graveyard);
    }
}

#[test]
fn the_war_doctor_counts_each_event_once() {
    for n in [2, 4] {
        // "You may exile it ... If you do, exile up to one target creature": two events.
        let mut g = multi(n);
        let doctor = put(&mut g, 0, "The War Doctor");
        let concierge = put(&mut g, 0, "Sinister Concierge");
        let bear = put(&mut g, 1, "Runeclaw Bear");
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        answer(&mut g, Action::Target(Target::Object(concierge)));
        run(&mut g, |g| {
            let want = [Action::Target(Target::Object(bear)), Action::Yes];
            want.into_iter().find(|&a| can(g, a)).unwrap_or(first(g))
        });
        assert_eq!((zone(&g, concierge), zone(&g, bear)), (Zone::Exile, Zone::Exile));
        assert_eq!(time(&g, doctor), 2);
        // "Exile cards ... until" is one at a time (Laelia's ruling): Divination, Forest, and then the
        // sorcery itself.
        let mut g = multi(n);
        let doctor = put(&mut g, 0, "The War Doctor");
        let venture = hand(&mut g, 0, "Venture Forth");
        library_top(&mut g, 0, "Forest");
        library_top(&mut g, 0, "Divination");
        cast_with(&mut g, venture, first);
        assert_eq!((zone(&g, venture), time(&g, doctor)), (Zone::Exile, 3));
        // Cascade too: Forest, then Divination.
        let mut g = multi(n);
        let doctor = put(&mut g, 0, "The War Doctor");
        let elf = hand(&mut g, 0, "Bloodbraid Elf");
        library_top(&mut g, 0, "Divination");
        library_top(&mut g, 0, "Forest");
        cast_with(&mut g, elf, first);
        assert_eq!((zone(&g, elf), time(&g, doctor)), (Zone::Battlefield, 2));
    }
}

#[test]
fn the_war_doctor_counts_each_card_dazzling_sphinx_exiles() {
    for n in [2, 4] {
        let mut g = multi(n);
        let doctor = put(&mut g, 0, "The War Doctor");
        let sphinx = put(&mut g, 0, "Dazzling Sphinx");
        library_top(&mut g, 1, "Divination");
        library_top(&mut g, 1, "Plains");
        library_top(&mut g, 1, "Runeclaw Bear");
        attack(&mut g, &[(sphinx, 1)]);
        advance(&mut g, |g| g.step == Step::CombatDamage && !g.items.is_empty());
        settle(&mut g);
        assert_eq!(time(&g, doctor), 3, "until an instant or sorcery");
    }
}

#[test]
fn the_war_doctor_counts_each_card_transforming_flourish_exiles() {
    for n in [2, 4] {
        let mut g = multi(n);
        let doctor = put(&mut g, 0, "The War Doctor");
        let bear = put(&mut g, 1, "Runeclaw Bear");
        library_top(&mut g, 1, "Divination");
        library_top(&mut g, 1, "Plains");
        library_top(&mut g, 1, "Plains");
        let flourish = hand(&mut g, 0, "Transforming Flourish");
        cast_with(&mut g, flourish, |g| {
            let want = [Action::Target(Target::Object(bear)), Action::No];
            want.into_iter().find(|&a| can(g, a)).unwrap_or(first(g))
        });
        assert_eq!(zone(&g, bear), Zone::Graveyard);
        assert_eq!(time(&g, doctor), 3, "until a nonland card");
    }
}

#[test]
fn the_war_doctor_counts_each_card_tibalts_trickery_exiles() {
    for n in [2, 4] {
        let mut g = multi(n);
        let doctor = put(&mut g, 0, "The War Doctor");
        library_top(&mut g, 0, "Runeclaw Bear");
        let lands = [0; 5].map(|_| library_top(&mut g, 0, "Plains"));
        let spell = hand(&mut g, 0, "Divination");
        let trickery = hand(&mut g, 0, "Tibalt's Trickery");
        act(&mut g, Action::Cast(spell));
        cast_with(&mut g, trickery, pick(vec![Target::Object(spell)]));
        assert_eq!(zone(&g, spell), Zone::Graveyard);
        // One to three are milled, at random; the other lands and the Bear are exiled.
        let milled = lands.iter().filter(|&&x| zone(&g, x) == Zone::Graveyard).count();
        assert!((1..=3).contains(&milled));
        assert_eq!(usize::from(time(&g, doctor)), 5 - milled + 1);
    }
}

/// Casts Clever Concealment on exactly these permanents of player 0.
fn conceal(g: &mut Game, targets: &[ObjId]) {
    let spell = hand(g, 0, "Clever Concealment");
    let targets = targets.to_vec();
    cast_with(g, spell, |g| {
        let l = g.legal_actions();
        let want = targets.iter().map(|&x| Action::Target(Target::Object(x)));
        let mut want = want.filter(|a| l.contains(a));
        let other = l.iter().copied().find(|a| !matches!(a, Action::Target(_)));
        want.next().or(other).unwrap_or(l[0])
    });
}

#[test]
fn the_war_doctor_sees_others_phase_out_together_and_not_himself() {
    for n in [2, 4] {
        let mut g = multi(n);
        let doctor = put(&mut g, 0, "The War Doctor");
        let two = [0; 2].map(|_| put(&mut g, 0, "Runeclaw Bear"));
        conceal(&mut g, &two);
        assert!(two.iter().all(|&x| g.phased_out_now(x)));
        assert_eq!(time(&g, doctor), 1, "one or more: once");
        conceal(&mut g, &[doctor]);
        assert!(g.phased_out_now(doctor));
        assert_eq!(time(&g, doctor), 1, "not himself");
        // Together with another: no trigger, whichever goes first (his ruling).
        for doctor_first in [false, true] {
            let mut g = multi(n);
            let doctor = put(&mut g, 0, "The War Doctor");
            let bear = put(&mut g, 0, "Runeclaw Bear");
            let both = if doctor_first {
                [doctor, bear]
            } else {
                [bear, doctor]
            };
            conceal(&mut g, &both);
            assert!(both.iter().all(|&x| g.phased_out_now(x)));
            assert_eq!(time(&g, doctor), 0, "Doctor first: {doctor_first}");
        }
        // His own exile isn't another card's.
        let mut g = multi(n);
        let doctor = put(&mut g, 0, "The War Doctor");
        let swords = hand(&mut g, 0, "Swords to Plowshares");
        act(&mut g, Action::Cast(swords));
        answer(&mut g, Action::Target(Target::Object(doctor)));
        resolve_one(&mut g);
        assert_eq!((zone(&g, doctor), g.items.len()), (Zone::Exile, 0));
    }
}

#[test]
fn suspending_isnt_activating_an_ability() {
    for n in [2, 4] {
        for name in ["Wheel of Fate", "Nihilith"] {
            let mut g = multi(n);
            put(&mut g, 0, "Rings of Brighthearth");
            put(&mut g, 0, "Zirda, the Dawnwaker");
            let card = hand(&mut g, 0, name);
            suspend_now(&mut g, 0, card); // nothing on the stack: Rings of Brighthearth didn't trigger
            assert!(g.triggered.is_empty());
            assert_eq!(tapped_lands(&g, 0), 2, "{name}: Zirda takes nothing off");
        }
        // An ability still triggers it.
        let mut g = multi(n);
        put(&mut g, 0, "Rings of Brighthearth");
        let doctor = put(&mut g, 0, "The Eleventh Doctor");
        act(&mut g, Action::Activate(doctor, 0));
        answer(&mut g, Action::Target(Target::Object(doctor)));
        assert_eq!(g.items.len(), 2);
    }
}

#[test]
fn the_last_counter_offers_either_half() {
    for n in [2, 4] {
        // Coward // Killer: Killer, free.
        let mut g = multi(n);
        let kang = put(&mut g, 0, "Kang Prime");
        let split = library_top(&mut g, 0, "Coward // Killer");
        let bear = put(&mut g, 1, "Runeclaw Bear");
        attack(&mut g, &[(kang, 1)]);
        settle(&mut g);
        assert_eq!(time(&g, split), 2);
        last_counter(&mut g, 0, split);
        assert!(can_cast(&g, split) && can(&g, Action::CastOmen(split)));
        act(&mut g, Action::CastOmen(split));
        answer(&mut g, Action::Target(Target::Object(bear)));
        settle(&mut g);
        assert_eq!(
            (zone(&g, bear), zone(&g, split)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!(tapped_lands(&g, 0), 0);

        // An Omen half with {X}: X is 0, and it isn't asked.
        let mut g = multi(n);
        let kang = put(&mut g, 0, "Kang Prime");
        let regent = library_top(&mut g, 0, "Scavenger Regent"); // Exude Toxin {X}{B}{B}
        attack(&mut g, &[(kang, 1)]);
        settle(&mut g);
        last_counter(&mut g, 0, regent);
        answer(&mut g, Action::CastOmen(regent));
        assert!(g.decision.is_none());
        settle(&mut g);
        assert_eq!((zone(&g, regent), tapped_lands(&g, 0)), (Zone::Library, 0));
        assert_eq!(zone(&g, kang), Zone::Battlefield);
    }
}
