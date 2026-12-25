//! Cards push 5, lane L. Scripts in src/scripts/w5_l.rs. Helpers copied from handoff/push4/test_helpers.rs.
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
use bolt_core::{Color, ManaSource};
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

/// Answers `Pick(x)` for the first `x` offered of `want`, else `fallback`.
fn pick_obj(want: Vec<ObjId>, fallback: fn(&Game) -> Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&x| Action::Pick(x))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| fallback(g))
    }
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

#[test]
fn every_lane_w5_l_card_is_supported() {
    for name in bolt_cards::scripts::W5_L_SCRIPTED {
        supported(name);
    }
    // Keywords only, no script needed.
    supported("Gifted Aetherborn");
    // Parked:
}

#[test]
fn temporal_mastery_takes_an_extra_turn_and_exiles_itself() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Temporal Mastery");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).zone, Zone::Exile);
    assert_eq!(g.extra_turns, vec![0]);
    assert!(g.defs[cid("Temporal Mastery")].lp_ns.miracle.is_some());
}

#[test]
fn rust_goliath_casts_as_a_three_five_prototype_or_a_ten_ten() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Rust Goliath");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!((g.power(c), g.toughness(c)), (3, 5));
    assert!(g.keywords(c).has(Keywords::REACH) && g.keywords(c).has(Keywords::TRAMPLE));
    let mut g = game_with(2, 2);
    let c = hand(&mut g, 0, "Rust Goliath");
    cast_with(&mut g, c, first);
    assert_eq!((g.power(c), g.toughness(c)), (10, 10));
}

#[test]
fn stunt_double_enters_as_a_copy() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Stunt Double");
    cast_with(&mut g, c, pick_obj(vec![bear], first));
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(g.def_of(c).name, "Grizzly Bears");
    assert_eq!((g.power(c), g.toughness(c)), (2, 2));
}

#[test]
fn doomskar_destroys_all_creatures_and_has_foretell() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Doomskar");
    cast_with(&mut g, c, first);
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Graveyard, Zone::Graveyard));
    let def = &g.defs[cid("Doomskar")];
    assert_eq!(def.mana_ext.foretell.map(|c| c.mana_value()), Some(3));
    assert!(def.activated.iter().any(|a| a.foretell));
}

#[test]
fn feaster_of_fools_devours_two() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Feaster of Fools");
    cast_with(&mut g, c, pick_obj(vec![a], no_or_first));
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).counters, 2, "devour 2, one sacrificed");
    assert_eq!((g.power(c), g.toughness(c)), (5, 5));
    assert!(g.defs[cid("Feaster of Fools")].mana_ext.convoke);
}

#[test]
fn corridor_monitor_untaps_your_artifact_or_creature() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].tapped = true;
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Corridor Monitor");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert!(!object_targets(&g).contains(&theirs), "you control");
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(!g.obj(bear).tapped);
}

#[test]
fn tyrant_of_kher_ridges_deals_four_and_firebreathes() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Tyrant of Kher Ridges");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((g.power(c), g.toughness(c)), (5, 5));
}

#[test]
fn unauthorized_exit_bounces_and_surveils() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Unauthorized Exit");
    let l = lib(&g, 0);
    cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Hand);
    assert!(lib(&g, 0) <= l);
}

#[test]
fn alloy_myr_taps_for_any_color() {
    let def = &game2().defs[cid("Alloy Myr")];
    assert_eq!(def.mana, Some(ManaSource::of(&Color::ALL)));
}

#[test]
fn quicksilver_amulet_puts_a_creature_from_hand() {
    let mut g = game2();
    let a = put(&mut g, 0, "Quicksilver Amulet");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, pick_obj(vec![bear], yes_or_first));
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    assert!(g.obj(a).tapped);
}

#[test]
fn murderous_cut_destroys_a_creature() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Murderous Cut");
    cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert!(g.defs[cid("Murderous Cut")].mana_ext.delve);
}

#[test]
fn capsize_bounces_and_buys_itself_back() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Capsize");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Hand, "bought back");
}

#[test]
fn warlords_fury_gives_first_strike_and_draws() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Warlord's Fury");
    let h = g.players[0].hand.len();
    cast_with(&mut g, c, first);
    assert!(g.keywords(bear).has(Keywords::FIRST_STRIKE));
    assert!(!g.keywords(theirs).has(Keywords::FIRST_STRIKE));
    assert_eq!(g.players[0].hand.len(), h);
}

