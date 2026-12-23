//! Cards push 4, core lane C2: copied abilities and more copies. Scripts in src/scripts/w4_c_c2.rs; the engine piece is
//! bolt-core/src/game/w4c_c2.rs. Helpers copied from tests/w3_c_c.rs.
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
use common::act;

fn obj(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    &g.objects[id.0 as usize]
}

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
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::FreeCast(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::FreeCast(_) => f(g),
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

#[test]
fn every_core_lane_c2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_C2_SCRIPTED {
        supported(name);
    }
}

// ------------------------------------------------------------------------------------ helpers

fn on(id: ObjId) -> Target {
    Target::Object(id)
}

/// Attacks with `who`: seat 0's, at `q` (2 players: at the opponent).
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in who {
        let a = if g.n_players() > 2 {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Answers `want` targets first, `Yes` to every yes/no, else the first legal action.
fn yes_pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            p(g)
        }
    }
}

fn to_step(g: &mut Game, step: Step) {
    advance(g, |g| g.step == step);
}

fn attackers(g: &Game) -> Vec<ObjId> {
    g.combat.as_ref().map(|c| c.attackers.clone()).unwrap_or_default()
}

fn has(g: &Game, id: ObjId, s: &str) -> bool {
    g.def_of(id).subtypes.iter().any(|x| x == s)
}

/// Casts `card` as a clone and copies `of`.
fn clone_of(g: &mut Game, card: ObjId, of: ObjId) {
    act(g, Action::Cast(card));
    run(g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(of)) {
            Action::Pick(of)
        } else {
            l[0]
        }
    });
}

// --------------------------------------------------------------------------- this lane's helpers

/// The number of the activated ability of `id` that `pick` picks.
fn ability(g: &Game, id: ObjId, pick: impl Fn(&bolt_core::Activated) -> bool) -> usize {
    let d = g.def_of(id);
    d.activated
        .iter()
        .position(pick)
        .unwrap_or_else(|| panic!("{}", d.name))
}

/// The number of `id`'s first activated ability with a target.
fn targeted(g: &Game, id: ObjId) -> usize {
    ability(g, id, |a| !a.ability.targets.is_empty())
}

/// Activates `id`'s first ability with a target, at `t`.
fn use_at(g: &mut Game, id: ObjId, t: Target) {
    let n = targeted(g, id);
    act(g, Action::Activate(id, n));
    act(g, Action::Target(t));
}

fn can_use(g: &Game, id: ObjId) -> bool {
    let n = targeted(g, id);
    g.legal_actions().contains(&Action::Activate(id, n))
}

fn counters(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters = n;
}

fn bolt(g: &mut Game, t: Target) -> ObjId {
    let c = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(c));
    act(g, Action::Target(t));
    c
}

const P0: Target = Target::Player(0);
const P1: Target = Target::Player(1);
const P2: Target = Target::Player(2);
const P3: Target = Target::Player(3);

/// Passes until `done`; attacks only if it must.
fn onward(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let easy = [
            Action::FinishAttacks,
            Action::FinishBlocks,
            Action::PassPriority,
            Action::No,
        ];
        let a = easy.into_iter().find(|a| l.contains(a)).unwrap_or(l[0]);
        act(g, a);
    }
}

fn exiled(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Exile);
    g.objects[id.0 as usize].playable = Some((p, u32::MAX));
    id
}

/// Activating Gogo's {X}{X}, {T} with this X.
fn x_times(id: ObjId, x: u8) -> Action {
    let (n, victim) = (0, None);
    Action::ActivateX { id, n, victim, x }
}

/// Every answer offered for this lane's question is an action clients know.
fn known(g: &Game) {
    assert!(
        matches!(g.decision, Some(Decision::W4cC2Ask(_))),
        "{:?}",
        g.decision
    );
    let l = g.legal_actions();
    assert!(!l.is_empty());
    for a in l {
        match a {
            Action::Mode(_) | Action::Pick(_) | Action::No => {}
            other => panic!("{other:?} isn't an answer to {:?}", g.decision),
        }
    }
}

fn asks(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::W4cC2Ask(_)))
}

// ------------------------------------------------------------------------- copies of permanents

#[test]
fn romana_copies_only_tokens_that_entered_this_turn() {
    let mut g = game2();
    let romana = put(&mut g, 0, "Romana II");
    let boss = hand(&mut g, 0, "Siege-Gang Commander");
    cast_with(&mut g, boss, first);
    let goblins = tokens(&g, 0, "Goblin");
    assert_eq!(goblins.len(), 3);
    act(&mut g, Action::Activate(romana, 0));
    assert_eq!(object_targets(&g), goblins);
    act(&mut g, Action::Target(on(goblins[1])));
    settle(&mut g);
    let now = tokens(&g, 0, "Goblin");
    assert_eq!(now.len(), 4);
    let new = now.into_iter().find(|t| !goblins.contains(t)).unwrap();
    assert!(obj(&g, new).tapped);
    // Next turn none of them entered this turn.
    turn_of(&mut g, 5, 0);
    assert!(!g.legal_actions().contains(&Action::Activate(romana, 0)));
}

#[test]
fn renegade_bull_grows_and_casts_a_copy_as_it_attacks() {
    let mut g = game2();
    let bull = put(&mut g, 0, "Renegade Bull");
    let c = hand(&mut g, 0, "Siege-Gang Commander");
    cast_with(&mut g, c, first);
    assert_eq!(g.power(bull), 0);
    let old = graveyard(&mut g, 0, "Lightning Bolt");
    attack(&mut g, &[bull], 1);
    let answers = |g: &Game| {
        let l = g.legal_actions();
        let cast = l.iter().copied().find(|a| matches!(a, Action::Cast(_)));
        let target = [Action::Target(on(old)), Action::Target(P1)];
        let target = target.into_iter().find(|a| l.contains(a));
        cast.or(target).unwrap_or(l[0])
    };
    run(&mut g, answers);
    assert_eq!(obj(&g, old).zone, Zone::Exile);
    // The copy was cast: the first ability saw it.
    assert_eq!((life(&g)[1], g.power(bull)), (37, 1));
    to_step(&mut g, Step::Main2);
    assert_eq!(life(&g)[1], 36);
}

#[test]
fn renegade_bull_may_attack_without_a_target_and_counts_mana_value() {
    let mut g = game2();
    let bull = put(&mut g, 0, "Renegade Bull");
    let c = hand(&mut g, 0, "Boon of the Wish-Giver"); // {4}{U}{U}
    cast_with(&mut g, c, first);
    assert_eq!((g.power(bull), g.toughness(bull)), (6, 5));
    let keep = graveyard(&mut g, 0, "Lightning Bolt");
    attack(&mut g, &[bull], 1);
    let decline = |g: &Game| {
        let l = g.legal_actions();
        *l.iter()
            .find(|a| !matches!(a, Action::Target(_)))
            .expect("no target is a choice")
    };
    run(&mut g, decline);
    assert_eq!(obj(&g, keep).zone, Zone::Graveyard);
}

#[test]
fn brass_knuckles_come_in_pairs() {
    let mut g = game2();
    let e = put(&mut g, 0, "Fire Elemental");
    let k = hand(&mut g, 0, "Brass Knuckles");
    cast_with(&mut g, k, first);
    let both = named(&g, 0, "Brass Knuckles");
    assert_eq!((both.len(), tokens(&g, 0, "Brass Knuckles").len()), (2, 1));
    let double = |g: &Game| g.keywords(e).has(Keywords::DOUBLE_STRIKE);
    for (n, &x) in both.iter().enumerate() {
        assert!(!double(&g), "with {n}");
        use_at(&mut g, x, on(e));
        settle(&mut g);
    }
    assert!(double(&g));
}

