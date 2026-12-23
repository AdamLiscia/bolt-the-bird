//! Push 4 core, lane want5: storied and the cards around it. Scripts in src/scripts/w4_c_want5.rs, the engine's
//! pieces in bolt-core/src/game/w4c_want5.rs. Helpers copied from tests/w4_c_fill7.rs.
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
    game_led_by(n, k, "Bello, Bard of the Brambles")
}

/// `game_with` with `leader` as seat 0's commander.
fn game_led_by(n: usize, k: usize, leader: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n)
        .map(|p| vec![cid(if p == 0 { leader } else { names[p % 2] })])
        .collect();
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

/// `game_n` with `name` as seat 0's commander, in the command zone; the game and the commander.
fn game_as(n: usize, name: &str) -> (Game, ObjId) {
    let mut g = game_led_by(n, 5, name);
    g.multi_combat = n > 2;
    let c = g.commanders[0].expect("a commander");
    assert_eq!(g.obj(c).zone, Zone::Command);
    (g, c)
}

fn untap_all(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Casts `name` from the command zone for its mana value, then again for {2} more (CR 903.8).
/// It's on the battlefield afterwards, able to attack.
fn from_command_zone(n: usize, name: &str, mana_value: usize) -> (Game, ObjId) {
    let (mut g, c) = game_as(n, name);
    for tax in [0, 2] {
        untap_all(&mut g, 0);
        let before = untapped_lands(&g, 0);
        cast_with(&mut g, c, first);
        assert_eq!(g.obj(c).zone, Zone::Battlefield, "{name}");
        assert_eq!(before - untapped_lands(&g, 0), mana_value + tax, "{name}");
        if tax == 0 {
            g.move_card(c, Zone::Command);
            assert_eq!(g.obj(c).zone, Zone::Command, "{name}");
        }
    }
    untap_all(&mut g, 0);
    g.objects[c.0 as usize].since_turn = 0;
    (g, c)
}

/// Puts `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    assert_eq!(g.players[p].library.last(), Some(&c));
    c
}

/// A token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let s = set("CMD").unwrap();
    let def = (0..s.defs.len())
        .find(|&i| s.defs[i].token && s.defs[i].name == name)
        .unwrap_or_else(|| panic!("no {name} token"));
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// To the end step of the turn under way, its triggers on the stack or asking for targets.
fn to_end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

#[test]
fn every_lane_w4_c_want5_card_is_supported() {
    for name in [
        "Bifur, Melodic Rider",
        "Bilbo, Fellow Conspirator",
        "Dáin Ironfoot",
        "Dáin, Lord of the Iron Hills",
        "Fíli and Kíli, Joyous",
        "Fíli the Pathfinder",
        "Kíli the Resourceful",
        "Óin the Brave",
        "Ori, Plate Stacker",
        "Sting, Bilbo's Sword",
        "The Master of Lake-town",
        "The Misty Mountains Cold",
        "Thorin, King of Durin's Folk",
    ] {
        supported(name);
    }
}

fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Taps every land of `p` but `keep` of the ones named `name`.
fn keep_lands(g: &mut Game, p: usize, name: &str, keep: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut left = keep;
    for x in lands {
        let stays = left > 0 && g.def_of(x).name == name;
        left -= usize::from(stays);
        g.objects[x.0 as usize].tapped = !stays;
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn told(g: &mut Game, p: usize) {
    g.w4cw5.story[p] = true;
}

// ---------------------------------------------------------------- Storied, Óin the Brave

#[test]
fn storied_needs_three_and_lasts_for_the_rest_of_the_game() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let oin = put(&mut g, 0, "Óin the Brave");
        put(&mut g, 0, "Sol Ring");
        for _ in 0..3 {
            put(&mut g, q, "Sol Ring"); // without a storied permanent
        }
        let lions = hand(&mut g, 0, "Savannah Lions");
        cast_with(&mut g, lions, first);
        assert!(!g.has_enduring_story(0), "Óin and one artifact are two");
        assert_eq!((g.power(oin), g.toughness(oin)), (1, 3));
        assert!(!g.keywords(oin).has(Keywords::HASTE));
        let ring = hand(&mut g, 0, "Sol Ring");
        cast_with(&mut g, ring, first);
        assert!(g.has_enduring_story(0));
        for p in 1..n {
            assert!(!g.has_enduring_story(p), "seat {p} of {n}");
        }
        assert_eq!((g.power(oin), g.toughness(oin)), (2, 3));
        assert!(g.keywords(oin).has(Keywords::HASTE));

        // Fewer than three again, and then no storied permanent at all: it stays.
        let axe = hand(&mut g, 0, "Disenchant");
        cast_with(&mut g, axe, pick(vec![obj(ring)]));
        assert_eq!(zone(&g, ring), Zone::Graveyard);
        assert_eq!(g.power(oin), 2);
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![obj(oin)]));
        assert_eq!(zone(&g, oin), Zone::Graveyard);
        assert!(g.has_enduring_story(0));
        let again = hand(&mut g, 0, "Óin the Brave");
        cast_with(&mut g, again, first);
        assert_eq!(g.power(again), 2, "{n} seats");
        assert!(g.keywords(again).has(Keywords::HASTE));
    }
}

