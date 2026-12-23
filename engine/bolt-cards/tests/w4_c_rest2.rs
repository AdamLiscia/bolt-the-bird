//! Cards push 4, engine lane rest2. Scripts in src/scripts/w4_c_rest2.rs. Helpers copied from
//! tests/w4_c_type.rs.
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
const RED: [bool; 5] = [false, false, false, true, false];
const GREEN: [bool; 5] = [false, false, false, false, true];

fn counters(g: &mut Game, x: ObjId, n: i32) {
    g.objects[x.0 as usize].counters = n;
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

/// Chooses each of `want` in turn, then no more.
fn pick_all(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&x| Action::Target(Target::Object(x)))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    }
}

fn choosing(g: &Game) -> bool {
    matches!(g.pending, Pending::ChooseTarget(_))
}

/// This turn's end step, with nothing waiting.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
}

#[test]
fn every_script_matches_its_card_text() {
    for &name in bolt_cards::scripts::W4_C_REST2_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- Kirri, Talented Sprout

#[test]
fn kirri_talented_sprout() {
    for n in [2, 4] {
        let mut g = multi(n);
        let kirri = put(&mut g, 0, "Kirri, Talented Sprout");
        let druid = put(&mut g, 0, "Great Forest Druid");
        let plant = put(&mut g, 0, "Sylvan Caryatid");
        let shifter = put(&mut g, 0, "Chomping Changeling"); // both types, one bonus
        let theirs = put(&mut g, n - 1, "Sylvan Caryatid");
        let bears = put(&mut g, 0, "Grizzly Bears");
        assert_eq!([kirri, druid, plant].map(|x| pt(&g, x)), [(0, 3), (2, 4), (2, 3)]);
        assert_eq!(
            [shifter, theirs, bears].map(|x| pt(&g, x)),
            [(3, 2), (0, 3), (2, 2)]
        );

        let names = [
            "Great Forest Druid",
            "Sylvan Caryatid",
            "Chomping Changeling",
            "Forest",
        ];
        let mut cards = names.map(|c| graveyard(&mut g, 0, c)).to_vec();
        graveyard(&mut g, 0, "Grizzly Bears");
        graveyard(&mut g, n - 1, "Forest");
        advance(&mut g, choosing);
        assert_eq!((g.turn, g.step), (3, Step::Main2));
        let mut offered = object_targets(&g);
        offered.sort_by_key(|x| x.0);
        cards.sort_by_key(|x| x.0);
        assert_eq!(offered, cards);
        let forest = cards[3];
        run(&mut g, pick(vec![Target::Object(forest)]));
        assert_eq!(zone(&g, forest), Zone::Hand);
        // Not in another player's turn.
        advance(&mut g, |g| (g.turn, g.step) == (4, Step::End));
        assert_eq!(zone(&g, cards[0]), Zone::Graveyard);
    }
}

// ---------------------------------------------------------------- Rienne, Angel of Rebirth

#[test]
fn rienne_angel_of_rebirth() {
    let mut g = game2();
    let rienne = put(&mut g, 0, "Rienne, Angel of Rebirth");
    let satyr = put(&mut g, 0, "Satyr Enchanter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Satyr Enchanter");
    assert_eq!([rienne, satyr].map(|x| pt(&g, x)), [(5, 4), (3, 2)]);
    assert_eq!([bears, theirs].map(|x| pt(&g, x)), [(2, 2), (2, 2)]);
    for x in [satyr, bears, theirs] {
        zap(&mut g, 0, "Doom Blade", Target::Object(x));
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    end_step(&mut g);
    assert_eq!(zone(&g, satyr), Zone::Hand);
    assert!(g.players[0].hand.contains(&satyr));
    assert_eq!([bears, theirs].map(|x| zone(&g, x)), [Zone::Graveyard; 2]);
}

#[test]
fn rienne_sees_what_dies_with_her() {
    let mut g = multi(4);
    let rienne = put(&mut g, 0, "Rienne, Angel of Rebirth");
    let satyr = put(&mut g, 0, "Satyr Enchanter");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Satyr Enchanter")).collect();
    let wrath = hand(&mut g, 0, "Wrath of God");
    cast_with(&mut g, wrath, first);
    end_step(&mut g);
    assert_eq!(zone(&g, satyr), Zone::Hand);
    assert_eq!(zone(&g, rienne), Zone::Graveyard);
    for x in theirs {
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
}

/// The delayed trigger is the player's who had her (CR 603.7e), so it's never put on the stack once
/// they have left (CR 800.4d). Liesa's is the same effect.
#[test]
fn a_return_to_hand_ends_with_the_player_it_belongs_to() {
    for name in ["Rienne, Angel of Rebirth", "Liesa, Forgotten Archangel"] {
        for leaves in [false, true] {
            let mut g = multi(4);
            put(&mut g, 0, name);
            // Seat 1's card, under seat 0's control.
            let satyr = put(&mut g, 1, "Satyr Enchanter");
            g.objects[satyr.0 as usize].controller = 0;
            zap(&mut g, 0, "Doom Blade", Target::Object(satyr));
            assert_eq!(zone(&g, satyr), Zone::Graveyard);
            if leaves {
                g.concede(0);
            }
            turn_of(&mut g, 4, 1);
            let want = if leaves { Zone::Graveyard } else { Zone::Hand };
            assert_eq!(zone(&g, satyr), want, "{name}, {leaves}");
            turn_of(&mut g, 5, 2);
            assert_eq!(zone(&g, satyr), want, "{name}, {leaves}: nor later");
        }
    }
}

// ---------------------------------------------------------------- Vihaan, Goldwaker

/// Vihaan's combat trigger, answered with `f`: your Treasure, your rogue, the others' Treasures.
fn vihaan(n: usize, f: impl FnMut(&Game) -> Action) -> (Game, ObjId, Vec<ObjId>) {
    let mut g = multi(n);
    let v = put(&mut g, 0, "Vihaan, Goldwaker");
    let looter = put(&mut g, 0, "Merfolk Looter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let k = Keywords::VIGILANCE.with(Keywords::HASTE);
    assert!(g.keywords(looter).has(k));
    assert!(!g.keywords(v).has(Keywords::HASTE) && !g.keywords(bears).has(Keywords::HASTE));
    let mine = token(&mut g, 0, TREASURE);
    let theirs = (1..n).map(|p| token(&mut g, p, TREASURE)).collect();
    advance(&mut g, |g| g.step == Step::BeginCombat && !g.items.is_empty());
    run(&mut g, f);
    (g, mine, theirs)
}

#[test]
fn vihaan_goldwaker_at_four_seats() {
    let (mut g, mine, theirs) = vihaan(4, yes_or_first);
    let t = g.types_of(mine);
    assert!(t.creature && t.artifact);
    assert_eq!(pt(&g, mine), (3, 3));
    for s in [TREASURE, "Construct", "Assassin"] {
        assert!(g.has_subtype(mine, s), "{s}");
    }
    // An outlaw now.
    let k = Keywords::VIGILANCE.with(Keywords::HASTE);
    assert!(g.keywords(mine).has(k));
    for x in theirs {
        assert!(!g.types_of(x).creature);
    }
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(mine).creature && !g.has_subtype(mine, "Assassin"));
    assert!(!g.keywords(mine).has(Keywords::HASTE));
}

#[test]
fn vihaan_may_leave_the_treasures() {
    let (g, mine, _) = vihaan(2, no_or_first);
    assert!(!g.types_of(mine).creature);
}

/// "Treasures you control", Vihaan too if he became one with the ability on the stack.
#[test]
fn vihaan_may_be_a_treasure_himself() {
    let mut g = game2();
    let v = put(&mut g, 0, "Vihaan, Goldwaker");
    advance(&mut g, |g| g.step == Step::BeginCombat && !g.items.is_empty());
    let aura = put(&mut g, 1, "Minimus Containment");
    g.objects[aura.0 as usize].attached_to = Some((v, g.obj(v).zcc));
    put(&mut g, 1, "Grizzly Bears"); // things settle
    let t = g.types_of(v);
    assert!(t.artifact && !t.creature && g.has_subtype(v, TREASURE));
    run(&mut g, yes_or_first);
    let t = g.types_of(v);
    assert!(t.artifact && t.creature && t.legendary);
    for s in [TREASURE, "Construct", "Assassin"] {
        assert!(g.has_subtype(v, s), "{s}");
    }
    assert_eq!(pt(&g, v), (3, 3));
}

// ---------------------------------------------------------------- The Bears of Littjara

#[test]
fn the_bears_of_littjara() {
    for n in [2, 4] {
        let mut g = multi(n);
        let changeling = put(&mut g, 0, "Chomping Changeling");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Chomping Changeling");
        let dragon = put(&mut g, n - 1, "Shivan Dragon");
        let saga = hand(&mut g, 0, "The Bears of Littjara");
        cast_with(&mut g, saga, first);
        let made = tokens(&g, 0, "Shapeshifter");
        assert_eq!(made.len(), 1);
        let shifter = made[0];
        assert_eq!(pt(&g, shifter), (2, 2));
        assert_eq!(g.colors_of(shifter), [false, true, false, false, false]);
        assert!(g.has_subtype(shifter, "Elf"));

        advance(&mut g, choosing);
        assert_eq!(g.turn, 3 + n as u32);
        let offered = object_targets(&g);
        assert!(offered.contains(&shifter) && offered.contains(&changeling));
        assert!(!offered.contains(&bears) && !offered.contains(&theirs));
        run(&mut g, pick_all(vec![shifter, changeling]));
        assert_eq!(
            [shifter, changeling, bears].map(|x| pt(&g, x)),
            [(4, 4), (4, 4), (2, 2)]
        );

        // For good. Two of power 4 deal 8; the bears nothing.
        advance(&mut g, choosing);
        assert_eq!(g.turn, 3 + 2 * n as u32);
        assert_eq!(pt(&g, shifter), (4, 4));
        let offered = object_targets(&g);
        assert!(offered.contains(&dragon) && offered.contains(&bears));
        run(&mut g, pick_all(vec![dragon]));
        assert_eq!(zone(&g, dragon), Zone::Graveyard);
        assert_eq!(zone(&g, saga), Zone::Graveyard);
    }
}

#[test]
fn the_bears_deal_their_own_power_and_the_weak_none() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Shivan Dragon");
        put(&mut g, 0, "Grizzly Bears");
        let wall = put(&mut g, n - 1, "The Walls of Ba Sing Se"); // 0/30
        let saga = hand(&mut g, 0, "The Bears of Littjara");
        cast_with(&mut g, saga, first);
        // No Shapeshifter chosen for II.
        advance(&mut g, choosing);
        run(&mut g, no_or_first);
        assert_eq!(pt(&g, tokens(&g, 0, "Shapeshifter")[0]), (2, 2));
        advance(&mut g, choosing);
        run(&mut g, pick_all(vec![wall]));
        assert_eq!(g.objects[wall.0 as usize].damage, 5);
        assert_eq!(zone(&g, mine), Zone::Battlefield);
    }
}

// ---------------------------------------------------------------- Dune Chanter

/// Whether every untapped land of `p` (all basic) taps for any color.
fn any_color(g: &Game, p: usize) -> bool {
    let sources = g.mana_sources(p);
    assert!(!sources.is_empty());
    sources.iter().all(|(_, m)| m.colors == [true; 5])
}

#[test]
fn dune_chanter() {
    let mut g = multi(4);
    let forest = named(&g, 0, "Forest")[0];
    let theirs = named(&g, 1, "Forest")[0];
    let elsewhere = [hand(&mut g, 0, "Island"), graveyard(&mut g, 0, "Swamp")];
    let not_yours = graveyard(&mut g, 2, "Swamp");
    let spell = graveyard(&mut g, 0, "Lightning Bolt");
    let library = g.players[0].library[0];
    assert!(!g.has_subtype(forest, "Desert"));
    let c = hand(&mut g, 0, "Dune Chanter");
    cast_with(&mut g, c, first);
    let last = named(&g, 0, "Forest")[4];
    for x in [last, elsewhere[0], elsewhere[1], library] {
        assert!(g.has_subtype(x, "Desert"));
    }
    assert!(g.has_subtype(last, "Forest") && g.has_subtype(elsewhere[0], "Island"));
    for x in [theirs, not_yours, spell, c] {
        assert!(!g.has_subtype(x, "Desert"));
    }
    turn_of(&mut g, 4, 1);
    assert!(any_color(&g, 0) && !any_color(&g, 1));
    // Gone with it.
    zap(&mut g, 1, "Doom Blade", Target::Object(c));
    for x in [last, elsewhere[1], library] {
        assert!(!g.has_subtype(x, "Desert"));
    }
    assert!(!any_color(&g, 0));
}

#[test]
fn dune_chanter_mills_for_life() {
    let mut g = game2();
    let c = put(&mut g, 0, "Dune Chanter");
    g.add_card(0, cid("Lightning Bolt"), Zone::Library); // on top
    let (before, buried) = (life(&g), g.players[0].graveyard.len());
    activate(&mut g, c, 0, vec![]);
    assert_eq!(g.players[0].graveyard.len(), buried + 2);
    assert_eq!(life(&g), [before[0] + 1, before[1]]);
}

#[test]
fn dune_chanter_and_blood_moon_follow_timestamps() {
    let mut g = game2();
    let citadel = put(&mut g, 0, "Darksteel Citadel");
    let forest = named(&g, 0, "Forest")[0];
    let c = hand(&mut g, 0, "Dune Chanter");
    cast_with(&mut g, c, first);
    assert!(g.has_subtype(citadel, "Desert"));
    let moon = hand(&mut g, 0, "Blood Moon");
    cast_with(&mut g, moon, first);
    assert!(g.has_subtype(citadel, "Mountain") && !g.has_subtype(citadel, "Desert"));
    assert!(g.has_subtype(forest, "Desert")); // a basic land
    let c = hand(&mut g, 0, "Dune Chanter");
    cast_with(&mut g, c, first);
    assert!(g.has_subtype(citadel, "Mountain") && g.has_subtype(citadel, "Desert"));
}

/// The colors land `x` of `p` can be tapped for.
fn taps_for(g: &Game, p: usize, x: ObjId) -> [bool; 5] {
    let sources = g.mana_sources(p);
    let mut own = sources.iter().filter(|s| s.0 == x);
    let m = own.next().expect("it taps for mana").1;
    assert!(own.next().is_none());
    m.colors
}

/// CR 305.7: "Note that this doesn't remove any abilities that were granted to the land by other
/// effects." Blood Moon applies in layer 4, what gives the ability in layer 6, whichever is older.
#[test]
fn a_land_under_blood_moon_keeps_the_mana_ability_it_was_given() {
    for n in [2, 4] {
        for giver in [
            "Dune Chanter",
            "Chromatic Lantern",
            "Joiner Adept",
            "Great Divide Guide",
        ] {
            for moon_first in [false, true] {
                let mut g = multi(n);
                let citadel = put(&mut g, 0, "Darksteel Citadel");
                let theirs = put(&mut g, n - 1, "Darksteel Citadel");
                let order = if moon_first {
                    ["Blood Moon", giver]
                } else {
                    [giver, "Blood Moon"]
                };
                for name in order {
                    let c = hand(&mut g, 0, name);
                    cast_with(&mut g, c, first);
                }
                assert_eq!(taps_for(&g, 0, citadel), [true; 5], "{order:?}");
                assert_eq!(taps_for(&g, n - 1, theirs), RED, "{order:?}");
                assert!(g.has_subtype(citadel, "Mountain"));
                // Gone with what gave it.
                let gone = named(&g, 0, giver)[0];
                g.battlefield.retain(|&x| x != gone);
                g.objects[gone.0 as usize].zone = Zone::Exile;
                assert_eq!(taps_for(&g, 0, citadel), RED, "{order:?}");
            }
        }
    }
}

#[test]
fn urban_utopia_on_a_land_under_blood_moon() {
    for n in [2, 4] {
        let mut g = multi(n);
        let citadel = put(&mut g, 0, "Darksteel Citadel");
        let other = put(&mut g, 0, "Darksteel Citadel");
        put(&mut g, 0, "Blood Moon");
        zap(&mut g, 0, "Urban Utopia", Target::Object(citadel));
        assert_eq!(taps_for(&g, 0, citadel), [true; 5]);
        assert_eq!(taps_for(&g, 0, other), RED);
    }
}

/// What such a land could produce (CR 106.7), for Fellwar Stone.
#[test]
fn a_given_mana_ability_under_blood_moon_counts_for_other_players() {
    for n in [2, 4] {
        for (giver, colors) in [(None, RED), (Some("Chromatic Lantern"), [true; 5])] {
            let mut g = game_with(n, 0);
            let stone = put(&mut g, 1, "Fellwar Stone");
            put(&mut g, 0, "Darksteel Citadel");
            put(&mut g, 0, "Blood Moon");
            if let Some(name) = giver {
                put(&mut g, 0, name);
            }
            assert_eq!(taps_for(&g, 1, stone), colors, "{n} seats, {giver:?}");
        }
    }
}

// ---------------------------------------------------------------- Exterminatus

#[test]
fn exterminatus_at_four_seats() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Avacyn, Angel of Hope");
    let my_ring = put(&mut g, 0, "Sol Ring");
    let mut theirs = Vec::new();
    let mut lands = vec![put(&mut g, 0, "Darksteel Citadel")];
    for p in 1..4 {
        theirs.push(put(&mut g, p, "Avacyn, Angel of Hope"));
        theirs.push(put(&mut g, p, "Grizzly Bears"));
        theirs.push(put(&mut g, p, "Darksteel Plate"));
        lands.push(put(&mut g, p, "Darksteel Citadel"));
    }
    let c = hand(&mut g, 0, "Exterminatus");
    cast_with(&mut g, c, first);
    for x in theirs {
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    for x in lands.into_iter().chain([mine, my_ring]) {
        assert_eq!(zone(&g, x), Zone::Battlefield);
    }
}

#[test]
fn exterminatus_takes_what_was_given_in_response() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Exterminatus");
    let save = hand(&mut g, 1, "Heroic Intervention");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(save));
    settle(&mut g);
    assert_eq!([mine, theirs].map(|x| zone(&g, x)), [Zone::Graveyard; 2]);
}

