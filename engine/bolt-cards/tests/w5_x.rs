//! Cards push 5, lane X. Scripts in src/scripts/w5_x.rs. Helpers from handoff/push4/test_helpers.rs.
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

fn at(id: ObjId) -> Action {
    Action::Target(Target::Object(id))
}

fn face(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

/// Answers with the first of `want` that's legal now (else the first legal action).
fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        *want.iter().find(|a| l.contains(a)).unwrap_or(&l[0])
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn kw(g: &Game, id: ObjId, k: Keywords) -> bool {
    g.keywords(id).has(k)
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn lib(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

// ---- batch 1 ----

#[test]
fn plea_for_guidance_finds_two_enchantments() {
    let mut g = game2();
    lib(&mut g, 0, "Pacifism");
    lib(&mut g, 0, "Pacifism");
    let c = hand(&mut g, 0, "Plea for Guidance");
    cast_with(&mut g, c, first);
    let found = g.players[0]
        .hand
        .iter()
        .filter(|&&x| g.def_of(x).name == "Pacifism")
        .count();
    assert_eq!(found, 2);
}

#[test]
fn hard_hitting_question_bites() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Hard-Hitting Question");
    cast_with(&mut g, c, want(vec![at(mine), at(theirs)]));
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(zone(&g, mine), Zone::Battlefield);
}

#[test]
fn appa_the_vigilant_pumps_when_an_ally_enters() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let appa = hand(&mut g, 0, "Appa, the Vigilant");
    cast_with(&mut g, appa, first);
    assert_eq!(pt(&g, bear), (3, 3));
    assert!(kw(&g, bear, Keywords::FLYING) && kw(&g, bear, Keywords::VIGILANCE));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, bear), (2, 2));
}

#[test]
fn myr_scrapling_sacrifices_for_a_counter() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let myr = put(&mut g, 0, "Myr Scrapling");
    act(&mut g, Action::Activate(myr, 0));
    run(&mut g, want(vec![at(bear)]));
    assert_eq!(zone(&g, myr), Zone::Graveyard);
    assert_eq!(g.obj(bear).counters, 1);
}

#[test]
fn agate_assault_exiles_what_it_kills() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Agate Assault");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&at(bear)) {
            at(bear)
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, bear), Zone::Exile);
}

#[test]
fn antagonize_pumps() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Antagonize");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (6, 5));
}

#[test]
fn jaces_ingenuity_draws_three() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Jace's Ingenuity");
    let before = g.players[0].hand.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), before - 1 + 3);
}

#[test]
fn mind_sculpt_mills_the_chosen_opponent_at_four_seats() {
    let mut g = game_n(4);
    let before: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    let c = hand(&mut g, 0, "Mind Sculpt");
    cast_with(&mut g, c, want(vec![face(2)]));
    let after: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    assert_eq!(after[2], before[2] - 7);
    assert_eq!((after[0], after[1], after[3]), (before[0], before[1], before[3]));
}

#[test]
fn gaeas_anthem_pumps_your_creatures() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 0, "Gaea's Anthem");
    assert_eq!(pt(&g, mine), (3, 3));
    assert_eq!(pt(&g, theirs), (2, 2));
}

#[test]
fn tomb_trawler_bottoms_a_graveyard_card() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tomb Trawler");
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, want(vec![at(dead)]));
    assert_eq!(zone(&g, dead), Zone::Library);
    assert_eq!(*g.players[0].library.first().unwrap(), dead);
}

#[test]
fn spider_man_counters_on_life_gain() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Spider-Man, Peter Parker");
    let orb = put(&mut g, 0, "Zuran Orb");
    let land = named(&g, 0, "Plains")[0];
    act(&mut g, Action::ActivateWith(orb, 0, land));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&at(bear)) {
            at(bear)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(bear).counters, 1);
    assert!(kw(&g, bear, Keywords::INDESTRUCTIBLE));
}

#[test]
fn scale_of_chiss_goria_costs_less_and_pumps_toughness() {
    let mut g = game2();
    put(&mut g, 0, "Ornithopter");
    put(&mut g, 0, "Ornithopter");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let scale = put(&mut g, 0, "Scale of Chiss-Goria");
    act(&mut g, Action::Activate(scale, 0));
    run(&mut g, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (2, 3));
    assert!(g.def_of(scale).reduction.is_some());
}

#[test]
fn bishop_of_rebirth_may_reanimate_on_attack() {
    let mut g = game2();
    let bishop = put(&mut g, 0, "Bishop of Rebirth");
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    let big = graveyard(&mut g, 0, "Serra Angel");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(bishop));
    act(&mut g, Action::FinishAttacks);
    let mut offered = vec![];
    run(&mut g, |g| {
        let l = g.legal_actions();
        offered = object_targets(g);
        if l.contains(&Action::Yes) {
            Action::Yes
        } else if l.contains(&at(dead)) {
            at(dead)
        } else {
            l[0]
        }
    });
    assert!(!offered.contains(&big) || zone(&g, big) == Zone::Graveyard);
    assert_eq!(zone(&g, dead), Zone::Battlefield);
}

// ---- batch 2 ----

fn tap(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].tapped = true;
}

