//! Cards push 4, engine lane cond2. Scripts in src/scripts/w4_c_cond2.rs, the conditions in bolt-core
//! game/w4c_cond2.rs. Helpers copied from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::scripts::W4_C_COND2_SCRIPTED;
use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Outcome, Pending, Step, Target, Zone,
};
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

/// Casts `card` and passes priority until something is asked or the stack is empty.
fn cast_only(g: &mut Game, card: ObjId) {
    act(g, Action::Cast(card));
    while matches!(g.pending, Pending::Priority(_)) && !(g.items.is_empty() && g.triggered.is_empty()) {
        act(g, Action::PassPriority);
    }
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

// ---- this lane's helpers ----

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn kw(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn untap(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// Seat 0 attacks seat `q` with `who`; stops after the declaration.
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat && g.n_players() > 2 {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// The first stop with priority in `step` of turn `turn`, what triggered then still on the stack.
fn at(g: &mut Game, turn: u32, step: Step) {
    advance(g, |g| {
        assert!(g.turn <= turn, "past turn {turn}");
        (g.turn, g.step) == (turn, step) && g.pending == Pending::Priority(g.active)
    });
}

/// `at`, then everything on the stack resolves.
fn through(g: &mut Game, turn: u32, step: Step) {
    at(g, turn, step);
    settle(g);
}

/// Wants these answers, the first that's legal; else the first legal action.
fn want(list: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        list.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at_object(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn at_player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// Passes until `done` (no attacks or blocks), answering targets and decisions with `f`.
fn until(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// This turn's second main phase, everything before it resolved.
fn second_main(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    let turn = g.turn;
    until(
        g,
        |g| {
            assert_eq!(g.turn, turn);
            g.step == Step::Main2 && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
        },
        f,
    );
}

/// `x` is attached to `to`.
fn attach(g: &mut Game, x: ObjId, to: ObjId) {
    g.objects[x.0 as usize].attached_to = Some((to, g.obj(to).zcc));
}

/// Seat 0 casts an instant at `x`; what it leaves on the stack stays there.
fn murder(g: &mut Game, x: ObjId) {
    at_instant(g, "Murder", x);
}

fn at_instant(g: &mut Game, name: &str, x: ObjId) {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, at_object(x));
    }
    while zone(g, c) == Zone::Stack {
        act(g, Action::PassPriority);
    }
}

/// Player `p` holds exactly `k` cards.
fn hold(g: &mut Game, p: usize, k: usize) {
    g.players[p].hand.truncate(k);
    while g.players[p].hand.len() < k {
        hand(g, p, "Forest");
    }
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

#[test]
fn every_lane_w4_c_cond2_card_is_supported() {
    for name in W4_C_COND2_SCRIPTED {
        supported(name);
    }
}

// ---- Lockjaw, Slobbering Teleporter ----

#[test]
fn lockjaw_grows_after_a_noncreature_spell_and_can_take_one_along() {
    for n in [2, 4] {
        let mut g = multi(n);
        let dog = put(&mut g, 0, "Lockjaw, Slobbering Teleporter");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        let cub = hand(&mut g, 0, "Bear Cub");
        cast_with(&mut g, cub, first);
        at(&mut g, 3, Step::BeginCombat);
        assert!(g.items.is_empty(), "only a creature spell");
        turn_of(&mut g, 3 + n as u32, 0);
        let spell = hand(&mut g, 0, "Divination");
        cast_with(&mut g, spell, first);
        at(&mut g, 3 + n as u32, Step::BeginCombat);
        assert_eq!(g.items.len(), 1);
        while g.pending != Pending::ChooseTarget(0) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(counters(&g, dog), 1, "the counter first");
        let offered = object_targets(&g);
        assert!(offered.contains(&bears) && offered.contains(&cub));
        assert!(!offered.contains(&dog) && !offered.contains(&theirs));
        act(&mut g, at_object(bears));
        settle(&mut g);
        let free = |g: &Game, x| kw(g, x, Keywords::UNBLOCKABLE);
        assert!(free(&g, dog) && free(&g, bears) && !free(&g, cub));
        turn_of(&mut g, 4 + n as u32, 1);
        assert!(!free(&g, dog) && !free(&g, bears), "this turn only");
    }
}

#[test]
fn lockjaw_gone_or_without_a_counter_does_nothing_more() {
    // Killed with the trigger on the stack: no counter, so no "when you do" (CR 603.12).
    let mut g = game2();
    let dog = put(&mut g, 0, "Lockjaw, Slobbering Teleporter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let spell = hand(&mut g, 0, "Divination");
    cast_with(&mut g, spell, first);
    at(&mut g, 3, Step::BeginCombat);
    at_instant(&mut g, "Murder", dog);
    settle(&mut g);
    assert!(!kw(&g, bears, Keywords::UNBLOCKABLE));
    // With no other creature to choose, he still can't be blocked.
    let mut g = game2();
    let dog = put(&mut g, 0, "Lockjaw, Slobbering Teleporter");
    let spell = hand(&mut g, 0, "Divination");
    cast_with(&mut g, spell, first);
    through(&mut g, 3, Step::BeginCombat);
    assert!(kw(&g, dog, Keywords::UNBLOCKABLE) && counters(&g, dog) == 1);
}

// ---- Brotherhood Outcast ----

#[test]
fn brotherhood_outcast_returns_an_aura_or_equipment_or_shields() {
    for n in [2, 4] {
        let mut g = multi(n);
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        let sword = graveyard(&mut g, 0, "Bonesplitter");
        let aura = graveyard(&mut g, 0, "Pacifism");
        let ring = graveyard(&mut g, 0, "Sol Ring");
        let not_mine = graveyard(&mut g, n - 1, "Bonesplitter");
        let x = hand(&mut g, 0, "Brotherhood Outcast");
        cast_only(&mut g, x);
        act(&mut g, Action::Mode(0));
        let offered = object_targets(&g);
        assert!(offered.contains(&sword) && offered.contains(&aura));
        assert!(!offered.contains(&ring) && !offered.contains(&not_mine));
        act(&mut g, at_object(aura));
        run(&mut g, want(vec![Action::Pick(theirs), at_object(theirs)]));
        assert_eq!(zone(&g, aura), Zone::Battlefield);
        assert_eq!(g.obj(aura).attached_to.map(|h| h.0), Some(theirs));

        let y = hand(&mut g, 0, "Brotherhood Outcast");
        cast_only(&mut g, y);
        act(&mut g, Action::Mode(1));
        act(&mut g, at_object(theirs));
        settle(&mut g);
        assert_eq!(g.obj(theirs).shield_counters, 1);
        assert_eq!(zone(&g, sword), Zone::Graveyard);
    }
}

// ---- Cartographer's Hawk ----

#[test]
fn cartographers_hawk_looks_at_the_player_it_hit() {
    for n in [2, 4] {
        for yes in [true, false] {
            let mut g = multi(n);
            let hawk = put(&mut g, 0, "Cartographer's Hawk");
            let q = n / 2; // seat 1 of two, seat 2 of four
            put(&mut g, q, "Forest");
            attack(&mut g, &[hawk], q);
            let answer = if yes { Action::Yes } else { Action::No };
            let library = g.players[0].library.len();
            second_main(&mut g, want(vec![answer]));
            assert_eq!(life(&g)[q], 38);
            assert_eq!(zone(&g, hawk), Zone::Hand);
            let plains = g.permanents(0).filter(|&x| g.def_of(x).name == "Plains");
            let plains: Vec<ObjId> = plains.collect();
            assert_eq!(plains.len(), if yes { 6 } else { 5 });
            assert_eq!(
                plains.iter().filter(|&&x| g.obj(x).tapped).count(),
                usize::from(yes)
            );
            assert_eq!(g.players[0].library.len(), library - usize::from(yes));
        }
    }
}

#[test]
fn cartographers_hawk_stays_if_the_player_it_hit_has_no_more_lands() {
    let mut g = multi(4);
    let hawk = put(&mut g, 0, "Cartographer's Hawk");
    put(&mut g, 1, "Forest"); // someone else's lands don't matter
    attack(&mut g, &[hawk], 2);
    second_main(&mut g, first);
    assert_eq!((life(&g)[2], zone(&g, hawk)), (38, Zone::Battlefield));
}

#[test]
fn cartographers_hawk_counts_lands_only_as_it_hits() {
    // Not an intervening "if": lands that come later don't stop the trigger (CR 603.4).
    let mut g = game2();
    let hawk = put(&mut g, 0, "Cartographer's Hawk");
    put(&mut g, 1, "Forest");
    attack(&mut g, &[hawk], 1);
    until(&mut g, |g| !g.items.is_empty(), first);
    put(&mut g, 0, "Forest");
    put(&mut g, 0, "Forest");
    second_main(&mut g, no_or_first);
    assert_eq!(zone(&g, hawk), Zone::Hand);
}

// ---- Serra Avenger ----

#[test]
fn serra_avenger_waits_for_its_players_fourth_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let angel = hand(&mut g, 0, "Serra Avenger");
        for (begun, castable) in [(1, false), (3, false), (4, true)] {
            g.lpf.turns_begun[0] = begun;
            assert_eq!(can(&g, Action::Cast(angel)), castable, "turn {begun}");
        }
        // Another player's turn is none of yours: only its timing stops it, and flash lifts that.
        g.lpf.turns_begun[0] = 1;
        put(&mut g, 0, "Leyline of Anticipation");
        assert!(!can(&g, Action::Cast(angel)));
        until(
            &mut g,
            |g| g.active == 1 && g.pending == Pending::Priority(0),
            first,
        );
        assert!(can(&g, Action::Cast(angel)));
    }
}

// ---- Ring of Thune, Ring of Valkas ----

#[test]
fn the_rings_grow_a_creature_of_their_color() {
    for n in [2, 4] {
        for (name, keyword, yes, no) in [
            (
                "Ring of Thune",
                Keywords::VIGILANCE,
                "Savannah Lions",
                "Grizzly Bears",
            ),
            (
                "Ring of Valkas",
                Keywords::HASTE,
                "Shivan Dragon",
                "Savannah Lions",
            ),
        ] {
            let mut g = multi(n);
            let ring = put(&mut g, 0, name);
            let (a, b) = (put(&mut g, 0, yes), put(&mut g, 0, no));
            act(&mut g, Action::Activate(ring, 0));
            act(&mut g, at_object(a));
            settle(&mut g);
            assert!(kw(&g, a, keyword) && !kw(&g, b, keyword));
            let back = 3 + n as u32;
            turn_of(&mut g, back, 0);
            assert_eq!(
                (counters(&g, a), counters(&g, b)),
                (1, 0),
                "{name}: your upkeep only"
            );
            attach(&mut g, ring, b);
            turn_of(&mut g, back + n as u32, 0);
            assert_eq!(
                (counters(&g, a), counters(&g, b)),
                (1, 0),
                "{name}: the wrong color"
            );
        }
    }
}

#[test]
fn a_ring_that_left_remembers_what_it_equipped() {
    let mut g = game2();
    let ring = put(&mut g, 0, "Ring of Thune");
    let lions = put(&mut g, 0, "Savannah Lions");
    attach(&mut g, ring, lions);
    at(&mut g, 5, Step::Upkeep);
    assert_eq!(g.items.len(), 1);
    at_instant(&mut g, "Disenchant", ring);
    assert_eq!((zone(&g, ring), counters(&g, lions)), (Zone::Graveyard, 0));
    settle(&mut g);
    assert_eq!(counters(&g, lions), 1);
}

// ---- Lorehold Archivist ----

#[test]
fn lorehold_archivist_restores_a_relic() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 0, "Lorehold Archivist");
        let ring = graveyard(&mut g, 0, "Sol Ring");
        graveyard(&mut g, 0, "Ornithopter"); // both types: still one card
        let land = graveyard(&mut g, 0, "Forest");
        graveyard(&mut g, n - 1, "Grizzly Bears");
        let back = 3 + n as u32;
        turn_of(&mut g, back, 0);
        assert!(!g.is_prepared(x), "two of them");
        graveyard(&mut g, 0, "Grizzly Bears");
        turn_of(&mut g, back + n as u32, 0);
        assert!(g.is_prepared(x));
        act(&mut g, Action::CastOmen(x));
        let offered = object_targets(&g);
        assert_eq!(offered.len(), 3, "artifact and creature cards of yours");
        assert!(!offered.contains(&land));
        act(&mut g, at_object(ring));
        settle(&mut g);
        assert_eq!(zone(&g, ring), Zone::Exile);
        assert_eq!(tokens(&g, 0, "Sol Ring").len(), 1);
        assert!(!g.is_prepared(x));
    }
}

// ---- Kefnet the Mindful ----

#[test]
fn kefnet_fights_with_seven_cards_in_hand() {
    for n in [2, 4] {
        let mut g = multi(n);
        let god = put(&mut g, 0, "Kefnet the Mindful");
        let bears = put(&mut g, 0, "Grizzly Bears");
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let q = n / 2;
        let go = |x| {
            if n > 2 {
                Action::AttackPlayer(x, q)
            } else {
                Action::Attack(x)
            }
        };
        hold(&mut g, 0, 6);
        assert!(can(&g, go(bears)) && !can(&g, go(god)), "six cards");
        hold(&mut g, 0, 7);
        assert!(can(&g, go(god)), "seven");
        act(&mut g, Action::FinishAttacks);

        // Blocking: the same, on an opponent's turn.
        let theirs = put(&mut g, 1, "Grizzly Bears");
        turn_of(&mut g, 4, 1);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let go = if n > 2 {
            Action::AttackPlayer(theirs, 0)
        } else {
            Action::Attack(theirs)
        };
        act(&mut g, go);
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(0));
        let block = Action::Block {
            blocker: god,
            attacker: theirs,
        };
        hold(&mut g, 0, 7);
        assert!(can(&g, block));
        hold(&mut g, 0, 6);
        assert!(!can(&g, block));
    }
}

#[test]
fn kefnet_draws_and_may_return_a_land() {
    for yes in [true, false] {
        let mut g = game2();
        let god = put(&mut g, 0, "Kefnet the Mindful");
        let island = named(&g, 0, "Island")[4];
        let before = g.players[0].hand.len();
        act(&mut g, Action::Activate(god, 0));
        let answer = if yes { Action::Yes } else { Action::No };
        run(&mut g, want(vec![answer, Action::Pick(island)]));
        assert_eq!(zone(&g, island), if yes { Zone::Hand } else { Zone::Battlefield });
        assert_eq!(g.players[0].hand.len(), before + 1 + usize::from(yes));
    }
}

// ---- Djinn of Infinite Deceits ----

#[test]
fn djinn_swaps_two_nonlegendary_creatures_outside_combat() {
    for n in [2, 4] {
        let mut g = multi(n);
        let djinn = put(&mut g, 0, "Djinn of Infinite Deceits");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Shivan Dragon");
        let legend = put(&mut g, 1, "The Fifth Doctor");
        let cub = put(&mut g, 0, "Bear Cub");
        let swap = Action::Activate(djinn, 0);
        act(&mut g, swap);
        assert!(!object_targets(&g).contains(&legend));
        act(&mut g, at_object(mine));
        assert!(!object_targets(&g).contains(&mine), "two targets");
        act(&mut g, at_object(theirs));
        settle(&mut g);
        assert_eq!((g.obj(mine).controller, g.obj(theirs).controller), (n - 1, 0));
        untap(&mut g, 0);
        assert!(can(&g, swap));
        for step in [Step::BeginCombat, Step::DeclareAttackers, Step::EndCombat] {
            if step == Step::DeclareAttackers {
                attack(&mut g, &[cub], 1);
            }
            until(
                &mut g,
                |g| g.step == step && g.pending == Pending::Priority(0),
                first,
            );
            assert!(!can(&g, swap), "{step:?}");
        }
        second_main(&mut g, first);
        assert!(can(&g, swap));
    }
}

// ---- Timber Paladin ----

#[test]
fn timber_paladin_by_the_number_of_auras() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 0, "Timber Paladin");
        let both = |g: &Game| (kw(g, x, Keywords::VIGILANCE), kw(g, x, Keywords::TRAMPLE));
        assert_eq!((pt(&g, x), both(&g)), ((1, 1), (false, false)));
        let sword = put(&mut g, 0, "Bonesplitter"); // not an Aura
        attach(&mut g, sword, x);
        assert_eq!(pt(&g, x), (3, 1));
        for (k, size, keywords) in [
            (1, (5, 3), (false, false)),
            (2, (7, 5), (true, false)),
            (3, (12, 10), (true, true)),
            (4, (12, 10), (true, true)),
        ] {
            // Anyone's Auras.
            let aura = put(&mut g, k % n, "Pacifism");
            attach(&mut g, aura, x);
            assert_eq!((pt(&g, x), both(&g)), (size, keywords), "{k} Auras");
        }
    }
}

