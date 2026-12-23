//! Cards push 4, engine lane reveal. Scripts in src/scripts/w4_c_reveal.rs, engine in bolt-core's
//! game/w4c_reveal.rs.
//! Helpers copied from handoff/push4/test_helpers.rs.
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
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Pick, Step, Target, W4cP4Ask, Zone,
};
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

// ---- lane p4's own helpers ----

/// Puts these cards on top of `p`'s library, the first one on top.
fn top(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = names
        .iter()
        .rev()
        .map(|n| g.add_card(p, cid(n), Zone::Library))
        .collect();
    v.reverse();
    v
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// How many of these are in this zone.
fn count(g: &Game, cards: &[ObjId], z: Zone) -> usize {
    cards.iter().filter(|&&c| zone(g, c) == z).count()
}

/// The bottom `n` cards of `p`'s library, sorted.
fn bottom(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    sorted(&g.players[p].library[..n])
}

fn sorted(v: &[ObjId]) -> Vec<ObjId> {
    let mut v = v.to_vec();
    v.sort_by_key(|c| c.0);
    v
}

fn offered(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(c),
            _ => None,
        })
        .collect()
}

fn asks(g: &Game) -> Option<W4cP4Ask> {
    match g.decision {
        Some(Decision::LookPick {
            pick: Pick::W4cP4(q), ..
        }) => Some(q),
        _ => None,
    }
}

/// Picks the first of these cards that's offered, then `No` if allowed; `Yes` to a yes-or-no question.
fn names<'a>(want: &'a [&'a str]) -> impl FnMut(&Game) -> Action + 'a {
    move |g: &Game| {
        let l = g.legal_actions();
        let named = |n: &str| {
            l.iter()
                .copied()
                .find(|a| matches!(*a, Action::Pick(c) if g.def_of(c).name == n))
        };
        want.iter()
            .find_map(|n| named(n))
            .or_else(|| [Action::Yes, Action::No].into_iter().find(|a| l.contains(a)))
            .unwrap_or(l[0])
    }
}

/// Attacks these players with these creatures this turn (no blocks), then plays on to the second main
/// phase, answering targets and decisions with `f`.
fn attack_with(g: &mut Game, attackers: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let me = g.active;
    advance(g, |g| g.pending == Pending::DeclareAttackers(me));
    for &(a, q) in attackers {
        let how = if g.n_players() > 2 {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, how);
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

/// A planeswalker for `p` with this much loyalty, its abilities usable this turn.
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

fn lands_tapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// The first `Activate` or `ActivateWith` of ability `n` of `x`.
fn activate(g: &mut Game, x: ObjId, n: usize) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(c, k) | Action::ActivateWith(c, k, _) if (c, k) == (x, n)))
        .unwrap_or_else(|| panic!("ability {n} of {} isn't offered", g.def_of(x).name));
    act(g, a);
}

fn can_activate(g: &Game, x: ObjId, n: usize) -> bool {
    g.legal_actions()
        .iter()
        .any(|a| matches!(*a, Action::Activate(c, k) | Action::ActivateWith(c, k, _) if (c, k) == (x, n)))
}

/// Chooses these targets, in this order, and no others.
fn only(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let next = want
            .iter()
            .map(|&x| Action::Target(obj(x)))
            .find(|a| l.contains(a));
        next.or_else(|| [Action::No, Action::Yes].into_iter().find(|a| l.contains(a)))
            .unwrap_or(l[0])
    }
}

/// Casts `card` and chooses exactly these targets; it stays on the stack.
fn cast_at(g: &mut Game, card: ObjId, want: &[ObjId]) {
    act(g, Action::Cast(card));
    let mut f = only(want.to_vec());
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        let a = f(g);
        act(g, a);
    }
    assert!(!g.items.is_empty());
}

fn attached(g: &Game, aura: ObjId) -> Option<ObjId> {
    g.obj(aura).attached_to.map(|a| a.0)
}

fn on_battlefield(g: &Game, c: ObjId, p: usize) -> bool {
    zone(g, c) == Zone::Battlefield && g.obj(c).controller == p
}

// ---- the lane's list ----

#[test]
fn every_lane_reveal_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_REVEAL_SCRIPTED {
        supported(name);
    }
}

// ---- Shifting Shadow ----

#[test]
fn shifting_shadow_moves_from_creature_to_creature() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Bear Cub");
    let t = top(
        &mut g,
        0,
        &["Murder", "Forest", "Swab Goblin", "Shock", "Elvish Warrior"],
    );
    let s = hand(&mut g, 0, "Shifting Shadow");
    cast_with(&mut g, s, pick(vec![obj(bear)]));
    assert_eq!(attached(&g, s), Some(bear));
    assert!(g.keywords(bear).has(Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, bear), Zone::Battlefield, "not in the opponent's upkeep");
    turn_of(&mut g, 5, 0);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert!(on_battlefield(&g, t[2], 0));
    assert_eq!(attached(&g, s), Some(t[2]));
    assert!(g.keywords(t[2]).has(Keywords::HASTE));
    assert_eq!(bottom(&g, 0, 2), sorted(&t[..2]));
    assert_eq!(zone(&g, t[3]), Zone::Hand, "the next card, drawn");
    // The new creature has the ability now.
    turn_of(&mut g, 7, 0);
    assert_eq!(zone(&g, t[2]), Zone::Graveyard);
    assert_eq!(attached(&g, s), Some(t[4]));
}

