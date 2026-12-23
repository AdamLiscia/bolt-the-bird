//! Push 4 core, lane convoke (bolt-core game/w4c_convoke.rs), at two and four seats.
//! Helpers copied from tests/w4_c_bugs4.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target,
    W4cConvokeSpells, Zone,
};
use common::{act, obj, resolve_all};
use std::sync::Arc;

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
    game_of(set("CMD").unwrap().defs.clone(), n, k)
}

/// `game_with` on the cards `defs`, the CMD pool's with some changed.
fn game_of(defs: Arc<Vec<CardDef>>, n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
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

/// Seat 0's next attack: `attackers` at seat `q`, each blocked as in `blocks` (blocker, attacker), then
/// on to the second main phase. Triggers and decisions are answered with `f`.
fn fight(
    g: &mut Game,
    q: usize,
    attackers: &[ObjId],
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    declare(g, q, attackers);
    let mut left = blocks.to_vec();
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => match left.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            _ => f(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "every block was made");
}

fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// Passes until player `q` has priority, in the active player's turn.
fn pass_to(g: &mut Game, q: usize) {
    advance(g, |g| g.pending == Pending::Priority(q));
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// The change of each player's life by `f`.
fn change(g: &mut Game, f: impl FnOnce(&mut Game)) -> Vec<i32> {
    let before = life(g);
    f(g);
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

/// -`n` for each opponent of seat 0.
fn each_opponent(g: &Game, n: i32) -> Vec<i32> {
    (0..g.n_players()).map(|p| if p == 0 { 0 } else { -n }).collect()
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn convoking(g: &Game) -> bool {
    matches!(g.pending, Pending::Decide(_)) && matches!(g.decision, Some(Decision::W3cPConvoke { .. }))
}

fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn tapped(g: &Game, of: &[ObjId]) -> Vec<bool> {
    of.iter().map(|&x| g.obj(x).tapped).collect()
}

/// Casts with `cast`, tapping `with` for its convoke as far as there's a choice.
fn convoke(g: &mut Game, cast: Action, with: &[ObjId]) {
    act(g, cast);
    let mut left = with.to_vec();
    while convoking(g) {
        let offered = picks(g);
        let a = match left.iter().position(|x| offered.contains(x)) {
            Some(i) => Action::Pick(left.remove(i)),
            None if can(g, Action::Yes) => Action::Yes,
            None => Action::Pick(offered[0]),
        };
        act(g, a);
    }
}

/// `n` creatures `name` for seat 0.
fn several(g: &mut Game, name: &str, n: usize) -> Vec<ObjId> {
    (0..n).map(|_| put(g, 0, name)).collect()
}

/// Seat 0's Wand of the Worldsoul, tapped for "the next spell you cast this turn has convoke".
fn wand(g: &mut Game) -> ObjId {
    let w = put(g, 0, "Wand of the Worldsoul");
    act(g, Action::Activate(w, 0));
    settle(g);
    assert!(g.obj(w).tapped);
    w
}

#[test]
fn every_scripted_card_is_supported() {
    for name in [
        "Flockchaser Phantom",
        "Wand of the Worldsoul",
        "Joyful Stormsculptor",
        "Kasla, the Broken Halo",
        "Fallaji Wayfarer",
    ] {
        supported(name);
    }
}

// ---- Wand of the Worldsoul ----

#[test]
fn wand_enters_tapped_and_makes_white_mana() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let w = hand(&mut g, 0, "Wand of the Worldsoul");
        cast_with(&mut g, w, first);
        assert!(alive(&g, w) && g.obj(w).tapped, "{n} seats");
        let mut g = game_with(n, 0);
        let w = put(&mut g, 0, "Wand of the Worldsoul");
        let lions = hand(&mut g, 0, "Savannah Lions");
        cast_with(&mut g, lions, first);
        assert!(alive(&g, lions) && g.obj(w).tapped);
    }
}

/// The player picks the creatures, a summoning sick one too; each pays {1} or its color; the spell's
/// mana value stays.
#[test]
fn wand_gives_the_next_spell_convoke() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        let mut mine = several(&mut g, "Grizzly Bears", 4);
        let sick = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
        mine.push(sick);
        let theirs = put(&mut g, n / 2, "Grizzly Bears");
        let (a, b) = (hand(&mut g, 0, "Grizzly Bears"), hand(&mut g, 0, "Grizzly Bears"));
        assert!(!can(&g, Action::Cast(a)), "no mana");
        wand(&mut g);
        assert!(can(&g, Action::Cast(a)) && can(&g, Action::Cast(b)));
        act(&mut g, Action::Cast(a));
        assert!(convoking(&g), "{:?}", g.decision);
        let offered = picks(&g);
        assert!(mine.iter().all(|x| offered.contains(x)) && !offered.contains(&theirs));
        assert!(!can(&g, Action::Yes), "nothing else pays");
        act(&mut g, Action::Pick(sick));
        act(&mut g, Action::Pick(mine[2]));
        assert!(!convoking(&g), "paid");
        assert_eq!(tapped(&g, &mine), [false, false, true, false, true], "{n} seats");
        assert_eq!(g.stack_mana_cost(a).mana_value(), 2);
        assert!(!can(&g, Action::Cast(b)));
        settle(&mut g);
        assert!(alive(&g, a));
        assert!(!can(&g, Action::Cast(b)), "only the next spell");
    }
}

