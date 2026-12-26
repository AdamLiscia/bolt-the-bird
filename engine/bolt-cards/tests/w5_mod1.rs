//! Cards push 5, core lane mod1: the Modern meta cards its pieces unlock (src/scripts/w5_mod1.rs).
//! Helpers copied from tests/w5_cond.rs.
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

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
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

/// The objects offered as `Pick`s now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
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

/// Answers targets with the first of `want` offered, `Pick`s with the first of `take` offered (else
/// `No` if offered), anything else with the first legal action.
fn answer(want: Vec<Target>, take: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if let Some(a) = want.iter().map(|&t| Action::Target(t)).find(|a| l.contains(a)) {
            return a;
        }
        if let Some(a) = take.iter().map(|&c| Action::Pick(c)).find(|a| l.contains(a)) {
            return a;
        }
        if l.iter().any(|a| matches!(a, Action::Pick(_))) && l.contains(&Action::No) {
            return Action::No;
        }
        l[0]
    }
}

fn obj(x: ObjId) -> Target {
    Target::Object(x)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes priority around until seat `q` has it.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

// ---- Sanctifier en-Vec ----

#[test]
fn sanctifier_exiles_black_and_red_cards_from_every_graveyard_as_it_enters() {
    supported("Sanctifier en-Vec");
    let mut g = game_with(4, 3);
    let bolt = graveyard(&mut g, 2, "Lightning Bolt");
    let hawk = graveyard(&mut g, 0, "Vampire Nighthawk");
    let rhino = graveyard(&mut g, 3, "Siege Rhino"); // white, black and green: black
    let bears = graveyard(&mut g, 2, "Grizzly Bears");
    let stone = graveyard(&mut g, 1, "Mind Stone");
    let c = hand(&mut g, 0, "Sanctifier en-Vec");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    for x in [bolt, hawk, rhino] {
        assert_eq!(zone(&g, x), Zone::Exile);
    }
    for x in [bears, stone] {
        assert_eq!(zone(&g, x), Zone::Graveyard, "green and colorless stay");
    }
}

#[test]
fn sanctifier_exiles_black_and_red_objects_headed_for_a_graveyard() {
    let mut g = game_with(4, 6); // two Murders' {B}{B}
    put(&mut g, 0, "Sanctifier en-Vec");
    // A red spell resolving.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, answer(vec![Target::Player(2)], vec![]));
    assert_eq!(life(&g)[2], 37);
    assert_eq!(zone(&g, bolt), Zone::Exile, "a red spell");
    // A black permanent dying (seat 2's).
    let hawk = put(&mut g, 2, "Vampire Nighthawk");
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    run(&mut g, answer(vec![obj(hawk)], vec![]));
    assert_eq!(zone(&g, hawk), Zone::Exile, "a black permanent");
    assert_eq!(zone(&g, murder), Zone::Exile, "a black spell");
    // A white creature dies as usual.
    let angel = put(&mut g, 2, "Serra Angel");
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    run(&mut g, answer(vec![obj(angel)], vec![]));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    // A black card milled from a library, not on the battlefield.
    let top = library(&mut g, 2, "Doom Blade");
    let scour = hand(&mut g, 0, "Thought Scour");
    act(&mut g, Action::Cast(scour));
    run(&mut g, answer(vec![Target::Player(2)], vec![]));
    assert_eq!(zone(&g, top), Zone::Exile);
    assert_eq!(zone(&g, scour), Zone::Graveyard, "a blue spell");
}

#[test]
fn sanctifier_has_protection_from_black_and_red() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sanctifier en-Vec");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    assert!(!object_targets(&g).contains(&s));
    run(&mut g, first);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let _ = bears;
    let c = hand(&mut g, 0, "Giant Growth");
    act(&mut g, Action::Cast(c));
    assert!(object_targets(&g).contains(&s), "green can target it");
    run(&mut g, first);
}

// ---- Surgical Extraction ----

