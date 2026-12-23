//! Push 4 core, lane FLIP. Scripts in src/scripts/w4_c_flip.rs, engine in bolt-core/src/game/w4c_flip.rs.
//! Helpers copied from tests/w3_s18.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Ability, Effect, Filter};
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

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn t(id: ObjId) -> Vec<Target> {
    vec![Target::Object(id)]
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes to the declare attackers step, then attacks each `(creature, seat)`, stopping there.
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance_to_attacks(g);
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn advance_to_attacks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// `declare`, unblocked, answering with `f`, up to Main2.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    declare(g, attacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn murder(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
}

/// To the end step of seat 0's turn, everything there resolved.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
}

// ---------------------------------------------------------------- this lane's helpers

/// A creature that came in this turn (summoning sick).
fn fresh(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].since_turn = g.turn;
    id
}

fn has(g: &Game, id: ObjId, k: Keywords) -> bool {
    g.keywords(id).has(k)
}

/// Activates `id`'s one ability that's legal now, answering with `f`, and resolves everything.
fn use_it(g: &mut Game, id: ObjId, f: impl FnMut(&Game) -> Action) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if *x == id))
        .unwrap_or_else(|| panic!("no ability of {}", g.def_of(id).name));
    act(g, a);
    run(g, f);
}

/// The cards offered by `Pick` now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn blockers_step(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// The rest of combat with no more blocks, up to Main2.
fn finish_combat(g: &mut Game) {
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn block(blocker: ObjId, attacker: ObjId) -> Action {
    Action::Block { blocker, attacker }
}

/// Four seats in one combat, nobody with lands (but `k` of each).
fn four(k: usize) -> Game {
    let mut g = game_with(4, k);
    g.multi_combat = true;
    g
}

fn ok(g: &Game) {
    g.check_invariants().unwrap_or_else(|e| panic!("{e}"));
}

// ---------------------------------------------------------------- this lane's helpers

/// Sorted, for comparing.
fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort_unstable_by_key(|x| x.0);
    v
}

/// Answers targets with `want`, "you may" with yes, anything else with the first legal action.
fn yes_and(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if can(g, Action::Yes) {
            Action::Yes
        } else {
            p(g)
        }
    }
}

/// Passes until seat `p` is asked for a target.
fn until_target(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::ChooseTarget(p));
}

/// Destroys `victim` with Murder, wherever it goes.
fn kill(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_ne!(g.obj(victim).zone, Zone::Battlefield);
}

fn disenchant(g: &mut Game, victim: ObjId) {
    let c = hand(g, 0, "Disenchant");
    cast_with(g, c, pick(t(victim)));
    assert_ne!(g.obj(victim).zone, Zone::Battlefield);
}

const NEZUMI: &str = "Nezumi Graverobber // Nighteyes the Desecrator";
const NIGHTEYES: &str = "Nighteyes the Desecrator";
const BLACK: [bool; 5] = [false, false, true, false, false];

/// Activates `id`'s ability at `victim`, leaving it on the stack.
fn aim(g: &mut Game, id: ObjId, victim: ObjId) {
    act(g, Action::Activate(id, 0));
    act(g, Action::Target(Target::Object(victim)));
}

/// Resolves the top of the stack.
fn resolve_one(g: &mut Game) {
    let n = g.items.len();
    while g.items.len() >= n {
        act(g, Action::PassPriority);
    }
}

/// Four seats; seat 0's Nezumi Graverobber, there since before this turn.
fn graverobber() -> (Game, ObjId) {
    let mut g = four(5);
    let rat = put(&mut g, 0, NEZUMI);
    (g, rat)
}

/// Flips `rat` with its own ability, on a card in seat 2's graveyard.
fn flip(g: &mut Game, rat: ObjId) {
    let last = graveyard(g, 2, "Mind Stone");
    aim(g, rat, last);
    settle(g);
    assert!(is_nighteyes(g, rat));
}

