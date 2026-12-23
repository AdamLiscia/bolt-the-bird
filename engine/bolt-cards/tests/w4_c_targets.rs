//! Cards push 4, core lane targets. Scripts in src/scripts/w4_c_targets.rs, engine tests in
//! bolt-core/tests/w4c_targets.rs. Helpers from handoff/push4/test_helpers.rs.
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

/// Answers the first target offered of `want`; when none is, stops choosing (else the first legal
/// action).
fn choose(want: &[ObjId]) -> impl FnMut(&Game) -> Action {
    let want: Vec<Action> = want.iter().map(|&x| target(x)).collect();
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .copied()
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    }
}

fn target(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn on_field(g: &Game, xs: &[ObjId]) -> Vec<bool> {
    xs.iter().map(|&x| zone(g, x) == Zone::Battlefield).collect()
}

/// Passes until the next target choice.
fn to_targets(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
}

/// `p`'s library now has `name` on top.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

#[test]
fn every_lane_w4_c_targets_card_is_supported() {
    // Parked:
    // Curse of the Swine: [needs:token=2/2 green Boar creature] exile any number of (X) target creatures; the target list itself is ready (`Filter::up_to_x`)
    // Guff Rewrites History: [needs:zone-cast] one target for each player is ready (`LpPdSlot::Each`); each owner's "may cast it without paying" is not in this base
    for &name in bolt_cards::scripts::W4_C_TARGETS_SCRIPTED {
        supported(name);
    }
}

// ---- "another target" ----

#[test]
fn ulvenwald_tracker_fights_another_creature() {
    let mut g = game2();
    let tracker = put(&mut g, 0, "Ulvenwald Tracker");
    let angel = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Activate(tracker, 0));
    assert_eq!(object_targets(&g), [tracker, angel]);
    act(&mut g, target(angel));
    assert_eq!(object_targets(&g), [tracker], "not itself (CR 115.3)");
    act(&mut g, target(tracker));
    settle(&mut g);
    assert_eq!(on_field(&g, &[tracker, angel]), [false, true]);
    assert_eq!(g.objects[angel.0 as usize].damage, 1);
}

#[test]
fn ulvenwald_tracker_needs_a_second_creature() {
    let mut g = game2();
    let tracker = put(&mut g, 0, "Ulvenwald Tracker");
    assert!(!g.legal_actions().contains(&Action::Activate(tracker, 0)));
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(tracker, 0));
    act(&mut g, target(tracker));
    act(&mut g, target(bear));
    settle(&mut g);
    assert_eq!(g.objects[bear.0 as usize].damage, 1);
}

#[test]
fn parker_luck_trades_reveals() {
    let mut g = game2();
    put(&mut g, 0, "Parker Luck");
    let mine = on_top(&mut g, 0, "Serra Angel"); // mana value 5
    let theirs = on_top(&mut g, 1, "Grizzly Bears"); // mana value 2
    to_targets(&mut g);
    assert_eq!((g.turn, g.step), (3, Step::End));
    act(&mut g, Action::Target(Target::Player(1)));
    assert_eq!(g.legal_actions(), [Action::Target(Target::Player(0))]);
    settle(&mut g);
    assert_eq!(life(&g), [38, 35]);
    assert_eq!((zone(&g, mine), zone(&g, theirs)), (Zone::Hand, Zone::Hand));
}

#[test]
fn parker_luck_at_four_seats() {
    let mut g = multi(4);
    put(&mut g, 0, "Parker Luck");
    let c2 = on_top(&mut g, 2, "Serra Angel");
    let c3 = on_top(&mut g, 3, "Grizzly Bears");
    let c1 = on_top(&mut g, 1, "Serra Angel");
    to_targets(&mut g);
    act(&mut g, Action::Target(Target::Player(2)));
    act(&mut g, Action::Target(Target::Player(3)));
    settle(&mut g);
    assert_eq!(life(&g), [40, 40, 38, 35]);
    assert_eq!(
        (zone(&g, c1), zone(&g, c2), zone(&g, c3)),
        (Zone::Library, Zone::Hand, Zone::Hand)
    );
}

