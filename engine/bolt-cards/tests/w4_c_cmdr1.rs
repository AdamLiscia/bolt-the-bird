//! Push 4 core, lane cmdr1: precon commanders no other lane had. Scripts in src/scripts/w4_c_cmdr1.rs, the
//! engine's pieces in bolt-core/src/game/w4c_cmdr1.rs. Helpers copied from tests/w3_c_a.rs.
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
    game_led_by(n, k, "Bello, Bard of the Brambles")
}

/// `game_with` with `leader` as seat 0's commander.
fn game_led_by(n: usize, k: usize, leader: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n)
        .map(|p| vec![cid(if p == 0 { leader } else { names[p % 2] })])
        .collect();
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

/// Passes until attackers are declared, then attacks `q` with `attackers` and resolves the attack
/// triggers with `f`. Still in the declare attackers step.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

fn cast_x(g: &mut Game, card: ObjId, x: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastX(card, x));
    run(g, f);
}

/// Activates `id`'s ability `n`, answering with `f`, and resolves it.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn put_n(g: &mut Game, p: usize, name: &str, n: usize) -> Vec<ObjId> {
    (0..n).map(|_| put(g, p, name)).collect()
}

/// `game_n` with `name` as seat 0's commander, in the command zone; the game and the commander.
fn game_as(n: usize, name: &str) -> (Game, ObjId) {
    let mut g = game_led_by(n, 5, name);
    g.multi_combat = n > 2;
    let c = g.commanders[0].expect("a commander");
    assert_eq!(g.obj(c).zone, Zone::Command);
    (g, c)
}

fn untap_all(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Casts `name` from the command zone for its mana value, then again for {2} more (CR 903.8).
/// It's on the battlefield afterwards, able to attack.
fn from_command_zone(n: usize, name: &str, mana_value: usize) -> (Game, ObjId) {
    let (mut g, c) = game_as(n, name);
    for tax in [0, 2] {
        untap_all(&mut g, 0);
        let before = untapped_lands(&g, 0);
        cast_with(&mut g, c, first);
        assert_eq!(g.obj(c).zone, Zone::Battlefield, "{name}");
        assert_eq!(before - untapped_lands(&g, 0), mana_value + tax, "{name}");
        if tax == 0 {
            g.move_card(c, Zone::Command);
            assert_eq!(g.obj(c).zone, Zone::Command, "{name}");
        }
    }
    untap_all(&mut g, 0);
    g.objects[c.0 as usize].since_turn = 0;
    (g, c)
}

/// Puts `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    assert_eq!(g.players[p].library.last(), Some(&c));
    c
}

/// A token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let s = set("CMD").unwrap();
    let def = (0..s.defs.len())
        .find(|&i| s.defs[i].token && s.defs[i].name == name)
        .unwrap_or_else(|| panic!("no {name} token"));
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// To the end step of the turn under way, its triggers on the stack or asking for targets.
fn to_end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

#[test]
fn every_lane_w4_c_cmdr1_card_is_supported() {
    let missing: Vec<&&str> = bolt_cards::scripts::W4_C_CMDR1_SCRIPTED
        .iter()
        .filter(|n| !set("CMD").unwrap().supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

// ---------------------------------------------------------------- Yennett, Cryptic Sovereign

#[test]
fn yennett_casts_an_odd_top_card_free_or_draws_it() {
    for n in [2, 4] {
        let (g0, yennett) = from_command_zone(n, "Yennett, Cryptic Sovereign", 5);
        let k = g0.keywords(yennett);
        assert!(k.has(Keywords::FLYING) && k.has(Keywords::VIGILANCE) && k.has(Keywords::MENACE));

        // Odd (1), cast: free, and no card drawn.
        let mut g = g0.clone();
        let lions = on_top(&mut g, 0, "Savannah Lions");
        let (before, lands) = (hands(&g), untapped_lands(&g, 0));
        attack(&mut g, &[yennett], n - 1, first);
        assert_eq!(g.pending, Pending::FreeCast(0), "{n} seats");
        assert!(g.legal_actions().contains(&Action::Cast(lions)));
        act(&mut g, Action::Cast(lions));
        run(&mut g, first);
        assert_eq!(g.obj(lions).zone, Zone::Battlefield);
        assert_eq!((hands(&g), untapped_lands(&g, 0)), (before.clone(), lands));

        // Odd, not cast: drawn, not put on the bottom.
        let mut g = g0.clone();
        let lions = on_top(&mut g, 0, "Savannah Lions");
        attack(&mut g, &[yennett], n - 1, first);
        assert_eq!(g.pending, Pending::FreeCast(0));
        act(&mut g, Action::PassPriority);
        run(&mut g, first);
        assert_eq!(g.obj(lions).zone, Zone::Hand);
        assert_eq!(hands(&g)[0], before[0] + 1, "one card");
        assert_eq!(hands(&g)[1..], before[1..]);
    }
}

#[test]
fn yennett_draws_an_even_card_or_a_land_without_asking() {
    for n in [2, 4] {
        for name in ["Grizzly Bears", "Plains"] {
            let mut g = multi(n);
            let yennett = put(&mut g, 0, "Yennett, Cryptic Sovereign");
            let top = on_top(&mut g, 0, name);
            let before = hands(&g)[0];
            attack(&mut g, &[yennett], n - 1, first);
            assert!(!matches!(g.pending, Pending::FreeCast(_)), "{name}");
            assert_eq!(g.obj(top).zone, Zone::Hand, "{name}");
            assert_eq!(hands(&g)[0], before + 1);
        }
    }
}

#[test]
fn a_spell_that_yennett_cast_and_that_is_countered_still_counts_as_cast() {
    for n in [2, 4] {
        let mut g = multi(n);
        let yennett = put(&mut g, 0, "Yennett, Cryptic Sovereign");
        let lions = on_top(&mut g, 0, "Savannah Lions");
        let counter = hand(&mut g, 1, "Counterspell");
        let before = hands(&g)[0];
        attack(&mut g, &[yennett], 1, first);
        act(&mut g, Action::Cast(lions));
        assert_eq!(g.obj(lions).zone, Zone::Stack);
        while g.pending != Pending::Priority(1) {
            act(&mut g, Action::PassPriority);
        }
        cast_with(&mut g, counter, pick(vec![Target::Object(lions)]));
        assert_eq!(g.obj(lions).zone, Zone::Graveyard, "countered, {n} seats");
        assert_eq!(hands(&g)[0], before, "no card for a spell that was cast");
    }
}

#[test]
fn rashmi_and_descendants_path_keep_their_own_endings_next_to_yennett() {
    // Rashmi's uncast card goes to the hand once, with no draw besides it.
    let mut g = multi(2);
    put(&mut g, 0, "Yennett, Cryptic Sovereign");
    put(&mut g, 0, "Rashmi, Eternities Crafter");
    let lions = on_top(&mut g, 0, "Savannah Lions");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let library = g.players[0].library.len();
    act(&mut g, Action::Cast(bears));
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(_)));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.obj(lions).zone, Zone::Hand);
    assert_eq!(g.players[0].library.len(), library - 1, "only that card moved");
}

// ---------------------------------------------------------------- Teferi, Temporal Archmage

#[test]
fn teferi_looks_at_two_and_untaps_up_to_four() {
    for n in [2, 4] {
        let (g0, teferi) = from_command_zone(n, "Teferi, Temporal Archmage", 6);
        assert_eq!(g0.obj(teferi).loyalty, 5);

        let mut g = g0.clone();
        let under = on_top(&mut g, 0, "Grizzly Bears");
        let top = on_top(&mut g, 0, "Savannah Lions");
        act(&mut g, Action::Loyalty(teferi, 0));
        run(&mut g, |g| {
            let l = g.legal_actions();
            let want = Action::Pick(under);
            if l.contains(&want) {
                want
            } else {
                l[0]
            }
        });
        assert_eq!(g.obj(teferi).loyalty, 6);
        assert_eq!((g.obj(under).zone, g.obj(top).zone), (Zone::Hand, Zone::Library));
        assert_eq!(g.players[0].library.first(), Some(&top), "on the bottom");

        // Any permanents: a land, a creature, an opponent's.
        let mut g = g0.clone();
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, n - 1, "Sol Ring");
        let lands: Vec<ObjId> = named(&g, 0, "Island").into_iter().take(3).collect();
        for &x in lands.iter().chain([&bears, &theirs]) {
            g.objects[x.0 as usize].tapped = true;
        }
        act(&mut g, Action::Loyalty(teferi, 1));
        let mut want = vec![lands[0], lands[1], bears, theirs].into_iter();
        run(&mut g, |_| {
            Action::Target(obj_target(want.next().expect("four targets")))
        });
        assert_eq!(g.obj(teferi).loyalty, 4);
        for x in [lands[0], lands[1], bears, theirs] {
            assert!(!g.obj(x).tapped);
        }
        assert!(g.obj(lands[2]).tapped, "four at most");
    }
}

fn obj_target(x: ObjId) -> Target {
    Target::Object(x)
}

