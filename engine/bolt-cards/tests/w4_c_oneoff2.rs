//! Cards push 4, core lane oneoff2. Scripts in src/scripts/w4_c_oneoff2.rs, engine pieces in
//! bolt-core/src/game/w4c_oneoff2.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// Takes each of `want` that is offered, in order, then stops choosing.
fn only(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&x| Action::Target(Target::Object(x)))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| if l.contains(&Action::No) { Action::No } else { l[0] })
    }
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

/// `answer` when it's legal, else what `f` says.
fn or_else(answer: Action, f: impl Fn(&Game) -> Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| if can(g, answer) { answer } else { f(g) }
}

/// Seat 0 controls `c`, which seat `p` owns.
fn stolen(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].controller = 0;
    c
}

/// Seat 0's creatures attack seat `q`; what triggers on that resolves, answered by `f`.
fn attack(g: &mut Game, who: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// The rest of combat with these blocks (blocker, attacker), to the second main phase.
fn to_main2(g: &mut Game, blocks: &[(ObjId, ObjId)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let block = blocks
            .iter()
            .map(|&(blocker, attacker)| Action::Block { blocker, attacker })
            .find(|&a| can(g, a));
        let a = match g.pending {
            Pending::DeclareBlockers(_) => block.unwrap_or(Action::FinishBlocks),
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Everyone passes until seat `q` has priority, in the same step.
fn priority_to(g: &mut Game, q: usize) {
    let step = g.step;
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
        assert_eq!(g.step, step, "seat {q} never had priority");
    }
}

fn untap(g: &mut Game, c: ObjId) {
    g.objects[c.0 as usize].tapped = false;
}

fn tap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = true;
    }
}

fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, only(vec![c]));
}

