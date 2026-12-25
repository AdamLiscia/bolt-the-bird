//! Cards push 5, lane Z: parked cards unlocked by core-small (src/scripts/w5_z.rs). Helpers from handoff/push4/test_helpers.rs.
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

// ---- Topplegeist ----

#[test]
fn topplegeist_taps_an_opponents_creature_as_it_enters() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Topplegeist");
    act(&mut g, Action::Cast(c));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) && offered.is_empty() {
            offered = object_targets(g);
        }
        pick(vec![obj(theirs)])(g)
    });
    assert!(
        offered.contains(&theirs) && !offered.contains(&mine),
        "{offered:?}"
    );
    assert!(o(&g, theirs).tapped);
    assert!(g.keywords(c).has(Keywords::FLYING));
}

/// 4 seats: at seat 2's upkeep (not adjacent), only seat 2's creatures are offered; nothing at
/// your own upkeep or without delirium.
#[test]
fn topplegeist_taps_that_players_creature_at_each_opponents_upkeep_with_delirium() {
    for four in [true, false] {
        let mut g = multi(4);
        put(&mut g, 0, "Topplegeist");
        delirium(&mut g, 0, four);
        let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let mut seen: Vec<(usize, Vec<ObjId>)> = Vec::new();
        advance_with(
            &mut g,
            |g| g.turn == 6 && g.step == Step::Main1,
            |g| {
                if matches!(g.pending, Pending::ChooseTarget(_)) {
                    seen.push((g.active, object_targets(g)));
                }
                first(g)
            },
        );
        if four {
            assert_eq!(seen.len(), 3, "{seen:?}");
            for (q, t) in &seen {
                assert_eq!(t, &vec![bears[*q]], "seat {q}");
            }
        } else {
            assert!(seen.is_empty(), "{seen:?}");
        }
        assert!(!o(&g, bears[0]).tapped);
    }
}

#[test]
fn topplegeist_upkeep_tap_lands_on_seat_two() {
    let mut g = multi(4);
    put(&mut g, 0, "Topplegeist");
    delirium(&mut g, 0, true);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    assert_eq!(g.active, 2);
    assert!(o(&g, bears[2]).tapped);
    assert!(!o(&g, bears[3]).tapped && !o(&g, bears[0]).tapped);
}

// ---- Abzan Beastmaster ----

#[test]
fn abzan_beastmaster_draws_only_with_the_greatest_toughness() {
    // (their toughness, a wall of yours) -> draws
    for (theirs, wall, draws) in [
        (None, false, true),
        (Some("Grizzly Bears"), false, false),
        (Some("Wall of Roots"), true, true),
        (Some("Grizzly Bears"), true, true),
    ] {
        let mut g = game2();
        put(&mut g, 0, "Abzan Beastmaster");
        if wall {
            put(&mut g, 0, "Wall of Roots");
        }
        if let Some(n) = theirs {
            put(&mut g, 1, n);
        }
        turn_of(&mut g, 4, 1);
        let before = g.players[0].hand.len();
        turn_of(&mut g, 5, 0);
        let drew = g.players[0].hand.len() - before;
        assert_eq!(drew, 1 + usize::from(draws), "{theirs:?} {wall}");
    }
}

/// Checked as it resolves: a bigger creature arriving with the trigger on the stack stops it.
#[test]
fn abzan_beastmaster_checks_as_it_resolves() {
    let mut g = game2();
    put(&mut g, 0, "Abzan Beastmaster");
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| g.turn == 5 && !g.items.is_empty());
    put(&mut g, 1, "Wall of Roots");
    let before = g.players[0].hand.len();
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[0].hand.len() - before, 1, "only the draw step's card");
}

// ---- Ascendant Packleader ----

