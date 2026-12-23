//! Push 4, lane bugs99: a granted "when this creature dies" ability is controlled by the creature's last controller.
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
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Outcome, Pending, Step, Target, Zone,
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

// ---- this lane's helpers ----

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn kw(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn untap(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// Seat 0 attacks seat `q` with `who`; stops after the declaration.
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat && g.n_players() > 2 {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// The first stop with priority in `step` of turn `turn`, what triggered then still on the stack.
fn at(g: &mut Game, turn: u32, step: Step) {
    advance(g, |g| {
        assert!(g.turn <= turn, "past turn {turn}");
        (g.turn, g.step) == (turn, step) && g.pending == Pending::Priority(g.active)
    });
}

/// `at`, then everything on the stack resolves.
fn through(g: &mut Game, turn: u32, step: Step) {
    at(g, turn, step);
    settle(g);
}

/// Wants these answers, the first that's legal; else the first legal action.
fn want(list: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        list.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at_object(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn at_player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// Passes until `done` (no attacks or blocks), answering targets and decisions with `f`.
fn until(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// This turn's second main phase, everything before it resolved.
fn second_main(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    let turn = g.turn;
    until(
        g,
        |g| {
            assert_eq!(g.turn, turn);
            g.step == Step::Main2 && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
        },
        f,
    );
}

/// `x` is attached to `to`.
fn attach(g: &mut Game, x: ObjId, to: ObjId) {
    g.objects[x.0 as usize].attached_to = Some((to, g.obj(to).zcc));
}

/// Seat 0 casts an instant at `x`; what it leaves on the stack stays there.
fn at_instant(g: &mut Game, name: &str, x: ObjId) {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, at_object(x));
    }
    while zone(g, c) == Zone::Stack {
        act(g, Action::PassPriority);
    }
}

/// Player `p` holds exactly `k` cards.
fn hold(g: &mut Game, p: usize, k: usize) {
    g.players[p].hand.truncate(k);
    while g.players[p].hand.len() < k {
        hand(g, p, "Forest");
    }
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// Puts `names` into seat 0's graveyard.
fn fill(g: &mut Game, names: &[&str]) {
    for name in names {
        graveyard(g, 0, name);
    }
}

/// A Treasure token of seat 0 that was just put into the graveyard: no state-based check yet.
fn dead_treasure(g: &mut Game) {
    let treasure = g.defs.iter().position(|d| d.token && d.name == "Treasure");
    let t = g.add_card(0, treasure.expect("a Treasure token"), Zone::Battlefield);
    g.move_card(t, Zone::Graveyard);
    assert!(g.is_token(t) && g.players[0].graveyard.contains(&t));
}

/// All but `k` of seat 0's lands are tapped.
fn leave_untapped(g: &mut Game, k: usize) {
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for (i, x) in lands.into_iter().enumerate() {
        g.objects[x.0 as usize].tapped = i >= k;
    }
}

/// The token `name`, on the battlefield of `p`.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let def = g.defs.iter().position(|d| d.token && d.name == name);
    let t = g.add_card(p, def.expect("a token"), Zone::Battlefield);
    g.objects[t.0 as usize].since_turn = 0;
    t
}

/// `Fake Your Own Death` cast by seat 0 at `x`.
fn fake_death(g: &mut Game, x: ObjId) {
    supported("Fake Your Own Death");
    let fake = hand(g, 0, "Fake Your Own Death");
    cast_with(g, fake, pick(vec![Target::Object(x)]));
    assert_eq!(pt(g, x), (4, 2), "+2/+0");
}

/// Seat 0's Wrath of God; everything it sets off resolves.
fn wrath(g: &mut Game) {
    let w = hand(g, 0, "Wrath of God");
    cast_with(g, w, first);
}

/// How many Treasures each seat has.
fn treasures(g: &Game) -> Vec<usize> {
    (0..g.n_players())
        .map(|p| tokens(g, p, "Treasure").len())
        .collect()
}

/// One Treasure for `p`, none for the others.
fn only(n: usize, p: usize) -> Vec<usize> {
    (0..n).map(|q| usize::from(q == p)).collect()
}

/// "Target creature gains 'When this creature dies, return it to the battlefield tapped under its owner's
/// control and you create a Treasure token.'" The ability is the creature's, so "you" is whoever controlled
/// the creature as it died (CR 109.5, 113.8, 603.10a), not the player who cast the spell.
#[test]
fn an_opponents_creature_makes_the_treasure_for_them() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let bears = put(&mut g, q, "Grizzly Bears");
        fake_death(&mut g, bears);
        wrath(&mut g);
        assert_eq!(zone(&g, bears), Zone::Battlefield, "{n} seats: it came back");
        assert_eq!(g.obj(bears).controller, q);
        assert!(g.obj(bears).tapped);
        assert_eq!(treasures(&g), only(n, q), "{n} seats");
    }
}

/// The controller counts as the creature dies, not as it gained the ability.
#[test]
fn the_last_controller_makes_the_treasure() {
    for card in ["Claim the Firstborn", "Homeward Path"] {
        supported(card);
    }
    for n in [2, 4] {
        let q = n - 1;
        // Seat 0 has it as it gains the ability, its owner as it dies.
        let mut g = multi(n);
        let path = put(&mut g, 0, "Homeward Path");
        let bears = put(&mut g, q, "Grizzly Bears");
        let claim = hand(&mut g, 0, "Claim the Firstborn");
        cast_with(&mut g, claim, pick(vec![Target::Object(bears)]));
        assert_eq!(g.obj(bears).controller, 0);
        fake_death(&mut g, bears);
        act(&mut g, Action::Activate(path, 0));
        settle(&mut g);
        assert_eq!(g.obj(bears).controller, q, "back to its owner");
        wrath(&mut g);
        assert_eq!(g.obj(bears).controller, q);
        assert_eq!(treasures(&g), only(n, q), "{n} seats: its owner had it");

        // The other way round: its owner's as it gains the ability, seat 0's as it dies.
        let mut g = multi(n);
        let bears = put(&mut g, q, "Grizzly Bears");
        fake_death(&mut g, bears);
        let claim = hand(&mut g, 0, "Claim the Firstborn");
        cast_with(&mut g, claim, pick(vec![Target::Object(bears)]));
        assert_eq!(g.obj(bears).controller, 0);
        wrath(&mut g);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
        assert_eq!(g.obj(bears).controller, q, "under its owner's control");
        assert_eq!(treasures(&g), only(n, 0), "{n} seats: seat 0 had it");
    }
}

/// Blitz's "When this permanent is put into a graveyard from the battlefield, draw a card" is the permanent's
/// too (CR 702.152a): given away, it draws for its new controller.
#[test]
fn a_blitzed_creature_given_away_draws_for_its_new_controller() {
    for card in ["Jaxis, the Troublemaker", "Harmless Offering"] {
        supported(card);
    }
    for n in [2, 4] {
        let q = n - 1;
        for given in [false, true] {
            let mut g = multi(n);
            let jaxis = hand(&mut g, 0, "Jaxis, the Troublemaker");
            act(&mut g, Action::CastAlternative(jaxis));
            settle(&mut g);
            assert_eq!(zone(&g, jaxis), Zone::Battlefield);
            if given {
                let offering = hand(&mut g, 0, "Harmless Offering");
                cast_with(
                    &mut g,
                    offering,
                    pick(vec![Target::Player(q), Target::Object(jaxis)]),
                );
                assert_eq!(g.obj(jaxis).controller, q);
            }
            let before: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
            wrath(&mut g);
            assert_eq!(zone(&g, jaxis), Zone::Graveyard);
            let drew: Vec<usize> = (0..n).map(|p| g.players[p].hand.len() - before[p]).collect();
            assert_eq!(
                drew,
                only(n, if given { q } else { 0 }),
                "{n} seats, given: {given}"
            );
        }
    }
}