#[test]
fn a_convoking_creature_pays_only_its_own_color() {
    let mut g = game_with(2, 0);
    let lions = several(&mut g, "Savannah Lions", 2);
    let card = hand(&mut g, 0, "Grizzly Bears");
    wand(&mut g);
    assert!(!can(&g, Action::Cast(card)), "nothing pays {{G}}");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(card));
    // The green one has to; which white one is a choice.
    let mut offered = picks(&g);
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, lions);
    act(&mut g, Action::Pick(lions[1]));
    assert!(!convoking(&g));
    assert_eq!(tapped(&g, &[bears, lions[0], lions[1]]), [true, false, true]);
}

#[test]
fn the_grant_is_gone_next_turn_and_isnt_the_opponents() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        several(&mut g, "Grizzly Bears", 3);
        let card = hand(&mut g, 0, "Grizzly Bears");
        wand(&mut g);
        // An opponent with creatures of their own.
        let q = n / 2;
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Grizzly Bears");
        let shock = hand(&mut g, q, "Giant Growth");
        pass_to(&mut g, q);
        assert!(!can(&g, Action::Cast(shock)));
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!can(&g, Action::Cast(card)), "{n} seats");
        assert!(g.obj(card).zone == Zone::Hand);
    }
}

/// Used up by a spell nothing was tapped for; two of them are for the same spell (CR 702.51d).
#[test]
fn two_grants_are_for_the_same_spell() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        several(&mut g, "Grizzly Bears", 3);
        wand(&mut g);
        wand(&mut g);
        let card = hand(&mut g, 0, "Grizzly Bears");
        assert!(can(&g, Action::Cast(card)));
        let free = hand(&mut g, 0, "Ornithopter");
        cast_with(&mut g, free, first);
        assert!(alive(&g, free));
        assert!(!can(&g, Action::Cast(card)), "{n} seats");
    }
}

/// CR 702.51b: convoke pays the total cost, the reduction already in it.
#[test]
fn convoke_with_a_cost_reduction() {
    for n in [2, 4] {
        for medallion in [false, true] {
            let mut g = game_with(n, 0);
            let lions = several(&mut g, "Savannah Lions", 4);
            if medallion {
                put(&mut g, 0, "Pearl Medallion");
            }
            let angel = hand(&mut g, 0, "Serra Angel"); // {3}{W}{W}
            wand(&mut g);
            assert_eq!(can(&g, Action::Cast(angel)), medallion, "{n} seats");
            if medallion {
                convoke(&mut g, Action::Cast(angel), &[]);
                assert_eq!(tapped(&g, &lions), [true; 4]);
                assert_eq!(g.stack_mana_cost(angel).mana_value(), 5);
                settle(&mut g);
                assert!(alive(&g, angel));
            }
        }
    }
}

