//! Push 4 core, lane enters, second part. Scripts in src/scripts/w4_c_enters2.rs. Helpers from handoff/push4/test_helpers.rs.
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

/// Player `p`'s hand size.
fn cards(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn obj_target(x: ObjId) -> Vec<Target> {
    vec![Target::Object(x)]
}

/// Casts Reanimate from player 0's hand on `card` in a graveyard; other choices take the first answer.
fn reanimate(g: &mut Game, card: ObjId) {
    let r = hand(g, 0, "Reanimate");
    cast_with(g, r, pick(obj_target(card)));
    assert_eq!(g.obj(card).zone, Zone::Battlefield);
}

/// Seat `q` casts `name` on its own turn `turn` and everything resolves.
fn cast_on_turn(g: &mut Game, turn: u32, q: usize, name: &str) -> ObjId {
    turn_of(g, turn, q);
    let c = hand(g, q, name);
    cast_with(g, c, first);
    c
}

/// Seat 0's `attacker` attacks seat `q` unblocked, and combat damage is dealt.
fn hit(g: &mut Game, attacker: ObjId, q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    if g.n_players() > 2 {
        let at = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::AttackPlayer(x, p) if *x == attacker && *p == q));
        act(g, at.expect("an attack on that seat"));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

/// Answers targets with seat `q`, or `card` where a player isn't a legal target.
fn face(q: usize, card: Option<ObjId>) -> impl FnMut(&Game) -> Action {
    let mut want = vec![Target::Player(q)];
    want.extend(card.map(Target::Object));
    pick(want)
}

/// The player to test against: the opponent, or at four seats the one two seats away.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Seat `p` plays `name` from hand as its land for the turn, answering with `f`.
fn play_land(g: &mut Game, p: usize, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::PlayLand(c));
    run(g, f);
    c
}

/// Answers a modal trigger with `mode`, targets as `face(q, None)`, anything else with the first answer.
fn mode_at(mode: u8, q: usize) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if g.decision == Some(Decision::ChooseMode) {
            Action::Mode(mode)
        } else {
            face(q, None)(g)
        }
    }
}

#[test]
fn curse_of_the_restless_dead() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let c = hand(&mut g, 0, "Curse of the Restless Dead");
        cast_with(&mut g, c, pick(vec![Target::Player(q)]));
        assert_eq!(g.obj(c).enchanted_player, Some(q));
        let zombies = |g: &Game| tokens(g, 0, "Zombie");
        play_land(&mut g, 0, "Swamp", first);
        if n == 4 {
            turn_of(&mut g, 4, 1);
            play_land(&mut g, 1, "Swamp", first);
        }
        assert!(zombies(&g).is_empty(), "other players' lands");

        turn_of(&mut g, if n == 2 { 4 } else { 5 }, q);
        let bear = hand(&mut g, q, "Grizzly Bears");
        cast_with(&mut g, bear, first);
        assert!(zombies(&g).is_empty(), "not a land");
        play_land(&mut g, q, "Swamp", first);
        assert_eq!(zombies(&g).len(), 1);
        // Lands that weren't played, two at once.
        graveyard(&mut g, q, "Plains");
        graveyard(&mut g, q, "Island");
        let r = hand(&mut g, q, "Splendid Reclamation");
        cast_with(&mut g, r, first);
        let z = zombies(&g);
        assert_eq!(z.len(), 3, "one for each");
        for p in 1..n {
            assert!(tokens(&g, p, "Zombie").is_empty(), "you create it");
        }
        assert_eq!((g.power(z[0]), g.toughness(z[0])), (2, 2));
        assert_eq!(g.def_of(z[0]).colors, [false, false, true, false, false]);

        // Decayed (CR 702.147a): it can't block ...
        let attacker = put(&mut g, q, "Fire Elemental");
        let wall = put(&mut g, 0, "Caelorna, Coral Tyrant"); // 0/8
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let attack = if n == 2 {
            Action::Attack(attacker)
        } else {
            Action::AttackPlayer(attacker, 0)
        };
        act(&mut g, attack);
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        let block = |blocker| Action::Block { blocker, attacker };
        assert!(g.legal_actions().contains(&block(wall)));
        for &x in &z {
            assert!(!g.legal_actions().contains(&block(x)));
        }
        // ... and is sacrificed at end of combat when it attacks; the others stay.
        turn_of(&mut g, if n == 2 { 5 } else { 7 }, 0);
        let before = life(&g);
        hit(&mut g, z[0], q);
        assert_eq!(life(&g)[q], before[q] - 2);
        assert_eq!(zombies(&g), [z[1], z[2]]);
    }
}

