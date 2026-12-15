//! 12-14 wanted batch, core group (f3): Oko, Thief of Crowns and Pernicious Deed. Helpers copied from
//! tests/unban_1214.rs.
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

fn game4() -> Game {
    game_n(4)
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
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

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn decision(g: &Game) -> Decision {
    g.decision
        .clone()
        .unwrap_or_else(|| panic!("no decision: {:?}", g.pending))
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

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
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

/// Taps all of `p`'s lands except `keep` of the land named `name`.
fn only_lands(g: &mut Game, p: usize, name: &str, keep: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut kept = 0;
    for x in lands {
        if g.def_of(x).name == name && kept < keep {
            kept += 1;
            continue;
        }
        g.objects[x.0 as usize].tapped = true;
    }
}

fn pool_can(g: &Game, p: usize, color: usize) -> usize {
    g.players[p].pool.iter().filter(|m| m.colors[color]).count()
}

#[test]
fn the_core_group_is_supported() {
    for &name in bolt_cards::scripts::WANTED_CORE_SCRIPTED {
        supported(name);
    }
}

fn oko(g: &mut Game) -> ObjId {
    let oko = put(g, 0, "Oko, Thief of Crowns");
    g.objects[oko.0 as usize].loyalty = 4; // a planeswalker put straight in has none (CR 306.5b)
    oko
}

#[test]
fn oko_plus_two_makes_a_food() {
    let mut g = game2();
    let o = oko(&mut g);
    act(&mut g, Action::Loyalty(o, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Food"), 1);
    assert_eq!(g.obj(o).loyalty, 6);
}

#[test]
fn oko_plus_one_turns_an_opponents_sol_ring_into_a_vanilla_green_elk() {
    let mut g = game4();
    let o = oko(&mut g);
    let ring = put(&mut g, 2, "Sol Ring");
    act(&mut g, Action::Loyalty(o, 1));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    let t = g.types_of(ring);
    assert!(
        t.creature && !t.artifact,
        "a creature, no longer an artifact (CR 205.1b)"
    );
    assert_eq!((g.power(ring), g.toughness(ring)), (3, 3));
    assert_eq!(g.colors_of(ring), [false, false, false, false, true], "green");
    assert!(g.has_subtype(ring, "Elk"));
    assert!(!g.has_subtype(ring, "Human"), "no other creature types");
    assert_eq!(g.obj(ring).controller, 2, "control doesn't change");
    assert_eq!(g.obj(o).loyalty, 5);
}

#[test]
fn oko_plus_one_on_a_creature_drops_its_types_and_abilities() {
    let mut g = game2();
    let o = oko(&mut g);
    let elves = put(&mut g, 1, "Llanowar Elves");
    act(&mut g, Action::Loyalty(o, 1));
    run(&mut g, pick(vec![Target::Object(elves)]));
    assert!(
        g.has_subtype(elves, "Elk") && !g.has_subtype(elves, "Elf"),
        "an Elk, not an Elf"
    );
    assert_eq!((g.power(elves), g.toughness(elves)), (3, 3));
    g.objects[elves.0 as usize].since_turn = 0;
    g.objects[elves.0 as usize].tapped = false;
    g.start_turn(4, 1);
    advance(&mut g, |g| {
        g.pending == Pending::Priority(1) && g.step == Step::Main1
    });
    assert!(
        !g.legal_actions().contains(&Action::Activate(elves, 0)),
        "its mana ability is gone"
    );
}

#[test]
fn oko_minus_five_swaps_only_with_power_three_or_less() {
    let mut g = game2();
    let o = oko(&mut g);
    g.objects[o.0 as usize].loyalty = 6;
    let food = put(&mut g, 0, "Sol Ring");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    act(&mut g, Action::Loyalty(o, 2));
    let mut offered = vec![];
    let mut answers = vec![Target::Object(food), Target::Object(bears)].into_iter();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered.push(l.clone());
            if let Some(t) = answers.next() {
                return Action::Target(t);
            }
        }
        l[0]
    });
    assert!(
        !offered[1].contains(&Action::Target(Target::Object(big))),
        "power 6 isn't offered"
    );
    assert_eq!(g.obj(bears).controller, 0, "you get the Bears");
    assert_eq!(g.obj(food).controller, 1, "they get your artifact");
    assert_eq!(g.obj(big).controller, 1);
    assert_eq!(g.obj(o).loyalty, 1);
}

#[test]
fn pernicious_deed_destroys_artifacts_creatures_enchantments_up_to_x() {
    let mut g = game4();
    let deed = put(&mut g, 0, "Pernicious Deed");
    let ring = put(&mut g, 1, "Sol Ring"); // MV 1 artifact
    let bears = put(&mut g, 2, "Grizzly Bears"); // MV 2 creature
    let seal = put(&mut g, 3, "Seal of Primordium"); // MV 2 enchantment
    let big = put(&mut g, 1, "Colossal Dreadmaw"); // MV 6
    let elves = put(&mut g, 0, "Llanowar Elves"); // yours too
    let forest = named(&g, 1, "Forest")[0];
    let x2 = Action::ActivateX {
        id: deed,
        n: 0,
        victim: None,
        x: 2,
    };
    assert!(g.legal_actions().contains(&x2), "X is the player's choice");
    act(&mut g, x2);
    settle(&mut g);
    assert_eq!(g.obj(deed).zone, Zone::Graveyard, "sacrificed as a cost");
    for c in [ring, bears, seal, elves] {
        assert_eq!(g.obj(c).zone, Zone::Graveyard, "{}", g.def_of(c).name);
    }
    assert_eq!(g.obj(big).zone, Zone::Battlefield, "MV 6 stays");
    assert_eq!(g.obj(forest).zone, Zone::Battlefield, "lands stay");
}

// ---- Corrupting Influence ----

#[test]
fn fumigate_gains_a_life_per_creature_destroyed() {
    let mut g = game4();
    for p in 0..4 {
        put(&mut g, p, "Grizzly Bears");
    }
    let f = hand(&mut g, 0, "Fumigate");
    let before = life(&g)[0];
    cast_with(&mut g, f, first);
    settle(&mut g);
    assert!((0..4).all(|p| named(&g, p, "Grizzly Bears").is_empty()));
    assert_eq!(life(&g)[0], before + 4);
}

#[test]
fn phyrexian_rebirth_makes_one_x_x_colorless_artifact_horror() {
    let mut g = game2();
    for _ in 0..2 {
        put(&mut g, 0, "Grizzly Bears");
    }
    put(&mut g, 1, "Colossal Dreadmaw");
    let r = hand(&mut g, 0, "Phyrexian Rebirth");
    cast_with(&mut g, r, first);
    settle(&mut g);
    let horror: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(horror.len(), 1);
    let h = horror[0];
    assert_eq!((g.power(h), g.toughness(h)), (3, 3), "three destroyed");
    assert!(g.types_of(h).artifact && g.types_of(h).creature);
    assert_eq!(g.colors_of(h), [false; 5], "colorless");
    assert!(g.has_subtype(h, "Horror"));
}

#[test]
fn feed_the_infection_hits_only_opponents_with_three_poison() {
    let mut g = game4();
    g.players[1].poison = 3;
    g.players[2].poison = 2;
    for _ in 0..5 {
        top(&mut g, 0, "Plains");
    }
    let f = hand(&mut g, 0, "Feed the Infection");
    let hand0 = g.players[0].hand.len();
    cast_with(&mut g, f, first);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), hand0 - 1 + 3, "draw three");
    assert_eq!(life(&g), vec![37, 37, 40, 40]);
}

