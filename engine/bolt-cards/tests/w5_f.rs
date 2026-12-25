//! Cards push 5, lane F. Scripts in src/scripts/w5_f.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// Passes until `done`, answering anything but priority, attacks and blocks with `f`.
fn advance_with(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn on(x: ObjId) -> Target {
    Target::Object(x)
}

fn graveyard_count(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

#[test]
fn imperious_inkmage_surveils_two() {
    supported("Imperious Inkmage");
    let mut g = game2();
    let lib = g.players[0].library.len();
    let gy = graveyard_count(&g, 0);
    let ink = hand(&mut g, 0, "Imperious Inkmage");
    act(&mut g, Action::Cast(ink));
    let mut first = true;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            // The first card to the graveyard, the second stays on top.
            let a = if first { Action::Yes } else { Action::No };
            first = false;
            a
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(ink).zone, Zone::Battlefield);
    assert_eq!(graveyard_count(&g, 0), gy + 1);
    assert_eq!(g.players[0].library.len(), lib - 1);
}

#[test]
fn summon_shiva_stuns_then_draws_for_opponents_tapped_creatures_at_four_seats() {
    supported("Summon: Shiva");
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Jibbirik Omnivore");
    let far = put(&mut g, 2, "Highborn Vampire");
    let near = put(&mut g, 1, "Fire Elemental");
    let last = put(&mut g, 3, "Jibbirik Omnivore");
    let shiva = hand(&mut g, 0, "Summon: Shiva");
    act(&mut g, Action::Cast(shiva));
    run(&mut g, |g| {
        let offered = object_targets(g);
        assert!(!offered.contains(&mine) && offered.contains(&far) && offered.contains(&near));
        Action::Target(on(far))
    });
    assert!(g.obj(far).tapped);
    assert_eq!(g.obj(far).stun, 1);
    assert!(!g.obj(near).tapped && !g.obj(last).tapped);
    // Chapter II on seat 0's next turn (turn 7).
    turn_of(&mut g, 7, 0);
    assert_eq!(g.obj(shiva).zone, Zone::Battlefield);
    // Before chapter III: two of the opponents' creatures tapped, one of them not.
    turn_of(&mut g, 10, 3);
    for x in [far, near, last] {
        g.objects[x.0 as usize].tapped = false;
        g.objects[x.0 as usize].stun = 0;
    }
    g.objects[near.0 as usize].tapped = true;
    g.objects[last.0 as usize].tapped = true;
    let cards = g.players[0].hand.len();
    turn_of(&mut g, 11, 0);
    // The draw step's card and two for chapter III; then the Saga is sacrificed.
    assert_eq!(g.players[0].hand.len(), cards + 3);
    assert_eq!(g.obj(shiva).zone, Zone::Graveyard);
}

#[test]
fn kazuuls_toll_collector_attaches_your_equipment_to_itself() {
    supported("Kazuul's Toll Collector");
    let mut g = game2();
    let ogre = put(&mut g, 0, "Kazuul's Toll Collector");
    let sword = put(&mut g, 0, "Bonesplitter");
    let theirs = put(&mut g, 1, "Bonesplitter");
    act(&mut g, Action::Activate(ogre, 0));
    run(&mut g, |g| {
        let offered = object_targets(g);
        assert!(offered.contains(&sword) && !offered.contains(&theirs));
        Action::Target(on(sword))
    });
    assert_eq!(g.obj(sword).attached_to.map(|a| a.0), Some(ogre));
    assert_eq!(g.power(ogre), 5);
}

#[test]
fn cosmic_spider_man_gives_other_spiders_his_keywords_at_combat() {
    supported("Cosmic Spider-Man");
    let mut g = game2();
    let peter = put(&mut g, 0, "Cosmic Spider-Man");
    let spider = put(&mut g, 0, "Penumbra Spider");
    let other = put(&mut g, 0, "Jibbirik Omnivore");
    let theirs = put(&mut g, 1, "Penumbra Spider");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for k in [
        Keywords::FLYING,
        Keywords::FIRST_STRIKE,
        Keywords::TRAMPLE,
        Keywords::LIFELINK,
        Keywords::HASTE,
    ] {
        assert!(g.keywords(spider).has(k));
        assert!(!g.keywords(other).has(k));
        assert!(!g.keywords(theirs).has(k));
    }
    for k in [Keywords::FLYING, Keywords::LIFELINK] {
        assert!(g.keywords(peter).has(k));
    }
    // Until end of turn.
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(spider).has(Keywords::FIRST_STRIKE));
}