#[test]
fn convoke_pays_for_x() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        several(&mut g, "Swamp", 2);
        let bears = several(&mut g, "Grizzly Bears", 3);
        let card = hand(&mut g, 0, "Exsanguinate"); // {X}{B}{B}
        assert!(!can(&g, Action::CastX(card, 1)));
        wand(&mut g);
        assert!(can(&g, Action::CastX(card, 3)) && !can(&g, Action::CastX(card, 4)));
        let c = change(&mut g, |g| {
            convoke(g, Action::CastX(card, 3), &[]);
            settle(g);
        });
        assert_eq!(tapped(&g, &bears), [true; 3]);
        assert_eq!(c[1..], each_opponent(&g, 3)[1..], "{n} seats");
    }
}

/// An Omen (or Adventure) spell and a split card's right half are spells too.
#[test]
fn the_next_spell_may_be_an_omen_or_a_split_half() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        let bears = several(&mut g, "Grizzly Bears", 4);
        let dragon = hand(&mut g, 0, "Sagu Wildling");
        let cost = g.def_of(dragon).omen.as_ref().expect("an Omen").cost;
        assert_eq!(cost.colored, [0, 0, 0, 0, cost.colored[4]], "green");
        let needs = cost.mana_value() as usize;
        assert!(needs < 4);
        assert!(!can(&g, Action::CastOmen(dragon)));
        wand(&mut g);
        assert!(can(&g, Action::CastOmen(dragon)), "{n} seats");
        convoke(&mut g, Action::CastOmen(dragon), &bears[4 - needs..]);
        let want: Vec<bool> = (0..4).map(|i| i >= 4 - needs).collect();
        assert_eq!(tapped(&g, &bears), want, "the ones picked");
        settle(&mut g);
        assert!(!can(&g, Action::CastOmen(dragon)));

        let mut g = game_with(n, 0);
        let lions = several(&mut g, "Savannah Lions", 2);
        let ring = put(&mut g, n / 2, "Omniscience");
        let tear = hand(&mut g, 0, "Wear // Tear");
        assert!(!can(&g, Action::CastOmen(tear)));
        wand(&mut g);
        assert!(can(&g, Action::CastOmen(tear)));
        act(&mut g, Action::CastOmen(tear)); // Tear {W}: destroy target enchantment
        act(&mut g, Action::Target(obj(ring)));
        assert!(convoking(&g), "{:?}", g.decision);
        act(&mut g, Action::Pick(lions[1]));
        assert_eq!(tapped(&g, &lions), [false, true]);
        settle(&mut g);
        assert!(!alive(&g, ring));
    }
}

// ---- Flockchaser Phantom ----

#[test]
fn flockchaser_phantom_convokes_and_gives_convoke_as_it_attacks() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        if n > 2 {
            g.multi_combat = true;
        }
        let bears = several(&mut g, "Grizzly Bears", 4);
        let mut others = several(&mut g, "Savannah Lions", 1);
        others.extend(several(&mut g, "Merfolk Looter", 1));
        let phantom = hand(&mut g, 0, "Flockchaser Phantom"); // {4}{W}{U}
        convoke(&mut g, Action::Cast(phantom), &[]);
        settle(&mut g);
        assert!(alive(&g, phantom), "{n} seats");
        assert_eq!(tapped(&g, &bears), [true; 4]);
        assert_eq!(tapped(&g, &others), [true; 2]);

        let mut g = game_with(n, 0);
        if n > 2 {
            g.multi_combat = true;
        }
        let phantom = put(&mut g, 0, "Flockchaser Phantom");
        several(&mut g, "Grizzly Bears", 4);
        let (a, b) = (hand(&mut g, 0, "Grizzly Bears"), hand(&mut g, 0, "Grizzly Bears"));
        assert!(!can(&g, Action::Cast(a)));
        fight(&mut g, n / 2, &[phantom], &[], first);
        assert_eq!((g.step, g.players[n / 2].life), (Step::Main2, 35));
        convoke(&mut g, Action::Cast(a), &[]);
        settle(&mut g);
        assert!(alive(&g, a), "{n} seats");
        assert!(!can(&g, Action::Cast(b)));
        // It doesn't attack: nothing.
        let mut g = game_with(n, 0);
        put(&mut g, 0, "Flockchaser Phantom");
        several(&mut g, "Grizzly Bears", 4);
        let a = hand(&mut g, 0, "Grizzly Bears");
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.pending == Pending::Priority(0)
        });
        assert!(!can(&g, Action::Cast(a)));
    }
}

// ---- "Whenever you cast a spell that has convoke" ----

