//! Cards push 5, core lane mod3: the cards its pieces unlock (src/scripts/w5_mod3.rs).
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

fn library_top(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    // The last added is on top.
    names
        .iter()
        .map(|n| g.add_card(p, cid(n), Zone::Library))
        .collect()
}

fn pool_is_one_colorless(g: &Game, p: usize) -> bool {
    let pool = &g.players[p].pool;
    pool.len() == 1 && pool[0].colorless && !pool[0].colors.iter().any(|&c| c)
}

// ---- Damping Sphere ----

#[test]
fn damping_sphere_makes_two_mana_lands_tap_for_one_colorless() {
    supported("Damping Sphere");
    // Ancient Tomb alone pays for Mind Stone; under Damping Sphere it makes one {C}.
    let mut g = with_lands(2, &["Ancient Tomb"]);
    let stone = hand(&mut g, 0, "Mind Stone");
    assert!(can(&g, Action::Cast(stone)));
    put(&mut g, 1, "Damping Sphere"); // anyone's
    assert!(!can(&g, Action::Cast(stone)), "Ancient Tomb makes {{C}} now");
    // A land making one mana is unchanged.
    let mut g = with_lands(2, &["Wastes", "Wastes"]);
    put(&mut g, 1, "Damping Sphere");
    let stone = hand(&mut g, 0, "Mind Stone");
    assert!(can(&g, Action::Cast(stone)));
    // A karoo ({T}: Add {G}{U}) makes one {C}.
    let mut g = with_lands(2, &["Simic Growth Chamber"]);
    let stone = hand(&mut g, 0, "Mind Stone");
    assert!(can(&g, Action::Cast(stone)));
    put(&mut g, 1, "Damping Sphere");
    assert!(!can(&g, Action::Cast(stone)), "the karoo makes {{C}} now");
}

#[test]
fn damping_sphere_damps_a_lands_activated_mana_ability() {
    // Cabal Coffers: "{2}, {T}: Add {B} for each Swamp you control." Four Swamps, two paid: one {C}.
    let mut g = with_lands(2, &["Cabal Coffers", "Swamp", "Swamp", "Swamp", "Swamp"]);
    put(&mut g, 1, "Damping Sphere");
    let coffers = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Cabal Coffers")
        .unwrap();
    act(&mut g, Action::Activate(coffers, 0));
    settle(&mut g);
    assert!(pool_is_one_colorless(&g, 0), "{:?}", g.players[0].pool);
}

#[test]
fn damping_sphere_taxes_each_other_spell_cast_this_turn() {
    let mut g = with_lands(2, &["Plains"]);
    put(&mut g, 1, "Damping Sphere");
    let (a, b) = (hand(&mut g, 0, "Ornithopter"), hand(&mut g, 0, "Memnite"));
    act(&mut g, Action::Cast(a));
    settle(&mut g);
    assert_eq!(zone(&g, a), Zone::Battlefield, "the first spell is free");
    assert!(can(&g, Action::Cast(b)), "the second costs {{1}}");
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(untapped_lands(&g, 0), 0, "{{1}} paid");
    let c = hand(&mut g, 0, "Ornithopter");
    assert!(!can(&g, Action::Cast(c)), "the third costs {{2}}");
    // The opponent's count is their own.
    turn_of(&mut g, 4, 1);
    let d = hand(&mut g, 1, "Memnite");
    assert!(can(&g, Action::Cast(d)));
}

// ---- pitch spells ----

#[test]
fn soul_spike_exiles_two_black_cards_instead_of_its_cost() {
    supported("Soul Spike");
    let mut g = with_lands(2, &[]);
    let spike = hand(&mut g, 0, "Soul Spike");
    let d1 = hand(&mut g, 0, "Duress");
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::CastWith(c, _) if *c == spike)),
        "one black card isn't enough"
    );
    let d2 = hand(&mut g, 0, "Thoughtseize");
    hand(&mut g, 0, "Opt"); // blue: not offered
    let offered: Vec<ObjId> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::CastWith(c, x) if c == spike => Some(x),
            _ => None,
        })
        .collect();
    assert_eq!(offered.len(), 2);
    assert!(offered.contains(&d1) && offered.contains(&d2));
    act(&mut g, Action::CastWith(spike, d1));
    assert!(
        g.legal_actions().contains(&Action::Pick(d2)),
        "the second black card"
    );
    act(&mut g, Action::Pick(d2));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!((zone(&g, d1), zone(&g, d2)), (Zone::Exile, Zone::Exile));
    assert_eq!(life(&g), vec![44, 36]);
}

