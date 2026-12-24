//! Push 4, lane bugs47: effects that read a hand, or count the cards drawn, right after their draws,
//! while a draw may still wait for a question (dredge). Helpers from w4_c_bugs2.rs.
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

/// The first of `want` that's legal now, else the first legal action.
fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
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

// ---- Fevered Visions ----

/// "If the player is your opponent and has four or more cards in hand": after the draw.
#[test]
fn fevered_visions_counts_the_card_drawn() {
    supported("Fevered Visions");
    for n in [2, 4] {
        for how in LOAM {
            for (cards, damage) in [(2, 0), (3, 2)] {
                let mut g = multi(n);
                put(&mut g, 0, "Fevered Visions");
                let q = n - 1;
                turn_of(&mut g, 3 + q as u32, q);
                empty_hand(&mut g, q);
                for _ in 0..cards {
                    hand(&mut g, q, "Plains");
                }
                if how.is_some() {
                    loam(&mut g, q);
                }
                let before = life(&g)[q];
                advance(&mut g, |g| g.step == Step::End);
                let asked = drive(&mut g, settled, |_, _| how == Some(true), first);
                // Loam returned to the hand counts as well.
                assert_eq!(g.players[q].hand.len(), cards + 1, "{n} seats, {how:?}");
                assert_eq!(before - life(&g)[q], damage, "{n} seats, {how:?}, {cards} cards");
                assert_eq!(asked[q], questions(how, 1));
            }
        }
    }
}

// ---- Sylvan Library ----

/// "Choose two cards in your hand drawn this turn": the two just drawn are among them.
#[test]
fn sylvan_library_wants_two_cards_after_the_draws() {
    supported("Sylvan Library");
    for n in [2, 4] {
        for how in LOAM {
            let mut g = multi(n);
            put(&mut g, 0, "Sylvan Library");
            advance(&mut g, |g| g.turn == 3 + n as u32 && g.step == Step::Upkeep);
            if how.is_some() {
                loam(&mut g, 0);
            }
            let (cards, before) = (g.players[0].hand.len(), life(&g)[0]);
            // The draw step's draw, then the two: `Some(true)` dredges the first of those two.
            let asked = drive(
                &mut g,
                |g| g.step == Step::Main1,
                |_, i| how == Some(true) && i == 1,
                willing,
            );
            assert_eq!(
                before - life(&g)[0],
                8,
                "{n} seats, {how:?}: 4 life for each of two"
            );
            assert_eq!(g.players[0].hand.len(), cards + 3, "{n} seats, {how:?}");
            let want = [0, 3, 2][how.map_or(0, |d| 1 + usize::from(d))];
            assert_eq!(asked[0], want, "{n} seats, {how:?}");
        }
    }
}

// ---- Khorvath's Fury ----

/// The foes' hands are counted after the friends' draws, some of which a foe's Notion Thief takes.
#[test]
fn khorvaths_fury_counts_the_foes_hands_after_the_draws() {
    supported("Khorvath's Fury");
    supported("Notion Thief");
    for n in [2, 4] {
        for how in LOAM {
            let mut g = multi(n);
            put(&mut g, 1, "Notion Thief");
            empty_hand(&mut g, 0);
            for _ in 0..2 {
                hand(&mut g, 0, "Plains");
            }
            if how.is_some() {
                loam(&mut g, 0);
            }
            let c = hand(&mut g, 0, "Khorvath's Fury");
            act(&mut g, Action::Cast(c));
            let held: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
            let asked = drive(
                &mut g,
                settled,
                |_, i| how == Some(true) && i == 0,
                |g: &Game| match g.decision {
                    // Seats 0 and 2 are friends, 1 and 3 foes.
                    Some(Decision::LpPbAsk { player, .. }) if player % 2 == 0 => Action::Yes,
                    Some(Decision::LpPbAsk { .. }) => Action::No,
                    _ => first(g),
                },
            );
            // Each friend draws one more than they discarded; the Thief's controller gets the cards.
            let mut taken = if how == Some(true) { 2 } else { 3 };
            if n == 4 {
                taken += held[2] + 1;
            }
            assert_eq!(g.players[1].hand.len(), held[1] + taken, "{n} seats, {how:?}");
            for q in (1..n).step_by(2) {
                let cards = g.players[q].hand.len() as i32;
                assert_eq!(life(&g)[q], 40 - cards, "{n} seats, {how:?}, seat {q}");
            }
            assert_eq!(life(&g)[0], 40);
            assert_eq!(asked[0], questions(how, 3));
        }
    }
}