#[test]
fn joyful_stormsculptor_makes_two_elementals() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let s = hand(&mut g, 0, "Joyful Stormsculptor");
        let c = change(&mut g, |g| cast_with(g, s, first));
        assert_eq!(c, vec![0; n]);
        let made = tokens(&g, 0, "Elemental");
        assert_eq!(made.len(), 2, "{n} seats");
        for t in made {
            assert_eq!((g.power(t), g.toughness(t)), (1, 1));
            assert_eq!(g.colors_of(t), [false, true, false, true, false]);
        }
    }
}

/// Printed convoke counts, creatures tapped or not; a spell without it and another player's don't.
#[test]
fn joyful_stormsculptor_sees_your_spells_with_convoke() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Joyful Stormsculptor");
        let swarm = hand(&mut g, 0, "Scatter the Seeds");
        let c = change(&mut g, |g| {
            convoke(g, Action::Cast(swarm), &[]);
            settle(g);
        });
        assert_eq!(c, each_opponent(&g, 1), "{n} seats");
        let plain = hand(&mut g, 0, "Grizzly Bears");
        let c = change(&mut g, |g| cast_with(g, plain, first));
        assert_eq!(c, vec![0; n]);
        let q = n / 2;
        let theirs = hand(&mut g, q, "Scatter the Seeds");
        pass_to(&mut g, q);
        let c = change(&mut g, |g| {
            convoke(g, Action::Cast(theirs), &[]);
            settle(g);
        });
        assert_eq!(c, vec![0; n], "not yours");
    }
}

#[test]
fn joyful_stormsculptor_hits_the_battles_opponents_protect() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Joyful Stormsculptor");
        let name = "Invasion of Ikoria // Zilortha, Apex of Ikoria";
        let (yours, theirs) = (put(&mut g, 0, name), put(&mut g, 1, name));
        for (b, protector) in [(yours, n / 2), (theirs, 0)] {
            g.objects[b.0 as usize].defense = 6;
            let zcc = g.obj(b).zcc;
            g.protectors.push((b, zcc, protector));
            assert_eq!(g.battle_protector(b), Some(protector));
        }
        let seeds = hand(&mut g, 0, "Scatter the Seeds");
        let c = change(&mut g, |g| {
            convoke(g, Action::Cast(seeds), &[]);
            settle(g);
        });
        assert_eq!(c, each_opponent(&g, 1));
        assert_eq!((g.obj(yours).defense, g.obj(theirs).defense), (5, 6), "{n} seats");
    }
}

/// Convoke given by the Wand or by Chief Engineer counts, also for a spell cast for free, which uses
/// the Wand's up without tapping anything.
#[test]
fn a_spell_given_convoke_has_it_even_cast_for_free() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        put(&mut g, 0, "Omniscience");
        let sculptor = put(&mut g, 0, "Joyful Stormsculptor");
        wand(&mut g);
        let (a, b) = (hand(&mut g, 0, "Grizzly Bears"), hand(&mut g, 0, "Grizzly Bears"));
        let c = change(&mut g, |g| cast_with(g, a, first));
        assert_eq!(c, each_opponent(&g, 1), "{n} seats");
        assert!(alive(&g, a) && !g.obj(sculptor).tapped);
        let c = change(&mut g, |g| cast_with(g, b, first));
        assert_eq!(c, vec![0; n], "the grant is used up");

        put(&mut g, 0, "Chief Engineer");
        let ring = hand(&mut g, 0, "Sol Ring");
        let c = change(&mut g, |g| cast_with(g, ring, first));
        assert_eq!(c, each_opponent(&g, 1), "artifact spells have convoke");
        // An Omen the Wand gives it.
        wand(&mut g);
        let omen = hand(&mut g, 0, "Sagu Wildling");
        several(&mut g, "Grizzly Bears", 3);
        let c = change(&mut g, |g| {
            convoke(g, Action::CastOmen(omen), &[]);
            settle(g);
        });
        assert_eq!(c, each_opponent(&g, 1));
    }
}

