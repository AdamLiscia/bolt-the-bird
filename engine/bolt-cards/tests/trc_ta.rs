//! Cards week 12-20, lane TA (Star Trek precons). Scripts in src/scripts/trc_ta.rs. Helpers copied from
//! tests/wanted_a.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with the first legal one.
fn attack(g: &mut Game, attacker: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// The top `n` cards of `p`'s library (top first).
fn top_cards(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    g.players[p].library.iter().rev().take(n).copied().collect()
}

// Parked (need bolt-core pieces; see the lane report). Commanders: Jean-Luc Picard, Luminary
// (another-historic-MV-3+-enters trigger), Commander Spock and Christine Chapel, Colossal Clone
// Master, Lt. Arex, Lieutenant Nyota Uhura, Chief Montgomery Scott (differently named lands), Worf,
// Defiant Commander (Battlefront; Klingon Warrior token), The Borg Queen (assimilate). Token cards
// left to lane TB: Captain Janeway, M'Ress, Shuttlecraft Galileo, Worf, Son of Mogh (Officer),
// Tribble Cluster (Tribble), U.S.S. Stargazer (Spacecraft Illusion). The rest: Sam Kirk, Spot,
// McCoy, Kes, Planet Killer, Command Chair, On the Shoulders of Giants, Fractured Identity,
// Chronomantic Escape, U.S.S. Enterprise-C, U.S.S. Defiant (Mirror Migrant), The Guardian of
// Forever, Janice Rand, Guinan, Ensign Harry Kim, B'Elanna Torres, Unification, Ezri Dax, Reg
// Barclay, Cmdr. Troi, Pavel Chekov, Tuvok, Captain Kirk, T'Pring, Starfleet Communicator,
// S.S. Botany Bay, U.S.S. Farragut.
#[test]
fn every_lane_trc_ta_card_is_supported() {
    for &name in bolt_cards::scripts::TRC_TA_SCRIPTED {
        supported(name);
    }
}

/// Player 0 draws their second card this turn (the first was the draw step's): Spectral Sailor's
/// "{3}{U}: Draw a card.", resolved.
fn second_draw(g: &mut Game) {
    let sailor = put(g, 0, "Spectral Sailor");
    act(g, Action::Activate(sailor, 0));
    settle(g);
}

#[test]
fn dr_pulaski_gains_4_life_on_the_second_draw() {
    let mut g = game2();
    put(&mut g, 0, "Dr. Pulaski, Cynical Clinician");
    second_draw(&mut g);
    assert_eq!(life(&g), vec![44, 40]);
}

#[test]
fn ro_laren_burns_each_opponent_on_the_second_draw_and_rummages() {
    let mut g = game_n(3);
    let ro = put(&mut g, 0, "Ro Laren, Double Agent");
    second_draw(&mut g);
    assert_eq!(life(&g), vec![40, 38, 38]);
    let junk = hand(&mut g, 0, "Grizzly Bears");
    let size = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(ro, 0, junk));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), size);
    assert!(g.obj(ro).tapped);
    assert_eq!(g.obj(junk).zone, Zone::Graveyard);
}

#[test]
fn rom_and_leeta_make_two_tapped_treasures_on_the_second_draw() {
    let mut g = game2();
    put(&mut g, 0, "Rom and Leeta, Unlikely Pair");
    second_draw(&mut g);
    let t = tokens(&g, 0, "Treasure");
    assert_eq!(t.len(), 2);
    assert!(t.iter().all(|&x| g.obj(x).tapped));
}

#[test]
fn beverly_crusher_counters_up_to_three_creatures() {
    let mut g = game2();
    put(&mut g, 0, "Beverly Crusher, Ship's Doctor");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = put(&mut g, 0, "Savannah Lions");
    let sailor = put(&mut g, 0, "Spectral Sailor");
    act(&mut g, Action::Activate(sailor, 0));
    run(
        &mut g,
        pick(vec![Target::Object(a), Target::Object(b), Target::Object(c)]),
    );
    for x in [a, b, c] {
        assert_eq!(g.obj(x).counters, 1);
    }
    assert_eq!(g.obj(sailor).counters, 0);
}

#[test]
fn chief_miles_obrien_doubles_the_counters_on_his_target() {
    let mut g = game2();
    put(&mut g, 0, "Chief Miles O'Brien");
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].counters = 3;
    let sailor = put(&mut g, 0, "Spectral Sailor");
    act(&mut g, Action::Activate(sailor, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).counters, 6);
}

#[test]
fn tom_paris_gives_your_creatures_four_keywords_on_the_second_draw() {
    let mut g = game2();
    let tom = put(&mut g, 0, "Tom Paris, Risk-Taker");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    second_draw(&mut g);
    for x in [tom, bear] {
        let k = g.keywords(x);
        assert!(
            k.has(Keywords::FLYING)
                && k.has(Keywords::DOUBLE_STRIKE)
                && k.has(Keywords::VIGILANCE)
                && k.has(Keywords::HASTE)
        );
    }
    assert!(!g.keywords(theirs).has(Keywords::FLYING));
}