/// Puts `x` at the end of the battlefield's list, so that everything else comes before it.
fn newest(g: &mut Game, x: ObjId) {
    g.battlefield.retain(|&y| y != x);
    g.battlefield.push(x);
}

/// All of it is destroyed at once (CR 608.2f), so umbra armor saves the enchanted creature (CR
/// 702.89a) although its Aura is destroyed as well, in whatever order they entered.
#[test]
fn exterminatus_and_umbra_armor() {
    for n in [2, 4] {
        for creature_last in [false, true] {
            let mut g = multi(n);
            let mine = put(&mut g, 0, "Grizzly Bears");
            let theirs = put(&mut g, n - 1, "Grizzly Bears");
            let plain = put(&mut g, n - 1, "Grizzly Bears");
            for x in [mine, theirs, theirs] {
                zap(&mut g, 0, "Hyena Umbra", Target::Object(x));
            }
            let auras = named(&g, 0, "Hyena Umbra");
            assert_eq!(auras.len(), 3);
            if creature_last {
                newest(&mut g, mine);
                newest(&mut g, theirs);
            }
            g.objects[theirs.0 as usize].damage = 1;
            let c = hand(&mut g, 0, "Exterminatus");
            cast_with(&mut g, c, first);
            assert_eq!(
                [mine, theirs].map(|x| zone(&g, x)),
                [Zone::Battlefield; 2],
                "{n} seats, {creature_last}"
            );
            assert_eq!(g.objects[theirs.0 as usize].damage, 0);
            assert_eq!(zone(&g, plain), Zone::Graveyard);
            for a in auras {
                assert_eq!(zone(&g, a), Zone::Graveyard);
                assert_eq!(g.players[0].graveyard.iter().filter(|&&x| x == a).count(), 1);
            }
        }
    }
}

