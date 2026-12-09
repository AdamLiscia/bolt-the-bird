//! Part 3, Mac lane PA: the missing cards of Adam's Marisi (NL 132). Engine pieces in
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

/// Answers targets with `t` when offered, else `pick_any`-style defaults.
fn targeting(ts: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        ts.iter()
            .copied()
            .find(|a| l.contains(a))
            .or_else(|| l.contains(&Action::Yes).then_some(Action::Yes))
            .unwrap_or(l[0])
    }
}

fn cast_resolve(g: &mut Game, name: &str, ts: Vec<Action>) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    run(g, targeting(ts));
    c
}

/// From player 0's first main phase: declares `attacks` (two players: `Attack`; more, under
/// multi_combat: `AttackPlayer`) and finishes.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &(c, q) in attacks {
        if g.n_players() == 2 {
            act(g, Action::Attack(c));
        } else {
            act(g, Action::AttackPlayer(c, q));
        }
    }
    act(g, Action::FinishAttacks);
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

#[test]
fn every_marisi_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_MARISI_SCRIPTED {
        supported(name);
    }
}

#[test]
fn ajani_distributes_counters_and_digs_for_a_creature() {
    let mut g = game2();
    let a = put(&mut g, 0, "Ajani, Mentor of Heroes");
    let lions = put(&mut g, 0, "Savannah Lions");
    act(&mut g, Action::Loyalty(a, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(lions))) {
            Action::Target(Target::Object(lions))
        } else if l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(lions).counters, 3);
    let mut g = game2();
    let a = put(&mut g, 0, "Ajani, Mentor of Heroes");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let angel = top(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Loyalty(a, 1));
    let mut offered_bolt = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(angel)) {
            offered_bolt |= l.contains(&Action::Pick(bolt));
            Action::Pick(angel)
        } else {
            l[0]
        }
    });
    assert!(!offered_bolt, "not an Aura, creature or planeswalker");
    assert_eq!(g.obj(angel).zone, Zone::Hand);
    assert_eq!(g.obj(bolt).zone, Zone::Library);
}

#[test]
fn baeloth_goads_smaller_opposing_creatures_and_profits_when_they_die() {
    let mut g = game2();
    let b = put(&mut g, 0, "Baeloth Barrityl, Entertainer"); // 2/5
    let lions = put(&mut g, 1, "Savannah Lions"); // 2/1
    let elf = put(&mut g, 1, "Llanowar Elves"); // 1/1
    let mine = put(&mut g, 0, "Llanowar Elves");
    assert!(!g.is_goaded(lions), "not less power");
    assert!(g.is_goaded(elf));
    assert!(!g.is_goaded(mine), "only opponents'");
    let _ = b;
    // The goaded Elves attack on their turn and die blocked: a Treasure.
    let blocker = put(&mut g, 0, "Serra Angel");
    g.start_turn(4, 1);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    assert!(
        !g.legal_actions().contains(&Action::FinishAttacks),
        "goaded: it must attack"
    );
    act(&mut g, Action::Attack(elf));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(0)));
    act(
        &mut g,
        Action::Block {
            blocker,
            attacker: elf,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure"), 1);
}

#[test]
fn bedlam_stops_all_blocks() {
    let mut g = game2();
    put(&mut g, 1, "Bedlam");
    let c = put(&mut g, 0, "Savannah Lions");
    put(&mut g, 1, "Serra Angel");
    attack(&mut g, &[(c, 1)]);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(1)) || g.step == Step::Main2
    });
    if matches!(g.pending, Pending::DeclareBlockers(1)) {
        assert!(!g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Block { .. })));
    }
}

#[test]
fn bothersome_quasit_goads_on_noncreature_spells_and_goaded_cant_block() {
    let mut g = game2();
    put(&mut g, 0, "Bothersome Quasit");
    let angel = put(&mut g, 1, "Serra Angel");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    run(
        &mut g,
        targeting(vec![
            Action::Target(Target::Player(1)),
            Action::Target(Target::Object(angel)),
        ]),
    );
    assert!(g.is_goaded(angel));
    let c = put(&mut g, 0, "Savannah Lions");
    attack(&mut g, &[(c, 1)]);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(1)) || g.step == Step::Main2
    });
    assert!(!g.legal_actions().contains(&Action::Block {
        blocker: angel,
        attacker: c
    }));
}

#[test]
fn gahiji_pumps_each_creature_attacking_your_opponents() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Gahiji, Honored One");
        let a = put(&mut g, 0, "Savannah Lions");
        let b = put(&mut g, 0, "Llanowar Elves");
        attack(&mut g, &[(a, 1), (b, n - 1)]);
        settle(&mut g);
        assert_eq!((g.power(a), g.power(b)), (4, 3), "{n} seats");
    }
    // Attacking Gahiji's controller: no pump.
    let mut g = game2();
    put(&mut g, 1, "Gahiji, Honored One");
    let a = put(&mut g, 0, "Savannah Lions");
    attack(&mut g, &[(a, 1)]);
    settle(&mut g);
    assert_eq!(g.power(a), 2);
}

