//! Cards push 4, lane tokcards2. Scripts in src/scripts/w4_c_tokcards2.rs, The Moment's engine piece in bolt-core's
//! game/w4c_tokcards2.rs.
//! Helpers copied from tests/w4_c_p910.rs. Rulings quoted: Scryfall, read 2026-12-23.
//!
//! Parked:
// The Girl in the Fireplace: [needs:token=2/2 white Horse with "Doctors you control have horsemanship."][needs:static]
//   horsemanship is `W4cRestrictRule::Horsemanship` on core-w4-restrict; no branch has the Horse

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

#[test]
fn every_scripted_card_is_supported() {
    assert_eq!(bolt_cards::scripts::W4_C_TOKCARDS2_SCRIPTED.len(), 7);
    for name in bolt_cards::scripts::W4_C_TOKCARDS2_SCRIPTED {
        supported(name);
    }
}

#[test]
fn wizened_mentor() {
    let mut g = game_n(4);
    put(&mut g, 0, "Wizened Mentor");
    let activate = |g: &mut Game, p: usize, name: &str| {
        let x = put(g, p, name);
        priority(g, p);
        act(g, Action::Activate(x, 0));
        run(g, first);
        tokens(g, 0, "Zombie").len()
    };
    assert_eq!(activate(&mut g, 0, "Merfolk Looter"), 0, "your own");
    // A mana ability.
    let ring = put(&mut g, 2, "Sol Ring");
    g.manual_mana[2] = true; // TapForMana is offered
    priority(&mut g, 2);
    act(&mut g, Action::TapForMana(ring, 5));
    g.manual_mana[2] = false;
    run(&mut g, first);
    assert!(tokens(&g, 0, "Zombie").is_empty());
    assert_eq!(activate(&mut g, 2, "Merfolk Looter"), 1);
    assert_eq!(activate(&mut g, 2, "Merfolk Looter"), 1, "once each turn");
    assert_eq!(
        activate(&mut g, 3, "Merfolk Looter"),
        1,
        "for all opponents together"
    );
    let zombie = tokens(&g, 0, "Zombie")[0];
    assert_eq!(pt(&g, zombie), (1, 1));
    assert_eq!(g.def_of(zombie).colors, [true, false, false, false, false]);
    assert!(
        (1..4).all(|p| tokens(&g, p, "Zombie").is_empty()),
        "you create it"
    );
    // Another turn. An ability of a card in a graveyard isn't a permanent's; an enchantment's is.
    turn_of(&mut g, 5, 2);
    let behemoth = graveyard(&mut g, 2, "Perennial Behemoth");
    let unearth = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(x, _) if x == behemoth))
        .expect("unearth");
    act(&mut g, unearth);
    run(&mut g, first);
    assert_eq!(zone(&g, behemoth), Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
    let bombs = put(&mut g, 2, "Goblin Bombardment");
    let fodder = put(&mut g, 2, "Memnite");
    priority(&mut g, 2);
    act(&mut g, Action::ActivateWith(bombs, 0, fodder));
    run(&mut g, pick(vec![Target::Player(3)]));
    assert_eq!(tokens(&g, 0, "Zombie").len(), 2);
    // A loyalty ability.
    turn_of(&mut g, 6, 3);
    let jace = put(&mut g, 3, "Jace, the Mind Sculptor");
    g.objects[jace.0 as usize].loyalty = 5;
    answer(&mut g, Action::Loyalty(jace, 1));
    run(&mut g, first);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 3);
}

// ---- Vrestin, Menoptra Leader ----

/// What a creature attacks.
#[derive(Clone, Copy)]
enum At {
    P(usize),
    W(ObjId),
}

