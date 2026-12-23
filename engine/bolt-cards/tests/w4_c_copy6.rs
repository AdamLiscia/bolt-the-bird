//! Cards push 4, core lane copy6: Vesuvan Shapeshifter and Infinite Reflection. Scripts in
//! src/scripts/w4_c_copy6.rs; the engine piece is bolt-core/src/game/w4c_copy6.rs. Helpers copied from
//! tests/w4_c_copy5.rs and tests/w4_c_facedown.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::w4c_copy4::W4cCopy4Why;
use bolt_core::game::w4c_copy6::W4cCopy6Why;
use bolt_core::game::MAX_SEATS;
use bolt_core::mana::ManaCost;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::act;
use std::sync::Arc;

fn obj(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    &g.objects[id.0 as usize]
}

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
    game_from(set("CMD").unwrap().defs.clone(), n, k)
}

fn game_from(defs: Arc<Vec<CardDef>>, n: usize, k: usize) -> Game {
    game_led(defs, n, k, "Bello, Bard of the Brambles")
}

/// With `leader` as the commander of seats 0 and 2.
fn game_led(defs: Arc<Vec<CardDef>>, n: usize, k: usize, leader: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = [leader, "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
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
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::FreeCast(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::FreeCast(_) => f(g),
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

// ------------------------------------------------------------------------------------ helpers

fn on(id: ObjId) -> Target {
    Target::Object(id)
}

/// Attacks with `who`: seat 0's, at `q` (2 players: at the opponent).
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in who {
        let a = if g.n_players() > 2 {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Answers `want` targets first, `Yes` to every yes/no, else the first legal action.
fn yes_pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            p(g)
        }
    }
}

fn to_step(g: &mut Game, step: Step) {
    advance(g, |g| g.step == step);
}

fn attackers(g: &Game) -> Vec<ObjId> {
    g.combat.as_ref().map(|c| c.attackers.clone()).unwrap_or_default()
}

fn has(g: &Game, id: ObjId, s: &str) -> bool {
    g.def_of(id).subtypes.iter().any(|x| x == s)
}

/// Casts `card` as a clone and copies `of`.
fn clone_of(g: &mut Game, card: ObjId, of: ObjId) {
    act(g, Action::Cast(card));
    run(g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(of)) {
            Action::Pick(of)
        } else {
            l[0]
        }
    });
}

// --------------------------------------------------------------------------- this lane's helpers

/// The number of the activated ability of `id` that `pick` picks.
fn ability(g: &Game, id: ObjId, pick: impl Fn(&bolt_core::Activated) -> bool) -> usize {
    let d = g.def_of(id);
    d.activated
        .iter()
        .position(pick)
        .unwrap_or_else(|| panic!("{}", d.name))
}

/// The number of `id`'s first activated ability with a target.
fn targeted(g: &Game, id: ObjId) -> usize {
    ability(g, id, |a| !a.ability.targets.is_empty())
}

/// Activates `id`'s first ability with a target, at `t`.
fn use_at(g: &mut Game, id: ObjId, t: Target) {
    let n = targeted(g, id);
    act(g, Action::Activate(id, n));
    act(g, Action::Target(t));
}

fn can_use(g: &Game, id: ObjId) -> bool {
    let n = targeted(g, id);
    g.legal_actions().contains(&Action::Activate(id, n))
}

fn counters(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters = n;
}

fn bolt(g: &mut Game, t: Target) -> ObjId {
    let c = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(c));
    act(g, Action::Target(t));
    c
}

const P0: Target = Target::Player(0);
const P1: Target = Target::Player(1);
const P2: Target = Target::Player(2);
const P3: Target = Target::Player(3);

/// Passes until `done`; attacks only if it must.
fn onward(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let easy = [
            Action::FinishAttacks,
            Action::FinishBlocks,
            Action::PassPriority,
            Action::No,
        ];
        let a = easy.into_iter().find(|a| l.contains(a)).unwrap_or(l[0]);
        act(g, a);
    }
}

fn exiled(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Exile);
    g.objects[id.0 as usize].playable = Some((p, u32::MAX));
    id
}

/// Every answer offered for this lane's question is an action clients know.
fn known(g: &Game) {
    assert!(
        matches!(g.decision, Some(Decision::W4cCopy4Ask(_))),
        "{:?}",
        g.decision
    );
    let l = g.legal_actions();
    assert!(!l.is_empty());
    for a in l {
        match a {
            Action::Pick(_) | Action::No => {}
            other => panic!("{other:?} isn't an answer to {:?}", g.decision),
        }
    }
}

fn asks(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::W4cCopy4Ask(_)))
}

