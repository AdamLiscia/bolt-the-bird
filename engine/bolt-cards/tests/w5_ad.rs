//! Cards push 5, lane AD: the cards it scripted (src/scripts/w5_ad.rs). Helpers from handoff/push4/test_helpers.rs and tests/w5_t.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step,
    Target, Zone,
};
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

// ---- Helpers of this lane ----

/// The card number of a grown token in the CMD pool, which lists every one in `GROWN_TOKENS` order.
fn grown(key: &str) -> usize {
    let set = set("CMD").unwrap();
    let keys = bolt_cards::scripts::GROWN_TOKENS;
    assert_eq!(set.grown_tokens.len(), keys.len(), "a row for each");
    let k = keys.iter().position(|&x| x == key);
    set.grown_tokens[k.unwrap_or_else(|| panic!("{key}"))]
}

/// A grown token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, key: &str) -> ObjId {
    let id = g.add_card(p, grown(key), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Kills `victim` with player 0's Murder, then resolves the whole stack.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(victim)));
    run(g, f);
}

/// Declares `attackers` at player `q` (or at the only defender), then resolves the triggers.
fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

/// Through combat damage to the second main phase, no blocks, triggers answered with the first choice.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
}

fn decision(g: &Game) -> bool {
    matches!(g.pending, Pending::Decide(_))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

// ---- Batch 1 ----

#[test]
fn benthic_infiltrator_makes_the_player_it_hit_exile_their_top_card() {
    let mut g = multi(4);
    let x = put(&mut g, 0, "Benthic Infiltrator");
    assert_eq!(g.colors_of(x), [false; 5], "devoid");
    assert!(g.keywords(x).has(Keywords::UNBLOCKABLE));
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    attack_with(&mut g, &[x], 2, first);
    finish_combat(&mut g);
    let now: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    assert_eq!(now, vec![libs[0], libs[1], libs[2] - 1, libs[3]]);
    assert_eq!(life(&g)[2], 39);
}

#[test]
fn omenspeaker_scries_two() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Omenspeaker");
    act(&mut g, Action::Cast(c));
    let mut saw = false;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::Scry { ref cards, .. }) if cards.len() == 2) {
            saw = true;
        }
        first(g)
    });
    assert!(saw, "scry 2");
}

#[test]
fn fade_into_antiquity_exiles_an_enchantment() {
    let mut g = game2();
    let e = put(&mut g, 1, "Builder's Blessing");
    let c = hand(&mut g, 0, "Fade into Antiquity");
    cast_with(&mut g, c, pick(vec![obj(e)]));
    assert_eq!(g.obj(e).zone, Zone::Exile);
}

#[test]
fn uktabi_orangutan_destroys_an_artifact() {
    let mut g = game2();
    let a = put(&mut g, 1, "Hedron Matrix");
    let c = hand(&mut g, 0, "Uktabi Orangutan");
    cast_with(&mut g, c, pick(vec![obj(a)]));
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
}

/// Seat 0 attacks seat `q` with `attacker`; seat `q` blocks with `blocker`; through damage.
fn attack_blocked(g: &mut Game, attacker: ObjId, q: usize, blocker: ObjId) {
    attack_with(g, &[attacker], q, first);
    advance(g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(g, Action::Block { blocker, attacker });
    act(g, Action::FinishBlocks);
    finish_combat(g);
}

#[test]
fn juvenile_gloomwidow_deals_damage_as_minus_counters() {
    let mut g = game2();
    let w = put(&mut g, 0, "Juvenile Gloomwidow");
    assert!(g.keywords(w).has(Keywords::REACH));
    let v = put(&mut g, 1, "Guardians of Akrasa");
    attack_blocked(&mut g, w, 1, v);
    assert_eq!(g.obj(v).damage, 0, "no damage marked");
    assert_eq!(g.toughness(v), 3, "a -1/-1 counter");
}

#[test]
fn indatha_crystal_taps_for_three_colours_and_cycles() {
    let mut g = game2();
    let x = put(&mut g, 0, "Indatha Crystal");
    let src = g
        .mana_sources(0)
        .into_iter()
        .find(|s| s.0 == x)
        .expect("a mana source")
        .1;
    assert_eq!(src.colors, [true, false, true, false, true]);
    let c = hand(&mut g, 0, "Indatha Crystal");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n, "one card out, one drawn");
}

#[test]
fn orochi_sustainer_taps_for_green() {
    let mut g = game2();
    let x = put(&mut g, 0, "Orochi Sustainer");
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(x, 4));
    assert_eq!(g.players[0].pool.len(), 1);
    assert!(g.players[0].pool[0].colors[4]);
}

#[test]
fn blightsoil_druid_taps_for_green_and_costs_a_life() {
    let mut g = game2();
    let x = put(&mut g, 0, "Blightsoil Druid");
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(x, 4));
    assert_eq!(g.players[0].pool.len(), 1);
    assert!(g.players[0].pool[0].colors[4]);
    assert_eq!(life(&g)[0], 39);
}

#[test]
fn faithful_watchdog_enters_with_three_counters() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Faithful Watchdog");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).counters, 3);
    assert_eq!((g.power(c), g.toughness(c)), (3, 3));
    assert!(g.keywords(c).has(Keywords::VIGILANCE));
}

#[test]
fn vulshok_sorcerer_pings_a_far_opponent() {
    let mut g = multi(4);
    let x = put(&mut g, 0, "Vulshok Sorcerer");
    act(&mut g, Action::Activate(x, 0));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert!(g.obj(x).tapped);
}

#[test]
fn explosive_shot_deals_four() {
    let mut g = game2();
    let v = put(&mut g, 1, "Guardians of Akrasa");
    let c = hand(&mut g, 0, "Explosive Shot");
    cast_with(&mut g, c, pick(vec![obj(v)]));
    assert_eq!(g.obj(v).zone, Zone::Graveyard);
}

#[test]
fn shatter_destroys_an_artifact() {
    let mut g = game2();
    let a = put(&mut g, 1, "Hedron Matrix");
    let c = hand(&mut g, 0, "Shatter");
    cast_with(&mut g, c, pick(vec![obj(a)]));
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
}

#[test]
fn alchemax_slayer_bots_taps_and_stuns_once() {
    let mut g = game2();
    let v = put(&mut g, 1, "Guardians of Akrasa");
    let c = hand(&mut g, 0, "Alchemax Slayer-Bots");
    cast_with(&mut g, c, pick(vec![obj(v)]));
    assert!(g.obj(v).tapped);
    assert_eq!(g.obj(v).stun, 1);
}

#[test]
fn grey_havens_navigator_scries_one() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Grey Havens Navigator");
    assert!(g.def_of(c).keywords.has(Keywords::FLASH));
    act(&mut g, Action::Cast(c));
    let mut saw = false;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::Scry { ref cards, .. }) if cards.len() == 1) {
            saw = true;
        }
        first(g)
    });
    assert!(saw);
}

