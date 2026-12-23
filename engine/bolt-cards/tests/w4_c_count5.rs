//! Cards push 4, core lane count5 (game/w4c_count5.rs). Scripts in src/scripts/w4_c_count5.rs. Helpers copied
//! from tests/w4_c_count4.rs.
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

/// Passes until attackers are declared, then attacks `q` with `attackers` and resolves the attack
/// triggers with `f`. Still in the declare attackers step.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

fn cast_x(g: &mut Game, card: ObjId, x: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastX(card, x));
    run(g, f);
}

/// Activates `id`'s ability `n`, answering with `f`, and resolves it.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn put_n(g: &mut Game, p: usize, name: &str, n: usize) -> Vec<ObjId> {
    (0..n).map(|_| put(g, p, name)).collect()
}

fn graveyard_n(g: &mut Game, p: usize, name: &str, n: usize) {
    for _ in 0..n {
        graveyard(g, p, name);
    }
}

fn hn(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

/// Casts `name` from player 0's hand with `f` answering; the card.
fn play(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

/// Every seat's life moved by this much from 40.
fn moved(g: &Game) -> Vec<i32> {
    life(g).into_iter().map(|l| l - 40).collect()
}

const SEAT2: Target = Target::Player(2);

/// Plays on to player 0's next turn, past its upkeep.
fn upkeep(g: &mut Game) {
    let turn = g.turn + g.n_players() as u32;
    advance(g, |g| {
        g.turn == turn && matches!(g.step, Step::Draw | Step::Main1)
    });
    assert_eq!(g.active, 0);
}

/// Plays on to player 0's next turn: whether something is asked during its upkeep. Stops there, or at
/// its first main phase.
fn asked_in_upkeep(g: &mut Game) -> bool {
    let turn = g.turn + g.n_players() as u32;
    let asked = |g: &Game| g.step == Step::Upkeep && matches!(g.pending, Pending::Decide(_));
    advance(g, |g| g.turn == turn && (asked(g) || g.step == Step::Main1));
    asked(g)
}

fn end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
    settle(g);
}

fn begin_combat(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    while g.step != Step::BeginCombat {
        act(g, Action::PassPriority);
    }
    run(g, f);
}

const SEAT1: Target = Target::Player(1);

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

/// Answers `Action::Pick`/`Discard` of `want` when it's offered, targets of `targets` in that order of
/// preference, else the first legal action.
fn choose(targets: Vec<Target>, want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.is_empty(), "{:?}", g.decision);
        let picks = want.iter().flat_map(|&c| [Action::Pick(c), Action::Discard(c)]);
        targets
            .iter()
            .map(|&t| Action::Target(t))
            .chain(picks)
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// The next target of `want`, in that order, once each; then stops choosing or gives the first legal
/// answer.
fn in_order(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut left = want.into_iter().map(Action::Target).peekable();
    move |g: &Game| {
        let l = g.legal_actions();
        match left.peek() {
            Some(a) if l.contains(a) => left.next().expect("peeked"),
            _ if l.contains(&Action::No) => Action::No,
            _ => l[0],
        }
    }
}

#[test]
fn every_lane_w4_c_count5_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_COUNT5_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- Gyrus, Waker of Corpses

#[test]
fn gyrus_gets_a_counter_for_each_mana_spent() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let gyrus = hand(&mut g, 0, "Gyrus, Waker of Corpses");
        cast_x(&mut g, gyrus, 2, first); // {2}{B}{R}{G}
        assert_eq!((pt(&g, gyrus), counters(&g, gyrus)), ((5, 5), 5));
    }
}

#[test]
fn gyrus_put_onto_the_battlefield_gets_no_counters() {
    let mut g = game_n(4);
    let gyrus = hand(&mut g, 0, "Gyrus, Waker of Corpses");
    cast_x(&mut g, gyrus, 0, first);
    assert_eq!(pt(&g, gyrus), (3, 3));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(gyrus)]));
    assert_eq!(zone(&g, gyrus), Zone::Graveyard);
    // It was cast once, but not this time: a 0/0.
    let reanimate = hand(&mut g, 0, "Reanimate");
    cast_with(&mut g, reanimate, pick(vec![obj(gyrus)]));
    assert_eq!(zone(&g, gyrus), Zone::Graveyard);
    assert_eq!(moved(&g), [-3, 0, 0, 0], "it was returned");
}

