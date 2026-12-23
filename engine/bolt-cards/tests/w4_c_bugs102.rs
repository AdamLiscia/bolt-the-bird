//! Push 4 core, lane bugs102: "you win the game" at three and four seats, afflict after the attacker
//! has left combat, and what a player who has left the game did this turn (CR 800.4i).
//! Helpers copied from tests/w4_c_bugs64.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{Chosen, StackItem, MAX_SEATS};
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Outcome, Pending, Step, Target, Zone,
};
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
/// turn 3, every player with twelve of each basic land: enough for every spell a test casts in one
/// turn, however the generic mana is paid. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 12)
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

// ---- this lane's helpers ----

const BEARS: &str = "Grizzly Bears";

/// Seat 0 attacks: each creature the player given.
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

/// Seat `q` casts `name` in seat 0's main phase, at `to` if it asks for a target, and it resolves.
fn cast_by(g: &mut Game, q: usize, name: &str, to: Vec<Target>) -> ObjId {
    let step = g.step;
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
        assert_eq!(g.step, step, "seat {q} never got priority");
    }
    let card = hand(g, q, name);
    cast_with(g, card, pick(to));
    assert_eq!(g.pending, Pending::Priority(0));
    card
}

// ---- "you win the game" (CR 104.1, 104.2b) ----

/// Seat 0 draws from an empty library with Laboratory Maniac: "you win the game instead".
fn draw_from_nothing(g: &mut Game) {
    put(g, 0, "Laboratory Maniac");
    g.players[0].library.clear();
    let opt = hand(g, 0, "Opt");
    act(g, Action::Cast(opt));
    let mut guard = 0;
    while !g.is_over() && !(g.items.is_empty() && g.pending == Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn nobody_won(g: &Game, why: &str) {
    assert_eq!(g.result, None, "{why}");
    for p in 0..g.n_players() {
        assert!(!g.players[p].lost && !g.has_left(p), "{why}: seat {p} lost");
    }
}

fn seat_0_won(g: &Game, why: &str) {
    assert_eq!(g.result, Some(Outcome::Winner(0)), "{why}");
    for p in 1..g.n_players() {
        assert!(g.players[p].lost, "{why}: seat {p}");
    }
}

#[test]
fn a_player_who_wins_ends_the_game_for_everybody() {
    supported("Laboratory Maniac");
    for n in [2, 3, 4] {
        let mut g = multi(n);
        draw_from_nothing(&mut g);
        seat_0_won(&g, &format!("{n} seats"));
        if n > 2 {
            let mut places = vec![2; n];
            places[0] = 1;
            assert_eq!(g.placements(), places);
        }
    }
}

/// "Your opponents can't win the game": the effect does nothing at all (CR 101.2), so the opponents
/// without the Angel don't lose either.
#[test]
fn nobody_loses_when_one_opponent_says_you_cant_win() {
    for name in ["Platinum Angel", "Herald of Eternal Dawn"] {
        supported(name);
        for n in [2, 3, 4] {
            for q in 1..n {
                let mut g = multi(n);
                put(&mut g, q, name);
                draw_from_nothing(&mut g);
                let why = format!("{n} seats, seat {q}'s {name}");
                nobody_won(&g, &why);
                assert_eq!(life(&g), vec![40; n], "{why}");
            }
        }
    }
}

#[test]
fn nobody_loses_when_an_opponent_cast_angels_grace() {
    supported("Angel's Grace");
    for n in [2, 3, 4] {
        for q in 1..n {
            let mut g = multi(n);
            cast_by(&mut g, q, "Angel's Grace", vec![]);
            draw_from_nothing(&mut g);
            nobody_won(&g, &format!("{n} seats, seat {q}'s Grace"));
        }
    }
}

/// Your own Angel says nothing about you winning, and one that left the game with its controller
/// says nothing at all.
#[test]
fn your_own_angel_and_one_that_has_left_dont_stop_you() {
    for n in [2, 3, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Platinum Angel");
        draw_from_nothing(&mut g);
        seat_0_won(&g, &format!("{n} seats, your own Angel"));
    }
    for n in [3, 4] {
        for q in 1..n {
            let mut g = multi(n);
            put(&mut g, q, "Platinum Angel");
            g.concede(q);
            assert!(!g.is_over());
            draw_from_nothing(&mut g);
            seat_0_won(&g, &format!("{n} seats, seat {q} left"));
        }
    }
}

/// The same for a triggered ability: Felidar Sovereign at 40 life.
#[test]
fn felidar_sovereign_wins_only_without_an_opponents_angel() {
    supported("Felidar Sovereign");
    for n in [2, 3, 4] {
        for angel in [None, Some(1), Some(n - 1)] {
            let mut g = multi(n);
            put(&mut g, 0, "Felidar Sovereign");
            if let Some(q) = angel {
                put(&mut g, q, "Platinum Angel");
            }
            let next = 3 + n as u32;
            advance(&mut g, |g| {
                g.is_over() || (g.turn == next && g.step == Step::Main1 && g.items.is_empty())
            });
            let why = format!("{n} seats, Angel at {angel:?}");
            if angel.is_some() {
                nobody_won(&g, &why);
            } else {
                seat_0_won(&g, &why);
            }
        }
    }
}

// ---- afflict: "defending player loses 3 life" (CR 508.5, 702.130a) ----

/// Neheb attacks seat `q` and is blocked: afflict is on the stack, seat 0 has priority.
fn afflicted(n: usize, q: usize) -> (Game, ObjId) {
    let mut g = multi(n);
    let neheb = put(&mut g, 0, "Neheb, the Eternal");
    let blocker = put(&mut g, q, BEARS);
    attack(&mut g, &[(neheb, q)]);
    let mut guard = 0;
    while g.pending != Pending::DeclareBlockers(q) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    act(
        &mut g,
        Action::Block {
            blocker,
            attacker: neheb,
        },
    );
    while matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::FinishBlocks);
    }
    assert_eq!((g.items.len(), g.pending), (1, Pending::Priority(0)), "afflict");
    (g, neheb)
}

