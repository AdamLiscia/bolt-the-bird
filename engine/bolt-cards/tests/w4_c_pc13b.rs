//! Cards push 4, lane pc13b. Scripts in src/scripts/w4_c_pc13b.rs. Helpers copied from tests/w4_c_p4.rs.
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
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Pick, Step, Target, W4cP4Ask, Zone,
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

// ---- lane p4's own helpers ----

/// Puts these cards on top of `p`'s library, the first one on top.
fn top(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = names
        .iter()
        .rev()
        .map(|n| g.add_card(p, cid(n), Zone::Library))
        .collect();
    v.reverse();
    v
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// How many of these are in this zone.
fn count(g: &Game, cards: &[ObjId], z: Zone) -> usize {
    cards.iter().filter(|&&c| zone(g, c) == z).count()
}

/// The bottom `n` cards of `p`'s library, sorted.
fn bottom(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    sorted(&g.players[p].library[..n])
}

fn sorted(v: &[ObjId]) -> Vec<ObjId> {
    let mut v = v.to_vec();
    v.sort_by_key(|c| c.0);
    v
}

fn offered(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(c),
            _ => None,
        })
        .collect()
}

fn asks(g: &Game) -> Option<W4cP4Ask> {
    match g.decision {
        Some(Decision::LookPick {
            pick: Pick::W4cP4(q), ..
        }) => Some(q),
        _ => None,
    }
}

/// Picks the first of these cards that's offered, then `No` if allowed; `Yes` to a yes-or-no question.
fn names<'a>(want: &'a [&'a str]) -> impl FnMut(&Game) -> Action + 'a {
    move |g: &Game| {
        let l = g.legal_actions();
        let named = |n: &str| {
            l.iter()
                .copied()
                .find(|a| matches!(*a, Action::Pick(c) if g.def_of(c).name == n))
        };
        want.iter()
            .find_map(|n| named(n))
            .or_else(|| [Action::Yes, Action::No].into_iter().find(|a| l.contains(a)))
            .unwrap_or(l[0])
    }
}

/// Attacks these players with these creatures this turn (no blocks), then plays on to the second main
/// phase, answering targets and decisions with `f`.
fn attack_with(g: &mut Game, attackers: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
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
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

/// A planeswalker for `p` with this much loyalty, its abilities usable this turn.
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

fn lands_tapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// The first `Activate` or `ActivateWith` of ability `n` of `x`.
fn activate(g: &mut Game, x: ObjId, n: usize) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(c, k) | Action::ActivateWith(c, k, _) if (c, k) == (x, n)))
        .unwrap_or_else(|| panic!("ability {n} of {} isn't offered", g.def_of(x).name));
    act(g, a);
}

fn can_activate(g: &Game, x: ObjId, n: usize) -> bool {
    g.legal_actions()
        .iter()
        .any(|a| matches!(*a, Action::Activate(c, k) | Action::ActivateWith(c, k, _) if (c, k) == (x, n)))
}

// ---- the lane's list ----

#[test]
fn every_lane_pc13b_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_PC13B_SCRIPTED {
        supported(name);
    }
}

fn size(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn indestructible(g: &Game, x: ObjId) -> bool {
    g.keywords(x).has(Keywords::INDESTRUCTIBLE)
}

/// A creature for `p` that came under their control this turn.
fn fresh(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].since_turn = g.turn;
    id
}

// ---- Shacklegeist ----

#[test]
fn shacklegeist_blocks_only_creatures_with_flying() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 0, "Serra Angel");
    let ghost = put(&mut g, 1, "Shacklegeist");
    let cub = put(&mut g, 1, "Bear Cub");
    let away = put(&mut g, 2, "Shacklegeist");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::AttackPlayer(bear, 1));
    act(&mut g, Action::AttackPlayer(angel, 1));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.pending == Pending::DeclareBlockers(1));
    let block = |blocker, attacker| Action::Block { blocker, attacker };
    let l = g.legal_actions();
    assert!(l.contains(&block(ghost, angel)) && !l.contains(&block(ghost, bear)));
    assert!(l.contains(&block(cub, bear)) && !l.contains(&block(cub, angel)));
    assert!(!l.contains(&block(away, angel)), "not its controller's fight");
}

