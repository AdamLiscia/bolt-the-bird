//! Lane bugs9: storm at more than two seats, cards exiled "with" a permanent staying exiled as it
//! leaves, Planar Nexus as a Planet, and conspire on every way to cast. The engine piece is
//! bolt-core/src/game/w4c_bugs9.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// Seat `q` casts `name` from hand the next time they have priority; everything resolves.
fn cast_by(g: &mut Game, q: usize, name: &str) {
    let c = hand(g, q, name);
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
    cast_with(g, c, first);
    assert_eq!(g.step, Step::Main1);
}

/// Seat 0 destroys `x` with Reclamation Sage (no instant or sorcery is cast).
fn sage(g: &mut Game, x: ObjId) {
    let c = hand(g, 0, "Reclamation Sage");
    let mut at = pick(vec![Target::Object(x)]);
    cast_with(g, c, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            at(g)
        }
    });
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
}

// ---- Storm (CR 702.40a): every spell cast before it this turn, whoever cast it ----

#[test]
fn printed_storm_counts_both_players_at_two_seats() {
    let mut g = multi(2);
    cast_by(&mut g, 1, "Opt");
    cast_by(&mut g, 0, "Opt");
    cast_by(&mut g, 0, "Chatterstorm");
    assert_eq!(tokens(&g, 0, "Squirrel").len(), 3);
}

#[test]
fn printed_storm_counts_every_seat_at_four_seats() {
    let mut g = multi(4);
    for q in [1, 2, 3] {
        cast_by(&mut g, q, "Opt");
    }
    let shot = hand(&mut g, 0, "Grapeshot");
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    cast_with(&mut g, shot, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), [40, 40, 36, 40], "three copies");
}

#[test]
fn printed_storm_of_seat_two_counts_at_four_seats() {
    let mut g = multi(4);
    turn_of(&mut g, 5, 2);
    cast_by(&mut g, 3, "Opt");
    cast_by(&mut g, 2, "Opt");
    cast_by(&mut g, 2, "Chatterstorm");
    assert_eq!(tokens(&g, 2, "Squirrel").len(), 3);
}

#[test]
fn printed_storm_is_new_each_turn_at_four_seats() {
    let mut g = multi(4);
    for q in [1, 3] {
        cast_by(&mut g, q, "Opt");
    }
    turn_of(&mut g, 4, 1);
    cast_by(&mut g, 1, "Chatterstorm");
    assert_eq!(tokens(&g, 1, "Squirrel").len(), 1);
}

#[test]
fn printed_storm_counts_the_spells_of_a_player_who_left() {
    let mut g = multi(4);
    cast_by(&mut g, 3, "Opt");
    g.concede(3);
    cast_by(&mut g, 0, "Chatterstorm");
    assert_eq!(tokens(&g, 0, "Squirrel").len(), 2);
}

#[test]
fn granted_storm_counts_the_spells_of_a_player_who_left() {
    let mut g = multi(4);
    put(&mut g, 0, "Prismari, the Inspiration");
    cast_by(&mut g, 3, "Opt");
    g.concede(3);
    let before = g.players[0].hand.len();
    cast_by(&mut g, 0, "Divination");
    assert_eq!(g.players[0].hand.len(), before + 4, "one copy");
}

// ---- Cards exiled "with" a permanent: no "until", so they stay exiled ----

#[test]
fn arcane_bombardment_leaving_returns_nothing() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bomb = put(&mut g, 0, "Arcane Bombardment");
        let shock = graveyard(&mut g, 0, "Shock");
        cast_by(&mut g, 0, "Divination");
        assert_eq!(g.obj(shock).zone, Zone::Exile);
        sage(&mut g, bomb);
        assert_eq!(g.obj(shock).zone, Zone::Exile, "{n} seats");
    }
}

#[test]
fn eye_of_the_storm_leaving_returns_nothing() {
    for n in [2, 4] {
        let mut g = multi(n);
        let eye = put(&mut g, 0, "Eye of the Storm");
        let shock = hand(&mut g, 0, "Shock");
        cast_with(&mut g, shock, pick(vec![Target::Player(n - 1)]));
        assert_eq!(g.obj(shock).zone, Zone::Exile);
        sage(&mut g, eye);
        assert_eq!(g.obj(shock).zone, Zone::Exile, "{n} seats");
    }
}