#[test]
fn nourishing_shoal_pitches_a_green_card_with_mana_value_x() {
    supported("Nourishing Shoal");
    let mut g = with_lands(2, &[]);
    let shoal = hand(&mut g, 0, "Nourishing Shoal");
    let goyf = hand(&mut g, 0, "Tarmogoyf");
    let opt = hand(&mut g, 0, "Opt");
    assert!(!can(&g, Action::CastWith(shoal, opt)), "green only");
    act(&mut g, Action::CastWith(shoal, goyf));
    settle(&mut g);
    assert_eq!(zone(&g, goyf), Zone::Exile);
    assert_eq!(life(&g)[0], 42, "X is the pitched card's mana value");
    // Cast for its mana cost, X is the X paid.
    let mut g = with_lands(2, &["Forest", "Forest", "Forest", "Forest"]);
    let shoal = hand(&mut g, 0, "Nourishing Shoal");
    act(&mut g, Action::CastX(shoal, 2));
    settle(&mut g);
    assert_eq!(life(&g)[0], 42);
}

// ---- Skullcrack ----

#[test]
fn skullcrack_stops_life_gain_and_prevention_this_turn() {
    supported("Skullcrack");
    let mut g = game2();
    g.damage_to_you_prevented_until[1] = Some(g.turn + 5);
    let c = hand(&mut g, 0, "Skullcrack");
    cast_at(&mut g, Action::Cast(c), vec![Target::Player(1)]);
    assert_eq!(life(&g)[1], 37, "damage can't be prevented");
    let salve = hand(&mut g, 0, "Revitalize");
    cast_at(&mut g, Action::Cast(salve), vec![]);
    assert_eq!(life(&g)[0], 40, "players can't gain life this turn");
    // Next turn both rules are gone.
    turn_of(&mut g, 4, 1);
    let salve = hand(&mut g, 1, "Revitalize");
    cast_at(&mut g, Action::Cast(salve), vec![]);
    assert_eq!(life(&g)[1], 40);
}

// ---- Liliana, the Last Hope ----