#[test]
fn canoptek_spyder() {
    let mut g = game2();
    let drawn = |g: &mut Game, name: &str| {
        let c = hand(g, 0, name);
        let before = cards(g, 0) as isize - 1;
        cast_with(g, c, first);
        cards(g, 0) as isize - before
    };
    assert_eq!(drawn(&mut g, "Canoptek Spyder"), 0, "another");
    assert_eq!(drawn(&mut g, "Memnite"), 1, "an artifact creature");
    assert_eq!(drawn(&mut g, "Smuggler's Copter"), 1, "a Vehicle");
    assert_eq!(drawn(&mut g, "Mind Stone"), 0, "an artifact");
    assert_eq!(drawn(&mut g, "Grizzly Bears"), 0, "a creature");
    // A Construct token entering for Wurmcoil Engine draws nothing.
    put(&mut g, 0, "Simulacrum Synthesizer");
    assert_eq!(drawn(&mut g, "Wurmcoil Engine"), 1);
    assert_eq!(tokens(&g, 0, "Construct").len(), 1);
    // An opponent's.
    turn_of(&mut g, 4, 1); // (player 0 discards to seven first)
    let before = cards(&g, 0);
    cast_on_turn(&mut g, 4, 1, "Memnite");
    assert_eq!(cards(&g, 0), before);
}

#[test]
fn canoptek_tomb_sentinel() {
    let mut g = multi(4);
    let vampire = put(&mut g, 2, "Highborn Vampire");
    let stone = put(&mut g, 2, "Mind Stone");
    let land = named(&g, 2, "Plains")[0];
    let c = hand(&mut g, 0, "Canoptek Tomb Sentinel");
    cast_with(&mut g, c, face(2, Some(vampire)));
    assert_eq!(g.obj(vampire).zone, Zone::Battlefield, "cast from hand");
    // Another creature from a graveyard.
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let r = hand(&mut g, 0, "Reanimate");
    cast_with(
        &mut g,
        r,
        pick(vec![Target::Object(vampire), Target::Object(bear)]),
    );
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    assert_eq!(g.obj(vampire).zone, Zone::Battlefield, "this creature only");
    // Itself, by Reanimate.
    let other = graveyard(&mut g, 0, "Canoptek Tomb Sentinel");
    let r = hand(&mut g, 0, "Reanimate");
    cast_with(&mut g, r, |g| {
        if g.obj(other).zone == Zone::Battlefield {
            assert!(!object_targets(g).contains(&land));
        }
        pick(vec![Target::Object(vampire), Target::Object(other)])(g)
    });
    assert_eq!(g.obj(vampire).zone, Zone::Exile);
    // By unearth, on a later turn.
    turn_of(&mut g, 7, 0);
    let third = graveyard(&mut g, 0, "Canoptek Tomb Sentinel");
    act(&mut g, Action::Activate(third, 0));
    run(&mut g, pick(obj_target(stone)));
    assert_eq!(
        (g.obj(third).zone, g.obj(stone).zone),
        (Zone::Battlefield, Zone::Exile)
    );
    turn_of(&mut g, 8, 1);
    assert_eq!(g.obj(third).zone, Zone::Exile, "unearth");
}

#[test]
fn canoptek_tomb_sentinel_may_choose_no_target() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = graveyard(&mut g, 0, "Canoptek Tomb Sentinel");
    let r = hand(&mut g, 0, "Reanimate");
    act(&mut g, Action::Cast(r));
    let mut asked = 0;
    run(&mut g, |g| {
        if g.obj(c).zone == Zone::Graveyard {
            return Action::Target(Target::Object(c));
        }
        asked += 1;
        let l = g.legal_actions();
        assert!(l.contains(&Action::Target(Target::Object(bear))));
        *l.iter()
            .find(|a| !matches!(a, Action::Target(_)))
            .expect("up to one")
    });
    assert_eq!(asked, 1);
    assert_eq!(
        (g.obj(c).zone, g.obj(bear).zone),
        (Zone::Battlefield, Zone::Battlefield)
    );
}