/// Umbra Mystic is destroyed at the same time as the creature its ability saves.
#[test]
fn exterminatus_and_umbra_mystic() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mystic = put(&mut g, 0, "Umbra Mystic");
        let bears = put(&mut g, 0, "Grizzly Bears");
        zap(&mut g, 0, "Stoneskin", Target::Object(bears));
        newest(&mut g, bears);
        let c = hand(&mut g, 0, "Exterminatus");
        cast_with(&mut g, c, first);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
        assert_eq!(zone(&g, mystic), Zone::Graveyard);
        assert!(named(&g, 0, "Stoneskin").is_empty());
    }
}

// ---------------------------------------------------------------- Eight-and-a-Half-Tails

#[test]
fn eight_and_a_half_tails_whitens_a_permanent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let fox = put(&mut g, 0, "Eight-and-a-Half-Tails");
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        activate(&mut g, fox, 1, vec![Target::Object(bears)]);
        assert_eq!(g.colors_of(bears), WHITE);
        turn_of(&mut g, 4, 1);
        assert_eq!(g.colors_of(bears), GREEN);
    }
}

#[test]
fn eight_and_a_half_tails_turns_a_spell_away() {
    for n in [2, 4] {
        let mut g = multi(n);
        let fox = put(&mut g, 0, "Eight-and-a-Half-Tails");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        // Only a permanent you control.
        act(&mut g, Action::Activate(fox, 0));
        assert!(!object_targets(&g).contains(&theirs));
        run(&mut g, pick(vec![Target::Object(bears)]));
        // A white spell can't target it.
        let swords = hand(&mut g, 0, "Swords to Plowshares");
        act(&mut g, Action::Cast(swords));
        let offered = object_targets(&g);
        assert!(offered.contains(&theirs) && !offered.contains(&bears));
        run(&mut g, pick(vec![Target::Object(theirs)]));
        // A red one can, until it's white.
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Object(bears)));
        assert_eq!(g.colors_of(bolt), RED);
        act(&mut g, Action::Activate(fox, 1));
        run(&mut g, pick(vec![Target::Object(bolt)]));
        assert_eq!(
            (zone(&g, bears), g.objects[bears.0 as usize].damage),
            (Zone::Battlefield, 0)
        );
        assert_eq!((zone(&g, bolt), g.colors_of(bolt)), (Zone::Graveyard, RED));
    }
}

