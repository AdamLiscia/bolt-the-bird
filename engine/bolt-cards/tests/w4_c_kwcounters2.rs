//! Cards push 4, core lane kwcounters2: every kind of counter counts where a card says "a counter":
//! moving one, one more of a chosen kind, costs that remove any counter, The Ozolith and Twitching Doll
//! (bolt-core game/w4c_kwcounters2.rs). Helpers copied from tests/w4_c_kwcounters.rs.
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

const OWN: u8 = 9;
const STUN: u8 = 2;
/// The first kind another card names, as it's offered: numbers from 100 up are the engine's own.
const OFFERED_NAMED: u8 = 96;
const OFFERED_DEFENSE: u8 = 95;

/// The number of keyword `k`'s counters.
fn code(k: Keywords) -> u8 {
    W3cHKinds::Keyword(k).code().expect("one kind")
}

fn on(g: &Game, id: ObjId, k: u8) -> i32 {
    g.w3ch_count_on(id, W3cHKinds::One(k))
}

fn all(g: &Game, id: ObjId) -> i32 {
    g.w3ch_count_on(id, W3cHKinds::Any)
}

/// A creature of `p`'s with `n` lifelink counters.
fn lifelinked(g: &mut Game, p: usize, n: i32) -> ObjId {
    let c = put(g, p, "Grizzly Bears");
    for _ in 0..n {
        link(g, c);
    }
    assert_eq!(links(g, c), n);
    c
}

fn grounds(g: &mut Game, land: ObjId, from: ObjId, to: ObjId, want: Vec<Action>) {
    untap_basics(g);
    g.objects[land.0 as usize].tapped = false;
    act(g, Action::Activate(land, 0));
    act(g, Action::Target(obj(from)));
    assert!(!object_targets(g).contains(&from), "a second target permanent");
    act(g, Action::Target(obj(to)));
    run(g, answers(want));
}

/// Without keyword, finality or named counters, these cards ask and do what they did.
#[test]
fn games_without_these_counters_are_the_same() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let land = put(&mut g, 0, "Nesting Grounds");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let foe = put(&mut g, q, "Grizzly Bears");
        plus(&mut g, bear, 2);
        grounds(&mut g, land, bear, foe, vec![]);
        assert_eq!((g.obj(bear).counters, g.obj(foe).counters), (1, 1));
        assert_eq!(g.w3ch_counters(foe), [(0, 1)]);
        let bolt = hand(&mut g, 0, "Shock");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(obj(foe)));
        settle(&mut g);
        assert!(g.w4ckw2.left.is_empty(), "nothing kept");
        assert!(g.objects.iter().all(|o| o.more_marks.is_empty()));
    }
}

// ---- Nesting Grounds ----

#[test]
fn nesting_grounds_moves_one_keyword_counter() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let land = put(&mut g, 0, "Nesting Grounds");
        let bear = lifelinked(&mut g, 0, 2);
        let foe = put(&mut g, q, "Grizzly Bears");
        grounds(&mut g, land, bear, foe, vec![]);
        assert_eq!((links(&g, bear), links(&g, foe)), (1, 1));
        grounds(&mut g, land, bear, foe, vec![]);
        assert_eq!((links(&g, bear), links(&g, foe)), (0, 2));
    }
}

#[test]
fn nesting_grounds_asks_among_every_kind() {
    for (n, q) in TABLES {
        let link_kind = code(Keywords::LIFELINK);
        for (pick, left) in [(0, (0, 1, 1)), (20, (1, 0, 1)), (link_kind, (1, 1, 0))] {
            let mut g = multi(n);
            let land = put(&mut g, 0, "Nesting Grounds");
            let bear = lifelinked(&mut g, 0, 1);
            plus(&mut g, bear, 1);
            g.objects[bear.0 as usize].finality = true;
            let foe = put(&mut g, q, "Grizzly Bears");
            act(&mut g, Action::Activate(land, 0));
            act(&mut g, Action::Target(obj(bear)));
            act(&mut g, Action::Target(obj(foe)));
            let mut offered = Vec::new();
            run(&mut g, |g| {
                assert!(matches!(g.decision, Some(Decision::MoveCounterKind { .. })));
                offered = g.legal_actions();
                Action::Mode(pick)
            });
            let want = [0, 20, link_kind].map(Action::Mode);
            assert_eq!(offered, want);
            let has = |g: &Game, x: ObjId| (g.obj(x).counters, on(g, x, 20), links(g, x));
            assert_eq!(has(&g, bear), left);
            assert_eq!(all(&g, foe), 1);
            assert_eq!(on(&g, foe, pick), 1);
        }
    }
}