#[test]
fn inkfathom_infiltrator_cant_block_or_be_blocked() {
    let g = {
        let mut g = game2();
        put(&mut g, 0, "Inkfathom Infiltrator");
        g
    };
    let x = named(&g, 0, "Inkfathom Infiltrator")[0];
    assert!(g.keywords(x).has(Keywords::CANT_BLOCK));
    assert!(g.keywords(x).has(Keywords::UNBLOCKABLE));
}

#[test]
fn stickytongue_sentinel_may_return_another_permanent() {
    let mut g = game2();
    let o = put(&mut g, 0, "Omenspeaker");
    let c = hand(&mut g, 0, "Stickytongue Sentinel");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&c), "another permanent");
        pick(vec![obj(o)])(g)
    });
    assert_eq!(g.obj(o).zone, Zone::Hand);
    // Up to one: none is fine.
    let c2 = hand(&mut g, 0, "Stickytongue Sentinel");
    act(&mut g, Action::Cast(c2));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::No) {
            Action::No
        } else if let Some(a) = l.iter().find(|a| !matches!(a, Action::Target(_))) {
            *a
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(c2).zone, Zone::Battlefield);
}

#[test]
fn dragonborn_looter_loots() {
    let mut g = game2();
    let x = put(&mut g, 0, "Dragonborn Looter");
    hand(&mut g, 0, "Shatter");
    let n = hand_len(&g, 0);
    let gy = g.players[0].graveyard.len();
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(g.players[0].graveyard.len(), gy + 1);
}

#[test]
fn fire_nation_s_conquest_pumps_only_yours() {
    let mut g = game2();
    put(&mut g, 0, "Fire Nation's Conquest");
    let a = put(&mut g, 0, "Omenspeaker");
    let b = put(&mut g, 1, "Omenspeaker");
    assert_eq!((g.power(a), g.toughness(a)), (2, 3));
    assert_eq!((g.power(b), g.toughness(b)), (1, 3));
}

#[test]
fn guardians_of_akrasa_exalts_a_lone_attacker() {
    let mut g = multi(4);
    put(&mut g, 0, "Guardians of Akrasa");
    let a = put(&mut g, 0, "Omenspeaker");
    attack_with(&mut g, &[a], 2, first);
    assert_eq!(g.power(a), 2);
}

#[test]
fn syndicate_enforcer_extorts_every_opponent() {
    let mut g = multi(4);
    put(&mut g, 0, "Syndicate Enforcer");
    let c = hand(&mut g, 0, "Shatter");
    let a = put(&mut g, 2, "Hedron Matrix");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            pick(vec![obj(a)])(g)
        }
    });
    assert_eq!(life(&g), vec![43, 39, 39, 39]);
}

#[test]
fn chosen_by_heliod_draws_and_gives_two_toughness() {
    let mut g = game2();
    let v = put(&mut g, 0, "Omenspeaker");
    let c = hand(&mut g, 0, "Chosen by Heliod");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, pick(vec![obj(v)]));
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(g.toughness(v), 5);
}

// ---- Batch 2 ----

#[test]
fn unlucky_drop_tucks_an_artifact() {
    let mut g = game2();
    let a = put(&mut g, 1, "Hedron Matrix");
    let c = hand(&mut g, 0, "Unlucky Drop");
    cast_with(&mut g, c, pick(vec![obj(a)]));
    assert_eq!(g.obj(a).zone, Zone::Library);
}

#[test]
fn shattered_perception_wheels_and_flashes_back() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Shattered Perception");
    hand(&mut g, 0, "Shatter");
    hand(&mut g, 0, "Shatter");
    let n = hand_len(&g, 0) - 1;
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert!(g.legal_actions().contains(&Action::CastFlashback(c)));
}

#[test]
fn rob_the_archives_exiles_two_to_play() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Rob the Archives");
    let top: Vec<ObjId> = g.players[0].library.iter().rev().take(2).copied().collect();
    cast_with(&mut g, c, no_or_first);
    for x in top {
        assert_eq!(g.obj(x).zone, Zone::Exile);
    }
}

#[test]
fn rob_the_archives_casualty_copies_it() {
    let mut g = game2();
    let o = put(&mut g, 0, "Omenspeaker");
    let c = hand(&mut g, 0, "Rob the Archives");
    let lib = g.players[0].library.len();
    act(&mut g, Action::CastWith(c, o));
    run(&mut g, first);
    assert_eq!(g.obj(o).zone, Zone::Graveyard);
    assert_eq!(g.players[0].library.len(), lib - 4, "the copy exiles two more");
}

#[test]
fn furnace_hellkite_firebreathes() {
    let mut g = game2();
    let x = put(&mut g, 0, "Furnace Hellkite");
    assert!(g.keywords(x).has(Keywords::FLYING));
    assert!(g.def_of(x).reduction.is_some());
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(g.power(x), 6);
}

#[test]
fn howl_from_beyond_pumps_by_x() {
    let mut g = game2();
    let v = put(&mut g, 0, "Omenspeaker");
    let c = hand(&mut g, 0, "Howl from Beyond");
    act(&mut g, Action::CastX(c, 3));
    run(&mut g, pick(vec![obj(v)]));
    assert_eq!((g.power(v), g.toughness(v)), (4, 3));
}

#[test]
fn vivien_s_grizzly_takes_a_creature_or_bottoms_the_card() {
    let mut g = game2();
    let x = put(&mut g, 0, "Vivien's Grizzly");
    let top = g.add_card(0, cid("Omenspeaker"), Zone::Library);
    act(&mut g, Action::Activate(x, 0));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(top).zone, Zone::Hand);
    // A Plains goes to the bottom.
    let top = *g.players[0].library.last().unwrap();
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(g.players[0].library[0], top);
}

#[test]
fn fates_reversal_returns_a_creature_card_and_ventures() {
    let mut g = game2();
    let dead = graveyard(&mut g, 0, "Omenspeaker");
    let c = hand(&mut g, 0, "Fates' Reversal");
    cast_with(&mut g, c, pick(vec![obj(dead)]));
    assert_eq!(g.obj(dead).zone, Zone::Hand);
    // With no target it still ventures (resolves).
    let c = hand(&mut g, 0, "Fates' Reversal");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn falkenrath_celebrants_makes_two_blood() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Falkenrath Celebrants");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Blood").len(), 2);
    assert!(g.keywords(c).has(Keywords::MENACE));
}

#[test]
fn planar_portal_tutors() {
    let mut g = game2();
    let x = put(&mut g, 0, "Planar Portal");
    let want = g.add_card(0, cid("Omenspeaker"), Zone::Library);
    act(&mut g, Action::Activate(x, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(want)) {
            Action::Pick(want)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(want).zone, Zone::Hand);
}

#[test]
fn fire_of_orthanc_destroys_a_land_and_grounds_blockers() {
    let mut g = game2();
    let land = g.permanents(1).find(|&x| g.def_of(x).name == "Forest").unwrap();
    let a = put(&mut g, 0, "Omenspeaker");
    let b = put(&mut g, 1, "Omenspeaker");
    let c = hand(&mut g, 0, "Fire of Orthanc");
    cast_with(&mut g, c, pick(vec![obj(land)]));
    assert_eq!(g.obj(land).zone, Zone::Graveyard);
    attack_with(&mut g, &[a], 1, first);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 200);
        let l = g.legal_actions();
        assert!(
            !l.contains(&Action::Block {
                blocker: b,
                attacker: a
            }),
            "it can't block"
        );
        let next = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        act(&mut g, next);
    }
    assert_eq!(life(&g)[1], 39);
}

