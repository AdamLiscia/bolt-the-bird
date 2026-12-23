//! Push 4 core, lane SINGLES2. Scripts in src/scripts/w4_c_singles2.rs, engine in bolt-core
//! src/game/w4c_singles.rs, w4c_types2.rs and the lanes merged for them. Helpers copied from
//! tests/w4_c_types2.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::Outcome;
use bolt_core::game::MAX_SEATS;
use bolt_core::W4cSinglesAsk;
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn t(id: ObjId) -> Vec<Target> {
    vec![Target::Object(id)]
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes to the declare attackers step, then attacks each `(creature, seat)`, stopping there.
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance_to_attacks(g);
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn advance_to_attacks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// `declare`, unblocked, answering with `f`, up to Main2.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    declare(g, attacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn murder(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
}

/// To the end step of seat 0's turn, everything there resolved.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
}

// ---------------------------------------------------------------- this lane's helpers

/// A creature that came in this turn (summoning sick).
fn fresh(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].since_turn = g.turn;
    id
}

fn has(g: &Game, id: ObjId, k: Keywords) -> bool {
    g.keywords(id).has(k)
}

/// Activates `id`'s one ability that's legal now, answering with `f`, and resolves everything.
fn use_it(g: &mut Game, id: ObjId, f: impl FnMut(&Game) -> Action) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if *x == id))
        .unwrap_or_else(|| panic!("no ability of {}", g.def_of(id).name));
    act(g, a);
    run(g, f);
}

/// The cards offered by `Pick` now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn blockers_step(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// The rest of combat with no more blocks, up to Main2.
fn finish_combat(g: &mut Game) {
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn block(blocker: ObjId, attacker: ObjId) -> Action {
    Action::Block { blocker, attacker }
}

/// Four seats in one combat, nobody with lands (but `k` of each).
fn four(k: usize) -> Game {
    let mut g = game_with(4, k);
    g.multi_combat = true;
    g
}

fn ok(g: &Game) {
    g.check_invariants().unwrap_or_else(|e| panic!("{e}"));
}

// ---------------------------------------------------------------- this lane's helpers

/// Sorted, for comparing.
fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort_unstable_by_key(|x| x.0);
    v
}

/// Answers targets with `want`, "you may" with yes, anything else with the first legal action.
fn yes_and(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if can(g, Action::Yes) {
            Action::Yes
        } else {
            p(g)
        }
    }
}

/// Passes until seat `p` is asked for a target.
fn until_target(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::ChooseTarget(p));
}

/// Destroys `victim` with Murder, wherever it goes.
fn kill(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_ne!(g.obj(victim).zone, Zone::Battlefield);
}

fn disenchant(g: &mut Game, victim: ObjId) {
    let c = hand(g, 0, "Disenchant");
    cast_with(g, c, pick(t(victim)));
    assert_ne!(g.obj(victim).zone, Zone::Battlefield);
}

#[test]
fn every_lane_w4_c_singles2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_SINGLES2_SCRIPTED {
        supported(name);
    }
}

fn asked(g: &Game) -> Option<W4cSinglesAsk> {
    match g.decision {
        Some(Decision::LaneW4cSingles(ask)) => Some(ask),
        _ => None,
    }
}

/// Passes until lane singles asks something.
fn until_asked(g: &mut Game) -> W4cSinglesAsk {
    advance(g, |g| asked(g).is_some());
    asked(g).unwrap()
}

const WHITE: [bool; 5] = [true, false, false, false, false];
const GREEN: [bool; 5] = [false, false, false, false, true];

// ---------------------------------------------------------------- Phenomenon Investigators

/// Casts Phenomenon Investigators, choosing Believe (0) or Doubt (1).
fn investigate(g: &mut Game, mode: u8) -> ObjId {
    let card = hand(g, 0, "Phenomenon Investigators");
    cast_with(g, card, |g| match g.decision {
        Some(Decision::ChooseEnterMode { .. }) => Action::Mode(mode),
        _ => first(g),
    });
    assert_eq!(g.obj(card).zone, Zone::Battlefield);
    card
}