#[test]
fn kasla_scries_and_draws_for_another_spell_with_convoke() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let kasla = hand(&mut g, 0, "Kasla, the Broken Halo");
        let before = g.players[0].hand.len();
        convoke(&mut g, Action::Cast(kasla), &[]);
        settle(&mut g);
        assert!(alive(&g, kasla));
        assert_eq!(g.players[0].hand.len(), before - 1, "another spell");
        let seeds = hand(&mut g, 0, "Scatter the Seeds");
        let mut scried = 0;
        convoke(&mut g, Action::Cast(seeds), &[]);
        let before = g.players[0].hand.len();
        run(&mut g, |g| {
            if let Some(Decision::Scry { cards, kept }) = &g.decision {
                scried = scried.max(cards.len() + kept.len());
            }
            no_or_first(g)
        });
        assert_eq!(scried, 2, "{n} seats");
        assert_eq!(g.players[0].hand.len(), before + 1);
        let plain = hand(&mut g, 0, "Grizzly Bears");
        let before = g.players[0].hand.len();
        cast_with(&mut g, plain, first);
        assert_eq!(g.players[0].hand.len(), before - 1);
    }
}

// ---- Fallaji Wayfarer ----

#[test]
fn fallaji_wayfarer_gives_multicolored_spells_convoke() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let looter = put(&mut g, 0, "Merfolk Looter");
        let theirs = put(&mut g, n / 2, "Fallaji Wayfarer");
        let aven = hand(&mut g, 0, "Icefeather Aven"); // {G}{U}
        let plain = hand(&mut g, 0, "Grizzly Bears");
        assert!(!can(&g, Action::Cast(aven)), "another player's Wayfarer");
        assert_eq!(g.colors_of(theirs), [true; 5]);
        let w = put(&mut g, 0, "Fallaji Wayfarer");
        assert!(
            can(&g, Action::Cast(aven)) && !can(&g, Action::Cast(plain)),
            "{n} seats"
        );
        // Face down it's a colorless spell for {3} (CR 702.37c), with three creatures to tap.
        assert!(!can(&g, Action::CastAlternative(aven)));
        // The Wayfarer is every color: it can tap for either.
        convoke(&mut g, Action::Cast(aven), &[w, looter]);
        assert_eq!(tapped(&g, &[bears, looter, w]), [false, true, true]);
        settle(&mut g);
        assert!(alive(&g, aven));
        // Not once it has lost its abilities.
        let mut g = game_with(n, 0);
        several(&mut g, "Grizzly Bears", 2);
        several(&mut g, "Merfolk Looter", 2);
        let w = put(&mut g, 0, "Fallaji Wayfarer");
        let aven = hand(&mut g, 0, "Icefeather Aven");
        assert!(can(&g, Action::Cast(aven)));
        let ice = put(&mut g, n / 2, "Frozen in Ice");
        let zcc = g.obj(w).zcc;
        g.objects[ice.0 as usize].attached_to = Some((w, zcc));
        assert!(!can(&g, Action::Cast(aven)));
    }
}

/// A card cast face down gets convoke from the Wand, which gives it to any spell.
#[test]
fn the_wand_gives_a_face_down_spell_convoke() {
    let mut g = game_with(2, 0);
    let bears = several(&mut g, "Grizzly Bears", 3);
    put(&mut g, 0, "Joyful Stormsculptor");
    let aven = hand(&mut g, 0, "Icefeather Aven");
    wand(&mut g);
    assert!(can(&g, Action::CastAlternative(aven)));
    let c = change(&mut g, |g| {
        convoke(g, Action::CastAlternative(aven), &bears);
        settle(g);
    });
    assert_eq!(c, vec![0, -1]);
    assert_eq!(tapped(&g, &bears), [true; 3]);
    assert!(g.obj(aven).face_down && alive(&g, aven));
}

/// Wear is red and Tear is white; fused they're one red and white spell (CR 709.3b, 702.102b).
#[test]
fn a_split_half_is_multicolored_only_when_it_is() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        let q = n / 2;
        let ring = put(&mut g, q, "Sol Ring");
        let enchantment = put(&mut g, q, "Omniscience");
        let w = put(&mut g, 0, "Fallaji Wayfarer");
        let mine = [
            w,
            put(&mut g, 0, "Mogg Fanatic"),
            put(&mut g, 0, "Savannah Lions"),
        ];
        let card = hand(&mut g, 0, "Wear // Tear");
        assert!(!can(&g, Action::Cast(card)), "Wear is only red");
        assert!(!can(&g, Action::CastOmen(card)), "Tear is only white");
        assert!(can(&g, Action::CastKicked(card)), "{n} seats");
        act(&mut g, Action::CastKicked(card));
        act(&mut g, Action::Target(obj(ring)));
        act(&mut g, Action::Target(obj(enchantment)));
        while convoking(&g) {
            let a = first(&g);
            act(&mut g, a);
        }
        assert_eq!(tapped(&g, &mine), [true; 3]);
        settle(&mut g);
        assert!(!alive(&g, ring) && !alive(&g, enchantment));
    }
}

