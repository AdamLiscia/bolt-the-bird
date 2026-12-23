//! Cards push 3, core lane B (C_B). Scripts in src/scripts/w3_c_b.rs. Helpers copied from
//! tests/w2_l8.rs (and its tests/trc_tb.rs).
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// Kills `victim` with player 0's Murder, answering everything after with `f`.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, f);
}

/// Answers `Yes` to the first `yes` questions asked, then `No` (else the first legal action).
fn answers(yes: usize) -> impl FnMut(&Game) -> Action {
    let mut asked = 0;
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) || l.contains(&Action::No) {
            asked += 1;
            if asked <= yes && l.contains(&Action::Yes) {
                return Action::Yes;
            }
            if l.contains(&Action::No) {
                return Action::No;
            }
        }
        l[0]
    }
}

/// Starts seat `q`'s turn `turn` and passes until the first trigger of its upkeep is choosing a
/// target or the upkeep's stack resolves to `Main1`.
fn to_upkeep_target(g: &mut Game, turn: u32, q: usize) {
    g.start_turn(turn, q);
    advance(g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_)) || (g.step == Step::Main1 && g.items.is_empty())
    });
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A Commander game with only these lands per player (none of the five-of-each).
fn bare(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for p in 0..n {
        for l in lands {
            put(&mut g, p, l);
        }
    }
    g
}

#[test]
fn every_lane_w3_c_b_card_is_supported() {
    // Scripted here: the 18 in W3_C_B_SCRIPTED. Branch-themed parks left parked (each needs more
    // than lane B's branches):
    // Tomb Blade: [needs:count] no "loses life equal to the number of creatures they control".
    // Enchanter's Bane: [needs:other] no damage dealt by the target enchantment to its controller.
    // Lightning Rift: [needs:keyword-trigger] no "whenever a player cycles a card" trigger.
    // Grave Peril: [needs:keyword-trigger] no "a nonblack creature enters" trigger.
    // Wilhelt, the Rotcleaver: [needs:other] no "if it didn't have decayed" dying-creature condition.
    // Hordewing Skaab: [needs:count] no count of opponents dealt damage.
    // Daretti, Scrap Savant: [needs:other] no artifact-return emblem.
    // Thirst for Meaning, Compulsive Research: [needs:choice] no "discard two unless you discard a <type> card".
    // Isolation Cell: [needs:keyword-trigger] no opponent-casts-a-creature trigger.
    // Planar Genesis: [needs:choice] no "land onto the battlefield, else a card to hand" look.
    // Mask of Griselbrand: [needs:count] no pay-X-life by the dying creature's power.
    // Dire Tactics: [needs:other] no life loss by the exiled creature's toughness.
    for name in bolt_cards::scripts::W3_C_B_SCRIPTED {
        supported(name);
    }
}

// ---- league slots ----

#[test]
fn aerith_returns_to_hand_or_with_seven_life_to_the_battlefield() {
    for (gained, zone) in [(3, Zone::Hand), (7, Zone::Battlefield)] {
        let mut g = game2();
        put(&mut g, 0, "Aerith, Last Ancient");
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        g.life_gained_this_turn[0] = gained;
        advance(&mut g, |g| g.step == Step::End);
        run(&mut g, pick(vec![Target::Object(bear)]));
        assert_eq!(g.obj(bear).zone, zone, "gained {gained}");
    }
    // No life gained: no trigger.
    let mut g = game2();
    put(&mut g, 0, "Aerith, Last Ancient");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| g.step == Step::End);
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}

#[test]
fn relentless_dead_pays_b_to_return_and_x_for_another_zombie() {
    let mut g = game2();
    let dead = put(&mut g, 0, "Relentless Dead");
    let ghoul = graveyard(&mut g, 0, "Archghoul of Thraben"); // a Zombie, mana value 3
    let untapped = |g: &Game| {
        g.permanents(0)
            .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
            .count()
    };
    let before = untapped(&g);
    murder(&mut g, dead, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(ghoul))) {
            return Action::Target(Target::Object(ghoul));
        }
        yes_or_first(g)
    });
    assert_eq!(g.obj(dead).zone, Zone::Hand, "paid {{B}}");
    assert_eq!(g.obj(ghoul).zone, Zone::Battlefield, "paid {{3}}");
    // Murder {1}{B}{B}, then {B} and {3}.
    assert_eq!(before - untapped(&g), 3 + 1 + 3);

    // Declining both: it stays dead and so does the Zombie.
    let mut g = game2();
    let dead = put(&mut g, 0, "Relentless Dead");
    let ghoul = graveyard(&mut g, 0, "Archghoul of Thraben");
    murder(&mut g, dead, no_or_first);
    assert_eq!(g.obj(dead).zone, Zone::Graveyard);
    assert_eq!(g.obj(ghoul).zone, Zone::Graveyard);
}