#[test]
fn simulacrum_synthesizer() {
    let mut g = game2();
    let mut scried = 0;
    let c = hand(&mut g, 0, "Simulacrum Synthesizer");
    cast_with(&mut g, c, |g| {
        scried += usize::from(matches!(g.decision, Some(Decision::Scry { .. })));
        first(g)
    });
    assert!(scried > 0);
    let made = |g: &Game| tokens(g, 0, "Construct").len();
    assert_eq!(made(&g), 0, "another");
    for (name, n) in [
        ("Mind Stone", 0),
        ("Fire Elemental", 0),
        ("Wurmcoil Engine", 1),
        ("Gilded Lotus", 2),
    ] {
        let x = hand(&mut g, 0, name);
        cast_with(&mut g, x, first);
        assert_eq!(made(&g), n, "{name}");
    }
    // Synthesizer, Stone, Engine, Lotus and the two Constructs.
    let t = tokens(&g, 0, "Construct")[0];
    assert_eq!((g.power(t), g.toughness(t)), (6, 6));
    cast_on_turn(&mut g, 4, 1, "Wurmcoil Engine");
    assert_eq!(made(&g), 2, "an opponent's");
}

#[test]
fn dread_presence() {
    let mut g = multi(4);
    put(&mut g, 0, "Dread Presence");
    let (before, h) = (life(&g), cards(&g, 0));
    play_land(&mut g, 0, "Swamp", mode_at(0, 2));
    assert_eq!((life(&g)[0], cards(&g, 0)), (before[0] - 1, h + 1));
    // Two lands at once, one of them a Swamp: the other mode, at seat 2.
    let before = life(&g);
    graveyard(&mut g, 0, "Swamp");
    graveyard(&mut g, 0, "Plains");
    let r = hand(&mut g, 0, "Splendid Reclamation");
    cast_with(&mut g, r, mode_at(1, 2));
    assert_eq!(life(&g), [before[0] + 2, before[1], before[2] - 2, before[3]]);
    // Another player's Swamp.
    let before = life(&g);
    turn_of(&mut g, 5, 2);
    play_land(&mut g, 2, "Swamp", mode_at(1, 2));
    assert_eq!(life(&g), before);
}

#[test]
fn dread_presence_and_lands_that_become_swamps() {
    // What the land is as it enters: its choices are made first (CR 614.12), and Urborg applies.
    let hits = |setup: &dyn Fn(&mut Game), name: &str, answer: Option<(&str, u8)>| {
        let mut g = game2();
        put(&mut g, 0, "Dread Presence");
        setup(&mut g);
        let before = life(&g)[1];
        play_land(&mut g, 0, name, |g| {
            let l = g.legal_actions();
            match (&g.decision, answer) {
                (Some(Decision::ChooseBasicLandType { .. }), Some((_, n))) => Action::Mode(n),
                (Some(Decision::EnterAsCopy { .. }), Some((copied, _))) => {
                    let of = g.permanents(1).find(|&x| g.def_of(x).name == copied);
                    let a = Action::Pick(of.expect("a land to copy"));
                    assert!(l.contains(&a));
                    a
                }
                _ => mode_at(1, 1)(g),
            }
        });
        (before - life(&g)[1]) / 2
    };
    let nothing = |_: &mut Game| {};
    let urborg = |g: &mut Game| {
        put(g, 1, "Urborg, Tomb of Yawgmoth");
    };
    assert_eq!(hits(&nothing, "Plains", None), 0);
    assert_eq!(hits(&urborg, "Plains", None), 1);
    assert_eq!(hits(&nothing, "Watery Grave", None), 1);
    assert_eq!(hits(&nothing, "Vesuva", Some(("Swamp", 0))), 1);
    assert_eq!(hits(&nothing, "Vesuva", Some(("Plains", 0))), 0);
    assert_eq!(hits(&nothing, "Thran Portal", Some(("", 2))), 1, "Swamp");
    assert_eq!(hits(&nothing, "Thran Portal", Some(("", 0))), 0, "Plains");
}