#[test]
fn julian_bashir_grows_and_reanimates_up_to_his_power_when_he_attacks() {
    let mut g = game2();
    let julian = put(&mut g, 0, "Julian Bashir, Frontier Doctor");
    second_draw(&mut g);
    assert_eq!(g.power(julian), 2);
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let big = graveyard(&mut g, 0, "Fortress Crab");
    attack(&mut g, julian, 1);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(big).zone, Zone::Graveyard);
}

#[test]
fn syndicate_liquidators_landfall_puts_two_counters_on_your_creature() {
    let mut g = game2();
    let liq = put(&mut g, 0, "Syndicate Liquidators");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).counters, 2);
    assert_eq!(g.obj(liq).counters, 0);
}

#[test]
fn cold_blooded_crew_counters_on_entry_and_landcycles() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let crew = hand(&mut g, 0, "Cold-Blooded Crew");
    cast_with(&mut g, crew, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).counters, 2);
    assert_eq!(g.def_of(crew).not_blocked_by_power_at_most, Some(2));
    let crew2 = hand(&mut g, 0, "Cold-Blooded Crew");
    let size = g.players[0].hand.len();
    act(&mut g, Action::Activate(crew2, 0));
    settle(&mut g);
    assert_eq!(g.obj(crew2).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), size);
}

#[test]
fn data_discovers_4_on_the_second_draw() {
    let mut g = game2();
    put(&mut g, 0, "Data, Exploring Humanity");
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let plains = g.add_card(0, cid("Plains"), Zone::Library); // the Sailor's draw
    for x in [bears, plains] {
        g.players[0].library.retain(|&y| y != x);
        g.players[0].library.push(x); // the top
    }
    second_draw(&mut g);
    assert_eq!(g.obj(plains).zone, Zone::Hand);
    assert_eq!(g.pending, Pending::FreeCast(0), "discover 4 offers the Bears");
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

#[test]
fn vic_fontaine_pumps_and_gives_lifelink_on_the_second_draw() {
    let mut g = game2();
    put(&mut g, 0, "Vic Fontaine, One Night Only");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let sailor = put(&mut g, 0, "Spectral Sailor");
    act(&mut g, Action::Activate(sailor, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.power(bear), 4);
    assert!(g.keywords(bear).has(Keywords::LIFELINK));
}

#[test]
fn amanda_grayson_landfall_puts_two_counters_on_your_creature() {
    let mut g = game2();
    put(&mut g, 0, "Amanda Grayson, Logic's Link");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).counters, 2);
}

#[test]
fn chief_kyle_flickers_another_creature_until_the_end_step() {
    let mut g = game2();
    put(&mut g, 0, "Chief Kyle, Transporter Tech");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    advance(&mut g, |g| {
        g.permanents(0).any(|x| g.def_of(x).name == "Grizzly Bears")
    });
}

#[test]
fn temporal_tribulation_flickers_two_of_your_permanents() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let tt = hand(&mut g, 0, "Temporal Tribulation");
    cast_with(&mut g, tt, pick(vec![Target::Object(bear), Target::Object(ring)]));
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    assert!(g.def_of(tt).flashback.is_some());
    advance(&mut g, |g| {
        named(g, 0, "Grizzly Bears").len() == 1 && named(g, 0, "Sol Ring").len() == 1
    });
}

#[test]
fn malfunctioning_holodeck_exiles_an_opponents_nonland_permanent() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let h = hand(&mut g, 0, "Malfunctioning Holodeck");
    cast_with(&mut g, h, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    assert!(g.def_of(h).ward.is_some());
}

#[test]
fn commander_riker_draws_two_for_you_and_the_target_opponent() {
    let mut g = game2();
    let riker = put(&mut g, 0, "Commander William Riker");
    let before = [g.players[0].hand.len(), g.players[1].hand.len()];
    act(&mut g, Action::Activate(riker, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[0].hand.len(), before[0] + 2);
    assert_eq!(g.players[1].hand.len(), before[1] + 2);
}

#[test]
fn fleet_captain_pike_taps_and_untaps_two_other_creatures() {
    let mut g = game2();
    let pike = put(&mut g, 0, "Fleet Captain Christopher Pike");
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Savannah Lions");
    act(&mut g, Action::Activate(pike, 1));
    run(&mut g, pick(vec![Target::Object(a), Target::Object(b)]));
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    g.objects[pike.0 as usize].tapped = false;
    act(&mut g, Action::Activate(pike, 0));
    run(&mut g, pick(vec![Target::Object(a), Target::Object(b)]));
    assert!(!g.obj(a).tapped && !g.obj(b).tapped);
}

#[test]
fn giant_space_amoeba_shrinks_a_defender_and_copies_itself_on_attack() {
    let mut g = game2();
    let amoeba = put(&mut g, 0, "Giant Space Amoeba");
    let bear = put(&mut g, 1, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(amoeba));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.power(bear), -1);
    assert_eq!(tokens(&g, 0, "Giant Space Amoeba").len(), 1);
}

