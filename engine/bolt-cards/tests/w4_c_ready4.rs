//! Push 4 core, lane ready4. Scripts in src/scripts/w4_c_ready4.rs. Helpers from tests/w4_c_batch.rs. Rules
//! quoted from the Comprehensive Rules effective November 6, 2026.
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
    Action, CommanderOptions, Decision, Event, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::{obj, resolve_all};

thread_local! {
    /// Every event `act` has seen in this test (each test has its own thread).
    static LOG: std::cell::RefCell<Vec<Event>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The events logged since the last call.
fn take_log() -> Vec<Event> {
    LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

fn act(g: &mut Game, a: Action) {
    let events = common::act(g, a);
    LOG.with(|l| l.borrow_mut().extend(events));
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// The opponent the tests hit: not the next seat with four players.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Leaves seat `p` only `lands` untapped: (name, how many).
fn leave(g: &mut Game, p: usize, lands: &[(&str, usize)]) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        let n = lands.iter().find(|l| l.0 == land).map_or(0, |l| l.1);
        for (i, x) in named(g, p, land).into_iter().enumerate() {
            g.objects[x.0 as usize].tapped = i >= n;
        }
    }
}

/// The active player attacks: each creature at its player. Leaves the game at the next choice.
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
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

/// Plays on to the second main phase with no blocks, answering every choice with `f`.
fn to_main2(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// The first of `want` that's legal, else `Yes`, else the first legal action.
fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let found = want.iter().copied().find(|a| l.contains(a));
        found.unwrap_or_else(|| yes_or_first(g))
    }
}

#[test]
fn every_lane_w4_c_ready4_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_READY4_SCRIPTED {
        supported(name);
    }
}

#[test]
fn gleaming_overseer_makes_an_army_and_guards_zombie_tokens() {
    // CR 701.47a: "To amass [subtype] N means "If you don't control an Army creature, create a 0/0 black
    // [subtype] Army creature token. Choose an Army creature you control. Put N +1/+1 counters on that
    // creature. If it isn't a [subtype], it becomes a [subtype] in addition to its other types.""
    for n in [2, 4] {
        let mut g = multi(n);
        let guards = |g: &Game, x| {
            let k = g.keywords(x);
            (k.has(Keywords::HEXPROOF), k.has(Keywords::MENACE))
        };
        let card_zombie = put(&mut g, 0, "Diregraf Ghoul");
        let first_one = hand(&mut g, 0, "Gleaming Overseer");
        cast_with(&mut g, first_one, first);
        let army = tokens(&g, 0, "Zombie Army");
        assert_eq!(army.len(), 1);
        assert_eq!(pt(&g, army[0]), (1, 1));
        assert_eq!(guards(&g, army[0]), (true, true));
        assert_eq!(guards(&g, card_zombie), (false, false), "not a token");
        assert_eq!(guards(&g, first_one), (false, false), "itself neither");
        // A second one: the same Army grows.
        let mut h = g.clone();
        let second = hand(&mut h, 0, "Gleaming Overseer");
        cast_with(&mut h, second, first);
        assert_eq!(tokens(&h, 0, "Zombie Army"), army);
        assert_eq!(pt(&h, army[0]), (2, 2));
        // Without it, the Army has neither.
        let bolt = hand(&mut g, 0, "Swords to Plowshares");
        cast_with(&mut g, bolt, pick(vec![obj(first_one)]));
        assert_eq!(zone(&g, first_one), Zone::Exile);
        assert_eq!(guards(&g, army[0]), (false, false));
    }
}

