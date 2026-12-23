//! Cards push 4, core lane p910. Scripts in src/scripts/w4_c_p910.rs, engine in bolt-core's
//! game/w4c_p910.rs. Helpers copied from handoff/push4/test_helpers.rs.
//!
//! Parked:
// Flourishing Defenses: scripted by counters2
// Crawling Sensation: scripted by cond (its trigger is `W4cP910When::FirstLandsToYourGraveyardEachTurn`)
// Decree of Justice: scripted by pc14
// Wizened Mentor: [needs:token=1/1 white Zombie] ready with that token: its trigger is
//   `W4cP910When::OpponentActivates { any_permanent: true, once_each_turn: true }` (bolt-core/tests/w4c_p910.rs)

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
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.obj(x).tapped && g.def_of(x).types.land)
        .count()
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

// ---- This lane's helpers ----

fn o(x: ObjId) -> Target {
    Target::Object(x)
}

/// Declares each attacker against its seat, leaving the triggers to resolve.
fn declare(g: &mut Game, attackers: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(a, q) in attackers {
        let action = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, action);
    }
    act(g, Action::FinishAttacks);
}

/// `declare`, then every trigger resolves (`yes_or_first`).
fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    declare(g, attackers);
    run(g, yes_or_first);
}

/// Passes until seat `p` has priority, in this same step.
fn priority(g: &mut Game, p: usize) {
    let step = (g.turn, g.step);
    while g.pending != Pending::Priority(p) {
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
        act(g, Action::PassPriority);
        assert_eq!((g.turn, g.step), step, "the step ended first");
    }
}

/// Seat `p` casts a new `name` at `targets` (as offered in order), and everything resolves; every
/// other question is answered yes, or with the first legal action.
fn cast(g: &mut Game, p: usize, name: &str, targets: &[ObjId]) -> ObjId {
    let c = hand(g, p, name);
    priority(g, p);
    act(g, Action::Cast(c));
    let mut want = targets.to_vec();
    run(g, |g| {
        if let Pending::ChooseTarget(_) = g.pending {
            if let Some(i) = want.iter().position(|&x| can(g, Action::Target(o(x)))) {
                return Action::Target(o(want.remove(i)));
            }
        }
        yes_or_first(g)
    });
    c
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn hand_size(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Passes to the next step or phase, resolving anything on the stack.
fn until_step(g: &mut Game, step: Step) {
    advance(g, |g| {
        g.step == step && g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
}

#[test]
fn every_scripted_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_P910_SCRIPTED {
        supported(name);
    }
}

// ---- Attack triggers that test the attackers ----

#[test]
fn mardu_ascendancy() {
    let mut g = multi(4);
    let m = put(&mut g, 0, "Mardu Ascendancy");
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(bears, 1)]);
    // The player chooses what the Goblin attacks: seat 3 here, not the Bears' seat 1.
    let mut asked = false;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::LpPaReselectAttack { .. })) {
            asked = true;
            return Action::ChoosePlayer(3);
        }
        first(g)
    });
    assert!(asked);
    let goblins = tokens(&g, 0, "Goblin");
    assert_eq!(
        goblins.len(),
        1,
        "one nontoken attacker, and the Goblin isn't declared"
    );
    assert!(g.obj(goblins[0]).tapped);
    assert_eq!(g.defending_player(goblins[0]), 3);
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, first);
    assert_eq!((pt(&g, bears), pt(&g, goblins[0])), ((2, 5), (1, 4)));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), [40, 38, 40, 39]);
    // Tokens attacking don't trigger it.
    let mut g = game2();
    put(&mut g, 0, "Mardu Ascendancy");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(bears, 1)]);
    let goblin = tokens(&g, 0, "Goblin")[0];
    turn_of(&mut g, 5, 0);
    attack(&mut g, &[(goblin, 1)]);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 1);
}

#[test]
fn stonehoof_chieftain() {
    let mut g = game2();
    let s = put(&mut g, 0, "Stonehoof Chieftain");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Savannah Lions");
    declare(&mut g, &[(s, 1), (bears, 1)]);
    assert_eq!(g.items.len(), 1, "not for itself");
    run(&mut g, first);
    let k = Keywords::TRAMPLE.with(Keywords::INDESTRUCTIBLE);
    assert!(g.keywords(bears).has(k));
    assert!(!g.keywords(home).has(Keywords::TRAMPLE));
}

#[test]
fn raid_bombardment() {
    let mut g = multi(4);
    put(&mut g, 0, "Raid Bombardment");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let angel = put(&mut g, 0, "Serra Angel");
    attack(&mut g, &[(bears, 1), (lions, 2), (angel, 3)]);
    assert_eq!(life(&g), [40, 39, 39, 40], "power 4 doesn't count");
}

#[test]
fn raiyuu_storms_edge() {
    let mut g = game2();
    let r = put(&mut g, 0, "Raiyuu, Storm's Edge");
    attack(&mut g, &[(r, 1)]);
    assert!(!g.obj(r).tapped, "untapped");
    // An additional combat; attacking alone again only untaps it.
    advance(&mut g, |g| {
        g.step == Step::DeclareAttackers
            && matches!(g.pending, Pending::DeclareAttackers(_))
            && g.combats_this_turn == 2
    });
    attack(&mut g, &[(r, 1)]);
    assert!(!g.obj(r).tapped);
    let turn = g.turn;
    advance(&mut g, |g| g.turn > turn || g.step == Step::Main2);
    assert_eq!((g.turn, g.combats_this_turn, g.players[1].life), (turn, 2, 34));
    // Not alone, and not a Samurai or Warrior.
    let mut g = game2();
    let r = put(&mut g, 0, "Raiyuu, Storm's Edge");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(r, 1), (bears, 1)]);
    assert!(g.obj(r).tapped);
    let mut g = game2();
    put(&mut g, 0, "Raiyuu, Storm's Edge");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(bears, 1)]);
    assert!(g.obj(bears).tapped);
}

#[test]
fn selfless_samurai() {
    let mut g = game2();
    let s = put(&mut g, 0, "Selfless Samurai");
    let warrior = put(&mut g, 0, "Unburied Earthcarver");
    attack(&mut g, &[(warrior, 1)]);
    assert!(g.keywords(warrior).has(Keywords::LIFELINK));
    priority(&mut g, 0);
    act(&mut g, Action::Activate(s, 0));
    assert!(!can(&g, Action::Target(o(s))), "another creature");
    run(&mut g, pick(vec![o(warrior)]));
    assert_eq!(zone(&g, s), Zone::Graveyard);
    assert!(g.keywords(warrior).has(Keywords::INDESTRUCTIBLE));
    let mut g = game2();
    put(&mut g, 0, "Selfless Samurai");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(bears, 1)]);
    assert!(!g.keywords(bears).has(Keywords::LIFELINK));
}

#[test]
fn windreader_sphinx() {
    // Seat 2's fliers count too; "may" can be declined.
    let mut g = multi(4);
    put(&mut g, 0, "Windreader Sphinx");
    let angel = put(&mut g, 2, "Serra Angel");
    let thopter = put(&mut g, 2, "Ornithopter");
    let bears = put(&mut g, 2, "Grizzly Bears");
    turn_of(&mut g, 5, 2);
    let n = hand_size(&g, 0);
    declare(&mut g, &[(angel, 1), (thopter, 3), (bears, 0)]);
    assert_eq!(g.items.len(), 2);
    let mut asked = 0;
    run(&mut g, |_| {
        asked += 1;
        if asked == 1 {
            Action::Yes
        } else {
            Action::No
        }
    });
    assert_eq!((asked, hand_size(&g, 0)), (2, n + 1));
}

#[test]
fn gimlis_reckless_might() {
    let mut g = game2();
    put(&mut g, 0, "Gimli's Reckless Might");
    let maw = put(&mut g, 0, "Colossal Dreadmaw");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    assert!(g.keywords(bears).has(Keywords::HASTE) && !g.keywords(theirs).has(Keywords::HASTE));
    declare(&mut g, &[(maw, 1)]);
    assert_eq!(object_targets(&g), [maw], "an attacking creature you control");
    run(&mut g, pick(vec![o(maw), o(theirs)]));
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(g.obj(maw).damage, 4);
    // Total power 7: no trigger. "Up to one": the fight can be declined.
    let mut g = game2();
    put(&mut g, 0, "Gimli's Reckless Might");
    let maw = put(&mut g, 0, "Colossal Dreadmaw");
    put(&mut g, 0, "Memnite");
    put(&mut g, 1, "Serra Angel");
    declare(&mut g, &[(maw, 1)]);
    assert!(g.items.is_empty() && !matches!(g.pending, Pending::ChooseTarget(_)));
    let mut g = game2();
    put(&mut g, 0, "Gimli's Reckless Might");
    let maw = put(&mut g, 0, "Colossal Dreadmaw");
    put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    declare(&mut g, &[(maw, 1)]);
    run(&mut g, no_or_first);
    assert_eq!((zone(&g, theirs), g.obj(maw).damage), (Zone::Battlefield, 0));
}

#[test]
fn minion_of_the_mighty() {
    let mut g = multi(4);
    let m = put(&mut g, 0, "Minion of the Mighty");
    let maw = put(&mut g, 0, "Colossal Dreadmaw");
    let dragon = hand(&mut g, 0, "Shivan Dragon");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(m, 1), (maw, 1)]);
    run(&mut g, |g| match g.decision {
        Some(Decision::CreatureFromHandAttacking { .. }) => {
            assert!(!can(g, Action::Pick(bears)) && can(g, Action::No));
            Action::Pick(dragon)
        }
        Some(Decision::LpPaReselectAttack { .. }) => Action::ChoosePlayer(2),
        _ => first(g),
    });
    assert_eq!(zone(&g, dragon), Zone::Battlefield);
    assert!(g.obj(dragon).tapped);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), [40, 34, 35, 40]);
    // Total power 5 isn't enough, whatever else you control.
    let mut g = game2();
    let m = put(&mut g, 0, "Minion of the Mighty");
    let angel = put(&mut g, 0, "Serra Angel");
    put(&mut g, 0, "Colossal Dreadmaw");
    hand(&mut g, 0, "Shivan Dragon");
    declare(&mut g, &[(m, 1), (angel, 1)]);
    assert!(g.items.is_empty() && g.decision.is_none());
}

#[test]
fn battle_cry_goblin() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Battle Cry Goblin");
    let maw = put(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, first);
    assert_eq!((pt(&g, b), pt(&g, maw)), ((3, 2), (6, 6)));
    assert!(g.keywords(b).has(Keywords::HASTE) && !g.keywords(maw).has(Keywords::HASTE));
    declare(&mut g, &[(b, 1), (maw, 1)]);
    run(&mut g, |g| match g.decision {
        Some(Decision::LpPaReselectAttack { .. }) => {
            for q in 1..4 {
                assert!(can(g, Action::ChoosePlayer(q)));
            }
            Action::ChoosePlayer(3)
        }
        _ => first(g),
    });
    let t = tokens(&g, 0, "Goblin");
    assert_eq!((t.len(), g.defending_player(t[0])), (1, 3));
    let mut g = game2();
    let b = put(&mut g, 0, "Battle Cry Goblin");
    put(&mut g, 0, "Colossal Dreadmaw");
    attack(&mut g, &[(b, 1)]);
    assert!(
        tokens(&g, 0, "Goblin").is_empty(),
        "only the attackers' power counts"
    );
}

#[test]
fn linden_the_steadfast_queen() {
    let mut g = game2();
    let l = put(&mut g, 0, "Linden, the Steadfast Queen");
    let lions = put(&mut g, 0, "Savannah Lions");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(l, 1), (lions, 1), (bears, 1)]);
    assert_eq!(life(&g), [42, 40]);
}

#[test]
fn akki_battle_squad() {
    let mut g = game2();
    let a = put(&mut g, 0, "Akki Battle Squad");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    for x in [a, bears] {
        g.objects[x.0 as usize].counters = 1;
    }
    declare(&mut g, &[(a, 1), (bears, 1), (lions, 1)]);
    assert_eq!(g.items.len(), 1, "one or more: once");
    run(&mut g, first);
    let tapped = |g: &Game| [a, bears, lions].map(|x| g.obj(x).tapped);
    assert_eq!(tapped(&g), [false, false, true]);
    advance(&mut g, |g| {
        g.combats_this_turn == 2 && matches!(g.pending, Pending::DeclareAttackers(_))
    });
    attack(&mut g, &[(a, 1)]);
    assert!(g.obj(a).tapped, "only once each turn");
    let mut g = game2();
    let a = put(&mut g, 0, "Akki Battle Squad");
    attack(&mut g, &[(a, 1)]);
    assert!(g.obj(a).tapped, "not modified");
}