#[test]
fn shifting_shadow_uses_the_library_of_the_creatures_controller() {
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Bear Cub");
    let t = top(&mut g, 2, &["Murder", "Elvish Warrior"]);
    let mine = top(&mut g, 0, &["Swab Goblin"]);
    let s = hand(&mut g, 0, "Shifting Shadow");
    cast_with(&mut g, s, pick(vec![obj(bear)]));
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    turn_of(&mut g, 5, 2);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert!(on_battlefield(&g, t[1], 2), "under that player's control");
    assert_eq!(attached(&g, s), Some(t[1]));
    assert_eq!(g.obj(s).controller, 0, "the Aura is still yours");
    assert_eq!(zone(&g, mine[0]), Zone::Library);
    turn_of(&mut g, 7, 0);
    assert!(on_battlefield(&g, t[1], 2), "nothing in your own upkeep");
}

#[test]
fn shifting_shadow_leaves_an_indestructible_creature() {
    let mut g = game2();
    let z = put(&mut g, 0, "Zetalpa, Primal Dawn");
    let t = top(&mut g, 0, &["Swab Goblin"]);
    let s = hand(&mut g, 0, "Shifting Shadow");
    cast_with(&mut g, s, pick(vec![obj(z)]));
    turn_of(&mut g, 5, 0);
    assert_eq!(zone(&g, z), Zone::Battlefield);
    assert!(on_battlefield(&g, t[0], 0));
    assert_eq!(attached(&g, s), Some(t[0]));
}

