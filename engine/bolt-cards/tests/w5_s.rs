//! Cards push 5, lane S: the cards scripted in src/scripts/w5_s.rs. Helpers from handoff/push4/test_helpers.rs.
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
fn picks(g: &Game) -> Vec<ObjId> {
    let pick = |a| match a {
        Action::Pick(x) => Some(x),
        _ => None,
    };
    g.legal_actions().into_iter().filter_map(pick).collect()
}

/// The decision `f` recognizes is asked now; then there's something to answer, and only with actions
/// the bots' encoder knows (it doesn't know `TapForMana`; these are lane P's).
fn asked(g: &Game, f: impl Fn(&Decision) -> bool) -> bool {
    let yes = matches!(g.pending, Pending::Decide(_)) && g.decision.as_ref().is_some_and(f);
    if yes {
        let legal = g.legal_actions();
        assert!(!legal.is_empty(), "{:?}", g.decision);
        for a in legal {
            assert!(
                matches!(
                    a,
                    Action::Pick(_)
                        | Action::Mode(_)
                        | Action::Yes
                        | Action::No
                        | Action::Amount(_)
                        | Action::Target(_)
                ),
                "{a:?}"
            );
        }
    }
    yes
}

fn pass_until(g: &mut Game, f: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !f(g) {
        guard += 1;
        assert!(guard < 400, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

// ---- batch 1 ----

#[test]
fn auramancer_may_return_an_enchantment_card() {
    for answer in [Action::Yes, Action::No] {
        let mut g = game2();
        let study = graveyard(&mut g, 0, "Rhystic Study");
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        let theirs = graveyard(&mut g, 1, "Rhystic Study");
        let c = hand(&mut g, 0, "Auramancer");
        act(&mut g, Action::Cast(c));
        pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        assert_eq!(object_targets(&g), [study]);
        let _ = (bear, theirs);
        act(&mut g, Action::Target(obj(study)));
        run(&mut g, |g: &Game| {
            if g.legal_actions().contains(&answer) {
                answer
            } else {
                first(g)
            }
        });
        let want = if answer == Action::Yes {
            Zone::Hand
        } else {
            Zone::Graveyard
        };
        assert_eq!(zone(&g, study), want);
        assert_eq!(zone(&g, theirs), Zone::Graveyard);
    }
}

#[test]
fn bone_saw_gives_plus_one_power() {
    let mut g = game2();
    let saw = put(&mut g, 0, "Bone Saw");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(saw, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(g.obj(saw).attached_to.map(|a| a.0), Some(bear));
    assert_eq!(pt(&g, bear), (3, 2));
    assert_eq!(untapped_lands(&g, 0), 24);
}

#[test]
fn chainweb_aracnir_shoots_a_flier_and_escapes_bigger() {
    let mut g = game2();
    let bird = put(&mut g, 1, "Birds of Paradise");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Birds of Paradise");
    let c = hand(&mut g, 0, "Chainweb Aracnir");
    act(&mut g, Action::Cast(c));
    pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(object_targets(&g), [bird]);
    let _ = (bear, mine);
    settle(&mut g);
    assert_eq!(zone(&g, bird), Zone::Graveyard);
    assert!(g.keywords(c).has(Keywords::REACH));

    // Escaped: three counters, so 4 damage kills a 4/4 flier.
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = graveyard(&mut g, 0, "Chainweb Aracnir");
    let gy: Vec<ObjId> = (0..4).map(|_| graveyard(&mut g, 0, "Plains")).collect();
    act(&mut g, Action::CastAlternative(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        let t = Action::Target(obj(angel));
        if l.contains(&t) {
            t
        } else {
            l[0]
        }
    });
    assert!(gy.iter().all(|&x| zone(&g, x) == Zone::Exile));
    assert_eq!(pt(&g, c), (4, 5));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

#[test]
fn rabid_bite_hits_only_a_creature_you_dont_control() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Serra Angel");
    let other = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Rabid Bite");
    act(&mut g, Action::Cast(c));
    assert!(object_targets(&g).contains(&other));
    assert!(!object_targets(&g).contains(&theirs));
    act(&mut g, Action::Target(obj(mine)));
    assert_eq!(object_targets(&g), [theirs]);
    act(&mut g, Action::Target(obj(theirs)));
    settle(&mut g);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(zone(&g, mine), Zone::Battlefield);
    assert_eq!(g.obj(mine).damage, 0, "one-sided");
}

#[test]
fn goldmeadow_harrier_taps_a_creature() {
    let mut g = game2();
    let h = put(&mut g, 0, "Goldmeadow Harrier");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert!(g.obj(bear).tapped && g.obj(h).tapped);
    assert_eq!(untapped_lands(&g, 0), 24);
}

#[test]
fn twin_silk_spider_brings_a_green_reach_spider() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Twin-Silk Spider");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Spider");
    assert_eq!(t.len(), 1);
    assert_eq!(pt(&g, t[0]), (1, 2));
    assert!(g.keywords(t[0]).has(Keywords::REACH));
    assert_eq!(g.colors_of(t[0]), [false, false, false, false, true]);
}

#[test]
fn kindlespark_duo_pings_the_chosen_opponent_and_untaps() {
    let mut g = multi(4);
    let duo = put(&mut g, 0, "Kindlespark Duo");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let before = life(&g);
    act(&mut g, Action::Activate(duo, 0));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Target(Target::Player(0))), "an opponent");
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    let after = life(&g);
    assert_eq!(after, [before[0], before[1], before[2] - 1, before[3]]);
    assert!(g.obj(duo).tapped);
    let growth = hand(&mut g, 0, "Giant Growth");
    cast_with(&mut g, growth, pick(vec![obj(bear)]));
    assert!(!g.obj(duo).tapped, "untapped by a noncreature spell");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(duo, 0));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    cast_with(&mut g, bears, first);
    assert!(g.obj(duo).tapped, "not by a creature spell");
}

#[test]
fn fatestitcher_may_tap_or_untap_and_unearths() {
    for answer in [Action::Yes, Action::No] {
        let mut g = game2();
        let f = put(&mut g, 0, "Fatestitcher");
        let bear = put(&mut g, 1, "Grizzly Bears");
        act(&mut g, Action::Activate(f, 0));
        assert!(!object_targets(&g).contains(&f), "another");
        act(&mut g, Action::Target(obj(bear)));
        run(&mut g, |g: &Game| {
            if g.legal_actions().contains(&answer) {
                answer
            } else {
                first(g)
            }
        });
        assert_eq!(g.obj(bear).tapped, answer == Action::Yes);
    }
    // Untaps a tapped one.
    let mut g = game2();
    let f = put(&mut g, 0, "Fatestitcher");
    let land = g.permanents(0).find(|&x| g.types_of(x).land).unwrap();
    g.objects[land.0 as usize].tapped = true;
    act(&mut g, Action::Activate(f, 0));
    act(&mut g, Action::Target(obj(land)));
    run(&mut g, yes_or_first);
    assert!(!g.obj(land).tapped);
    // Unearth {U}.
    let mut g = game2();
    let f = graveyard(&mut g, 0, "Fatestitcher");
    act(&mut g, Action::Activate(f, 1));
    settle(&mut g);
    assert_eq!(zone(&g, f), Zone::Battlefield);
    assert!(g.keywords(f).has(Keywords::HASTE));
    advance(&mut g, |g| g.active == 1);
    assert_eq!(zone(&g, f), Zone::Exile);
}

#[test]
fn lifelink_aura_grants_lifelink() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Lifelink");
    cast_with(&mut g, a, pick(vec![obj(bear)]));
    assert_eq!(g.obj(a).attached_to.map(|x| x.0), Some(bear));
    assert!(g.keywords(bear).has(Keywords::LIFELINK));
}

