//! Cards push 4, core lane copy2: storm-like copies, copies of cards elsewhere, tokens that enter
//! blocking, granted conspire and replicate. Scripts in src/scripts/w4_c_copy2.rs; the engine piece is
//! bolt-core/src/game/w4c_copy2.rs. Helpers copied from tests/w4_c_c2.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Ability, Effect, Trigger, W4cCopy2Effect, W4cCopy2When, When, Who};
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

#[test]
fn every_core_lane_copy2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_COPY2_SCRIPTED {
        supported(name);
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
        matches!(g.decision, Some(Decision::W4cCopy2Ask(_))),
        "{:?}",
        g.decision
    );
    let l = g.legal_actions();
    assert!(!l.is_empty());
    for a in l {
        match a {
            Action::Mode(_) | Action::Pick(_) | Action::Amount(_) | Action::No => {}
            other => panic!("{other:?} isn't an answer to {:?}", g.decision),
        }
    }
}

fn asks(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::W4cCopy2Ask(_)))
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

// ----------------------------------------------------------------- storm, gravestorm, loyalty copies

#[test]
fn crackling_spellslinger_gives_storm_counting_every_seats_spells() {
    let mut g = game_with(4, 10);
    g.spells_cast = Default::default();
    for q in 1..4 {
        g.spells_cast[q] = 1;
    }
    let s = hand(&mut g, 0, "Crackling Spellslinger");
    cast_with(&mut g, s, first);
    bolt(&mut g, P1);
    run(&mut g, pick(vec![P2])); // four copies: three seats' spells and the Spellslinger
    assert_eq!(life(&g), [40, 37, 28, 40]);
    // Only the next one.
    bolt(&mut g, P3);
    run(&mut g, never);
    assert_eq!(life(&g), [40, 37, 28, 37]);
}

#[test]
fn crackling_spellslinger_needs_to_be_cast() {
    let mut g = game_with(2, 10);
    let s = put(&mut g, 0, "Crackling Spellslinger");
    let c = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, c, pick(vec![on(s)]));
    bolt(&mut g, P1);
    run(&mut g, never);
    assert_eq!(life(&g)[1], 37);
}

#[test]
fn a_countered_spell_with_granted_storm_is_still_copied() {
    let mut g = game_with(2, 10);
    let s = hand(&mut g, 0, "Crackling Spellslinger");
    cast_with(&mut g, s, first);
    let no = hand(&mut g, 1, "Counterspell");
    let b = bolt(&mut g, P1);
    priority_of(&mut g, 1);
    act(&mut g, Action::Cast(no));
    act(&mut g, Action::Target(on(b)));
    run(&mut g, pick(vec![P1]));
    assert_eq!(obj(&g, b).zone, Zone::Graveyard);
    // One copy: the Counterspell was cast after it.
    assert_eq!(life(&g)[1], 37);
}

#[test]
fn granted_storm_is_for_this_turn_and_two_are_two() {
    let mut g = game_with(2, 15);
    let s = hand(&mut g, 0, "Crackling Spellslinger");
    cast_with(&mut g, s, first);
    turn_of(&mut g, 5, 0);
    bolt(&mut g, P1);
    run(&mut g, never);
    assert_eq!(life(&g)[1], 37);
    turn_of(&mut g, 7, 0);
    for _ in 0..2 {
        let s = hand(&mut g, 0, "Crackling Spellslinger");
        cast_with(&mut g, s, first);
    }
    let was = life(&g)[1];
    bolt(&mut g, P1);
    run(&mut g, pick(vec![P1]));
    assert_eq!(life(&g)[1], was - 15); // two storms, two copies each
}

#[test]
fn follow_the_bodies_counts_every_permanent_that_went_to_a_graveyard() {
    let mut g = game_with(4, 10);
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 2, "Fire Elemental");
    let c = hand(&mut g, 0, "Goblin Instigator");
    cast_with(&mut g, c, first);
    let d = hand(&mut g, 0, "Day of Judgment");
    cast_with(&mut g, d, first); // 4: a token too
    let w = put(&mut g, 0, "Evolving Wilds");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g); // 5: a land
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, c, pick(vec![on(b)])); // exiled: not one
    let f = hand(&mut g, 0, "Follow the Bodies");
    cast_with(&mut g, f, first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 6);
    // Nothing yet in a later turn.
    turn_of(&mut g, 7, 0);
    let f = hand(&mut g, 0, "Follow the Bodies");
    cast_with(&mut g, f, first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 7);
}

#[test]
fn jayas_phoenix_copies_the_next_loyalty_ability() {
    let mut g = game_with(2, 5);
    let x = put(&mut g, 0, "Jaya's Phoenix");
    let ajani = walker(&mut g, 0, "Ajani, Caller of the Pride", 3);
    let jace = walker(&mut g, 0, "Jace Beleren", 3);
    let a = put(&mut g, 1, "Fire Elemental");
    let b = put(&mut g, 1, "Fire Elemental");
    attack(&mut g, &[x], 1);
    to_step(&mut g, Step::Main2);
    assert_eq!(life(&g)[1], 37);
    // −3 with the last of its loyalty: it's gone as the copy is made.
    act(&mut g, Action::Loyalty(ajani, 1));
    act(&mut g, Action::Target(on(a)));
    run(&mut g, pick(vec![on(b)]));
    assert_eq!(obj(&g, ajani).zone, Zone::Graveyard);
    for id in [a, b] {
        assert!(g.keywords(id).has(Keywords::DOUBLE_STRIKE));
    }
    // Only the next one, and the copy wasn't activated.
    let n = g.players[0].hand.len();
    act(&mut g, Action::Loyalty(jace, 1));
    act(&mut g, Action::Target(P0));
    run(&mut g, never);
    assert_eq!(g.players[0].hand.len(), n + 1);
}

