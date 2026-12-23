//! Push 4 core, lane gypick. Scripts in src/scripts/w4_c_gypick.rs, engine in game/w4c_gypick.rs (with its
//! own tests of the pieces no card uses yet). Helpers copied from handoff/push4/test_helpers.rs.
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

/// How many lands each seat controls.
fn lands(g: &Game) -> Vec<usize> {
    (0..g.n_players())
        .map(|p| g.permanents(p).filter(|&x| g.types_of(x).land).count())
        .collect()
}

fn hand_size(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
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

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// The first of `want` offered (as a target), else yes, else the first legal action.
fn aim(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
}

/// Passes until seat `q` has priority.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// `card` attacks one player each, unblocked, to the second main phase.
fn attack_each(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in attacks {
        act(g, Action::AttackPlayer(c, q));
    }
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

#[test]
fn every_lane_w4_c_gypick_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_GYPICK_SCRIPTED {
        supported(name);
    }
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// `x`, an Aura or Equipment `p` controls, attached to `to`.
fn put_on(g: &mut Game, p: usize, name: &str, to: ObjId) -> ObjId {
    let x = put(g, p, name);
    let zcc = g.obj(to).zcc;
    g.objects[x.0 as usize].attached_to = Some((to, zcc));
    x
}

fn host(g: &Game, x: ObjId) -> Option<ObjId> {
    let (to, zcc) = g.obj(x).attached_to?;
    (g.obj(to).zcc == zcc && zone(g, x) == Zone::Battlefield).then_some(to)
}

/// The cards a `Decision::LaneW4cGypick` offers now, if that's what is asked.
fn offered(g: &Game) -> Option<Vec<ObjId>> {
    if !matches!(g.decision, Some(Decision::LaneW4cGypick(_))) {
        return None;
    }
    let pick = |a: Action| match a {
        Action::Pick(x) => Some(x),
        _ => None,
    };
    Some(g.legal_actions().into_iter().filter_map(pick).collect())
}

/// Resolves until this lane asks something, answering targets with `want`.
fn until_asked(g: &mut Game, want: &[ObjId]) -> Vec<ObjId> {
    for _ in 0..200 {
        if let Some(cards) = offered(g) {
            return cards;
        }
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => pick(want.iter().map(|&x| Target::Object(x)).collect())(g),
        };
        act(g, a);
    }
    panic!("never asked: {:?} {:?}", g.pending, g.decision);
}

/// Seat 0 casts `name` from hand at these targets and it resolves, with all it triggers.
fn cast(g: &mut Game, name: &str, at: &[ObjId]) -> ObjId {
    let card = hand(g, 0, name);
    cast_with(g, card, pick(at.iter().map(|&x| Target::Object(x)).collect()));
    card
}

/// How many cards are above `x` in seat `p`'s library.
fn above(g: &Game, p: usize, x: ObjId) -> Option<usize> {
    g.players[p].library.iter().rev().position(|&c| c == x)
}

#[test]
fn port_of_karfell_returns_a_creature_tapped() {
    for n in [2, 4] {
        let mut g = multi(n);
        let port = put(&mut g, 0, "Port of Karfell");
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        let theirs = graveyard(&mut g, 1, "Fire Elemental");
        let milled = library(&mut g, 0, "Elvish Visionary");
        act(&mut g, Action::Activate(port, 0));
        assert_eq!(zone(&g, port), Zone::Graveyard, "sacrificed");
        let cards = until_asked(&mut g, &[]);
        assert_eq!(cards.len(), 2, "the milled one too: {cards:?}");
        assert!(cards.contains(&bear) && cards.contains(&milled) && !cards.contains(&theirs));
        assert!(!can(&g, Action::No), "it isn't optional");
        act(&mut g, Action::Pick(milled));
        settle(&mut g);
        assert_eq!(
            (zone(&g, milled), g.obj(milled).tapped),
            (Zone::Battlefield, true)
        );
        assert_eq!(zone(&g, bear), Zone::Graveyard);
        assert_eq!(hand_size(&g, 0), 1 + starting_hand(n), "the Visionary's draw");
    }

    // It enters tapped itself.
    let mut g = game2();
    let port = hand(&mut g, 0, "Port of Karfell");
    act(&mut g, Action::PlayLand(port));
    assert!(g.obj(port).tapped);
}

/// Seat 0's hand at the start of these tests.
fn starting_hand(n: usize) -> usize {
    hand_size(&multi(n), 0)
}

#[test]
fn thrilling_encore_takes_what_died_from_every_graveyard() {
    let mut g = multi(4);
    let mine: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let old: Vec<ObjId> = (0..4).map(|p| graveyard(&mut g, p, "Fire Elemental")).collect();
    let boarding = cast(&mut g, "Fists of Ironwood", &[mine[0]]);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 2);
    let stones = put(&mut g, 1, "Bonesplitter");
    cast(&mut g, "Day of Judgment", &[]);
    cast(&mut g, "Disenchant", &[stones]);
    cast(&mut g, "Thrilling Encore", &[]);
    for &x in &mine {
        assert_eq!((zone(&g, x), g.obj(x).controller), (Zone::Battlefield, 0));
    }
    for &x in &old {
        assert_eq!(zone(&g, x), Zone::Graveyard, "it was there already");
    }
    assert_eq!(zone(&g, stones), Zone::Graveyard, "not a creature card");
    assert_eq!(zone(&g, boarding), Zone::Graveyard);
    assert!(tokens(&g, 0, "Saproling").is_empty(), "a token isn't a card");
}

