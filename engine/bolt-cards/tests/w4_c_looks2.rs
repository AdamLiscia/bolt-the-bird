//! Cards push 4, engine lane looks2. Scripts in src/scripts/w4_c_looks2.rs, engine in bolt-core's
//! game/w4c_looks2.rs.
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

// ---- lane looks2's own helpers ----

/// A game with 2 seats, then one with 4.
fn tables() -> [Game; 2] {
    [multi(2), multi(4)]
}

/// Names the creature type `t` when asked, else as `names`.
fn type_then<'a>(t: &'a str, want: &'a [&'a str]) -> impl FnMut(&Game) -> Action + 'a {
    let mut then = names(want);
    move |g: &Game| match &g.decision {
        Some(Decision::ChooseCreatureType { options, .. }) => {
            let i = options.iter().position(|o| o == t).expect("the type is offered");
            Action::Mode(i as u8)
        }
        _ => then(g),
    }
}

/// Passes until this lane's question is asked.
fn to_question(g: &mut Game) {
    let mut guard = 0;
    while asks(g).is_none() {
        guard += 1;
        assert!(guard < 200, "never asked: {:?}", g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// `x` is killed with a Murder, answering everything else with `f`.
fn kill(g: &mut Game, x: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, |g| {
        let l = g.legal_actions();
        let t = Action::Target(obj(x));
        if l.contains(&t) {
            t
        } else {
            f(g)
        }
    });
}

/// The seat a "deals combat damage to a player" test hits: the third where there is one.
fn hit_seat(g: &Game) -> usize {
    if g.n_players() > 2 {
        2
    } else {
        1
    }
}

/// Everyone at 40 life, except these seats.
fn lives(g: &Game, others: &[(usize, i32)]) -> Vec<i32> {
    let mut v = vec![40; g.n_players()];
    for &(q, l) in others {
        v[q] = l;
    }
    v
}

/// Which cards `viewer`'s imagined games have in `card`'s place, over many seeds.
fn imagined(g: &Game, viewer: usize, card: ObjId) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for seed in 1..=40 {
        let mut w = g.clone();
        w.determinize(viewer, seed);
        let name = w.def_of(card).name.clone();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// `who` looks at `cards` and has chosen some: their own guesses keep all of them and the same answers.
/// The others' do too if the cards are `revealed`; if not, each of these cards can be another one.
fn check_guesses(g: &Game, who: usize, cards: &[ObjId], revealed: bool) {
    let n = g.n_players();
    for viewer in 0..n {
        for &c in cards {
            let names = imagined(g, viewer, c);
            if viewer == who || revealed {
                assert_eq!(names, [g.def_of(c).name.clone()], "{n} seats, viewer {viewer}");
            } else {
                assert!(names.len() > 1, "{n} seats: {viewer} knows a card: {names:?}");
            }
        }
        if viewer == who || revealed {
            for seed in 1..=20 {
                let mut w = g.clone();
                w.determinize(viewer, seed);
                assert_eq!(w.legal_actions(), g.legal_actions(), "{n} seats, viewer {viewer}");
            }
        }
    }
}

fn activate_x(g: &mut Game, id: ObjId, n: usize, x: u8) {
    let a = Action::ActivateX {
        id,
        n,
        victim: None,
        x,
    };
    act(g, a);
}

// ---- the lane's list ----

#[test]
fn every_lane_looks2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_LOOKS2_SCRIPTED {
        supported(name);
    }
}

// ---- T'Chaka, Venerable King ----

#[test]
fn tchaka_mills_three_and_may_take_an_artifact_or_land() {
    for mut g in tables() {
        let t = top(&mut g, 0, &["Sol Ring", "Bear Cub", "Forest", "Island"]);
        let c = hand(&mut g, 0, "T'Chaka, Venerable King");
        let mut offers = Vec::new();
        cast_with(&mut g, c, |g| {
            offers = offered(g);
            assert!(g.legal_actions().contains(&Action::No), "you may");
            names(&["Forest"])(g)
        });
        assert_eq!(sorted(&offers), sorted(&[t[0], t[2]]));
        assert_eq!(zone(&g, t[2]), Zone::Hand);
        assert_eq!(count(&g, &t[..2], Zone::Graveyard), 2);
        assert_eq!(zone(&g, t[3]), Zone::Library);
    }
}

#[test]
fn tchaka_in_the_graveyard_makes_you_the_monarch_while_you_have_your_commander() {
    for mut g in tables() {
        let c = graveyard(&mut g, 0, "T'Chaka, Venerable King");
        assert!(!can_activate(&g, c, 0), "no commander");
        let bello = g.commanders[0].unwrap();
        cast_with(&mut g, bello, first);
        assert_eq!(zone(&g, bello), Zone::Battlefield);
        activate(&mut g, c, 0);
        assert_eq!(zone(&g, c), Zone::Exile, "a cost");
        settle(&mut g);
        assert_eq!(g.monarch.map(|m| m.0), Some(0));
    }
}

// ---- Mole Module ----

#[test]
fn mole_module_mills_four_and_may_put_a_permanent_card_from_among_them() {
    for take in [true, false] {
        for mut g in tables() {
            let v = put(&mut g, 0, "Mole Module");
            let driver = put(&mut g, 0, "Bear Cub");
            assert!(g.def_of(v).keywords.has(Keywords::MENACE));
            let t = top(&mut g, 0, &["Murder", "Forest", "Serra Angel", "Shock", "Island"]);
            activate(&mut g, v, 0);
            settle(&mut g);
            assert!(g.obj(driver).tapped && g.types_of(v).creature);
            let want: &[&str] = if take { &["Serra Angel"] } else { &[] };
            let mut offers = Vec::new();
            let q = hit_seat(&g);
            attack_with(&mut g, &[(v, q)], |g| {
                offers = offered(g);
                assert_eq!(asks(g), Some(W4cP4Ask::ToBattlefield));
                names(want)(g)
            });
            assert_eq!(life(&g), lives(&g, &[(q, 34)]));
            assert_eq!(sorted(&offers), sorted(&t[1..3]));
            assert_eq!(on_battlefield(&g, t[2], 0), take);
            assert_eq!(count(&g, &t[..4], Zone::Graveyard), if take { 3 } else { 4 });
            assert_eq!(zone(&g, t[4]), Zone::Library);
        }
    }
}

// ---- Gamekeeper ----

#[test]
fn gamekeeper_exiled_brings_the_next_creature() {
    for mut g in tables() {
        let k = put(&mut g, 0, "Gamekeeper");
        let t = top(&mut g, 0, &["Murder", "Forest", "Serra Angel", "Shock"]);
        kill(&mut g, k, yes_or_first);
        assert_eq!(zone(&g, k), Zone::Exile);
        assert!(on_battlefield(&g, t[2], 0));
        assert_eq!(count(&g, &t[..2], Zone::Graveyard), 2);
        assert_eq!(zone(&g, t[3]), Zone::Library);
    }
}

#[test]
fn gamekeeper_not_exiled_does_nothing() {
    for mut g in tables() {
        let k = put(&mut g, 0, "Gamekeeper");
        let t = top(&mut g, 0, &["Murder", "Serra Angel"]);
        kill(&mut g, k, no_or_first);
        assert_eq!(zone(&g, k), Zone::Graveyard);
        assert_eq!(count(&g, &t, Zone::Library), 2);
    }
}

// ---- Ancient Stirrings ----

#[test]
fn ancient_stirrings_takes_a_colorless_card() {
    for mut g in tables() {
        let names5 = [
            "Sol Ring",
            "Bear Cub",
            "Forest",
            "Murder",
            "Memnite",
            "Mind Stone",
        ];
        let t = top(&mut g, 0, &names5);
        let c = hand(&mut g, 0, "Ancient Stirrings");
        let mut offers = Vec::new();
        cast_with(&mut g, c, |g| {
            if asks(g).is_some() {
                offers = offered(g);
                assert!(g.legal_actions().contains(&Action::No), "you may");
            }
            names(&["Memnite"])(g)
        });
        assert_eq!(sorted(&offers), sorted(&[t[0], t[2], t[4]]));
        assert_eq!(zone(&g, t[4]), Zone::Hand);
        assert_eq!(bottom(&g, 0, 4), sorted(&t[..4]));
        assert_eq!(g.players[0].library.last(), Some(&t[5]));
    }
}

// ---- Soothsaying ----

#[test]
fn soothsaying_puts_the_top_x_back_in_the_order_you_choose() {
    for mut g in tables() {
        let s = put(&mut g, 0, "Soothsaying");
        let t = top(&mut g, 0, &["Murder", "Bear Cub", "Shock", "Sol Ring"]);
        activate_x(&mut g, s, 1, 3);
        // Bear Cub first (lowest), then Murder, then Shock on top.
        run(&mut g, names(&["Bear Cub", "Murder", "Shock"]));
        let lib = &g.players[0].library;
        let four: Vec<ObjId> = lib.iter().rev().take(4).copied().collect();
        assert_eq!(four, [t[2], t[0], t[1], t[3]]);
    }
}

#[test]
fn soothsaying_shuffles() {
    for mut g in tables() {
        let s = put(&mut g, 0, "Soothsaying");
        let before = g.players[0].library.clone();
        activate(&mut g, s, 0);
        settle(&mut g);
        assert_ne!(g.players[0].library, before);
        assert_eq!(sorted(&g.players[0].library), sorted(&before));
        assert_eq!(lands_tapped(&g, 0), 5);
    }
}

// ---- Sapling of Colfenor ----

#[test]
fn sapling_of_colfenor_gains_toughness_loses_power_and_takes_the_creature() {
    for mut g in tables() {
        let s = put(&mut g, 0, "Sapling of Colfenor");
        let t = top(&mut g, 0, &["Elvish Warrior", "Murder"]);
        let q = hit_seat(&g);
        attack_with(&mut g, &[(s, q)], first);
        assert_eq!(g.players[0].life, 41, "+3, -2");
        assert_eq!(zone(&g, t[0]), Zone::Hand);
        assert_eq!(zone(&g, t[1]), Zone::Library);
    }
}

#[test]
fn sapling_of_colfenor_leaves_anything_else_on_top() {
    for mut g in tables() {
        let s = put(&mut g, 0, "Sapling of Colfenor");
        let t = top(&mut g, 0, &["Forest"]);
        let q = hit_seat(&g);
        attack_with(&mut g, &[(s, q)], first);
        assert_eq!(g.players[0].life, 40);
        assert_eq!(g.players[0].library.last(), Some(&t[0]));
    }
}

/// CR 604.3: characteristic-defining abilities "function in all zones". Nighthawk Scavenger's power is 1
/// plus the card types in its owner's opponents' graveyards, its toughness 3.
#[test]
fn sapling_of_colfenor_counts_a_cards_star() {
    for mut g in tables() {
        let last = g.n_players() - 1;
        graveyard(&mut g, last, "Shock");
        let s = put(&mut g, 0, "Sapling of Colfenor");
        let t = top(&mut g, 0, &["Nighthawk Scavenger"]);
        let q = hit_seat(&g);
        attack_with(&mut g, &[(s, q)], first);
        assert_eq!(g.players[0].life, 41, "+3, -(1 + 1)");
        assert_eq!(zone(&g, t[0]), Zone::Hand);
    }
}

/// In the order the card says it: "gain life equal to that card's toughness, lose life equal to its power".
/// Serra Avatar's power is the life total after the gain by then. No ruling on this was found; it's CR
/// 608.2c (instructions are followed in the order written) with 608.2h (read as the effect is applied).
#[test]
fn sapling_of_colfenor_reads_serra_avatars_power_after_the_gain() {
    for mut g in tables() {
        let s = put(&mut g, 0, "Sapling of Colfenor");
        top(&mut g, 0, &["Serra Avatar"]);
        let q = hit_seat(&g);
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
        let how = if g.n_players() > 2 {
            Action::AttackPlayer(s, q)
        } else {
            Action::Attack(s)
        };
        act(&mut g, how);
        act(&mut g, Action::FinishAttacks);
        let mut guard = 0;
        while g.players[0].life == 40 && g.step == Step::DeclareAttackers {
            guard += 1;
            assert!(guard < 50);
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.players[0].life, 0, "+40, then -80");
    }
}

// ---- Audacious Reshapers ----

#[test]
fn audacious_reshapers_digs_for_an_artifact_and_hits_you_for_each_card() {
    for mut g in tables() {
        let r = put(&mut g, 0, "Audacious Reshapers");
        assert!(!can_activate(&g, r, 0), "no artifact to sacrifice");
        let ring = put(&mut g, 0, "Sol Ring");
        let t = top(&mut g, 0, &["Murder", "Forest", "Memnite", "Shock"]);
        activate(&mut g, r, 0);
        settle(&mut g);
        assert_eq!(zone(&g, ring), Zone::Graveyard);
        assert!(g.obj(r).tapped);
        assert!(on_battlefield(&g, t[2], 0));
        assert_eq!(bottom(&g, 0, 2), sorted(&t[..2]));
        assert_eq!(zone(&g, t[3]), Zone::Library);
        let n = g.n_players();
        assert_eq!(life(&g), [vec![37], vec![40; n - 1]].concat());
    }
}

// ---- Aspiring Champion ----

#[test]
fn aspiring_champion_becomes_a_demon_that_hits_each_opponent() {
    for mut g in tables() {
        let c = put(&mut g, 0, "Aspiring Champion");
        assert!(g.def_of(c).keywords.has(Keywords::MENACE));
        let t = top(&mut g, 0, &["Murder", "Bloodgift Demon"]);
        let size = g.players[0].library.len();
        let q = hit_seat(&g);
        attack_with(&mut g, &[(c, q)], first);
        assert_eq!(zone(&g, c), Zone::Graveyard);
        assert!(on_battlefield(&g, t[1], 0));
        assert_eq!(zone(&g, t[0]), Zone::Library, "shuffled in");
        assert_eq!(g.players[0].library.len(), size - 1);
        let want = if g.n_players() == 2 {
            vec![40, 32]
        } else {
            vec![40, 35, 32, 35]
        };
        assert_eq!(life(&g), want);
    }
}

#[test]
fn aspiring_champion_brings_any_other_creature_without_damage() {
    for mut g in tables() {
        let c = put(&mut g, 0, "Aspiring Champion");
        let t = top(&mut g, 0, &["Serra Angel"]);
        let q = hit_seat(&g);
        attack_with(&mut g, &[(c, q)], first);
        assert!(on_battlefield(&g, t[0], 0));
        assert_eq!(life(&g), lives(&g, &[(q, 37)]));
    }
}

// ---- Industrial Advancement ----

#[test]
fn industrial_advancement_looks_as_deep_as_the_sacrificed_creatures_mana_value() {
    for mut g in tables() {
        put(&mut g, 0, "Industrial Advancement");
        let rats = put(&mut g, 0, "Typhoid Rats");
        let angel = put(&mut g, 0, "Serra Angel"); // mana value 5
        let deck = [
            "Murder",
            "Bear Cub",
            "Forest",
            "Bloodgift Demon",
            "Shock",
            "Memnite",
        ];
        let t = top(&mut g, 0, &deck);
        let mut offers = Vec::new();
        advance(&mut g, |g| g.step == Step::End);
        run(&mut g, |g| match g.decision {
            Some(Decision::SacrificeOneOf { .. }) => Action::Pick(angel),
            Some(Decision::May) => Action::Yes,
            _ => {
                offers = offered(g);
                names(&["Bloodgift Demon"])(g)
            }
        });
        assert_eq!(
            (zone(&g, angel), zone(&g, rats)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!(sorted(&offers), sorted(&[t[1], t[3]]), "five cards");
        assert!(on_battlefield(&g, t[3], 0));
        assert_eq!(bottom(&g, 0, 4), sorted(&[t[0], t[1], t[2], t[4]]));
        assert_eq!(g.players[0].library.last(), Some(&t[5]));
    }
}

#[test]
fn industrial_advancement_declined_looks_at_nothing() {
    for mut g in tables() {
        put(&mut g, 0, "Industrial Advancement");
        let rats = put(&mut g, 0, "Typhoid Rats");
        let t = top(&mut g, 0, &["Bear Cub"]);
        advance(&mut g, |g| g.step == Step::End);
        run(&mut g, |g| {
            assert_eq!(g.decision, Some(Decision::May), "nothing else is asked");
            Action::No
        });
        assert_eq!(zone(&g, rats), Zone::Battlefield);
        assert_eq!(g.players[0].library.last(), Some(&t[0]));
    }
}

/// CR 719.3b: a prototyped permanent has only the alternative mana cost: {2}{G}, not {6}.
#[test]
fn industrial_advancement_reads_a_prototypes_own_mana_value() {
    for prototyped in [true, false] {
        for mut g in tables() {
            put(&mut g, 0, "Industrial Advancement");
            let cc = if prototyped {
                let cc = hand(&mut g, 0, "Cradle Clearcutter");
                act(&mut g, Action::CastAlternative(cc));
                settle(&mut g);
                cc
            } else {
                put(&mut g, 0, "Cradle Clearcutter")
            };
            assert_eq!(g.power(cc), if prototyped { 1 } else { 3 });
            let deck = [
                "Bear Cub",
                "Murder",
                "Forest",
                "Serra Angel",
                "Shock",
                "Memnite",
                "Bloodgift Demon",
            ];
            let t = top(&mut g, 0, &deck);
            let mut offers = Vec::new();
            advance(&mut g, |g| g.step == Step::End);
            run(&mut g, |g| match g.decision {
                Some(Decision::May) => Action::Yes,
                _ => {
                    offers = offered(g);
                    names(&["Bear Cub"])(g)
                }
            });
            assert_eq!(zone(&g, cc), Zone::Graveyard);
            let want: &[ObjId] = if prototyped { &[t[0]] } else { &[t[0], t[3], t[5]] };
            assert_eq!(sorted(&offers), sorted(want));
            assert!(on_battlefield(&g, t[0], 0));
        }
    }
}

/// The same for lane A's counts: "the greatest mana value among artifacts you control".
#[test]
fn one_with_the_machine_reads_a_prototypes_own_mana_value() {
    for prototyped in [true, false] {
        for mut g in tables() {
            if prototyped {
                let cc = hand(&mut g, 0, "Cradle Clearcutter");
                act(&mut g, Action::CastAlternative(cc));
                settle(&mut g);
            } else {
                put(&mut g, 0, "Cradle Clearcutter");
            }
            let before = g.players[0].hand.len();
            let c = hand(&mut g, 0, "One with the Machine");
            cast_with(&mut g, c, first);
            let drawn = g.players[0].hand.len() - before;
            assert_eq!(drawn, if prototyped { 3 } else { 6 });
        }
    }
}

// ---- Empty the Laboratory ----

#[test]
fn empty_the_laboratory_trades_the_zombies_you_pick() {
    for mut g in tables() {
        let a = put(&mut g, 0, "Diregraf Ghoul");
        put(&mut g, 0, "Gravecrawler");
        let c = put(&mut g, 0, "Diregraf Ghoul");
        put(&mut g, 0, "Bear Cub");
        let deck = [
            "Bear Cub",
            "Gravecrawler",
            "Forest",
            "Fleshbag Marauder",
            "Diregraf Ghoul",
        ];
        let t = top(&mut g, 0, &deck);
        let s = hand(&mut g, 0, "Empty the Laboratory");
        act(&mut g, Action::CastX(s, 2));
        let mut picks = vec![a, c];
        let mut offers = Vec::new();
        run(&mut g, |g| match &g.decision {
            Some(Decision::SacrificeOneOf { cards }) if !picks.is_empty() => {
                offers.push(cards.len());
                Action::Pick(picks.remove(0))
            }
            _ => first(g),
        });
        assert_eq!(offers, [3, 2], "the Zombies, not the Bear");
        assert_eq!(count(&g, &[a, c], Zone::Graveyard), 2);
        assert!(zone(&g, t[1]) != Zone::Library && zone(&g, t[3]) != Zone::Library);
        assert_eq!(bottom(&g, 0, 2), sorted(&[t[0], t[2]]));
        assert_eq!(zone(&g, t[4]), Zone::Library, "only two");
    }
}

#[test]
fn empty_the_laboratory_with_too_few_zombies_takes_all_of_them() {
    for mut g in tables() {
        let a = put(&mut g, 0, "Diregraf Ghoul");
        let t = top(&mut g, 0, &["Gravecrawler", "Diregraf Ghoul"]);
        let s = hand(&mut g, 0, "Empty the Laboratory");
        act(&mut g, Action::CastX(s, 3));
        settle(&mut g);
        assert_eq!(zone(&g, a), Zone::Graveyard);
        assert!(on_battlefield(&g, t[0], 0));
        assert_eq!(zone(&g, t[1]), Zone::Library, "one for one");
    }
}

// ---- Conjurer's Mantle ----

#[test]
fn conjurers_mantle_finds_a_card_of_the_attackers_type() {
    for mut g in tables() {
        let m = put(&mut g, 0, "Conjurer's Mantle");
        let elf = put(&mut g, 0, "Elvish Warrior");
        let deck = [
            "Llanowar Elves",
            "Bear Cub",
            "Fleshbag Marauder", // a Warrior
            "Forest",
            "Changeling Outcast",
            "Murder",
            "Elvish Mystic",
        ];
        let t = top(&mut g, 0, &deck);
        activate(&mut g, m, 0);
        run(&mut g, pick(vec![obj(elf)]));
        assert_eq!(attached(&g, m), Some(elf));
        assert_eq!((g.power(elf), g.toughness(elf)), (3, 4));
        let mut offers = Vec::new();
        let q = hit_seat(&g);
        attack_with(&mut g, &[(elf, q)], |g| {
            offers = offered(g);
            names(&["Llanowar Elves"])(g)
        });
        assert!(!g.obj(elf).tapped, "vigilance");
        assert_eq!(sorted(&offers), sorted(&[t[0], t[2], t[4]]));
        assert_eq!(zone(&g, t[0]), Zone::Hand);
        assert_eq!(bottom(&g, 0, 5), sorted(&t[1..6]));
        assert_eq!(zone(&g, t[6]), Zone::Library);
    }
}

#[test]
fn conjurers_mantle_ignores_other_attackers() {
    for mut g in tables() {
        let m = put(&mut g, 0, "Conjurer's Mantle");
        let elf = put(&mut g, 0, "Elvish Warrior");
        let bear = put(&mut g, 0, "Bear Cub");
        let t = top(&mut g, 0, &["Grizzly Bears", "Llanowar Elves"]);
        activate(&mut g, m, 0);
        run(&mut g, pick(vec![obj(elf)]));
        let q = hit_seat(&g);
        attack_with(&mut g, &[(bear, q)], |g| panic!("asked {:?}", g.decision));
        assert_eq!(count(&g, &t, Zone::Library), 2);
    }
}

/// CR 608.2h: "if it's no longer in that zone ... the effect uses the object's last known information". The
/// attacker is a Wizard only while Black Mage's Rod is on it.
#[test]
fn conjurers_mantle_remembers_the_types_of_an_attacker_that_left() {
    for blinked in [false, true] {
        for mut g in tables() {
            let mantle = put(&mut g, 0, "Conjurer's Mantle");
            let rod = put(&mut g, 0, "Black Mage's Rod");
            let bear = put(&mut g, 0, "Bear Cub");
            for gear in [mantle, rod] {
                activate(&mut g, gear, 0);
                run(&mut g, pick(vec![obj(bear)]));
                assert_eq!(attached(&g, gear), Some(bear));
            }
            assert!(g.has_subtype(bear, "Wizard"));
            let t = top(
                &mut g,
                0,
                &["Archaeomancer", "Grizzly Bears", "Forest", "Llanowar Elves"],
            );
            let (who, answer) = if blinked { (0, "Cloudshift") } else { (1, "Murder") };
            let answer = hand(&mut g, who, answer);
            let q = hit_seat(&g);
            advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
            let how = if g.n_players() > 2 {
                Action::AttackPlayer(bear, q)
            } else {
                Action::Attack(bear)
            };
            act(&mut g, how);
            act(&mut g, Action::FinishAttacks);
            while g.pending != Pending::Priority(who) {
                act(&mut g, Action::PassPriority);
            }
            assert!(!g.items.is_empty(), "the Mantle's trigger waits");
            act(&mut g, Action::Cast(answer));
            let mut offers = Vec::new();
            run(&mut g, |g| {
                if asks(g).is_some() {
                    offers = offered(g);
                }
                let l = g.legal_actions();
                let target = Action::Target(obj(bear));
                if l.contains(&target) {
                    target
                } else {
                    names(&["Archaeomancer"])(g)
                }
            });
            let there = zone(&g, bear) == Zone::Battlefield;
            assert_eq!(there, blinked);
            assert!(!g.has_subtype(bear, "Wizard"));
            assert_eq!(sorted(&offers), sorted(&t[..2]), "a Wizard and a Bear");
            assert_eq!(zone(&g, t[0]), Zone::Hand);
        }
    }
}

/// Another player's guess doesn't tell which of the six share a type: what it offers does share one.
#[test]
fn conjurers_mantle_doesnt_tell_the_others_which_cards_match() {
    for mut g in tables() {
        let mantle = put(&mut g, 0, "Conjurer's Mantle");
        let elf = put(&mut g, 0, "Elvish Warrior");
        let t = top(&mut g, 0, &["Llanowar Elves", "Bear Cub", "Elvish Mystic"]);
        activate(&mut g, mantle, 0);
        run(&mut g, pick(vec![obj(elf)]));
        let q = hit_seat(&g);
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
        let how = if g.n_players() > 2 {
            Action::AttackPlayer(elf, q)
        } else {
            Action::Attack(elf)
        };
        act(&mut g, how);
        act(&mut g, Action::FinishAttacks);
        to_question(&mut g);
        assert_eq!(sorted(&offered(&g)), sorted(&[t[0], t[2]]));
        for viewer in 1..g.n_players() {
            for seed in 1..=20 {
                let mut w = g.clone();
                w.determinize(viewer, seed);
                for c in offered(&w) {
                    assert!(w.has_subtype(c, "Elf") || w.has_subtype(c, "Warrior"));
                }
            }
        }
        check_guesses(&g, 0, &t, false);
    }
}

// ---- For the Ancestors ----

#[test]
fn for_the_ancestors_takes_any_number_of_the_chosen_type() {
    for mut g in tables() {
        let deck = [
            "Llanowar Elves",
            "Bear Cub",
            "Elvish Mystic",
            "Forest",
            "Changeling Outcast",
            "Murder",
            "Elvish Warrior",
        ];
        let t = top(&mut g, 0, &deck);
        let c = hand(&mut g, 0, "For the Ancestors");
        let mut offers = Vec::new();
        cast_with(&mut g, c, |g| {
            if asks(g).is_some() && offers.is_empty() {
                offers = offered(g);
            }
            type_then("Elf", &["Llanowar Elves", "Elvish Mystic"])(g)
        });
        assert_eq!(sorted(&offers), sorted(&[t[0], t[2], t[4]]));
        assert_eq!(count(&g, &[t[0], t[2]], Zone::Hand), 2);
        assert_eq!(bottom(&g, 0, 4), sorted(&[t[1], t[3], t[4], t[5]]));
        assert_eq!(zone(&g, t[6]), Zone::Library);
        assert_eq!(zone(&g, c), Zone::Graveyard);
        // Again from the graveyard, for another type.
        let turn = if g.n_players() == 2 { 5 } else { 7 };
        turn_of(&mut g, turn, 0);
        let t = top(&mut g, 0, &["Elvish Warrior", "Grizzly Bears"]);
        act(&mut g, Action::CastFlashback(c));
        run(&mut g, type_then("Bear", &["Grizzly Bears"]));
        assert_eq!((zone(&g, t[0]), zone(&g, t[1])), (Zone::Library, Zone::Hand));
        assert_eq!(zone(&g, c), Zone::Exile);
    }
}

// ---- Dream Cache ----

#[test]
fn dream_cache_puts_both_on_top_or_both_on_the_bottom() {
    for on_top in [true, false] {
        for mut g in tables() {
            let bear = hand(&mut g, 0, "Bear Cub");
            let t = top(&mut g, 0, &["Murder", "Shock", "Sol Ring", "Memnite"]);
            let c = hand(&mut g, 0, "Dream Cache");
            let mut asked = Vec::new();
            cast_with(&mut g, c, |g| {
                asked.push((asks(g).unwrap(), g.legal_actions().contains(&Action::No)));
                match asked.len() {
                    1 if !on_top => Action::No,
                    n if n == usize::from(!on_top) + 1 => Action::Pick(bear),
                    _ => Action::Pick(t[0]),
                }
            });
            assert_eq!(count(&g, &t[1..3], Zone::Hand), 2);
            let lib = &g.players[0].library;
            if on_top {
                let want = [
                    (W4cP4Ask::HandToTopElseBottom, true),
                    (W4cP4Ask::HandToTop, false),
                ];
                assert_eq!(asked, want);
                let three: Vec<ObjId> = lib.iter().rev().take(3).copied().collect();
                assert_eq!(three, [t[0], bear, t[3]]);
            } else {
                let want = [
                    (W4cP4Ask::HandToTopElseBottom, true),
                    (W4cP4Ask::HandToBottom, false),
                    (W4cP4Ask::HandToBottom, false),
                ];
                assert_eq!(asked, want);
                assert_eq!(lib[..2], [t[0], bear]);
                assert_eq!(lib.last(), Some(&t[3]));
            }
        }
    }
}

// ---- Ao, the Dawn Sky ----

/// Answers a mode question with `m`, else with `f`.
fn mode_then(m: u8, mut f: impl FnMut(&Game) -> Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if g.legal_actions().contains(&Action::Mode(m)) {
            Action::Mode(m)
        } else {
            f(g)
        }
    }
}

#[test]
fn ao_puts_nonland_permanents_with_total_mana_value_four() {
    for mut g in tables() {
        let ao = put(&mut g, 0, "Ao, the Dawn Sky");
        assert!(g.keywords(ao).has(Keywords::FLYING.with(Keywords::VIGILANCE)));
        let deck = [
            "Bear Cub",     // 2
            "Forest",       // a land
            "Mind Stone",   // 2
            "Serra Angel",  // 5
            "Typhoid Rats", // 1
            "Shock",        // no permanent
            "Memnite",      // 0
            "Gravecrawler", // the eighth card
        ];
        let t = top(&mut g, 0, &deck);
        let mut offers = Vec::new();
        kill(
            &mut g,
            ao,
            mode_then(0, |g| {
                offers.push(sorted(&offered(g)));
                assert!(g.legal_actions().contains(&Action::No));
                names(&["Bear Cub", "Mind Stone", "Memnite"])(g)
            }),
        );
        assert_eq!(offers.len(), 3);
        assert_eq!(offers[0], sorted(&[t[0], t[2], t[4], t[6]]));
        assert_eq!(offers[1], sorted(&[t[2], t[4], t[6]]));
        assert_eq!(offers[2], [t[6]], "only the free one fits");
        assert_eq!(count(&g, &[t[0], t[2], t[6]], Zone::Battlefield), 3);
        assert_eq!(bottom(&g, 0, 4), sorted(&[t[1], t[3], t[4], t[5]]));
        assert_eq!(zone(&g, t[7]), Zone::Library);
    }
}

#[test]
fn ao_puts_counters_on_your_creatures_and_vehicles() {
    for mut g in tables() {
        let ao = put(&mut g, 0, "Ao, the Dawn Sky");
        let bear = put(&mut g, 0, "Bear Cub");
        let copter = put(&mut g, 0, "Smuggler's Copter");
        let ring = put(&mut g, 0, "Sol Ring");
        let theirs = put(&mut g, 1, "Bear Cub");
        kill(&mut g, ao, mode_then(1, first));
        let counters = [bear, copter, ring, theirs].map(|x| g.obj(x).counters);
        assert_eq!(counters, [2, 2, 0, 0]);
    }
}

// ---- Selective Adaptation ----

#[test]
fn selective_adaptation_takes_one_card_for_each_keyword() {
    for mut g in tables() {
        let deck = [
            "Healer's Hawk",     // flying, lifelink
            "Bear Cub",          // none
            "Serra Angel",       // flying, vigilance
            "Forest",            // none
            "Colossal Dreadmaw", // trample
            "Typhoid Rats",      // deathtouch
            "Murder",            // none
        ];
        let t = top(&mut g, 0, &deck);
        let c = hand(&mut g, 0, "Selective Adaptation");
        act(&mut g, Action::Cast(c));
        to_question(&mut g);
        // Without the Hawk, flying or lifelink would be left; without the Angel, flying or vigilance.
        assert_eq!(asks(&g), Some(W4cP4Ask::ToBattlefield), "all four, so no choice");
        assert_eq!(sorted(&offered(&g)), sorted(&[t[0], t[2], t[4], t[5]]));
        assert!(!g.legal_actions().contains(&Action::No));
        run(&mut g, names(&["Serra Angel"]));
        assert!(on_battlefield(&g, t[2], 0));
        assert_eq!(count(&g, &[t[0], t[4], t[5]], Zone::Hand), 3);
        assert_eq!(count(&g, &[t[1], t[3], t[6]], Zone::Graveyard), 3);
    }
}

/// Ruling of 2020-04-17 (in substance): if a card has more than one of the listed keywords, you pick which
/// keyword you're choosing it for.
#[test]
fn selective_adaptation_doesnt_lose_flying_to_a_flyer_chosen_for_first_strike() {
    for mut g in tables() {
        // The only flyer also has first strike, and Thalia has only first strike: chosen for first strike,
        // the flyer would leave flying without a card. Chosen for flying, both are filled.
        let deck = [
            "Drana, Liberator of Malakir",
            "Thalia, Guardian of Thraben",
            "Bear Cub",
            "Forest",
            "Murder",
            "Shock",
            "Island",
        ];
        let t = top(&mut g, 0, &deck);
        assert!(g
            .def_of(t[0])
            .keywords
            .has(Keywords::FLYING.with(Keywords::FIRST_STRIKE)));
        let c = hand(&mut g, 0, "Selective Adaptation");
        act(&mut g, Action::Cast(c));
        to_question(&mut g);
        assert_eq!(
            asks(&g),
            Some(W4cP4Ask::ToBattlefield),
            "both are chosen, so no choice"
        );
        assert_eq!(sorted(&offered(&g)), sorted(&t[..2]));
        run(&mut g, names(&["Thalia, Guardian of Thraben"]));
        assert!(on_battlefield(&g, t[1], 0));
        assert_eq!(zone(&g, t[0]), Zone::Hand);
        assert_eq!(count(&g, &t[2..], Zone::Graveyard), 5);
    }
}

#[test]
fn selective_adaptation_asks_which_cards_when_several_have_the_same_keyword() {
    for hawk_first in [true, false] {
        for mut g in tables() {
            // Flying can go to any of the three, lifelink only to Healer's Hawk: one plain flyer with it.
            let deck = [
                "Healer's Hawk",
                "Ornithopter",
                "Suntail Hawk",
                "Forest",
                "Murder",
                "Shock",
                "Island",
            ];
            let t = top(&mut g, 0, &deck);
            let c = hand(&mut g, 0, "Selective Adaptation");
            act(&mut g, Action::Cast(c));
            to_question(&mut g);
            assert_eq!(asks(&g), Some(W4cP4Ask::ForAKeyword));
            assert_eq!(sorted(&offered(&g)), sorted(&t[..3]));
            assert!(!g.legal_actions().contains(&Action::No));
            act(&mut g, Action::Pick(t[if hawk_first { 0 } else { 1 }]));
            assert_eq!(asks(&g), Some(W4cP4Ask::ForAKeyword));
            let left = if hawk_first { &t[1..3] } else { &t[..1] };
            assert_eq!(sorted(&offered(&g)), sorted(left));
            assert!(
                !g.legal_actions().contains(&Action::No),
                "lifelink can be filled too"
            );
            act(&mut g, Action::Pick(t[if hawk_first { 1 } else { 0 }]));
            run(&mut g, names(&["Healer's Hawk"]));
            assert!(on_battlefield(&g, t[0], 0));
            assert_eq!(zone(&g, t[1]), Zone::Hand);
            assert_eq!(count(&g, &t[2..], Zone::Graveyard), 5);
        }
    }
}

#[test]
fn selective_adaptation_with_no_keywords_bins_everything() {
    for mut g in tables() {
        let deck = [
            "Bear Cub",
            "Forest",
            "Murder",
            "Shock",
            "Island",
            "Sol Ring",
            "Grizzly Bears",
        ];
        let t = top(&mut g, 0, &deck);
        let c = hand(&mut g, 0, "Selective Adaptation");
        cast_with(&mut g, c, |g| panic!("asked {:?}", g.decision));
        assert_eq!(count(&g, &t, Zone::Graveyard), 7);
    }
}

// ---- guesses in the middle of a look ----

#[test]
fn a_guess_keeps_the_cards_selective_adaptation_revealed_and_chose() {
    for mut g in tables() {
        let deck = [
            "Healer's Hawk",
            "Ornithopter",
            "Suntail Hawk",
            "Forest",
            "Murder",
            "Shock",
            "Island",
        ];
        let t = top(&mut g, 0, &deck);
        let c = hand(&mut g, 0, "Selective Adaptation");
        act(&mut g, Action::Cast(c));
        to_question(&mut g);
        act(&mut g, Action::Pick(t[0]));
        assert_eq!(sorted(&offered(&g)), sorted(&t[1..3]));
        check_guesses(&g, 0, &t, true);
    }
}

#[test]
fn a_guess_keeps_the_cards_ao_chose_for_you_alone() {
    for mut g in tables() {
        let ao = put(&mut g, 0, "Ao, the Dawn Sky");
        let deck = [
            "Bear Cub",
            "Forest",
            "Mind Stone",
            "Serra Angel",
            "Typhoid Rats",
            "Shock",
            "Memnite",
        ];
        let t = top(&mut g, 0, &deck);
        let m = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(m));
        let mut guard = 0;
        while asks(&g).is_none() {
            guard += 1;
            assert!(guard < 200);
            let l = g.legal_actions();
            let a = [Action::Target(obj(ao)), Action::Mode(0), Action::PassPriority]
                .into_iter()
                .find(|a| l.contains(a));
            act(&mut g, a.unwrap_or(l[0]));
        }
        act(&mut g, Action::Pick(t[0]));
        assert_eq!(sorted(&offered(&g)), sorted(&[t[2], t[4], t[6]]));
        check_guesses(&g, 0, &t, false);
    }
}

/// Lane p4's "a [this] and/or a [that]".
#[test]
fn a_guess_keeps_the_cards_kaalia_chose_for_you_alone() {
    for mut g in tables() {
        let deck = [
            "Serra Angel",
            "Rune-Scarred Demon",
            "Shivan Dragon",
            "Chardalyn Dragon",
            "Murder",
            "Bear Cub",
        ];
        let t = top(&mut g, 0, &deck);
        let k = hand(&mut g, 0, "Kaalia, Zenith Seeker");
        act(&mut g, Action::Cast(k));
        to_question(&mut g);
        act(&mut g, Action::Pick(t[2]));
        assert_eq!(sorted(&offered(&g)), sorted(&t[..2]));
        check_guesses(&g, 0, &t, false);
    }
}

// ---- Gandalf, Westward Voyager ----

/// Only the last opponent's top card is `shared`; the others' are Plains.
fn gandalf_and(g: &mut Game, shared: &str) -> ObjId {
    put(g, 0, "Gandalf, Westward Voyager");
    let last = g.n_players() - 1;
    top(g, last, &[shared])[0]
}

fn hands(g: &Game) -> Vec<usize> {
    g.players.iter().map(|p| p.hand.len()).collect()
}

#[test]
fn gandalf_copies_a_spell_that_shares_a_type_with_a_top_card() {
    for mut g in tables() {
        let shock = gandalf_and(&mut g, "Shock");
        let last = g.n_players() - 1;
        let before = hands(&g);
        let c = hand(&mut g, 0, "Opportunity");
        // Both at yourself.
        cast_with(&mut g, c, pick(vec![Target::Player(0)]));
        let mut want: Vec<usize> = before.iter().map(|n| n + 1).collect();
        want[0] = before[0] + 8;
        assert_eq!(hands(&g), want);
        assert_eq!((zone(&g, shock), g.obj(shock).owner), (Zone::Hand, last));
    }
}

#[test]
fn gandalf_draws_when_no_top_card_shares_a_type() {
    for mut g in tables() {
        let bear = gandalf_and(&mut g, "Bear Cub");
        let before = hands(&g);
        let c = hand(&mut g, 0, "Opportunity");
        cast_with(&mut g, c, pick(vec![Target::Player(0)]));
        let mut want = before.clone();
        want[0] += 5;
        assert_eq!(hands(&g), want);
        assert_eq!(zone(&g, bear), Zone::Library);
    }
}

#[test]
fn gandalf_copies_a_permanent_spell_as_a_token() {
    for mut g in tables() {
        gandalf_and(&mut g, "Bear Cub");
        let c = hand(&mut g, 0, "Colossal Dreadmaw");
        cast_with(&mut g, c, first);
        assert!(on_battlefield(&g, c, 0));
        assert_eq!(tokens(&g, 0, "Colossal Dreadmaw").len(), 1);
    }
}

#[test]
fn gandalf_still_copies_a_spell_countered_in_response() {
    for mut g in tables() {
        gandalf_and(&mut g, "Bear Cub");
        let no = hand(&mut g, 1, "Counterspell");
        let c = hand(&mut g, 0, "Colossal Dreadmaw");
        act(&mut g, Action::Cast(c));
        while g.pending != Pending::Priority(1) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.items.len(), 2, "the trigger waits");
        act(&mut g, Action::Cast(no));
        run(&mut g, pick(vec![obj(c)]));
        assert_eq!(zone(&g, c), Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Colossal Dreadmaw").len(), 1);
    }
}

/// CR 716.3b: "While on the stack as an Adventure, the spell has only its alternative characteristics".
/// Spew Flame ({4}{R}) is a sorcery and no creature spell, though its card is Smaug.
#[test]
fn gandalf_reads_only_the_adventure_that_was_cast() {
    for shares in [false, true] {
        for mut g in tables() {
            gandalf_and(&mut g, if shares { "Harmonize" } else { "Bear Cub" });
            let big = put(&mut g, 1, "Colossal Dreadmaw"); // 6/6
            let before = hands(&g);
            let c = hand(&mut g, 0, "Smaug, the Great Calamity // Spew Flame");
            act(&mut g, Action::CastOmen(c));
            run(&mut g, pick(vec![obj(big)]));
            let mut want: Vec<usize> = before.iter().map(|n| n + usize::from(shares)).collect();
            want[0] = before[0] + usize::from(!shares);
            assert_eq!(hands(&g), want);
            let left = zone(&g, big) != Zone::Battlefield;
            assert_eq!(left, shares, "5 damage once, or twice");
        }
    }
}

#[test]
fn gandalf_ignores_cheaper_spells() {
    for mut g in tables() {
        gandalf_and(&mut g, "Harmonize");
        let before = hands(&g);
        let c = hand(&mut g, 0, "Harmonize"); // mana value 4
        cast_with(&mut g, c, first);
        let mut want = before.clone();
        want[0] += 3;
        assert_eq!(hands(&g), want);
    }
}

// ---- games without these cards ----

#[test]
fn attacks_with_equipment_play_the_same_with_the_hook_on() {
    // The attack hook is on in a game with a Conjurer's Mantle anywhere: here in a graveyard.
    let play = |n: usize, hook: bool| {
        let mut g = multi(n);
        let extra = if hook { "Conjurer's Mantle" } else { "Murder" };
        g.add_card(n - 1, cid(extra), Zone::Graveyard);
        let bat = put(&mut g, 0, "Lightning Greaves");
        let bear = put(&mut g, 0, "Bear Cub");
        activate(&mut g, bat, 0);
        run(&mut g, pick(vec![obj(bear)]));
        attack_with(&mut g, &[(bear, 1)], first);
        turn_of(&mut g, 4, 1);
        assert_eq!(g.w4p4.looks2.on, hook);
        let hands: Vec<usize> = g.players.iter().map(|p| p.hand.len()).collect();
        (life(&g), hands, attached(&g, bat) == Some(bear))
    };
    for n in [2, 4] {
        let with = play(n, true);
        assert_eq!(with, play(n, false));
        assert_eq!(with.0[1], 38);
    }
}