/// Answers this lane's questions with `lane`, checking the answers offered, and the rest with `rest`.
fn with(
    mut lane: impl FnMut(&Game) -> Action,
    mut rest: impl FnMut(&Game) -> Action,
) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if asks(g) {
            known(g);
            lane(g)
        } else {
            rest(g)
        }
    }
}

fn never(g: &Game) -> Action {
    panic!("asked {:?}", g.decision)
}

/// The cards this lane's question offers.
fn picks(g: &Game) -> Vec<ObjId> {
    let l = g.legal_actions().into_iter();
    l.filter_map(|a| match a {
        Action::Pick(x) => Some(x),
        _ => None,
    })
    .collect()
}

fn name(g: &Game, id: ObjId) -> &str {
    g.def_of(id).name.as_str()
}

fn size(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

/// A planeswalker for `p` with this loyalty.
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

/// Passes until seat `q` has priority.
fn priority_of(g: &mut Game, q: usize) {
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && obj(g, x).tapped)
        .count()
}

fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Casts whatever is offered for free, else answers with `rest`.
fn free(mut rest: impl FnMut(&Game) -> Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if !matches!(g.pending, Pending::FreeCast(_)) {
            return rest(g);
        }
        let l = g.legal_actions();
        let cast = l.iter().copied().find(|a| *a != Action::PassPriority);
        cast.unwrap_or(l[0])
    }
}

fn untap(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].tapped = false;
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Kessig Wolf Run with this X, at `t`.
fn wolf_run(g: &mut Game, id: ObjId, x: u8, t: ObjId) {
    let n = targeted(g, id);
    act(
        g,
        Action::ActivateX {
            id,
            n,
            victim: None,
            x,
        },
    );
    act(g, Action::Target(on(t)));
}

/// The cards' own answers: this lane's question is one clients know how to answer.
fn mode_or_pick(g: &Game) {
    assert!(asks(g), "{:?}", g.decision);
    for a in g.legal_actions() {
        assert!(
            matches!(a, Action::Pick(_) | Action::No | Action::Mode(_)),
            "{a:?}"
        );
    }
}

fn zone(g: &Game, id: ObjId) -> Zone {
    obj(g, id).zone
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn cast_x(g: &mut Game, card: &str, x: u8) -> ObjId {
    let c = hand(g, 0, card);
    act(g, Action::CastX(c, x));
    c
}

// ------------------------------------------------------------------------- copy6's own helpers

/// Turned up for a manifested card's mana cost.
fn for_mana(id: ObjId) -> Action {
    Action::ActivateX {
        id,
        n: 0,
        victim: None,
        x: 0,
    }
}

/// Seat 0 casts `name` face down and it resolves.
fn face_down(g: &mut Game, name: &str) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::CastAlternative(c));
    settle(g);
    assert!(obj(g, c).face_down && zone(g, c) == Zone::Battlefield, "{name}");
    c
}

/// A face-down permanent of seat `p`'s, there since before this turn.
fn put_down(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].face_down = true;
    c
}

/// Seat 0 manifests `name` from hand with a new Scroll of Fate.
fn scroll(g: &mut Game, name: &str) -> ObjId {
    let s = put(g, 0, "Scroll of Fate");
    let c = hand(g, 0, name);
    act(g, Action::Activate(s, 0));
    run(g, |g| {
        if legal(g, Action::Pick(c)) {
            Action::Pick(c)
        } else {
            first(g)
        }
    });
    assert!(obj(g, c).face_down && zone(g, c) == Zone::Battlefield, "{name}");
    c
}

/// Infinite Reflection of seat `p`'s, there since before this turn, on `x`.
fn reflection(g: &mut Game, p: usize, x: ObjId) -> ObjId {
    let a = put(g, p, "Infinite Reflection");
    g.objects[a.0 as usize].attached_to = Some((x, obj(g, x).zcc));
    a
}

/// Casts Infinite Reflection from hand on `x`; its trigger is on the stack.
fn cast_reflection(g: &mut Game, x: ObjId) -> ObjId {
    let a = hand(g, 0, "Infinite Reflection");
    act(g, Action::Cast(a));
    act(g, Action::Target(on(x)));
    while zone(g, a) == Zone::Stack {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), 1);
    a
}

/// Answers "you may turn this creature face down" in seat 0's upkeep of turn `turn`, each time.
fn upkeep(g: &mut Game, turn: u32, a: Action) {
    advance(g, |g| g.turn == turn && g.decision == Some(Decision::May));
    assert_eq!((g.active, g.step), (0, Step::Upkeep));
    while g.decision == Some(Decision::May) {
        act(g, a);
        while g.pending == Pending::Priority(g.active) && !g.items.is_empty() {
            act(g, Action::PassPriority);
            while !g.items.is_empty() && matches!(g.pending, Pending::Priority(_)) {
                act(g, Action::PassPriority);
            }
        }
    }
}

