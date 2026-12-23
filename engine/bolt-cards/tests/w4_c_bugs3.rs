//! Push 4, lane bugs3: rules fixes. Helpers copied from handoff/push4/test_helpers.rs.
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
    Ability, Action, CommanderOptions, Condition, Decision, Effect, Game, Keywords, ObjId, Pending, Step,
    Target, Trigger, W3cBCond, W3cBEffect, When, Who, Zone,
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

/// The seat pointed at: the only opponent, or seat 2 of four.
fn seat(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// The first of `want` that's legal now, else the first legal action.
fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// Passes until `p` has priority in this step, then casts `name` with `answers`.
fn respond(g: &mut Game, p: usize, name: &str, answers: Vec<Action>) {
    supported(name);
    respond_only(g, p, name, answers.clone());
    run(g, want(answers));
}

/// As `respond`, but only until the spell itself has resolved.
fn respond_only(g: &mut Game, p: usize, name: &str, answers: Vec<Action>) {
    let now = g.step;
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
        assert_eq!(g.step, now);
    }
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    let mut f = want(answers);
    let mut guard = 0;
    while g.obj(c).zone == Zone::Stack || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn set_counters(g: &mut Game, x: ObjId, plus: i32, stun: i32) {
    let o = &mut g.objects[x.0 as usize];
    o.counters = plus;
    o.stun = stun;
}

fn player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

fn at(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Library);
    let lib = &mut g.players[p].library;
    lib.retain(|&x| x != id);
    lib.push(id); // the top is the end
    id
}

/// Seat 0 attacks seat `q` with `who`, up to the declare attackers step's priority.
fn attack_with(g: &mut Game, who: &[ObjId], q: usize) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}
// ---------------------------------------------------------------- 1. "that spell's mana value"

/// Resolves the stack; whether the free cast of `card` was offered (it isn't taken).
fn offered(g: &mut Game, card: ObjId, mut f: impl FnMut(&Game) -> Action) -> bool {
    let mut seen = false;
    run_free(g, |g| {
        seen |= matches!(g.pending, Pending::FreeCast(_)) && g.legal_actions().contains(&Action::Cast(card));
        f(g)
    });
    seen
}

/// `run`, also through a free cast's window.
fn run_free(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    loop {
        let asks = matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        );
        let free = matches!(g.pending, Pending::FreeCast(_));
        if g.items.is_empty() && g.triggered.is_empty() && !asks && !free {
            return;
        }
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = if free {
            f(g);
            Action::PassPriority
        } else if asks {
            f(g)
        } else {
            Action::PassPriority
        };
        let a = if free && !g.legal_actions().contains(&a) {
            Action::No
        } else {
            a
        };
        act(g, a);
    }
}

#[test]
fn cascade_counts_x_in_the_spells_mana_value() {
    for c in ["Maelstrom Nexus", "Stroke of Genius", "Shivan Dragon"] {
        supported(c);
    }
    for n in [2, 4] {
        // Stroke of Genius ({X}{2}{U}): X = 4 is 7, more than the Dragon's 6; X = 3 is 6, not more.
        for (x, hit) in [(4, true), (3, false)] {
            let mut g = game_n(n);
            put(&mut g, 0, "Maelstrom Nexus");
            let dragon = on_top(&mut g, 0, "Shivan Dragon");
            let s = hand(&mut g, 0, "Stroke of Genius");
            act(&mut g, Action::CastX(s, x));
            act(&mut g, player(0));
            assert_eq!(
                offered(&mut g, dragon, first),
                hit,
                "{n} seats, X = {x} (CR 202.3e)"
            );
        }
    }
}

#[test]
fn cascade_remembers_x_of_a_countered_spell() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        put(&mut g, 0, "Maelstrom Nexus");
        let dragon = on_top(&mut g, 0, "Shivan Dragon");
        let s = hand(&mut g, 0, "Stroke of Genius");
        act(&mut g, Action::CastX(s, 4));
        act(&mut g, player(0));
        // Counter the Stroke with the cascade trigger still on the stack.
        respond_only(&mut g, q, "Counterspell", vec![at(s)]);
        assert_eq!(g.obj(s).zone, Zone::Graveyard);
        assert!(
            offered(&mut g, dragon, first),
            "{n} seats: as it was cast (CR 608.2h)"
        );
    }
}

#[test]
fn cascade_reads_the_adventure_that_was_cast() {
    // Mesmeric Glare ({2}{U}) is 3; Hypnotic Sprite ({U}{U}) is 2 (CR 715.3b).
    let name = "Hypnotic Sprite // Mesmeric Glare";
    supported(name);
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Maelstrom Nexus");
        let strike = on_top(&mut g, 0, "Lightning Strike"); // mana value 2
        let s = hand(&mut g, 0, name);
        act(&mut g, Action::Cast(s));
        assert!(!offered(&mut g, strike, first), "{n} seats: 2 isn't less than 2");

        // On seat 1's turn, seat 0's first spell is the Adventure, countering a Mind Stone.
        let mut g = game_n(n);
        put(&mut g, 0, "Maelstrom Nexus");
        turn_of(&mut g, 4, 1);
        let strike = on_top(&mut g, 0, "Lightning Strike");
        let stone = hand(&mut g, 1, "Mind Stone");
        act(&mut g, Action::Cast(stone));
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        let s = hand(&mut g, 0, name);
        act(&mut g, Action::CastOmen(s));
        act(&mut g, at(stone));
        assert!(offered(&mut g, strike, first), "{n} seats: 2 is less than 3");
    }
}

#[test]
fn metallurgic_summonings_counts_each_x() {
    supported("Metallurgic Summonings");
    for n in [2, 4] {
        // Crackle with Power {X}{X}{X}{R}{R}, X = 1: mana value 5.
        let mut g = game_n(n);
        put(&mut g, 0, "Metallurgic Summonings");
        let c = hand(&mut g, 0, "Crackle with Power");
        act(&mut g, Action::CastX(c, 1));
        run(&mut g, want(vec![player(seat(n))]));
        let t: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
        assert_eq!(t.len(), 1);
        assert_eq!((g.power(t[0]), g.toughness(t[0])), (5, 5), "{n} seats");
    }
}

#[test]
fn endrek_sahr_counts_x() {
    supported("Endrek Sahr, Master Breeder");
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Endrek Sahr, Master Breeder");
        let k = hand(&mut g, 0, "Hydroid Krasis"); // {X}{G}{U}
        act(&mut g, Action::CastX(k, 2));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Thrull").len(), 4, "{n} seats");
    }
}

#[test]
fn mana_drain_counts_x() {
    supported("Mana Drain");
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        let s = hand(&mut g, 0, "Stroke of Genius");
        act(&mut g, Action::CastX(s, 4));
        act(&mut g, player(0));
        respond_only(&mut g, q, "Mana Drain", vec![at(s)]);
        let e = g.next_main_colorless.last().expect("mana to come");
        assert_eq!((e.0, e.1), (q, 7), "{n} seats");
    }
}

#[test]
fn vivien_searches_below_the_spells_mana_value_with_x() {
    let v = "Vivien, Monsters' Advocate";
    supported(v);
    for n in [2, 4] {
        let mut g = game_n(n);
        let viv = put(&mut g, 0, v);
        g.objects[viv.0 as usize].loyalty = 3;
        let two = on_top(&mut g, 0, "Llanowar Elves"); // mana value 1
        let six = on_top(&mut g, 0, "Shivan Dragon"); // 6
        let five = on_top(&mut g, 0, "Garruk's Packleader"); // 5
        for _ in 0..2 {
            on_top(&mut g, 0, "Plains"); // the Krasis draws half of X cards as it's cast
        }
        act(&mut g, Action::Loyalty(viv, 1));
        settle(&mut g);
        let k = hand(&mut g, 0, "Hydroid Krasis");
        act(&mut g, Action::CastX(k, 4)); // mana value 6
        let mut seen: Vec<Action> = Vec::new();
        run(&mut g, |g| {
            if matches!(g.decision, Some(Decision::Search { .. })) {
                seen = g.legal_actions();
            }
            first(g)
        });
        assert!(seen.contains(&Action::Pick(two)), "{n} seats: {seen:?}");
        assert!(seen.contains(&Action::Pick(five)), "{n} seats: {seen:?}");
        assert!(!seen.contains(&Action::Pick(six)), "{n} seats: not lesser");
    }
}

#[test]
fn spell_snare_counts_x() {
    supported("Spell Snare");
    supported("Pull from Tomorrow"); // {X}{U}{U}
    for n in [2, 4] {
        let q = seat(n);
        for (x, ok) in [(0, true), (1, false)] {
            let mut g = game_n(n);
            let s = hand(&mut g, 0, "Pull from Tomorrow");
            act(&mut g, Action::CastX(s, x));
            while g.pending != Pending::Priority(q) {
                act(&mut g, Action::PassPriority);
            }
            let snare = hand(&mut g, q, "Spell Snare");
            assert_eq!(
                g.legal_actions().contains(&Action::Cast(snare)),
                ok,
                "{n} seats: mana value {}",
                x + 2
            );
        }
    }
}
// ---------------------------------------------------------------- 1b. the spell a cascade casts

#[test]
fn cascade_casts_only_a_spell_of_lesser_mana_value() {
    // Hypnotic Sprite (2) is exiled by a spell of mana value 3; its Adventure, Mesmeric Glare, is a
    // spell of mana value 3 (CR 702.85a), so only the creature may be cast.
    let name = "Hypnotic Sprite // Mesmeric Glare";
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Maelstrom Nexus");
        let sprite = on_top(&mut g, 0, name);
        let c = hand(&mut g, 0, "Cultivate"); // mana value 3, and a target for Mesmeric Glare
        act(&mut g, Action::Cast(c));
        let mut seen: Vec<Action> = Vec::new();
        run_free(&mut g, |g| {
            if matches!(g.pending, Pending::FreeCast(_)) {
                seen.extend(g.legal_actions());
            }
            first(g)
        });
        assert!(seen.contains(&Action::Cast(sprite)), "{n} seats: {seen:?}");
        assert!(!seen.contains(&Action::CastOmen(sprite)), "{n} seats: {seen:?}");
    }
}
// ---------------------------------------------------------------- 2. a back face's mana value

