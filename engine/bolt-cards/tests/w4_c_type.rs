//! Cards push 4, core lane type. Scripts in src/scripts/w4_c_type.rs. Helpers copied from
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
    // Its printed loyalty (`add_card` puts no counters on it).
    g.objects[id.0 as usize].loyalty = match name {
        "Liliana, Death's Majesty" => 5,
        "Oko, Thief of Crowns" => 4,
        _ => 0,
    };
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

const TREASURE: &str = "Treasure";

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

/// Puts `name` into `p`'s hand, casts it at `target` and resolves everything.
fn zap(g: &mut Game, p: usize, name: &str, target: Target) {
    let c = hand(g, p, name);
    cast_with(g, c, pick(vec![target]));
}

/// Activates and resolves everything, with the first target offered of `want`.
fn activate(g: &mut Game, x: ObjId, n: usize, want: Vec<Target>) {
    act(g, Action::Activate(x, n));
    run(g, pick(want));
}

/// Plays a land from `p`'s hand and resolves what it triggers with `f`.
fn land_drop(g: &mut Game, p: usize, f: impl FnMut(&Game) -> Action) {
    let l = hand(g, p, "Forest");
    act(g, Action::PlayLand(l));
    run(g, f);
}

fn token(g: &mut Game, p: usize, def_name: &str) -> ObjId {
    let def = set("CMD")
        .unwrap()
        .defs
        .iter()
        .position(|d| d.token && d.name == def_name)
        .unwrap_or_else(|| panic!("no {def_name} token"));
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

const WHITE: [bool; 5] = [true, false, false, false, false];
const BLUE: [bool; 5] = [false, true, false, false, false];
const BLACK: [bool; 5] = [false, false, true, false, false];
const RED: [bool; 5] = [false, false, false, true, false];
const GREEN: [bool; 5] = [false, false, false, false, true];

#[test]
fn every_script_matches_its_card_text() {
    for &name in bolt_cards::scripts::W4_C_TYPE_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- the Wisps

#[test]
fn aphotic_wisps() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let n = g.players[0].hand.len();
    zap(&mut g, 0, "Aphotic Wisps", obj(elf));
    assert_eq!(g.colors_of(elf), BLACK, "black, and not green too");
    assert!(g.keywords(elf).has(Keywords::FEAR));
    assert_eq!(g.players[0].hand.len(), n + 1, "drew a card");
    // The newest color counts (CR 613.7).
    zap(&mut g, 0, "Crimson Wisps", obj(elf));
    assert_eq!(g.colors_of(elf), RED);
    assert!(
        g.keywords(elf).has(Keywords::FEAR.with(Keywords::HASTE)),
        "still has fear"
    );
    turn_of(&mut g, 4, 1);
    assert_eq!(g.colors_of(elf), GREEN);
    assert!(!g.keywords(elf).has(Keywords::FEAR));
}

#[test]
fn crimson_wisps() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let turn = g.turn;
    g.objects[elf.0 as usize].since_turn = turn;
    assert!(!g.legal_actions().contains(&Action::TapForMana(elf, 4)));
    let n = g.players[0].hand.len();
    zap(&mut g, 0, "Crimson Wisps", obj(elf));
    assert_eq!(g.colors_of(elf), RED);
    assert!(g.keywords(elf).has(Keywords::HASTE));
    assert_eq!(g.players[0].hand.len(), n + 1);
    // With haste it can attack the turn it came.
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    assert!(g.legal_actions().contains(&Action::Attack(elf)));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.colors_of(elf), GREEN);
    assert!(!g.keywords(elf).has(Keywords::HASTE));
}

// ---------------------------------------------------------------- Galion

fn galion_attacks(g: &mut Game, galion: ObjId, target: Option<ObjId>) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, Action::Attack(galion));
    act(g, Action::FinishAttacks);
    let mut asked = false;
    run(g, |g| {
        asked = true;
        assert!(!object_targets(g).contains(&galion), "another creature");
        match target {
            Some(t) => Action::Target(obj(t)),
            None => Action::No,
        }
    });
    assert!(asked);
}

#[test]
fn galion_elvenkings_butler() {
    let mut g = game2();
    let galion = put(&mut g, 0, "Galion, Elvenking's Butler");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    g.objects[galion.0 as usize].counters = 2;
    g.objects[elf.0 as usize].counters = 1;
    zap(&mut g, 0, "Giant Growth", obj(galion)); // 4/4, +2 counters, +3/+3: 9/9
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(galion));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(object_targets(&g), vec![elf], "not Galion, not {theirs:?}");
    run(&mut g, pick(vec![obj(elf)]));
    assert_eq!(pt(&g, elf), (10, 10), "base 9/9, and its counter");
    // Worked out once (CR 608.2h): Galion growing more changes nothing.
    g.objects[galion.0 as usize].counters += 5;
    assert_eq!(pt(&g, elf), (10, 10));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, elf), (2, 2));
}

#[test]
fn galion_may_choose_nothing_and_a_gone_galion_is_remembered() {
    let mut g = game2();
    let galion = put(&mut g, 0, "Galion, Elvenking's Butler");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let mut h = g.clone();
    galion_attacks(&mut h, galion, None);
    assert_eq!(pt(&h, elf), (1, 1));
    // Destroyed with the trigger on the stack: its last power and toughness (CR 608.2h).
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(galion));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(obj(elf)));
    let blade = hand(&mut g, 0, "Doom Blade");
    act(&mut g, Action::Cast(blade));
    run(&mut g, pick(vec![obj(galion)]));
    assert_eq!(g.obj(galion).zone, Zone::Graveyard);
    assert_eq!(pt(&g, elf), (4, 4));
}

// ---------------------------------------------------------------- Tangletrove Kelp

#[test]
fn tangletrove_kelp() {
    let mut g = game2();
    let kelp = put(&mut g, 0, "Tangletrove Kelp");
    let clue = token(&mut g, 0, "Clue");
    let theirs = token(&mut g, 1, "Clue");
    let food = token(&mut g, 0, TREASURE);
    assert!(!g.types_of(clue).creature);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let t = g.types_of(clue);
    assert!(t.creature && t.artifact);
    assert!(g.has_subtype(clue, "Plant") && g.has_subtype(clue, "Clue"));
    assert_eq!(pt(&g, clue), (6, 6));
    assert_eq!(pt(&g, kelp), (6, 6));
    assert!(!g.types_of(theirs).creature && !g.types_of(food).creature);
    assert!(g.legal_actions().contains(&Action::Attack(clue)));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(clue).creature);
    assert!(!g.has_subtype(clue, "Plant"));
}

#[test]
fn tangletrove_kelp_is_a_clue_with_ward() {
    let mut g = game2();
    let kelp = put(&mut g, 0, "Tangletrove Kelp");
    let n = g.players[0].hand.len();
    activate(&mut g, kelp, 0, vec![]);
    assert_eq!(g.obj(kelp).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), n + 1);
    assert_eq!(g.def_of(kelp).ward.map(|w| w.mana_value()), Some(2), "ward {{2}}");
}

#[test]
fn tangletrove_kelp_works_in_each_players_combat() {
    let mut g = multi(4);
    put(&mut g, 0, "Tangletrove Kelp");
    let clue = token(&mut g, 0, "Clue");
    turn_of(&mut g, 5, 2);
    assert!(!g.types_of(clue).creature);
    advance(&mut g, |g| {
        g.step == Step::DeclareAttackers || g.step == Step::EndCombat
    });
    assert_eq!(g.active, 2);
    assert!(g.types_of(clue).creature, "seat 2's combat: it can block");
    assert_eq!(pt(&g, clue), (6, 6));
}

#[test]
fn an_animated_clue_dies_as_a_creature() {
    // CR 603.10a: "whenever a creature dies" sees what it was.
    let mut g = game2();
    put(&mut g, 0, "Tangletrove Kelp");
    put(&mut g, 0, "Blood Artist");
    let clue = token(&mut g, 0, "Clue");
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.items.is_empty() && g.types_of(clue).creature
    });
    let before = life(&g);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![obj(clue), Target::Player(1)]));
    let after = life(&g);
    assert_eq!(after[0], before[0] + 1);
    assert_eq!(after[1], before[1] - 1);
}

// ---------------------------------------------------------------- Amoeboid Changeling

#[test]
fn amoeboid_changeling() {
    let mut g = game2();
    let a = put(&mut g, 0, "Amoeboid Changeling");
    let b = put(&mut g, 0, "Amoeboid Changeling");
    let elf = put(&mut g, 1, "Llanowar Elves");
    assert!(g.has_subtype(a, "Goblin"), "changeling");
    activate(&mut g, a, 0, vec![obj(elf)]);
    assert!(g.has_subtype(elf, "Elf") && g.has_subtype(elf, "Goblin"));
    assert!(!g.has_subtype(elf, "Forest") && !g.has_subtype(elf, "Clue") && !g.has_subtype(elf, "Blood"));
    let mut h = g.clone();
    // The newer effect counts, on the first one and on the printed types.
    activate(&mut g, b, 1, vec![obj(elf)]);
    assert!(!g.has_subtype(elf, "Elf") && !g.has_subtype(elf, "Goblin"));
    // Changeling too: it's a layer 4 effect (CR 613.3), older than the loss.
    activate(&mut h, b, 1, vec![obj(b)]);
    assert!(!h.has_subtype(b, "Shapeshifter") && !h.has_subtype(b, "Goblin"));
    turn_of(&mut g, 4, 1);
    assert!(g.has_subtype(elf, "Elf") && !g.has_subtype(elf, "Goblin"));
}

#[test]
fn a_creature_with_no_types_can_gain_them_again() {
    let mut g = game2();
    let a = put(&mut g, 0, "Amoeboid Changeling");
    let b = put(&mut g, 0, "Amoeboid Changeling");
    let elf = put(&mut g, 1, "Llanowar Elves");
    put(&mut g, 0, "Coat of Arms");
    assert_eq!(pt(&g, elf), (3, 3), "two changelings share its types");
    activate(&mut g, a, 1, vec![obj(elf)]);
    assert_eq!(pt(&g, elf), (1, 1), "no creature types: none shared");
    activate(&mut g, b, 0, vec![obj(elf)]);
    assert_eq!(pt(&g, elf), (3, 3));
}

// ---------------------------------------------------------------- Cactus Preserve

#[test]
fn cactus_preserve() {
    let mut g = game_with(2, 1);
    let land = hand(&mut g, 0, "Cactus Preserve");
    act(&mut g, Action::PlayLand(land));
    assert!(g.obj(land).tapped);
    g.objects[land.0 as usize].tapped = false;
    let made = g
        .mana_sources(0)
        .into_iter()
        .find(|s| s.0 == land)
        .expect("a mana source")
        .1;
    assert_eq!(made.colors, [true; 5], "each basic is there");
    // Player 0's commander, in the command zone.
    let mv = g.def_of(g.commanders[0].unwrap()).cost.mana_value() as i32;
    assert_eq!(mv, 3);
    activate(&mut g, land, 0, vec![]);
    let t = g.types_of(land);
    assert!(t.creature && t.land);
    assert_eq!(pt(&g, land), (mv, mv));
    assert_eq!(g.colors_of(land), GREEN);
    assert!(g.keywords(land).has(Keywords::REACH));
    assert!(g.has_subtype(land, "Plant") && g.has_subtype(land, "Desert"));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(land).creature);
    assert_eq!(g.colors_of(land), [false; 5]);
}

#[test]
fn cactus_preserve_takes_the_greatest_commander() {
    let mut g = game2();
    let land = put(&mut g, 0, "Cactus Preserve");
    let big = put(&mut g, 0, "Liliana, Death's Majesty");
    g.partners[0] = Some(big);
    activate(&mut g, land, 0, vec![]);
    assert_eq!(pt(&g, land), (5, 5));
}

