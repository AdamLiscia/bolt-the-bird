//! Push 4, core lane fill5: the last cards some decks still miss. Scripts in
//! src/scripts/w4_c_fill5.rs. Helpers copied from tests/w4_c_restrict.rs and tests/w4_c_suspend.rs.
#![allow(dead_code, unused_imports)]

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

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Plays on until `done`, declaring as little as the rules allow.
fn on_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?} on turn {}", g.pending, g.turn);
        let l = g.legal_actions();
        let a = [
            Action::FinishAttacks,
            Action::FinishBlocks,
            Action::PassPriority,
            Action::No,
        ]
        .into_iter()
        .find(|a| l.contains(a))
        .unwrap_or(l[0]);
        act(g, a);
    }
}

/// Seat `p` declares attackers on turn `turn`.
fn attacks_on(g: &mut Game, turn: u32, p: usize) -> Vec<Action> {
    on_until(g, |g| {
        assert!(g.turn <= turn, "seat {p} never declared attackers on turn {turn}");
        g.turn == turn && g.pending == Pending::DeclareAttackers(p)
    });
    g.legal_actions()
}

fn can(l: &[Action], c: ObjId) -> bool {
    l.iter().any(|a| match *a {
        Action::Attack(x) | Action::AttackPlayer(x, _) | Action::AttackPlaneswalker(x, _) => x == c,
        _ => false,
    })
}

/// The opponents of the attacker that `c` can attack.
fn whom(l: &[Action], c: ObjId) -> Vec<usize> {
    l.iter()
        .filter_map(|a| match *a {
            Action::AttackPlayer(x, q) if x == c => Some(q),
            _ => None,
        })
        .collect()
}

fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

fn time(g: &Game, id: ObjId) -> u8 {
    g.obj(id).time_counters
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

const BEAR: &str = "Grizzly Bears"; // 2/2
const BIG: &str = "Colossal Dreadmaw"; // 6/6 trample

/// Seat 0 and the seat with the creatures play this at both table sizes.
const TABLES: [usize; 2] = [2, 4];

/// `p`'s next upkeep, with priority and its triggers on the stack.
fn upkeep(g: &mut Game, p: usize) {
    on_until(g, |g| {
        g.active == p && g.step == Step::Upkeep && matches!(g.pending, Pending::Priority(_))
    });
}

/// Seat 1's first turn from now on in which it could attack: its number.
fn seat_1s_turn(n: usize, round: usize) -> u32 {
    (4 + n * round) as u32
}

#[test]
fn every_lane_w4_fill5_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_FILL5_SCRIPTED {
        supported(name);
    }
}

// ---- Valorous Stance ----

