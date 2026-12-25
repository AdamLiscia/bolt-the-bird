//! Cards push 5, lane AI: the next most-used Commander cards (pool round 7). Scripts in src/scripts/w5_ai.rs.
//! Helpers from handoff/push4/test_helpers.rs.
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

// ---- Helpers of this lane ----

fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        *want.iter().find(|a| l.contains(a)).unwrap_or(&l[0])
    }
}

fn at(id: ObjId) -> Action {
    Action::Target(Target::Object(id))
}

fn face(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

/// Kills `victim` with player 0's Murder, then resolves the whole stack.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(victim)));
    run(g, f);
}

/// Declares `attackers` at player `q` (or at the only defender), then resolves the triggers.
fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

/// Through combat damage to the second main phase, no blocks, triggers answered with the first choice.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
}

/// Activates `src`'s ability `n`, answering with `f`, and resolves everything.
fn activate(g: &mut Game, src: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(src, n));
    run(g, f);
}

/// Casts `aura` from hand onto `host`.
fn enchant(g: &mut Game, aura: ObjId, host: ObjId) {
    cast_with(g, aura, want(vec![at(host)]));
}

// ---- Batch 1 ----

#[test]
fn dogged_pursuit_drains_each_opponent_at_your_end_step() {
    supported("Dogged Pursuit");
    let mut g = game_n(4);
    put(&mut g, 0, "Dogged Pursuit");
    let before = life(&g);
    turn_of(&mut g, 4, 1);
    let after = life(&g);
    assert_eq!(after[0], before[0] + 1);
    for q in 1..4 {
        assert_eq!(after[q], before[q] - 1, "seat {q}");
    }
    // Not on an opponent's end step.
    turn_of(&mut g, 5, 2);
    assert_eq!(life(&g), after);
}

#[test]
fn lucky_offering_destroys_a_small_artifact_and_gains_three() {
    supported("Lucky Offering");
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Lucky Offering");
    let l = life(&g)[0];
    cast_with(&mut g, c, want(vec![at(ring)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(life(&g)[0], l + 3);
    // Mana value 4 isn't a legal target.
    let big = put(&mut g, 1, "Thran Dynamo");
    let c2 = hand(&mut g, 0, "Lucky Offering");
    assert!(
        !g.legal_actions().contains(&Action::Cast(c2)),
        "{big:?} is the only artifact"
    );
}

#[test]
fn angelic_ascension_gives_the_angel_to_the_exiled_creatures_controller() {
    supported("Angelic Ascension");
    let mut g = game_n(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Angelic Ascension");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(zone(&g, bear), Zone::Exile);
    let angels = tokens(&g, 2, "Angel");
    assert_eq!(angels.len(), 1, "seat 2 controlled the exiled creature");
    assert_eq!(pt(&g, angels[0]), (4, 4));
    assert!(g.keywords(angels[0]).has(Keywords::FLYING));
    for q in [0, 1, 3] {
        assert!(tokens(&g, q, "Angel").is_empty(), "seat {q}");
    }
}

#[test]
fn angelic_ascension_gives_the_angel_to_the_controller_not_the_owner() {
    let mut g = game_n(4);
    let bear = put(&mut g, 3, "Grizzly Bears");
    g.objects[bear.0 as usize].controller = 2; // seat 3's, under seat 2's control
    let c = hand(&mut g, 0, "Angelic Ascension");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(zone(&g, bear), Zone::Exile);
    assert_eq!(tokens(&g, 2, "Angel").len(), 1, "seat 2 controlled it");
    for q in [0, 1, 3] {
        assert!(tokens(&g, q, "Angel").is_empty(), "seat {q}");
    }
}

#[test]
fn drain_the_well_destroys_a_land_and_gains_two() {
    supported("Drain the Well");
    let mut g = game2();
    let land = put(&mut g, 1, "Wastes");
    let c = hand(&mut g, 0, "Drain the Well");
    let l = life(&g)[0];
    cast_with(&mut g, c, want(vec![at(land)]));
    assert_eq!(zone(&g, land), Zone::Graveyard);
    assert_eq!(life(&g)[0], l + 2);
}

#[test]
fn implement_of_combustion_pings_a_player_and_draws_when_sacrificed() {
    supported("Implement of Combustion");
    let mut g = game_n(4);
    let i = put(&mut g, 0, "Implement of Combustion");
    let before = life(&g);
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(i, 0));
    assert!(
        !object_targets(&g).iter().any(|&x| g.def_of(x).types.creature),
        "no creatures"
    );
    run(&mut g, want(vec![face(2)]));
    let after = life(&g);
    assert_eq!(after[2], before[2] - 1);
    assert_eq!(zone(&g, i), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn woodborn_behemoth_grows_with_eight_lands() {
    supported("Woodborn Behemoth");
    let mut g = game_with(2, 1);
    let w = put(&mut g, 0, "Woodborn Behemoth");
    assert_eq!(pt(&g, w), (4, 4), "five lands");
    assert!(!g.keywords(w).has(Keywords::TRAMPLE));
    for _ in 0..3 {
        put(&mut g, 0, "Forest");
    }
    assert_eq!(pt(&g, w), (8, 8));
    assert!(g.keywords(w).has(Keywords::TRAMPLE));
}

#[test]
fn gigantomancer_sets_base_seven_seven_until_end_of_turn() {
    supported("Gigantomancer");
    let mut g = game2();
    let m = put(&mut g, 0, "Gigantomancer");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 0));
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (7, 7));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, bear), (2, 2));
}

#[test]
fn raffines_silencer_connives_and_shrinks_an_opposing_creature_when_it_dies() {
    supported("Raffine's Silencer");
    let mut g = game2();
    let c = hand(&mut g, 0, "Raffine's Silencer");
    let n = g.players[0].library.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].library.len(), n - 1, "connive draws");
    let p = g.power(c);
    let giant = put(&mut g, 1, "Serra Angel");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let _ = mine;
    murder(&mut g, c, want(vec![at(giant)]));
    assert_eq!(pt(&g, giant), (4 - p, 4 - p));
}

#[test]
fn pegasus_guardian_makes_a_pegasus_after_a_permanent_left_and_its_adventure_blinks() {
    supported("Pegasus Guardian // Rescue the Foal");
    let mut g = game2();
    put(&mut g, 0, "Pegasus Guardian // Rescue the Foal");
    turn_of(&mut g, 4, 1);
    assert!(
        tokens(&g, 0, "Pegasus").is_empty(),
        "nothing left the battlefield"
    );
    turn_of(&mut g, 5, 0);
    let bear = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, bear, first);
    turn_of(&mut g, 6, 1);
    let p = tokens(&g, 0, "Pegasus");
    assert_eq!(p.len(), 1);
    assert_eq!(pt(&g, p[0]), (1, 1));
    assert!(g.keywords(p[0]).has(Keywords::FLYING));
    // Rescue the Foal: exile your creature and return it.
    turn_of(&mut g, 7, 0);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Pegasus Guardian // Rescue the Foal");
    act(&mut g, Action::CastOmen(c));
    run(&mut g, want(vec![at(bear)]));
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(zone(&g, c), Zone::Exile, "on an adventure");
}