#[test]
fn cactus_preserve_counts_partners_wherever_they_are() {
    // "Your commanders": both, in any zone, and none of anyone else's.
    for (first, second) in [
        ("Llanowar Elves", "Blood Artist"),
        ("Blood Artist", "Llanowar Elves"),
    ] {
        for zone in [Zone::Command, Zone::Graveyard, Zone::Library, Zone::Exile] {
            let mut g = game2();
            let land = put(&mut g, 0, "Cactus Preserve");
            g.commanders[0] = Some(g.add_card(0, cid(first), Zone::Command));
            g.partners[0] = Some(g.add_card(0, cid(second), zone));
            g.commanders[1] = Some(g.add_card(1, cid("Lord of Extinction"), Zone::Command));
            activate(&mut g, land, 0, vec![]);
            assert_eq!(pt(&g, land), (2, 2), "{first} and {second} in {zone:?}");
        }
    }
}

#[test]
fn cactus_preserve_at_four_seats() {
    let mut g = multi(4);
    let own = [
        "Blood Artist",
        "Lord of Extinction",
        "Liliana, Death's Majesty",
        "Llanowar Elves",
    ];
    for (p, name) in own.into_iter().enumerate() {
        g.commanders[p] = Some(g.add_card(p, cid(name), Zone::Command));
    }
    let mine = put(&mut g, 0, "Cactus Preserve");
    let theirs = put(&mut g, 2, "Cactus Preserve");
    activate(&mut g, mine, 0, vec![]);
    assert_eq!(pt(&g, mine), (2, 2), "only its controller's commanders");
    assert!(!g.types_of(theirs).creature);
    // Until end of turn, whoever's turn it is.
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(mine).creature);
}

// ---------------------------------------------------------------- Polymorphist's Jest

#[test]
fn polymorphists_jest() {
    let mut g = game2();
    let archetype = put(&mut g, 1, "Archetype of Imagination");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let mine = put(&mut g, 0, "Llanowar Elves");
    g.objects[elf.0 as usize].counters = 2;
    zap(&mut g, 0, "Giant Growth", obj(elf));
    assert!(g.keywords(elf).has(Keywords::FLYING), "from the Archetype");
    zap(&mut g, 0, "Polymorphist's Jest", Target::Player(1));
    assert_eq!(
        pt(&g, elf),
        (6, 6),
        "1/1, with its counters and Giant Growth (CR 613.4c)"
    );
    assert_eq!(pt(&g, archetype), (1, 1));
    for x in [elf, archetype] {
        assert_eq!(g.colors_of(x), BLUE);
        assert!(g.has_subtype(x, "Frog"));
        assert_eq!(g.keywords(x), Keywords::NONE);
    }
    assert!(!g.has_subtype(elf, "Elf") && !g.has_subtype(elf, "Druid"));
    let t = g.types_of(archetype);
    assert!(t.creature && t.enchantment, "other card types stay (CR 205.1b)");
    assert!(!g.mana_sources(1).iter().any(|s| s.0 == elf), "no mana ability");
    assert_eq!(pt(&g, mine), (1, 1));
    assert!(g.has_subtype(mine, "Elf"));
    // One that enters after isn't affected (CR 611.2c).
    let late = put(&mut g, 1, "Llanowar Elves");
    assert!(g.has_subtype(late, "Elf") && !g.has_subtype(late, "Frog"));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, elf), (3, 3));
    assert!(g.has_subtype(elf, "Elf") && !g.has_subtype(elf, "Frog"));
    assert_eq!(g.colors_of(elf), GREEN);
    assert!(g.keywords(elf).has(Keywords::FLYING));
}

#[test]
fn polymorphists_jest_follows_timestamps() {
    let mut g = game2();
    let elf = put(&mut g, 1, "Llanowar Elves");
    let artist = put(&mut g, 1, "Blood Artist");
    zap(&mut g, 0, "Expedite", obj(elf));
    assert!(g.keywords(elf).has(Keywords::HASTE));
    zap(&mut g, 0, "Polymorphist's Jest", Target::Player(1));
    assert!(
        !g.keywords(elf).has(Keywords::HASTE),
        "given before: lost (CR 613.7)"
    );
    zap(&mut g, 0, "Expedite", obj(elf));
    assert!(g.keywords(elf).has(Keywords::HASTE), "given after: kept");
    zap(&mut g, 0, "Crimson Wisps", obj(elf));
    assert_eq!(g.colors_of(elf), RED);
    // A dying creature that had lost its abilities has no "dies" ability (CR 603.10a).
    let before = life(&g);
    zap(&mut g, 0, "Murder", obj(artist));
    assert_eq!(g.obj(artist).zone, Zone::Graveyard);
    assert_eq!(life(&g), before);
}

#[test]
fn polymorphists_jest_hits_a_star() {
    // CR 613.4a, 613.4b: 1/1 replaces "each equal to".
    let mut g = game2();
    let lord = put(&mut g, 1, "Lord of Extinction");
    let crawler = put(&mut g, 1, "Psychosis Crawler");
    graveyard(&mut g, 0, "Forest");
    hand(&mut g, 1, "Forest");
    assert_eq!(pt(&g, lord), (1, 1));
    graveyard(&mut g, 0, "Forest");
    zap(&mut g, 0, "Polymorphist's Jest", Target::Player(1));
    assert_eq!(pt(&g, lord), (1, 1));
    assert_eq!(pt(&g, crawler), (1, 1));
}

#[test]
fn polymorphists_jest_at_four_seats() {
    let mut g = multi(4);
    let elves: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Llanowar Elves")).collect();
    let card = hand(&mut g, 0, "Polymorphist's Jest");
    act(&mut g, Action::Cast(card));
    for p in 0..4 {
        assert!(g.legal_actions().contains(&Action::Target(Target::Player(p))));
    }
    run(&mut g, pick(vec![Target::Player(2)]));
    for (p, &e) in elves.iter().enumerate() {
        assert_eq!(g.has_subtype(e, "Frog"), p == 2, "seat {p}");
    }
    turn_of(&mut g, 4, 1);
    assert!(!g.has_subtype(elves[2], "Frog"));
}

// ---------------------------------------------------------------- Beorn's Hospitality

#[test]
fn beorns_hospitality() {
    let mut g = game2(); // 25 lands
    let b = put(&mut g, 0, "Beorn's Hospitality");
    let elf = put(&mut g, 0, "Llanowar Elves");
    land_drop(&mut g, 0, pick(vec![obj(elf)]));
    assert_eq!(pt(&g, elf), (2, 2));
    assert!(!g.types_of(b).creature);
    activate(&mut g, b, 0, vec![]);
    let t = g.types_of(b);
    assert!(t.creature && t.enchantment && g.has_subtype(b, "Bear"));
    assert_eq!(pt(&g, b), (26, 26));
    put(&mut g, 0, "Forest");
    put(&mut g, 1, "Forest");
    assert_eq!(pt(&g, b), (27, 27), "counted all the time, its controller's");
    turn_of(&mut g, 5, 0);
    assert_eq!(pt(&g, b), (27, 27), "this effect doesn't end");
    // Losing its abilities takes that one too, and leaves no power or toughness.
    zap(&mut g, 0, "Polymorphist's Jest", Target::Player(0));
    assert_eq!(pt(&g, b), (1, 1));
}

#[test]
fn beorns_hospitality_leaves_and_comes_back_an_enchantment() {
    let mut g = game2();
    let b = put(&mut g, 0, "Beorn's Hospitality");
    activate(&mut g, b, 0, vec![]);
    zap(&mut g, 0, "Unsummon", obj(b));
    assert_eq!(g.obj(b).zone, Zone::Hand);
    cast_with(&mut g, b, first);
    assert!(!g.types_of(b).creature, "a new object (CR 400.7)");
}

// ---------------------------------------------------------------- Tatyova

#[test]
fn tatyova_steward_of_tides() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Tatyova, Steward of Tides");
    land_drop(&mut g, 0, |g| panic!("six lands: {:?}", g.pending));
    let land = named(&g, 0, "Island")[0];
    let theirs = named(&g, 1, "Island")[0];
    // The seventh.
    let seventh = put(&mut g, 0, "Swamp");
    assert!(!g.types_of(seventh).creature);
    turn_of(&mut g, 5, 0);
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert!(object_targets(&g).contains(&l) && !object_targets(&g).contains(&theirs));
    run(&mut g, pick(vec![obj(land)]));
    let t = g.types_of(land);
    assert!(t.creature && t.land && t.basic);
    assert!(g.has_subtype(land, "Elemental") && g.has_subtype(land, "Island"));
    assert_eq!(pt(&g, land), (3, 3));
    assert!(g.keywords(land).has(Keywords::HASTE.with(Keywords::FLYING)));
    assert_eq!(g.colors_of(land), [false; 5]);
    assert!(
        g.mana_sources(0).iter().any(|s| s.0 == land),
        "still taps for mana"
    );
    turn_of(&mut g, 6, 1);
    assert_eq!(pt(&g, land), (3, 3), "for good");
}

#[test]
fn tatyova_may_choose_no_land() {
    let mut g = game2();
    put(&mut g, 0, "Tatyova, Steward of Tides");
    land_drop(&mut g, 0, |g| {
        let l = g.legal_actions();
        assert!(l.contains(&Action::No), "up to one: {l:?}");
        Action::No
    });
    assert!(g
        .permanents(0)
        .all(|x| !g.types_of(x).land || !g.types_of(x).creature));
}

// ---------------------------------------------------------------- Liliana