#[test]
fn titans_strength_pumps_and_scries() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Titan's Strength");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(bear)));
    let mut scried = false;
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::Decide(_)) {
            scried = true;
        }
        first(g)
    });
    assert!(scried, "scry 1 asks");
    assert_eq!(pt(&g, bear), (5, 3));
}

#[test]
fn brood_weaver_leaves_a_spider() {
    let mut g = game2();
    let w = put(&mut g, 0, "Brood Weaver");
    murder(&mut g, w, first);
    let t = tokens(&g, 0, "Spider");
    assert_eq!(t.len(), 1);
    assert_eq!(pt(&g, t[0]), (1, 2));
    assert!(g.keywords(t[0]).has(Keywords::REACH));
}

#[test]
fn brute_force_gives_plus_three() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Brute Force");
    cast_with(&mut g, c, pick(vec![obj(bear)]));
    assert_eq!(pt(&g, bear), (5, 5));
}

// ---- batch 2 ----

#[test]
fn candy_trail_scries_then_cashes_in() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Candy Trail");
    act(&mut g, Action::Cast(c));
    let mut asked_scry = false;
    run(&mut g, |g: &Game| {
        asked_scry |= matches!(g.pending, Pending::Decide(_));
        first(g)
    });
    assert!(asked_scry);
    let (l, h) = (g.players[0].life, g.players[0].hand.len());
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((g.players[0].life, g.players[0].hand.len()), (l + 3, h + 1));
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn cathedral_of_war_enters_tapped_and_exalts_a_lone_attacker() {
    let mut g = game2();
    let land = hand(&mut g, 0, "Cathedral of War");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert!(g.obj(land).tapped);
    assert!(g.def_of(land).mana.as_ref().is_some_and(|m| m.colorless));
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[bear], 1, first);
    assert_eq!(pt(&g, bear), (3, 3));
}

#[test]
fn cathedral_of_war_skips_a_pair_of_attackers() {
    let mut g = game2();
    put(&mut g, 0, "Cathedral of War");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[a, b], 1, first);
    assert_eq!((pt(&g, a), pt(&g, b)), ((2, 2), (2, 2)));
}

#[test]
fn accorders_and_cathars_shields_give_toughness_and_vigilance() {
    for name in ["Accorder's Shield", "Cathar's Shield"] {
        let mut g = game2();
        let s = put(&mut g, 0, name);
        let bear = put(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Activate(s, 0));
        run(&mut g, pick(vec![obj(bear)]));
        assert_eq!(pt(&g, bear), (2, 5), "{name}");
        assert!(g.keywords(bear).has(Keywords::VIGILANCE));
        assert_eq!(untapped_lands(&g, 0), 22, "{name}: equip {{3}}");
    }
}

#[test]
fn infuriate_gives_plus_three_plus_two() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Infuriate");
    cast_with(&mut g, c, pick(vec![obj(bear)]));
    assert_eq!(pt(&g, bear), (5, 4));
}

#[test]
fn avian_changeling_is_every_creature_type_and_flies() {
    let mut g = game2();
    let c = put(&mut g, 0, "Avian Changeling");
    assert!(g.has_subtype(c, "Kithkin") && g.has_subtype(c, "Sliver"));
    assert!(g.keywords(c).has(Keywords::FLYING));
    // So Wizened Cenn pumps it.
    put(&mut g, 0, "Wizened Cenn");
    assert_eq!(pt(&g, c), (3, 3));
}

#[test]
fn wizened_cenn_pumps_your_other_kithkin_only() {
    let mut g = game2();
    let cenn = put(&mut g, 0, "Wizened Cenn");
    let k = put(&mut g, 0, "Goldmeadow Harrier");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Goldmeadow Harrier");
    assert_eq!(
        (pt(&g, cenn), pt(&g, k), pt(&g, bear), pt(&g, theirs)),
        ((2, 2), (2, 2), (2, 2), (1, 1))
    );
}

#[test]
fn predatory_sliver_pumps_itself_and_your_slivers() {
    let mut g = game2();
    let p = put(&mut g, 0, "Predatory Sliver");
    let m = put(&mut g, 0, "Muscle Sliver");
    let theirs = put(&mut g, 1, "Predatory Sliver");
    let bear = put(&mut g, 0, "Grizzly Bears");
    // Predatory: +1/+1 to its controller's Slivers; Muscle: +1/+1 to every Sliver.
    assert_eq!(pt(&g, p), (3, 3));
    assert_eq!(pt(&g, m), (3, 3));
    assert_eq!(pt(&g, theirs), (3, 3), "its own and Muscle Sliver's");
    assert_eq!(pt(&g, bear), (2, 2));
}

#[test]
fn ironwrights_cleansing_exiles_an_artifact_or_enchantment() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Ironwright's Cleansing");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&bear));
    act(&mut g, Action::Target(obj(ring)));
    settle(&mut g);
    assert_eq!(zone(&g, ring), Zone::Exile);
}

#[test]
fn tempest_angler_grows_on_noncreature_spells() {
    let mut g = game2();
    let a = put(&mut g, 0, "Tempest Angler");
    let c = hand(&mut g, 0, "Infuriate");
    cast_with(&mut g, c, pick(vec![obj(a)]));
    assert_eq!(g.obj(a).counters, 1);
}

#[test]
fn golden_egg_draws_and_sacrifices_for_life() {
    let mut g = game2();
    let h = g.players[0].hand.len();
    let e = hand(&mut g, 0, "Golden Egg");
    cast_with(&mut g, e, first);
    assert_eq!(g.players[0].hand.len(), h + 1);
    let l = g.players[0].life;
    act(&mut g, Action::Activate(e, 1));
    settle(&mut g);
    assert_eq!(g.players[0].life, l + 3);
    assert_eq!(zone(&g, e), Zone::Graveyard);
}

#[test]
fn recumbent_bliss_locks_a_creature_and_offers_life() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears"); // so seat 1 has an attack step
    let a = hand(&mut g, 0, "Recumbent Bliss");
    cast_with(&mut g, a, pick(vec![obj(bear)]));
    assert_eq!(g.obj(a).attached_to.map(|x| x.0), Some(bear));
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    assert!(!g.legal_actions().contains(&Action::Attack(bear)));
    let l = g.players[0].life;
    advance(&mut g, |g| g.turn == 5 && matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::Yes);
    assert_eq!(g.players[0].life, l + 1);
}

// ---- batch 3 ----

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

#[test]
fn ballynock_trapper_taps_and_may_untap_on_a_white_spell() {
    for answer in [Action::Yes, Action::No] {
        let mut g = game2();
        let t = put(&mut g, 0, "Ballynock Trapper");
        let bear = put(&mut g, 1, "Grizzly Bears");
        act(&mut g, Action::Activate(t, 0));
        run(&mut g, pick(vec![obj(bear)]));
        assert!(g.obj(bear).tapped && g.obj(t).tapped);
        let red = hand(&mut g, 0, "Brute Force");
        cast_with(&mut g, red, pick(vec![obj(t)]));
        assert!(g.obj(t).tapped, "not a white spell");
        let white = hand(&mut g, 0, "Glorious Charge");
        cast_with(
            &mut g,
            white,
            |g: &Game| if can(g, answer) { answer } else { first(g) },
        );
        assert_eq!(g.obj(t).tapped, answer == Action::No);
    }
}

