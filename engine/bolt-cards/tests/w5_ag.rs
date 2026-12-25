//! Cards push 5, lane AG. Scripts in src/scripts/w5_ag.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// Answers with the first of `want` that's legal now (else the first legal action).
fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        *want.iter().find(|a| l.contains(a)).unwrap_or(&l[0])
    }
}

fn at(id: ObjId) -> Action {
    Action::Target(Target::Object(id))
}

fn face(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// The action that isn't a target: stops choosing "up to" targets.
fn stop(g: &Game) -> Action {
    *g.legal_actions()
        .iter()
        .find(|a| !matches!(a, Action::Target(_)))
        .expect("may stop choosing targets")
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Casts mode `m` of `card`, answering with `f`, and resolves everything.
fn cast_mode(g: &mut Game, card: ObjId, m: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastModal(card, m));
    run(g, f);
}

/// Player 0 draws a card and gains 3 life (Vigorbloom Charm).
fn gain_three(g: &mut Game) {
    let charm = hand(g, 0, "Vigorbloom Charm");
    cast_mode(g, charm, 1, first);
}

/// Player 0 attacks player `q` with `who` this turn; the attack triggers are answered with `f`.
fn attack(g: &mut Game, who: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in who {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// Goes on until `done`, with no attacks or blocks, answering every choice with `f`.
fn go(g: &mut Game, mut f: impl FnMut(&Game) -> Action, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.step, g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn quiet(g: &Game) -> bool {
    g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_))
}

fn to_main2(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    go(g, f, |g| g.step == Step::Main2 && quiet(g));
}

/// To the end step of this turn, its triggers resolved with `f`.
fn end_step(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    go(g, &mut f, |g| g.step == Step::End);
    run(g, f);
}

fn to_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
}

fn colors(g: &Game, id: ObjId) -> [bool; 5] {
    g.def_of(id).colors
}

fn is_surveil(g: &Game) -> bool {
    format!("{:?}", g.decision).contains("Surveil")
}

fn is_scry(g: &Game) -> bool {
    format!("{:?}", g.decision).contains("Scry")
}

fn can_cast(g: &Game, card: ObjId) -> bool {
    can(g, Action::Cast(card))
}

#[test]
fn every_lane_w5_ag_card_is_supported() {
    // Parked, one line per card:
    for name in bolt_cards::scripts::W5_AG_SCRIPTED {
        supported(name);
    }
}

#[test]
fn ancient_grudge_destroys_an_artifact_and_flashes_back() {
    let mut g = game2();
    let a = put(&mut g, 1, "Sol Ring");
    let b = put(&mut g, 1, "Sol Ring");
    let grudge = hand(&mut g, 0, "Ancient Grudge");
    cast_with(&mut g, grudge, want(vec![at(a)]));
    assert_eq!(zone(&g, a), Zone::Graveyard);
    assert_eq!(zone(&g, grudge), Zone::Graveyard);
    act(&mut g, Action::CastFlashback(grudge));
    run(&mut g, want(vec![at(b)]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(zone(&g, grudge), Zone::Exile);
}

#[test]
fn magma_jet_deals_two_and_scries_two() {
    let mut g = game2();
    let jet = hand(&mut g, 0, "Magma Jet");
    let mut scried = false;
    cast_with(&mut g, jet, |g| {
        scried |= is_scry(g);
        want(vec![face(1)])(g)
    });
    assert!(scried);
    assert_eq!(life(&g), vec![40, 38]);
}

#[test]
fn siege_rhino_drains_each_opponent_for_three() {
    let mut g = multi(4);
    let rhino = hand(&mut g, 0, "Siege Rhino");
    cast_with(&mut g, rhino, first);
    assert_eq!(life(&g), vec![43, 37, 37, 37]);
}

#[test]
fn potion_of_healing_draws_then_sacrifices_for_three_life() {
    let mut g = game2();
    let potion = hand(&mut g, 0, "Potion of Healing");
    let h = hand_len(&g, 0);
    cast_with(&mut g, potion, first);
    assert_eq!(hand_len(&g, 0), h);
    act(&mut g, Action::Activate(potion, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 43);
    assert_eq!(zone(&g, potion), Zone::Graveyard);
}

#[test]
fn natural_end_destroys_and_gains_three() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let end = hand(&mut g, 0, "Natural End");
    cast_with(&mut g, end, want(vec![at(ring)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(life(&g)[0], 43);
}

#[test]
fn massive_might_pumps_and_grants_trample() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let might = hand(&mut g, 0, "Massive Might");
    cast_with(&mut g, might, want(vec![at(bears)]));
    assert_eq!(pt(&g, bears), (4, 4));
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn flamewave_invoker_hits_a_far_player_for_five() {
    let mut g = multi(4);
    let invoker = put(&mut g, 0, "Flamewave Invoker");
    act(&mut g, Action::Activate(invoker, 0));
    run(&mut g, want(vec![face(2)]));
    assert_eq!(life(&g), vec![40, 40, 35, 40]);
}

#[test]
fn corpse_hauler_returns_a_creature_card() {
    let mut g = game2();
    let hauler = put(&mut g, 0, "Corpse Hauler");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(hauler, 0));
    run(&mut g, want(vec![at(bears)]));
    assert_eq!(zone(&g, bears), Zone::Hand);
    assert_eq!(zone(&g, hauler), Zone::Graveyard);
}

#[test]
fn vulshok_battlegear_gives_three_three() {
    let mut g = game2();
    let gear = put(&mut g, 0, "Vulshok Battlegear");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(gear, 0));
    run(&mut g, want(vec![at(bears)]));
    assert_eq!(pt(&g, bears), (5, 5));
}

#[test]
fn mana_prism_filters_one_mana() {
    for (lands, ok) in [(&["Mana Prism"][..], false), (&["Mana Prism", "Plains"], true)] {
        let mut g = game_with(2, 0);
        for l in lands {
            put(&mut g, 0, l);
        }
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        assert_eq!(can_cast(&g, bolt), ok, "{lands:?}");
    }
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Mana Prism");
    let ring = hand(&mut g, 0, "Sol Ring");
    assert!(can_cast(&g, ring), "{{C}}");
}

#[test]
fn mindmoil_replaces_the_hand_on_each_spell() {
    let mut g = game2();
    put(&mut g, 0, "Mindmoil");
    let shock = hand(&mut g, 0, "Shock");
    let kept: Vec<ObjId> = (0..2).map(|_| hand(&mut g, 0, "Shock")).collect();
    let h = hand_len(&g, 0);
    cast_with(&mut g, shock, want(vec![face(1)]));
    assert_eq!(hand_len(&g, 0), h - 1);
    for k in kept {
        assert_eq!(zone(&g, k), Zone::Library);
    }
}

#[test]
fn saber_ants_may_make_insects_for_the_damage() {
    let mut g = game2();
    let ants = put(&mut g, 0, "Saber Ants");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![at(ants), Action::Yes]));
    let insects = tokens(&g, 0, "Insect");
    assert_eq!(insects.len(), 2);
    assert_eq!(colors(&g, insects[0]), [false, false, false, false, true]);
    assert_eq!(pt(&g, insects[0]), (1, 1));
}

#[test]
fn farfinder_may_fetch_a_basic_to_hand() {
    let mut g = game2();
    let fox = hand(&mut g, 0, "Farfinder");
    let h = hand_len(&g, 0);
    cast_with(&mut g, fox, yes_or_first);
    assert_eq!(hand_len(&g, 0), h);
    let mut g = game2();
    let fox = hand(&mut g, 0, "Farfinder");
    let h = hand_len(&g, 0);
    cast_with(&mut g, fox, no_or_first);
    assert_eq!(hand_len(&g, 0), h - 1);
}

#[test]
fn march_of_the_returned_returns_two_creature_cards() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Serra Angel");
    let march = hand(&mut g, 0, "March of the Returned");
    cast_with(&mut g, march, want(vec![at(a), at(b)]));
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Hand, Zone::Hand));
}