/// CR 707.5: a clone that enters as Gyrus gets counters for the mana spent on the clone.
#[test]
fn a_clone_of_gyrus_gets_a_counter_for_each_mana_spent_on_it() {
    let mut g = game_n(4);
    let gyrus = put(&mut g, 1, "Gyrus, Waker of Corpses"); // an opponent's: no legend rule
    g.objects[gyrus.0 as usize].counters = 6;
    let answer = |g: &Game| {
        let copy = Action::Pick(gyrus);
        if g.legal_actions().contains(&copy) {
            copy
        } else {
            first(g)
        }
    };
    let image = hand(&mut g, 0, "Phantasmal Image");
    cast_with(&mut g, image, answer); // {1}{U}
    assert_eq!(g.def_of(image).name, "Gyrus, Waker of Corpses");
    assert_eq!((counters(&g, image), pt(&g, image)), (2, (2, 2)));
}

/// A 4/4 Gyrus for seat 0 at `n` seats, with cards of power 2, 4 and 6 in its graveyard and one of
/// power 1 in seat 1's.
fn gyrus_and_graveyards(n: usize) -> (Game, ObjId, ObjId) {
    let mut g = multi(n);
    let gyrus = put(&mut g, 0, "Gyrus, Waker of Corpses");
    g.objects[gyrus.0 as usize].counters = 4;
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Serra Angel");
    graveyard(&mut g, 0, "Colossal Dreadmaw");
    graveyard(&mut g, 1, "Llanowar Elves");
    (g, gyrus, bears)
}

#[test]
fn gyrus_attacks_with_a_copy_of_a_lesser_creature_card() {
    for n in [2, 4] {
        let (mut g, gyrus, bears) = gyrus_and_graveyards(n);
        let mut offered = Vec::new();
        attack(&mut g, &[gyrus], n - 1, |g| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                offered = object_targets(g);
            }
            yes_or_first(g)
        });
        assert_eq!(
            offered,
            [bears],
            "lesser power only, from its controller's graveyard"
        );
        assert_eq!(zone(&g, bears), Zone::Exile);
        let copies = tokens(&g, 0, "Grizzly Bears");
        assert_eq!(copies.len(), 1);
        assert!(g.objects[copies[0].0 as usize].tapped);
        let combat = g.combat.as_ref().expect("in combat");
        assert!(combat.attackers.contains(&copies[0]));
        assert_ne!(g.defending_player(copies[0]), 0);
        to_main2(&mut g);
        assert!(
            tokens(&g, 0, "Grizzly Bears").is_empty(),
            "exiled at end of combat"
        );
        let lost: i32 = moved(&g).iter().sum();
        assert_eq!(lost, -6, "Gyrus for 4 and the copy for 2, both unblocked");
    }
}

#[test]
fn gyrus_may_leave_the_card() {
    let (mut g, gyrus, bears) = gyrus_and_graveyards(4);
    attack(&mut g, &[gyrus], 2, no_or_first);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert!(tokens(&g, 0, "Grizzly Bears").is_empty());
}

// ---------------------------------------------------------------- Impact Resonance

/// Casts Impact Resonance at `targets`, the first one getting `first_share`; what was offered as
/// the first target.
fn resonate(g: &mut Game, impact: ObjId, targets: &[ObjId], first_share: u8) -> Vec<ObjId> {
    let mut choose = in_order(targets.iter().map(|&x| obj(x)).collect());
    let mut offered = None;
    let mut asked = 0;
    cast_with(g, impact, |g| match g.pending {
        Pending::Divide(_) => {
            asked += 1;
            if asked == 1 {
                Action::Amount(first_share)
            } else {
                first(g)
            }
        }
        _ => {
            offered.get_or_insert_with(|| object_targets(g));
            choose(g)
        }
    });
    assert_eq!(zone(g, impact), Zone::Graveyard);
    offered.unwrap_or_default()
}