#[test]
fn shacklegeist_taps_two_spirits_to_tap_any_opponents_creature() {
    let mut g = game_n(4);
    let ghost = fresh(&mut g, 0, "Shacklegeist"); // no {T}: it needn't have been there
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Selfless Spirit");
    let far = put(&mut g, 3, "Serra Angel");
    assert!(!can_activate(&g, ghost, 0), "one Spirit is too few");
    let phantom = fresh(&mut g, 0, "Supreme Phantom");
    let sailor = put(&mut g, 0, "Spectral Sailor");
    let l = g.legal_actions();
    for (x, ok) in [
        (ghost, true),
        (phantom, true),
        (sailor, true),
        (bear, false),
        (theirs, false),
    ] {
        assert_eq!(
            l.contains(&Action::ActivateWith(ghost, 0, x)),
            ok,
            "{}",
            g.def_of(x).name
        );
    }
    act(&mut g, Action::ActivateWith(ghost, 0, phantom));
    let mut targets = Vec::new();
    run(&mut g, |g| match g.pending {
        Pending::ChooseTarget(_) => {
            targets = sorted(&object_targets(g));
            Action::Target(obj(far))
        }
        _ => {
            assert_eq!(sorted(&offered(g)), sorted(&[ghost, sailor]));
            Action::Pick(sailor)
        }
    });
    assert_eq!(targets, sorted(&[theirs, far]));
    let tapped = |x: ObjId| g.obj(x).tapped;
    assert!(tapped(phantom) && tapped(sailor) && tapped(far));
    assert!(!tapped(ghost) && !tapped(theirs));
    assert!(!can_activate(&g, ghost, 0));
}

#[test]
fn shacklegeist_can_tap_itself_as_one_of_the_two() {
    let mut g = game2();
    let ghost = put(&mut g, 0, "Shacklegeist");
    let phantom = put(&mut g, 0, "Supreme Phantom");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(ghost, 0, ghost));
    run(&mut g, |g| {
        let l = g.legal_actions();
        let want = [Action::Pick(phantom), Action::Target(obj(bear))];
        want.into_iter()
            .find(|a| l.contains(a))
            .expect("a cost or a target")
    });
    assert!([ghost, phantom, bear].iter().all(|&x| g.obj(x).tapped));
}

// ---- Arcanist's Owl ----

#[test]
fn arcanists_owl_takes_an_artifact_or_enchantment_if_you_like() {
    for want in ["Pacifism", "Sol Ring", ""] {
        let mut g = game2();
        let t = top(
            &mut g,
            0,
            &["Divination", "Sol Ring", "Pacifism", "Forest", "Memnite"],
        );
        let c = hand(&mut g, 0, "Arcanist's Owl");
        cast_with(&mut g, c, |g| {
            assert_eq!(asks(g), Some(W4cP4Ask::ToHand));
            assert_eq!(sorted(&offered(g)), sorted(&[t[1], t[2]]));
            assert!(g.legal_actions().contains(&Action::No), "you may");
            names(&[want])(g)
        });
        let took: Vec<ObjId> = t.iter().copied().filter(|&c| zone(&g, c) == Zone::Hand).collect();
        let named: Vec<&str> = took.iter().map(|&c| g.def_of(c).name.as_str()).collect();
        assert_eq!(named, if want.is_empty() { vec![] } else { vec![want] });
        let rest: Vec<ObjId> = t[..4].iter().copied().filter(|c| !took.contains(c)).collect();
        assert_eq!(bottom(&g, 0, rest.len()), sorted(&rest));
        assert_eq!(
            g.players[0].library.last(),
            Some(&t[4]),
            "the fifth card wasn't looked at"
        );
    }
}

// ---- Raiders' Karve ----

/// A crewed Raiders' Karve for seat 0.
fn karve(g: &mut Game) -> ObjId {
    let k = put(g, 0, "Raiders' Karve");
    let crew = put(g, 0, "Fire Elemental");
    let small = put(g, 0, "Grizzly Bears");
    assert!(!g.types_of(k).creature);
    act(g, Action::ActivateWith(k, 0, crew));
    run(g, no_or_first);
    assert!(g.types_of(k).creature && g.obj(crew).tapped && !g.obj(small).tapped);
    assert_eq!(size(g, k), (4, 4));
    k
}

#[test]
fn raiders_karve_puts_a_land_onto_the_battlefield_tapped_if_you_like() {
    let mut g = multi(4);
    let theirs = top(&mut g, 2, &["Forest"]);
    let k = karve(&mut g);
    let t = top(&mut g, 0, &["Forest", "Island"]);
    attack_with(&mut g, &[(k, 2)], |g| {
        assert_eq!(g.pending, Pending::Decide(0));
        assert_eq!(asks(g), Some(W4cP4Ask::ToBattlefieldTapped));
        assert_eq!(offered(g), [t[0]]);
        Action::Pick(t[0])
    });
    assert!(zone(&g, t[0]) == Zone::Battlefield && g.obj(t[0]).tapped);
    assert_eq!(g.obj(t[0]).controller, 0);
    assert_eq!(g.players[0].library.last(), Some(&t[1]), "one card only");
    assert_eq!(zone(&g, theirs[0]), Zone::Library);
    assert_eq!(life(&g), [40, 40, 36, 40]);

    // Declined, the land stays on top.
    let mut g = game2();
    let k = karve(&mut g);
    let t = top(&mut g, 0, &["Forest"]);
    attack_with(&mut g, &[(k, 1)], |_| Action::No);
    assert_eq!(g.players[0].library.last(), Some(&t[0]));
}

