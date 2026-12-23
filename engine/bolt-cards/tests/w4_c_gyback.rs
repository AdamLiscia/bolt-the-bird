//! Push 4 core, lane gyback. Scripts in src/scripts/w4_c_gyback.rs, engine in game/w4c_gyback.rs. Helpers
//! copied from handoff/push4/test_helpers.rs.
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
fn every_lane_w4_c_gyback_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_GYBACK_SCRIPTED {
        supported(name);
    }
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Answers the target asked now with `x`.
fn target(g: &mut Game, x: ObjId) {
    assert!(matches!(g.pending, Pending::ChooseTarget(_)), "{:?}", g.pending);
    act(g, Action::Target(Target::Object(x)));
}

#[test]
fn azorius_guildmage_counters_activated_abilities_only() {
    let mut g = multi(4);
    let mage = put(&mut g, 0, "Azorius Guildmage");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let goblins = put(&mut g, 1, "Goblin Bombardment");
    let counter = Action::Activate(mage, 1);
    assert!(!can(&g, counter), "nothing on the stack");

    // A spell and a triggered ability aren't targets.
    let visionary = hand(&mut g, 0, "Elvish Visionary");
    act(&mut g, Action::Cast(visionary));
    assert!(!can(&g, counter), "a spell");
    while g.items.is_empty() || zone(&g, visionary) == Zone::Stack {
        act(&mut g, Action::PassPriority);
    }
    priority_to(&mut g, 0);
    assert_eq!(g.items.len(), 1, "the Visionary's trigger");
    assert!(!can(&g, counter), "a triggered ability");

    // An opponent's activated ability, with that trigger still below it.
    priority_to(&mut g, 1);
    let shot = g
        .legal_actions()
        .into_iter()
        .find(|a| match a {
            Action::Activate(x, _) | Action::ActivateWith(x, _, _) => *x == goblins,
            _ => false,
        })
        .expect("Goblin Bombardment");
    act(&mut g, shot);
    while !matches!(g.pending, Pending::Priority(_)) {
        let me = Action::Target(Target::Player(0));
        let a = if can(&g, me) { me } else { first(&g) };
        act(&mut g, a);
    }
    assert_eq!((zone(&g, bear), g.items.len()), (Zone::Graveyard, 2));
    priority_to(&mut g, 0);
    let held = hand_size(&g, 0);
    act(&mut g, counter);
    assert_eq!(object_targets(&g), vec![goblins]);
    target(&mut g, goblins);
    settle(&mut g);
    assert_eq!(life(&g), vec![40; 4]);
    assert_eq!(hand_size(&g, 0), held + 1, "the trigger still resolves");
}

#[test]
fn azorius_guildmage_taps_and_can_counter_its_own() {
    let mut g = multi(4);
    let mage = put(&mut g, 0, "Azorius Guildmage");
    let bear = put(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::Activate(mage, 0));
    target(&mut g, bear);
    act(&mut g, Action::Activate(mage, 1));
    assert_eq!(object_targets(&g), vec![mage], "its other ability");
    target(&mut g, mage);
    settle(&mut g);
    assert!(!g.obj(bear).tapped);

    act(&mut g, Action::Activate(mage, 0));
    target(&mut g, bear);
    settle(&mut g);
    assert!(g.obj(bear).tapped);
}

#[test]
fn vault_21_pays_for_matching_mana_values() {
    let mut g = multi(4);
    let vault = hand(&mut g, 0, "Vault 21: House Gambit");
    let junk = hand(&mut g, 0, "Fire Elemental");
    act(&mut g, Action::Cast(vault));
    let held = hand_size(&g, 0);
    run(&mut g, |g| {
        let a = Action::Discard(junk);
        if can(g, a) {
            a
        } else {
            first(g)
        }
    });
    assert_eq!((zone(&g, junk), hand_size(&g, 0)), (Zone::Graveyard, held));

    turn_of(&mut g, 8, 1);
    g.players[0].hand.clear();
    let names = [
        "Shock",
        "Opt",
        "Think Twice",
        "Grizzly Bears",
        "Fire Elemental",
        "Elvish Visionary",
    ];
    let cards: Vec<ObjId> = names.iter().map(|n| hand(&mut g, 0, n)).collect();
    let land = hand(&mut g, 0, "Forest");
    advance(&mut g, |g| matches!(g.decision, Some(Decision::LpPbAsk { .. })));
    assert_eq!((g.turn, g.pending.clone()), (11, Pending::Decide(0)));
    assert!(can(&g, Action::No) && !can(&g, Action::Pick(land)));
    for &c in &cards[..5] {
        act(&mut g, Action::Pick(c)); // 1, 1, 2, 2 and 5; five at most
    }
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 4);
    assert!(cards.iter().all(|&c| zone(&g, c) == Zone::Hand));
    assert_eq!(zone(&g, vault), Zone::Graveyard);
}

