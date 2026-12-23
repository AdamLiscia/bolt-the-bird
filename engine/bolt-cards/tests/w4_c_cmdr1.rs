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
    let mut g = multi(2);
    let yennett = put(&mut g, 0, "Yennett, Cryptic Sovereign");
    let lions = on_top(&mut g, 0, "Savannah Lions");
    let before = hands(&g)[0];
    attack(&mut g, &[yennett], 1, first);
    act(&mut g, Action::Cast(lions));
    g.move_card(lions, Zone::Graveyard);
    assert_eq!(hands(&g)[0], before, "no card for a spell that was cast");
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