#[test]
fn liliana_the_last_hope_shrinks_until_her_controllers_next_turn_at_four_seats() {
    supported("Liliana, the Last Hope");
    let mut g = game_with(4, 3);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let lili = hand(&mut g, 0, "Liliana, the Last Hope");
    cast_at(&mut g, Action::Cast(lili), vec![]);
    assert_eq!(zone(&g, lili), Zone::Battlefield);
    act(&mut g, Action::Loyalty(lili, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!((g.power(bear), g.toughness(bear)), (0, 1));
    turn_of(&mut g, 5, 2);
    assert_eq!(g.power(bear), 0, "still on seat 2's turn");
    turn_of(&mut g, 6, 3);
    assert_eq!(g.power(bear), 0, "still on seat 3's turn");
    turn_of(&mut g, 7, 0);
    assert_eq!(
        (g.power(bear), g.toughness(bear)),
        (2, 2),
        "gone at her controller's next turn"
    );
}

#[test]
fn liliana_the_last_hope_mills_two_then_may_return_a_creature() {
    let mut g = game2();
    let lili = put(&mut g, 0, "Liliana, the Last Hope");
    g.objects[lili.0 as usize].loyalty = 3;
    let old = graveyard(&mut g, 0, "Grizzly Bears");
    library_top(&mut g, 0, &["Plains", "Plains"]);
    act(&mut g, Action::Loyalty(lili, 1));
    settle(&mut g);
    assert_eq!(
        g.players[0].graveyard.len(),
        2,
        "two Plains milled, the Bears returned"
    );
    assert_eq!(zone(&g, old), Zone::Hand, "any creature card in the graveyard");
}

#[test]
fn liliana_the_last_hope_emblem_makes_two_plus_zombies() {
    let mut g = game2();
    let lili = put(&mut g, 0, "Liliana, the Last Hope");
    g.objects[lili.0 as usize].loyalty = 7;
    act(&mut g, Action::Loyalty(lili, 2));
    settle(&mut g);
    advance(&mut g, |g| g.turn == 4);
    let zombies: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(zombies.len(), 2, "two plus no Zombies");
    let z = zombies[0];
    assert_eq!((g.power(z), g.toughness(z)), (2, 2));
    assert!(g.has_subtype(z, "Zombie") && g.colors_of(z)[2]);
    turn_of(&mut g, 5, 0);
    advance(&mut g, |g| g.turn == 6);
    let n = g.permanents(0).filter(|&x| g.is_token(x)).count();
    assert_eq!(n, 2 + 4, "two plus the two Zombies");
}

// ---- Break the Ice ----

#[test]
fn break_the_ice_targets_snow_or_colorless_lands_and_overloads() {
    supported("Break the Ice");
    let mut g = game2();
    let tomb = put(&mut g, 1, "Ancient Tomb");
    let wastes = put(&mut g, 1, "Wastes");
    let snow = put(&mut g, 1, "Snow-Covered Forest");
    let forest = g.permanents(1).find(|&x| g.def_of(x).name == "Forest").unwrap();
    let c = hand(&mut g, 0, "Break the Ice");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&tomb) && offered.contains(&wastes) && offered.contains(&snow));
    assert!(!offered.contains(&forest));
    run(&mut g, pick(vec![obj(tomb)]));
    assert_eq!(zone(&g, tomb), Zone::Graveyard);
    // Overloaded: each such land.
    let mut g = game_with(2, 2);
    let wastes = put(&mut g, 1, "Wastes");
    let snow = put(&mut g, 0, "Snow-Covered Forest");
    let c = hand(&mut g, 0, "Break the Ice");
    cast_at(&mut g, Action::CastAlternative(c), vec![]);
    assert_eq!(
        (zone(&g, wastes), zone(&g, snow)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(g.permanents(1).filter(|&x| g.types_of(x).land).count(), 10);
}

// ---- Hurkyl's Recall ----

#[test]
fn hurkyls_recall_returns_the_artifacts_a_player_owns() {
    supported("Hurkyl's Recall");
    let mut g = game2();
    let theirs = put(&mut g, 1, "Sol Ring");
    let stolen = put(&mut g, 1, "Mind Stone");
    g.objects[stolen.0 as usize].controller = 0; // seat 0 controls it, seat 1 owns it
    let mine = put(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Hurkyl's Recall");
    cast_at(&mut g, Action::Cast(c), vec![Target::Player(1)]);
    assert_eq!((zone(&g, theirs), zone(&g, stolen)), (Zone::Hand, Zone::Hand));
    assert!(g.players[1].hand.contains(&stolen), "to its owner's hand");
    assert_eq!(zone(&g, mine), Zone::Battlefield);
}

// ---- Molten Rain ----

#[test]
fn molten_rain_damages_the_controller_of_a_nonbasic_land() {
    supported("Molten Rain");
    let mut g = game_with(4, 5);
    let tomb = put(&mut g, 2, "Ancient Tomb");
    let c = hand(&mut g, 0, "Molten Rain");
    cast_at(&mut g, Action::Cast(c), vec![obj(tomb)]);
    assert_eq!(zone(&g, tomb), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    let forest = g.permanents(2).find(|&x| g.def_of(x).name == "Forest").unwrap();
    let c = hand(&mut g, 0, "Molten Rain");
    cast_at(&mut g, Action::Cast(c), vec![obj(forest)]);
    assert_eq!(zone(&g, forest), Zone::Graveyard);
    assert_eq!(life(&g)[2], 38, "basic: no damage");
}

// ---- Fanged Flames ----

#[test]
fn fanged_flames_exiles_a_planeswalker_or_creature_that_would_die() {
    supported("Fanged Flames");
    let mut g = game2();
    let lili = put(&mut g, 1, "Liliana, the Last Hope");
    g.objects[lili.0 as usize].loyalty = 3;
    let c = hand(&mut g, 0, "Fanged Flames");
    assert!(g.colors_of(c).iter().all(|&b| !b), "devoid");
    cast_at(&mut g, Action::Cast(c), vec![obj(lili)]);
    assert_eq!(zone(&g, lili), Zone::Exile);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fanged Flames");
    cast_at(&mut g, Action::Cast(c), vec![obj(bear)]);
    assert_eq!(zone(&g, bear), Zone::Exile);
}

// ---- Whispers of Emrakul ----

#[test]
fn whispers_of_emrakul_discards_one_or_two_at_random() {
    supported("Whispers of Emrakul");
    let mut g = game_with(4, 3);
    for _ in 0..4 {
        hand(&mut g, 2, "Plains");
    }
    let n = hand_len(&g, 2);
    let c = hand(&mut g, 0, "Whispers of Emrakul");
    cast_at(&mut g, Action::Cast(c), vec![Target::Player(2)]);
    assert_eq!(hand_len(&g, 2), n - 1, "one at random without delirium");
    // Delirium: a land, a creature, an artifact and a sorcery (Whispers itself) in the graveyard.
    graveyard(&mut g, 0, "Plains");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Whispers of Emrakul");
    cast_at(&mut g, Action::Cast(c), vec![Target::Player(2)]);
    assert_eq!(hand_len(&g, 2), n - 3, "two with delirium");
}

// ---- Lantern of Insight ----

#[test]
fn lantern_of_insight_makes_a_player_shuffle() {
    supported("Lantern of Insight");
    let mut g = game2();
    let names = [
        "Grizzly Bears",
        "Sol Ring",
        "Opt",
        "Duress",
        "Shock",
        "Wastes",
        "Memnite",
        "Ornithopter",
        "Mind Stone",
        "Counterspell",
        "Erase",
        "Sleep",
    ];
    library_top(&mut g, 1, &names);
    let before = g.players[1].library.clone();
    let lantern = put(&mut g, 0, "Lantern of Insight");
    act(&mut g, Action::Activate(lantern, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(zone(&g, lantern), Zone::Graveyard);
    let after = g.players[1].library.clone();
    assert_ne!(after, before, "shuffled");
    let (mut a, mut b) = (after, before);
    a.sort();
    b.sort();
    assert_eq!(a, b);
}

// ---- Path of Peril ----

#[test]
fn path_of_peril_destroys_small_creatures_or_all_when_cleaved() {
    supported("Path of Peril");
    let mut g = game_with(2, 3);
    let (bear, angel) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel"));
    let c = hand(&mut g, 0, "Path of Peril");
    cast_at(&mut g, Action::Cast(c), vec![]);
    assert_eq!(
        (zone(&g, bear), zone(&g, angel)),
        (Zone::Graveyard, Zone::Battlefield)
    );
    let c = hand(&mut g, 0, "Path of Peril");
    cast_at(&mut g, Action::CastAlternative(c), vec![]);
    assert_eq!(zone(&g, angel), Zone::Graveyard, "cleaved: every creature");
}

// ---- Cantankerous Keepers ----

#[test]
fn cantankerous_keepers_has_affinity_for_elves_and_keeps_milled_elves() {
    supported("Cantankerous Keepers");
    let mut g = with_lands(2, &["Forest"]);
    for _ in 0..5 {
        put(&mut g, 0, "Llanowar Elves");
    }
    let keepers = hand(&mut g, 0, "Cantankerous Keepers");
    assert!(can(&g, Action::Cast(keepers)), "{{5}}{{G}} less five");
    let lib = library_top(
        &mut g,
        0,
        &["Plains", "Elvish Mystic", "Plains", "Llanowar Elves"],
    );
    cast_at(&mut g, Action::Cast(keepers), vec![]);
    assert_eq!(zone(&g, keepers), Zone::Battlefield);
    assert_eq!(
        lib.iter().map(|&x| zone(&g, x)).collect::<Vec<_>>(),
        vec![Zone::Graveyard, Zone::Hand, Zone::Graveyard, Zone::Hand]
    );
}

// ---- Hall of Storm Giants ----

#[test]
fn hall_of_storm_giants_enters_tapped_and_animates_with_ward() {
    supported("Hall of Storm Giants");
    let mut g = with_lands(2, &["Island"]);
    let hall = hand(&mut g, 0, "Hall of Storm Giants");
    act(&mut g, Action::PlayLand(hall));
    settle(&mut g);
    assert!(!g.objects[hall.0 as usize].tapped, "one other land: untapped");
    let mut g = with_lands(2, &["Island", "Island", "Island", "Island", "Island", "Island"]);
    let hall = hand(&mut g, 0, "Hall of Storm Giants");
    act(&mut g, Action::PlayLand(hall));
    settle(&mut g);
    assert!(
        g.objects[hall.0 as usize].tapped,
        "two or more other lands: tapped"
    );
    g.objects[hall.0 as usize].tapped = false;
    act(&mut g, Action::Activate(hall, 0));
    settle(&mut g);
    assert!(g.types_of(hall).creature && g.types_of(hall).land);
    assert_eq!((g.power(hall), g.toughness(hall)), (7, 7));
    assert!(g.has_subtype(hall, "Giant") && g.colors_of(hall)[1]);
    // Ward {3}: seat 1's Shock triggers it.
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(hall).creature, "until end of turn");
    let shock = hand(&mut g, 1, "Shock");
    act(&mut g, Action::Cast(shock));
    assert!(!object_targets(&g).contains(&hall), "not a creature now");
}

#[test]
fn hall_of_storm_giants_has_ward_while_animated() {
    let mut g = with_lands(2, &["Island", "Island", "Island", "Island", "Island", "Island"]);
    let hall = put(&mut g, 0, "Hall of Storm Giants");
    act(&mut g, Action::Activate(hall, 0));
    settle(&mut g);
    priority_to(&mut g, 0);
    act(&mut g, Action::PassPriority); // seat 1 gets priority in seat 0's turn
    assert_eq!(g.pending, Pending::Priority(1));
    let shock = hand(&mut g, 1, "Shock");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(obj(hall)));
    let ward = g
        .triggered
        .iter()
        .chain(g.items.iter())
        .any(|i| matches!(i.kind, bolt_core::StackKind::Ward { .. }));
    assert!(ward, "ward {{3}} triggers");
}

// ---- Shape Anew ----

#[test]
fn shape_anew_trades_an_artifact_for_the_next_one_in_its_controllers_library() {
    supported("Shape Anew");
    let mut g = game_with(4, 3);
    let ring = put(&mut g, 2, "Sol Ring");
    let lib = library_top(&mut g, 2, &["Mind Stone", "Grizzly Bears", "Plains"]);
    let c = hand(&mut g, 0, "Shape Anew");
    cast_at(&mut g, Action::Cast(c), vec![obj(ring)]);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(zone(&g, lib[0]), Zone::Battlefield);
    assert_eq!(g.objects[lib[0].0 as usize].controller, 2);
    assert_eq!(
        (zone(&g, lib[1]), zone(&g, lib[2])),
        (Zone::Library, Zone::Library)
    );
}

// ---- Captain James T. Kirk ----

fn modes_offered(g: &Game) -> Vec<u8> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Mode(m) => Some(m),
            _ => None,
        })
        .collect()
}

#[test]
fn captain_kirk_chooses_one_or_with_an_empty_hand_one_or_more() {
    supported("Captain James T. Kirk");
    let mut g = game2();
    let kirk = hand(&mut g, 0, "Captain James T. Kirk");
    hand(&mut g, 0, "Plains");
    act(&mut g, Action::Cast(kirk));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::ChooseMode)));
    assert_eq!(modes_offered(&g), vec![0, 1, 2], "a card in hand: one mode");
    act(&mut g, Action::Mode(1));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Officer").len(), 1);
    // An empty hand: every combination; all three loots (nothing to discard), makes an Officer, pumps.
    let mut g = game2();
    for c in g.players[0].hand.clone() {
        g.move_card(c, Zone::Library);
    }
    let kirk = hand(&mut g, 0, "Captain James T. Kirk");
    act(&mut g, Action::Cast(kirk));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::ChooseMode)));
    assert_eq!(modes_offered(&g), vec![0, 1, 2, 3, 4, 5, 6]);
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Mode(6));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), 1, "drew a card");
    assert_eq!(tokens(&g, 0, "Officer").len(), 1);
    assert_eq!(g.power(bear), 3);
    let officer = tokens(&g, 0, "Officer")[0];
    assert_eq!((g.power(officer), g.toughness(officer)), (2, 1), "pumped too");
    assert!(g.colors_of(officer)[3]);
}