#[test]
fn teferis_emblem_opens_loyalty_abilities_on_every_players_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let teferi = put(&mut g, 0, "Teferi, Temporal Archmage");
        let mine = put(&mut g, 0, "Freyalise, Llanowar's Fury");
        let theirs = put(&mut g, 1, "Freyalise, Llanowar's Fury");
        let use_ = |x| Action::Loyalty(x, 0);

        // Without the emblem: not with a spell on the stack, not on another player's turn.
        let mut h = g.clone();
        let bears = hand(&mut h, 0, "Grizzly Bears");
        act(&mut h, Action::Cast(bears));
        assert!(!h.legal_actions().contains(&use_(mine)));

        g.objects[teferi.0 as usize].loyalty = 10;
        act(&mut g, Action::Loyalty(teferi, 2));
        run(&mut g, first);
        assert_ne!(g.obj(teferi).zone, Zone::Battlefield, "ten counters paid");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(bears));
        assert!(
            g.legal_actions().contains(&use_(mine)),
            "with a spell on the stack"
        );
        act(&mut g, use_(mine));
        run(&mut g, first);
        assert!(!g.legal_actions().contains(&use_(mine)), "once each turn");

        // On each other player's turn, once more; only for the emblem's owner.
        for q in 1..n {
            advance(&mut g, |g| {
                g.active == q && g.step == Step::Upkeep && g.pending == Pending::Priority(0)
            });
            let before = g.obj(mine).loyalty;
            assert!(g.legal_actions().contains(&use_(mine)), "seat {q}'s turn");
            assert!(!g.legal_actions().contains(&use_(theirs)));
            act(&mut g, use_(mine));
            run(&mut g, first);
            assert_eq!(g.obj(mine).loyalty, before + 2);
        }
        advance(&mut g, |g| {
            g.active == 0 && g.step == Step::Upkeep && g.pending == Pending::Priority(1)
        });
        assert!(!g.legal_actions().contains(&use_(theirs)), "seat 1 has no emblem");
    }
}

// ---------------------------------------------------------------- Commodore Guff

#[test]
fn commodore_guff_adds_loyalty_to_another_walker_at_your_end_step() {
    for n in [2, 4] {
        let (mut g, guff) = from_command_zone(n, "Commodore Guff", 4);
        let other = put(&mut g, 0, "Freyalise, Llanowar's Fury");
        let theirs = put(&mut g, n - 1, "Freyalise, Llanowar's Fury");
        let loyalty = |g: &Game, x: ObjId| g.obj(x).loyalty;
        let before = (loyalty(&g, guff), loyalty(&g, other), loyalty(&g, theirs));
        assert_eq!(before.0, 5);
        to_end_step(&mut g);
        assert_eq!(
            object_targets(&g),
            vec![other],
            "another planeswalker you control"
        );
        run(&mut g, first);
        assert_eq!(
            (loyalty(&g, guff), loyalty(&g, other), loyalty(&g, theirs)),
            (before.0, before.1 + 1, before.2)
        );
        // Not at another player's end step.
        advance(&mut g, |g| g.active == 1 && g.step == Step::End);
        run(&mut g, first);
        assert_eq!(loyalty(&g, other), before.1 + 1);
    }
}

#[test]
fn commodore_guffs_wizards_pay_only_for_planeswalker_spells() {
    for n in [2, 4] {
        let mut g = multi(n);
        let guff = put(&mut g, 0, "Commodore Guff");
        act(&mut g, Action::Loyalty(guff, 0));
        run(&mut g, first);
        assert_eq!(g.obj(guff).loyalty, 6);
        let made = tokens(&g, 0, "Wizard");
        assert_eq!(made.len(), 1);
        let w = made[0];
        assert_eq!((g.power(w), g.toughness(w)), (1, 1));
        assert_eq!(g.colors_of(w), [false, false, false, true, false], "red");
        assert!(g.has_subtype(w, "Wizard"));

        // Three Wizards and no other mana: {1}{R}{R} for Chandra, but nothing for Shock or equip.
        g.objects[w.0 as usize].since_turn = 0;
        for _ in 0..2 {
            let same = g.obj(w).def; // other cards make other Wizards
            let more = g.add_card(0, same, Zone::Battlefield);
            g.objects[more.0 as usize].since_turn = 0;
        }
        for x in g.permanents(0).collect::<Vec<_>>() {
            if g.types_of(x).land {
                g.objects[x.0 as usize].tapped = true;
            }
        }
        let chandra = hand(&mut g, 0, "Chandra, Dressed to Kill");
        let shock = hand(&mut g, 0, "Shock");
        let sword = put(&mut g, 0, "Bonesplitter");
        let l = g.legal_actions();
        assert!(l.contains(&Action::Cast(chandra)));
        assert!(!l.contains(&Action::Cast(shock)));
        assert!(!l.contains(&Action::Activate(sword, 0)));
        cast_with(&mut g, chandra, first);
        assert_eq!(g.obj(chandra).zone, Zone::Battlefield);
        assert!(tokens(&g, 0, "Wizard").iter().all(|&x| g.obj(x).tapped));
    }
}

#[test]
fn commodore_guff_draws_and_burns_for_each_planeswalker_left() {
    for n in [2, 4] {
        let mut g = multi(n);
        let guff = put(&mut g, 0, "Commodore Guff");
        put(&mut g, 0, "Freyalise, Llanowar's Fury");
        put(&mut g, 1, "Freyalise, Llanowar's Fury");
        let (cards, lives) = (hands(&g), life(&g));
        act(&mut g, Action::Loyalty(guff, 1));
        run(&mut g, first);
        assert_eq!(g.obj(guff).loyalty, 2);
        assert_eq!(hands(&g)[0], cards[0] + 2, "Guff and Freyalise");
        assert_eq!(life(&g)[0], lives[0]);
        for q in 1..n {
            assert_eq!(life(&g)[q], lives[q] - 2, "seat {q}");
        }
        // With his last loyalty he's gone as it resolves, and doesn't count.
        let mut g = multi(n);
        let guff = put(&mut g, 0, "Commodore Guff");
        put(&mut g, 0, "Freyalise, Llanowar's Fury");
        g.objects[guff.0 as usize].loyalty = 3;
        let (cards, lives) = (hands(&g), life(&g));
        act(&mut g, Action::Loyalty(guff, 1));
        run(&mut g, first);
        assert_eq!(hands(&g)[0], cards[0] + 1);
        assert!((1..n).all(|q| life(&g)[q] == lives[q] - 1));
    }
}

// ---------------------------------------------------------------- Gimbal, Gremlin Prodigy

#[test]
fn gimbal_makes_a_gremlin_as_big_as_the_names_of_artifact_tokens() {
    for n in [2, 4] {
        let (mut g, gimbal) = from_command_zone(n, "Gimbal, Gremlin Prodigy", 5);
        token(&mut g, 0, "Treasure");
        token(&mut g, 0, "Treasure");
        token(&mut g, 0, "Food");
        token(&mut g, 1, "Clue"); // theirs
        put(&mut g, 0, "Sol Ring"); // not a token
        to_end_step(&mut g);
        run(&mut g, first);
        let made = tokens(&g, 0, "Gremlin");
        assert_eq!(made.len(), 1);
        let w = made[0];
        assert_eq!(g.obj(w).counters, 3, "Treasure, Food and Gremlin");
        assert_eq!((g.power(w), g.toughness(w)), (3, 3));
        assert!(g.types_of(w).artifact && g.types_of(w).creature);
        assert_eq!(g.colors_of(w), [false, false, false, true, false]);
        assert!(
            g.keywords(w).has(Keywords::TRAMPLE),
            "an artifact creature you control"
        );
        assert!(
            !g.keywords(gimbal).has(Keywords::TRAMPLE),
            "Gimbal isn't an artifact"
        );
        // Not at another player's end step; alone, the Gremlin still counts itself.
        advance(&mut g, |g| g.active == 1 && g.step == Step::End);
        run(&mut g, first);
        assert_eq!(tokens(&g, 0, "Gremlin").len(), 1);

        let mut g = multi(n);
        put(&mut g, 0, "Gimbal, Gremlin Prodigy");
        to_end_step(&mut g);
        run(&mut g, first);
        assert_eq!(g.obj(tokens(&g, 0, "Gremlin")[0]).counters, 1);
    }
}

// ---------------------------------------------------------------- Arahbo, Roar of the World

/// Passes to the beginning of combat, its triggers on the stack or asking for targets.
fn to_combat(g: &mut Game) {
    advance(g, |g| g.step == Step::BeginCombat);
}

#[test]
fn arahbos_eminence_works_from_the_command_zone_and_the_battlefield() {
    for n in [2, 4] {
        // In the command zone.
        let (mut g, arahbo) = game_as(n, "Arahbo, Roar of the World");
        let lions = put(&mut g, 0, "Savannah Lions");
        put(&mut g, 0, "Grizzly Bears"); // no Cat
        put(&mut g, n - 1, "Savannah Lions"); // not yours
        to_combat(&mut g);
        assert_eq!(object_targets(&g), vec![lions], "{n} seats");
        run(&mut g, first);
        assert_eq!(g.obj(arahbo).zone, Zone::Command);
        assert_eq!((g.power(lions), g.toughness(lions)), (5, 4));
        // Until end of turn, and only on your turn.
        advance(&mut g, |g| g.active == 1 && g.step == Step::Main2);
        assert_eq!((g.power(lions), g.toughness(lions)), (2, 1));

        // On the battlefield, cast with the tax: another Cat, not Arahbo.
        let (mut g, arahbo) = from_command_zone(n, "Arahbo, Roar of the World", 5);
        let lions = put(&mut g, 0, "Savannah Lions");
        to_combat(&mut g);
        assert_eq!(object_targets(&g), vec![lions]);
        run(&mut g, first);
        assert_eq!((g.power(lions), g.power(arahbo)), (5, 5));
    }
}