/// Player 0 casts Explosive Shot at a creature of seat 1's and holds priority.
fn shot_on_stack(g: &mut Game) -> ObjId {
    let v = put(g, 1, "Omenspeaker");
    let c = hand(g, 0, "Explosive Shot");
    act(g, Action::Cast(c));
    act(g, Action::Target(obj(v)));
    assert_eq!(g.items.len(), 1);
    v
}

#[test]
fn spiketail_hatchling_counters_unless_paid() {
    let mut g = game2();
    let x = put(&mut g, 0, "Spiketail Hatchling");
    let v = shot_on_stack(&mut g);
    act(&mut g, Action::Activate(x, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::No) {
            Action::No
        } else {
            l.iter()
                .copied()
                .find(|a| matches!(a, Action::Target(Target::Object(_))))
                .unwrap_or(l[0])
        }
    });
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
    assert_eq!(g.obj(v).zone, Zone::Battlefield, "the shot was countered");
}

#[test]
fn soratami_savant_returns_a_land_to_counter() {
    let mut g = game2();
    let x = put(&mut g, 0, "Soratami Savant");
    let v = shot_on_stack(&mut g);
    let lands = g.permanents(0).filter(|&y| g.types_of(y).land).count();
    let island = g.permanents(0).find(|&y| g.def_of(y).name == "Island").unwrap();
    act(&mut g, Action::ActivateWith(x, 0, island));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::No) {
            Action::No
        } else {
            l.iter()
                .copied()
                .find(|a| matches!(a, Action::Target(Target::Object(_)) | Action::Pick(_)))
                .unwrap_or(l[0])
        }
    });
    assert_eq!(g.permanents(0).filter(|&y| g.types_of(y).land).count(), lands - 1);
    assert_eq!(g.obj(v).zone, Zone::Battlefield, "the shot was countered");
}

#[test]
fn snarling_wolf_pumps_once_a_turn() {
    let mut g = game2();
    let x = put(&mut g, 0, "Snarling Wolf");
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(g.power(x), 3);
    assert!(!g.legal_actions().contains(&Action::Activate(x, 0)));
}

#[test]
fn goblin_tomb_raider_needs_an_artifact() {
    let mut g = game2();
    let x = put(&mut g, 0, "Goblin Tomb Raider");
    assert_eq!(g.power(x), 1);
    assert!(!g.keywords(x).has(Keywords::HASTE));
    put(&mut g, 0, "Hedron Matrix");
    assert_eq!(g.power(x), 2);
    assert!(g.keywords(x).has(Keywords::HASTE));
}

#[test]
fn geology_enthusiast_makes_a_tapped_powerstone_and_draws() {
    let mut g = game2();
    let x = put(&mut g, 0, "Geology Enthusiast");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(x).counters, 1);
    turn_of(&mut g, 4, 1);
    let stones = tokens(&g, 0, "Powerstone");
    assert_eq!(stones.len(), 1);
    assert!(g.obj(stones[0]).tapped);
}

#[test]
fn sentinel_of_the_nameless_city_maps_on_entering_and_attacking() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Sentinel of the Nameless City");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Map").len(), 1);
    g.objects[c.0 as usize].since_turn = 0;
    attack_with(&mut g, &[c], 1, first);
    assert_eq!(tokens(&g, 0, "Map").len(), 2);
}

#[test]
fn krosan_wayfarer_puts_a_land_from_hand() {
    let mut g = game2();
    let x = put(&mut g, 0, "Krosan Wayfarer");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(x, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(land)) {
            Action::Pick(land)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(land).zone, Zone::Battlefield);
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
}

// ---- Batch 3 ----

#[test]
fn teetering_peaks_enters_tapped_and_pumps() {
    let mut g = game2();
    let v = put(&mut g, 0, "Omenspeaker");
    let land = hand(&mut g, 0, "Teetering Peaks");
    act(&mut g, Action::PlayLand(land));
    run(&mut g, pick(vec![obj(v)]));
    assert!(g.obj(land).tapped);
    assert_eq!(g.power(v), 3);
}

#[test]
fn history_of_benalia_makes_two_knights_then_pumps_them() {
    let mut g = game2();
    let c = hand(&mut g, 0, "History of Benalia");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Knight").len(), 1);
    turn_of(&mut g, 5, 0);
    let knights = tokens(&g, 0, "Knight");
    assert_eq!(knights.len(), 2);
    assert!(g.keywords(knights[0]).has(Keywords::VIGILANCE));
    turn_of(&mut g, 7, 0);
    assert_eq!((g.power(knights[0]), g.toughness(knights[0])), (4, 3));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn kami_of_the_waning_moon_gives_fear_on_a_spirit_spell() {
    let mut g = game2();
    put(&mut g, 0, "Kami of the Waning Moon");
    let v = put(&mut g, 0, "Omenspeaker");
    let spirit = hand(&mut g, 0, "Kami of the Waning Moon");
    cast_with(&mut g, spirit, pick(vec![obj(v)]));
    assert!(g.keywords(v).has(Keywords::FEAR));
    // Not on a non-Spirit spell.
    let w = put(&mut g, 0, "Omenspeaker");
    let other = hand(&mut g, 0, "Omenspeaker");
    cast_with(&mut g, other, pick(vec![obj(w)]));
    assert!(!g.keywords(w).has(Keywords::FEAR));
}

#[test]
fn kami_of_the_waning_moon_counts_a_changeling_spell_as_a_spirit() {
    supported("Changeling Outcast");
    let mut g = game2();
    put(&mut g, 0, "Kami of the Waning Moon");
    let v = put(&mut g, 0, "Omenspeaker");
    let c = hand(&mut g, 0, "Changeling Outcast");
    let mut asked = 0;
    cast_with(&mut g, c, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            asked += 1;
        }
        pick(vec![obj(v)])(g)
    });
    assert_eq!(asked, 1, "one trigger");
    assert!(g.keywords(v).has(Keywords::FEAR));
}

#[test]
fn serene_steward_pays_w_for_a_counter_when_you_gain_life() {
    let mut g = game2();
    put(&mut g, 0, "Serene Steward");
    let v = put(&mut g, 0, "Omenspeaker");
    // Gain life: Syndicate Enforcer's extort on a Shatter.
    put(&mut g, 0, "Syndicate Enforcer");
    let art = put(&mut g, 1, "Hedron Matrix");
    let c = hand(&mut g, 0, "Shatter");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            pick(vec![obj(art), obj(v)])(g)
        }
    });
    assert_eq!(g.obj(art).zone, Zone::Graveyard);
    assert_eq!(life(&g)[0], 41);
    assert_eq!(g.obj(v).counters, 1);
}