#[test]
fn revitalize_gains_three_and_draws() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Revitalize");
    let h = g.players[0].hand.len();
    cast_with(&mut g, c, first);
    assert_eq!(life(&g)[0], 43);
    assert_eq!(g.players[0].hand.len(), h);
}

#[test]
fn magus_of_the_moon_makes_nonbasic_lands_mountains() {
    let mut g = game2();
    let urborg = put(&mut g, 1, "Urborg, Tomb of Yawgmoth");
    put(&mut g, 0, "Magus of the Moon");
    assert!(g.has_subtype(urborg, "Mountain"));
}

#[test]
fn censor_counters_unless_paid() {
    let mut g = game2();
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Censor");
    act(&mut g, Action::Cast(bear));
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Target(Target::Object(x)) if *x == bear))
            .unwrap_or_else(|| no_or_first(g))
    });
    assert_eq!(g.obj(bear).zone, Zone::Graveyard, "not paid");
    let def = &g.defs[cid("Censor")];
    assert!(def.activated.iter().any(|a| a.from_hand_discard));
}

#[test]
fn thanos_grows_when_another_creature_dies() {
    let mut g = game2();
    let t = put(&mut g, 0, "Thanos, Death's Consort");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(t).counters, 1);
    assert_eq!(g.power(t), 4);
}

#[test]
fn stone_of_erech_exiles_dying_opposing_creatures_and_a_graveyard() {
    let mut g = game2();
    let stone = put(&mut g, 0, "Stone of Erech");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    let card = graveyard(&mut g, 1, "Plains");
    let h = g.players[0].hand.len();
    act(&mut g, Action::Activate(stone, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(card).zone, Zone::Exile);
    assert_eq!(g.obj(stone).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), h + 1);
}

#[test]
fn red_dragon_breathes_four_at_each_opponent() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Red Dragon");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![40, 36, 36, 36]);
}

#[test]
fn armada_wurm_brings_a_five_five_trampler() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Armada Wurm");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Wurm");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (5, 5));
    assert!(g.keywords(t[0]).has(Keywords::TRAMPLE));
}

#[test]
fn priest_of_gix_adds_three_black() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Priest of Gix");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].pool.len(), 3);
}

#[test]
fn anticipate_takes_one_of_three() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Anticipate");
    let (h, l) = (g.players[0].hand.len(), lib(&g, 0));
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), h, "-1 cast, +1 taken");
    assert_eq!(lib(&g, 0), l - 1);
}

#[test]
fn knight_of_the_stampede_discounts_dinosaurs_by_two() {
    let mut g = game_with(2, 0);
    for land in ["Mountain", "Forest", "Plains"] {
        put(&mut g, 0, land);
    }
    let dino = hand(&mut g, 0, "Regisaur Alpha");
    assert!(!g.legal_actions().contains(&Action::Cast(dino)));
    put(&mut g, 0, "Knight of the Stampede");
    assert!(
        g.legal_actions().contains(&Action::Cast(dino)),
        "{{3}}{{R}}{{G}} for three"
    );
}

#[test]
fn gruul_war_chant_pumps_attackers_and_gives_menace() {
    let mut g = game2();
    put(&mut g, 0, "Gruul War Chant");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Savannah Lions");
    assert_eq!(g.power(bear), 2);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    assert_eq!(g.power(bear), 3);
    assert!(g.keywords(bear).has(Keywords::MENACE));
    assert_eq!(g.power(home), 2);
    assert!(!g.keywords(home).has(Keywords::MENACE));
}

#[test]
fn bellowing_tanglewurm_gives_green_creatures_intimidate() {
    let mut g = game2();
    put(&mut g, 0, "Bellowing Tanglewurm");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(bear).has(Keywords::INTIMIDATE));
    assert!(!g.keywords(lions).has(Keywords::INTIMIDATE));
    assert!(!g.keywords(theirs).has(Keywords::INTIMIDATE));
}

#[test]
fn electrostatic_infantry_grows_on_instants_and_sorceries() {
    let mut g = game2();
    let e = put(&mut g, 0, "Electrostatic Infantry");
    let c = hand(&mut g, 0, "Revitalize");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(e).counters, 1);
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, first);
    assert_eq!(g.obj(e).counters, 1, "not a creature spell");
}