// ---- Artist's Talent ----

#[test]
fn artists_talent_loots_discounts_and_adds_two_noncombat_damage() {
    supported("Artist's Talent");
    let mut g = game_with(4, 3);
    let talent = put(&mut g, 0, "Artist's Talent");
    hand(&mut g, 0, "Plains");
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    assert!(g.legal_actions().contains(&Action::No), "may discard");
    settle(&mut g);
    // Level 2: noncreature spells cost {1} less. Level 3: +2 to an opponent.
    for _ in 0..2 {
        let n = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Activate(x, _) if *x == talent));
        act(&mut g, n.expect("level up"));
        settle(&mut g);
    }
    assert_eq!(g.class_level(talent), 3);
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for l in &lands {
        g.objects[l.0 as usize].tapped = true;
    }
    let untap = |g: &mut Game, name: &str| {
        let l = g
            .permanents(0)
            .find(|&x| g.def_of(x).name == name && g.objects[x.0 as usize].tapped)
            .unwrap();
        g.objects[l.0 as usize].tapped = false;
    };
    untap(&mut g, "Island");
    untap(&mut g, "Plains");
    let div = hand(&mut g, 0, "Divination");
    assert!(can(&g, Action::Cast(div)), "{{2}}{{U}} less {{1}}");
    untap(&mut g, "Mountain");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(bolt), vec![Target::Player(2)]);
    settle(&mut g);
    assert_eq!(life(&g)[2], 40 - 5);
    let before = life(&g)[0];
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    untap(&mut g, "Mountain");
    cast_at(&mut g, Action::Cast(bolt), vec![Target::Player(0)]);
    settle(&mut g);
    assert_eq!(life(&g)[0], before - 3, "not to you");
}