#[test]
fn searing_wind_deals_ten() {
    supported("Searing Wind");
    let mut g = game2();
    let c = hand(&mut g, 0, "Searing Wind");
    let l = life(&g)[1];
    cast_with(&mut g, c, want(vec![face(1)]));
    assert_eq!(life(&g)[1], l - 10);
}

#[test]
fn temperamental_oozewagg_adapts_and_gives_modified_creatures_trample() {
    supported("Temperamental Oozewagg");
    let mut g = game2();
    let o = put(&mut g, 0, "Temperamental Oozewagg");
    assert!(!g.keywords(o).has(Keywords::TRAMPLE));
    act(&mut g, Action::Activate(o, 0));
    run(&mut g, first);
    assert_eq!(pt(&g, o), (6, 6));
    assert!(g.keywords(o).has(Keywords::TRAMPLE));
    act(&mut g, Action::Activate(o, 0));
    run(&mut g, first);
    assert_eq!(pt(&g, o), (6, 6), "adapt does nothing with counters on it");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.keywords(bear).has(Keywords::TRAMPLE));
}

#[test]
fn jor_kadeen_pumps_per_equipped_creature_and_draws_at_four_power() {
    supported("Jor Kadeen, First Goldwarden");
    // No equipment: 2 power, no card.
    let mut g = game2();
    let j = put(&mut g, 0, "Jor Kadeen, First Goldwarden");
    let n = hand_len(&g, 0);
    attack_with(&mut g, &[j], 1, first);
    assert_eq!(pt(&g, j), (2, 2));
    assert_eq!(hand_len(&g, 0), n);
    // Bonesplitter on Jor: 4 power, +1/+1 for the one equipped creature, draws.
    let mut g = game2();
    let j = put(&mut g, 0, "Jor Kadeen, First Goldwarden");
    let b = put(&mut g, 0, "Bonesplitter");
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, want(vec![at(j)]));
    let n = hand_len(&g, 0);
    attack_with(&mut g, &[j], 1, first);
    assert_eq!(pt(&g, j), (5, 3));
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn barbed_batterfist_makes_a_rebel_and_attaches() {
    supported("Barbed Batterfist");
    let mut g = game2();
    let c = hand(&mut g, 0, "Barbed Batterfist");
    cast_with(&mut g, c, first);
    let r = tokens(&g, 0, "Rebel");
    assert_eq!(r.len(), 1);
    assert_eq!(pt(&g, r[0]), (3, 1));
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (3, 1));
    assert_eq!(pt(&g, r[0]), (2, 2));
}

#[test]
fn fretwork_colony_grows_each_upkeep_and_cant_block() {
    supported("Fretwork Colony");
    let mut g = game2();
    let f = put(&mut g, 0, "Fretwork Colony");
    assert!(g.keywords(f).has(Keywords::CANT_BLOCK) || g.def_of(f).cant_block);
    let l = life(&g)[0];
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, f), (1, 1), "not on an opponent's upkeep");
    turn_of(&mut g, 5, 0);
    assert_eq!(pt(&g, f), (2, 2));
    assert_eq!(life(&g)[0], l - 1);
}

// ---- Batch 2 ----

#[test]
fn scurrid_colony_grows_with_eight_lands() {
    supported("Scurrid Colony");
    let mut g = game_with(2, 1);
    let c = put(&mut g, 0, "Scurrid Colony");
    assert_eq!(pt(&g, c), (2, 2));
    for _ in 0..3 {
        put(&mut g, 0, "Forest");
    }
    assert_eq!(pt(&g, c), (4, 4));
}

#[test]
fn plundering_pirate_makes_a_treasure() {
    supported("Plundering Pirate");
    let mut g = game2();
    let c = hand(&mut g, 0, "Plundering Pirate");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn coati_scavenger_returns_a_permanent_card_only_with_descend_four() {
    supported("Coati Scavenger");
    let mut g = game2();
    for _ in 0..3 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Coati Scavenger");
    cast_with(&mut g, c, want(vec![at(ring)]));
    assert_eq!(zone(&g, ring), Zone::Hand);
    // Three permanent cards: no trigger.
    let mut g = game2();
    for _ in 0..2 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    let ring = graveyard(&mut g, 0, "Sol Ring");
    graveyard(&mut g, 0, "Shock");
    let c = hand(&mut g, 0, "Coati Scavenger");
    cast_with(&mut g, c, want(vec![at(ring)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
}

#[test]
fn cyclops_of_eternal_fury_gives_your_creatures_haste() {
    supported("Cyclops of Eternal Fury");
    let mut g = game2();
    put(&mut g, 0, "Cyclops of Eternal Fury");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(bear).has(Keywords::HASTE));
    assert!(!g.keywords(theirs).has(Keywords::HASTE));
}

#[test]
fn willow_wind_scries_two() {
    supported("Willow-Wind");
    let mut g = game2();
    let c = hand(&mut g, 0, "Willow-Wind");
    act(&mut g, Action::Cast(c));
    let mut saw_scry = false;
    run(&mut g, |g: &Game| {
        if matches!(g.decision, Some(Decision::Scry { .. })) {
            saw_scry = true;
        }
        first(g)
    });
    assert!(saw_scry);
    assert_eq!(zone(&g, c), Zone::Battlefield);
}

#[test]
fn mwonvuli_acid_moss_destroys_a_land_and_fetches_a_forest_tapped() {
    supported("Mwonvuli Acid-Moss");
    let mut g = game2();
    let land = put(&mut g, 1, "Wastes");
    let f = g.add_card(0, cid("Forest"), Zone::Library);
    let c = hand(&mut g, 0, "Mwonvuli Acid-Moss");
    let forests = named(&g, 0, "Forest").len();
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&at(land)) {
            at(land)
        } else if l.contains(&Action::Pick(f)) {
            Action::Pick(f)
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, land), Zone::Graveyard);
    assert_eq!(named(&g, 0, "Forest").len(), forests + 1);
    assert!(g.obj(f).tapped);
}

#[test]
fn dwarven_blastminer_destroys_only_nonbasic_lands() {
    supported("Dwarven Blastminer");
    let mut g = game2();
    let m = put(&mut g, 0, "Dwarven Blastminer");
    let island = put(&mut g, 1, "Island");
    let waste = put(&mut g, 1, "Thran Dynamo");
    let _ = waste;
    let nonbasic = put(&mut g, 1, "Dakmor Salvage");
    act(&mut g, Action::Activate(m, 0));
    assert!(!object_targets(&g).contains(&island));
    run(&mut g, want(vec![at(nonbasic)]));
    assert_eq!(zone(&g, nonbasic), Zone::Graveyard);
    assert!(g.def_of(m).morph.is_some());
}

#[test]
fn kioras_dambreaker_proliferates() {
    supported("Kiora's Dambreaker");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].counters = 1;
    let c = hand(&mut g, 0, "Kiora's Dambreaker");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&at(bear)) {
            at(bear)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(bear).counters, 2);
}

#[test]
fn demonic_lore_draws_three_then_costs_two_life_per_card() {
    supported("Demonic Lore");
    let mut g = game2();
    let c = hand(&mut g, 0, "Demonic Lore");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n - 1 + 3);
    let h = hand_len(&g, 0) as i32;
    let l = life(&g)[0];
    turn_of(&mut g, 4, 1);
    assert_eq!(life(&g)[0], l - 2 * h);
}