#[test]
fn iron_lad_discounts_noncreature_spells() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Plains");
    let c = hand(&mut g, 0, "Revitalize");
    assert!(!g.legal_actions().contains(&Action::Cast(c)));
    put(&mut g, 0, "Iron Lad, Young Avenger");
    assert!(g.legal_actions().contains(&Action::Cast(c)));
}

#[test]
fn westfold_rider_sacrifices_to_destroy_an_artifact() {
    let mut g = game2();
    let r = put(&mut g, 0, "Westfold Rider");
    let a = put(&mut g, 1, "Quicksilver Amulet");
    act(&mut g, Action::Activate(r, 0));
    run(&mut g, pick(vec![Target::Object(a)]));
    assert_eq!((g.obj(r).zone, g.obj(a).zone), (Zone::Graveyard, Zone::Graveyard));
}

#[test]
fn fulminator_mage_destroys_a_nonbasic_land() {
    let mut g = game2();
    let m = put(&mut g, 0, "Fulminator Mage");
    let urborg = put(&mut g, 1, "Urborg, Tomb of Yawgmoth");
    act(&mut g, Action::Activate(m, 0));
    assert!(
        object_targets(&g).iter().all(|&x| x == urborg),
        "basics aren't targets"
    );
    run(&mut g, pick(vec![Target::Object(urborg)]));
    assert_eq!(
        (g.obj(m).zone, g.obj(urborg).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn pest_summoning_makes_two_pests_that_gain_life_on_death() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Pest Summoning");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Pest");
    assert_eq!(t.len(), 2);
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(t[0])]));
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn cavalier_of_gales_draws_three_puts_two_back_and_shuffles_in_on_death() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cavalier of Gales");
    let (h, l) = (g.players[0].hand.len(), lib(&g, 0));
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), h - 1 + 1);
    assert_eq!(lib(&g, 0), l - 1);
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(c)]));
    assert_eq!(g.obj(c).zone, Zone::Library);
    assert_eq!(lib(&g, 0), l);
}

#[test]
fn tajic_protects_other_creatures_from_noncombat_damage_and_gains_first_strike() {
    let mut g = game2();
    let tajic = put(&mut g, 0, "Tajic, Legion's Edge");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Tyrant of Kher Ridges");
    cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Battlefield, "prevented");
    act(&mut g, Action::Activate(tajic, 0));
    settle(&mut g);
    assert!(g.keywords(tajic).has(Keywords::FIRST_STRIKE));
}

#[test]
fn hidden_stockpile_scries_for_a_creature_and_makes_a_servo_on_revolt() {
    let mut g = game2();
    let s = put(&mut g, 0, "Hidden Stockpile");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(s, 0, bear));
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert!(tokens(&g, 0, "Servo").is_empty());
    turn_of(&mut g, 4, 1);
    assert_eq!(tokens(&g, 0, "Servo").len(), 1);
}

#[test]
fn restless_cottage_attacks_as_a_horror_for_a_food_and_an_exile() {
    let mut g = game2();
    let c = put(&mut g, 0, "Restless Cottage");
    let card = graveyard(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((g.power(c), g.toughness(c)), (4, 4));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(c));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![Target::Object(card)]));
    assert_eq!(g.obj(card).zone, Zone::Exile);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn wyrms_crossing_patrol_copies_attack_the_other_opponents() {
    let mut g = multi(4);
    let p = put(&mut g, 0, "Wyrm's Crossing Patrol");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(p, 2));
    act(&mut g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step == Step::DeclareAttackers
        && (!g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::Decide(_)))
    {
        guard += 1;
        assert!(guard < 200);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    let combat = g.combat.as_ref().expect("in combat");
    let on = |q: usize| combat.attacked.iter().filter(|e| e.1 == q && e.0 != p).count();
    assert_eq!((on(1), on(2), on(3)), (1, 0, 1), "{:?}", combat.attacked);
    assert_eq!(g.defending_player(p), 2);
}

#[test]
fn quasiduplicate_copies_your_creature() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Quasiduplicate");
    cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
    assert!(!g.defs[cid("Quasiduplicate")].zones.w3c_e.ways.is_empty());
}

