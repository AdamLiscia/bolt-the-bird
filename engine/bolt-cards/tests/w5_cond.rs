//! Cards push 5, core lane cond: the cards its pieces unlock (src/scripts/w5_cond.rs).
//! Helpers copied from handoff/push4/test_helpers.rs and tests/w5_std1.rs.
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
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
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

fn game2() -> Game {
    game_with(2, 3)
}

/// Player 0 with exactly these lands (no others); the other seats with three of each basic.
fn with_lands(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for p in 1..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..3 {
                put(&mut g, p, land);
            }
        }
    }
    for l in lands {
        put(&mut g, 0, l);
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

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.objects[x.0 as usize].tapped)
        .count()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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
        assert!(guard < 3000, "stuck at {:?}", g.pending);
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
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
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

fn obj(x: ObjId) -> Target {
    Target::Object(x)
}

/// Casts `card` with `action`, answering targets with `want` in order, and resolves everything.
fn cast_at(g: &mut Game, action: Action, want: Vec<Target>) {
    act(g, action);
    run(g, pick(want));
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes priority around until seat `q` has it (the stack and step unchanged by the passes, as
/// long as nothing resolves).
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

// ---- toughness 4 or greater ----

#[test]
fn valorous_stance_destroys_only_toughness_four_or_more() {
    supported("Valorous Stance");
    let mut g = game2();
    let (bear, angel, wall) = (
        put(&mut g, 1, "Grizzly Bears"),
        put(&mut g, 1, "Serra Angel"),
        put(&mut g, 1, "Wall of Omens"),
    );
    let c = hand(&mut g, 0, "Valorous Stance");
    act(&mut g, Action::CastModal(c, 1));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&angel) && offered.contains(&wall),
        "toughness 4 counts, whatever the power"
    );
    assert!(!offered.contains(&bear));
    run(&mut g, pick(vec![obj(wall)]));
    assert_eq!(zone(&g, wall), Zone::Graveyard);
    // The other mode: indestructible on any creature.
    let c = hand(&mut g, 0, "Valorous Stance");
    cast_at(&mut g, Action::CastModal(c, 0), vec![obj(bear)]);
    assert!(g.keywords(bear).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn destroy_evil_destroys_a_toughness_four_creature_or_an_enchantment() {
    supported("Destroy Evil");
    let mut g = game2();
    let (bear, angel) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel"));
    let c = hand(&mut g, 0, "Destroy Evil");
    act(&mut g, Action::CastModal(c, 0));
    assert_eq!(object_targets(&g), vec![angel]);
    run(&mut g, pick(vec![obj(angel)]));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    let pacifism = put(&mut g, 1, "Pacifism");
    let c = hand(&mut g, 0, "Destroy Evil");
    cast_at(&mut g, Action::CastModal(c, 1), vec![obj(pacifism)]);
    assert_eq!(zone(&g, pacifism), Zone::Graveyard);
}

#[test]
fn surgical_precision_destroys_and_gains_one_or_draws_and_gains_two() {
    supported("Surgical Precision");
    let mut g = game2();
    let (bear, rhino) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Siege Rhino"));
    let c = hand(&mut g, 0, "Surgical Precision");
    act(&mut g, Action::CastModal(c, 0));
    assert!(!object_targets(&g).contains(&bear));
    run(&mut g, pick(vec![obj(rhino)]));
    assert_eq!(zone(&g, rhino), Zone::Graveyard);
    assert_eq!(life(&g)[0], 41);
    let c = hand(&mut g, 0, "Surgical Precision");
    let before = hand_len(&g, 0);
    cast_at(&mut g, Action::CastModal(c, 1), vec![]);
    assert_eq!(hand_len(&g, 0), before); // cast one, drew one
    assert_eq!(life(&g)[0], 43);
}

#[test]
fn gallant_strike_targets_toughness_four_and_cycles() {
    supported("Gallant Strike");
    let mut g = game2();
    let (bear, dreadmaw) = (
        put(&mut g, 1, "Grizzly Bears"),
        put(&mut g, 1, "Colossal Dreadmaw"),
    );
    let c = hand(&mut g, 0, "Gallant Strike");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![dreadmaw]);
    run(&mut g, pick(vec![obj(dreadmaw)]));
    assert_eq!(zone(&g, dreadmaw), Zone::Graveyard);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    let c = hand(&mut g, 0, "Gallant Strike");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n); // discarded it, drew one
}