#[test]
fn dominion_saboteur_has_the_copied_counters() {
    for cast in [true, false] {
        let mut g = game2();
        let b = put(&mut g, 1, "Walking Ballista");
        counters(&mut g, b, 3);
        g.objects[b.0 as usize].keyword_counters = Keywords::FLYING;
        g.objects[b.0 as usize].stun = 2;
        let copy = |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Pick(b)) {
                Action::Pick(b)
            } else {
                l[0]
            }
        };
        let s = if cast {
            let s = hand(&mut g, 0, "Dominion Saboteur");
            cast_with(&mut g, s, copy);
            s
        } else {
            let s = graveyard(&mut g, 0, "Dominion Saboteur");
            let r = hand(&mut g, 0, "Reanimate");
            act(&mut g, Action::Cast(r));
            act(&mut g, Action::Target(on(s)));
            run(&mut g, copy);
            s
        };
        let o = obj(&g, s);
        assert_eq!(
            (g.def_of(s).name.as_str(), o.zone),
            ("Walking Ballista", Zone::Battlefield)
        );
        assert_eq!((o.counters, o.stun, g.power(s)), (3, 2, 3), "cast: {cast}");
        assert!(g.keywords(s).has(Keywords::FLYING));
        assert_eq!(obj(&g, b).counters, 3);
    }
}

#[test]
fn dominion_saboteur_copies_a_legend_and_a_copy_of_it_isnt_legendary_either() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kalamax, the Stormsire");
    let a = hand(&mut g, 0, "Dominion Saboteur");
    clone_of(&mut g, a, k);
    let b = hand(&mut g, 0, "Dominion Saboteur");
    clone_of(&mut g, b, a);
    assert_eq!(named(&g, 0, "Kalamax, the Stormsire").len(), 3);
    assert!(!g.types_of(a).legendary && !g.types_of(b).legendary && g.types_of(k).legendary);
}

#[test]
fn life_of_the_party_gives_each_opponent_a_goaded_token() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Life of the Party");
    cast_with(&mut g, c, first);
    let made: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Life of the Party").len()).collect();
    assert_eq!(made, [0, 1, 1, 1]); // and the tokens made none
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).creature).count(), 1);
    // Two rounds later seat 2's token still attacks if able, and not seat 0.
    let t = tokens(&g, 2, "Life of the Party")[0];
    onward(&mut g, |g| {
        (g.turn, g.pending) == (9, Pending::DeclareAttackers(2))
    });
    assert!(obj(&g, t).zone == Zone::Battlefield && g.is_goaded(t));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::FinishAttacks), "{l:?}");
    assert!(!l.contains(&Action::AttackPlayer(t, 0)));
    act(&mut g, Action::AttackPlayer(t, 3));
    act(&mut g, Action::FinishAttacks);
    let n = g.permanents(2).filter(|&x| g.types_of(x).creature).count() as i32;
    onward(&mut g, |g| {
        g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!((g.power(t), g.toughness(t)), (n, 1));
}

#[test]
fn gogo_mysterious_mime_copies_and_both_must_attack() {
    for yes in [true, false] {
        let mut g = game2();
        let gogo = g.add_card(0, cid("Gogo, Mysterious Mime"), Zone::Battlefield); // just arrived
        let e = put(&mut g, 0, "Fire Elemental");
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
        assert_eq!(object_targets(&g), [e]);
        run(&mut g, if yes { yes_or_first } else { no_or_first });
        assert_eq!(g.def_of(gogo).name, "Gogo, Mysterious Mime");
        assert_eq!((g.power(gogo), g.power(e)), if yes { (7, 7) } else { (2, 5) });
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        assert_eq!(g.legal_actions().contains(&Action::FinishAttacks), !yes);
        if yes {
            act(&mut g, Action::Attack(gogo));
            assert!(!g.legal_actions().contains(&Action::FinishAttacks));
            act(&mut g, Action::Attack(e));
            act(&mut g, Action::FinishAttacks);
        }
        onward(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
        assert_eq!((g.power(gogo), g.toughness(gogo)), (2, 2));
    }
}

#[test]
fn aurora_shifter_keeps_its_abilities_as_a_copy() {
    let mut g = game2();
    let a = put(&mut g, 0, "Aurora Shifter");
    let e = put(&mut g, 0, "Fire Elemental");
    let s = put(&mut g, 0, "Swab Goblin"); // 2/2
    g.players[0].energy = 2;
    advance(&mut g, |g| g.decision == Some(Decision::May));
    run(&mut g, yes_pick(vec![on(e)]));
    assert_eq!((g.def_of(a).name.as_str(), g.power(a)), ("Fire Elemental", 5));
    assert_eq!(g.players[0].energy, 0);
    attack(&mut g, &[a], 1);
    onward(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!((life(&g)[1], g.players[0].energy), (35, 5));
    // Next turn, as the copy, it can pay again: "and it has this ability".
    advance(&mut g, |g| g.turn == 5 && g.decision == Some(Decision::May));
    run(&mut g, yes_pick(vec![on(s)]));
    assert_eq!(
        (g.def_of(a).name.as_str(), g.players[0].energy),
        ("Swab Goblin", 3)
    );
    // Declined: nothing is paid and nothing copied.
    advance(&mut g, |g| g.turn == 7 && g.decision == Some(Decision::May));
    run(&mut g, no_or_first);
    assert_eq!(
        (g.def_of(a).name.as_str(), g.players[0].energy),
        ("Swab Goblin", 3)
    );
    // A copy of the copy has them too (CR 707.9a).
    let sab = hand(&mut g, 0, "Dominion Saboteur");
    onward(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    clone_of(&mut g, sab, a);
    assert_eq!(g.def_of(sab).triggers.len(), g.def_of(a).triggers.len());
    assert!(!g.def_of(sab).triggers.is_empty());
}

#[test]
fn gruff_triplets_are_three_and_leave_their_power() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Gruff Triplets");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Gruff Triplets");
    assert_eq!((t.len(), named(&g, 0, "Gruff Triplets").len()), (2, 3));
    let other = put(&mut g, 0, "Fire Elemental");
    let theirs = put(&mut g, 1, "Gruff Triplets");
    let growth = hand(&mut g, 0, "Giant Growth");
    act(&mut g, Action::Cast(growth));
    run(&mut g, pick(vec![on(t[0])])); // 6/6
    bolt(&mut g, on(t[0]));
    settle(&mut g);
    bolt(&mut g, on(t[0]));
    settle(&mut g);
    assert_eq!((obj(&g, c).counters, obj(&g, t[1]).counters), (6, 6));
    assert_eq!((obj(&g, other).counters, obj(&g, theirs).counters), (0, 0));
}

#[test]
fn taskmaster_copies_a_card_in_any_graveyard_until_your_next_turn() {
    let mut g = game_n(4);
    let t = put(&mut g, 0, "Taskmaster, Mercenary Mimic");
    let dead = graveyard(&mut g, 2, "Fire Elemental");
    let robot = put(&mut g, 3, "Solemn Simulacrum");
    advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
    assert_eq!((g.turn, g.active), (7, 0));
    let l = object_targets(&g);
    assert!(l.contains(&dead) && l.contains(&robot) && l.contains(&t));
    act(&mut g, Action::Target(on(dead)));
    settle(&mut g);
    let as_copy = |g: &Game| {
        let d = g.def_of(t);
        let types = g.types_of(t);
        assert_eq!(d.name, "Taskmaster, Mercenary Mimic");
        assert_eq!(d.subtypes, ["Human", "Mercenary", "Villain"]);
        assert!(types.legendary && types.creature && !types.artifact);
        g.power(t)
    };
    assert_eq!(as_copy(&g), 5);
    // Through every other player's turn, until seat 0's begins.
    for (turn, q) in [(8, 1), (9, 2), (10, 3)] {
        turn_of(&mut g, turn, q);
        assert_eq!(as_copy(&g), 5, "seat {q}'s turn");
    }
    advance(&mut g, |g| g.turn == 11 && g.step == Step::Upkeep);
    assert_eq!(as_copy(&g), 3);
    advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
    act(&mut g, Action::Target(on(robot)));
    settle(&mut g);
    assert_eq!(as_copy(&g), 2); // not an artifact
}

#[test]
fn crystalline_resonance_copies_when_you_cycle() {
    let mut g = game_n(4);
    let r = put(&mut g, 0, "Crystalline Resonance");
    let e = put(&mut g, 2, "Fire Elemental");
    let d = put(&mut g, 3, "Sky Diamond");
    // A channel ability is no cycling, though it discards its card and draws one.
    let sphere = hand(&mut g, 0, "Mnemonic Sphere");
    let n = ability(&g, sphere, |a| a.from_hand_discard);
    act(&mut g, Action::Activate(sphere, n));
    assert!(g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_)));
    settle(&mut g);
    let cycle = |g: &mut Game, of: ObjId, yes: bool| {
        let c = hand(g, 0, "Boon of the Wish-Giver");
        let n = ability(g, c, |a| a.from_hand_discard);
        act(g, Action::Activate(c, n));
        assert!(!object_targets(g).contains(&r));
        act(g, Action::Target(on(of)));
        run(g, if yes { yes_or_first } else { no_or_first });
    };
    cycle(&mut g, e, false);
    assert_eq!(g.def_of(r).name, "Crystalline Resonance");
    cycle(&mut g, e, true);
    assert_eq!((g.def_of(r).name.as_str(), g.power(r)), ("Fire Elemental", 5));
    // It still has the ability.
    cycle(&mut g, d, true);
    assert_eq!(g.def_of(r).name, "Sky Diamond");
    for (turn, q) in [(4, 1), (5, 2), (6, 3)] {
        turn_of(&mut g, turn, q);
        assert_eq!(g.def_of(r).name, "Sky Diamond", "seat {q}'s turn");
    }
    turn_of(&mut g, 7, 0);
    assert_eq!(g.def_of(r).name, "Crystalline Resonance");
    assert!(g.types_of(r).enchantment && !g.types_of(r).artifact);
}