/// CR 122.5: "If either of these actions isn't possible, it's not possible to move a counter, and no
/// counter is removed from or put onto anything."
#[test]
fn a_counter_that_cant_be_put_stays() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let land = put(&mut g, 0, "Nesting Grounds");
        let bear = lifelinked(&mut g, 0, 1);
        let other = put(&mut g, 0, "Llanowar Elves");
        cast(&mut g, "Blossombind", pick(vec![obj(other)])); // "can't have counters put on it"
        grounds(&mut g, land, bear, other, vec![]);
        assert_eq!((links(&g, bear), all(&g, other)), (1, 0));
    }
}

/// A charge counter moved onto a permanent with counters of its own kind isn't one of those.
#[test]
fn nesting_grounds_keeps_the_kinds_name() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let land = put(&mut g, 0, "Nesting Grounds");
        let pit = put(&mut g, 0, "Spawning Pit");
        set_kinds(&mut g, pit, 1); // charge
        let doll = put(&mut g, 0, "Twitching Doll");
        set_kinds(&mut g, doll, 1); // nest
        grounds(&mut g, land, doll, pit, vec![]);
        assert_eq!((kinds(&g, doll), kinds(&g, pit)), (0, 1));
        assert_eq!(all(&g, pit), 2);
        untap_basics(&mut g);
        assert!(!can(&g, Action::Activate(pit, 1)), "two charge counters");
        // The nest counter goes back as one.
        let nest = g.w3ch_counters(pit).iter().find(|k| k.0 >= 100).map(|k| k.0);
        assert!(nest.is_some(), "a kind of its own");
        grounds(&mut g, land, pit, doll, vec![Action::Mode(OFFERED_NAMED)]);
        assert_eq!((kinds(&g, doll), kinds(&g, pit), all(&g, pit)), (1, 1, 1));
    }
}

/// The numbers offered stay below 100: a defense counter's is 95, and one more or one less is a defense
/// counter.
#[test]
fn defense_counters_are_offered_by_a_number_below_a_hundred() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let land = put(&mut g, 0, "Nesting Grounds");
        put(&mut g, 0, "Ichormoon Gauntlet");
        let siege = put(&mut g, 0, "Invasion of Theros // Ephara, Ever-Sheltering");
        g.objects[siege.0 as usize].defense = 4;
        g.objects[siege.0 as usize].shield_counters = 1;
        let foe = put(&mut g, q, "Grizzly Bears");
        act(&mut g, Action::Activate(land, 0));
        act(&mut g, Action::Target(obj(siege)));
        act(&mut g, Action::Target(obj(foe)));
        let mut offered = Vec::new();
        run(&mut g, |g| {
            offered = g.legal_actions();
            Action::Mode(OFFERED_DEFENSE)
        });
        assert_eq!(offered, [12, OFFERED_DEFENSE].map(Action::Mode));
        assert_eq!((g.obj(siege).defense, all(&g, foe)), (3, 1));
        let more = vec![Action::Target(obj(siege)), Action::Mode(OFFERED_DEFENSE)];
        cast(&mut g, "Sol Ring", answers(more));
        assert_eq!((g.obj(siege).defense, g.obj(siege).shield_counters), (4, 1));
    }
}

// ---- Ichormoon Gauntlet ----

#[test]
fn ichormoon_gauntlet_adds_a_keyword_counter() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let foe = lifelinked(&mut g, q, 1);
        put(&mut g, 0, "Ichormoon Gauntlet");
        cast(&mut g, "Sol Ring", pick(vec![obj(foe)]));
        assert_eq!(links(&g, foe), 2);
        // Two kinds: the player chooses.
        plus(&mut g, foe, 1);
        let kind = Action::Mode(code(Keywords::LIFELINK));
        cast(&mut g, "Sol Ring", answers(vec![Action::Target(obj(foe)), kind]));
        assert_eq!((links(&g, foe), g.obj(foe).counters), (3, 1));
        // "Put an additional counter": doubled.
        put(&mut g, q, "Doubling Season");
        cast(&mut g, "Sol Ring", answers(vec![Action::Target(obj(foe)), kind]));
        assert_eq!((links(&g, foe), g.obj(foe).counters), (5, 1));
    }
}

// ---- "remove a counter from this creature" ----

