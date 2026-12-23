//! Engine lane attack2: attacking, blocking and tapping (bolt-core game/w4c_attack2.rs).
//! Helpers from tests/w4_c_defender.rs.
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

fn at(id: ObjId) -> Target {
    Target::Object(id)
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Cards in the graveyards of seats 1, 2 and 3.
fn yards(g: &Game) -> Vec<usize> {
    (1..4).map(|q| g.players[q].graveyard.len()).collect()
}

/// Cards in the hands of seats 1, 2 and 3.
fn hands(g: &Game) -> Vec<usize> {
    (1..4).map(|q| g.players[q].hand.len()).collect()
}

/// Seat 0 attacks: each creature the player given. The attack triggers are on the stack after.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in attacks {
        let a = if g.n_players() == 2 {
            Action::Attack(c)
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Passes (no blocks) until something is on the stack: a combat damage trigger, say.
fn until_stack(g: &mut Game) {
    advance(g, |g| {
        !g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(g.pending, Pending::Priority(0));
}

/// Seat 0 casts the instant `name` at `to` and only it resolves: what was on the stack stays.
fn respond(g: &mut Game, name: &str, to: ObjId) {
    assert_eq!(g.pending, Pending::Priority(0));
    let below = g.items.len();
    assert!(below > 0, "nothing to respond to");
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    act(g, Action::Target(at(to)));
    while g.items.len() > below {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), below, "{name} resolved alone");
}

/// To seat 0's second main phase without blocks, the first legal answer to anything asked.
fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2);
}

fn to_attacks(g: &mut Game, p: usize) {
    advance(g, |g| {
        g.active == p && matches!(g.pending, Pending::DeclareAttackers(_))
    });
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// A nonland card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// `run`, choosing player `q` wherever one can be chosen.
fn choosing(q: usize) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let a = Action::ChoosePlayer(q);
        if l.contains(&a) {
            a
        } else {
            l[0]
        }
    }
}

fn block(g: &mut Game, blocker: ObjId, attacker: ObjId) {
    act(g, Action::Block { blocker, attacker });
}

fn to_blocks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(g, Action::PassPriority);
    }
}

#[test]
fn every_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_ATTACK2_SCRIPTED {
        supported(name);
    }
}

// ---- Blazing Archon ----

#[test]
fn blazing_archon_protects_the_player_not_their_planeswalkers() {
    let mut g = multi(4);
    put(&mut g, 1, "Blazing Archon");
    let walker = put(&mut g, 1, "Garruk Wildspeaker");
    g.objects[walker.0 as usize].loyalty = 3;
    let bears = put(&mut g, 0, "Grizzly Bears");
    to_attacks(&mut g, 0);
    assert!(!legal(&g, Action::AttackPlayer(bears, 1)));
    assert!(legal(&g, Action::AttackPlayer(bears, 2)));
    assert!(legal(&g, Action::AttackPlayer(bears, 3)));
    assert!(legal(&g, Action::AttackPlaneswalker(bears, walker)));
    // Its controller's own creatures attack as usual.
    let theirs = put(&mut g, 1, "Grizzly Bears");
    to_attacks(&mut g, 1);
    assert!(legal(&g, Action::AttackPlayer(theirs, 0)));
}

#[test]
fn blazing_archon_with_two_players() {
    let mut g = game2();
    put(&mut g, 1, "Blazing Archon");
    let bears = put(&mut g, 0, "Grizzly Bears");
    to_attacks(&mut g, 0);
    assert!(!legal(&g, Action::Attack(bears)));
    assert!(legal(&g, Action::FinishAttacks));
    assert!(g.apply(Action::Attack(bears)).is_err());
}

// ---- Survival Cache ----

#[test]
fn survival_cache_draws_with_more_life_than_any_one_opponent() {
    for (mine, theirs, draws) in [
        (40, [90, 41, 90], 1),
        (40, [42, 42, 42], 0),
        (10, [40, 40, 40], 0),
    ] {
        let mut g = multi(4);
        g.players[0].life = mine;
        for q in 1..4 {
            g.players[q].life = theirs[q - 1];
        }
        let cache = hand(&mut g, 0, "Survival Cache");
        let before = g.players[0].hand.len();
        cast_with(&mut g, cache, first);
        assert_eq!(g.players[0].life, mine + 2);
        assert_eq!(g.players[0].hand.len(), before - 1 + draws);
        assert_eq!(zone(&g, cache), Zone::Exile, "rebound");
    }
}

// ---- Siege Behemoth ----

#[test]
fn siege_behemoth_lets_each_attacker_ignore_its_blockers() {
    // (Behemoth attacks, the answer, player 1's life after)
    for (attacks, yes, left) in [(true, true, 40 - 7 - 2), (true, false, 40 - 7), (false, true, 40)] {
        let mut g = game2();
        let behemoth = put(&mut g, 0, "Siege Behemoth");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let turtle = put(&mut g, 1, "Aegis Turtle");
        if attacks {
            attack(&mut g, &[(behemoth, 1), (bears, 1)]);
        } else {
            attack(&mut g, &[(bears, 1)]);
        }
        to_blocks(&mut g);
        block(&mut g, turtle, bears);
        act(&mut g, Action::FinishBlocks);
        let mut asked = 0;
        while g.step != Step::Main2 {
            let a = match &g.decision {
                Some(Decision::AssignAsThoughUnblocked { card, .. }) => {
                    assert_eq!(*card, bears);
                    asked += 1;
                    if yes {
                        Action::Yes
                    } else {
                        Action::No
                    }
                }
                _ => Action::PassPriority,
            };
            act(&mut g, a);
        }
        assert_eq!(asked, attacks as i32);
        assert_eq!(g.players[1].life, left);
    }
}