// ---- Multiclass Baldric ----

#[test]
fn multiclass_baldric_by_class_and_with_a_full_party() {
    for n in [2, 4] {
        let mut g = multi(n);
        let belt = put(&mut g, 0, "Multiclass Baldric");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let other = put(&mut g, 0, "Bear Cub");
        attach(&mut g, belt, bears);
        put(&mut g, n - 1, "Soul Warden"); // an opponent's Cleric
        for (name, k) in [
            ("Soul Warden", Keywords::LIFELINK),
            ("Merfolk Looter", Keywords::DEATHTOUCH),
            ("Elvish Warrior", Keywords::HASTE),
            ("Azure Mage", Keywords::FLYING),
        ] {
            assert!(!kw(&g, bears, k), "{name}");
            put(&mut g, 0, name);
            assert!(kw(&g, bears, k) && !kw(&g, other, k), "{name}");
        }
        // A full party: no damage to the equipped creature, combat or not; others are hit.
        at_instant(&mut g, "Shock", bears);
        at_instant(&mut g, "Shock", other);
        assert_eq!(
            (zone(&g, bears), zone(&g, other)),
            (Zone::Battlefield, Zone::Graveyard)
        );
        assert_eq!(g.obj(bears).damage, 0);
        let mage = named(&g, 0, "Azure Mage")[0];
        murder(&mut g, mage);
        assert!(!kw(&g, bears, Keywords::FLYING));
        at_instant(&mut g, "Shock", bears);
        assert_eq!(zone(&g, bears), Zone::Graveyard, "three of a party");
    }
}