/// Casts Vesuvan Shapeshifter face up as a copy of `of`.
fn shifter(g: &mut Game, of: ObjId) -> ObjId {
    let c = hand(g, 0, "Vesuvan Shapeshifter");
    clone_of(g, c, of);
    assert_eq!(zone(g, c), Zone::Battlefield);
    c
}

fn cards(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

#[test]
fn every_core_lane_copy6_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_COPY6_SCRIPTED {
        supported(name);
    }
}

// ------------------------------------------------------------------------- Vesuvan Shapeshifter

#[test]
fn shapeshifter_copies_until_its_turned_face_down_and_then_something_else() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = shifter(&mut g, angel);
    assert_eq!((name(&g, c), size(&g, c)), ("Serra Angel", (4, 4)));
    upkeep(&mut g, 5, Action::Yes);
    assert_eq!((name(&g, c), size(&g, c)), ("", (2, 2)));
    assert!(!g.keywords(c).has(Keywords::FLYING));
    // Everyone saw which card that is, and it isn't manifested: its morph cost only.
    assert!(g.hidden_face_down(1).is_empty());
    assert_eq!(g.obj(c).def, cid("Vesuvan Shapeshifter"));
    let bears = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 5, 0);
    assert!(legal(&g, Action::Activate(c, 0)) && !legal(&g, for_mana(c)));
    act(&mut g, Action::Activate(c, 0));
    assert!(matches!(&g.decision, Some(Decision::W4cCopy4Ask(w))
        if **w == W4cCopy4Why::Copy6(W4cCopy6Why::TurnedUp { card: c })));
    known(&g);
    assert!(legal(&g, Action::No));
    let offered = picks(&g);
    assert!(offered.contains(&angel) && offered.contains(&bears) && !offered.contains(&c));
    act(&mut g, Action::Pick(bears));
    assert_eq!((name(&g, c), size(&g, c)), ("Grizzly Bears", (2, 2)));
    assert_eq!(g.pending, Pending::Priority(0));
    // It has the ability again, and may stay as it is.
    upkeep(&mut g, 7, Action::No);
    assert_eq!(name(&g, c), "Grizzly Bears");
    // Anywhere else it's its own card.
    let u = hand(&mut g, 0, "Unsummon");
    turn_of(&mut g, 7, 0);
    cast_with(&mut g, u, pick(vec![on(c)]));
    assert_eq!((zone(&g, c), name(&g, c)), (Zone::Hand, "Vesuvan Shapeshifter"));
}