#[test]
fn spidersilk_net_gives_toughness_and_reach() {
    let mut g = game2();
    let n = put(&mut g, 0, "Spidersilk Net");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(n, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(pt(&g, bear), (2, 4));
    assert!(g.keywords(bear).has(Keywords::REACH));
    assert_eq!(untapped_lands(&g, 0), 23);
}

#[test]
fn scouring_sands_and_blazing_volley_hit_only_opponents_creatures() {
    for name in ["Scouring Sands", "Blazing Volley"] {
        let mut g = multi(4);
        let mine = put(&mut g, 0, "Llanowar Elves");
        let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Llanowar Elves")).collect();
        let before = life(&g);
        let c = hand(&mut g, 0, name);
        let mut decided = false;
        cast_with(&mut g, c, |g: &Game| {
            decided |= matches!(g.pending, Pending::Decide(_));
            first(g)
        });
        assert_eq!(decided, name == "Scouring Sands", "{name}: scry 1");
        assert_eq!(zone(&g, mine), Zone::Battlefield, "{name}");
        assert!(theirs.iter().all(|&x| zone(&g, x) == Zone::Graveyard), "{name}");
        assert_eq!(life(&g), before, "{name}: no player");
    }
}

#[test]
fn kite_shield_gives_plus_zero_plus_three() {
    let mut g = game2();
    let s = put(&mut g, 0, "Kite Shield");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(pt(&g, bear), (2, 5));
    assert_eq!(untapped_lands(&g, 0), 22);
}

#[test]
fn inspired_and_glorious_charge_pump_your_team() {
    for (name, want) in [("Inspired Charge", (4, 3)), ("Glorious Charge", (3, 3))] {
        let mut g = game2();
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, first);
        assert_eq!(
            (pt(&g, a), pt(&g, b), pt(&g, theirs)),
            (want, want, (2, 2)),
            "{name}"
        );
    }
}

#[test]
fn spear_spewer_pings_every_player() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Spear Spewer");
    let before = life(&g);
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    let after = life(&g);
    assert!((0..4).all(|p| after[p] == before[p] - 1));
    assert!(g.keywords(s).has(Keywords::DEFENDER));
}

#[test]
fn hithlain_knots_taps_scries_and_draws() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Hithlain Knots");
    let h = g.players[0].hand.len();
    cast_with(&mut g, c, pick(vec![obj(bear)]));
    assert!(g.obj(bear).tapped);
    assert_eq!(g.players[0].hand.len(), h, "cast one, drew one");
}

#[test]
fn playful_shove_pings_any_target_and_draws() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Playful Shove");
    let h = g.players[0].hand.len();
    let before = life(&g);
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(life(&g)[2], before[2] - 1);
    assert_eq!(g.players[0].hand.len(), h);
    let elf = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Playful Shove");
    cast_with(&mut g, c, pick(vec![obj(elf)]));
    assert_eq!(zone(&g, elf), Zone::Graveyard);
}

#[test]
fn spellgyre_counters_or_surveils_and_draws() {
    let mut g = game2();
    let h = g.players[0].hand.len();
    let c = hand(&mut g, 0, "Spellgyre");
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), h + 2);
    // Counter: player 1's Lightning Bolt at player 0.
    let mut g = game2();
    let gyre = hand(&mut g, 0, "Spellgyre");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::CastModal(gyre, 0));
    act(&mut g, Action::Target(obj(bolt)));
    settle(&mut g);
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
    assert_eq!(g.players[1].life, 40);
}

#[test]
fn hotshot_mechanic_crews_as_power_four() {
    let mut g = game2();
    let v = put(&mut g, 0, "Clamorous Ironclad");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::ActivateWith(v, 0, bear)), "power 2 can't crew 3");
    let m = put(&mut g, 0, "Hotshot Mechanic");
    assert!(can(&g, Action::ActivateWith(v, 0, m)));
    act(&mut g, Action::ActivateWith(v, 0, m));
    settle(&mut g);
    assert!(g.types_of(v).creature && g.obj(m).tapped);
}

#[test]
fn consulate_dreadnought_crews_six() {
    let mut g = game2();
    let v = put(&mut g, 0, "Consulate Dreadnought");
    let angel = put(&mut g, 0, "Serra Angel");
    assert!(
        !can(&g, Action::ActivateWith(v, 0, angel)),
        "power 4 can't crew 6"
    );
    let big = put(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::ActivateWith(v, 0, big));
    settle(&mut g);
    assert!(g.types_of(v).creature);
    assert_eq!(pt(&g, v), (7, 11));
}

#[test]
fn souls_grace_gains_life_equal_to_power() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Soul's Grace");
    cast_with(&mut g, c, pick(vec![obj(angel)]));
    assert_eq!(g.players[0].life, 44);
}

// ---- batch 4 ----

/// Equips `e` (ability 0) to `c`.
fn equip_to(g: &mut Game, e: ObjId, c: ObjId) {
    act(g, Action::Activate(e, 0));
    run(g, pick(vec![obj(c)]));
    assert_eq!(g.obj(e).attached_to.map(|a| a.0), Some(c));
}

#[test]
fn slagwurm_armor_gives_plus_zero_plus_six() {
    let mut g = game2();
    let e = put(&mut g, 0, "Slagwurm Armor");
    let bear = put(&mut g, 0, "Grizzly Bears");
    equip_to(&mut g, e, bear);
    assert_eq!(pt(&g, bear), (2, 8));
    assert_eq!(untapped_lands(&g, 0), 22);
}

#[test]
fn chariot_of_victory_gives_first_strike_trample_and_haste() {
    let mut g = game2();
    let e = put(&mut g, 0, "Chariot of Victory");
    let bear = put(&mut g, 0, "Grizzly Bears");
    equip_to(&mut g, e, bear);
    let k = g.keywords(bear);
    assert!(k.has(Keywords::FIRST_STRIKE) && k.has(Keywords::TRAMPLE) && k.has(Keywords::HASTE));
    assert_eq!(pt(&g, bear), (2, 2));
}

#[test]
fn cloak_of_mists_makes_it_unblockable() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Cloak of Mists");
    cast_with(&mut g, a, pick(vec![obj(bear)]));
    assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
}

#[test]
fn heart_sliver_hastes_every_sliver() {
    let mut g = game2();
    let h = put(&mut g, 0, "Heart Sliver");
    let theirs = put(&mut g, 1, "Muscle Sliver");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(h).has(Keywords::HASTE) && g.keywords(theirs).has(Keywords::HASTE));
    assert!(!g.keywords(bear).has(Keywords::HASTE));
}

#[test]
fn lilianas_specter_makes_each_opponent_discard() {
    let mut g = multi(4);
    for p in 0..4 {
        hand(&mut g, p, "Plains");
    }
    let before: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    let c = hand(&mut g, 0, "Liliana's Specter");
    cast_with(&mut g, c, first);
    let after: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    assert_eq!(after, [before[0], before[1] - 1, before[2] - 1, before[3] - 1]);
}

#[test]
fn novice_inspector_investigates() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Novice Inspector");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn delirium_skeins_makes_every_player_discard_three() {
    let mut g = multi(4);
    for p in 0..4 {
        for _ in 0..4 {
            hand(&mut g, p, "Plains");
        }
    }
    let before: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    let c = hand(&mut g, 0, "Delirium Skeins");
    cast_with(&mut g, c, first);
    let after: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    assert_eq!(after, before.iter().map(|n| n - 3).collect::<Vec<_>>());
}

#[test]
fn battlefly_swarm_gains_deathtouch() {
    let mut g = game2();
    let s = put(&mut g, 0, "Battlefly Swarm");
    assert!(!g.keywords(s).has(Keywords::DEATHTOUCH));
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert!(g.keywords(s).has(Keywords::DEATHTOUCH));
}

#[test]
fn blood_mist_gives_double_strike_at_your_combat() {
    let mut g = game2();
    put(&mut g, 0, "Blood Mist");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert!(!object_targets(&g).contains(&theirs));
    act(&mut g, Action::Target(obj(bear)));
    advance(&mut g, |g| {
        g.items.is_empty() && matches!(g.pending, Pending::DeclareAttackers(_))
    });
    assert!(g.keywords(bear).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn forced_adaptation_grows_the_creature_each_upkeep() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let a = hand(&mut g, 0, "Forced Adaptation");
    cast_with(&mut g, a, pick(vec![obj(bear)]));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(bear).counters, 0, "your upkeep only");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(bear).counters, 1);
}