// ---- Kosei, Penitent Warlord ----

#[test]
fn kosei_enchanted_equipped_and_with_a_counter() {
    for n in [2, 4] {
        for missing in [None, Some(0), Some(1), Some(2)] {
            let mut g = multi(n);
            let x = put(&mut g, 0, "Kosei, Penitent Warlord");
            let mut power = 0;
            for (i, name, p) in [(0, "Rancor", 2), (1, "Bonesplitter", 2)] {
                if missing != Some(i) {
                    let a = put(&mut g, 0, name);
                    attach(&mut g, a, x);
                    power += p;
                }
            }
            if missing != Some(2) {
                g.objects[x.0 as usize].counters = 1;
                power += 1;
            }
            assert_eq!(g.power(x), power);
            let q = n / 2;
            let cards = g.players[0].hand.len() as i32;
            attack(&mut g, &[x], q);
            second_main(&mut g, first);
            let all = missing.is_none();
            let drawn = g.players[0].hand.len() as i32 - cards;
            assert_eq!(drawn, if all { power } else { 0 }, "{missing:?}");
            for o in 1..n {
                let lost = if o == q || all { power } else { 0 };
                assert_eq!(life(&g)[o], 40 - lost, "seat {o} {missing:?}");
            }
            assert_eq!(life(&g)[0], 40);
        }
    }
}