#[test]
fn arcane_bombardment_gone_with_its_trigger_on_the_stack_still_copies_all() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bomb = put(&mut g, 0, "Arcane Bombardment");
        let shock = graveyard(&mut g, 0, "Shock");
        cast_by(&mut g, 0, "Divination");
        assert_eq!(g.obj(shock).zone, Zone::Exile);
        turn_of(&mut g, 3 + n as u32, 0);
        // Its trigger exiles Divination (the only other card there) and copies both.
        let opt = hand(&mut g, 0, "Opt");
        act(&mut g, Action::Cast(opt));
        while g.pending != Pending::Priority(1) {
            act(&mut g, Action::PassPriority);
        }
        let answer = hand(&mut g, 1, "Disenchant");
        act(&mut g, Action::Cast(answer));
        act(&mut g, Action::Target(Target::Object(bomb)));
        while !matches!(g.pending, Pending::FreeCast(_)) {
            assert!(!g.items.is_empty(), "no copies offered");
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
        }
        assert_eq!(g.obj(bomb).zone, Zone::Graveyard);
        let offered: Vec<String> = g
            .legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::Cast(c) => Some(g.def_of(c).name.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(offered, ["Shock", "Divination"], "{n} seats");
    }
}

#[test]
fn cards_exiled_until_a_permanent_leaves_still_come_back() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = put(&mut g, n - 1, "Grizzly Bears");
        let ring = hand(&mut g, 0, "Banishing Light");
        cast_with(&mut g, ring, pick(vec![Target::Object(bear)]));
        assert_eq!(g.obj(bear).zone, Zone::Exile);
        sage(&mut g, ring);
        assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    }
}

// ---- Planar Nexus is every nonbasic land type (CR 205.3i) ----

#[test]
fn planar_nexus_is_every_nonbasic_land_type() {
    for n in [2, 4] {
        let mut g = multi(n);
        let nexus = put(&mut g, n - 1, "Planar Nexus");
        for t in [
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
        ] {
            assert!(g.has_subtype(nexus, t), "{t}");
        }
        for t in ["Plains", "Island", "Swamp", "Mountain", "Forest", "Bear", "Cloud"] {
            assert!(!g.has_subtype(nexus, t), "{t}");
        }
        put(&mut g, 0, "Blood Moon");
        assert!(!g.has_subtype(nexus, "Planet"));
        assert!(g.has_subtype(nexus, "Mountain"));
    }
}

#[test]
fn drill_too_deep_charges_planar_nexus() {
    let mut g = multi(2);
    let nexus = put(&mut g, 0, "Planar Nexus");
    let drill = hand(&mut g, 0, "Drill Too Deep");
    let cast = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::CastModal(c, 0) if *c == drill));
    act(&mut g, cast.expect("a Planet to target"));
    assert_eq!(object_targets(&g), [nexus]);
}

// ---- Conspire (CR 702.78a) is an additional cost of any cast ----

/// Seat 0's Bears and Elves, both sharing a color with Rally the Galadhrim.
fn conspirators(g: &mut Game) -> (ObjId, ObjId) {
    (put(g, 0, "Grizzly Bears"), put(g, 0, "Llanowar Elves"))
}

/// Answers everything about a Rally cast: taps `two` for conspire when asked if `yes`, targets the
/// first of them, and passes otherwise. Returns whether conspire was asked.
fn rally(g: &mut Game, two: (ObjId, ObjId), yes: bool) -> bool {
    let mut asked = false;
    run(g, |g| {
        let l = g.legal_actions();
        let picks = [Action::Pick(two.0), Action::Pick(two.1)];
        if l.contains(&Action::No) && l.iter().any(|a| picks.contains(a)) {
            asked = true;
            if !yes {
                return Action::No;
            }
            return *l.iter().find(|a| picks.contains(a)).unwrap();
        }
        pick(vec![Target::Object(two.0)])(g)
    });
    asked
}

fn check_conspired(g: &Game, two: (ObjId, ObjId)) {
    assert!(g.obj(two.0).tapped && g.obj(two.1).tapped);
    assert_eq!(tokens(g, 0, "Grizzly Bears").len(), 2, "the spell and its copy");
}

