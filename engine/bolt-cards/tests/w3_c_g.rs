//! Cards push 3, lane C_G: coin flips, dice, random picks and clash (bolt-core game/w3c_g.rs). Scripts
//! in src/scripts/w3_c_g.rs. Helpers copied from tests/w2_l8.rs. Outcomes are forced through the
//! game's seed (`force`).
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::w3c_g::W3cGAsk;
use bolt_core::game::MAX_SEATS;
use bolt_core::rng::Rng;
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
            Pending::DeclareAttackers(_) if g.legal_actions().contains(&Action::FinishAttacks) => {
                Action::FinishAttacks
            }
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

/// Makes the game's next random numbers `below(n) == want`, in order: a seed that gives them is
/// searched for, so every outcome is tested on purpose.
fn force(g: &mut Game, draws: &[(usize, usize)]) {
    let seed = (0..20_000_000u64)
        .find(|&s| {
            let mut r = Rng::new(s);
            draws.iter().all(|&(n, want)| r.below(n) == want)
        })
        .expect("a seed for these draws");
    g.w3cg_seed(seed);
}

const WIN: (usize, usize) = (2, 0);
const LOSE: (usize, usize) = (2, 1);

fn die(sides: usize, result: usize) -> (usize, usize) {
    (sides, result - 1)
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Plays on to seat `q`'s upkeep on `turn`, before anything of it resolves.
fn to_upkeep(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Upkeep)
    });
}

/// Seat `q`'s upkeep on `turn` with the draws forced, everything resolved with `f`.
fn upkeep(g: &mut Game, turn: u32, q: usize, draws: &[(usize, usize)], f: impl FnMut(&Game) -> Action) {
    to_upkeep(g, turn, q);
    force(g, draws);
    run(g, f);
}

/// From the main phase to the beginning of combat, its triggers resolved with the draws forced.
fn combat(g: &mut Game, draws: &[(usize, usize)], f: impl FnMut(&Game) -> Action) {
    force(g, draws);
    let mut guard = 0;
    while g.step != Step::BeginCombat {
        guard += 1;
        assert!(guard < 50, "{:?}", g.step);
        act(g, Action::PassPriority);
    }
    run(g, f);
}

/// Then to the declaration of attackers, if there is one: what it offers.
fn to_attacks(g: &mut Game) -> Vec<Action> {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) && g.step != Step::Main2 && g.step != Step::End {
        guard += 1;
        assert!(guard < 50, "{:?}", g.step);
        act(g, Action::PassPriority);
    }
    match g.pending {
        Pending::DeclareAttackers(_) => g.legal_actions(),
        _ => Vec::new(),
    }
}

/// `c` attacks `q` (in a two-player game, the opponent) and its attack triggers resolve.
fn attack(g: &mut Game, c: ObjId, q: usize, draws: &[(usize, usize)], f: impl FnMut(&Game) -> Action) {
    let l = to_attacks(g);
    let two = Action::Attack(c);
    let a = if l.contains(&two) {
        two
    } else {
        Action::AttackPlayer(c, q)
    };
    act(g, a);
    force(g, draws);
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
    run(g, f);
}

/// Casts `card` at `targets` with the draws forced, the rest answered with the first legal action.
fn cast_forced(g: &mut Game, card: ObjId, draws: &[(usize, usize)], targets: Vec<Target>) {
    force(g, draws);
    cast_with(g, card, pick(targets));
}

fn activate_forced(g: &mut Game, x: ObjId, n: usize, draws: &[(usize, usize)], targets: Vec<Target>) {
    force(g, draws);
    act(g, Action::Activate(x, n));
    run(g, pick(targets));
}

/// Whether the bots' encoder knows this action (~/bolt-w3-tools-d5d8/known_actions.txt), of the
/// ones this lane's questions may offer.
fn known(a: &Action) -> bool {
    matches!(
        a,
        Action::Yes
            | Action::No
            | Action::Pick(_)
            | Action::Mode(_)
            | Action::Amount(_)
            | Action::ChoosePlayer(_)
    )
}

/// The pending lane G question, after checking what it offers.
fn asked(g: &Game) -> W3cGAsk {
    assert!(matches!(g.pending, Pending::Decide(_)), "{:?}", g.pending);
    let l = g.legal_actions();
    assert!(!l.is_empty());
    assert!(l.iter().all(known), "{l:?}");
    match &g.decision {
        Some(Decision::LaneW3cG(k)) => k.clone(),
        d => panic!("{d:?}"),
    }
}

/// Passes priority until a decision is asked.
fn until_asked(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::Decide(_)) {
        guard += 1;
        assert!(guard < 100, "{:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

#[test]
fn every_lane_w3_c_g_card_is_supported() {
    for name in bolt_cards::scripts::W3_C_G_SCRIPTED {
        supported(name);
    }
}

// ---- Decision::LaneW3cG: one test for each question it asks ----

#[test]
fn ask_keep_coin_krarks_thumb() {
    for keep in [Action::Yes, Action::No] {
        let mut g = game2();
        put(&mut g, 0, "Krark's Thumb");
        let b = put(&mut g, 0, "Boompile");
        let bear = put(&mut g, 1, "Grizzly Bears");
        force(&mut g, &[LOSE, WIN]);
        act(&mut g, Action::Activate(b, 0));
        until_asked(&mut g);
        assert_eq!(asked(&g), W3cGAsk::KeepCoin);
        assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
        act(&mut g, keep);
        settle(&mut g);
        let gone = zone(&g, bear) == Zone::Graveyard;
        assert_eq!(gone, keep == Action::Yes);
        assert_eq!(g.w3cg.last, vec![u32::from(keep == Action::Yes)]);
    }
}

#[test]
fn ask_flip_again_fiery_gambit() {
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fiery Gambit");
    let before = life(&g);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(bear)));
    force(&mut g, &[WIN, WIN, LOSE]);
    until_asked(&mut g);
    assert_eq!(asked(&g), W3cGAsk::FlipAgain { wins: 1 });
    act(&mut g, Action::Yes);
    assert_eq!(asked(&g), W3cGAsk::FlipAgain { wins: 2 });
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(
        life(&g),
        vec![before[0], before[1] - 6, before[2] - 6, before[3] - 6]
    );
}

#[test]
fn ask_how_many_flips_squees_revenge() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Squee's Revenge");
    act(&mut g, Action::Cast(c));
    force(&mut g, &[WIN, WIN, WIN]);
    until_asked(&mut g);
    assert_eq!(asked(&g), W3cGAsk::HowManyFlips { max: 99 });
    assert!(g.legal_actions().contains(&Action::Amount(0)));
    let n = hand_len(&g, 0);
    act(&mut g, Action::Amount(3));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 6);
}

#[test]
fn ask_choose_roll_wild_endeavor() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Wild Endeavor");
    for _ in 0..4 {
        library(&mut g, 0, "Forest");
    }
    let lands = g.permanents(0).count();
    act(&mut g, Action::Cast(c));
    force(&mut g, &[die(4, 1), die(4, 3)]);
    until_asked(&mut g);
    match asked(&g) {
        W3cGAsk::ChooseRoll { rolls, .. } => assert_eq!(rolls, vec![1, 3]),
        k => panic!("{k:?}"),
    }
    assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
    act(&mut g, Action::Mode(1));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Beast").len(), 3, "the chosen result");
    assert_eq!(g.permanents(0).count(), lands + 3 + 1, "the other result's lands");
}

#[test]
fn ask_pick_for_grave_endeavor() {
    let mut g = multi(4);
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let elf = graveyard(&mut g, 0, "Llanowar Elves");
    graveyard(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Grave Endeavor");
    let before = life(&g);
    act(&mut g, Action::Cast(c));
    force(&mut g, &[die(10, 4), die(10, 7)]);
    until_asked(&mut g);
    act(&mut g, Action::Mode(0));
    assert!(matches!(
        asked(&g),
        W3cGAsk::PickFor {
            at: 0,
            optional: false,
            ..
        }
    ));
    assert_eq!(g.legal_actions(), vec![Action::Pick(bear), Action::Pick(elf)]);
    act(&mut g, Action::Pick(elf));
    settle(&mut g);
    assert_eq!(zone(&g, elf), Zone::Battlefield);
    assert_eq!(g.obj(elf).counters, 4);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    let after: Vec<i32> = life(&g).iter().zip(&before).map(|(a, b)| a - b).collect();
    assert_eq!(
        after,
        vec![7, -7, -7, -7],
        "each opponent loses X, you gain X once"
    );
}

#[test]
fn ask_top_instead_whirlpool_whelm() {
    for (a, z) in [(Action::Yes, Zone::Library), (Action::No, Zone::Hand)] {
        let mut g = multi(4);
        let bear = put(&mut g, 3, "Grizzly Bears");
        library(&mut g, 0, "Colossal Dreadmaw");
        let c = hand(&mut g, 0, "Whirlpool Whelm");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Object(bear)));
        until_asked(&mut g);
        act(&mut g, Action::ChoosePlayer(2));
        act(&mut g, Action::Yes); // your card back on top
        act(&mut g, Action::Yes); // theirs
        assert_eq!(asked(&g), W3cGAsk::TopInstead { slot: 0 });
        act(&mut g, a);
        settle(&mut g);
        assert_eq!(zone(&g, bear), z);
        if z == Zone::Library {
            assert_eq!(g.players[3].library.last(), Some(&bear));
        }
    }
}

