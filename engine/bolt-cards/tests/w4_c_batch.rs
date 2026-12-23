//! Cards push 4, core lane batch. Scripts in src/scripts/w4_c_batch.rs. Helpers from handoff/push4/test_helpers.rs.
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

#[test]
fn every_lane_w4_c_batch_card_is_supported() {
    // Parked:
    // Gollum, Obsessed Stalker: [needs:other] skulk; "each opponent dealt combat damage this game by a creature named ..." is built (W4cBatchEffect::HitThisGameLoseLifeYouGained)
    // Tidus, Yuna's Guardian: [needs:counters] moving a counter of any kind, keyword counters too; "only once each turn" is built (W4cBatchEffect::MayOnceEachTurn)
    // Ellivere of the Wild Court: [needs:token=Virtuous Role] the enchanted-creatures trigger is built (W4cBatchGroup::enchanted)
    for &name in bolt_cards::scripts::W4_C_BATCH_SCRIPTED {
        supported(name);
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

fn attack(g: &mut Game, attacks: &[(ObjId, usize)], f: impl FnMut(&Game) -> Action) {
    declare(g, attacks);
    to_main2(g, f);
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

/// Seat `p`'s commander, onto the battlefield under its control.
fn command(g: &mut Game, p: usize) -> ObjId {
    let c = g.commanders[p].expect("a commander");
    g.command.retain(|&x| x != c);
    let o = &mut g.objects[c.0 as usize];
    (o.zone, o.since_turn) = (Zone::Battlefield, 0);
    g.battlefield.push(c);
    c
}

#[test]
fn malcolm_makes_a_treasure_for_each_opponent_dealt_damage() {
    let mut g = multi(4);
    let malcolm = put(&mut g, 0, "Malcolm, Keen-Eyed Navigator");
    let goblin = put(&mut g, 0, "Swab Goblin");
    let second = put(&mut g, 0, "Swab Goblin");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(
        &mut g,
        &[(malcolm, 2), (goblin, 2), (second, 3), (bear, 1)],
        first,
    );
    assert_eq!(life(&g), [40, 38, 36, 38]);
    assert_eq!(
        tokens(&g, 0, "Treasure").len(),
        2,
        "seats 2 and 3; the Bears aren't Pirates"
    );
    // Two seats: one.
    let mut g = game2();
    let malcolm = put(&mut g, 0, "Malcolm, Keen-Eyed Navigator");
    attack(&mut g, &[(malcolm, 1)], first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn prosperous_thief_makes_a_treasure_for_each_player_hit() {
    let mut g = multi(4);
    put(&mut g, 0, "Prosperous Thief");
    let rogue = put(&mut g, 0, "Slither Blade");
    let ninja = put(&mut g, 0, "Fang of Shigeki");
    let other = put(&mut g, 0, "Slither Blade");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(rogue, 2), (ninja, 2), (other, 3), (bear, 1)], first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
    assert!(tokens(&g, 1, "Treasure").is_empty() && tokens(&g, 2, "Treasure").is_empty());
}

#[test]
fn prosperous_thief_comes_in_by_ninjutsu() {
    // Two seats: whom the Ninja attacks with more is the engine's shared ninjutsu piece (CR 702.49c).
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let thief = hand(&mut g, 0, "Prosperous Thief");
    declare(&mut g, &[(bear, 1)]);
    advance(&mut g, |g| {
        g.legal_actions().contains(&Action::ActivateWith(thief, 0, bear))
    });
    act(&mut g, Action::ActivateWith(thief, 0, bear));
    assert_eq!(g.obj(bear).zone, Zone::Hand);
    to_main2(&mut g, first);
    assert_eq!(life(&g), [40, 37]);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn tamiyo_stuns_the_creatures_that_hit_you_while_monarch() {
    let mut g = multi(4);
    turn_of(&mut g, 5, 2);
    let tamiyo = hand(&mut g, 2, "Tamiyo, Upriser Crowned");
    cast_with(&mut g, tamiyo, first);
    assert_eq!(g.monarch.map(|m| m.0), Some(2));
    let vigil = put(&mut g, 0, "Serra Angel"); // vigilance: still untapped as it deals damage
    let bear = put(&mut g, 0, "Grizzly Bears");
    let away = put(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 7, 0);
    attack(&mut g, &[(vigil, 2), (bear, 2), (away, 3)], first);
    assert_eq!(life(&g), [40, 40, 34, 38]);
    // The monarch was seat 2 as the damage was dealt; seat 0 is now.
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    assert!(g.obj(vigil).tapped);
    let stun = [vigil, bear, away].map(|c| g.obj(c).stun);
    assert_eq!(stun, [1, 1, 0], "the one that hit seat 3 isn't stunned");
    // Seat 2 isn't the monarch now: nothing on seat 0's next turn.
    turn_of(&mut g, 11, 0);
    attack(&mut g, &[(away, 2)], first);
    assert_eq!(g.obj(away).stun, 0);
}

#[test]
fn hordewing_skaab_loots_once_for_the_opponents_hit() {
    let mut g = multi(4);
    let skaab = put(&mut g, 0, "Hordewing Skaab");
    let ghoul = put(&mut g, 0, "Diregraf Ghoul");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(ghoul).has(Keywords::FLYING));
    assert!(g.keywords(skaab).has(Keywords::FLYING), "printed");
    assert!(!g.keywords(bear).has(Keywords::FLYING));
    let (before, yard) = (hands(&g), g.players[0].graveyard.len());
    let mut asked = 0;
    declare(&mut g, &[(skaab, 2), (ghoul, 3), (bear, 1)]);
    to_main2(&mut g, |g| {
        asked += usize::from(g.legal_actions().contains(&Action::Yes));
        yes_or_first(g)
    });
    assert_eq!(asked, 1, "one trigger for both opponents");
    assert_eq!(hands(&g), before, "draws two, discards two");
    assert_eq!(g.players[0].graveyard.len(), yard + 2);
    // Declined: nothing drawn or discarded.
    let mut g = multi(4);
    let skaab = put(&mut g, 0, "Hordewing Skaab");
    let library = g.players[0].library.len();
    attack(&mut g, &[(skaab, 2)], no_or_first);
    assert_eq!(g.players[0].library.len(), library);
    assert!(g.players[0].graveyard.is_empty());
}

#[test]
fn keeper_of_fables_draws_for_each_player_hit_by_a_nonhuman() {
    let mut g = multi(4);
    let keeper = put(&mut g, 0, "Keeper of Fables");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let third = put(&mut g, 0, "Grizzly Bears");
    let human = put(&mut g, 0, "Azusa, Lost but Seeking");
    let before = hands(&g)[0];
    attack(&mut g, &[(keeper, 2), (bear, 2), (third, 3), (human, 1)], first);
    assert_eq!(life(&g), [40, 39, 34, 38]);
    assert_eq!(hands(&g)[0], before + 2);
}

#[test]
fn parapet_thrasher_chooses_a_new_mode_for_each_opponent_hit() {
    let mut g = multi(4);
    let thrasher = put(&mut g, 0, "Parapet Thrasher");
    let dragon = put(&mut g, 0, "Chardalyn Dragon");
    let third = put(&mut g, 0, "Chardalyn Dragon");
    let rings: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Sol Ring")).collect();
    let library = g.players[0].library.len();
    declare(&mut g, &[(thrasher, 1), (dragon, 2), (third, 3)]);
    let mut modes: Vec<Vec<Action>> = Vec::new();
    let mut offered: Vec<ObjId> = Vec::new();
    to_main2(&mut g, |g| {
        let l = g.legal_actions();
        if l.iter().any(|a| matches!(a, Action::Mode(_))) {
            modes.push(
                l.iter()
                    .copied()
                    .filter(|a| matches!(a, Action::Mode(_)))
                    .collect(),
            );
        }
        offered.extend(object_targets(g));
        l[0]
    });
    // The first trigger may take any mode, each later one only what's left.
    assert_eq!(modes[0], [Action::Mode(0), Action::Mode(1), Action::Mode(2)]);
    assert!(
        modes[1..].iter().all(|m| !m.contains(&Action::Mode(0))),
        "{modes:?}"
    );
    // Seat 1 was hit first: only its artifact could be chosen.
    assert_eq!(offered, [rings[1]]);
    assert_eq!(g.obj(rings[1]).zone, Zone::Graveyard);
    // The second trigger, about seat 2: 4 to seats 1 and 3.
    assert_eq!(life(&g), [40, 36 - 4, 36, 36 - 4]);
    // The third: the top card is exiled, and may be played this turn.
    assert_eq!(g.players[0].library.len(), library - 1);
    let top = *g.exile.last().expect("an exiled card");
    assert!(g.legal_actions().contains(&Action::PlayLand(top)));
}

#[test]
fn brood_sliver_asks_each_slivers_controller() {
    // Seat 2 controls Brood Sliver; seat 0's Slivers hit seats 2 and 3.
    let mut g = multi(4);
    put(&mut g, 2, "Brood Sliver");
    let a = put(&mut g, 0, "Galerider Sliver");
    let b = put(&mut g, 0, "Galerider Sliver");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let mut asked = Vec::new();
    declare(&mut g, &[(a, 2), (b, 3), (bear, 3)]);
    to_main2(&mut g, |g| {
        if g.legal_actions().contains(&Action::Yes) {
            asked.push(g.pending);
        }
        // The first Sliver's controller says yes, then no.
        if asked.len() == 2 {
            no_or_first(g)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(asked, [Pending::Decide(0), Pending::Decide(0)]);
    assert_eq!(tokens(&g, 0, "Sliver").len(), 1);
    assert!(tokens(&g, 2, "Sliver").is_empty());
}

#[test]
fn synapse_sliver_lets_each_slivers_controller_draw() {
    let mut g = multi(4);
    put(&mut g, 2, "Synapse Sliver");
    let a = put(&mut g, 0, "Galerider Sliver");
    let b = put(&mut g, 0, "Galerider Sliver");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let before = hands(&g);
    attack(&mut g, &[(a, 2), (b, 3), (bear, 3)], yes_or_first);
    assert_eq!(hands(&g), [before[0] + 2, before[1], before[2], before[3]]);
}

#[test]
fn jocasta_grows_for_your_commanders_damage() {
    let mut g = multi(4);
    let jocasta = put(&mut g, 0, "Jocasta, Automaton Avenger");
    let mine = command(&mut g, 0);
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(mine, 2), (bear, 3), (jocasta, 3)], first);
    assert_eq!(g.obj(jocasta).counters, 1, "only the commander's damage counts");
}

#[test]
fn jocasta_returns_attacking_with_your_commander() {
    for (yes, target) in [(true, 2), (true, 3), (false, 2)] {
        let mut g = multi(4);
        let jocasta = graveyard(&mut g, 0, "Jocasta, Automaton Avenger");
        let theirs = graveyard(&mut g, 2, "Jocasta, Automaton Avenger");
        let mine = command(&mut g, 0);
        let power = g.power(mine);
        declare(&mut g, &[(mine, 2)]);
        to_main2(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::ChoosePlayer(target)) {
                assert_eq!(l, [1, 2, 3].map(Action::ChoosePlayer), "CR 508.4");
                return Action::ChoosePlayer(target);
            }
            if yes {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "seat 2 didn't attack");
        let mut want = vec![40, 40, 40 - power, 40];
        if yes {
            want[target] -= 2;
            assert!(g.obj(jocasta).tapped);
            // It was there as the commander dealt damage, so that trigger happened too.
            assert_eq!(g.obj(jocasta).counters, 1);
        } else {
            assert_eq!(g.obj(jocasta).zone, Zone::Graveyard);
        }
        assert_eq!(life(&g), want);
    }
    // Attacking without the commander: nothing.
    let mut g = multi(4);
    let jocasta = graveyard(&mut g, 0, "Jocasta, Automaton Avenger");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(bear, 2)], yes_or_first);
    assert_eq!(g.obj(jocasta).zone, Zone::Graveyard);
}

#[test]
fn mindblade_render_draws_once_for_any_warriors_damage() {
    let mut g = multi(4);
    let render = put(&mut g, 0, "Mindblade Render");
    let elf = put(&mut g, 0, "Elvish Warrior");
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 2, "Mindblade Render"); // seat 0's Warrior hits seat 2's opponent, seat 3
    let before = hands(&g);
    attack(&mut g, &[(render, 2), (elf, 3), (bear, 1)], first);
    assert_eq!(hands(&g), [before[0] + 1, before[1], before[2] + 1, before[3]]);
    assert_eq!(life(&g), [39, 38, 40 - 1 - 1, 38]);
    // No Warrior dealt any of it.
    let mut g = multi(4);
    put(&mut g, 0, "Mindblade Render");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let before = hands(&g);
    attack(&mut g, &[(bear, 2)], first);
    assert_eq!(hands(&g), before);
}

#[test]
fn haliya_puts_counters_and_draws_for_each_player_hit() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let plain = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let haliya = hand(&mut g, 0, "Haliya, Ascendant Cadet");
    cast_with(&mut g, haliya, |g| {
        assert!(!object_targets(g).contains(&theirs), "a creature you control");
        Action::Target(Target::Object(bear))
    });
    assert_eq!(g.obj(bear).counters, 1);
    turn_of(&mut g, 7, 0);
    let before = hands(&g)[0];
    declare(&mut g, &[(haliya, 1), (bear, 3), (plain, 1)]);
    to_main2(&mut g, pick(vec![Target::Object(haliya)]));
    assert_eq!(g.obj(haliya).counters, 1);
    assert_eq!(life(&g), [40, 40 - 4 - 2, 40, 37]);
    assert_eq!(hands(&g)[0], before + 2);
    // Only the plain Bears hit seat 3: no card.
    let mut g = multi(4);
    put(&mut g, 0, "Haliya, Ascendant Cadet");
    let plain = put(&mut g, 0, "Grizzly Bears");
    let before = hands(&g)[0];
    attack(&mut g, &[(plain, 2)], first);
    assert_eq!(hands(&g)[0], before);
}

#[test]
fn anowon_mills_each_player_for_the_rogues_damage() {
    let mut g = multi(4);
    let anowon = put(&mut g, 0, "Anowon, the Ruin Thief");
    let blade = put(&mut g, 0, "Slither Blade");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(blade), g.power(anowon)), (2, 2));
    // Seat 2's top two cards are creatures; seat 3's aren't.
    for _ in 0..2 {
        g.add_card(2, cid("Grizzly Bears"), Zone::Library);
    }
    let before = hands(&g);
    let library: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    attack(&mut g, &[(blade, 2), (bear, 2), (anowon, 3)], first);
    assert_eq!(life(&g), [40, 40, 36, 38]);
    // Two each: the Bears' damage to seat 2 mills nothing.
    assert_eq!(g.players[2].library.len(), library[2] - 2);
    assert_eq!(g.players[3].library.len(), library[3] - 2);
    assert_eq!(
        hands(&g)[0],
        before[0] + 1,
        "one card, for seat 2's two creatures"
    );
}