#[test]
fn uss_defiant_tough_little_ship_destroys_an_artifact_and_stations_at_5() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let ship = hand(&mut g, 0, "U.S.S. Defiant, Tough Little Ship");
    cast_with(&mut g, ship, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert!(!g.types_of(ship).creature);
    g.objects[ship.0 as usize].kind_counters = 5;
    assert!(g.types_of(ship).creature && g.keywords(ship).has(Keywords::HEXPROOF));
}

#[test]
fn uss_enterprise_e_destroys_all_tapped_creatures() {
    let mut g = game2();
    let tapped = put(&mut g, 1, "Grizzly Bears");
    g.objects[tapped.0 as usize].tapped = true;
    let untapped = put(&mut g, 1, "Savannah Lions");
    let ship = hand(&mut g, 0, "U.S.S. Enterprise-E, Sovereign");
    cast_with(&mut g, ship, first);
    assert_eq!(g.obj(tapped).zone, Zone::Graveyard);
    assert_eq!(g.obj(untapped).zone, Zone::Battlefield);
}

#[test]
fn starship_enterprise_charges_on_landfall_and_stations() {
    let mut g = game2();
    let ship = put(&mut g, 0, "Starship Enterprise");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!(g.obj(ship).kind_counters, 4);
    let crab = put(&mut g, 0, "Fortress Crab");
    act(&mut g, Action::ActivateWith(ship, 0, crab));
    settle(&mut g);
    assert_eq!(g.obj(ship).kind_counters, 4 + g.power(crab));
    g.objects[ship.0 as usize].kind_counters = 16;
    assert!(g.types_of(ship).creature);
}

#[test]
fn geordi_is_unblockable_with_a_spacecraft_and_draws_on_combat_damage() {
    let mut g = game2();
    let geordi = put(&mut g, 0, "Geordi La Forge, Innovator");
    assert!(!g.keywords(geordi).has(Keywords::UNBLOCKABLE));
    put(&mut g, 0, "Starship Enterprise"); // a Spacecraft, not yet a creature
    assert!(g.keywords(geordi).has(Keywords::UNBLOCKABLE));
    let size = g.players[0].hand.len();
    attack(&mut g, geordi, 1);
    assert_eq!(g.players[0].hand.len(), size + 1);
    assert_eq!(life(&g)[1], 38);
}

#[test]
fn lieutenant_sulu_explores_when_he_becomes_tapped() {
    let mut g = game2();
    let sulu = put(&mut g, 0, "Lieutenant Hikaru Sulu");
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    g.players[0].library.retain(|&y| y != bears);
    g.players[0].library.push(bears); // the top: a nonland, so a counter
    attack(&mut g, sulu, 1);
    assert_eq!(g.obj(sulu).counters, 1);
    act(&mut g, Action::Activate(sulu, 0));
    run(&mut g, pick(vec![Target::Object(sulu)]));
    assert!(g.keywords(sulu).has(Keywords::UNBLOCKABLE));
}

#[test]
fn balance_of_terror_chapter_one_destroys_an_artifact() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let saga = hand(&mut g, 0, "Balance of Terror");
    cast_with(&mut g, saga, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
}

#[test]
fn uss_prometheus_hits_each_other_opponent_only_at_8_counters() {
    for (counters, other_hit) in [(8, true), (7, false)] {
        let mut g = multi(3);
        let ship = put(&mut g, 0, "U.S.S. Prometheus, Prototype");
        g.objects[ship.0 as usize].kind_counters = counters;
        assert!(g.types_of(ship).creature);
        attack(&mut g, ship, 1);
        let l = life(&g);
        assert_eq!(l[1], 34);
        assert_eq!(l[2], if other_hit { 34 } else { 40 }, "{counters} counters");
    }
}

#[test]
fn jefferies_tube_charges_an_artifact_and_draws_into_a_tapped_land() {
    let mut g = game2();
    let tube = put(&mut g, 0, "Jefferies Tube");
    let ship = put(&mut g, 0, "Starship Enterprise");
    act(&mut g, Action::Activate(tube, 0));
    run(&mut g, pick(vec![Target::Object(ship)]));
    assert_eq!(g.obj(ship).kind_counters, 2);
    g.objects[tube.0 as usize].tapped = false;
    let forest = hand(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(tube, 2));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(forest)) {
            Action::Pick(forest)
        } else {
            l[0]
        }
    });
    assert!(g.obj(forest).zone == Zone::Battlefield && g.obj(forest).tapped);
}