#[test]
fn ask_pay_to_repeat_crooked_scales() {
    for pay in [true, false] {
        let mut g = game2();
        let s = put(&mut g, 0, "Crooked Scales");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        force(&mut g, &[LOSE, WIN]);
        act(&mut g, Action::Activate(s, 0));
        act(&mut g, Action::Target(Target::Object(theirs)));
        act(&mut g, Action::Target(Target::Object(mine)));
        until_asked(&mut g);
        assert_eq!(asked(&g), W3cGAsk::PayToRepeat);
        act(&mut g, if pay { Action::Yes } else { Action::No });
        settle(&mut g);
        assert_eq!(zone(&g, theirs) == Zone::Graveyard, pay);
        assert_eq!(zone(&g, mine) == Zone::Graveyard, !pay);
    }
}

// ---- hooks: older cards are unchanged ----

/// With no lane G card in the game, Mana Crypt's flip is the one it always made. With one, it's
/// the same flip, seen.
#[test]
fn older_flips_draw_as_before_and_are_seen_with_a_watcher() {
    for (coin, lost) in [(WIN, 0), (LOSE, 3)] {
        let mut g = game2();
        put(&mut g, 0, "Mana Crypt");
        assert!(!g.w3cg.on);
        let l = g.players[0].life;
        upkeep(&mut g, 5, 0, &[coin], first);
        assert_eq!(g.players[0].life, l - lost);
        assert!(g.w3cg.last.is_empty(), "the old path");
        let mut g = game2();
        put(&mut g, 0, "Mana Crypt");
        let e = put(&mut g, 0, "Chance Encounter");
        assert!(g.w3cg.on);
        upkeep(&mut g, 5, 0, &[coin], first);
        assert_eq!(g.players[0].life, l - lost);
        assert_eq!(g.obj(e).kind_counters, i32::from(lost == 0));
    }
}

#[test]
fn older_dice_are_seen_and_get_the_extra_die() {
    let mut g = game2();
    put(&mut g, 0, "Netherese Puzzle-Ward");
    put(&mut g, 0, "Barbarian Class");
    let c = hand(&mut g, 0, "Pair o' Dice Lost");
    let n = hand_len(&g, 0);
    cast_forced(&mut g, c, &[die(6, 2), die(6, 6), die(6, 6)], vec![]);
    assert_eq!(g.w3cg.last, vec![6, 6], "three dice, the 2 ignored");
    assert_eq!(hand_len(&g, 0), n - 1 + 2, "a card for each 6");
}

/// An older targeted trigger is still its controller's choice with a lane G card in the game.
#[test]
fn ordinary_triggers_are_unchanged_with_the_gate_on() {
    let mut g = game2();
    put(&mut g, 0, "Krark's Thumb");
    assert!(g.w3cg.on);
    let r = hand(&mut g, 0, "Ravenous Chupacabra");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let elf = put(&mut g, 1, "Llanowar Elves");
    act(&mut g, Action::Cast(r));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(object_targets(&g).len(), 2, "its controller still chooses");
    run(&mut g, pick(vec![Target::Object(elf)]));
    assert_eq!(zone(&g, elf), Zone::Graveyard);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
}

/// The untap step, combat and activation hooks: a game with lane G cards out of them plays on.
#[test]
fn ordinary_untaps_attacks_and_abilities_are_unchanged_with_the_gate_on() {
    let run_one = |gate: bool| {
        let mut g = game2();
        if gate {
            put(&mut g, 1, "Territorial Hellkite");
            put(&mut g, 1, "Tomb Tyrant");
        }
        assert_eq!(g.w3cg.on, gate);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let m = put(&mut g, 0, "Manalith");
        let t = put(&mut g, 0, "Troop of Ponies");
        let b = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, b, pick(vec![Target::Player(1)]));
        g.objects[m.0 as usize].tapped = true;
        assert!(g.legal_actions().contains(&Action::Activate(t, 0)));
        let l = to_attacks(&mut g);
        assert!(l.contains(&Action::Attack(bear)) && l.contains(&Action::FinishAttacks));
        act(&mut g, Action::Attack(bear));
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.step == Step::Main2);
        let lives = life(&g);
        turn_of(&mut g, 5, 0);
        assert!(!g.obj(m).tapped);
        (lives, l.len())
    };
    assert_eq!(run_one(false), run_one(true));
}

// ---- coins ----

#[test]
fn boompile_destroys_nonland_permanents_on_a_win() {
    for (coin, z) in [(WIN, Zone::Graveyard), (LOSE, Zone::Battlefield)] {
        let mut g = multi(4);
        let b = put(&mut g, 0, "Boompile");
        let bear = put(&mut g, 2, "Grizzly Bears");
        let lands = g.permanents(2).count() - 1;
        activate_forced(&mut g, b, 0, &[coin], vec![]);
        assert_eq!((zone(&g, b), zone(&g, bear)), (z, z));
        assert_eq!(g.permanents(2).filter(|&x| g.def_of(x).types.land).count(), lands);
    }
}

#[test]
fn stitch_in_time_takes_an_extra_turn_on_a_win() {
    for (coin, next) in [(WIN, 0), (LOSE, 1)] {
        let mut g = multi(4);
        let c = hand(&mut g, 0, "Stitch in Time");
        cast_forced(&mut g, c, &[coin], vec![]);
        let turn = g.turn;
        advance(&mut g, |g| g.turn > turn);
        assert_eq!(g.active, next);
    }
}

#[test]
fn chance_encounter_wins_with_ten_luck_counters() {
    for (n, over) in [(9, false), (10, true)] {
        let mut g = game2();
        let e = put(&mut g, 0, "Chance Encounter");
        g.objects[e.0 as usize].kind_counters = n;
        upkeep(&mut g, 5, 0, &[], first);
        assert_eq!(g.is_over(), over);
    }
}

#[test]
fn okaun_doubles_for_each_win_of_any_player() {
    let mut g = multi(4);
    let o = put(&mut g, 0, "Okaun, Eye of Chaos");
    put(&mut g, 2, "Zndrsplt, Eye of Wisdom");
    let n = [hand_len(&g, 0), hand_len(&g, 2)];
    combat(&mut g, &[WIN, WIN, LOSE], first);
    assert_eq!(g.w3cg.last, vec![1, 1, 0]);
    assert_eq!((g.power(o), g.toughness(o)), (12, 12), "doubled for each win");
    assert_eq!(hand_len(&g, 2), n[1] + 2, "whenever a player wins: seat 2 draws");
    assert_eq!(hand_len(&g, 0), n[0]);
}

#[test]
fn okaun_partner_with_lets_the_target_opponent_search() {
    let mut g = multi(4);
    let z = library(&mut g, 2, "Zndrsplt, Eye of Wisdom");
    let c = hand(&mut g, 0, "Okaun, Eye of Chaos");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(Target::Player(2)),
        Pending::Decide(p) => {
            assert_eq!(p, 2, "that player decides");
            let l = g.legal_actions();
            l.iter()
                .copied()
                .find(|a| matches!(a, Action::Pick(_)))
                .unwrap_or(l[0])
        }
        _ => first(g),
    });
    assert_eq!(zone(&g, z), Zone::Hand);
}

#[test]
fn zndrsplt_draws_for_each_win_and_finds_okaun_for_an_opponent() {
    let mut g = multi(4);
    let o = library(&mut g, 2, "Okaun, Eye of Chaos");
    let c = hand(&mut g, 0, "Zndrsplt, Eye of Wisdom");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(Target::Player(2)),
        Pending::Decide(p) => {
            assert_eq!(p, 2, "that player decides");
            let l = g.legal_actions();
            l.iter()
                .copied()
                .find(|a| matches!(a, Action::Pick(_)))
                .unwrap_or(l[0])
        }
        _ => first(g),
    });
    assert_eq!(zone(&g, o), Zone::Hand);
    let n = hand_len(&g, 0);
    combat(&mut g, &[WIN, WIN, WIN, LOSE], first);
    assert_eq!(hand_len(&g, 0), n + 3);
}

/// With Krark's Thumb and the winning coin always kept, the run still ends (the cap itself is
/// tested in bolt-core).
#[test]
fn flipping_until_you_lose_always_ends() {
    let mut g = game2();
    let o = put(&mut g, 0, "Okaun, Eye of Chaos");
    let thumb = put(&mut g, 0, "Krark's Thumb");
    let mut flips = 0;
    combat(&mut g, &[], |g| {
        flips += 1;
        assert!(flips < 2000);
        yes_or_first(g)
    });
    assert!(g.w3cg.last.len() <= 32);
    assert_eq!(zone(&g, thumb), Zone::Battlefield);
    assert_eq!(zone(&g, o), Zone::Battlefield);
}

