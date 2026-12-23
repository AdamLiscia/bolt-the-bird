//! Push 4, lane bugs47b: what reviews/bugs47.md found: more effects that go on after their draws, and
//! players who leave the game at a draw's question. Helpers from w4_c_bugs47.rs.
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
    Ability, Action, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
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

/// No dredge card (`None`: as without this lane), or Life from the Loam in the graveyard, declined
/// each time or dredged (dredge 3) for one draw.
const LOAM: [Option<bool>; 3] = [None, Some(false), Some(true)];

fn settled(g: &Game) -> bool {
    g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_))
}

/// Plays on until `done`: the `i`th dredge question asked of a seat goes to `dredge(seat, i)`
/// (whether to), any other to `other`. How often each seat was asked.
fn drive(
    g: &mut Game,
    done: impl Fn(&Game) -> bool,
    dredge: impl Fn(usize, usize) -> bool,
    mut other: impl FnMut(&Game) -> Action,
) -> Vec<usize> {
    let mut asked = vec![0; g.n_players()];
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match (g.pending, g.decision.as_ref()) {
            (Pending::Priority(_), _) => Action::PassPriority,
            (Pending::DeclareAttackers(_), _) => Action::FinishAttacks,
            (Pending::DeclareBlockers(_), _) => Action::FinishBlocks,
            (_, Some(&Decision::Dredge { player, .. })) => {
                asked[player] += 1;
                if dredge(player, asked[player] - 1) {
                    first(g)
                } else {
                    Action::No
                }
            }
            _ => other(g),
        };
        act(g, a);
    }
    asked
}

/// The first legal action that isn't "no".
fn willing(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter().copied().find(|&a| a != Action::No).unwrap_or(l[0])
}

/// `p`'s hand goes into their library.
fn empty_hand(g: &mut Game, p: usize) {
    for c in g.players[p].hand.clone() {
        g.move_card(c, Zone::Library);
    }
}

/// Puts `names` on top of `p`'s library, the last one on top.
fn on_top(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    names
        .iter()
        .map(|c| g.add_card(p, cid(c), Zone::Library))
        .collect()
}

fn loam(g: &mut Game, p: usize) -> ObjId {
    graveyard(g, p, "Life from the Loam")
}

/// Seat 0 with an empty hand, `top` on top of its library and `how`'s Loam casts `name` (`x`), which
/// resolves with everything it triggers. How often seat 0 was asked to dredge.
fn cast_empty_handed(
    g: &mut Game,
    name: &str,
    x: Option<u8>,
    how: Option<bool>,
    other: impl FnMut(&Game) -> Action,
) -> usize {
    supported(name);
    let c = hand(g, 0, name);
    if how.is_some() {
        loam(g, 0);
    }
    act(g, x.map_or(Action::Cast(c), |x| Action::CastX(c, x)));
    drive(g, settled, |_, i| how == Some(true) && i == 0, other)[0]
}

/// `n` draws are asked about once each; a dredged first one leaves no dredge card for the others.
fn questions(how: Option<bool>, n: usize) -> usize {
    match how {
        None => 0,
        Some(false) => n,
        Some(true) => 1,
    }
}

/// Seat `p` attacks seat `q` with `x`.
fn attack(g: &mut Game, p: usize, x: ObjId, q: usize) {
    while g.pending != Pending::DeclareAttackers(p) {
        act(g, Action::PassPriority);
    }
    let a = if g.n_players() > 2 {
        Action::AttackPlayer(x, q)
    } else {
        Action::Attack(x)
    };
    act(g, a);
    act(g, Action::FinishAttacks);
}

