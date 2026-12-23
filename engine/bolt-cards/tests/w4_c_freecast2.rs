        type Way = fn(ObjId) -> Action;
//! Push 4 core, lane freecast2: which halves and faces a card may be cast as when an effect lets it be
        type Way = fn(ObjId) -> Action;
//! cast for its cost: cards exiled "you may play this turn", and the cast windows that are paid for.
        type Way = fn(ObjId) -> Action;
//! Engine in bolt-core/src/game/w4c_freecast.rs; the rules are quoted in w4_c_freecast.rs.
        type Way = fn(ObjId) -> Action;
#![allow(
        type Way = fn(ObjId) -> Action;
    dead_code,
        type Way = fn(ObjId) -> Action;
    unused_imports,
        type Way = fn(ObjId) -> Action;
    clippy::needless_range_loop,
        type Way = fn(ObjId) -> Action;
    clippy::nonminimal_bool
        type Way = fn(ObjId) -> Action;
)]
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
mod common;
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
use bolt_cards::set;
        type Way = fn(ObjId) -> Action;
use bolt_core::game::MAX_SEATS;
        type Way = fn(ObjId) -> Action;
use bolt_core::{
        type Way = fn(ObjId) -> Action;
    Action, CommanderOptions, Decision, Game, Keywords, LpPbWhy, ObjId, Pending, Step, Target, Zone,
        type Way = fn(ObjId) -> Action;
};
        type Way = fn(ObjId) -> Action;
use common::{act, obj, resolve_all};
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// A card and the action that casts its other half or face.
        type Way = fn(ObjId) -> Action;