#[test]
fn conspire_with_flashback() {
    for n in [2, 4] {
        for yes in [true, false] {
            let mut g = multi(n);
            let two = conspirators(&mut g);
            let card = graveyard(&mut g, 0, "Rally the Galadhrim");
            let snap = hand(&mut g, 0, "Snapcaster Mage");
            cast_with(&mut g, snap, pick(vec![Target::Object(card)]));
            act(&mut g, Action::CastFlashback(card));
            assert!(rally(&mut g, two, yes), "conspire was offered");
            if yes {
                check_conspired(&g, two);
            } else {
                assert!(!g.obj(two.0).tapped && !g.obj(two.1).tapped);
                assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
            }
            assert_eq!(g.obj(card).zone, Zone::Exile);
        }
    }
}

#[test]
fn conspire_from_the_graveyard() {
    for n in [2, 4] {
        let mut g = multi(n);
        let two = conspirators(&mut g);
        let card = graveyard(&mut g, 0, "Rally the Galadhrim");
        let will = hand(&mut g, 0, "Yawgmoth's Will");
        cast_with(&mut g, will, first);
        let cast = g.legal_actions().into_iter().find(|a| {
            matches!(a, Action::Cast(c) | Action::CastFromGraveyard(c) | Action::CastFromGraveyardAs(c, _)
                if *c == card)
        });
        act(&mut g, cast.expect("castable from the graveyard"));
        assert!(rally(&mut g, two, true), "conspire was offered");
        check_conspired(&g, two);
    }
}

#[test]
fn conspire_without_paying_the_mana_cost() {
    for n in [2, 4] {
        let mut g = multi(n);
        let two = conspirators(&mut g);
        let card = hand(&mut g, 0, "Rally the Galadhrim");
        let free = hand(&mut g, 0, "Rishkar's Expertise");
        act(&mut g, Action::Cast(free));
        while !matches!(g.pending, Pending::FreeCast(_)) {
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
        }
        act(&mut g, Action::Cast(card));
        assert!(rally(&mut g, two, true), "conspire was offered");
        check_conspired(&g, two);
    }
}

#[test]
fn a_plain_cast_from_hand_asks_nothing_more() {
    let mut g = multi(2);
    let two = conspirators(&mut g);
    let card = hand(&mut g, 0, "Rally the Galadhrim");
    assert!(g.legal_actions().contains(&Action::CastWith(card, two.0)));
    act(&mut g, Action::Cast(card));
    assert!(matches!(g.pending, Pending::ChooseTarget(_)));
    assert!(!rally(&mut g, two, true));
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
}

// ---- Creature types and the others (CR 205.3g-205.3m) ----

#[test]
fn planet_isnt_offered_as_a_creature_type() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Evendo, Waking Haven"); // Land — Planet
        put(&mut g, 0, "Grizzly Bears");
        let melody = hand(&mut g, 0, "Distant Melody");
        act(&mut g, Action::Cast(melody));
        while !matches!(g.decision, Some(Decision::ChooseCreatureType { .. })) {
            act(&mut g, Action::PassPriority);
        }
        let types = g.creature_type_options();
        assert!(types.iter().any(|t| t == "Bear"));
        assert!(!types.iter().any(|t| t == "Planet"), "{types:?}");
    }
}

/// A changeling creature and a changeling artifact creature of seat `p`'s.
fn changelings(g: &mut Game, p: usize) -> [ObjId; 2] {
    [put(g, p, "Changeling Outcast"), put(g, p, "Universal Automaton")]
}

#[test]
fn a_changeling_has_every_creature_type_and_no_other() {
    for n in [2, 4] {
        let mut g = multi(n);
        for x in changelings(&mut g, n - 1) {
            for t in [
                "Shapeshifter",
                "Goblin",
                "Ally",
                "Time Lord",
                "Elf",
                "Bear",
                "Mount",
                "Assembly-Worker",
            ] {
                assert!(g.has_subtype(x, t), "{t} (CR 702.73a)");
            }
            for t in [
                "Treasure",
                "Food",
                "Clue",
                "Blood",
                "Map",
                "Vehicle",
                "Spacecraft",
                "Equipment",
                "Aura",
                "Saga",
                "Shrine",
                "Room",
                "Role",
                "Curse",
                "Class",
                "Background",
                "Gate",
                "Desert",
                "Cave",
                "Locus",
                "Town",
                "Planet",
                "Mine",
                "Urza's",
                "Plains",
                "Forest",
                "Lesson",
                "Arcane",
                "Siege",
                "Jace",
            ] {
                assert!(!g.has_subtype(x, t), "{t}");
            }
        }
    }
}

