//! Push 4, lane alms: Alms Collector. Script in src/scripts/w4_c_alms.rs, the engine piece in
//! bolt-core/src/game/w4c_alms.rs. Helpers from w4_c_bugs47.rs.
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

const ALMS: &str = "Alms Collector";

/// Seat 0's main phase with every hand empty and an Alms Collector for each of `alms`.
fn table(n: usize, alms: &[usize]) -> Game {
    let mut g = multi(n);
    for &p in alms {
        put(&mut g, p, ALMS);
    }
    for p in 0..n {
        empty_hand(&mut g, p);
    }
    g
}

fn held(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

/// `(seat, cards)` in hand, nobody else any.
fn only(n: usize, cards: &[(usize, usize)]) -> Vec<usize> {
    let mut v = vec![0; n];
    for &(p, k) in cards {
        v[p] += k;
    }
    v
}

/// Seat 0 casts `name`, and everything resolves.
fn cast(g: &mut Game, name: &str) {
    supported(name);
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    settle(g);
}

/// On to seat 0's next first main phase: the hands are emptied in its upkeep, so they hold what its
/// draw step gave.
fn next_draw_step(g: &mut Game) {
    let turn = 3 + g.n_players() as u32;
    advance(g, |g| (g.turn, g.step) == (turn, Step::Upkeep));
    for p in 0..g.n_players() {
        empty_hand(g, p);
    }
}

#[test]
fn alms_collector_is_supported_with_flash() {
    supported(ALMS);
    let set = set("CMD").unwrap();
    assert!(set.defs[cid(ALMS)].keywords.has(Keywords::FLASH));
}

#[test]
fn nothing_looks_without_the_card() {
    let mut g = multi(2);
    assert!(!g.w4calms.on);
    put(&mut g, 1, ALMS);
    assert!(g.w4calms.on);
}

// ---- how many cards an instruction draws

#[test]
fn two_or_more_cards_become_one_each() {
    for n in [2, 4] {
        for (name, own, alms) in [
            ("Divination", 1, 1),
            ("Tidings", 1, 1), // four
            ("Opt", 1, 0),     // one card
        ] {
            let mut g = table(n, &[n - 1]);
            cast(&mut g, name);
            assert_eq!(held(&g), only(n, &[(0, own), (n - 1, alms)]), "{name}");
        }
        // Not its controller's own draws.
        let mut g = table(n, &[0]);
        cast(&mut g, "Divination");
        assert_eq!(held(&g), only(n, &[(0, 2)]));
    }
}

/// A Collector that lost its abilities, or left, does nothing.
#[test]
fn only_while_it_is_there() {
    let mut g = table(2, &[1]);
    let x = named(&g, 1, ALMS)[0];
    g.move_card(x, Zone::Graveyard);
    cast(&mut g, "Divination");
    assert_eq!(held(&g), [2, 0]);
}

/// "Each player draws two cards."
#[test]
fn each_player_draws() {
    let mut g = table(2, &[0, 1]);
    cast(&mut g, "Vision Skeins");
    assert_eq!(
        held(&g),
        [2, 2],
        "one of their own and one for the other's, each (ruling)"
    );
    let mut g = table(4, &[3]);
    cast(&mut g, "Vision Skeins");
    assert_eq!(held(&g), [1, 1, 1, 5]);
}

/// Two instructions to draw one card aren't one to draw two.
#[test]
fn two_single_draws_are_not_two_cards() {
    for n in [2, 4] {
        // Leader, Super-Genius: "If you would connive, instead you draw a card, then ... connives."
        supported("Leader, Super-Genius");
        supported("Ledger Shredder");
        let mut g = table(n, &[n - 1]);
        put(&mut g, 0, "Leader, Super-Genius");
        put(&mut g, 0, "Ledger Shredder");
        cast(&mut g, "Opt");
        assert_eq!(held(&g), only(n, &[(0, 1)]));
        cast(&mut g, "Grizzly Bears"); // the second spell: it connives
        assert_eq!(held(&g), only(n, &[(0, 1 + 2 - 1)]));
    }
}

/// Invoke Despair: "... they lose 2 life and you draw a card. Then repeat this process": one card each time.
#[test]
fn invoke_despair_draws_one_card_at_a_time() {
    for n in [2, 4] {
        let mut g = table(n, &[n - 1]);
        let collector = named(&g, n - 1, ALMS)[0];
        put(&mut g, n - 1, "Memnite"); // sacrificed in the Collector's place
        supported("Invoke Despair");
        let c = hand(&mut g, 0, "Invoke Despair");
        act(&mut g, Action::Cast(c));
        let before = life(&g)[n - 1];
        run(&mut g, |g| {
            let l = g.legal_actions();
            let target = Action::Target(Target::Player(n - 1));
            if l.contains(&target) {
                return target;
            }
            *l.iter().find(|&&a| a != Action::Pick(collector)).unwrap()
        });
        assert_eq!(g.obj(collector).zone, Zone::Battlefield);
        assert_eq!(life(&g)[n - 1], before - 4, "no enchantment, no planeswalker");
        assert_eq!(held(&g), only(n, &[(0, 2)]));
    }
}

/// Plays Braids's end step: seat 0 sacrifices its first permanent, and each opponent in `pays` one too.
fn braids(g: &mut Game, pays: &[usize]) {
    supported("Braids, Arisen Nightmare");
    put(g, 0, "Braids, Arisen Nightmare");
    advance(g, |g| g.step == Step::End);
    drive(
        g,
        settled,
        |_, _| false,
        |g| match (g.decision.as_ref(), g.pending) {
            (Some(Decision::BraidsOpponent { .. }), Pending::Decide(q)) if !pays.contains(&q) => Action::No,
            _ => willing(g),
        },
    );
}

/// Braids: "For each opponent who doesn't, that player loses 2 life and you draw a card": one
/// instruction to draw that many cards.
#[test]
fn braids_draws_for_all_opponents_at_once() {
    // One opponent who doesn't: one card.
    for (n, pays) in [(2, vec![]), (4, vec![1, 2])] {
        let mut g = table(n, &[n - 1]);
        braids(&mut g, &pays);
        assert_eq!(held(&g), only(n, &[(0, 1)]), "{n} seats");
    }
    // Two or three: the Collector applies, wherever in the round they are.
    for pays in [vec![], vec![1], vec![2], vec![3]] {
        let mut g = table(4, &[3]);
        let before = life(&g);
        braids(&mut g, &pays);
        assert_eq!(held(&g), only(4, &[(0, 1), (3, 1)]), "{pays:?} paid");
        for q in 1..4 {
            let loss = if pays.contains(&q) { 0 } else { 2 };
            assert_eq!(life(&g)[q], before[q] - loss);
        }
        // Without one, a card for each.
        let mut g = table(4, &[]);
        braids(&mut g, &pays);
        assert_eq!(held(&g), only(4, &[(0, 3 - pays.len())]), "{pays:?} paid");
    }
}

/// A player leaves in the middle of Braids's round.
#[test]
fn braids_goes_on_as_a_player_leaves() {
    supported("Braids, Arisen Nightmare");
    for (gone, own) in [(2, 2), (0, 0)] {
        let mut g = table(4, &[]);
        put(&mut g, 0, "Braids, Arisen Nightmare");
        let before = life(&g);
        advance(&mut g, |g| matches!(g.decision, Some(Decision::BraidsSacrifice)));
        let a = willing(&g);
        act(&mut g, a);
        assert_eq!(g.pending, Pending::Decide(1));
        act(&mut g, Action::No);
        assert_eq!(g.pending, Pending::Decide(2));
        g.concede(gone);
        let mut asked = Vec::new();
        drive(
            &mut g,
            settled,
            |_, _| false,
            |g| {
                if let (Some(Decision::BraidsOpponent { .. }), Pending::Decide(q)) =
                    (g.decision.as_ref(), g.pending)
                {
                    asked.push(q);
                }
                Action::No
            },
        );
        // The players after the one who left are still asked, each once.
        let rest = if gone == 2 { vec![3] } else { vec![2, 3] };
        assert_eq!(asked, rest, "seat {gone} left");
        assert_eq!((life(&g)[1], life(&g)[3]), (before[1] - 2, before[3] - 2));
        assert_eq!(held(&g)[0], own, "seat {gone} left");
    }
}

// ---- other replacements

/// It applies before dredge is looked at: one draw is left to dredge.
#[test]
fn dredge_comes_after_it() {
    for n in [2, 4] {
        for how in LOAM {
            let mut g = table(n, &[n - 1]);
            let asked = cast_empty_handed(&mut g, "Divination", None, how, first);
            assert_eq!(asked, questions(how, 1), "{how:?}");
            // The card drawn, or Loam.
            assert_eq!(held(&g), only(n, &[(0, 1), (n - 1, 1)]), "{how:?}");
        }
    }
}

/// The Collector's controller may dredge the card it gives.
#[test]
fn its_controller_may_dredge() {
    let mut g = table(2, &[1]);
    let life_from_the_loam = loam(&mut g, 1);
    let c = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(c));
    let asked = drive(&mut g, settled, |_, _| true, first);
    assert_eq!(asked, [0, 1]);
    assert_eq!(held(&g), [1, 1]);
    assert_eq!(g.obj(life_from_the_loam).zone, Zone::Hand);
}

