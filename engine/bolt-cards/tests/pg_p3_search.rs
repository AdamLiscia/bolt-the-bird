//! Part 3, Mac lane PA: library-search families (tutors, ramp sorceries). Engine pieces in
//! game/lp_pa.rs. Cards whose text mentions players are also tested at 4 seats.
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
            for _ in 0..5 {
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

fn game4() -> Game {
    game_n(4)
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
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

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn decision(g: &Game) -> Decision {
    g.decision
        .clone()
        .unwrap_or_else(|| panic!("no decision: {:?}", g.pending))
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

/// Resolves everything, picking `c` whenever it's offered (else the first answer).
fn run_picking(g: &mut Game, cs: &[ObjId]) {
    let cs = cs.to_vec();
    run(g, |g| {
        let l = g.legal_actions();
        cs.iter()
            .map(|&c| Action::Pick(c))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
}

/// The cards the current search offers.
fn offered(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(c),
            _ => None,
        })
        .collect()
}

/// Casts `c` with `cast` and resolves it up to the first search, returning what it offers.
fn cast_to_search(g: &mut Game, cast: Action) -> Vec<ObjId> {
    act(g, cast);
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::Search { .. })) {
        guard += 1;
        assert!(guard < 100, "no search: {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Decide(_) | Pending::ChooseTarget(_) => first(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    offered(g)
}

fn lib_top(g: &Game, p: usize, k: usize) -> ObjId {
    let lib = &g.players[p].library;
    lib[lib.len() - 1 - k]
}

#[test]
fn every_part3_search_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_SEARCH_SCRIPTED {
        supported(name);
    }
}

// ---- Tutors ----

#[test]
fn altar_of_bone_sacrifices_a_creature_and_finds_a_creature() {
    let mut g = game2();
    let lions = put(&mut g, 0, "Savannah Lions");
    let angel = top(&mut g, 0, "Serra Angel");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Altar of Bone");
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "the sacrifice is required"
    );
    let found = cast_to_search(&mut g, Action::CastWith(c, lions));
    assert_eq!(g.obj(lions).zone, Zone::Graveyard);
    assert!(found.contains(&angel) && !found.contains(&bolt));
    run_picking(&mut g, &[angel]);
    assert_eq!(g.obj(angel).zone, Zone::Hand);
}

#[test]
fn cruel_and_sylvan_and_personal_tutor_put_the_card_on_top() {
    let mut g = game2();
    let bolt = top(&mut g, 0, "Lightning Bolt");
    top(&mut g, 0, "Plains");
    let c = hand(&mut g, 0, "Cruel Tutor");
    cast_to_search(&mut g, Action::Cast(c));
    run_picking(&mut g, &[bolt]);
    assert_eq!(lib_top(&g, 0, 0), bolt);
    assert_eq!(g.players[0].life, 38);

    let mut g = game2();
    let angel = top(&mut g, 0, "Serra Angel");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Sylvan Tutor");
    let found = cast_to_search(&mut g, Action::Cast(c));
    assert!(found.contains(&angel) && !found.contains(&bolt));
    run_picking(&mut g, &[angel]);
    assert_eq!(lib_top(&g, 0, 0), angel);

    let mut g = game2();
    let wrath = top(&mut g, 0, "Wrath of God");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Personal Tutor");
    let found = cast_to_search(&mut g, Action::Cast(c));
    assert_eq!(found, vec![wrath], "sorcery cards only");
    run_picking(&mut g, &[wrath]);
    assert_eq!(lib_top(&g, 0, 0), wrath);
    let _ = bolt;
}

#[test]
fn dark_petition_adds_bbb_with_spell_mastery() {
    for mastery in [false, true] {
        let mut g = game2();
        graveyard(&mut g, 0, "Lightning Bolt");
        if mastery {
            graveyard(&mut g, 0, "Wrath of God");
        }
        let bolt = top(&mut g, 0, "Lightning Bolt");
        let c = hand(&mut g, 0, "Dark Petition");
        cast_to_search(&mut g, Action::Cast(c));
        run_picking(&mut g, &[bolt]);
        assert_eq!(g.obj(bolt).zone, Zone::Hand);
        assert_eq!(
            g.players[0].pool.len(),
            if mastery { 3 } else { 0 },
            "mastery {mastery}"
        );
    }
}

#[test]
fn dinas_guidance_puts_the_creature_into_hand_or_graveyard_as_you_choose() {
    for to_graveyard in [false, true] {
        let mut g = game2();
        let angel = top(&mut g, 0, "Serra Angel");
        let c = hand(&mut g, 0, "Dina's Guidance");
        cast_to_search(&mut g, Action::Cast(c));
        act(&mut g, Action::Pick(angel));
        assert!(matches!(g.decision, Some(Decision::May)), "the player chooses");
        act(&mut g, if to_graveyard { Action::Yes } else { Action::No });
        settle(&mut g);
        let want = if to_graveyard { Zone::Graveyard } else { Zone::Hand };
        assert_eq!(g.obj(angel).zone, want);
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
}

#[test]
fn firemind_foresight_finds_instants_with_mana_value_3_2_1() {
    let mut g = game2();
    let downfall = top(&mut g, 0, "Hero's Downfall");
    let counter = top(&mut g, 0, "Counterspell");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let wrath = top(&mut g, 0, "Wrath of God");
    let c = hand(&mut g, 0, "Firemind's Foresight");
    let found = cast_to_search(&mut g, Action::Cast(c));
    assert_eq!(found, vec![downfall], "mana value 3 first");
    run_picking(&mut g, &[downfall, counter, bolt]);
    for x in [downfall, counter, bolt] {
        assert_eq!(g.obj(x).zone, Zone::Hand);
    }
    assert_eq!(g.obj(wrath).zone, Zone::Library);
}

#[test]
fn illicit_shipment_copies_with_casualty() {
    let mut g = game2();
    let angel = put(&mut g, 0, "Serra Angel");
    let a = top(&mut g, 0, "Lightning Bolt");
    let b = top(&mut g, 0, "Counterspell");
    let c = hand(&mut g, 0, "Illicit Shipment");
    act(&mut g, Action::CastWith(c, angel));
    run_picking(&mut g, &[a, b]);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(
        (g.obj(a).zone, g.obj(b).zone),
        (Zone::Hand, Zone::Hand),
        "the copy searches too"
    );
}

#[test]
fn increasing_ambition_finds_two_when_flashed_back() {
    let mut g = game2();
    let a = top(&mut g, 0, "Lightning Bolt");
    let b = top(&mut g, 0, "Counterspell");
    let c = hand(&mut g, 0, "Increasing Ambition");
    cast_to_search(&mut g, Action::Cast(c));
    run_picking(&mut g, &[a, b]);
    assert_eq!(
        (g.obj(a).zone, g.obj(b).zone),
        (Zone::Hand, Zone::Library),
        "one from hand"
    );
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    for land in ["Swamp", "Swamp", "Swamp", "Swamp", "Swamp"] {
        put(&mut g, 0, land);
    }
    let d = top(&mut g, 0, "Wrath of God");
    cast_to_search(&mut g, Action::CastFlashback(c));
    run_picking(&mut g, &[b, d]);
    assert_eq!(
        (g.obj(b).zone, g.obj(d).zone),
        (Zone::Hand, Zone::Hand),
        "two from a graveyard"
    );
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn insatiable_avarice_spree_modes() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let bolt = top(&mut g, 0, "Lightning Bolt");
        let c = hand(&mut g, 0, "Insatiable Avarice");
        let q = n - 1;
        let h = g.players[q].hand.len();
        act(&mut g, Action::CastModal(c, 2));
        let mut offered_players = Vec::new();
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(Target::Player(q))) {
                offered_players = player_targets(g);
                Action::Target(Target::Player(q))
            } else if l.contains(&Action::Pick(bolt)) {
                Action::Pick(bolt)
            } else {
                l[0]
            }
        });
        assert_eq!(offered_players, (0..n).collect::<Vec<_>>(), "target player");
        assert_eq!(lib_top(&g, 0, 0), bolt);
        assert_eq!(g.players[q].hand.len(), h + 3);
        assert_eq!(g.players[q].life, 37);
    }
}

