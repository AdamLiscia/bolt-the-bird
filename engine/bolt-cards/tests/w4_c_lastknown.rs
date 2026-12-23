//! Core lane lastknown: damage from a source that has left (game/w4c_lastknown.rs). Helpers copied from
//! tests/w4_c_dmgmod.rs.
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

// ---- helpers of this lane ----

/// Answers the first action offered of `want` (else the first legal one).
fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at(p: usize) -> Vec<Target> {
    vec![Target::Player(p)]
}

/// Seat 0's `name`, attached to `to`.
fn equip(g: &mut Game, name: &str, to: ObjId) -> ObjId {
    let e = put(g, 0, name);
    let zcc = g.obj(to).zcc;
    g.objects[e.0 as usize].attached_to = Some((to, zcc));
    e
}

/// A permanent of `owner` that seat 0 has taken control of.
fn stolen(g: &mut Game, owner: usize, name: &str) -> ObjId {
    let id = put(g, owner, name);
    g.objects[id.0 as usize].controller = 0;
    id
}

/// Seat 0 casts `spell` at `t`; everything resolves, answered with `f`.
fn zap(g: &mut Game, spell: &str, t: ObjId, f: impl FnMut(&Game) -> Action) {
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(t)));
    run(g, f);
}

/// Seat 0 sacrifices `id` for its ability, at player `p`.
fn sacrifice(g: &mut Game, id: ObjId, p: usize) {
    act(g, Action::Activate(id, 0));
    run(g, pick(at(p)));
    assert_ne!(g.obj(id).zone, Zone::Battlefield);
}

/// Life of seat 0 and of the last seat, the others untouched.
fn ends(g: &Game) -> (i32, i32) {
    let l = life(g);
    let n = l.len();
    assert!(l[1..n - 1].iter().all(|&x| x == 40), "{l:?}");
    (l[0], l[n - 1])
}

// ---- given by something else ----

#[test]
fn mogg_fanatic_keeps_lifelink_from_an_equipment() {
    for n in [2, 4] {
        let mut g = multi(n);
        let m = put(&mut g, 0, "Mogg Fanatic");
        equip(&mut g, "Loxodon Warhammer", m);
        sacrifice(&mut g, m, n - 1);
        assert_eq!(ends(&g), (41, 39), "{n} seats");
        // Without it: as always.
        let m = put(&mut g, 0, "Mogg Fanatic");
        sacrifice(&mut g, m, n - 1);
        assert_eq!(ends(&g), (41, 38), "{n} seats");
    }
}

#[test]
fn mogg_fanatic_keeps_deathtouch_and_infect() {
    let mut g = game2();
    let big = put(&mut g, 1, "Elder Gargaroth");
    let m = put(&mut g, 0, "Mogg Fanatic");
    equip(&mut g, "Basilisk Collar", m);
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![obj(big)]));
    assert_eq!(g.obj(big).zone, Zone::Graveyard, "deathtouch");
    assert_eq!(life(&g), [41, 40]);
    let m = put(&mut g, 0, "Mogg Fanatic");
    equip(&mut g, "Grafted Exoskeleton", m);
    sacrifice(&mut g, m, 1);
    assert_eq!(life(&g), [41, 40], "infect: no life lost");
    assert_eq!(g.players[1].poison, 1);
}

#[test]
fn heartfire_immolator_and_juri_keep_lifelink() {
    let mut g = game2();
    let big = put(&mut g, 1, "Elder Gargaroth");
    let i = put(&mut g, 0, "Heartfire Immolator");
    equip(&mut g, "Loxodon Warhammer", i);
    act(&mut g, Action::Activate(i, 0));
    run(&mut g, pick(vec![obj(big)]));
    assert_eq!(g.obj(big).damage, 5, "2/2 with +3/+0");
    assert_eq!(life(&g), [45, 40]);
    for n in [2, 4] {
        let mut g = multi(n);
        let j = put(&mut g, 0, "Juri, Master of the Revue");
        equip(&mut g, "Loxodon Warhammer", j);
        zap(&mut g, "Murder", j, pick(at(n - 1)));
        assert_eq!(ends(&g), (44, 36), "{n} seats: 1/1 with +3/+0");
    }
}