#[test]
fn a_double_striking_phoenix_copies_twice_and_the_copies_arent_copied() {
    let mut g = game_with(2, 5);
    let x = put(&mut g, 0, "Jaya's Phoenix");
    g.objects[x.0 as usize].keyword_counters = Keywords::DOUBLE_STRIKE;
    let jace = walker(&mut g, 0, "Jace Beleren", 3);
    attack(&mut g, &[x], 1);
    to_step(&mut g, Step::Main2);
    assert_eq!(life(&g)[1], 34);
    let n = g.players[0].hand.len();
    act(&mut g, Action::Loyalty(jace, 1));
    act(&mut g, Action::Target(P0));
    run(&mut g, pick(vec![P0]));
    assert_eq!(g.players[0].hand.len(), n + 3);
}

#[test]
fn jayas_phoenix_sees_damage_to_a_planeswalker_but_not_to_a_creature() {
    for blocked in [false, true] {
        let mut g = multi(4);
        let x = put(&mut g, 0, "Jaya's Phoenix");
        let theirs = walker(&mut g, 2, "Jace Beleren", 5);
        let jace = walker(&mut g, 0, "Jace Beleren", 3);
        let wall = put(&mut g, 2, "Ornithopter");
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        act(&mut g, Action::AttackPlaneswalker(x, theirs));
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(2));
        if blocked {
            act(
                &mut g,
                Action::Block {
                    blocker: wall,
                    attacker: x,
                },
            );
        }
        to_step(&mut g, Step::Main2);
        assert_eq!(obj(&g, theirs).loyalty, if blocked { 5 } else { 2 });
        let n = g.players[0].hand.len();
        act(&mut g, Action::Loyalty(jace, 1));
        act(&mut g, Action::Target(P0));
        run(&mut g, pick(vec![P0]));
        assert_eq!(g.players[0].hand.len(), n + if blocked { 1 } else { 2 });
    }
}

#[test]
fn jayas_phoenix_returns_with_a_planeswalker_spell() {
    let mut g = game_with(4, 10);
    let x = graveyard(&mut g, 0, "Jaya's Phoenix");
    let theirs = graveyard(&mut g, 1, "Jaya's Phoenix");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, never);
    let w = hand(&mut g, 0, "Jace Beleren");
    cast_with(&mut g, w, no_or_first);
    assert_eq!(obj(&g, x).zone, Zone::Graveyard);
    let w = hand(&mut g, 0, "Garruk Wildspeaker");
    cast_with(&mut g, w, yes_or_first);
    assert_eq!(obj(&g, x).zone, Zone::Battlefield);
    assert_eq!(obj(&g, theirs).zone, Zone::Graveyard);
}

// ----------------------------------------------------------------------- copies of cards elsewhere

#[test]
fn nascent_metamorph_becomes_the_first_creature_card_of_the_targets_library() {
    let mut g = multi(4);
    let m = put(&mut g, 0, "Nascent Metamorph");
    let e = g.add_card(3, cid("Fire Elemental"), Zone::Library);
    let r = g.add_card(3, cid("Sol Ring"), Zone::Library);
    let libraries = |g: &Game| (0..4).map(|q| g.players[q].library.clone()).collect::<Vec<_>>();
    let before = libraries(&g);
    attack(&mut g, &[m], 1);
    assert!(object_targets(&g).is_empty());
    act(&mut g, Action::Target(P3)); // not the player it attacks
    let seen = |g: &Game| g.items.is_empty() && matches!(g.pending, Pending::Priority(_));
    advance(&mut g, seen);
    assert_eq!((name(&g, m), size(&g, m)), ("Fire Elemental", (5, 4)));
    let after = libraries(&g);
    assert_eq!(before[..3], after[..3]);
    assert_eq!(before[3].len(), after[3].len());
    let mut bottom = after[3][..2].to_vec();
    bottom.sort_by_key(|x| x.0);
    assert_eq!(bottom, [e, r]);
    to_step(&mut g, Step::Main2);
    assert_eq!(life(&g), [40, 35, 40, 40]);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(name(&g, m), "Nascent Metamorph");
}

#[test]
fn nascent_metamorph_finds_no_creature_card() {
    let mut g = game2();
    let m = put(&mut g, 0, "Nascent Metamorph");
    let n = g.players[1].library.len();
    attack(&mut g, &[m], 1);
    to_step(&mut g, Step::Main2);
    assert_eq!((name(&g, m), life(&g)[1]), ("Nascent Metamorph", 39));
    assert_eq!(g.players[1].library.len(), n);
}