#[test]
fn long_term_plans_puts_it_third_from_the_top() {
    let mut g = game2();
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Long-Term Plans");
    cast_to_search(&mut g, Action::Cast(c));
    run_picking(&mut g, &[bolt]);
    assert_eq!(lib_top(&g, 0, 2), bolt);
}

#[test]
fn profane_tutor_is_suspended_for_1b() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Profane Tutor");
    assert!(!g.legal_actions().contains(&Action::Cast(c)), "no mana cost");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Exile);
    assert_eq!(g.obj(c).time_counters, 2);
}

#[test]
fn razakeths_rite_tutors_and_cycles() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Razaketh's Rite");
    let h = g.players[0].hand.len();
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), h, "discarded one, drew one");
    let c = hand(&mut g, 0, "Razaketh's Rite");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    cast_to_search(&mut g, Action::Cast(c));
    run_picking(&mut g, &[bolt]);
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
}

#[test]
fn ringsight_finds_a_card_sharing_a_color_with_your_legend() {
    let mut g = game2();
    put(&mut g, 0, "Krenko, Mob Boss"); // red
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let counter = top(&mut g, 0, "Counterspell");
    let c = hand(&mut g, 0, "Ringsight");
    let found = cast_to_search(&mut g, Action::Cast(c));
    assert!(found.contains(&bolt) && !found.contains(&counter));
    run_picking(&mut g, &[bolt]);
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
}