#[test]
fn caesar_chooses_two_after_the_sacrifice() {
    // CR 603.12: "A resolving spell or ability may allow or instruct a player to take an action and create
    // a triggered ability that triggers "when [a player] [does or doesn't]" take that action".
    for n in [2, 4] {
        let q = far(n);
        let s = if n == 2 { 1 } else { 3 }; // whom the Soldiers attack
        for pair in 0..3u8 {
            let mut g = multi(n);
            let caesar = put(&mut g, 0, "Caesar, Legion's Emperor");
            let bear = put(&mut g, 0, "Grizzly Bears");
            let fodder = put(&mut g, 0, "Llanowar Elves");
            let cards = hand_len(&g, 0);
            declare(&mut g, &[(bear, q)]);
            let answers = vec![
                Action::Pick(fodder),
                Action::Mode(pair),
                Action::ChoosePlayer(s),
                Action::Target(Target::Player(q)),
            ];
            to_main2(&mut g, want(answers));
            assert_eq!(zone(&g, fodder), Zone::Graveyard);
            assert!(!g.obj(caesar).tapped, "he didn't attack");
            let mut want = vec![40; n];
            want[q] -= 2;
            let soldiers = tokens(&g, 0, "Soldier");
            assert_eq!(soldiers.len(), if pair == 2 { 0 } else { 2 });
            if pair != 2 {
                want[s] -= 2;
                assert!(soldiers.iter().all(|&x| g.obj(x).tapped));
                assert_eq!(g.colors_of(soldiers[0]), [true, false, false, true, false]);
                assert!(g.keywords(soldiers[0]).has(Keywords::HASTE));
            }
            if pair == 1 {
                want[q] -= 2; // the Soldiers are there by then: printed order
            }
            if pair != 1 {
                want[0] -= 1;
            }
            assert_eq!(life(&g), want, "pair {pair} at {n} seats");
            assert_eq!(hand_len(&g, 0) - cards, usize::from(pair != 1));
        }
        // Nothing sacrificed: no "when you do".
        let mut g = multi(n);
        let caesar = put(&mut g, 0, "Caesar, Legion's Emperor");
        let bear = put(&mut g, 0, "Grizzly Bears");
        declare(&mut g, &[(caesar, q)]);
        to_main2(&mut g, |g| {
            assert!(!can(g, Action::Pick(caesar)), "\"another\" creature");
            assert!(can(g, Action::Pick(bear)));
            Action::No
        });
        assert_eq!((life(&g)[q], life(&g)[0]), (36, 40));
        assert!(tokens(&g, 0, "Soldier").is_empty());
    }
}

#[test]
fn prismatic_strands_prevents_a_colors_damage_and_flashes_back_for_a_creature() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let card = hand(&mut g, 0, "Prismatic Strands");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, 0, "Serra Angel");
        cast_with(&mut g, card, want(vec![Action::Mode(3)])); // red
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Player(q)]));
        assert_eq!(life(&g)[q], 40, "red");
        // The flashback cost: an untapped white creature, no mana.
        leave(&mut g, 0, &[]);
        g.objects[angel.0 as usize].tapped = true;
        assert!(!can(&g, Action::CastFlashback(card)), "the Bears aren't white");
        g.objects[angel.0 as usize].tapped = false;
        let mut h = g.clone();
        act(&mut g, Action::CastFlashback(card));
        run(&mut g, want(vec![Action::Pick(angel), Action::Mode(4)])); // green
        assert!(g.obj(angel).tapped && !g.obj(bear).tapped);
        assert_eq!(zone(&g, card), Zone::Exile);
        declare(&mut g, &[(bear, q)]);
        to_main2(&mut g, first);
        assert_eq!(life(&g)[q], 40, "green");
        // Without it, green and white creatures deal theirs.
        declare(&mut h, &[(bear, q), (angel, q)]);
        to_main2(&mut h, first);
        assert_eq!(life(&h)[q], 34);
    }
}

#[test]
fn gollum_drains_who_he_ever_hit() {
    // CR 702.118b: "A creature with skulk can't be blocked by creatures with greater power."
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let gollum = put(&mut g, 0, "Gollum, Obsessed Stalker");
        put(&mut g, 0, "Soul Warden");
        let bear = put(&mut g, q, "Grizzly Bears");
        let elf = put(&mut g, q, "Llanowar Elves");
        declare(&mut g, &[(gollum, q)]);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
        let block = |b| Action::Block {
            blocker: b,
            attacker: gollum,
        };
        assert!(!can(&g, block(bear)) && can(&g, block(elf)));
        to_main2(&mut g, first);
        let mut now = vec![40; n];
        now[q] = 39;
        assert_eq!(life(&g), now);
        for _ in 0..2 {
            let c = hand(&mut g, 0, "Memnite");
            cast_with(&mut g, c, first);
        }
        now[0] = 42;
        assert_eq!(life(&g), now, "Soul Warden saw two");
        turn_of(&mut g, 4, 1);
        now[q] -= 2;
        assert_eq!(life(&g), now, "only who he hit loses the life you gained");
        // Two rounds later: "this game", and only the life gained this turn.
        turn_of(&mut g, 3 + n as u32, 0);
        let c = hand(&mut g, 0, "Memnite");
        cast_with(&mut g, c, first);
        turn_of(&mut g, 4 + n as u32, 1);
        now[0] += 1;
        now[q] -= 1;
        assert_eq!(life(&g), now, "{n} seats");
    }
}