#[test]
fn flicker_blinks_a_nontoken_permanent() {
    let mut g = game2();
    let a = put(&mut g, 1, "Quicksilver Amulet");
    g.objects[a.0 as usize].tapped = true;
    let zcc = g.obj(a).zcc;
    let c = hand(&mut g, 0, "Flicker");
    cast_with(&mut g, c, pick(vec![Target::Object(a)]));
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert!(g.obj(a).zcc > zcc);
    assert!(!g.obj(a).tapped, "a new object");
}

#[test]
fn brilliant_restoration_returns_artifacts_and_enchantments() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Quicksilver Amulet");
    let e = graveyard(&mut g, 0, "Gruul War Chant");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Quicksilver Amulet");
    let c = hand(&mut g, 0, "Brilliant Restoration");
    cast_with(&mut g, c, first);
    assert_eq!(
        (g.obj(a).zone, g.obj(e).zone),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert_eq!(
        (g.obj(bear).zone, g.obj(theirs).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn star_of_extinction_destroys_a_land_and_burns_everything() {
    let mut g = game2();
    let urborg = put(&mut g, 1, "Urborg, Tomb of Yawgmoth");
    let big = put(&mut g, 0, "Armada Wurm");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Star of Extinction");
    cast_with(&mut g, c, pick(vec![Target::Object(urborg)]));
    assert_eq!(g.obj(urborg).zone, Zone::Graveyard);
    assert_eq!(
        (g.obj(big).zone, g.obj(bear).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn faerie_harbinger_tops_a_faerie() {
    let mut g = game2();
    let f = g.add_card(0, cid("Faerie Harbinger"), Zone::Library);
    g.add_card(0, cid("Plains"), Zone::Library);
    let c = hand(&mut g, 0, "Faerie Harbinger");
    cast_with(&mut g, c, pick_obj(vec![f], yes_or_first));
    assert_eq!(*g.players[0].library.last().unwrap(), f);
}

#[test]
fn spear_of_heliod_pumps_and_destroys_a_creature_that_hit_you() {
    let mut g = game2();
    let spear = put(&mut g, 0, "Spear of Heliod");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(bear), g.toughness(bear)), (3, 3));
    assert_eq!(g.power(other), 2);
    let t = hand(&mut g, 1, "Tyrant of Kher Ridges");
    g.move_card(t, Zone::Battlefield);
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!(life(&g)[0], 36);
    act(&mut g, Action::Activate(spear, 0));
    assert!(!object_targets(&g).contains(&other), "didn't deal damage to you");
    run(&mut g, pick(vec![Target::Object(t)]));
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
}

#[test]
fn arctic_treeline_enters_tapped_for_green_or_white() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Arctic Treeline");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert_eq!(
        g.def_of(l).mana,
        Some(ManaSource::of(&[Color::Green, Color::White]))
    );
    assert!(g.def_of(l).types.snow);
}

#[test]
fn whisper_of_the_dross_shrinks_and_proliferates() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    g.objects[mine.0 as usize].counters = 1;
    let lions = put(&mut g, 1, "Savannah Lions");
    let c = hand(&mut g, 0, "Whisper of the Dross");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        [Action::Target(Target::Object(lions)), Action::Pick(mine)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    });
    assert_eq!(g.obj(lions).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).counters, 2);
}

#[test]
fn time_stretch_gives_target_player_two_extra_turns() {
    let mut g = game_with(4, 3);
    let c = hand(&mut g, 0, "Time Stretch");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(g.extra_turns, vec![2, 2]);
}

#[test]
fn sauron_steals_a_creature_and_drains_each_opponent() {
    let mut g = game_n(4);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sauron, the Lidless Eye");
    cast_with(&mut g, c, pick(vec![Target::Object(theirs)]));
    assert!(g.permanents(0).any(|x| x == theirs));
    assert!(g.keywords(theirs).has(Keywords::HASTE));
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
    assert_eq!(g.power(c), 6);
    assert_eq!(g.power(theirs), 4);
}

#[test]
fn mesmerizing_dose_taps_and_locks_down() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Mesmerizing Dose");
    cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
    assert!(g.obj(bear).tapped);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(bear).tapped, "doesn't untap");
}

#[test]
fn blighted_steppe_gains_two_per_creature() {
    let mut g = game2();
    let s = put(&mut g, 0, "Blighted Steppe");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Savannah Lions");
    put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 44);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
}

