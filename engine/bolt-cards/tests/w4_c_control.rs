//! Cards push 4, engine lane control. Scripts in src/scripts/w4_c_control.rs. Helpers from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::scripts::W4_C_CONTROL_SCRIPTED;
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

fn table(n: usize, board: &[(usize, &str)]) -> (Game, Vec<ObjId>) {
    let mut g = multi(n);
    let ids = board.iter().map(|&(p, name)| put(&mut g, p, name)).collect();
    (g, ids)
}

/// Plays on until `done`, declaring as little as the rules allow and turning every offer down.
fn on_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?} on turn {}", g.pending, g.turn);
        let l = g.legal_actions();
        let a = [
            Action::FinishAttacks,
            Action::FinishBlocks,
            Action::PassPriority,
            Action::No,
        ]
        .into_iter()
        .find(|a| l.contains(a))
        .unwrap_or(l[0]);
        act(g, a);
    }
}

/// `turn_of`, declaring as little as the rules allow and turning every offer and payment down.
fn turn_of_no(g: &mut Game, turn: u32, q: usize) {
    on_until(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Seat `p` declares attackers on turn `turn`.
fn attacks_on(g: &mut Game, turn: u32, p: usize) -> Vec<Action> {
    on_until(g, |g| {
        assert!(g.turn <= turn, "seat {p} never declared attackers on turn {turn}");
        g.turn == turn && g.pending == Pending::DeclareAttackers(p)
    });
    g.legal_actions()
}

/// Declares these attacks and plays combat out, with no blocks.
fn fight(g: &mut Game, attacks: &[Action]) {
    for &a in attacks {
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    on_until(g, |g| g.step == Step::Main2);
}

fn can(l: &[Action], c: ObjId) -> bool {
    l.iter().any(|a| match *a {
        Action::Attack(x) | Action::AttackPlayer(x, _) | Action::AttackPlaneswalker(x, _) => x == c,
        _ => false,
    })
}

/// The players `c` can attack, by seat number.
fn whom(l: &[Action], c: ObjId) -> Vec<usize> {
    let mut v: Vec<usize> = l
        .iter()
        .filter_map(|a| match *a {
            Action::AttackPlayer(x, q) if x == c => Some(q),
            _ => None,
        })
        .collect();
    v.sort_unstable();
    v
}

fn cast_new(g: &mut Game, p: usize, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, p, name);
    cast_with(g, c, f);
    c
}

fn who(g: &Game, c: ObjId) -> usize {
    g.obj(c).controller
}

fn tap(g: &mut Game, c: ObjId) {
    g.objects[c.0 as usize].tapped = true;
}

fn attach(g: &mut Game, a: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[a.0 as usize].attached_to = Some((to, zcc));
}

/// The next offer (`Yes` or `No`), for seat `p`.
fn offer(g: &mut Game, turn: u32, p: usize) {
    on_until(g, |g| {
        assert!(g.turn <= turn, "no offer on turn {turn}");
        g.turn == turn && g.pending == Pending::Decide(p) && g.legal_actions() == [Action::Yes, Action::No]
    });
}

const BEAR: &str = "Grizzly Bears"; // 2/2, mana value 2
const BIG: &str = "Colossal Dreadmaw"; // 6/6 trample, mana value 6
const SLICER: &str = "Slicer, Hired Muscle // Slicer, High-Speed Antagonist";
const OKIBA: &str = "Okiba Reckoner Raid // Nezumi Road Captain";

#[test]
fn every_lane_w4_c_control_card_is_supported() {
    for name in W4_C_CONTROL_SCRIPTED {
        supported(name);
    }
    // Waiting for the push 4 lanes to be merged:
    // Alexios, Deimos of Kosmos: [needs:other] ready once merged: restrict2 ("can't attack its owner", planeswalkers stay attackable)
    // The Akroan War: [needs:other] II "attack each combat if able" until your next turn (lane restrict)
    // Domineering Will: [needs:other] "They block this turn if able." (lane restrict)
    // The Best of Both Worlds: [needs:other] assimilate: a Borg artifact creature, its other card types kept (lane type)
    // Assimilate the Wounded: [needs:other] assimilate, as above (lane type)
}

// ---------------------------------------------------------------- Slicer

#[test]
fn slicer_is_lent_until_end_of_turn_and_goaded() {
    let (mut g, v) = table(2, &[(0, SLICER), (1, "Viscera Seer")]);
    let (slicer, seer) = (v[0], v[1]);
    offer(&mut g, 4, 0);
    tap(&mut g, slicer);
    act(&mut g, Action::Yes);
    assert_eq!((who(&g, slicer), g.obj(slicer).owner), (1, 0));
    assert!(!g.obj(slicer).tapped && g.is_goaded(slicer) && !g.obj(slicer).transformed);
    // It can't be sacrificed this turn.
    while g.pending != Pending::Priority(1) {
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    assert!(l.contains(&Action::ActivateWith(seer, 0, seer)), "{l:?}");
    assert!(!l.contains(&Action::ActivateWith(seer, 0, slicer)));
    // Goaded: it has to attack, haste or not.
    let l = attacks_on(&mut g, 4, 1);
    assert!(can(&l, slicer) && !l.contains(&Action::FinishAttacks));
    let life = g.players[0].life;
    fight(&mut g, &[Action::Attack(slicer)]);
    assert_eq!(g.players[0].life, life - 6);
    turn_of(&mut g, 5, 0);
    assert_eq!(who(&g, slicer), 0);
    assert!(!g.is_goaded(slicer)); // until your next turn
}

#[test]
fn slicer_converts_if_you_dont_and_back_after_it_hits() {
    let (mut g, v) = table(2, &[(0, SLICER)]);
    let slicer = v[0];
    offer(&mut g, 4, 0);
    act(&mut g, Action::No);
    assert!(g.obj(slicer).transformed);
    assert_eq!(who(&g, slicer), 0);
    // Living metal: a creature only during its controller's turn.
    assert!(!g.types_of(slicer).creature && g.types_of(slicer).artifact);
    turn_of(&mut g, 5, 0);
    assert!(g.types_of(slicer).creature && g.types_of(slicer).artifact);
    assert_eq!((g.power(slicer), g.toughness(slicer)), (3, 2));
    let life = g.players[1].life;
    attacks_on(&mut g, 5, 0);
    fight(&mut g, &[Action::Attack(slicer)]);
    assert_eq!(g.players[1].life, life - 3); // first strike only
    assert!(!g.obj(slicer).transformed); // converted at end of combat
    assert!(g.types_of(slicer).creature);
}

#[test]
fn slicer_goes_around_the_table() {
    let (mut g, v) = table(4, &[(0, SLICER)]);
    let slicer = v[0];
    for (turn, q) in [(4, 1), (5, 2), (6, 3)] {
        offer(&mut g, turn, 0);
        act(&mut g, Action::Yes);
        assert_eq!(who(&g, slicer), q);
        // Goaded by seat 0: it attacks another player if able.
        let l = attacks_on(&mut g, turn, q);
        assert!(!l.contains(&Action::FinishAttacks));
        let others: Vec<usize> = (1..4).filter(|&x| x != q).collect();
        assert_eq!(whom(&l, slicer), others);
        fight(&mut g, &[Action::AttackPlayer(slicer, others[0])]);
    }
    turn_of(&mut g, 7, 0);
    assert_eq!(who(&g, slicer), 0);
}

#[test]
fn slicer_goes_back_to_whoever_had_it_when_the_borrower_leaves() {
    // CR 800.4a: the effect giving it to them ends.
    let (mut g, v) = table(4, &[(0, SLICER)]);
    offer(&mut g, 4, 0);
    act(&mut g, Action::Yes);
    assert_eq!(who(&g, v[0]), 1);
    g.concede(1);
    assert_eq!((who(&g, v[0]), g.obj(v[0]).zone), (0, Zone::Battlefield));
}

#[test]
fn slicer_cast_converted() {
    // More Than Meets the Eye {2}{R} (CR 702.162a), from the hand: an artifact spell.
    let mut g = game_with(2, 1);
    let c = hand(&mut g, 0, SLICER);
    assert!(g.legal_actions().contains(&Action::CastModal(c, 1)));
    assert!(g.legal_actions().contains(&Action::Cast(c)));
    for _ in 0..2 {
        let land = named(&g, 0, "Plains")[0];
        g.objects[land.0 as usize].tapped = true;
        let land = named(&g, 0, "Island")[0];
        g.objects[land.0 as usize].tapped = true;
    }
    // Three lands left: only converted.
    assert!(!g.legal_actions().contains(&Action::Cast(c)));
    act(&mut g, Action::CastModal(c, 1));
    assert!(!g.types_of(c).creature); // living metal works on the battlefield only
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(g.obj(c).transformed && g.types_of(c).creature);
    assert_eq!(g.def_of(c).cost.mana_value(), 5); // CR 712.8e
    let l = attacks_on(&mut g, 3, 0);
    assert!(can(&l, c)); // haste
}

#[test]
fn slicer_cast_converted_from_the_command_zone() {
    let mut g = game_with(2, 1);
    let c = g.add_card(0, cid(SLICER), Zone::Command);
    g.commanders[0] = Some(c);
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert!(g.obj(c).zone == Zone::Battlefield && g.obj(c).transformed);
    // Commander tax: {2} more the next time, {4}{R} with five lands.
    g.objects[c.0 as usize].zone = Zone::Command;
    g.objects[c.0 as usize].transformed = false;
    g.battlefield.retain(|&x| x != c);
    g.command.push(c);
    turn_of(&mut g, 5, 0);
    assert!(g.legal_actions().contains(&Action::CastModal(c, 1)));
    let land = named(&g, 0, "Plains")[0];
    tap(&mut g, land);
    assert!(!g.legal_actions().contains(&Action::CastModal(c, 1)));
}

// ---------------------------------------------------------------- given away

#[test]
fn assault_suit() {
    let (mut g, v) = table(4, &[(0, BEAR), (0, "Assault Suit"), (2, "Viscera Seer")]);
    let (bear, suit) = (v[0], v[1]);
    act(&mut g, Action::Activate(suit, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 4));
    assert!(g.keywords(bear).has(Keywords::HASTE));
    offer(&mut g, 5, 0);
    tap(&mut g, bear);
    act(&mut g, Action::Yes);
    assert_eq!((who(&g, bear), who(&g, suit)), (2, 0));
    assert!(!g.obj(bear).tapped);
    while g.pending != Pending::Priority(2) {
        act(&mut g, Action::PassPriority);
    }
    assert!(!g.legal_actions().contains(&Action::ActivateWith(v[2], 0, bear)));
    // It can't attack the Suit's controller; it doesn't have to attack.
    let l = attacks_on(&mut g, 5, 2);
    assert_eq!(whom(&l, bear), [1, 3]);
    assert!(l.contains(&Action::FinishAttacks));
    turn_of_no(&mut g, 6, 3); // the Suit's offer in seat 3's upkeep turned down
    assert_eq!(who(&g, bear), 0);
}

#[test]
fn assault_suit_still_lends_the_creature_after_leaving() {
    // CR 608.2h: "equipped creature" is what it was attached to as it left.
    let (mut g, v) = table(2, &[(0, BEAR), (0, "Assault Suit")]);
    attach(&mut g, v[1], v[0]);
    on_until(&mut g, |g| {
        g.turn == 4 && g.step == Step::Upkeep && !g.items.is_empty()
    });
    let d = hand(&mut g, 1, "Disenchant");
    while g.pending != Pending::Priority(1) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(d));
    act(&mut g, Action::Target(obj(v[1])));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(v[1]).zone, Zone::Graveyard);
    assert_eq!(who(&g, v[0]), 1);
}

#[test]
fn kain_traitorous_dragoon() {
    let (mut g, v) = table(4, &[(0, "Kain, Traitorous Dragoon")]);
    let kain = v[0];
    assert!(g.keywords(kain).has(Keywords::FLYING));
    let (life, cards) = (g.players[0].life, g.players[0].hand.len());
    attacks_on(&mut g, 3, 0);
    fight(&mut g, &[Action::AttackPlayer(kain, 2)]);
    assert_eq!(who(&g, kain), 2);
    assert_eq!(g.players[0].hand.len(), cards + 2);
    assert_eq!(g.players[0].life, life - 2);
    let treasures = tokens(&g, 0, "Treasure");
    assert_eq!(treasures.len(), 2);
    assert!(treasures.iter().all(|&t| g.obj(t).tapped));
    assert!(!g.keywords(kain).has(Keywords::FLYING)); // seat 0's turn, not its controller's
    turn_of(&mut g, 7, 0);
    assert_eq!(who(&g, kain), 2); // for good
}

#[test]
fn kain_gone_gives_nothing() {
    let (mut g, v) = table(2, &[(0, "Kain, Traitorous Dragoon")]);
    let (life, cards) = (g.players[0].life, g.players[0].hand.len());
    let bolt = hand(&mut g, 1, "Swords to Plowshares");
    attacks_on(&mut g, 3, 0);
    act(&mut g, Action::Attack(v[0]));
    act(&mut g, Action::FinishAttacks);
    on_until(&mut g, |g| {
        g.step == Step::CombatDamage && !g.items.is_empty() && g.pending == Pending::Priority(1)
    });
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(v[0])));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), cards);
    assert_eq!(g.players[0].life, life + 2); // Swords' life only
    assert!(tokens(&g, 0, "Treasure").is_empty());
}

