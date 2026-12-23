//! Push 4 core, lane fill2. Scripts in src/scripts/w4_c_fill2.rs. Helpers from tests/w4_c_ready4.rs. Rules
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

fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].loyalty = loyalty;
    c
}

/// Seat `q`'s first turn after seat 0's turn 3.
fn turn_after(q: usize) -> u32 {
    3 + q as u32
}

/// `p`'s declaration of attackers on turn `turn`: what's legal.
fn attacks_on(g: &mut Game, turn: u32, p: usize) -> Vec<Action> {
    advance(g, |g| {
        assert!(g.turn <= turn, "seat {p} never declared attackers on turn {turn}");
        g.turn == turn && g.pending == Pending::DeclareAttackers(p)
    });
    g.legal_actions()
}

/// The attacks of `c` in `l`.
fn attack_of(l: &[Action], c: ObjId) -> Option<Action> {
    l.iter().copied().find(|a| match *a {
        Action::Attack(x) | Action::AttackPlayer(x, _) => x == c,
        _ => false,
    })
}

fn can_block(g: &Game, c: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|a| matches!(*a, Action::Block { blocker, .. } if blocker == c))
}

/// Casts a creature named `name` for `p`, answering its triggers with `f`.
fn enters(g: &mut Game, p: usize, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, p, name);
    cast_with(g, c, f);
    assert_eq!(zone(g, c), Zone::Battlefield);
    c
}

/// Gives these answers in order, each as soon as it's legal; the first legal one meanwhile.
fn seq(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut want: std::collections::VecDeque<Action> = want.into();
    move |g: &Game| {
        let l = g.legal_actions();
        match want.front() {
            Some(a) if l.contains(a) => want.pop_front().unwrap(),
            _ => l[0],
        }
    }
}

#[test]
fn every_lane_w4_c_fill2_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_FILL2_SCRIPTED {
        supported(name);
    }
}

#[test]
fn garruk_destroys_makes_a_beast_and_gains_the_toughness() {
    // CR 608.2h: "if it's no longer in that zone, or if the effect has moved it from a public zone to a
    // hidden zone, the effect uses the object's last known information."
    for n in [2, 4] {
        let q = far(n);
        let mut table = multi(n);
        let garruk = walker(&mut table, 0, "Garruk, Apex Predator", 5);
        let theirs = walker(&mut table, q, "Jace Beleren", 3);
        let mine = walker(&mut table, 0, "Ob Nixilis Reignited", 5);
        let angel = put(&mut table, q, "Serra Angel");
        let colossus = put(&mut table, q, "Darksteel Colossus");

        let mut g = table.clone();
        act(&mut g, Action::Loyalty(garruk, 0));
        let offered = object_targets(&g);
        assert!(offered.contains(&theirs) && offered.contains(&mine));
        assert!(!offered.contains(&garruk), "\"another\"");
        assert!(!offered.contains(&angel));
        run(&mut g, pick(vec![obj(theirs)]));
        assert_eq!(zone(&g, theirs), Zone::Graveyard);
        assert_eq!((zone(&g, mine), g.obj(garruk).loyalty), (Zone::Battlefield, 6));

        let mut g = table.clone();
        act(&mut g, Action::Loyalty(garruk, 1));
        settle(&mut g);
        let beast = tokens(&g, 0, "Beast");
        assert_eq!((beast.len(), g.obj(garruk).loyalty), (1, 6));
        assert_eq!(pt(&g, beast[0]), (3, 3));
        assert!(g.keywords(beast[0]).has(Keywords::DEATHTOUCH));
        assert_eq!(g.colors_of(beast[0]), [false, false, true, false, false]);

        // Destroyed or not, you gain its toughness.
        for (x, toughness, to) in [(angel, 4, Zone::Graveyard), (colossus, 11, Zone::Battlefield)] {
            let mut g = table.clone();
            act(&mut g, Action::Loyalty(garruk, 2));
            run(&mut g, pick(vec![obj(x)]));
            assert_eq!((zone(&g, x), g.obj(garruk).loyalty), (to, 2));
            let mut want = vec![40; n];
            want[0] += toughness;
            assert_eq!(life(&g), want);
        }
        assert!(!can(&table, Action::Loyalty(garruk, 3)), "5 loyalty isn't 8");
    }
}