#[test]
fn hunted_witness_leaves_a_lifelink_soldier() {
    let mut g = game2();
    let w = put(&mut g, 0, "Hunted Witness");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(w)]));
    let t = tokens(&g, 0, "Soldier");
    assert_eq!(t.len(), 1);
    assert!(g.keywords(t[0]).has(Keywords::LIFELINK));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks) and plays on to its second main phase,
/// answering anything else with `f`.
fn attack_seat(g: &mut Game, attacker: ObjId, q: usize, mut f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, Action::AttackPlayer(attacker, q));
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

#[test]
fn fanatic_of_mogis_deals_devotion_to_each_opponent() {
    let mut g = game_n(4);
    put(&mut g, 0, "Tyrant of Kher Ridges"); // {R}{R}
    let c = hand(&mut g, 0, "Fanatic of Mogis");
    cast_with(&mut g, c, first);
    assert_eq!(
        life(&g),
        vec![40, 37, 37, 37],
        "two from the Tyrant, one from itself"
    );
}

#[test]
fn black_widow_mills_and_drains_each_opponent_on_combat_damage() {
    let mut g = multi(4);
    let w = put(&mut g, 0, "Black Widow, Daring Operative");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Savannah Lions");
    graveyard(&mut g, 0, "Plains");
    attack_seat(&mut g, w, 2, first);
    assert_eq!(
        life(&g),
        vec![40, 38, 35, 38],
        "3 combat damage to seat 2, 2 lost by each opponent"
    );
    let c = hand(&mut g, 0, "Black Widow, Daring Operative");
    let l = lib(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(lib(&g, 0), l - 3);
}

#[test]
fn empty_the_pits_makes_x_tapped_zombies() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Empty the Pits");
    act(&mut g, Action::CastX(c, 2));
    settle(&mut g);
    let t = tokens(&g, 0, "Zombie");
    assert_eq!(t.len(), 2);
    assert!(t.iter().all(|&x| g.obj(x).tapped));
    assert!(g.defs[cid("Empty the Pits")].mana_ext.delve);
}

#[test]
fn imskir_draws_half_its_artifacts_and_flings_one() {
    let mut g = game2();
    for _ in 0..5 {
        put(&mut g, 0, "Quicksilver Amulet");
    }
    let c = hand(&mut g, 0, "Imskir Iron-Eater");
    let h = g.players[0].hand.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), h - 1 + 2, "half of five, rounded down");
    assert_eq!(life(&g)[0], 38);
    let amulet = named(&g, 0, "Quicksilver Amulet")[0];
    act(&mut g, Action::ActivateWith(c, 0, amulet));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 36);
}

#[test]
fn flow_of_ideas_draws_per_island() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Flow of Ideas");
    let h = g.players[0].hand.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), h - 1 + 5, "five Islands");
}

#[test]
fn hobbits_sting_counts_creatures_and_foods() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    let big = put(&mut g, 1, "Armada Wurm");
    let c = hand(&mut g, 0, "Hobbit's Sting");
    cast_with(&mut g, c, pick(vec![Target::Object(big)]));
    assert_eq!(g.obj(big).zone, Zone::Battlefield, "one damage");
    for _ in 0..2 {
        put(&mut g, 0, "Grizzly Bears");
    }
    put(&mut g, 0, "Heaped Harvest"); // a Food
    let c = hand(&mut g, 0, "Hobbit's Sting");
    cast_with(&mut g, c, pick(vec![Target::Object(big)]));
    assert_eq!(g.obj(big).zone, Zone::Graveyard, "four more: five in all");
}

#[test]
fn qala_pumps_other_attackers_by_its_counters() {
    let mut g = multi(4);
    let q = put(&mut g, 0, "Qala, Ajani's Pridemate");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(q, 0));
    settle(&mut g);
    assert_eq!(g.obj(q).counters, 1, "gained life");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(q, 2));
    act(&mut g, Action::AttackPlayer(bear, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.items.is_empty() && g.triggered.is_empty() && g.step != Step::DeclareAttackers
    });
    assert_eq!(g.power(bear), 3);
    assert_eq!(g.power(q), 4, "not itself");
}

#[test]
fn oran_rief_ooze_feeds_countered_attackers() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let c = hand(&mut g, 0, "Oran-Rief Ooze");
    cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).counters, 1);
    g.objects[c.0 as usize].since_turn = 0;
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for a in [c, bear, lions] {
        act(&mut g, Action::Attack(a));
    }
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.items.is_empty() && g.triggered.is_empty() && g.step != Step::DeclareAttackers
    });
    assert_eq!(
        (g.obj(bear).counters, g.obj(lions).counters, g.obj(c).counters),
        (2, 0, 0)
    );
}

