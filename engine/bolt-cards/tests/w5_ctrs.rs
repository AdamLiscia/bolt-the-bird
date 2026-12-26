//! Cards push 5, round 2, lane ctrs: the cards core lane ctrs' pieces unlock (src/scripts/w5_ctrs.rs).
//! Helpers copied from tests/w5_post1.rs. The pieces themselves, on made-up cards, are in
//! tests/w5_core_ctrs.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Effect, Filter, Game, Keywords, ObjId, Pending, Step,
    Target, Zone,
};
use common::act;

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
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn o(g: &Game, x: ObjId) -> &bolt_core::game::Object {
    &g.objects[x.0 as usize]
}

fn om(g: &mut Game, x: ObjId) -> &mut bolt_core::game::Object {
    &mut g.objects[x.0 as usize]
}

fn zone(g: &Game, x: ObjId) -> Zone {
    o(g, x).zone
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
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

/// Answers targets with the first offered of `want` (else yes, else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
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

fn settle(g: &mut Game) {
    run(g, yes_or_first);
}

/// Passes until `done` (no attacks or blocks; yes, else the first legal answer, to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(g),
        };
        act(g, a);
    }
}

/// Passes until `done`, answering anything but priority, attacks and blocks with `f`.
fn advance_with(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Passes to the declare-attackers step of this turn.
fn to_attacks(g: &mut Game) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat damage, answering with `f`.
fn attack_seat_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    to_attacks(g);
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if legal(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    attack_seat_with(g, attackers, q, yes_or_first);
}

/// Casts `card` from hand, answering with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Player 0 casts `spell` at `t` and resolves it.
fn cast_at(g: &mut Game, spell: &str, t: Target) {
    let b = hand(g, 0, spell);
    cast_with(g, b, pick(vec![t]));
}

/// Player 0 destroys creature `x` with Murder.
fn murder(g: &mut Game, x: ObjId) {
    cast_at(g, "Murder", Target::Object(x));
}

/// Player 0 puts a +1/+1 counter on `x` by casting Rayblade Trooper (its enters trigger).
fn counter_by_trooper(g: &mut Game, x: ObjId) -> ObjId {
    let t = hand(g, 0, "Rayblade Trooper");
    cast_with(g, t, pick(vec![Target::Object(x)]));
    g.permanents(0)
        .find(|&y| g.def_of(y).name == "Rayblade Trooper")
        .expect("trooper")
}

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

// ---- monstrosity N ----

#[test]
fn stoneshock_giant_monstrosity_three_and_opponents_non_fliers_cant_block() {
    supported("Stoneshock Giant");
    let mut g = game_with(4, 4);
    let giant = put(&mut g, 0, "Stoneshock Giant");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let flier = put(&mut g, 2, "Ornithopter");
    let mine = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(giant, 0));
    settle(&mut g);
    assert_eq!(o(&g, giant).counters, 3);
    assert_eq!(g.power(giant), 8);
    assert!(g.keywords(theirs).has(Keywords::CANT_BLOCK));
    assert!(!g.keywords(flier).has(Keywords::CANT_BLOCK));
    assert!(
        !g.keywords(mine).has(Keywords::CANT_BLOCK),
        "only your opponents' creatures"
    );
    // Already monstrous: a second activation does nothing.
    act(&mut g, Action::Activate(giant, 0));
    settle(&mut g);
    assert_eq!(o(&g, giant).counters, 3);
}

// ---- costs and sunburst ----

#[test]
fn etched_oracle_sunburst_and_remove_four_to_draw_three() {
    supported("Etched Oracle");
    let mut g = game_with(4, 0);
    for land in ["Plains", "Island", "Swamp", "Mountain", "Mountain"] {
        put(&mut g, 0, land);
    }
    let oracle = hand(&mut g, 0, "Etched Oracle");
    cast_with(&mut g, oracle, yes_or_first);
    // {4} paid with at most four colors: one +1/+1 counter for each color spent.
    let n = o(&g, oracle).counters;
    assert!((3..=4).contains(&n), "{n}");
    om(&mut g, oracle).counters = 4;
    put(&mut g, 0, "Plains");
    let before = library(&g, 2);
    act(&mut g, Action::Activate(oracle, 0));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(library(&g, 2), before - 3);
    assert_eq!(o(&g, oracle).counters, 0);
}

