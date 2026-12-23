//! Cards push 4, core lane kwcounters: how many keyword, finality and decayed counters are on an object
//! (bolt-core game/w4c_kwcounters.rs). Helpers copied from tests/w4_c_counters3.rs.
//!
//! CR 122.1b: "A keyword counter on a permanent or on a card in a zone other than the battlefield
//! causes that object to gain that keyword." So it has the keyword while it has at least one.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::W3cHKinds;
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

fn rad(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.t8.rad[p].0).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

fn kinds(g: &Game, id: ObjId) -> i32 {
    g.obj(id).kind_counters
}

fn set_kinds(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].kind_counters = n;
}
/// Answers `want` in order as each becomes legal, else the first legal action.
fn answers(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut left = want;
    move |g: &Game| {
        let l = g.legal_actions();
        if left.first().is_some_and(|a| l.contains(a)) {
            left.remove(0)
        } else {
            l[0]
        }
    }
}

/// (seats, the opponent the test is about).
const TABLES: [(usize, usize); 2] = [(2, 1), (4, 2)];

const LIFELINK: W3cHKinds = W3cHKinds::Keyword(Keywords::LIFELINK);
const FINALITY: W3cHKinds = W3cHKinds::One(20);
const DECAYED: W3cHKinds = W3cHKinds::One(21);

fn links(g: &Game, id: ObjId) -> i32 {
    let n = g.w3ch_count_on(id, LIFELINK);
    if g.obj(id).zone == Zone::Battlefield {
        // "Has the keyword" is "has at least one".
        assert_eq!(g.keywords(id).has(Keywords::LIFELINK), n > 0);
    }
    n
}

/// Seat 0's Alchemist's Assistant puts a lifelink counter on `on`.
fn link(g: &mut Game, on: ObjId) {
    untap_basics(g);
    let monkey = graveyard(g, 0, "Alchemist's Assistant");
    act(g, Action::Activate(monkey, 0));
    run(g, pick(vec![obj(on)]));
}

/// A bear of seat 0's with `n` lifelink counters, put there one at a time.
fn linked(g: &mut Game, n: i32) -> ObjId {
    let bear = put(g, 0, "Grizzly Bears");
    for _ in 0..n {
        link(g, bear);
    }
    assert_eq!(links(g, bear), n);
    bear
}

/// Without such counters nothing is stored, and the same cards play as before.
#[test]
fn games_without_these_counters_store_nothing() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Doubling Season");
        let bear = put(&mut g, 0, "Grizzly Bears");
        plus(&mut g, bear, 1);
        zap(&mut g, "Shock", bear, first);
        assert_eq!(g.obj(bear).zone, Zone::Battlefield);
        assert!(g.objects.iter().all(|o| o.more_marks.is_empty()));
        assert!(g.objects.iter().all(|o| o.keyword_counters == Keywords::NONE));
    }
}

#[test]
fn each_keyword_counter_counts() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let bear = linked(&mut g, 3);
        assert_eq!(g.w3ch_count_on(bear, W3cHKinds::Any), 3);
        assert_eq!(g.w3ch_count_on(bear, W3cHKinds::Keyword(Keywords::FLYING)), 0);
        let theirs = put(&mut g, q, "Grizzly Bears");
        link(&mut g, theirs);
        assert_eq!((links(&g, theirs), links(&g, bear)), (1, 3));
    }
}

#[test]
fn doubling_season_puts_two_keyword_counters() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Doubling Season");
        let bear = put(&mut g, 0, "Grizzly Bears");
        link(&mut g, bear);
        assert_eq!(links(&g, bear), 2);
        link(&mut g, bear);
        assert_eq!(links(&g, bear), 4);
    }
}

#[test]
fn doubling_season_puts_two_finality_and_two_decayed_counters() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Doubling Season");
        put(&mut g, 0, "Meathook Massacre II");
        let bear = put(&mut g, 0, "Grizzly Bears");
        zap(&mut g, "Murder", bear, yes_or_first);
        assert_eq!(g.obj(bear).zone, Zone::Battlefield);
        assert_eq!(g.w3ch_count_on(bear, FINALITY), 2);
        assert!(g.obj(bear).finality);

        untap_basics(&mut g);
        let demon = graveyard(&mut g, 0, "Rot-Curse Rakshasa");
        let rot = Action::ActivateX {
            id: demon,
            n: 0,
            victim: None,
            x: 1,
        };
        act(&mut g, rot);
        run(&mut g, pick(vec![obj(bear)]));
        assert_eq!(g.w3ch_count_on(bear, DECAYED), 2);
        assert!(g.obj(bear).decayed);
    }
}

/// Moving one leaves the rest, and the keyword goes with the last one.
#[test]
fn moving_one_keyword_counter_leaves_the_others() {
    for (n, _) in TABLES {
        for (moved, left) in [(1, 1), (2, 0)] {
            let mut g = multi(n);
            let bear = linked(&mut g, 2);
            let elves = put(&mut g, 0, "Llanowar Elves");
            let mut want = vec![Action::Target(obj(elves))];
            want.extend((0..moved).map(|_| Action::Pick(bear)));
            want.push(Action::No);
            cast(&mut g, "Slippery Bogbonder", answers(want));
            assert_eq!((links(&g, bear), links(&g, elves)), (left, moved), "{n} seats");
        }
    }
}