#[test]
fn armory_of_iroas_counts_up_on_attack() {
    let mut g = game2();
    let e = put(&mut g, 0, "Armory of Iroas");
    let bear = put(&mut g, 0, "Grizzly Bears");
    equip_to(&mut g, e, bear);
    attack_with(&mut g, &[bear], 1, first);
    assert_eq!(g.obj(bear).counters, 1);
}

#[test]
fn spider_umbra_pumps_gives_reach_and_saves_it() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Spider Umbra");
    cast_with(&mut g, a, pick(vec![obj(bear)]));
    assert_eq!(pt(&g, bear), (3, 3));
    assert!(g.keywords(bear).has(Keywords::REACH));
    murder(&mut g, bear, first);
    assert_eq!(
        (zone(&g, bear), zone(&g, a)),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn run_amok_pumps_only_an_attacker() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let idle = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Run Amok");
    attack_with(&mut g, &[bear], 1, first);
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), [bear]);
    let _ = idle;
    act(&mut g, Action::Target(obj(bear)));
    settle(&mut g);
    assert_eq!(pt(&g, bear), (5, 5));
    assert!(g.keywords(bear).has(Keywords::TRAMPLE));
}

#[test]
fn might_of_the_masses_and_get_a_leg_up_count_your_creatures() {
    for name in ["Might of the Masses", "Get a Leg Up"] {
        let mut g = game2();
        let bear = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, pick(vec![obj(bear)]));
        assert_eq!(pt(&g, bear), (4, 4), "{name}");
        assert_eq!(g.keywords(bear).has(Keywords::REACH), name == "Get a Leg Up");
    }
}

#[test]
fn flayer_husk_comes_with_a_germ() {
    let mut g = game2();
    let e = hand(&mut g, 0, "Flayer Husk");
    cast_with(&mut g, e, first);
    let germ = tokens(&g, 0, "Phyrexian Germ");
    assert_eq!(germ.len(), 1);
    assert_eq!(g.obj(e).attached_to.map(|a| a.0), Some(germ[0]));
    assert_eq!(pt(&g, germ[0]), (1, 1));
}

// ---- batch 5 ----

#[test]
fn kithkin_spellduster_destroys_an_enchantment_and_persists() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kithkin Spellduster");
    let study = put(&mut g, 1, "Rhystic Study");
    act(&mut g, Action::Activate(k, 0));
    run(&mut g, pick(vec![obj(study)]));
    assert_eq!(zone(&g, study), Zone::Graveyard);
    assert_eq!(zone(&g, k), Zone::Battlefield, "persist");
    assert_eq!(pt(&g, k), (1, 2));
}

#[test]
fn mirkwood_spider_gives_a_legend_deathtouch() {
    let mut g = game2();
    let s = put(&mut g, 0, "Mirkwood Spider");
    let thalia = put(&mut g, 0, "Thalia, Guardian of Thraben");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Sram, Senior Edificer");
    let mut offered = vec![];
    attack_with(&mut g, &[s], 1, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = object_targets(g);
        }
        first(g)
    });
    assert_eq!(offered, [thalia]);
    let _ = (bear, theirs);
    assert!(g.keywords(thalia).has(Keywords::DEATHTOUCH));
}

#[test]
fn gnawing_vermin_mills_the_chosen_player_and_shrinks_on_death() {
    let mut g = multi(4);
    for p in 0..4 {
        for _ in 0..3 {
            g.add_card(p, cid("Plains"), Zone::Library);
        }
    }
    let gy: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    let v = hand(&mut g, 0, "Gnawing Vermin");
    act(&mut g, Action::Cast(v));
    run(&mut g, pick(vec![Target::Player(2)]));
    let now: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    assert_eq!(now, [gy[0], gy[1], gy[2] + 2, gy[3]]);
    let mine = put(&mut g, 0, "Llanowar Elves");
    let elf = put(&mut g, 3, "Llanowar Elves");
    let mut offered = vec![];
    murder(&mut g, v, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = object_targets(g);
        }
        pick(vec![obj(elf)])(g)
    });
    assert!(!offered.contains(&mine));
    assert_eq!(zone(&g, elf), Zone::Graveyard);
}

#[test]
fn eroded_canyon_enters_tapped_and_pings_an_opponent() {
    let mut g = multi(4);
    let l = hand(&mut g, 0, "Eroded Canyon");
    let before = life(&g);
    act(&mut g, Action::PlayLand(l));
    run(&mut g, |g: &Game| {
        assert!(!g.legal_actions().contains(&Action::Target(Target::Player(0))));
        pick(vec![Target::Player(2)])(g)
    });
    assert!(g.obj(l).tapped);
    assert_eq!(life(&g), [before[0], before[1], before[2] - 1, before[3]]);
}

#[test]
fn the_fair_basilica_enters_tapped_and_cycles_itself() {
    let mut g = game2();
    let l = hand(&mut g, 0, "The Fair Basilica");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    g.objects[l.0 as usize].tapped = false;
    let h = g.players[0].hand.len();
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!((zone(&g, l), g.players[0].hand.len()), (Zone::Graveyard, h + 1));
}

#[test]
fn reckless_lackey_draws_and_makes_a_treasure() {
    let mut g = game2();
    let l = put(&mut g, 0, "Reckless Lackey");
    let h = g.players[0].hand.len();
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), h + 1);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert_eq!(zone(&g, l), Zone::Graveyard);
}

#[test]
fn herbal_poultice_regenerates() {
    let mut g = game2();
    let p = put(&mut g, 0, "Herbal Poultice");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(zone(&g, p), Zone::Graveyard);
    murder(&mut g, bear, first);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert!(g.obj(bear).tapped);
}

#[test]
fn prying_blade_makes_treasure_on_combat_damage() {
    let mut g = game2();
    let e = put(&mut g, 0, "Prying Blade");
    let bear = put(&mut g, 0, "Grizzly Bears");
    equip_to(&mut g, e, bear);
    assert_eq!(pt(&g, bear), (3, 2));
    attack_with(&mut g, &[bear], 1, first);
    finish_combat(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn cliffhaven_kitesail_attaches_on_entering() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let e = hand(&mut g, 0, "Cliffhaven Kitesail");
    act(&mut g, Action::Cast(e));
    pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(object_targets(&g), [bear]);
    let _ = theirs;
    settle(&mut g);
    assert_eq!(g.obj(e).attached_to.map(|a| a.0), Some(bear));
    assert!(g.keywords(bear).has(Keywords::FLYING));
}

#[test]
fn thought_collapse_counters_and_mills_its_controller() {
    let mut g = multi(4);
    for _ in 0..5 {
        g.add_card(2, cid("Plains"), Zone::Library);
    }
    turn_of(&mut g, 5, 2);
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(0)));
    let gy: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    // Seat 2 passes; seats 3 and 0 get priority in turn.
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    let c = hand(&mut g, 0, "Thought Collapse");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(bolt)));
    settle(&mut g);
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
    assert_eq!(g.players[0].life, 40);
    let now: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    assert_eq!(
        now,
        [gy[0] + 1, gy[1], gy[2] + 4, gy[3]],
        "seat 2 milled three, plus the Bolt"
    );
}