#[test]
fn garruks_emblem_grows_what_attacks_its_owner() {
    // CR 114.2: "The emblem is both owned and controlled by that player."
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let garruk = walker(&mut g, 0, "Garruk, Apex Predator", 8);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let elf = put(&mut g, 0, "Llanowar Elves");
        let other = put(&mut g, 0, "Elvish Mystic");
        let jace = walker(&mut g, q, "Jace Beleren", 3);
        let wall = put(&mut g, q, "Memnite");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        act(&mut g, Action::Loyalty(garruk, 3));
        assert!(!can(&g, Action::Target(Target::Player(0))), "an opponent");
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(zone(&g, garruk), Zone::Graveyard, "the emblem outlasts it");
        assert_eq!(g.emblems.len(), 1);
        assert_eq!(g.emblems[0].0, q);

        // One at its owner, one at their planeswalker and, with four players, one at someone else.
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let at = attack_of(&g.legal_actions(), bear).unwrap();
        act(&mut g, if n == 2 { at } else { Action::AttackPlayer(bear, q) });
        act(&mut g, Action::AttackPlaneswalker(elf, jace));
        if n == 4 {
            act(&mut g, Action::AttackPlayer(other, 3));
        }
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        assert_eq!(pt(&g, bear), (7, 7));
        assert!(g.keywords(bear).has(Keywords::TRAMPLE));
        assert_eq!(pt(&g, elf), (1, 1), "attacks the planeswalker, not the player");
        assert_eq!(pt(&g, other), (1, 1));
        assert!(!g.keywords(elf).has(Keywords::TRAMPLE));
        // Trample: Memnite's 1 toughness stops only 1.
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
        act(
            &mut g,
            Action::Block {
                blocker: wall,
                attacker: bear,
            },
        );
        act(&mut g, Action::FinishBlocks);
        advance(&mut g, |g| g.step == Step::Main2);
        let mut want = vec![40; n];
        want[q] -= 6;
        if n == 4 {
            want[3] -= 1;
        }
        assert_eq!(life(&g), want);
        assert_eq!(g.obj(jace).loyalty, 2);

        // The next turn is seat 1's: over for the Bear; and with four players anyone's creature grows.
        if n == 4 {
            attacks_on(&mut g, 4, 1);
            assert_eq!(pt(&g, bear), (2, 2));
            act(&mut g, Action::AttackPlayer(theirs, q));
            act(&mut g, Action::FinishAttacks);
            settle(&mut g); // seat 2 has no creature left to block with
            assert_eq!(pt(&g, theirs), (7, 7));
        } else {
            // Its owner's own attack isn't at them.
            let l = attacks_on(&mut g, 4, 1);
            assert_eq!(pt(&g, bear), (2, 2));
            act(&mut g, attack_of(&l, theirs).unwrap());
            act(&mut g, Action::FinishAttacks);
            advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
            assert_eq!(pt(&g, theirs), (2, 2));
        }
    }
}