#[test]
fn phyrexian_atlas_taps_for_any_color_and_drains_poisoned_opponents() {
    let mut g = game4();
    g.players[3].poison = 4;
    let atlas = put(&mut g, 0, "Phyrexian Atlas");
    only_lands(&mut g, 0, "Plains", 0);
    let elves = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, elves, first);
    settle(&mut g);
    assert!(g.obj(atlas).tapped, "paid {{G}} with the Atlas");
    assert_eq!(g.obj(elves).zone, Zone::Battlefield);
    assert_eq!(life(&g), vec![40, 40, 40, 39]);
}

#[test]
fn phyrexian_vindicator_prevents_and_redirects_to_a_target_the_player_picks() {
    let mut g = game4();
    let v = put(&mut g, 0, "Phyrexian Vindicator");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let mut offered = vec![];
    let mut answers = vec![Target::Object(v), Target::Player(2)].into_iter();
    act(&mut g, Action::Cast(bolt));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered.push(l.clone());
            if let Some(t) = answers.next() {
                return Action::Target(t);
            }
        }
        l[0]
    });
    assert_eq!(g.obj(v).zone, Zone::Battlefield);
    assert_eq!(g.obj(v).damage, 0, "prevented");
    assert!(
        !offered[1].contains(&Action::Target(Target::Object(v))),
        "any other target"
    );
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
}