#[test]
fn glen_elendra_guardian_pays_with_a_keyword_counter() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let guardian = put(&mut g, 0, "Glen Elendra Guardian");
        g.objects[guardian.0 as usize].counters = 0;
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(q)));
        assert!(!can(&g, Action::Activate(guardian, 0)), "no counter");
        settle(&mut g);
        link(&mut g, guardian);
        link(&mut g, guardian);
        untap_basics(&mut g);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(q)));
        act(&mut g, Action::Activate(guardian, 0));
        act(&mut g, Action::Target(obj(bolt))); // one kind: nothing asked
        assert_eq!(links(&g, guardian), 1);
        settle(&mut g);
        assert_eq!(life(&g)[q], 37, "only the first one");
    }
}

#[test]
fn reaping_willow_asks_among_every_kind() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let willow = put(&mut g, 0, "Reaping Willow");
        g.objects[willow.0 as usize].counters = -1;
        link(&mut g, willow);
        g.objects[willow.0 as usize].shield_counters = 1;
        let elf = graveyard(&mut g, 0, "Llanowar Elves");
        untap_basics(&mut g);
        act(&mut g, Action::Activate(willow, 0));
        let kind = code(Keywords::LIFELINK);
        assert_eq!(g.legal_actions(), [1, 12, kind].map(Action::Mode));
        act(&mut g, Action::Mode(kind));
        assert_eq!(g.legal_actions(), [1, 12].map(Action::Mode));
        act(&mut g, Action::Mode(12));
        act(&mut g, Action::Target(obj(elf)));
        assert_eq!((links(&g, willow), g.obj(willow).shield_counters), (0, 0));
        assert_eq!(g.obj(willow).counters, -1);
        settle(&mut g);
        assert_eq!(g.obj(elf).zone, Zone::Battlefield);
    }
}

/// "Remove two charge counters": no other kind pays.
#[test]
fn a_charge_counter_cost_takes_only_charge_counters() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let pit = put(&mut g, 0, "Spawning Pit");
        set_kinds(&mut g, pit, 1);
        g.objects[pit.0 as usize].stun = 3;
        assert!(!can(&g, Action::Activate(pit, 1)));
        set_kinds(&mut g, pit, 2);
        act(&mut g, Action::Activate(pit, 1));
        settle(&mut g);
        assert_eq!((kinds(&g, pit), g.obj(pit).stun), (0, 3));
        assert_eq!(tokens(&g, 0, "Spawn").len(), 1);
        let torque = put(&mut g, 0, "Rimefire Torque");
        set_kinds(&mut g, torque, 2);
        g.objects[torque.0 as usize].shield_counters = 2;
        assert!(!can(&g, Action::Activate(torque, 0)));
    }
}

// ---- Tekuthal ----

#[test]
fn tekuthal_counts_and_asks_for_every_kind() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let tekuthal = put(&mut g, 0, "Tekuthal, Inquiry Dominus");
        let theirs = lifelinked(&mut g, q, 1); // not one you control
        let bear = lifelinked(&mut g, 0, 1);
        g.objects[bear.0 as usize].decayed = true;
        untap_basics(&mut g);
        assert!(!can(&g, Action::Activate(tekuthal, 0)), "two counters");
        let elf = put(&mut g, 0, "Llanowar Elves");
        g.objects[elf.0 as usize].quest = 1;
        act(&mut g, Action::Activate(tekuthal, 0));
        let picks = g.legal_actions();
        assert!(picks.contains(&Action::Pick(bear)) && picks.contains(&Action::Pick(elf)));
        assert!(!picks.contains(&Action::Pick(theirs)));
        act(&mut g, Action::Pick(bear));
        assert_eq!(
            g.legal_actions(),
            [21, code(Keywords::LIFELINK)].map(Action::Mode)
        );
        act(&mut g, Action::Mode(21));
        assert!(!g.obj(bear).decayed && links(&g, bear) == 1);
        act(&mut g, Action::Pick(bear)); // one kind left: not asked
        assert_eq!(links(&g, bear), 0);
        act(&mut g, Action::Pick(elf));
        assert_eq!(all(&g, elf), 0);
        settle(&mut g);
        assert!(g.keywords(tekuthal).has(Keywords::INDESTRUCTIBLE));
    }
}

// ---- costs of casting ----

/// Answers `Decision::RemoveCountersForCast` with a counter of kind `k` off `c`.
fn remove(g: &mut Game, c: ObjId, k: u8) {
    let Some(Decision::RemoveCountersForCast { options, .. }) = &g.decision else {
        panic!("{:?}", g.decision);
    };
    let i = options.iter().position(|&o| o == (c, k)).expect("offered");
    act(g, Action::Mode(i as u8));
}