#[test]
fn soul_channeling_regenerates_for_two_life() {
    let mut g = game2();
    let v = put(&mut g, 0, "Omenspeaker");
    let a = hand(&mut g, 0, "Soul Channeling");
    cast_with(&mut g, a, pick(vec![obj(v)]));
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 38);
    murder(&mut g, v, first);
    assert_eq!(g.obj(v).zone, Zone::Battlefield, "regenerated");
    assert!(g.obj(v).tapped);
}

#[test]
fn dark_privilege_pumps_and_regenerates_for_a_creature() {
    let mut g = game2();
    let v = put(&mut g, 0, "Omenspeaker");
    let fodder = put(&mut g, 0, "Orochi Sustainer");
    let a = hand(&mut g, 0, "Dark Privilege");
    cast_with(&mut g, a, pick(vec![obj(v)]));
    assert_eq!((g.power(v), g.toughness(v)), (2, 4));
    act(&mut g, Action::ActivateWith(a, 0, fodder));
    settle(&mut g);
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard);
    murder(&mut g, v, first);
    assert_eq!(g.obj(v).zone, Zone::Battlefield, "regenerated");
}

#[test]
fn solidarity_gives_your_creatures_five_toughness() {
    let mut g = game2();
    let a = put(&mut g, 0, "Omenspeaker");
    let b = put(&mut g, 1, "Omenspeaker");
    let c = hand(&mut g, 0, "Solidarity");
    cast_with(&mut g, c, first);
    assert_eq!(g.toughness(a), 8);
    assert_eq!(g.toughness(b), 3);
}

#[test]
fn cenote_scout_explores() {
    let mut g = game2();
    let top = g.add_card(0, cid("Omenspeaker"), Zone::Library);
    let c = hand(&mut g, 0, "Cenote Scout");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(g.obj(c).counters, 1, "a nonland: a counter");
    assert!(matches!(g.obj(top).zone, Zone::Library | Zone::Graveyard));
    let land = g.add_card(0, cid("Forest"), Zone::Library);
    let c2 = hand(&mut g, 0, "Cenote Scout");
    cast_with(&mut g, c2, no_or_first);
    assert_eq!(g.obj(land).zone, Zone::Hand);
    assert_eq!(g.obj(c2).counters, 0);
}

#[test]
fn leshrac_s_rite_gives_swampwalk() {
    let mut g = game2();
    let v = put(&mut g, 0, "Omenspeaker");
    let a = hand(&mut g, 0, "Leshrac's Rite");
    cast_with(&mut g, a, pick(vec![obj(v)]));
    assert!(g.keywords(v).has(Keywords::SWAMPWALK));
}

#[test]
fn mark_of_the_vampire_gives_two_and_lifelink() {
    let mut g = game2();
    let v = put(&mut g, 0, "Omenspeaker");
    let a = hand(&mut g, 0, "Mark of the Vampire");
    cast_with(&mut g, a, pick(vec![obj(v)]));
    assert_eq!((g.power(v), g.toughness(v)), (3, 5));
    assert!(g.keywords(v).has(Keywords::LIFELINK));
}

#[test]
fn contraband_kingpin_scries_when_an_artifact_enters() {
    let mut g = game2();
    put(&mut g, 0, "Contraband Kingpin");
    let c = hand(&mut g, 0, "Planar Portal");
    act(&mut g, Action::Cast(c));
    let mut saw = false;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::Scry { ref cards, .. }) if cards.len() == 1) {
            saw = true;
        }
        first(g)
    });
    assert!(saw);
}

#[test]
fn wretched_anurid_costs_a_life_for_any_creature() {
    let mut g = game2();
    put(&mut g, 0, "Wretched Anurid");
    let a = hand(&mut g, 0, "Orochi Sustainer");
    cast_with(&mut g, a, first);
    assert_eq!(life(&g)[0], 39);
    turn_of(&mut g, 4, 1);
    let b = hand(&mut g, 1, "Orochi Sustainer");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g)[0], 38);
}

#[test]
fn wretched_anurid_costs_a_life_for_a_far_opponents_creature_at_four_seats() {
    let mut g = multi(4);
    put(&mut g, 0, "Wretched Anurid");
    turn_of(&mut g, 5, 2);
    let b = hand(&mut g, 2, "Orochi Sustainer");
    cast_with(&mut g, b, first);
    assert_eq!(
        life(&g),
        vec![39, 40, 40, 40],
        "only the Anurid's controller loses life"
    );
}

#[test]
fn feeling_of_dread_taps_up_to_two_different_creatures_and_flashes_back() {
    supported("Feeling of Dread");
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Feeling of Dread");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(a)));
    assert!(!object_targets(&g).contains(&a), "not the same creature twice");
    act(&mut g, Action::Target(obj(b)));
    settle(&mut g);
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    // Flashback, choosing only one.
    let d = put(&mut g, 1, "Grizzly Bears");
    let e = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::CastFlashback(c));
    act(&mut g, Action::Target(obj(d)));
    run(&mut g, no_or_first); // "up to": stop after one
    assert!(g.obj(d).tapped && !g.obj(e).tapped);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn grand_entryway_makes_a_glimmer_and_the_rotunda_counters_two_creatures() {
    supported("Grand Entryway // Elegant Rotunda");
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let room = hand(&mut g, 0, "Grand Entryway // Elegant Rotunda");
    cast_with(&mut g, room, first);
    assert_eq!(g.obj(room).zone, Zone::Battlefield);
    let glimmer = tokens(&g, 0, "Glimmer");
    assert_eq!(glimmer.len(), 1);
    assert_eq!((g.power(glimmer[0]), g.toughness(glimmer[0])), (1, 1));
    assert_eq!(
        (g.obj(a).counters, g.obj(b).counters),
        (0, 0),
        "the Rotunda is locked"
    );
    act(&mut g, Action::Activate(room, bolt_core::ROOM_UNLOCK + 1));
    let mut offered_again = false;
    let mut picked = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        for x in [a, b] {
            if !picked.contains(&x) && l.contains(&Action::Target(obj(x))) {
                picked.push(x);
                return Action::Target(obj(x));
            }
        }
        if picked.len() == 1 && l.contains(&Action::Target(obj(picked[0]))) {
            offered_again = true;
        }
        l[0]
    });
    assert!(!offered_again, "not the same creature twice");
    assert_eq!((g.obj(a).counters, g.obj(b).counters), (1, 1));
    assert_eq!(
        tokens(&g, 0, "Glimmer").len(),
        1,
        "unlocking the Rotunda makes no Glimmer"
    );
}

#[test]
fn now_for_wrath_counters_vigilance_and_the_ring() {
    let mut g = game2();
    let a = put(&mut g, 0, "Omenspeaker");
    let b = put(&mut g, 1, "Omenspeaker");
    let c = hand(&mut g, 0, "Now for Wrath, Now for Ruin!");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(a).counters, 1);
    assert!(g.keywords(a).has(Keywords::VIGILANCE));
    assert_eq!(g.obj(b).counters, 0);
}

