//! Cards push 5, lane N. Scripts in src/scripts/w5_n.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => first(g),
    };
    act(g, a);
}

/// Steps until attackers are declared, then declares `attackers` at seat 1; the attack triggers wait.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        let action = if g.multi_combat {
            Action::AttackPlayer(a, 1)
        } else {
            Action::Attack(a)
        };
        act(g, action);
    }
    act(g, Action::FinishAttacks);
}

/// Attacks seat 1 with `attackers`, unblocked, through combat, with the first legal answers.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    declare(g, attackers);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat, with the first legal answers.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::AttackPlayer(a, q));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Puts a card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Player 0 casts Lightning Bolt at seat `q` and holds priority with it on the stack.
fn bolt_at(g: &mut Game, q: usize) -> ObjId {
    let b = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(b));
    act(g, Action::Target(Target::Player(q)));
    b
}

/// Seat `q` blocks `attacker` with `blocker` (seat 0 attacks seat 1 with `attacker` first).
fn block_with(g: &mut Game, attacker: ObjId, blocker: ObjId) {
    declare(g, &[attacker]);
    settle(g);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        step(g);
    }
    act(g, Action::Block { blocker, attacker });
    act(g, Action::FinishBlocks);
    while g.step != Step::Main2 {
        step(g);
    }
}

#[test]
fn every_lane_w5_n_card_is_supported() {
    // Parked:
    // Temporal Fissure: [needs:copy] storm copies keep the original's target; each copy must choose its own permanent.
    for name in bolt_cards::scripts::W5_N_SCRIPTED {
        supported(name);
    }
}

#[test]
fn llanowar_scout_puts_a_land_from_hand() {
    let mut g = game2();
    let scout = put(&mut g, 0, "Llanowar Scout");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(scout, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(land)) {
            Action::Pick(land)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(land).zone, Zone::Battlefield);
    assert!(g.obj(scout).tapped);
}

#[test]
fn ironpaw_aspirant_counters_a_creature() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Ironpaw Aspirant");
    cast_with(&mut g, a, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
}

#[test]
fn rendclaw_trow_withers_its_blocker_and_persists() {
    let mut g = game2();
    let trow = put(&mut g, 0, "Rendclaw Trow");
    let angel = put(&mut g, 1, "Serra Angel");
    block_with(&mut g, trow, angel);
    assert_eq!(g.obj(angel).counters, -2, "wither: -1/-1 counters, not damage");
    assert_eq!(g.obj(angel).damage, 0);
    let back = named(&g, 0, "Rendclaw Trow");
    assert_eq!(back.len(), 1, "persist returned it");
    assert_eq!(g.obj(back[0]).counters, -1);
    assert_eq!(g.power(back[0]), 1);
}

#[test]
fn illusionists_stratagem_blinks_two_and_draws() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Cloudkin Seer");
    let st = hand(&mut g, 0, "Illusionist's Stratagem");
    let before = hand_len(&g, 0);
    let zcc = g.obj(a).zcc;
    cast_with(&mut g, st, pick(vec![Target::Object(a), Target::Object(b)]));
    assert!(g.obj(a).zcc > zcc, "it left and came back");
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
    assert_eq!(named(&g, 0, "Cloudkin Seer").len(), 1);
    // The spell's draw plus Cloudkin Seer's enters draw, minus the spell.
    assert_eq!(hand_len(&g, 0), before - 1 + 2);
}

#[test]
fn light_of_hope_each_mode() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Light of Hope");
    act(&mut g, Action::CastModal(l, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 44);
    let ench = put(&mut g, 1, "Contemplation");
    let l = hand(&mut g, 0, "Light of Hope");
    act(&mut g, Action::CastModal(l, 1));
    run(&mut g, pick(vec![Target::Object(ench)]));
    assert_eq!(g.obj(ench).zone, Zone::Graveyard);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let l = hand(&mut g, 0, "Light of Hope");
    act(&mut g, Action::CastModal(l, 2));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
}

#[test]
fn dragon_hatchling_firebreathes() {
    let mut g = game2();
    let h = put(&mut g, 0, "Dragon Hatchling");
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    assert_eq!(g.power(h), 2);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(h), 0);
}