#[test]
fn quilled_greatwurm_is_cast_for_keyword_counters() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let wurm = graveyard(&mut g, 0, "Quilled Greatwurm");
        let bear = lifelinked(&mut g, 0, 3);
        plus(&mut g, bear, 2);
        lifelinked(&mut g, q, 1); // not a creature you control
        untap_basics(&mut g);
        assert!(!can(&g, Action::CastFromGraveyard(wurm)), "five");
        g.objects[bear.0 as usize].finality = true;
        act(&mut g, Action::CastFromGraveyard(wurm));
        let kind = code(Keywords::LIFELINK);
        for k in [kind, 20, kind, 0, kind, 0] {
            remove(&mut g, bear, k);
        }
        settle(&mut g);
        assert_eq!(g.obj(wurm).zone, Zone::Battlefield);
        assert_eq!((all(&g, bear), g.obj(bear).finality), (0, false));
    }
}

// ---- Twitching Doll ----

#[test]
fn twitching_doll_makes_a_spider_for_every_counter() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let doll = put(&mut g, 0, "Twitching Doll");
        link(&mut g, doll);
        link(&mut g, doll);
        set_kinds(&mut g, doll, 2);
        plus(&mut g, doll, 1);
        let o = &mut g.objects[doll.0 as usize];
        o.stun = 1;
        o.shield_counters = 1;
        o.finality = true;
        activate(&mut g, doll, 1, first);
        assert_eq!(g.obj(doll).zone, Zone::Exile, "finality");
        assert_eq!(tokens(&g, 0, "Spider").len(), 8);
        // None on it: none.
        let doll = put(&mut g, 0, "Twitching Doll");
        activate(&mut g, doll, 1, first);
        assert_eq!(tokens(&g, 0, "Spider").len(), 8);
    }
}

// ---- Agent's Toolkit ----

/// "Enters with a +1/+1 counter, a flying counter, a deathtouch counter, and a shield counter": two of
/// each with Doubling Season (the half that lane fill9's own test leaves out).
#[test]
fn agents_toolkit_with_doubling_season_has_two_of_each() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Doubling Season");
        let kit = cast(&mut g, "Agent's Toolkit", first);
        for k in [0, 12, code(Keywords::FLYING), code(Keywords::DEATHTOUCH)] {
            assert_eq!(on(&g, kit, k), 2, "kind {k}");
        }
        assert_eq!(all(&g, kit), 8);
    }
}

// ---- The Ozolith ----

/// Seat 0's next combat: The Ozolith's counters go on `to`, or stay.
fn ozolith_combat(g: &mut Game, to: ObjId, yes: bool) {
    let turn = g.turn + g.n_players() as u32;
    turn_of(g, turn, 0);
    let may = if yes { Action::Yes } else { Action::No };
    let mut asked = false;
    drive(g, Step::BeginCombat, |g| {
        let l = g.legal_actions();
        asked = true;
        [Action::Target(obj(to)), may]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert!(asked, "it triggers");
}

#[test]
fn the_ozolith_gathers_and_hands_over_every_kind() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let oz = put(&mut g, 0, "The Ozolith");
        let bear = lifelinked(&mut g, 0, 2);
        plus(&mut g, bear, 1);
        g.objects[bear.0 as usize].stun = 1;
        g.objects[bear.0 as usize].shield_counters = 1;
        zap(&mut g, "Swords to Plowshares", bear, first);
        assert_eq!(g.obj(bear).zone, Zone::Exile, "however it leaves");
        assert_eq!(links_of(&g, oz), 2);
        assert_eq!((g.obj(oz).counters, on(&g, oz, STUN), on(&g, oz, 12)), (1, 1, 1));
        // -1/-1 counters are counters too; the +1/+1 one goes with one of them (CR 704.5q).
        let elf = put(&mut g, 0, "Serra Angel");
        plus(&mut g, elf, -2);
        zap(&mut g, "Murder", elf, first);
        assert_eq!(g.obj(oz).counters, -1);
        // Declined: they stay.
        let to = put(&mut g, q, "Colossal Dreadmaw");
        ozolith_combat(&mut g, to, false);
        assert_eq!((links_of(&g, oz), all(&g, to)), (2, 0));
        ozolith_combat(&mut g, to, true);
        assert_eq!(all(&g, oz), 0);
        assert_eq!(links(&g, to), 2);
        assert_eq!(
            (g.obj(to).counters, g.obj(to).stun, g.obj(to).shield_counters),
            (-1, 1, 1)
        );
    }
}

/// `links`, for a permanent that isn't a creature.
fn links_of(g: &Game, id: ObjId) -> i32 {
    on(g, id, code(Keywords::LIFELINK))
}