fn is_nighteyes(g: &Game, id: ObjId) -> bool {
    let (d, t) = (g.def_of(id), g.types_of(id));
    let up = d.name == NIGHTEYES;
    assert_eq!(t.legendary, up);
    assert_eq!(g.has_subtype(id, "Wizard"), up);
    assert_eq!(g.has_subtype(id, "Rogue"), !up);
    assert!(t.creature && g.has_subtype(id, "Rat"));
    up
}

#[test]
fn it_flips_once_that_opponents_graveyard_is_empty() {
    let (mut g, rat) = graverobber();
    supported(NEZUMI);
    let (a, b) = (graveyard(&mut g, 1, "Mind Stone"), graveyard(&mut g, 1, "Shock"));
    let only = graveyard(&mut g, 2, "Grizzly Bears");
    let mine = graveyard(&mut g, 0, "Shock");
    assert!(!is_nighteyes(&g, rat));
    assert_eq!(pt(&g, rat), (2, 1));
    act(&mut g, Action::Activate(rat, 0));
    assert_eq!(
        sorted(object_targets(&g)),
        sorted(vec![a, b, only]),
        "not {mine:?}"
    );
    act(&mut g, Action::Target(Target::Object(a)));
    settle(&mut g);
    assert_eq!(g.obj(a).zone, Zone::Exile);
    assert!(!is_nighteyes(&g, rat), "seat 1 has another card there");
    let cost = g.def_of(rat).cost;
    aim(&mut g, rat, only);
    settle(&mut g);
    assert_eq!(g.obj(only).zone, Zone::Exile);
    assert!(is_nighteyes(&g, rat), "only that graveyard counts");
    assert_eq!(pt(&g, rat), (4, 2));
    assert_eq!(g.colors_of(rat), BLACK, "its color stays");
    assert_eq!(g.def_of(rat).cost, cost, "and its mana cost");
    assert!(!g.obj(rat).transformed);
    ok(&g);
    turn_of(&mut g, 7, 0);
    assert!(is_nighteyes(&g, rat), "for good");
}

#[test]
fn nighteyes_takes_a_creature_card_from_any_graveyard() {
    let (mut g, rat) = graverobber();
    flip(&mut g, rat);
    let angel = graveyard(&mut g, 3, "Serra Angel");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Shock");
    act(&mut g, Action::Activate(rat, 0));
    assert_eq!(sorted(object_targets(&g)), sorted(vec![angel, bears]));
    act(&mut g, Action::Target(Target::Object(angel)));
    settle(&mut g);
    assert_eq!(
        (g.obj(angel).zone, g.obj(angel).controller),
        (Zone::Battlefield, 0)
    );
    assert!(is_nighteyes(&g, rat));
    ok(&g);
}

#[test]
fn counters_auras_damage_and_tapping_stay() {
    let (mut g, rat) = graverobber();
    let rancor = hand(&mut g, 0, "Rancor");
    cast_with(&mut g, rancor, pick(t(rat)));
    let o = &mut g.objects[rat.0 as usize];
    (o.counters, o.damage, o.tapped) = (1, 1, true);
    let zcc = o.zcc;
    assert_eq!(pt(&g, rat), (5, 2));
    flip(&mut g, rat);
    assert_eq!(pt(&g, rat), (7, 3));
    let o = g.obj(rat);
    assert_eq!((o.counters, o.damage, o.tapped, o.zcc), (1, 1, true, zcc));
    assert_eq!(g.obj(rancor).attached_to, Some((rat, zcc)));
    assert!(has(&g, rat, Keywords::TRAMPLE));
}

#[test]
fn it_forgets_as_it_leaves() {
    for spell in ["Unsummon", "Murder"] {
        let (mut g, rat) = graverobber();
        flip(&mut g, rat);
        let c = hand(&mut g, 0, spell);
        cast_with(&mut g, c, pick(t(rat)));
        assert_ne!(g.obj(rat).zone, Zone::Battlefield);
        assert!(!is_nighteyes(&g, rat), "only the upper half");
        assert_eq!(g.def_of(rat).power, 2);
        if spell == "Unsummon" {
            cast_with(&mut g, rat, first);
            assert_eq!(g.obj(rat).zone, Zone::Battlefield);
            assert!(!is_nighteyes(&g, rat));
            assert_eq!(pt(&g, rat), (2, 1));
            flip(&mut g, rat); // and it can flip again
        }
        ok(&g);
    }
}

