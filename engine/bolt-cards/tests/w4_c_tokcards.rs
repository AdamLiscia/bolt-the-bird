//! Cards push 4, core lane tokcards. Scripts in src/scripts/w4_c_tokcards.rs. Helpers as in
//! tests/w4_c_trigcond.rs, tests/w4_c_facedown.rs and tests/w4_c_mutate.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone,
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
    game_defs(set("CMD").unwrap().defs.clone(), n, k)
}

/// `game_with` on these card definitions, the CMD pool first.
fn game_defs(defs: Arc<Vec<CardDef>>, n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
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
            Pending::DeclareAttackers(_) if g.legal_actions().contains(&Action::FinishAttacks) => {
                Action::FinishAttacks
            }
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g), // a creature that has to attack, too
        };
        act(g, a);
    }
}

/// Plays on to seat `q`'s next turn, at its first main phase with priority: turns are played
/// through, as `start_turn` would skip the cleanup step that ends "until end of turn" effects.
fn turn_of(g: &mut Game, q: usize) {
    let now = g.turn;
    advance(g, |g| {
        (g.turn > now && g.active == q && g.step == Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
    let seats = g.n_players() as u32;
    assert_eq!(
        (g.turn + seats - 3) % seats,
        q as u32,
        "turn {} isn't seat {q}'s",
        g.turn
    );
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// The far opponent: seat 1 of two, seat 2 of four (not next to player 0).
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Passes to the active player's declare attackers step.
fn to_attacks(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            first(g)
        };
        act(g, a);
    }
}

#[test]
fn every_lane_tokcards_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_TOKCARDS_SCRIPTED {
        supported(name);
    }
}

// ---- Helpers of lanes trigcond and facedown ----

/// `name` (an Aura or Equipment), controlled by `p`, attached to `c`.
fn attach(g: &mut Game, p: usize, name: &str, c: ObjId) -> ObjId {
    let x = put(g, p, name);
    let zcc = g.obj(c).zcc;
    g.objects[x.0 as usize].attached_to = Some((c, zcc));
    x
}

fn walker(g: &mut Game, p: usize) -> ObjId {
    let w = put(g, p, "Jace, the Mind Sculptor");
    g.objects[w.0 as usize].loyalty = 5;
    w
}

/// `x` is now controlled by `p`: stolen.
fn steal(g: &mut Game, x: ObjId, p: usize) {
    g.objects[x.0 as usize].controller = p;
}

/// What a creature attacks.
#[derive(Clone, Copy)]
enum At {
    P(usize),
    W(ObjId),
}

/// Declares these attacks, without resolving anything.
fn declare(g: &mut Game, who: &[(ObjId, At)]) {
    to_attacks(g);
    for &(c, at) in who {
        let a = match at {
            At::P(q) if g.n_players() > 2 => Action::AttackPlayer(c, q),
            At::P(_) => Action::Attack(c),
            At::W(w) => Action::AttackPlaneswalker(c, w),
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Resolves the attack triggers and declares `pairs` of (blocker, attacker), without resolving the
/// triggers of that.
fn block(g: &mut Game, pairs: &[(ObjId, ObjId)]) {
    settle(g);
    let mut guard = 0;
    let mut done = 0;
    while !(g.step == Step::DeclareBlockers && matches!(g.pending, Pending::Priority(_))) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        if matches!(g.pending, Pending::DeclareBlockers(_)) {
            for &(blocker, attacker) in pairs {
                let b = Action::Block { blocker, attacker };
                if g.legal_actions().contains(&b) {
                    act(g, b);
                    done += 1;
                }
            }
            act(g, Action::FinishBlocks);
        } else if matches!(g.pending, Pending::Priority(_)) {
            act(g, Action::PassPriority);
        } else {
            let a = first(g);
            act(g, a);
        }
    }
    assert_eq!(done, pairs.len(), "every block was legal");
}

/// Plays on to the second main phase, without blocks.
fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

/// Passes until `p` has priority, the stack staying as it is.
fn priority_to(g: &mut Game, p: usize) {
    let (n, step) = (g.items.len(), g.step);
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
        assert_eq!((g.items.len(), g.step), (n, step), "seat {p} got no priority");
    }
}

/// `p` activates ability `n` of `x`, targeting `at`, and everything resolves.
fn activate(g: &mut Game, p: usize, x: ObjId, n: usize, at: Target) {
    priority_to(g, p);
    act(g, Action::Activate(x, n));
    run(g, pick(vec![at]));
}

/// `p` casts `name` at `at` in response to what's on the stack; everything resolves.
fn respond(g: &mut Game, p: usize, name: &str, at: ObjId) {
    let c = hand(g, p, name);
    priority_to(g, p);
    act(g, Action::Cast(c));
    run(g, pick(vec![obj(at)]));
}

/// `g.items`' and the waiting triggers of `src`.
fn waiting(g: &Game, src: ObjId) -> usize {
    g.items
        .iter()
        .chain(&g.triggered)
        .filter(|i| i.source == src)
        .count()
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// The first of `want` that's legal, else yes, else the first legal action.
fn choose(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .copied()
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
}

/// The special action (its triggers are left on the stack).
fn turn_up(g: &mut Game, id: ObjId) {
    act(g, Action::Activate(id, 0));
    assert!(!g.obj(id).face_down);
}

/// Seat `p` (with priority) casts `name` face down and it resolves.
fn face_down(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::CastAlternative(c));
    settle(g);
    assert!(g.obj(c).face_down && g.obj(c).zone == Zone::Battlefield, "{name}");
    c
}

/// Player 0 manifests `name` from hand with a new Scroll of Fate.
fn scroll(g: &mut Game, name: &str) -> ObjId {
    let s = put(g, 0, "Scroll of Fate");
    let c = hand(g, 0, name);
    act(g, Action::Activate(s, 0));
    run(g, choose(vec![Action::Pick(c)]));
    assert!(g.obj(c).face_down && g.obj(c).zone == Zone::Battlefield, "{name}");
    c
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

// ---- Namor, Atlantean King ----
// "Whenever you cast a noncreature spell, create a 1/1 blue Merfolk creature token."
// "Whenever Namor attacks a player who has more life than you, other creatures you control attacking
// that player get +2/+0 until end of turn."

/// `p` casts `name` when they next have priority, at player `at` if it targets; every "may" is
/// answered with `yes`, and everything resolves.
fn cast_saying(g: &mut Game, p: usize, name: &str, at: usize, yes: bool) {
    let c = hand(g, p, name);
    priority_to(g, p);
    act(g, Action::Cast(c));
    run(g, saying(vec![Target::Player(at)], yes));
}

/// Answers the first target offered of `want`, each "may" with `yes`, else the first legal action.
fn saying(want: Vec<Target>, yes: bool) -> impl FnMut(&Game) -> Action {
    let mut target = pick(want);
    move |g: &Game| {
        let answer = if yes { Action::Yes } else { Action::No };
        if g.legal_actions().contains(&answer) {
            answer
        } else {
            target(g)
        }
    }
}

#[test]
fn namor_makes_merfolk_for_your_noncreature_spells() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Namor, Atlantean King");
        cast_saying(&mut g, 0, "Elvish Warrior", 1, true);
        cast_saying(&mut g, 1, "Shock", 0, true);
        assert!(
            tokens(&g, 0, "Merfolk").is_empty(),
            "a creature; an opponent's spell"
        );
        cast_saying(&mut g, 0, "Shock", 1, true);
        cast_saying(&mut g, 0, "Mind Stone", 1, true);
        let made = tokens(&g, 0, "Merfolk");
        assert_eq!(made.len(), 2);
        for &m in &made {
            assert_eq!((g.power(m), g.toughness(m)), (1, 1));
            assert_eq!(g.def_of(m).colors, [false, true, false, false, false]);
            assert!(g.has_subtype(m, "Merfolk") && !g.keywords(m).has(Keywords::HEXPROOF));
        }
        for p in 1..n {
            assert!(tokens(&g, p, "Merfolk").is_empty());
        }
    }
}

#[test]
fn namor_helps_the_others_attacking_the_player_with_more_life() {
    // (the attacked player's life, whether the others get +2/+0); you have 40.
    for (theirs, pumped) in [(41, true), (40, false), (39, false)] {
        let mut g = multi(4);
        let namor = put(&mut g, 2, "Namor, Atlantean King");
        steal(&mut g, namor, 0); // attacking his owner
        g.players[1].life = 50; // attacked too, but not by Namor
        g.players[2].life = theirs;
        let v: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        let w = walker(&mut g, 2);
        declare(
            &mut g,
            &[
                (namor, At::P(2)),
                (v[0], At::P(2)),
                (v[1], At::P(1)),
                (v[2], At::W(w)),
            ],
        );
        assert_eq!(waiting(&g, namor), usize::from(pumped), "{theirs}");
        settle(&mut g);
        let of = |g: &Game| -> Vec<i32> { v.iter().map(|&x| g.power(x)).collect() };
        assert_eq!(of(&g), vec![if pumped { 4 } else { 2 }, 2, 2, 2], "{theirs}");
        assert_eq!((g.power(namor), g.toughness(v[0])), (2, 2));
        turn_of(&mut g, 1);
        assert_eq!(of(&g), vec![2; 4], "until end of turn");
    }
}

#[test]
fn namor_attacking_a_planeswalker_attacks_no_player() {
    let mut g = multi(4);
    let namor = put(&mut g, 0, "Namor, Atlantean King");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.players[2].life = 50;
    let w = walker(&mut g, 2);
    declare(&mut g, &[(namor, At::W(w)), (bears, At::P(2))]);
    assert_eq!(waiting(&g, namor), 0);
}

/// "Who has more life than you" is part of the event, not an "if": it isn't checked again. The
/// trigger also goes on without Namor.
#[test]
fn namor_isnt_asked_about_life_again_and_may_be_gone() {
    for gone in [false, true] {
        let mut g = multi(2);
        let namor = put(&mut g, 0, "Namor, Atlantean King");
        let bears = put(&mut g, 0, "Grizzly Bears");
        g.players[1].life = 41;
        declare(&mut g, &[(namor, At::P(1)), (bears, At::P(1))]);
        assert_eq!(waiting(&g, namor), 1);
        g.players[1].life = 10;
        if gone {
            respond(&mut g, 1, "Unsummon", namor);
            assert_eq!(g.obj(namor).zone, Zone::Hand);
        } else {
            settle(&mut g);
        }
        assert_eq!(g.power(bears), 4, "{gone}");
    }
}

// ---- The Fantasticar ----
// "Whenever you cast a noncreature spell, you may have The Fantasticar become an artifact creature
// until end of turn."
// "Whenever you cast your fourth noncreature spell each turn, you may sacrifice The Fantasticar. If
// you do, create four 4/4 colorless Construct artifact creature tokens with flying and haste."

/// Four seats with eight of each land, and The Fantasticar of `owner` under seat 0's control.
fn fantasticar(owner: usize) -> (Game, ObjId) {
    let mut g = game_with(4, 8);
    g.multi_combat = true;
    let car = put(&mut g, owner, "The Fantasticar");
    steal(&mut g, car, 0);
    (g, car)
}

/// Seat 0 casts `n` Shocks at seat 1, saying no each time.
fn shocks(g: &mut Game, n: usize) {
    for _ in 0..n {
        cast_saying(g, 0, "Shock", 1, false);
    }
}

#[test]
fn the_fantasticar_may_become_a_creature_until_end_of_turn() {
    let (mut g, car) = fantasticar(0);
    cast_saying(&mut g, 0, "Elvish Warrior", 1, true);
    cast_saying(&mut g, 1, "Shock", 0, true);
    assert!(!g.types_of(car).creature, "a creature spell; an opponent's spell");
    cast_saying(&mut g, 0, "Shock", 1, false);
    assert!(!g.types_of(car).creature, "you may");
    cast_saying(&mut g, 0, "Shock", 1, true);
    assert!(g.types_of(car).creature && g.types_of(car).artifact);
    assert_eq!((g.power(car), g.toughness(car)), (4, 4));
    assert!(g.keywords(car).has(Keywords::FLYING));
    declare(&mut g, &[(car, At::P(3))]);
    to_main2(&mut g);
    assert_eq!(g.players[3].life, 36, "it attacks without a crew");
    turn_of(&mut g, 1);
    assert!(!g.types_of(car).creature && g.types_of(car).artifact);
}

#[test]
fn the_fantasticar_becomes_four_constructs_with_the_fourth_spell() {
    let mut g = game_with(4, 8);
    g.multi_combat = true;
    shocks(&mut g, 2);
    // The third is The Fantasticar itself, which isn't there yet to see it cast.
    let car = hand(&mut g, 0, "The Fantasticar");
    cast_with(&mut g, car, yes_or_first);
    assert_eq!(g.obj(car).zone, Zone::Battlefield);
    assert!(!g.types_of(car).creature);
    cast_saying(&mut g, 0, "Elvish Warrior", 1, true); // not a noncreature spell
    assert!(tokens(&g, 0, "Construct").is_empty());
    cast_saying(&mut g, 0, "Shock", 1, true);
    assert_eq!(g.obj(car).zone, Zone::Graveyard);
    let made = tokens(&g, 0, "Construct");
    assert_eq!(made.len(), 4);
    for &c in &made {
        assert_eq!((g.power(c), g.toughness(c)), (4, 4));
        assert!(g.types_of(c).artifact && g.types_of(c).creature);
        assert!(g.keywords(c).has(Keywords::FLYING) && g.keywords(c).has(Keywords::HASTE));
        assert_eq!(g.def_of(c).colors, [false; 5]);
    }
    cast_saying(&mut g, 0, "Shock", 1, true);
    assert_eq!(tokens(&g, 0, "Construct").len(), 4, "the fifth");
    let before = life(&g);
    declare(
        &mut g,
        &[
            (made[0], At::P(1)),
            (made[1], At::P(2)),
            (made[2], At::P(3)),
            (made[3], At::P(3)),
        ],
    );
    to_main2(&mut g);
    let lost: Vec<i32> = before.iter().zip(life(&g)).map(|(a, b)| a - b).collect();
    assert_eq!(lost, vec![0, 4, 4, 8], "haste, a split attack");
}

#[test]
fn the_fantasticar_may_be_kept() {
    let (mut g, car) = fantasticar(0);
    shocks(&mut g, 4);
    assert_eq!(g.obj(car).zone, Zone::Battlefield);
    assert!(tokens(&g, 0, "Construct").is_empty());
    cast_saying(&mut g, 0, "Shock", 1, true);
    assert_eq!(g.obj(car).zone, Zone::Battlefield, "the fifth isn't the fourth");
    assert!(g.types_of(car).creature);
}

#[test]
fn the_fantasticar_counts_each_turn_anew() {
    let (mut g, car) = fantasticar(0);
    shocks(&mut g, 3);
    turn_of(&mut g, 0);
    cast_saying(&mut g, 0, "Shock", 1, true);
    assert_eq!(g.obj(car).zone, Zone::Battlefield, "the first this turn");
    shocks(&mut g, 2);
    cast_saying(&mut g, 0, "Shock", 1, true);
    assert_eq!(g.obj(car).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Construct").len(), 4);
}

/// "If you do": no Constructs unless it was sacrificed, by the player who cast the fourth spell.
#[test]
fn the_fantasticar_makes_nothing_if_it_cant_be_sacrificed() {
    for destroyed in [true, false] {
        let (mut g, car) = fantasticar(0);
        shocks(&mut g, 3);
        let fourth = hand(&mut g, 0, "Shock");
        act(&mut g, Action::Cast(fourth));
        act(&mut g, Action::Target(Target::Player(1)));
        assert_eq!(waiting(&g, car), 2);
        if destroyed {
            let d = hand(&mut g, 1, "Disenchant");
            priority_to(&mut g, 1);
            act(&mut g, Action::Cast(d));
            run(&mut g, saying(vec![obj(car)], true));
            assert_eq!(g.obj(car).zone, Zone::Graveyard);
        } else {
            steal(&mut g, car, 3);
            run(&mut g, yes_or_first);
            assert_eq!(g.obj(car).zone, Zone::Battlefield, "not yours to sacrifice");
        }
        for p in 0..4 {
            assert!(tokens(&g, p, "Construct").is_empty(), "{destroyed} {p}");
        }
    }
}

#[test]
fn a_stolen_fantasticar_works_for_its_controller() {
    let (mut g, car) = fantasticar(2);
    shocks(&mut g, 3);
    cast_saying(&mut g, 0, "Shock", 1, true);
    assert_eq!(g.obj(car).zone, Zone::Graveyard);
    assert!(g.players[2].graveyard.contains(&car), "its owner's");
    assert_eq!(tokens(&g, 0, "Construct").len(), 4);
    assert!(tokens(&g, 2, "Construct").is_empty());
}

/// CR 301.7b: what already made it a creature of another size goes on.
#[test]
fn the_fantasticar_stays_the_dinosaur_it_became() {
    let mut g = game_with(4, 8);
    g.multi_combat = true;
    put(&mut g, 0, "Displaced Dinosaurs");
    let car = hand(&mut g, 0, "The Fantasticar");
    cast_with(&mut g, car, yes_or_first);
    let is_dinosaur = |g: &Game| {
        let t = g.types_of(car);
        t.creature && t.artifact && g.has_subtype(car, "Dinosaur") && pt(g, car) == (7, 7)
    };
    assert!(is_dinosaur(&g));
    cast_saying(&mut g, 0, "Shock", 1, true);
    assert!(is_dinosaur(&g), "it became an artifact creature, which it was");
    turn_of(&mut g, 1);
    assert!(is_dinosaur(&g), "for good");
}

/// Blinked with both abilities on the stack, it's another object (CR 400.7): the old one's abilities
/// neither animate nor sacrifice it.
#[test]
fn a_blinked_fantasticar_is_left_alone() {
    let (mut g, car) = fantasticar(0);
    shocks(&mut g, 3);
    let fourth = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(fourth));
    act(&mut g, Action::Target(Target::Player(1)));
    assert_eq!(waiting(&g, car), 2);
    let was = g.obj(car).zcc;
    let land = named(&g, 0, "Plains")[0];
    let flicker = hand(&mut g, 0, "Ghostly Flicker");
    priority_to(&mut g, 0);
    act(&mut g, Action::Cast(flicker));
    run(&mut g, saying(vec![obj(car), obj(land)], true));
    assert_eq!(g.obj(car).zone, Zone::Battlefield);
    assert_ne!(g.obj(car).zcc, was, "blinked");
    assert!(!g.types_of(car).creature);
    assert!(tokens(&g, 0, "Construct").is_empty());
}

// ---- Printlifter Ooze ----
// "Whenever this creature or another creature you control is turned face up, create a 0/0 green Ooze
// creature token with trample. The token enters with X +1/+1 counters on it, where X is the number of
// other creatures you control."
// "Disguise {3}{G}"

#[test]
fn printlifter_ooze() {
    let mut g = game_with(4, 10);
    g.multi_combat = true;
    let theirs = put(&mut g, 2, "Grizzly Bears"); // not counted
    put(&mut g, 0, "Grizzly Bears");
    let o = face_down(&mut g, 0, "Printlifter Ooze");
    assert!(!g.keywords(o).has(Keywords::DEATHTOUCH));
    turn_up(&mut g, o);
    settle(&mut g);
    assert!(g.keywords(o).has(Keywords::DEATHTOUCH));
    let made = tokens(&g, 0, "Ooze");
    assert_eq!(made.len(), 1, "itself turned up");
    let first_ooze = made[0];
    // The Bears and the Printlifter Ooze.
    assert_eq!((g.obj(first_ooze).counters, pt(&g, first_ooze)), (2, (2, 2)));
    assert!(g.keywords(first_ooze).has(Keywords::TRAMPLE));
    assert_eq!(g.colors_of(first_ooze), [false, false, false, false, true]);
    // Another creature: the Bears, the Printlifter Ooze, the first token and the Lions.
    let c = scroll(&mut g, "Savannah Lions");
    turn_up(&mut g, c);
    settle(&mut g);
    let made = tokens(&g, 0, "Ooze");
    assert_eq!(made.len(), 2);
    let second = made
        .into_iter()
        .find(|&x| x != first_ooze)
        .expect("a second token");
    assert_eq!(pt(&g, second), (4, 4));
    assert_eq!(pt(&g, first_ooze), (2, 2), "counted once, as it entered");
    // A permanent that isn't a creature: nothing.
    let t = face_down(&mut g, 0, "True Identity");
    turn_up(&mut g, t);
    settle(&mut g);
    // An opponent's: nothing.
    turn_of(&mut g, 2);
    let m = face_down(&mut g, 2, "Sagu Mauler");
    turn_up(&mut g, m);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Ooze").len(), 2);
    assert!((1..4).all(|q| tokens(&g, q, "Ooze").is_empty()));
    assert_eq!(pt(&g, theirs), (2, 2));
}

/// Two tokens instead of one enter together, so neither counts the other.
#[test]
fn printlifter_oozes_made_together_dont_count_each_other() {
    let mut g = game_with(4, 10);
    g.multi_combat = true;
    put(&mut g, 0, "Parallel Lives");
    put(&mut g, 0, "Grizzly Bears");
    let o = face_down(&mut g, 0, "Printlifter Ooze");
    turn_up(&mut g, o);
    settle(&mut g);
    let made = tokens(&g, 0, "Ooze");
    assert_eq!(made.len(), 2);
    for &m in &made {
        assert_eq!((g.obj(m).counters, pt(&g, m)), (2, (2, 2)));
    }
}

/// With no other creature the 0/0 has no counters and dies.
#[test]
fn printlifter_ooze_alone_at_resolution_makes_a_token_that_dies() {
    let mut g = game_with(4, 10);
    g.multi_combat = true;
    let o = face_down(&mut g, 0, "Printlifter Ooze");
    // Sees the token enter: 1 damage to each opponent.
    put(&mut g, 0, "Impact Tremors");
    turn_up(&mut g, o);
    assert_eq!(waiting(&g, o), 1);
    assert_eq!(life(&g), vec![40; 4]);
    // Destroyed with its ability on the stack.
    respond(&mut g, 1, "Murder", o);
    assert_eq!(g.obj(o).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 39, 39, 39], "a token was created");
    assert!(tokens(&g, 0, "Ooze").is_empty(), "and died");
}