// ---- Connive ----

#[test]
fn conniving_with_an_empty_hand_discards_the_card_drawn() {
    for n in [2, 4] {
        for how in LOAM {
            let mut g = multi(n);
            empty_hand(&mut g, 0);
            let bears = on_top(&mut g, 0, &["Grizzly Bears"])[0];
            let asked = cast_empty_handed(&mut g, "Red Room Recruit", None, how, first);
            let x = named(&g, 0, "Red Room Recruit")[0];
            assert_eq!(asked, questions(how, 1));
            // Drawn and discarded, or milled and Loam discarded: a nonland card either way.
            assert_eq!(g.obj(bears).zone, Zone::Graveyard, "{n} seats, {how:?}");
            assert_eq!(g.obj(x).counters, 1, "{n} seats, {how:?}");
            assert!(g.players[0].hand.is_empty(), "{n} seats, {how:?}");
        }
    }
}

/// Leader, Super-Genius: "instead you draw a card, then that creature connives": both draws may wait.
#[test]
fn a_connive_with_leaders_extra_draw_discards_after_both() {
    supported("Leader, Super-Genius");
    supported("Iron Monger, Sadistic Tycoon");
    for n in [2, 4] {
        for how in LOAM {
            let mut g = multi(n);
            put(&mut g, 0, "Leader, Super-Genius");
            // "Whenever a creature you control connives, put a +1/+1 counter on each Villain you control."
            let monger = put(&mut g, 0, "Iron Monger, Sadistic Tycoon");
            empty_hand(&mut g, 0);
            let asked = cast_empty_handed(&mut g, "Red Room Recruit", None, how, first);
            assert_eq!(asked, questions(how, 2), "{n} seats, {how:?}");
            assert_eq!(
                g.players[0].hand.len(),
                1,
                "{n} seats, {how:?}: two cards, one discarded"
            );
            assert_eq!(g.obj(monger).counters, 1, "{n} seats, {how:?}: it connived once");
        }
    }
}

// ---- Cards put back, discarded or put onto the battlefield after the draws ----

#[test]
fn brainstorm_puts_two_back_after_the_draws() {
    for n in [2, 4] {
        for how in LOAM {
            let mut g = multi(n);
            empty_hand(&mut g, 0);
            let asked = cast_empty_handed(&mut g, "Brainstorm", None, how, first);
            assert_eq!(asked, questions(how, 3));
            assert_eq!(g.players[0].hand.len(), 1, "{n} seats, {how:?}");
        }
    }
}

#[test]
fn enter_the_infinite_puts_a_card_back_after_the_draws() {
    for n in [2, 4] {
        for how in [None, Some(false)] {
            let mut g = multi(n);
            empty_hand(&mut g, 0);
            let rest = g.players[0].library[5..].to_vec();
            for c in rest {
                g.move_card(c, Zone::Exile);
            }
            let asked = cast_empty_handed(&mut g, "Enter the Infinite", None, how, first);
            assert_eq!(asked, questions(how, 5));
            let p = &g.players[0];
            assert_eq!((p.hand.len(), p.library.len()), (4, 1), "{n} seats, {how:?}");
        }
    }
}

#[test]
fn breakthrough_discards_down_to_x_after_the_draws() {
    for n in [2, 4] {
        for how in LOAM {
            let mut g = multi(n);
            empty_hand(&mut g, 0);
            let asked = cast_empty_handed(&mut g, "Breakthrough", Some(1), how, first);
            assert_eq!(asked, questions(how, 4));
            assert_eq!(g.players[0].hand.len(), 1, "{n} seats, {how:?}");
        }
    }
}

#[test]
fn mind_into_matter_offers_a_card_it_drew() {
    for n in [2, 4] {
        for how in LOAM {
            let mut g = multi(n);
            empty_hand(&mut g, 0);
            let bears = on_top(&mut g, 0, &["Grizzly Bears"])[0];
            let pick = want(vec![Action::Pick(bears)]);
            let asked = cast_empty_handed(&mut g, "Mind into Matter", Some(2), how, pick);
            assert_eq!(asked, questions(how, 2));
            let zone = if how == Some(true) {
                Zone::Graveyard // milled
            } else {
                Zone::Battlefield
            };
            assert_eq!(g.obj(bears).zone, zone, "{n} seats, {how:?}");
        }
    }
}