#[test]
fn a_cost_takes_three_keyword_counters_one_by_one() {
    for (n, _) in TABLES {
        for has in [2, 3, 4] {
            let mut g = multi(n);
            let tayam = put(&mut g, 0, "Tayam, Luminous Enigma");
            let bear = linked(&mut g, has);
            untap_basics(&mut g);
            assert_eq!(can(&g, Action::Activate(tayam, 0)), has >= 3);
            if has >= 3 {
                activate(&mut g, tayam, 0, first);
                assert_eq!(links(&g, bear), has - 3);
            }
        }
    }
}

/// CR 701.34a: "give each one additional counter of each kind that permanent or player already has."
#[test]
fn proliferate_adds_a_keyword_counter_to_those_that_have_one() {
    for (n, _) in TABLES {
        for doubled in [false, true] {
            let mut g = multi(n);
            let bear = linked(&mut g, 1);
            let plain = put(&mut g, 0, "Grizzly Bears");
            if doubled {
                put(&mut g, 0, "Doubling Season");
            }
            untap_basics(&mut g);
            let spell = hand(&mut g, 0, "Steady Progress");
            act(&mut g, Action::Cast(spell));
            let mut asked = false;
            run(&mut g, |g| {
                if matches!(g.decision, Some(Decision::Proliferate { .. })) {
                    asked = true;
                    assert!(!can(g, Action::Pick(plain)));
                    if can(g, Action::Pick(bear)) {
                        return Action::Pick(bear);
                    }
                    return Action::Yes;
                }
                first(g)
            });
            assert!(asked, "{n} seats");
            assert_eq!(links(&g, bear), if doubled { 3 } else { 2 });
            assert_eq!(links(&g, plain), 0);
        }
    }
}

#[test]
fn doubling_each_kind_doubles_keyword_counters() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let vorel = put(&mut g, 0, "Vorel of the Hull Clade");
        let bear = linked(&mut g, 2);
        plus(&mut g, bear, 3);
        untap_basics(&mut g);
        activate(&mut g, vorel, 0, pick(vec![obj(bear)]));
        assert_eq!((links(&g, bear), g.obj(bear).counters), (4, 6));
    }
}

#[test]
fn another_of_each_kind_adds_one() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let pirate = put(&mut g, 0, "Skyship Plunderer");
        let bear = linked(&mut g, 2);
        combat(&mut g, &[(pirate, q)], pick(vec![obj(bear)]));
        assert_eq!(links(&g, bear), 3);
    }
}

/// None is left behind: the next one put is the only one.
#[test]
fn removing_all_counters_takes_every_keyword_counter() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let bear = linked(&mut g, 3);
        g.objects[bear.0 as usize].finality = true;
        g.objects[bear.0 as usize].decayed = true;
        let hexmage = put(&mut g, 0, "Vampire Hexmage");
        activate(&mut g, hexmage, 0, pick(vec![obj(bear)]));
        assert_eq!(g.w3ch_count_on(bear, W3cHKinds::Any), 0);
        link(&mut g, bear);
        assert_eq!(links(&g, bear), 1);
    }
}

/// CR 122.2, 400.7: a new object has none, and CR 122.8: "the player puts the same number of each kind
/// of counter the first object had onto the second object."
#[test]
fn a_dead_creatures_keyword_counters_all_go_on_another() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Host of the Hereafter");
        let elves = put(&mut g, 0, "Llanowar Elves");
        let bear = linked(&mut g, 3);
        zap(&mut g, "Murder", bear, pick(vec![obj(elves)]));
        assert_eq!(links(&g, elves), 3);
        assert_eq!(g.obj(bear).zone, Zone::Graveyard);
        assert!(g.obj(bear).more_marks.is_empty());
    }
}

#[test]
fn a_creature_cast_again_has_none() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let bear = linked(&mut g, 3);
        zap(&mut g, "Unsummon", bear, first);
        untap_basics(&mut g);
        cast_with(&mut g, bear, first);
        assert_eq!(links(&g, bear), 0);
        link(&mut g, bear);
        assert_eq!(links(&g, bear), 1);
    }
}

#[test]
fn effects_that_count_counters_count_them_all() {
    for (n, q) in TABLES {
        // Thief of Blood: a +1/+1 counter for each removed from any permanent.
        let mut g = multi(n);
        let bear = linked(&mut g, 2);
        let theirs = put(&mut g, q, "Grizzly Bears");
        plus(&mut g, theirs, 1);
        let thief = cast(&mut g, "Thief of Blood", first);
        assert_eq!((g.obj(thief).counters, links(&g, bear)), (3, 0));

        // Parting Thoughts: "the number of counters on that creature".
        let mut g = multi(n);
        let bear = linked(&mut g, 2);
        plus(&mut g, bear, 1);
        zap(&mut g, "Parting Thoughts", bear, first);
        assert_eq!((hands(&g)[0], life(&g)[0]), (3, 37));
    }
}

/// A copy has none of them (CR 707.2).
#[test]
fn a_copy_has_no_keyword_counters() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let bear = linked(&mut g, 2);
        zap(&mut g, "Cackling Counterpart", bear, first);
        let clone = tokens(&g, 0, "Grizzly Bears")[0];
        assert_eq!((links(&g, clone), links(&g, bear)), (0, 2));
    }
}
