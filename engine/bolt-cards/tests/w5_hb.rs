//! Cards push 5, lane HB: park harvest (src/scripts/w5_hb.rs). Helpers from handoff/push4/test_helpers.rs (as tests/w5_z.rs).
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

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

/// Passes until `done`, answering everything but attacks and blocks with `f`.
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

/// Four card types in `p`'s graveyard (land, creature, instant, sorcery), or three.
fn delirium(g: &mut Game, p: usize, four: bool) {
    for n in ["Plains", "Grizzly Bears", "Opt"] {
        graveyard(g, p, n);
    }
    if four {
        graveyard(g, p, "Divination");
    }
}

/// Passes until blockers are asked for; the blocks offered then (none if no creature could block,
/// when the engine skips the question: then it stops at the second main phase).
fn blocks_offered(g: &mut Game) -> Vec<(ObjId, ObjId)> {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(_)) || g.step == Step::Main2
    });
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, attacker } => Some((blocker, attacker)),
            _ => None,
        })
        .collect()
}

fn grown(key: &str) -> usize {
    let set = set("CMD").unwrap();
    let keys = bolt_cards::scripts::GROWN_TOKENS;
    let k = keys.iter().position(|&x| x == key);
    set.grown_tokens[k.unwrap_or_else(|| panic!("{key}"))]
}

fn empty_hand(g: &mut Game, p: usize) {
    for c in g.players[p].hand.clone() {
        g.move_card(c, Zone::Library);
    }
}

// ---- Obsessive Skinner ----

#[test]
fn obsessive_skinner_counters_a_target_creature_as_it_enters() {
    supported("Obsessive Skinner");
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Obsessive Skinner");
    cast_with(&mut g, c, pick(vec![obj(theirs)]));
    assert_eq!(o(&g, theirs).counters, 1);
}

/// 4 seats: one counter at each opponent's upkeep with delirium (seat 2 included), none at your
/// own upkeep, none without delirium.
#[test]
fn obsessive_skinner_counters_at_each_opponents_upkeep_with_delirium() {
    for four in [true, false] {
        let mut g = multi(4);
        put(&mut g, 0, "Obsessive Skinner");
        delirium(&mut g, 0, four);
        let bear = put(&mut g, 2, "Grizzly Bears");
        let mut seen: Vec<usize> = Vec::new();
        advance_with(
            &mut g,
            |g| g.turn == 7 && g.step == Step::Main1,
            |g| {
                if matches!(g.pending, Pending::ChooseTarget(_)) {
                    seen.push(g.active);
                }
                pick(vec![obj(bear)])(g)
            },
        );
        if four {
            assert_eq!(seen, vec![1, 2, 3]);
            assert_eq!(o(&g, bear).counters, 3);
        } else {
            assert!(seen.is_empty(), "{seen:?}");
            assert_eq!(o(&g, bear).counters, 0);
        }
    }
}

// ---- Descend upon the Sinful ----

#[test]
fn descend_upon_the_sinful_exiles_all_creatures_and_makes_an_angel_only_with_delirium() {
    supported("Descend upon the Sinful");
    for four in [true, false] {
        let mut g = game2();
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Serra Angel");
        delirium(&mut g, 0, four);
        let c = hand(&mut g, 0, "Descend upon the Sinful");
        cast_with(&mut g, c, first);
        assert_eq!((o(&g, mine).zone, o(&g, theirs).zone), (Zone::Exile, Zone::Exile));
        let angels = tokens(&g, 0, "Angel");
        if four {
            assert_eq!(angels.len(), 1);
            let a = angels[0];
            assert_eq!((g.power(a), g.toughness(a)), (4, 4));
            assert!(g.keywords(a).has(Keywords::FLYING));
            assert_eq!(g.colors_of(a), [true, false, false, false, false]);
        } else {
            assert!(angels.is_empty());
        }
    }
}

// ---- Demolisher Spawn ----