#[test]
fn legendary_permanents_and_sagas_count_and_one_that_is_both_counts_once() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Óin the Brave");
        let saga = hand(&mut g, 0, "The Misty Mountains Cold");
        cast_with(&mut g, saga, first);
        // Óin, the Saga and its Treasure.
        assert!(g.has_enduring_story(0), "{n} seats");

        let mut g = multi(n);
        put(&mut g, 0, "Óin the Brave");
        let sting = hand(&mut g, 0, "Sting, Bilbo's Sword");
        let q = Target::Player(far(n));
        cast_with(&mut g, sting, pick(vec![q]));
        assert!(!g.has_enduring_story(0), "a legendary artifact is one permanent");
        let bifur = hand(&mut g, 0, "Bifur, Melodic Rider");
        cast_with(&mut g, bifur, first);
        assert!(g.has_enduring_story(0), "{n} seats");
    }
}

#[test]
fn oin_discards_to_draw() {
    for n in [2, 4] {
        let mut g = multi(n);
        let oin = put(&mut g, 0, "Óin the Brave");
        let card = hand(&mut g, 0, "Plains");
        let other = hand(&mut g, 0, "Island");
        let (cards, lands) = (hand_len(&g, 0), untapped_lands(&g, 0));
        assert!(g.legal_actions().contains(&Action::ActivateWith(oin, 0, other)));
        act(&mut g, Action::ActivateWith(oin, 0, card));
        settle(&mut g);
        assert_eq!(zone(&g, card), Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), cards, "{n} seats");
        assert_eq!(untapped_lands(&g, 0), lands - 1);
        assert!(g.obj(oin).tapped);
    }
}

/// A land with "all creature types" is no Saga (CR 702.195a).
#[test]
fn an_animated_land_with_all_creature_types_is_no_saga() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Óin the Brave");
        put(&mut g, 0, "Sol Ring");
        let land = put(&mut g, 0, "Soulstone Sanctuary");
        activate(&mut g, land, 0, first);
        assert!(g.types_of(land).creature && g.has_subtype(land, "Dwarf"));
        let lions = hand(&mut g, 0, "Savannah Lions");
        cast_with(&mut g, lions, first);
        assert!(!g.has_enduring_story(0), "{n} seats");
        let ring = hand(&mut g, 0, "Sol Ring");
        cast_with(&mut g, ring, first);
        assert!(g.has_enduring_story(0), "{n} seats");
    }
}

// ---------------------------------------------------------------- Fíli the Pathfinder

#[test]
fn fili_gets_the_story_as_he_enters_and_makes_dwarves() {
    for n in [2, 4] {
        let q = far(n);
        for rings in [1, 2] {
            let mut g = multi(n);
            for _ in 0..rings {
                put(&mut g, 0, "Sol Ring");
            }
            let theirs = put(&mut g, q, "Grizzly Bears");
            let fili = hand(&mut g, 0, "Fíli the Pathfinder");
            cast_with(&mut g, fili, first);
            let story = rings == 2;
            assert_eq!(g.has_enduring_story(0), story);
            let made = tokens(&g, 0, "Dwarf");
            assert_eq!(made.len(), 1, "the token doesn't trigger him again");
            let size = 2 + i32::from(story);
            for x in [fili, made[0]] {
                assert_eq!(
                    (g.power(x), g.toughness(x)),
                    (size, size),
                    "{n} seats, {rings} rings"
                );
            }
            assert_eq!(g.power(theirs), 2);
            // Another nontoken Dwarf; not another creature.
            let guard = hand(&mut g, 0, "Dwarven Castle Guard");
            cast_with(&mut g, guard, first);
            assert_eq!(tokens(&g, 0, "Dwarf").len(), 2);
            let lions = hand(&mut g, 0, "Savannah Lions");
            cast_with(&mut g, lions, first);
            assert_eq!(tokens(&g, 0, "Dwarf").len(), 2);
        }
    }
}

#[test]
fn fili_sees_only_his_controllers_dwarves() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, q, "Fíli the Pathfinder");
        let guard = hand(&mut g, 0, "Dwarven Castle Guard");
        cast_with(&mut g, guard, first);
        for p in 0..n {
            assert!(tokens(&g, p, "Dwarf").is_empty(), "seat {p} of {n}");
        }
    }
}