#[test]
fn surgical_extraction_exiles_any_number_with_the_name_from_the_owners_zones() {
    supported("Surgical Extraction");
    let mut g = game_with(4, 3);
    let target = graveyard(&mut g, 2, "Lightning Bolt");
    let plains = graveyard(&mut g, 2, "Plains");
    let in_hand = hand(&mut g, 2, "Lightning Bolt");
    let deep = library(&mut g, 2, "Lightning Bolt");
    let kept = library(&mut g, 2, "Lightning Bolt");
    let other = library(&mut g, 1, "Lightning Bolt"); // seat 1's: never searched
    let c = hand(&mut g, 0, "Surgical Extraction");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&target));
    assert!(!offered.contains(&plains), "not a basic land card");
    let mut seen = Vec::new();
    run(&mut g, |g: &Game| {
        if let Some(Decision::LpPbAsk { .. }) = g.decision {
            let p = picks(g);
            seen.push(p.clone());
            assert!(!p.contains(&other));
            for x in [target, in_hand, deep] {
                if p.contains(&x) {
                    return Action::Pick(x);
                }
            }
            return Action::No; // leaves the last one
        }
        answer(vec![obj(target)], vec![])(g)
    });
    assert_eq!(seen[0].len(), 4, "every Bolt seat 2 owns, in each zone");
    for x in [target, in_hand, deep] {
        assert_eq!(zone(&g, x), Zone::Exile);
    }
    assert_eq!(zone(&g, kept), Zone::Library, "any number: one left");
    assert_eq!(zone(&g, other), Zone::Library);
    assert_eq!(zone(&g, plains), Zone::Graveyard);
}

// ---- Test of Talents ----

#[test]
fn test_of_talents_counters_and_exiles_the_name_then_its_controller_draws_for_the_hand() {
    supported("Test of Talents");
    let mut g = game_with(4, 3);
    let spell = hand(&mut g, 0, "Lightning Bolt");
    let in_hand = hand(&mut g, 0, "Lightning Bolt");
    let in_yard = graveyard(&mut g, 0, "Lightning Bolt");
    let in_lib = library(&mut g, 0, "Lightning Bolt");
    let tot = hand(&mut g, 2, "Test of Talents");
    act(&mut g, Action::Cast(spell));
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(Target::Player(1)));
    }
    priority_to(&mut g, 2);
    let n0 = hand_len(&g, 0);
    act(&mut g, Action::Cast(tot));
    run(&mut g, |g: &Game| {
        let p = picks(g);
        if let Some(&x) = p.first() {
            return Action::Pick(x);
        }
        answer(vec![obj(spell)], vec![])(g)
    });
    assert_eq!(life(&g)[1], 40, "countered");
    for x in [spell, in_hand, in_yard, in_lib] {
        assert_eq!(zone(&g, x), Zone::Exile, "the countered Bolt too");
    }
    assert_eq!(hand_len(&g, 0), n0, "one exiled from the hand, one drawn");
}

// ---- Dragon's Rage Channeler ----

/// Seat 0's declare-attackers with the creatures it has.
fn to_attacks(g: &mut Game) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
}

#[test]
fn dragons_rage_channeler_must_attack_only_with_delirium() {
    supported("Dragon's Rage Channeler");
    let mut g = game2();
    let drc = put(&mut g, 0, "Dragon's Rage Channeler");
    to_attacks(&mut g);
    assert!(can(&g, Action::FinishAttacks), "no delirium: it may stay home");
    assert_eq!((g.power(drc), g.toughness(drc)), (1, 1));
    let mut g = game2();
    let drc = put(&mut g, 0, "Dragon's Rage Channeler");
    for n in ["Plains", "Grizzly Bears", "Lightning Bolt", "Divination"] {
        graveyard(&mut g, 0, n);
    }
    assert_eq!((g.power(drc), g.toughness(drc)), (3, 3));
    assert!(g.keywords(drc).has(Keywords::FLYING));
    to_attacks(&mut g);
    assert!(
        !can(&g, Action::FinishAttacks),
        "delirium: it attacks each combat if able"
    );
    assert!(can(&g, Action::Attack(drc)));
    act(&mut g, Action::Attack(drc));
    assert!(can(&g, Action::FinishAttacks));
}