#[test]
fn goblin_archaeologist_destroys_or_dies() {
    for (coin, won) in [(WIN, true), (LOSE, false)] {
        let mut g = game2();
        let a = put(&mut g, 0, "Goblin Archaeologist");
        let m = put(&mut g, 1, "Manalith");
        activate_forced(&mut g, a, 0, &[coin], vec![Target::Object(m)]);
        assert_eq!(zone(&g, m) == Zone::Graveyard, won);
        assert_eq!(zone(&g, a) == Zone::Battlefield, won);
        assert!(!won || !g.obj(a).tapped, "untapped");
    }
}

#[test]
fn fiery_gambit_does_nothing_after_a_loss_and_draws_nine_after_three_wins() {
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fiery Gambit");
    let before = life(&g);
    force(&mut g, &[WIN, WIN, LOSE]);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(bear)));
    run(&mut g, yes_or_first);
    assert_eq!(life(&g), before);
    assert_eq!(zone(&g, bear), Zone::Battlefield);

    let c = hand(&mut g, 0, "Fiery Gambit");
    let n = hand_len(&g, 0);
    force(&mut g, &[WIN, WIN, WIN, LOSE]);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(bear)));
    run(&mut g, |g| match &g.decision {
        Some(Decision::LaneW3cG(W3cGAsk::FlipAgain { wins: 3 })) => Action::No,
        _ => yes_or_first(g),
    });
    assert_eq!(
        life(&g),
        vec![before[0], before[1] - 6, before[2] - 6, before[3] - 6]
    );
    assert_eq!(hand_len(&g, 0), n - 1 + 9);
    assert!(g
        .permanents(0)
        .filter(|&x| g.def_of(x).types.land)
        .all(|x| !g.obj(x).tapped));
}

#[test]
fn squees_revenge_draws_nothing_after_a_loss() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Squee's Revenge");
    let n = hand_len(&g, 0);
    force(&mut g, &[WIN, LOSE]);
    cast_with(&mut g, c, |g| {
        if g.legal_actions().contains(&Action::Amount(5)) {
            Action::Amount(5)
        } else {
            first(g)
        }
    });
    assert_eq!(hand_len(&g, 0), n - 1);
    assert_eq!(g.w3cg.last, vec![1, 0], "stopped at the loss");
}

#[test]
fn krark_copies_or_returns_the_spell() {
    let mut g = multi(4);
    put(&mut g, 0, "Krark, the Thumbless");
    let c = hand(&mut g, 0, "Lightning Bolt");
    let before = life(&g);
    force(&mut g, &[WIN]);
    let mut at = vec![Target::Player(2), Target::Player(3)].into_iter();
    cast_with(&mut g, c, |g| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(at.next().expect("two targets")),
        _ => yes_or_first(g),
    });
    assert_eq!(life(&g), vec![before[0], before[1], before[2] - 3, before[3] - 3]);

    let c = hand(&mut g, 0, "Lightning Bolt");
    cast_forced(&mut g, c, &[LOSE], vec![Target::Player(2)]);
    assert_eq!(zone(&g, c), Zone::Hand);
    assert_eq!(life(&g)[2], before[2] - 3);
}

#[test]
fn planar_chaos_counters_a_players_spell_on_their_loss() {
    for (coin, z) in [(WIN, Zone::Battlefield), (LOSE, Zone::Graveyard)] {
        let mut g = multi(4);
        put(&mut g, 2, "Planar Chaos");
        let c = hand(&mut g, 0, "Grizzly Bears");
        cast_forced(&mut g, c, &[coin], vec![]);
        assert_eq!(zone(&g, c), z);
    }
    for (coin, z) in [(WIN, Zone::Battlefield), (LOSE, Zone::Graveyard)] {
        let mut g = game2();
        let p = put(&mut g, 0, "Planar Chaos");
        upkeep(&mut g, 5, 0, &[coin], first);
        assert_eq!(zone(&g, p), z);
    }
}

#[test]
fn krarks_thumb_doubles_only_its_controllers_coins() {
    let mut g = game2();
    put(&mut g, 1, "Krark's Thumb");
    let b = put(&mut g, 0, "Boompile");
    activate_forced(&mut g, b, 0, &[LOSE, WIN], vec![]);
    assert_eq!(zone(&g, b), Zone::Battlefield, "one coin: lost");
}

#[test]
fn mutalith_vortex_beast_flips_for_each_opponent() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Mutalith Vortex Beast");
    let (n, before) = (hand_len(&g, 0), life(&g));
    cast_forced(&mut g, c, &[LOSE, WIN, LOSE], vec![]);
    assert_eq!(hand_len(&g, 0), n - 1 + 1);
    assert_eq!(life(&g), vec![before[0], before[1] - 3, before[2], before[3] - 3]);
}

#[test]
fn negative_zone_portal_draws_for_creatures_and_may_collapse() {
    let mut g = multi(4);
    let p = put(&mut g, 0, "Negative Zone Portal");
    let mut cards = Vec::new();
    for k in 0..4 {
        if k == 3 {
            upkeep(&mut g, 7, 0, &[LOSE], first);
            assert_eq!(zone(&g, p), Zone::Battlefield, "only three exiled: no flip");
        }
        let x = graveyard(&mut g, 2, "Grizzly Bears");
        cards.push(x);
        g.objects[p.0 as usize].tapped = false;
        let n = hand_len(&g, 0);
        activate_forced(&mut g, p, 0, &[], vec![Target::Object(x)]);
        assert_eq!(zone(&g, x), Zone::Exile);
        assert_eq!(hand_len(&g, 0), n + 1);
    }
    upkeep(&mut g, 11, 0, &[LOSE, (4, 2)], first);
    assert_eq!(zone(&g, p), Zone::Graveyard);
    let zones: Vec<Zone> = cards.iter().map(|&c| zone(&g, c)).collect();
    assert_eq!(zones, vec![Zone::Exile, Zone::Exile, Zone::Hand, Zone::Exile]);
}

// ---- dice ----

#[test]
fn chaos_channeler_exiles_by_its_table() {
    for (roll, n) in [(1, 1), (9, 1), (10, 2), (19, 2), (20, 3)] {
        let mut g = game2();
        let c = put(&mut g, 0, "Chaos Channeler");
        let lib = g.players[0].library.clone();
        attack(&mut g, c, 1, &[die(20, roll)], first);
        let out = lib.iter().filter(|&&x| zone(&g, x) == Zone::Exile).count();
        assert_eq!(out, n, "rolled {roll}");
    }
}

#[test]
fn earth_cult_elemental_sacrifices_by_its_table() {
    for (roll, lost) in [(5, [1, 1, 1, 1]), (15, [0, 1, 1, 1]), (20, [0, 2, 2, 2])] {
        let mut g = multi(4);
        let c = hand(&mut g, 0, "Earth-Cult Elemental");
        let n: Vec<usize> = (0..4).map(|p| g.permanents(p).count()).collect();
        cast_forced(&mut g, c, &[die(20, roll)], vec![]);
        let after: Vec<usize> = (0..4)
            .map(|p| n[p] + usize::from(p == 0) - g.permanents(p).count())
            .collect();
        assert_eq!(after, lost, "rolled {roll}");
    }
}

#[test]
fn netherese_puzzle_ward_scries_and_draws_on_a_four() {
    for roll in [2, 4] {
        let mut g = game2();
        put(&mut g, 0, "Netherese Puzzle-Ward");
        to_upkeep(&mut g, 5, 0);
        let n = hand_len(&g, 0);
        let mut seen = 0;
        upkeep(&mut g, 5, 0, &[die(4, roll)], |g| {
            if let Some(Decision::Scry { cards, kept }) = &g.decision {
                seen = seen.max(cards.len() + kept.len());
            }
            first(g)
        });
        assert_eq!(seen, roll);
        assert_eq!(hand_len(&g, 0), n + usize::from(roll == 4));
    }
}

#[test]
fn barbarian_class_rolls_one_more_and_grows() {
    let mut g = game2();
    let c = put(&mut g, 0, "Barbarian Class");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Bag of Tricks");
    activate_forced(&mut g, b, 0, &[die(8, 7), die(8, 3)], vec![]);
    assert_eq!(g.w3cg.last, vec![7]);
    assert_eq!(g.power(bear), 2, "level 1");
    activate_forced(&mut g, c, 0, &[], vec![]);
    g.objects[b.0 as usize].tapped = false;
    activate_forced(&mut g, b, 0, &[die(8, 1), die(8, 7)], vec![Target::Object(bear)]);
    assert_eq!(g.power(bear), 4);
    assert!(g.keywords(bear).has(Keywords::MENACE));
    assert!(!g.keywords(bear).has(Keywords::HASTE));
    turn_of(&mut g, 5, 0);
    activate_forced(&mut g, c, 1, &[], vec![]);
    assert!(g.keywords(bear).has(Keywords::HASTE));
}