#[test]
fn liliana_deaths_majesty() {
    let mut g = game2();
    let l = put(&mut g, 0, "Liliana, Death's Majesty");
    assert_eq!(g.obj(l).loyalty, 5);
    act(&mut g, Action::Loyalty(l, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
    assert_eq!(pt(&g, tokens(&g, 0, "Zombie")[0]), (2, 2));
    assert_eq!(g.players[0].graveyard.len(), 2);
    assert_eq!(g.obj(l).loyalty, 6);
}

#[test]
fn liliana_returns_a_black_zombie() {
    let mut g = game2();
    let l = put(&mut g, 0, "Liliana, Death's Majesty");
    let elf = graveyard(&mut g, 0, "Llanowar Elves");
    let theirs = graveyard(&mut g, 1, "Llanowar Elves");
    act(&mut g, Action::Loyalty(l, 1));
    assert_eq!(object_targets(&g), vec![elf], "not {theirs:?}");
    run(&mut g, pick(vec![obj(elf)]));
    assert_eq!(g.obj(elf).zone, Zone::Battlefield);
    assert!(g.has_subtype(elf, "Zombie") && g.has_subtype(elf, "Elf"));
    assert_eq!(g.colors_of(elf), [false, false, true, false, true]);
    assert_eq!(pt(&g, elf), (1, 1));
    // A color set after replaces both.
    let mut h = g.clone();
    zap(&mut h, 0, "Crimson Wisps", obj(elf));
    assert_eq!(h.colors_of(elf), RED);
    // It lasts, and ends when it leaves.
    turn_of(&mut g, 5, 0);
    assert!(g.has_subtype(elf, "Zombie"));
    zap(&mut g, 0, "Unsummon", obj(elf));
    assert!(!g.has_subtype(elf, "Zombie"));
    assert_eq!(g.colors_of(elf), GREEN);
    cast_with(&mut g, elf, first);
    assert!(!g.has_subtype(elf, "Zombie"));
}

#[test]
fn lilianas_creature_enters_as_a_zombie() {
    // CR 611.2e: Champion of the Perished sees a Zombie enter.
    let mut g = game2();
    let champion = put(&mut g, 0, "Champion of the Perished");
    let l = put(&mut g, 0, "Liliana, Death's Majesty");
    let elf = graveyard(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Loyalty(l, 1));
    run(&mut g, pick(vec![obj(elf)]));
    assert_eq!(g.obj(champion).counters, 1);
}

#[test]
fn liliana_destroys_the_rest() {
    let mut g = game2();
    let l = put(&mut g, 0, "Liliana, Death's Majesty");
    g.objects[l.0 as usize].loyalty = 11;
    let elf = graveyard(&mut g, 0, "Llanowar Elves");
    let other = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Blood Artist");
    act(&mut g, Action::Loyalty(l, 1));
    run(&mut g, pick(vec![obj(elf)]));
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Loyalty(l, 2));
    settle(&mut g);
    assert_eq!(g.obj(elf).zone, Zone::Battlefield, "it's a Zombie");
    assert_eq!(g.obj(other).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

// ---------------------------------------------------------------- Rise from the Grave

#[test]
fn rise_from_the_grave() {
    let mut g = game2();
    let champion = put(&mut g, 0, "Champion of the Perished");
    let mine = graveyard(&mut g, 0, "Llanowar Elves");
    let theirs = graveyard(&mut g, 1, "Wall of Omens");
    graveyard(&mut g, 1, "Shock");
    let rise = hand(&mut g, 0, "Rise from the Grave");
    act(&mut g, Action::Cast(rise));
    let mut offered = object_targets(&g);
    offered.sort_unstable();
    assert_eq!(offered, [mine, theirs], "creature cards in either graveyard");
    let cards = g.players[0].hand.len();
    run(&mut g, pick(vec![obj(theirs)]));
    assert_eq!(
        (g.obj(theirs).zone, g.obj(theirs).controller),
        (Zone::Battlefield, 0)
    );
    // It entered as a Zombie (CR 611.2e), and its own ability is seat 0's.
    assert_eq!(g.obj(champion).counters, 1);
    assert_eq!(g.players[0].hand.len(), cards + 1);
    assert!(g.has_subtype(theirs, "Zombie") && g.has_subtype(theirs, "Wall"));
    assert_eq!(g.colors_of(theirs), [true, false, true, false, false]);
    assert_eq!(pt(&g, theirs), (0, 4));
    assert!(g.keywords(theirs).has(Keywords::DEFENDER));
    // For good, until it leaves for its owner's graveyard, where it's neither.
    turn_of(&mut g, 5, 0);
    assert!(g.has_subtype(theirs, "Zombie"));
    zap(&mut g, 0, "Murder", obj(theirs));
    assert!(g.players[1].graveyard.contains(&theirs));
    assert!(!g.has_subtype(theirs, "Zombie"));
    assert_eq!(g.colors_of(theirs), WHITE);
}

#[test]
fn rise_from_the_grave_does_nothing_without_its_target() {
    // CR 608.2b: the card has left the graveyard in response.
    let mut g = game2();
    let elf = graveyard(&mut g, 1, "Llanowar Elves");
    let rise = hand(&mut g, 0, "Rise from the Grave");
    act(&mut g, Action::Cast(rise));
    act(&mut g, Action::Target(obj(elf)));
    assert_eq!(g.items.len(), 1);
    let crypt = put(&mut g, 0, "Tormod's Crypt");
    act(&mut g, Action::Activate(crypt, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(elf).zone, Zone::Exile);
    assert_eq!(g.obj(rise).zone, Zone::Graveyard);
    assert!(!g.has_subtype(elf, "Zombie"));
}

#[test]
fn rise_from_the_grave_at_four_seats() {
    let mut g = multi(4);
    let elves: Vec<ObjId> = (0..4).map(|p| graveyard(&mut g, p, "Llanowar Elves")).collect();
    let rise = hand(&mut g, 0, "Rise from the Grave");
    act(&mut g, Action::Cast(rise));
    let mut offered = object_targets(&g);
    offered.sort_unstable();
    assert_eq!(offered, elves, "any player's graveyard");
    run(&mut g, pick(vec![obj(elves[2])]));
    let elf = elves[2];
    assert_eq!((g.obj(elf).zone, g.obj(elf).controller), (Zone::Battlefield, 0));
    assert!(g.has_subtype(elf, "Zombie") && g.has_subtype(elf, "Elf"));
    assert_eq!(g.colors_of(elf), [false, false, true, false, true]);
    for p in [1, 3] {
        assert_eq!(g.obj(elves[p]).zone, Zone::Graveyard);
    }
    turn_of(&mut g, 7, 0);
    assert!(g.has_subtype(elf, "Zombie"));
    assert_eq!(g.obj(elf).controller, 0);
    zap(&mut g, 0, "Murder", obj(elf));
    assert!(g.players[2].graveyard.contains(&elf), "its owner's");
}

// ---------------------------------------------------------------- Omo, Queen of Vesuva

const OMO: &str = "Omo, Queen of Vesuva";
const EVERYTHING: u8 = bolt_core::W4C_TYPE_EVERYTHING;
const FLOOD: u8 = 93;
const LAND_TYPE_NAMES: [&str; 17] = [
    "Plains",
    "Island",
    "Swamp",
    "Mountain",
    "Forest",
    "Cave",
    "Desert",
    "Gate",
    "Lair",
    "Locus",
    "Mine",
    "Planet",
    "Power-Plant",
    "Sphere",
    "Tower",
    "Town",
    "Urza's",
];

/// The basic land types `x` has.
fn basic_types(g: &Game, x: ObjId) -> [bool; 5] {
    std::array::from_fn(|i| g.has_subtype(x, LAND_TYPE_NAMES[i]))
}

/// `taps_for`, untapped: paying for a spell may have tapped it.
fn could_tap_for(g: &Game, x: ObjId) -> Option<[bool; 5]> {
    let mut g = g.clone();
    g.objects[x.0 as usize].tapped = false;
    taps_for(&g, x)
}

/// Casts `name` for seat 0 and answers its "enters" targets in order; None: `Action::No`.
fn cast_choosing(g: &mut Game, name: &str, targets: &[Option<ObjId>]) -> ObjId {
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    answer_targets(g, targets);
    assert_eq!(g.obj(card).zone, Zone::Battlefield);
    card
}

fn answer_targets(g: &mut Game, targets: &[Option<ObjId>]) {
    let mut left = targets.iter();
    run(g, |g| match g.pending {
        Pending::ChooseTarget(_) => match left.next().expect("one more target than expected") {
            Some(x) => Action::Target(obj(*x)),
            None => Action::No,
        },
        _ => first(g),
    });
    assert_eq!(left.next(), None, "it asked for fewer targets");
}

/// Declares `x` as the only attacker, at `at`, and answers its trigger's targets.
fn attacks_choosing(g: &mut Game, x: ObjId, at: Option<Target>, targets: &[Option<ObjId>]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, Action::Attack(x));
    if let Some(at) = at {
        if g.legal_actions().contains(&Action::Target(at)) {
            act(g, Action::Target(at));
        }
    }
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
    answer_targets(g, targets);
}

#[test]
fn omo_queen_of_vesuva() {
    let mut g = game2();
    let forest = named(&g, 0, "Forest")[0];
    let elf = put(&mut g, 1, "Llanowar Elves");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let omo = cast_choosing(&mut g, OMO, &[Some(forest), Some(elf)]);
    assert_eq!(g.w4c_counters2_named(forest, EVERYTHING), 1);
    assert_eq!(g.w4c_counters2_named(elf, EVERYTHING), 1);
    // Every land type, basic or not, and each basic one's mana ability (CR 305.6).
    for s in LAND_TYPE_NAMES {
        assert!(g.has_subtype(forest, s), "{s}");
        assert!(!g.has_subtype(elf, s), "{s} isn't a creature type");
    }
    assert!(!g.has_subtype(forest, "Aura") && !g.has_subtype(forest, "Elf"));
    assert!(g.types_of(forest).basic && !g.types_of(forest).creature);
    assert_eq!(could_tap_for(&g, forest), Some([true; 5]));
    // Every creature type.
    for s in ["Elf", "Druid", "Goblin", "Zombie", "Shapeshifter"] {
        assert!(g.has_subtype(elf, s), "{s}");
    }
    assert!(!g.has_subtype(elf, "Equipment") && !g.has_subtype(elf, "Treasure"));
    assert!(!g.has_subtype(bears, "Elf") && !g.has_subtype(omo, "Elf"));
    let other = named(&g, 0, "Forest")[1];
    assert_eq!(basic_types(&g, other), GREEN);
    // The counters stay without her, and mean nothing.
    zap(&mut g, 0, "Murder", obj(omo));
    assert_eq!(g.w4c_counters2_named(forest, EVERYTHING), 1);
    assert_eq!(basic_types(&g, forest), GREEN);
    assert_eq!(could_tap_for(&g, forest), Some(GREEN));
    assert!(!g.has_subtype(forest, "Gate") && !g.has_subtype(elf, "Goblin"));
    // Another Omo finds them again.
    put(&mut g, 1, OMO);
    assert!(g.has_subtype(forest, "Gate") && g.has_subtype(elf, "Goblin"));
}

#[test]
fn omo_may_choose_either_or_neither_and_attacks() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let land = named(&g, 0, "Island")[0];
    let count = |g: &Game, x: ObjId| g.w4c_counters2_named(x, EVERYTHING);
    let mut h = g.clone();
    cast_choosing(&mut h, OMO, &[None, Some(elf)]);
    assert_eq!((count(&h, land), count(&h, elf)), (0, 1));
    let mut h = g.clone();
    cast_choosing(&mut h, OMO, &[Some(land), None]);
    assert_eq!((count(&h, land), count(&h, elf)), (1, 0));
    let mut h = g.clone();
    cast_choosing(&mut h, OMO, &[None, None]);
    assert_eq!((count(&h, land), count(&h, elf)), (0, 0));
    // Attacking, and more than one counter changes nothing.
    let omo = put(&mut g, 0, OMO);
    attacks_choosing(&mut g, omo, None, &[Some(land), Some(omo)]);
    assert_eq!((count(&g, land), count(&g, omo)), (1, 1));
    assert!(g.has_subtype(omo, "Goblin") && g.has_subtype(land, "Swamp"));
    turn_of(&mut g, 7, 0);
    attacks_choosing(&mut g, omo, None, &[Some(land), None]);
    assert_eq!(count(&g, land), 2);
    assert_eq!(could_tap_for(&g, land), Some([true; 5]));
}

#[test]
fn omo_leaves_a_land_creature_its_creature_types() {
    // "Each nonland creature": a land creature is every land type only.
    let mut g = game2();
    let arbor = put(&mut g, 0, "Dryad Arbor");
    cast_choosing(&mut g, OMO, &[Some(arbor), Some(arbor)]);
    assert_eq!(g.w4c_counters2_named(arbor, EVERYTHING), 2);
    assert!(g.has_subtype(arbor, "Island") && g.has_subtype(arbor, "Dryad"));
    assert!(!g.has_subtype(arbor, "Goblin"));
}

#[test]
fn omo_adds_mana_abilities_next_to_a_lands_own() {
    // Ancient Tomb still makes two mana for two damage; each basic type's ability makes one, for none.
    let mut g = game2();
    let tomb = put(&mut g, 0, "Ancient Tomb");
    let own = g.def_of(tomb).activated.len();
    cast_choosing(&mut g, OMO, &[Some(tomb), None]);
    assert_eq!(basic_types(&g, tomb), [true; 5]);
    assert_eq!(g.def_of(tomb).activated.len(), own + 5);
    assert!(g
        .def_of(tomb)
        .mana
        .is_some_and(|m| m.colorless && m.colors == [false; 5]));
    g.objects[tomb.0 as usize].tapped = false;
    let before = life(&g);
    act(&mut g, Action::Activate(tomb, own + 1));
    assert!(g.obj(tomb).tapped);
    assert_eq!(life(&g), before, "no damage from an Island's ability");
    // A land without a mana ability of its own gets them all the same.
    let mut g = game2();
    let wilds = put(&mut g, 0, "Evolving Wilds");
    assert_eq!(could_tap_for(&g, wilds), None);
    cast_choosing(&mut g, OMO, &[Some(wilds), None]);
    assert_eq!(could_tap_for(&g, wilds), Some([true; 5]));
    assert!(
        g.legal_actions().contains(&Action::Activate(wilds, 0)),
        "and keeps its own"
    );
}

#[test]
fn omo_and_blood_moon_follow_timestamps() {
    // CR 613.7: the Moon's setting and Omo's adding don't depend on each other.
    let mut g = game2();
    let tower = put(&mut g, 0, "Command Tower");
    let mut h = g.clone();
    put(&mut g, 1, "Blood Moon");
    let omo = cast_choosing(&mut g, OMO, &[Some(tower), None]);
    assert_eq!(basic_types(&g, tower), [true; 5], "Omo is newer");
    assert!(g.has_subtype(tower, "Gate"));
    assert_eq!(could_tap_for(&g, tower), Some([true; 5]));
    zap(&mut g, 0, "Murder", obj(omo));
    assert_eq!(basic_types(&g, tower), RED);
    assert_eq!(could_tap_for(&g, tower), Some(RED));
    // The other way round.
    cast_choosing(&mut h, OMO, &[Some(tower), None]);
    put(&mut h, 1, "Blood Moon");
    assert_eq!(basic_types(&h, tower), RED, "the Moon is newer");
    assert!(!h.has_subtype(tower, "Gate"));
    assert_eq!(could_tap_for(&h, tower), Some(RED));
}

#[test]
fn omo_and_song_of_the_dryads() {
    // The Song makes the creature a land, so what adds land types comes after it (CR 613.8a).
    let mut g = game2();
    let elf = put(&mut g, 1, "Llanowar Elves");
    let omo = cast_choosing(&mut g, OMO, &[None, Some(elf)]);
    assert!(g.has_subtype(elf, "Goblin"));
    zap(&mut g, 0, "Song of the Dryads", obj(elf));
    assert!(g.types_of(elf).land && !g.types_of(elf).creature);
    assert_eq!(basic_types(&g, elf), [true; 5]);
    assert_eq!(could_tap_for(&g, elf), Some([true; 5]));
    // On Omo it takes her abilities away in layer 4 (CR 305.7).
    zap(&mut g, 0, "Song of the Dryads", obj(omo));
    assert_eq!(basic_types(&g, elf), GREEN);
    assert_eq!(could_tap_for(&g, elf), Some(GREEN));
}

#[test]
fn omo_at_four_seats() {
    let mut g = multi(4);
    let land = named(&g, 2, "Swamp")[0];
    let elf = put(&mut g, 2, "Llanowar Elves");
    let omo = put(&mut g, 0, OMO);
    attacks_choosing(&mut g, omo, Some(Target::Player(2)), &[Some(land), Some(elf)]);
    assert_eq!(
        could_tap_for(&g, land),
        Some([true; 5]),
        "seat 2 taps it for anything"
    );
    assert!(g.has_subtype(elf, "Goblin"));
    for p in [1, 3] {
        let other = named(&g, p, "Swamp")[0];
        assert_eq!(basic_types(&g, other), BLACK, "seat {p}");
    }
    turn_of(&mut g, 7, 0);
    assert!(g.has_subtype(land, "Locus") && g.has_subtype(elf, "Zombie"));
}

// ---------------------------------------------------------------- Xolatoyac, the Smiling Flood

const XOLATOYAC: &str = "Xolatoyac, the Smiling Flood";
const FOREST_ISLAND: [bool; 5] = [false, true, false, false, true];

#[test]
fn xolatoyac_the_smiling_flood() {
    let mut g = game2();
    let forest = named(&g, 1, "Forest")[0];
    let xolatoyac = cast_choosing(&mut g, XOLATOYAC, &[Some(forest)]);
    assert_eq!(g.w4c_counters2_named(forest, FLOOD), 1);
    assert_eq!(basic_types(&g, forest), FOREST_ISLAND);
    assert_eq!(could_tap_for(&g, forest), Some(FOREST_ISLAND));
    // The effect is the ability's, not Xolatoyac's: it goes on without it.
    zap(&mut g, 0, "Murder", obj(xolatoyac));
    turn_of(&mut g, 7, 0);
    assert_eq!(basic_types(&g, forest), FOREST_ISLAND);
    // It ends with the counter, and another counter doesn't bring it back (CR 611.2b).
    let hexmage = put(&mut g, 0, "Vampire Hexmage");
    activate(&mut g, hexmage, 0, vec![obj(forest)]);
    assert_eq!(g.w4c_counters2_named(forest, FLOOD), 0);
    assert_eq!(basic_types(&g, forest), GREEN);
    assert_eq!(could_tap_for(&g, forest), Some(GREEN));
    assert!(g.obj(forest).type_changes.is_empty());
}

#[test]
fn xolatoyac_untaps_what_has_a_counter() {
    let mut g = game2();
    let xolatoyac = put(&mut g, 0, XOLATOYAC);
    let mine = named(&g, 0, "Forest")[0];
    let plain = named(&g, 0, "Forest")[1];
    let theirs = named(&g, 1, "Forest")[0];
    let elf = put(&mut g, 0, "Llanowar Elves");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let flyer = put(&mut g, 0, "Wall of Omens");
    g.objects[elf.0 as usize].counters = 1;
    g.objects[flyer.0 as usize].keyword_counters = Keywords::FLYING;
    attacks_choosing(&mut g, xolatoyac, None, &[Some(mine)]);
    assert_eq!(basic_types(&g, mine), FOREST_ISLAND);
    let all = [mine, plain, theirs, elf, bears, flyer];
    advance(&mut g, |g| g.step == Step::Main2 && g.active == 0);
    for x in all {
        g.objects[x.0 as usize].tapped = true;
    }
    advance(&mut g, |g| g.step == Step::End && !g.items.is_empty());
    settle(&mut g);
    let tapped: Vec<bool> = all.iter().map(|x| g.obj(*x).tapped).collect();
    assert_eq!(tapped, [false, true, true, false, true, false]);
    assert!(g.obj(xolatoyac).tapped, "it has no counter");
}

#[test]
fn xolatoyacs_islands_follow_timestamps() {
    // Under a Harbinger or a Moon: what's newer (CR 613.7).
    let mut g = game2();
    let tower = put(&mut g, 0, "Command Tower");
    let mut h = g.clone();
    let moon = put(&mut g, 1, "Blood Moon");
    cast_choosing(&mut g, XOLATOYAC, &[Some(tower)]);
    assert_eq!(basic_types(&g, tower), [false, true, false, true, false]);
    assert_eq!(could_tap_for(&g, tower), Some([false, true, false, true, false]));
    zap(&mut g, 0, "Vindicate", obj(moon));
    assert_eq!(basic_types(&g, tower), BLUE);
    assert_eq!(g.def_of(tower).name, "Command Tower");
    cast_choosing(&mut h, XOLATOYAC, &[Some(tower)]);
    put(&mut h, 1, "Blood Moon");
    assert_eq!(basic_types(&h, tower), RED);
}

#[test]
fn xolatoyac_at_four_seats() {
    let mut g = multi(4);
    let land = named(&g, 2, "Forest")[0];
    let xolatoyac = put(&mut g, 0, XOLATOYAC);
    attacks_choosing(&mut g, xolatoyac, Some(Target::Player(2)), &[Some(land)]);
    assert_eq!(could_tap_for(&g, land), Some(FOREST_ISLAND));
    g.objects[land.0 as usize].tapped = true;
    // Only on seat 0's end step, and only what seat 0 controls.
    let mine = put(&mut g, 0, "Llanowar Elves");
    g.objects[mine.0 as usize].counters = 1;
    advance(&mut g, |g| g.step == Step::Main2 && g.active == 0);
    g.objects[mine.0 as usize].tapped = true;
    advance(&mut g, |g| g.step == Step::End && !g.items.is_empty());
    settle(&mut g);
    assert!(!g.obj(mine).tapped && g.obj(land).tapped);
    turn_of(&mut g, 5, 2);
    assert_eq!(basic_types(&g, land), FOREST_ISLAND);
}

// ---------------------------------------------------------------- Afterlife from the Loam

const AFTERLIFE: &str = "Afterlife from the Loam";

/// Casts it, delving `n` cards: that's asked before its targets.
fn cast_afterlife(g: &mut Game, card: ObjId, n: u8) {
    act(g, Action::Cast(card));
    act(g, Action::Amount(n));
}

#[test]
fn afterlife_from_the_loam() {
    let mut g = game2();
    let champion = put(&mut g, 0, "Champion of the Perished");
    let mine = graveyard(&mut g, 0, "Llanowar Elves");
    let second = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Fire Elemental");
    graveyard(&mut g, 1, "Shock");
    let card = hand(&mut g, 0, AFTERLIFE);
    cast_afterlife(&mut g, card, 0);
    let mut offered = object_targets(&g);
    offered.sort_unstable();
    assert_eq!(offered, [mine, second, theirs], "creature cards only");
    act(&mut g, Action::Target(obj(theirs)));
    assert!(!object_targets(&g).contains(&theirs) && object_targets(&g).contains(&second));
    act(&mut g, Action::Target(obj(mine)));
    assert!(object_targets(&g).is_empty(), "one for each player");
    run(&mut g, no_or_first);
    for x in [mine, theirs] {
        assert_eq!((g.obj(x).zone, g.obj(x).controller), (Zone::Battlefield, 0));
        assert!(g.has_subtype(x, "Zombie"));
    }
    assert!(g.has_subtype(mine, "Elf") && g.has_subtype(theirs, "Elemental"));
    assert_eq!(g.colors_of(theirs), RED, "their colors stay");
    assert_eq!(g.obj(champion).counters, 2, "they entered as Zombies (CR 611.2e)");
    assert_eq!(g.obj(second).zone, Zone::Graveyard);
    turn_of(&mut g, 7, 0);
    assert!(g.has_subtype(theirs, "Zombie"));
    zap(&mut g, 0, "Murder", obj(theirs));
    assert!(g.players[1].graveyard.contains(&theirs) && !g.has_subtype(theirs, "Zombie"));
}

#[test]
fn afterlife_from_the_loam_may_choose_fewer_and_delves() {
    let mut g = game_with(2, 0);
    for _ in 0..3 {
        put(&mut g, 0, "Swamp");
    }
    for _ in 0..5 {
        graveyard(&mut g, 0, "Plains");
    }
    let mine = graveyard(&mut g, 0, "Llanowar Elves");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    let card = hand(&mut g, 0, AFTERLIFE);
    assert!(
        g.legal_actions().contains(&Action::Cast(card)),
        "delve pays the {{5}}"
    );
    cast_afterlife(&mut g, card, 5);
    // The five cards to exile are asked for before the targets: the Plains, not the Elves.
    for _ in 0..5 {
        let l = g.legal_actions();
        let plains = l.iter().find(|a| match a {
            Action::Pick(x) => g.def_of(*x).name == "Plains",
            _ => false,
        });
        act(&mut g, *plains.expect("a Plains to exile"));
    }
    act(&mut g, Action::Target(obj(theirs)));
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(
        (g.obj(theirs).zone, g.obj(theirs).controller),
        (Zone::Battlefield, 0)
    );
    assert_eq!(g.players[0].graveyard.len(), 2, "the Elves and the spell");
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
}

#[test]
fn afterlife_from_the_loam_at_four_seats() {
    let mut g = multi(4);
    let elves: Vec<ObjId> = (0..4).map(|p| graveyard(&mut g, p, "Llanowar Elves")).collect();
    let extra = graveyard(&mut g, 2, "Grizzly Bears");
    let card = hand(&mut g, 0, AFTERLIFE);
    cast_afterlife(&mut g, card, 0);
    // Seats 2, 3 and 0; none of seat 1's.
    act(&mut g, Action::Target(obj(extra)));
    assert!(!object_targets(&g).contains(&elves[2]), "seat 2 has its one");
    act(&mut g, Action::Target(obj(elves[3])));
    act(&mut g, Action::Target(obj(elves[0])));
    assert_eq!(object_targets(&g), [elves[1]]);
    act(&mut g, Action::No);
    settle(&mut g);
    for x in [extra, elves[3], elves[0]] {
        assert_eq!((g.obj(x).zone, g.obj(x).controller), (Zone::Battlefield, 0));
        assert!(g.has_subtype(x, "Zombie"));
    }
    for x in [elves[1], elves[2]] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
        assert!(!g.has_subtype(x, "Zombie"));
    }
    turn_of(&mut g, 7, 0);
    zap(&mut g, 0, "Murder", obj(extra));
    assert!(g.players[2].graveyard.contains(&extra), "its owner's");
}

// ---------------------------------------------------------------- copies with exceptions

#[test]
fn a_copy_keeps_its_exceptions_under_a_changed_type() {
    // Copy Land: "except it's an enchantment in addition to its other types" (CR 707.9b).
    let mut g = game2();
    let tower = put(&mut g, 1, "Command Tower");
    let copy = hand(&mut g, 0, "Copy Land");
    act(&mut g, Action::Cast(copy));
    run(&mut g, |_| Action::Pick(tower));
    assert!(g.types_of(copy).land && g.types_of(copy).enchantment);
    let harbinger = put(&mut g, 0, "Harbinger of the Seas");
    assert!(g.types_of(copy).land && g.types_of(copy).enchantment);
    assert_eq!(g.def_of(copy).name, "Command Tower");
    assert_eq!(could_tap_for(&g, copy), Some(BLUE));
    zap(&mut g, 0, "Murder", obj(harbinger));
    assert!(g.types_of(copy).enchantment && !g.has_subtype(copy, "Island"));
    cast_choosing(&mut g, OMO, &[Some(copy), None]);
    assert!(g.types_of(copy).enchantment && g.has_subtype(copy, "Gate"));
}

// ---------------------------------------------------------------- Colossus Hammer

/// Casts an Aura that gives flying on `target`.
fn wings(g: &mut Game, target: ObjId) {
    zap(g, 0, "Wingspan Stride", obj(target));
}

#[test]
fn colossus_hammer() {
    let mut g = game2();
    let hammer = put(&mut g, 0, "Colossus Hammer");
    let birds = put(&mut g, 0, "Birds of Paradise"); // 0/1 flier
    let elf = put(&mut g, 0, "Llanowar Elves");
    assert!(g.keywords(birds).has(Keywords::FLYING));
    activate(&mut g, hammer, 0, vec![obj(birds)]);
    assert_eq!(pt(&g, birds), (10, 11));
    assert!(!g.keywords(birds).has(Keywords::FLYING));
    assert!(
        g.mana_sources(0).iter().any(|s| s.0 == birds),
        "only flying is lost"
    );
    // Flying from something newer stays (CR 613.7).
    wings(&mut g, birds);
    assert!(g.keywords(birds).has(Keywords::FLYING));
    // One that had it already loses it.
    wings(&mut g, elf);
    assert!(g.keywords(elf).has(Keywords::FLYING));
    let mut later = g.clone();
    turn_of(&mut later, 7, 0);
    activate(&mut later, hammer, 0, vec![obj(elf)]);
    assert_eq!(later.obj(hammer).attached_to.map(|a| a.0), Some(elf));
    assert!(!later.keywords(elf).has(Keywords::FLYING));
    assert!(later.keywords(birds).has(Keywords::FLYING), "its own again");
}

#[test]
fn colossus_hammer_leaves_and_flying_returns() {
    let mut g = game2();
    let hammer = put(&mut g, 0, "Colossus Hammer");
    let birds = put(&mut g, 0, "Birds of Paradise");
    activate(&mut g, hammer, 0, vec![obj(birds)]);
    assert!(!g.keywords(birds).has(Keywords::FLYING));
    zap(&mut g, 0, "Disenchant", obj(hammer));
    assert_eq!(g.obj(hammer).zone, Zone::Graveyard);
    assert!(g.keywords(birds).has(Keywords::FLYING));
    assert_eq!(pt(&g, birds), (0, 1));
}

// ---------------------------------------------------------------- Kudo

#[test]
fn kudo_king_among_bears() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Lord of Extinction"); // */*
    let kudo = put(&mut g, 0, "Kudo, King Among Bears");
    g.objects[kudo.0 as usize].counters = 1;
    g.objects[elf.0 as usize].counters = 1;
    graveyard(&mut g, 0, "Forest");
    assert_eq!(pt(&g, elf), (3, 3), "2/2 and its counter");
    assert_eq!(pt(&g, theirs), (2, 2), "each creature, and not its star too");
    assert_eq!(pt(&g, kudo), (3, 3), "itself, as printed");
    for x in [elf, theirs, kudo] {
        assert!(g.has_subtype(x, "Bear"));
    }
    assert!(g.has_subtype(elf, "Elf"), "in addition");
    assert!(g.mana_sources(0).iter().any(|s| s.0 == elf), "abilities stay");
    // One that enters after is one too, and noncreatures aren't.
    let late = put(&mut g, 1, "Birds of Paradise");
    let ring = put(&mut g, 1, "Sol Ring");
    assert_eq!(pt(&g, late), (2, 2));
    assert!(!g.has_subtype(ring, "Bear"));
    zap(&mut g, 0, "Murder", obj(kudo));
    assert_eq!(pt(&g, elf), (2, 2));
    assert_eq!(pt(&g, late), (0, 1));
    assert!(!g.has_subtype(elf, "Bear"));
}