#[test]
fn blitzball_needs_a_legendary_creatures_damage() {
    let mut g = multi(4);
    let ball = put(&mut g, 0, "Blitzball");
    let far = put(&mut g, 2, "Blitzball");
    let legend = put(&mut g, 0, "Kalakscion, Hunger Tyrant");
    let second = put(&mut g, 0, "Azusa, Lost but Seeking");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let can = |g: &Game, p: usize, b: ObjId| {
        g.pending == Pending::Priority(p)
            && g.legal_actions()
                .iter()
                .any(|a| matches!(*a, Action::Activate(c, _) if c == b))
    };
    let mut plain = g.clone();
    attack(&mut plain, &[(bear, 2)], first);
    assert!(!can(&plain, 0, ball), "Bears aren't legendary");
    assert!(!can(&g, 0, ball));
    attack(&mut g, &[(legend, 2), (second, 3)], first);
    assert!(can(&g, 0, ball));
    let before = hands(&g)[0];
    // Seat 2's Blitzball too: its opponent seat 3 was hit.
    let mut other = g.clone();
    advance(&mut other, |g| g.pending == Pending::Priority(2));
    assert!(can(&other, 2, far));
    let shot = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(c, _) if c == ball))
        .unwrap();
    act(&mut g, shot);
    assert_eq!(g.obj(ball).zone, Zone::Graveyard);
    settle(&mut g);
    assert_eq!(hands(&g)[0], before + 2);
}