#[test]
fn nascent_metamorph_blocks_too() {
    let mut g = game2();
    let m = put(&mut g, 1, "Nascent Metamorph");
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.add_card(0, cid("Shivan Dragon"), Zone::Library);
    attack(&mut g, &[bear], 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(
        &mut g,
        Action::Block {
            blocker: m,
            attacker: bear,
        },
    );
    act(&mut g, Action::FinishBlocks);
    to_step(&mut g, Step::Main2);
    assert_eq!(
        (name(&g, m), obj(&g, m).zone),
        ("Shivan Dragon", Zone::Battlefield)
    );
    assert_eq!(obj(&g, bear).zone, Zone::Graveyard);
}

#[test]
fn spirit_of_resilience_becomes_a_card_that_left_your_graveyard() {
    let mut g = game_n(4);
    let s = put(&mut g, 0, "Spirit of Resilience");
    let e = graveyard(&mut g, 0, "Fire Elemental");
    let r = graveyard(&mut g, 0, "Sol Ring");
    let b = graveyard(&mut g, 0, "Lightning Bolt");
    graveyard(&mut g, 2, "Shivan Dragon");
    // Another player's graveyard: nothing.
    let c = put(&mut g, 0, "Tormod's Crypt");
    act(&mut g, Action::Activate(c, 0));
    act(&mut g, Action::Target(P2));
    run(&mut g, never);
    assert_eq!(size(&g, s), (2, 2));
    // Its own: once for all of them, the Crypts too.
    let c2 = put(&mut g, 0, "Tormod's Crypt");
    act(&mut g, Action::Activate(c2, 0));
    act(&mut g, Action::Target(P0));
    let mut times = 0;
    let become_it = |g: &Game| {
        times += 1;
        let mut offered = picks(g);
        offered.sort_by_key(|x| x.0);
        assert_eq!(offered, [e, r, c, c2]);
        assert!(!offered.contains(&b) && g.legal_actions().contains(&Action::No));
        Action::Pick(e)
    };
    run(&mut g, with(become_it, first));
    assert_eq!(times, 1);
    assert_eq!((name(&g, s), size(&g, s)), ("Fire Elemental", (6, 5)));
    advance(&mut g, |g| g.turn == 4);
    assert_eq!((name(&g, s), size(&g, s)), ("Spirit of Resilience", (3, 3)));
}

#[test]
fn spirit_of_resilience_may_stay_as_it_is() {
    let mut g = game_with(2, 10);
    let s = put(&mut g, 0, "Spirit of Resilience");
    // Neither an artifact nor a creature card: only the counter.
    let b = graveyard(&mut g, 0, "Lightning Bolt");
    let r = hand(&mut g, 0, "Regrowth");
    cast_with(&mut g, r, pick(vec![on(b)]));
    assert_eq!((obj(&g, b).zone, size(&g, s)), (Zone::Hand, (3, 3)));
    // The card is a permanent by now; it's still what it was in the graveyard.
    let e = graveyard(&mut g, 0, "Fire Elemental");
    let z = hand(&mut g, 0, "Zombify");
    cast_with(&mut g, z, with(|_| Action::No, pick(vec![on(e)])));
    assert_eq!((name(&g, s), size(&g, s)), ("Spirit of Resilience", (4, 4)));
    let c = graveyard(&mut g, 0, "Grizzly Bears");
    let z = hand(&mut g, 0, "Zombify");
    cast_with(&mut g, z, with(|_| Action::Pick(c), pick(vec![on(c)])));
    assert_eq!((name(&g, s), size(&g, s)), ("Grizzly Bears", (5, 5)));
}

#[test]
fn spirit_of_resilience_sees_a_spell_and_its_cost_leave_one_after_the_other() {
    let mut g = game_with(4, 10);
    let s = put(&mut g, 0, "Spirit of Resilience");
    // CR 601.2a: the spell goes onto the stack; CR 601.2h: later the escape cost is paid.
    let uro = graveyard(&mut g, 0, "Uro, Titan of Nature's Wrath");
    for _ in 0..5 {
        graveyard(&mut g, 0, "Forest");
    }
    act(&mut g, Action::CastAlternative(uro));
    let mut times = 0;
    let stay = |g: &Game| {
        times += 1;
        assert_eq!(picks(g), [uro]);
        Action::No
    };
    run(&mut g, with(stay, first));
    assert_eq!((times, size(&g, s)), (1, (4, 4)));
    assert_eq!(obj(&g, uro).zone, Zone::Battlefield);
    // Underworld Breach: the same.
    put(&mut g, 0, "Underworld Breach");
    let b = graveyard(&mut g, 0, "Lightning Bolt");
    let e = graveyard(&mut g, 0, "Fire Elemental");
    for _ in 0..2 {
        graveyard(&mut g, 0, "Forest");
    }
    act(&mut g, Action::CastFromGraveyard(b));
    let mut times = 0;
    let stay = |g: &Game| {
        times += 1;
        assert_eq!(picks(g), [e]);
        Action::No
    };
    run(&mut g, with(stay, pick(vec![P2])));
    assert_eq!((times, size(&g, s)), (1, (6, 6)));
    // Delve for a spell from the hand: only the cost.
    for _ in 0..3 {
        graveyard(&mut g, 0, "Forest");
    }
    let c = hand(&mut g, 0, "Treasure Cruise");
    act(&mut g, Action::Cast(c));
    // Every card it can: at most the seven generic mana.
    let most = |g: &Game| match g.legal_actions().last() {
        Some(&Action::Amount(n)) => Action::Amount(n),
        _ => first(g),
    };
    let before = size(&g, s).0;
    run(&mut g, with(|_| Action::No, most));
    assert_eq!(size(&g, s).0, before + 1);
}

// ----------------------------------------------------------- "Exile this spell" on a copied spell

/// Answers with `f` and passes until only `n` objects are left on the stack.
fn down_to(g: &mut Game, n: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.items.len() > n || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

#[test]
fn a_copy_that_exiles_itself_leaves_the_original_on_the_stack() {
    for counter in [false, true] {
        let mut g = game_with(4, 10);
        let (a, b) = (
            graveyard(&mut g, 0, "Lightning Bolt"),
            graveyard(&mut g, 0, "Giant Growth"),
        );
        let flood = hand(&mut g, 0, "Flood of Recollection");
        let twin = hand(&mut g, 0, "Twincast");
        act(&mut g, Action::Cast(flood));
        down_to(&mut g, 1, pick(vec![on(a)]));
        act(&mut g, Action::Cast(twin));
        down_to(&mut g, 2, pick(vec![on(flood)]));
        // Twincast resolves, then the copy.
        down_to(&mut g, 1, yes_pick(vec![on(b)]));
        assert_eq!((obj(&g, b).zone, obj(&g, a).zone), (Zone::Hand, Zone::Graveyard));
        assert_eq!(g.items[0].source, flood);
        assert_eq!(obj(&g, flood).zone, Zone::Stack);
        if counter {
            // Countered, the original goes to the graveyard: it never exiled itself.
            let c = hand(&mut g, 0, "Counterspell");
            cast_with(&mut g, c, pick(vec![on(flood)]));
            assert_eq!(obj(&g, flood).zone, Zone::Graveyard);
            assert_eq!(obj(&g, a).zone, Zone::Graveyard);
        } else {
            settle(&mut g);
            assert_eq!(obj(&g, flood).zone, Zone::Exile);
            assert_eq!(obj(&g, a).zone, Zone::Hand);
        }
    }
}

/// `Mode` for this nonbasic land type.
fn land_type(name: &str) -> Action {
    let types = bolt_core::game::w4c_copy2::NONBASIC_LAND_TYPE_CHOICES;
    Action::Mode(types.iter().position(|t| *t == name).unwrap() as u8)
}

#[test]
fn march_from_velis_vel_turns_a_type_of_land_into_creatures() {
    let mut g = game_n(4);
    let e = put(&mut g, 0, "Fire Elemental");
    let gates = [
        put(&mut g, 0, "Azorius Guildgate"),
        put(&mut g, 0, "Dimir Guildgate"),
    ];
    g.objects[gates[0].0 as usize].tapped = true;
    let theirs = put(&mut g, 1, "Azorius Guildgate");
    let evendo = put(&mut g, 0, "Evendo, Waking Haven");
    let m = hand(&mut g, 0, "March from Velis Vel");
    cast_with(&mut g, m, with(|_| land_type("Gate"), pick(vec![on(e)])));
    for x in gates {
        assert_eq!((name(&g, x), size(&g, x)), ("Fire Elemental", (5, 4)));
        assert!(g.keywords(x).has(Keywords::HASTE));
    }
    assert!(obj(&g, gates[0]).tapped);
    assert_eq!(name(&g, theirs), "Azorius Guildgate");
    assert_eq!(name(&g, evendo), "Evendo, Waking Haven");
    // Again from the graveyard: a Planet.
    act(&mut g, Action::CastFlashback(m));
    run(&mut g, with(|_| land_type("Planet"), pick(vec![on(e)])));
    assert_eq!(
        (name(&g, evendo), obj(&g, m).zone),
        ("Fire Elemental", Zone::Exile)
    );
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(name(&g, gates[0]), "Azorius Guildgate");
    assert_eq!(name(&g, evendo), "Evendo, Waking Haven");
    assert!(!g.types_of(gates[1]).creature);
}

#[test]
fn march_from_velis_vel_asks_nothing_without_its_target() {
    let mut g = game_n(2);
    let b = put(&mut g, 0, "Grizzly Bears");
    let gate = put(&mut g, 0, "Azorius Guildgate");
    let m = hand(&mut g, 0, "March from Velis Vel");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(on(b)));
    bolt(&mut g, on(b));
    run(&mut g, never);
    assert_eq!(name(&g, gate), "Azorius Guildgate");
}

/// Answers The Master's exile with `exile` and what it enters as with `copy`.
fn master(exile: Action, copy: Action) -> impl FnMut(&Game) -> Action {
    with(
        move |_| exile,
        move |g: &Game| {
            if matches!(g.decision, Some(Decision::EnterAsCopy { .. })) {
                copy
            } else {
                first(g)
            }
        },
    )
}

#[test]
fn the_master_enters_as_the_creature_it_took() {
    let mut g = game_n(4);
    let e = put(&mut g, 0, "Fire Elemental");
    put(&mut g, 1, "Shivan Dragon");
    let m = hand(&mut g, 0, "The Master, Formed Anew");
    cast_with(&mut g, m, master(Action::Pick(e), Action::Pick(e)));
    assert_eq!(obj(&g, e).zone, Zone::Exile);
    assert_eq!((name(&g, m), size(&g, m)), ("Fire Elemental", (5, 4)));
    // Another one takes nothing and becomes what the first took.
    let m2 = hand(&mut g, 0, "The Master, Formed Anew");
    cast_with(&mut g, m2, master(Action::No, Action::Pick(e)));
    assert_eq!(name(&g, m2), "Fire Elemental");
    // Or it stays The Master, a 0/1.
    let m3 = hand(&mut g, 0, "The Master, Formed Anew");
    cast_with(&mut g, m3, master(Action::No, Action::No));
    assert_eq!((name(&g, m3), size(&g, m3)), ("The Master, Formed Anew", (0, 1)));
}

#[test]
fn the_master_needs_a_card_with_a_counter_still_in_exile() {
    let mut g = game_n(2);
    exiled(&mut g, 0, "Fire Elemental"); // no takeover counter
    let c = hand(&mut g, 0, "Goblin Instigator");
    cast_with(&mut g, c, first);
    let token = tokens(&g, 0, "Goblin")[0];
    let m = hand(&mut g, 0, "The Master, Formed Anew");
    cast_with(&mut g, m, with(|_| Action::Pick(token), never)); // a token leaves no card
    assert_eq!(name(&g, m), "The Master, Formed Anew");
    // Put onto the battlefield without being cast, it's asked too.
    let m2 = hand(&mut g, 0, "The Master, Formed Anew");
    let copy = Action::Pick(c);
    cast_with(&mut g, m2, master(copy, copy));
    assert_eq!(name(&g, m2), "Goblin Instigator");
    settle(&mut g);
    let m3 = graveyard(&mut g, 0, "The Master, Formed Anew");
    let z = hand(&mut g, 0, "Zombify");
    cast_with(&mut g, z, |g| {
        let l = g.legal_actions();
        let want = [Action::Target(on(m3)), copy];
        want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert_eq!(name(&g, m3), "Goblin Instigator");
}

// -------------------------------------------------------------------------- tokens that enter blocking

#[test]
fn mirror_match_blocks_what_attacks_you_and_your_planeswalkers() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let e = put(&mut g, 0, "Fire Elemental");
    let d = put(&mut g, 0, "Shivan Dragon");
    let jace = walker(&mut g, 2, "Jace Beleren", 3);
    let m = hand(&mut g, 2, "Mirror Match");
    let can = |g: &Game| g.legal_actions().contains(&Action::Cast(m));
    priority_of(&mut g, 2);
    assert!(!can(&g));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(bear, 1));
    act(&mut g, Action::AttackPlayer(e, 2));
    act(&mut g, Action::AttackPlaneswalker(d, jace));
    act(&mut g, Action::FinishAttacks);
    priority_of(&mut g, 2);
    assert!(g.step == Step::DeclareAttackers && !can(&g));
    advance(&mut g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(2)
    });
    assert!(can(&g));
    act(&mut g, Action::Cast(m));
    advance(&mut g, |g| g.items.is_empty());
    let (te, td) = (tokens(&g, 2, "Fire Elemental"), tokens(&g, 2, "Shivan Dragon"));
    assert_eq!(
        (te.len(), td.len(), tokens(&g, 2, "Grizzly Bears").len()),
        (1, 1, 0)
    );
    assert_eq!(g.combat.as_ref().unwrap().blocks, [(te[0], e), (td[0], d)]);
    to_step(&mut g, Step::Main2);
    assert_eq!(life(&g), [40, 38, 40, 40]);
    assert_eq!(obj(&g, jace).loyalty, 3);
    assert_eq!(obj(&g, e).zone, Zone::Graveyard);
}