#[test]
fn archghoul_takes_a_zombie_or_may_mill_the_top_card() {
    // A Zombie on top: Yes puts it into the hand.
    let mut g = game2();
    put(&mut g, 0, "Archghoul of Thraben");
    let other = put(&mut g, 0, "Relentless Dead");
    let top = g.add_card(0, cid("Archghoul of Thraben"), Zone::Library);
    assert_eq!(g.players[0].library.last(), Some(&top));
    murder(&mut g, other, |g: &Game| {
        // Relentless Dead's own "may pay" first (No), then Archghoul's (Yes).
        let pay = matches!(g.decision, Some(Decision::MayPay { .. }));
        let l = g.legal_actions();
        if pay {
            Action::No
        } else if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(top).zone, Zone::Hand);

    // A Zombie on top, declined: the second "may" puts it into the graveyard.
    let mut g = game2();
    put(&mut g, 0, "Archghoul of Thraben");
    let other = put(&mut g, 0, "Relentless Dead");
    let top = g.add_card(0, cid("Archghoul of Thraben"), Zone::Library);
    let mut n = 0;
    murder(&mut g, other, |g: &Game| {
        if matches!(g.decision, Some(Decision::May)) {
            n += 1;
            return if n == 1 { Action::No } else { Action::Yes };
        }
        no_or_first(g)
    });
    assert_eq!(g.obj(top).zone, Zone::Graveyard);

    // Not a Zombie (a Plains): only the graveyard question.
    let mut g = game2();
    let ghoul = put(&mut g, 0, "Archghoul of Thraben");
    let top = *g.players[0].library.last().unwrap();
    let mut asked = 0;
    murder(&mut g, ghoul, |g: &Game| {
        if matches!(g.decision, Some(Decision::May)) {
            asked += 1;
            return Action::Yes;
        }
        first(g)
    });
    assert_eq!(asked, 1);
    assert_eq!(g.obj(top).zone, Zone::Graveyard);
}

#[test]
fn repulsive_mutation_counters_unless_its_controller_pays_the_greatest_power() {
    for pay in [false, true] {
        let mut g = game2();
        turn_of(&mut g, 4, 1);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let bears = hand(&mut g, 1, "Grizzly Bears");
        act(&mut g, Action::Cast(bears));
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        let m = hand(&mut g, 0, "Repulsive Mutation");
        act(&mut g, Action::CastX(m, 2));
        let mut asked = None;
        run(&mut g, |g: &Game| {
            if let Some(Decision::MayPay { cost }) = &g.decision {
                asked = Some((g.pending, cost.generic));
                return if pay { Action::Yes } else { Action::No };
            }
            let l = g.legal_actions();
            for t in [Target::Object(mine), Target::Object(bears)] {
                if l.contains(&Action::Target(t)) {
                    return Action::Target(t);
                }
            }
            first(g)
        });
        assert_eq!(g.obj(mine).counters, 2);
        // Seat 1 decides, and pays the Bears' 2 + 2 counters = {4}.
        assert_eq!(asked, Some((Pending::Decide(1), 4)));
        let zone = if pay { Zone::Battlefield } else { Zone::Graveyard };
        assert_eq!(g.obj(bears).zone, zone, "paid: {pay}");
    }
}

#[test]
fn accumulate_wisdom_takes_all_three_with_three_lessons() {
    let mut g = game2();
    for _ in 0..3 {
        graveyard(&mut g, 0, "Accumulate Wisdom");
    }
    let c = hand(&mut g, 0, "Accumulate Wisdom");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n - 1 + 3);

    let mut g = game2();
    for _ in 0..2 {
        graveyard(&mut g, 0, "Accumulate Wisdom");
    }
    let c = hand(&mut g, 0, "Accumulate Wisdom");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n - 1 + 1);
}

// ---- precons and the rest ----

#[test]
fn court_of_ire_deals_seven_as_monarch_else_two_at_four_seats() {
    let mut g = multi(4);
    let court = hand(&mut g, 0, "Court of Ire");
    cast_with(&mut g, court, first);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    let before = life(&g)[2];
    to_upkeep_target(&mut g, 5, 0);
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g)[2], before - 7);
    // Not the monarch: 2.
    g.monarch = None;
    let before = life(&g)[2];
    to_upkeep_target(&mut g, 9, 0);
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g)[2], before - 2);
}

