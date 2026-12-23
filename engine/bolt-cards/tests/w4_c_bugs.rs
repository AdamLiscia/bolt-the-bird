//! Push 4, lane bugs: rules fixes. Helpers copied from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Ability, Effect, Who};
use bolt_core::game::MAX_SEATS;
use bolt_core::rng::Rng;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Event, Filter, Game, Keywords, ObjId, Pending, StackKind,
    Step, Target, When, Zone,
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

// ---------------------------------------------------------------- first strike (CR 510.4)

/// The seat attacked: the only opponent, or seat 2 of four.
fn attacked(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Seat 0 attacks `attacked(n)` with `attackers`; `blocks` are (blocker, attacker). Ends with seat
/// 0's priority in the declare blockers step.
fn to_blocked(g: &mut Game, attackers: &[ObjId], blocks: &[(ObjId, ObjId)]) {
    let q = attacked(g.n_players());
    while g.pending != Pending::DeclareAttackers(0) {
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        if g.n_players() == 2 {
            act(g, Action::Attack(a));
        } else {
            act(g, Action::AttackPlayer(a, q));
        }
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::DeclareBlockers {
        act(g, Action::PassPriority);
    }
    if !blocks.is_empty() {
        assert_eq!(g.pending, Pending::DeclareBlockers(q));
        for &(blocker, attacker) in blocks {
            act(g, Action::Block { blocker, attacker });
        }
    }
    if g.pending == Pending::DeclareBlockers(q) {
        act(g, Action::FinishBlocks);
    }
    assert_eq!((g.step, g.pending), (Step::DeclareBlockers, Pending::Priority(0)));
}

/// Everyone passes until the next step, which is returned.
fn next_step(g: &mut Game) -> Step {
    let now = g.step;
    while g.step == now {
        act(g, Action::PassPriority);
    }
    g.step
}

/// Passes until `p` has priority in this step, then casts `name` (mode `mode`) at `target`.
fn respond(g: &mut Game, p: usize, name: &str, mode: Option<u8>, target: ObjId) {
    supported(name);
    let now = g.step;
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
    let c = hand(g, p, name);
    match mode {
        Some(m) => act(g, Action::CastModal(c, m)),
        None => act(g, Action::Cast(c)),
    };
    run(g, pick(vec![obj(target)]));
    assert_eq!(g.step, now);
}

/// Seat 0's Urborg: "Target creature loses first strike or swampwalk until end of turn."
fn urborg(g: &mut Game, u: ObjId, target: ObjId) {
    let n = g
        .legal_actions()
        .into_iter()
        .find_map(|a| match a {
            Action::Activate(x, n) if x == u => Some(n),
            _ => None,
        })
        .expect("Urborg's ability");
    act(g, Action::Activate(u, n));
    run(g, pick(vec![obj(target)]));
    assert!(!g.keywords(target).has(Keywords::FIRST_STRIKE));
}

fn alive(g: &Game, x: ObjId) -> bool {
    g.obj(x).zone == Zone::Battlefield
}

fn damage(g: &Game, x: ObjId) -> i32 {
    g.obj(x).damage
}

#[test]
fn a_first_strike_blocker_deals_its_damage_first() {
    // CR 510.4: blockers count too.
    supported("Thalia, Heretic Cathar");
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let striker = put(&mut g, attacked(n), "Thalia, Heretic Cathar"); // 3/2 first strike
        to_blocked(&mut g, &[bears], &[(striker, bears)]);
        assert_eq!(next_step(&mut g), Step::FirstStrikeDamage);
        assert!(!alive(&g, bears));
        assert_eq!(next_step(&mut g), Step::CombatDamage);
        assert!(alive(&g, striker));
        assert_eq!(damage(&g, striker), 0, "the Bears died first");
        assert_eq!(life(&g), vec![40; n]);
    }
}

#[test]
fn a_double_strike_blocker_deals_both_hits() {
    supported("Raging Redcap");
    for n in [2, 4] {
        let mut g = multi(n);
        let turtle = put(&mut g, 0, "Aegis Turtle"); // 0/5
        let redcap = put(&mut g, attacked(n), "Raging Redcap"); // 1/2 double strike
        to_blocked(&mut g, &[turtle], &[(redcap, turtle)]);
        assert_eq!(next_step(&mut g), Step::FirstStrikeDamage);
        assert_eq!(damage(&g, turtle), 1);
        assert_eq!(next_step(&mut g), Step::CombatDamage);
        assert_eq!(damage(&g, turtle), 2);
    }
}

#[test]
fn a_first_striker_and_another_creature_block_together() {
    for n in [2, 4] {
        let mut g = multi(n);
        let big = put(&mut g, 0, "Ordinary Bear"); // 4/5
        let striker = put(&mut g, attacked(n), "Thalia, Heretic Cathar");
        let bears = put(&mut g, attacked(n), "Grizzly Bears");
        to_blocked(&mut g, &[big], &[(striker, big), (bears, big)]);
        assert_eq!(next_step(&mut g), Step::FirstStrikeDamage);
        assert_eq!(damage(&g, big), 3, "only Thalia's");
        assert!(alive(&g, striker) && alive(&g, bears));
        assert_eq!(next_step(&mut g), Step::CombatDamage);
        assert!(!alive(&g, big), "3, then the Bears' 2");
        assert!(!alive(&g, striker) && !alive(&g, bears), "2 each");
    }
}

#[test]
fn first_strike_given_after_blocks_counts() {
    for n in [2, 4] {
        for to_attacker in [true, false] {
            let q = attacked(n);
            let mut g = multi(n);
            let a = put(&mut g, 0, "Grizzly Bears");
            let b = put(&mut g, q, "Grizzly Bears");
            to_blocked(&mut g, &[a], &[(b, a)]);
            let (p, on, dies) = if to_attacker { (0, a, b) } else { (q, b, a) };
            respond(&mut g, p, "Kindled Fury", None, on);
            assert_eq!(next_step(&mut g), Step::FirstStrikeDamage);
            assert!(!alive(&g, dies));
            assert_eq!(next_step(&mut g), Step::CombatDamage);
            assert!(alive(&g, on));
            assert_eq!(damage(&g, on), 0);
        }
    }
}

#[test]
fn no_first_strike_step_once_the_only_first_striker_is_gone() {
    for n in [2, 4] {
        let q = attacked(n);
        // A blocker.
        let mut g = multi(n);
        let big = put(&mut g, 0, "Ordinary Bear");
        let striker = put(&mut g, q, "Thalia, Heretic Cathar");
        to_blocked(&mut g, &[big], &[(striker, big)]);
        respond(&mut g, 0, "Lightning Bolt", None, striker);
        assert!(!alive(&g, striker));
        assert_eq!(next_step(&mut g), Step::CombatDamage);
        assert_eq!(damage(&g, big), 0);
        assert_eq!(life(&g), vec![40; n], "still blocked (CR 509.1h)");

        // An attacker.
        let mut g = multi(n);
        let striker = put(&mut g, 0, "Thalia, Heretic Cathar");
        let bears = put(&mut g, 0, "Grizzly Bears");
        to_blocked(&mut g, &[striker, bears], &[]);
        respond(&mut g, q, "Lightning Bolt", None, striker);
        assert!(!alive(&g, striker));
        assert_eq!(next_step(&mut g), Step::CombatDamage);
        assert_eq!(g.players[q].life, 38);
    }
}

#[test]
fn a_first_strike_blocker_still_counts_once_its_attacker_is_gone() {
    // CR 509.1g: it stays a blocking creature.
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let lions = put(&mut g, 0, "Savannah Lions");
        let striker = put(&mut g, q, "Thalia, Heretic Cathar");
        to_blocked(&mut g, &[bears, lions], &[(striker, bears)]);
        respond(&mut g, 0, "Lightning Bolt", None, bears);
        assert_eq!(next_step(&mut g), Step::FirstStrikeDamage);
        assert_eq!(g.players[q].life, 40);
        assert_eq!(next_step(&mut g), Step::CombatDamage);
        assert_eq!(g.players[q].life, 38);
        assert!(alive(&g, striker) && alive(&g, lions));
    }
}

#[test]
fn without_first_strike_there_is_one_damage_step() {
    for n in [2, 4] {
        let mut g = multi(n);
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, attacked(n), "Grizzly Bears");
        to_blocked(&mut g, &[a], &[(b, a)]);
        assert_eq!(next_step(&mut g), Step::CombatDamage);
        assert!(!alive(&g, a) && !alive(&g, b));
    }
}

#[test]
fn losing_first_strike_between_the_damage_steps_gives_no_second_hit() {
    // CR 702.7c.
    supported("Urborg");
    for n in [2, 4] {
        for attacking in [true, false] {
            let q = attacked(n);
            let mut g = multi(n);
            let u = put(&mut g, 0, "Urborg");
            let (p, r) = if attacking { (0, q) } else { (q, 0) };
            let jazal = put(&mut g, p, "Jazal Goldmane"); // 4/4 first strike
            let crab = put(&mut g, r, "Fortress Crab"); // 1/6
            let (a, b) = if attacking { (jazal, crab) } else { (crab, jazal) };
            to_blocked(&mut g, &[a], &[(b, a)]);
            assert_eq!(next_step(&mut g), Step::FirstStrikeDamage);
            assert_eq!((damage(&g, crab), damage(&g, jazal)), (4, 0));
            urborg(&mut g, u, jazal);
            assert_eq!(next_step(&mut g), Step::CombatDamage);
            assert_eq!((damage(&g, crab), damage(&g, jazal)), (4, 1));
        }
    }
}

#[test]
fn losing_double_strike_between_the_damage_steps_gives_no_second_hit() {
    // CR 702.4c.
    supported("Fireshrieker");
    for n in [2, 4] {
        for attacking in [true, false] {
            let q = attacked(n);
            let mut g = multi(n);
            let (p, r) = if attacking { (0, q) } else { (q, 0) };
            let bears = put(&mut g, p, "Grizzly Bears");
            let crab = put(&mut g, r, "Fortress Crab");
            let shrieker = put(&mut g, p, "Fireshrieker"); // equipped creature has double strike
            g.objects[shrieker.0 as usize].attached_to = Some((bears, g.obj(bears).zcc));
            assert!(g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
            let (a, b) = if attacking { (bears, crab) } else { (crab, bears) };
            to_blocked(&mut g, &[a], &[(b, a)]);
            assert_eq!(next_step(&mut g), Step::FirstStrikeDamage);
            assert_eq!((damage(&g, crab), damage(&g, bears)), (2, 0));
            respond(&mut g, 0, "Naturalize", None, shrieker);
            assert!(!g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
            assert_eq!(next_step(&mut g), Step::CombatDamage);
            assert_eq!((damage(&g, crab), damage(&g, bears)), (2, 1));
        }
    }
}

#[test]
fn gaining_first_strike_between_the_damage_steps_keeps_the_regular_hit() {
    // CR 702.7c.
    for n in [2, 4] {
        let q = attacked(n);
        // An attacker.
        let mut g = multi(n);
        let jazal = put(&mut g, 0, "Jazal Goldmane");
        let bears = put(&mut g, 0, "Grizzly Bears");
        to_blocked(&mut g, &[jazal, bears], &[]);
        assert_eq!(next_step(&mut g), Step::FirstStrikeDamage);
        assert_eq!(g.players[q].life, 36);
        respond(&mut g, 0, "Kindled Fury", None, bears);
        assert_eq!(next_step(&mut g), Step::CombatDamage);
        assert_eq!(g.players[q].life, 33, "the Bears' 3, and Jazal no more");

        // A blocker.
        let mut g = multi(n);
        let jazal = put(&mut g, 0, "Jazal Goldmane");
        let crab = put(&mut g, 0, "Fortress Crab");
        let bears = put(&mut g, q, "Grizzly Bears");
        to_blocked(&mut g, &[jazal, crab], &[(bears, crab)]);
        assert_eq!(next_step(&mut g), Step::FirstStrikeDamage);
        assert_eq!(damage(&g, crab), 0);
        respond(&mut g, q, "Kindled Fury", None, bears);
        assert_eq!(next_step(&mut g), Step::CombatDamage);
        assert_eq!((damage(&g, crab), damage(&g, bears)), (3, 1));
    }
}

#[test]
fn a_first_striker_given_double_strike_between_the_damage_steps_hits_again() {
    // CR 702.4d.
    for n in [2, 4] {
        let q = attacked(n);
        // An attacker.
        let mut g = multi(n);
        let jazal = put(&mut g, 0, "Jazal Goldmane");
        to_blocked(&mut g, &[jazal], &[]);
        assert_eq!(next_step(&mut g), Step::FirstStrikeDamage);
        assert_eq!(g.players[q].life, 36);
        respond(&mut g, 0, "Boros Charm", Some(2), jazal);
        assert_eq!(next_step(&mut g), Step::CombatDamage);
        assert_eq!(g.players[q].life, 32);

        // A blocker.
        let mut g = multi(n);
        let crab = put(&mut g, 0, "Fortress Crab");
        let jazal = put(&mut g, q, "Jazal Goldmane");
        to_blocked(&mut g, &[crab], &[(jazal, crab)]);
        assert_eq!(next_step(&mut g), Step::FirstStrikeDamage);
        assert_eq!(damage(&g, crab), 4);
        respond(&mut g, q, "Boros Charm", Some(2), jazal);
        assert_eq!(next_step(&mut g), Step::CombatDamage);
        assert!(!alive(&g, crab));
        assert_eq!(damage(&g, jazal), 1, "one regular hit from the Crab");
    }
}

// ---------------------------------------------------------------- modal spells with flashback

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Snapcaster Mage gives `card`, in seat 0's graveyard, flashback.
fn snapcast(g: &mut Game, card: ObjId) {
    supported("Snapcaster Mage");
    let snap = hand(g, 0, "Snapcaster Mage");
    cast_with(g, snap, pick(vec![obj(card)]));
    assert_eq!(g.pending, Pending::Priority(0));
}

#[test]
fn a_modal_spell_cast_with_flashback_has_its_mode_chosen() {
    // CR 702.34a, 601.2b: Fissure Vent, "Choose one or both".
    supported("Fissure Vent");
    for n in [2, 4] {
        let q = attacked(n);
        for mode in 0..3 {
            let mut g = multi(n);
            let ring = put(&mut g, q, "Sol Ring");
            let land = put(&mut g, q, "Command Tower");
            let vent = graveyard(&mut g, 0, "Fissure Vent");
            assert!(!can(&g, Action::CastModal(vent, mode)), "no flashback yet");
            snapcast(&mut g, vent);
            assert!(!can(&g, Action::CastFlashback(vent)), "not without a mode");
            act(&mut g, Action::CastModal(vent, mode));
            run(&mut g, pick(vec![obj(ring), obj(land)]));
            assert_eq!((!alive(&g, ring), !alive(&g, land)), (mode != 1, mode != 0));
            assert_eq!(g.obj(vent).zone, Zone::Exile, "exiled after its flashback cast");
        }
        // Only modes with legal targets are offered.
        let mut g = multi(n);
        put(&mut g, q, "Sol Ring");
        let vent = graveyard(&mut g, 0, "Fissure Vent");
        snapcast(&mut g, vent);
        assert!(can(&g, Action::CastModal(vent, 0)));
        assert!(!can(&g, Action::CastModal(vent, 1)) && !can(&g, Action::CastModal(vent, 2)));
        // The grant ends with the turn.
        turn_of(&mut g, 4, 1);
        assert!(!can(&g, Action::CastModal(vent, 0)));
    }
}

#[test]
fn past_in_flames_gives_a_modal_spell_a_flashback_with_modes() {
    supported("Past in Flames");
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        let charm = graveyard(&mut g, 0, "Boros Charm");
        let flames = hand(&mut g, 0, "Past in Flames");
        cast_with(&mut g, flames, first);
        assert!(
            (0..3).all(|m| can(&g, Action::CastModal(charm, m)) == (m != 2)),
            "no creature"
        );
        act(&mut g, Action::CastModal(charm, 0));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(g.players[q].life, 36);
        assert_eq!(g.obj(charm).zone, Zone::Exile);
    }
}

#[test]
fn a_blight_spell_cast_with_flashback_still_pays_for_its_better_mode() {
    // CR 118.9d: additional costs apply to an alternative cost too.
    supported("Cinder Strike");
    for n in [2, 4] {
        let q = attacked(n);
        for blight in [false, true] {
            let mut g = multi(n);
            let mine = put(&mut g, 0, "Grizzly Bears");
            let crab = put(&mut g, q, "Fortress Crab"); // 1/6
            let strike = graveyard(&mut g, 0, "Cinder Strike");
            snapcast(&mut g, strike);
            assert!(!can(&g, Action::CastModal(strike, 1)), "only by blighting");
            let how = if blight {
                Action::CastWith(strike, mine)
            } else {
                Action::CastModal(strike, 0)
            };
            act(&mut g, how);
            run(&mut g, pick(vec![obj(crab)]));
            assert_eq!(damage(&g, crab), if blight { 4 } else { 2 });
            assert_eq!(g.power(mine), if blight { 1 } else { 2 });
            assert_eq!(g.obj(strike).zone, Zone::Exile);
        }
    }
}

#[test]
fn a_modal_x_spell_cast_with_flashback_has_its_mode_and_x_chosen() {
    // Kozilek's Command: {X}{C}{C}, "Choose two". Its flashback cost has the X too.
    supported("Kozilek's Command");
    let mut g = multi(2);
    for _ in 0..4 {
        put(&mut g, 0, "Wastes");
    }
    let command = graveyard(&mut g, 0, "Kozilek's Command");
    snapcast(&mut g, command);
    let modal: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::CastModal(c, _) if *c == command))
        .collect();
    assert!(!modal.is_empty());
    act(&mut g, modal[0]);
    assert!(matches!(g.decision, Some(Decision::ChooseCastX { .. })));
    run(&mut g, first);
    assert_eq!(g.obj(command).zone, Zone::Exile);
}

// ---------------------------------------------------------------- a creature that leaves and returns

#[test]
fn a_blocker_that_left_and_returned_is_no_longer_blocking() {
    // CR 400.7, 506.4: it's a new object, not in combat; what it blocked stays blocked (CR 509.1h).
    supported("Cloudshift");
    for n in [2, 4] {
        let q = attacked(n);
        for name in ["Grizzly Bears", "Thalia, Heretic Cathar"] {
            let mut g = multi(n);
            let a = put(&mut g, 0, "Grizzly Bears");
            let b = put(&mut g, q, name);
            to_blocked(&mut g, &[a], &[(b, a)]);
            respond(&mut g, q, "Cloudshift", None, b);
            assert!(alive(&g, b));
            assert_eq!(
                next_step(&mut g),
                Step::CombatDamage,
                "{name}: no first striker in combat"
            );
            assert!(alive(&g, a) && alive(&g, b));
            assert_eq!((damage(&g, a), damage(&g, b)), (0, 0), "{name}");
            assert_eq!(life(&g), vec![40; n], "still blocked");
        }
    }
}

#[test]
fn an_attacker_that_left_and_returned_is_no_longer_attacking() {
    // CR 400.7, 506.4.
    for n in [2, 4] {
        let q = attacked(n);
        for blocked in [true, false] {
            let mut g = multi(n);
            let a = put(&mut g, 0, "Grizzly Bears");
            let b = put(&mut g, q, "Grizzly Bears");
            let blocks = if blocked { vec![(b, a)] } else { vec![] };
            to_blocked(&mut g, &[a], &blocks);
            respond(&mut g, 0, "Cloudshift", None, a);
            assert_eq!(next_step(&mut g), Step::CombatDamage);
            assert!(alive(&g, a) && alive(&g, b));
            assert_eq!((damage(&g, a), damage(&g, b)), (0, 0));
            assert_eq!(life(&g), vec![40; n]);
        }
    }
}