#[test]
fn pentad_prism_counts_colors_and_pays_any_color() {
    supported("Pentad Prism");
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Plains");
    put(&mut g, 0, "Island");
    let prism = hand(&mut g, 0, "Pentad Prism");
    cast_with(&mut g, prism, yes_or_first);
    assert_eq!(o(&g, prism).kind_counters, 2);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    assert!(
        legal(&g, Action::Cast(bears)),
        "two charge counters pay {{1}}{{G}}"
    );
    cast_with(&mut g, bears, yes_or_first);
    assert_eq!(o(&g, prism).kind_counters, 0);
}

#[test]
fn beckett_mariner_third_promotion_counter_burns_each_opponent() {
    supported("Beckett Mariner, Impetuous Ensign");
    let mut g = game_with(4, 1);
    let b = put(&mut g, 0, "Beckett Mariner, Impetuous Ensign");
    om(&mut g, b).kind_counters = 1;
    attack_seat(&mut g, &[b], 2);
    assert_eq!(
        o(&g, b).kind_counters,
        2,
        "a second promotion counter, nothing else"
    );
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    let mut g = game_with(4, 1);
    let b = put(&mut g, 0, "Beckett Mariner, Impetuous Ensign");
    om(&mut g, b).kind_counters = 2;
    attack_seat(&mut g, &[b], 2);
    assert_eq!(o(&g, b).kind_counters, 0, "the three are removed");
    assert_eq!(life(&g), vec![40, 38, 36, 38]);
}

#[test]
fn dual_sun_technique_draws_only_with_a_plus_counter() {
    supported("Dual-Sun Technique");
    let mut g = game_with(2, 8);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lib = library(&g, 0);
    cast_at(&mut g, "Dual-Sun Technique", Target::Object(bear));
    assert!(g.keywords(bear).has(Keywords::DOUBLE_STRIKE));
    assert_eq!(library(&g, 0), lib);
    om(&mut g, bear).counters = 1;
    cast_at(&mut g, "Dual-Sun Technique", Target::Object(bear));
    assert_eq!(library(&g, 0), lib - 1);
}

#[test]
fn rayblade_trooper_makes_a_soldier_when_a_nontoken_with_a_counter_dies() {
    supported("Rayblade Trooper");
    let mut g = game_with(2, 4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    counter_by_trooper(&mut g, bear);
    assert_eq!(o(&g, bear).counters, 1);
    murder(&mut g, other);
    assert!(tokens(&g, 0, "Human Soldier").is_empty(), "no counter on it");
    murder(&mut g, bear);
    let soldiers = tokens(&g, 0, "Human Soldier");
    assert_eq!(soldiers.len(), 1);
    assert_eq!((g.power(soldiers[0]), g.toughness(soldiers[0])), (1, 1));
    assert_eq!(g.def_of(soldiers[0]).colors, [true, false, false, false, false]);
}

#[test]
fn reluctant_dounguard_sheds_a_minus_counter_when_another_creature_enters() {
    supported("Reluctant Dounguard");
    let mut g = game_with(2, 2);
    let d = hand(&mut g, 0, "Reluctant Dounguard");
    cast_with(&mut g, d, yes_or_first);
    assert_eq!(g.power(d), 2);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, yes_or_first);
    assert_eq!(g.power(d), 3);
}

#[test]
fn summon_knights_of_round_chapter_five_pumps_and_gives_indestructible_counters() {
    supported("Summon: Knights of Round");
    let mut g = game_with(2, 0);
    let s = put(&mut g, 0, "Summon: Knights of Round");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    om(&mut g, s).lore = 4;
    turn_of(&mut g, 5, 0);
    settle(&mut g);
    assert_eq!(g.power(bear), 4);
    assert!(o(&g, bear).keyword_counters.has(Keywords::INDESTRUCTIBLE));
    assert!(
        !o(&g, s).keyword_counters.has(Keywords::INDESTRUCTIBLE),
        "other creatures"
    );
    assert_eq!(g.power(theirs), 2);
    // Chapters I-IV: three 2/2 white Knights.
    let mut g = game_with(2, 0);
    let s = put(&mut g, 0, "Summon: Knights of Round");
    om(&mut g, s).lore = 1;
    turn_of(&mut g, 5, 0);
    settle(&mut g);
    let knights = tokens(&g, 0, "Knight");
    assert_eq!(knights.len(), 3);
    assert_eq!(g.power(knights[0]), 2);
}