/// Everyone passes until `c` is in zone `to`; the rest of the stack stays.
fn pass_until_in(g: &mut Game, c: ObjId, to: Zone) {
    let mut guard = 0;
    while zone(g, c) != to {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// Two Goblin tokens for seat 0.
fn goblins(g: &mut Game) -> [ObjId; 2] {
    let c = hand(g, 0, "Krenko's Command");
    cast_with(g, c, first);
    let two: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    two.try_into().expect("two tokens")
}

#[test]
fn every_lane_oneoff2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_ONEOFF2_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- exiled with it, back to its owner

#[test]
fn trove_warden_exiles_small_permanent_cards_and_returns_them_to_their_owner() {
    for n in [2, 4] {
        let mut g = multi(n);
        let warden = put(&mut g, 0, "Trove Warden");
        let stone = graveyard(&mut g, 0, "Mind Stone");
        graveyard(&mut g, 0, "Serra Angel");
        graveyard(&mut g, 0, "Murder");
        graveyard(&mut g, n - 1, "Mind Stone");
        let other = g.add_card(0, cid("Sol Ring"), Zone::Exile);
        let land = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(land));
        run(&mut g, |g| {
            assert_eq!(
                object_targets(g),
                vec![stone],
                "mana value 3 or less, permanent, yours"
            );
            first(g)
        });
        assert_eq!(zone(&g, stone), Zone::Exile);
        // Another player's when it dies: the card still goes to its owner.
        g.objects[warden.0 as usize].controller = n - 1;
        murder(&mut g, warden);
        assert_eq!(
            (zone(&g, warden), zone(&g, stone)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!(g.obj(stone).controller, 0, "{n} seats");
        assert_eq!(zone(&g, other), Zone::Exile, "not exiled with it");
    }
}

#[test]
fn endless_sands_returns_every_creature_card_to_its_owner() {
    for n in [2, 4] {
        let mut g = multi(n);
        let sands = put(&mut g, 0, "Endless Sands");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let angel = stolen(&mut g, n - 1, "Serra Angel");
        for c in [bear, angel] {
            act(&mut g, Action::Activate(sands, 0));
            run(&mut g, only(vec![c]));
            assert_eq!(zone(&g, c), Zone::Exile);
            untap(&mut g, sands);
        }
        act(&mut g, Action::Activate(sands, 1));
        assert_eq!(zone(&g, sands), Zone::Graveyard, "sacrificed as a cost");
        settle(&mut g);
        assert_eq!([bear, angel].map(|c| zone(&g, c)), [Zone::Battlefield; 2]);
        assert_eq!(
            [bear, angel].map(|c| g.obj(c).controller),
            [0, n - 1],
            "{n} seats"
        );
    }
}

/// "Exiled with it": a Warden that was blinked since is a new object (CR 400.7).
#[test]
fn trove_warden_returns_nothing_that_an_earlier_one_exiled() {
    for n in [2, 4] {
        let mut g = multi(n);
        let warden = put(&mut g, 0, "Trove Warden");
        let stone = graveyard(&mut g, 0, "Mind Stone");
        let land = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(land));
        settle(&mut g);
        assert_eq!(zone(&g, stone), Zone::Exile);
        let shift = hand(&mut g, 0, "Cloudshift");
        cast_with(&mut g, shift, only(vec![warden]));
        assert_eq!(zone(&g, warden), Zone::Battlefield);
        murder(&mut g, warden);
        assert_eq!(zone(&g, warden), Zone::Graveyard);
        assert_eq!(zone(&g, stone), Zone::Exile);
    }
}

/// CR 111.8: a token that left the battlefield can't come back.
#[test]
fn endless_sands_returns_no_token() {
    for n in [2, 4] {
        let mut g = multi(n);
        let sands = put(&mut g, 0, "Endless Sands");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let [gone, stays] = goblins(&mut g);
        for c in [bear, gone] {
            act(&mut g, Action::Activate(sands, 0));
            run(&mut g, only(vec![c]));
            assert_ne!(zone(&g, c), Zone::Battlefield);
            untap(&mut g, sands);
        }
        act(&mut g, Action::Activate(sands, 1));
        settle(&mut g);
        assert_eq!(zone(&g, bear), Zone::Battlefield);
        let left: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
        assert_eq!(left, [stays]);
    }
}

// ---------------------------------------------------------------- Fated Return

#[test]
fn fated_return_reanimates_under_your_control_with_lasting_indestructible() {
    for n in [2, 4] {
        for your_turn in [true, false] {
            let mut g = multi(n);
            let angel = graveyard(&mut g, n - 1, "Serra Angel");
            if !your_turn {
                turn_of(&mut g, 4, 1);
                priority_to(&mut g, 0);
            }
            let c = hand(&mut g, 0, "Fated Return");
            let mut asked = 0;
            act(&mut g, Action::Cast(c));
            run(&mut g, |g| {
                if matches!(g.pending, Pending::Decide(_)) {
                    asked += 1;
                }
                or_else(Action::Target(obj(angel)), first)(g)
            });
            assert_eq!(asked > 0, your_turn, "scry only on your turn");
            assert_eq!((zone(&g, angel), g.obj(angel).controller), (Zone::Battlefield, 0));
            let turn = g.turn + n as u32;
            advance(&mut g, |g| g.turn == turn && g.step == Step::Main1);
            assert!(g.keywords(angel).has(Keywords::INDESTRUCTIBLE), "no duration");
        }
    }
}

// ---------------------------------------------------------------- Brago

#[test]
fn brago_blinks_any_number_and_cards_go_back_to_their_owners() {
    for n in [2, 4] {
        let mut g = multi(n);
        let brago = put(&mut g, 0, "Brago, King Eternal");
        let wall = put(&mut g, 0, "Wall of Omens");
        let elf = put(&mut g, 0, "Elvish Visionary");
        let stays = put(&mut g, 0, "Sol Ring");
        let borrowed = stolen(&mut g, n - 1, "Serra Angel");
        let theirs = put(&mut g, n - 1, "Mind Stone");
        let land = named(&g, 0, "Forest")[0];
        g.objects[wall.0 as usize].counters = 2;
        let before = g.players[0].hand.len();
        attack(&mut g, &[brago], n - 1, first);
        let mut seen = false;
        to_main2(&mut g, &[], |g| {
            let offered = object_targets(g);
            if offered.contains(&brago) {
                seen = true;
                assert!(
                    !offered.contains(&land) && !offered.contains(&theirs),
                    "nonland, yours"
                );
            }
            only(vec![wall, elf, borrowed])(g)
        });
        assert!(seen);
        assert_eq!(
            [wall, elf, borrowed, stays].map(|c| zone(&g, c)),
            [Zone::Battlefield; 4]
        );
        assert_eq!([wall, elf, borrowed].map(|c| g.obj(c).controller), [0, 0, n - 1]);
        assert_eq!(g.obj(wall).counters, 0, "a new object");
        assert_eq!(g.players[0].hand.len(), before + 2, "both draw as they enter");
    }
}

#[test]
fn brago_may_choose_nothing() {
    let mut g = game2();
    let brago = put(&mut g, 0, "Brago, King Eternal");
    let wall = put(&mut g, 0, "Wall of Omens");
    let before = (g.obj(wall).zcc, g.players[0].hand.len());
    attack(&mut g, &[brago], 1, first);
    to_main2(&mut g, &[], no_or_first);
    assert_eq!((g.obj(wall).zcc, g.players[0].hand.len()), before);
}

/// Brago himself, a token, and a target that's gone as the ability resolves.
#[test]
fn brago_blinks_himself_but_no_token_and_no_illegal_target() {
    for n in [2, 4] {
        let mut g = multi(n);
        let brago = put(&mut g, 0, "Brago, King Eternal");
        let wall = put(&mut g, 0, "Wall of Omens");
        let elf = put(&mut g, 0, "Elvish Visionary");
        let [gone, stays] = goblins(&mut g);
        let m = hand(&mut g, 0, "Murder");
        let before = g.players[0].hand.len();
        let zcc = [brago, wall].map(|c| g.obj(c).zcc);
        attack(&mut g, &[brago], n - 1, first);
        assert!(g.obj(brago).tapped);
        advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
        let mut choose = only(vec![brago, wall, elf, gone]);
        while g.pending == Pending::ChooseTarget(0) {
            let a = choose(&g);
            act(&mut g, a);
        }
        assert_eq!(g.items.len(), 1, "{:?}", g.pending);
        assert_eq!(g.items[0].targets.len(), 4);
        act(&mut g, Action::Cast(m));
        act(&mut g, Action::Target(obj(elf)));
        pass_until_in(&mut g, elf, Zone::Graveyard);
        settle(&mut g);
        assert_eq!([brago, wall].map(|c| zone(&g, c)), [Zone::Battlefield; 2]);
        assert_eq!([brago, wall].map(|c| g.obj(c).zcc), zcc.map(|z| z + 2));
        assert!(!g.obj(brago).tapped, "a new object");
        assert_eq!(zone(&g, elf), Zone::Graveyard, "not a target any more");
        let left: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
        assert_eq!(left, [stays]);
        // Murder is gone, the Wall drew a card, the Visionary didn't enter again.
        assert_eq!(g.players[0].hand.len(), before);
    }
}

// ---------------------------------------------------------------- Holy Avenger

#[test]
fn holy_avenger_puts_an_aura_from_hand_on_the_creature_each_damage_step() {
    for n in [2, 4] {
        for (answer, dealt) in [(true, 6), (false, 4)] {
            let mut g = multi(n);
            let bear = put(&mut g, 0, "Grizzly Bears");
            let sword = put(&mut g, 0, "Holy Avenger");
            g.objects[sword.0 as usize].attached_to = Some((bear, g.obj(bear).zcc));
            let rancor = hand(&mut g, 0, "Rancor");
            let no = [hand(&mut g, 0, "Murder"), hand(&mut g, 0, "Glorious Anthem")];
            attack(&mut g, &[bear], n - 1, first);
            let mut asked = 0;
            to_main2(&mut g, &[], |g| {
                asked += 1;
                assert_eq!(
                    g.legal_actions(),
                    vec![Action::Pick(rancor), Action::No],
                    "Auras only"
                );
                if answer {
                    Action::Pick(rancor)
                } else {
                    Action::No
                }
            });
            assert_eq!(asked, if answer { 1 } else { 2 }, "each of the two damage steps");
            assert!(no.iter().all(|&c| zone(&g, c) == Zone::Hand));
            assert_eq!(
                zone(&g, rancor),
                if answer { Zone::Battlefield } else { Zone::Hand }
            );
            if answer {
                assert_eq!(g.obj(rancor).attached_to, Some((bear, g.obj(bear).zcc)));
            }
            assert_eq!(life(&g)[n - 1], 40 - dealt);
        }
    }
}

#[test]
fn holy_avenger_triggers_on_damage_to_a_blocker() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let sword = put(&mut g, 0, "Holy Avenger");
    g.objects[sword.0 as usize].attached_to = Some((bear, g.obj(bear).zcc));
    let wall = put(&mut g, 1, "Wall of Omens");
    let rancor = hand(&mut g, 0, "Rancor");
    attack(&mut g, &[bear], 1, first);
    to_main2(&mut g, &[(wall, bear)], or_else(Action::Pick(rancor), first));
    assert_eq!(g.obj(rancor).attached_to, Some((bear, g.obj(bear).zcc)));
}

/// "Attached to it": the creature isn't a target (CR 115.10a), so protection from white, the color of
/// Holy Avenger, doesn't stop the ability. A green Aura may be attached to it.
#[test]
fn holy_avenger_puts_an_aura_on_a_creature_with_protection_from_white() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let giver = put(&mut g, 0, "Giver of Runes");
        let sword = put(&mut g, 0, "Holy Avenger");
        g.objects[sword.0 as usize].attached_to = Some((bear, g.obj(bear).zcc));
        let rancor = hand(&mut g, 0, "Rancor");
        attack(&mut g, &[bear], n - 1, first);
        advance(&mut g, |g| !g.items.is_empty());
        assert_eq!(g.pending, Pending::Priority(0));
        act(&mut g, Action::Activate(giver, 0));
        act(&mut g, Action::Target(obj(bear)));
        run(&mut g, |g| {
            let l = g.legal_actions();
            let want = [Action::Pick(rancor), Action::Mode(0)];
            want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
        });
        assert!(g.protection(bear)[0], "protection from white");
        assert_eq!(zone(&g, rancor), Zone::Battlefield);
        assert_eq!(g.obj(rancor).attached_to, Some((bear, g.obj(bear).zcc)));
    }
}