/// Casts Special Move with the mode at `mode` (0 Jump Kick and Dash Attack, 1 Jump Kick and Foot
/// Toss, 2 Dash Attack and Foot Toss), up to its first target.
fn special_move(g: &mut Game, mode: u8) -> ObjId {
    let c = hand(g, 0, "Special Move");
    act(g, Action::CastModal(c, mode));
    c
}

#[test]
fn special_move_kicks_and_tosses() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let angel = put(&mut g, 0, "Serra Angel");
    let bear = put(&mut g, 1, "Grizzly Bears");
    special_move(&mut g, 1);
    act(&mut g, target(ring));
    act(&mut g, target(angel));
    let l = g.legal_actions();
    assert!(!l.contains(&target(angel)), "any OTHER target");
    assert!(l.contains(&Action::Target(Target::Player(1))) && l.contains(&target(bear)));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    assert_eq!(life(&g), [40, 36]);
    assert_eq!(on_field(&g, &[ring, angel, bear]), [false, false, true]);
}

#[test]
fn special_move_dashes_then_tosses_the_same_attacker() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let idle = put(&mut g, 0, "Serra Angel");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(bear, 1));
    act(&mut g, Action::FinishAttacks);
    special_move(&mut g, 2);
    assert_eq!(
        object_targets(&g),
        [bear],
        "only an attacking or blocking creature you control"
    );
    act(&mut g, target(bear));
    assert_eq!(
        object_targets(&g),
        [bear, idle],
        "a different \"target\": it may be the same one"
    );
    act(&mut g, target(bear));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(life(&g), [40, 40, 36, 40], "2 power and two counters");
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

#[test]
fn special_move_sacrifices_even_with_no_one_left_to_hit() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let angel = put(&mut g, 0, "Serra Angel");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let bounce = hand(&mut g, 1, "Unsummon");
    special_move(&mut g, 1);
    for x in [ring, angel, bear] {
        act(&mut g, target(x));
    }
    act(&mut g, Action::PassPriority);
    cast_with(&mut g, bounce, choose(&[bear]));
    assert_eq!(on_field(&g, &[ring, angel, bear]), [false, false, false]);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

// ---- divided ----

#[test]
fn fire_covenant_divides_the_life_paid() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let bears = [0; 2].map(|_| put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Fire Covenant");
    act(&mut g, Action::CastX(c, 6));
    act(&mut g, target(angel));
    act(&mut g, target(bears[0]));
    act(&mut g, Action::No);
    act(&mut g, Action::Amount(4));
    assert_eq!(life(&g), [34, 40], "X life is a cost, paid last (CR 601.2h)");
    settle(&mut g);
    assert_eq!(on_field(&g, &[angel, bears[0], bears[1]]), [false, false, true]);
}

#[test]
fn fire_covenant_for_one_hits_at_most_one() {
    let mut g = game2();
    let bears = [0; 2].map(|_| put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Fire Covenant");
    act(&mut g, Action::CastX(c, 1));
    act(&mut g, target(bears[1]));
    assert_eq!(object_targets(&g), [], "each target gets at least 1 (CR 601.2d)");
    run(&mut g, no_or_first);
    assert_eq!(g.objects[bears[1].0 as usize].damage, 1);
    assert_eq!(life(&g), [39, 40]);
}

#[test]
fn monstrous_onslaught_uses_the_power_as_it_was_cast() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Serra Angel");
    let bears = [0; 2].map(|_| put(&mut g, 1, "Grizzly Bears"));
    let bounce = hand(&mut g, 1, "Unsummon");
    let c = hand(&mut g, 0, "Monstrous Onslaught");
    act(&mut g, Action::Cast(c));
    act(&mut g, target(bears[0]));
    act(&mut g, target(bears[1]));
    act(&mut g, Action::No);
    act(&mut g, Action::Amount(2));
    act(&mut g, Action::PassPriority);
    cast_with(&mut g, bounce, choose(&[mine]));
    assert_eq!(on_field(&g, &[mine, bears[0], bears[1]]), [false, false, false]);
}

// ---- totals, names, numbers ----