#[test]
fn the_cloning_of_shredder_copies_what_it_exiled() {
    let mut g = game2();
    let k = graveyard(&mut g, 0, "Kalamax, the Stormsire");
    let saga = hand(&mut g, 0, "The Cloning of Shredder");
    cast_with(&mut g, saga, pick(vec![on(k)]));
    assert_eq!(obj(&g, k).zone, Zone::Exile);
    for (n, turn) in [(1, 3), (2, 5), (3, 7)] {
        turn_of(&mut g, turn, 0);
        let t = tokens(&g, 0, "Kalamax, the Stormsire");
        assert_eq!(t.len(), n);
        assert!(t
            .iter()
            .all(|&x| !g.types_of(x).legendary && has(&g, x, "Mutant") && has(&g, x, "Dinosaur")));
    }
    assert_eq!(obj(&g, saga).zone, Zone::Graveyard);
    assert_eq!(obj(&g, k).zone, Zone::Exile);
}

#[test]
fn the_cloning_of_shredder_with_two_exiled_cards_asks_which() {
    let mut g = game2();
    let gogo = put(&mut g, 0, "Gogo, Master of Mimicry");
    let k = graveyard(&mut g, 0, "Kalamax, the Stormsire");
    let e = graveyard(&mut g, 0, "Fire Elemental");
    let saga = hand(&mut g, 0, "The Cloning of Shredder");
    act(&mut g, Action::Cast(saga));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    act(&mut g, Action::Target(on(k)));
    act(&mut g, x_times(gogo, 1));
    act(&mut g, Action::Target(on(saga)));
    run(&mut g, pick(vec![on(e)]));
    assert_eq!((obj(&g, k).zone, obj(&g, e).zone), (Zone::Exile, Zone::Exile));
    advance(&mut g, |g| g.turn == 5 && asks(g));
    known(&g);
    let mut l = g.legal_actions();
    l.sort_by_key(|a| format!("{a:?}"));
    let mut want = vec![Action::Pick(k), Action::Pick(e)];
    want.sort_by_key(|a| format!("{a:?}"));
    assert_eq!(l, want);
    act(&mut g, Action::Pick(e));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Fire Elemental").len(), 2);
    assert_eq!(tokens(&g, 0, "Kalamax, the Stormsire").len(), 1);
}

// ------------------------------------------------------------------------------ copies of spells

#[test]
fn mica_sacrifices_an_artifact_of_your_choice_to_copy() {
    for pay in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Mica, Reader of Ruins");
        let a = put(&mut g, 0, "Sky Diamond");
        let b = put(&mut g, 0, "Moss Diamond");
        bolt(&mut g, P1);
        while !asks(&g) {
            act(&mut g, Action::PassPriority);
        }
        known(&g);
        assert_eq!(g.legal_actions(), [Action::Pick(a), Action::Pick(b), Action::No]);
        act(&mut g, if pay { Action::Pick(b) } else { Action::No });
        run(&mut g, pick(vec![P1]));
        assert_eq!(life(&g)[1], if pay { 34 } else { 37 });
        assert_eq!(obj(&g, a).zone, Zone::Battlefield);
        assert_eq!(obj(&g, b).zone == Zone::Graveyard, pay);
    }
    // With no artifact there's nothing to ask.
    let mut g = game2();
    put(&mut g, 0, "Mica, Reader of Ruins");
    bolt(&mut g, P1);
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    assert_eq!(life(&g)[1], 37);
}

#[test]
fn mica_has_ward_pay_three_life() {
    for pay in [true, false] {
        let mut g = game2();
        let m = put(&mut g, 0, "Mica, Reader of Ruins");
        let s = hand(&mut g, 1, "Swords to Plowshares");
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::Cast(s));
        act(&mut g, Action::Target(on(m)));
        run(&mut g, if pay { yes_or_first } else { no_or_first });
        assert_eq!(life(&g)[1], if pay { 37 } else { 40 });
        assert_eq!(obj(&g, m).zone == Zone::Exile, pay);
    }
}

/// Answers for several players: each its own target.
fn each_at(at: Vec<(usize, Target)>, accept: Vec<usize>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        match g.pending {
            Pending::ChooseTarget(q) => {
                let t = at.iter().find(|x| x.0 == q).map(|x| Action::Target(x.1));
                t.filter(|a| l.contains(a)).unwrap_or(l[0])
            }
            Pending::Decide(q) if l.contains(&Action::Yes) => {
                if accept.contains(&q) {
                    Action::Yes
                } else {
                    Action::No
                }
            }
            _ => l[0],
        }
    }
}

#[test]
fn tempt_with_mayhem_at_four_seats() {
    let mut g = game_n(4);
    let b = bolt(&mut g, P1);
    let t = hand(&mut g, 0, "Tempt with Mayhem");
    act(&mut g, Action::Cast(t));
    act(&mut g, Action::Target(on(b)));
    // Seats 1 and 2 copy it at seat 0, seat 3 doesn't; seat 0's three copies go at seat 3.
    run(&mut g, each_at(vec![(0, P3), (1, P0), (2, P0)], vec![1, 2]));
    assert_eq!(life(&g), [34, 37, 40, 31]);
}

#[test]
fn tempt_with_mayhem_at_two_seats() {
    for (accept, lives) in [(vec![1], [37, 31]), (vec![], [40, 34])] {
        let mut g = game2();
        let b = bolt(&mut g, P1);
        let t = hand(&mut g, 0, "Tempt with Mayhem");
        act(&mut g, Action::Cast(t));
        act(&mut g, Action::Target(on(b)));
        run(&mut g, each_at(vec![(0, P1), (1, P0)], accept));
        assert_eq!(life(&g), lives);
    }
}

// ---------------------------------------------------------------- "whenever you copy a spell"

#[test]
fn kalamax_copies_the_first_instant_while_tapped() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kalamax, the Stormsire");
    bolt(&mut g, P1);
    run(&mut g, pick(vec![P1]));
    assert_eq!((life(&g)[1], obj(&g, k).counters), (37, 0)); // untapped
    turn_of(&mut g, 5, 0);
    g.objects[k.0 as usize].tapped = true;
    for (n, lost) in [(1, 6), (2, 9)] {
        // The second instant of the turn isn't copied.
        bolt(&mut g, P1);
        run(&mut g, pick(vec![P1]));
        assert_eq!((life(&g)[1], obj(&g, k).counters), (37 - lost, 1), "instant {n}");
    }
}