// ---- Each hook of the lane in the engine leaves existing cards as they were ----

/// Plays `play` in an `n`-seat game twice: with this lane's gate shut, as in any game without its
/// cards, and open, as when one is somewhere in the game. The events, what's on offer, life totals,
/// hands and battlefield must be the same; returns the game for the test's own numbers.
fn same_either_way(n: usize, play: impl Fn(&mut Game)) -> Game {
    let game = |open: bool| {
        let mut g = multi(n);
        g.w4cbatch.on = open;
        take_log();
        play(&mut g);
        let log = take_log();
        assert_eq!(g.w4cbatch.on, open, "none of the lane's cards is in the game");
        (g, log)
    };
    let ((shut, events), (open, open_events)) = (game(false), game(true));
    assert!(!events.is_empty());
    assert_eq!(events, open_events);
    assert_eq!(shut.legal_actions(), open.legal_actions());
    assert_eq!((life(&shut), hands(&shut)), (life(&open), hands(&open)));
    assert_eq!(shut.battlefield, open.battlefield);
    shut
}

#[test]
fn hook_note_def_only_the_lanes_cards_open_the_gate() {
    let mut g = multi(4);
    for name in [
        "Coastal Piracy",
        "Adeline, Resplendent Cathar",
        "Guttersnipe",
        "Merfolk Looter",
        "Broodcaller Scourge",
        "Sol Ring",
    ] {
        put(&mut g, 0, name);
        assert!(!g.w4cbatch.on && g.w4cbatch.tracked.is_empty(), "{name}");
    }
    for &name in bolt_cards::scripts::W4_C_BATCH_SCRIPTED {
        let mut g = g.clone();
        graveyard(&mut g, 3, name);
        assert!(g.w4cbatch.on, "{name}");
        assert_eq!(
            g.w4cbatch.tracked.len(),
            usize::from(name == "Blitzball"),
            "{name}"
        );
    }
}

