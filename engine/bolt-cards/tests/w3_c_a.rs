//! Cards push 3, core lane A (counts and scales). Scripts in src/scripts/w3_c_a.rs. Helpers copied
//! from tests/w2_l8.rs.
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

/// Passes until attackers are declared, then attacks `q` with `attackers` and resolves the attack
/// triggers with `f`. Still in the declare attackers step.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

fn cast_x(g: &mut Game, card: ObjId, x: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastX(card, x));
    run(g, f);
}

/// Activates `id`'s ability `n`, answering with `f`, and resolves it.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn put_n(g: &mut Game, p: usize, name: &str, n: usize) -> Vec<ObjId> {
    (0..n).map(|_| put(g, p, name)).collect()
}

fn graveyard_n(g: &mut Game, p: usize, name: &str, n: usize) {
    for _ in 0..n {
        graveyard(g, p, name);
    }
}

fn hn(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

/// Casts `name` from player 0's hand with `f` answering; the card.
fn play(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

/// Every seat's life moved by this much from 40.
fn moved(g: &Game) -> Vec<i32> {
    life(g).into_iter().map(|l| l - 40).collect()
}

const SEAT2: Target = Target::Player(2);

/// Plays on to player 0's next turn, past its upkeep.
fn upkeep(g: &mut Game) {
    let turn = g.turn + g.n_players() as u32;
    advance(g, |g| {
        g.turn == turn && matches!(g.step, Step::Draw | Step::Main1)
    });
    assert_eq!(g.active, 0);
}

/// Plays on to player 0's next turn: whether something is asked during its upkeep. Stops there, or at
/// its first main phase.
fn asked_in_upkeep(g: &mut Game) -> bool {
    let turn = g.turn + g.n_players() as u32;
    let asked = |g: &Game| g.step == Step::Upkeep && matches!(g.pending, Pending::Decide(_));
    advance(g, |g| g.turn == turn && (asked(g) || g.step == Step::Main1));
    asked(g)
}

fn end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
    settle(g);
}

fn begin_combat(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    while g.step != Step::BeginCombat {
        act(g, Action::PassPriority);
    }
    run(g, f);
}

#[test]
fn every_lane_w3_c_a_card_is_supported() {
    let missing: Vec<&&str> = bolt_cards::scripts::W3_C_A_SCRIPTED
        .iter()
        .filter(|n| !set("CMD").unwrap().supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

// ---- Continuous ----

#[test]
fn empyrial_plate_follows_the_hand() {
    let mut g = game2();
    let (e, b) = (put(&mut g, 0, "Empyrial Plate"), put(&mut g, 0, "Grizzly Bears"));
    activate(&mut g, e, 0, pick(vec![Target::Object(b)]));
    let n = hn(&g, 0) as i32;
    assert_eq!(pt(&g, b), (2 + n, 2 + n));
    hand(&mut g, 0, "Murder");
    assert_eq!(pt(&g, b), (3 + n, 3 + n));
}

#[test]
fn borderland_behemoth_counts_other_giants() {
    let mut g = game2();
    let b = put(&mut g, 0, "Borderland Behemoth");
    assert_eq!(pt(&g, b), (4, 4));
    put(&mut g, 0, "Thundercloud Shaman");
    put(&mut g, 1, "Thundercloud Shaman");
    assert_eq!(pt(&g, b), (8, 8));
}

#[test]
fn high_sentinels_count_others_with_counters() {
    let mut g = game2();
    let h = put(&mut g, 0, "High Sentinels of Arashin");
    let b = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, h, 0, pick(vec![Target::Object(b)]));
    assert_eq!((counters(&g, b), pt(&g, h)), (1, (4, 5)));
}

#[test]
fn clamavus_adds_each_ones_own_counters() {
    let mut g = game2();
    let (c, b) = (put(&mut g, 0, "Clamavus"), put(&mut g, 0, "Grizzly Bears"));
    let foe = put(&mut g, 1, "Grizzly Bears");
    for x in [b, foe] {
        g.objects[x.0 as usize].counters = 3;
    }
    assert_eq!((pt(&g, b), pt(&g, c), pt(&g, foe)), ((8, 8), (3, 3), (5, 5)));
}

#[test]
fn knight_of_new_alara_ignores_monocolored() {
    let mut g = game2();
    let k = put(&mut g, 0, "Knight of New Alara");
    let (one, two) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Shimmercreep"));
    let four = put(&mut g, 0, "Kresh the Bloodbraided");
    assert_eq!((pt(&g, k), pt(&g, one), pt(&g, two)), ((2, 2), (2, 2), (3, 5)));
    assert_eq!(pt(&g, four), (6, 6), "three colors");
}

#[test]
fn kyler_grows_and_lifts_humans() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kyler, Sigardian Emissary");
    let h = play(&mut g, "Commissar Severina Raine", first);
    assert_eq!((counters(&g, k), pt(&g, k)), (1, (3, 3)));
    assert_eq!(pt(&g, h), (3, 3));
}

#[test]
fn uurg_counts_lands_and_gains_life() {
    let mut g = game2();
    let u = put(&mut g, 0, "Uurg, Spawn of Turg");
    assert_eq!(pt(&g, u), (0, 5));
    let land = named(&g, 0, "Plains")[0];
    act(&mut g, Action::ActivateWith(u, 0, land));
    settle(&mut g);
    assert_eq!((pt(&g, u), life(&g)[0]), ((1, 5), 42));
    assert!(asked_in_upkeep(&mut g), "surveil 1");
}

#[test]
fn syr_elenora_counts_the_hand() {
    let mut g = game2();
    let n = hn(&g, 0);
    let e = play(&mut g, "Syr Elenora, the Discerning", first);
    assert_eq!(hn(&g, 0), n + 1);
    assert_eq!(pt(&g, e), (n as i32 + 1, 4));
}

#[test]
fn abomination_counts_elves_in_both_places() {
    let mut g = game2();
    let x = put(&mut g, 0, "Abomination of Llanowar");
    assert_eq!(pt(&g, x), (1, 1));
    put(&mut g, 0, "Llanowar Elves");
    graveyard(&mut g, 0, "Llanowar Elves");
    graveyard(&mut g, 1, "Llanowar Elves");
    assert_eq!(pt(&g, x), (3, 3));
    assert!(g.keywords(x).has(Keywords::VIGILANCE.with(Keywords::MENACE)));
}

#[test]
fn splinterfright_mills_and_grows() {
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    let x = put(&mut g, 0, "Splinterfright");
    assert_eq!(pt(&g, x), (1, 1));
    let n = g.players[0].library.len();
    upkeep(&mut g);
    assert_eq!(n - g.players[0].library.len(), 3, "two milled, one drawn");
    assert_eq!(pt(&g, x), (1, 1), "two Plains");
}

#[test]
fn daxos_counts_white_devotion() {
    let mut g = game2();
    let x = put(&mut g, 0, "Daxos, Blessed by the Sun");
    assert_eq!(pt(&g, x), (2, 2));
    let b = play(&mut g, "Savannah Lions", first);
    assert_eq!((pt(&g, x), life(&g)[0]), ((2, 3), 41));
    play(&mut g, "Murder", pick(vec![Target::Object(b)]));
    assert_eq!((pt(&g, x), life(&g)[0]), ((2, 2), 42));
}

#[test]
fn crackling_drake_counts_exile_and_graveyard() {
    let mut g = game2();
    graveyard(&mut g, 0, "Murder");
    g.add_card(0, cid("Krenko's Command"), Zone::Exile);
    g.add_card(1, cid("Murder"), Zone::Exile);
    let n = hn(&g, 0);
    let x = play(&mut g, "Crackling Drake", first);
    assert_eq!((pt(&g, x), hn(&g, 0)), ((2, 4), n + 1));
}

// ---- As it enters ----

#[test]
fn inferno_project_counts_mana_values() {
    let mut g = game2();
    graveyard(&mut g, 0, "Murder"); // 3
    graveyard(&mut g, 0, "Krenko's Command"); // 2
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Murder");
    let x = play(&mut g, "Inferno Project", first);
    assert_eq!((counters(&g, x), pt(&g, x)), (5, (5, 5)));
}

#[test]
fn ascendant_acolyte_counts_then_doubles() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 2;
    let foe = put(&mut g, 1, "Grizzly Bears");
    g.objects[foe.0 as usize].counters = 2;
    let x = play(&mut g, "Ascendant Acolyte", first);
    assert_eq!(counters(&g, x), 2);
    upkeep(&mut g);
    assert_eq!(counters(&g, x), 4);
}

#[test]
fn gorma_counts_the_dead_for_nontoken_creatures() {
    let mut g = game2();
    let x = put(&mut g, 0, "Gorma, the Gullet");
    for _ in 0..2 {
        let b = put(&mut g, 0, "Grizzly Bears");
        play(&mut g, "Murder", pick(vec![Target::Object(b)]));
    }
    assert_eq!(counters(&g, x), 2);
    let b = play(&mut g, "Grizzly Bears", first);
    assert_eq!(counters(&g, b), 2);
    play(&mut g, "Krenko's Command", first);
    assert!(tokens(&g, 0, "Goblin").iter().all(|&t| counters(&g, t) == 0));
}

// ---- When it enters ----

#[test]
fn moldgraf_millipede_mills_then_counts() {
    let mut g = game2();
    graveyard_n(&mut g, 0, "Grizzly Bears", 2);
    let n = g.players[0].graveyard.len();
    let x = play(&mut g, "Moldgraf Millipede", first);
    assert_eq!((g.players[0].graveyard.len(), counters(&g, x)), (n + 3, 2));
}

#[test]
fn siegfried_counts_twice() {
    let mut g = game2();
    graveyard_n(&mut g, 0, "Grizzly Bears", 2);
    let x = play(&mut g, "Siegfried, Famed Swordsman", first);
    assert_eq!((g.players[0].graveyard.len(), counters(&g, x)), (5, 4));
}

#[test]
fn general_leo_counts_the_returned_creature() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let x = play(&mut g, "General Leo Cristophe", pick(vec![Target::Object(b)]));
    assert_eq!((zone(&g, b), counters(&g, x)), (Zone::Battlefield, 2));
}

#[test]
fn shimmercreep_drains_each_opponent() {
    let mut g = game_n(4);
    put(&mut g, 0, "Grizzly Bears");
    play(&mut g, "Shimmercreep", first);
    assert_eq!(moved(&g), vec![2, -2, -2, -2]);
}

#[test]
fn scourge_of_fleets_spares_the_big_ones() {
    let mut g = game_n(4); // five Islands
    let mine = put(&mut g, 0, "Grizzly Bears");
    let small = [
        put(&mut g, 1, "Grizzly Bears"),
        put(&mut g, 2, "Highborn Vampire"),
    ];
    let big = put(&mut g, 2, "Yargle, Goliath of Otaria");
    play(&mut g, "Scourge of Fleets", first);
    assert!(small.iter().all(|&x| zone(&g, x) == Zone::Hand));
    assert!(g.players[2].hand.contains(&small[1]));
    assert_eq!(
        (zone(&g, mine), zone(&g, big)),
        (Zone::Battlefield, Zone::Battlefield)
    );
}

#[test]
fn armorcraft_judge_draws_for_countered_creatures() {
    let mut g = game2();
    for x in put_n(&mut g, 0, "Grizzly Bears", 3).into_iter().skip(1) {
        g.objects[x.0 as usize].counters = 1;
    }
    let n = hn(&g, 0);
    play(&mut g, "Armorcraft Judge", first);
    assert_eq!(hn(&g, 0), n + 2);
}

#[test]
fn thundercloud_shaman_counts_itself_and_spares_giants() {
    let mut g = game_n(4);
    let giant = put(&mut g, 0, "Borderland Behemoth");
    let dead = put(&mut g, 2, "Grizzly Bears");
    let hurt = put(&mut g, 3, "Highborn Vampire");
    play(&mut g, "Thundercloud Shaman", first);
    assert_eq!(
        (zone(&g, dead), g.obj(hurt).damage, g.obj(giant).damage),
        (Zone::Graveyard, 2, 0)
    );
}

#[test]
fn lotleth_giant_hits_only_the_target_opponent() {
    let mut g = game_n(4);
    graveyard_n(&mut g, 0, "Grizzly Bears", 3);
    play(&mut g, "Lotleth Giant", pick(vec![SEAT2]));
    assert_eq!(moved(&g), vec![0, 0, -3, 0]);
}

#[test]
fn malakir_blood_priest_drains_by_party() {
    let mut g = game_n(4);
    // Two Clerics fill one role; Highborn Vampire is a Warrior.
    put(&mut g, 0, "Wingmantle Chaplain");
    put(&mut g, 0, "Highborn Vampire");
    play(&mut g, "Malakir Blood-Priest", first);
    assert_eq!(moved(&g), vec![2, -2, -2, -2]);
}

#[test]
fn malanthrope_exiles_only_the_target_players_graveyard() {
    let mut g = game_n(4);
    for p in 0..4 {
        graveyard_n(&mut g, p, "Grizzly Bears", 2);
        graveyard(&mut g, p, "Murder");
    }
    let x = play(&mut g, "Malanthrope", pick(vec![SEAT2]));
    let left: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    assert_eq!((left, counters(&g, x)), (vec![3, 3, 0, 3], 2));
}

#[test]
fn grey_host_reinforcements_exile_one_graveyard() {
    let mut g = game_n(4);
    for p in 0..4 {
        graveyard_n(&mut g, p, "Grizzly Bears", 3);
        graveyard(&mut g, p, "Plains");
    }
    let x = play(&mut g, "Grey Host Reinforcements", pick(vec![SEAT2]));
    let left: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    assert_eq!((left, counters(&g, x)), (vec![4, 4, 0, 4], 3));
}