#[test]
fn ascendant_packleader_enters_with_a_counter_with_a_big_permanent_and_grows_on_big_spells() {
    for big in [true, false] {
        let mut g = game2();
        if big {
            put(&mut g, 0, "Gravedigger");
        }
        put(&mut g, 1, "Serra Angel"); // an opponent's doesn't count
        let c = hand(&mut g, 0, "Ascendant Packleader");
        cast_with(&mut g, c, first);
        assert_eq!(o(&g, c).counters, i32::from(big), "{big}");
        let small = hand(&mut g, 0, "Divination");
        cast_with(&mut g, small, first);
        assert_eq!(o(&g, c).counters, i32::from(big));
        let angel = hand(&mut g, 0, "Serra Angel");
        cast_with(&mut g, angel, first);
        assert_eq!(o(&g, c).counters, i32::from(big) + 1);
    }
}

// ---- Baird, Argivian Recruiter ----

#[test]
fn baird_makes_a_soldier_with_a_creature_above_its_base_power() {
    for pumped in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Baird, Argivian Recruiter");
        let bear = put(&mut g, 0, "Grizzly Bears");
        if pumped {
            g.objects[bear.0 as usize].counters = 1;
        }
        turn_of(&mut g, 4, 1);
        let s = tokens(&g, 0, "Soldier");
        assert_eq!(s.len(), usize::from(pumped), "{pumped}");
        if pumped {
            let x = s[0];
            assert_eq!((g.power(x), g.toughness(x)), (1, 1));
            assert_eq!(g.def_of(x).colors, [true, false, false, false, false]);
        }
    }
}

// ---- Guildpact Informant ----

/// 4 seats: hitting seat 2 (not adjacent) proliferates.
#[test]
fn guildpact_informant_proliferates_on_combat_damage_to_a_player() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Guildpact Informant");
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].counters = 1;
    g.players[2].poison = 1;
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(c, 2));
    act(&mut g, Action::FinishAttacks);
    let (mut asked, mut moded) = (0, false);
    advance_with(
        &mut g,
        |g| g.step == Step::Main2,
        |g| {
            if let Some(Decision::Proliferate { picked, .. }) = &g.decision {
                asked += 1;
                let l = g.legal_actions();
                if !picked.contains(&bear) && l.contains(&Action::Pick(bear)) {
                    return Action::Pick(bear);
                }
                if !moded && l.contains(&Action::Mode(2)) {
                    moded = true;
                    return Action::Mode(2); // seat 2, not seat 1
                }
                return Action::Yes;
            }
            first(g)
        },
    );
    assert!(asked > 0);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!(o(&g, bear).counters, 2);
    assert_eq!(g.players[2].poison, 2);
}

#[test]
fn guildpact_informant_does_not_proliferate_when_blocked() {
    let mut g = game2();
    let c = put(&mut g, 0, "Guildpact Informant");
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].counters = 1;
    let blocker = put(&mut g, 1, "Serra Angel");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(c));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(&mut g, Action::Block { blocker, attacker: c });
    act(&mut g, Action::FinishBlocks);
    let mut asked = false;
    advance_with(
        &mut g,
        |g| g.step == Step::Main2,
        |g| {
            asked |= matches!(g.decision, Some(Decision::Proliferate { .. }));
            first(g)
        },
    );
    assert!(!asked);
    assert_eq!(o(&g, bear).counters, 1);
}

// ---- On Wings of Gold ----

#[test]
fn on_wings_of_gold_pumps_zombies_and_tokens_once_and_makes_zombies() {
    let mut g = game2();
    put(&mut g, 0, "On Wings of Gold");
    let digger = put(&mut g, 0, "Gravedigger");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Gravedigger");
    let pt = |g: &Game, x| (g.power(x), g.toughness(x), g.keywords(x).has(Keywords::FLYING));
    assert_eq!(pt(&g, digger), (3, 3, true));
    assert_eq!(pt(&g, bear), (2, 2, false));
    assert_eq!(pt(&g, theirs), (2, 2, false));
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Savannah Lions");
    let raise = hand(&mut g, 0, "Regrowth");
    cast_with(&mut g, raise, pick(vec![obj(a)]));
    assert_eq!(o(&g, a).zone, Zone::Hand);
    assert_eq!(o(&g, b).zone, Zone::Graveyard);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1);
    // A white Zombie token: +1/+1 and flying once, though it's both.
    assert_eq!(pt(&g, z[0]), (2, 2, true));
    assert_eq!(g.def_of(z[0]).colors, [true, false, false, false, false]);
}