#[test]
fn revivify_counts_the_creatures_that_died() {
    for (roll, z) in [(12, Zone::Hand), (13, Zone::Battlefield)] {
        let mut g = game2();
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Llanowar Elves");
        let old = graveyard(&mut g, 0, "Grizzly Bears");
        for x in [a, b] {
            let c = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, c, pick(vec![Target::Object(x)]));
        }
        let c = hand(&mut g, 0, "Revivify");
        cast_forced(&mut g, c, &[die(20, roll)], vec![]);
        assert_eq!((zone(&g, a), zone(&g, b)), (z, z), "{roll} + 2");
        assert_eq!(zone(&g, old), Zone::Graveyard);
    }
}

#[test]
fn diviners_portent_adds_the_hand() {
    for (roll, scry) in [(12, false), (13, true)] {
        let mut g = game2();
        g.players[0].hand.clear();
        let c = hand(&mut g, 0, "Diviner's Portent");
        hand(&mut g, 0, "Grizzly Bears");
        hand(&mut g, 0, "Grizzly Bears");
        force(&mut g, &[die(20, roll)]);
        act(&mut g, Action::CastX(c, 2));
        let mut seen = false;
        run(&mut g, |g| {
            seen |= matches!(g.decision, Some(Decision::Scry { .. }));
            first(g)
        });
        assert_eq!(seen, scry);
        assert_eq!(hand_len(&g, 0), 4);
    }
}

#[test]
fn song_of_inspiration_returns_cards_and_gains_life() {
    for (roll, gain) in [(6, 0), (7, 8)] {
        let mut g = game2();
        let a = graveyard(&mut g, 0, "Grizzly Bears");
        let b = graveyard(&mut g, 0, "Colossal Dreadmaw");
        let l = g.players[0].life;
        let c = hand(&mut g, 0, "Song of Inspiration");
        cast_forced(
            &mut g,
            c,
            &[die(20, roll)],
            vec![Target::Object(a), Target::Object(b)],
        );
        assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Hand, Zone::Hand));
        assert_eq!(g.players[0].life, l + gain, "{roll} + 8");
    }
}

#[test]
fn maddening_hex_burns_and_moves_to_another_opponent() {
    let mut g = multi(4);
    let h = hand(&mut g, 0, "Maddening Hex");
    cast_with(&mut g, h, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(h).enchanted_player, Some(2));
    let before = life(&g);
    // Someone else's noncreature spell, and the enchanted player's creature: nothing.
    let mine = hand(&mut g, 0, "Divination");
    cast_with(&mut g, mine, first);
    turn_of(&mut g, 5, 2);
    let bear = hand(&mut g, 2, "Grizzly Bears");
    cast_with(&mut g, bear, first);
    assert_eq!(life(&g), before);
    let c = hand(&mut g, 2, "Divination");
    cast_forced(&mut g, c, &[die(6, 5), (2, 1)], vec![]);
    assert_eq!(life(&g), vec![before[0], before[1], before[2] - 5, before[3]]);
    assert_eq!(g.obj(h).enchanted_player, Some(3), "seats 1 and 3: the second");
}

#[test]
fn maddening_hex_stays_put_with_one_opponent() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Maddening Hex");
    cast_with(&mut g, h, pick(vec![Target::Player(1)]));
    turn_of(&mut g, 4, 1);
    let c = hand(&mut g, 1, "Divination");
    let l = g.players[1].life;
    cast_forced(&mut g, c, &[die(6, 2)], vec![]);
    assert_eq!(g.players[1].life, l - 2);
    assert_eq!(g.obj(h).enchanted_player, Some(1));
}

#[test]
fn arcane_endeavor_draws_and_casts_within_the_other_result() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Arcane Endeavor");
    let divination = hand(&mut g, 0, "Divination");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(c));
    force(&mut g, &[die(8, 3), die(8, 5)]);
    until_asked(&mut g);
    act(&mut g, Action::Mode(1)); // draw 5, cast up to 3
    let l = g.legal_actions();
    assert!(matches!(g.pending, Pending::FreeCast(0)));
    assert!(l.contains(&Action::Cast(divination)));
    assert!(!l.contains(&Action::Cast(bear)), "an instant or sorcery only");
    act(&mut g, Action::Cast(divination));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n - 2 + 5 + 2);
}

#[test]
fn grave_endeavor_with_equal_results_asks_nothing() {
    let mut g = game2();
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Grave Endeavor");
    let before = life(&g);
    cast_forced(&mut g, c, &[die(10, 6), die(10, 6)], vec![]);
    assert_eq!(g.obj(bear).counters, 6);
    assert_eq!(life(&g), vec![before[0] + 6, before[1] - 6]);
}

#[test]
fn wild_endeavor_uses_both_results() {
    let mut g = game2();
    library(&mut g, 0, "Forest");
    library(&mut g, 0, "Forest");
    let lands = g.permanents(0).count();
    let c = hand(&mut g, 0, "Wild Endeavor");
    cast_forced(&mut g, c, &[die(4, 4), die(4, 2)], vec![]);
    assert_eq!(tokens(&g, 0, "Beast").len(), 4);
    assert_eq!(g.permanents(0).count(), lands + 4 + 2);
}

#[test]
fn valiant_endeavor_destroys_by_power_and_makes_knights() {
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let big = put(&mut g, 3, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Valiant Endeavor");
    cast_forced(&mut g, c, &[die(6, 3), die(6, 5)], vec![]);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(zone(&g, big), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Knight").len(), 5);
}

#[test]
fn bag_of_tricks_finds_a_creature_with_the_rolled_mana_value() {
    let mut g = game2();
    let bear = library(&mut g, 0, "Grizzly Bears");
    let big = library(&mut g, 0, "Colossal Dreadmaw");
    let n = g.players[0].library.len();
    let b = put(&mut g, 0, "Bag of Tricks");
    activate_forced(&mut g, b, 0, &[die(8, 2)], vec![]);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(zone(&g, big), Zone::Library);
    assert_eq!(g.players[0].library.first(), Some(&big), "on the bottom");
    assert_eq!(g.players[0].library.len(), n - 1);
}

#[test]
fn chaos_dragon_cant_attack_the_highest_rollers() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Chaos Dragon");
    combat(&mut g, &[die(20, 3), die(20, 17), die(20, 5), die(20, 17)], first);
    let l = to_attacks(&mut g);
    assert!(l.contains(&Action::AttackPlayer(c, 2)), "{l:?}");
    assert!(!l.contains(&Action::AttackPlayer(c, 1)), "{l:?}");
    assert!(!l.contains(&Action::AttackPlayer(c, 3)), "{l:?}");
    assert!(!l.contains(&Action::FinishAttacks), "it attacks if able");
}

#[test]
fn chaos_dragon_stays_home_when_the_only_opponent_rolls_highest() {
    for (rolls, attacks) in [([3, 17], false), ([17, 3], true), ([9, 9], false)] {
        let mut g = game2();
        let c = put(&mut g, 0, "Chaos Dragon");
        combat(&mut g, &[die(20, rolls[0]), die(20, rolls[1])], first);
        let l = to_attacks(&mut g);
        assert_eq!(l.contains(&Action::Attack(c)), attacks, "{l:?}");
        assert!(attacks || l == vec![Action::FinishAttacks], "{l:?}");
    }
}

#[test]
fn fractured_powerstone_rolls_a_die_with_no_result() {
    let mut g = game2();
    put(&mut g, 0, "Netherese Puzzle-Ward");
    let c = put(&mut g, 0, "Barbarian Class");
    let bear = put(&mut g, 0, "Grizzly Bears");
    activate_forced(&mut g, c, 0, &[], vec![]);
    let s = put(&mut g, 0, "Fractured Powerstone");
    let n = hand_len(&g, 0);
    activate_forced(&mut g, s, 0, &[(6, 5)], vec![Target::Object(bear)]);
    assert_eq!(hand_len(&g, 0), n, "no highest natural result");
    assert_eq!(g.power(bear), 4, "but a die was rolled");
}

#[test]
fn luck_bobblehead_makes_treasures_and_wins_on_seven_sixes() {
    let mut g = game2();
    let b = put(&mut g, 0, "Luck Bobblehead");
    put(&mut g, 0, "Luck Bobblehead");
    put(&mut g, 0, "Luck Bobblehead");
    activate_forced(&mut g, b, 0, &[die(6, 2), die(6, 3), die(6, 6)], vec![]);
    let t = tokens(&g, 0, "Treasure");
    assert_eq!(t.len(), 2);
    assert!(t.iter().all(|&x| g.obj(x).tapped));

    let mut g = game2();
    let b = put(&mut g, 0, "Luck Bobblehead");
    for _ in 0..6 {
        put(&mut g, 0, "Luck Bobblehead");
    }
    activate_forced(&mut g, b, 0, &[die(6, 6); 7], vec![]);
    assert!(g.is_over());
}

// ---- clash ----

/// Sets up a clash of seat 0 (`mine` on top) with seat `q` (`theirs` on top).
fn clash_tops(g: &mut Game, mine: &str, q: usize, theirs: &str) -> (ObjId, ObjId) {
    (library(g, 0, mine), library(g, q, theirs))
}

/// Clashes with `q`; every clashing player keeps their card on top, except as `bottom` says.
fn clash_with(q: usize, bottom: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| match &g.decision {
        Some(Decision::ChooseOpponent { .. }) => Action::ChoosePlayer(q),
        Some(Decision::Tuck { card }) if bottom.contains(card) => Action::No,
        _ => yes_or_first(g),
    }
}

#[test]
fn lash_out_hits_the_controller_on_a_won_clash() {
    for (mine, theirs, dealt) in [
        ("Colossal Dreadmaw", "Grizzly Bears", 3),
        ("Grizzly Bears", "Colossal Dreadmaw", 0),
        ("Grizzly Bears", "Grizzly Bears", 0),
        ("Plains", "Plains", 0),
    ] {
        let mut g = multi(4);
        let bear = put(&mut g, 2, "Grizzly Bears");
        let (a, b) = clash_tops(&mut g, mine, 3, theirs);
        let c = hand(&mut g, 0, "Lash Out");
        let before = life(&g);
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Object(bear)));
        run(&mut g, clash_with(3, vec![b]));
        assert_eq!(zone(&g, bear), Zone::Graveyard);
        assert_eq!(life(&g), vec![before[0], before[1], before[2] - dealt, before[3]]);
        assert_eq!(g.players[0].library.last(), Some(&a), "kept on top");
        assert_eq!(g.players[3].library.first(), Some(&b), "put on the bottom");
    }
}