#[test]
fn shifting_shadow_goes_to_the_graveyard_with_nothing_to_enchant() {
    // Protection from red.
    let mut g = game2();
    let bear = put(&mut g, 0, "Bear Cub");
    let t = top(&mut g, 0, &["Sphinx of the Steel Wind"]);
    let s = hand(&mut g, 0, "Shifting Shadow");
    cast_with(&mut g, s, pick(vec![obj(bear)]));
    turn_of(&mut g, 5, 0);
    assert!(on_battlefield(&g, t[0], 0));
    assert_eq!(zone(&g, s), Zone::Graveyard);
    // No creature card at all: the library is only shuffled.
    let mut g = game2();
    let bear = put(&mut g, 0, "Bear Cub");
    let s = hand(&mut g, 0, "Shifting Shadow");
    cast_with(&mut g, s, pick(vec![obj(bear)]));
    let n = g.players[0].library.len();
    turn_of(&mut g, 5, 0);
    assert_eq!((zone(&g, bear), zone(&g, s)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(g.players[0].library.len(), n - 1, "only the draw");
}

#[test]
fn shifting_shadows_trigger_is_about_the_creature_it_was() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Bear Cub");
    let t = top(&mut g, 0, &["Swab Goblin"]);
    let s = hand(&mut g, 0, "Shifting Shadow");
    cast_with(&mut g, s, pick(vec![obj(bear)]));
    let c = hand(&mut g, 0, "Cloudshift");
    advance(&mut g, |g| {
        (g.turn, g.step) == (5, Step::Upkeep) && !g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    // In response the creature leaves and returns: a new object, and the Aura is gone (CR 400.7).
    cast_at(&mut g, c, &[bear]);
    settle(&mut g);
    assert!(on_battlefield(&g, bear, 0), "the new object isn't destroyed");
    assert!(on_battlefield(&g, t[0], 0), "a creature card is still found");
    assert_eq!(zone(&g, s), Zone::Graveyard);
}

#[test]
fn shifting_shadow_stays_on_a_creature_that_lives_if_it_cant_enchant_the_next() {
    // Indestructible, then protection from red (CR 701.3b): the Aura doesn't move.
    for n in [2, 4] {
        let mut g = multi(n);
        let z = put(&mut g, 0, "Zetalpa, Primal Dawn");
        let t = top(&mut g, 0, &["Sphinx of the Steel Wind"]);
        let s = hand(&mut g, 0, "Shifting Shadow");
        cast_with(&mut g, s, pick(vec![obj(z)]));
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(on_battlefield(&g, z, 0) && on_battlefield(&g, t[0], 0));
        assert_eq!(zone(&g, s), Zone::Battlefield, "{n} seats");
        assert_eq!(attached(&g, s), Some(z), "{n} seats");
    }
}

#[test]
fn shifting_shadows_trigger_is_lost_only_to_a_later_loss_of_abilities() {
    // CR 613.7: an Aura and a resolved effect that take all abilities, before and after the Shadow.
    for (n, host, turn) in [(2, 1, 4), (4, 2, 5)] {
        for loss in ["Fresh Start", "Abigale, Eloquent First-Year"] {
            for loss_first in [true, false] {
                let mut g = multi(n);
                let bear = put(&mut g, host, "Bear Cub");
                let t = top(&mut g, host, &["Murder", "Elvish Warrior"]);
                let s = hand(&mut g, 0, "Shifting Shadow");
                let l = hand(&mut g, 0, loss);
                for c in if loss_first { [l, s] } else { [s, l] } {
                    cast_with(&mut g, c, pick(vec![obj(bear)]));
                }
                assert_eq!(attached(&g, s), Some(bear));
                turn_of(&mut g, turn, host);
                let why = format!("{n} seats, {loss}, first: {loss_first}");
                if loss_first {
                    assert_eq!(zone(&g, bear), Zone::Graveyard, "{why}");
                    assert_eq!(attached(&g, s), Some(t[1]), "{why}");
                } else {
                    assert_eq!(zone(&g, bear), Zone::Battlefield, "{why}");
                    assert_eq!(attached(&g, s), Some(bear), "{why}");
                }
            }
        }
    }
}

// ---- Curse of Unbinding ----

#[test]
fn curse_of_unbinding_takes_that_players_creature_for_you() {
    let mut g = multi(4);
    let t = top(&mut g, 2, &["Murder", "Shock", "Bear Cub", "Elvish Warrior"]);
    let others: Vec<ObjId> = [0, 1, 3]
        .into_iter()
        .map(|p| top(&mut g, p, &["Murder", "Forest", "Swab Goblin"])[2])
        .collect();
    let c = hand(&mut g, 0, "Curse of Unbinding");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(c).enchanted_player, Some(2));
    turn_of(&mut g, 4, 1);
    assert_eq!(count(&g, &t, Zone::Library), 4, "not in another player's upkeep");
    turn_of(&mut g, 5, 2);
    assert!(on_battlefield(&g, t[2], 0), "under your control");
    assert_eq!(g.obj(t[2]).owner, 2);
    assert_eq!(count(&g, &t[..2], Zone::Graveyard), 2);
    assert!(g.players[2].graveyard.contains(&t[0]) && g.players[2].graveyard.contains(&t[1]));
    assert_eq!(zone(&g, t[3]), Zone::Hand, "drawn after");
    turn_of(&mut g, 7, 0);
    assert_eq!(count(&g, &others, Zone::Library), 3);
}

#[test]
fn curse_of_unbinding_leaves_a_creature_that_cant_enter() {
    let mut g = game2();
    put(&mut g, 0, "Grafdigger's Cage");
    let t = top(&mut g, 1, &["Murder", "Bear Cub"]);
    let c = hand(&mut g, 0, "Curse of Unbinding");
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    advance(&mut g, |g| {
        (g.turn, g.step) == (4, Step::Upkeep) && g.players[1].graveyard.contains(&t[0])
    });
    assert_eq!(
        g.players[1].library.last(),
        Some(&t[1]),
        "it isn't one of the rest"
    );
}

// ---- Chaos Mutation ----

#[test]
fn chaos_mutation_swaps_one_creature_of_each_chosen_player() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Bear Cub");
    let two = [put(&mut g, 2, "Bear Cub"), put(&mut g, 2, "Elvish Warrior")];
    let three = put(&mut g, 3, "Bear Cub");
    let one = put(&mut g, 1, "Bear Cub");
    let t0 = top(&mut g, 0, &["Murder", "Swab Goblin"]);
    let t1 = top(&mut g, 1, &["Swab Goblin"]);
    let t2 = top(&mut g, 2, &["Forest", "Shock", "Soul Warden"]);
    let t3 = top(&mut g, 3, &["Llanowar Elves"]);
    let before = life(&g);
    let c = hand(&mut g, 0, "Chaos Mutation");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(two[0])));
    let next = object_targets(&g);
    assert!(!next.contains(&two[1]), "one for each player");
    assert!(next.contains(&mine) && next.contains(&three) && next.contains(&one));
    run(&mut g, only(vec![mine, three]));
    assert!([mine, two[0], three].iter().all(|&x| zone(&g, x) == Zone::Exile));
    assert!(on_battlefield(&g, two[1], 2) && on_battlefield(&g, one, 1));
    assert!(on_battlefield(&g, t0[1], 0) && on_battlefield(&g, t2[2], 2) && on_battlefield(&g, t3[0], 3));
    assert_eq!(zone(&g, t1[0]), Zone::Library, "seat 1 lost nothing");
    assert_eq!(g.players[0].library[0], t0[0]);
    assert_eq!(bottom(&g, 2, 2), sorted(&t2[..2]));
    // They entered together: Soul Warden saw the other two.
    assert_eq!(g.players[2].life, before[2] + 2);
}