#[test]
fn clash_of_wills_counters_unless_x_is_paid() {
    let mut g = game_n(4);
    // Seat 0's Bolt at seat 2; seat 0 then taps out on the counter so it can't pay.
    let b = bolt_at(&mut g, 2);
    let c = hand(&mut g, 0, "Clash of Wills");
    act(&mut g, Action::CastX(c, 20));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(b))) {
            Action::Target(Target::Object(b))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 40, 40], "countered");
}

#[test]
fn cloudkin_seer_draws_on_entering() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cloudkin Seer");
    let before = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), before);
    assert!(g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn fear_of_surveillance_surveils_on_attack() {
    let mut g = game2();
    let f = put(&mut g, 0, "Fear of Surveillance");
    let top = on_top(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[f]);
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(top).zone, Zone::Graveyard);
}

#[test]
fn basilica_guards_extorts_every_opponent() {
    let mut g = game_n(4);
    put(&mut g, 0, "Basilica Guards");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, yes_or_first);
    assert_eq!(life(&g), vec![43, 39, 39, 39]);
}

#[test]
fn soured_springs_enters_tapped_and_pings_a_far_opponent() {
    let mut g = game_n(4);
    let land = hand(&mut g, 0, "Soured Springs");
    act(&mut g, Action::PlayLand(land));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert!(g.obj(land).tapped);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

#[test]
fn battered_golem_stays_tapped_until_an_artifact_enters() {
    let mut g = game2();
    let golem = put(&mut g, 0, "Battered Golem");
    g.objects[golem.0 as usize].tapped = true;
    turn_of(&mut g, 4, 1);
    turn_of(&mut g, 5, 0);
    assert!(g.obj(golem).tapped, "doesn't untap");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, yes_or_first);
    assert!(!g.obj(golem).tapped);
}

#[test]
fn bloodbriar_grows_when_you_sacrifice() {
    let mut g = game2();
    let bb = put(&mut g, 0, "Bloodbriar");
    let fetch = put(&mut g, 0, "Evolving Wilds");
    act(&mut g, Action::Activate(fetch, 0));
    settle(&mut g);
    assert_eq!(g.obj(fetch).zone, Zone::Graveyard);
    assert_eq!(g.obj(bb).counters, 1);
}

#[test]
fn gurmag_angler_delves() {
    let mut g = game_with(2, 1);
    for _ in 0..6 {
        graveyard(&mut g, 0, "Plains");
    }
    let a = hand(&mut g, 0, "Gurmag Angler");
    assert!(
        g.legal_actions().contains(&Action::Cast(a)),
        "delve pays the {{6}}"
    );
    cast_with(&mut g, a, first);
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert!(g.players[0].graveyard.len() < 6);
}

#[test]
fn highland_weald_enters_tapped_for_red_or_green() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Highland Weald");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    let m = g.def_of(l).mana.unwrap();
    assert!(m.colors[3] && m.colors[4] && !m.colors[0]);
}

#[test]
fn primal_druid_fetches_a_basic_tapped_when_it_dies() {
    let mut g = game2();
    let d = put(&mut g, 0, "Primal Druid");
    let lands = g.permanents(0).count();
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(d))) {
            Action::Target(Target::Object(d))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(d).zone, Zone::Graveyard);
    let new: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .collect();
    assert_eq!(g.permanents(0).count(), lands, "druid gone, land in");
    assert!(!new.is_empty());
}

#[test]
fn warden_of_geometries_taps_for_colorless() {
    let mut g = game2();
    let w = put(&mut g, 0, "Warden of Geometries");
    assert!(g.def_of(w).mana.unwrap().colorless);
    assert!(g.keywords(w).has(Keywords::VIGILANCE));
}

#[test]
fn demon_of_catastrophes_needs_a_sacrifice() {
    let mut g = game2();
    let demon = hand(&mut g, 0, "Demon of Catastrophes");
    assert!(!g.legal_actions().contains(&Action::Cast(demon)), "no plain cast");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastWith(demon, bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(demon).zone, Zone::Battlefield);
}

#[test]
fn basal_thrull_sacrifices_for_two_black() {
    let mut g = game2();
    let t = put(&mut g, 0, "Basal Thrull");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
    let pool = &g.players[0].pool;
    assert_eq!(pool.len(), 2);
    assert!(pool.iter().all(|m| m.colors[2]));
}

