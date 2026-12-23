//! Cards push 4, core lane doublers: how many counters an effect really puts (game/w4c_doublers.rs).
//! Every place that puts counters of a card's own kind, with Doubling Season, with Vorinclex,
//! Monstrous Raider on either side, and with both. Helpers copied from tests/w3_c_h.rs.
//!
//! Known limit: when both a doubling and a halving apply, the affected permanent's controller should
//! choose the order (CR 616.1). The engine doubles first, always, as it does for +1/+1 counters.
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

/// A card, and what puts its counters and counts them.
type Place = (&'static str, fn(&mut Game) -> i32);
/// The same with how many it puts without a doubler.
type PlaceOf = (&'static str, i32, fn(&mut Game) -> i32);
/// A card, how many counters it puts, and what puts them.
type Puts = (&'static str, i32, fn(&mut Game));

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

const SEASON: &str = "Doubling Season";
const RAIDER: &str = "Vorinclex, Monstrous Raider";

/// What's in play: yours, an opponent's, and what `n` counters you'd put on your permanent become,
/// by an effect and as a cost ("if an effect would put" doesn't see a cost), and what
/// they become on that opponent's permanent.
struct Case {
    label: &'static str,
    mine: &'static [&'static str],
    theirs: &'static [&'static str],
    effect: fn(i32) -> i32,
    cost: fn(i32) -> i32,
    on_theirs: fn(i32) -> i32,
}

/// Who puts the counters, and how.
#[derive(Clone, Copy)]
enum How {
    /// An effect of yours, on your permanent.
    Effect,
    /// You, to pay a cost. The numbers are the same for counters on a player: Doubling Season sees
    /// neither, Vorinclex sees both.
    Cost,
    /// An effect of yours, on the opponent's permanent.
    OnTheirs,
}

const CASES: [Case; 7] = [
    Case {
        label: "neither",
        mine: &[],
        theirs: &[],
        effect: |n| n,
        cost: |n| n,
        on_theirs: |n| n,
    },
    Case {
        label: "Doubling Season",
        mine: &[SEASON],
        theirs: &[],
        effect: |n| 2 * n,
        cost: |n| n,
        on_theirs: |n| n,
    },
    Case {
        label: "an opponent's Doubling Season",
        mine: &[],
        theirs: &[SEASON],
        effect: |n| n,
        cost: |n| n,
        on_theirs: |n| 2 * n,
    },
    Case {
        label: "Vorinclex",
        mine: &[RAIDER],
        theirs: &[],
        effect: |n| 2 * n,
        cost: |n| 2 * n,
        on_theirs: |n| 2 * n,
    },
    Case {
        label: "an opponent's Vorinclex",
        mine: &[],
        theirs: &[RAIDER],
        effect: |n| n / 2,
        cost: |n| n / 2,
        on_theirs: |n| n / 2,
    },
    Case {
        label: "Doubling Season and an opponent's Vorinclex",
        mine: &[SEASON],
        theirs: &[RAIDER],
        effect: |n| 2 * n / 2,
        cost: |n| n / 2,
        on_theirs: |n| n / 2,
    },
    Case {
        label: "Doubling Season and Vorinclex",
        mine: &[SEASON, RAIDER],
        theirs: &[],
        effect: |n| 4 * n,
        cost: |n| 2 * n,
        on_theirs: |n| 2 * n,
    },
];

/// Plays `place` with each case's cards in play, at two and at four seats; it returns how many
/// counters were put. `want` is told how the case scales one event of `n` counters. `me` is the seat
/// that puts the counters on its own permanent, with `seats` players.
fn check_at(
    me: fn(usize) -> usize,
    how: How,
    want: impl Fn(fn(i32) -> i32) -> i32,
    place: impl Fn(&mut Game) -> i32,
) {
    let mut wrong = Vec::new();
    for seats in [2, 4] {
        let me = me(seats);
        let foe = if me == 0 { seats / 2 } else { 0 };
        for c in &CASES {
            let mut g = multi(seats);
            for name in c.mine {
                put(&mut g, me, name);
            }
            for name in c.theirs {
                put(&mut g, foe, name);
            }
            let want = want(match how {
                How::Effect => c.effect,
                How::Cost => c.cost,
                How::OnTheirs => c.on_theirs,
            });
            let got = place(&mut g);
            if got != want {
                wrong.push(format!("{seats} seats, {}: {got}, not {want}", c.label));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// `check_at` for seat 0 putting `n` counters at once by an effect.
fn check(n: i32, place: impl Fn(&mut Game) -> i32) {
    check_at(|_| 0, How::Effect, |f| f(n), place);
}

/// Answers `t` once if it's offered as a target, then stops choosing.
fn only(t: Target) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        [Action::Target(t), Action::No]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

// ---- charge counters and station ----

#[test]
fn station_puts_charge_counters() {
    check(4, |g| {
        let ship = put(g, 0, "Lumen-Class Frigate");
        let angel = put(g, 0, "Serra Angel");
        act(g, Action::ActivateWith(ship, 0, angel));
        settle(g);
        kinds(g, ship)
    });
}

#[test]
fn a_permanent_puts_a_counter_on_itself() {
    check(1, |g| {
        let relic = put(g, 0, "Coalition Relic");
        activate(g, relic, 0, first);
        kinds(g, relic)
    });
}

#[test]
fn a_named_counter_is_put_on_its_own_card() {
    // Lane H's cards (game/w3c_h.rs): the one place that halved before it doubled.
    check(1, |g| {
        let clock = put(g, 0, "Midnight Clock");
        activate(g, clock, 0, first);
        kinds(g, clock)
    });
}

#[test]
fn communal_brewing_puts_one_then_one_for_each_card() {
    // Two events: "put an ingredient counter", "then put" as many as were drawn.
    let events = |f: fn(i32) -> i32| f(1) + f(1);
    check_at(
        |_| 0,
        How::Effect,
        events,
        |g| {
            let mut asked = false;
            let brew = cast(g, "Communal Brewing", |g| {
                let t = Action::Target(Target::Player(1));
                if !asked && g.legal_actions().contains(&t) {
                    asked = true;
                    t
                } else {
                    no_or_first(g)
                }
            });
            kinds(g, brew)
        },
    );
}

#[test]
fn jinxed_choker_is_charged_by_its_new_controller() {
    check_at(
        |seats| seats / 2,
        How::Effect,
        |f| f(1),
        |g| {
            let q = g.n_players() / 2;
            let choker = put(g, 0, "Jinxed Choker");
            drive(g, Step::End, pick(vec![Target::Player(q)]));
            assert_eq!(g.obj(choker).controller, q);
            kinds(g, choker)
        },
    );
}

#[test]
fn nine_lives_counts_prevented_damage() {
    check(1, |g| {
        let lives = put(g, 0, "Nine Lives");
        untap_basics(g);
        let bolt = hand(g, 0, "Lightning Bolt");
        let total = life(g)[0];
        cast_with(g, bolt, pick(vec![Target::Player(0)]));
        assert_eq!(life(g)[0], total);
        kinds(g, lives)
    });
}

#[test]
fn proliferate_puts_another_of_each_kind() {
    check_at(
        |_| 0,
        How::Effect,
        |f| 1000 * f(1) + 100 * f(1) + f(1),
        |g| {
            let clasp = put(g, 0, "Contagion Clasp");
            let bear = put(g, 0, "Grizzly Bears");
            g.objects[bear.0 as usize].stun = 1;
            g.objects[bear.0 as usize].kind_counters = 1;
            plus(g, bear, 1);
            let want = Action::Pick(bear);
            activate(g, clasp, 0, |g| {
                if g.legal_actions().contains(&want) {
                    want
                } else {
                    Action::Yes // no more
                }
            });
            let b = g.obj(bear);
            1000 * (b.stun - 1) + 100 * (b.kind_counters - 1) + b.counters - 1
        },
    );
}

// ---- enters with ----

#[test]
fn enters_with_a_printed_number() {
    check(3, |g| {
        let wish = cast(g, "Wishclaw Talisman", first);
        kinds(g, wish)
    });
    check(2, |g| {
        let crag = hand(g, 0, "Vivid Crag");
        act(g, Action::PlayLand(crag));
        settle(g);
        kinds(g, crag)
    });
}

#[test]
fn enters_with_x() {
    check(3, |g| {
        let horn = hand(g, 0, "Astral Cornucopia");
        act(g, Action::CastX(horn, 3));
        settle(g);
        kinds(g, horn)
    });
}

#[test]
fn enters_with_one_for_each_kick() {
    check(3, |g| {
        let chalice = hand(g, 0, "Everflowing Chalice");
        act(g, Action::CastX(chalice, 3));
        settle(g);
        kinds(g, chalice)
    });
}

#[test]
fn enters_with_one_if_cast_from_hand() {
    check(1, |g| {
        let myojin = cast(g, "Myojin of Night's Reach", first);
        kinds(g, myojin)
    });
}

#[test]
fn returns_with_four() {
    check(4, |g| {
        let escort = put(g, 0, "Otherworldly Escort");
        zap(g, "Murder", escort, first);
        assert_eq!(g.obj(escort).zone, Zone::Battlefield);
        kinds(g, escort)
    });
}

#[test]
fn enters_as_a_copy_with_vanishing() {
    check(3, |g| {
        let bear = put(g, 0, "Grizzly Bears");
        let copy = cast(g, "Flesh Duplicate", |g| {
            let l = g.legal_actions();
            let this = Action::Pick(bear);
            if l.contains(&this) {
                this
            } else {
                l[0]
            }
        });
        assert_eq!(g.def_of(copy).name, "Grizzly Bears");
        kinds(g, copy)
    });
}

// ---- age counters ----

/// The most age counters `name` had in its controller's next upkeep (it may be sacrificed there).
fn aged(g: &mut Game, name: &str) -> i32 {
    let id = put(g, 0, name);
    put(g, 0, "Grizzly Bears");
    let turn = 3 + g.n_players() as u32;
    let mut most = 0;
    let mut guard = 0;
    while g.turn < turn || matches!(g.step, Step::Untap | Step::Upkeep) {
        guard += 1;
        assert!(guard < 5000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
        if g.obj(id).zone == Zone::Battlefield {
            most = most.max(kinds(g, id));
        }
    }
    most
}

#[test]
fn cumulative_upkeep_puts_an_age_counter() {
    // One card for each effect with an age counter of its own.
    for name in [
        "Mystic Remora",
        "Braid of Fire",
        "Herald of Leshrac",
        "Thought Lash",
        "Infernal Darkness",
        "Phyrexian Soulgorger",
        "Glacial Chasm",
    ] {
        println!("{name}");
        check(1, |g| aged(g, name));
    }
}

// ---- the rest ----

#[test]
fn a_counter_put_as_a_cost_is_not_doubled_by_doubling_season() {
    // Mazemind Tome's page counter; Vorinclex's "if you would put" does see a cost.
    check_at(
        |_| 0,
        How::Cost,
        |f| f(1),
        |g| {
            let tome = put(g, 0, "Mazemind Tome");
            activate(g, tome, 0, first);
            kinds(g, tome)
        },
    );
}

#[test]
fn a_plus_loyalty_cost_is_not_doubled_by_doubling_season() {
    // The ruling is quoted in tests/tier4d.rs. "+1: Put a +1/+1 counter on up to one target creature."
    check_at(
        |_| 0,
        How::Cost,
        |f| f(1),
        |g| {
            let ajani = put(g, 0, "Ajani, Caller of the Pride");
            g.objects[ajani.0 as usize].loyalty = 4;
            act(g, Action::Loyalty(ajani, 0));
            run(g, no_or_first);
            g.obj(ajani).loyalty - 4
        },
    );
}

#[test]
fn treasure_map_puts_a_landmark_counter() {
    check(1, |g| {
        // The third counter turns it over, so All Will Be One's damage counts what was put.
        put(g, 0, "All Will Be One");
        let map = put(g, 0, "Treasure Map // Treasure Cove");
        let before = life(g)[1];
        activate(g, map, 0, pick(vec![Target::Player(1)]));
        let put = before - life(g)[1];
        let cove = g.def_of(map).name == "Treasure Cove";
        assert_eq!(cove, put >= 3);
        assert_eq!(kinds(g, map), if cove { 0 } else { put });
        put
    });
}

#[test]
fn treasure_map_removes_all_its_landmark_counters() {
    // "Then if there are three or more landmark counters on it, remove those counters": all of them,
    // also the fourth one that a proliferate made possible.
    let mut g = game2();
    let map = put(&mut g, 0, "Treasure Map // Treasure Cove");
    g.objects[map.0 as usize].kind_counters = 2;
    cast(&mut g, "Contentious Plan", |g| {
        let l = g.legal_actions();
        let this = Action::Pick(map);
        if l.contains(&this) {
            this
        } else {
            Action::Yes // no more
        }
    });
    assert_eq!(
        kinds(&g, map),
        3,
        "proliferated; only its own ability turns it over"
    );
    assert_ne!(g.def_of(map).name, "Treasure Cove");
    untap_basics(&mut g);
    activate(&mut g, map, 0, first);
    assert_eq!(g.def_of(map).name, "Treasure Cove");
    assert_eq!(kinds(&g, map), 0, "a fourth was put, and none is left");
    assert_eq!(tokens(&g, 0, "Treasure").len(), 3);
}

// ---- other counters an effect puts on a permanent ----

/// The seat across the table: the one with the opponent's cards of `CASES` when seat 0 acts.
fn across(g: &Game) -> usize {
    g.n_players() / 2
}

/// A creature of `p`'s that a few -1/-1 counters don't kill: 20 +1/+1 counters, put there by hand.
fn sturdy(g: &mut Game, p: usize) -> ObjId {
    let id = put(g, p, "Grizzly Bears");
    plus(g, id, 20);
    id
}

/// How many -1/-1 counters `sturdy`'s creature got.
fn minus(g: &Game, id: ObjId) -> i32 {
    20 - g.obj(id).counters
}

/// How many -1/-1 counters `id` has, or had when it left the battlefield.
fn minus_or_last(g: &Game, id: ObjId) -> i32 {
    let o = g.obj(id);
    if o.zone == Zone::Battlefield {
        -o.counters
    } else {
        -o.last_counters.0
    }
}

/// A planeswalker of seat 0's with four loyalty counters.
fn ajani(g: &mut Game) -> ObjId {
    let id = put(g, 0, "Ajani, Caller of the Pride");
    g.objects[id.0 as usize].loyalty = 4;
    id
}

/// Answers `want` whenever it's legal, else the first legal action.
fn say(want: Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&want) {
            want
        } else {
            l[0]
        }
    }
}

/// Chooses "Bear" for a creature type.
fn bear_type(g: &Game) -> Action {
    let i = g.creature_type_options().iter().position(|t| t == "Bear");
    say(Action::Mode(i.expect("Bear offered") as u8))(g)
}

#[test]
fn vanishing_and_impending_enter_with_time_counters() {
    check(4, |g| {
        let knocks = cast(g, "Four Knocks", first);
        g.obj(knocks).time_counters as i32
    });
    check(4, |g| {
        let lord = hand(g, 0, "Overlord of the Boilerbilges");
        act(g, Action::CastAlternative(lord));
        run(g, pick(vec![Target::Player(1)]));
        assert_eq!(g.obj(lord).zone, Zone::Battlefield);
        g.obj(lord).time_counters as i32
    });
}

#[test]
fn a_battle_enters_with_defense_counters() {
    check(7, |g| {
        let siege = cast(
            g,
            "Invasion of Arcavios // Invocation of the Founders",
            no_or_first,
        );
        g.obj(siege).defense
    });
}

#[test]
fn nine_lives_familiar_enters_and_returns_with_revival_counters() {
    check(8, |g| {
        let cat = cast(g, "Nine-Lives Familiar", first);
        g.obj(cat).revival
    });
    check(3, |g| {
        let cat = put(g, 0, "Nine-Lives Familiar");
        g.objects[cat.0 as usize].revival = 4;
        zap(g, "Murder", cat, first);
        assert_eq!(g.obj(cat).zone, Zone::Graveyard);
        drive(g, Step::End, first);
        assert_eq!(g.obj(cat).zone, Zone::Battlefield);
        g.obj(cat).revival
    });
}

#[test]
fn an_additional_loyalty_counter_is_one_event_with_the_others() {
    check(5, |g| {
        let a = ajani(g);
        let spark = cast(g, "Spark Double", say(Action::Pick(a)));
        g.obj(spark).loyalty
    });
    check(5, |g| {
        let a = ajani(g);
        cast(g, "Semester's End", only(obj(a)));
        assert_eq!(g.obj(a).zone, Zone::Exile);
        drive(g, Step::End, first);
        assert_eq!(g.obj(a).zone, Zone::Battlefield);
        g.obj(a).loyalty
    });
}

#[test]
fn banner_of_kinship_enters_with_fellowship_counters() {
    check(2, |g| {
        put(g, 0, "Grizzly Bears");
        put(g, 0, "Grizzly Bears");
        let banner = cast(g, "Banner of Kinship", bear_type);
        g.obj(banner).fellowship
    });
}

#[test]
fn stun_counters_on_your_own_creature() {
    check(3, |g| {
        let shell = put(g, 0, "Ambling Stormshell");
        attack(g, &[(shell, 1)], first);
        g.obj(shell).stun
    });
    check(3, |g| {
        let trudge = hand(g, 0, "Slumbering Trudge");
        act(g, Action::CastX(trudge, 0));
        settle(g);
        g.obj(trudge).stun
    });
    check(2, |g| {
        let slasher = put(g, 0, "Unstoppable Slasher");
        zap(g, "Murder", slasher, first);
        assert_eq!(g.obj(slasher).zone, Zone::Battlefield);
        g.obj(slasher).stun
    });
}

#[test]
fn vorel_doubles_each_kind_by_putting_as_many_again() {
    check_at(
        |_| 0,
        How::Effect,
        |f| 1_010_101 * f(3),
        |g| {
            let vorel = put(g, 0, "Vorel of the Hull Clade");
            let bear = put(g, 0, "Grizzly Bears");
            let o = &mut g.objects[bear.0 as usize];
            o.stun = 3;
            o.kind_counters = 3;
            o.quest = 3;
            o.time_counters = 3;
            activate(g, vorel, 0, pick(vec![obj(bear)]));
            let o = g.obj(bear);
            1_000_000 * (o.stun - 3)
                + 10_000 * (o.kind_counters - 3)
                + 100 * (o.quest - 3)
                + (o.time_counters as i32 - 3)
        },
    );
    check(2, |g| {
        let vorel = put(g, 0, "Vorel of the Hull Clade");
        let big = put(g, 0, "Ghalta, Primal Hunger");
        plus(g, big, -2);
        activate(g, vorel, 0, pick(vec![obj(big)]));
        -g.obj(big).counters - 2
    });
}

#[test]
fn counters_with_a_field_of_their_own() {
    check(1, |g| {
        let quest = put(g, 0, "Beastmaster Ascension");
        let bear = put(g, 0, "Grizzly Bears");
        attack(g, &[(bear, 1)], yes_or_first);
        g.obj(quest).quest
    });
    check(1, |g| {
        let hatcher = put(g, 0, "Drake Hatcher");
        combat(g, &[(hatcher, 1)], first);
        g.obj(hatcher).incubation
    });
    check(1, |g| {
        let amulet = put(g, 0, "Ravenous Amulet");
        let bear = put(g, 0, "Grizzly Bears");
        act(g, Action::ActivateWith(amulet, 0, bear));
        settle(g);
        g.obj(amulet).soul
    });
    check(1, |g| {
        let pole = put(g, 0, "Fishing Pole");
        let bear = put(g, 0, "Grizzly Bears");
        activate(g, pole, 1, pick(vec![obj(bear)]));
        activate(g, pole, 0, first);
        g.obj(pole).bait
    });
    check(1, |g| {
        let bear = put(g, 0, "Grizzly Bears");
        let boon = cast(g, "Kindred Boon", bear_type);
        untap_basics(g);
        activate(g, boon, 0, pick(vec![obj(bear)]));
        g.lpa.divinity.iter().filter(|e| e.0 == bear).map(|e| e.2).sum()
    });
}

#[test]
fn shield_counters() {
    check(1, |g| {
        let bear = put(g, 0, "Grizzly Bears");
        cast(g, "Protection Magic", only(obj(bear)));
        g.obj(bear).shield_counters as i32
    });
    check(1, |g| {
        let elspeth = put(g, 0, "Elspeth Resplendent");
        g.objects[elspeth.0 as usize].loyalty = 5;
        let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
        let l = g.legal_actions();
        let three = l
            .into_iter()
            .find(|a| matches!(*a, Action::Loyalty(x, 4) if x == elspeth));
        act(g, three.expect("the -3"));
        run(g, say(Action::Pick(bear)));
        assert_eq!(g.obj(bear).zone, Zone::Battlefield);
        g.obj(bear).shield_counters as i32
    });
}

#[test]
fn loyalty_counters_an_effect_puts() {
    check(1, |g| {
        let nissa = put(g, 0, "Nissa of Shadowed Boughs");
        g.objects[nissa.0 as usize].loyalty = 4;
        let land = hand(g, 0, "Forest");
        act(g, Action::PlayLand(land));
        settle(g);
        g.obj(nissa).loyalty - 4
    });
    check(2, |g| {
        let spark = put(g, 0, "The Aetherspark");
        let bear = put(g, 0, "Grizzly Bears");
        let zcc = g.obj(bear).zcc;
        g.objects[spark.0 as usize].loyalty = 4;
        g.objects[spark.0 as usize].attached_to = Some((bear, zcc));
        combat(g, &[(bear, 1)], first);
        g.obj(spark).loyalty - 4
    });
    check(1, |g| {
        let a = ajani(g);
        put(g, 0, "Brokers Ascendancy");
        drive(g, Step::End, first);
        g.obj(a).loyalty - 4
    });
    check(1, |g| {
        let a = ajani(g);
        let great = put(g, 0, "Ajani, the Greathearted");
        g.objects[great.0 as usize].loyalty = 5;
        act(g, Action::Loyalty(great, 1));
        settle(g);
        g.obj(a).loyalty - 4
    });
    // Doubling Season makes two tokens; each of them gets the counters.
    check(2, |g| {
        let charm = hand(g, 0, "Fatehold Charm");
        act(g, Action::CastModal(charm, 0));
        settle(g);
        g.obj(tokens(g, 0, "Jace")[0]).loyalty
    });
}

#[test]
fn a_counter_of_a_chosen_kind() {
    // One kind (no choice), and one of two.
    for two in [false, true] {
        check(1, |g| {
            put(g, 0, "Ichormoon Gauntlet");
            let bear = put(g, 0, "Grizzly Bears");
            g.objects[bear.0 as usize].stun = 1;
            plus(g, bear, two as i32);
            cast(g, "Sol Ring", |g| {
                let l = g.legal_actions();
                [Action::Target(obj(bear)), Action::Mode(2)]
                    .into_iter()
                    .find(|a| l.contains(a))
                    .unwrap_or(l[0])
            });
            assert_eq!(g.obj(bear).counters, two as i32);
            g.obj(bear).stun - 1
        });
    }
    // CR 122.5: a moved counter is removed from one permanent and put on the other.
    check(1, |g| {
        let grounds = put(g, 0, "Nesting Grounds");
        let from = put(g, 0, "Grizzly Bears");
        let to = put(g, 0, "Serra Angel");
        g.objects[from.0 as usize].stun = 1;
        act(g, Action::Activate(grounds, 0));
        act(g, Action::Target(obj(from)));
        act(g, Action::Target(obj(to)));
        settle(g);
        assert_eq!(g.obj(from).stun, 0);
        g.obj(to).stun
    });
}

#[test]
fn a_dead_creatures_counters_are_put_on_another() {
    check(3, |g| {
        let host = put(g, 0, "Host of the Hereafter");
        let bear = put(g, 0, "Grizzly Bears");
        g.objects[host.0 as usize].stun = 3;
        zap(g, "Murder", host, pick(vec![obj(bear)]));
        assert_eq!(g.obj(host).zone, Zone::Graveyard);
        g.obj(bear).stun
    });
}

#[test]
fn a_copied_planeswalker_enters_with_its_loyalty() {
    check(4, |g| {
        let q = across(g);
        let theirs = put(g, q, "Ajani, Caller of the Pride");
        g.objects[theirs.0 as usize].loyalty = 4;
        let copy = cast(g, "Clever Impersonator", say(Action::Pick(theirs)));
        assert_eq!(g.def_of(copy).name, "Ajani, Caller of the Pride");
        g.obj(copy).loyalty
    });
}

#[test]
fn half_of_one_keyword_counter_is_none() {
    // A creature has a keyword counter or not: two of them show no more than one.
    check_at(
        |_| 0,
        How::Effect,
        |f| f(1).min(1),
        |g| {
            let hexavus = put(g, 0, "Hexavus");
            let bear = put(g, 0, "Grizzly Bears");
            plus(g, hexavus, 6);
            activate(g, hexavus, 0, pick(vec![obj(bear)]));
            assert_eq!(g.obj(hexavus).counters, 5, "the cost was paid");
            g.keywords(bear).has(Keywords::FLYING) as i32
        },
    );
}

// ---- lore counters ----

const SAGA: &str = "Oath of Eorl";

/// Resolves everything, answering with `f`; the most lore counters `id` had meanwhile (a Saga that
/// reaches its last chapter is sacrificed once that chapter has resolved).
fn most_lore(g: &mut Game, id: ObjId, f: impl Fn(&Game) -> Action) -> i32 {
    let mut most = g.obj(id).lore;
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_))
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
        most = most.max(g.obj(id).lore);
    }
    most as i32
}

#[test]
fn a_saga_enters_with_a_lore_counter() {
    // Secrets of Strixhaven Update Bulletin, Wizards of the Coast, April 15, 2026
    // (magic.wizards.com/en/news/announcements/secrets-of-strixhaven-update-bulletin):
    // "Specifically, we've made the ability that causes Sagas to enter with lore counters on them an
    // intrinsic ability." "Doubling Season will now double the number of lore counters a Saga enters
    // with." In the Comprehensive Rules effective April 17, 2026 (then 714.3a); the set came out on
    // April 24. Now CR 715.3a: "This ability creates a replacement effect (see rule 614.1c)."
    check(1, |g| {
        untap_basics(g);
        let saga = hand(g, 0, SAGA);
        act(g, Action::Cast(saga));
        most_lore(g, saga, no_or_first)
    });
}

#[test]
fn a_saga_that_enters_with_two_lore_counters_triggers_both_chapters() {
    // CR 715.2b: a chapter triggers if the number of lore counters "was less than N and became at
    // least N". Chapter I creates two Human Soldiers, II two Human Knights; Doubling Season doubles
    // those too.
    let mut g = game2();
    put(&mut g, 0, SEASON);
    let saga = cast(&mut g, SAGA, no_or_first);
    assert_eq!(g.obj(saga).lore, 2);
    assert_eq!(tokens(&g, 0, "Human Soldier").len(), 4);
    assert_eq!(tokens(&g, 0, "Human Knight").len(), 4);
}

#[test]
fn the_lore_counter_of_each_turn_is_a_turn_based_action() {
    // CR 715.3c: "This turn-based action doesn't use the stack": not an effect.
    check_at(
        |_| 0,
        How::Cost,
        |f| f(1),
        |g| {
            let saga = put(g, 0, SAGA);
            let turn = 3 + g.n_players() as u32;
            advance(g, |g| g.turn == turn && g.step == Step::Main1);
            g.obj(saga).lore as i32
        },
    );
}

#[test]
fn an_effect_puts_a_lore_counter() {
    check(1, |g| {
        put(g, 0, "Ichormoon Gauntlet");
        let saga = put(g, 0, SAGA);
        g.objects[saga.0 as usize].lore = 1;
        let ring = hand(g, 0, "Sol Ring");
        act(g, Action::Cast(ring));
        most_lore(g, saga, |g| {
            let t = Action::Target(obj(saga));
            if can(g, t) {
                t
            } else {
                no_or_first(g)
            }
        }) - 1
    });
}

#[test]
fn proliferating_puts_a_lore_counter() {
    check(1, |g| {
        let saga = put(g, 0, SAGA);
        g.objects[saga.0 as usize].lore = 1;
        let plan = hand(g, 0, "Contentious Plan");
        act(g, Action::Cast(plan));
        most_lore(g, saga, |g| {
            let this = Action::Pick(saga);
            if can(g, this) {
                this
            } else if matches!(g.decision, Some(Decision::Proliferate { .. })) {
                Action::Yes // no more
            } else {
                no_or_first(g)
            }
        }) - 1
    });
}

// ---- counters you put on an opponent's permanent ----

#[test]
fn counters_put_on_an_opponents_permanent() {
    // Doubling Season asks who controls the permanent, Vorinclex who puts the counters.
    let places: [Place; 4] = [
        ("Shield Broker", |g| {
            let q = across(g);
            let bear = put(g, q, "Grizzly Bears");
            cast(g, "Shield Broker", pick(vec![obj(bear)]));
            g.obj(bear).shield_counters as i32
        }),
        ("Ice Flan", |g| {
            let q = across(g);
            let bear = put(g, q, "Grizzly Bears");
            cast(g, "Ice Flan", pick(vec![obj(bear)]));
            g.obj(bear).stun
        }),
        ("Toxrill, the Corrosive", |g| {
            let q = across(g);
            let bear = sturdy(g, q);
            put(g, 0, "Toxrill, the Corrosive");
            drive(g, Step::End, first);
            g.obj(bear).slime
        }),
        ("Yes Man, Personal Securitron", |g| {
            let q = across(g);
            let man = put(g, 0, "Yes Man, Personal Securitron");
            activate(g, man, 0, pick(vec![Target::Player(q)]));
            assert_eq!(g.obj(man).controller, q);
            g.obj(man).quest
        }),
    ];
    for (name, place) in places {
        println!("{name}");
        check_at(|_| 0, How::OnTheirs, |f| f(1), place);
    }
}

// ---- -1/-1 counters ----

#[test]
fn minus_counters_an_effect_puts() {
    let places: [PlaceOf; 11] = [
        ("Skinrender", 3, |g| {
            let bear = sturdy(g, 0);
            cast(g, "Skinrender", pick(vec![obj(bear)]));
            minus(g, bear)
        }),
        ("Soul Snuffers", 1, |g| {
            let bear = sturdy(g, 0);
            cast(g, "Soul Snuffers", first);
            minus(g, bear)
        }),
        ("Black Sun's Zenith", 3, |g| {
            let bear = sturdy(g, 0);
            let sun = hand(g, 0, "Black Sun's Zenith");
            act(g, Action::CastX(sun, 3));
            settle(g);
            minus(g, bear)
        }),
        ("Midnight Banshee", 1, |g| {
            let bear = sturdy(g, 0);
            put(g, 0, "Midnight Banshee");
            let turn = 3 + g.n_players() as u32;
            turn_of(g, turn, 0);
            minus(g, bear)
        }),
        ("Persist", 1, |g| {
            let shell = graveyard(g, 0, "Ambling Stormshell");
            cast(g, "Persist", pick(vec![obj(shell)]));
            assert_eq!(g.obj(shell).zone, Zone::Battlefield);
            minus_or_last(g, shell)
        }),
        ("Kitchen Finks", 1, |g| {
            let finks = put(g, 0, "Kitchen Finks");
            zap(g, "Murder", finks, first);
            minus_or_last(g, finks)
        }),
        ("Grim Poppet", 3, |g| {
            let poppet = cast(g, "Grim Poppet", first);
            minus_or_last(g, poppet)
        }),
        ("Phyrexian Hydra", 3, |g| {
            let hydra = put(g, 0, "Phyrexian Hydra");
            plus(g, hydra, 20);
            zap(g, "Lightning Bolt", hydra, first);
            minus(g, hydra)
        }),
        ("Dusk Urchins", 1, |g| {
            let urchins = put(g, 0, "Dusk Urchins");
            plus(g, urchins, 20);
            attack(g, &[(urchins, 1)], first);
            minus(g, urchins)
        }),
        ("Scuzzback Scrounger", 1, |g| {
            let bear = sturdy(g, 0);
            put(g, 0, "Scuzzback Scrounger");
            let turn = 3 + g.n_players() as u32;
            turn_with(g, turn, 0, say(Action::Pick(bear)));
            // The blight happens as the main phase begins.
            run(g, say(Action::Pick(bear)));
            minus(g, bear)
        }),
        ("Contagion Clasp", 1, |g| {
            let bear = sturdy(g, 0);
            cast(g, "Contagion Clasp", pick(vec![obj(bear)]));
            minus(g, bear)
        }),
    ];
    for (name, n, place) in places {
        println!("{name}");
        check(n, place);
    }
}

#[test]
fn minus_counters_put_as_a_cost() {
    let places: [Place; 3] = [
        ("Devoted Druid", |g| {
            let druid = put(g, 0, "Devoted Druid");
            plus(g, druid, 20);
            g.objects[druid.0 as usize].tapped = true;
            activate(g, druid, 0, first);
            assert!(!g.obj(druid).tapped);
            minus(g, druid)
        }),
        ("Gristle Glutton", |g| {
            let bear = sturdy(g, 0);
            let glutton = put(g, 0, "Gristle Glutton");
            hand(g, 0, "Island");
            act(g, Action::ActivateWith(glutton, 0, bear));
            settle(g);
            minus(g, bear)
        }),
        ("Cinder Strike", |g| {
            let bear = sturdy(g, 0);
            let q = across(g);
            let angel = put(g, q, "Serra Angel");
            let strike = hand(g, 0, "Cinder Strike");
            act(g, Action::CastWith(strike, bear));
            run(g, pick(vec![obj(angel)]));
            minus(g, bear)
        }),
    ];
    for (name, place) in places {
        println!("{name}");
        check_at(|_| 0, How::Cost, |f| f(1), place);
    }
}

// ---- counters on players ----

#[test]
fn counters_on_a_player_are_not_doubled_by_doubling_season() {
    // Doubling Season: "on a permanent you control"; Vorinclex: "on a permanent or player".
    let places: [PlaceOf; 5] = [
        ("Aethertide Whale", 6, |g| {
            cast(g, "Aethertide Whale", first);
            g.players[0].energy as i32
        }),
        ("Volatile Stormdrake", 4, |g| {
            // Two of the four pay for the Bears.
            let q = across(g);
            let bear = put(g, q, "Grizzly Bears");
            cast(g, "Volatile Stormdrake", |g| {
                let l = g.legal_actions();
                [Action::Target(obj(bear)), Action::Yes]
                    .into_iter()
                    .find(|a| l.contains(a))
                    .unwrap_or(l[0])
            });
            assert_eq!(g.obj(bear).controller, 0);
            g.players[0].energy as i32 + 2
        }),
        ("Meren of Clan Nel Toth", 1, |g| {
            put(g, 0, "Meren of Clan Nel Toth");
            let bear = put(g, 0, "Grizzly Bears");
            zap(g, "Murder", bear, first);
            g.grpd.experience[0] as i32
        }),
        ("Nuclear Fallout", 2, |g| {
            let fallout = hand(g, 0, "Nuclear Fallout");
            act(g, Action::CastX(fallout, 2));
            settle(g);
            let all = rad(g);
            assert!(all.iter().all(|&n| n == all[0]), "each player: {all:?}");
            all[1]
        }),
        ("Fynn, the Fangbearer", 2, |g| {
            put(g, 0, "Fynn, the Fangbearer");
            let bat = put(g, 0, "Vampire Nighthawk");
            combat(g, &[(bat, 1)], first);
            g.players[1].poison
        }),
    ];
    for (name, n, place) in places {
        println!("{name}");
        check_at(|_| 0, How::Cost, move |f| f(n), place);
    }
}

#[test]
fn rotpriests_additional_poison_counter() {
    // Two events: toxic 1, and Necrogen Rotpriest's trigger.
    check_at(
        |_| 0,
        How::Cost,
        |f| f(1) + f(1),
        |g| {
            put(g, 0, "Necrogen Rotpriest");
            let toxic = put(g, 0, "Bilious Skulldweller");
            combat(g, &[(toxic, 1)], first);
            g.players[1].poison
        },
    );
}

#[test]
fn vraska_gives_the_difference_to_nine() {
    // "They get a number of poison counters equal to the difference": seven here. Twice that is lethal.
    for seats in [2, 4] {
        for c in &CASES {
            let label = format!("{seats} seats, {}", c.label);
            let mut g = multi(seats);
            for name in c.mine {
                put(&mut g, 0, name);
            }
            for name in c.theirs {
                put(&mut g, seats / 2, name);
            }
            let vraska = put(&mut g, 0, "Vraska, Betrayal's Sting");
            g.objects[vraska.0 as usize].loyalty = 10;
            g.players[1].poison = 2;
            act(&mut g, Action::Loyalty(vraska, 2));
            act(&mut g, Action::Target(Target::Player(1)));
            let mut guard = 0;
            while !g.is_over() && !g.has_left(1) && !g.items.is_empty() {
                guard += 1;
                assert!(guard < 100, "{label}: stuck at {:?}", g.pending);
                act(&mut g, Action::PassPriority);
            }
            let total = 2 + (c.cost)(7);
            assert_eq!(g.is_over() || g.has_left(1), total >= 10, "{label}");
            if total < 10 {
                assert_eq!(g.players[1].poison, total, "{label}");
            }
        }
    }
}

#[test]
fn laezel_adds_one_to_stormdrakes_energy() {
    // "... on a creature or planeswalker you control or on yourself, put that many plus one."
    let mut g = game2();
    put(&mut g, 0, "Lae'zel, Vlaakith's Champion");
    put(&mut g, 1, "Grizzly Bears");
    cast(&mut g, "Volatile Stormdrake", yes_or_first);
    assert_eq!(g.players[0].energy, 3, "four plus one, less two for the Bears");
}

// ---- the places that didn't report what they put ----

#[test]
fn coretapper_charges_an_artifact() {
    for (ability, n) in [(0, 1), (1, 2)] {
        check(n, |g| {
            let relic = put(g, 0, "Coalition Relic");
            let tapper = put(g, 0, "Coretapper");
            activate(g, tapper, ability, pick(vec![obj(relic)]));
            kinds(g, relic)
        });
    }
}

#[test]
fn two_or_five_charge_counters_are_one_event() {
    // Halved together, rounded down once.
    check(2, |g| {
        let relic = put(g, 0, "Coalition Relic");
        let tube = put(g, 0, "Jefferies Tube");
        activate(g, tube, 0, pick(vec![obj(relic)]));
        kinds(g, relic)
    });
    check(5, |g| {
        let ship = put(g, 0, "Lumen-Class Frigate");
        untap_basics(g);
        let drill = hand(g, 0, "Drill Too Deep");
        act(g, Action::CastModal(drill, 0));
        run(g, pick(vec![obj(ship)]));
        kinds(g, ship)
    });
}

#[test]
fn filigree_vector_charges_each_artifact() {
    check(1, |g| {
        let relic = put(g, 0, "Coalition Relic");
        cast(g, "Filigree Vector", only(obj(relic)));
        kinds(g, relic)
    });
}

#[test]
fn blast_zone_puts_x_on_itself() {
    check(3, |g| {
        let zone = put(g, 0, "Blast Zone");
        let l = g.legal_actions();
        let a = l
            .into_iter()
            .find(|a| matches!(*a, Action::ActivateX { id, x: 3, .. } if id == zone));
        act(g, a.expect("X = 3"));
        settle(g);
        kinds(g, zone)
    });
}

/// All Will Be One ("whenever you put one or more counters on a permanent or player, it deals that
/// much damage to target opponent, ...") sees counters put by every one of these.
#[test]
fn counters_put_are_reported() {
    let places: [Puts; 24] = [
        ("Coretapper", 2, |g| {
            let relic = put(g, 0, "Coalition Relic");
            let tapper = put(g, 0, "Coretapper");
            act(g, Action::Activate(tapper, 1));
            run(g, pick(vec![obj(relic), Target::Player(1)]));
        }),
        ("Jefferies Tube", 2, |g| {
            let relic = put(g, 0, "Coalition Relic");
            let tube = put(g, 0, "Jefferies Tube");
            act(g, Action::Activate(tube, 0));
            run(g, pick(vec![obj(relic), Target::Player(1)]));
        }),
        ("Everflowing Chalice", 3, |g| {
            let chalice = hand(g, 0, "Everflowing Chalice");
            act(g, Action::CastX(chalice, 3));
            run(g, pick(vec![Target::Player(1)]));
        }),
        ("Blast Zone", 3, |g| {
            let zone = put(g, 0, "Blast Zone");
            let l = g.legal_actions();
            let a = l
                .into_iter()
                .find(|a| matches!(*a, Action::ActivateX { id, x: 3, .. } if id == zone));
            act(g, a.expect("X = 3"));
            run(g, pick(vec![Target::Player(1)]));
        }),
        ("Otherworldly Escort", 4, |g| {
            let escort = put(g, 0, "Otherworldly Escort");
            zap(g, "Murder", escort, pick(vec![Target::Player(1)]));
        }),
        ("Treasure Map", 1, |g| {
            let map = put(g, 0, "Treasure Map // Treasure Cove");
            activate(g, map, 0, pick(vec![Target::Player(1)]));
        }),
        ("Slumbering Trudge", 3, |g| {
            let trudge = hand(g, 0, "Slumbering Trudge");
            act(g, Action::CastX(trudge, 0));
            run(g, pick(vec![Target::Player(1)]));
        }),
        ("Nine-Lives Familiar", 8, |g| {
            cast(g, "Nine-Lives Familiar", pick(vec![Target::Player(1)]));
        }),
        ("Ravenous Amulet", 1, |g| {
            let amulet = put(g, 0, "Ravenous Amulet");
            let bear = put(g, 0, "Grizzly Bears");
            act(g, Action::ActivateWith(amulet, 0, bear));
            run(g, pick(vec![Target::Player(1)]));
        }),
        ("Meren of Clan Nel Toth: experience", 1, |g| {
            put(g, 0, "Meren of Clan Nel Toth");
            let bear = put(g, 0, "Grizzly Bears");
            zap(g, "Murder", bear, pick(vec![Target::Player(1)]));
        }),
        ("Fynn, the Fangbearer: 2 damage, 2 poison", 4, |g| {
            put(g, 0, "Fynn, the Fangbearer");
            let bat = put(g, 0, "Vampire Nighthawk");
            combat(g, &[(bat, 1)], pick(vec![Target::Player(1)]));
        }),
        ("Necrogen Rotpriest: 1 damage, toxic 1, 1 more", 3, |g| {
            put(g, 0, "Necrogen Rotpriest");
            let toxic = put(g, 0, "Bilious Skulldweller");
            combat(g, &[(toxic, 1)], pick(vec![Target::Player(1)]));
        }),
        ("Vraska, Betrayal's Sting", 7, |g| {
            let vraska = put(g, 0, "Vraska, Betrayal's Sting");
            g.objects[vraska.0 as usize].loyalty = 10;
            g.players[1].poison = 2;
            act(g, Action::Loyalty(vraska, 2));
            run(g, pick(vec![Target::Player(1)]));
        }),
        ("Nuclear Fallout: 2 rad for each player", 4, |g| {
            let fallout = hand(g, 0, "Nuclear Fallout");
            act(g, Action::CastX(fallout, 2));
            run(g, pick(vec![Target::Player(1)]));
        }),
        ("Persist", 1, |g| {
            let shell = graveyard(g, 0, "Ambling Stormshell");
            cast(g, "Persist", pick(vec![obj(shell), Target::Player(1)]));
        }),
        ("Black Sun's Zenith", 3, |g| {
            sturdy(g, 0);
            let sun = hand(g, 0, "Black Sun's Zenith");
            act(g, Action::CastX(sun, 3));
            run(g, pick(vec![Target::Player(1)]));
        }),
        ("Grim Poppet", 3, |g| {
            cast(g, "Grim Poppet", pick(vec![Target::Player(1)]));
        }),
        ("Gristle Glutton: blight in an activation cost", 1, |g| {
            let bear = sturdy(g, 0);
            let glutton = put(g, 0, "Gristle Glutton");
            hand(g, 0, "Island");
            act(g, Action::ActivateWith(glutton, 0, bear));
            run(g, pick(vec![Target::Player(1)]));
        }),
        ("Cinder Strike: blight in a spell's cost", 1, |g| {
            let bear = sturdy(g, 0);
            let angel = put(g, 1, "Serra Angel");
            let strike = hand(g, 0, "Cinder Strike");
            act(g, Action::CastWith(strike, bear));
            run(g, pick(vec![Target::Player(1), obj(angel)]));
        }),
        ("Scuzzback Scrounger: blight on resolution", 1, |g| {
            let bear = sturdy(g, 0);
            put(g, 0, "Scuzzback Scrounger");
            turn_with(g, 5, 0, |g| {
                let l = g.legal_actions();
                [Action::Pick(bear), Action::Target(Target::Player(1))]
                    .into_iter()
                    .find(|a| l.contains(a))
                    .unwrap_or(l[0])
            });
        }),
        ("Vorel of the Hull Clade", 5, |g| {
            let vorel = put(g, 0, "Vorel of the Hull Clade");
            let big = put(g, 0, "Ghalta, Primal Hunger");
            plus(g, big, -2);
            g.objects[big.0 as usize].stun = 3;
            activate(g, vorel, 0, pick(vec![obj(big), Target::Player(1)]));
        }),
        ("Spark Double", 5, |g| {
            let a = ajani(g);
            cast(g, "Spark Double", |g| {
                let l = g.legal_actions();
                [Action::Pick(a), Action::Target(Target::Player(1))]
                    .into_iter()
                    .find(|x| l.contains(x))
                    .unwrap_or(l[0])
            });
        }),
        ("Semester's End: 4 and 1 more", 5, |g| {
            let a = ajani(g);
            cast(g, "Semester's End", only(obj(a)));
            drive(g, Step::End, pick(vec![Target::Player(1)]));
        }),
        ("Oath of Eorl", 1, |g| {
            cast(g, SAGA, pick(vec![Target::Player(1)]));
        }),
    ];
    let mut wrong = Vec::new();
    for (name, n, place) in places {
        let mut g = game2();
        put(&mut g, 0, "All Will Be One");
        let before = life(&g)[1];
        place(&mut g);
        let dealt = before - life(&g)[1];
        if dealt != n {
            wrong.push(format!("{name}: {dealt}, not {n}"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

// ---- without a doubler ----

/// The same game twice, action for action: once plain, once with a Doubling Season of an opponent who
/// puts no counters. Every permanent's counters, every life total and what's asked next stay equal,
/// and each count is the printed one.
#[test]
fn a_game_nobody_doubles_in_stays_in_lockstep() {
    let mut a = game2();
    let relic = put(&mut a, 0, "Coalition Relic");
    let clock = put(&mut a, 0, "Midnight Clock");
    let tapper = put(&mut a, 0, "Coretapper");
    let ship = put(&mut a, 0, "Lumen-Class Frigate");
    let tome = put(&mut a, 0, "Mazemind Tome");
    let remora = put(&mut a, 0, "Mystic Remora");
    let clasp = put(&mut a, 0, "Contagion Clasp");
    let angel = put(&mut a, 0, "Serra Angel");
    let wish = hand(&mut a, 0, "Wishclaw Talisman");
    // The other game's extra card is added last, so every object has the same number in both.
    let mut b = a.clone();
    let season = put(&mut b, 1, SEASON);
    let look = |g: &Game| {
        let all: Vec<_> = g
            .objects
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != season.0 as usize)
            .map(|(_, o)| (o.zone, o.counters, o.kind_counters, o.stun, o.tapped))
            .collect();
        (all, life(g), hands(g), g.pending, g.step, g.turn)
    };
    let step = |a: &mut Game, b: &mut Game, x: Action| {
        act(a, x);
        act(b, x);
        assert_eq!(look(a), look(b), "after {x:?}");
    };
    let plan = [
        Action::Activate(relic, 0),
        Action::Activate(clock, 0),
        Action::Activate(tapper, 1),
        Action::ActivateWith(ship, 0, angel),
        Action::Activate(tome, 0),
        Action::Cast(wish),
        Action::Activate(clasp, 0),
    ];
    let mut plan = plan.into_iter();
    let mut guard = 0;
    while (a.turn, a.step) != (5, Step::Main1) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", a.pending);
        let x = match a.pending {
            Pending::Priority(0) if a.turn == 3 && a.items.is_empty() => {
                plan.next().unwrap_or(Action::PassPriority)
            }
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => {
                let l = a.legal_actions();
                [Action::Target(obj(relic)), Action::Pick(relic)]
                    .into_iter()
                    .find(|x| l.contains(x))
                    .unwrap_or(if l.contains(&Action::Yes) {
                        Action::Yes
                    } else {
                        l[0]
                    })
            }
        };
        step(&mut a, &mut b, x);
    }
    assert!(plan.next().is_none(), "everything was played");
    assert_eq!(kinds(&a, ship), 4);
    assert_eq!(kinds(&a, tome), 1);
    assert_eq!(kinds(&a, wish), 3);
    assert_eq!(kinds(&a, remora), 1);
    assert_eq!(kinds(&a, clock), 3, "its own ability and two upkeeps");
}
