//! Cards push 4, lane parked. Scripts in src/scripts/w4_c_parked.rs. Helpers copied from
//! handoff/push4/test_helpers.rs.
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

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// The first of `want` offered (as a target), else yes, else the first legal action.
fn aim(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
}

/// Passes until seat `q` has priority.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// `card` attacks one player each, unblocked, to the second main phase.
fn attack_each(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in attacks {
        act(g, Action::AttackPlayer(c, q));
    }
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// These cards on top of `p`'s library, the first one on top.
fn top(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = names.iter().rev().map(|n| library(g, p, n)).collect();
    v.reverse();
    v
}

/// The cards offered as picks now, in the order of their ids.
fn offered(g: &Game) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(c),
            _ => None,
        })
        .collect();
    v.sort_by_key(|c| c.0);
    v
}

fn sorted(v: &[ObjId]) -> Vec<ObjId> {
    let mut v = v.to_vec();
    v.sort_by_key(|c| c.0);
    v
}

/// Picks `c` when it's offered, else the first legal action.
fn take(c: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if can(g, Action::Pick(c)) {
            Action::Pick(c)
        } else {
            first(g)
        }
    }
}

fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

/// On to seat `p`'s declaration of attackers on `turn`.
fn attackers(g: &mut Game, turn: u32, p: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "seat {p} never declared attackers");
        g.turn == turn && g.pending == Pending::DeclareAttackers(p)
    });
}

#[test]
fn every_lane_w4_c_parked_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_PARKED_SCRIPTED {
        supported(name);
    }
}

// ---- the top cards of the library ----

#[test]
fn chrome_courier_gains_life_only_for_an_artifact_four_seats() {
    for (taken, gained) in [("Sol Ring", 3), ("Murder", 0)] {
        let mut g = multi(4);
        let t = top(&mut g, 0, &["Sol Ring", "Murder", "Bear Cub"]);
        let c = hand(&mut g, 0, "Chrome Courier");
        let mine = if taken == "Sol Ring" { t[0] } else { t[1] };
        let mut seen = Vec::new();
        cast_with(&mut g, c, |g| {
            if seen.is_empty() {
                seen = offered(g);
                assert!(!can(g, Action::No), "one of them must be taken");
            }
            take(mine)(g)
        });
        assert_eq!(seen, sorted(&t[..2]), "two cards are revealed");
        for &x in &t[..2] {
            let want = if x == mine { Zone::Hand } else { Zone::Graveyard };
            assert_eq!(zone(&g, x), want, "{taken}");
        }
        assert_eq!(zone(&g, t[2]), Zone::Library);
        assert_eq!(life(&g), vec![40 + gained, 40, 40, 40], "{taken}");
    }
}

#[test]
fn acclaimed_contender_finds_a_card_with_another_knight() {
    let deck = [
        "Worthy Knight",
        "Rancor",
        "Swiftfoot Boots",
        "The Immortal Sun",
        "Sol Ring",
        "Worthy Knight",
    ];
    let mut g = game2();
    put(&mut g, 0, "Worthy Knight");
    let t = top(&mut g, 0, &deck);
    let c = hand(&mut g, 0, "Acclaimed Contender");
    let mut seen = Vec::new();
    cast_with(&mut g, c, |g| {
        if seen.is_empty() {
            seen = offered(g);
            assert!(seen.is_empty() || can(g, Action::No), "you may take none");
        }
        take(t[3])(g)
    });
    assert_eq!(
        seen,
        sorted(&t[..4]),
        "a Knight, an Aura, an Equipment and a legendary artifact; not Sol Ring or the sixth card"
    );
    assert_eq!(zone(&g, t[3]), Zone::Hand);
    assert_eq!(g.players[0].library.last(), Some(&t[5]));
    assert_eq!(
        sorted(&g.players[0].library[..4]),
        sorted(&[t[0], t[1], t[2], t[4]]),
        "the rest is on the bottom"
    );
}

#[test]
fn acclaimed_contender_alone_looks_at_nothing() {
    let mut g = game2();
    put(&mut g, 1, "Worthy Knight"); // not yours
    let t = top(&mut g, 0, &["Rancor", "Murder"]);
    let c = hand(&mut g, 0, "Acclaimed Contender");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(zone(&g, t[0]), Zone::Library);
    assert_eq!(g.players[0].library.last(), Some(&t[0]));
}

