//! Cards push 4 core, lane P3: choices by each player or an opponent (bolt-core game/w4c_p3.rs).
//! Scripts in src/scripts/w4_c_p3.rs.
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

// Cards of this lane not scripted:
// Risk Factor: [needs:zone-cast] jump-start (its "may have it deal 4 damage, else you draw three" is W4cP3Effect::Offer)

/// One question: the seat asked, the decision's name and what it offered.
struct Ask {
    seat: usize,
    kind: String,
    legal: Vec<Action>,
}

fn kind_now(g: &Game) -> String {
    let s = format!("{:?}", g.decision.as_ref().expect("a decision"));
    s.split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap()
        .to_string()
}

/// Resolves everything, each seat's `answers` being used in order where legal (else the first legal
/// action). All of them must get used, targets too: the engine asks even for a lone legal target, so
/// an answer never asked for means it chose for a player. A target choice with more than one answer
/// ("none" of an "up to" included) must be listed. Stops at a free-cast window. Returns what was asked.
fn answer(g: &mut Game, answers: &[(usize, Action)]) -> Vec<Ask> {
    let mut left = answers.to_vec();
    let mut log = Vec::new();
    let mut guard = 0;
    loop {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let seat = match g.pending {
            Pending::ChooseTarget(p) | Pending::Decide(p) | Pending::Divide(p) => p,
            Pending::FreeCast(_) => break,
            _ if g.items.is_empty() && g.triggered.is_empty() => break,
            _ => {
                act(g, Action::PassPriority);
                continue;
            }
        };
        let legal = g.legal_actions();
        let i = left.iter().position(|(p, a)| *p == seat && legal.contains(a));
        assert!(
            i.is_some() || legal.len() == 1 || !matches!(g.pending, Pending::ChooseTarget(_)),
            "seat {seat} chooses a target the test doesn't name: {legal:?}"
        );
        let a = i.map_or(legal[0], |i| left.remove(i).1);
        if matches!(g.pending, Pending::Decide(_)) {
            let kind = kind_now(g);
            log.push(Ask { seat, kind, legal });
        }
        act(g, a);
    }
    assert!(left.is_empty(), "answers never asked for: {left:?}");
    log
}

fn seats_asked(log: &[Ask], kind: &str) -> Vec<usize> {
    log.iter().filter(|a| a.kind == kind).map(|a| a.seat).collect()
}

fn offered(log: &[Ask], seat: usize) -> Vec<ObjId> {
    let a = log.iter().find(|a| a.seat == seat).expect("asked");
    let ids = a.legal.iter().filter_map(|x| match x {
        Action::Pick(c) => Some(*c),
        _ => None,
    });
    ids.collect()
}

fn cast(g: &mut Game, name: &str, answers: &[(usize, Action)]) -> Vec<Ask> {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    answer(g, answers)
}

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn here(g: &Game, c: ObjId) -> bool {
    g.obj(c).zone == Zone::Battlefield
}

fn dead(g: &Game, c: ObjId) -> bool {
    g.obj(c).zone == Zone::Graveyard
}

fn at(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn on_card(c: ObjId) -> Action {
    Action::Target(Target::Object(c))
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

/// Untaps what seat `p` controls (mana payments may have tapped any of it).
fn untap_all(g: &mut Game, p: usize) {
    let all: Vec<ObjId> = g.permanents(p).collect();
    for c in all {
        g.objects[c.0 as usize].tapped = false;
    }
}

/// Seat `q`'s upkeep, its triggers waiting.
fn upkeep(g: &mut Game, turn: u32, q: usize) {
    g.start_turn(turn, q);
    assert_eq!((g.active, g.step), (q, Step::Upkeep));
}

/// Plays on to the end step of `turn`, its triggers waiting (or to the stop there if none).
fn end_step(g: &mut Game, turn: u32) {
    advance(g, |g| g.turn == turn && g.step == Step::End);
}

/// Seat 0 declares `c` attacking seat `q`, the attack triggers waiting.
fn attack(g: &mut Game, c: ObjId, q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    if g.multi_combat {
        act(g, Action::AttackPlayer(c, q));
    } else {
        act(g, Action::Attack(c));
    }
    act(g, Action::FinishAttacks);
}

use Action::{ChoosePlayer, Mode, No, Pick, Yes};

#[test]
fn every_lane_w4_c_p3_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_P3_SCRIPTED {
        supported(name);
    }
    assert_eq!(bolt_cards::scripts::W4_C_P3_SCRIPTED.len(), 44);
}

// ---- "May have ...; if they don't, ..." ----

// Only one seat chooses each time it resolves (printed so): different seats, one after another.
#[test]
fn combustible_gearhulk_target_opponent_lets_you_draw_or_takes_the_milled_mana_value() {
    let mut g = multi(4);
    for _ in 0..3 {
        top(&mut g, 0, "Serra Angel");
    }
    let log = cast(&mut g, "Combustible Gearhulk", &[(0, at(2)), (2, No)]);
    assert_eq!(seats_asked(&log, "W4cP3Offer"), [2]);
    assert_eq!(life(&g), [40, 40, 25, 40]);
    // Another opponent accepts: the draws, no damage.
    let (before, yard) = (hands(&g)[0], g.players[0].graveyard.len());
    g.start_turn(7, 0);
    turn_of(&mut g, 7, 0);
    let before = before + 1; // the turn's draw
    cast(&mut g, "Combustible Gearhulk", &[(0, at(1)), (1, Yes)]);
    assert_eq!(hands(&g)[0], before + 3);
    assert_eq!(
        (life(&g), g.players[0].graveyard.len()),
        (vec![40, 40, 25, 40], yard)
    );
    // Two players: the only opponent, and lands count for nothing.
    let mut g = game2();
    cast(&mut g, "Combustible Gearhulk", &[(1, No)]);
    assert_eq!((life(&g), g.players[0].graveyard.len()), (vec![40, 40], 3));
}

// Only one seat chooses each time it resolves (printed so).
#[test]
fn terrapact_intimidator_landers_or_counters() {
    let mut g = multi(4);
    cast(&mut g, "Terrapact Intimidator", &[(0, at(3)), (3, Yes)]);
    assert_eq!(tokens(&g, 0, "Lander").len(), 2);
    let t = named(&g, 0, "Terrapact Intimidator")[0];
    assert_eq!(g.obj(t).counters, 0);
    let mut g = game2();
    let log = cast(&mut g, "Terrapact Intimidator", &[(1, No)]);
    assert_eq!(seats_asked(&log, "W4cP3Offer"), [1]);
    let t = named(&g, 0, "Terrapact Intimidator")[0];
    assert_eq!((g.obj(t).counters, tokens(&g, 0, "Lander").len()), (2, 0));
}

/// A small card pool of its own: `names` with their CMD definitions, Terrapact Intimidator scripted
/// afresh for this pool's token numbers, then the tokens.
fn small_pool(names: &[&str]) -> Vec<bolt_core::CardDef> {
    let cmd = set("CMD").unwrap();
    let mut defs: Vec<_> = names.iter().map(|n| cmd.defs[cid(n)].clone()).collect();
    let at = bolt_cards::scripts::Tokens::starting_at(defs.len());
    for d in defs.iter_mut().filter(|d| d.name == "Terrapact Intimidator") {
        d.triggers.clear(); // the script's only change to the definition
        let script = bolt_cards::scripts::script(&d.name).unwrap();
        (script.build)(d, &at);
        assert_eq!(d.triggers.len(), 1);
    }
    defs.extend(bolt_cards::scripts::token_defs());
    defs
}

// Two pools number their tokens differently; each one's Terrapact Intimidator makes its own Landers.
#[test]
fn terrapact_intimidator_makes_landers_in_two_pools_with_different_token_numbers() {
    let number = |defs: &[bolt_core::CardDef], name: &str| defs.iter().position(|d| d.name == name).unwrap();
    let first_pool = set("CMD").unwrap().defs.clone();
    let second_pool = std::sync::Arc::new(small_pool(&[
        "Plains",
        "Mountain",
        "Bello, Bard of the Brambles",
        "Terrapact Intimidator",
    ]));
    let landers = [number(&first_pool, "Lander"), number(&second_pool, "Lander")];
    assert_ne!(
        landers[0], landers[1],
        "the pools must number the Lander differently"
    );
    let tokens = bolt_cards::scripts::token_defs();
    let real = &tokens[number(&tokens, "Lander")];
    // Both pools exist by now; play each one's card.
    for (defs, lander) in [(first_pool, landers[0]), (second_pool, landers[1])] {
        let n = |name: &str| number(&defs, name);
        let deck = vec![n("Plains"); 99];
        let commander = vec![n("Bello, Bard of the Brambles")];
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let decks: [&[usize]; 2] = [&deck, &deck];
        let commanders: [&[usize]; 2] = [&commander, &commander];
        let mut g = Game::new_commander_seats(defs.clone(), &decks, &commanders, options, 7, 0);
        g.auto_pass = false;
        for _ in 0..4 {
            g.add_card(0, n("Mountain"), Zone::Battlefield);
        }
        g.start_turn(3, 0);
        while g.step != Step::Main1 {
            act(&mut g, Action::PassPriority);
        }
        let c = g.add_card(0, n("Terrapact Intimidator"), Zone::Hand);
        act(&mut g, Action::Cast(c));
        let log = answer(&mut g, &[(1, Yes)]);
        assert_eq!(seats_asked(&log, "W4cP3Offer"), [1]);
        assert_eq!(g.obj(c).counters, 0);
        let made: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
        assert_eq!(made.len(), 2);
        for &x in &made {
            assert_eq!(g.obj(x).def, lander);
            assert_eq!(g.def_of(x), real);
        }
        // "{2}, {T}, Sacrifice this token: Search your library for a basic land card ..."
        let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
        let before = lands(&g);
        act(&mut g, Action::Activate(made[0], 0));
        run(&mut g, |g| {
            let l = g.legal_actions();
            l.iter().copied().find(|a| *a != No).unwrap_or(l[0])
        });
        assert_eq!(lands(&g), before + 1);
        assert!(!here(&g, made[0]) && here(&g, made[1]));
    }
}

// Only one seat chooses each time it resolves (printed so): different seats, one after another.
#[test]
fn demanding_dragon_damage_unless_that_player_sacrifices() {
    let mut g = multi(4);
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel"));
    let c = put(&mut g, 2, "Grizzly Bears");
    let log = cast(&mut g, "Demanding Dragon", &[(0, at(1)), (1, Pick(b))]);
    assert_eq!(seats_asked(&log, "W4cP3Sacrifice"), [1]);
    assert!(here(&g, a) && dead(&g, b));
    assert_eq!(life(&g), [40; 4]);
    g.start_turn(7, 0);
    turn_of(&mut g, 7, 0);
    cast(&mut g, "Demanding Dragon", &[(0, at(2)), (2, No)]);
    assert!(here(&g, c));
    assert_eq!(life(&g), [40, 40, 35, 40]);
    // Nothing to sacrifice: nobody's asked.
    let mut g = game2();
    assert!(cast(&mut g, "Demanding Dragon", &[]).is_empty());
    assert_eq!(life(&g), [40, 35]);
}

#[test]
fn bellowing_mauler_each_player_pays_a_creature_or_four_life() {
    let mut g = multi(4);
    put(&mut g, 0, "Bellowing Mauler");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 2, "Serra Angel");
    end_step(&mut g, 3);
    let log = answer(&mut g, &[(0, No), (1, Pick(bear)), (2, No)]);
    assert_eq!(seats_asked(&log, "W4cP3Sacrifice"), [0, 1, 2]);
    assert!(dead(&g, bear) && here(&g, angel));
    assert_eq!(life(&g), [36, 40, 36, 36]);
    let mut g = game2();
    let m = put(&mut g, 0, "Bellowing Mauler");
    end_step(&mut g, 3);
    answer(&mut g, &[(0, Pick(m))]);
    assert!(dead(&g, m));
    assert_eq!(life(&g), [40, 36]);
}

// ---- Keep some, lose the rest ----