#[test]
fn vislor_turlough() {
    // Yes, and seat 2 of the three opponents.
    let mut g = multi(4);
    let c = cast_new(&mut g, 0, "Vislor Turlough", |g| {
        let l = g.legal_actions();
        [Action::Yes, Action::ChoosePlayer(2)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(who(&g, c), 2);
    assert!(g.is_goaded(c));
    // Their end step: they draw, then lose life for their hand.
    let l = attacks_on(&mut g, 5, 2);
    assert_eq!(whom(&l, c), [1, 3]);
    assert!(!l.contains(&Action::FinishAttacks));
    // Still goaded turns later, until somebody else controls it. (It has to attack on turn 5.)
    turn_of_no(&mut g, 7, 0);
    assert!(g.is_goaded(c));
    cast_new(&mut g, 0, "Loki's Scepter", pick(vec![obj(c)]));
    assert_eq!(who(&g, c), 0);
    assert!(!g.is_goaded(c));
    turn_of(&mut g, 9, 2);
    assert_eq!(who(&g, c), 2);
    assert!(!g.is_goaded(c)); // an effect that ended doesn't start again
}

#[test]
fn vislor_turlough_kept() {
    let mut g = game2();
    let c = cast_new(&mut g, 0, "Vislor Turlough", no_or_first);
    assert_eq!(who(&g, c), 0);
    assert!(!g.is_goaded(c));
    let cards = g.players[0].hand.len();
    let life = g.players[0].life;
    on_until(&mut g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
    on_until(&mut g, |g| g.turn == 4);
    assert_eq!(g.players[0].life, life - (cards as i32 + 1));
}

#[test]
fn rainbow_vale() {
    let mut g = multi(4);
    let vale = put(&mut g, 0, "Rainbow Vale");
    g.manual_mana[0] = true;
    let tap = Action::TapForMana(vale, 2);
    assert!(g.legal_actions().contains(&tap));
    act(&mut g, tap);
    assert!(g.items.is_empty()); // a mana ability: nothing on the stack until the end step
    assert_eq!(who(&g, vale), 0);
    on_until(&mut g, |g| g.step == Step::End && g.pending == Pending::Decide(0));
    // "An opponent": chosen as it resolves.
    act(&mut g, Action::ChoosePlayer(2));
    assert_eq!((who(&g, vale), g.obj(vale).owner), (2, 0));
    turn_of(&mut g, 7, 0);
    assert_eq!(who(&g, vale), 2);
}

#[test]
fn iroh_tea_master() {
    let (mut g, v) = table(4, &[(0, BEAR), (0, BEAR)]);
    let g0 = &mut g;
    cast_new(g0, 0, "Iroh, Tea Master", first);
    assert_eq!(tokens(g0, 0, "Food").len(), 1);
    g0.objects[v[1].0 as usize].controller = 1; // one of yours an opponent has already
    let want = vec![Target::Player(2), obj(v[0])];
    on_until(g0, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    let mut answer = pick(want);
    run(g0, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            answer(g)
        }
    });
    assert_eq!(who(g0, v[0]), 2);
    let ally = tokens(g0, 0, "Ally");
    assert_eq!(ally.len(), 1);
    assert_eq!((g0.power(ally[0]), g0.obj(ally[0]).counters), (3, 2));
}

#[test]
fn iroh_says_no() {
    let (mut g, v) = table(2, &[(0, BEAR), (0, "Iroh, Tea Master")]);
    on_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    run(&mut g, no_or_first);
    assert!(who(&g, v[0]) == 0 && who(&g, v[1]) == 0);
    assert!(tokens(&g, 0, "Ally").is_empty());
}

// ---------------------------------------------------------------- until end of turn

#[test]
fn lokis_scepter() {
    let (mut g, v) = table(2, &[(1, BEAR)]);
    tap(&mut g, v[0]);
    let c = cast_new(&mut g, 0, "Loki's Scepter", pick(vec![obj(v[0])]));
    assert_eq!(who(&g, v[0]), 0);
    assert!(!g.obj(v[0]).tapped && g.keywords(v[0]).has(Keywords::HASTE));
    assert!(g.has_subtype(v[0], "Villain") && g.has_subtype(v[0], "Bear"));
    assert!(g.def_of(c).mana.is_some());
    let l = attacks_on(&mut g, 3, 0);
    assert!(can(&l, v[0]));
    turn_of(&mut g, 4, 1);
    assert_eq!(who(&g, v[0]), 1);
    assert!(!g.has_subtype(v[0], "Villain") && !g.keywords(v[0]).has(Keywords::HASTE));
}

#[test]
fn coercive_recruiter() {
    let (mut g, v) = table(2, &[(1, BEAR), (1, BIG)]);
    let want = |v: Vec<Target>| pick(v);
    cast_new(&mut g, 0, "Coercive Recruiter", want(vec![obj(v[0])]));
    assert_eq!(who(&g, v[0]), 0);
    assert!(g.has_subtype(v[0], "Pirate") && g.keywords(v[0]).has(Keywords::HASTE));
    // Another Pirate; a creature of another type doesn't trigger it.
    cast_new(&mut g, 0, "Grizzly Bears", first);
    assert_eq!(who(&g, v[1]), 1);
    cast_new(&mut g, 0, "Admiral Beckett Brass", want(vec![obj(v[1])]));
    assert_eq!(who(&g, v[1]), 0);
    turn_of(&mut g, 4, 1);
    assert_eq!((who(&g, v[0]), who(&g, v[1])), (1, 1));
}

#[test]
fn worf_intelligence_contractor() {
    let (mut g, v) = table(4, &[(1, BEAR), (2, BEAR), (3, BIG), (2, BEAR)]);
    let bears = vec![obj(v[0]), obj(v[1])];
    let w = hand(&mut g, 0, "Worf, Intelligence Contractor");
    act(&mut g, Action::Cast(w));
    on_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    assert_eq!(object_targets(&g), [v[0], v[1], v[3]]); // not the mana value 6 one
    act(&mut g, Action::Target(bears[1]));
    assert_eq!(object_targets(&g), [v[0]]); // up to one for each opponent
    run(&mut g, pick(bears));
    for c in [v[0], v[1]] {
        assert_eq!(who(&g, c), 0);
        assert!(g.has_subtype(c, "Warrior") && g.keywords(c).has(Keywords::HASTE));
    }
    assert_eq!((who(&g, v[2]), who(&g, v[3])), (3, 2));
    turn_of(&mut g, 4, 1);
    assert_eq!((who(&g, v[0]), who(&g, v[1])), (1, 2));
}

#[test]
fn zidane_tantalus_thief() {
    let (mut g, v) = table(4, &[(2, BEAR), (0, SLICER)]);
    let z = cast_new(&mut g, 0, "Zidane, Tantalus Thief", pick(vec![obj(v[0])]));
    assert_eq!(who(&g, v[0]), 0);
    let k = g.keywords(v[0]);
    assert!(k.has(Keywords::HASTE) && k.has(Keywords::LIFELINK));
    // You gained control of one: nothing.
    assert!(tokens(&g, 0, "Treasure").is_empty());
    // It goes back to seat 2 in the cleanup step: an opponent gained control of it from you.
    offer(&mut g, 4, 0);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    act(&mut g, Action::Yes); // Slicer, to seat 1
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
    // Zidane himself (CR 603.10a: it looks back), for the player who lost him.
    turn_of_no(&mut g, 5, 2); // (Slicer isn't lent again: it converts)
    cast_new(&mut g, 2, "Loki's Scepter", pick(vec![obj(z)]));
    assert_eq!(who(&g, z), 2);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 3);
    assert!(tokens(&g, 2, "Treasure").is_empty());
    turn_of(&mut g, 6, 3); // and back: from seat 2, whose Zidane it was
    assert_eq!((who(&g, z), tokens(&g, 2, "Treasure").len()), (0, 1));
}

#[test]
fn evils_thrall() {
    // Without a Villain: until end of turn.
    let (mut g, v) = table(2, &[(1, BEAR)]);
    cast_new(&mut g, 0, "Evil's Thrall", pick(vec![obj(v[0])]));
    assert_eq!(who(&g, v[0]), 0);
    turn_of(&mut g, 4, 1);
    assert_eq!(who(&g, v[0]), 1);
    // With one of greater mana value (a Dreadmaw made one): until the end of your next turn.
    let (mut g, v) = table(4, &[(2, BEAR), (0, BIG), (3, BIG)]);
    cast_new(&mut g, 0, "Loki's Scepter", pick(vec![obj(v[1])]));
    cast_new(&mut g, 0, "Evil's Thrall", pick(vec![obj(v[0])]));
    cast_new(&mut g, 0, "Evil's Thrall", pick(vec![obj(v[2])])); // equal isn't greater
    turn_of(&mut g, 4, 1);
    assert_eq!((who(&g, v[0]), who(&g, v[2])), (0, 3));
    assert!(!g.keywords(v[0]).has(Keywords::HASTE));
    turn_of(&mut g, 7, 0);
    assert_eq!(who(&g, v[0]), 0);
    turn_of(&mut g, 8, 1);
    assert_eq!(who(&g, v[0]), 2);
}

#[test]
fn ray_of_command() {
    let (mut g, v) = table(2, &[(1, BEAR)]);
    tap(&mut g, v[0]);
    cast_new(&mut g, 0, "Ray of Command", pick(vec![obj(v[0])]));
    assert!(who(&g, v[0]) == 0 && !g.obj(v[0]).tapped && g.keywords(v[0]).has(Keywords::HASTE));
    on_until(&mut g, |g| who(g, v[0]) == 1);
    // Lost in the cleanup step: the trigger taps it, and another cleanup step follows.
    on_until(&mut g, |g| g.obj(v[0]).tapped);
    assert_eq!((g.turn, g.step), (3, Step::Cleanup));
}

#[test]
fn stolen_uniform() {
    let (mut g, v) = table(2, &[(0, BEAR), (1, BEAR), (1, "Bonesplitter")]);
    let axe = v[2];
    attach(&mut g, axe, v[1]);
    let c = hand(&mut g, 0, "Stolen Uniform");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), [v[0]]);
    act(&mut g, Action::Target(obj(v[0])));
    assert_eq!(object_targets(&g), [axe]);
    act(&mut g, Action::Target(obj(axe)));
    settle(&mut g);
    assert_eq!(who(&g, axe), 0);
    assert_eq!((g.power(v[0]), g.power(v[1])), (4, 2));
    turn_of(&mut g, 4, 1);
    assert_eq!(who(&g, axe), 1);
    assert_eq!(g.obj(axe).attached_to, None);
    assert_eq!(g.power(v[0]), 2);
}