#[test]
fn a_card_that_left_the_graveyard_since_doesnt_count() {
    // It died, came back to hand and was discarded: put there from the hand now (CR 400.7).
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let stays = put(&mut g, 0, "Runeclaw Bear");
    cast(&mut g, "Day of Judgment", &[]);
    let hag = hand(&mut g, 0, "Desecrator Hag");
    act(&mut g, Action::Cast(hag));
    until_asked(&mut g, &[]);
    act(&mut g, Action::Pick(bear));
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Hand);
    let looting = hand(&mut g, 0, "Faithless Looting");
    act(&mut g, Action::Cast(looting));
    run(&mut g, |g| {
        let want = Action::Discard(bear);
        if can(g, want) {
            want
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    cast(&mut g, "Thrilling Encore", &[]);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(zone(&g, stays), Zone::Battlefield);
}

#[test]
fn faiths_reward_returns_your_permanents_and_you_place_the_auras() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let stones = put(&mut g, 0, "Bonesplitter");
    let armor = put_on(&mut g, 0, "Ethereal Armor", bear);
    let old = graveyard(&mut g, 0, "Fire Elemental");
    cast(&mut g, "Murder", &[bear]);
    cast(&mut g, "Murder", &[theirs]);
    let bolt = cast(&mut g, "Disenchant", &[stones]);
    assert_eq!(zone(&g, armor), Zone::Graveyard);
    let card = hand(&mut g, 0, "Faith's Reward");
    act(&mut g, Action::Cast(card));
    run(&mut g, |g| {
        // The Bears aren't on the battlefield yet as the Aura's host is chosen.
        assert!(!can(g, Action::Pick(bear)));
        if can(g, Action::Pick(lions)) {
            Action::Pick(lions)
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert!(!g.obj(bear).tapped);
    assert_eq!(zone(&g, stones), Zone::Battlefield);
    assert_eq!(host(&g, armor), Some(lions));
    for x in [theirs, old, bolt] {
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
}

#[test]
fn roots_of_wisdom_returns_a_land_or_elf_or_draws() {
    // The library is Plains: something is always milled, so its three go first.
    let mut g = multi(4);
    let elf = graveyard(&mut g, 0, "Llanowar Elves");
    let changeling = graveyard(&mut g, 0, "Changeling Outcast");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let card = hand(&mut g, 0, "Roots of Wisdom");
    act(&mut g, Action::Cast(card));
    let cards = until_asked(&mut g, &[]);
    assert_eq!(cards.len(), 5, "three Plains, an Elf and a changeling: {cards:?}");
    assert!(cards.contains(&changeling) && !cards.contains(&bear));
    let held = hand_size(&g, 0);
    act(&mut g, Action::Pick(elf));
    settle(&mut g);
    assert_eq!((zone(&g, elf), hand_size(&g, 0)), (Zone::Hand, held + 1));

    // Neither: draw a card.
    let mut g = multi(4);
    let top = library(&mut g, 0, "Grizzly Bears");
    for _ in 0..3 {
        library(&mut g, 0, "Fire Elemental");
    }
    cast(&mut g, "Roots of Wisdom", &[]);
    assert_eq!(zone(&g, top), Zone::Hand);
    assert_eq!(g.players[0].graveyard.len(), 4);
}

#[test]
fn desecrator_hag_returns_the_greatest_power() {
    let mut g = multi(4);
    let a = graveyard(&mut g, 0, "Fire Elemental");
    let b = graveyard(&mut g, 0, "Fire Elemental");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Fire Elemental");
    let card = hand(&mut g, 0, "Desecrator Hag");
    act(&mut g, Action::Cast(card));
    assert_eq!(until_asked(&mut g, &[]), vec![a, b], "tied");
    act(&mut g, Action::Pick(b));
    settle(&mut g);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Hand));

    // With one greatest there's nothing to choose; with none, nothing happens.
    cast(&mut g, "Desecrator Hag", &[]);
    assert_eq!(zone(&g, a), Zone::Hand);
    let mut g = multi(4);
    let hag = cast(&mut g, "Desecrator Hag", &[]);
    assert_eq!(zone(&g, hag), Zone::Battlefield);
}

#[test]
fn desecrator_hag_counts_a_star_in_the_graveyard() {
    // A `*` counts in every zone (CR 604.3): seven cards are in graveyards.
    let mut g = multi(4);
    let lord = graveyard(&mut g, 0, "Lord of Extinction");
    let elemental = graveyard(&mut g, 0, "Fire Elemental");
    for p in [1, 2, 3, 3, 3] {
        graveyard(&mut g, p, "Island");
    }
    cast(&mut g, "Desecrator Hag", &[]);
    assert_eq!(
        (zone(&g, lord), zone(&g, elemental)),
        (Zone::Hand, Zone::Graveyard)
    );

    // Creature, land, instant and artifact.
    let mut g = multi(4);
    let goyf = graveyard(&mut g, 0, "Tarmogoyf");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    for (p, name) in [(1, "Island"), (2, "Shock"), (3, "Bonesplitter")] {
        graveyard(&mut g, p, name);
    }
    cast(&mut g, "Desecrator Hag", &[]);
    assert_eq!((zone(&g, goyf), zone(&g, bear)), (Zone::Hand, Zone::Graveyard));

    // "Rielle gets +1/+0 for each" works only on the battlefield: she's a 0/3 card.
    let mut g = multi(4);
    let rielle = graveyard(&mut g, 0, "Rielle, the Everwise");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    for _ in 0..4 {
        graveyard(&mut g, 0, "Shock");
    }
    cast(&mut g, "Desecrator Hag", &[]);
    assert_eq!((zone(&g, rielle), zone(&g, bear)), (Zone::Graveyard, Zone::Hand));
}

#[test]
fn the_mending_of_dominaria_returns_creatures_then_lands() {
    let mut g = multi(4);
    put(&mut g, 0, "Reliquary Tower"); // no discarding
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let elf = graveyard(&mut g, 0, "Llanowar Elves");
    let land = graveyard(&mut g, 0, "Forest");
    let saga = hand(&mut g, 0, "The Mending of Dominaria");
    act(&mut g, Action::Cast(saga));
    assert_eq!(until_asked(&mut g, &[]), vec![bear, elf]);
    act(&mut g, Action::Pick(bear));
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Hand);
    // Chapter II: you may decline.
    advance(&mut g, |g| offered(g).is_some());
    assert_eq!((g.turn, offered(&g)), (7, Some(vec![elf])));
    act(&mut g, Action::No);
    turn_of(&mut g, 7, 0);
    let before = lands(&g)[0];
    let milled = g.players[0]
        .graveyard
        .iter()
        .filter(|&&c| g.def_of(c).types.land)
        .count();
    assert_eq!(milled, 5);
    turn_of(&mut g, 11, 0);
    assert_eq!(lands(&g)[0], before + 5);
    assert_eq!((zone(&g, land), g.obj(land).tapped), (Zone::Battlefield, false));
    assert_eq!(zone(&g, elf), Zone::Library);
    assert_eq!(
        g.players[0].graveyard,
        vec![saga],
        "sacrificed after its last chapter"
    );
}

#[test]
fn gerrard_is_exiled_and_the_rest_return() {
    let mut g = multi(4);
    let gerrard = put(&mut g, 0, "Gerrard, Weatherlight Hero");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let stones = put(&mut g, 0, "Bonesplitter");
    let anthem = put(&mut g, 0, "Glorious Anthem");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let old = graveyard(&mut g, 0, "Fire Elemental");
    cast(&mut g, "Disenchant", &[stones]);
    cast(&mut g, "Disenchant", &[anthem]);
    cast(&mut g, "Day of Judgment", &[]);
    assert_eq!(zone(&g, gerrard), Zone::Exile);
    for x in [bear, stones] {
        assert_eq!((zone(&g, x), g.obj(x).tapped), (Zone::Battlefield, false));
    }
    for x in [anthem, theirs, old] {
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
}

#[test]
fn the_promise_of_kahless_returns_all_the_others() {
    let mut g = multi(4);
    let warrior = put(&mut g, 0, "Elvish Warrior");
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Elvish Warrior");
    let back = ["Blood-Sport Champion", "Elvish Warrior", "Changeling Outcast"];
    let back: Vec<ObjId> = back.iter().map(|c| graveyard(&mut g, 0, c)).collect();
    let stays = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Elvish Warrior");

    // You may decline.
    let card = hand(&mut g, 0, "The Promise of Kahless");
    act(&mut g, Action::Cast(card));
    assert_eq!(until_asked(&mut g, &[]), vec![warrior]);
    act(&mut g, Action::No);
    settle(&mut g);
    assert!(back.iter().all(|&x| zone(&g, x) == Zone::Graveyard));

    let card = hand(&mut g, 0, "The Promise of Kahless");
    act(&mut g, Action::Cast(card));
    until_asked(&mut g, &[]);
    act(&mut g, Action::Pick(warrior));
    settle(&mut g);
    assert!(back.iter().all(|&x| zone(&g, x) == Zone::Battlefield));
    for x in [warrior, stays, theirs] {
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    assert_eq!(zone(&g, bear), Zone::Battlefield);
}

#[test]
fn journey_to_eternity_returns_both_and_atzal_reanimates() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let journey = cast(&mut g, "Journey to Eternity", &[bear]);
    assert_eq!(host(&g, journey), Some(bear));
    cast(&mut g, "Murder", &[bear]);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    let o = g.obj(journey);
    assert_eq!(
        (o.zone, o.transformed, o.tapped),
        (Zone::Battlefield, true, false)
    );
    assert!(g.types_of(journey).land && !g.types_of(journey).enchantment);

    let card = graveyard(&mut g, 0, "Fire Elemental");
    graveyard(&mut g, 1, "Fire Elemental");
    turn_of(&mut g, 7, 0);
    let ability = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == journey))
        .expect("Atzal's ability");
    act(&mut g, ability);
    assert!(object_targets(&g).iter().all(|&x| x == card));
    run(&mut g, pick(vec![Target::Object(card)]));
    assert_eq!(zone(&g, card), Zone::Battlefield);

    // Exiled, not dead: nothing.
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let journey = cast(&mut g, "Journey to Eternity", &[bear]);
    cast(&mut g, "Swords to Plowshares", &[bear]);
    assert_eq!(
        (zone(&g, bear), zone(&g, journey)),
        (Zone::Exile, Zone::Graveyard)
    );
}

/// A land that died as a creature did die (CR 603.10a), though its card isn't a creature card.
#[test]
fn an_animated_land_that_dies_comes_back() {
    for spell in ["Journey to Eternity", "Necrogen Communion", "Not Dead After All"] {
        let mut g = multi(4);
        let den = put(&mut g, 0, "Den of the Bugbear");
        act(&mut g, Action::Activate(den, 0));
        settle(&mut g);
        assert!(g.types_of(den).creature);
        let card = cast(&mut g, spell, &[den]);
        let before = g.obj(den).zcc;
        cast(&mut g, "Murder", &[den]);
        assert_eq!(
            (zone(&g, den), g.obj(den).zcc),
            (Zone::Battlefield, before + 2),
            "{spell}"
        );
        assert!(!g.types_of(den).creature, "a new object");
        assert_eq!(g.obj(card).transformed, spell == "Journey to Eternity");
    }
}

#[test]
fn next_of_kin_puts_a_lesser_creature_and_follows_it() {
    let mut g = multi(4);
    let big = put(&mut g, 1, "Fire Elemental"); // mana value 5
    let kin = cast(&mut g, "Next of Kin", &[big]);
    let bear = hand(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Fire Elemental");
    hand(&mut g, 0, "Shock");
    let commander = g.commanders[0].expect("a commander");
    let small = g.def_of(commander).cost.mana_value() < 5;
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    let cards = until_asked(&mut g, &[big]);
    assert_eq!(cards.contains(&commander), small, "from the command zone too");
    assert!(cards.contains(&bear) && can(&g, Action::No));
    assert_eq!(cards.len(), 1 + small as usize, "{cards:?}");
    act(&mut g, Action::Pick(bear));
    settle(&mut g);
    assert_eq!((zone(&g, bear), g.obj(bear).controller), (Zone::Battlefield, 0));
    assert_eq!(zone(&g, kin), Zone::Graveyard, "not before the end step");
    advance(&mut g, |g| g.step == Step::End);
    advance(&mut g, |g| matches!(g.pending, Pending::Priority(_)));
    assert_eq!(host(&g, kin), Some(bear));

    // Declined: the Aura stays in the graveyard.
    let murder = hand(&mut g, 0, "Murder");
    let lions = put(&mut g, 0, "Savannah Lions");
    let ornithopter = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Cast(murder));
    let cards = until_asked(&mut g, &[bear]);
    assert_eq!(cards, vec![ornithopter], "mana value less than 2");
    act(&mut g, Action::No);
    settle(&mut g);
    advance(&mut g, |g| g.turn == 5);
    assert_eq!(zone(&g, kin), Zone::Graveyard);
    assert_eq!(zone(&g, lions), Zone::Battlefield);
}

/// The dead creature's mana value is a copy's: Spark Double itself costs 4.
#[test]
fn next_of_kin_on_a_copy_reads_what_it_copied() {
    for (copied, offered) in [
        ("Fire Elemental", ["Savannah Lions", "Desecrator Hag"].as_slice()),
        ("Grizzly Bears", ["Savannah Lions"].as_slice()),
    ] {
        let mut g = multi(4);
        let original = put(&mut g, 0, copied);
        let spark = hand(&mut g, 0, "Spark Double");
        act(&mut g, Action::Cast(spark));
        while !matches!(g.pending, Pending::Decide(_)) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Pick(original));
        settle(&mut g);
        assert_eq!(g.def_of(spark).name, copied);
        cast(&mut g, "Next of Kin", &[spark]);
        let cards = [
            "Savannah Lions",
            "Grizzly Bears",
            "Desecrator Hag",
            "Fire Elemental",
        ];
        let cards = cards.map(|name| (name, hand(&mut g, 0, name)));
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        let asked = until_asked(&mut g, &[spark]);
        for (name, card) in cards {
            let lesser = offered.contains(&name) || (copied == "Fire Elemental" && name == "Grizzly Bears");
            assert_eq!(asked.contains(&card), lesser, "{name} for a copy of {copied}");
        }
    }
}