#[test]
fn kami_of_celebration() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kami of Celebration");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    g.objects[bears.0 as usize].counters = 1;
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    attack(&mut g, &[(bears, 1), (lions, 1)]);
    assert_eq!(zone(&g, bolt), Zone::Exile);
    assert_eq!(
        g.objects.iter().filter(|o| o.zone == Zone::Exile).count(),
        1,
        "one modified attacker"
    );
    priority(&mut g, 0);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(1), o(k)]));
    assert_eq!((g.players[1].life, counters(&g, k)), (37, 1));
    // A spell from the hand gives none.
    let mut g = game2();
    let k = put(&mut g, 0, "Kami of Celebration");
    cast(&mut g, 0, "Opt", &[]);
    assert_eq!(counters(&g, k), 0);
}

#[test]
fn tide_skimmer() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tide Skimmer");
    let angel = put(&mut g, 0, "Serra Angel");
    let thopter = put(&mut g, 0, "Ornithopter");
    let n = hand_size(&g, 0);
    attack(&mut g, &[(t, 1), (angel, 1), (thopter, 1)]);
    assert_eq!(hand_size(&g, 0), n + 1);
    let mut g = game2();
    let t = put(&mut g, 0, "Tide Skimmer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let n = hand_size(&g, 0);
    attack(&mut g, &[(t, 1), (bears, 1)]);
    assert_eq!(hand_size(&g, 0), n);
}

#[test]
fn ironsoul_enforcer() {
    let run_with = |who: &str, more: bool| {
        let mut g = game2();
        let i = put(&mut g, 0, "Ironsoul Enforcer");
        let ring = graveyard(&mut g, 0, "Sol Ring");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let a = match who {
            "it" => i,
            "commander" => {
                let c = put(&mut g, 0, "Serra Angel");
                g.commanders[0] = Some(c);
                c
            }
            _ => put(&mut g, 0, who),
        };
        let mut attackers = vec![(a, 1)];
        if more {
            attackers.push((put(&mut g, 0, "Memnite"), 1));
        }
        declare(&mut g, &attackers);
        run(&mut g, |g| {
            assert!(!can(g, Action::Target(o(bears))));
            first(g)
        });
        zone(&g, ring)
    };
    assert_eq!(run_with("it", false), Zone::Battlefield);
    assert_eq!(run_with("commander", false), Zone::Battlefield);
    assert_eq!(run_with("it", true), Zone::Graveyard);
    assert_eq!(run_with("Grizzly Bears", false), Zone::Graveyard);
}

#[test]
fn elite_scaleguard() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let maw = put(&mut g, 0, "Colossal Dreadmaw");
    let (one, two) = (put(&mut g, 1, "Serra Angel"), put(&mut g, 2, "Serra Angel"));
    cast(&mut g, 0, "Elite Scaleguard", &[]);
    assert_eq!(
        [bears, lions, maw].map(|x| counters(&g, x)),
        [0, 2, 0],
        "bolster: the least toughness"
    );
    declare(&mut g, &[(lions, 2), (bears, 1)]);
    assert_eq!(object_targets(&g), [two], "the defending player's creature");
    run(&mut g, first);
    assert!(g.obj(two).tapped && !g.obj(one).tapped);
}

#[test]
fn wand_of_orcus() {
    let mut g = game2();
    let w = put(&mut g, 0, "Wand of Orcus");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, pick(vec![o(bears)]));
    attack(&mut g, &[(bears, 1), (lions, 1)]);
    let deadly = |g: &Game| [bears, ghoul, lions].map(|x| g.keywords(x).has(Keywords::DEATHTOUCH));
    assert_eq!(deadly(&g), [true, true, false]);
    advance(&mut g, |g| g.step == Step::Main2);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 2, "that many: 2 damage");
    assert_eq!(
        (pt(&g, z[0]), g.colors_of(z[0])),
        ((2, 2), [false, false, true, false, false])
    );
    // It blocks: deathtouch again. The other blocker gives nothing.
    let theirs = put(&mut g, 1, "Colossal Dreadmaw");
    turn_of(&mut g, 6, 1); // the attackers have untapped
    assert_eq!(deadly(&g), [false; 3]);
    declare(&mut g, &[(theirs, 0)]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(
        &mut g,
        Action::Block {
            blocker: bears,
            attacker: theirs,
        },
    );
    act(&mut g, Action::FinishBlocks);
    run(&mut g, first);
    assert_eq!(deadly(&g), [true, true, false]);
}

#[test]
fn fervent_charge() {
    let mut g = game2();
    put(&mut g, 0, "Fervent Charge");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    attack(&mut g, &[(bears, 1)]);
    assert_eq!((pt(&g, bears), pt(&g, lions)), ((4, 4), (2, 1)));
}

#[test]
fn righteous_cause() {
    let mut g = multi(4);
    put(&mut g, 0, "Righteous Cause");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let lions = put(&mut g, 2, "Savannah Lions");
    turn_of(&mut g, 5, 2);
    attack(&mut g, &[(bears, 1), (lions, 3)]);
    assert_eq!(life(&g), [42, 40, 40, 40]);
}

#[test]
fn calculating_lich() {
    let mut g = multi(4);
    put(&mut g, 0, "Calculating Lich");
    let a = [0; 3].map(|_| put(&mut g, 2, "Memnite"));
    turn_of(&mut g, 5, 2);
    attack(&mut g, &[(a[0], 1), (a[1], 3), (a[2], 0)]);
    assert_eq!(
        life(&g),
        [40, 39, 40, 39],
        "each attacked opponent of the Lich's controller, not that player"
    );
}

/// `aura` enchanting seat `q`, controlled by seat `p`.
fn enchanting(g: &mut Game, p: usize, aura: &str, q: usize) -> ObjId {
    let c = put(g, p, aura);
    g.objects[c.0 as usize].enchanted_player = Some(q);
    c
}

#[test]
fn curses_on_the_attacked_player() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Curse of Predation");
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(c).enchanted_player, Some(1));
    enchanting(&mut g, 0, "Curse of the Forsaken", 1);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let lions = put(&mut g, 2, "Savannah Lions");
    turn_of(&mut g, 5, 2);
    attack(&mut g, &[(bears, 1), (lions, 3)]);
    assert_eq!((counters(&g, bears), counters(&g, lions)), (1, 0));
    assert_eq!(life(&g), [40, 40, 41, 40], "the attacker's controller gains it");
}

#[test]
fn finest_hour() {
    let mut g = game2();
    put(&mut g, 0, "Finest Hour");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(bears, 1)]);
    assert_eq!((pt(&g, bears), g.obj(bears).tapped), ((3, 3), false));
    advance(&mut g, |g| {
        g.combats_this_turn == 2 && matches!(g.pending, Pending::DeclareAttackers(_))
    });
    attack(&mut g, &[(bears, 1)]);
    assert_eq!(
        (pt(&g, bears), g.obj(bears).tapped),
        ((4, 4), true),
        "only in the first combat"
    );
    let mut g = game2();
    put(&mut g, 0, "Finest Hour");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    attack(&mut g, &[(bears, 1), (lions, 1)]);
    assert_eq!((pt(&g, bears), g.obj(bears).tapped), ((2, 2), true));
}

#[test]
fn hydra_infiltration() {
    let mut g = multi(4);
    let discard = [0; 3].map(|_| hand(&mut g, 2, "Plains"));
    let n = hand_size(&g, 2);
    let h = hand(&mut g, 0, "HYDRA Infiltration");
    cast_with(&mut g, h, pick(vec![Target::Player(2)]));
    assert_eq!((hand_size(&g, 2), discard.len()), (n - 2, 3));
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(bears, 1)]);
    run(&mut g, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), [41, 40, 40, 39]);
    let mut g = game2();
    put(&mut g, 0, "HYDRA Infiltration");
    let a = [0; 2].map(|_| put(&mut g, 0, "Memnite"));
    attack(&mut g, &[(a[0], 1), (a[1], 1)]);
    assert_eq!(life(&g), [40, 40]);
}

#[test]
fn tactical_officer() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tactical Officer");
    let maw = put(&mut g, 0, "Colossal Dreadmaw");
    declare(&mut g, &[(t, 1)]);
    // Not an intervening "if": the Dreadmaw may be gone as it resolves.
    let kill = hand(&mut g, 1, "Murder");
    priority(&mut g, 1);
    act(&mut g, Action::Cast(kill));
    run(&mut g, pick(vec![o(maw)]));
    assert_eq!(
        (zone(&g, maw), counters(&g, t), g.obj(t).tapped),
        (Zone::Graveyard, 1, false)
    );
    let mut g = game2();
    let t = put(&mut g, 0, "Tactical Officer");
    put(&mut g, 0, "Serra Angel");
    attack(&mut g, &[(t, 1)]);
    assert_eq!((counters(&g, t), g.obj(t).tapped), (0, true));
}

// ---- A player is attacked ----

#[test]
fn emberwilde_captain() {
    let mut g = multi(4);
    let c = cast(&mut g, 0, "Emberwilde Captain", &[]);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    let a = [0; 3].map(|_| put(&mut g, 2, "Memnite"));
    turn_of(&mut g, 5, 2);
    let n = hand_size(&g, 2) as i32;
    assert!(n > 0);
    declare(&mut g, &[(a[0], 0), (a[1], 0), (a[2], 1)]);
    assert_eq!(g.items.len(), 1, "once for the opponent attacking you");
    run(&mut g, first);
    assert_eq!(life(&g), [40, 40, 40 - n, 40]);
    // Not while someone else is the monarch, nor when another player is attacked.
    for (monarch, q) in [(3, 0), (0, 1)] {
        let mut g = multi(4);
        let c2 = put(&mut g, 0, "Emberwilde Captain");
        g.monarch = Some((monarch, c2));
        let a = put(&mut g, 2, "Memnite");
        turn_of(&mut g, 5, 2);
        g.monarch = Some((monarch, c2));
        declare(&mut g, &[(a, q)]);
        assert!(g.items.is_empty());
    }
    assert_eq!(zone(&g, c), Zone::Battlefield);
}

#[test]
fn archnemesis() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Archnemesis");
    act(&mut g, Action::Cast(c));
    assert!(!can(&g, Action::Target(Target::Player(0))), "enchant opponent");
    run(&mut g, pick(vec![Target::Player(1)]));
    let a = [0; 3].map(|_| put(&mut g, 0, "Memnite"));
    let n = hand_size(&g, 0);
    declare(&mut g, &[(a[0], 1), (a[1], 1), (a[2], 3)]);
    assert_eq!(g.items.len(), 1);
    run(&mut g, first);
    assert_eq!((life(&g), hand_size(&g, 0)), (vec![42, 38, 40, 40], n + 1));
    // Seat 2 attacks seat 0: the Aura may move to seat 2. Attacking seat 1 instead does nothing.
    let x = put(&mut g, 2, "Memnite");
    turn_of(&mut g, 5, 2);
    let mut other = g.clone();
    declare(&mut other, &[(x, 1)]);
    assert!(other.items.is_empty());
    let mut no = g.clone();
    declare(&mut no, &[(x, 0)]);
    run(&mut no, no_or_first);
    assert_eq!(no.obj(c).enchanted_player, Some(1));
    attack(&mut g, &[(x, 0)]);
    assert_eq!(g.obj(c).enchanted_player, Some(2));
    assert_eq!(zone(&g, c), Zone::Battlefield);
}

#[test]
fn party_dude() {
    let mut g = multi(4);
    let d = cast(&mut g, 0, "Party Dude", &[]);
    for p in 0..4 {
        assert_eq!(tokens(&g, p, "Food").len(), 1, "seat {p}");
    }
    let level = |g: &mut Game, k: usize| {
        for land in ["Forest", "Forest", "Forest", "Forest", "Forest"] {
            put(g, 0, land);
        }
        act(g, Action::Activate(d, k));
        run(g, first);
    };
    // Level 1: nothing yet.
    let n = hand_size(&g, 0);
    let ring = put(&mut g, 2, "Sol Ring");
    cast(&mut g, 0, "Naturalize", &[ring]);
    assert_eq!(hand_size(&g, 0), n);
    level(&mut g, 0);
    assert_eq!(g.class_level(d), 2);
    // Level 2: an opponent's artifact, a token too, but not your own.
    let ring = put(&mut g, 2, "Sol Ring");
    cast(&mut g, 0, "Naturalize", &[ring]);
    assert_eq!(hand_size(&g, 0), n + 1);
    let food = tokens(&g, 3, "Food")[0];
    cast(&mut g, 0, "Naturalize", &[food]);
    assert_eq!(hand_size(&g, 0), n + 2);
    let food = tokens(&g, 0, "Food")[0];
    cast(&mut g, 0, "Naturalize", &[food]);
    assert_eq!(hand_size(&g, 0), n + 2);
    // Level 3: seat 2 attacks seat 3.
    level(&mut g, 1);
    let bears = put(&mut g, 2, "Grizzly Bears");
    turn_of(&mut g, 5, 2);
    let mut me = g.clone();
    declare(&mut me, &[(bears, 0)]);
    assert!(
        me.items.is_empty() && !matches!(me.pending, Pending::ChooseTarget(_)),
        "you aren't an opponent"
    );
    declare(&mut g, &[(bears, 3)]);
    assert_eq!(object_targets(&g), [bears]);
    run(&mut g, pick(vec![o(bears)]));
    let x = hand_size(&g, 0) as i32;
    assert!(x > 0);
    assert_eq!(pt(&g, bears), (2 + x, 2 + x));
}