#[test]
fn dragons_rage_channeler_surveils_on_a_noncreature_spell() {
    let mut g = game2();
    put(&mut g, 0, "Dragon's Rage Channeler");
    let top = library(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(c));
    let mut surveilled = false;
    run(&mut g, |g: &Game| {
        if let Some(Decision::Surveil { .. }) = &g.decision {
            surveilled = true;
            return Action::Yes;
        }
        first(g)
    });
    assert!(surveilled);
    assert_eq!(zone(&g, top), Zone::Graveyard);
}

// ---- Field of Ruin ----

fn basics(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.def_of(x).name == "Plains").count()
}

#[test]
fn field_of_ruin_skips_a_player_who_left_the_game() {
    let mut g = game_with(4, 1);
    g.concede(3);
    let mine = put(&mut g, 0, "Field of Ruin");
    let theirs = put(&mut g, 2, "Field of Ruin");
    let before: Vec<usize> = (0..4).map(|p| basics(&g, p)).collect();
    act(&mut g, Action::Activate(mine, 0));
    let mut searched = Vec::new();
    run(&mut g, |g: &Game| {
        if let Some(Decision::Search { .. }) = &g.decision {
            if let Pending::Decide(q) = g.pending {
                searched.push(q);
            }
            return picks(g).first().map_or(Action::No, |&c| Action::Pick(c));
        }
        answer(vec![obj(theirs)], vec![])(g)
    });
    assert_eq!(
        searched,
        vec![0, 1, 2],
        "each live player once, from the active player"
    );
    assert_eq!(basics(&g, 0), before[0] + 1, "the active player searched once");
}

#[test]
fn field_of_ruin_destroys_a_nonbasic_land_then_each_player_finds_a_basic() {
    supported("Field of Ruin");
    let mut g = game_with(4, 1);
    let mine = put(&mut g, 0, "Field of Ruin");
    let theirs = put(&mut g, 2, "Field of Ruin");
    let before: Vec<usize> = (0..4).map(|p| basics(&g, p)).collect();
    assert!(can(&g, Action::Activate(mine, 0)));
    act(&mut g, Action::Activate(mine, 0));
    let mut searched = Vec::new();
    run(&mut g, |g: &Game| {
        if let Some(Decision::Search { left, .. }) = &g.decision {
            assert_eq!(*left, 1, "one basic land card each");
            if let Pending::Decide(q) = g.pending {
                searched.push(q);
            }
            return picks(g).first().map_or(Action::No, |&c| Action::Pick(c));
        }
        answer(vec![obj(theirs)], vec![])(g)
    });
    assert_eq!(searched, vec![0, 1, 2, 3], "each player, in turn order");
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    for p in 0..4 {
        assert_eq!(basics(&g, p), before[p] + 1, "seat {p}");
    }
    assert!(g
        .permanents(2)
        .any(|x| g.def_of(x).name == "Plains" && !g.objects[x.0 as usize].tapped));
}

// ---- Practiced Offense ----