// ---- Ivory Tower ----

#[test]
fn ivory_tower_gains_cards_in_hand_minus_four() {
    for (cards, gained) in [(7, 3), (4, 0), (2, 0)] {
        let mut g = game2();
        put(&mut g, 0, "Ivory Tower");
        turn_of(&mut g, 4, 1);
        for c in std::mem::take(&mut g.players[0].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[0].library.push(c);
        }
        for _ in 0..cards {
            hand(&mut g, 0, "Plains");
        }
        turn_of(&mut g, 5, 0);
        assert_eq!(g.players[0].life, 40 + gained, "{cards}");
        assert_eq!(life(&g)[1], 40);
    }
}

// ---- The Weatherseed Treaty ----

fn read_ahead(g: &mut Game, n: u8) -> ObjId {
    let saga = hand(g, 0, "The Weatherseed Treaty");
    act(g, Action::Cast(saga));
    advance_with(
        g,
        |g| g.legal_actions().contains(&Action::Mode(3)) && g.pending == Pending::Decide(0),
        first,
    );
    assert_eq!(g.legal_actions(), (1..=3).map(Action::Mode).collect::<Vec<_>>());
    act(g, Action::Mode(n));
    saga
}

#[test]
fn weatherseed_treaty_chapter_one_fetches_a_basic_tapped() {
    let mut g = game2();
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    let saga = read_ahead(&mut g, 1);
    assert_eq!(o(&g, saga).lore, 1);
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(forest)) {
            Action::Pick(forest)
        } else {
            l[0]
        }
    });
    assert_eq!(o(&g, forest).zone, Zone::Battlefield);
    assert!(o(&g, forest).tapped);
    assert!(tokens(&g, 0, "Saproling").is_empty());
}

#[test]
fn weatherseed_treaty_chapter_two_makes_a_green_saproling() {
    let mut g = game2();
    read_ahead(&mut g, 2);
    settle(&mut g);
    let s = tokens(&g, 0, "Saproling");
    assert_eq!(s.len(), 1);
    assert_eq!((g.power(s[0]), g.toughness(s[0])), (1, 1));
    assert_eq!(g.def_of(s[0]).colors, [false, false, false, false, true]);
}

/// Domain: five basic land types, then two once three of them are given away.
#[test]
fn weatherseed_treaty_chapter_three_pumps_by_domain_with_trample() {
    for (give_away, n) in [(false, 5), (true, 2)] {
        let mut g = game2();
        if give_away {
            let gone: Vec<ObjId> = g
                .permanents(0)
                .filter(|&x| ["Plains", "Swamp", "Mountain"].contains(&g.def_of(x).name.as_str()))
                .collect();
            for x in gone {
                g.objects[x.0 as usize].controller = 1;
            }
            for _ in 0..3 {
                put(&mut g, 0, "Forest"); // mana to cast it
            }
        }
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        read_ahead(&mut g, 3);
        let mut offered = Vec::new();
        run(&mut g, |g| {
            if matches!(g.pending, Pending::ChooseTarget(_)) && offered.is_empty() {
                offered = object_targets(g);
            }
            pick(vec![obj(bear)])(g)
        });
        assert!(!offered.contains(&theirs), "a creature you control");
        assert_eq!((g.power(bear), g.toughness(bear)), (2 + n, 2 + n), "{give_away}");
        assert!(g.keywords(bear).has(Keywords::TRAMPLE));
        turn_of(&mut g, 4, 1);
        assert_eq!((g.power(bear), g.toughness(bear)), (2, 2));
        assert!(!g.keywords(bear).has(Keywords::TRAMPLE));
    }
}

// ---- Harried Dronesmith ----