#[test]
fn lulu_stern_guardian() {
    let mut g = multi(4);
    let l = put(&mut g, 0, "Lulu, Stern Guardian");
    let (a, b) = (put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Savannah Lions"));
    turn_of(&mut g, 5, 2);
    declare(&mut g, &[(a, 0), (b, 1)]);
    assert_eq!(object_targets(&g), [a], "a creature attacking you");
    run(&mut g, first);
    assert_eq!((g.obj(a).stun, g.obj(b).stun), (1, 0));
    priority(&mut g, 0);
    act(&mut g, Action::Activate(l, 0));
    run(&mut g, |g| {
        if can(g, Action::Pick(a)) {
            Action::Pick(a)
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(g.obj(a).stun, 2, "proliferated");
    // Nobody attacks you: nothing.
    let mut g = multi(4);
    put(&mut g, 0, "Lulu, Stern Guardian");
    let a = put(&mut g, 2, "Grizzly Bears");
    turn_of(&mut g, 5, 2);
    declare(&mut g, &[(a, 1)]);
    assert!(g.items.is_empty() && !matches!(g.pending, Pending::ChooseTarget(_)));
}

// ---- Targets, spells and abilities ----

#[test]
fn tectonic_giant() {
    let mut g = multi(4);
    let t = put(&mut g, 0, "Tectonic Giant");
    // Seat 2's spell targets it: the ability resolves first.
    let shock = hand(&mut g, 2, "Shock");
    priority(&mut g, 2);
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(o(t)));
    assert_eq!(g.decision, Some(Decision::ChooseMode));
    act(&mut g, Action::Mode(0));
    assert_eq!(g.items.last().map(|i| i.source), Some(t), "above the spell");
    run(&mut g, first);
    assert_eq!((life(&g), g.obj(t).damage), (vec![40, 37, 37, 37], 2));
    // Your own spell doesn't trigger it.
    cast(&mut g, 0, "Giant Growth", &[t]);
    assert_eq!(life(&g), [40, 37, 37, 37]);
    // Attacking, the other mode: one of two cards, until the end of seat 0's next turn (turn 7).
    let (deep, top) = (
        g.add_card(0, cid("Lightning Bolt"), Zone::Library),
        g.add_card(0, cid("Shock"), Zone::Library),
    );
    declare(&mut g, &[(t, 1)]);
    act(&mut g, Action::Mode(1));
    run(&mut g, |g| {
        assert!(can(g, Action::Pick(deep)) && can(g, Action::Pick(top)));
        Action::Pick(deep)
    });
    assert_eq!((zone(&g, deep), zone(&g, top)), (Zone::Exile, Zone::Exile));
    priority(&mut g, 0);
    assert!(can(&g, Action::Cast(deep)) && !can(&g, Action::Cast(top)));
    turn_of(&mut g, 7, 0);
    assert!(can(&g, Action::Cast(deep)), "still, on your next turn");
    turn_of(&mut g, 8, 1);
    priority(&mut g, 0);
    assert!(!can(&g, Action::Cast(deep)));
}

#[test]
fn tectonic_giant_ignores_abilities() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tectonic Giant");
    let bomb = put(&mut g, 1, "Goblin Bombardment");
    let fodder = put(&mut g, 1, "Memnite");
    priority(&mut g, 1);
    act(&mut g, Action::ActivateWith(bomb, 0, fodder));
    act(&mut g, Action::Target(o(t)));
    assert!(g.decision.is_none(), "an ability, not a spell");
}

#[test]
fn diffusion_sliver() {
    // Seat 2 targets seat 0's other Sliver and does or doesn't pay.
    let name = "Blur Sliver";
    for pays in [false, true] {
        let mut g = game_n(4);
        put(&mut g, 0, "Diffusion Sliver");
        let x = put(&mut g, 0, name);
        let kill = hand(&mut g, 2, "Murder");
        priority(&mut g, 2);
        act(&mut g, Action::Cast(kill));
        let mut payer = None;
        run(&mut g, |g| {
            if matches!(g.decision, Some(Decision::PayOrCountered { .. })) {
                payer = Some(g.pending);
                return if pays { Action::Yes } else { Action::No };
            }
            pick(vec![o(x)])(g)
        });
        assert_eq!(payer, Some(Pending::Decide(2)));
        assert_eq!(
            zone(&g, x),
            if pays { Zone::Graveyard } else { Zone::Battlefield }
        );
        assert_eq!(zone(&g, kill), Zone::Graveyard);
    }
    // An ability too; but not your own spell, nor another creature of yours.
    let mut g = game2();
    let d = put(&mut g, 0, "Diffusion Sliver");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bomb = put(&mut g, 1, "Goblin Bombardment");
    let fodder = put(&mut g, 1, "Memnite");
    cast(&mut g, 0, "Giant Growth", &[d]);
    assert_eq!(pt(&g, d), (4, 4));
    let shock = hand(&mut g, 1, "Shock");
    priority(&mut g, 1);
    act(&mut g, Action::Cast(shock));
    run(&mut g, |g| {
        assert!(!matches!(g.decision, Some(Decision::PayOrCountered { .. })));
        pick(vec![o(bears)])(g)
    });
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    priority(&mut g, 1);
    act(&mut g, Action::ActivateWith(bomb, 0, fodder));
    let mut asked = false;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::PayOrCountered { .. })) {
            asked = true;
            return Action::No;
        }
        pick(vec![o(d)])(g)
    });
    assert_eq!((asked, g.obj(d).damage), (true, 0));
}

#[test]
fn frost_titan() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Serra Angel");
    let f = cast(&mut g, 0, "Frost Titan", &[theirs]);
    assert!(g.obj(theirs).tapped);
    let kill = hand(&mut g, 1, "Murder");
    priority(&mut g, 1);
    act(&mut g, Action::Cast(kill));
    let mut asked = false;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::PayOrCountered { .. })) {
            asked = true;
            return Action::No;
        }
        pick(vec![o(f)])(g)
    });
    assert_eq!((asked, zone(&g, f)), (true, Zone::Battlefield));
    turn_of(&mut g, 4, 1);
    assert!(
        g.obj(theirs).tapped,
        "it doesn't untap in its controller's next untap step"
    );
    turn_of(&mut g, 5, 0);
    let ring = put(&mut g, 1, "Sol Ring");
    declare(&mut g, &[(f, 1)]);
    run(&mut g, pick(vec![o(ring)]));
    assert!(g.obj(ring).tapped, "any permanent, as it attacks");
    turn_of(&mut g, 6, 1);
    assert!(!g.obj(theirs).tapped && g.obj(ring).tapped);
}

#[test]
fn fey_steed() {
    let mut g = game2();
    let f = put(&mut g, 0, "Fey Steed");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Savannah Lions");
    declare(&mut g, &[(f, 1), (bears, 1)]);
    assert_eq!(object_targets(&g), [bears], "another attacking creature");
    run(&mut g, first);
    assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
    let n = hand_size(&g, 0);
    cast(&mut g, 1, "Shock", &[home]);
    assert_eq!(hand_size(&g, 0), n + 1);
    let ring = put(&mut g, 0, "Sol Ring");
    cast(&mut g, 1, "Naturalize", &[ring]);
    assert_eq!(hand_size(&g, 0), n + 1, "a creature or planeswalker only");
    cast(&mut g, 0, "Giant Growth", &[f]);
    assert_eq!(hand_size(&g, 0), n + 1, "an opponent's only");
}

#[test]
fn patrolling_peacemaker() {
    let mut g = game_n(4);
    let p = cast(&mut g, 0, "Patrolling Peacemaker", &[]);
    assert_eq!(pt(&g, p), (2, 2));
    let grow = |g: &mut Game, by: usize, spell: &str, at: Target| {
        let c = hand(g, by, spell);
        priority(g, by);
        act(g, Action::Cast(c));
        run(g, |g| {
            if can(g, Action::Pick(p)) {
                Action::Pick(p)
            } else if g.decision.is_some() {
                no_or_first(g)
            } else {
                pick(vec![at])(g)
            }
        });
        counters(g, p)
    };
    assert_eq!(
        grow(&mut g, 2, "Lightning Bolt", Target::Player(3)),
        3,
        "seat 2 targets seat 3"
    );
    assert_eq!(
        grow(&mut g, 2, "Lightning Bolt", Target::Player(2)),
        3,
        "itself: no crime"
    );
    assert_eq!(
        grow(&mut g, 0, "Lightning Bolt", Target::Player(1)),
        3,
        "your own crime"
    );
}

#[test]
fn harsh_mentor() {
    let mut g = game_n(4);
    put(&mut g, 0, "Harsh Mentor");
    let hurt = |g: &mut Game, p: usize, name: &str, n: usize| {
        let x = put(g, p, name);
        let before = life(g);
        priority(g, p);
        act(g, Action::Activate(x, n));
        run(g, first);
        (0..4).map(|q| before[q] - g.players[q].life).collect::<Vec<_>>()
    };
    assert_eq!(hurt(&mut g, 2, "Merfolk Looter", 0), [0, 0, 2, 0]);
    assert_eq!(
        hurt(&mut g, 2, "Mind Stone", 0),
        [0, 0, 2, 0],
        "an artifact, sacrificed as a cost"
    );
    assert_eq!(hurt(&mut g, 2, "Evolving Wilds", 0), [0, 0, 2, 0]);
    assert_eq!(hurt(&mut g, 0, "Merfolk Looter", 0), [0, 0, 0, 0], "your own");
    // Mana abilities, and an enchantment's ability.
    let ring = put(&mut g, 2, "Sol Ring");
    g.manual_mana[2] = true; // TapForMana is offered
    priority(&mut g, 2);
    act(&mut g, Action::TapForMana(ring, 5));
    run(&mut g, first);
    let bomb = put(&mut g, 2, "Goblin Bombardment");
    let fodder = put(&mut g, 2, "Memnite");
    priority(&mut g, 2);
    act(&mut g, Action::ActivateWith(bomb, 0, fodder));
    run(&mut g, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), [40, 40, 34, 39]);
}

#[test]
fn isolation_cell() {
    for (name, pays, lost) in [
        ("Grizzly Bears", false, 2),
        ("Grizzly Bears", true, 0),
        ("Sol Ring", false, 0),
    ] {
        let mut g = game_n(4);
        put(&mut g, 0, "Isolation Cell");
        turn_of(&mut g, 5, 2);
        let c = hand(&mut g, 2, name);
        act(&mut g, Action::Cast(c));
        let mut asked = None;
        run(&mut g, |g| {
            asked = Some(g.pending);
            if pays {
                Action::Yes
            } else {
                Action::No
            }
        });
        assert_eq!(asked.is_some(), name != "Sol Ring");
        assert!(
            asked.is_none_or(|a| a == Pending::Decide(2)),
            "the caster decides"
        );
        assert_eq!(life(&g), [40, 40, 40 - lost, 40]);
        assert_eq!(zone(&g, c), Zone::Battlefield, "the spell isn't countered");
    }
}

#[test]
fn rug_of_smothering() {
    let mut g = game_n(4);
    put(&mut g, 0, "Rug of Smothering");
    cast(&mut g, 2, "Opt", &[]);
    assert_eq!(life(&g), [40, 40, 39, 40]);
    cast(&mut g, 2, "Opt", &[]);
    assert_eq!(life(&g), [40, 40, 37, 40], "two spells this turn");
    cast(&mut g, 0, "Opt", &[]);
    assert_eq!(life(&g), [39, 40, 37, 40], "its controller too");
}

#[test]
fn the_frightful_four() {
    let mut g = game_n(4);
    put(&mut g, 0, "The Frightful Four");
    turn_of(&mut g, 5, 2);
    cast(&mut g, 2, "Grizzly Bears", &[]);
    assert_eq!(life(&g), [40; 4]);
    cast(&mut g, 2, "Divination", &[]);
    assert_eq!(life(&g), [40, 40, 37, 40], "mana value 3");
    cast(&mut g, 2, "Opt", &[]);
    assert_eq!(life(&g), [40, 40, 37, 40], "only the first");
    cast(&mut g, 0, "Opt", &[]);
    assert_eq!(life(&g), [40, 40, 37, 40], "not yours");
}