/// `declare`, at players and planeswalkers (a game with more than two seats).
fn declare_at(g: &mut Game, attackers: &[(ObjId, At)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(a, at) in attackers {
        let action = match at {
            At::P(q) => Action::AttackPlayer(a, q),
            At::W(w) => Action::AttackPlaneswalker(a, w),
        };
        act(g, action);
    }
    act(g, Action::FinishAttacks);
}

/// `src`'s triggers on the stack.
fn waiting(g: &Game, src: ObjId) -> usize {
    g.items.iter().filter(|i| i.source == src).count()
}

#[test]
fn vrestin_brings_insects_and_grows_those_that_attack() {
    let mut g = multi(4);
    let v = hand(&mut g, 0, "Vrestin, Menoptra Leader");
    act(&mut g, Action::CastX(v, 3));
    settle(&mut g);
    assert_eq!(pt(&g, v), (3, 3));
    let t = tokens(&g, 0, "Alien Insect");
    assert_eq!(t.len(), 3);
    assert!(t
        .iter()
        .all(|&x| pt(&g, x) == (1, 1) && g.keywords(x).has(Keywords::FLYING)));
    assert_eq!(g.colors_of(t[0]), [true, false, false, false, true]);
    assert!((1..4).all(|q| tokens(&g, q, "Alien Insect").is_empty()));
    let bears = put(&mut g, 0, "Grizzly Bears");
    let w = put(&mut g, 3, "Jace, the Mind Sculptor");
    g.objects[w.0 as usize].loyalty = 5;
    turn_of(&mut g, 7, 0);
    // Different defenders, a planeswalker among them: one trigger, a counter on each Insect.
    declare_at(
        &mut g,
        &[
            (v, At::P(1)),
            (t[0], At::P(2)),
            (t[1], At::W(w)),
            (bears, At::P(2)),
        ],
    );
    assert_eq!(waiting(&g, v), 1);
    settle(&mut g);
    let size = [v, t[0], t[1], t[2], bears].map(|x| pt(&g, x));
    assert_eq!(size, [(4, 4), (2, 2), (2, 2), (1, 1), (2, 2)]);
}

/// CR 107.3m, 113.7a: X is the spell's, whatever happens to Vrestin once the ability has triggered.
#[test]
fn vrestin_brings_insects_though_he_left_first() {
    for n in [2, 4] {
        for answer in ["Murder", "Unsummon", "Cloudshift"] {
            let mut g = multi(n);
            let v = hand(&mut g, 0, "Vrestin, Menoptra Leader");
            act(&mut g, Action::CastX(v, 3));
            resolve_one(&mut g);
            assert_eq!((pt(&g, v), waiting(&g, v)), ((3, 3), 1));
            assert!(tokens(&g, 0, "Alien Insect").is_empty());
            play(&mut g, 0, answer, pick(vec![o(v)]));
            // Blinked, he is a new object with X = 0: a 0/0 that brings none of his own.
            assert_ne!(zone(&g, v), Zone::Battlefield, "{answer}");
            assert_eq!(tokens(&g, 0, "Alien Insect").len(), 3, "{answer}, {n} seats");
        }
    }
}

/// Mirrormind Crown: "you may instead create that many tokens that are copies of equipped creature."
#[test]
fn vrestin_asks_about_mirrormind_crown() {
    for (answer, made) in [(Action::Yes, [3, 0]), (Action::No, [0, 3])] {
        let mut g = multi(4);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let crown = put(&mut g, 0, "Mirrormind Crown");
        let zcc = g.obj(bears).zcc;
        g.objects[crown.0 as usize].attached_to = Some((bears, zcc));
        let v = hand(&mut g, 0, "Vrestin, Menoptra Leader");
        act(&mut g, Action::CastX(v, 3));
        let mut asked = 0;
        run(&mut g, |g| {
            assert!(can(g, answer), "{:?}", g.decision);
            asked += 1;
            answer
        });
        assert_eq!(asked, 1);
        let count = ["Grizzly Bears", "Alien Insect"].map(|t| tokens(&g, 0, t).len());
        assert_eq!(count, made);
    }
}

#[test]
fn vrestin_ignores_other_attackers_and_other_players_insects() {
    let mut g = multi(4);
    let v = put(&mut g, 0, "Vrestin, Menoptra Leader");
    g.objects[v.0 as usize].counters = 2;
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare_at(&mut g, &[(bears, At::P(2))]);
    assert_eq!(waiting(&g, v), 0, "no Insect attacks");
    let theirs = put(&mut g, 2, "Virus Beetle");
    turn_of(&mut g, 5, 2);
    declare_at(&mut g, &[(theirs, At::P(3))]);
    assert_eq!(waiting(&g, v), 0, "you don't attack");
    settle(&mut g);
    assert_eq!((counters(&g, v), counters(&g, theirs)), (2, 0));
}

// ---- Shuri's Fabricator ----

/// Casts `name` from seat `p`'s hand with `f` answering, and resolves everything.
fn play(g: &mut Game, p: usize, name: &str, f: impl FnMut(&Game) -> Action) {
    let c = hand(g, p, name);
    cast_with(g, c, f);
}

#[test]
fn shuris_fabricator_makes_two_tapped_vibranium() {
    let mut g = multi(4);
    play(&mut g, 0, "Shuri's Fabricator", first);
    let made = tokens(&g, 0, "Vibranium");
    assert_eq!(made.len(), 2);
    for v in made {
        assert!(g.obj(v).tapped);
        assert!(g.types_of(v).artifact);
        assert!(g.keywords(v).has(Keywords::INDESTRUCTIBLE));
    }
    for q in 1..4 {
        assert!(tokens(&g, q, "Vibranium").is_empty(), "seat {q}");
    }
}

/// Seat `p` uses `fabricator` to return `card`, and its lands untap for what comes next. The cards it
/// could have returned.
fn fabricate(g: &mut Game, p: usize, fabricator: ObjId, card: ObjId) -> Vec<ObjId> {
    act(g, Action::Activate(fabricator, 0));
    let mut offered = Vec::new();
    run(g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered.extend(object_targets(g));
        }
        pick(vec![Target::Object(card)])(g)
    });
    assert!(g.obj(fabricator).tapped);
    assert_eq!(g.obj(card).zone, Zone::Battlefield);
    assert_eq!(g.obj(card).controller, p);
    assert!(g.obj(card).finality);
    for land in g.permanents(p).collect::<Vec<_>>() {
        if g.types_of(land).land {
            g.objects[land.0 as usize].tapped = false;
        }
    }
    offered
}