// ---------------------------------------------------------------- Relic Seeker

#[test]
fn relic_seeker_becomes_renowned_once_and_may_find_an_equipment() {
    for n in [2, 4] {
        for (answer, to) in [(Action::Yes, Zone::Hand), (Action::No, Zone::Library)] {
            let mut g = multi(n);
            let seeker = put(&mut g, 0, "Relic Seeker");
            let axe = g.add_card(0, cid("Bonesplitter"), Zone::Library);
            let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
            attack(&mut g, &[seeker], n - 1, first);
            to_main2(&mut g, &[], |g| {
                assert!(!can(g, Action::Pick(ring)), "an Equipment card");
                if can(g, Action::Pick(axe)) {
                    Action::Pick(axe)
                } else {
                    or_else(answer, first)(g)
                }
            });
            assert_eq!((g.obj(seeker).counters, zone(&g, axe)), (1, to));
            let turn = 3 + n as u32;
            turn_of(&mut g, turn, 0);
            attack(&mut g, &[seeker], n - 1, first);
            to_main2(&mut g, &[], |g| {
                panic!("asked {:?}: already renowned", g.decision)
            });
            assert_eq!(g.obj(seeker).counters, 1);
            assert_eq!(life(&g)[n - 1], 40 - 2 - 3);
        }
    }
}