/// Plays on until seat `p` is asked something.
fn until_asked(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::Decide(p) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn held(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

/// Seat 0's main phase, every hand empty.
fn table(n: usize) -> Game {
    let mut g = multi(n);
    for p in 0..n {
        empty_hand(&mut g, p);
    }
    g
}

/// `a` if it's legal, or the first legal action.
fn or_first(g: &Game, a: Action) -> Action {
    if g.legal_actions().contains(&a) {
        a
    } else {
        first(g)
    }
}

// ---- a player leaves the game at a draw's question (more than two players)

/// Temple Bell: "Each player draws a card." Seat 1 leaves at its question: seats 2 and 3 still draw.
#[test]
fn the_others_draw_as_one_leaves_at_dredge() {
    for second in [false, true] {
        let mut g = table(4);
        let bell = put(&mut g, 0, "Temple Bell");
        loam(&mut g, 1);
        if second {
            loam(&mut g, 2);
        }
        act(&mut g, Action::Activate(bell, 0));
        until_asked(&mut g, 1);
        assert!(matches!(g.decision, Some(Decision::Dredge { .. })));
        g.concede(1);
        let asked = drive(&mut g, settled, |_, _| false, first);
        assert_eq!(asked, [0, 0, usize::from(second), 0]);
        let h = held(&g);
        assert_eq!((h[0], h[2], h[3]), (1, 1, 1));
    }
}

/// The same at Out of the Tombs' question.
#[test]
fn the_others_draw_as_one_leaves_at_out_of_the_tombs() {
    let mut g = table(4);
    let bell = put(&mut g, 0, "Temple Bell");
    put(&mut g, 1, "Out of the Tombs");
    graveyard(&mut g, 1, "Grizzly Bears");
    for c in g.players[1].library.clone() {
        g.move_card(c, Zone::Exile);
    }
    act(&mut g, Action::Activate(bell, 0));
    until_asked(&mut g, 1);
    g.concede(1);
    settle(&mut g);
    let h = held(&g);
    assert_eq!((h[0], h[2], h[3]), (1, 1, 1));
}

/// The same as seat 1 chooses between two Notion Thieves: the three draws left all happen, whoever gets
/// the cards.
#[test]
fn the_others_draw_as_one_leaves_at_two_notion_thieves() {
    let mut g = table(4);
    let bell = put(&mut g, 0, "Temple Bell");
    put(&mut g, 2, "Notion Thief");
    put(&mut g, 3, "Notion Thief");
    act(&mut g, Action::Activate(bell, 0));
    until_asked(&mut g, 1);
    assert!(matches!(g.decision, Some(Decision::MaNotionThief { .. })));
    g.concede(1);
    settle(&mut g);
    assert_eq!(held(&g).iter().sum::<usize>(), 3);
}

/// Struggle for Project Purity: seat 0 draws for the cards of seats 2 and 3.
#[test]
fn struggle_for_project_purity_goes_on_as_one_leaves() {
    supported("Struggle for Project Purity");
    let mut g = table(4);
    let c = hand(&mut g, 0, "Struggle for Project Purity");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| or_first(g, Action::Mode(0))); // Brotherhood
    advance(&mut g, |g| g.turn == 6 && g.step == Step::End);
    loam(&mut g, 1);
    let before = held(&g);
    until_asked(&mut g, 1);
    assert_eq!((g.turn, g.step), (7, Step::Upkeep));
    g.concede(1);
    drive(&mut g, settled, |_, _| false, first);
    let h = held(&g);
    assert_eq!((h[0], h[2]), (before[0] + 2, before[2] + 1));
}
// ---- Altar of the Wretched: "draw X cards, then mill X cards" ----

const ALTAR: &str = "Altar of the Wretched // Wretched Bonemass";

#[test]
fn altar_of_the_wretched_mills_after_the_draws() {
    for n in [2, 4] {
        for how in LOAM {
            let mut g = table(n);
            let bears = put(&mut g, 0, "Grizzly Bears"); // X is 2
            let top = on_top(&mut g, 0, &["Plains", "Island", "Swamp", "Forest"]);
            let sacrifice = |g: &Game| or_first(g, Action::Pick(bears));
            let asked = cast_empty_handed(&mut g, ALTAR, None, how, sacrifice);
            assert_eq!(g.obj(bears).zone, Zone::Graveyard);
            assert_eq!(asked, questions(how, 2));
            let zones: Vec<Zone> = top.iter().rev().map(|&c| g.obj(c).zone).collect();
            let (h, y) = (Zone::Hand, Zone::Graveyard);
            let want = if how == Some(true) {
                [y, y, y, h] // three dredged away, one drawn
            } else {
                [h, h, y, y]
            };
            assert_eq!(zones, want, "{n} seats, {how:?}");
        }
    }
}

/// An opponent's Alms Collector makes the draws wait too: one card drawn, two milled.
#[test]
fn altar_of_the_wretched_with_an_alms_collector() {
    for n in [2, 4] {
        let mut g = table(n);
        put(&mut g, n - 1, "Alms Collector");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let top = on_top(&mut g, 0, &["Plains", "Island", "Swamp", "Forest"]);
        let sacrifice = |g: &Game| or_first(g, Action::Pick(bears));
        cast_empty_handed(&mut g, ALTAR, None, None, sacrifice);
        let zones: Vec<Zone> = top.iter().rev().map(|&c| g.obj(c).zone).collect();
        let want = [Zone::Hand, Zone::Graveyard, Zone::Graveyard, Zone::Library];
        assert_eq!(zones, want, "{n} seats");
        assert_eq!(held(&g)[n - 1], 1);
    }
}
// ---- Trade Route Envoy: "If you don't draw a card this way, put a +1/+1 counter on this creature." ----

/// Seat 0 controls a creature with a counter and casts the Envoy: its counters.
fn envoy(g: &mut Game, how: Option<bool>) -> (usize, i32) {
    let bears = put(g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].counters = 1;
    let asked = cast_empty_handed(g, "Trade Route Envoy", None, how, first);
    let x = named(g, 0, "Trade Route Envoy")[0];
    (asked, g.obj(x).counters)
}

#[test]
fn trade_route_envoy_gets_its_counter_when_no_card_is_drawn() {
    for n in [2, 4] {
        for how in LOAM {
            let mut g = table(n);
            let dredged = i32::from(how == Some(true));
            assert_eq!(
                envoy(&mut g, how),
                (questions(how, 1), dredged),
                "{n} seats, {how:?}"
            );
            assert_eq!(held(&g)[0], 1);
        }
        // Narset stops the draw (seat 0 has drawn a card this turn); Notion Thief takes it.
        for (name, taken) in [("Narset, Parter of Veils", 0), ("Notion Thief", 1)] {
            supported(name);
            let mut g = table(n);
            assert!(g.draws_this_turn[0] >= 1);
            put(&mut g, n - 1, name);
            assert_eq!(envoy(&mut g, None), (0, 1), "{n} seats, {name}");
            assert_eq!((held(&g)[0], held(&g)[n - 1]), (0, taken), "{n} seats, {name}");
        }
    }
    // Two Notion Thieves: the draw waits for seat 0's choice.
    let mut g = table(4);
    put(&mut g, 2, "Notion Thief");
    put(&mut g, 3, "Notion Thief");
    assert_eq!(envoy(&mut g, None), (0, 1));
    assert_eq!(held(&g).iter().sum::<usize>(), 1);
}
// ---- Mr. Foxglove: "If you didn't draw cards this way, you may put a creature card from your hand ..." ----

#[test]
fn mr_foxglove_offers_a_creature_when_no_card_is_drawn() {
    supported("Mr. Foxglove");
    let cases = LOAM.map(|how| (how, None));
    let others = ["Narset, Parter of Veils", "Notion Thief"].map(|name| (None, Some(name)));
    for n in [2, 4] {
        for &(how, theirs) in cases.iter().chain(&others) {
            let q = n - 1;
            let mut g = table(n);
            let fox = put(&mut g, 0, "Mr. Foxglove");
            if let Some(name) = theirs {
                put(&mut g, q, name);
            }
            // One card more in the defending player's hand: one draw.
            let bears = hand(&mut g, 0, "Grizzly Bears");
            for _ in 0..2 {
                hand(&mut g, q, "Plains");
            }
            if how.is_some() {
                loam(&mut g, 0);
            }
            attack(&mut g, 0, fox, q);
            let asked = drive(&mut g, settled, |_, _| how == Some(true), willing);
            assert_eq!(asked[0], questions(how, 1));
            let drew = how != Some(true) && theirs.is_none();
            let zone = if drew { Zone::Hand } else { Zone::Battlefield };
            assert_eq!(g.obj(bears).zone, zone, "{n} seats, {how:?}, {theirs:?}");
        }
    }
}
// ---- Kwain: "Each player may draw a card, then each player who drew a card this way gains 1 life." ----

/// Seat 0 activates Kwain; every player says yes and dredges if `dredge`. Who gained how much.
fn kwain(g: &mut Game, dredge: bool) -> Vec<i32> {
    let kwain = named(g, 0, "Kwain, Itinerant Meddler")[0];
    let before = life(g);
    act(g, Action::Activate(kwain, 0));
    drive(g, settled, |_, _| dredge, willing);
    life(g).iter().zip(before).map(|(now, b)| now - b).collect()
}

#[test]
fn kwain_gives_life_only_to_those_who_drew() {
    supported("Kwain, Itinerant Meddler");
    for n in [2, 4] {
        for how in LOAM {
            let mut g = table(n);
            put(&mut g, 0, "Kwain, Itinerant Meddler");
            if how.is_some() {
                loam(&mut g, 1);
            }
            let mut want = vec![1; n];
            if how == Some(true) {
                want[1] = 0;
            }
            assert_eq!(kwain(&mut g, how == Some(true)), want, "{n} seats, {how:?}");
            assert_eq!(held(&g), vec![1; n]);
        }
        // Narset: seat 0 has drawn a card this turn, the others haven't.
        let mut g = table(n);
        put(&mut g, 0, "Kwain, Itinerant Meddler");
        put(&mut g, 1, "Narset, Parter of Veils");
        let mut want = vec![1; n];
        want[0] = 0;
        assert_eq!(kwain(&mut g, false), want, "{n} seats");
    }
}

/// Seat 1 leaves at its own question, or seat 2 while seat 1 is asked about dredge: the rest are asked.
#[test]
fn kwain_asks_the_others_as_a_player_leaves() {
    for gone in [1, 2] {
        let mut g = table(4);
        let kwain = put(&mut g, 0, "Kwain, Itinerant Meddler");
        if gone == 2 {
            loam(&mut g, 1);
        }
        let before = life(&g);
        act(&mut g, Action::Activate(kwain, 0));
        while g.pending != Pending::Decide(1) {
            let a = if g.pending == Pending::Decide(0) {
                Action::Yes
            } else {
                Action::PassPriority
            };
            act(&mut g, a);
        }
        if gone == 2 {
            act(&mut g, Action::Yes);
            assert!(matches!(g.decision, Some(Decision::Dredge { player: 1, .. })));
        }
        g.concede(gone);
        drive(&mut g, settled, |_, _| false, willing);
        for q in (0..4).filter(|&q| q != gone) {
            assert_eq!(
                (held(&g)[q], life(&g)[q] - before[q]),
                (1, 1),
                "seat {gone} left, seat {q}"
            );
        }
    }
}
// ---- Betor, Kin to All: "draw a card. Then if creatures you control have total toughness 20 or greater" ----

/// Body of Knowledge's toughness is the number of cards in hand: 7 + 12, and 20 with the card drawn.
#[test]
fn betor_counts_toughness_after_the_draw() {
    supported("Betor, Kin to All");
    supported("Body of Knowledge");
    for n in [2, 4] {
        for how in LOAM {
            let mut g = table(n);
            put(&mut g, 0, "Betor, Kin to All");
            let body = put(&mut g, 0, "Body of Knowledge");
            for _ in 0..12 {
                hand(&mut g, 0, "Plains");
            }
            if how.is_some() {
                loam(&mut g, 0);
            }
            g.objects[body.0 as usize].tapped = true;
            advance(&mut g, |g| g.step == Step::End);
            assert!(g.obj(body).tapped);
            let asked = drive(&mut g, settled, |_, _| how == Some(true), first);
            assert_eq!(asked[0], questions(how, 1));
            assert_eq!(held(&g)[0], 13);
            assert!(!g.obj(body).tapped, "{n} seats, {how:?}");
        }
    }
}

/// Out of the Tombs returns a creature instead of the draw: 7 + 12, and 21 with it.
#[test]
fn betor_counts_the_creature_out_of_the_tombs_returned() {
    supported("Out of the Tombs");
    for n in [2, 4] {
        let mut g = table(n);
        put(&mut g, 0, "Betor, Kin to All");
        put(&mut g, 0, "Out of the Tombs");
        let bears: Vec<ObjId> = (0..6).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        let back = graveyard(&mut g, 0, "Grizzly Bears");
        g.objects[bears[0].0 as usize].tapped = true;
        for c in g.players[0].library.clone() {
            g.move_card(c, Zone::Exile);
        }
        advance(&mut g, |g| g.step == Step::End);
        drive(&mut g, settled, |_, _| false, first);
        assert_eq!(g.obj(back).zone, Zone::Battlefield);
        assert!(!g.obj(bears[0]).tapped, "{n} seats");
    }
}