#[test]
fn ajani_unyielding_takes_every_nonland_permanent_card() {
    let mut g = game2();
    let a = walker(&mut g, 0, "Ajani Unyielding", 4);
    let t = top(&mut g, 0, &["Bear Cub", "Forest", "Sol Ring", "Bear Cub"]);
    act(&mut g, Action::Loyalty(a, 0));
    settle(&mut g);
    assert_eq!(g.obj(a).loyalty, 6);
    assert_eq!([zone(&g, t[0]), zone(&g, t[2])], [Zone::Hand; 2]);
    assert_eq!(g.players[0].library[0], t[1], "the land is on the bottom");
    assert_eq!(g.players[0].library.last(), Some(&t[3]));
}

#[test]
fn ajani_unyielding_exiles_and_its_controller_gains_life_four_seats() {
    let mut g = multi(4);
    let a = walker(&mut g, 0, "Ajani Unyielding", 4);
    let big = put(&mut g, 2, "Fusion Elemental"); // 8/8
    act(&mut g, Action::Loyalty(a, 1));
    run(&mut g, pick(vec![obj(big)]));
    assert_eq!((zone(&g, big), g.obj(a).loyalty), (Zone::Exile, 2));
    assert_eq!(life(&g), vec![40, 40, 48, 40]);
}

#[test]
fn ajani_unyielding_puts_five_counters_on_each_of_yours() {
    let mut g = multi(4);
    let a = walker(&mut g, 0, "Ajani Unyielding", 10);
    let other = walker(&mut g, 0, "Ajani, the Greathearted", 3);
    let theirs = walker(&mut g, 1, "Ajani, the Greathearted", 3);
    let bear = put(&mut g, 0, "Bear Cub");
    let far = put(&mut g, 2, "Bear Cub");
    act(&mut g, Action::Loyalty(a, 2));
    settle(&mut g);
    assert_eq!((g.power(bear), g.toughness(bear)), (7, 7));
    assert_eq!((g.power(far), g.toughness(far)), (2, 2));
    assert_eq!(
        [a, other, theirs].map(|w| g.obj(w).loyalty),
        [1, 8, 3],
        "each other planeswalker you control"
    );
}

// ---- rules on attacking and blocking ----

#[test]
fn lovestruck_beast_attacks_only_with_a_1_1() {
    for (seat, name, may) in [
        (0, "Memnite", true),
        (0, "Bear Cub", false),
        (1, "Memnite", false),
    ] {
        let mut g = game2();
        let beast = put(&mut g, 0, "Lovestruck Beast // Heart's Desire");
        let bear = put(&mut g, 0, "Bear Cub");
        put(&mut g, seat, name);
        attackers(&mut g, 3, 0);
        assert!(can(&g, Action::Attack(bear)));
        assert_eq!(can(&g, Action::Attack(beast)), may, "seat {seat}'s {name}");
    }
}

#[test]
fn hearts_desire_makes_the_1_1_and_the_beast_follows() {
    let mut g = game2();
    let beast = hand(&mut g, 0, "Lovestruck Beast // Heart's Desire");
    act(&mut g, Action::CastOmen(beast));
    settle(&mut g);
    let human = tokens(&g, 0, "Human");
    assert_eq!(human.len(), 1);
    assert_eq!((g.power(human[0]), g.toughness(human[0])), (1, 1));
    assert_eq!(zone(&g, beast), Zone::Exile, "on an adventure");
    act(&mut g, Action::Cast(beast));
    settle(&mut g);
    assert_eq!(zone(&g, beast), Zone::Battlefield);
    attackers(&mut g, 5, 0);
    assert!(can(&g, Action::Attack(beast)));
}

#[test]
fn ingenious_prodigy_trades_counters_for_cards() {
    for yes in [true, false] {
        let mut g = game2();
        let x = hand(&mut g, 0, "Ingenious Prodigy");
        act(&mut g, Action::CastX(x, 3));
        settle(&mut g);
        assert_eq!((g.power(x), g.toughness(x)), (3, 4));
        // The first question asked is the upkeep trigger's, on your own next turn.
        advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
        assert_eq!((g.turn, g.step, g.pending), (5, Step::Upkeep, Pending::Decide(0)));
        let before = g.players[0].hand.len();
        run(&mut g, if yes { yes_or_first } else { no_or_first });
        let n = usize::from(yes);
        assert_eq!(g.players[0].hand.len(), before + n);
        assert_eq!(g.obj(x).counters, 3 - n as i32);
    }
}

#[test]
fn ingenious_prodigy_without_counters_asks_nothing() {
    let mut g = game2();
    let x = put(&mut g, 0, "Ingenious Prodigy");
    advance(&mut g, |g| {
        assert!(!matches!(g.pending, Pending::Decide(_)));
        (g.turn, g.step) == (5, Step::Main1)
    });
    assert_eq!((zone(&g, x), g.obj(x).counters), (Zone::Battlefield, 0));
}