#[test]
fn kudo_follows_timestamps_and_works_without_its_ability() {
    let mut g = game2();
    let elf = put(&mut g, 1, "Llanowar Elves");
    let kudo = put(&mut g, 1, "Kudo, King Among Bears");
    let mine = put(&mut g, 0, "Llanowar Elves");
    zap(&mut g, 0, "Polymorphist's Jest", Target::Player(1));
    assert_eq!(pt(&g, elf), (1, 1), "the newer base (CR 613.7)");
    assert!(g.has_subtype(elf, "Frog") && !g.has_subtype(elf, "Bear"));
    // CR 613.6: it began to apply in layer 4, before Kudo lost it in layer 6.
    assert_eq!(pt(&g, mine), (2, 2));
    assert!(g.has_subtype(mine, "Bear"));
    assert_eq!(pt(&g, kudo), (1, 1));
}

#[test]
fn kudo_makes_every_star_two_two() {
    // Every supported creature with `*` (or anything else) for its power and toughness.
    let t = set("CMD").unwrap();
    let base = game_with(2, 1);
    let own = [
        "Kudo, King Among Bears",
        "Harbinger of the Seas",
        "Arixmethes, Slumbering Isle",
        // Printed 0/0, and "gets +1/+1 for each ...": those come on top (CR 613.4c).
        "Faeburrow Elder",
        "Moon-Vigil Adherents",
        "Shanna, Sisay's Legacy",
        "Molten Man, Inferno Incarnate",
    ];
    // What a card's own other abilities add on top (CR 613.4c) is worked out by comparing it with a
    // plain creature's: only a star may differ, and it must not.
    let mut wrong = vec![];
    for i in (0..t.supported.len()).filter(|&i| t.supported[i]) {
        let d = &t.defs[i];
        if !d.types.creature || d.power != 0 || d.toughness != 0 || own.contains(&d.name.as_str()) {
            continue; // a star is a printed 0 here
        }
        let mut g = base.clone();
        let x = g.add_card(0, i, Zone::Battlefield);
        let before = pt(&g, x);
        g.add_card(1, cid("Kudo, King Among Bears"), Zone::Battlefield);
        let after = pt(&g, x);
        let bonus = (after.0 - 2, after.1 - 2);
        if before != (0, 0) && bonus != (0, 0) {
            wrong.push(format!("{}: {before:?} then {after:?}", d.name));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every supported card and every token with `*` for power or toughness. Its star counts something
/// here, and Kudo's 2/2 replaces it (CR 613.4a, 613.4b). A card that fails with more than 2/2 is
/// missing from `STARS` in src/game/w4c_type.rs, or its star is counted in a way `w4ty_star` lacks.
#[test]
fn every_star_is_replaced_by_a_set_base() {
    let t = set("CMD").unwrap();
    // Something for each kind of star to count.
    let mut base = game_with(2, 1);
    for (p, name) in [
        (0, "Sol Ring"),
        (0, "Steel Overseer"),
        (0, "Llanowar Elves"),
        (1, "Sol Ring"),
        (1, "Command Tower"),
    ] {
        put(&mut base, p, name);
    }
    for p in 0..2 {
        for name in ["Grizzly Bears", "Shock", "Wrath of God", "Forest", "Sol Ring"] {
            graveyard(&mut base, p, name);
        }
        hand(&mut base, p, "Forest");
        hand(&mut base, p, "Shock");
        base.add_card(p, cid("Grizzly Bears"), Zone::Exile);
    }
    // Needs a player chosen as it enters, which `add_card` skips.
    let idle_here = ["Sewer Nemesis"];
    // Tokens that "get" a bonus for each something: that comes on top (CR 613.4c).
    let on_top = ["Construct"];

    let (mut cards, mut tokens) = (0, 0);
    let (mut idle, mut wrong, mut uneven) = (vec![], vec![], vec![]);
    let mut check = |number: usize, power: bool, toughness: bool| {
        let d = &t.defs[number];
        let mut g = base.clone();
        let x = g.add_card(0, number, Zone::Battlefield);
        if !d.types.creature {
            // A Vehicle, crewed: a creature with its printed power and toughness.
            let turn = g.turn;
            g.objects[x.0 as usize].eot_creature =
                Some((turn, d.power, d.toughness, "Vehicle", Keywords::NONE));
        }
        let before = pt(&g, x);
        if (power && before.0 <= d.power) || (toughness && before.1 <= d.toughness) {
            idle.push(d.name.clone());
        }
        g.add_card(1, cid("Kudo, King Among Bears"), Zone::Battlefield);
        if pt(&g, x) != (2, 2) {
            wrong.push(format!("{}: {before:?}, then {:?}", d.name, pt(&g, x)));
        }
    };
    for json in [
        include_str!("../../../assets/CMD_oracle.json"),
        include_str!("../../../assets/CMD_oracle_ext.json"),
    ] {
        for row in serde_json::from_str::<Vec<serde_json::Value>>(json).unwrap() {
            let star = |key: &str| row[key].as_str().is_some_and(|v| v.contains('*'));
            let (power, toughness) = (star("power"), star("toughness"));
            let number = row["name"].as_str().and_then(|name| t.index_of(name));
            let Some(number) = number.filter(|&i| t.supported[i]) else {
                continue;
            };
            if power || toughness {
                cards += 1;
                check(number, power, toughness);
                continue;
            }
            // Defined with another number than printed, and a bonus that makes up for it.
            let d = &t.defs[number];
            let printed = |key: &str| row[key].as_str().and_then(|v| v.parse::<i32>().ok());
            let as_printed = |key: &str, n: i32| printed(key).is_none_or(|p| p == n);
            if d.types.creature && !(as_printed("power", d.power) && as_printed("toughness", d.toughness)) {
                uneven.push(d.name.clone());
                check(number, false, false);
            }
        }
    }
    // Tokens have no printed text here: one that is bigger than its definition says has a star.
    for number in (t.base..t.base + t.n_tokens).chain(t.grown_tokens.iter().copied()) {
        let d = &t.defs[number];
        if !d.types.creature || on_top.contains(&d.name.as_str()) {
            continue;
        }
        let mut g = base.clone();
        let x = g.add_card(0, number, Zone::Battlefield);
        let now = pt(&g, x);
        if now != (d.power, d.toughness) {
            tokens += 1;
            check(number, now.0 != d.power, now.1 != d.toughness);
        }
    }
    assert!(cards >= 50 && tokens >= 3, "{cards} cards, {tokens} tokens");
    assert!(uneven.iter().any(|name| name == "Rat Colony"), "{uneven:?}");
    assert!(wrong.is_empty(), "not replaced:\n{}", wrong.join("\n"));
    idle.retain(|name| !idle_here.contains(&name.as_str()));
    assert!(idle.is_empty(), "nothing to count here: {idle:?}");
}

#[test]
fn kudo_and_a_bonus_for_each_other() {
    // "Gets +1/+0 for each other Rat you control" comes on top of the 2/2 (CR 613.4b, 613.4c).
    let mut g = game2();
    let [a, b] = [0; 2].map(|p| put(&mut g, p, "Rat Colony"));
    let stalker = put(&mut g, 0, "Persistent Marshstalker");
    let theirs = put(&mut g, 1, "Rat Colony");
    assert_eq!([a, b, theirs].map(|x| pt(&g, x)), [(4, 1), (4, 1), (2, 1)]);
    let kudo = put(&mut g, 1, "Kudo, King Among Bears");
    assert_eq!(
        [a, b, stalker, theirs].map(|x| pt(&g, x)),
        [(4, 2), (4, 2), (4, 2), (2, 2)]
    );
    zap(&mut g, 0, "Lightning Bolt", obj(kudo));
    assert_eq!([a, b, theirs].map(|x| pt(&g, x)), [(4, 1), (4, 1), (2, 1)]);
}

#[test]
fn kudo_at_four_seats() {
    let mut g = multi(4);
    let elves: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Llanowar Elves")).collect();
    put(&mut g, 0, "Kudo, King Among Bears");
    for &e in &elves {
        assert_eq!(pt(&g, e), (2, 2));
        assert!(g.has_subtype(e, "Bear"));
    }
}

// ---------------------------------------------------------------- Harbinger of the Seas

/// The colors `x` taps for, None if it has no mana ability.
fn taps_for(g: &Game, x: ObjId) -> Option<[bool; 5]> {
    let p = g.obj(x).controller;
    let m = g.mana_sources(p).into_iter().find(|s| s.0 == x)?.1;
    assert!(!m.colorless);
    Some(m.colors)
}

#[test]
fn harbinger_of_the_seas() {
    let mut g = game2();
    let conclave = put(&mut g, 0, "Command Tower");
    let theirs = put(&mut g, 1, "Strip Mine");
    let dual = put(&mut g, 1, "Breeding Pool");
    let harbinger = put(&mut g, 0, "Harbinger of the Seas");
    for x in [conclave, theirs, dual] {
        assert!(g.has_subtype(x, "Island") && g.types_of(x).land);
        assert_eq!(taps_for(&g, x), Some(BLUE));
    }
    assert!(!g.has_subtype(dual, "Forest"), "CR 305.7");
    let basic = named(&g, 0, "Forest")[0];
    assert!(g.has_subtype(basic, "Forest") && !g.has_subtype(basic, "Island"));
    assert_eq!(taps_for(&g, basic), Some(GREEN));
    // Strip Mine has no other ability.
    turn_of(&mut g, 4, 1);
    assert!(!g.legal_actions().contains(&Action::Activate(theirs, 0)));
    turn_of(&mut g, 7, 0);
    zap(&mut g, 0, "Murder", obj(harbinger));
    assert!(!g.has_subtype(theirs, "Island"));
    assert!(g.has_subtype(dual, "Forest"));
    turn_of(&mut g, 8, 1);
    assert!(g.legal_actions().contains(&Action::Activate(theirs, 0)));
}

#[test]
fn harbinger_of_the_seas_covers_a_land_as_it_enters() {
    let mut g = game2();
    put(&mut g, 1, "Harbinger of the Seas");
    let chamber = hand(&mut g, 0, "Simic Growth Chamber");
    act(&mut g, Action::PlayLand(chamber));
    assert!(!g.obj(chamber).tapped, "it has no such ability (CR 614.12)");
    assert!(g.items.is_empty() && g.triggered.is_empty());
    assert_eq!(taps_for(&g, chamber), Some(BLUE));
}

#[test]
fn harbinger_takes_the_pain_out_of_a_tomb() {
    // Its amount and its damage are the lost ability's.
    let mut g = game_with(2, 0);
    let tomb = put(&mut g, 0, "Ancient Tomb");
    put(&mut g, 1, "Harbinger of the Seas");
    assert_eq!(taps_for(&g, tomb), Some(BLUE));
    let before = life(&g);
    let ponder = hand(&mut g, 0, "Ponder"); // {U}
    let ring = hand(&mut g, 0, "Mind Stone"); // {2}
    assert!(!g.legal_actions().contains(&Action::Cast(ring)));
    act(&mut g, Action::Cast(ponder));
    assert!(g.obj(tomb).tapped);
    assert_eq!(life(&g), before);
}

#[test]
fn harbinger_and_blood_moon_follow_timestamps() {
    // CR 613.7: neither depends on the other, so the newer one says what the lands are.
    for (order, sub, colors) in [
        (["Blood Moon", "Harbinger of the Seas"], "Island", BLUE),
        (["Harbinger of the Seas", "Blood Moon"], "Mountain", RED),
    ] {
        let mut g = game2();
        let tower = put(&mut g, 0, "Command Tower");
        let first = put(&mut g, 1, order[0]);
        let second = put(&mut g, 1, order[1]);
        for name in ["Island", "Mountain"] {
            assert_eq!(g.has_subtype(tower, name), name == sub, "{order:?} {name}");
        }
        assert_eq!(taps_for(&g, tower), Some(colors), "{order:?}");
        // Without the newer one, the older one's answer.
        let mut h = g.clone();
        zap(&mut h, 0, "Vindicate", obj(second));
        let other = if sub == "Island" { "Mountain" } else { "Island" };
        assert!(h.has_subtype(tower, other) && !h.has_subtype(tower, sub));
        zap(&mut g, 0, "Vindicate", obj(first));
        assert!(g.has_subtype(tower, sub) && !g.has_subtype(tower, other));
    }
}

#[test]
fn urborg_depends_on_harbinger_either_way() {
    // CR 613.8a: Harbinger takes Urborg's ability away, so it applies first whichever is newer.
    for order in [
        ["Urborg, Tomb of Yawgmoth", "Harbinger of the Seas"],
        ["Harbinger of the Seas", "Urborg, Tomb of Yawgmoth"],
    ] {
        let mut g = game2();
        let forest = named(&g, 0, "Forest")[0];
        for name in order {
            put(&mut g, 0, name);
        }
        let urborg = named(&g, 0, "Urborg, Tomb of Yawgmoth")[0];
        assert!(!g.has_subtype(forest, "Swamp"), "{order:?}");
        assert!(g.has_subtype(urborg, "Island") && !g.has_subtype(urborg, "Swamp"));
        assert_eq!(taps_for(&g, urborg), Some(BLUE));
        let harbinger = named(&g, 0, "Harbinger of the Seas")[0];
        zap(&mut g, 0, "Murder", obj(harbinger));
        assert!(g.has_subtype(forest, "Swamp") && g.has_subtype(urborg, "Swamp"));
    }
}

#[test]
fn a_newer_dryad_adds_to_harbingers_islands() {
    for (order, forest) in [
        (["Harbinger of the Seas", "Dryad of the Ilysian Grove"], true),
        (["Dryad of the Ilysian Grove", "Harbinger of the Seas"], false),
    ] {
        let mut g = game2();
        let tower = put(&mut g, 0, "Command Tower");
        let theirs = put(&mut g, 1, "Command Tower");
        for name in order {
            put(&mut g, 0, name);
        }
        assert!(g.has_subtype(tower, "Island"));
        assert_eq!(g.has_subtype(tower, "Forest"), forest, "{order:?}");
        let want = if forest { [true; 5] } else { BLUE };
        assert_eq!(taps_for(&g, tower), Some(want), "{order:?}");
        assert_eq!(taps_for(&g, theirs), Some(BLUE), "the Dryad is only for yours");
    }
}

#[test]
fn harbinger_and_song_of_the_dryads() {
    // On a creature the Song is what makes it a land, so Harbinger's effect depends on it (CR
    // 613.8a) and applies after it; on a land, the newer one wins.
    let mut g = game2();
    let elf = put(&mut g, 1, "Llanowar Elves");
    let tower = put(&mut g, 1, "Command Tower");
    put(&mut g, 0, "Harbinger of the Seas");
    zap(&mut g, 0, "Song of the Dryads", obj(elf));
    assert!(g.types_of(elf).land && !g.types_of(elf).creature);
    assert!(g.has_subtype(elf, "Island") && !g.has_subtype(elf, "Forest"));
    assert_eq!(taps_for(&g, elf), Some(BLUE));
    zap(&mut g, 0, "Song of the Dryads", obj(tower));
    assert!(g.has_subtype(tower, "Forest") && !g.has_subtype(tower, "Island"));
    assert_eq!(taps_for(&g, tower), Some(GREEN));
}

#[test]
fn harbinger_loses_its_ability_only_in_layer_four() {
    // The Jest takes it in layer 6, after it applied (CR 613.6); a Song of the Dryads makes
    // Harbinger itself a Forest in layer 4, and that ends it (CR 305.7).
    let mut g = game2();
    let tower = put(&mut g, 0, "Command Tower");
    let harbinger = put(&mut g, 1, "Harbinger of the Seas");
    let mut h = g.clone();
    zap(&mut g, 0, "Polymorphist's Jest", Target::Player(1));
    assert!(g.has_subtype(tower, "Island"));
    zap(&mut h, 0, "Song of the Dryads", obj(harbinger));
    assert!(!h.has_subtype(tower, "Island"));
    assert!(h.has_subtype(harbinger, "Forest"));
}

// ---------------------------------------------------------------- Arixmethes

const ARIXMETHES: &str = "Arixmethes, Slumbering Isle";

#[test]
fn arixmethes_slumbering_isle() {
    let mut g = game2();
    put(&mut g, 0, "Lotus Cobra");
    let cobra = put(&mut g, 0, "Tatyova, Steward of Tides");
    let card = hand(&mut g, 0, ARIXMETHES);
    act(&mut g, Action::Cast(card));
    assert!(
        g.types_of(card).creature && !g.types_of(card).land,
        "a creature spell"
    );
    let mut landfall = false;
    run(&mut g, |g| {
        landfall |= g.obj(card).zone == Zone::Battlefield;
        no_or_first(g)
    });
    assert!(landfall, "it entered as a land (CR 614.12)");
    assert_eq!(g.obj(cobra).zone, Zone::Battlefield);
    assert_eq!(g.obj(card).kind_counters, 5);
    assert!(g.obj(card).tapped);
    let t = g.types_of(card);
    assert!(t.land && !t.creature && t.legendary && !t.basic);
    // Each spell you cast may take one off.
    let c = hand(&mut g, 0, "Opt");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(g.obj(card).kind_counters, 5, "you may decline");
    let c = hand(&mut g, 0, "Opt");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(g.obj(card).kind_counters, 4);
    assert!(g.types_of(card).land && !g.types_of(card).creature);
    g.objects[card.0 as usize].kind_counters = 1;
    let c = hand(&mut g, 0, "Opt");
    cast_with(&mut g, c, yes_or_first);
    let t = g.types_of(card);
    assert!(t.creature && !t.land);
    assert_eq!(pt(&g, card), (12, 12));
    assert!(g.has_subtype(card, "Kraken"));
}

#[test]
fn arixmethes_taps_for_mana_as_a_land_at_once() {
    let mut g = game_with(2, 0);
    let isle = put(&mut g, 0, ARIXMETHES);
    g.objects[isle.0 as usize].kind_counters = 5;
    g.objects[isle.0 as usize].since_turn = g.turn; // a land has no summoning sickness
    let oracle = hand(&mut g, 0, "Coiling Oracle"); // {G}{U}
    act(&mut g, Action::Cast(oracle));
    assert!(g.obj(isle).tapped);
}

#[test]
fn arixmethes_ignores_other_players_spells() {
    let mut g = game2();
    let isle = put(&mut g, 1, ARIXMETHES);
    g.objects[isle.0 as usize].kind_counters = 5;
    let c = hand(&mut g, 0, "Opt");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(g.obj(isle).kind_counters, 5);
}

#[test]
fn arixmethes_under_harbinger_and_blood_moon() {
    for (name, sub, colors) in [
        ("Harbinger of the Seas", "Island", BLUE),
        ("Blood Moon", "Mountain", RED),
    ] {
        let mut g = game2();
        let isle = put(&mut g, 0, ARIXMETHES);
        g.objects[isle.0 as usize].kind_counters = 5;
        put(&mut g, 1, name);
        // It's a nonbasic land, so it's that and has none of its abilities, but what made it a land
        // had begun to apply (CR 613.6).
        assert!(g.has_subtype(isle, sub), "{name}");
        assert!(g.types_of(isle).land && !g.types_of(isle).creature);
        assert_eq!(taps_for(&g, isle), Some(colors), "{name}");
        let c = hand(&mut g, 0, "Opt");
        cast_with(&mut g, c, yes_or_first);
        assert_eq!(g.obj(isle).kind_counters, 5, "{name}: it never wakes");
        // Awake, it's no land and they leave it alone.
        g.objects[isle.0 as usize].kind_counters = 0;
        let elf = put(&mut g, 0, "Llanowar Elves"); // things settle
        assert!(g.types_of(isle).creature && g.types_of(elf).creature);
        assert!(!g.has_subtype(isle, sub), "{name}");
    }
}

// ---------------------------------------------------------------- Starfield of Nyx

#[test]
fn starfield_of_nyx() {
    let mut g = game2();
    let starfield = put(&mut g, 0, "Starfield of Nyx");
    let prison = put(&mut g, 0, "Ghostly Prison"); // {2}{W}
    let study = put(&mut g, 0, "Rhystic Study"); // {2}{U}
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Ghostly Prison");
    zap(&mut g, 0, "Pacifism", obj(elf));
    let aura = named(&g, 0, "Pacifism")[0];
    assert!(!g.types_of(prison).creature, "four enchantments");
    let remora = put(&mut g, 0, "Mystic Remora"); // {U}
    for (x, mv) in [(prison, 3), (study, 3), (remora, 1)] {
        let t = g.types_of(x);
        assert!(t.creature && t.enchantment);
        assert_eq!(pt(&g, x), (mv, mv));
    }
    assert!(!g.types_of(starfield).creature, "each other");
    assert!(!g.types_of(aura).creature, "non-Aura");
    assert!(!g.types_of(theirs).creature, "you control");
    assert_eq!(g.obj(aura).attached_to.map(|a| a.0), Some(elf));
    // Down to four, and they are only enchantments again.
    zap(&mut g, 0, "Disenchant", obj(study));
    assert!(!g.types_of(prison).creature);
}

#[test]
fn starfield_returns_an_enchantment() {
    let mut g = game2();
    put(&mut g, 0, "Starfield of Nyx");
    let prison = graveyard(&mut g, 0, "Ghostly Prison");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let theirs = graveyard(&mut g, 1, "Ghostly Prison");
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(prison).zone, Zone::Graveyard, "your upkeep");
    advance(&mut g, |g| {
        g.turn == 7 - 2 && g.active == 0 || matches!(g.pending, Pending::ChooseTarget(0))
    });
    assert_eq!(object_targets(&g), vec![prison]);
    assert!(![ring, theirs].contains(&prison));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(prison).zone, Zone::Battlefield);
    assert_eq!(g.obj(prison).controller, 0);
}

#[test]
fn starfield_returns_an_aura_onto_what_you_choose() {
    let mut g = game2();
    put(&mut g, 0, "Starfield of Nyx");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let angel = put(&mut g, 1, "Birds of Paradise");
    let aura = graveyard(&mut g, 0, "Pacifism");
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    let mut offered = vec![];
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(angel)) {
            offered = l;
            return Action::Pick(angel);
        }
        yes_or_first(g)
    });
    assert!(offered.contains(&Action::Pick(elf)), "{offered:?}");
    assert_eq!(g.obj(aura).attached_to.map(|a| a.0), Some(angel));
}