/// CR 202.3b: a transforming card's back face has the front's mana value. The card data gives it
/// that cost, so every mana value read already agrees (not a bug); this keeps it so.
#[test]
fn a_transformed_permanent_keeps_the_fronts_mana_value() {
    let name = "Jennifer Walters // The Sensational She-Hulk"; // {1}{W}
    supported(name);
    for n in [2, 4] {
        let mut g = game_n(n);
        let c = put(&mut g, seat(n), name);
        g.objects[c.0 as usize].transformed = true;
        assert_ne!(g.def_of(c).name, "Jennifer Walters");
        assert_eq!(g.def_of(c).cost.mana_value(), 2, "{n} seats");
    }
}
// ---------------------------------------------------------------- 3. a voter leaves mid-vote

/// Plays `start`; each decision of a seat in `votes` is that vote (once each), and after `after`
/// votes seat `gone` concedes. Then everything resolves. The seats that voted, in order.
fn vote_with_a_leaver(
    g: &mut Game,
    start: Action,
    votes: &[(usize, Action)],
    after: usize,
    gone: usize,
    mut other: impl FnMut(&Game) -> Action,
) -> Vec<usize> {
    act(g, start);
    let mut asked = Vec::new();
    let mut guard = 0;
    loop {
        let asks = matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_));
        if g.items.is_empty() && g.triggered.is_empty() && !asks {
            break;
        }
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let next = match g.pending {
            Pending::Decide(p) if !asked.contains(&p) => votes.iter().find(|v| v.0 == p).map(|v| (p, v.1)),
            _ => None,
        };
        let voting = next.is_some_and(|(_, a)| g.legal_actions().contains(&a));
        if voting && asked.len() == after && !g.has_left(gone) {
            g.concede(gone);
            continue;
        }
        let a = match (next, g.pending) {
            (Some((p, a)), _) if voting => {
                asked.push(p);
                a
            }
            (_, Pending::Decide(_) | Pending::ChooseTarget(_)) => other(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    assert!(g.has_left(gone), "the vote came to it");
    no_vote_open(g);
    asked
}

fn no_vote_open(g: &Game) {
    assert!(g.mpmd.vote.is_none(), "no secret choice stays open");
    assert!(g.lppb.pd_vote.is_none() && g.lppb.numbers.is_none());
    assert!(g.lpo.dilemma.is_empty() && g.mppb.votes.is_empty());
}

fn plays_on(g: &mut Game) {
    let t = g.turn;
    advance(g, |g| g.turn > t && g.step == Step::Main1);
}

const VOTES: [&str; 5] = [
    "Mob Verdict",
    "Prisoner's Dilemma",
    "Wheel of Misfortune",
    "C\u{ed}rdan the Shipwright",
    "Travel Through Caradhras",
];

fn ballots(card: &str) -> Vec<(usize, Action)> {
    let v = match card {
        "Mob Verdict" => [
            Action::ChoosePlayer(3),
            Action::ChoosePlayer(0),
            Action::ChoosePlayer(3),
            Action::ChoosePlayer(2),
        ],
        "Prisoner's Dilemma" => [Action::No, Action::No, Action::No, Action::No],
        "Wheel of Misfortune" => [
            Action::Amount(3),
            Action::Amount(9),
            Action::Amount(0),
            Action::Amount(5),
        ],
        "Travel Through Caradhras" => [Action::Yes, Action::No, Action::Yes, Action::No],
        _ => [
            Action::ChoosePlayer(3),
            Action::ChoosePlayer(0),
            Action::ChoosePlayer(3),
            Action::ChoosePlayer(0),
        ],
    };
    let skip = usize::from(card == "Prisoner's Dilemma"); // its caster doesn't choose
    v.into_iter().enumerate().skip(skip).collect()
}

#[test]
fn a_caster_who_leaves_ends_the_vote() {
    for card in VOTES {
        supported(card);
        let mut g = game_n(4);
        let c = hand(&mut g, 0, card);
        graveyard(&mut g, 0, "Shock");
        let (before, hands) = (life(&g), g.players[1].hand.len());
        let asked = vote_with_a_leaver(&mut g, Action::Cast(c), &ballots(card), 2, 0, no_or_first);
        assert_eq!(asked.len(), 2, "{card}: nobody else is asked (CR 800.4a)");
        assert_eq!(life(&g)[1..], before[1..], "{card}: no damage");
        assert_eq!(g.players[1].hand.len(), hands, "{card}: no draws");
        plays_on(&mut g);
        assert!(!g.is_over());
    }
}

#[test]
fn a_voter_who_leaves_is_skipped_and_the_rest_still_vote() {
    // The vote goes on without them: our reading, no rule found.
    for card in VOTES {
        for (after_first, gone) in [(1, 1), (1, 3)] {
            let mut g = game_n(4);
            let c = hand(&mut g, 0, card);
            graveyard(&mut g, 0, "Shock");
            let mut all = ballots(card);
            for v in &mut all {
                if v.0 > 0 && v.1 == Action::ChoosePlayer(gone) {
                    v.1 = Action::ChoosePlayer(0); // nobody can vote for a player who has left
                }
            }
            let after = after_first - usize::from(card == "Prisoner's Dilemma" && gone == 1);
            let asked = vote_with_a_leaver(&mut g, Action::Cast(c), &all, after, gone, no_or_first);
            let want: Vec<usize> = all.iter().map(|v| v.0).filter(|&q| q != gone).collect();
            assert_eq!(asked, want, "{card}: seat {gone} left");
            plays_on(&mut g);
        }
    }
}

#[test]
fn mob_verdict_counts_the_vote_of_a_voter_who_left() {
    // A vote that was cast stays a vote though its voter has left: our reading, no rule found.
    // Votes: 0 for 3, 1 for 0 (then leaves), 2 for 3, 3 for 2.
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Mob Verdict");
    let (before, h) = (life(&g), g.players[0].hand.len());
    let asked = vote_with_a_leaver(
        &mut g,
        Action::Cast(c),
        &ballots("Mob Verdict"),
        2,
        1,
        no_or_first,
    );
    assert_eq!(asked, vec![0, 1, 2, 3]);
    let now = life(&g);
    assert_eq!((now[2], now[3]), (before[2] - 2, before[3] - 4));
    assert_eq!(g.players[0].hand.len(), h, "the card left, one vote drew one");
}

#[test]
fn prisoners_dilemma_counts_each_current_opponent() {
    // The secret choice of a player who has left isn't counted: our reading, no rule found.
    // Seat 1 chose silence and left: the opponents there are all chose snitch, 8 each.
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Prisoner's Dilemma");
    let before = life(&g);
    let votes = [(1, Action::Yes), (2, Action::No), (3, Action::No)];
    let asked = vote_with_a_leaver(&mut g, Action::Cast(c), &votes, 1, 1, no_or_first);
    assert_eq!(asked, vec![1, 2, 3]);
    let now = life(&g);
    assert_eq!((now[2], now[3]), (before[2] - 8, before[3] - 8));
    // The last one asked leaves: the others' choices are counted.
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Prisoner's Dilemma");
    let asked = vote_with_a_leaver(&mut g, Action::Cast(c), &votes, 2, 3, no_or_first);
    assert_eq!(asked, vec![1, 2]);
    let now = life(&g);
    assert_eq!((now[1], now[2]), (before[1] - 12, before[2]));
}

#[test]
fn wheel_of_misfortune_compares_the_numbers_revealed() {
    // The secret number of a player who has left isn't revealed: our reading, no rule found.
    // 0: 3, 1: 9 (then leaves), 2: 0, 3: 5. The highest revealed is seat 3's.
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Wheel of Misfortune");
    let before = life(&g);
    let votes = ballots("Wheel of Misfortune");
    vote_with_a_leaver(&mut g, Action::Cast(c), &votes, 2, 1, no_or_first);
    let now = life(&g);
    assert_eq!((now[0], now[2], now[3]), (before[0], before[2], before[3] - 5));
    assert_eq!((g.players[0].hand.len(), g.players[3].hand.len()), (7, 7));
}

#[test]
fn malik_ends_when_either_chooser_leaves() {
    let m = "Malik, Grim Manipulator";
    supported(m);
    for (after, gone) in [(0, 2), (1, 2), (0, 0), (1, 0)] {
        let mut g = game_n(4);
        let a = put(&mut g, 2, "Grizzly Bears");
        let b = put(&mut g, 2, "Grizzly Bears");
        let c = hand(&mut g, 0, m);
        let votes = [(2, Action::Pick(a)), (0, Action::Pick(b))];
        let f = want(vec![player(2)]);
        let asked = vote_with_a_leaver(&mut g, Action::Cast(c), &votes, after, gone, f);
        assert_eq!(asked.len(), after, "seat {gone} left after {after}");
        if gone == 0 {
            assert_eq!(g.obj(a).zone, Zone::Battlefield, "nothing is sacrificed");
            assert_eq!(g.obj(b).zone, Zone::Battlefield);
        }
        plays_on(&mut g);
    }
}

#[test]
fn a_vote_after_one_that_broke_off_is_a_fresh_one() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Mob Verdict");
    let votes = ballots("Mob Verdict");
    vote_with_a_leaver(&mut g, Action::Cast(c), &votes, 2, 0, no_or_first);
    turn_of(&mut g, 4, 1);
    let v = hand(&mut g, 1, "Mob Verdict");
    let before = life(&g);
    act(&mut g, Action::Cast(v));
    run(
        &mut g,
        want(vec![Action::ChoosePlayer(3), Action::ChoosePlayer(1)]),
    );
    let now = life(&g);
    assert_eq!(now[3], before[3] - 4, "seats 1 and 2 vote for 3, 3 for 1");
}
// ---------------------------------------------------------------- 4. damage on phased-out permanents