/// Player 0 bolts `id` and resolves it.
fn bolt(g: &mut Game, id: ObjId) {
    let b = hand(g, 0, "Lightning Bolt");
    cast_with(g, b, want(vec![at(id)]));
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

#[test]
fn charge_through_grants_trample_and_draws() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Charge Through");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert!(kw(&g, bear, Keywords::TRAMPLE));
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn mistwalker_is_every_type_and_pumps() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mistwalker");
    assert!(g.def_of(m).changeling);
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(pt(&g, m), (2, 3));
}

#[test]
fn sensor_splicer_makes_a_vigilant_golem() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Sensor Splicer");
    cast_with(&mut g, c, first);
    let golem = tokens(&g, 0, "Phyrexian Golem");
    assert_eq!(golem.len(), 1);
    assert!(kw(&g, golem[0], Keywords::VIGILANCE));
    assert!(!kw(&g, c, Keywords::VIGILANCE));
}

#[test]
fn momo_hits_only_a_tapped_opposing_creature() {
    let mut g = game2();
    let untapped = put(&mut g, 1, "Serra Angel");
    let tapped = put(&mut g, 1, "Serra Angel");
    tap(&mut g, tapped);
    let c = hand(&mut g, 0, "Momo, Rambunctious Rascal");
    let mut offered = vec![];
    cast_with(&mut g, c, |g| {
        if !object_targets(g).is_empty() {
            offered = object_targets(g);
        }
        first(g)
    });
    assert_eq!(offered, vec![tapped]);
    assert_eq!(zone(&g, tapped), Zone::Graveyard);
    assert_eq!(zone(&g, untapped), Zone::Battlefield);
}

#[test]
fn serras_guardian_gives_others_vigilance() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 0, "Serra's Guardian");
    assert!(kw(&g, bear, Keywords::VIGILANCE));
    assert!(!kw(&g, theirs, Keywords::VIGILANCE));
}

#[test]
fn phantom_ninja_and_storm_fleet_sprinter_cant_be_blocked() {
    let mut g = game2();
    let a = put(&mut g, 0, "Phantom Ninja");
    let b = put(&mut g, 0, "Storm Fleet Sprinter");
    assert!(kw(&g, a, Keywords::UNBLOCKABLE) && kw(&g, b, Keywords::UNBLOCKABLE));
    assert!(kw(&g, b, Keywords::HASTE));
}

#[test]
fn pump_spells_titanic_growth_mighty_leap_uncaged_fury() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    for name in ["Titanic Growth", "Mighty Leap", "Uncaged Fury"] {
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, want(vec![at(bear)]));
    }
    assert_eq!(pt(&g, bear), (9, 9));
    assert!(kw(&g, bear, Keywords::FLYING) && kw(&g, bear, Keywords::DOUBLE_STRIKE));
}

#[test]
fn rage_reflection_gives_your_creatures_double_strike() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 0, "Rage Reflection");
    assert!(kw(&g, bear, Keywords::DOUBLE_STRIKE));
    assert!(!kw(&g, theirs, Keywords::DOUBLE_STRIKE));
}

#[test]
fn moaning_wall_cycles() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Moaning Wall");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(zone(&g, w), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn unruly_mob_grows_when_another_of_yours_dies() {
    let mut g = game2();
    let mob = put(&mut g, 0, "Unruly Mob");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    bolt(&mut g, theirs);
    assert_eq!(g.obj(mob).counters, 0);
    bolt(&mut g, bear);
    assert_eq!(g.obj(mob).counters, 1);
}

#[test]
fn dreams_grip_taps_or_untaps() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Dream's Grip");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, want(vec![at(angel)]));
    assert!(g.obj(angel).tapped);
    let c = hand(&mut g, 0, "Dream's Grip");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, want(vec![at(angel)]));
    assert!(!g.obj(angel).tapped);
}

#[test]
fn scour_all_possibilities_draws_and_has_flashback() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Scour All Possibilities");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, first);
    assert_eq!(zone(&g, c), Zone::Exile);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn high_speed_hoverbike_taps_up_to_one_creature() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "High-Speed Hoverbike");
    cast_with(&mut g, c, want(vec![at(angel)]));
    assert!(g.obj(angel).tapped);
}

#[test]
fn tenacious_dead_may_pay_to_come_back_tapped() {
    let mut g = game2();
    let d = put(&mut g, 0, "Tenacious Dead");
    bolt(&mut g, d);
    run(&mut g, yes_or_first);
    assert_eq!(zone(&g, d), Zone::Battlefield);
    assert!(g.obj(d).tapped);
}

#[test]
fn gutterbones_returns_only_after_an_opponent_lost_life() {
    let mut g = game2();
    let gb = graveyard(&mut g, 0, "Gutterbones");
    assert!(!can(&g, Action::Activate(gb, 0)));
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, want(vec![face(1)]));
    assert!(can(&g, Action::Activate(gb, 0)));
    act(&mut g, Action::Activate(gb, 0));
    settle(&mut g);
    assert_eq!(zone(&g, gb), Zone::Hand);
}

#[test]
fn assert_authority_exiles_the_countered_spell() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, face(1));
    let c = hand(&mut g, 0, "Assert Authority");
    act(&mut g, Action::Cast(c));
    run(&mut g, want(vec![at(b)]));
    assert_eq!(zone(&g, b), Zone::Exile);
    assert_eq!(g.players[1].life, 40);
}