#[test]
fn arahbos_eminence_doesnt_work_from_a_hand_or_a_graveyard() {
    for zone in [Zone::Hand, Zone::Graveyard, Zone::Exile] {
        let mut g = multi(2);
        g.add_card(0, cid("Arahbo, Roar of the World"), zone);
        let lions = put(&mut g, 0, "Savannah Lions");
        to_combat(&mut g);
        run(&mut g, first);
        assert_eq!(g.power(lions), 2, "{zone:?}");
    }
}

#[test]
fn arahbo_pays_to_double_another_attacking_cat() {
    for n in [2, 4] {
        for pay in [true, false] {
            let mut g = multi(n);
            let arahbo = put(&mut g, 0, "Arahbo, Roar of the World");
            let lions = put(&mut g, 0, "Savannah Lions");
            let bears = put(&mut g, 0, "Grizzly Bears");
            to_combat(&mut g);
            run(&mut g, first); // +3/+3: 5/4
            let lands = untapped_lands(&g, 0);
            let mut asked = 0;
            attack(&mut g, &[arahbo, lions, bears], n - 1, |g| {
                assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
                asked += 1;
                if pay {
                    Action::Yes
                } else {
                    Action::No
                }
            });
            assert_eq!(asked, 1, "once: not for Arahbo, not for a Bear");
            let paid = if pay { 3 } else { 0 };
            assert_eq!(lands - untapped_lands(&g, 0), paid);
            let size = (g.power(lions), g.toughness(lions));
            assert_eq!(size, if pay { (10, 9) } else { (5, 4) });
            assert_eq!(g.keywords(lions).has(Keywords::TRAMPLE), pay);
            assert_eq!((g.power(arahbo), g.power(bears)), (5, 2));
        }
    }
}

#[test]
fn a_game_without_these_cards_keeps_its_timing() {
    // Loyalty abilities, free casts and combat work as before when no card of this lane is there.
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Freyalise, Llanowar's Fury");
    let lions = put(&mut g, 0, "Savannah Lions");
    to_combat(&mut g);
    assert!(g.items.is_empty() && g.triggered.is_empty());
    assert!(!g.legal_actions().contains(&Action::Loyalty(mine, 0)));
    assert_eq!(g.power(lions), 2);
}

// ---------------------------------------------------------------- Ways to cast (game/w3c_e.rs)

/// The action that casts or plays `c` in one of lane E's ways (this lane adds the top of the library, and
/// blitz), if offered.
fn way(g: &Game, c: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
}

/// Casts `c` that way (its first mode) and resolves everything.
fn cast_way(g: &mut Game, c: ObjId, f: impl FnMut(&Game) -> Action) {
    let a = way(g, c).expect("the way is offered");
    act(g, a);
    if matches!(g.pending, Pending::FreeCast(_)) {
        let a = first(g);
        assert_ne!(a, Action::PassPriority);
        act(g, a);
    }
    run(g, f);
}

// ---------------------------------------------------------------- Disa the Restless

#[test]
fn disa_puts_milled_lhurgoyfs_onto_the_battlefield_but_not_ones_that_died() {
    for n in [2, 4] {
        let (mut g, _) = from_command_zone(n, "Disa the Restless", 5);
        let bear = on_top(&mut g, 0, "Grizzly Bears");
        let goyf = on_top(&mut g, 0, "Lhurgoyf");
        let scour = hand(&mut g, 0, "Thought Scour");
        cast_with(&mut g, scour, pick(vec![Target::Player(0)]));
        assert_eq!(g.obj(goyf).zone, Zone::Battlefield, "{n} seats");
        assert_eq!(g.obj(goyf).controller, 0);
        assert_eq!(g.obj(bear).zone, Zone::Graveyard, "no Lhurgoyf");

        // A permanent card, not only a creature card.
        untap_all(&mut g, 0);
        on_top(&mut g, 0, "Grizzly Bears");
        let altar = on_top(&mut g, 0, "Altar of the Goyf");
        let scour = hand(&mut g, 0, "Thought Scour");
        cast_with(&mut g, scour, pick(vec![Target::Player(0)]));
        assert_eq!(g.obj(altar).zone, Zone::Battlefield, "{n} seats");

        // From the battlefield: it stays in the graveyard.
        g.move_card(goyf, Zone::Graveyard);
        settle(&mut g);
        assert_eq!(g.obj(goyf).zone, Zone::Graveyard, "{n} seats");

        // Into an opponent's graveyard: nothing.
        untap_all(&mut g, 0);
        on_top(&mut g, 1, "Grizzly Bears");
        let theirs = on_top(&mut g, 1, "Lhurgoyf");
        let scour = hand(&mut g, 0, "Thought Scour");
        cast_with(&mut g, scour, pick(vec![Target::Player(1)]));
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "{n} seats");
    }
}

#[test]
fn disa_loses_track_of_a_lhurgoyf_that_leaves_the_graveyard() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Disa the Restless");
        on_top(&mut g, 0, "Grizzly Bears");
        let goyf = on_top(&mut g, 0, "Lhurgoyf");
        let scour = hand(&mut g, 0, "Thought Scour");
        act(&mut g, Action::Cast(scour));
        let mut moved = false;
        let mut guard = 0;
        while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
            guard += 1;
            assert!(guard < 200);
            if !moved && g.obj(goyf).zone == Zone::Graveyard && !g.items.is_empty() {
                g.move_card(goyf, Zone::Exile);
                moved = true;
            }
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => pick(vec![Target::Player(0)])(&g),
            };
            act(&mut g, a);
        }
        assert!(moved, "her ability was on the stack");
        assert_eq!(g.obj(goyf).zone, Zone::Exile, "{n} seats");
    }
}

#[test]
fn disa_makes_one_tarmogoyf_for_each_player_her_creatures_hit() {
    for n in [2, 4] {
        let mut g = multi(n);
        let disa = put(&mut g, 0, "Disa the Restless");
        let angel = put(&mut g, 0, "Serra Angel");
        attack(&mut g, &[disa, angel], 1, first);
        to_main2(&mut g);
        assert_eq!(
            tokens(&g, 0, "Tarmogoyf").len(),
            1,
            "one or more creatures, {n} seats"
        );
    }
    let mut g = multi(4);
    let disa = put(&mut g, 0, "Disa the Restless");
    let angel = put(&mut g, 0, "Serra Angel");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(disa, 1));
    act(&mut g, Action::AttackPlayer(angel, 2));
    act(&mut g, Action::FinishAttacks);
    to_main2(&mut g);
    assert_eq!(tokens(&g, 0, "Tarmogoyf").len(), 2, "two players were hit");
}

// ---------------------------------------------------------------- Kadena, Slinking Sorcerer

#[test]
fn kadena_makes_the_first_face_down_creature_each_turn_cost_three_less() {
    for n in [2, 4] {
        let (mut g, _) = from_command_zone(n, "Kadena, Slinking Sorcerer", 4);
        let cards = [
            hand(&mut g, 0, "Exalted Angel"),
            hand(&mut g, 0, "Willbender"),
            hand(&mut g, 0, "Icefeather Aven"),
        ];
        let cast = |g: &mut Game, c: ObjId, cost: usize| {
            let (lands, cards) = (untapped_lands(g, 0), g.players[0].hand.len());
            act(g, Action::CastAlternative(c));
            settle(g);
            assert!(g.obj(c).face_down && g.obj(c).zone == Zone::Battlefield);
            assert_eq!(lands - untapped_lands(g, 0), cost, "{n} seats");
            assert_eq!(g.players[0].hand.len(), cards, "one cast, one drawn");
        };
        cast(&mut g, cards[0], 0);
        cast(&mut g, cards[1], 3);
        turn_of(&mut g, 3 + n as u32, 0);
        cast(&mut g, cards[2], 0);
    }
}

#[test]
fn kadena_doesnt_help_face_up_spells_or_opponents() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Kadena, Slinking Sorcerer");
        let (lands, cards) = (untapped_lands(&g, 0), g.players[0].hand.len());
        let bear = hand(&mut g, 0, "Willbender");
        cast_with(&mut g, bear, first);
        assert_eq!(
            lands - untapped_lands(&g, 0),
            2,
            "face up: its mana cost, {n} seats"
        );
        assert_eq!(g.players[0].hand.len(), cards, "no draw");
        turn_of(&mut g, 4, 1);
        let theirs = hand(&mut g, 1, "Willbender");
        let (lands, mine) = (untapped_lands(&g, 1), g.players[0].hand.len());
        act(&mut g, Action::CastAlternative(theirs));
        settle(&mut g);
        assert_eq!(lands - untapped_lands(&g, 1), 3, "{n} seats");
        assert_eq!(g.players[0].hand.len(), mine);
    }
}

// ---------------------------------------------------------------- The Fourth Doctor

#[test]
fn the_fourth_doctor_casts_one_historic_spell_a_turn_from_the_top_and_makes_food() {
    for n in [2, 4] {
        let (mut g, _) = from_command_zone(n, "The Fourth Doctor", 4);
        let bear = on_top(&mut g, 0, "Grizzly Bears");
        assert_eq!(way(&g, bear), None, "not historic");
        let ingot = on_top(&mut g, 0, "Darksteel Ingot");
        assert!(
            !g.legal_actions().contains(&Action::Cast(ingot)),
            "only once each turn"
        );
        let lands = untapped_lands(&g, 0);
        cast_way(&mut g, ingot, first);
        assert_eq!(g.obj(ingot).zone, Zone::Battlefield, "{n} seats");
        assert_eq!(lands - untapped_lands(&g, 0), 3, "for its mana cost");
        assert_eq!(tokens(&g, 0, "Food").len(), 1);

        let boots = on_top(&mut g, 0, "Swiftfoot Boots");
        assert_eq!(way(&g, boots), None, "used this turn, {n} seats");
        let seat = on_top(&mut g, 0, "Seat of the Synod");
        assert_eq!(way(&g, seat), None, "lands and spells share it");

        turn_of(&mut g, 3 + n as u32, 0);
        let seat = on_top(&mut g, 0, "Seat of the Synod");
        let a = way(&g, seat).expect("a historic land");
        act(&mut g, a);
        settle(&mut g);
        assert_eq!(g.obj(seat).zone, Zone::Battlefield);
        assert_eq!(g.players[0].lands_played, 1);
        assert_eq!(tokens(&g, 0, "Food").len(), 2, "{n} seats");
    }
}