#[test]
fn caller_of_the_claw_counts_nontoken_creatures_of_yours() {
    let mut g = game2();
    let caller = hand(&mut g, 0, "Caller of the Claw");
    play(&mut g, "Krenko's Command", first);
    let mut dead = vec![tokens(&g, 0, "Goblin")[0]];
    dead.extend(put_n(&mut g, 0, "Grizzly Bears", 2));
    dead.push(put(&mut g, 1, "Grizzly Bears"));
    let list = dead.clone();
    let kill = |g: &mut Game, x: ObjId| {
        let m = hand(g, 0, "Murder");
        for _ in 0..3 {
            put(g, 0, "Swamp");
        }
        cast_with(g, m, pick(vec![Target::Object(x)]));
    };
    for x in list {
        kill(&mut g, x);
    }
    cast_with(&mut g, caller, first);
    assert_eq!(tokens(&g, 0, "Bear").len(), 2);
}

#[test]
fn ob_nixilis_destroys_tapped_opposing_creatures() {
    let mut g = game_n(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 2, "Grizzly Bears"));
    let up = put(&mut g, 2, "Grizzly Bears");
    let safe = put(&mut g, 3, "Darksteel Colossus");
    for x in [mine, a, b, safe] {
        g.objects[x.0 as usize].tapped = true;
    }
    play(&mut g, "Ob Nixilis, the Ascended", first);
    assert_eq!(
        [a, b, up, mine, safe].map(|x| zone(&g, x) == Zone::Battlefield),
        [false, false, true, true, true]
    );
    assert_eq!(life(&g)[0], 42);
    end_step(&mut g);
    assert_eq!(tokens(&g, 0, "Angel").len(), 1);
}

#[test]
fn aetherwind_basker_gets_energy_per_creature() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    let x = play(&mut g, "Aetherwind Basker", first);
    assert_eq!(g.players[0].energy, 2);
    activate(&mut g, x, 0, first);
    assert_eq!((g.players[0].energy, pt(&g, x)), (1, (8, 8)));
    g.objects[x.0 as usize].since_turn = 0;
    attack(&mut g, &[x], 1, first);
    assert_eq!(g.players[0].energy, 3);
}

#[test]
fn dusk_urchins_draw_for_the_counters_they_had() {
    let mut g = game2();
    let x = put(&mut g, 0, "Dusk Urchins");
    attack(&mut g, &[x], 1, first);
    assert_eq!(pt(&g, x), (3, 2));
    g.objects[x.0 as usize].counters = -2;
    let n = hn(&g, 0);
    play(&mut g, "Murder", pick(vec![Target::Object(x)]));
    assert_eq!(hn(&g, 0), n + 2);
}

// ---- Attacks ----

#[test]
fn commissar_severina_raine_drains_each_opponent() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Commissar Severina Raine");
    let b = put_n(&mut g, 0, "Grizzly Bears", 2);
    put(&mut g, 0, "Grizzly Bears"); // stays home
    attack(&mut g, &[c, b[0], b[1]], 2, first);
    assert_eq!(moved(&g), vec![0, -2, -2, -2]);
    let n = hn(&g, 0);
    act(&mut g, Action::ActivateWith(c, 0, b[0]));
    settle(&mut g);
    assert_eq!(
        (hn(&g, 0), life(&g)[0], zone(&g, b[0])),
        (n + 1, 42, Zone::Graveyard)
    );
}

#[test]
fn blossoming_bogbeast_counts_its_own_life() {
    let mut g = game2();
    let (x, b) = (
        put(&mut g, 0, "Blossoming Bogbeast"),
        put(&mut g, 0, "Grizzly Bears"),
    );
    attack(&mut g, &[x], 1, first);
    assert_eq!((pt(&g, x), pt(&g, b), life(&g)[0]), ((5, 5), (4, 4), 42));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
}

#[test]
fn wyleth_draws_for_what_it_wears() {
    let mut g = game2();
    let w = put(&mut g, 0, "Wyleth, Soul of Steel");
    let e = put(&mut g, 0, "Empyrial Plate");
    put(&mut g, 0, "Empyrial Plate"); // not on Wyleth
    activate(&mut g, e, 0, pick(vec![Target::Object(w)]));
    let n = hn(&g, 0);
    attack(&mut g, &[w], 1, first);
    assert_eq!(hn(&g, 0), n + 1);
}

#[test]
fn arabella_counts_small_creatures() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Arabella, Abandoned Doll");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Highborn Vampire"); // power 4
    put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[a], 2, first);
    assert_eq!(moved(&g), vec![2, -2, -2, -2]);
}

#[test]
fn terra_ravager_counts_the_defending_players_lands() {
    let mut g = multi(4);
    let t = put(&mut g, 0, "Terra Ravager");
    put_n(&mut g, 2, "Plains", 3);
    attack(&mut g, &[t], 2, first);
    assert_eq!(pt(&g, t), (28, 4)); // seat 2's 28, not seat 1's 25
}

#[test]
fn thundering_raiju_counts_other_modified_creatures() {
    let mut g = multi(4);
    let r = put(&mut g, 0, "Thundering Raiju");
    let b = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 1, "Grizzly Bears");
    g.objects[foe.0 as usize].counters = 1;
    attack(&mut g, &[r], 2, pick(vec![Target::Object(b)]));
    assert_eq!((counters(&g, b), moved(&g)), (1, vec![0, -1, -1, -1]));
}

#[test]
fn korok_counts_opponents_attacked() {
    let mut g = multi(4);
    let k = put(&mut g, 0, "Korok, Liberated Rage");
    let b = put_n(&mut g, 0, "Grizzly Bears", 2);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for (x, q) in [(k, 2), (b[0], 2), (b[1], 3)] {
        act(&mut g, Action::AttackPlayer(x, q));
    }
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!((pt(&g, k), pt(&g, b[0])), ((4, 4), (4, 4)), "seats 2 and 3");
}

#[test]
fn kurn_counts_opponents_attacked() {
    let mut g = multi(4);
    let k = put(&mut g, 0, "Kurn, Son of Mogh");
    let b = put_n(&mut g, 0, "Grizzly Bears", 2);
    let n = hn(&g, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for (x, q) in [(k, 2), (b[0], 1), (b[1], 3)] {
        act(&mut g, Action::AttackPlayer(x, q));
    }
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!((hn(&g, 0), moved(&g)), (n + 3, vec![-3, 0, 0, 0]));
}

#[test]
fn kurn_draws_one_at_two_seats() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kurn, Son of Mogh");
    let n = hn(&g, 0);
    attack(&mut g, &[k], 1, first);
    assert_eq!((hn(&g, 0), life(&g)[0]), (n + 1, 39));
}

#[test]
fn orcish_siegemaster_takes_the_greatest_power() {
    let mut g = game2();
    let o = put(&mut g, 0, "Orcish Siegemaster");
    let goblin = put(&mut g, 0, "Goblin Piledriver");
    put(&mut g, 0, "Fire Elemental");
    put(&mut g, 1, "Darksteel Colossus");
    attack(&mut g, &[o], 1, first);
    assert_eq!(pt(&g, o), (5, 5));
    assert!(g.keywords(goblin).has(Keywords::TRAMPLE));
}

// ---- Steps ----

#[test]
fn defiling_daemogoth_drains_by_life_gained() {
    let mut g = multi(4);
    let d = put(&mut g, 0, "Defiling Daemogoth");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[d, b], 2, first);
    to_main2(&mut g);
    assert_eq!(moved(&g), vec![2, 0, -7, 0]);
    end_step(&mut g);
    assert_eq!(moved(&g), vec![2, -2, -9, -2]);
}

#[test]
fn kemba_makes_a_cat_per_equipment() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kemba, Kha Regent");
    for _ in 0..2 {
        let e = put(&mut g, 0, "Empyrial Plate");
        activate(&mut g, e, 0, pick(vec![Target::Object(k)]));
    }
    upkeep(&mut g);
    assert_eq!(tokens(&g, 0, "Cat").len(), 2);
}

#[test]
fn wolfcallers_howl_counts_full_hands() {
    let mut g = game_n(4);
    put(&mut g, 0, "Wolfcaller's Howl");
    for (p, n) in [(1, 2), (2, 3), (3, 5)] {
        // Each draws one more on their own turn: 3, 4 and 6 in player 0's upkeep.
        while let Some(&c) = g.players[p].hand.first() {
            g.players[p].hand.retain(|&x| x != c);
        }
        for _ in 0..n {
            hand(&mut g, p, "Plains");
        }
    }
    upkeep(&mut g);
    assert_eq!(tokens(&g, 0, "Wolf").len(), 2);
}

#[test]
fn priest_of_the_blessed_graf_counts_richer_opponents() {
    let mut g = game_n(4);
    put(&mut g, 0, "Priest of the Blessed Graf");
    for p in [2, 3] {
        put(&mut g, p, "Plains");
    }
    end_step(&mut g);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 2);
}

#[test]
fn oath_of_jace_scries_per_planeswalker() {
    let mut g = game2();
    let n = hn(&g, 0);
    play(&mut g, "Oath of Jace", first);
    assert_eq!(hn(&g, 0), n + 1);
    // No planeswalker: no scry, so nothing is asked.
    assert!(!asked_in_upkeep(&mut g));
    let w = put(&mut g, 0, "Garruk Wildspeaker");
    g.objects[w.0 as usize].loyalty = 3;
    assert!(asked_in_upkeep(&mut g), "scry 1");
}

#[test]
fn heidegger_counts_soldiers_then_bigger_armies() {
    let mut g = game_n(4);
    put(&mut g, 0, "Heidegger, Shinra Executive"); // a Soldier
    let b = put(&mut g, 0, "Grizzly Bears");
    put_n(&mut g, 2, "Grizzly Bears", 3);
    put_n(&mut g, 3, "Grizzly Bears", 2); // tied
    begin_combat(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(pt(&g, b), (3, 2));
    end_step(&mut g);
    assert_eq!(tokens(&g, 0, "Soldier").len(), 1);
}

#[test]
fn war_machine_lends_its_power() {
    let mut g = game2();
    let w = put(&mut g, 0, "War Machine, Legacy of Iron");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[w.0 as usize].counters = 2;
    begin_combat(&mut g, first);
    assert_eq!((pt(&g, b), pt(&g, w)), ((5, 2), (3, 5)));
}

#[test]
fn brambleguard_captain_may_pump_itself() {
    let mut g = game2();
    let c = put(&mut g, 0, "Brambleguard Captain");
    g.objects[c.0 as usize].counters = 1;
    begin_combat(&mut g, pick(vec![Target::Object(c)]));
    assert_eq!(pt(&g, c), (6, 4));
}

// ---- Other triggers ----

#[test]
fn erratic_cyclops_takes_the_mana_value() {
    let mut g = game2();
    let c = put(&mut g, 0, "Erratic Cyclops");
    play(&mut g, "Grizzly Bears", first);
    assert_eq!(pt(&g, c), (0, 8));
    play(&mut g, "Krenko's Command", first);
    assert_eq!(pt(&g, c), (2, 8));
}

#[test]
fn kresh_reads_the_dead_creatures_last_power() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kresh the Bloodbraided");
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 3;
    play(&mut g, "Murder", |g| {
        let l = g.legal_actions();
        [Action::Target(Target::Object(b)), Action::Yes]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(counters(&g, k), 5);
}

#[test]
fn ondu_cleric_counts_allies() {
    let mut g = game2();
    put(&mut g, 0, "Sea Gate Loremaster");
    play(&mut g, "Ondu Cleric", yes_or_first);
    assert_eq!(life(&g)[0], 42);
    play(&mut g, "Sea Gate Loremaster", no_or_first);
    assert_eq!(life(&g)[0], 42);
}

// ---- Activated ----

#[test]
fn sea_gate_loremaster_draws_per_ally() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sea Gate Loremaster");
    put(&mut g, 0, "Ondu Cleric");
    let n = hn(&g, 0);
    activate(&mut g, s, 0, first);
    assert_eq!(hn(&g, 0), n + 2);
}

#[test]
fn blight_pile_drains_by_defenders() {
    let mut g = game_n(4);
    let b = put(&mut g, 0, "Blight Pile");
    put(&mut g, 0, "Wall of Blossoms");
    put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, b, 0, first);
    assert_eq!(moved(&g), vec![0, -2, -2, -2]);
}

#[test]
fn bosh_throws_an_artifact() {
    let mut g = game_n(4);
    let b = put(&mut g, 0, "Bosh, Iron Golem");
    let c = put(&mut g, 0, "Darksteel Colossus");
    act(&mut g, Action::ActivateWith(b, 0, c));
    run(&mut g, pick(vec![SEAT2]));
    assert_eq!(moved(&g), vec![0, 0, -11, 0]);
}

#[test]
fn bighorner_rancher_reads_the_others() {
    let mut g = game2();
    let b = put(&mut g, 0, "Bighorner Rancher");
    put(&mut g, 0, "Yargle, Goliath of Otaria");
    activate(&mut g, b, 0, first);
    assert_eq!(g.players[0].pool.len(), 3);
    activate(&mut g, b, 1, first);
    assert_eq!(life(&g)[0], 49);
}