#[test]
fn dawnbringer_cleric_picks_one_of_three() {
    // Mode 0: life.
    let mut g = game2();
    let c = hand(&mut g, 0, "Dawnbringer Cleric");
    cast_with(&mut g, c, |g: &Game| {
        if can(g, Action::Mode(0)) {
            Action::Mode(0)
        } else {
            first(g)
        }
    });
    assert_eq!(g.players[0].life, 42);
    // Mode 1: an enchantment.
    let mut g = game2();
    let study = put(&mut g, 1, "Rhystic Study");
    let c = hand(&mut g, 0, "Dawnbringer Cleric");
    cast_with(&mut g, c, |g: &Game| {
        if can(g, Action::Mode(1)) {
            Action::Mode(1)
        } else {
            pick(vec![obj(study)])(g)
        }
    });
    assert_eq!(zone(&g, study), Zone::Graveyard);
    // Mode 2: a card from any graveyard.
    let mut g = game2();
    let dead = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Dawnbringer Cleric");
    cast_with(&mut g, c, |g: &Game| {
        if can(g, Action::Mode(2)) {
            Action::Mode(2)
        } else {
            pick(vec![obj(dead)])(g)
        }
    });
    assert_eq!(zone(&g, dead), Zone::Exile);
}

#[test]
fn pollenbright_druid_counters_or_proliferates() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Pollenbright Druid");
    cast_with(&mut g, c, |g: &Game| {
        if can(g, Action::Mode(0)) {
            Action::Mode(0)
        } else {
            pick(vec![obj(bear)])(g)
        }
    });
    assert_eq!(g.obj(bear).counters, 1);
    let c = hand(&mut g, 0, "Pollenbright Druid");
    cast_with(&mut g, c, |g: &Game| {
        if can(g, Action::Mode(1)) {
            Action::Mode(1)
        } else if can(g, Action::Pick(bear)) {
            Action::Pick(bear)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(bear).counters, 2);
}

// ---- batch 6 ----

/// Attacks seat 1 with `a` unblocked and stops after blockers, with priority.
fn unblocked(g: &mut Game, a: ObjId) {
    attack_with(g, &[a], 1, first);
    advance(g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)
    });
}

#[test]
fn nezumi_prowler_ninjas_in_and_grants_deathtouch_and_lifelink() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let n = hand(&mut g, 0, "Nezumi Prowler");
    unblocked(&mut g, bear);
    act(&mut g, Action::ActivateWith(n, 0, bear));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bear)) {
            Action::Pick(bear)
        } else if l.contains(&Action::Target(obj(n))) {
            Action::Target(obj(n))
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, bear), Zone::Hand);
    assert_eq!(zone(&g, n), Zone::Battlefield);
    let k = g.keywords(n);
    assert!(k.has(Keywords::DEATHTOUCH) && k.has(Keywords::LIFELINK));
}

#[test]
fn mukotai_ambusher_ninjas_in() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Mukotai Ambusher");
    unblocked(&mut g, bear);
    act(&mut g, Action::ActivateWith(m, 0, bear));
    run(&mut g, |g: &Game| {
        if can(g, Action::Pick(bear)) {
            Action::Pick(bear)
        } else {
            first(g)
        }
    });
    assert_eq!((zone(&g, bear), zone(&g, m)), (Zone::Hand, Zone::Battlefield));
    assert!(g.keywords(m).has(Keywords::LIFELINK));
}

#[test]
fn cloudfin_raptor_evolves_on_a_bigger_creature() {
    let mut g = game2();
    let r = put(&mut g, 0, "Cloudfin Raptor");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, first);
    assert_eq!(g.obj(r).counters, 1);
}

#[test]
fn rankles_prank_hits_every_player_with_the_chosen_modes() {
    let mut g = multi(4);
    for p in 0..4 {
        put(&mut g, p, "Grizzly Bears");
        put(&mut g, p, "Grizzly Bears");
        put(&mut g, p, "Grizzly Bears");
        hand(&mut g, p, "Plains");
        hand(&mut g, p, "Plains");
    }
    let hands: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    let c = hand(&mut g, 0, "Rankle's Prank");
    // Mode set 0b111 = 7 is index 6: all three.
    act(&mut g, Action::CastModal(c, 6));
    settle(&mut g);
    for p in 0..4 {
        assert_eq!(g.players[p].life, 36, "seat {p}");
        assert_eq!(g.players[p].hand.len(), hands[p] - 2, "seat {p}");
        assert_eq!(named(&g, p, "Grizzly Bears").len(), 1, "seat {p}");
    }
}

#[test]
fn kithkin_healer_prevents_one() {
    let mut g = game2();
    let h = put(&mut g, 0, "Kithkin Healer");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, pick(vec![obj(bear)]));
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![obj(bear)]));
    assert_eq!((zone(&g, bear), g.obj(bear).damage), (Zone::Battlefield, 1));
}

#[test]
fn shattering_spree_replicates() {
    let mut g = game2();
    let a = put(&mut g, 1, "Sol Ring");
    let b = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Shattering Spree");
    act(&mut g, Action::CastX(c, 1));
    act(&mut g, Action::Target(obj(a)));
    assert_eq!(untapped_lands(&g, 0), 23, "{{R}} and {{R}}");
    pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(obj(b)));
    settle(&mut g);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
}

#[test]
fn shenanigans_destroys_an_artifact_and_dredges() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Shenanigans");
    cast_with(&mut g, c, pick(vec![obj(ring)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(g.def_of(c).zones.lpg_dredge, 1);
}

#[test]
fn feat_of_resistance_counts_up_and_protects() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Feat of Resistance");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(bear)));
    run(&mut g, |g: &Game| {
        if can(g, Action::Mode(3)) {
            Action::Mode(3)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(bear).counters, 1);
    // Red: Shock can't target it.
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    assert!(!object_targets(&g).contains(&bear), "protection from red");
}

#[test]
fn fungal_rebirth_returns_a_card_and_makes_saprolings_after_a_death() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Fungal Rebirth");
    cast_with(&mut g, c, pick(vec![obj(ring)]));
    assert_eq!(zone(&g, ring), Zone::Hand);
    assert!(tokens(&g, 0, "Saproling").is_empty(), "nothing died");
    let bear = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, bear, first);
    let ring2 = graveyard(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Fungal Rebirth");
    cast_with(&mut g, c, pick(vec![obj(ring2)]));
    assert_eq!(zone(&g, ring2), Zone::Hand);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 2);
}

#[test]
fn surge_of_thoughtweft_draws_with_a_kithkin() {
    for kithkin in [false, true] {
        let mut g = game2();
        let bear = put(&mut g, 0, "Grizzly Bears");
        if kithkin {
            put(&mut g, 0, "Goldmeadow Harrier");
        }
        let c = hand(&mut g, 0, "Surge of Thoughtweft");
        let h = g.players[0].hand.len();
        cast_with(&mut g, c, first);
        assert_eq!(pt(&g, bear), (3, 3));
        assert_eq!(g.players[0].hand.len(), h - 1 + kithkin as usize);
    }
}

#[test]
fn reinforce_from_the_hand() {
    for (name, n) in [("Burrenton Bombardier", 2), ("Mosquito Guard", 1)] {
        let mut g = game2();
        let bear = put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, name);
        act(&mut g, Action::Activate(c, 0));
        run(&mut g, pick(vec![obj(bear)]));
        assert_eq!(
            (g.obj(bear).counters, zone(&g, c)),
            (n, Zone::Graveyard),
            "{name}"
        );
    }
}

#[test]
fn landbind_ritual_gains_two_per_plains() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Landbind Ritual");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].life, 50, "five Plains");
}

#[test]
fn kithkin_rabble_counts_white_permanents() {
    let mut g = game2();
    let r = put(&mut g, 0, "Kithkin Rabble");
    put(&mut g, 1, "Goldmeadow Harrier");
    // Itself; the lands are colorless.
    assert_eq!(pt(&g, r), (1, 1));
    put(&mut g, 0, "Goldmeadow Harrier");
    put(&mut g, 0, "Grizzly Bears");
    assert_eq!(pt(&g, r), (2, 2));
}