#[test]
fn jean_luc_picard_luminary() {
    let mut g = multi(4);
    let picard = put(&mut g, 0, "Jean-Luc Picard, Luminary");
    let bear = put(&mut g, 2, "Grizzly Bears");
    let ship = put(&mut g, 2, "Starship Enterprise");
    let cast = |g: &mut Game, name: &str| {
        let c = hand(g, 0, name);
        let before = cards(g, 0) as isize - 1;
        cast_with(g, c, |g| {
            assert!(!object_targets(g).contains(&picard), "other");
            pick(vec![Target::Object(bear), Target::Object(ship)])(g)
        });
        let n = cards(g, 0) as isize - before;
        (n, g.obj(bear).counters, g.obj(ship).kind_counters)
    };
    assert_eq!(cast(&mut g, "Mind Stone"), (0, 0, 0), "mana value 2");
    assert_eq!(cast(&mut g, "Fire Elemental"), (0, 0, 0), "not historic");
    // Turn 3's second card (one was drawn in the draw step): "Seek out" too.
    assert_eq!(cast(&mut g, "Wurmcoil Engine"), (1, 1, 2), "an artifact");
    put(&mut g, 0, "Island"); // the others were tapped for generic mana
    assert_eq!(
        cast(&mut g, "Yargle, Goliath of Otaria"),
        (1, 1, 2),
        "legendary; the third card"
    );
    turn_of(&mut g, 7, 0);
    assert_eq!(cast(&mut g, "Roar of Endless Song"), (1, 2, 4), "a Saga");
}

/// Simulacrum Synthesizer's Constructs after player 0 reanimates `name`, which copies `of` as it enters
/// (`None`: it stays itself).
fn constructs_for_a_reanimated_clone(setup: &[(usize, &str)], name: &str, of: Option<&str>) -> usize {
    let mut g = game2();
    put(&mut g, 0, "Simulacrum Synthesizer");
    let there: Vec<ObjId> = setup.iter().map(|&(p, n)| put(&mut g, p, n)).collect();
    let copied = of.map(|n| there[setup.iter().position(|s| s.1 == n).expect("set up")]);
    let c = graveyard(&mut g, 0, name);
    let r = hand(&mut g, 0, "Reanimate");
    let mut asked = 0;
    cast_with(&mut g, r, |g| {
        if g.decision == Some(Decision::EnterAsCopy { card: c }) {
            asked += 1;
            assert_eq!(tokens(g, 0, "Construct").len(), 0, "not before the choice");
            return copied.map_or(Action::No, Action::Pick);
        }
        pick(obj_target(c))(g)
    });
    assert_eq!(asked, 1, "{name}");
    if of.is_some() {
        assert_eq!(g.obj(c).zone, Zone::Battlefield); // (as itself it's a 0/0, and died)
    }
    assert_eq!(g.def_of(c).name, of.unwrap_or(name));
    tokens(&g, 0, "Construct").len()
}

#[test]
fn a_reanimated_clone_is_read_as_what_it_copies() {
    // It enters as the copy (CR 614.12, 707.5), so it never was a mana value 5 artifact here ...
    let there = [(1, "Grizzly Bears"), (1, "Wurmcoil Engine")];
    let infiltrator = |of| constructs_for_a_reanimated_clone(&there, "Synth Infiltrator", of);
    assert_eq!(
        infiltrator(Some("Grizzly Bears")),
        0,
        "an artifact with mana value 2"
    );
    assert_eq!(infiltrator(Some("Wurmcoil Engine")), 1);
    assert_eq!(infiltrator(None), 1, "itself: an artifact with mana value 5");
    // ... and this one, no artifact of its own, was always the Engine.
    let impostor = |of| constructs_for_a_reanimated_clone(&there, "Malleable Impostor", of);
    assert_eq!(impostor(Some("Grizzly Bears")), 0);
    assert_eq!(impostor(Some("Wurmcoil Engine")), 1);
    assert_eq!(impostor(None), 0);
}