#[test]
fn kalamax_removed_in_response_still_copies() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kalamax, the Stormsire");
    g.objects[k.0 as usize].tapped = true;
    let b = bolt(&mut g, P1);
    act(&mut g, Action::PassPriority);
    let s = hand(&mut g, 1, "Swords to Plowshares");
    act(&mut g, Action::Cast(s));
    act(&mut g, Action::Target(on(k)));
    run(&mut g, pick(vec![P1]));
    assert_eq!((obj(&g, k).zone, life(&g)[1]), (Zone::Exile, 34));
    assert_eq!(obj(&g, b).zone, Zone::Graveyard);
}

#[test]
fn kalamax_copies_even_a_countered_spell() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kalamax, the Stormsire");
    g.objects[k.0 as usize].tapped = true;
    let b = bolt(&mut g, P1);
    act(&mut g, Action::PassPriority);
    let c = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(on(b)));
    run(&mut g, pick(vec![P1]));
    assert_eq!((life(&g)[1], obj(&g, k).counters), (37, 1));
}

/// Kalamax's counters: one for each copy of an instant, whichever card's effect copied it.
#[test]
fn every_copy_triggers_once_whoever_makes_it() {
    // Twincast, and Fury Storm (which copies itself for each commander cast).
    for (name, casts, copies) in [("Twincast", 0, 1), ("Fury Storm", 0, 1), ("Fury Storm", 2, 5)] {
        let mut g = game2();
        g.commander_casts[0] = casts;
        let k = put(&mut g, 0, "Kalamax, the Stormsire");
        let mica = put(&mut g, 0, "Mica, Reader of Ruins"); // sees what's cast, not copies
        put(&mut g, 0, "Sky Diamond");
        let b = bolt(&mut g, P1);
        let mut asked = 0;
        let c = hand(&mut g, 0, name);
        act(&mut g, Action::Cast(c));
        let mut p = pick(vec![on(b), P1]);
        run(&mut g, |g| {
            if asks(g) {
                asked += 1;
                Action::No
            } else {
                p(g)
            }
        });
        assert_eq!(obj(&g, k).counters, copies, "{name}, {casts} casts");
        assert_eq!(asked, 2, "{name}: the bolt and the spell, no copy was cast");
        assert_eq!(obj(&g, mica).zone, Zone::Battlefield);
    }
    // Radiate copies onto the stack at once, one for each other target.
    let mut g = game2();
    let k = put(&mut g, 0, "Kalamax, the Stormsire");
    put(&mut g, 1, "Fire Elemental");
    let b = bolt(&mut g, P1);
    let r = hand(&mut g, 0, "Radiate");
    act(&mut g, Action::Cast(r));
    run(&mut g, pick(vec![on(b)]));
    assert_eq!(life(&g), [37, 37]);
    assert_eq!(obj(&g, k).counters, 3); // Kalamax, the Elemental and seat 0
}

#[test]
fn copies_of_sorceries_and_abilities_dont_grow_kalamax() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kalamax, the Stormsire");
    let c = hand(&mut g, 0, "Faithless Looting");
    act(&mut g, Action::Cast(c));
    let t = hand(&mut g, 0, "Twincast");
    act(&mut g, Action::Cast(t));
    run(&mut g, pick(vec![on(c)]));
    let e = put(&mut g, 0, "Echo, Perceptive Prodigy");
    let b = put(&mut g, 0, "Walking Ballista");
    counters(&mut g, b, 2);
    use_at(&mut g, b, P1);
    use_at(&mut g, e, on(b));
    run(&mut g, pick(vec![P1]));
    assert_eq!((life(&g)[1], obj(&g, k).counters), (38, 0));
}

#[test]
fn parnesse_offers_the_copy_to_one_opponent() {
    for yes in [true, false] {
        let mut g = game_n(4);
        put(&mut g, 0, "Parnesse, the Subtle Brush");
        let b = bolt(&mut g, P1);
        let t = hand(&mut g, 0, "Twincast");
        act(&mut g, Action::Cast(t));
        act(&mut g, Action::Target(on(b)));
        advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
        act(&mut g, Action::Target(P1)); // Twincast's copy
                                         // "Up to one target opponent": no player but the opponents.
        let l = g.legal_actions();
        assert!(
            l.contains(&Action::Target(P2)) && !l.contains(&Action::Target(P0)),
            "{l:?}"
        );
        act(&mut g, Action::Target(P2));
        let mut asked = Vec::new();
        run(&mut g, |g| {
            let l = g.legal_actions();
            if let (Pending::Decide(q), true) = (g.pending, l.contains(&Action::Yes)) {
                asked.push(q);
                return if yes { Action::Yes } else { Action::No };
            }
            if let Pending::ChooseTarget(q) = g.pending {
                assert_eq!(q, 2, "seat 2 chooses its copy's target");
                return Action::Target(P3);
            }
            l[0]
        });
        assert_eq!(asked, [2]);
        assert_eq!(life(&g), [40, 34, 40, if yes { 37 } else { 40 }]);
    }
}

#[test]
fn parnesse_taxes_opponents_who_target_you_or_yours() {
    let mut g = game_n(4);
    let p = put(&mut g, 0, "Parnesse, the Subtle Brush");
    let mine = put(&mut g, 0, "Fire Elemental");
    let theirs = put(&mut g, 1, "Fire Elemental");
    // (target, whether seat 2 pays, seat 2's life after)
    for (t, taxed, pay, left) in [
        (P0, true, true, 36),
        (on(mine), true, false, 36),
        (on(p), true, true, 32),
        (on(theirs), false, true, 32),
        (P3, false, true, 32),
    ] {
        let b = hand(&mut g, 2, "Lightning Bolt");
        while g.pending != Pending::Priority(2) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Cast(b));
        act(&mut g, Action::Target(t));
        let mut asked = 0;
        run(&mut g, |g| {
            asked += 1;
            assert_eq!(g.pending, Pending::Decide(2));
            if pay {
                Action::Yes
            } else {
                Action::No
            }
        });
        assert_eq!((asked, life(&g)[2]), (i32::from(taxed), left), "{t:?}");
        assert_eq!(g.active, 0);
    }
    assert_eq!((life(&g)[0], life(&g)[3]), (37, 37));
    assert_eq!(
        (obj(&g, mine).damage, obj(&g, theirs).damage, obj(&g, p).damage),
        (0, 3, 3)
    );
    // Your own spells aren't taxed.
    bolt(&mut g, on(mine));
    run(&mut g, |g| panic!("asked {:?}", g.decision));
}

// ----------------------------------------------------------------------------- copying abilities

#[test]
fn tawnos_copies_an_artifacts_ability_even_once_its_gone() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tawnos, Urza's Apprentice");
    let echo = put(&mut g, 0, "Echo, Perceptive Prodigy");
    let e = put(&mut g, 1, "Fire Elemental");
    let b = put(&mut g, 0, "Walking Ballista");
    counters(&mut g, b, 1);
    use_at(&mut g, b, P1);
    assert_eq!(obj(&g, b).zone, Zone::Graveyard); // a 0/0
    use_at(&mut g, t, on(b));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = g.legal_actions();
        Action::Target(on(e))
    });
    assert!(offered.contains(&Action::Target(P0)) && offered.contains(&Action::Target(P1)));
    assert_eq!((life(&g)[1], obj(&g, e).damage), (39, 1));
    // An ability of a creature that isn't an artifact: Echo can copy it, Tawnos can't.
    turn_of(&mut g, 5, 0);
    let m = put(&mut g, 0, "Mogg Fanatic");
    use_at(&mut g, m, P1);
    assert!(!can_use(&g, t));
    use_at(&mut g, echo, on(m));
    run(&mut g, pick(vec![P1]));
    assert_eq!(life(&g)[1], 37);
}

#[test]
fn an_opponents_ability_isnt_yours_to_copy() {
    let mut g = game2();
    let e = put(&mut g, 0, "Echo, Perceptive Prodigy");
    let m = put(&mut g, 1, "Mogg Fanatic");
    act(&mut g, Action::PassPriority);
    use_at(&mut g, m, P0);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    assert!(!can_use(&g, e));
}