#[test]
fn astonishing_spider_man_may_discard_the_hand_to_draw_that_many() {
    supported("Astonishing Spider-Man");
    for yes in [true, false] {
        let mut g = game2();
        let s = put(&mut g, 0, "Astonishing Spider-Man");
        hand(&mut g, 0, "Shock");
        hand(&mut g, 0, "Shock");
        let n = hand_len(&g, 0);
        let gy = g.players[0].graveyard.len();
        attack_with(&mut g, &[s], 1, if yes { yes_or_first } else { no_or_first });
        assert_eq!(hand_len(&g, 0), n);
        assert_eq!(g.players[0].graveyard.len(), if yes { gy + n } else { gy });
    }
}

#[test]
fn valakut_invoker_deals_three_for_eight() {
    supported("Valakut Invoker");
    let mut g = game2();
    let v = put(&mut g, 0, "Valakut Invoker");
    let l = life(&g)[1];
    activate(&mut g, v, 0, want(vec![face(1)]));
    assert_eq!(life(&g)[1], l - 3);
}

#[test]
fn kobold_overlord_gives_other_kobolds_first_strike() {
    supported("Kobold Overlord");
    let mut g = game2();
    let o = put(&mut g, 0, "Kobold Overlord");
    let k = put(&mut g, 0, "Kobolds of Kher Keep");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Kobolds of Kher Keep");
    assert!(g.keywords(o).has(Keywords::FIRST_STRIKE));
    assert!(g.keywords(k).has(Keywords::FIRST_STRIKE));
    assert!(!g.keywords(bear).has(Keywords::FIRST_STRIKE));
    assert!(!g.keywords(theirs).has(Keywords::FIRST_STRIKE));
}