#[test]
fn cenns_heir_grows_per_other_attacking_kithkin() {
    let mut g = game2();
    let h = put(&mut g, 0, "Cenn's Heir");
    let k = put(&mut g, 0, "Goldmeadow Harrier");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[h, k, bear], 1, first);
    assert_eq!(pt(&g, h), (2, 2));
}

#[test]
fn sliver_legion_counts_every_other_sliver() {
    let mut g = game2();
    let l = put(&mut g, 0, "Sliver Legion");
    assert_eq!(pt(&g, l), (7, 7));
    let theirs = put(&mut g, 1, "Heart Sliver");
    put(&mut g, 0, "Heart Sliver");
    assert_eq!(pt(&g, l), (9, 9));
    assert_eq!(pt(&g, theirs), (3, 3));
}

#[test]
fn rise_from_the_tides_makes_tapped_zombies() {
    let mut g = game2();
    graveyard(&mut g, 0, "Shock");
    graveyard(&mut g, 0, "Landbind Ritual");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Shock");
    let c = hand(&mut g, 0, "Rise from the Tides");
    cast_with(&mut g, c, first);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 2);
    assert!(z.iter().all(|&x| g.obj(x).tapped && pt(&g, x) == (2, 2)));
}

// ---- batch 7 ----

#[test]
fn masters_rebuke_hits_a_creature_or_planeswalker_you_dont_control() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Master's Rebuke");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(mine)));
    assert_eq!(object_targets(&g), [theirs]);
    act(&mut g, Action::Target(obj(theirs)));
    settle(&mut g);
    assert_eq!((zone(&g, theirs), g.obj(mine).damage), (Zone::Graveyard, 0));
}

#[test]
fn daring_waverider_casts_a_spell_free_and_exiles_it() {
    let mut g = game2();
    let shock = graveyard(&mut g, 0, "Shock");
    let big = graveyard(&mut g, 0, "Rise from the Tides");
    let w = hand(&mut g, 0, "Daring Waverider");
    act(&mut g, Action::Cast(w));
    pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(object_targets(&g), [shock], "mana value 4 or less");
    let _ = big;
    act(&mut g, Action::Target(obj(shock)));
    settle_until_free_cast(&mut g);
    act(&mut g, Action::Cast(shock));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].life, 38);
    assert_eq!(zone(&g, shock), Zone::Exile);
}

/// Resolves the stack until the free cast is offered.
fn settle_until_free_cast(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 200, "no free cast: {:?}", g.pending);
        let l = g.legal_actions();
        act(
            g,
            if l.contains(&Action::Yes) {
                Action::Yes
            } else {
                l[0]
            },
        );
    }
}

#[test]
fn alanias_pathmaker_exiles_the_top_card_to_play() {
    let mut g = game2();
    let top = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let p = hand(&mut g, 0, "Alania's Pathmaker");
    cast_with(&mut g, p, first);
    assert_eq!(zone(&g, top), Zone::Exile);
}

#[test]
fn confounding_riddle_digs_or_taxes() {
    let mut g = game2();
    for _ in 0..4 {
        g.add_card(0, cid("Plains"), Zone::Library);
    }
    let gy = g.players[0].graveyard.len();
    let h = g.players[0].hand.len();
    let c = hand(&mut g, 0, "Confounding Riddle");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, first);
    assert_eq!(g.players[0].hand.len(), h + 1);
    assert_eq!(
        g.players[0].graveyard.len(),
        gy + 3 + 1,
        "the other three and the Riddle"
    );
}

#[test]
fn sublime_archangel_exalts_once_per_creature() {
    let mut g = game2();
    put(&mut g, 0, "Sublime Archangel");
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[bear], 1, first);
    // Three instances of exalted: the Angel's and one on each Bear.
    assert_eq!(pt(&g, bear), (5, 5));
}

#[test]
fn order_of_the_golden_cricket_may_pay_for_flying() {
    for answer in [Action::Yes, Action::No] {
        let mut g = game2();
        let o = put(&mut g, 0, "Order of the Golden Cricket");
        attack_with(
            &mut g,
            &[o],
            1,
            |g: &Game| if can(g, answer) { answer } else { first(g) },
        );
        assert_eq!(g.keywords(o).has(Keywords::FLYING), answer == Action::Yes);
        assert_eq!(untapped_lands(&g, 0), if answer == Action::Yes { 24 } else { 25 });
    }
}

#[test]
fn sapphire_dragon_scries_on_attack_and_its_adventure_counters() {
    let mut g = game2();
    let d = put(&mut g, 0, "Sapphire Dragon // Psionic Pulse");
    let mut scried = false;
    attack_with(&mut g, &[d], 1, |g: &Game| {
        scried |= matches!(g.pending, Pending::Decide(_));
        first(g)
    });
    assert!(scried);
    // Psionic Pulse counters player 0's own Rhystic Study, then the Dragon waits in exile.
    let mut g = game2();
    let study = hand(&mut g, 0, "Rhystic Study");
    let card = hand(&mut g, 0, "Sapphire Dragon // Psionic Pulse");
    act(&mut g, Action::Cast(study));
    act(&mut g, Action::CastOmen(card));
    act(&mut g, Action::Target(obj(study)));
    settle(&mut g);
    assert_eq!(zone(&g, study), Zone::Graveyard);
    assert_eq!(zone(&g, card), Zone::Exile);
}

#[test]
fn hunters_bow_attaches_bites_and_gives_reach_and_ward() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let b = hand(&mut g, 0, "Hunter's Bow");
    cast_with(&mut g, b, pick(vec![obj(mine), obj(theirs)]));
    assert_eq!(g.obj(b).attached_to.map(|a| a.0), Some(mine));
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert!(g.keywords(mine).has(Keywords::REACH));
    assert_eq!(g.def_of(b).enchanted_ward, bolt_core::ManaCost::parse("{2}"));
    // With no creature to bite it still attaches.
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Hunter's Bow");
    cast_with(&mut g, b, pick(vec![obj(mine)]));
    assert_eq!(g.obj(b).attached_to.map(|a| a.0), Some(mine));
}

#[test]
fn vodalian_hexcatcher_pumps_merfolk_and_taxes_a_spell() {
    let mut g = game2();
    let h = put(&mut g, 0, "Vodalian Hexcatcher");
    assert_eq!(pt(&g, h), (1, 1), "other Merfolk");
    let study = hand(&mut g, 0, "Rhystic Study");
    act(&mut g, Action::Cast(study));
    act(&mut g, Action::ActivateWith(h, 0, h));
    act(&mut g, Action::Target(obj(study)));
    assert_eq!(zone(&g, h), Zone::Graveyard);
    run(&mut g, no_or_first);
    assert_eq!(zone(&g, study), Zone::Graveyard, "not paid");
}

#[test]
fn etalis_favor_discovers_and_pumps() {
    let mut g = game2();
    for _ in 0..3 {
        g.add_card(0, cid("Shock"), Zone::Library);
    }
    let bear = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Etali's Favor");
    cast_with(&mut g, a, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(bear))) {
            Action::Target(obj(bear))
        } else if l.contains(&Action::Target(Target::Player(1))) {
            Action::Target(Target::Player(1))
        } else {
            l[0]
        }
    });
    assert_eq!(pt(&g, bear), (3, 3));
    assert!(g.keywords(bear).has(Keywords::TRAMPLE));
}

#[test]
fn demonic_ruckus_pumps_and_draws_when_it_goes() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Demonic Ruckus");
    cast_with(&mut g, a, pick(vec![obj(bear)]));
    assert_eq!(pt(&g, bear), (3, 3));
    let k = g.keywords(bear);
    assert!(k.has(Keywords::MENACE) && k.has(Keywords::TRAMPLE));
    let h = g.players[0].hand.len();
    murder(&mut g, bear, first);
    assert_eq!(g.players[0].hand.len(), h + 1);
    let p = hand(&mut g, 0, "Demonic Ruckus");
    assert!(can(&g, Action::Activate(p, 0)), "plot from hand");
}