#[test]
fn sizzling_soloist_stops_blocks_and_the_second_time_lures() {
    // CR 508.1d: "requirements (effects that say a creature attacks if able, or that it attacks if some
    // condition is met)".
    for n in [2, 4] {
        let q = far(n);
        for times in 1..=3 {
            let mut g = multi(n);
            let soloist = put(&mut g, 0, "Sizzling Soloist");
            let foes = [
                put(&mut g, q, "Grizzly Bears"),
                put(&mut g, q, "Serra Angel"),
                put(&mut g, q, "Sundial, Dawn Tyrant"),
            ];
            let free = put(&mut g, q, "Ornithopter");
            for &foe in &foes[..times] {
                let memnite = hand(&mut g, 0, "Memnite");
                act(&mut g, Action::Cast(memnite));
                run(&mut g, |g| {
                    assert!(!object_targets(g).contains(&soloist), "an opponent's creature");
                    pick(vec![obj(foe)])(g)
                });
            }
            declare(&mut g, &[(soloist, q)]);
            advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
            for (i, &foe) in foes.iter().enumerate() {
                assert_eq!(can_block(&g, foe), i >= times, "creature {i} after {times}");
            }
            assert!(can_block(&g, free));
            act(&mut g, Action::FinishBlocks);
            // Only the second one has to attack, in its controller's next combat phase only.
            let turn = turn_after(q);
            let l = attacks_on(&mut g, turn, q);
            assert_eq!(l.contains(&Action::FinishAttacks), times < 2, "after {times}");
            if times >= 2 {
                act(&mut g, attack_of(&l, foes[1]).unwrap());
                assert!(can(&g, Action::FinishAttacks), "nothing else has to");
                act(&mut g, Action::FinishAttacks);
                let l = attacks_on(&mut g, turn + n as u32, q);
                assert!(l.contains(&Action::FinishAttacks), "that combat phase only");
            }
        }
    }
}

/// NEEDS BUGS87 (core-w4-bugs87): until it's merged, `Object::resolved_this_turn` stays with the card and
/// this test fails. CR 400.7: "An object that moves from one zone to another becomes a new object with no
/// memory of, or relation to, its previous existence."
#[test]
#[ignore = "needs bugs87"]
fn a_blinked_sizzling_soloist_counts_from_the_start() {
    for n in [2, 4] {
        let q = far(n);
        // Blinked after its ability resolved, or with it still on the stack.
        for waiting in [false, true] {
            let mut g = multi(n);
            let soloist = put(&mut g, 0, "Sizzling Soloist");
            let foes = [
                put(&mut g, q, "Grizzly Bears"),
                put(&mut g, q, "Serra Angel"),
                put(&mut g, q, "Sundial, Dawn Tyrant"),
            ];
            let memnite = hand(&mut g, 0, "Memnite");
            act(&mut g, Action::Cast(memnite));
            while g.pending != Pending::ChooseTarget(0) {
                act(&mut g, Action::PassPriority);
            }
            act(&mut g, Action::Target(obj(foes[0])));
            if !waiting {
                settle(&mut g);
            }
            assert_eq!(g.items.len(), usize::from(waiting));
            let zcc = g.obj(soloist).zcc;
            let shift = hand(&mut g, 0, "Cloudshift");
            act(&mut g, Action::Cast(shift));
            act(&mut g, Action::Target(obj(soloist)));
            settle(&mut g);
            assert_eq!(zone(&g, soloist), Zone::Battlefield);
            assert_ne!(g.obj(soloist).zcc, zcc, "a new object");
            // The new Soloist's first time: nothing has to attack.
            enters(&mut g, 0, "Memnite", pick(vec![obj(foes[1])]));
            let turn = turn_after(q);
            let l = attacks_on(&mut g.clone(), turn, q);
            assert!(
                l.contains(&Action::FinishAttacks),
                "{n} seats, {waiting}: the first time"
            );
            // Its second time.
            enters(&mut g, 0, "Memnite", pick(vec![obj(foes[2])]));
            let l = attacks_on(&mut g, turn, q);
            assert!(
                !l.contains(&Action::FinishAttacks),
                "{n} seats, {waiting}: the second"
            );
            act(&mut g, attack_of(&l, foes[2]).unwrap());
            assert!(can(&g, Action::FinishAttacks), "only that creature has to");
        }
    }
}