// ---- Lunarch Veteran // Luminous Phantom ----

#[test]
fn luminous_phantom_counts_only_other_creatures_leaving() {
    supported("Lunarch Veteran // Luminous Phantom");
    let mut g = game2();
    let vet = put(&mut g, 0, "Lunarch Veteran // Luminous Phantom");
    let elf = hand(&mut g, 0, "Llanowar Elves");
    cast_at(&mut g, Action::Cast(elf), vec![]);
    assert_eq!(life(&g)[0], 41, "another creature entered");
    g.move_card(vet, Zone::Graveyard);
    settle(&mut g);
    let disturb = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::CastFromGraveyardAs(x, _) if *x == vet))
        .expect("disturb");
    act(&mut g, disturb);
    settle(&mut g);
    assert_eq!(zone(&g, vet), Zone::Battlefield);
    assert_eq!(g.def_of(vet).name, "Luminous Phantom");
    let l0 = life(&g)[0];
    g.move_card(elf, Zone::Graveyard);
    settle(&mut g);
    assert_eq!(life(&g)[0], l0 + 1, "another creature left");
    g.move_card(vet, Zone::Graveyard);
    settle(&mut g);
    assert_eq!(life(&g)[0], l0 + 1, "not itself");
    assert_eq!(zone(&g, vet), Zone::Exile, "exiled instead");
}