#[test]
fn notion_thief_takes_the_card_left() {
    for n in [2, 4] {
        let mut g = table(n, &[n - 1]);
        put(&mut g, n - 1, "Notion Thief");
        cast(&mut g, "Divination");
        assert_eq!(held(&g), only(n, &[(n - 1, 2)]));
        // Two draws stolen one by one are two times "you draw a card".
        let mut g = table(n, &[0]);
        put(&mut g, n - 1, "Notion Thief");
        cast(&mut g, "Divination");
        assert_eq!(held(&g), only(n, &[(n - 1, 2)]));
    }
}

#[test]
fn it_applies_under_narset_too() {
    supported("Narset, Parter of Veils");
    for n in [2, 4] {
        let mut g = table(n, &[n - 1]);
        put(&mut g, n - 1, "Narset, Parter of Veils");
        assert!(g.draws_this_turn[0] >= 1, "the draw step's");
        // The instruction is replaced before the single draws are looked at (CR 121.2a, 121.2b): the
        // Collector's controller draws, and seat 0 can't.
        cast(&mut g, "Divination");
        assert_eq!(held(&g), only(n, &[(n - 1, 1)]));
        // Told to draw one card, seat 0 just can't.
        cast(&mut g, "Opt");
        assert_eq!(held(&g), only(n, &[(n - 1, 1)]));
    }
}