#[test]
fn prison_term_locks_a_creature_and_may_move() {
    // CR 303.4j: "If an effect attempts to attach an Aura on the battlefield to an object or player it
    // can't legally enchant, the Aura doesn't move."
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let elf = put(&mut g, q, "Llanowar Elves");
        let guard = put(&mut g, q, "Grizzly Bears");
        let mine = put(&mut g, 0, "Sundial, Dawn Tyrant");
        let term = hand(&mut g, 0, "Prison Term");
        cast_with(&mut g, term, pick(vec![obj(elf)]));
        let host = |g: &Game| g.obj(term).attached_to.map(|a| a.0);
        assert_eq!(host(&g), Some(elf));
        // Your own creature entering changes nothing.
        enters(&mut g, 0, "Memnite", |g| panic!("asked {:?}", g.decision));
        declare(&mut g, &[(mine, q)]);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
        assert!(can_block(&g, guard) && !can_block(&g, elf));
        act(&mut g, Action::FinishBlocks);

        turn_of(&mut g, turn_after(q), q);
        let mystic = |g: &Game| {
            // Only the Elves' mana could pay for it.
            let mut g = g.clone();
            let c = hand(&mut g, q, "Elvish Mystic");
            leave(&mut g, q, &[]);
            can(&g, Action::Cast(c))
        };
        assert!(!mystic(&g), "a mana ability is an activated ability");
        // Its controller is asked, and may say no.
        let asked = |g: &Game, yes: bool| {
            assert_eq!(g.pending, Pending::Decide(0), "the Aura's controller chooses");
            if yes {
                Action::Yes
            } else {
                Action::No
            }
        };
        let mut h = g.clone();
        enters(&mut h, q, "Grizzly Bears", |g| asked(g, false));
        assert_eq!(host(&h), Some(elf));
        // Yes: it moves, and the Elves are free.
        let mut h = g.clone();
        let bear = enters(&mut h, q, "Grizzly Bears", |g| asked(g, true));
        assert_eq!(host(&h), Some(bear));
        assert_eq!(h.obj(bear).controller, q);
        assert!(mystic(&h));
        let l = attacks_on(&mut h, turn_after(q), q);
        assert!(attack_of(&l, elf).is_some() && attack_of(&l, guard).is_some());
        let mut later = h.clone();
        act(&mut later, Action::FinishAttacks);
        let l = attacks_on(&mut later, turn_after(q) + n as u32, q);
        assert!(attack_of(&l, elf).is_some() && attack_of(&l, bear).is_none());
        // It doesn't target: shroud is no help.
        let mut h = g.clone();
        let shrouded = enters(&mut h, q, "Argothian Enchantress", |g| asked(g, true));
        assert_eq!(host(&h), Some(shrouded));
        // Protection from white: it stays where it is.
        let mut h = g.clone();
        enters(&mut h, q, "Animar, Soul of Elements", |g| asked(g, true));
        assert_eq!((host(&h), zone(&h, term)), (Some(elf), Zone::Battlefield));
        assert!(!mystic(&h));
    }
}

#[test]
fn prison_term_destroyed_before_its_trigger_resolves_moves_nowhere() {
    // CR 400.7: "An object that moves from one zone to another becomes a new object".
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let elf = put(&mut g, q, "Llanowar Elves");
        let term = hand(&mut g, 0, "Prison Term");
        cast_with(&mut g, term, pick(vec![obj(elf)]));
        assert_eq!(g.obj(term).attached_to.map(|a| a.0), Some(elf));
        turn_of(&mut g, turn_after(q), q);
        let bear = hand(&mut g, q, "Grizzly Bears");
        act(&mut g, Action::Cast(bear));
        advance(&mut g, |g| {
            zone(g, bear) == Zone::Battlefield && g.pending == Pending::Priority(q)
        });
        let waiting = |g: &Game| g.items.iter().map(|i| i.source).collect::<Vec<_>>();
        assert_eq!(waiting(&g), vec![term], "its trigger is on the stack");
        let gone = hand(&mut g, q, "Disenchant");
        act(&mut g, Action::Cast(gone));
        while matches!(g.pending, Pending::ChooseTarget(_)) {
            let a = pick(vec![obj(term)])(&g);
            act(&mut g, a);
        }
        advance(&mut g, |g| zone(g, term) == Zone::Graveyard);
        assert_eq!(waiting(&g), vec![term], "and stays there without it (CR 113.7a)");
        run(&mut g, yes_or_first);
        assert_eq!(zone(&g, term), Zone::Graveyard);
        assert_eq!(g.obj(term).attached_to, None);
        assert_eq!(zone(&g, bear), Zone::Battlefield);
        let l = attacks_on(&mut g, turn_after(q), q);
        assert!(attack_of(&l, elf).is_some(), "nothing holds the Elves");
        let l = attacks_on(&mut g, turn_after(q) + n as u32, q);
        assert!(attack_of(&l, elf).is_some() && attack_of(&l, bear).is_some());
    }
}