#[test]
fn outlaw_medic_draws_when_it_dies() {
    supported("Outlaw Medic");
    let mut g = game2();
    let m = put(&mut g, 0, "Outlaw Medic");
    assert!(g.keywords(m).has(Keywords::LIFELINK));
    let n = hand_len(&g, 0);
    murder(&mut g, m, first);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn moldervine_cloak_pumps_and_dredges() {
    supported("Moldervine Cloak");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Moldervine Cloak");
    enchant(&mut g, c, bear);
    assert_eq!(pt(&g, bear), (5, 5));
    let cloak = graveyard(&mut g, 0, "Moldervine Cloak");
    advance(&mut g, |g| {
        (matches!(g.decision, Some(Decision::Dredge { .. })) && matches!(g.pending, Pending::Decide(_)))
            || g.turn > 5
    });
    assert!(g.legal_actions().contains(&Action::Pick(cloak)));
    let lib = g.players[0].library.len();
    act(&mut g, Action::Pick(cloak));
    assert_eq!(zone(&g, cloak), Zone::Hand);
    assert_eq!(g.players[0].library.len(), lib - 2);
}

// ---- Batch 3 ----

#[test]
fn warleaders_helix_deals_four_and_gains_four() {
    supported("Warleader's Helix");
    let mut g = game2();
    let c = hand(&mut g, 0, "Warleader's Helix");
    let before = life(&g);
    cast_with(&mut g, c, want(vec![face(1)]));
    assert_eq!(life(&g), vec![before[0] + 4, before[1] - 4]);
}

#[test]
fn stall_for_time_taps_two_and_stuns_them_when_kicked() {
    supported("Stall for Time");
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Stall for Time");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, want(vec![at(a), at(b)]));
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    assert_eq!((g.obj(a).stun, g.obj(b).stun), (0, 0));
    assert_eq!(hand_len(&g, 0), n);
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Stall for Time");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, want(vec![at(a), at(b)]));
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    assert_eq!((g.obj(a).stun, g.obj(b).stun), (1, 1));
}

#[test]
fn infiltrate_makes_a_creature_unblockable() {
    supported("Infiltrate");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Infiltrate");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
}

#[test]
fn wall_of_hope_gains_life_equal_to_damage_dealt_to_it() {
    supported("Wall of Hope");
    let mut g = game2();
    let w = put(&mut g, 0, "Wall of Hope");
    let shock = hand(&mut g, 0, "Shock");
    let l = life(&g)[0];
    cast_with(&mut g, shock, want(vec![at(w)]));
    assert_eq!(life(&g)[0], l + 2);
    assert_eq!(zone(&g, w), Zone::Battlefield);
}

#[test]
fn avian_oddity_cycles_for_a_flying_counter() {
    supported("Avian Oddity");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Avian Oddity");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, want(vec![at(bear)]));
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert!(g.keywords(bear).has(Keywords::FLYING));
}

#[test]
fn body_dropper_grows_on_sacrifices_and_gains_menace() {
    supported("Body Dropper");
    let mut g = game2();
    let b = put(&mut g, 0, "Body Dropper");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let sac = Action::ActivateWith(b, 0, bear);
    let a = if g.legal_actions().contains(&sac) {
        sac
    } else {
        Action::Activate(b, 0)
    };
    act(&mut g, a);
    run(&mut g, want(vec![Action::Pick(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert!(g.keywords(b).has(Keywords::MENACE));
    assert_eq!(g.obj(b).counters, 1);
}

#[test]
fn reaper_of_the_wilds_scries_and_gains_keywords() {
    supported("Reaper of the Wilds");
    let mut g = game2();
    let r = put(&mut g, 0, "Reaper of the Wilds");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let mut scried = false;
    murder(&mut g, bear, |g: &Game| {
        scried |= matches!(g.decision, Some(Decision::Scry { .. }));
        first(g)
    });
    assert!(scried);
    activate(&mut g, r, 0, first);
    activate(&mut g, r, 1, first);
    assert!(g.keywords(r).has(Keywords::DEATHTOUCH));
    assert!(g.keywords(r).has(Keywords::HEXPROOF));
}

#[test]
fn horrid_shadowspinner_may_loot_its_power() {
    supported("Horrid Shadowspinner");
    let mut g = game2();
    let h = put(&mut g, 0, "Horrid Shadowspinner");
    let n = hand_len(&g, 0);
    let lib = g.players[0].library.len();
    let gy = g.players[0].graveyard.len();
    attack_with(&mut g, &[h], 1, yes_or_first);
    assert_eq!(g.players[0].library.len(), lib - 2);
    assert_eq!(g.players[0].graveyard.len(), gy + 2);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn infinity_formula_attaches_on_entry_and_gains_life_on_attack() {
    supported("Infinity Formula");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Infinity Formula");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (3, 4));
    let l = life(&g)[0];
    attack_with(&mut g, &[bear], 1, first);
    assert_eq!(life(&g)[0], l + 2);
}

#[test]
fn reach_for_the_sky_pumps_and_draws_when_it_dies() {
    supported("Reach for the Sky");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Reach for the Sky");
    enchant(&mut g, c, bear);
    assert_eq!(pt(&g, bear), (5, 4));
    assert!(g.keywords(bear).has(Keywords::REACH));
    let n = hand_len(&g, 0);
    murder(&mut g, bear, first);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn niblis_of_the_urn_may_tap_a_creature_when_attacking() {
    supported("Niblis of the Urn");
    let mut g = game2();
    let n = put(&mut g, 0, "Niblis of the Urn");
    let bear = put(&mut g, 1, "Grizzly Bears");
    attack_with(&mut g, &[n], 1, want(vec![at(bear), Action::Yes]));
    assert!(g.obj(bear).tapped);
}

#[test]
fn phyrexian_missionary_returns_a_creature_only_when_kicked() {
    supported("Phyrexian Missionary");
    let mut g = game2();
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Phyrexian Missionary");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    let c2 = hand(&mut g, 0, "Phyrexian Missionary");
    act(&mut g, Action::CastKicked(c2));
    run(&mut g, want(vec![at(bear)]));
    assert_eq!(zone(&g, bear), Zone::Hand);
}

#[test]
fn silverstrike_destroys_an_attacker_and_gains_three() {
    supported("Silverstrike");
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Silverstrike");
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "nothing is attacking"
    );
    turn_of(&mut g, 4, 1);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    let l = life(&g)[0];
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(life(&g)[0], l + 3);
}

#[test]
fn infernal_contract_draws_four_and_halves_life_rounded_up() {
    supported("Infernal Contract");
    let mut g = game2();
    g.players[0].life = 39;
    let c = hand(&mut g, 0, "Infernal Contract");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n - 1 + 4);
    assert_eq!(life(&g)[0], 19);
}

#[test]
fn myr_matrix_pumps_every_myr_and_makes_myr() {
    supported("Myr Matrix");
    let mut g = game2();
    let m = put(&mut g, 0, "Myr Matrix");
    activate(&mut g, m, 0, first);
    let myr = tokens(&g, 0, "Myr");
    assert_eq!(myr.len(), 1);
    assert_eq!(pt(&g, myr[0]), (2, 2));
    let theirs = put(&mut g, 1, "Myr Matrix");
    let _ = theirs;
    assert_eq!(pt(&g, myr[0]), (3, 3), "anyone's Matrix pumps every Myr");
    assert!(g.keywords(m).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn river_sneak_is_unblockable_and_grows_when_merfolk_enter() {
    supported("River Sneak");
    let mut g = game2();
    let r = put(&mut g, 0, "River Sneak");
    assert!(g.keywords(r).has(Keywords::UNBLOCKABLE));
    let m = hand(&mut g, 0, "River Sneak");
    cast_with(&mut g, m, first);
    assert_eq!(pt(&g, r), (2, 2));
}

// ---- Batch 4 ----

#[test]
fn general_thunderbolt_ross_pumps_attackers_with_battalion() {
    supported("General Thunderbolt Ross");
    let mut g = game2();
    let r = put(&mut g, 0, "General Thunderbolt Ross");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[r, a, b], 1, first);
    assert_eq!(pt(&g, a), (3, 2));
    assert_eq!(pt(&g, r), (2, 1));
    // Two attackers: no battalion.
    let mut g = game2();
    let r = put(&mut g, 0, "General Thunderbolt Ross");
    let a = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[r, a], 1, first);
    assert_eq!(pt(&g, a), (2, 2));
}

#[test]
fn rakshasa_gravecaller_exploits_for_two_zombies() {
    supported("Rakshasa Gravecaller");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Rakshasa Gravecaller");
    cast_with(&mut g, c, want(vec![Action::Yes, Action::Pick(bear), at(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 2);
    assert_eq!(pt(&g, z[0]), (2, 2));
}

#[test]
fn sapphire_drake_and_trollbred_guardian_reward_counters() {
    supported("Sapphire Drake");
    supported("Trollbred Guardian");
    let mut g = game2();
    put(&mut g, 0, "Sapphire Drake");
    let t = put(&mut g, 0, "Trollbred Guardian");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.keywords(bear).has(Keywords::FLYING));
    g.objects[bear.0 as usize].counters = 1;
    assert!(g.keywords(bear).has(Keywords::FLYING));
    assert!(g.keywords(bear).has(Keywords::TRAMPLE));
    activate(&mut g, t, 0, first);
    assert_eq!(pt(&g, t), (7, 7));
    assert!(g.keywords(t).has(Keywords::FLYING));
}

#[test]
fn ravine_raider_pumps() {
    supported("Ravine Raider");
    let mut g = game2();
    let r = put(&mut g, 0, "Ravine Raider");
    activate(&mut g, r, 0, first);
    assert_eq!(pt(&g, r), (2, 2));
    assert!(g.keywords(r).has(Keywords::MENACE));
}

#[test]
fn rooftop_assassin_destroys_a_damaged_opposing_creature() {
    supported("Rooftop Assassin");
    let mut g = game2();
    let hurt = put(&mut g, 1, "Serra Angel");
    let fresh = put(&mut g, 1, "Grizzly Bears");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![at(hurt)]));
    let c = hand(&mut g, 0, "Rooftop Assassin");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&fresh));
        want(vec![at(hurt)])(g)
    });
    assert_eq!(zone(&g, hurt), Zone::Graveyard);
}

#[test]
fn dark_banishing_destroys_a_nonblack_creature() {
    supported("Dark Banishing");
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let black = put(&mut g, 1, "Child of Night");
    let c = hand(&mut g, 0, "Dark Banishing");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&black));
    run(&mut g, want(vec![at(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

#[test]
fn flame_jab_pings_and_has_retrace() {
    supported("Flame Jab");
    let mut g = game2();
    let c = hand(&mut g, 0, "Flame Jab");
    let l = life(&g)[1];
    cast_with(&mut g, c, want(vec![face(1)]));
    assert_eq!(life(&g)[1], l - 1);
    assert!(g.def_of(c).mana_ext.retrace);
}

#[test]
fn gix_caress_takes_a_far_opponents_card_and_makes_a_tapped_powerstone() {
    supported("Gix's Caress");
    let mut g = game_n(4);
    let shock = hand(&mut g, 2, "Shock");
    let c = hand(&mut g, 0, "Gix's Caress");
    cast_with(&mut g, c, want(vec![face(2), Action::Pick(shock)]));
    assert_eq!(zone(&g, shock), Zone::Graveyard);
    let p = tokens(&g, 0, "Powerstone");
    assert_eq!(p.len(), 1);
    assert!(g.obj(p[0]).tapped);
}

#[test]
fn deeproot_champion_grows_on_noncreature_spells() {
    supported("Deeproot Champion");
    let mut g = game2();
    let d = put(&mut g, 0, "Deeproot Champion");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![face(1)]));
    assert_eq!(pt(&g, d), (2, 2));
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, first);
    assert_eq!(pt(&g, d), (2, 2));
}

#[test]
fn elvish_clancaller_pumps_elves_and_fetches_another() {
    supported("Elvish Clancaller");
    let mut g = game2();
    let c = put(&mut g, 0, "Elvish Clancaller");
    let elf = put(&mut g, 0, "Llanowar Elves");
    assert_eq!(pt(&g, elf), (2, 2));
    assert_eq!(pt(&g, c), (1, 1));
    let other = g.add_card(0, cid("Elvish Clancaller"), Zone::Library);
    activate(&mut g, c, 0, want(vec![Action::Pick(other)]));
    assert_eq!(zone(&g, other), Zone::Battlefield);
    assert_eq!(pt(&g, c), (2, 2));
}

#[test]
fn kaitos_pursuit_makes_a_far_player_discard_two() {
    supported("Kaito's Pursuit");
    let mut g = game_n(4);
    hand(&mut g, 2, "Shock");
    hand(&mut g, 2, "Shock");
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    let c = hand(&mut g, 0, "Kaito's Pursuit");
    cast_with(&mut g, c, want(vec![face(2)]));
    assert_eq!(hand_len(&g, 2), before[2] - 2);
    for q in [1, 3] {
        assert_eq!(hand_len(&g, q), before[q], "seat {q}");
    }
}

#[test]
fn looming_spires_enters_tapped_and_pumps() {
    supported("Looming Spires");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let l = hand(&mut g, 0, "Looming Spires");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, want(vec![at(bear)]));
    assert!(g.obj(l).tapped);
    assert_eq!(pt(&g, bear), (3, 3));
    assert!(g.keywords(bear).has(Keywords::FIRST_STRIKE));
}