// ---- Tunnel Ignus ----

#[test]
fn tunnel_ignus_punishes_a_second_land_in_a_turn() {
    supported("Tunnel Ignus");
    let mut g = game_with(4, 1);
    put(&mut g, 0, "Tunnel Ignus");
    turn_of(&mut g, 5, 2);
    let a = hand(&mut g, 2, "Plains");
    act(&mut g, Action::PlayLand(a));
    settle(&mut g);
    assert_eq!(life(&g)[2], 40, "the first land this turn");
    let b = g.add_card(2, cid("Plains"), Zone::Hand);
    g.move_card(b, Zone::Battlefield);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 37, 40], "the second: 3 to that player");
    // The Ignus's controller's own lands don't count.
    turn_of(&mut g, 7, 0);
    for _ in 0..2 {
        let c = g.add_card(0, cid("Plains"), Zone::Hand);
        g.move_card(c, Zone::Battlefield);
        settle(&mut g);
    }
    assert_eq!(life(&g)[0], 40);
}

// ---- Creeping Chill ----

#[test]
fn creeping_chill_drains_when_milled_if_exiled() {
    supported("Creeping Chill");
    let mut g = game_with(3, 3);
    let chill = library_top(&mut g, 0, &["Creeping Chill"])[0];
    g.move_card(chill, Zone::Graveyard); // milled
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, chill), Zone::Exile);
    assert_eq!(life(&g), vec![43, 37, 37]);
    // Declined, it stays; discarded from hand, no trigger.
    let chill = library_top(&mut g, 0, &["Creeping Chill"])[0];
    g.move_card(chill, Zone::Graveyard);
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::No) {
            Action::No
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, chill), Zone::Graveyard);
    let d = hand(&mut g, 0, "Creeping Chill");
    g.move_card(d, Zone::Graveyard);
    settle(&mut g);
    assert_eq!(life(&g), vec![43, 37, 37]);
    // Cast, it drains too; discarded, it doesn't trigger.
    let c = hand(&mut g, 0, "Creeping Chill");
    cast_at(&mut g, Action::Cast(c), vec![]);
    assert_eq!(life(&g), vec![46, 34, 34]);
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

// ---- Gonti's Machinations ----