#[test]
fn chaos_mutation_with_no_targets_or_changed_controllers() {
    let mut g = multi(4);
    let a = put(&mut g, 2, "Bear Cub");
    let b = put(&mut g, 3, "Bear Cub");
    let t: Vec<ObjId> = (0..4).map(|p| top(&mut g, p, &["Swab Goblin"])[0]).collect();
    let c = hand(&mut g, 0, "Chaos Mutation");
    cast_at(&mut g, c, &[]);
    settle(&mut g);
    assert_eq!(count(&g, &t, Zone::Library), 4);
    assert_eq!(zone(&g, c), Zone::Graveyard);

    // Now both are one player's: neither is a legal target. That's our reading of CR 608.2b; no ruling
    // found.
    let mut h = g.clone();
    let c = hand(&mut h, 0, "Chaos Mutation");
    cast_at(&mut h, c, &[a, b]);
    h.objects[b.0 as usize].controller = 2;
    settle(&mut h);
    assert!(on_battlefield(&h, a, 2) && on_battlefield(&h, b, 2));
    assert_eq!(count(&h, &t, Zone::Library), 4);

    // Seat 1 took one: still different players, and seat 1 is its controller.
    let c = hand(&mut g, 0, "Chaos Mutation");
    cast_at(&mut g, c, &[a, b]);
    g.objects[b.0 as usize].controller = 1;
    settle(&mut g);
    assert!(zone(&g, a) == Zone::Exile && zone(&g, b) == Zone::Exile);
    assert!(on_battlefield(&g, t[1], 1) && on_battlefield(&g, t[2], 2));
    assert!(zone(&g, t[0]) == Zone::Library && zone(&g, t[3]) == Zone::Library);
}

// ---- Reality Scramble ----

#[test]
fn reality_scramble_finds_a_card_of_the_same_type_and_retraces() {
    let mut g = game2();
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    let t = top(&mut g, 0, &["Murder", "Bear Cub", "Sky Diamond", "Forest"]);
    let r = hand(&mut g, 0, "Reality Scramble");
    act(&mut g, Action::Cast(r));
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, pick(vec![obj(ring)]));
    assert!(on_battlefield(&g, t[2], 0));
    assert_eq!(bottom(&g, 0, 3), sorted(&[ring, t[0], t[1]]));
    assert_eq!(zone(&g, t[3]), Zone::Library);
    // Retrace, on a creature you own that someone else controls: your library.
    let bear = put(&mut g, 0, "Bear Cub");
    g.objects[bear.0 as usize].controller = 1;
    let u = top(&mut g, 0, &["Swab Goblin"]);
    let land = hand(&mut g, 0, "Mountain");
    act(&mut g, Action::CastWith(r, land));
    run(&mut g, pick(vec![obj(bear)]));
    assert!(on_battlefield(&g, u[0], 0));
    assert!(g.players[0].library.contains(&bear));
}

#[test]
fn reality_scramble_on_a_token() {
    let mut g = game2();
    put(&mut g, 0, "Thranduil, Sindarin Liege // Silvan Rally");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    let elf = tokens(&g, 0, "Elf")[0];
    let t = top(&mut g, 0, &["Murder", "Swab Goblin"]);
    let r = hand(&mut g, 0, "Reality Scramble");
    cast_with(&mut g, r, pick(vec![obj(elf)]));
    assert!(on_battlefield(&g, t[1], 0));
    assert_eq!(g.players[0].library[0], t[0], "the token is no card there");
}

#[test]
fn reality_scramble_leaves_a_card_that_cant_enter_on_top() {
    // Kindred is a card type; an instant can't enter the battlefield (CR 304.4). An Aura with nothing
    // to enchant stays where it is too (CR 303.4g).
    for found in ["Crib Swap", "Pacifism"] {
        let mut g = game2();
        let b = put(&mut g, 0, "Bitterblossom");
        let t = top(&mut g, 0, &["Murder", found, "Forest"]);
        let r = hand(&mut g, 0, "Reality Scramble");
        cast_with(&mut g, r, pick(vec![obj(b)]));
        let lib = &g.players[0].library;
        assert_eq!(lib[lib.len() - 2..], [t[2], t[1]], "{found}");
        assert_eq!(bottom(&g, 0, 2), sorted(&[b, t[0]]), "{found}");
    }
}

// ---- Mass Polymorph ----

#[test]
fn mass_polymorph_finds_as_many_as_it_exiled() {
    let mut g = game2();
    let mine = [put(&mut g, 0, "Bear Cub"), put(&mut g, 0, "Elvish Warrior")];
    let theirs = put(&mut g, 1, "Bear Cub");
    let t = top(
        &mut g,
        0,
        &["Murder", "Swab Goblin", "Shock", "Soul Warden", "Llanowar Elves"],
    );
    let (before, n) = (g.players[0].life, g.players[0].library.len());
    let m = hand(&mut g, 0, "Mass Polymorph");
    cast_with(&mut g, m, first);
    assert_eq!(count(&g, &mine, Zone::Exile), 2);
    assert_eq!(zone(&g, theirs), Zone::Battlefield);
    assert!(on_battlefield(&g, t[1], 0) && on_battlefield(&g, t[3], 0));
    assert_eq!(zone(&g, t[4]), Zone::Library);
    assert_eq!(g.players[0].library.len(), n - 2);
    assert_eq!(g.players[0].life, before + 1, "they entered together");
    // No creatures: nothing is found.
    let mut g = game2();
    let t = top(&mut g, 0, &["Bear Cub"]);
    let m = hand(&mut g, 0, "Mass Polymorph");
    cast_with(&mut g, m, first);
    assert_eq!(zone(&g, t[0]), Zone::Library);
}