#[test]
fn demolisher_spawn_pumps_other_attackers_only_with_delirium() {
    supported("Demolisher Spawn");
    for four in [true, false] {
        let mut g = game2();
        let spawn = put(&mut g, 0, "Demolisher Spawn");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let home = put(&mut g, 0, "Savannah Lions");
        delirium(&mut g, 0, four);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        act(&mut g, Action::Attack(spawn));
        act(&mut g, Action::Attack(bear));
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        let bonus = if four { 4 } else { 0 };
        assert_eq!((g.power(bear), g.toughness(bear)), (2 + bonus, 2 + bonus));
        assert_eq!(g.power(spawn), 7, "other attacking creatures");
        assert_eq!(g.power(home), 2, "not attacking");
        assert!(g.keywords(spawn).has(Keywords::TRAMPLE) && g.keywords(spawn).has(Keywords::HASTE));
    }
}

// ---- Order // Chaos ----

#[test]
fn order_exiles_an_attacking_creature() {
    supported("Order // Chaos");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let idle = put(&mut g, 0, "Savannah Lions");
    let c = hand(&mut g, 0, "Order // Chaos");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&bear) && !offered.contains(&idle), "{offered:?}");
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(o(&g, bear).zone, Zone::Exile);
}

#[test]
fn chaos_stops_every_block_this_turn() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Order // Chaos");
    assert!(g.legal_actions().contains(&Action::CastOmen(c)));
    act(&mut g, Action::CastOmen(c));
    settle(&mut g);
    assert_eq!(o(&g, c).zone, Zone::Graveyard);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    assert!(blocks_offered(&mut g).is_empty());
    assert_eq!(g.step, Step::Main2, "never asked: no creature could block");
    assert_eq!(life(&g), vec![40, 38]);
}

// ---- Aragorn, King of Gondor ----

/// 4 seats, not the monarch: only the target can't block (seat 2's other creature can).
#[test]
fn aragorn_stops_one_target_blocking_without_the_monarchy() {
    supported("Aragorn, King of Gondor");
    let mut g = multi(4);
    let aragorn = put(&mut g, 0, "Aragorn, King of Gondor");
    let a = put(&mut g, 2, "Grizzly Bears");
    let b = put(&mut g, 2, "Savannah Lions");
    assert!(g.monarch.is_none());
    assert!(g.keywords(aragorn).has(Keywords::VIGILANCE) && g.keywords(aragorn).has(Keywords::LIFELINK));
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::AttackPlayer(aragorn, 2));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![obj(a)]));
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(a, aragorn)), "{offered:?}");
    assert!(offered.contains(&(b, aragorn)), "{offered:?}");
}

/// 4 seats: cast, it makes you the monarch; attacking seat 2 next turn, no creature can block.
#[test]
fn aragorn_makes_you_the_monarch_and_then_nothing_blocks() {
    let mut g = multi(4);
    let a = put(&mut g, 2, "Grizzly Bears");
    let b = put(&mut g, 2, "Savannah Lions");
    let c = hand(&mut g, 0, "Aragorn, King of Gondor");
    cast_with(&mut g, c, first);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    turn_of(&mut g, 7, 0);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::AttackPlayer(c, 2));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![obj(a)]));
    let offered = blocks_offered(&mut g);
    assert!(!offered.iter().any(|&(x, _)| x == a || x == b), "{offered:?}");
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[2], 36, "unblocked");
}

// ---- Kinsbaile Cavalier, Cloudshredder Sliver ----