/// What a doubler makes of one card is "draw two cards"; after the Collector, a doubler may still
/// double the card left, and the Collector doesn't apply again (CR 614.5).
#[test]
fn doublers() {
    let (tr, archive, teferi) = (
        "Thought Reflection",
        "Alhammarret's Archive",
        "Teferi's Ageless Insight",
    );
    for n in [2, 4] {
        for (doublers, name, own) in [
            (vec![tr], "Opt", 1),
            (vec![archive], "Opt", 1),
            (vec![tr], "Divination", 2),
            (vec![archive], "Divination", 2),
            (vec![archive, teferi], "Opt", 2),
            (vec![tr, tr], "Opt", 2),
            (vec![tr, archive], "Opt", 2),
            (vec![tr, archive], "Divination", 4),
        ] {
            let mut g = table(n, &[n - 1]);
            for d in &doublers {
                supported(d);
                put(&mut g, 0, d);
            }
            cast(&mut g, name);
            assert_eq!(held(&g), only(n, &[(0, own), (n - 1, 1)]), "{doublers:?}, {name}");
        }
        // The Collector's controller doubles the card it gives.
        let mut g = table(n, &[n - 1]);
        put(&mut g, n - 1, tr);
        cast(&mut g, "Divination");
        assert_eq!(held(&g), only(n, &[(0, 1), (n - 1, 2)]));
    }
}