fn damage(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].damage
}

#[test]
fn impact_resonance_divides_the_greatest_hit_of_the_turn() {
    let mut g = game_n(4);
    let impact = hand(&mut g, 0, "Impact Resonance");
    let dreadmaw = put(&mut g, 1, "Colossal Dreadmaw");
    let angel = put(&mut g, 2, "Serra Angel");
    // Two Bolts at one player: 3 is the greatest, not 6. Whom they hit doesn't matter.
    for _ in 0..2 {
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Player(3)]));
    }
    let offered = resonate(&mut g, impact, &[dreadmaw, angel], 1);
    assert!(offered.contains(&dreadmaw) && offered.contains(&angel));
    assert_eq!((damage(&g, dreadmaw), damage(&g, angel)), (1, 2));
    assert_eq!(moved(&g), [0, 0, 0, -6]);
}

#[test]
fn impact_resonance_does_not_add_up_one_sources_hits() {
    let mut g = game_n(4);
    let impact = hand(&mut g, 0, "Impact Resonance");
    let dreadmaw = put(&mut g, 1, "Colossal Dreadmaw");
    let angel = put(&mut g, 2, "Serra Angel");
    let ballista = put(&mut g, 0, "Walking Ballista");
    g.objects[ballista.0 as usize].counters = 4;
    for _ in 0..3 {
        activate(&mut g, ballista, 1, pick(vec![SEAT2]));
    }
    assert_eq!(moved(&g), [0, 0, -3, 0]);
    // X is 1: one target at most, as each gets at least 1 (CR 601.2d).
    resonate(&mut g, impact, &[dreadmaw, angel], 1);
    assert_eq!((damage(&g, dreadmaw), damage(&g, angel)), (1, 0));
}

#[test]
fn impact_resonance_counts_damage_to_creatures_and_only_this_turns() {
    let mut g = game_n(4);
    let (impact, late) = (
        hand(&mut g, 0, "Impact Resonance"),
        hand(&mut g, 0, "Impact Resonance"),
    );
    let dreadmaw = put(&mut g, 1, "Colossal Dreadmaw");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(dreadmaw)]));
    resonate(&mut g, impact, &[dreadmaw], 3);
    assert_eq!(zone(&g, dreadmaw), Zone::Graveyard, "3 and 3");
    let angel = put(&mut g, 2, "Serra Angel");
    turn_of(&mut g, 7, 0);
    // Nothing was dealt damage yet: X is 0, so it can have no targets.
    assert!(resonate(&mut g, late, &[angel], 0).is_empty());
    assert_eq!(damage(&g, angel), 0);
}

// ---------------------------------------------------------------- Conformer Shuriken

/// Seat `owner`'s Conformer Shuriken on `c`.
fn shuriken_on(g: &mut Game, owner: usize, c: ObjId) {
    let s = put(g, owner, "Conformer Shuriken");
    let zcc = g.objects[c.0 as usize].zcc;
    g.objects[s.0 as usize].attached_to = Some((c, zcc));
}

#[test]
fn conformer_shuriken_makes_up_the_difference() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 2, "Serra Angel");
    let dreadmaw = put(&mut g, 1, "Colossal Dreadmaw");
    let s = put(&mut g, 0, "Conformer Shuriken");
    activate(&mut g, s, 0, pick(vec![obj(bears)])); // Equip {2}
    let mut offered = Vec::new();
    attack(&mut g, &[bears], 2, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = object_targets(g);
        }
        first(g)
    });
    assert_eq!(offered, [angel], "only the defending player's");
    assert!(g.objects[angel.0 as usize].tapped);
    assert!(!g.objects[dreadmaw.0 as usize].tapped);
    assert_eq!((counters(&g, bears), pt(&g, bears)), (2, (4, 4)));
}