#[test]
fn shivan_meteor_deals_thirteen_or_suspends() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Shivan Meteor");
    cast_with(&mut g, c, want(vec![at(angel)]));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    let c = hand(&mut g, 0, "Shivan Meteor");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Exile);
    assert_eq!(g.obj(c).time_counters, 2);
}

#[test]
fn cunning_sparkmage_pings_any_target() {
    let mut g = game2();
    let s = put(&mut g, 0, "Cunning Sparkmage");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, want(vec![face(1)]));
    assert_eq!(g.players[1].life, 39);
}

#[test]
fn ravenous_rats_makes_the_chosen_opponent_discard_at_four_seats() {
    let mut g = game_n(4);
    for p in 1..4 {
        hand(&mut g, p, "Grizzly Bears");
    }
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    let c = hand(&mut g, 0, "Ravenous Rats");
    cast_with(&mut g, c, want(vec![face(2)]));
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after[2], before[2] - 1);
    assert_eq!((after[1], after[3]), (before[1], before[3]));
}

#[test]
fn chronomaton_grows() {
    let mut g = game2();
    let c = put(&mut g, 0, "Chronomaton");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(pt(&g, c), (2, 2));
}

#[test]
fn aura_blast_destroys_an_enchantment_and_draws() {
    let mut g = game2();
    let e = put(&mut g, 1, "Gaea's Anthem");
    let c = hand(&mut g, 0, "Aura Blast");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, want(vec![at(e)]));
    assert_eq!(zone(&g, e), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn leonin_scimitar_and_darksteel_axe_equip() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let s = put(&mut g, 0, "Leonin Scimitar");
    let a = put(&mut g, 0, "Darksteel Axe");
    for e in [s, a] {
        act(&mut g, Action::Activate(e, 0));
        run(&mut g, want(vec![at(bear)]));
    }
    assert_eq!(pt(&g, bear), (5, 3));
    assert!(kw(&g, a, Keywords::INDESTRUCTIBLE));
}

#[test]
fn ritual_of_rejuvenation_gains_and_draws() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Ritual of Rejuvenation");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].life, 44);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn arcane_encyclopedia_draws() {
    let mut g = game2();
    let e = put(&mut g, 0, "Arcane Encyclopedia");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn fountain_of_renewal_gains_each_upkeep_and_cashes_in() {
    let mut g = game2();
    let f = put(&mut g, 0, "Fountain of Renewal");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[0].life, 41);
    assert_eq!(g.players[1].life, 40);
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert_eq!(zone(&g, f), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn infectious_horror_drains_each_opponent_at_four_seats() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Infectious Horror");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(h, 2));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
}

#[test]
fn elvish_doomsayer_makes_each_opponent_discard_at_four_seats() {
    let mut g = game_n(4);
    for p in 0..4 {
        hand(&mut g, p, "Grizzly Bears");
    }
    let d = put(&mut g, 0, "Elvish Doomsayer");
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    bolt(&mut g, d);
    settle(&mut g);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after[0], before[0]);
    for p in 1..4 {
        assert_eq!(after[p], before[p] - 1, "seat {p}");
    }
}

// ---- batch 3 ----

fn attack_with(g: &mut Game, who: &[ObjId], at_player: Option<usize>) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in who {
        match at_player {
            Some(p) => act(g, Action::AttackPlayer(a, p)),
            None => act(g, Action::Attack(a)),
        };
    }
    act(g, Action::FinishAttacks);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
}

#[test]
fn center_soul_rebounds() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Center Soul");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn verdant_haven_gains_two_on_a_land() {
    let mut g = game2();
    let forest = named(&g, 0, "Forest")[0];
    let c = hand(&mut g, 0, "Verdant Haven");
    cast_with(&mut g, c, want(vec![at(forest)]));
    assert_eq!(g.players[0].life, 42);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(forest));
}

#[test]
fn weather_the_storm_copies_for_each_earlier_spell() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, want(vec![face(1)]));
    let c = hand(&mut g, 0, "Weather the Storm");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].life, 46);
}

#[test]
fn stirring_bard_takes_the_initiative_and_inspires() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Stirring Bard");
    cast_with(&mut g, c, first);
    assert_eq!(g.initiative.map(|i| i.0), Some(0));
    let old = put(&mut g, 0, "Stirring Bard");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(old, 0));
    run(&mut g, want(vec![at(bear)]));
    assert!(kw(&g, bear, Keywords::MENACE) && kw(&g, bear, Keywords::HASTE));
}

#[test]
fn marble_chalice_gains_one() {
    let mut g = game2();
    let c = put(&mut g, 0, "Marble Chalice");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.players[0].life, 41);
}

#[test]
fn hada_freeblade_may_grow_when_an_ally_enters() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hada Freeblade");
    let appa = hand(&mut g, 0, "Appa, the Vigilant");
    cast_with(&mut g, appa, yes_or_first);
    assert_eq!(g.obj(h).counters, 1);
}

#[test]
fn leyline_of_sanctity_gives_you_hexproof() {
    let mut g = game2();
    let l = put(&mut g, 0, "Leyline of Sanctity");
    assert!(g.def_of(l).leyline && g.def_of(l).player_hexproof);
}