#[test]
fn kosei_has_the_ability_as_the_damage_is_dealt() {
    // Once it has triggered, losing the Equipment changes nothing (CR 113.7a).
    let mut g = game2();
    let x = put(&mut g, 0, "Kosei, Penitent Warlord");
    let sword = put(&mut g, 0, "Bonesplitter");
    let aura = put(&mut g, 0, "Rancor");
    attach(&mut g, sword, x);
    attach(&mut g, aura, x);
    g.objects[x.0 as usize].counters = 1;
    attack(&mut g, &[x], 1);
    until(&mut g, |g| !g.items.is_empty(), first);
    let cards = g.players[0].hand.len();
    at_instant(&mut g, "Disenchant", sword);
    assert_eq!(zone(&g, sword), Zone::Graveyard);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), cards + 5);
}

// ---- Rose, Cutthroat Raider ----

#[test]
fn rose_scavenges_from_each_opponent_attacked() {
    for n in [2, 4] {
        let mut g = multi(n);
        let rose = put(&mut g, 0, "Rose, Cutthroat Raider");
        let bears = put(&mut g, 0, "Grizzly Bears");
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        for (c, q) in [(rose, 1), (bears, n - 1)] {
            let a = if n > 2 {
                Action::AttackPlayer(c, q)
            } else {
                Action::Attack(c)
            };
            act(&mut g, a);
        }
        act(&mut g, Action::FinishAttacks);
        until(&mut g, |g| !g.items.is_empty(), first);
        assert_eq!((g.step, g.items.len()), (Step::EndCombat, 1));
        second_main(&mut g, first);
        let junk = tokens(&g, 0, "Junk");
        assert_eq!(
            junk.len(),
            if n > 2 { 2 } else { 1 },
            "one for each opponent attacked"
        );
        act(&mut g, Action::Activate(junk[0], 0));
        settle(&mut g);
        assert_eq!(g.players[0].pool.len(), 1, "{{R}}");
        let left = junk.len() - 1;
        // Not when someone else attacks, and not when you didn't.
        turn_of(&mut g, 4 + n as u32, 1);
        assert_eq!(tokens(&g, 0, "Junk").len(), left);
    }
}