/// Seat 0 attacks with Bears wearing Trailblazer's Boots; whether seat 1 (with a Colossal
/// Dreadmaw, and a Command Tower if `nonbasic`) may block it.
fn boots_blockable(nonbasic: bool) -> bool {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let boots = put(&mut g, 0, "Trailblazer's Boots");
    let zcc = g.obj(bears).zcc;
    g.objects[boots.0 as usize].attached_to = Some((bears, zcc));
    put(&mut g, 1, "Colossal Dreadmaw");
    if nonbasic {
        put(&mut g, 1, "Command Tower");
    }
    while g.pending != Pending::DeclareAttackers(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    // With no legal block at all, the engine skips declaring blockers.
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        if g.step == Step::Main2 {
            assert_eq!(g.players[1].life, 38, "unblocked: the Bears hit");
            return false;
        }
        act(&mut g, Action::PassPriority);
    }
    g.legal_actions()
        .iter()
        .any(|x| matches!(x, Action::Block { attacker, .. } if *attacker == bears))
}

#[test]
fn trailblazers_boots_make_the_equipped_creature_unblockable_against_a_nonbasic_land() {
    assert!(boots_blockable(false), "only basics: blockable");
    assert!(!boots_blockable(true), "a nonbasic land: unblockable");
}

#[test]
fn wurmquake_makes_x_x_wurms_plus_one_per_poisoned_opponent() {
    let mut g = game4();
    g.players[1].poison = 3;
    g.players[3].poison = 9; // 10 would lose the game
    let w = hand(&mut g, 0, "Wurmquake");
    cast_with(&mut g, w, first);
    settle(&mut g);
    let wurms: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(wurms.len(), 3, "one, plus one for each of two poisoned opponents");
    for &x in &wurms {
        assert_eq!((g.power(x), g.toughness(x)), (6, 6), "six mana spent");
        assert!(g.keywords(x).has(Keywords::TRAMPLE));
        assert_eq!(g.def_of(x).toxic, 1);
    }
    assert!(g.def_of(w).flashback.is_some());
}

#[test]
fn geths_summons_offers_only_poisoned_opponents_graveyards() {
    let mut g = game4();
    g.players[1].poison = 3;
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Colossal Dreadmaw");
    let clean = graveyard(&mut g, 2, "Llanowar Elves");
    let s = hand(&mut g, 0, "Geth's Summons");
    let mut offered: Vec<Vec<Action>> = vec![];
    let mut answers = vec![Target::Object(mine), Target::Object(theirs)].into_iter();
    act(&mut g, Action::Cast(s));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered.push(l.clone());
            if let Some(t) = answers.next() {
                if l.contains(&Action::Target(t)) {
                    return Action::Target(t);
                }
            }
            if l.contains(&Action::No) {
                return Action::No;
            }
        }
        l[0]
    });
    assert!(
        offered
            .iter()
            .all(|o| !o.contains(&Action::Target(Target::Object(clean)))),
        "no poison: not offered"
    );
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
    assert_eq!(g.obj(theirs).controller, 0, "under your control");
    assert_eq!(g.obj(clean).zone, Zone::Graveyard);
}

/// Casts Expand the Sphere over a top six with `lands` lands; returns how many proliferate
/// decisions it asked.
fn expand(lands: usize) -> (Game, usize, usize) {
    let mut g = game2();
    let mut tops = vec![];
    for i in 0..6 {
        tops.push(top(&mut g, 0, if i < lands { "Forest" } else { "Grizzly Bears" }));
    }
    let x = hand(&mut g, 0, "Expand the Sphere");
    put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 1; // something to proliferate
    let mut proliferates = 0;
    act(&mut g, Action::Cast(x));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::Proliferate { .. })) {
            proliferates += 1;
        }
        if matches!(g.decision, Some(Decision::PutFromAmong { .. })) {
            for a in &l {
                if let Action::Pick(c) = a {
                    assert_eq!(g.def_of(*c).name, "Forest", "only lands offered");
                    return *a;
                }
            }
        }
        if l.contains(&Action::No) && matches!(g.decision, Some(Decision::Proliferate { .. })) {
            return l
                .iter()
                .copied()
                .find(|a| matches!(a, Action::Pick(_)))
                .unwrap_or(Action::No);
        }
        l[0]
    });
    let fetched = tops
        .iter()
        .filter(|&&c| g.obj(c).zone == Zone::Battlefield && g.obj(c).tapped)
        .count();
    (g, proliferates, fetched)
}

#[test]
fn expand_the_sphere_puts_two_lands_tapped_and_proliferates_for_each_one_short() {
    let (_, n, fetched) = expand(1);
    assert_eq!(fetched, 1, "the one land, tapped");
    assert!(n >= 1, "one short: proliferate once (asked {n})");
    let (_, n2, fetched2) = expand(3);
    assert_eq!(fetched2, 2, "up to two");
    assert_eq!(n2, 0, "none short: no proliferate");
    let (_, n0, fetched0) = expand(0);
    assert_eq!(fetched0, 0);
    assert!(n0 >= 2, "two short: proliferate twice (asked {n0})");
}