#[test]
fn mechan_assembler_makes_one_robot_each_turn_for_another_artifact() {
    supported("Mechan Assembler");
    let mut g = game2();
    let robots = |g: &Game| tokens(g, 0, "Robot").len();
    let me = hand(&mut g, 0, "Mechan Assembler");
    cast_with(&mut g, me, first);
    assert_eq!(robots(&g), 0, "its own entering isn't another artifact");
    let a = hand(&mut g, 0, "Bonesplitter");
    cast_with(&mut g, a, first);
    assert_eq!(robots(&g), 1);
    let b = hand(&mut g, 0, "Bonesplitter");
    cast_with(&mut g, b, first);
    assert_eq!(robots(&g), 1, "only once each turn");
    let r = tokens(&g, 0, "Robot")[0];
    assert_eq!((g.power(r), g.toughness(r)), (2, 2));
    assert!(g.def_of(r).types.artifact && g.def_of(r).types.creature);
    // A new turn, a new Robot.
    turn_of(&mut g, 5, 0);
    let c = hand(&mut g, 0, "Bonesplitter");
    cast_with(&mut g, c, first);
    assert_eq!(robots(&g), 2);
}

#[test]
fn visionarys_dance_makes_two_fliers_or_digs_from_hand() {
    supported("Visionary's Dance");
    let mut g = game2();
    let dance = hand(&mut g, 0, "Visionary's Dance");
    cast_with(&mut g, dance, first);
    let made = tokens(&g, 0, "Elemental");
    assert_eq!(made.len(), 2);
    for &e in &made {
        assert_eq!((g.power(e), g.toughness(e)), (3, 3));
        assert!(g.keywords(e).has(Keywords::FLYING));
        assert_eq!(g.def_of(e).colors, [false, true, false, true, false]);
    }
    let other = hand(&mut g, 0, "Visionary's Dance");
    let cards = g.players[0].hand.len();
    let gy = graveyard_count(&g, 0);
    act(&mut g, Action::Activate(other, 0));
    settle(&mut g);
    // The Dance discarded, one card taken, the other into the graveyard.
    assert_eq!(g.obj(other).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), cards);
    assert_eq!(graveyard_count(&g, 0), gy + 2);
}

#[test]
fn conciliators_duelist_drains_everyone_and_flickers_on_repartee_at_four_seats() {
    supported("Conciliator's Duelist");
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Jibbirik Omnivore");
    let far = put(&mut g, 2, "Highborn Vampire");
    let cards = g.players[0].hand.len();
    let duelist = hand(&mut g, 0, "Conciliator's Duelist");
    cast_with(&mut g, duelist, first);
    assert_eq!(g.players[0].hand.len(), cards + 1, "drew one");
    assert_eq!(life(&g), vec![39, 39, 39, 39]);
    // An instant that targets a creature: exile the far opponent's Vampire until the end step
    // (the Bolt then has no legal target).
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Target(on(far))) {
            Action::Target(on(far))
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    assert_eq!(g.obj(far).zone, Zone::Exile);
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 3);
    let back = named(&g, 2, "Highborn Vampire");
    assert_eq!(back.len(), 1, "back under its owner's control");
}

#[test]
fn combustion_technique_counts_lessons_and_exiles() {
    supported("Combustion Technique");
    let mut g = game2();
    let big = put(&mut g, 1, "Fire Elemental");
    let tech = hand(&mut g, 0, "Combustion Technique");
    cast_with(&mut g, tech, pick(vec![on(big)]));
    assert_eq!(g.obj(big).damage, 2, "2 plus no Lessons");
    assert_eq!(g.obj(big).zone, Zone::Battlefield);
    // Two Lessons in the graveyard (the first Technique and another): 4 damage, and it's exiled.
    graveyard(&mut g, 0, "Abandon Attachments");
    let other = put(&mut g, 1, "Fire Elemental");
    let tech2 = hand(&mut g, 0, "Combustion Technique");
    cast_with(&mut g, tech2, pick(vec![on(other)]));
    assert_eq!(g.obj(other).zone, Zone::Exile);
}