#[test]
fn cultivator_colossus_repeats_with_a_land_it_drew() {
    for n in [2, 4] {
        for how in LOAM {
            let mut g = multi(n);
            empty_hand(&mut g, 0);
            let held = hand(&mut g, 0, "Plains");
            let top = on_top(&mut g, 0, &["Grizzly Bears", "Plains"]);
            let asked = cast_empty_handed(&mut g, "Cultivator Colossus", None, how, willing);
            assert_eq!(asked, questions(how, 2));
            assert_eq!(g.obj(held).zone, Zone::Battlefield);
            let zones = (g.obj(top[1]).zone, g.obj(top[0]).zone);
            let want = if how == Some(true) {
                (Zone::Graveyard, Zone::Graveyard) // milled: Loam is no land, so it ends
            } else {
                (Zone::Battlefield, Zone::Hand)
            };
            assert_eq!(zones, want, "{n} seats, {how:?}");
        }
    }
}

#[test]
fn the_gitrog_puts_lands_it_drew() {
    supported("The Gitrog, Ravenous Ride");
    for n in [2, 4] {
        for how in LOAM {
            let mut g = multi(n);
            let gitrog = put(&mut g, 0, "The Gitrog, Ravenous Ride");
            let rider = put(&mut g, 0, "Reclamation Sage"); // power 2
            act(&mut g, Action::ActivateWith(gitrog, 0, rider));
            settle(&mut g);
            attack(&mut g, 0, gitrog, 1);
            drive(
                &mut g,
                |g| matches!(g.decision, Some(Decision::SacrificeSaddler { .. })),
                |_, _| false,
                first,
            );
            empty_hand(&mut g, 0);
            if how.is_some() {
                loam(&mut g, 0);
            }
            on_top(&mut g, 0, &["Plains"; 5]);
            let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
            let before = lands(&g);
            act(&mut g, Action::Pick(rider));
            let asked = drive(
                &mut g,
                settled,
                |_, i| how == Some(true) && i == 0,
                |g: &Game| {
                    // The most lands offered.
                    let l = g.legal_actions();
                    match l.last() {
                        Some(&a @ Action::Amount(_)) => a,
                        _ => willing(g),
                    }
                },
            );
            assert_eq!(asked[0], questions(how, 2));
            let put = if how == Some(true) { 1 } else { 2 };
            assert_eq!(lands(&g) - before, put, "{n} seats, {how:?}");
        }
    }
}

#[test]
fn pendant_of_prosperitys_owner_may_put_the_land_they_drew() {
    supported("Pendant of Prosperity");
    for n in [2, 4] {
        for how in LOAM {
            let mut g = multi(n);
            let pendant = put(&mut g, 0, "Pendant of Prosperity");
            g.objects[pendant.0 as usize].controller = 1;
            while g.pending != Pending::Priority(1) {
                act(&mut g, Action::PassPriority);
            }
            empty_hand(&mut g, 0);
            let land = on_top(&mut g, 0, &["Plains"])[0];
            if how.is_some() {
                loam(&mut g, 0);
            }
            act(&mut g, Action::Activate(pendant, 0));
            let asked = drive(&mut g, settled, |_, _| how == Some(true), willing);
            assert_eq!(asked[0], questions(how, 1));
            let zone = if how == Some(true) {
                Zone::Graveyard // milled
            } else {
                Zone::Battlefield
            };
            assert_eq!(g.obj(land).zone, zone, "{n} seats, {how:?}");
        }
    }
}

// ---- Recruit: draw a card, then discard a card; a nonland one makes a Human Soldier ----