#[test]
fn eagle_vision_draws_three_and_has_freerunning() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Eagle Vision");
    let h = g.players[0].hand.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), h + 2);
    assert_eq!(
        g.def_of(c).mana_ext.freerunning,
        bolt_core::ManaCost::parse("{1}{U}")
    );
}

// ---- batch 8 ----

#[test]
fn arrest_stops_attacks_and_activations() {
    let mut g = game2();
    let h = put(&mut g, 1, "Goldmeadow Harrier");
    put(&mut g, 1, "Grizzly Bears"); // so seat 1 has an attack step
    let a = hand(&mut g, 0, "Arrest");
    cast_with(&mut g, a, pick(vec![obj(h)]));
    turn_of(&mut g, 4, 1);
    assert!(!can(&g, Action::Activate(h, 0)), "activated abilities");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    assert!(!can(&g, Action::Attack(h)));
}

#[test]
fn utter_insignificance_blanks_and_can_exile() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let a = hand(&mut g, 0, "Utter Insignificance");
    cast_with(&mut g, a, pick(vec![obj(angel)]));
    assert_eq!(pt(&g, angel), (1, 1));
    assert!(!g.keywords(angel).has(Keywords::FLYING));
    // {2}{C}: Sol Ring pays the {C}.
    put(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(zone(&g, angel), Zone::Exile);
}

#[test]
fn thundertrap_trainer_finds_a_noncreature_card() {
    let mut g = game2();
    let shock = g.add_card(0, cid("Shock"), Zone::Library);
    for _ in 0..3 {
        g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    }
    let t = hand(&mut g, 0, "Thundertrap Trainer");
    cast_with(&mut g, t, |g: &Game| {
        if can(g, Action::Pick(shock)) {
            Action::Pick(shock)
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, shock), Zone::Hand);
    assert_eq!(g.def_of(t).offspring, bolt_core::ManaCost::parse("{4}"));
}

#[test]
fn the_first_iroan_games_runs_its_four_chapters() {
    let mut g = game2();
    for _ in 0..10 {
        g.add_card(0, cid("Plains"), Zone::Library);
    }
    let bear = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "The First Iroan Games");
    cast_with(&mut g, s, first);
    assert_eq!(tokens(&g, 0, "Human Soldier").len(), 1);
    turn_of(&mut g, 5, 0);
    settle(&mut g);
    assert_eq!(
        g.obj(bear).counters
            + tokens(&g, 0, "Human Soldier")
                .iter()
                .map(|&x| g.obj(x).counters)
                .sum::<i32>(),
        3
    );
    let big = if g.obj(bear).counters == 3 {
        bear
    } else {
        tokens(&g, 0, "Human Soldier")[0]
    };
    assert!(g.power(big) >= 4);
    // By the library: the hand is discarded down to seven in the cleanup step.
    let lib = g.players[0].library.len();
    turn_of(&mut g, 7, 0);
    settle(&mut g);
    assert_eq!(
        g.players[0].library.len(),
        lib - 1 - 2,
        "the draw step and chapter III"
    );
    turn_of(&mut g, 9, 0);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Gold").len(), 1);
}

#[test]
fn rotwidow_pack_drains_each_opponent_per_spider() {
    let mut g = multi(4);
    put(&mut g, 0, "Rotwidow Pack");
    let p = named(&g, 0, "Rotwidow Pack")[0];
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    let before = life(&g);
    act(&mut g, Action::ActivateWith(p, 0, dead));
    settle(&mut g);
    assert_eq!(zone(&g, dead), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Spider").len(), 1);
    let after = life(&g);
    assert_eq!(after, [before[0], before[1] - 2, before[2] - 2, before[3] - 2]);
}

#[test]
fn sliver_overlord_tutors_and_steals_slivers() {
    let mut g = game2();
    let o = put(&mut g, 0, "Sliver Overlord");
    let lib = g.add_card(0, cid("Heart Sliver"), Zone::Library);
    act(&mut g, Action::Activate(o, 0));
    run(&mut g, |g: &Game| {
        if can(g, Action::Pick(lib)) {
            Action::Pick(lib)
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, lib), Zone::Hand);
    let theirs = put(&mut g, 1, "Muscle Sliver");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(o, 1));
    assert!(!object_targets(&g).contains(&bear));
    act(&mut g, Action::Target(obj(theirs)));
    settle(&mut g);
    assert_eq!(g.obj(theirs).controller, 0);
}

#[test]
fn lutri_copies_your_spell_only_if_cast() {
    let mut g = game2();
    let shock = hand(&mut g, 0, "Shock");
    let l = hand(&mut g, 0, "Lutri, the Spellchaser");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::Cast(l));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(shock))) {
            Action::Target(obj(shock))
        } else if l.contains(&Action::Target(Target::Player(1))) {
            Action::Target(Target::Player(1))
        } else if l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    });
    assert_eq!(g.players[1].life, 36, "the Shock and its copy");
}