#[test]
fn the_player_picks_among_a_sources_abilities() {
    for (n, lives) in [(0, [38, 39]), (1, [39, 38])] {
        let mut g = game2();
        let t = put(&mut g, 0, "Tawnos, Urza's Apprentice");
        let b = put(&mut g, 0, "Walking Ballista");
        counters(&mut g, b, 4);
        use_at(&mut g, b, P1);
        use_at(&mut g, b, P0);
        use_at(&mut g, t, on(b));
        known(&g);
        assert_eq!(g.pending, Pending::Decide(0));
        assert_eq!(g.legal_actions(), [Action::Mode(0), Action::Mode(1)]); // the topmost first
        act(&mut g, Action::Mode(n));
        assert!(matches!(g.pending, Pending::Priority(0)));
        // The copy is offered new targets; its own is chosen again.
        let own = [P0, P1][n as usize];
        run(&mut g, pick(vec![own]));
        assert_eq!(life(&g), lives, "{n}");
    }
}

#[test]
fn a_copying_ability_does_nothing_once_the_ability_is_gone() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tawnos, Urza's Apprentice");
    let b = put(&mut g, 0, "Walking Ballista");
    counters(&mut g, b, 4);
    use_at(&mut g, b, P1);
    use_at(&mut g, t, on(b));
    let copying = g.items.len() - 1;
    let gone = g.items.remove(copying - 1);
    assert_eq!(gone.source, b);
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    assert_eq!(life(&g)[1], 40);
}

#[test]
fn gogo_master_of_mimicry_copies_x_times_and_isnt_copied() {
    let mut g = game2();
    let gogo = put(&mut g, 0, "Gogo, Master of Mimicry");
    let b = put(&mut g, 0, "Walking Ballista");
    counters(&mut g, b, 2);
    use_at(&mut g, b, P1);
    let l = g.legal_actions();
    assert!(!l.contains(&x_times(gogo, 0)) && l.contains(&x_times(gogo, 1)));
    put(&mut g, 0, "Rings of Brighthearth");
    act(&mut g, x_times(gogo, 3));
    act(&mut g, Action::Target(on(b)));
    // Rings would copy Gogo's ability: "this ability can't be copied".
    let mut chosen = 0;
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            chosen += 1;
            return Action::Target(P1);
        }
        yes_or_first(g)
    });
    assert_eq!((chosen, life(&g)[1]), (3, 36));
}

#[test]
fn scientist_supreme_pays_life_once_each_turn_on_your_turn() {
    let mut g = game2();
    let s = put(&mut g, 0, "Scientist Supreme of A.I.M.");
    let b = put(&mut g, 0, "Walking Ballista");
    counters(&mut g, b, 5);
    use_at(&mut g, b, P1);
    use_at(&mut g, s, on(b));
    assert_eq!(life(&g)[0], 38);
    assert!(!can_use(&g, s));
    run(&mut g, pick(vec![P1]));
    assert_eq!(life(&g)[1], 38);
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    use_at(&mut g, b, P1);
    assert!(!can_use(&g, s));
}

#[test]
fn mister_fantastic_copies_a_triggered_ability_twice() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mister Fantastic");
    let b = put(&mut g, 0, "Walking Ballista");
    counters(&mut g, b, 2);
    use_at(&mut g, b, P1);
    assert!(!can_use(&g, m)); // an activated ability
    settle(&mut g);
    let foes: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, "Fire Elemental")).collect();
    let k = hand(&mut g, 0, "Flametongue Kavu");
    act(&mut g, Action::Cast(k));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    act(&mut g, Action::Target(on(foes[0])));
    use_at(&mut g, m, on(k));
    run(&mut g, in_turn(vec![on(foes[1]), on(foes[2])]));
    assert!(foes.iter().all(|&f| obj(&g, f).zone == Zone::Graveyard));
    // No noncreature spell this turn: no card.
    let n = g.players[0].hand.len();
    to_step(&mut g, Step::Main2);
    assert_eq!(g.players[0].hand.len(), n);
}

/// The next of `want` for each target asked.
fn in_turn(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut want = want.into_iter();
    move |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(want.next().expect("another target")),
        _ => g.legal_actions()[0],
    }
}

#[test]
fn mister_fantastic_draws_after_a_noncreature_spell() {
    let mut g = game2();
    put(&mut g, 0, "Mister Fantastic");
    bolt(&mut g, P1);
    settle(&mut g);
    let n = g.players[0].hand.len();
    to_step(&mut g, Step::Main2);
    assert_eq!(g.players[0].hand.len(), n + 1);
}

/// A game where seat 0's commander is `name`.
fn commanded_by(name: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let (mine, other) = ([cid(name)], [cid("Ms. Bumbleflower")]);
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let defs = set("CMD").unwrap().defs.clone();
    let mut g = Game::new_commander_seats(defs, &[&plains, &plains], &[&mine, &other], options, 7, 0);
    g.auto_pass = false;
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for _ in 0..5 {
            put(&mut g, 0, land);
        }
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

#[test]
fn the_peregrine_dynamo_wants_another_legend_thats_no_commander() {
    // Kalamax's trigger, copied: two copies of the Bolt.
    let mut g = game2();
    let d = put(&mut g, 0, "The Peregrine Dynamo");
    let k = put(&mut g, 0, "Kalamax, the Stormsire");
    g.objects[k.0 as usize].tapped = true;
    bolt(&mut g, P1);
    use_at(&mut g, d, on(k));
    run(&mut g, pick(vec![P1]));
    assert_eq!((life(&g)[1], obj(&g, k).counters), (31, 2));
    // A source that isn't legendary.
    let mut g = game2();
    let d = put(&mut g, 0, "The Peregrine Dynamo");
    let m = put(&mut g, 0, "Mogg Fanatic");
    use_at(&mut g, m, P1);
    assert!(!can_use(&g, d));
    // A commander.
    let mut g = commanded_by("Kalamax, the Stormsire");
    let d = put(&mut g, 0, "The Peregrine Dynamo");
    let k = g.commanders[0].expect("a commander");
    act(&mut g, Action::Cast(k));
    settle(&mut g);
    assert_eq!(obj(&g, k).zone, Zone::Battlefield);
    g.objects[k.0 as usize].tapped = true;
    bolt(&mut g, P1);
    assert_eq!(g.items.len(), 2);
    assert!(!can_use(&g, d));
}

#[test]
fn radiant_performer_spreads_a_spell() {
    let mut g = game_n(4);
    let e = put(&mut g, 2, "Fire Elemental");
    let b = bolt(&mut g, P1);
    let r = hand(&mut g, 0, "Radiant Performer");
    act(&mut g, Action::Cast(r));
    run(&mut g, pick(vec![on(b)]));
    // Each other player, the Elemental, and the Performer itself.
    assert_eq!(life(&g), [37, 37, 37, 37]);
    assert_eq!((obj(&g, e).damage, obj(&g, r).zone), (3, Zone::Graveyard));
}

#[test]
fn radiant_performer_spreads_an_ability_whose_source_is_gone() {
    let mut g = game_n(4);
    let e = put(&mut g, 2, "Fire Elemental");
    let m = put(&mut g, 0, "Mogg Fanatic");
    use_at(&mut g, m, P2);
    let r = hand(&mut g, 0, "Radiant Performer");
    act(&mut g, Action::Cast(r));
    run(&mut g, pick(vec![on(m)]));
    assert_eq!(life(&g), [39, 39, 39, 39]);
    assert_eq!((obj(&g, e).damage, obj(&g, r).damage), (1, 1));
}

#[test]
fn radiant_performer_needs_to_be_cast_from_hand() {
    let mut g = game2();
    let b = bolt(&mut g, P1);
    let r = exiled(&mut g, 0, "Radiant Performer");
    act(&mut g, Action::Cast(r));
    run(&mut g, pick(vec![on(b)]));
    assert_eq!(life(&g), [40, 37]);
}

#[test]
fn ashnod_copies_abilities_paid_for_with_a_sacrifice() {
    for yes in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Ashnod the Uncaring");
        let m = put(&mut g, 0, "Mogg Fanatic");
        use_at(&mut g, m, P1);
        run(&mut g, |g| {
            let l = g.legal_actions();
            match (l.contains(&Action::Yes), yes) {
                (true, true) => Action::Yes,
                (true, false) => Action::No,
                _ => Action::Target(P1),
            }
        });
        assert_eq!(life(&g)[1], if yes { 38 } else { 39 });
    }
    // A creature sacrificed for mana, and a cost with no sacrifice: nothing triggers.
    let mut g = game2();
    put(&mut g, 0, "Ashnod the Uncaring");
    let altar = put(&mut g, 0, "Ashnod's Altar");
    let m = put(&mut g, 0, "Mogg Fanatic");
    act(&mut g, Action::ActivateWith(altar, 0, m));
    let b = put(&mut g, 0, "Walking Ballista");
    counters(&mut g, b, 2);
    use_at(&mut g, b, P1);
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    assert_eq!(life(&g)[1], 39);
}