#[test]
fn harried_dronesmith_makes_a_hasty_thopter_sacrificed_at_your_end_step() {
    let mut g = game2();
    put(&mut g, 0, "Harried Dronesmith");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let t = tokens(&g, 0, "Thopter");
    assert_eq!(t.len(), 1);
    let x = t[0];
    assert_eq!((g.power(x), g.toughness(x)), (1, 1));
    assert!(g.keywords(x).has(Keywords::FLYING) && g.keywords(x).has(Keywords::HASTE));
    assert!(g.types_of(x).artifact && g.types_of(x).creature);
    assert_eq!(g.def_of(x).colors, [false; 5]);
    act(&mut g, Action::Attack(x));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], 39, "it attacked the turn it was made");
    assert_eq!(tokens(&g, 0, "Thopter").len(), 1, "still there after combat");
    turn_of(&mut g, 4, 1);
    assert!(tokens(&g, 0, "Thopter").is_empty());
    // None on an opponent's turn.
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main2);
    assert!(tokens(&g, 0, "Thopter").is_empty());
}

// ---- Rise of the Deathbringer ----

fn cast_mode(g: &mut Game, card: ObjId, mode: u8) {
    assert!(
        g.legal_actions().contains(&Action::CastModal(card, mode)),
        "{:?}",
        g.legal_actions()
    );
    act(g, Action::CastModal(card, mode));
    settle(g);
}

#[test]
fn rise_of_the_deathbringer_draws_the_greatest_power_and_loses_that_much() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Serra Angel");
    put(&mut g, 1, "Shivan Dragon"); // an opponent's doesn't count
    let opt = hand(&mut g, 0, "Opt"); // a card drawn earlier this turn isn't counted
    cast_with(&mut g, opt, first);
    let c = hand(&mut g, 0, "Rise of the Deathbringer");
    let before = g.players[0].hand.len();
    cast_mode(&mut g, c, 0);
    assert_eq!(g.players[0].hand.len(), before - 1 + 4);
    assert_eq!(life(&g), vec![36, 40]);
}

/// "Drawn this way": a library of two draws two, so two life.
#[test]
fn rise_of_the_deathbringer_loses_only_for_cards_really_drawn() {
    let mut g = game2();
    put(&mut g, 0, "Serra Angel");
    let lib = std::mem::take(&mut g.players[0].library);
    for &c in lib.iter().skip(2) {
        g.objects[c.0 as usize].zone = Zone::Graveyard;
        g.players[0].graveyard.push(c);
    }
    g.players[0].library = lib.into_iter().take(2).collect();
    let c = hand(&mut g, 0, "Rise of the Deathbringer");
    cast_mode(&mut g, c, 0);
    assert!(g.players[0].library.is_empty());
    assert_eq!(g.players[0].life, 38);
}

#[test]
fn rise_of_the_deathbringer_gives_all_creatures_minus_three() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let wall = put(&mut g, 0, "Wall of Roots");
    let far = put(&mut g, 2, "Grizzly Bears");
    let angel = put(&mut g, 3, "Serra Angel");
    let c = hand(&mut g, 0, "Rise of the Deathbringer");
    cast_mode(&mut g, c, 1);
    assert_eq!(o(&g, mine).zone, Zone::Graveyard);
    assert_eq!(o(&g, far).zone, Zone::Graveyard);
    assert_eq!((g.power(wall), g.toughness(wall)), (-3, 2));
    assert_eq!((g.power(angel), g.toughness(angel)), (1, 1));
    assert_eq!(life(&g), vec![40; 4]);
}

// ---- Signal Pest ----

/// Passes until blockers are asked for; the blocks offered then.
fn blocks_offered(g: &mut Game) -> Vec<(ObjId, ObjId)> {
    advance(g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, attacker } => Some((blocker, attacker)),
            _ => None,
        })
        .collect()
}

#[test]
fn signal_pest_is_blocked_only_by_flying_or_reach_and_has_battle_cry() {
    let mut g = game2();
    let pest = put(&mut g, 0, "Signal Pest");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ground = put(&mut g, 1, "Wall of Roots");
    let angel = put(&mut g, 1, "Serra Angel");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(pest));
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(ground, pest)), "{offered:?}");
    assert!(offered.contains(&(angel, pest)));
    assert!(offered.contains(&(ground, bear)));
    assert_eq!(g.power(bear), 3, "battle cry");
    assert_eq!(g.power(pest), 0, "each other attacking creature");
}

// ---- lane Z2: shared helpers ----