#[test]
fn starfields_creatures_die_together_as_creatures() {
    // CR 603.10a: all five leave at once, so each was still a creature.
    let mut g = game2();
    put(&mut g, 0, "Starfield of Nyx");
    for name in ["Ghostly Prison", "Rhystic Study", "Mystic Remora", "Propaganda"] {
        put(&mut g, 0, name);
    }
    put(&mut g, 1, "Zulaport Cutthroat");
    put(&mut g, 0, "Blood Artist");
    let before = life(&g);
    let c = hand(&mut g, 0, "Tranquility");
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(named(&g, 0, "Ghostly Prison").len(), 0);
    // Blood Artist sees all four; the Cutthroat only its own side's.
    assert_eq!(life(&g), vec![before[0] + 4, before[1] - 4]);
}

#[test]
fn starfield_and_a_god() {
    // A newer Starfield makes a god a creature whatever your devotion is; a newer god says it isn't
    // one (CR 613.7).
    for (order, creature) in [
        (["Purphoros, God of the Forge", "Starfield of Nyx"], true),
        (["Starfield of Nyx", "Purphoros, God of the Forge"], false),
    ] {
        let mut g = game2();
        for name in order {
            put(&mut g, 0, name);
        }
        for name in ["Ghostly Prison", "Mystic Remora", "Propaganda"] {
            put(&mut g, 0, name);
        }
        let god = named(&g, 0, "Purphoros, God of the Forge")[0];
        assert_eq!(g.types_of(god).creature, creature, "{order:?}");
        if creature {
            assert_eq!(pt(&g, god), (4, 4), "its mana value");
        }
    }
}