#[test]
fn mirror_match_with_a_doubler_and_a_blocked_attacker() {
    let mut g = game2();
    let attacker = put(&mut g, 0, "Ornithopter");
    let bear = put(&mut g, 1, "Baleful Strix");
    put(&mut g, 1, "Anointed Procession");
    let m = hand(&mut g, 1, "Mirror Match");
    attack(&mut g, &[attacker], 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(
        &mut g,
        Action::Block {
            blocker: bear,
            attacker,
        },
    );
    act(&mut g, Action::FinishBlocks);
    priority_of(&mut g, 1);
    act(&mut g, Action::Cast(m));
    advance(&mut g, |g| g.items.is_empty());
    let t = tokens(&g, 1, "Ornithopter");
    assert_eq!(t.len(), 2);
    let c = g.combat.as_ref().unwrap();
    assert_eq!(c.blocks, [(bear, attacker), (t[0], attacker), (t[1], attacker)]);
    to_step(&mut g, Step::Main2);
    assert!(tokens(&g, 1, "Ornithopter").is_empty());
    assert_eq!(obj(&g, bear).zone, Zone::Battlefield);
}

#[test]
fn mirror_match_makes_an_unblocked_attacker_become_blocked() {
    // CR 509.3c: "becomes blocked" triggers if it wasn't blocked before, once for all the tokens.
    for blocked in [false, true] {
        let mut g = game2();
        let myr = put(&mut g, 0, "Ichorclaw Myr");
        let wall = put(&mut g, 1, "Ornithopter");
        put(&mut g, 1, "Anointed Procession");
        let m = hand(&mut g, 1, "Mirror Match");
        attack(&mut g, &[myr], 1);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        if blocked {
            act(
                &mut g,
                Action::Block {
                    blocker: wall,
                    attacker: myr,
                },
            );
        }
        act(&mut g, Action::FinishBlocks);
        advance(&mut g, |g| g.items.is_empty() && g.triggered.is_empty());
        assert_eq!(size(&g, myr), if blocked { (3, 3) } else { (1, 1) });
        priority_of(&mut g, 1);
        assert!(g.step == Step::DeclareBlockers);
        act(&mut g, Action::Cast(m));
        advance(&mut g, |g| g.items.is_empty() && g.triggered.is_empty());
        assert_eq!(tokens(&g, 1, "Ichorclaw Myr").len(), 2);
        assert_eq!(size(&g, myr), (3, 3), "blocked before: {blocked}");
    }
}

// ----------------------------------------------------------------------------------- granted replicate

/// `Amount(n)` to the replicate question.
fn times(n: u8) -> impl FnMut(&Game) -> Action {
    with(move |_| Action::Amount(n), first)
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && obj(g, x).tapped)
        .count()
}