#[test]
fn a_changeling_isnt_a_gate() {
    for n in [2, 4] {
        let mut g = multi(n);
        changelings(&mut g, 0);
        put(&mut g, 0, "Basilisk Gate");
        let ram = put(&mut g, 0, "Gatebreaker Ram"); // 2/2, +1/+1 for each Gate
        assert_eq!((g.power(ram), g.toughness(ram)), (3, 3));
        let angel = hand(&mut g, 0, "Archway Angel");
        cast_with(&mut g, angel, first);
        assert_eq!(life(&g)[0], 42, "one Gate");
    }
}

#[test]
fn a_changeling_card_isnt_a_gate_card() {
    let mut g = multi(2);
    let one = g.add_card(0, cid("Changeling Outcast"), Zone::Library);
    let gate = g.add_card(0, cid("Basilisk Gate"), Zone::Library);
    let open = hand(&mut g, 0, "Open the Gates");
    act(&mut g, Action::Cast(open));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    assert!(
        l.contains(&Action::Pick(gate)) && !l.contains(&Action::Pick(one)),
        "{l:?}"
    );
}

#[test]
fn a_changeling_isnt_a_locus() {
    let mut g = multi(4);
    changelings(&mut g, 2);
    let post = hand(&mut g, 0, "Glimmerpost");
    act(&mut g, Action::PlayLand(post));
    settle(&mut g);
    assert_eq!(life(&g)[0], 41, "itself");
}

#[test]
fn a_changeling_isnt_a_treasure() {
    for n in [2, 4] {
        let mut g = multi(n);
        changelings(&mut g, 0);
        let evin = put(&mut g, 0, "Evin, Waterdeep Opportunist"); // +2/+0 for each Treasure
        let plain = g.def_of(evin).power;
        assert_eq!(g.power(evin), plain);
    }
}

#[test]
fn a_changeling_cant_be_sacrificed_as_food() {
    let mut g = multi(2);
    changelings(&mut g, 0);
    let hunter = put(&mut g, 0, "Savvy Hunter");
    let l = g.legal_actions();
    let uses =
        |a: &Action| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if *x == hunter);
    assert!(!l.iter().any(uses), "no Food: {l:?}");
}

#[test]
fn a_changeling_spell_isnt_a_vehicle_spell() {
    let mut g = multi(2);
    put(&mut g, 0, "Sram, Senior Edificer");
    let c = hand(&mut g, 0, "Changeling Outcast");
    let before = g.players[0].hand.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), before - 1);
    let copter = hand(&mut g, 0, "Smuggler's Copter");
    cast_with(&mut g, copter, first);
    assert_eq!(g.players[0].hand.len(), before, "a Vehicle draws a card");
}

#[test]
fn a_changeling_isnt_equipment_an_aura_or_a_swamp() {
    let mut g = multi(2);
    let own = changelings(&mut g, 0);
    put(&mut g, 0, "Puresteel Paladin");
    let before = g.players[0].hand.len();
    let c = hand(&mut g, 0, "Universal Automaton");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(g.players[0].hand.len(), before, "no Equipment entered");
    let gear = hand(&mut g, 0, "Bonesplitter");
    cast_with(&mut g, gear, yes_or_first);
    assert_eq!(g.players[0].hand.len(), before + 1);
    for x in own.into_iter().chain([c]) {
        for t in ["Equipment", "Aura", "Swamp"] {
            assert!(!g.has_subtype(x, t), "{t}");
        }
    }
}

#[test]
fn a_changeling_card_isnt_a_shrine_or_lesson_card() {
    let mut g = multi(2);
    let one = g.add_card(0, cid("Changeling Outcast"), Zone::Library);
    let shrine = g.add_card(0, cid("Sanctum of Stone Fangs"), Zone::Library);
    let guru = hand(&mut g, 0, "Guru Pathik");
    act(&mut g, Action::Cast(guru));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    assert!(
        l.contains(&Action::Pick(shrine)) && !l.contains(&Action::Pick(one)),
        "{l:?}"
    );
}