#[test]
fn recruiting_with_an_empty_hand_discards_the_card_drawn() {
    let soldiers = |g: &Game| g.permanents(0).filter(|&x| g.is_token(x)).count();
    for n in [2, 4] {
        for how in LOAM {
            let mut g = multi(n);
            empty_hand(&mut g, 0);
            let bears = on_top(&mut g, 0, &["Grizzly Bears"])[0];
            let asked = cast_empty_handed(&mut g, "Patient Instructor", None, how, first);
            assert_eq!(asked, questions(how, 1));
            assert_eq!(g.obj(bears).zone, Zone::Graveyard, "{n} seats, {how:?}");
            assert!(g.players[0].hand.is_empty(), "{n} seats, {how:?}");
            assert_eq!(soldiers(&g), 1, "{n} seats, {how:?}");

            // "Whenever you attack, recruit."
            supported("Great Gilded Boat");
            let mut g = multi(n);
            put(&mut g, 0, "Great Gilded Boat");
            let elves = put(&mut g, 0, "Llanowar Elves");
            empty_hand(&mut g, 0);
            let bears = on_top(&mut g, 0, &["Grizzly Bears"])[0];
            if how.is_some() {
                loam(&mut g, 0);
            }
            attack(&mut g, 0, elves, 1);
            let asked = drive(&mut g, settled, |_, _| how == Some(true), first);
            assert_eq!(asked[0], questions(how, 1));
            assert_eq!(g.obj(bears).zone, Zone::Graveyard, "boat, {n} seats, {how:?}");
            assert!(g.players[0].hand.is_empty(), "boat, {n} seats, {how:?}");
            assert_eq!(soldiers(&g), 1, "boat, {n} seats, {how:?}");
        }
    }
}

// ---- Counting the cards the opponents drew ----

/// Every opponent has a dredge card; with `Some(true)` seat 1 dredges.
#[test]
fn cut_a_deal_counts_the_opponents_who_drew() {
    supported("Cut a Deal");
    for n in [2, 4] {
        for how in LOAM {
            let mut g = multi(n);
            if how.is_some() {
                for q in 1..n {
                    loam(&mut g, q);
                }
            }
            let c = hand(&mut g, 0, "Cut a Deal");
            act(&mut g, Action::Cast(c));
            let cards = g.players[0].hand.len();
            let asked = drive(&mut g, settled, |q, _| how == Some(true) && q == 1, first);
            let drew = n - 1 - usize::from(how == Some(true));
            assert_eq!(g.players[0].hand.len() - cards, drew, "{n} seats, {how:?}");
            assert_eq!(asked[1..], vec![usize::from(how.is_some()); n - 1]);
        }
    }
}

#[test]
fn struggle_for_project_purity_counts_every_card_drawn() {
    supported("Struggle for Project Purity");
    for n in [2, 4] {
        for how in LOAM {
            let mut g = multi(n);
            let c = hand(&mut g, 0, "Struggle for Project Purity");
            act(&mut g, Action::Cast(c));
            run(&mut g, want(vec![Action::Mode(0)])); // Brotherhood
            let next = 3 + n as u32;
            advance(&mut g, |g| g.turn == next - 1 && g.step == Step::End);
            if how.is_some() {
                for q in 1..n {
                    loam(&mut g, q);
                }
            }
            let cards = g.players[0].hand.len();
            let asked = drive(
                &mut g,
                |g| g.turn == next && g.step == Step::Upkeep && settled(g),
                |q, _| how == Some(true) && q == 1,
                first,
            );
            let drew = n - 1 - usize::from(how == Some(true));
            assert_eq!(g.players[0].hand.len() - cards, drew, "{n} seats, {how:?}");
            assert_eq!(asked[1..], vec![usize::from(how.is_some()); n - 1]);
        }
    }
}

// ---- Curse of Verbosity: two draws, two questions ----

#[test]
fn curse_of_verbosity_asks_both_players_with_a_dredge_card() {
    supported("Curse of Verbosity");
    for n in [2, 4] {
        for how in LOAM {
            let mut g = multi(n);
            // Seat 1 will attack the enchanted player: seat 0 (two seats) or seat 2.
            let cursed = if n == 2 { 0 } else { 2 };
            let c = hand(&mut g, 0, "Curse of Verbosity");
            act(&mut g, Action::Cast(c));
            run(&mut g, want(vec![Action::Target(Target::Player(cursed))]));
            turn_of(&mut g, 4, 1);
            let bears = put(&mut g, 1, "Grizzly Bears");
            if how.is_some() {
                loam(&mut g, 0);
                loam(&mut g, 1);
            }
            let cards = [0, 1].map(|p| g.players[p].hand.len());
            attack(&mut g, 1, bears, cursed);
            let asked = drive(&mut g, settled, |q, _| how == Some(true) && q == 0, first);
            assert_eq!(asked[..2], [usize::from(how.is_some()); 2], "{n} seats, {how:?}");
            // A dredged card comes to the hand too.
            let now = [0, 1].map(|p| g.players[p].hand.len());
            assert_eq!(now, cards.map(|k| k + 1), "{n} seats, {how:?}");
        }
    }
}