#[test]
fn the_fourth_doctor_makes_no_food_for_a_card_from_hand() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "The Fourth Doctor");
        let ingot = hand(&mut g, 0, "Darksteel Ingot");
        cast_with(&mut g, ingot, first);
        assert!(tokens(&g, 0, "Food").is_empty(), "{n} seats");
        let boots = on_top(&mut g, 0, "Swiftfoot Boots");
        assert!(way(&g, boots).is_some(), "not used up");
    }
}

// ---------------------------------------------------------------- Galea, Kindler of Hope

#[test]
fn galea_casts_auras_and_equipment_from_the_top_and_attaches_the_equipment() {
    for n in [2, 4] {
        let (mut g, galea) = from_command_zone(n, "Galea, Kindler of Hope", 4);
        assert!(g.keywords(galea).has(Keywords::VIGILANCE));
        let theirs = put(&mut g, 1, "Serra Angel");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let ingot = on_top(&mut g, 0, "Darksteel Ingot");
        assert_eq!(way(&g, ingot), None, "neither");

        for _ in 0..2 {
            let axe = on_top(&mut g, 0, "Bonesplitter");
            let lands = untapped_lands(&g, 0);
            let mut offered = Vec::new();
            cast_way(&mut g, axe, |g| {
                offered.extend(object_targets(g));
                pick(vec![Target::Object(bear)])(g)
            });
            assert_eq!(lands - untapped_lands(&g, 0), 1, "for its mana cost");
            assert!(!offered.contains(&theirs), "a creature you control");
            assert_eq!(g.obj(axe).attached_to.map(|e| e.0), Some(bear), "{n} seats");
        }
        assert_eq!(g.power(bear), 6, "any number each turn");

        let aura = on_top(&mut g, 0, "Rancor");
        cast_way(&mut g, aura, pick(vec![Target::Object(galea)]));
        assert_eq!(g.obj(aura).attached_to.map(|e| e.0), Some(galea), "{n} seats");
    }
}

#[test]
fn galea_doesnt_attach_equipment_cast_from_hand() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Galea, Kindler of Hope");
        let axe = hand(&mut g, 0, "Bonesplitter");
        cast_with(&mut g, axe, first);
        assert_eq!(g.obj(axe).zone, Zone::Battlefield);
        assert_eq!(g.obj(axe).attached_to, None, "{n} seats");
    }
}

// ---------------------------------------------------------------- Firkraag, Cunning Instigator

#[test]
fn firkraag_goads_once_for_each_opponent_his_dragons_attack() {
    for n in [2, 4] {
        let (mut g, firkraag) = from_command_zone(n, "Firkraag, Cunning Instigator", 5);
        let k = g.keywords(firkraag);
        assert!(k.has(Keywords::FLYING) && k.has(Keywords::HASTE));
        let shivan = put(&mut g, 0, "Shivan Dragon");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put_n(&mut g, 1, "Grizzly Bears", 2);
        let others: Vec<ObjId> = (2..n).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
        let mut asked = 0;
        attack(&mut g, &[firkraag, shivan], 1, |g| {
            let offered = object_targets(g);
            assert!(offered.contains(&theirs[0]) && offered.contains(&theirs[1]));
            assert!(!offered.contains(&mine) && !others.iter().any(|x| offered.contains(x)));
            asked += 1;
            Action::Target(Target::Object(theirs[1]))
        });
        assert_eq!(asked, 1, "one or more Dragons, {n} seats");
        assert!(g.is_goaded(theirs[1]) && !g.is_goaded(theirs[0]));
        let cards = hands(&g);
        to_main2(&mut g);
        assert_eq!(hands(&g), cards, "neither Dragon had to attack");
        assert_eq!(g.power(firkraag), 3);
    }
}

// "Had to attack": CR 508.1d, "The active player checks each creature they control to see whether it's
// affected by any requirements (effects that say a creature attacks if able, or that it attacks if some
// condition is met). [...] If a creature can't attack unless a player pays a cost, that player is not required
// to pay that cost, even if attacking with that creature would increase the number of requirements being
// obeyed."

#[test]
fn firkraag_grows_when_a_creature_that_had_to_attack_hits_an_opponent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let firkraag = put(&mut g, 0, "Firkraag, Cunning Instigator");
        let juggernaut = put(&mut g, 0, "Juggernaut");
        let angel = put(&mut g, 0, "Serra Angel");
        let cards = g.players[0].hand.len();
        attack(&mut g, &[juggernaut, angel], 1, first);
        to_main2(&mut g);
        assert_eq!(g.players[0].hand.len(), cards + 1, "Juggernaut only, {n} seats");
        assert_eq!(g.power(firkraag), 4);
    }
}

#[test]
fn firkraag_counts_goaded_creatures_of_any_player_but_not_hits_on_you() {
    // Four seats: seat 1's goaded creature must attack somebody else.
    let mut g = multi(4);
    let firkraag = put(&mut g, 0, "Firkraag, Cunning Instigator");
    let bear = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[firkraag], 1, pick(vec![Target::Object(bear)]));
    turn_of(&mut g, 4, 1);
    let cards = g.players[0].hand.len();
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    assert!(!g.legal_actions().contains(&Action::AttackPlayer(bear, 0)));
    attack(&mut g, &[bear], 2, first);
    to_main2(&mut g);
    assert_eq!(g.players[0].hand.len(), cards + 1);
    assert_eq!(g.power(firkraag), 4);

    // Two seats: it can only attack you, which isn't "one of your opponents".
    let mut g = multi(2);
    let firkraag = put(&mut g, 0, "Firkraag, Cunning Instigator");
    let bear = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[firkraag], 1, pick(vec![Target::Object(bear)]));
    turn_of(&mut g, 4, 1);
    let cards = g.players[0].hand.len();
    attack(&mut g, &[bear], 0, first);
    to_main2(&mut g);
    assert_eq!(g.players[0].life, 38);
    assert_eq!(g.players[0].hand.len(), cards);
    assert_eq!(g.power(firkraag), 3);
}

// ---------------------------------------------------------------- Henzie "Toolbox" Torre

#[test]
fn henzie_gives_big_creatures_blitz_for_less_after_each_commander_cast() {
    for n in [2, 4] {
        let (mut g, _) = from_command_zone(n, "Henzie \"Toolbox\" Torre", 3);
        let bear = hand(&mut g, 0, "Grizzly Bears");
        assert_eq!(way(&g, bear), None, "mana value 2");
        let ingot = hand(&mut g, 0, "Altar of the Goyf");
        assert_eq!(way(&g, ingot), None, "not a creature");
        let maw = hand(&mut g, 0, "Colossal Dreadmaw");
        assert!(
            g.legal_actions().contains(&Action::Cast(maw)),
            "or for its mana cost"
        );
        let lands = untapped_lands(&g, 0);
        cast_way(&mut g, maw, first);
        assert_eq!(
            lands - untapped_lands(&g, 0),
            4,
            "{{4}}{{G}}{{G}} less {{2}}, {n} seats"
        );
        assert!(g.keywords(maw).has(Keywords::HASTE));
        attack(&mut g, &[maw], 1, first);
        to_main2(&mut g);
        assert_eq!(g.players[1].life, 34);
        let cards = g.players[0].hand.len();
        to_end_step(&mut g);
        settle(&mut g);
        assert_eq!(g.obj(maw).zone, Zone::Graveyard, "sacrificed, {n} seats");
        assert_eq!(g.players[0].hand.len(), cards + 1, "and drew a card");
    }
}

#[test]
fn a_creature_cast_normally_with_henzie_has_no_blitz() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Henzie \"Toolbox\" Torre");
        let maw = hand(&mut g, 0, "Colossal Dreadmaw");
        cast_with(&mut g, maw, first);
        assert!(!g.keywords(maw).has(Keywords::HASTE));
        turn_of(&mut g, 4, 1);
        assert_eq!(g.obj(maw).zone, Zone::Battlefield, "{n} seats");
    }
}

#[test]
fn henzies_blitz_counts_x_and_works_from_the_command_zone_with_the_tax() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Henzie \"Toolbox\" Torre");
        let hydra = hand(&mut g, 0, "Primordial Hydra");
        let a = way(&g, hydra).expect("X can make its mana value 4");
        act(&mut g, a);
        let xs: Vec<u8> = g
            .legal_actions()
            .into_iter()
            .map(|a| match a {
                Action::CastX(c, x) if c == hydra => x,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(xs.iter().min(), Some(&2), "{{X}}{{G}}{{G}}, {n} seats");

        let (mut g, disa) = game_as(n, "Disa the Restless");
        put(&mut g, 0, "Henzie \"Toolbox\" Torre");
        // {2}{B}{R}{G}; then {1} less for one earlier cast, and {2} commander tax.
        for cost in [5, 6] {
            untap_all(&mut g, 0);
            let lands = untapped_lands(&g, 0);
            cast_way(&mut g, disa, first);
            assert_eq!(g.obj(disa).zone, Zone::Battlefield);
            assert_eq!(lands - untapped_lands(&g, 0), cost, "{n} seats");
            assert!(g.keywords(disa).has(Keywords::HASTE));
            g.move_card(disa, Zone::Command);
        }
    }
}

