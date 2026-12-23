//! Cards push 3, 4-player sweep X4: the Mac lanes' (L2-L16) player-dependent cards at 4 seats, each
//! aimed at seat 2, who isn't next to seat 0. Helpers copied from tests/w3_l4.rs.

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A 4-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land, each attacker choosing whom it attacks.
fn multi4() -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..4).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..4).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..4 {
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
    g.multi_combat = true;
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// A Grizzly Bears for each seat.
fn bears(g: &mut Game) -> Vec<ObjId> {
    (0..4).map(|p| put(g, p, "Grizzly Bears")).collect()
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    g.players.iter().take(4).map(|p| p.life).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    g.players.iter().take(4).map(|p| p.hand.len()).collect()
}

fn libraries(g: &Game) -> Vec<usize> {
    g.players.iter().take(4).map(|p| p.library.len()).collect()
}

fn zones(g: &Game, ids: &[ObjId]) -> Vec<Zone> {
    ids.iter().map(|&x| g.obj(x).zone).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

/// How many tokens named `name` each seat controls.
fn token_counts(g: &Game, name: &str) -> Vec<usize> {
    (0..4).map(|p| tokens(g, p, name).len()).collect()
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

/// The first of `want` that's legal now (else the first legal action).
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    prefer(want.into_iter().map(Action::Target).collect())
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => g.legal_actions()[0],
    };
    act(g, a);
}

/// Steps until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?} {:?}", g.pending, g.decision);
        step(g);
    }
}

/// Player 0 attacks seat 2 with `a`; the attack triggers wait for answers.
fn declare_at_2(g: &mut Game, a: ObjId) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(g, Action::AttackPlayer(a, 2));
    act(g, Action::FinishAttacks);
}

/// Player 0 attacks seat 2 with `a`, unblocked, through to the second main phase.
fn hit_2(g: &mut Game, a: ObjId) {
    declare_at_2(g, a);
    advance(g, |g| g.step == Step::Main2);
}

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

const BF: Zone = Zone::Battlefield;
const GY: Zone = Zone::Graveyard;

#[test]
fn path_to_the_world_tree_drains_seat_2_and_burns_seat_3s_creature() {
    let mut g = multi4();
    let p = hand(&mut g, 0, "Path to the World Tree");
    cast_with(&mut g, p, prefer(vec![Action::Yes]));
    let b = bears(&mut g);
    let h = hands(&g);
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, pick(vec![Target::Player(2), Target::Object(b[3])]));
    assert_eq!(life(&g), [42, 40, 38, 40]);
    assert_eq!(hands(&g), [h[0] + 2, h[1], h[2], h[3]]);
    assert_eq!(zones(&g, &b), [BF, BF, BF, GY]);
    assert_eq!(token_counts(&g, "Bear"), [1, 0, 0, 0]);
    assert_eq!(g.obj(p).zone, GY);
}

#[test]
fn requisition_raid_grows_only_seat_2s_creatures() {
    let mut g = multi4();
    let b = bears(&mut g);
    let second = put(&mut g, 2, "Grizzly Bears");
    let ring = put(&mut g, 3, "Sol Ring");
    let ench = put(&mut g, 1, "Mass Hysteria");
    let c = hand(&mut g, 0, "Requisition Raid");
    act(&mut g, Action::CastModal(c, 6)); // all three modes
    run(
        &mut g,
        pick(vec![
            Target::Object(ring),
            Target::Object(ench),
            Target::Player(2),
        ]),
    );
    assert_eq!(zones(&g, &[ring, ench]), [GY, GY]);
    let counters: Vec<i32> = b.iter().map(|&x| g.power(x) - 2).collect();
    assert_eq!(counters, [0, 0, 1, 0]);
    assert_eq!((g.power(second), g.toughness(second)), (3, 3));
}

#[test]
fn armistice_gives_the_life_to_seat_2() {
    let mut g = multi4();
    let a = put(&mut g, 0, "Armistice");
    let h = hands(&g);
    act(&mut g, Action::Activate(a, 0));
    assert!(
        !g.legal_actions().contains(&Action::Target(Target::Player(0))),
        "an opponent"
    );
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), [40, 40, 43, 40]);
    assert_eq!(hands(&g), [h[0] + 1, h[1], h[2], h[3]]);
}

#[test]
fn faith_of_the_devoted_drains_all_three_opponents_and_gains_two_once() {
    let mut g = multi4();
    put(&mut g, 0, "Faith of the Devoted");
    let v = hand(&mut g, 0, "Void Beckoner");
    act(&mut g, Action::Activate(v, 0));
    run(&mut g, prefer(vec![Action::Yes]));
    assert_eq!(life(&g), [42, 38, 38, 38]);
}

#[test]
fn the_wasp_taps_only_a_creature_of_the_seat_it_attacks() {
    let mut g = multi4();
    let b = bears(&mut g);
    let w = put(&mut g, 0, "The Wasp, Winsome Avenger");
    declare_at_2(&mut g, w);
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        offered.extend(object_targets(g));
        g.legal_actions()[0]
    });
    assert_eq!(offered, [b[2]], "only the defending player's creature");
    let tapped: Vec<bool> = b.iter().map(|&x| g.obj(x).tapped).collect();
    assert_eq!(tapped, [false, false, true, false]);
}