#[test]
fn valorous_stance_saves_a_creature_until_end_of_turn() {
    for n in TABLES {
        let mut g = multi(n);
        let bear = put(&mut g, 1, BEAR);
        let other = put(&mut g, 1, BEAR);
        let murder = hand(&mut g, 0, "Murder");
        let stance = hand(&mut g, 1, "Valorous Stance");
        act(&mut g, Action::Cast(murder));
        act(&mut g, Action::Target(Target::Object(bear)));
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(1));
        assert!(
            !g.legal_actions().contains(&Action::CastModal(stance, 1)),
            "no creature has toughness 4 or greater"
        );
        act(&mut g, Action::CastModal(stance, 0));
        act(&mut g, Action::Target(Target::Object(bear)));
        run(&mut g, first);
        assert_eq!(zone(&g, stance), Zone::Graveyard);
        assert_eq!(
            (zone(&g, murder), zone(&g, bear)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert!(g.keywords(bear).has(Keywords::INDESTRUCTIBLE));
        assert!(!g.keywords(other).has(Keywords::INDESTRUCTIBLE));
        on_until(&mut g, |g| g.turn == 4);
        assert!(
            !g.keywords(bear).has(Keywords::INDESTRUCTIBLE),
            "until end of turn"
        );
    }
}

#[test]
fn valorous_stance_destroys_only_toughness_four_or_greater() {
    for n in TABLES {
        let mut g = multi(n);
        let mine = put(&mut g, 0, BIG);
        let big = put(&mut g, 1, BIG);
        let bear = put(&mut g, 1, BEAR);
        let grown = put(&mut g, n - 1, BEAR);
        g.objects[grown.0 as usize].counters = 2; // 4/4
        let stance = hand(&mut g, 0, "Valorous Stance");
        act(&mut g, Action::CastModal(stance, 1));
        let mut offered = object_targets(&g);
        offered.sort_unstable();
        assert_eq!(offered, [mine, big, grown], "not {bear:?}");
        act(&mut g, Action::Target(Target::Object(grown)));
        run(&mut g, first);
        assert_eq!(zone(&g, grown), Zone::Graveyard);
        // Destroying does nothing to a creature that's indestructible (CR 702.12b).
        for mode in [0, 1] {
            let stance = hand(&mut g, 0, "Valorous Stance");
            act(&mut g, Action::CastModal(stance, mode));
            act(&mut g, Action::Target(Target::Object(big)));
            run(&mut g, first);
        }
        assert_eq!(zone(&g, big), Zone::Battlefield);
    }
}

// ---- Chronomantic Escape ----

#[test]
fn chronomantic_escape_keeps_creatures_off_you_but_not_your_planeswalkers() {
    for n in TABLES {
        let mut g = multi(n);
        let bear = put(&mut g, 1, BEAR);
        let garruk = walker(&mut g, 0, "Garruk Wildspeaker", 5);
        let escape = hand(&mut g, 0, "Chronomantic Escape");
        cast_with(&mut g, escape, first);
        assert_eq!((zone(&g, escape), time(&g, escape)), (Zone::Exile, 3));
        // It's about every creature, one that comes later too (CR 611.2c).
        let late = put(&mut g, 1, BIG);
        let l = attacks_on(&mut g, seat_1s_turn(n, 0), 1);
        for c in [bear, late] {
            assert!(!l.contains(&Action::Attack(c)));
            let mut others = whom(&l, c);
            others.sort_unstable();
            assert_eq!(others, (2..n).collect::<Vec<_>>());
            assert!(
                l.contains(&Action::AttackPlaneswalker(c, garruk)),
                "\"can't attack you\" says nothing of planeswalkers"
            );
        }
        assert!(l.contains(&Action::FinishAttacks));
        // Your next turn ends it.
        let l = attacks_on(&mut g, seat_1s_turn(n, 1), 1);
        let at_you = if n > 2 {
            Action::AttackPlayer(bear, 0)
        } else {
            Action::Attack(bear)
        };
        assert!(l.contains(&at_you));
        assert_eq!(time(&g, escape), 2, "one upkeep of yours went by");
    }
}

#[test]
fn chronomantic_escape_leaves_nothing_to_attack_without_a_planeswalker() {
    let mut g = multi(2);
    let bear = put(&mut g, 1, BEAR);
    let escape = hand(&mut g, 0, "Chronomantic Escape");
    cast_with(&mut g, escape, first);
    on_until(&mut g, |g| {
        if matches!(g.pending, Pending::DeclareAttackers(1)) {
            assert!(!can(&g.legal_actions(), bear));
        }
        (g.turn, g.step) == (4, Step::Main2)
    });
}

#[test]
fn a_goaded_creature_attacks_the_planeswalker_when_it_cant_attack_you() {
    // CR 508.1d, 701.15b: it attacks if able, and only the planeswalker is left.
    let mut g = multi(2);
    let bear = put(&mut g, 1, BEAR);
    let garruk = walker(&mut g, 0, "Garruk Wildspeaker", 5);
    for name in ["Disrupt Decorum", "Chronomantic Escape"] {
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, first);
    }
    let l = attacks_on(&mut g, 4, 1);
    assert_eq!(l, [Action::AttackPlaneswalker(bear, garruk)]);
}

#[test]
fn chronomantic_escape_suspends_and_comes_back_each_time() {
    for n in TABLES {
        let mut g = multi(n);
        let bear = put(&mut g, 1, BEAR);
        let escape = hand(&mut g, 0, "Chronomantic Escape");
        act(&mut g, Action::Activate(escape, 0));
        assert!(g.items.is_empty(), "suspending is a special action");
        assert_eq!((zone(&g, escape), time(&g, escape)), (Zone::Exile, 3));
        let paid = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
        assert_eq!(paid, 3, "{{2}}{{W}}");
        // Only suspended: nothing keeps creatures off you yet.
        assert!(can(&attacks_on(&mut g, seat_1s_turn(n, 0), 1), bear));
        g.objects[escape.0 as usize].time_counters = 1;
        upkeep(&mut g, 0);
        while g.pending != Pending::FreeCast(0) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(time(&g, escape), 0);
        act(&mut g, Action::Cast(escape));
        run(&mut g, first);
        assert_eq!(
            (zone(&g, escape), time(&g, escape)),
            (Zone::Exile, 3),
            "and again"
        );
        // Cast in your own turn, it lasts through the others' turns until your next one.
        on_until(&mut g, |g| {
            if matches!(g.pending, Pending::DeclareAttackers(1)) {
                let l = g.legal_actions();
                assert!(!l.contains(&Action::Attack(bear)) && !whom(&l, bear).contains(&0));
            }
            (g.turn, g.step) == (seat_1s_turn(n, 1), Step::Main2)
        });
    }
}

#[test]
fn combat_is_as_before_while_the_card_is_only_in_hand() {
    for n in TABLES {
        let play = |card: &str| {
            let mut g = multi(n);
            put(&mut g, 1, BEAR);
            walker(&mut g, 0, "Garruk Wildspeaker", 5);
            hand(&mut g, 0, card);
            attacks_on(&mut g, seat_1s_turn(n, 0), 1)
        };
        assert_eq!(play("Chronomantic Escape"), play("Plains"));
    }
}

// ---- Donatello, the Brains ----

/// How many Goblins, Beasts and Mutagens seat `p` has.
fn made(g: &Game, p: usize) -> [usize; 3] {
    ["Goblin", "Beast", "Mutagen"].map(|name| tokens(g, p, name).len())
}

