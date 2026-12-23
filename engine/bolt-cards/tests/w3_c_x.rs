//! Push 3 core, lane X: "you may sacrifice another creature or artifact" (bolt-core's game/w3c_x.rs) and
//! its cards (src/scripts/w3_c_x.rs). Helpers from lane S18's tests/w3_s18.rs.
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

#[test]
fn every_lane_c_x_card_is_supported() {
    // Parked, one line per card:
    // Hei Bai, Spirit of Balance: [needs:counters] its counters (of every kind) move to target creature you control as it leaves the battlefield; its sacrifice is ready
    // Reno and Rude: [needs:zone-cast] exile the damaged player's top card, and only after the sacrifice may you play it this turn, with mana of any type; its sacrifice is ready
    // Namazu Trader: [needs:choice] needs surveil order choice; its sacrifice is ready
    for &name in bolt_cards::scripts::W3_C_X_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

fn asking(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::W3cXMaySacrificeAnother { .. }))
}

/// Passes to the question, asked of player 0, and returns what it offers to sacrifice.
fn offered(g: &mut Game) -> Vec<ObjId> {
    advance(g, asking);
    assert_eq!(g.pending, Pending::Decide(0));
    let mut l = g.legal_actions();
    assert_eq!(l.pop(), Some(Action::No));
    let mut v: Vec<ObjId> = l
        .into_iter()
        .map(|a| match a {
            Action::Pick(x) => x,
            a => panic!("{a:?}"),
        })
        .collect();
    v.sort();
    v
}

/// Attacks player 1 with `c` alone; the trigger is on the stack or has asked nothing.
fn attack_with(g: &mut Game, c: ObjId) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, Action::Attack(c));
    act(g, Action::FinishAttacks);
}

/// The commander game's other permanents are lands: `c` attacks and you may sacrifice each of
/// `others`, exactly. Returns the game at that question.
fn attack_offers(name: &str, others: &[&str]) -> (Game, ObjId, Vec<ObjId>) {
    let mut g = game2();
    let c = put(&mut g, 0, name);
    let mut mine: Vec<ObjId> = others.iter().map(|o| put(&mut g, 0, o)).collect();
    put(&mut g, 0, "Hithlain Rope"); // can't be sacrificed
    put(&mut g, 1, "Sol Ring");
    put(&mut g, 1, "Grizzly Bears");
    attack_with(&mut g, c);
    let o = offered(&mut g);
    mine.sort();
    assert_eq!(o, mine, "{name}");
    (g, c, mine)
}

#[test]
fn automated_warfare_system_may_sacrifice_another_for_a_card() {
    let (g, c, others) = attack_offers("Automated Warfare System", &["Sol Ring", "Grizzly Bears"]);
    assert!(
        g.types_of(c).artifact && g.types_of(c).creature,
        "both types, never offered"
    );
    for a in [Action::No, Action::Pick(others[0]), Action::Pick(others[1])] {
        let mut g = g.clone();
        let n = hand_len(&g, 0);
        act(&mut g, a);
        settle(&mut g);
        let left = others
            .iter()
            .filter(|&&x| g.obj(x).zone == Zone::Battlefield)
            .count();
        let sacrificed = a != Action::No;
        assert_eq!(hand_len(&g, 0), n + sacrificed as usize, "{a:?}");
        assert_eq!(left, 2 - sacrificed as usize, "{a:?}");
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
        if let Action::Pick(x) = a {
            assert_eq!(g.obj(x).zone, Zone::Graveyard);
        }
    }
    // Alone: no question and no card.
    let mut g = game2();
    let c = put(&mut g, 0, "Automated Warfare System");
    attack_with(&mut g, c);
    let n = hand_len(&g, 0);
    assert_eq!(g.items.len(), 1, "it triggers anyway");
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

#[test]
fn beetle_headed_merchants_draw_and_grow_for_a_sacrifice() {
    let (g, c, others) = attack_offers("Beetle-Headed Merchants", &["Sol Ring", "Grizzly Bears"]);
    for (a, k) in [(Action::No, 0), (Action::Pick(others[0]), 1)] {
        let mut g = g.clone();
        let n = hand_len(&g, 0);
        act(&mut g, a);
        settle(&mut g);
        assert_eq!((hand_len(&g, 0), counters(&g, c)), (n + k, k as i32));
    }
    // Killed in response: still asked, about the others, and the card is still drawn.
    let mut g = game2();
    let c = put(&mut g, 0, "Beetle-Headed Merchants");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    attack_with(&mut g, c);
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(c)));
    assert_eq!(offered(&mut g), [bears]);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    let n = hand_len(&g, 0);
    act(&mut g, Action::Pick(bears));
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), counters(&g, c)), (n + 1, 0));
}