#[test]
fn a_token_that_is_gone_keeps_lifelink() {
    let mut g = multi(4);
    let j = put(&mut g, 0, "Juri, Master of the Revue");
    g.objects[j.0 as usize].copy_token = true;
    equip(&mut g, "Loxodon Warhammer", j);
    zap(&mut g, "Murder", j, pick(at(3)));
    assert_eq!(g.obj(j).zone, Zone::Gone);
    assert_eq!(ends(&g), (44, 36));
}

#[test]
fn pashalik_mons_dead_before_his_first_trigger_resolves() {
    let mut g = multi(4);
    let mons = put(&mut g, 0, "Pashalik Mons");
    let m = put(&mut g, 0, "Mogg Fanatic");
    equip(&mut g, "Basilisk Collar", mons);
    // The Fanatic's ability, then Mons's trigger for it, both waiting as Mons is killed.
    act(&mut g, Action::Activate(m, 0));
    let mut guard = 0;
    while g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        let a = pick(at(3))(&g);
        act(&mut g, a);
    }
    assert_eq!(g.items.len(), 2);
    zap(&mut g, "Murder", mons, pick(at(3)));
    assert_eq!(
        ends(&g),
        (42, 37),
        "Mons's two with lifelink, the Fanatic's without"
    );
}

#[test]
fn the_sliver_that_was_dealt_damage_had_lifelink() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Spiteful Sliver");
        let syphon = put(&mut g, 0, "Syphon Sliver");
        let other = put(&mut g, 0, "Two-Headed Sliver");
        let to = |t: ObjId| pick(vec![obj(t), Target::Player(n - 1)]);
        zap(&mut g, "Lightning Bolt", other, to(other));
        assert_eq!(g.obj(other).zone, Zone::Graveyard);
        assert_eq!(ends(&g), (43, 37), "{n} seats");
        // The one that gives it dies: it had it too.
        zap(&mut g, "Lightning Bolt", syphon, to(syphon));
        assert_eq!(g.obj(syphon).zone, Zone::Graveyard);
        assert_eq!(ends(&g), (46, 34), "{n} seats");
    }
}

/// All of them die at once: each as it was while Syphon Sliver was still there, in any order.
#[test]
fn slivers_that_die_together_all_had_lifelink() {
    for syphon_first in [true, false] {
        let mut g = multi(4);
        let mut names = ["Syphon Sliver", "Spiteful Sliver", "Two-Headed Sliver"];
        if !syphon_first {
            names.reverse();
        }
        let slivers: Vec<ObjId> = names.iter().map(|c| put(&mut g, 0, c)).collect();
        let blast = hand(&mut g, 0, "Blasphemous Act");
        cast_with(&mut g, blast, pick(at(3)));
        assert!(slivers.iter().all(|&s| g.obj(s).zone == Zone::Graveyard));
        assert_eq!(ends(&g), (40 + 39, 40 - 39), "13 from each");
    }
}

// ---- who deals it ----

#[test]
fn a_stolen_creature_deals_it_for_its_last_controller() {
    let mut g = multi(4);
    let m = stolen(&mut g, 2, "Mogg Fanatic");
    equip(&mut g, "Basilisk Collar", m);
    sacrifice(&mut g, m, 3);
    assert_eq!(g.obj(m).controller, 2, "its owner's card");
    assert_eq!(life(&g), [41, 40, 40, 39], "seat 0 gains it");
    let o = stolen(&mut g, 1, "Omnath, Locus of Rage");
    equip(&mut g, "Loxodon Warhammer", o);
    zap(&mut g, "Murder", o, pick(at(3)));
    assert_eq!(life(&g), [44, 40, 40, 36]);
}

#[test]
fn doublers_look_at_its_last_controller() {
    for (card, dealt) in [
        ("Fiery Emancipation", 3),
        ("Torbran, Thane of Red Fell", 3),
        ("Gratuitous Violence", 2),
    ] {
        for (holder, want) in [(0, dealt), (2, 1)] {
            let mut g = multi(4);
            put(&mut g, holder, card);
            let m = stolen(&mut g, 2, "Mogg Fanatic");
            sacrifice(&mut g, m, 3);
            assert_eq!(life(&g), [40, 40, 40, 40 - want], "{card} of seat {holder}");
        }
    }
}