#[test]
fn shapeshifter_turned_up_has_the_turned_up_abilities_of_what_it_copies_only() {
    let mut g = game2();
    put(&mut g, 0, "Secret Plans");
    let rager = put(&mut g, 1, "Phyrexian Rager");
    let c = face_down(&mut g, "Vesuvan Shapeshifter");
    let (n, l) = (cards(&g, 0), life(&g));
    act(&mut g, Action::Activate(c, 0));
    // Nothing triggers before the choice.
    assert!(asks(&g) && g.items.is_empty() && g.triggered.is_empty());
    act(&mut g, Action::Pick(rager));
    settle(&mut g);
    // Secret Plans draws; the Rager's own trigger is for entering.
    assert_eq!(
        (name(&g, c), cards(&g, 0), life(&g)),
        ("Phyrexian Rager", n + 1, l)
    );

    // "As this creature is turned face up": Hooded Hydra's five counters.
    let mut g = game2();
    let hydra = put(&mut g, 1, "Hooded Hydra");
    counters(&mut g, hydra, 2);
    let c = face_down(&mut g, "Vesuvan Shapeshifter");
    act(&mut g, Action::Activate(c, 0));
    act(&mut g, Action::Pick(hydra));
    assert_eq!((name(&g, c), size(&g, c)), ("Hooded Hydra", (5, 5)));

    // "When this creature is turned face up", but no megamorph counter: its morph cost was paid.
    let mut g = game2();
    let slayer = put(&mut g, 1, "Hidden Dragonslayer");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = face_down(&mut g, "Vesuvan Shapeshifter");
    act(&mut g, Action::Activate(c, 0));
    act(&mut g, Action::Pick(slayer));
    run(&mut g, pick(vec![on(angel)]));
    assert_eq!((name(&g, c), obj(&g, c).counters), ("Hidden Dragonslayer", 0));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

#[test]
fn shapeshifter_that_copies_nothing_is_a_0_0() {
    let mut g = game2();
    put(&mut g, 1, "Serra Angel");
    let c = face_down(&mut g, "Vesuvan Shapeshifter");
    act(&mut g, Action::Activate(c, 0));
    act(&mut g, Action::No);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    // With no other creature nobody is asked.
    let mut g = game2();
    let c = face_down(&mut g, "Vesuvan Shapeshifter");
    act(&mut g, Action::Activate(c, 0));
    assert!(!asks(&g));
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn shapeshifter_turned_up_by_a_spell_is_a_copy_before_the_spell_goes_on() {
    let mut g = game2();
    let elemental = put(&mut g, 1, "Fire Elemental"); // 5/4
    let c = face_down(&mut g, "Vesuvan Shapeshifter");
    let s = hand(&mut g, 0, "Showstopping Surprise");
    let mut asked = 0;
    act(&mut g, Action::Cast(s));
    run(&mut g, |g| {
        if asks(g) {
            asked += 1;
            return Action::Pick(elemental);
        }
        pick(vec![on(c)])(g)
    });
    assert_eq!((asked, name(&g, c)), (1, "Fire Elemental"));
    assert_eq!(zone(&g, elemental), Zone::Graveyard, "5 damage, not 0 or 2");
}

#[test]
fn shapeshifter_turned_up_in_another_players_turn_at_four_seats() {
    let mut g = multi(4);
    let bears = put(&mut g, 3, "Grizzly Bears");
    let c = put_down(&mut g, 2, "Vesuvan Shapeshifter");
    priority_of(&mut g, 2);
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(g.pending, Pending::Decide(2));
    act(&mut g, Action::Pick(bears));
    assert_eq!(name(&g, c), "Grizzly Bears");
    assert_eq!(g.pending, Pending::Priority(2), "they still have priority");
}

#[test]
fn a_copy_of_the_shapeshifter_can_turn_face_down_too_but_needs_a_morph_cost_to_come_back() {
    for (real, back) in [("Serra Angel", false), ("Exalted Angel", true)] {
        let mut g = game2();
        let angel = put(&mut g, 1, real);
        let c = shifter(&mut g, angel);
        turn_of(&mut g, 5, 0); // "first" may be yes or no: only the copy's own ability matters below
        if obj(&g, c).face_down {
            act(&mut g, Action::Activate(c, 0));
            act(&mut g, Action::Pick(angel));
        }
        let p = hand(&mut g, 0, "Gigantoplasm");
        clone_of(&mut g, p, c);
        assert_eq!(name(&g, p), real);
        upkeep(&mut g, 7, Action::Yes);
        turn_of(&mut g, 7, 0);
        assert!(obj(&g, p).face_down && obj(&g, c).face_down);
        assert_eq!((name(&g, p), size(&g, p)), ("", (2, 2)));
        assert!(g.hidden_face_down(1).is_empty());
        assert!(!legal(&g, for_mana(p)), "it isn't manifested");
        assert_eq!(legal(&g, Action::Activate(p, 0)), back, "{real}");
        if back {
            act(&mut g, Action::Activate(p, 0));
            assert!(!asks(&g), "it isn't a Shapeshifter");
            assert_eq!(name(&g, p), real, "that copy effect doesn't end");
        }
    }
}

#[test]
fn a_later_copy_effect_for_good_outlasts_the_face_down_status() {
    // Infinite Reflection makes it a copy for good: no upkeep ability, and it's a Bear for good.
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = shifter(&mut g, angel);
    turn_of(&mut g, 5, 0);
    if obj(&g, c).face_down {
        act(&mut g, Action::Activate(c, 0));
        act(&mut g, Action::Pick(angel));
    }
    cast_reflection(&mut g, bears);
    settle(&mut g);
    assert_eq!(name(&g, c), "Grizzly Bears");
    turn_of(&mut g, 7, 0);
    assert_eq!((name(&g, c), obj(&g, c).face_down), ("Grizzly Bears", false));
}

#[test]
fn a_double_faced_card_cant_be_turned_face_down() {
    let defs = &set("CMD").unwrap().defs;
    let two = defs
        .iter()
        .position(|d| !d.token && d.back.is_some() && d.types.creature && !d.types.land && d.toughness > 0)
        .expect("a double-faced creature card");
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let x = put_def(&mut g, 0, two);
    let c = shifter(&mut g, bears);
    cast_reflection(&mut g, c);
    settle(&mut g);
    assert_eq!(name(&g, x), "Grizzly Bears");
    upkeep(&mut g, 5, Action::Yes);
    assert!(obj(&g, c).face_down && !obj(&g, x).face_down);
}

// -------------------------------------------------------------------------- Infinite Reflection

#[test]
fn infinite_reflection_makes_your_other_nontoken_creatures_copies_for_good() {
    let mut g = multi(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let token = put(&mut g, 0, "Llanowar Elves");
    g.objects[token.0 as usize].copy_token = true;
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let third = put(&mut g, 3, "Grizzly Bears");
    counters(&mut g, angel, 2);
    let a = cast_reflection(&mut g, angel);
    settle(&mut g);
    for x in [bears, lions] {
        assert_eq!((name(&g, x), size(&g, x)), ("Serra Angel", (4, 4)));
        assert!(!g.is_token(x));
    }
    assert_eq!(name(&g, token), "Llanowar Elves");
    for x in [theirs, third] {
        assert_eq!(name(&g, x), "Grizzly Bears");
    }
    let d = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, d, pick(vec![on(a)]));
    assert_eq!((zone(&g, a), name(&g, bears)), (Zone::Graveyard, "Serra Angel"));
}

#[test]
fn infinite_reflection_copies_the_creature_it_entered_attached_to() {
    // Whatever happens to the Aura or the creature before the trigger resolves.
    for gone in ["aura", "creature", "moved"] {
        let mut g = game2();
        let angel = put(&mut g, 1, "Serra Angel");
        let elemental = put(&mut g, 1, "Fire Elemental");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let a = cast_reflection(&mut g, angel);
        match gone {
            "aura" => {
                let c = hand(&mut g, 0, "Disenchant");
                cast_with(&mut g, c, pick(vec![on(a)]));
            }
            "creature" => {
                let c = hand(&mut g, 0, "Murder");
                cast_with(&mut g, c, pick(vec![on(angel)]));
                assert_eq!(zone(&g, angel), Zone::Graveyard);
            }
            _ => g.objects[a.0 as usize].attached_to = Some((elemental, obj(&g, elemental).zcc)),
        }
        settle(&mut g);
        assert_eq!(name(&g, bears), "Serra Angel", "{gone}");
    }
}

#[test]
fn creatures_enter_as_the_enchanted_creature() {
    let mut g = game2();
    let visionary = put(&mut g, 1, "Elvish Visionary");
    let a = reflection(&mut g, 0, visionary);
    put(&mut g, 1, "Soul Warden");
    // Cast: it doesn't enter tapped, and draws a card.
    let c = hand(&mut g, 0, "Diregraf Ghoul");
    let n = cards(&g, 0);
    cast_with(&mut g, c, never);
    assert_eq!((name(&g, c), obj(&g, c).tapped), ("Elvish Visionary", false));
    assert_eq!((cards(&g, 0), life(&g)[1]), (n, 41));
    // Its own counters don't come along.
    let t = hand(&mut g, 0, "Triskelion");
    cast_with(&mut g, t, never);
    assert_eq!(
        (name(&g, t), obj(&g, t).counters, size(&g, t)),
        ("Elvish Visionary", 0, (1, 1))
    );
    // From a graveyard.
    let d = graveyard(&mut g, 0, "Diregraf Ghoul");
    let r = hand(&mut g, 0, "Reanimate");
    let n = cards(&g, 0);
    cast_with(&mut g, r, pick(vec![on(d)]));
    assert_eq!((name(&g, d), obj(&g, d).tapped), ("Elvish Visionary", false));
    assert_eq!(cards(&g, 0), n);
    // Other things that change how it enters still do.
    put(&mut g, 1, "Urabrask the Hidden");
    let b = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, b, never);
    assert_eq!((name(&g, b), obj(&g, b).tapped), ("Elvish Visionary", true));
    // Elsewhere each is its own card; without the Aura creatures enter as themselves.
    let u = hand(&mut g, 0, "Unsummon");
    cast_with(&mut g, u, pick(vec![on(b)]));
    assert_eq!((zone(&g, b), name(&g, b)), (Zone::Hand, "Memnite"));
    g.objects[a.0 as usize].attached_to = None;
    settle(&mut g);
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(name(&g, b), "Memnite");
}

#[test]
fn a_clone_under_infinite_reflection_copies_the_enchanted_creature() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 1, "Serra Angel");
    reflection(&mut g, 0, bears);
    for card in ["Gigantoplasm", "Vesuvan Shapeshifter"] {
        let c = hand(&mut g, 0, card);
        cast_with(&mut g, c, never);
        assert_eq!(name(&g, c), "Grizzly Bears");
        assert!(g.def_of(c).activated.is_empty() && g.def_of(c).triggers.is_empty());
    }
}

