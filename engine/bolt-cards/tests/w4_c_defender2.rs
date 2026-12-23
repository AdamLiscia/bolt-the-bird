//! Engine lane defender2: effects on a player who has left the game since (CR 800.4), more than two
//! players. Helpers from tests/w4_c_defender.rs.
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

fn lands(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.types_of(x).land).count()
}

// ---- "That player" (`Who::Seat`, `Recipient::Seat`) has left ----

#[test]
fn a_player_who_left_is_dealt_no_more_damage() {
    // Sign in Blood leaves seat 2 at 1 life with two Underworld Dreams triggers waiting: the first
    // kills, the second finds nobody. Exquisite Blood counts what they lost: 2 and 1.
    let mut g = multi(4);
    put(&mut g, 0, "Underworld Dreams");
    put(&mut g, 0, "Exquisite Blood");
    g.players[2].life = 3;
    let sign = hand(&mut g, 0, "Sign in Blood");
    act(&mut g, Action::Cast(sign));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert!(g.has_left(2));
    let after = life(&g);
    assert_eq!((after[0], after[1], after[3]), (43, 40, 40));
}

#[test]
fn a_player_who_left_loses_no_more_life() {
    // Liliana's Caress, and the player concedes with its trigger on the stack.
    let mut g = multi(4);
    put(&mut g, 0, "Liliana's Caress");
    put(&mut g, 0, "Exquisite Blood");
    let sword = put(&mut g, 0, "Sword of Feast and Famine");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let zcc = g.obj(bears).zcc;
    g.objects[sword.0 as usize].attached_to = Some((bears, zcc));
    attack(&mut g, &[(bears, 2)]);
    until_stack(&mut g);
    // The Sword's trigger resolves and seat 2 discards.
    advance(&mut g, |g| {
        matches!(g.pending, Pending::Priority(_))
            && g.items
                .iter()
                .any(|i| g.def_of(i.source).name == "Liliana's Caress")
    });
    assert_eq!(life(&g)[2], 36, "4 combat damage");
    g.concede(2);
    settle(&mut g);
    let after = life(&g);
    assert_eq!((after[0], after[1], after[3]), (44, 40, 40), "the 4 only");
}

#[test]
fn the_life_total_of_a_player_who_left_doesnt_change() {
    // Exquisite Blood would gain what they lost: 39 for Master of Cruelties, 10 for Kolaghan.
    for leaves in [true, false] {
        let mut g = multi(4);
        put(&mut g, 0, "Exquisite Blood");
        let master = put(&mut g, 0, "Master of Cruelties");
        attack(&mut g, &[(master, 2)]);
        until_stack(&mut g);
        assert!(g.items.iter().any(|i| i.source == master));
        if leaves {
            g.concede(2);
        }
        settle(&mut g);
        let after = life(&g);
        let gained = if leaves { 0 } else { 39 };
        assert_eq!((after[0], after[1], after[3]), (40 + gained, 40, 40));

        let mut g = multi(4);
        put(&mut g, 0, "Exquisite Blood");
        let kolaghan = put(&mut g, 0, "Dragonlord Kolaghan");
        graveyard(&mut g, 2, "Grizzly Bears");
        let bears = hand(&mut g, 2, "Grizzly Bears");
        turn_of(&mut g, 5, 2);
        act(&mut g, Action::Cast(bears));
        let trigger = |g: &Game| g.items.iter().any(|i| i.source == kolaghan);
        advance(&mut g, |g| {
            matches!(g.pending, Pending::Priority(_)) && trigger(g)
        });
        if leaves {
            g.concede(2);
        }
        settle(&mut g);
        let gained = if leaves { 0 } else { 10 };
        assert_eq!(life(&g)[0], 40 + gained);
    }
}

#[test]
fn a_player_who_left_creates_no_token() {
    // Tempt with Bunnies: seat 1 accepts and concedes while seat 2 decides. Their own Rabbit isn't
    // created; the one for their accepting still is.
    let mut g = multi(4);
    let tempt = hand(&mut g, 0, "Tempt with Bunnies");
    act(&mut g, Action::Cast(tempt));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(1)));
    act(&mut g, Action::Yes);
    assert_eq!(g.pending, Pending::Decide(2));
    g.concede(1);
    run(&mut g, no_or_first);
    assert_eq!(g.permanents(1).count(), 0, "nothing for a player who left");
    assert_eq!(tokens(&g, 0, "Rabbit").len(), 2);
    assert_eq!(tokens(&g, 2, "Rabbit").len() + tokens(&g, 3, "Rabbit").len(), 0);
}

// ---- Aerial Surveyor: "if defending player controls more lands than you" ----

/// Seat 0 crews an Aerial Surveyor and attacks seat 2, who has `more` extra Plains (returned); its
/// trigger is on the stack.
fn surveyor_attacks(g: &mut Game, more: usize) -> Vec<ObjId> {
    let extra: Vec<ObjId> = (0..more).map(|_| put(g, 2, "Plains")).collect();
    let surveyor = put(g, 0, "Aerial Surveyor");
    let bears = put(g, 0, "Grizzly Bears");
    act(g, Action::ActivateWith(surveyor, 0, bears)); // Crew 2
    settle(g);
    attack(g, &[(surveyor, 2)]);
    assert_eq!(g.items.len(), 1, "seat 2 controls more lands");
    extra
}

#[test]
fn aerial_surveyor_reads_the_lands_of_a_defending_player_who_left() {
    // They controlled more lands as they left (CR 800.4: last known information). The next seat,
    // which doesn't, isn't the defending player.
    let mut g = multi(4);
    let before = lands(&g, 0);
    surveyor_attacks(&mut g, 1);
    g.concede(2);
    settle(&mut g);
    assert_eq!(lands(&g, 0), before + 1);
}

#[test]
fn aerial_surveyor_does_not_read_the_next_players_lands() {
    // Seat 2 lost its extra land, then left; seat 3 has more lands than seat 0.
    let mut g = multi(4);
    let before = lands(&g, 0);
    for _ in 0..3 {
        put(&mut g, 3, "Plains");
    }
    let extra = surveyor_attacks(&mut g, 1);
    g.move_card(extra[0], Zone::Graveyard);
    g.concede(2);
    settle(&mut g);
    assert_eq!(lands(&g, 0), before);
}

#[test]
fn aerial_surveyor_with_everyone_there_is_as_before() {
    for n in [3, 4] {
        for (loses, plains) in [(false, 1), (true, 0)] {
            let mut g = multi(n);
            let before = lands(&g, 0);
            let extra = surveyor_attacks(&mut g, 1);
            if loses {
                g.move_card(extra[0], Zone::Graveyard); // no longer more as it resolves (CR 603.4)
            }
            settle(&mut g);
            assert_eq!(lands(&g, 0), before + plains, "{n} seats");
        }
    }
}