#[test]
fn firkraag_ignores_a_required_attack_that_had_to_be_paid_for() {
    // CR 508.1d, quoted above: with Ghostly Prison on every opponent, Juggernaut didn't have to attack.
    for n in [2, 4] {
        let mut g = multi(n);
        let firkraag = put(&mut g, 0, "Firkraag, Cunning Instigator");
        let juggernaut = put(&mut g, 0, "Juggernaut");
        for q in 1..n {
            put(&mut g, q, "Ghostly Prison");
        }
        let cards = g.players[0].hand.len();
        attack(&mut g, &[juggernaut], 1, first);
        to_main2(&mut g);
        assert_eq!(g.players[1].life, 35, "it hit, {n} seats");
        assert_eq!(g.players[0].hand.len(), cards);
        assert_eq!(g.power(firkraag), 3);
    }
    // One opponent could be attacked for free, so it had to attack, whoever it then attacked.
    let mut g = multi(4);
    let firkraag = put(&mut g, 0, "Firkraag, Cunning Instigator");
    let juggernaut = put(&mut g, 0, "Juggernaut");
    put(&mut g, 1, "Ghostly Prison");
    let cards = g.players[0].hand.len();
    attack(&mut g, &[juggernaut], 1, first);
    to_main2(&mut g);
    assert_eq!(g.players[0].hand.len(), cards + 1);
    assert_eq!(g.power(firkraag), 4);
}

// ---------------------------------------------------------------- Henzie: where, when, and copies

/// Announces `c` with its way and casts it (its first mode), leaving it on the stack.
fn announce_way(g: &mut Game, c: ObjId) {
    let a = way(g, c).expect("the way is offered");
    act(g, a);
    let a = first(g);
    assert_ne!(a, Action::PassPriority);
    act(g, a);
    assert_eq!(g.obj(c).zone, Zone::Stack);
}

#[test]
fn a_creature_cast_with_blitz_in_an_end_step_stays_until_the_next_one() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Henzie \"Toolbox\" Torre");
        let cat = hand(&mut g, 0, "Illusory Ambusher");
        to_end_step(&mut g);
        cast_way(&mut g, cat, first);
        assert!(g.keywords(cat).has(Keywords::HASTE));
        turn_of(&mut g, 4, 1);
        assert_eq!(g.obj(cat).zone, Zone::Battlefield, "not this end step, {n} seats");
        assert!(g.keywords(cat).has(Keywords::HASTE), "for as long as it's there");
        let cards = g.players[0].hand.len();
        to_end_step(&mut g);
        settle(&mut g);
        assert_eq!(g.obj(cat).zone, Zone::Graveyard, "{n} seats");
        assert_eq!(g.players[0].hand.len(), cards + 1);
    }
}

#[test]
fn henzies_blitz_works_from_exile_a_graveyard_and_the_library() {
    for n in [2, 4] {
        let check = |g: &mut Game, c: ObjId, cost: usize, from: Zone| {
            untap_all(g, 0);
            assert_eq!(g.obj(c).zone, from);
            assert!(
                g.legal_actions().contains(&Action::Cast(c)),
                "for its mana cost too"
            );
            let lands = untapped_lands(g, 0);
            cast_way(g, c, first);
            assert_eq!(g.obj(c).zone, Zone::Battlefield, "from {from:?}, {n} seats");
            assert_eq!(lands - untapped_lands(g, 0), cost, "from {from:?}");
            assert!(g.keywords(c).has(Keywords::HASTE));
            to_end_step(g);
            settle(g);
            assert_eq!(g.obj(c).zone, Zone::Graveyard, "from {from:?}, {n} seats");
        };
        let henzie = "Henzie \"Toolbox\" Torre";

        let mut g = multi(n);
        put(&mut g, 0, henzie);
        let maw = on_top(&mut g, 0, "Colossal Dreadmaw");
        let impulse = hand(&mut g, 0, "Reckless Impulse");
        cast_with(&mut g, impulse, first);
        check(&mut g, maw, 6, Zone::Exile);

        let mut g = multi(n);
        put(&mut g, 0, henzie);
        let gary = graveyard(&mut g, 0, "Gray Merchant of Asphodel");
        assert_eq!(way(&g, gary), None, "nothing lets you cast it");
        let liliana = hand(&mut g, 0, "Liliana, Untouched by Death");
        cast_with(&mut g, liliana, first);
        act(&mut g, Action::Loyalty(liliana, 2));
        settle(&mut g);
        check(&mut g, gary, 5, Zone::Graveyard);

        let mut g = multi(n);
        put(&mut g, 0, henzie);
        put(&mut g, 0, "Vizier of the Menagerie");
        let maw = on_top(&mut g, 0, "Colossal Dreadmaw");
        check(&mut g, maw, 6, Zone::Library);
    }
}

#[test]
fn a_copy_of_a_spell_henzie_gave_blitz_has_none() {
    // CR 707.2: what another card gives the spell isn't copied, though how it was cast is (CR 707.10).
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Henzie \"Toolbox\" Torre");
        let engine = put(&mut g, 0, "Lithoform Engine");
        let maw = hand(&mut g, 0, "Colossal Dreadmaw");
        announce_way(&mut g, maw);
        act(&mut g, Action::Activate(engine, 2));
        run(&mut g, pick(vec![Target::Object(maw)]));
        let copies = tokens(&g, 0, "Colossal Dreadmaw");
        assert_eq!(copies.len(), 1, "{n} seats");
        assert!(g.keywords(maw).has(Keywords::HASTE), "{n} seats");
        assert!(!g.keywords(copies[0]).has(Keywords::HASTE), "{n} seats");
        let cards = g.players[0].hand.len();
        to_end_step(&mut g);
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Colossal Dreadmaw"), copies, "{n} seats");
        assert_eq!(g.obj(maw).zone, Zone::Graveyard);
        assert_eq!(g.players[0].hand.len(), cards + 1, "for the card only");

        // Not for a copy of one cast for its mana cost.
        let mut g = multi(n);
        put(&mut g, 0, "Henzie \"Toolbox\" Torre");
        let engine = put(&mut g, 0, "Lithoform Engine");
        let maw = hand(&mut g, 0, "Colossal Dreadmaw");
        act(&mut g, Action::Cast(maw));
        act(&mut g, Action::Activate(engine, 2));
        run(&mut g, pick(vec![Target::Object(maw)]));
        let copies = tokens(&g, 0, "Colossal Dreadmaw");
        assert!(!g.keywords(copies[0]).has(Keywords::HASTE), "{n} seats");
    }
}

#[test]
fn a_copy_with_an_exception_has_no_given_blitz_either() {
    // Jackal's copies are spells of their own (game/w3c_c.rs), not the card again.
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Henzie \"Toolbox\" Torre");
        let jackal = put(&mut g, 0, "Jackal, Genius Geneticist");
        let power = g.power(jackal);
        g.objects[jackal.0 as usize].counters += 6 - power;
        assert_eq!(g.power(jackal), 6);
        let maw = hand(&mut g, 0, "Colossal Dreadmaw");
        cast_way(&mut g, maw, first);
        let copies = tokens(&g, 0, "Colossal Dreadmaw");
        assert_eq!(copies.len(), 1, "{n} seats");
        assert!(!g.keywords(copies[0]).has(Keywords::HASTE), "{n} seats");
        to_end_step(&mut g);
        settle(&mut g);
        assert_eq!(g.obj(maw).zone, Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Colossal Dreadmaw"), copies, "{n} seats");
    }
}

#[test]
fn jaxis_printed_blitz_is_kept_beside_henzies_and_costs_less_too() {
    for n in [2, 4] {
        // {1}{R}, or {3}{R} with the blitz Henzie gives; {2} less after two casts of the commander.
        for (given, cost) in [(false, 1), (true, 2)] {
            let (mut g, _) = from_command_zone(n, "Henzie \"Toolbox\" Torre", 3);
            let jaxis = hand(&mut g, 0, "Jaxis, the Troublemaker");
            assert!(g.legal_actions().contains(&Action::CastAlternative(jaxis)));
            assert!(way(&g, jaxis).is_some());
            let lands = untapped_lands(&g, 0);
            if given {
                cast_way(&mut g, jaxis, first);
            } else {
                act(&mut g, Action::CastAlternative(jaxis));
                settle(&mut g);
            }
            assert_eq!(lands - untapped_lands(&g, 0), cost, "given: {given}, {n} seats");
            assert!(g.keywords(jaxis).has(Keywords::HASTE));
            let cards = g.players[0].hand.len();
            to_end_step(&mut g);
            settle(&mut g);
            assert_eq!(g.obj(jaxis).zone, Zone::Graveyard, "given: {given}, {n} seats");
            assert_eq!(g.players[0].hand.len(), cards + 1, "one card, not two");
        }
    }
}