#[test]
fn solve_the_equation_finds_an_instant_or_sorcery() {
    let mut g = game2();
    let angel = top(&mut g, 0, "Serra Angel");
    let wrath = top(&mut g, 0, "Wrath of God");
    let c = hand(&mut g, 0, "Solve the Equation");
    let found = cast_to_search(&mut g, Action::Cast(c));
    assert!(found.contains(&wrath) && !found.contains(&angel));
    run_picking(&mut g, &[wrath]);
    assert_eq!(g.obj(wrath).zone, Zone::Hand);
}

#[test]
fn whir_of_invention_puts_an_artifact_with_mana_value_x_or_less_onto_the_battlefield() {
    let mut g = game2();
    let ring = top(&mut g, 0, "Sol Ring");
    let staff = top(&mut g, 0, "Thornbite Staff"); // mana value 3
    let c = hand(&mut g, 0, "Whir of Invention");
    let found = cast_to_search(&mut g, Action::CastX(c, 1));
    assert!(found.contains(&ring) && !found.contains(&staff));
    run_picking(&mut g, &[ring]);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
}

// ---- Ramp sorceries (search for land) ----

/// Answers with a library pick when one is offered, else `Yes`, else the first legal action.
fn pick_any(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(_)))
        .or_else(|| l.contains(&Action::Yes).then_some(Action::Yes))
        .unwrap_or(l[0])
}

fn lands(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.types_of(x).land).count()
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// Casts `name` with `cast` (given the card), resolving with `pick_any`; returns the change in
/// player 0's lands on the battlefield, the untapped lands there, and the change in hand size (the
/// spell excluded).
fn ramp(g: &mut Game, name: &str, cast: impl Fn(ObjId) -> Action) -> (usize, usize, i64) {
    let c = hand(g, 0, name);
    let (l, h) = (lands(g, 0), g.players[0].hand.len() as i64 - 1);
    act(g, cast(c));
    run(g, pick_any);
    let untapped = lands(g, 0) - tapped_lands(g, 0);
    (lands(g, 0) - l, untapped, g.players[0].hand.len() as i64 - h)
}