#[test]
fn brigone_grows_when_targeted_and_cashes_counters() {
    let mut g = game2();
    let b = put(&mut g, 0, "Brigone, Soldier of Meletis");
    assert!(!can(&g, Action::Activate(b, 0)));
    let c = hand(&mut g, 0, "Antagonize");
    cast_with(&mut g, c, want(vec![at(b)]));
    assert_eq!(g.obj(b).counters, 1);
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert_eq!(g.obj(b).counters, 0);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn captain_storm_counters_a_pirate_when_an_artifact_enters() {
    let mut g = game2();
    put(&mut g, 0, "Captain Storm, Cosmium Raider");
    let pirate = put(&mut g, 0, "Storm Fleet Sprinter");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let o = hand(&mut g, 0, "Ornithopter");
    let mut offered = vec![];
    cast_with(&mut g, o, |g| {
        if !object_targets(g).is_empty() {
            offered = object_targets(g);
        }
        want(vec![at(pirate)])(g)
    });
    assert!(!offered.contains(&bear));
    assert_eq!(g.obj(pirate).counters, 1);
}

#[test]
fn fear_of_lost_teeth_pings_and_gains_on_death() {
    let mut g = game2();
    let f = put(&mut g, 0, "Fear of Lost Teeth");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, want(vec![at(f), face(1)]));
    assert_eq!(life(&g), vec![41, 39]);
}

#[test]
fn shadow_sliver_gives_every_sliver_shadow() {
    let mut g = game2();
    let s = put(&mut g, 0, "Shadow Sliver");
    let theirs = put(&mut g, 1, "Magma Sliver");
    let bear = put(&mut g, 1, "Grizzly Bears");
    assert!(kw(&g, s, Keywords::SHADOW) && kw(&g, theirs, Keywords::SHADOW));
    assert!(!kw(&g, bear, Keywords::SHADOW));
}

#[test]
fn bramble_wurm_gains_from_the_graveyard() {
    let mut g = game2();
    let w = graveyard(&mut g, 0, "Bramble Wurm");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(g.players[0].life, 45);
    assert_eq!(zone(&g, w), Zone::Exile);
}

#[test]
fn overwhelming_remorse_exiles_and_costs_less() {
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Overwhelming Remorse");
    assert!(g.def_of(c).reduction.is_some());
    cast_with(&mut g, c, want(vec![at(angel)]));
    assert_eq!(zone(&g, angel), Zone::Exile);
}

#[test]
fn treefolk_umbra_adds_toughness() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Treefolk Umbra");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (2, 4));
    assert!(g.def_of(c).umbra_armor && g.def_of(c).lp_b.enchanted_assigns_by_toughness);
}

#[test]
fn belligerent_guest_makes_blood_on_a_hit() {
    let mut g = game2();
    let guest = put(&mut g, 0, "Belligerent Guest");
    attack_with(&mut g, &[guest], None);
    to_main2(&mut g);
    assert_eq!(g.players[1].life, 37);
    assert_eq!(tokens(&g, 0, "Blood").len(), 1);
}

#[test]
fn militia_bugler_finds_a_small_creature() {
    let mut g = game2();
    let bear = lib(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Militia Bugler");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, bear), Zone::Hand);
}

#[test]
fn furnace_host_charger_mountaincycles() {
    let mut g = game2();
    let m = lib(&mut g, 0, "Mountain");
    lib(&mut g, 0, "Plains");
    let c = hand(&mut g, 0, "Furnace Host Charger");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, want(vec![Action::Pick(m)]));
    assert_eq!(zone(&g, m), Zone::Hand);
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn skophos_reaver_is_bigger_on_your_turn() {
    let mut g = game2();
    let r = put(&mut g, 0, "Skophos Reaver");
    assert_eq!(pt(&g, r), (4, 3));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, r), (2, 3));
}

#[test]
fn gruul_locket_cashes_in_for_two() {
    let mut g = game2();
    let l = put(&mut g, 0, "Gruul Locket");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 2);
    assert_eq!(zone(&g, l), Zone::Graveyard);
}

#[test]
fn phyrexian_digester_has_infect() {
    let mut g = game2();
    let d = put(&mut g, 0, "Phyrexian Digester");
    assert!(g.def_of(d).infect);
}

#[test]
fn dragonwing_glider_arms_its_rebel() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Dragonwing Glider");
    cast_with(&mut g, c, first);
    let rebel = tokens(&g, 0, "Rebel");
    assert_eq!(rebel.len(), 1);
    assert_eq!(pt(&g, rebel[0]), (4, 4));
    assert!(kw(&g, rebel[0], Keywords::FLYING) && kw(&g, rebel[0], Keywords::HASTE));
}

#[test]
fn agate_blade_assassin_drains_the_defending_player_at_four_seats() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Agate-Blade Assassin");
    attack_with(&mut g, &[a], Some(2));
    settle(&mut g);
    assert_eq!(life(&g), vec![41, 40, 39, 40]);
}

#[test]
fn thistledown_players_untaps_a_nonland_permanent() {
    let mut g = game2();
    let p = put(&mut g, 0, "Thistledown Players");
    let o = put(&mut g, 0, "Ornithopter");
    tap(&mut g, o);
    attack_with(&mut g, &[p], None);
    run(&mut g, want(vec![at(o)]));
    assert!(!g.obj(o).tapped);
}