#[test]
fn hexgold_hoverwings_brings_a_flying_rebel() {
    let mut g = game2();
    let other = put(&mut g, 0, "Omenspeaker");
    let c = hand(&mut g, 0, "Hexgold Hoverwings");
    cast_with(&mut g, c, first);
    let rebel = tokens(&g, 0, "Rebel");
    assert_eq!(rebel.len(), 1);
    assert!(g.keywords(rebel[0]).has(Keywords::FLYING));
    assert_eq!(g.power(rebel[0]), 3);
    assert_eq!(g.power(other), 1, "not equipped");
}

#[test]
fn knighted_myr_adapts_into_double_strike() {
    let mut g = game2();
    let x = put(&mut g, 0, "Knighted Myr");
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(g.obj(x).counters, 1);
    assert!(g.keywords(x).has(Keywords::DOUBLE_STRIKE));
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(g.obj(x).counters, 1, "adapt does nothing with a counter");
}

#[test]
fn imperial_oath_makes_three_samurai_and_scries_three() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Imperial Oath");
    act(&mut g, Action::Cast(c));
    let mut saw = false;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::Scry { ref cards, .. }) if cards.len() == 3) {
            saw = true;
        }
        first(g)
    });
    assert!(saw);
    let s = tokens(&g, 0, "Samurai");
    assert_eq!(s.len(), 3);
    assert!(g.keywords(s[0]).has(Keywords::VIGILANCE));
}

// ---- Batch 4 ----

#[test]
fn kitesail_gives_one_power_and_flying() {
    let mut g = game2();
    let v = put(&mut g, 0, "Omenspeaker");
    let k = put(&mut g, 0, "Kitesail");
    act(&mut g, Action::Activate(k, 0));
    run(&mut g, pick(vec![obj(v)]));
    assert_eq!(g.power(v), 2);
    assert!(g.keywords(v).has(Keywords::FLYING));
}

#[test]
fn drainpipe_vermin_makes_a_far_player_discard() {
    let mut g = multi(4);
    let v = put(&mut g, 0, "Drainpipe Vermin");
    hand(&mut g, 2, "Shatter");
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    murder(&mut g, v, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            pick(vec![Target::Player(2)])(g)
        }
    });
    assert_eq!(hand_len(&g, 2), hands[2] - 1);
    assert_eq!(hand_len(&g, 1), hands[1]);
    assert_eq!(hand_len(&g, 3), hands[3]);
}

#[test]
fn selesnya_keyrune_taps_for_mana_and_becomes_a_wolf() {
    let mut g = game2();
    let x = put(&mut g, 0, "Selesnya Keyrune");
    let src = g
        .mana_sources(0)
        .into_iter()
        .find(|s| s.0 == x)
        .expect("a mana source")
        .1;
    assert_eq!(src.colors, [true, false, false, false, true]);
    assert!(!g.types_of(x).creature);
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert!(g.types_of(x).creature && g.types_of(x).artifact);
    assert_eq!((g.power(x), g.toughness(x)), (3, 3));
    assert!(g.has_subtype(x, "Wolf"));
}

#[test]
fn fire_nation_archers_burns_each_opponent_and_makes_a_soldier() {
    let mut g = multi(4);
    let x = put(&mut g, 0, "Fire Nation Archers");
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 1);
    assert_eq!((g.power(s[0]), g.toughness(s[0])), (2, 2));
    assert_eq!(g.colors_of(s[0]), [false, false, false, true, false]);
}

#[test]
fn colossal_dreadmask_comes_with_a_germ() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Colossal Dreadmask");
    cast_with(&mut g, c, first);
    let germ = tokens(&g, 0, "Phyrexian Germ");
    let germ = if germ.is_empty() {
        tokens(&g, 0, "Germ")
    } else {
        germ
    };
    assert_eq!(germ.len(), 1);
    assert_eq!((g.power(germ[0]), g.toughness(germ[0])), (6, 6));
    assert!(g.keywords(germ[0]).has(Keywords::TRAMPLE));
}

#[test]
fn hornswoggle_counters_a_creature_spell_and_makes_treasure() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Omenspeaker");
    act(&mut g, Action::Cast(c));
    let h = hand(&mut g, 0, "Hornswoggle");
    act(&mut g, Action::Cast(h));
    run(&mut g, pick(vec![obj(c)]));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn selesnya_cluestone_draws_when_sacrificed() {
    let mut g = game2();
    let x = put(&mut g, 0, "Selesnya Cluestone");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
}

#[test]
fn doom_s_servo_guards_gains_and_mills() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Doom's Servo-Guards");
    let gy = g.players[0].graveyard.len();
    cast_with(&mut g, c, first);
    assert_eq!(life(&g)[0], 42);
    assert_eq!(g.players[0].graveyard.len(), gy + 2);
}

#[test]
fn rescue_returns_your_permanent() {
    let mut g = game2();
    let v = put(&mut g, 0, "Hedron Matrix");
    let theirs = put(&mut g, 1, "Hedron Matrix");
    let c = hand(&mut g, 0, "Rescue");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&theirs));
    run(&mut g, pick(vec![obj(v)]));
    assert_eq!(g.obj(v).zone, Zone::Hand);
}

#[test]
fn sandstone_bridge_enters_tapped_and_pumps() {
    let mut g = game2();
    let v = put(&mut g, 0, "Omenspeaker");
    let land = hand(&mut g, 0, "Sandstone Bridge");
    act(&mut g, Action::PlayLand(land));
    run(&mut g, pick(vec![obj(v)]));
    assert!(g.obj(land).tapped);
    assert_eq!((g.power(v), g.toughness(v)), (2, 4));
    assert!(g.keywords(v).has(Keywords::VIGILANCE));
}

#[test]
fn arrester_s_zeal_flies_only_in_your_main_phase() {
    let mut g = game2();
    let v = put(&mut g, 0, "Omenspeaker");
    let c = hand(&mut g, 0, "Arrester's Zeal");
    cast_with(&mut g, c, pick(vec![obj(v)]));
    assert_eq!(g.power(v), 3);
    assert!(g.keywords(v).has(Keywords::FLYING));
    // On an opponent's turn: no flying.
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    let w = put(&mut g, 0, "Omenspeaker");
    let c = hand(&mut g, 0, "Arrester's Zeal");
    let mut guard = 0;
    while g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 100);
        act(&mut g, Action::PassPriority);
    }
    cast_with(&mut g, c, pick(vec![obj(w)]));
    assert_eq!(g.power(w), 3);
    assert!(!g.keywords(w).has(Keywords::FLYING));
}

#[test]
fn aether_tradewinds_bounces_one_of_each() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Hedron Matrix");
    let theirs = put(&mut g, 1, "Omenspeaker");
    let c = hand(&mut g, 0, "Aether Tradewinds");
    cast_with(&mut g, c, pick(vec![obj(mine), obj(theirs)]));
    assert_eq!(g.obj(mine).zone, Zone::Hand);
    assert_eq!(g.obj(theirs).zone, Zone::Hand);
}