#[test]
fn rampaging_yao_guai_destroys_up_to_x_in_total() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring"); // 1
    let signet = put(&mut g, 1, "Arcane Signet"); // 2
    let study = put(&mut g, 1, "Rhystic Study"); // 3
    let c = hand(&mut g, 0, "Rampaging Yao Guai");
    act(&mut g, Action::CastX(c, 4));
    to_targets(&mut g);
    act(&mut g, target(study));
    assert_eq!(object_targets(&g), [ring], "3 of 4 used");
    act(&mut g, target(ring));
    run(&mut g, no_or_first);
    assert_eq!(
        on_field(&g, &[ring, signet, study, c]),
        [false, true, false, true]
    );
    assert_eq!((g.power(c), g.toughness(c)), (6, 6));
}

#[test]
fn rampaging_yao_guai_keeps_its_x_when_it_has_left() {
    let mut g = game2();
    let study = put(&mut g, 1, "Rhystic Study");
    let c = hand(&mut g, 0, "Rampaging Yao Guai");
    act(&mut g, Action::CastX(c, 3));
    to_targets(&mut g);
    act(&mut g, target(study));
    act(&mut g, Action::No);
    let bounce = hand(&mut g, 0, "Unsummon");
    cast_with(&mut g, bounce, choose(&[c]));
    assert_eq!((zone(&g, c), zone(&g, study)), (Zone::Hand, Zone::Graveyard));
}

#[test]
fn marshals_anthem_returns_one_for_each_kick() {
    let mut g = game2();
    let dead = [0; 3].map(|_| graveyard(&mut g, 0, "Grizzly Bears"));
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Marshal's Anthem");
    act(&mut g, Action::CastX(c, 2));
    to_targets(&mut g);
    assert_eq!(object_targets(&g), dead);
    act(&mut g, target(dead[2]));
    act(&mut g, target(dead[0]));
    assert_eq!(object_targets(&g), [], "kicked twice");
    run(&mut g, no_or_first);
    assert_eq!(on_field(&g, &dead), [true, false, true]);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!((g.power(dead[0]), g.toughness(dead[0])), (3, 3));
}

#[test]
fn marshals_anthem_unkicked_returns_nothing() {
    let mut g = game2();
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Marshal's Anthem");
    let cast = if g.legal_actions().contains(&Action::Cast(c)) {
        Action::Cast(c)
    } else {
        Action::CastX(c, 0)
    };
    act(&mut g, cast);
    run(&mut g, |g| {
        assert_eq!(object_targets(g), []);
        no_or_first(g)
    });
    assert_eq!(
        (zone(&g, c), zone(&g, dead)),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn rot_hulk_returns_one_zombie_for_each_opponent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let dead = [0; 4].map(|_| graveyard(&mut g, 0, "Diregraf Ghoul"));
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        let theirs = graveyard(&mut g, n / 2, "Diregraf Ghoul");
        let c = hand(&mut g, 0, "Rot Hulk");
        act(&mut g, Action::Cast(c));
        to_targets(&mut g);
        assert_eq!(
            object_targets(&g),
            dead,
            "not {bear:?} or {theirs:?}: your Zombie cards"
        );
        run(&mut g, choose(&dead));
        let back = named(&g, 0, "Diregraf Ghoul").len();
        assert_eq!(back, n - 1, "{n} seats");
    }
}

#[test]
fn reunion_of_the_house_returns_ten_power() {
    let mut g = game2();
    let hoof = graveyard(&mut g, 0, "Craterhoof Behemoth"); // 5
    let angel = graveyard(&mut g, 0, "Serra Angel"); // 4
    let bear = graveyard(&mut g, 0, "Grizzly Bears"); // 2
    let ghoul = graveyard(&mut g, 0, "Llanowar Elves"); // 1
    let c = hand(&mut g, 0, "Reunion of the House");
    act(&mut g, Action::Cast(c));
    act(&mut g, target(hoof));
    act(&mut g, target(angel));
    assert_eq!(object_targets(&g), [ghoul], "9 of 10 used");
    act(&mut g, target(ghoul));
    run(&mut g, no_or_first);
    assert_eq!(
        on_field(&g, &[hoof, angel, bear, ghoul]),
        [true, true, false, true]
    );
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn reunion_of_the_house_with_no_targets_is_still_exiled() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Reunion of the House");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn scout_for_survivors_returns_three_mana_value_and_counters() {
    let mut g = game2();
    let elves = graveyard(&mut g, 0, "Llanowar Elves"); // 1
    let bear = graveyard(&mut g, 0, "Grizzly Bears"); // 2
    let other = graveyard(&mut g, 0, "Elvish Mystic"); // 1
    let angel = graveyard(&mut g, 0, "Serra Angel"); // 5
    let c = hand(&mut g, 0, "Scout for Survivors");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), [elves, bear, other], "never the Angel");
    act(&mut g, target(bear));
    act(&mut g, target(elves));
    assert_eq!(object_targets(&g), []);
    run(&mut g, no_or_first);
    assert_eq!(
        on_field(&g, &[elves, bear, other, angel]),
        [true, true, false, false]
    );
    assert_eq!((g.power(elves), g.power(bear)), (2, 3));
}