#[test]
fn basic_conjuration_finds_a_creature_and_gains() {
    let mut g = game2();
    let bear = lib(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Basic Conjuration");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, bear), Zone::Hand);
    assert_eq!(g.players[0].life, 43);
}

#[test]
fn origin_spellbomb_makes_a_myr_and_may_draw() {
    let mut g = game2();
    let b = put(&mut g, 0, "Origin Spellbomb");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, yes_or_first);
    assert_eq!(tokens(&g, 0, "Myr").len(), 1);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn spineseeker_centipede_searches_and_has_delirium() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Spineseeker Centipede");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(pt(&g, c), (2, 1));
    for name in ["Plains", "Grizzly Bears", "Lightning Bolt", "Ornithopter"] {
        graveyard(&mut g, 0, name);
    }
    assert_eq!(pt(&g, c), (3, 3));
    assert!(kw(&g, c, Keywords::VIGILANCE));
}

#[test]
fn lightning_berserker_firebreathes_and_dashes() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Lightning Berserker");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert!(kw(&g, c, Keywords::HASTE));
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(pt(&g, c), (2, 1));
}

#[test]
fn rona_drains_on_spells_at_four_seats_and_returns_from_the_graveyard() {
    let mut g = game_n(4);
    put(&mut g, 0, "Rona, Sheoldred's Faithful");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, want(vec![face(2)]));
    assert_eq!(life(&g), vec![40, 39, 36, 39]);
    let r = graveyard(&mut g, 0, "Rona, Sheoldred's Faithful");
    let way = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == r && k >= bolt_core::W3CE_WAY))
    };
    hand(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Grizzly Bears");
    let n = hand_len(&g, 0);
    let a = way(&g).expect("cast it from the graveyard");
    act(&mut g, a);
    let mut guard = 0;
    while zone(&g, r) == Zone::Graveyard {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let a = if l.contains(&Action::Cast(r)) {
            Action::Cast(r)
        } else {
            l[0]
        };
        act(&mut g, a);
    }
    settle(&mut g);
    assert_eq!(named(&g, 0, "Rona, Sheoldred's Faithful").len(), 1);
    assert_eq!(hand_len(&g, 0), n - 2);
}

#[test]
fn raven_of_fell_omens_drains_once_a_turn_for_crimes_at_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Raven of Fell Omens");
    for _ in 0..2 {
        let b = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, b, want(vec![face(2)]));
    }
    assert_eq!(life(&g), vec![41, 39, 33, 39]);
}

#[test]
fn hissing_iguanar_pings_the_chosen_player_at_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Hissing Iguanar");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, want(vec![at(bear), Action::Yes, face(2)]));
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

// ---- batch 4 ----

#[test]
fn oviya_makes_servos_and_a_big_construct() {
    let mut g = game2();
    let o = put(&mut g, 0, "Oviya Pashiri, Sage Lifecrafter");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(o, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Servo").len(), 1);
    g.objects[o.0 as usize].tapped = false;
    act(&mut g, Action::Activate(o, 1));
    settle(&mut g);
    let construct = tokens(&g, 0, "Construct");
    assert_eq!(construct.len(), 1);
    assert_eq!(pt(&g, construct[0]), (4, 4));
}

#[test]
fn foul_tongue_shriek_drains_per_attacker_at_four_seats() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[a, b], Some(2));
    let c = hand(&mut g, 0, "Foul-Tongue Shriek");
    act(&mut g, Action::Cast(c));
    run(&mut g, want(vec![face(2)]));
    assert_eq!(life(&g), vec![42, 40, 38, 40]);
}

#[test]
fn gruesome_fate_drains_each_opponent_at_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Gruesome Fate");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
}

#[test]
fn radha_strikes_first_on_your_turn_and_pumps_by_lands() {
    let mut g = game2();
    let r = put(&mut g, 0, "Radha, Heart of Keld");
    assert!(kw(&g, r, Keywords::FIRST_STRIKE));
    assert!(g.def_of(r).lands_from_top);
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!(pt(&g, r), (28, 28));
    turn_of(&mut g, 4, 1);
    assert!(!kw(&g, r, Keywords::FIRST_STRIKE));
    assert_eq!(pt(&g, r), (3, 3));
}

#[test]
fn nightmare_counts_your_swamps() {
    let mut g = game2();
    let n = put(&mut g, 0, "Nightmare");
    assert_eq!(pt(&g, n), (5, 5));
    put(&mut g, 1, "Swamp");
    put(&mut g, 0, "Swamp");
    assert_eq!(pt(&g, n), (6, 6));
}

#[test]
fn eivor_hits_each_opponent_per_equipment_at_four_seats() {
    let mut g = multi(4);
    let e = put(&mut g, 0, "Eivor, Battle-Ready");
    put(&mut g, 0, "Leonin Scimitar");
    put(&mut g, 0, "Darksteel Axe");
    attack_with(&mut g, &[e], Some(2));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
}

#[test]
fn elephant_mandrill_feeds_everyone_and_grows_per_their_artifacts_at_four_seats() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Elephant-Mandrill");
    cast_with(&mut g, c, first);
    for p in 0..4 {
        assert_eq!(tokens(&g, p, "Food").len(), 1, "seat {p}");
    }
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    assert_eq!(pt(&g, c), (6, 5));
}

