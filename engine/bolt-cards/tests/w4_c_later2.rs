//! Push 4 core, lane later2. Scripts in src/scripts/w4_c_later2.rs. Helpers copied from tests/w4_c_delay.rs.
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

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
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

/// `p` casts Lightning Bolt at `t`: the active player, with an empty stack.
fn bolt(g: &mut Game, p: usize, t: Target) {
    let card = hand(g, p, "Lightning Bolt");
    cast_with(g, card, pick(vec![t]));
}

/// The life seat `p` loses to `f`.
fn lost(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> i32 {
    let before = g.players[p].life;
    f(g);
    before - g.players[p].life
}

fn equip_to(g: &mut Game, gear: ObjId, on: ObjId) {
    act(g, Action::Activate(gear, 0));
    run(g, pick(vec![obj(on)]));
    let zcc = g.obj(on).zcc;
    assert_eq!(g.obj(gear).attached_to, Some((on, zcc)));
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

/// Puts the Aura or Equipment `name` of player `p` on `host`.
fn put_on(g: &mut Game, p: usize, name: &str, host: ObjId) -> ObjId {
    let x = put(g, p, name);
    let zcc = g.obj(host).zcc;
    g.objects[x.0 as usize].attached_to = Some((host, zcc));
    x
}

/// Passes until the stack's top entry has resolved, with triggers waiting for a target answered by `f`.
fn resolve_one(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let top = g.items.last().expect("something to resolve").clone();
    while g.items.contains(&top) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = f(g);
        act(g, a);
    }
}

/// Gives player `q` priority now, in the active player's turn.
fn pass_to(g: &mut Game, q: usize) {
    advance(g, |g| g.pending == Pending::Priority(q));
}

/// A creature `owner` owns and `controller` controls.
fn stolen(g: &mut Game, owner: usize, controller: usize, name: &str) -> ObjId {
    let id = put(g, owner, name);
    g.objects[id.0 as usize].controller = controller;
    id
}

fn activate(g: &mut Game, x: ObjId, at: ObjId) {
    act(g, Action::Activate(x, 0));
    run(g, pick(vec![obj(at)]));
}

/// The first target of `want` on offer, else "no more", else the first legal action.
fn choose(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    }
}

/// The opponent of seat 0 the tests aim at: not its neighbour in a game of four.
fn aim(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// The question asked now, as its label prints.
fn asked(g: &Game) -> String {
    match &g.decision {
        Some(Decision::LpPbAsk { why, .. }) => format!("{why:?}"),
        d => format!("not asked: {d:?}"),
    }
}

/// Passes to `step` of turn `turn`, everything there resolved (a "may" answered yes).
fn to_step(g: &mut Game, turn: u32, step: Step) {
    let mut guard = 0;
    while (g.turn, g.step) != (turn, step)
        || !g.items.is_empty()
        || !g.triggered.is_empty()
        || !matches!(g.pending, Pending::Priority(_))
    {
        guard += 1;
        assert!(guard < 3000 && g.turn <= turn, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(g),
        };
        act(g, a);
    }
}

/// `to_step` where nobody has anything to choose: a question fails the test instead of being answered.
fn to_step_unasked(g: &mut Game, turn: u32, step: Step) {
    let mut guard = 0;
    while (g.turn, g.step) != (turn, step)
        || !g.items.is_empty()
        || !g.triggered.is_empty()
        || !matches!(g.pending, Pending::Priority(_))
    {
        guard += 1;
        assert!(guard < 3000 && g.turn <= turn, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => panic!(
                "a question: {:?} {:?}: {:?}",
                g.pending,
                g.decision,
                g.legal_actions()
            ),
        };
        act(g, a);
    }
}

fn murder(g: &mut Game, x: ObjId) {
    let card = hand(g, 0, "Murder");
    cast_with(g, card, pick(vec![obj(x)]));
    assert_ne!(g.obj(x).zone, Zone::Battlefield);
}

/// A permanent put there with this much loyalty.
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

fn damage_on(g: &Game, x: ObjId) -> i32 {
    g.obj(x).damage
}

#[test]
fn every_lane_w4_c_later2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_LATER2_SCRIPTED {
        supported(name);
    }
}

#[test]
fn games_without_the_lane_play_the_same_with_its_hooks_on() {
    for n in [2, 4] {
        let play = |on: bool| {
            let mut g = multi(n);
            g.w4c_delay.on = on;
            let q = aim(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let angel = put(&mut g, 0, "Serra Angel");
            let wall = put(&mut g, q, "Wall of Omens");
            put_on(&mut g, 0, "Bonesplitter", bears);
            let small = put(&mut g, 0, "Memnite");
            put_on(&mut g, q, "Pacifism", small);
            let fodder = hand(&mut g, 0, "Dragon Fodder");
            cast_with(&mut g, fodder, first);
            fight(&mut g, q, &[bears, angel], &[(wall, bears)], first);
            murder(&mut g, wall);
            pass_to(&mut g, q);
            bolt(&mut g, q, obj(angel));
            to_step(&mut g, 3 + n as u32, Step::End);
            let events = g.take_events();
            format!("{:?} {:?} {events:?}", life(&g), g.legal_actions())
        };
        assert_eq!(play(false), play(true), "{n} seats");
    }
}

// ---- Until your next turn, this turn ----

#[test]
fn kang_dynasty_draws_as_the_goaded_creatures_connect() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = aim(n);
        let theirs = put(&mut g, q, "Grizzly Bears");
        let spare = put(&mut g, q, "Memnite");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let kang = hand(&mut g, 0, "Kang Dynasty");
        act(&mut g, Action::Cast(kang));
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::PassPriority);
        }
        let offered = object_targets(&g);
        assert!(offered.contains(&theirs) && offered.contains(&spare) && !offered.contains(&mine));
        run(&mut g, choose(vec![obj(theirs)]));
        assert!(g.obj(theirs).tapped && !g.obj(spare).tapped);
        assert!(g.is_goaded(theirs) && !g.is_goaded(spare));
        // Its controller's turn: it attacks somebody else if it can.
        let hit = if n == 2 { 0 } else { 3 };
        turn_of(&mut g, 3 + q as u32, q);
        let cards = g.players[0].hand.len();
        declare(&mut g, hit, &[theirs, spare]);
        to_step(&mut g, 3 + q as u32, Step::Main2);
        assert_eq!(g.players[hit].life, 37);
        assert_eq!(g.players[0].hand.len(), cards + 1, "once, for the goaded one");
        // "Until your next turn": through every other turn, and no longer.
        if n == 4 {
            turn_of(&mut g, 6, 3);
            assert_eq!(g.w4c_delay_waiting(), 1);
        }
        to_step(&mut g, 3 + n as u32, Step::Upkeep);
        assert_eq!(g.w4c_delay_waiting(), 0);
        assert!(!g.is_goaded(theirs));
    }
}

#[test]
fn kang_dynasty_ends_with_an_unblockable_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let kang = hand(&mut g, 0, "Kang Dynasty");
        cast_with(&mut g, kang, no_or_first);
        assert_eq!(g.w4c_delay_waiting(), 0, "nobody has a creature to choose");
        let third = 3 + 2 * n as u32;
        turn_of(&mut g, third, 0);
        let cards = g.players[0].hand.len() as i32;
        assert!(cards > 0);
        assert_eq!((g.power(mine), g.toughness(mine)), (2 + cards, 2 + cards));
        assert!(g.keywords(mine).has(Keywords::UNBLOCKABLE));
        assert_eq!(g.obj(kang).zone, Zone::Graveyard);
        to_step(&mut g, third + 1, Step::Upkeep);
        assert_eq!(g.power(mine), 2);
        assert!(!g.keywords(mine).has(Keywords::UNBLOCKABLE));
    }
}