#[test]
fn auramancer_may_return_an_enchantment_card() {
    for take in [true, false] {
        let mut g = multi(4);
        let anthem = graveyard(&mut g, 0, "Glorious Anthem");
        graveyard(&mut g, 0, "Bonesplitter");
        graveyard(&mut g, 1, "Glorious Anthem");
        let card = hand(&mut g, 0, "Auramancer");
        act(&mut g, Action::Cast(card));
        run(&mut g, |g| {
            assert!(object_targets(g).iter().all(|&x| x == anthem));
            if take {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        let want = if take { Zone::Hand } else { Zone::Graveyard };
        assert_eq!(zone(&g, anthem), want);
        assert_eq!((g.power(card), g.toughness(card)), (2, 2));
    }
}

#[test]
fn nucklavee_returns_a_red_sorcery_and_a_blue_instant() {
    for take in [true, false] {
        let mut g = multi(4);
        let looting = graveyard(&mut g, 0, "Faithless Looting");
        let twice = graveyard(&mut g, 0, "Think Twice");
        let others = ["Shock", "Divination", "Grizzly Bears"];
        let others: Vec<ObjId> = others.iter().map(|n| graveyard(&mut g, 0, n)).collect();
        graveyard(&mut g, 1, "Faithless Looting");
        graveyard(&mut g, 1, "Think Twice");
        let card = hand(&mut g, 0, "Nucklavee");
        act(&mut g, Action::Cast(card));
        run(&mut g, |g| {
            let targets = object_targets(g);
            assert!(
                targets.is_empty() || targets == [looting] || targets == [twice],
                "{targets:?}"
            );
            if take {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        let want = if take { Zone::Hand } else { Zone::Graveyard };
        assert_eq!((zone(&g, looting), zone(&g, twice)), (want, want));
        assert!(others.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
    }
}

#[test]
fn wake_the_dead_only_in_an_opponents_combat() {
    let mut g = multi(4);
    let dead: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 0, "Fire Elemental")).collect();
    let attacker = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let card = hand(&mut g, 0, "Wake the Dead");
    let wake = Action::CastX(card, 2);
    assert!(!can(&g, wake), "your main phase");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(mine, 1));
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::FinishAttacks);
    }
    priority_to(&mut g, 0);
    assert!(!can(&g, wake), "your own combat");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    assert!(!can(&g, wake));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(attacker, 2)); // at someone else
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::FinishAttacks);
    }
    priority_to(&mut g, 0);
    act(&mut g, wake);
    run(
        &mut g,
        pick(dead[..2].iter().map(|&x| Target::Object(x)).collect()),
    );
    let zones = |g: &Game| -> Vec<Zone> { dead.iter().map(|&x| zone(g, x)).collect() };
    assert_eq!(
        zones(&g),
        vec![Zone::Battlefield, Zone::Battlefield, Zone::Graveyard]
    );
    advance(&mut g, |g| g.turn == 5);
    assert_eq!(zones(&g), vec![Zone::Graveyard; 3]);
    assert_eq!(zone(&g, mine), Zone::Battlefield);
}

#[test]
fn scrabbling_claws_lets_the_player_choose() {
    let mut g = multi(4);
    let claws = put(&mut g, 0, "Scrabbling Claws");
    let a = graveyard(&mut g, 2, "Shock");
    let b = graveyard(&mut g, 2, "Grizzly Bears");
    let other = graveyard(&mut g, 1, "Shock");
    act(&mut g, Action::Activate(claws, 0));
    act(&mut g, Action::Target(Target::Player(2)));
    while matches!(g.pending, Pending::Priority(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::Decide(2), "that player chooses");
    assert_eq!(g.legal_actions(), vec![Action::Pick(a), Action::Pick(b)]);
    act(&mut g, Action::Pick(b));
    settle(&mut g);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Exile));

    let held = hand_size(&g, 0);
    act(&mut g, Action::Activate(claws, 1));
    assert_eq!(zone(&g, claws), Zone::Graveyard);
    target(&mut g, other);
    settle(&mut g);
    assert_eq!((zone(&g, other), hand_size(&g, 0)), (Zone::Exile, held + 1));

    // One card or none: nothing to choose.
    for cards in [1, 0] {
        let mut g = multi(4);
        let claws = put(&mut g, 0, "Scrabbling Claws");
        let only: Vec<ObjId> = (0..cards).map(|_| graveyard(&mut g, 3, "Shock")).collect();
        act(&mut g, Action::Activate(claws, 0));
        act(&mut g, Action::Target(Target::Player(3)));
        settle(&mut g);
        assert!(only.iter().all(|&x| zone(&g, x) == Zone::Exile));
    }
}