#[test]
fn spiteful_prankster_pings_a_far_player_when_another_creature_dies() {
    let mut g = multi(4);
    let x = put(&mut g, 0, "Spiteful Prankster");
    assert!(g.keywords(x).has(Keywords::FIRST_STRIKE), "your turn");
    let v = put(&mut g, 3, "Omenspeaker");
    murder(&mut g, v, pick(vec![obj(v), Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(x).has(Keywords::FIRST_STRIKE));
}

#[test]
fn teyo_gives_you_hexproof_and_makes_a_wall() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Teyo, the Shieldmage");
    cast_with(&mut g, x, first);
    assert!(g.def_of(x).player_hexproof);
    act(&mut g, Action::Loyalty(x, 0));
    settle(&mut g);
    let w = tokens(&g, 0, "Wall");
    assert_eq!(w.len(), 1);
    assert!(g.keywords(w[0]).has(Keywords::DEFENDER));
    assert_eq!((g.power(w[0]), g.toughness(w[0])), (0, 3));
}

#[test]
fn fae_offering_needs_a_creature_and_a_noncreature_spell() {
    let mut g = game2();
    put(&mut g, 0, "Fae Offering");
    let a = hand(&mut g, 0, "Omenspeaker");
    cast_with(&mut g, a, first);
    turn_of(&mut g, 4, 1);
    assert!(tokens(&g, 0, "Clue").is_empty(), "only a creature spell");
    turn_of(&mut g, 5, 0);
    let a = hand(&mut g, 0, "Omenspeaker");
    cast_with(&mut g, a, first);
    let b = hand(&mut g, 0, "Solidarity");
    cast_with(&mut g, b, first);
    turn_of(&mut g, 6, 1);
    for name in ["Clue", "Food", "Treasure"] {
        assert_eq!(tokens(&g, 0, name).len(), 1, "{name}");
    }
}

#[test]
fn dimir_cutpurse_makes_the_player_it_hit_discard() {
    let mut g = multi(4);
    let x = put(&mut g, 0, "Dimir Cutpurse");
    for p in 1..4 {
        hand(&mut g, p, "Shatter");
    }
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    attack_with(&mut g, &[x], 2, first);
    finish_combat(&mut g);
    let now: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(now, vec![hands[0] + 1, hands[1], hands[2] - 1, hands[3]]);
}

// ---- Batch 5 ----

#[test]
fn swarm_of_rats_counts_your_rats() {
    let mut g = game2();
    let x = put(&mut g, 0, "Swarm of Rats");
    assert_eq!((g.power(x), g.toughness(x)), (1, 1));
    put(&mut g, 0, "Swarm of Rats");
    put(&mut g, 1, "Swarm of Rats");
    assert_eq!(g.power(x), 2, "only yours");
}

#[test]
fn ichthyomorphosis_makes_a_blue_fish_with_no_abilities() {
    let mut g = game2();
    let v = put(&mut g, 1, "Furnace Hellkite");
    let a = hand(&mut g, 0, "Ichthyomorphosis");
    cast_with(&mut g, a, pick(vec![obj(v)]));
    assert_eq!((g.power(v), g.toughness(v)), (0, 1));
    assert!(!g.keywords(v).has(Keywords::FLYING));
    assert_eq!(g.colors_of(v), [false, true, false, false, false]);
    assert!(g.has_subtype(v, "Fish"));
    assert!(!g.has_subtype(v, "Dragon"));
}

#[test]
fn novice_dissector_sacrifices_another_for_a_counter() {
    let mut g = game2();
    let x = put(&mut g, 0, "Novice Dissector");
    let fodder = put(&mut g, 0, "Orochi Sustainer");
    let v = put(&mut g, 0, "Omenspeaker");
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(x, 0, x)),
        "another creature"
    );
    act(&mut g, Action::ActivateWith(x, 0, fodder));
    run(&mut g, pick(vec![obj(v)]));
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard);
    assert_eq!(g.obj(v).counters, 1);
}

#[test]
fn forbidding_watchtower_becomes_a_one_five_soldier() {
    let mut g = game2();
    let x = put(&mut g, 0, "Forbidding Watchtower");
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert!(g.types_of(x).creature && g.types_of(x).land);
    assert_eq!((g.power(x), g.toughness(x)), (1, 5));
    let land = hand(&mut g, 0, "Forbidding Watchtower");
    act(&mut g, Action::PlayLand(land));
    assert!(g.obj(land).tapped);
}

#[test]
fn webweaver_changeling_gains_five_with_three_creature_cards() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Webweaver Changeling");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g)[0], 40);
    assert!(g.has_subtype(c, "Elf"), "changeling");
    for _ in 0..3 {
        graveyard(&mut g, 0, "Omenspeaker");
    }
    let c = hand(&mut g, 0, "Webweaver Changeling");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g)[0], 45);
}

#[test]
fn oasis_prevents_one_damage() {
    let mut g = game2();
    let x = put(&mut g, 0, "Oasis");
    let v = put(&mut g, 0, "Orochi Sustainer");
    act(&mut g, Action::Activate(x, 0));
    run(&mut g, pick(vec![obj(v)]));
    turn_of(&mut g, 4, 1);
    // A 2-damage source would kill it; Explosive Shot deals 4, so ping with Vulshok Sorcerer.
    let pinger = put(&mut g, 1, "Vulshok Sorcerer");
    act(&mut g, Action::Activate(pinger, 0));
    run(&mut g, pick(vec![obj(v)]));
    assert_eq!(g.obj(v).damage, 1, "the shield lasts only that turn");
    let mut g = game2();
    let x = put(&mut g, 0, "Oasis");
    let v = put(&mut g, 0, "Orochi Sustainer");
    act(&mut g, Action::Activate(x, 0));
    run(&mut g, pick(vec![obj(v)]));
    let pinger = put(&mut g, 0, "Vulshok Sorcerer");
    act(&mut g, Action::Activate(pinger, 0));
    run(&mut g, pick(vec![obj(v)]));
    assert_eq!(g.obj(v).damage, 0, "prevented");
}

#[test]
fn concealed_weapon_attaches_when_turned_face_up() {
    let mut g = game2();
    let v = put(&mut g, 0, "Omenspeaker");
    let c = hand(&mut g, 0, "Concealed Weapon");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert!(g.obj(c).face_down);
    assert_eq!((g.power(c), g.toughness(c)), (2, 2));
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![obj(v)]));
    assert!(!g.obj(c).face_down);
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(v));
    assert_eq!(g.power(v), 4);
}

#[test]
fn sporeback_troll_grafts_and_regenerates_countered_creatures() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Sporeback Troll");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).counters, 2);
    let v = hand(&mut g, 0, "Omenspeaker");
    cast_with(&mut g, v, yes_or_first);
    assert_eq!(g.obj(v).counters, 1, "moved one counter");
    assert_eq!(g.obj(c).counters, 1);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![obj(v)]));
    murder(&mut g, v, first);
    assert_eq!(g.obj(v).zone, Zone::Battlefield, "regenerated");
}