#[test]
fn traxos_scourge_eternal() {
    let mut g = game2();
    let t = put(&mut g, 0, "Traxos, Scourge Eternal");
    let tap = |g: &mut Game| g.objects[t.0 as usize].tapped = true;
    tap(&mut g);
    turn_of(&mut g, 5, 0);
    assert!(g.obj(t).tapped, "it doesn't untap");
    cast(&mut g, 0, "Opt", &[]);
    assert!(g.obj(t).tapped);
    let m = hand(&mut g, 0, "Memnite");
    act(&mut g, Action::Cast(m));
    assert_eq!(g.items.len(), 2, "an artifact creature: once");
    run(&mut g, first);
    assert!(!g.obj(t).tapped);
    for name in ["Sol Ring", "Grizzly Bears"] {
        tap(&mut g);
        cast(&mut g, 0, name, &[]);
        assert!(!g.obj(t).tapped, "{name}");
    }
}

/// Seat 0 with `name` in play; whether its repartee triggered for each of: a spell at a creature, one at a
/// player, a creature ability's target, and an opponent's spell at a creature.
fn repartee(name: &str) {
    let mut g = game2();
    let x = put(&mut g, 0, name);
    let maw = put(&mut g, 0, "Colossal Dreadmaw");
    let triggers = |g: &mut Game, p: usize, spell: &str, at: Target| {
        let c = hand(g, p, spell);
        priority(g, p);
        act(g, Action::Cast(c));
        if can(g, Action::Target(at)) {
            act(g, Action::Target(at));
        }
        // On the stack, or asking for its target.
        let n = usize::from(
            g.items.iter().any(|i| i.source == x) || matches!(g.pending, Pending::ChooseTarget(_)),
        );
        run(g, first);
        n
    };
    if name == "Forum Necroscribe" {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    assert_eq!(triggers(&mut g, 0, "Shock", o(maw)), 1, "{name}");
    if name == "Forum Necroscribe" {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    assert_eq!(triggers(&mut g, 0, "Shock", Target::Player(1)), 0, "{name}");
    assert_eq!(triggers(&mut g, 0, "Opt", Target::Player(1)), 0, "{name}");
    assert_eq!(triggers(&mut g, 1, "Shock", o(maw)), 0, "{name}");
}

#[test]
fn repartee_needs_your_instant_or_sorcery_at_a_creature() {
    for name in [
        "Melancholic Poet",
        "Graduation Day",
        "Lecturing Scornmage",
        "Rehearsed Debater",
        "Stirring Hopesinger",
        "Snooping Page",
        "Inkling Mascot",
        "Inkshape Demonstrator",
        "Forum Necroscribe",
    ] {
        repartee(name);
    }
}

#[test]
fn melancholic_poet() {
    let mut g = game_n(4);
    let p = put(&mut g, 0, "Melancholic Poet");
    cast(&mut g, 0, "Giant Growth", &[p]);
    assert_eq!(life(&g), [41, 39, 39, 39]);
}

#[test]
fn graduation_day() {
    let mut g = game2();
    put(&mut g, 0, "Graduation Day");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Colossal Dreadmaw");
    cast(&mut g, 0, "Shock", &[theirs, bears]);
    assert_eq!((counters(&g, bears), g.obj(theirs).damage), (1, 2));
}

#[test]
fn lecturing_scornmage() {
    let mut g = game2();
    let s = put(&mut g, 0, "Lecturing Scornmage");
    cast(&mut g, 0, "Giant Growth", &[s]);
    assert_eq!((counters(&g, s), pt(&g, s)), (1, (5, 5)));
}

#[test]
fn rehearsed_debater() {
    let mut g = game2();
    let s = put(&mut g, 0, "Rehearsed Debater");
    let theirs = put(&mut g, 1, "Colossal Dreadmaw");
    cast(&mut g, 0, "Shock", &[theirs]);
    assert_eq!(pt(&g, s), (4, 4));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, s), (3, 3));
}

#[test]
fn stirring_hopesinger() {
    let mut g = game2();
    let s = put(&mut g, 0, "Stirring Hopesinger");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Colossal Dreadmaw");
    cast(&mut g, 0, "Shock", &[theirs]);
    assert_eq!([s, bears, theirs].map(|x| counters(&g, x)), [1, 1, 0]);
}

#[test]
fn snooping_page() {
    let mut g = game2();
    let s = put(&mut g, 0, "Snooping Page");
    let theirs = put(&mut g, 1, "Colossal Dreadmaw");
    assert!(!g.keywords(s).has(Keywords::UNBLOCKABLE));
    cast(&mut g, 0, "Shock", &[theirs]);
    assert!(g.keywords(s).has(Keywords::UNBLOCKABLE));
    let n = hand_size(&g, 0);
    attack(&mut g, &[(s, 1)]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!((life(&g), hand_size(&g, 0)), (vec![39, 38], n + 1));
}

#[test]
fn inkling_mascot() {
    let mut g = game2();
    let s = put(&mut g, 0, "Inkling Mascot");
    let theirs = put(&mut g, 1, "Colossal Dreadmaw");
    let top = g.add_card(0, cid("Sol Ring"), Zone::Library);
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    let mut surveils = 0;
    run(&mut g, |g| {
        if g.decision.is_none() {
            return pick(vec![o(theirs)])(g);
        }
        assert_eq!(
            g.decision,
            Some(Decision::Surveil { cards: vec![top] }),
            "your top card"
        );
        surveils += 1;
        Action::Yes
    });
    assert!(g.keywords(s).has(Keywords::FLYING));
    assert_eq!((surveils, zone(&g, top)), (1, Zone::Graveyard), "surveil 1");
}

#[test]
fn inkshape_demonstrator() {
    let mut g = game2();
    let s = put(&mut g, 0, "Inkshape Demonstrator");
    let theirs = put(&mut g, 1, "Colossal Dreadmaw");
    cast(&mut g, 0, "Shock", &[theirs]);
    assert_eq!(pt(&g, s), (4, 4));
    assert!(g.keywords(s).has(Keywords::LIFELINK));
    let kill = hand(&mut g, 1, "Murder");
    priority(&mut g, 1);
    act(&mut g, Action::Cast(kill));
    let mut ward = false;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::PayWard { .. })) {
            ward = true;
            return Action::No;
        }
        pick(vec![o(s)])(g)
    });
    assert!(ward && zone(&g, s) == Zone::Battlefield);
}

#[test]
fn forum_necroscribe() {
    let mut g = game2();
    put(&mut g, 0, "Forum Necroscribe");
    let theirs = put(&mut g, 1, "Colossal Dreadmaw");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let other = graveyard(&mut g, 1, "Savannah Lions");
    cast(&mut g, 0, "Shock", &[theirs, bears]);
    assert_eq!(
        (zone(&g, bears), zone(&g, other)),
        (Zone::Battlefield, Zone::Graveyard)
    );
    // Ward: seat 1 discards a card, or its spell is countered.
    let troll = named(&g, 0, "Forum Necroscribe")[0];
    for pays in [false, true] {
        let mut g = g.clone();
        let kill = hand(&mut g, 1, "Murder");
        let ring = hand(&mut g, 1, "Sol Ring");
        priority(&mut g, 1);
        act(&mut g, Action::Cast(kill));
        act(&mut g, Action::Target(o(troll)));
        let mut asked = 0;
        run(&mut g, |g| {
            assert_eq!(g.decision, Some(Decision::PayWardDiscard { against: kill }));
            assert_eq!(g.pending, Pending::Decide(1), "their choice");
            asked += 1;
            if pays {
                Action::Discard(ring)
            } else {
                Action::No
            }
        });
        let (g_y, field, h) = (Zone::Graveyard, Zone::Battlefield, Zone::Hand);
        let want = if pays { (g_y, g_y) } else { (field, h) };
        assert_eq!((asked, (zone(&g, troll), zone(&g, ring))), (1, want));
        assert_eq!(zone(&g, kill), Zone::Graveyard);
    }
}

#[test]
fn nev_the_practical_dean() {
    let mut g = game2();
    let n = put(&mut g, 0, "Nev, the Practical Dean");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.keywords(bears).has(Keywords::TRAMPLE));
    g.objects[bears.0 as usize].stun = 1; // any kind of counter
    assert!(g.keywords(bears).has(Keywords::TRAMPLE) && !g.keywords(n).has(Keywords::TRAMPLE));
    let x_spell = |g: &mut Game, p: usize, x: u8| {
        let c = hand(g, p, "Secure the Wastes");
        act(g, Action::CastX(c, x));
        run(g, first);
    };
    cast(&mut g, 0, "Opt", &[]);
    x_spell(&mut g, 0, 3);
    assert_eq!(counters(&g, n), 3);
    x_spell(&mut g, 0, 2);
    assert_eq!(counters(&g, n), 3, "the first each turn");
    turn_of(&mut g, 4, 1);
    x_spell(&mut g, 1, 2);
    assert_eq!(counters(&g, n), 3, "your spells");
    turn_of(&mut g, 5, 0);
    x_spell(&mut g, 0, 0);
    x_spell(&mut g, 0, 2);
    assert_eq!(counters(&g, n), 3, "X was 0 in the first");
}

#[test]
fn brass_infiniscope() {
    // Eight Plains: the first {X} spell's generic mana is paid with four of them.
    let mut g = game_with(2, 8);
    g.manual_mana[0] = true; // TapForMana is offered
    let b = put(&mut g, 0, "Brass Infiniscope");
    act(&mut g, Action::TapForMana(b, 5));
    assert_eq!(g.players[0].pool.len(), 2);
    let n = hand_size(&g, 0);
    cast(&mut g, 0, "Sol Ring", &[]);
    assert_eq!((hand_size(&g, 0), g.players[0].life), (n, 40), "no {{X}}");
    let c = hand(&mut g, 0, "Secure the Wastes");
    act(&mut g, Action::CastX(c, 5));
    run(&mut g, first);
    assert_eq!((hand_size(&g, 0), g.players[0].life), (n + 1, 42));
    let c = hand(&mut g, 0, "Secure the Wastes");
    act(&mut g, Action::CastX(c, 1));
    run(&mut g, first);
    assert_eq!(
        (hand_size(&g, 0), g.players[0].life),
        (n + 1, 42),
        "only the next one"
    );
    // Unused, it's over at end of turn; and its own mana may pay for the spell.
    let mut g = game2();
    g.manual_mana[0] = true; // TapForMana is offered
    let b = put(&mut g, 0, "Brass Infiniscope");
    act(&mut g, Action::TapForMana(b, 5));
    turn_of(&mut g, 5, 0);
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    let mut later = g.clone();
    let c = hand(&mut later, 0, "Secure the Wastes");
    let n = hand_size(&later, 0);
    later.objects[b.0 as usize].tapped = true;
    act(&mut later, Action::CastX(c, 4));
    run(&mut later, first);
    assert_eq!((hand_size(&later, 0), later.players[0].life), (n - 1, 40));
    let others: Vec<ObjId> = lands
        .into_iter()
        .filter(|&l| g.def_of(l).name != "Plains")
        .collect();
    for l in others {
        g.objects[l.0 as usize].tapped = true;
    }
    let c = hand(&mut g, 0, "Secure the Wastes");
    act(&mut g, Action::CastX(c, 6)); // five Plains and {C}{C}
    run(&mut g, first);
    assert_eq!((hand_size(&g, 0), g.players[0].life), (n, 43));
}

#[test]
fn aurora_phoenix() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Aurora Phoenix");
    cast(&mut g, 0, "Grizzly Bears", &[]);
    assert_eq!(zone(&g, a), Zone::Graveyard);
    cast(&mut g, 0, "Bloodbraid Elf", &[]);
    assert_eq!(zone(&g, a), Zone::Hand);
    // An opponent's doesn't count; its own cascade works.
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Aurora Phoenix");
    turn_of(&mut g, 4, 1);
    cast(&mut g, 1, "Bloodbraid Elf", &[]);
    assert_eq!(zone(&g, a), Zone::Graveyard);
    let mut g = game_with(2, 8);
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
    let a = hand(&mut g, 0, "Aurora Phoenix");
    act(&mut g, Action::Cast(a));
    while !matches!(g.pending, Pending::FreeCast(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(ring));
    settle(&mut g);
    assert_eq!(
        (zone(&g, ring), zone(&g, a)),
        (Zone::Battlefield, Zone::Battlefield)
    );
}

#[test]
fn endless_ranks_of_hydra() {
    let mut g = multi(4);
    let e = hand(&mut g, 0, "Endless Ranks of HYDRA");
    cast_with(&mut g, e, first);
    let v = tokens(&g, 0, "Villain");
    assert_eq!((v.len(), pt(&g, v[0])), (3, (2, 1)));
    assert!(g.keywords(v[0]).has(Keywords::MENACE));
    g.objects[v[0].0 as usize].since_turn = 0;
    let angel = put(&mut g, 0, "Serra Angel");
    g.commanders[0] = Some(angel);
    let mut no = g.clone();
    declare(&mut no, &[(angel, 1)]);
    run(&mut no, no_or_first);
    assert_eq!(zone(&no, e), Zone::Graveyard);
    let mut other = g.clone();
    attack(&mut other, &[(v[0], 1)]);
    assert_eq!(zone(&other, e), Zone::Graveyard, "not your commander");
    attack(&mut g, &[(angel, 1)]);
    assert_eq!(zone(&g, e), Zone::Hand);
    // Another player's commander.
    let mut g = multi(4);
    let e = graveyard(&mut g, 0, "Endless Ranks of HYDRA");
    let angel = put(&mut g, 2, "Serra Angel");
    g.commanders[2] = Some(angel);
    turn_of(&mut g, 5, 2);
    attack(&mut g, &[(angel, 1)]);
    assert_eq!(zone(&g, e), Zone::Graveyard);
}