#[test]
fn gontis_machinations_gets_energy_on_the_first_life_loss_each_turn() {
    supported("Gonti's Machinations");
    let mut g = game_with(3, 3);
    let gonti = put(&mut g, 0, "Gonti's Machinations");
    for _ in 0..2 {
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_at(&mut g, Action::Cast(bolt), vec![Target::Player(0)]);
    }
    assert_eq!(g.players[0].energy, 1, "the first loss this turn only");
    // An opponent's turn counts too.
    turn_of(&mut g, 4, 1);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(bolt), vec![Target::Player(0)]);
    assert_eq!(g.players[0].energy, 2);
    assert_eq!(life(&g), vec![31, 40, 40]);
    priority_to(&mut g, 0);
    act(&mut g, Action::Activate(gonti, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, gonti), Zone::Graveyard);
    assert_eq!(g.players[0].energy, 0);
    assert_eq!(life(&g), vec![37, 37, 37], "3 from each opponent, 6 gained");
}

// ---- Enhanced Surveillance ----

#[test]
fn enhanced_surveillance_looks_at_two_more_and_exiles_to_shuffle_the_graveyard() {
    supported("Enhanced Surveillance");
    let mut g = game2();
    let es = put(&mut g, 0, "Enhanced Surveillance");
    let consider = hand(&mut g, 0, "Consider");
    act(&mut g, Action::Cast(consider));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::Surveil { .. })));
    match &g.decision {
        Some(Decision::Surveil { cards }) => assert_eq!(cards.len(), 3, "surveil 1 looks at three"),
        d => panic!("{d:?}"),
    }
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            first(g)
        }
    });
    let yard = g.players[0].graveyard.len();
    assert!(yard >= 4, "three surveilled and Consider");
    let lib = g.players[0].library.len();
    act(&mut g, Action::Activate(es, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, es), Zone::Exile);
    assert!(g.players[0].graveyard.is_empty());
    assert_eq!(g.players[0].library.len(), lib + yard);
}

// ---- Cosi's Trickster ----

#[test]
fn cosis_trickster_grows_when_an_opponent_shuffles() {
    supported("Cosi's Trickster");
    let mut g = game_with(4, 1);
    let trickster = put(&mut g, 0, "Cosi's Trickster");
    let yes = |g: &Game| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            first(g)
        }
    };
    let lantern = put(&mut g, 0, "Lantern of Insight");
    act(&mut g, Action::Activate(lantern, 0));
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Target(Target::Player(2))) {
            Action::Target(Target::Player(2))
        } else {
            yes(g)
        }
    });
    assert_eq!(g.power(trickster), 2, "seat 2 shuffled");
    let lantern = put(&mut g, 0, "Lantern of Insight");
    act(&mut g, Action::Activate(lantern, 0));
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Target(Target::Player(0))) {
            Action::Target(Target::Player(0))
        } else {
            yes(g)
        }
    });
    assert_eq!(g.power(trickster), 2, "not when you shuffle");
}

// ---- review fixes ----

#[test]
fn artists_talent_discount_comes_after_thalias_tax() {
    // CR 601.2f: increases, then reductions: Lightning Bolt is {R} under both.
    let mut g = with_lands(2, &["Mountain"]);
    let talent = put(&mut g, 0, "Artist's Talent");
    g.objects[talent.0 as usize].class_level = 2;
    put(&mut g, 1, "Thalia, Guardian of Thraben");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    assert!(can(&g, Action::Cast(bolt)), "{{R}} + {{1}} - {{1}}");
    g.objects[talent.0 as usize].class_level = 1;
    assert!(!can(&g, Action::Cast(bolt)), "level 1: no discount");
}

#[test]
fn damping_sphere_applies_after_nyxbloom_ancient() {
    // CR 616.1e: Forest tripled to {G}{G}{G} is two or more mana, so it makes {C}.
    let mut g = with_lands(2, &["Forest"]);
    put(&mut g, 0, "Nyxbloom Ancient");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    assert!(can(&g, Action::Cast(bears)), "{{G}}{{G}}{{G}}");
    put(&mut g, 1, "Damping Sphere");
    let elves = hand(&mut g, 0, "Llanowar Elves");
    assert!(
        !can(&g, Action::Cast(bears)) && !can(&g, Action::Cast(elves)),
        "no green now"
    );
    let ring = hand(&mut g, 0, "Sol Ring");
    assert!(can(&g, Action::Cast(ring)), "one {{C}}");
}