// ---- "put its counters on" ----

#[test]
fn graft_surgeon_puts_every_kind_of_its_counters_on_your_creature() {
    supported("Graft Surgeon");
    let mut g = game_with(2, 2);
    let gs = hand(&mut g, 0, "Graft Surgeon");
    cast_with(&mut g, gs, yes_or_first);
    assert_eq!(o(&g, gs).counters, 1);
    om(&mut g, gs).stun = 2;
    om(&mut g, gs).keyword_counters = Keywords::FLYING;
    let bear = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, gs);
    // "up to one": the bear is chosen.
    assert_eq!(o(&g, bear).counters, 1);
    assert_eq!(o(&g, bear).stun, 2);
    assert!(o(&g, bear).keyword_counters.has(Keywords::FLYING));
}

#[test]
fn dockworker_drone_puts_its_counters_on_a_creature_you_control() {
    supported("Dockworker Drone");
    let mut g = game_with(2, 2);
    let dd = hand(&mut g, 0, "Dockworker Drone");
    cast_with(&mut g, dd, yes_or_first);
    om(&mut g, dd).counters = 3;
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, dd);
    assert_eq!(o(&g, bear).counters, 3);
    assert_eq!(o(&g, theirs).counters, 0);
}

#[test]
fn scolding_administrator_gives_its_counters_only_if_it_had_some() {
    supported("Scolding Administrator");
    let mut g = game_with(4, 8);
    let s = put(&mut g, 0, "Scolding Administrator");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    // Repartee: an instant that targets a creature.
    cast_at(&mut g, "Giant Growth", Target::Object(theirs));
    assert_eq!(o(&g, s).counters, 1);
    om(&mut g, s).keyword_counters = Keywords::MENACE;
    murder(&mut g, s);
    // Murder is an instant that targets a creature too: a second counter, then both move to seat 2's.
    // ("up to one target creature": any creature.)
    assert_eq!(o(&g, theirs).counters, 2);
    assert!(o(&g, theirs).keyword_counters.has(Keywords::MENACE));
    // No counters: no trigger.
    let mut g = game_with(2, 8);
    let s = put(&mut g, 0, "Scolding Administrator");
    murder(&mut g, s);
    assert!(g.items.is_empty() && g.triggered.is_empty());
}

#[test]
fn hei_bai_puts_its_counters_on_your_creature_as_it_leaves() {
    supported("Hei Bai, Spirit of Balance");
    let mut g = game_with(2, 2);
    let hb = put(&mut g, 0, "Hei Bai, Spirit of Balance");
    let bear = put(&mut g, 0, "Grizzly Bears");
    om(&mut g, hb).counters = 2;
    cast_at(&mut g, "Unsummon", Target::Object(hb));
    assert_eq!(zone(&g, hb), Zone::Hand);
    assert_eq!(o(&g, bear).counters, 2);
    // Attacking: may sacrifice another creature or artifact for two counters.
    let mut g = game_with(2, 2);
    let hb = put(&mut g, 0, "Hei Bai, Spirit of Balance");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack_seat_with(&mut g, &[hb], 1, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or_else(|| yes_or_first(g))
    });
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(o(&g, hb).counters, 2);
}

#[test]
fn felisa_makes_tapped_inklings_for_each_counter_a_nontoken_had() {
    supported("Felisa, Fang of Silverquill");
    let mut g = game_with(2, 4);
    put(&mut g, 0, "Felisa, Fang of Silverquill");
    let bear = put(&mut g, 0, "Grizzly Bears");
    om(&mut g, bear).counters = 1;
    om(&mut g, bear).stun = 1;
    murder(&mut g, bear);
    let ink = tokens(&g, 0, "Inkling");
    assert_eq!(ink.len(), 2);
    assert!(ink.iter().all(|&i| o(&g, i).tapped));
    assert!(g.keywords(ink[0]).has(Keywords::FLYING));
    let plain = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, plain);
    assert_eq!(tokens(&g, 0, "Inkling").len(), 2, "no counters: no trigger");
}

// ---- small counter effects ----