// ---- Sacrifices, discards and other events ----

#[test]
fn smothering_abomination() {
    let mut g = game2();
    let a = put(&mut g, 0, "Smothering Abomination");
    assert_eq!(g.colors_of(a), [false; 5], "devoid");
    let seer = put(&mut g, 0, "Viscera Seer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let n = hand_size(&g, 0);
    let sac = |g: &mut Game, x: ObjId| {
        act(g, Action::ActivateWith(seer, 0, x));
        run(g, first);
    };
    sac(&mut g, bears);
    assert_eq!(hand_size(&g, 0), n + 1);
    // Itself, too.
    sac(&mut g, a);
    assert_eq!(hand_size(&g, 0), n + 2);
    sac(&mut g, seer);
    assert_eq!(hand_size(&g, 0), n + 2, "it's gone");
    // A creature that dies isn't sacrificed, nor is an opponent's yours; a sacrificed artifact isn't
    // a creature. Upkeep: sacrifice a creature.
    let mut g = game2();
    let a = put(&mut g, 0, "Smothering Abomination");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Viscera Seer");
    let stone = put(&mut g, 0, "Mind Stone");
    let n = hand_size(&g, 0);
    act(&mut g, Action::Activate(stone, 0));
    run(&mut g, first);
    assert_eq!(hand_size(&g, 0), n + 1, "Mind Stone's own card only");
    priority(&mut g, 1);
    act(&mut g, Action::ActivateWith(theirs, 0, theirs));
    run(&mut g, first);
    cast(&mut g, 1, "Shock", &[bears]);
    assert_eq!((zone(&g, bears), hand_size(&g, 0)), (Zone::Graveyard, n + 1));
    turn_of(&mut g, 5, 0);
    assert_eq!(zone(&g, a), Zone::Graveyard, "its only creature");
}

#[test]
fn ruthless_deathfang() {
    let mut g = game_n(4);
    put(&mut g, 0, "Ruthless Deathfang");
    let seer = put(&mut g, 0, "Viscera Seer");
    let theirs = [1, 2, 3].map(|p| [put(&mut g, p, "Grizzly Bears"), put(&mut g, p, "Memnite")]);
    act(&mut g, Action::ActivateWith(seer, 0, seer));
    let keep = theirs[1][0];
    let mut who = None;
    run(&mut g, |g| {
        if can(g, Action::Pick(keep)) {
            who = Some(g.pending);
            return Action::Pick(theirs[1][1]);
        }
        pick(vec![Target::Player(2)])(g)
    });
    assert_eq!(who, Some(Pending::Decide(2)), "their choice");
    let left = theirs.map(|t| t.map(|x| zone(&g, x) == Zone::Battlefield));
    assert_eq!(left, [[true, true], [true, false], [true, true]]);
}

#[test]
fn astrid_peth() {
    let mut g = game2();
    let a = cast(&mut g, 0, "Astrid Peth", &[]);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    // A land on top: into the hand, no counter.
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    let food = tokens(&g, 0, "Food")[0];
    act(&mut g, Action::Activate(food, 0));
    run(&mut g, first);
    assert_eq!((zone(&g, forest), counters(&g, a)), (Zone::Hand, 0));
    // A nonland: a counter, and the choice to mill it.
    turn_of(&mut g, 5, 0);
    attack(&mut g, &[(a, 1)]);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    let food = tokens(&g, 0, "Food")[0];
    let mut keep = g.clone();
    for (g, answer, to) in [
        (&mut keep, Action::No, Zone::Library),
        (&mut g, Action::Yes, Zone::Graveyard),
    ] {
        priority(g, 0);
        act(g, Action::Activate(food, 0));
        run(g, |_| answer);
        assert_eq!((zone(g, bolt), counters(g, a)), (to, 1));
    }
    // Something else sacrificed: nothing.
    let stone = put(&mut g, 0, "Mind Stone");
    act(&mut g, Action::Activate(stone, 0));
    run(&mut g, first);
    assert_eq!(counters(&g, a), 1);
}

#[test]
fn piper_wright_publick_reporter() {
    let mut g = game2();
    let p = put(&mut g, 0, "Piper Wright, Publick Reporter");
    g.objects[p.0 as usize].counters = 2;
    attack(&mut g, &[(p, 1)]);
    advance(&mut g, |g| g.step == Step::Main2);
    let clues = tokens(&g, 0, "Clue");
    assert_eq!(clues.len(), 3, "that many times");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(clues[0], 0));
    run(&mut g, pick(vec![o(bears)]));
    assert_eq!(counters(&g, bears), 1);
    let stone = put(&mut g, 0, "Mind Stone");
    act(&mut g, Action::Activate(stone, 0));
    run(&mut g, pick(vec![o(bears)]));
    assert_eq!(counters(&g, bears), 1, "a Clue only");
}

#[test]
fn baloth_prime() {
    let mut g = game2();
    let b = cast(&mut g, 0, "Baloth Prime", &[]);
    assert_eq!((g.obj(b).tapped, g.obj(b).stun), (true, 6));
    let orb = put(&mut g, 0, "Zuran Orb");
    let plains = named(&g, 0, "Plains")[0];
    act(&mut g, Action::ActivateWith(orb, 0, plains));
    run(&mut g, first);
    let beasts = tokens(&g, 0, "Beast");
    assert_eq!(
        (beasts.len(), pt(&g, beasts[0]), g.obj(beasts[0]).tapped),
        (1, (4, 4), true)
    );
    assert_eq!(
        (g.obj(b).tapped, g.obj(b).stun),
        (true, 5),
        "a stun counter is removed instead"
    );
    let life = g.players[0].life;
    let plains = named(&g, 0, "Plains")[0];
    act(&mut g, Action::ActivateWith(b, 0, plains));
    run(&mut g, first);
    assert_eq!(
        (g.players[0].life, g.obj(b).stun, tokens(&g, 0, "Beast").len()),
        (life + 2, 4, 2)
    );
    let bears = put(&mut g, 0, "Grizzly Bears");
    let seer = put(&mut g, 0, "Viscera Seer");
    act(&mut g, Action::ActivateWith(seer, 0, bears));
    run(&mut g, first);
    assert_eq!(g.obj(b).stun, 4, "a land only");
}

#[test]
fn surly_badgersaur() {
    // Merfolk Looter discards what the player picks.
    let loot = |card: &str| {
        let mut g = game2();
        let s = put(&mut g, 0, "Surly Badgersaur");
        let looter = put(&mut g, 0, "Merfolk Looter");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, card);
        act(&mut g, Action::Activate(looter, 0));
        run(&mut g, |g| {
            if can(g, Action::Discard(c)) {
                Action::Discard(c)
            } else {
                pick(vec![o(theirs)])(g)
            }
        });
        assert_eq!(zone(&g, c), Zone::Graveyard, "{card}");
        (
            counters(&g, s),
            tokens(&g, 0, "Treasure").len(),
            zone(&g, theirs) == Zone::Graveyard,
        )
    };
    assert_eq!(loot("Savannah Lions"), (1, 0, false));
    assert_eq!(loot("Forest"), (0, 1, false));
    assert_eq!(loot("Lightning Bolt"), (0, 0, true));
    assert_eq!(
        loot("Memnite"),
        (1, 0, false),
        "an artifact creature card is a creature card"
    );
}

#[test]
fn staff_of_the_storyteller() {
    let mut g = game2();
    let s = cast(&mut g, 0, "Staff of the Storyteller", &[]);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!((spirits.len(), g.obj(s).kind_counters), (1, 1));
    assert!(g.keywords(spirits[0]).has(Keywords::FLYING));
    // Several at once: one counter. A noncreature token: none. An opponent's: none.
    let goblins = hand(&mut g, 0, "Goblin Instigator");
    cast_with(&mut g, goblins, first);
    assert_eq!(g.obj(s).kind_counters, 2);
    let party = hand(&mut g, 0, "Party Dude");
    cast_with(&mut g, party, first);
    assert_eq!(g.obj(s).kind_counters, 2);
    put(&mut g, 1, "Mardu Ascendancy");
    let n = hand_size(&g, 0);
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, first);
    assert_eq!(
        (hand_size(&g, 0), g.obj(s).kind_counters, g.obj(s).tapped),
        (n + 1, 1, true)
    );
    let bears = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    attack(&mut g, &[(bears, 0)]);
    assert_eq!((tokens(&g, 1, "Goblin").len(), g.obj(s).kind_counters), (1, 1));
}

#[test]
fn staff_counts_one_batch_once() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Staff of the Storyteller");
    let e = hand(&mut g, 0, "Endless Ranks of HYDRA");
    cast_with(&mut g, e, first);
    assert_eq!((tokens(&g, 0, "Villain").len(), g.obj(s).kind_counters), (3, 1));
}

#[test]
fn ob_nixilis_captive_kingpin() {
    // Impact Tremors: 1 damage to each opponent, one event.
    let mut g = game_n(4);
    let ob = put(&mut g, 0, "Ob Nixilis, Captive Kingpin");
    put(&mut g, 0, "Impact Tremors");
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    cast(&mut g, 0, "Memnite", &[]);
    assert_eq!(life(&g), [40, 39, 39, 39]);
    assert_eq!(
        (counters(&g, ob), zone(&g, bolt)),
        (1, Zone::Exile),
        "once for them all"
    );
    assert!(can(&g, Action::Cast(bolt)));
    until_step(&mut g, Step::End);
    priority(&mut g, 0);
    assert!(!can(&g, Action::Cast(bolt)), "until your next end step");
    // 3 damage, and your own life.
    cast(&mut g, 0, "Lightning Bolt", &[]);
    let before = counters(&g, ob);
    let bombs = put(&mut g, 0, "Goblin Bombardment");
    let fodder = put(&mut g, 0, "Ornithopter");
    priority(&mut g, 0);
    act(&mut g, Action::ActivateWith(bombs, 0, fodder));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!(counters(&g, ob), before);
    assert_eq!(before, 1);
}

#[test]
fn ob_nixilis_adds_up_combat_damage() {
    // Ruling (2023-05-12): "Ob Nixilis's last ability looks at all combat damage dealt to an opponent
    // in total to determine whether it triggers. For example, if three 1/1 creatures deal combat
    // damage to an opponent, that player loses 3 life. Ob Nixilis's ability won't trigger."
    for (n, grew) in [(1, 1), (2, 0), (3, 0)] {
        let mut g = game2();
        let ob = put(&mut g, 0, "Ob Nixilis, Captive Kingpin");
        let a: Vec<(ObjId, usize)> = (0..n).map(|_| (put(&mut g, 0, "Memnite"), 1)).collect();
        attack(&mut g, &a);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!((g.players[1].life, counters(&g, ob)), (40 - n, grew));
    }
}

#[test]
fn ob_nixilis_card_exiled_on_another_turn() {
    // Exiled during seat 2's turn: playable until seat 0's next end step, not seat 2's.
    let mut g = game_n(4);
    put(&mut g, 0, "Ob Nixilis, Captive Kingpin");
    let bombs = put(&mut g, 0, "Goblin Bombardment");
    let fodder = put(&mut g, 0, "Memnite");
    turn_of(&mut g, 5, 2);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    priority(&mut g, 0);
    act(&mut g, Action::ActivateWith(bombs, 0, fodder));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(zone(&g, bolt), Zone::Exile);
    turn_of(&mut g, 7, 0);
    assert!(can(&g, Action::Cast(bolt)));
    until_step(&mut g, Step::End);
    priority(&mut g, 0);
    assert!(!can(&g, Action::Cast(bolt)));
}

#[test]
fn mobilizer_mech() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mobilizer Mech");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    let theirs = put(&mut g, 1, "Smuggler's Copter");
    let maw = put(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::ActivateWith(m, 0, maw));
    assert!(
        g.triggered.is_empty() && g.items.len() == 1,
        "as the crew ability resolves, not before"
    );
    run(&mut g, |g| {
        assert!(!can(g, Action::Target(o(m))) && !can(g, Action::Target(o(theirs))));
        pick(vec![o(copter)])(g)
    });
    assert_eq!(
        (g.types_of(m).creature, g.types_of(copter).creature),
        (true, true)
    );
    assert!(g.types_of(copter).artifact);
    assert_eq!(pt(&g, copter), (3, 3));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(copter).creature);
    // Crewing another Vehicle isn't crewing the Mech.
    let mut g = game2();
    let m = put(&mut g, 0, "Mobilizer Mech");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let crew = (0..g.def_of(copter).activated.len())
        .find(|&n| g.def_of(copter).activated[n].crew > 0)
        .unwrap();
    act(&mut g, Action::ActivateWith(copter, crew, bears));
    run(&mut g, first);
    assert_eq!(
        (g.types_of(m).creature, g.types_of(copter).creature),
        (false, true)
    );
}