#[test]
fn tidus_moves_a_counter_and_cheers_once_each_turn() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let tidus = put(&mut g, 0, "Tidus, Yuna's Guardian");
        let elf = put(&mut g, 0, "Llanowar Elves");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Grizzly Bears");
        g.objects[elf.0 as usize].counters = 2;
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
        let offered = object_targets(&g);
        assert!([tidus, elf, bear].iter().all(|x| offered.contains(x)) && !offered.contains(&theirs));
        act(&mut g, Action::Target(obj(elf)));
        assert!(!object_targets(&g).contains(&elf), "a second target creature");
        act(&mut g, Action::Target(obj(bear)));
        run(&mut g, yes_or_first);
        assert_eq!((g.obj(elf).counters, g.obj(bear).counters), (1, 1));
        // Two hit, two different players with four seats: one card and one proliferate.
        let cards = hand_len(&g, 0);
        declare(&mut g, &[(elf, 1), (bear, q)]);
        let mut may = 0;
        to_main2(&mut g, |g| {
            let l = g.legal_actions();
            may += usize::from(l == [Action::Yes, Action::No]);
            let grow = [Action::Pick(bear)].into_iter().find(|a| l.contains(a));
            grow.unwrap_or_else(|| yes_or_first(g))
        });
        assert_eq!(may, 1, "only once each turn ({n} seats)");
        assert_eq!(hand_len(&g, 0), cards + 1);
        assert_eq!((g.obj(elf).counters, g.obj(bear).counters), (1, 2));
        // No counters on what hits: nothing.
        let mut g = multi(n);
        put(&mut g, 0, "Tidus, Yuna's Guardian");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let cards = hand_len(&g, 0);
        declare(&mut g, &[(bear, q)]);
        to_main2(&mut g, yes_or_first);
        assert_eq!((life(&g)[q], hand_len(&g, 0)), (38, cards));
    }
    // With one creature there's no second target: the ability isn't put on the stack (CR 603.3d).
    let mut g = multi(2);
    let tidus = put(&mut g, 0, "Tidus, Yuna's Guardian");
    g.objects[tidus.0 as usize].counters = 1;
    advance(&mut g, |g| {
        assert!(!matches!(g.pending, Pending::ChooseTarget(_)));
        matches!(g.pending, Pending::DeclareAttackers(0))
    });
    assert_eq!(g.obj(tidus).counters, 1);
}

#[test]
fn shellshock_hits_one_creature_of_each_opponent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears: Vec<ObjId> = (1..n).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let second = put(&mut g, 1, "Grizzly Bears");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let card = hand(&mut g, 0, "Shellshock");
        act(&mut g, Action::CastX(card, 2));
        let mut left: Vec<ObjId> = bears.clone();
        run(&mut g, |g| {
            let l = object_targets(g);
            assert!(!l.contains(&mine));
            if left.len() < bears.len() {
                assert!(!l.contains(&second), "one for each opponent");
            }
            match left.iter().position(|x| l.contains(x)) {
                Some(k) => Action::Target(obj(left.remove(k))),
                None => Action::No,
            }
        });
        assert!(bears.iter().all(|&b| zone(&g, b) == Zone::Graveyard));
        assert_eq!(zone(&g, second), Zone::Battlefield);
        assert_eq!(tokens(&g, 0, "Mutagen").len(), n - 1, "{n} seats");
        // X is 0: no damage, so no token.
        let mut g = multi(n);
        let bear = put(&mut g, 1, "Grizzly Bears");
        let card = hand(&mut g, 0, "Shellshock");
        act(&mut g, Action::CastX(card, 0));
        run(&mut g, pick(vec![obj(bear)]));
        assert!(tokens(&g, 0, "Mutagen").is_empty());
    }
}

