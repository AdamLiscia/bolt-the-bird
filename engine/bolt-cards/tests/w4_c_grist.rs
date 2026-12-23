//! Push 4, engine lane "grist": Grist, the Hunger Tide, a creature everywhere except on the
//! battlefield (bolt-core game/w4c_grist.rs). Helpers copied from tests/w4_c_castx.rs.
#![allow(dead_code, clippy::needless_range_loop)]

mod common;

use bolt_cards::{can_be_commander, set};
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

const GRIST: &str = "Grist, the Hunger Tide";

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
    game_led_by(n, k, "Yargle, Glutton of Urborg")
}

/// `game_with`, with `first` as seat 0's commander.
fn game_led_by(n: usize, k: usize, first: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = [first, "Tuktuk the Explorer"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p.min(1)])]).collect();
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

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

/// Grist on the battlefield for `p`, with this much loyalty.
fn walker(g: &mut Game, p: usize, loyalty: i32) -> ObjId {
    let id = put(g, p, GRIST);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

/// Is it a creature, is it an Insect, and its power and toughness.
fn as_creature(g: &Game, x: ObjId) -> (bool, bool, (i32, i32)) {
    (g.types_of(x).creature, g.has_subtype(x, "Insect"), pt(g, x))
}

/// Takes `want` when it's offered, else says no, else the first answer.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let found = want.iter().find(|a| l.contains(a)).cloned();
        found.unwrap_or_else(|| no_or_first(g))
    }
}

/// Seat `q` gets priority with the stack as it is.
fn priority_to(g: &mut Game, q: usize) {
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
}

#[test]
fn grist_is_a_creature_everywhere_but_on_the_battlefield() {
    supported(GRIST);
    let mut g = game2();
    for zone in [Zone::Hand, Zone::Library, Zone::Graveyard, Zone::Exile] {
        let x = g.add_card(0, cid(GRIST), zone);
        assert_eq!(as_creature(&g, x), (true, true, (1, 1)), "{zone:?}");
        assert!(g.types_of(x).planeswalker && g.types_of(x).legendary, "{zone:?}");
        assert!(g.has_subtype(x, "Grist"), "{zone:?}");
    }
    let x = walker(&mut g, 0, 3);
    let (creature, insect, _) = as_creature(&g, x);
    assert!(!creature && !insect, "on the battlefield");
    assert!(g.types_of(x).planeswalker && g.has_subtype(x, "Grist"));
    assert!(!g.creatures(0).any(|c| c == x));
    // And again once it has left.
    g.move_card(x, Zone::Hand);
    assert_eq!(as_creature(&g, x), (true, true, (1, 1)));
}

#[test]
fn grist_is_reanimated_as_a_planeswalker() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Soul Warden"); // "Whenever another creature enters"
        let grist = graveyard(&mut g, n - 1, GRIST);
        let c = hand(&mut g, 0, "Reanimate");
        act(&mut g, Action::Cast(c));
        assert!(
            object_targets(&g).contains(&grist),
            "a creature card in a graveyard"
        );
        act(&mut g, Action::Target(obj(grist)));
        settle(&mut g);
        assert_eq!(zone(&g, grist), Zone::Battlefield, "{n} seats");
        assert_eq!(g.obj(grist).controller, 0);
        assert_eq!(g.obj(grist).loyalty, 3);
        assert!(!g.types_of(grist).creature);
        assert_eq!(g.players[0].life, 37, "mana value 3, and no creature entered");
    }
}

#[test]
fn grist_is_found_by_a_creature_search() {
    let mut g = game2();
    let grist = g.add_card(0, cid(GRIST), Zone::Library);
    let c = hand(&mut g, 0, "Eladamri's Call");
    cast_with(&mut g, c, prefer(vec![Action::Pick(grist)]));
    assert_eq!(zone(&g, grist), Zone::Hand);
}

#[test]
fn grist_is_countered_as_a_creature_spell() {
    let mut g = multi(4);
    let grist = hand(&mut g, 0, GRIST);
    act(&mut g, Action::Cast(grist));
    priority_to(&mut g, 2);
    let negate = hand(&mut g, 2, "Negate");
    assert!(
        !g.legal_actions().contains(&Action::Cast(negate)),
        "not a noncreature spell"
    );
    let scatter = hand(&mut g, 2, "Essence Scatter");
    act(&mut g, Action::Cast(scatter));
    act(&mut g, Action::Target(obj(grist)));
    settle(&mut g);
    assert_eq!(zone(&g, grist), Zone::Graveyard);
    assert!(g.types_of(grist).creature);
}