#[test]
fn hugh_gives_artifact_spells_replicate() {
    let mut g = game_with(4, 10);
    put(&mut g, 0, "Hugh, First of Many");
    let r = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Cast(r));
    known(&g);
    // 50 lands, 10 of them Islands: {1} and {2}{U} up to ten times.
    assert_eq!(g.legal_actions().len(), 11);
    run(&mut g, times(2));
    assert_eq!(
        (tokens(&g, 0, "Sol Ring").len(), named(&g, 0, "Sol Ring").len()),
        (2, 3)
    );
    assert_eq!(tapped_lands(&g, 0), 7);
    // Not paid: no copy. Not an artifact: no question.
    let o = hand(&mut g, 0, "Ornithopter");
    cast_with(&mut g, o, times(0));
    assert_eq!(named(&g, 0, "Ornithopter").len(), 1);
    bolt(&mut g, P1);
    run(&mut g, never);
    // Nor for another player's artifacts.
    turn_of(&mut g, 4, 1);
    let r = hand(&mut g, 1, "Sol Ring");
    cast_with(&mut g, r, never);
    assert_eq!(named(&g, 1, "Sol Ring").len(), 1);
}

#[test]
fn a_replicate_that_cant_be_paid_isnt_offered() {
    for (islands, most) in [(3, None), (4, Some(1)), (6, Some(1)), (7, Some(2))] {
        let mut g = game_with(2, 0);
        put(&mut g, 0, "Hugh, First of Many");
        for _ in 0..islands {
            put(&mut g, 0, "Island");
        }
        let r = hand(&mut g, 0, "Sol Ring");
        act(&mut g, Action::Cast(r));
        assert_eq!(asks(&g), most.is_some());
        if let Some(n) = most {
            assert_eq!(g.legal_actions().last(), Some(&Action::Amount(n)));
            run(&mut g, times(n));
        } else {
            settle(&mut g);
        }
        assert_eq!(named(&g, 0, "Sol Ring").len(), 1 + most.unwrap_or(0) as usize);
    }
}