#[test]
fn falkenrath_exterminator_grows_then_shoots() {
    let mut g = multi(4);
    let f = put(&mut g, 0, "Falkenrath Exterminator");
    let foe = put(&mut g, 3, "Highborn Vampire");
    attack(&mut g, &[f], 2, first);
    to_main2(&mut g);
    assert_eq!((counters(&g, f), moved(&g)), (1, vec![0, 0, -1, 0]));
    g.objects[f.0 as usize].counters = 2;
    activate(&mut g, f, 0, pick(vec![Target::Object(foe)]));
    assert_eq!(g.obj(foe).damage, 2);
}

#[test]
fn heroes_bane_doubles() {
    let mut g = game2();
    let h = play(&mut g, "Heroes' Bane", first);
    assert_eq!(pt(&g, h), (4, 4));
    activate(&mut g, h, 0, first);
    assert_eq!(counters(&g, h), 8);
}

#[test]
fn pia_counts_artifacts() {
    let mut g = game2();
    let p = play(&mut g, "Pia, Determined Rebuilder", first);
    put(&mut g, 0, "Sol Ring");
    let foe = put(&mut g, 1, "Grizzly Bears");
    activate(&mut g, p, 0, pick(vec![Target::Object(foe)]));
    assert_eq!(pt(&g, foe), (4, 2));
}

#[test]
fn cloudpost_counts_every_locus() {
    let mut g = game_n(4);
    let c = put(&mut g, 0, "Cloudpost");
    put(&mut g, 2, "Cloudpost");
    activate(&mut g, c, 0, first);
    assert_eq!(g.players[0].pool.len(), 2);
    assert!(g.players[0].pool.iter().all(|m| m.colorless));
    let h = hand(&mut g, 0, "Cloudpost");
    act(&mut g, Action::PlayLand(h));
    assert!(g.obj(h).tapped);
}

// ---- Spells ----

#[test]
fn mana_geyser_counts_opponents_tapped_lands() {
    let mut g = game_n(4);
    for (p, n) in [(0, 2), (1, 1), (2, 3)] {
        for x in named(&g, p, "Plains").into_iter().take(n) {
            g.objects[x.0 as usize].tapped = true;
        }
    }
    play(&mut g, "Mana Geyser", first);
    assert_eq!(g.players[0].pool.len(), 4);
}

#[test]
fn battle_hymn_counts_creatures() {
    let mut g = game2();
    put_n(&mut g, 0, "Grizzly Bears", 3);
    put(&mut g, 1, "Grizzly Bears");
    play(&mut g, "Battle Hymn", first);
    assert_eq!(g.players[0].pool.len(), 3);
}

#[test]
fn one_with_the_machine_takes_the_greatest() {
    let mut g = game2();
    put(&mut g, 0, "Empyrial Plate"); // 2
    put(&mut g, 0, "Walking Archive"); // 3
    put(&mut g, 1, "Darksteel Colossus");
    let n = hn(&g, 0);
    play(&mut g, "One with the Machine", first);
    assert_eq!(hn(&g, 0), n + 3);
}

#[test]
fn deluge_of_doom_counts_only_your_graveyard() {
    let mut g = game2();
    graveyard(&mut g, 0, "Memnite");
    graveyard(&mut g, 1, "Murder");
    let (b, v) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 1, "Highborn Vampire"),
    );
    play(&mut g, "Deluge of Doom", first);
    assert_eq!((zone(&g, b), pt(&g, v)), (Zone::Graveyard, (2, 1)));
}

#[test]
fn elemental_spectacle_counts_colors_then_creatures() {
    let mut g = game2();
    put(&mut g, 0, "Kresh the Bloodbraided");
    play(&mut g, "Elemental Spectacle", first);
    let t = tokens(&g, 0, "Elemental");
    assert_eq!((t.len(), pt(&g, t[0]), life(&g)[0]), (3, (5, 5), 44));
}

#[test]
fn crypt_incursion_exiles_one_players_creatures() {
    let mut g = game_n(4);
    for p in 0..4 {
        graveyard_n(&mut g, p, "Grizzly Bears", 2);
        graveyard(&mut g, p, "Murder");
    }
    play(&mut g, "Crypt Incursion", pick(vec![SEAT2]));
    let left: Vec<usize> = (1..4).map(|p| g.players[p].graveyard.len()).collect();
    assert_eq!((left, moved(&g)), (vec![3, 1, 3], vec![6, 0, 0, 0]));
}

#[test]
fn grim_flowering_draws_per_creature_card() {
    let mut g = game2();
    graveyard_n(&mut g, 0, "Grizzly Bears", 3);
    graveyard(&mut g, 0, "Murder");
    let n = hn(&g, 0);
    play(&mut g, "Grim Flowering", first);
    assert_eq!(hn(&g, 0), n + 3);
}

#[test]
fn momentous_fall_uses_the_sacrificed_creature() {
    let mut g = game2();
    let y = put(&mut g, 0, "Yargle, Goliath of Otaria"); // 3/9
    g.objects[y.0 as usize].counters = 1;
    let n = hn(&g, 0);
    let c = hand(&mut g, 0, "Momentous Fall");
    act(&mut g, Action::CastWith(c, y));
    settle(&mut g);
    assert_eq!((hn(&g, 0), life(&g)[0]), (n + 4, 50));
}

/// Player 0 casts `x`-spell Commander's Insight with X = 2 (mana value 5); then player 0 answers it
/// with `counter`.
fn counter_an_x_spell(counter: &str) -> Game {
    let mut g = game_with(2, 9);
    let c = hand(&mut g, 0, "Commander's Insight");
    let k = hand(&mut g, 0, counter);
    act(&mut g, Action::CastX(c, 2));
    act(&mut g, Action::Target(Target::Player(0)));
    let n = hn(&g, 0);
    act(&mut g, Action::Cast(k));
    run(&mut g, first);
    assert_eq!((zone(&g, c), hn(&g, 0)), (Zone::Graveyard, n - 1));
    g
}

#[test]
fn access_denied_counts_x() {
    let g = counter_an_x_spell("Access Denied");
    assert_eq!(tokens(&g, 0, "Thopter").len(), 5);
}

#[test]
fn spell_swindle_counts_x() {
    let g = counter_an_x_spell("Spell Swindle");
    assert_eq!(tokens(&g, 0, "Treasure").len(), 5);
}

#[test]
fn electrosiphon_counts_x() {
    let g = counter_an_x_spell("Electrosiphon");
    assert_eq!(g.players[0].energy, 5);
}

#[test]
fn mass_appeal_draws_per_human() {
    let mut g = game2();
    put(&mut g, 0, "Heidegger, Shinra Executive");
    put(&mut g, 0, "Grizzly Bears");
    let n = hn(&g, 0);
    play(&mut g, "Mass Appeal", first);
    assert_eq!(hn(&g, 0), n + 1);
}

#[test]
fn souls_majesty_draws_by_power() {
    let mut g = game2();
    let f = put(&mut g, 0, "Fire Elemental");
    let n = hn(&g, 0);
    play(&mut g, "Soul's Majesty", pick(vec![Target::Object(f)]));
    assert_eq!(hn(&g, 0), n + 5);
}

#[test]
fn incite_rebellion_counts_each_player_separately() {
    let mut g = game_n(4);
    let mine = put(&mut g, 0, "Highborn Vampire");
    let theirs = put_n(&mut g, 2, "Thundercloud Shaman", 3);
    let dead = put_n(&mut g, 3, "Grizzly Bears", 2);
    play(&mut g, "Incite Rebellion", first);
    assert_eq!(moved(&g), vec![-1, 0, -3, -2]);
    assert_eq!((g.obj(mine).damage, g.obj(theirs[2]).damage), (1, 3));
    assert!(dead.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
}

#[test]
fn fall_of_the_hammer_needs_another_target() {
    let mut g = game2();
    let f = put(&mut g, 0, "Fire Elemental");
    let y = put(&mut g, 1, "Yargle, Goliath of Otaria");
    let c = hand(&mut g, 0, "Fall of the Hammer");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(f)));
    if g.pending == Pending::ChooseTarget(0) {
        assert_eq!(object_targets(&g), vec![y], "not the first target");
    }
    settle(&mut g);
    assert_eq!((g.obj(y).damage, g.obj(f).damage), (5, 0));
}

#[test]
fn fall_of_the_hammer_cannot_be_cast_with_one_creature() {
    let mut g = game2();
    put(&mut g, 0, "Fire Elemental");
    let c = hand(&mut g, 0, "Fall of the Hammer");
    assert!(!g.legal_actions().contains(&Action::Cast(c)));
}

#[test]
fn massive_raid_hits_any_target() {
    let mut g = game_n(4);
    put_n(&mut g, 0, "Grizzly Bears", 3);
    play(&mut g, "Massive Raid", pick(vec![SEAT2]));
    assert_eq!(moved(&g), vec![0, 0, -3, 0]);
}

#[test]
fn ground_assault_counts_lands() {
    let mut g = game2();
    let y = put(&mut g, 1, "Darksteel Colossus");
    play(&mut g, "Ground Assault", pick(vec![Target::Object(y)]));
    assert_eq!(g.obj(y).damage, 25);
}

#[test]
fn fists_of_flame_counts_its_own_card() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let drawn = g.draws_this_turn[0] as i32;
    play(&mut g, "Fists of Flame", pick(vec![Target::Object(b)]));
    assert_eq!(pt(&g, b), (3 + drawn, 2));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
}

#[test]
fn curious_herd_counts_the_chosen_opponents_artifacts() {
    let mut g = game_n(4);
    put_n(&mut g, 2, "Sol Ring", 2);
    put_n(&mut g, 1, "Sol Ring", 3);
    play(&mut g, "Curious Herd", pick(vec![SEAT2]));
    assert_eq!(tokens(&g, 0, "Beast").len(), 2);
}

#[test]
fn flame_on_counts_spells_in_the_graveyard() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    graveyard_n(&mut g, 0, "Murder", 2);
    graveyard(&mut g, 0, "Plains");
    graveyard(&mut g, 0, "Grizzly Bears");
    let c = play(&mut g, "Flame On!", pick(vec![Target::Object(b)]));
    assert_eq!((counters(&g, b), zone(&g, c)), (2, Zone::Exile), "rebound");
    assert!(g.keywords(b).has(Keywords::FLYING));
}

#[test]
fn ugins_insight_scries_then_draws() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    let n = hn(&g, 0);
    let mut asked = 0;
    play(&mut g, "Ugin's Insight", |g| {
        asked += 1;
        first(g)
    });
    assert!(asked >= 1);
    assert_eq!(hn(&g, 0), n + 3);
}

#[test]
fn body_count_counts_your_dead() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Body Count");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Thundercloud Shaman");
    put_n(&mut g, 0, "Swamp", 6);
    for x in [mine, theirs] {
        play(&mut g, "Murder", pick(vec![Target::Object(x)]));
    }
    // Spectacle: only once an opponent lost life this turn.
    assert!(!g.legal_actions().contains(&Action::CastAlternative(c)));
    put(&mut g, 0, "Savannah Lions");
    play(&mut g, "Massive Raid", pick(vec![Target::Player(1)]));
    let n = hn(&g, 0);
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!(hn(&g, 0), n, "one drawn, one spent");
}

#[test]
fn recurring_insight_reads_the_target_opponents_hand() {
    let mut g = game_n(4);
    for _ in 0..2 {
        hand(&mut g, 2, "Plains");
    }
    let (n, theirs) = (hn(&g, 0), hn(&g, 2));
    assert_ne!(theirs, hn(&g, 1));
    let c = play(&mut g, "Recurring Insight", pick(vec![SEAT2]));
    assert_eq!((hn(&g, 0), zone(&g, c)), (n + theirs, Zone::Exile));
}

#[test]
fn spectral_deluge_returns_small_opposing_creatures() {
    let mut g = game_n(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 2, "Grizzly Bears"));
    let big = put(&mut g, 3, "Yargle, Goliath of Otaria");
    play(&mut g, "Spectral Deluge", first);
    assert_eq!(
        [mine, a, b, big].map(|x| zone(&g, x) == Zone::Battlefield),
        [true, false, false, true]
    );
}

#[test]
fn commanders_insight_counts_that_players_casts() {
    let mut g = game_n(4);
    for (p, n) in [(0, 1), (2, 3)] {
        let c = (0..g.objects.len())
            .map(|i| ObjId(i as _))
            .find(|&c| g.is_commander(c) && g.obj(c).owner == p)
            .expect("a commander");
        g.objects[c.0 as usize].command_zone_casts = n;
    }
    let before: Vec<usize> = (0..4).map(|p| hn(&g, p)).collect();
    let c = hand(&mut g, 0, "Commander's Insight");
    cast_x(&mut g, c, 1, pick(vec![SEAT2]));
    let drawn: Vec<usize> = (0..4).map(|p| hn(&g, p) - before[p]).collect();
    assert_eq!(drawn, vec![0, 0, 4, 0]);
}

#[test]
fn terisiares_devastation_counts_its_powerstones() {
    let mut g = game2();
    put(&mut g, 0, "Sol Ring");
    let (b, y) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 1, "Yargle, Goliath of Otaria"),
    );
    let c = hand(&mut g, 0, "Terisiare's Devastation");
    cast_x(&mut g, c, 2, first);
    let stones = tokens(&g, 0, "Powerstone");
    assert_eq!((stones.len(), life(&g)), (2, vec![38, 40]));
    assert!(stones.iter().all(|&x| g.obj(x).tapped));
    assert_eq!((zone(&g, b), pt(&g, y)), (Zone::Graveyard, (0, 6)));
}

