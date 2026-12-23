//! Cards push 4, core lane trek4: Pavel Chekov, Lieutenant Nyota Uhura and Ambulatory Reactor. Scripts
//! in src/scripts/w4_c_trek4.rs. Helpers copied from tests/w4_c_trek.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::LpPbWhy;
use bolt_core::game::MAX_SEATS;
use bolt_core::W4cReplaceAsk;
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
    // Empty hands: no discards in cleanup steps, and hand sizes count what a test did.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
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

/// Seat `q`'s turn `turn`, at its first main phase with priority, answering with `f`. Played through,
/// not `start_turn`, which skips the cleanup step's "until end of turn".
fn turn_with(g: &mut Game, turn: u32, q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 5000, "stuck at {:?}", g.pending);
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn turn_of(g: &mut Game, turn: u32, q: usize) {
    turn_with(g, turn, q, first);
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

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn plus(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters += n;
}

/// Passes to `step` of the active player's turn, answering everything with `f`; no attacks or blocks.
fn drive(g: &mut Game, step: Step, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != step || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers, answering with `f`.
fn attack(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// `attack`, then the rest of combat with no blocks, to the second main phase.
fn combat(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    attack(g, who, &mut f);
    drive(g, Step::Main2, f);
}

/// Seat 0's basic lands untap, so that each spell a test casts can be paid for.
fn untap_basics(g: &mut Game) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, 0, land) {
            g.objects[id.0 as usize].tapped = false;
        }
    }
}

/// Seat 0 casts `spell` at `t` and everything resolves, answering with `f`.
fn zap(g: &mut Game, spell: &str, t: ObjId, mut f: impl FnMut(&Game) -> Action) {
    untap_basics(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(t)));
    run(g, &mut f);
}

/// Seat 0 casts `name` from hand; the permanent it became.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

/// The lane's question being asked.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Library);
    let library = &mut g.players[p].library;
    library.retain(|&x| x != id);
    library.push(id);
    id
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn tap_lands(g: &mut Game, p: usize) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, p, land) {
            g.objects[id.0 as usize].tapped = true;
        }
    }
}

fn attach(g: &mut Game, equipment: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[equipment.0 as usize].attached_to = Some((to, zcc));
}

/// To the active player's attack declaration.
fn to_attacks(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// The seats `c` may attack now.
fn may_attack(g: &Game, c: ObjId) -> Vec<usize> {
    let mut v: Vec<usize> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::AttackPlayer(x, q) if x == c => Some(q),
            _ => None,
        })
        .collect();
    v.sort();
    v
}

#[test]
fn every_lane_w4_c_trek4_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_TREK4_SCRIPTED {
        supported(name);
    }
}

/// The `n` lowest cards of `p`'s library, in id order.
fn bottom(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    let mut v = g.players[p].library[..n].to_vec();
    v.sort_by_key(|c| c.0);
    v
}

// ---- Pavel Chekov, First Posting ----

/// Lane replace's question being asked, and of whom.
fn draw_question(g: &Game) -> Option<(usize, W4cReplaceAsk)> {
    match g.decision {
        Some(Decision::LpPbAsk {
            player,
            why: LpPbWhy::W4cReplacePick(k),
            ..
        }) => Some((player, k)),
        _ => None,
    }
}

/// Casts Divination (two draws), answering each draw's question with the next of `modes`; the
/// questions asked.
fn two_draws(g: &mut Game, modes: [u8; 2]) -> Vec<Option<(usize, W4cReplaceAsk)>> {
    let mut asked = Vec::new();
    let mut left = modes.into_iter();
    cast(g, "Divination", |g| {
        let q = draw_question(g);
        asked.push(q);
        if q == Some((0, W4cReplaceAsk::Draw)) {
            return Action::Mode(left.next().expect("one question for each draw"));
        }
        first(g)
    });
    asked
}

#[test]
fn chekov_finds_a_land_or_a_nonland_card() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        put(&mut g, 0, "Pavel Chekov, First Posting");
        let murder = top(&mut g, 0, "Murder");
        let forest = top(&mut g, 0, "Forest");
        let lions = top(&mut g, 0, "Savannah Lions");
        let bear = top(&mut g, 0, "Grizzly Bears");
        let size = g.players[0].library.len();
        let drawn = g.draws_this_turn[0];
        let question = Some((0, W4cReplaceAsk::Draw));
        // A land: past the Bears and the Lions, whose order isn't asked. Then a nonland card.
        let asked = two_draws(&mut g, [1, 2]);
        assert_eq!(asked, [question, question], "{seats} seats");
        assert_eq!((zone(&g, forest), zone(&g, murder)), (Zone::Hand, Zone::Hand));
        assert_eq!(bottom(&g, 0, 2), [lions, bear], "{seats} seats");
        assert_eq!(g.players[0].library.len(), size - 2);
        assert_eq!(g.draws_this_turn[0], drawn, "a replaced draw isn't one");
    }
}

/// "You may": the draw itself.
#[test]
fn chekov_may_let_you_draw() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        put(&mut g, 0, "Pavel Chekov, First Posting");
        let murder = top(&mut g, 0, "Murder");
        let forest = top(&mut g, 0, "Forest");
        let drawn = g.draws_this_turn[0];
        assert_eq!(two_draws(&mut g, [0, 0]).len(), 2);
        assert_eq!((zone(&g, forest), zone(&g, murder)), (Zone::Hand, Zone::Hand));
        assert_eq!(g.draws_this_turn[0], drawn + 2, "{seats} seats");
    }
}