#[test]
fn pollen_lullaby_keeps_that_players_creatures_tapped_once() {
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 3, "Grizzly Bears");
    clash_tops(&mut g, "Colossal Dreadmaw", 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Pollen Lullaby");
    act(&mut g, Action::Cast(c));
    run(&mut g, clash_with(2, vec![]));
    for x in [theirs, other] {
        g.objects[x.0 as usize].tapped = true;
    }
    turn_of(&mut g, 5, 2);
    assert!(g.obj(theirs).tapped);
    turn_of(&mut g, 6, 3);
    assert!(!g.obj(other).tapped);
    turn_of(&mut g, 9, 2);
    assert!(!g.obj(theirs).tapped, "only the next untap step");
}

#[test]
fn whirlpool_whelm_returns_the_creature_on_a_lost_clash() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    clash_tops(&mut g, "Plains", 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Whirlpool Whelm");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(bear)));
    run(&mut g, clash_with(1, vec![]));
    assert_eq!(zone(&g, bear), Zone::Hand);
}

#[test]
fn hoarders_greed_repeats_while_the_clash_is_won() {
    let mut g = multi(4);
    library(&mut g, 2, "Llanowar Elves");
    for name in ["Plains", "Plains", "Plains", "Grizzly Bears", "Plains", "Plains"] {
        library(&mut g, 0, name); // from the top: two Plains, then the Bears
    }
    let c = hand(&mut g, 0, "Hoarder's Greed");
    let (l, n) = (g.players[0].life, hand_len(&g, 0));
    act(&mut g, Action::Cast(c));
    run(&mut g, clash_with(2, vec![]));
    // Won with the Bears (2 to 1); then draws the Bears and a Plains, and loses with a Plains.
    assert_eq!(g.players[0].life, l - 4);
    assert_eq!(hand_len(&g, 0), n - 1 + 4);
}

#[test]
fn marvo_clashes_with_the_defending_player() {
    let mut g = multi(4);
    let m = put(&mut g, 0, "Marvo, Deep Operative");
    let (a, _) = clash_tops(&mut g, "Colossal Dreadmaw", 2, "Grizzly Bears");
    library(&mut g, 1, "Darksteel Colossus");
    let n = hand_len(&g, 0);
    attack(&mut g, m, 2, &[], yes_or_first);
    assert!(matches!(g.pending, Pending::FreeCast(0)), "{:?}", g.pending);
    assert_eq!(
        hand_len(&g, 0),
        n + 1,
        "won, not to seat 1's Colossus: drew the Dreadmaw"
    );
    act(&mut g, Action::Cast(a));
    settle(&mut g);
    assert_eq!(zone(&g, a), Zone::Battlefield, "free");
}

// ---- random attacks ----

/// In a four-player combat, `c`'s only attack is at `q`, and it must be made.
fn must_attack_only(g: &Game, c: ObjId, q: usize) {
    let l = g.legal_actions();
    let at: Vec<Action> = l
        .iter()
        .copied()
        .filter(|a| matches!(a, Action::AttackPlayer(x, _) | Action::AttackPlaneswalker(x, _) if *x == c))
        .collect();
    assert_eq!(at, vec![Action::AttackPlayer(c, q)]);
    assert!(!l.contains(&Action::FinishAttacks), "{l:?}");
}

#[test]
fn ruhan_attacks_an_opponent_at_random() {
    for k in 0..3 {
        let mut g = multi(4);
        let r = put(&mut g, 0, "Ruhan of the Fomori");
        let bear = put(&mut g, 0, "Grizzly Bears");
        combat(&mut g, &[(3, k)], first);
        to_attacks(&mut g);
        must_attack_only(&g, r, k + 1);
        assert!(
            g.legal_actions().contains(&Action::AttackPlayer(bear, 2)),
            "others are free"
        );
        act(&mut g, Action::AttackPlayer(r, k + 1));
        assert!(g.legal_actions().contains(&Action::FinishAttacks));
    }
    let mut g = game2();
    let r = put(&mut g, 0, "Ruhan of the Fomori");
    combat(&mut g, &[], first);
    assert_eq!(to_attacks(&mut g), vec![Action::Attack(r)]);
}

#[test]
fn territorial_hellkite_doesnt_repeat_its_last_attack() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Territorial Hellkite");
    combat(&mut g, &[(3, 1)], first);
    to_attacks(&mut g);
    must_attack_only(&g, h, 2);
    act(&mut g, Action::AttackPlayer(h, 2));
    act(&mut g, Action::FinishAttacks);
    turn_of(&mut g, 7, 0);
    combat(&mut g, &[(2, 1)], first);
    to_attacks(&mut g);
    must_attack_only(&g, h, 3); // of seats 1 and 3

    let mut g = game2();
    let h = put(&mut g, 0, "Territorial Hellkite");
    combat(&mut g, &[], first);
    assert_eq!(to_attacks(&mut g), vec![Action::Attack(h)]);
    act(&mut g, Action::Attack(h));
    act(&mut g, Action::FinishAttacks);
    turn_of(&mut g, 5, 0);
    combat(&mut g, &[], first);
    assert!(g.obj(h).tapped, "no opponent it didn't attack: tapped");
    turn_of(&mut g, 7, 0);
    combat(&mut g, &[], first);
    assert!(!g.obj(h).tapped);
    assert_eq!(to_attacks(&mut g), vec![Action::Attack(h)]);
}

#[test]
fn raving_dead_halves_the_player_it_hits() {
    let mut g = multi(4);
    let r = put(&mut g, 0, "Raving Dead");
    g.players[2].life = 33;
    let before = life(&g);
    combat(&mut g, &[(3, 1)], first);
    to_attacks(&mut g);
    must_attack_only(&g, r, 2);
    act(&mut g, Action::AttackPlayer(r, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    // 33 - 2 = 31, then half of it rounded down.
    assert_eq!(life(&g), vec![before[0], before[1], 31 - 15, before[3]]);
}

#[test]
fn knight_rampager_burns_a_random_opponent_as_it_dies() {
    let mut g = multi(4);
    let k = put(&mut g, 0, "Knight Rampager");
    let before = life(&g);
    let murder = hand(&mut g, 0, "Murder");
    cast_forced(&mut g, murder, &[(3, 1)], vec![Target::Object(k)]);
    assert_eq!(life(&g), vec![before[0], before[1], before[2] - 4, before[3]]);

    let mut g = multi(4);
    let k = put(&mut g, 0, "Knight Rampager");
    combat(&mut g, &[(3, 1)], first);
    to_attacks(&mut g);
    must_attack_only(&g, k, 2);
}

#[test]
fn ursine_monstrosity_mills_grows_and_attacks() {
    let mut g = multi(4);
    let u = put(&mut g, 0, "Ursine Monstrosity");
    graveyard(&mut g, 0, "Lightning Bolt");
    library(&mut g, 0, "Grizzly Bears");
    combat(&mut g, &[(3, 2)], first);
    assert_eq!((g.power(u), g.toughness(u)), (5, 5), "instant and creature");
    assert!(g.keywords(u).has(Keywords::INDESTRUCTIBLE));
    to_attacks(&mut g);
    must_attack_only(&g, u, 3);
}

// ---- random cards ----

#[test]
fn deadbridge_chant_mills_ten_and_returns_a_random_card() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Deadbridge Chant");
    let lib = g.players[0].library.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].library.len(), lib - 10);

    let mut g = game2();
    g.players[0].hand.clear(); // nothing to discard to hand size
    put(&mut g, 0, "Deadbridge Chant");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    upkeep(&mut g, 5, 0, &[(2, 1)], first);
    assert_eq!(
        (zone(&g, bolt), zone(&g, bear)),
        (Zone::Graveyard, Zone::Battlefield)
    );
    upkeep(&mut g, 7, 0, &[], first);
    assert_eq!(zone(&g, bolt), Zone::Hand);
}