#[test]
fn teyo_gives_hexproof_and_a_counter_by_type() {
    supported("Teyo, Lightshield Expert");
    let mut g = game_with(2, 2);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Teyo, Lightshield Expert");
    cast_with(&mut g, t, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::HEXPROOF));
    assert_eq!(o(&g, bear).counters, 1);
    let mut g = game_with(2, 2);
    let walker = put(&mut g, 0, "Ajani Goldmane");
    om(&mut g, walker).loyalty = 4;
    let l = o(&g, walker).loyalty;
    let t = hand(&mut g, 0, "Teyo, Lightshield Expert");
    cast_with(&mut g, t, pick(vec![Target::Object(walker)]));
    assert_eq!(o(&g, walker).loyalty, l + 1);
    assert_eq!(o(&g, walker).counters, 0);
}

#[test]
fn the_doctor_counters_each_of_your_creatures_with_a_counter() {
    supported("The Doctor, EMH");
    let mut g = game_with(2, 3);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = put(&mut g, 0, "Grizzly Bears");
    om(&mut g, a).stun = 1;
    let theirs = put(&mut g, 1, "Grizzly Bears");
    om(&mut g, theirs).counters = 1;
    let d = hand(&mut g, 0, "The Doctor, EMH");
    cast_with(&mut g, d, pick(vec![Target::Object(b)]));
    assert_eq!(o(&g, a).counters, 1, "a stun counter counts");
    assert_eq!(o(&g, b).counters, 2);
    assert_eq!(o(&g, c).counters, 0);
    assert_eq!(o(&g, theirs).counters, 1, "only creatures you control");
}