#[test]
fn cass_moves_the_auras_and_equipment_along() {
    let mut g = multi(4);
    put(&mut g, 0, "Cass, Hand of Vengeance");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let armor = put_on(&mut g, 0, "Ethereal Armor", bear);
    let glitters = put_on(&mut g, 0, "All That Glitters", bear);
    let theirs = put_on(&mut g, 1, "Pacifism", bear);
    let stones = put_on(&mut g, 0, "Bonesplitter", bear);
    let boots = put_on(&mut g, 0, "Loxodon Warhammer", bear);
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    // The spell's target, then the trigger's.
    run_until_target(&mut g, bear);
    let cards = until_asked(&mut g, &[lions]);
    assert_eq!(cards.len(), 2, "not the opponent's Aura card: {cards:?}");
    assert!(cards.contains(&armor) && cards.contains(&glitters) && !cards.contains(&theirs));
    act(&mut g, Action::Pick(armor));
    assert_eq!(offered(&g), Some(vec![glitters]));
    act(&mut g, Action::No);
    let gear = offered(&g).expect("the Equipment next");
    assert_eq!(gear.len(), 2);
    act(&mut g, Action::Pick(stones));
    assert_eq!(offered(&g), Some(vec![boots]));
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!((host(&g, armor), host(&g, stones)), (Some(lions), Some(lions)));
    assert_eq!((zone(&g, glitters), host(&g, boots)), (Zone::Graveyard, None));

    // Nothing attached: no trigger. An opponent's creature: none either.
    let plain = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 2, "Grizzly Bears");
    put_on(&mut g, 2, "Bonesplitter", foe);
    for (x, spell) in [(plain, "Shock"), (foe, "Lightning Bolt")] {
        let card = hand(&mut g, 0, spell);
        act(&mut g, Action::Cast(card));
        run_until_target(&mut g, x);
        run(&mut g, |g| panic!("asked {:?} {:?}", g.pending, g.decision));
    }
}