// The caster makes every choice (printed so), a different one for each player.
#[test]
fn tragic_arrogance_the_caster_chooses_for_every_player() {
    for free in [false, true] {
        let mut g = multi(4);
        let mine = put(&mut g, 0, "Elvish Mystic");
        let thopter = put(&mut g, 1, "Ornithopter");
        let bears = put(&mut g, 1, "Grizzly Bears");
        let ring = put(&mut g, 1, "Sol Ring");
        let anthem = put(&mut g, 1, "Glorious Anthem");
        let arena = put(&mut g, 1, "Phyrexian Arena");
        let lions = put(&mut g, 2, "Savannah Lions");
        let angel = put(&mut g, 2, "Serra Angel");
        let garruk = put(&mut g, 3, "Garruk Wildspeaker");
        g.objects[garruk.0 as usize].loyalty = 3; // put straight in, it has none (CR 306.5b)
        let memnite = put(&mut g, 3, "Memnite");
        let c = hand(&mut g, 0, "Tragic Arrogance");
        g.objects[c.0 as usize].cast_free = free; // cast without paying: still the caster's choice
        act(&mut g, Action::Cast(c));
        let picks = [thopter, bears, anthem, angel].map(|c| (0, Pick(c)));
        let log = answer(&mut g, &picks);
        assert_eq!(seats_asked(&log, "W4cP3Keep"), [0; 4]);
        assert!([mine, thopter, bears, anthem, angel, garruk, memnite]
            .iter()
            .all(|&c| here(&g, c)));
        assert!([ring, arena, lions].iter().all(|&c| dead(&g, c)));
        assert_eq!(named(&g, 1, "Forest").len(), 5, "lands aren't touched");
    }
    // Two players: one permanent can be both the artifact and the creature.
    let mut g = game2();
    let (thopter, bears) = (put(&mut g, 1, "Ornithopter"), put(&mut g, 1, "Grizzly Bears"));
    let log = cast(&mut g, "Tragic Arrogance", &[(0, Pick(thopter))]);
    assert_eq!(log.len(), 1, "the only artifact isn't a choice");
    assert!(here(&g, thopter) && dead(&g, bears));
}

// Only one seat chooses each time it resolves (printed so): different seats, one after another.
#[test]
fn archfiend_of_depravity_that_player_keeps_up_to_two() {
    let mut g = multi(4);
    put(&mut g, 0, "Archfiend of Depravity");
    let own = [put(&mut g, 0, "Memnite"), put(&mut g, 0, "Ornithopter")];
    let one: Vec<ObjId> = ["Grizzly Bears", "Serra Angel", "Memnite"]
        .map(|n| put(&mut g, 1, n))
        .to_vec();
    let two: Vec<ObjId> = ["Grizzly Bears", "Serra Angel", "Memnite"]
        .map(|n| put(&mut g, 2, n))
        .to_vec();
    end_step(&mut g, 3);
    assert!(answer(&mut g, &[]).is_empty(), "not on your own turn");
    end_step(&mut g, 4);
    answer(&mut g, &[(1, Pick(one[1])), (1, No)]);
    assert!(dead(&g, one[0]) && here(&g, one[1]) && dead(&g, one[2]));
    assert!(two.iter().chain(&own).all(|&c| here(&g, c)));
    end_step(&mut g, 5);
    answer(&mut g, &[(2, Pick(two[0])), (2, Pick(two[2]))]);
    assert!(here(&g, two[0]) && dead(&g, two[1]) && here(&g, two[2]));
    let mut g = game2();
    put(&mut g, 0, "Archfiend of Depravity");
    let c = put(&mut g, 1, "Serra Angel");
    end_step(&mut g, 4);
    answer(&mut g, &[(1, No)]);
    assert!(dead(&g, c), "keeping none is allowed");
}

#[test]
fn divine_reckoning_each_keeps_one_and_flashback() {
    let mut g = multi(4);
    let a = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel")];
    let b = [put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Serra Angel")];
    let c = put(&mut g, 3, "Memnite");
    let log = cast(&mut g, "Divine Reckoning", &[(1, Pick(a[1])), (2, Pick(b[0]))]);
    assert_eq!(seats_asked(&log, "W4cP3Keep"), [1, 2]);
    assert!(dead(&g, a[0]) && here(&g, a[1]) && here(&g, b[0]) && dead(&g, b[1]) && here(&g, c));
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Divine Reckoning");
    let a = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel")];
    act(&mut g, Action::CastFlashback(c));
    answer(&mut g, &[(1, Pick(a[0]))]);
    assert!(here(&g, a[0]) && dead(&g, a[1]));
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn destined_confrontation_and_slaughter_the_strong_keep_total_power_four() {
    for name in ["Destined Confrontation", "Slaughter the Strong"] {
        let mut g = multi(4);
        let a = ["Serra Angel", "Grizzly Bears", "Savannah Lions"].map(|n| put(&mut g, 1, n));
        let b = ["Serra Angel", "Grizzly Bears", "Savannah Lions"].map(|n| put(&mut g, 2, n));
        let c = put(&mut g, 3, "Colossal Dreadmaw");
        let log = cast(&mut g, name, &[(1, Pick(a[0])), (2, Pick(b[1])), (2, Pick(b[2]))]);
        assert_eq!(seats_asked(&log, "W4cP3Keep"), [1, 2, 2], "no room left for more");
        assert_eq!(log[2].legal, [Pick(b[2]), No], "power 2 left");
        assert!(here(&g, a[0]) && dead(&g, a[1]) && dead(&g, a[2]));
        assert!(dead(&g, b[0]) && here(&g, b[1]) && here(&g, b[2]));
        assert!(dead(&g, c), "power 6 can't be kept");
        let mut g = game2();
        let a = put(&mut g, 1, "Grizzly Bears");
        cast(&mut g, name, &[(1, No)]);
        assert!(dead(&g, a));
    }
}

#[test]
fn stick_together_keeps_a_party() {
    let mut g = multi(4);
    let cleric = put(&mut g, 1, "Yotian Medic");
    let elf = put(&mut g, 1, "Elvish Warrior");
    let vampire = put(&mut g, 1, "Highborn Vampire");
    let shape = put(&mut g, 1, "Universal Automaton");
    let angel = put(&mut g, 2, "Serra Angel");
    let lone = put(&mut g, 3, "Elvish Warrior");
    let picks = [(1, Pick(cleric)), (1, Pick(shape)), (1, Pick(vampire)), (3, No)];
    let log = cast(&mut g, "Stick Together", &picks);
    assert_eq!(seats_asked(&log, "W4cP3Keep"), [1, 1, 1, 3]);
    assert!([cleric, vampire, shape].iter().all(|&c| here(&g, c)));
    assert!([elf, angel, lone].iter().all(|&c| dead(&g, c)));
    let mut g = game2();
    let lone = put(&mut g, 1, "Elvish Warrior");
    cast(&mut g, "Stick Together", &[(1, Pick(lone))]);
    assert!(here(&g, lone));
}

#[test]
fn planetary_annihilation_six_lands_each_then_six_damage() {
    let mut g = game_with(4, 2);
    let crab = put(&mut g, 2, "Fortress Crab");
    let tree = put(&mut g, 2, "Indomitable Ancients");
    let keep = |g: &Game, p: usize, names: [&str; 3]| -> Vec<(usize, Action)> {
        names
            .iter()
            .flat_map(|n| named(g, p, n))
            .map(|c| (p, Pick(c)))
            .collect()
    };
    let mut picks = keep(&g, 1, ["Island", "Swamp", "Forest"]);
    picks.extend(keep(&g, 2, ["Plains", "Swamp", "Mountain"]));
    let log = cast(&mut g, "Planetary Annihilation", &picks);
    assert_eq!(
        seats_asked(&log, "W4cP3Keep"),
        [[0; 6], [1; 6], [2; 6], [3; 6]].concat()
    );
    let count = |g: &Game, p: usize| {
        ["Plains", "Island", "Swamp", "Mountain", "Forest"].map(|n| named(g, p, n).len())
    };
    assert_eq!((count(&g, 1), count(&g, 2)), ([0, 2, 2, 0, 2], [2, 0, 2, 2, 0]));
    assert!(dead(&g, crab) && here(&g, tree));
    // Six or fewer lands: nothing to choose.
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Mountain");
    assert!(cast(&mut g, "Planetary Annihilation", &[]).is_empty());
    assert_eq!((g.permanents(0).count(), g.permanents(1).count()), (6, 5));
}

// ---- Sacrifices of their choice ----

#[test]
fn anowon_each_player_sacrifices_a_non_vampire() {
    let mut g = multi(4);
    let anowon = put(&mut g, 0, "Anowon, the Ruin Sage");
    let own = put(&mut g, 0, "Grizzly Bears");
    let a = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel")];
    let b = [put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Serra Angel")];
    let v = put(&mut g, 3, "Highborn Vampire");
    upkeep(&mut g, 7, 0);
    let log = answer(&mut g, &[(1, Pick(a[1])), (2, Pick(b[0]))]);
    assert_eq!(seats_asked(&log, "W4cP3Sacrifice"), [1, 2]);
    assert!([own, a[1], b[0]].iter().all(|&c| dead(&g, c)));
    assert!([anowon, a[0], b[1], v].iter().all(|&c| here(&g, c)));
    let mut g = game2();
    put(&mut g, 0, "Anowon, the Ruin Sage");
    let own = [put(&mut g, 0, "Memnite"), put(&mut g, 0, "Ornithopter")];
    upkeep(&mut g, 5, 0);
    answer(&mut g, &[(0, Pick(own[1]))]);
    assert!(here(&g, own[0]) && dead(&g, own[1]));
}

// Only one seat chooses each time it resolves (printed so): different seats, one after another.
#[test]
fn ruthless_winnower_each_players_own_upkeep() {
    let mut g = multi(4);
    let w = put(&mut g, 0, "Ruthless Winnower");
    let a = ["Elvish Mystic", "Grizzly Bears", "Serra Angel"].map(|n| put(&mut g, 1, n));
    let b = ["Elvish Mystic", "Grizzly Bears", "Serra Angel"].map(|n| put(&mut g, 2, n));
    upkeep(&mut g, 4, 1);
    let log = answer(&mut g, &[(1, Pick(a[1]))]);
    assert_eq!(offered(&log, 1), [a[1], a[2]], "not the Elf");
    upkeep(&mut g, 5, 2);
    answer(&mut g, &[(2, Pick(b[2]))]);
    assert!(dead(&g, a[1]) && here(&g, a[2]) && here(&g, b[1]) && dead(&g, b[2]));
    let mut g2 = game2();
    let own = [put(&mut g2, 0, "Memnite"), put(&mut g2, 0, "Grizzly Bears")];
    put(&mut g2, 0, "Ruthless Winnower");
    upkeep(&mut g2, 5, 0);
    answer(&mut g2, &[(0, Pick(own[1]))]);
    assert!(here(&g2, own[0]) && dead(&g2, own[1]));
    upkeep(&mut g, 7, 0);
    assert!(answer(&mut g, &[]).is_empty());
    assert!(here(&g, w));
}

#[test]
fn syphon_flesh_counts_what_was_sacrificed_stolen_and_token_creatures_too() {
    let mut g = multi(4);
    let stolen = put(&mut g, 2, "Grizzly Bears");
    g.objects[stolen.0 as usize].controller = 1;
    let angel = put(&mut g, 1, "Serra Angel");
    let b = [put(&mut g, 2, "Savannah Lions"), put(&mut g, 2, "Memnite")];
    let log = cast(&mut g, "Syphon Flesh", &[(1, Pick(stolen)), (2, Pick(b[1]))]);
    assert_eq!(seats_asked(&log, "W4cP3Sacrifice"), [1, 2]);
    assert!(dead(&g, stolen) && here(&g, angel) && here(&g, b[0]) && dead(&g, b[1]));
    assert!(
        g.players[2].graveyard.contains(&stolen),
        "to its owner's graveyard"
    );
    let zombies = tokens(&g, 0, "Zombie");
    assert_eq!(zombies.len(), 2, "seat 3 had none");
    // A token can be the one sacrificed.
    g.objects[zombies[0].0 as usize].controller = 3;
    let bear = put(&mut g, 3, "Grizzly Bears");
    let log = cast(&mut g, "Syphon Flesh", &[(3, Pick(zombies[0]))]);
    assert_eq!(seats_asked(&log, "W4cP3Sacrifice"), [3]);
    assert!(here(&g, bear) && !here(&g, zombies[0]));
    assert_eq!(tokens(&g, 0, "Zombie").len(), 4);
    let mut g = game2();
    assert!(cast(&mut g, "Syphon Flesh", &[]).is_empty());
    assert!(tokens(&g, 0, "Zombie").is_empty(), "nothing sacrificed");
    let a = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel")];
    cast(&mut g, "Syphon Flesh", &[(1, Pick(a[1]))]);
    assert!(here(&g, a[0]) && dead(&g, a[1]));
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
}

#[test]
fn voracious_fell_beast_a_food_for_each() {
    let mut g = multi(4);
    let a = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel")];
    let b = [put(&mut g, 3, "Grizzly Bears"), put(&mut g, 3, "Serra Angel")];
    cast(
        &mut g,
        "Voracious Fell Beast",
        &[(1, Pick(a[0])), (3, Pick(b[1]))],
    );
    assert!(dead(&g, a[0]) && here(&g, a[1]) && here(&g, b[0]) && dead(&g, b[1]));
    assert_eq!(tokens(&g, 0, "Food").len(), 2);
    let mut g = game2();
    put(&mut g, 1, "Memnite");
    assert!(
        cast(&mut g, "Voracious Fell Beast", &[]).is_empty(),
        "one option: no question"
    );
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn tribute_to_the_wild_takes_an_indestructible_artifact() {
    let mut g = multi(4);
    let a = [
        put(&mut g, 1, "Darksteel Ingot"),
        put(&mut g, 1, "Glorious Anthem"),
    ];
    let b = [put(&mut g, 2, "Sol Ring"), put(&mut g, 2, "Glorious Anthem")];
    let bear = put(&mut g, 3, "Grizzly Bears");
    let log = cast(&mut g, "Tribute to the Wild", &[(1, Pick(a[0])), (2, Pick(b[1]))]);
    assert_eq!(seats_asked(&log, "W4cP3Sacrifice"), [1, 2]);
    assert!(dead(&g, a[0]) && here(&g, a[1]) && here(&g, b[0]) && dead(&g, b[1]) && here(&g, bear));
    let mut g = game2();
    let own = put(&mut g, 0, "Sol Ring");
    let a = put(&mut g, 1, "Sol Ring");
    cast(&mut g, "Tribute to the Wild", &[]);
    assert!(here(&g, own) && dead(&g, a));
}

#[test]
fn mire_in_misery_and_a_player_who_cant_be_made_to_sacrifice() {
    let mut g = multi(4);
    let a = [put(&mut g, 1, "Glorious Anthem"), put(&mut g, 1, "Grizzly Bears")];
    let b = [put(&mut g, 2, "Glorious Anthem"), put(&mut g, 2, "Grizzly Bears")];
    let sigarda = [
        put(&mut g, 3, "Sigarda, Host of Herons"),
        put(&mut g, 3, "Grizzly Bears"),
    ];
    let log = cast(&mut g, "Mire in Misery", &[(1, Pick(a[0])), (2, Pick(b[1]))]);
    assert_eq!(
        seats_asked(&log, "W4cP3Sacrifice"),
        [1, 2],
        "Sigarda's controller has no choice"
    );
    assert!(dead(&g, a[0]) && here(&g, a[1]) && here(&g, b[0]) && dead(&g, b[1]));
    assert!(sigarda.iter().all(|&c| here(&g, c)));
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let a = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Glorious Anthem")];
    let log = cast(&mut g, "Mire in Misery", &[(1, Pick(a[1]))]);
    assert_eq!(offered(&log, 1), a, "not the Sol Ring");
    assert!(here(&g, ring) && here(&g, a[0]) && dead(&g, a[1]));
}

// Only one seat chooses each time it resolves (printed so): different seats, one after another.
#[test]
fn tribute_to_hunger_gains_the_toughness() {
    let mut g = multi(4);
    let a = [put(&mut g, 2, "Fortress Crab"), put(&mut g, 2, "Serra Angel")];
    let b = [put(&mut g, 3, "Fortress Crab"), put(&mut g, 3, "Serra Angel")];
    cast(&mut g, "Tribute to Hunger", &[(0, at(2)), (2, Pick(a[1]))]);
    assert_eq!(life(&g), [44, 40, 40, 40]);
    cast(&mut g, "Tribute to Hunger", &[(0, at(3)), (3, Pick(b[0]))]);
    assert_eq!(life(&g), [50, 40, 40, 40]);
    assert!(dead(&g, a[1]) && dead(&g, b[0]) && here(&g, a[0]) && here(&g, b[1]));
    let mut g = game2();
    assert!(cast(&mut g, "Tribute to Hunger", &[]).is_empty());
    assert_eq!(life(&g), [40, 40], "no creature, no life");
    let a = [put(&mut g, 1, "Fortress Crab"), put(&mut g, 1, "Serra Angel")];
    cast(&mut g, "Tribute to Hunger", &[(1, Pick(a[0]))]);
    assert_eq!(life(&g), [46, 40]);
    assert!(dead(&g, a[0]) && here(&g, a[1]));
}

// ---- Each player, or an opponent, picks ----

#[test]
fn druid_of_purification_starts_with_you_and_each_may() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Arcane Signet");
    let arena = put(&mut g, 1, "Phyrexian Arena");
    let ring = put(&mut g, 2, "Sol Ring");
    let anthem = put(&mut g, 3, "Glorious Anthem");
    let picks = [(0, Pick(arena)), (1, Pick(ring)), (2, No), (3, Pick(ring))];
    let log = cast(&mut g, "Druid of Purification", &picks);
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [0, 1, 2, 3]);
    assert!(log.iter().all(|a| !a.legal.contains(&Pick(mine))));
    assert!(dead(&g, arena) && dead(&g, ring) && here(&g, anthem) && here(&g, mine));
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    cast(&mut g, "Druid of Purification", &[(0, No), (1, No)]);
    assert!(here(&g, ring));
}

// One seat chooses the opponent and that opponent the rest (printed so): no two answer alike.
#[test]
fn skullwinder_you_choose_the_opponent_they_choose_the_card() {
    let mut g = multi(4);
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let two = [graveyard(&mut g, 2, "Serra Angel"), graveyard(&mut g, 2, "Shock")];
    let one = graveyard(&mut g, 1, "Shock");
    let log = cast(
        &mut g,
        "Skullwinder",
        &[(0, on_card(bolt)), (0, ChoosePlayer(2)), (2, Pick(two[1]))],
    );
    assert_eq!(seats_asked(&log, "W4cP3Opponent"), [0]);
    assert_eq!(log[0].legal, [1, 2, 3].map(ChoosePlayer));
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [2]);
    assert_eq!([bolt, two[1]].map(|c| g.obj(c).zone), [Zone::Hand; 2]);
    assert!(dead(&g, two[0]) && dead(&g, one));
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let theirs = graveyard(&mut g, 1, "Shock");
    assert!(
        cast(&mut g, "Skullwinder", &[]).is_empty(),
        "one opponent, one card"
    );
    assert!(g.players[0].hand.contains(&bolt) && g.players[1].hand.contains(&theirs));
}

#[test]
fn fortunate_few_each_spares_another_players_permanent() {
    let mut g = multi(4);
    let ring = put(&mut g, 0, "Sol Ring");
    let a = [put(&mut g, 1, "Serra Angel"), put(&mut g, 1, "Grizzly Bears")];
    let memnite = put(&mut g, 2, "Memnite");
    let lions = put(&mut g, 3, "Savannah Lions");
    let picks = [
        (0, Pick(a[0])),
        (1, Pick(ring)),
        (2, Pick(a[1])),
        (3, Pick(memnite)),
    ];
    // Seat 3's only remaining choice is the Memnite: no question.
    let log = cast(&mut g, "Fortunate Few", &picks[..3]);
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [0, 1, 2]);
    assert!(!offered(&log, 1).contains(&a[0]), "their own");
    assert!(!offered(&log, 2).contains(&a[0]), "already chosen");
    assert!([ring, a[0], a[1], memnite].iter().all(|&c| here(&g, c)));
    assert!(dead(&g, lions));
    assert_eq!(named(&g, 3, "Forest").len(), 5);
    let mut g = game2();
    let own = [put(&mut g, 0, "Sol Ring"), put(&mut g, 0, "Memnite")];
    let a = [put(&mut g, 1, "Serra Angel"), put(&mut g, 1, "Grizzly Bears")];
    cast(&mut g, "Fortunate Few", &[(0, Pick(a[1])), (1, Pick(own[1]))]);
    assert!(dead(&g, own[0]) && here(&g, own[1]) && dead(&g, a[0]) && here(&g, a[1]));
}