#[test]
fn a_whitened_spell_becomes_a_white_permanent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let fox = put(&mut g, 0, "Eight-and-a-Half-Tails");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(bears));
        act(&mut g, Action::Activate(fox, 1));
        act(&mut g, Action::Target(Target::Object(bears)));
        while zone(&g, bears) == Zone::Stack {
            if g.items.len() == 1 {
                assert_eq!(g.colors_of(bears), WHITE);
            }
            act(&mut g, Action::PassPriority);
        }
        assert_eq!((zone(&g, bears), g.colors_of(bears)), (Zone::Battlefield, WHITE));
        turn_of(&mut g, 4, 1);
        assert_eq!(g.colors_of(bears), GREEN);
    }
}

// ---------------------------------------------------------------- Curse of Conformity

fn curse(g: &mut Game, q: usize) {
    zap(g, 0, "Curse of Conformity", Target::Player(q));
}

#[test]
fn curse_of_conformity_at_four_seats() {
    let mut g = multi(4);
    let cursed = put(&mut g, 2, "Grizzly Bears");
    let changeling = put(&mut g, 2, "Chomping Changeling");
    let legend = put(&mut g, 2, "Kirri, Talented Sprout");
    let others = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears")];
    counters(&mut g, cursed, 1);
    curse(&mut g, 2);
    assert_eq!([cursed, changeling].map(|x| pt(&g, x)), [(4, 4), (3, 3)]);
    assert!(!g.has_subtype(cursed, "Bear"));
    assert!(!g.has_subtype(changeling, "Shapeshifter") && !g.has_subtype(changeling, "Plant"));
    assert_eq!(pt(&g, legend), (0, 3));
    assert!(g.has_subtype(legend, "Plant"));
    for x in others {
        assert_eq!(pt(&g, x), (2, 2));
        assert!(g.has_subtype(x, "Bear"));
    }
}