// ---- Genesis Storm ----

#[test]
fn genesis_storm_reveals_once_and_once_per_commander_cast() {
    let mut g = game2();
    g.commander_casts[0] = 1;
    let t = top(
        &mut g,
        0,
        &["Forest", "Sol Ring", "Murder", "Bear Cub", "Swab Goblin"],
    );
    let s = hand(&mut g, 0, "Genesis Storm");
    let mut asked = 0;
    act(&mut g, Action::Cast(s));
    run(&mut g, |g| {
        asked += usize::from(asks(g) == Some(W4cP4Ask::ToBattlefield));
        names(&["Bear Cub"])(g)
    });
    assert_eq!(asked, 2, "the copy, then the spell");
    assert!(on_battlefield(&g, t[3], 0));
    // Sol Ring was turned down.
    assert_eq!(bottom(&g, 0, 3), sorted(&t[..3]));
    assert_eq!(zone(&g, t[4]), Zone::Library);
}

// ---- Aethermage's Touch ----

fn touched(seats: usize) -> (Game, ObjId) {
    touched_in(multi(seats))
}

fn touched_in(mut g: Game) -> (Game, ObjId) {
    let t = top(
        &mut g,
        0,
        &["Murder", "Swab Goblin", "Shock", "Elvish Warrior", "Bear Cub"],
    );
    let a = hand(&mut g, 0, "Aethermage's Touch");
    cast_with(&mut g, a, names(&["Swab Goblin", "Shock", "Murder"]));
    assert!(on_battlefield(&g, t[1], 0));
    assert_eq!(bottom(&g, 0, 3), sorted(&[t[0], t[2], t[3]]));
    assert_eq!(g.players[0].library.last(), Some(&t[4]));
    (g, t[1])
}

#[test]
fn aethermages_touch_lends_a_creature_until_your_end_step() {
    let (mut g, goblin) = touched(2);
    turn_of(&mut g, 4, 1);
    assert!(g.players[0].hand.contains(&goblin));
}

#[test]
fn aethermages_touch_returns_it_at_its_controllers_end_step() {
    let (mut g, goblin) = touched(4);
    g.objects[goblin.0 as usize].controller = 2;
    turn_of(&mut g, 5, 2);
    assert!(
        on_battlefield(&g, goblin, 2),
        "not at seat 0's or seat 1's end step"
    );
    turn_of(&mut g, 6, 3);
    assert!(g.players[0].hand.contains(&goblin), "its owner's hand");
}

#[test]
fn aethermages_touch_forgets_a_new_object_and_takes_no_for_an_answer() {
    let (mut g, goblin) = touched(2);
    let c = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, c, pick(vec![obj(goblin)]));
    turn_of(&mut g, 4, 1);
    assert!(on_battlefield(&g, goblin, 0), "a new object (CR 400.7)");
    let mut g = game2();
    let t = top(&mut g, 0, &["Murder", "Swab Goblin", "Shock", "Forest"]);
    let a = hand(&mut g, 0, "Aethermage's Touch");
    cast_with(&mut g, a, no_or_first);
    assert_eq!(bottom(&g, 0, 4), sorted(&t));
}

#[test]
fn aethermages_touch_gives_its_trigger_under_an_older_dress_down() {
    // CR 613.7: the creature lost its abilities first, then gained this one.
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 1, "Dress Down");
        let (mut g, goblin) = touched_in(g);
        turn_of(&mut g, 4, 1);
        assert!(g.players[0].hand.contains(&goblin), "{n} seats");
    }
}

#[test]
fn aethermages_touch_loses_its_trigger_to_a_later_dress_down_while_it_lasts() {
    for n in [2, 4] {
        let (mut g, goblin) = touched(n);
        let d = hand(&mut g, 0, "Dress Down");
        cast_with(&mut g, d, first);
        turn_of(&mut g, 4, 1);
        assert_eq!(zone(&g, d), Zone::Graveyard);
        assert!(on_battlefield(&g, goblin, 0), "{n} seats: it had no abilities");
        // Dress Down is gone: the next of your end steps returns it.
        turn_of(&mut g, 4 + n as u32, 1);
        assert!(g.players[0].hand.contains(&goblin), "{n} seats");
    }
}

// ---- What each seat may know ----