#[test]
fn oblivion_crown_gives_a_discard_pump() {
    supported("Oblivion Crown");
    let mut g = game2();
    let bear = put(&mut g, 0, "Jibbirik Omnivore");
    let crown = hand(&mut g, 0, "Oblivion Crown");
    cast_with(&mut g, crown, pick(vec![on(bear)]));
    assert_eq!(g.obj(crown).attached_to.map(|a| a.0), Some(bear));
    let fodder = hand(&mut g, 0, "Fire Elemental");
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::ActivateWith(x, _, v) if *x == bear && *v == fodder))
        .expect("the granted ability");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard);
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 3));
}

#[test]
fn leaves_from_the_vine_mills_grows_and_draws_with_a_creature_card() {
    supported("Leaves from the Vine");
    let mut g = game2();
    let a = put(&mut g, 0, "Jibbirik Omnivore");
    let b = put(&mut g, 0, "Highborn Vampire");
    let gy = graveyard_count(&g, 0);
    let saga = hand(&mut g, 0, "Leaves from the Vine");
    cast_with(&mut g, saga, first);
    assert_eq!(graveyard_count(&g, 0), gy + 3);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    // Chapter II: one counter on each of two creatures.
    let mut picked: Vec<ObjId> = vec![];
    advance_with(
        &mut g,
        |g| (g.turn, g.step) == (5, Step::Main1) && g.items.is_empty() && g.pending == Pending::Priority(0),
        |g| {
            if !matches!(g.pending, Pending::ChooseTarget(_)) {
                return first(g);
            }
            let x = *object_targets(g)
                .iter()
                .find(|x| !picked.contains(*x))
                .expect("a target");
            picked.push(x);
            Action::Target(on(x))
        },
    );
    assert_eq!((g.obj(a).counters, g.obj(b).counters), (1, 1));
    // Chapter III: the milled cards are lands; a creature card makes it draw.
    graveyard(&mut g, 0, "Fire Elemental");
    let lib = g.players[0].library.len();
    turn_of(&mut g, 7, 0);
    assert_eq!(
        g.players[0].library.len(),
        lib - 2,
        "the draw step and chapter III"
    );
    assert_eq!(g.obj(saga).zone, Zone::Graveyard);
}

#[test]
fn yuriko_shrinks_by_your_graveyard_or_surveils() {
    supported("Yuriko, Hope from the Shadows");
    let mut g = game2();
    for _ in 0..3 {
        graveyard(&mut g, 0, "Plains");
    }
    let big = put(&mut g, 1, "Fire Elemental");
    let yuriko = hand(&mut g, 0, "Yuriko, Hope from the Shadows");
    act(&mut g, Action::Cast(yuriko));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(0)) {
            Action::Mode(0)
        } else if l.contains(&Action::Target(on(big))) {
            Action::Target(on(big))
        } else {
            l[0]
        }
    });
    assert_eq!((g.power(big), g.toughness(big)), (2, 4));
    // The other mode: surveil 2.
    let lib = g.players[0].library.len();
    let again = hand(&mut g, 0, "Yuriko, Hope from the Shadows");
    act(&mut g, Action::Cast(again));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(1)) {
            Action::Mode(1)
        } else if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    assert_eq!(g.players[0].library.len(), lib - 2);
}

#[test]
fn ruinous_rampage_burns_each_opponent_or_exiles_small_artifacts_at_four_seats() {
    supported("Ruinous Rampage");
    let mut g = multi(4);
    let burn = hand(&mut g, 0, "Ruinous Rampage");
    act(&mut g, Action::CastModal(burn, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 37, 37, 37]);
    let small = put(&mut g, 2, "Bonesplitter");
    let mine = put(&mut g, 0, "Bonesplitter");
    let big = put(&mut g, 2, "Mechan Assembler");
    let exile = hand(&mut g, 0, "Ruinous Rampage");
    act(&mut g, Action::CastModal(exile, 1));
    settle(&mut g);
    assert_eq!((g.obj(small).zone, g.obj(mine).zone), (Zone::Exile, Zone::Exile));
    assert_eq!(g.obj(big).zone, Zone::Battlefield);
}