#[test]
fn verrak_pays_the_life_again() {
    for yes in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Verrak, Warped Sengir");
        let d = put(&mut g, 0, "Griselbrand");
        let n = g.players[0].hand.len();
        act(&mut g, Action::Activate(d, 0));
        run(&mut g, if yes { yes_or_first } else { no_or_first });
        let (left, cards) = if yes { (26, 14) } else { (33, 7) };
        assert_eq!((life(&g)[0], g.players[0].hand.len() - n), (left, cards));
    }
    // Life for the mana of the cost (K'rrik's {B}) was paid to activate it too.
    let mut g = game2();
    put(&mut g, 0, "Verrak, Warped Sengir");
    put(&mut g, 0, "K'rrik, Son of Yawgmoth");
    let t = put(&mut g, 0, "Twisted Abomination");
    let n = ability(&g, t, |a| a.mana.colored[2] == 1);
    act(&mut g, Action::Activate(t, n));
    let two = |g: &Game| {
        let l = g.legal_actions();
        let most = l.iter().copied().rfind(|a| matches!(a, Action::Amount(_)));
        most.unwrap_or_else(|| yes_or_first(g))
    };
    run(&mut g, two);
    assert_eq!(life(&g)[0], 36);
}

// --------------------------------------------------------------------------------- legend rule

#[test]
fn cadric_keeps_the_legendary_token() {
    let mut g = game2();
    put(&mut g, 0, "Cadric, Soul Kindler");
    let k = hand(&mut g, 0, "Kalamax, the Stormsire");
    cast_with(&mut g, k, yes_or_first);
    let t = tokens(&g, 0, "Kalamax, the Stormsire");
    assert_eq!((t.len(), obj(&g, k).zone), (1, Zone::Battlefield));
    assert!(g.types_of(t[0]).legendary && g.keywords(t[0]).has(Keywords::HASTE));
    // Two that aren't tokens: the rule is still there for them.
    let again = hand(&mut g, 0, "Kalamax, the Stormsire");
    cast_with(&mut g, again, no_or_first);
    assert_eq!(named(&g, 0, "Kalamax, the Stormsire").len(), 2);
    assert_eq!(obj(&g, t[0]).zone, Zone::Battlefield);
    advance(&mut g, |g| g.turn == 4);
    assert!(tokens(&g, 0, "Kalamax, the Stormsire").is_empty());
}

#[test]
fn cadric_only_helps_its_controller() {
    let mut g = game_n(4);
    put(&mut g, 2, "Cadric, Soul Kindler");
    let k = put(&mut g, 0, "Kalamax, the Stormsire");
    let c = hand(&mut g, 0, "Irenicus's Vile Duplication"); // an existing token copy, not legendary
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![on(k)]));
    assert_eq!(named(&g, 0, "Kalamax, the Stormsire").len(), 2);
    let again = hand(&mut g, 0, "Kalamax, the Stormsire");
    cast_with(&mut g, again, first);
    assert_eq!(obj(&g, k).zone, Zone::Graveyard);
}

#[test]
fn spider_verse_copies_one_spell_a_turn_from_elsewhere() {
    let mut g = game_with(2, 10);
    put(&mut g, 0, "Spider-Verse");
    bolt(&mut g, P1);
    run(&mut g, |g| panic!("asked {:?}", g.decision)); // from hand
    let e = exiled(&mut g, 0, "Fire Elemental");
    act(&mut g, Action::Cast(e));
    run(&mut g, no_or_first); // declined: it may still copy the next one
    assert!(tokens(&g, 0, "Fire Elemental").is_empty());
    let s = exiled(&mut g, 0, "Arasta of the Endless Web");
    act(&mut g, Action::Cast(s));
    run(&mut g, yes_or_first);
    let t = tokens(&g, 0, "Arasta of the Endless Web");
    assert_eq!((t.len(), obj(&g, s).zone), (1, Zone::Battlefield)); // both Spiders stay
    assert!(g.keywords(t[0]).has(Keywords::HASTE) && !g.keywords(s).has(Keywords::HASTE));
    let b = exiled(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(P1));
    run(&mut g, |g| panic!("asked {:?}", g.decision)); // once each turn
    assert_eq!(life(&g)[1], 34);
    // Not a Spider: the legend rule applies.
    for _ in 0..2 {
        let k = hand(&mut g, 0, "Kalamax, the Stormsire");
        cast_with(&mut g, k, first);
    }
    assert_eq!(named(&g, 0, "Kalamax, the Stormsire").len(), 1);
}

// ------------------------------------------------------------------------- nothing else changes

/// Spells, abilities, copies, equipping, the legend rule, dying and combat with existing cards, and
/// what came of it. With `extra` one of this lane's cards is in seat 1's library.
fn a_game(extra: bool) -> (bool, Vec<String>) {
    let mut g = game2();
    if extra {
        g.add_card(1, cid("Tawnos, Urza's Apprentice"), Zone::Library);
    }
    let mut log = Vec::new();
    let mut note = |g: &Game| {
        let stats: Vec<(i32, i32, i32, bool)> = g
            .permanents(0)
            .chain(g.permanents(1))
            .map(|x| (g.power(x), g.toughness(x), obj(g, x).counters, obj(g, x).tapped))
            .collect();
        log.push(format!("{:?} {stats:?} {}", life(g), g.players[0].hand.len()));
    };
    let ballista = put(&mut g, 0, "Walking Ballista");
    counters(&mut g, ballista, 3);
    let engine = put(&mut g, 0, "Lithoform Engine");
    put(&mut g, 0, "Rings of Brighthearth");
    let e = put(&mut g, 0, "Fire Elemental");
    use_at(&mut g, ballista, P1);
    run(&mut g, yes_pick(vec![P1])); // Rings copies it
    note(&g);
    use_at(&mut g, ballista, P1);
    let n = ability(&g, engine, |a| {
        a.ability.targets.first().is_some_and(|f| f.abilities)
    });
    act(&mut g, Action::Activate(engine, n));
    act(&mut g, Action::Target(on(ballista)));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::No, Action::Target(P1)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    note(&g);
    let b = bolt(&mut g, P1);
    let t = hand(&mut g, 0, "Twincast");
    act(&mut g, Action::Cast(t));
    run(&mut g, pick(vec![on(b), P1]));
    note(&g);
    let greaves = put(&mut g, 0, "Lightning Greaves");
    use_at(&mut g, greaves, on(e));
    run(&mut g, no_or_first);
    let m = put(&mut g, 0, "Mogg Fanatic");
    use_at(&mut g, m, P1);
    run(&mut g, no_or_first);
    let r = graveyard(&mut g, 0, "Lightning Bolt");
    assert_eq!(obj(&g, r).zone, Zone::Graveyard);
    let c = hand(&mut g, 0, "Boon of the Wish-Giver");
    let n = ability(&g, c, |a| a.from_hand_discard);
    act(&mut g, Action::Activate(c, n));
    run(&mut g, no_or_first);
    note(&g);
    for _ in 0..2 {
        let y = hand(&mut g, 0, "Yawgmoth, Thran Physician");
        cast_with(&mut g, y, first);
    }
    assert_eq!(named(&g, 0, "Yawgmoth, Thran Physician").len(), 1);
    note(&g);
    attack(&mut g, &[e], 1);
    turn_of(&mut g, 5, 0);
    note(&g);
    (g.w4c2.on, log)
}