// ---------------------------------------------------------------- "that creature is attacking"

/// Seat 0 attacks `attacked(n)`, or its planeswalker `walker`, with `a` alone; seat 0 has priority
/// with any attack triggers on the stack.
fn attack_with(g: &mut Game, a: ObjId, walker: Option<ObjId>) {
    while g.pending != Pending::DeclareAttackers(0) {
        act(g, Action::PassPriority);
    }
    let how = match walker {
        Some(w) => Action::AttackPlaneswalker(a, w),
        None if g.n_players() == 2 => Action::Attack(a),
        None => Action::AttackPlayer(a, attacked(g.n_players())),
    };
    act(g, how);
    act(g, Action::FinishAttacks);
    assert_eq!(
        (g.step, g.pending),
        (Step::DeclareAttackers, Pending::Priority(0))
    );
}

/// With priority, seat 0 casts `name` at `target` and only that resolves.
fn in_response(g: &mut Game, name: &str, target: ObjId) {
    supported(name);
    let c = hand(g, 0, name);
    let under = g.items.len();
    act(g, Action::Cast(c));
    act(g, Action::Target(obj(target)));
    assert_eq!(g.items.len(), under + 1);
    while g.items.len() > under {
        act(g, Action::PassPriority);
    }
}

#[test]
fn cavalcade_hits_what_the_attacker_was_attacking_once_it_is_gone() {
    // CR 608.2h: last known information.
    supported("Cavalcade of Calamity");
    for n in [2, 4] {
        let q = attacked(n);
        let one_less = |hit: bool| {
            let mut l = vec![40; n];
            l[q] -= hit as i32;
            l
        };
        // A player attacked: the attacker killed, or returned as a new object, or still there.
        for answer in [Some("Murder"), Some("Cloudshift"), None] {
            let mut g = multi(n);
            put(&mut g, 0, "Cavalcade of Calamity");
            let a = put(&mut g, 0, "Memnite"); // 1/1
            attack_with(&mut g, a, None);
            assert_eq!(g.items.len(), 1, "Cavalcade's trigger");
            if let Some(name) = answer {
                in_response(&mut g, name, a);
            }
            settle(&mut g);
            assert_eq!(g.step, Step::DeclareAttackers);
            assert_eq!(life(&g), one_less(true), "{answer:?}");
        }
        // A planeswalker attacked: it is dealt the damage, not its controller; and if it's gone too,
        // nothing is.
        for walker_gone in [false, true] {
            for attacker_gone in [false, true] {
                let mut g = multi(n);
                put(&mut g, 0, "Cavalcade of Calamity");
                let a = put(&mut g, 0, "Memnite");
                let jace = put(&mut g, q, "Jace Beleren");
                g.objects[jace.0 as usize].loyalty = 3;
                attack_with(&mut g, a, Some(jace));
                if attacker_gone {
                    in_response(&mut g, "Murder", a);
                }
                if walker_gone {
                    in_response(&mut g, "Hero's Downfall", jace);
                }
                settle(&mut g);
                assert_eq!(life(&g), one_less(false));
                assert_eq!(alive(&g, jace), !walker_gone);
                if !walker_gone {
                    assert_eq!(g.obj(jace).loyalty, 2, "attacker gone: {attacker_gone}");
                }
            }
        }
    }
}

// ---------------------------------------------------------------- all graveyards

/// `card` in each seat's graveyard, in seat order.
fn in_every_graveyard(g: &mut Game, card: &str) -> Vec<ObjId> {
    (0..g.n_players()).map(|p| graveyard(g, p, card)).collect()
}

/// `cards` that are on the battlefield, in the order they entered.
fn entered_order(g: &Game, cards: &[ObjId]) -> Vec<ObjId> {
    g.battlefield
        .iter()
        .copied()
        .filter(|x| cards.contains(x))
        .collect()
}

#[test]
fn rise_of_the_dark_realms_takes_creatures_from_every_graveyard() {
    supported("Rise of the Dark Realms");
    for n in [2, 3, 4] {
        for gone in [None, Some(n - 1)] {
            if n == 2 && gone.is_some() {
                continue; // a two-player game ends instead
            }
            let mut g = multi(n);
            let bears = in_every_graveyard(&mut g, "Grizzly Bears");
            let rings = in_every_graveyard(&mut g, "Sol Ring");
            let rise = hand(&mut g, 0, "Rise of the Dark Realms");
            if let Some(q) = gone {
                g.concede(q);
            }
            cast_with(&mut g, rise, first);
            for p in 0..n {
                if gone == Some(p) {
                    assert!(!alive(&g, bears[p]), "seat {p} left the game");
                } else {
                    assert!(alive(&g, bears[p]), "{n} seats: seat {p}'s creature");
                    assert_eq!(g.obj(bears[p]).controller, 0, "under your control");
                }
                assert!(!alive(&g, rings[p]));
            }
        }
    }
}

#[test]
fn the_true_scriptures_takes_creatures_from_every_graveyard() {
    supported("Sheoldred // The True Scriptures");
    for n in [2, 3, 4] {
        let mut g = multi(n);
        let s = put(&mut g, 0, "Sheoldred // The True Scriptures");
        g.objects[s.0 as usize].transformed = true;
        g.objects[s.0 as usize].lore = 2;
        let bears = in_every_graveyard(&mut g, "Grizzly Bears");
        turn_of(&mut g, 3 + n as u32, 0); // chapter III, then its main phase
        for p in 0..n {
            assert!(alive(&g, bears[p]), "{n} seats: seat {p}'s creature");
            assert_eq!(g.obj(bears[p]).controller, 0);
        }
        assert!(alive(&g, s) && !g.obj(s).transformed);
    }
}

#[test]
fn open_the_vaults_returns_cards_from_every_graveyard_to_their_owners() {
    supported("Open the Vaults");
    for n in [2, 3, 4] {
        for gone in [None, Some(n - 1)] {
            if n == 2 && gone.is_some() {
                continue;
            }
            let mut g = multi(n);
            let host = put(&mut g, 0, "Grizzly Bears");
            let rings = in_every_graveyard(&mut g, "Sol Ring");
            let auras = in_every_graveyard(&mut g, "Rancor");
            let bears = in_every_graveyard(&mut g, "Grizzly Bears");
            let vaults = hand(&mut g, 0, "Open the Vaults");
            if let Some(q) = gone {
                g.concede(q);
            }
            let mut asked = Vec::new();
            cast_with(&mut g, vaults, |g| {
                if let Pending::Decide(p) = g.pending {
                    asked.push(p);
                }
                assert!(can(g, Action::Pick(host)));
                Action::Pick(host)
            });
            // CR 101.4: each Aura's owner chooses, the active player first.
            let there: Vec<usize> = (0..n).filter(|&p| gone != Some(p)).collect();
            assert_eq!(asked, there);
            for p in 0..n {
                for c in [rings[p], auras[p]] {
                    assert_eq!(alive(&g, c), gone != Some(p), "{n} seats: seat {p}");
                    if gone != Some(p) {
                        assert_eq!(g.obj(c).controller, p, "under its owner's control");
                    }
                }
                assert!(!alive(&g, bears[p]), "creature cards stay");
            }
        }
    }
}

#[test]
fn with_two_players_seat_0s_cards_still_return_first() {
    // On seat 1's own turn too, where turn order would start with seat 1.
    for (name, card) in [
        ("Rise of the Dark Realms", "Grizzly Bears"),
        ("Open the Vaults", "Sol Ring"),
    ] {
        let mut g = multi(2);
        turn_of(&mut g, 4, 1);
        let cards = in_every_graveyard(&mut g, card);
        let c = hand(&mut g, 1, name);
        cast_with(&mut g, c, first);
        assert_eq!(entered_order(&g, &cards), cards, "{name}");
    }
}

// ---------------------------------------------------------------- cards exiled face down (CR 406.3)

/// A game with its whole event log, kept as the Python binding keeps it.
struct Logged {
    g: Game,
    log: Vec<Event>,
}

impl Logged {
    fn new(n: usize) -> Logged {
        Logged {
            g: game_n(n),
            log: Vec::new(),
        }
    }

    fn act(&mut self, a: Action) {
        self.log.extend(act(&mut self.g, a));
    }

    /// Resolves everything on the stack, answering with the first of `want` that is legal.
    fn run(&mut self, want: &[Action]) {
        let mut guard = 0;
        while !self.g.items.is_empty()
            || !self.g.triggered.is_empty()
            || !matches!(self.g.pending, Pending::Priority(_))
        {
            guard += 1;
            assert!(guard < 500, "stuck at {:?} {:?}", self.g.pending, self.g.decision);
            let l = self.g.legal_actions();
            let a = match self.g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0]),
            };
            self.act(a);
        }
    }

    /// Passes (no attacks or blocks) until `done`.
    fn advance(&mut self, done: impl Fn(&Game) -> bool) {
        let mut guard = 0;
        while !done(&self.g) {
            guard += 1;
            assert!(guard < 2000, "stuck at {:?}", self.g.pending);
            let a = match self.g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&self.g),
            };
            self.act(a);
        }
    }

    /// `c`'s moves, and whether the log names it there (what `events()` in bolt-py asks for).
    fn moves(&self, c: ObjId) -> Vec<(Zone, Zone, bool)> {
        let secret = self.g.secret_moves(&self.log);
        let hidden = self.g.obj(c).zone == Zone::Exile && self.g.exiled_face_down(c);
        let mut v = Vec::new();
        for (i, e) in self.log.iter().enumerate() {
            if let Event::Moved { card, from, to } = *e {
                if card == c {
                    v.push((from, to, !hidden && !secret.contains(&i)));
                }
            }
        }
        v
    }

    /// Only `lookers` may look at `c`, in exile face down: in their own view, and in the search's
    /// copy of the game, where everyone else's holds a guess in its place.
    fn only_seen_by(&self, c: ObjId, lookers: &[usize]) {
        let g = &self.g;
        assert_eq!(g.obj(c).zone, Zone::Exile);
        assert!(g.exiled_face_down(c));
        for p in 0..g.n_players() {
            let looks = lookers.contains(&p);
            assert_eq!(g.exile_hidden_from(p, c), !looks, "seat {p}'s view");
            assert_eq!(g.hidden_face_down(p).iter().any(|e| e.0 == c), !looks);
            let guessed = (0..30).any(|seed| {
                let mut h = g.clone();
                h.determinize(p, seed);
                h.obj(c).def != g.obj(c).def
            });
            assert_eq!(guessed, !looks, "seat {p}'s search");
        }
        assert!(g.exile_hidden_from(usize::MAX, c), "a spectator's view");
    }
}

/// On top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

#[test]
fn a_card_hoarding_broodlord_exiled_is_seen_by_its_controller_alone() {
    supported("Hoarding Broodlord");
    for n in [2, 4] {
        let mut t = Logged::new(n);
        let ring = on_top(&mut t.g, 0, "Sol Ring");
        let lord = hand(&mut t.g, 0, "Hoarding Broodlord");
        t.act(Action::Cast(lord));
        t.run(&[Action::Pick(ring)]);
        t.only_seen_by(ring, &[0]);
        assert_eq!(t.moves(ring), [(Zone::Library, Zone::Exile, false)]);
        // Public once it's cast.
        act(&mut t.g, Action::Cast(ring));
        assert_eq!(t.g.obj(ring).zone, Zone::Stack);
        assert!((0..n).all(|p| !t.g.exile_hidden_from(p, ring)));
        assert_eq!(t.moves(ring)[0], (Zone::Library, Zone::Exile, true));
    }
}

#[test]
fn a_foretold_card_is_seen_by_its_owner_alone() {
    // CR 702.143a: "exile this card from your hand face down".
    supported("Behold the Multiverse");
    for n in [2, 4] {
        let mut t = Logged::new(n);
        let c = hand(&mut t.g, 0, "Behold the Multiverse");
        t.act(Action::Activate(c, 0));
        t.run(&[]);
        let g = &t.g;
        assert_eq!(g.obj(c).zone, Zone::Exile);
        assert!(g.exiled_face_down(c));
        for p in 0..n {
            assert_eq!(g.exile_hidden_from(p, c), p != 0);
            assert_eq!(g.hidden_face_down(p).iter().any(|e| e.0 == c), p != 0);
        }
        assert_eq!(t.moves(c), [(Zone::Hand, Zone::Exile, false)]);
        t.advance(|g| {
            let mine = g.active == 0 && g.turn > 3;
            mine && g.step == Step::Main1 && g.pending == Pending::Priority(0)
        });
        assert!(t.g.exile_hidden_from(1, c));
        t.act(Action::Cast(c));
        assert!(t.moves(c).iter().all(|m| m.2), "public as it's cast");
    }
}

#[test]
fn a_card_hidden_away_is_seen_by_the_permanents_controller() {
    // CR 702.75a, 406.3: whoever controls the permanent may look, and who has looked still may.
    supported("Watcher for Tomorrow");
    for n in [2, 4] {
        let q = attacked(n);
        let mut t = Logged::new(n);
        let ring = on_top(&mut t.g, 0, "Sol Ring");
        let watcher = hand(&mut t.g, 0, "Watcher for Tomorrow");
        t.act(Action::Cast(watcher));
        t.run(&[Action::Pick(ring)]);
        t.only_seen_by(ring, &[0]);
        t.g.objects[watcher.0 as usize].controller = q;
        t.only_seen_by(ring, &[0, q]);
        t.g.objects[watcher.0 as usize].controller = 0;
        // Put into its owner's hand without having been shown: the log names it nowhere.
        let murder = hand(&mut t.g, 0, "Murder");
        t.act(Action::Cast(murder));
        t.run(&[Action::Target(obj(watcher))]);
        assert_eq!(t.g.obj(ring).zone, Zone::Hand);
        assert_eq!(
            t.moves(ring),
            [
                (Zone::Library, Zone::Exile, false),
                (Zone::Exile, Zone::Hand, false)
            ]
        );
    }
}

#[test]
fn nobody_sees_what_necropotence_exiled() {
    supported("Necropotence");
    for n in [2, 4] {
        let mut t = Logged::new(n);
        let ring = on_top(&mut t.g, 0, "Sol Ring");
        let necro = put(&mut t.g, 0, "Necropotence");
        t.act(Action::Activate(necro, 0));
        t.run(&[]);
        t.only_seen_by(ring, &[]);
        t.advance(|g| g.obj(ring).zone != Zone::Exile);
        assert_eq!(t.g.obj(ring).zone, Zone::Hand);
        assert_eq!(
            t.moves(ring),
            [
                (Zone::Library, Zone::Exile, false),
                (Zone::Exile, Zone::Hand, false)
            ]
        );
    }
}

#[test]
fn an_opponents_card_exiled_face_down_is_hidden_from_its_owner_too() {
    supported("Praetor's Grasp");
    supported("Apple of Eden, Isu Relic");
    for n in [2, 4] {
        let q = attacked(n);
        let at = Action::Target(Target::Player(q));
        let mut t = Logged::new(n);
        let ring = on_top(&mut t.g, q, "Sol Ring");
        let grasp = hand(&mut t.g, 0, "Praetor's Grasp");
        t.act(Action::Cast(grasp));
        t.run(&[at, Action::Pick(ring)]);
        t.only_seen_by(ring, &[0]);

        let mut t = Logged::new(n);
        let ring = hand(&mut t.g, q, "Sol Ring");
        let apple = put(&mut t.g, 0, "Apple of Eden, Isu Relic");
        t.act(Action::Activate(apple, 0));
        t.run(&[at]);
        t.only_seen_by(ring, &[0]);
        t.advance(|g| g.obj(ring).zone != Zone::Exile);
        assert_eq!(
            t.moves(ring),
            [(Zone::Hand, Zone::Exile, false), (Zone::Exile, Zone::Hand, false)]
        );
    }
}

#[test]
fn a_land_rev_exiled_is_still_seen_by_revs_controller() {
    // Nobody can play it, but Rev's controller looked at it (CR 406.3).
    supported("Rev, Tithe Extractor");
    for n in [2, 4] {
        let q = attacked(n);
        let mut t = Logged::new(n);
        t.g.multi_combat = n > 2;
        let land = on_top(&mut t.g, q, "Command Tower");
        let rev = put(&mut t.g, 0, "Rev, Tithe Extractor");
        t.advance(|g| matches!(g.pending, Pending::DeclareAttackers(0)));
        t.act(if n == 2 {
            Action::Attack(rev)
        } else {
            Action::AttackPlayer(rev, q)
        });
        t.act(Action::FinishAttacks);
        t.advance(|g| g.step == Step::Main2);
        t.only_seen_by(land, &[0]);
    }
}

#[test]
fn cards_that_only_pass_through_exile_face_down_stay_secret() {
    supported("Scroll Rack");
    supported("Beseech the Mirror");
    for n in [2, 4] {
        let mut t = Logged::new(n);
        let ring = hand(&mut t.g, 0, "Sol Ring");
        let rack = put(&mut t.g, 0, "Scroll Rack");
        t.act(Action::Activate(rack, 0));
        t.advance(|g| matches!(g.decision, Some(Decision::ScrollRackExile { .. })));
        let other = hand(&mut t.g, 0, "Island");
        t.act(Action::Pick(ring));
        t.only_seen_by(ring, &[0]);
        assert_eq!(t.g.obj(other).zone, Zone::Hand);
        t.run(&[Action::No]);
        assert_eq!(t.g.obj(ring).zone, Zone::Library);
        assert_eq!(
            t.moves(ring),
            [
                (Zone::Hand, Zone::Exile, false),
                (Zone::Exile, Zone::Library, false)
            ]
        );

        let mut t = Logged::new(n);
        let ring = on_top(&mut t.g, 0, "Sol Ring");
        let beseech = hand(&mut t.g, 0, "Beseech the Mirror");
        t.act(Action::Cast(beseech));
        t.run(&[Action::Pick(ring)]);
        assert_eq!(t.g.obj(ring).zone, Zone::Hand);
        assert_eq!(
            t.moves(ring),
            [
                (Zone::Library, Zone::Exile, false),
                (Zone::Exile, Zone::Hand, false)
            ]
        );
    }
}

#[test]
fn a_card_exiled_face_up_is_seen_by_everyone() {
    // Imprint exiles face up: Chrome Mox.
    supported("Chrome Mox");
    for n in [2, 4] {
        let mut t = Logged::new(n);
        let bolt = hand(&mut t.g, 0, "Lightning Bolt");
        let mox = hand(&mut t.g, 0, "Chrome Mox");
        t.act(Action::Cast(mox));
        t.run(&[Action::Yes, Action::Pick(bolt)]);
        assert_eq!(t.g.obj(bolt).zone, Zone::Exile);
        assert!((0..n).all(|p| !t.g.exile_hidden_from(p, bolt)));
        assert!((0..n).all(|p| t.g.hidden_face_down(p).is_empty()));
        assert_eq!(t.moves(bolt), [(Zone::Hand, Zone::Exile, true)]);
    }
}