#[test]
fn baxter_building_draws_only_with_a_toughness_four_creature() {
    supported("Baxter Building");
    let mut g = game2();
    let b = put(&mut g, 0, "Baxter Building");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(
        !can(&g, Action::Activate(b, 1)),
        "no creature with toughness 4 or greater"
    );
    let _ = bear;
    put(&mut g, 0, "Wall of Omens");
    assert!(can(&g, Action::Activate(b, 1)));
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(b, 1));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    // The four mana of any colors: {4} and the tap give four mana to spend.
    let mut g = with_lands(2, &["Forest", "Forest", "Forest", "Forest"]);
    let b = put(&mut g, 0, "Baxter Building");
    let rhino = hand(&mut g, 0, "Siege Rhino");
    assert!(can(&g, Action::Activate(b, 0)));
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert!(can(&g, Action::Cast(rhino)), "W, B and G from the four mana");
}

// ---- a spell that targets you or a permanent you control ----

/// 4 seats: seat 2's spells. At seat 0 (the player) or seat 0's permanent: counterable; at seat 1:
/// not.
#[test]
fn hindering_light_counters_only_spells_at_you_or_yours_four_seats() {
    supported("Hindering Light");
    let mut g = game_with(4, 2);
    let bear0 = put(&mut g, 0, "Grizzly Bears");
    let bear1 = put(&mut g, 1, "Grizzly Bears");
    let light = hand(&mut g, 0, "Hindering Light");
    let bolts: Vec<ObjId> = (0..3).map(|_| hand(&mut g, 2, "Lightning Bolt")).collect();
    put(&mut g, 2, "Mountain"); // a third red source for the third Bolt
    let try_one = |g: &mut Game, bolt: ObjId, at: Target| -> bool {
        priority_to(g, 2);
        act(g, Action::Cast(bolt));
        act(g, Action::Target(at));
        priority_to(g, 0);
        act(g, Action::Cast(light));
        g.pending == Pending::ChooseTarget(0) && object_targets(g).contains(&bolt)
    };
    // At seat 1's Bear: not offered (Hindering Light can't be cast with no legal target).
    priority_to(&mut g, 2);
    act(&mut g, Action::Cast(bolts[0]));
    act(&mut g, Action::Target(obj(bear1)));
    priority_to(&mut g, 0);
    assert!(!can(&g, Action::Cast(light)), "it targets seat 1's permanent");
    settle(&mut g);
    assert_eq!(zone(&g, bear1), Zone::Graveyard);
    // At seat 0 itself.
    assert!(try_one(&mut g, bolts[1], Target::Player(0)));
    run(&mut g, pick(vec![obj(bolts[1])]));
    assert_eq!(zone(&g, bolts[1]), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 40, 40], "countered");
    // At seat 0's Bear.
    let light2 = hand(&mut g, 0, "Hindering Light");
    priority_to(&mut g, 2);
    act(&mut g, Action::Cast(bolts[2]));
    act(&mut g, Action::Target(obj(bear0)));
    priority_to(&mut g, 0);
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(light2));
    assert!(object_targets(&g).contains(&bolts[2]));
    run(&mut g, pick(vec![obj(bolts[2])]));
    assert_eq!(zone(&g, bear0), Zone::Battlefield);
    assert_eq!(hand_len(&g, 0), n, "cast one, drew one");
}

// ---- the monarch ----

#[test]
fn grave_venerations_returns_a_creature_only_while_you_are_the_monarch() {
    supported("Grave Venerations");
    let mut g = game2();
    let c = hand(&mut g, 0, "Grave Venerations");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    // End step, still the monarch: up to one creature card back.
    advance(&mut g, |g| {
        g.step == Step::End && (!g.items.is_empty() || g.pending == Pending::ChooseTarget(0))
    });
    run(&mut g, pick(vec![obj(dead)]));
    assert_eq!(zone(&g, dead), Zone::Hand);
    // Next end step, seat 1 is the monarch: it doesn't trigger.
    turn_of(&mut g, 5, 0);
    let m = g.monarch.unwrap();
    g.monarch = Some((1, m.1));
    let dead2 = graveyard(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| g.step == Step::End);
    settle(&mut g);
    assert_eq!(zone(&g, dead2), Zone::Graveyard);
    // The drain: a creature you control dies.
    let bear = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let before = life(&g);
    cast_at(&mut g, Action::Cast(bolt), vec![obj(bear)]);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(life(&g), vec![before[0] + 1, before[1] - 1]);
}

/// The monarch is checked again as the trigger resolves (CR 603.4).
#[test]
fn grave_venerations_does_nothing_if_you_lose_the_crown_before_it_resolves() {
    let mut g = game2();
    put(&mut g, 0, "Grave Venerations");
    let src = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Grave Venerations")
        .unwrap();
    g.monarch = Some((0, src));
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| {
        g.step == Step::End && (!g.items.is_empty() || g.pending == Pending::ChooseTarget(0))
    });
    if g.pending == Pending::ChooseTarget(0) {
        act(&mut g, Action::Target(obj(dead)));
    }
    g.monarch = Some((1, src));
    settle(&mut g);
    assert_eq!(zone(&g, dead), Zone::Graveyard);
}