#[test]
fn a_reanimated_clone_has_the_copied_cards_trigger() {
    // The copy itself entered from a graveyard: the copied "when this creature enters from a graveyard"
    // triggers (CR 707.5), once.
    let mut g = game2();
    let sentinel = put(&mut g, 1, "Canoptek Tomb Sentinel");
    let stone = put(&mut g, 1, "Mind Stone");
    let c = graveyard(&mut g, 0, "Synth Infiltrator");
    let r = hand(&mut g, 0, "Reanimate");
    let mut exiling = 0;
    cast_with(&mut g, r, |g| {
        if g.decision == Some(Decision::EnterAsCopy { card: c }) {
            return Action::Pick(sentinel);
        }
        if g.obj(c).zone == Zone::Battlefield {
            exiling += 1;
            return Action::Target(Target::Object(stone));
        }
        Action::Target(Target::Object(c))
    });
    assert_eq!(exiling, 1);
    assert_eq!(
        (g.obj(c).zone, g.obj(stone).zone),
        (Zone::Battlefield, Zone::Exile)
    );
}

#[test]
fn triarch_praetorian() {
    let mut g = game2();
    // (cards drawn, life lost) while `f` runs.
    let change = |g: &mut Game, f: &mut dyn FnMut(&mut Game)| {
        let before = (cards(g, 0) as i32, life(g));
        f(g);
        (cards(g, 0) as i32 - before.0, before.1[0] - life(g)[0])
    };
    let c = hand(&mut g, 0, "Triarch Praetorian");
    assert_eq!(
        change(&mut g, &mut |g| cast_with(g, c, first)),
        (-1, 0),
        "from hand"
    );
    assert!(g.keywords(c).has(Keywords::FLYING));
    // Another creature from a graveyard: Reanimate's own life loss only.
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    assert_eq!(
        change(&mut g, &mut |g| reanimate(g, bear)),
        (0, 2),
        "this creature only"
    );
    // Another Praetorian: that one's trigger, not the first one's too.
    let second = graveyard(&mut g, 0, "Triarch Praetorian");
    assert_eq!(change(&mut g, &mut |g| reanimate(g, second)), (2, 4));
    // An opponent's Praetorian from their graveyard: "you" is its new controller.
    let theirs = graveyard(&mut g, 1, "Triarch Praetorian");
    let (n, l) = (cards(&g, 1), life(&g)[1]);
    assert_eq!(change(&mut g, &mut |g| reanimate(g, theirs)), (2, 4));
    assert_eq!((cards(&g, 1), life(&g)[1]), (n, l));
    // Unearth.
    turn_of(&mut g, 5, 0);
    let third = graveyard(&mut g, 0, "Triarch Praetorian");
    let unearth = &mut |g: &mut Game| {
        act(g, Action::Activate(third, 0));
        run(g, first);
    };
    assert_eq!(change(&mut g, unearth), (2, 2));
    assert_eq!(g.obj(third).zone, Zone::Battlefield);
    assert!(g.keywords(third).has(Keywords::HASTE));
    turn_of(&mut g, 6, 1);
    assert_eq!(g.obj(third).zone, Zone::Exile);
}

#[test]
fn brainstealer_dragon_exiles_and_plays() {
    for n in [2, 4] {
        // Swamps only: the opponents' cards need another color.
        let mut g = game_with(n, 0);
        for _ in 0..8 {
            put(&mut g, 0, "Swamp");
        }
        let q = far(n);
        let dragon = put(&mut g, 0, "Brainstealer Dragon");
        assert!(g.keywords(dragon).has(Keywords::FLYING));
        let tops: Vec<ObjId> = (0..n)
            .map(|p| {
                let name = if p == q { "Grizzly Bears" } else { "Forest" };
                g.add_card(p, cid(name), Zone::Library)
            })
            .collect();
        advance(&mut g, |g| {
            g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
        });
        assert_eq!(g.obj(tops[0]).zone, Zone::Library, "each opponent's");
        for &c in &tops[1..] {
            assert_eq!(g.obj(c).zone, Zone::Exile);
        }
        // Its owner can't play it.
        turn_of(&mut g, if n == 2 { 4 } else { 5 }, q);
        assert!(!g.legal_actions().contains(&Action::Cast(tops[q])));
        // Later, the Dragon gone: still there to play, with mana of any color.
        g.move_card(dragon, Zone::Exile);
        turn_of(&mut g, if n == 2 { 5 } else { 7 }, 0);
        let before = life(&g);
        act(&mut g, Action::Cast(tops[q]));
        run(&mut g, first);
        assert_eq!(g.obj(tops[q]).zone, Zone::Battlefield);
        assert_eq!(g.obj(tops[q]).controller, 0);
        assert_eq!(life(&g), before, "no Dragon now");
    }
}