#[test]
fn curse_of_conformity_follows_timestamps() {
    for newer in [false, true] {
        let mut g = game2();
        let elf = put(&mut g, 1, "Llanowar Elves");
        if newer {
            curse(&mut g, 1);
        }
        let kudo = hand(&mut g, 0, "Kudo, King Among Bears");
        cast_with(&mut g, kudo, first);
        if !newer {
            curse(&mut g, 1);
        }
        assert_eq!(pt(&g, elf), if newer { (2, 2) } else { (3, 3) });
        assert_eq!(g.has_subtype(elf, "Bear"), newer);
        assert!(!g.has_subtype(elf, "Elf"));
    }
}

/// CR 303.4c, 704.5m: an Aura on a player who has left goes to its owner's graveyard, whichever
/// Aura it is.
#[test]
fn a_curse_goes_when_the_enchanted_player_leaves() {
    for name in ["Curse of Conformity", "Curse of Opulence"] {
        let mut g = multi(4);
        let bears = put(&mut g, 1, "Grizzly Bears");
        zap(&mut g, 0, name, Target::Player(2));
        let c = named(&g, 0, name)[0];
        g.concede(1);
        settle(&mut g);
        act(&mut g, Action::PassPriority);
        assert_eq!(zone(&g, c), Zone::Battlefield, "{name}: another player left");
        assert_ne!(zone(&g, bears), Zone::Battlefield);
        g.concede(2);
        advance(&mut g, |g| g.turn == 4);
        assert_eq!(zone(&g, c), Zone::Graveyard, "{name}");
        assert!(g.players[0].graveyard.contains(&c));
    }
}

