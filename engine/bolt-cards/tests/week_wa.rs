//! Cards week 12-20, lane WA (the generated Oloro deck, NL 3643). Scripts in
//! src/scripts/week_wa.rs. Helpers copied from tests/wanted_a.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with the first legal one.
fn attack(g: &mut Game, attacker: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// The top `n` cards of `p`'s library (top first).
fn top_cards(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    g.players[p].library.iter().rev().take(n).copied().collect()
}

/// Like `run`, answering targets with `t` (else the first), `Yes`/`No` with `yes`.
fn answer(t: Option<Target>, yes: bool) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if let Some(t) = t {
            if l.contains(&Action::Target(t)) {
                return Action::Target(t);
            }
        }
        let want = if yes { Action::Yes } else { Action::No };
        if l.contains(&want) {
            want
        } else {
            l[0]
        }
    }
}

/// Seat 0 casts Last Kiss at `victim` (2 damage, gain 2 life), answering `Yes`/`No` with `yes`.
fn last_kiss(g: &mut Game, victim: ObjId, yes: bool) {
    let k = hand(g, 0, "Last Kiss");
    cast_with(g, k, answer(Some(Target::Object(victim)), yes));
}

/// Seat 0 gains 4 life: Invoke the Divine on its own Sol Ring.
fn gain_four(g: &mut Game, yes: bool) {
    let ring = put(g, 0, "Sol Ring");
    let c = hand(g, 0, "Invoke the Divine");
    cast_with(g, c, answer(Some(Target::Object(ring)), yes));
}

/// Passes to the end of seat 0's turn (its end step's triggers resolved), answering with `yes`.
fn to_end_of_turn(g: &mut Game, yes: bool) {
    let mut f = answer(None, yes);
    let mut guard = 0;
    while g.active == 0 && g.step != Step::Cleanup {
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

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

#[test]
fn every_lane_week_wa_card_is_supported() {
    // Parked (need engine pieces), so not listed: Commissar Severina Raine, Defiling Daemogoth,
    // Essence Pulse, Glass-Cast Heart, Grave Venerations, Kaito, Dancing Shadow, Ob Nixilis of the
    // Black Oath, Relic Vial, Restless Bloodseeker // Bloodsoaked Reveler, Sigarda's Splendor,
    // Sorin, Grim Nemesis, South Wind Avatar, Unholy Annex // Ritual Chamber.
    for &name in bolt_cards::scripts::WEEK_WA_SCRIPTED {
        supported(name);
    }
}

#[test]
fn indulging_patrician_drains_each_opponent_three_only_after_three_life_gained() {
    for (gain4, lost) in [(true, 3), (false, 0)] {
        let mut g = multi(4);
        let p = put(&mut g, 0, "Indulging Patrician");
        let kw = g.keywords(p);
        assert!(kw.has(Keywords::FLYING) && kw.has(Keywords::LIFELINK));
        if gain4 {
            gain_four(&mut g, false);
        } else {
            let bears = put(&mut g, 1, "Grizzly Bears");
            last_kiss(&mut g, bears, false); // only 2
        }
        let before = life(&g);
        to_end_of_turn(&mut g, false);
        for q in 1..4 {
            assert_eq!(life(&g)[q], before[q] - lost, "seat {q}");
        }
    }
}

#[test]
fn shroudstomper_drains_two_and_draws_on_enter_and_on_attack() {
    let mut g = multi(4);
    let s = hand(&mut g, 0, "Shroudstomper");
    let (before, cards) = (life(&g), lib(&g, 0));
    cast_with(&mut g, s, first);
    assert_eq!(g.obj(s).zone, Zone::Battlefield);
    assert!(g.keywords(s).has(Keywords::DEATHTOUCH));
    assert_eq!(life(&g)[0], before[0] + 2, "2, not 2 per opponent");
    for q in 1..4 {
        assert_eq!(life(&g)[q], before[q] - 2, "seat {q}");
    }
    assert_eq!(lib(&g, 0), cards - 1);

    let mut g = game2();
    let s = put(&mut g, 0, "Shroudstomper");
    let (before, cards) = (life(&g), lib(&g, 0));
    attack(&mut g, s, 1);
    assert_eq!(life(&g)[0], before[0] + 2);
    assert_eq!(
        life(&g)[1],
        before[1] - 2 - 5,
        "the trigger, then 5 combat damage"
    );
    assert_eq!(lib(&g, 0), cards - 1);
}

#[test]
fn markov_purifier_may_pay_two_to_draw_after_gaining_life() {
    for (gain, yes, drew) in [(true, true, 1), (true, false, 0), (false, true, 0)] {
        let mut g = game2();
        let m = put(&mut g, 0, "Markov Purifier");
        assert!(g.keywords(m).has(Keywords::LIFELINK));
        if gain {
            let bears = put(&mut g, 1, "Grizzly Bears");
            last_kiss(&mut g, bears, yes);
        }
        let cards = lib(&g, 0);
        let mut asked = false;
        let mut guard = 0;
        while g.active == 0 && g.step != Step::Cleanup {
            guard += 1;
            assert!(guard < 2000);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                _ => {
                    let l = g.legal_actions();
                    if l.contains(&Action::Yes) {
                        asked = true;
                    }
                    answer(None, yes)(&g)
                }
            };
            act(&mut g, a);
        }
        assert_eq!(asked, gain, "offered only after gaining life (gain {gain})");
        assert_eq!(lib(&g, 0), cards - drew, "gain {gain}, pay {yes}");
    }
}

#[test]
fn intimidation_campaign_drains_draws_and_may_return_on_a_crime() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Intimidation Campaign");
    let (before, cards) = (life(&g), lib(&g, 0));
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(life(&g)[0], before[0] + 1, "1, not 1 per opponent");
    for q in 1..4 {
        assert_eq!(life(&g)[q], before[q] - 1, "seat {q}");
    }
    assert_eq!(lib(&g, 0), cards - 1);
    // Targeting your own creature is no crime; an opponent's is.
    let mine = put(&mut g, 0, "Grizzly Bears");
    last_kiss(&mut g, mine, true);
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "no crime");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    last_kiss(&mut g, theirs, false);
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "the player declined");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    last_kiss(&mut g, theirs, true);
    assert_eq!(g.obj(c).zone, Zone::Hand, "returned to its owner's hand");
}