type Way = (&'static str, Way);
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn cid(name: &str) -> usize {
        type Way = fn(ObjId) -> Action;
    set("CMD")
        type Way = fn(ObjId) -> Action;
        .unwrap()
        type Way = fn(ObjId) -> Action;
        .index_of(name)
        type Way = fn(ObjId) -> Action;
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn supported(name: &str) {
        type Way = fn(ObjId) -> Action;
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
        type Way = fn(ObjId) -> Action;
/// turn 3, every player with five of each basic land. Every priority stop is visible.
        type Way = fn(ObjId) -> Action;
fn game_n(n: usize) -> Game {
        type Way = fn(ObjId) -> Action;
    game_with(n, 5)
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// `game_n` with `k` of each basic land per player.
        type Way = fn(ObjId) -> Action;
fn game_with(n: usize, k: usize) -> Game {
        type Way = fn(ObjId) -> Action;
    let plains = vec![cid("Plains"); 99];
        type Way = fn(ObjId) -> Action;
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
        type Way = fn(ObjId) -> Action;
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
        type Way = fn(ObjId) -> Action;
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
        type Way = fn(ObjId) -> Action;
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
        type Way = fn(ObjId) -> Action;
    let options = CommanderOptions {
        type Way = fn(ObjId) -> Action;
        starting_life: 40,
        type Way = fn(ObjId) -> Action;
        auto_command_zone: [false; MAX_SEATS],
        type Way = fn(ObjId) -> Action;
    };
        type Way = fn(ObjId) -> Action;
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
        type Way = fn(ObjId) -> Action;
    g.auto_pass = false;
        type Way = fn(ObjId) -> Action;
    for p in 0..n {
        type Way = fn(ObjId) -> Action;
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        type Way = fn(ObjId) -> Action;
            for _ in 0..k {
        type Way = fn(ObjId) -> Action;
                put(&mut g, p, land);
        type Way = fn(ObjId) -> Action;
            }
        type Way = fn(ObjId) -> Action;
        }
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
    g.start_turn(3, 0);
        type Way = fn(ObjId) -> Action;
    while g.step != Step::Main1 {
        type Way = fn(ObjId) -> Action;
        act(&mut g, Action::PassPriority);
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
    // No opening hands or draw: each test deals its own.
        type Way = fn(ObjId) -> Action;
    for p in 0..n {
        type Way = fn(ObjId) -> Action;
        for c in std::mem::take(&mut g.players[p].hand) {
        type Way = fn(ObjId) -> Action;
            g.objects[c.0 as usize].zone = Zone::Library;
        type Way = fn(ObjId) -> Action;
            g.players[p].library.insert(0, c);
        type Way = fn(ObjId) -> Action;
        }
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
    g
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn game2() -> Game {
        type Way = fn(ObjId) -> Action;
    game_n(2)
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn multi(n: usize) -> Game {
        type Way = fn(ObjId) -> Action;
    let mut g = game_n(n);
        type Way = fn(ObjId) -> Action;
    if n > 2 {
        type Way = fn(ObjId) -> Action;
        g.multi_combat = true;
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
    g
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// A permanent for `p`, there since before this turn (no summoning sickness).
        type Way = fn(ObjId) -> Action;
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
        type Way = fn(ObjId) -> Action;
    let id = g.add_card(p, cid(name), Zone::Battlefield);
        type Way = fn(ObjId) -> Action;
    g.objects[id.0 as usize].since_turn = 0;
        type Way = fn(ObjId) -> Action;
    id
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
        type Way = fn(ObjId) -> Action;
    g.add_card(p, cid(name), Zone::Hand)
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
        type Way = fn(ObjId) -> Action;
    g.add_card(p, cid(name), Zone::Graveyard)
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn life(g: &Game) -> Vec<i32> {
        type Way = fn(ObjId) -> Action;
    (0..g.n_players()).map(|p| g.players[p].life).collect()
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
        type Way = fn(ObjId) -> Action;
    g.permanents(p)
        type Way = fn(ObjId) -> Action;
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        type Way = fn(ObjId) -> Action;
        .collect()
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
        type Way = fn(ObjId) -> Action;
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Resolves everything on the stack, answering targets and decisions with `f`.
        type Way = fn(ObjId) -> Action;
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
        type Way = fn(ObjId) -> Action;
    let mut guard = 0;
        type Way = fn(ObjId) -> Action;
    while !g.items.is_empty()
        type Way = fn(ObjId) -> Action;
        || !g.triggered.is_empty()
        type Way = fn(ObjId) -> Action;
        || matches!(
        type Way = fn(ObjId) -> Action;
            g.pending,
        type Way = fn(ObjId) -> Action;
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        type Way = fn(ObjId) -> Action;
        )
        type Way = fn(ObjId) -> Action;
    {
        type Way = fn(ObjId) -> Action;
        guard += 1;
        type Way = fn(ObjId) -> Action;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        type Way = fn(ObjId) -> Action;
        let a = match g.pending {
        type Way = fn(ObjId) -> Action;
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
        type Way = fn(ObjId) -> Action;
            _ => Action::PassPriority,
        type Way = fn(ObjId) -> Action;
        };
        type Way = fn(ObjId) -> Action;
        act(g, a);
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn first(g: &Game) -> Action {
        type Way = fn(ObjId) -> Action;
    g.legal_actions()[0]
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn yes_or_first(g: &Game) -> Action {
        type Way = fn(ObjId) -> Action;
    let l = g.legal_actions();
        type Way = fn(ObjId) -> Action;
    if l.contains(&Action::Yes) {
        type Way = fn(ObjId) -> Action;
        Action::Yes
        type Way = fn(ObjId) -> Action;
    } else {
        type Way = fn(ObjId) -> Action;
        l[0]
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn no_or_first(g: &Game) -> Action {
        type Way = fn(ObjId) -> Action;
    let l = g.legal_actions();
        type Way = fn(ObjId) -> Action;
    if l.contains(&Action::No) {
        type Way = fn(ObjId) -> Action;
        Action::No
        type Way = fn(ObjId) -> Action;
    } else {
        type Way = fn(ObjId) -> Action;
        l[0]
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn settle(g: &mut Game) {
        type Way = fn(ObjId) -> Action;
    run(g, first);
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// The objects offered as targets now.
        type Way = fn(ObjId) -> Action;
fn object_targets(g: &Game) -> Vec<ObjId> {
        type Way = fn(ObjId) -> Action;
    g.legal_actions()
        type Way = fn(ObjId) -> Action;
        .into_iter()
        type Way = fn(ObjId) -> Action;
        .filter_map(|a| match a {
        type Way = fn(ObjId) -> Action;
            Action::Target(Target::Object(x)) => Some(x),
        type Way = fn(ObjId) -> Action;
            _ => None,
        type Way = fn(ObjId) -> Action;
        })
        type Way = fn(ObjId) -> Action;
        .collect()
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
        type Way = fn(ObjId) -> Action;
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
        type Way = fn(ObjId) -> Action;
    let mut guard = 0;
        type Way = fn(ObjId) -> Action;
    while !done(g) {
        type Way = fn(ObjId) -> Action;
        guard += 1;
        type Way = fn(ObjId) -> Action;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        type Way = fn(ObjId) -> Action;
        let a = match g.pending {
        type Way = fn(ObjId) -> Action;
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
        type Way = fn(ObjId) -> Action;
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
        type Way = fn(ObjId) -> Action;
            Pending::Priority(_) => Action::PassPriority,
        type Way = fn(ObjId) -> Action;
            _ => first(g),
        type Way = fn(ObjId) -> Action;
        };
        type Way = fn(ObjId) -> Action;
        act(g, a);
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Seat `q`'s turn `turn`, at its first main phase with priority.
        type Way = fn(ObjId) -> Action;
fn turn_of(g: &mut Game, turn: u32, q: usize) {
        type Way = fn(ObjId) -> Action;
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
        type Way = fn(ObjId) -> Action;
    advance(g, |g| {
        type Way = fn(ObjId) -> Action;
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        type Way = fn(ObjId) -> Action;
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
        type Way = fn(ObjId) -> Action;
            && g.items.is_empty()
        type Way = fn(ObjId) -> Action;
            && g.pending == Pending::Priority(q)
        type Way = fn(ObjId) -> Action;
    });
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
        type Way = fn(ObjId) -> Action;
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
        type Way = fn(ObjId) -> Action;
    act(g, Action::Cast(card));
        type Way = fn(ObjId) -> Action;
    run(g, f);
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Answers the first target offered of `want` (else the first legal action).
        type Way = fn(ObjId) -> Action;
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
        type Way = fn(ObjId) -> Action;
    move |g: &Game| {
        type Way = fn(ObjId) -> Action;
        let l = g.legal_actions();
        type Way = fn(ObjId) -> Action;
        want.iter()
        type Way = fn(ObjId) -> Action;
            .map(|&t| Action::Target(t))
        type Way = fn(ObjId) -> Action;
            .find(|a| l.contains(a))
        type Way = fn(ObjId) -> Action;
            .unwrap_or(l[0])
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn hand_len(g: &Game, p: usize) -> usize {
        type Way = fn(ObjId) -> Action;
    g.players[p].hand.len()
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// A card on top of `p`'s library.
        type Way = fn(ObjId) -> Action;
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
        type Way = fn(ObjId) -> Action;
    g.add_card(p, cid(name), Zone::Library)
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn zone(g: &Game, c: ObjId) -> Zone {
        type Way = fn(ObjId) -> Action;
    g.obj(c).zone
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn can(g: &Game, a: Action) -> bool {
        type Way = fn(ObjId) -> Action;
    g.legal_actions().contains(&a)
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Whether any action now casts or plays `c`.
        type Way = fn(ObjId) -> Action;
fn castable(g: &Game, c: ObjId) -> bool {
        type Way = fn(ObjId) -> Action;
    g.legal_actions().iter().any(|a| {
        type Way = fn(ObjId) -> Action;
        matches!(*a,
        type Way = fn(ObjId) -> Action;
            Action::Cast(x)
        type Way = fn(ObjId) -> Action;
            | Action::PlayLand(x)
        type Way = fn(ObjId) -> Action;
            | Action::CastKicked(x)
        type Way = fn(ObjId) -> Action;
            | Action::CastX(x, _)
        type Way = fn(ObjId) -> Action;
            | Action::CastAlternative(x)
        type Way = fn(ObjId) -> Action;
            | Action::CastFlashback(x)
        type Way = fn(ObjId) -> Action;
            | Action::CastFromGraveyard(x)
        type Way = fn(ObjId) -> Action;
            | Action::CastFromGraveyardAs(x, _)
        type Way = fn(ObjId) -> Action;
            | Action::CastWith(x, _)
        type Way = fn(ObjId) -> Action;
            | Action::CastModal(x, _) if x == c)
        type Way = fn(ObjId) -> Action;
    })
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// The first of lane E's ways to cast `c` offered now.
        type Way = fn(ObjId) -> Action;
fn way(g: &Game, c: ObjId) -> Option<Action> {
        type Way = fn(ObjId) -> Action;
    g.legal_actions()
        type Way = fn(ObjId) -> Action;
        .into_iter()
        type Way = fn(ObjId) -> Action;
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn use_way(g: &mut Game, c: ObjId) {
        type Way = fn(ObjId) -> Action;
    let a = way(g, c).unwrap_or_else(|| panic!("no way to cast {c:?}: {:?}", g.legal_actions()));
        type Way = fn(ObjId) -> Action;
    act(g, a);
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// `c` attacks seat `q` alone.
        type Way = fn(ObjId) -> Action;
fn attack(g: &mut Game, c: ObjId, q: usize) {
        type Way = fn(ObjId) -> Action;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        type Way = fn(ObjId) -> Action;
        act(g, Action::PassPriority);
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
    let a = g
        type Way = fn(ObjId) -> Action;
        .legal_actions()
        type Way = fn(ObjId) -> Action;
        .into_iter()
        type Way = fn(ObjId) -> Action;
        .find(|a| match *a {
        type Way = fn(ObjId) -> Action;
            Action::Attack(x) => x == c,
        type Way = fn(ObjId) -> Action;
            Action::AttackPlayer(x, r) => x == c && r == q,
        type Way = fn(ObjId) -> Action;
            _ => false,
        type Way = fn(ObjId) -> Action;
        })
        type Way = fn(ObjId) -> Action;
        .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
        type Way = fn(ObjId) -> Action;
    act(g, a);
        type Way = fn(ObjId) -> Action;
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        type Way = fn(ObjId) -> Action;
        act(g, Action::FinishAttacks);
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Passes to a cast window, answering any target asked for on the way with `want`.
        type Way = fn(ObjId) -> Action;
fn to_window(g: &mut Game, want: Vec<Target>) {
        type Way = fn(ObjId) -> Action;
    let mut f = pick(want);
        type Way = fn(ObjId) -> Action;
    let mut guard = 0;
        type Way = fn(ObjId) -> Action;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        type Way = fn(ObjId) -> Action;
        guard += 1;
        type Way = fn(ObjId) -> Action;
        assert!(guard < 100, "no window: {:?}", g.pending);
        type Way = fn(ObjId) -> Action;
        let a = if matches!(g.pending, Pending::Priority(_)) {
        type Way = fn(ObjId) -> Action;
            Action::PassPriority
        type Way = fn(ObjId) -> Action;
        } else {
        type Way = fn(ObjId) -> Action;
            f(g)
        type Way = fn(ObjId) -> Action;
        };
        type Way = fn(ObjId) -> Action;
        act(g, a);
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn next_turn(g: &mut Game) {
        type Way = fn(ObjId) -> Action;
    let turn = g.turn;
        type Way = fn(ObjId) -> Action;
    advance(g, |g| {
        type Way = fn(ObjId) -> Action;
        g.turn > turn && g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
        type Way = fn(ObjId) -> Action;
    });
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn target_player(q: usize) -> impl FnMut(&Game) -> Action {
        type Way = fn(ObjId) -> Action;
    pick(vec![Target::Player(q)])
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn tapped_lands(g: &Game, p: usize) -> usize {
        type Way = fn(ObjId) -> Action;
    g.permanents(p)
        type Way = fn(ObjId) -> Action;
        .filter(|&x| g.obj(x).tapped && g.def_of(x).types.land)
        type Way = fn(ObjId) -> Action;
        .count()
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Seat 0 kills `c`.
        type Way = fn(ObjId) -> Action;
fn murder(g: &mut Game, c: ObjId) {
        type Way = fn(ObjId) -> Action;
    let m = hand(g, 0, "Murder");
        type Way = fn(ObjId) -> Action;
    act(g, Action::Cast(m));
        type Way = fn(ObjId) -> Action;
    let mut f = pick(vec![Target::Object(c)]);
        type Way = fn(ObjId) -> Action;
    run(g, |g| if can(g, Action::Yes) { Action::Yes } else { f(g) });
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Passes until something is asked, a window opens or the stack is empty.
        type Way = fn(ObjId) -> Action;
fn until_asked(g: &mut Game) {
        type Way = fn(ObjId) -> Action;
    while matches!(g.pending, Pending::Priority(_)) && !(g.items.is_empty() && g.triggered.is_empty()) {
        type Way = fn(ObjId) -> Action;
        act(g, Action::PassPriority);
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
const KNIGHT: &str = "Foulmire Knight // Profane Insight"; // {B}, {2}{B} instant
        type Way = fn(ObjId) -> Action;
const BIRGI: &str = "Birgi, God of Storytelling // Harnfel, Horn of Bounty"; // {2}{R}, {4}{R} artifact
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// `p`'s cards in the open window, sorted.
        type Way = fn(ObjId) -> Action;
fn offered(g: &Game) -> Vec<Action> {
        type Way = fn(ObjId) -> Action;
    let mut v = g.legal_actions();
        type Way = fn(ObjId) -> Action;
    v.retain(|a| *a != Action::PassPriority);
        type Way = fn(ObjId) -> Action;
    v.sort_by_key(|a| format!("{a:?}"));
        type Way = fn(ObjId) -> Action;
    v
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn sorted(mut v: Vec<Action>) -> Vec<Action> {
        type Way = fn(ObjId) -> Action;
    v.sort_by_key(|a| format!("{a:?}"));
        type Way = fn(ObjId) -> Action;
    v
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Casts `name` (no targets) from seat 0's hand, up to the free-cast window it opens.
        type Way = fn(ObjId) -> Action;
fn window_of(g: &mut Game, name: &str) {
        type Way = fn(ObjId) -> Action;
    let c = hand(g, 0, name);
        type Way = fn(ObjId) -> Action;
    act(g, Action::Cast(c));
        type Way = fn(ObjId) -> Action;
    until_asked(g);
        type Way = fn(ObjId) -> Action;
    assert_eq!(g.pending, Pending::FreeCast(0), "{name}");
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn tap_out(g: &mut Game, p: usize) {
        type Way = fn(ObjId) -> Action;
    for x in g.battlefield.clone() {
        type Way = fn(ObjId) -> Action;
        if g.obj(x).controller == p && g.types_of(x).land {
        type Way = fn(ObjId) -> Action;
            g.objects[x.0 as usize].tapped = true;
        type Way = fn(ObjId) -> Action;
        }
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
const HALVAR: &str = "Halvar, God of Battle // Sword of the Realms"; // {2}{W}{W}, {1}{W} Equipment
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Lands tapped by casting with `a`, up to its targets.
        type Way = fn(ObjId) -> Action;
fn pays(g: &Game, a: Action) -> usize {
        type Way = fn(ObjId) -> Action;
    let mut h = g.clone();
        type Way = fn(ObjId) -> Action;
    let before = tapped_lands(&h, 0);
        type Way = fn(ObjId) -> Action;
    act(&mut h, a);
        type Way = fn(ObjId) -> Action;
    let mut guard = 0;
        type Way = fn(ObjId) -> Action;
    while matches!(h.pending, Pending::ChooseTarget(0)) {
        type Way = fn(ObjId) -> Action;
        guard += 1;
        type Way = fn(ObjId) -> Action;
        assert!(guard < 10);
        type Way = fn(ObjId) -> Action;
        let first = h.legal_actions()[0];
        type Way = fn(ObjId) -> Action;
        act(&mut h, first);
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
    tapped_lands(&h, 0) - before
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
fn untap_lands(g: &mut Game) {
        type Way = fn(ObjId) -> Action;
    for x in g.battlefield.clone() {
        type Way = fn(ObjId) -> Action;
        if g.types_of(x).land {
        type Way = fn(ObjId) -> Action;
            g.objects[x.0 as usize].tapped = false;
        type Way = fn(ObjId) -> Action;
        }
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
// ----- Cards exiled to play -----
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// "Exile the top X cards of your library. Until the end of your next turn, you may play those cards."
        type Way = fn(ObjId) -> Action;
#[test]
        type Way = fn(ObjId) -> Action;
fn an_exiled_card_you_may_play_is_cast_as_any_half_or_face() {
        type Way = fn(ObjId) -> Action;
    for n in [2, 4] {
        type Way = fn(ObjId) -> Action;
        let mut g = multi(n);
        type Way = fn(ObjId) -> Action;
        let birgi = library(&mut g, 0, BIRGI);
        type Way = fn(ObjId) -> Action;
        let knight = library(&mut g, 0, KNIGHT);
        type Way = fn(ObjId) -> Action;
        let keeper = library(&mut g, 0, "Bloodline Keeper // Lord of Lineage");
        type Way = fn(ObjId) -> Action;
        let lava = hand(&mut g, 0, "Commune with Lava");
        type Way = fn(ObjId) -> Action;
        act(&mut g, Action::CastX(lava, 3));
        type Way = fn(ObjId) -> Action;
        settle(&mut g);
        type Way = fn(ObjId) -> Action;
        assert_eq!(zone(&g, knight), Zone::Exile);
        type Way = fn(ObjId) -> Action;
        assert_eq!(pays(&g, Action::Cast(knight)), 1);
        type Way = fn(ObjId) -> Action;
        assert_eq!(pays(&g, Action::CastOmen(knight)), 3);
        type Way = fn(ObjId) -> Action;
        assert_eq!(pays(&g, Action::Cast(birgi)), 3);
        type Way = fn(ObjId) -> Action;
        assert_eq!(pays(&g, Action::CastModal(birgi, 1)), 5);
        type Way = fn(ObjId) -> Action;
        assert!(can(&g, Action::Cast(keeper)) && !can(&g, Action::CastModal(keeper, 1)));
        type Way = fn(ObjId) -> Action;
        act(&mut g, Action::CastModal(birgi, 1));
        type Way = fn(ObjId) -> Action;
        settle(&mut g);
        type Way = fn(ObjId) -> Action;
        assert!(zone(&g, birgi) == Zone::Battlefield && g.types_of(birgi).artifact);
        type Way = fn(ObjId) -> Action;
        act(&mut g, Action::CastOmen(knight));
        type Way = fn(ObjId) -> Action;
        settle(&mut g);
        type Way = fn(ObjId) -> Action;
        // On an adventure now: not as an Adventure again (CR 716.3d).
        type Way = fn(ObjId) -> Action;
        assert!(can(&g, Action::Cast(knight)) && !can(&g, Action::CastOmen(knight)));
        type Way = fn(ObjId) -> Action;
        // The permission for the others ends with the next turn; the Adventure's doesn't.
        type Way = fn(ObjId) -> Action;
        let turn = g.turn + n as u32 + 1;
        type Way = fn(ObjId) -> Action;
        advance(&mut g, |g| {
        type Way = fn(ObjId) -> Action;
            g.turn > turn && g.active == 0 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
        type Way = fn(ObjId) -> Action;
        });
        type Way = fn(ObjId) -> Action;
        assert!(!can(&g, Action::Cast(keeper)) && can(&g, Action::Cast(knight)));
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// A half has its own timing: on another player's turn, the instant only.
        type Way = fn(ObjId) -> Action;
#[test]
        type Way = fn(ObjId) -> Action;
fn an_exiled_adventure_keeps_its_own_timing() {
        type Way = fn(ObjId) -> Action;
    for n in [2, 4] {
        type Way = fn(ObjId) -> Action;
        let mut g = multi(n);
        type Way = fn(ObjId) -> Action;
        let knight = library(&mut g, 0, KNIGHT);
        type Way = fn(ObjId) -> Action;
        let vanguard = library(&mut g, 0, "Stormkeld Vanguard // Bear Down"); // a sorcery
        type Way = fn(ObjId) -> Action;
        put(&mut g, n - 1, "Sol Ring");
        type Way = fn(ObjId) -> Action;
        let lava = hand(&mut g, 0, "Commune with Lava");
        type Way = fn(ObjId) -> Action;
        advance(&mut g, |g| g.active == n - 1 && g.pending == Pending::Priority(0));
        type Way = fn(ObjId) -> Action;
        untap_lands(&mut g);
        type Way = fn(ObjId) -> Action;
        act(&mut g, Action::CastX(lava, 2));
        type Way = fn(ObjId) -> Action;
        settle(&mut g);
        type Way = fn(ObjId) -> Action;
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        type Way = fn(ObjId) -> Action;
        assert_eq!(g.active, n - 1);
        type Way = fn(ObjId) -> Action;
        assert!(can(&g, Action::CastOmen(knight)) && !can(&g, Action::Cast(knight)));
        type Way = fn(ObjId) -> Action;
        assert!(!can(&g, Action::CastOmen(vanguard)) && !can(&g, Action::Cast(vanguard)));
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Airbend: "its owner may cast it for {2} rather than its mana cost". CR 118.9: the alternative cost is
        type Way = fn(ObjId) -> Action;
/// paid for the spell being cast, whichever half or face it is.
        type Way = fn(ObjId) -> Action;
#[test]
        type Way = fn(ObjId) -> Action;
fn an_airbent_card_costs_two_as_any_half_or_face() {
        type Way = fn(ObjId) -> Action;
    for n in [2, 4] {
        type Way = fn(ObjId) -> Action;
        let ways: [Way; 2] = [(BIRGI, |c| Action::CastModal(c, 1)), (KNIGHT, Action::CastOmen)];
        type Way = fn(ObjId) -> Action;
        for (name, other) in ways {
        type Way = fn(ObjId) -> Action;
            let mut g = multi(n);
        type Way = fn(ObjId) -> Action;
            let c = put(&mut g, 0, name);
        type Way = fn(ObjId) -> Action;
            let lesson = hand(&mut g, 0, "Airbending Lesson");
        type Way = fn(ObjId) -> Action;
            act(&mut g, Action::Cast(lesson));
        type Way = fn(ObjId) -> Action;
            act(&mut g, Action::Target(Target::Object(c)));
        type Way = fn(ObjId) -> Action;
            settle(&mut g);
        type Way = fn(ObjId) -> Action;
            g.players[0].pool.clear(); // Birgi's {R} for casting the Lesson
        type Way = fn(ObjId) -> Action;
            assert_eq!(zone(&g, c), Zone::Exile);
        type Way = fn(ObjId) -> Action;
            assert_eq!(pays(&g, Action::Cast(c)), 2, "{name}");
        type Way = fn(ObjId) -> Action;
            assert_eq!(pays(&g, other(c)), 2, "{name}");
        type Way = fn(ObjId) -> Action;
        }
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// The permission is over, the card still in exile: neither half nor front.
        type Way = fn(ObjId) -> Action;
#[test]
        type Way = fn(ObjId) -> Action;
fn a_permission_that_ended_offers_no_half() {
        type Way = fn(ObjId) -> Action;
    for n in [2, 4] {
        type Way = fn(ObjId) -> Action;
        let mut g = multi(n);
        type Way = fn(ObjId) -> Action;
        let knight = library(&mut g, 0, KNIGHT);
        type Way = fn(ObjId) -> Action;
        let lava = hand(&mut g, 0, "Commune with Lava");
        type Way = fn(ObjId) -> Action;
        act(&mut g, Action::CastX(lava, 1));
        type Way = fn(ObjId) -> Action;
        settle(&mut g);
        type Way = fn(ObjId) -> Action;
        assert!(can(&g, Action::CastOmen(knight)));
        type Way = fn(ObjId) -> Action;
        let turn = g.turn + n as u32;
        type Way = fn(ObjId) -> Action;
        advance(&mut g, |g| {
        type Way = fn(ObjId) -> Action;
            g.turn > turn && g.active == 0 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
        type Way = fn(ObjId) -> Action;
        });
        type Way = fn(ObjId) -> Action;
        assert!(!can(&g, Action::Cast(knight)) && !can(&g, Action::CastOmen(knight)));
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
// ----- Cast windows that are paid for -----
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// "You may cast target nonland permanent card from that player's graveyard".
        type Way = fn(ObjId) -> Action;
#[test]
        type Way = fn(ObjId) -> Action;
fn tinybones_casts_an_adventurer_card_either_way() {
        type Way = fn(ObjId) -> Action;
    for n in [2, 4] {
        type Way = fn(ObjId) -> Action;
        let q = n - 1;
        type Way = fn(ObjId) -> Action;
        let mut g = multi(n);
        type Way = fn(ObjId) -> Action;
        let tinybones = put(&mut g, 0, "Tinybones, the Pickpocket");
        type Way = fn(ObjId) -> Action;
        let knight = graveyard(&mut g, q, KNIGHT);
        type Way = fn(ObjId) -> Action;
        attack(&mut g, tinybones, q);
        type Way = fn(ObjId) -> Action;
        to_window(&mut g, vec![Target::Object(knight)]);
        type Way = fn(ObjId) -> Action;
        assert_eq!(
        type Way = fn(ObjId) -> Action;
            offered(&g),
        type Way = fn(ObjId) -> Action;
            sorted(vec![Action::Cast(knight), Action::CastOmen(knight)])
        type Way = fn(ObjId) -> Action;
        );
        type Way = fn(ObjId) -> Action;
        assert_eq!(pays(&g, Action::Cast(knight)), 1);
        type Way = fn(ObjId) -> Action;
        assert_eq!(pays(&g, Action::CastOmen(knight)), 3);
        type Way = fn(ObjId) -> Action;
        act(&mut g, Action::CastOmen(knight));
        type Way = fn(ObjId) -> Action;
        settle(&mut g);
        type Way = fn(ObjId) -> Action;
        assert_eq!(zone(&g, knight), Zone::Exile);
        type Way = fn(ObjId) -> Action;
        advance(&mut g, |g| {
        type Way = fn(ObjId) -> Action;
            g.step == Step::Main2 && g.pending == Pending::Priority(0)
        type Way = fn(ObjId) -> Action;
        });
        type Way = fn(ObjId) -> Action;
        assert!(can(&g, Action::Cast(knight)), "whoever cast the Adventure");
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// "You may cast target instant or sorcery card ... from your graveyard", for its cost.
        type Way = fn(ObjId) -> Action;
#[test]
        type Way = fn(ObjId) -> Action;
fn helmut_zemo_casts_either_half_of_a_split_card() {
        type Way = fn(ObjId) -> Action;
    for n in [2, 4] {
        type Way = fn(ObjId) -> Action;
        let mut g = multi(n);
        type Way = fn(ObjId) -> Action;
        let zemo = put(&mut g, 0, "Helmut Zemo, Mastermind");
        type Way = fn(ObjId) -> Action;
        g.objects[zemo.0 as usize].counters = 2; // power 4: the card's mana value (CR 709.4b)
        type Way = fn(ObjId) -> Action;
        let split = graveyard(&mut g, 0, "Fire // Ice");
        type Way = fn(ObjId) -> Action;
        attack(&mut g, zemo, n - 1);
        type Way = fn(ObjId) -> Action;
        to_window(&mut g, vec![Target::Object(split)]);
        type Way = fn(ObjId) -> Action;
        assert_eq!(
        type Way = fn(ObjId) -> Action;
            offered(&g),
        type Way = fn(ObjId) -> Action;
            sorted(vec![Action::Cast(split), Action::CastOmen(split)])
        type Way = fn(ObjId) -> Action;
        );
        type Way = fn(ObjId) -> Action;
        assert_eq!(pays(&g, Action::CastOmen(split)), 2);
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Paid for, so its {X} is chosen.
        type Way = fn(ObjId) -> Action;
#[test]
        type Way = fn(ObjId) -> Action;
fn a_paid_half_asks_for_its_x() {
        type Way = fn(ObjId) -> Action;
    for n in [2, 4] {
        type Way = fn(ObjId) -> Action;
        let mut g = multi(n);
        type Way = fn(ObjId) -> Action;
        let zemo = put(&mut g, 0, "Helmut Zemo, Mastermind");
        type Way = fn(ObjId) -> Action;
        g.objects[zemo.0 as usize].counters = 4; // power 6: the card's mana value
        type Way = fn(ObjId) -> Action;
        let split = graveyard(&mut g, 0, "Expansion // Explosion");
        type Way = fn(ObjId) -> Action;
        attack(&mut g, zemo, n - 1);
        type Way = fn(ObjId) -> Action;
        to_window(&mut g, vec![Target::Object(split)]);
        type Way = fn(ObjId) -> Action;
        act(&mut g, Action::CastOmen(split));
        type Way = fn(ObjId) -> Action;
        assert!(
        type Way = fn(ObjId) -> Action;
            matches!(g.decision, Some(Decision::ChooseCastX { .. })),
        type Way = fn(ObjId) -> Action;
            "{:?}",
        type Way = fn(ObjId) -> Action;
            g.pending
        type Way = fn(ObjId) -> Action;
        );
        type Way = fn(ObjId) -> Action;
        let before = tapped_lands(&g, 0);
        type Way = fn(ObjId) -> Action;
        act(&mut g, Action::Amount(2));
        type Way = fn(ObjId) -> Action;
        let mut guard = 0;
        type Way = fn(ObjId) -> Action;
        while matches!(g.pending, Pending::ChooseTarget(0)) {
        type Way = fn(ObjId) -> Action;
            guard += 1;
        type Way = fn(ObjId) -> Action;
            assert!(guard < 10);
        type Way = fn(ObjId) -> Action;
            let a = first(&g);
        type Way = fn(ObjId) -> Action;
            act(&mut g, a);
        type Way = fn(ObjId) -> Action;
        }
        type Way = fn(ObjId) -> Action;
        assert_eq!(tapped_lands(&g, 0) - before, 6);
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Lier: "Each instant and sorcery card in your graveyard has flashback."
        type Way = fn(ObjId) -> Action;
#[test]
        type Way = fn(ObjId) -> Action;
fn a_way_from_the_graveyard_offers_both_halves() {
        type Way = fn(ObjId) -> Action;
    for n in [2, 4] {
        type Way = fn(ObjId) -> Action;
        let mut g = multi(n);
        type Way = fn(ObjId) -> Action;
        put(&mut g, 0, "Lier, Disciple of the Drowned");
        type Way = fn(ObjId) -> Action;
        let split = graveyard(&mut g, 0, "Fire // Ice");
        type Way = fn(ObjId) -> Action;
        let knight = graveyard(&mut g, 0, KNIGHT);
        type Way = fn(ObjId) -> Action;
        assert!(way(&g, knight).is_none(), "a creature card there (CR 716.4)");
        type Way = fn(ObjId) -> Action;
        use_way(&mut g, split);
        type Way = fn(ObjId) -> Action;
        assert_eq!(g.pending, Pending::FreeCast(0));
        type Way = fn(ObjId) -> Action;
        assert_eq!(
        type Way = fn(ObjId) -> Action;
            offered(&g),
        type Way = fn(ObjId) -> Action;
            sorted(vec![Action::Cast(split), Action::CastOmen(split)])
        type Way = fn(ObjId) -> Action;
        );
        type Way = fn(ObjId) -> Action;
        act(&mut g, Action::CastOmen(split));
        type Way = fn(ObjId) -> Action;
        settle(&mut g);
        type Way = fn(ObjId) -> Action;
        assert_eq!(zone(&g, split), Zone::Exile, "flashback");
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Hedonist's Trove: "You may cast spells from among cards exiled with this enchantment", at the spells' own
        type Way = fn(ObjId) -> Action;
/// timing: on another player's turn the instant, not the creature.
        type Way = fn(ObjId) -> Action;
#[test]
        type Way = fn(ObjId) -> Action;
fn an_exiled_adventure_from_hedonists_trove_keeps_its_timing() {
        type Way = fn(ObjId) -> Action;
    for n in [2, 4] {
        type Way = fn(ObjId) -> Action;
        let q = n - 1;
        type Way = fn(ObjId) -> Action;
        let mut g = multi(n);
        type Way = fn(ObjId) -> Action;
        let knight = graveyard(&mut g, q, KNIGHT);
        type Way = fn(ObjId) -> Action;
        let trove = hand(&mut g, 0, "Hedonist's Trove");
        type Way = fn(ObjId) -> Action;
        act(&mut g, Action::Cast(trove));
        type Way = fn(ObjId) -> Action;
        run(&mut g, pick(vec![Target::Player(q)]));
        type Way = fn(ObjId) -> Action;
        assert_eq!(zone(&g, knight), Zone::Exile);
        type Way = fn(ObjId) -> Action;
        untap_lands(&mut g);
        type Way = fn(ObjId) -> Action;
        let mut h = g.clone();
        type Way = fn(ObjId) -> Action;
        use_way(&mut h, knight);
        type Way = fn(ObjId) -> Action;
        assert_eq!(
        type Way = fn(ObjId) -> Action;
            offered(&h),
        type Way = fn(ObjId) -> Action;
            sorted(vec![Action::Cast(knight), Action::CastOmen(knight)])
        type Way = fn(ObjId) -> Action;
        );
        type Way = fn(ObjId) -> Action;
        advance(&mut g, |g| g.active == q && g.pending == Pending::Priority(0));
        type Way = fn(ObjId) -> Action;
        use_way(&mut g, knight);
        type Way = fn(ObjId) -> Action;
        assert_eq!(offered(&g), vec![Action::CastOmen(knight)]);
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
// ----- Miracle -----
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Lorehold: "Each instant and sorcery card in your hand has miracle {2}."
        type Way = fn(ObjId) -> Action;
#[test]
        type Way = fn(ObjId) -> Action;
fn a_miracle_may_be_a_split_cards_right_half() {
        type Way = fn(ObjId) -> Action;
    for n in [2, 4] {
        type Way = fn(ObjId) -> Action;
        let mut g = multi(n);
        type Way = fn(ObjId) -> Action;
        put(&mut g, 0, "Lorehold, the Historian");
        type Way = fn(ObjId) -> Action;
        advance(&mut g, |g| g.active == n - 1 && g.step == Step::Main2);
        type Way = fn(ObjId) -> Action;
        untap_lands(&mut g);
        type Way = fn(ObjId) -> Action;
        let split = library(&mut g, 0, "Fire // Ice");
        type Way = fn(ObjId) -> Action;
        advance(&mut g, |g| {
        type Way = fn(ObjId) -> Action;
            matches!(g.decision, Some(Decision::LpNsMiracleReveal { .. }))
        type Way = fn(ObjId) -> Action;
        });
        type Way = fn(ObjId) -> Action;
        act(&mut g, Action::Yes);
        type Way = fn(ObjId) -> Action;
        advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
        type Way = fn(ObjId) -> Action;
        assert_eq!(
        type Way = fn(ObjId) -> Action;
            offered(&g),
        type Way = fn(ObjId) -> Action;
            sorted(vec![Action::CastAlternative(split), Action::CastOmen(split)])
        type Way = fn(ObjId) -> Action;
        );
        type Way = fn(ObjId) -> Action;
        assert_eq!(pays(&g, Action::CastOmen(split)), 2);
        type Way = fn(ObjId) -> Action;
        let before = hand_len(&g, 0);
        type Way = fn(ObjId) -> Action;
        act(&mut g, Action::CastOmen(split));
        type Way = fn(ObjId) -> Action;
        settle(&mut g);
        type Way = fn(ObjId) -> Action;
        assert_eq!(zone(&g, split), Zone::Graveyard);
        type Way = fn(ObjId) -> Action;
        assert_eq!(hand_len(&g, 0), before, "Ice draws a card");
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// CR 107.3b: an alternative cost with no {X}, so X is 0.
        type Way = fn(ObjId) -> Action;
#[test]
        type Way = fn(ObjId) -> Action;
fn a_miracle_half_with_x_has_x_0() {
        type Way = fn(ObjId) -> Action;
    let mut g = multi(4);
        type Way = fn(ObjId) -> Action;
    put(&mut g, 0, "Lorehold, the Historian");
        type Way = fn(ObjId) -> Action;
    advance(&mut g, |g| g.active == 3 && g.step == Step::Main2);
        type Way = fn(ObjId) -> Action;
    untap_lands(&mut g);
        type Way = fn(ObjId) -> Action;
    let split = library(&mut g, 0, "Expansion // Explosion");
        type Way = fn(ObjId) -> Action;
    advance(&mut g, |g| {
        type Way = fn(ObjId) -> Action;
        matches!(g.decision, Some(Decision::LpNsMiracleReveal { .. }))
        type Way = fn(ObjId) -> Action;
    });
        type Way = fn(ObjId) -> Action;
    act(&mut g, Action::Yes);
        type Way = fn(ObjId) -> Action;
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
        type Way = fn(ObjId) -> Action;
    act(&mut g, Action::CastOmen(split));
        type Way = fn(ObjId) -> Action;
    assert!(matches!(g.pending, Pending::ChooseTarget(0)), "X isn't asked");
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
// ----- Nahiri -----
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// "You may play that card this turn. You may cast Equipment spells this way without paying their mana
        type Way = fn(ObjId) -> Action;
/// costs." Halvar's back face is an Equipment; Halvar isn't.
        type Way = fn(ObjId) -> Action;
#[test]
        type Way = fn(ObjId) -> Action;
fn nahiri_casts_an_equipment_back_face_free() {
        type Way = fn(ObjId) -> Action;
    for n in [2, 4] {
        type Way = fn(ObjId) -> Action;
        let mut g = multi(n);
        type Way = fn(ObjId) -> Action;
        put(&mut g, 0, "Nahiri, Forged in Fury");
        type Way = fn(ObjId) -> Action;
        let bears = put(&mut g, 0, "Grizzly Bears");
        type Way = fn(ObjId) -> Action;
        let gear = put(&mut g, 0, "Bonesplitter");
        type Way = fn(ObjId) -> Action;
        g.objects[gear.0 as usize].attached_to = Some((bears, g.obj(bears).zcc));
        type Way = fn(ObjId) -> Action;
        let halvar = library(&mut g, 0, HALVAR);
        type Way = fn(ObjId) -> Action;
        attack(&mut g, bears, n - 1);
        type Way = fn(ObjId) -> Action;
        advance(&mut g, |g| {
        type Way = fn(ObjId) -> Action;
            g.step == Step::Main2 && g.pending == Pending::Priority(0)
        type Way = fn(ObjId) -> Action;
        });
        type Way = fn(ObjId) -> Action;
        assert_eq!(zone(&g, halvar), Zone::Exile);
        type Way = fn(ObjId) -> Action;
        assert_eq!(pays(&g, Action::Cast(halvar)), 4);
        type Way = fn(ObjId) -> Action;
        assert_eq!(pays(&g, Action::CastModal(halvar, 1)), 0);
        type Way = fn(ObjId) -> Action;
        tap_out(&mut g, 0);
        type Way = fn(ObjId) -> Action;
        assert!(!can(&g, Action::Cast(halvar)));
        type Way = fn(ObjId) -> Action;
        act(&mut g, Action::CastModal(halvar, 1));
        type Way = fn(ObjId) -> Action;
        settle(&mut g);
        type Way = fn(ObjId) -> Action;
        assert!(zone(&g, halvar) == Zone::Battlefield && g.has_subtype(halvar, "Equipment"));
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
// ----- The bots' search -----
        type Way = fn(ObjId) -> Action;

        type Way = fn(ObjId) -> Action;
/// Another player's search deals the caster's hidden hand anew, but not the cards of an open window
        type Way = fn(ObjId) -> Action;
/// (`Game::determinize` pins them): every deal offers the same casts.
        type Way = fn(ObjId) -> Action;
#[test]
        type Way = fn(ObjId) -> Action;
fn a_search_keeps_the_cards_of_a_free_cast_window() {
        type Way = fn(ObjId) -> Action;
    for n in [2, 4] {
        type Way = fn(ObjId) -> Action;
        let mut g = multi(n);
        type Way = fn(ObjId) -> Action;
        let bears = hand(&mut g, 0, "Grizzly Bears");
        type Way = fn(ObjId) -> Action;
        let unoffered = hand(&mut g, 0, "Shivan Dragon"); // 6
        type Way = fn(ObjId) -> Action;
        for _ in 0..150 {
        type Way = fn(ObjId) -> Action;
            library(&mut g, 0, "Serra Angel"); // 5
        type Way = fn(ObjId) -> Action;
        }
        type Way = fn(ObjId) -> Action;
        window_of(&mut g, "Sram's Expertise"); // 3 or less
        type Way = fn(ObjId) -> Action;
        assert_eq!(offered(&g), vec![Action::Cast(bears)]);
        type Way = fn(ObjId) -> Action;
        let mut redealt = false;
        type Way = fn(ObjId) -> Action;
        for seed in 0..200 {
        type Way = fn(ObjId) -> Action;
            let mut h = g.clone();
        type Way = fn(ObjId) -> Action;
            h.determinize(1, seed);
        type Way = fn(ObjId) -> Action;
            assert_eq!(h.def_of(bears).name, "Grizzly Bears");
        type Way = fn(ObjId) -> Action;
            assert_eq!(offered(&h), offered(&g));
        type Way = fn(ObjId) -> Action;
            redealt |= h.def_of(unoffered).name == "Serra Angel";
        type Way = fn(ObjId) -> Action;
        }
        type Way = fn(ObjId) -> Action;
        assert!(redealt, "the rest of the hand is dealt anew");
        type Way = fn(ObjId) -> Action;
    }
        type Way = fn(ObjId) -> Action;
}