#[test]
fn good_king_mog_copies_a_token_you_choose() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = aim(n);
        let mog = hand(&mut g, 0, "Summon: Good King Mog XII");
        cast_with(&mut g, mog, first);
        assert_eq!(tokens(&g, 0, "Moogle").len(), 2);
        let second = 3 + n as u32;
        turn_of(&mut g, second, 0);
        let fodder = hand(&mut g, 0, "Dragon Fodder");
        act(&mut g, Action::Cast(fodder));
        while !matches!(g.pending, Pending::Decide(_)) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(asked(&g), "W4cL2Pick(CopyWhichToken)");
        let moogles: Vec<Action> = tokens(&g, 0, "Moogle").into_iter().map(Action::Pick).collect();
        assert_eq!(g.legal_actions(), moogles, "not the Saga: it's no token");
        run(&mut g, first);
        assert_eq!(
            (tokens(&g, 0, "Moogle").len(), tokens(&g, 0, "Goblin").len()),
            (3, 2)
        );
        let copy = *tokens(&g, 0, "Moogle").last().unwrap();
        assert_eq!((g.power(copy), g.toughness(copy)), (1, 2));
        assert!(g.keywords(copy).has(Keywords::LIFELINK));
        // A creature spell doesn't, nor an opponent's.
        let memnite = hand(&mut g, 0, "Memnite");
        cast_with(&mut g, memnite, first);
        pass_to(&mut g, q);
        bolt(&mut g, q, Target::Player(0));
        assert_eq!(g.permanents(0).filter(|&x| g.is_token(x)).count(), 5);
        // Yours does, any number of times.
        pass_to(&mut g, 0);
        let goblin = tokens(&g, 0, "Goblin")[0];
        let zap = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, zap, |g| {
            let l = g.legal_actions();
            let want = [Action::Target(Target::Player(q)), Action::Pick(goblin)];
            want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
        });
        assert_eq!(tokens(&g, 0, "Goblin").len(), 3);
        // Only this turn.
        to_step(&mut g, second + 1, Step::Upkeep);
        pass_to(&mut g, 0);
        bolt(&mut g, 0, Target::Player(q));
        assert_eq!(g.permanents(0).filter(|&x| g.is_token(x)).count(), 6);
        // IV: the other Moogles.
        turn_of(&mut g, 3 + 3 * n as u32, 0);
        assert!(tokens(&g, 0, "Moogle").iter().all(|&m| g.obj(m).counters == 2));
        assert!(tokens(&g, 0, "Goblin").iter().all(|&m| g.obj(m).counters == 0));
        assert_eq!(g.obj(mog).zone, Zone::Graveyard);
    }
}

#[test]
fn nuka_nuke_launcher_irradiates_the_defending_players_spells() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = aim(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        put_on(&mut g, 0, "Nuka-Nuke Launcher", bears);
        assert_eq!(g.power(bears), 5);
        assert!(g.keywords(bears).has(Keywords::INTIMIDATE));
        fight(&mut g, q, &[bears], &[], first);
        let rad = |g: &Game| (0..n).map(|p| g.t8.rad[p].0).collect::<Vec<_>>();
        assert_eq!(rad(&g), vec![0; n]);
        let mut want = vec![0; n];
        for p in 1..n {
            pass_to(&mut g, p);
            bolt(&mut g, p, Target::Player(0));
            if p == q {
                want[p] = 2;
            }
            assert_eq!(rad(&g), want, "seat {p}");
        }
        // Through the end of that player's next turn.
        turn_of(&mut g, 3 + q as u32, q);
        let before = g.t8.rad[q].0;
        bolt(&mut g, q, Target::Player(0));
        assert_eq!(g.t8.rad[q].0, before + 2);
        to_step(&mut g, 4 + q as u32, Step::Upkeep);
        pass_to(&mut g, q);
        let before = g.t8.rad[q].0;
        bolt(&mut g, q, Target::Player(0));
        assert_eq!(g.t8.rad[q].0, before);
        assert_eq!(g.w4c_delay_waiting(), 0);
    }
}

#[test]
fn nuka_nuke_launcher_remembers_who_was_attacked() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    put_on(&mut g, 0, "Nuka-Nuke Launcher", bears);
    declare(&mut g, 2, &[bears]);
    assert_eq!(g.items.len(), 1, "its trigger");
    let zap = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(zap));
    run(&mut g, pick(vec![obj(bears)]));
    assert!(!alive(&g, bears));
    pass_to(&mut g, 2);
    bolt(&mut g, 2, Target::Player(0));
    assert_eq!((0..4).map(|p| g.t8.rad[p].0).collect::<Vec<_>>(), [0, 0, 2, 0]);
}

#[test]
fn electric_seaweed_stings_as_other_creatures_die() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        let q = aim(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, q, "Serra Angel");
        let wall = put(&mut g, q, "Wall of Omens");
        let small = put(&mut g, q, "Memnite");
        let weed = hand(&mut g, 0, "Electric Seaweed");
        cast_with(&mut g, weed, first);
        // Haste: 1 damage to any target.
        act(&mut g, Action::Activate(weed, 0));
        assert_eq!(lost(&mut g, q, |g| run(g, pick(vec![Target::Player(q)]))), 1);
        bolt(&mut g, 0, obj(bears));
        assert!(!alive(&g, small), "1 damage to it");
        assert_eq!(
            (damage_on(&g, angel), damage_on(&g, wall)),
            (2, 0),
            "for the Bears, then for the Memnite"
        );
        // Itself isn't another creature.
        murder(&mut g, weed);
        assert_eq!(damage_on(&g, angel), 2);
        // Its trigger goes on without it, this turn only.
        let more = [0; 2].map(|_| put(&mut g, 0, "Grizzly Bears"));
        murder(&mut g, more[0]);
        assert_eq!((damage_on(&g, angel), damage_on(&g, more[1])), (3, 1));
        to_step(&mut g, 4, Step::Upkeep);
        pass_to(&mut g, 0);
        murder(&mut g, more[1]);
        assert_eq!(damage_on(&g, angel), 0);
    }
}

#[test]
fn infested_thrinax_leaves_saprolings_for_the_power_that_died() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        let q = aim(n);
        let armed = put(&mut g, 0, "Grizzly Bears");
        put_on(&mut g, 0, "Bonesplitter", armed);
        let borrowed = stolen(&mut g, q, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Serra Angel");
        let thrinax = hand(&mut g, 0, "Infested Thrinax");
        cast_with(&mut g, thrinax, first);
        let count = |g: &Game| tokens(g, 0, "Saproling").len();
        murder(&mut g, theirs);
        assert_eq!(count(&g), 0, "an opponent's");
        murder(&mut g, armed);
        assert_eq!(count(&g), 4, "2 and the Bonesplitter's 2");
        bolt(&mut g, 0, obj(borrowed));
        assert_eq!(count(&g), 6, "you controlled it");
        let token = tokens(&g, 0, "Saproling")[0];
        bolt(&mut g, 0, obj(token));
        assert_eq!(count(&g), 5, "a token");
        murder(&mut g, thrinax);
        assert_eq!(count(&g), 9, "itself too");
        assert_eq!(tokens(&g, q, "Saproling").len(), 0);
        let last = put(&mut g, 0, "Grizzly Bears");
        to_step(&mut g, 4, Step::Upkeep);
        pass_to(&mut g, 0);
        bolt(&mut g, 0, obj(last));
        assert_eq!(count(&g), 9, "this turn only");
    }
}