/// Answers the target asked now with `x`.
fn run_until_target(g: &mut Game, x: ObjId) {
    assert!(matches!(g.pending, Pending::ChooseTarget(_)), "{:?}", g.pending);
    act(g, Action::Target(Target::Object(x)));
}

#[test]
fn cass_herself_dies_enchanted() {
    let mut g = multi(4);
    let cass = put(&mut g, 0, "Cass, Hand of Vengeance");
    let lions = put(&mut g, 0, "Savannah Lions");
    let armor = put_on(&mut g, 0, "Ethereal Armor", cass);
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    run_until_target(&mut g, cass);
    assert_eq!(until_asked(&mut g, &[lions]), vec![armor]);
    act(&mut g, Action::Pick(armor));
    settle(&mut g);
    assert_eq!(host(&g, armor), Some(lions));
}

#[test]
fn three_dog_shares_an_aura_with_the_other_attackers() {
    for pay in [true, false] {
        let mut g = multi(4);
        let dog = put(&mut g, 0, "Three Dog, Galaxy News DJ");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Savannah Lions");
        let home = put(&mut g, 0, "Fire Elemental");
        let armor = put_on(&mut g, 0, "Ethereal Armor", dog);
        let glitters = put_on(&mut g, 0, "All That Glitters", dog);
        let theirs = put_on(&mut g, 1, "Curiosity", dog);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        for (x, q) in [(dog, 1), (a, 2), (b, 3)] {
            act(&mut g, Action::AttackPlayer(x, q));
        }
        if matches!(g.pending, Pending::DeclareAttackers(_)) {
            act(&mut g, Action::FinishAttacks);
        }
        let mut asked = false;
        run(&mut g, |g| {
            if let Some(cards) = offered(g) {
                asked = true;
                assert_eq!(cards, vec![armor, glitters], "not {theirs:?}, an opponent's");
                return Action::Pick(armor);
            }
            if pay {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(asked, pay);
        let mut hosts: Vec<_> = tokens(&g, 0, "Ethereal Armor")
            .iter()
            .map(|&t| host(&g, t))
            .collect();
        hosts.sort();
        if pay {
            assert_eq!(zone(&g, armor), Zone::Graveyard);
            assert_eq!(hosts, vec![Some(a), Some(b)]);
        } else {
            assert_eq!(host(&g, armor), Some(dog));
            assert!(hosts.is_empty());
        }
        assert_eq!((host(&g, glitters), g.power(home)), (Some(dog), 5));
    }
}

#[test]
fn goldwardens_gambit_equips_the_rebels() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let stones = put_on(&mut g, 0, "Bonesplitter", bear);
    let hammer = put(&mut g, 0, "Loxodon Warhammer");
    let theirs = put(&mut g, 1, "Bonesplitter");
    let card = hand(&mut g, 0, "Goldwardens' Gambit");
    act(&mut g, Action::Cast(card));
    assert_eq!(
        g.permanents(0).filter(|&x| g.obj(x).tapped).count(),
        6,
        "{{6}}{{R}}{{R}} less two"
    );
    let mut n = 0;
    run(&mut g, |g| {
        let cards = offered(g).expect("only this is asked");
        assert!(cards.contains(&stones) && cards.contains(&hammer) && !cards.contains(&theirs));
        n += 1;
        match n {
            1 => Action::Pick(stones),
            3 => Action::Pick(hammer),
            _ => Action::No,
        }
    });
    assert_eq!(n, 5);
    let rebels = tokens(&g, 0, "Rebel");
    assert_eq!(rebels.len(), 5);
    assert_eq!(
        (host(&g, stones), host(&g, hammer)),
        (Some(rebels[0]), Some(rebels[2]))
    );
    assert!(rebels.iter().all(|&r| g.keywords(r).has(Keywords::HASTE)));
    assert_eq!(
        rebels.iter().map(|&r| g.power(r)).collect::<Vec<_>>(),
        vec![4, 2, 5, 2, 2]
    );
}

#[test]
fn saint_katherine_shuffles_into_the_top_seven() {
    let mut g = multi(4);
    let saint = put(&mut g, 0, "Triumph of Saint Katherine");
    let six: Vec<ObjId> = (0..6).map(|_| library(&mut g, 0, "Grizzly Bears")).collect();
    let size = g.players[0].library.len();
    let below = g.players[0].library[size - 7];
    cast(&mut g, "Murder", &[saint]);
    assert_eq!(g.players[0].library.len(), size + 1);
    assert!(above(&g, 0, saint).expect("in the library") < 7);
    assert!(six.iter().all(|&x| above(&g, 0, x).unwrap() < 7));
    assert_eq!(above(&g, 0, below), Some(7));
    assert!(g.exile.is_empty());

    // A library of fewer cards.
    let mut g = multi(4);
    let saint = put(&mut g, 0, "Triumph of Saint Katherine");
    g.players[0].library.truncate(2);
    cast(&mut g, "Murder", &[saint]);
    assert_eq!(g.players[0].library.len(), 3);
}

#[test]
fn unexpectedly_absent_goes_beneath_x_cards_or_to_the_bottom() {
    for (x, size, want) in [(0, 60, 0), (3, 60, 3), (4, 2, 2)] {
        let mut g = multi(4);
        let bear = put(&mut g, 2, "Grizzly Bears");
        g.players[2].library.truncate(size);
        let card = hand(&mut g, 0, "Unexpectedly Absent");
        act(&mut g, Action::CastX(card, x));
        run(&mut g, pick(vec![Target::Object(bear)]));
        assert_eq!(above(&g, 2, bear), Some(want), "X = {x}, {size} cards");
    }

    // A creature someone else controls goes to its owner's library.
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let size = g.players[2].library.len();
    cast(&mut g, "Control Magic", &[bear]);
    assert_eq!(g.obj(bear).controller, 0);
    let card = hand(&mut g, 0, "Unexpectedly Absent");
    act(&mut g, Action::CastX(card, 1));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(
        (above(&g, 2, bear), g.players[2].library.len()),
        (Some(1), size + 1)
    );
}

#[test]
fn riptide_gearhulk_puts_one_permanent_of_each_opponent_third() {
    let mut g = multi(4);
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let spare = put(&mut g, 1, "Bonesplitter");
    let mine = put(&mut g, 0, "Grizzly Bears");
    cast(&mut g, "Riptide Gearhulk", &theirs);
    for (k, &x) in theirs.iter().enumerate() {
        assert_eq!(above(&g, k + 1, x), Some(2), "seat {}", k + 1);
    }
    assert!([spare, mine].iter().all(|&x| zone(&g, x) == Zone::Battlefield));
    let hulk = named(&g, 0, "Riptide Gearhulk")[0];
    let power = g.power(hulk);
    cast(&mut g, "Think Twice", &[]);
    assert_eq!(g.power(hulk), power + 1, "prowess");
}

/// Seat 1 casts `spell` on its own turn 4 and seat 0 answers with Spell Crumple.
fn crumple(spell: &str) -> (Game, ObjId, ObjId) {
    let mut g = multi(4);
    turn_of(&mut g, 4, 1);
    let theirs = hand(&mut g, 1, spell);
    let mine = hand(&mut g, 0, "Spell Crumple");
    act(&mut g, Action::Cast(theirs));
    priority_to(&mut g, 0);
    act(&mut g, Action::Cast(mine));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    (g, theirs, mine)
}

#[test]
fn spell_crumple_puts_both_on_the_bottom() {
    let (g, theirs, mine) = crumple("Grizzly Bears");
    assert_eq!(g.players[1].library[0], theirs);
    assert_eq!(g.players[0].library[0], mine);

    // A spell cast with flashback is exiled instead; Crumple still goes to the bottom.
    let mut g = multi(4);
    let twice = graveyard(&mut g, 0, "Think Twice");
    let mine = hand(&mut g, 0, "Spell Crumple");
    act(&mut g, Action::CastFlashback(twice));
    act(&mut g, Action::Cast(mine));
    run(&mut g, pick(vec![Target::Object(twice)]));
    assert_eq!(zone(&g, twice), Zone::Exile);
    assert_eq!(g.players[0].library[0], mine);
}

/// Seat 1 attacks seat 0 with two creatures and Gomazoa blocks the first, with seat 0 to act: Gomazoa, the
/// creature it blocks and the other one.
fn gomazoa_blocks() -> (Game, ObjId, ObjId, ObjId) {
    let mut g = multi(4);
    let gomazoa = put(&mut g, 0, "Gomazoa");
    let attacker = put(&mut g, 1, "Fire Elemental");
    let other = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(attacker, 0));
    act(&mut g, Action::AttackPlayer(other, 0));
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::FinishAttacks);
    }
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareBlockers(0)) {
        guard += 1;
        assert!(guard < 50, "{:?}", g.pending);
        act(&mut g, Action::PassPriority);
    }
    act(
        &mut g,
        Action::Block {
            blocker: gomazoa,
            attacker,
        },
    );
    if matches!(g.pending, Pending::DeclareBlockers(0)) {
        act(&mut g, Action::FinishBlocks);
    }
    priority_to(&mut g, 0);
    (g, gomazoa, attacker, other)
}