#[test]
fn southern_air_temple_counts_shrines() {
    supported("Southern Air Temple");
    let mut g = game2();
    put(&mut g, 0, "Northern Air Temple");
    let a = put(&mut g, 0, "Jibbirik Omnivore");
    let theirs = put(&mut g, 1, "Jibbirik Omnivore");
    let temple = hand(&mut g, 0, "Southern Air Temple");
    cast_with(&mut g, temple, first);
    assert_eq!(g.obj(a).counters, 2, "two Shrines");
    assert_eq!(g.obj(theirs).counters, 0);
    let other = hand(&mut g, 0, "Northern Air Temple");
    cast_with(&mut g, other, first);
    assert_eq!(g.obj(a).counters, 3, "another Shrine entered");
}

#[test]
fn jadzia_dax_grows_and_makes_green_mana_per_counter() {
    supported("Jadzia Dax, Living Legacy");
    let mut g = game2();
    let jadzia = put(&mut g, 0, "Jadzia Dax, Living Legacy");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(jadzia).counters, 1);
    assert_eq!(g.players[0].pool.len(), 1);
    turn_of(&mut g, 7, 0);
    assert_eq!(g.obj(jadzia).counters, 2);
    assert_eq!(g.players[0].pool.len(), 2);
    // Transfer Symbiont, from hand.
    let bear = put(&mut g, 0, "Jibbirik Omnivore");
    let other = hand(&mut g, 0, "Jadzia Dax, Living Legacy");
    act(&mut g, Action::Activate(other, 0));
    run(&mut g, pick(vec![on(bear)]));
    assert_eq!(g.obj(bear).counters, 2);
    assert_eq!(g.obj(other).zone, Zone::Graveyard);
}

#[test]
fn enter_the_avatar_state_makes_your_creature_an_avatar_with_four_keywords() {
    supported("Enter the Avatar State");
    let mut g = game2();
    let mine = put(&mut g, 0, "Jibbirik Omnivore");
    let theirs = put(&mut g, 1, "Jibbirik Omnivore");
    let spell = hand(&mut g, 0, "Enter the Avatar State");
    act(&mut g, Action::Cast(spell));
    run(&mut g, |g| {
        let offered = object_targets(g);
        assert!(offered.contains(&mine) && !offered.contains(&theirs));
        Action::Target(on(mine))
    });
    assert!(g.has_subtype(mine, "Avatar"));
    for k in [
        Keywords::FLYING,
        Keywords::FIRST_STRIKE,
        Keywords::LIFELINK,
        Keywords::HEXPROOF,
    ] {
        assert!(g.keywords(mine).has(k));
        assert!(!g.keywords(theirs).has(k));
    }
    assert_eq!(g.power(mine), 3, "no pump");
    turn_of(&mut g, 4, 1);
    assert!(!g.has_subtype(mine, "Avatar"));
    assert!(!g.keywords(mine).has(Keywords::FLYING));
}

