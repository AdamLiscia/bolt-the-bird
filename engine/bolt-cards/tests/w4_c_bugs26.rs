//! Push 4 core, lane bugs26: abilities on the stack as targets (bolt-core/src/game/w4c_bugs26.rs).
//! Helpers copied from handoff/push4/test_helpers.rs.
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
/// turn 3, every player with twelve of each basic land: enough for every spell a test casts in one
/// turn, however the generic mana is paid. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 12)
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

// ---- this lane's helpers ----

/// Answers with the first of `want` that's legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn aim(x: ObjId) -> Action {
    Action::Target(obj(x))
}

fn seat(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// Seat 0 casts `name` from hand (targets and choices from `want`), and everything resolves.
fn cast(g: &mut Game, name: &str, want: Vec<Action>) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, prefer(want));
    c
}

/// Seat 0 kills `c` with Murder; the triggers' choices come from `want`.
fn murder(g: &mut Game, c: ObjId, want: Vec<Action>) {
    let mut w = vec![aim(c)];
    w.extend(want);
    cast(g, "Murder", w);
}

/// Every creature dies at once.
fn wrath(g: &mut Game, want: Vec<Action>) {
    cast(g, "Day of Judgment", want);
}

/// A creature token of the pool's named `name`.
fn put_token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.name == name && d.types.creature)
        .unwrap_or_else(|| panic!("no {name} token"));
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn attach(g: &mut Game, a: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[a.0 as usize].attached_to = Some((to, zcc));
}

/// Goes to the declare attackers step and attacks with `who` (seat 1, or the last seat).
fn attack(g: &mut Game, who: &[ObjId], f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, 2)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn grave_len(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

/// Answers `want` in order, one each, and declines (or takes the first legal action) after that.
fn in_order(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut want = want.into_iter();
    move |g: &Game| match want.next() {
        Some(a) => {
            assert!(g.legal_actions().contains(&a), "{a:?} of {:?}", g.legal_actions());
            a
        }
        None => no_or_first(g),
    }
}

fn hurt(g: &mut Game, x: ObjId, counters: i32) {
    g.objects[x.0 as usize].counters = counters;
}

// ---- this lane's tests ----

/// The last opponent: seat 1 of 2, seat 2 of 4.
fn far(g: &Game) -> usize {
    g.n_players() / 2
}

/// Everyone passes until seat `p` has priority.
fn pass_to(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(p) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

fn library_len(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn which(g: &Game) -> Option<usize> {
    match &g.decision {
        Some(Decision::W3cPStackAbility { options, .. }) => Some(options.len()),
        _ => None,
    }
}

const KOZILEK: &str = "Kozilek, Butcher of Truth"; // "When you cast this spell, draw four cards."

// 1. The source is itself on the stack.

#[test]
fn stifle_counters_a_cast_trigger_and_not_the_spell() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let (koz, stifle) = (hand(&mut g, 0, KOZILEK), hand(&mut g, q, "Stifle"));
        let cards = library_len(&g, 0);
        act(&mut g, Action::Cast(koz));
        pass_to(&mut g, q);
        act(&mut g, Action::Cast(stifle));
        assert_eq!(object_targets(&g), [koz]);
        run(&mut g, |g| {
            assert_eq!(which(g), None, "Stifle can only mean the ability");
            aim(koz)
        });
        assert_eq!(zone(&g, koz), Zone::Battlefield);
        assert_eq!(library_len(&g, 0), cards, "no cards drawn");
    }
}

#[test]
fn voidslime_asks_for_the_spell_or_its_cast_trigger() {
    for n in [2, 4] {
        for pick in [0u8, 1] {
            let mut g = multi(n);
            let q = far(&g);
            let (koz, slime) = (hand(&mut g, 0, KOZILEK), hand(&mut g, q, "Voidslime"));
            let held = hand_len(&g, 0);
            act(&mut g, Action::Cast(koz));
            pass_to(&mut g, q);
            act(&mut g, Action::Cast(slime));
            assert_eq!(object_targets(&g), [koz], "offered once");
            act(&mut g, aim(koz));
            assert_eq!((which(&g), g.pending), (Some(2), Pending::Decide(q)));
            act(&mut g, Action::Mode(pick)); // 0: the trigger, on top; 1: the spell
            settle(&mut g);
            let drawn = hand_len(&g, 0) + 1 - held;
            let there = zone(&g, koz) == Zone::Battlefield;
            assert_eq!((drawn, there), if pick == 0 { (0, true) } else { (4, false) });
        }
    }
}

#[test]
fn strionic_resonator_copies_your_cast_trigger() {
    for n in [2, 4] {
        let mut g = multi(n);
        let resonator = put(&mut g, 0, "Strionic Resonator");
        let koz = hand(&mut g, 0, KOZILEK);
        let cards = library_len(&g, 0);
        act(&mut g, Action::Cast(koz));
        pass_to(&mut g, 0);
        act(&mut g, Action::Activate(resonator, 0));
        run(&mut g, prefer(vec![aim(koz)]));
        assert_eq!(library_len(&g, 0), cards - 8, "drew four twice");
        assert_eq!(zone(&g, koz), Zone::Battlefield);
    }
}

#[test]
fn not_of_this_world_is_free_against_a_cast_trigger_that_targets_a_big_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let frog = put(&mut g, q, "Yargle, Glutton of Urborg");
        let land = named(&g, q, "Plains")[0];
        for x in g.permanents(q).collect::<Vec<_>>() {
            g.objects[x.0 as usize].tapped = true;
        }
        let ulamog = hand(&mut g, 0, "Ulamog, the Ceaseless Hunger");
        let no = hand(&mut g, q, "Not of This World");
        act(&mut g, Action::Cast(ulamog));
        act(&mut g, aim(frog));
        act(&mut g, aim(land));
        pass_to(&mut g, q);
        act(&mut g, Action::Cast(no));
        run(&mut g, prefer(vec![aim(ulamog)]));
        assert_eq!(
            (zone(&g, frog), zone(&g, land)),
            (Zone::Battlefield, Zone::Battlefield)
        );
        assert_eq!(zone(&g, ulamog), Zone::Battlefield);
        assert_eq!(zone(&g, no), Zone::Graveyard);
    }
}