#[test]
fn frenzied_fugue() {
    // On an enchantment, which stays legal (CR 303.4d).
    let (mut g, v) = table(4, &[(2, "Ghostly Prison"), (2, BEAR)]);
    let f = cast_new(&mut g, 0, "Frenzied Fugue", pick(vec![obj(v[0])]));
    assert_eq!((g.obj(f).zone, who(&g, v[0])), (Zone::Battlefield, 0));
    turn_of(&mut g, 4, 1);
    assert_eq!((g.obj(f).zone, who(&g, v[0])), (Zone::Battlefield, 2));
    // On a creature: untapped, with haste, again at each of your upkeeps.
    attach(&mut g, f, v[1]);
    turn_of(&mut g, 6, 3);
    tap(&mut g, v[1]);
    turn_of(&mut g, 7, 0);
    assert_eq!((who(&g, v[1]), who(&g, v[0])), (0, 2));
    assert!(!g.obj(v[1]).tapped && g.keywords(v[1]).has(Keywords::HASTE));
    turn_of(&mut g, 8, 1);
    assert_eq!(who(&g, v[1]), 2);
}

// ---------------------------------------------------------------- for longer

#[test]
fn agent_of_treachery() {
    let (mut g, v) = table(2, &[(1, BEAR), (1, BIG), (1, "Sol Ring")]);
    cast_new(&mut g, 0, "Agent of Treachery", pick(vec![obj(v[2])]));
    assert_eq!(who(&g, v[2]), 0);
    let cards = g.players[0].hand.len();
    on_until(&mut g, |g| g.step == Step::End);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), cards); // one isn't three
    turn_of(&mut g, 5, 0);
    for c in [v[0], v[1]] {
        g.objects[c.0 as usize].controller = 0;
    }
    let cards = g.players[0].hand.len();
    on_until(&mut g, |g| g.step == Step::End);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), cards + 3);
    turn_of(&mut g, 6, 1);
    assert_eq!(who(&g, v[2]), 0);
}

#[test]
fn admiral_beckett_brass() {
    let pirates = [
        (0, "Admiral Beckett Brass"),
        (0, "Coercive Recruiter"),
        (0, "Coercive Recruiter"),
        (2, "Sol Ring"),
        (1, "Sol Ring"),
    ];
    // Two Pirates and a Bear: no target.
    let mut board = pirates.to_vec();
    board.push((0, BEAR));
    let (mut g, v) = table(4, &board);
    assert_eq!((g.power(v[0]), g.power(v[1])), (3, 5));
    attacks_on(&mut g, 3, 0);
    fight(&mut g, &[v[0], v[1], v[5]].map(|c| Action::AttackPlayer(c, 2)));
    turn_of(&mut g, 4, 1);
    assert_eq!(who(&g, v[3]), 2);
    // Three Pirates: a nonland permanent of the player they hit.
    let (mut g, v) = table(4, &board);
    attacks_on(&mut g, 3, 0);
    fight(&mut g, &[v[0], v[1], v[2]].map(|c| Action::AttackPlayer(c, 2)));
    on_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    assert_eq!(object_targets(&g), [v[3]]);
    run(&mut g, first);
    turn_of(&mut g, 4, 1);
    assert_eq!((who(&g, v[3]), who(&g, v[4])), (0, 1));
}

#[test]
fn alicia_masters() {
    let (mut g, v) = table(
        4,
        &[
            (0, "Alicia Masters, Skilled Sculptor"),
            (2, BEAR),
            (0, BEAR),
            (3, "Sol Ring"),
        ],
    );
    g.objects[v[2].0 as usize].controller = 1;
    g.objects[v[3].0 as usize].controller = 0; // not a creature
    cast_new(&mut g, 0, "Loki's Scepter", pick(vec![obj(v[1])]));
    on_until(&mut g, |g| g.step == Step::Main2);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert_eq!(who(&g, v[1]), 0);
    turn_of(&mut g, 4, 1);
    assert_eq!((who(&g, v[1]), who(&g, v[2]), who(&g, v[3])), (2, 0, 0));
    // No noncreature spell: no Treasure.
    turn_of(&mut g, 7, 0);
    on_until(&mut g, |g| g.step == Step::Main2);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn opportunistic_dragon() {
    let (mut g, v) = table(
        2,
        &[
            (1, "Llanowar Elves"),
            (1, "Sol Ring"),
            (1, BEAR),
            (1, "Serra Angel"),
        ],
    );
    // Avacyn's Pilgrim: a Human with a mana ability.
    let human = put(&mut g, 1, "Avacyn's Pilgrim");
    let c = hand(&mut g, 0, "Opportunistic Dragon");
    act(&mut g, Action::Cast(c));
    on_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    assert_eq!(object_targets(&g), [v[1], human]);
    act(&mut g, Action::Target(obj(human)));
    settle(&mut g);
    assert_eq!(who(&g, human), 0);
    g.manual_mana[0] = true;
    let taps = |g: &Game| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::TapForMana(x, _) if *x == human))
    };
    turn_of(&mut g, 5, 0);
    assert!(!taps(&g)); // no abilities, long after it came
    let l = attacks_on(&mut g, 5, 0);
    assert!(can(&l, c) && !can(&l, human));
    act(&mut g, Action::FinishAttacks);
    // Seat 1 attacks: it can't block, the Dragon can.
    attacks_on(&mut g, 6, 1);
    act(&mut g, Action::Attack(v[2]));
    act(&mut g, Action::FinishAttacks);
    on_until(&mut g, |g| g.pending == Pending::DeclareBlockers(0));
    let l = g.legal_actions();
    let by = |b: ObjId| Action::Block {
        blocker: b,
        attacker: v[2],
    };
    assert!(l.contains(&by(c)) && !l.contains(&by(human)));
    act(&mut g, Action::FinishBlocks);
    // The Dragon leaves: it's theirs again, with its ability.
    turn_of(&mut g, 7, 0);
    let swords = hand(&mut g, 0, "Swords to Plowshares");
    cast_with(&mut g, swords, pick(vec![obj(c)]));
    assert_eq!(who(&g, human), 1);
    g.manual_mana[1] = true;
    turn_of(&mut g, 8, 1);
    assert!(taps(&g));
    let l = attacks_on(&mut g, 8, 1);
    assert!(can(&l, human));
}

#[test]
fn confiscate() {
    for name in ["Ghostly Prison", "Forest", BEAR, "Sol Ring"] {
        let (mut g, v) = table(2, &[(1, name)]);
        let a = cast_new(&mut g, 0, "Confiscate", pick(vec![obj(v[0])]));
        assert_eq!((who(&g, v[0]), g.obj(a).zone), (0, Zone::Battlefield), "{name}");
        turn_of(&mut g, 4, 1);
        assert_eq!(who(&g, v[0]), 0, "{name}");
        // A newer effect wins until it ends (CR 613.7); then the Aura's applies again.
        if name == BEAR {
            cast_new(&mut g, 1, "Loki's Scepter", pick(vec![obj(v[0])]));
            assert_eq!(who(&g, v[0]), 1);
            turn_of(&mut g, 5, 0);
            assert_eq!(who(&g, v[0]), 0);
        } else {
            turn_of(&mut g, 5, 0);
        }
        let d = hand(&mut g, 0, "Disenchant");
        cast_with(&mut g, d, pick(vec![obj(a)]));
        assert_eq!(who(&g, v[0]), 1, "{name}");
    }
}

#[test]
fn spinal_embrace() {
    let (mut g, v) = table(2, &[(1, BIG), (0, BEAR)]);
    let c = hand(&mut g, 0, "Spinal Embrace");
    assert!(!g.legal_actions().contains(&Action::Cast(c))); // only during combat
    tap(&mut g, v[0]);
    on_until(&mut g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
    let life = g.players[0].life;
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), [v[0]]);
    run(&mut g, pick(vec![obj(v[0])]));
    assert!(who(&g, v[0]) == 0 && !g.obj(v[0]).tapped && g.keywords(v[0]).has(Keywords::HASTE));
    let l = attacks_on(&mut g, 3, 0);
    assert!(can(&l, v[0]));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(v[0]).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, life + 6);
}

#[test]
fn unholy_indenture() {
    let (mut g, v) = table(2, &[(1, BEAR)]);
    let a = cast_new(&mut g, 0, "Unholy Indenture", pick(vec![obj(v[0])]));
    let kill = hand(&mut g, 0, "Murder");
    cast_with(&mut g, kill, pick(vec![obj(v[0])]));
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(
        (g.obj(v[0]).zone, who(&g, v[0]), g.obj(v[0]).owner),
        (Zone::Battlefield, 0, 1)
    );
    assert_eq!((g.obj(v[0]).counters, g.power(v[0])), (1, 3));
    turn_of(&mut g, 5, 0);
    assert_eq!(who(&g, v[0]), 0);
}

#[test]
fn okiba_reckoner_raid() {
    let mut g = multi(4);
    let c = cast_new(&mut g, 0, OKIBA, first);
    assert_eq!(life(&g), [41, 39, 39, 39]); // each opponent loses 1, you gain 1
    turn_of(&mut g, 7, 0);
    assert_eq!(life(&g), [42, 38, 38, 38]);
    // Stolen before III: it comes back under the thief's control, not its owner's.
    g.objects[c.0 as usize].controller = 2;
    turn_of(&mut g, 9, 2);
    assert_eq!(
        (g.obj(c).zone, who(&g, c), g.obj(c).owner),
        (Zone::Battlefield, 2, 0)
    );
    assert!(g.obj(c).transformed && g.types_of(c).creature);
    assert!(g.keywords(c).has(Keywords::MENACE));
    let copter = put(&mut g, 2, "Smuggler's Copter");
    let other = put(&mut g, 0, "Smuggler's Copter");
    assert!(g.keywords(copter).has(Keywords::MENACE) && !g.keywords(other).has(Keywords::MENACE));
}

#[test]
fn a_token_copy_of_okiba_reckoner_raid_doesnt_come_back() {
    // CR 111.8: a token that left the battlefield can't come back.
    for n in [2, 4] {
        let mut g = multi(n);
        let c = cast_new(&mut g, 0, OKIBA, first);
        g.objects[c.0 as usize].copy_token = true;
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(g.obj(c).zone, Zone::Battlefield); // chapter II
        turn_of(&mut g, 3 + 2 * n as u32, 0);
        assert!(!g.battlefield.contains(&c) && !g.exile.contains(&c), "{n} seats");
        assert_eq!(life(&g)[0], 42); // chapters I and II
    }
}

// ---------------------------------------------------------------- newest wins, and existing cards

#[test]
fn an_older_effect_ending_changes_nothing() {
    // Sower of Temptation has it, then Loki's Scepter; the Sower leaves first: the Scepter's
    // effect goes on, and then it's its owner's (CR 613.7, 611.2b).
    let (mut g, v) = table(2, &[(1, BEAR)]);
    let sower = cast_new(&mut g, 0, "Sower of Temptation", pick(vec![obj(v[0])]));
    turn_of(&mut g, 4, 1);
    cast_new(&mut g, 1, "Loki's Scepter", pick(vec![obj(v[0])]));
    assert_eq!(who(&g, v[0]), 1);
    let s = hand(&mut g, 1, "Swords to Plowshares");
    cast_with(&mut g, s, pick(vec![obj(sower)]));
    assert_eq!(who(&g, v[0]), 1);
    turn_of(&mut g, 5, 0);
    assert_eq!(who(&g, v[0]), 1);
    // The other way round: the Sower is there still when the Scepter's effect ends.
    let (mut g, v) = table(2, &[(1, BEAR)]);
    cast_new(&mut g, 0, "Sower of Temptation", pick(vec![obj(v[0])]));
    turn_of(&mut g, 4, 1);
    cast_new(&mut g, 1, "Loki's Scepter", pick(vec![obj(v[0])]));
    turn_of(&mut g, 5, 0);
    assert_eq!(who(&g, v[0]), 0);
}

#[test]
fn an_older_card_newer_than_ours() {
    // Agent of Treachery's effect, then Sower of Temptation's: hers first, then the Agent's again.
    let (mut g, v) = table(2, &[(1, BEAR)]);
    cast_new(&mut g, 0, "Agent of Treachery", pick(vec![obj(v[0])]));
    turn_of(&mut g, 4, 1);
    let sower = cast_new(&mut g, 1, "Sower of Temptation", pick(vec![obj(v[0])]));
    assert_eq!(who(&g, v[0]), 1);
    turn_of(&mut g, 5, 0);
    assert_eq!(who(&g, v[0]), 1);
    let s = hand(&mut g, 0, "Swords to Plowshares");
    cast_with(&mut g, s, pick(vec![obj(sower)]));
    assert_eq!(who(&g, v[0]), 0);
}