#[test]
fn foe_razer_regent() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let f = hand(&mut g, 0, "Foe-Razer Regent");
    act(&mut g, Action::Cast(f));
    run(&mut g, |g| {
        if g.decision.is_some() {
            Action::Yes
        } else {
            pick(vec![o(theirs)])(g)
        }
    });
    assert_eq!((zone(&g, theirs), g.obj(f).damage), (Zone::Graveyard, 2));
    assert_eq!(counters(&g, f), 0, "not until the end step");
    until_step(&mut g, Step::End);
    assert_eq!(counters(&g, f), 2);
    turn_of(&mut g, 4, 1);
    until_step(&mut g, Step::End);
    assert_eq!(counters(&g, f), 2, "once");
    // "May": declined, nothing fights.
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let f = hand(&mut g, 0, "Foe-Razer Regent");
    act(&mut g, Action::Cast(f));
    run(&mut g, |g| {
        if g.decision.is_some() {
            Action::No
        } else {
            first(g)
        }
    });
    until_step(&mut g, Step::End);
    assert_eq!((zone(&g, theirs), counters(&g, f)), (Zone::Battlefield, 0));
}

#[test]
fn shang_chi_and_the_ten_rings() {
    let mut g = game2();
    let s = put(&mut g, 0, "Shang-Chi and the Ten Rings");
    cast(&mut g, 0, "Opt", &[]);
    assert_eq!(counters(&g, s), 1);
    g.objects[s.0 as usize].counters = 8;
    let n = hand_size(&g, 0);
    cast(&mut g, 0, "Opt", &[]);
    assert_eq!(
        (counters(&g, s), hand_size(&g, 0), g.players[0].life),
        (9, n + 1, 40)
    );
    // The tenth: five cards (and their five counters), 5 life, once.
    cast(&mut g, 0, "Opt", &[]);
    assert_eq!(
        (counters(&g, s), hand_size(&g, 0), g.players[0].life),
        (15, n + 7, 45)
    );
}

// ---- Players who left the game ----

#[test]
fn players_who_lost_are_ignored() {
    // Seat 3 loses with its Harsh Mentor in play; seat 1 has one too.
    let mut g = game_n(4);
    put(&mut g, 1, "Harsh Mentor");
    put(&mut g, 3, "Harsh Mentor");
    let looter = put(&mut g, 2, "Merfolk Looter");
    g.players[3].life = 1;
    cast(&mut g, 0, "Boltwave", &[]);
    assert!(g.players[3].lost);
    let before = g.players[2].life;
    priority(&mut g, 2);
    act(&mut g, Action::Activate(looter, 0));
    run(&mut g, first);
    assert_eq!(g.players[2].life, before - 2);
}

// ---- Added after the push 3 merge ----

/// Seat `p` casts `name` at `at`, leaving everything on the stack.
fn aim(g: &mut Game, p: usize, name: &str, at: ObjId) {
    let c = hand(g, p, name);
    priority(g, p);
    act(g, Action::Cast(c));
    act(g, Action::Target(o(at)));
}

#[test]
fn black_bolt_inhuman_king() {
    // Every seat has a Sol Ring; seat 2's spell targets him: only seat 2's may be destroyed.
    let mut g = game_n(4);
    let b = put(&mut g, 0, "Black Bolt, Inhuman King");
    let rings = [0, 1, 2, 3].map(|p| put(&mut g, p, "Sol Ring"));
    aim(&mut g, 2, "Shock", b);
    assert_eq!(g.pending, Pending::ChooseTarget(0), "his controller chooses");
    assert_eq!(object_targets(&g), [rings[2]], "that player's, and no land");
    run(&mut g, first);
    let left = rings.map(|r| zone(&g, r) == Zone::Battlefield);
    assert_eq!(left, [true, true, false, true]);
    assert_eq!(g.obj(b).damage, 2, "the spell still resolves");
    // That player has no nonland permanent now: nothing to target, whatever the others have.
    aim(&mut g, 2, "Giant Growth", b);
    assert!(!matches!(g.pending, Pending::ChooseTarget(_)));
    run(&mut g, first);
    assert_eq!(pt(&g, b), (6, 6), "an opponent's spell gives no +2/+2");
    assert_eq!(rings.map(|r| zone(&g, r) == Zone::Battlefield), left);
    // Seat 3's spell at something else.
    let bears = put(&mut g, 0, "Grizzly Bears");
    aim(&mut g, 3, "Giant Growth", bears);
    run(&mut g, first);
    assert_eq!(zone(&g, rings[3]), Zone::Battlefield);
}

#[test]
fn black_bolt_targeted_by_an_ability() {
    let mut g = game_n(4);
    let b = put(&mut g, 0, "Black Bolt, Inhuman King");
    for p in [1, 2] {
        put(&mut g, p, "Sol Ring");
    }
    let bomb = put(&mut g, 3, "Goblin Bombardment");
    let fodder = put(&mut g, 3, "Memnite");
    priority(&mut g, 3);
    act(&mut g, Action::ActivateWith(bomb, 0, fodder));
    act(&mut g, Action::Target(o(b)));
    assert_eq!(object_targets(&g), [bomb]);
    run(&mut g, first);
    assert_eq!((zone(&g, bomb), g.obj(b).damage), (Zone::Graveyard, 1));
}

#[test]
fn black_bolt_and_your_own_spells() {
    let mut g = game_n(4);
    let b = put(&mut g, 0, "Black Bolt, Inhuman King");
    let ring = put(&mut g, 2, "Sol Ring");
    cast(&mut g, 0, "Grizzly Bears", &[]);
    assert_eq!(pt(&g, b), (3, 3), "a creature spell");
    aim(&mut g, 0, "Giant Growth", b);
    assert!(!matches!(g.pending, Pending::ChooseTarget(_)), "your own spell");
    run(&mut g, first);
    assert_eq!((pt(&g, b), zone(&g, ring)), ((8, 8), Zone::Battlefield));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, b), (3, 3));
}

#[test]
fn skyboon_evangelist_supports_six() {
    for n in [6, 2] {
        let mut g = game2();
        let others: Vec<ObjId> = (0..6).map(|k| put(&mut g, k % 2, "Grizzly Bears")).collect();
        let s = hand(&mut g, 0, "Skyboon Evangelist");
        act(&mut g, Action::Cast(s));
        let mut want = others[..n].to_vec();
        run(&mut g, |g| {
            assert!(!can(g, Action::Target(o(s))), "other creatures");
            match want.pop() {
                Some(x) => Action::Target(o(x)),
                None => no_or_first(g),
            }
        });
        let got: Vec<i32> = others.iter().map(|&x| counters(&g, x)).collect();
        let expected: Vec<i32> = (0..6).map(|k| i32::from(k < n)).collect();
        assert_eq!((got, counters(&g, s)), (expected, 0));
    }
}

#[test]
fn skyboon_evangelist_attackers() {
    let mut g = multi(4);
    put(&mut g, 0, "Skyboon Evangelist");
    let jace = put(&mut g, 1, "Jace Beleren");
    g.objects[jace.0 as usize].loyalty = 3;
    let [shield, plus, none, at_you, at_jace] = [0; 5].map(|_| put(&mut g, 2, "Grizzly Bears"));
    g.objects[shield.0 as usize].shield_counters = 1;
    for x in [plus, at_you, at_jace] {
        g.objects[x.0 as usize].counters = 1;
    }
    turn_of(&mut g, 5, 2);
    // Another player's creatures count, whichever kind of counter they have.
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for (x, q) in [(shield, 1), (plus, 3), (none, 1), (at_you, 0)] {
        act(&mut g, Action::AttackPlayer(x, q));
    }
    act(&mut g, Action::AttackPlaneswalker(at_jace, jace));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, first);
    let flies = |g: &Game| [shield, plus, none, at_you, at_jace].map(|x| g.keywords(x).has(Keywords::FLYING));
    assert_eq!(flies(&g), [true, true, false, false, false]);
    turn_of(&mut g, 6, 3);
    assert_eq!(flies(&g), [false; 5], "until end of turn");
    // Your own, with a counter and without one.
    let mine = put(&mut g, 0, "Grizzly Bears");
    let plain = put(&mut g, 0, "Grizzly Bears");
    g.objects[mine.0 as usize].counters = 1;
    turn_of(&mut g, 7, 0);
    attack(&mut g, &[(mine, 2), (plain, 2)]);
    assert_eq!(
        [mine, plain].map(|x| g.keywords(x).has(Keywords::FLYING)),
        [true, false]
    );
}

/// Ob Nixilis for seat 0, in a 4-seat game on seat 1's turn 4, with seat 1's lands all tapped.
fn ob_nixilis_on_seat_1s_turn() -> (Game, ObjId) {
    let mut g = game_n(4);
    let ob = put(&mut g, 0, "Ob Nixilis, Captive Kingpin");
    turn_of(&mut g, 4, 1);
    let lands: Vec<ObjId> = g.permanents(1).filter(|&x| g.def_of(x).types.land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = true;
    }
    (g, ob)
}

#[test]
fn ob_nixilis_exactly_one_damage_paid_or_lost() {
    // Ruling (2023-05-12): "Ob Nixilis's last ability will trigger if an opponent is dealt exactly 1
    // damage, pays exactly 1 life, or loses exactly 1 life some other way."
    // Dealt 1 damage.
    let mut g = game_n(4);
    let ob = put(&mut g, 0, "Ob Nixilis, Captive Kingpin");
    let bombs = put(&mut g, 0, "Goblin Bombardment");
    let fodder = put(&mut g, 0, "Memnite");
    act(&mut g, Action::ActivateWith(bombs, 0, fodder));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!((life(&g), counters(&g, ob)), (vec![40, 39, 40, 40], 1));
    // Lost 1 life some other way.
    put(&mut g, 0, "Blood Artist");
    let fodder = put(&mut g, 0, "Memnite");
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(o(fodder)));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!((life(&g), counters(&g, ob)), (vec![41, 39, 39, 40], 2));
    // Paid 1 life.
    let (mut g, ob) = ob_nixilis_on_seat_1s_turn();
    let foothills = put(&mut g, 1, "Wooded Foothills");
    act(&mut g, Action::Activate(foothills, 0));
    run(&mut g, first);
    assert_eq!((life(&g), counters(&g, ob)), (vec![40, 39, 40, 40], 1));
}

#[test]
fn ob_nixilis_counts_each_payment_by_itself() {
    // Two lands tapped for one spell: 1 life paid, or 1 damage dealt, twice.
    for (land, spell) in [
        ("Mana Confluence", "Grizzly Bears"),
        ("Battlefield Forge", "Swiftblade Vindicator"),
    ] {
        let (mut g, ob) = ob_nixilis_on_seat_1s_turn();
        put(&mut g, 1, land);
        put(&mut g, 1, land);
        let c = hand(&mut g, 1, spell);
        cast_with(&mut g, c, first);
        assert_eq!(zone(&g, c), Zone::Battlefield);
        assert_eq!((g.players[1].life, counters(&g, ob)), (38, 2), "{land}");
    }
}

#[test]
fn ob_nixilis_with_opponents_losing_different_amounts() {
    // Our reading (no ruling covers it): seat 1 loses exactly 1, seat 2 loses 2: it triggers, once.
    for (at, grew) in [(vec![1, 2, 2], 1), (vec![1, 2, 3], 1), (vec![1, 1, 2, 2], 0)] {
        let mut g = multi(4);
        let ob = put(&mut g, 0, "Ob Nixilis, Captive Kingpin");
        let a: Vec<(ObjId, usize)> = at.iter().map(|&q| (put(&mut g, 0, "Memnite"), q)).collect();
        attack(&mut g, &a);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(counters(&g, ob), grew, "{at:?}");
    }
}

/// Heiko Yamazaki attacks (alone, unless `more`), with an artifact card in every graveyard. Returns
/// (the game, seat 0's Mind Stone).
fn heiko(more: bool) -> (Game, ObjId) {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Heiko Yamazaki, the General");
    let stone = graveyard(&mut g, 0, "Mind Stone");
    graveyard(&mut g, 0, "Lightning Bolt");
    for p in 1..4 {
        graveyard(&mut g, p, "Sol Ring");
    }
    let mut attackers = vec![(h, 1)];
    if more {
        attackers.push((put(&mut g, 0, "Grizzly Bears"), 2));
    }
    declare(&mut g, &attackers);
    (g, stone)
}