#[test]
fn knight_of_dusks_shadow_stops_opponents_gaining_life() {
    let mut g = game2();
    let knight = put(&mut g, 0, "Knight of Dusk's Shadow");
    act(&mut g, Action::Activate(knight, 0));
    settle(&mut g);
    assert_eq!(pt(&g, knight), (3, 3));
    let potion = put(&mut g, 1, "Potion of Healing");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::Activate(potion, 0));
    settle(&mut g);
    assert_eq!(life(&g)[1], 40);
}

#[test]
fn inescapable_blaze_is_uncounterable_and_deals_six() {
    let mut g = game2();
    let blaze = hand(&mut g, 0, "Inescapable Blaze");
    assert!(g.def_of(blaze).uncounterable);
    cast_with(&mut g, blaze, want(vec![face(1)]));
    assert_eq!(life(&g), vec![40, 34]);
}

#[test]
fn howling_banshee_drains_every_player() {
    let mut g = multi(4);
    let banshee = hand(&mut g, 0, "Howling Banshee");
    cast_with(&mut g, banshee, first);
    assert_eq!(life(&g), vec![37, 37, 37, 37]);
}

#[test]
fn cinder_hellion_hits_a_far_opponent() {
    let mut g = multi(4);
    let hellion = hand(&mut g, 0, "Cinder Hellion");
    cast_with(&mut g, hellion, |g| {
        assert!(!can(g, face(0)), "an opponent");
        want(vec![Action::Mode(0), face(2)])(g)
    });
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn wee_dragonauts_grows_on_instants_and_sorceries() {
    let mut g = game2();
    let d = put(&mut g, 0, "Wee Dragonauts");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![face(1)]));
    assert_eq!(pt(&g, d), (3, 3));
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(pt(&g, d), (3, 3), "not a creature spell");
}