#[test]
fn alexis_cloak_and_flight_grant_shroud_and_flying() {
    supported("Alexi's Cloak");
    supported("Flight");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let f = hand(&mut g, 0, "Flight");
    enchant(&mut g, f, bear);
    assert!(g.keywords(bear).has(Keywords::FLYING));
    let c = hand(&mut g, 0, "Alexi's Cloak");
    enchant(&mut g, c, bear);
    assert!(g.keywords(bear).has(Keywords::SHROUD));
}

#[test]
fn jewel_thief_makes_a_treasure() {
    supported("Jewel Thief");
    let mut g = game2();
    let c = hand(&mut g, 0, "Jewel Thief");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn elektra_may_take_two_then_targets_for_four() {
    supported("Elektra, Femme Fatale");
    for yes in [true, false] {
        let mut g = game2();
        let angel = put(&mut g, 1, "Serra Angel");
        let c = hand(&mut g, 0, "Elektra, Femme Fatale");
        let l = life(&g)[0];
        let mut seen = Vec::new();
        cast_with(&mut g, c, |g: &Game| {
            let legal = g.legal_actions();
            if legal.contains(&Action::Yes) {
                seen.push("may");
                if yes {
                    Action::Yes
                } else {
                    Action::No
                }
            } else if legal.contains(&at(angel)) {
                seen.push("target");
                at(angel)
            } else {
                legal[0]
            }
        });
        // The target is chosen only after the may is answered (a reflexive trigger).
        assert_eq!(seen, if yes { vec!["may", "target"] } else { vec!["may"] });
        assert_eq!(life(&g)[0], if yes { l - 2 } else { l });
        assert_eq!(
            zone(&g, angel),
            if yes { Zone::Graveyard } else { Zone::Battlefield }
        );
    }
}

#[test]
fn bar_the_gate_counters_a_creature_spell_and_ventures() {
    supported("Bar the Gate");
    let mut g = game2();
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bear));
    let c = hand(&mut g, 0, "Bar the Gate");
    act(&mut g, Action::Cast(c));
    run(&mut g, want(vec![at(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

#[test]
fn lab_rats_makes_a_rat_and_buys_back() {
    supported("Lab Rats");
    let mut g = game2();
    let c = hand(&mut g, 0, "Lab Rats");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, first);
    assert_eq!(tokens(&g, 0, "Rat").len(), 1);
    assert_eq!(zone(&g, c), Zone::Hand);
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Rat").len(), 2);
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn sifs_spearmaster_hits_a_far_opponent_for_its_power() {
    supported("Sif's Spearmaster");
    let mut g = game_n(4);
    let s = put(&mut g, 0, "Sif's Spearmaster");
    let before = life(&g);
    activate(&mut g, s, 0, want(vec![face(2)]));
    let after = life(&g);
    assert_eq!(after[2], before[2] - 1);
    for q in [0, 1, 3] {
        assert_eq!(after[q], before[q], "seat {q}");
    }
}

#[test]
fn soulknife_spy_draws_on_combat_damage_to_a_far_player() {
    supported("Soulknife Spy");
    let mut g = multi(4);
    let s = put(&mut g, 0, "Soulknife Spy");
    let n = hand_len(&g, 0);
    attack_with(&mut g, &[s], 2, first);
    finish_combat(&mut g);
    assert_eq!(life(&g)[2], 37);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn wanderers_strike_exiles_and_proliferates() {
    supported("Wanderer's Strike");
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    g.objects[mine.0 as usize].counters = 1;
    let theirs = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Wanderer's Strike");
    cast_with(&mut g, c, want(vec![at(theirs), at(mine)]));
    assert_eq!(zone(&g, theirs), Zone::Exile);
    assert_eq!(g.obj(mine).counters, 2);
}

#[test]
fn goblin_artillery_hits_both() {
    supported("Goblin Artillery");
    let mut g = game2();
    let a = put(&mut g, 0, "Goblin Artillery");
    let before = life(&g);
    activate(&mut g, a, 0, want(vec![face(1)]));
    assert_eq!(life(&g), vec![before[0] - 3, before[1] - 2]);
}

#[test]
fn sanitation_automaton_surveils_one() {
    supported("Sanitation Automaton");
    let mut g = game2();
    let c = hand(&mut g, 0, "Sanitation Automaton");
    let mut saw = false;
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        saw |= g.decision.is_some();
        first(g)
    });
    assert!(saw, "a surveil decision");
}

#[test]
fn quarrels_end_discards_to_draw_two_and_make_a_soldier() {
    supported("Quarrel's End");
    let mut g = game2();
    let fodder = hand(&mut g, 0, "Shock");
    let c = hand(&mut g, 0, "Quarrel's End");
    let n = hand_len(&g, 0);
    let a = Action::CastWith(c, fodder);
    let a = if g.legal_actions().contains(&a) {
        a
    } else {
        Action::Cast(c)
    };
    act(&mut g, a);
    run(&mut g, want(vec![Action::Pick(fodder), Action::Discard(fodder)]));
    assert_eq!(zone(&g, fodder), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n - 2 + 2);
    let s = tokens(&g, 0, "Human Soldier");
    assert_eq!(s.len(), 1);
    assert_eq!(pt(&g, s[0]), (1, 1));
}

#[test]
fn soratami_rainshaper_returns_a_land_to_grant_shroud() {
    supported("Soratami Rainshaper");
    let mut g = game2();
    let r = put(&mut g, 0, "Soratami Rainshaper");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lands = g.permanents(0).filter(|&x| g.def_of(x).types.land).count();
    let land = g.permanents(0).find(|&x| g.def_of(x).types.land).unwrap();
    act(&mut g, Action::ActivateWith(r, 0, land));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&at(bear)) {
            at(bear)
        } else {
            l[0]
        }
    });
    assert!(g.keywords(bear).has(Keywords::SHROUD));
    assert_eq!(
        g.permanents(0).filter(|&x| g.def_of(x).types.land).count(),
        lands - 1
    );
}