#[test]
fn ingenious_prodigy_has_skulk() {
    let mut g = game2();
    let x = put(&mut g, 0, "Ingenious Prodigy");
    g.objects[x.0 as usize].counters = 2; // 2/3
    let small = put(&mut g, 1, "Bear Cub");
    let big = put(&mut g, 1, "Serra Angel");
    attackers(&mut g, 3, 0);
    act(&mut g, Action::Attack(x));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        assert!(g.combat.is_some(), "no blocks to declare");
        g.pending == Pending::DeclareBlockers(1)
    });
    let block = |blocker| Action::Block { blocker, attacker: x };
    assert!(can(&g, block(small)), "equal power can block");
    assert!(!can(&g, block(big)), "greater power can't");
}

// ---- everything that passes some tests ----

#[test]
fn echoing_truth_returns_every_copy_four_seats() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Bear Cub")).collect();
    let lions = put(&mut g, 1, "Savannah Lions");
    let c = hand(&mut g, 0, "Echoing Truth");
    let aimed = bears[2];
    cast_with(&mut g, c, |g| {
        assert!(
            object_targets(g).iter().all(|&x| !g.types_of(x).land),
            "nonland permanents only"
        );
        pick(vec![obj(aimed)])(g)
    });
    for (p, &b) in bears.iter().enumerate() {
        assert_eq!(zone(&g, b), Zone::Hand);
        assert!(g.players[p].hand.contains(&b), "its owner's hand");
    }
    assert_eq!(zone(&g, lions), Zone::Battlefield);
}

#[test]
fn lychguard_returns_your_legendary_creature_cards() {
    let mut g = game2();
    let x = put(&mut g, 0, "Lychguard");
    let krenko = graveyard(&mut g, 0, "Krenko, Mob Boss");
    let sai = graveyard(&mut g, 0, "Sai, Master Thopterist");
    let stay = [
        graveyard(&mut g, 0, "Bear Cub"),
        graveyard(&mut g, 0, "Helm of the Host"),
        graveyard(&mut g, 1, "Krenko, Mob Boss"),
    ];
    act(&mut g, Action::Activate(x, 0));
    assert_eq!(zone(&g, x), Zone::Graveyard, "sacrificed for the cost");
    settle(&mut g);
    assert_eq!([zone(&g, krenko), zone(&g, sai)], [Zone::Hand; 2]);
    assert_eq!(stay.map(|c| zone(&g, c)), [Zone::Graveyard; 3]);
}

// ---- conditions ----

#[test]
fn primary_research_returns_a_card_then_draws_that_turn_only() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    graveyard(&mut g, 0, "Forest");
    graveyard(&mut g, 0, "Murder");
    graveyard(&mut g, 0, "Fusion Elemental");
    graveyard(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Primary Research");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert_eq!(
                object_targets(g),
                [ring],
                "your nonland permanent cards, 3 or less"
            );
        }
        pick(vec![obj(ring)])(g)
    });
    assert_eq!(zone(&g, ring), Zone::Battlefield);
    let before = g.players[0].hand.len();
    turn_of(&mut g, 4, 1);
    assert_eq!(g.players[0].hand.len(), before + 1, "a card left this turn");
    turn_of(&mut g, 6, 1);
    assert_eq!(
        g.players[0].hand.len(),
        before + 2,
        "only turn 5's draw step: nothing left"
    );
}

#[test]
fn primary_research_attaches_an_aura() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Bear Cub");
    let rancor = graveyard(&mut g, 0, "Rancor");
    let c = hand(&mut g, 0, "Primary Research");
    cast_with(&mut g, c, take(bear));
    assert_eq!(zone(&g, rancor), Zone::Battlefield);
    assert_eq!(g.obj(rancor).attached_to.map(|a| a.0), Some(bear));
}

// ---- the engine as it was ----

#[test]
fn shard_of_the_nightbringer_takes_half_rounded_up_four_seats() {
    let mut g = multi(4);
    g.players[2].life = 41;
    let c = hand(&mut g, 0, "Shard of the Nightbringer");
    cast_with(&mut g, c, |g| {
        assert!(!can(g, Action::Target(Target::Player(0))), "target opponent");
        pick(vec![Target::Player(2)])(g)
    });
    assert_eq!(life(&g), vec![61, 40, 20, 40]);
}