/// No card of the chosen kind: all of the library was revealed and goes back.
#[test]
fn chekov_without_a_card_of_that_kind_draws_nothing() {
    for seats in [2, 4] {
        let mut g = game_n(seats); // a library of Plains
        put(&mut g, 0, "Pavel Chekov, First Posting");
        let size = g.players[0].library.len();
        two_draws(&mut g, [2, 2]);
        assert!(g.players[0].hand.is_empty(), "{seats} seats");
        assert_eq!(g.players[0].library.len(), size);
        assert!(!g.players[0].lost);
    }
}

/// The rest really is in a random order: over many seeds both orders come up.
#[test]
fn chekovs_rest_is_in_a_random_order() {
    for seats in [2, 4] {
        let mut orders = std::collections::HashSet::new();
        for seed in 0..40 {
            let mut g = game_n(seats);
            g.determinize(0, seed); // reseeds the game's random numbers; what follows is put on top after
            put(&mut g, 0, "Pavel Chekov, First Posting");
            top(&mut g, 0, "Forest");
            let lions = top(&mut g, 0, "Savannah Lions");
            top(&mut g, 0, "Grizzly Bears");
            two_draws(&mut g, [1, 0]);
            orders.insert(g.players[0].library[0] == lions);
        }
        assert_eq!(orders.len(), 2, "{seats} seats");
    }
}

/// In the draw step too, and only for its controller.
#[test]
fn chekov_is_asked_about_in_your_draw_step_only() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        put(&mut g, 0, "Pavel Chekov, First Posting");
        let mut asks = Vec::new();
        turn_with(&mut g, 3 + seats as u32, 0, |g| {
            if let Some((p, _)) = draw_question(g) {
                asks.push((g.turn, g.step, p));
            }
            first(g)
        });
        assert_eq!(asks, [(3 + seats as u32, Step::Draw, 0)], "{seats} seats");
    }
}

/// With Abundance too, the order is its controller's to choose, as Abundance says.
#[test]
fn chekov_with_abundance_leaves_the_order_to_you() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        put(&mut g, 0, "Pavel Chekov, First Posting");
        put(&mut g, 0, "Abundance");
        top(&mut g, 0, "Forest");
        top(&mut g, 0, "Savannah Lions");
        top(&mut g, 0, "Grizzly Bears");
        let asked = two_draws(&mut g, [1, 0]);
        let k = |k| Some((0, k));
        let want = [
            k(W4cReplaceAsk::Draw),
            k(W4cReplaceAsk::Bottom),
            k(W4cReplaceAsk::Draw),
        ];
        assert_eq!(asked, want, "{seats} seats");
    }
}

// ---- Lieutenant Nyota Uhura ----

const KNIGHT: &str = "Foulmire Knight // Profane Insight"; // {B} creature, {2}{B} instant

/// Uhura's ability, aimed at `q`, to its free cast (or, if there's nothing to cast, resolved).
fn strange_new_worlds(g: &mut Game, uhura: ObjId, q: usize) {
    act(g, Action::Activate(uhura, 0));
    let mut guard = 0;
    while !(g.items.is_empty() && matches!(g.pending, Pending::Priority(_)))
        && !matches!(g.pending, Pending::FreeCast(_))
    {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => pick(vec![Target::Player(q)])(g),
        };
        act(g, a);
    }
}

/// The casts a free-cast window offers.
fn casts(g: &Game) -> Vec<Action> {
    let mut v = g.legal_actions();
    v.retain(|a| *a != Action::PassPriority);
    v.sort_by_key(|a| format!("{a:?}"));
    v
}

/// X is five here (each basic land's name once): an instant or sorcery spell among the five cards,
/// an adventurer card's Adventure included, and the other cards on the bottom of that library.
#[test]
fn uhura_casts_one_instant_or_sorcery_spell_of_an_opponents() {
    for seats in [2, 4] {
        for adventure in [false, true] {
            let mut g = game_n(seats);
            let q = seats - 1;
            let uhura = put(&mut g, 0, "Lieutenant Nyota Uhura");
            let sixth = top(&mut g, q, "Divination");
            let bear = top(&mut g, q, "Grizzly Bears");
            let forest = top(&mut g, q, "Forest");
            let knight = top(&mut g, q, KNIGHT);
            let divination = top(&mut g, q, "Divination");
            let murder = top(&mut g, q, "Murder"); // nothing to kill but Uhura: it can still be cast
            let sizes: Vec<usize> = (0..seats).map(|p| g.players[p].library.len()).collect();
            strange_new_worlds(&mut g, uhura, q);
            assert_eq!(g.pending, Pending::FreeCast(0), "{seats} seats");
            assert!(o(&g, uhura).tapped);
            let mut want = vec![
                Action::Cast(divination),
                Action::Cast(murder),
                Action::CastOmen(knight),
            ];
            want.sort_by_key(|a| format!("{a:?}"));
            assert_eq!(casts(&g), want, "not the Knight itself, nor the sixth card");
            let (cast, other, spell) = if adventure {
                (knight, divination, Action::CastOmen(knight))
            } else {
                (divination, knight, Action::Cast(divination))
            };
            act(&mut g, spell);
            settle(&mut g);
            assert_eq!(g.players[0].hand.len(), if adventure { 1 } else { 2 }, "you drew");
            if adventure {
                assert_eq!(zone(&g, cast), Zone::Exile, "on an adventure");
            } else {
                assert!(g.players[q].graveyard.contains(&cast), "its owner's graveyard");
            }
            let mut rest = vec![bear, forest, other, murder];
            rest.sort_by_key(|c| c.0);
            assert_eq!(bottom(&g, q, 4), rest, "{seats} seats");
            assert_eq!(g.players[q].library.last(), Some(&sixth));
            assert_eq!(g.players[q].library.len(), sizes[q] - 1);
            for p in 1..q {
                assert_eq!(g.players[p].library.len(), sizes[p]);
            }
        }
    }
}