#[test]
fn a_spell_with_no_ability_on_the_stack_is_as_before() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let (stifle, slime) = (hand(&mut g, q, "Stifle"), hand(&mut g, q, "Voidslime"));
        act(&mut g, Action::Cast(bears));
        pass_to(&mut g, q);
        assert!(
            !g.legal_actions().contains(&Action::Cast(stifle)),
            "no ability there"
        );
        act(&mut g, Action::Cast(slime));
        assert_eq!(object_targets(&g), [bears]);
        act(&mut g, aim(bears));
        assert_eq!(which(&g), None);
        settle(&mut g);
        assert_eq!(zone(&g, bears), Zone::Graveyard);
    }
}

// 2. The source changes zones after its ability was targeted.

#[test]
fn an_ability_is_still_countered_when_its_source_has_left() {
    for n in [2, 4] {
        for (answer, to) in [("Murder", Zone::Graveyard), ("Unsummon", Zone::Hand)] {
            let mut g = multi(n);
            let q = far(&g);
            let looter = put(&mut g, 0, "Merfolk Looter");
            let (stifle, answer) = (hand(&mut g, q, "Stifle"), hand(&mut g, 0, answer));
            let cards = library_len(&g, 0);
            act(&mut g, Action::Activate(looter, 0));
            pass_to(&mut g, q);
            act(&mut g, Action::Cast(stifle));
            act(&mut g, aim(looter));
            pass_to(&mut g, 0);
            act(&mut g, Action::Cast(answer));
            run(&mut g, prefer(vec![aim(looter)]));
            assert_eq!(zone(&g, looter), to);
            assert_eq!(library_len(&g, 0), cards, "the ability was countered");
        }
    }
}

#[test]
fn an_ability_is_still_copied_when_its_source_has_left() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let looter = put(&mut g, 0, "Merfolk Looter");
        let engine = put(&mut g, 0, "Lithoform Engine");
        let murder = hand(&mut g, q, "Murder");
        let cards = library_len(&g, 0);
        act(&mut g, Action::Activate(looter, 0));
        act(&mut g, Action::Activate(engine, 0));
        act(&mut g, aim(looter));
        pass_to(&mut g, q);
        act(&mut g, Action::Cast(murder));
        run(&mut g, prefer(vec![aim(looter)]));
        assert_eq!(zone(&g, looter), Zone::Graveyard);
        assert_eq!(library_len(&g, 0), cards - 2, "the ability and its copy");
    }
}