#[test]
fn existing_cards_play_the_same_at_every_hook() {
    let (without, with) = (a_game(false), a_game(true));
    assert!(!without.0 && with.0);
    assert_eq!(without.1, with.1);
    assert!(without.1[0].starts_with("[40, 38]"), "{}", without.1[0]);
    assert!(without.1[1].starts_with("[40, 36]"), "{}", without.1[1]);
    assert!(without.1[2].starts_with("[40, 30]"), "{}", without.1[2]);
}

#[test]
fn a_copied_trigger_keeps_what_its_about_and_chooses_its_target() {
    // Warstorm Surge: "it deals damage equal to its power to any target".
    let mut g = game_with(4, 10);
    let surge = put(&mut g, 0, "Warstorm Surge");
    let gogo = put(&mut g, 0, "Gogo, Master of Mimicry");
    let c = hand(&mut g, 0, "Fire Elemental");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
    act(&mut g, Action::Target(P1));
    act(&mut g, x_times(gogo, 2));
    act(&mut g, Action::Target(on(surge)));
    run(&mut g, in_turn(vec![P2, P3]));
    assert_eq!(life(&g), [40, 35, 35, 35]);
}

#[test]
fn radiant_performer_spreads_a_trigger_that_is_about_something() {
    let mut g = game_with(4, 10);
    let surge = put(&mut g, 0, "Warstorm Surge");
    let c = hand(&mut g, 0, "Fire Elemental");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
    act(&mut g, Action::Target(P1));
    let r = hand(&mut g, 0, "Radiant Performer");
    act(&mut g, Action::Cast(r));
    // The Performer sets off the Surge too: 2 more at seat 2.
    let mut targets = 0;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            targets += 1;
            let a = [Action::Target(on(surge)), Action::Target(P2)];
            return a.into_iter().find(|a| l.contains(a)).unwrap();
        }
        if asks(g) {
            known(g);
            return Action::Mode(1); // the Elemental's trigger, under the Performer's
        }
        l[0]
    });
    assert_eq!(targets, 2);
    assert_eq!(life(&g), [35, 35, 33, 35]);
    assert_eq!(
        (obj(&g, c).zone, obj(&g, r).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn ashnod_copies_an_ability_that_sacrificed_another_creature() {
    let mut g = game2();
    put(&mut g, 0, "Ashnod the Uncaring");
    let boss = hand(&mut g, 0, "Siege-Gang Commander");
    cast_with(&mut g, boss, first);
    let goblin = tokens(&g, 0, "Goblin")[0];
    let n = targeted(&g, boss);
    act(&mut g, Action::ActivateWith(boss, n, goblin));
    act(&mut g, Action::Target(P1));
    run(&mut g, yes_pick(vec![P1]));
    assert_eq!((life(&g)[1], tokens(&g, 0, "Goblin").len()), (36, 2));
}

#[test]
fn parnesse_and_a_copied_permanent_spell() {
    // Brass Knuckles copies itself; seat 2 copies that copy, and gets a token of its own.
    let mut g = game_n(4);
    put(&mut g, 0, "Parnesse, the Subtle Brush");
    let k = hand(&mut g, 0, "Brass Knuckles");
    cast_with(&mut g, k, yes_pick(vec![P2]));
    let n: Vec<usize> = (0..4).map(|p| named(&g, p, "Brass Knuckles").len()).collect();
    assert_eq!(n, [2, 0, 1, 0]);
    assert_eq!(tokens(&g, 2, "Brass Knuckles").len(), 1);
    assert!(!g.objects.iter().any(|o| o.zone == Zone::Stack));
}

// ------------------------------------------------------------------------------- after the review

/// Casts Dominion Saboteur as a copy of `of`.
fn saboteur_of(g: &mut Game, of: ObjId) -> ObjId {
    let s = hand(g, 0, "Dominion Saboteur");
    clone_of(g, s, of);
    assert_eq!(obj(g, s).zone, Zone::Battlefield);
    assert_eq!(g.def_of(s).name, g.def_of(of).name);
    s
}

#[test]
fn dominion_saboteurs_counters_come_on_top_of_the_copied_cards_own() {
    let mut g = game2();
    let hermit = put(&mut g, 1, "Deep Forest Hermit"); // vanishing 3
    g.objects[hermit.0 as usize].time_counters = 2;
    let s = saboteur_of(&mut g, hermit);
    assert_eq!((obj(&g, s).time_counters, obj(&g, hermit).time_counters), (5, 2));
    let mut g = game2();
    let spark = put(&mut g, 1, "The Aetherspark");
    let printed = g.def_of(spark).loyalty.expect("loyalty");
    g.objects[spark.0 as usize].loyalty = 3;
    let s = saboteur_of(&mut g, spark);
    assert_eq!((obj(&g, s).loyalty, obj(&g, spark).loyalty), (printed + 3, 3));
}

#[test]
fn dominion_saboteurs_counters_are_doubled_whatever_their_kind() {
    let mut g = game2();
    put(&mut g, 0, "Doubling Season");
    let e = put(&mut g, 1, "Fire Elemental"); // 5/4
    counters(&mut g, e, -1);
    g.objects[e.0 as usize].stun = 1;
    let s = saboteur_of(&mut g, e);
    assert_eq!((obj(&g, s).counters, obj(&g, s).stun), (-2, 2));
    assert_eq!((g.power(s), g.toughness(s)), (3, 2));
}

/// The targets of the copies of spells on the stack, the bottom one first.
fn copies_on_stack(g: &Game) -> Vec<String> {
    g.items
        .iter()
        .filter(|i| i.kind == bolt_core::game::StackKind::SpellCopy)
        .map(|i| format!("{:?}", i.targets))
        .collect()
}

/// A Bolt at seat 1, spread by `name` with seat 0 always giving the answer `last` or first in the
/// list; the copies then on the stack, and how often it was asked.
fn spread(name: &str, last: bool) -> (Game, Vec<String>, usize) {
    let mut g = game_n(4);
    let b = bolt(&mut g, P1);
    let r = hand(&mut g, 0, name);
    act(&mut g, Action::Cast(r));
    let mut asked = 0;
    let mut guard = 0;
    while copies_on_stack(&g).is_empty() || asks(&g) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let a = if asks(&g) {
            known(&g);
            assert_eq!(g.pending, Pending::Decide(0));
            asked += 1;
            l[if last { l.len() - 1 } else { 0 }]
        } else if l.contains(&Action::Target(on(b))) {
            Action::Target(on(b))
        } else {
            Action::PassPriority
        };
        act(&mut g, a);
    }
    let copies = copies_on_stack(&g);
    (g, copies, asked)
}

#[test]
fn the_copies_go_onto_the_stack_in_the_order_you_choose() {
    // Radiate: seats 0, 2 and 3. The Performer: itself too.
    for (name, n) in [("Radiate", 3), ("Radiant Performer", 4)] {
        let (_, up, asked) = spread(name, false);
        assert_eq!(
            (up.len(), asked),
            (n, n - 1),
            "{name}: the last one needs no answer"
        );
        let (mut g, mut down, _) = spread(name, true);
        assert_ne!(up, down);
        down.reverse();
        assert_eq!(up, down, "{name}");
        settle(&mut g);
        assert_eq!(life(&g), [37, 37, 37, 37], "{name}");
    }
}

#[test]
fn the_order_isnt_asked_when_it_cant_matter() {
    // One copy.
    let mut g = game2();
    let b = bolt(&mut g, P1);
    let r = hand(&mut g, 0, "Radiate");
    act(&mut g, Action::Cast(r));
    let mut p = pick(vec![on(b)]);
    run(&mut g, |g| {
        assert!(!asks(g));
        p(g)
    });
    assert_eq!(life(&g), [37, 37]);
    // Three tokens nothing tells apart; then one of them is tapped.
    for tapped in [false, true] {
        let mut g = game_with(2, 10);
        let boss = hand(&mut g, 0, "Siege-Gang Commander");
        cast_with(&mut g, boss, first);
        let goblins = tokens(&g, 0, "Goblin");
        assert_eq!(goblins.len(), 3);
        g.objects[goblins[2].0 as usize].tapped = tapped;
        let c = hand(&mut g, 0, "Giant Growth");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(on(boss)));
        let r = hand(&mut g, 0, "Radiate");
        act(&mut g, Action::Cast(r));
        let mut asked = 0;
        let mut p = pick(vec![on(c)]);
        run(&mut g, |g| {
            asked += usize::from(asks(g));
            p(g)
        });
        assert_eq!(asked, if tapped { 2 } else { 0 });
        for x in goblins {
            assert_eq!(g.power(x), 4);
        }
    }
}