#[test]
fn prizefight_fights_and_makes_a_treasure() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let p = hand(&mut g, 0, "Prizefight");
    cast_with(
        &mut g,
        p,
        pick(vec![Target::Object(mine), Target::Object(theirs)]),
    );
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).damage, 2);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn prey_upon_fights() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let p = hand(&mut g, 0, "Prey Upon");
    assert_eq!(object_targets_after_cast(&mut g, p), vec![mine]);
    run(&mut g, pick(vec![Target::Object(mine), Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

/// Casts `card` and returns the first slot's offered objects (still choosing).
fn object_targets_after_cast(g: &mut Game, card: ObjId) -> Vec<ObjId> {
    act(g, Action::Cast(card));
    object_targets(g)
}

#[test]
fn dusk_rose_reliquary_exiles_until_it_leaves() {
    let mut g = game2();
    let fodder = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let r = hand(&mut g, 0, "Dusk Rose Reliquary");
    assert!(
        !g.legal_actions().contains(&Action::Cast(r)),
        "needs the sacrifice"
    );
    act(&mut g, Action::CastWith(r, fodder));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    // Sacrifice the Reliquary: the Angel comes back.
    let dispute = hand(&mut g, 0, "Deadly Dispute");
    act(&mut g, Action::CastWith(dispute, r));
    settle(&mut g);
    assert_eq!(g.obj(r).zone, Zone::Graveyard);
    assert_eq!(named(&g, 1, "Serra Angel").len(), 1);
}

#[test]
fn territorial_scythecat_grows_on_landfall() {
    let mut g = game2();
    let c = put(&mut g, 0, "Territorial Scythecat");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!(g.obj(c).counters, 1);
    assert!(g.keywords(c).has(Keywords::TRAMPLE));
}

#[test]
fn blink_of_an_eye_bounces_and_draws_when_kicked() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let b = hand(&mut g, 0, "Blink of an Eye");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Cast(b));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(hand_len(&g, 0), before - 1, "unkicked: no draw");
    let angel = put(&mut g, 1, "Serra Angel");
    let b = hand(&mut g, 0, "Blink of an Eye");
    let before = hand_len(&g, 0);
    act(&mut g, Action::CastKicked(b));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Hand);
    assert_eq!(hand_len(&g, 0), before);
}

#[test]
fn samite_herbalist_gains_and_scries_when_tapped() {
    let mut g = game2();
    let h = put(&mut g, 0, "Samite Herbalist");
    declare(&mut g, &[h]);
    run(&mut g, yes_or_first);
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn witching_well_scries_then_sacrifices_for_two() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Witching Well");
    let top = on_top(&mut g, 0, "Grizzly Bears");
    let mut saw = false;
    act(&mut g, Action::Cast(w));
    run(&mut g, |g: &Game| {
        saw = true;
        no_or_first(g)
    });
    assert!(saw, "scry asked");
    assert_eq!(g.obj(top).zone, Zone::Library);
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(g.obj(w).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), before + 2);
}

#[test]
fn skewer_the_critics_spectacle_after_damage() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Skewer the Critics");
    assert!(
        !g.legal_actions().contains(&Action::CastAlternative(s)),
        "no spectacle yet"
    );
    let b = bolt_at(&mut g, 1);
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert!(g.legal_actions().contains(&Action::CastAlternative(s)));
    act(&mut g, Action::CastAlternative(s));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 34);
}

#[test]
fn scythe_leopard_pumps_on_landfall() {
    let mut g = game2();
    let c = put(&mut g, 0, "Scythe Leopard");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!(g.power(c), 2);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(c), 1);
}

#[test]
fn serras_blessing_gives_your_creatures_vigilance() {
    let mut g = game2();
    put(&mut g, 0, "Serra's Blessing");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(mine).has(Keywords::VIGILANCE));
    assert!(!g.keywords(theirs).has(Keywords::VIGILANCE));
}

#[test]
fn dimir_infiltrator_is_unblockable_and_transmutes() {
    let mut g = game2();
    let d = put(&mut g, 0, "Dimir Infiltrator");
    assert!(g.keywords(d).has(Keywords::UNBLOCKABLE));
    let card = hand(&mut g, 0, "Dimir Infiltrator");
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(card, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bears)) {
            Action::Pick(bears)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).zone, Zone::Hand);
}