#[test]
fn donatello_adds_one_mutagen_to_all_the_tokens_of_an_effect() {
    for n in TABLES {
        let mut g = multi(n);
        let donatello = put(&mut g, 0, "Donatello, the Brains");
        // Two Goblins at once: "one or more tokens", so one Mutagen. It doesn't bring another.
        let fodder = hand(&mut g, 0, "Dragon Fodder");
        cast_with(&mut g, fodder, first);
        assert_eq!(made(&g, 0), [2, 0, 1]);
        // It's a real Mutagen.
        let mutagen = tokens(&g, 0, "Mutagen")[0];
        act(&mut g, Action::Activate(mutagen, 0));
        run(&mut g, pick(vec![Target::Object(donatello)]));
        assert_eq!(g.obj(donatello).counters, 1);
        assert_eq!(made(&g, 0), [2, 0, 0], "sacrificed");
        // A Mutagen that's created comes with one more.
        let crab = hand(&mut g, 0, "Crustacean Commando");
        cast_with(&mut g, crab, first);
        assert_eq!(made(&g, 0), [2, 0, 2]);
        // Without Donatello there's nothing extra.
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![Target::Object(donatello)]));
        let fodder = hand(&mut g, 0, "Dragon Fodder");
        cast_with(&mut g, fodder, first);
        assert_eq!(made(&g, 0), [4, 0, 2]);
    }
}

#[test]
fn donatello_sees_who_gets_the_tokens_not_who_makes_them() {
    for n in TABLES {
        let mut g = multi(n);
        let far = n - 1;
        put(&mut g, far, "Donatello, the Brains");
        let bear = put(&mut g, far, BEAR);
        let mine = put(&mut g, 0, BEAR);
        let fodder = hand(&mut g, 0, "Dragon Fodder");
        cast_with(&mut g, fodder, first);
        assert_eq!((made(&g, 0), made(&g, far)), ([2, 0, 0], [0, 0, 0]), "not yours");
        // Seat 0's spell, but the Beast is under the other player's control.
        for (target, theirs) in [(bear, [0, 1, 1]), (mine, [0, 1, 1])] {
            let beast = hand(&mut g, 0, "Beast Within");
            cast_with(&mut g, beast, pick(vec![Target::Object(target)]));
            assert_eq!(made(&g, far), theirs);
        }
        assert_eq!(made(&g, 0), [2, 1, 0]);
    }
}

// ---- Netherborn Altar ----

/// An `n`-seat game where seat 0 has two partners as commanders.
fn partners(n: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let pair = [cid("Tana, the Bloodsower"), cid("Tymna the Weaver")];
    let other = [cid("Ms. Bumbleflower")];
    let cmd: Vec<&[usize]> = (0..n)
        .map(|p| if p == 0 { &pair[..] } else { &other[..] })
        .collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = n > 2;
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

#[test]
fn netherborn_altar_takes_the_commander_you_choose_and_costs_three_life_a_counter() {
    for (n, want) in [(2, 0), (2, 1), (4, 0), (4, 1)] {
        let mut g = partners(n);
        let altar = put(&mut g, 0, "Netherborn Altar");
        let mine = [g.commanders[0].unwrap(), g.partners[0].unwrap()];
        act(&mut g, Action::Activate(altar, 0));
        assert_eq!(g.obj(altar).kind_counters, 1, "a cost");
        assert!(g.obj(altar).tapped);
        run(&mut g, |g| {
            let a = Action::Pick(mine[want]);
            assert!(g.legal_actions().contains(&a));
            assert_eq!(g.players[0].life, 40, "\"Then you lose\": the card first");
            a
        });
        assert_eq!(zone(&g, mine[want]), Zone::Hand);
        assert_eq!(zone(&g, mine[1 - want]), Zone::Command);
        assert_eq!(g.players[0].life, 37);
        // The one left comes next, for two counters; then, with none there, you only lose life.
        for (counters, life) in [(2, 31), (3, 22)] {
            g.objects[altar.0 as usize].tapped = false;
            act(&mut g, Action::Activate(altar, 0));
            run(&mut g, first);
            assert_eq!(g.obj(altar).kind_counters, counters);
            assert_eq!(zone(&g, mine[1 - want]), Zone::Hand);
            assert_eq!(g.players[0].life, life);
        }
        for p in 1..n {
            assert_eq!(g.players[p].life, 40);
        }
    }
}

#[test]
fn netherborn_altar_counts_the_counters_it_last_had() {
    // CR 608.2h: destroyed in response, it had one soul counter.
    for n in TABLES {
        let mut g = multi(n);
        let altar = put(&mut g, 0, "Netherborn Altar");
        let commander = g.commanders[0].unwrap();
        let disenchant = hand(&mut g, 1, "Disenchant");
        act(&mut g, Action::Activate(altar, 0));
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::Cast(disenchant));
        run(&mut g, pick(vec![Target::Object(altar)]));
        assert_eq!(zone(&g, altar), Zone::Graveyard);
        assert_eq!(zone(&g, commander), Zone::Hand);
        assert_eq!(g.players[0].life, 37);
    }
}