// ---- Desolation Giant ----

#[test]
fn desolation_giant_destroys_yours_or_kicked_everyones() {
    for (kicked, respond_first) in [(false, false), (true, false), (true, true)] {
        let mut g = multi(4);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
        let giant = hand(&mut g, 0, "Desolation Giant");
        act(
            &mut g,
            if kicked {
                Action::CastKicked(giant)
            } else {
                Action::Cast(giant)
            },
        );
        while zone(&g, giant) == Zone::Stack {
            act(&mut g, Action::PassPriority);
        }
        if respond_first {
            respond(&mut g, "Murder", giant); // it remembers that it was kicked
        }
        settle(&mut g);
        assert_eq!(zone(&g, mine), Zone::Graveyard);
        let all = if kicked {
            Zone::Graveyard
        } else {
            Zone::Battlefield
        };
        assert!(theirs.iter().all(|&x| zone(&g, x) == all));
        assert_eq!(zone(&g, giant) == Zone::Battlefield, !respond_first);
    }
}

// ---- Read the Runes ----

#[test]
fn read_the_runes_takes_a_card_or_a_permanent_for_each_card_drawn() {
    let mut g = multi(4);
    let runes = hand(&mut g, 0, "Read the Runes");
    let keep = hand(&mut g, 0, "Grizzly Bears");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let before = g.players[0].hand.len();
    act(&mut g, Action::CastX(runes, 3));
    let mut picks = vec![bears, keep];
    let mut asked = 0;
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert_eq!(g.pending, Pending::Decide(0));
        assert!(!l.contains(&Action::Pick(theirs)) && !l.contains(&Action::No));
        asked += 1;
        if picks.is_empty() {
            Action::Pick(g.players[0].hand[0])
        } else {
            Action::Pick(picks.remove(0))
        }
    });
    assert_eq!(asked, 3);
    assert_eq!(
        (zone(&g, bears), zone(&g, keep)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    // Cast one, drew three, discarded two.
    assert_eq!(g.players[0].hand.len(), before - 1 + 3 - 2);
}

// ---- Mystic Barrier ----

#[test]
fn mystic_barrier_lets_everyone_attack_only_the_last_chosen_way() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let barrier = hand(&mut g, 0, "Mystic Barrier");
    cast_with(&mut g, barrier, yes_or_first); // left: the next player in turn order
    let open = |g: &Game, p: usize| -> Vec<usize> {
        (0..4)
            .filter(|&q| legal(g, Action::AttackPlayer(bears[p], q)))
            .collect()
    };
    for p in 0..4 {
        to_attacks(&mut g, p);
        assert_eq!(open(&g, p), vec![(p + 1) % 4]);
    }
    // Your next upkeep: the other way.
    advance(&mut g, |g| {
        g.active == 0 && matches!(g.pending, Pending::Decide(0))
    });
    act(&mut g, Action::No);
    for p in 0..4 {
        to_attacks(&mut g, p);
        assert_eq!(open(&g, p), vec![(p + 3) % 4]);
    }
}

// ---- War Cadence ----

#[test]
fn war_cadence_taxes_each_blocker_this_turn() {
    let mut g = multi(4);
    let cadence = put(&mut g, 0, "War Cadence");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let walls: Vec<ObjId> = (0..2).map(|_| put(&mut g, 2, "Aegis Turtle")).collect();
    // Player 2 has three untapped lands: enough for one blocker at {2}, not for two.
    let lands: Vec<ObjId> = g.permanents(2).filter(|&x| g.def_of(x).types.land).collect();
    for &l in &lands[3..] {
        g.objects[l.0 as usize].tapped = true;
    }
    let x2 = g.legal_actions().into_iter().find(|a| match *a {
        Action::ActivateX { id, x, .. } => id == cadence && x == 2,
        _ => false,
    });
    act(&mut g, x2.expect("{X}{R} with X = 2"));
    settle(&mut g);
    attack(&mut g, &[(bears, 2)]);
    to_blocks(&mut g);
    block(&mut g, walls[0], bears);
    assert!(!legal(
        &g,
        Action::Block {
            blocker: walls[1],
            attacker: bears
        }
    ));
    act(&mut g, Action::FinishBlocks);
    let untapped = lands.iter().filter(|&&l| !g.obj(l).tapped).count();
    assert_eq!(untapped, 1, "paid {{2}}");
}

// ---- True-Name Nemesis ----

