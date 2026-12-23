//! Cards push 4, core lane bugs35: rules faults in live cards. Helpers copied from tests/w4_c_cmdr4.rs.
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
    game_led_by(n, k, "Bello, Bard of the Brambles")
}

/// `game_with` with `leader` as the commander of players 0 and 2.
fn game_led_by(n: usize, k: usize, leader: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = [leader, "Ms. Bumbleflower"];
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

/// Whether any way to cast `c` is offered.
fn castable(g: &Game, c: ObjId) -> bool {
    g.legal_actions().iter().any(|a| {
        matches!(a, Action::Cast(x) | Action::CastKicked(x) | Action::CastWith(x, _) | Action::CastFlashback(x)
            | Action::CastAlternative(x) | Action::CastModal(x, _) | Action::CastX(x, _) | Action::CastOmen(x) if *x == c)
    })
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && g.obj(x).tapped)
        .count()
}

/// Leaves `p` exactly `n` untapped lands of each basic type.
fn leave_each(g: &mut Game, p: usize, n: usize) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for (i, x) in named(g, p, land).into_iter().enumerate() {
            g.objects[x.0 as usize].tapped = i >= n;
        }
    }
}

fn tap(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].tapped = true;
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// Chooses `targets` in order, then no more; anything else gets the first legal answer.
fn targets(targets: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    let mut targets = targets.into_iter();
    move |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => targets
            .next()
            .map_or(Action::No, |x| Action::Target(Target::Object(x))),
        _ => first(g),
    }
}

/// Declares `attacks` (attacker, player attacked) and stops with priority once blocks are declared.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &(a, q) in attacks {
        let multi = Action::AttackPlayer(a, q);
        let a = if can(g, multi) { multi } else { Action::Attack(a) };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Plays on to the second main phase with no blocks, answering with `f`.
fn to_main2(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Passes, with no blocks, to `p`'s priority in the declare blockers step.
fn to_blocks(g: &mut Game, p: usize) {
    advance(g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(p) && g.items.is_empty()
    });
}

/// The seat counts every test here plays.
fn seats() -> [usize; 2] {
    [2, 4]
}

// ---------------------------------------------------- 1. modal double-faced cards (CR 712.8b)

const PETER: &str = "Peter Parker // Amazing Spider-Man";
const JENNIFER: &str = "Jennifer Walters // The Sensational She-Hulk";
const TCHALLA: &str = "King T'Challa // Black Panther, Hope Enduring";

/// Every scripted card whose layout is `modal_dfc` can cast its back, and no `transform` card can.
#[test]
fn modal_backs_follow_the_layout_in_the_card_data() {
    let cmd = set("CMD").unwrap();
    let (mut modal, mut transform) = (0, 0);
    for name in cmd.supported_names() {
        let c = cmd.index_of(name).unwrap();
        let layout = cmd.oracle_of(c).unwrap().layout.as_str();
        match layout {
            "modal_dfc" => modal += 1,
            "transform" => transform += 1,
            _ => {}
        }
        assert_eq!(cmd.defs[c].modal_back, layout == "modal_dfc", "{name}: {layout}");
    }
    assert!(modal > 0 && transform > 0);
}

/// Each back is cast from hand for its own mana cost, and is that face on the stack and the
/// battlefield, with its own mana value (CR 202.3b).
#[test]
fn a_modal_back_that_also_transforms_is_cast_for_its_own_cost() {
    for n in seats() {
        for (card, back, cost) in [
            (PETER, "Amazing Spider-Man", 4),
            (JENNIFER, "The Sensational She-Hulk", 6),
            (TCHALLA, "Black Panther, Hope Enduring", 6),
        ] {
            supported(card);
            let mut g = multi(n);
            let c = hand(&mut g, 0, card);
            assert!(can(&g, Action::Cast(c)), "{card}: its front");
            act(&mut g, Action::CastModal(c, 1));
            assert_eq!(zone(&g, c), Zone::Stack);
            assert_eq!(g.def_of(c).name, back);
            assert_eq!(tapped_lands(&g, 0), cost, "{back}");
            settle(&mut g);
            assert_eq!(zone(&g, c), Zone::Battlefield);
            assert_eq!(g.def_of(c).name, back);
            assert_eq!(g.def_of(c).cost.mana_value(), cost as u32, "{back}");
            assert!(tokens(&g, 0, "Spider").is_empty(), "Peter Parker never entered");
        }
    }
}

/// With mana for the front only, only the front is offered.
#[test]
fn a_modal_back_needs_its_own_mana() {
    for n in seats() {
        let mut g = multi(n);
        leave_each(&mut g, 0, 0);
        for land in ["Plains", "Plains"] {
            put(&mut g, 0, land);
        }
        let c = hand(&mut g, 0, PETER);
        assert!(can(&g, Action::Cast(c)));
        assert!(!can(&g, Action::CastModal(c, 1)));
        for land in ["Forest", "Island"] {
            put(&mut g, 0, land);
        }
        assert!(can(&g, Action::CastModal(c, 1)), "{{1}}{{G}}{{W}}{{U}}");
    }
}

/// A back face that left the battlefield is its front again, and the front still turns over.
#[test]
fn the_front_still_transforms_and_the_card_is_its_front_elsewhere() {
    for n in seats() {
        let mut g = multi(n);
        let c = hand(&mut g, 0, PETER);
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        assert_eq!(g.def_of(c).name, PETER);
        assert_eq!(tokens(&g, 0, "Spider").len(), 1);
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        assert_eq!(g.def_of(c).name, "Amazing Spider-Man");
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![obj(c)]));
        assert_eq!(zone(&g, c), Zone::Graveyard);
        assert_eq!(g.def_of(c).name, PETER);
    }
}

/// Flash is each face's own: Black Panther can be cast in another player's turn, Amazing
/// Spider-Man can't.
#[test]
fn a_modal_back_keeps_its_own_timing() {
    for n in seats() {
        let mut g = multi(n);
        let (panther, spider) = (hand(&mut g, 1, TCHALLA), hand(&mut g, 1, PETER));
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(1));
        assert!(can(&g, Action::CastModal(panther, 1)));
        assert!(!can(&g, Action::CastModal(spider, 1)));
        assert!(!can(&g, Action::Cast(spider)));
    }
}

/// A `transform` card's back is never cast from hand (CR 712.8).
#[test]
fn a_transforming_back_is_not_cast_from_hand() {
    for n in seats() {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Malevolent Hermit // Benevolent Geist");
        assert!(can(&g, Action::Cast(c)));
        assert!(!can(&g, Action::CastModal(c, 1)));
    }
}

/// A token copy of a modal double-faced permanent with its back face up has that face up too, and
/// both faces (CR 707.8a).
#[test]
fn a_token_copy_of_a_modal_back_has_its_back_face_up() {
    for n in seats() {
        let mut g = multi(n);
        let hulk = put(&mut g, 1, JENNIFER);
        g.objects[hulk.0 as usize].transformed = true;
        let legion = hand(&mut g, 0, "Clone Legion");
        cast_with(&mut g, legion, pick(vec![Target::Player(1)]));
        assert_eq!(tokens(&g, 0, "The Sensational She-Hulk").len(), 1);
        assert!(tokens(&g, 0, JENNIFER).is_empty());
    }
}