#[test]
fn flipping_isnt_transforming() {
    // "Transform target creature", on either half.
    let mut g = four(5);
    let mut defs = (*g.defs).clone();
    let turn = Effect::LaneLpPa(bolt_core::LpPaEffect::TransformSlot(0));
    defs[cid("Shock")].spell = Some(Ability::new(vec![Filter::CREATURE], vec![turn]));
    g.defs = std::sync::Arc::new(defs);
    let rat = put(&mut g, 0, NEZUMI);
    for flipped in [false, true] {
        if flipped {
            flip(&mut g, rat);
        }
        let shock = hand(&mut g, 0, "Shock");
        cast_with(&mut g, shock, pick(t(rat)));
        assert_eq!(is_nighteyes(&g, rat), flipped);
        assert!(!g.obj(rat).transformed);
    }
}

#[test]
fn a_token_copy_of_nighteyes_is_a_graverobber_that_flips_itself() {
    let (mut g, rat) = graverobber();
    flip(&mut g, rat);
    let c = hand(&mut g, 0, "Cackling Counterpart");
    cast_with(&mut g, c, pick(t(rat)));
    let made: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(made.len(), 1);
    let copy = made[0];
    assert!(!is_nighteyes(&g, copy), "the flipped status isn't copied");
    assert_eq!(pt(&g, copy), (2, 1));
    assert!(is_nighteyes(&g, rat));
    // It has the whole card, so it can flip; then there are two legends of one name.
    let last = graveyard(&mut g, 1, "Shock");
    aim(&mut g, copy, last);
    settle(&mut g);
    let left = [rat, copy].map(|x| g.obj(x).zone == Zone::Battlefield);
    assert_eq!(left.iter().filter(|&&x| x).count(), 1, "the legend rule");
    ok(&g);
}

#[test]
fn becoming_a_copy_it_keeps_its_own_flipped_status() {
    let (mut g, rat) = graverobber();
    flip(&mut g, rat);
    let elf = put(&mut g, 0, "Elvish Mystic");
    let other = put(&mut g, 1, NEZUMI); // not flipped
    let bears = put(&mut g, 2, "Grizzly Bears");
    let mirror = hand(&mut g, 0, "Mirrorform");
    cast_with(&mut g, mirror, pick(t(other)));
    assert!(!is_nighteyes(&g, other));
    assert!(!is_nighteyes(&g, elf), "a copy that isn't flipped");
    assert!(is_nighteyes(&g, rat), "a copy that is");
    turn_of(&mut g, 7, 0);
    let mirror = hand(&mut g, 0, "Mirrorform");
    cast_with(&mut g, mirror, pick(t(bears)));
    assert_eq!(g.def_of(rat).name, "Grizzly Bears");
    assert_eq!(pt(&g, rat), (2, 2), "that card has no other half");
    ok(&g);
}

#[test]
fn an_ability_of_the_upper_half_still_resolves_after_it_flipped() {
    let (mut g, rat) = graverobber();
    let stone = graveyard(&mut g, 1, "Mind Stone");
    let last = graveyard(&mut g, 2, "Shock");
    let angel = graveyard(&mut g, 3, "Serra Angel");
    aim(&mut g, rat, stone);
    aim(&mut g, rat, last);
    resolve_one(&mut g);
    assert!(is_nighteyes(&g, rat));
    // Nighteyes's own ability, on top of the Graverobber's.
    aim(&mut g, rat, angel);
    resolve_one(&mut g);
    assert_eq!(
        (g.obj(angel).zone, g.obj(angel).controller),
        (Zone::Battlefield, 0)
    );
    assert_eq!(g.obj(stone).zone, Zone::Graveyard);
    settle(&mut g);
    assert_eq!(g.obj(stone).zone, Zone::Exile);
    assert!(is_nighteyes(&g, rat), "it stays flipped");
    ok(&g);
}