#[test]
fn sadistic_shell_game_starts_with_the_next_opponent() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let lions = put(&mut g, 3, "Savannah Lions");
    let memnite = put(&mut g, 3, "Memnite");
    let picks = [
        (1, Pick(bears)),
        (2, Pick(angel)),
        (3, Pick(angel)),
        (0, Pick(lions)),
    ];
    let log = cast(&mut g, "Sadistic Shell Game", &picks);
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [1, 2, 3, 0]);
    assert!(log.iter().all(|a| !a.legal.contains(&Pick(mine))));
    assert!([angel, bears, lions].iter().all(|&c| dead(&g, c)));
    assert!(here(&g, mine) && here(&g, memnite));
    let mut g = game2();
    let a = [put(&mut g, 1, "Serra Angel"), put(&mut g, 1, "Grizzly Bears")];
    let log = cast(&mut g, "Sadistic Shell Game", &[(1, Pick(a[1])), (0, Pick(a[0]))]);
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [1, 0]);
    assert!(a.iter().all(|&c| dead(&g, c)));
}

// The caster makes every choice (printed so), a different one for each player.
#[test]
fn highcliff_felidar_you_break_ties_for_the_greatest_power() {
    let mut g = multi(4);
    let a = ["Serra Angel", "Skyraker Giant", "Grizzly Bears"].map(|n| put(&mut g, 1, n));
    let b = ["Serra Angel", "Skyraker Giant", "Grizzly Bears"].map(|n| put(&mut g, 2, n));
    let c = put(&mut g, 3, "Memnite");
    let log = cast(&mut g, "Highcliff Felidar", &[(0, Pick(a[1])), (0, Pick(b[0]))]);
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [0, 0]);
    assert_eq!(log[0].legal, [Pick(a[0]), Pick(a[1])]);
    assert!(dead(&g, a[1]) && dead(&g, b[0]) && dead(&g, c));
    assert!([a[0], a[2], b[1], b[2]].iter().all(|&c| here(&g, c)));
    let mut g = game2();
    let a = [put(&mut g, 1, "Serra Angel"), put(&mut g, 1, "Grizzly Bears")];
    assert!(cast(&mut g, "Highcliff Felidar", &[]).is_empty());
    assert!(dead(&g, a[0]) && here(&g, a[1]));
}

// Only one seat chooses each time it resolves (printed so).
#[test]
fn drana_the_defending_player_chooses_from_your_graveyard() {
    let mut g = multi(4);
    let drana = put(&mut g, 0, "Drana, the Last Bloodchief");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    graveyard(&mut g, 0, "Yargle, Glutton of Urborg");
    attack(&mut g, drana, 2);
    let log = answer(&mut g, &[(2, Pick(bears))]);
    assert_eq!(offered(&log, 2), [bears, angel], "not the legendary one");
    assert!(here(&g, bears) && dead(&g, angel));
    assert_eq!((g.obj(bears).controller, g.obj(bears).counters), (0, 1));
    assert!(g.has_subtype(bears, "Vampire") && g.has_subtype(bears, "Bear"));
    let mut g = game2();
    let drana = put(&mut g, 0, "Drana, the Last Bloodchief");
    let own = [
        graveyard(&mut g, 0, "Grizzly Bears"),
        graveyard(&mut g, 0, "Serra Angel"),
    ];
    attack(&mut g, drana, 1);
    answer(&mut g, &[(1, Pick(own[1]))]);
    assert!(dead(&g, own[0]) && here(&g, own[1]));
}