#[test]
fn rift_bolt_suspends_then_is_cast_for_free() {
    let mut g = game2();
    let rb = hand(&mut g, 0, "Rift Bolt");
    act(&mut g, Action::Activate(rb, 0));
    settle(&mut g);
    assert_eq!(g.obj(rb).zone, Zone::Exile);
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(0)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(g.active, 0);
    act(&mut g, Action::Cast(rb));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 37);
    // Cast normally, it deals 3 too.
    let t = g.turn;
    turn_of(&mut g, t, 0);
    let c = hand(&mut g, 0, "Rift Bolt");
    let v = put(&mut g, 1, "Guardians of Akrasa");
    cast_with(&mut g, c, pick(vec![obj(v)]));
    assert_eq!(g.obj(v).damage, 3);
}

#[test]
fn blighted_burgeoning_incubates_and_adds_mana() {
    let mut g = game2();
    let land = g.permanents(0).find(|&x| g.def_of(x).name == "Forest").unwrap();
    let a = hand(&mut g, 0, "Blighted Burgeoning");
    cast_with(&mut g, a, pick(vec![obj(land)]));
    let inc = tokens(&g, 0, "Incubator");
    assert_eq!(inc.len(), 1);
    assert_eq!(g.obj(inc[0]).counters, 2);
    assert_eq!(g.obj(a).attached_to.map(|x| x.0), Some(land));
}

#[test]
fn enslaved_dwarf_pumps_only_a_black_creature() {
    let mut g = game2();
    let x = put(&mut g, 0, "Enslaved Dwarf");
    let black = put(&mut g, 0, "Wretched Anurid");
    let green = put(&mut g, 0, "Orochi Sustainer");
    act(&mut g, Action::Activate(x, 0));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&green));
        pick(vec![obj(black)])(g)
    });
    assert_eq!(g.power(black), 4);
    assert!(g.keywords(black).has(Keywords::FIRST_STRIKE));
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
}

// ---- Batch 6 ----

#[test]
fn spirit_bonds_pays_w_for_a_spirit_and_saves_a_non_spirit() {
    let mut g = game2();
    let e = put(&mut g, 0, "Spirit Bonds");
    let c = hand(&mut g, 0, "Omenspeaker");
    cast_with(&mut g, c, yes_or_first);
    let sp = tokens(&g, 0, "Spirit");
    assert_eq!(sp.len(), 1);
    assert!(g.keywords(sp[0]).has(Keywords::FLYING));
    assert_eq!(g.colors_of(sp[0]), [true, false, false, false, false]);
    // A token entering doesn't trigger it.
    act(&mut g, Action::ActivateWith(e, 0, sp[0]));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&sp[0]));
        pick(vec![obj(c)])(g)
    });
    assert!(g.keywords(c).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(tokens(&g, 0, "Spirit").len(), 0);
    // Declining the payment makes nothing.
    let c2 = hand(&mut g, 0, "Omenspeaker");
    cast_with(&mut g, c2, no_or_first);
    assert!(tokens(&g, 0, "Spirit").is_empty());
}

#[test]
fn team_pennant_equips_tokens_for_one() {
    let mut g = game2();
    let p = put(&mut g, 0, "Team Pennant");
    let card = put(&mut g, 0, "Omenspeaker");
    let c = hand(&mut g, 0, "History of Benalia");
    cast_with(&mut g, c, first);
    let knight = tokens(&g, 0, "Knight")[0];
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&card), "creature tokens only");
        pick(vec![obj(knight)])(g)
    });
    assert_eq!((g.power(knight), g.toughness(knight)), (3, 3));
    assert!(g.keywords(knight).has(Keywords::TRAMPLE));
    act(&mut g, Action::Activate(p, 1));
    run(&mut g, pick(vec![obj(card)]));
    assert_eq!(g.power(card), 2);
}