/// "You may": all of them go to the bottom. X counts names, not lands: a sixth name is a sixth card.
#[test]
fn uhura_counts_differently_named_lands_and_may_cast_nothing() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let q = 1;
        let uhura = put(&mut g, 0, "Lieutenant Nyota Uhura");
        put(&mut g, 0, "Command Tower");
        put(&mut g, 0, "Command Tower");
        let seventh = top(&mut g, q, "Murder");
        let divination = top(&mut g, q, "Divination");
        let mut six = vec![divination];
        for _ in 0..5 {
            six.push(top(&mut g, q, "Grizzly Bears"));
        }
        let size = g.players[q].library.len();
        strange_new_worlds(&mut g, uhura, q);
        assert_eq!(casts(&g), [Action::Cast(divination)], "{seats} seats");
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        six.sort_by_key(|c| c.0);
        assert_eq!(bottom(&g, q, 6), six, "{seats} seats");
        assert_eq!(g.players[q].library.last(), Some(&seventh));
        assert_eq!(g.players[q].library.len(), size);
        assert!(g.exile.is_empty());
    }
}

/// No instant or sorcery spell among them: nothing is asked. Only an opponent can be the target.
#[test]
fn uhura_finds_nothing_to_cast() {
    for seats in [2, 4] {
        let mut g = game_n(seats); // libraries of Plains
        let uhura = put(&mut g, 0, "Lieutenant Nyota Uhura");
        let q = seats - 1;
        let size = g.players[q].library.len();
        strange_new_worlds(&mut g, uhura, q);
        assert!(matches!(g.pending, Pending::Priority(_)));
        assert_eq!(g.players[q].library.len(), size, "{seats} seats");
        assert!(g.exile.is_empty());
        let mut g = game_n(seats);
        let uhura = put(&mut g, 0, "Lieutenant Nyota Uhura");
        act(&mut g, Action::Activate(uhura, 0));
        assert!(!can(&g, Action::Target(Target::Player(0))));
    }
}

/// Either half of a split card is an instant or sorcery spell; a modal card with a creature and an
/// artifact face is neither.
#[test]
fn uhura_casts_either_half_of_a_split_card() {
    for seats in [2, 4] {
        for half in [false, true] {
            let mut g = game_n(seats);
            let q = seats - 1;
            let uhura = put(&mut g, 0, "Lieutenant Nyota Uhura");
            let split = top(&mut g, q, "Fire // Ice");
            let birgi = top(&mut g, q, BIRGI);
            strange_new_worlds(&mut g, uhura, q);
            assert_eq!(
                casts(&g),
                [Action::Cast(split), Action::CastOmen(split)],
                "{seats} seats"
            );
            let spell = if half {
                Action::CastOmen(split)
            } else {
                Action::Cast(split)
            };
            act(&mut g, spell);
            settle(&mut g);
            assert!(g.players[q].graveyard.contains(&split), "its owner's graveyard");
            assert_eq!(zone(&g, birgi), Zone::Library, "{seats} seats");
            assert!(g.exile.is_empty());
        }
    }
}

/// No land, so X is 0: no card is exiled, and nothing is asked.
#[test]
fn uhura_without_lands_looks_at_nothing() {
    for seats in [2, 4] {
        let mut g = game_with(seats, 0);
        for _ in 0..2 {
            put(&mut g, 0, "Sol Ring"); // {4}
        }
        let q = seats - 1;
        let uhura = put(&mut g, 0, "Lieutenant Nyota Uhura");
        let murder = top(&mut g, q, "Murder");
        let size = g.players[q].library.len();
        strange_new_worlds(&mut g, uhura, q);
        assert!(o(&g, uhura).tapped, "{seats} seats");
        assert!(matches!(g.pending, Pending::Priority(_)));
        assert_eq!(g.players[q].library.last(), Some(&murder));
        assert_eq!(g.players[q].library.len(), size);
        assert!(g.exile.is_empty());
    }
}

/// A land put onto the battlefield face down (Yedora's Forest) has no name (CR 708.2a): it adds
/// nothing to the count, for Uhura or for Commander Spock.
#[test]
fn a_face_down_land_has_no_name_to_count() {
    for seats in [2, 4] {
        let mut g = multi(seats); // five names
        let q = seats - 1;
        put(&mut g, 0, "Yedora, Grave Gardener");
        let bear = put(&mut g, 0, "Grizzly Bears");
        zap(&mut g, "Murder", bear, yes_or_first);
        assert!(
            o(&g, bear).face_down && g.types_of(bear).land,
            "{seats} seats: a Forest now"
        );
        untap_basics(&mut g);
        let uhura = put(&mut g, 0, "Lieutenant Nyota Uhura");
        let sixth = top(&mut g, q, "Divination");
        for _ in 0..5 {
            top(&mut g, q, "Grizzly Bears");
        }
        let mut h = g.clone();
        strange_new_worlds(&mut g, uhura, q);
        assert!(matches!(g.pending, Pending::Priority(_)), "{seats} seats");
        assert_eq!(g.players[q].library.last(), Some(&sixth));
        // Spock: a card of mana value 5 may be cast, one of 6 may not.
        let s = put(&mut h, 0, "Commander Spock");
        for (card, may) in [("Serra Angel", true), ("Shivan Dragon", false)] {
            let mut g = h.clone();
            let c = top(&mut g, 0, card);
            attack(&mut g, &[(s, q)], first);
            let offered = g.pending == Pending::FreeCast(0) && casts(&g).contains(&Action::Cast(c));
            assert_eq!(offered, may, "{seats} seats: {card}");
        }
    }
}