// It enters as a Vampire with the counter; neither is added afterwards.
#[test]
fn drana_the_creature_enters_as_a_vampire_with_its_counter() {
    for name in [
        "Drana, the Last Bloodchief",
        "Markov Enforcer",
        "Garruk's Packleader",
        "Grafdigger's Cage",
    ] {
        supported(name);
    }
    // "Whenever ... another Vampire you control enters, this creature fights ..."
    let mut g = multi(4);
    let drana = put(&mut g, 0, "Drana, the Last Bloodchief");
    put(&mut g, 0, "Markov Enforcer");
    let angel = put(&mut g, 3, "Serra Angel");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let air = graveyard(&mut g, 0, "Serra Angel");
    attack(&mut g, drana, 2);
    answer(&mut g, &[(2, Pick(bears)), (0, on_card(angel))]);
    assert!(here(&g, bears) && dead(&g, air));
    assert!(dead(&g, angel), "the Vampire trigger fought it");
    assert_eq!(g.obj(bears).counters, 1);
    // "Whenever another creature you control with power 3 or greater enters": a 2/2 with the counter.
    let mut g = game2();
    let drana = put(&mut g, 0, "Drana, the Last Bloodchief");
    put(&mut g, 0, "Garruk's Packleader");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Serra Angel");
    let before = g.players[0].hand.len();
    attack(&mut g, drana, 1);
    answer(&mut g, &[(1, Pick(bears)), (0, Yes)]);
    assert_eq!((g.obj(bears).counters, g.players[0].hand.len()), (1, before + 1));
    // Kept in the graveyard: no Vampire there, and nothing left over for a later return.
    let mut g = game2();
    let drana = put(&mut g, 0, "Drana, the Last Bloodchief");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Serra Angel");
    cast(&mut g, "Grafdigger's Cage", &[]);
    attack(&mut g, drana, 1);
    answer(&mut g, &[(1, Pick(bears))]);
    assert!(dead(&g, bears) && !g.has_subtype(bears, "Vampire"));
    assert_eq!(g.obj(bears).counters, 0);
}

#[test]
fn rejoin_the_fight_mills_first_then_each_opponent_chooses_another() {
    let mut g = multi(4);
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let lions = graveyard(&mut g, 0, "Savannah Lions");
    let angel = top(&mut g, 0, "Serra Angel");
    let picks = [(1, Pick(angel)), (2, Pick(lions))];
    let log = cast(&mut g, "Rejoin the Fight", &picks);
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [1, 2]);
    assert!(!offered(&log, 2).contains(&angel));
    assert!([bears, lions, angel]
        .iter()
        .all(|&c| here(&g, c) && g.obj(c).controller == 0));
    let mut g = game2();
    let own = [
        graveyard(&mut g, 0, "Grizzly Bears"),
        graveyard(&mut g, 0, "Serra Angel"),
    ];
    cast(&mut g, "Rejoin the Fight", &[(1, Pick(own[0]))]);
    assert!(here(&g, own[0]) && dead(&g, own[1]));
}

#[test]
fn dredge_the_mire_takes_what_each_opponent_chooses() {
    let mut g = multi(4);
    let a = [
        graveyard(&mut g, 1, "Grizzly Bears"),
        graveyard(&mut g, 1, "Serra Angel"),
    ];
    let b = [
        graveyard(&mut g, 2, "Grizzly Bears"),
        graveyard(&mut g, 2, "Serra Angel"),
    ];
    let log = cast(&mut g, "Dredge the Mire", &[(1, Pick(a[0])), (2, Pick(b[1]))]);
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [1, 2]);
    assert!([a[0], b[1]]
        .iter()
        .all(|&c| here(&g, c) && g.obj(c).controller == 0));
    assert!(dead(&g, a[1]) && dead(&g, b[0]));
    assert_eq!(g.obj(b[1]).owner, 2);
    let mut g = game2();
    graveyard(&mut g, 1, "Shock");
    let c = graveyard(&mut g, 1, "Memnite");
    assert!(cast(&mut g, "Dredge the Mire", &[]).is_empty());
    assert_eq!(g.obj(c).controller, 0);
}

// Only one seat chooses each time it resolves (printed so): different seats, one after another.
#[test]
fn relic_of_progenitus_the_target_player_picks_their_card() {
    let mut g = multi(4);
    let relic = [
        put(&mut g, 0, "Relic of Progenitus"),
        put(&mut g, 0, "Relic of Progenitus"),
    ];
    let a = [graveyard(&mut g, 2, "Serra Angel"), graveyard(&mut g, 2, "Shock")];
    let b = [graveyard(&mut g, 3, "Serra Angel"), graveyard(&mut g, 3, "Shock")];
    act(&mut g, Action::Activate(relic[0], 0));
    let log = answer(&mut g, &[(0, at(2)), (2, Pick(a[1]))]);
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [2]);
    act(&mut g, Action::Activate(relic[1], 0));
    answer(&mut g, &[(0, at(3)), (3, Pick(b[0]))]);
    assert_eq!([a[1], b[0]].map(|c| g.obj(c).zone), [Zone::Exile; 2]);
    assert!(dead(&g, a[0]) && dead(&g, b[1]));
    let n = hands(&g)[0];
    act(&mut g, Action::Activate(relic[0], 1));
    answer(&mut g, &[]);
    assert!((0..4).all(|p| g.players[p].graveyard.is_empty()));
    assert_eq!((g.obj(relic[0]).zone, hands(&g)[0]), (Zone::Exile, n + 1));
    // Two players: you may target yourself; an empty graveyard asks nothing.
    let mut g = game2();
    let relic = [0; 2].map(|_| put(&mut g, 0, "Relic of Progenitus"));
    let own = [graveyard(&mut g, 0, "Shock"), graveyard(&mut g, 0, "Serra Angel")];
    act(&mut g, Action::Activate(relic[0], 0));
    let log = answer(&mut g, &[(0, at(0)), (0, Pick(own[1]))]);
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [0]);
    assert!(g.obj(own[1]).zone == Zone::Exile && dead(&g, own[0]));
    act(&mut g, Action::Activate(relic[1], 0));
    assert!(answer(&mut g, &[(0, at(1))]).is_empty());
    assert!(dead(&g, own[0]), "only the target player's graveyard");
}

// ---- Revealed cards ----

// One seat chooses the opponent and that opponent the rest (printed so): no two answer alike.
#[test]
fn murmurs_from_beyond_an_opponent_bins_one() {
    let mut g = multi(4);
    let t = ["Serra Angel", "Shock", "Lightning Bolt"].map(|n| top(&mut g, 0, n));
    let log = cast(
        &mut g,
        "Murmurs from Beyond",
        &[(0, ChoosePlayer(3)), (3, Pick(t[0]))],
    );
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [3]);
    assert!(dead(&g, t[0]));
    assert_eq!([t[1], t[2]].map(|c| g.obj(c).zone), [Zone::Hand; 2]);
    let mut g = game2();
    let t = ["Serra Angel", "Shock", "Lightning Bolt"].map(|n| top(&mut g, 0, n));
    let log = cast(&mut g, "Murmurs from Beyond", &[(1, Pick(t[2]))]);
    assert!(seats_asked(&log, "W4cP3Opponent").is_empty());
    assert!(dead(&g, t[2]));
}

#[test]
fn manifold_insights_a_different_nonland_card_from_each_opponent() {
    let mut g = multi(4);
    let t = ["Serra Angel", "Shock", "Lightning Bolt", "Memnite"].map(|n| top(&mut g, 0, n));
    let (n, lib) = (hands(&g)[0], g.players[0].library.len());
    let log = cast(
        &mut g,
        "Manifold Insights",
        &[(1, Pick(t[3])), (2, Pick(t[1])), (3, Pick(t[2]))],
    );
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [1, 2, 3]);
    assert_eq!(offered(&log, 1).len(), 4, "no lands");
    assert_eq!([t[3], t[1], t[2]].map(|c| g.obj(c).zone), [Zone::Hand; 3]);
    assert_eq!((hands(&g)[0], g.players[0].library.len()), (n + 3, lib - 3));
    assert!(g.players[0].library[..7].contains(&t[0]), "on the bottom");
    let mut g = game2();
    let t = ["Serra Angel", "Shock"].map(|n| top(&mut g, 0, n));
    cast(&mut g, "Manifold Insights", &[(1, Pick(t[1]))]);
    assert_eq!(t.map(|c| g.obj(c).zone), [Zone::Library, Zone::Hand]);
}

// One seat chooses the opponent and that opponent the rest (printed so): no two answer alike.
#[test]
fn sphinx_of_uthuun_and_fact_or_fiction_an_opponent_splits_you_choose() {
    let names = ["Serra Angel", "Shock", "Lightning Bolt", "Memnite", "Sol Ring"];
    let mut g = multi(4);
    let mut t = names.map(|n| top(&mut g, 0, n));
    t.reverse(); // the top card first
    let split = [Yes, No, Yes, No, No].map(|a| (3, a));
    let answers = [&[(0, ChoosePlayer(3))][..], &split, &[(0, No)]].concat();
    let log = cast(&mut g, "Sphinx of Uthuun", &answers);
    assert_eq!(seats_asked(&log, "SplitPiles"), [3; 5]);
    assert_eq!(seats_asked(&log, "ChoosePile"), [0]);
    assert!([t[1], t[3], t[4]].iter().all(|&c| g.obj(c).zone == Zone::Hand));
    assert!(dead(&g, t[0]) && dead(&g, t[2]));
    // Another opponent splits another way.
    let t = names.map(|n| top(&mut g, 0, n));
    let answers = [&[(0, ChoosePlayer(1))][..], &[(1, Yes); 5], &[(0, Yes)]].concat();
    cast(&mut g, "Fact or Fiction", &answers);
    assert!(
        t.iter().all(|&c| g.obj(c).zone == Zone::Hand),
        "an empty pile is allowed"
    );
    let mut g = game2();
    let t = names.map(|n| top(&mut g, 0, n));
    let answers = [&[(1, Yes); 5][..], &[(0, No)]].concat();
    let log = cast(&mut g, "Fact or Fiction", &answers);
    assert!(seats_asked(&log, "W4cP3Opponent").is_empty());
    assert!(t.iter().all(|&c| dead(&g, c)));
}

// One seat chooses the opponent and that opponent the rest (printed so): no two answer alike.
#[test]
fn boneyard_parley_piles_from_any_graveyard() {
    let mut g = multi(4);
    let t = [
        graveyard(&mut g, 0, "Grizzly Bears"),
        graveyard(&mut g, 1, "Serra Angel"),
        graveyard(&mut g, 2, "Savannah Lions"),
    ];
    let mut answers: Vec<(usize, Action)> = t.iter().map(|&c| (0, on_card(c))).collect();
    answers.extend([(0, No), (0, ChoosePlayer(2)), (2, Yes), (2, No), (2, No), (0, No)]);
    // The first `No`: no fourth target (asked with nothing left to add).
    let log = cast(&mut g, "Boneyard Parley", &answers);
    assert_eq!(seats_asked(&log, "SplitPiles"), [2; 3]);
    assert!(dead(&g, t[0]));
    assert!([t[1], t[2]]
        .iter()
        .all(|&c| here(&g, c) && g.obj(c).controller == 0));
    let mut g = game2();
    let t = [
        graveyard(&mut g, 1, "Serra Angel"),
        graveyard(&mut g, 1, "Memnite"),
    ];
    let answers = [
        (0, on_card(t[0])),
        (0, on_card(t[1])),
        (0, No),
        (1, Yes),
        (1, No),
        (0, Yes),
    ];
    cast(&mut g, "Boneyard Parley", &answers);
    assert!(here(&g, t[0]) && g.players[1].graveyard.contains(&t[1]));
    // "Up to": a lone legal target is still asked for, and none is a choice.
    for take in [true, false] {
        let mut g = game2();
        let angel = graveyard(&mut g, 1, "Serra Angel");
        let c = hand(&mut g, 0, "Boneyard Parley");
        act(&mut g, Action::Cast(c));
        assert_eq!(g.pending, Pending::ChooseTarget(0));
        assert_eq!(g.legal_actions(), [on_card(angel), No]);
        if take {
            answer(&mut g, &[(0, on_card(angel)), (1, Yes), (0, Yes)]);
        } else {
            assert!(answer(&mut g, &[(0, No)]).is_empty(), "no cards, no piles");
        }
        assert_eq!(here(&g, angel), take);
    }
}