#[test]
fn a_copy_of_jaxis_cast_with_its_printed_blitz_has_blitz() {
    // No card of this lane is in the game.
    for n in [2, 4] {
        let mut g = multi(n);
        let engine = put(&mut g, 0, "Lithoform Engine");
        let jaxis = hand(&mut g, 0, "Jaxis, the Troublemaker");
        act(&mut g, Action::CastAlternative(jaxis));
        act(&mut g, Action::Activate(engine, 2));
        let mut guard = 0;
        while tokens(&g, 0, "Jaxis, the Troublemaker").is_empty() {
            guard += 1;
            assert!(guard < 100);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => pick(vec![Target::Object(jaxis)])(&g),
            };
            act(&mut g, a);
        }
        let copy = tokens(&g, 0, "Jaxis, the Troublemaker")[0];
        assert_eq!(g.obj(jaxis).zone, Zone::Stack, "the copy resolved first");
        assert!(g.keywords(copy).has(Keywords::HASTE), "{n} seats");
        assert!(g.obj(copy).sacrifice_at_end, "{n} seats");
    }
}

/// Jaxis cast for its printed blitz cost, or for the one Henzie gives it: only the printed one is copied.
#[test]
fn only_a_printed_blitz_is_copied_with_henzie_there() {
    for n in [2, 4] {
        for given in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Henzie \"Toolbox\" Torre");
            let engine = put(&mut g, 0, "Lithoform Engine");
            let jaxis = hand(&mut g, 0, "Jaxis, the Troublemaker");
            if given {
                announce_way(&mut g, jaxis);
            } else {
                act(&mut g, Action::CastAlternative(jaxis));
            }
            act(&mut g, Action::Activate(engine, 2));
            let mut guard = 0;
            while tokens(&g, 0, "Jaxis, the Troublemaker").is_empty() {
                guard += 1;
                assert!(guard < 100);
                let a = match g.pending {
                    Pending::Priority(_) => Action::PassPriority,
                    _ => pick(vec![Target::Object(jaxis)])(&g),
                };
                act(&mut g, a);
            }
            let copy = tokens(&g, 0, "Jaxis, the Troublemaker")[0];
            let has = (
                g.keywords(copy).has(Keywords::HASTE),
                g.obj(copy).sacrifice_at_end,
            );
            assert_eq!(has, (!given, !given), "given: {given}, {n} seats");
        }
    }
}

/// The same with Jackal's copy, which isn't legendary, so both stay: each with blitz draws a card.
#[test]
fn only_a_printed_blitz_is_copied_with_an_exception() {
    for n in [2, 4] {
        for given in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Henzie \"Toolbox\" Torre");
            let jackal = put(&mut g, 0, "Jackal, Genius Geneticist");
            let power = g.power(jackal);
            g.objects[jackal.0 as usize].counters += 4 - power;
            let jaxis = hand(&mut g, 0, "Jaxis, the Troublemaker");
            if given {
                cast_way(&mut g, jaxis, first);
            } else {
                act(&mut g, Action::CastAlternative(jaxis));
                settle(&mut g);
            }
            let copies = tokens(&g, 0, "Jaxis, the Troublemaker");
            assert_eq!(copies.len(), 1, "given: {given}, {n} seats");
            assert!(g.keywords(jaxis).has(Keywords::HASTE));
            assert_eq!(g.keywords(copies[0]).has(Keywords::HASTE), !given, "{n} seats");
            let cards = g.players[0].hand.len();
            to_end_step(&mut g);
            settle(&mut g);
            assert_eq!(g.obj(jaxis).zone, Zone::Graveyard);
            assert_eq!(tokens(&g, 0, "Jaxis, the Troublemaker").len(), usize::from(given));
            let drawn = if given { 1 } else { 2 };
            assert_eq!(
                g.players[0].hand.len(),
                cards + drawn,
                "given: {given}, {n} seats"
            );
        }
    }
}

// ---------------------------------------------------------------- Galea and bestow

#[test]
fn galea_casts_a_bestow_card_only_as_an_aura() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Galea, Kindler of Hope");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let archon = on_top(&mut g, 0, "Celestial Archon");
        let lands = untapped_lands(&g, 0);
        let a = way(&g, archon).expect("cast with bestow it's an Aura spell");
        act(&mut g, a);
        assert_eq!(g.legal_actions(), vec![Action::CastAlternative(archon)]);
        act(&mut g, Action::CastAlternative(archon));
        run(&mut g, pick(vec![Target::Object(bear)]));
        assert_eq!(g.obj(archon).attached_to.map(|e| e.0), Some(bear), "{n} seats");
        assert_eq!(lands - untapped_lands(&g, 0), 7, "{{5}}{{W}}{{W}}");
        assert_eq!(g.power(bear), 6);
    }
}

// ---------------------------------------------------------------- Beside Bolas's Citadel and Omniscience

#[test]
fn bolass_citadel_and_these_permissions_stay_apart() {
    for n in [2, 4] {
        // The Fourth Doctor and Galea: mana with their permission, life with the Citadel's.
        for (name, card, mana) in [
            ("The Fourth Doctor", "Darksteel Ingot", 3),
            ("Galea, Kindler of Hope", "Bonesplitter", 1),
        ] {
            for citadel in [false, true] {
                let mut g = multi(n);
                put(&mut g, 0, name);
                put(&mut g, 0, "Bolas's Citadel");
                let c = on_top(&mut g, 0, card);
                let (lands, before) = (untapped_lands(&g, 0), g.players[0].life);
                if citadel {
                    cast_with(&mut g, c, first);
                } else {
                    cast_way(&mut g, c, first);
                }
                assert_eq!(g.obj(c).zone, Zone::Battlefield, "{name}, {n} seats");
                let paid = (lands - untapped_lands(&g, 0), before - g.players[0].life);
                let want = if citadel { (0, mana as i32) } else { (mana, 0) };
                assert_eq!(paid, want, "{name}, {n} seats");
                assert_eq!(tokens(&g, 0, "Food").len(), usize::from(!citadel && mana == 3));
            }
        }
        // Henzie: the Citadel's own alternative cost can't be blitz too (CR 118.9a).
        let mut g = multi(n);
        put(&mut g, 0, "Henzie \"Toolbox\" Torre");
        put(&mut g, 0, "Bolas's Citadel");
        let maw = on_top(&mut g, 0, "Colossal Dreadmaw");
        assert!(g.legal_actions().contains(&Action::Cast(maw)));
        assert_eq!(way(&g, maw), None, "{n} seats");
    }
}

#[test]
fn blitz_is_paid_for_even_when_the_spell_could_be_free() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Henzie \"Toolbox\" Torre");
        put(&mut g, 0, "Omniscience");
        let maw = hand(&mut g, 0, "Colossal Dreadmaw");
        let lands = untapped_lands(&g, 0);
        cast_way(&mut g, maw, first);
        assert_eq!(lands - untapped_lands(&g, 0), 6, "{n} seats");
        assert!(g.keywords(maw).has(Keywords::HASTE));
    }
}

// ---------------------------------------------------------------- Blitz with a limited permission
// CR 118.9b: "An effect that allows you to cast a spell may require a certain alternative cost to be paid."
// One that names no cost leaves the choice, so blitz goes with it and the permission is used up.

const HENZIE: &str = "Henzie \"Toolbox\" Torre";

/// Every way of lane E's kind offered for `c`.
fn ways(g: &Game, c: ObjId) -> Vec<Action> {
    let ours =
        |a: &Action| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY);
    g.legal_actions().into_iter().filter(ours).collect()
}

/// Casts `c` with the last of them (those with blitz come after the others) for `cost` mana.
fn blitz_with(g: &mut Game, c: ObjId, cost: usize) {
    untap_all(g, 0);
    let lands = untapped_lands(g, 0);
    let a = *ways(g, c).last().expect("offered with blitz");
    act(g, a);
    let a = first(g);
    assert_ne!(a, Action::PassPriority);
    act(g, a);
    settle(g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(lands - untapped_lands(g, 0), cost);
    assert!(g.keywords(c).has(Keywords::HASTE), "it has blitz");
    assert!(g.obj(c).sacrifice_at_end);
}

#[test]
fn blitz_goes_with_the_fourth_doctors_permission_and_uses_it_up() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "The Fourth Doctor");
        let first_one = on_top(&mut g, 0, "Juggernaut");
        assert_eq!(ways(&g, first_one).len(), 1, "without Henzie, {n} seats");
        put(&mut g, 0, HENZIE);
        assert_eq!(
            ways(&g, first_one).len(),
            2,
            "for its mana cost or its blitz cost"
        );
        blitz_with(&mut g, first_one, 4);
        assert_eq!(tokens(&g, 0, "Food").len(), 1, "{n} seats");
        let next = on_top(&mut g, 0, "Juggernaut");
        assert!(ways(&g, next).is_empty(), "once each turn, {n} seats");
    }
}

#[test]
fn blitz_goes_with_karadors_permission_and_uses_it_up() {
    let karador = |c| Action::CastFromGraveyardAs(c, bolt_core::game::KARADOR_CAST);
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, HENZIE);
        put(&mut g, 0, "Karador, Ghost Chieftain");
        let small = graveyard(&mut g, 0, "Grizzly Bears");
        let maw = graveyard(&mut g, 0, "Colossal Dreadmaw");
        assert!(ways(&g, small).is_empty(), "mana value 2");
        assert!(g.legal_actions().contains(&karador(maw)));
        let mut h = g.clone();
        blitz_with(&mut g, maw, 6);
        assert!(!g.legal_actions().contains(&karador(small)), "used, {n} seats");

        act(&mut h, karador(small));
        settle(&mut h);
        untap_all(&mut h, 0);
        assert!(ways(&h, maw).is_empty(), "used the other way round, {n} seats");
    }
}