/// The source's next ability, activated in response, puts the source away and isn't the target.
#[test]
fn a_later_ability_of_the_source_does_not_stand_in() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let top = put(&mut g, 0, "Sensei's Divining Top");
        let stifle = hand(&mut g, q, "Stifle");
        let held = hand_len(&g, 0);
        act(&mut g, Action::Activate(top, 0)); // look at three
        pass_to(&mut g, q);
        act(&mut g, Action::Cast(stifle));
        act(&mut g, aim(top));
        pass_to(&mut g, 0);
        act(&mut g, Action::Activate(top, 1)); // draw, then the Top goes on the library
        run(&mut g, |g| panic!("the look was countered: {:?}", g.decision));
        assert_eq!((zone(&g, top), hand_len(&g, 0)), (Zone::Library, held + 1));
    }
}

#[test]
fn a_cast_trigger_is_still_countered_when_its_spell_was_countered() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let koz = hand(&mut g, 0, KOZILEK);
        let (stifle, counter) = (hand(&mut g, q, "Stifle"), hand(&mut g, q, "Counterspell"));
        let held = hand_len(&g, 0);
        act(&mut g, Action::Cast(koz));
        pass_to(&mut g, q);
        act(&mut g, Action::Cast(stifle));
        act(&mut g, aim(koz));
        act(&mut g, Action::Cast(counter));
        act(&mut g, aim(koz));
        settle(&mut g);
        assert_ne!(zone(&g, koz), Zone::Battlefield);
        assert_eq!(hand_len(&g, 0), held - 1, "no cards drawn");
    }
}

/// The other way round: the spell was the target, and it's gone. Its trigger isn't countered instead.
#[test]
fn a_cast_trigger_does_not_stand_in_for_its_spell() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let koz = hand(&mut g, 0, KOZILEK);
        let (slime, counter) = (hand(&mut g, q, "Voidslime"), hand(&mut g, q, "Counterspell"));
        let held = hand_len(&g, 0);
        act(&mut g, Action::Cast(koz));
        pass_to(&mut g, q);
        act(&mut g, Action::Cast(slime));
        act(&mut g, aim(koz));
        act(&mut g, Action::Mode(1)); // the spell
        act(&mut g, Action::Cast(counter));
        act(&mut g, aim(koz));
        settle(&mut g);
        assert_ne!(zone(&g, koz), Zone::Battlefield);
        assert_eq!(hand_len(&g, 0), held + 3, "drew four");
    }
}

/// Voidslime aimed at seat 0's Looter, turned by Deflecting Swat on an ability of its own caster's.
fn swatted(n: usize, theirs: &str, abilities: usize) -> (Game, usize, ObjId, ObjId) {
    let mut g = multi(n);
    let q = far(&g);
    let looter = put(&mut g, 0, "Merfolk Looter");
    let x = put(&mut g, q, theirs);
    let (slime, swat) = (hand(&mut g, q, "Voidslime"), hand(&mut g, 0, "Deflecting Swat"));
    act(&mut g, Action::Activate(looter, 0));
    pass_to(&mut g, q);
    for a in 0..abilities {
        act(&mut g, Action::Activate(x, a));
    }
    act(&mut g, Action::Cast(slime));
    act(&mut g, aim(looter));
    pass_to(&mut g, 0);
    act(&mut g, Action::Cast(swat));
    act(&mut g, aim(slime));
    while !matches!(g.decision, Some(Decision::ChooseNewTarget { .. })) {
        act(&mut g, Action::PassPriority);
    }
    assert!(!object_targets(&g).contains(&looter), "its target now");
    act(&mut g, aim(x));
    (g, q, looter, x)
}

#[test]
fn a_changed_target_is_that_ability_too() {
    for n in [2, 4] {
        let (mut g, q, _, theirs) = swatted(n, "Merfolk Looter", 1);
        assert_eq!(which(&g), None);
        let cards = [library_len(&g, 0), library_len(&g, q)];
        pass_to(&mut g, 0);
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        run(&mut g, prefer(vec![aim(theirs)]));
        assert_eq!(zone(&g, theirs), Zone::Graveyard);
        assert_eq!([library_len(&g, 0), library_len(&g, q)], [cards[0] - 1, cards[1]]);
    }
}

#[test]
fn a_changed_target_asks_which_ability() {
    for n in [2, 4] {
        let (mut g, q, _, top) = swatted(n, "Sensei's Divining Top", 2);
        assert_eq!((which(&g), g.pending), (Some(2), Pending::Decide(0)));
        let held = hand_len(&g, q);
        act(&mut g, Action::Mode(1)); // the look, under the draw
        run(&mut g, |g| {
            assert_ne!(g.pending, Pending::Decide(q), "the look was countered");
            first(g)
        });
        assert_eq!((zone(&g, top), hand_len(&g, q)), (Zone::Library, held + 1));
    }
}