#[test]
fn powerful_broker_adds_one_of_each_kind_to_a_permanent_or_player() {
    supported("Powerful Broker");
    let mut g = game_with(4, 0);
    let pb = put(&mut g, 0, "Powerful Broker");
    let bear = put(&mut g, 2, "Grizzly Bears");
    om(&mut g, bear).counters = 1;
    om(&mut g, bear).stun = 1;
    act(&mut g, Action::Activate(pb, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!((o(&g, bear).counters, o(&g, bear).stun), (2, 2));
    let mut g = game_with(4, 0);
    let pb = put(&mut g, 0, "Powerful Broker");
    g.players[2].poison = 1;
    g.players[2].energy = 2;
    act(&mut g, Action::Activate(pb, 0));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!((g.players[2].poison, g.players[2].energy), (2, 3));
    assert_eq!(g.players[1].poison, 0);
}

#[test]
fn skyship_plunderer_proliferates_one_target_on_a_hit() {
    supported("Skyship Plunderer");
    let mut g = game_with(4, 0);
    let s = put(&mut g, 0, "Skyship Plunderer");
    g.players[2].poison = 3;
    attack_seat_with(&mut g, &[s], 2, pick(vec![Target::Player(2)]));
    assert_eq!(g.players[2].poison, 4);
    assert_eq!(g.players[2].life, 38);
}

#[test]
fn procrastinate_taps_and_puts_twice_x_stun_counters() {
    supported("Procrastinate");
    let mut g = game_with(2, 2);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let p = hand(&mut g, 0, "Procrastinate");
    act(&mut g, Action::CastX(p, 3));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(o(&g, bear).tapped);
    assert_eq!(o(&g, bear).stun, 6);
}

// ---- own kinds of counters ----

#[test]
fn crescendo_of_war_counts_up_each_upkeep_and_pumps_attackers_and_your_blockers() {
    supported("Crescendo of War");
    let mut g = game_with(2, 0);
    let c = put(&mut g, 0, "Crescendo of War");
    om(&mut g, c).kind_counters = 2;
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert_eq!(g.power(bear), 2, "not attacking");
    to_attacks(&mut g);
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    assert_eq!(g.power(bear), 4);
    assert_eq!(g.power(theirs), 2);
    // Seat 1's upkeep adds one; seat 1 attacks: their attacker +3; your blocker +3.
    turn_of(&mut g, 4, 1);
    assert_eq!(o(&g, c).kind_counters, 3);
}

#[test]
fn crescendo_of_war_pumps_only_your_blockers() {
    let mut g = game_with(2, 0);
    let c = put(&mut g, 1, "Crescendo of War");
    om(&mut g, c).kind_counters = 2;
    let bear = put(&mut g, 0, "Grizzly Bears");
    let blocker = put(&mut g, 1, "Grizzly Bears");
    to_attacks(&mut g);
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(
        &mut g,
        Action::Block {
            blocker,
            attacker: bear,
        },
    );
    act(&mut g, Action::FinishBlocks);
    assert_eq!(g.power(blocker), 4, "a blocking creature its controller controls");
    assert_eq!(g.power(bear), 4, "an attacking creature (anyone's)");
}

#[test]
fn charging_cinderhorn_burns_the_player_whose_turn_had_no_attacks() {
    supported("Charging Cinderhorn");
    let mut g = game_with(4, 0);
    let c = put(&mut g, 0, "Charging Cinderhorn");
    turn_of(&mut g, 4, 1);
    assert_eq!(o(&g, c).kind_counters, 1, "seat 0's end step: no attacks");
    assert_eq!(life(&g), vec![39, 40, 40, 40]);
    turn_of(&mut g, 5, 2);
    assert_eq!(o(&g, c).kind_counters, 2);
    assert_eq!(life(&g), vec![39, 38, 40, 40], "seat 1's end step: 2 to seat 1");
}

#[test]
fn charging_cinderhorn_does_nothing_after_an_attack() {
    let mut g = game_with(2, 0);
    let c = put(&mut g, 0, "Charging Cinderhorn");
    attack_seat(&mut g, &[c], 1);
    turn_of(&mut g, 4, 1);
    assert_eq!(o(&g, c).kind_counters, 0);
    assert_eq!(life(&g), vec![40, 36]);
}

// ---- "you put +1/+1 counters" ----

#[test]
fn earth_kingdom_general_gains_that_much_life_once_each_turn() {
    supported("Earth Kingdom General");
    let mut g = game_with(2, 8);
    put(&mut g, 0, "Earth Kingdom General");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let doctor = hand(&mut g, 0, "The Doctor, EMH");
    cast_with(&mut g, doctor, pick(vec![Target::Object(theirs)]));
    assert_eq!(o(&g, theirs).counters, 1);
    assert_eq!(g.players[0].life, 41, "any creature");
    let bear = put(&mut g, 0, "Grizzly Bears");
    counter_by_trooper(&mut g, bear);
    assert_eq!(g.players[0].life, 41, "only once each turn");
}

#[test]
fn earth_kingdom_general_declined_stays_unused() {
    let mut g = game_with(2, 8);
    put(&mut g, 0, "Earth Kingdom General");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Rayblade Trooper");
    act(&mut g, Action::Cast(t));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(bear))) {
            Action::Target(Target::Object(bear))
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(g.players[0].life, 40);
    counter_by_trooper(&mut g, bear);
    assert_eq!(g.players[0].life, 41);
}

#[test]
fn knight_of_wundagore_grows_once_each_turn_for_another_creature() {
    supported("Knight of Wundagore");
    let mut g = game_with(2, 8);
    let k = put(&mut g, 0, "Knight of Wundagore");
    let bear = put(&mut g, 0, "Grizzly Bears");
    counter_by_trooper(&mut g, bear);
    assert_eq!(o(&g, k).counters, 1);
    counter_by_trooper(&mut g, bear);
    assert_eq!(o(&g, k).counters, 1, "only once each turn");
    let mut g = game_with(2, 8);
    let k = put(&mut g, 0, "Knight of Wundagore");
    counter_by_trooper(&mut g, k);
    assert_eq!(o(&g, k).counters, 1, "not for itself");
}

#[test]
fn beast_flies_the_turn_you_put_a_counter_on_him() {
    supported("Beast, Erudite Aerialist");
    let mut g = game_with(2, 3);
    let b = put(&mut g, 0, "Beast, Erudite Aerialist");
    om(&mut g, b).counters = 1;
    assert!(
        !g.keywords(b).has(Keywords::FLYING),
        "counters alone aren't enough"
    );
    counter_by_trooper(&mut g, b);
    assert!(g.keywords(b).has(Keywords::FLYING));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(b).has(Keywords::FLYING));
}

#[test]
fn kid_loki_hexproofs_the_creatures_you_put_counters_on_this_turn() {
    supported("Kid Loki");
    let mut g = game_with(2, 3);
    put(&mut g, 0, "Kid Loki");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    counter_by_trooper(&mut g, bear);
    assert!(g.keywords(bear).has(Keywords::HEXPROOF));
    assert!(!g.keywords(other).has(Keywords::HEXPROOF));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(bear).has(Keywords::HEXPROOF));
}

// ---- replacements ----