#[test]
fn the_ozolith_watches_only_your_creatures_with_counters() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let oz = put(&mut g, 0, "The Ozolith");
        let theirs = lifelinked(&mut g, q, 1);
        zap(&mut g, "Murder", theirs, first);
        assert_eq!(all(&g, oz), 0, "not yours");
        let bare = put(&mut g, 0, "Grizzly Bears");
        untap_basics(&mut g);
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        act(&mut g, Action::Target(obj(bare)));
        while g.obj(bare).zone == Zone::Battlefield {
            act(&mut g, Action::PassPriority);
        }
        assert!(
            g.items.is_empty() && g.triggered.is_empty(),
            "no counters: no trigger"
        );
        // An artifact of yours isn't a creature.
        let pit = put(&mut g, 0, "Spawning Pit");
        set_kinds(&mut g, pit, 2);
        zap(&mut g, "Disenchant", pit, first);
        assert_eq!(all(&g, oz), 0);
    }
}

/// Two die at once: each trigger puts its own creature's counters (CR 603.10a), and kinds that two cards
/// name stay two kinds.
#[test]
fn the_ozolith_keeps_each_creatures_counters_and_names() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let oz = put(&mut g, 0, "The Ozolith");
        let doll = put(&mut g, 0, "Twitching Doll");
        set_kinds(&mut g, doll, 3); // nest counters
        let tree = put(&mut g, 0, "Joraga Treespeaker");
        set_kinds(&mut g, tree, 1); // a level counter
        let bear = lifelinked(&mut g, 0, 2);
        cast(&mut g, "Wrath of God", first);
        for c in [doll, tree, bear] {
            assert_eq!(g.obj(c).zone, Zone::Graveyard);
        }
        assert_eq!((all(&g, oz), links_of(&g, oz)), (6, 2));
        let named: Vec<i32> = g
            .w3ch_counters(oz)
            .iter()
            .filter(|k| k.0 == OWN || k.0 >= 100)
            .map(|k| k.1)
            .collect();
        assert!(named == [3, 1] || named == [1, 3], "{named:?}");
        // The next Treespeaker gets one level, not four.
        let tree = put(&mut g, 0, "Joraga Treespeaker");
        ozolith_combat(&mut g, tree, true);
        assert_eq!((kinds(&g, tree), all(&g, tree)), (1, 6));
        assert_eq!(all(&g, oz), 0);
    }
}

/// The Ozolith's ability is an effect that puts counters: Doubling Season (its controller's) doubles
/// them, both times.
#[test]
fn the_ozolith_with_doubling_season() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let oz = put(&mut g, 0, "The Ozolith");
        let bear = lifelinked(&mut g, 0, 1);
        put(&mut g, 0, "Doubling Season");
        zap(&mut g, "Murder", bear, first);
        assert_eq!(links_of(&g, oz), 2);
        let to = put(&mut g, 0, "Grizzly Bears");
        ozolith_combat(&mut g, to, true);
        assert_eq!((links(&g, to), all(&g, oz)), (4, 0));
    }
}

// ---- "with a counter on it" ----

/// One counter of each of these kinds: a creature with only that one has a counter on it.
fn one_of(g: &mut Game, id: ObjId, k: u8) {
    let o = &mut g.objects[id.0 as usize];
    match k {
        0 => o.counters = 1,
        1 => o.counters = -1,
        STUN => o.stun = 1,
        8 => o.quest = 1,
        OWN => o.kind_counters = 1,
        10 => o.slime = 1,
        11 => o.time_counters = 1,
        12 => o.shield_counters = 1,
        14 => o.lore = 1,
        22 => o.corpse_counter = true,
        _ => panic!("{k}"),
    }
}

const ONES: [u8; 10] = [0, 1, STUN, 8, OWN, 10, 11, 12, 14, 22];

#[test]
fn any_counter_is_a_counter_on_it() {
    for (n, q) in TABLES {
        for k in ONES {
            let mut g = multi(n);
            let bear = put(&mut g, 0, "Serra Angel");
            let bare = put(&mut g, q, "Serra Angel");
            assert!(!g.has_counter(bear));
            one_of(&mut g, bear, k);
            assert!(g.has_counter(bear) && !g.has_counter(bare), "kind {k}");
            cast(&mut g, "Damning Verdict", first);
            assert_eq!(g.obj(bear).zone, Zone::Battlefield, "kind {k}");
            assert_eq!(g.obj(bare).zone, Zone::Graveyard);
        }
    }
}

#[test]
fn a_named_kind_is_a_counter_on_it() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let gwafa = put(&mut g, 0, "Gwafa Hazid, Profiteer");
        let foe = put(&mut g, q, "Grizzly Bears");
        act(&mut g, Action::Activate(gwafa, 0));
        act(&mut g, Action::Target(obj(foe)));
        settle(&mut g);
        assert!(g.has_counter(foe), "a bribery counter");
        assert!(!g.has_counter(gwafa));
    }
}