#[test]
fn swarm_culler_asks_when_it_becomes_tapped() {
    let (mut g, c, others) = attack_offers("Swarm Culler", &["Sol Ring"]);
    assert!(g.obj(c).tapped && g.keywords(c).has(Keywords::FLYING));
    let n = hand_len(&g, 0);
    let mut h = g.clone();
    act(&mut h, Action::No);
    settle(&mut h);
    assert_eq!(hand_len(&h, 0), n);
    act(&mut g, Action::Pick(others[0]));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(others[0]).zone, Zone::Graveyard);
}

#[test]
fn comet_crawler_gets_two_power_until_end_of_turn() {
    let (mut g, c, others) = attack_offers("Comet Crawler", &["Grizzly Bears"]);
    let mut h = g.clone();
    act(&mut h, Action::No);
    settle(&mut h);
    assert_eq!((h.power(c), h.toughness(c)), (2, 3));
    act(&mut g, Action::Pick(others[0]));
    settle(&mut g);
    assert_eq!((g.power(c), g.toughness(c)), (4, 3));
    turn_of(&mut g, 4, 1);
    assert_eq!((g.power(c), g.toughness(c)), (2, 3));
}

#[test]
fn khan_draws_two_for_a_sacrifice_from_hand_or_exile() {
    for from in [Zone::Hand, Zone::Exile] {
        for yes in [false, true] {
            let mut g = game2();
            let khan = g.add_card(0, cid("Khan, Vengeful Heart"), from);
            let theirs = g.add_card(1, cid("Khan, Vengeful Heart"), Zone::Exile);
            let ring = put(&mut g, 0, "Sol Ring");
            let l = g.legal_actions();
            assert!(l.contains(&Action::Cast(khan)), "{from:?}");
            assert!(!l.contains(&Action::Cast(theirs)), "only its owner may");
            act(&mut g, Action::Cast(khan));
            assert_eq!(offered(&mut g), [ring]);
            let n = hand_len(&g, 0);
            act(&mut g, if yes { Action::Pick(ring) } else { Action::No });
            settle(&mut g);
            assert_eq!(hand_len(&g, 0), n + if yes { 2 } else { 0 });
            assert_eq!(g.obj(khan).zone, Zone::Battlefield);
        }
    }
}

#[test]
fn sackville_bagginses_trade_for_a_treasure_and_drain_a_chosen_opponent_for_tokens() {
    let mut g = game_n(4);
    let strike = hand(&mut g, 0, "Strike It Rich");
    cast_with(&mut g, strike, first);
    let treasure = tokens(&g, 0, "Treasure")[0];
    let ring = put(&mut g, 0, "Sol Ring");
    let sack = hand(&mut g, 0, "The Sackville-Bagginses");
    act(&mut g, Action::Cast(sack));
    let mut want = vec![treasure, ring];
    want.sort();
    // The Treasure may have paid for them.
    assert_eq!(g.obj(treasure).zone, Zone::Battlefield, "lands pay first");
    assert_eq!(offered(&mut g), want);
    let n = hand_len(&g, 0);
    for (a, treasures, cards, drained) in [
        (Action::No, 1, 0, 0),
        (Action::Pick(ring), 2, 1, 0),
        (Action::Pick(treasure), 1, 1, 1),
    ] {
        let mut g = g.clone();
        act(&mut g, a);
        run(&mut g, pick(vec![Target::Player(2)]));
        assert_eq!(tokens(&g, 0, "Treasure").len(), treasures, "{a:?}");
        assert_eq!(hand_len(&g, 0), n + cards, "{a:?}");
        assert_eq!(life(&g), [40, 40, 40 - drained, 40], "{a:?}");
    }
}