#[test]
fn replicated_spells_keep_their_x_and_kicks() {
    let mut g = game_with(2, 10);
    put(&mut g, 0, "Hugh, First of Many");
    let b = hand(&mut g, 0, "Walking Ballista");
    act(&mut g, Action::CastX(b, 2));
    run(&mut g, times(1));
    let all = named(&g, 0, "Walking Ballista");
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|&x| obj(&g, x).counters == 2));
    let c = hand(&mut g, 0, "Everflowing Chalice");
    act(&mut g, Action::CastX(c, 2));
    run(&mut g, times(1));
    let all = named(&g, 0, "Everflowing Chalice");
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|&x| obj(&g, x).kind_counters == 2));
}

// ------------------------------------------------ conspire, and copies on a new token (test cards)

/// The CMD pool with four cards of this test's own at its end: what Wort and Frontline Heroism do
/// without their tokens, a second kind of Hugh, and an instant that can't target a token.
fn own_cards() -> (Arc<Vec<CardDef>>, usize) {
    let mut defs = set("CMD").unwrap().defs.as_ref().clone();
    let at = defs.len();
    let goblin = |d: &CardDef| d.name == "Goblin" && d.types.creature && (d.power, d.toughness) == (1, 1);
    let goblin = defs.iter().position(goblin).expect("a 1/1 Goblin token");
    let mut raid = CardDef::creature("Test Raidmother", "{4}{R}{G}", 3, 3, Keywords::NONE);
    raid.gr_pc.w4c_copy2.grants_conspire = true;
    let mut heroism = CardDef::creature("Test Heroism", "{2}{R}", 1, 9, Keywords::NONE);
    heroism.types.creature = false;
    heroism.types.enchantment = true;
    let token = Effect::CreateToken {
        who: Who::You,
        def: goblin,
        n: 1,
    };
    let copy = Effect::LaneW4cCopy2(W4cCopy2Effect::CopyThatSpellOntoCreated);
    heroism.triggers.push(Trigger {
        when: When::W4cCopy2(W4cCopy2When::CastTargetingOneOfYours),
        ability: Ability::new(vec![], vec![token, copy]),
    });
    static BLUE: ManaCost = ManaCost {
        generic: 0,
        colored: [0, 1, 0, 0, 0],
        hybrid: [0; 10],
        x: 0,
        twobrid: [0; 5],
        colorless: 0,
    };
    let mut many = CardDef::creature("Test Many", "{U}", 1, 1, Keywords::NONE);
    many.gr_pc.w4c_copy2.grants_replicate = Some(&BLUE);
    let growth = cid("Giant Growth");
    let mut picky = defs[growth].clone();
    picky.name = "Test Growth".to_string();
    if let Some(a) = picky.spell.as_mut() {
        a.targets[0].nontoken = true;
    }
    defs.extend([raid, heroism, many, picky]);
    (Arc::new(defs), at)
}

fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Picks these creatures, in order, for conspire.
fn conspire(with_these: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    let mut left = with_these.into_iter();
    move |g: &Game| match left.next() {
        Some(x) => {
            assert!(picks(g).contains(&x), "{x:?} in {:?}", picks(g));
            Action::Pick(x)
        }
        None => Action::No,
    }
}