// ---------------------------------------------------------------- Minimus Containment

#[test]
fn minimus_containment() {
    let mut g = game2();
    let artist = put(&mut g, 1, "Blood Artist");
    let birds = put(&mut g, 1, "Birds of Paradise");
    let land = named(&g, 1, "Forest")[0];
    let c = hand(&mut g, 0, "Minimus Containment");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&land), "nonland");
    run(&mut g, pick(vec![obj(artist)]));
    let t = g.types_of(artist);
    assert!(t.artifact && !t.creature && !t.enchantment);
    assert!(g.has_subtype(artist, "Treasure") && !g.has_subtype(artist, "Vampire"));
    assert_eq!(taps_for(&g, artist), Some([true; 5]));
    assert_eq!(g.colors_of(artist), BLACK, "colors stay");
    let before = life(&g);
    zap(&mut g, 0, "Murder", obj(birds));
    assert_eq!(life(&g), before, "no other abilities");
    // Without the Aura it is what it was.
    zap(&mut g, 0, "Disenchant", obj(c));
    let t = g.types_of(artist);
    assert!(t.creature && !t.artifact);
    assert!(g.has_subtype(artist, "Vampire") && !g.has_subtype(artist, "Treasure"));
}

#[test]
fn minimus_containments_treasure_is_sacrificed_for_mana() {
    let mut g = game_with(2, 0);
    let ring = put(&mut g, 0, "Ghostly Prison");
    let aura = put(&mut g, 1, "Minimus Containment");
    g.objects[aura.0 as usize].attached_to = Some((ring, g.obj(ring).zcc));
    let elf = put(&mut g, 0, "Lord of Extinction"); // things settle
    assert_eq!(g.obj(elf).zone, Zone::Battlefield);
    let ponder = hand(&mut g, 0, "Ponder"); // {U}
    act(&mut g, Action::Cast(ponder));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    settle(&mut g);
    assert_eq!(g.obj(aura).zone, Zone::Graveyard, "CR 704.5m");
}