#[test]
fn lier_gives_a_modal_spell_a_flashback_with_modes() {
    supported("Lier, Disciple of the Drowned");
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Lier, Disciple of the Drowned");
        let ring = put(&mut g, attacked(n), "Sol Ring");
        let vent = graveyard(&mut g, 0, "Fissure Vent");
        let way = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(*a, Action::CastFromGraveyardAs(c, _) if c == vent))
            .expect("flashback from Lier");
        act(&mut g, way);
        act(&mut g, Action::CastModal(vent, 0));
        run(&mut g, pick(vec![obj(ring)]));
        assert!(!alive(&g, ring));
        assert_eq!(g.obj(vent).zone, Zone::Exile);
    }
}

// ---------------------------------------------------------------- whose legal moves an observation lists

/// The seats that see the moves on offer; a spectator never does.
fn told(g: &Game) -> Vec<usize> {
    assert!(!g.sees_legal_actions(usize::MAX), "a spectator");
    (0..g.n_players()).filter(|&p| g.sees_legal_actions(p)).collect()
}

#[test]
fn only_the_deciding_seat_is_told_the_legal_moves() {
    for n in [2, 4] {
        let mut g = game_n(n);
        assert_eq!(told(&g), [0]);
        for p in 1..n {
            act(&mut g, Action::PassPriority);
            assert_eq!(g.pending, Pending::Priority(p));
            assert_eq!(told(&g), [p]);
        }
    }
}

#[test]
fn a_choice_made_for_another_player_is_told_to_both() {
    // Opposition Agent: its controller searches for the player searching (CR 722.2).
    supported("Opposition Agent");
    supported("Wood Elves");
    for (n, turn) in [(2, 4), (4, 5)] {
        let q = attacked(n);
        let mut g = game_n(n);
        put(&mut g, 0, "Opposition Agent");
        turn_of(&mut g, turn, q);
        assert_eq!(told(&g), [q]);
        let elves = hand(&mut g, q, "Wood Elves");
        act(&mut g, Action::Cast(elves));
        advance(&mut g, |g| matches!(g.decision, Some(Decision::Search { .. })));
        assert_eq!((g.pending, g.chooser()), (Pending::Decide(q), Some(0)));
        assert_eq!(told(&g), [0, q]);
    }
}

#[test]
fn ashioks_last_ability_offers_only_face_up_cards() {
    // Ashiok, Nightmare Muse: "−7: You may cast up to three spells from among face-up cards your
    // opponents own from exile without paying their mana costs." A foretold card isn't one: CR
    // 702.143a exiles it "from your hand face down".
    supported("Ashiok, Nightmare Muse");
    supported("Behold the Multiverse");
    for (n, theirs, mine) in [(2, 4, 5), (4, 5, 7)] {
        let q = attacked(n);
        let mut g = game_n(n);
        turn_of(&mut g, theirs, q);
        let foretold = hand(&mut g, q, "Behold the Multiverse");
        act(&mut g, Action::Activate(foretold, 0));
        let face_up = g.add_card(q, cid("Sol Ring"), Zone::Exile);
        turn_of(&mut g, mine, 0);
        assert_eq!(g.obj(foretold).zone, Zone::Exile);
        let ashiok = put(&mut g, 0, "Ashiok, Nightmare Muse");
        g.objects[ashiok.0 as usize].loyalty = 7;
        act(&mut g, Action::Loyalty(ashiok, 2));
        advance(&mut g, |g| g.pending == Pending::FreeCast(0));
        assert!(can(&g, Action::Cast(face_up)));
        assert!(!can(&g, Action::Cast(foretold)));
    }
}

// ---------------------------------------------------------------- hidden cards on offer to be cast free
//
// CR 402.3: "A player can't look at the cards in another player's hand". Being told that one of them
// may be cast free (CR 608.2g) shows nobody which card it is, until it's cast (CR 601.2a) or if the
// effect reveals it (CR 701.20a).

/// The seats whose search knows `c`: it's the card it is in every copy `determinize` makes for them.
/// Whatever is guessed, every zone keeps its cards in order, and each player's hidden cards are the
/// same ones, dealt differently.
fn known_to(g: &Game, c: ObjId) -> Vec<usize> {
    let hidden = |g: &Game, p: usize| {
        let mut defs: Vec<usize> = (g.players[p].hand.iter())
            .chain(&g.players[p].library)
            .chain(g.exile.iter().filter(|&&x| g.obj(x).owner == p))
            .map(|&x| g.obj(x).def)
            .collect();
        defs.sort_unstable();
        defs
    };
    let mut knows = Vec::new();
    for viewer in 0..g.n_players() {
        let mut always = true;
        for seed in 0..30 {
            let mut h = g.clone();
            h.determinize(viewer, seed);
            for p in 0..g.n_players() {
                assert_eq!(h.players[p].hand, g.players[p].hand, "seat {p}'s hand");
                assert_eq!(h.players[p].library, g.players[p].library, "seat {p}'s library");
                assert_eq!(hidden(&h, p), hidden(g, p), "seat {p}'s hidden cards");
            }
            for &x in &g.players[viewer].hand {
                assert_eq!(h.obj(x).def, g.obj(x).def, "seat {viewer}'s own hand");
            }
            always &= h.obj(c).def == g.obj(c).def;
        }
        if always {
            knows.push(viewer);
        }
    }
    knows
}

fn everyone(g: &Game) -> Vec<usize> {
    (0..g.n_players()).collect()
}

fn to_free_cast(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::FreeCast(p));
}

#[test]
fn a_card_in_hand_that_may_be_cast_free_is_known_to_its_owner_alone() {
    // Rishkar's Expertise: "You may cast a spell with mana value 5 or less from your hand without
    // paying its mana cost."
    supported("Rishkar's Expertise");
    for (n, theirs) in [(2, 4), (4, 5)] {
        for p in [0, attacked(n)] {
            let mut g = game_n(n);
            if p != 0 {
                turn_of(&mut g, theirs, p);
            }
            put(&mut g, p, "Savannah Lions");
            let bolt = hand(&mut g, p, "Lightning Bolt");
            let ring = hand(&mut g, p, "Sol Ring");
            let expertise = hand(&mut g, p, "Rishkar's Expertise");
            assert_eq!(known_to(&g, bolt), [p]);
            act(&mut g, Action::Cast(expertise));
            to_free_cast(&mut g, p);
            assert!(can(&g, Action::Cast(bolt)) && can(&g, Action::Cast(ring)));
            assert_eq!(known_to(&g, bolt), [p]);
            assert_eq!(known_to(&g, ring), [p]);
            // Cast, it's public; the other one still isn't.
            act(&mut g, Action::Cast(ring));
            assert_eq!(g.obj(ring).zone, Zone::Stack);
            assert_eq!(known_to(&g, ring), everyone(&g));
            assert_eq!(known_to(&g, bolt), [p]);
        }
    }
}

#[test]
fn whoever_controls_the_casters_turn_knows_the_cards_on_offer() {
    // CR 722.4: a player controlling another player can see the cards that player could see; they
    // make that player's choices (CR 722.5), so what they choose from is what's really there.
    supported("Rishkar's Expertise");
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = game_n(n);
        put(&mut g, 0, "Savannah Lions");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let expertise = hand(&mut g, 0, "Rishkar's Expertise");
        act(&mut g, Action::Cast(expertise));
        to_free_cast(&mut g, 0);
        g.lppc.turn_controlled = Some((0, q));
        assert_eq!(g.chooser(), Some(q));
        assert_eq!(known_to(&g, bolt), [0, q]);
    }
}

#[test]
fn cards_looked_at_and_offered_from_a_library_are_known_to_the_looker_alone() {
    // Cosmic Cube: "Whenever you attack, look at the top six cards of your library. You may cast a
    // spell from among them with mana value less than or equal to the greatest power among attacking
    // creatures you control without paying its mana cost."
    supported("Cosmic Cube");
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Cosmic Cube");
        let lions = put(&mut g, 0, "Savannah Lions");
        let ring = on_top(&mut g, 0, "Sol Ring");
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
        attack_with(&mut g, lions, None);
        to_free_cast(&mut g, 0);
        assert!(can(&g, Action::Cast(ring)));
        assert_eq!(known_to(&g, ring), [0]);
    }
}

#[test]
fn a_card_exiled_face_down_and_offered_is_known_to_its_caster_alone() {
    // Beseech the Mirror: "Search your library for a card, exile it face down, then shuffle. If this
    // spell was bargained, you may cast the exiled card without paying its mana cost". CR 406.3.
    supported("Beseech the Mirror");
    for n in [2, 4] {
        let mut g = game_n(n);
        let stone = put(&mut g, 0, "Mind Stone");
        let ring = on_top(&mut g, 0, "Sol Ring");
        let beseech = hand(&mut g, 0, "Beseech the Mirror");
        act(&mut g, Action::CastWith(beseech, stone));
        advance(&mut g, |g| matches!(g.decision, Some(Decision::Search { .. })));
        act(&mut g, Action::Pick(ring));
        to_free_cast(&mut g, 0);
        assert_eq!(g.obj(ring).zone, Zone::Exile);
        assert!(can(&g, Action::Cast(ring)));
        assert_eq!(known_to(&g, ring), [0]);
    }
}

#[test]
fn a_revealed_card_that_may_be_cast_free_is_known_to_everyone() {
    for (n, theirs) in [(2, 4), (4, 5)] {
        // Descendants' Path: "reveal the top card of your library. If it's a creature card that
        // shares a creature type with a creature you control, you may cast it".
        supported("Descendants' Path");
        let mut g = game_n(n);
        put(&mut g, 0, "Descendants' Path");
        put(&mut g, 0, "Hungry Ghoul");
        let crawler = on_top(&mut g, 0, "Gravecrawler");
        assert!(known_to(&g, crawler).is_empty());
        to_free_cast(&mut g, 0);
        assert_eq!(g.obj(crawler).zone, Zone::Library);
        assert_eq!(known_to(&g, crawler), everyone(&g));
        // Rashmi: "reveal the top card of your library. You may cast it without paying its mana cost
        // if it's a spell with lesser mana value."
        supported("Rashmi, Eternities Crafter");
        let mut g = game_n(n);
        put(&mut g, 0, "Rashmi, Eternities Crafter");
        let ring = on_top(&mut g, 0, "Sol Ring");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(bears));
        to_free_cast(&mut g, 0);
        assert_eq!(g.obj(ring).zone, Zone::Library);
        assert_eq!(known_to(&g, ring), everyone(&g));
        // Wild Evocation: "that player reveals a card at random from their hand. [...] Otherwise, the
        // player casts it without paying its mana cost if able."
        supported("Wild Evocation");
        let q = attacked(n);
        let mut g = game_n(n);
        put(&mut g, 0, "Wild Evocation");
        g.players[q].hand.clear();
        let bears = hand(&mut g, q, "Grizzly Bears");
        to_free_cast(&mut g, q);
        assert_eq!((g.turn, g.obj(bears).zone), (theirs, Zone::Hand));
        assert_eq!(known_to(&g, bears), everyone(&g));
    }
}

#[test]
fn a_revealed_miracle_card_stays_known_while_it_may_be_cast() {
    // CR 702.94a: "You may reveal this card from your hand as you draw it [...] When you reveal this
    // card this way, you may cast it by paying [cost] rather than its mana cost."
    supported("Reforge the Soul");
    for n in [2, 4] {
        let mut g = game_n(n);
        let reforge = on_top(&mut g, 0, "Reforge the Soul");
        advance(&mut g, |g| {
            matches!(g.decision, Some(Decision::LpNsMiracleReveal { .. }))
        });
        assert_eq!(known_to(&g, reforge), [0], "not revealed yet");
        act(&mut g, Action::Yes);
        assert_eq!(known_to(&g, reforge), everyone(&g));
        to_free_cast(&mut g, 0);
        assert_eq!(g.obj(reforge).zone, Zone::Hand);
        assert_eq!(known_to(&g, reforge), everyone(&g));
    }
}

#[test]
fn cards_drawn_and_revealed_in_mad_wizards_lair_are_known_to_everyone() {
    // "Draw three cards and reveal them. You may cast one of them without paying its mana cost."
    supported("Nadaar, Selfless Paladin");
    for n in [2, 4] {
        let mut g = game_n(n);
        g.venture[0] = Some((bolt_core::Dungeon::MadMage, 7)); // Deep Mines
        let bolt = on_top(&mut g, 0, "Lightning Bolt");
        let ring = hand(&mut g, 0, "Sol Ring");
        let nadaar = hand(&mut g, 0, "Nadaar, Selfless Paladin");
        act(&mut g, Action::Cast(nadaar));
        to_free_cast(&mut g, 0);
        assert_eq!(g.obj(bolt).zone, Zone::Hand);
        assert!(can(&g, Action::Cast(bolt)) && !can(&g, Action::Cast(ring)));
        assert_eq!(known_to(&g, bolt), everyone(&g));
        assert_eq!(known_to(&g, ring), [0]);
    }
}

/// Passes until seat `p` has priority, in this same step.
fn priority_to(g: &mut Game, p: usize) {
    let now = g.step;
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.step, now);
}

/// Combat is played out to the second main phase.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
}

fn activate(g: &mut Game, x: ObjId, n: usize, target: Option<ObjId>) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(y, m) if *y == x && *m == n))
        .expect("the ability");
    act(g, a);
    run(g, pick(target.map(obj).into_iter().collect()));
}

/// A test card for `p` in zone `to`: `base`'s definition changed by `f`, added to the pool's.
fn custom(g: &mut Game, p: usize, base: &str, to: Zone, f: impl Fn(&mut CardDef)) -> ObjId {
    let mut defs = (*g.defs).clone();
    let mut d = defs[cid(base)].clone();
    d.name = "Test Card".into();
    f(&mut d);
    defs.push(d);
    let k = defs.len() - 1;
    g.defs = std::sync::Arc::new(defs);
    let c = g.add_card(p, k, to);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

// ---------------------------------------------------------------- a blocker leaves combat
//
// CR 509.1h: "A creature remains blocked even if all the creatures blocking it are removed from
// combat." CR 506.4: a permanent is removed from combat if its controller changes, if it phases
// out, or if an effect removes it (regeneration, CR 701.15). `Combat::is_blocked` reads the list of
// blocks, so whatever drops the pair makes the attacker unblocked.

#[test]
fn an_attacker_stays_blocked_when_its_blocker_changes_controller() {
    // Beguiler of Wills: "{T}: Gain control of target creature with power less than or equal to the
    // number of creatures you control."
    supported("Beguiler of Wills");
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let beguiler = put(&mut g, 0, "Beguiler of Wills");
        let wall = put(&mut g, attacked(n), "Aegis Turtle"); // 0/5
        to_blocked(&mut g, &[bears], &[(wall, bears)]);
        activate(&mut g, beguiler, 0, Some(wall));
        assert_eq!(g.obj(wall).controller, 0);
        finish_combat(&mut g);
        assert_eq!(damage(&g, wall), 0, "{n} seats: the Turtle left combat");
        assert_eq!(life(&g), vec![40; n], "{n} seats: the Bears are still blocked");
    }
}

#[test]
fn a_double_striker_stays_blocked_when_kharn_changes_sides() {
    // "If damage would be dealt to Khârn the Betrayer, prevent that damage and an opponent of your
    // choice gains control of it." The first hit moves him; the second has nobody to hit.
    supported("Khârn the Betrayer");
    supported("Raging Redcap");
    for n in [2, 4] {
        let mut g = multi(n);
        let redcap = put(&mut g, 0, "Raging Redcap"); // 1/2 double strike
        let kharn = put(&mut g, attacked(n), "Khârn the Betrayer");
        to_blocked(&mut g, &[redcap], &[(kharn, redcap)]);
        finish_combat(&mut g);
        assert_ne!(g.obj(kharn).controller, attacked(n), "{n} seats: betrayed");
        assert!(alive(&g, redcap), "{n} seats: Khârn left combat before he hit");
        assert_eq!(life(&g), vec![40; n], "{n} seats: the Redcap is still blocked");
    }
}

#[test]
fn an_attacker_stays_blocked_when_its_blocker_phases_out() {
    // March of Swirling Mist: "Up to X target creatures phase out."
    supported("March of Swirling Mist");
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let wall = put(&mut g, attacked(n), "Aegis Turtle");
        to_blocked(&mut g, &[bears], &[(wall, bears)]);
        let march = hand(&mut g, 0, "March of Swirling Mist");
        act(&mut g, Action::CastX(march, 1));
        run(&mut g, pick(vec![obj(wall)]));
        assert!(!g.battlefield.contains(&wall), "phased out");
        finish_combat(&mut g);
        assert_eq!(life(&g), vec![40; n], "{n} seats: the Bears are still blocked");
    }
}

#[test]
fn an_attacker_stays_blocked_when_its_blocker_regenerates() {
    // Twisted Abomination: "{B}: Regenerate this creature."
    supported("Twisted Abomination");
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let zombie = put(&mut g, q, "Twisted Abomination"); // 5/3
        to_blocked(&mut g, &[bears], &[(zombie, bears)]);
        priority_to(&mut g, q);
        activate(&mut g, zombie, 0, None);
        priority_to(&mut g, 0);
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![obj(zombie)]));
        assert!(alive(&g, zombie) && g.obj(zombie).tapped, "regenerated");
        finish_combat(&mut g);
        assert!(alive(&g, bears), "{n} seats: the Abomination left combat");
        assert_eq!(life(&g), vec![40; n], "{n} seats: the Bears are still blocked");
    }
}

/// Takes blocker `x`, seat `q`'s, off the battlefield (Cloudshift brings it back) or phases it out.
fn take_away(g: &mut Game, q: usize, x: ObjId, how: &str) {
    if how == "Viscera Seer" {
        // "Sacrifice a creature: Scry 1."
        supported(how);
        let seer = put(g, q, how);
        priority_to(g, q);
        act(g, Action::ActivateWith(seer, 0, x));
        settle(g);
    } else {
        respond(g, q, how, None, x);
    }
    let there = match how {
        "Cloudshift" => alive(g, x),
        _ => !g.battlefield.contains(&x),
    };
    assert!(there, "{how}");
    let c = g.combat.as_ref().expect("in combat");
    assert!(!c.is_blocking(x), "{how}: no longer blocking (CR 506.4)");
}

const GONE: [&str; 5] = [
    "Cloudshift",
    "Murder",
    "Unsummon",
    "Viscera Seer",
    "Slip Out the Back",
];

#[test]
fn an_attacker_stays_blocked_without_its_only_blocker() {
    // CR 510.1c: "If no creatures are currently blocking it (if, for example, they were destroyed or
    // removed from combat), it assigns no combat damage." CR 702.19e: with trample it "assigns all
    // its damage to the player". Each in both damage steps with double strike (CR 510.4).
    let double = Keywords::DOUBLE_STRIKE;
    for n in [2, 4] {
        let q = attacked(n);
        for how in GONE {
            for (with, lost) in [
                (Keywords::NONE, 0),
                (Keywords::FIRST_STRIKE, 0),
                (double, 0),
                (Keywords::TRAMPLE, 4),
                (double.with(Keywords::TRAMPLE), 8),
            ] {
                let mut g = multi(n);
                let bear = put(&mut g, 0, "Ordinary Bear"); // 4/5
                g.objects[bear.0 as usize].keyword_counters = with;
                let crab = put(&mut g, q, "Fortress Crab"); // 1/6
                to_blocked(&mut g, &[bear], &[(crab, bear)]);
                take_away(&mut g, q, crab, how);
                assert!(g.combat.as_ref().expect("in combat").is_blocked(bear), "{how}");
                finish_combat(&mut g);
                let mut want = vec![40; n];
                want[q] -= lost;
                assert_eq!(life(&g), want, "{how}, {with:?}");
                assert_eq!((damage(&g, bear), damage(&g, crab)), (0, 0), "{how}, {with:?}");
            }
        }
    }
}