#[test]
fn granted_conspire_taps_two_creatures_and_copies_the_spell() {
    let (defs, at) = own_cards();
    let mut g = game_from(defs, 4, 5);
    put_def(&mut g, 0, at);
    let a = put(&mut g, 0, "Fire Elemental");
    let b = put(&mut g, 0, "Shivan Dragon");
    let green = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(c));
    known(&g);
    assert!(!picks(&g).contains(&green)); // no color in common
    act(&mut g, Action::Pick(a));
    known(&g);
    assert!(!picks(&g).contains(&a) && !g.legal_actions().contains(&Action::No));
    act(&mut g, Action::Pick(b));
    act(&mut g, Action::Target(P1));
    assert!(obj(&g, a).tapped && obj(&g, b).tapped && !obj(&g, green).tapped);
    run(&mut g, pick(vec![P2]));
    assert_eq!(life(&g), [40, 37, 37, 40]);
    // Not paid: nothing tapped, no copy.
    g.objects[a.0 as usize].tapped = false;
    let c = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::No);
    act(&mut g, Action::Target(P1));
    run(&mut g, never);
    assert_eq!(life(&g), [40, 34, 37, 40]);
    assert!(!obj(&g, a).tapped);
    // A blue spell, and another player's red one, don't have it.
    let o = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(o));
    assert!(!asks(&g));
    settle(&mut g);
    put(&mut g, 1, "Fire Elemental");
    put(&mut g, 1, "Fire Elemental");
    let c = hand(&mut g, 1, "Lightning Bolt");
    priority_of(&mut g, 1);
    act(&mut g, Action::Cast(c));
    assert!(!asks(&g) && matches!(g.pending, Pending::ChooseTarget(1)));
}

#[test]
fn granted_conspire_with_every_way_of_casting() {
    let (defs, at) = own_cards();
    let mut g = game_from(defs, 2, 15);
    put_def(&mut g, 0, at);
    let a = put(&mut g, 0, "Fire Elemental");
    let b = put(&mut g, 0, "Fire Elemental");
    let spell = |g: &mut Game, act_: fn(ObjId) -> Action, c: ObjId, damage: i32| {
        let was = life(g)[1];
        act(g, act_(c));
        run(g, with(conspire(vec![a, b]), pick(vec![P1])));
        assert!(obj(g, a).tapped && obj(g, b).tapped, "{}", name(g, c));
        assert_eq!(life(g)[1], was - damage, "{}", name(g, c));
        for x in [a, b] {
            g.objects[x.0 as usize].tapped = false;
        }
    };
    // Kicked, with X, modal, and from the graveyard: the copy is the same.
    let c = hand(&mut g, 0, "Burst Lightning");
    spell(&mut g, Action::CastKicked, c, 8);
    let c = hand(&mut g, 0, "Choco-Comet");
    spell(&mut g, |c| Action::CastX(c, 3), c, 6);
    let c = hand(&mut g, 0, "Boros Charm");
    spell(&mut g, |c| Action::CastModal(c, 0), c, 8);
    let n = g.players[0].library.len();
    let c = graveyard(&mut g, 0, "Faithless Looting");
    spell(&mut g, Action::CastFlashback, c, 0);
    assert_eq!(g.players[0].library.len(), n - 4);
    assert_eq!(obj(&g, c).zone, Zone::Exile);
}

#[test]
fn conspire_leaves_enough_mana_for_the_spell() {
    let (defs, at) = own_cards();
    let mut g = game_from(defs, 2, 0);
    let raid = put_def(&mut g, 0, at);
    let elves = [put(&mut g, 0, "Llanowar Elves"), put(&mut g, 0, "Llanowar Elves")];
    put(&mut g, 0, "Forest");
    let b = graveyard(&mut g, 0, "Lightning Bolt");
    let b2 = graveyard(&mut g, 0, "Lightning Bolt");
    let r = hand(&mut g, 0, "Regrowth"); // {1}{G}
    act(&mut g, Action::Cast(r));
    act(&mut g, Action::Pick(elves[0]));
    assert_eq!(picks(&g), [raid]); // the other Elves have to make mana
    act(&mut g, Action::Pick(raid));
    act(&mut g, Action::Target(on(b)));
    run(&mut g, pick(vec![on(b2)]));
    assert_eq!((obj(&g, b).zone, obj(&g, b2).zone), (Zone::Hand, Zone::Hand));
    assert!(obj(&g, raid).tapped);
}

#[test]
fn each_conspire_and_replicate_is_its_own() {
    let (defs, at) = own_cards();
    let mut g = game_from(defs, 2, 5);
    let raids = [put_def(&mut g, 0, at), put_def(&mut g, 0, at)];
    let a = put(&mut g, 0, "Fire Elemental");
    let b = put(&mut g, 0, "Fire Elemental");
    let c = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(c));
    let four = vec![a, b, raids[0], raids[1]];
    run(&mut g, with(conspire(four), pick(vec![P1])));
    assert_eq!(life(&g)[1], 31); // two copies
    put_def(&mut g, 0, at + 2);
    put_def(&mut g, 0, at + 2);
    let r = hand(&mut g, 0, "Sol Ring");
    let mut n = 0;
    act(&mut g, Action::Cast(r));
    let counts = |_: &Game| {
        n += 1;
        Action::Amount(n)
    };
    run(&mut g, with(counts, first));
    assert_eq!(n, 2);
    assert_eq!(tokens(&g, 0, "Sol Ring").len(), 3); // one, then two more
}