#[test]
fn minimus_containment_keeps_supertypes_and_newer_abilities() {
    let mut g = game2();
    let god = put(&mut g, 1, "Purphoros, God of the Forge");
    zap(&mut g, 0, "Minimus Containment", obj(god));
    let t = g.types_of(god);
    assert!(t.legendary && t.artifact && !t.enchantment && !t.creature);
    // A commander stays one.
    let bello = g.commanders[1].expect("a commander");
    assert_ne!(bello, god);
}

#[test]
fn a_contained_harbinger_goes_on() {
    // Minimus Containment takes its ability in layer 6, after it applied in layer 4 (CR 613.6).
    for (name, sub) in [("Harbinger of the Seas", "Island"), ("Blood Moon", "Mountain")] {
        let mut g = game2();
        let tower = put(&mut g, 0, "Command Tower");
        let x = put(&mut g, 1, name);
        zap(&mut g, 0, "Minimus Containment", obj(x));
        assert!(g.has_subtype(x, "Treasure"));
        assert!(g.has_subtype(tower, sub), "{name}");
    }
}

#[test]
fn minimus_containment_falls_off_a_land() {
    // CR 303.4c, 704.5m: the Song makes it a land, which it can't enchant.
    let mut g = game2();
    let artist = put(&mut g, 1, "Blood Artist");
    let c = hand(&mut g, 0, "Minimus Containment");
    cast_with(&mut g, c, pick(vec![obj(artist)]));
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(artist));
    zap(&mut g, 0, "Song of the Dryads", obj(artist));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert!(g.types_of(artist).land && g.has_subtype(artist, "Forest"));
}

#[test]
fn harbinger_leaves_a_contained_permanent_alone() {
    let mut g = game2();
    let elf = put(&mut g, 1, "Llanowar Elves");
    put(&mut g, 0, "Harbinger of the Seas");
    zap(&mut g, 0, "Minimus Containment", obj(elf));
    assert!(!g.types_of(elf).land && !g.has_subtype(elf, "Island"));
    assert_eq!(taps_for(&g, elf), Some([true; 5]));
}

// ---------------------------------------------------------------- Encroaching Mycosynth

const MYCOSYNTH: &str = "Encroaching Mycosynth";

#[test]
fn encroaching_mycosynth() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let prison = put(&mut g, 0, "Ghostly Prison");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let land = named(&g, 0, "Forest")[0];
    let myco = put(&mut g, 0, MYCOSYNTH);
    assert!(g.types_of(elf).artifact && g.types_of(elf).creature);
    assert!(g.types_of(prison).artifact && g.types_of(prison).enchantment);
    assert!(!g.types_of(theirs).artifact && !g.types_of(land).artifact);
    // A token too, and what enters is one as it enters.
    let fire = put(&mut g, 0, "Reckless Fireweaver");
    assert!(g.types_of(fire).artifact);
    let before = life(&g);
    let bear = hand(&mut g, 0, "Birds of Paradise");
    cast_with(&mut g, bear, first);
    assert_eq!(life(&g)[1], before[1] - 1, "an artifact entered");
    zap(&mut g, 0, "Disenchant", obj(myco));
    assert!(!g.types_of(elf).artifact && !g.types_of(prison).artifact);
}

#[test]
fn encroaching_mycosynth_reaches_spells_and_cards() {
    let mut g = game2();
    put(&mut g, 0, "Vedalken Archmage"); // "Whenever you cast an artifact spell, draw a card."
    let myco = put(&mut g, 0, MYCOSYNTH);
    let elf = hand(&mut g, 0, "Llanowar Elves");
    let opt = hand(&mut g, 0, "Giant Growth");
    let land = hand(&mut g, 0, "Command Tower");
    let dead = graveyard(&mut g, 0, "Ghostly Prison");
    let theirs = graveyard(&mut g, 1, "Ghostly Prison");
    let top = g.add_card(0, cid("Blood Artist"), Zone::Library);
    let settle_here = put(&mut g, 0, "Birds of Paradise");
    assert!(g.types_of(settle_here).artifact);
    for (x, artifact) in [
        (elf, true),
        (opt, false),
        (land, false),
        (dead, true),
        (theirs, false),
        (top, true),
    ] {
        assert_eq!(g.types_of(x).artifact, artifact, "{}", g.def_of(x).name);
        assert_eq!(g.def_of(x).types.artifact, artifact, "{}", g.def_of(x).name);
    }
    let n = g.players[0].hand.len();
    cast_with(&mut g, elf, first);
    assert_eq!(
        g.players[0].hand.len(),
        n,
        "cast one, drew one: an artifact spell"
    );
    // Fabricate finds a creature card.
    let mut offered = vec![];
    let c = hand(&mut g, 0, "Fabricate");
    let artist = g.add_card(0, cid("Blood Artist"), Zone::Library);
    cast_with(&mut g, c, |g| {
        offered.extend(g.legal_actions());
        g.legal_actions()
            .into_iter()
            .find(|a| *a == Action::Pick(artist))
            .unwrap_or(g.legal_actions()[0])
    });
    assert!(!offered.is_empty());
    let found = [artist, top].iter().any(|&x| g.obj(x).zone == Zone::Hand);
    assert!(found, "{offered:?}");
    zap(&mut g, 0, "Disenchant", obj(myco));
    assert!(!g.types_of(dead).artifact);
}