#[test]
fn a_clone_deals_it_with_what_it_had() {
    for n in [2, 4] {
        let mut g = multi(n);
        let theirs = put(&mut g, n - 1, "Mogg Fanatic");
        let c = hand(&mut g, 0, "Phantasmal Image");
        cast_with(&mut g, c, want(vec![Action::Pick(theirs)]));
        assert_eq!(g.def_of(c).name, "Mogg Fanatic");
        equip(&mut g, "Loxodon Warhammer", c);
        sacrifice(&mut g, c, n - 1);
        assert_eq!(g.def_of(c).name, "Phantasmal Image");
        assert_eq!(ends(&g), (41, 39), "{n} seats");
    }
}

// ---- commanders ----

/// Syr Konrad, a commander with lifelink, dies together with another creature. His owner is asked
/// about the command zone before his trigger goes on the stack (CR 903.9a), and he's still the source
/// he was.
#[test]
fn a_commander_that_died_keeps_lifelink_wherever_it_went() {
    for n in [2, 4] {
        for owner in [0, n - 1] {
            for (answer, zone) in [(Action::Yes, Zone::Command), (Action::No, Zone::Graveyard)] {
                let mut g = multi(n);
                g.commander_choice = true;
                let konrad = stolen(&mut g, owner, "Syr Konrad, the Grim");
                g.commanders[owner] = Some(konrad);
                equip(&mut g, "Loxodon Warhammer", konrad);
                put(&mut g, 1, "Grizzly Bears");
                let wrath = hand(&mut g, 0, "Wrath of God");
                let mut asked = 0;
                cast_with(&mut g, wrath, |g: &Game| {
                    if g.legal_actions().contains(&answer) {
                        asked += 1;
                        assert_eq!(g.pending, Pending::Decide(owner));
                        return answer;
                    }
                    first(g)
                });
                assert_eq!((asked, g.obj(konrad).zone), (1, zone));
                let mut want = vec![39; n];
                want[0] = 40 + n as i32 - 1;
                assert_eq!(life(&g), want, "{n} seats, seat {owner}'s, {answer:?}");
            }
        }
    }
}

// ---- nothing changes otherwise ----

/// Everything about two games is the same, but for the memory itself (and the card pool: the same one,
/// and huge as text). Shows the first difference.
fn same_state(g: &Game, old: &Game, what: &str) {
    let bare = |g: &Game| {
        let mut c = g.clone();
        c.defs = Default::default();
        c.w4c_dmgmod.last.clear();
        c.w4c_lastknown.prune_at = 0;
        format!("{c:#?}")
    };
    let (new, old) = (bare(g), bare(old));
    if new == old {
        return;
    }
    let (new, old): (Vec<&str>, Vec<&str>) = (new.lines().collect(), old.lines().collect());
    let at = new.iter().zip(&old).take_while(|(a, b)| a == b).count();
    // The field of `Game` it's in: the last line before it with one step of indentation.
    let field = new[..(at + 1).min(new.len())]
        .iter()
        .rev()
        .find(|l| l.starts_with("    ") && !l.starts_with("     "));
    let near = |v: &[&str]| v[at.saturating_sub(6).min(v.len())..(at + 6).min(v.len())].join("\n");
    panic!(
        "{what}: differs in {field:?}\nnew:\n{}\nold:\n{}",
        near(&new),
        near(&old)
    );
}