#[test]
fn the_balrog_of_moria_exiles_up_to_one_creature_of_each_opponent() {
    // Every opponent, then seat 2 alone.
    for all in [true, false] {
        let mut g = multi4();
        let balrog = put(&mut g, 0, "The Balrog of Moria");
        let b = bears(&mut g);
        let second = put(&mut g, 2, "Grizzly Bears");
        let ig = hand(&mut g, 0, "Infernal Grasp");
        let mut want = vec![
            Action::Target(Target::Object(balrog)),
            Action::Yes,
            Action::Target(Target::Object(b[2])),
        ];
        if all {
            want.extend([second, b[3], b[1]].map(|x| Action::Target(Target::Object(x))));
        }
        want.push(Action::No);
        cast_with(&mut g, ig, prefer(want));
        assert_eq!(g.obj(balrog).zone, Zone::Exile);
        let other = if all { Zone::Exile } else { BF };
        assert_eq!(zones(&g, &b), [BF, other, Zone::Exile, other]);
        assert_eq!(g.obj(second).zone, BF, "one per opponent");
    }
}

#[test]
fn bladewing_hitting_seat_2_counts_only_your_graveyard() {
    let mut g = multi4();
    let w = put(&mut g, 0, "Bladewing, Deathless Tyrant");
    for p in [0, 0, 1, 2, 2, 2, 3] {
        graveyard(&mut g, p, "Grizzly Bears");
    }
    let power = g.power(w);
    hit_2(&mut g, w);
    assert_eq!(life(&g), [40, 40, 40 - power, 40]);
    assert_eq!(token_counts(&g, "Zombie Knight"), [2, 0, 0, 0]);
}

#[test]
fn wayfaring_temple_hitting_seat_2_populates_for_you() {
    let mut g = multi4();
    let t = put(&mut g, 0, "Wayfaring Temple");
    for p in 1..4 {
        put(&mut g, p, "Grizzly Bears");
    }
    let c = hand(&mut g, 0, "Sram's Expertise");
    cast_with(&mut g, c, prefer(vec![]));
    act(&mut g, Action::PassPriority); // no free spell
    assert_eq!((g.power(t), g.toughness(t)), (4, 4), "your creatures only");
    hit_2(&mut g, t);
    assert_eq!(life(&g), [40, 40, 36, 40]);
    assert_eq!(token_counts(&g, "Servo"), [4, 0, 0, 0]);
    assert_eq!(g.power(t), 5);
}

#[test]
fn jund_charm_exiles_only_seat_2s_graveyard() {
    let mut g = multi4();
    let mut cards = Vec::new();
    for p in [0, 1, 2, 2, 3] {
        cards.push(graveyard(&mut g, p, "Grizzly Bears"));
    }
    let c = hand(&mut g, 0, "Jund Charm");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(zones(&g, &cards), [GY, GY, Zone::Exile, Zone::Exile, GY]);
}

#[test]
fn sergeant_john_benton_draws_for_you_and_seat_2() {
    let mut g = multi4();
    let s = put(&mut g, 0, "Sergeant John Benton");
    let h = hands(&g);
    hit_2(&mut g, s);
    assert_eq!(life(&g), [40, 40, 38, 40]);
    assert_eq!(hands(&g), [h[0] + 2, h[1], h[2] + 2, h[3]]);
}

#[test]
fn necron_deathmark_mills_seat_2_and_destroys_seat_3s_creature() {
    let mut g = multi4();
    let b = bears(&mut g);
    let l = libraries(&g);
    let c = hand(&mut g, 0, "Necron Deathmark");
    cast_with(&mut g, c, pick(vec![Target::Player(2), Target::Object(b[3])]));
    assert_eq!(libraries(&g), [l[0], l[1], l[2] - 3, l[3]]);
    assert_eq!(g.players[2].graveyard.len(), 3);
    assert_eq!(zones(&g, &b), [BF, BF, BF, GY]);
}

#[test]
fn creosote_heath_pings_seat_2() {
    let mut g = multi4();
    let l = hand(&mut g, 0, "Creosote Heath");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert!(g.obj(l).tapped);
    assert_eq!(life(&g), [40, 40, 39, 40]);
}

#[test]
fn retreat_to_hagra_drains_all_three_opponents_and_gains_one_once() {
    let mut g = multi4();
    put(&mut g, 0, "Retreat to Hagra");
    let l = hand(&mut g, 0, "Swamp");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, prefer(vec![Action::Mode(1)]));
    assert_eq!(life(&g), [41, 39, 39, 39]);
}