#[test]
fn basic_land_ramp_to_battlefield_and_hand() {
    // (card, lands onto the battlefield, cards into hand)
    for (name, bf, to_hand) in [
        ("Explosive Vegetation", 2, 0),
        ("Shared Roots", 1, 0),
        ("Natural Connection", 1, 0),
        ("Untamed Wilds", 1, 0),
        ("Search for Tomorrow", 1, 0),
        ("Terramorph", 1, 0),
        ("Nissa's Renewal", 3, 0),
        ("Nissa's Expedition", 2, 0),
        ("Reshape the Earth", 10, 0),
        ("Growth Spasm", 1, 0),
        ("Lay of the Land", 0, 1),
        ("Seek the Horizon", 0, 3),
        ("Environmental Sciences", 0, 1),
        ("Attune with Aether", 0, 1),
        ("Many Partings", 0, 1),
        ("Viewpoint Synchronization", 2, 1),
        ("Flare of Cultivation", 1, 1),
    ] {
        let mut g = game2();
        let (got_bf, _, got_hand) = ramp(&mut g, name, Action::Cast);
        assert_eq!((got_bf, got_hand), (bf, to_hand), "{name}");
    }
}

#[test]
fn ramp_riders_tapped_untapped_life_energy_tokens_rebound() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Untamed Wilds");
    act(&mut g, Action::Cast(c));
    let mut found = None;
    run(&mut g, |g| {
        let a = pick_any(g);
        if let Action::Pick(x) = a {
            found = Some(x);
        }
        a
    });
    assert!(!g.obj(found.unwrap()).tapped, "untapped");

    let mut g = game2();
    ramp(&mut g, "Nissa's Renewal", Action::Cast);
    assert_eq!(g.players[0].life, 47);
    let mut g = game2();
    ramp(&mut g, "Environmental Sciences", Action::Cast);
    assert_eq!(g.players[0].life, 42);
    let mut g = game2();
    ramp(&mut g, "Attune with Aether", Action::Cast);
    assert_eq!(g.players[0].energy, 2);
    let mut g = game2();
    ramp(&mut g, "Many Partings", Action::Cast);
    assert_eq!(tokens(&g, 0, "Food"), 1);
    let mut g = game2();
    ramp(&mut g, "Growth Spasm", Action::Cast);
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn"), 1);
    let mut g = game2();
    let t = hand(&mut g, 0, "Terramorph");
    act(&mut g, Action::Cast(t));
    run(&mut g, pick_any);
    assert_eq!(g.obj(t).zone, Zone::Exile, "rebound");
}

#[test]
fn search_for_tomorrow_can_be_suspended() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Search for Tomorrow");
    assert!(g.legal_actions().contains(&Action::Cast(c)));
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((g.obj(c).zone, g.obj(c).time_counters), (Zone::Exile, 2));
}

#[test]
fn flare_of_cultivation_may_sacrifice_a_nontoken_green_creature() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let lions = put(&mut g, 0, "Savannah Lions");
    let c = hand(&mut g, 0, "Flare of Cultivation");
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastWith(c, elf)) && !l.contains(&Action::CastWith(c, lions)));
    act(&mut g, Action::CastWith(c, elf));
    run(&mut g, pick_any);
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    assert_eq!(
        tapped_lands(&g, 0),
        1,
        "only the land it put onto the battlefield tapped"
    );
}

#[test]
fn fork_in_the_road_one_to_hand_one_to_graveyard() {
    let mut g = game2();
    let gy = g.players[0].graveyard.len();
    let (bf, _, h) = ramp(&mut g, "Fork in the Road", Action::Cast);
    assert_eq!((bf, h), (0, 1));
    assert_eq!(g.players[0].graveyard.len(), gy + 2, "a land and the spell");
}