#[test]
fn behold_the_sinister_six_wants_different_names() {
    let mut g = game2();
    let bears = [0; 2].map(|_| graveyard(&mut g, 0, "Grizzly Bears"));
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Behold the Sinister Six!");
    act(&mut g, Action::Cast(c));
    act(&mut g, target(bears[0]));
    assert_eq!(object_targets(&g), [angel]);
    act(&mut g, target(angel));
    run(&mut g, no_or_first);
    assert_eq!(on_field(&g, &[bears[0], bears[1], angel]), [true, false, true]);
}

#[test]
fn vile_requiem_destroys_one_for_each_verse() {
    let mut g = game2();
    let requiem = put(&mut g, 0, "Vile Requiem");
    let bears = [0; 3].map(|_| put(&mut g, 1, "Grizzly Bears"));
    let ghoul = put(&mut g, 1, "Diregraf Ghoul"); // black
                                                  // Its upkeeps on turns 5 and 7: one verse counter each.
    for turn in [5, 7] {
        advance(&mut g, |g| (g.turn, g.step) == (turn, Step::Upkeep));
        run(&mut g, yes_or_first);
    }
    turn_of(&mut g, 7, 0);
    assert_eq!(g.objects[requiem.0 as usize].kind_counters, 2);
    act(&mut g, Action::Activate(requiem, 0));
    assert_eq!(object_targets(&g), bears, "nonblack creatures");
    assert!(!object_targets(&g).contains(&ghoul));
    act(&mut g, target(bears[0]));
    act(&mut g, target(bears[2]));
    assert_eq!(object_targets(&g), []);
    run(&mut g, no_or_first);
    assert_eq!(
        on_field(&g, &[bears[0], bears[1], bears[2], ghoul]),
        [false, true, false, true]
    );
    assert_eq!(zone(&g, requiem), Zone::Graveyard);
}

#[test]
fn endurance_bobblehead_counts_bobbleheads() {
    let mut g = game2();
    let b = put(&mut g, 0, "Endurance Bobblehead");
    put(&mut g, 0, "Endurance Bobblehead");
    put(&mut g, 1, "Endurance Bobblehead");
    let bears = [0; 3].map(|_| put(&mut g, 0, "Grizzly Bears"));
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(b, 0));
    assert!(!object_targets(&g).contains(&theirs));
    act(&mut g, target(bears[0]));
    act(&mut g, target(bears[1]));
    assert_eq!(object_targets(&g), [], "you control two");
    run(&mut g, no_or_first);
    assert_eq!(bears.map(|x| g.power(x)), [3, 3, 2]);
    assert!(
        g.keywords(bears[1]).has(Keywords::INDESTRUCTIBLE)
            && !g.keywords(bears[2]).has(Keywords::INDESTRUCTIBLE)
    );
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(bears[0]), 2);
}

#[test]
fn vitality_hunter_gives_lifelink_to_x() {
    let mut g = game2();
    let hunter = put(&mut g, 0, "Vitality Hunter");
    let bears = [0; 3].map(|_| put(&mut g, 0, "Grizzly Bears"));
    let go = Action::ActivateX {
        id: hunter,
        n: 0,
        victim: None,
        x: 2,
    };
    act(&mut g, go);
    to_targets(&mut g);
    act(&mut g, target(bears[0]));
    act(&mut g, target(bears[1]));
    assert_eq!(object_targets(&g), []);
    run(&mut g, no_or_first);
    assert_eq!((g.power(hunter), g.toughness(hunter)), (5, 6));
    assert_eq!(
        bears.map(|x| g.keywords(x).has(Keywords::LIFELINK)),
        [true, true, false]
    );
    turn_of(&mut g, 4, 1);
    assert!(g.keywords(bears[0]).has(Keywords::LIFELINK), "a counter stays");
}