/// The memory only says what the card says anyway, unless something gave, took, copied or stole.
/// The same random game with the memory wiped before every action: the same events, choices and state.
/// An ability that waited resolves in a later action, so `old` reads its source's card as the engine
/// always did. What leaves and deals damage within one action is remembered in both games: that part
/// this test doesn't compare.
#[test]
fn without_a_source_that_differs_the_game_is_byte_identical() {
    for n in [2, 4] {
        for seed in 0..3u64 {
            let mut g = multi(n);
            for p in 0..n {
                for name in ["Mogg Fanatic", "Mogg Fanatic", "Pashalik Mons", "Elder Gargaroth"] {
                    put(&mut g, p, name);
                }
                for name in ["Lightning Bolt", "Murder", "Goblin Instigator", "Dragon Fodder"] {
                    hand(&mut g, p, name);
                }
            }
            let mut old = g.clone();
            let (mut x, mut left) = (seed * 7919 + n as u64, 0);
            let (mut due, mut compared) = (false, 0);
            for step in 0..240 {
                if g.is_over() {
                    break;
                }
                let l = g.legal_actions();
                assert_eq!(l, old.legal_actions(), "{n} seats, seed {seed}, step {step}");
                x = x
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let a = l[(x >> 33) as usize % l.len()];
                left += g.w4c_dmgmod.last.len();
                old.w4c_dmgmod.last.clear();
                let (new_events, old_events) = (act(&mut g, a), act(&mut old, a));
                assert_eq!(
                    format!("{new_events:?}"),
                    format!("{old_events:?}"),
                    "{n} seats, seed {seed}, step {step}"
                );
                due |= step % 40 == 39 || g.is_over();
                // Not in the middle of a cast or activation: the game holds a copy of itself from
                // before it then, to take it back (`cast_snapshot`), with the memory in it.
                if due && matches!(g.pending, Pending::Priority(_) | Pending::GameOver) {
                    due = false;
                    compared += 1;
                    same_state(&g, &old, &format!("{n} seats, seed {seed}, step {step}"));
                }
            }
            assert!(compared > 0, "{n} seats, seed {seed}");
            assert!(left > 0, "something left the battlefield");
        }
    }
}

// ---- waiting on another lane ----

/// A blue card that was a copy of a red planeswalker, gone before its ability resolves: a red source.
/// Here such an ability does nothing yet; lane bugs43 keeps it.
#[test]
#[ignore = "a dead copy's loyalty ability is kept on core-w4-bugs43"]
fn a_dead_planeswalker_copy_deals_red_damage() {
    let mut g = multi(4);
    let theirs = put(&mut g, 0, "Sarkhan, Dragonsoul");
    let c = hand(&mut g, 0, "Spark Double");
    cast_with(&mut g, c, want(vec![Action::Pick(theirs)]));
    assert_eq!(g.def_of(c).name, "Sarkhan, Dragonsoul");
    let from_red = put(&mut g, 1, "Auriok Champion");
    let from_blue = put(&mut g, 1, "Elder Gargaroth");
    let (zcc, turn) = (g.obj(from_blue).zcc, g.turn);
    g.protection_grants
        .push((from_blue, zcc, [false, true, false, false, false], turn));
    act(&mut g, Action::Loyalty(c, 0));
    zap(&mut g, "Hero's Downfall", c, first);
    assert_eq!(g.def_of(c).name, "Spark Double");
    assert_eq!(life(&g), [40, 39, 39, 39]);
    assert_eq!(g.obj(from_red).zone, Zone::Battlefield, "protection from red");
    assert_eq!(g.obj(from_blue).damage, 1, "not a blue source");
}

/// The test that came with the fault. Stalking Vengeance is on core-w4-set1: take `ignore` away once
/// both are merged.
#[test]
#[ignore = "Stalking Vengeance is scripted on core-w4-set1"]
fn stalking_vengeance_keeps_given_lifelink_and_the_last_controller() {
    let mut g = multi(4);
    put(&mut g, 0, "Stalking Vengeance");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let hammer = put(&mut g, 0, "Loxodon Warhammer");
    let zcc = g.obj(bears).zcc;
    g.objects[hammer.0 as usize].attached_to = Some((bears, zcc));
    assert!(g.keywords(bears).has(Keywords::LIFELINK) && g.power(bears) == 5);
    zap(&mut g, "Murder", bears, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), [45, 40, 40, 35]);
    let stolen = put(&mut g, 2, "Bishop's Soldier");
    g.objects[stolen.0 as usize].controller = 0;
    zap(&mut g, "Murder", stolen, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), [47, 40, 40, 33], "you gain it, not its owner");
}