#[test]
fn geode_rager_goads_the_target_players_creatures_on_landfall() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Geode Rager");
        let q = n - 1;
        let angel = put(&mut g, q, "Serra Angel");
        let other = (n > 2).then(|| put(&mut g, 1, "Serra Angel"));
        let land = hand(&mut g, 0, "Mountain");
        act(&mut g, Action::PlayLand(land));
        run(&mut g, targeting(vec![Action::Target(Target::Player(q))]));
        assert!(g.is_goaded(angel), "{n} seats");
        if let Some(o) = other {
            assert!(!g.is_goaded(o));
        }
    }
}

#[test]
fn kutzil_draws_only_for_pumped_hitters() {
    for pumped in [false, true] {
        let mut g = game2();
        put(&mut g, 0, "Kutzil, Malamet Exemplar");
        let c = put(&mut g, 0, "Savannah Lions");
        if pumped {
            g.objects[c.0 as usize].counters = 1;
        }
        let h = g.players[0].hand.len();
        attack(&mut g, &[(c, 1)]);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.players[0].hand.len(), h + pumped as usize);
    }
    // Opponents can't cast spells during your turn.
    let mut g = game2();
    put(&mut g, 0, "Kutzil, Malamet Exemplar");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    g.players[1].hand.retain(|&x| x == bolt);
    advance(&mut g, |g| g.pending == Pending::Priority(1));
    assert!(!g.legal_actions().contains(&Action::Cast(bolt)));
}

#[test]
fn mirri_limits_blockers_and_attackers() {
    // Attacking: the defending player blocks with one creature at most.
    let mut g = game2();
    let m = put(&mut g, 0, "Mirri, Weatherlight Duelist");
    let c = put(&mut g, 0, "Savannah Lions");
    let x = put(&mut g, 1, "Serra Angel");
    let y = put(&mut g, 1, "Llanowar Elves");
    attack(&mut g, &[(m, 1), (c, 1)]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(1)));
    act(
        &mut g,
        Action::Block {
            blocker: x,
            attacker: m,
        },
    );
    let l = g.legal_actions();
    assert!(
        !l.iter()
            .any(|a| matches!(a, Action::Block { blocker, .. } if *blocker == y)),
        "one blocker"
    );
    // Tapped Mirri: one attacker at you.
    let mut g = game2();
    let m = put(&mut g, 0, "Mirri, Weatherlight Duelist");
    g.objects[m.0 as usize].tapped = true;
    let a = put(&mut g, 1, "Savannah Lions");
    let b = put(&mut g, 1, "Llanowar Elves");
    g.start_turn(4, 1);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    assert!(g.legal_actions().contains(&Action::Attack(b)));
    act(&mut g, Action::Attack(a));
    assert!(
        !g.legal_actions().contains(&Action::Attack(b)),
        "no more than one"
    );
}

#[test]
fn mirri_at_four_seats_caps_only_attacks_at_her_controller() {
    let mut g = multi(4);
    let m = put(&mut g, 2, "Mirri, Weatherlight Duelist");
    g.objects[m.0 as usize].tapped = true;
    let a = put(&mut g, 0, "Savannah Lions");
    let b = put(&mut g, 0, "Llanowar Elves");
    let c = put(&mut g, 0, "Serra Angel");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::AttackPlayer(a, 2));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::AttackPlayer(b, 2)));
    assert!(l.contains(&Action::AttackPlayer(b, 1)) && l.contains(&Action::AttackPlayer(c, 3)));
}

#[test]
fn soltari_visionary_destroys_an_enchantment_of_the_damaged_player() {
    for n in [2, 4] {
        let mut g = multi(n);
        let v = put(&mut g, 0, "Soltari Visionary");
        let q = n - 1;
        let e = put(&mut g, q, "Bedlam");
        let other = (n > 2).then(|| put(&mut g, 1, "Bedlam"));
        attack(&mut g, &[(v, q)]);
        let mut saw_other = false;
        while g.step != Step::Main2 {
            let a = match g.pending {
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => {
                    let l = g.legal_actions();
                    if let Some(o) = other {
                        saw_other |= l.contains(&Action::Target(Target::Object(o)));
                    }
                    if l.contains(&Action::Target(Target::Object(e))) {
                        Action::Target(Target::Object(e))
                    } else {
                        l[0]
                    }
                }
            };
            act(&mut g, a);
        }
        assert_eq!(g.obj(e).zone, Zone::Graveyard, "{n} seats");
        assert!(!saw_other, "only that player's");
    }
}