#[test]
fn oath_of_gideon_makes_allies_and_one_more_loyalty() {
    supported("Oath of Gideon");
    let mut g = game_with(2, 8);
    let oath = hand(&mut g, 0, "Oath of Gideon");
    cast_with(&mut g, oath, yes_or_first);
    let allies = tokens(&g, 0, "Kor Ally");
    assert_eq!(allies.len(), 2);
    let ajani = hand(&mut g, 0, "Ajani Goldmane");
    cast_with(&mut g, ajani, yes_or_first);
    assert_eq!(o(&g, ajani).loyalty, 5, "4 printed + 1");
    // An opponent's planeswalker: none.
    let mut g = game_with(2, 8);
    put(&mut g, 1, "Oath of Gideon");
    let ajani = hand(&mut g, 0, "Ajani Goldmane");
    cast_with(&mut g, ajani, yes_or_first);
    assert_eq!(o(&g, ajani).loyalty, 4);
}

#[test]
fn caradora_adds_one_on_creatures_and_noncreature_vehicles() {
    supported("Caradora, Heart of Alacria");
    let mut g = game_with(2, 4);
    put(&mut g, 0, "Caradora, Heart of Alacria");
    let bear = put(&mut g, 0, "Grizzly Bears");
    counter_by_trooper(&mut g, bear);
    assert_eq!(o(&g, bear).counters, 2);
    // A Vehicle that isn't a creature: Powerful Broker's "another counter of that kind" is one more.
    let pb = put(&mut g, 0, "Powerful Broker");
    let boat = put(&mut g, 0, "Great Gilded Boat");
    om(&mut g, boat).counters = 1;
    act(&mut g, Action::Activate(pb, 0));
    run(&mut g, pick(vec![Target::Object(boat)]));
    assert_eq!(o(&g, boat).counters, 3);
}

// ---- finality ----

#[test]
fn relentless_x_atm092_returns_tapped_with_finality_then_is_exiled() {
    supported("Relentless X-ATM092");
    let mut g = game_with(2, 8);
    let r = graveyard(&mut g, 0, "Relentless X-ATM092");
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!(zone(&g, r), Zone::Battlefield);
    assert!(o(&g, r).tapped && o(&g, r).finality);
    murder(&mut g, r);
    assert_eq!(zone(&g, r), Zone::Exile);
}

#[test]
fn grim_reaper_returns_a_creature_tapped_and_attacking_with_finality() {
    supported("Grim Reaper, Lethal Legionnaire");
    let mut g = game_with(4, 2);
    let gr = put(&mut g, 0, "Grim Reaper, Lethal Legionnaire");
    let dead = graveyard(&mut g, 0, "Colossal Dreadmaw");
    attack_seat_with(&mut g, &[gr], 2, |g| {
        let l = g.legal_actions();
        let want = Action::Target(Target::Object(dead));
        if l.contains(&want) {
            want
        } else if l.contains(&Action::ChoosePlayer(2)) {
            Action::ChoosePlayer(2)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(zone(&g, dead), Zone::Battlefield);
    assert!(o(&g, dead).finality && o(&g, dead).tapped);
    assert_eq!(life(&g), vec![40, 40, 31, 40], "3 + 6 to seat 2");
}

#[test]
fn aligned_heart_makes_a_monk_per_rally_counter_on_the_second_spell() {
    supported("Aligned Heart");
    let mut g = game_with(2, 3);
    let h = put(&mut g, 0, "Aligned Heart");
    om(&mut g, h).kind_counters = 1;
    let a = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, a, pick(vec![Target::Player(1)]));
    assert!(tokens(&g, 0, "Monk").is_empty(), "the first spell");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert_eq!(o(&g, h).kind_counters, 2);
    assert_eq!(tokens(&g, 0, "Monk").len(), 2);
}

#[test]
fn slumbering_walker_may_remove_a_counter_to_reanimate_a_small_creature() {
    supported("Slumbering Walker");
    let mut g = game_with(2, 3);
    let w = hand(&mut g, 0, "Slumbering Walker");
    cast_with(&mut g, w, yes_or_first);
    assert_eq!((g.power(w), g.toughness(w)), (2, 5));
    let small = graveyard(&mut g, 0, "Grizzly Bears");
    let big = graveyard(&mut g, 0, "Colossal Dreadmaw");
    advance_with(
        &mut g,
        |g| g.active == 1,
        |g: &Game| {
            let l = g.legal_actions();
            l.iter()
                .copied()
                .find(|a| matches!(a, Action::Mode(_)))
                .or_else(|| {
                    l.iter()
                        .copied()
                        .find(|&a| a == Action::Target(Target::Object(small)))
                })
                .unwrap_or_else(|| yes_or_first(g))
        },
    );
    assert_eq!(zone(&g, small), Zone::Battlefield);
    assert_eq!(zone(&g, big), Zone::Graveyard);
    assert_eq!(g.power(w), 3, "one -1/-1 counter removed");
}

#[test]
fn buzzard_wasp_colony_sacrifices_to_draw_and_takes_counters() {
    supported("Buzzard-Wasp Colony");
    let mut g = game_with(2, 6);
    let food = put(&mut g, 0, "Memnite");
    let lib = library(&g, 0);
    let b = hand(&mut g, 0, "Buzzard-Wasp Colony");
    cast_with(&mut g, b, |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|&a| a == Action::Pick(food))
            .unwrap_or_else(|| yes_or_first(g))
    });
    assert_eq!(zone(&g, food), Zone::Graveyard);
    assert_eq!(library(&g, 0), lib - 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    om(&mut g, bear).counters = 2;
    om(&mut g, bear).keyword_counters = Keywords::DEATHTOUCH;
    murder(&mut g, bear);
    assert_eq!(o(&g, b).counters, 2);
    assert!(o(&g, b).keyword_counters.has(Keywords::DEATHTOUCH));
}

#[test]
fn gastal_thrillroller_returns_with_finality_for_a_discard() {
    supported("Gastal Thrillroller");
    let mut g = game_with(2, 2);
    let v = graveyard(&mut g, 0, "Gastal Thrillroller");
    let card = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(v, 1, card));
    settle(&mut g);
    assert_eq!(zone(&g, card), Zone::Graveyard);
    assert_eq!(zone(&g, v), Zone::Battlefield);
    assert!(o(&g, v).finality);
    assert!(
        g.types_of(v).creature,
        "it becomes an artifact creature as it enters"
    );
}