#[test]
fn venus_sees_a_shield_counter() {
    for (n, q) in TABLES {
        for shielded in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Venus, Torn Between Worlds");
            let bear = put(&mut g, 0, "Grizzly Bears");
            g.objects[bear.0 as usize].shield_counters = u8::from(shielded);
            combat(&mut g, &[(bear, q)], yes_or_first);
            assert_eq!(life(&g)[q], 38);
            assert_eq!(hands(&g)[0], usize::from(shielded));
        }
    }
}

// ---- Host of the Hereafter ----

/// "If it had counters on it, put its counters on" the target: every kind it had.
#[test]
fn host_of_the_hereafter_hands_over_every_kind() {
    for (n, q) in TABLES {
        for k in ONES {
            let mut g = multi(n);
            put(&mut g, 0, "Host of the Hereafter");
            let dead = put(&mut g, 0, "Serra Angel");
            let to = put(&mut g, 0, "Serra Angel");
            let theirs = put(&mut g, q, "Serra Angel");
            one_of(&mut g, dead, k);
            g.move_card(dead, Zone::Graveyard);
            run(&mut g, |g| {
                assert!(!object_targets(g).contains(&theirs));
                pick(vec![obj(to)])(g)
            });
            assert_eq!(g.w3ch_counters(to), vec![(k, 1)], "kind {k}");
        }
    }
}

#[test]
fn host_of_the_hereafter_hands_over_several_with_their_names() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Host of the Hereafter");
        let doll = lifelinked(&mut g, 0, 2);
        let nest = put(&mut g, 0, "Twitching Doll");
        set_kinds(&mut g, nest, 3);
        g.objects[nest.0 as usize].quest = 1;
        let tree = put(&mut g, 0, "Joraga Treespeaker");
        g.move_card(nest, Zone::Graveyard);
        run(&mut g, pick(vec![obj(tree)]));
        assert_eq!(
            (kinds(&g, tree), all(&g, tree)),
            (0, 4),
            "nest counters, not levels"
        );
        g.move_card(doll, Zone::Graveyard);
        run(&mut g, pick(vec![obj(tree)]));
        assert_eq!((links(&g, tree), all(&g, tree)), (2, 6));
        // No counters: no trigger.
        let bare = put(&mut g, 0, "Grizzly Bears");
        g.move_card(bare, Zone::Graveyard);
        assert!(g.triggered.is_empty());
    }
}

// ---- as it last existed ----

#[test]
fn savanti_romero_counts_every_kind_it_last_had() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let savanti = put(&mut g, 0, "Savanti Romero, Time's Exile");
        for k in [0, 8, 11, 12, 14] {
            one_of(&mut g, savanti, k);
        }
        g.objects[savanti.0 as usize].finality = true;
        link(&mut g, savanti);
        let mut guard = 0;
        while g.step != Step::BeginCombat || g.items.is_empty() {
            guard += 1;
            assert!(guard < 50, "stuck at {:?} {:?}", g.pending, g.step);
            act(&mut g, Action::PassPriority);
        }
        g.move_card(savanti, Zone::Exile);
        settle(&mut g);
        assert_eq!(
            (hands(&g)[0], life(&g)[0]),
            (7, 33),
            "as it last existed (CR 608.2h)"
        );
    }
}

#[test]
fn a_creature_that_left_with_any_counter_had_one() {
    for (n, _) in TABLES {
        for k in ONES {
            let mut g = multi(n);
            let talent = put(&mut g, 0, "Leader's Talent");
            act(&mut g, Action::Activate(talent, 0));
            settle(&mut g);
            put(&mut g, 0, "The Swarmlord");
            let bear = put(&mut g, 0, "Serra Angel");
            one_of(&mut g, bear, k);
            g.move_card(bear, Zone::Graveyard);
            settle(&mut g);
            assert_eq!((life(&g)[0], hands(&g)[0]), (42, 1), "kind {k}");
            let bare = put(&mut g, 0, "Serra Angel");
            g.move_card(bare, Zone::Graveyard);
            settle(&mut g);
            assert_eq!((life(&g)[0], hands(&g)[0]), (42, 1));
            // "If it had no counters on it, return it".
            for had in [true, false] {
                let slasher = put(&mut g, 0, "Unstoppable Slasher");
                if had {
                    one_of(&mut g, slasher, k);
                }
                g.move_card(slasher, Zone::Graveyard);
                settle(&mut g);
                let back = g.obj(slasher).zone == Zone::Battlefield;
                assert_eq!(back, !had, "kind {k}");
            }
        }
    }
}