#[test]
fn moldgraf_monstrosity_returns_two_random_creatures() {
    let mut g = game2();
    let m = put(&mut g, 0, "Moldgraf Monstrosity");
    let cards = ["Grizzly Bears", "Llanowar Elves", "Colossal Dreadmaw"].map(|n| graveyard(&mut g, 0, n));
    let murder = hand(&mut g, 0, "Murder");
    cast_forced(&mut g, murder, &[(3, 2), (2, 0)], vec![Target::Object(m)]);
    assert_eq!(zone(&g, m), Zone::Exile);
    let z = cards.map(|c| zone(&g, c));
    assert_eq!(z, [Zone::Battlefield, Zone::Graveyard, Zone::Battlefield]);
}

#[test]
fn haunted_fengraf_returns_a_random_creature_card() {
    let mut g = game2();
    let h = put(&mut g, 0, "Haunted Fengraf");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    activate_forced(&mut g, h, 0, &[(2, 1)], vec![]);
    assert_eq!(zone(&g, h), Zone::Graveyard);
    assert_eq!(
        [a, b, bolt].map(|c| zone(&g, c)),
        [Zone::Graveyard, Zone::Hand, Zone::Graveyard]
    );
}

#[test]
fn tariel_takes_a_random_creature_from_the_target_opponents_graveyard() {
    let mut g = multi(4);
    let t = put(&mut g, 0, "Tariel, Reckoner of Souls");
    let bolt = graveyard(&mut g, 2, "Lightning Bolt");
    let a = graveyard(&mut g, 2, "Grizzly Bears");
    let b = graveyard(&mut g, 2, "Colossal Dreadmaw");
    let other = graveyard(&mut g, 1, "Grizzly Bears");
    activate_forced(&mut g, t, 0, &[(2, 1)], vec![Target::Player(2)]);
    assert_eq!(zone(&g, b), Zone::Battlefield);
    assert_eq!(g.obj(b).controller, 0);
    for c in [bolt, a, other] {
        assert_eq!(zone(&g, c), Zone::Graveyard);
    }
}

#[test]
fn surreal_memoir_returns_a_random_instant_and_rebounds() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Lightning Bolt");
    let b = graveyard(&mut g, 0, "Lightning Bolt");
    let d = graveyard(&mut g, 0, "Divination");
    let c = hand(&mut g, 0, "Surreal Memoir");
    cast_forced(&mut g, c, &[(2, 1)], vec![]);
    assert_eq!(
        [a, b, d].map(|x| zone(&g, x)),
        [Zone::Graveyard, Zone::Hand, Zone::Graveyard]
    );
    assert_eq!(zone(&g, c), Zone::Exile, "rebound");
    advance(&mut g, |g| {
        matches!(g.pending, Pending::FreeCast(0)) || g.turn > 5
    });
    assert_eq!((g.turn, g.step), (5, Step::Upkeep));
    assert!(matches!(g.pending, Pending::FreeCast(0)));
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(zone(&g, a), Zone::Hand);
}

#[test]
fn sinister_waltz_returns_two_of_three_at_random() {
    let mut g = game2();
    let cards = ["Grizzly Bears", "Llanowar Elves", "Colossal Dreadmaw"].map(|n| graveyard(&mut g, 0, n));
    let c = hand(&mut g, 0, "Sinister Waltz");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(cards[0])));
    assert!(!object_targets(&g).contains(&cards[0]), "three different cards");
    act(&mut g, Action::Target(Target::Object(cards[1])));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(Target::Object(cards[2])));
    }
    force(&mut g, &[(3, 2), (2, 1)]);
    settle(&mut g);
    assert_eq!(
        cards.map(|c| zone(&g, c)),
        [Zone::Library, Zone::Battlefield, Zone::Battlefield]
    );
    assert_eq!(g.players[0].library.first(), Some(&cards[0]));
}

#[test]
fn tomb_tyrant_needs_three_zombies_in_the_graveyard() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tomb Tyrant");
    let z = put(&mut g, 0, "Diregraf Ghoul");
    assert_eq!(g.power(z), 3);
    let fodder = put(&mut g, 0, "Grizzly Bears");
    let mut cards: Vec<ObjId> = (0..2).map(|_| graveyard(&mut g, 0, "Diregraf Ghoul")).collect();
    let can = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::ActivateWith(x, 0, c) if *x == t && *c == fodder))
    };
    assert_eq!(can(&g), None, "two");
    cards.push(graveyard(&mut g, 0, "Diregraf Ghoul"));
    let a = can(&g).expect("three");
    force(&mut g, &[(3, 1)]);
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(zone(&g, fodder), Zone::Graveyard);
    let z: Vec<Zone> = cards.iter().map(|&c| zone(&g, c)).collect();
    assert_eq!(z, vec![Zone::Graveyard, Zone::Battlefield, Zone::Graveyard]);
}

#[test]
fn crystalline_giant_gets_a_counter_it_doesnt_have() {
    let mut g = game2();
    let c = put(&mut g, 0, "Crystalline Giant");
    combat(&mut g, &[(10, 9)], first);
    assert_eq!(g.obj(c).counters, 1);
    turn_of(&mut g, 5, 0);
    combat(&mut g, &[(9, 0)], first);
    assert!(g.keywords(c).has(Keywords::FLYING));
    turn_of(&mut g, 7, 0);
    combat(&mut g, &[(8, 0)], first);
    assert!(g.keywords(c).has(Keywords::FIRST_STRIKE), "flying is out");
    assert_eq!(g.obj(c).counters, 1);
}

#[test]
fn alexander_reveals_draws_and_burns_a_random_opponent() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Alexander, Ship's Fool");
    library(&mut g, 3, "Colossal Dreadmaw");
    library(&mut g, 1, "Grizzly Bears");
    let (before, n) = (life(&g), (0..4).map(|p| hand_len(&g, p)).collect::<Vec<_>>());
    activate_forced(&mut g, a, 0, &[(3, 1)], vec![]);
    assert_eq!(life(&g), vec![before[0], before[1], before[2] - 6, before[3]]);
    for p in 0..4 {
        assert_eq!(hand_len(&g, p), n[p] + 1);
    }
}

#[test]
fn zaffai_rewards_big_spells() {
    let mut g = multi(4);
    put(&mut g, 0, "Zaffai, Thunder Conductor");
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Elemental").len(), 0);
    let c = hand(&mut g, 0, "Arcane Endeavor"); // seven
    cast_forced(&mut g, c, &[], vec![]);
    while matches!(g.pending, Pending::FreeCast(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(tokens(&g, 0, "Elemental").len(), 1);
    turn_of(&mut g, 7, 0);
    let before = life(&g);
    let c = hand(&mut g, 0, "Diviner's Portent"); // three and X = 7
    force(&mut g, &[(3, 1)]);
    act(&mut g, Action::CastX(c, 7));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Elemental").len(), 2);
    assert_eq!(life(&g), vec![before[0], before[1], before[2] - 10, before[3]]);
}

#[test]
fn witch_hunt_moves_to_a_random_opponent() {
    let mut g = multi(4);
    let w = put(&mut g, 0, "Witch Hunt");
    let before = life(&g);
    advance(&mut g, |g| g.step == Step::Main2);
    force(&mut g, &[(3, 1)]);
    advance(&mut g, |g| g.turn > 3);
    assert_eq!(g.obj(w).controller, 2, "at your end step");
    upkeep(&mut g, 5, 2, &[], first);
    assert_eq!(
        life(&g),
        vec![before[0], before[1], before[2] - 4, before[3]],
        "its controller's upkeep"
    );
    // And on: at seat 2's end step to one of its opponents (seats 0, 1 and 3).
    advance(&mut g, |g| g.step == Step::Main2);
    force(&mut g, &[(3, 1)]);
    advance(&mut g, |g| g.turn > 5);
    assert_eq!(g.obj(w).controller, 1);
}

#[test]
fn nipton_lottery_spares_one_random_creature() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 2, "Colossal Dreadmaw");
    let d = put(&mut g, 3, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "The Nipton Lottery");
    cast_forced(&mut g, c, &[(3, 1)], vec![]);
    assert_eq!(
        [a, b, d].map(|x| zone(&g, x)),
        [Zone::Graveyard, Zone::Battlefield, Zone::Graveyard]
    );
    assert_eq!(g.obj(b).controller, 0);
    assert!(!g.obj(b).tapped && g.keywords(b).has(Keywords::HASTE));
}