#[test]
fn duelist_of_the_mind_counts_cards_drawn_this_turn() {
    let mut g = game2();
    let d = put(&mut g, 0, "Duelist of the Mind");
    assert_eq!(g.power(d), 1, "the draw step's card");
    let c = hand(&mut g, 0, "Revitalize");
    cast_with(&mut g, c, first);
    assert_eq!(g.power(d), 2);
}

#[test]
fn peer_past_the_veil_draws_per_card_type_in_your_graveyard() {
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Quicksilver Amulet");
    hand(&mut g, 0, "Plains");
    let c = hand(&mut g, 0, "Peer Past the Veil");
    cast_with(&mut g, c, first);
    // Creature, artifact and land (the discarded hand); it's still on the stack as it counts.
    assert_eq!(g.players[0].hand.len(), 3);
}

#[test]
fn spellshock_burns_whoever_casts_a_spell() {
    let mut g = game_n(4);
    put(&mut g, 0, "Spellshock");
    let c = hand(&mut g, 0, "Revitalize");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g)[0], 41, "+3, -2");
    // Seat 2 (not next to seat 0) casts an instant on seat 0's turn.
    let theirs = hand(&mut g, 2, "Revitalize");
    let mut guard = 0;
    while g.pending != Pending::Priority(2) {
        guard += 1;
        assert!(guard < 20, "{:?}", g.pending);
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(theirs));
    settle(&mut g);
    assert_eq!(life(&g), vec![41, 40, 41, 40]);
}

#[test]
fn one_with_nature_fetches_a_basic_on_combat_damage() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.add_card(0, cid("Forest"), Zone::Library);
    let o = hand(&mut g, 0, "One with Nature");
    cast_with(&mut g, o, pick(vec![Target::Object(bear)]));
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    attack_seat(&mut g, bear, 2, yes_or_first);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands + 1);
}

#[test]
fn scarecrone_sacrifices_scarecrows_and_returns_artifact_creatures() {
    let mut g = game2();
    let s = put(&mut g, 0, "Scarecrone");
    let other = put(&mut g, 0, "Scarecrone");
    let h = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(s, 0, other));
    settle(&mut g);
    assert_eq!(g.obj(other).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), h + 1);
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 1));
    assert!(!object_targets(&g).contains(&bear), "not an artifact");
    run(&mut g, pick(vec![Target::Object(other)]));
    assert_eq!(g.obj(other).zone, Zone::Battlefield);
}

#[test]
fn michelangelo_enters_with_a_counter_per_land_and_returns_to_hand() {
    let mut g = game_with(2, 2);
    let m = hand(&mut g, 0, "Michelangelo, On the Scene");
    cast_with(&mut g, m, first);
    assert_eq!(g.obj(m).counters, 10, "ten lands");
    assert_eq!(g.power(m), 12);
    let k = hand(&mut g, 0, "Murder");
    cast_with(&mut g, k, pick(vec![Target::Object(m)]));
    assert_eq!(g.obj(m).zone, Zone::Hand);
}