#[test]
fn kill_shot_needs_an_attacking_creature() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let shot = hand(&mut g, 0, "Kill Shot");
    assert!(!can_cast(&g, shot), "no attacker");
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    cast_with(&mut g, shot, want(vec![at(bears)]));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

#[test]
fn voyages_end_bounces_and_scries() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let v = hand(&mut g, 0, "Voyage's End");
    let mut scried = false;
    cast_with(&mut g, v, |g| {
        scried |= is_scry(g);
        want(vec![at(bears)])(g)
    });
    assert!(scried);
    assert_eq!(zone(&g, bears), Zone::Hand);
}

#[test]
fn chaos_maw_hits_every_other_creature_for_three() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let maw = hand(&mut g, 0, "Chaos Maw");
    cast_with(&mut g, maw, first);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(g.obj(angel).damage, 3);
    assert_eq!(zone(&g, maw), Zone::Battlefield);
    assert_eq!(g.obj(maw).damage, 0);
}

#[test]
fn panicked_altisaur_pings_each_opponent() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Panicked Altisaur");
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
}

#[test]
fn onyx_goblet_drains_a_far_player() {
    let mut g = multi(4);
    let goblet = put(&mut g, 0, "Onyx Goblet");
    act(&mut g, Action::Activate(goblet, 0));
    run(&mut g, want(vec![face(2)]));
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

#[test]
fn thallid_soothsayer_sacrifices_for_a_card() {
    let mut g = game2();
    let t = put(&mut g, 0, "Thallid Soothsayer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    let sac = Action::ActivateWith(t, 0, bears);
    let a = if can(&g, sac) { sac } else { Action::Activate(t, 0) };
    act(&mut g, a);
    run(&mut g, want(vec![at(bears), Action::Pick(bears)]));
    assert_eq!(hand_len(&g, 0), h + 1);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

#[test]
fn elturgard_ranger_makes_a_green_wolf() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Elturgard Ranger");
    cast_with(&mut g, r, first);
    let w = tokens(&g, 0, "Wolf");
    assert_eq!(w.len(), 1);
    assert_eq!(pt(&g, w[0]), (2, 2));
    assert_eq!(colors(&g, w[0]), [false, false, false, false, true]);
}

#[test]
fn bookwurm_gains_draws_and_goes_third_from_top() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Bookwurm");
    let h = hand_len(&g, 0);
    cast_with(&mut g, w, first);
    assert_eq!((life(&g)[0], hand_len(&g, 0)), (43, h));
    let mut g = game2();
    let w = graveyard(&mut g, 0, "Bookwurm");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(zone(&g, w), Zone::Library);
    let lib = &g.players[0].library;
    assert_eq!(lib[lib.len() - 3], w, "third from the top");
}

#[test]
fn boros_elite_grows_with_battalion() {
    let mut g = game2();
    let elite = put(&mut g, 0, "Boros Elite");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[elite, a, b], 1, first);
    assert_eq!(pt(&g, elite), (3, 3));
    let mut g = game2();
    let elite = put(&mut g, 0, "Boros Elite");
    let a = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[elite, a], 1, first);
    assert_eq!(pt(&g, elite), (1, 1));
}

