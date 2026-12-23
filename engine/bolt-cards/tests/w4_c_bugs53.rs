//! Push 4 core, lane bugs53: "whenever [this] is dealt damage" triggers once for all damage dealt at the
//! same time (CR 510.2, 603.2c), with the total as "that much". Helpers copied from tests/w4_c_dmgtrig.rs.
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

/// Seat 0's next attack: `attackers` at seat `q`, each blocked as in `blocks` (blocker, attacker), then
/// on to the second main phase. Triggers and decisions are answered with `f`.
fn fight(
    g: &mut Game,
    q: usize,
    attackers: &[ObjId],
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    declare(g, q, attackers);
    let mut left = blocks.to_vec();
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => match left.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            _ => f(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "every block was made");
}

fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// `p` casts Lightning Bolt at `t`: the active player, with an empty stack.
fn bolt(g: &mut Game, p: usize, t: Target) {
    let card = hand(g, p, "Lightning Bolt");
    cast_with(g, card, pick(vec![t]));
}

/// The life seat `p` loses to `f`.
fn lost(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> i32 {
    let before = g.players[p].life;
    f(g);
    before - g.players[p].life
}

fn equip_to(g: &mut Game, gear: ObjId, on: ObjId) {
    act(g, Action::Activate(gear, 0));
    run(g, pick(vec![obj(on)]));
    let zcc = g.obj(on).zcc;
    assert_eq!(g.obj(gear).attached_to, Some((on, zcc)));
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// The change of each player's life by `f`.
fn change(g: &mut Game, f: impl FnOnce(&mut Game)) -> Vec<i32> {
    let before = life(g);
    f(g);
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

/// Puts the Aura or Equipment `name` of player `p` on `host`.
fn put_on(g: &mut Game, p: usize, name: &str, host: ObjId) -> ObjId {
    let x = put(g, p, name);
    let zcc = g.obj(host).zcc;
    g.objects[x.0 as usize].attached_to = Some((host, zcc));
    x
}

const TABLES: [(usize, usize); 2] = [(2, 1), (4, 2)];

/// The amounts of `x`'s triggers waiting, being put on the stack or on it.
fn waiting(g: &Game, x: ObjId) -> Vec<i32> {
    let choosing = g.choosing.iter().map(|c| &c.item);
    let all = g.items.iter().chain(&g.triggered).chain(choosing);
    all.filter(|i| i.source == x).map(|i| i.amount).collect()
}

/// Seat 0's `attackers` attack seat `q` and are blocked as in `blocks`; up to the first moment of the combat
/// damage step.
fn to_damage(g: &mut Game, q: usize, attackers: &[ObjId], blocks: &[(ObjId, ObjId)]) {
    declare(g, q, attackers);
    let mut left = blocks.to_vec();
    let mut guard = 0;
    // An attacker with two blockers may still have to divide its damage.
    let dealt = |g: &Game| {
        let quiet = g.items.is_empty() && g.triggered.is_empty() && g.choosing.is_none();
        g.step == Step::CombatDamage && (!quiet || matches!(g.pending, Pending::Priority(_)))
    };
    while !dealt(g) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => match left.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            _ => first(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "every block was made");
}

/// Every one of these that can be blocked by two creatures.
#[test]
fn blocked_by_two_it_is_dealt_damage_once() {
    for (seats, q) in TABLES {
        for name in [
            "Illusory Ambusher",
            "Body of Knowledge",
            "Indoraptor, the Perfect Hybrid",
            "Boros Reckoner",
            "Brash Taunter",
            "Ripjaw Raptor",
            "Metropolis Reformer",
            "Ranging Raptors",
            "High Priest of Penance",
            "Venus, Torn Between Worlds",
            "Broodhatch Nantuko",
            "Apex Altisaur",
            "Wrathful Red Dragon",
            "Spiteful Sliver",
        ] {
            let mut g = multi(seats);
            hand(&mut g, 0, "Plains"); // Body of Knowledge has a size
            let x = put(&mut g, 0, name);
            let (a, b) = (put(&mut g, q, "Serra Angel"), put(&mut g, q, "Serra Angel"));
            to_damage(&mut g, q, &[x], &[(a, x), (b, x)]);
            assert_eq!(waiting(&g, x), [8], "{name}, {seats} seats");
        }
    }
}

#[test]
fn ripjaw_raptor_draws_one_card_for_two_blockers() {
    for (seats, q) in TABLES {
        let mut g = multi(seats);
        let x = put(&mut g, 0, "Ripjaw Raptor");
        let (a, b) = (put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Savannah Lions"));
        let cards = g.players[0].hand.len();
        fight(&mut g, q, &[x], &[(a, x), (b, x)], first);
        assert_eq!((g.obj(x).damage, alive(&g, x)), (4, true));
        assert_eq!(g.players[0].hand.len(), cards + 1, "{seats} seats");
    }
}

/// First strike damage and regular damage are dealt at two times (CR 510.4).
#[test]
fn ripjaw_raptor_draws_twice_with_first_strike_among_them() {
    for (seats, q) in TABLES {
        let mut g = multi(seats);
        let x = put(&mut g, 0, "Ripjaw Raptor");
        let a = put(&mut g, q, "Go-Shintai of Ancient Wars"); // 2/2 first strike
        let b = put(&mut g, q, "Savannah Lions");
        let cards = g.players[0].hand.len();
        fight(&mut g, q, &[x], &[(a, x), (b, x)], first);
        assert_eq!(g.players[0].hand.len(), cards + 2, "{seats} seats");
    }
}

/// Two spells are two events.
#[test]
fn ripjaw_raptor_draws_for_each_spell() {
    for (seats, _) in TABLES {
        let mut g = multi(seats);
        let x = put(&mut g, 0, "Ripjaw Raptor");
        g.objects[x.0 as usize].counters = 5;
        let cards = g.players[0].hand.len();
        for _ in 0..2 {
            bolt(&mut g, 0, obj(x));
        }
        assert_eq!(g.players[0].hand.len(), cards + 2);
    }
}

#[test]
fn boros_reckoner_deals_the_total_to_one_target() {
    for (seats, q) in TABLES {
        let mut g = multi(seats);
        let x = put(&mut g, 0, "Boros Reckoner");
        let (a, b) = (put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Savannah Lions"));
        let mut asked = 0;
        let c = change(&mut g, |g| {
            fight(g, q, &[x], &[(a, x), (b, x)], |g| {
                let hit = Action::Target(Target::Player(q));
                if g.legal_actions().contains(&hit) {
                    asked += 1;
                    return hit;
                }
                first(g)
            })
        });
        assert_eq!((asked, c[q], c[0]), (1, -4, 0), "{seats} seats");
    }
}

/// Once for each Dragon dealt damage, with that Dragon's damage.
#[test]
fn wrathful_red_dragon_triggers_once_for_each_dragon() {
    for (seats, q) in TABLES {
        let mut g = multi(seats);
        let wrathful = put(&mut g, 0, "Wrathful Red Dragon");
        let other = put(&mut g, 0, "Shivan Dragon");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let v: Vec<ObjId> = (0..4).map(|_| put(&mut g, q, "Serra Angel")).collect();
        let ground = put(&mut g, q, "Savannah Lions");
        let blocks = [(v[0], wrathful), (v[1], other), (v[2], other), (ground, bears)];
        to_damage(&mut g, q, &[wrathful, other, bears], &blocks);
        let mut amounts = waiting(&g, wrathful);
        amounts.sort_unstable();
        assert_eq!(amounts, [4, 8], "{seats} seats; the Bears aren't a Dragon");
    }
}

#[test]
fn spiteful_sliver_sends_on_the_total_once() {
    for (seats, q) in TABLES {
        let mut g = multi(seats);
        put(&mut g, 0, "Spiteful Sliver");
        let x = put(&mut g, 0, "Two-Headed Sliver");
        let (a, b) = (put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Savannah Lions"));
        let c = change(&mut g, |g| {
            fight(g, q, &[x], &[(a, x), (b, x)], pick(vec![Target::Player(q)]))
        });
        assert_eq!(c[q], -4, "{seats} seats");
    }
}

#[test]
fn darien_is_asked_once_for_all_attackers() {
    for (seats, q) in TABLES {
        let mut g = multi(seats);
        put(&mut g, 0, "Darien, King of Kjeldor");
        let (a, b) = (put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Savannah Lions"));
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(q));
        let mut asked = 0;
        fight(&mut g, 0, &[a, b], &[], |g| {
            assert!(g.legal_actions().contains(&Action::Yes), "{:?}", g.pending);
            asked += 1;
            Action::Yes
        });
        assert_eq!((life(&g)[0], asked), (36, 1), "{seats} seats");
        assert_eq!(tokens(&g, 0, "Soldier").len(), 4);
    }
}

/// "That much damage" is all of it, though she does this only once each turn.
#[test]
fn the_sensational_she_hulk_deals_the_total() {
    for (seats, q) in TABLES {
        let mut g = multi(seats);
        let jen = put(&mut g, 0, "Jennifer Walters // The Sensational She-Hulk");
        act(&mut g, Action::Activate(jen, 0));
        settle(&mut g);
        let x = put(&mut g, 0, "Colossal Dreadmaw");
        let (a, b) = (put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Savannah Lions"));
        to_damage(&mut g, q, &[x], &[(a, x), (b, x)]);
        assert_eq!(waiting(&g, jen), [4], "{seats} seats");
        let before = life(&g)[q];
        run(&mut g, |g| {
            let hit = Action::Target(Target::Player(q));
            if g.legal_actions().contains(&hit) {
                hit
            } else {
                yes_or_first(g)
            }
        });
        assert_eq!(life(&g)[q], before - 4);
    }
}

/// "Whenever a source deals damage to this creature": each source is its own (CR 120.9).
#[test]
fn phyrexian_obliterator_still_triggers_for_each_source() {
    for (seats, q) in TABLES {
        let mut g = multi(seats);
        let x = put(&mut g, 0, "Phyrexian Obliterator");
        let (a, b) = (put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Savannah Lions"));
        to_damage(&mut g, q, &[x], &[(a, x), (b, x)]);
        assert_eq!(waiting(&g, x), [2, 2], "{seats} seats");
    }
}

/// Hornet Nest, Flumph (defenders) and Hungering Hydra (one blocker at most) are never dealt combat damage by
/// two creatures as above; they have the same trigger. No card in any pool with "is dealt damage" has the
/// one that triggers for each source.
#[test]
fn only_cards_that_name_a_source_trigger_for_each_source() {
    let set = set("CMD").unwrap();
    for name in ["Hornet Nest", "Flumph", "Hungering Hydra"] {
        supported(name);
    }
    for d in set.defs.iter() {
        for d in [Some(d), d.back.as_deref()].into_iter().flatten() {
            if d.triggers
                .iter()
                .any(|t| t.when == bolt_core::effect::When::DealtDamage)
            {
                let sources = ["Phyrexian Obliterator", "Rona, Tolarian Obliterator"];
                assert!(sources.contains(&d.name.as_str()), "{}", d.name);
            }
        }
    }
}