// ---- "whenever you put one or more counters" ----

/// Resolves everything, answering with `f`: for each of `sources`, the most of its abilities that
/// waited or were on the stack at one time.
fn most_waiting(g: &mut Game, sources: &[ObjId], mut f: impl FnMut(&Game) -> Action) -> Vec<usize> {
    let mut most = vec![0; sources.len()];
    let mut guard = 0;
    loop {
        for (i, &s) in sources.iter().enumerate() {
            let now = g
                .items
                .iter()
                .chain(&g.triggered)
                .filter(|t| t.source == s)
                .count();
            most[i] = most[i].max(now);
        }
        let asks = matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        );
        if g.items.is_empty() && g.triggered.is_empty() && !asks {
            return most;
        }
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = if asks { f(g) } else { Action::PassPriority };
        act(g, a);
    }
}

/// CR 603.2c: "an ability triggers only once each time its trigger event occurs". Host of the Hereafter
/// puts every kind in one instruction, so All Will Be One triggers once, for all of them.
#[test]
fn counters_of_several_kinds_put_at_once_are_one_event() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Host of the Hereafter");
        let dead = lifelinked(&mut g, 0, 2);
        plus(&mut g, dead, 1);
        g.objects[dead.0 as usize].stun = 1;
        let to = put(&mut g, 0, "Serra Angel");
        let one = put(&mut g, 0, "All Will Be One");
        g.move_card(dead, Zone::Graveyard);
        let want = pick(vec![Target::Player(q), obj(to)]);
        assert_eq!(most_waiting(&mut g, &[one], want), vec![1], "{n} seats");
        assert_eq!((all(&g, to), life(&g)[q]), (4, 36), "that much damage: all four");
    }
}

/// The Ozolith's two abilities: "put those counters" and "move all counters".
#[test]
fn the_ozolith_puts_all_its_counters_in_one_event() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let oz = put(&mut g, 0, "The Ozolith");
        let dead = lifelinked(&mut g, 0, 2);
        g.objects[dead.0 as usize].stun = 1;
        let one = put(&mut g, 0, "All Will Be One");
        g.move_card(dead, Zone::Graveyard);
        let most = most_waiting(&mut g, &[one], pick(vec![Target::Player(q)]));
        assert_eq!((most, all(&g, oz), life(&g)[q]), (vec![1], 3, 37));
        let turn = g.turn + n as u32;
        turn_of(&mut g, turn, 0);
        // A creature that isn't yours: Generous Patron draws one card.
        let theirs = put(&mut g, q, "Serra Angel");
        put(&mut g, 0, "Generous Patron");
        let had = hands(&g)[0];
        while g.step != Step::BeginCombat {
            act(&mut g, Action::PassPriority);
        }
        let mut to = pick(vec![Target::Player(q), obj(theirs)]);
        let most = most_waiting(&mut g, &[one], |g| {
            if can(g, Action::Yes) {
                Action::Yes
            } else {
                to(g)
            }
        });
        assert_eq!((most, all(&g, theirs), life(&g)[q]), (vec![1], 3, 34));
        assert_eq!(hands(&g)[0], had + 1);
    }
}

/// Proliferating gives each permanent its counters at once (CR 701.34a): one trigger for each permanent,
/// however many kinds it has.
#[test]
fn proliferate_is_one_event_for_each_permanent() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let bastion = put(&mut g, 0, "Karn's Bastion");
        let patron = put(&mut g, 0, "Generous Patron");
        let boss = put(&mut g, 0, "The Great Goblin");
        let one = put(&mut g, 0, "All Will Be One");
        let whacker = put(&mut g, 0, "Goblin Bushwhacker");
        let foes = [put(&mut g, q, "Serra Angel"), put(&mut g, 1, "Serra Angel")];
        for c in [whacker, foes[0], foes[1]] {
            for k in [0, STUN, 12] {
                one_of(&mut g, c, k);
            }
        }
        let had = hands(&g)[0];
        act(&mut g, Action::Activate(bastion, 0));
        let mut left = vec![whacker, foes[0], foes[1]];
        let most = most_waiting(&mut g, &[patron, boss, one], |g| {
            if matches!(g.decision, Some(Decision::Proliferate { .. })) {
                return left.pop().map_or(Action::Yes, Action::Pick);
            }
            pick(vec![Target::Player(q)])(g)
        });
        assert_eq!(most, vec![2, 1, 3], "{n} seats");
        assert_eq!(hands(&g)[0], had + 2);
        assert_eq!(life(&g)[q], 40 - 2 - 9);
        for c in [whacker, foes[0], foes[1]] {
            assert_eq!(all(&g, c), 6);
        }
    }
}