#[test]
fn the_wise_mothman_gives_rad_and_grows_creatures() {
    let mut g = game2();
    let c = hand(&mut g, 0, "The Wise Mothman");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!([g.t8.rad[0].0, g.t8.rad[1].0], [1, 1]);
    // Player 1's rad counter mills a nonland card in their first main phase.
    let bears = [0; 2].map(|_| put(&mut g, 0, "Grizzly Bears"));
    on_top(&mut g, 1, "Grizzly Bears");
    on_top(&mut g, 1, "Plains"); // drawn
    to_targets(&mut g);
    assert_eq!((g.turn, g.step), (4, Step::Main1));
    act(&mut g, target(bears[1]));
    assert_eq!(object_targets(&g), [], "one nonland card milled");
    run(&mut g, no_or_first);
    assert_eq!(bears.map(|x| g.power(x)), [2, 3]);
    assert_eq!((life(&g)[1], g.t8.rad[1].0), (39, 0));
}

#[test]
fn the_wise_mothman_at_four_seats() {
    let mut g = multi(4);
    let moth = put(&mut g, 0, "The Wise Mothman");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(moth, 2));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!([0, 1, 2, 3].map(|q| g.t8.rad[q].0), [1; 4]);
    // Seat 2's mill on turn 5 triggers seat 0's Mothman too.
    on_top(&mut g, 2, "Grizzly Bears");
    on_top(&mut g, 2, "Plains");
    to_targets(&mut g);
    assert_eq!((g.turn, g.active), (5, 2));
    act(&mut g, target(moth));
    run(&mut g, no_or_first);
    assert_eq!(g.power(moth), 4);
}

// ---- others ----