#[test]
fn hook_attackers_declared_adeline_is_unchanged() {
    for n in [2, 4] {
        let g = same_either_way(n, |g| {
            let adeline = put(g, 0, "Adeline, Resplendent Cathar");
            attack(g, &[(adeline, n - 1)], first);
        });
        assert_eq!(tokens(&g, 0, "Human").len(), n - 1, "one for each opponent");
    }
}

#[test]
fn hooks_around_combat_damage_coastal_piracy_is_unchanged() {
    // The hook before the damage reads counters, the one after it reads the damage events: a creature
    // with a +1/+1 counter, one that dies to its blocker, and two players hit.
    for n in [2, 4] {
        let g = same_either_way(n, |g| {
            put(g, 0, "Coastal Piracy");
            let grown = put(g, 0, "Grizzly Bears");
            g.objects[grown.0 as usize].counters = 1;
            let (far, last) = if n == 2 { (1, 1) } else { (2, 3) };
            let bear = put(g, 0, "Grizzly Bears");
            let blocked = put(g, 0, "Grizzly Bears");
            let wall = put(g, last, "Ordinary Bear");
            declare(g, &[(grown, far), (bear, last), (blocked, last)]);
            advance(g, |g| {
                g.legal_actions().contains(&Action::Block {
                    blocker: wall,
                    attacker: blocked,
                })
            });
            act(
                g,
                Action::Block {
                    blocker: wall,
                    attacker: blocked,
                },
            );
            to_main2(g, yes_or_first);
            assert_eq!(g.obj(blocked).zone, Zone::Graveyard);
        });
        let want = if n == 2 {
            vec![40, 35]
        } else {
            vec![40, 40, 37, 38]
        };
        assert_eq!(life(&g), want);
        assert_eq!(
            hands(&g)[0],
            hands(&multi(n))[0] + 2,
            "a card for each creature that hit"
        );
    }
}