#[test]
fn true_name_nemesis_is_protected_from_the_chosen_player_only() {
    let mut g = multi(4);
    let nemesis = hand(&mut g, 0, "True-Name Nemesis");
    act(&mut g, Action::Cast(nemesis));
    while !matches!(g.pending, Pending::Decide(0)) {
        act(&mut g, Action::PassPriority);
    }
    let all: Vec<Action> = (0..4).map(Action::ChoosePlayer).collect();
    assert_eq!(g.legal_actions(), all);
    act(&mut g, Action::ChoosePlayer(2));
    assert_eq!(g.pending, Pending::Priority(0));

    let blockers = [1, 2].map(|q| put(&mut g, q, "Aegis Turtle"));
    let murders = [1, 2].map(|q| hand(&mut g, q, "Murder"));
    for (i, q) in [(0, 1), (1, 2)] {
        while g.pending != Pending::Priority(q) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Cast(murders[i]));
        assert_eq!(object_targets(&g).contains(&nemesis), q == 1);
        act(&mut g, Action::Target(at(blockers[i])));
        while !g.items.is_empty() {
            act(&mut g, Action::PassPriority);
        }
    }
    let walls = [1, 2].map(|q| put(&mut g, q, "Aegis Turtle"));
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[nemesis.0 as usize].since_turn = 0;
    for (wall, q) in [(walls[1], 2), (walls[0], 1)] {
        to_attacks(&mut g, 0);
        act(&mut g, Action::AttackPlayer(nemesis, q));
        act(&mut g, Action::AttackPlayer(bears, q)); // someone they can block
        act(&mut g, Action::FinishAttacks);
        to_blocks(&mut g);
        let b = Action::Block {
            blocker: wall,
            attacker: nemesis,
        };
        assert_eq!(legal(&g, b), q == 1);
        act(&mut g, Action::FinishBlocks);
        advance(&mut g, |g| g.active != 0);
    }
}

#[test]
fn true_name_nemesis_chooses_again_however_it_enters() {
    let mut g = multi(4);
    let nemesis = hand(&mut g, 0, "True-Name Nemesis");
    cast_with(&mut g, nemesis, choosing(1));
    while g.pending != Pending::Priority(0) {
        act(&mut g, choosing(1)(&g));
    }
    let shift = hand(&mut g, 0, "Cloudshift");
    act(&mut g, Action::Cast(shift));
    act(&mut g, Action::Target(at(nemesis)));
    while !matches!(g.pending, Pending::Decide(0)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::ChoosePlayer(3));
    put(&mut g, 1, "Aegis Turtle");
    let murder = hand(&mut g, 1, "Murder");
    while g.pending != Pending::Priority(1) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(murder));
    assert!(object_targets(&g).contains(&nemesis), "player 1 no longer");
}

// ---- "If you cast it from your hand" ----

#[test]
fn angel_of_the_dire_hour_exiles_the_attackers() {
    let mut g = multi(4);
    let attackers = [0, 1].map(|_| put(&mut g, 1, "Grizzly Bears"));
    let home = put(&mut g, 1, "Aegis Turtle");
    to_attacks(&mut g, 1);
    act(&mut g, Action::AttackPlayer(attackers[0], 0));
    act(&mut g, Action::AttackPlayer(attackers[1], 2));
    act(&mut g, Action::FinishAttacks);
    let angel = hand(&mut g, 0, "Angel of the Dire Hour");
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(angel));
    while !g.items.is_empty() || zone(&g, angel) != Zone::Battlefield {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(attackers.map(|a| zone(&g, a)), [Zone::Exile; 2]);
    assert_eq!(zone(&g, home), Zone::Battlefield);
}

#[test]
fn breaching_leviathan_taps_and_holds_nonblue_creatures() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let looter = put(&mut g, 1, "Merfolk Looter");
    let leviathan = hand(&mut g, 0, "Breaching Leviathan");
    cast_with(&mut g, leviathan, first);
    assert!(bears.iter().all(|&x| g.obj(x).tapped));
    assert!(!g.obj(looter).tapped && !g.obj(leviathan).tapped);
    let turn = g.turn;
    for q in 1..4 {
        turn_of(&mut g, turn + q as u32, q);
        assert!(g.obj(bears[q]).tapped, "seat {q}'s next untap step");
    }
    for q in 0..4 {
        turn_of(&mut g, turn + 4 + q as u32, q);
        assert_eq!(g.obj(bears[q]).tapped, q == 0, "seat 0's first is this one");
    }
}

#[test]
fn breaching_leviathan_not_cast_from_hand_does_nothing() {
    let mut g = multi(4);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let leviathan = graveyard(&mut g, 0, "Breaching Leviathan");
    let zombify = hand(&mut g, 0, "Zombify");
    cast_with(&mut g, zombify, pick(vec![at(leviathan)]));
    assert_eq!(zone(&g, leviathan), Zone::Battlefield);
    assert!(!g.obj(bears).tapped);
}

// ---- Xantcha, Sleeper Agent ----