/// The merge of lanes gaps6 and bugs2: without a Collector, both doublers make four of one card, also
/// when each draw waits for dredge.
#[test]
fn thought_reflection_and_the_archive_without_a_collector() {
    for n in [2, 4] {
        for how in [None, Some(false)] {
            let mut g = table(n, &[]);
            put(&mut g, 0, "Thought Reflection");
            put(&mut g, 0, "Alhammarret's Archive");
            cast_empty_handed(&mut g, "Opt", None, how, first);
            assert_eq!(held(&g), only(n, &[(0, 4)]), "{how:?}");
        }
    }
}

// ---- the draw step

#[test]
fn a_doubled_draw_step() {
    let (tr, thief) = ("Thought Reflection", "Notion Thief");
    for n in [2, 4] {
        for (reflections, stolen, own, alms) in [
            (0, false, 1, 0),
            (1, false, 1, 1),
            (2, false, 2, 1),
            // The first card of the draw step isn't the Thief's.
            (1, true, 1, 1),
            (2, true, 1, 2),
        ] {
            let mut g = table(n, &[n - 1]);
            for _ in 0..reflections {
                put(&mut g, 0, tr);
            }
            if stolen {
                put(&mut g, n - 1, thief);
            }
            next_draw_step(&mut g);
            turn_of(&mut g, 3 + n as u32, 0);
            let want = only(n, &[(0, own), (n - 1, alms)]);
            assert_eq!(held(&g), want, "{reflections} doublers, {stolen}");
        }
    }
}

/// What triggers in the draw step does so once, after the draws.
#[test]
fn the_draw_step_goes_on_after_the_draws() {
    supported("Howling Mine");
    for n in [2, 4] {
        for how in LOAM {
            let mut g = table(n, &[n - 1]);
            put(&mut g, 0, "Thought Reflection");
            put(&mut g, 0, "Howling Mine"); // "draws an additional card": doubled too
            next_draw_step(&mut g);
            if how.is_some() {
                loam(&mut g, 0);
            }
            let turn = 3 + n as u32;
            let main = |g: &Game| (g.turn, g.step) == (turn, Step::Main1) && settled(g);
            drive(&mut g, main, |_, i| how == Some(true) && i == 0, first);
            // The whole first draw is dredged: nothing is left to double.
            let alms = if how == Some(true) { 1 } else { 2 };
            assert_eq!(held(&g), only(n, &[(0, 2), (n - 1, alms)]), "{how:?}");
        }
    }
}

// ---- several Collectors

#[test]
fn the_drawing_player_chooses_between_two_controllers() {
    for doubled in [false, true] {
        for chosen in [1, 2] {
            let mut g = table(4, &[1, 2]);
            if doubled {
                put(&mut g, 0, "Thought Reflection");
            }
            let pick = named(&g, chosen, ALMS)[0];
            let both = [1, 2].map(|p| Action::Pick(named(&g, p, ALMS)[0]));
            let c = hand(&mut g, 0, "Divination");
            act(&mut g, Action::Cast(c));
            let mut asked = 0;
            drive(
                &mut g,
                settled,
                |_, _| false,
                |g| {
                    asked += 1;
                    assert_eq!(g.pending, Pending::Decide(0));
                    assert_eq!(g.legal_actions(), both);
                    Action::Pick(pick)
                },
            );
            assert_eq!(asked, 1);
            // Doubled, the card left is two again, and the other Collector applies to those.
            let other = usize::from(doubled);
            assert_eq!(held(&g), only(4, &[(0, 1), (chosen, 1), (3 - chosen, other)]));
        }
    }
}

#[test]
fn two_collectors_of_one_player() {
    for n in [2, 4] {
        let mut g = table(n, &[n - 1, n - 1]);
        cast(&mut g, "Divination");
        assert_eq!(
            held(&g),
            only(n, &[(0, 1), (n - 1, 1)]),
            "the second sees one card"
        );
        let mut g = table(n, &[n - 1, n - 1]);
        put(&mut g, 0, "Thought Reflection");
        cast(&mut g, "Divination");
        assert_eq!(held(&g), only(n, &[(0, 1), (n - 1, 2)]), "each applies once");
    }
}

// ---- what comes after the draws