// ---- Ambulatory Reactor ----

const REACTOR: &str = "Ambulatory Reactor";

/// The untapped permanents among `v`.
fn untapped(g: &Game, v: &[ObjId]) -> usize {
    v.iter().filter(|&&x| !o(g, x).tapped).count()
}

/// {C} for an artifact spell, from the Reactor itself and each other artifact creature of yours; no
/// mana for any other spell.
#[test]
fn reactor_gives_artifact_creatures_mana_for_artifact_spells() {
    for seats in [2, 4] {
        let mut g = game_with(seats, 0);
        let signet = hand(&mut g, 0, "Arcane Signet"); // {2}
        let bear = hand(&mut g, 0, "Grizzly Bears"); // {1}{G}
        let reactor = put(&mut g, 0, REACTOR);
        assert!(!can(&g, Action::Cast(signet)), "{seats} seats: one mana");
        let thopter = put(&mut g, 0, "Ornithopter");
        assert!(can(&g, Action::Cast(signet)), "{seats} seats");
        let mut land = g.clone();
        act(&mut g, Action::Cast(signet));
        settle(&mut g);
        assert_eq!(zone(&g, signet), Zone::Battlefield);
        assert_eq!(untapped(&g, &[reactor, thopter]), 0, "both paid");
        // A Forest for the {G}: its {1} can't come from them.
        put(&mut land, 0, "Forest");
        assert!(!can(&land, Action::Cast(bear)), "not an artifact spell");
        put(&mut land, 0, "Forest");
        assert!(can(&land, Action::Cast(bear)));
        act(&mut land, Action::Cast(bear));
        settle(&mut land);
        assert_eq!(untapped(&land, &[reactor, thopter]), 2, "the Forests paid");
    }
}

/// And for abilities of artifact sources only.
#[test]
fn reactors_mana_pays_for_artifacts_abilities() {
    for seats in [2, 4] {
        let mut g = game_with(seats, 0);
        let brute = put(&mut g, 0, "Gingerbrute");
        let thopter = put(&mut g, 0, "Ornithopter");
        let uhura = put(&mut g, 0, "Lieutenant Nyota Uhura"); // {4}, {T}
        let signet = put(&mut g, 0, "Arcane Signet"); // {T}: a color of the commander's identity
        g.objects[signet.0 as usize].tapped = true;
        assert!(!can(&g, Action::Activate(brute, 0)), "{seats} seats: no mana");
        let reactor = put(&mut g, 0, REACTOR);
        let more = put(&mut g, 0, "Ornithopter");
        assert!(can(&g, Action::Activate(brute, 0)), "{seats} seats");
        // "{2}, {T}, Sacrifice": the Gingerbrute can't pay for its own {T} ability.
        assert!(can(&g, Action::Activate(brute, 1)));
        let all = [brute, thopter, reactor, more];
        assert_eq!(untapped(&g, &all), 4);
        assert!(
            !can(&g, Action::Activate(uhura, 0)),
            "four mana, but she's no artifact"
        );
        let before = g.players[0].life;
        activate(&mut g, brute, 1, first);
        assert_eq!(g.players[0].life, before + 3);
        assert_eq!(
            untapped(&g, &[thopter, reactor, more]),
            1,
            "{seats} seats: two paid"
        );
    }
}

/// CR 302.6: {T} needs a creature that has been yours since your turn began. Only creatures, only
/// yours, only while the Reactor is there.
#[test]
fn reactor_counts_only_your_ready_artifact_creatures() {
    for seats in [2, 4] {
        let mut g = game_with(seats, 0);
        let ring = hand(&mut g, 0, "Sol Ring"); // {1}
        let theirs = put(&mut g, seats - 1, REACTOR);
        let thopter = put(&mut g, 0, "Ornithopter");
        assert!(
            !can(&g, Action::Cast(ring)),
            "{seats} seats: another player's Reactor"
        );
        let reactor = put(&mut g, 0, REACTOR);
        let turn = g.turn;
        for x in [thopter, reactor] {
            g.objects[x.0 as usize].since_turn = turn;
        }
        assert!(!can(&g, Action::Cast(ring)), "{seats} seats: both new");
        let ship = put(&mut g, 0, "U.S.S. Stargazer, Here and There");
        put(&mut g, 0, "Grizzly Bears");
        assert!(!can(&g, Action::Cast(ring)), "not a creature; not an artifact");
        g.objects[ship.0 as usize].kind_counters = 6;
        assert!(
            can(&g, Action::Cast(ring)),
            "{seats} seats: an artifact creature now"
        );
        act(&mut g, Action::Cast(ring));
        settle(&mut g);
        assert_eq!(zone(&g, ring), Zone::Battlefield);
        assert!(o(&g, ship).tapped && !o(&g, theirs).tapped);
    }
}

/// A mana ability of its own stays: one tap, one of the two.
#[test]
fn reactor_leaves_a_mana_creatures_own_ability() {
    for seats in [2, 4] {
        let mut g = game_with(seats, 0);
        let myr = put(&mut g, 0, "Copper Myr"); // {T}: Add {G}
        let reactor = put(&mut g, 0, REACTOR);
        let elves = hand(&mut g, 0, "Llanowar Elves"); // {G}
        let signet = hand(&mut g, 0, "Arcane Signet"); // {2}
        let eye = hand(&mut g, 0, "Pilgrim's Eye"); // {3}
        assert!(can(&g, Action::Cast(elves)) && can(&g, Action::Cast(signet)));
        assert!(!can(&g, Action::Cast(eye)), "{seats} seats: two taps, two mana");
        act(&mut g, Action::Cast(elves));
        settle(&mut g);
        assert!(o(&g, myr).tapped && !o(&g, reactor).tapped);
    }
}