#[test]
fn viviens_stampede_gives_melee_and_draws_for_each_player_hit() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = aim(n);
        let one = put(&mut g, 0, "Grizzly Bears");
        let two = put(&mut g, 0, "Grizzly Bears");
        let vivien = hand(&mut g, 0, "Vivien's Stampede");
        cast_with(&mut g, vivien, first);
        let late = put(&mut g, 0, "Memnite");
        let k = g.keywords(one);
        assert!(k.has(Keywords::VIGILANCE) && k.has(Keywords::TRAMPLE));
        assert!(!g.keywords(late).has(Keywords::TRAMPLE));
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let foes = if n == 2 { [1, 1, 1] } else { [q, 3, 3] };
        for (&a, p) in [one, two, late].iter().zip(foes) {
            let at = if n == 2 {
                Action::Attack(a)
            } else {
                Action::AttackPlayer(a, p)
            };
            act(&mut g, at);
        }
        act(&mut g, Action::FinishAttacks);
        run(&mut g, first);
        let up = if n == 2 { 1 } else { 2 }; // for each opponent attacked
        assert_eq!([one, two, late].map(|c| g.power(c)), [2 + up, 2 + up, 1]);
        let cards = g.players[0].hand.len();
        to_step(&mut g, 3, Step::Main2);
        assert_eq!(g.players[0].hand.len(), cards + up as usize);
        assert_eq!(
            g.w4c_delay_waiting(),
            2,
            "only the two creatures' melee: that was the next main phase"
        );
        assert_eq!(g.players[0].life, 40);
    }
}

#[test]
fn ghireds_belligerence_populates_as_each_damaged_creature_dies() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        let q = aim(n);
        let bears = put(&mut g, q, "Grizzly Bears");
        let angel = put(&mut g, q, "Serra Angel");
        let bystander = put(&mut g, q, "Memnite");
        let fodder = hand(&mut g, 0, "Dragon Fodder");
        cast_with(&mut g, fodder, first);
        let goblins = |g: &Game| tokens(g, 0, "Goblin").len();
        let c = hand(&mut g, 0, "Ghired's Belligerence");
        act(&mut g, Action::CastX(c, 5));
        act(&mut g, Action::Target(obj(bears)));
        act(&mut g, Action::Target(obj(angel)));
        act(&mut g, Action::No);
        act(&mut g, Action::Amount(2));
        run(&mut g, first);
        assert!(!alive(&g, bears));
        assert_eq!((goblins(&g), damage_on(&g, angel)), (3, 3));
        bolt(&mut g, 0, obj(bystander));
        assert_eq!(goblins(&g), 3, "it wasn't dealt damage this way");
        bolt(&mut g, 0, obj(angel));
        assert_eq!(goblins(&g), 4);
    }
}

#[test]
fn ghireds_belligerence_lasts_this_turn() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let fodder = hand(&mut g, 0, "Dragon Fodder");
    cast_with(&mut g, fodder, first);
    let c = hand(&mut g, 0, "Ghired's Belligerence");
    act(&mut g, Action::CastX(c, 1));
    run(&mut g, choose(vec![obj(angel)]));
    assert_eq!(g.w4c_delay_waiting(), 1);
    to_step(&mut g, 4, Step::Upkeep);
    pass_to(&mut g, 0);
    murder(&mut g, angel);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 2);
}

#[test]
fn great_train_heist_costs_what_it_says() {
    // {R}, and what each + mode adds.
    for (mode, cost) in [4, 3, 2, 6, 5, 4, 7].into_iter().enumerate() {
        let mut g = game2();
        let c = hand(&mut g, 0, "Great Train Heist");
        act(&mut g, Action::CastModal(c, mode as u8));
        run(&mut g, first);
        let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
        assert_eq!(tapped, cost, "mode {mode}");
    }
}

#[test]
fn great_train_heist_robs_the_chosen_opponent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = aim(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let memnite = put(&mut g, 0, "Memnite");
        let c = hand(&mut g, 0, "Great Train Heist");
        act(&mut g, Action::CastModal(c, 2));
        let targets: Vec<Action> = (1..n).map(|p| Action::Target(Target::Player(p))).collect();
        assert_eq!(g.legal_actions(), targets, "an opponent");
        run(&mut g, pick(vec![Target::Player(q)]));
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        for (a, p) in [(bears, q), (memnite, n - 1)] {
            let at = if n == 2 {
                Action::Attack(a)
            } else {
                Action::AttackPlayer(a, p)
            };
            act(&mut g, at);
        }
        act(&mut g, Action::FinishAttacks);
        to_step(&mut g, 3, Step::Main2);
        // Both hit in a game of two; only one hit that player in a game of four.
        let treasures = tokens(&g, 0, "Treasure");
        assert_eq!(treasures.len(), if n == 2 { 2 } else { 1 });
        assert!(treasures.iter().all(|&t| g.obj(t).tapped));
    }
}

#[test]
fn great_train_heist_adds_a_combat_in_your_combat_only() {
    for n in [2, 4] {
        let q = aim(n);
        // In the main phase: untapped, no additional combat.
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        g.objects[bears.0 as usize].tapped = true;
        let c = hand(&mut g, 0, "Great Train Heist");
        act(&mut g, Action::CastModal(c, 0));
        run(&mut g, first);
        assert!(!g.obj(bears).tapped);
        assert_eq!(change(&mut g, |g| fight(g, q, &[bears], &[], first))[q], -2);
        // In combat, with +1/+0 and first strike: another combat phase.
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        declare(&mut g, q, &[bears]);
        assert!(g.obj(bears).tapped);
        let c = hand(&mut g, 0, "Great Train Heist");
        act(&mut g, Action::CastModal(c, 3));
        run(&mut g, first);
        assert!(!g.obj(bears).tapped && g.keywords(bears).has(Keywords::FIRST_STRIKE));
        assert_eq!(g.power(bears), 3);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        assert_eq!((g.turn, g.players[q].life), (3, 37));
        assert_eq!(change(&mut g, |g| fight(g, q, &[bears], &[], first))[q], -3);
        // An opponent's combat isn't yours.
        let mut g = multi(n);
        let theirs = put(&mut g, 1, "Grizzly Bears");
        turn_of(&mut g, 4, 1);
        declare(&mut g, 0, &[theirs]);
        pass_to(&mut g, 0);
        let c = hand(&mut g, 0, "Great Train Heist");
        act(&mut g, Action::CastModal(c, 0));
        run(&mut g, first);
        advance(&mut g, |g| {
            assert!(g.step == Step::Main2 || !matches!(g.pending, Pending::DeclareAttackers(_)));
            g.step == Step::Main2
        });
    }
}

// ---- At the beginning of the next end step ----

#[test]
fn nahiri_exiles_an_enchantment_or_something_tapped() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = aim(n);
        let nahiri = walker(&mut g, 0, "Nahiri, the Harbinger", 4);
        let tapped = |g: &mut Game, name| {
            let id = put(g, q, name);
            g.objects[id.0 as usize].tapped = true;
            id
        };
        put(&mut g, q, "Memnite");
        let anthem = put(&mut g, q, "Glorious Anthem");
        let ring = tapped(&mut g, "Sol Ring");
        let bears = tapped(&mut g, "Grizzly Bears");
        act(&mut g, Action::Loyalty(nahiri, 1));
        let mut offered = object_targets(&g);
        offered.sort_by_key(|x| x.0);
        assert_eq!(offered, [anthem, ring, bears]);
        run(&mut g, pick(vec![obj(ring)]));
        assert_eq!(g.obj(ring).zone, Zone::Exile);
        assert_eq!(g.obj(nahiri).loyalty, 2);
    }
}