// ---------------------------------------------------------------- Revival Experiment

#[test]
fn revival_experiment_returns_a_card_of_each_type_for_three_life_each() {
    for n in [2, 4] {
        let mut g = multi(n);
        let names = [
            "Memnite",
            "Grizzly Bears",
            "Glorious Anthem",
            "Forest",
            "Jace Beleren",
        ];
        let cards = names.map(|c| graveyard(&mut g, 0, c));
        let murder = graveyard(&mut g, 0, "Murder");
        let theirs = graveyard(&mut g, n - 1, "Serra Angel");
        let spell = hand(&mut g, 0, "Revival Experiment");
        let mut offers = Vec::new();
        cast_with(&mut g, spell, |g| {
            let l = g.legal_actions();
            assert!(!l.contains(&Action::Pick(murder)) && !l.contains(&Action::Pick(theirs)));
            offers.push(l.len());
            l[0]
        });
        assert_eq!(
            offers,
            vec![2; 5],
            "one card and No each: a card is chosen for one type only"
        );
        assert_eq!(cards.map(|c| zone(&g, c)), [Zone::Battlefield; 5]);
        assert_eq!((zone(&g, spell), life(&g)[0]), (Zone::Exile, 40 - 15));
        assert_eq!(life(&g)[1..], vec![40; n - 1]);
    }
}