// One seat chooses the opponent and that opponent the rest (printed so): no two answer alike.
#[test]
fn plargg_and_nassari_cast_up_to_two_of_what_the_opponent_leaves() {
    let mut g = multi(4);
    put(&mut g, 0, "Plargg and Nassari");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let land = top(&mut g, 0, "Forest");
    let divination = top(&mut g, 1, "Divination");
    let angel = top(&mut g, 2, "Serra Angel");
    let memnite = top(&mut g, 3, "Memnite");
    upkeep(&mut g, 7, 0);
    let log = answer(&mut g, &[(0, ChoosePlayer(2)), (2, Pick(angel))]);
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [2]);
    assert_eq!(offered(&log, 2), [bolt, divination, angel, memnite]);
    assert_eq!(g.obj(land).zone, Zone::Exile);
    assert_eq!(g.pending, Pending::FreeCast(0));
    assert!(!can(&g, Action::Cast(angel)));
    let n = hands(&g)[0];
    act(&mut g, Action::Cast(divination));
    assert!(can(&g, Action::Cast(bolt)) && can(&g, Action::Cast(memnite)));
    act(&mut g, Action::Cast(memnite));
    assert!(!can(&g, Action::Cast(bolt)), "two at most");
    answer(&mut g, &[]);
    assert_eq!((hands(&g)[0], g.obj(memnite).controller), (n + 2, 0));
    assert_eq!([bolt, angel].map(|c| g.obj(c).zone), [Zone::Exile; 2]);
    let mut g = game2();
    put(&mut g, 0, "Plargg and Nassari");
    let mine = top(&mut g, 0, "Memnite");
    let theirs = top(&mut g, 1, "Serra Angel");
    upkeep(&mut g, 5, 0);
    let log = answer(&mut g, &[(1, Pick(mine))]);
    assert_eq!(log.len(), 1);
    act(&mut g, Action::Cast(theirs));
    answer(&mut g, &[]);
    assert!(here(&g, theirs) && g.obj(theirs).controller == 0);
}

// ---- One of two effects, tempting offers, wheels ----

#[test]
fn seize_the_spotlight_fame_or_fortune() {
    let mut g = multi(4);
    let a = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel")];
    let lions = put(&mut g, 3, "Savannah Lions");
    let theirs = put(&mut g, 2, "Memnite");
    g.objects[a[1].0 as usize].tapped = true;
    let n = hands(&g)[0];
    let answers = [(1, Mode(0)), (2, Mode(1)), (3, Mode(0)), (0, Pick(a[1]))];
    let log = cast(&mut g, "Seize the Spotlight", &answers);
    assert_eq!(seats_asked(&log, "W4cP3FameOrFortune"), [1, 2, 3]);
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [0], "you choose the creature");
    for c in [a[1], lions] {
        assert_eq!((g.obj(c).controller, g.obj(c).tapped), (0, false));
        assert!(g.keywords(c).has(Keywords::HASTE));
    }
    assert_eq!((g.obj(a[0]).controller, g.obj(theirs).controller), (1, 2));
    assert_eq!((hands(&g)[0], tokens(&g, 0, "Treasure").len()), (n + 1, 1));
    turn_of(&mut g, 4, 1);
    assert_eq!((g.obj(a[1]).controller, g.obj(lions).controller), (1, 3));
    let mut g = game2();
    cast(&mut g, "Seize the Spotlight", &[(1, Mode(0))]);
    assert!(
        tokens(&g, 0, "Treasure").is_empty(),
        "fame with no creature does nothing"
    );
    let a = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel")];
    cast(&mut g, "Seize the Spotlight", &[(1, Mode(0)), (0, Pick(a[0]))]);
    assert_eq!(a.map(|c| g.obj(c).controller), [0, 1]);
    assert!(tokens(&g, 0, "Treasure").is_empty());
    let n = hands(&g)[0];
    cast(&mut g, "Seize the Spotlight", &[(1, Mode(1))]);
    assert_eq!((hands(&g)[0], tokens(&g, 0, "Treasure").len()), (n + 1, 1));
    assert_eq!(g.obj(a[1]).controller, 1);
}

// The defending player chooses the option, and whoever it names the creature (printed so).
#[test]
fn midnight_crusader_shuttle_the_defending_player_faces_the_choice() {
    let mut g = multi(4);
    let shuttle = put(&mut g, 0, "Midnight Crusader Shuttle");
    let crew = put(&mut g, 0, "Colossal Dreadmaw");
    let a = [put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Serra Angel")];
    act(&mut g, Action::ActivateWith(shuttle, 0, crew));
    answer(&mut g, &[]);
    attack(&mut g, shuttle, 2);
    let log = answer(&mut g, &[(2, Mode(1)), (0, Pick(a[1]))]);
    assert_eq!(seats_asked(&log, "W4cP3Villainous"), [2]);
    assert_eq!((g.obj(a[1]).controller, g.obj(a[1]).tapped), (0, true));
    assert!(g.combat.as_ref().unwrap().attackers.contains(&a[1]));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), [40, 40, 33, 40], "both hit that player");
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(a[1]).controller, 2);
    let mut g = game2();
    let shuttle = put(&mut g, 0, "Midnight Crusader Shuttle");
    let crew = put(&mut g, 0, "Colossal Dreadmaw");
    let a = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Serra Angel")];
    act(&mut g, Action::ActivateWith(shuttle, 0, crew));
    answer(&mut g, &[]);
    attack(&mut g, shuttle, 1);
    let log = answer(&mut g, &[(1, Mode(0)), (1, Pick(a[0]))]);
    assert_eq!(seats_asked(&log, "W4cP3Sacrifice"), [1]);
    assert!(dead(&g, a[0]) && g.obj(a[1]).controller == 1);
}

// Only the damaged player chooses (printed so): a different seat and a different artifact each time.
#[test]
fn killmonger_the_damaged_player_sacrifices_an_artifact_of_their_choice() {
    for (n, q, k) in [(4, 2, 0), (4, 3, 1), (2, 1, 1)] {
        let mut g = multi(n);
        let km = put(&mut g, 0, "Killmonger, Ruthless Usurper");
        // Every seat has two artifacts and a creature that isn't one; Killmonger's side has three.
        let theirs: Vec<[ObjId; 3]> = (0..n)
            .map(|p| ["Sol Ring", "Memnite", "Grizzly Bears"].map(|c| put(&mut g, p, c)))
            .collect();
        put(&mut g, 0, "Ornithopter");
        attack(&mut g, km, q);
        assert!(answer(&mut g, &[]).is_empty());
        assert_eq!(
            (g.power(km), g.toughness(km)),
            (5, 3),
            "that player's two artifacts only"
        );
        advance(&mut g, |g| g.step == Step::CombatDamage && !g.items.is_empty());
        assert_eq!(g.players[q].life, 35);
        let log = answer(&mut g, &[(q, Pick(theirs[q][k]))]);
        assert_eq!(seats_asked(&log, "W4cP3Sacrifice"), [q]);
        assert_eq!(offered(&log, q), theirs[q][..2]);
        for (p, cards) in theirs.iter().enumerate() {
            for (i, &c) in cards.iter().enumerate() {
                assert_eq!(dead(&g, c), (p, i) == (q, k), "seat {p} card {i}");
            }
        }
        assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
        assert_eq!(g.power(km), 5, "one artifact fewer doesn't change it");
    }
}

#[test]
fn killmonger_makes_a_treasure_even_if_that_player_has_no_artifact() {
    for (n, q) in [(4, 2), (2, 1)] {
        let mut g = multi(n);
        let km = put(&mut g, 0, "Killmonger, Ruthless Usurper");
        let others: Vec<ObjId> = (0..n)
            .filter(|&p| p != q)
            .map(|p| put(&mut g, p, "Sol Ring"))
            .collect();
        attack(&mut g, km, q);
        answer(&mut g, &[]);
        assert_eq!(g.power(km), 3);
        advance(&mut g, |g| g.step == Step::CombatDamage && !g.items.is_empty());
        assert!(answer(&mut g, &[]).is_empty(), "nobody else is asked");
        assert_eq!(g.players[q].life, 37);
        assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
        assert!(others.iter().all(|&c| here(&g, c)));
    }
}

// CR 508.5: attacking a planeswalker, the defending player is its controller.
#[test]
fn killmonger_attacking_a_planeswalker_counts_its_controllers_artifacts() {
    for (n, q) in [(4, 3), (2, 1)] {
        let mut g = multi(n);
        let km = put(&mut g, 0, "Killmonger, Ruthless Usurper");
        let walker = put(&mut g, q, "Garruk Wildspeaker");
        g.objects[walker.0 as usize].loyalty = 7;
        let rings = [put(&mut g, q, "Sol Ring"), put(&mut g, q, "Memnite")];
        for p in (0..n).filter(|&p| p != q) {
            for _ in 0..3 + p {
                put(&mut g, p, "Ornithopter"); // more than two for every other seat
            }
        }
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        act(&mut g, Action::AttackPlaneswalker(km, walker));
        act(&mut g, Action::FinishAttacks);
        answer(&mut g, &[]);
        assert_eq!(g.power(km), 5);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.obj(walker).loyalty, 2);
        assert_eq!(life(&g), vec![40; n]);
        // No damage to a player: no sacrifice, no Treasure.
        assert!(rings.iter().all(|&c| here(&g, c)));
        assert!(tokens(&g, 0, "Treasure").is_empty());
    }
}

#[test]
fn killmonger_counts_artifacts_once_as_the_trigger_resolves() {
    supported("Disenchant");
    let mut g = multi(4);
    let km = put(&mut g, 0, "Killmonger, Ruthless Usurper");
    let ring = put(&mut g, 2, "Sol Ring");
    attack(&mut g, km, 2);
    assert_eq!(g.power(km), 3, "the trigger is still waiting");
    put(&mut g, 2, "Memnite"); // before it resolves: counted
    answer(&mut g, &[]);
    assert_eq!(g.power(km), 5);
    put(&mut g, 2, "Ornithopter"); // after: not counted
    assert_eq!(g.power(km), 5);
    cast(&mut g, "Disenchant", &[(0, on_card(ring))]);
    assert!(dead(&g, ring));
    assert_eq!(g.power(km), 5, "nor does losing one matter");
    turn_of(&mut g, 4, 1);
    assert_eq!((g.power(km), g.toughness(km)), (3, 3), "until end of turn");
}

// Only one seat chooses each time it resolves (printed so).
#[test]
fn damocles_base_the_damaged_player_faces_the_choice() {
    for (n, choice) in [(4, Mode(1)), (4, Mode(0)), (2, Mode(0))] {
        let mut g = multi(n);
        let q = if n == 4 { 2 } else { 1 };
        let base = put(&mut g, 0, "Damocles Base, Sword of Kang");
        let crew = put(&mut g, 0, "Colossal Dreadmaw");
        let a = [put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Memnite")];
        act(&mut g, Action::ActivateWith(base, 0, crew));
        answer(&mut g, &[]);
        attack(&mut g, base, q);
        advance(&mut g, |g| g.step == Step::CombatDamage && !g.items.is_empty());
        let had = hands(&g)[0];
        if choice == Mode(1) {
            let log = answer(&mut g, &[(q, choice)]);
            assert_eq!(seats_asked(&log, "W4cP3Villainous"), [q]);
            assert_eq!((g.players[q].life, hands(&g)[0]), (33, had + 2));
            assert!(a.iter().all(|&c| here(&g, c)));
        } else {
            answer(&mut g, &[(q, choice), (q, Pick(a[1]))]);
            assert_eq!((g.players[q].life, hands(&g)[0]), (35, had));
            assert!(here(&g, a[0]) && dead(&g, a[1]));
        }
    }
}

#[test]
fn tempt_with_glory_each_taker_grows_you_again() {
    let mut g = multi(4);
    let c: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let log = cast(&mut g, "Tempt with Glory", &[(1, Yes), (2, No), (3, Yes)]);
    assert_eq!(seats_asked(&log, "W4cP3Offer"), [1, 2, 3]);
    assert_eq!(
        c.iter().map(|&c| g.obj(c).counters).collect::<Vec<_>>(),
        [3, 1, 0, 1]
    );
    let mut g = game2();
    let c: Vec<ObjId> = (0..2).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    cast(&mut g, "Tempt with Glory", &[(1, No)]);
    assert_eq!((g.obj(c[0]).counters, g.obj(c[1]).counters), (1, 0));
}

#[test]
fn tempt_with_immortality_returns_one_more_per_taker() {
    let mut g = multi(4);
    let own = ["Grizzly Bears", "Serra Angel", "Savannah Lions"].map(|n| graveyard(&mut g, 0, n));
    let a = [
        graveyard(&mut g, 1, "Fire Elemental"),
        graveyard(&mut g, 1, "Memnite"),
    ];
    let b = graveyard(&mut g, 2, "Memnite");
    let answers = [(0, Pick(own[0])), (1, Pick(a[0])), (2, No), (0, Pick(own[1]))];
    let log = cast(&mut g, "Tempt with Immortality", &answers);
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [0, 1, 2, 0]);
    assert!(here(&g, own[0]) && here(&g, own[1]) && dead(&g, own[2]));
    assert_eq!((here(&g, a[0]), g.obj(a[0]).controller), (true, 1));
    assert!(dead(&g, a[1]) && dead(&g, b));
    let mut g = game2();
    let own = [
        graveyard(&mut g, 0, "Grizzly Bears"),
        graveyard(&mut g, 0, "Serra Angel"),
    ];
    cast(&mut g, "Tempt with Immortality", &[(0, Pick(own[1]))]);
    assert!(dead(&g, own[0]) && here(&g, own[1]));
}