#[test]
fn nahiri_may_discard_to_draw() {
    let mut g = game2();
    let nahiri = walker(&mut g, 0, "Nahiri, the Harbinger", 4);
    let old = hand(&mut g, 0, "Grizzly Bears");
    let new = top(&mut g, 0, "Serra Angel");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::Loyalty(nahiri, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(l.contains(&Action::No), "you may: {l:?}");
        *l.iter()
            .find(|a| format!("{a:?}").contains(&format!("{old:?}")))
            .unwrap()
    });
    assert_eq!((g.obj(old).zone, g.obj(new).zone), (Zone::Graveyard, Zone::Hand));
    assert_eq!((g.players[0].hand.len(), g.obj(nahiri).loyalty), (cards, 6));
}

#[test]
fn nahiri_borrows_a_card_from_the_library_until_the_end_step() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = aim(n);
        let nahiri = walker(&mut g, 0, "Nahiri, the Harbinger", 8);
        let angel = top(&mut g, 0, "Serra Angel");
        let ring = top(&mut g, 0, "Sol Ring");
        let zap = top(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Loyalty(nahiri, 2));
        run(&mut g, |g| {
            let l = g.legal_actions();
            assert!(l.contains(&Action::Pick(ring)) && !l.contains(&Action::Pick(zap)));
            Action::Pick(angel)
        });
        assert!(alive(&g, angel) && g.keywords(angel).has(Keywords::HASTE));
        assert_eq!(g.obj(nahiri).zone, Zone::Graveyard, "no loyalty left");
        assert_eq!(change(&mut g, |g| fight(g, q, &[angel], &[], first))[q], -4);
        assert!(alive(&g, angel));
        to_step(&mut g, 3, Step::End);
        assert_eq!((g.obj(angel).zone, g.obj(angel).owner), (Zone::Hand, 0));
    }
}

#[test]
fn nahiri_loses_track_of_a_blinked_card() {
    let mut g = game2();
    let nahiri = walker(&mut g, 0, "Nahiri, the Harbinger", 8);
    let angel = top(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Loyalty(nahiri, 2));
    run(&mut g, |_| Action::Pick(angel));
    let shift = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, shift, pick(vec![obj(angel)]));
    to_step(&mut g, 3, Step::End);
    assert!(alive(&g, angel));
}

#[test]
fn vronos_phases_out_other_planeswalkers_at_the_end_step() {
    for n in [2, 4] {
        let mut g = multi(n);
        let vronos = walker(&mut g, 0, "Vronos, Masked Inquisitor", 5);
        let ajani = walker(&mut g, 0, "Ajani Goldmane", 4);
        let jace = walker(&mut g, 0, "Jace Beleren", 3);
        walker(&mut g, aim(n), "Ajani Goldmane", 4);
        act(&mut g, Action::Loyalty(vronos, 0));
        assert_eq!(object_targets(&g), [ajani, jace], "other ones you control");
        run(&mut g, pick(vec![obj(ajani), obj(jace)]));
        assert!(alive(&g, ajani) && !g.phased_out_now(ajani));
        assert_eq!(g.w4c_delay_waiting(), 1, "one trigger about both");
        to_step_unasked(&mut g, 3, Step::End);
        assert!(g.phased_out_now(ajani) && g.phased_out_now(jace) && !g.phased_out_now(vronos));
        to_step(&mut g, 2 + n as u32, Step::Upkeep);
        assert!(g.phased_out_now(ajani));
        to_step(&mut g, 3 + n as u32, Step::Upkeep);
        assert!(!g.phased_out_now(ajani) && !g.phased_out_now(jace));
        // Up to two: only one.
        act(&mut g, Action::PassPriority);
        to_step(&mut g, 3 + n as u32, Step::Main1);
        act(&mut g, Action::Loyalty(vronos, 0));
        run(&mut g, choose(vec![obj(jace)]));
        to_step_unasked(&mut g, 3 + n as u32, Step::End);
        assert!(!g.phased_out_now(ajani) && g.phased_out_now(jace));
    }
}

#[test]
fn vronos_phases_out_only_the_one_planeswalker_chosen() {
    for n in [2, 4] {
        let mut g = multi(n);
        let vronos = walker(&mut g, 0, "Vronos, Masked Inquisitor", 5);
        walker(&mut g, 0, "Ajani Goldmane", 4);
        let jace = walker(&mut g, 0, "Jace Beleren", 3);
        walker(&mut g, aim(n), "Ajani Goldmane", 4);
        act(&mut g, Action::Loyalty(vronos, 0));
        run(&mut g, choose(vec![obj(jace)]));
        // "Those", chosen already: nothing to choose at the end step.
        to_step_unasked(&mut g, 3, Step::End);
        let gone: Vec<ObjId> = g
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|&x| g.phased_out_now(x))
            .collect();
        assert_eq!(gone, [jace], "{n} seats");
        // None chosen: nothing happens then.
        let mut g = multi(n);
        let vronos = walker(&mut g, 0, "Vronos, Masked Inquisitor", 5);
        let ajani = walker(&mut g, 0, "Ajani Goldmane", 4);
        act(&mut g, Action::Loyalty(vronos, 0));
        run(&mut g, no_or_first);
        assert_eq!(g.w4c_delay_waiting(), 0);
        to_step_unasked(&mut g, 3, Step::End);
        assert!(alive(&g, ajani) && !g.phased_out_now(ajani));
    }
}

#[test]
fn vronos_returns_a_permanent_of_each_opponent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let vronos = walker(&mut g, 0, "Vronos, Masked Inquisitor", 5);
        let theirs: Vec<ObjId> = (1..n).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let spare = put(&mut g, 1, "Sol Ring");
        let mine = put(&mut g, 0, "Sol Ring");
        act(&mut g, Action::Loyalty(vronos, 1));
        let offered = object_targets(&g);
        assert_eq!(offered.len(), n, "their nonland permanents: {offered:?}");
        assert!(!offered.contains(&mine));
        // The only opponent's; at four seats all but the last one's.
        let bounced = if n == 2 { 1 } else { n - 2 };
        let want: Vec<Target> = theirs[..bounced].iter().map(|&x| obj(x)).collect();
        run(&mut g, choose(want));
        for (k, &x) in theirs.iter().enumerate() {
            let zone = if k < bounced {
                Zone::Hand
            } else {
                Zone::Battlefield
            };
            assert_eq!(g.obj(x).zone, zone, "seat {}", k + 1);
        }
        assert!(alive(&g, spare));
    }
}

#[test]
fn vronos_builds_a_construct_for_good() {
    for n in [2, 4] {
        for name in ["Sol Ring", "Jhoira's Familiar"] {
            let mut g = multi(n);
            let vronos = walker(&mut g, 0, "Vronos, Masked Inquisitor", 7);
            let it = put(&mut g, 0, name);
            put(&mut g, aim(n), "Sol Ring");
            act(&mut g, Action::Loyalty(vronos, 2));
            assert_eq!(object_targets(&g), [it]);
            run(&mut g, first);
            for turn in [3, 4] {
                to_step(&mut g, turn, Step::End);
                let (t, k) = (g.types_of(it), g.keywords(it));
                assert!(t.artifact && t.creature);
                assert_eq!((g.power(it), g.toughness(it)), (9, 9));
                assert!(g.has_subtype(it, "Construct") && !g.has_subtype(it, "Bird"));
                assert!(k.has(Keywords::VIGILANCE) && k.has(Keywords::INDESTRUCTIBLE));
                assert!(k.has(Keywords::UNBLOCKABLE));
                assert_eq!(
                    k.has(Keywords::FLYING),
                    name != "Sol Ring",
                    "it keeps its abilities"
                );
            }
        }
    }
}