#[test]
fn white_dragon_taps_and_freezes() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let dragon = hand(&mut g, 0, "White Dragon");
    cast_with(&mut g, dragon, want(vec![at(bears)]));
    assert!(g.obj(bears).tapped);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(bears).tapped, "doesn't untap");
}

#[test]
fn windbrisk_raptor_gives_attackers_lifelink() {
    let mut g = game2();
    put(&mut g, 0, "Windbrisk Raptor");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.keywords(bears).has(Keywords::LIFELINK));
    attack(&mut g, &[bears], 1, first);
    assert!(g.keywords(bears).has(Keywords::LIFELINK));
}

#[test]
fn ironroot_warlord_counts_creatures_and_makes_soldiers() {
    let mut g = game2();
    let w = put(&mut g, 0, "Ironroot Warlord");
    put(&mut g, 0, "Grizzly Bears");
    assert_eq!(pt(&g, w), (2, 5));
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 1);
    assert_eq!(colors(&g, s[0]), [true, false, false, false, false]);
    assert_eq!(pt(&g, w), (3, 5));
}

#[test]
fn ondu_champion_rallies_trample() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Ondu Champion");
    cast_with(&mut g, c, first);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn moonveil_dragon_pumps_the_team() {
    let mut g = game2();
    let dragon = put(&mut g, 0, "Moonveil Dragon");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(dragon, 0));
    settle(&mut g);
    assert_eq!(
        (pt(&g, bears), pt(&g, dragon), pt(&g, theirs)),
        ((3, 2), (6, 5), (2, 2))
    );
}

#[test]
fn steadfast_unicorn_only_on_your_turn() {
    let mut g = game2();
    let u = put(&mut g, 0, "Steadfast Unicorn");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(u, 0));
    settle(&mut g);
    assert_eq!(pt(&g, bears), (3, 3));
    assert!(g.keywords(bears).has(Keywords::VIGILANCE));
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert!(!can(&g, Action::Activate(u, 0)), "not your turn");
}

#[test]
fn siegehorn_ceratops_grows_when_damaged() {
    let mut g = game2();
    let c = put(&mut g, 0, "Siegehorn Ceratops");
    let pinger = hand(&mut g, 0, "Raging Swordtooth");
    cast_with(&mut g, pinger, first);
    assert_eq!(g.obj(c).counters, 2);
    assert_eq!(pt(&g, c), (4, 4));
}

#[test]
fn ninja_of_the_new_moon_has_ninjutsu() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ninja = hand(&mut g, 0, "Ninja of the New Moon");
    attack(&mut g, &[bears], 1, first);
    let swap = Action::ActivateWith(ninja, 0, bears);
    advance(&mut g, |g| can(g, swap));
    act(&mut g, swap);
    to_main2(&mut g, first);
    assert_eq!(
        (zone(&g, bears), zone(&g, ninja)),
        (Zone::Hand, Zone::Battlefield)
    );
    assert_eq!(life(&g)[1], 34);
}