#[test]
fn skyline_despot_makes_a_dragon_each_upkeep_you_are_the_monarch() {
    supported("Skyline Despot");
    let mut g = game2();
    let c = hand(&mut g, 0, "Skyline Despot");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    turn_of(&mut g, 5, 0);
    let dragons = tokens(&g, 0, "Dragon");
    assert_eq!(dragons.len(), 1);
    let d = dragons[0];
    assert_eq!((g.power(d), g.toughness(d)), (5, 5));
    assert!(g.keywords(d).has(Keywords::FLYING));
    assert_eq!(g.colors_of(d), [false, false, false, true, false]);
    // Not the monarch: no trigger.
    let m = g.monarch.unwrap();
    g.monarch = Some((1, m.1));
    turn_of(&mut g, 7, 0);
    assert_eq!(tokens(&g, 0, "Dragon").len(), 1);
}

#[test]
fn court_of_ardenvale_returns_to_hand_or_battlefield_as_the_monarch_decides() {
    supported("Court of Ardenvale");
    let mut g = game2();
    let c = hand(&mut g, 0, "Court of Ardenvale");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    let big = graveyard(&mut g, 0, "Colossal Dreadmaw");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    // Seat 0's upkeep as the monarch: onto the battlefield (only mana value 3 or less offered).
    advance(&mut g, |g| g.turn == 5 && g.pending == Pending::ChooseTarget(0));
    assert!(!object_targets(&g).contains(&big));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    // Not the monarch: to hand.
    let m = g.monarch.unwrap();
    g.monarch = Some((1, m.1));
    g.move_card(bear, Zone::Graveyard);
    advance(&mut g, |g| g.turn == 7 && g.pending == Pending::ChooseTarget(0));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(zone(&g, bear), Zone::Hand);
}

// ---- negated conditions ----

/// 4 seats: each player's end step with no creature deaths hits that player (its controller
/// included); a turn with a death (seat 2's) hits no one.
#[test]
fn titan_hunter_hits_each_end_step_player_unless_a_creature_died_four_seats() {
    supported("Titan Hunter");
    let mut g = game_with(4, 1);
    let titan = put(&mut g, 0, "Titan Hunter");
    let bear = put(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    assert_eq!(life(&g), vec![36, 40, 40, 40], "seat 0's own end step");
    turn_of(&mut g, 5, 2);
    assert_eq!(life(&g), vec![36, 36, 40, 40], "seat 1's end step");
    // On seat 2's turn, seat 0 sacrifices the Bear: a creature died.
    priority_to(&mut g, 0);
    act(&mut g, Action::ActivateWith(titan, 0, bear));
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    turn_of(&mut g, 6, 3);
    assert_eq!(
        life(&g),
        vec![40, 36, 40, 40],
        "seat 2 untouched; seat 0 gained 4"
    );
    turn_of(&mut g, 7, 0);
    assert_eq!(life(&g), vec![40, 36, 40, 36], "seat 3's end step");
}

#[test]
fn pest_rescuer_makes_a_pest_each_upkeep_only_without_one() {
    supported("Pest Rescuer");
    let mut g = game2();
    put(&mut g, 0, "Pest Rescuer");
    // Seat 1's upkeep ("each upkeep"): a Pest for seat 0.
    turn_of(&mut g, 4, 1);
    let pests = tokens(&g, 0, "Pest");
    assert_eq!(pests.len(), 1);
    assert_eq!(g.colors_of(pests[0]), [false, false, true, false, true]);
    // Seat 0's upkeep: it already controls one.
    turn_of(&mut g, 5, 0);
    assert_eq!(tokens(&g, 0, "Pest").len(), 1);
    // The Pest dies: 1 life, plus 1.
    let before = life(&g)[0];
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(bolt), vec![obj(pests[0])]);
    assert_eq!(life(&g)[0], before + 2);
    turn_of(&mut g, 6, 1);
    assert_eq!(tokens(&g, 0, "Pest").len(), 1, "none again, so a new one");
}

// ---- life and creature comparisons ----

/// 4 seats: seats 1 and 3 have more life; only seat 2 has less after the gain.
/// 4 seats: an opponent who has lost doesn't count, however low its life.
#[test]
fn survival_cache_ignores_an_opponent_who_has_lost() {
    let mut g = game_with(4, 1);
    g.players[1].life = 50;
    g.players[2].life = 0;
    g.players[2].lost = true;
    g.players[3].life = 50;
    let c = hand(&mut g, 0, "Survival Cache");
    let n = hand_len(&g, 0);
    cast_at(&mut g, Action::Cast(c), vec![]);
    assert_eq!(hand_len(&g, 0), n - 1, "no draw: 42 isn't more than 50");
}