#[test]
fn gilraen_returns_the_card_now_or_later_with_counters() {
    for n in [2, 4] {
        for now in [true, false] {
            let mut g = multi(n);
            let q = aim(n);
            let gilraen = put(&mut g, 0, "Gilraen, D\u{fa}nedain Protector");
            let bears = stolen(&mut g, q, 0, "Grizzly Bears");
            put(&mut g, q, "Memnite");
            act(&mut g, Action::Activate(gilraen, 0));
            assert_eq!(object_targets(&g), [bears], "another creature you control");
            run(&mut g, |g| {
                if g.decision.is_none() {
                    return first(g);
                }
                assert_eq!(asked(g), format!("W4cL2Pick(ReturnNow({bears:?}))"));
                assert_eq!(g.legal_actions(), [Action::Yes, Action::No]);
                if now {
                    Action::Yes
                } else {
                    Action::No
                }
            });
            let good = |g: &Game| {
                let k = g.keywords(bears);
                k.has(Keywords::VIGILANCE) && k.has(Keywords::LIFELINK)
            };
            if now {
                assert_eq!(
                    (g.obj(bears).zone, g.obj(bears).controller),
                    (Zone::Battlefield, q)
                );
                assert_eq!(g.w4c_delay_waiting(), 0);
                assert!(!good(&g));
            } else {
                assert_eq!(g.obj(bears).zone, Zone::Exile);
                to_step(&mut g, 3, Step::End);
                assert_eq!(
                    (g.obj(bears).zone, g.obj(bears).controller),
                    (Zone::Battlefield, q)
                );
                assert!(good(&g));
                to_step(&mut g, 4, Step::End);
                assert!(good(&g), "counters stay");
            }
        }
    }
}

#[test]
fn gilraens_counters_are_put_at_once_by_the_creatures_controller() {
    for n in [2, 4] {
        for owner in [0, aim(n)] {
            let mut g = multi(n);
            let q = aim(n);
            let gilraen = put(&mut g, 0, "Gilraen, D\u{fa}nedain Protector");
            let bears = stolen(&mut g, owner, 0, "Grizzly Bears");
            for p in [0, q] {
                put(&mut g, p, "All Will Be One");
            }
            act(&mut g, Action::Activate(gilraen, 0));
            run(&mut g, |g| {
                if g.decision.is_some() {
                    Action::No
                } else {
                    first(g)
                }
            });
            assert_eq!(g.obj(bears).zone, Zone::Exile);
            advance(&mut g, |g| g.step == Step::End);
            // One event of two counters (CR 122.6a): one trigger, of the creature's controller.
            let at = if owner == 0 { q } else { 0 };
            let mut asked = Vec::new();
            run(&mut g, |g| {
                let Pending::ChooseTarget(p) = g.pending else {
                    panic!("{:?}", g.pending)
                };
                asked.push(p);
                Action::Target(Target::Player(at))
            });
            assert_eq!(asked, [owner], "{n} seats");
            let mut want = vec![40; n];
            want[at] -= 2;
            assert_eq!(life(&g), want);
            assert_eq!(g.obj(bears).controller, owner);
        }
    }
}

#[test]
fn gilraen_asks_nothing_about_a_token() {
    let mut g = game2();
    let gilraen = put(&mut g, 0, "Gilraen, D\u{fa}nedain Protector");
    let fodder = hand(&mut g, 0, "Dragon Fodder");
    cast_with(&mut g, fodder, first);
    act(&mut g, Action::Activate(gilraen, 0));
    let goblin = first(&g);
    act(&mut g, goblin);
    run(&mut g, |g| panic!("no question: {:?}", g.decision));
    assert_eq!(tokens(&g, 0, "Goblin").len(), 1);
    assert_eq!(g.w4c_delay_waiting(), 0);
}

#[test]
fn jailbreak_frees_one_of_theirs_and_one_of_yours() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = aim(n);
        let angel = graveyard(&mut g, q, "Serra Angel"); // mana value 5
        graveyard(&mut g, q, "Lightning Bolt");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let ring = graveyard(&mut g, 0, "Sol Ring");
        let equal = graveyard(&mut g, 0, "Serra Angel");
        graveyard(&mut g, 0, "Colossal Dreadmaw"); // mana value 6
        graveyard(&mut g, 0, "Lightning Bolt");
        let jail = hand(&mut g, 0, "Jailbreak");
        act(&mut g, Action::Cast(jail));
        assert_eq!(object_targets(&g), [angel], "a permanent card of an opponent's");
        act(&mut g, Action::Target(obj(angel)));
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(
            (g.obj(angel).zone, g.obj(angel).controller),
            (Zone::Battlefield, q)
        );
        let mut offered = object_targets(&g);
        offered.sort_by_key(|x| x.0);
        assert_eq!(offered, [bears, ring, equal]);
        assert!(g.legal_actions().contains(&Action::No), "up to one");
        let mut declined = g.clone();
        run(&mut declined, no_or_first);
        assert_eq!(declined.obj(bears).zone, Zone::Graveyard);
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(
            (g.obj(bears).zone, g.obj(bears).controller),
            (Zone::Battlefield, 0)
        );
        assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    }
}

#[test]
fn jailbreak_asks_what_an_aura_enchants() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = aim(n);
        let angel = put(&mut g, 0, "Serra Angel");
        let bears = put(&mut g, q, "Grizzly Bears");
        let theirs = graveyard(&mut g, q, "Pacifism"); // mana value 2
        let mine = graveyard(&mut g, 0, "Pacifism");
        graveyard(&mut g, 0, "Glorious Anthem"); // mana value 3
        let jail = hand(&mut g, 0, "Jailbreak");
        act(&mut g, Action::Cast(jail));
        act(&mut g, Action::Target(obj(theirs)));
        while !matches!(g.pending, Pending::Decide(_)) {
            act(&mut g, Action::PassPriority);
        }
        // The player it enters under chooses, among what it could enchant.
        assert_eq!(g.pending, Pending::Decide(q));
        let hosts = [angel, bears].map(Action::Pick);
        let mut l = g.legal_actions();
        l.sort_by_key(|a| format!("{a:?}"));
        assert_eq!(l, hosts);
        act(&mut g, Action::Pick(angel));
        let on = |g: &Game, x: ObjId| g.obj(x).attached_to.map(|a| a.0);
        assert_eq!((g.obj(theirs).controller, on(&g, theirs)), (q, Some(angel)));
        // Only now it has entered: your card of equal or lesser mana value, an Aura again.
        assert!(matches!(g.pending, Pending::ChooseTarget(0)), "{:?}", g.pending);
        assert_eq!(object_targets(&g), [mine]);
        act(&mut g, Action::Target(obj(mine)));
        while !matches!(g.pending, Pending::Decide(_)) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.pending, Pending::Decide(0));
        act(&mut g, Action::Pick(bears));
        run(&mut g, |g| panic!("no more questions: {:?}", g.decision));
        assert_eq!((g.obj(mine).controller, on(&g, mine)), (0, Some(bears)));
        assert_eq!(on(&g, theirs), Some(angel));
    }
}