#[test]
fn deathsprout_destroys_then_ramps() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Deathsprout");
    let l = lands(&g, 0);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(angel)));
    run(&mut g, pick_any);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(lands(&g, 0), l + 1);
}

#[test]
fn cycle_of_renewal_sacrifices_a_land_for_two() {
    let mut g = game2();
    let (bf, _, _) = ramp(&mut g, "Cycle of Renewal", Action::Cast);
    assert_eq!(bf as i64, 1, "one sacrificed, two found");
}

#[test]
fn far_wanderings_finds_three_with_threshold() {
    for (cards, want) in [(0, 1), (7, 3)] {
        let mut g = game2();
        for _ in 0..cards {
            graveyard(&mut g, 0, "Lightning Bolt");
        }
        let (bf, _, _) = ramp(&mut g, "Far Wanderings", Action::Cast);
        assert_eq!(bf, want, "{cards} in the graveyard");
    }
}

#[test]
fn traverse_the_ulvenwald_with_delirium_finds_a_creature() {
    for delirium in [false, true] {
        let mut g = game2();
        let angel = top(&mut g, 0, "Serra Angel");
        if delirium {
            for name in ["Lightning Bolt", "Wrath of God", "Sol Ring", "Forest"] {
                graveyard(&mut g, 0, name);
            }
        }
        let c = hand(&mut g, 0, "Traverse the Ulvenwald");
        let found = cast_to_search(&mut g, Action::Cast(c));
        assert_eq!(found.contains(&angel), delirium);
        run(&mut g, pick_any);
    }
}

#[test]
fn up_to_x_basics_counts() {
    // Harvest Season: tapped creatures; Traverse the Outlands: greatest power; Celebrate the
    // Harvest: different powers; Boundless Realms: lands.
    let setup = |g: &mut Game| {
        let a = put(g, 0, "Serra Angel"); // 4
        put(g, 0, "Savannah Lions"); // 2
        put(g, 0, "Llanowar Elves"); // 1
        g.objects[a.0 as usize].tapped = true;
    };
    for (name, want) in [
        ("Harvest Season", 1),
        ("Traverse the Outlands", 4),
        ("Celebrate the Harvest", 3),
    ] {
        let mut g = game2();
        setup(&mut g);
        let (bf, _, _) = ramp(&mut g, name, Action::Cast);
        assert_eq!(bf, want, "{name}");
    }
    let mut g = game2();
    let (bf, _, _) = ramp(&mut g, "Boundless Realms", Action::Cast);
    assert_eq!(bf, 25, "X = 25 lands");
}

#[test]
fn hour_of_promise_and_map_the_frontier_find_deserts() {
    let mut g = game2();
    let d1 = top(&mut g, 0, "Desert of the Fervent");
    let d2 = top(&mut g, 0, "Desert of the Glorified");
    put(&mut g, 0, "Desert of the Indomitable");
    let c = hand(&mut g, 0, "Hour of Promise");
    cast_to_search(&mut g, Action::Cast(c));
    run_picking(&mut g, &[d1, d2]);
    assert_eq!(tokens(&g, 0, "Zombie"), 2, "three Deserts");

    let mut g = game2();
    let d = top(&mut g, 0, "Desert of the Fervent");
    let sol = top(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Map the Frontier");
    let found = cast_to_search(&mut g, Action::Cast(c));
    assert!(found.contains(&d) && !found.contains(&sol));
    run_picking(&mut g, &[d]);
    assert_eq!(g.obj(d).zone, Zone::Battlefield);
    assert!(g.obj(d).tapped);
}

#[test]
fn into_the_north_finds_a_snow_land() {
    let mut g = game2();
    let snow = top(&mut g, 0, "Snow-Covered Forest");
    let c = hand(&mut g, 0, "Into the North");
    let found = cast_to_search(&mut g, Action::Cast(c));
    assert_eq!(found, vec![snow], "plain basics aren't snow");
    run_picking(&mut g, &[snow]);
    assert!(g.obj(snow).zone == Zone::Battlefield && g.obj(snow).tapped);
}

#[test]
fn prishes_wanderings_counter_when_you_search() {
    let mut g = game2();
    let lions = put(&mut g, 0, "Savannah Lions");
    let c = hand(&mut g, 0, "Prishe's Wanderings");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(lions))) {
            Action::Target(obj(lions))
        } else {
            pick_any(g)
        }
    });
    assert_eq!(g.power(lions), 3);
}