fn grown(key: &str) -> usize {
    let set = set("CMD").unwrap();
    let keys = bolt_cards::scripts::GROWN_TOKENS;
    assert_eq!(set.grown_tokens.len(), keys.len(), "a row for each");
    let k = keys.iter().position(|&x| x == key);
    set.grown_tokens[k.unwrap_or_else(|| panic!("{key}"))]
}

fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
}

const W: [bool; 5] = [true, false, false, false, false];
const U: [bool; 5] = [false, true, false, false, false];
const B: [bool; 5] = [false, false, true, false, false];
const R: [bool; 5] = [false, false, false, true, false];
const G: [bool; 5] = [false, false, false, false, true];

fn either(a: [bool; 5], b: [bool; 5]) -> [bool; 5] {
    let mut c = [false; 5];
    for i in 0..5 {
        c[i] = a[i] || b[i];
    }
    c
}

// ---- The 13-or-less lands ----

#[test]
fn the_13_or_less_lands_enter_tapped_unless_a_player_has_13_or_less_life() {
    let lands = [
        ("Abandoned Campground", either(W, U)),
        ("Bleeding Woods", either(R, G)),
        ("Etched Cornfield", either(G, W)),
        ("Murky Sewer", either(U, B)),
        ("Peculiar Lighthouse", either(U, R)),
        ("Raucous Carnival", either(R, W)),
        ("Razortrap Gorge", either(B, R)),
        ("Strangled Cemetery", either(B, G)),
    ];
    for (name, colors) in lands {
        supported(name);
        // Four seats; the low player is seat 2, not next to seat 0.
        for (low, tapped) in [(14, true), (13, false)] {
            let mut g = game_n(4);
            g.players[2].life = low;
            let land = hand(&mut g, 0, name);
            act(&mut g, Action::PlayLand(land));
            assert_eq!(o(&g, land).zone, Zone::Battlefield, "{name}");
            assert_eq!(o(&g, land).tapped, tapped, "{name} at {low}");
            let mana = g.def_of(land).mana.expect("a mana ability");
            assert_eq!((mana.colors, mana.colorless), (colors, false), "{name}");
        }
    }
}

#[test]
fn a_13_or_less_land_ignores_an_eliminated_player() {
    // Four seats: seat 2 (not next to seat 0) goes to 0 or less and leaves the game; everyone
    // still in has more than 13, so the land enters tapped.
    let mut g = game_n(4);
    g.players[2].life = 2;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(2)]));
    assert!(g.has_left(2), "eliminated");
    assert!(g.players[2].life <= 0);
    assert_eq!(
        (g.players[0].life, g.players[1].life, g.players[3].life),
        (40, 40, 40)
    );
    let land = hand(&mut g, 0, "Raucous Carnival");
    assert!(g.legal_actions().contains(&Action::PlayLand(land)));
    act(&mut g, Action::PlayLand(land));
    assert_eq!(o(&g, land).zone, Zone::Battlefield);
    assert!(o(&g, land).tapped);
}

// ---- Goldmeadow Dodger, Beloved Princess ----

#[test]
fn goldmeadow_dodger_cant_be_blocked_by_power_4_or_greater() {
    supported("Goldmeadow Dodger");
    let mut g = game2();
    let dodger = put(&mut g, 0, "Goldmeadow Dodger");
    let four = put(&mut g, 1, "Alpine Grizzly");
    let three = put(&mut g, 1, "Jibbirik Omnivore");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(dodger));
    act(&mut g, Action::FinishAttacks);
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(four, dodger)), "{offered:?}");
    assert!(offered.contains(&(three, dodger)));
}

#[test]
fn beloved_princess_cant_be_blocked_by_power_3_or_greater_and_has_lifelink() {
    supported("Beloved Princess");
    let mut g = game2();
    let princess = put(&mut g, 0, "Beloved Princess");
    assert!(g.keywords(princess).has(Keywords::LIFELINK));
    let three = put(&mut g, 1, "Jibbirik Omnivore");
    let two = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(princess));
    act(&mut g, Action::FinishAttacks);
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(three, princess)), "{offered:?}");
    assert!(offered.contains(&(two, princess)));
}

// ---- Kavaron Harrier, Mordor Trebuchet ----