#[test]
fn will_of_the_jeskai_each_player_may_wheel_or_flashback_for_you() {
    let mut g = multi(4);
    for _ in 0..3 {
        hand(&mut g, 0, "Shock");
        hand(&mut g, 2, "Shock");
    }
    let c = hand(&mut g, 0, "Will of the Jeskai");
    assert!(!can(&g, Action::CastModal(c, 2)), "both: only with a commander");
    act(&mut g, Action::CastModal(c, 0));
    let before = hands(&g);
    let log = answer(&mut g, &[(0, Yes), (1, No), (2, Yes), (3, No)]);
    assert_eq!(seats_asked(&log, "W4cP3Offer"), [0, 1, 2, 3]);
    assert_eq!(hands(&g), [5, before[1], 5, before[3]]);
    assert_eq!(g.players[2].graveyard.len(), before[2]);
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let theirs = graveyard(&mut g, 1, "Lightning Bolt");
    let c = hand(&mut g, 0, "Will of the Jeskai");
    act(&mut g, Action::CastModal(c, 1));
    assert!(answer(&mut g, &[]).is_empty());
    assert!(!can(&g, Action::CastFlashback(theirs)));
    act(&mut g, Action::CastFlashback(bolt));
    answer(&mut g, &[(0, at(1))]);
    assert_eq!((life(&g)[1], g.obj(bolt).zone), (37, Zone::Exile));
}

#[test]
fn snort_burns_the_opponents_who_took_it() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Snort");
    act(&mut g, Action::Cast(c));
    let before = hands(&g);
    answer(&mut g, &[(0, Yes), (1, Yes), (2, No), (3, No)]);
    assert_eq!(hands(&g), [5, 5, before[2], before[3]]);
    assert_eq!(life(&g), [40, 35, 40, 40]);
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Snort");
    act(&mut g, Action::CastFlashback(c));
    answer(&mut g, &[(0, No), (1, No)]);
    assert_eq!((life(&g), g.obj(c).zone), (vec![40, 40], Zone::Exile));
}

#[test]
fn ruin_grinder_wheels_when_it_dies_and_mountaincycles() {
    let mut g = multi(4);
    let c = put(&mut g, 1, "Ruin Grinder");
    let b = hand(&mut g, 0, "Doom Blade");
    act(&mut g, Action::Cast(b));
    let before = hands(&g);
    let log = answer(&mut g, &[(0, on_card(c)), (0, No), (1, Yes), (2, Yes), (3, No)]);
    assert_eq!(seats_asked(&log, "W4cP3Offer"), [0, 1, 2, 3]);
    assert_eq!(hands(&g), [before[0], 7, 7, before[3]]);
    let mut g = game2();
    let m = g.add_card(0, cid("Mountain"), Zone::Library);
    let c = hand(&mut g, 0, "Ruin Grinder");
    act(&mut g, Action::Activate(c, 0));
    answer(&mut g, &[]);
    assert!(dead(&g, c));
    assert_eq!(g.obj(m).zone, Zone::Hand);
}

#[test]
fn will_of_the_jeskai_does_both_with_a_commander() {
    let mut g = multi(4);
    let bello = g.commanders[0].expect("a commander");
    act(&mut g, Action::Cast(bello));
    answer(&mut g, &[]);
    assert!(here(&g, bello));
    let shock = hand(&mut g, 0, "Shock");
    let theirs = hand(&mut g, 3, "Shock");
    let c = hand(&mut g, 0, "Will of the Jeskai");
    act(&mut g, Action::CastModal(c, 2));
    let before = hands(&g);
    let log = answer(&mut g, &[(0, Yes), (1, No), (2, No), (3, Yes)]);
    assert_eq!(seats_asked(&log, "W4cP3Offer"), [0, 1, 2, 3]);
    assert_eq!(hands(&g), [5, before[1], before[2], 5]);
    // The wheel comes first: the Shock discarded to it has flashback too.
    assert!(dead(&g, shock) && dead(&g, theirs));
    untap_all(&mut g, 0);
    assert!(!can(&g, Action::CastFlashback(theirs)));
    act(&mut g, Action::CastFlashback(shock));
    answer(&mut g, &[(0, at(2))]);
    assert_eq!(life(&g), [40, 40, 38, 40]);
    assert_eq!(g.obj(shock).zone, Zone::Exile);
}

// ---- High Perfect Morcant, Shadrix Silverquill ----

#[test]
fn high_perfect_morcant_blights_each_opponent_and_taps_three_elves() {
    let mut g = multi(4);
    let elves = [0; 3].map(|_| put(&mut g, 0, "Elvish Mystic"));
    let a = [put(&mut g, 1, "Fortress Crab"), put(&mut g, 1, "Serra Angel")];
    let b = [put(&mut g, 2, "Fortress Crab"), put(&mut g, 2, "Serra Angel")];
    let c = hand(&mut g, 0, "High Perfect Morcant");
    act(&mut g, Action::Cast(c));
    let log = answer(&mut g, &[(1, Pick(a[0])), (2, Pick(b[1]))]);
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [1, 2], "seat 3 has no creature");
    assert_eq!(
        [a[0], a[1], b[0], b[1]].map(|c| g.obj(c).counters),
        [-1, 0, 0, -1]
    );
    // Another Elf enters; then the cost: which three, or none after all.
    cast(&mut g, "Elvish Warrior", &[(1, Pick(a[0])), (2, Pick(b[0]))]);
    assert_eq!([a[0], b[0]].map(|c| g.obj(c).counters), [-2, -1]);
    untap_all(&mut g, 0);
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(
        (g.pending, kind_now(&g).as_str()),
        (Pending::Decide(0), "W4cP3TapForCost")
    );
    assert_eq!(g.legal_actions().len(), 6, "five Elves (Morcant too), or no");
    act(&mut g, Pick(elves[0]));
    assert!(!can(&g, Pick(elves[0])));
    act(&mut g, No);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(g.items.is_empty() && !g.obj(elves[0]).tapped);
    act(&mut g, Action::Activate(c, 0));
    for x in [c, elves[1], elves[2]] {
        act(&mut g, Pick(x));
    }
    assert_eq!(g.items.len(), 1);
    assert_eq!(
        [c, elves[0], elves[1], elves[2]].map(|x| g.obj(x).tapped),
        [true, false, true, true]
    );
    assert!(!can(&g, Action::Activate(c, 0)), "two untapped Elves left");
    let picks = answer(&mut g, &[]);
    assert!(!picks.is_empty(), "proliferate asks");
    // Two players: with two Elves it can't be activated.
    let mut g = game2();
    let c = put(&mut g, 0, "High Perfect Morcant");
    let own = put(&mut g, 0, "Serra Angel");
    let a = [put(&mut g, 1, "Fortress Crab"), put(&mut g, 1, "Serra Angel")];
    cast(&mut g, "Elvish Warrior", &[(1, Pick(a[1]))]);
    assert_eq!(a.map(|c| g.obj(c).counters), [0, -1]);
    assert_eq!(g.obj(own).counters, 0, "opponents only");
    assert!(!can(&g, Action::Activate(c, 0)));
}

#[test]
fn conceding_while_choosing_what_to_tap_moves_on() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "High Perfect Morcant");
    for _ in 0..3 {
        put(&mut g, 0, "Elvish Mystic");
    }
    act(&mut g, Action::Activate(c, 0));
    g.concede(0);
    assert!(g.pending.player().is_some_and(|p| p != 0));
    assert!(!g.legal_actions().is_empty());
    assert!(g.decision.is_none());
}

// Only its controller chooses (printed so).
#[test]
fn shadrix_silverquill_two_modes_two_players_or_none() {
    let at_mode = |g: &Game| matches!(g.decision, Some(Decision::ChooseMode));
    let mut g = multi(4);
    put(&mut g, 0, "Shadrix Silverquill");
    let bears = put(&mut g, 2, "Grizzly Bears");
    advance(&mut g, at_mode);
    assert_eq!(g.legal_actions(), [Mode(0), Mode(1), Mode(2), No]);
    let mut declined = g.clone();
    act(&mut declined, No);
    answer(&mut declined, &[]);
    assert!(tokens(&declined, 0, "Inkling").is_empty() && declined.obj(bears).counters == 0);
    act(&mut g, Mode(1));
    act(&mut g, at(0));
    assert!(!can(&g, at(0)), "a different player");
    act(&mut g, at(2));
    answer(&mut g, &[]);
    assert_eq!(tokens(&g, 0, "Inkling").len(), 1);
    assert_eq!(g.obj(bears).counters, 1);
    // The third pair: seat 1 draws, seat 3's creatures grow; no Inkling.
    let mut g = multi(4);
    put(&mut g, 0, "Shadrix Silverquill");
    let bears = [put(&mut g, 1, "Grizzly Bears"), put(&mut g, 3, "Grizzly Bears")];
    advance(&mut g, at_mode);
    let n = hands(&g);
    act(&mut g, Mode(2));
    act(&mut g, at(1));
    act(&mut g, at(3));
    answer(&mut g, &[]);
    assert_eq!((hands(&g)[1], life(&g)), (n[1] + 1, vec![40, 39, 40, 40]));
    assert_eq!(bears.map(|c| g.obj(c).counters), [0, 1]);
    assert!((0..4).all(|p| tokens(&g, p, "Inkling").is_empty()));
    let mut g = game2();
    put(&mut g, 0, "Shadrix Silverquill");
    advance(&mut g, at_mode);
    let n = hands(&g);
    act(&mut g, Mode(0));
    act(&mut g, at(1));
    assert_eq!(
        g.pending,
        Pending::ChooseTarget(0),
        "asked even with one player left"
    );
    assert_eq!(g.legal_actions(), [at(0)]);
    act(&mut g, at(0));
    answer(&mut g, &[]);
    assert_eq!(tokens(&g, 1, "Inkling").len(), 1);
    assert_eq!((hands(&g)[0], life(&g)), (n[0] + 1, vec![39, 40]));
}

// ---- Players who leave, and what must not change ----

#[test]
fn a_player_who_concedes_while_choosing_is_passed_over() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Mire in Misery");
    let b: Vec<[ObjId; 2]> = (1..4)
        .map(|p| [put(&mut g, p, "Grizzly Bears"), put(&mut g, p, "Serra Angel")])
        .collect();
    act(&mut g, Action::Cast(c));
    while g.decision.is_none() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::Decide(1));
    act(&mut g, Pick(b[0][0]));
    // What seat 1 chose is known to seat 2; nothing has happened yet.
    assert_eq!(g.w4cp3.choices(), [(1, b[0][0])]);
    assert!(here(&g, b[0][0]));
    assert_eq!(g.pending, Pending::Decide(2));
    g.concede(2);
    assert_eq!(
        (g.pending, kind_now(&g).as_str()),
        (Pending::Decide(3), "W4cP3Sacrifice")
    );
    act(&mut g, Pick(b[2][1]));
    assert!(dead(&g, b[0][0]) && here(&g, b[0][1]) && here(&g, b[2][0]) && dead(&g, b[2][1]));
    assert!(g.w4cp3.choices().is_empty());
}

#[test]
fn the_named_opponent_or_the_caster_concedes() {
    let mut g = multi(4);
    let t = ["Serra Angel", "Shock", "Lightning Bolt"].map(|n| top(&mut g, 0, n));
    let c = hand(&mut g, 0, "Murmurs from Beyond");
    act(&mut g, Action::Cast(c));
    while g.decision.is_none() {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, ChoosePlayer(3));
    assert_eq!(g.pending, Pending::Decide(3));
    let mut h = g.clone();
    g.concede(3);
    assert_eq!(
        (g.pending, kind_now(&g).as_str()),
        (Pending::Decide(0), "W4cP3Opponent")
    );
    answer(&mut g, &[(0, ChoosePlayer(1)), (1, Pick(t[1]))]);
    assert!(dead(&g, t[1]));
    // The caster leaves: the spell is gone with them.
    h.concede(0);
    assert!(h.decision.is_none() && !h.legal_actions().is_empty());
    assert!(h.pending.player().is_some_and(|p| p != 0));
    advance(&mut h, |g| g.turn == 4 && g.step == Step::Main1); // and the game goes on
    assert_eq!(h.active, 1);
}