#[test]
fn practiced_offense_counters_the_players_creatures_and_grants_the_chosen_keyword() {
    supported("Practiced Offense");
    let mut g = game_with(4, 6); // {W} twice
    let (a, b) = (put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Llanowar Elves"));
    let other = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Practiced Offense");
    act(&mut g, Action::Cast(c));
    let mut asked = false;
    run(&mut g, |g: &Game| {
        if let Some(Decision::LpPbAsk { .. }) = g.decision {
            asked = true;
            assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
            return Action::Mode(1);
        }
        answer(vec![Target::Player(2), obj(mine)], vec![])(g)
    });
    assert!(asked);
    assert_eq!(g.power(a), 3);
    assert_eq!(g.power(b), 2);
    assert_eq!(g.power(other), 2, "seat 1's creature isn't the target player's");
    assert!(g.keywords(mine).has(Keywords::LIFELINK));
    assert!(!g.keywords(mine).has(Keywords::DOUBLE_STRIKE));
    // Flashback, choosing double strike this time.
    assert_eq!(zone(&g, c), Zone::Graveyard);
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, |g: &Game| {
        if let Some(Decision::LpPbAsk { .. }) = g.decision {
            return Action::Mode(0);
        }
        answer(vec![Target::Player(0), obj(mine)], vec![])(g)
    });
    assert!(g.keywords(mine).has(Keywords::DOUBLE_STRIKE));
    assert_eq!(g.power(mine), 3);
    assert_eq!(zone(&g, c), Zone::Exile);
}

// ---- Waterlogged Teachings ----

#[test]
fn waterlogged_teachings_finds_an_instant_or_a_card_with_flash() {
    supported("Waterlogged Teachings // Inundated Archive");
    let mut g = game2();
    let opt = library(&mut g, 0, "Opt");
    let snap = library(&mut g, 0, "Snapcaster Mage");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let div = library(&mut g, 0, "Divination");
    let c = hand(&mut g, 0, "Waterlogged Teachings // Inundated Archive");
    act(&mut g, Action::Cast(c));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        if let Some(Decision::Search { .. }) = &g.decision {
            offered = picks(g);
            return Action::Pick(snap);
        }
        first(g)
    });
    offered.sort();
    let mut want = vec![opt, snap];
    want.sort();
    assert_eq!(offered, want, "not {bears:?} or {div:?}");
    assert_eq!(zone(&g, snap), Zone::Hand);
}

#[test]
fn inundated_archive_enters_tapped_and_taps_for_blue_or_black() {
    let g = game2();
    let d = &g.defs[cid("Waterlogged Teachings // Inundated Archive")];
    let b = d.back.as_ref().expect("back");
    assert!(d.modal_back && b.enters_tapped);
    let m = b.mana.as_ref().expect("mana");
    assert_eq!(m.colors.iter().filter(|&&c| c).count(), 2);
}

// ---- Void Mirror ----

#[test]
fn void_mirror_counters_spells_cast_without_colored_mana() {
    supported("Void Mirror");
    let mut g = with_lands(2, &["Wastes", "Wastes", "Forest", "Forest"]);
    put(&mut g, 0, "Void Mirror");
    let memnite = hand(&mut g, 0, "Memnite");
    act(&mut g, Action::Cast(memnite));
    settle(&mut g);
    assert_eq!(zone(&g, memnite), Zone::Graveyard, "no mana at all: countered");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Battlefield, "green was spent");
    // Two Wastes: no colored mana.
    let mut g = with_lands(2, &["Wastes", "Wastes"]);
    put(&mut g, 0, "Void Mirror");
    let stone = hand(&mut g, 0, "Mind Stone");
    act(&mut g, Action::Cast(stone));
    settle(&mut g);
    assert_eq!(zone(&g, stone), Zone::Graveyard, "two Wastes: no colored mana");
}

#[test]
fn void_mirror_sees_every_players_spells() {
    let mut g = game_with(4, 1);
    put(&mut g, 0, "Void Mirror");
    let m = hand(&mut g, 2, "Memnite");
    turn_of(&mut g, 5, 2);
    act(&mut g, Action::Cast(m));
    settle(&mut g);
    assert_eq!(zone(&g, m), Zone::Graveyard, "seat 2's free spell");
}

#[test]
fn void_mirror_triggers_once_with_a_player_gone() {
    let mut g = game_with(4, 1);
    g.concede(3);
    put(&mut g, 0, "Void Mirror");
    let m = hand(&mut g, 0, "Memnite");
    act(&mut g, Action::Cast(m));
    assert_eq!(
        g.triggered.len() + g.items.len().saturating_sub(1),
        1,
        "one Mirror trigger"
    );
    settle(&mut g);
    assert_eq!(zone(&g, m), Zone::Graveyard);
}