#[test]
fn ignis_scientia_puts_a_land_tapped_and_cooks_creature_cards() {
    supported("Ignis Scientia");
    let mut g = game2();
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    let ignis = hand(&mut g, 0, "Ignis Scientia");
    act(&mut g, Action::Cast(ignis));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(forest)) {
            Action::Pick(forest)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
    assert!(g.obj(forest).tapped);

    let mut g = game2();
    let ignis = put(&mut g, 0, "Ignis Scientia");
    let beast = graveyard(&mut g, 1, "Jibbirik Omnivore");
    let land = graveyard(&mut g, 1, "Forest");
    act(&mut g, Action::Activate(ignis, 0));
    run(&mut g, pick(vec![on(land)]));
    assert_eq!(g.obj(land).zone, Zone::Exile);
    assert!(tokens(&g, 0, "Food").is_empty(), "a land: no Food");
    g.objects[ignis.0 as usize].tapped = false;
    act(&mut g, Action::Activate(ignis, 0));
    run(&mut g, pick(vec![on(beast)]));
    assert_eq!(g.obj(beast).zone, Zone::Exile);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn every_lane_w5_f_card_is_supported() {
    // Parked, one line per card:
    // Powerbalance: [needs:zone-cast][needs:branch] reveal your top card on an opponent's spell and cast it free only if the mana values match
    // Tinybones, Pocket Nuisance: [needs:other] no "whenever a player discards one or more cards" trigger
    // Astelli Reclaimer: [needs:count] the mana spent to cast it as a target's mana value cap
    // Iron Man, Master of Machines: [needs:branch] no "an artifact entered under your control this turn" condition for the end-step trigger
    // Interdimensional Web Watch: [needs:other] mana spendable only on spells cast from exile
    // Triple Triad: [needs:zone-cast] each player exiles their top card; play yours and each one with lesser mana value free this turn
    // Practiced Offense: [needs:choice] double strike or lifelink chosen as it resolves
    // Pox Plague: [needs:count] each player loses, discards and sacrifices half, rounded down each time; the half-discard is one player's only
    // Spinerock Tyrant: [needs:copy] copy a single-target spell, with both gaining wither
    // Bilbo, Thief in the Night: [needs:zone-cast][needs:cost] cast an artifact, instant or sorcery from the graveyard on attack with a not-from-hand cost cut
    // Gonti, Night Minister: [needs:choice] a look-and-exile chosen by the damaging creature's controller, plus a "spell they don't own" trigger
    // Vanille, Cheerful l'Cie: [needs:choice] a mandatory return from the graveyard (ReturnPickFromGraveyardToHand lets the player decline)
    // The Wandering Minstrel: [needs:token=2/2 all-colours Elemental creature][needs:count] other creatures get +X/+X by the Towns you control
    // Sanguine Indulgence: [needs:cost] cost reduction for life gained this turn
    // Castle Doom: [needs:other] mana only for artifact spells on one of two mana abilities (the existing restriction also allows artifact abilities)
    // Ty Lee, Chi Blocker: [needs:other] "doesn't untap for as long as you control this" lock
    // Welcome to . . . // Jurassic Park: [needs:other] chapter I turns each opponent's noncreature artifact into a 0/4 Wall for as long as you control the Saga, then the Saga returns transformed
    // Glamer Gifter: [needs:other] a target creature gains all creature types until end of turn
    // Turtles Forever: [needs:other] cards from outside the game, and a search for exactly four with an opponent choosing two
    // Swooping Pteranodon: [needs:other] a delayed "target land deals 3 damage to that creature" at the next end step
    // Doc Ock, Sinister Scientist: [needs:count][needs:branch] base power and toughness while eight or more cards are in your graveyard (only threshold seven exists)
    // Hymn of the Faller: [needs:branch][needs:keyword-trigger] void: "a nonland permanent left the battlefield or a spell was warped this turn"
    // Vaan, Street Thief: [needs:zone-cast][needs:branch] cast the exiled card or else create a Treasure; plus a trigger on casting a spell you don't own
    // The Lunar Whale: [needs:zone-cast] play the top card of your library as long as the source attacked this turn
    // Thor, God of Thunder: [needs:other] a graveyard target that's an Equipment, instant or sorcery card
    // Island Sanctuary: [needs:other] may-skip-draw replacement, then only fliers and islandwalkers can attack you until your next turn
    // The Mighty Thor, Jane Foster: [needs:other] blink that returns the card tapped
    // Ketramose, the New Dawn: [needs:other] attack and block restriction until seven cards are in exile, plus a cards-exiled trigger
    // Ennis, Debate Moderator: [needs:branch] "if one or more cards were put into exile this turn"
    // Beatrix, Loyal General: [needs:other] attach any number of Equipment only (LpFEffect::AttachAnyNumberToSlot moves Auras too)
    // Tam, the Possibility: [needs:count][needs:cost] proliferate X times by planeswalker types, and planeswalker spells cost {1} less
    // Garruk, Curse Breaker: [needs:other] delayed attack trigger until your next turn
    // Quistis Trepe: [needs:zone-cast] cast a target instant or sorcery card from any graveyard with mana of any type, then exile it
    // Black Cat, Cunning Thief: [needs:zone-cast] look at an opponent's top cards and exile some face down to play
    // Bolg of the North: [needs:count] amass by the excess damage dealt to another target creature
    // Beifong's Bounty Hunters: [needs:count] earthbend X by the dead creature's power, for nonland creatures only
    // Virulent Silencer: [needs:other] combat-damage-to-a-player trigger for nontoken artifact creatures you control that gives that player poison
    // Obsessive Pursuit: [needs:count] the number of permanents you've sacrificed this turn
    // Ultimecia, Time Sorceress // Ultimecia, Omnipotent: [needs:choice][needs:cost] exile eight chosen cards from your graveyard to transform, plus a cast-from-graveyard back face
    // Cruel Calculations: [needs:count] draw X, X the cards target player's library put into their graveyard this turn
    // Raft Security Officer: [needs:cost] activation costs {1} less if it targets a creature with power 3 or less
    // Serah Farron // Crystallized Serah: [needs:cost] the first legendary creature spell each turn costs {2} less
    // Bruce Banner // The Incredible Hulk: [needs:branch] enrage untap and an additional combat phase only if attacking
    // The Kingpin of Crime: [needs:other] creatures assign combat damage by toughness until end of turn
    // Faller's Faithful: [needs:branch] draw unless the destroyed creature was dealt damage this turn
    // Master of Barbs: [needs:other] batch trigger "one or more opponents are dealt noncombat damage"
    // Uldaros Theorix: [needs:copy] exile a nonland card of each card type and cast copies within a total mana value
    // Heated Argument: [needs:other] fixed damage to a target's controller
    // Feather, the Redeemed: [needs:zone-cast] exile your instant or sorcery that targets your creature as it resolves and return it to hand at the next end step
    // Jadzi, Steward of Fate // Oracle's Gift: [needs:other] prepare: the pool has no cost or text for Oracle's Gift
    // Lodestone Golem: [needs:cost] nonartifact spells cost {1} more (W3cDSpells has no nonartifact)
    // 70,000 Light-Years from Home: [needs:other] exile, then that player may search for a basic land to hand
    // Prismabasher: [needs:count] "up to X" targets and +X/+X by colors among your permanents
    // Great Fierce Bee: [needs:other] batched other-creatures-die trigger, every batch, not once each turn
    // Avatar Destiny: [needs:count] mill by the enchanted creature's last power, then put a milled creature card onto the battlefield
    // The Legend of Yangchen // Avatar Yangchen: [needs:choice] chapter I: each player chooses one of your opponents' permanents
    // Avengers Assemble!: [needs:branch] attacked with a Hero or a Hero entered this turn
    // The Wondrous Wasp: [needs:other] loses all abilities for as long as the source remains on the battlefield
    // Storm, Windrider: [needs:other] fliers can't attack you or block, plus a trigger on the creatures a spell targets
    // Mirror of Life Trapping: [needs:other] an "if it was cast" enters trigger that exiles it and returns the other cards exiled with this
    // Origin of the Avengers: [needs:branch] put a Hero creature card with mana value 3 or less from hand, else draw
    // Ice Magic: [needs:other] owner shuffles target creature into their library
    // Chief Warg's Company: [needs:other] can't attack unless you control two or more other Wolves
    // Desculpting Blast: [needs:token=1/1 colorless Drone artifact creature with flying and "This token can block only creatures with flying."]
    // Turtle Van: [needs:other] crewed-it-this-turn target, plus doubling counters if it's a Mutant, Ninja, or Turtle
    // Oko, Lorwyn Liege // Oko, Shadowmoor Scion: [needs:other][needs:token=3/3 green Elk creature] an emblem for a chosen creature type, and gaining all creature types for good
    // Proctor of Potential: [needs:branch] "if you scried this turn"
    // Desperate Futurescribe: [needs:branch] a counter instead of +1/+1 if you've scried or surveilled this turn
    // Tune Up: [needs:other] a returned Vehicle becomes an artifact creature for good
    // Gwen Stacy // Ghost-Spider: [needs:zone-cast][needs:cost] play the exiled card for as long as you control the source; a two-counter cost on the back
    // Wolverine, Fierce Fighter: [needs:other] damage dealt to him heals all other damage already dealt
    // Meltstrider's Resolve: [needs:other] "enchanted creature fights" (fight effects take the source or two slots)
    // Uneasy Alliance: [needs:other] "exile enchanted creature" after the Aura is sacrificed as a cost: ExileEnchanted needs the Aura on the battlefield
    // Chancellor of the Spires: [needs:zone-cast] opening-hand reveal, and casting a target instant or sorcery from an opponent's graveyard free
    // Aerith Rescue Mission: [needs:counters][needs:choice] choose one of the targets for a stun counter on resolution
    // Lightning, Security Sergeant: [needs:zone-cast] play an exiled card for as long as you control the source
    // Danitha, Sword of Hope: [needs:other] cast trigger on spells that target your creature combined with Equipment spells, once each turn
    // The Boulder, Ready to Rumble: [needs:count] earthbend X by your creatures with power 4 or greater
    // Brazen Bluff: [needs:choice][needs:zone-cast] the spell's controller may exile it, else a free noncreature cast from hand
    // Mouth of the Storm: [needs:multiplayer] creatures your opponents control get -3/-0 until your next turn
    // Fell Gravship: [needs:other] an untargeted return of a creature or Spacecraft card
    // Will Riker, First in the Field: [needs:other] reveal until that many land cards
    // Exploratory Mission: [needs:zone-cast] exile until a nonland card playable this turn, then {R}{R} at five quest counters
    // Overflow Submatrix: [needs:zone-cast] cast one artifact creature spell from the graveyard each turn, entering with a finality counter
    // Dragon's Smile: [needs:cost][needs:zone-cast] pay {0} for a spell cast from exile once each turn; the damaged player exiles that many cards for you to play this turn
    // Sygg, Wanderwine Wisdom // Sygg, Wanderbrine Shield: [needs:other] granted "deals combat damage to a player or planeswalker" trigger
    // Procrastinate: [needs:counters] twice X stun counters on the target
    // Sidequest: Play Blitzball // World Champion, Celestial Weapon: [needs:other] transform if a player was dealt 6 or more combat damage this turn, then attach to a creature you control
    // The Rise of Sozin // Fire Lord Sozin: [needs:other] firebending mana that lasts until end of combat, plus a named-card exile from graveyard, hand and library
    // Suspend Aggression: [needs:zone-cast] owners may play exiled cards until the end of their next turn, for two different owners
    // Unexpected Request: [needs:other] optional attach with unattach at the end step
    // Grub's Command: [needs:other] each Goblin card among the five milled cards to hand
    // Clash of the Eikons: [needs:counters] put a lore counter on, or remove one from, a target Saga
    // Raiding Schemes: [needs:cost] noncreature spells you cast gain conspire
    // Cruelclaw's Heist: [needs:zone-cast][needs:choice] cast a chosen card from an opponent's revealed hand
    // Reno and Rude: [needs:cost][needs:zone-cast] sacrifice another creature or artifact, then play the exiled card with mana of any type
    // Bumi, Unleashed: [needs:other] an extra combat phase only land creatures can attack in
    // The Holodeck: [needs:zone-cast] play a permanent card from outside the game or the graveyard, once each turn
    // The Clone Saga: [needs:copy][needs:choice] a delayed copy of the next creature spell, and a chosen card name trigger
    // Twinned Vision: [needs:cost] flashback with a discard
    // Infirmary Healer // Stream of Life: [needs:other] target player gains X life (X life gain is "you" only)
    // Great Ugly-Looking Goblin // Clap! Snap!: [needs:choice] amass Army choice (the engine picks the first Army)
    // Champion of the Weird: [needs:choice] blight chosen by an opponent
    // Zuko, Conflicted: [needs:other] return under an opponent's control
    // Undercover Skrull: [needs:other] all creature types while two or more creature cards are in your graveyard
    // Toph, Hardheaded Teacher: [needs:other] "if that spell is a Lesson" on a cast trigger
    // Earth Kingdom General: [needs:counters] "you put +1/+1 counters on a creature" with the number
    // Hama, the Bloodbender: [needs:cost][needs:zone-cast] waterbend in a spell's cost, and casting the exiled card while you control Hama
    // Energybending: [needs:other] lands you control gain all basic land types until end of turn
    // Auntie's Sentence: [needs:choice] choose a nonland permanent card from a revealed hand
    // Swat Away: [needs:other] top or bottom of library for a slot that may be a spell or a creature (Tuck and TuckSpell each take one kind)
    // Relic Vial: [needs:other] a self-granted drain trigger only as long as you control a Cleric
    // Kaito Shizuki: [needs:token=1/1 blue Ninja creature with "This token can't be blocked."][needs:other] phasing out at end step, and an emblem
    // Shared Fate: [needs:zone-cast][needs:multiplayer] draws replaced by exiling face down from an opponent's library, playable by each exiler
    // Secret of Bloodbending: [needs:cost][needs:other] waterbend spell cost, and control of a player during one combat phase
    for &name in bolt_cards::scripts::W5_F_SCRIPTED {
        supported(name);
    }
}