#[test]
fn nova_flame_hits_every_other_creature() {
    let mut g = game_n(4);
    let b = put(&mut g, 0, "Grizzly Bears");
    let mine = put(&mut g, 0, "Yargle, Goliath of Otaria");
    let theirs = put(&mut g, 2, "Yargle, Goliath of Otaria");
    let c = hand(&mut g, 0, "Nova Flame");
    cast_x(&mut g, c, 3, pick(vec![Target::Object(b)]));
    assert_eq!((counters(&g, b), g.obj(b).damage), (3, 0));
    assert_eq!((g.obj(mine).damage, g.obj(theirs).damage), (5, 5));
}

// ---- League cards ----

#[test]
fn endless_ranks_rounds_down() {
    let mut g = game2();
    put(&mut g, 0, "Endless Ranks of the Dead");
    put_n(&mut g, 0, "Gravedigger", 5);
    upkeep(&mut g);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 2);
}

#[test]
fn diregraf_colossus_counts_and_makes_zombies() {
    let mut g = game2();
    graveyard_n(&mut g, 0, "Gravedigger", 2);
    graveyard(&mut g, 1, "Gravedigger");
    let c = play(&mut g, "Diregraf Colossus", first);
    assert_eq!(counters(&g, c), 2);
    play(&mut g, "Gravedigger", first);
    let t = tokens(&g, 0, "Zombie");
    assert_eq!((t.len(), g.obj(t[0]).tapped), (1, true));
}

#[test]
fn olivias_wrath_spares_vampires() {
    let mut g = game2();
    let v = put_n(&mut g, 0, "Highborn Vampire", 2);
    let theirs = put(&mut g, 1, "Highborn Vampire");
    let (dead, y) = (
        put(&mut g, 1, "Grizzly Bears"),
        put(&mut g, 1, "Yargle, Goliath of Otaria"),
    );
    play(&mut g, "Olivia's Wrath", first);
    assert_eq!(
        (pt(&g, v[0]), pt(&g, theirs), pt(&g, y)),
        ((4, 3), (4, 3), (1, 7))
    );
    assert_eq!(zone(&g, dead), Zone::Graveyard);
}

#[test]
fn within_range_counts_the_attackers_of_each_opponent() {
    let mut g = multi(4);
    play(&mut g, "Within Range", first);
    assert_eq!(tokens(&g, 0, "Warrior").len(), 2);
    let b = put_n(&mut g, 0, "Grizzly Bears", 3);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for (x, q) in [(b[0], 2), (b[1], 2), (b[2], 3)] {
        act(&mut g, Action::AttackPlayer(x, q));
    }
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(moved(&g), vec![0, 0, -2, -1]);
}

#[test]
fn keep_watch_draws_per_attacker() {
    let mut g = game2();
    let b = put_n(&mut g, 0, "Grizzly Bears", 3);
    attack(&mut g, &b[..2], 1, first);
    let n = hn(&g, 0);
    play(&mut g, "Keep Watch", first);
    assert_eq!(hn(&g, 0), n + 2);
}

#[test]
fn goblin_piledriver_counts_other_attacking_goblins() {
    let mut g = game2();
    let p = put(&mut g, 0, "Goblin Piledriver");
    let s = put_n(&mut g, 0, "Swab Goblin", 3);
    let b = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[p, s[0], s[1], b], 1, first);
    assert_eq!(pt(&g, p), (5, 2));
    // Protection from blue: a blue spell can't target it.
    let foe = put(&mut g, 1, "Goblin Piledriver");
    let r = hand(&mut g, 0, "Pongify");
    act(&mut g, Action::Cast(r));
    assert!(!object_targets(&g).contains(&foe) && object_targets(&g).contains(&b));
}

#[test]
fn walking_archive_draws_for_the_player_whose_upkeep_it_is() {
    let mut g = game_n(4);
    let w = play(&mut g, "Walking Archive", first);
    activate(&mut g, w, 0, first);
    assert_eq!(counters(&g, w), 2);
    let deck = |g: &Game| (0..4).map(|p| g.players[p].library.len()).collect::<Vec<_>>();
    let before = deck(&g);
    advance(&mut g, |g| {
        g.turn == 5 && matches!(g.step, Step::Draw | Step::Main1)
    });
    assert_eq!(g.active, 2);
    let drawn: Vec<usize> = deck(&g).iter().zip(before).map(|(now, b)| b - now).collect();
    // Two in their own upkeep and one in their draw step; not seat 0, not seat 3 yet.
    assert_eq!(drawn, vec![0, 3, 3, 0]);
}

#[test]
fn aerith_leaves_her_counters_to_legends() {
    let mut g = game2();
    let a = put(&mut g, 0, "Aerith Gainsborough");
    let (k, b) = (
        put(&mut g, 0, "Kresh the Bloodbraided"),
        put(&mut g, 0, "Grizzly Bears"),
    );
    put(&mut g, 0, "Daxos, Blessed by the Sun");
    play(&mut g, "Savannah Lions", first); // Daxos: gain 1
    play(&mut g, "Savannah Lions", first);
    assert_eq!(counters(&g, a), 2);
    // Kresh doesn't take his own.
    play(&mut g, "Murder", |g| {
        let l = g.legal_actions();
        [Action::Target(Target::Object(a)), Action::No]
            .into_iter()
            .find(|x| l.contains(x))
            .unwrap_or(l[0])
    });
    assert_eq!((counters(&g, k), counters(&g, b)), (2, 0));
}

#[test]
fn dancing_from_dark_reads_the_spells_mana_value() {
    let mut g = game2();
    put(&mut g, 0, "Dancing from Dark to Dawn");
    let b = put(&mut g, 0, "Grizzly Bears");
    play(&mut g, "Highborn Vampire", pick(vec![Target::Object(b)]));
    assert_eq!(counters(&g, b), 4);
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Bear").len(), 1);
}

#[test]
fn mercadias_downfall_uses_each_attackers_defending_player() {
    let mut g = multi(4);
    put_n(&mut g, 2, "Cloudpost", 3);
    put(&mut g, 3, "Cloudpost");
    let b = put_n(&mut g, 0, "Grizzly Bears", 3);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(b[0], 2));
    act(&mut g, Action::AttackPlayer(b[1], 3));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    play(&mut g, "Mercadia's Downfall", first);
    assert_eq!(
        [pt(&g, b[0]), pt(&g, b[1]), pt(&g, b[2])],
        [(5, 2), (3, 2), (2, 2)]
    );
}

#[test]
fn crowded_crypt_remembers_its_counters() {
    let mut g = game2();
    let c = put(&mut g, 0, "Crowded Crypt");
    for _ in 0..2 {
        let b = put(&mut g, 0, "Grizzly Bears");
        put_n(&mut g, 0, "Swamp", 3);
        play(&mut g, "Murder", pick(vec![Target::Object(b)]));
    }
    put_n(&mut g, 0, "Swamp", 6);
    let n = g.def_of(c).activated.len() - 1;
    activate(&mut g, c, n, first);
    let t = tokens(&g, 0, "Zombie");
    assert_eq!((zone(&g, c), t.len()), (Zone::Graveyard, 2));
}

#[test]
fn volcanic_torrent_counts_spells_cast() {
    let mut g = game_n(4);
    for p in 0..4 {
        // Nothing to cascade into.
        for &x in g.players[p].library.clone().iter() {
            assert_eq!(g.def_of(x).name, "Plains");
        }
    }
    play(&mut g, "Savannah Lions", first);
    let mine = put(&mut g, 0, "Yargle, Goliath of Otaria");
    let (y, z) = (
        put(&mut g, 2, "Yargle, Goliath of Otaria"),
        put(&mut g, 3, "Yargle, Goliath of Otaria"),
    );
    play(&mut g, "Volcanic Torrent", first);
    assert_eq!([mine, y, z].map(|x| g.obj(x).damage), [0, 2, 2]);
    assert_eq!(moved(&g), vec![0; 4]);
}

#[test]
fn lock_and_load_counts_the_other_spells() {
    let mut g = game2();
    play(&mut g, "Krenko's Command", first);
    play(&mut g, "Krenko's Command", first);
    play(&mut g, "Savannah Lions", first);
    let n = hn(&g, 0);
    play(&mut g, "Lock and Load", first);
    assert_eq!(hn(&g, 0), n + 3);
}

#[test]
fn pyretic_charge_counts_the_discarded_cards() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let n = hn(&g, 0) as i32;
    assert!(n > 0);
    play(&mut g, "Pyretic Charge", first);
    assert_eq!((hn(&g, 0), pt(&g, b)), (4, (2 + n, 2)));
}

#[test]
fn gempalm_incinerator_counts_goblins_everywhere() {
    let mut g = game2();
    put_n(&mut g, 0, "Swab Goblin", 2);
    put(&mut g, 1, "Swab Goblin");
    let y = put(&mut g, 1, "Yargle, Goliath of Otaria");
    let c = hand(&mut g, 0, "Gempalm Incinerator");
    let n = hn(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Target(Target::Object(y)), Action::Yes]
            .into_iter()
            .find(|x| l.contains(x))
            .unwrap_or(l[0])
    });
    assert_eq!((g.obj(y).damage, hn(&g, 0), zone(&g, c)), (3, n, Zone::Graveyard));
}

#[test]
fn descent_into_avernus_treats_everyone_alike() {
    let mut g = game_n(4);
    put(&mut g, 0, "Descent into Avernus");
    upkeep(&mut g);
    assert_eq!(moved(&g), vec![-2; 4]);
    assert!((0..4).all(|p| tokens(&g, p, "Treasure").len() == 2));
}

#[test]
fn syphon_soul_gains_what_it_dealt() {
    let mut g = game_n(4);
    play(&mut g, "Syphon Soul", first);
    assert_eq!(moved(&g), vec![6, -2, -2, -2]);
}

#[test]
fn creeping_bloodsucker_gains_what_it_dealt() {
    let mut g = game_n(4);
    put(&mut g, 0, "Creeping Bloodsucker");
    upkeep(&mut g);
    assert_eq!(moved(&g), vec![3, -1, -1, -1]);
}

#[test]
fn glittering_stockpile_pays_out() {
    let mut g = game2();
    let s = put(&mut g, 0, "Glittering Stockpile");
    activate(&mut g, s, 0, first);
    assert_eq!((g.players[0].pool.len(), g.obj(s).kind_counters), (1, 1));
    g.objects[s.0 as usize].tapped = false;
    g.objects[s.0 as usize].kind_counters = 3;
    activate(&mut g, s, 1, first);
    assert_eq!((g.players[0].pool.len(), zone(&g, s)), (4, Zone::Graveyard));
}

// ---- More ----

#[test]
fn tromell_proliferates_per_new_creature() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tromell, Seymour's Butler");
    let x = play(&mut g, "Savannah Lions", first);
    let y = play(&mut g, "Grizzly Bears", first);
    assert_eq!((counters(&g, x), counters(&g, y)), (1, 1));
    play(&mut g, "Krenko's Command", first);
    assert!(tokens(&g, 0, "Goblin").iter().all(|&t| counters(&g, t) == 0));
    activate(&mut g, t, 0, |g| {
        let l = g.legal_actions();
        let want = [Action::Pick(x), Action::Yes];
        want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert_eq!(counters(&g, x), 3, "twice");
}

#[test]
fn karn_counts_colors_among_other_artifacts() {
    let mut g = game2();
    put(&mut g, 0, "Kurn, Son of Mogh"); // not an artifact
    put(&mut g, 0, "Arabella, Abandoned Doll"); // red and white
    put(&mut g, 0, "Korok, Liberated Rage"); // white
    let n = hn(&g, 0);
    play(&mut g, "Karn, Gilded Guardian", first);
    assert_eq!(hn(&g, 0), n + 2);
}

#[test]
fn goblin_razerunners_may_throw_their_counters() {
    let mut g = game_n(4);
    let r = put(&mut g, 0, "Goblin Razerunners");
    for _ in 0..2 {
        let l = named(&g, 0, "Plains")[0];
        act(&mut g, Action::ActivateWith(r, 0, l));
        settle(&mut g);
    }
    assert_eq!(counters(&g, r), 2);
    advance(&mut g, |g| {
        g.step == Step::End || matches!(g.pending, Pending::ChooseTarget(_))
    });
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Target(SEAT2), Action::Yes]
            .into_iter()
            .find(|x| l.contains(x))
            .unwrap_or(l[0])
    });
    assert_eq!(moved(&g), vec![0, 0, -2, 0]);
}

#[test]
fn haldir_lifts_the_other_elves() {
    let mut g = game2();
    let e = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let h = hand(&mut g, 0, "Haldir, Lórien Lieutenant");
    cast_x(&mut g, h, 3, first);
    activate(&mut g, h, 0, first);
    assert_eq!([pt(&g, h), pt(&g, e), pt(&g, theirs)], [(3, 3), (4, 4), (1, 1)]);
    assert!(g.keywords(e).has(Keywords::VIGILANCE));
}

#[test]
fn lena_shields_the_weaker_with_her_last_power() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let l = play(&mut g, "Lena, Selfless Champion", first);
    let t = tokens(&g, 0, "Soldier");
    assert_eq!(t.len(), 2, "the Bears and Lena herself");
    g.objects[l.0 as usize].counters = 1; // power 4
    let (e, three) = (
        put(&mut g, 0, "Highborn Vampire"),
        put(&mut g, 0, "Commissar Severina Raine"),
    );
    g.objects[three.0 as usize].counters = 1; // power 3: her printed power wouldn't cover it
    activate(&mut g, l, 0, first);
    let safe = |x| g.keywords(x).has(Keywords::INDESTRUCTIBLE);
    assert_eq!(
        [safe(b), safe(t[0]), safe(three), safe(e)],
        [true, true, true, false]
    );
}