#[test]
fn encroaching_mycosynth_is_only_for_its_controller() {
    let mut g = multi(4);
    let elves: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Llanowar Elves")).collect();
    let cards: Vec<ObjId> = (0..4).map(|p| graveyard(&mut g, p, "Blood Artist")).collect();
    put(&mut g, 2, MYCOSYNTH);
    for p in 0..4 {
        assert_eq!(g.types_of(elves[p]).artifact, p == 2);
        assert_eq!(g.types_of(cards[p]).artifact, p == 2);
    }
}

#[test]
fn encroaching_mycosynth_goes_on_without_its_ability() {
    // It applies in layer 4; losing it is layer 6 (CR 613.6).
    let mut g = game2();
    let myco = put(&mut g, 0, MYCOSYNTH);
    let elf = put(&mut g, 0, "Llanowar Elves");
    zap(&mut g, 0, "Minimus Containment", obj(myco));
    assert!(g.has_subtype(myco, "Treasure"));
    assert!(g.types_of(elf).artifact);
}

#[test]
fn encroaching_mycosynth_and_the_elk() {
    // Oko's newer "becomes a green Elk creature" leaves no other card type (CR 205.1a, 613.7); a
    // newer Mycosynth adds one again.
    let mut g = game2();
    let artist = put(&mut g, 0, "Blood Artist");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let oko = put(&mut g, 0, "Oko, Thief of Crowns");
    act(&mut g, Action::Loyalty(oko, 1));
    run(&mut g, pick(vec![obj(artist)]));
    put(&mut g, 0, MYCOSYNTH);
    assert!(g.types_of(artist).artifact && g.has_subtype(artist, "Elk"));
    turn_of(&mut g, 7, 0);
    act(&mut g, Action::Loyalty(oko, 1));
    run(&mut g, pick(vec![obj(elf)]));
    assert!(g.has_subtype(elf, "Elk") && !g.types_of(elf).artifact);
    assert!(g.types_of(artist).artifact);
}

// ---------------------------------------------------------------- Arcane Adaptation

/// An Arcane Adaptation of `p`'s with `ty` chosen.
fn adaptation(g: &mut Game, p: usize, ty: &str) -> ObjId {
    let x = put(g, p, "Arcane Adaptation");
    g.objects[x.0 as usize].chosen_type = Some(ty.to_string());
    x
}

#[test]
fn arcane_adaptation() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let ring = put(&mut g, 0, "Sol Ring");
    adaptation(&mut g, 0, "Goblin");
    put(&mut g, 0, "Goblin Chieftain"); // other Goblins get +1/+1 and haste
    assert!(g.has_subtype(elf, "Goblin") && g.has_subtype(elf, "Elf"));
    assert_eq!(pt(&g, elf), (2, 2));
    assert!(g.keywords(elf).has(Keywords::HASTE));
    assert!(!g.has_subtype(theirs, "Goblin") && !g.has_subtype(ring, "Goblin"));
}

#[test]
fn arcane_adaptation_asks_as_it_enters() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Arcane Adaptation");
    let mut asked = false;
    cast_with(&mut g, c, |g| {
        asked |= matches!(g.decision, Some(Decision::ChooseCreatureType { .. }));
        first(g)
    });
    assert!(asked);
    let chosen = g.obj(c).chosen_type.clone().expect("a type");
    assert!(g.has_subtype(elf, &chosen));
}

#[test]
fn arcane_adaptation_reaches_spells_and_cards() {
    let mut g = game2();
    adaptation(&mut g, 0, "Goblin");
    let artist = g.add_card(0, cid("Blood Artist"), Zone::Library);
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
    let dead = graveyard(&mut g, 0, "Llanowar Elves");
    let theirs = graveyard(&mut g, 1, "Llanowar Elves");
    let matron = hand(&mut g, 0, "Goblin Matron");
    let birds = put(&mut g, 0, "Birds of Paradise"); // things settle
    assert!(g.has_subtype(birds, "Goblin"));
    for (x, goblin) in [(artist, true), (ring, false), (dead, true), (theirs, false)] {
        assert_eq!(g.has_subtype(x, "Goblin"), goblin, "{}", g.def_of(x).name);
    }
    // The Matron finds any creature card.
    cast_with(&mut g, matron, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(ring)));
        if l.contains(&Action::Pick(artist)) {
            return Action::Pick(artist);
        }
        yes_or_first(g)
    });
    assert_eq!(g.obj(artist).zone, Zone::Hand);
}

#[test]
fn arcane_adaptation_is_seen_as_a_creature_enters() {
    let mut g = game2();
    adaptation(&mut g, 0, "Zombie");
    let champion = put(&mut g, 0, "Champion of the Perished");
    let elf = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, elf, first);
    assert_eq!(g.obj(champion).counters, 1, "a Zombie entered");
}

#[test]
fn arcane_adaptation_at_four_seats() {
    let mut g = multi(4);
    let elves: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Llanowar Elves")).collect();
    let cards: Vec<ObjId> = (0..4).map(|p| graveyard(&mut g, p, "Blood Artist")).collect();
    let x = adaptation(&mut g, 2, "Goblin");
    adaptation(&mut g, 3, "Zombie");
    put(&mut g, 0, "Sol Ring"); // things settle
    for p in 0..4 {
        for c in [elves[p], cards[p]] {
            assert_eq!(g.has_subtype(c, "Goblin"), p == 2, "seat {p}");
            assert_eq!(g.has_subtype(c, "Zombie"), p == 3, "seat {p}");
        }
    }
    // Gone, and so is what it gave everywhere.
    zap(&mut g, 0, "Disenchant", obj(x));
    assert!(!g.has_subtype(elves[2], "Goblin") && !g.has_subtype(cards[2], "Goblin"));
}

#[test]
fn arcane_adaptation_and_the_jest() {
    // Newer: "becomes a blue Frog" and nothing else (CR 613.7). Those that enter after are both.
    let mut g = game2();
    let elf = put(&mut g, 1, "Llanowar Elves");
    adaptation(&mut g, 1, "Goblin");
    assert!(g.has_subtype(elf, "Goblin"));
    zap(&mut g, 0, "Polymorphist's Jest", Target::Player(1));
    assert!(g.has_subtype(elf, "Frog") && !g.has_subtype(elf, "Goblin"));
    let late = put(&mut g, 1, "Llanowar Elves");
    assert!(g.has_subtype(late, "Goblin") && !g.has_subtype(late, "Frog"));
    turn_of(&mut g, 4, 1);
    assert!(g.has_subtype(elf, "Goblin"));
}

// ---------------------------------------------------------------- layers and existing cards

#[test]
fn a_later_aura_beats_the_jest_and_an_earlier_one_does_not() {
    let mut g = game2();
    let elf = put(&mut g, 1, "Llanowar Elves");
    zap(&mut g, 0, "Noggle the Mind", obj(elf)); // a colorless 1/1 Noggle
    assert_eq!(g.colors_of(elf), [false; 5]);
    let mut h = g.clone();
    zap(&mut g, 0, "Crimson Wisps", obj(elf));
    assert_eq!(g.colors_of(elf), RED, "the newer color");
    zap(&mut h, 0, "Polymorphist's Jest", Target::Player(1));
    assert!(h.has_subtype(elf, "Frog") && !h.has_subtype(elf, "Noggle"));
    let mut h = game2();
    let elf = put(&mut h, 1, "Llanowar Elves");
    zap(&mut h, 0, "Polymorphist's Jest", Target::Player(1));
    zap(&mut h, 0, "Kenrith's Transformation", obj(elf));
    assert!(h.has_subtype(elf, "Elk") && !h.has_subtype(elf, "Frog"));
    assert_eq!(pt(&h, elf), (3, 3));
    assert_eq!(h.colors_of(elf), GREEN);
}

#[test]
fn the_jest_beats_an_earlier_manland() {
    let mut g = game2();
    let land = put(&mut g, 0, "Faerie Conclave");
    activate(&mut g, land, 0, vec![]);
    assert_eq!(pt(&g, land), (2, 1));
    zap(&mut g, 0, "Polymorphist's Jest", Target::Player(0));
    assert_eq!(pt(&g, land), (1, 1));
    assert!(!g.keywords(land).has(Keywords::FLYING));
    assert!(g.has_subtype(land, "Frog") && !g.has_subtype(land, "Faerie"));
}

/// Everything the lane's hooks answer, for every permanent.
fn facts(g: &Game) -> Vec<String> {
    let names = [
        "Forest", "Island", "Elf", "Zombie", "Frog", "Clue", "Food", "Goblin", "Noggle",
    ];
    g.battlefield
        .iter()
        .map(|&x| {
            let subs: Vec<bool> = names.iter().map(|s| g.has_subtype(x, s)).collect();
            format!(
                "{} {:?} {:?} {:?} {:?} {:?}",
                g.def_of(x).name,
                g.types_of(x),
                g.colors_of(x),
                g.keywords(x),
                pt(g, x),
                subs
            )
        })
        .chain((0..g.n_players()).map(|p| format!("{:?}", g.mana_sources(p))))
        .collect()
}

#[test]
fn existing_cards_are_unchanged_with_the_lane_on() {
    // Every supported permanent in the pool, in groups, with this lane's hooks off and then on.
    let t = set("CMD").unwrap();
    let base = game_with(2, 1);
    let mine = bolt_cards::scripts::W4_C_TYPE_SCRIPTED;
    let all: Vec<usize> = (0..t.supported.len())
        .filter(|&i| t.supported[i] && !mine.contains(&t.defs[i].name.as_str()))
        .filter(|&i| {
            let k = t.defs[i].types;
            (k.creature || k.artifact || k.enchantment || k.land || k.planeswalker) && !t.defs[i].aura
        })
        .collect();
    assert!(all.len() > 1000);
    for group in all.chunks(25) {
        // A card in exile sets every gate of the lane's, as each permanent enters.
        let build = |exiled: &str| {
            let mut g = base.clone();
            g.add_card(1, cid(exiled), Zone::Exile);
            for (k, &i) in group.iter().enumerate() {
                g.add_card(k % 2, i, Zone::Battlefield);
            }
            g
        };
        let mut g = build("Birds of Paradise");
        assert!(!g.w4ty.on);
        let before = facts(&g);
        g.w4ty.on = true;
        assert_eq!(facts(&g), before);
        let g = build("Harbinger of the Seas");
        assert!(g.w4ty.on);
        assert_eq!(facts(&g), before);
    }
}

#[test]
fn existing_effects_are_unchanged_with_the_lane_on() {
    // Blood Moon, Auras, a manland, a crewed Vehicle, Oko's Elk, Dress Down.
    let build = |on: bool| {
        let mut g = game2();
        g.w4ty.on = on;
        let mut seen = vec![];
        let elf = put(&mut g, 0, "Llanowar Elves");
        let artist = put(&mut g, 0, "Blood Artist");
        let conclave = put(&mut g, 0, "Faerie Conclave");
        let oko = put(&mut g, 0, "Oko, Thief of Crowns");
        activate(&mut g, conclave, 0, vec![]);
        seen.push(facts(&g));
        act(&mut g, Action::Loyalty(oko, 1));
        run(&mut g, pick(vec![obj(artist)]));
        seen.push(facts(&g));
        zap(&mut g, 0, "Noggle the Mind", obj(elf));
        seen.push(facts(&g));
        zap(&mut g, 0, "Giant Growth", obj(elf));
        put(&mut g, 1, "Blood Moon");
        seen.push(facts(&g));
        put(&mut g, 1, "Dress Down");
        put(&mut g, 1, "Maskwood Nexus");
        seen.push(facts(&g));
        turn_of(&mut g, 4, 1);
        seen.push(facts(&g));
        (seen, life(&g))
    };
    assert_eq!(build(false), build(true));
}