#[test]
fn path_to_the_festival_scries_with_three_basic_types() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Path to the Festival");
    act(&mut g, Action::Cast(c));
    let mut scried = false;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::Scry { .. })) {
            scried = true;
        }
        pick_any(g)
    });
    assert!(scried, "five basic land types");
    assert!(g.def_of(c).flashback.is_some());
}

#[test]
fn secret_salvage_finds_every_copy_of_that_name() {
    let mut g = game2();
    let gone = graveyard(&mut g, 0, "Llanowar Elves");
    let a = top(&mut g, 0, "Llanowar Elves");
    let b = top(&mut g, 0, "Llanowar Elves");
    let other = top(&mut g, 0, "Savannah Lions");
    let c = hand(&mut g, 0, "Secret Salvage");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(gone)));
    let mut offered_now = Vec::new();
    run(&mut g, |g| {
        if offered_now.is_empty() {
            offered_now = offered(g);
        }
        pick_any(g)
    });
    assert!(!offered_now.contains(&other));
    assert_eq!(g.obj(gone).zone, Zone::Exile);
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Hand, Zone::Hand));
}

#[test]
fn tend_the_sprigs_makes_a_treefolk_with_seven_lands() {
    let mut g = game2();
    ramp(&mut g, "Tend the Sprigs", Action::Cast);
    assert_eq!(tokens(&g, 0, "Treefolk"), 1);
    let t = g.permanents(0).find(|&x| g.def_of(x).name == "Treefolk").unwrap();
    assert_eq!((g.power(t), g.toughness(t)), (3, 4));
    assert!(g.keywords(t).has(Keywords::REACH));
}

#[test]
fn vastwood_surge_kicked_puts_counters_on_your_creatures() {
    let mut g = game2();
    let lions = put(&mut g, 0, "Savannah Lions");
    let (bf, _, _) = ramp(&mut g, "Vastwood Surge", Action::CastKicked);
    assert_eq!(bf, 2);
    assert_eq!(g.power(lions), 4);
}

#[test]
fn verdant_confluence_all_three_modes() {
    let mut g = game2();
    let lions = put(&mut g, 0, "Savannah Lions");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Verdant Confluence");
    let l = lands(&g, 0);
    act(&mut g, Action::CastModal(c, 4)); // counters, return, search
    run(&mut g, |g| {
        let la = g.legal_actions();
        for t in [Action::Target(obj(lions)), Action::Target(obj(ring))] {
            if la.contains(&t) {
                return t;
            }
        }
        pick_any(g)
    });
    assert_eq!(g.power(lions), 4);
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    assert_eq!(lands(&g, 0), l + 1);
}

#[test]
fn aangs_journey_kicked_finds_a_shrine_too() {
    let mut g = game2();
    let (_, _, h) = ramp(&mut g, "Aang's Journey", Action::Cast);
    assert_eq!(h, 1);
    assert_eq!(g.players[0].life, 42);
    let mut g = game2();
    let shrine = top(&mut g, 0, "Go-Shintai of Ancient Wars");
    let (_, _, h) = ramp(&mut g, "Aang's Journey", Action::CastKicked);
    assert_eq!(h, 2);
    assert_eq!(g.obj(shrine).zone, Zone::Hand);
}

// ---- Spree and sacrifice costs (lane PA, phase 2) ----