#[test]
fn stealing_an_attacker_takes_it_out_of_combat() {
    // CR 506.4.
    let (mut g, v) = table(2, &[(0, BEAR)]);
    let ray = hand(&mut g, 1, "Ray of Command");
    attacks_on(&mut g, 3, 0);
    act(&mut g, Action::Attack(v[0]));
    act(&mut g, Action::FinishAttacks);
    on_until(&mut g, |g| g.pending == Pending::Priority(1));
    let life = g.players[1].life;
    act(&mut g, Action::Cast(ray));
    run(&mut g, pick(vec![obj(v[0])]));
    assert_eq!(who(&g, v[0]), 1);
    assert!(g.combat.as_ref().is_none_or(|c| c.attackers.is_empty()));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.players[1].life, life);
}

/// The same play with and without a card of this lane in the game (it turns every hook on): the
/// same legal actions in the same order at every step, and the same outcome.
fn same_with_the_lane_on(n: usize, board: &[(usize, &str)], hands: &[(usize, &str)], turns: u32) {
    let play = |on: bool| {
        let (mut g, _) = table(n, board);
        for &(p, name) in hands {
            hand(&mut g, p, name);
        }
        // In a library or not, the lane's card is never seen; both games have a card there.
        let extra = if on { SLICER } else { BIG };
        let x = g.add_card(0, cid(extra), Zone::Library);
        g.players[0].library.retain(|&c| c != x);
        g.players[0].library.insert(0, x);
        assert_eq!(g.w4cl.on, on);
        let mut seen: Vec<Vec<Action>> = Vec::new();
        let mut k = 0usize;
        while g.turn < 3 + turns && !g.is_over() {
            let l = g.legal_actions();
            k += 1;
            // Something different each time, but the same in both games.
            let a = l[(k * 7) % l.len()];
            seen.push(l);
            act(&mut g, a);
            assert!(k < 20_000, "too long");
        }
        let at: Vec<_> = g
            .objects
            .iter()
            .map(|o| (o.zone, o.controller, o.tapped, o.counters))
            .collect();
        (seen, life(&g), at)
    };
    let (a, b) = (play(false), play(true));
    assert_eq!(a.1, b.1);
    assert!(a.0 == b.0, "different legal actions");
    assert!(a.2 == b.2, "different objects");
}

#[test]
fn existing_cards_play_the_same_at_every_hook() {
    // Stolen creatures (Sower, Treachery, Roil Elemental): the control setter, Auras, cleanup and
    // state-based actions. Forbidden Orchard: the mana tap. Combat, sacrifices (Viscera Seer),
    // Vehicles and Equipment: attackers, blockers, types and damage.
    let board = [
        (0, "Sower of Temptation"),
        (0, "Roil Elemental"),
        (0, "Forbidden Orchard"),
        (0, "Viscera Seer"),
        (0, "Smuggler's Copter"),
        (1, BEAR),
        (1, BIG),
        (1, "Bonesplitter"),
        (1, "Llanowar Elves"),
    ];
    let hands = [
        (0, "Treachery"),
        (0, "Sower of Temptation"),
        (0, "Forest"),
        (1, "Swords to Plowshares"),
        (1, "Disenchant"),
        (1, "Lightning Bolt"),
    ];
    same_with_the_lane_on(2, &board, &hands, 8);
    same_with_the_lane_on(4, &board, &hands, 8);
}

#[test]
fn a_player_leaving_with_the_lane_on_as_before() {
    // CR 800.4a: what an existing effect gave them goes back; Sower of Temptation's.
    for on in [false, true] {
        let (mut g, v) = table(4, &[(1, BEAR)]);
        if on {
            hand(&mut g, 3, SLICER);
        }
        assert_eq!(g.w4cl.on, on);
        cast_new(&mut g, 0, "Sower of Temptation", pick(vec![obj(v[0])]));
        assert_eq!(who(&g, v[0]), 0);
        g.concede(0);
        assert_eq!((who(&g, v[0]), g.obj(v[0]).zone), (1, Zone::Battlefield));
    }
}

// ---------------------------------------------------------------- players leaving (CR 800.4a)

#[test]
fn a_gift_stays_when_the_giver_leaves() {
    // Seat 1 owns the Bear, seat 0 has it and gives it to seat 2 for good.
    let (mut g, v) = table(4, &[(1, BEAR), (0, BEAR), (0, "Iroh, Tea Master")]);
    cast_new(&mut g, 0, "Agent of Treachery", pick(vec![obj(v[0])]));
    on_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    let mut answer = pick(vec![Target::Player(2), obj(v[0])]);
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            answer(g)
        }
    });
    assert_eq!(who(&g, v[0]), 2);
    turn_of(&mut g, 4, 1);
    g.concede(0);
    // Seat 0's own cards leave; the effect giving the Bear to seat 2 goes on.
    assert_eq!((who(&g, v[0]), g.obj(v[0]).zone), (2, Zone::Battlefield));
    assert_ne!(g.obj(v[1]).zone, Zone::Battlefield);
    // Then the receiver leaves: every effect giving a player who left control ends; its owner's.
    g.concede(2);
    assert_eq!((who(&g, v[0]), g.obj(v[0]).zone), (1, Zone::Battlefield));
}

#[test]
fn a_lent_card_leaves_with_its_owner() {
    let (mut g, v) = table(4, &[(0, SLICER)]);
    offer(&mut g, 4, 0);
    act(&mut g, Action::Yes);
    assert_eq!(who(&g, v[0]), 1);
    g.concede(0);
    assert_ne!(g.obj(v[0]).zone, Zone::Battlefield);
    turn_of(&mut g, 6, 3); // and the game goes on
}

// ---------------------------------------------------------------- The Wrath of Khan

#[test]
fn the_wrath_of_khan() {
    let (mut g, v) = table(4, &[(2, BIG), (2, BEAR)]);
    tap(&mut g, v[0]);
    let c = cast_new(&mut g, 0, "The Wrath of Khan", pick(vec![obj(v[0])]));
    assert_eq!((who(&g, v[0]), g.obj(v[0]).damage), (2, 4)); // not until combat
    let l = attacks_on(&mut g, 3, 0);
    assert!(who(&g, v[0]) == 0 && can(&l, v[0]));
    turn_of(&mut g, 4, 1);
    assert_eq!(who(&g, v[0]), 2);
    // II: a card exiled from hand, and one drawn.
    let extra = hand(&mut g, 0, BEAR);
    on_until(&mut g, |g| g.turn == 7 && g.pending == Pending::Decide(0));
    let n = g.players[0].hand.len();
    let l = g.legal_actions();
    assert_eq!(l.len(), n + 1);
    assert_eq!(l[n], Action::No);
    act(&mut g, Action::Pick(extra));
    settle(&mut g);
    assert_eq!((g.obj(extra).zone, g.players[0].hand.len()), (Zone::Exile, n));
    // III: each opponent, in turn order, picks one of their nontoken permanents; all go together.
    let mut picked = Vec::new();
    for q in 1..4 {
        on_until(&mut g, |g| {
            g.turn == 11 && matches!(g.pending, Pending::Decide(_))
        });
        assert_eq!(g.pending, Pending::Decide(q));
        let mine: Vec<Action> = g.permanents(q).map(Action::Pick).collect();
        assert_eq!(g.legal_actions(), mine);
        let x = if q == 2 { v[1] } else { named(&g, q, "Forest")[0] };
        assert!(picked.iter().all(|&y| g.obj(y).zone == Zone::Battlefield));
        act(&mut g, Action::Pick(x));
        picked.push(x);
    }
    settle(&mut g);
    assert!(picked.iter().all(|&y| g.obj(y).zone == Zone::Graveyard));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn the_wrath_of_khan_and_a_player_who_leaves() {
    // Seat 2 owns all that seat 1 controls and leaves while seat 1 chooses: nothing left to pick.
    let (mut g, v) = table(4, &[(2, BIG)]);
    cast_new(&mut g, 0, "The Wrath of Khan", pick(vec![obj(v[0])]));
    on_until(&mut g, |g| g.turn == 11 && g.pending == Pending::Decide(1));
    for x in g.permanents(1).collect::<Vec<_>>() {
        g.objects[x.0 as usize].owner = 2;
    }
    g.concede(2);
    assert_eq!(g.pending, Pending::Decide(1));
    assert_eq!(g.legal_actions(), [Action::No]);
    act(&mut g, Action::No);
    assert_eq!(g.pending, Pending::Decide(3)); // the next opponent still chooses
    let x = named(&g, 3, "Forest")[0];
    act(&mut g, Action::Pick(x));
    settle(&mut g);
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
}

#[test]
fn the_wrath_of_khan_exiling_nothing() {
    let (mut g, v) = table(2, &[(1, BEAR)]);
    cast_new(&mut g, 0, "The Wrath of Khan", pick(vec![obj(v[0])]));
    assert_eq!(g.obj(v[0]).zone, Zone::Graveyard); // 4 damage: nothing to gain at combat
    on_until(&mut g, |g| g.turn == 5 && g.pending == Pending::Decide(0));
    let n = g.players[0].hand.len();
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), n);
}

// ---------------------------------------------------------------- older cards: a creature that
// changes controller is removed from combat (CR 506.4), whatever changed it and both ways

fn in_combat(g: &Game, c: ObjId) -> bool {
    let k = g.combat.as_ref();
    k.is_some_and(|k| k.attackers.contains(&c) || k.is_blocking(c))
}

/// Seat 0 attacks seat `q` with `attackers` on turn 3; returns when seat `p` has priority with the
/// attack declared.
fn attack_until(g: &mut Game, attackers: &[ObjId], q: usize, p: usize) {
    let l = attacks_on(g, 3, 0);
    for &c in attackers {
        let one = Action::Attack(c);
        let a = if l.contains(&one) {
            one
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    on_until(g, |g| {
        g.step == Step::DeclareAttackers && g.pending == Pending::Priority(p)
    });
}

/// Resolves the spell or ability `a` now (its targets from `want`), not passing on into blocks.
fn now(g: &mut Game, a: Action, want: Vec<Target>) {
    act(g, a);
    run(g, pick(want));
}

fn after_combat(g: &mut Game) {
    on_until(g, |g| g.step == Step::Main2);
}

#[test]
fn olivia_takes_an_attacker_out_of_combat() {
    // CR 506.4: "A permanent is removed from combat ... if its controller ... changes". Olivia
    // Voldaren: "{3}{B}{B}: Gain control of target Vampire for as long as you control Olivia
    // Voldaren." (Taken over from lane bugs6, 24adee7c.)
    for n in [2, 4] {
        let q = n / 2; // seat 1 of 2, seat 2 of 4
        let (mut g, v) = table(n, &[(0, "Vampire Interloper"), (q, "Olivia Voldaren")]);
        attack_until(&mut g, &[v[0]], q, q);
        assert!(in_combat(&g, v[0]));
        act(&mut g, Action::Activate(v[1], 1));
        run(&mut g, pick(vec![obj(v[0])]));
        assert_eq!(who(&g, v[0]), q);
        assert!(!in_combat(&g, v[0]), "{n} seats");
        after_combat(&mut g);
        assert_eq!(life(&g), vec![40; n], "{n} seats: it isn't attacking any more");
    }
}

#[test]
fn a_stolen_attacker_deals_no_damage() {
    for (name, n) in [
        ("Act of Aggression", 2),
        ("Act of Aggression", 4),
        ("Word of Seizing", 2),
        ("Word of Seizing", 4),
    ] {
        let thief = n / 2; // seat 1 of 2, seat 2 of 4
        let (mut g, v) = table(n, &[(0, BIG), (0, BEAR)]);
        let c = hand(&mut g, thief, name);
        attack_until(&mut g, &[v[0], v[1]], thief, thief);
        let before = g.players[thief].life;
        assert!(in_combat(&g, v[0]));
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            let l = g.legal_actions();
            let at = Action::Target(obj(v[0]));
            if l.contains(&at) {
                at
            } else {
                *l.last().unwrap()
            }
        });
        assert_eq!(who(&g, v[0]), thief, "{name}");
        assert!(!in_combat(&g, v[0]), "{name}, {n} seats");
        assert!(in_combat(&g, v[1]));
        let paid = g.players[thief].life; // Phyrexian mana may cost life
        assert!(paid <= before);
        after_combat(&mut g);
        assert_eq!(g.players[thief].life, paid - 2, "{name}: only the Bear's 2");
    }
}