/// Entering with counters is one event too (CR 122.6), whatever gives it the counters.
#[test]
fn entering_with_several_counters_is_one_event() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let one = put(&mut g, 0, "All Will Be One");
        untap_basics(&mut g);
        let kit = hand(&mut g, 0, "Agent's Toolkit");
        act(&mut g, Action::Cast(kit));
        let most = most_waiting(&mut g, &[one], pick(vec![Target::Player(q)]));
        assert_eq!((most, life(&g)[q]), (vec![1], 36), "four kinds");
        // X +1/+1 counters of its own and one from Metallic Mimic.
        let mimic = put(&mut g, 0, "Metallic Mimic");
        g.objects[mimic.0 as usize].chosen_type = Some("Hydra".to_string());
        let shalai = put(&mut g, 0, "Shalai and Hallar");
        untap_basics(&mut g);
        let hydra = hand(&mut g, 0, "Hungering Hydra");
        act(&mut g, Action::CastX(hydra, 3));
        let most = most_waiting(&mut g, &[one, shalai], pick(vec![Target::Player(q)]));
        assert_eq!(g.obj(hydra).counters, 4);
        assert_eq!((most, life(&g)[q]), (vec![1, 1], 28));
    }
}

/// "Put two +1/+1 counters and a flying counter on": Captain Marvel is asked once, for all three.
#[test]
fn guide_of_souls_puts_both_kinds_in_one_event() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Guide of Souls");
        put(&mut g, q, "Serra Angel");
        let cap = put(&mut g, 0, "Captain Marvel, Apex Avenger");
        put(&mut g, 0, "All Will Be One");
        let bear = put(&mut g, 0, "Grizzly Bears");
        g.players[0].energy = 3;
        let (mut marvel, mut one) = (0, 0);
        attack(&mut g, &[(bear, q)], |g| {
            if matches!(g.decision, Some(Decision::LpPbAsk { source, .. }) if source == cap) {
                marvel += 1;
            }
            if can(g, Action::Target(Target::Player(q))) {
                one += 1;
                return Action::Target(Target::Player(q));
            }
            yes_or_first(g)
        });
        for c in [bear, cap] {
            assert_eq!(
                (g.obj(c).counters, on(&g, c, code(Keywords::FLYING)), all(&g, c)),
                (2, 1, 3)
            );
        }
        assert!(g.has_subtype(bear, "Angel"));
        assert_eq!((marvel, one, life(&g)[q]), (1, 2, 34), "Guide's three, then hers");
    }
}

/// Two instructions stay two events, and "whenever a +1/+1 counter is put" still counts each one.
#[test]
fn separate_events_still_trigger_separately() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let one = put(&mut g, 0, "All Will Be One");
        let mage = put(&mut g, 0, "Fathom Mage");
        put(&mut g, 0, "Doubling Season");
        g.objects[mage.0 as usize].counters = 1;
        g.objects[mage.0 as usize].stun = 1;
        let bastion = put(&mut g, 0, "Karn's Bastion");
        for _ in 0..2 {
            untap_basics(&mut g);
            g.objects[bastion.0 as usize].tapped = false;
            act(&mut g, Action::Activate(bastion, 0));
            let mut left = vec![mage];
            let most = most_waiting(&mut g, &[one, mage], |g| {
                if matches!(g.decision, Some(Decision::Proliferate { .. })) {
                    return left.pop().map_or(Action::Yes, Action::Pick);
                }
                if can(g, Action::Target(Target::Player(q))) {
                    return Action::Target(Target::Player(q));
                }
                yes_or_first(g)
            });
            assert_eq!(
                most,
                vec![1, 2],
                "two of each kind: one event, two +1/+1 counters"
            );
        }
        assert_eq!((all(&g, mage), life(&g)[q], hands(&g)[0]), (10, 32, 4));
    }
}

/// "Double the number of each kind of counter on" it is one instruction (Vorel).
#[test]
fn vorel_doubles_every_kind_in_one_event() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let one = put(&mut g, 0, "All Will Be One");
        let vorel = put(&mut g, 0, "Vorel of the Hull Clade");
        let big = put(&mut g, 0, "Colossal Dreadmaw");
        plus(&mut g, big, 2);
        g.objects[big.0 as usize].stun = 1;
        act(&mut g, Action::Activate(vorel, 0));
        let most = most_waiting(&mut g, &[one], pick(vec![obj(big), Target::Player(q)]));
        assert_eq!((most, all(&g, big), life(&g)[q]), (vec![1], 6, 37));
    }
}
