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
/// by an effect and as a cost ("if an effect would put" doesn't see a cost).
struct Case {
    label: &'static str,
    mine: &'static [&'static str],
    theirs: &'static [&'static str],
    effect: fn(i32) -> i32,
    cost: fn(i32) -> i32,
}

const CASES: [Case; 7] = [
    Case {
        label: "neither",
        mine: &[],
        theirs: &[],
        effect: |n| n,
        cost: |n| n,
    },
    Case {
        label: "Doubling Season",
        mine: &[SEASON],
        theirs: &[],
        effect: |n| 2 * n,
        cost: |n| n,
    },
    Case {
        label: "an opponent's Doubling Season",
        mine: &[],
        theirs: &[SEASON],
        effect: |n| n,
        cost: |n| n,
    },
    Case {
        label: "Vorinclex",
        mine: &[RAIDER],
        theirs: &[],
        effect: |n| 2 * n,
        cost: |n| 2 * n,
    },
    Case {
        label: "an opponent's Vorinclex",
        mine: &[],
        theirs: &[RAIDER],
        effect: |n| n / 2,
        cost: |n| n / 2,
    },
    Case {
        label: "Doubling Season and an opponent's Vorinclex",
        mine: &[SEASON],
        theirs: &[RAIDER],
        effect: |n| 2 * n / 2,
        cost: |n| n / 2,
    },
    Case {
        label: "Doubling Season and Vorinclex",
        mine: &[SEASON, RAIDER],
        theirs: &[],
        effect: |n| 4 * n,
        cost: |n| 2 * n,
    },
];

/// Plays `place` with each case's cards in play, at two and at four seats; it returns how many
/// counters were put. `want` is told how the case scales one event of `n` counters. `me` is the seat
/// that puts the counters on its own permanent, with `seats` players.
fn check_at(
    me: fn(usize) -> usize,
    cost: bool,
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
            let want = want(if cost { c.cost } else { c.effect });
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
    check_at(|_| 0, false, |f| f(n), place);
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
        false,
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
        false,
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
        false,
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
        true,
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
        true,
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
        let map = put(g, 0, "Treasure Map // Treasure Cove");
        activate(g, map, 0, first);
        // Three or more: three were removed as it transformed.
        let spent = if g.def_of(map).name == "Treasure Cove" {
            3
        } else {
            0
        };
        kinds(g, map) + spent
    });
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
    let places: [(&str, i32, fn(&mut Game)); 6] = [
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