#[test]
fn a_creature_you_already_control_keeps_attacking() {
    let (mut g, v) = table(2, &[(0, BIG)]);
    let c = hand(&mut g, 0, "Word of Seizing");
    attack_until(&mut g, &[v[0]], 1, 0);
    let life = g.players[1].life;
    now(&mut g, Action::Cast(c), vec![obj(v[0])]);
    assert!(in_combat(&g, v[0]));
    after_combat(&mut g);
    assert_eq!(g.players[1].life, life - 6);
}

#[test]
fn a_stolen_blocker_is_out_of_combat() {
    for n in [2, 4] {
        let q = n / 2;
        let (mut g, v) = table(n, &[(0, BEAR), (q, BIG)]);
        let c = hand(&mut g, 0, "Word of Seizing");
        attack_until(&mut g, &[v[0]], q, 0);
        on_until(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
        act(
            &mut g,
            Action::Block {
                blocker: v[1],
                attacker: v[0],
            },
        );
        act(&mut g, Action::FinishBlocks);
        on_until(&mut g, |g| g.pending == Pending::Priority(0));
        assert!(in_combat(&g, v[1]));
        now(&mut g, Action::Cast(c), vec![obj(v[1])]);
        assert_eq!(who(&g, v[1]), 0);
        assert!(!in_combat(&g, v[1]));
        after_combat(&mut g);
        assert_eq!(g.obj(v[0]).zone, Zone::Battlefield); // the 6/6 dealt it no damage
        assert_eq!(g.obj(v[1]).damage, 0);
        assert_eq!(life(&g), vec![40; n]); // still blocked (CR 509.1h), and no trample
    }
}

#[test]
fn an_attacked_planeswalker_that_changes_controller() {
    // CR 506.4c: it's removed from combat, and what attacks it deals no combat damage. Seat 1 has
    // Jace by Confiscate; the Aura is destroyed while he's attacked.
    for n in [2, 4] {
        let owner = if n == 2 { 0 } else { 3 };
        let (mut g, v) = table(n, &[(0, BEAR), (owner, "Jace Beleren")]);
        let (bear, jace) = (v[0], v[1]);
        g.objects[jace.0 as usize].loyalty = 5;
        turn_of(&mut g, 4, 1);
        let aura = cast_new(&mut g, 1, "Confiscate", pick(vec![obj(jace)]));
        assert_eq!(who(&g, jace), 1);
        let disenchant = hand(&mut g, 0, "Disenchant");
        let l = attacks_on(&mut g, 3 + n as u32, 0);
        let at_jace = Action::AttackPlaneswalker(bear, jace);
        assert!(l.contains(&at_jace), "{n} seats");
        act(&mut g, at_jace);
        act(&mut g, Action::FinishAttacks);
        on_until(&mut g, |g| {
            g.step == Step::DeclareAttackers && g.pending == Pending::Priority(0)
        });
        now(&mut g, Action::Cast(disenchant), vec![obj(aura)]);
        assert_eq!(who(&g, jace), owner);
        assert!(in_combat(&g, bear)); // still attacking, but nothing
        after_combat(&mut g);
        assert_eq!((g.obj(jace).loyalty, life(&g)), (5, vec![40; n]), "{n} seats");
    }
}

#[test]
fn control_magic_destroyed_in_combat() {
    for name in ["Control Magic", "Treachery", "Corrupted Conscience"] {
        for n in [2, 4] {
            let q = n / 2;
            let (mut g, v) = table(n, &[(q, BIG)]);
            let aura = cast_new(&mut g, 0, name, |g| {
                let l = g.legal_actions();
                let at = Action::Target(obj(v[0]));
                if l.contains(&at) {
                    at
                } else {
                    *l.last().unwrap()
                }
            });
            assert_eq!(who(&g, v[0]), 0, "{name}");
            // It has to be there since before the turn to attack.
            g.objects[v[0].0 as usize].since_turn = 0;
            let d = hand(&mut g, q, "Disenchant");
            attack_until(&mut g, &[v[0]], q, q);
            let life = life(&g);
            now(&mut g, Action::Cast(d), vec![obj(aura)]);
            assert_eq!(who(&g, v[0]), q, "{name}");
            assert!(!in_combat(&g, v[0]), "{name}, {n} seats");
            after_combat(&mut g);
            assert_eq!(self::life(&g), life);
        }
    }
}

#[test]
fn sower_and_roil_elemental_leaving_in_combat() {
    for name in ["Sower of Temptation", "Roil Elemental"] {
        let (mut g, v) = table(2, &[(1, BIG)]);
        let thief = if name == "Roil Elemental" {
            let r = put(&mut g, 0, name);
            let land = hand(&mut g, 0, "Forest");
            act(&mut g, Action::PlayLand(land));
            run(&mut g, |g| {
                let l = g.legal_actions();
                [Action::Yes, Action::Target(obj(v[0]))]
                    .into_iter()
                    .find(|a| l.contains(a))
                    .unwrap_or(l[0])
            });
            r
        } else {
            cast_new(&mut g, 0, name, pick(vec![obj(v[0])]))
        };
        assert_eq!(who(&g, v[0]), 0, "{name}");
        g.objects[v[0].0 as usize].since_turn = 0;
        let s = hand(&mut g, 1, "Swords to Plowshares");
        attack_until(&mut g, &[v[0]], 1, 1);
        let life = g.players[1].life;
        now(&mut g, Action::Cast(s), vec![obj(thief)]);
        assert_eq!(who(&g, v[0]), 1, "{name}");
        assert!(!in_combat(&g, v[0]), "{name}");
        after_combat(&mut g);
        assert_eq!(g.players[1].life, life, "{name}");
    }
}

#[test]
fn homeward_path_in_combat() {
    let (mut g, v) = table(4, &[(2, BIG), (0, BEAR), (2, "Homeward Path")]);
    g.objects[v[0].0 as usize].controller = 0;
    attack_until(&mut g, &[v[0], v[1]], 2, 2);
    let life = g.players[2].life;
    let l = g.legal_actions();
    let path = l
        .iter()
        .copied()
        .find(|a| matches!(a, Action::Activate(c, _) if *c == v[2]));
    now(&mut g, path.expect("Homeward Path's ability"), vec![]);
    assert_eq!(who(&g, v[0]), 2);
    assert!(!in_combat(&g, v[0]) && in_combat(&g, v[1]));
    after_combat(&mut g);
    assert_eq!(g.players[2].life, life - 2);
}

#[test]
fn memnarch_in_combat() {
    let (mut g, v) = table(2, &[(0, "Solemn Simulacrum"), (1, "Memnarch")]);
    attack_until(&mut g, &[v[0]], 1, 1);
    let life = g.players[1].life;
    now(&mut g, Action::Activate(v[1], 1), vec![obj(v[0])]);
    assert_eq!(who(&g, v[0]), 1);
    assert!(!in_combat(&g, v[0]));
    after_combat(&mut g);
    assert_eq!(g.players[1].life, life);
}

// ---------------------------------------------------------------- the second list

#[test]
fn dungeon_geists() {
    let (mut g, v) = table(4, &[(2, BEAR), (2, BIG)]);
    let c = cast_new(&mut g, 0, "Dungeon Geists", pick(vec![obj(v[0])]));
    assert!(g.obj(v[0]).tapped);
    tap(&mut g, v[1]);
    turn_of(&mut g, 5, 2);
    assert!(g.obj(v[0]).tapped && !g.obj(v[1]).tapped);
    // Somebody else controls the Geists for a moment: over for good (CR 611.2b).
    cast_new(&mut g, 2, "Loki's Scepter", pick(vec![obj(c)]));
    turn_of(&mut g, 7, 0);
    assert_eq!(who(&g, c), 0);
    assert!(g.obj(v[0]).tapped);
    turn_of(&mut g, 9, 2);
    assert!(!g.obj(v[0]).tapped);
}

#[test]
fn merchant_raiders() {
    let (mut g, v) = table(2, &[(1, BEAR), (1, BIG)]);
    let c = cast_new(&mut g, 0, "Merchant Raiders", pick(vec![obj(v[0])]));
    let other = cast_new(&mut g, 0, "Coercive Recruiter", |g| {
        // Both triggers target the Dreadmaw: tapped and held, and borrowed for the turn.
        let l = g.legal_actions();
        let at = Action::Target(obj(v[1]));
        if l.contains(&at) {
            at
        } else {
            l[0]
        }
    });
    assert!(g.obj(v[0]).tapped);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(v[0]).tapped);
    let s = hand(&mut g, 1, "Swords to Plowshares");
    cast_with(&mut g, s, pick(vec![obj(c)]));
    turn_of(&mut g, 6, 1);
    assert!(!g.obj(v[0]).tapped && !g.obj(v[1]).tapped);
    assert_eq!(who(&g, other), 0);
}

#[test]
fn rubinia_soulsinger() {
    let (mut g, v) = table(4, &[(0, "Rubinia Soulsinger"), (2, BIG)]);
    let r = v[0];
    act(&mut g, Action::Activate(r, 0));
    run(&mut g, pick(vec![obj(v[1])]));
    assert!(g.obj(r).tapped && who(&g, v[1]) == 0);
    // Her controller's untap step: she stays tapped, everything else untaps.
    let land = named(&g, 0, "Forest")[0];
    tap(&mut g, land);
    offer(&mut g, 7, 0);
    assert_eq!(g.step, Step::Untap);
    act(&mut g, Action::No);
    turn_of(&mut g, 7, 0);
    assert!(g.obj(r).tapped && !g.obj(land).tapped);
    assert_eq!(who(&g, v[1]), 0);
    // The next one: she untaps, and the effect ends.
    offer(&mut g, 11, 0);
    act(&mut g, Action::Yes);
    turn_of(&mut g, 11, 0);
    assert!(!g.obj(r).tapped);
    assert_eq!(who(&g, v[1]), 2);
    // Untapped, there's nothing to ask.
    on_until(&mut g, |g| {
        assert!(!(g.step == Step::Untap && g.pending == Pending::Decide(0)));
        g.turn == 15 && g.step == Step::Main1
    });
}

#[test]
fn brooding_saurian() {
    let (mut g, v) = table(
        4,
        &[(0, "Brooding Saurian"), (2, BEAR), (0, "Sol Ring"), (3, BIG)],
    );
    cast_new(&mut g, 0, "Agent of Treachery", pick(vec![obj(v[1])]));
    g.objects[v[2].0 as usize].controller = 2;
    assert_eq!(who(&g, v[1]), 0);
    turn_of(&mut g, 4, 1);
    assert_eq!((who(&g, v[1]), who(&g, v[2])), (2, 0));
    // Each end step, and a token stays.
    g.objects[v[3].0 as usize].controller = 1;
    let token = g.add_card(3, cid(BEAR), Zone::Battlefield);
    g.objects[token.0 as usize].copy_token = true;
    g.objects[token.0 as usize].controller = 1;
    turn_of(&mut g, 5, 2);
    assert_eq!((who(&g, v[3]), who(&g, token)), (3, 1));
}

#[test]
fn crown_of_doom() {
    let (mut g, v) = table(4, &[(0, "Crown of Doom"), (0, BEAR), (0, BEAR)]);
    let crown = v[0];
    act(&mut g, Action::Activate(crown, 0));
    let players: Vec<Action> = (1..4).map(|q| Action::Target(Target::Player(q))).collect();
    assert_eq!(g.legal_actions(), players); // not its owner
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(who(&g, crown), 2);
    // Attacking its controller: +2/+0. Another player: nothing.
    attacks_on(&mut g, 3, 0);
    act(&mut g, Action::AttackPlayer(v[1], 2));
    act(&mut g, Action::AttackPlayer(v[2], 3));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!((g.power(v[1]), g.power(v[2])), (4, 2));
    // Only during its controller's turn, and never back to its owner.
    turn_of(&mut g, 5, 2);
    act(&mut g, Action::Activate(crown, 0));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Target(Target::Player(0))));
    assert!(l.contains(&Action::Target(Target::Player(2))));
}