#[test]
fn dragonkin_berserkers_boast_costs_less_for_each_dragon() {
    // CR 702.142a: ""Boast - [Cost]: [Effect]" means "[Cost]: [Effect]. Activate only if this creature
    // attacked this turn and only once each turn.""
    for n in [2, 4] {
        let q = far(n);
        for dragons in 0..3usize {
            let mut g = multi(n);
            let it = put(&mut g, 0, "Dragonkin Berserker");
            let stone = put(&mut g, 0, "Mind Stone");
            g.objects[stone.0 as usize].tapped = true;
            for _ in 0..dragons {
                put(&mut g, 0, "Shivan Dragon");
            }
            put(&mut g, q, "Shivan Dragon"); // not yours
            assert!(!can(&g, Action::Activate(it, 0)), "it hasn't attacked");
            declare(&mut g, &[(it, q)]);
            advance(&mut g, |g| g.pending == Pending::Priority(0));
            leave(&mut g, 0, &[("Mountain", 4 - dragons)]);
            assert!(!can(&g, Action::Activate(it, 0)), "{dragons} Dragons");
            leave(&mut g, 0, &[("Mountain", 5 - dragons)]);
            act(&mut g, Action::Activate(it, 0));
            settle(&mut g);
            let made = tokens(&g, 0, "Dragon");
            assert_eq!(made.len(), 1);
            assert_eq!(pt(&g, made[0]), (5, 5));
            assert!(g.keywords(made[0]).has(Keywords::FLYING));
            leave(&mut g, 0, &[("Mountain", 5)]);
            assert!(!can(&g, Action::Activate(it, 0)), "once each turn");
            // Only boast abilities: Mind Stone's {1} is still {1}.
            g.objects[stone.0 as usize].tapped = false;
            leave(&mut g, 0, &[]);
            assert!(!can(&g, Action::Activate(stone, 0)));
        }
    }
}

#[test]
fn locutus_gives_artifact_creatures_assimilation() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let locutus = put(&mut g, 0, "Locutus of Borg");
        let memnite = put(&mut g, 0, "Memnite");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Memnite");
        declare(&mut g, &[(locutus, q), (memnite, q), (bear, q)]);
        to_main2(&mut g, first);
        assert_eq!((life(&g)[0], life(&g)[q]), (43, 34));
        let borg = tokens(&g, 0, "Borg");
        assert_eq!(borg.len(), 2, "Locutus and Memnite, not the Bears");
        assert!(g.types_of(borg[0]).artifact && g.types_of(borg[0]).creature);
        assert_eq!(g.colors_of(borg[0]), [false; 5]);
        assert!(g.def_of(theirs).triggers.is_empty(), "not yours");
        // The tokens have it too; without Locutus nobody has.
        turn_of(&mut g, 3 + n as u32, 0);
        let mut h = g.clone();
        declare(&mut g, &[(borg[0], q)]);
        to_main2(&mut g, first);
        assert_eq!(tokens(&g, 0, "Borg").len(), 3);
        let swords = hand(&mut h, 0, "Swords to Plowshares");
        cast_with(&mut h, swords, pick(vec![obj(locutus)]));
        declare(&mut h, &[(borg[0], q)]);
        to_main2(&mut h, first);
        assert_eq!(tokens(&h, 0, "Borg").len(), 2);
    }
}

#[test]
fn abstruse_archaic_copies_abilities_from_colorless_sources() {
    for n in [2, 4] {
        let mut g = multi(n);
        let archaic = put(&mut g, 0, "Abstruse Archaic");
        let stone = put(&mut g, 0, "Mind Stone");
        let copy = Action::Activate(archaic, 0);
        assert!(!can(&g, copy), "nothing on the stack");
        // A green creature's trigger isn't a target.
        let elf = hand(&mut g, 0, "Elvish Visionary");
        act(&mut g, Action::Cast(elf));
        while zone(&g, elf) == Zone::Stack {
            act(&mut g, Action::PassPriority);
        }
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        assert_eq!(g.items.len(), 1);
        assert!(!can(&g, copy));
        // Mind Stone sacrificed itself for its ability: CR 113.7a, "an ability exists on the stack
        // independently of its source".
        let cards = hand_len(&g, 0);
        act(&mut g, Action::Activate(stone, 0));
        assert_eq!(zone(&g, stone), Zone::Graveyard);
        act(&mut g, copy);
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert_eq!(object_targets(&g), [stone]);
        }
        settle(&mut g);
        assert_eq!(
            hand_len(&g, 0),
            cards + 3,
            "the Stone's twice, the Visionary's once"
        );
        assert!(g.obj(archaic).tapped);
    }
}

