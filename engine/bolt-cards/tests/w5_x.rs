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

#[test]
fn every_lane_w5_x_card_is_supported() {
    // Already supported before this lane: Tajuru Blightblade, Banehound, Bull Cerodon, Seraph of Dawn (keywords only).
    // Parked, one line per card:
    for name in bolt_cards::scripts::W5_X_SCRIPTED {
        supported(name);
    }
}