// ---------------------------------------------------------------- Dáin, Lord of the Iron Hills

#[test]
fn dain_lord_taxes_each_attacker_once_there_is_a_story() {
    for n in [2, 4] {
        for q in 1..n {
            for story in [false, true] {
                let mut g = multi(n);
                let dain = put(&mut g, q, "Dáin, Lord of the Iron Hills");
                assert!(g.keywords(dain).has(Keywords::VIGILANCE));
                g.w4cw5.story[q] = story;
                let a = put(&mut g, 0, "Grizzly Bears");
                let b = put(&mut g, 0, "Savannah Lions");
                let lands = untapped_lands(&g, 0);
                attack(&mut g, &[a, b], q, first);
                let paid = lands - untapped_lands(&g, 0);
                assert_eq!(paid, if story { 2 } else { 0 }, "{n} seats, story: {story}");
            }
        }
    }
}

#[test]
fn dain_lord_protects_only_his_controller() {
    let mut g = multi(4);
    put(&mut g, 1, "Dáin, Lord of the Iron Hills");
    told(&mut g, 1);
    let a = put(&mut g, 0, "Grizzly Bears");
    keep_lands(&mut g, 0, "Plains", 0);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::AttackPlayer(a, 1)), "they can't pay");
    assert!(l.contains(&Action::AttackPlayer(a, 2)));
    assert!(l.contains(&Action::AttackPlayer(a, 3)));
}

// ---------------------------------------------------------------- Kíli the Resourceful

#[test]
fn kilis_first_equip_each_turn_is_free_with_a_story() {
    for n in [2, 4] {
        for story in [false, true] {
            let mut g = multi(n);
            let kili = put(&mut g, 0, "Kíli the Resourceful");
            g.w4cw5.story[0] = story;
            let bears = put(&mut g, 0, "Grizzly Bears");
            let sting = put(&mut g, 0, "Sting, Bilbo's Sword");
            for (k, to) in [kili, bears].into_iter().enumerate() {
                // Kíli and Sting are two: no story by themselves.
                let lands = untapped_lands(&g, 0);
                act(&mut g, Action::Activate(sting, 0));
                run(&mut g, pick(vec![obj(to)]));
                assert_eq!(g.obj(sting).attached_to.map(|e| e.0), Some(to));
                let cost = if story && k == 0 { 0 } else { 3 };
                assert_eq!(lands - untapped_lands(&g, 0), cost, "{n} seats, equip {k}");
            }
        }
    }
}

#[test]
fn kili_draws_for_the_first_dwarf_or_equipment_each_turn() {
    for n in [2, 4] {
        let q = Target::Player(far(n));
        let mut g = multi(n);
        let kili = hand(&mut g, 0, "Kíli the Resourceful");
        let cards = hand_len(&g, 0);
        cast_with(&mut g, kili, first);
        assert_eq!(hand_len(&g, 0), cards - 1, "\"another\"");
        for (name, drawn) in [
            ("Savannah Lions", 0),
            ("Sting, Bilbo's Sword", 1),
            ("Dwarven Castle Guard", 0),
        ] {
            let c = hand(&mut g, 0, name);
            let cards = hand_len(&g, 0);
            cast_with(&mut g, c, pick(vec![q]));
            assert_eq!(hand_len(&g, 0), cards - 1 + drawn, "{name}, {n} seats");
        }
        // The next turn, another player's: once again.
        turn_of(&mut g, 4, 1);
        let guard = hand(&mut g, 0, "Dwarven Castle Guard");
        turn_of(&mut g, 3 + n as u32, 0);
        let cards = hand_len(&g, 0);
        cast_with(&mut g, guard, first);
        assert_eq!(hand_len(&g, 0), cards, "{n} seats");
    }
}

/// "Triggers only once each turn" is about triggering: the second Dwarf doesn't trigger it while the first
/// one's ability waits either.
#[test]
fn kilis_second_dwarf_draws_nothing_with_the_first_ability_on_the_stack() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Kíli the Resourceful");
        let guard = hand(&mut g, 0, "Dwarven Castle Guard");
        act(&mut g, Action::Cast(guard));
        while zone(&g, guard) != Zone::Battlefield {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.items.len(), 1);
        let sting = hand(&mut g, 0, "Sting, Bilbo's Sword");
        act(&mut g, Action::Cast(sting)); // flash
        let cards = hand_len(&g, 0);
        run(&mut g, pick(vec![Target::Player(far(n))]));
        assert_eq!(hand_len(&g, 0), cards + 1, "{n} seats");
    }
}