/// Passes until seat 0 must decide.
fn until_asked(g: &mut Game) {
    while !matches!(g.pending, Pending::Decide(_)) {
        assert!(!g.items.is_empty(), "nothing was asked");
        act(g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::Decide(0), "only the player looking is asked");
}

/// Whether `c` could be another card, for all `viewer` knows.
fn unknown_to(g: &Game, viewer: usize, c: ObjId) -> bool {
    (0..20).any(|seed| {
        let mut h = g.clone();
        h.determinize(viewer, seed);
        h.obj(c).def != g.obj(c).def
    })
}

#[test]
fn cards_looked_at_are_known_only_to_the_player_looking() {
    for n in [2, 4] {
        let mut g = multi(n);
        let t = top(&mut g, 0, &["Murder", "Island", "Shock"]);
        let c = hand(&mut g, 0, "Telling Time");
        act(&mut g, Action::Cast(c));
        until_asked(&mut g);
        assert_eq!(sorted(&offered(&g)), sorted(&t));
        for &x in &t {
            assert!(!unknown_to(&g, 0, x), "{n} seats: seat 0 sees it");
            assert!(
                (1..n).all(|q| unknown_to(&g, q, x)),
                "{n} seats: the others don't"
            );
        }

        let mut g = multi(n);
        let p = put(&mut g, 0, "Heroes' Podium");
        let t = top(&mut g, 0, &["Murder", "Squee, the Immortal"]);
        let podium = Action::ActivateX {
            id: p,
            n: 0,
            victim: None,
            x: 2,
        };
        act(&mut g, podium);
        until_asked(&mut g);
        assert_eq!(offered(&g), [t[1]]);
        assert!(!unknown_to(&g, 0, t[1]), "{n} seats: seat 0 sees it");
        assert!(
            (1..n).all(|q| unknown_to(&g, q, t[1])),
            "{n} seats: the others don't"
        );
    }
}

#[test]
fn the_player_revealing_is_the_only_one_asked() {
    for n in [2, 4] {
        for name in ["Genesis Storm", "Aethermage's Touch", "Kruphix's Insight"] {
            let mut g = multi(n);
            let t = top(&mut g, 0, &["Bitterblossom", "Bear Cub", "Murder", "Shock"]);
            let c = hand(&mut g, 0, name);
            act(&mut g, Action::Cast(c));
            until_asked(&mut g);
            let want = if name == "Aethermage's Touch" { t[1] } else { t[0] };
            assert_eq!(offered(&g), [want], "{n} seats, {name}");
            assert!(g.legal_actions().contains(&Action::No), "{n} seats, {name}");
        }
    }
}

// ---- Telling Time ----

#[test]
fn telling_time_splits_three_cards() {
    let mut g = game2();
    let t = top(&mut g, 0, &["Murder", "Forest", "Shock"]);
    let c = hand(&mut g, 0, "Telling Time");
    let mut asked = Vec::new();
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        asked.extend(asks(g));
        assert!(!g.legal_actions().contains(&Action::No), "none of it is optional");
        names(&["Forest", "Shock"])(g)
    });
    assert_eq!(asked, [W4cP4Ask::ToHand, W4cP4Ask::ToTop]);
    assert_eq!(zone(&g, t[1]), Zone::Hand);
    assert_eq!(g.players[0].library.last(), Some(&t[2]));
    assert_eq!(g.players[0].library[0], t[0]);
}

// ---- Muxus, Thranduil, Heroes' Podium ----

#[test]
fn muxus_brings_every_small_goblin_and_counts_goblins_as_it_attacks() {
    let mut g = game2();
    let t = top(
        &mut g,
        0,
        &[
            "Swab Goblin",
            "Muxus, Goblin Grandee",
            "Krenko, Mob Boss",
            "Murder",
            "Bear Cub",
            "Goblin Ringleader",
            "Goblin Chieftain",
        ],
    );
    let m = hand(&mut g, 0, "Muxus, Goblin Grandee");
    // Goblin Ringleader's own look finds the seventh card.
    cast_with(&mut g, m, first);
    for c in [t[0], t[2], t[5]] {
        assert!(on_battlefield(&g, c, 0));
    }
    assert_eq!(
        count(&g, &[t[1], t[3], t[4]], Zone::Library),
        3,
        "mana value 6 is too much"
    );
    assert_eq!(zone(&g, t[6]), Zone::Hand);

    let mut g = game2();
    let m = put(&mut g, 0, "Muxus, Goblin Grandee");
    put(&mut g, 0, "Swab Goblin");
    put(&mut g, 0, "Swab Goblin");
    put(&mut g, 0, "Bear Cub");
    put(&mut g, 1, "Swab Goblin");
    attack_with(&mut g, &[(m, 1)], first);
    assert_eq!((g.power(m), g.toughness(m)), (6, 6));
    assert_eq!(g.players[1].life, 34);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(m), 4);
}