#[test]
fn one_of_two_blockers_gone_leaves_the_other_to_take_the_damage() {
    // CR 510.1c: "If exactly one creature is blocking it, it assigns all its combat damage to that
    // creature." With trample, lethal damage to it and the rest to the player (CR 702.19b).
    for n in [2, 4] {
        let q = attacked(n);
        for how in GONE {
            for first_goes in [true, false] {
                for trample in [false, true] {
                    let mut g = multi(n);
                    let bear = put(&mut g, 0, "Ordinary Bear"); // 4/5
                    if trample {
                        g.objects[bear.0 as usize].keyword_counters = Keywords::TRAMPLE;
                    }
                    let goes = put(&mut g, q, "Fortress Crab");
                    let stays = put(&mut g, q, "Raging Redcap"); // 1/2 double strike
                    let mut blocks = vec![(goes, bear), (stays, bear)];
                    if !first_goes {
                        blocks.reverse();
                    }
                    to_blocked(&mut g, &[bear], &blocks);
                    take_away(&mut g, q, goes, how);
                    finish_combat(&mut g);
                    assert_eq!(damage(&g, bear), 2, "{how}: only the Redcap's two hits");
                    assert!(!alive(&g, stays), "{how}");
                    let mut want = vec![40; n];
                    want[q] -= if trample { 2 } else { 0 };
                    assert_eq!(life(&g), want, "{how}, first {first_goes}, trample {trample}");
                }
            }
        }
    }
}

#[test]
fn a_double_striker_stays_blocked_when_its_blocker_goes_between_the_damage_steps() {
    // CR 509.1h, 510.4.
    for n in [2, 4] {
        let q = attacked(n);
        for how in GONE {
            for trample in [false, true] {
                let mut g = multi(n);
                let bear = put(&mut g, 0, "Ordinary Bear"); // 4/5
                let k = if trample {
                    Keywords::TRAMPLE
                } else {
                    Keywords::NONE
                };
                g.objects[bear.0 as usize].keyword_counters = k.with(Keywords::DOUBLE_STRIKE);
                let crab = put(&mut g, q, "Fortress Crab"); // 1/6
                to_blocked(&mut g, &[bear], &[(crab, bear)]);
                assert_eq!(next_step(&mut g), Step::FirstStrikeDamage);
                assert_eq!((damage(&g, crab), life(&g)), (4, vec![40; n]));
                take_away(&mut g, q, crab, how);
                finish_combat(&mut g);
                assert_eq!(damage(&g, bear), 0);
                let mut want = vec![40; n];
                want[q] -= if trample { 4 } else { 0 };
                assert_eq!(life(&g), want, "{how}, trample {trample}");
            }
        }
    }
}

#[test]
fn an_attacker_stays_blocked_when_an_effect_removes_its_blocker_from_combat() {
    supported("Labyrinth of Skophos");
    for n in [2, 4] {
        let q = attacked(n);
        for untap in [false, true] {
            let mut g = multi(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let crab = put(&mut g, q, "Fortress Crab");
            to_blocked(&mut g, &[bears], &[(crab, bears)]);
            // Labyrinth of Skophos: "Remove target attacking or blocking creature from combat." "Remove
            // from combat and untap" on a test card: the live ones take only attackers.
            let by = if untap {
                custom(&mut g, q, "Reconnaissance", Zone::Battlefield, |d| {
                    d.activated[0].ability.targets = vec![Filter::CREATURE];
                })
            } else {
                put(&mut g, q, "Labyrinth of Skophos")
            };
            priority_to(&mut g, q);
            activate(&mut g, by, 0, Some(crab));
            assert!(!g.combat.as_ref().expect("in combat").is_blocking(crab));
            finish_combat(&mut g);
            assert_eq!(life(&g), vec![40; n], "untap: {untap}");
            assert_eq!((damage(&g, bears), damage(&g, crab)), (0, 0));
        }
    }
}

#[test]
fn an_attacker_that_left_after_its_blocker_is_no_longer_blocked() {
    // CR 400.7: back on the battlefield it's a new object, which nothing blocked.
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let crab = put(&mut g, q, "Fortress Crab");
        to_blocked(&mut g, &[bears], &[(crab, bears)]);
        take_away(&mut g, q, crab, "Slip Out the Back");
        priority_to(&mut g, 0);
        in_response(&mut g, "Cloudshift", bears);
        let c = g.combat.as_ref().expect("in combat");
        assert!(!c.attackers.contains(&bears) && !c.is_blocked(bears));
        finish_combat(&mut g);
        assert_eq!(life(&g), vec![40; n]);
    }
}

// ---------------------------------------------------------------- "blocked by" a creature that's gone

/// `g`'s `equipment` attached to `c`.
fn attached(g: &mut Game, p: usize, equipment: &str, c: ObjId) -> ObjId {
    supported(equipment);
    let e = put(g, p, equipment);
    g.objects[e.0 as usize].attached_to = Some((c, g.obj(c).zcc));
    e
}

#[test]
fn sting_stops_giving_first_strike_once_the_goblin_has_left_combat() {
    // "Equipped creature has first strike as long as it's blocking or blocked by a Goblin or Orc."
    // CR 506.4: a creature that left the battlefield, or came back as a new object, isn't blocking.
    for n in [2, 4] {
        let q = attacked(n);
        for how in GONE {
            // The Goblin blocks, with a creature that stays.
            let mut g = multi(n);
            let bear = put(&mut g, 0, "Ordinary Bear");
            attached(&mut g, 0, "Sting, the Glinting Dagger", bear);
            let goblin = put(&mut g, q, "Goblin Bushwhacker");
            let crab = put(&mut g, q, "Fortress Crab");
            assert!(!g.keywords(bear).has(Keywords::FIRST_STRIKE));
            to_blocked(&mut g, &[bear], &[(goblin, bear), (crab, bear)]);
            assert!(
                g.keywords(bear).has(Keywords::FIRST_STRIKE),
                "blocked by a Goblin"
            );
            take_away(&mut g, q, goblin, how);
            assert!(!g.keywords(bear).has(Keywords::FIRST_STRIKE), "{how}");
            assert_eq!(next_step(&mut g), Step::CombatDamage, "{how}: no first strike");
        }
        // The Goblin attacks and is blocked by the creature with Sting.
        for how in ["Murder", "Cloudshift"] {
            let mut g = multi(n);
            let goblin = put(&mut g, 0, "Goblin Bushwhacker");
            let crab = put(&mut g, q, "Fortress Crab");
            attached(&mut g, q, "Sting, the Glinting Dagger", crab);
            to_blocked(&mut g, &[goblin], &[(crab, goblin)]);
            assert!(g.keywords(crab).has(Keywords::FIRST_STRIKE), "blocking a Goblin");
            in_response(&mut g, how, goblin);
            assert!(!g.keywords(crab).has(Keywords::FIRST_STRIKE), "{how}");
        }
    }
}

#[test]
fn tinder_wall_hits_only_what_it_is_blocking_now() {
    // "{R}, Sacrifice this creature: It deals 2 damage to target creature it's blocking."
    supported("Tinder Wall");
    for n in [2, 4] {
        let q = attacked(n);
        for moved in ["", "the Wall", "the attacker"] {
            let mut g = multi(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let wall = put(&mut g, q, "Tinder Wall");
            to_blocked(&mut g, &[bears], &[(wall, bears)]);
            match moved {
                "the Wall" => respond(&mut g, q, "Cloudshift", None, wall),
                "the attacker" => in_response(&mut g, "Cloudshift", bears),
                _ => {}
            }
            priority_to(&mut g, q);
            let shoot = g
                .legal_actions()
                .into_iter()
                .find(|a| matches!(a, Action::Activate(x, _) if *x == wall));
            assert_eq!(shoot.is_some(), moved.is_empty(), "{moved} left and returned");
            if let Some(a) = shoot {
                act(&mut g, a);
                assert_eq!(object_targets(&g), vec![bears]);
                run(&mut g, pick(vec![obj(bears)]));
                assert!(!alive(&g, bears) && !alive(&g, wall), "2 damage, once sacrificed");
            }
        }
    }
}

// ---------------------------------------------------------------- "Equip commander" targets

/// `name` for seat 0 on the battlefield, as one of its commanders.
fn commander(g: &mut Game, name: &str, partner: bool) -> ObjId {
    supported(name);
    let c = put(g, 0, name);
    if partner {
        g.partners[0] = Some(c);
    } else {
        g.commanders[0] = Some(c);
    }
    c
}

/// What `e` is attached to.
fn worn_by(g: &Game, e: ObjId) -> Option<ObjId> {
    g.obj(e).attached_to.map(|x| x.0)
}

/// The live cards with "Equip commander" (ability 0) and its cost.
const EQUIP_COMMANDER: [(&str, usize); 2] = [("Commander's Plate", 3), ("Unstable Molecule Suit", 2)];

#[test]
fn a_commander_with_shroud_cannot_be_equipped() {
    // CR 702.6a, 702.6c: equip targets a creature. CR 702.18a: with shroud it can't be the target.
    supported("Lightning Greaves");
    for n in [2, 4] {
        for (name, _) in EQUIP_COMMANDER {
            supported(name);
            let mut g = multi(n);
            let bello = commander(&mut g, "Bello, Bard of the Brambles", false);
            let e = put(&mut g, 0, name);
            assert!(can(&g, Action::Activate(e, 0)));
            attached(&mut g, 0, "Lightning Greaves", bello);
            assert!(!can(&g, Action::Activate(e, 0)), "{name}");
        }
    }
}

#[test]
fn a_commander_that_left_and_returned_is_not_equipped() {
    // CR 400.7, 608.2b: it was the target, and it's a new object now.
    for n in [2, 4] {
        for (name, _) in EQUIP_COMMANDER {
            let mut g = multi(n);
            let bello = commander(&mut g, "Bello, Bard of the Brambles", false);
            let e = put(&mut g, 0, name);
            act(&mut g, Action::Activate(e, 0));
            in_response(&mut g, "Cloudshift", bello);
            settle(&mut g);
            assert!(alive(&g, bello));
            assert_eq!(worn_by(&g, e), None, "{name}");
        }
    }
}

// ---------------------------------------------------------------- "Equip commander" is an equip ability
//
// CR 702.6c: "Equip [quality]" is an equip ability that can target only a creature of that quality;
// what counts for equip abilities (CR 702.6a) counts for it.

fn untapped_lands(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .collect()
}

/// Seat 0 equips `to` with `e`'s "Equip commander" while it has `lands` untapped lands. How many of
/// them it tapped for it.
fn equip_commander(g: &mut Game, e: ObjId, to: ObjId, lands: usize) -> usize {
    for x in g.permanents(0).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
    for x in untapped_lands(g, 0).into_iter().skip(lands) {
        g.objects[x.0 as usize].tapped = true;
    }
    let before = untapped_lands(g, 0).len();
    act(g, Action::Activate(e, 0));
    if let Some(Decision::W3cPEquipCommander { .. }) = g.decision {
        act(g, Action::Pick(to));
    }
    let paid = before - untapped_lands(g, 0).len();
    settle(g);
    assert_eq!(worn_by(g, e), Some(to));
    paid
}

#[test]
fn forge_anew_equips_your_commander_free_and_at_instant_speed() {
    // Forge Anew: "During your turn, you may activate equip abilities any time you could cast an
    // instant. You may pay {0} rather than pay the equip cost of the first equip ability you
    // activate during each of your turns."
    supported("Forge Anew");
    for n in [2, 4] {
        for (name, cost) in EQUIP_COMMANDER {
            for anew in [false, true] {
                let mut g = multi(n);
                let bello = commander(&mut g, "Bello, Bard of the Brambles", false);
                let bears = put(&mut g, 0, "Grizzly Bears");
                let e = put(&mut g, 0, name);
                if anew {
                    put(&mut g, 0, "Forge Anew");
                }
                let bolt = hand(&mut g, 0, "Lightning Bolt");
                act(&mut g, Action::Cast(bolt));
                act(&mut g, Action::Target(Target::Player(attacked(n))));
                assert_eq!((g.items.len(), g.pending), (1, Pending::Priority(0)));
                assert_eq!(can(&g, Action::Activate(e, 0)), anew, "{name}");
                if !anew {
                    settle(&mut g);
                }
                let first = equip_commander(&mut g, e, bello, 25);
                assert_eq!(first, if anew { 0 } else { cost }, "{name}");
                // Only the first is free.
                g.objects[e.0 as usize].attached_to = Some((bears, g.obj(bears).zcc));
                assert_eq!(equip_commander(&mut g, e, bello, 25), cost, "{name}");
            }
        }
    }
}

#[test]
fn equip_discounts_count_for_equip_commander() {
    // Bruenor Battlehammer: "You may pay {0} rather than pay the equip cost of the first equip
    // ability you activate each turn." Bureau Headmaster: equip abilities you activate cost {1} less.
    for (helper, less) in [("Bruenor Battlehammer", 9), ("Bureau Headmaster", 1)] {
        supported(helper);
        for n in [2, 4] {
            for (name, cost) in EQUIP_COMMANDER {
                let mut g = multi(n);
                let bello = commander(&mut g, "Bello, Bard of the Brambles", false);
                put(&mut g, 0, helper);
                let e = put(&mut g, 0, name);
                let paid = equip_commander(&mut g, e, bello, 25);
                assert_eq!(paid, cost.saturating_sub(less), "{helper}, {name}");
            }
        }
    }
}

#[test]
fn equipping_the_commander_cloud_costs_two_less() {
    // Cloud, Planet's Champion: "Equip abilities you activate that target Cloud cost {2} less to
    // activate."
    for n in [2, 4] {
        for (name, cost) in EQUIP_COMMANDER {
            let game = || {
                let mut g = multi(n);
                let bello = commander(&mut g, "Bello, Bard of the Brambles", false);
                let cloud = commander(&mut g, "Cloud, Planet's Champion", true);
                let e = put(&mut g, 0, name);
                (g, bello, cloud, e)
            };
            let (mut g, bello, _, e) = game();
            assert_eq!(equip_commander(&mut g, e, bello, 25), cost, "{name}");
            let (mut g, _, cloud, e) = game();
            assert_eq!(equip_commander(&mut g, e, cloud, 25), cost - 2, "{name}");
            // With mana for Cloud only, Cloud is the only one it can target (CR 601.2h, 602.2b).
            let (mut g, _, cloud, e) = game();
            assert_eq!(equip_commander(&mut g, e, cloud, cost - 2), cost - 2, "{name}");
        }
    }
}

// ---------------------------------------------------------------- what a sacrificed permanent was
//
// CR 608.2h, 603.10a: what a permanent that has left the battlefield was is how it last existed there,
// not what its card says in the graveyard.

/// Seat `p` sacrifices `x` to its new `outlet` (ability 0) and nothing resolves yet.
fn sacrifice_to(g: &mut Game, p: usize, outlet: &str, x: ObjId) {
    supported(outlet);
    let o = put(g, p, outlet);
    priority_to(g, p);
    act(g, Action::ActivateWith(o, 0, x));
    assert!(!g.battlefield.contains(&x));
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

#[test]
fn a_sacrificed_animated_land_was_a_creature() {
    // Mutavault: "This land becomes a 2/2 creature with all creature types until end of turn. It's
    // still a land." Malik: "Whenever an opponent sacrifices a creature, you create a Treasure
    // token." Zodiark: "Whenever a player sacrifices another creature, put a +1/+1 counter on
    // Zodiark." Ravenous Squirrel: "Whenever you sacrifice an artifact or creature, put a +1/+1
    // counter on this creature."
    let cards = [
        "Mutavault",
        "Malik, Grim Manipulator",
        "Zodiark, Umbral God",
        "Ravenous Squirrel",
    ];
    cards.iter().for_each(|c| supported(c));
    for n in [2, 4] {
        for animated in [false, true] {
            let q = attacked(n);
            let mut g = multi(n);
            put(&mut g, 0, "Malik, Grim Manipulator");
            let zodiark = put(&mut g, 0, "Zodiark, Umbral God");
            let squirrel = put(&mut g, q, "Ravenous Squirrel");
            let land = put(&mut g, q, "Mutavault");
            if animated {
                let k = g.def_of(land).activated.len() - 1;
                priority_to(&mut g, q);
                activate(&mut g, land, k, None);
                assert!(g.types_of(land).creature);
            }
            let outlet = if animated { "Viscera Seer" } else { "Zuran Orb" };
            sacrifice_to(&mut g, q, outlet, land);
            settle(&mut g);
            let k = usize::from(animated);
            assert_eq!(tokens(&g, 0, "Treasure").len(), k);
            assert_eq!(counters(&g, zodiark), k as i32);
            assert_eq!(counters(&g, squirrel), k as i32);
        }
    }
}

#[test]
fn a_sacrificed_creature_card_that_was_only_a_land_was_no_creature() {
    // Imprisoned in the Moon: "Enchanted permanent is a colorless land with "{T}: Add {C}" and loses
    // all other card types and abilities." Scouring Swarm: "Whenever you sacrifice a land, create a
    // tapped token that's a copy of this creature if seven or more land cards are in your graveyard.
    // Otherwise, create a tapped 1/1 black Insect creature token with flying."
    supported("Imprisoned in the Moon");
    supported("Scouring Swarm");
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        put(&mut g, 0, "Malik, Grim Manipulator");
        let zodiark = put(&mut g, 0, "Zodiark, Umbral God");
        let squirrel = put(&mut g, q, "Ravenous Squirrel");
        put(&mut g, q, "Scouring Swarm");
        let bears = put(&mut g, q, "Grizzly Bears");
        attached(&mut g, 0, "Imprisoned in the Moon", bears);
        assert!(g.types_of(bears).land && !g.types_of(bears).creature);
        sacrifice_to(&mut g, q, "Zuran Orb", bears);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Treasure").len(), 0);
        assert_eq!((counters(&g, zodiark), counters(&g, squirrel)), (0, 0));
        assert_eq!(tokens(&g, q, "Insect").len(), 1);
    }
}

#[test]
fn a_sacrificed_creature_had_the_color_it_was_given() {
    // Nim Deathmantle: "Equipped creature gets +2/+2, has intimidate, and is a black Zombie." Savra:
    // "Whenever you sacrifice a black creature, you may pay 2 life. [...] Whenever you sacrifice a
    // green creature, you may gain 2 life."
    supported("Nim Deathmantle");
    supported("Savra, Queen of the Golgari");
    for n in [2, 4] {
        for p in [0, attacked(n)] {
            for (black, color) in [(false, 4), (true, 2)] {
                let mut g = multi(n);
                let savra = put(&mut g, p, "Savra, Queen of the Golgari");
                let bears = put(&mut g, p, "Grizzly Bears");
                if black {
                    attached(&mut g, p, "Nim Deathmantle", bears);
                }
                sacrifice_to(&mut g, p, "Viscera Seer", bears);
                let whens = &g.def_of(savra).triggers;
                let fired: Vec<When> = (g.items.iter())
                    .chain(&g.triggered)
                    .filter(|i| i.source == savra)
                    .filter_map(|i| match i.kind {
                        StackKind::Trigger(k) => Some(whens[k].when),
                        _ => None,
                    })
                    .collect();
                assert_eq!(fired, [When::YouSacrificeCreatureOfColor(color)]);
            }
        }
    }
}

#[test]
fn a_creature_sacrificed_while_it_was_food_counts_as_food() {
    // Ygra: "Other creatures are Food artifacts in addition to their other types". Nuka-Cola Vending
    // Machine: "Whenever you sacrifice a Food, create a tapped Treasure token." Camellia: "Whenever
    // you sacrifice one or more Foods, create a 1/1 green Squirrel creature token." Crime Novelist:
    // "Whenever you sacrifice an artifact, put a +1/+1 counter on this creature and add {R}."
    let watchers = ["Nuka-Cola Vending Machine", "Camellia, the Seedmiser"];
    watchers.iter().for_each(|c| supported(c));
    supported("Ygra, Eater of All");
    supported("Crime Novelist");
    for n in [2, 4] {
        for p in [0, attacked(n)] {
            for ygra in [false, true] {
                let mut g = multi(n);
                if ygra {
                    put(&mut g, 0, "Ygra, Eater of All");
                }
                watchers.iter().for_each(|c| {
                    put(&mut g, p, c);
                });
                let novelist = put(&mut g, p, "Crime Novelist");
                let bears = put(&mut g, p, "Grizzly Bears");
                sacrifice_to(&mut g, p, "Viscera Seer", bears);
                settle(&mut g);
                let k = usize::from(ygra);
                assert_eq!(tokens(&g, p, "Treasure").len(), k);
                assert_eq!(tokens(&g, p, "Squirrel").len(), k);
                assert_eq!(counters(&g, novelist), k as i32);
            }
        }
    }
}

// ---------------------------------------------------------------- mana for a spell cast face down
//
// CR 702.37c: cast face down, the card is put onto the stack as "a 2/2 creature spell with no text, no
// name, no subtypes, and no mana cost", and that's before its cost is paid (CR 601.2a, 601.2h). So mana
// that may be spent only on some spells looks at that, not at the card.

/// Seat 0 has `helper` and `lands` untapped lands. Whether it may cast `card` face down for {3}; if
/// so, it does, and it's a face-down 2/2 with nothing but `helper` and those lands to pay for it.
fn cast_face_down(n: usize, helper: &str, lands: usize, card: &str) -> bool {
    supported(helper);
    supported(card);
    let mut g = multi(n);
    let helper = put(&mut g, 0, helper);
    for x in untapped_lands(&g, 0).into_iter().skip(lands) {
        g.objects[x.0 as usize].tapped = true;
    }
    let c = hand(&mut g, 0, card);
    if !can(&g, Action::CastAlternative(c)) {
        return false;
    }
    act(&mut g, Action::CastAlternative(c));
    assert!(g.obj(c).face_down);
    assert_eq!(untapped_lands(&g, 0).len(), 0);
    assert_eq!(g.obj(helper).tapped, lands < 3);
    settle(&mut g);
    assert!(g.obj(c).face_down && g.battlefield.contains(&c));
    assert_eq!((g.power(c), g.toughness(c)), (2, 2));
    true
}

#[test]
fn mana_for_elemental_spells_does_not_pay_for_a_face_down_elemental() {
    // Smokebraider: "Add two mana in any combination of colors. Spend this mana only to cast
    // Elemental spells or activate abilities of Elementals."
    for n in [2, 4] {
        assert!(!cast_face_down(n, "Smokebraider", 1, "Root Elemental"));
        assert!(cast_face_down(n, "Smokebraider", 3, "Root Elemental"));
    }
}

#[test]
fn mana_for_big_creature_spells_does_not_pay_for_a_face_down_card() {
    // Helga: "Add X mana of any one color, where X is Helga's power. Spend this mana only to cast
    // creature spells with mana value 4 or greater or creature spells with {X} in their mana costs."
    // CR 202.3b: with no mana cost, its mana value is 0.
    for n in [2, 4] {
        supported("Helga, Skittish Seer");
        supported("Krosan Colossus");
        let mut g = multi(n);
        let helga = put(&mut g, 0, "Helga, Skittish Seer");
        let colossus = hand(&mut g, 0, "Krosan Colossus");
        assert!(can(&g, Action::CastAlternative(colossus)));
        for x in untapped_lands(&g, 0).into_iter().skip(2) {
            g.objects[x.0 as usize].tapped = true;
        }
        assert!(!can(&g, Action::CastAlternative(colossus)));
        act(&mut g, Action::Activate(helga, 4)); // {G}
        assert!(g.obj(helga).tapped && g.power(helga) == 1);
        assert!(!can(&g, Action::CastAlternative(colossus)));
    }
}

#[test]
fn mana_for_creature_spells_pays_for_a_land_card_cast_face_down() {
    // Gwenna: "Add two mana in any combination of colors. Spend this mana only to cast creature
    // spells or activate abilities of creature sources."
    for n in [2, 4] {
        assert!(cast_face_down(n, "Gwenna, Eyes of Gaea", 1, "Zoetic Cavern"));
    }
}

// ---------------------------------------------------------------- "that card" is not a target

#[test]
fn the_great_henge_draws_even_if_the_creature_is_gone() {
    // CR 608.2b, 115.10a: "it" isn't a target, so the ability still resolves; CR 608.2c does the rest.
    supported("The Great Henge");
    for n in [2, 4] {
        for killed in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "The Great Henge");
            let bears = hand(&mut g, 0, "Grizzly Bears");
            act(&mut g, Action::Cast(bears));
            while g.obj(bears).zone == Zone::Stack {
                act(&mut g, Action::PassPriority);
            }
            assert_eq!(
                (g.items.len(), g.pending),
                (1, Pending::Priority(0)),
                "the trigger"
            );
            if killed {
                in_response(&mut g, "Murder", bears);
                assert!(!alive(&g, bears));
            }
            let before = g.players[0].hand.len();
            settle(&mut g);
            assert_eq!(g.players[0].hand.len(), before + 1, "killed: {killed}");
            if !killed {
                assert_eq!(g.power(bears), 3);
            }
        }
    }
}