#[test]
fn improvised_arsenal_copies_itself() {
    let mut g = game2();
    let (e, b) = (
        put(&mut g, 0, "Improvised Arsenal"),
        put(&mut g, 0, "Grizzly Bears"),
    );
    put(&mut g, 1, "Sol Ring");
    let last = g.def_of(e).activated.len() - 1;
    activate(&mut g, e, last, pick(vec![Target::Object(b)]));
    assert_eq!(pt(&g, b), (3, 2));
    activate(&mut g, e, 0, first);
    assert_eq!(named(&g, 0, "Improvised Arsenal").len(), 2);
    assert_eq!(pt(&g, b), (4, 2));
}

#[test]
fn deadly_tempest_bills_each_player_for_their_own() {
    let mut g = game_n(4);
    put(&mut g, 0, "Grizzly Bears");
    put_n(&mut g, 2, "Grizzly Bears", 3);
    let safe = put(&mut g, 3, "Darksteel Colossus");
    put(&mut g, 3, "Grizzly Bears");
    play(&mut g, "Deadly Tempest", first);
    assert_eq!(moved(&g), vec![-1, 0, -3, -1]);
    assert_eq!(zone(&g, safe), Zone::Battlefield);
}

#[test]
fn the_swarmlord_counts_commander_casts() {
    let mut g = game2();
    let c = (0..g.objects.len())
        .map(|i| g.objects[i].id)
        .find(|&c| g.is_commander(c) && g.obj(c).owner == 0)
        .expect("a commander");
    g.objects[c.0 as usize].command_zone_casts = 2;
    let s = play(&mut g, "The Swarmlord", first);
    assert_eq!(counters(&g, s), 4);
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    g.objects[a.0 as usize].counters = 1;
    put_n(&mut g, 0, "Swamp", 6);
    let n = hn(&g, 0);
    play(&mut g, "Murder", pick(vec![Target::Object(a)]));
    assert_eq!(hn(&g, 0), n + 1);
    play(&mut g, "Murder", pick(vec![Target::Object(b)]));
    assert_eq!(hn(&g, 0), n + 1);
}

#[test]
fn noxious_gearhulk_gains_only_if_it_destroys() {
    let mut g = game2();
    let y = put(&mut g, 1, "Yargle, Goliath of Otaria");
    let c = put(&mut g, 1, "Darksteel Colossus");
    let yes = |x: ObjId| {
        move |g: &Game| {
            let l = g.legal_actions();
            [Action::Target(Target::Object(x)), Action::Yes]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        }
    };
    play(&mut g, "Noxious Gearhulk", yes(c));
    assert_eq!((life(&g)[0], zone(&g, c)), (40, Zone::Battlefield));
    play(&mut g, "Noxious Gearhulk", yes(y));
    assert_eq!((life(&g)[0], zone(&g, y)), (49, Zone::Graveyard));
}

#[test]
fn spoils_of_blood_makes_one_big_horror() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Spoils of Blood");
    put_n(&mut g, 0, "Swamp", 4);
    for p in 0..2 {
        let b = put(&mut g, p, "Grizzly Bears");
        play(&mut g, "Murder", pick(vec![Target::Object(b)]));
    }
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Horror");
    assert_eq!((t.len(), pt(&g, t[0])), (1, (2, 2)));
}

#[test]
fn flaming_tyrannosaurus_dies_with_its_grown_power() {
    let mut g = game_n(4);
    let f = put(&mut g, 0, "Flaming Tyrannosaurus");
    let d = graveyard(&mut g, 0, "Desperate Ravings");
    play(&mut g, "Savannah Lions", first); // from hand: nothing
    assert_eq!(moved(&g), vec![0; 4]);
    put_n(&mut g, 0, "Island", 3);
    act(&mut g, Action::CastFlashback(d));
    run(&mut g, pick(vec![SEAT2]));
    assert_eq!((moved(&g), counters(&g, f)), (vec![0, 0, -3, 0], 1));
    play(&mut g, "Murder", pick(vec![Target::Object(f)]));
    assert_eq!(moved(&g), vec![0, -6, -9, -6]);
}

#[test]
fn syphon_mind_draws_per_card_discarded() {
    let mut g = game_n(4);
    // Seat 3 has nothing to discard.
    let cards: Vec<ObjId> = g.players[3].hand.clone();
    g.players[3].hand.clear();
    assert!(!cards.is_empty());
    let c = hand(&mut g, 0, "Syphon Mind");
    let before: Vec<usize> = (0..4).map(|p| hn(&g, p)).collect();
    cast_with(&mut g, c, first);
    assert_eq!(hn(&g, 0), before[0] - 1 + 2);
    assert_eq!(
        [hn(&g, 1), hn(&g, 2), hn(&g, 3)],
        [before[1] - 1, before[2] - 1, 0]
    );
}

#[test]
fn vault_12_counts_everyones_rad_counters() {
    let mut g = game_n(4);
    let v = play(&mut g, "Vault 12: The Necropolis", first);
    let rad = |g: &Game| (0..4).map(|p| g.t8.rad[p].0).collect::<Vec<_>>();
    assert_eq!(rad(&g), vec![3, 3, 3, 3]);
    let b = put(&mut g, 0, "Grizzly Bears");
    // Only Plains are milled, so nobody loses a rad counter before chapter II.
    advance(&mut g, |g| {
        g.turn == 7 && g.step == Step::Main1 && g.items.is_empty() && g.triggered.is_empty()
    });
    let total: i32 = rad(&g).iter().sum();
    let t = tokens(&g, 0, "Zombie Mutant");
    assert_eq!((total, t.len()), (12, 12));
    advance(&mut g, |g| {
        g.turn == 11 && g.step == Step::Main1 && g.items.is_empty() && g.triggered.is_empty()
    });
    assert_eq!(
        (counters(&g, t[0]), counters(&g, b), zone(&g, v)),
        (2, 0, Zone::Graveyard)
    );
}

#[test]
fn thraben_charm_has_three_modes() {
    let mut g = game_n(4);
    put_n(&mut g, 0, "Grizzly Bears", 2);
    let y = put(&mut g, 2, "Yargle, Goliath of Otaria");
    let c = hand(&mut g, 0, "Thraben Charm");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![Target::Object(y)]));
    assert_eq!(g.obj(y).damage, 4);
    let e = put(&mut g, 3, "Descent into Avernus");
    let c = hand(&mut g, 0, "Thraben Charm");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![Target::Object(e)]));
    assert_eq!(zone(&g, e), Zone::Graveyard);
    for p in 0..4 {
        graveyard(&mut g, p, "Murder");
    }
    let mine = g.players[0].graveyard.len();
    let c = hand(&mut g, 0, "Thraben Charm");
    act(&mut g, Action::CastModal(c, 2));
    let mut want = vec![SEAT2, Target::Player(3)];
    run(&mut g, |g| {
        let l = g.legal_actions();
        match want.iter().position(|&t| l.contains(&Action::Target(t))) {
            Some(i) => Action::Target(want.remove(i)),
            None => *l
                .iter()
                .find(|a| !matches!(a, Action::Target(_)))
                .unwrap_or(&l[0]),
        }
    });
    let left: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    assert_eq!(left, vec![mine + 1, 1, 0, 0]);
}

// ---- Batch 5 ----

/// The first of these answers that is legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at(x: ObjId) -> Vec<Target> {
    vec![Target::Object(x)]
}

/// Whether playing `f` draws player 0 this many cards.
fn drawn(g: &mut Game, f: impl FnOnce(&mut Game)) -> usize {
    let n = g.players[0].library.len();
    f(g);
    n - g.players[0].library.len()
}

#[test]
fn tempest_djinn_counts_basic_islands() {
    let mut g = game2();
    let x = put(&mut g, 0, "Tempest Djinn");
    assert_eq!(pt(&g, x), (5, 4));
    put(&mut g, 0, "Command Tower");
    put(&mut g, 0, "Island");
    assert_eq!(pt(&g, x), (6, 4));
}

#[test]
fn wight_of_precinct_six_reads_every_opponents_graveyard() {
    let mut g = game_n(4);
    let x = put(&mut g, 0, "Wight of Precinct Six");
    for p in 0..4 {
        graveyard_n(&mut g, p, "Grizzly Bears", p + 1);
        graveyard(&mut g, p, "Murder");
    }
    assert_eq!(pt(&g, x), (10, 10));
}

#[test]
fn the_last_ride_shrinks_with_your_life() {
    let mut g = game2();
    let x = put(&mut g, 0, "The Last Ride");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.players[0].life = 5;
    let n = drawn(&mut g, |g| activate(g, x, 0, first));
    assert_eq!((n, life(&g)[0]), (1, 3));
    act(&mut g, Action::ActivateWith(x, 1, b));
    settle(&mut g);
    assert_eq!(pt(&g, x), (10, 10));
    // At 13 or more it dies as it becomes a creature.
    g.players[0].life = 13;
    act(&mut g, Action::PassPriority);
    assert_eq!(zone(&g, x), Zone::Graveyard);
}

#[test]
fn emissary_escort_reads_the_greatest_other_artifact() {
    let mut g = game2();
    let x = put(&mut g, 0, "Emissary Escort");
    assert_eq!(pt(&g, x), (0, 4));
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Darksteel Colossus");
    assert_eq!(pt(&g, x), (11, 4));
}

#[test]
fn commanders_insignia_counts_casts() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Commander's Insignia");
    assert_eq!(pt(&g, b), (2, 2));
    let c = (0..g.objects.len())
        .map(|i| g.objects[i].id)
        .find(|&c| g.is_commander(c) && g.obj(c).owner == 0)
        .expect("a commander");
    g.objects[c.0 as usize].command_zone_casts = 3;
    assert_eq!(pt(&g, b), (5, 5));
}

#[test]
fn seven_dwarves_count_each_other() {
    let mut g = game2();
    let x = put_n(&mut g, 0, "Seven Dwarves", 3);
    put(&mut g, 0, "Dwarven Trader");
    put(&mut g, 1, "Seven Dwarves");
    assert_eq!(pt(&g, x[0]), (4, 4));
}

#[test]
fn xande_counts_spells_in_your_graveyard() {
    let mut g = game2();
    let x = put(&mut g, 0, "Xande, Dark Mage");
    for n in ["Murder", "Sol Ring", "Grizzly Bears", "Plains"] {
        graveyard(&mut g, 0, n);
    }
    assert_eq!(pt(&g, x), (5, 5));
}

#[test]
fn academy_instructor_counts_officer_tokens() {
    let mut g = game2();
    let x = put(&mut g, 0, "Academy Instructor");
    put(&mut g, 0, "Chameleon Colossus"); // an Officer, but no token
    play(&mut g, "Divination", first);
    play(&mut g, "Savannah Lions", first);
    play(&mut g, "Divination", first);
    assert_eq!((tokens(&g, 0, "Officer").len(), pt(&g, x)), (2, (2, 3)));
}

#[test]
fn collective_drone_counts_artifact_creatures() {
    let mut g = game2();
    let x = put(&mut g, 0, "Collective Drone");
    put(&mut g, 0, "Ornithopter");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Ornithopter");
    assert_eq!(pt(&g, x), (2, 2));
}

#[test]
fn wilderness_elemental_counts_every_opponents_nonbasics() {
    let mut g = game_n(4);
    let x = put(&mut g, 0, "Wilderness Elemental");
    put(&mut g, 0, "Command Tower");
    put(&mut g, 2, "Command Tower");
    put_n(&mut g, 3, "Sea Gate", 2);
    assert_eq!(pt(&g, x), (3, 3));
}

#[test]
fn drove_of_elves_counts_green_permanents() {
    let mut g = game2();
    let x = put(&mut g, 0, "Drove of Elves");
    put(&mut g, 0, "Garruk Wildspeaker");
    put(&mut g, 0, "Savannah Lions");
    assert_eq!(pt(&g, x), (2, 2));
}

#[test]
fn kraven_reads_the_greatest_mana_value() {
    let mut g = game2();
    let x = put(&mut g, 0, "Kraven, Proud Predator");
    assert_eq!(pt(&g, x), (3, 4), "himself");
    put(&mut g, 0, "Darksteel Colossus");
    assert_eq!(pt(&g, x), (11, 4));
}

#[test]
fn soulless_one_counts_zombies_everywhere() {
    let mut g = game_n(4);
    let x = put(&mut g, 0, "Soulless One");
    put(&mut g, 2, "Gravecrawler");
    graveyard(&mut g, 3, "Gravecrawler");
    graveyard(&mut g, 0, "Gravecrawler");
    assert_eq!(pt(&g, x), (4, 4));
}

#[test]
fn rubblehulk_is_your_lands_and_bloodrushes() {
    let mut g = game2();
    let x = put(&mut g, 0, "Rubblehulk");
    assert_eq!(pt(&g, x), (25, 25));
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Rubblehulk");
    attack(&mut g, &[b], 1, first);
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(object_targets(&g), vec![b], "attackers only");
    run(&mut g, first);
    assert_eq!((pt(&g, b), zone(&g, c)), ((27, 27), Zone::Graveyard));
}

#[test]
fn luxknight_breacher_counts_creatures_and_artifacts() {
    let mut g = game2();
    for n in ["Sol Ring", "Ornithopter", "Grizzly Bears"] {
        put(&mut g, 0, n);
    }
    let x = play(&mut g, "Luxknight Breacher", first);
    assert_eq!(counters(&g, x), 3);
}

#[test]
fn sautekh_immortal_counts_the_dead() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Sautekh Immortal");
    for p in 0..2 {
        let b = put(&mut g, p, "Grizzly Bears");
        play(&mut g, "Murder", pick(at(b)));
    }
    cast_with(&mut g, x, first);
    assert_eq!(counters(&g, x), 2);
}