#[test]
fn xantcha_attacks_everyone_but_her_owner() {
    let mut g = multi(4);
    let xantcha = hand(&mut g, 0, "Xantcha, Sleeper Agent");
    cast_with(&mut g, xantcha, choosing(2));
    while g.pending != Pending::Priority(0) {
        act(&mut g, choosing(2)(&g));
    }
    assert_eq!((g.obj(xantcha).controller, g.obj(xantcha).owner), (2, 0));

    // Any player may activate her: player 1 draws, her controller loses the life.
    while g.pending != Pending::Priority(1) {
        act(&mut g, Action::PassPriority);
    }
    let cards = g.players[1].hand.len();
    act(&mut g, Action::Activate(xantcha, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(g.players[1].hand.len(), cards + 1);

    let walker = put(&mut g, 0, "Garruk Wildspeaker");
    g.objects[walker.0 as usize].loyalty = 3;
    to_attacks(&mut g, 2);
    assert!(!legal(&g, Action::AttackPlayer(xantcha, 0)));
    assert!(!legal(&g, Action::AttackPlaneswalker(xantcha, walker)));
    assert!(legal(&g, Action::AttackPlayer(xantcha, 1)));
    assert!(legal(&g, Action::AttackPlayer(xantcha, 3)));
    assert!(!legal(&g, Action::FinishAttacks), "she attacks if able");
}

#[test]
fn xantcha_with_two_players_cannot_attack() {
    let mut g = game2();
    let xantcha = hand(&mut g, 0, "Xantcha, Sleeper Agent");
    cast_with(&mut g, xantcha, first);
    assert_eq!(g.obj(xantcha).controller, 1);
    advance(&mut g, |g| {
        assert!(!legal(g, Action::Attack(xantcha)));
        g.active == 1 && g.step == Step::Main2
    });
}

#[test]
fn xantchas_last_controller_loses_the_life() {
    let mut g = multi(4);
    let xantcha = hand(&mut g, 0, "Xantcha, Sleeper Agent");
    cast_with(&mut g, xantcha, choosing(3));
    while g.pending != Pending::Priority(0) {
        act(&mut g, choosing(3)(&g));
    }
    act(&mut g, Action::Activate(xantcha, 0));
    respond(&mut g, "Murder", xantcha);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 40, 38]);
}

// ---- Jace, Architect of Thought ----

fn jace(g: &mut Game, loyalty: i32) -> ObjId {
    let jace = put(g, 0, "Jace, Architect of Thought");
    g.objects[jace.0 as usize].loyalty = loyalty;
    jace
}