/// Destroys `c` with a Hero's Downfall cast by player 0.
fn destroy(g: &mut Game, c: ObjId) {
    let d = hand(g, 0, "Hero's Downfall");
    act(g, Action::Cast(d));
    act(g, Action::Target(obj(c)));
    run(g, yes_or_first);
}

/// Player 0 attacks with Odric and `others` Savannah Lions, each at `at(i)` (Odric first); returns
/// (Odric, the Lions) once blockers are to be declared.
fn odric_attack(g: &mut Game, others: usize, at: impl Fn(usize) -> usize) -> (ObjId, Vec<ObjId>) {
    let odric = put(g, 0, "Odric, Master Tactician");
    let lions: Vec<ObjId> = (0..others).map(|_| put(g, 0, "Savannah Lions")).collect();
    let all: Vec<(ObjId, usize)> = std::iter::once(odric)
        .chain(lions.iter().copied())
        .enumerate()
        .map(|(i, c)| (c, at(i)))
        .collect();
    attack(g, &all);
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(_)) || g.step == Step::CombatDamage
    });
    (odric, lions)
}

#[test]
fn odric_with_three_others_lets_you_declare_the_blocks() {
    let mut g = game2();
    let elf = put(&mut g, 1, "Llanowar Elves");
    let angel = put(&mut g, 1, "Serra Angel");
    let (odric, lions) = odric_attack(&mut g, 3, |_| 1);
    assert_eq!(
        g.pending,
        Pending::DeclareBlockers(0),
        "Odric's controller declares"
    );
    assert_eq!(g.block_side(0), 1, "for the defending player's creatures");
    let l = g.legal_actions();
    assert!(l.contains(&Action::Block {
        blocker: elf,
        attacker: odric
    }));
    assert!(l.contains(&Action::FinishBlocks), "no blocks at all is a choice");
    // The elf chump-blocks Odric's first strike; the angel blocks a Lion.
    act(
        &mut g,
        Action::Block {
            blocker: elf,
            attacker: odric,
        },
    );
    act(
        &mut g,
        Action::Block {
            blocker: angel,
            attacker: lions[0],
        },
    );
    act(&mut g, Action::FinishBlocks);
    let c = g.combat.as_ref().unwrap();
    assert!(c.blocks.contains(&(elf, odric)) && c.blocks.contains(&(angel, lions[0])));
    advance(&mut g, |g| g.combat.is_none());
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    assert_eq!(g.players[1].life, 36, "two Lions unblocked");
}

#[test]
fn odric_with_two_others_leaves_the_blocks_to_the_defender() {
    let mut g = game2();
    put(&mut g, 1, "Llanowar Elves");
    odric_attack(&mut g, 2, |_| 1);
    assert_eq!(g.pending, Pending::DeclareBlockers(1));
    assert_eq!(g.block_side(1), 1);
}

#[test]
fn odric_declares_for_every_defending_player_at_four_seats() {
    // multi_combat: two players attacked, both declared by player 0.
    let mut g = multi(4);
    let e1 = put(&mut g, 1, "Llanowar Elves");
    let e3 = put(&mut g, 3, "Llanowar Elves");
    let e2 = put(&mut g, 2, "Llanowar Elves");
    let (odric, lions) = odric_attack(&mut g, 3, |i| if i < 2 { 1 } else { 3 });
    assert_eq!(g.pending, Pending::DeclareBlockers(0));
    assert_eq!(g.block_side(0), 1);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Block {
        blocker: e1,
        attacker: odric
    }));
    assert!(!l
        .iter()
        .any(|a| matches!(a, Action::Block { blocker, .. } if *blocker == e3 || *blocker == e2)));
    act(
        &mut g,
        Action::Block {
            blocker: e1,
            attacker: lions[0],
        },
    );
    act(&mut g, Action::FinishBlocks);
    assert_eq!(
        g.pending,
        Pending::DeclareBlockers(0),
        "the next defending player, still by Odric's controller"
    );
    assert_eq!(g.block_side(0), 3);
    act(
        &mut g,
        Action::Block {
            blocker: e3,
            attacker: lions[2],
        },
    );
    act(&mut g, Action::FinishBlocks);
    let c = g.combat.as_ref().unwrap();
    assert!(c.blocks.contains(&(e1, lions[0])) && c.blocks.contains(&(e3, lions[2])));
    // Combat-lite: the one opponent attacked.
    let mut g = game_n(4);
    let e1 = put(&mut g, 1, "Llanowar Elves");
    let odric = put(&mut g, 0, "Odric, Master Tactician");
    let lions: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Savannah Lions")).collect();
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    for c in std::iter::once(odric).chain(lions) {
        act(&mut g, Action::Attack(c));
    }
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    assert_eq!(g.pending, Pending::DeclareBlockers(0));
    assert_eq!(g.block_side(0), g.defender());
    assert!(g.legal_actions().contains(&Action::Block {
        blocker: e1,
        attacker: odric
    }));
}