#[test]
fn syndicate_heavy_extorts_and_investigates_after_four_life() {
    // Extort paid: Last Kiss's 2 and extort's 1 make 3, not enough for a Clue.
    let mut g = game2();
    put(&mut g, 0, "Syndicate Heavy");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let before = life(&g);
    last_kiss(&mut g, bears, true);
    assert_eq!(life(&g), vec![before[0] + 3, before[1] - 1], "extort drained 1");
    to_end_of_turn(&mut g, false);
    assert!(tokens(&g, 0, "Clue").is_empty(), "3 life isn't 4");
    // Four life, extort declined: a Clue at the end step.
    let mut g = game2();
    put(&mut g, 0, "Syndicate Heavy");
    let before = life(&g);
    gain_four(&mut g, false);
    assert_eq!(life(&g), vec![before[0] + 4, before[1]], "extort declined");
    to_end_of_turn(&mut g, false);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn leech_collector_is_prepared_by_the_first_life_gain_and_bloodletting_drains_each_opponent() {
    let mut g = multi(4);
    let l = put(&mut g, 0, "Leech Collector // Bloodletting");
    assert!(!g.is_prepared(l));
    let bears = put(&mut g, 1, "Grizzly Bears");
    last_kiss(&mut g, bears, false);
    assert!(g.is_prepared(l));
    let before = life(&g);
    act(&mut g, Action::CastOmen(l));
    settle(&mut g);
    assert!(!g.is_prepared(l));
    for q in 1..4 {
        assert_eq!(life(&g)[q], before[q] - 2, "seat {q}");
    }
    // Only the first life gain each turn.
    let bears = put(&mut g, 1, "Grizzly Bears");
    last_kiss(&mut g, bears, false);
    assert!(!g.is_prepared(l), "not the first time this turn");
}

#[test]
fn scheming_silvertongue_is_prepared_at_main_two_after_two_life_and_signs_in_blood() {
    for gain in [true, false] {
        let mut g = game2();
        let s = put(&mut g, 0, "Scheming Silvertongue // Sign in Blood");
        let kw = g.keywords(s);
        assert!(kw.has(Keywords::FLYING) && kw.has(Keywords::LIFELINK));
        if gain {
            let bears = put(&mut g, 1, "Grizzly Bears");
            last_kiss(&mut g, bears, false);
        }
        assert!(!g.is_prepared(s), "not before the second main phase");
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
        });
        assert_eq!(g.is_prepared(s), gain);
        if gain {
            let (before, cards) = (life(&g), lib(&g, 1));
            act(&mut g, Action::CastOmen(s));
            run(&mut g, pick(vec![Target::Player(1)]));
            assert_eq!(life(&g)[1], before[1] - 2);
            assert_eq!(lib(&g, 1), cards - 2, "the targeted player draws two");
        }
    }
}

#[test]
fn niv_mizzet_ghost_counsel_drains_one_and_may_pay_the_gained_life_to_draw() {
    for yes in [true, false] {
        let mut g = multi(4);
        let n = put(&mut g, 0, "Niv-Mizzet, Ghost Counsel");
        let (before, cards) = (life(&g), lib(&g, 0));
        act(&mut g, Action::Activate(n, 0));
        run(&mut g, answer(None, yes));
        for q in 1..4 {
            assert_eq!(life(&g)[q], before[q] - 1, "seat {q}");
        }
        let paid = if yes { 1 } else { 0 };
        assert_eq!(life(&g)[0], before[0] + 1 - paid, "gained 1, not 3");
        assert_eq!(lib(&g, 0), cards - paid as usize);
    }
}