#[test]
fn damage_wears_off_a_phased_out_creature() {
    supported("Slip Out the Back");
    for n in [2, 4] {
        let mut g = game_n(n);
        let c = put(&mut g, 0, "Garruk's Packleader"); // 4/4
        respond(&mut g, 0, "Shock", vec![at(c)]);
        assert_eq!(g.obj(c).damage, 2);
        respond(&mut g, 0, "Slip Out the Back", vec![at(c)]);
        assert!(g.phased_out.iter().any(|e| e.0 == c));
        turn_of(&mut g, 4, 1);
        assert_eq!(g.obj(c).damage, 0, "{n} seats: CR 514.2, phased out or not");
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(g.permanents(0).any(|x| x == c), "phased in");
        assert_eq!(g.obj(c).damage, 0);
    }
}
// ---------------------------------------------------------------- 5. "your untap step" and Seedborn Muse

fn tap(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].tapped = true;
}

#[test]
fn seedborn_muse_untaps_what_only_stays_tapped_in_its_own_untap_step() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let muse = put(&mut g, 0, "Seedborn Muse");
        let kept: Vec<ObjId> = [
            "Grim Monolith",
            "Mana Vault",
            "Goblin Sharpshooter",
            "Slumbering Cerberus",
        ]
        .iter()
        .map(|c| put(&mut g, 0, c))
        .collect();
        for &x in &kept {
            tap(&mut g, x);
        }
        turn_of(&mut g, 4, 1);
        for &x in &kept {
            assert!(!g.obj(x).tapped, "{n} seats: {}", g.def_of(x).name);
        }
        // Without the Muse they stay tapped through their controller's own untap step.
        let last = 2 + n as u32;
        if n == 4 {
            turn_of(&mut g, last, n - 1);
        }
        respond(&mut g, n - 1, "Murder", vec![at(muse)]);
        assert_eq!(g.obj(muse).zone, Zone::Graveyard);
        advance(&mut g, |g| g.step == Step::End);
        for &x in &kept {
            tap(&mut g, x);
        }
        // Before Mana Vault's own upkeep trigger.
        advance(&mut g, |g| g.turn == last + 1 && g.step == Step::Upkeep);
        for &x in &kept[..2] {
            assert!(
                g.obj(x).tapped,
                "{n} seats: its own untap step, {}",
                g.def_of(x).name
            );
        }
    }
}

#[test]
fn drumbellower_untaps_creatures_under_intruder_alarm_but_not_blossombind() {
    for (aura, untaps) in [("Starlight Snare", true), ("Blossombind", false)] {
        supported(aura);
        for n in [2, 4] {
            for who in ["Drumbellower", "Seedborn Muse"] {
                let mut g = game_n(n);
                put(&mut g, 0, who);
                put(&mut g, 0, "Intruder Alarm");
                let c = put(&mut g, 0, "Garruk's Packleader");
                let a = put(&mut g, 1, aura);
                let zcc = g.obj(c).zcc;
                g.objects[a.0 as usize].attached_to = Some((c, zcc));
                tap(&mut g, c);
                turn_of(&mut g, 4, 1);
                assert_eq!(!g.obj(c).tapped, untaps, "{n} seats: {who}, {aura}");
            }
        }
    }
}
// ---------------------------------------------------------------- 6. the next untap step, stun counters

#[test]
fn seedborn_muse_leaves_the_next_untap_step_alone() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let muse = put(&mut g, 0, "Seedborn Muse");
        let c = put(&mut g, 0, "Garruk's Packleader");
        tap(&mut g, c);
        // "Doesn't untap during its controller's next untap step" (Niblis of Frost).
        g.objects[c.0 as usize].skip_untap = true;
        turn_of(&mut g, 4, 1);
        assert!(
            !g.obj(c).tapped,
            "{n} seats: seat 1's untap step isn't its controller's"
        );
        assert!(g.obj(c).skip_untap, "and doesn't use it up");
        let last = 2 + n as u32;
        turn_of(&mut g, last, n - 1);
        g.objects[c.0 as usize].tapped = true;
        turn_of(&mut g, last + 1, 0);
        assert!(g.obj(c).tapped, "{n} seats: seat 0's own next untap step");
        assert!(!g.obj(c).skip_untap);
        assert_eq!(g.obj(muse).zone, Zone::Battlefield);
    }
}

#[test]
fn two_untap_effects_remove_one_stun_counter() {
    supported("Unwinding Clock");
    for n in [2, 4] {
        for stun in [1, 2] {
            let mut g = game_n(n);
            for c in ["Drumbellower", "Seedborn Muse", "Unwinding Clock"] {
                put(&mut g, 0, c);
            }
            let myr = put(&mut g, 0, "Plague Myr"); // artifact creature: all three
            let stone = put(&mut g, 0, "Mind Stone"); // the Muse and the Clock
            for x in [myr, stone] {
                tap(&mut g, x);
                set_counters(&mut g, x, 0, stun);
            }
            turn_of(&mut g, 4, 1);
            for x in [myr, stone] {
                assert_eq!(g.obj(x).stun, stun - 1, "{n} seats: one a step (CR 122.1d)");
                assert!(g.obj(x).tapped, "{n} seats: instead of untapping");
            }
        }
    }
}
// ---------------------------------------------------------------- 7. "creatures that attacked this turn"

#[test]
fn world_at_war_doesnt_untap_a_creature_that_came_back() {
    supported("World at War");
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let w = hand(&mut g, 0, "World at War");
        cast_with(&mut g, w, first);
        let stays = put(&mut g, 0, "Llanowar Elves");
        let blinks = put(&mut g, 0, "Llanowar Elves");
        attack_with(&mut g, &[stays, blinks], q);
        respond(&mut g, 0, "Cloudshift", vec![at(blinks)]);
        assert_eq!(g.obj(blinks).zone, Zone::Battlefield);
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.pending == Pending::Priority(0)
        });
        assert!(g.obj(stays).tapped);
        g.objects[blinks.0 as usize].tapped = true; // for mana, say
        advance(&mut g, |g| {
            g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
        });
        assert!(!g.obj(stays).tapped, "{n} seats: it attacked");
        assert!(g.obj(blinks).tapped, "{n} seats: a new object (CR 400.7)");
    }
}

#[test]
fn relentless_assault_doesnt_untap_a_creature_that_came_back() {
    supported("Relentless Assault");
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let stays = put(&mut g, 0, "Llanowar Elves");
        let blinks = put(&mut g, 0, "Llanowar Elves");
        attack_with(&mut g, &[stays, blinks], q);
        respond(&mut g, 0, "Cloudshift", vec![at(blinks)]);
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.pending == Pending::Priority(0)
        });
        g.objects[blinks.0 as usize].tapped = true;
        let r = hand(&mut g, 0, "Relentless Assault");
        cast_with(&mut g, r, first);
        assert!(!g.obj(stays).tapped, "{n} seats");
        assert!(g.obj(blinks).tapped, "{n} seats: a new object (CR 400.7)");
    }
}

#[test]
fn moraug_counts_this_objects_attacks() {
    let m = "Moraug, Fury of Akoum";
    supported(m);
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        put(&mut g, 0, m);
        let c = put(&mut g, 0, "Llanowar Elves"); // 1/1
        attack_with(&mut g, &[c], q);
        assert_eq!(g.power(c), 2, "attacked once");
        respond(&mut g, 0, "Cloudshift", vec![at(c)]);
        assert_eq!(g.power(c), 1, "{n} seats: hasn't attacked (CR 400.7)");
    }
}
// ---------------------------------------------------------------- 11. a manifested card with morph

/// Seat 0 exiles a creature of seat `q`'s with Reality Shift; seat `q` manifests `name`, with
/// `other` left in the library. The face-down permanent.
fn manifested(n: usize, name: &str, other: &str) -> (Game, ObjId) {
    supported("Reality Shift");
    supported(name);
    let q = seat(n);
    let mut g = game_n(n);
    let victim = put(&mut g, q, "Llanowar Elves");
    on_top(&mut g, q, other);
    let c = on_top(&mut g, q, name);
    respond(&mut g, 0, "Reality Shift", vec![at(victim)]);
    assert!(g.obj(c).face_down && g.obj(c).zone == Zone::Battlefield);
    (g, c)
}

/// What the face-down permanent turns out to be over many of seat 0's sampled worlds.
fn guesses(g: &Game, c: ObjId) -> std::collections::BTreeSet<String> {
    (0..200)
        .map(|s| {
            let mut h = g.clone();
            h.determinize(0, s);
            h.defs[h.obj(c).def].name.to_string()
        })
        .collect()
}

#[test]
fn a_manifested_morph_card_looks_like_any_other() {
    for n in [2, 4] {
        // The same two cards, one face down and the other in the library, either way around.
        let (a, ca) = manifested(n, "Grim Haruspex", "Mind Stone");
        let (b, cb) = manifested(n, "Mind Stone", "Grim Haruspex");
        assert_eq!(ca, cb);
        for viewer in (0..n).filter(|&v| v != seat(n)) {
            assert_eq!(
                a.hidden_face_down(viewer),
                b.hidden_face_down(viewer),
                "{n} seats: seat {viewer} sees no difference (CR 708.5)"
            );
        }
        let (ga, gb) = (guesses(&a, ca), guesses(&b, cb));
        assert!(
            ga.contains("Plains"),
            "{n} seats: any card, not one with morph: {ga:?}"
        );
        assert!(gb.contains("Plains"));
    }
}

#[test]
fn a_morph_cast_face_down_is_still_known_to_have_morph() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let c = hand(&mut g, 0, "Grim Haruspex");
        act(&mut g, Action::CastAlternative(c));
        settle(&mut g);
        assert!(g.obj(c).face_down);
        let slot = g.hidden_face_down(seat(n));
        assert_eq!(slot, vec![(c, bolt_core::game::FaceDownSlot::Morph)], "{n} seats");
    }
}
// ---------------------------------------------------------------- 12. a manifested card with disguise

/// Seat `by` casts Shock at `c`; whether ward was asked for or triggered.
fn shock_meets_ward(g: &mut Game, by: usize, c: ObjId) -> bool {
    while g.pending != Pending::Priority(by) {
        act(g, Action::PassPriority);
    }
    let s = hand(g, by, "Shock");
    act(g, Action::Cast(s));
    act(g, at(c));
    let mut ward = g.items.len() + g.triggered.len() > 1;
    run(g, |g| {
        ward |= matches!(g.decision, Some(Decision::PayWard { .. }));
        no_or_first(g)
    });
    ward
}