#[test]
fn jailbreak_under_torpor_orb_returns_one_creature_only() {
    for n in [2, 4] {
        for (card, orb, asks) in [
            ("Serra Angel", true, false),
            ("Serra Angel", false, true),
            ("Sol Ring", true, true), // not a creature
        ] {
            let mut g = multi(n);
            if orb {
                put(&mut g, n - 1, "Torpor Orb");
            }
            let theirs = graveyard(&mut g, aim(n), card);
            let mine = graveyard(&mut g, 0, "Memnite");
            let jail = hand(&mut g, 0, "Jailbreak");
            act(&mut g, Action::Cast(jail));
            act(&mut g, Action::Target(obj(theirs)));
            let mut asked = false;
            run(&mut g, |g| {
                asked = true;
                assert_eq!(object_targets(g), [mine]);
                Action::Target(obj(mine))
            });
            assert!(alive(&g, theirs));
            assert_eq!((asked, alive(&g, mine)), (asks, asks), "{card}, {n} seats");
        }
    }
}

#[test]
fn jailbreak_leaves_an_aura_with_nothing_to_enchant() {
    for n in [2, 4] {
        // CR 303.4g: it stays in the graveyard, so nothing entered.
        let mut g = multi(n);
        let theirs = graveyard(&mut g, aim(n), "Pacifism");
        let mine = graveyard(&mut g, 0, "Sol Ring");
        let jail = hand(&mut g, 0, "Jailbreak");
        act(&mut g, Action::Cast(jail));
        act(&mut g, Action::Target(obj(theirs)));
        run(&mut g, |g| panic!("a question: {:?} {:?}", g.pending, g.decision));
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
        assert_eq!(g.obj(mine).zone, Zone::Graveyard);
        // The same for the second half.
        let mut g = multi(n);
        let theirs = graveyard(&mut g, aim(n), "Glorious Anthem");
        let mine = graveyard(&mut g, 0, "Pacifism");
        let jail = hand(&mut g, 0, "Jailbreak");
        cast_with(&mut g, jail, pick(vec![obj(theirs), obj(mine)]));
        assert!(alive(&g, theirs));
        assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    }
}

#[test]
fn tiana_returns_auras_and_equipment_at_the_end_step() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        let q = aim(n);
        put(&mut g, 0, "Tiana, Ship's Caretaker");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Grizzly Bears");
        let mine = put_on(&mut g, 0, "Bonesplitter", bears);
        let aura = put_on(&mut g, 0, "Pacifism", theirs);
        let borrowed = put_on(&mut g, q, "Bonesplitter", bears);
        g.objects[borrowed.0 as usize].controller = 0;
        let not_yours = put_on(&mut g, q, "Bonesplitter", theirs);
        let kept = put_on(&mut g, 0, "Bonesplitter", bears);
        for gear in [mine, borrowed, not_yours, kept] {
            let c = hand(&mut g, 0, "Naturalize");
            cast_with(&mut g, c, pick(vec![obj(gear)]));
            assert_eq!(g.obj(gear).zone, Zone::Graveyard, "not before the end step");
        }
        murder(&mut g, theirs);
        assert_eq!(g.obj(aura).zone, Zone::Graveyard);
        assert_eq!(g.w4c_delay_waiting(), 4);
        // You may: every one but `kept`.
        advance(&mut g, |g| g.step == Step::End);
        run(&mut g, |g| {
            let about = g.resolving.as_ref().map(|r| r.item.targets.clone());
            match about.as_deref() {
                Some([bolt_core::game::Chosen::Object(x, _)]) if *x == kept => Action::No,
                _ => yes_or_first(g),
            }
        });
        for (x, zone) in [
            (mine, Zone::Hand),
            (aura, Zone::Hand),
            (borrowed, Zone::Hand),
            (not_yours, Zone::Graveyard),
            (kept, Zone::Graveyard),
        ] {
            assert_eq!(g.obj(x).zone, zone, "{x:?}");
        }
        assert!(g.players[q].hand.contains(&borrowed), "its owner's hand");
    }
}

#[test]
fn tianas_delayed_trigger_outlasts_her() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        let tiana = put(&mut g, 0, "Tiana, Ship's Caretaker");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let [one, two] = [0; 2].map(|_| put_on(&mut g, 0, "Bonesplitter", bears));
        let c = hand(&mut g, 0, "Naturalize");
        cast_with(&mut g, c, pick(vec![obj(one)]));
        murder(&mut g, tiana);
        // Without her, nothing new is set up.
        let c = hand(&mut g, 0, "Naturalize");
        cast_with(&mut g, c, pick(vec![obj(two)]));
        assert_eq!(g.w4c_delay_waiting(), 1);
        to_step(&mut g, 3, Step::End);
        assert_eq!((g.obj(one).zone, g.obj(two).zone), (Zone::Hand, Zone::Graveyard));
    }
}

// ---- Tokens created attacking or blocking ----

/// Attacks each of these players with these creatures; the triggers are left on the stack.
fn attack_each(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(a, q) in attacks {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// Answers "what does it attack?" with the next of these players each time it's asked.
fn at_players(mut players: Vec<usize>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if asked(g) != "W4cAtktrig(WhatItAttacks)" {
            return first(g);
        }
        let a = Action::ChoosePlayer(players.remove(0));
        assert!(g.legal_actions().contains(&a), "{:?}", g.legal_actions());
        a
    }
}

/// Whom each of these attacks; None: it isn't attacking.
fn attacking(g: &Game, those: &[ObjId]) -> Vec<Option<usize>> {
    let c = g.combat.as_ref().expect("combat");
    let at = |x: &ObjId| c.attackers.contains(x).then(|| g.defending_player(*x));
    those.iter().map(at).collect()
}

#[test]
fn kessig_cagebreakers_brings_a_wolf_for_each_creature_card() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = aim(n);
        let kessig = put(&mut g, 0, "Kessig Cagebreakers");
        for name in ["Grizzly Bears", "Memnite", "Lightning Bolt"] {
            graveyard(&mut g, 0, name);
        }
        graveyard(&mut g, q, "Serra Angel");
        let last = n - 1;
        attack_each(&mut g, &[(kessig, q)]);
        run(&mut g, at_players(vec![q, last]));
        let wolves = tokens(&g, 0, "Wolf");
        assert_eq!(attacking(&g, &wolves), [Some(q), Some(last)]);
        for &w in &wolves {
            assert!(g.obj(w).tapped);
            assert_eq!((g.power(w), g.toughness(w)), (2, 2));
        }
        to_step(&mut g, 3, Step::Main2);
        let mut want = vec![40; n];
        want[q] -= 3 + 2;
        want[last] -= 2;
        assert_eq!(life(&g), want);
    }
}

#[test]
fn rite_of_ascension_counts_the_opponents_attacked() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = aim(n);
        put(&mut g, 0, "Rite of Ascension");
        let creatures = [0; 3].map(|_| put(&mut g, 0, "Memnite"));
        // Two at the same player count that player once.
        let foes = if n == 2 { [1, 1, 1] } else { [q, q, 3] };
        attack_each(&mut g, &[0, 1, 2].map(|k| (creatures[k], foes[k])));
        run(&mut g, at_players(vec![q, q]));
        let warriors = tokens(&g, 0, "Klingon Warrior");
        assert_eq!(warriors.len(), if n == 2 { 1 } else { 2 });
        for &w in &warriors {
            assert!(g.obj(w).tapped && g.keywords(w).has(Keywords::HASTE));
            assert_eq!((g.power(w), g.toughness(w)), (2, 1));
            assert_eq!(attacking(&g, &[w]), [Some(q)], "as you choose");
        }
        // An opponent's attack is none of it.
        to_step(&mut g, 4, Step::Upkeep);
        let theirs = put(&mut g, 1, "Memnite");
        declare(&mut g, 0, &[theirs]);
        assert!(g.items.is_empty() && g.triggered.is_empty());
    }
}