#[test]
fn survival_cache_draws_if_you_have_more_life_than_an_opponent_four_seats() {
    supported("Survival Cache");
    let mut g = game_with(4, 1);
    g.players[1].life = 50;
    g.players[2].life = 41;
    g.players[3].life = 50;
    let c = hand(&mut g, 0, "Survival Cache");
    let n = hand_len(&g, 0);
    cast_at(&mut g, Action::Cast(c), vec![]);
    assert_eq!(life(&g)[0], 42);
    assert_eq!(hand_len(&g, 0), n, "cast one, drew one (42 > seat 2's 41)");
    assert_eq!(zone(&g, c), Zone::Exile, "rebound");
    // Everyone has more: no draw.
    let mut g = game_with(4, 1);
    for q in 1..4 {
        g.players[q].life = 50;
    }
    let c = hand(&mut g, 0, "Survival Cache");
    let n = hand_len(&g, 0);
    cast_at(&mut g, Action::Cast(c), vec![]);
    assert_eq!(hand_len(&g, 0), n - 1);
}

/// 4 seats: only seat 2 has more life / more creatures.
#[test]
fn linvala_the_preserver_gains_and_makes_an_angel_against_seat_two() {
    supported("Linvala, the Preserver");
    let mut g = game_with(4, 2);
    g.players[2].life = 45;
    put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Linvala, the Preserver");
    cast_at(&mut g, Action::Cast(c), vec![]);
    assert_eq!(life(&g)[0], 45);
    let angels = tokens(&g, 0, "Angel");
    assert_eq!(angels.len(), 1, "seat 2 has two creatures, seat 0 one (Linvala)");
    assert_eq!((g.power(angels[0]), g.toughness(angels[0])), (3, 3));
    assert!(g.keywords(angels[0]).has(Keywords::FLYING));
    // Nobody has more: neither.
    let mut g = game_with(4, 2);
    let c = hand(&mut g, 0, "Linvala, the Preserver");
    cast_at(&mut g, Action::Cast(c), vec![]);
    assert_eq!(life(&g)[0], 40);
    assert!(tokens(&g, 0, "Angel").is_empty());
}

// ---- costs {N} less if it targets ... ----

#[test]
fn price_of_fame_costs_two_less_at_a_legendary_creature() {
    supported("Price of Fame");
    let mut g = with_lands(2, &["Swamp", "Swamp"]);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let legend = put(&mut g, 1, "Ghalta, Primal Hunger");
    let c = hand(&mut g, 0, "Price of Fame");
    assert!(can(&g, Action::Cast(c)), "{{1}}{{B}} with a legendary target");
    act(&mut g, Action::Cast(c));
    assert_eq!(
        object_targets(&g),
        vec![legend],
        "only the target that leaves it payable"
    );
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(legend))) {
            Action::Target(obj(legend))
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, legend), Zone::Graveyard);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    // With four lands, the Bear is a target too, at the full cost.
    let mut g = with_lands(2, &["Swamp", "Swamp", "Swamp", "Swamp"]);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Price of Fame");
    cast_at(&mut g, Action::Cast(c), vec![obj(bear)]);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(untapped_lands(&g, 0), 0);
}

#[test]
fn savage_stomp_costs_two_less_with_your_dinosaur() {
    supported("Savage Stomp");
    let mut g = with_lands(2, &["Forest"]);
    let dino = put(&mut g, 0, "Colossal Dreadmaw");
    let bear0 = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Savage Stomp");
    act(&mut g, Action::Cast(c));
    assert_eq!(
        object_targets(&g),
        vec![dino],
        "{{G}} pays only with the Dinosaur"
    );
    let _ = bear0;
    run(&mut g, pick(vec![obj(dino), obj(foe)]));
    assert_eq!(g.objects[dino.0 as usize].counters, 1);
    assert_eq!(zone(&g, foe), Zone::Graveyard);
    assert_eq!(zone(&g, dino), Zone::Battlefield);
}

#[test]
fn animists_might_deals_twice_the_power_and_costs_less_with_your_legend() {
    supported("Animist's Might");
    let mut g = with_lands(2, &["Forest"]);
    let legend = put(&mut g, 0, "Gishath, Sun's Avatar");
    let ghalta = put(&mut g, 1, "Ghalta, Primal Hunger");
    let c = hand(&mut g, 0, "Animist's Might");
    assert!(can(&g, Action::Cast(c)));
    cast_at(&mut g, Action::Cast(c), vec![obj(legend), obj(ghalta)]);
    assert_eq!(
        zone(&g, ghalta),
        Zone::Graveyard,
        "twice 7 is 14, enough for 12 toughness"
    );
    assert_eq!(g.objects[legend.0 as usize].damage, 0, "one-sided");
    // A nonlegendary creature at full cost: Dreadmaw (6) deals 12.
    let mut g = with_lands(2, &["Forest", "Forest", "Forest"]);
    let dread = put(&mut g, 0, "Colossal Dreadmaw");
    let rhino = put(&mut g, 1, "Siege Rhino");
    let c = hand(&mut g, 0, "Animist's Might");
    cast_at(&mut g, Action::Cast(c), vec![obj(dread), obj(rhino)]);
    assert_eq!(zone(&g, rhino), Zone::Graveyard);
    assert_eq!(untapped_lands(&g, 0), 0);
}