// ---- Happily Ever After ----

#[test]
fn happily_ever_after_gives_everyone_life_and_a_card() {
    for n in [2, 4] {
        let mut g = multi(n);
        let before: Vec<usize> = (0..n).map(|p| g.players[p].hand.len()).collect();
        let x = hand(&mut g, 0, "Happily Ever After");
        cast_with(&mut g, x, first);
        assert_eq!(life(&g), vec![45; n]);
        for p in 0..n {
            assert_eq!(g.players[p].hand.len(), before[p] + 1, "seat {p}");
        }
    }
}

#[test]
fn happily_ever_after_wins_with_colors_types_and_life() {
    for n in [2, 4] {
        for missing in ["nothing", "a color", "a type", "life"] {
            let mut g = multi(n);
            put(&mut g, 0, "Happily Ever After");
            put(&mut g, 0, "Sol Ring");
            // Land, enchantment, artifact and creature; kindred and instant in the graveyard.
            let five = if missing == "a color" {
                "Grizzly Bears"
            } else {
                "Fusion Elemental"
            };
            put(&mut g, 0, five);
            graveyard(&mut g, 0, "Bitterblossom");
            if missing != "a type" {
                graveyard(&mut g, 0, "Shock");
            }
            graveyard(&mut g, 1, "Divination");
            if missing == "life" {
                g.players[0].life = 39;
            }
            let turn = 3 + n as u32;
            until(
                &mut g,
                |g| g.result.is_some() || (g.turn, g.step) == (turn, Step::Main1),
                first,
            );
            let won = g.result == Some(Outcome::Winner(0));
            assert_eq!(won, missing == "nothing", "{missing}");
            assert_eq!(g.result.is_some(), won);
        }
    }
}

// ---- Twice Upon a Time // Unlikely Meeting ----

#[test]
fn twice_upon_a_time_needs_two_doctors_and_its_adventure_finds_one() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = hand(&mut g, 0, "Twice Upon a Time // Unlikely Meeting");
        let doctor = library(&mut g, 0, "The Fifth Doctor");
        put(&mut g, n - 1, "The Fifth Doctor"); // not yours
        assert!(!can(&g, Action::Cast(x)));
        act(&mut g, Action::CastOmen(x)); // the Adventure has no such line
        run(&mut g, want(vec![Action::Pick(doctor)]));
        assert_eq!((zone(&g, doctor), zone(&g, x)), (Zone::Hand, Zone::Exile));
        put(&mut g, 0, "The Fifth Doctor");
        untap(&mut g, 0);
        assert!(!can(&g, Action::Cast(x)), "one Doctor");
        put(&mut g, 0, "The First Doctor");
        cast_with(&mut g, x, first);
        assert_eq!(zone(&g, x), Zone::Exile);
        turn_of(&mut g, 4, 0); // the extra turn
        assert!(!can(&g, Action::Cast(x)), "exiled for good");
        turn_of(&mut g, 5, 1);
    }
}

// ---- Wonderscape Sage ----

#[test]
fn wonderscape_sage_keeps_both_cards_for_a_nonbasic_land_type() {
    for n in [2, 4] {
        // A Gate; a nonbasic land without a land type; a basic land type.
        for (name, net) in [("Simic Guildgate", 2), ("Command Tower", 1), ("Island", 1)] {
            let mut g = multi(n);
            let sage = put(&mut g, 0, "Wonderscape Sage");
            let land = put(&mut g, 0, name);
            let theirs = put(&mut g, n - 1, name);
            let cards = g.players[0].hand.len();
            assert!(!can(&g, Action::ActivateWith(sage, 0, theirs)));
            act(&mut g, Action::ActivateWith(sage, 0, land));
            assert_eq!(zone(&g, land), Zone::Hand, "a cost");
            settle(&mut g);
            assert_eq!(g.players[0].hand.len(), cards + net, "{name}");
            assert_eq!(g.players[0].graveyard.len(), 2 - net, "{name}");
        }
    }
}

// ---- Arvinox, the Mind Flail ----

#[test]
fn arvinox_is_a_creature_with_three_permanents_of_others() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 0, "Arvinox, the Mind Flail");
        for k in 0..4 {
            assert_eq!(g.types_of(x).creature, k >= 3, "{k}");
            assert!(g.types_of(x).enchantment);
            let c = put(&mut g, 0, "Sol Ring");
            g.objects[c.0 as usize].owner = n - 1;
        }
    }
}