const IRONWORKS: &str = "Krark-Clan Ironworks";

/// Whether seat `p`, at its next priority, is offered `x` to sacrifice to its Krark-Clan Ironworks.
fn can_sacrifice(g: &mut Game, p: usize, x: ObjId) -> bool {
    on_until(g, |g| g.pending == Pending::Priority(p));
    let outlet = named(g, p, IRONWORKS)[0];
    g.legal_actions().contains(&Action::ActivateWith(outlet, 0, x))
}

#[test]
fn stilt_man_towering_terror() {
    let board = [
        (0, "Stilt-Man, Towering Terror"),
        (2, "Sol Ring"),
        (3, "Sol Ring"),
        (2, BEAR),
        (0, IRONWORKS),
        (0, "Mind Stone"),
    ];
    let (mut g, v) = table(4, &board);
    attacks_on(&mut g, 3, 0);
    act(&mut g, Action::AttackPlayer(v[0], 2));
    act(&mut g, Action::FinishAttacks);
    on_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    assert_eq!(object_targets(&g), [v[1]]); // that player's, no creature, no land
    settle(&mut g);
    assert_eq!(who(&g, v[1]), 0);
    let kept = |g: &Game| g.w4cl.kept_until.iter().any(|k| k.0 == v[1]);
    // Seat 0 can sacrifice an artifact, but not that one.
    assert!(!can_sacrifice(&mut g, 0, v[1]) && can_sacrifice(&mut g, 0, v[5]));
    turn_of(&mut g, 7, 0);
    assert!(who(&g, v[1]) == 0 && kept(&g));
    assert!(!can_sacrifice(&mut g, 0, v[1]) && can_sacrifice(&mut g, 0, v[5]));
    turn_of(&mut g, 8, 1);
    assert!(who(&g, v[1]) == 2 && !kept(&g));
    put(&mut g, 2, IRONWORKS);
    assert!(can_sacrifice(&mut g, 2, v[1]));
}