#[test]
fn a_changeling_is_still_each_lords_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let [one, two] = changelings(&mut g, 0);
        let (a, b) = (g.power(one), g.power(two));
        put(&mut g, 0, "Goblin Chieftain");
        assert_eq!((g.power(one), g.power(two)), (a + 1, b + 1));
    }
}

/// Subtypes that aren't creature types, one or more of each kind.
const OTHER: [&str; 12] = [
    "Gate",
    "Desert",
    "Planet",
    "Plains",
    "Treasure",
    "Clue",
    "Map",
    "Vehicle",
    "Equipment",
    "Shrine",
    "Room",
    "Lesson",
];

/// `x` has every creature type, and of `OTHER` only `also`.
fn check_types(g: &Game, x: ObjId, also: &[&str]) {
    for t in ["Goblin", "Ally", "Time Lord"] {
        assert!(g.has_subtype(x, t), "{t}");
    }
    for t in OTHER {
        assert_eq!(g.has_subtype(x, t), also.contains(&t), "{t}");
    }
}

#[test]
fn a_changeling_token_has_creature_types_only() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Stalactite Dagger");
    cast_with(&mut g, c, first);
    let made = tokens(&g, 0, "Shapeshifter");
    assert_eq!(made.len(), 1);
    check_types(&g, made[0], &[]);
}

#[test]
fn every_creature_type_from_another_card_is_creature_types_only() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Maskwood Nexus");
        let bears = put(&mut g, 0, "Grizzly Bears");
        check_types(&g, bears, &[]);
        for name in ["Mutavault", "Soulstone Sanctuary"] {
            let mut g = multi(n);
            let land = put(&mut g, 0, name);
            act(&mut g, Action::Activate(land, 0));
            settle(&mut g);
            assert!(g.types_of(land).creature, "{name}");
            check_types(&g, land, &[]);
        }
    }
}

#[test]
fn a_crewed_vehicle_of_every_creature_type_is_still_a_vehicle() {
    let mut g = multi(2);
    put(&mut g, 0, "Maskwood Nexus");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    assert!(!g.has_subtype(copter, "Goblin"), "not a creature yet");
    act(&mut g, Action::ActivateWith(copter, 0, bears));
    settle(&mut g);
    assert!(g.types_of(copter).creature, "crewed");
    check_types(&g, copter, &["Vehicle"]);
}

#[test]
fn a_changeling_made_a_food_is_both() {
    for n in [2, 4] {
        let mut g = multi(n);
        let own = changelings(&mut g, n - 1);
        assert!(own.iter().all(|&x| !g.has_subtype(x, "Food")));
        put(&mut g, 0, "Ygra, Eater of All"); // other creatures are Food artifacts too
        for x in own {
            assert!(g.has_subtype(x, "Food"));
            check_types(&g, x, &[]);
        }
    }
}

#[test]
fn a_changeling_made_a_treasure_is_one() {
    let mut g = multi(2);
    let evin = put(&mut g, 0, "Evin, Waterdeep Opportunist"); // +2/+0 for each Treasure
    let plain = g.def_of(evin).power;
    let [one, _] = changelings(&mut g, 0);
    let v = put(&mut g, 0, "Vraska, Betrayal's Sting");
    g.objects[v.0 as usize].loyalty = 6;
    act(&mut g, Action::Loyalty(v, 1));
    act(&mut g, Action::Target(Target::Object(one)));
    settle(&mut g);
    // It loses its abilities, changeling too: a Treasure and nothing else.
    assert!(g.has_subtype(one, "Treasure") && !g.has_subtype(one, "Goblin"));
    assert_eq!(g.power(evin), plain + 2, "one Treasure, not the other changeling");
}

// ---- Changeling works in every zone (CR 702.73a): spells and library cards ----

/// Passes and answers yes until a library search is asked; its choices.
fn until_search(g: &mut Game) -> Vec<Action> {
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::Search { .. })) {
        guard += 1;
        assert!(guard < 200, "no search at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(g),
        };
        act(g, a);
    }
    g.legal_actions()
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