/// Passes priority, or gives the first answer to anything else.
fn step(g: &mut Game) {
    let a = if matches!(g.pending, Pending::Priority(_)) {
        Action::PassPriority
    } else {
        first(g)
    };
    act(g, a);
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

#[test]
fn lively_dirge_offers_each_combination_of_modes_with_their_added_costs() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Lively Dirge");
    let l = g.legal_actions();
    for m in 0..3 {
        assert!(l.contains(&Action::CastModal(c, m)), "mode {m}");
    }
    assert!(!l.contains(&Action::CastModal(c, 3)) && !l.contains(&Action::Cast(c)));
    // Both + modes: {1}{B} plus {1} plus {2}.
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::CastModal(c, 2));
    settle_to_stack(&mut g);
    assert_eq!(before - untapped_lands(&g, 0), 5);
}

/// Answers targets and payment until the spell is on the stack.
fn settle_to_stack(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let a = first(g);
        act(g, a);
    }
}

#[test]
fn lively_dirge_returns_up_to_two_creature_cards_with_total_mana_value_4_together() {
    let mut g = game2();
    let elves = graveyard(&mut g, 0, "Wood Elves"); // 3
    let lions = graveyard(&mut g, 0, "Savannah Lions"); // 1
    let memnite = graveyard(&mut g, 0, "Memnite"); // 0
    let bears = graveyard(&mut g, 0, "Grizzly Bears"); // 2
    let angel = graveyard(&mut g, 0, "Serra Angel"); // 5
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let theirs = graveyard(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Lively Dirge");
    act(&mut g, Action::CastModal(c, 1));
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::ReanimateTotalManaValue { .. })) {
        guard += 1;
        assert!(guard < 50, "no choice: {:?}", g.pending);
        step(&mut g);
    }
    assert_eq!(g.pending, Pending::Decide(0));
    let o = offered(&g);
    assert!(o.contains(&elves) && o.contains(&lions) && o.contains(&memnite) && o.contains(&bears));
    assert!(
        !o.contains(&angel) && !o.contains(&ring) && !o.contains(&theirs),
        "{o:?}"
    );
    act(&mut g, Action::Pick(elves));
    // Nothing has entered yet; 1 mana value is left.
    assert_eq!(g.obj(elves).zone, Zone::Graveyard);
    let o = offered(&g);
    assert!(o.contains(&lions) && o.contains(&memnite) && !o.contains(&bears) && !o.contains(&elves));
    act(&mut g, Action::Pick(lions));
    // Two chosen: no third card (Memnite still fits the total), and both enter together.
    assert!(!matches!(
        g.decision,
        Some(Decision::ReanimateTotalManaValue { .. })
    ));
    for x in [elves, lions] {
        assert_eq!(g.obj(x).zone, Zone::Battlefield);
        assert_eq!(g.obj(x).controller, 0);
    }
    assert_eq!(g.obj(memnite).zone, Zone::Graveyard);
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn lively_dirge_may_return_fewer_and_searches_first_with_both_modes() {
    let mut g = game2();
    let bears = top(&mut g, 0, "Grizzly Bears");
    let lions = graveyard(&mut g, 0, "Savannah Lions");
    let c = hand(&mut g, 0, "Lively Dirge");
    act(&mut g, Action::CastModal(c, 2));
    let found = {
        let mut guard = 0;
        while !matches!(g.decision, Some(Decision::Search { .. })) {
            guard += 1;
            assert!(guard < 50, "no search: {:?}", g.pending);
            step(&mut g);
        }
        offered(&g)
    };
    assert!(found.contains(&bears));
    act(&mut g, Action::Pick(bears));
    // The card searched into the graveyard can come back.
    assert!(
        matches!(g.decision, Some(Decision::ReanimateTotalManaValue { left: 4 })),
        "{:?}",
        g.decision
    );
    assert!(offered(&g).contains(&bears));
    act(&mut g, Action::Pick(bears));
    assert!(g.legal_actions().contains(&Action::No), "up to two");
    act(&mut g, Action::No);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(lions).zone, Zone::Graveyard);
    // Ancient Brass Dragon's choice is untouched afterwards: any graveyard again.
    assert!(g.lppa.dirge.is_none());
}