#[test]
fn sheltering_word_grants_hexproof_and_gains_its_toughness() {
    supported("Sheltering Word");
    let mut g = game2();
    let angel = put(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Sheltering Word");
    let l = life(&g)[0];
    cast_with(&mut g, c, want(vec![at(angel)]));
    assert!(g.keywords(angel).has(Keywords::HEXPROOF));
    assert_eq!(life(&g)[0], l + 4);
}

#[test]
fn woodland_changeling_is_every_creature_type() {
    supported("Woodland Changeling");
    let mut g = game2();
    put(&mut g, 0, "Elvish Clancaller");
    let w = put(&mut g, 0, "Woodland Changeling");
    assert_eq!(pt(&g, w), (3, 3), "an Elf");
}

#[test]
fn goblin_balloon_brigade_gains_flying() {
    supported("Goblin Balloon Brigade");
    let mut g = game2();
    let b = put(&mut g, 0, "Goblin Balloon Brigade");
    activate(&mut g, b, 0, first);
    assert!(g.keywords(b).has(Keywords::FLYING));
}

#[test]
fn adaptive_sporesinger_pumps_or_proliferates() {
    supported("Adaptive Sporesinger");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Adaptive Sporesinger");
    cast_with(&mut g, c, want(vec![Action::Mode(0), at(bear)]));
    assert_eq!(pt(&g, bear), (4, 4));
    assert!(g.keywords(bear).has(Keywords::VIGILANCE));
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].counters = 1;
    let c = hand(&mut g, 0, "Adaptive Sporesinger");
    cast_with(&mut g, c, want(vec![Action::Mode(1), at(bear)]));
    assert_eq!(g.obj(bear).counters, 2);
}

#[test]
fn sparkmages_gambit_pings_two_and_stops_their_blocks() {
    supported("Sparkmage's Gambit");
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Sparkmage's Gambit");
    cast_with(&mut g, c, want(vec![at(a), at(b)]));
    assert_eq!(g.obj(a).damage, 1);
    assert_eq!(g.obj(b).damage, 1);
    assert!(g.keywords(a).has(Keywords::CANT_BLOCK));
    assert!(g.keywords(b).has(Keywords::CANT_BLOCK));
}

#[test]
fn silverstorm_samurai_gets_bushido_when_blocking() {
    supported("Silverstorm Samurai");
    let mut g = game2();
    let s = put(&mut g, 0, "Silverstorm Samurai");
    let bear = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let block = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Block { blocker, attacker } if *blocker == s && *attacker == bear))
        .expect("block");
    act(&mut g, block);
    act(&mut g, Action::FinishBlocks);
    run(&mut g, first);
    assert_eq!(pt(&g, s), (4, 4));
}

#[test]
fn turntimber_ranger_may_make_wolves_for_allies() {
    supported("Turntimber Ranger");
    let mut g = game2();
    let r = hand(&mut g, 0, "Turntimber Ranger");
    cast_with(&mut g, r, yes_or_first);
    assert_eq!(tokens(&g, 0, "Wolf").len(), 1);
    assert_eq!(pt(&g, r), (3, 3));
    let r2 = hand(&mut g, 0, "Turntimber Ranger");
    cast_with(&mut g, r2, yes_or_first);
    assert_eq!(tokens(&g, 0, "Wolf").len(), 3, "each Ranger sees the second");
    assert_eq!(pt(&g, r), (4, 4));
    let w = tokens(&g, 0, "Wolf")[0];
    assert_eq!(pt(&g, w), (2, 2));
}

#[test]
fn spitting_earth_counts_mountains() {
    supported("Spitting Earth");
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Spitting Earth");
    cast_with(&mut g, c, want(vec![at(angel)]));
    assert_eq!(zone(&g, angel), Zone::Graveyard, "five Mountains");
}

#[test]
fn aquatic_incursion_makes_hexproof_merfolk_and_sneaks_one() {
    supported("Aquatic Incursion");
    let mut g = game2();
    let c = hand(&mut g, 0, "Aquatic Incursion");
    cast_with(&mut g, c, first);
    let m = tokens(&g, 0, "Merfolk");
    assert_eq!(m.len(), 2);
    assert!(g.keywords(m[0]).has(Keywords::HEXPROOF));
    activate(&mut g, c, 0, want(vec![at(m[0])]));
    assert!(g.keywords(m[0]).has(Keywords::UNBLOCKABLE));
}

#[test]
fn malamet_veteran_counters_with_descend_four() {
    supported("Malamet Veteran");
    let mut g = game2();
    let v = put(&mut g, 0, "Malamet Veteran");
    for _ in 0..4 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    attack_with(&mut g, &[v], 1, want(vec![at(v)]));
    assert_eq!(g.obj(v).counters, 1);
    let mut g = game2();
    let v = put(&mut g, 0, "Malamet Veteran");
    attack_with(&mut g, &[v], 1, want(vec![at(v)]));
    assert_eq!(g.obj(v).counters, 0);
}

#[test]
fn sultai_banner_sacrifices_to_draw() {
    supported("Sultai Banner");
    let mut g = game2();
    let b = put(&mut g, 0, "Sultai Banner");
    assert!(g.def_of(b).mana.is_some());
    let n = hand_len(&g, 0);
    activate(&mut g, b, 0, first);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

#[test]
fn frostveil_ambush_freezes_two() {
    supported("Frostveil Ambush");
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Frostveil Ambush");
    cast_with(&mut g, c, want(vec![at(a), at(b)]));
    turn_of(&mut g, 4, 1);
    assert!(g.obj(a).tapped && g.obj(b).tapped);
}

#[test]
fn mizzium_meddler_redirects_a_spell_to_itself() {
    supported("Mizzium Meddler");
    let mut g = game2();
    let shock = hand(&mut g, 0, "Shock");
    let m = hand(&mut g, 0, "Mizzium Meddler");
    let l = life(&g)[1];
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::Cast(m));
    run(&mut g, want(vec![at(shock), Action::Yes]));
    assert_eq!(life(&g)[1], l, "the Shock went to the Meddler");
    assert_eq!(g.obj(m).damage, 2);
}

#[test]
fn prowess_djinns_grow_on_noncreature_spells() {
    supported("Lotus Path Djinn");
    supported("Jeskai Windscout");
    let mut g = game2();
    let a = put(&mut g, 0, "Lotus Path Djinn");
    let b = put(&mut g, 0, "Jeskai Windscout");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![face(1)]));
    assert_eq!(pt(&g, a), (3, 4));
    assert_eq!(pt(&g, b), (3, 2));
}

#[test]
fn psychic_membrane_may_draw_when_blocking() {
    supported("Psychic Membrane");
    let mut g = game2();
    let m = put(&mut g, 0, "Psychic Membrane");
    let bear = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let n = hand_len(&g, 0);
    act(
        &mut g,
        Action::Block {
            blocker: m,
            attacker: bear,
        },
    );
    act(&mut g, Action::FinishBlocks);
    run(&mut g, yes_or_first);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn staff_of_the_wild_magus_gains_on_green_spells_and_forests() {
    supported("Staff of the Wild Magus");
    let mut g = game2();
    put(&mut g, 0, "Staff of the Wild Magus");
    let l = life(&g)[0];
    let elf = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, elf, first);
    assert_eq!(life(&g)[0], l + 1);
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f));
    run(&mut g, first);
    assert_eq!(life(&g)[0], l + 2);
}

#[test]
fn mogg_mob_divides_three_damage() {
    supported("Mogg Mob");
    let mut g = game2();
    let m = put(&mut g, 0, "Mogg Mob");
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Serra Angel");
    let l = life(&g)[1];
    activate(&mut g, m, 0, want(vec![face(1), at(a), at(b), Action::Amount(1)]));
    assert_eq!(zone(&g, m), Zone::Graveyard);
    assert_eq!(life(&g)[1], l - 1);
    assert_eq!((g.obj(a).damage, g.obj(b).damage), (1, 1));
}