#[test]
fn every_lane_w5_s_card_is_supported() {
    // Already supported, keyword lines only (no script): Knight of Meadowgrain, Ambush Viper.
    // Parked, one line per card:
    // Harnesser of Storms: [needs:keyword-trigger] "triggers only once each turn" plus an optional exile-top-play-this-turn.
    // Jace's Phantasm: [needs:branch] +4/+4 while an opponent has ten or more cards in their graveyard.
    // Iron Apprentice: [needs:counters] dies: put its counters on target creature you control.
    // Skullsnatcher: [needs:multiplayer][needs:other] exile up to two target cards from that player's graveyard (two slots can pick the same card).
    // Grasp of the Hieromancer: [needs:multiplayer] granted attack trigger tapping a creature the defending player controls, untested at 4 seats.
    // Utopia Mycon: [needs:counters] spore counters (put each upkeep, remove three as a cost).
    // The Raven Man: [needs:token=1/1 black Bird creature with flying and "This token can't block."][needs:branch] "if a player discarded a card this turn" end-step condition.
    // Mechtitan Core: [needs:other][needs:token=Mechtitan, legendary 10/10 Construct artifact creature, all colors, flying, vigilance, trample, lifelink, haste] exile it and four other artifact creatures/Vehicles as a cost; linked return when the token leaves.
    // Gran-Gran: [needs:count][needs:cost] noncreature spells cost {1} less with three or more Lesson cards in your graveyard.
    // Preeminent Captain: [needs:multiplayer][needs:choice] CreatureFromHandAttacking makes the Soldier attack the Captain's defender; its controller chooses (CR 508.4).
    // Brigid, Hero of Kinsbaile: [needs:other] damage to each attacking or blocking creature target player controls.
    // Sporeweb Weaver: [needs:other] static "hexproof from blue" on itself; no is-dealt-damage token + life combo checked.
    // Hidden Blade: [needs:branch] deathtouch only if the attached creature is an Assassin.
    // Saproling Symbiosis: [needs:cost] cast as though it had flash for {2} more.
    // Springjack Shepherd: [needs:count] chroma: white mana symbols among your permanents' costs.
    // Lunarch Mantle: [needs:other] grants "{1}, Sacrifice a permanent: This creature gains flying until end of turn." to the enchanted creature.
    // Watcher in the Web: [needs:other] can block an additional seven creatures each combat.
    // Militia's Pride: [needs:cost] optional {W} per attacking nontoken creature for a tapped and attacking Kithkin Soldier (kithkin_soldier_1_1_white is grown).
    // Lilypad Village: [needs:other] {U} only for creature spells; surveil gated on a Bird, Frog, Otter or Rat entering this turn.
    // Doom Weaver: [needs:other] soulbond pair gains "When this creature dies, draw cards equal to its power."
    // Light from Within: [needs:count] chroma: +1/+1 per white mana symbol in each creature's cost.
    // Hatchery Spider: [needs:zone-cast][needs:count] cast trigger revealing X (creature cards in your graveyard), random bottom order.
    // Kinsbaile Borderguard: [needs:counters][needs:count] enters with a counter per other Kithkin; dies: a Kithkin Soldier per counter on it.
    // Sliver Hive: [needs:other] any-color mana only for Sliver spells.
    // Deeproot Pilgrimage: [needs:keyword-trigger] "one or more nontoken Merfolk you control become tapped", batched (merfolk_1_1_blue_hexproof is grown).
    // Trash the Town: [needs:other] spree's third mode grants "Whenever this creature deals combat damage to a player, draw two cards."
    // Fading Hope: [needs:branch] scry 1 only if the returned creature's mana value was 3 or less.
    // Patrol Signaler: [needs:cost] {Q} (untap symbol) on its own activated ability.
    // Kithkin Zephyrnaut: [needs:other] kinship (look at the top card, reveal if it shares a type).
    // Fungal Plots: [needs:choice] "Sacrifice two Saprolings": the engine picks the second (sacrifice_subtype_count).
    // Lure: [needs:other] all creatures able to block the enchanted creature do so.
    // You Look Upon the Tarrasque: [needs:other] prevent combat damage to you and your creatures; must-block mode.
    // Stoneforge Masterwork: [needs:count] other creatures you control that share a creature type with the equipped creature.
    // Wall of Frost: [needs:other] blocks trigger: the blocked creature doesn't untap next untap step (without tapping it).
    // Radiant Purge: [needs:other] target filter "multicolored creature or multicolored enchantment".
    // Olórin's Searing Light: [needs:choice][needs:count] each opponent exiles a greatest-power creature; spell mastery damage by its power.
    // Mind Rake: [needs:cost] overload {1}{B} is cheaper than {2}{B}, so the Vandalblast kicker recipe can't express it.
    // Fireball: [needs:cost][needs:count] {1} more per extra target, X divided evenly rounded down.
    // Sigil of Valor: [needs:keyword-trigger] equipped creature attacks alone; +1/+1 per other creature you control.
    // Steeling Stance: [needs:zone-cast] forecast (activate from hand during your upkeep).
    // Goldmeadow Stalwart: [needs:cost] additional cost: reveal a Kithkin card from hand or pay {3}.
    // Thoughtweft Trio: [needs:other] champion a Kithkin; can block any number of creatures.
    // Sea-Dasher Octopus: [needs:other] mutate.
    // Dazzling Reflection: [needs:other] prevent the next damage that creature would deal this turn.
    // Dreadmaw's Ire: [needs:other] grants a combat-damage trigger destroying an artifact that player controls.
    // Charge Across the Araba: [needs:cost][needs:count] sweep: return any number of Plains, +1/+1 per Plains returned.
    // The Spear of Leonidas: [needs:token=Phobos, legendary 3/2 red Horse creature] attack trigger mode 2.
    // Sleep: [needs:other] tap all creatures target player controls and they don't untap during that player's next untap step.
    // Isengard Unleashed: [needs:other] damage can't be prevented; triple damage to opponents and their permanents.
    // Hooded Blightfang: [needs:keyword-trigger] a creature you control with deathtouch attacks / deals damage to a planeswalker.
    // Thieves' Tools: [needs:branch] can't be blocked as long as its power is 3 or less.
    // Clown Car: [needs:random][needs:token=1/1 white Clown Robot artifact creature] roll X d6.
    // Assassin Initiate: [needs:choice] one activation, your choice of flying, deathtouch or lifelink.
    // Otterball Antics: [needs:branch] +1/+1 counter if cast from anywhere other than your hand.
    // Willow Geist: [needs:keyword-trigger] whenever one or more cards leave your graveyard (any turn).
    // Tenacity: [needs:other] team pump plus lifelink plus untap those creatures.
    // Arachnus Web: [needs:branch] end-step check of the enchanted creature's power destroys the Aura.
    // Root Sliver: [needs:other] Sliver spells can't be countered.
    // Davriel, Rogue Shadowmage: [needs:branch][needs:multiplayer] each opponent's upkeep, if THAT player has one or fewer cards in hand.
    // Shrieking Affliction: [needs:branch][needs:multiplayer] each opponent's upkeep, if that player has one or fewer cards in hand.
    // Butcher's Cleaver: [needs:branch] lifelink only while the equipped creature is a Human.
    // Tourach, Dread Cantor: [needs:random] kicked ETB discards two at random; opponent-discards trigger.
    // High Alert: [needs:other] combat damage by toughness; attack as though without defender.
    // Kairi, the Swirling Sky: [needs:other] any number of targets with total mana value 6 or less.
    // Tangled Colony: [needs:count] X Rats where X is the damage dealt to it this turn (rat_1_1_black_cant_block is grown).
    // Refurbished Familiar: [needs:count] draw for each opponent who can't discard.
    // Strength-Testing Hammer: [needs:random] d6 roll.
    // Kitsune Ace: [needs:keyword-trigger] whenever a Vehicle you control attacks.
    // Kithkin Zealot: [needs:count] black and/or red permanents target opponent controls.
    // Hypnotic Specter: [needs:random] discard at random on damage to an opponent.
    // Blood on the Snow: [needs:count] {S} spent to cast it.
    // Criminal Past: [needs:other] Background granting a scaled ability to commanders you own.
    // Virulent Sliver: [needs:keyword-trigger] poisonous 1 for every Sliver.
    // Brotherhood Headquarters: [needs:other] mana only for Assassin spells, freerunning spells and Assassin abilities.
    // Vraska, the Silencer: [needs:other] returns the card as a Treasure that loses its other card types.
    // Desmond Miles: [needs:count] other Assassins plus Assassin cards in your graveyard; surveil by damage dealt.
    // Arachnus Spinner: [needs:other] search graveyard and/or library for Arachnus Web, attached to target creature.
    // Carrot Cake: [needs:keyword-trigger] "when you sacrifice it" (white Rabbit token exists as t.rabbit).
    // Lita, Mechanical Engineer: [needs:token=Zeppelin, 5/5 colorless Vehicle artifact with flying and crew 3] end-step untap of other artifact creatures.
    // Browbeat: [needs:choice][needs:multiplayer] any player may take 5 damage instead.
    // Animist's Might: [needs:cost] {2} less if it targets a legendary creature you control.
    // Layla Hassan: [needs:keyword-trigger] one or more Assassins you control deal combat damage to a player.
    // Hallow: [needs:other] prevent all damage a target spell would deal; gain that much.
    // Miles "Tails" Prower: [needs:counters] flying counter on a Vehicle that enters without flying.
    // Unidentified Hovership: [needs:other] manifest dread when it leaves.
    // Wingrattle Scarecrow: [needs:branch] flying / persist while you control a blue / black creature.
    // Waterbender's Restoration: [needs:cost] waterbend {X} additional cost.
    // Nemata, Primeval Warden: [needs:other] replacement exile for opponents' dying creatures; "Sacrifice two Saprolings".
    // Vexing Puzzlebox: [needs:random] d20.
    // Bleeding Woods: [needs:branch] enters tapped unless a player has 13 or less life.
    // Bottomless Pit: [needs:random] each upkeep discard at random.
    // Psychotrope Thallid: [needs:counters] spore counters.
    // Thallid Germinator: [needs:counters] spore counters.
    // Gadwick, the Wizened: [needs:other] "draw X cards" on its ETB reads the creature spell's X (only card-specific effects do).
    // Goldmeadow Dodger: [needs:other] can't be blocked by creatures with power 4 or greater (only "power N or less" exists).
    // Chain Assassination: [needs:branch] "if another creature died this turn" (CreatureDiedThisTurn counts the target).
    for name in bolt_cards::scripts::W5_S_SCRIPTED {
        supported(name);
    }
}