// ---- Lithomantic Barrage ----

#[test]
fn lithomantic_barrage_deals_five_to_white_or_blue_else_one() {
    supported("Lithomantic Barrage");
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Lithomantic Barrage");
    act(&mut g, Action::Cast(c));
    run(&mut g, answer(vec![obj(angel)], vec![]));
    assert_eq!(zone(&g, angel), Zone::Graveyard, "white: 5 damage");
    let c = hand(&mut g, 0, "Lithomantic Barrage");
    act(&mut g, Action::Cast(c));
    run(&mut g, answer(vec![obj(bears)], vec![]));
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(g.objects[bears.0 as usize].damage, 1);
    assert!(g.defs[cid("Lithomantic Barrage")].uncounterable);
}

// ---- Vendilion Clique ----

#[test]
fn vendilion_clique_bottoms_a_chosen_nonland_card_and_its_owner_draws() {
    supported("Vendilion Clique");
    let mut g = game_with(4, 6); // two Cliques' {U}{U}
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    let land = hand(&mut g, 2, "Plains");
    let n = hand_len(&g, 2);
    let c = hand(&mut g, 0, "Vendilion Clique");
    act(&mut g, Action::Cast(c));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        if let Some(Decision::LpPbAsk { .. }) = g.decision {
            offered = picks(g);
            assert!(can(g, Action::No), "you may");
            return Action::Pick(bolt);
        }
        answer(vec![Target::Player(2)], vec![])(g)
    });
    assert!(
        offered.contains(&bolt) && !offered.contains(&land),
        "nonland only"
    );
    assert_eq!(zone(&g, bolt), Zone::Library);
    assert_eq!(g.players[2].library[0], bolt, "on the bottom");
    assert_eq!(hand_len(&g, 2), n, "drew a card");
    // Choosing nothing: no draw.
    let n = hand_len(&g, 2);
    let c = hand(&mut g, 0, "Vendilion Clique");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        if let Some(Decision::LpPbAsk { .. }) = g.decision {
            return Action::No;
        }
        answer(vec![Target::Player(2)], vec![])(g)
    });
    assert_eq!(hand_len(&g, 2), n);
}

// ---- the lane ----

// ---- object costs (lanes meta4 and meta6) ----

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn is_pick(g: &Game, x: ObjId) -> bool {
    legal(g, Action::Pick(x))
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && !g.objects[x.0 as usize].tapped)
        .count()
}

#[test]
fn silvergill_mentor_beholds_a_merfolk_or_pays_two_more() {
    let mut g = game2();
    let other = hand(&mut g, 0, "Silvergill Mentor");
    let sm = hand(&mut g, 0, "Silvergill Mentor");
    assert!(legal(&g, Action::CastWith(sm, other)) && legal(&g, Action::Cast(sm)));
    let (before, creatures) = (untapped_lands(&g, 0), g.creatures(0).count());
    act(&mut g, Action::CastWith(sm, other));
    settle(&mut g);
    assert_eq!(before - untapped_lands(&g, 0), 2, "only {{1}}{{U}}");
    assert_eq!(zone(&g, other), Zone::Hand, "beheld, not moved");
    assert_eq!(
        g.creatures(0).count(),
        creatures + 2,
        "the Mentor and a Merfolk token"
    );
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::Cast(other));
    settle(&mut g);
    assert_eq!(before - untapped_lands(&g, 0), 4, "{{1}}{{U}} and {{2}}");
}