#[test]
fn shard_of_the_nightbringer_does_nothing_unless_cast() {
    let mut g = game2();
    let x = graveyard(&mut g, 0, "Shard of the Nightbringer");
    let c = hand(&mut g, 0, "Dread Return");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, x), Zone::Battlefield);
    assert_eq!(life(&g), vec![40, 40]);
}

// ---- Ready once merged: they go live with their scripts (src/scripts/w4_c_parked.rs) ----
//
// #[test]
// fn battle_mammoth_draws_when_an_opponent_targets_yours_four_seats() {
//     let mut g = multi(4);
//     put(&mut g, 0, "Battle Mammoth");
//     let bear = put(&mut g, 0, "Bear Cub");
//     let far = put(&mut g, 1, "Bear Cub");
//     let own = hand(&mut g, 0, "Shock");
//     cast_with(&mut g, own, aim(vec![obj(far)]));
//     let before = g.players[0].hand.len();
//     for (target, drawn) in [(bear, 1), (far, 1)] {
//         let s = hand(&mut g, 2, "Lightning Bolt");
//         priority_to(&mut g, 2);
//         cast_with(&mut g, s, aim(vec![obj(target)]));
//         assert_eq!(g.players[0].hand.len(), before + drawn, "only for a permanent of yours");
//     }
// }
//
// #[test]
// fn pain_distributor_gives_treasures_and_hits_the_artifacts_player_four_seats() {
//     let mut g = multi(4);
//     put(&mut g, 0, "Pain Distributor");
//     let ring = put(&mut g, 2, "Sol Ring");
//     for (turn, seat) in [(3, 0), (4, 1)] {
//         turn_of(&mut g, turn, seat);
//         for _ in 0..2 {
//             let c = hand(&mut g, seat, "Memnite");
//             cast_with(&mut g, c, first);
//         }
//         assert_eq!(tokens(&g, seat, "Treasure").len(), 1, "the first spell only");
//     }
//     let c = hand(&mut g, 1, "Disenchant");
//     cast_with(&mut g, c, pick(vec![obj(ring)]));
//     assert_eq!(life(&g), vec![40, 40, 39, 40]);
// }
//
// #[test]
// fn jenson_carthalion_scries_and_makes_an_angel_for_all_five_colors() {
//     for (spell, angels) in [("Fusion Elemental", 1), ("Chrome Courier", 0)] {
//         let mut g = game2();
//         put(&mut g, 0, "Jenson Carthalion, Druid Exile");
//         let c = hand(&mut g, 0, spell);
//         cast_with(&mut g, c, first);
//         let made = tokens(&g, 0, "Angel");
//         assert_eq!(made.len(), angels, "{spell}");
//         for a in made {
//             assert_eq!((g.power(a), g.toughness(a)), (4, 4));
//             let k = g.keywords(a);
//             assert!(k.has(Keywords::FLYING) && k.has(Keywords::VIGILANCE));
//         }
//     }
// }
//
// #[test]
// fn elenda_and_azor_pay_life_for_knights_at_each_end_step() {
//     let mut g = game2();
//     put(&mut g, 0, "Elenda and Azor");
//     let c = hand(&mut g, 0, "Divination");
//     cast_with(&mut g, c, first);
//     advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)) && g.step == Step::End);
//     run(&mut g, yes_or_first);
//     assert_eq!(life(&g), vec![36, 40]);
//     let knights = tokens(&g, 0, "Vampire Knight");
//     assert_eq!(knights.len(), 2, "two cards drawn this turn");
//     assert!(g.keywords(knights[0]).has(Keywords::LIFELINK));
//     // Its attack line needs {X}{W}{U}{B} as Flameblast Dragon's test pays {X}{R} (tests/w4_c_actcost.rs).
// }
//
// #[test]
// fn exocrine_hits_everyone_and_draws_from_five_four_seats() {
//     for (x, drawn) in [(3, 0), (5, 1)] {
//         let mut g = multi(4);
//         let far = put(&mut g, 2, "Serra Angel"); // 4/4
//         let c = hand(&mut g, 0, "Exocrine");
//         act(&mut g, Action::CastX(c, x));
//         let before = g.players[0].hand.len();
//         settle(&mut g);
//         let n = i32::from(x);
//         assert_eq!(life(&g), vec![40 - n; 4]);
//         assert_eq!((g.power(c), g.obj(c).damage), (2 + n, 0), "each other creature");
//         assert_eq!(zone(&g, far) == Zone::Battlefield, x < 4);
//         assert_eq!(g.players[0].hand.len(), before + drawn);
//     }
// }