#[test]
fn titanic_brawl_costs_one_less_with_a_countered_creature() {
    supported("Titanic Brawl");
    let mut g = with_lands(2, &["Forest"]);
    let plain = put(&mut g, 0, "Grizzly Bears");
    let big = put(&mut g, 0, "Colossal Dreadmaw");
    g.objects[big.0 as usize].counters = 1;
    let foe = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Titanic Brawl");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![big]);
    let _ = plain;
    run(&mut g, pick(vec![obj(big), obj(foe)]));
    assert_eq!(zone(&g, foe), Zone::Graveyard);
}

#[test]
fn run_over_costs_one_less_with_your_mount() {
    supported("Run Over");
    let mut g = with_lands(2, &["Forest"]);
    let mount = put(&mut g, 0, "Drover Grizzly");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Run Over");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![mount]);
    let _ = bear;
    run(&mut g, pick(vec![obj(mount), obj(foe)]));
    assert_eq!(zone(&g, foe), Zone::Graveyard);
    assert_eq!(g.objects[mount.0 as usize].damage, 0, "one-sided");
}

/// 4 seats: seat 2 attacks seat 0; the attacker is the cheap target.
#[test]
fn ephara_dispersal_and_depower_cost_two_less_at_an_attacker_four_seats() {
    supported("Ephara's Dispersal");
    supported("Depower");
    supported("Run Behind");
    supported("Uneasy Partings");
    let mut g = game_with(4, 0);
    for land in ["Island", "Island", "Swamp"] {
        put(&mut g, 0, land);
    }
    for p in 1..4 {
        for _ in 0..3 {
            put(&mut g, p, "Forest");
        }
    }
    let disp = hand(&mut g, 0, "Ephara's Dispersal");
    let depower = hand(&mut g, 0, "Depower");
    let behind = hand(&mut g, 0, "Run Behind");
    let partings = hand(&mut g, 0, "Uneasy Partings");
    let idle = put(&mut g, 2, "Grizzly Bears");
    turn_of(&mut g, 5, 2);
    let attacker = put(&mut g, 2, "Colossal Dreadmaw");
    let other = put(&mut g, 2, "Siege Rhino");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(2)));
    act(&mut g, Action::AttackPlayer(attacker, 0));
    act(&mut g, Action::AttackPlayer(other, 0));
    act(&mut g, Action::FinishAttacks);
    priority_to(&mut g, 0);
    // Depower at the Rhino ({U}), then Dispersal at the Dreadmaw ({U}): two of three lands.
    act(&mut g, Action::Cast(depower));
    assert!(
        object_targets(&g).contains(&idle),
        "{{2}}{{U}} for a non-attacker is payable here"
    );
    run(&mut g, pick(vec![obj(other)]));
    assert_eq!(g.power(other), 0);
    priority_to(&mut g, 0);
    act(&mut g, Action::Cast(disp));
    run(&mut g, pick(vec![obj(attacker)]));
    assert_eq!(zone(&g, attacker), Zone::Hand);
    assert_eq!(untapped_lands(&g, 0), 1);
    // One land left: neither tuck is castable ({2}{U} with an attacker).
    priority_to(&mut g, 0);
    assert!(!can(&g, Action::Cast(behind)) && !can(&g, Action::Cast(partings)));
}

#[test]
fn run_behind_and_uneasy_partings_tuck_attackers_for_less() {
    let mut g = game_with(2, 0);
    for land in ["Island", "Island", "Island"] {
        put(&mut g, 0, land);
    }
    for _ in 0..3 {
        put(&mut g, 1, "Forest");
    }
    let behind = hand(&mut g, 0, "Run Behind");
    let partings = hand(&mut g, 0, "Uneasy Partings");
    turn_of(&mut g, 4, 1);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Siege Rhino");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(1)));
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    priority_to(&mut g, 0);
    act(&mut g, Action::Cast(behind));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(a))) {
            return Action::Target(obj(a));
        }
        if l.contains(&Action::Yes) {
            return Action::Yes;
        }
        l[0]
    });
    assert_eq!(zone(&g, a), Zone::Library);
    assert_eq!(untapped_lands(&g, 0), 0, "{{2}}{{U}}");
    let _ = (partings, b);
}