#[test]
fn an_enchanted_shapeshifter_that_copies_nothing_lets_the_entering_one_choose() {
    let mut g = game2();
    put(&mut g, 0, "Glorious Anthem");
    let s = put(&mut g, 0, "Vesuvan Shapeshifter");
    let angel = put(&mut g, 1, "Serra Angel");
    reflection(&mut g, 0, s);
    let c = hand(&mut g, 0, "Grizzly Bears");
    let mut asked = 0;
    cast_with(&mut g, c, |g| {
        asked += 1;
        assert_eq!(g.decision, Some(Decision::EnterAsCopy { card: c }));
        Action::Pick(angel)
    });
    assert_eq!((asked, name(&g, c), size(&g, c)), (1, "Serra Angel", (5, 5)));
    // It's a Shapeshifter's copy, over the Shapeshifter it is for good, and a Bears card.
    upkeep(&mut g, 5, Action::Yes);
    turn_of(&mut g, 5, 0);
    assert!(legal(&g, Action::Activate(c, 0)));
    let u = hand(&mut g, 0, "Unsummon");
    cast_with(&mut g, u, pick(vec![on(c)]));
    assert_eq!(name(&g, c), "Grizzly Bears");
}

#[test]
fn with_two_reflections_the_caster_chooses_which_copy_is_last() {
    for n in [0, 1] {
        let mut g = game2();
        let visionary = put(&mut g, 1, "Elvish Visionary");
        let rager = put(&mut g, 1, "Phyrexian Rager");
        reflection(&mut g, 0, visionary);
        reflection(&mut g, 0, rager);
        let (want, other) = [(visionary, "Elvish Visionary"), (rager, "Phyrexian Rager")][n];
        let c = hand(&mut g, 0, "Diregraf Ghoul");
        let (had, l) = (cards(&g, 0), life(&g)[0]);
        let mut asked = 0;
        cast_with(&mut g, c, |g| {
            known(g);
            asked += 1;
            assert_eq!(zone(g, c), Zone::Stack, "asked before it enters");
            assert_eq!(picks(g), vec![visionary, rager]);
            assert!(!legal(g, Action::No));
            Action::Pick(want)
        });
        assert_eq!((asked, name(&g, c)), (1, other));
        assert_eq!((cards(&g, 0), life(&g)[0]), (had, l - n as i32));
    }
    // Two copies of the same values are no choice.
    let mut g = game2();
    for _ in 0..2 {
        let b = put(&mut g, 1, "Grizzly Bears");
        reflection(&mut g, 0, b);
    }
    let c = hand(&mut g, 0, "Diregraf Ghoul");
    cast_with(&mut g, c, never);
    assert_eq!(name(&g, c), "Grizzly Bears");
}