#[test]
fn grey_knight_paragon_destroys_an_attacker_or_exiles_a_demon() {
    for (name, zone) in [
        ("Grizzly Bears", Zone::Graveyard),
        ("Indulgent Tormentor", Zone::Exile),
    ] {
        let mut g = game2();
        let x = put(&mut g, 1, name);
        g.start_turn(4, 1);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        act(&mut g, Action::Attack(x));
        act(&mut g, Action::FinishAttacks);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        let k = hand(&mut g, 0, "Grey Knight Paragon");
        act(&mut g, Action::Cast(k));
        run(&mut g, pick(vec![Target::Object(x)]));
        assert_eq!(g.obj(x).zone, zone, "{name}");
    }
}

#[test]
fn misfortune_teller_makes_a_rogue_a_treasure_or_three_life() {
    for (card, rogues, treasures, gain) in [
        ("Grizzly Bears", 1, 0, 0),
        ("Forest", 0, 1, 0),
        ("Murder", 0, 0, 3),
    ] {
        let mut g = game2();
        let x = graveyard(&mut g, 1, card);
        let t = hand(&mut g, 0, "Misfortune Teller");
        let before = life(&g)[0];
        cast_with(&mut g, t, pick(vec![Target::Object(x)]));
        assert_eq!(g.obj(x).zone, Zone::Exile, "{card}");
        assert_eq!(tokens(&g, 0, "Rogue").len(), rogues, "{card}");
        assert_eq!(tokens(&g, 0, "Treasure").len(), treasures, "{card}");
        assert_eq!(life(&g)[0], before + gain, "{card}");
    }
}

#[test]
fn plaxmanta_is_sacrificed_unless_green_was_spent() {
    for (lands, stays) in [
        (&["Island", "Island"][..], false),
        (&["Island", "Forest"][..], true),
    ] {
        let mut g = bare(2, lands);
        let x = hand(&mut g, 0, "Plaxmanta");
        cast_with(&mut g, x, first);
        let zone = if stays { Zone::Battlefield } else { Zone::Graveyard };
        assert_eq!(g.obj(x).zone, zone, "{lands:?}");
    }
}

#[test]
fn azorius_herald_gains_four_and_is_sacrificed_unless_blue_was_spent() {
    for (lands, stays) in [
        (&["Plains", "Plains", "Plains"][..], false),
        (&["Plains", "Plains", "Island"][..], true),
    ] {
        let mut g = bare(2, lands);
        let x = hand(&mut g, 0, "Azorius Herald");
        let before = life(&g)[0];
        cast_with(&mut g, x, first);
        assert_eq!(life(&g)[0], before + 4);
        let zone = if stays { Zone::Battlefield } else { Zone::Graveyard };
        assert_eq!(g.obj(x).zone, zone, "{lands:?}");
    }
}

#[test]
fn promise_of_bunrei_trades_itself_for_four_spirits() {
    let mut g = game2();
    let promise = put(&mut g, 0, "Promise of Bunrei");
    let a = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, a, first);
    assert_eq!(g.obj(promise).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 4);
}