#[test]
fn heiko_yamazaki_casts_the_artifact_this_turn() {
    let (mut g, stone) = heiko(false);
    assert_eq!(object_targets(&g), [stone], "an artifact card in your graveyard");
    run(&mut g, first);
    priority(&mut g, 0);
    assert!(
        !can(&g, Action::Cast(stone)),
        "an artifact still waits for a main phase"
    );
    until_step(&mut g, Step::Main2);
    let mut later = g.clone();
    let tapped = tapped_lands(&g, 0);
    act(&mut g, Action::Cast(stone));
    assert_eq!(tapped_lands(&g, 0), tapped + 2, "its mana cost is paid");
    run(&mut g, first);
    assert_eq!(zone(&g, stone), Zone::Battlefield);
    // It goes to the graveyard, not to exile, and it's a new object there: no second cast.
    act(&mut g, Action::Activate(stone, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, stone), Zone::Graveyard);
    assert!(!can(&g, Action::Cast(stone)));
    // Not cast this turn: the permission ends with it.
    assert!(can(&later, Action::Cast(stone)));
    turn_of(&mut later, 7, 0);
    assert_eq!(zone(&later, stone), Zone::Graveyard);
    assert!(!can(&later, Action::Cast(stone)));
}

#[test]
fn heiko_yamazaki_needs_a_lone_samurai_or_warrior_of_yours() {
    let (mut g, stone) = heiko(true);
    assert!(
        g.items.is_empty() && matches!(g.pending, Pending::Priority(_)),
        "not alone"
    );
    until_step(&mut g, Step::Main2);
    assert!(!can(&g, Action::Cast(stone)));
    for (seat, name, triggers) in [
        (0, "Unburied Earthcarver", true),
        (0, "Grizzly Bears", false),
        (2, "Unburied Earthcarver", false),
    ] {
        let mut g = multi(4);
        put(&mut g, 0, "Heiko Yamazaki, the General");
        graveyard(&mut g, 0, "Mind Stone");
        let a = put(&mut g, seat, name);
        if seat == 2 {
            turn_of(&mut g, 5, 2);
        }
        declare(&mut g, &[(a, 1)]);
        assert_eq!(
            matches!(g.pending, Pending::ChooseTarget(0)),
            triggers,
            "{name} of seat {seat}"
        );
    }
}

/// Seat `p`'s Scavenging Ooze exiles `card`, above anything on the stack.
fn ooze(g: &mut Game, p: usize, card: ObjId) {
    let x = put(g, p, "Scavenging Ooze");
    priority(g, p);
    let n = g.items.len();
    act(g, Action::Activate(x, 0));
    act(g, Action::Target(o(card)));
    while g.items.len() > n {
        act(g, Action::PassPriority);
    }
    assert_eq!(zone(g, card), Zone::Exile);
}

#[test]
fn heiko_yamazaki_and_a_card_that_leaves_first() {
    // Before the ability resolves, and after.
    for before in [true, false] {
        let (mut g, stone) = heiko(false);
        act(&mut g, Action::Target(o(stone)));
        if !before {
            run(&mut g, first);
        }
        ooze(&mut g, 2, stone);
        run(&mut g, first);
        until_step(&mut g, Step::Main2);
        assert_eq!(zone(&g, stone), Zone::Exile);
        assert!(!can(&g, Action::Cast(stone)));
    }
}

/// Seat 0 casts Gaea's Blessing at seat `q` and `cards`, leaving it on the stack.
fn bless(g: &mut Game, q: usize, cards: &[ObjId]) -> ObjId {
    let b = hand(g, 0, "Gaea's Blessing");
    act(g, Action::Cast(b));
    act(g, Action::Target(Target::Player(q)));
    for &c in cards {
        act(g, Action::Target(o(c)));
    }
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::No);
    }
    assert_eq!(g.items.len(), 1);
    b
}

#[test]
fn gaeas_blessing_shuffles_one_players_cards() {
    let mut g = game_n(4);
    let cards = ["Sol Ring", "Grizzly Bears", "Shock", "Opt"].map(|n| graveyard(&mut g, 2, n));
    let mine = graveyard(&mut g, 0, "Sol Ring");
    let other = graveyard(&mut g, 1, "Sol Ring");
    let mut none = g.clone();
    let n = hand_size(&g, 0);
    let library = g.players[2].library.clone();
    let b = hand(&mut g, 0, "Gaea's Blessing");
    act(&mut g, Action::Cast(b));
    assert!(object_targets(&g).is_empty(), "the player first");
    assert!(!can(&g, Action::No), "a target player is needed");
    act(&mut g, Action::Target(Target::Player(2)));
    let mut offered = object_targets(&g);
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, cards, "that player's graveyard only");
    assert!(can(&g, Action::No), "up to three");
    act(&mut g, Action::Target(o(cards[0])));
    assert!(!can(&g, Action::Target(o(cards[0]))), "each card once");
    act(&mut g, Action::Target(o(cards[1])));
    act(&mut g, Action::Target(o(cards[2])));
    assert_eq!(g.items.len(), 1, "three at most");
    run(&mut g, first);
    let l = Zone::Library;
    assert_eq!(cards.map(|c| zone(&g, c)), [l, l, l, Zone::Graveyard]);
    assert_eq!(
        (hand_size(&g, 0), g.players[2].library.len()),
        (n + 1, library.len() + 3)
    );
    assert_eq!([mine, other].map(|c| zone(&g, c)), [Zone::Graveyard; 2]);
    assert_eq!(zone(&g, b), Zone::Graveyard, "from the stack: no trigger");
    // No cards: they still shuffle, and you draw.
    bless(&mut none, 2, &[]);
    run(&mut none, first);
    assert_eq!(cards.map(|c| zone(&none, c)), [Zone::Graveyard; 4]);
    assert_eq!(hand_size(&none, 0), n + 1);
    assert_eq!(none.players[2].library.len(), library.len());
    assert_ne!(none.players[2].library, library);
}

#[test]
fn gaeas_blessing_when_a_card_or_the_player_is_gone() {
    // One card leaves the graveyard: the other is still shuffled in.
    let mut g = game_n(4);
    let (gone, stays) = (graveyard(&mut g, 2, "Sol Ring"), graveyard(&mut g, 2, "Shock"));
    let n = hand_size(&g, 0);
    bless(&mut g, 2, &[gone, stays]);
    ooze(&mut g, 2, gone);
    run(&mut g, first);
    assert_eq!((zone(&g, gone), zone(&g, stays)), (Zone::Exile, Zone::Library));
    assert_eq!(hand_size(&g, 0), n + 1);
    // The player leaves the game: no target is legal, so nothing happens, the draw included.
    let mut g = game_n(4);
    let card = graveyard(&mut g, 2, "Sol Ring");
    let n = hand_size(&g, 0);
    let b = bless(&mut g, 2, &[card]);
    g.players[2].life = 3;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(2)));
    run(&mut g, first);
    assert!(g.has_left(2));
    assert_eq!((hand_size(&g, 0), zone(&g, b)), (n, Zone::Graveyard));
}