#[test]
fn kinsbaile_cavalier_gives_your_knights_double_strike() {
    supported("Kinsbaile Cavalier");
    let mut g = game2();
    let cav = put(&mut g, 0, "Kinsbaile Cavalier");
    let knight = put(&mut g, 0, "Knight of the White Orchid");
    let changeling = put(&mut g, 0, "Changeling Outcast");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Knight of the White Orchid");
    for x in [cav, knight, changeling] {
        assert!(g.keywords(x).has(Keywords::DOUBLE_STRIKE), "{}", g.def_of(x).name);
    }
    assert!(!g.keywords(bear).has(Keywords::DOUBLE_STRIKE));
    assert!(!g.keywords(theirs).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn cloudshredder_sliver_gives_your_slivers_flying_and_haste() {
    supported("Cloudshredder Sliver");
    let mut g = game2();
    let me = put(&mut g, 0, "Cloudshredder Sliver");
    let sliver = put(&mut g, 0, "Muscle Sliver");
    let changeling = put(&mut g, 0, "Changeling Outcast");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Muscle Sliver");
    let both = Keywords::FLYING.with(Keywords::HASTE);
    for x in [me, sliver, changeling] {
        assert!(g.keywords(x).has(both), "{}", g.def_of(x).name);
    }
    assert!(!g.keywords(bear).has(Keywords::FLYING));
    assert!(!g.keywords(theirs).has(Keywords::FLYING));
}

// ---- Chandra, Flamecaller ----

#[test]
fn chandra_flamecaller_plus_one_makes_two_hasty_elementals_exiled_at_the_end_step() {
    supported("Chandra, Flamecaller");
    let mut g = game2();
    let ch = put(&mut g, 0, "Chandra, Flamecaller");
    act(&mut g, Action::Loyalty(ch, 0));
    settle(&mut g);
    let made = tokens(&g, 0, "Elemental");
    assert_eq!(made.len(), 2);
    for &e in &made {
        assert_eq!(g.obj(e).def, grown("elemental_3_1_red_haste"));
        assert_eq!((g.power(e), g.toughness(e)), (3, 1));
        assert!(g.keywords(e).has(Keywords::HASTE));
    }
    turn_of(&mut g, 4, 1);
    assert!(tokens(&g, 0, "Elemental").is_empty());
    for &e in &made {
        assert_ne!(o(&g, e).zone, Zone::Battlefield);
    }
}

#[test]
fn chandra_flamecaller_zero_discards_the_hand_and_draws_one_more() {
    let mut g = game2();
    let ch = put(&mut g, 0, "Chandra, Flamecaller");
    empty_hand(&mut g, 0);
    let held: Vec<ObjId> = ["Grizzly Bears", "Savannah Lions", "Serra Angel"]
        .iter()
        .map(|n| hand(&mut g, 0, n))
        .collect();
    act(&mut g, Action::Loyalty(ch, 1));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), 4);
    for c in held {
        assert_eq!(o(&g, c).zone, Zone::Graveyard);
    }
}

#[test]
fn chandra_flamecaller_minus_x_damages_each_creature() {
    let mut g = game2();
    let ch = put(&mut g, 0, "Chandra, Flamecaller");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Savannah Lions");
    let big = put(&mut g, 1, "Serra Angel");
    g.objects[ch.0 as usize].loyalty = 4; // `put` adds no loyalty counters
    act(&mut g, Action::Loyalty(ch, 2));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Amount(2)) {
            Action::Amount(2)
        } else {
            l[0]
        }
    });
    assert_eq!(o(&g, mine).zone, Zone::Graveyard);
    assert_eq!(o(&g, theirs).zone, Zone::Graveyard);
    assert_eq!(o(&g, big).zone, Zone::Battlefield);
    assert_eq!(o(&g, big).damage, 2);
    assert_eq!(life(&g), vec![40, 40], "creatures only");
}

// ---- High Score ----

#[test]
fn high_score_adds_a_counter_and_draws_with_the_greatest_power() {
    supported("High Score");
    for biggest in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "High Score");
        let mine = put(&mut g, 0, "Colossal Dreadmaw");
        let them = put(&mut g, 1, if biggest { "Grizzly Bears" } else { "Shivan Dragon" });
        if !biggest {
            // Theirs ends bigger than the 8/8 Dreadmaw.
            g.objects[them.0 as usize].counters = 5;
        }
        empty_hand(&mut g, 0);
        let skinner = hand(&mut g, 0, "Obsessive Skinner");
        cast_with(&mut g, skinner, pick(vec![obj(mine)]));
        assert_eq!(o(&g, mine).counters, 2, "one plus one");
        let before = g.players[0].hand.len();
        turn_of(&mut g, 4, 1);
        let drew = g.players[0].hand.len() - before;
        assert_eq!(drew, if biggest { 1 } else { 0 });
    }
}

// ---- Furnace Celebration ----