#[test]
fn blitz_goes_with_muldrothas_permission_for_one_type() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, HENZIE);
        put(&mut g, 0, "Muldrotha, the Gravetide");
        let maw = graveyard(&mut g, 0, "Colossal Dreadmaw");
        let other = graveyard(&mut g, 0, "Serra Angel");
        let juggernaut = graveyard(&mut g, 0, "Juggernaut");
        assert_eq!(
            ways(&g, juggernaut).len(),
            2,
            "as its artifact or as its creature, {n} seats"
        );
        blitz_with(&mut g, maw, 6);
        untap_all(&mut g, 0);
        assert!(ways(&g, other).is_empty(), "the creature of this turn, {n} seats");
        assert_eq!(ways(&g, juggernaut).len(), 1, "an artifact still");
        blitz_with(&mut g, juggernaut, 4);
    }
}

#[test]
fn blitz_goes_with_yawgmoths_will_any_number_of_times() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, HENZIE);
        let maw = graveyard(&mut g, 0, "Colossal Dreadmaw");
        let angel = graveyard(&mut g, 0, "Serra Angel");
        assert!(ways(&g, maw).is_empty(), "nothing lets you, {n} seats");
        let will = hand(&mut g, 0, "Yawgmoth's Will");
        cast_with(&mut g, will, first);
        blitz_with(&mut g, maw, 6);
        blitz_with(&mut g, angel, 5);
        to_end_step(&mut g);
        settle(&mut g);
        assert_eq!(g.obj(maw).zone, Zone::Exile, "exiled instead, {n} seats");
    }
}

// ---- Archangel Avacyn ----

const AVACYN: &str = "Archangel Avacyn";

/// Casts `spell` from seat 0's hand on `x`.
fn aim(g: &mut Game, spell: &str, x: ObjId) {
    let c = hand(g, 0, spell);
    cast_with(g, c, pick(vec![Target::Object(x)]));
}

/// The next player's turn, past its upkeep and everything that triggered there.
fn past_next_upkeep(g: &mut Game) {
    let (turn, n) = (g.turn, g.n_players());
    let q = (g.active + 1) % n;
    turn_of(g, turn + 1, q);
}

#[test]
fn avacyn_transforms_at_the_next_upkeep_and_burns_everything_else() {
    for n in [2, 4] {
        let mut g = multi(n);
        let avacyn = put(&mut g, 0, AVACYN);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let other = put(&mut g, 0, "Serra Angel");
        let theirs: Vec<ObjId> = (1..n).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
        aim(&mut g, "Murder", mine);
        assert!(
            !g.obj(avacyn).transformed,
            "not before the next upkeep, {n} seats"
        );
        let before = life(&g);
        past_next_upkeep(&mut g);
        assert_eq!(g.def_of(avacyn).name, "Avacyn, the Purifier");
        assert_eq!((g.power(avacyn), g.toughness(avacyn)), (6, 5));
        let now = life(&g);
        assert_eq!(now[0], before[0], "{n} seats");
        for q in 1..n {
            assert_eq!(now[q], before[q] - 3, "opponent {q} of {n}");
            assert_eq!(g.obj(theirs[q - 1]).zone, Zone::Graveyard);
        }
        assert_eq!(g.obj(other).zone, Zone::Battlefield, "3 damage on a 4/4");
        assert_eq!(g.obj(avacyn).zone, Zone::Battlefield, "each other creature");
        // Her back face has no such trigger, and the first one was for one upkeep only.
        past_next_upkeep(&mut g);
        assert!(g.obj(avacyn).transformed, "{n} seats");
    }
}

#[test]
fn avacyn_transforms_once_however_many_creatures_died() {
    for n in [2, 4] {
        let mut g = multi(n);
        let avacyn = put(&mut g, 0, AVACYN);
        for _ in 0..2 {
            let bear = put(&mut g, 0, "Grizzly Bears");
            aim(&mut g, "Murder", bear);
        }
        let before = life(&g);
        past_next_upkeep(&mut g);
        // CR 701.27g: the second delayed trigger does nothing.
        assert!(g.obj(avacyn).transformed, "{n} seats");
        assert_eq!(life(&g)[1], before[1] - 3, "one time, {n} seats");
    }
}

#[test]
fn avacyn_ignores_angels_other_players_creatures_and_what_was_before_she_left() {
    for n in [2, 4] {
        let mut g = multi(n);
        let avacyn = put(&mut g, 0, AVACYN);
        let angel = put(&mut g, 0, "Serra Angel");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        aim(&mut g, "Murder", angel);
        aim(&mut g, "Murder", theirs);
        let mut h = g.clone();
        past_next_upkeep(&mut g);
        assert!(!g.obj(avacyn).transformed, "{n} seats");

        let bear = put(&mut h, 0, "Grizzly Bears");
        untap_all(&mut h, 0);
        aim(&mut h, "Murder", bear);
        aim(&mut h, "Cloudshift", avacyn);
        assert_eq!(h.obj(avacyn).zone, Zone::Battlefield);
        past_next_upkeep(&mut h);
        assert!(!h.obj(avacyn).transformed, "a new object (CR 400.7), {n} seats");
    }
}

#[test]
fn avacyn_makes_your_creatures_indestructible_as_she_enters() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let avacyn = hand(&mut g, 0, AVACYN);
        cast_with(&mut g, avacyn, first);
        for x in [mine, avacyn] {
            assert!(g.keywords(x).has(Keywords::INDESTRUCTIBLE), "{n} seats");
        }
        assert!(!g.keywords(theirs).has(Keywords::INDESTRUCTIBLE));
        past_next_upkeep(&mut g);
        assert!(
            !g.keywords(mine).has(Keywords::INDESTRUCTIBLE),
            "until end of turn"
        );
    }
}

// ---- Genestealer Patriarch ----

const PATRIARCH: &str = "Genestealer Patriarch";

fn infection(g: &Game, x: ObjId) -> i32 {
    let kinds = g.w3ch_counters(x);
    kinds
        .iter()
        .find(|k| k.0 == bolt_core::W4CMDR1_INFECTION)
        .map_or(0, |k| k.1)
}

/// The Patriarch attacks seat 1 and infects `x`; then seat 0's second main phase.
fn infect(g: &mut Game, patriarch: ObjId, x: ObjId) {
    attack(g, &[patriarch], 1, pick(vec![Target::Object(x)]));
    assert_eq!(infection(g, x), 1);
    to_main2(g);
}

#[test]
fn the_patriarch_infects_a_creature_of_the_player_it_attacks() {
    for n in [2, 4] {
        let mut g = multi(n);
        let patriarch = put(&mut g, 0, PATRIARCH);
        put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Serra Angel");
        let wall = put(&mut g, 1, "Grizzly Bears");
        if n > 2 {
            put(&mut g, 2, "Grizzly Bears");
        }
        let mut offered = Vec::new();
        attack(&mut g, &[patriarch], 1, |g| {
            offered = object_targets(g);
            Action::Target(Target::Object(theirs))
        });
        offered.sort();
        assert_eq!(offered, vec![theirs, wall], "defending player's only, {n} seats");
        assert_eq!((infection(&g, theirs), infection(&g, wall)), (1, 0));
        assert!(g.has_counter(theirs));
        assert_eq!(g.power(theirs), 4, "the counter does nothing itself");
    }
}

#[test]
fn an_infected_creature_that_dies_leaves_you_a_tyranid_copy() {
    for n in [2, 4] {
        let mut g = multi(n);
        let patriarch = put(&mut g, 0, PATRIARCH);
        let angel = put(&mut g, 1, "Serra Angel");
        let bear = put(&mut g, 1, "Grizzly Bears");
        infect(&mut g, patriarch, angel);
        aim(&mut g, "Murder", bear);
        assert!(tokens(&g, 0, "Grizzly Bears").is_empty(), "it had no counter");
        aim(&mut g, "Murder", angel);
        assert_eq!(infection(&g, angel), 0, "CR 122.2");
        let made = tokens(&g, 0, "Serra Angel");
        assert_eq!(made.len(), 1, "{n} seats");
        let t = made[0];
        assert!(g.has_subtype(t, "Angel") && g.has_subtype(t, "Tyranid"));
        assert!(g.keywords(t).has(Keywords::FLYING));
        assert_eq!(infection(&g, t), 0, "counters aren't copied");
        assert!((1..n).all(|q| tokens(&g, q, "Serra Angel").is_empty()));
    }
}

#[test]
fn the_patriarch_copies_a_creature_as_it_last_was() {
    for n in [2, 4] {
        // Face down: a 2/2 creature with no name (CR 708.2).
        let mut g = multi(n);
        let patriarch = put(&mut g, 0, PATRIARCH);
        let hidden = put(&mut g, 1, "Serra Angel");
        g.objects[hidden.0 as usize].face_down = true;
        infect(&mut g, patriarch, hidden);
        aim(&mut g, "Murder", hidden);
        assert!(tokens(&g, 0, "Serra Angel").is_empty(), "{n} seats");
        let made = tokens(&g, 0, "");
        assert_eq!(made.len(), 1, "{n} seats");
        assert_eq!((g.power(made[0]), g.toughness(made[0])), (2, 2));
        assert!(g.has_subtype(made[0], "Tyranid"));

        // Its back face up (CR 707.8a), and nothing transforms.
        let mut g = multi(n);
        let patriarch = put(&mut g, 0, PATRIARCH);
        let avacyn = put(&mut g, 1, AVACYN);
        g.objects[avacyn.0 as usize].transformed = true;
        infect(&mut g, patriarch, avacyn);
        let before = life(&g);
        aim(&mut g, "Murder", avacyn);
        assert_eq!(tokens(&g, 0, "Avacyn, the Purifier").len(), 1, "{n} seats");
        assert!(tokens(&g, 0, "Archangel Avacyn").is_empty());
        assert_eq!(life(&g), before);
    }
}