/// It enters with its counters: abilities that read the power of what enters see them (Garruk's
/// Uprising's ruling; CR 614.1c).
#[test]
fn printlifter_oozes_token_enters_at_its_full_size() {
    // (Bears beside the Printlifter Ooze, cards drawn): a 1/1, a 3/3 and a 4/4.
    for (bears, drawn) in [(0, 0), (2, 0), (3, 1)] {
        let mut g = game_with(4, 10);
        g.multi_combat = true;
        put(&mut g, 0, "Garruk's Uprising");
        for _ in 0..bears {
            put(&mut g, 0, "Grizzly Bears");
        }
        let o = face_down(&mut g, 0, "Printlifter Ooze");
        let before = hand_len(&g, 0);
        turn_up(&mut g, o);
        settle(&mut g);
        let made = tokens(&g, 0, "Ooze");
        assert_eq!(made.len(), 1);
        assert_eq!(pt(&g, made[0]), (bears + 1, bears + 1));
        assert_eq!(hand_len(&g, 0) - before, drawn, "{bears}");
    }
}

// ---- Everquill Phoenix ----
// "Mutate {3}{R}"
// "Whenever this creature mutates, create a red artifact token named Feather with "{1}, Sacrifice this
// token: Return target Phoenix card from your graveyard to the battlefield tapped.""