#[test]
fn grist_leads_a_deck_and_is_cast_as_a_creature_spell() {
    let pool = set("CMD").unwrap();
    assert!(can_be_commander(pool.oracle_of(cid(GRIST)).unwrap()));
    let szat = pool.oracle_of(cid("Oko, Thief of Crowns"));
    assert!(
        szat.is_none_or(|o| !can_be_commander(o)),
        "another planeswalker can't"
    );
    for n in [2, 4] {
        let mut g = game_led_by(n, 5, GRIST);
        let grist = g.commanders[0].expect("a commander");
        assert_eq!(
            as_creature(&g, grist),
            (true, true, (1, 1)),
            "in the command zone"
        );
        put(&mut g, 0, "Beast Whisperer"); // "Whenever you cast a creature spell, draw a card."
        let before = library(&g, 0);
        act(&mut g, Action::Cast(grist));
        assert!(g.types_of(grist).creature, "on the stack");
        settle(&mut g);
        assert_eq!(library(&g, 0), before - 1, "{n} seats");
        assert_eq!(zone(&g, grist), Zone::Battlefield);
        assert_eq!(g.obj(grist).loyalty, 3);
        assert!(!g.types_of(grist).creature);
    }
}

#[test]
fn grist_counts_among_creature_cards_in_a_graveyard() {
    let mut g = game2();
    let fright = put(&mut g, 0, "Splinterfright");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Forest");
    assert_eq!(pt(&g, fright), (1, 1));
    let grist = graveyard(&mut g, 0, GRIST);
    assert_eq!(pt(&g, fright), (2, 2));
    g.move_card(grist, Zone::Battlefield);
    assert_eq!(pt(&g, fright), (1, 1));
}

#[test]
fn creature_removal_passes_grist_by() {
    let mut g = game2();
    let grist = walker(&mut g, 1, 3);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    assert_eq!(object_targets(&g), vec![bears]);
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    put(&mut g, 1, "Grizzly Bears");
    let wrath = hand(&mut g, 0, "Wrath of God");
    cast_with(&mut g, wrath, first);
    assert_eq!(g.creatures(1).count(), 0);
    assert_eq!(zone(&g, grist), Zone::Battlefield);
}

#[test]
fn grist_leaving_is_not_a_creature_dying_but_is_a_creature_card_in_a_graveyard() {
    let mut g = multi(4);
    let grist = walker(&mut g, 0, 3);
    put(&mut g, 0, "Zulaport Cutthroat"); // "this creature or another creature you control dies"
    put(&mut g, 2, "Lazav, Dimir Mastermind"); // "a creature card is put into an opponent's graveyard"
    let before = life(&g);
    let vindicate = hand(&mut g, 0, "Vindicate");
    let mut offered = 0;
    act(&mut g, Action::Cast(vindicate));
    act(&mut g, Action::Target(obj(grist)));
    run(&mut g, |g| {
        offered += usize::from(g.pending == Pending::Decide(2));
        no_or_first(g)
    });
    assert_eq!(zone(&g, grist), Zone::Graveyard);
    assert_eq!(life(&g), before, "no creature died");
    assert_eq!(offered, 1, "Lazav saw a creature card");
    // It can be brought back.
    let c = hand(&mut g, 0, "Reanimate");
    act(&mut g, Action::Cast(c));
    assert!(object_targets(&g).contains(&grist));
}

#[test]
fn sacrificing_grist_is_not_sacrificing_a_creature() {
    for (name, treasures) in [(GRIST, 0), ("Grizzly Bears", 1)] {
        let mut g = multi(4);
        let tevesh = put(&mut g, 0, "Tevesh Szat, Doom of Fools");
        g.objects[tevesh.0 as usize].loyalty = 5;
        let x = put(&mut g, 0, name);
        g.objects[x.0 as usize].loyalty = if name == GRIST { 3 } else { 0 };
        put(&mut g, 2, "Malik, Grim Manipulator"); // "Whenever an opponent sacrifices a creature"
        act(&mut g, Action::Loyalty(tevesh, 1));
        run(&mut g, prefer(vec![Action::Pick(x)]));
        assert_eq!(zone(&g, x), Zone::Graveyard, "{name}");
        assert_eq!(tokens(&g, 2, "Treasure").len(), treasures, "{name}");
    }
}

#[test]
fn containment_priest_lets_grist_in_and_grafdiggers_cage_does_not() {
    let mut g = game2();
    put(&mut g, 1, "Containment Priest");
    let grist = graveyard(&mut g, 0, GRIST);
    let c = hand(&mut g, 0, "Reanimate");
    cast_with(&mut g, c, pick(vec![obj(grist)]));
    assert_eq!(
        zone(&g, grist),
        Zone::Battlefield,
        "it isn't a creature as it enters"
    );

    let mut g = game2();
    put(&mut g, 1, "Grafdigger's Cage");
    let grist = graveyard(&mut g, 0, GRIST);
    let c = hand(&mut g, 0, "Reanimate");
    if g.legal_actions().contains(&Action::Cast(c)) {
        cast_with(&mut g, c, pick(vec![obj(grist)]));
    }
    assert_eq!(zone(&g, grist), Zone::Graveyard, "a creature card in a graveyard");
}