#[test]
fn a_creature_put_onto_the_battlefield_waits_for_that_choice_at_four_seats() {
    let mut g = multi(4);
    let visionary = put(&mut g, 1, "Elvish Visionary");
    let rager = put(&mut g, 1, "Phyrexian Rager");
    reflection(&mut g, 2, visionary);
    reflection(&mut g, 2, rager);
    put(&mut g, 3, "Soul Warden");
    let c: Vec<ObjId> = (0..4).map(|q| graveyard(&mut g, q, "Diregraf Ghoul")).collect();
    let e = hand(&mut g, 0, "Exhume");
    let had: Vec<usize> = (0..4).map(|q| cards(&g, q)).collect();
    let mut asked = 0;
    cast_with(&mut g, e, |g| {
        if !asks(g) {
            return first(g);
        }
        known(g);
        asked += 1;
        assert_eq!(g.pending, Pending::Decide(2), "whoever controls the Auras");
        assert_eq!(picks(g), vec![visionary, rager]);
        Action::Pick(rager)
    });
    assert_eq!(asked, 1);
    let names: Vec<&str> = c.iter().map(|&x| name(&g, x)).collect();
    assert_eq!(
        names,
        [
            "Diregraf Ghoul",
            "Diregraf Ghoul",
            "Phyrexian Rager",
            "Diregraf Ghoul"
        ]
    );
    assert_eq!(
        (cards(&g, 2), cards(&g, 1)),
        (had[2] + 1, had[1]),
        "one Rager trigger"
    );
    assert_eq!(life(&g), [40, 40, 39, 44], "and four for Soul Warden");
}

#[test]
fn a_permanent_that_enters_as_no_creature_isnt_copied() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    reflection(&mut g, 0, bears);
    // A god without the devotion, and an artifact.
    for card in ["Heliod, God of the Sun", "Everflowing Chalice"] {
        let c = hand(&mut g, 0, card);
        act(&mut g, Action::Cast(c));
        run(&mut g, first);
        assert_eq!(name(&g, c), card);
    }
}

#[test]
fn a_permanent_that_another_one_makes_a_creature_enters_as_a_copy() {
    // CR 614.12: as it would exist on the battlefield. Bello: each noncreature artifact with mana value 4
    // or more is a creature during your turn.
    for (card, copied) in [("Thran Dynamo", true), ("Mind Stone", false)] {
        let mut g = game2();
        put(&mut g, 0, "Bello, Bard of the Brambles");
        let bears = put(&mut g, 1, "Grizzly Bears");
        reflection(&mut g, 0, bears);
        let c = hand(&mut g, 0, card);
        cast_with(&mut g, c, never);
        assert_eq!(name(&g, c), if copied { "Grizzly Bears" } else { card });
    }
}