#[test]
fn thrilling_discovery_may_discard_two_to_draw_three() {
    let mut g = game2();
    hand(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Murder");
    let c = hand(&mut g, 0, "Thrilling Discovery");
    let (n, before) = (hand_len(&g, 0), life(&g)[0]);
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(hand_len(&g, 0), n - 1 - 2 + 3);
    assert_eq!(life(&g)[0], before + 2);

    // Declined: no discard, no draw.
    let mut g = game2();
    hand(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Murder");
    let c = hand(&mut g, 0, "Thrilling Discovery");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, no_or_first);
    assert_eq!(hand_len(&g, 0), n - 1);
}

#[test]
fn sacred_mesa_eats_a_pegasus_or_itself() {
    let mut g = game2();
    let mesa = put(&mut g, 0, "Sacred Mesa");
    act(&mut g, Action::Activate(mesa, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Pegasus").len(), 1);
    g.start_turn(5, 0);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    assert_eq!(g.obj(mesa).zone, Zone::Battlefield);
    assert_eq!(
        tokens(&g, 0, "Pegasus").len(),
        0,
        "the Pegasus went instead (first legal: Yes, Pick)"
    );
    // No Pegasus: no question, the Mesa goes.
    g.start_turn(7, 0);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    assert_eq!(g.obj(mesa).zone, Zone::Graveyard);
}

#[test]
fn stoic_farmer_puts_plains_in_play_when_behind_on_lands_at_four_seats() {
    for (behind, zone) in [(true, Zone::Battlefield), (false, Zone::Hand)] {
        let mut g = multi(4);
        if behind {
            put(&mut g, 2, "Plains"); // the opponent across the table
        }
        let f = hand(&mut g, 0, "Stoic Farmer");
        let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
        let n = hand_len(&g, 0);
        cast_with(&mut g, f, first);
        let now = g.permanents(0).filter(|&x| g.types_of(x).land).count();
        if zone == Zone::Battlefield {
            assert_eq!(now, lands + 1);
            assert_eq!(hand_len(&g, 0), n - 1);
        } else {
            assert_eq!(now, lands);
            assert_eq!(hand_len(&g, 0), n);
        }
    }
}

#[test]
fn indulgent_tormentor_draws_unless_the_target_sacrifices_or_pays_three_at_four_seats() {
    // Seat 2 has no creature: only the life question; it pays.
    let mut g = multi(4);
    put(&mut g, 0, "Indulgent Tormentor");
    to_upkeep_target(&mut g, 5, 0);
    let n = hand_len(&g, 0);
    let before = life(&g)[2];
    let mut who = Vec::new();
    run(&mut g, |g: &Game| {
        if let Pending::Decide(q) = g.pending {
            who.push(q);
            return yes_or_first(g);
        }
        pick(vec![Target::Player(2)])(g)
    });
    assert_eq!(who, vec![2]);
    assert_eq!(life(&g)[2], before - 3);
    assert_eq!(hand_len(&g, 0), n);

    // Seat 1 has a creature and declines both: you draw.
    let mut g = multi(4);
    put(&mut g, 0, "Indulgent Tormentor");
    let bear = put(&mut g, 1, "Grizzly Bears");
    to_upkeep_target(&mut g, 5, 0);
    let n = hand_len(&g, 0);
    run(&mut g, |g: &Game| {
        if let Pending::Decide(q) = g.pending {
            assert_eq!(q, 1);
            return no_or_first(g);
        }
        pick(vec![Target::Player(1)])(g)
    });
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    assert_eq!(hand_len(&g, 0), n + 1);

    // It sacrifices instead.
    let mut g = game2();
    put(&mut g, 0, "Indulgent Tormentor");
    let bear = put(&mut g, 1, "Grizzly Bears");
    to_upkeep_target(&mut g, 5, 0);
    let n = hand_len(&g, 0);
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn unlicensed_disintegration_burns_the_controller_with_an_artifact() {
    for (artifact, burn) in [(false, 0), (true, 3)] {
        let mut g = game2();
        if artifact {
            put(&mut g, 0, "Sol Ring");
        }
        let bear = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Unlicensed Disintegration");
        let before = life(&g)[1];
        cast_with(&mut g, c, pick(vec![Target::Object(bear)]));
        assert_eq!(g.obj(bear).zone, Zone::Graveyard);
        assert_eq!(life(&g)[1], before - burn);
    }
}

#[test]
fn erratic_portal_bounces_unless_the_controller_pays_one_at_four_seats() {
    for pay in [false, true] {
        let mut g = multi(4);
        let portal = put(&mut g, 0, "Erratic Portal");
        let bear = put(&mut g, 2, "Grizzly Bears");
        act(&mut g, Action::Activate(portal, 0));
        let mut asked = None;
        run(&mut g, |g: &Game| {
            if let Pending::Decide(q) = g.pending {
                asked = Some(q);
                return if pay { yes_or_first(g) } else { no_or_first(g) };
            }
            pick(vec![Target::Object(bear)])(g)
        });
        assert_eq!(asked, Some(2));
        let zone = if pay { Zone::Battlefield } else { Zone::Hand };
        assert_eq!(g.obj(bear).zone, zone, "paid: {pay}");
    }
}

#[test]
fn withering_curse_shrinks_or_with_infusion_destroys_all() {
    for (gained, big_dies) in [(0, false), (1, true)] {
        let mut g = multi(4);
        let small = put(&mut g, 2, "Grizzly Bears");
        let big = put(&mut g, 0, "Indulgent Tormentor"); // 5/3
        g.life_gained_this_turn[0] = gained;
        let c = hand(&mut g, 0, "Withering Curse");
        cast_with(&mut g, c, first);
        assert_eq!(g.obj(small).zone, Zone::Graveyard);
        let zone = if big_dies {
            Zone::Graveyard
        } else {
            Zone::Battlefield
        };
        assert_eq!(g.obj(big).zone, zone, "gained {gained}");
    }
}