/// Seat `attacked(n)` discards its one card, a Forest, to seat 0's Magus of the Wheel (the other
/// opponents have no cards), with `name` in play for seat 0. `crypt`: it answers the discard
/// trigger by exiling its own graveyard. Everything then resolves.
fn discard_one(n: usize, name: &str, crypt: bool) -> Game {
    supported(name);
    let q = attacked(n);
    let mut g = multi(n);
    put(&mut g, 0, name);
    let magus = put(&mut g, 0, "Magus of the Wheel");
    let tomb = put(&mut g, q, "Tormod's Crypt");
    for p in 0..n {
        g.players[p].hand.clear();
    }
    let forest = hand(&mut g, q, "Forest");
    act(&mut g, Action::Activate(magus, 0));
    while g.obj(forest).zone == Zone::Hand {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.obj(forest).zone, Zone::Graveyard);
    assert_eq!(g.items.len(), 1, "{name}'s trigger");
    if crypt {
        while g.pending != Pending::Priority(q) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Activate(tomb, 0));
        act(&mut g, Action::Target(Target::Player(q)));
        while g.items.len() > 1 {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.obj(forest).zone, Zone::Exile);
    }
    run(&mut g, yes_or_first);
    g
}

#[test]
fn megrim_punishes_a_discard_whose_card_has_left_the_graveyard() {
    for n in [2, 4] {
        for crypt in [false, true] {
            let mut want = vec![40; n];
            want[attacked(n)] = 38;
            assert_eq!(life(&discard_one(n, "Megrim", crypt)), want, "exiled: {crypt}");
        }
    }
}

#[test]
fn the_other_discard_triggers_work_once_the_card_has_left_the_graveyard() {
    // The discarded card is a Forest; its owner may exile it in response.
    for n in [2, 4] {
        let q = attacked(n);
        for crypt in [false, true] {
            let g = discard_one(n, "Liliana's Caress", crypt);
            assert_eq!(g.players[q].life, 38, "Caress, exiled: {crypt}");
            let g = discard_one(n, "Sangromancer", crypt);
            assert_eq!(g.players[0].life, 43, "Sangromancer, exiled: {crypt}");
            let g = discard_one(n, "Waste Not", crypt);
            assert_eq!(g.players[0].pool.len(), 2, "Waste Not, exiled: {crypt}");
            let g = discard_one(n, "Aclazotz, Deepest Betrayal // Temple of the Dead", crypt);
            assert_eq!(tokens(&g, 0, "Bat").len(), 1, "Aclazotz, exiled: {crypt}");
        }
    }
}

/// Seat 0 has `watcher` and casts `card`; once it has entered, with the trigger on the stack, seat 0
/// answers with `answer` at it, then everything resolves.
fn enter_and_answer(n: usize, watcher: &str, card: &str, answer: Option<&str>) -> (Game, ObjId, ObjId) {
    supported(watcher);
    let mut g = multi(n);
    let w = put(&mut g, 0, watcher);
    let c = hand(&mut g, 0, card);
    act(&mut g, Action::Cast(c));
    while g.obj(c).zone == Zone::Stack {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(
        (g.items.len(), g.pending),
        (1, Pending::Priority(0)),
        "{watcher}'s trigger"
    );
    if let Some(name) = answer {
        in_response(&mut g, name, c);
    }
    (g, w, c)
}

#[test]
fn juniper_order_ranger_grows_without_the_other_creature() {
    for n in [2, 4] {
        // (answer, the Ranger's counters, the Bears' power, if there)
        for (answer, own, power) in [(None, 1, 3), (Some("Murder"), 1, 0), (Some("Cloudshift"), 2, 3)] {
            let (mut g, ranger, bears) = enter_and_answer(n, "Juniper Order Ranger", "Grizzly Bears", answer);
            settle(&mut g);
            assert_eq!(g.obj(ranger).counters, own, "{answer:?}");
            assert_eq!(alive(&g, bears), power > 0);
            if power > 0 {
                // Blinked: a new object (CR 400.7), so only its own arrival's counter.
                assert_eq!(g.power(bears), power, "{answer:?}");
            }
        }
    }
}

#[test]
fn the_sibsig_ceremony_makes_its_token_without_the_creature() {
    for n in [2, 4] {
        for (answer, survives) in [(None, false), (Some("Murder"), false), (Some("Cloudshift"), true)] {
            let (mut g, _, bears) = enter_and_answer(n, "The Sibsig Ceremony", "Grizzly Bears", answer);
            settle(&mut g);
            assert_eq!(alive(&g, bears), survives, "{answer:?}");
            assert_eq!(tokens(&g, 0, "Zombie Druid").len(), 1, "{answer:?}");
        }
    }
}

#[test]
fn soul_machinesmith_and_curio_work_without_the_permanent() {
    for n in [2, 4] {
        for gone in [false, true] {
            let murder = gone.then_some("Murder");
            let (mut g, _, _) = enter_and_answer(n, "Soul of the Harvest", "Grizzly Bears", murder);
            let before = g.players[0].hand.len();
            run(&mut g, yes_or_first);
            assert_eq!(g.players[0].hand.len(), before + 1, "Soul, gone: {gone}");

            let murder = gone.then_some("Murder");
            let (mut g, smith, _) = enter_and_answer(n, "Machinesmith Automaton", "Memnite", murder);
            settle(&mut g);
            assert_eq!(g.obj(smith).counters, 1, "Machinesmith, gone: {gone}");

            // Curio: another permanent that shares a type with it (CR 608.2h), the Lions.
            let (mut g, _, _) = enter_and_answer(n, "Cloudstone Curio", "Grizzly Bears", None);
            let lions = put(&mut g, 0, "Savannah Lions");
            if gone {
                let bears = named(&g, 0, "Grizzly Bears")[0];
                in_response(&mut g, "Murder", bears);
            }
            let mut asked = false;
            run(&mut g, |g| {
                let a = Action::Pick(lions);
                asked |= can(g, a);
                if can(g, a) {
                    a
                } else {
                    first(g)
                }
            });
            assert!(asked, "Curio, gone: {gone}");
            assert_eq!(g.obj(lions).zone, Zone::Hand);
        }
        // "Another artifact": not Machinesmith Automaton itself.
        let mut g = multi(n);
        let smith = hand(&mut g, 0, "Machinesmith Automaton");
        cast_with(&mut g, smith, first);
        assert_eq!(g.obj(smith).counters, 0);
    }
}

#[test]
fn contested_war_zone_goes_to_the_controller_of_a_creature_that_died() {
    supported("Contested War Zone");
    for n in [2, 4] {
        let q = attacked(n);
        for gone in [false, true] {
            let mut g = multi(n);
            let zone = put(&mut g, q, "Contested War Zone");
            let bears = put(&mut g, 0, "Grizzly Bears");
            to_blocked(&mut g, &[bears], &[]);
            assert_eq!(next_step(&mut g), Step::CombatDamage);
            assert_eq!(g.items.len(), 1);
            if gone {
                in_response(&mut g, "Murder", bears);
            }
            settle(&mut g);
            assert_eq!(g.obj(zone).controller, 0, "gone: {gone}");
        }
    }
}

#[test]
fn an_ability_with_a_real_target_is_stopped_by_that_target_only() {
    // CR 608.2b. Warstorm Surge: "it deals damage equal to its power to any target".
    supported("Warstorm Surge");
    for n in [2, 4] {
        let q = attacked(n);
        for (kill_it, kill_target) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut g = multi(n);
            put(&mut g, 0, "Warstorm Surge");
            let crab = put(&mut g, q, "Fortress Crab"); // 1/6
            let bears = hand(&mut g, 0, "Grizzly Bears");
            act(&mut g, Action::Cast(bears));
            while !matches!(g.pending, Pending::ChooseTarget(_)) {
                act(&mut g, Action::PassPriority);
            }
            act(&mut g, Action::Target(obj(crab)));
            if kill_it {
                in_response(&mut g, "Murder", bears);
            }
            if kill_target {
                in_response(&mut g, "Murder", crab);
            }
            settle(&mut g);
            assert_eq!(alive(&g, crab), !kill_target);
            if !kill_target {
                assert_eq!(
                    damage(&g, crab),
                    2,
                    "its power as it last was (CR 608.2h): {kill_it}"
                );
            }
            assert_eq!(life(&g), vec![40; n]);
        }
    }
}

#[test]
fn kess_and_yawgmoths_will_let_modal_spells_be_cast_from_the_graveyard() {
    // CR 601.2b: the mode is chosen as for any cast.
    supported("Kess, Dissident Mage");
    supported("Yawgmoth's Will");
    for n in [2, 4] {
        let q = attacked(n);
        for kess in [true, false] {
            let mut g = multi(n);
            let charm = graveyard(&mut g, 0, "Boros Charm");
            let again = graveyard(&mut g, 0, "Boros Charm");
            assert!(!can(&g, Action::CastModal(charm, 0)));
            if kess {
                put(&mut g, 0, "Kess, Dissident Mage");
            } else {
                let will = hand(&mut g, 0, "Yawgmoth's Will");
                cast_with(&mut g, will, first);
            }
            assert!(can(&g, Action::CastModal(charm, 0)) && can(&g, Action::CastModal(charm, 1)));
            act(&mut g, Action::CastModal(charm, 0));
            run(&mut g, pick(vec![Target::Player(q)]));
            assert_eq!(g.players[q].life, 36);
            assert_eq!(g.obj(charm).zone, Zone::Exile, "exiled instead");
            assert_eq!(
                can(&g, Action::CastModal(again, 0)),
                !kess,
                "Kess: once each turn"
            );
        }
    }
}

// ---------------------------------------------------------------- the last controller (CR 608.2h)

/// Casts `name` from seat 0's hand (`mode` if modal) at `target`, then resolves everything.
fn cast_at(g: &mut Game, name: &str, mode: Option<u8>, target: Target) {
    supported(name);
    let c = hand(g, 0, name);
    act(g, mode.map_or(Action::Cast(c), |m| Action::CastModal(c, m)));
    act(g, Action::Target(target));
    run(g, yes_or_first);
}

#[test]
fn a_stolen_permanents_last_controller_gets_the_token() {
    // CR 608.2h: "its controller" is who last controlled it, not its owner.
    for n in [2, 4] {
        let q = attacked(n);
        let thief = if n > 2 { 1 } else { 0 };
        for (name, mode, token, k) in [
            ("Beast Within", None, "Beast", 1),
            ("Generous Gift", None, "Elephant", 1),
            ("Bovine Intervention", None, "Ox", 1),
            ("Impossible Choice", Some(0), "Officer", 2),
            ("Pongify", None, "Ape", 1),
            ("Ravenform", None, "Bird", 1),
        ] {
            let mut g = multi(n);
            let bears = put(&mut g, q, "Grizzly Bears");
            g.objects[bears.0 as usize].controller = thief;
            cast_at(&mut g, name, mode, Target::Object(bears));
            assert!(!alive(&g, bears));
            assert_eq!(tokens(&g, thief, token).len(), k, "{name}: its last controller");
            assert_eq!(tokens(&g, q, token).len(), 0, "{name}: its owner");
        }
    }
}

#[test]
fn a_countered_spells_controller_gets_the_treasures() {
    // An Offer You Can't Refuse: "Counter target noncreature spell. Its controller creates two Treasure
    // tokens." The spell is seat 0's card, cast by another player.
    supported("An Offer You Can't Refuse");
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        priority_to(&mut g, q);
        let murder = hand(&mut g, q, "Murder");
        let bears = put(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(murder));
        act(&mut g, Action::Target(obj(bears)));
        g.objects[murder.0 as usize].owner = 0;
        respond(&mut g, 0, "An Offer You Can't Refuse", None, murder);
        settle(&mut g);
        assert!(alive(&g, bears), "countered");
        assert_eq!(tokens(&g, q, "Treasure").len(), 2, "its controller");
        assert_eq!(tokens(&g, 0, "Treasure").len(), 0, "its owner");
    }
}

// ---------------------------------------------------------------- Waste Not

/// The black mana and Zombies Waste Not gives seat 0 when seat `attacked(n)` discards `card`, and
/// the cards seat 0 draws from it.
fn waste_not(n: usize, card: &str) -> (usize, usize, usize) {
    let q = attacked(n);
    let mut g = multi(n);
    put(&mut g, 0, "Waste Not");
    let magus = put(&mut g, 0, "Magus of the Wheel");
    for p in 0..n {
        g.players[p].hand.clear();
    }
    let c = hand(&mut g, q, card);
    act(&mut g, Action::Activate(magus, 0));
    while !g.items.is_empty() && g.obj(c).zone == Zone::Hand {
        act(&mut g, Action::PassPriority);
    }
    let before = g.players[0].hand.len();
    settle(&mut g);
    let zombies = tokens(&g, 0, "Zombie").len();
    (g.players[0].pool.len(), zombies, g.players[0].hand.len() - before)
}

#[test]
fn waste_not_sees_a_land_creature_card_as_both() {
    for n in [2, 4] {
        assert_eq!(waste_not(n, "Forest"), (2, 0, 0));
        assert_eq!(waste_not(n, "Grizzly Bears"), (0, 1, 0));
        assert_eq!(waste_not(n, "Murder"), (0, 0, 1));
        assert_eq!(waste_not(n, "Dryad Arbor"), (2, 1, 0), "a land creature card");
    }
}

// ---------------------------------------------------------------- tapping for a cost (CR 115.1)