#[test]
fn a_changeling_spell_triggers_whenever_you_cast_an_elf_or_merfolk_spell() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Deeproot Waters");
        put(&mut g, 0, "Lys Alana Huntmaster");
        put(&mut g, 1, "Deeproot Waters");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let plain = hand(&mut g, 0, "Savannah Lions");
        cast_with(&mut g, plain, yes_or_first);
        assert!(tokens(&g, 0, "Merfolk").is_empty() && tokens(&g, 0, "Elf Warrior").is_empty());
        let c = hand(&mut g, 0, "Changeling Outcast");
        cast_with(&mut g, c, yes_or_first);
        assert_eq!(tokens(&g, 0, "Merfolk").len(), 1);
        assert_eq!(tokens(&g, 0, "Elf Warrior").len(), 1);
        // A kindred instant with changeling is an Elf and a Merfolk spell too.
        let swap = hand(&mut g, 0, "Crib Swap");
        act(&mut g, Action::Cast(swap));
        run(&mut g, |g| {
            let want = Action::Target(Target::Object(bears));
            if g.legal_actions().contains(&want) {
                want
            } else {
                yes_or_first(g)
            }
        });
        assert_eq!(tokens(&g, 0, "Merfolk").len(), 2);
        assert_eq!(tokens(&g, 0, "Elf Warrior").len(), 2);
        assert!(tokens(&g, 1, "Merfolk").is_empty(), "seat 1 cast nothing");
    }
}

#[test]
fn a_changeling_spell_is_a_spirit_spell_once_and_not_arcane() {
    let mut g = multi(2);
    put(&mut g, 0, "Sire of the Storm"); // a Spirit or Arcane spell: may draw a card
    let c = hand(&mut g, 0, "Changeling Outcast");
    let before = g.players[0].hand.len();
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(g.players[0].hand.len(), before, "cast one, drew one");
}

#[test]
fn a_changeling_spell_is_a_dragon_spell() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Firespitter Whelp"); // a noncreature or Dragon spell: 1 to each opponent
        let c = hand(&mut g, 0, "Changeling Outcast");
        cast_with(&mut g, c, first);
        assert_eq!(life(&g)[0], 40);
        assert!(life(&g)[1..].iter().all(|&l| l == 39), "{:?}", life(&g));
    }
}

#[test]
fn a_changeling_spell_isnt_a_lesson_saga_or_shrine_spell() {
    let mut g = multi(2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Guru Pathik");
    let c = hand(&mut g, 0, "Changeling Outcast");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(bears).counters, 0);
}

#[test]
fn a_search_for_a_goblin_card_finds_a_changeling() {
    for n in [2, 4] {
        let mut g = multi(n);
        let goblin = library(&mut g, 0, "Goblin Chieftain");
        let one = library(&mut g, 0, "Changeling Outcast");
        let swap = library(&mut g, 0, "Crib Swap");
        let bears = library(&mut g, 0, "Grizzly Bears");
        let matron = hand(&mut g, 0, "Goblin Matron");
        act(&mut g, Action::Cast(matron));
        let l = until_search(&mut g);
        for x in [goblin, one, swap] {
            assert!(l.contains(&Action::Pick(x)), "{l:?}");
        }
        assert!(!l.contains(&Action::Pick(bears)));
        act(&mut g, Action::Pick(one));
        settle(&mut g);
        assert_eq!(g.obj(one).zone, Zone::Hand);
    }
}

#[test]
fn a_search_for_a_dragon_creature_card_finds_only_creature_changelings() {
    let mut g = multi(2);
    let one = library(&mut g, 0, "Changeling Outcast");
    let swap = library(&mut g, 0, "Crib Swap");
    let triumph = hand(&mut g, 0, "Sarkhan's Triumph");
    act(&mut g, Action::Cast(triumph));
    let l = until_search(&mut g);
    assert!(
        l.contains(&Action::Pick(one)) && !l.contains(&Action::Pick(swap)),
        "{l:?}"
    );
}