#[test]
fn phenomenon_investigators_believe() {
    let mut g = four(12);
    let detective = investigate(&mut g, 0);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    kill(&mut g, theirs);
    assert!(tokens(&g, 0, "Horror").is_empty(), "not one you control");
    kill(&mut g, mine);
    let horror = tokens(&g, 0, "Horror");
    assert_eq!(horror.len(), 1);
    assert_eq!(pt(&g, horror[0]), (2, 2));
    assert_eq!(g.colors_of(horror[0]), [false, false, true, false, false]);
    assert!(g.types_of(horror[0]).enchantment && g.types_of(horror[0]).creature);
    kill(&mut g, horror[0]);
    assert!(tokens(&g, 0, "Horror").is_empty(), "a token");
    kill(&mut g, detective);
    assert_eq!(tokens(&g, 0, "Horror").len(), 1, "itself");
    ok(&g);
}

#[test]
fn phenomenon_investigators_doubt() {
    let mut g = four(12);
    let detective = investigate(&mut g, 1);
    let bears = put(&mut g, 0, "Grizzly Bears");
    kill(&mut g, bears);
    assert!(tokens(&g, 0, "Horror").is_empty(), "that's Believe");
    // Seat 2 has taken a Sol Ring of yours, and you one of theirs.
    let mine = put(&mut g, 0, "Sol Ring");
    g.objects[mine.0 as usize].controller = 2;
    let theirs = put(&mut g, 2, "Sol Ring");
    g.objects[theirs.0 as usize].controller = 0;
    let n = hand_len(&g, 0);
    assert_eq!(until_asked(&mut g), W4cSinglesAsk::ReturnOwned);
    assert_eq!(g.pending, Pending::Decide(0));
    assert_eq!(sorted(picks(&g)), sorted(vec![detective, mine]));
    let mut h = g.clone();
    act(&mut h, Action::No);
    settle(&mut h);
    assert_eq!(hand_len(&h, 0), n, "no card without returning one");
    act(&mut g, Action::Pick(mine));
    settle(&mut g);
    assert_eq!(g.obj(mine).zone, Zone::Hand);
    assert_eq!(hand_len(&g, 0), n + 2);
    ok(&g);
}

// ---------------------------------------------------------------- Promise of Aclazotz

#[test]
fn promise_of_aclazotz_makes_a_demon_then_populates() {
    let mut g = four(12);
    let elves = put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 1, "Llanowar Elves");
    let card = hand(&mut g, 0, "Promise of Aclazotz // Foul Rebirth");
    act(&mut g, Action::CastOmen(card));
    assert_eq!(
        until_asked(&mut g),
        W4cSinglesAsk::SacrificeNonDemon { may: false }
    );
    assert_eq!(picks(&g), vec![elves]);
    assert!(!can(&g, Action::No), "it isn't a \"may\"");
    act(&mut g, Action::Pick(elves));
    settle(&mut g);
    assert_eq!(g.obj(elves).zone, Zone::Graveyard);
    let demon = tokens(&g, 0, "Vampire Demon");
    assert_eq!(demon.len(), 1);
    assert_eq!(pt(&g, demon[0]), (4, 3));
    assert!(has(&g, demon[0], Keywords::FLYING));
    assert_eq!(g.colors_of(demon[0]), [true, false, true, false, false]);
    // On an Adventure: the enchantment is cast from exile.
    assert_eq!(g.obj(card).zone, Zone::Exile);
    cast_with(&mut g, card, first);
    assert_eq!(g.obj(card).zone, Zone::Battlefield);
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(
        until_asked(&mut g),
        W4cSinglesAsk::SacrificeNonDemon { may: true }
    );
    assert_eq!(g.step, Step::End);
    assert_eq!(picks(&g), vec![bears], "not the Demon");
    let mut h = g.clone();
    act(&mut h, Action::No);
    settle(&mut h);
    assert_eq!(tokens(&h, 0, "Vampire Demon").len(), 1);
    act(&mut g, Action::Pick(bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    let demons = tokens(&g, 0, "Vampire Demon");
    assert_eq!(demons.len(), 2);
    assert!(demons.iter().all(|&d| pt(&g, d) == (4, 3)));
    ok(&g);
}

#[test]
fn foul_rebirth_without_a_creature_makes_nothing() {
    let mut g = four(5);
    put(&mut g, 1, "Grizzly Bears");
    let card = hand(&mut g, 0, "Promise of Aclazotz // Foul Rebirth");
    act(&mut g, Action::CastOmen(card));
    settle(&mut g);
    assert!(tokens(&g, 0, "Vampire Demon").is_empty());
    assert_eq!(g.obj(card).zone, Zone::Exile);
}

// ---------------------------------------------------------------- Liberated Livestock

#[test]
fn liberated_livestock_makes_three_tokens_and_enchants_them() {
    let mut g = four(5);
    let stock = put(&mut g, 0, "Liberated Livestock");
    let rancor = hand(&mut g, 0, "Rancor");
    let armor = graveyard(&mut g, 0, "Ethereal Armor");
    hand(&mut g, 0, "Wild Growth"); // enchants a land only
    graveyard(&mut g, 1, "Rancor");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(stock)));
    let mut seen = Vec::new();
    for (k, answer) in [Action::Pick(rancor), Action::No, Action::Pick(armor)]
        .into_iter()
        .enumerate()
    {
        let W4cSinglesAsk::AuraFor { token, .. } = until_asked(&mut g) else {
            panic!("{:?}", g.decision);
        };
        let name = ["Cat", "Bird", "Ox"][k];
        assert_eq!(g.def_of(token).name, name);
        let all: Vec<usize> = ["Cat", "Bird", "Ox"]
            .iter()
            .map(|n| tokens(&g, 0, n).len())
            .collect();
        assert_eq!(all, vec![1, 1, 1], "every token before the first Aura");
        let want = if k == 0 { vec![rancor, armor] } else { vec![armor] };
        assert_eq!(sorted(picks(&g)), sorted(want));
        seen.push(token);
        act(&mut g, answer);
    }
    settle(&mut g);
    let (cat, bird, ox) = (seen[0], seen[1], seen[2]);
    assert_eq!(g.obj(rancor).attached_to.map(|a| a.0), Some(cat));
    assert_eq!(g.obj(armor).attached_to.map(|a| a.0), Some(ox));
    assert_eq!(pt(&g, cat), (3, 1));
    assert!(has(&g, cat, Keywords::LIFELINK) && has(&g, cat, Keywords::TRAMPLE));
    assert_eq!(pt(&g, bird), (1, 1));
    assert!(has(&g, bird, Keywords::FLYING));
    assert_eq!(pt(&g, ox), (4, 6), "Ethereal Armor counts itself and Rancor");
    assert!(seen.iter().all(|&x| g.colors_of(x) == WHITE));
    ok(&g);
}