#[test]
fn rite_of_ascension_ignores_attacked_planeswalkers_and_remembers_the_turn() {
    let mut g = multi(4);
    put(&mut g, 0, "Rite of Ascension");
    let one = put(&mut g, 0, "Serra Angel");
    let two = put(&mut g, 0, "Serra Angel");
    let jace = walker(&mut g, 2, "Jace Beleren", 9);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlaneswalker(one, jace));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, first);
    assert_eq!(
        tokens(&g, 0, "Klingon Warrior").len(),
        0,
        "a planeswalker isn't an opponent"
    );
    // Another combat this turn: both players attacked in it, and none twice.
    let heist = hand(&mut g, 0, "Great Train Heist");
    act(&mut g, Action::CastModal(heist, 0));
    run(&mut g, first);
    advance(&mut g, |g| {
        g.step == Step::CombatDamage || g.step == Step::EndCombat
    });
    attack_each(&mut g, &[(one, 2), (two, 3)]);
    run(&mut g, at_players(vec![1, 1]));
    assert_eq!(tokens(&g, 0, "Klingon Warrior").len(), 2);
}

#[test]
fn rite_of_ascension_counts_a_player_attacked_twice_once() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = aim(n);
        put(&mut g, 0, "Rite of Ascension");
        let [one, two] = [0; 2].map(|_| put(&mut g, 0, "Serra Angel")); // vigilance
        attack_each(&mut g, &[(one, q)]);
        run(&mut g, at_players(vec![q]));
        assert_eq!(tokens(&g, 0, "Klingon Warrior").len(), 1);
        let heist = hand(&mut g, 0, "Great Train Heist");
        act(&mut g, Action::CastModal(heist, 0));
        run(&mut g, first);
        advance(&mut g, |g| {
            g.step == Step::CombatDamage || g.step == Step::EndCombat
        });
        // The same player again, and at four seats another one.
        attack_each(&mut g, &[(one, q), (two, n - 1)]);
        run(&mut g, at_players(vec![q, q]));
        assert_eq!(tokens(&g, 0, "Klingon Warrior").len(), if n == 2 { 2 } else { 3 });
    }
}

#[test]
fn rite_of_ascension_ignores_a_planeswalker_attacked_in_a_game_of_two() {
    let mut g = game2();
    put(&mut g, 0, "Rite of Ascension");
    let angel = put(&mut g, 0, "Serra Angel");
    let jace = walker(&mut g, 1, "Jace Beleren", 9);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlaneswalker(angel, jace));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, first);
    assert!(tokens(&g, 0, "Klingon Warrior").is_empty());
}

#[test]
fn sigiled_sword_of_valeron_brings_an_untapped_knight() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = aim(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let sword = put(&mut g, 0, "Sigiled Sword of Valeron");
        equip_to(&mut g, sword, bears);
        assert_eq!((g.power(bears), g.toughness(bears)), (4, 2));
        assert!(g.has_subtype(bears, "Knight") && g.has_subtype(bears, "Bear"));
        attack_each(&mut g, &[(bears, q)]);
        assert!(!g.obj(bears).tapped, "vigilance");
        run(&mut g, at_players(vec![n - 1]));
        let knights = tokens(&g, 0, "Knight");
        assert_eq!(attacking(&g, &knights), [Some(n - 1)]);
        assert!(!g.obj(knights[0]).tapped && g.keywords(knights[0]).has(Keywords::VIGILANCE));
        to_step(&mut g, 3, Step::Main2);
        let mut want = vec![40; n];
        want[q] -= 4;
        want[n - 1] -= 2;
        assert_eq!(life(&g), want);
    }
}

#[test]
fn combat_calligrapher_arms_whoever_attacks_your_opponents() {
    for n in [2, 4] {
        // Your own attack: one Inkling for each opponent attacked, however many attack them.
        let mut g = multi(n);
        let q = aim(n);
        put(&mut g, 0, "Combat Calligrapher");
        let creatures = [0; 3].map(|_| put(&mut g, 0, "Memnite"));
        let foes = if n == 2 { [1, 1, 1] } else { [q, q, 3] };
        attack_each(&mut g, &[0, 1, 2].map(|k| (creatures[k], foes[k])));
        run(&mut g, |g| match asked(g) {
            s if s.contains("WhatItAttacks") => panic!("the opponent attacked, no choice"),
            _ => first(g),
        });
        let inklings = tokens(&g, 0, "Inkling");
        let mut at = attacking(&g, &inklings);
        at.sort();
        assert_eq!(
            at,
            if n == 2 {
                vec![Some(1)]
            } else {
                vec![Some(2), Some(3)]
            }
        );
        for &x in &inklings {
            assert!(g.obj(x).tapped && g.keywords(x).has(Keywords::FLYING));
            assert_eq!((g.power(x), g.toughness(x)), (2, 1));
        }
    }
}

/// Windcrag Siege (Mardu) for seat 0: "If a creature attacking causes a triggered ability of a
/// permanent you control to trigger, that ability triggers an additional time."
fn mardu_siege(g: &mut Game) {
    let siege = put(g, 0, "Windcrag Siege");
    g.objects[siege.0 as usize].chosen_mode = Some(0);
}

#[test]
fn windcrag_siege_doubles_calligrapher_and_granted_melee() {
    for n in [2, 4] {
        let q = aim(n);
        let mut g = multi(n);
        mardu_siege(&mut g);
        put(&mut g, 0, "Combat Calligrapher");
        let small = put(&mut g, 0, "Memnite");
        attack_each(&mut g, &[(small, q)]);
        run(&mut g, first);
        let inklings = tokens(&g, 0, "Inkling");
        assert_eq!(attacking(&g, &inklings), [Some(q), Some(q)], "{n} seats");

        let mut g = multi(n);
        mardu_siege(&mut g);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let vivien = hand(&mut g, 0, "Vivien's Stampede");
        cast_with(&mut g, vivien, first);
        attack_each(&mut g, &[(bears, q)]);
        run(&mut g, first);
        assert_eq!((g.power(bears), g.toughness(bears)), (4, 4), "melee twice");
    }
}

#[test]
fn combat_calligrapher_gives_the_attacking_opponent_the_token() {
    let mut g = multi(4);
    put(&mut g, 0, "Combat Calligrapher");
    let [one, two] = [0; 2].map(|_| put(&mut g, 1, "Memnite"));
    turn_of(&mut g, 4, 1);
    // Attacking you doesn't count; attacking seat 3 does.
    attack_each(&mut g, &[(one, 0), (two, 3)]);
    run(&mut g, first);
    let inklings = tokens(&g, 1, "Inkling");
    assert_eq!(attacking(&g, &inklings), [Some(3)]);
    assert!(tokens(&g, 0, "Inkling").is_empty());
    // Later it can attack seats 2 and 3, not you or your planeswalkers.
    let walkers = [0, 2].map(|p| walker(&mut g, p, "Jace Beleren", 3));
    turn_of(&mut g, 8, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let (l, x) = (g.legal_actions(), inklings[0]);
    assert!(l.contains(&Action::AttackPlayer(x, 2)) && l.contains(&Action::AttackPlayer(x, 3)));
    assert!(!l.contains(&Action::AttackPlayer(x, 0)));
    assert!(l.contains(&Action::AttackPlaneswalker(x, walkers[1])));
    assert!(!l.contains(&Action::AttackPlaneswalker(x, walkers[0])));
    assert!(l.contains(&Action::AttackPlayer(one, 0)), "no Inkling");
}

#[test]
fn combat_calligrapher_keeps_inklings_off_you_in_a_game_of_two() {
    let mut g = game2();
    put(&mut g, 0, "Combat Calligrapher");
    let memnite = put(&mut g, 1, "Memnite");
    // Their own Calligrapher gives them an Inkling as they attack you.
    put(&mut g, 1, "Combat Calligrapher");
    turn_of(&mut g, 4, 1);
    attack_each(&mut g, &[(memnite, 0)]);
    run(&mut g, first);
    let inklings = tokens(&g, 1, "Inkling");
    assert_eq!(
        attacking(&g, &inklings),
        [Some(0)],
        "entering attacking is allowed"
    );
    turn_of(&mut g, 6, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Attack(memnite)) && !l.contains(&Action::Attack(inklings[0])));
}