// ---- the other spells a permanent can give it to ----

/// The CMD pool with Wall of Omens giving `spells` convoke.
fn wall_gives(spells: W4cConvokeSpells, n: usize) -> Game {
    let mut defs = set("CMD").unwrap().defs.clone();
    let ext = &mut Arc::make_mut(&mut defs)[cid("Wall of Omens")]
        .mana_ext
        .w4c_convoke;
    ext.card = true;
    ext.your_spells = Some(spells);
    let mut g = game_of(defs, n, 0);
    put(&mut g, 0, "Wall of Omens");
    g
}

#[test]
fn creature_spells_and_legendary_creature_spells() {
    for n in [2, 4] {
        for (spells, any) in [
            (W4cConvokeSpells::Creature, true),
            (W4cConvokeSpells::LegendaryCreature, false),
        ] {
            let mut g = wall_gives(spells, n);
            several(&mut g, "Grizzly Bears", 3);
            several(&mut g, "Savannah Lions", 2);
            several(&mut g, "Merfolk Looter", 2);
            let plain = hand(&mut g, 0, "Grizzly Bears");
            let sorcery = hand(&mut g, 0, "Divination");
            let tetsuko = hand(&mut g, 0, "Tetsuko Umezawa, Fugitive"); // {1}{U}
            assert_eq!(can(&g, Action::Cast(plain)), any, "{spells:?}, {n} seats");
            assert!(!can(&g, Action::Cast(sorcery)));
            assert!(can(&g, Action::Cast(tetsuko)), "{spells:?}");
            // Boon Satyr {1}{G}{G}; bestowed for {3}{G}{G} it's an Aura spell, not a creature spell
            // (CR 702.103b).
            let satyr = hand(&mut g, 0, "Boon Satyr");
            assert_eq!(can(&g, Action::Cast(satyr)), any);
            assert!(!can(&g, Action::CastAlternative(satyr)));
            convoke(&mut g, Action::Cast(tetsuko), &[]);
            settle(&mut g);
            assert!(alive(&g, tetsuko));
        }
    }
}

// ---- unchanged ----

/// Without a card of this lane its hooks are off, and convoke, Chief Engineer and Dazzling Theater do
/// what they did (their own tests: w3_c_p.rs, pg_lp_gu.rs, pg_grow_r2_pc.rs).
#[test]
fn convoke_without_these_cards_is_as_before() {
    for n in [2, 4] {
        for with in [false, true] {
            let mut g = game_with(n, 0);
            if with {
                put(&mut g, n / 2, "Fallaji Wayfarer");
            }
            assert_eq!(g.w4c_convoke.on, with);
            let bears = several(&mut g, "Grizzly Bears", 3);
            let swarm = hand(&mut g, 0, "Sprout Swarm"); // {1}{G}, convoke
            let plain = hand(&mut g, 0, "Grizzly Bears");
            let ring = hand(&mut g, 0, "Sol Ring");
            assert!(!can(&g, Action::Cast(plain)) && !can(&g, Action::Cast(ring)));
            convoke(&mut g, Action::Cast(swarm), &bears[1..]);
            assert_eq!(tapped(&g, &bears), [false, true, true], "{n} seats");
            settle(&mut g);
            assert_eq!(tokens(&g, 0, "Saproling").len(), 1);
            put(&mut g, 0, "Chief Engineer");
            assert!(can(&g, Action::Cast(ring)) && !can(&g, Action::Cast(plain)));
        }
    }
}