/// Torpor Orb: the Dwarf entering doesn't trigger him, so the Equipment later that turn is the first.
#[test]
fn kili_still_draws_after_a_dwarf_that_torpor_orb_kept_from_triggering() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Kíli the Resourceful");
        put(&mut g, 0, "Torpor Orb");
        for (name, drawn) in [
            ("Dwarven Castle Guard", 0),
            ("Sting, Bilbo's Sword", 1),
            ("Bonesplitter", 0),
        ] {
            let c = hand(&mut g, 0, name);
            let cards = hand_len(&g, 0);
            cast_with(&mut g, c, pick(vec![Target::Player(far(n))]));
            assert_eq!(hand_len(&g, 0), cards - 1 + drawn, "{name}, {n} seats");
        }
    }
}

// ---------------------------------------------------------------- Bifur, Melodic Rider

#[test]
fn bifur_doubles_his_own_enters_and_attack_triggers_with_a_story() {
    for n in [2, 4] {
        let q = far(n);
        for rings in [0, 2] {
            let mut g = multi(n);
            for _ in 0..rings {
                put(&mut g, 0, "Sol Ring");
            }
            let bears = put(&mut g, q, "Grizzly Bears");
            let bifur = hand(&mut g, 0, "Bifur, Melodic Rider");
            cast_with(&mut g, bifur, pick(vec![obj(bears)]));
            let times = if rings == 2 { 2 } else { 1 };
            assert_eq!(g.has_enduring_story(0), rings == 2);
            assert_eq!(g.obj(bears).counters, times, "any creature; {n} seats");
            g.objects[bifur.0 as usize].since_turn = 0;
            attack(&mut g, &[bifur], q, pick(vec![obj(bifur)]));
            assert_eq!(g.obj(bifur).counters, times, "{n} seats");
        }
    }
}

#[test]
fn bifur_doubles_only_dwarves_you_control() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, q, "Bifur, Melodic Rider");
        told(&mut g, q);
        told(&mut g, 0);
        // Not another player's Dwarf.
        put(&mut g, 0, "Kíli the Resourceful");
        let guard = hand(&mut g, 0, "Dwarven Castle Guard");
        let cards = hand_len(&g, 0);
        cast_with(&mut g, guard, first);
        assert_eq!(hand_len(&g, 0), cards);
        // Nor a creature that isn't a Dwarf.
        put(&mut g, 0, "Bifur, Melodic Rider");
        let elf = hand(&mut g, 0, "Elvish Visionary");
        let cards = hand_len(&g, 0);
        cast_with(&mut g, elf, first);
        assert_eq!(hand_len(&g, 0), cards, "one card; {n} seats");
        // Dies triggers look back.
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![obj(guard)]));
        assert_eq!(tokens(&g, 0, "Hero").len(), 2, "{n} seats");
    }
}

/// CR 603.2d: an ability that triggers only once each turn still triggers the additional time.
#[test]
fn bifur_makes_kili_draw_two() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Bifur, Melodic Rider");
        put(&mut g, 0, "Kíli the Resourceful");
        told(&mut g, 0);
        let c = hand(&mut g, 0, "Dwarven Castle Guard");
        let cards = hand_len(&g, 0);
        cast_with(&mut g, c, first);
        assert_eq!(hand_len(&g, 0), cards + 1, "minus the Guard, plus two; {n} seats");
    }
}

/// CR 603.2d: not the reflexive "when you do".
#[test]
fn bifur_doubles_dain_ironfoots_axe_but_not_the_attaching() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Bifur, Melodic Rider");
        told(&mut g, 0);
        let dain = hand(&mut g, 0, "Dáin Ironfoot");
        let mut asked = 0;
        cast_with(&mut g, dain, |g| {
            asked += usize::from(matches!(g.pending, Pending::ChooseTarget(_)));
            pick(vec![obj(dain)])(g)
        });
        assert_eq!((tokens(&g, 0, "Axe").len(), asked), (2, 2), "{n} seats");
        assert_eq!(g.power(dain), 3);
    }
}

// ---------------------------------------------------------------- Bilbo, Fellow Conspirator

#[test]
fn bilbo_adds_a_treasure_to_each_food() {
    for n in [2, 4] {
        let q = far(n);
        for (doubled, each) in [(false, 1), (true, 2)] {
            let mut g = multi(n);
            put(&mut g, 0, "Bilbo, Fellow Conspirator");
            if doubled {
                put(&mut g, 0, "Doubling Season");
            }
            let bears = put(&mut g, q, "Grizzly Bears");
            let pie = hand(&mut g, 0, "Bake into a Pie");
            cast_with(&mut g, pie, pick(vec![obj(bears)]));
            let made = (tokens(&g, 0, "Food").len(), tokens(&g, 0, "Treasure").len());
            assert_eq!(made, (each, each), "{n} seats");
        }
    }
}