#[test]
fn brimaz_attacks_with_a_cat_soldier() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = aim(n);
        let brimaz = put(&mut g, 0, "Brimaz, King of Oreskos");
        attack_each(&mut g, &[(brimaz, q)]);
        run(&mut g, at_players(vec![n - 1]));
        let cats = tokens(&g, 0, "Cat Soldier");
        assert_eq!(attacking(&g, &cats), [Some(n - 1)]);
        assert!(!g.obj(cats[0]).tapped && g.keywords(cats[0]).has(Keywords::VIGILANCE));
        assert_eq!((g.power(cats[0]), g.toughness(cats[0])), (1, 1));
    }
}

#[test]
fn brimaz_blocks_with_a_cat_soldier() {
    for n in [2, 4] {
        for gone in [false, true] {
            let mut g = multi(n);
            let q = aim(n);
            let brimaz = put(&mut g, q, "Brimaz, King of Oreskos");
            let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
            let memnite = put(&mut g, 0, "Memnite");
            declare(&mut g, q, &[dreadmaw, memnite]);
            advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
            let (blocker, attacker) = (brimaz, dreadmaw);
            act(&mut g, Action::Block { blocker, attacker });
            act(&mut g, Action::FinishBlocks);
            assert_eq!(g.items.len(), 1, "one creature blocked");
            if gone {
                let c = hand(&mut g, 0, "Unsummon");
                act(&mut g, Action::Cast(c));
                run(&mut g, pick(vec![obj(dreadmaw)]));
            } else {
                run(&mut g, first);
            }
            let cats = tokens(&g, q, "Cat Soldier");
            assert_eq!(cats.len(), 1);
            let blocks = g.combat.as_ref().expect("combat").blocks.clone();
            assert_eq!(blocks.contains(&(cats[0], dreadmaw)), !gone);
            assert!(!blocks.contains(&(cats[0], memnite)));
            to_step(&mut g, 3, Step::Main2);
            // 6 toughness: 3 from Brimaz and 1 from the token; the Memnite gets through.
            if !gone {
                assert_eq!(damage_on(&g, dreadmaw), 4);
            }
            assert!(g.players[q].life < 40);
        }
    }
}

#[test]
fn ghalta_and_mavren_make_a_dinosaur_or_vampires() {
    for n in [2, 4] {
        for mode in [0, 1] {
            let mut g = multi(n);
            let q = aim(n);
            let ghalta = put(&mut g, 0, "Ghalta and Mavren");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let angel = put(&mut g, 0, "Serra Angel");
            put(&mut g, 0, "Colossal Dreadmaw"); // stays home
            attack_each(&mut g, &[(ghalta, q), (bears, q), (angel, q)]);
            let modes = [Action::Mode(0), Action::Mode(1)];
            assert_eq!(g.legal_actions(), modes, "{:?}", g.pending);
            act(&mut g, modes[mode]);
            run(&mut g, at_players(vec![n - 1]));
            let (dinosaurs, vampires) = (tokens(&g, 0, "Dinosaur"), tokens(&g, 0, "Vampire"));
            if mode == 0 {
                assert!(vampires.is_empty());
                assert_eq!(attacking(&g, &dinosaurs), [Some(n - 1)]);
                let d = dinosaurs[0];
                assert_eq!(
                    (g.power(d), g.toughness(d)),
                    (4, 4),
                    "the Angel's, not Ghalta's 12"
                );
                assert!(g.obj(d).tapped && g.keywords(d).has(Keywords::TRAMPLE));
            } else {
                assert!(dinosaurs.is_empty());
                assert_eq!(attacking(&g, &vampires), [None, None], "two other attackers");
                assert!(vampires.iter().all(|&v| !g.obj(v).tapped));
                assert!(vampires.iter().all(|&v| g.keywords(v).has(Keywords::LIFELINK)));
            }
        }
    }
}

#[test]
fn ghalta_and_mavren_alone_or_at_home() {
    // Attacking alone: X is 0, and a 0/0 dies.
    let mut g = game2();
    let ghalta = put(&mut g, 0, "Ghalta and Mavren");
    attack_each(&mut g, &[(ghalta, 1)]);
    act(&mut g, Action::Mode(0));
    run(&mut g, first);
    assert!(tokens(&g, 0, "Dinosaur").is_empty());
    // At home every attacker is another one.
    let mut g = game2();
    put(&mut g, 0, "Ghalta and Mavren");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack_each(&mut g, &[(bears, 1)]);
    act(&mut g, Action::Mode(0));
    run(&mut g, first);
    let d = tokens(&g, 0, "Dinosaur")[0];
    assert_eq!((g.power(d), g.toughness(d)), (2, 2));
}

// ---- A player who left the game ----

#[test]
fn players_who_left_still_count_as_attacked_and_dealt_damage() {
    // Melee and Rite of Ascension: seat 2 leaves with the triggers on the stack.
    let mut g = multi(4);
    put(&mut g, 0, "Rite of Ascension");
    let one = put(&mut g, 0, "Grizzly Bears");
    let two = put(&mut g, 0, "Grizzly Bears");
    let vivien = hand(&mut g, 0, "Vivien's Stampede");
    cast_with(&mut g, vivien, first);
    attack_each(&mut g, &[(one, 2), (two, 3)]);
    g.concede(2);
    run(&mut g, at_players(vec![3, 1]));
    assert_eq!(g.power(two), 4, "+1/+1 for each of the two opponents attacked");
    let warriors = tokens(&g, 0, "Klingon Warrior");
    assert_eq!(attacking(&g, &warriors), [Some(3), Some(1)]);

    // Vivien's Stampede: seat 2 is dealt lethal combat damage and leaves.
    let mut g = multi(4);
    let one = put(&mut g, 0, "Grizzly Bears");
    let two = put(&mut g, 0, "Grizzly Bears");
    g.players[2].life = 1;
    let vivien = hand(&mut g, 0, "Vivien's Stampede");
    cast_with(&mut g, vivien, first);
    let cards = g.players[0].hand.len();
    attack_each(&mut g, &[(one, 2), (two, 3)]);
    to_step(&mut g, 3, Step::Main2);
    assert!(g.players[2].life <= 0);
    assert_eq!(g.players[0].hand.len(), cards + 2);
}

#[test]
fn nuka_nuke_launchers_wait_ends_as_that_player_leaves() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    put_on(&mut g, 0, "Nuka-Nuke Launcher", bears);
    fight(&mut g, 2, &[bears], &[], first);
    assert_eq!(g.w4c_delay_waiting(), 1);
    g.concede(2);
    to_step(&mut g, 4, Step::Upkeep);
    assert_eq!(g.w4c_delay_waiting(), 0);
}

#[test]
fn vronos_unattaches_the_equipment_he_animates() {
    let mut g = game2();
    let vronos = walker(&mut g, 0, "Vronos, Masked Inquisitor", 7);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let gear = put_on(&mut g, 0, "Bonesplitter", bears);
    act(&mut g, Action::Loyalty(vronos, 2));
    run(&mut g, pick(vec![obj(gear)]));
    assert_eq!((g.power(gear), g.power(bears)), (9, 2));
    assert_eq!(g.obj(gear).attached_to, None);
}