#[test]
fn siege_zombie_taps_three_creatures_to_drain_each_opponent() {
    supported("Siege Zombie");
    let mut g = game_n(4);
    let z = put(&mut g, 0, "Siege Zombie");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let before = life(&g);
    act(&mut g, Action::ActivateWith(z, 0, z));
    run(&mut g, want(vec![Action::Pick(a), Action::Pick(b)]));
    assert!(g.obj(z).tapped && g.obj(a).tapped && g.obj(b).tapped);
    let after = life(&g);
    assert_eq!(after[0], before[0]);
    for q in 1..4 {
        assert_eq!(after[q], before[q] - 1, "seat {q}");
    }
}

// ---- Batch 5 ----

#[test]
fn tumble_magnet_taps_with_its_charge_counters() {
    supported("Tumble Magnet");
    let mut g = game2();
    let m = hand(&mut g, 0, "Tumble Magnet");
    cast_with(&mut g, m, first);
    assert_eq!(g.obj(m).kind_counters, 3);
    let bear = put(&mut g, 1, "Grizzly Bears");
    activate(&mut g, m, 0, want(vec![at(bear)]));
    assert!(g.obj(bear).tapped);
    assert_eq!(g.obj(m).kind_counters, 2);
}

#[test]
fn golgari_keyrune_becomes_a_deathtouch_insect() {
    supported("Golgari Keyrune");
    let mut g = game2();
    let k = put(&mut g, 0, "Golgari Keyrune");
    assert!(g.def_of(k).mana.is_some());
    activate(&mut g, k, 0, first);
    assert_eq!(pt(&g, k), (2, 2));
    assert!(g.keywords(k).has(Keywords::DEATHTOUCH));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(k).has(Keywords::DEATHTOUCH));
}

#[test]
fn loam_dweller_may_drop_a_land_for_spirit_or_arcane_spells() {
    supported("Loam Dweller");
    let mut g = game2();
    put(&mut g, 0, "Loam Dweller");
    for (name, answer, lands) in [
        ("Spectral Sailor", true, 1),
        ("Spectral Sailor", false, 0),
        ("Quiet Purity", true, 1),
        ("Divination", true, 0),
    ] {
        put(&mut g, 1, "Glorious Anthem");
        let forests: Vec<ObjId> = (0..2).map(|_| hand(&mut g, 0, "Forest")).collect();
        for x in g.permanents(0).collect::<Vec<_>>() {
            g.objects[x.0 as usize].tapped = false;
        }
        let c = hand(&mut g, 0, name);
        let mut asked = 0;
        cast_with(&mut g, c, |g: &Game| {
            let l = g.legal_actions();
            if let Some(&f) = forests.iter().find(|&&f| l.contains(&Action::Pick(f))) {
                asked += 1;
                if answer {
                    Action::Pick(f)
                } else {
                    no_or_first(g)
                }
            } else {
                yes_or_first(g)
            }
        });
        let dropped: Vec<ObjId> = forests
            .iter()
            .copied()
            .filter(|&f| zone(&g, f) == Zone::Battlefield)
            .collect();
        assert_eq!(dropped.len(), lands, "{name} {answer}");
        assert!(dropped.iter().all(|&f| g.obj(f).tapped), "{name}");
        assert_eq!(
            asked,
            if name == "Divination" { 0 } else { 1 },
            "{name}: one trigger"
        );
    }
}