// Not in this lane:
// Saint Traft and Rem Karolus: [needs:token] a 1/1 red Human and a 1/1 blue Spirit with flying (on core-w4-tokens); a token by the count of this turn's resolutions
// We Ride at Dawn: [needs:keyword-trigger] "Whenever your commander attacks" alone; the Mercenary token is on core-w4-tokens
// Eirdu, Carrier of Dawn // Isilu, Carrier of Twilight: [needs:keyword] persist given to other creatures by a static ability

// ---- X, multikicker and prepared spells ----

/// The amounts offered now, smallest first.
fn amounts(g: &Game) -> Vec<u8> {
    let mut v: Vec<u8> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Amount(n) => Some(n),
            _ => None,
        })
        .collect();
    v.sort_unstable();
    v
}

/// CR 702.51a: "For each generic mana in this spell's total cost, you may tap an untapped creature you
/// control rather than pay that mana." Also for an {X} chosen before the mode's targets.
#[test]
fn convoke_pays_for_a_modal_spells_x() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        let wastes = several(&mut g, "Wastes", 3);
        let bears = several(&mut g, "Grizzly Bears", 5);
        let command = hand(&mut g, 0, "Kozilek's Command"); // {X}{C}{C}
        let mut h = g.clone();
        act(&mut h, Action::CastModal(command, 0));
        assert_eq!(amounts(&h), [0, 1], "no convoke yet");
        wand(&mut g);
        act(&mut g, Action::CastModal(command, 0)); // X Eldrazi Spawn; scry X, then draw
        assert_eq!(amounts(&g), [0, 1, 2, 3, 4, 5, 6], "{n} seats");
        act(&mut g, Action::Amount(6));
        while matches!(g.pending, Pending::ChooseTarget(_)) || convoking(&g) {
            let a = pick(vec![Target::Player(0)])(&g);
            act(&mut g, a);
        }
        assert_eq!(tapped(&g, &bears), [true; 5]);
        assert_eq!(tapped(&g, &wastes), [true; 3]);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 6);
    }
}

/// Improvise counts the same way: "Nonartifact spells you cast have improvise."
#[test]
fn improvise_pays_for_a_modal_spells_x() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        several(&mut g, "Wastes", 3);
        several(&mut g, "Ornithopter", 2);
        put(&mut g, n / 2, "Inspiring Statuary");
        let command = hand(&mut g, 0, "Kozilek's Command");
        let mut h = g.clone();
        act(&mut h, Action::CastModal(command, 0));
        assert_eq!(amounts(&h), [0, 1], "another player's Statuary");
        put(&mut g, 0, "Inspiring Statuary");
        act(&mut g, Action::CastModal(command, 0));
        assert_eq!(amounts(&g), [0, 1, 2, 3, 4], "{n} seats");
    }
}

/// CR 702.33c: "You may pay an additional [cost] any number of times as you cast this spell."
#[test]
fn convoke_pays_for_multikicker() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        let bears = several(&mut g, "Grizzly Bears", 4);
        let chalice = hand(&mut g, 0, "Everflowing Chalice"); // {0}, multikicker {2}
        assert!(can(&g, Action::CastX(chalice, 0)) && !can(&g, Action::CastX(chalice, 1)));
        let mut h = g.clone();
        wand(&mut g);
        assert!(
            can(&g, Action::CastX(chalice, 2)) && !can(&g, Action::CastX(chalice, 3)),
            "{n} seats"
        );
        convoke(&mut g, Action::CastX(chalice, 2), &[]);
        assert_eq!(tapped(&g, &bears), [true; 4]);
        settle(&mut g);
        assert_eq!(g.obj(chalice).kind_counters, 2);
        // "Artifact spells you cast have convoke." The Engineer can tap for them too.
        let engineer = put(&mut h, 0, "Chief Engineer");
        assert!(can(&h, Action::CastX(chalice, 2)) && !can(&h, Action::CastX(chalice, 3)));
        convoke(&mut h, Action::CastX(chalice, 1), &[engineer, bears[2]]);
        assert_eq!(tapped(&h, &bears), [false, false, true, false]);
        assert!(h.obj(engineer).tapped);
        settle(&mut h);
        assert_eq!(h.obj(chalice).kind_counters, 1);
    }
}