#[test]
fn lively_dirge_reads_only_your_graveyard_at_four_seats() {
    let mut g = game4();
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|p| graveyard(&mut g, p, "Savannah Lions")).collect();
    let c = hand(&mut g, 0, "Lively Dirge");
    act(&mut g, Action::CastModal(c, 1));
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::ReanimateTotalManaValue { .. })) {
        guard += 1;
        assert!(guard < 50, "no choice: {:?}", g.pending);
        step(&mut g);
    }
    assert_eq!(offered(&g), vec![mine]);
    act(&mut g, Action::Pick(mine));
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    for t in theirs {
        assert_eq!(g.obj(t).zone, Zone::Graveyard);
    }
}

#[test]
fn reshape_needs_an_artifact_and_the_player_picks_it_after_x() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Reshape");
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::CastX(x, _) if *x == c)),
        "no artifact: no cast"
    );
    let stone = put(&mut g, 0, "Mind Stone");
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Coat of Arms");
    let cheap = top(&mut g, 0, "Steel Overseer"); // 2
    let big = top(&mut g, 0, "Gilded Lotus"); // 5
    assert!(g.legal_actions().contains(&Action::CastX(c, 2)));
    act(&mut g, Action::CastX(c, 2));
    assert!(
        matches!(g.decision, Some(Decision::PayWithObjects { .. })),
        "{:?}",
        g.decision
    );
    let o = offered(&g);
    assert!(
        o.contains(&stone) && o.contains(&ring) && !o.contains(&theirs),
        "{o:?}"
    );
    assert!(g.legal_actions().contains(&Action::No));
    act(&mut g, Action::Pick(stone));
    assert_eq!(g.obj(stone).zone, Zone::Graveyard, "sacrificed as it's cast");
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::Search { .. })) {
        guard += 1;
        assert!(guard < 50, "no search: {:?}", g.pending);
        step(&mut g);
    }
    let found = offered(&g);
    assert!(found.contains(&cheap) && !found.contains(&big), "X 2");
    run_picking(&mut g, &[cheap]);
    assert_eq!(g.obj(cheap).zone, Zone::Battlefield);
}

#[test]
fn reshape_declined_at_the_sacrifice_isnt_cast() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Reshape");
    let stone = put(&mut g, 0, "Mind Stone");
    act(&mut g, Action::CastX(c, 1));
    act(&mut g, Action::No);
    assert_eq!(g.obj(c).zone, Zone::Hand);
    assert_eq!(g.obj(stone).zone, Zone::Battlefield);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(g.items.is_empty());
}

#[test]
fn primal_growth_kicked_by_sacrificing_a_creature_finds_two_basics() {
    for kicked in [false, true] {
        let mut g = game2();
        let elves = put(&mut g, 0, "Llanowar Elves");
        let forests: Vec<ObjId> = (0..3).map(|_| top(&mut g, 0, "Forest")).collect();
        let c = hand(&mut g, 0, "Primal Growth");
        let l = g.legal_actions();
        assert!(l.contains(&Action::Cast(c)) && l.contains(&Action::CastWith(c, elves)));
        let found = cast_to_search(
            &mut g,
            if kicked {
                Action::CastWith(c, elves)
            } else {
                Action::Cast(c)
            },
        );
        assert_eq!(
            g.obj(elves).zone,
            if kicked {
                Zone::Graveyard
            } else {
                Zone::Battlefield
            }
        );
        assert!(forests.iter().all(|f| found.contains(f)));
        run_picking(&mut g, &forests);
        let entered = forests
            .iter()
            .filter(|&&f| g.obj(f).zone == Zone::Battlefield)
            .count();
        assert_eq!(entered, if kicked { 2 } else { 1 }, "kicked {kicked}");
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
}