#[test]
fn abstruse_archaic_goes_by_the_color_the_source_last_had() {
    // CR 113.7a: "if the source is no longer in the zone it's expected to be in at that time, its last
    // known information is used." Mycosynth Lattice: "All permanents are colorless", as is what's elsewhere.
    for lattice in [true, false] {
        let mut g = multi(2);
        let archaic = put(&mut g, 0, "Abstruse Archaic");
        let all = lattice.then(|| put(&mut g, 0, "Mycosynth Lattice"));
        let elf = hand(&mut g, 0, "Elvish Visionary");
        act(&mut g, Action::Cast(elf));
        while zone(&g, elf) == Zone::Stack {
            act(&mut g, Action::PassPriority);
        }
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        let below = g.items.len();
        assert_eq!(below, 1, "its trigger");
        let answer = |g: &mut Game, name: &str, x: ObjId| {
            let c = hand(g, 0, name);
            act(g, Action::Cast(c));
            while matches!(g.pending, Pending::ChooseTarget(_)) {
                act(g, Action::Target(obj(x)));
            }
            while g.items.len() > below {
                act(g, Action::PassPriority);
            }
            advance(g, |g| g.pending == Pending::Priority(0));
        };
        answer(&mut g, "Lightning Bolt", elf);
        assert_eq!(zone(&g, elf), Zone::Graveyard);
        if let Some(all) = all {
            answer(&mut g, "Disenchant", all);
            assert_eq!(zone(&g, all), Zone::Graveyard);
        }
        assert_eq!(
            g.colors_of(elf),
            [false, false, false, false, true],
            "green again"
        );
        assert_eq!(can(&g, Action::Activate(archaic, 0)), lattice);
    }
}

#[test]
fn careful_cultivation_grows_a_creature_and_channels_a_monk() {
    for n in [2, 4] {
        let mut g = multi(n);
        let memnite = put(&mut g, 0, "Memnite");
        let ring = put(&mut g, 0, "Sol Ring");
        for (host, creature) in [(memnite, true), (ring, false)] {
            let mut g = g.clone();
            let aura = hand(&mut g, 0, "Careful Cultivation");
            let bear = hand(&mut g, 0, "Grizzly Bears");
            cast_with(&mut g, aura, pick(vec![obj(host)]));
            assert_eq!(g.obj(aura).attached_to.map(|a| a.0), Some(host));
            leave(&mut g, 0, &[]);
            g.objects[ring.0 as usize].tapped = creature; // Sol Ring's own mana is colorless
            assert_eq!(can(&g, Action::Cast(bear)), creature, "{{G}}{{G}}");
            if creature {
                assert_eq!(pt(&g, host), (2, 4));
                assert!(g.keywords(host).has(Keywords::REACH));
                act(&mut g, Action::Cast(bear));
                assert!(g.obj(host).tapped);
            }
        }
        let card = hand(&mut g, 0, "Careful Cultivation");
        leave(&mut g, 0, &[("Forest", 2)]);
        g.objects[ring.0 as usize].tapped = true;
        assert!(!can(&g, Action::Cast(card)));
        act(&mut g, Action::Activate(card, 0));
        assert_eq!(zone(&g, card), Zone::Graveyard, "discarded as a cost");
        settle(&mut g);
        let monk = tokens(&g, 0, "Human Monk");
        assert_eq!(monk.len(), 1);
        assert_eq!(pt(&g, monk[0]), (1, 1));
        assert!(g.has_subtype(monk[0], "Human") && g.has_subtype(monk[0], "Monk"));
        g.objects[monk[0].0 as usize].since_turn = 0;
        leave(&mut g, 0, &[]);
        let elf = hand(&mut g, 0, "Llanowar Elves");
        assert!(can(&g, Action::Cast(elf)), "its {{G}}");
    }
}

#[test]
fn games_without_this_lanes_cards_stay_the_same() {
    for n in [2, 4] {
        let play = |on: bool| {
            let mut g = multi(n);
            g.w4r4.on = on;
            take_log();
            let stone = put(&mut g, 0, "Mind Stone");
            let elf = put(&mut g, 0, "Llanowar Elves");
            act(&mut g, Action::Activate(stone, 0));
            settle(&mut g);
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, bolt, pick(vec![obj(elf)]));
            turn_of(&mut g, 4, 1);
            assert_eq!(g.w4r4.on, on, "none of these cards turns it on");
            let hands: Vec<usize> = (0..n).map(|p| hand_len(&g, p)).collect();
            (
                take_log(),
                life(&g),
                hands,
                g.battlefield.clone(),
                g.legal_actions(),
            )
        };
        let (off, on) = (play(false), play(true));
        assert!(!off.0.is_empty());
        assert_eq!(off, on);
    }
}