#[test]
fn a_manifested_disguise_card_has_no_ward() {
    for n in [2, 4] {
        let (mut g, c) = manifested(n, "Hunted Bonebrute", "Mind Stone");
        assert!(!shock_meets_ward(&mut g, 0, c), "{n} seats: CR 701.40a");
        assert_eq!(g.obj(c).zone, Zone::Graveyard, "a 2/2, shocked");
    }
}

#[test]
fn a_disguised_card_and_a_cloaked_one_have_ward() {
    supported("Ransom Note");
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        let c = hand(&mut g, 0, "Hunted Bonebrute");
        act(&mut g, Action::CastAlternative(c));
        settle(&mut g);
        assert!(
            shock_meets_ward(&mut g, q, c),
            "{n} seats: cast face down (CR 702.168a)"
        );
        let mut g = game_n(n);
        let note = put(&mut g, 0, "Ransom Note");
        let c = on_top(&mut g, 0, "Hunted Bonebrute");
        act(&mut g, Action::Activate(note, 0)); // cloak the top card
        settle(&mut g);
        assert!(
            g.obj(c).face_down && g.obj(c).zone == Zone::Battlefield,
            "cloaked"
        );
        assert!(shock_meets_ward(&mut g, q, c), "{n} seats: cloaked (CR 701.58a)");
    }
}
// ---------------------------------------------------------------- 15. dealt damage by infect or wither

#[test]
fn infect_damage_is_damage_dealt_to_the_creature() {
    supported("Brash Taunter");
    supported("Ichor Rats");
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        let t = put(&mut g, 0, "Brash Taunter"); // 1/1
        set_counters(&mut g, t, 4, 0);
        let rats = put(&mut g, q, "Ichor Rats"); // 2/1 infect
        let before = life(&g);
        act(&mut g, Action::Activate(t, 0)); // they fight
        run(&mut g, want(vec![at(rats), player(q)]));
        assert_eq!(g.obj(t).counters, 2, "two -1/-1 counters");
        assert_eq!(g.obj(t).damage, 0, "and no damage marked");
        let now = life(&g);
        assert_eq!(now[q], before[q] - 2, "{n} seats: it was dealt 2 (CR 120.3d)");
        for p in (0..n).filter(|&p| p != q) {
            assert_eq!(now[p], before[p]);
        }
    }
}

#[test]
fn wrathful_red_dragon_sees_damage_from_wither() {
    supported("Wrathful Red Dragon");
    supported("Midnight Banshee");
    supported("Clash of Titans");
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        let d = put(&mut g, 0, "Wrathful Red Dragon"); // 5/5
        set_counters(&mut g, d, 5, 0);
        let b = put(&mut g, q, "Midnight Banshee"); // 5/5 wither
        let before = life(&g);
        let c = hand(&mut g, 0, "Clash of Titans");
        act(&mut g, Action::Cast(c));
        act(&mut g, at(d));
        act(&mut g, at(b));
        run(&mut g, want(vec![player(q)]));
        assert_eq!(g.obj(d).counters, 0, "five -1/-1 counters");
        assert_eq!(life(&g)[q], before[q] - 5, "{n} seats: that much damage");
    }
}

#[test]
fn she_hulk_sees_damage_from_infect() {
    let name = "Jennifer Walters // The Sensational She-Hulk";
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        let h = put(&mut g, 0, name);
        g.objects[h.0 as usize].transformed = true;
        set_counters(&mut g, h, 5, 0);
        let rats = put(&mut g, q, "Ichor Rats");
        let c = hand(&mut g, 0, "Clash of Titans");
        act(&mut g, Action::Cast(c));
        act(&mut g, at(h));
        act(&mut g, at(rats));
        let before = life(&g);
        run(&mut g, want(vec![Action::Yes, player(q)]));
        assert_eq!(g.obj(h).counters, 3, "two -1/-1 counters");
        assert_eq!(
            life(&g)[q],
            before[q] - 2,
            "{n} seats: a creature of yours was dealt 2"
        );
    }
}
// ---------------------------------------------------------------- 16. a search that didn't happen

/// Seat 0 casts Demonic Tutor, answering Leonin Arbiter with `pay`; how much life the Archivist
/// of Oghma of seat `q` gained.
fn tutor(n: usize, with: &[&str], pay: bool) -> i32 {
    let q = seat(n);
    let mut g = game_n(n);
    put(&mut g, q, "Archivist of Oghma");
    for c in with {
        supported(c);
        put(&mut g, q, c);
    }
    let t = hand(&mut g, 0, "Demonic Tutor");
    let before = life(&g)[q];
    let hands = g.players[q].hand.len();
    cast_with(&mut g, t, |g| match g.decision {
        Some(Decision::MayPay { .. }) if pay => Action::Yes,
        Some(Decision::MayPay { .. }) => Action::No,
        _ => first(g),
    });
    let gained = life(&g)[q] - before;
    assert_eq!(
        g.players[q].hand.len() - hands,
        gained as usize,
        "a card each time"
    );
    gained
}

#[test]
fn a_forbidden_search_isnt_a_search() {
    supported("Archivist of Oghma");
    for n in [2, 4] {
        assert_eq!(tutor(n, &[], false), 1);
        assert_eq!(tutor(n, &["Stranglehold"], false), 0, "{n} seats: can't search");
        assert_eq!(tutor(n, &["Leonin Arbiter"], false), 0, "{n} seats: not paid");
        assert_eq!(tutor(n, &["Leonin Arbiter"], true), 1, "{n} seats: paid");
        assert_eq!(
            tutor(n, &["Aven Mindcensor"], false),
            1,
            "{n} seats: four cards are searched"
        );
    }
}
// ---------------------------------------------------------------- 14. one search, one shuffle

/// Seat 0 does `start`, taking the first card of each search; how often the Archivist of Oghma of
/// seat `q` triggered, and how many searches were asked.
fn searches(g: &mut Game, q: usize, start: Action) -> (i32, usize) {
    put(g, q, "Archivist of Oghma");
    let before = life(g)[q];
    let mut asked = 0;
    act(g, start);
    run(g, |g| {
        asked += usize::from(matches!(g.decision, Some(Decision::Search { .. })));
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(l[0])
    });
    (life(g)[q] - before, asked)
}

#[test]
fn cultivate_and_its_kin_search_once() {
    for name in [
        "Cultivate",
        "Kodama's Reach",
        "Fork in the Road",
        "Troop of Ponies",
        "Krosan Verge",
    ] {
        supported(name);
        for n in [2, 4] {
            let mut g = game_n(n);
            on_top(&mut g, 0, "Forest");
            let spell = !matches!(name, "Troop of Ponies" | "Krosan Verge");
            let start = if spell {
                Action::Cast(hand(&mut g, 0, name))
            } else {
                let c = put(&mut g, 0, name);
                let l = g.legal_actions();
                *l.iter()
                    .find(|a| matches!(a, Action::Activate(x, _) if *x == c))
                    .expect("its search")
            };
            let lib = g.players[0].library.len();
            let r = searches(&mut g, seat(n), start);
            assert_eq!(r, (1, 2), "{n} seats: {name}: one search (CR 701.23), two cards");
            assert_eq!(g.players[0].library.len(), lib - 2);
        }
    }
}

#[test]
fn aven_mindcensor_shows_cultivate_the_same_four_cards() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        put(&mut g, q, "Aven Mindcensor");
        let fifth = on_top(&mut g, 0, "Forest");
        let mut top = vec![on_top(&mut g, 0, "Mind Stone"), on_top(&mut g, 0, "Mind Stone")];
        top.push(on_top(&mut g, 0, "Island"));
        top.push(on_top(&mut g, 0, "Swamp"));
        let c = hand(&mut g, 0, "Cultivate");
        let mut last = Vec::new();
        cast_with(&mut g, c, |g| {
            let l = g.legal_actions();
            if matches!(g.decision, Some(Decision::Search { .. })) {
                last = l.clone();
            }
            l.iter()
                .copied()
                .find(|a| matches!(a, Action::Pick(_)))
                .unwrap_or(l[0])
        });
        assert!(
            !last.contains(&Action::Pick(fifth)),
            "{n} seats: not the fifth card"
        );
        assert!(last
            .iter()
            .any(|a| matches!(a, Action::Pick(x) if top.contains(x))));
    }
}

#[test]
fn a_kicked_aangs_journey_searches_once() {
    supported("Aang's Journey");
    supported("Go-Shintai of Ancient Wars");
    for n in [2, 4] {
        let mut g = game_n(n);
        let shrine = on_top(&mut g, 0, "Go-Shintai of Ancient Wars");
        let c = hand(&mut g, 0, "Aang's Journey");
        let before = g.players[0].hand.clone();
        let r = searches(&mut g, seat(n), Action::CastKicked(c));
        assert_eq!(r, (1, 2), "{n} seats: one search, two cards");
        let found: Vec<ObjId> = g.players[0].hand.clone();
        let found: Vec<ObjId> = found.into_iter().filter(|x| !before.contains(x)).collect();
        assert_eq!(found.len(), 2, "{n} seats");
        assert!(found.contains(&shrine), "{n} seats: the Shrine card");
        let basics = found.iter().filter(|&&x| g.def_of(x).types.basic);
        assert_eq!(basics.count(), 1, "{n} seats: the basic land card");
    }
}
// ---------------------------------------------------------------- 17. the colors spent

/// `p`'s lands are tapped, but for new ones: `names`, untapped (mana rocks and creatures too).
fn only_mana(g: &mut Game, p: usize, names: &[&str]) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        if g.types_of(x).land {
            g.objects[x.0 as usize].tapped = true;
        }
    }
    for n in names {
        supported(n);
        put(g, p, n);
    }
}