#[test]
fn arvinox_takes_the_bottom_card_of_each_opponents_library() {
    for n in [2, 4] {
        for name in ["Grizzly Bears", "Shock", "Forest"] {
            let mut g = multi(n);
            put(&mut g, 0, "Arvinox, the Mind Flail");
            let mut bottoms = Vec::new();
            for q in 0..n {
                let c = library(&mut g, q, name);
                assert_eq!(g.players[q].library.pop(), Some(c));
                g.players[q].library.insert(0, c);
                bottoms.push(c);
            }
            let back = 3 + n as u32;
            turn_of(&mut g, back, 0);
            assert_eq!(zone(&g, bottoms[0]), Zone::Library, "not yours");
            // Only blue and black mana, for the green card.
            for x in g.permanents(0).collect::<Vec<_>>() {
                if !["Island", "Swamp"].contains(&g.def_of(x).name.as_str()) {
                    g.objects[x.0 as usize].tapped = true;
                }
            }
            for &c in &bottoms[1..] {
                assert_eq!(zone(&g, c), Zone::Exile);
                assert_eq!(can(&g, Action::Cast(c)), name == "Grizzly Bears", "{name}");
                assert!(!can(&g, Action::PlayLand(c)));
            }
            if name == "Grizzly Bears" {
                cast_with(&mut g, bottoms[1], first);
                assert_eq!(g.obj(bottoms[1]).controller, 0);
                assert_eq!(zone(&g, bottoms[1]), Zone::Battlefield);
            }
        }
    }
}

// ---- Chandra, Fire of Kaladesh ----

/// Seat 0's Chandra pings seat `q`.
fn ping(g: &mut Game, chandra: ObjId, q: usize) {
    act(g, Action::Activate(chandra, 0));
    act(g, at_player(q));
    settle(g);
}

#[test]
fn chandra_flips_after_three_damage_in_a_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 0, "Chandra, Fire of Kaladesh");
        for k in 1..=3 {
            assert!(!g.obj(x).transformed);
            ping(&mut g, x, n - 1);
            assert_eq!(life(&g)[n - 1], 40 - k);
            if k < 3 {
                assert!(g.obj(x).tapped && !can(&g, Action::Activate(x, 0)));
                let green = hand(&mut g, 0, "Llanowar Elves");
                cast_with(&mut g, green, first);
                assert!(g.obj(x).tapped, "not red");
                let red = hand(&mut g, 0, "Mogg Fanatic");
                cast_with(&mut g, red, first);
                assert!(!g.obj(x).tapped);
            }
        }
        assert!(g.obj(x).transformed && g.types_of(x).planeswalker);
        assert_eq!(g.obj(x).loyalty, 4);
        act(&mut g, Action::Loyalty(x, 0));
        assert_eq!(object_targets(&g), [x], "a planeswalker, or a player");
        act(&mut g, at_player(1));
        settle(&mut g);
        assert_eq!(g.obj(x).loyalty, 5);
    }
}

#[test]
fn chandras_damage_counts_combat_but_not_another_turn() {
    let mut g = game2();
    let x = put(&mut g, 0, "Chandra, Fire of Kaladesh");
    ping(&mut g, x, 1);
    turn_of(&mut g, 5, 0);
    attack(&mut g, &[x], 1);
    second_main(&mut g, first);
    assert_eq!(life(&g)[1], 37);
    let red = hand(&mut g, 0, "Mogg Fanatic");
    cast_with(&mut g, red, first);
    assert!(!g.obj(x).transformed);
    ping(&mut g, x, 1);
    assert!(g.obj(x).transformed, "2 in combat and 1 now");

    // 1 this turn and 1 on another: no.
    let mut g = game2();
    let x = put(&mut g, 0, "Chandra, Fire of Kaladesh");
    for turn in [3, 5, 7, 9] {
        turn_of(&mut g, turn, 0);
        ping(&mut g, x, 1);
    }
    assert!(!g.obj(x).transformed);
}

#[test]
fn chandras_emblem_burns_each_opponent_in_their_upkeep() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 0, "Chandra, Fire of Kaladesh");
        for _ in 0..3 {
            g.objects[x.0 as usize].tapped = false;
            ping(&mut g, x, 1);
        }
        g.objects[x.0 as usize].loyalty = 8;
        act(&mut g, Action::Loyalty(x, 2));
        settle(&mut g);
        assert_eq!((g.obj(x).loyalty, g.emblems.len()), (1, n - 1));
        let mut want = vec![34; n];
        (want[0], want[1]) = (40, 31);
        assert_eq!(life(&g), want);
        for q in 1..n {
            turn_of(&mut g, 3 + q as u32, q);
            want[q] -= 3;
            assert_eq!(life(&g), want, "seat {q}");
        }
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(life(&g), want, "none for you");
    }
}

/// The emblem is the source, colorless and its owner's (CR 113.7, 114.2-114.3), not red Chandra.
#[test]
fn chandras_emblem_isnt_a_red_source_of_hers() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 0, "Chandra, Fire of Kaladesh");
        for _ in 0..3 {
            g.objects[x.0 as usize].tapped = false;
            ping(&mut g, x, 1);
        }
        g.objects[x.0 as usize].loyalty = 8;
        act(&mut g, Action::Loyalty(x, 2));
        settle(&mut g);
        assert_eq!((zone(&g, x), life(&g)[1]), (Zone::Battlefield, 31));
        // "If a red source you control would deal damage to an opponent ..., it deals that much
        // damage plus 2 instead."
        put(&mut g, 0, "Torbran, Thane of Red Fell");
        turn_of(&mut g, 4, 1);
        assert_eq!(life(&g)[1], 28, "{n} seats");
    }
}