#[test]
fn a_creature_with_shroud_can_be_tapped_for_a_cost() {
    supported("Earthcraft");
    supported("Argothian Enchantress");
    for n in [2, 4] {
        let mut g = multi(n);
        let craft = put(&mut g, 0, "Earthcraft");
        let e = put(&mut g, 0, "Argothian Enchantress");
        assert!(g.keywords(e).has(Keywords::SHROUD));
        let forest = named(&g, 0, "Forest")[0];
        g.objects[forest.0 as usize].tapped = true;
        assert!(can(&g, Action::ActivateWith(craft, 0, e)));
        act(&mut g, Action::ActivateWith(craft, 0, e));
        act(&mut g, Action::Target(Target::Object(forest)));
        settle(&mut g);
        assert!(g.obj(e).tapped && !g.obj(forest).tapped);
    }
}

// ---------------------------------------------------------------- "return a card" isn't optional

/// Whether the player may decline to take a card, at the first `LookPick` of what's on the stack.
fn may_decline(g: &mut Game) -> bool {
    let mut asked = None;
    run(g, |g| {
        if asked.is_none() && matches!(g.decision, Some(Decision::LookPick { .. })) {
            asked = Some(can(g, Action::No));
        }
        first(g)
    });
    asked.expect("the choice of a card")
}

#[test]
fn a_mandatory_return_from_the_graveyard_cannot_be_declined() {
    for n in [2, 4] {
        for (name, optional) in [
            ("Grapple with the Past", true),
            ("Eccentric Farmer", true),
            ("Pothole Mole", true),
            ("Inspiration from Beyond", false),
            ("Ghostly Dancers", false),
        ] {
            supported(name);
            let mut g = multi(n);
            for card in ["Murder", "Grizzly Bears", "Rancor", "Forest"] {
                graveyard(&mut g, 0, card);
            }
            let c = hand(&mut g, 0, name);
            act(&mut g, Action::Cast(c));
            assert_eq!(may_decline(&mut g), optional, "{name}");
        }
        supported("Takenuma, Abandoned Mire");
        let mut g = multi(n);
        graveyard(&mut g, 0, "Grizzly Bears");
        let t = hand(&mut g, 0, "Takenuma, Abandoned Mire");
        let channel = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Activate(c, _) if *c == t))
            .expect("channel");
        act(&mut g, channel);
        assert!(!may_decline(&mut g), "Takenuma");
    }
}

// ---------------------------------------------------------------- targets before costs (CR 602.2b)

/// Seat 0 activates `card`'s ability `n`, picking `sacrificed` for its cost and `targets`.
fn sacrifice_for(g: &mut Game, card: ObjId, n: usize, sacrificed: &[ObjId], targets: Vec<Target>) {
    act(g, Action::Activate(card, n));
    for &x in sacrificed {
        assert!(matches!(
            g.decision,
            Some(Decision::SacrificeCreaturesForCost { .. })
        ));
        act(g, Action::Pick(x));
    }
    for t in targets {
        assert!(
            sacrificed.iter().all(|&x| alive(g, x)),
            "the cost is paid after the targets are chosen"
        );
        act(g, Action::Target(t));
    }
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::No);
    }
    assert!(sacrificed.iter().all(|&x| !alive(g, x)), "paid");
    settle(g);
}

#[test]
fn priest_of_forgotten_gods_chooses_targets_before_the_sacrifices() {
    supported("Priest of Forgotten Gods");
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        let priest = put(&mut g, 0, "Priest of Forgotten Gods");
        let a = put(&mut g, 0, "Grizzly Bears");
        assert!(
            !can(&g, Action::Activate(priest, 0)),
            "one other creature isn't enough"
        );
        let b = put(&mut g, 0, "Grizzly Bears");
        sacrifice_for(&mut g, priest, 0, &[a, b], vec![Target::Player(q)]);
        assert_eq!(g.players[q].life, 38);
        assert_eq!(g.players[0].life, 40);
    }
}

#[test]
fn whisper_cannot_return_a_creature_sacrificed_for_her_own_cost() {
    // The target is chosen while the two creatures are still on the battlefield.
    supported("Whisper, Blood Liturgist");
    for n in [2, 4] {
        let mut g = multi(n);
        let whisper = put(&mut g, 0, "Whisper, Blood Liturgist");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Savannah Lions");
        assert!(!can(&g, Action::Activate(whisper, 0)), "no target");
        let back = graveyard(&mut g, 0, "Serra Angel");
        act(&mut g, Action::Activate(whisper, 0));
        act(&mut g, Action::Pick(a));
        act(&mut g, Action::Pick(b));
        assert_eq!(object_targets(&g), vec![back]);
        act(&mut g, Action::Target(obj(back)));
        assert!(!alive(&g, a) && !alive(&g, b));
        settle(&mut g);
        assert!(alive(&g, back) && !alive(&g, a) && !alive(&g, b));
    }
}

#[test]
fn a_target_sacrificed_for_the_cost_is_illegal_on_resolution() {
    // Eater of Hope's shape: "Sacrifice two other creatures: ... target creature" (CR 608.2b).
    for n in [2, 4] {
        for own in [false, true] {
            let mut g = multi(n);
            let eater = custom(&mut g, 0, "Priest of Forgotten Gods", Zone::Battlefield, |d| {
                let gain = Effect::GainLife { who: Who::You, n: 3 };
                d.activated[0].ability = Ability::new(vec![Filter::CREATURE], vec![gain]);
            });
            let a = put(&mut g, 0, "Grizzly Bears");
            let b = put(&mut g, 0, "Grizzly Bears");
            let theirs = put(&mut g, attacked(n), "Grizzly Bears");
            let target = if own { a } else { theirs };
            sacrifice_for(&mut g, eater, 0, &[a, b], vec![obj(target)]);
            assert_eq!(
                g.players[0].life,
                if own { 40 } else { 43 },
                "its own sacrifice: {own}"
            );
        }
    }
}

// ---------------------------------------------------------------- "from a single graveyard"

#[test]
fn a_single_graveyard_limits_only_the_graveyard_targets() {
    // Spurnmage Advocate's shape: two cards from one opponent's graveyard, then a creature of anyone's.
    for n in [2, 4] {
        let q = attacked(n);
        let card = set("CMD").unwrap().defs[cid("Soul-Shackled Zombie")].triggers[0]
            .ability
            .targets[0];
        let mut g = multi(n);
        let spell = custom(&mut g, 0, "Damnation", Zone::Hand, |d| {
            let effects = vec![Effect::Exile(0), Effect::Exile(1), Effect::Destroy(2)];
            let mut a = Ability::new(vec![card, card, Filter::CREATURE], effects);
            a.same_graveyard = true;
            d.spell = Some(a);
        });
        let one = graveyard(&mut g, q, "Forest");
        let two = graveyard(&mut g, q, "Island");
        let other = graveyard(&mut g, 0, "Swamp");
        let creatures: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        act(&mut g, Action::Cast(spell));
        act(&mut g, Action::Target(obj(one)));
        let offered = object_targets(&g);
        assert!(
            offered.contains(&two) && !offered.contains(&other),
            "one graveyard"
        );
        act(&mut g, Action::Target(obj(two)));
        let offered = object_targets(&g);
        assert!(
            creatures.iter().all(|c| offered.contains(c)),
            "any creature: {offered:?}"
        );
        act(&mut g, Action::Target(obj(creatures[0])));
        settle(&mut g);
        assert!(!alive(&g, creatures[0]));
        assert_eq!((g.obj(one).zone, g.obj(two).zone), (Zone::Exile, Zone::Exile));
    }
}

// ---------------------------------------------------------------- "a Snake" and "one or more Pirates"

/// `attacks` (attacker, the seat it attacks) are declared and unblocked; how many of `x`'s triggers
/// are on the stack once combat damage has been dealt.
fn triggers_after_damage(g: &mut Game, attacks: &[(ObjId, usize)], x: ObjId) -> usize {
    while g.pending != Pending::DeclareAttackers(0) {
        act(g, Action::PassPriority);
    }
    for &(a, q) in attacks {
        let how = if g.n_players() == 2 {
            Action::Attack(a)
        } else {
            Action::AttackPlayer(a, q)
        };
        act(g, how);
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| {
        g.step == Step::CombatDamage && matches!(g.pending, Pending::Priority(_) | Pending::Decide(_))
    });
    g.items.iter().filter(|i| i.source == x).count()
}

#[test]
fn seshiro_triggers_for_each_snake() {
    // Seshiro: "Whenever a Snake you control deals combat damage to a player, you may draw a card."
    // CR 603.2c: once for each Snake, not once for all of them.
    supported("Seshiro the Anointed");
    supported("Sosuke, Son of Seshiro");
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        let seshiro = put(&mut g, 0, "Seshiro the Anointed");
        let sosuke = put(&mut g, 0, "Sosuke, Son of Seshiro");
        assert_eq!(
            triggers_after_damage(&mut g, &[(seshiro, q), (sosuke, q)], seshiro),
            2
        );
    }
}

#[test]
fn francisco_explores_once_for_each_player_hit() {
    // Francisco: "Whenever one or more Pirates you control deal damage to a player, Francisco
    // explores." CR 603.2c: once for each player.
    supported("Francisco, Fowl Marauder");
    supported("Captain Lannery Storm");
    for n in [2, 4] {
        let q = attacked(n);
        for (other, times) in [(q, 1), (1, if n == 2 { 1 } else { 2 })] {
            let mut g = multi(n);
            let francisco = put(&mut g, 0, "Francisco, Fowl Marauder");
            let storm = put(&mut g, 0, "Captain Lannery Storm");
            let attacks = [(francisco, q), (storm, other)];
            assert_eq!(
                triggers_after_damage(&mut g, &attacks, francisco),
                times,
                "{n} {other}"
            );
        }
    }
}

// ---------------------------------------------------------------- bestow and "for each [creature type]"

#[test]
fn a_bestowed_spirit_is_not_counted_as_a_spirit() {
    // CR 702.103b: bestowed, "it becomes an Aura enchantment", so it's no Spirit. Hallowed Haunting's
    // token: "This token's power and toughness are each equal to the number of Spirits you control."
    supported("Hallowed Haunting");
    supported("Ghostblade Eidolon");
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Hallowed Haunting");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let eidolon = hand(&mut g, 0, "Ghostblade Eidolon");
        act(&mut g, Action::CastAlternative(eidolon));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(g.obj(eidolon).attached_to.map(|x| x.0), Some(bears));
        let token = tokens(&g, 0, "Spirit Cleric")[0];
        assert_eq!(
            (g.power(token), g.toughness(token)),
            (1, 1),
            "only the token itself"
        );
        in_response(&mut g, "Murder", bears);
        assert!(alive(&g, eidolon));
        assert_eq!(
            (g.power(token), g.toughness(token)),
            (2, 2),
            "CR 702.103f: a Spirit again"
        );
    }
}

// ---------------------------------------------------------------- ninjutsu (CR 702.49c)

#[test]
fn a_ninja_attacks_the_player_the_returned_creature_attacked() {
    // CR 702.49c: "the creature with ninjutsu enters attacking the same player, planeswalker, or
    // battle as the creature that was returned".
    supported("Yuffie, Materia Hunter");
    for n in [2, 4] {
        for q in 1..n {
            let mut g = multi(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let yuffie = hand(&mut g, 0, "Yuffie, Materia Hunter");
            while g.pending != Pending::DeclareAttackers(0) {
                act(&mut g, Action::PassPriority);
            }
            let how = if n == 2 {
                Action::Attack(bears)
            } else {
                Action::AttackPlayer(bears, q)
            };
            act(&mut g, how);
            act(&mut g, Action::FinishAttacks);
            advance(&mut g, |g| {
                g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)
            });
            let ninjutsu = g
                .legal_actions()
                .into_iter()
                .find(|a| matches!(a, Action::ActivateWith(c, _, x) if (*c, *x) == (yuffie, bears)))
                .expect("ninjutsu");
            act(&mut g, ninjutsu);
            settle(&mut g);
            assert!(alive(&g, yuffie) && g.obj(yuffie).tapped);
            assert_eq!(g.obj(bears).zone, Zone::Hand);
            assert_eq!(g.defending_player(yuffie), q);
            let hit = g.power(yuffie);
            finish_combat(&mut g);
            let mut want = vec![40; n];
            want[q] -= hit;
            assert_eq!(life(&g), want, "seat {q} was attacked");
        }
    }
}

// ---------------------------------------------------------------- no longer a creature (CR 506.4)

/// Seat `p`'s Zoetic Cavern on the battlefield, face down: a 2/2 creature until it's turned up.
fn cavern_face_down(g: &mut Game, p: usize) -> ObjId {
    supported("Zoetic Cavern");
    let c = put(g, p, "Zoetic Cavern");
    g.objects[c.0 as usize].face_down = true;
    assert_eq!((g.power(c), g.toughness(c)), (2, 2));
    c
}

/// Seat `p` turns its Zoetic Cavern face up ("Morph {2}"): a land and nothing else.
fn cavern_face_up(g: &mut Game, p: usize, c: ObjId) {
    priority_to(g, p);
    act(g, Action::Activate(c, 0));
    settle(g);
    assert!(!g.obj(c).face_down && !g.types_of(c).creature);
}

#[test]
fn an_attacker_that_stops_being_a_creature_leaves_combat() {
    // CR 506.4: a permanent is removed from combat if it "stops being a creature".
    for n in [2, 4] {
        let mut g = multi(n);
        let c = cavern_face_down(&mut g, 0);
        attack_with(&mut g, c, None);
        cavern_face_up(&mut g, 0, c);
        assert!(g.combat.as_ref().is_none_or(|k| !k.attackers.contains(&c)));
        finish_combat(&mut g);
        assert_eq!(life(&g), vec![40; n]);
    }
}

#[test]
fn a_blocker_that_stops_being_a_creature_leaves_combat() {
    // CR 506.4, 509.1h: the attacker stays blocked, and nothing is dealt damage.
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let c = cavern_face_down(&mut g, q);
        to_blocked(&mut g, &[bears], &[(c, bears)]);
        cavern_face_up(&mut g, q, c);
        let k = g.combat.as_ref().expect("in combat");
        assert!(!k.is_blocking(c) && k.is_blocked(bears));
        while g.step != Step::EndCombat {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(life(&g), vec![40; n]);
        assert!(alive(&g, bears) && damage(&g, bears) == 0 && alive(&g, c));
    }
}

// ---------------------------------------------------------------- face-down cards in exile

#[test]
fn crackling_drake_counts_only_face_up_cards_in_exile() {
    // Crackling Drake: "Crackling Drake's power is equal to the total number of instant and sorcery
    // cards you own in exile and in your graveyard." CR 406.3a: a card exiled face down has no
    // characteristics, so it's neither.
    supported("Crackling Drake");
    for n in [2, 4] {
        let mut g = multi(n);
        let drake = put(&mut g, 0, "Crackling Drake");
        assert_eq!(g.power(drake), 0);
        let murder = g.add_card(0, cid("Murder"), Zone::Exile);
        assert_eq!(g.power(drake), 1);
        graveyard(&mut g, 0, "Murder");
        assert_eq!(g.power(drake), 2);
        g.objects[murder.0 as usize].face_down = true;
        assert!(g.exiled_face_down(murder));
        assert_eq!(g.power(drake), 1);
    }
}

// ---------------------------------------------------------------- flashback and additional costs

/// `card` in seat 0's graveyard, with flashback for its mana cost until end of turn if it has none
/// (Snapcaster Mage), and `cards` as seat 0's whole hand.
fn flashback_with(n: usize, card: &str, cards: &[&str]) -> (Game, ObjId, Vec<ObjId>) {
    supported(card);
    let mut g = multi(n);
    g.players[0].hand.clear();
    let c = graveyard(&mut g, 0, card);
    if g.def_of(c).flashback.is_none() {
        let mage = hand(&mut g, 0, "Snapcaster Mage");
        act(&mut g, Action::Cast(mage));
        run(&mut g, pick(vec![obj(c)]));
        assert!(g.obj(c).flashback_eot);
    }
    let cards = cards.iter().map(|x| hand(&mut g, 0, x)).collect();
    (g, c, cards)
}

#[test]
fn a_flashback_spell_discards_for_its_additional_cost() {
    // Electric Revelation: "As an additional cost to cast this spell, discard a card." CR 702.34a:
    // flashback replaces only the mana cost; CR 118.8: an additional cost is paid as well.
    for n in [2, 4] {
        let (g, c, _) = flashback_with(n, "Electric Revelation", &[]);
        assert!(!can(&g, Action::CastFlashback(c)), "nothing to discard");
        let (mut g, c, cards) = flashback_with(n, "Electric Revelation", &["Forest"]);
        assert!(!can(&g, Action::CastFlashback(c)));
        act(&mut g, Action::CastWith(c, cards[0]));
        settle(&mut g);
        assert_eq!(g.obj(cards[0]).zone, Zone::Graveyard);
        assert_eq!(g.players[0].hand.len(), 2);
        assert_eq!(g.obj(c).zone, Zone::Exile);
    }
}

#[test]
fn a_flashback_spell_sacrifices_for_its_additional_cost() {
    // Village Rites: "As an additional cost to cast this spell, sacrifice a creature."
    for n in [2, 4] {
        let (mut g, c, _) = flashback_with(n, "Village Rites", &[]);
        assert!(!can(&g, Action::CastFlashback(c)));
        let mage = named(&g, 0, "Snapcaster Mage")[0];
        act(&mut g, Action::CastWith(c, mage));
        settle(&mut g);
        assert_eq!(g.obj(mage).zone, Zone::Graveyard);
        assert_eq!((g.players[0].hand.len(), g.obj(c).zone), (2, Zone::Exile));
    }
}

#[test]
fn a_flashback_spell_offers_both_ways_to_pay_an_additional_cost() {
    // Bitter Triumph: "As an additional cost to cast this spell, discard a card or pay 3 life."
    for n in [2, 4] {
        for discard in [false, true] {
            let (mut g, c, cards) = flashback_with(n, "Bitter Triumph", &["Forest"]);
            let theirs = put(&mut g, attacked(n), "Grizzly Bears");
            let how = if discard {
                Action::CastWith(c, cards[0])
            } else {
                Action::CastFlashback(c)
            };
            act(&mut g, how);
            run(&mut g, pick(vec![obj(theirs)]));
            assert!(!alive(&g, theirs));
            assert_eq!(g.players[0].life, if discard { 40 } else { 37 });
            assert_eq!(g.players[0].hand.len(), if discard { 0 } else { 1 });
        }
    }
}

#[test]
fn a_flashback_spell_blights_or_pays_the_mana() {
    // Bogslither's Embrace: "As an additional cost to cast this spell, blight 1 or pay {3}."
    for n in [2, 4] {
        let (mut g, c, _) = flashback_with(n, "Bogslither's Embrace", &[]);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, attacked(n), "Grizzly Bears");
        assert!(can(&g, Action::CastFlashback(c)), "{{3}} more");
        act(&mut g, Action::CastWith(c, mine));
        run(&mut g, pick(vec![obj(theirs)]));
        assert!(alive(&g, mine), "blighted, not sacrificed");
        assert_eq!((g.power(mine), g.toughness(mine)), (1, 1));
        assert!(!alive(&g, theirs));
    }
}