#[test]
fn every_lane_w5_ad_card_is_supported() {
    // Already supported: Gladecover Scout, Isamaru, Hound of Konda, Ajani's Sunstriker (keywords only).
    // Parked, one line per card:
    // Rohirrim Chargers: [needs:other] exert, and reveal until an Equipment that enters attached.
    // Witch-king, Sky Scourge: [needs:count] exile X where X is the attacking Wraiths' total power.
    // Arna Kennerüd, Skycaptain: [needs:counters][needs:copy] double each kind of counter; token copies of attachments.
    // Practical Research: [needs:other] "discard two unless you discard an instant or sorcery card" (only the creature version exists).
    // Starforged Sword: [needs:other][needs:multiplayer] gift on a permanent (an enters trigger "if the gift was promised").
    // Staunch Crewmate: [needs:other] no look-at-top pick for "an artifact or Pirate card".
    // Chalk Outline: [needs:other] no "creature cards leave your graveyard" trigger outside your turn (only Thran Vigil's).
    // Soul Enervation: [needs:other] no "creature cards leave your graveyard" trigger outside your turn (only Thran Vigil's).
    // Goblin Bangchuckers: [needs:other] the coin flip exists, but no "deals 2 damage to itself".
    // Narnam Renegade: [needs:keyword-trigger] revolt as an "enters with a counter" condition (enters_counters ignores W3cFRevolt).
    // Livaan, Cultist of Tiamat: [needs:count] no pump by the triggering spell's mana value.
    // Cavern Stomper: [needs:other] "can't be blocked by power 2 or less" exists only for a targeted creature, not the source.
    // Tranquilize: [needs:counters] three stun counters in one event (only TapAndStun's one at a time).
    // Jokulhaups: [needs:other] destroy artifacts, creatures and lands with no regeneration (only creatures have a no-regen sweep).
    // Builder's Blessing: [needs:other] no "untapped creatures you control" static scope.
    // Quag Vampires: [needs:counters] "enters with a +1/+1 counter for each time it was kicked" (only charge counters per kick).
    // Inner Demon: [needs:other] "all non-Demon creatures get -2/-2" (no pump-all excluding a subtype).
    // Dramatic Finale: [needs:other] "one or more nontoken creatures you control die", once each turn (only the batched trigger without the limit).
    // Turn Inside Out: [needs:other] no plain manifest dread effect (only Zimone's first-else-turn-up).
    // Arcbound Tracker: [needs:other] "a spell other than your first spell each turn" (only the second-spell trigger).
    // Frilled Deathspitter: [needs:other] "target opponent or planeswalker" (any planeswalker, opponents only) can't be one filter.
    // Tormentor's Helm: [needs:other] no "equipped creature becomes blocked" trigger.
    // Betrayal: [needs:other] no "enchanted creature becomes tapped" trigger.
    // Llanowar Druid: [needs:other] no "untap all Forests" effect.
    // Predator's Rapport: [needs:count] gain life equal to a creature's power plus toughness.
    // Lethal Sting: [needs:cost] additional cost "put a -1/-1 counter on a creature you control".
    // Return Triumphant: [needs:token=Young Hero Role (Aura Role: enchanted creature has "Whenever this creature attacks, if its toughness is 3 or less, put a +1/+1 counter on it.")] not grown.
    // Hedron Matrix: [needs:count] equipped creature gets +X/+X for its own mana value.
    // Grand Melee: [needs:other] all creatures must attack and block each combat if able.
    // King Harald's Revenge: [needs:count][needs:other] +1/+1 for each creature you control on a target, and "must be blocked if able".
    // Corpse Explosion: [needs:cost] exile a creature card from your graveyard as a cost, damage by its power.
    // Ratchet, Field Medic // Ratchet, Rescue Racer: [needs:other] More Than Meets the Eye, convert, living metal.
    // Well of Knowledge: [needs:multiplayer] any player may activate it during their own draw step.
    // Aven Heartstabber: [needs:count] five or more mana values among cards in your graveyard.
    // Mine Worker: [needs:branch] gain 3 instead if you control creatures named Power Plant Worker and Tower Worker.
    // Tower Worker: [needs:branch] add {C}{C}{C} instead if you control creatures named Mine Worker and Power Plant Worker.
    // Gilt-Leaf Winnower: [needs:other] no "non-Elf creature whose power and toughness aren't equal" filter.
    // Howl of the Hunt: [needs:branch] "if enchanted creature is a Wolf or Werewolf, untap that creature".
    // Tuktuk Scrapper: [needs:count][needs:branch] damage equal to the Allies you control if the artifact went to a graveyard.
    // Hurkyl, Master Wizard: [needs:count][needs:choice] card types among noncreature spells cast this turn, one pick per type.
    // Sensei Golden-Tail: [needs:counters][needs:other] training counter that grants bushido and the Samurai type.
    // Cytoplast Root-Kin: [needs:counters] move a +1/+1 counter from a target creature you control onto this one.
    // Near-Death Experience: [needs:branch] no "exactly 1 life" condition.
    // Trait Doctoring: [needs:other] text-changing effects, cipher.
    // Chancellor of Tales: [needs:copy] copy an Adventure spell you cast.
    // Shapeshifter: [needs:choice] choose a number 0-7 as it enters and each upkeep.
    // Death or Glory: [needs:choice] an opponent chooses between two piles.
    // Mavinda, Students' Advocate: [needs:zone-cast][needs:cost] cast from graveyard costing {8} more unless it targets your creature.
    // Pixie Guide: [needs:random] roll an extra die and ignore the lowest.
    // Goblin Snowman: [needs:other] prevent combat damage to and by it when it blocks; ping a creature it's blocking.
    // Recall: [needs:count] discard X, return that many cards.
    // Najal, the Storm Runner: [needs:other][needs:copy] sorceries at flash speed; delayed copy of the next instant or sorcery.
    // Rime Tender: [needs:other] no snow permanent filter.
    // Zurgo Bellstriker: [needs:other] "can't block creatures with power 2 or greater".
    // Sickening Shoal: [needs:cost] alternative cost: exile a black card with mana value X from your hand.
    // Glacial Revelation: [needs:other] no pick for "any number of snow permanent cards".
    // Contested Game Ball: [needs:multiplayer] the attacking player gains control of it; point counters.
    // Evil Eye of Urborg: [needs:other] non-Eye creatures you control can't attack; destroy each creature blocking it.
    // Rest for the Weary: [needs:branch] no "a land entered under your control this turn" condition.
    // Long Rest: [needs:count] X targets with different mana values; starting life if eight or more.
    // Moonstone Harbinger: [needs:other] "whenever you gain or lose life during your turn", once each turn.
    // Greatbow Doyen: [needs:other] Archer damage to a creature dealt again to its controller.
    // Promise of Tomorrow: [needs:other] exile your dying creatures, linked return when you control none.
    // Explosive Singularity: [needs:cost] tap any number of creatures to reduce the cost.
    // The Biblioplex: [needs:branch] activate only with exactly zero or seven cards in hand (one exact count only).
    // Gorging Vulture: [needs:count] gain 1 life for each creature card milled this way.
    // Tangle: [needs:other] attacking creatures don't untap during their controllers' next untap step.
    // Honor the God-Pharaoh: [needs:choice] amass Zombies (which Army).
    // Raff, Weatherlight Stalwart: [needs:cost][needs:choice] "you may tap two untapped creatures you control" on a cast trigger.
    // Donnie & April, Adorkable Duo: [needs:other] "target player returns an artifact, instant or sorcery card from their graveyard" (their choice).
    // Lich's Tomb: [needs:other] don't lose at 0 life; sacrifice a permanent per life lost.
    // You've Been Caught Stealing: [needs:other][needs:count] each creature blocks if able; Treasure per opponent dealt damage this turn.
    // Bushi Tenderfoot // Kenzo the Hardhearted: [needs:other] flip cards.
    // Ob Nixilis, the Adversary: [needs:copy][needs:cost] casualty X copy with loyalty X.
    // Kenessos, Priest of Thassa: [needs:other] scry replacement (one more), Kraken/Leviathan/Octopus/Serpent put onto the battlefield.
    // Tunnel Ignus: [needs:other] second land entering under an opponent's control this turn.
    // Savage Swipe: [needs:branch] +2/+2 only if its power is 2, then fight.
    // Citadel of Pain: [needs:count] damage equal to the untapped lands the active player controls.
    // Compost: [needs:other] no "a black card is put into an opponent's graveyard from anywhere" trigger.
    // Farsight Mask: [needs:other] only the "you or a permanent you control" opponent-source damage trigger exists; "if untapped".
    // Slitherhead: [needs:zone-cast][needs:count] scavenge (counters equal to this card's power, from the graveyard).
    // Sphinx of Clear Skies: [needs:choice][needs:count] domain reveal, an opponent separates into piles.
    // Fumble: [needs:other] gain control of the Auras and Equipment and reattach them.
    // Nick Fury, Spymaster: [needs:other] put a creature from hand tapped and attacking with indestructible.
    // Rampaging Raptor: [needs:other] combat damage to an opponent redirected to their planeswalker or battle.
    // Jace, the Living Guildpact: [needs:other] look at the top two, one into the graveyard (no LookTo graveyard).
    // Start Your Engines: [needs:other] Vehicles become artifact creatures until end of turn.
    // Anointed Peacekeeper: [needs:choice] look at an opponent's hand and choose a card name.
    // Concerted Defense: [needs:count] party size.
    // Howlpack Piper // Wildsong Howler: [needs:other] daybound/nightbound, put a creature from hand and untap if a Wolf.
    // Neera, Wild Mage: [needs:zone-cast] put the spell on the bottom and cast a revealed card free.
    // Stoic Angel: [needs:other] players can't untap more than one creature (only the nonbasic land version).
    // Emerald Dragon // Dissonant Wave: [needs:other] counter an ability only "from a noncreature source".
    for name in bolt_cards::scripts::W5_AD_SCRIPTED {
        supported(name);
    }
}