#[test]
fn bilbo_leaves_other_tokens_and_other_players_food_alone() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, q, "Bilbo, Fellow Conspirator");
        let bears = put(&mut g, q, "Grizzly Bears");
        let pie = hand(&mut g, 0, "Bake into a Pie");
        cast_with(&mut g, pie, pick(vec![obj(bears)]));
        assert_eq!(tokens(&g, 0, "Food").len(), 1);
        for p in 0..n {
            assert!(tokens(&g, p, "Treasure").is_empty());
        }
        put(&mut g, 0, "Bilbo, Fellow Conspirator");
        let fili = hand(&mut g, 0, "Fíli the Pathfinder");
        cast_with(&mut g, fili, first);
        assert_eq!(tokens(&g, 0, "Dwarf").len(), 1);
        assert!(tokens(&g, 0, "Treasure").is_empty(), "{n} seats");
    }
}

/// The extra Treasure is there for what else changes the tokens (CR 616.1): Foods, Clues, Treasures and
/// Squirrels from one "create a Food token".
#[test]
fn bilbos_treasure_takes_part_in_other_replacements() {
    let (manufactor, xorn) = ("Academy Manufactor", "Xorn");
    let (took, chatterfang) = ("Peregrin Took", "Chatterfang, Squirrel General");
    let cases: [(&[&str], [usize; 4]); 9] = [
        (&[xorn], [1, 0, 2, 0]),
        (&[xorn, "Doubling Season"], [2, 0, 4, 0]),
        (&[manufactor], [2, 2, 2, 0]),
        (&[manufactor, "Doubling Season"], [4, 4, 4, 0]),
        (&[manufactor, xorn], [3, 3, 3, 0]),
        (&[chatterfang], [1, 0, 1, 2]),
        (&[chatterfang, manufactor], [2, 2, 2, 6]),
        (&[took], [2, 0, 2, 0]),
        (&[took, manufactor], [4, 4, 4, 0]),
    ];
    for n in [2, 4] {
        for (others, want) in cases {
            let mut g = multi(n);
            put(&mut g, 0, "Bilbo, Fellow Conspirator");
            for name in others {
                put(&mut g, 0, name);
            }
            let bears = put(&mut g, far(n), "Grizzly Bears");
            let pie = hand(&mut g, 0, "Bake into a Pie");
            cast_with(&mut g, pie, pick(vec![obj(bears)]));
            let made = ["Food", "Clue", "Treasure", "Squirrel"].map(|t| tokens(&g, 0, t).len());
            assert_eq!(made, want, "{others:?}, {n} seats");
            for p in 1..n {
                assert!(tokens(&g, p, "Treasure").is_empty(), "seat {p} of {n}");
            }
        }
    }
}

// ---------------------------------------------------------------- Dáin Ironfoot

#[test]
fn dain_ironfoot_makes_an_axe_and_attaches_it() {
    for n in [2, 4] {
        for doubled in [false, true] {
            let mut g = multi(n);
            if doubled {
                put(&mut g, 0, "Doubling Season");
            }
            let bears = put(&mut g, 0, "Grizzly Bears");
            let theirs = put(&mut g, far(n), "Grizzly Bears");
            let dain = hand(&mut g, 0, "Dáin Ironfoot");
            let mut offered = Vec::new();
            cast_with(&mut g, dain, |g| {
                offered = object_targets(g);
                Action::Target(obj(bears))
            });
            assert!(offered.contains(&bears) && offered.contains(&dain) && !offered.contains(&theirs));
            let axes = tokens(&g, 0, "Axe");
            assert_eq!(axes.len(), if doubled { 2 } else { 1 });
            for &x in &axes {
                assert_eq!(g.obj(x).attached_to.map(|e| e.0), Some(bears), "{n} seats");
            }
            assert_eq!(g.power(bears), 2 + axes.len() as i32);
            // Equip {2}.
            let lands = untapped_lands(&g, 0);
            act(&mut g, Action::Activate(axes[0], 0));
            run(&mut g, pick(vec![obj(dain)]));
            assert_eq!(g.obj(axes[0]).attached_to.map(|e| e.0), Some(dain));
            assert_eq!(lands - untapped_lands(&g, 0), 2);
        }
    }
}