/// `advance`, answering decisions with `f`.
fn advance_with(g: &mut Game, mut f: impl FnMut(&Game) -> Action, done: impl Fn(&Game) -> bool) {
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

#[test]
fn songbird_discards_for_flying() {
    let mut g = game2();
    let s = put(&mut g, 0, "Songbird, Sonic Screamer");
    let card = hand(&mut g, 0, "Plains");
    act(&mut g, Action::ActivateWith(s, 0, card));
    settle(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert!(g.keywords(s).has(Keywords::FLYING));
}

#[test]
fn attended_healer_makes_a_cat_on_the_first_life_gain_and_lends_clerics_lifelink() {
    let mut g = game2();
    let h = put(&mut g, 0, "Attended Healer");
    let cleric = put(&mut g, 0, "Priest of Gix");
    let bear = put(&mut g, 0, "Grizzly Bears");
    for _ in 0..2 {
        let c = hand(&mut g, 0, "Revitalize");
        cast_with(&mut g, c, first);
    }
    assert_eq!(tokens(&g, 0, "Cat").len(), 1, "first time only");
    act(&mut g, Action::Activate(h, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&cleric) && !offered.contains(&bear) && !offered.contains(&h));
    run(&mut g, pick(vec![Target::Object(cleric)]));
    assert!(g.keywords(cleric).has(Keywords::LIFELINK));
}

#[test]
fn future_sight_plays_from_the_top() {
    let mut g = game2();
    put(&mut g, 0, "Future Sight");
    let top = g.add_card(0, cid("Revitalize"), Zone::Library);
    assert_eq!(*g.players[0].library.last().unwrap(), top);
    assert!(g.legal_actions().contains(&Action::Cast(top)));
}

#[test]
fn you_find_the_villains_lair_counters_or_loots() {
    let mut g = game2();
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "You Find the Villains' Lair");
    act(&mut g, Action::Cast(bear));
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    let c = hand(&mut g, 0, "You Find the Villains' Lair");
    let (h, l) = (g.players[0].hand.len(), lib(&g, 0));
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!((g.players[0].hand.len(), lib(&g, 0)), (h - 1, l - 2));
}

#[test]
fn cruel_witness_surveils_on_noncreature_spells() {
    let mut g = game2();
    put(&mut g, 0, "Cruel Witness");
    let top = g.add_card(0, cid("Plains"), Zone::Library);
    let c = hand(&mut g, 0, "Warlord's Fury");
    // The surveil resolves first (top: Plains, to the graveyard), then the draw.
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(top)) {
            Action::Pick(top)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(top).zone, Zone::Graveyard);
}

#[test]
fn the_vision_and_scarlet_witch_adds_red_and_grows_on_each_spell() {
    let mut g = game2();
    let v = put(&mut g, 0, "The Vision and Scarlet Witch");
    let c = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| g.triggered.is_empty() && g.items.len() == 1);
    assert_eq!(
        g.players[0].pool.len(),
        1,
        "{{R}} while the Bears are on the stack"
    );
    settle(&mut g);
    assert_eq!(g.obj(v).counters, 1);
}

#[test]
fn molten_primordial_borrows_a_creature_from_each_opponent() {
    let mut g = game_n(4);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 2, "Savannah Lions");
    let c3 = put(&mut g, 3, "Grizzly Bears");
    let m = hand(&mut g, 0, "Molten Primordial");
    cast_with(&mut g, m, |g: &Game| {
        let l = g.legal_actions();
        [a, b, c3]
            .iter()
            .map(|&x| Action::Target(Target::Object(x)))
            .find(|x| l.contains(x))
            .unwrap_or_else(|| first(g))
    });
    for x in [a, b, c3] {
        assert!(g.permanents(0).any(|y| y == x), "{x:?}");
        assert!(g.keywords(x).has(Keywords::HASTE));
    }
}

#[test]
fn smellerbee_hastes_others_and_may_trade_the_hand_for_attackers() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Smellerbee, Rebel Fighter");
    let fresh = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
    assert!(g.keywords(fresh).has(Keywords::HASTE));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(s, 2));
    act(&mut g, Action::AttackPlayer(fresh, 3));
    act(&mut g, Action::FinishAttacks);
    advance_with(&mut g, yes_or_first, |g| {
        g.items.is_empty() && g.triggered.is_empty() && g.step != Step::DeclareAttackers
    });
    assert_eq!(g.players[0].hand.len(), 2, "two attackers");
}

#[test]
fn scampering_surveyor_fetches_a_basic_tapped() {
    let mut g = game2();
    let f = g.add_card(0, cid("Forest"), Zone::Library);
    let c = hand(&mut g, 0, "Scampering Surveyor");
    cast_with(&mut g, c, pick_obj(vec![f], first));
    assert_eq!(g.obj(f).zone, Zone::Battlefield);
    assert!(g.obj(f).tapped);
}

#[test]
fn kasmina_s_transmutation_makes_a_vanilla_one_one() {
    let mut g = game2();
    let big = put(&mut g, 1, "Tyrant of Kher Ridges");
    let c = hand(&mut g, 0, "Kasmina's Transmutation");
    cast_with(&mut g, c, pick(vec![Target::Object(big)]));
    assert_eq!((g.power(big), g.toughness(big)), (1, 1));
    assert!(!g.keywords(big).has(Keywords::FLYING));
}