#[test]
fn liberated_livestock_asks_for_tokens_a_doubling_season_adds() {
    let mut g = four(5);
    put(&mut g, 0, "Doubling Season");
    let stock = put(&mut g, 0, "Liberated Livestock");
    hand(&mut g, 0, "Rancor");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(stock)));
    for _ in 0..6 {
        until_asked(&mut g);
        act(&mut g, Action::No);
    }
    settle(&mut g);
    assert_eq!(asked(&g), None);
    assert_eq!(tokens(&g, 0, "Ox").len(), 2);
}

// ---------------------------------------------------------------- Aether Refinery

#[test]
fn aether_refinery_doubles_energy_and_refines_it() {
    let mut g = four(5);
    let refinery = put(&mut g, 0, "Aether Refinery");
    g.players[0].energy = 3;
    act(&mut g, Action::Activate(refinery, 0));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::LpPbAsk { .. })));
    assert_eq!(g.players[0].energy, 5, "one {{E}}, doubled");
    let mut h = g.clone();
    act(&mut h, Action::No);
    settle(&mut h);
    assert_eq!(h.players[0].energy, 5);
    assert!(tokens(&h, 0, "Aetherborn").is_empty());
    act(&mut g, Action::Mode(4));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 1);
    let made = tokens(&g, 0, "Aetherborn");
    assert_eq!(made.len(), 1);
    assert_eq!(pt(&g, made[0]), (4, 4));
    assert_eq!(g.colors_of(made[0]), [false, false, true, false, false]);
    ok(&g);
}

/// Casts Contentious Plan, proliferating for each player that can be chosen.
fn proliferate_players(g: &mut Game) {
    let plan = hand(g, 0, "Contentious Plan");
    cast_with(g, plan, |g| {
        let l = g.legal_actions();
        let player = l.iter().copied().find(|a| matches!(a, Action::Mode(_)));
        match g.decision {
            Some(Decision::Proliferate { .. }) => player.unwrap_or(Action::Yes),
            _ => l[0],
        }
    });
}

#[test]
fn energy_from_proliferating_and_doubling_is_doubled_too() {
    for (refineries, want) in [(0, 4), (1, 5), (2, 7)] {
        let mut g = four(5);
        for _ in 0..refineries {
            put(&mut g, 0, "Aether Refinery");
        }
        g.players[0].energy = 3;
        g.players[2].energy = 3;
        proliferate_players(&mut g);
        assert_eq!(g.players[0].energy, want, "{refineries}");
        assert_eq!(g.players[2].energy, 4, "someone else's");
    }
    for (refineries, want) in [(0, 6), (1, 9)] {
        let mut g = four(5);
        for _ in 0..refineries {
            put(&mut g, 0, "Aether Refinery");
        }
        let amplifier = put(&mut g, 0, "Aetheric Amplifier");
        g.players[0].energy = 3;
        act(&mut g, Action::Activate(amplifier, 1));
        settle(&mut g);
        assert_eq!(g.players[0].energy, want, "{refineries}");
    }
}