#[test]
fn a_search_for_any_number_of_gods_finds_every_changeling() {
    let mut g = multi(2);
    let own = ["Changeling Outcast", "Universal Automaton"].map(|c| library(&mut g, 0, c));
    let tree = put(&mut g, 0, "The World Tree");
    let l = g.legal_actions();
    let search = l
        .iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == tree));
    act(&mut g, *search.expect("ten mana is there"));
    run(&mut g, first);
    for x in own {
        assert_eq!(g.obj(x).zone, Zone::Battlefield);
    }
}

#[test]
fn maskwood_nexus_covers_creature_spells_and_library_cards() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Maskwood Nexus");
        put(&mut g, 0, "Deeproot Waters");
        let shock = hand(&mut g, 0, "Shock");
        cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
        assert!(tokens(&g, 0, "Merfolk").is_empty(), "not a creature spell");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bears, first);
        assert_eq!(tokens(&g, 0, "Merfolk").len(), 1);
        let elves = library(&mut g, 0, "Llanowar Elves");
        let bolt = library(&mut g, 0, "Shock");
        let matron = hand(&mut g, 0, "Goblin Matron");
        act(&mut g, Action::Cast(matron));
        let l = until_search(&mut g);
        assert!(
            l.contains(&Action::Pick(elves)) && !l.contains(&Action::Pick(bolt)),
            "{l:?}"
        );
    }
}

#[test]
fn an_opponents_maskwood_nexus_changes_nothing_for_you() {
    let mut g = multi(4);
    put(&mut g, 2, "Maskwood Nexus");
    put(&mut g, 0, "Deeproot Waters");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert!(tokens(&g, 0, "Merfolk").is_empty());
}

// ---- Lands animated as Elementals ----

/// `land` is an Elemental and has no other creature type.
fn check_elemental(g: &Game, land: ObjId) {
    assert!(g.types_of(land).creature && g.types_of(land).land);
    assert!(g.has_subtype(land, "Elemental"));
    for t in ["Goblin", "Elf", "Ally", "Gate"] {
        assert!(!g.has_subtype(land, t), "{t}");
    }
}

#[test]
fn a_land_animated_by_nissa_is_only_an_elemental() {
    for n in [2, 4] {
        let mut g = multi(n);
        let land = named(&g, 0, "Forest")[0];
        let nissa = put(&mut g, 0, "Nissa, Who Shakes the World");
        g.objects[nissa.0 as usize].loyalty = 5;
        act(&mut g, Action::Loyalty(nissa, 0));
        act(&mut g, Action::Target(Target::Object(land)));
        settle(&mut g);
        check_elemental(&g, land);
        assert!(g.has_subtype(land, "Forest"));
        let power = g.power(land);
        put(&mut g, 0, "Goblin Chieftain");
        assert_eq!(g.power(land), power, "not a Goblin");
    }
}

#[test]
fn a_land_animated_by_titania_is_only_an_elemental_until_it_becomes_every_type() {
    for n in [2, 4] {
        let mut g = game_with(n, 7);
        let land = put(&mut g, 0, "Soulstone Sanctuary");
        let titania = put(&mut g, 0, "Titania, Gaea Incarnate");
        act(&mut g, Action::Activate(titania, 0));
        act(&mut g, Action::Target(Target::Object(land)));
        settle(&mut g);
        check_elemental(&g, land);
        // Its own ability, later, gives it all creature types (CR 613.7).
        act(&mut g, Action::Activate(land, 0));
        settle(&mut g);
        for t in ["Goblin", "Elf", "Ally", "Elemental"] {
            assert!(g.has_subtype(land, t), "{t}");
        }
        assert!(!g.has_subtype(land, "Gate"));
    }
}

// ---- "No" to conspire's second creature ----

#[test]
fn no_to_conspires_second_creature_casts_the_spell_without_it() {
    for n in [2, 4] {
        let mut g = multi(n);
        let two = conspirators(&mut g);
        let card = hand(&mut g, 0, "Rally the Galadhrim");
        act(&mut g, Action::CastWith(card, two.0));
        assert_eq!(g.legal_actions(), vec![Action::Pick(two.1), Action::No]);
        act(&mut g, Action::No);
        assert!(matches!(g.pending, Pending::ChooseTarget(_)), "being cast");
        assert!(!rally(&mut g, two, true), "not asked again");
        assert!(!g.obj(two.0).tapped && !g.obj(two.1).tapped);
        assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
    }
}