#[test]
fn buzzard_wasp_colony_takes_a_persisted_creatures_old_counters() {
    let mut g = game_with(2, 8);
    let b = put(&mut g, 0, "Buzzard-Wasp Colony");
    let finks = put(&mut g, 0, "Kitchen Finks");
    om(&mut g, finks).counters = 1;
    murder(&mut g, finks);
    // Persist brings it back as a new object with a -1/-1 counter (CR 400.7); the Colony gets the
    // +1/+1 counter it had as it died.
    assert_eq!(zone(&g, finks), Zone::Battlefield);
    assert_eq!(o(&g, finks).counters, -1);
    assert_eq!(o(&g, b).counters, 1);
}

#[test]
fn a_blinked_hei_bai_can_take_its_own_old_counters() {
    let mut g = game_with(2, 2);
    let hb = put(&mut g, 0, "Hei Bai, Spirit of Balance");
    om(&mut g, hb).counters = 2;
    let blink = hand(&mut g, 0, "Cloudshift");
    act(&mut g, Action::Cast(blink));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(hb))) {
            Action::Target(Target::Object(hb))
        } else if l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, hb), Zone::Battlefield);
    assert_eq!(
        o(&g, hb).counters,
        2,
        "the new Hei Bai gets the old one's two counters"
    );
}

// ---- the lane ----

#[test]
fn every_lane_w5_ctrs_card_is_supported() {
    // Parked (lane ctrs, round 2):
    // Dr. Joseph M'Benga, Brad Boimler, Loading Zone: [needs:counters] doubling or "plus one" for every
    // kind of counter put on a permanent: no single place puts every kind (+1/+1, stun, shield, keyword,
    // loyalty, lore, own kinds are each put at their own sites); a per-object hook at every site is big.
    // Lt. Cmdr. Geordi La Forge, Optimization Annex: [needs:counters] "charge counters" on any artifact:
    // charge is each card's own kind (`kind_counters`), put at ~25 sites; no replacement reads them.
    for name in bolt_cards::scripts::W5_CTRS_SCRIPTED {
        supported(name);
    }
}

#[test]
fn only_lane_w5_ctrs_cards_use_the_ctrs_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_CTRS_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_ctrs != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.loyalty_abilities,
                    f.enters_counters
                );
                s.contains("LaneW5cCtrs") || s.contains("W5cCtrs(")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane ctrs' pieces",
                d.name
            );
        }
    }
}