#[test]
fn typhoid_mary_chooses_at_random_or_you_do_after_a_discard() {
    for mode in 0..3 {
        let mut g = multi(4);
        let m = put(&mut g, 0, "Typhoid Mary, Fractured");
        let (n, before) = (hand_len(&g, 0), life(&g));
        attack(&mut g, m, 2, &[(3, mode)], |g| panic!("asked {:?}", g.decision));
        assert_eq!(tokens(&g, 0, "Treasure").len(), usize::from(mode == 0));
        assert_eq!(hand_len(&g, 0), n + usize::from(mode == 1));
        let k = 2 * i32::from(mode == 2);
        assert_eq!(
            life(&g),
            vec![before[0] + k, before[1] - k, before[2] - k, before[3] - k]
        );
    }
    let mut g = game2();
    let m = put(&mut g, 0, "Typhoid Mary, Fractured");
    hand(&mut g, 0, "Grizzly Bears");
    let gamble = hand(&mut g, 0, "Gamble");
    cast_with(&mut g, gamble, first);
    let n = hand_len(&g, 0);
    let mut asked = false;
    attack(&mut g, m, 1, &[], |g| {
        asked |= matches!(g.decision, Some(Decision::ChooseMode));
        Action::Mode(1)
    });
    assert!(asked);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn umaro_chooses_a_mode_at_random() {
    let mut g = multi(4);
    let u = put(&mut g, 0, "Umaro, Raging Yeti");
    let bear = put(&mut g, 0, "Grizzly Bears");
    combat(&mut g, &[(3, 0)], first);
    assert_eq!((g.power(bear), g.power(u)), (5, 6));
    assert!(g.keywords(bear).has(Keywords::TRAMPLE));
    turn_of(&mut g, 7, 0);
    assert_eq!(g.power(bear), 2, "until end of turn");
    let mine = hand(&mut g, 0, "Grizzly Bears");
    combat(&mut g, &[(3, 1)], first);
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), 4);
    turn_of(&mut g, 11, 0);
    let before = life(&g);
    combat(&mut g, &[(3, 2)], pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![before[0], before[1], before[2] - 5, before[3]]);
}

/// Resolves everything, casting every free copy offered (at seat `q`, if it targets). Returns the
/// most copies offered at once and how many were cast.
fn cast_free_copies_at(g: &mut Game, q: usize) -> (usize, usize) {
    let (mut most, mut cast) = (0, 0);
    let mut guard = 0;
    while !(g.items.is_empty() && matches!(g.pending, Pending::Priority(_))) {
        guard += 1;
        assert!(guard < 200, "{:?}", g.pending);
        let l = g.legal_actions();
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::FreeCast(_) => {
                let casts: Vec<Action> = l
                    .iter()
                    .copied()
                    .filter(|a| matches!(a, Action::Cast(_)))
                    .collect();
                most = most.max(casts.len());
                cast += 1;
                casts[0]
            }
            _ => pick(vec![Target::Player(q)])(g),
        };
        act(g, a);
    }
    (most, cast)
}

#[test]
fn tibalts_trickery_mills_and_offers_another_spell() {
    let mut g = multi(4);
    turn_of(&mut g, 5, 2);
    let bear = library(&mut g, 2, "Grizzly Bears");
    library(&mut g, 2, "Divination"); // the same name as the countered spell
    library(&mut g, 2, "Plains");
    let milled = [library(&mut g, 2, "Plains"), library(&mut g, 2, "Plains")];
    let c = hand(&mut g, 2, "Divination");
    let t = hand(&mut g, 0, "Tibalt's Trickery");
    act(&mut g, Action::Cast(c));
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(t));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(Target::Object(c)));
    }
    force(&mut g, &[(3, 1)]); // two cards
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 50, "{:?}", g.pending);
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::FreeCast(2), "the spell's controller");
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert!(milled.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
    act(&mut g, Action::Cast(bear));
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(g.obj(bear).controller, 2);
    let bottom: Vec<&str> = g.players[2].library[..2]
        .iter()
        .map(|&x| g.def_of(x).name.as_str())
        .collect();
    assert!(
        bottom.contains(&"Divination") && bottom.contains(&"Plains"),
        "{bottom:?}"
    );
}

#[test]
fn capricious_efreet_destroys_one_of_its_targets_at_random() {
    let mut g = multi(4);
    let e = put(&mut g, 0, "Capricious Efreet");
    let a = put(&mut g, 2, "Grizzly Bears");
    let b = put(&mut g, 3, "Grizzly Bears");
    advance(&mut g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_)) || g.turn > 7
    });
    assert_eq!((g.turn, g.step), (7, Step::Upkeep));
    if object_targets(&g).contains(&e) {
        act(&mut g, Action::Target(Target::Object(e)));
    }
    act(&mut g, Action::Target(Target::Object(a)));
    assert!(!object_targets(&g).contains(&a), "two different permanents");
    act(&mut g, Action::Target(Target::Object(b)));
    force(&mut g, &[(3, 2)]);
    settle(&mut g);
    assert_eq!(
        [e, a, b].map(|x| zone(&g, x)),
        [Zone::Battlefield, Zone::Battlefield, Zone::Graveyard]
    );
}

#[test]
fn chaos_defiler_destroys_one_of_the_chosen_permanents() {
    let mut g = multi(4);
    // The commanders are in their command zones: each opponent has only these.
    let a = put(&mut g, 1, "Grizzly Bears");
    let a2 = put(&mut g, 1, "Llanowar Elves");
    let b = put(&mut g, 2, "Grizzly Bears");
    let d = put(&mut g, 3, "Grizzly Bears");
    let c = hand(&mut g, 0, "Chaos Defiler");
    force(&mut g, &[(3, 0)]);
    let mut asks = 0;
    cast_with(&mut g, c, |g| {
        if let Some(Decision::LaneW3cG(W3cGAsk::PickFor { .. })) = &g.decision {
            asks += 1;
            assert_eq!(g.legal_actions(), vec![Action::Pick(a), Action::Pick(a2)]);
            return Action::Pick(a2);
        }
        first(g)
    });
    assert_eq!(asks, 1, "the others have one each");
    assert_eq!(
        [a, a2, b, d].map(|x| zone(&g, x)),
        [
            Zone::Battlefield,
            Zone::Graveyard,
            Zone::Battlefield,
            Zone::Battlefield
        ]
    );
    let murder = hand(&mut g, 0, "Murder");
    cast_forced(&mut g, murder, &[(3, 1)], vec![Target::Object(c)]);
    assert_eq!(
        [a, b, d].map(|x| zone(&g, x)),
        [Zone::Battlefield, Zone::Graveyard, Zone::Battlefield]
    );
}

// ---- second batch ----

/// Delina's own roll (the hook in `Game::delina_roll`): the same number, seen by a watcher.
#[test]
fn delinas_roll_is_unchanged_and_seen_with_a_watcher() {
    for (roll, again) in [(14, false), (15, true)] {
        for watcher in [false, true] {
            let mut g = game2();
            let d = put(&mut g, 0, "Delina, Wild Mage");
            let bear = put(&mut g, 0, "Grizzly Bears");
            if watcher {
                put(&mut g, 0, "Netherese Puzzle-Ward");
            }
            assert_eq!(g.w3cg.on, watcher);
            to_attacks(&mut g);
            act(&mut g, Action::Attack(d));
            act(&mut g, Action::FinishAttacks);
            act(&mut g, Action::Target(Target::Object(bear)));
            // The watcher's path draws one more number after the roll; the copy is the roll's.
            force(&mut g, &[die(20, roll)]);
            let mut asked = false;
            run(&mut g, |g| {
                asked = true;
                assert!(g.legal_actions().contains(&Action::No));
                Action::No
            });
            assert_eq!(asked, again, "rolled {roll}, watcher {watcher}");
            assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
            assert_eq!(g.w3cg.last, if watcher { vec![roll as u32] } else { vec![] });
        }
    }
}

#[test]
fn ask_truth_or_consequences() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Truth or Consequences");
    let (n, before) = (hand_len(&g, 0), life(&g));
    act(&mut g, Action::Cast(c));
    until_asked(&mut g);
    for (q, vote) in [(0, 0), (1, 1), (2, 0), (3, 1)] {
        assert_eq!(g.pending, Pending::Decide(q), "each player votes, you first");
        assert_eq!(asked(&g), W3cGAsk::TruthOrConsequences);
        assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
        if q == 3 {
            force(&mut g, &[(3, 1)]);
        }
        act(&mut g, Action::Mode(vote));
    }
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n - 1 + 2, "two truths");
    assert_eq!(
        life(&g),
        vec![before[0], before[1], before[2] - 6, before[3]],
        "two consequences"
    );
}

#[test]
fn ral_zarek_taps_untaps_burns_and_takes_turns() {
    let mut g = multi(4);
    let r = put(&mut g, 0, "Ral Zarek");
    let mine = put(&mut g, 0, "Manalith");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    g.objects[mine.0 as usize].tapped = true;
    act(&mut g, Action::Loyalty(r, 0));
    act(&mut g, Action::Target(Target::Object(theirs)));
    assert!(!object_targets(&g).contains(&theirs), "another target permanent");
    act(&mut g, Action::Target(Target::Object(mine)));
    settle(&mut g);
    assert!(g.obj(theirs).tapped && !g.obj(mine).tapped);

    let mut g = multi(4);
    let r = put(&mut g, 0, "Ral Zarek");
    g.objects[r.0 as usize].loyalty = 4; // put there, not cast
    let before = life(&g);
    act(&mut g, Action::Loyalty(r, 1));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![before[0], before[1], before[2] - 3, before[3]]);

    let mut g = multi(4);
    let r = put(&mut g, 0, "Ral Zarek");
    put(&mut g, 0, "Chance Encounter");
    g.objects[r.0 as usize].loyalty = 7;
    force(&mut g, &[WIN, LOSE, WIN, LOSE, LOSE]);
    act(&mut g, Action::Loyalty(r, 2));
    settle(&mut g);
    assert_eq!(g.w3cg.last, vec![1, 0, 1, 0, 0]);
    let e = named(&g, 0, "Chance Encounter")[0];
    assert_eq!(g.obj(e).kind_counters, 0, "heads, but no flip is won (CR 705.2)");
    for turn in [4, 5] {
        turn_of(&mut g, turn, 0);
    }
    turn_of(&mut g, 6, 1);
}