#[test]
fn brainstealer_dragon_makes_the_owner_lose_life() {
    let mut g = multi(4);
    put(&mut g, 0, "Brainstealer Dragon");
    let bears = g.add_card(2, cid("Grizzly Bears"), Zone::Library);
    let land = g.add_card(3, cid("Forest"), Zone::Library);
    turn_of(&mut g, 7, 0);
    let before = life(&g);
    act(&mut g, Action::Cast(bears));
    run(&mut g, first);
    act(&mut g, Action::PlayLand(land));
    run(&mut g, first);
    assert_eq!((g.obj(land).zone, g.obj(land).controller), (Zone::Battlefield, 0));
    assert_eq!(
        life(&g),
        [before[0], before[1], before[2] - 2, before[3]],
        "not for a land"
    );
    // Your own, and an opponent's under their own control.
    let own = hand(&mut g, 0, "Fire Elemental");
    cast_with(&mut g, own, first);
    assert_eq!(life(&g)[1..], [before[1], before[2] - 2, before[3]]);
    // From seat 2's graveyard; player 0 pays Reanimate's life.
    let engine = graveyard(&mut g, 2, "Wurmcoil Engine");
    reanimate(&mut g, engine);
    assert_eq!(
        life(&g),
        [before[0] - 6, before[1], before[2] - 8, before[3]],
        "only its owner"
    );
    cast_on_turn(&mut g, 9, 2, "Fire Elemental");
    assert_eq!(life(&g)[2], before[2] - 8);

    // The Dragon itself, if an opponent owns it.
    let mut g = multi(4);
    let c = graveyard(&mut g, 2, "Brainstealer Dragon");
    let before = life(&g);
    reanimate(&mut g, c);
    assert_eq!(life(&g), [before[0] - 7, before[1], before[2] - 7, before[3]]);
}

#[test]
fn brainstealer_dragon_and_a_permanent_that_left() {
    // Its mana value as it last was on the battlefield (CR 608.2h): for a clone, the copied card's.
    for (name, of, n) in [
        ("Fire Elemental", None, 5),
        ("Synth Infiltrator", Some("Wurmcoil Engine"), 6),
    ] {
        let mut g = game2();
        put(&mut g, 0, "Brainstealer Dragon");
        let copied = of.map(|x| put(&mut g, 1, x));
        let c = graveyard(&mut g, 1, name);
        let r = hand(&mut g, 0, "Reanimate");
        let swords = hand(&mut g, 0, "Swords to Plowshares");
        act(&mut g, Action::Cast(r));
        let mut guard = 0;
        while g.obj(c).zone != Zone::Battlefield || g.pending != Pending::Priority(0) {
            guard += 1;
            assert!(guard < 50, "stuck at {:?} {:?}", g.pending, g.decision);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ if g.decision == Some(Decision::EnterAsCopy { card: c }) => Action::Pick(copied.unwrap()),
                _ => Action::Target(Target::Object(c)),
            };
            act(&mut g, a);
        }
        assert_eq!(g.items.len(), 1, "the Dragon's trigger");
        let before = life(&g)[1];
        act(&mut g, Action::Cast(swords));
        run(&mut g, pick(obj_target(c)));
        assert_eq!(g.obj(c).zone, Zone::Exile);
        assert_eq!(life(&g)[1], before - n, "{name}");
    }
}

#[test]
fn every_lane_w4_c_enters2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_ENTERS2_SCRIPTED {
        supported(name);
    }
    for name in [
        "Smuggler's Copter",
        "Thran Portal",
        "Vesuva",
        "Roar of Endless Song",
    ] {
        supported(name);
    }
}