#[test]
fn revival_experiment_may_skip_types_and_take_an_artifact_creature_as_the_creature() {
    let mut g = game2();
    let memnite = graveyard(&mut g, 0, "Memnite");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let forest = graveyard(&mut g, 0, "Forest");
    let spell = hand(&mut g, 0, "Revival Experiment");
    let mut asked = 0;
    cast_with(&mut g, spell, |_| {
        asked += 1;
        if asked == 2 {
            Action::Pick(memnite)
        } else {
            Action::No
        } // artifact, creature, land
    });
    assert_eq!(asked, 3);
    let zones = [memnite, bear, forest].map(|c| zone(&g, c));
    assert_eq!(zones, [Zone::Battlefield, Zone::Graveyard, Zone::Graveyard]);
    assert_eq!(life(&g), vec![37, 40]);
}

/// A copy ceases to exist as it resolves (CR 704.5e): the original spell stays on the stack until it
/// resolves itself, and then exiles itself.
#[test]
fn revival_experiment_copied_leaves_the_original_on_the_stack() {
    for n in [2, 4] {
        let mut g = multi(n);
        let creatures = ["Grizzly Bears", "Serra Angel"].map(|c| graveyard(&mut g, 0, c));
        let spell = hand(&mut g, 0, "Revival Experiment");
        let copy = hand(&mut g, 0, "Reverberate");
        act(&mut g, Action::Cast(spell));
        act(&mut g, Action::Cast(copy));
        act(&mut g, Action::Target(obj(spell)));
        let mut asked = Vec::new();
        run(&mut g, |g| {
            asked.push((zone(g, spell), g.items.len()));
            first(g)
        });
        // The copy resolves above the original, then the original.
        assert_eq!(asked, [(Zone::Stack, 1), (Zone::Stack, 0)]);
        assert_eq!(creatures.map(|c| zone(&g, c)), [Zone::Battlefield; 2]);
        assert_eq!((zone(&g, spell), life(&g)[0]), (Zone::Exile, 40 - 6));
    }
}

// ---------------------------------------------------------------- Niko Defies Destiny