#[test]
fn conceding_while_ordering_the_copies_ends_them() {
    let mut g = game_n(4);
    let b = bolt(&mut g, P1);
    let r = hand(&mut g, 0, "Radiate");
    act(&mut g, Action::Cast(r));
    let mut guard = 0;
    while !asks(&g) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let a = Action::Target(on(b));
        act(&mut g, if l.contains(&a) { a } else { Action::PassPriority });
    }
    act(&mut g, Action::Mode(0));
    assert!(asks(&g));
    g.concede(0);
    assert!(!asks(&g) && copies_on_stack(&g).is_empty());
    assert!(!g.is_over() && g.pending.player().is_some_and(|q| q != 0));
    settle(&mut g);
    assert_eq!(life(&g)[1..], [40, 40, 40]);
}

#[test]
fn renegade_bull_counts_the_half_that_was_cast_even_once_its_gone() {
    // Fire // Ice: {1}{R} and {1}{U}.
    for (countered, right) in [(false, false), (true, false), (true, true)] {
        let mut g = game2();
        let bull = put(&mut g, 0, "Renegade Bull");
        let c = hand(&mut g, 0, "Fire // Ice");
        if right {
            let land = named(&g, 1, "Plains")[0];
            act(&mut g, Action::CastOmen(c));
            act(&mut g, Action::Target(on(land)));
        } else {
            act(&mut g, Action::Cast(c));
            while matches!(g.pending, Pending::ChooseTarget(_) | Pending::Divide(_)) {
                let l = g.legal_actions();
                let one = Action::Target(P1);
                let done = l.iter().copied().find(|a| !matches!(a, Action::Target(_)));
                act(
                    &mut g,
                    if l.contains(&one) {
                        one
                    } else {
                        done.unwrap_or(l[0])
                    },
                );
            }
        }
        if countered {
            act(&mut g, Action::PassPriority);
            let k = hand(&mut g, 1, "Counterspell");
            act(&mut g, Action::Cast(k));
            act(&mut g, Action::Target(on(c)));
            act(&mut g, Action::PassPriority);
            act(&mut g, Action::PassPriority);
            assert_eq!(obj(&g, c).zone, Zone::Graveyard);
            assert_eq!(g.power(bull), 0, "its trigger is still there");
        }
        settle(&mut g);
        assert_eq!(g.power(bull), 2, "countered: {countered}, Ice: {right}");
    }
}

#[test]
fn kalamax_blinked_in_response_was_still_tapped() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kalamax, the Stormsire");
    g.objects[k.0 as usize].tapped = true;
    bolt(&mut g, P1);
    let c = hand(&mut g, 0, "Cloudshift");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(on(k)));
    run(&mut g, pick(vec![P1]));
    assert_eq!((obj(&g, k).zone, obj(&g, k).tapped), (Zone::Battlefield, false));
    assert_eq!(life(&g)[1], 34, "the Bolt and its copy");
}

#[test]
fn a_copied_trigger_chooses_a_target_without_a_card_of_this_lane() {
    let mut g = game_with(4, 10);
    let surge = put(&mut g, 0, "Warstorm Surge");
    let engine = put(&mut g, 0, "Lithoform Engine");
    let c = hand(&mut g, 0, "Fire Elemental");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
    act(&mut g, Action::Target(P1));
    use_at(&mut g, engine, on(surge));
    assert!(!g.w4c2.on);
    run(&mut g, pick(vec![P2]));
    assert_eq!(life(&g), [40, 35, 35, 40]);
}

#[test]
fn a_copied_adventure_makes_no_token_without_a_card_of_this_lane() {
    let mut g = game2();
    put(&mut g, 0, "Swarm Intelligence");
    let a = put(&mut g, 1, "Letter of Acceptance");
    let b = put(&mut g, 1, "Lithoform Engine");
    let c = hand(&mut g, 0, "Embereth Shieldbreaker // Battle Display");
    act(&mut g, Action::CastOmen(c));
    act(&mut g, Action::Target(on(a)));
    assert!(!g.w4c2.on);
    run(&mut g, yes_pick(vec![on(b)]));
    assert_eq!(
        (obj(&g, a).zone, obj(&g, b).zone),
        (Zone::Graveyard, Zone::Graveyard),
        "the spell and its copy"
    );
    assert_eq!(obj(&g, c).zone, Zone::Exile);
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).creature).count(), 0);
}

#[test]
fn the_peregrine_dynamo_cant_copy_its_own_ability() {
    let mut g = game2();
    let d = put(&mut g, 0, "The Peregrine Dynamo");
    let k = put(&mut g, 0, "Kalamax, the Stormsire");
    g.objects[k.0 as usize].tapped = true;
    bolt(&mut g, P1);
    use_at(&mut g, d, on(k));
    g.objects[d.0 as usize].tapped = false;
    let n = targeted(&g, d);
    act(&mut g, Action::Activate(d, n));
    assert_eq!(object_targets(&g), [k], "both are there, one is another's");
}

#[test]
fn cadric_asks_for_another_nontoken_legend_only() {
    let mut g = game_with(2, 12);
    let offers = |g: &mut Game, name: &str| {
        let c = hand(g, 0, name);
        let mut n = 0;
        act(g, Action::Cast(c));
        run(g, |g| {
            let l = g.legal_actions();
            n += usize::from(l.contains(&Action::Yes));
            yes_or_first(g)
        });
        assert_eq!(obj(g, c).zone, Zone::Battlefield);
        n
    };
    assert_eq!(offers(&mut g, "Cadric, Soul Kindler"), 0, "himself");
    assert_eq!(offers(&mut g, "Fire Elemental"), 0, "not legendary");
    // Once: not again for the legendary token it makes.
    assert_eq!(offers(&mut g, "Kalamax, the Stormsire"), 1);
    assert_eq!(tokens(&g, 0, "Kalamax, the Stormsire").len(), 1);
    assert_eq!(tokens(&g, 0, "Fire Elemental").len(), 0);
}

#[test]
fn parnesse_taxes_abilities_and_each_target_of_a_spell() {
    let mut g = game_n(4);
    put(&mut g, 0, "Parnesse, the Subtle Brush");
    let mine = put(&mut g, 0, "Fire Elemental");
    let m = put(&mut g, 2, "Mogg Fanatic");
    let taxed = |g: &mut Game| {
        let mut asked = 0;
        run(g, |g| {
            asked += 1;
            assert_eq!(g.pending, Pending::Decide(2));
            Action::Yes
        });
        asked
    };
    let to_seat_2 = |g: &mut Game| {
        while g.pending != Pending::Priority(2) {
            act(g, Action::PassPriority);
        }
    };
    to_seat_2(&mut g);
    use_at(&mut g, m, on(mine));
    assert_eq!((taxed(&mut g), life(&g)[2], obj(&g, mine).damage), (1, 36, 1));
    // Fire at seat 0 and at a creature of theirs: once for each.
    let c = hand(&mut g, 2, "Fire // Ice");
    to_seat_2(&mut g);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(P0));
    act(&mut g, Action::Target(on(mine)));
    assert_eq!(g.pending, Pending::Divide(2));
    act(&mut g, Action::Amount(1));
    assert_eq!((taxed(&mut g), life(&g)[2]), (2, 28));
    assert_eq!((life(&g)[0], obj(&g, mine).damage), (39, 2));
}