#[test]
fn thranduil_leads_elves_and_silvan_rally_finds_two_lands() {
    let mut g = game2();
    let th = hand(&mut g, 0, "Thranduil, Sindarin Liege // Silvan Rally");
    let t = top(&mut g, 0, &["Forest", "Murder", "Island", "Swamp", "Plains"]);
    act(&mut g, Action::CastOmen(th));
    run(&mut g, names(&["Island", "Swamp"]));
    assert_eq!(count(&g, &[t[2], t[3]], Zone::Hand), 2);
    assert_eq!(count(&g, &t[..2], Zone::Graveyard), 2, "no third land");
    assert_eq!(zone(&g, t[4]), Zone::Library);
    assert_eq!(zone(&g, th), Zone::Exile, "on an adventure");
    act(&mut g, Action::Cast(th));
    settle(&mut g);
    let warrior = put(&mut g, 0, "Elvish Warrior");
    let theirs = put(&mut g, 1, "Elvish Warrior");
    act(&mut g, Action::PlayLand(t[2]));
    settle(&mut g);
    let elf = tokens(&g, 0, "Elf");
    assert_eq!(elf.len(), 1);
    assert_eq!((g.power(elf[0]), g.toughness(elf[0])), (2, 2));
    assert_eq!((g.power(warrior), g.power(theirs), g.power(th)), (3, 2, 2));
}

#[test]
fn heroes_podium_counts_other_legends_and_looks_for_one() {
    let mut g = game2();
    let p = put(&mut g, 0, "Heroes' Podium");
    let a = put(&mut g, 0, "Yargle, Glutton of Urborg");
    assert_eq!((g.power(a), g.toughness(a)), (9, 3), "no other one");
    let b = put(&mut g, 0, "Jenara, Asura of War");
    let c = put(&mut g, 0, "Azusa, Lost but Seeking");
    let bear = put(&mut g, 0, "Bear Cub");
    let theirs = put(&mut g, 1, "Yargle and Multani");
    assert_eq!((g.power(a), g.toughness(a)), (11, 5));
    assert_eq!((g.power(b), g.power(c)), (5, 3));
    assert_eq!((g.power(bear), g.power(theirs)), (2, 18));

    let t = top(
        &mut g,
        0,
        &[
            "Murder",
            "Bear Cub",
            "Squee, the Immortal",
            "Sol Ring",
            "Azami, Lady of Scrolls",
        ],
    );
    act(
        &mut g,
        Action::ActivateX {
            id: p,
            n: 0,
            victim: None,
            x: 4,
        },
    );
    let mut offers = Vec::new();
    run(&mut g, |g| {
        offers = offered(g);
        names(&["Squee, the Immortal"])(g)
    });
    assert_eq!(offers, [t[2]]);
    assert_eq!(zone(&g, t[2]), Zone::Hand);
    assert_eq!(bottom(&g, 0, 3), sorted(&[t[0], t[1], t[3]]));
    assert_eq!(g.players[0].library.last(), Some(&t[4]));
    assert!(g.obj(p).tapped);
}

// ---- the second round ----

#[test]
fn yunas_whistle_finds_a_creature_and_then_targets() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Bear Cub");
    let theirs = put(&mut g, 1, "Bear Cub");
    let t = top(&mut g, 0, &["Murder", "Forest", "Krenko, Mob Boss"]);
    let y = hand(&mut g, 0, "Yuna's Whistle");
    act(&mut g, Action::Cast(y));
    assert!(
        !matches!(g.pending, Pending::ChooseTarget(_)),
        "the spell has no target"
    );
    run(&mut g, |g| {
        assert_eq!(zone(g, t[2]), Zone::Hand, "found before the target is chosen");
        assert!(!object_targets(g).contains(&theirs));
        pick(vec![obj(bear)])(g)
    });
    assert_eq!(g.obj(bear).counters, 4, "Krenko's mana value");
    assert_eq!(bottom(&g, 0, 2), sorted(&t[..2]));
    // Without a creature card there's no second part.
    let mut g = game2();
    let bear = put(&mut g, 0, "Bear Cub");
    let y = hand(&mut g, 0, "Yuna's Whistle");
    cast_with(&mut g, y, first);
    assert_eq!(g.obj(bear).counters, 0);
}

#[test]
fn an_unearthly_child_finds_doctors_companions_and_vehicles() {
    // Yasmin Khan is a card with doctor's companion.
    for found in ["Yasmin Khan", "Smuggler's Copter", "The Tenth Doctor"] {
        let mut g = game2();
        let t = top(&mut g, 0, &["Murder", "Bear Cub", found, "Forest"]);
        let c = hand(&mut g, 0, "An Unearthly Child");
        cast_with(&mut g, c, first);
        assert_eq!(zone(&g, t[2]), Zone::Hand, "{found}");
        assert_eq!(bottom(&g, 0, 2), sorted(&t[..2]), "{found}");
        assert_eq!(zone(&g, t[3]), Zone::Library);
        // Chapter II, after the next draw (the Forest).
        let u = top(&mut g, 0, &["Forest", "Shock", "Yasmin Khan"]);
        turn_of(&mut g, 5, 0);
        settle(&mut g);
        assert_eq!(zone(&g, u[2]), Zone::Hand, "{found}");
        assert_eq!(zone(&g, u[1]), Zone::Library, "{found}");
    }
}