#[test]
fn salvage_titan_sacrifices_three_artifacts_and_returns_by_exiling_three_artifact_cards() {
    let mut g = game2();
    let back = graveyard(&mut g, 0, "Salvage Titan");
    let plains = graveyard(&mut g, 0, "Plains");
    graveyard(&mut g, 0, "Sol Ring");
    graveyard(&mut g, 0, "Sol Ring");
    // Three other cards, but only two artifact cards.
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::ActivateWith(t, 0, _) if *t == back)));
    let rings: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Sol Ring")).collect();
    let titan = hand(&mut g, 0, "Salvage Titan");
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::CastWith(titan, rings[0]));
    assert!(is_pick(&g, rings[1]) && !is_pick(&g, rings[0]));
    act(&mut g, Action::Pick(rings[1]));
    act(&mut g, Action::Pick(rings[2]));
    settle(&mut g);
    assert_eq!(zone(&g, titan), Zone::Battlefield);
    assert_eq!(untapped_lands(&g, 0), before, "no mana");
    assert!(rings.iter().all(|&r| zone(&g, r) == Zone::Graveyard));
    // Now five artifact cards: the Plains can't pay.
    assert!(!legal(&g, Action::ActivateWith(back, 0, plains)));
    act(&mut g, Action::ActivateWith(back, 0, rings[0]));
    assert!(!is_pick(&g, plains) && is_pick(&g, rings[1]));
    act(&mut g, Action::Pick(rings[1]));
    act(&mut g, Action::Pick(rings[2]));
    settle(&mut g);
    assert_eq!(zone(&g, back), Zone::Hand);
    assert_eq!(zone(&g, plains), Zone::Graveyard);
    assert!(rings.iter().all(|&r| zone(&g, r) == Zone::Exile));
}

// ---- Moonshadow ----

#[test]
fn moonshadow_loses_a_minus_counter_when_permanent_cards_hit_your_graveyard() {
    let mut g = game2();
    let ms = hand(&mut g, 0, "Moonshadow");
    act(&mut g, Action::Cast(ms));
    settle(&mut g);
    let counters = |g: &Game| g.objects[ms.0 as usize].counters;
    assert_eq!(counters(&g), -6);
    assert_eq!(g.power(ms), 1);
    // An instant card isn't a permanent card.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Target(Target::Player(1))))
            .unwrap_or(l[0])
    });
    assert_eq!(counters(&g), -6);
    // Your Grizzly Bears dies: one counter.
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Target(Target::Object(x)) if *x == bears))
            .unwrap_or(l[0])
    });
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(counters(&g), -5);
    // An opponent's card going to their graveyard doesn't count.
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Target(Target::Object(x)) if *x == theirs))
            .unwrap_or(l[0])
    });
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(counters(&g), -5);
}

// ---- Way of the Paradox ----

#[test]
fn way_of_the_paradox_empowers_jace_and_rewards_loyalty_abilities() {
    let mut g = game2();
    let way = hand(&mut g, 0, "Way of the Paradox");
    act(&mut g, Action::Cast(way));
    settle(&mut g);
    let jace: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.is_token(x) && g.has_subtype(x, "Jace"))
        .collect();
    assert_eq!(jace.len(), 1);
    assert_eq!(g.objects[jace[0].0 as usize].loyalty, 5);
    let f1 = hand(&mut g, 0, "Forest");
    let f2 = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f1));
    assert!(!legal(&g, Action::PlayLand(f2)), "one land a turn");
    let life0 = g.players[0].life;
    let up = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Loyalty(x, _) if *x == jace[0]))
        .expect("a loyalty ability");
    act(&mut g, up);
    settle(&mut g);
    assert_eq!(g.players[0].life, life0 + 1);
    assert!(legal(&g, Action::PlayLand(f2)), "an additional land");
}

// ---- graveyard triggers ----