#[test]
fn marketback_walker_draws_per_counter() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Marketback Walker");
    cast_x(&mut g, x, 2, first);
    activate(&mut g, x, 0, first);
    assert_eq!(counters(&g, x), 3);
    let n = drawn(&mut g, |g| {
        play(g, "Murder", pick(at(x)));
    });
    assert_eq!(n, 3);
}

#[test]
fn aven_gagglemaster_counts_fliers_itself_too() {
    let mut g = game2();
    put(&mut g, 0, "Serra Angel");
    put(&mut g, 0, "Grizzly Bears");
    play(&mut g, "Aven Gagglemaster", first);
    assert_eq!(moved(&g)[0], 4);
}

#[test]
fn earthshaker_dreadmaw_draws_per_other_dinosaur() {
    let mut g = game2();
    put_n(&mut g, 0, "Colossal Dreadmaw", 2);
    put(&mut g, 1, "Colossal Dreadmaw");
    let n = drawn(&mut g, |g| {
        play(g, "Earthshaker Dreadmaw", first);
    });
    assert_eq!(n, 2);
}

#[test]
fn shaman_of_the_pack_drains_only_the_target() {
    let mut g = game_n(4);
    put_n(&mut g, 0, "Elvish Warrior", 2);
    put(&mut g, 2, "Elvish Warrior");
    play(&mut g, "Shaman of the Pack", pick(vec![SEAT2]));
    assert_eq!(moved(&g), vec![0, 0, -3, 0]);
}

#[test]
fn voice_of_many_counts_smaller_boards() {
    let mut g = game_n(4);
    put(&mut g, 0, "Grizzly Bears");
    put_n(&mut g, 1, "Grizzly Bears", 2); // as many as you
    put(&mut g, 2, "Grizzly Bears");
    let n = drawn(&mut g, |g| {
        play(g, "Voice of Many", first);
    });
    assert_eq!(n, 2, "seats 2 and 3");
}

#[test]
fn luminollusk_gains_per_color() {
    let mut g = game2();
    put(&mut g, 0, "Tower Gargoyle");
    play(&mut g, "Luminollusk", first);
    assert_eq!(moved(&g)[0], 4);
}

#[test]
fn lilianas_standard_bearer_counts_your_dead() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Liliana's Standard Bearer");
    for p in [0, 0, 1] {
        let b = put(&mut g, p, "Grizzly Bears");
        put_n(&mut g, 0, "Swamp", 3);
        play(&mut g, "Murder", pick(at(b)));
    }
    assert_eq!(drawn(&mut g, |g| cast_with(g, x, first)), 2);
}

#[test]
fn whiptongue_hydra_grows_per_flier() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Ornithopter"), put(&mut g, 1, "Serra Angel"));
    let c = put(&mut g, 1, "Grizzly Bears");
    let x = play(&mut g, "Whiptongue Hydra", first);
    assert_eq!([zone(&g, a), zone(&g, b)], [Zone::Graveyard; 2]);
    assert_eq!((zone(&g, c), counters(&g, x)), (Zone::Battlefield, 2));
}

#[test]
fn razor_hippogriff_gains_the_cards_mana_value() {
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    let c = graveyard(&mut g, 0, "Darksteel Colossus");
    play(&mut g, "Razor Hippogriff", first);
    assert_eq!((zone(&g, c), moved(&g)[0]), (Zone::Hand, 11));
}

#[test]
fn sister_hospitaller_returns_and_gains() {
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Colossal Dreadmaw");
    play(&mut g, "Sister Hospitaller", first);
    assert_eq!((zone(&g, c), moved(&g)[0]), (Zone::Battlefield, 6));
}

#[test]
fn explosive_prodigy_hits_for_your_colors() {
    let mut g = game2();
    put(&mut g, 0, "Tower Gargoyle");
    let y = put(&mut g, 1, "Yargle, Goliath of Otaria");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Explosive Prodigy");
    cast_with(&mut g, c, pick(vec![Target::Object(mine), Target::Object(y)]));
    assert_eq!((g.obj(y).damage, g.obj(mine).damage), (5, 0));
}

#[test]
fn prophet_of_the_scarab_takes_the_greater() {
    let mut g = game2();
    put(&mut g, 0, "Gravecrawler");
    let n = drawn(&mut g, |g| {
        play(g, "Prophet of the Scarab", first);
    });
    assert_eq!(n, 2, "it and the Gravecrawler");
    graveyard_n(&mut g, 0, "Gravecrawler", 4);
    let n = drawn(&mut g, |g| {
        play(g, "Prophet of the Scarab", first);
    });
    assert_eq!(n, 4);
}

#[test]
fn memnarch_draws_per_artifact() {
    let mut g = game2();
    let x = play(&mut g, "Memnarch, the Warden", first);
    let t = tokens(&g, 0, "Myr");
    assert_eq!((t.len(), pt(&g, t[0])), (2, (1, 1)));
    g.objects[x.0 as usize].since_turn = 0;
    assert_eq!(drawn(&mut g, |g| attack(g, &[x], 1, first)), 3);
}

#[test]
fn inspired_sphinx_draws_per_opponent() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Inspired Sphinx");
    assert_eq!(drawn(&mut g, |g| cast_with(g, c, first)), 3);
    activate(&mut g, c, 0, first);
    let t = tokens(&g, 0, "Thopter");
    assert!(t.len() == 1 && g.keywords(t[0]).has(Keywords::FLYING));
}

#[test]
fn rampaging_brontodon_grows_by_lands() {
    let mut g = game2();
    let x = put(&mut g, 0, "Rampaging Brontodon");
    attack(&mut g, &[x], 1, first);
    assert_eq!(pt(&g, x), (32, 32));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, x), (7, 7));
}

#[test]
fn eagle_of_the_great_shelf_counts_the_others() {
    let mut g = game2();
    let x = put(&mut g, 0, "Eagle of the Great Shelf");
    put_n(&mut g, 0, "Grizzly Bears", 2);
    put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[x], 1, first);
    assert_eq!(pt(&g, x), (4, 7));
}

#[test]
fn spider_mobile_attacks_and_blocks_with_spiders() {
    let mut g = game2();
    let x = put(&mut g, 0, "Spider-Mobile");
    let c = put(&mut g, 0, "Chameleon Colossus"); // every creature type
    advance(&mut g, |g| g.step == Step::BeginCombat);
    act(&mut g, Action::ActivateWith(x, 0, c));
    settle(&mut g);
    attack(&mut g, &[x], 1, first);
    assert_eq!(pt(&g, x), (4, 4));
    turn_of(&mut g, 4, 1);
    let b = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
    g.objects[c.0 as usize].tapped = false;
    g.objects[x.0 as usize].tapped = false;
    act(&mut g, Action::ActivateWith(x, 0, c));
    settle(&mut g);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        let a = match g.pending {
            Pending::DeclareAttackers(_) if !g.combat.as_ref().is_some_and(|k| k.attackers.contains(&b)) => {
                Action::Attack(b)
            }
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(pt(&g, x), (3, 3));
    act(
        &mut g,
        Action::Block {
            blocker: x,
            attacker: b,
        },
    );
    act(&mut g, Action::FinishBlocks);
    run(&mut g, first);
    assert_eq!(pt(&g, x), (4, 4));
}

#[test]
fn firebird_lends_her_power_to_other_attackers() {
    let mut g = game2();
    let x = put(&mut g, 0, "Firebird, Blazing Ranger");
    let b = put_n(&mut g, 0, "Grizzly Bears", 2);
    g.objects[x.0 as usize].counters = 2;
    attack(&mut g, &[x, b[0]], 1, first);
    assert_eq!([pt(&g, x), pt(&g, b[0]), pt(&g, b[1])], [(3, 5), (5, 2), (2, 2)]);
}

#[test]
fn wild_beastmaster_shares_her_power() {
    let mut g = game2();
    let x = put(&mut g, 0, "Wild Beastmaster");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[x.0 as usize].counters = 2;
    attack(&mut g, &[x], 1, first);
    assert_eq!([pt(&g, x), pt(&g, b)], [(3, 3), (5, 5)]);
}

#[test]
fn captain_america_shares_his_toughness_with_heroes() {
    let mut g = game2();
    let x = put(&mut g, 0, "Captain America, Wings of Freedom");
    let (h, b) = (
        put(&mut g, 0, "Chameleon Colossus"),
        put(&mut g, 0, "Grizzly Bears"),
    );
    g.objects[x.0 as usize].counters = 1;
    let k = g.keywords(x);
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::FIRST_STRIKE));
    assert!(g.def_of(x).ward.is_some());
    attack(&mut g, &[x], 1, first);
    assert_eq!([pt(&g, x), pt(&g, h), pt(&g, b)], [(4, 2), (6, 6), (2, 2)]);
}

#[test]
fn barret_wallace_hits_the_defending_player() {
    let mut g = multi(4);
    let x = put(&mut g, 0, "Barret Wallace");
    put(&mut g, 0, "Grizzly Bears");
    let e = put(&mut g, 0, "Empyrial Plate");
    activate(&mut g, e, 0, pick(at(x)));
    attack(&mut g, &[x], 2, first);
    assert_eq!(moved(&g), vec![0, 0, -1, 0]);
}

#[test]
fn ancestor_dragon_gains_per_attacker() {
    let mut g = game2();
    put(&mut g, 0, "Ancestor Dragon");
    let b = put_n(&mut g, 0, "Grizzly Bears", 3);
    attack(&mut g, &b[..2], 1, first);
    assert_eq!(moved(&g)[0], 2);
}

#[test]
fn diviner_spirit_draws_for_both() {
    let mut g = multi(4);
    let x = put(&mut g, 0, "Diviner Spirit");
    let before: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    attack(&mut g, &[x], 2, first);
    to_main2(&mut g);
    let n: Vec<usize> = (0..4).map(|p| before[p] - g.players[p].library.len()).collect();
    assert_eq!(n, vec![2, 0, 2, 0]);
}

#[test]
fn cradle_of_vitality_pays_for_counters() {
    let mut g = game2();
    put(&mut g, 0, "Cradle of Vitality");
    let b = put(&mut g, 0, "Grizzly Bears");
    put_n(&mut g, 0, "Plains", 6);
    play(
        &mut g,
        "Aven Gagglemaster",
        prefer(vec![Action::Target(Target::Object(b)), Action::Yes]),
    );
    assert_eq!((moved(&g)[0], counters(&g, b)), (2, 2));
    play(
        &mut g,
        "Luminollusk",
        prefer(vec![Action::Target(Target::Object(b)), Action::No]),
    );
    assert_eq!(counters(&g, b), 2);
}

#[test]
fn hope_estheim_mills_each_opponent() {
    let mut g = game_n(4);
    put(&mut g, 0, "Hope Estheim");
    put(&mut g, 0, "Serra Angel");
    play(&mut g, "Aven Gagglemaster", first);
    let before: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    end_step(&mut g);
    let n: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len() - before[p]).collect();
    assert_eq!(n, vec![0, 4, 4, 4]);
}

#[test]
fn priest_of_the_crossing_grows_your_team() {
    let mut g = game2();
    let x = put(&mut g, 0, "Priest of the Crossing");
    let b = put(&mut g, 0, "Grizzly Bears");
    for p in [0, 0, 1] {
        put_n(&mut g, 0, "Swamp", 3);
        let d = put(&mut g, p, "Savannah Lions");
        play(&mut g, "Murder", pick(at(d)));
    }
    end_step(&mut g);
    assert_eq!([counters(&g, x), counters(&g, b)], [2, 2]);
}

#[test]
fn corpse_augur_reads_the_target_players_graveyard() {
    let mut g = game_n(4);
    let x = put(&mut g, 0, "Corpse Augur");
    graveyard_n(&mut g, 2, "Grizzly Bears", 3);
    let n = drawn(&mut g, |g| {
        play(g, "Murder", pick(vec![Target::Object(x), SEAT2]));
    });
    assert_eq!((n, moved(&g)), (3, vec![-3, 0, 0, 0]));
}

#[test]
fn bloodtracker_remembers_its_counters() {
    let mut g = game2();
    let x = put(&mut g, 0, "Bloodtracker");
    activate(&mut g, x, 0, first);
    activate(&mut g, x, 0, first);
    assert_eq!((counters(&g, x), moved(&g)[0]), (2, -4));
    let n = drawn(&mut g, |g| {
        play(g, "Swords to Plowshares", pick(at(x)));
    });
    assert_eq!(n, 2);
}

#[test]
fn gempalm_polluter_drains_the_target_player() {
    let mut g = game_n(4);
    put_n(&mut g, 0, "Gravecrawler", 2);
    put(&mut g, 3, "Gravecrawler");
    let c = hand(&mut g, 0, "Gempalm Polluter");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, prefer(vec![Action::Target(SEAT2), Action::Yes]));
    assert_eq!(moved(&g), vec![0, 0, -3, 0]);
}

#[test]
fn shepherd_of_rot_hurts_everyone() {
    let mut g = game_n(4);
    let x = put(&mut g, 0, "Shepherd of Rot");
    put(&mut g, 2, "Gravecrawler");
    activate(&mut g, x, 0, first);
    assert_eq!(moved(&g), vec![-2; 4]);
}

#[test]
fn immaculate_magistrate_counts_elves() {
    let mut g = game2();
    let x = put(&mut g, 0, "Immaculate Magistrate");
    let b = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Elvish Warrior");
    put(&mut g, 1, "Elvish Warrior");
    activate(&mut g, x, 0, pick(at(b)));
    assert_eq!(counters(&g, b), 2);
}