#[test]
fn keskit_sacrifices_three_others_and_keeps_two_of_three() {
    for n in [2, 4] {
        let mut g = multi(n);
        let keskit = put(&mut g, 0, "Keskit, the Flesh Sculptor");
        let fodder = [put(&mut g, 0, "Mind Stone"), put(&mut g, 0, "Grizzly Bears")];
        put(&mut g, 1, "Sol Ring");
        let offers = |g: &Game| -> Vec<ObjId> {
            g.legal_actions()
                .into_iter()
                .filter_map(|a| match a {
                    Action::ActivateWith(x, 0, c) if x == keskit => Some(c),
                    _ => None,
                })
                .collect()
        };
        assert!(offers(&g).is_empty(), "two others aren't three");
        assert!(!can(&g, Action::Activate(keskit, 0)));
        let third = put(&mut g, 0, "Memnite");
        let mut all = offers(&g);
        all.sort_by_key(|x| x.0);
        assert_eq!(all, [fodder[0], fodder[1], third], "\"other\", and only your own");
        let top: Vec<ObjId> = g.players[0].library.iter().rev().take(4).copied().collect();
        let cards = hand_len(&g, 0);
        act(&mut g, Action::ActivateWith(keskit, 0, fodder[0]));
        let answers = [fodder[1], third, top[2], top[0]].map(Action::Pick);
        run(&mut g, seq(answers.to_vec()));
        assert!(g.obj(keskit).tapped);
        for x in [fodder[0], fodder[1], third, top[1]] {
            assert_eq!(zone(&g, x), Zone::Graveyard);
        }
        assert_eq!((zone(&g, top[0]), zone(&g, top[2])), (Zone::Hand, Zone::Hand));
        assert_eq!((zone(&g, top[3]), hand_len(&g, 0)), (Zone::Library, cards + 2));
    }
}

#[test]
fn staggering_insight_draws_for_the_creatures_controller() {
    // CR 109.5: "The words "you" and "your" on an object refer to the object's controller".
    for n in [2, 4] {
        let q = far(n);
        for owner in [0, q] {
            let mut g = multi(n);
            let bear = put(&mut g, owner, "Grizzly Bears");
            let aura = hand(&mut g, 0, "Staggering Insight");
            cast_with(&mut g, aura, pick(vec![obj(bear)]));
            assert_eq!(pt(&g, bear), (3, 3));
            assert!(g.keywords(bear).has(Keywords::LIFELINK));
            let victim = if owner == 0 { q } else { 0 };
            attacks_on(&mut g, turn_after(owner), owner);
            let cards: Vec<usize> = (0..n).map(|p| hand_len(&g, p)).collect();
            declare(&mut g, &[(bear, victim)]);
            to_main2(&mut g, first);
            let (mut want, mut hands) = (vec![40; n], cards);
            want[victim] -= 3;
            want[owner] += 3;
            hands[owner] += 1;
            assert_eq!(life(&g), want);
            assert_eq!((0..n).map(|p| hand_len(&g, p)).collect::<Vec<_>>(), hands);
        }
    }
}