/// Its {C} costs {T} and nothing else, also from a creature whose own mana ability costs life: "a player
/// with only 1 life can't pay a cost of 2 life" (CR 118.3) is about that ability only.
#[test]
fn reactors_mana_doesnt_cost_the_creatures_life() {
    const SCULPTOR: &str = "Etherium Sculptor"; // {1}{U}
    for name in ["Myr Convert", SCULPTOR] {
        supported(name);
    }
    for seats in [2, 4] {
        for n in [1, 3, 20] {
            let mut g = game_with(seats, 0);
            g.players[0].life = n;
            let convert = put(&mut g, 0, "Myr Convert"); // {T}, Pay 2 life: one mana of any color
            let reactor = put(&mut g, 0, REACTOR);
            let signet = hand(&mut g, 0, "Arcane Signet"); // {2}
            let sculptor = hand(&mut g, 0, SCULPTOR);
            let at = format!("{seats} seats, {n} life");
            // {2}: both only tap.
            let mut free = g.clone();
            act(&mut free, Action::Cast(signet));
            settle(&mut free);
            assert_eq!(zone(&free, signet), Zone::Battlefield, "{at}");
            assert_eq!(untapped(&free, &[convert, reactor]), 0, "{at}");
            assert_eq!((free.players[0].life, free.players[0].lost), (n, false), "{at}");
            // {U} has to come from its own ability.
            assert_eq!(can(&g, Action::Cast(sculptor)), n > 1, "{at}");
            if n > 1 {
                act(&mut g, Action::Cast(sculptor));
                settle(&mut g);
                assert_eq!(untapped(&g, &[convert, reactor]), 0, "{at}");
                assert_eq!(g.players[0].life, n - 2, "{at}");
            }
        }
        // With a Signet's help too: {1} from the creature, then {W}{U} for {1}{U}.
        let mut g = game_with(seats, 0);
        g.players[0].life = 1;
        let convert = put(&mut g, 0, "Myr Convert");
        let reactor = put(&mut g, 0, REACTOR);
        g.objects[reactor.0 as usize].tapped = true;
        let azorius = put(&mut g, 0, "Azorius Signet");
        let sculptor = hand(&mut g, 0, SCULPTOR);
        act(&mut g, Action::Cast(sculptor));
        settle(&mut g);
        assert_eq!(zone(&g, sculptor), Zone::Battlefield, "{seats} seats");
        assert_eq!(untapped(&g, &[convert, azorius]), 0);
        assert_eq!(g.players[0].life, 1, "{seats} seats");
    }
}

/// Nor the creature itself: a Treasure that's an artifact creature taps for {C} and stays.
#[test]
fn reactors_mana_doesnt_sacrifice_a_treasure_creature() {
    for seats in [2, 4] {
        let mut g = game_with(seats, 1);
        cast(&mut g, "Strike It Rich", first);
        let treasure = tokens(&g, 0, "Treasure")[0];
        g.objects[treasure.0 as usize].since_turn = 0;
        let brain = put(&mut g, 0, "Living Brain, Mechanical Marvel");
        let brute = put(&mut g, 0, "Gingerbrute"); // {1}: an ability without {T}
        let reactor = put(&mut g, 0, REACTOR);
        let mut guard = 0;
        while !(g.types_of(treasure).creature && g.pending == Pending::Priority(0)) {
            guard += 1;
            assert!(guard < 100, "stuck at {:?} {:?}", g.pending, g.step);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => pick(vec![obj(treasure)])(&g),
            };
            act(&mut g, a);
        }
        tap_lands(&mut g, 0);
        for x in [brain, brute, reactor] {
            g.objects[x.0 as usize].tapped = true;
        }
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let mut own = g.clone();
        assert!(can(&g, Action::Activate(brute, 0)), "{seats} seats");
        act(&mut g, Action::Activate(brute, 0));
        settle(&mut g);
        assert_eq!(zone(&g, treasure), Zone::Battlefield, "{seats} seats");
        assert!(o(&g, treasure).tapped);
        // For {R} it's still its own ability.
        act(&mut own, Action::Cast(bolt));
        run(&mut own, pick(vec![Target::Player(1)]));
        assert_eq!(own.players[1].life, 37, "{seats} seats");
        assert!(tokens(&own, 0, "Treasure").is_empty(), "sacrificed");
    }
}

/// A creature that lost its abilities has neither mana ability.
#[test]
fn reactor_gives_nothing_to_a_creature_without_abilities() {
    for seats in [2, 4] {
        for lost in [false, true] {
            let mut g = game_with(seats, 0);
            let convert = put(&mut g, 0, "Myr Convert");
            let reactor = put(&mut g, 0, REACTOR);
            g.objects[reactor.0 as usize].tapped = true;
            let ring = hand(&mut g, 0, "Sol Ring"); // {1}
            if lost {
                let zcc = o(&g, convert).zcc;
                let change = bolt_core::game::TypeChange {
                    zcc,
                    turn: u32::MAX,
                    lose_abilities: true,
                    ..Default::default()
                };
                g.objects[convert.0 as usize].type_changes.push(change);
            }
            assert_eq!(can(&g, Action::Cast(ring)), !lost, "{seats} seats");
        }
    }
}