#[test]
fn gomazoa_shuffles_itself_and_what_it_blocks_away() {
    let (mut g, gomazoa, attacker, other) = gomazoa_blocks();
    let sizes = |g: &Game| -> Vec<usize> { (0..4).map(|p| g.players[p].library.len()).collect() };
    let before = sizes(&g);
    act(&mut g, Action::Activate(gomazoa, 0));
    settle(&mut g);
    assert_eq!(
        (zone(&g, gomazoa), zone(&g, attacker)),
        (Zone::Library, Zone::Library)
    );
    assert_eq!(zone(&g, other), Zone::Battlefield);
    assert_eq!(
        sizes(&g),
        vec![before[0] + 1, before[1] + 1, before[2], before[3]]
    );

    // The attacker blinked in response is a new object it isn't blocking (CR 400.7).
    let (mut g, gomazoa, attacker, _) = gomazoa_blocks();
    act(&mut g, Action::Activate(gomazoa, 0));
    cast(&mut g, "Flicker of Fate", &[attacker]);
    assert_eq!(
        (zone(&g, gomazoa), zone(&g, attacker)),
        (Zone::Library, Zone::Battlefield)
    );

    // Gomazoa gone in response: what it was blocking still goes (CR 608.2h).
    let (mut g, gomazoa, attacker, other) = gomazoa_blocks();
    act(&mut g, Action::Activate(gomazoa, 0));
    cast(&mut g, "Swords to Plowshares", &[gomazoa]);
    assert_eq!(
        (zone(&g, gomazoa), zone(&g, attacker), zone(&g, other)),
        (Zone::Exile, Zone::Library, Zone::Battlefield)
    );

    // Outside combat, only itself.
    let mut g = multi(4);
    let gomazoa = put(&mut g, 0, "Gomazoa");
    act(&mut g, Action::Activate(gomazoa, 0));
    settle(&mut g);
    assert_eq!(zone(&g, gomazoa), Zone::Library);
}