// ---------------------------------------------------------------- The Master, Transcendent

#[test]
fn the_master_gives_rad_counters() {
    let mut g = four(5);
    let master = hand(&mut g, 0, "The Master, Transcendent");
    cast_with(&mut g, master, pick(vec![Target::Player(2)]));
    let rad: Vec<i32> = (0..4).map(|p| g.t8.rad[p].0).collect();
    assert_eq!(rad, vec![0, 0, 2, 0]);
    // They mill that many on their own turn; lands leave the counters.
    turn_of(&mut g, 6, 3);
    let milled: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    assert_eq!(milled, vec![0, 0, 2, 0]);
    assert_eq!(g.t8.rad[2].0, 2);
}

#[test]
fn the_master_takes_a_creature_card_milled_this_turn() {
    let mut g = four(5);
    let master = put(&mut g, 0, "The Master, Transcendent");
    graveyard(&mut g, 1, "Grizzly Bears"); // not milled
    let angel = top(&mut g, 0, "Serra Angel");
    let entomb = hand(&mut g, 0, "Entomb");
    cast_with(&mut g, entomb, |g| {
        if can(g, Action::Pick(angel)) {
            Action::Pick(angel)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert!(
        !can(&g, Action::Activate(master, 0)),
        "from the library, but not milled"
    );
    let goyf = top(&mut g, 1, "Tarmogoyf");
    let rancor = top(&mut g, 1, "Rancor");
    let scour = hand(&mut g, 0, "Thought Scour");
    cast_with(&mut g, scour, pick(vec![Target::Player(1)]));
    assert_eq!(
        (g.obj(goyf).zone, g.obj(rancor).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
    act(&mut g, Action::Activate(master, 0));
    if g.pending == Pending::ChooseTarget(0) {
        assert_eq!(object_targets(&g), vec![goyf]);
    }
    settle(&mut g);
    assert_eq!(g.obj(goyf).zone, Zone::Battlefield);
    assert_eq!((g.obj(goyf).controller, g.obj(goyf).owner), (0, 1));
    assert_eq!(pt(&g, goyf), (3, 3), "over its own */1+*");
    assert_eq!(g.colors_of(goyf), GREEN);
    assert!(g.has_subtype(goyf, "Mutant") && !g.has_subtype(goyf, "Lhurgoyf"));
    g.objects[goyf.0 as usize].counters = 1;
    assert_eq!(pt(&g, goyf), (4, 4));
    ok(&g);
    // It stays so, and nothing milled an earlier turn can be taken.
    let late = top(&mut g, 1, "Serra Angel");
    let scour = hand(&mut g, 0, "Thought Scour");
    cast_with(&mut g, scour, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(late).zone, Zone::Graveyard);
    turn_of(&mut g, 7, 0);
    assert_eq!(pt(&g, goyf), (4, 4));
    assert!(!g.obj(master).tapped);
    assert!(!can(&g, Action::Activate(master, 0)));
}

// ---------------------------------------------------------------- Saint Traft and Rem Karolus

/// Casts Scatter the Seeds, tapping `with` for its convoke and lands for the rest.
fn convoke_seeds(g: &mut Game, with: ObjId) {
    let seeds = hand(g, 0, "Scatter the Seeds");
    act(g, Action::Cast(seeds));
    let mut guard = 0;
    while matches!(g.decision, Some(Decision::W3cPConvoke { .. })) {
        guard += 1;
        assert!(guard < 20, "still convoking");
        let a = if can(g, Action::Pick(with)) {
            Action::Pick(with)
        } else if can(g, Action::Yes) {
            Action::Yes
        } else {
            first(g)
        };
        act(g, a);
    }
}

#[test]
fn saint_traft_and_rem_karolus_tap_and_untap() {
    let mut g = four(12);
    let pair = put(&mut g, 0, "Saint Traft and Rem Karolus");
    let count = |g: &Game| ["Human", "Spirit", "Angel"].map(|n| tokens(g, 0, n).len());
    for want in [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 1, 1]] {
        convoke_seeds(&mut g, pair);
        assert!(g.obj(pair).tapped, "it helped cast the spell");
        settle(&mut g);
        assert!(!g.obj(pair).tapped, "a spell that has convoke");
        assert_eq!(count(&g), want);
    }
    let human = tokens(&g, 0, "Human")[0];
    let spirit = tokens(&g, 0, "Spirit")[0];
    let angel = tokens(&g, 0, "Angel")[0];
    assert_eq!(
        [human, spirit, angel].map(|x| pt(&g, x)),
        [(1, 1), (1, 1), (4, 4)]
    );
    assert_eq!(g.colors_of(human), [false, false, false, true, false]);
    assert_eq!(g.colors_of(spirit), [false, true, false, false, false]);
    assert_eq!(g.colors_of(angel), WHITE);
    assert!(!has(&g, human, Keywords::FLYING));
    assert!(has(&g, spirit, Keywords::FLYING) && has(&g, angel, Keywords::FLYING));
    // Any other spell leaves it tapped. Attacking taps it too, on a new turn for the first time.
    turn_of(&mut g, 7, 0);
    declare(&mut g, &[(pair, 2)]);
    settle(&mut g);
    assert_eq!(count(&g), [2, 1, 1]);
    finish_combat(&mut g);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert!(g.obj(pair).tapped);
    ok(&g);
}

// ---------------------------------------------------------------- The Eternal Wanderer

/// Four seats and seat 0's The Eternal Wanderer with five loyalty.
fn wanderer() -> (Game, ObjId) {
    let mut g = four(5);
    let w = put(&mut g, 0, "The Eternal Wanderer");
    g.objects[w.0 as usize].loyalty = 5;
    (g, w)
}

#[test]
fn the_eternal_wanderer_exiles_until_that_players_end_step() {
    let (mut g, w) = wanderer();
    let ring = put(&mut g, 1, "Sol Ring");
    let enchantment = put(&mut g, 1, "Doubling Season");
    act(&mut g, Action::Loyalty(w, 0));
    assert!(can(&g, Action::No), "up to one");
    assert!(object_targets(&g).contains(&ring) && !object_targets(&g).contains(&enchantment));
    run(&mut g, pick(t(ring)));
    assert_eq!(g.obj(w).loyalty, 6);
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(ring).zone, Zone::Exile, "not at your end step");
    turn_of(&mut g, 5, 2);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert_eq!(g.obj(ring).controller, 1);
}

#[test]
fn the_eternal_wanderer_makes_a_samurai_and_limits_attackers() {
    let (mut g, w) = wanderer();
    act(&mut g, Action::Loyalty(w, 1));
    settle(&mut g);
    assert_eq!(g.obj(w).loyalty, 5);
    let samurai = tokens(&g, 0, "Samurai");
    assert_eq!(samurai.len(), 1);
    assert_eq!(pt(&g, samurai[0]), (2, 2));
    assert!(has(&g, samurai[0], Keywords::DOUBLE_STRIKE));
    assert_eq!(g.colors_of(samurai[0]), WHITE);
    let bears = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears")];
    turn_of(&mut g, 4, 1);
    advance_to_attacks(&mut g);
    act(&mut g, Action::AttackPlaneswalker(bears[0], w));
    assert!(!can(&g, Action::AttackPlaneswalker(bears[1], w)));
    assert!(can(&g, Action::AttackPlayer(bears[1], 0)), "but you");
}

#[test]
fn the_eternal_wanderer_keeps_one_creature_of_each_player() {
    let (mut g, w) = wanderer();
    let mine = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Serra Angel")];
    let theirs = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel")];
    let only = put(&mut g, 2, "Grizzly Bears");
    let ring = put(&mut g, 3, "Sol Ring");
    act(&mut g, Action::Loyalty(w, 2));
    for (pair, keep) in [(mine, mine[1]), (theirs, theirs[0])] {
        advance(&mut g, |g| matches!(g.decision, Some(Decision::W4cP3Keep { .. })));
        assert_eq!(g.pending, Pending::Decide(0), "you choose for each player");
        assert_eq!(sorted(picks(&g)), sorted(pair.to_vec()));
        assert!(!can(&g, Action::No));
        act(&mut g, Action::Pick(keep));
    }
    settle(&mut g);
    assert_eq!(g.obj(w).loyalty, 1);
    for x in [mine[1], theirs[0], only, ring, w] {
        assert_eq!(g.obj(x).zone, Zone::Battlefield);
    }
    for x in [mine[0], theirs[1]] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    ok(&g);
}