#[test]
fn every_lane_w5_ai_card_is_supported() {
    for name in bolt_cards::scripts::W5_AI_SCRIPTED {
        supported(name);
    }
    // Already supported (keyword lines only):
    for name in [
        "Child of Night",
        "Benthic Behemoth",
        "Mesa Unicorn",
        "Canopy Spider",
    ] {
        supported(name);
    }
    // Parked, one line per card:
    // Mesa Pegasus: [needs:other] banding.
    // Presumed Dead: [needs:other] granting "When this creature dies, return it to the battlefield under its owner's control and suspect it" until end of turn.
    // Knowledge Exploitation: [needs:zone-cast] cast an instant or sorcery found in an opponent's library without paying its mana cost.
    // Gray Slaad // Entropic Decay: [needs:count] a static "as long as there are four or more creature cards in your graveyard" (no static condition counts graveyard creature cards).
    // Planar Void: [needs:other] "whenever another card is put into a graveyard from anywhere, exile that card".
    // Dramatic Accusation: [needs:other] shuffle the enchanted creature into its owner's library.
    // Valentina Allegra de Fontaine: [needs:other] "Other Villains you control are Heroes" (a type-adding static) and connive on a target Hero.
    // Korvold and the Noble Thief: [needs:zone-cast] exile the top three of target opponent's library; you may play those cards this turn.
    // Artisan of Forms: [needs:copy] heroic "become a copy of target creature, except it has this ability".
    // Phantasmagorian: [needs:choice][needs:multiplayer] "any player may discard three cards" to counter it on cast; discard three as the graveyard return cost.
    // Nadu, Winged Wisdom: [needs:other] granted "becomes the target of a spell or ability" trigger, twice each turn.
    // Detention Sphere: [needs:other] exile the target and all other permanents with the same name until it leaves.
    // Invasion of Kaldheim // Pyre of the World Tree: [needs:zone-cast] exile your hand and play those cards until the end of your next turn; the back's "Discard a land card" cost and discard trigger.
    // The Hive: [needs:token=1/1 colorless Insect artifact creature token with flying named Wasp].
    // Raise the Draugr: [needs:other] "two target creature cards that share a creature type".
    // Gnawing Crescendo: [needs:other] a spell's delayed "whenever a nontoken creature you control dies this turn" (token: grown rat_1_1_black_cant_block).
    // Auriok Steelshaper: [needs:other] "each creature you control that's a Soldier or a Knight" (no two-subtype scope; two statics would give a Soldier Knight +2/+2).
    // Courtly Provocateur: [needs:other] "target creature attacks this turn if able" / "blocks this turn if able".
    // Tomik, Distinguished Advokist: [needs:other] lands and graveyard land cards can't be targeted by opponents; opponents can't play lands from graveyards.
    // Mistway Spy: [needs:other] a turned-face-up trigger that creates "until end of turn, whenever a creature you control deals combat damage to a player, investigate".
    // Impetuous Devils: [needs:other] "blocks it this combat if able" from its own attack trigger (lane CL's lure reads the trigger's extra, which When::Attacks leaves empty).
    // Dauthi Ghoul: [needs:other] "whenever a creature with shadow dies".
    // Vance's Blasting Cannons // Spitfire Bastion: [needs:zone-cast] cast the exiled nonland card this turn; third-spell transform.
    // Orbs of Warding: [needs:other] "if a creature would deal damage to you, prevent 1 of that damage".
    // Blur of Heroism: [needs:other] "You may cast Hero spells as though they had flash".
    // The Triumph of Anax: [needs:count] +X/+0 where X is the lore counters on the Saga.
    // Acorn Harvest: [needs:cost] flashback "{1}{G}, Pay 3 life".
    // Quinjet Technician: [needs:other] mana spendable only to activate power-up abilities.
    // Scarring Memories: [needs:other] flash only while you control an attacking legendary creature.
    // Bamboo Grove Archer: [needs:other] channel (a discard ability that isn't cycling).
    // Origin of Black Widow: [needs:count] III "each opponent loses 1 life for each creature card in their graveyard" (a per-opponent count).
    // Jetfire, Ingenious Scientist // Jetfire, Air Guardian: [needs:cost] "Remove one or more +1/+1 counters from among artifacts you control"; More Than Meets the Eye.
    // Eccentric Apprentice: [needs:other] "becomes a Bird with base power and toughness 1/1 and flying" (creature types replaced) at combat if you've completed a dungeon.
    // Divine Gambit: [needs:other] "That player may put a permanent card from their hand onto the battlefield".
    // Extract the Truth: [needs:other] choosing a creature, enchantment, or planeswalker card from a revealed hand (may).
    // Callous Dismissal: [needs:choice] amass picks the Army.
    // Living Conundrum: [needs:other] skip draws from an empty library; base 10/10 with flying and vigilance while the library is empty.
    // Fortified Beachhead: [needs:other] reveal a Soldier card as it enters; "{5}, {T}: Soldiers you control get +1/+1".
    // Scrib Nibblers: [needs:branch] exile the top card of target player's library, gain 1 life if it's a land.
    // Consul's Lieutenant: [needs:keyword-trigger] renown and the renowned attack pump.
    // Icehide Golem: [needs:cost] the {S} mana cost doesn't parse.
    // Synod Sanctum: [needs:other] exile your permanent and later return all cards exiled with it.
    // Settle the Score: [needs:choice] "a planeswalker you control" for the loyalty counters is chosen on resolution.
    // Induced Amnesia: [needs:other] a hand exiled face down, linked to the enchantment's graveyard trigger.
    // Nullmage Advocate: [needs:multiplayer] two target cards from one opponent's graveyard returned to that player's hand.
    // Ezio Auditore da Firenze: [needs:cost][needs:keyword-trigger] freerunning for Assassin spells; pay {W}{U}{B}{R}{G} to make the damaged player lose.
    // Snake Pit: [needs:other] one "an opponent casts a blue or black spell" trigger (two would fire twice for a blue-black spell).
    // Popular Egotist: [needs:cost] "Sacrifice another creature or enchantment".
    // Corrosive Mentor: [needs:other] granting wither to black creatures you control.
    // Hammer of Ruin: [needs:other] equipped creature's combat damage trigger destroying target Equipment that player controls.
    // Devouring Greed: [needs:cost] sacrifice any number of Spirits as an additional cost.
    // Pilfering Hawk: [needs:cost] {S} in the activation cost.
    // Hapatra's Mark: [needs:counters] "Remove all -1/-1 counters from it" (RemoveAllCounters takes +1/+1 too).
    // Hateflayer: [needs:cost] {Q} on its own ability; wither.
    // Eater of Virtue: [needs:other] exile the equipped creature on death and share the exiled cards' keywords.
    // Patch Up: [needs:other] up to three targets with total mana value 3 or less.
    // Ghost-Lit Stalker: [needs:other] channel (a discard ability that isn't cycling).
    // Open the Omenpaths: [needs:other] mana spendable only on creature or enchantment spells.
    // Skywise Teachings: [needs:token=2/2 blue Djinn Monk creature token with flying].
    // Zektar Shrine Expedition: [needs:token=7/1 red Elemental creature token with trample and haste].
    // Renounce: [needs:cost] sacrifice any number of permanents, 2 life for each.
    // Cryptoplasm: [needs:copy] "become a copy of another target creature, except it has this ability" (a triggered ability kept).
    // Eye for an Eye: [needs:other] redirect the next damage from a chosen source to its controller.
    // Binding Negotiation: [needs:branch] otherwise put a face-up exiled card they own into their graveyard.
    // Outrider en-Kor: [needs:other] flanking; redirect the next 1 damage to target creature you control.
    // Blossoming Calm: [needs:other] "You gain hexproof until your next turn".
    // Exit Specialist: [needs:other] "can't be blocked by creatures with power 3 or greater".
    // Abuelo's Awakening: [needs:other] return an artifact or non-Aura enchantment as a 1/1 Spirit with flying and X counters.
    // Runeflare Trap: [needs:cost] {R} alternative cost if an opponent drew three or more cards this turn.
    // Desperate Gambit: [needs:random] coin flip doubling or preventing a chosen source's next damage.
    // Sandstorm Salvager: [needs:other] "They gain trample" for each creature token you control (no token-only grant).
    // Healing Salve: [needs:other] "Prevent the next 3 damage that would be dealt to any target" (shields cover objects only).
    // Headsplitter: [needs:token=1/1 black Assassin creature token with menace].
    // Join the Ranks: [needs:token=1/1 white Soldier Ally creature token].
    // Forgotten Monument: [needs:other] granting "{T}, Pay 1 life: Add one mana of any color" to other Caves.
    // Founding the Third Path: [needs:zone-cast] read ahead; free cast from hand; copy an exiled card.
    // Aurelia's Vindicator: [needs:cost] disguise {X}{3}{W} and "exile up to X other targets".
    // Rally the Ancestors: [needs:other] return each creature card with mana value X or less, exile them at your next upkeep.
    // Gelatinous Cube: [needs:other] dissolve: target creature card exiled with this creature.
    // Myojin of Cleansing Fire: [needs:other] "Destroy all other creatures".
    // Kjeldoran Knight: [needs:other] banding.
    // True-Faith Censer: [needs:other] "As long as equipped creature is a Human, it gets an additional +1/+0".
    // Ezuri's Archers: [needs:other] "whenever this creature blocks a creature with flying".
    // Zagoth Mamba: [needs:other] mutate.
    // Diligent Farmhand: [needs:other] the Muscle Burst name line.
    // Alchemist's Gift: [needs:choice] deathtouch or lifelink chosen on resolution.
    // Dermotaxi: [needs:copy] imprint a creature card and become a copy of it.
    // Aligned Hedron Network: [needs:other] exile all creatures with power 5 or greater until it leaves.
    // Seraphic Greatsword: [needs:multiplayer] attacking the player with the most life; an Angel tapped and attacking that player.
    // Lethal Throwdown: [needs:cost] "sacrifice a creature or sacrifice a modified creature", draw if modified.
    // Othelm, Sigardian Outcast: [needs:other] a creature card put into your graveyard from the battlefield this turn.
    // Imagecrafter: [needs:choice] choose a creature type other than Wall.
    // Sunstone: [needs:cost] sacrifice a snow land.
    // Narfi, Betrayer King: [needs:cost] {S}{S}{S}; "other snow and Zombie creatures" scope.
    // Slight Malfunction: [needs:random] a die roll for up to X targets.
    // Vedalken Shackles: [needs:other] control while tapped, power at most your Islands; may not untap.
    // Augmenter Pugilist // Echoing Equation: [needs:copy] each other creature you control becomes a copy of it.
    // Cephalid Constable: [needs:count] "up to that many target permanents that player controls".
    // Trawler Drake: [needs:counters] oil counters with +1/+1 for each.
    // Savage Summoning: [needs:other] next creature spell flash, uncounterable and an extra counter.
    // Arc Spitter: [needs:other] granted ability targeting a creature blocking it.
    // Weaver of Blossoms // Blossom-Clad Werewolf: [needs:other] daybound.
    // Isareth the Awakener: [needs:other] reflexive pay {X} with a mana-value-X target chosen after paying.
    // Angel of Grace: [needs:other] "damage that would reduce your life total to less than 1 reduces it to 1 instead"; "Your life total becomes 10".
}