#[test]
fn quickling_needs_another_creature_or_goes() {
    let mut g = multi(4);
    let alone = cast(&mut g, "Quickling", &[]);
    assert_eq!(zone(&g, alone), Zone::Graveyard);

    for keep in [true, false] {
        let mut g = multi(4);
        let bear = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 1, "Grizzly Bears");
        let card = hand(&mut g, 0, "Quickling");
        act(&mut g, Action::Cast(card));
        assert_eq!(until_asked(&mut g, &[]), vec![bear]);
        act(&mut g, if keep { Action::Pick(bear) } else { Action::No });
        settle(&mut g);
        let want = if keep {
            (Zone::Battlefield, Zone::Hand)
        } else {
            (Zone::Graveyard, Zone::Battlefield)
        };
        assert_eq!((zone(&g, card), zone(&g, bear)), want);
    }
}

#[test]
fn fleetfoot_panther_returns_a_green_or_white_creature() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    put(&mut g, 0, "Fire Elemental");
    let card = hand(&mut g, 0, "Fleetfoot Panther");
    act(&mut g, Action::Cast(card));
    let cards = until_asked(&mut g, &[]);
    assert_eq!(cards, vec![bear, lions, card], "itself too, not the red one");
    assert!(!can(&g, Action::No));
    act(&mut g, Action::Pick(lions));
    settle(&mut g);
    assert_eq!((zone(&g, lions), zone(&g, card)), (Zone::Hand, Zone::Battlefield));

    // With no other, itself.
    let mut g = multi(4);
    let card = cast(&mut g, "Fleetfoot Panther", &[]);
    assert_eq!(zone(&g, card), Zone::Hand);
}

#[test]
fn living_twister_throws_lands_and_picks_them_up() {
    let mut g = multi(4);
    let twister = put(&mut g, 0, "Living Twister");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::ActivateWith(twister, 0, land));
    assert_eq!(zone(&g, land), Zone::Graveyard);
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 38, 40]);

    act(&mut g, Action::Activate(twister, 1));
    let cards = until_asked(&mut g, &[]);
    assert_eq!(cards.len(), 3, "the lands tapped for mana: {cards:?}");
    assert!(cards.iter().all(|&x| g.obj(x).tapped && g.types_of(x).land));
    act(&mut g, Action::Pick(cards[0]));
    settle(&mut g);
    assert_eq!(zone(&g, cards[0]), Zone::Hand);
}