#[test]
fn a_concession_takes_its_cards_out_of_an_open_choice() {
    let open = |g: &mut Game, name: &str| {
        let c = hand(g, 0, name);
        act(g, Action::Cast(c));
        while g.decision.is_none() {
            act(g, Action::PassPriority);
        }
    };
    // Seat 1 is choosing when seat 2 leaves: asked again, without seat 2's creature.
    let mut g = multi(4);
    let gone = put(&mut g, 2, "Serra Angel");
    let c = [put(&mut g, 3, "Grizzly Bears"), put(&mut g, 3, "Memnite")];
    open(&mut g, "Sadistic Shell Game");
    assert!(can(&g, Pick(gone)));
    g.concede(2);
    assert_eq!(g.pending, Pending::Decide(1));
    assert_eq!(g.legal_actions(), [Pick(c[0]), Pick(c[1])]);
    let log = answer(&mut g, &[(1, Pick(c[0])), (3, Pick(c[0])), (0, Pick(c[0]))]);
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [1, 3, 0]);
    assert!(dead(&g, c[0]) && here(&g, c[1]));
    // Seat 1 has chosen and leaves while seat 2 chooses: their card goes with them.
    let mut g = multi(4);
    let a = [
        graveyard(&mut g, 1, "Grizzly Bears"),
        graveyard(&mut g, 1, "Serra Angel"),
    ];
    let b = [
        graveyard(&mut g, 2, "Grizzly Bears"),
        graveyard(&mut g, 2, "Serra Angel"),
    ];
    open(&mut g, "Dredge the Mire");
    act(&mut g, Pick(a[1]));
    g.concede(1);
    assert_eq!(g.pending, Pending::Decide(2));
    answer(&mut g, &[(2, Pick(b[0]))]);
    assert!(!here(&g, a[1]) && here(&g, b[0]));
}

/// The two decisions this lane answers beside its own are as before for every other card.
/// Passes priority until a decision is asked.
fn until_asked(g: &mut Game) {
    let mut guard = 0;
    while g.decision.is_none() {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// Plays on to the combat damage step with a trigger on the stack.
fn to_damage(g: &mut Game) {
    advance(g, |g| g.step == Step::CombatDamage && !g.items.is_empty());
}

// Seat 0's spells and abilities resolve on seat 2's turn (as if cast with flash), where "from the
// active player" (2, 3, 0, 1) and "from you" or "from the next opponent" are different orders.
#[test]
fn the_order_on_another_players_turn() {
    let from_active = [2, 3, 1];
    for (name, order) in [
        ("Rejoin the Fight", vec![1, 2, 3]),
        ("Manifold Insights", vec![1, 2, 3]),
        ("Dredge the Mire", from_active.to_vec()),
        ("Mire in Misery", from_active.to_vec()),
        ("Druid of Purification", vec![0, 1, 2, 3]),
        ("Fortunate Few", vec![0, 2, 3, 1]), // you, then from the player whose turn it is
        ("Divine Reckoning", vec![2, 3, 0, 1]),
        ("Sadistic Shell Game", vec![1, 2, 3, 0]),
    ] {
        let mut g = multi(4);
        for p in 0..4 {
            for c in ["Grizzly Bears", "Serra Angel", "Sol Ring"] {
                put(&mut g, p, c);
            }
            for _ in 0..5 {
                graveyard(&mut g, p, "Savannah Lions");
                top(&mut g, p, "Memnite");
            }
        }
        let c = hand(&mut g, 0, name);
        act(&mut g, Action::Cast(c));
        g.active = 2;
        let log = answer(&mut g, &[]);
        let asked: Vec<usize> = log
            .iter()
            .filter(|a| a.kind.starts_with("W4cP3"))
            .map(|a| a.seat)
            .collect();
        assert_eq!(asked, order, "{name}");
    }
}

// CR 508.5, 510.3a: the trigger's player stays the same once the attacker is gone. Seat 1 is next in
// turn order and would be asked if the engine had to guess.
#[test]
fn the_defending_player_is_known_once_the_attacker_is_gone() {
    // Killmonger tramples over a deathtouch blocker and dies.
    let mut g = multi(4);
    let km = put(&mut g, 0, "Killmonger, Ruthless Usurper");
    let cards = [1, 2, 3].map(|p| [put(&mut g, p, "Sol Ring"), put(&mut g, p, "Arcane Signet")]);
    let rats = put(&mut g, 2, "Typhoid Rats");
    attack(&mut g, km, 2);
    answer(&mut g, &[]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(2)));
    act(
        &mut g,
        Action::Block {
            blocker: rats,
            attacker: km,
        },
    );
    act(&mut g, Action::FinishBlocks);
    to_damage(&mut g);
    assert!(dead(&g, km) && g.players[2].life < 40);
    let log = answer(&mut g, &[(2, Pick(cards[1][1]))]);
    assert_eq!(seats_asked(&log, "W4cP3Sacrifice"), [2]);
    assert!(dead(&g, cards[1][1]) && here(&g, cards[1][0]));
    assert!([cards[0], cards[2]].concat().iter().all(|&c| here(&g, c)));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    // Drana is killed with her trigger waiting.
    let mut g = multi(4);
    let drana = put(&mut g, 0, "Drana, the Last Bloodchief");
    let own = [
        graveyard(&mut g, 0, "Grizzly Bears"),
        graveyard(&mut g, 0, "Serra Angel"),
    ];
    attack(&mut g, drana, 2);
    let log = cast(&mut g, "Murder", &[(0, on_card(drana)), (2, Pick(own[0]))]);
    assert_eq!(seats_asked(&log, "W4cP3Pick"), [2]);
    assert!(dead(&g, drana) && here(&g, own[0]) && dead(&g, own[1]));
    // The Shuttle is destroyed; what you take still attacks that player.
    let mut g = multi(4);
    let shuttle = put(&mut g, 0, "Midnight Crusader Shuttle");
    let crew = put(&mut g, 0, "Colossal Dreadmaw");
    put(&mut g, 1, "Grizzly Bears");
    let a = [put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Serra Angel")];
    act(&mut g, Action::ActivateWith(shuttle, 0, crew));
    answer(&mut g, &[]);
    attack(&mut g, shuttle, 2);
    let answers = [(0, on_card(shuttle)), (2, Mode(1)), (0, Pick(a[1]))];
    let log = cast(&mut g, "Disenchant", &answers);
    assert_eq!(seats_asked(&log, "W4cP3Villainous"), [2]);
    assert!(dead(&g, shuttle) && g.obj(a[1]).controller == 0);
    assert!(g.combat.as_ref().unwrap().attacked.contains(&(a[1], 2)));
}

// Removed from combat but still on the battlefield: the pump counts the same player's artifacts.
#[test]
fn killmonger_removed_from_combat_counts_the_player_he_attacked() {
    let mut g = multi(4);
    let km = put(&mut g, 0, "Killmonger, Ruthless Usurper");
    for _ in 0..3 {
        put(&mut g, 1, "Ornithopter");
    }
    put(&mut g, 2, "Sol Ring");
    attack(&mut g, km, 2);
    let combat = g.combat.as_mut().unwrap();
    combat.attackers.clear();
    combat.attacked.clear();
    answer(&mut g, &[]);
    assert_eq!(g.power(km), 4);
}

// The damage takes seat 2 out of the game before the trigger resolves.
#[test]
fn the_damaged_player_is_out_before_the_trigger_resolves() {
    let mut g = multi(4);
    let km = put(&mut g, 0, "Killmonger, Ruthless Usurper");
    let others: Vec<ObjId> = [1, 1, 3, 3].map(|p| put(&mut g, p, "Sol Ring")).to_vec();
    for _ in 0..2 {
        put(&mut g, 2, "Memnite");
    }
    g.players[2].life = 1;
    attack(&mut g, km, 2);
    to_damage(&mut g);
    assert!(g.players[2].lost);
    assert!(answer(&mut g, &[]).is_empty(), "nobody sacrifices in their place");
    assert!(others.iter().all(|&c| here(&g, c)));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    // A villainous choice is made by another opponent, named by you (CR 800.4g); "they" are gone.
    for choice in [Mode(0), Mode(1)] {
        let mut g = multi(4);
        let base = put(&mut g, 0, "Damocles Base, Sword of Kang");
        let crew = put(&mut g, 0, "Colossal Dreadmaw");
        let bears = [1, 3].map(|p| put(&mut g, p, "Grizzly Bears"));
        g.players[2].life = 1;
        act(&mut g, Action::ActivateWith(base, 0, crew));
        answer(&mut g, &[]);
        attack(&mut g, base, 2);
        to_damage(&mut g);
        assert!(g.players[2].lost);
        let (had, gone) = (hands(&g)[0], g.players[2].life);
        let log = answer(&mut g, &[(0, ChoosePlayer(3)), (3, choice)]);
        assert_eq!(seats_asked(&log, "W4cP3Opponent"), [0]);
        assert_eq!(seats_asked(&log, "W4cP3Villainous"), [3]);
        let drawn = if choice == Mode(1) { 2 } else { 0 };
        assert_eq!(hands(&g)[0], had + drawn);
        assert_eq!(life(&g), [40, 40, gone, 40], "the stand-in pays nothing");
        assert!(bears.iter().all(|&c| here(&g, c)));
    }
}

// CR 800.4g: the one chooser concedes at the question; you name another opponent, who chooses.
#[test]
fn a_lone_chooser_who_concedes_is_replaced() {
    let asked = |g: &mut Game, kind: &str| {
        until_asked(g);
        assert_eq!((g.pending, kind_now(g).as_str()), (Pending::Decide(2), kind));
        g.concede(2);
        assert_eq!(
            (g.pending, kind_now(g).as_str()),
            (Pending::Decide(0), "W4cP3Opponent")
        );
        assert_eq!(g.legal_actions(), [ChoosePlayer(1), ChoosePlayer(3)]);
    };
    // Terrapact Intimidator: either answer.
    for (seat, a, landers, counters) in [(1, Yes, 2, 0), (3, No, 0, 2)] {
        let mut g = multi(4);
        let c = hand(&mut g, 0, "Terrapact Intimidator");
        act(&mut g, Action::Cast(c));
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, at(2));
        asked(&mut g, "W4cP3Offer");
        let log = answer(&mut g, &[(0, ChoosePlayer(seat)), (seat, a)]);
        assert_eq!(seats_asked(&log, "W4cP3Offer"), [seat]);
        assert_eq!(
            (tokens(&g, 0, "Lander").len(), g.obj(c).counters),
            (landers, counters)
        );
    }
    // Combustible Gearhulk: the stand-in declines, and the damage was meant for the one who left.
    let mut g = multi(4);
    for _ in 0..3 {
        top(&mut g, 0, "Serra Angel");
    }
    let c = hand(&mut g, 0, "Combustible Gearhulk");
    act(&mut g, Action::Cast(c));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, at(2));
    asked(&mut g, "W4cP3Offer");
    answer(&mut g, &[(0, ChoosePlayer(3)), (3, No)]);
    assert_eq!([0, 1, 3].map(|p| g.players[p].life), [40; 3]);
    assert_eq!(g.players[0].graveyard.len(), 3);
    // Drana.
    let mut g = multi(4);
    let drana = put(&mut g, 0, "Drana, the Last Bloodchief");
    let own = [
        graveyard(&mut g, 0, "Grizzly Bears"),
        graveyard(&mut g, 0, "Serra Angel"),
    ];
    attack(&mut g, drana, 2);
    asked(&mut g, "W4cP3Pick");
    answer(&mut g, &[(0, ChoosePlayer(3)), (3, Pick(own[1]))]);
    assert!(dead(&g, own[0]) && here(&g, own[1]));
    // Damocles Base.
    let mut g = multi(4);
    let base = put(&mut g, 0, "Damocles Base, Sword of Kang");
    let crew = put(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::ActivateWith(base, 0, crew));
    answer(&mut g, &[]);
    attack(&mut g, base, 2);
    to_damage(&mut g);
    asked(&mut g, "W4cP3Villainous");
    let had = hands(&g)[0];
    answer(&mut g, &[(0, ChoosePlayer(1)), (1, Mode(1))]);
    assert_eq!(hands(&g)[0], had + 2);
    assert_eq!([0, 1, 3].map(|p| g.players[p].life), [40; 3]);
}