#[test]
fn old_stickfingers_bins_x_creatures_as_its_cast() {
    let mut g = game2();
    let t = top(
        &mut g,
        0,
        &["Bear Cub", "Murder", "Swab Goblin", "Shock", "Elvish Warrior"],
    );
    graveyard(&mut g, 1, "Bear Cub");
    let o = hand(&mut g, 0, "Old Stickfingers");
    act(&mut g, Action::CastX(o, 2));
    settle(&mut g);
    assert_eq!(count(&g, &[t[0], t[2]], Zone::Graveyard), 2);
    assert_eq!(g.players[0].library[0], t[1]);
    assert_eq!(count(&g, &t[3..], Zone::Library), 2, "no more than X");
    assert_eq!((g.power(o), g.toughness(o)), (2, 2), "yours only");
}

#[test]
fn old_stickfingers_remembers_x_once_countered() {
    let mut g = game2();
    let t = top(&mut g, 0, &["Bear Cub", "Murder", "Swab Goblin"]);
    let o = hand(&mut g, 0, "Old Stickfingers");
    let c = hand(&mut g, 0, "Counterspell");
    act(&mut g, Action::CastX(o, 1));
    cast_at(&mut g, c, &[o]);
    settle(&mut g);
    assert_eq!(zone(&g, o), Zone::Graveyard);
    assert_eq!(zone(&g, t[0]), Zone::Graveyard);
    assert_eq!(count(&g, &t[1..], Zone::Library), 2);
}

#[test]
fn kruphixs_insight_takes_up_to_three_enchantments() {
    let mut g = game2();
    let t = top(
        &mut g,
        0,
        &[
            "Bitterblossom",
            "Pacifism",
            "Murder",
            "Rancor",
            "Shifting Shadow",
            "Forest",
            "Ethereal Armor",
        ],
    );
    let k = hand(&mut g, 0, "Kruphix's Insight");
    cast_with(
        &mut g,
        k,
        names(&["Pacifism", "Rancor", "Bitterblossom", "Shifting Shadow"]),
    );
    assert_eq!(count(&g, &[t[0], t[1], t[3]], Zone::Hand), 3);
    assert_eq!(count(&g, &[t[2], t[4], t[5]], Zone::Graveyard), 3);
    assert_eq!(zone(&g, t[6]), Zone::Library);
}

#[test]
fn treasure_hunt_takes_the_lands_and_the_nonland() {
    let mut g = game2();
    let t = top(&mut g, 0, &["Forest", "Island", "Murder", "Swamp"]);
    let h = hand(&mut g, 0, "Treasure Hunt");
    cast_with(&mut g, h, first);
    assert_eq!(count(&g, &t[..3], Zone::Hand), 3);
    assert_eq!(zone(&g, t[3]), Zone::Library);
}

#[test]
fn tazri_costs_less_for_a_party_and_finds_two_members() {
    let mut g = game2();
    put(&mut g, 0, "Elvish Warrior");
    put(&mut g, 0, "Soul Warden"); // a Cleric
    let z = hand(&mut g, 0, "Tazri, Beacon of Unity");
    cast_with(&mut g, z, first);
    assert_eq!(lands_tapped(&g, 0), 3, "{{4}}{{W}} less {{2}}");
    let t = top(
        &mut g,
        0,
        &[
            "Murder",
            "Soul Warden",
            "Bear Cub",
            "Elvish Warrior",
            "Soul Warden",
            "Forest",
            "Soul Warden",
        ],
    );
    activate(&mut g, z, 0);
    let mut offers = Vec::new();
    run(&mut g, |g| {
        if offers.is_empty() {
            offers = offered(g);
        }
        names(&["Elvish Warrior", "Soul Warden"])(g)
    });
    assert_eq!(sorted(&offers), sorted(&[t[1], t[3], t[4]]));
    assert_eq!(count(&g, &t, Zone::Hand), 2);
    assert_eq!(zone(&g, t[3]), Zone::Hand);
    assert_eq!(zone(&g, t[6]), Zone::Library);
    assert_eq!(lands_tapped(&g, 0), 7, "one land for each of the four symbols");
}

// ---- other cards ----

#[test]
fn other_upkeeps_and_end_steps_play_the_same_with_the_hooks_on() {
    // An upkeep trigger, an end step and a control question, with and without Shifting Shadow in a
    // library (which turns the upkeep hook on).
    let play = |hooks: bool| {
        let mut g = multi(4);
        let extra = if hooks { "Shifting Shadow" } else { "Murder" };
        g.add_card(3, cid(extra), Zone::Graveyard);
        put(&mut g, 0, "Bitterblossom");
        put(&mut g, 2, "Bitterblossom");
        turn_of(&mut g, 7, 0);
        assert_eq!(g.w4p4.reveal.on, hooks);
        let hands: Vec<usize> = g.players.iter().map(|p| p.hand.len()).collect();
        let faeries: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Faerie Rogue").len()).collect();
        (life(&g), hands, faeries)
    };
    let with = play(true);
    assert_eq!(with, play(false));
    assert_eq!(with.2, [1, 0, 1, 0]);
}