#[test]
fn it_flips_only_if_its_still_there() {
    let (mut g, rat) = graverobber();
    let last = graveyard(&mut g, 2, "Shock");
    aim(&mut g, rat, last);
    let c = hand(&mut g, 0, "Unsummon");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(rat)));
    settle(&mut g);
    assert_eq!(g.obj(last).zone, Zone::Exile);
    assert!(!is_nighteyes(&g, rat));
    cast_with(&mut g, rat, first);
    assert!(!is_nighteyes(&g, rat));
}

#[test]
fn a_double_faced_card_still_transforms_beside_it() {
    let (mut g, rat) = graverobber();
    let liliana = put(
        &mut g,
        0,
        "Liliana, Heretical Healer // Liliana, Defiant Necromancer",
    );
    flip(&mut g, rat);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(t(bears)));
    assert!(g.obj(liliana).transformed);
    assert!(g.types_of(liliana).planeswalker);
    assert!(is_nighteyes(&g, rat));
}

// ---------------------------------------------------------------- Budoka Gardener

const BUDOKA: &str = "Budoka Gardener // Dokai, Weaver of Life";

/// Four seats with `k` of each basic land per player, and seat 0's Budoka Gardener.
fn gardener(k: usize) -> (Game, ObjId) {
    let mut g = four(k);
    let monk = put(&mut g, 0, BUDOKA);
    (g, monk)
}

fn is_dokai(g: &Game, id: ObjId) -> bool {
    let up = g.def_of(id).name == "Dokai, Weaver of Life";
    assert_eq!(g.types_of(id).legendary, up);
    assert_eq!(pt(g, id), if up { (3, 3) } else { (2, 1) });
    assert!(g.has_subtype(id, "Human") && g.has_subtype(id, "Monk"));
    assert_eq!(g.colors_of(id), [false, false, false, false, true]);
    up
}

#[test]
fn budoka_gardener_puts_a_land_and_flips_at_ten() {
    supported(BUDOKA);
    // Nine lands and one from hand: the tenth is counted.
    let (mut g, monk) = gardener(1);
    for _ in 0..4 {
        put(&mut g, 0, "Forest");
    }
    let forest = hand(&mut g, 0, "Forest");
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Activate(monk, 0));
    advance(&mut g, |g| g.decision.is_some());
    let mut h = g.clone();
    assert!(can(&g, Action::Pick(forest)) && !can(&g, Action::Pick(shock)));
    act(&mut g, Action::Pick(forest));
    settle(&mut g);
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
    assert!(!g.obj(forest).tapped);
    assert!(is_dokai(&g, monk));
    assert!(g.obj(monk).tapped, "it stays tapped");
    ok(&g);
    // "You may": with nine lands it doesn't flip.
    act(&mut h, Action::No);
    settle(&mut h);
    assert_eq!(h.obj(forest).zone, Zone::Hand);
    assert!(!is_dokai(&h, monk));
}

#[test]
fn budoka_gardener_flips_without_a_land_to_put() {
    // Ten lands already and no land in hand; the other players' lands never count.
    for (k, up) in [(2, true), (1, false)] {
        let (mut g, monk) = gardener(k);
        act(&mut g, Action::Activate(monk, 0));
        settle(&mut g);
        assert_eq!(is_dokai(&g, monk), up, "{} lands", 5 * k);
    }
}

#[test]
fn dokai_makes_an_elemental_as_big_as_your_lands() {
    let (mut g, monk) = gardener(3);
    act(&mut g, Action::Activate(monk, 0));
    settle(&mut g);
    assert!(is_dokai(&g, monk));
    turn_of(&mut g, 7, 0);
    act(&mut g, Action::Activate(monk, 0));
    settle(&mut g);
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count() as i32;
    let n = lands(&g);
    assert!(n >= 15);
    let made = tokens(&g, 0, "Elemental");
    assert_eq!(made.len(), 1);
    assert_eq!(pt(&g, made[0]), (n, n));
    assert_eq!(g.colors_of(made[0]), [false, false, false, false, true]);
    assert_eq!(g.keywords(made[0]), Keywords::NONE);
    // X was counted as it was created.
    put(&mut g, 0, "Forest");
    assert_eq!(lands(&g), n + 1);
    assert_eq!(pt(&g, made[0]), (n, n));
    ok(&g);
}