#[test]
fn raiders_karve_shows_a_nonland_card_and_leaves_it_on_top() {
    let mut g = game2();
    let k = karve(&mut g);
    let t = top(&mut g, 0, &["Divination"]);
    let mut shown = 0;
    attack_with(&mut g, &[(k, 1)], |g| {
        assert_eq!(asks(g), Some(W4cP4Ask::NothingToTake));
        shown += 1;
        Action::No
    });
    assert_eq!(shown, 1);
    assert_eq!(g.players[0].library.last(), Some(&t[0]));
}

// ---- Drawn from Dreams ----

#[test]
fn drawn_from_dreams_takes_exactly_two_of_seven() {
    let mut g = game2();
    let seven = [
        "Divination",
        "Sol Ring",
        "Pacifism",
        "Forest",
        "Memnite",
        "Serra Angel",
        "Grizzly Bears",
        "Bear Cub",
    ];
    let t = top(&mut g, 0, &seven);
    let c = hand(&mut g, 0, "Drawn from Dreams");
    let mut left = Vec::new();
    cast_with(&mut g, c, |g| {
        assert_eq!(asks(g), Some(W4cP4Ask::ToHand));
        assert!(
            !g.legal_actions().contains(&Action::No),
            "two of them, not up to two"
        );
        left.push(offered(g).len());
        names(&["Serra Angel", "Forest"])(g)
    });
    assert_eq!(left, [7, 6]);
    assert_eq!((zone(&g, t[5]), zone(&g, t[3])), (Zone::Hand, Zone::Hand));
    let rest = [t[0], t[1], t[2], t[4], t[6]];
    assert_eq!(bottom(&g, 0, 5), sorted(&rest));
    assert_eq!(g.players[0].library.last(), Some(&t[7]));
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

// ---- Peacewalker Colossus ----

#[test]
fn peacewalker_colossus_animates_another_vehicle_of_yours_for_the_turn() {
    let mut g = multi(4);
    let colossus = put(&mut g, 0, "Peacewalker Colossus");
    let k = put(&mut g, 0, "Raiders' Karve");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 2, "Smuggler's Copter");
    act(&mut g, Action::Activate(colossus, 0));
    assert_eq!(sorted(&object_targets(&g)), sorted(&[k, copter]));
    act(&mut g, Action::Target(obj(k)));
    settle(&mut g);
    let types = g.types_of(k);
    assert!(types.artifact && types.creature && !g.types_of(colossus).creature);
    assert_eq!(size(&g, k), (4, 4), "its printed size");
    // One that's a creature already is a legal target too.
    act(&mut g, Action::Activate(colossus, 0));
    assert_eq!(sorted(&object_targets(&g)), sorted(&[k, copter]));
    act(&mut g, Action::Target(obj(copter)));
    settle(&mut g);
    assert_eq!(size(&g, copter), (3, 3));
    assert_eq!(lands_tapped(&g, 0), 4);
    attack_with(&mut g, &[(k, 1), (copter, 3)], no_or_first);
    assert_eq!(life(&g), [40, 36, 40, 37]);
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(k).creature && !g.types_of(copter).creature);
}

#[test]
fn peacewalker_colossus_needs_another_vehicle_and_can_be_crewed() {
    let mut g = game2();
    let colossus = put(&mut g, 0, "Peacewalker Colossus");
    let crew = put(&mut g, 0, "Serra Angel");
    let small = put(&mut g, 0, "Memnite");
    assert!(!can_activate(&g, colossus, 0));
    act(&mut g, Action::ActivateWith(colossus, 1, crew));
    run(&mut g, no_or_first);
    assert!(g.types_of(colossus).creature && g.obj(crew).tapped && !g.obj(small).tapped);
    assert_eq!(size(&g, colossus), (6, 6));
}

// ---- Stalwart Pathlighter ----

#[test]
fn stalwart_pathlighter_makes_your_creatures_indestructible_with_coven() {
    let mut g = multi(4);
    let p = put(&mut g, 0, "Stalwart Pathlighter"); // power 3
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Memnite"); // an opponent's third power doesn't count
    advance(&mut g, |g| g.step == Step::BeginCombat);
    settle(&mut g);
    assert!(!indestructible(&g, p) && !indestructible(&g, bear));
    let elves = put(&mut g, 0, "Llanowar Elves");
    turn_of(&mut g, 7, 0);
    assert!(!indestructible(&g, bear), "not on the other players' turns");
    advance(&mut g, |g| g.step == Step::BeginCombat);
    settle(&mut g);
    for x in [p, bear, elves] {
        assert!(indestructible(&g, x));
    }
    assert!(!indestructible(&g, theirs));
    turn_of(&mut g, 8, 1);
    assert!(!indestructible(&g, bear), "until end of turn");
}

#[test]
fn stalwart_pathlighter_checks_the_powers_again_as_it_resolves() {
    let mut g = game2();
    let p = put(&mut g, 0, "Stalwart Pathlighter");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 0, "Llanowar Elves");
    advance(&mut g, |g| !g.items.is_empty());
    assert_eq!(g.step, Step::BeginCombat);
    let c = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(elves)));
    settle(&mut g);
    assert_eq!(zone(&g, elves), Zone::Graveyard);
    assert!(!indestructible(&g, p) && !indestructible(&g, bear));
}