#[test]
fn consuming_vapors_gains_the_toughness_and_rebounds() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bear = put(&mut g, q, "Grizzly Bears");
        let angel = put(&mut g, q, "Serra Angel");
        let mine = put(&mut g, 0, "Sundial, Dawn Tyrant");
        let vapors = hand(&mut g, 0, "Consuming Vapors");
        act(&mut g, Action::Cast(vapors));
        assert!(can(&g, Action::Target(Target::Player(0))), "\"target player\"");
        let answer = |c: ObjId| {
            move |g: &Game| {
                if can(g, Action::Pick(c)) {
                    assert_eq!(g.pending, Pending::Decide(q), "their choice");
                    return Action::Pick(c);
                }
                pick(vec![Target::Player(q)])(g)
            }
        };
        run(&mut g, answer(angel));
        assert_eq!(
            (zone(&g, angel), zone(&g, bear)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        let mut want = vec![40; n];
        want[0] += 4;
        assert_eq!(life(&g), want);
        assert_eq!(zone(&g, vapors), Zone::Exile, "rebound");
        // Your next upkeep: cast it again, free; then it's gone.
        advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
        assert_eq!((g.turn, g.step), (3 + n as u32, Step::Upkeep));
        act(&mut g, Action::Cast(vapors));
        run(&mut g, answer(bear));
        want[0] += 2;
        assert_eq!(
            (zone(&g, bear), zone(&g, mine)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!(life(&g), want);
        assert_eq!(zone(&g, vapors), Zone::Graveyard);

        // Nothing to sacrifice, nothing gained.
        let mut g = multi(n);
        let vapors = hand(&mut g, 0, "Consuming Vapors");
        cast_with(&mut g, vapors, pick(vec![Target::Player(q)]));
        assert_eq!(life(&g), vec![40; n]);
    }
}

#[test]
fn a_copy_of_consuming_vapors_leaves_the_original_to_rebound() {
    // CR 702.88a: rebound is for a spell "cast from your hand"; a copy isn't cast. CR 707.10.
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bear = put(&mut g, q, "Grizzly Bears");
        let angel = put(&mut g, q, "Serra Angel");
        let vapors = hand(&mut g, 0, "Consuming Vapors");
        let answer = |g: &Game| {
            let picks = [Action::Pick(angel), Action::Pick(bear)];
            picks
                .into_iter()
                .find(|&a| can(g, a))
                .unwrap_or_else(|| pick(vec![Target::Player(q), obj(vapors)])(g))
        };
        let on_stack = |g: &mut Game, c: ObjId| {
            act(g, Action::Cast(c));
            while !matches!(g.pending, Pending::Priority(_)) {
                let a = answer(g);
                act(g, a);
            }
        };
        on_stack(&mut g, vapors);
        let reverberate = hand(&mut g, 0, "Reverberate");
        on_stack(&mut g, reverberate);
        let zcc = g.obj(vapors).zcc;
        let left = |g: &Game| g.items.iter().filter(|i| i.source == vapors).count();

        // Reverberate, then the copy: the Angel goes, and the spell itself still waits.
        let mut most = 0;
        let mut guard = 0;
        while zone(&g, angel) == Zone::Battlefield || !matches!(g.pending, Pending::Priority(_)) {
            guard += 1;
            assert!(guard < 100, "stuck at {:?} {:?}", g.pending, g.decision);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => answer(&g),
            };
            act(&mut g, a);
            most = most.max(left(&g));
        }
        assert_eq!((most, left(&g)), (2, 1), "the copy came and went");
        assert_eq!((zone(&g, vapors), g.obj(vapors).zcc), (Zone::Stack, zcc));
        assert_eq!((life(&g)[0], zone(&g, bear)), (44, Zone::Battlefield));

        // Its own resolution exiles it, once.
        run(&mut g, answer);
        assert_eq!((life(&g)[0], zone(&g, bear)), (46, Zone::Graveyard));
        assert_eq!((zone(&g, vapors), g.obj(vapors).zcc), (Zone::Exile, zcc + 1));
        advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
        assert_eq!((g.turn, g.step), (3 + n as u32, Step::Upkeep));
        assert!(can(&g, Action::Cast(vapors)));
        // Once: declined, it isn't offered again.
        act(&mut g, Action::PassPriority);
        advance(&mut g, |g| {
            assert!(!matches!(g.pending, Pending::FreeCast(_)));
            (g.turn, g.step) == (3 + n as u32, Step::Main1)
        });
        assert_eq!(zone(&g, vapors), Zone::Exile);
    }
}