#[test]
fn shuris_fabricator_returns_an_artifact_card_from_its_controllers_graveyard() {
    // Seat 0's own, and one seat 2 has taken control of.
    for p in [0, 2] {
        let mut g = multi(4);
        let fabricator = put(&mut g, 0, "Shuri's Fabricator");
        g.objects[fabricator.0 as usize].controller = p;
        turn_of(&mut g, 3 + p as u32, p);
        let ring = graveyard(&mut g, p, "Sol Ring");
        let creature = graveyard(&mut g, p, "Steel Overseer");
        graveyard(&mut g, p, "Grizzly Bears");
        graveyard(&mut g, 2 - p, "Sol Ring");
        graveyard(&mut g, 3, "Sol Ring");
        let offered = fabricate(&mut g, p, fabricator, ring);
        assert_eq!(offered.len(), 2, "seat {p}: {offered:?}");
        assert!(offered.contains(&ring) && offered.contains(&creature), "seat {p}");
        assert_eq!(g.obj(creature).zone, Zone::Graveyard, "seat {p}");
    }
}

#[test]
fn shuris_fabricator_works_only_as_a_sorcery_and_with_a_target() {
    let mut g = multi(4);
    let fabricator = put(&mut g, 0, "Shuri's Fabricator");
    let ability = Action::Activate(fabricator, 0);
    assert!(!g.legal_actions().contains(&ability), "no artifact card");
    graveyard(&mut g, 0, "Sol Ring");
    assert!(g.legal_actions().contains(&ability));
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(!g.legal_actions().contains(&ability), "a spell on the stack");
    settle(&mut g);
    assert!(g.legal_actions().contains(&ability));
    turn_of(&mut g, 5, 2);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert_eq!(g.active, 2);
    assert!(!g.legal_actions().contains(&ability), "another player's turn");
}