#[test]
fn conformer_shuriken_only_taps_a_creature_with_no_greater_power() {
    for theirs in ["Grizzly Bears", "Llanowar Elves"] {
        let mut g = multi(4);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let other = put(&mut g, 3, theirs);
        shuriken_on(&mut g, 0, bears);
        attack(&mut g, &[bears], 3, first);
        assert!(g.objects[other.0 as usize].tapped);
        assert_eq!(counters(&g, bears), 0, "{theirs}");
    }
}

#[test]
fn conformer_shurikens_ability_is_the_creatures() {
    // Seat 1's Shuriken on seat 0's creature: seat 0 controls the ability.
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    shuriken_on(&mut g, 1, bears);
    let mut asked = None;
    attack(&mut g, &[bears], 1, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            asked = Some(g.pending);
        }
        first(g)
    });
    assert_eq!(asked, Some(Pending::ChooseTarget(0)));
    assert!(g.objects[angel.0 as usize].tapped);
    assert_eq!(counters(&g, bears), 2);
}

// ---------------------------------------------------------------- Betor, Ancestor's Voice

/// Seat 0's end step at 4 seats with Betor's trigger choosing targets, 3 life gained and, with
/// `lost`, 2 life lost this turn: (game, own creature, a card of mana value 2 and one of 0 in the
/// graveyard).
fn betor(lost: bool) -> (Game, ObjId, ObjId, ObjId) {
    let mut g = game_n(4);
    put(&mut g, 0, "Betor, Ancestor's Voice");
    let elves = put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 1, "Serra Angel");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let memnite = graveyard(&mut g, 0, "Memnite");
    graveyard(&mut g, 0, "Colossal Dreadmaw");
    graveyard(&mut g, 1, "Memnite");
    g.life_gained_this_turn[0] = 3;
    if lost {
        play(&mut g, "Night's Whisper", first);
        assert_eq!(moved(&g), [-2, 0, 0, 0]);
    }
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    assert_eq!(g.step, Step::End);
    assert_eq!(
        object_targets(&g),
        [elves],
        "another creature its controller controls"
    );
    (g, elves, bears, memnite)
}

#[test]
fn betor_puts_counters_and_returns_a_card() {
    let (mut g, elves, bears, memnite) = betor(true);
    act(&mut g, Action::Target(obj(elves)));
    let mut offered = object_targets(&g);
    offered.sort_by_key(|x| x.0);
    assert_eq!(
        offered,
        [bears, memnite],
        "mana value 2 or less, from its controller's graveyard"
    );
    run(&mut g, in_order(vec![obj(bears)]));
    assert_eq!(counters(&g, elves), 3);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(g.objects[bears.0 as usize].controller, 0);
}

#[test]
fn betor_may_skip_either_target() {
    // Only the card.
    let (mut g, elves, bears, _) = betor(true);
    act(&mut g, Action::No);
    assert_eq!(
        g.pending,
        Pending::ChooseTarget(0),
        "on to the second \"up to one\""
    );
    run(&mut g, in_order(vec![obj(bears)]));
    assert_eq!(counters(&g, elves), 0);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    // Only the counters.
    let (mut g, elves, bears, _) = betor(true);
    run(&mut g, in_order(vec![obj(elves)]));
    assert_eq!(counters(&g, elves), 3);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    // Neither.
    let (mut g, elves, bears, _) = betor(true);
    run(&mut g, in_order(vec![]));
    assert_eq!((counters(&g, elves), zone(&g, bears)), (0, Zone::Graveyard));
}

#[test]
fn betor_without_life_lost_returns_only_mana_value_zero() {
    let (mut g, _, _, memnite) = betor(false);
    act(&mut g, Action::No);
    assert_eq!(object_targets(&g), [memnite]);
    run(&mut g, in_order(vec![obj(memnite)]));
    assert_eq!(zone(&g, memnite), Zone::Battlefield);
}