#[test]
fn jace_shrinks_each_opponents_attackers_until_your_next_turn() {
    let mut g = multi(4);
    let jace = jace(&mut g, 4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    act(&mut g, Action::Loyalty(jace, 0));
    settle(&mut g);
    assert_eq!(g.obj(jace).loyalty, 5);
    attack(&mut g, &[(bears[0], 1)]);
    settle(&mut g);
    assert_eq!(g.power(bears[0]), 2, "yours don't shrink");
    // Whoever they attack.
    for (p, q) in [(1, 2), (2, 0), (3, 1)] {
        to_attacks(&mut g, p);
        act(&mut g, Action::AttackPlayer(bears[p], q));
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        assert_eq!((g.power(bears[p]), g.toughness(bears[p])), (1, 2), "seat {p}");
    }
    to_attacks(&mut g, 1); // past your next turn
    act(&mut g, Action::AttackPlayer(bears[1], 2));
    act(&mut g, Action::FinishAttacks);
    assert!(g.items.is_empty() && g.power(bears[1]) == 2);
}

#[test]
fn jaces_piles_are_made_by_an_opponent_and_taken_by_you() {
    for take_first in [true, false] {
        let mut g = multi(4);
        let jace = jace(&mut g, 4);
        let cards = ["Shock", "Opt", "Grizzly Bears"].map(|n| on_top(&mut g, 0, n));
        act(&mut g, Action::Loyalty(jace, 1));
        let mut piled = 0;
        run(&mut g, |g| {
            let l = g.legal_actions();
            match g.pending {
                Pending::Decide(0) if l.contains(&Action::ChoosePlayer(2)) => Action::ChoosePlayer(2),
                Pending::Decide(2) => {
                    piled += 1; // the Bears, on top, alone in the first pile
                    if piled == 1 {
                        Action::Yes
                    } else {
                        Action::No
                    }
                }
                Pending::Decide(0) if l.contains(&Action::Yes) => {
                    if take_first {
                        Action::Yes
                    } else {
                        Action::No
                    }
                }
                _ => l[0],
            }
        });
        assert_eq!(piled, 3);
        let (hand, bottom): (Vec<ObjId>, Vec<ObjId>) = if take_first {
            (vec![cards[2]], vec![cards[0], cards[1]])
        } else {
            (vec![cards[0], cards[1]], vec![cards[2]])
        };
        assert!(hand.iter().all(|&c| zone(&g, c) == Zone::Hand));
        let library = &g.players[0].library;
        assert!(bottom.iter().all(|c| library[..bottom.len()].contains(c)));
    }
}

#[test]
fn jace_casts_a_card_from_each_library() {
    let mut g = multi(4);
    let jace = jace(&mut g, 8);
    let cards: Vec<ObjId> = (0..4).map(|q| on_top(&mut g, q, "Grizzly Bears")).collect();
    act(&mut g, Action::Loyalty(jace, 2));
    let mut searched = 0;
    while !matches!(g.pending, Pending::FreeCast(0)) {
        let a = match g.pending {
            Pending::Decide(p) => {
                assert_eq!(p, 0, "you search every library");
                let l = g.legal_actions();
                // Nonland cards of that one library, or none.
                assert_eq!(l, vec![Action::Pick(cards[searched]), Action::No]);
                searched += 1;
                if searched == 3 {
                    Action::No
                } else {
                    l[0]
                }
            }
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(searched, 4);
    assert_eq!(zone(&g, cards[2]), Zone::Library);
    for q in [0, 1, 3] {
        assert!(legal(&g, Action::Cast(cards[q])));
    }
    act(&mut g, Action::Cast(cards[1]));
    while zone(&g, cards[1]) == Zone::Stack {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(zone(&g, cards[1]), Zone::Battlefield);
    assert_eq!(g.obj(cards[1]).controller, 0);
}

// Off until the engine keeps triggers no definition lists when a copy leaves: `move_to` drops every
// waiting trigger of a copied, transformed or melded permanent that leaves (game.rs, twice, and
// `lpx_left_battlefield`), and Jace's are among them. His +1 outlives him, so its source can be a copy
// again by then, of anything; and it can die between the attack and the stack, in the state-based
// actions before players get priority. Here Sword of the Paruns' +0/+2 ends as its creature attacks.
//
// #[test]
// fn jaces_triggers_stay_when_their_source_a_copy_leaves_as_they_wait() {
//     let mut g = multi(4);
//     let original = jace(&mut g, 4);
//     let bears: Vec<ObjId> = (0..2).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
//     let spark = hand(&mut g, 0, "Spark Double");
//     let copying = |x: ObjId| {
//         move |g: &Game| {
//             let l = g.legal_actions();
//             let a = Action::Pick(x);
//             if l.contains(&a) { a } else { yes_or_first(g) }
//         }
//     };
//     cast_with(&mut g, spark, copying(original));
//     act(&mut g, Action::Loyalty(spark, 0));
//     settle(&mut g);
//     let back = hand(&mut g, 0, "Into the Roil");
//     cast_with(&mut g, back, pick(vec![at(spark)]));
//     assert_eq!(zone(&g, spark), Zone::Hand);
//     cast_with(&mut g, spark, copying(bears[0]));
//     assert_eq!((g.def_of(spark).name.as_str(), g.toughness(spark)), ("Grizzly Bears", 3));
//     // Seat 0's Sword on seat 1's creature.
//     let sword = put(&mut g, 0, "Sword of the Paruns");
//     let zcc = g.obj(bears[1]).zcc;
//     g.objects[sword.0 as usize].attached_to = Some((bears[1], zcc));
//     to_attacks(&mut g, 1);
//     g.objects[spark.0 as usize].damage = 3;
//     assert_eq!(g.toughness(spark), 5);
//     act(&mut g, Action::AttackPlayer(bears[1], 2));
//     act(&mut g, Action::FinishAttacks);
//     assert_eq!(zone(&g, spark), Zone::Graveyard, "the Sword's creature is tapped");
//     settle(&mut g);
//     assert_eq!(g.power(bears[1]), 1, "the trigger waited and resolved");
// }

// ---- Sleep ----

#[test]
fn sleep_taps_and_holds_the_target_players_creatures() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let sleep = hand(&mut g, 0, "Sleep");
    cast_with(&mut g, sleep, pick(vec![Target::Player(2)]));
    assert_eq!(
        bears.iter().map(|&x| g.obj(x).tapped).collect::<Vec<_>>(),
        [false, false, true, false]
    );
    let turn = g.turn;
    turn_of(&mut g, turn + 2, 2);
    assert!(g.obj(bears[2]).tapped);
    turn_of(&mut g, turn + 6, 2);
    assert!(!g.obj(bears[2]).tapped);
}

// ---- After the review of 9a88f899 ----

/// A True-Name Nemesis of seat 0's that has protection from seat `q`, on seat 0's turn.
fn nemesis_against(g: &mut Game, q: usize) -> ObjId {
    let nemesis = hand(g, 0, "True-Name Nemesis");
    cast_with(g, nemesis, choosing(q));
    while g.pending != Pending::Priority(0) {
        act(g, choosing(q)(g));
    }
    assert_eq!(zone(g, nemesis), Zone::Battlefield);
    nemesis
}

fn until_priority(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
}

/// CR 702.16k: "can't be targeted by spells or abilities the specified player controls".
#[test]
fn true_name_nemesis_and_another_players_copy_of_a_spell() {
    for named in [1, 2] {
        let mut g = multi(4);
        let nemesis = nemesis_against(&mut g, named);
        let turtle = put(&mut g, 3, "Aegis Turtle");
        until_priority(&mut g, 1);
        let murder = hand(&mut g, 1, "Murder");
        act(&mut g, Action::Cast(murder));
        assert_eq!(object_targets(&g).contains(&nemesis), named != 1);
        act(&mut g, Action::Target(at(turtle)));
        until_priority(&mut g, 2);
        let copy = hand(&mut g, 2, "Reverberate");
        act(&mut g, Action::Cast(copy));
        act(&mut g, Action::Target(at(murder)));
        while g.pending != Pending::ChooseTarget(2) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(object_targets(&g).contains(&nemesis), named != 2, "seat 2's copy");
        let to = if named == 2 { turtle } else { nemesis };
        act(&mut g, Action::Target(at(to)));
        settle(&mut g);
        assert_eq!(zone(&g, nemesis) == Zone::Battlefield, named == 2);
    }
}

/// The ability is the player's who sacrificed it, though the card is another's.
#[test]
fn true_name_nemesis_and_a_borrowed_creature_that_was_sacrificed() {
    for named in [1, 2] {
        let mut g = multi(4);
        let nemesis = nemesis_against(&mut g, named);
        let fanatic = put(&mut g, 1, "Mogg Fanatic");
        g.objects[fanatic.0 as usize].controller = 2;
        until_priority(&mut g, 2);
        act(&mut g, Action::Activate(fanatic, 0));
        assert_eq!(g.pending, Pending::ChooseTarget(2));
        assert_eq!(object_targets(&g).contains(&nemesis), named != 2);
        if named == 1 {
            act(&mut g, Action::Target(at(nemesis)));
            settle(&mut g);
            assert_eq!(zone(&g, fanatic), Zone::Graveyard);
            assert_eq!(zone(&g, nemesis), Zone::Graveyard, "1 damage from seat 2");
        }
    }
}

#[test]
fn true_name_nemesis_damage_auras_and_equipment() {
    // Slagstorm's 3 damage to each creature, from the player named or another.
    for named in [0, 2] {
        let mut g = multi(4);
        let nemesis = nemesis_against(&mut g, named);
        let bears = put(&mut g, 2, "Grizzly Bears");
        let storm = hand(&mut g, 0, "Slagstorm");
        let each_creature = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(*a, Action::CastModal(c, 0) if c == storm))
            .expect("its first mode");
        act(&mut g, each_creature);
        settle(&mut g);
        assert_eq!(zone(&g, bears), Zone::Graveyard);
        assert_eq!(zone(&g, nemesis) == Zone::Battlefield, named == 0);
    }
    // Seat 1's and seat 2's Aura and Equipment on it, protected from seat 2.
    let mut g = multi(4);
    let nemesis = nemesis_against(&mut g, 2);
    let zcc = g.obj(nemesis).zcc;
    let [aura1, aura2] = [1, 2].map(|q| put(&mut g, q, "Pacifism"));
    let [gear1, gear2] = [1, 2].map(|q| put(&mut g, q, "Bonesplitter"));
    for x in [aura1, aura2, gear1, gear2] {
        g.objects[x.0 as usize].attached_to = Some((nemesis, zcc));
    }
    act(&mut g, Action::PassPriority);
    assert_eq!(
        (zone(&g, aura1), zone(&g, aura2)),
        (Zone::Battlefield, Zone::Graveyard)
    );
    let on = Some((nemesis, zcc));
    assert_eq!((g.obj(gear1).attached_to, g.obj(gear2).attached_to), (on, None));
    assert_eq!(zone(&g, gear2), Zone::Battlefield);
}

/// Puts `name` under the whole of `p`'s library.
fn at_bottom(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = on_top(g, p, name);
    let library = &mut g.players[p].library;
    library.retain(|&x| x != c);
    library.insert(0, c);
    c
}

/// Aven Mindcensor: "that player searches the top four cards of that library instead".
#[test]
fn aven_mindcensor_and_jaces_search_of_each_library() {
    let mut g = multi(4);
    let jace = jace(&mut g, 8);
    put(&mut g, 3, "Aven Mindcensor");
    let low: Vec<ObjId> = (0..4).map(|q| at_bottom(&mut g, q, "Serra Angel")).collect();
    let high: Vec<ObjId> = (0..4).map(|q| on_top(&mut g, q, "Grizzly Bears")).collect();
    act(&mut g, Action::Loyalty(jace, 2));
    for q in 0..4 {
        while !matches!(g.pending, Pending::Decide(_)) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(
            g.legal_actions(),
            [Action::Pick(high[q]), Action::No],
            "library {q}"
        );
        act(&mut g, Action::Pick(high[q]));
    }
    assert!(high.iter().all(|&c| zone(&g, c) == Zone::Exile));
    assert!(low.iter().all(|&c| zone(&g, c) == Zone::Library));
}

#[test]
fn aven_mindcensor_and_bribery() {
    // Seat 1's, seat 0's own, and none.
    for (censor, all) in [(Some(1), false), (Some(0), true), (None, true)] {
        let mut g = multi(4);
        if let Some(q) = censor {
            put(&mut g, q, "Aven Mindcensor");
        }
        let low = at_bottom(&mut g, 2, "Serra Angel");
        let high = on_top(&mut g, 2, "Grizzly Bears");
        let mine = on_top(&mut g, 0, "Grizzly Bears");
        let bribery = hand(&mut g, 0, "Bribery");
        act(&mut g, Action::Cast(bribery));
        act(&mut g, Action::Target(Target::Player(2)));
        while !matches!(g.pending, Pending::Decide(0)) {
            act(&mut g, Action::PassPriority);
        }
        assert!(legal(&g, Action::Pick(high)) && !legal(&g, Action::Pick(mine)));
        assert_eq!(legal(&g, Action::Pick(low)), all, "{censor:?}");
        act(&mut g, Action::Pick(high));
        assert_eq!((zone(&g, high), g.obj(high).controller), (Zone::Battlefield, 0));
    }
}

/// Leonin Arbiter: not paid for the first library, paid for the second, and so for the rest.
#[test]
fn leonin_arbiter_asks_again_for_the_next_library() {
    let mut g = multi(4);
    let jace = jace(&mut g, 8);
    put(&mut g, 1, "Leonin Arbiter");
    let cards: Vec<ObjId> = (0..4).map(|q| on_top(&mut g, q, "Grizzly Bears")).collect();
    act(&mut g, Action::Loyalty(jace, 2));
    let mut asked = 0;
    let mut offered = Vec::new();
    while !matches!(g.pending, Pending::FreeCast(0)) {
        let a = match (&g.pending, &g.decision) {
            (Pending::Decide(_), Some(Decision::MayPay { .. })) => {
                asked += 1;
                if asked == 1 {
                    Action::No
                } else {
                    Action::Yes
                }
            }
            (Pending::Decide(_), _) => {
                offered.push(g.legal_actions());
                first(&g)
            }
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(asked, 2);
    let mut want = vec![vec![Action::No]];
    want.extend((1..4).map(|q| vec![Action::Pick(cards[q]), Action::No]));
    assert_eq!(offered, want);
}

/// The piles as the pending decision has them: (still to go, pile A, pile B).
fn piles(g: &Game) -> (Vec<ObjId>, Vec<ObjId>, Vec<ObjId>) {
    match &g.decision {
        Some(Decision::SplitPiles { rest, a, b, .. }) => (rest.clone(), a.clone(), b.clone()),
        Some(Decision::ChoosePile { a, b, .. }) => (Vec::new(), a.clone(), b.clone()),
        d => panic!("no piles: {d:?}"),
    }
}

#[test]
fn jaces_three_cards_are_revealed_before_an_opponent_is_chosen() {
    let mut g = multi(4);
    let jace = jace(&mut g, 4);
    let mut top = ["Shock", "Opt", "Grizzly Bears"].map(|n| on_top(&mut g, 0, n));
    top.reverse();
    act(&mut g, Action::Loyalty(jace, 1));
    assert!(g.w4c_attack2_revealed().is_empty(), "not before it resolves");
    while !matches!(g.pending, Pending::Decide(0)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.legal_actions(), [1, 2, 3].map(Action::ChoosePlayer));
    assert_eq!(g.w4c_attack2_revealed(), top);
    act(&mut g, Action::ChoosePlayer(2));
    // Seat 2 sees all three, and both piles as they grow.
    assert_eq!(g.pending, Pending::Decide(2));
    assert_eq!(piles(&g), (top.to_vec(), vec![], vec![]));
    act(&mut g, Action::No);
    assert_eq!(piles(&g), (top[1..].to_vec(), vec![], vec![top[0]]));
    act(&mut g, Action::Yes);
    // Seat 2 leaves: seat 0 chooses another opponent, who separates all three (CR 800.4g).
    let mut left = g.clone();
    left.concede(2);
    assert_eq!(left.pending, Pending::Decide(0));
    assert_eq!(left.legal_actions(), [1, 3].map(Action::ChoosePlayer));
    assert_eq!(left.w4c_attack2_revealed(), top);
    act(&mut left, Action::ChoosePlayer(3));
    assert_eq!(left.pending, Pending::Decide(3));
    assert_eq!(piles(&left), (top.to_vec(), vec![], vec![]));
    for _ in 0..3 {
        act(&mut left, Action::Yes);
    }
    for (mut g, [a, b]) in [
        (g.clone(), [vec![top[1], top[2]], vec![top[0]]]),
        (left, [top.to_vec(), vec![]]),
    ] {
        if g.pending == Pending::Decide(2) {
            act(&mut g, Action::Yes);
        }
        assert_eq!(g.pending, Pending::Decide(0), "Jace's controller takes a pile");
        assert_eq!(piles(&g), (vec![], a.clone(), b.clone()));
        act(&mut g, Action::No);
        assert!(b.iter().all(|&c| zone(&g, c) == Zone::Hand));
        assert!(a.iter().all(|&c| zone(&g, c) == Zone::Library));
        if let Some(Decision::BottomOrder { cards }) = &g.decision {
            assert_eq!(cards.len(), a.len());
        } else {
            panic!("they go to the bottom in any order: {:?}", g.pending);
        }
        settle(&mut g);
        assert!(a.iter().all(|c| g.players[0].library[..a.len()].contains(c)));
    }
}

/// A battle that seat `p` controls and seat `protector` protects.
fn battle(g: &mut Game, p: usize, protector: usize) -> ObjId {
    let b = put(g, p, "Invasion of Ikoria // Zilortha, Apex of Ikoria");
    let zcc = g.obj(b).zcc;
    g.objects[b.0 as usize].defense = 6;
    g.protectors.retain(|e| e.0 != b);
    g.protectors.push((b, zcc, protector));
    assert_eq!(g.battle_protector(b), Some(protector));
    b
}

#[test]
fn xantcha_may_attack_a_battle_her_owner_protects() {
    for n in [2, 4] {
        let mut g = multi(n);
        let xantcha = put(&mut g, 0, "Xantcha, Sleeper Agent");
        g.objects[xantcha.0 as usize].controller = 1;
        let walker = put(&mut g, 0, "Garruk Wildspeaker");
        g.objects[walker.0 as usize].loyalty = 3;
        let siege = battle(&mut g, 1, 0);
        to_attacks(&mut g, 1);
        let at_owner = if n == 2 {
            Action::Attack(xantcha)
        } else {
            Action::AttackPlayer(xantcha, 0)
        };
        assert!(!legal(&g, at_owner));
        assert!(g.clone().apply(at_owner).is_err());
        assert!(!legal(&g, Action::AttackPlaneswalker(xantcha, walker)));
        assert!(legal(&g, Action::AttackPlaneswalker(xantcha, siege)));
        assert!(
            !legal(&g, Action::FinishAttacks),
            "{n} seats: she attacks if able"
        );
        act(&mut g, Action::AttackPlaneswalker(xantcha, siege));
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.obj(siege).defense, 1, "{n} seats");
        assert_eq!(g.players[0].life, 40);
    }
}

/// "Those creatures don't untap during that player's next untap step."
#[test]
fn sleep_holds_only_in_that_players_untap_step() {
    let mut g = multi(4);
    let [kept, taken] = [0, 1].map(|_| put(&mut g, 2, "Grizzly Bears"));
    let sleep = hand(&mut g, 0, "Sleep");
    cast_with(&mut g, sleep, pick(vec![Target::Player(2)]));
    assert!(g.obj(kept).tapped && g.obj(taken).tapped);
    let turn = g.turn;
    g.objects[taken.0 as usize].controller = 1;
    turn_of(&mut g, turn + 1, 1);
    assert!(!g.obj(taken).tapped, "seat 1's untap step isn't seat 2's");
    assert!(g.obj(kept).tapped);
    turn_of(&mut g, turn + 2, 2);
    assert!(g.obj(kept).tapped);
    // Seat 2's step is over: nothing holds it for whoever has it next.
    g.objects[kept.0 as usize].controller = 3;
    turn_of(&mut g, turn + 3, 3);
    assert!(!g.obj(kept).tapped);
}

#[test]
fn war_cadence_counts_each_defenders_own_blockers_and_ends_with_the_turn() {
    let mut g = multi(4);
    let cadence = put(&mut g, 0, "War Cadence");
    let bears = [0, 1].map(|_| put(&mut g, 0, "Grizzly Bears"));
    let walls = [1, 2].map(|q| [0, 1].map(|_| put(&mut g, q, "Aegis Turtle")));
    let theirs = put(&mut g, 1, "Grizzly Bears");
    // Two untapped lands each: one blocker at {2}.
    for q in [1, 2] {
        let lands: Vec<ObjId> = g.permanents(q).filter(|&x| g.def_of(x).types.land).collect();
        for &l in &lands[2..] {
            g.objects[l.0 as usize].tapped = true;
        }
    }
    let x2 = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::ActivateX { id, x: 2, .. } if id == cadence));
    act(&mut g, x2.expect("{X}{R} with X = 2"));
    settle(&mut g);
    attack(&mut g, &[(bears[0], 1), (bears[1], 2)]);
    for (i, q) in [(0, 1), (1, 2)] {
        while g.pending != Pending::DeclareBlockers(q) {
            act(&mut g, Action::PassPriority);
        }
        let with = |blocker| Action::Block {
            blocker,
            attacker: bears[i],
        };
        assert!(legal(&g, with(walls[i][0])), "seat {q} pays for its own only");
        act(&mut g, with(walls[i][0]));
        assert!(!legal(&g, with(walls[i][1])));
        act(&mut g, Action::FinishBlocks);
    }
    // The next turn: seat 2, with nothing to pay with, blocks twice.
    to_attacks(&mut g, 1);
    act(&mut g, Action::AttackPlayer(theirs, 2));
    act(&mut g, Action::FinishAttacks);
    let lands: Vec<ObjId> = g.permanents(2).filter(|&x| g.def_of(x).types.land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = true;
    }
    to_blocks(&mut g);
    for w in walls[1] {
        block(&mut g, w, theirs);
    }
    act(&mut g, Action::FinishBlocks);
}

/// CR 508.4: tokens put onto the battlefield attacking never attacked, but they are attacking.
#[test]
fn creatures_put_onto_the_battlefield_attacking() {
    let mut g = multi(4);
    let jace = jace(&mut g, 4);
    act(&mut g, Action::Loyalty(jace, 0));
    settle(&mut g);
    let hero = put(&mut g, 1, "Hero of Bladehold");
    to_attacks(&mut g, 1);
    act(&mut g, Action::AttackPlayer(hero, 2));
    act(&mut g, Action::FinishAttacks);
    let shrinks = |g: &Game| g.items.iter().filter(|i| i.source == jace).count();
    let mut most = shrinks(&g);
    while !g.items.is_empty() || g.pending != Pending::Priority(0) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
        most = most.max(shrinks(&g));
    }
    assert_eq!(most, 1, "for the Hero, not for the tokens");
    assert_eq!(g.power(hero), 2);
    let soldiers = tokens(&g, 1, "Soldier");
    assert_eq!(soldiers.len(), 2);
    assert!(soldiers.iter().all(|&x| g.power(x) >= 1));
    // Angel of the Dire Hour exiles all three.
    let angel = hand(&mut g, 0, "Angel of the Dire Hour");
    cast_with(&mut g, angel, first);
    assert_eq!(zone(&g, hero), Zone::Exile);
    assert!(tokens(&g, 1, "Soldier").is_empty());
}