#[test]
fn treeguard_duo_pumps_by_creatures() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Treeguard Duo");
    cast_with(&mut g, c, want(vec![at(bear)]));
    assert_eq!(pt(&g, bear), (4, 4));
    assert!(kw(&g, bear, Keywords::VIGILANCE));
}

#[test]
fn atrocious_experiment_hits_the_chosen_player_at_four_seats() {
    let mut g = game_n(4);
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    let c = hand(&mut g, 0, "Atrocious Experiment");
    cast_with(&mut g, c, want(vec![face(2)]));
    assert_eq!(g.players[2].library.len(), libs[2] - 4);
    assert_eq!(hand_len(&g, 2), hands[2] + 2);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(g.players[1].library.len(), libs[1]);
}

#[test]
fn slickshot_lockpicker_gives_flashback() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Slickshot Lockpicker");
    cast_with(&mut g, c, want(vec![at(b)]));
    assert!(can(&g, Action::CastFlashback(b)));
}

#[test]
fn eldrazi_repurposer_spawns_on_cast_and_death() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Eldrazi Repurposer");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 1);
    bolt(&mut g, c);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 2);
}

#[test]
fn vial_smasher_pings_the_chosen_opponent_when_an_outlaw_enters_at_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Vial Smasher, Gleeful Grenadier");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, first);
    assert_eq!(life(&g), vec![40, 40, 40, 40]);
    let pirate = hand(&mut g, 0, "Storm Fleet Sprinter");
    cast_with(&mut g, pirate, want(vec![face(2)]));
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

#[test]
fn break_through_the_line_frees_a_small_creature() {
    let mut g = game2();
    let e = put(&mut g, 0, "Break Through the Line");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Activate(e, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&bear) && !offered.contains(&angel));
    run(&mut g, want(vec![at(bear)]));
    assert!(kw(&g, bear, Keywords::HASTE) && kw(&g, bear, Keywords::UNBLOCKABLE));
}

#[test]
fn myojin_of_lifes_web_unloads_your_hand() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Myojin of Life's Web");
    cast_with(&mut g, m, first);
    assert!(kw(&g, m, Keywords::INDESTRUCTIBLE));
    let a = hand(&mut g, 0, "Serra Angel");
    let b = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        for x in [Action::Pick(a), Action::Pick(b)] {
            if l.contains(&x) {
                return x;
            }
        }
        l[0]
    });
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Battlefield, Zone::Battlefield));
    assert!(!kw(&g, m, Keywords::INDESTRUCTIBLE));
}

// ---- batch 5 ----

#[test]
fn arcbound_worker_moves_its_counter_on_death() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Arcbound Worker");
    cast_with(&mut g, w, first);
    assert_eq!(pt(&g, w), (1, 1));
    let golem = put(&mut g, 0, "Chronomaton");
    bolt(&mut g, w);
    run(&mut g, want(vec![Action::Yes, at(golem)]));
    assert_eq!(pt(&g, golem), (2, 2));
}

#[test]
fn echoes_of_the_kin_tree_bolsters_the_smallest() {
    let mut g = game2();
    let e = put(&mut g, 0, "Echoes of the Kin Tree");
    let angel = put(&mut g, 0, "Serra Angel");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert_eq!((pt(&g, bear), pt(&g, angel)), ((3, 3), (4, 4)));
}

#[test]
fn ebon_drake_costs_life_on_every_spell_at_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Ebon Drake");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, want(vec![face(2)]));
    assert_eq!(life(&g), vec![39, 40, 37, 40]);
}