#[test]
fn dain_ironfoot_gives_equipped_attackers_double_strike() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let dain = hand(&mut g, 0, "Dáin Ironfoot");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let home = put(&mut g, 0, "Sundial, Dawn Tyrant");
        cast_with(&mut g, dain, pick(vec![obj(bears)]));
        let sting = put(&mut g, 0, "Sting, Bilbo's Sword");
        let zcc = g.obj(home).zcc;
        g.objects[sting.0 as usize].attached_to = Some((home, zcc)); // equipped, not attacking
        g.objects[dain.0 as usize].since_turn = 0;
        attack(&mut g, &[dain, bears], q, first);
        let has = |x: ObjId| g.keywords(x).has(Keywords::DOUBLE_STRIKE);
        assert_eq!(
            (has(bears), has(dain), has(home)),
            (true, false, false),
            "{n} seats"
        );
        to_main2(&mut g);
        assert_eq!(g.players[q].life, 40 - 2 * 3 - 1);
        turn_of(&mut g, 4, 1);
        assert!(!g.keywords(bears).has(Keywords::DOUBLE_STRIKE));
    }
}

/// CR 701.3b: the Axe doesn't move to a creature it can't be attached to.
#[test]
fn dain_ironfoots_axe_stays_off_a_creature_with_protection_from_artifacts() {
    for n in [2, 4] {
        for protected in [false, true] {
            let mut g = multi(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let tower = put(&mut g, 0, "Tower of the Magistrate");
            if protected {
                activate(&mut g, tower, 0, pick(vec![obj(bears)]));
            }
            let dain = hand(&mut g, 0, "Dáin Ironfoot");
            cast_with(&mut g, dain, pick(vec![obj(bears)]));
            let axe = tokens(&g, 0, "Axe")[0];
            let on = g.obj(axe).attached_to.map(|e| e.0);
            assert_eq!(on, (!protected).then_some(bears), "{n} seats");
            assert_eq!(g.power(bears), if protected { 2 } else { 3 });
        }
    }
}

// ---------------------------------------------------------------- Fíli and Kíli, Joyous

#[test]
fn fili_and_kilis_mana_casts_only_dwarves_equipment_and_sagas() {
    for n in [2, 4] {
        let mut g = multi(n);
        let both = put(&mut g, 0, "Fíli and Kíli, Joyous");
        assert!(g.keywords(both).has(Keywords::HASTE));
        keep_lands(&mut g, 0, "Mountain", 0);
        let yes = ["Óin the Brave", "Sting, Bilbo's Sword"].map(|c| hand(&mut g, 0, c));
        let no = [
            "Lightning Bolt",
            "Sol Ring",
            "Savannah Lions",
            "Dwarven Castle Guard",
        ]
        .map(|c| hand(&mut g, 0, c));
        let saga = hand(&mut g, 0, "The Misty Mountains Cold");
        let casts = |g: &Game, c: ObjId| g.legal_actions().contains(&Action::Cast(c));
        assert!(!casts(&g, yes[0]));
        act(&mut g, Action::Activate(both, 0));
        assert!(g.items.is_empty(), "a mana ability");
        assert!(yes.iter().all(|&c| casts(&g, c)));
        // The Guard's {W} isn't red.
        assert!(no.iter().all(|&c| !casts(&g, c)));
        assert!(!casts(&g, saga), "{{2}}{{R}}, and there's {{R}}{{R}}");
        let mountain = named(&g, 0, "Mountain")[0];
        g.objects[mountain.0 as usize].tapped = false;
        assert!(casts(&g, saga));
        cast_with(&mut g, saga, first);
        assert_eq!(zone(&g, saga), Zone::Battlefield, "{n} seats");
        assert!(g.obj(mountain).tapped);
        assert!(!casts(&g, yes[0]), "spent");
    }
}

// ---------------------------------------------------------------- Ori, Plate Stacker

#[test]
fn ori_destroys_opponents_artifacts_and_enchantments_for_life() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Sol Ring");
        let mut gone = Vec::new();
        for p in 1..n {
            gone.push(put(&mut g, p, "Sol Ring"));
            gone.push(put(&mut g, p, "Glorious Anthem"));
        }
        let hard = put(&mut g, 1, "Darksteel Ingot");
        let bears = put(&mut g, 1, "Grizzly Bears");
        let ori = hand(&mut g, 0, "Ori, Plate Stacker");
        cast_with(&mut g, ori, first);
        for &x in &gone {
            assert_eq!(zone(&g, x), Zone::Graveyard);
        }
        for x in [mine, hard, bears] {
            assert_eq!(zone(&g, x), Zone::Battlefield);
        }
        assert_eq!(g.players[0].life, 40 + gone.len() as i32, "{n} seats");
    }
}

// ---------------------------------------------------------------- Sting, Bilbo's Sword