#[test]
fn timberwatch_elf_counts_all_elves() {
    let mut g = game2();
    let x = put(&mut g, 0, "Timberwatch Elf");
    let b = put(&mut g, 0, "Grizzly Bears");
    put_n(&mut g, 1, "Elvish Warrior", 2);
    activate(&mut g, x, 0, pick(at(b)));
    assert_eq!(pt(&g, b), (5, 5));
}

#[test]
fn insight_engine_draws_more_each_time() {
    let mut g = game2();
    let x = put(&mut g, 0, "Insight Engine");
    for want in 1..=3 {
        g.objects[x.0 as usize].tapped = false;
        assert_eq!(drawn(&mut g, |g| activate(g, x, 0, first)), want);
    }
}

#[test]
fn gran_pulse_ochu_counts_permanent_cards() {
    let mut g = game2();
    let x = put(&mut g, 0, "Gran Pulse Ochu");
    for n in [
        "Plains",
        "Grizzly Bears",
        "Sol Ring",
        "Murder",
        "Divination",
        "Garruk Wildspeaker",
    ] {
        graveyard(&mut g, 0, n);
    }
    activate(&mut g, x, 0, first);
    assert_eq!(pt(&g, x), (5, 5));
}

#[test]
fn hoard_smelter_dragon_eats_an_artifact() {
    let mut g = game2();
    let x = put(&mut g, 0, "Hoard-Smelter Dragon");
    let c = put(&mut g, 1, "Insight Engine");
    activate(&mut g, x, 0, pick(at(c)));
    assert_eq!((zone(&g, c), pt(&g, x)), (Zone::Graveyard, (8, 5)));
}

#[test]
fn hellkite_igniter_counts_artifacts() {
    let mut g = game2();
    let x = put(&mut g, 0, "Hellkite Igniter");
    put_n(&mut g, 0, "Sol Ring", 2);
    activate(&mut g, x, 0, first);
    activate(&mut g, x, 0, first);
    assert_eq!(pt(&g, x), (9, 5));
}

#[test]
fn chameleon_colossus_doubles() {
    let mut g = game2();
    let x = put(&mut g, 0, "Chameleon Colossus");
    activate(&mut g, x, 0, first);
    assert_eq!(pt(&g, x), (8, 8));
    activate(&mut g, x, 0, first);
    assert_eq!(pt(&g, x), (16, 16));
    let b = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    assert_eq!(object_targets(&g), vec![b], "protection from black");
}

#[test]
fn mercurial_chemister_throws_the_discard() {
    let mut g = game2();
    let x = put(&mut g, 0, "Mercurial Chemister");
    assert_eq!(drawn(&mut g, |g| activate(g, x, 0, first)), 2);
    g.objects[x.0 as usize].tapped = false;
    let c = hand(&mut g, 0, "Colossal Dreadmaw");
    let y = put(&mut g, 1, "Yargle, Goliath of Otaria");
    act(&mut g, Action::ActivateWith(x, 1, c));
    run(&mut g, pick(at(y)));
    assert_eq!((zone(&g, c), g.obj(y).damage), (Zone::Graveyard, 6));
}

#[test]
fn empowered_autogenerator_grows() {
    let mut g = game2();
    let x = play(&mut g, "Empowered Autogenerator", first);
    assert!(g.obj(x).tapped);
    let n = g.players[0].pool.len();
    for _ in 0..2 {
        g.objects[x.0 as usize].tapped = false;
        activate(&mut g, x, 0, first);
    }
    assert_eq!((g.obj(x).kind_counters, g.players[0].pool.len() - n), (2, 3));
}

#[test]
fn borrowing_arrows_counts_the_targets_tapped_creatures() {
    let mut g = game_n(4);
    for (p, n) in [(1, 3), (2, 2)] {
        for x in put_n(&mut g, p, "Grizzly Bears", n) {
            g.objects[x.0 as usize].tapped = true;
        }
    }
    put(&mut g, 2, "Grizzly Bears");
    let n = drawn(&mut g, |g| {
        play(g, "Borrowing 100,000 Arrows", pick(vec![SEAT2]));
    });
    assert_eq!(n, 2);
}

#[test]
fn congregate_gives_the_target_player_life() {
    let mut g = game_n(4);
    for p in 0..4 {
        put(&mut g, p, "Grizzly Bears");
    }
    play(&mut g, "Congregate", pick(vec![SEAT2]));
    assert_eq!(moved(&g), vec![0, 0, 8, 0]);
}

#[test]
fn golden_ratio_counts_different_powers() {
    let mut g = game2();
    for n in ["Grizzly Bears", "Elvish Warrior", "Colossal Dreadmaw"] {
        put(&mut g, 0, n);
    }
    let n = drawn(&mut g, |g| {
        play(g, "Golden Ratio", first);
    });
    assert_eq!(n, 2);
}

#[test]
fn rush_of_knowledge_reads_the_greatest() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Colossal Dreadmaw");
    put(&mut g, 1, "Darksteel Colossus");
    let n = drawn(&mut g, |g| {
        play(g, "Rush of Knowledge", first);
    });
    assert_eq!(n, 6);
}

#[test]
fn traverse_eternity_reads_historic_only() {
    let mut g = game2();
    put(&mut g, 0, "Colossal Dreadmaw");
    put(&mut g, 0, "Insight Engine");
    put(&mut g, 0, "Yargle, Goliath of Otaria");
    let n = drawn(&mut g, |g| {
        play(g, "Traverse Eternity", first);
    });
    assert_eq!(n, 5);
}

#[test]
fn crash_the_party_counts_tapped_creatures() {
    let mut g = game2();
    for x in put_n(&mut g, 0, "Grizzly Bears", 3).into_iter().take(2) {
        g.objects[x.0 as usize].tapped = true;
    }
    play(&mut g, "Crash the Party", first);
    let t = tokens(&g, 0, "Rhino Warrior");
    assert_eq!((t.len(), pt(&g, t[0]), g.obj(t[0]).tapped), (2, (4, 4), true));
}

#[test]
fn deploy_to_the_front_counts_everyones_creatures() {
    let mut g = game_n(4);
    for p in 0..4 {
        put(&mut g, p, "Grizzly Bears");
    }
    play(&mut g, "Deploy to the Front", first);
    assert_eq!(tokens(&g, 0, "Soldier").len(), 4);
}

#[test]
fn villainous_wrath_counts_before_the_sweep() {
    let mut g = game_n(4);
    put(&mut g, 1, "Grizzly Bears");
    put_n(&mut g, 2, "Grizzly Bears", 3);
    play(&mut g, "Villainous Wrath", pick(vec![SEAT2]));
    assert_eq!(moved(&g), vec![0, 0, -3, 0]);
    assert!((0..4).all(|p| named(&g, p, "Grizzly Bears").is_empty()));
}

#[test]
fn kayas_wrath_pays_for_yours_only() {
    let mut g = game_n(4);
    put_n(&mut g, 0, "Grizzly Bears", 2);
    put(&mut g, 0, "Darksteel Colossus");
    put_n(&mut g, 2, "Grizzly Bears", 3);
    play(&mut g, "Kaya's Wrath", first);
    assert_eq!(moved(&g), vec![2, 0, 0, 0]);
}

#[test]
fn deadly_embrace_counts_the_dead() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Deadly Embrace");
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    put_n(&mut g, 0, "Swamp", 3);
    play(&mut g, "Murder", pick(at(a)));
    assert_eq!(drawn(&mut g, |g| cast_with(g, c, pick(at(b)))), 2);
}

#[test]
fn battle_of_wolf_359_spares_artifacts() {
    let mut g = game2();
    put_n(&mut g, 0, "Ornithopter", 2);
    let (y, m) = (
        put(&mut g, 1, "Yargle, Goliath of Otaria"),
        put(&mut g, 1, "Memnite"),
    );
    play(&mut g, "Battle of Wolf 359", first);
    assert_eq!([pt(&g, y), pt(&g, m)], [(1, 7), (1, 1)]);
}

#[test]
fn parting_thoughts_counts_counters() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 3;
    let n = drawn(&mut g, |g| {
        play(g, "Parting Thoughts", pick(at(b)));
    });
    assert_eq!((n, moved(&g)[0], zone(&g, b)), (3, -3, Zone::Graveyard));
}

#[test]
fn tendrils_of_corruption_counts_swamps() {
    let mut g = game2();
    let y = put(&mut g, 1, "Yargle, Goliath of Otaria");
    play(&mut g, "Tendrils of Corruption", pick(at(y)));
    assert_eq!((g.obj(y).damage, moved(&g)[0]), (5, 5));
}

#[test]
fn consuming_corruption_can_hit_a_planeswalker() {
    let mut g = game2();
    let w = put(&mut g, 1, "Garruk Wildspeaker");
    g.objects[w.0 as usize].loyalty = 7;
    play(&mut g, "Consuming Corruption", pick(at(w)));
    assert_eq!((g.obj(w).loyalty, moved(&g)[0]), (2, 5));
}

#[test]
fn road_rage_counts_vehicles() {
    let mut g = game2();
    put(&mut g, 0, "Smuggler's Copter");
    let y = put(&mut g, 1, "Yargle, Goliath of Otaria");
    play(&mut g, "Road Rage", pick(at(y)));
    assert_eq!(g.obj(y).damage, 3);
}

#[test]
fn slash_of_light_counts_creatures_and_equipment() {
    let mut g = game2();
    put_n(&mut g, 0, "Grizzly Bears", 2);
    put(&mut g, 0, "Bonesplitter");
    let y = put(&mut g, 1, "Yargle, Goliath of Otaria");
    play(&mut g, "Slash of Light", pick(at(y)));
    assert_eq!(g.obj(y).damage, 3);
}

#[test]
fn camaraderie_gains_draws_and_pumps() {
    let mut g = game2();
    let b = put_n(&mut g, 0, "Grizzly Bears", 3);
    let n = drawn(&mut g, |g| {
        play(g, "Camaraderie", first);
    });
    assert_eq!((n, moved(&g)[0], pt(&g, b[0])), (3, 3, (3, 3)));
}

#[test]
fn become_the_avalanche_counts_the_new_hand() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    put_n(&mut g, 0, "Colossal Dreadmaw", 2);
    let n = drawn(&mut g, |g| {
        play(g, "Become the Avalanche", first);
    });
    let h = hn(&g, 0) as i32;
    assert_eq!((n, pt(&g, b)), (2, (2 + h, 2 + h)));
}

#[test]
fn ruinous_intrusion_feeds_a_creature() {
    let mut g = game2();
    let e = put(&mut g, 1, "Insight Engine");
    let b = put(&mut g, 0, "Grizzly Bears");
    play(
        &mut g,
        "Ruinous Intrusion",
        pick(vec![Target::Object(e), Target::Object(b)]),
    );
    assert_eq!((zone(&g, e), counters(&g, b)), (Zone::Exile, 3));
}

#[test]
fn ancestral_anger_counts_its_copies_in_the_graveyard() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let n = drawn(&mut g, |g| {
        play(g, "Ancestral Anger", pick(at(b)));
    });
    assert_eq!((n, pt(&g, b)), (1, (3, 2)));
    play(&mut g, "Ancestral Anger", pick(at(b)));
    assert_eq!(pt(&g, b), (5, 2));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
}

#[test]
fn space_time_anomaly_mills_your_life_total() {
    let mut g = game_n(4);
    g.players[0].life = 17;
    let before: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    play(&mut g, "Space-Time Anomaly", pick(vec![SEAT2]));
    let n: Vec<usize> = (0..4).map(|p| before[p] - g.players[p].library.len()).collect();
    assert_eq!(n, vec![0, 0, 17, 0]);
}

// ---- Batch 6 ----

#[test]
fn glister_bairn_pumps_another_by_colors() {
    let mut g = game2();
    let x = put(&mut g, 0, "Glister Bairn");
    let b = put(&mut g, 0, "Tower Gargoyle");
    begin_combat(&mut g, pick(at(b)));
    // Green and blue, with the Gargoyle's white, blue and black.
    assert_eq!((pt(&g, b), pt(&g, x)), ((8, 8), (1, 4)));
}

#[test]
fn collision_course_counts_vehicles_once() {
    let mut g = game2();
    put_n(&mut g, 0, "Grizzly Bears", 2);
    put(&mut g, 0, "Smuggler's Copter");
    let y = put(&mut g, 1, "Yargle, Goliath of Otaria");
    let e = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Collision Course");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(at(y)));
    assert_eq!(g.obj(y).damage, 3);
    let c = hand(&mut g, 0, "Collision Course");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(at(e)));
    assert_eq!(zone(&g, e), Zone::Graveyard);
}

#[test]
fn savanti_romero_draws_by_counters() {
    let mut g = game2();
    let x = put(&mut g, 0, "Savanti Romero, Time's Exile");
    g.objects[x.0 as usize].counters = 1;
    let n = drawn(&mut g, |g| begin_combat(g, first));
    assert_eq!((n, moved(&g)[0], counters(&g, x)), (2, -2, 2));
}

#[test]
fn jirina_kudro_counts_commander_casts() {
    let mut g = game2();
    let c = (0..g.objects.len())
        .map(|i| g.objects[i].id)
        .find(|&c| g.is_commander(c) && g.obj(c).owner == 0)
        .expect("a commander");
    g.objects[c.0 as usize].command_zone_casts = 2;
    let x = play(&mut g, "Jirina Kudro", first);
    let t = tokens(&g, 0, "Human Soldier");
    assert_eq!((t.len(), pt(&g, t[0]), pt(&g, x)), (2, (3, 1), (3, 3)));
}