#[test]
fn a_flashback_spell_discards_two_cards_for_its_additional_cost() {
    // Cathartic Reunion: "As an additional cost to cast this spell, discard two cards."
    for n in [2, 4] {
        let (g, c, _) = flashback_with(n, "Cathartic Reunion", &["Forest"]);
        assert!(!can(&g, Action::CastFlashback(c)), "one card isn't two");
        let (mut g, c, cards) = flashback_with(n, "Cathartic Reunion", &["Forest", "Island"]);
        act(&mut g, Action::CastFlashback(c));
        for &x in &cards {
            assert!(matches!(g.decision, Some(Decision::DiscardCardsForCost { .. })));
            act(&mut g, Action::Pick(x));
        }
        settle(&mut g);
        assert!(cards.iter().all(|&x| g.obj(x).zone == Zone::Graveyard));
        assert_eq!((g.players[0].hand.len(), g.obj(c).zone), (3, Zone::Exile));
    }
}

// ---------------------------------------------------------------- commander damage (CR 903.10a)

/// Seat 0's commander `name` attacks `attacked(n)` and isn't blocked, `before` having been done in
/// the declare blockers step: the commander damage recorded, their life and their poison counters.
fn commander_hits(n: usize, name: &str, before: impl Fn(&mut Game, ObjId)) -> (i32, i32, i32) {
    let q = attacked(n);
    let mut g = multi(n);
    let c = commander(&mut g, name, false);
    to_blocked(&mut g, &[c], &[]);
    before(&mut g, c);
    finish_combat(&mut g);
    let from = g.commander_damage_from.iter().filter(|e| (e.0, e.1) == (c, q));
    let dealt = from.map(|e| e.2).sum();
    assert_eq!(g.commander_damage[q], dealt);
    (dealt, g.players[q].life, g.players[q].poison)
}

#[test]
fn commander_damage_is_the_damage_dealt_not_the_life_lost() {
    // CR 903.10a: "A player who's been dealt 21 or more combat damage by the same commander over the
    // course of the game loses the game." What the damage does (CR 120.3) doesn't matter.
    for n in [2, 4] {
        let q = attacked(n);
        // Infect, CR 702.90b: "Damage dealt to a player by a source with infect doesn't cause that
        // player to lose life."
        let skithiryx = "Skithiryx, the Blight Dragon";
        assert_eq!(commander_hits(n, skithiryx, |_, _| ()), (4, 40, 4));
        // Flare of Fortitude: "Until end of turn, your life total can't change".
        let locked = |g: &mut Game, c| respond(g, q, "Flare of Fortitude", None, c);
        assert_eq!(commander_hits(n, "Grizzly Bears", locked), (2, 40, 0));
        // Bloodletter of Aclazotz: "If an opponent would lose life during your turn, they lose twice
        // that much life instead." The damage is still 2.
        supported("Bloodletter of Aclazotz");
        let twice = |g: &mut Game, _| {
            put(g, 0, "Bloodletter of Aclazotz");
        };
        assert_eq!(commander_hits(n, "Grizzly Bears", twice), (2, 36, 0));
    }
}

#[test]
fn commander_damage_counts_doubled_and_not_prevented_damage() {
    // CR 120.4: replacement and prevention effects change the damage before it's dealt.
    for n in [2, 4] {
        let q = attacked(n);
        // City on Fire: "it deals triple that damage instead."
        supported("City on Fire");
        let triple = |g: &mut Game, _| {
            put(g, 0, "City on Fire");
        };
        assert_eq!(commander_hits(n, "Grizzly Bears", triple), (6, 34, 0));
        assert_eq!(
            commander_hits(n, "Skithiryx, the Blight Dragon", triple),
            (12, 40, 12)
        );
        // Gisela: "If a source would deal damage to you or a permanent you control, prevent half that
        // damage, rounded up."
        supported("Gisela, Blade of Goldnight");
        let half = |g: &mut Game, _| {
            put(g, q, "Gisela, Blade of Goldnight");
        };
        assert_eq!(commander_hits(n, "Grizzly Bears", half), (1, 39, 0));
        let none = |g: &mut Game, c| respond(g, q, "Darkness", None, c);
        assert_eq!(commander_hits(n, "Grizzly Bears", none), (0, 40, 0));
    }
}

#[test]
fn a_commander_with_infect_wins_at_21_damage() {
    supported("Skithiryx, the Blight Dragon");
    for n in [2, 4] {
        for before in [16, 17] {
            let q = attacked(n);
            let mut g = multi(n);
            let c = commander(&mut g, "Skithiryx, the Blight Dragon", false);
            g.commander_damage_from.push((c, q, before));
            to_blocked(&mut g, &[c], &[]);
            act(&mut g, Action::PassPriority);
            for _ in 1..n {
                if g.pending != Pending::GameOver && g.step == Step::DeclareBlockers {
                    act(&mut g, Action::PassPriority);
                }
            }
            assert_eq!(g.players[q].poison, 4);
            assert_eq!(g.players[q].lost, before == 17, "{before} + 4");
        }
    }
}

// ---------------------------------------------------------------- "that player" with four players

/// Seat 0 attacks with each (attacker, seat attacked); it has priority with the triggers on the stack.
fn attack_seats(g: &mut Game, attacks: &[(ObjId, usize)]) {
    while g.pending != Pending::DeclareAttackers(0) {
        act(g, Action::PassPriority);
    }
    for &(a, q) in attacks {
        let how = if g.n_players() == 2 {
            Action::Attack(a)
        } else {
            Action::AttackPlayer(a, q)
        };
        act(g, how);
    }
    act(g, Action::FinishAttacks);
    // Priority, or an attack trigger's target first (Alesha).
    assert!(matches!(
        g.pending,
        Pending::Priority(0) | Pending::ChooseTarget(0)
    ));
}

#[test]
fn an_attacker_gone_before_its_trigger_resolves_still_names_its_defending_player() {
    // CR 508.5: if the ability of an attacking creature refers to a defending player and it's "no
    // longer attacking", that's the player it was attacking.
    supported("Terisian Mindbreaker"); // "Whenever this creature attacks, defending player mills half ..."
    supported("Kozilek, Butcher of Truth"); // annihilator 4
    supported("Eldrazi Conscription"); // annihilator 2 for the enchanted creature
    for n in [2, 4] {
        for q in 1..n {
            for gone in [false, true] {
                for card in [
                    "Terisian Mindbreaker",
                    "Kozilek, Butcher of Truth",
                    "Grizzly Bears",
                ] {
                    let mut g = multi(n);
                    let a = put(&mut g, 0, card);
                    if card == "Grizzly Bears" {
                        let aura = put(&mut g, 0, "Eldrazi Conscription");
                        g.objects[aura.0 as usize].attached_to = Some((a, g.obj(a).zcc));
                    }
                    let sizes = |g: &Game| -> Vec<(usize, usize)> {
                        (1..n)
                            .map(|p| (g.players[p].library.len(), g.permanents(p).count()))
                            .collect()
                    };
                    let mut want = sizes(&g);
                    attack_seats(&mut g, &[(a, q)]);
                    if gone {
                        in_response(&mut g, "Murder", a);
                        assert!(!alive(&g, a));
                    }
                    settle(&mut g);
                    match card {
                        "Terisian Mindbreaker" => want[q - 1].0 /= 2,
                        "Grizzly Bears" => want[q - 1].1 -= 2,
                        _ => want[q - 1].1 -= 4,
                    }
                    assert_eq!(sizes(&g), want, "{card} attacked {q} of {n}, gone: {gone}");
                }
            }
        }
    }
}

#[test]
fn afflict_makes_the_player_it_attacked_lose_life_even_once_it_is_gone() {
    // CR 702.130a: "Whenever this creature becomes blocked, defending player loses N life."
    supported("Neheb, the Eternal");
    for n in [2, 4] {
        let q = attacked(n);
        for gone in [false, true] {
            let mut g = multi(n);
            let neheb = put(&mut g, 0, "Neheb, the Eternal");
            let wall = put(&mut g, q, "Grizzly Bears");
            to_blocked(&mut g, &[neheb], &[(wall, neheb)]);
            if gone {
                in_response(&mut g, "Murder", neheb);
            }
            settle(&mut g);
            let mut want = vec![40; n];
            want[q] -= 3;
            assert_eq!(life(&g), want, "gone: {gone}");
        }
    }
}

#[test]
fn that_player_is_the_one_the_trigger_is_about() {
    // Each card's "that player" / "them" / "that creature's controller", here seat 2 of four.
    let n = 4;
    let q = attacked(n);
    for (card, does, on_mine) in [
        ("Blood Seeker", "Grizzly Bears", false), // a creature an opponent controls enters: 1
        ("Suture Priest", "Grizzly Bears", false), // "you may have that player lose 1 life"
        ("Nightshade Harvester", "Forest", false), // a land an opponent controls enters: 1
        ("Razorkin Needlehead", "Opt", false),    // an opponent draws a card: 1
        ("Gimli, Counter of Kills", "Murder", false), // a creature an opponent controls dies: 1
        ("Thunderbreak Regent", "Lightning Bolt", true), // an opponent's spell targets a Dragon: 3
        ("Shadow in the Warp", "Sol Ring", false), // an opponent's first noncreature spell: 2
    ] {
        supported(card);
        supported(does);
        let mut g = game_n(n);
        let bears = put(&mut g, q, "Grizzly Bears");
        turn_of(&mut g, 5, q);
        let watcher = put(&mut g, 0, card);
        let c = hand(&mut g, q, does);
        let how = if does == "Forest" {
            Action::PlayLand(c)
        } else {
            Action::Cast(c)
        };
        let at = if on_mine { watcher } else { bears };
        act(&mut g, how);
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            let want = [Action::Target(obj(at)), Action::Yes];
            want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
        });
        let mut want = vec![40; n];
        want[q] -= match card {
            "Thunderbreak Regent" => 3,
            "Shadow in the Warp" => 2,
            _ => 1,
        };
        assert_eq!(life(&g), want, "{card}");
    }
}

#[test]
fn that_player_is_the_one_dealt_combat_damage() {
    // Two attackers at different seats: each trigger is about the player its creature hit.
    supported("Merfolk Windrobber"); // "that player mills a card"
    supported("Liliana's Reaver"); // "that player discards a card"
    supported("Quietus Spike"); // "that player loses half their life, rounded up"
    let mut g = multi(4);
    let robber = put(&mut g, 0, "Merfolk Windrobber");
    let reaver = put(&mut g, 0, "Liliana's Reaver");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let spike = put(&mut g, 0, "Quietus Spike");
    g.objects[spike.0 as usize].attached_to = Some((bears, g.obj(bears).zcc));
    for p in 1..4 {
        hand(&mut g, p, "Forest");
    }
    let counts = |g: &Game| -> Vec<(usize, usize)> {
        (1..4)
            .map(|p| (g.players[p].library.len(), g.players[p].hand.len()))
            .collect()
    };
    let mut want = counts(&g);
    attack_seats(&mut g, &[(robber, 3), (reaver, 2), (bears, 1)]);
    let powers = [robber, reaver].map(|x| g.power(x));
    finish_combat(&mut g);
    want[2].0 -= 1;
    want[1].1 -= 1;
    assert_eq!(counts(&g), want);
    assert_eq!(life(&g), [40, 19, 40 - powers[1], 40 - powers[0]]);
}

// ---------------------------------------------------------------- your own commander, stolen (CR 903.10a)

#[test]
fn your_own_commander_deals_you_commander_damage() {
    // CR 903.10a: "A player who's been dealt 21 or more combat damage by the same commander over the
    // course of the game loses the game", whoever owns that commander.
    supported("Claim the Firstborn");
    for n in [2, 4] {
        for before in [18, 19] {
            let q = attacked(n);
            let mut g = multi(n);
            let c = put(&mut g, q, "Grizzly Bears");
            g.commanders[q] = Some(c);
            let claim = hand(&mut g, 0, "Claim the Firstborn");
            cast_with(&mut g, claim, pick(vec![obj(c)]));
            assert_eq!(g.obj(c).controller, 0);
            g.commander_damage_from.push((c, q, before));
            to_blocked(&mut g, &[c], &[]);
            for _ in 0..n {
                if g.pending != Pending::GameOver && g.step == Step::DeclareBlockers {
                    act(&mut g, Action::PassPriority);
                }
            }
            assert_eq!(g.commander_damage_from, [(c, q, before + 2)]);
            assert_eq!(g.players[q].lost, before == 19, "{before} + 2");
        }
    }
}

// ---------------------------------------------------------------- "that many" of doubled damage

#[test]
fn that_many_is_the_damage_really_dealt() {
    // Captain N'ghathrod: "Whenever a Horror you control deals combat damage to a player, that player
    // mills that many cards." City on Fire: "it deals triple that damage instead." CR 120.4: the
    // damage is dealt as replaced.
    supported("Captain N'ghathrod");
    supported("City on Fire");
    for n in [2, 4] {
        for fire in [false, true] {
            let q = attacked(n);
            let mut g = multi(n);
            let captain = put(&mut g, 0, "Captain N'ghathrod");
            if fire {
                put(&mut g, 0, "City on Fire");
            }
            let dealt = g.power(captain) * if fire { 3 } else { 1 };
            let library = g.players[q].library.len();
            to_blocked(&mut g, &[captain], &[]);
            finish_combat(&mut g);
            assert_eq!(g.players[q].life, 40 - dealt);
            assert_eq!(
                library - g.players[q].library.len(),
                dealt as usize,
                "fire: {fire}"
            );
        }
    }
}

// ---------------------------------------------------------------- put onto the battlefield attacking

#[test]
fn a_creature_put_onto_the_battlefield_attacking_attacks_what_its_controller_chooses() {
    // CR 508.4: "If a creature is put onto the battlefield attacking, its controller chooses which
    // defending player, planeswalker a defending player controls, or battle a defending player
    // protects it's attacking as it enters the battlefield".
    supported("Llanowar Elves");
    supported("Jace Beleren");
    for card in [
        "Kinscaer Sentry",
        "Alesha, Who Smiles at Death",
        "Arthur, Marigold Knight",
        "Ilharg, the Raze-Boar",
    ] {
        supported(card);
        for (n, walker) in [(2, false), (2, true), (4, false), (4, true)] {
            let mut g = multi(n);
            let other = n - 1; // not the seat the source attacks with four players
            let jace = put(&mut g, other, "Jace Beleren");
            g.objects[jace.0 as usize].loyalty = 5;
            if !walker {
                g.objects[jace.0 as usize].controller = 0; // nobody else has a planeswalker
            }
            let source = put(&mut g, 0, card);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let elves = match card {
                "Alesha, Who Smiles at Death" => graveyard(&mut g, 0, "Llanowar Elves"),
                "Arthur, Marigold Knight" => on_top(&mut g, 0, "Llanowar Elves"),
                _ => hand(&mut g, 0, "Llanowar Elves"),
            };
            attack_seats(&mut g, &[(source, attacked(n)), (bears, attacked(n))]);
            let chosen = if walker {
                Action::Pick(jace)
            } else {
                Action::ChoosePlayer(other)
            };
            let mut asked = false;
            run(&mut g, |g: &Game| {
                let l = g.legal_actions();
                if l.contains(&Action::ChoosePlayer(other)) {
                    assert_eq!(l.len(), n - 1 + walker as usize, "every opponent, and Jace");
                    asked = true;
                    return chosen;
                }
                let want = [Action::Target(obj(elves)), Action::Pick(elves), Action::Yes];
                want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
            });
            assert_eq!(asked, n > 2 || walker, "{card}: only if there's a choice");
            assert!(alive(&g, elves) && g.obj(elves).tapped);
            assert_eq!(g.defending_player(elves), other);
            let c = g.combat.as_ref().expect("in combat");
            assert_eq!(c.at_planeswalker.contains(&(elves, jace)), walker);
            finish_combat(&mut g);
            assert_eq!(g.obj(jace).loyalty, if walker { 4 } else { 5 }, "{card}");
            if n > 2 {
                assert_eq!(g.players[other].life, if walker { 40 } else { 39 }, "{card}");
            }
            let turn = g.turn;
            advance(&mut g, |g| g.turn > turn);
            let back = matches!(card, "Arthur, Marigold Knight" | "Ilharg, the Raze-Boar");
            let zone = if back { Zone::Hand } else { Zone::Battlefield };
            assert_eq!(g.obj(elves).zone, zone, "{card}");
        }
    }
}

// ---------------------------------------------------------------- "for each Forest you control"

#[test]
fn a_static_count_sees_changed_land_types() {
    // CR 613.1d: land types change in layer 4, before power and toughness (layer 7) are worked out.
    for card in [
        "Dungrove Elder", // "power and toughness are each equal to the number of Forests you control"
        "Molten Man, Inferno Incarnate", // "+1/+1 for each Mountain you control"
        "Yavimaya, Cradle of Growth", // "Each land is a Forest in addition to its other land types."
        "Dryad of the Ilysian Grove", // "Lands you control are every basic land type in addition ..."
        "Blood Moon",     // "Nonbasic lands are Mountains."
        "Command Tower",
    ] {
        supported(card);
    }
    for n in [2, 4] {
        let q = attacked(n);
        let mut g = multi(n); // five of each basic land for everybody
        let elder = put(&mut g, 0, "Dungrove Elder");
        assert_eq!(g.power(elder), 5);
        put(&mut g, q, "Yavimaya, Cradle of Growth");
        assert_eq!((g.power(elder), g.toughness(elder)), (25, 25));

        let mut g = multi(n);
        let elder = put(&mut g, 0, "Dungrove Elder");
        let man = put(&mut g, 0, "Molten Man, Inferno Incarnate");
        let before = g.power(man);
        put(&mut g, 0, "Dryad of the Ilysian Grove");
        assert_eq!((g.power(elder), g.power(man)), (25, before + 20));

        let mut g = multi(n);
        let man = put(&mut g, 0, "Molten Man, Inferno Incarnate");
        put(&mut g, 0, "Command Tower");
        let before = g.power(man);
        put(&mut g, q, "Blood Moon");
        assert_eq!(g.power(man), before + 1, "Command Tower is a Mountain");
    }
}

// ---------------------------------------------------------------- one of several alternative costs

/// Seat 0's hand holds `card`, with `with` on its battlefield; it casts it for an alternative cost,
/// answering `Decision::ChooseMode` with `answers` in order and naming seat `q` or its Sol Ring as a
/// target. The questions asked, as the modes on offer.
fn cast_alternative(g: &mut Game, card: &str, with: &[&str], answers: &[u8]) -> (ObjId, Vec<Vec<u8>>) {
    supported(card);
    for x in with {
        supported(x);
        put(g, 0, x);
    }
    let q = attacked(g.n_players());
    let ring = put(g, q, "Sol Ring");
    let c = hand(g, 0, card);
    act(g, Action::CastAlternative(c));
    let mut asked = Vec::new();
    run(g, |g: &Game| {
        let l = g.legal_actions();
        if g.decision == Some(Decision::ChooseMode) {
            let mode = |a: &Action| match *a {
                Action::Mode(m) => m,
                _ => panic!("{a:?}"),
            };
            asked.push(l.iter().map(mode).collect());
            return Action::Mode(answers[asked.len() - 1]);
        }
        let want = [Action::Target(Target::Player(q)), Action::Target(obj(ring))];
        want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
    });
    (c, asked)
}