const BEAR: &str = "Grizzly Bears";

fn untap_lands(g: &mut Game, p: usize) {
    for l in g.permanents(p).collect::<Vec<_>>() {
        if g.types_of(l).land {
            g.objects[l.0 as usize].tapped = false;
        }
    }
}

/// Answers `Mode` for on top or underneath, the given targets in order of preference, else the first
/// legal action.
fn answers(on_top: bool, want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::W4cMutateTopOrBottom { .. })) {
            assert_eq!(l, vec![Action::Mode(0), Action::Mode(1)]);
            return Action::Mode(if on_top { 0 } else { 1 });
        }
        want.iter()
            .flat_map(|&x| [Action::Target(obj(x)), Action::Pick(x)])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// Seat 0 casts `card` for its mutate cost onto `host` and resolves everything.
fn mutate_with(g: &mut Game, card: ObjId, host: ObjId, on_top: bool, want: Vec<ObjId>) {
    untap_lands(g, 0);
    act(g, Action::CastAlternative(card));
    act(g, Action::Target(obj(host)));
    run(g, answers(on_top, want));
    g.check_invariants().unwrap();
}

fn mutate(g: &mut Game, card: ObjId, host: ObjId, on_top: bool) {
    mutate_with(g, card, host, on_top, vec![]);
}