#[test]
fn yawgmoths_vile_offering_does_both() {
    let mut g = game2();
    put(&mut g, 0, "Katsumasa, the Animator"); // legendary
    let dead = graveyard(&mut g, 1, "Serra Angel");
    let ring = graveyard(&mut g, 1, "Sol Ring");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Yawgmoth's Vile Offering");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), [dead], "not {ring:?}");
    act(&mut g, target(dead));
    act(&mut g, target(bear));
    settle(&mut g);
    assert_eq!(on_field(&g, &[dead, bear]), [true, false]);
    assert_eq!(g.objects[dead.0 as usize].controller, 0);
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn yawgmoths_vile_offering_only_destroys() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Yawgmoth's Vile Offering");
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "no legendary creature"
    );
    put(&mut g, 0, "Katsumasa, the Animator");
    let dead = graveyard(&mut g, 0, "Serra Angel");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::No);
    act(&mut g, target(bear));
    settle(&mut g);
    assert_eq!(
        (zone(&g, dead), zone(&g, bear)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn katsumasa_animates_until_end_of_turn() {
    let mut g = game2();
    let k = put(&mut g, 0, "Katsumasa, the Animator");
    let ring = put(&mut g, 0, "Sol Ring");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    let theirs = put(&mut g, 1, "Sol Ring");
    for x in [ring, copter] {
        act(&mut g, Action::Activate(k, 0));
        assert!(!object_targets(&g).contains(&theirs));
        act(&mut g, target(x));
        settle(&mut g);
    }
    assert!(g.types_of(ring).creature && g.types_of(ring).artifact && g.types_of(copter).creature);
    assert_eq!((g.power(ring), g.toughness(ring)), (1, 1));
    assert_eq!(
        (g.power(copter), g.toughness(copter)),
        (3, 3),
        "a Vehicle keeps its own"
    );
    assert!(g.keywords(ring).has(Keywords::FLYING));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(ring).creature && !g.keywords(ring).has(Keywords::FLYING));
}

#[test]
fn katsumasa_counters_up_to_three_artifacts() {
    let mut g = game2();
    put(&mut g, 0, "Katsumasa, the Animator");
    let rings = [
        put(&mut g, 0, "Sol Ring"),
        put(&mut g, 1, "Sol Ring"),
        put(&mut g, 0, "Mind Stone"),
    ];
    to_targets(&mut g);
    assert_eq!((g.turn, g.step), (5, Step::Upkeep));
    act(&mut g, target(rings[0]));
    assert!(!object_targets(&g).contains(&rings[0]));
    act(&mut g, target(rings[1]));
    run(&mut g, no_or_first);
    assert_eq!(rings.map(|x| g.objects[x.0 as usize].counters), [1, 1, 0]);
}

#[test]
fn bronzebeak_foragers_exiles_and_buries() {
    let mut g = multi(4);
    let theirs = [1, 2, 3].map(|q| put(&mut g, q, "Grizzly Bears"));
    let second = put(&mut g, 2, "Sol Ring");
    let c = hand(&mut g, 0, "Bronzebeak Foragers");
    // From player 1 and player 2 (skipping player 3).
    act(&mut g, Action::Cast(c));
    run(&mut g, choose(&[theirs[0], second]));
    assert_eq!([zone(&g, theirs[0]), zone(&g, second)], [Zone::Exile; 2]);
    assert_eq!(on_field(&g, &[theirs[1], theirs[2]]), [true, true]);
    // {2}{W}: the Bears (mana value 2) only, into their owner's graveyard.
    act(
        &mut g,
        Action::ActivateX {
            id: c,
            n: 0,
            victim: None,
            x: 2,
        },
    );
    assert_eq!(object_targets(&g), [theirs[0]]);
    act(&mut g, target(theirs[0]));
    settle(&mut g);
    assert_eq!(life(&g), [42, 40, 40, 40]);
    assert!(g.players[1].graveyard.contains(&theirs[0]));
    // It leaves: only what's still exiled comes back.
    let bounce = hand(&mut g, 0, "Unsummon");
    cast_with(&mut g, bounce, choose(&[c]));
    assert_eq!(on_field(&g, &[theirs[0], second]), [false, true]);
    assert_eq!(g.objects[second.0 as usize].controller, 2);
}

#[test]
fn bronzebeak_foragers_only_its_own_exiles() {
    let mut g = game_with(2, 10);
    let bears = [0; 2].map(|_| put(&mut g, 1, "Grizzly Bears"));
    let mut foragers = Vec::new();
    for b in bears {
        let c = hand(&mut g, 0, "Bronzebeak Foragers");
        cast_with(&mut g, c, choose(&[b]));
        foragers.push(c);
    }
    act(
        &mut g,
        Action::ActivateX {
            id: foragers[1],
            n: 0,
            victim: None,
            x: 2,
        },
    );
    assert_eq!(object_targets(&g), [bears[1]]);
}

#[test]
fn the_super_hero_civil_war_steals_pumps_and_fights() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel"); // 5
    let elves = put(&mut g, 1, "Llanowar Elves"); // 1
    let bear = put(&mut g, 1, "Grizzly Bears"); // 2
    let c = hand(&mut g, 0, "The Super Hero Civil War");
    act(&mut g, Action::Cast(c));
    to_targets(&mut g);
    act(&mut g, target(angel));
    assert_eq!(object_targets(&g), [elves], "5 of 6 used");
    act(&mut g, target(elves));
    settle(&mut g);
    let owner = |g: &Game, x: ObjId| g.objects[x.0 as usize].controller;
    assert_eq!([angel, elves, bear].map(|x| owner(&g, x)), [0, 0, 1]);
    turn_of(&mut g, 5, 0);
    assert_eq!((g.power(angel), g.power(elves), g.power(bear)), (5, 2, 2));
    assert!(g.keywords(elves).has(Keywords::VIGILANCE));
    // Chapter III: the fight; then the Saga is sacrificed and the creatures go back.
    to_targets(&mut g);
    assert_eq!(g.turn, 7);
    assert_eq!(object_targets(&g), [angel, elves]);
    act(&mut g, target(angel));
    assert!(!object_targets(&g).contains(&angel) && g.legal_actions().contains(&Action::No));
    act(&mut g, target(bear));
    settle(&mut g);
    assert_eq!((zone(&g, bear), zone(&g, c)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!([angel, elves].map(|x| owner(&g, x)), [1, 1]);
}