#[test]
fn devils_playground_makes_four_pinging_devils() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Devils' Playground");
    cast_with(&mut g, p, first);
    let devils = tokens(&g, 0, "Devil");
    assert_eq!(devils.len(), 4);
    assert_eq!(colors(&g, devils[0]), [false, false, false, true, false]);
}

#[test]
fn glitterfang_returns_at_each_end_step() {
    let mut g = game2();
    let f = put(&mut g, 0, "Glitterfang");
    end_step(&mut g, first);
    assert_eq!(zone(&g, f), Zone::Hand);
    let mut g = game2();
    let f = put(&mut g, 1, "Glitterfang");
    end_step(&mut g, first);
    assert_eq!(zone(&g, f), Zone::Hand, "any end step");
}

/// Player `q` blocks `attacker` with `blocker`, then the game goes to player 0's second main phase.
fn block_and_finish(g: &mut Game, blocker: ObjId, attacker: ObjId) {
    advance(g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(g, Action::Block { blocker, attacker });
    act(g, Action::FinishBlocks);
    to_main2(g, first);
}

#[test]
fn leering_emblem_pumps_on_each_spell() {
    let mut g = game2();
    let emblem = put(&mut g, 0, "Leering Emblem");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(emblem, 0));
    run(&mut g, want(vec![at(bears)]));
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![face(1)]));
    assert_eq!(pt(&g, bears), (4, 4));
}

#[test]
fn drake_umbra_gives_flying_and_umbra_armor() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let umbra = hand(&mut g, 0, "Drake Umbra");
    cast_with(&mut g, umbra, want(vec![at(bears)]));
    assert_eq!(pt(&g, bears), (5, 5));
    assert!(g.keywords(bears).has(Keywords::FLYING));
    let blade = hand(&mut g, 0, "Doom Blade");
    cast_with(&mut g, blade, want(vec![at(bears)]));
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(zone(&g, umbra), Zone::Graveyard);
}

#[test]
fn akki_war_paint_pumps_a_creature_and_can_enchant_an_artifact() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let paint = hand(&mut g, 0, "Akki War Paint");
    let mut seen = vec![];
    cast_with(&mut g, paint, |g| {
        seen.extend(object_targets(g));
        want(vec![at(bears)])(g)
    });
    assert!(seen.contains(&ring));
    assert_eq!(pt(&g, bears), (4, 3));
}

#[test]
fn sculpted_perfection_incubates_and_pumps_phyrexians() {
    let mut g = game2();
    let sp = hand(&mut g, 0, "Sculpted Perfection");
    let before: Vec<ObjId> = g.permanents(0).collect();
    cast_with(&mut g, sp, first);
    let incubator: Vec<ObjId> = g
        .permanents(0)
        .filter(|x| !before.contains(x) && g.is_token(*x))
        .collect();
    assert_eq!(incubator.len(), 1);
    let i = incubator[0];
    assert_eq!(g.obj(i).counters, 2);
    act(&mut g, Action::Activate(i, 0));
    settle(&mut g);
    assert!(g.types_of(i).creature);
    assert_eq!(pt(&g, i), (3, 3));
}

#[test]
fn disruptive_student_taxes_a_spell() {
    let mut g = game2();
    let student = put(&mut g, 0, "Disruptive Student");
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = want(vec![face(1)])(&g);
        act(&mut g, a);
    }
    act(&mut g, Action::Activate(student, 0));
    run(&mut g, want(vec![at(shock), Action::No]));
    assert_eq!(life(&g)[1], 40, "countered");
    assert_eq!(zone(&g, shock), Zone::Graveyard);
}