#[test]
fn what_was_paid_for_the_spell_isnt_paid_for_the_copied_card() {
    // Kicker (CR 702.33e, 607.2i): the Shambler was kicked, the Kor Sanctifiers it is weren't.
    let mut g = game2();
    let kor = put(&mut g, 1, "Kor Sanctifiers");
    let a = reflection(&mut g, 0, kor);
    let c = hand(&mut g, 0, "Mold Shambler");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, never);
    assert_eq!((name(&g, c), zone(&g, a)), ("Kor Sanctifiers", Zone::Battlefield));
    // Evoke: no sacrifice, though Shriekmaw has evoke too.
    let mut g = game2();
    let maw = put(&mut g, 1, "Shriekmaw");
    reflection(&mut g, 0, maw);
    let c = hand(&mut g, 0, "Mulldrifter");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!((name(&g, c), zone(&g, c)), ("Shriekmaw", Zone::Battlefield));
    // Evoked, not dashed: it stays, without haste.
    let mut g = game2();
    let ragavan = put(&mut g, 1, "Ragavan, Nimble Pilferer");
    reflection(&mut g, 0, ragavan);
    let c = hand(&mut g, 0, "Mulldrifter");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!(name(&g, c), "Ragavan, Nimble Pilferer");
    assert!(!g.keywords(c).has(Keywords::HASTE));
    onward(&mut g, |g| g.turn == 4);
    assert_eq!(zone(&g, c), Zone::Battlefield);
}

#[test]
fn a_player_who_leaves_with_the_question_open_doesnt_stop_the_next_one() {
    let mut g = multi(4);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let two = put_down(&mut g, 2, "Vesuvan Shapeshifter");
    let three = put_down(&mut g, 3, "Vesuvan Shapeshifter");
    priority_of(&mut g, 2);
    act(&mut g, Action::Activate(two, 0));
    assert_eq!(g.pending, Pending::Decide(2));
    g.concede(2);
    priority_of(&mut g, 3);
    act(&mut g, Action::Activate(three, 0));
    assert_eq!(g.pending, Pending::Decide(3));
    act(&mut g, Action::Pick(bears));
    assert_eq!(name(&g, three), "Grizzly Bears");
}

#[test]
fn a_dashed_creature_still_goes_back_to_its_owners_hand() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    reflection(&mut g, 0, bears);
    let c = hand(&mut g, 0, "Ragavan, Nimble Pilferer");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!(name(&g, c), "Grizzly Bears");
    assert!(
        !g.keywords(c).has(Keywords::HASTE),
        "that's an ability of Ragavan's"
    );
    onward(&mut g, |g| g.turn == 4);
    assert_eq!(
        (zone(&g, c), name(&g, c)),
        (Zone::Hand, "Ragavan, Nimble Pilferer")
    );
}

#[test]
fn a_face_down_spell_enters_face_down_as_a_copy_without_its_morph() {
    let mut g = game2();
    let elemental = put(&mut g, 1, "Fire Elemental");
    reflection(&mut g, 0, elemental);
    let c = face_down(&mut g, "Exalted Angel");
    assert_eq!((name(&g, c), size(&g, c)), ("", (2, 2)));
    // What it would be face up has no morph cost, and it isn't manifested.
    assert!(!legal(&g, Action::Activate(c, 0)) && !legal(&g, for_mana(c)));
    // An effect can turn it up: it's the copy.
    let s = hand(&mut g, 0, "Showstopping Surprise");
    cast_with(&mut g, s, pick(vec![on(c)]));
    assert_eq!((name(&g, c), size(&g, c)), ("Fire Elemental", (5, 4)));
}

#[test]
fn a_manifested_creature_under_the_reflection_turns_up_for_its_own_mana_cost() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    reflection(&mut g, 0, bears);
    let c = scroll(&mut g, "Fire Elemental"); // {3}{R}{R}
    assert!(!legal(&g, Action::Activate(c, 0)) && legal(&g, for_mana(c)));
    let before = tapped_lands(&g, 0);
    act(&mut g, for_mana(c));
    assert_eq!(tapped_lands(&g, 0), before + 5);
    assert_eq!((name(&g, c), obj(&g, c).face_down), ("Grizzly Bears", false));
    // An instant card stays face down.
    let b = scroll(&mut g, "Lightning Bolt");
    assert!(!legal(&g, Action::Activate(b, 0)) && !legal(&g, for_mana(b)));
    let s = hand(&mut g, 0, "Showstopping Surprise");
    cast_with(&mut g, s, pick(vec![on(b)]));
    assert!(obj(&g, b).face_down);
}