/// "Draw three cards, then put two cards from your hand on top of your library."
#[test]
fn brainstorm_puts_back_after_the_one_card() {
    for n in [2, 4] {
        let mut g = table(n, &[n - 1]);
        for _ in 0..2 {
            hand(&mut g, 0, "Plains");
        }
        let library = g.players[0].library.len();
        cast(&mut g, "Brainstorm");
        assert_eq!(held(&g), only(n, &[(0, 1), (n - 1, 1)]));
        assert_eq!(g.players[0].library.len(), library - 1 + 2);
    }
}

// ---- a player leaves the game

/// Plays on until seat `p` is asked something.
fn until_asked(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::Decide(p) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Both players whose Collectors are offered leave: there's nothing to choose, and nothing replaces.
#[test]
fn the_offered_collectors_leave() {
    for gone in [vec![1], vec![1, 2]] {
        let mut g = table(4, &[1, 2]);
        let left = named(&g, 2, ALMS)[0];
        let c = hand(&mut g, 0, "Divination");
        act(&mut g, Action::Cast(c));
        until_asked(&mut g, 0);
        for &q in &gone {
            g.concede(q);
        }
        let (only_one, hands) = if gone.len() == 1 {
            (Action::Pick(left), (1, 1))
        } else {
            (Action::No, (2, 0))
        };
        assert_eq!(g.legal_actions(), [only_one]);
        act(&mut g, only_one);
        settle(&mut g);
        assert_eq!((held(&g)[0], held(&g)[2]), hands, "{gone:?} left");
    }
}

/// A player who left draws nothing, so nothing of theirs is replaced.
#[test]
fn draws_of_a_player_who_left_are_not_replaced() {
    let mut g = table(4, &[3]);
    loam(&mut g, 0);
    let c = hand(&mut g, 0, "Vision Skeins");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g, 0);
    g.concede(2);
    act(&mut g, Action::No); // no dredge
    settle(&mut g);
    let h = held(&g);
    // Seat 3's own two, and one for each of seats 0 and 1.
    assert_eq!((h[0], h[1], h[3]), (1, 1, 4));
}

/// The player asked about the last waiting draw leaves: later draws are counted as ever.
#[test]
fn it_goes_on_after_a_player_left_at_a_draw() {
    let mut g = table(4, &[1]);
    loam(&mut g, 3);
    let c = hand(&mut g, 0, "Vision Skeins");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g, 3);
    g.concede(3);
    settle(&mut g);
    let h = held(&g);
    assert_eq!((h[0], h[1], h[2]), (1, 5, 1));
    cast(&mut g, "Divination");
    let h = held(&g);
    assert_eq!((h[0], h[1], h[2]), (2, 6, 1));
}

/// The Collector's controller leaves while asked in another player's draw step: the step goes on.
#[test]
fn the_draw_step_goes_on_as_its_controller_leaves() {
    let mut g = table(4, &[3]);
    put(&mut g, 0, "Thought Reflection");
    put(&mut g, 0, "Howling Mine");
    next_draw_step(&mut g);
    loam(&mut g, 3);
    until_asked(&mut g, 3);
    assert_eq!((g.step, held(&g)[0]), (Step::Draw, 1));
    g.concede(3);
    assert!(!g.w4calms.step);
    turn_of(&mut g, 7, 0);
    assert_eq!(held(&g)[0], 1 + 2, "Howling Mine's card, doubled");
    cast(&mut g, "Divination");
    assert_eq!(held(&g)[0], 3 + 4);
}

/// The active player leaves while asked in their draw step: the turn goes on, and later draws are fine.
#[test]
fn the_active_player_leaves_in_their_draw_step() {
    let mut g = table(4, &[3]);
    put(&mut g, 1, "Thought Reflection");
    advance(&mut g, |g| (g.turn, g.step) == (4, Step::Upkeep));
    loam(&mut g, 1);
    until_asked(&mut g, 1);
    assert_eq!(g.step, Step::Draw);
    g.concede(1);
    assert!(!g.w4calms.step);
    turn_of(&mut g, 5, 2);
    for p in [0, 2, 3] {
        empty_hand(&mut g, p);
    }
    let c = hand(&mut g, 2, "Divination");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    let h = held(&g);
    assert_eq!((h[0], h[2], h[3]), (0, 1, 1));
}