#[test]
fn gaeas_blessing_from_the_library() {
    // Seat 0 mills half of seat 2's library, the Blessing on top of it.
    let mut g = game_n(4);
    let old = graveyard(&mut g, 2, "Shock");
    let mine = graveyard(&mut g, 0, "Shock");
    let b = g.add_card(2, cid("Gaea's Blessing"), Zone::Library);
    let library = g.players[2].library.len();
    let t = hand(&mut g, 0, "Traumatize");
    cast_with(&mut g, t, pick(vec![Target::Player(2)]));
    assert!(
        g.players[2].graveyard.is_empty(),
        "its owner's whole graveyard, the cards milled with it too"
    );
    assert_eq!(g.players[2].library.len(), library + 1);
    assert_eq!([b, old].map(|c| zone(&g, c)), [Zone::Library; 2]);
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    // Discarded, it stays.
    let mut g = game2();
    let looter = put(&mut g, 0, "Merfolk Looter");
    let b = hand(&mut g, 0, "Gaea's Blessing");
    act(&mut g, Action::Activate(looter, 0));
    run(&mut g, |g| {
        if can(g, Action::Discard(b)) {
            Action::Discard(b)
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

#[test]
fn gaeas_blessing_with_no_legal_cards_still_shuffles() {
    // Ruling (2018-04-27): "If Gaea's Blessing has no legal target cards in a graveyard, either
    // because its targets became illegal or because you didn't choose any, the target player shuffles
    // their library." (None chosen: `gaeas_blessing_shuffles_one_players_cards`.)
    let mut g = game_n(4);
    let cards = ["Sol Ring", "Shock"].map(|n| graveyard(&mut g, 2, n));
    let kept = graveyard(&mut g, 2, "Opt");
    let n = hand_size(&g, 0);
    let library = g.players[2].library.clone();
    bless(&mut g, 2, &cards);
    for c in cards {
        ooze(&mut g, 2, c);
    }
    assert_eq!(g.players[2].library, library);
    run(&mut g, first);
    assert_eq!(cards.map(|c| zone(&g, c)), [Zone::Exile; 2]);
    assert_eq!(zone(&g, kept), Zone::Graveyard, "it wasn't a target");
    assert_eq!(g.players[2].library.len(), library.len());
    assert_ne!(g.players[2].library, library, "shuffled");
    assert_eq!(hand_size(&g, 0), n + 1);
}

#[test]
fn gaeas_blessing_with_an_illegal_player() {
    // Seat 2 gains hexproof in response: its card is still a legal target, but an illegal player does
    // nothing (CR 608.2b), so nothing is shuffled. You still draw.
    let mut g = game_n(4);
    let card = graveyard(&mut g, 2, "Sol Ring");
    let n = hand_size(&g, 0);
    let library = g.players[2].library.clone();
    bless(&mut g, 2, &[card]);
    put(&mut g, 2, "Crystal Barricade");
    run(&mut g, first);
    assert_eq!(zone(&g, card), Zone::Graveyard);
    assert_eq!(g.players[2].library, library, "not shuffled");
    assert_eq!(hand_size(&g, 0), n + 1);
}

#[test]
fn gaeas_blessing_milled_among_other_cards() {
    // Ruling (2018-04-27): "If an effect puts multiple cards from your library into your graveyard at
    // once, put all of those cards there before Gaea's Blessing shuffles your graveyard into your
    // library."
    let mut g = game_n(4);
    let [below, b, above] = ["Shock", "Gaea's Blessing", "Opt"].map(|n| g.add_card(2, cid(n), Zone::Library));
    let library = g.players[2].library.len();
    let t = hand(&mut g, 0, "Traumatize");
    act(&mut g, Action::Cast(t));
    act(&mut g, Action::Target(Target::Player(2)));
    while zone(&g, t) == Zone::Stack {
        act(&mut g, Action::PassPriority);
    }
    // The ability waits on the stack with every milled card in the graveyard.
    assert_eq!(g.items.len(), 1);
    assert_eq!([below, b, above].map(|c| zone(&g, c)), [Zone::Graveyard; 3]);
    assert_eq!(g.players[2].graveyard.len(), library / 2);
    run(&mut g, first);
    assert_eq!([below, b, above].map(|c| zone(&g, c)), [Zone::Library; 3]);
    assert!(g.players[2].graveyard.is_empty());
    assert_eq!(g.players[2].library.len(), library);
}

/// The activated abilities of `c` that can be activated now.
fn abilities(g: &Game, c: ObjId) -> Vec<Action> {
    let of_c = |a: &Action| matches!(*a, Action::Activate(x, _) if x == c);
    g.legal_actions().into_iter().filter(of_c).collect()
}

#[test]
fn ghost_ark_repair_barge() {
    let mut g = game_n(4);
    let ark = put(&mut g, 0, "Ghost Ark");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let memnite = graveyard(&mut g, 0, "Memnite");
    let thopter = graveyard(&mut g, 0, "Ornithopter");
    // Not artifact creature cards: an artifact, a creature and a Vehicle.
    let others = ["Sol Ring", "Grizzly Bears", "Smuggler's Copter"].map(|n| graveyard(&mut g, 0, n));
    assert!(abilities(&g, memnite).is_empty(), "not crewed yet");
    act(&mut g, Action::ActivateWith(ark, 0, bears));
    assert!(g.obj(bears).tapped);
    run(&mut g, first);
    assert!(g.types_of(ark).creature && g.keywords(ark).has(Keywords::FLYING));
    assert_eq!(pt(&g, ark), (3, 3));
    let late = graveyard(&mut g, 0, "Memnite");
    for c in [memnite, thopter] {
        assert_eq!(abilities(&g, c).len(), 1, "each of them");
    }
    for c in others.into_iter().chain([late]) {
        assert!(abilities(&g, c).is_empty(), "{}", g.def_of(c).name);
    }
    let tapped = tapped_lands(&g, 0);
    let a = abilities(&g, memnite)[0];
    act(&mut g, a);
    assert_eq!(tapped_lands(&g, 0), tapped + 3);
    run(&mut g, first);
    assert_eq!(zone(&g, memnite), Zone::Battlefield);
    assert!(g.keywords(memnite).has(Keywords::HASTE));
    assert_eq!(zone(&g, thopter), Zone::Graveyard);
    // The unearthed card is exiled at the next end step; the others lose unearth with the turn.
    turn_of(&mut g, 7, 0);
    assert_eq!(zone(&g, memnite), Zone::Exile);
    assert!(abilities(&g, thopter).is_empty());
}

#[test]
fn ghost_ark_crewed_on_another_turn_or_not_at_all() {
    // Crewed on seat 2's turn: unearth is only as a sorcery, and seat 2's own card gains nothing.
    let mut g = game_n(4);
    let ark = put(&mut g, 0, "Ghost Ark");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let memnite = graveyard(&mut g, 0, "Memnite");
    let theirs = graveyard(&mut g, 2, "Memnite");
    turn_of(&mut g, 5, 2);
    priority(&mut g, 0);
    act(&mut g, Action::ActivateWith(ark, 0, bears));
    run(&mut g, first);
    assert!(g.types_of(ark).creature);
    assert_eq!(g.pending, Pending::Priority(2));
    assert!(abilities(&g, theirs).is_empty());
    priority(&mut g, 0);
    assert!(abilities(&g, memnite).is_empty());
    // Crewing another Vehicle isn't crewing the Ark.
    let mut g = game_n(4);
    put(&mut g, 0, "Ghost Ark");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let memnite = graveyard(&mut g, 0, "Memnite");
    let crew = (0..g.def_of(copter).activated.len())
        .find(|&n| g.def_of(copter).activated[n].crew > 0)
        .unwrap();
    act(&mut g, Action::ActivateWith(copter, crew, bears));
    run(&mut g, first);
    assert!(g.types_of(copter).creature);
    assert!(abilities(&g, memnite).is_empty());
}

// ---- Added after the review ----

/// Seat `p` casts Murder at `c` in response, then everything resolves with `f`.
fn murder_first(g: &mut Game, p: usize, c: ObjId, f: impl FnMut(&Game) -> Action) {
    aim(g, p, "Murder", c);
    run(g, f);
    assert_ne!(zone(g, c), Zone::Battlefield);
}

/// Seat 0's Grizzly Bears attack seat 1's planeswalker, with Raid Bombardment's ability on the
/// stack. Returns (the game, the Bears, the planeswalker).
fn raid_on_a_planeswalker(n: usize) -> (Game, ObjId, ObjId) {
    let mut g = multi(n);
    put(&mut g, 0, "Raid Bombardment");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let walker = put(&mut g, 1, "Vivien Reid");
    g.objects[walker.0 as usize].loyalty = 3;
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlaneswalker(bears, walker));
    act(&mut g, Action::FinishAttacks);
    assert_eq!(g.items.len(), 1);
    (g, bears, walker)
}

#[test]
fn raid_bombardment_at_a_planeswalker_and_after_the_attacker_left() {
    for n in [2, 4] {
        // Attacking a planeswalker: the damage is dealt to it, not to its controller.
        let (mut g, bears, walker) = raid_on_a_planeswalker(n);
        let (mut dead, mut gone) = (g.clone(), g.clone());
        run(&mut g, first);
        assert_eq!((g.obj(walker).loyalty, life(&g)), (2, vec![40; n]));
        // The attacker is gone first: what it was attacking (CR 508.5, 608.2h).
        murder_first(&mut dead, 1, bears, first);
        assert_eq!((dead.obj(walker).loyalty, life(&dead)), (2, vec![40; n]));
        // The planeswalker is gone first: nothing is attacked any more.
        aim(&mut gone, 0, "Lightning Bolt", walker);
        run(&mut gone, first);
        assert_eq!((zone(&gone, walker), life(&gone)), (Zone::Graveyard, vec![40; n]));
    }
    // Attacking a player, and gone first: that player, not another one.
    let mut g = multi(4);
    put(&mut g, 0, "Raid Bombardment");
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(bears, 2)]);
    murder_first(&mut g, 1, bears, first);
    assert_eq!(life(&g), [40, 40, 39, 40]);
}

#[test]
fn curse_of_the_forsaken_and_a_stolen_attacker() {
    // Seat 2 attacks with seat 3's Bears; they die before the ability resolves.
    let mut g = multi(4);
    enchanting(&mut g, 0, "Curse of the Forsaken", 1);
    let bears = put(&mut g, 3, "Grizzly Bears");
    turn_of(&mut g, 5, 2);
    cast(&mut g, 2, "Involuntary Employment", &[bears]);
    assert_eq!(g.obj(bears).controller, 2);
    declare(&mut g, &[(bears, 1)]);
    assert_eq!(g.items.len(), 1);
    murder_first(&mut g, 1, bears, first);
    assert_eq!(life(&g), [40, 40, 41, 40], "its last controller, not its owner");
}

#[test]
fn stun_counters_are_counters_put_on_a_creature() {
    // Lulu's, with Generous Patron ("whenever you put one or more counters on a creature you don't
    // control, draw a card"), then with your Vorinclex too (twice that many).
    for (twice, stun) in [(false, 1), (true, 2)] {
        let mut g = multi(4);
        put(&mut g, 0, "Lulu, Stern Guardian");
        put(&mut g, 0, "Generous Patron");
        if twice {
            put(&mut g, 0, "Vorinclex, Monstrous Raider");
        }
        let a = put(&mut g, 2, "Grizzly Bears");
        turn_of(&mut g, 5, 2);
        let n = hand_size(&g, 0);
        attack(&mut g, &[(a, 0)]);
        assert_eq!((g.obj(a).stun, hand_size(&g, 0)), (stun, n + 1));
    }
    // Baloth Prime enters with them (CR 122.6): Danny Pink draws for the first counters each turn.
    for (twice, stun) in [(false, 6), (true, 12)] {
        let mut g = game2();
        put(&mut g, 0, "Danny Pink");
        if twice {
            put(&mut g, 0, "Vorinclex, Monstrous Raider");
        }
        let n = hand_size(&g, 0);
        let b = cast(&mut g, 0, "Baloth Prime", &[]);
        assert_eq!((g.obj(b).stun, hand_size(&g, 0)), (stun, n + 1));
    }
}

#[test]
fn astrid_peth_explores_without_milling() {
    let mut g = game2();
    let a = put(&mut g, 0, "Astrid Peth");
    let queen = put(&mut g, 0, "Mirelurk Queen"); // "whenever one or more nonland cards are milled"
    attack(&mut g, &[(a, 1)]);
    let food = tokens(&g, 0, "Food")[0];
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    let n = hand_size(&g, 0);
    priority(&mut g, 0);
    act(&mut g, Action::Activate(food, 0));
    run(&mut g, yes_or_first);
    assert_eq!((zone(&g, bolt), counters(&g, a)), (Zone::Graveyard, 1));
    assert_eq!((counters(&g, queen), hand_size(&g, 0)), (0, n), "not milled");
    assert_ne!(g.obj(bolt).milled_turn, g.turn);
    // Milling a card afterwards still counts.
    let ring = g.add_card(1, cid("Sol Ring"), Zone::Library);
    let scour = hand(&mut g, 0, "Thought Scour");
    priority(&mut g, 0);
    cast_with(&mut g, scour, pick(vec![Target::Player(1)]));
    assert_eq!((zone(&g, ring), counters(&g, queen)), (Zone::Graveyard, 1));
}

#[test]
fn archnemesis_stays_if_it_cant_enchant_the_attacker() {
    // Seat 2 has protection from each of its opponents (Absolute Virtue), or has left the game.
    for leaves in [false, true] {
        let mut g = multi(4);
        let c = enchanting(&mut g, 0, "Archnemesis", 1);
        let x = put(&mut g, 2, "Memnite");
        if !leaves {
            put(&mut g, 2, "Absolute Virtue");
        }
        turn_of(&mut g, 5, 2);
        declare(&mut g, &[(x, 0)]);
        assert_eq!(g.items.len(), 1);
        if leaves {
            g.players[2].life = 3;
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            priority(&mut g, 0);
            act(&mut g, Action::Cast(bolt));
            act(&mut g, Action::Target(Target::Player(2)));
        }
        run(&mut g, yes_or_first);
        assert_eq!(g.has_left(2), leaves);
        assert_eq!(
            (g.obj(c).enchanted_player, zone(&g, c)),
            (Some(1), Zone::Battlefield),
            "it doesn't move (CR 303.4j)"
        );
    }
}

#[test]
fn gimlis_reckless_might_checks_its_condition_again() {
    let mut g = game2();
    put(&mut g, 0, "Gimli's Reckless Might");
    let maw = put(&mut g, 0, "Colossal Dreadmaw");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    declare(&mut g, &[(maw, 1)]);
    act(&mut g, Action::Target(o(maw)));
    act(&mut g, Action::Target(o(theirs)));
    murder_first(&mut g, 1, bears, first);
    assert_eq!(
        (zone(&g, theirs), g.obj(maw).damage),
        (Zone::Battlefield, 0),
        "total power 6 as it resolves (CR 603.4)"
    );
}

#[test]
fn pack_tactics_looks_at_the_attack_as_it_was_declared() {
    // The Dreadmaw dies in response: you did attack with total power 6 or greater this combat.
    let mut g = multi(4);
    let m = put(&mut g, 0, "Minion of the Mighty");
    let maw = put(&mut g, 0, "Colossal Dreadmaw");
    let dragon = hand(&mut g, 0, "Shivan Dragon");
    declare(&mut g, &[(m, 1), (maw, 1)]);
    murder_first(&mut g, 1, maw, |g| {
        if can(g, Action::Pick(dragon)) {
            Action::Pick(dragon)
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, dragon), Zone::Battlefield);
    let mut g = multi(4);
    let b = put(&mut g, 0, "Battle Cry Goblin");
    let maw = put(&mut g, 0, "Colossal Dreadmaw");
    declare(&mut g, &[(b, 1), (maw, 1)]);
    murder_first(&mut g, 1, maw, first);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 1);
}

#[test]
fn counter_unless_they_pay_leaves_their_other_ability_alone() {
    // Two abilities of one Goblin Bombardment on the stack: the upper one targets your creature.
    // (With the lower one targeting it, the wrong one is countered: a known limit.)
    for name in ["Diffusion Sliver", "Frost Titan"] {
        let mut g = game_n(4);
        let x = put(&mut g, 0, name);
        let bombs = put(&mut g, 1, "Goblin Bombardment");
        let fodder = [0; 2].map(|_| put(&mut g, 1, "Memnite"));
        priority(&mut g, 1);
        act(&mut g, Action::ActivateWith(bombs, 0, fodder[0]));
        act(&mut g, Action::Target(Target::Player(2)));
        act(&mut g, Action::ActivateWith(bombs, 0, fodder[1]));
        act(&mut g, Action::Target(o(x)));
        let mut asked = 0;
        run(&mut g, |g| {
            assert!(matches!(g.decision, Some(Decision::PayOrCountered { .. })));
            assert_eq!(g.pending, Pending::Decide(1));
            asked += 1;
            Action::No
        });
        assert_eq!((asked, g.obj(x).damage), (1, 0), "{name}");
        assert_eq!(life(&g), [40, 40, 39, 40], "the other one resolves");
    }
}

#[test]
fn foe_razer_regent_watches_your_fighters_only() {
    // Two creatures of other players fight.
    let mut g = game_n(4);
    let f = put(&mut g, 0, "Foe-Razer Regent");
    let (a, b) = (put(&mut g, 1, "Colossal Dreadmaw"), put(&mut g, 2, "Serra Angel"));
    cast(&mut g, 0, "Clash of Titans", &[a, b]);
    assert_eq!((g.obj(a).damage, zone(&g, b)), (4, Zone::Graveyard));
    until_step(&mut g, Step::End);
    assert_eq!([f, a].map(|x| counters(&g, x)), [0, 0]);
    // Yours fights; it stays, dies, or leaves and comes back (another object, CR 400.7).
    for (spell, want) in [
        (None, (Zone::Battlefield, 2)),
        (Some("Murder"), (Zone::Graveyard, 0)),
        (Some("Cloudshift"), (Zone::Battlefield, 0)),
    ] {
        let mut g = game_n(4);
        put(&mut g, 0, "Foe-Razer Regent");
        let maw = put(&mut g, 0, "Colossal Dreadmaw");
        let theirs = put(&mut g, 1, "Serra Angel");
        cast(&mut g, 0, "Clash of Titans", &[maw, theirs]);
        assert_eq!(g.obj(maw).damage, 4);
        if let Some(spell) = spell {
            cast(&mut g, 0, spell, &[maw]);
        }
        until_step(&mut g, Step::End);
        assert_eq!((zone(&g, maw), counters(&g, maw)), want, "{spell:?}");
    }
}

#[test]
fn a_player_who_left_gets_nothing_from_each_player() {
    let mut g = game_n(4);
    g.players[3].life = 1;
    cast(&mut g, 0, "Boltwave", &[]);
    assert!(g.has_left(3));
    cast(&mut g, 0, "Party Dude", &[]);
    let foods = [0, 1, 2, 3].map(|p| tokens(&g, p, "Food").len());
    assert_eq!(foods, [1, 1, 1, 0]);
}