/// Seat 0 casts `name` at `x` with afflict on the stack, and only that resolves.
fn respond(g: &mut Game, name: &str, x: ObjId) {
    supported(name);
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    act(g, Action::Target(obj(x)));
    while g.items.len() > 1 {
        act(g, Action::PassPriority);
    }
}

#[test]
fn afflict_hits_the_player_it_was_attacking_after_neheb_left_combat() {
    for n in [2, 4] {
        for q in 1..n {
            for answer in [None, Some("Unsummon"), Some("Cloudshift"), Some("Murder")] {
                let (mut g, neheb) = afflicted(n, q);
                if let Some(name) = answer {
                    respond(&mut g, name, neheb);
                    let c = g.combat.as_ref().expect("combat");
                    assert!(!c.attackers.contains(&neheb), "{name}");
                }
                advance(&mut g, |g| g.items.is_empty() && g.triggered.is_empty());
                let mut want = vec![40; n];
                want[q] = 37;
                assert_eq!(life(&g), want, "{n} seats, seat {q}, {answer:?}");
            }
        }
    }
}

/// The player it was attacking leaves the game: nobody else loses the life.
#[test]
fn afflict_hits_nobody_once_the_attacked_player_has_left() {
    for q in 1..4 {
        for bounced in [false, true] {
            let (mut g, neheb) = afflicted(4, q);
            if bounced {
                respond(&mut g, "Unsummon", neheb);
            }
            g.concede(q);
            advance(&mut g, |g| g.items.is_empty() && g.triggered.is_empty());
            for p in (0..4).filter(|&p| p != q) {
                assert_eq!(g.players[p].life, 40, "seat {q} left, seat {p}");
            }
        }
    }
}

// ---- what happened this turn to a player who has left since (CR 800.4i) ----

/// A table at which seat `hurt` was dealt 3 by a Lightning Bolt this turn, and then seat `left` left
/// the game.
#[derive(Clone, Copy, Debug)]
struct Table {
    n: usize,
    hurt: Option<usize>,
    left: Option<usize>,
}

impl Table {
    fn new(n: usize, hurt: Option<usize>, left: Option<usize>) -> Table {
        Table { n, hurt, left }
    }

    /// Whether an opponent of seat 0 was hurt.
    fn opponent_hurt(self) -> bool {
        self.hurt.is_some_and(|q| q != 0)
    }