fn hand_size(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Seat 0 casts Painful Truths ({2}{B}) with only this mana; the cards drawn.
fn truths_with(n: usize, mana: &[&str]) -> usize {
    let mut g = game_n(n);
    only_mana(&mut g, 0, mana);
    let truths = hand(&mut g, 0, "Painful Truths");
    let h = hand_size(&g, 0);
    act(&mut g, Action::Cast(truths));
    settle(&mut g);
    assert_eq!(g.obj(truths).zone, Zone::Graveyard);
    let drawn = hand_size(&g, 0) + 1 - h;
    assert_eq!(g.players[0].life, 40 - drawn as i32);
    drawn
}

#[test]
fn mana_that_paid_for_a_signet_isnt_spent_on_the_spell() {
    for n in [2, 4] {
        // The Forest pays for the Signet: its {W}{U} and the Swamp's {B} are spent.
        let one = truths_with(n, &["Swamp", "Forest", "Azorius Signet"]);
        assert_eq!(one, 3, "{n} seats");
        // The Forest pays for the Azorius Signet, and its {W} or {U} for the Dimir Signet.
        let two = truths_with(n, &["Forest", "Azorius Signet", "Dimir Signet"]);
        assert_eq!(two, 3, "{n} seats");
    }
}

#[test]
fn a_devotees_mana_is_what_is_spent() {
    for n in [2, 4] {
        // A Mountain pays the Devotee's {1}; its {B}, the Island's and the other Mountain's are spent.
        let mana = ["Island", "Mountain", "Mountain", "Abzan Devotee"];
        assert_eq!(truths_with(n, &mana), 3, "{n} seats");
    }
}

#[test]
fn a_convoking_creatures_color_isnt_spent() {
    // CR 702.51a: "For each colored mana in this spell's total cost, you may tap an untapped creature
    // of that color you control rather than pay that mana. For each generic mana in this spell's
    // total cost, you may tap an untapped creature you control rather than pay that mana." So no
    // mana is spent for that part, and its color isn't one of the "colors of mana spent to cast it"
    // (converge, an ability word: CR 207.2c; sunburst: CR 702.44a). No Gatherer ruling was found
    // that says it (searched 2026-12-23).
    supported("Conclave Tribunal");
    let (white, blue) = (1, 2);
    for n in [2, 4] {
        for mana in [
            // Both creatures are needed, so nothing is asked.
            &["Plains", "Island", "Shivan Dragon", "Grizzly Bears"][..],
            // The player picks which two convoke.
            &[
                "Plains",
                "Island",
                "Shivan Dragon",
                "Grizzly Bears",
                "Phyrexian Obliterator",
            ],
            // With the Signet's two mana.
            &["Plains", "Azorius Signet", "Shivan Dragon", "Grizzly Bears"],
        ] {
            let mut g = game_n(n);
            only_mana(&mut g, 0, mana);
            let c = hand(&mut g, 0, "Conclave Tribunal"); // {3}{W}
            act(&mut g, Action::Cast(c));
            let mut guard = 0;
            while g.obj(c).zone != Zone::Battlefield {
                guard += 1;
                assert!(guard < 100, "{:?}", g.pending);
                let a = match g.pending {
                    Pending::Priority(_) => Action::PassPriority,
                    _ => first(&g),
                };
                act(&mut g, a);
            }
            assert_eq!(g.colors_spent(c), white | blue, "{n} seats, {mana:?}");
        }
    }
}

#[test]
fn a_free_cast_spends_no_colors_even_after_a_paid_one() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let truths = hand(&mut g, 0, "Painful Truths");
        only_mana(&mut g, 0, &["Swamp", "Island", "Mountain"]);
        act(&mut g, Action::Cast(truths));
        settle(&mut g);
        assert_eq!(g.players[0].life, 37);
        // The same card on top of the library, cast by a cascade.
        supported("Bloodbraid Elf"); // {2}{R}{G}, cascade
        g.players[0].graveyard.retain(|&x| x != truths);
        g.players[0].library.push(truths);
        let o = &mut g.objects[truths.0 as usize];
        o.zone = Zone::Library;
        o.zcc += 1;
        only_mana(&mut g, 0, &["Mountain", "Mountain", "Mountain", "Forest"]);
        let elf = hand(&mut g, 0, "Bloodbraid Elf");
        act(&mut g, Action::Cast(elf));
        let mut cast = false;
        while !g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::FreeCast(_)) {
            let free = matches!(g.pending, Pending::FreeCast(_))
                && g.legal_actions().contains(&Action::Cast(truths));
            let a = match g.pending {
                _ if free => Action::Cast(truths),
                Pending::Priority(_) | Pending::FreeCast(_) => Action::PassPriority,
                _ => first(&g),
            };
            cast |= free;
            act(&mut g, a);
        }
        assert!(cast, "{n} seats");
        assert_eq!(g.obj(truths).zone, Zone::Graveyard);
        assert_eq!(g.players[0].life, 37, "{n} seats: X is 0");
    }
}

#[test]
fn a_copy_had_no_mana_spent_on_it() {
    // Rulings of 2015-08-25: "If a spell with a converge ability is copied, no mana was spent to cast
    // the copy, so the number of colors of mana spent to cast the spell will be zero."
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        let truths = hand(&mut g, 0, "Painful Truths");
        only_mana(&mut g, 0, &["Swamp", "Island", "Mountain"]);
        act(&mut g, Action::Cast(truths));
        respond_only(&mut g, q, "Reverberate", vec![at(truths)]);
        let h = hand_size(&g, q);
        settle(&mut g);
        assert_eq!(
            (g.players[q].life, hand_size(&g, q)),
            (40, h),
            "{n} seats: the copy"
        );
        assert_eq!(g.players[0].life, 37, "{n} seats: the original");
    }
}

#[test]
fn a_copy_of_mythos_of_snapdax_lets_each_player_choose() {
    supported("Mythos of Snapdax");
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        for p in [0, q] {
            put(&mut g, p, "Grizzly Bears");
            put(&mut g, p, "Shivan Dragon");
        }
        only_mana(&mut g, 0, &["Plains", "Plains", "Swamp", "Mountain"]);
        let mythos = hand(&mut g, 0, "Mythos of Snapdax");
        act(&mut g, Action::Cast(mythos));
        respond_only(&mut g, q, "Reverberate", vec![at(mythos)]);
        // {B}{R} was spent on the original only: each player chooses for the copy.
        let mut asked = Vec::new();
        let mut guard = 0;
        while g.creatures(0).count() > 1 || g.creatures(q).count() > 1 {
            guard += 1;
            assert!(guard < 200);
            let a = match g.pending {
                Pending::Decide(p) => {
                    asked.push(p);
                    first(&g)
                }
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
        }
        assert!(asked.contains(&0) && asked.contains(&q), "{n} seats: {asked:?}");
    }
}
// ---------------------------------------------------------------- 23. the X of a source that left

/// Seat 0 casts `name` with X = `x` and it enters; its trigger is on the stack.
fn entered_with_x(g: &mut Game, name: &str, x: u8) -> ObjId {
    supported(name);
    let c = hand(g, 0, name);
    act(g, Action::CastX(c, x));
    while g.obj(c).zone == Zone::Stack {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(!g.items.is_empty(), "{name}'s trigger");
    c
}

#[test]
fn champions_from_beyond_removed_in_response_still_makes_x_heroes() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        let c = entered_with_x(&mut g, "Champions from Beyond", 3);
        respond_only(&mut g, q, "Disenchant", vec![at(c)]);
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Hero").len(), 3, "{n} seats (CR 608.2h)");
    }
}

#[test]
fn a_ravenous_creature_killed_in_response_still_draws() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_with(n, 6);
        let c = entered_with_x(&mut g, "Tyrant Guard", 5);
        let h = hand_size(&g, 0);
        respond_only(&mut g, q, "Swords to Plowshares", vec![at(c)]);
        assert_eq!(g.obj(c).zone, Zone::Exile);
        settle(&mut g);
        assert_eq!(hand_size(&g, 0), h + 1, "{n} seats");
    }
}

#[test]
fn a_ravenous_creature_blinked_in_response_still_draws() {
    for n in [2, 4] {
        let mut g = game_with(n, 6);
        let c = entered_with_x(&mut g, "Tyrant Guard", 5);
        let h = hand_size(&g, 0);
        put(&mut g, 0, "Plains"); // for the Cloudshift, whatever paid for the Tyrant Guard
        respond_only(&mut g, 0, "Cloudshift", vec![at(c)]);
        assert_eq!((g.obj(c).zone, g.obj(c).counters), (Zone::Battlefield, 0));
        settle(&mut g);
        // The first trigger only: the new object's X is 0.
        assert_eq!(hand_size(&g, 0), h + 1, "{n} seats");
    }
}

#[test]
fn wan_shi_tong_killed_in_response_draws_but_gets_no_counters() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        let c = entered_with_x(&mut g, "Wan Shi Tong, Librarian", 4);
        let h = hand_size(&g, 0);
        respond_only(&mut g, q, "Terminate", vec![at(c)]);
        settle(&mut g);
        assert_eq!(hand_size(&g, 0), h + 2, "{n} seats");
        assert_eq!(g.obj(c).counters, 0, "{n} seats: no counters on a card that left");
    }
}

#[test]
fn the_meathook_massacre_destroyed_in_response_still_shrinks_by_x() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        let bears = put(&mut g, q, "Grizzly Bears");
        let c = entered_with_x(&mut g, "The Meathook Massacre", 2);
        respond_only(&mut g, q, "Disenchant", vec![at(c)]);
        settle(&mut g);
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "{n} seats");
    }
}
// ---------------------------------------------------------------- A. a Signet can't pay for itself

/// Whether seat 0 may cast `name` with only this mana.
fn castable_with(n: usize, mana: &[&str], name: &str) -> bool {
    supported(name);
    let mut g = game_n(n);
    put(&mut g, seat(n), "Grizzly Bears"); // something to target
    only_mana(&mut g, 0, mana);
    let c = hand(&mut g, 0, name);
    g.legal_actions().contains(&Action::Cast(c))
}

#[test]
fn a_signet_alone_pays_for_nothing() {
    // {1}, {T}: Add {W}{U}. Its {1} has to be there before its mana is (CR 601.2g, 605.3a).
    for n in [2, 4] {
        for name in ["Sol Ring", "Swords to Plowshares"] {
            assert!(!castable_with(n, &["Azorius Signet"], name), "{n} seats, {name}");
        }
        assert!(
            castable_with(n, &["Mountain", "Azorius Signet"], "Mind Stone"),
            "{n} seats"
        );
    }
}