#[test]
fn hook_noncombat_damage_guttersnipe_is_unchanged() {
    for n in [2, 4] {
        let g = same_either_way(n, |g| {
            put(g, 0, "Guttersnipe");
            let shock = hand(g, 0, "Shock");
            cast_with(g, shock, pick(vec![Target::Player(n - 1)]));
        });
        let mut want = vec![38; n];
        want[0] = 40;
        want[n - 1] = 36;
        assert_eq!(life(&g), want);
    }
}

#[test]
fn hooks_on_activating_and_resolving_merfolk_looter_is_unchanged() {
    for n in [2, 4] {
        let g = same_either_way(n, |g| {
            let looter = put(g, 0, "Merfolk Looter");
            assert!(g.legal_actions().contains(&Action::Activate(looter, 0)));
            act(g, Action::Activate(looter, 0));
            settle(g);
            assert!(
                !g.legal_actions().contains(&Action::Activate(looter, 0)),
                "tapped"
            );
        });
        assert_eq!(hands(&g)[0], hands(&multi(n))[0], "draws one, discards one");
        assert_eq!(g.players[0].graveyard.len(), 1);
    }
}

/// CR 608.2h: a source that has left the battlefield is taken as it last existed there: a Pirate you
/// controlled was yours, whoever owns it.
#[test]
fn malcolm_counts_a_sacrificed_pirate_as_whose_it_last_was() {
    for n in [2, 4] {
        for stolen in [true, false] {
            let mut g = multi(n);
            // Every player has a Malcolm: only who last controlled the Firebrand gets a Treasure.
            for p in 0..n {
                put(&mut g, p, "Malcolm, Keen-Eyed Navigator");
            }
            let owner = if stolen { n / 2 } else { 0 };
            let firebrand = put(&mut g, owner, "Fanatical Firebrand");
            g.objects[firebrand.0 as usize].controller = 0;
            let ability = *g
                .legal_actions()
                .iter()
                .find(|a| matches!(**a, Action::Activate(x, _) if x == firebrand))
                .expect("the Firebrand's ability");
            act(&mut g, ability);
            run(&mut g, pick(vec![Target::Player(n - 1)]));
            assert_eq!(g.obj(firebrand).zone, Zone::Graveyard);
            let mut want = vec![40; n];
            want[n - 1] = 39;
            assert_eq!(life(&g), want, "{n} seats, stolen {stolen}");
            for p in 0..n {
                assert_eq!(
                    tokens(&g, p, "Treasure").len(),
                    usize::from(p == 0),
                    "{n} seats, stolen {stolen}: seat {p}"
                );
            }
        }
    }
}