// With no creature card for Drana, nobody is named in place of a defending player who left.
#[test]
fn nobody_is_named_when_there_is_nothing_to_choose() {
    let mut g = multi(4);
    let drana = put(&mut g, 0, "Drana, the Last Bloodchief");
    attack(&mut g, drana, 2);
    g.concede(2);
    assert!(answer(&mut g, &[]).is_empty());
}

// CR 701.20a: revealed cards are known to everyone, so a search copy keeps them as they are.
#[test]
fn a_search_copy_keeps_the_revealed_cards() {
    let names = ["Serra Angel", "Shock", "Lightning Bolt", "Memnite", "Sol Ring"];
    let mut g = multi(4);
    let t = names.map(|n| top(&mut g, 0, n));
    let kept = |g: &Game, viewer: usize| {
        for seed in 0..8 {
            let mut h = g.clone();
            h.determinize(viewer, seed);
            for (&c, name) in t.iter().zip(names) {
                assert_eq!(h.def_of(c).name, name, "viewer {viewer}, seed {seed}");
            }
        }
    };
    let c = hand(&mut g, 0, "Fact or Fiction");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g);
    assert_eq!(kind_now(&g), "W4cP3Opponent");
    kept(&g, 0);
    act(&mut g, ChoosePlayer(1));
    assert_eq!(kind_now(&g), "SplitPiles");
    kept(&g, 1);
    for _ in 0..5 {
        act(&mut g, Yes);
    }
    assert_eq!(kind_now(&g), "ChoosePile");
    kept(&g, 0);
}

// What a view can show of an open choice (`Game::w4cp3_shown`).
#[test]
fn an_open_choice_shows_its_cards_choices_and_kind() {
    let mut g = multi(4);
    assert!(g.w4cp3_shown().is_none());
    let t = ["Serra Angel", "Shock", "Lightning Bolt", "Memnite"].map(|n| top(&mut g, 0, n));
    let c = hand(&mut g, 0, "Manifold Insights");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g);
    act(&mut g, Pick(t[1]));
    let s = g.w4cp3_shown().unwrap();
    assert_eq!(s.cards.len(), 10, "the lands too");
    assert!(t.iter().all(|c| s.cards.contains(c)));
    assert_eq!((s.choices, s.seat), (vec![(1, t[1])], Some(2)));
    assert_eq!(s.kind.as_deref(), Some("nonland"));
    answer(&mut g, &[]);
    assert!(g.w4cp3_shown().is_none() && g.w4cp3.cards().is_empty());
    // Tragic Arrogance: the kind, and for whom.
    let mut g = multi(4);
    for name in ["Sol Ring", "Arcane Signet", "Grizzly Bears", "Serra Angel"] {
        put(&mut g, 3, name);
    }
    let c = hand(&mut g, 0, "Tragic Arrogance");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g);
    for kind in ["artifact", "creature"] {
        let s = g.w4cp3_shown().unwrap();
        assert_eq!((s.kind.as_deref(), s.seat), (Some(kind), Some(3)));
        let a = first(&g);
        act(&mut g, a);
    }
    // Seize the Spotlight: the answers so far.
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Seize the Spotlight");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g);
    act(&mut g, Mode(1));
    let s = g.w4cp3_shown().unwrap();
    assert_eq!((s.answers, s.seat, s.kind), (vec![(1, 1)], Some(2), None));
}

// Whatever is being chosen, a view gets no card that isn't public: only what the effect itself
// revealed may still be in a library, and nothing in a hand.
#[test]
fn an_open_choice_never_shows_a_hidden_card() {
    // The card, and how many cards it reveals from the top of seat 0's library.
    for (name, revealed) in [
        ("Manifold Insights", 10),
        ("Fact or Fiction", 5),
        ("Sphinx of Uthuun", 5),
        ("Murmurs from Beyond", 3),
        ("Boneyard Parley", 0),
        ("Rejoin the Fight", 0),
        ("Dredge the Mire", 0),
        ("Skullwinder", 0),
        ("Tempt with Immortality", 0),
        ("Tempt with Glory", 0),
        ("Seize the Spotlight", 0),
        ("Snort", 0),
        ("Terrapact Intimidator", 0),
        ("Combustible Gearhulk", 0),
        ("Druid of Purification", 0),
        ("Fortunate Few", 0),
        ("Sadistic Shell Game", 0),
        ("Highcliff Felidar", 0),
        ("Mire in Misery", 0),
        ("Syphon Flesh", 0),
        ("Tribute to Hunger", 0),
        ("Tragic Arrogance", 0),
        ("Divine Reckoning", 0),
        ("Slaughter the Strong", 0),
        ("Stick Together", 0),
        ("Planetary Annihilation", 0),
        ("Plargg and Nassari", 0),
        ("Drana, the Last Bloodchief", 0),
        ("Damocles Base, Sword of Kang", 0),
    ] {
        let mut g = multi(4);
        for p in 0..4 {
            for c in ["Grizzly Bears", "Grizzly Bears", "Sol Ring", "Sol Ring"] {
                put(&mut g, p, c);
            }
            if name == "Stick Together" {
                put(&mut g, p, "Elvish Warrior"); // Bears can't be in a party
            }
            if name == "Planetary Annihilation" {
                for _ in 0..3 {
                    put(&mut g, p, "Forest");
                }
            }
            for _ in 0..5 {
                graveyard(&mut g, p, "Savannah Lions");
                top(&mut g, p, "Memnite");
                hand(&mut g, p, "Shock");
            }
        }
        let library = &g.players[0].library;
        let known = library[library.len() - revealed..].to_vec();
        match name {
            "Plargg and Nassari" => {
                put(&mut g, 0, name);
                upkeep(&mut g, 7, 0);
            }
            "Drana, the Last Bloodchief" => {
                let c = put(&mut g, 0, name);
                attack(&mut g, c, 2);
            }
            "Damocles Base, Sword of Kang" => {
                let c = put(&mut g, 0, name);
                let crew = put(&mut g, 0, "Colossal Dreadmaw");
                act(&mut g, Action::ActivateWith(c, 0, crew));
                answer(&mut g, &[]);
                attack(&mut g, c, 2);
                to_damage(&mut g);
            }
            _ => {
                let c = hand(&mut g, 0, name);
                act(&mut g, Action::Cast(c));
            }
        }
        let (mut open, mut most) = (0, 0);
        run(&mut g, |g| {
            if let Some(s) = g.w4cp3_shown() {
                open += 1;
                most = most.max(s.cards.len());
                let cards = s.cards.iter().chain(s.choices.iter().map(|e| &e.1));
                for &c in cards {
                    let zone = g.obj(c).zone;
                    let public = matches!(zone, Zone::Battlefield | Zone::Graveyard | Zone::Exile);
                    assert!(public || known.contains(&c), "{name}: {c:?} in {zone:?}");
                    assert!(!g.obj(c).face_down, "{name}");
                }
            }
            first(g)
        });
        assert!(open > 0, "{name} asked nothing");
        assert!(most >= revealed, "{name} shows all it revealed");
        assert!(
            g.w4cp3_shown().is_none(),
            "{name}: nothing left once it has resolved"
        );
    }
}

// "Another Elf you control enters": a changeling is one, though it isn't printed.
#[test]
fn high_perfect_morcant_sees_a_changeling_enter() {
    let mut g = multi(4);
    put(&mut g, 0, "High Perfect Morcant");
    let a = [put(&mut g, 1, "Fortress Crab"), put(&mut g, 1, "Serra Angel")];
    let b = [put(&mut g, 2, "Fortress Crab"), put(&mut g, 2, "Serra Angel")];
    cast(&mut g, "Universal Automaton", &[(1, Pick(a[0])), (2, Pick(b[1]))]);
    let minus = [a[0], a[1], b[0], b[1]].map(|c| g.obj(c).counters);
    assert_eq!(minus, [-1, 0, 0, -1]);
    cast(&mut g, "Memnite", &[]);
    assert_eq!(g.obj(a[0]).counters, -1, "a Construct is no Elf");
}

// CR 800.4a: an Elf already picked leaves with its owner, so another has to be tapped.
#[test]
fn an_elf_that_left_doesnt_pay() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "High Perfect Morcant");
    let own = [0; 3].map(|_| put(&mut g, 0, "Elvish Mystic"));
    let borrowed = put(&mut g, 2, "Elvish Mystic");
    g.objects[borrowed.0 as usize].controller = 0;
    act(&mut g, Action::Activate(c, 0));
    act(&mut g, Pick(borrowed));
    act(&mut g, Pick(own[0]));
    g.concede(2);
    assert_eq!(g.pending, Pending::Decide(0));
    assert!(!can(&g, Pick(borrowed)));
    act(&mut g, Pick(own[1]));
    assert_eq!(g.pending, Pending::Decide(0), "only two so far");
    assert!(g.items.is_empty() && own.iter().all(|&x| !g.obj(x).tapped));
    act(&mut g, Pick(own[2]));
    assert_eq!(g.items.len(), 1);
    assert!(own.iter().all(|&x| g.obj(x).tapped) && !g.obj(c).tapped);
}

#[test]
fn existing_piles_and_modal_triggers_are_unchanged() {
    // This lane's piles first, so anything they left behind would show.
    let mut g = game2();
    cast(&mut g, "Fact or Fiction", &[(1, Yes), (0, Yes)]);
    // Curator of Destinies (the older piles effect): its controller separates, the opponent chooses.
    let (n, yard) = (hands(&g)[0], g.players[0].graveyard.len());
    let names = ["Serra Angel", "Shock", "Lightning Bolt", "Memnite", "Sol Ring"];
    let mut t = names.map(|n| top(&mut g, 0, n));
    t.reverse(); // the top card first
    let answers = [(0, Yes), (0, Yes), (0, No), (0, No), (0, No), (1, Yes)];
    let log = cast(&mut g, "Curator of Destinies", &answers);
    assert_eq!(seats_asked(&log, "SplitPiles"), [0; 5]);
    assert_eq!(seats_asked(&log, "ChoosePile"), [1]);
    assert_eq!([t[0], t[1]].map(|c| g.obj(c).zone), [Zone::Hand; 2]);
    assert!(t[2..].iter().all(|&c| dead(&g, c)));
    assert_eq!((hands(&g)[0], g.players[0].graveyard.len()), (n + 2, yard + 3));
    // An older modal trigger at the same moment as Shadrix's can't be declined.
    let mut g = game2();
    let henrika = put(&mut g, 0, "Henrika Domnathi // Henrika, Infernal Seer");
    advance(&mut g, |g| matches!(g.decision, Some(Decision::ChooseMode)));
    assert_eq!(g.legal_actions(), [Mode(0), Mode(1), Mode(2)]);
    let n = hands(&g)[0];
    act(&mut g, Mode(1));
    answer(&mut g, &[]);
    assert!(here(&g, henrika));
    assert_eq!((hands(&g)[0], life(&g)), (n + 1, vec![39, 40]));
    // Only this lane's cards have its flags and effects.
    let defs = &set("CMD").unwrap().defs;
    let names = |f: &dyn Fn(&bolt_core::CardDef) -> bool| -> Vec<&'static str> {
        defs.iter().filter(|d| f(d)).map(|d| d.name.as_str()).collect()
    };
    assert_eq!(names(&|d| d.lp_pb.w4c_p3_may_decline), ["Shadrix Silverquill"]);
    let taps = names(&|d| d.activated.iter().any(|a| a.w4c_p3_tap.is_some()));
    assert_eq!(taps, ["High Perfect Morcant"]);
    // Push 5 card lanes that borrow this lane's pieces: Call to the Grave (w5_r); Merrow Bonegnawer (w5_ah).
    let borrowers = [
        "Call to the Grave",
        "Merrow Bonegnawer",
        "Consuming Vapors",
        "Pick Your Poison",
        "Tell Me What You See", // w5_kwt1: an opponent's offer
    ];
    let lane = names(&|d| format!("{d:?}").contains("LaneW4cP3") && !borrowers.contains(&d.name.as_str()));
    for name in borrowers {
        assert!(format!("{:?}", defs[cid(name)]).contains("LaneW4cP3"), "{name}");
    }
    let scripted = bolt_cards::scripts::W4_C_P3_SCRIPTED;
    assert_eq!(lane.len(), scripted.len());
    assert!(lane.iter().all(|n| scripted.contains(n)), "{lane:?}");
}