fn yes(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

#[test]
fn ovalchase_daredevil_returns_when_an_artifact_you_control_enters() {
    let mut g = game2();
    let od = graveyard(&mut g, 0, "Ovalchase Daredevil");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    run(&mut g, yes);
    assert_eq!(zone(&g, od), Zone::Graveyard, "a creature, not an artifact");
    let ring = hand(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Cast(ring));
    run(&mut g, yes);
    assert_eq!(zone(&g, od), Zone::Hand);
}

#[test]
fn kozileks_return_sweeps_for_two_then_for_five_from_the_graveyard_on_a_big_eldrazi() {
    let mut g = game2();
    let b1 = put(&mut g, 1, "Grizzly Bears");
    let kr = hand(&mut g, 0, "Kozilek's Return");
    act(&mut g, Action::Cast(kr));
    run(&mut g, yes);
    assert_eq!(zone(&g, b1), Zone::Graveyard);
    assert_eq!(zone(&g, kr), Zone::Graveyard);
    // A creature spell that isn't a big Eldrazi: nothing.
    let big = put(&mut g, 1, "Moonshadow");
    g.objects[big.0 as usize].counters = 0; // a 7/7
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    run(&mut g, yes);
    assert_eq!(zone(&g, kr), Zone::Graveyard);
    let bane = hand(&mut g, 0, "Bane of Bala Ged");
    act(&mut g, Action::Cast(bane));
    run(&mut g, yes);
    assert_eq!(zone(&g, kr), Zone::Exile);
    assert_eq!(zone(&g, bears), Zone::Graveyard, "five damage");
    assert_eq!(g.objects[big.0 as usize].damage, 5);
    assert_eq!(
        zone(&g, bane),
        Zone::Battlefield,
        "on the stack as it dealt the damage"
    );
}

// ---- processors ----

#[test]
fn wasteland_strangler_processes_an_opponents_exiled_card_to_shrink_a_creature() {
    let mut g = game_with(4, 2);
    let target = put(&mut g, 2, "Grizzly Bears");
    let mine = g.add_card(0, cid("Plains"), Zone::Exile);
    let theirs = g.add_card(2, cid("Lightning Bolt"), Zone::Exile);
    let ws = hand(&mut g, 0, "Wasteland Strangler");
    act(&mut g, Action::Cast(ws));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(target))) {
            return Action::Target(Target::Object(target));
        }
        if l.contains(&Action::Pick(theirs)) {
            offered = l.clone();
            return Action::Pick(theirs);
        }
        l[0]
    });
    assert!(!offered.contains(&Action::Pick(mine)), "only an opponent's card");
    assert!(offered.contains(&Action::No), "you may");
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert!(g.players[2].graveyard.contains(&theirs));
    assert_eq!(zone(&g, target), Zone::Graveyard, "-3/-3");
    assert_eq!(zone(&g, mine), Zone::Exile);
}

#[test]
fn wasteland_strangler_declined_shrinks_nothing() {
    let mut g = game2();
    let target = put(&mut g, 1, "Grizzly Bears");
    let theirs = g.add_card(1, cid("Lightning Bolt"), Zone::Exile);
    let ws = hand(&mut g, 0, "Wasteland Strangler");
    act(&mut g, Action::Cast(ws));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(target))) {
            return Action::Target(Target::Object(target));
        }
        if l.contains(&Action::No) && l.contains(&Action::Pick(theirs)) {
            return Action::No;
        }
        l[0]
    });
    assert_eq!(zone(&g, theirs), Zone::Exile);
    assert_eq!(zone(&g, target), Zone::Battlefield);
}

// ---- Irencrag Feat ----

#[test]
fn irencrag_feat_adds_seven_red_and_allows_one_more_spell() {
    let mut g = with_lands(4, &["Mountain", "Mountain", "Mountain", "Mountain"]);
    let feat = hand(&mut g, 0, "Irencrag Feat");
    act(&mut g, Action::Cast(feat));
    settle(&mut g);
    let b1 = hand(&mut g, 0, "Lightning Bolt");
    let b2 = hand(&mut g, 0, "Lightning Bolt");
    assert!(legal(&g, Action::Cast(b1)), "seven red floating");
    act(&mut g, Action::Cast(b1));
    run(&mut g, answer(vec![Target::Player(2)], vec![]));
    assert_eq!(life(&g)[2], 37);
    assert!(!legal(&g, Action::Cast(b2)), "only one more spell");
    // Another player isn't limited.
    let mut h = g.clone();
    h.start_turn(4, 1);
    let theirs = hand(&mut h, 1, "Lightning Bolt");
    while h.step != Step::Main1 {
        act(&mut h, Action::PassPriority);
    }
    assert!(legal(&h, Action::Cast(theirs)));
}