#[test]
fn voyager_staff_flickers_until_the_end_step() {
    let mut g = game2();
    let s = put(&mut g, 0, "Voyager Staff");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    turn_of(&mut g, 4, 1);
    assert!(g.permanents(1).any(|x| g.def_of(x).name == "Grizzly Bears"));
}

#[test]
fn brotherhoods_end_sweeps_three_or_small_artifacts() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let tyrant = put(&mut g, 0, "Tyrant of Kher Ridges");
    let c = hand(&mut g, 0, "Brotherhood's End");
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert_eq!(
        (g.obj(bear).zone, g.obj(tyrant).zone),
        (Zone::Graveyard, Zone::Battlefield)
    );
    let small = put(&mut g, 1, "Voyager Staff");
    let big = put(&mut g, 1, "Quicksilver Amulet");
    let c = hand(&mut g, 0, "Brotherhood's End");
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(
        (g.obj(small).zone, g.obj(big).zone),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

#[test]
fn shu_yun_pays_for_double_strike() {
    let mut g = game2();
    let s = put(&mut g, 0, "Shu Yun, the Silent Tempest");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Revitalize");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        let t = Action::Target(Target::Object(bear));
        if l.contains(&t) {
            t
        } else {
            yes_or_first(g)
        }
    });
    assert!(g.keywords(bear).has(Keywords::DOUBLE_STRIKE));
    assert_eq!(g.power(s), 4, "prowess");
}

#[test]
fn unmask_takes_a_nonland_card_from_any_player() {
    let mut g = game_n(4);
    let card = hand(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Unmask");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        [Action::Target(Target::Player(2)), Action::Pick(card)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert_eq!(g.defs[cid("Unmask")].mana_ext.pitch_with_life, Some((2, 0)));
}

#[test]
fn hard_evidence_makes_a_crab_and_a_clue() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Hard Evidence");
    cast_with(&mut g, c, first);
    let crab = tokens(&g, 0, "Crab");
    assert_eq!(crab.len(), 1);
    assert_eq!((g.power(crab[0]), g.toughness(crab[0])), (0, 3));
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn hoard_hauler_makes_treasures_for_the_damaged_players_artifacts() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Hoard Hauler");
    let crew = put(&mut g, 0, "Tyrant of Kher Ridges");
    for _ in 0..2 {
        put(&mut g, 2, "Voyager Staff");
    }
    put(&mut g, 1, "Voyager Staff");
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if *x == h))
        .expect("crew 3 with the Tyrant");
    act(&mut g, a);
    settle(&mut g);
    assert!(g.obj(crew).tapped);
    assert!(g.types_of(h).creature);
    attack_seat(&mut g, h, 2, first);
    assert_eq!(life(&g)[2], 35);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2, "seat 2's two artifacts");
}

#[test]
fn mishras_self_replicator_copies_itself_on_historic_spells() {
    let mut g = game2();
    put(&mut g, 0, "Mishra's Self-Replicator");
    let c = hand(&mut g, 0, "Voyager Staff");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(tokens(&g, 0, "Mishra's Self-Replicator").len(), 1);
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, yes_or_first);
    assert_eq!(tokens(&g, 0, "Mishra's Self-Replicator").len(), 1, "not historic");
}

#[test]
fn smell_fear_proliferates_and_fights_up_to_one() {
    let mut g = game2();
    let big = put(&mut g, 0, "Tyrant of Kher Ridges");
    g.objects[big.0 as usize].counters = 1;
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Smell Fear");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        [Action::Target(Target::Object(big)), Action::Target(Target::Object(bear)), Action::Pick(big)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    });
    assert_eq!(g.obj(big).counters, 2);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}

#[test]
fn smallpox_hits_every_player() {
    let mut g = game_with(4, 2);
    for p in 0..4 {
        put(&mut g, p, "Grizzly Bears");
    }
    let lands: Vec<usize> = (0..4).map(|p| g.permanents(p).filter(|&x| g.types_of(x).land).count()).collect();
    let hands: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    let c = hand(&mut g, 0, "Smallpox");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![39, 39, 39, 39]);
    for p in 0..4 {
        assert!(named(&g, p, "Grizzly Bears").is_empty(), "seat {p}");
        assert_eq!(g.permanents(p).filter(|&x| g.types_of(x).land).count(), lands[p] - 1, "seat {p}");
        assert_eq!(g.players[p].hand.len(), hands[p] - 1, "seat {p}");
    }
}