/// Answers a "may" with `pay`, and the new attacker's target with seat 2 (not next to seat 0).
fn may_then_seat_two(pay: bool, asked: &mut bool) -> impl FnMut(&Game) -> Action + '_ {
    move |g: &Game| {
        if matches!(g.decision, Some(Decision::LpPaReselectAttack { .. })) {
            *asked = true;
            return Action::ChoosePlayer(2);
        }
        if pay {
            yes_or_first(g)
        } else {
            no_or_first(g)
        }
    }
}

#[test]
fn kavaron_harrier_may_pay_two_for_a_robot_attacking_whom_you_choose() {
    supported("Kavaron Harrier");
    for pay in [true, false] {
        let mut g = multi(4);
        let harrier = put(&mut g, 0, "Kavaron Harrier");
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
        act(&mut g, Action::AttackPlayer(harrier, 1));
        act(&mut g, Action::FinishAttacks);
        let mut asked = false;
        run(&mut g, may_then_seat_two(pay, &mut asked));
        let robots = tokens(&g, 0, "Robot");
        if !pay {
            assert!(robots.is_empty() && !asked);
            finish_combat(&mut g);
            assert_eq!(life(&g), [40, 38, 40, 40]);
            continue;
        }
        assert_eq!(robots.len(), 1);
        let robot = robots[0];
        assert_eq!(g.obj(robot).def, grown("robot_2_2_artifact"));
        assert!(g.obj(robot).tapped && g.types_of(robot).artifact);
        assert!(asked, "you choose what it attacks");
        assert_eq!(g.defending_player(robot), 2);
        finish_combat(&mut g);
        assert_eq!(life(&g), [40, 38, 38, 40]);
        assert_ne!(
            o(&g, robot).zone,
            Zone::Battlefield,
            "sacrificed at end of combat"
        );
        assert_eq!(o(&g, harrier).zone, Zone::Battlefield);
    }
}

#[test]
fn mordor_trebuchet_lobs_a_boulder_when_goblins_or_orcs_attack() {
    supported("Mordor Trebuchet");
    let mut g = multi(4);
    let wall = put(&mut g, 0, "Mordor Trebuchet");
    let goblin = put(&mut g, 0, "Swab Goblin");
    let orc = put(&mut g, 0, "Strongbox Raider");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    assert!(
        !g.legal_actions().contains(&Action::AttackPlayer(wall, 1)),
        "defender"
    );
    act(&mut g, Action::AttackPlayer(goblin, 1));
    act(&mut g, Action::AttackPlayer(orc, 3));
    act(&mut g, Action::FinishAttacks);
    let mut asked = false;
    run(&mut g, may_then_seat_two(true, &mut asked));
    let boulders = tokens(&g, 0, "Ballistic Boulder");
    assert_eq!(boulders.len(), 1, "once, however many attack");
    let boulder = boulders[0];
    assert_eq!(g.obj(boulder).def, grown("ballistic_boulder"));
    assert!(g.obj(boulder).tapped && g.keywords(boulder).has(Keywords::FLYING));
    assert!(asked);
    assert_eq!(g.defending_player(boulder), 2);
    finish_combat(&mut g);
    assert_eq!(life(&g), [40, 38, 38, 35]);
    assert_ne!(
        o(&g, boulder).zone,
        Zone::Battlefield,
        "sacrificed at end of combat"
    );
}

#[test]
fn mordor_trebuchet_ignores_other_attackers() {
    let mut g = multi(4);
    put(&mut g, 0, "Mordor Trebuchet");
    let bears = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::AttackPlayer(bears, 2));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert!(tokens(&g, 0, "Ballistic Boulder").is_empty());
}

// ---- Merfolk Trickster ----