#[test]
fn two_signets_alone_pay_for_nothing() {
    for n in [2, 4] {
        for name in ["Sol Ring", "Mind Stone"] {
            let castable = castable_with(n, &["Azorius Signet", "Dimir Signet"], name);
            assert!(!castable, "{n} seats, {name}");
        }
    }
}

#[test]
fn a_filter_land_alone_pays_for_no_colored_spell() {
    // Mystic Gate: {T}: Add {C}. {W/U}, {T}: Add {W}{W}, {W}{U}, or {U}{U}.
    for n in [2, 4] {
        assert!(
            !castable_with(n, &["Mystic Gate"], "Swords to Plowshares"),
            "{n} seats"
        );
        assert!(castable_with(n, &["Mystic Gate"], "Sol Ring"), "{n} seats: {{C}}");
        assert!(
            castable_with(n, &["Mystic Gate", "Island"], "Swords to Plowshares"),
            "{n} seats"
        );
        // The Mountain can't pay its {W/U}.
        assert!(
            !castable_with(n, &["Mystic Gate", "Mountain"], "Swords to Plowshares"),
            "{n} seats"
        );
    }
}

#[test]
fn a_signets_one_is_paid_with_a_land() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bears = put(&mut g, seat(n), "Grizzly Bears");
        only_mana(&mut g, 0, &[]);
        let mountain = put(&mut g, 0, "Mountain");
        let signet = put(&mut g, 0, "Azorius Signet");
        let swords = hand(&mut g, 0, "Swords to Plowshares");
        act(&mut g, Action::Cast(swords));
        run(&mut g, want(vec![at(bears)]));
        assert_eq!(g.obj(bears).zone, Zone::Exile);
        assert!(g.obj(signet).tapped, "{n} seats: the {{W}}");
        assert!(g.obj(mountain).tapped, "{n} seats: the Signet's {{1}}");
    }
}

// ---------------------------------------------------------------- B. convoking isn't spending mana

/// Seat 0 casts Conclave Tribunal ({3}{W}) with a Plains, an Island and two convoking creatures, with
/// `watcher` on the battlefield: two mana is spent (CR 702.51a).
fn half_convoked(n: usize, watcher: &str) -> (Game, ObjId) {
    supported(watcher);
    supported("Conclave Tribunal");
    let mut g = game_n(n);
    let w = put(&mut g, 0, watcher);
    only_mana(&mut g, 0, &["Plains", "Island", "Shivan Dragon", "Grizzly Bears"]);
    let c = hand(&mut g, 0, "Conclave Tribunal");
    act(&mut g, Action::Cast(c));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    (g, w)
}

#[test]
fn convoked_mana_isnt_in_the_amount_spent() {
    // "You may draw X cards, where X is the amount of mana spent to cast that spell."
    for n in [2, 4] {
        let lib = half_convoked_library(n);
        assert_eq!(lib, 2, "{n} seats");
    }
}

fn half_convoked_library(n: usize) -> usize {
    let full = game_n(n).players[0].library.len();
    let (g, _) = half_convoked(n, "Uncover the Moon-Letters");
    full - g.players[0].library.len()
}

#[test]
fn convoked_mana_isnt_at_least_four_spent() {
    // "Whenever you cast a noncreature spell, if at least four mana was spent to cast it, ..."
    for n in [2, 4] {
        let (g, sahagin) = half_convoked(n, "Sahagin");
        assert_eq!(g.obj(sahagin).counters, 0, "{n} seats");
    }
}

#[test]
fn convoked_mana_isnt_expended() {
    // "Whenever you expend 4, this creature deals 2 damage to each opponent." (CR 700.14)
    for n in [2, 4] {
        let (g, _) = half_convoked(n, "Teapot Slinger");
        assert_eq!(life(&g), vec![40; n], "{n} seats");
    }
}

#[test]
fn a_green_creatures_convoke_isnt_green_mana() {
    // Plaxmanta ({1}{U}): "When this creature enters, sacrifice it unless {G} was spent to cast it."
    supported("Plaxmanta");
    for n in [2, 4] {
        for (mana, green) in [(["Island", "Grizzly Bears"], false), (["Island", "Forest"], true)] {
            let mut g = game_n(n);
            let room = hand(&mut g, 0, "Dazzling Theater // Prop Room"); // creature spells have convoke
            cast_with(&mut g, room, first);
            only_mana(&mut g, 0, &mana);
            let c = hand(&mut g, 0, "Plaxmanta");
            act(&mut g, Action::Cast(c));
            settle(&mut g);
            let stays = g.obj(c).zone == Zone::Battlefield;
            assert_eq!(stays, green, "{n} seats: {mana:?}");
        }
    }
}
// ---------------------------------------------------------------- Time Lord, one creature type

#[test]
fn time_lord_is_one_creature_type() {
    // CR 205.3m: "One creature type is two words long: Time Lord. All other creature types are one
    // word long".
    for name in ["The Sixth Doctor", "Universal Automaton", "Vanquisher's Banner"] {
        supported(name);
    }
    let defs = &set("CMD").unwrap().defs;
    assert_eq!(defs[cid("The Sixth Doctor")].subtypes, ["Time Lord", "Doctor"]);
    assert_eq!(defs[cid("River Song")].subtypes, ["Human", "Time Lord", "Rogue"]);
    for n in [2, 4] {
        let mut g = game_n(n);
        let doctor = put(&mut g, 0, "The Sixth Doctor");
        let changeling = put(&mut g, 0, "Universal Automaton");
        assert!(g.has_subtype(doctor, "Time Lord") && g.has_subtype(changeling, "Time Lord"));
        assert!(!g.has_subtype(doctor, "Time") && !g.has_subtype(doctor, "Lord"));
        let banner = hand(&mut g, 0, "Vanquisher's Banner"); // "choose a creature type"
        act(&mut g, Action::Cast(banner));
        let mut offered = Vec::new();
        run(&mut g, |g| {
            offered.extend(g.creature_type_options());
            first(g)
        });
        let has = |t: &str| offered.iter().any(|o| o == t);
        assert!(has("Time Lord") && has("Doctor"), "{n} seats: {offered:?}");
        assert!(!has("Time") && !has("Lord"), "{n} seats: {offered:?}");
    }
}
// ---------------------------------------------------------------- B, K'rrik: life isn't mana

#[test]
fn life_paid_for_krriks_black_isnt_mana_spent() {
    // "For each {B} in a cost, you may pay 2 life rather than pay that mana."
    for name in [
        "K'rrik, Son of Yawgmoth",
        "Phyrexian Arena",
        "Uncover the Moon-Letters",
    ] {
        supported(name);
    }
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "K'rrik, Son of Yawgmoth");
        put(&mut g, 0, "Uncover the Moon-Letters");
        only_mana(&mut g, 0, &["Mountain"]);
        let library = g.players[0].library.len();
        let arena = hand(&mut g, 0, "Phyrexian Arena"); // {1}{B}{B}
        act(&mut g, Action::Cast(arena));
        run(&mut g, yes_or_first);
        assert_eq!(g.obj(arena).zone, Zone::Battlefield);
        assert_eq!(g.players[0].life, 36, "{n} seats: {{B}}{{B}} was life");
        assert_eq!(
            library - g.players[0].library.len(),
            1,
            "{n} seats: one mana was spent"
        );
    }
}

// ---------------------------------------------------------------- 18. deathtouch with -1/-1 counters

/// `name` (seat 0's, wearing a Basilisk Collar) fights a 10/10 of seat `q`'s; whether that one died.
fn deathtouch_fight(n: usize, name: &str) -> bool {
    for c in [name, "Basilisk Collar", "Clash of Titans"] {
        supported(c);
    }
    let q = seat(n);
    let mut g = game_n(n);
    let mine = put(&mut g, 0, name);
    let collar = put(&mut g, 0, "Basilisk Collar");
    let zcc = g.obj(mine).zcc;
    g.objects[collar.0 as usize].attached_to = Some((mine, zcc));
    let dragon = put(&mut g, q, "Shivan Dragon"); // 5/5
    set_counters(&mut g, dragon, 5, 0);
    let clash = hand(&mut g, 0, "Clash of Titans");
    cast_with(
        &mut g,
        clash,
        pick(vec![Target::Object(mine), Target::Object(dragon)]),
    );
    g.obj(dragon).zone == Zone::Graveyard
}

#[test]
fn deathtouch_kills_through_infect_and_wither() {
    // CR 702.2b, 704.5h: it's enough that it was dealt damage; none has to be marked on it.
    for n in [2, 4] {
        assert!(deathtouch_fight(n, "Plague Stinger"), "{n} seats: infect");
        assert!(deathtouch_fight(n, "Midnight Banshee"), "{n} seats: wither");
    }
}

// ---------------------------------------------------------------- 19. infect damage to a player

#[test]
fn infect_damage_to_a_player_is_damage_dealt_to_them() {
    // CR 120.3b: poison counters are what the damage does; it's dealt all the same.
    for name in ["Plague Stinger", "Curiosity"] {
        supported(name);
    }
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let stinger = put(&mut g, 0, "Plague Stinger");
        let curiosity = hand(&mut g, 0, "Curiosity");
        cast_with(&mut g, curiosity, pick(vec![Target::Object(stinger)]));
        attack_with(&mut g, &[stinger], q);
        let h = hand_size(&g, 0);
        let mut guard = 0;
        while g.step != Step::Main2 {
            guard += 1;
            assert!(guard < 200, "{:?}", g.pending);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                _ => yes_or_first(&g),
            };
            act(&mut g, a);
        }
        assert_eq!(g.players[q].poison, 1);
        assert_eq!(life(&g), vec![40; n], "poison counters, not life");
        assert_eq!(hand_size(&g, 0), h + 1, "{n} seats: Curiosity");
    }
}

// ---------------------------------------------------------------- 20 to 22. other players' untap steps