    fn happens(self, g: &mut Game) {
        if let Some(q) = self.hurt {
            cast_by(g, 0, "Lightning Bolt", vec![Target::Player(q)]);
            assert_eq!(g.players[q].life, 37);
        }
        if let Some(q) = self.left {
            g.concede(q);
            assert!(g.has_left(q) && !g.is_over());
        }
    }
}

/// Nobody hurt, you hurt, an opponent hurt who stays, one who leaves, and another one leaving.
fn tables() -> Vec<Table> {
    let mut all = vec![
        Table::new(2, None, None),
        Table::new(2, Some(0), None),
        Table::new(2, Some(1), None),
        Table::new(4, None, None),
        Table::new(4, None, Some(2)),
        Table::new(4, Some(0), Some(2)),
        Table::new(4, Some(3), Some(1)),
    ];
    for q in 1..4 {
        all.push(Table::new(4, Some(q), None));
        all.push(Table::new(4, Some(q), Some(q)));
    }
    all
}

#[test]
fn every_seat_ever() {
    let mut g = multi(4);
    g.concede(2);
    assert_eq!(g.seats().collect::<Vec<_>>(), [0, 1, 3]);
    assert_eq!(g.seats_ever().collect::<Vec<_>>(), [0, 1, 2, 3]);
    assert_eq!(g.opponents(1).collect::<Vec<_>>(), [3, 0]);
    assert_eq!(g.opponents_ever(1).collect::<Vec<_>>(), [2, 3, 0]);
    let g = game2();
    assert_eq!(g.opponents_ever(1).collect::<Vec<_>>(), [0]);
}

#[test]
fn spectacle_after_an_opponent_who_lost_life_left() {
    for name in ["Light Up the Stage", "Body Count"] {
        supported(name);
        for t in tables() {
            let mut g = multi(t.n);
            let card = hand(&mut g, 0, name);
            t.happens(&mut g);
            assert_eq!(
                g.legal_actions().contains(&Action::CastAlternative(card)),
                t.opponent_hurt(),
                "{name}: {t:?}"
            );
        }
    }
}

#[test]
fn theater_of_horrors_after_an_opponent_who_lost_life_left() {
    supported("Theater of Horrors");
    for t in tables() {
        let mut g = multi(t.n);
        put(&mut g, 0, "Theater of Horrors");
        let bears = g.add_card(0, cid(BEARS), Zone::Library);
        turn_of(&mut g, 3 + t.n as u32, 0);
        assert_eq!(g.obj(bears).zone, Zone::Exile);
        t.happens(&mut g);
        assert_eq!(
            g.legal_actions().contains(&Action::Cast(bears)),
            t.opponent_hurt(),
            "{t:?}"
        );
    }
}

/// In seat 0's second main phase: a question of seat 0, or nothing left on the stack.
fn to_main2(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2
            && (g.pending == Pending::Decide(0)
                || (g.items.is_empty() && g.triggered.is_empty() && g.pending == Pending::Priority(0)))
    });
}

#[test]
fn neheb_adds_red_for_the_life_of_an_opponent_who_left() {
    for t in tables() {
        let mut g = multi(t.n);
        put(&mut g, 0, "Neheb, the Eternal");
        t.happens(&mut g);
        to_main2(&mut g);
        let red = if t.opponent_hurt() { 3 } else { 0 };
        assert_eq!(g.players[0].pool.len(), red, "{t:?}");
    }
    // Two opponents, one of whom left.
    let mut g = multi(4);
    put(&mut g, 0, "Neheb, the Eternal");
    Table::new(4, Some(1), None).happens(&mut g);
    Table::new(4, Some(3), Some(3)).happens(&mut g);
    to_main2(&mut g);
    assert_eq!(g.players[0].pool.len(), 6);
}

#[test]
fn florian_looks_at_cards_for_the_life_of_an_opponent_who_left() {
    supported("Florian, Voldaren Scion");
    for t in tables() {
        let mut g = multi(t.n);
        put(&mut g, 0, "Florian, Voldaren Scion");
        t.happens(&mut g);
        to_main2(&mut g);
        let looked = if g.pending == Pending::Decide(0) {
            let l = g.legal_actions();
            l.iter().filter(|a| matches!(a, Action::Pick(_))).count()
        } else {
            0
        };
        assert_eq!(looked, if t.opponent_hurt() { 3 } else { 0 }, "{t:?}");
    }
}