#[test]
fn merfolk_trickster_taps_an_opponents_creature_and_strips_its_abilities_this_turn() {
    supported("Merfolk Trickster");
    let mut g = game_n(4);
    let mine = put(&mut g, 0, "Serra Angel");
    let near = put(&mut g, 1, "Serra Angel");
    let far = put(&mut g, 2, "Serra Angel");
    let c = hand(&mut g, 0, "Merfolk Trickster");
    act(&mut g, Action::Cast(c));
    let mut offered = vec![];
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = object_targets(g);
        }
        pick(vec![Target::Object(far)])(g)
    });
    assert!(!offered.contains(&mine) && offered.contains(&near), "{offered:?}");
    assert!(o(&g, far).tapped);
    assert!(!g.keywords(far).has(Keywords::FLYING), "lost this turn");
    assert!(g.keywords(near).has(Keywords::FLYING) && !o(&g, near).tapped);
    turn_of(&mut g, 4, 1);
    assert!(g.keywords(far).has(Keywords::FLYING), "back next turn");
}

// ---- Keeper of Kookus ----

#[test]
fn keeper_of_kookus_gains_protection_from_red() {
    supported("Keeper of Kookus");
    let mut g = game2();
    let keeper = put(&mut g, 0, "Keeper of Kookus");
    let red = put(&mut g, 1, "Swab Goblin");
    let green = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(keeper, 0));
    settle(&mut g);
    let turn = g.turn;
    assert!(g
        .protection_grants
        .iter()
        .any(|x| x.0 == keeper && x.2 == R && x.3 == turn));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(keeper));
    act(&mut g, Action::FinishAttacks);
    let offered = blocks_offered(&mut g);
    assert!(!offered.contains(&(red, keeper)), "{offered:?}");
    assert!(offered.contains(&(green, keeper)));
}

// ---- Barrage of Boulders ----

/// Attacks seat 2 with `attacker` and plays out combat; whether any block was offered.
fn blocks_were_offered(g: &mut Game, attacker: ObjId) -> bool {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    act(g, Action::AttackPlayer(attacker, 2));
    act(g, Action::FinishAttacks);
    let mut any = false;
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => {
                any |= g
                    .legal_actions()
                    .iter()
                    .any(|a| matches!(a, Action::Block { .. }));
                Action::FinishBlocks
            }
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    any
}

#[test]
fn barrage_of_boulders_pings_every_opponents_creature_and_with_ferocious_stops_blocks() {
    supported("Barrage of Boulders");
    for ferocious in [true, false] {
        let mut g = multi(4);
        let mine = put(&mut g, 0, "Grizzly Bears");
        if ferocious {
            put(&mut g, 0, "Alpine Grizzly");
        }
        let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let c = hand(&mut g, 0, "Barrage of Boulders");
        cast_with(&mut g, c, first);
        assert_eq!(o(&g, mine).damage, 0);
        for &x in &theirs {
            assert_eq!(o(&g, x).damage, 1);
        }
        assert_eq!(life(&g), vec![40; 4], "creatures only");
        assert_eq!(blocks_were_offered(&mut g, mine), !ferocious, "{ferocious}");
    }
}

#[test]
fn every_lane_w5_z_card_is_supported() {
    // Parked, one line per card:
    // Canopy Cover: [needs:other] "can't be the target of spells or abilities your opponents control" is measured from the Aura's controller; HEXPROOF on the enchanted creature is measured from the creature's controller, which is backwards on another player's creature, and no grant tied to the Aura controller's opponents exists. Its flying/reach half is tested in core-small.
    // Daring Piracy: [needs:token=1/1 red Pirate creature token with menace and haste] W5cSmallEffect::ExileCreatedAtEnd now exists; only the token is missing (pirate_2_2_black_menace differs).
    // Valduk, Keeper of the Flame: [needs:token=3/1 red Elemental creature token with trample and haste] the count exists (Lane F: Auras and Equipment attached to the source) and ExileCreatedAtEnd exists, but elemental_3_1_red_trample_haste is grown on lane T2, not in this base.
    // Torch the Tower: [needs:other] "If a permanent dealt damage by Torch the Tower would die this turn, exile it instead": ExileIfDiesThisTurn (exile_if_dies in move_to) applies to creatures only, so a planeswalker target would still go to the graveyard.
    // Rowan's Grim Search: [needs:other] IfBargained exists, but no "look at the top four cards, put up to two of them back on top in any order and the rest into your graveyard" effect.
    for name in bolt_cards::scripts::W5_Z_SCRIPTED {
        supported(name);
    }
}