#[test]
fn copies_of_grist_are_not_creatures_on_the_battlefield() {
    let mut g = multi(4);
    let theirs = walker(&mut g, 2, 3);
    let copy = hand(&mut g, 0, "Clever Impersonator");
    cast_with(&mut g, copy, prefer(vec![Action::Pick(theirs)]));
    assert_eq!(g.def_of(copy).name, GRIST);
    assert!(!g.types_of(copy).creature && !g.has_subtype(copy, "Insect"));
    assert_eq!(g.obj(copy).loyalty, 3);
    // With exceptions: not legendary, one more loyalty counter.
    let double = hand(&mut g, 0, "Spark Double");
    cast_with(&mut g, double, prefer(vec![Action::Pick(copy)]));
    assert_eq!(g.def_of(double).name, GRIST);
    assert!(!g.types_of(double).creature && !g.types_of(double).legendary);
    assert_eq!(g.obj(double).loyalty, 4);
    assert_eq!(g.obj(double).counters, 0, "no +1/+1 counter: it isn't a creature");
    assert_eq!(zone(&g, copy), Zone::Battlefield);
}

#[test]
fn plus_one_repeats_while_insects_are_milled() {
    for n in [2, 4] {
        let mut g = multi(n);
        let grist = walker(&mut g, 0, 3);
        // From the bottom up: the Elves end it, after a changeling and another Grist.
        let forest = g.add_card(0, cid("Forest"), Zone::Library);
        let elves = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
        let automaton = g.add_card(0, cid("Universal Automaton"), Zone::Library);
        let other = g.add_card(0, cid(GRIST), Zone::Library);
        act(&mut g, Action::Loyalty(grist, 0));
        settle(&mut g);
        for x in [elves, automaton, other] {
            assert_eq!(zone(&g, x), Zone::Graveyard);
        }
        assert_eq!(zone(&g, forest), Zone::Library);
        let insects = tokens(&g, 0, "Insect");
        assert_eq!(insects.len(), 3, "{n} seats");
        assert_eq!(g.colors_of(insects[0]), [false, false, true, false, true]);
        assert_eq!(pt(&g, insects[0]), (1, 1));
        assert_eq!(g.obj(grist).loyalty, 6, "+1, then a counter for each Insect card");
    }
}

#[test]
fn plus_one_stops_at_an_empty_library_and_works_without_grist() {
    let mut g = multi(4);
    let grist = walker(&mut g, 0, 3);
    let mut cards = vec![];
    for _ in 0..2 {
        cards.push(g.add_card(0, cid(GRIST), Zone::Library));
    }
    act(&mut g, Action::Loyalty(grist, 0));
    priority_to(&mut g, 3);
    let downfall = hand(&mut g, 3, "Hero's Downfall");
    act(&mut g, Action::Cast(downfall));
    act(&mut g, Action::Target(obj(grist)));
    // Only the two of them left.
    let rest: Vec<ObjId> = g.players[0].library.clone();
    for x in rest.into_iter().filter(|x| !cards.contains(x)) {
        g.move_card(x, Zone::Exile);
    }
    settle(&mut g);
    assert_eq!(zone(&g, grist), Zone::Graveyard);
    assert!(g.players[0].library.is_empty());
    assert_eq!(
        tokens(&g, 0, "Insect").len(),
        3,
        "the third time no card is milled"
    );
}

#[test]
fn minus_two_destroys_only_when_a_creature_is_sacrificed() {
    for n in [2, 4] {
        for sacrifice in [true, false] {
            let mut g = multi(n);
            let grist = walker(&mut g, 0, 3);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let theirs = walker(&mut g, n - 1, 3);
            act(&mut g, Action::Loyalty(grist, 1));
            while g.pending != Pending::Decide(0) {
                act(&mut g, Action::PassPriority);
            }
            assert_eq!(g.legal_actions(), vec![Action::Pick(bears), Action::No]);
            let answer = if sacrifice {
                Action::Pick(bears)
            } else {
                Action::No
            };
            act(&mut g, answer);
            run(&mut g, pick(vec![obj(theirs)]));
            let gone = |x| zone(&g, x) == Zone::Graveyard;
            assert_eq!((gone(bears), gone(theirs)), (sacrifice, sacrifice), "{n} seats");
            assert_eq!(g.obj(grist).loyalty, 1);
        }
    }
}

#[test]
fn minus_two_without_a_creature_does_nothing() {
    let mut g = game2();
    let grist = walker(&mut g, 0, 3);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Loyalty(grist, 1));
    run(&mut g, |g| panic!("nothing to choose: {:?}", g.decision));
    assert_eq!(zone(&g, theirs), Zone::Battlefield);
}

#[test]
fn minus_five_counts_grist_itself_in_the_graveyard() {
    for n in [2, 4] {
        let mut g = multi(n);
        let grist = walker(&mut g, 0, 5);
        graveyard(&mut g, 0, "Grizzly Bears");
        graveyard(&mut g, 0, "Forest");
        graveyard(&mut g, 1, "Grizzly Bears"); // not yours
        let before = life(&g);
        act(&mut g, Action::Loyalty(grist, 2));
        settle(&mut g);
        assert_eq!(zone(&g, grist), Zone::Graveyard, "no loyalty left");
        let after = life(&g);
        assert_eq!(after[0], before[0]);
        for p in 1..n {
            assert_eq!(after[p], before[p] - 2, "seat {p} of {n}: the Bears and Grist");
        }
    }
}