#[test]
fn sting_gets_a_hone_counter_for_each_creature_of_the_target_opponent() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let giant = put(&mut g, 0, "Sundial, Dawn Tyrant");
        let theirs: Vec<ObjId> = (0..3).map(|_| put(&mut g, q, "Savannah Lions")).collect();
        for p in (1..n).filter(|&p| p != q) {
            put(&mut g, p, "Savannah Lions");
        }
        let sting = hand(&mut g, 0, "Sting, Bilbo's Sword");
        let mut offered = Vec::new();
        cast_with(&mut g, sting, |g| {
            offered.extend(object_targets(g));
            pick(vec![Target::Player(q), obj(bears)])(g)
        });
        assert_eq!(offered, [bears, giant], "your creatures");
        assert_eq!(g.obj(sting).kind_counters, 3);
        assert_eq!((g.power(bears), g.toughness(bears)), (5, 2), "{n} seats");
        // The counters stay, and go with Sting.
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![obj(theirs[0])]));
        act(&mut g, Action::Activate(sting, 0));
        run(&mut g, pick(vec![obj(giant)]));
        assert_eq!((g.power(bears), g.power(giant)), (2, 6), "{n} seats");
    }
}

#[test]
fn stings_creature_is_optional_and_it_works_at_instant_speed() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, q, "Savannah Lions");
        turn_of(&mut g, 4, 1);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        let sting = hand(&mut g, 0, "Sting, Bilbo's Sword");
        cast_with(&mut g, sting, |g| {
            let l = g.legal_actions();
            let want = [Action::Target(Target::Player(q)), Action::No];
            want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
        });
        assert_eq!(g.obj(sting).kind_counters, 1, "{n} seats");
        assert_eq!((g.obj(sting).attached_to, g.power(bears)), (None, 2));
    }
}

/// CR 122.2: the hone counters don't come back with Sting.
#[test]
fn stings_hone_counters_end_as_it_leaves() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put_n(&mut g, q, "Savannah Lions", 3);
        let sting = hand(&mut g, 0, "Sting, Bilbo's Sword");
        cast_with(&mut g, sting, pick(vec![Target::Player(q), obj(bears)]));
        assert_eq!((g.obj(sting).kind_counters, g.power(bears)), (3, 5));
        g.move_card(sting, Zone::Hand);
        assert_eq!(g.power(bears), 2);
        g.move_card(theirs[0], Zone::Graveyard);
        cast_with(&mut g, sting, pick(vec![Target::Player(q), obj(bears)]));
        assert_eq!((g.obj(sting).kind_counters, g.power(bears)), (2, 4), "{n} seats");
    }
}

// ---------------------------------------------------------------- The Master of Lake-town

#[test]
fn the_master_mills_whoever_loses_life() {
    for n in [2, 4] {
        for q in 0..n {
            let mut g = multi(n);
            let master = put(&mut g, 0, "The Master of Lake-town");
            assert!(g.keywords(master).has(Keywords::DEATHTOUCH));
            let libraries: Vec<usize> = (0..n).map(|p| g.players[p].library.len()).collect();
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, bolt, pick(vec![Target::Player(q)]));
            for p in 0..n {
                let milled = libraries[p] - g.players[p].library.len();
                assert_eq!(milled, if p == q { 3 } else { 0 }, "seat {p}, {n} seats");
            }
        }
    }
}

#[test]
fn the_master_sees_life_lost_without_damage_and_its_controllers_opponents_spells() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, q, "The Master of Lake-town");
        let sign = hand(&mut g, 0, "Sign in Blood");
        let library = g.players[0].library.len();
        cast_with(&mut g, sign, pick(vec![Target::Player(0)]));
        assert_eq!(g.players[0].life, 38);
        assert_eq!(
            library - g.players[0].library.len(),
            2 + 2,
            "two drawn, two milled; {n} seats"
        );
    }
}

#[test]
fn the_master_draws_for_each_full_graveyard() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let master = put(&mut g, 0, "The Master of Lake-town");
        for p in 0..n {
            // With the Master and Murder seat 0 has seven too.
            let cards = if p == 0 {
                5
            } else if p == q {
                7
            } else {
                6
            };
            for _ in 0..cards {
                graveyard(&mut g, p, "Plains");
            }
        }
        let murder = hand(&mut g, 0, "Murder");
        let cards = hand_len(&g, 0);
        cast_with(&mut g, murder, pick(vec![obj(master)]));
        assert_eq!(zone(&g, master), Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), cards - 1 + 2, "{n} seats");
    }
}

// ---------------------------------------------------------------- The Misty Mountains Cold

#[test]
fn the_misty_mountains_cold_makes_its_dragon_on_the_fourth_treasure() {
    for n in [2, 4] {
        let mut g = multi(n);
        let saga = hand(&mut g, 0, "The Misty Mountains Cold");
        cast_with(&mut g, saga, first);
        for k in 1..=4 {
            if k > 1 {
                turn_of(&mut g, 3 + (k as u32 - 1) * n as u32, 0);
            }
            assert_eq!(tokens(&g, 0, "Treasure").len(), k, "chapter {k}, {n} seats");
            assert_eq!(tokens(&g, 0, "Dragon").len(), usize::from(k == 4));
        }
        assert_eq!(zone(&g, saga), Zone::Graveyard);
        let dragon = tokens(&g, 0, "Dragon")[0];
        assert_eq!((g.power(dragon), g.toughness(dragon)), (6, 6));
        assert!(g.keywords(dragon).has(Keywords::FLYING));
        assert_eq!(g.colors_of(dragon), [false, false, false, true, false]);
    }
}