#[test]
fn tavern_scoundrel_sacrifices_another_permanent_to_flip() {
    for (coin, n) in [(WIN, 2), (LOSE, 0)] {
        let mut g = game2();
        let s = put(&mut g, 0, "Tavern Scoundrel");
        let land = g.permanents(0).find(|&x| g.def_of(x).types.land).unwrap();
        let l = g.legal_actions();
        assert!(!l.contains(&Action::ActivateWith(s, 0, s)), "another");
        force(&mut g, &[coin]);
        act(&mut g, Action::ActivateWith(s, 0, land));
        settle(&mut g);
        assert_eq!(zone(&g, land), Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Treasure").len(), n);
    }
}

#[test]
fn wildfire_devils_copy_a_card_a_random_player_exiles() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Wildfire Devils");
    let bolt = graveyard(&mut g, 2, "Lightning Bolt");
    let other = graveyard(&mut g, 2, "Divination");
    let mine = graveyard(&mut g, 0, "Divination");
    let before = life(&g);
    act(&mut g, Action::Cast(c));
    force(&mut g, &[(4, 2)]);
    until_asked(&mut g);
    assert_eq!(g.pending, Pending::Decide(2), "that player chooses");
    assert!(matches!(asked(&g), W3cGAsk::PickFor { .. }));
    assert_eq!(g.legal_actions(), vec![Action::Pick(bolt), Action::Pick(other)]);
    act(&mut g, Action::Pick(bolt));
    assert_eq!(g.pending, Pending::FreeCast(0), "you may cast the copy");
    assert_eq!(cast_free_copies_at(&mut g, 3), (1, 1));
    assert_eq!(zone(&g, bolt), Zone::Exile);
    assert_eq!([other, mine].map(|x| zone(&g, x)), [Zone::Graveyard; 2]);
    assert_eq!(life(&g), vec![before[0], before[1], before[2], before[3] - 3]);
    // At your upkeep again; a player with no such card exiles nothing.
    to_upkeep(&mut g, 7, 0);
    force(&mut g, &[(4, 1)]);
    assert_eq!(cast_free_copies_at(&mut g, 3), (0, 0));
}

#[test]
fn sin_exiles_random_permanent_cards_until_a_nonland() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Sin, Spira's Punishment");
    let land = graveyard(&mut g, 0, "Haunted Fengraf");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let elf = graveyard(&mut g, 0, "Llanowar Elves");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    cast_forced(&mut g, c, &[(3, 0), (2, 1)], vec![]);
    assert_eq!(
        [land, bear, elf, bolt].map(|x| zone(&g, x)),
        [Zone::Exile, Zone::Graveyard, Zone::Exile, Zone::Graveyard]
    );
    for name in ["Haunted Fengraf", "Llanowar Elves"] {
        let t = tokens(&g, 0, name);
        assert_eq!(t.len(), 1, "{name}");
        assert!(g.obj(t[0]).tapped);
    }
    turn_of(&mut g, 7, 0);
    attack(&mut g, c, 2, &[], first);
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
    assert_eq!(zone(&g, bear), Zone::Exile);
}

#[test]
fn journey_to_the_lost_city_uses_the_exiled_cards() {
    // From the top: a land, a creature, an instant, another creature.
    let setup = || {
        let mut g = game2();
        let j = put(&mut g, 0, "Journey to the Lost City");
        to_upkeep(&mut g, 5, 0);
        let cards =
            ["Llanowar Elves", "Lightning Bolt", "Grizzly Bears", "Forest"].map(|n| library(&mut g, 0, n));
        (g, j, cards)
    };
    for take in [true, false] {
        let (mut g, _, cards) = setup();
        force(&mut g, &[die(20, 9)]);
        until_asked(&mut g);
        assert_eq!(
            g.legal_actions(),
            vec![Action::Pick(cards[3]), Action::No],
            "a land card, or none"
        );
        act(&mut g, if take { Action::Pick(cards[3]) } else { Action::No });
        settle(&mut g);
        let land = if take { Zone::Battlefield } else { Zone::Exile };
        assert_eq!(
            cards.map(|c| zone(&g, c)),
            [Zone::Exile, Zone::Exile, Zone::Exile, land]
        );
    }
    let (mut g, _, _) = setup();
    force(&mut g, &[die(20, 10)]);
    settle(&mut g);
    let w = tokens(&g, 0, "Wolf");
    assert_eq!(w.len(), 1);
    assert_eq!((g.power(w[0]), g.obj(w[0]).counters), (4, 2));

    // A 20 later: the cards exiled on both turns.
    let (mut g, j, early) = setup();
    force(&mut g, &[die(20, 10)]);
    settle(&mut g);
    to_upkeep(&mut g, 7, 0);
    let late = library(&mut g, 0, "Grizzly Bears");
    force(&mut g, &[die(20, 20)]);
    settle(&mut g);
    assert_eq!(
        early.map(|c| zone(&g, c)),
        [
            Zone::Battlefield,
            Zone::Exile,
            Zone::Battlefield,
            Zone::Battlefield
        ]
    );
    assert_eq!(zone(&g, late), Zone::Battlefield);
    assert_eq!(zone(&g, j), Zone::Graveyard);
}

// ---- third batch ----

#[test]
fn neverwinter_hydra_enters_with_its_dice_total() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Neverwinter Hydra");
    force(&mut g, &[die(6, 6), die(6, 1), die(6, 4)]);
    act(&mut g, Action::CastX(h, 3));
    settle(&mut g);
    assert_eq!(g.obj(h).counters, 11);
    // Barbarian Class adds a die to the same roll; another creature enters as ever.
    let mut g = game2();
    put(&mut g, 0, "Barbarian Class");
    let h = hand(&mut g, 0, "Neverwinter Hydra");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastX(h, 2));
    force(&mut g, &[die(6, 2), die(6, 5), die(6, 3)]);
    settle(&mut g);
    assert_eq!(g.obj(h).counters, 8, "the 2 ignored");
    cast_with(&mut g, bear, first);
    assert_eq!(g.obj(bear).counters, 0);
    // Ward {4}.
    let murder = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(murder));
    act(&mut g, Action::Target(Target::Object(h)));
    run(&mut g, no_or_first);
    assert_eq!(zone(&g, murder), Zone::Graveyard);
    assert_eq!(g.obj(h).damage, 0, "countered");
}

#[test]
fn danse_macabre_returns_creatures_sacrificed_this_way() {
    // Your Dreadmaw's toughness is 6: 8 gives 14, 9 gives 15.
    for roll in [8, 9] {
        let mut g = multi(4);
        let mine = put(&mut g, 0, "Colossal Dreadmaw");
        let a = put(&mut g, 1, "Grizzly Bears");
        let a2 = put(&mut g, 1, "Llanowar Elves");
        let b = put(&mut g, 2, "Llanowar Elves");
        let old = graveyard(&mut g, 2, "Grizzly Bears");
        let c = hand(&mut g, 0, "Danse Macabre");
        act(&mut g, Action::Cast(c));
        until_asked(&mut g);
        assert_eq!(
            g.pending,
            Pending::Decide(1),
            "seat 1 has a choice; seat 3 no creature"
        );
        assert_eq!(g.legal_actions(), vec![Action::Pick(a), Action::Pick(a2)]);
        assert_eq!(zone(&g, mine), Zone::Battlefield, "all together");
        force(&mut g, &[die(20, roll)]);
        act(&mut g, Action::Pick(a));
        assert_eq!(g.pending, Pending::Decide(0));
        let mut l = vec![Action::Pick(mine), Action::Pick(a), Action::Pick(b)];
        if roll == 8 {
            assert_eq!(g.legal_actions(), l, "only those, and one of them");
            act(&mut g, Action::Pick(a));
        } else {
            l.push(Action::No);
            assert_eq!(g.legal_actions(), l);
            act(&mut g, Action::Pick(a));
            assert_eq!(
                g.legal_actions(),
                vec![Action::Pick(mine), Action::Pick(b), Action::No]
            );
            act(&mut g, Action::Pick(b));
        }
        settle(&mut g);
        let two = if roll == 9 {
            Zone::Battlefield
        } else {
            Zone::Graveyard
        };
        assert_eq!(
            [mine, a, a2, b, old].map(|x| zone(&g, x)),
            [
                Zone::Graveyard,
                Zone::Battlefield,
                Zone::Battlefield,
                two,
                Zone::Graveyard
            ]
        );
        assert_eq!(g.obj(a).controller, 0);
    }
}