/// 4 seats: sacrificing another permanent may pay {2} for 2 damage to seat 2.
#[test]
fn furnace_celebration_may_pay_two_to_hit_any_target_when_you_sacrifice() {
    supported("Furnace Celebration");
    for pay in [true, false] {
        let mut g = multi(4);
        put(&mut g, 0, "Furnace Celebration");
        let elder = put(&mut g, 0, "Sakura-Tribe Elder");
        act(&mut g, Action::Activate(elder, 0));
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(Target::Player(2))) {
                return Action::Target(Target::Player(2));
            }
            if pay {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_ne!(o(&g, elder).zone, Zone::Battlefield);
        let hit = if pay { 2 } else { 0 };
        assert_eq!(life(&g), vec![40, 40, 40 - hit, 40]);
    }
}

// ---- Merchant of Venom ----

/// 4 seats: each player sacrifices a creature (you choose yours); a counter for each.
#[test]
fn merchant_of_venom_makes_each_player_sacrifice_and_grows_per_sacrifice() {
    supported("Merchant of Venom");
    let mut g = multi(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Merchant of Venom");
    cast_with(&mut g, c, |g| {
        let l = g.legal_actions();
        for a in [Action::Pick(bears[0]), Action::Target(obj(bears[0]))] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    for b in &bears {
        assert_eq!(o(&g, *b).zone, Zone::Graveyard);
    }
    assert_eq!(o(&g, c).zone, Zone::Battlefield);
    assert_eq!(o(&g, c).counters, 4);
    assert!(g.keywords(c).has(Keywords::MENACE));
}

// ---- Sea Gate Wreckage ----

#[test]
fn sea_gate_wreckage_draws_only_with_an_empty_hand() {
    supported("Sea Gate Wreckage");
    let mut g = game2();
    let w = put(&mut g, 0, "Sea Gate Wreckage");
    put(&mut g, 0, "Sol Ring");
    let held = hand(&mut g, 0, "Grizzly Bears");
    assert!(!g.legal_actions().contains(&Action::Activate(w, 0)));
    g.move_card(held, Zone::Graveyard);
    empty_hand(&mut g, 0);
    assert!(g.legal_actions().contains(&Action::Activate(w, 0)));
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), 1);
    assert!(o(&g, w).tapped);
}

// ---- Defenders of Humanity ----

fn activate_x_offered(g: &Game, id: ObjId, x: u8) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::ActivateX { id: i, x: n, .. } if i == id && n == x))
}

#[test]
fn defenders_of_humanity_makes_x_astartes_as_it_enters() {
    supported("Defenders of Humanity");
    let mut g = game2();
    let c = hand(&mut g, 0, "Defenders of Humanity");
    act(&mut g, Action::CastX(c, 2));
    settle(&mut g);
    let made = tokens(&g, 0, "Astartes Warrior");
    assert_eq!(made.len(), 2);
    for &t in &made {
        assert_eq!(g.obj(t).def, grown("astartes_warrior_2_2_white_vigilance"));
        assert_eq!((g.power(t), g.toughness(t)), (2, 2));
        assert!(g.keywords(t).has(Keywords::VIGILANCE));
    }
}

/// Only with no creatures and only during your turn; X tokens, and the enchantment is exiled.
#[test]
fn defenders_of_humanity_exiles_itself_for_x_astartes_with_no_creatures_on_your_turn() {
    let mut g = game2();
    let c = put(&mut g, 0, "Defenders of Humanity");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(activate_x_offered(&g, c, 3).is_none(), "you control a creature");
    g.move_card(bear, Zone::Graveyard);
    let a = activate_x_offered(&g, c, 3).expect("no creatures, your turn");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Astartes Warrior").len(), 3);
    assert_eq!(o(&g, c).zone, Zone::Exile);
    let again = put(&mut g, 1, "Defenders of Humanity");
    turn_of(&mut g, 4, 1);
    assert!(activate_x_offered(&g, again, 1).is_some(), "seat 1's own turn");
    let mine = put(&mut g, 0, "Defenders of Humanity");
    for t in tokens(&g, 0, "Astartes Warrior") {
        g.move_card(t, Zone::Graveyard);
    }
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert!(activate_x_offered(&g, mine, 1).is_none(), "not your turn");
}

#[test]
fn every_lane_w5_hb_card_is_supported() {
    // Park harvest round 1: no new parks (every card tried here is scripted). Patterns that kept
    // other candidates parked are in the merger report.
    for name in bolt_cards::scripts::W5_HB_SCRIPTED {
        supported(name);
    }
}