#[test]
fn the_misty_mountains_cold_needs_your_treasures_and_itself() {
    for n in [2, 4] {
        for gone in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Thorin, King of Durin's Folk");
            for _ in 0..3 {
                let guard = hand(&mut g, 0, "Dwarven Castle Guard");
                cast_with(&mut g, guard, first);
            }
            assert_eq!(tokens(&g, 0, "Treasure").len(), 3);
            let saga = hand(&mut g, 0, "The Misty Mountains Cold");
            act(&mut g, Action::Cast(saga));
            while zone(&g, saga) != Zone::Battlefield {
                act(&mut g, Action::PassPriority);
            }
            assert_eq!(g.items.len(), 1, "chapter I");
            if gone {
                let axe = hand(&mut g, 0, "Naturalize");
                act(&mut g, Action::Cast(axe));
                act(&mut g, Action::Target(obj(saga)));
            }
            settle(&mut g);
            assert_eq!(tokens(&g, 0, "Treasure").len(), 4);
            assert_eq!(zone(&g, saga), Zone::Graveyard);
            assert_eq!(tokens(&g, 0, "Dragon").len(), usize::from(!gone), "{n} seats");
        }
    }
}

/// Changeling is every creature type, and Treasure isn't one (CR 205.3g, 702.73a).
#[test]
fn a_changeling_is_no_treasure_for_the_misty_mountains_cold() {
    for n in [2, 4] {
        for (treasures, dragons) in [(2, 0), (3, 1)] {
            let mut g = multi(n);
            put(&mut g, 0, "Changeling Outcast");
            for _ in 0..treasures {
                token(&mut g, 0, "Treasure");
            }
            let saga = hand(&mut g, 0, "The Misty Mountains Cold");
            cast_with(&mut g, saga, first);
            assert_eq!(tokens(&g, 0, "Treasure").len(), treasures + 1);
            assert_eq!(
                tokens(&g, 0, "Dragon").len(),
                dragons,
                "{treasures} before, {n} seats"
            );
            let there = zone(&g, saga) == Zone::Battlefield;
            assert_eq!(there, dragons == 0);
        }
    }
}

// ---------------------------------------------------------------- Thorin, King of Durin's Folk

#[test]
fn thorin_makes_treasures_and_strengthens_other_dwarves() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, 0, "Sol Ring"); // no token
        let theirs = put(&mut g, q, "Dwarven Castle Guard");
        let thorin = hand(&mut g, 0, "Thorin, King of Durin's Folk");
        cast_with(&mut g, thorin, first);
        assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
        let lions = hand(&mut g, 0, "Savannah Lions");
        cast_with(&mut g, lions, first);
        assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
        // Fíli and his Dwarf token: tokens count for Thorin.
        let fili = hand(&mut g, 0, "Fíli the Pathfinder");
        cast_with(&mut g, fili, first);
        assert_eq!(tokens(&g, 0, "Treasure").len(), 3);
        let dwarf = tokens(&g, 0, "Dwarf")[0];
        // Thorin, the Ring and Fíli make a story: +1/+1 from Fíli.
        assert!(g.has_enduring_story(0));
        assert_eq!((g.power(dwarf), g.toughness(dwarf)), (2 + 3 + 1, 3), "{n} seats");
        assert_eq!((g.power(fili), g.power(thorin)), (2 + 3 + 1, 4 + 1));
        assert_eq!(g.power(lions), 2 + 1);
        assert_eq!(g.power(theirs), g.def_of(theirs).power);
    }
}

// ---------------------------------------------------------------- Games without these cards

#[test]
fn a_game_without_these_cards_sets_nothing() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        for _ in 0..3 {
            put(&mut g, 0, "Sol Ring");
        }
        let bears = put(&mut g, q, "Grizzly Bears");
        let pie = hand(&mut g, 0, "Bake into a Pie");
        cast_with(&mut g, pie, pick(vec![obj(bears)]));
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Player(q)]));
        assert!(!g.w4cw5.on && !g.w4cw5.food && !g.w4cw5.hone);
        assert_eq!(g.w4cw5.story, [false; MAX_SEATS]);
        assert_eq!(tokens(&g, 0, "Food").len(), 1);
        assert!(tokens(&g, 0, "Treasure").is_empty(), "{n} seats");
    }
}