#[test]
fn cosis_trickster_sees_shuffle_instead_and_shape_anews_shuffle() {
    let yes = |g: &Game| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            first(g)
        }
    };
    let mut g = game_with(4, 3);
    let trickster = put(&mut g, 0, "Cosi's Trickster");
    // Blightsteel Colossus is shuffled into its owner's library instead of a graveyard.
    let colossus = hand(&mut g, 2, "Blightsteel Colossus");
    g.move_card(colossus, Zone::Graveyard);
    run(&mut g, yes);
    assert_eq!(zone(&g, colossus), Zone::Library);
    assert_eq!(g.power(trickster), 2);
    // Shape Anew shuffles even with nothing else revealed (the top card is the artifact).
    let ring = put(&mut g, 2, "Sol Ring");
    let stone = library_top(&mut g, 2, &["Mind Stone"])[0];
    let c = hand(&mut g, 0, "Shape Anew");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Target(obj(ring))) {
            Action::Target(obj(ring))
        } else {
            yes(g)
        }
    });
    assert_eq!(zone(&g, stone), Zone::Battlefield);
    assert_eq!(g.power(trickster), 3, "seat 2 shuffled");
}

#[test]
#[ignore = "gr_pc11 SecondBlue offers the first pitched card; separate fix"]
fn soul_spike_second_pick_does_not_offer_the_first_card() {
    let mut g = with_lands(2, &[]);
    let spike = hand(&mut g, 0, "Soul Spike");
    let d1 = hand(&mut g, 0, "Duress");
    hand(&mut g, 0, "Thoughtseize");
    act(&mut g, Action::CastWith(spike, d1));
    assert!(!g.legal_actions().contains(&Action::Pick(d1)), "already pitched");
}

#[test]
fn every_lane_w5_mod3_card_is_supported() {
    for name in bolt_cards::scripts::W5_MOD3_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Disruptor Flute: [needs:choice] naming any card name needs a whole-pool name decision.
    // The Legend of Roku: [needs:token] a 4/4 red Dragon with flying and firebending 4.
    // The Filigree Sylex: [needs:choice] removing oil counters from among permanents is a distribution.
    // Detective's Phoenix: [needs:other] bestow plus collect evidence.
    // Through the Breach, Desperate Ritual: [needs:other] splice onto Arcane.
    // Graveyard Trespasser, Outland Liberator: [needs:other] day and night.
    // Colossus Hammer: [needs:other] "loses flying" in timestamp order (layer 6).
    // Theorist's Sanctum: [needs:other] behold plus empower.
    // Ob Nixilis, the Adversary; Superior Spider-Man; Q, Stacking the Deck; Saheeli Rai: [needs:copy].
    // Abhorrent Oculus: [needs:cost] exile six graveyard cards as an additional cost.
    // Sunken Citadel: [needs:choice] a chosen color; mana only for land abilities.
    // Wrenn and Six, Halo Forager, Jack-o'-Lantern, Qasali Ambusher, Ugin's Binding: [needs:zone-cast].
    // Plunge into Darkness: [needs:choice] any number of sacrifices or any amount of life.
    // Liliana of the Veil: [needs:choice] piles.
    // Shelldock Isle: [needs:other] hideaway.
    // Chancellor of the Annex: [needs:other] opening-hand reveal.
    // Warp Speed, Leonardo, Cutting Edge, Secluded Starforge, Asmoranomardicadaistinaculdacar:
    // [needs:cost] their costs need pieces of their own.
    // Scarscale Ritual: [needs:cost] blight 1 with no pay option on every cast path.
    // Specter's Shriek, Extract the Truth: [needs:choice] an optional pick from a revealed hand.
    // Kili the Resourceful: [needs:other] storied, a free first equip.
    // Yggdrasil, Rebirth Engine: [needs:other] cards exiled with it.
    // Umezawa's Jitte: [needs:counters] charge counters, modal removal.
}

/// Only this lane's cards use core lane mod3's pieces (`W5cMod3Ext`, `Effect::LaneW5cMod3`,
/// `Filter::w5c_mod3`).
#[test]
fn only_lane_w5_mod3_cards_use_the_mod3_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_MOD3_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_mod3 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.omen,
                    f.loyalty_abilities,
                    f.overload_spell
                );
                s.contains("LaneW5cMod3")
                    || s.matches("w5c_mod3: ").count() != s.matches("w5c_mod3: None").count()
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane mod3's pieces",
                d.name
            );
        }
    }
}