fn cast_at(g: &mut Game, name: &str, target: ObjId) {
    untap_lands(g, 0);
    let c = hand(g, 0, name);
    cast_with(g, c, answers(true, vec![target]));
    g.check_invariants().unwrap();
}

fn merged(g: &Game, id: ObjId) -> bool {
    g.w4cmut.piles.iter().any(|p| p.host == id)
}

#[test]
fn everquill_phoenix_makes_a_feather_that_returns_it() {
    for on_top in [true, false] {
        let mut g = multi(4);
        let bear = put(&mut g, 0, BEAR);
        let phoenix = hand(&mut g, 0, "Everquill Phoenix");
        mutate(&mut g, phoenix, bear, on_top);
        assert!(g.keywords(bear).has(Keywords::FLYING));
        let feathers = tokens(&g, 0, "Feather");
        assert_eq!(feathers.len(), 1);
        assert!((1..4).all(|p| tokens(&g, p, "Feather").is_empty()));
        let feather = feathers[0];
        let d = g.def_of(feather);
        assert!(d.types.artifact && !d.types.creature && d.subtypes.is_empty());
        assert_eq!(d.colors, [false, false, false, true, false]);
        untap_lands(&mut g, 0);
        assert!(
            !g.legal_actions().contains(&Action::Activate(feather, 0)),
            "no Phoenix card in the graveyard"
        );
        // Both cards go to the graveyard; only the Phoenix card comes back, on its own.
        cast_at(&mut g, "Murder", bear);
        assert_eq!(
            [bear, phoenix].map(|c| g.obj(c).zone),
            [Zone::Graveyard, Zone::Graveyard]
        );
        untap_lands(&mut g, 0);
        act(&mut g, Action::Activate(feather, 0));
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert_eq!(object_targets(&g), vec![phoenix], "not the Bears");
        }
        run(&mut g, answers(true, vec![phoenix]));
        assert_eq!(
            [bear, phoenix].map(|c| g.obj(c).zone),
            [Zone::Graveyard, Zone::Battlefield]
        );
        assert!(g.obj(phoenix).tapped && !merged(&g, phoenix));
        assert_eq!(g.def_of(phoenix).name, "Everquill Phoenix");
        assert!(
            tokens(&g, 0, "Feather").is_empty(),
            "sacrificed, and it didn't mutate again"
        );
        g.check_invariants().unwrap();
    }
}

#[test]
fn a_second_mutation_makes_a_feather_for_each_everquill_phoenix_in_it() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, BEAR);
    for want in [1, 3] {
        let phoenix = hand(&mut g, 0, "Everquill Phoenix");
        mutate(&mut g, phoenix, bear, true);
        assert_eq!(tokens(&g, 0, "Feather").len(), want);
    }
}