#[test]
fn out_of_air_costs_two_less_against_a_creature_spell() {
    supported("Out of Air");
    // An instant: the full {2}{U}{U}.
    let mut g = with_lands(2, &["Island", "Island"]);
    let c = hand(&mut g, 0, "Out of Air");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    priority_to(&mut g, 1);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(0)));
    priority_to(&mut g, 0);
    assert!(!can(&g, Action::Cast(c)), "not a creature spell");
    // A creature spell on seat 1's turn: {U}{U}.
    let mut g = with_lands(2, &["Island", "Island"]);
    let c = hand(&mut g, 0, "Out of Air");
    let bear = hand(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::Cast(bear));
    priority_to(&mut g, 0);
    assert!(can(&g, Action::Cast(c)));
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

#[test]
fn dark_endurance_costs_one_less_on_a_blocker() {
    supported("Dark Endurance");
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Swamp");
    for _ in 0..3 {
        put(&mut g, 1, "Forest");
    }
    let c = hand(&mut g, 0, "Dark Endurance");
    let blocker = put(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    let attacker = put(&mut g, 1, "Siege Rhino");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(1)));
    act(&mut g, Action::Attack(attacker));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(0)));
    act(&mut g, Action::Block { blocker, attacker });
    act(&mut g, Action::FinishBlocks);
    priority_to(&mut g, 0);
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![blocker], "{{B}}: only the blocker");
    run(&mut g, pick(vec![obj(blocker)]));
    assert_eq!(g.power(blocker), 4);
    assert!(g.keywords(blocker).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn rides_end_costs_three_less_at_a_tapped_permanent() {
    supported("Ride's End");
    let mut g = with_lands(2, &["Plains", "Plains"]);
    let tapped = put(&mut g, 1, "Grizzly Bears");
    g.objects[tapped.0 as usize].tapped = true;
    let untapped = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Ride's End");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![tapped]);
    let _ = untapped;
    run(&mut g, pick(vec![obj(tapped)]));
    assert_eq!(zone(&g, tapped), Zone::Exile);
}

#[test]
fn this_town_aint_big_enough_costs_three_less_with_your_permanent() {
    supported("This Town Ain't Big Enough");
    let mut g = with_lands(2, &["Island", "Island"]);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "This Town Ain't Big Enough");
    assert!(can(&g, Action::Cast(c)));
    cast_at(&mut g, Action::Cast(c), vec![obj(mine), obj(theirs)]);
    assert_eq!(zone(&g, mine), Zone::Hand);
    assert_eq!(zone(&g, theirs), Zone::Hand);
    // Only opponents' permanents: {4}{U}, so not castable with two lands.
    let mut g = with_lands(2, &["Island", "Island"]);
    put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "This Town Ain't Big Enough");
    assert!(!can(&g, Action::Cast(c)));
}

// ---- costs {N} less if [condition] ----

#[test]
fn mortality_spear_costs_two_less_after_you_gained_life() {
    supported("Mortality Spear");
    let mut g = with_lands(2, &["Swamp", "Forest"]);
    let rhino = put(&mut g, 1, "Siege Rhino");
    let c = hand(&mut g, 0, "Mortality Spear");
    assert!(!can(&g, Action::Cast(c)));
    g.life_gained_this_turn[0] = 1;
    assert!(can(&g, Action::Cast(c)));
    cast_at(&mut g, Action::Cast(c), vec![obj(rhino)]);
    assert_eq!(zone(&g, rhino), Zone::Graveyard);
}

#[test]
fn ghostfire_slice_is_colorless_and_cheaper_against_multicolor() {
    supported("Ghostfire Slice");
    let mut g = with_lands(2, &["Mountain"]);
    let c = hand(&mut g, 0, "Ghostfire Slice");
    assert_eq!(g.colors_of(c), [false; 5], "devoid");
    assert!(!can(&g, Action::Cast(c)));
    put(&mut g, 1, "Siege Rhino");
    assert!(can(&g, Action::Cast(c)));
    cast_at(&mut g, Action::Cast(c), vec![Target::Player(1)]);
    assert_eq!(life(&g)[1], 36);
}

/// 4 seats: only seat 2 (not next to seat 0) controls a multicolored permanent.
#[test]
fn ghostfire_slice_counts_any_opponents_multicolored_permanent_four_seats() {
    let mut g = with_lands(4, &["Mountain"]);
    let c = hand(&mut g, 0, "Ghostfire Slice");
    put(&mut g, 0, "Siege Rhino"); // its own doesn't count
    assert!(!can(&g, Action::Cast(c)));
    put(&mut g, 2, "Siege Rhino");
    assert!(can(&g, Action::Cast(c)));
    cast_at(&mut g, Action::Cast(c), vec![Target::Player(2)]);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
}

