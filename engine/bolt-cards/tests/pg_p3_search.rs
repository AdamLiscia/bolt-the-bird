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