#[test]
fn a_skipped_untap_step_untaps_nothing_of_anyone() {
    // CR 614.10: to skip a step is to do nothing instead of it, so there's no "during each other
    // player's untap step".
    for name in ["Stasis", "Seedborn Muse", "Drumbellower", "Bender's Waterskin"] {
        supported(name);
    }
    for n in [2, 4] {
        for untapper in ["Seedborn Muse", "Drumbellower"] {
            for stasis in [false, true] {
                let mut g = game_n(n);
                put(&mut g, 0, untapper);
                let bears = put(&mut g, 0, "Grizzly Bears");
                let skin = put(&mut g, 0, "Bender's Waterskin");
                if stasis {
                    put(&mut g, 0, "Stasis");
                }
                tap(&mut g, bears);
                tap(&mut g, skin);
                turn_of(&mut g, 4, 1);
                assert_eq!(g.obj(bears).tapped, stasis, "{n} seats, {untapper}");
                assert_eq!(g.obj(skin).tapped, stasis, "{n} seats, Bender's Waterskin");
            }
        }
    }
}

#[test]
fn savor_the_moments_turn_has_no_untap_step_for_seedborn_muse() {
    supported("Savor the Moment");
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        put(&mut g, q, "Seedborn Muse");
        let bears = put(&mut g, q, "Grizzly Bears");
        tap(&mut g, bears);
        let savor = hand(&mut g, 0, "Savor the Moment");
        cast_with(&mut g, savor, first);
        turn_of(&mut g, 4, 0);
        assert!(g.obj(bears).tapped, "{n} seats: skipped");
    }
}

#[test]
fn benders_waterskin_loses_one_stun_counter_instead() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let skin = put(&mut g, 0, "Bender's Waterskin");
        tap(&mut g, skin);
        set_counters(&mut g, skin, 0, 2);
        turn_of(&mut g, 4, 1);
        assert!(g.obj(skin).tapped, "{n} seats (CR 122.1d)");
        assert_eq!(g.obj(skin).stun, 1, "{n} seats: one untap step, one counter");
    }
}

#[test]
fn drumbellower_and_waterskin_make_things_become_untapped() {
    // Mesmeric Orb: "Whenever a permanent becomes untapped, that permanent's controller mills a card."
    supported("Mesmeric Orb");
    for n in [2, 4] {
        let q = seat(n);
        for name in ["Drumbellower", "Bender's Waterskin"] {
            let mut g = game_n(n);
            put(&mut g, q, "Mesmeric Orb");
            let x = put(&mut g, 0, name);
            tap(&mut g, x);
            let library = g.players[0].library.len();
            turn_of(&mut g, 4, 1);
            assert!(!g.obj(x).tapped);
            assert_eq!(library - g.players[0].library.len(), 1, "{n} seats, {name}");
        }
    }
}

// ---------------------------------------------------------------- B: improvise, increment, opus, an emblem

/// Seat 0 casts Reverse Engineer ({3}{U}{U}, improvise) with two Islands and three artifacts that make
/// no mana, with `watcher` on the battlefield with two +1/+1 counters: two mana is spent.
fn improvised(n: usize, watcher: &str) -> (Game, ObjId) {
    let collar = "Basilisk Collar";
    for name in [watcher, "Reverse Engineer", collar] {
        supported(name);
    }
    let mut g = game_n(n);
    let w = put(&mut g, 0, watcher);
    set_counters(&mut g, w, 2, 0);
    only_mana(&mut g, 0, &["Island", "Island", collar, collar, collar]);
    let c = hand(&mut g, 0, "Reverse Engineer");
    act(&mut g, Action::Cast(c));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert!(
        named(&g, 0, collar).iter().all(|&x| g.obj(x).tapped),
        "they improvised"
    );
    (g, w)
}

#[test]
fn improvised_mana_isnt_spent_for_increment() {
    // Increment: "Whenever you cast a spell, if the amount of mana you spent is greater than this
    // creature's power or toughness, put a +1/+1 counter on this creature." Improvise, CR 702.126a:
    // "you may tap an untapped artifact you control rather than pay that mana."
    for n in [2, 4] {
        let (g, colony) = improvised(n, "Cuboid Colony"); // 3/3
        assert_eq!(g.obj(colony).counters, 2, "{n} seats: 2 isn't greater than 3");
        // With mana alone, five is.
        let mut g = game_n(n);
        let colony = put(&mut g, 0, "Cuboid Colony");
        set_counters(&mut g, colony, 2, 0);
        let c = hand(&mut g, 0, "Reverse Engineer");
        cast_with(&mut g, c, yes_or_first);
        assert_eq!(g.obj(colony).counters, 3, "{n} seats");
    }
}

#[test]
fn convoked_mana_isnt_spent_for_increment() {
    supported("Conclave Tribunal");
    for n in [2, 4] {
        let mut g = game_n(n);
        let colony = put(&mut g, 0, "Cuboid Colony");
        set_counters(&mut g, colony, 2, 0);
        tap(&mut g, colony); // it doesn't convoke
        only_mana(&mut g, 0, &["Plains", "Island", "Shivan Dragon", "Grizzly Bears"]);
        let c = hand(&mut g, 0, "Conclave Tribunal"); // {3}{W}
        cast_with(&mut g, c, yes_or_first);
        assert_eq!(g.obj(colony).counters, 2, "{n} seats: two mana was spent");
    }
}

#[test]
fn improvised_mana_isnt_spent_for_opus() {
    // "If five or more mana was spent to cast that spell, create a token that's a copy of this
    // creature."
    for n in [2, 4] {
        let (g, _) = improvised(n, "Colorstorm Stallion");
        assert_eq!(named(&g, 0, "Colorstorm Stallion").len(), 1, "{n} seats");
        let mut g = game_n(n);
        put(&mut g, 0, "Colorstorm Stallion");
        let c = hand(&mut g, 0, "Reverse Engineer");
        cast_with(&mut g, c, yes_or_first);
        let all = named(&g, 0, "Colorstorm Stallion").len();
        assert_eq!(all, 2, "{n} seats: five mana");
    }
}

#[test]
fn convoked_mana_isnt_in_chandras_emblems_damage() {
    // "Whenever you cast a red spell, this emblem deals X damage to any target, where X is the amount
    // of mana spent to cast that spell."
    for name in ["Chandra, Dressed to Kill", "Stoke the Flames"] {
        supported(name);
    }
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        let chandra = put(&mut g, 0, "Chandra, Dressed to Kill");
        g.objects[chandra.0 as usize].loyalty = 7;
        act(&mut g, Action::Loyalty(chandra, 2));
        run(&mut g, first);
        only_mana(
            &mut g,
            0,
            &["Mountain", "Mountain", "Grizzly Bears", "Grizzly Bears"],
        );
        let stoke = hand(&mut g, 0, "Stoke the Flames"); // {2}{R}{R}, 4 damage
        act(&mut g, Action::Cast(stoke));
        run(&mut g, want(vec![player(q)]));
        assert_eq!(g.obj(stoke).zone, Zone::Graveyard);
        assert_eq!(g.players[q].life, 40 - 4 - 2, "{n} seats: two mana was spent");
    }
}

// ---------------------------------------------------------------- what only paid for a Signet (4)

/// Seat 0 casts Wistfulness ({3}{G/U}{G/U}) with this mana; whether {G}{G} was spent on it: "exile
/// target artifact or enchantment an opponent controls".
fn green_green_with(n: usize, mana: &[&str]) -> bool {
    supported("Wistfulness");
    let mut g = game_n(n);
    let ring = put(&mut g, seat(n), "Sol Ring");
    only_mana(&mut g, 0, mana);
    let c = hand(&mut g, 0, "Wistfulness");
    act(&mut g, Action::Cast(c));
    run(&mut g, want(vec![at(ring)]));
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    g.obj(ring).zone == Zone::Exile
}

#[test]
fn green_mana_that_paid_for_a_signet_isnt_green_mana_spent() {
    let signet = "Azorius Signet"; // {W}{U}
    for n in [2, 4] {
        // One of the two Forests has to pay for the first Signet.
        let forced = ["Forest", "Forest", signet, signet, signet];
        assert!(!green_green_with(n, &forced), "{n} seats");
        // The Plains can: the player spends both {G} on the spell.
        let free = ["Forest", "Forest", "Plains", signet, signet];
        assert!(green_green_with(n, &free), "{n} seats");
    }
}

#[test]
fn snow_mana_that_paid_for_a_signet_isnt_snow_mana_spent() {
    // "You gain 1 life for each {S} spent to cast this spell."
    supported("Search for Glory"); // {2}{W}
    let (snow, signet) = ("Snow-Covered Island", "Azorius Signet");
    for n in [2, 4] {
        for (mana, spent) in [
            ([snow, snow, signet], 1),
            ([snow, "Island", signet], 1), // the Island pays for the Signet
            ([snow, snow, "Plains"], 2),
        ] {
            let mut g = game_n(n);
            only_mana(&mut g, 0, &mana);
            let c = hand(&mut g, 0, "Search for Glory");
            cast_with(&mut g, c, first);
            assert_eq!(g.players[0].life, 40 + spent, "{n} seats: {mana:?}");
        }
    }
}

#[test]
fn a_snow_artifact_that_improvises_isnt_snow_mana_spent() {
    for name in ["Phyrexian Soulgorger", "Inspiring Statuary", "Search for Glory"] {
        supported(name);
    }
    for n in [2, 4] {
        let mut g = game_n(n);
        only_mana(
            &mut g,
            0,
            &["Snow-Covered Island", "Plains", "Phyrexian Soulgorger"],
        );
        let statuary = put(&mut g, 0, "Inspiring Statuary"); // nonartifact spells have improvise
        tap(&mut g, statuary);
        let c = hand(&mut g, 0, "Search for Glory");
        cast_with(&mut g, c, first);
        assert_eq!(g.players[0].life, 41, "{n} seats");
    }
}