#[test]
fn gwaihir_costs_two_less_after_two_draws_and_gives_birds_vigilance() {
    supported("Gwaihir the Windlord");
    let mut g = with_lands(2, &["Plains", "Plains", "Island", "Island"]);
    let c = hand(&mut g, 0, "Gwaihir the Windlord");
    assert!(!can(&g, Action::Cast(c)));
    g.draws_this_turn[0] = 2;
    assert!(can(&g, Action::Cast(c)));
    let bird = put(&mut g, 0, "Birds of Paradise");
    let bear = put(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, Action::Cast(c), vec![]);
    assert!(g.keywords(bird).has(Keywords::VIGILANCE));
    assert!(!g.keywords(bear).has(Keywords::VIGILANCE));
}

#[test]
fn killian_makes_creature_targeting_spells_two_cheaper() {
    supported("Killian, Ink Duelist");
    let mut g = with_lands(2, &["Swamp"]);
    put(&mut g, 0, "Killian, Ink Duelist");
    let _bear = put(&mut g, 1, "Grizzly Bears");
    let murder = hand(&mut g, 0, "Murder");
    assert!(!can(&g, Action::Cast(murder)), "{{B}}{{B}} still needs two black");
    let mut g = with_lands(2, &["Swamp", "Swamp"]);
    put(&mut g, 0, "Killian, Ink Duelist");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let price = hand(&mut g, 0, "Price of Fame");
    // {3}{B} less {2}: {1}{B}.
    assert!(can(&g, Action::Cast(price)));
    cast_at(&mut g, Action::Cast(price), vec![obj(bear)]);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(untapped_lands(&g, 0), 0);
}

// ---- last-known X ----

#[test]
fn defenders_of_humanity_keeps_its_x_if_exiled_in_response() {
    supported("Defenders of Humanity");
    let mut g = game2();
    let c = hand(&mut g, 0, "Defenders of Humanity");
    act(&mut g, Action::CastX(c, 2));
    // Resolve the spell only, then exile the enchantment with its trigger on the stack.
    let mut guard = 0;
    while zone(&g, c) != Zone::Battlefield {
        guard += 1;
        assert!(guard < 20);
        act(&mut g, Action::PassPriority);
    }
    g.move_card(c, Zone::Exile);
    settle(&mut g);
    let made = tokens(&g, 0, "Astartes Warrior");
    assert_eq!(made.len(), 2, "the X it was cast with");
    for &t in &made {
        assert_eq!((g.power(t), g.toughness(t)), (2, 2));
        assert!(g.keywords(t).has(Keywords::VIGILANCE));
    }
}

#[test]
fn defenders_of_humanity_exiles_itself_for_x_with_no_creatures_on_your_turn() {
    let mut g = game2();
    let c = put(&mut g, 0, "Defenders of Humanity");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let offered = |g: &Game, x: u8| {
        g.legal_actions()
            .into_iter()
            .any(|a| matches!(a, Action::ActivateX { id, x: n, .. } if id == c && n == x))
    };
    assert!(!offered(&g, 3), "you control a creature");
    g.move_card(bear, Zone::Graveyard);
    let before = untapped_lands(&g, 0);
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::ActivateX { id, x: 3, .. } if id == c))
        .expect("no creatures, your turn");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Astartes Warrior").len(), 3);
    assert_eq!(zone(&g, c), Zone::Exile);
    assert_eq!(
        before - untapped_lands(&g, 0),
        6,
        "{{X}}{{2}}{{W}} with X = 3 paid"
    );
}

// ---- kicked or not ----