#[test]
fn cloud_of_darkness_shrinks_by_permanent_cards() {
    let mut g = game2();
    for n in ["Plains", "Sol Ring", "Murder", "Grizzly Bears"] {
        graveyard(&mut g, 0, n);
    }
    let y = put(&mut g, 1, "Yargle, Goliath of Otaria");
    play(&mut g, "Cloud of Darkness", first);
    assert_eq!(pt(&g, y), (0, 6));
}

#[test]
fn gul_dukat_doubles_each_opponents_loss() {
    let mut g = game_n(4);
    put(&mut g, 0, "Gul Dukat, Colonial Prefect");
    play(&mut g, "Lightning Bolt", pick(vec![SEAT2]));
    put(&mut g, 0, "Shepherd of Rot");
    put_n(&mut g, 0, "Mountain", 2);
    play(&mut g, "Lightning Bolt", pick(vec![Target::Player(3)]));
    play(&mut g, "Lightning Bolt", pick(vec![Target::Player(3)]));
    end_step(&mut g);
    assert_eq!(moved(&g), vec![9, 0, -6, -12]);
}

#[test]
fn borrowed_knowledge_matches_or_redraws() {
    let mut g = game_n(4);
    for _ in 0..3 {
        hand(&mut g, 2, "Murder");
    }
    let theirs = hn(&g, 2);
    let c = hand(&mut g, 0, "Borrowed Knowledge");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![SEAT2]));
    assert_eq!((hn(&g, 0), hn(&g, 2)), (theirs, theirs));
    let c = hand(&mut g, 0, "Borrowed Knowledge");
    act(&mut g, Action::CastModal(c, 1));
    let n = drawn(&mut g, settle);
    assert_eq!((n, hn(&g, 0)), (theirs, theirs));
}

#[test]
fn monoist_circuit_feeder_moves_the_same_number() {
    let mut g = game2();
    put(&mut g, 0, "Sol Ring");
    let (b, y) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 1, "Yargle, Goliath of Otaria"),
    );
    play(
        &mut g,
        "Monoist Circuit-Feeder",
        pick(vec![Target::Object(b), Target::Object(y)]),
    );
    assert_eq!([pt(&g, b), pt(&g, y)], [(4, 2), (3, 7)]);
}

#[test]
fn volcanic_vision_burns_every_opponents_creatures() {
    let mut g = game_n(4);
    let m = graveyard(&mut g, 0, "Divination");
    let (a, b) = (
        put(&mut g, 2, "Yargle, Goliath of Otaria"),
        put(&mut g, 3, "Grizzly Bears"),
    );
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = play(&mut g, "Volcanic Vision", pick(at(m)));
    assert_eq!((zone(&g, m), zone(&g, c)), (Zone::Hand, Zone::Exile));
    assert_eq!(
        (g.obj(a).damage, zone(&g, b), g.obj(mine).damage),
        (3, Zone::Graveyard, 0)
    );
}

#[test]
fn necromancers_covenant_raises_the_target_players_dead() {
    let mut g = game_n(4);
    graveyard_n(&mut g, 2, "Grizzly Bears", 2);
    graveyard(&mut g, 2, "Murder");
    graveyard(&mut g, 1, "Grizzly Bears");
    play(&mut g, "Necromancer's Covenant", pick(vec![SEAT2]));
    let t = tokens(&g, 0, "Zombie");
    assert_eq!(
        (
            t.len(),
            g.players[2].graveyard.len(),
            g.players[1].graveyard.len()
        ),
        (2, 1, 1)
    );
    assert!(g.keywords(t[0]).has(Keywords::LIFELINK));
}

#[test]
fn haunt_the_network_counts_the_new_thopters() {
    let mut g = game_n(4);
    put(&mut g, 0, "Sol Ring");
    play(&mut g, "Haunt the Network", pick(vec![SEAT2]));
    assert_eq!(
        (tokens(&g, 0, "Thopter").len(), moved(&g)),
        (2, vec![3, 0, -3, 0])
    );
}

#[test]
fn carrion_grub_reads_the_strongest_card() {
    let mut g = game2();
    graveyard(&mut g, 0, "Colossal Dreadmaw");
    graveyard(&mut g, 0, "Grizzly Bears");
    let n = g.players[0].library.len();
    let x = play(&mut g, "Carrion Grub", first);
    assert_eq!((pt(&g, x), n - g.players[0].library.len()), ((6, 5), 4));
}

#[test]
fn sally_pride_brings_mutants_and_counters() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let x = play(&mut g, "Sally Pride, Lioness Leader", first);
    let t = tokens(&g, 0, "Mutant");
    assert_eq!((t.len(), pt(&g, t[0])), (2, (2, 2)));
    assert_eq!(g.colors_of(t[0]), [false, false, false, true, false]);
    g.objects[x.0 as usize].since_turn = 0;
    attack(&mut g, &[x], 1, first);
    assert_eq!([counters(&g, x), counters(&g, b), counters(&g, t[1])], [1, 1, 1]);
}

#[test]
fn evangel_of_heliod_reads_devotion() {
    let mut g = game2();
    put(&mut g, 0, "Serra Angel");
    play(&mut g, "Evangel of Heliod", first);
    assert_eq!(tokens(&g, 0, "Soldier").len(), 4);
}

#[test]
fn boon_of_the_spirit_realm_counts_itself() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let x = play(&mut g, "Boon of the Spirit Realm", first);
    assert_eq!((g.obj(x).kind_counters, pt(&g, b)), (1, (3, 3)));
    play(&mut g, "Descent into Avernus", first);
    assert_eq!(pt(&g, b), (4, 4));
}

#[test]
fn faerie_bladecrafter_grows_and_drains() {
    let mut g = multi(4);
    let x = put(&mut g, 0, "Faerie Bladecrafter");
    attack(&mut g, &[x], 2, first);
    to_main2(&mut g);
    assert_eq!((counters(&g, x), moved(&g)), (1, vec![0, 0, -2, 0]));
    play(&mut g, "Murder", pick(at(x)));
    assert_eq!(moved(&g), vec![3, -3, -5, -3]);
}

#[test]
fn willowdusk_takes_the_greater_number() {
    let mut g = game2();
    let x = put(&mut g, 0, "Willowdusk, Essence Seer");
    let b = put(&mut g, 0, "Grizzly Bears");
    play(&mut g, "Lightning Bolt", pick(vec![Target::Player(0)]));
    play(&mut g, "Aven Gagglemaster", first);
    act(&mut g, Action::Activate(x, 0));
    assert!(!object_targets(&g).contains(&x), "another creature");
    run(&mut g, pick(at(b)));
    assert_eq!(counters(&g, b), 3, "3 lost, 2 gained");
}

#[test]
fn graveblade_marauder_drains_the_player_it_hit() {
    let mut g = multi(4);
    let x = put(&mut g, 0, "Graveblade Marauder");
    graveyard_n(&mut g, 0, "Grizzly Bears", 3);
    attack(&mut g, &[x], 2, first);
    to_main2(&mut g);
    assert_eq!(moved(&g), vec![0, 0, -4, 0]);
}

#[test]
fn ooze_patrol_counts_artifacts_and_creatures() {
    let mut g = game2();
    for n in ["Sol Ring", "Ornithopter", "Grizzly Bears", "Murder"] {
        graveyard(&mut g, 0, n);
    }
    let x = play(&mut g, "Ooze Patrol", first);
    assert_eq!((counters(&g, x), g.players[0].graveyard.len()), (3, 6));
}

#[test]
fn sickbay_heals_then_grows() {
    let mut g = game2();
    put(&mut g, 0, "Sickbay");
    let b = play(&mut g, "Grizzly Bears", first);
    play(&mut g, "Savannah Lions", first);
    assert_eq!(moved(&g)[0], 2);
    begin_combat(&mut g, pick(at(b)));
    assert_eq!(counters(&g, b), 3);
}

#[test]
fn bone_devourer_eats_and_pays_out() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Bone Devourer");
    put_n(&mut g, 0, "Swamp", 6);
    for p in 0..2 {
        let b = put(&mut g, p, "Grizzly Bears");
        play(&mut g, "Murder", pick(at(b)));
    }
    cast_with(&mut g, x, first);
    assert_eq!(counters(&g, x), 2);
    let n = drawn(&mut g, |g| {
        play(g, "Murder", pick(at(x)));
    });
    assert_eq!((n, moved(&g)[0]), (2, -2));
}

#[test]
fn pummeler_for_hire_reads_your_giants() {
    let mut g = game2();
    put(&mut g, 0, "Colossal Dreadmaw");
    let x = play(&mut g, "Pummeler for Hire", first);
    assert_eq!(moved(&g)[0], 4);
    assert!(g.def_of(x).ward.is_some());
}

#[test]
fn gloom_ripper_counts_elves_here_and_gone() {
    let mut g = game2();
    graveyard(&mut g, 0, "Elvish Warrior");
    let (b, y) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 1, "Yargle, Goliath of Otaria"),
    );
    play(
        &mut g,
        "Gloom Ripper",
        pick(vec![Target::Object(b), Target::Object(y)]),
    );
    assert_eq!([pt(&g, b), pt(&g, y)], [(4, 2), (3, 7)]);
    // The second target is optional.
    let c = hand(&mut g, 0, "Gloom Ripper");
    cast_with(&mut g, c, |g| {
        let l = g.legal_actions();
        let mine = Action::Target(Target::Object(b));
        match l.contains(&mine) {
            true => mine,
            false => *l
                .iter()
                .find(|a| !matches!(a, Action::Target(_)))
                .unwrap_or(&l[0]),
        }
    });
    assert_eq!([pt(&g, b), pt(&g, y)], [(7, 2), (3, 7)]);
}

#[test]
fn dark_salvation_arms_the_target_player() {
    let mut g = game_n(4);
    put(&mut g, 2, "Gravecrawler");
    let y = put(&mut g, 1, "Yargle, Goliath of Otaria");
    let c = hand(&mut g, 0, "Dark Salvation");
    cast_x(&mut g, c, 2, pick(vec![SEAT2, Target::Object(y)]));
    assert_eq!(
        (tokens(&g, 2, "Zombie").len(), tokens(&g, 0, "Zombie").len()),
        (2, 0)
    );
    assert_eq!(pt(&g, y), (0, 6));
}

#[test]
fn threefold_thunderhulk_makes_gnomes_by_power() {
    let mut g = game2();
    let x = play(&mut g, "Threefold Thunderhulk", first);
    let t = tokens(&g, 0, "Gnome");
    assert_eq!((pt(&g, x), t.len()), ((3, 3), 3));
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(x, 0, x)),
        "another artifact"
    );
    act(&mut g, Action::ActivateWith(x, 0, t[0]));
    settle(&mut g);
    assert_eq!(pt(&g, x), (4, 4));
    g.objects[x.0 as usize].since_turn = 0;
    attack(&mut g, &[x], 1, first);
    assert_eq!(tokens(&g, 0, "Gnome").len(), 6);
}

#[test]
fn rhys_counts_elves_and_regenerates() {
    let mut g = game2();
    let (x, e) = (
        put(&mut g, 0, "Rhys the Exiled"),
        put(&mut g, 0, "Elvish Warrior"),
    );
    act(&mut g, Action::ActivateWith(x, 0, e));
    settle(&mut g);
    let t = put(&mut g, 0, "Elvish Warrior");
    attack(&mut g, &[x, t], 1, first);
    assert_eq!((moved(&g)[0], zone(&g, e)), (2, Zone::Graveyard));
    play(&mut g, "Murder", pick(at(x)));
    assert_eq!(zone(&g, x), Zone::Battlefield, "regenerated");
}

#[test]
fn planet_killer_grows_by_that_players_lands() {
    let mut g = multi(4);
    let x = put(&mut g, 0, "Planet Killer");
    put_n(&mut g, 2, "Plains", 2);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    assert!(
        !g.legal_actions().contains(&Action::FinishAttacks),
        "it has to attack"
    );
    act(&mut g, Action::AttackPlayer(x, 2));
    act(&mut g, Action::FinishAttacks);
    to_main2(&mut g);
    assert_eq!((counters(&g, x), moved(&g)), (27, vec![0, 0, -9, 0]));
}

#[test]
fn the_traveler_counts_land_names() {
    let mut g = game2();
    let x = put(&mut g, 0, "The Traveler");
    assert_eq!(pt(&g, x), (5, 3));
    put(&mut g, 0, "Command Tower");
    put(&mut g, 0, "Island");
    assert_eq!(pt(&g, x), (6, 3));
}

#[test]
fn all_fates_scroll_draws_per_land_name() {
    let mut g = game2();
    let x = put(&mut g, 0, "All-Fates Scroll");
    put_n(&mut g, 0, "Sea Gate", 2);
    let last = g.def_of(x).activated.len() - 1;
    assert_eq!(drawn(&mut g, |g| activate(g, x, last, first)), 6);
    assert_eq!(zone(&g, x), Zone::Graveyard);
}

#[test]
fn pah_wraith_pumps_the_team_by_land_names() {
    let mut g = game2();
    let (x, b) = (put(&mut g, 0, "Pah-Wraith"), put(&mut g, 0, "Grizzly Bears"));
    attack(&mut g, &[x], 1, first);
    assert_eq!([pt(&g, x), pt(&g, b)], [(9, 4), (7, 2)]);
}

#[test]
fn christine_chapel_grows_as_she_heals() {
    let mut g = game2();
    let x = play(&mut g, "Christine Chapel, Combat Medic", first);
    assert_eq!((moved(&g)[0], counters(&g, x)), (5, 2));
}