// ---- Jace, Vryn's Prodigy ----

/// Jace, flipped with `cards` and three more in seat 0's graveyard.
fn telepath(g: &mut Game, cards: &[&str]) -> (ObjId, Vec<ObjId>) {
    let x = put(g, 0, "Jace, Vryn's Prodigy");
    let cards: Vec<ObjId> = cards.iter().map(|c| graveyard(g, 0, c)).collect();
    while g.players[0].graveyard.len() < 4 {
        graveyard(g, 0, "Forest");
    }
    act(g, Action::Activate(x, 0));
    settle(g);
    assert!(g.obj(x).transformed && g.obj(x).loyalty == 5);
    (x, cards)
}

#[test]
fn jace_flips_with_five_cards_in_the_graveyard() {
    let mut g = game2();
    let x = put(&mut g, 0, "Jace, Vryn's Prodigy");
    for _ in 0..3 {
        graveyard(&mut g, 0, "Forest");
    }
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(g.players[0].graveyard.len(), 4);
    assert!(!g.obj(x).transformed);
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert!(g.obj(x).transformed, "the discarded card counts");
}

#[test]
fn jace_weakens_until_your_next_turn_however_far_it_is() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        let (x, _) = telepath(&mut g, &[]);
        act(&mut g, Action::Loyalty(x, 0));
        run(&mut g, want(vec![at_object(bears)]));
        assert_eq!((g.obj(x).loyalty, pt(&g, bears)), (6, (0, 2)));
        for q in 1..n {
            turn_of(&mut g, 3 + q as u32, q);
            assert_eq!(pt(&g, bears), (0, 2), "seat {q}'s turn");
        }
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(pt(&g, bears), (2, 2));
    }
}

#[test]
fn jaces_weakness_ends_as_your_extra_turn_begins() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        let (x, _) = telepath(&mut g, &[]);
        act(&mut g, Action::Loyalty(x, 0));
        run(&mut g, want(vec![at_object(bears)]));
        assert_eq!(pt(&g, bears), (0, 2));
        let again = hand(&mut g, 0, "Temporal Manipulation");
        cast_with(&mut g, again, first);
        turn_of(&mut g, 4, 0);
        assert_eq!(pt(&g, bears), (2, 2), "{n} seats");
    }
}

#[test]
fn jace_lets_you_cast_a_spell_from_your_graveyard_once() {
    for n in [2, 4] {
        let mut g = multi(n);
        let (x, cards) = telepath(&mut g, &["Shock", "Grizzly Bears", "Divination"]);
        let (shock, bears, draw) = (cards[0], cards[1], cards[2]);
        assert!(!can(&g, Action::Cast(shock)));
        act(&mut g, Action::Loyalty(x, 1));
        assert!(!object_targets(&g).contains(&bears));
        act(&mut g, at_object(shock));
        settle(&mut g);
        assert_eq!(g.obj(x).loyalty, 2);
        assert!(!can(&g, Action::Cast(draw)));
        act(&mut g, Action::Cast(shock));
        run(&mut g, want(vec![at_player(n - 1)]));
        assert_eq!((life(&g)[n - 1], zone(&g, shock)), (38, Zone::Exile));

        // This turn only.
        let mut g = multi(n);
        let (x, cards) = telepath(&mut g, &["Shock"]);
        act(&mut g, Action::Loyalty(x, 1));
        run(&mut g, want(vec![at_object(cards[0])]));
        assert!(can(&g, Action::Cast(cards[0])));
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!can(&g, Action::Cast(cards[0])));
    }
}

#[test]
fn jaces_emblem_mills_a_target_opponent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let (x, _) = telepath(&mut g, &[]);
        g.objects[x.0 as usize].loyalty = 9;
        act(&mut g, Action::Loyalty(x, 2));
        settle(&mut g);
        assert_ne!(zone(&g, x), Zone::Battlefield, "no loyalty left");
        let elf = hand(&mut g, 0, "Llanowar Elves");
        cast_with(&mut g, elf, want(vec![at_player(n - 1)]));
        for q in 1..n {
            let milled = if q == n - 1 { 5 } else { 0 };
            assert_eq!(g.players[q].graveyard.len(), milled, "seat {q}");
        }
    }
}

// ---- Older cards at the hooks: the same with a card of this lane in the game ----

/// What was offered and what happened, step by step.
struct Log(Vec<String>);

impl Log {
    fn act(&mut self, g: &mut Game, a: Action) {
        let offered = format!("{:?} {:?} {:?}", g.pending, g.decision, g.legal_actions());
        let events = g.apply(a).unwrap_or_else(|e| panic!("{e}"));
        self.0.push(format!("{offered} | {a:?} {events:?} {:?}", life(g)));
    }

    /// Until `done`, answering with `f`; `None`: pass, attack and block with nothing, or the first.
    fn until(
        &mut self,
        g: &mut Game,
        done: impl Fn(&Game) -> bool,
        mut f: impl FnMut(&Game) -> Option<Action>,
    ) {
        while !done(g) {
            assert!(self.0.len() < 3000, "stuck at {:?}", g.pending);
            let a = f(g).unwrap_or_else(|| match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => first(g),
            });
            self.act(g, a);
        }
    }

    fn cast(&mut self, g: &mut Game, card: ObjId, target: Option<ObjId>) {
        self.act(g, Action::Cast(card));
        self.until(g, quiet, |g| target.map(at_object).filter(|&a| can(g, a)));
    }
}