#[test]
fn niko_counts_foretold_cards_and_makes_mana_for_foretell_only() {
    for n in [2, 4] {
        let mut g = multi(n);
        let behold = hand(&mut g, 0, "Behold the Multiverse");
        act(&mut g, Action::Activate(behold, 0));
        settle(&mut g);
        assert_eq!(zone(&g, behold), Zone::Exile);
        let theirs = g.add_card(n - 1, cid("Saw It Coming"), Zone::Exile);
        let zcc = g.obj(theirs).zcc;
        g.foretold.push((theirs, zcc));
        g.add_card(0, cid("Saw It Coming"), Zone::Exile); // exiled, not foretold
        let niko = hand(&mut g, 0, "Niko Defies Destiny");
        cast_with(&mut g, niko, first);
        assert_eq!(life(&g)[0], 42, "one foretold card you own");

        turn_of(&mut g, 3 + n as u32, 0); // chapter II has resolved, or is about to
        settle(&mut g);
        tap_lands(&mut g, 0);
        let saw = hand(&mut g, 0, "Saw It Coming");
        let opt = hand(&mut g, 0, "Opt");
        let ring = hand(&mut g, 0, "Sol Ring");
        let stone = put(&mut g, 0, "Mind Stone");
        assert!(
            !can(&g, Action::Cast(opt)) && !can(&g, Action::Cast(ring)),
            "no foretell"
        );
        assert!(!can(&g, Action::Activate(stone, 0)), "not foretelling");
        assert!(
            can(&g, Action::Cast(behold)),
            "{{1}}{{U}} for a spell with foretell"
        );
        let mut cast = g.clone();
        act(&mut cast, Action::Cast(behold));
        settle(&mut cast);
        assert_eq!(zone(&cast, behold), Zone::Graveyard);
        assert!(!can(&cast, Action::Activate(saw, 0)), "spent");
        act(&mut g, Action::Activate(saw, 0));
        settle(&mut g);
        assert_eq!(zone(&g, saw), Zone::Exile);
        assert!(!can(&g, Action::Cast(behold)), "spent");
    }
}

/// With a card around that changes what abilities cost (Fluctuator, somebody else's here), offers are
/// checked a second time. Niko's mana foretells and doesn't cycle, whichever card is looked at last.
#[test]
fn niko_mana_is_for_foretelling_whatever_ability_was_looked_at_before() {
    for n in [2, 4] {
        for foretell_last in [true, false] {
            let mut g = multi(n);
            put(&mut g, n - 1, "Fluctuator");
            let niko = hand(&mut g, 0, "Niko Defies Destiny");
            cast_with(&mut g, niko, first);
            turn_of(&mut g, 3 + n as u32, 0);
            settle(&mut g);
            tap_lands(&mut g, 0);
            let mut names = ["Saw It Coming", "Secluded Steppe"];
            if foretell_last {
                names.reverse();
            }
            let cards = names.map(|c| hand(&mut g, 0, c));
            let [saw, steppe] = if foretell_last {
                [cards[1], cards[0]]
            } else {
                cards
            };
            assert!(
                can(&g, Action::Activate(saw, 0)),
                "{n} seats, last {foretell_last}"
            );
            assert!(!can(&g, Action::Activate(steppe, 0)), "cycling {{W}}");
            act(&mut g, Action::Activate(saw, 0));
            settle(&mut g);
            assert_eq!(zone(&g, saw), Zone::Exile);
        }
    }
}

#[test]
fn niko_returns_a_card_with_foretell_from_your_graveyard() {
    for n in [2, 4] {
        let mut g = multi(n);
        let niko = hand(&mut g, 0, "Niko Defies Destiny");
        cast_with(&mut g, niko, first);
        let behold = graveyard(&mut g, 0, "Behold the Multiverse");
        graveyard(&mut g, 0, "Opt");
        graveyard(&mut g, n - 1, "Behold the Multiverse");
        turn_of(&mut g, 3 + n as u32, 0);
        let turn = 3 + 2 * n as u32;
        advance(&mut g, |g| {
            g.turn == turn && matches!(g.pending, Pending::ChooseTarget(_))
        });
        assert_eq!(object_targets(&g), vec![behold]);
        settle(&mut g);
        assert_eq!((zone(&g, behold), zone(&g, niko)), (Zone::Hand, Zone::Graveyard));
    }
}