#[test]
fn a_patriarch_dying_with_infected_creatures_still_copies_them() {
    for n in [2, 4] {
        let mut g = multi(n);
        let patriarch = put(&mut g, 0, PATRIARCH);
        let angel = put(&mut g, 1, "Serra Angel");
        infect(&mut g, patriarch, angel);
        let day = hand(&mut g, 0, "Day of Judgment");
        cast_with(&mut g, day, first);
        assert_eq!(g.obj(patriarch).zone, Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Serra Angel").len(), 1, "CR 603.10a, {n} seats");
    }
}

// ---- Skeleton Crew ----

const CREW: &str = "Skeleton Crew";
const CREW_TOKEN: &str = "Skeleton Pirate";

fn size(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

#[test]
fn skeleton_crew_leads_skeletons_and_pirates_once_each() {
    for n in [2, 4] {
        let mut g = multi(n);
        let crew = put(&mut g, 0, CREW);
        let skeleton = put(&mut g, 0, "Reassembling Skeleton");
        let pirate = put(&mut g, 0, "Swab Goblin");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Swab Goblin");
        assert_eq!(size(&g, crew), (3, 3), "each other, {n} seats");
        assert_eq!(size(&g, skeleton), (2, 2));
        assert_eq!(size(&g, pirate), (3, 3));
        assert_eq!(size(&g, bear), (2, 2));
        assert_eq!(size(&g, theirs), (2, 2));
        let second = put(&mut g, 0, CREW);
        assert_eq!(size(&g, crew), (4, 4), "both types, one bonus");
        assert_eq!(size(&g, second), (4, 4));
        assert_eq!(size(&g, skeleton), (3, 3));
    }
}

#[test]
fn skeleton_crew_makes_one_token_for_creature_cards_leaving_together() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, CREW);
        for q in 0..2 {
            graveyard(&mut g, q, "Grizzly Bears");
            graveyard(&mut g, q, "Serra Angel");
        }
        let empty = |g: &mut Game, q: usize| {
            let crypt = put(g, 0, "Tormod's Crypt");
            activate(g, crypt, 0, pick(vec![Target::Player(q)]));
        };
        empty(&mut g, 1);
        assert!(
            tokens(&g, 0, CREW_TOKEN).is_empty(),
            "another graveyard, {n} seats"
        );
        empty(&mut g, 0);
        let made = tokens(&g, 0, CREW_TOKEN);
        assert_eq!(made.len(), 1, "one or more, {n} seats");
        assert_eq!(size(&g, made[0]), (3, 3));
        // The Crypts themselves went there: no creature card among them.
        empty(&mut g, 0);
        assert_eq!(tokens(&g, 0, CREW_TOKEN).len(), 1, "{n} seats");
        assert!((1..n).all(|q| tokens(&g, q, CREW_TOKEN).is_empty()));
    }
}

#[test]
fn skeleton_crew_doesnt_see_itself_leave_the_graveyard() {
    for n in [2, 4] {
        let mut g = multi(n);
        let crew = graveyard(&mut g, 0, CREW);
        activate(&mut g, crew, 0, first);
        assert_eq!(g.obj(crew).zone, Zone::Battlefield);
        assert!(g.obj(crew).tapped);
        // It looks back in time (CR 603.10a), to when it wasn't on the battlefield.
        assert!(tokens(&g, 0, CREW_TOKEN).is_empty(), "{n} seats");
        let skeleton = graveyard(&mut g, 0, "Reassembling Skeleton");
        activate(&mut g, skeleton, 0, first);
        assert_eq!(g.obj(skeleton).zone, Zone::Battlefield);
        assert_eq!(tokens(&g, 0, CREW_TOKEN).len(), 1, "it sees others, {n} seats");
    }
}

// ---------------------------------------------------------------- Whose "draw a card" blitz is (CR 702.152a)

/// "Colossal Dreadmaw" cast with Henzie's blitz.
fn blitzed_maw(g: &mut Game) -> ObjId {
    let maw = hand(g, 0, "Colossal Dreadmaw");
    cast_way(g, maw, first);
    assert!(g.keywords(maw).has(Keywords::HASTE) && g.obj(maw).sacrifice_at_end);
    maw
}

#[test]
fn a_blitzed_creature_draws_its_card_with_henzie_gone() {
    for n in [2, 4] {
        for seed in 0..4 {
            let mut g = multi(n);
            let henzie = put(&mut g, 0, HENZIE);
            let maw = blitzed_maw(&mut g);
            g.move_card(henzie, Zone::Hand);
            g.determinize(1, seed); // his card is a hidden one now
            let cards = hands(&g);
            to_end_step(&mut g);
            settle(&mut g);
            assert_eq!(g.obj(maw).zone, Zone::Graveyard);
            assert_eq!(hands(&g)[0], cards[0] + 1, "seed {seed}, {n} seats");
            assert_eq!(hands(&g)[1..], cards[1..]);
        }
    }
}

#[test]
fn a_blitzed_creature_draws_its_card_as_a_copy_of_henzie_dies_with_it() {
    for n in [2, 4] {
        let mut g = multi(n);
        let henzie = put(&mut g, 0, HENZIE);
        let double = hand(&mut g, 0, "Spark Double");
        cast_with(&mut g, double, |g| {
            let l = g.legal_actions();
            let copy = Action::Pick(henzie);
            if l.contains(&copy) {
                copy
            } else {
                l[0]
            }
        });
        assert_eq!(g.def_of(double).name, HENZIE);
        g.move_card(henzie, Zone::Exile);
        untap_all(&mut g, 0);
        let maw = blitzed_maw(&mut g);
        untap_all(&mut g, 0);
        let wrath = hand(&mut g, 0, "Day of Judgment");
        let cards = hand_len(&g, 0);
        cast_with(&mut g, wrath, first);
        assert_eq!(
            (g.obj(maw).zone, g.obj(double).zone),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!(
            hand_len(&g, 0),
            cards,
            "Day of Judgment gone, one card drawn, {n} seats"
        );
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// CR 603.3a: the player who controlled it as it died draws, for a given and for a printed blitz.
#[test]
fn whoever_controls_the_blitzed_creature_as_it_dies_draws() {
    for n in [2, 4] {
        for printed in [false, true] {
            let mut g = multi(n);
            let c = if printed {
                let jaxis = hand(&mut g, 0, "Jaxis, the Troublemaker");
                act(&mut g, Action::CastAlternative(jaxis));
                settle(&mut g);
                assert!(g.keywords(jaxis).has(Keywords::HASTE));
                jaxis
            } else {
                put(&mut g, 0, HENZIE);
                blitzed_maw(&mut g)
            };
            let q = n - 1;
            g.objects[c.0 as usize].controller = q; // that player has taken it
            untap_all(&mut g, 0);
            let murder = hand(&mut g, 0, "Murder");
            let cards = hands(&g);
            cast_with(&mut g, murder, pick(vec![Target::Object(c)]));
            assert_eq!(g.obj(c).zone, Zone::Graveyard);
            let mut want = cards.clone();
            want[0] -= 1; // Murder
            want[q] += 1;
            assert_eq!(hands(&g), want, "printed: {printed}, {n} seats");
        }
    }
}

// ---------------------------------------------------------------- Firkraag: every "attacks if able"

/// Declares an attack for each of `of`, the first it can make now.
fn attack_as_they_must(g: &mut Game, of: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in of {
        let a = g.legal_actions().into_iter().find(|a| match *a {
            Action::Attack(x) | Action::AttackPlayer(x, _) => x == c,
            _ => false,
        });
        act(g, a.expect("it can attack"));
    }
    act(g, Action::FinishAttacks);
    settle(g);
}

#[test]
fn firkraag_counts_encore_tokens() {
    for n in [2, 4] {
        let mut g = multi(n);
        let firkraag = put(&mut g, 0, "Firkraag, Cunning Instigator");
        let soprano = graveyard(&mut g, 0, "Spellbinding Soprano");
        activate(&mut g, soprano, 0, first);
        let made = tokens(&g, 0, "Spellbinding Soprano");
        assert_eq!(made.len(), n - 1);
        let cards = hand_len(&g, 0);
        attack_as_they_must(&mut g, &made);
        to_main2(&mut g);
        for q in 1..n {
            assert_eq!(g.players[q].life, 38, "seat {q} of {n}");
        }
        assert_eq!(hand_len(&g, 0), cards + n - 1, "{n} seats");
        assert_eq!(g.power(firkraag), 3 + n as i32 - 1);
    }
}

#[test]
fn firkraag_counts_ruhan_unless_his_attack_had_to_be_paid_for() {
    for n in [2, 4] {
        for prison in [false, true] {
            let mut g = multi(n);
            let firkraag = put(&mut g, 0, "Firkraag, Cunning Instigator");
            let ruhan = put(&mut g, 0, "Ruhan of the Fomori");
            for q in 1..n {
                if prison {
                    put(&mut g, q, "Ghostly Prison");
                }
            }
            let cards = hand_len(&g, 0);
            attack_as_they_must(&mut g, &[ruhan]);
            to_main2(&mut g);
            assert_eq!((1..n).filter(|&q| g.players[q].life == 33).count(), 1, "he hit");
            let one = usize::from(!prison);
            assert_eq!(hand_len(&g, 0), cards + one, "prison: {prison}, {n} seats");
            assert_eq!(g.power(firkraag), 3 + one as i32);
        }
    }
}