#[test]
fn what_a_face_down_copy_really_is_stays_hidden() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    reflection(&mut g, 0, bears);
    let c = scroll(&mut g, "Fire Elemental");
    for card in ["Serra Angel", "Savannah Lions", "Memnite"] {
        library(&mut g, 0, card);
    }
    assert!(g.hidden_face_down(1).iter().any(|e| e.0 == c));
    let all = |g: &Game| {
        let p = &g.players[0];
        let own = obj(g, c).printed_def.expect("a copy");
        let mut v: Vec<usize> = p.hand.iter().chain(&p.library).map(|&x| obj(g, x).def).collect();
        v.push(own);
        v.sort_unstable();
        (own, v)
    };
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..60 {
        let mut h = g.clone();
        h.determinize(1, seed);
        assert_eq!(obj(&h, c).def, cid("Grizzly Bears"), "that's known");
        let (own, v) = all(&h);
        assert_eq!(v, all(&g).1, "seed {seed}");
        seen.insert(own);
        // Its controller knows.
        let mut h = g.clone();
        h.determinize(0, seed);
        assert_eq!(obj(&h, c).printed_def, Some(cid("Fire Elemental")));
    }
    assert!(seen.len() > 1);
}

#[test]
fn a_copy_of_a_face_down_creature_doesnt_say_what_it_is() {
    let mut g = game2();
    let hidden = put_down(&mut g, 1, "Exalted Angel");
    let mine = put(&mut g, 0, "Serra Angel");
    cast_reflection(&mut g, hidden);
    settle(&mut g);
    let c = hand(&mut g, 0, "Fire Elemental");
    cast_with(&mut g, c, never);
    let s = hand(&mut g, 0, "Vesuvan Shapeshifter");
    cast_with(&mut g, s, never);
    for x in [mine, c, s] {
        assert_eq!((name(&g, x), size(&g, x)), ("", (2, 2)));
        assert!(!obj(&g, x).face_down);
        assert_ne!(obj(&g, x).def, cid("Exalted Angel"));
    }
}

// ------------------------------------------------------------------------------ other cards

/// The same plays with and without a card of this lane in the game, over every hook: what each player
/// has after each.
fn a_game(extra: bool) -> (bool, Vec<String>) {
    let mut g = multi(4);
    if extra {
        library(&mut g, 1, "Infinite Reflection");
    }
    let mut log = Vec::new();
    let mut note = |g: &Game| {
        let all: Vec<(&str, i32, i32, i32, bool)> = (0..4)
            .flat_map(|q| g.permanents(q).collect::<Vec<_>>())
            .filter(|&x| g.types_of(x).creature)
            .map(|x| {
                let o = obj(g, x);
                (name(g, x), g.power(x), g.toughness(x), o.counters, o.tapped)
            })
            .collect();
        let cards: Vec<(usize, usize)> = (0..4)
            .map(|q| (g.players[q].hand.len(), g.players[q].graveyard.len()))
            .collect();
        log.push(format!("{:?} {cards:?} {all:?}", life(g)));
    };
    let angel = put(&mut g, 1, "Serra Angel");
    // Face down by a cast and by a manifest, turned up for either cost.
    let c = face_down(&mut g, "Exalted Angel");
    note(&g);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    note(&g);
    let m = scroll(&mut g, "Fire Elemental");
    assert_eq!(g.hidden_face_down(1).len(), 1);
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    note(&g);
    // Entering as a copy, with counters, tapped, dashed and from a graveyard.
    let c = hand(&mut g, 0, "Gigantoplasm");
    clone_of(&mut g, c, angel);
    note(&g);
    turn_of(&mut g, 7, 0);
    let c = hand(&mut g, 0, "Triskelion");
    cast_with(&mut g, c, first);
    let c = hand(&mut g, 0, "Ragavan, Nimble Pilferer");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    note(&g);
    let d = graveyard(&mut g, 0, "Diregraf Ghoul");
    let r = hand(&mut g, 0, "Reanimate");
    cast_with(&mut g, r, pick(vec![on(d)]));
    note(&g);
    onward(&mut g, |g| g.turn == 11 && g.step == Step::Main1);
    note(&g);
    (g.w4copy6.on, log)
}

#[test]
fn existing_cards_play_the_same_at_every_hook() {
    let (without, with) = (a_game(false), a_game(true));
    assert!(!without.0 && with.0);
    assert_eq!(without.1, with.1);
    assert_eq!(without.1.len(), 7);
}