// ---------------------------------------------------------------- Capricopian

#[test]
fn capricopian_is_sent_on_by_the_player_it_attacks_at_four_seats() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Capricopian");
    g.objects[c.0 as usize].counters = 2;
    let go = Action::Activate(c, 0);
    for q in [0, 1, 2, 3] {
        priority_to(&mut g, q);
        assert!(!can(&g, go), "not before attackers are declared");
    }
    attack(&mut g, &[c], 2, first);
    for q in [0, 1] {
        priority_to(&mut g, q);
        assert!(!can(&g, go), "seat {q} isn't attacked");
    }
    priority_to(&mut g, 2);
    act(&mut g, go);
    run(&mut g, |g| {
        assert_eq!(g.pending, Pending::Decide(2), "whoever activated it chooses");
        let players = [1, 3].map(Action::ChoosePlayer);
        assert_eq!(
            g.legal_actions(),
            vec![players[0], players[1], Action::No],
            "not its controller"
        );
        players[1]
    });
    assert_eq!((g.obj(c).counters, g.obj(c).controller), (3, 0));
    priority_to(&mut g, 2);
    assert!(!can(&g, go), "seat 2 isn't attacked any more");
    priority_to(&mut g, 3);
    assert!(can(&g, go));
    act(&mut g, go);
    run(&mut g, no_or_first);
    to_main2(&mut g, &[], first);
    assert_eq!(life(&g), vec![40, 40, 40, 36]);
}

#[test]
fn capricopian_grows_for_the_defending_player_with_two_seats() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Capricopian");
    act(&mut g, Action::CastX(c, 2));
    settle(&mut g);
    assert_eq!(pt(&g, c), (2, 2));
    g.objects[c.0 as usize].since_turn = 0;
    let go = Action::Activate(c, 0);
    attack(&mut g, &[c], 1, first);
    assert!(!can(&g, go), "not its controller");
    priority_to(&mut g, 1);
    act(&mut g, go);
    run(&mut g, |g| {
        panic!("asked {:?}: there's no one else to attack", g.decision)
    });
    assert_eq!(pt(&g, c), (3, 3));
    advance(&mut g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(1)
    });
    assert!(!can(&g, go), "only in the declare attackers step");
    to_main2(&mut g, &[], first);
    assert_eq!(life(&g), vec![40, 37]);
}

// ---------------------------------------------------------------- the cards already there

#[test]
fn cards_already_there_play_as_before() {
    for n in [2, 4] {
        let mut g = multi(n);
        // "Any player may activate this ability": any time, and its controller too.
        let monger = put(&mut g, 0, "Squallmonger");
        for q in 0..n {
            priority_to(&mut g, q);
            assert!(can(&g, Action::Activate(monger, 0)), "seat {q} of {n}");
        }
        // Ordinary mana foretells, and pays for a foretold card.
        turn_of(&mut g, 3 + n as u32, 0);
        let behold = hand(&mut g, 0, "Behold the Multiverse");
        act(&mut g, Action::Activate(behold, 0));
        settle(&mut g);
        turn_of(&mut g, 3 + 2 * n as u32, 0);
        assert!(can(&g, Action::Cast(behold)));
        // An Equipment without the new trigger asks nothing on combat damage.
        let bear = put(&mut g, 0, "Grizzly Bears");
        let axe = put(&mut g, 0, "Bonesplitter");
        g.objects[axe.0 as usize].attached_to = Some((bear, g.obj(bear).zcc));
        hand(&mut g, 0, "Rancor");
        attack(&mut g, &[bear], n - 1, first);
        to_main2(&mut g, &[], |g| panic!("asked {:?}", g.decision));
        assert_eq!(life(&g)[n - 1], 36);
    }
}