fn quiet(g: &Game) -> bool {
    g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_))
}

/// Plays `play` with an older card in exile and again with one of this lane's, at 2 and 4 seats: the
/// logs must be equal.
fn unchanged(play: impl Fn(&mut Game, &mut Log)) {
    for n in [2, 4] {
        let logs = ["Diregraf Ghoul", "Serra Avenger"].map(|beside| {
            let mut g = multi(n);
            g.add_card(n - 1, cid(beside), Zone::Exile);
            assert_eq!(g.w4ccond.on, beside == "Serra Avenger");
            let mut log = Log(Vec::new());
            play(&mut g, &mut log);
            log.0
        });
        assert!(!logs[0].is_empty());
        for (a, b) in logs[0].iter().zip(&logs[1]) {
            assert_eq!(a, b, "{n} seats");
        }
        assert_eq!(logs[0].len(), logs[1].len());
    }
}

#[test]
fn older_combat_auras_and_shields_are_unchanged() {
    // Attacking, blocking, damage to players and creatures, base power and toughness, types, the end
    // of combat, and what leaves the battlefield.
    unchanged(|g, log| {
        let hawk = put(g, 0, "Serra Angel");
        let bears = put(g, 0, "Grizzly Bears");
        let sword = put(g, 0, "Bonesplitter");
        attach(g, sword, bears);
        put(g, 0, "Thassa, God of the Sea");
        let wall = put(g, 1, "Llanowar Elves");
        let many = g.n_players() > 2;
        log.until(
            g,
            |g| g.step == Step::Main2,
            |g| {
                let l = g.legal_actions();
                let go = |a| {
                    if many {
                        Action::AttackPlayer(a, 1)
                    } else {
                        Action::Attack(a)
                    }
                };
                let block = Action::Block {
                    blocker: wall,
                    attacker: bears,
                };
                [go(hawk), go(bears), block].into_iter().find(|a| l.contains(a))
            },
        );
        assert_eq!(life(g)[1], 36, "the Angel");
        assert_eq!(zone(g, wall), Zone::Graveyard);
        let shatter = hand(g, 0, "Disenchant");
        log.cast(g, shatter, Some(sword));
        assert_eq!(pt(g, bears), (2, 2));
    });
}

// ---- Card types among cards in your graveyard (delirium, `W4cCondCount::GraveyardCardTypes`) ----

/// Seat 0 casts Descend upon the Sinful with `there` in its graveyard: how many Angels it makes.
fn angels(g: &mut Game, there: &[&str]) -> usize {
    for c in there {
        graveyard(g, 0, c);
    }
    let d = hand(g, 0, "Descend upon the Sinful");
    cast_with(g, d, first);
    tokens(g, 0, "Angel").len()
}

/// Kindred is a card type (CR 205.2a).
#[test]
fn delirium_counts_kindred() {
    for n in [2, 4] {
        for (there, made) in [
            (["Opt", "Strip Mine", "Demonic Covenant"], 1), // instant, land, kindred, enchantment
            (["Opt", "Strip Mine", "Pacifism"], 0),
        ] {
            assert_eq!(angels(&mut multi(n), &there), made, "{there:?}");
        }
    }
}

/// A token destroyed during the same resolution is still in the graveyard, but it's no card (CR 111.6).
/// The spell here is Descend upon the Sinful with "Destroy all artifacts" for its first sentence.
#[test]
fn delirium_does_not_count_a_token_just_destroyed() {
    let there = ["Opt", "Strip Mine", "Bear Cub"];
    for n in [2, 4] {
        for (token, made) in [(true, 0), (false, 1)] {
            let mut g = multi(n);
            let d = cid("Descend upon the Sinful");
            let spell = std::sync::Arc::make_mut(&mut g.defs)[d].spell.as_mut();
            spell.expect("a sorcery").effects[0] = Effect::DestroyAllArtifacts;
            let artifact = if token {
                let is = |c: &bolt_core::CardDef| c.token && c.name == "Treasure";
                let treasure = g.defs.iter().position(is).expect("a Treasure token");
                g.add_card(0, treasure, Zone::Battlefield)
            } else {
                put(&mut g, 0, "Sol Ring")
            };
            assert_eq!(g.is_token(artifact), token);
            assert_eq!(angels(&mut g, &there), made, "n = {n}, token: {token}");
            assert!(!g.permanents(0).any(|x| x == artifact), "destroyed");
        }
    }
}

/// Soaring Thought-Thief: "As long as an opponent has eight or more cards in their graveyard, Rogues you
/// control get +1/+0." A token is no card, though it's there until the next state-based check.
#[test]
fn cards_in_a_graveyard_do_not_count_a_token_just_put_there() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n - 1;
        let t = put(&mut g, 0, "Soaring Thought-Thief");
        for _ in 0..7 {
            graveyard(&mut g, q, "Plains");
        }
        let treasure = g.defs.iter().position(|d| d.token && d.name == "Treasure");
        let x = g.add_card(q, treasure.expect("a Treasure token"), Zone::Battlefield);
        g.move_card(x, Zone::Graveyard);
        assert!(g.players[q].graveyard.contains(&x));
        assert_eq!(pt(&g, t), (1, 3), "seven cards");
        graveyard(&mut g, q, "Plains");
        assert_eq!(pt(&g, t), (2, 3));
    }
}