#[test]
fn a_copy_that_targets_the_new_token() {
    let (defs, at) = own_cards();
    let mut g = game_from(defs, 4, 10);
    put_def(&mut g, 0, at + 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Giant Growth");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(on(bear)));
    run(&mut g, never);
    let t = tokens(&g, 0, "Goblin");
    assert_eq!((t.len(), size(&g, t[0]), size(&g, bear)), (1, (4, 4), (5, 5)));
    // An Aura: the copy becomes an Aura token on the new creature token.
    let c = hand(&mut g, 0, "Rancor");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(on(bear)));
    run(&mut g, never);
    let (t, aura) = (tokens(&g, 0, "Goblin"), tokens(&g, 0, "Rancor"));
    assert_eq!((t.len(), aura.len()), (2, 1));
    assert_eq!(obj(&g, aura[0]).attached_to.map(|a| a.0), Some(t[1]));
    assert_eq!((size(&g, t[1]), size(&g, bear)), ((3, 1), (7, 5)));
    // Not a creature you control, a player, or two creatures: no trigger.
    let c = hand(&mut g, 0, "Giant Growth");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(on(theirs)));
    run(&mut g, never);
    bolt(&mut g, P1);
    run(&mut g, never);
    let c = hand(&mut g, 0, "Ram Through");
    cast_with(&mut g, c, pick(vec![on(bear), on(theirs)]));
    assert_eq!(tokens(&g, 0, "Goblin").len(), 2);
    // The token isn't a legal target: it's created, and there's no copy (CR 707.10e).
    let c = g.add_card(0, at + 3, Zone::Hand);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(on(bear)));
    run(&mut g, never);
    let t = tokens(&g, 0, "Goblin");
    assert_eq!((t.len(), size(&g, t[2]), size(&g, bear)), (3, (1, 1), (10, 8)));
}

#[test]
fn with_two_new_tokens_you_pick_the_copys_target() {
    let (defs, at) = own_cards();
    let mut g = game_from(defs, 2, 5);
    put_def(&mut g, 0, at + 1);
    put(&mut g, 0, "Anointed Procession");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Giant Growth");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(on(bear)));
    let mut picked = None;
    let second = |g: &Game| {
        assert_eq!(picks(g), tokens(g, 0, "Goblin"));
        picked = picks(g).last().copied();
        Action::Pick(picked.unwrap())
    };
    run(&mut g, with(second, never));
    let t = tokens(&g, 0, "Goblin");
    assert_eq!(picked, Some(t[1]));
    assert_eq!((size(&g, t[0]), size(&g, t[1])), ((1, 1), (4, 4)));
}

// ------------------------------------------------------------------------- nothing else changes

#[test]
fn one_copy_sets_off_each_whenever_you_copy_a_spell_once() {
    // Lane C2's trigger (Kalamax) and lane F's (The Twelfth Doctor) side by side.
    let mut g = game_with(2, 10);
    let k = put(&mut g, 0, "Kalamax, the Stormsire");
    let d = put(&mut g, 0, "The Twelfth Doctor");
    let s = hand(&mut g, 0, "Crackling Spellslinger");
    cast_with(&mut g, s, first);
    bolt(&mut g, P1);
    run(&mut g, pick(vec![P1])); // one copy: only the Spellslinger was cast before
    assert_eq!(life(&g)[1], 34);
    assert_eq!((obj(&g, k).counters, obj(&g, d).counters), (1, 1));
}

/// A game past every hook with existing cards, and what came of it. With `extra` one of this lane's
/// cards is in the last seat's library.
fn a_game(n: usize, extra: bool) -> (bool, Vec<String>) {
    let mut g = game_with(n, 10);
    g.multi_combat = n > 2;
    if extra {
        g.add_card(n - 1, cid("Mirror Match"), Zone::Library);
    }
    let mut log = Vec::new();
    let line = |g: &Game| {
        let stats: Vec<(i32, i32, i32, bool)> = (0..n)
            .flat_map(|p| g.permanents(p))
            .map(|x| (g.power(x), g.toughness(x), obj(g, x).counters, obj(g, x).tapped))
            .collect();
        format!("{:?} {stats:?} {}", life(g), g.players[0].hand.len())
    };
    let jace = walker(&mut g, 0, "Jace Beleren", 4);
    let theirs = walker(&mut g, n - 1, "Jace Beleren", 9);
    act(&mut g, Action::Loyalty(jace, 1));
    act(&mut g, Action::Target(P0));
    settle(&mut g);
    log.push(line(&g));
    let b = bolt(&mut g, P1);
    settle(&mut g);
    let r = hand(&mut g, 0, "Regrowth");
    cast_with(&mut g, r, pick(vec![on(b)]));
    log.push(line(&g));
    let e = put(&mut g, 0, "Fire Elemental");
    let c = hand(&mut g, 0, "Giant Growth");
    cast_with(&mut g, c, pick(vec![on(e)]));
    let c = hand(&mut g, 0, "Everflowing Chalice");
    act(&mut g, Action::CastX(c, 1));
    settle(&mut g);
    log.push(line(&g));
    let l = graveyard(&mut g, 0, "Faithless Looting");
    act(&mut g, Action::CastFlashback(l));
    settle(&mut g);
    log.push(line(&g));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlaneswalker(e, theirs));
    act(&mut g, Action::FinishAttacks);
    to_step(&mut g, Step::Main2);
    log.push(line(&g));
    log.push(format!("{}", obj(&g, theirs).loyalty));
    let d = hand(&mut g, 0, "Day of Judgment");
    cast_with(&mut g, d, first);
    turn_of(&mut g, 3 + n as u32, 0);
    log.push(line(&g));
    (g.w4copy2.on, log)
}

#[test]
fn existing_cards_play_the_same_at_every_hook() {
    for n in [2, 4] {
        let (without, with) = (a_game(n, false), a_game(n, true));
        assert!(!without.0 && with.0);
        assert_eq!(without.1, with.1);
        assert!(without.1[1].starts_with("[40, 37"), "{}", without.1[1]);
        assert_eq!(without.1[5], "1");
    }
}