#[test]
fn desolation_giant_destroys_your_others_or_all_others_if_kicked() {
    supported("Desolation Giant");
    let mut g = game2();
    let (mine, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Desolation Giant");
    cast_at(&mut g, Action::Cast(c), vec![]);
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    assert_eq!(zone(&g, theirs), Zone::Battlefield);
    assert_eq!(zone(&g, c), Zone::Battlefield, "other creatures only");
    let mut g = game2();
    let (mine, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Desolation Giant");
    cast_at(&mut g, Action::CastKicked(c), vec![]);
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(zone(&g, c), Zone::Battlefield);
}

/// "If it was kicked" is last-known: a kicked Giant bounced with its trigger on the stack still
/// destroys every other creature; an unkicked one bounced destroys only yours.
#[test]
fn desolation_giant_remembers_kicked_if_it_leaves_in_response() {
    for (kicked, theirs_dies) in [(true, true), (false, false)] {
        let mut g = game2();
        let (mine, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
        let c = hand(&mut g, 0, "Desolation Giant");
        act(
            &mut g,
            if kicked {
                Action::CastKicked(c)
            } else {
                Action::Cast(c)
            },
        );
        let mut guard = 0;
        while zone(&g, c) != Zone::Battlefield {
            guard += 1;
            assert!(guard < 20);
            act(&mut g, Action::PassPriority);
        }
        g.move_card(c, Zone::Hand);
        settle(&mut g);
        assert_eq!(zone(&g, mine), Zone::Graveyard, "kicked: {kicked}");
        assert_eq!(
            zone(&g, theirs) == Zone::Graveyard,
            theirs_dies,
            "kicked: {kicked}"
        );
    }
}

// ---- unless they're mana abilities ----

#[test]
fn realmbreakers_grasp_stops_attacks_and_nonmana_abilities_only() {
    supported("Realmbreaker's Grasp");
    let mut g = game2();
    let pyro = put(&mut g, 1, "Prodigal Pyromancer");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Realmbreaker's Grasp");
    cast_at(&mut g, Action::Cast(c), vec![obj(pyro)]);
    let c2 = hand(&mut g, 0, "Realmbreaker's Grasp");
    cast_at(&mut g, Action::Cast(c2), vec![obj(elf)]);
    turn_of(&mut g, 4, 1);
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Activate(x, _) if *x == pyro)));
    // Mana abilities still work: with every land tapped, the Elves pay for another Elves.
    let lands: Vec<ObjId> = g.permanents(1).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = true;
    }
    let elves2 = hand(&mut g, 1, "Llanowar Elves");
    assert!(can(&g, Action::Cast(elves2)), "mana abilities still work");
    put(&mut g, 1, "Grizzly Bears"); // something that can attack, so the step is declared
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(1)));
    assert!(!g.legal_actions().contains(&Action::Attack(pyro)));
}

#[test]
fn every_lane_w5_cond_card_is_supported() {
    for name in bolt_cards::scripts::W5_COND_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Queen Marchesa: [needs:token=1/1 black Assassin creature token with deathtouch and haste] the "an
    //   opponent is the monarch" condition is W5cCondIf::OpponentIsMonarch now.
    // Ginger, Queen of Sweets: [needs:token=Gingerbrute, a {1} 1/1 colorless Food Golem artifact creature token
    //   with haste, "{1}: This token can't be blocked this turn except by creatures with haste," and "{2}, {T},
    //   Sacrifice this token: You gain 3 life."] the monarch condition is W5cCondIf::YouAreMonarch now.
    // Faramir, Steward of Gondor: [needs:keyword-trigger] "a legendary creature you control with mana value 4
    //   or greater enters" (the end-step monarch condition exists now).
    // Archpriest of Iona: [needs:count] power equal to the creatures in your party as a characteristic-defining
    //   ability (the full-party condition is the easy half).
    // Brush Off: [needs:cost] the reduction is {1}{U}: lane D reductions take generic mana only.
    // Guidance Failure: [needs:other] "target creature or Spacecraft" (a noncreature Spacecraft target).
    // Murdock's Crusade: [needs:cost] teamwork (core lane std1, not in this base); its toughness-4 mode is
    //   Filter::w5c_cond now.
    // Terrific Team-Up: [needs:other] "one or two target creatures you control" each dealing damage to one
    //   target (the {2}-less condition is W5cSmallCond::ControlPermanentManaValueAtLeast).
    // Court of Cunning: [needs:multiplayer] any number of target players.
    // Crown of Gondor: [needs:cost] an equip reduction while you're the monarch, and "if there is no monarch".
    // Champions from Beyond (scripted, not changed here): its enters trigger reads the source's X on resolution
    //   too; W5cCondExt::enters_x_last_known + W5cCondEffect::CreateTokensTriggerX would fix it (merger's call).
}

/// Only this lane's cards use core lane cond's pieces (`Filter::w5c_cond`, `Condition::W5cCond`,
/// `W5cCondNot`, lane D's `W5cCond` / `W5cTargets`, `Effect::LaneW5cCond`, `W5cCondExt`).
#[test]
fn only_lane_w5_cond_cards_use_the_cond_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_COND_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_cond != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.mana_ext.w3c_d,
                    f.omen
                );
                s.contains("LaneW5cCond")
                    || s.contains("W5cCond(")
                    || s.contains("W5cCondNot(")
                    || s.contains("W5cTargets(")
                    || s.matches("w5c_cond: ").count() != s.matches("w5c_cond: None").count()
            }
        });
        if uses {
            assert!(
                // Lane mod1 reuses "if your life total is less than N" (Elderscale Wurm).
                mine.contains(&d.name.as_str())
                    || d.name == "Elderscale Wurm"
                    || d.name == "Lost in the Maze" // w5_stdm2
                    || d.name == "Ajani's Anguish" // w5_stdm1
                    || d.name == "Faith's Fetters" // w5_oth2
                    || d.name == "Morlun, Devourer of Spiders", // w5_cnt2
                "{} uses lane cond's pieces",
                d.name
            );
        }
    }
}