/// What adds mana as a permanent or a creature is tapped for mana adds to the Reactor's {C} too, with
/// one tap.
#[test]
fn reactors_mana_is_multiplied_like_any_other() {
    // The card, and what one tap makes for artifacts with it.
    let adders = [
        ("Nyxbloom Ancient", 3),       // three times as much
        ("Leyline of Abundance", 2),   // an additional {G}
        ("Kinnan, Bonder Prodigy", 2), // one more of a type it produced
        ("Forsaken Monument", 2),      // an additional {C}
        ("Grizzly Bears", 1),
    ];
    for seats in [2, 4] {
        for (name, makes) in adders {
            supported(name);
            for mana_creature in [false, true] {
                let mut g = game_with(seats, 0);
                g.players[0].life = 1;
                let reactor = put(&mut g, 0, REACTOR);
                let convert = put(&mut g, 0, "Myr Convert"); // can't pay its own 2 life
                let (one, other) = if mana_creature {
                    (convert, reactor)
                } else {
                    (reactor, convert)
                };
                g.objects[other.0 as usize].tapped = true;
                put(&mut g, 0, name);
                let at = format!("{seats} seats: {name}, {mana_creature}");
                let cards = ["Sol Ring", "Arcane Signet", "Pilgrim's Eye", "Solemn Simulacrum"];
                let cards = cards.map(|c| hand(&mut g, 0, c)); // {1}, {2}, {3}, {4}
                let castable = cards.iter().filter(|&&c| can(&g, Action::Cast(c))).count();
                assert_eq!(castable, makes, "{at}");
                act(&mut g, Action::Cast(cards[makes - 1]));
                settle(&mut g);
                assert_eq!(zone(&g, cards[makes - 1]), Zone::Battlefield, "{at}");
                assert!(o(&g, one).tapped, "{at}");
                let gained = if name == "Forsaken Monument" { 2 } else { 0 }; // a colorless spell
                assert_eq!(g.players[0].life, 1 + gained, "{at}");
            }
        }
    }
}

// ---- a changeling assimilated (CR 613.3, 702.73a; game/w4c_gaps1.rs) ----

/// Player 0 assimilates the last opponent's `name` with Gift of Perfection.
fn assimilate(g: &mut Game, name: &str) -> ObjId {
    let last = g.n_players() - 1;
    let c = top(g, last, name);
    cast(g, "Gift of Perfection", first);
    assert_eq!((zone(g, c), o(g, c).controller), (Zone::Battlefield, 0));
    c
}

/// It loses all other creature types, those of changeling too; any other changeling keeps them all.
#[test]
fn an_assimilated_changeling_is_only_a_borg() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let free = put(&mut g, 0, "Changeling Outcast");
        let c = assimilate(&mut g, "Changeling Outcast");
        assert!(g.has_subtype(c, "Borg") && g.types_of(c).artifact);
        for t in ["Shapeshifter", "Elf", "Human", "Zombie"] {
            assert!(!g.has_subtype(c, t), "{seats} seats: {t}");
            assert!(g.has_subtype(free, t), "{seats} seats: {t}, not assimilated");
        }
        assert!(g.has_subtype(free, "Borg") && !g.types_of(free).artifact);
        // A type it gets later counts.
        g.objects[c.0 as usize].extra_subtypes.push("Elf");
        assert!(g.has_subtype(c, "Elf") && !g.has_subtype(c, "Human"));
        // In a new zone it's a new object: every creature type again.
        zap(&mut g, "Murder", c, first);
        assert_eq!(zone(&g, c), Zone::Graveyard);
        assert!(g.has_subtype(c, "Human"));
    }
}

/// Coat of Arms compares two creatures' types without asking `has_subtype`.
#[test]
fn an_assimilated_changeling_shares_only_borg() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let elves = put(&mut g, 0, "Llanowar Elves"); // 1/1
        let c = assimilate(&mut g, "Changeling Outcast"); // 1/1 and a counter
        put(&mut g, 0, "Coat of Arms");
        assert_eq!((g.power(c), g.power(elves)), (2, 1), "{seats} seats: none shared");
        let free = put(&mut g, 0, "Changeling Outcast"); // an Elf and a Borg
        assert_eq!(
            (g.power(c), g.power(elves), g.power(free)),
            (3, 2, 3),
            "{seats} seats"
        );
        // An assimilated Elf isn't one either: it shares Borg with the two, nothing with the Elf.
        let borg = assimilate(&mut g, "Llanowar Elves");
        assert_eq!(
            (g.power(c), g.power(elves), g.power(free), g.power(borg)),
            (4, 2, 4, 4),
            "{seats} seats"
        );
    }
}

/// As it dies it's looked at as it last existed (CR 603.10a): a Borg, no Zombie.
#[test]
fn an_assimilated_changeling_dies_as_a_borg() {
    for seats in [2, 4] {
        for (kind, sees_borg, sees_free) in [("Zombie", 0, 1), ("Borg", 1, 1)] {
            let mut g = multi(seats);
            let free = put(&mut g, 0, "Changeling Outcast");
            let c = assimilate(&mut g, "Changeling Outcast");
            let watcher = put(&mut g, 0, "Species Specialist");
            g.objects[watcher.0 as usize].chosen_type = Some(kind.to_string());
            put(&mut g, 0, "Plague Belcher"); // another Zombie dies: each opponent loses 1 life
            for (x, draws, loss) in [(c, sees_borg, 0), (free, sees_free, 1)] {
                let (held, before) = (hands(&g)[0], life(&g));
                zap(&mut g, "Murder", x, yes_or_first);
                assert_eq!(zone(&g, x), Zone::Graveyard);
                assert_eq!(hands(&g)[0], held + draws, "{seats} seats: {kind}");
                let after: Vec<i32> = (0..seats).map(|p| before[p] - i32::from(p > 0) * loss).collect();
                assert_eq!(life(&g), after, "{seats} seats: a Zombie or not");
            }
        }
    }
}