#[test]
fn careening_mine_cart_makes_a_treasure_when_it_attacks() {
    let mut g = game2();
    let cart = put(&mut g, 0, "Careening Mine Cart");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(cart, 0, bears));
    settle(&mut g);
    assert!(g.types_of(cart).creature);
    attack(&mut g, &[cart], 1, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn eternal_of_harsh_truths_draws_unblocked_and_afflicts_the_blocker() {
    let mut g = game2();
    let e = put(&mut g, 0, "Eternal of Harsh Truths");
    let h = hand_len(&g, 0);
    attack(&mut g, &[e], 1, first);
    to_main2(&mut g, first);
    assert_eq!(hand_len(&g, 0), h + 1);
    let mut g = multi(4);
    let e = put(&mut g, 0, "Eternal of Harsh Truths");
    let blocker = put(&mut g, 2, "Grizzly Bears");
    let h = hand_len(&g, 0);
    attack(&mut g, &[e], 2, first);
    block_and_finish(&mut g, blocker, e);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(hand_len(&g, 0), h, "blocked");
}

#[test]
fn turntimber_grove_enters_tapped_and_pumps() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let grove = hand(&mut g, 0, "Turntimber Grove");
    act(&mut g, Action::PlayLand(grove));
    run(&mut g, want(vec![at(bears)]));
    assert!(g.obj(grove).tapped);
    assert_eq!(pt(&g, bears), (3, 3));
}

#[test]
fn overwhelmed_apprentice_mills_each_opponent_two_then_scries() {
    let mut g = multi(4);
    let a = hand(&mut g, 0, "Overwhelmed Apprentice");
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    let mut scried = false;
    cast_with(&mut g, a, |g| {
        scried |= is_scry(g);
        first(g)
    });
    assert!(scried);
    let after: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    assert_eq!(after, vec![libs[0], libs[1] - 2, libs[2] - 2, libs[3] - 2]);
}

#[test]
fn elvish_archivist_triggers_once_each_turn_for_each_kind() {
    let mut g = game2();
    let a = put(&mut g, 0, "Elvish Archivist");
    for _ in 0..2 {
        let ring = hand(&mut g, 0, "Sol Ring");
        cast_with(&mut g, ring, first);
    }
    assert_eq!(g.obj(a).counters, 2);
    let groves: Vec<ObjId> = (0..2).map(|_| hand(&mut g, 0, "Sterling Grove")).collect();
    let h = hand_len(&g, 0);
    cast_with(&mut g, groves[0], first);
    assert_eq!(hand_len(&g, 0), h, "drew one");
    cast_with(&mut g, groves[1], first);
    assert_eq!(hand_len(&g, 0), h - 1, "once each turn");
}

#[test]
fn hobgoblin_captain_gets_first_strike_with_pack_tactics() {
    let mut g = game2();
    let c = put(&mut g, 0, "Hobgoblin Captain");
    let angel = put(&mut g, 0, "Serra Angel");
    attack(&mut g, &[c, angel], 1, first);
    assert!(g.keywords(c).has(Keywords::FIRST_STRIKE));
    let mut g = game2();
    let c = put(&mut g, 0, "Hobgoblin Captain");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[c, bears], 1, first);
    assert!(!g.keywords(c).has(Keywords::FIRST_STRIKE), "power 5");
}

#[test]
fn odrics_outrider_counts_deaths() {
    let mut g = game2();
    let o = put(&mut g, 0, "Odric's Outrider");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, want(vec![at(bears), at(o)]));
    assert_eq!(g.obj(o).counters, 1);
}

#[test]
fn reckless_rage_hits_theirs_for_four_and_yours_for_two() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Serra Angel");
    let mine = put(&mut g, 0, "Serra Angel");
    let rage = hand(&mut g, 0, "Reckless Rage");
    let mut first_slot = None;
    cast_with(&mut g, rage, |g| {
        if first_slot.is_none() {
            first_slot = Some(object_targets(g));
        }
        want(vec![at(theirs), at(mine)])(g)
    });
    assert!(!first_slot.unwrap().contains(&mine));
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(g.obj(mine).damage, 2);
}

#[test]
fn goblin_lore_draws_four_and_discards_three() {
    let mut g = game2();
    let lore = hand(&mut g, 0, "Goblin Lore");
    let h = hand_len(&g, 0);
    let gy = g.players[0].graveyard.len();
    cast_with(&mut g, lore, first);
    assert_eq!(hand_len(&g, 0), h - 1 + 4 - 3);
    assert_eq!(
        g.players[0].graveyard.len(),
        gy + 4,
        "three discards and the spell"
    );
}