#[test]
fn improvise_pays_for_replicate() {
    for n in [2, 4] {
        let q = n / 2;
        let mut g = game_with(n, 0);
        several(&mut g, "Mountain", 3);
        let mut artifacts = several(&mut g, "Ornithopter", 2);
        let card = hand(&mut g, 0, "Pyromatics"); // {1}{R}, replicate {1}{R}
        assert!(!can(&g, Action::CastX(card, 1)));
        artifacts.push(put(&mut g, 0, "Inspiring Statuary"));
        assert!(can(&g, Action::CastX(card, 2)) && !can(&g, Action::CastX(card, 3)));
        let c = change(&mut g, |g| {
            act(g, Action::CastX(card, 2));
            run(g, pick(vec![Target::Player(q)]));
        });
        assert_eq!(tapped(&g, &artifacts), [true; 3]);
        let want: Vec<i32> = (0..n).map(|p| if p == q { -3 } else { 0 }).collect();
        assert_eq!(c, want, "{n} seats");
    }
}

/// CR 702.51a: "an untapped creature you control". The spell a prepared creature lets you cast is a
/// copy, so the creature itself can tap for it.
#[test]
fn a_prepared_creature_convokes_for_its_own_spell() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        let bear = put(&mut g, 0, "Studious First-Year // Rampant Growth"); // {1}{G}
        g.become_prepared(bear);
        wand(&mut g);
        assert!(!can(&g, Action::CastOmen(bear)), "one creature for {{1}}{{G}}");
        let other = put(&mut g, 0, "Grizzly Bears");
        assert!(can(&g, Action::CastOmen(bear)), "{n} seats");
        let before = g.permanents(0).count();
        convoke(&mut g, Action::CastOmen(bear), &[]);
        assert_eq!(tapped(&g, &[bear, other]), [true, true]);
        settle(&mut g);
        assert_eq!(g.permanents(0).count(), before + 1, "a basic land");
        assert!(alive(&g, bear) && !g.is_prepared(bear));

        // With {X}: {X}{B}{B}.
        let mut g = game_with(n, 0);
        several(&mut g, "Swamp", 2);
        several(&mut g, "Grizzly Bears", 2);
        let vampire = put(&mut g, 0, "Stensian Sanguinist // Exsanguinate");
        g.become_prepared(vampire);
        wand(&mut g);
        act(&mut g, Action::CastOmen(vampire));
        assert_eq!(amounts(&g), [0, 1, 2, 3]);
        let c = change(&mut g, |g| {
            convoke(g, Action::Amount(3), &[]);
            settle(g);
        });
        assert!(g.obj(vampire).tapped);
        assert_eq!(c[1..], each_opponent(&g, 3)[1..], "{n} seats");
    }
}

/// CR 601.2i: "Any abilities that trigger when a spell is cast or put onto the stack trigger at this
/// time." The Wayfarer that gave the spell convoke is gone by then if it was sacrificed for its cost.
#[test]
fn a_spell_has_no_convoke_once_the_wayfarer_was_sacrificed_for_it() {
    for n in [2, 4] {
        for wayfarer_goes in [true, false] {
            let mut g = game_n(n);
            put(&mut g, 0, "Joyful Stormsculptor");
            let w = put(&mut g, 0, "Fallaji Wayfarer");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let altar = hand(&mut g, 0, "Altar of Bone"); // {G}{W}, sacrifice a creature
            let goes = if wayfarer_goes { w } else { bears };
            let c = change(&mut g, |g| {
                convoke(g, Action::CastWith(altar, goes), &[]);
                settle(g);
            });
            assert_eq!((alive(&g, w), alive(&g, bears)), (!wayfarer_goes, wayfarer_goes));
            let want = i32::from(!wayfarer_goes);
            assert_eq!(
                c,
                each_opponent(&g, want),
                "{n} seats, the Wayfarer goes: {wayfarer_goes}"
            );
        }
    }
}

/// "Whenever you cast another spell that has convoke": a second Kasla is another spell for the first
/// one, not for herself.
#[test]
fn a_second_kasla_triggers_only_the_first() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Kasla, the Broken Halo");
        let second = hand(&mut g, 0, "Kasla, the Broken Halo");
        convoke(&mut g, Action::Cast(second), &[]);
        let before = g.players[0].hand.len();
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before + 1, "{n} seats: one card");
        assert_eq!(named(&g, 0, "Kasla, the Broken Halo").len(), 1, "the legend rule");
    }
}