#[test]
fn warmonger_hellkite_makes_everyone_attack_and_pumps_attackers() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let dragon = put(&mut g, 0, "Warmonger Hellkite");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Sundial, Dawn Tyrant");
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        for c in [dragon, bear] {
            let l = g.legal_actions();
            assert!(!l.contains(&Action::FinishAttacks), "both have to attack");
            let a = if n == 2 {
                attack_of(&l, c).unwrap()
            } else {
                Action::AttackPlayer(c, q)
            };
            act(&mut g, a);
        }
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        act(&mut g, Action::Activate(dragon, 0));
        settle(&mut g);
        assert_eq!(
            (pt(&g, dragon), pt(&g, bear), pt(&g, theirs)),
            ((6, 5), (3, 2), (3, 3))
        );
        to_main2(&mut g, first);
        let mut want = vec![40; n];
        want[q] -= 9;
        assert_eq!(life(&g), want);
        // An opponent's creature on their turn too, and not once the Dragon is gone.
        for gone in [false, true] {
            let mut h = g.clone();
            if gone {
                let swords = hand(&mut h, 0, "Swords to Plowshares");
                cast_with(&mut h, swords, pick(vec![obj(dragon)]));
                assert_eq!(zone(&h, dragon), Zone::Exile);
            }
            let l = attacks_on(&mut h, turn_after(q), q);
            assert_eq!(pt(&h, bear), (2, 2), "until end of turn");
            assert!(attack_of(&l, theirs).is_some());
            assert_eq!(l.contains(&Action::FinishAttacks), gone);
        }
    }
}

/// The attack hook looks at every emblem: another planeswalker's isn't changed by it, nor by Garruk's own
/// emblem in the hands of a player who isn't attacked.
#[test]
fn games_without_this_lanes_cards_stay_the_same() {
    for n in [2, 4] {
        let play = |garruks: bool| {
            let mut g = multi(n);
            let q = far(n);
            let nixilis = walker(&mut g, 0, "Ob Nixilis Reignited", 8);
            act(&mut g, Action::Loyalty(nixilis, 2));
            run(&mut g, pick(vec![Target::Player(q)]));
            if garruks {
                let garruk = g.add_card(0, cid("Garruk, Apex Predator"), Zone::Exile);
                let kind = bolt_core::effect::EmblemKind::Triggered {
                    when: bolt_core::effect::When::W4cRestrictCreatureAttacksYou(i32::MIN),
                    trigger: 0,
                };
                g.emblems.push((0, kind, garruk));
            }
            take_log();
            let bear = put(&mut g, 0, "Grizzly Bears");
            declare(&mut g, &[(bear, q)]);
            to_main2(&mut g, first);
            turn_of(&mut g, turn_after(q), q);
            let hands: Vec<usize> = (0..n).map(|p| hand_len(&g, p)).collect();
            let events = take_log();
            (
                events.len(),
                life(&g),
                hands,
                pt(&g, bear),
                g.legal_actions().len(),
            )
        };
        let (without, with) = (play(false), play(true));
        assert!(without.0 > 0);
        assert!(without.1[far(n)] <= 36, "2 from the Bear, 2 from each draw");
        assert_eq!(without, with);
    }
}