#[test]
fn shalai_and_hallar_burns_seat_2() {
    let mut g = multi4();
    put(&mut g, 0, "Shalai and Hallar");
    let k = hand(&mut g, 0, "Knight of Autumn");
    cast_with(
        &mut g,
        k,
        prefer(vec![Action::Mode(0), Action::Target(Target::Player(2))]),
    );
    assert_eq!(g.obj(k).counters, 2);
    assert_eq!(life(&g), [40, 40, 38, 40]);
}

#[test]
fn demon_of_wailing_agonies_makes_seat_2_choose_a_sacrifice() {
    let mut g = multi4();
    let d = put(&mut g, 0, "Demon of Wailing Agonies");
    let b = bears(&mut g);
    let second = put(&mut g, 2, "Grizzly Bears");
    let bello = g.commanders[0].expect("a commander");
    cast_with(&mut g, bello, prefer(vec![]));
    assert_eq!(g.power(d), 6);
    declare_at_2(&mut g, d);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(2), "the damaged player chooses");
    let l = g.legal_actions();
    assert_eq!(l.len(), 2);
    assert!(l.contains(&Action::Pick(b[2])) && l.contains(&Action::Pick(second)));
    act(&mut g, Action::Pick(second));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), [40, 40, 34, 40]);
    assert_eq!(zones(&g, &b), [BF; 4]);
    assert_eq!(g.obj(second).zone, GY);
}

#[test]
fn zeriam_hitting_seat_2_makes_you_a_griffin() {
    let mut g = multi4();
    let z = put(&mut g, 0, "Zeriam, Golden Wind");
    hit_2(&mut g, z);
    assert_eq!(life(&g), [40, 40, 37, 40]);
    assert_eq!(token_counts(&g, "Griffin"), [1, 0, 0, 0]);
    let t = tokens(&g, 0, "Griffin")[0];
    assert_eq!((g.power(t), g.toughness(t)), (2, 2));
    assert!(g.keywords(t).has(Keywords::FLYING));
}

#[test]
fn fiery_confluence_burns_every_opponent_and_every_creature() {
    // 1 to each creature twice and 2 to each opponent; then 2 to each opponent three times.
    for (mode, burn, creatures) in [(1, 2, GY), (6, 6, BF)] {
        let mut g = multi4();
        let b = bears(&mut g);
        let c = hand(&mut g, 0, "Fiery Confluence");
        act(&mut g, Action::CastModal(c, mode));
        run(&mut g, prefer(vec![]));
        assert_eq!(life(&g), [40, 40 - burn, 40 - burn, 40 - burn]);
        assert_eq!(zones(&g, &b), [creatures; 4]);
    }
}

#[test]
fn wrexial_hitting_seat_2_casts_only_from_seat_2s_graveyard() {
    let mut g = multi4();
    let w = put(&mut g, 0, "Wrexial, the Risen Deep");
    let bolts: Vec<ObjId> = (0..4).map(|p| graveyard(&mut g, p, "Lightning Bolt")).collect();
    graveyard(&mut g, 2, "Grizzly Bears");
    declare_at_2(&mut g, w);
    let mut offered = Vec::new();
    let mut guard = 0;
    while g.pending != Pending::FreeCast(0) {
        guard += 1;
        assert!(guard < 500, "no free cast at {:?} {:?}", g.pending, g.decision);
        offered.extend(object_targets(&g));
        step(&mut g);
    }
    assert_eq!(
        offered,
        [bolts[2]],
        "an instant in the damaged player's graveyard"
    );
    act(&mut g, Action::Cast(bolts[2]));
    run(&mut g, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), [40, 40, 35, 37]);
    assert_eq!(zones(&g, &bolts), [GY, GY, Zone::Exile, GY]);
}

#[test]
fn mass_mutiny_takes_up_to_one_creature_from_each_opponent_until_end_of_turn() {
    // Every opponent, then seat 2 alone.
    for all in [true, false] {
        let mut g = multi4();
        let b = bears(&mut g);
        let second = put(&mut g, 2, "Grizzly Bears");
        for &x in &b[1..] {
            g.objects[x.0 as usize].tapped = true;
        }
        let c = hand(&mut g, 0, "Mass Mutiny");
        let mut want = vec![Action::Target(Target::Object(b[2]))];
        if all {
            want.extend([second, b[3], b[1]].map(|x| Action::Target(Target::Object(x))));
        }
        want.push(Action::No);
        cast_with(&mut g, c, prefer(want));
        for (p, &x) in b.iter().enumerate().skip(1) {
            let taken = all || p == 2;
            assert_eq!(g.obj(x).controller, if taken { 0 } else { p }, "seat {p}");
            assert_eq!(g.obj(x).tapped, !taken, "seat {p}");
            assert_eq!(g.keywords(x).has(Keywords::HASTE), taken, "seat {p}");
        }
        assert_eq!(g.obj(second).controller, 2, "one per opponent");
        advance(&mut g, |g| {
            g.step == Step::Upkeep && g.pending == Pending::Priority(1)
        });
        for (p, &x) in b.iter().enumerate().skip(1) {
            assert_eq!(g.obj(x).controller, p, "back at end of turn");
            assert!(!g.keywords(x).has(Keywords::HASTE));
        }
    }
}