// ---------------------------------------------------------------- Extraction Integrant

/// Seat 0's attack on turn 3: (attacker, the seat it attacks), then each defending seat's blocks as
/// (blocker, attacker). What that triggers has resolved, before damage.
fn fight(g: &mut Game, attacks: &[(ObjId, usize)], blocks: &[(ObjId, ObjId)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in attacks {
        let a = if g.n_players() == 2 {
            Action::Attack(c)
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::DeclareBlockers
        || !g.items.is_empty()
        || !g.triggered.is_empty()
        || !matches!(g.pending, Pending::Priority(_))
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => {
                let l = g.legal_actions();
                blocks
                    .iter()
                    .map(|&(blocker, attacker)| Action::Block { blocker, attacker })
                    .find(|b| l.contains(b))
                    .unwrap_or(Action::FinishBlocks)
            }
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

#[test]
fn extraction_integrant() {
    let mut g = game2();
    let integrant = put(&mut g, 0, "Extraction Integrant");
    let golem = put(&mut g, 0, "Cathodion"); // 3/3
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Cathodion");
    for x in [integrant, golem] {
        assert!(g.keywords(x).has(Keywords::MENACE));
    }
    for x in [bears, theirs] {
        assert!(!g.keywords(x).has(Keywords::MENACE));
    }
    let two = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears")];
    let elf = put(&mut g, 1, "Llanowar Elves");
    let lone = put(&mut g, 1, "Grizzly Bears");
    let idle = put(&mut g, 1, "Grizzly Bears");
    fight(
        &mut g,
        &[(golem, 1), (bears, 1)],
        &[(two[0], golem), (two[1], golem), (elf, golem), (lone, bears)],
    );
    // Once for each creature that blocks it; not for one blocking your other creatures.
    assert_eq!(two.map(|x| pt(&g, x)), [(1, 1), (1, 1)]);
    assert_eq!(zone(&g, elf), Zone::Graveyard);
    assert_eq!([lone, idle].map(|x| pt(&g, x)), [(2, 2), (2, 2)]);
    assert_eq!(pt(&g, golem), (3, 3));
    // Until end of turn.
    let mut g = game2();
    let integrant = put(&mut g, 0, "Extraction Integrant");
    let big = [put(&mut g, 1, "Cathodion"), put(&mut g, 1, "Cathodion")];
    fight(
        &mut g,
        &[(integrant, 1)],
        &[(big[0], integrant), (big[1], integrant)],
    );
    assert_eq!(big.map(|x| pt(&g, x)), [(2, 2), (2, 2)]);
    turn_of(&mut g, 4, 1);
    assert_eq!(big.map(|x| pt(&g, x)), [(3, 3), (3, 3)]);
}

#[test]
fn extraction_integrant_at_four_seats() {
    let mut g = multi(4);
    let one = put(&mut g, 0, "Extraction Integrant");
    put(&mut g, 0, "Extraction Integrant"); // each gives its own
    let golem = put(&mut g, 0, "Cathodion");
    let at_one = [put(&mut g, 1, "Cathodion"), put(&mut g, 1, "Cathodion")];
    let at_three = [put(&mut g, 3, "Cathodion"), put(&mut g, 3, "Cathodion")];
    fight(
        &mut g,
        &[(one, 1), (golem, 3)],
        &[
            (at_one[0], one),
            (at_one[1], one),
            (at_three[0], golem),
            (at_three[1], golem),
        ],
    );
    for x in at_one.into_iter().chain(at_three) {
        assert_eq!(pt(&g, x), (1, 1));
    }
}

#[test]
fn an_integrants_trigger_outlives_it() {
    let mut g = game2();
    let integrant = put(&mut g, 0, "Extraction Integrant");
    let big = [put(&mut g, 1, "Cathodion"), put(&mut g, 1, "Cathodion")];
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(integrant));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    for blocker in big {
        act(
            &mut g,
            Action::Block {
                blocker,
                attacker: integrant,
            },
        );
    }
    act(&mut g, Action::FinishBlocks);
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = first(&g);
        act(&mut g, a);
    }
    assert_eq!(g.items.len(), 2);
    zap(&mut g, 0, "Lightning Bolt", Target::Object(integrant));
    assert_eq!(zone(&g, integrant), Zone::Graveyard);
    assert_eq!(big.map(|x| pt(&g, x)), [(2, 2), (2, 2)]);
}

/// A copy with exceptions (game/w3c_c.rs) that's given an ability is still what its exceptions made it.
#[test]
fn an_integrant_leaves_a_copys_exceptions() {
    let mut g = game2();
    put(&mut g, 0, "Extraction Integrant");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let synth = hand(&mut g, 0, "Synth Infiltrator");
    cast_with(&mut g, synth, |g| {
        let a = Action::Pick(bears);
        if g.legal_actions().contains(&a) {
            a
        } else {
            first(g)
        }
    });
    let given = |g: &Game| {
        let is = |t: &&bolt_core::Trigger| t.when == bolt_core::When::W4cRest2CreatureBlocksThis;
        g.def_of(synth).triggers.iter().filter(is).count()
    };
    assert_eq!((g.def_of(synth).name.as_str(), given(&g)), ("Grizzly Bears", 1));
    assert!(g.types_of(synth).artifact && g.keywords(synth).has(Keywords::MENACE));
    assert!(g.has_subtype(synth, "Synth") && g.has_subtype(synth, "Bear"));
    turn_of(&mut g, 4, 1);
    assert!(g.types_of(synth).artifact && given(&g) == 1, "and it stays so");
}

// ---------------------------------------------------------------- Tyranid Prime

#[test]
fn tyranid_prime() {
    for n in [2, 4] {
        let mut g = multi(n);
        let prime = put(&mut g, 0, "Tyranid Prime"); // 0/4
        let elf = put(&mut g, 0, "Llanowar Elves");
        let theirs = put(&mut g, n - 1, "Llanowar Elves");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bears, first);
        // 2 power beats the Prime's 0 and the Elves' 1; the Bears don't evolve themselves.
        assert_eq!([prime, elf].map(|x| pt(&g, x)), [(1, 5), (2, 2)]);
        assert_eq!([bears, theirs].map(|x| pt(&g, x)), [(2, 2), (1, 1)]);
        let golem = hand(&mut g, 0, "Cathodion"); // 3/3
        cast_with(&mut g, golem, first);
        assert_eq!([prime, elf, bears].map(|x| pt(&g, x)), [(2, 6), (3, 3), (3, 3)]);
        let last = hand(&mut g, 0, "Llanowar Elves"); // smaller than each
        cast_with(&mut g, last, first);
        assert_eq!([prime, elf, bears].map(|x| pt(&g, x)), [(2, 6), (3, 3), (3, 3)]);
    }
}

/// "Whenever a creature you control enters, if that creature's power is greater ...": no trigger at
/// all for a smaller one (CR 603.4, 702.100a).
#[test]
#[ignore = "every card with evolve: lane bugs59 mends it"]
fn tyranid_primes_evolve_doesnt_trigger_for_a_smaller_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Tyranid Prime"); // 0/4
        put(&mut g, 0, "Grizzly Bears");
        let small = hand(&mut g, 0, "Kirri, Talented Sprout"); // 0/3
        act(&mut g, Action::Cast(small));
        while zone(&g, small) == Zone::Stack {
            act(&mut g, Action::PassPriority);
        }
        // Its toughness is greater than the Bears' 2, so they evolve; the Prime doesn't.
        assert_eq!(g.items.len(), 1, "{n} seats");
    }
}