#[test]
fn colorless_mana_that_paid_for_a_signet_isnt_colorless_mana_spent() {
    // Desecrate Reality ({7}): "Adamant — If at least three colorless mana was spent to cast this
    // spell, return a permanent card with an odd mana value from your graveyard to the battlefield."
    let (w, s) = ("Wastes", "Azorius Signet");
    for name in [w, s, "Desecrate Reality"] {
        supported(name);
    }
    for n in [2, 4] {
        for (mana, returned) in [
            ([w, w, w, s, s, s, s], false), // a Wastes pays for the first Signet: two {C} at most
            ([w, w, w, "Plains", s, s, s], true), // the Plains does
        ] {
            let mut g = game_n(n);
            only_mana(&mut g, 0, &mana);
            let elves = graveyard(&mut g, 0, "Llanowar Elves");
            let c = hand(&mut g, 0, "Desecrate Reality");
            act(&mut g, Action::Cast(c));
            run(&mut g, |g| {
                let l = g.legal_actions();
                if l.contains(&Action::Pick(elves)) {
                    Action::Pick(elves)
                } else if matches!(g.pending, Pending::ChooseTarget(_)) && l.contains(&Action::No) {
                    Action::No
                } else {
                    yes_or_first(g)
                }
            });
            let back = g.obj(elves).zone == Zone::Battlefield;
            assert_eq!(back, returned, "{n} seats: {mana:?}");
        }
    }
}

// ---------------------------------------------------------------- devotion and back faces (1)

const LILIANA: &str = "Liliana, Heretical Healer // Liliana, Defiant Necromancer"; // {1}{B}{B}
const TERGRID: &str = "Tergrid, God of Fright // Tergrid's Lantern"; // {3}{B}{B}, {3}{B}

#[test]
fn a_transformed_permanent_has_no_symbols_for_devotion() {
    // CR 700.5: devotion counts the mana symbols "among the mana costs of permanents that player
    // controls". CR 202.3b gives a back face the front's mana value, not its mana cost.
    for name in [LILIANA, "Gray Merchant of Asphodel"] {
        supported(name);
    }
    for n in [2, 4] {
        for back in [false, true] {
            let mut g = game_n(n);
            let l = put(&mut g, 0, LILIANA);
            if back {
                let o = &mut g.objects[l.0 as usize];
                o.transformed = true;
                o.loyalty = 3;
            }
            let merchant = hand(&mut g, 0, "Gray Merchant of Asphodel"); // {3}{B}{B}
            cast_with(&mut g, merchant, first);
            let x = if back { 2 } else { 4 };
            let mut lives = vec![40 - x; n];
            lives[0] = 40 + x * (n as i32 - 1);
            assert_eq!(life(&g), lives, "{n} seats, back face up: {back}");
        }
    }
}

#[test]
fn a_modal_back_face_has_its_own_symbols_for_devotion() {
    supported(TERGRID);
    let black = [false, false, true, false, false];
    for n in [2, 4] {
        let mut g = game_n(n);
        let t = put(&mut g, 0, TERGRID);
        assert_eq!(g.devotion(0, black), 2, "{n} seats");
        g.objects[t.0 as usize].transformed = true;
        assert_eq!(g.devotion(0, black), 1, "{n} seats: Tergrid's Lantern");
    }
}

#[test]
fn a_copy_of_a_back_face_has_mana_value_0() {
    // CR 202.3b: "If a permanent or spell is a copy of the back face of a nonmodal double-faced object
    // ..., the mana value of the copy is 0."
    let hulk = "Jennifer Walters // The Sensational She-Hulk"; // {1}{W}
    supported("Zygon Infiltrator");
    for n in [2, 4] {
        let mut g = game_n(n);
        let hulk = put(&mut g, seat(n), hulk);
        g.objects[hulk.0 as usize].transformed = true;
        let copier = put(&mut g, 0, "Zygon Infiltrator");
        act(&mut g, Action::Activate(copier, 0));
        run(&mut g, want(vec![at(hulk)]));
        assert_eq!(g.def_of(copier).name, g.def_of(hulk).name, "{n} seats");
        assert_eq!(g.def_of(copier).cost.mana_value(), 0, "{n} seats");
        assert_eq!(g.def_of(hulk).cost.mana_value(), 2, "{n} seats");
        assert_eq!(g.devotion(0, [true, false, false, false, false]), 0, "{n} seats");
    }
}

// ---------------------------------------------------------------- deathtouch, once checked (3)

/// `name` attached to `c`.
fn wear(g: &mut Game, p: usize, name: &str, c: ObjId) -> ObjId {
    supported(name);
    let e = put(g, p, name);
    let zcc = g.obj(c).zcc;
    g.objects[e.0 as usize].attached_to = Some((c, zcc));
    e
}

#[test]
fn deathtouch_damage_doesnt_wait_for_indestructible_to_end() {
    // CR 702.2b: "A creature with toughness greater than 0 that's been dealt damage by a source with
    // deathtouch since the last time state-based actions were checked is destroyed as a state-based
    // action." CR 704.5h: "If a creature has toughness greater than 0, and it's been dealt damage by a
    // source with deathtouch since the last time state-based actions were checked, that creature is
    // destroyed." They were checked while it was indestructible, so it isn't destroyed later.
    for n in [2, 4] {
        for plated in [true, false] {
            let q = seat(n);
            let mut g = game_n(n);
            let mine = put(&mut g, 0, "Grizzly Bears");
            let dragon = put(&mut g, q, "Shivan Dragon"); // 5/5
            wear(&mut g, 0, "Basilisk Collar", mine);
            let plate = plated.then(|| wear(&mut g, q, "Darksteel Plate", dragon));
            let clash = hand(&mut g, 0, "Clash of Titans");
            let fight = vec![Target::Object(mine), Target::Object(dragon)];
            cast_with(&mut g, clash, pick(fight));
            let Some(plate) = plate else {
                assert_eq!(g.obj(dragon).zone, Zone::Graveyard, "{n} seats");
                continue;
            };
            assert_eq!(g.obj(dragon).zone, Zone::Battlefield, "{n} seats: indestructible");
            assert_eq!(g.obj(dragon).damage, 2);
            // The Plate comes off, and state-based actions are checked again.
            g.objects[plate.0 as usize].attached_to = None;
            assert!(!g.keywords(dragon).has(Keywords::INDESTRUCTIBLE));
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, bolt, pick(vec![Target::Player(q)]));
            assert_eq!(g.players[q].life, 37);
            assert_eq!(
                g.obj(dragon).zone,
                Zone::Battlefield,
                "{n} seats: 2 damage on a 5/5"
            );
            // New damage with deathtouch does destroy it.
            let again = hand(&mut g, 0, "Clash of Titans");
            let other = put(&mut g, 0, "Grizzly Bears");
            wear(&mut g, 0, "Basilisk Collar", other);
            let fight = vec![Target::Object(other), Target::Object(dragon)];
            cast_with(&mut g, again, pick(fight));
            assert_eq!(g.obj(dragon).zone, Zone::Graveyard, "{n} seats");
        }
    }
}

// ---------------------------------------------------------------- the same card cast again (5)

#[test]
fn a_waiting_trigger_remembers_the_first_casts_x() {
    // CR 608.2h: "that spell" is the one that triggered it, as it last existed on the stack, not the
    // spell the same card has become since (CR 400.7).
    for name in ["Metallurgic Summonings", "Remand", "Stroke of Genius"] {
        supported(name);
    }
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_with(n, 12);
        put(&mut g, 0, "Metallurgic Summonings");
        let s = hand(&mut g, 0, "Stroke of Genius"); // {X}{2}{U}
        for x in [6, 4] {
            // In response to its trigger, back to hand.
            act(&mut g, Action::CastX(s, x));
            act(&mut g, player(q));
            respond_only(&mut g, 0, "Remand", vec![at(s)]);
            assert_eq!(g.obj(s).zone, Zone::Hand);
        }
        act(&mut g, Action::CastX(s, 1));
        run(&mut g, want(vec![player(q)]));
        let made = g.permanents(0).filter(|&x| g.is_token(x));
        let mut made: Vec<i32> = made.map(|x| g.power(x)).collect();
        made.sort_unstable();
        // (Remand itself: 2, twice.)
        assert_eq!(made, [2, 2, 4, 7, 9], "{n} seats");
    }
}

#[test]
fn a_waiting_increment_trigger_remembers_the_first_casts_mana() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = game_n(n);
        let colony = put(&mut g, 0, "Cuboid Colony");
        set_counters(&mut g, colony, 3, 0); // 4/4
        let s = hand(&mut g, 0, "Stroke of Genius");
        act(&mut g, Action::CastX(s, 6)); // nine mana
        act(&mut g, player(q));
        respond_only(&mut g, 0, "Remand", vec![at(s)]);
        assert_eq!(g.obj(s).zone, Zone::Hand);
        act(&mut g, Action::CastX(s, 1)); // four mana
        run(&mut g, want(vec![player(q)]));
        assert_eq!(g.obj(colony).counters, 4, "{n} seats: only the first");
    }
}

// ---------------------------------------------------------------- 23, lane B's "if": X is 5 or more

#[test]
fn a_dead_creatures_own_x_counts_for_an_if_in_its_effect() {
    // "When this creature dies, if X is 5 or more, you gain 3 life", with the "if" read as it resolves
    // (`W3cBCond::Holds`): X as the creature last was (CR 107.3m, 608.2h). No card has it yet.
    static FIVE: W3cBCond = W3cBCond::Holds(Condition::XAtLeast(5));
    static GAIN: [Effect; 1] = [Effect::GainLife { who: Who::You, n: 3 }];
    for n in [2, 4] {
        for x in [4, 5] {
            let mut g = game_n(n);
            let mut defs = (*g.defs).clone();
            let effect = W3cBEffect::If {
                cond: &FIVE,
                then: &GAIN,
                otherwise: &[],
            };
            defs[cid("Grizzly Bears")].triggers.push(Trigger {
                when: When::Dies,
                ability: Ability::new(vec![], vec![Effect::LaneW3cB(effect)]),
            });
            g.defs = Arc::new(defs);
            let bears = put(&mut g, 0, "Grizzly Bears");
            g.objects[bears.0 as usize].x = x;
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, bolt, pick(vec![Target::Object(bears)]));
            assert_eq!(g.obj(bears).zone, Zone::Graveyard);
            let life = if x == 5 { 43 } else { 40 };
            assert_eq!(g.players[0].life, life, "{n} seats, X = {x}");
        }
    }
}