// ---- Murktide Regent ----

#[test]
fn murktide_regent_grows_for_delved_instants_and_sorceries_and_when_they_leave() {
    let mut g = game_with(2, 6); // a {W} left for Sanctifier
    let i1 = graveyard(&mut g, 0, "Lightning Bolt");
    let i2 = graveyard(&mut g, 0, "Murder");
    let l1 = graveyard(&mut g, 0, "Plains");
    graveyard(&mut g, 0, "Plains");
    graveyard(&mut g, 0, "Plains");
    let mt = hand(&mut g, 0, "Murktide Regent");
    act(&mut g, Action::Cast(mt));
    let want = [i1, i2, l1];
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if let Some(Decision::ChooseDelve { .. }) = g.decision {
            return Action::Amount(3);
        }
        if let Some(&a) = l
            .iter()
            .find(|a| matches!(a, Action::Pick(x) if want.contains(x)))
        {
            return a;
        }
        l[0]
    });
    assert_eq!(zone(&g, mt), Zone::Battlefield);
    assert!(want.iter().all(|&x| zone(&g, x) == Zone::Exile));
    assert_eq!(
        g.power(mt),
        5,
        "two of the three exiled are instants or sorceries"
    );
    // An instant card leaves the graveyard: one more.
    let red = graveyard(&mut g, 0, "Lightning Bolt");
    let s = hand(&mut g, 0, "Sanctifier en-Vec");
    act(&mut g, Action::Cast(s));
    settle(&mut g);
    assert_eq!(zone(&g, red), Zone::Exile);
    assert_eq!(g.power(mt), 6);
}

// ---- Elderscale Wurm ----

#[test]
fn elderscale_wurm_sets_life_to_seven_and_floors_damage_at_seven() {
    let mut g = game_with(2, 8); // three Bolts' {R} after the Wurm
    g.players[0].life = 3;
    let w = hand(&mut g, 0, "Elderscale Wurm");
    act(&mut g, Action::Cast(w));
    settle(&mut g);
    assert_eq!(g.players[0].life, 7, "less than 7: becomes 7");
    let bolt_self = |g: &mut Game| {
        let bolt = hand(g, 0, "Lightning Bolt");
        act(g, Action::Cast(bolt));
        run(g, answer(vec![Target::Player(0)], vec![]));
    };
    // 9 -> 7 -> 7.
    g.players[0].life = 9;
    bolt_self(&mut g);
    assert_eq!(g.players[0].life, 7);
    bolt_self(&mut g);
    assert_eq!(g.players[0].life, 7);
    // Below 7 it doesn't apply.
    g.players[0].life = 5;
    bolt_self(&mut g);
    assert_eq!(g.players[0].life, 2);
}

#[test]
fn every_lane_w5_mod1_card_is_supported() {
    for name in bolt_cards::scripts::W5_MOD1_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces): see the lane report.
}

/// Only this lane's cards use core lane mod1's pieces (`W5cMod1Ext`, `Effect::LaneW5cMod1`,
/// `When::LaneW5cMod1`, `Filter::w5c_mod1`, `SearchFor::W5cMod1`).
#[test]
fn only_lane_w5_mod1_cards_use_the_mod1_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_MOD1_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_mod1 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell, f.kicked_spell, f.modes, f.triggers, f.activated, f.statics, f.omen
                );
                s.contains("LaneW5cMod1")
                    || s.contains("W5cMod1(")
                    || s.matches("w5c_mod1: ").count() != s.matches("w5c_mod1: None").count()
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane mod1's pieces",
                d.name
            );
        }
    }
}