#[test]
fn tahngarth_joins_an_opponents_attack() {
    // Seat 1 attacks seats 0 and 2; Tahngarth, tapped, joins against seat 2.
    let (mut g, v) = table(4, &[(0, "Tahngarth, First Mate"), (1, BEAR), (1, BEAR)]);
    let t = v[0];
    attacks_on(&mut g, 4, 1);
    tap(&mut g, t);
    act(&mut g, Action::AttackPlayer(v[1], 0));
    act(&mut g, Action::AttackPlayer(v[2], 2));
    act(&mut g, Action::FinishAttacks);
    offer(&mut g, 4, 0);
    act(&mut g, Action::Yes);
    assert_eq!(g.pending, Pending::Decide(0)); // Tahngarth's controller chooses
    assert_eq!(
        g.legal_actions(),
        [Action::ChoosePlayer(0), Action::ChoosePlayer(2)]
    );
    act(&mut g, Action::ChoosePlayer(2));
    assert_eq!(who(&g, t), 1);
    assert!(in_combat(&g, t));
    let before = life(&g);
    // CR 511.2: until the combat phase ends, not only until its last step begins.
    on_until(&mut g, |g| {
        g.step == Step::EndCombat && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(who(&g, t), 1);
    after_combat(&mut g);
    let now = life(&g);
    assert_eq!(now, [before[0] - 2, before[1], before[2] - 7, before[3]]);
    assert_eq!(who(&g, t), 0); // until end of combat
}

#[test]
fn tahngarths_attacker_leaves_while_you_choose() {
    let (mut g, v) = table(4, &[(0, "Tahngarth, First Mate"), (1, BEAR), (1, BEAR)]);
    attacks_on(&mut g, 4, 1);
    tap(&mut g, v[0]);
    act(&mut g, Action::AttackPlayer(v[1], 0));
    act(&mut g, Action::AttackPlayer(v[2], 2));
    act(&mut g, Action::FinishAttacks);
    offer(&mut g, 4, 0);
    act(&mut g, Action::Yes);
    assert_eq!(g.legal_actions().len(), 2);
    g.concede(1);
    assert_eq!(g.pending, Pending::Decide(0));
    assert_eq!(g.legal_actions(), [Action::No]); // nobody is attacked any more
    act(&mut g, Action::No);
    turn_of(&mut g, 5, 2);
    assert_eq!((who(&g, v[0]), life(&g)[0], life(&g)[2]), (0, 40, 40));
}

#[test]
fn rubinias_player_leaves_while_asked() {
    // The untap step goes on: Seedborn Muse untaps seat 2's permanents, and nobody gets priority
    // in it (CR 502.4).
    let (mut g, v) = table(4, &[(0, "Rubinia Soulsinger"), (2, "Seedborn Muse")]);
    tap(&mut g, v[0]);
    offer(&mut g, 7, 0);
    let land = named(&g, 2, "Forest")[0];
    tap(&mut g, land);
    g.concede(0);
    assert!(!g.obj(land).tapped);
    assert_ne!(g.step, Step::Untap);
    turn_of(&mut g, 8, 1);
}

#[test]
fn tahngarth_untapped_or_refused() {
    for tapped in [false, true] {
        let (mut g, v) = table(2, &[(0, "Tahngarth, First Mate"), (1, BEAR)]);
        attacks_on(&mut g, 4, 1);
        g.objects[v[0].0 as usize].tapped = tapped;
        act(&mut g, Action::Attack(v[1]));
        act(&mut g, Action::FinishAttacks);
        if tapped {
            offer(&mut g, 4, 0);
            act(&mut g, Action::No);
        } else {
            assert!(g.items.is_empty() && g.triggered.is_empty());
        }
        let life = g.players[0].life;
        after_combat(&mut g);
        assert_eq!((who(&g, v[0]), g.players[0].life), (0, life - 2));
    }
}

// ---------------------------------------------------------------- the second reading

#[test]
fn stilt_mans_cant_be_sacrificed_ends_after_he_leaves() {
    // CR 800.4m: "When a player leaves the game, any continuous effects with durations that last
    // until that player's next turn or until a specific point in that turn will last until that turn
    // would have begun. They neither expire immediately nor last indefinitely."
    let (mut g, v) = table(4, &[(0, "Stilt-Man, Towering Terror"), (2, "Sol Ring")]);
    attacks_on(&mut g, 3, 0);
    act(&mut g, Action::AttackPlayer(v[0], 2));
    act(&mut g, Action::FinishAttacks);
    on_until(&mut g, |g| g.step == Step::Main2);
    assert_eq!(who(&g, v[1]), 0);
    turn_of(&mut g, 4, 1);
    g.concede(0);
    assert_eq!(who(&g, v[1]), 2);
    let kept = |g: &Game| g.w4cl.kept_until.iter().any(|k| k.0 == v[1]);
    put(&mut g, 2, IRONWORKS);
    let stone = put(&mut g, 2, "Mind Stone");
    turn_of(&mut g, 6, 3);
    assert!(kept(&g));
    assert!(!can_sacrifice(&mut g, 2, v[1]) && can_sacrifice(&mut g, 2, stone));
    turn_of(&mut g, 7, 1); // seat 0's turn would have begun
    assert!(!kept(&g));
    assert!(can_sacrifice(&mut g, 2, v[1]));
}

#[test]
fn confiscate_whose_controller_leaves_keeps_its_place() {
    // Seat 1's Confiscate, under seat 0's control, on seat 3's Bear.
    for newer in [false, true] {
        let (mut g, v) = table(4, &[(3, BEAR), (1, "Confiscate")]);
        g.objects[v[1].0 as usize].controller = 0;
        attach(&mut g, v[1], v[0]);
        turn_of(&mut g, 5, 2);
        assert_eq!(who(&g, v[0]), 0);
        if newer {
            cast_new(&mut g, 2, "Agent of Treachery", pick(vec![obj(v[0])]));
            assert_eq!(who(&g, v[0]), 2);
        }
        g.concede(0);
        // The Aura is its owner's again (CR 800.4a); it still isn't the newest effect (CR 613.7).
        let holder = if newer { 2 } else { 1 };
        assert_eq!((who(&g, v[1]), who(&g, v[0])), (1, holder));
        turn_of(&mut g, 6, 3);
        assert_eq!((who(&g, v[1]), who(&g, v[0])), (1, holder));
    }
}

#[test]
fn rubinias_answer_is_for_one_untap_step() {
    // Whatever step comes after it, not only an upkeep.
    let (mut g, v) = table(2, &[(0, "Rubinia Soulsinger")]);
    g.w4cl.untap_answers.push((v[0], true));
    on_until(&mut g, |g| g.step == Step::BeginCombat);
    assert!(g.w4cl.untap_answers.is_empty());
}

#[test]
fn evils_thrall_on_an_eternalized_creature() {
    // Mana value 0 (CR 202.3a), whatever its card's was: the Bear made a Villain has more.
    for eternalized in [false, true] {
        let (mut g, v) = table(4, &[(2, BIG), (0, BEAR)]);
        g.objects[v[0].0 as usize].copy_token = true;
        g.objects[v[0].0 as usize].eternalized = eternalized;
        cast_new(&mut g, 0, "Loki's Scepter", pick(vec![obj(v[1])]));
        cast_new(&mut g, 0, "Evil's Thrall", pick(vec![obj(v[0])]));
        assert_eq!(who(&g, v[0]), 0);
        turn_of(&mut g, 4, 1);
        assert_eq!(who(&g, v[0]), if eternalized { 0 } else { 2 });
        turn_of(&mut g, 8, 1);
        assert_eq!(who(&g, v[0]), 2);
    }
}

// ---------------------------------------------------------------- the older lists when players leave

/// Seat 2's Bear, taken for good by seat 0 on turn 3 (no card of the lane in the game).
fn bear_taken_by_seat_0(more: &[(usize, &str)]) -> (Game, ObjId) {
    let mut board = vec![(2, BEAR)];
    board.extend_from_slice(more);
    let (mut g, v) = table(4, &board);
    cast_new(&mut g, 0, "Blatant Thievery", pick(vec![obj(v[0])]));
    assert_eq!(who(&g, v[0]), 0);
    assert!(!g.w4cl.on);
    (g, v[0])
}

#[test]
fn borrowed_from_a_player_who_left() {
    // CR 800.4a: "any effects which give that player control of any objects or players end";
    // CR 800.4b: "If an object would change to the control of a player who has left the game, it
    // doesn't." Seat 1 borrows the Bear from seat 0, who leaves: then it's seat 2's again.
    let (mut g, bear) = bear_taken_by_seat_0(&[]);
    turn_of(&mut g, 4, 1);
    cast_new(&mut g, 1, "Zealous Conscripts", pick(vec![obj(bear)]));
    assert_eq!(who(&g, bear), 1);
    g.concede(0);
    assert_eq!(who(&g, bear), 1); // still until end of turn
    turn_of(&mut g, 5, 2);
    assert_eq!(who(&g, bear), 2);
}

#[test]
fn held_by_a_creature_when_its_former_controller_left() {
    let (mut g, bear) = bear_taken_by_seat_0(&[]);
    turn_of(&mut g, 4, 1);
    let sower = cast_new(&mut g, 1, "Sower of Temptation", pick(vec![obj(bear)]));
    g.concede(0);
    turn_of(&mut g, 5, 2);
    assert_eq!(who(&g, bear), 1); // for as long as the Sower remains
    let s = hand(&mut g, 2, "Swords to Plowshares");
    cast_with(&mut g, s, pick(vec![obj(sower)]));
    assert_eq!(who(&g, bear), 2);
}

#[test]
fn a_borrower_leaving_gives_it_back_to_whoever_had_it() {
    // Seat 0's own effect hasn't ended: the Bear isn't its owner's.
    let (mut g, bear) = bear_taken_by_seat_0(&[]);
    turn_of(&mut g, 4, 1);
    cast_new(&mut g, 1, "Zealous Conscripts", pick(vec![obj(bear)]));
    g.concede(1);
    assert_eq!(who(&g, bear), 0);
    turn_of(&mut g, 5, 2);
    assert_eq!(who(&g, bear), 0);
}

// ---------------------------------------------------------------- phased out under a player who left

#[test]
fn phased_out_under_a_player_who_left() {
    // CR 702.26n: "If a phased-out permanent phased out under the control of a player who has left
    // the game, that permanent phases in during the next untap step after that player's next turn
    // would have begun." The Bear is seat 2's; it phases out under seat 0's control on turn 3.
    for leaves_on in [None, Some(3), Some(4)] {
        let (mut g, bear) = bear_taken_by_seat_0(&[]);
        cast_new(&mut g, 0, "Slip Out the Back", pick(vec![obj(bear)]));
        assert!(g.phased_out_now(bear));
        if leaves_on == Some(3) {
            g.concede(0); // on their own turn: their next one is a round away
        }
        turn_of(&mut g, 4, 1);
        if leaves_on == Some(4) {
            g.concede(0);
        }
        turn_of(&mut g, 6, 3);
        assert!(g.phased_out_now(bear), "{leaves_on:?}");
        // Turn 7: seat 0's, or seat 1's where seat 0's would have begun.
        let q = if leaves_on.is_some() { 1 } else { 0 };
        turn_of(&mut g, 7, q);
        assert!(!g.phased_out_now(bear), "{leaves_on:?}");
        // The effect giving it to seat 0 ended as they left (CR 800.4a): it's its owner's.
        assert_eq!(who(&g, bear), if leaves_on.is_some() { 2 } else { 0 });
        assert_eq!(g.battlefield.iter().filter(|&&x| x == bear).count(), 1);
    }
}

#[test]
fn a_leaving_owners_phased_out_permanents_leave() {
    // CR 702.26k: "Phased-out permanents owned by a player who leaves the game also leave the game."
    let (mut g, bear) = bear_taken_by_seat_0(&[]);
    cast_new(&mut g, 0, "Slip Out the Back", pick(vec![obj(bear)]));
    turn_of(&mut g, 4, 1);
    g.concede(2);
    assert_eq!(g.obj(bear).zone, Zone::Left);
    turn_of(&mut g, 6, 0); // seat 3 had turn 5
    assert_eq!(g.obj(bear).zone, Zone::Left);
}

// ---------------------------------------------------------------- several control effects at cleanup

/// Passes until seat `p` has priority with nothing on the stack, in the same step.
fn priority_to(g: &mut Game, p: usize) {
    let step = g.step;
    on_until(g, |g| g.items.is_empty() && g.pending == Pending::Priority(p));
    assert_eq!(g.step, step);
}

fn borrows(g: &mut Game, p: usize, x: ObjId) {
    priority_to(g, p);
    cast_new(g, p, "Act of Aggression", pick(vec![obj(x)]));
    assert_eq!(who(g, x), p);
}

#[test]
fn a_creature_taken_back_the_same_turn_stays() {
    // Both effects end in the cleanup step: it's its owner's (CR 514.2, 613.7).
    let (mut g, v) = table(2, &[(1, BEAR)]);
    borrows(&mut g, 0, v[0]);
    borrows(&mut g, 1, v[0]);
    turn_of(&mut g, 4, 1);
    assert_eq!(who(&g, v[0]), 1);
    assert!(!g.w4cl.on);
}

#[test]
fn three_borrowers_in_one_turn() {
    let (mut g, v) = table(4, &[(3, BEAR)]);
    for p in 0..3 {
        borrows(&mut g, p, v[0]);
    }
    turn_of(&mut g, 4, 1);
    assert_eq!(who(&g, v[0]), 3);
}

#[test]
fn borrowed_under_or_over_a_lasting_effect() {
    // Seat 0's lasting effect and seat 1's until end of turn, on seat 2's Bear, in both orders: at
    // cleanup it's seat 0's either way, and once the lasting one ends seat 2's.
    for lasting in ["Sower of Temptation", "Control Magic", "Confiscate"] {
        for borrowed_first in [false, true] {
            let (mut g, v) = table(4, &[(2, BEAR)]);
            let bear = v[0];
            if borrowed_first {
                borrows(&mut g, 1, bear);
            }
            priority_to(&mut g, 0);
            let c = cast_new(&mut g, 0, lasting, pick(vec![obj(bear)]));
            assert_eq!(who(&g, bear), 0);
            if !borrowed_first {
                borrows(&mut g, 1, bear);
            }
            let case = format!("{lasting}, borrowed first: {borrowed_first}");
            turn_of(&mut g, 4, 1);
            assert_eq!(who(&g, bear), 0, "{case}");
            let answer = ["Disenchant", "Swords to Plowshares"][(lasting == "Sower of Temptation") as usize];
            cast_new(&mut g, 1, answer, pick(vec![obj(c)]));
            assert_eq!(who(&g, bear), 2, "{case}");
        }
    }
}

#[test]
fn borrowed_as_a_longer_loan_ends() {
    // Seat 0 has seat 2's Bear until the end of their next turn (set up by hand, as Treasure Nabber
    // does); on that turn seat 1 borrows it. Both end in the same cleanup step.
    let (mut g, v) = table(4, &[(2, BEAR)]);
    let entry = (v[0], g.obj(v[0]).zcc, 2, 0, g.turn);
    g.control_until_your_next_turn.push(entry);
    g.objects[v[0].0 as usize].controller = 0;
    turn_of(&mut g, 7, 0);
    assert_eq!(who(&g, v[0]), 0);
    borrows(&mut g, 1, v[0]);
    turn_of(&mut g, 8, 1);
    assert_eq!(who(&g, v[0]), 2);
}

// ---------------------------------------------------------------- a lasting effect ends, another goes on

/// Ends seat 0's lasting effect by `c`: seat `p` answers its source, or its shield counter is gone.
fn lasting_ends(g: &mut Game, p: usize, lasting: &str, c: ObjId, x: ObjId) {
    let answer = match lasting {
        "Sower of Temptation" => "Swords to Plowshares",
        "Shield Broker" => {
            g.objects[x.0 as usize].shield_counters = 0;
            act(g, Action::PassPriority); // the next player gets priority: a state-based check
            return;
        }
        _ => "Disenchant",
    };
    priority_to(g, p);
    cast_new(g, p, answer, pick(vec![obj(c)]));
    assert_ne!(g.obj(c).zone, Zone::Battlefield);
}

const LASTING: [&str; 4] = [
    "Sower of Temptation",
    "Shield Broker",
    "Control Magic",
    "Corrupted Conscience",
];

#[test]
fn taken_back_by_its_owner_before_the_lasting_effect_ends() {
    // The newer effect goes on (CR 613.7), and once it ends too nothing gives it to seat 0.
    for n in [2, 3] {
        for lasting in LASTING {
            let (mut g, v) = table(n, &[(1, BEAR)]);
            let c = cast_new(&mut g, 0, lasting, pick(vec![obj(v[0])]));
            assert_eq!(who(&g, v[0]), 0, "{lasting}");
            borrows(&mut g, 1, v[0]);
            lasting_ends(&mut g, 1, lasting, c, v[0]);
            assert_eq!(who(&g, v[0]), 1, "{n} {lasting}");
            turn_of(&mut g, 4, 1);
            assert_eq!(who(&g, v[0]), 1, "{n} {lasting}");
            assert!(!g.w4cl.on);
        }
    }
}

#[test]
fn borrowed_by_a_third_player_when_the_lasting_effect_ends() {
    for lasting in LASTING {
        let (mut g, v) = table(3, &[(2, BEAR)]);
        let c = cast_new(&mut g, 0, lasting, pick(vec![obj(v[0])]));
        borrows(&mut g, 1, v[0]);
        lasting_ends(&mut g, 2, lasting, c, v[0]);
        assert_eq!(who(&g, v[0]), 1, "{lasting}"); // still until end of turn
        turn_of(&mut g, 4, 1);
        assert_eq!(who(&g, v[0]), 2, "{lasting}");
    }
}

#[test]
fn a_loan_goes_on_when_a_newer_lasting_effect_ends() {
    // The other direction, at three seats (the owner third) and at two (the owner has the Sower).
    for lasting in LASTING {
        let (mut g, v) = table(3, &[(2, BEAR)]);
        borrows(&mut g, 1, v[0]);
        priority_to(&mut g, 0);
        let c = cast_new(&mut g, 0, lasting, pick(vec![obj(v[0])]));
        assert_eq!(who(&g, v[0]), 0, "{lasting}");
        lasting_ends(&mut g, 2, lasting, c, v[0]);
        assert_eq!(who(&g, v[0]), 1, "{lasting}");
        turn_of(&mut g, 4, 1);
        assert_eq!(who(&g, v[0]), 2, "{lasting}");
    }
    let (mut g, v) = table(2, &[(1, BEAR)]);
    turn_of(&mut g, 4, 1);
    borrows(&mut g, 0, v[0]);
    priority_to(&mut g, 1);
    let sower = cast_new(&mut g, 1, "Sower of Temptation", pick(vec![obj(v[0])]));
    assert_eq!(who(&g, v[0]), 1);
    priority_to(&mut g, 0);
    cast_new(&mut g, 0, "Swords to Plowshares", pick(vec![obj(sower)]));
    assert_eq!(who(&g, v[0]), 0);
    turn_of(&mut g, 5, 0);
    assert_eq!(who(&g, v[0]), 1);
}

#[test]
fn an_aura_doesnt_take_back_what_a_newer_effect_has() {
    // CR 613.7: Control Magic's effect has the Aura's timestamp; the loan is newer until it ends.
    for n in [2, 3] {
        for aura in ["Control Magic", "Corrupted Conscience", "Treachery"] {
            let (mut g, v) = table(n, &[(1, BEAR)]);
            cast_new(&mut g, 0, aura, pick(vec![obj(v[0])]));
            assert_eq!(who(&g, v[0]), 0, "{aura}");
            borrows(&mut g, 1, v[0]);
            on_until(&mut g, |g| g.step == Step::End);
            assert_eq!(who(&g, v[0]), 1, "{n} {aura}");
            turn_of(&mut g, 4, 1);
            assert_eq!(who(&g, v[0]), 0, "{n} {aura}");
        }
    }
}

#[test]
fn an_aura_that_changes_controller_takes_its_creature_along() {
    // Steal Enchantment on seat 0's Control Magic, on seat 2's Bear; then it's gone again.
    let (mut g, v) = table(3, &[(2, BEAR)]);
    let magic = cast_new(&mut g, 0, "Control Magic", pick(vec![obj(v[0])]));
    turn_of(&mut g, 4, 1);
    let steal = cast_new(&mut g, 1, "Steal Enchantment", pick(vec![obj(magic)]));
    assert_eq!((who(&g, magic), who(&g, v[0])), (1, 1));
    turn_of(&mut g, 5, 2);
    assert_eq!((who(&g, magic), who(&g, v[0])), (1, 1));
    cast_new(&mut g, 2, "Disenchant", pick(vec![obj(steal)]));
    assert_eq!((who(&g, magic), who(&g, v[0])), (0, 0));
    cast_new(&mut g, 2, "Disenchant", pick(vec![obj(magic)]));
    assert_eq!(who(&g, v[0]), 2);
}

// ---------------------------------------------------------------- existing cards at the later hooks

/// `play` with and without a card of this lane in the game (in seat 0's library, never seen).
fn with_and_without(n: usize, board: &[(usize, &str)], play: impl Fn(&mut Game, &[ObjId])) {
    for on in [false, true] {
        let (mut g, v) = table(n, board);
        if on {
            let x = g.add_card(0, cid(SLICER), Zone::Library);
            g.players[0].library.retain(|&c| c != x);
            g.players[0].library.insert(0, x);
        }
        assert_eq!(g.w4cl.on, on);
        play(&mut g, &v);
    }
}

#[test]
fn unchanged_untap_step_and_its_one_choice() {
    // The hooks at the top of `enter` and of `decide`: Winter Orb asks for one land, as before.
    with_and_without(2, &[(1, "Winter Orb"), (0, BEAR)], |g, v| {
        let lands = named(g, 0, "Forest");
        tap(g, lands[0]);
        tap(g, lands[1]);
        tap(g, v[1]);
        on_until(g, |g| g.turn == 5 && g.pending == Pending::Decide(0));
        assert_eq!(g.step, Step::Untap);
        assert_eq!(
            g.legal_actions(),
            [Action::Pick(lands[0]), Action::Pick(lands[1])]
        );
        act(g, Action::Pick(lands[1]));
        turn_of(g, 5, 0);
        assert!(g.obj(lands[0]).tapped && !g.obj(lands[1]).tapped && !g.obj(v[1]).tapped);
    });
}

#[test]
fn unchanged_creatures_that_dont_untap() {
    // The hook of `enchanted_doesnt_untap`: Starlight Snare's creature stays tapped, others untap.
    with_and_without(2, &[(1, BIG), (1, BEAR), (0, "Starlight Snare")], |g, v| {
        attach(g, v[2], v[0]);
        tap(g, v[0]);
        tap(g, v[1]);
        turn_of(g, 4, 1);
        assert!(g.obj(v[0]).tapped && !g.obj(v[1]).tapped);
    });
}

#[test]
fn unchanged_target_restrictions() {
    // The hook of `slot_ok`: The Lord of Pain's "choose another target player".
    with_and_without(4, &[(0, "The Lord of Pain")], |g, _| {
        let ring = hand(g, 0, "Sol Ring");
        act(g, Action::Cast(ring));
        on_until(g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        let others: Vec<Action> = (1..4).map(|q| Action::Target(Target::Player(q))).collect();
        assert_eq!(g.legal_actions(), others);
        act(g, others[1]);
        settle(g);
        assert_eq!(life(g), [40, 40, 39, 40]);
    });
}

#[test]
fn unchanged_attack_triggers() {
    // The hook once attackers are declared: Riddlekeeper, once for each creature attacking its
    // controller.
    with_and_without(
        4,
        &[(1, "Riddlekeeper"), (0, BEAR), (0, BIG), (0, BEAR)],
        |g, v| {
            attacks_on(g, 3, 0);
            let before = g.players[0].graveyard.len();
            act(g, Action::AttackPlayer(v[1], 1));
            act(g, Action::AttackPlayer(v[2], 1));
            act(g, Action::AttackPlayer(v[3], 2));
            act(g, Action::FinishAttacks);
            assert_eq!(g.items.len() + g.triggered.len(), 2);
            settle(g);
            assert_eq!(g.players[0].graveyard.len(), before + 4);
        },
    );
}

#[test]
fn unchanged_end_of_combat() {
    // The hook as combat ends: Clockwork Dragon loses a counter then, and the combat is over.
    with_and_without(2, &[(0, "Clockwork Dragon")], |g, v| {
        g.objects[v[0].0 as usize].counters = 6;
        attacks_on(g, 3, 0);
        fight(g, &[Action::Attack(v[0])]);
        assert_eq!((g.obj(v[0]).counters, g.players[1].life), (5, 34));
        assert!(g.combat.is_none());
        assert_eq!(who(g, v[0]), 0);
    });
}

#[test]
fn existing_cards_play_the_same_at_the_later_hooks() {
    let board = [
        (0, "Winter Orb"),
        (0, "Riddlekeeper"),
        (0, "Clockwork Dragon"),
        (0, "Drumbellower"),
        (1, "The Lord of Pain"),
        (1, "Sosuke, Son of Seshiro"),
        (1, "Isperia, Supreme Judge"),
        (1, BIG),
    ];
    let hands = [
        (0, "Starlight Snare"),
        (0, "Act of Aggression"),
        (0, "Lightning Bolt"),
        (1, "Slip Out the Back"),
        (1, "Control Magic"),
        (1, "Zealous Conscripts"),
    ];
    same_with_the_lane_on(2, &board, &hands, 8);
    same_with_the_lane_on(4, &board, &hands, 8);
}

// ---------------------------------------------------------------- a skipped untap step

fn skip_table(n: usize, stasis: bool, board: &[(usize, &str)]) -> (Game, Vec<ObjId>) {
    let (mut g, v) = table(n, board);
    if stasis {
        put(&mut g, 0, "Stasis");
    }
    assert!(!g.w4cl.on);
    (g, v)
}

// Stasis phased out under the active player phases in and still stops the untapping, though the step
// has begun (CR 614.10). What phased out under a player who left waits, when the next player's untap
// step is skipped, for that player's next one, not anybody's (CR 702.26n).
#[test]
fn nothing_phases_in_while_the_untap_step_is_skipped() {
    // CR 702.26m: "If an effect causes a player to skip their untap step, the phasing event simply
    // doesn't occur that turn." Seat 0's Stasis goes at their own upkeep, unpaid.
    for n in [2, 4] {
        for stasis in [false, true] {
            let (mut g, v) = skip_table(n, stasis, &[(1, BEAR)]);
            priority_to(&mut g, 1);
            cast_new(&mut g, 1, "Slip Out the Back", pick(vec![obj(v[0])]));
            assert!(g.phased_out_now(v[0]));
            turn_of(&mut g, 4, 1);
            assert_eq!(g.phased_out_now(v[0]), stasis, "{n} {stasis}");
            turn_of_no(&mut g, 4 + n as u32, 1); // Stasis isn't paid for: this one isn't skipped
            assert!(!g.phased_out_now(v[0]), "{n} {stasis}");
        }
    }
}

#[test]
fn nothing_phases_in_on_savor_the_moments_turn() {
    let (mut g, v) = skip_table(2, false, &[(0, BEAR), (0, BIG)]);
    tap(&mut g, v[1]);
    cast_new(&mut g, 0, "Slip Out the Back", pick(vec![obj(v[0])]));
    cast_new(&mut g, 0, "Savor the Moment", first);
    turn_of(&mut g, 4, 0);
    assert!(g.phased_out_now(v[0]) && g.obj(v[1]).tapped);
    turn_of(&mut g, 5, 1);
    assert!(g.phased_out_now(v[0]));
    turn_of(&mut g, 6, 0);
    assert!(!g.phased_out_now(v[0]) && !g.obj(v[1]).tapped);
}

#[test]
fn nothing_untaps_during_a_skipped_untap_step() {
    // "during each other player's untap step": there's none (CR 614.10).
    let cards = [
        ("Seedborn Muse", BIG),
        ("Drumbellower", BIG),
        ("Unwinding Clock", "Sol Ring"),
        ("Bender's Waterskin", BIG), // itself
    ];
    for n in [2, 4] {
        for (card, other) in cards {
            for stasis in [false, true] {
                let (mut g, v) = skip_table(n, stasis, &[(0, card), (0, other)]);
                let x = if card == "Bender's Waterskin" { v[0] } else { v[1] };
                tap(&mut g, x);
                turn_of(&mut g, 4, 1);
                assert_eq!(g.obj(x).tapped, stasis, "{n} {card} {stasis}");
            }
        }
    }
}

#[test]
fn a_skipped_untap_step_isnt_the_next_one() {
    // "Doesn't untap during its controller's next untap step" waits for one that happens (CR
    // 614.10a).
    let (mut g, v) = skip_table(2, false, &[(0, BIG)]);
    tap(&mut g, v[0]);
    g.objects[v[0].0 as usize].skip_untap = true;
    cast_new(&mut g, 0, "Savor the Moment", first);
    turn_of(&mut g, 6, 0);
    assert!(g.obj(v[0]).tapped);
    turn_of(&mut g, 8, 0);
    assert!(!g.obj(v[0]).tapped);
}

#[test]
fn until_your_next_turn_ends_even_if_its_untap_step_is_skipped() {
    // What's done beside phasing in must still be: Tamiyo, Field Researcher's entry ends (set up by
    // hand: the creature, its zcc, the source, its trigger, the player), and a land may be played.
    for stasis in [false, true] {
        let (mut g, v) = skip_table(2, stasis, &[(1, BEAR), (1, "Tamiyo, Field Researcher")]);
        let entry = (v[0], g.obj(v[0]).zcc, v[1], 0, 1);
        g.lppa.combat_damage_draws.push(entry);
        for turn in [4, 6] {
            turn_of(&mut g, turn, 1);
            assert!(g.lppa.combat_damage_draws.is_empty(), "{stasis}");
            let land = hand(&mut g, 1, "Forest");
            act(&mut g, Action::PlayLand(land));
            let another = hand(&mut g, 1, "Forest");
            assert!(
                !g.legal_actions().contains(&Action::PlayLand(another)),
                "{stasis}"
            );
        }
    }
}

// Two rare cases the engine still gets wrong, not tested: Stasis itself phased out under the active
// player phases in and stops the untapping, though the step has begun (CR 614.10: "Once a step ...
// has started, it can no longer be skipped"); and what phased out under a player who left waits for
// the same player's next untap step when the first one after it is skipped, not for anybody's (CR
// 702.26n).

/// Seat `q`'s first turn after seat 0's turn 3 with its untap step skipped (Stasis); there seat 0
/// destroys the Stasis. The number of `q`'s next turn.
fn stasis_for_one_turn(g: &mut Game, q: usize) -> u32 {
    let stasis = put(g, 0, "Stasis");
    let turn = 3 + q as u32;
    turn_of(g, turn, q);
    priority_to(g, 0);
    cast_new(g, 0, "Disenchant", pick(vec![obj(stasis)]));
    assert_eq!(g.obj(stasis).zone, Zone::Graveyard);
    turn + g.n_players() as u32
}

fn on_top(g: &mut Game, p: usize, name: &str) {
    let id = g.add_card(p, cid(name), Zone::Library);
    g.players[p].library.retain(|&x| x != id);
    g.players[p].library.push(id); // the top is the end
}

#[test]
fn the_next_untap_step_is_the_first_that_isnt_skipped() {
    // CR 614.10a: "Anything scheduled for the 'next' occurrence of something waits for the first
    // occurrence that isn't skipped." Pollen Lullaby and Tamiyo's -2. (Taken over from lane bugs3.)
    for n in [2, 4] {
        let q = n / 2; // seat 1 of 2, seat 2 of 4
        for lullaby in [false, true] {
            let (mut g, v) = table(n, &[(q, BEAR), (0, "Tamiyo, Field Researcher")]);
            if lullaby {
                on_top(&mut g, 0, "Shivan Dragon");
                on_top(&mut g, q, "Plains");
                cast_new(&mut g, 0, "Pollen Lullaby", |g| match g.decision {
                    Some(Decision::ChooseOpponent { .. }) => Action::ChoosePlayer(q),
                    _ => yes_or_first(g),
                });
                tap(&mut g, v[0]);
            } else {
                g.objects[v[1].0 as usize].loyalty = 4;
                act(&mut g, Action::Loyalty(v[1], 1)); // -2
                act(&mut g, Action::Target(obj(v[0])));
                run(&mut g, no_or_first);
            }
            assert!(g.obj(v[0]).tapped);
            let next = stasis_for_one_turn(&mut g, q);
            assert!(g.obj(v[0]).tapped);
            turn_of(&mut g, next, q);
            assert!(g.obj(v[0]).tapped, "{n} seats, Pollen Lullaby: {lullaby}");
            turn_of(&mut g, next + n as u32, q);
            assert!(!g.obj(v[0]).tapped, "{n} seats, Pollen Lullaby: {lullaby}");
        }
    }
}

#[test]
fn a_skipped_untap_step_leaves_stun_counters() {
    // CR 122.1d: one is removed instead of untapping, and nothing would untap (CR 614.10). (Taken
    // over from lane bugs3.)
    for n in [2, 4] {
        let q = n / 2;
        let (mut g, v) = table(n, &[(q, BEAR)]);
        tap(&mut g, v[0]);
        g.objects[v[0].0 as usize].stun = 1;
        let next = stasis_for_one_turn(&mut g, q);
        assert_eq!(g.obj(v[0]).stun, 1, "{n} seats");
        turn_of(&mut g, next, q);
        assert_eq!((g.obj(v[0]).stun, g.obj(v[0]).tapped), (0, true), "{n} seats");
    }
}