/// CR 122.6: counters an object is given as it enters are put on it. All Will Be One: "Whenever you put one
/// or more counters on a permanent or player, this enchantment deals that much damage to target opponent, ..."
#[test]
fn shuris_fabricator_puts_the_finality_counter() {
    let mut g = multi(4);
    let fabricator = put(&mut g, 0, "Shuri's Fabricator");
    put(&mut g, 0, "All Will Be One");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    fabricate(&mut g, 0, fabricator, ring);
    assert_eq!(life(&g)[0], 40);
    assert_eq!(life(&g).iter().sum::<i32>(), 159, "one counter, one damage");
}

// ---- Time counters ----

fn answer(g: &mut Game, a: Action) {
    assert!(can(g, a), "{a:?} not in {:?}", g.legal_actions());
    act(g, a);
}

/// Every player passes once: the top of the stack resolves.
fn resolve_one(g: &mut Game) {
    for _ in 0..g.n_players() {
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// `p`'s next upkeep (not one that's on now), with priority and any upkeep triggers on the stack.
fn upkeep(g: &mut Game, p: usize) {
    advance(g, |g| g.step != Step::Upkeep);
    advance(g, |g| {
        g.active == p && g.step == Step::Upkeep && matches!(g.pending, Pending::Priority(_))
    });
}

fn time(g: &Game, x: ObjId) -> u8 {
    g.obj(x).time_counters
}

/// Who is asked what now (`Decision::LpPbAsk`): (player, the object it's about, why).
fn asked(g: &Game) -> Option<(usize, ObjId, LpPbWhy)> {
    match &g.decision {
        Some(Decision::LpPbAsk { source, player, why }) => Some((*player, *source, *why)),
        _ => None,
    }
}

const TRAVEL: LpPbWhy = LpPbWhy::W4cSuspend(W4cSuspendAsk::Travel);
const ORDER: LpPbWhy = LpPbWhy::W4cSuspend(W4cSuspendAsk::Order);
const ADD: Action = Action::Mode(1);
const REMOVE: Action = Action::Mode(2);

#[test]
fn dinosaurs_on_a_spaceship_sends_a_dinosaur_ahead_for_each_counter() {
    let mut g = multi(4);
    let ship = hand(&mut g, 0, "Dinosaurs on a Spaceship");
    answer(&mut g, Action::Activate(ship, 0));
    // Ruling (2024-02-02): suspending "doesn't use the stack and can't be responded to."
    assert!(g.items.is_empty());
    assert_eq!((zone(&g, ship), time(&g, ship)), (Zone::Exile, 4));
    upkeep(&mut g, 1);
    assert!(g.items.is_empty(), "only in its owner's upkeep");
    upkeep(&mut g, 0);
    resolve_one(&mut g);
    assert_eq!((time(&g, ship), g.items.len()), (3, 1));
    assert!(tokens(&g, 0, "Dinosaur").is_empty(), "a trigger on the stack");
    resolve_one(&mut g);
    let t = tokens(&g, 0, "Dinosaur");
    assert_eq!(t.len(), 1);
    assert_eq!(pt(&g, t[0]), (2, 2));
    assert!(g.keywords(t[0]).has(Keywords::FLYING) && g.keywords(t[0]).has(Keywords::HASTE));
    assert_eq!(g.colors_of(t[0]), [true, false, false, true, false]);
    assert!((1..4).all(|q| tokens(&g, q, "Dinosaur").is_empty()));

    // Ruling (2023-10-13): for the last counter "both its last ability and the \"cast this spell\" part
    // of the suspend ability will trigger. They can be put on the stack in either order."
    g.objects[ship.0 as usize].time_counters = 1;
    upkeep(&mut g, 1);
    upkeep(&mut g, 0);
    resolve_one(&mut g);
    assert_eq!(asked(&g), Some((0, ship, ORDER)));
    answer(&mut g, Action::Mode(0)); // the Dinosaur first
    assert_eq!(g.items.len(), 2);
    resolve_one(&mut g);
    assert_eq!(tokens(&g, 0, "Dinosaur").len(), 2);
    resolve_one(&mut g);
    assert_eq!(g.pending, Pending::FreeCast(0));
    answer(&mut g, Action::Cast(ship));
    settle(&mut g);
    assert_eq!(zone(&g, ship), Zone::Battlefield);
    assert_eq!(pt(&g, ship), (7, 7), "other Dinosaurs only");
    assert!(g.keywords(ship).has(Keywords::HASTE), "suspend");
    for x in tokens(&g, 0, "Dinosaur") {
        assert_eq!(pt(&g, x), (3, 3));
        assert!(g.keywords(x).has(Keywords::VIGILANCE) && g.keywords(x).has(Keywords::TRAMPLE));
    }
}

#[test]
fn dinosaurs_on_a_spaceship_helps_only_your_other_dinosaurs() {
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Regal Imperiosaur");
    let size = pt(&g, theirs);
    let mine = put(&mut g, 0, "Regal Imperiosaur");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(pt(&g, mine), size);
    let ship = hand(&mut g, 0, "Dinosaurs on a Spaceship");
    cast_with(&mut g, ship, first); // for its mana cost
    assert_eq!(pt(&g, ship), (8, 8), "the Imperiosaur's own +1/+1");
    assert!(g.keywords(ship).has(Keywords::VIGILANCE) && g.keywords(ship).has(Keywords::TRAMPLE));
    assert!(!g.keywords(ship).has(Keywords::HASTE), "not suspended");
    assert_eq!(pt(&g, mine), (size.0 + 1, size.1 + 1));
    assert!(g.keywords(mine).has(Keywords::VIGILANCE) && g.keywords(mine).has(Keywords::TRAMPLE));
    assert_eq!((pt(&g, theirs), pt(&g, bears)), (size, (2, 2)));
    assert!(!g.keywords(theirs).has(Keywords::VIGILANCE) && !g.keywords(bears).has(Keywords::TRAMPLE));
    assert!(tokens(&g, 0, "Dinosaur").is_empty());
}

#[test]
fn time_beetle_skulks_past_and_time_travels() {
    let mut g = multi(4);
    let beetle = put(&mut g, 0, "Time Beetle");
    let ship = hand(&mut g, 0, "Dinosaurs on a Spaceship");
    answer(&mut g, Action::Activate(ship, 0));
    let clock = put(&mut g, 0, "Rotating Fireplace");
    let theirs = put(&mut g, 2, "Rotating Fireplace");
    for x in [clock, theirs] {
        g.objects[x.0 as usize].time_counters = 1;
    }
    let bears = put(&mut g, 2, "Grizzly Bears");
    let small = put(&mut g, 2, "Memnite");
    declare(&mut g, &[(beetle, 2)]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    let with = |blocker| Action::Block {
        blocker,
        attacker: beetle,
    };
    assert!(!can(&g, with(bears)), "greater power");
    assert!(can(&g, with(small)), "equal power");
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| asked(g).is_some());
    assert_eq!(life(&g), [40, 40, 39, 40]);
    // Each permanent you control with a time counter and each suspended card you own, one question each;
    // ruling (2023-10-13): "Then those changes all happen simultaneously."
    assert_eq!(asked(&g), Some((0, clock, TRAVEL)));
    answer(&mut g, ADD);
    assert_eq!(asked(&g), Some((0, ship, TRAVEL)));
    assert_eq!(time(&g, clock), 1, "not yet");
    answer(&mut g, REMOVE);
    settle(&mut g);
    assert_eq!([clock, ship, theirs].map(|x| time(&g, x)), [2, 3, 1]);
    assert_eq!(
        tokens(&g, 0, "Dinosaur").len(),
        1,
        "a counter was removed in exile"
    );
}

// ---- Transmogrifying Wand ----

/// Counters of the permanent's own named kind (eyeball, study).
fn own(g: &Game, x: ObjId) -> i32 {
    g.obj(x).kind_counters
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

/// Player 0 kills a creature with toughness 2 or less; `f` answers everything but the target.
fn shock(g: &mut Game, x: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let c = hand(g, 0, "Shock");
    cast_with(g, c, |g| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(o(x)),
        _ => f(g),
    });
}

#[test]
fn transmogrifying_wand_turns_creatures_into_oxen() {
    let mut g = game_n(4);
    let w = hand(&mut g, 0, "Transmogrifying Wand");
    cast_with(&mut g, w, first);
    assert_eq!(own(&g, w), 3);
    let oxen = |g: &Game| [0, 1, 2, 3].map(|q| tokens(g, q, "Ox").len());
    let zap = |g: &mut Game, x: ObjId| {
        g.objects[w.0 as usize].tapped = false;
        activate(g, w, 0);
        run(g, |g| match g.pending {
            Pending::ChooseTarget(_) => Action::Target(o(x)),
            _ => first(g),
        });
    };
    let bear = put(&mut g, 2, "Grizzly Bears");
    zap(&mut g, bear);
    assert_eq!((zone(&g, bear), own(&g, w)), (Zone::Graveyard, 2));
    assert_eq!(oxen(&g), [0, 0, 1, 0]);
    let ox = tokens(&g, 2, "Ox")[0];
    assert_eq!(pt(&g, ox), (2, 4));
    assert_eq!(g.def_of(ox).colors, [true, false, false, false, false]);
    // Seat 1's creature that seat 3 controls: seat 3 gets the Ox.
    let bear = put(&mut g, 1, "Grizzly Bears");
    g.objects[bear.0 as usize].controller = 3;
    zap(&mut g, bear);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(oxen(&g), [0, 0, 1, 1]);
    // Ruling (2018-07-13): an indestructible creature's controller "gets an Ox token and gets to keep that
    // creature".
    let c = put(&mut g, 2, "Darksteel Colossus");
    zap(&mut g, c);
    assert_eq!((zone(&g, c), own(&g, w)), (Zone::Battlefield, 0));
    assert_eq!(oxen(&g), [0, 0, 2, 1]);
    g.objects[w.0 as usize].tapped = false;
    assert!(!can_activate(&g, w, 0), "no counters left");
}

#[test]
fn transmogrifying_wand_only_as_a_sorcery_and_only_if_the_target_is_there() {
    let mut g = game2();
    let w = put(&mut g, 0, "Transmogrifying Wand");
    g.objects[w.0 as usize].kind_counters = 3;
    let bear = put(&mut g, 1, "Grizzly Bears");
    // Ruling (2018-07-13): with an illegal target "No player creates an Ox token."
    let mut gone = g.clone();
    activate(&mut gone, w, 0);
    act(&mut gone, Action::Target(o(bear)));
    shock(&mut gone, bear, first);
    assert_eq!(zone(&gone, bear), Zone::Graveyard);
    assert!(tokens(&gone, 0, "Ox").is_empty() && tokens(&gone, 1, "Ox").is_empty());
    advance(&mut g, |g| g.step == Step::Main1 && g.turn == 4);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert!(!can_activate(&g, w, 0), "not on another turn");
}

// ---- The Moment ----

fn on_field(g: &Game, x: ObjId) -> bool {
    g.battlefield.contains(&x)
}

#[test]
fn the_moment_counts_its_controllers_upkeeps() {
    let mut g = multi(4);
    let moment = put(&mut g, 0, "The Moment");
    upkeep(&mut g, 2);
    assert!(g.items.is_empty());
    upkeep(&mut g, 0);
    assert_eq!((time(&g, moment), g.items.len()), (0, 1));
    resolve_one(&mut g);
    assert_eq!(time(&g, moment), 1);
}

/// Rulings (2023-10-13): the creature "doesn't phase in during its controller's untap step as normal.
/// Rather, it phases in immediately after The Moment leaves the battlefield."
#[test]
fn the_moment_hides_your_creature_until_it_leaves() {
    let mut g = multi(4);
    let moment = put(&mut g, 0, "The Moment");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    g.objects[bear.0 as usize].tapped = true;
    act(&mut g, Action::Activate(moment, 0));
    assert_eq!(object_targets(&g), vec![bear], "a creature you control");
    act(&mut g, Action::Target(o(bear)));
    settle(&mut g);
    assert!(g.phased_out_now(bear) && !on_field(&g, bear) && on_field(&g, theirs));
    turn_of(&mut g, 7, 0);
    assert!(!on_field(&g, bear), "not in its untap step");
    play(&mut g, 0, "Disenchant", pick(vec![o(moment)]));
    assert_eq!(zone(&g, moment), Zone::Graveyard);
    assert!(on_field(&g, bear) && !g.obj(bear).tapped);
}

/// Ruling (2023-10-13): if it leaves "before its first activated ability resolves, the target creature
/// will be untapped, but won't phase out."
#[test]
fn the_moment_gone_first_only_untaps() {
    let mut g = multi(4);
    let moment = put(&mut g, 0, "The Moment");
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].tapped = true;
    act(&mut g, Action::Activate(moment, 0));
    act(&mut g, Action::Target(o(bear)));
    play(&mut g, 0, "Disenchant", pick(vec![o(moment)]));
    assert_eq!(zone(&g, moment), Zone::Graveyard);
    assert!(on_field(&g, bear) && !g.obj(bear).tapped);
}

/// Ruling (2023-10-13): it destroys itself "before you can sacrifice it if there are two or more time
/// counters on it", and then nothing triggers on a sacrifice.
#[test]
fn the_moment_destroys_by_its_counters_and_is_sacrificed_only_if_still_there() {
    for n in [1, 2] {
        let mut g = multi(4);
        let moment = put(&mut g, 0, "The Moment");
        let held = put(&mut g, 0, "Memnite");
        act(&mut g, Action::Activate(moment, 0));
        run(&mut g, pick(vec![o(held)]));
        assert!(g.phased_out_now(held));
        g.objects[moment.0 as usize].tapped = false;
        g.objects[moment.0 as usize].time_counters = n;
        put(&mut g, 0, "Mayhem Devil"); // mana value 3
        let ring = put(&mut g, 1, "Sol Ring");
        let zero = put(&mut g, 3, "Memnite");
        let two = put(&mut g, 2, "Grizzly Bears");
        let three = put(&mut g, 2, "Regal Imperiosaur");
        let lands = g.permanents(2).filter(|&x| g.types_of(x).land).count();
        act(&mut g, Action::Activate(moment, 1));
        run(&mut g, pick(vec![Target::Player(3)]));
        assert_eq!([ring, zero, moment].map(|x| zone(&g, x)), [Zone::Graveyard; 3]);
        assert_eq!(on_field(&g, two), n == 1);
        assert!(on_field(&g, three));
        assert_eq!(g.permanents(2).filter(|&x| g.types_of(x).land).count(), lands);
        assert!(
            on_field(&g, held),
            "back once The Moment is gone, and not destroyed"
        );
        // Mayhem Devil: "Whenever a player sacrifices a permanent".
        assert_eq!(
            life(&g),
            [40, 40, 40, if n == 1 { 39 } else { 40 }],
            "{n} counters"
        );
    }
}

/// Seat 0's lands untap, so that the mana always suffices.
fn untap_lands(g: &mut Game) {
    for land in g.permanents(0).collect::<Vec<_>>() {
        if g.types_of(land).land {
            g.objects[land.0 as usize].tapped = false;
        }
    }
}

/// Uses The Moment's last ability with `n` time counters on it; `before` is done in response.
fn erase(g: &mut Game, moment: ObjId, n: u8, before: impl FnOnce(&mut Game)) {
    untap_lands(g);
    g.objects[moment.0 as usize].time_counters = n;
    act(g, Action::Activate(moment, 1));
    assert_eq!(waiting(g, moment), 1);
    before(g);
    settle(g);
}

/// CR 608.2h: if The Moment left, the time counters it last had count.
#[test]
fn the_moment_gone_first_destroys_by_its_last_counters() {
    for n in [2, 4] {
        for answer in ["Disenchant", "Planar Incision"] {
            let mut g = multi(n);
            let moment = put(&mut g, 0, "The Moment");
            put(&mut g, 0, "Mayhem Devil"); // mana value 3
            let ring = put(&mut g, 1, "Sol Ring");
            let bears = put(&mut g, 1, "Grizzly Bears");
            erase(&mut g, moment, 1, |g| {
                play(g, 0, answer, pick(vec![o(moment)]));
            });
            assert_eq!(zone(&g, ring), Zone::Graveyard, "{answer}, {n} seats");
            assert!(on_field(&g, bears), "{answer}, {n} seats");
            // Blinked, it's another object: not the one to sacrifice.
            assert_eq!(on_field(&g, moment), answer == "Planar Incision");
            assert_eq!(time(&g, moment), 0);
            assert_eq!(life(&g), vec![40; n], "nothing was sacrificed");
        }
    }
}

/// Tokens have mana value 0 unless they copy something, and an eternalized one has no mana cost (CR
/// 702.129a, 202.3a). Vibranium is indestructible.
#[test]
fn the_moment_destroys_tokens_but_not_indestructible_ones() {
    let mut g = multi(4);
    let moment = put(&mut g, 0, "The Moment");
    play(&mut g, 0, "Shuri's Fabricator", first);
    let v = hand(&mut g, 0, "Vrestin, Menoptra Leader");
    act(&mut g, Action::CastX(v, 2));
    settle(&mut g);
    let wits = graveyard(&mut g, 0, "Champion of Wits");
    untap_lands(&mut g);
    activate(&mut g, wits, 0);
    settle(&mut g);
    let count = |g: &Game| ["Vibranium", "Alien Insect", "Champion of Wits"].map(|t| tokens(g, 0, t).len());
    assert_eq!(count(&g), [2, 2, 1]);
    let printed = put(&mut g, 2, "Champion of Wits"); // mana value 3
    erase(&mut g, moment, 1, |_| {});
    assert_eq!(count(&g), [2, 0, 0]);
    assert!(on_field(&g, printed) && on_field(&g, v));
}

/// CR 608.2f: all at once. Knight Exemplar: "Other Knight creatures you control ... have indestructible."
#[test]
fn the_moment_destroys_all_at_the_same_time() {
    for exemplar_first in [true, false] {
        let mut g = multi(4);
        let moment = put(&mut g, 0, "The Moment");
        let mut names = ["Knight Exemplar", "Knight of the White Orchid"];
        if !exemplar_first {
            names.reverse();
        }
        let knights = names.map(|name| put(&mut g, 2, name));
        erase(&mut g, moment, 3, |_| {});
        assert_eq!(
            knights.map(|x| on_field(&g, x)),
            [!exemplar_first, exemplar_first]
        );
    }
}

/// The Aura is destroyed too, and its creature is saved whichever of them entered first.
#[test]
fn the_moment_leaves_a_creature_with_umbra_armor() {
    for aura_first in [true, false] {
        let mut g = multi(4);
        let moment = put(&mut g, 0, "The Moment");
        let mut names = ["Hyena Umbra", "Grizzly Bears"];
        if !aura_first {
            names.reverse();
        }
        let mut both = names.map(|name| put(&mut g, 2, name));
        if !aura_first {
            both.reverse();
        }
        let [umbra, bears] = both;
        g.objects[umbra.0 as usize].attached_to = Some((bears, g.obj(bears).zcc));
        erase(&mut g, moment, 2, |_| {});
        assert_eq!((on_field(&g, umbra), on_field(&g, bears)), (false, true));
    }
}

/// CR 400.7: Animate Dead takes its creature along as it leaves; the creature moves once only.
#[test]
fn the_moment_moves_each_permanent_once() {
    let mut g = multi(4);
    let moment = put(&mut g, 0, "The Moment");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    play(&mut g, 0, "Animate Dead", pick(vec![o(bears)]));
    assert!(on_field(&g, bears));
    let was = g.obj(bears).zcc;
    erase(&mut g, moment, 2, |_| {});
    assert!(named(&g, 0, "Animate Dead").is_empty());
    assert_eq!((zone(&g, bears), g.obj(bears).zcc), (Zone::Graveyard, was + 1));
}

#[test]
fn the_moment_destroys_only_as_a_sorcery() {
    let mut g = multi(4);
    let moment = put(&mut g, 0, "The Moment");
    put(&mut g, 0, "Grizzly Bears");
    assert!(can_activate(&g, moment, 0) && can_activate(&g, moment, 1));
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert!(can_activate(&g, moment, 0) && !can_activate(&g, moment, 1));
}