#[test]
fn every_lane_w5_x_card_is_supported() {
    // Already supported before this lane: Tajuru Blightblade, Banehound, Bull Cerodon, Seraph of Dawn (keywords only).
    // Parked, one line per card:
    // Quest for the Holy Relic: [needs:counters][needs:choice] remove five quest counters, sacrifice: search an Equipment and attach it to a creature you control
    // Zuko, Avatar Hunter: [needs:token=2/2 red Soldier creature]
    // Catch // Release: [needs:other] Release's each player sacrifices an artifact, a creature, an enchantment, a land and a planeswalker
    // Howlpack Resurgence: [needs:other] "Wolf and Werewolf" scope: two subtype statics double-count a Wolf Werewolf
    // Magmatic Galleon: [needs:other] trigger on excess noncombat damage dealt to an opponent's creature
    // Gruul Charm: [needs:other] gain control of all permanents you own
    // Widespread Thieving: [needs:zone-cast][needs:cost] replicate-style copies paid on cast from a non-hand zone
    // Origin of Thor: [needs:other] chapter II's delayed "when you next cast" trigger
    // Invigorated Rampage: [needs:choice] its two target creatures may be the same creature
    // Against All Odds: [needs:choice] "choose one or both" on two slots that may overlap with the flicker
    // Tempered Sliver: [needs:other] granted "deals combat damage to a player" trigger on every Sliver
    // Urza Assembles the Titans: [needs:other] Saga chapters search with a mana value cap and a free cast
    // Whirlwind Technique: [needs:choice] airbend up to two creatures whose slots can overlap
    // Surgical Suite // Hospital Room: [needs:other] Hospital Room's attack trigger returns from the graveyard on a Room door
    // Balustrade Spy: [needs:other] target player reveals until a land card and mills them
    // Cuombajj Witches: [needs:choice][needs:multiplayer] the second target is chosen by an opponent
    // Goblin Guide: [needs:other] defending player reveals the top card and puts a land into their hand
    // General Marhault Elsdragon: [needs:keyword-trigger][needs:count] becomes blocked, +3/+3 for each blocker
    // Obliterate: [needs:other] can't be countered plus one-pass destroy of all artifacts, creatures and lands
    // Worldslayer: [needs:other] destroy all permanents other than this Equipment
    // Plague Reaver: [needs:other] end-step sacrifice of each other creature you control plus a reflexive return under an opponent
    // Clement, the Worrywort: [needs:other] mana spendable only on Frog spells and the bounce of a lesser creature
    // Courageous Resolve: [needs:branch][needs:multiplayer] fateful hour branch and "can't lose the game this turn"
    // Mowu, Loyal Companion: [needs:counters] +1/+1 counter replacement (that many plus one)
    // Unscrupulous Contractor: [needs:other] "you may sacrifice a creature" including itself, then a reflexive target
    // Viridescent Wisps: [needs:other] target creature becomes green
    // Blizzard Brawl: [needs:count] three or more snow permanents you control
    // Golden Guardian // Gold-Forge Garrison: [needs:other] fight another creature you control, then a delayed return transformed
    // Mirror Gallery: [needs:other] "the legend rule doesn't apply"
    // Fly: [needs:other] venture into the dungeon
    // Subira, Tulzidi Caravanner: [needs:cost][needs:keyword-trigger] discard your hand as a cost and a granted combat-damage trigger for small creatures
    // Gray Harbor Merfolk: [needs:other] "a commander that's a creature or planeswalker"
    // Teachings of the Archaics: [needs:count] compares hand size with each opponent's (more, and four or more)
    // Show of Confidence: [needs:copy] copy for each other instant or sorcery cast this turn
    // Stormchaser Drake: [needs:keyword-trigger] becomes the target of a spell you control
    // Twilight's Call: [needs:cost] cast as though it had flash for {2} more
    // Hostile Investigator: [needs:other] whenever one or more players discard one or more cards, once each turn
    // Scab-Clan Berserker: [needs:keyword-trigger] renown
    // Rancid Rats: [needs:other] skulk
    // Magma Sliver: [needs:other] granted activated ability counting Slivers on the battlefield
    // Arboreal Alliance: [needs:token=X/X green Treefolk creature]
    // Jester's Cap: [needs:choice] search target player's library for three cards and exile them
    // Irresistible Prey: [needs:other] target creature must be blocked this turn if able
    // Aragorn, Hornburg Hero: [needs:other] renown granted to attacking creatures and doubling counters on renowned creatures
    // Breathless Knight: [needs:keyword-trigger] another creature entering from your graveyard or cast from your graveyard
    // Hazel's Nocturne: [needs:choice] up to two target creature cards from your graveyard (slots can overlap)
    // Permeating Mass: [needs:copy] the creature it damages becomes a copy of it
    // Ravaging Blaze: [needs:other] spell mastery also damaging that creature's controller
    // Senator Peacock: [needs:other] artifacts you control become Clues with a granted sacrifice ability
    // Krydle of Baldur's Gate: [needs:keyword-trigger][needs:multiplayer] combat damage to a player, that player mills, pay {2} for an unblockable creature
    // Expedited Inheritance: [needs:other] whenever a creature is dealt damage, its controller may exile top cards to play
    // Rift Elemental: [needs:counters] remove a time counter from a permanent or suspended card you control
    // Tymaret, Chosen from Death: [needs:choice] exile up to two target cards from a single graveyard
    // Coercive Portal: [needs:other] will of the council voting
    // The Long Reach of Night // Animus of Night's Reach: [needs:other] Saga with per-opponent discard choices and a transformed back
    // Hunter's Ambush: [needs:other] prevent combat damage dealt by nongreen creatures
    // Rammas Echor, Ancient Shield: [needs:token=0/3 white Wall creature with defender]
    // Mischievous Catgeist // Catlike Curiosity: [needs:keyword-trigger] combat damage to a player (granted again on the disturb Aura)
    // Lore Drakkis: [needs:other] mutate
    // Livewire Lash: [needs:keyword-trigger] granted "becomes the target of a spell"
    // Perimeter Captain: [needs:keyword-trigger] a creature you control with defender blocks
    // Reality Strobe: [needs:zone-cast] exile itself with three time counters and suspend
    // Precursor Golem: [needs:copy] copies a spell for each other Golem
    // Crossover Collaboration: [needs:other] teamwork
    // Sorcerous Squall: [needs:zone-cast] cast a spell from an opponent's graveyard free
    // Ring of Kalonia: [needs:branch] counter only "if it's green"
    // Tom Bombadil: [needs:count] lore counters among Sagas you control and final-chapter trigger
    // The Mycotyrant: [needs:token=1/1 black Fungus creature with "This token can't block."]
    // Appa, Aang's Companion: [needs:other] "another target attacking creature without flying" filter
    // Quicksilver Dagger: [needs:other] granted tap ability hitting a player or planeswalker, then you draw
    // Banishing Slash: [needs:token=2/2 white Samurai creature with vigilance]
    // Mana Vortex: [needs:cost] counter it unless you sacrifice a land, plus a state trigger when no lands exist
    // Balustrade Wurm: [needs:counters] return with a finality counter under delirium
    // Surge Node: [needs:counters] charge counters onto another target artifact
    // Reckless Crew: [needs:choice] attach an Equipment to each of the new tokens
    // Meat Locker // Drowned Diner: [needs:other] Room whose door taps and stuns up to one creature
    // Stalwart Shield-Bearers: [needs:other] scope "other creatures you control with defender"
    // Break Ties: [needs:other] reinforce
    // Roaring Furnace // Steaming Sauna: [needs:other] Steaming Sauna's no maximum hand size and end-step draw
    // Fear of Infinity: [needs:keyword-trigger] eerie from the graveyard
    // Aether Flash: [needs:keyword-trigger] any creature entering, damage to that creature
    // Haunted Screen: [needs:counters] seven +1/+1 counters and becomes a 0/0 Spirit, once only
    // Spectra Ward: [needs:other] protection from each color that doesn't remove Auras
    // Huntmaster Liger: [needs:other] mutate
    // Fell Beast of Mordor: [needs:count] devour, then X from its +1/+1 counters on enter or attack
    // Terrifying Presence: [needs:other] prevent combat damage by creatures other than the target
    // Koskun Falls: [needs:cost] attack tax per attacker and upkeep tap-or-sacrifice
    // Faceless Haven: [needs:other] becomes a creature with all creature types (snow mana cost)
    // The Blue Spirit: [needs:other] first creature spell each turn as though it had flash
    // Sporesower Thallid: [needs:counters] spore counters
    // Goblin Diplomats: [needs:other] each creature attacks this turn if able
    // Technomancer: [needs:choice] any number of artifact creature cards with total mana value 6 or less
    // Keys to the House: [needs:other] lock or unlock a Room door
    // Tide Shaper: [needs:other] kicked: target land becomes an Island while it remains
    // Indoctrination Attendant: [needs:token=1/1 colorless Phyrexian Mite artifact creature with toxic 1 and "This token can't block."]
    // Scrambleverse: [needs:random] random player per permanent
    // Battlefield Improvisation: [needs:choice] attach any number of Equipment you control
    // Revealing Wind: [needs:other] look at face-down attackers and blockers
    // Doctor Jane Foster: [needs:branch] "if you gained life this turn" to the battlefield instead
    // The Thanos-Copter: [needs:other] Vehicles you control become artifact creatures
    // Inventive Iteration // Living Breakthrough: [needs:other] Saga that transforms into a creature
    // Illusion of Choice: [needs:other] voting
    // Nightpack Ambusher: [needs:other] "Wolves and Werewolves" scope and "didn't cast a spell this turn"
    // Glyph Elemental: [needs:other] bestow Aura gets +1/+1 per counter on the Aura
    // Make Your Own Luck: [needs:zone-cast] exile a nonland card to become plotted
    // Futurist Operative: [needs:other] while tapped: base 1/1 Human Citizen and unblockable
    // Wild Pair: [needs:other] search a creature with the same total power and toughness
    // Flaxen Intruder // Welcome Home: [needs:token=2/2 green Bear creature]
    // House Cartographer: [needs:other] survival reveal-until-land with random bottom order
    // Rip, Spawn Hunter: [needs:choice] creature or Vehicle cards with different powers
    // Market Festival: [needs:other] two additional mana in any combination of colors
    // Divine Sacrament: [needs:other] scope "white creatures" (everyone's)
    // Storm the Seedcore: [needs:choice] distribute four counters among up to four targets
    // Pillar of the Paruns: [needs:other] mana spendable only on multicolored spells
    // Mistbreath Elder: [needs:branch] return another creature or else may return itself
    // Inscription of Insight: [needs:token=X/X blue Illusion creature]
    // Essence of Antiquity: [needs:other] turned face up: hexproof and untap your creatures
    // Kasmina, Enigmatic Mentor: [needs:cost] opponents' spells targeting your creatures cost {2} more
    // Invisibility: [needs:other] can't be blocked except by Walls
    // Deepfathom Echo: [needs:copy] becomes a copy of another creature you control
    // Warriors' Lesson: [needs:choice] up to two target creatures whose slots can overlap
    // Inverter of Truth: [needs:other] exile your library face down
    // Lae'zel, Blessed Warrior: [needs:other] seek and specialize (Alchemy)
    // Arcum's Astrolabe: [needs:other] {S} snow mana cost
    // Evolving Adaptive: [needs:counters] oil counters and the greater-power-or-toughness intervening trigger
    // Braids's Frightful Return: [needs:other] read ahead
    // Intercessor's Arrest: [needs:other] can't crew Vehicles and non-mana activated abilities blocked on any permanent
    // Majestic Auricorn: [needs:other] mutate
    // Belbe's Armor: [needs:other] {X} activation giving -X/+X
    // Spreading Seas: [needs:other] enchanted land becomes an Island (the subtype static doesn't reach the land)
    for name in bolt_cards::scripts::W5_X_SCRIPTED {
        supported(name);
    }
}