#[test]
fn a_spell_may_be_cast_for_warp_or_for_wubrg() {
    // CR 118.9a: "Only one alternative cost can be applied to any one spell as it's being cast."
    // Tannuk: "Artifact cards and red creature cards in your hand have warp {2}{R}." Leyline of
    // Mutation: "You may pay {W}{U}{B}{R}{G} rather than pay the mana cost for spells you cast."
    let both = ["Tannuk, Steadfast Second", "Leyline of Mutation"];
    for n in [2, 4] {
        for (way, mana, warped) in [(1, 3, true), (2, 5, false)] {
            let mut g = multi(n);
            let before = untapped_lands(&g, 0).len();
            let (c, asked) = cast_alternative(&mut g, "Memnite", &both, &[way]);
            assert_eq!(asked, [[1, 2]]);
            assert_eq!(before - untapped_lands(&g, 0).len(), mana);
            assert!(alive(&g, c));
            assert_eq!(g.obj(c).warped, warped);
        }
        // Only one of them: nothing to ask.
        let mut g = multi(n);
        let (c, asked) = cast_alternative(&mut g, "Memnite", &both[..1], &[]);
        assert!(asked.is_empty() && g.obj(c).warped);
    }
}

#[test]
fn a_granted_cost_can_be_chosen_over_the_cards_own() {
    // Mulldrifter: "Evoke {2}{U}". CR 702.74a: only one cast for its evoke cost is sacrificed.
    for n in [2, 4] {
        for (way, stays) in [(0, false), (2, true)] {
            let mut g = multi(n);
            let (c, asked) = cast_alternative(&mut g, "Mulldrifter", &["Leyline of Mutation"], &[way]);
            assert_eq!(asked, [[0, 2]]);
            assert_eq!(alive(&g, c), stays);
        }
        // Cyclonic Rift: "Overload {6}{U}" can't be paid with five lands, {W}{U}{B}{R}{G} can. It isn't
        // overloaded then: one target.
        let mut g = game_with(n, 1);
        g.multi_combat = n > 2;
        let q = attacked(n);
        let bears = put(&mut g, q, "Grizzly Bears");
        let (_, asked) = cast_alternative(&mut g, "Cyclonic Rift", &["Leyline of Mutation"], &[]);
        assert!(asked.is_empty());
        assert!(untapped_lands(&g, 0).is_empty());
        assert!(alive(&g, bears), "the Sol Ring was the target");
        assert!(named(&g, q, "Sol Ring").is_empty());
    }
}

#[test]
fn a_modal_spell_cast_for_wubrg_has_its_mode_chosen() {
    // CR 601.2b: "If the spell is modal, the player announces the mode choice". Boros Charm: "deals 4
    // damage to target player or planeswalker", or "Permanents you control gain indestructible until
    // end of turn", or "Target creature gains double strike until end of turn".
    for n in [2, 4] {
        for mode in [0, 1] {
            let mut g = multi(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let (c, asked) = cast_alternative(&mut g, "Boros Charm", &["Leyline of Mutation"], &[mode]);
            assert_eq!(asked, [[0, 1, 2]]);
            assert_eq!(g.obj(c).zone, Zone::Graveyard);
            assert_eq!(untapped_lands(&g, 0).len(), 20);
            let q = attacked(n);
            assert_eq!(g.players[q].life, if mode == 0 { 36 } else { 40 });
            let indestructible = g.keywords(bears).has(Keywords::INDESTRUCTIBLE);
            assert_eq!(indestructible, mode == 1);
        }
    }
}

// ---------------------------------------------------------------- created attacking

/// Seat `other` gets a Jace Beleren, controlled by seat 0 if `walker` is false: nobody else has a
/// planeswalker then.
fn jace_of(g: &mut Game, other: usize, walker: bool) -> ObjId {
    supported("Jace Beleren");
    let jace = put(g, other, "Jace Beleren");
    g.objects[jace.0 as usize].loyalty = 5;
    if !walker {
        g.objects[jace.0 as usize].controller = 0;
    }
    jace
}

#[test]
fn tokens_created_attacking_attack_what_their_controller_chooses() {
    // CR 508.4: "If a creature is put onto the battlefield attacking, its controller chooses which
    // defending player, planeswalker a defending player controls, or battle a defending player
    // protects it's attacking as it enters the battlefield (unless the effect that put it onto the
    // battlefield specifies what it's attacking)."
    for (card, count) in [
        ("Dalkovan Packbeasts", 3), // "Mobilize 3"
        ("Hero of Bladehold", 2),
        ("General Kreat, the Boltbringer", 1),
        ("Najeela, the Blade-Blossom", 1),
        ("Anim Pakal, Thousandth Moon", 1),
        ("Delina, Wild Mage", 1),
        ("Otharri, Suns' Glory", 1),
        ("Flamerush Rider", 1),
        // Creature cards, the same rule.
        ("Raph & Mikey, Troublemakers", 1),
        ("Doors of Durin", 1),
        ("Persistent Marshstalker", 1),
    ] {
        supported(card);
        for (n, walker) in [(2, false), (2, true), (4, false), (4, true)] {
            let mut g = multi(n);
            let other = n - 1; // not the seat attacked with four players
            let jace = jace_of(&mut g, other, walker);
            let bears = put(&mut g, 0, "Grizzly Bears");
            for _ in 0..4 {
                on_top(&mut g, 0, "Grizzly Bears");
            }
            let source = match card {
                "Doors of Durin" => {
                    put(&mut g, 0, card);
                    bears
                }
                "Persistent Marshstalker" => {
                    for _ in 0..7 {
                        graveyard(&mut g, 0, "Opt");
                    }
                    graveyard(&mut g, 0, card);
                    put(&mut g, 0, "Rat Colony")
                }
                _ => put(&mut g, 0, card),
            };
            let mut attacks = vec![(bears, attacked(n))];
            if source != bears {
                attacks.push((source, attacked(n)));
            }
            attack_seats(&mut g, &attacks);
            let chosen = if walker {
                Action::Pick(jace)
            } else {
                Action::ChoosePlayer(other)
            };
            let mut asked = 0;
            run(&mut g, |g: &Game| {
                let l = g.legal_actions();
                if l.contains(&Action::ChoosePlayer(other)) {
                    assert_eq!(l.len(), n - 1 + walker as usize, "every opponent, and Jace");
                    asked += 1;
                    return chosen;
                }
                if matches!(g.decision, Some(Decision::DelinaAgain { .. })) {
                    return Action::No;
                }
                let want = [Action::Target(obj(bears)), Action::Yes];
                want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
            });
            let c = g.combat.as_ref().expect("in combat");
            let new: Vec<ObjId> = c
                .attackers
                .iter()
                .copied()
                .filter(|&a| a != bears && a != source)
                .collect();
            assert_eq!(new.len(), count, "{card}");
            let choice = n > 2 || walker;
            assert_eq!(
                asked,
                if choice { count } else { 0 },
                "{card}: only if there's a choice"
            );
            for x in new {
                assert!(g.obj(x).tapped);
                assert_eq!(g.defending_player(x), other, "{card} at {n} seats");
                assert_eq!(c.at_planeswalker.contains(&(x, jace)), walker, "{card}");
            }
        }
    }
}

#[test]
fn each_mobilized_warrior_attacks_what_is_chosen_for_it() {
    supported("Dalkovan Packbeasts");
    let mut g = multi(4);
    let jace = jace_of(&mut g, 3, true);
    let beasts = put(&mut g, 0, "Dalkovan Packbeasts");
    attack_seats(&mut g, &[(beasts, 2)]);
    let mut answers = vec![
        Action::ChoosePlayer(1),
        Action::Pick(jace),
        Action::ChoosePlayer(2),
    ];
    run(&mut g, |_: &Game| answers.pop().expect("one question for each"));
    assert!(answers.is_empty());
    let power = g.power(beasts);
    finish_combat(&mut g);
    let life: Vec<i32> = g.players.iter().map(|p| p.life).collect();
    assert_eq!(life, [40, 39, 40 - power - 1, 40]);
    assert_eq!(g.obj(jace).loyalty, 4);
}

#[test]
fn delinas_copy_attacks_before_she_rolls_again() {
    // "15-20 | Create one of those tokens. You may roll again."
    supported("Delina, Wild Mage");
    for (n, walker) in [(2, true), (4, false)] {
        let mut g = multi(n);
        jace_of(&mut g, n - 1, walker);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let delina = put(&mut g, 0, "Delina, Wild Mage");
        attack_seats(&mut g, &[(delina, attacked(n))]);
        while !matches!(g.pending, Pending::ChooseTarget(0)) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Target(obj(bears)));
        let seed = (0..1_000_000u64)
            .find(|&s| {
                let mut r = Rng::new(s);
                r.below(20) == 14 && r.below(20) == 13 // 15, then 14
            })
            .expect("a seed for these rolls");
        g.w3cg_seed(seed);
        let mut asked = Vec::new();
        run(&mut g, |g: &Game| {
            let again = matches!(g.decision, Some(Decision::DelinaAgain { .. }));
            asked.push(again);
            if again {
                Action::Yes
            } else {
                first(g)
            }
        });
        assert_eq!(asked, [false, true, false], "{n} seats");
        assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 2);
    }
}

#[test]
fn a_token_attacking_that_player_has_no_choice() {
    // Soaring Lightbringer: "Whenever you attack a player, create a 1/1 white Glimmer enchantment
    // creature token that's tapped and attacking that player." Ainok Strike Leader: "for each
    // opponent, create a 1/1 red Goblin creature token that's tapped and attacking that player."
    for (card, token) in [
        ("Soaring Lightbringer", "Glimmer"),
        ("Ainok Strike Leader", "Goblin"),
    ] {
        supported(card);
        for n in [2, 4] {
            let mut g = multi(n);
            jace_of(&mut g, n - 1, true);
            let x = put(&mut g, 0, card);
            attack_seats(&mut g, &[(x, attacked(n))]);
            run(&mut g, |g: &Game| panic!("{card} asked {:?}", g.decision));
            let mut at: Vec<usize> = tokens(&g, 0, token)
                .iter()
                .map(|&t| g.defending_player(t))
                .collect();
            at.sort_unstable();
            let each: Vec<usize> = (1..n).collect();
            assert_eq!(
                at,
                if token == "Goblin" {
                    each
                } else {
                    vec![attacked(n)]
                }
            );
            let c = g.combat.as_ref().expect("in combat");
            assert!(c.at_planeswalker.is_empty());
        }
    }
}

// ---------------------------------------------------------------- additional costs with a granted cost

/// Seat 0, with Leyline of Mutation and an empty hand but for `card`. "You may pay {W}{U}{B}{R}{G}
/// rather than pay the mana cost for spells you cast."
fn leyline_and(n: usize, card: &str) -> (Game, ObjId) {
    supported("Leyline of Mutation");
    supported(card);
    let mut g = multi(n);
    put(&mut g, 0, "Leyline of Mutation");
    g.players[0].hand.clear();
    let c = hand(&mut g, 0, card);
    (g, c)
}

/// Casts `c` for the granted cost and resolves it, giving `answers` in order as they become legal
/// (else the first legal answer). The lands tapped.
fn cast_granted(g: &mut Game, c: ObjId, answers: &[Action]) -> usize {
    let before = untapped_lands(g, 0).len();
    act(g, Action::CastAlternative(c));
    let mut left = answers.to_vec();
    run(g, |g: &Game| {
        let l = g.legal_actions();
        if left.first().is_some_and(|a| l.contains(a)) {
            return left.remove(0);
        }
        l[0]
    });
    assert!(left.is_empty(), "never asked for {left:?}");
    before - untapped_lands(g, 0).len()
}

fn in_graveyard(g: &Game, name: &str) -> usize {
    let named = |&&x: &&ObjId| g.def_of(x).name == name;
    g.players[0].graveyard.iter().filter(named).count()
}

#[test]
fn a_granted_cost_still_sacrifices_a_creature() {
    // CR 118.9d: "If an alternative cost is being paid to cast a spell, any additional costs, cost
    // increases, and cost reductions that affect that spell are applied to that alternative cost."
    // Village Rites: "As an additional cost to cast this spell, sacrifice a creature. Draw two cards."
    for n in [2, 4] {
        let (mut g, rites) = leyline_and(n, "Village Rites");
        put(&mut g, attacked(n), "Grizzly Bears");
        assert!(
            !can(&g, Action::CastAlternative(rites)),
            "no creature of their own"
        );
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Llanowar Elves");
        let mut choice = g.clone();
        act(&mut choice, Action::CastAlternative(rites));
        assert_eq!(choice.legal_actions(), [Action::Pick(a), Action::Pick(b)]);
        assert_eq!(cast_granted(&mut g, rites, &[Action::Pick(b)]), 5);
        assert!(alive(&g, a) && !alive(&g, b));
        assert_eq!(g.players[0].hand.len(), 2);
        // The last creature: nothing to ask.
        let again = hand(&mut g, 0, "Village Rites");
        assert_eq!(cast_granted(&mut g, again, &[]), 5);
        assert!(!alive(&g, a));
    }
}

#[test]
fn a_granted_cost_still_discards() {
    // "As an additional cost to cast this spell, discard a card" (Thrill of Possibility), "discard two
    // cards" (Cathartic Reunion). Tannuk: "Artifact cards ... in your hand have warp {2}{R}."
    for n in [2, 4] {
        for (card, cards) in [("Thrill of Possibility", 1), ("Cathartic Reunion", 2)] {
            let (mut g, c) = leyline_and(n, card);
            for _ in 1..cards {
                hand(&mut g, 0, "Sol Ring");
            }
            assert!(!can(&g, Action::CastAlternative(c)), "{card}: too few cards");
            hand(&mut g, 0, "Sol Ring");
            hand(&mut g, 0, "Sol Ring");
            assert_eq!(cast_granted(&mut g, c, &[]), 5);
            assert_eq!(in_graveyard(&g, "Sol Ring"), cards, "{card}");
        }
        // Called off while discarding: the next cast is for its mana cost, {1}{R}.
        let (mut g, c) = leyline_and(n, "Cathartic Reunion");
        for _ in 0..2 {
            hand(&mut g, 0, "Sol Ring");
        }
        act(&mut g, Action::CastAlternative(c));
        act(&mut g, Action::No);
        assert_eq!(
            (g.pending, in_graveyard(&g, "Sol Ring")),
            (Pending::Priority(0), 0)
        );
        let before = untapped_lands(&g, 0).len();
        cast_with(&mut g, c, first);
        assert_eq!(before - untapped_lands(&g, 0).len(), 2);

        supported("Tannuk, Steadfast Second");
        supported("Lesser Masticore");
        let mut g = multi(n);
        put(&mut g, 0, "Tannuk, Steadfast Second");
        g.players[0].hand.clear();
        let c = hand(&mut g, 0, "Lesser Masticore");
        assert!(!can(&g, Action::CastAlternative(c)));
        hand(&mut g, 0, "Sol Ring");
        assert_eq!(cast_granted(&mut g, c, &[]), 3);
        assert_eq!(in_graveyard(&g, "Sol Ring"), 1);
        assert!(alive(&g, c) && g.obj(c).warped);
    }
}

#[test]
fn a_granted_cost_still_has_x_chosen_for_the_additional_cost() {
    // CR 601.2b: "If the spell has a variable cost that will be paid as it's being cast ..., the player
    // announces the value of that variable." Toxic Deluge: "pay X life"; Firestorm: "discard X cards".
    for n in [2, 4] {
        let q = attacked(n);
        let (mut g, c) = leyline_and(n, "Toxic Deluge");
        let bears = put(&mut g, q, "Grizzly Bears");
        let maw = put(&mut g, q, "Colossal Dreadmaw");
        assert_eq!(cast_granted(&mut g, c, &[Action::Amount(3)]), 5);
        assert_eq!(g.players[0].life, 37);
        assert!(!alive(&g, bears));
        assert_eq!(g.toughness(maw), 3);

        let (mut g, c) = leyline_and(n, "Firestorm");
        hand(&mut g, 0, "Sol Ring");
        let answers = [Action::Amount(1), Action::Target(Target::Player(q))];
        assert_eq!(cast_granted(&mut g, c, &answers), 5);
        assert_eq!(in_graveyard(&g, "Sol Ring"), 1);
        assert_eq!(g.players[q].life, 39);
    }
}

#[test]
fn a_granted_cost_leaves_the_choice_of_additional_cost() {
    for n in [2, 4] {
        let q = attacked(n);
        // Eaten Alive: "sacrifice a creature or pay {3}{B}. Exile target creature or planeswalker."
        for (way, lands) in [(0, 9), (1, 5)] {
            let (mut g, c) = leyline_and(n, "Eaten Alive");
            let mine = put(&mut g, 0, "Grizzly Bears");
            let bears = put(&mut g, q, "Grizzly Bears");
            let answers = [Action::Mode(way), Action::Target(obj(bears))];
            assert_eq!(cast_granted(&mut g, c, &answers), lands);
            assert_eq!(alive(&g, mine), way == 0);
            assert_eq!(g.obj(bears).zone, Zone::Exile);
        }
        // Burst Lightning: "Kicker {4}"; 2 damage, or 4 if it was kicked.
        for (way, lands, life) in [(0, 5, 38), (2, 9, 36)] {
            let (mut g, c) = leyline_and(n, "Burst Lightning");
            let answers = [Action::Mode(way), Action::Target(Target::Player(q))];
            assert_eq!(cast_granted(&mut g, c, &answers), lands);
            assert_eq!(g.players[q].life, life);
        }
        // Redirect Lightning: "pay 5 life or pay {2}". Its first question: {R} (with the life), or
        // {W}{U}{B}{R}{G}.
        for (way, lands, life) in [(0, 7, 40), (3, 5, 35)] {
            let (mut g, c) = leyline_and(n, "Redirect Lightning");
            let burst = hand(&mut g, 0, "Burst Lightning");
            act(&mut g, Action::Cast(burst));
            act(&mut g, Action::Target(Target::Player(q)));
            let before = untapped_lands(&g, 0).len();
            act(&mut g, Action::CastAlternative(c));
            act(&mut g, Action::Mode(2));
            act(&mut g, Action::Mode(way));
            while g.pending != Pending::Priority(0) {
                let a = first(&g);
                act(&mut g, a);
            }
            assert_eq!(g.obj(c).zone, Zone::Stack);
            assert_eq!(before - untapped_lands(&g, 0).len(), lands);
            assert_eq!(g.players[0].life, life);
        }
    }
}

#[test]
fn a_granted_cost_can_blight_for_both_modes() {
    // Pyrrhic Strike: "As an additional cost to cast this spell, you may blight 2. Choose one. If this
    // spell's additional cost was paid, choose both instead."
    for n in [2, 4] {
        let q = attacked(n);
        for both in [false, true] {
            let (mut g, c) = leyline_and(n, "Pyrrhic Strike");
            let ring = put(&mut g, q, "Sol Ring");
            let maw = put(&mut g, q, "Colossal Dreadmaw");
            let mut choice = g.clone();
            act(&mut choice, Action::CastAlternative(c));
            assert_eq!(
                choice.legal_actions(),
                [Action::Mode(0), Action::Mode(1)],
                "no creature"
            );
            let bears = put(&mut g, 0, "Grizzly Bears");
            let (ring_too, maw_too) = (Action::Target(obj(ring)), Action::Target(obj(maw)));
            let lands = if both {
                cast_granted(&mut g, c, &[Action::Mode(2), ring_too, maw_too])
            } else {
                cast_granted(&mut g, c, &[Action::Mode(0), ring_too])
            };
            assert_eq!(lands, 5);
            assert!(!alive(&g, ring));
            assert_eq!((alive(&g, maw), alive(&g, bears)), (!both, !both));
        }
    }
}