/// Heirloom Blade: "a creature card that shares a creature type with it", as it last existed. An
/// assimilated Elf or changeling is a Borg only; a changeling that isn't assimilated shares any type.
#[test]
fn heirloom_blade_looks_for_a_borg_after_an_assimilated_creature() {
    const BORG: &str = "Assembly Specialist";
    for name in ["Heirloom Blade", BORG] {
        supported(name);
    }
    for seats in [2, 4] {
        for (name, borg) in [
            ("Llanowar Elves", true),
            ("Changeling Outcast", true),
            ("Llanowar Elves", false),
            ("Changeling Outcast", false),
        ] {
            let mut g = multi(seats);
            let c = if borg {
                assimilate(&mut g, name)
            } else {
                put(&mut g, 0, name)
            };
            let blade = put(&mut g, 0, "Heirloom Blade");
            attach(&mut g, blade, c);
            let specialist = top(&mut g, 0, BORG);
            let elf = top(&mut g, 0, "Elvish Archdruid"); // on top
            zap(&mut g, "Murder", c, yes_or_first);
            let (found, left) = if borg {
                (specialist, elf)
            } else {
                (elf, specialist)
            };
            assert_eq!(
                (zone(&g, found), zone(&g, left)),
                (Zone::Hand, Zone::Library),
                "{seats} seats: {name}, {borg}"
            );
        }
    }
}

// ---- Commander Spock's other halves and faces (game/w4c_gaps1.rs with game/w4c_freecast.rs) ----

/// Commander Spock attacks with `lands` as player 0's lands and `card` on top of the library: the
/// casts he offers.
fn spock(seats: usize, lands: &[&str], card: &str) -> (Game, ObjId, Vec<Action>) {
    let mut g = game_with(seats, 0);
    g.multi_combat = seats > 2;
    for l in lands {
        put(&mut g, 0, l);
    }
    let s = put(&mut g, 0, "Commander Spock");
    let c = top(&mut g, 0, card);
    attack(&mut g, &[(s, seats - 1)], first);
    let offered = match g.pending {
        Pending::FreeCast(0) => casts(&g),
        _ => Vec::new(),
    };
    (g, c, offered)
}

const HALVAR: &str = "Halvar, God of Battle // Sword of the Realms"; // {2}{W}{W}, {1}{W}
const BIRGI: &str = "Birgi, God of Storytelling // Harnfel, Horn of Bounty"; // {2}{R}, {4}{R}

/// "If that spell's mana value is equal to or less than the number of differently named lands you
/// control": each face is measured by itself (CR 712.8c).
#[test]
fn spock_casts_a_back_face_within_his_lands() {
    const FIVE: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    for seats in [2, 4] {
        // Two names: the back only, for nothing.
        let (mut g, halvar, offered) = spock(seats, &FIVE[..2], HALVAR);
        assert_eq!(offered, [Action::CastModal(halvar, 1)], "{seats} seats");
        let held = hands(&g)[0];
        act(&mut g, Action::CastModal(halvar, 1));
        settle(&mut g);
        assert_eq!(zone(&g, halvar), Zone::Battlefield);
        assert!(g.has_subtype(halvar, "Equipment") && !g.types_of(halvar).creature);
        assert_eq!(hands(&g)[0], held, "it isn't on top any more");
        assert!(g.permanents(0).all(|x| !g.types_of(x).land || !o(&g, x).tapped));
        // Three names, one of them twice: the front only.
        let lands = ["Plains", "Plains", "Island", "Swamp"];
        let (_, birgi, offered) = spock(seats, &lands, BIRGI);
        assert_eq!(offered, [Action::Cast(birgi)], "{seats} seats");
        // Five: either.
        let (_, birgi, offered) = spock(seats, &FIVE, BIRGI);
        assert_eq!(offered.len(), 2, "{seats} seats");
        assert!(offered.contains(&Action::Cast(birgi)));
        assert!(offered.contains(&Action::CastModal(birgi, 1)));
        // One: neither, so it's drawn.
        let (g, halvar, offered) = spock(seats, &FIVE[..1], HALVAR);
        assert!(offered.is_empty(), "{seats} seats");
        assert_eq!(zone(&g, halvar), Zone::Hand);
        // Not cast though it could be: drawn, front face up.
        let (mut g, halvar, _) = spock(seats, &FIVE[..2], HALVAR);
        act(&mut g, Action::PassPriority);
        settle(&mut g);
        assert_eq!(zone(&g, halvar), Zone::Hand);
        assert!(!o(&g, halvar).transformed && !o(&g, halvar).cast_free);
    }
}

/// A split card's halves too: Fire and Ice are {1} and one more each.
#[test]
fn spock_casts_either_half_of_a_split_card() {
    for seats in [2, 4] {
        let (_, split, offered) = spock(seats, &["Island", "Swamp"], "Fire // Ice");
        assert!(
            offered.contains(&Action::Cast(split)),
            "{seats} seats: {offered:?}"
        );
        assert!(
            offered.contains(&Action::CastOmen(split)),
            "{seats} seats: {offered:?}"
        );
        let (g, split, offered) = spock(seats, &["Island"], "Fire // Ice");
        assert!(offered.is_empty(), "{seats} seats");
        assert_eq!(zone(&g, split), Zone::Hand);
    }
}

/// A bot's search deals hidden cards anew (`Game::determinize`). The card Spock revealed is known to all,
/// so it stays what it is for every player's search, and so do the casts on offer.
#[test]
fn a_search_keeps_the_card_spock_revealed() {
    for seats in [2, 4] {
        for viewer in 0..seats {
            for seed in 1..=3 {
                let (g, halvar, offered) = spock(seats, &["Plains", "Island"], HALVAR);
                assert_eq!(offered, [Action::CastModal(halvar, 1)]);
                let mut h = g.clone();
                h.determinize(viewer, seed);
                let at = format!("{seats} seats, viewer {viewer}, seed {seed}");
                assert_eq!(h.def_of(halvar).name, g.def_of(halvar).name, "{at}");
                assert_eq!(h.players[0].library.last(), Some(&halvar), "{at}");
                assert_eq!(h.legal_actions(), g.legal_actions(), "{at}");
                let mut cast = h.clone();
                act(&mut cast, Action::CastModal(halvar, 1));
                settle(&mut cast);
                assert_eq!(zone(&cast, halvar), Zone::Battlefield, "{at}");
                let held = h.players[0].hand.len();
                act(&mut h, Action::PassPriority);
                settle(&mut h);
                assert_eq!(
                    (zone(&h, halvar), h.players[0].hand.len()),
                    (Zone::Hand, held + 1),
                    "{at}"
                );
                // A land: while its controller is asked about it.
                let mut g = game_with(seats, 0);
                g.multi_combat = seats > 2;
                put(&mut g, 0, "Commander Spock");
                let forest = top(&mut g, 0, "Forest");
                let s = named(&g, 0, "Commander Spock")[0];
                g.auto_pass = false;
                to_attacks(&mut g);
                act(
                    &mut g,
                    if seats > 2 {
                        Action::AttackPlayer(s, 1)
                    } else {
                        Action::Attack(s)
                    },
                );
                act(&mut g, Action::FinishAttacks);
                while !matches!(g.pending, Pending::Decide(0)) {
                    act(&mut g, Action::PassPriority);
                }
                let mut h = g.clone();
                h.determinize(viewer, seed);
                assert_eq!(h.def_of(forest).name, "Forest", "{at}");
                assert_eq!(h.legal_actions(), g.legal_actions(), "{at}");
            }
        }
    }
}

// ---- Neyali's exiled card (game/w4c_gaps1.rs with game/w4c_freecast.rs) ----

/// "You may play that card during any turn you attacked with a token": any half or face of it, for its
/// cost, in the turn it's exiled and in a later one.
#[test]
fn neyalis_card_may_be_cast_as_its_back_face_or_half() {
    const KNIGHT: &str = "Foulmire Knight // Profane Insight"; // {B}, {2}{B} instant
    for seats in [2, 4] {
        for (name, other) in [(BIRGI, true), (KNIGHT, false)] {
            let mut g = multi(seats);
            put(&mut g, 0, "Neyali, Suns' Vanguard");
            cast(&mut g, "Dragon Fodder", first);
            let goblin = tokens(&g, 0, "Goblin");
            for &t in &goblin {
                g.objects[t.0 as usize].since_turn = 0;
            }
            untap_basics(&mut g);
            let card = top(&mut g, 0, name);
            let way = if other {
                Action::CastModal(card, 1)
            } else {
                Action::CastOmen(card)
            };
            combat(&mut g, &[(goblin[0], seats - 1)], first);
            assert_eq!(zone(&g, card), Zone::Exile);
            assert!(
                can(&g, Action::Cast(card)) && can(&g, way),
                "{seats} seats: {name}"
            );
            turn_of(&mut g, 3 + seats as u32, 0);
            let castable = can(&g, Action::Cast(card)) || can(&g, way);
            assert!(!castable, "{seats} seats: {name}: no token attacked this turn");
            combat(&mut g, &[(goblin[0], seats - 1)], first);
            assert!(
                can(&g, Action::Cast(card)) && can(&g, way),
                "{seats} seats: {name}"
            );
            act(&mut g, way);
            settle(&mut g);
            if other {
                assert_eq!(zone(&g, card), Zone::Battlefield);
                assert!(g.types_of(card).artifact && !g.types_of(card).creature);
            } else {
                assert_eq!(zone(&g, card), Zone::Exile, "on an adventure");
            }
        }
    }
}

/// A modal card whose back is a land may be played as that land, too.
#[test]
fn neyalis_card_may_be_played_as_its_land() {
    const BALA_GED: &str = "Bala Ged Recovery // Bala Ged Sanctuary"; // {2}{G} sorcery, a land
    for seats in [2, 4] {
        let mut g = multi(seats);
        put(&mut g, 0, "Neyali, Suns' Vanguard");
        cast(&mut g, "Dragon Fodder", first);
        let goblin = tokens(&g, 0, "Goblin")[0];
        g.objects[goblin.0 as usize].since_turn = 0;
        let card = top(&mut g, 0, BALA_GED);
        combat(&mut g, &[(goblin, seats - 1)], first);
        assert_eq!(zone(&g, card), Zone::Exile, "{seats} seats");
        assert!(can(&g, Action::PlayLand(card)), "{seats} seats");
        act(&mut g, Action::PlayLand(card));
        settle(&mut g);
        assert_eq!(zone(&g, card), Zone::Battlefield);
        assert!(g.types_of(card).land, "{seats} seats");
    }
}
