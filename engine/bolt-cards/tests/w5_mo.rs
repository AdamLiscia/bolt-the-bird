//! Cards push 5, lane MO: the remaining Standard and Modern meta pool cards (src/scripts/w5_mo.rs).
//! Helpers from handoff/push4/test_helpers.rs (and tests/w5_t.rs).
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

/// Answers with the first of `want` that's legal now (else the first legal action).
fn choose(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// Kills `victim` with player 0's Murder, then resolves the whole stack.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(victim)));
    run(g, f);
}

fn kw(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn tapped(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].tapped = true;
}

fn lands(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.types_of(x).land).count()
}

/// Casts `card` at the targets, then resolves everything with the first legal answers.
fn cast_at(g: &mut Game, card: ObjId, targets: &[Target]) {
    act(g, Action::Cast(card));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g);
}

// ---- Batch 1 ----

#[test]
fn lava_spike_hits_only_a_player_or_planeswalker() {
    supported("Lava Spike");
    let mut g = game_n(4);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Lava Spike");
    act(&mut g, Action::Cast(c));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Target(obj(bear))), "not a creature");
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(life(&g), [40, 40, 37, 40], "the non-adjacent seat");
}

#[test]
fn retract_returns_only_your_artifacts() {
    supported("Retract");
    let mut g = game2();
    let mine = [put(&mut g, 0, "Sol Ring"), put(&mut g, 0, "Mind Stone")];
    let theirs = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Retract");
    cast_with(&mut g, c, first);
    for x in mine {
        assert_eq!(g.obj(x).zone, Zone::Hand);
    }
    assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
}

#[test]
fn temporary_lockdown_exiles_small_nonland_permanents_until_it_leaves() {
    supported("Temporary Lockdown");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let angel = put(&mut g, 1, "Serra Angel");
    let ring = put(&mut g, 1, "Sol Ring");
    let before = (lands(&g, 0), lands(&g, 1));
    let c = hand(&mut g, 0, "Temporary Lockdown");
    cast_with(&mut g, c, first);
    for x in [bears, elves, ring] {
        assert_eq!(g.obj(x).zone, Zone::Exile);
    }
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
    assert_eq!((lands(&g, 0), lands(&g, 1)), before, "lands stay");
    let lock = named(&g, 0, "Temporary Lockdown");
    assert_eq!(lock.len(), 1, "it doesn't exile itself (mana value 3)");
    let d = hand(&mut g, 0, "Disenchant");
    cast_at(&mut g, d, &[obj(lock[0])]);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
    assert_eq!(named(&g, 1, "Llanowar Elves").len(), 1);
    assert_eq!(named(&g, 1, "Sol Ring").len(), 1);
}

#[test]
fn stormchasers_talent_levels_return_a_spell_and_make_otters() {
    supported("Stormchaser's Talent");
    let mut g = game_with(2, 10);
    let old = graveyard(&mut g, 0, "Lightning Bolt");
    let c = hand(&mut g, 0, "Stormchaser's Talent");
    cast_with(&mut g, c, first);
    let talent = named(&g, 0, "Stormchaser's Talent")[0];
    let otters = tokens(&g, 0, "Otter");
    assert_eq!(otters.len(), 1);
    assert_eq!(pt(&g, otters[0]), (1, 1));
    assert!(
        g.def_of(otters[0]).colors[1] && g.def_of(otters[0]).colors[3],
        "blue and red"
    );
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, bolt, &[Target::Player(1)]);
    assert_eq!(tokens(&g, 0, "Otter").len(), 1, "no Otter below level 3");
    act(&mut g, Action::Activate(talent, 0));
    run(&mut g, pick(vec![obj(old)]));
    assert_eq!(g.class_level(talent), 2);
    assert_eq!(g.obj(old).zone, Zone::Hand, "level 2 returns the instant");
    act(&mut g, Action::Activate(talent, 1));
    settle(&mut g);
    assert_eq!(g.class_level(talent), 3);
    cast_at(&mut g, old, &[Target::Player(1)]);
    assert_eq!(
        tokens(&g, 0, "Otter").len(),
        2,
        "level 3: an Otter per instant or sorcery"
    );
}

#[test]
fn manifold_mouse_offspring_and_its_choice_of_keyword() {
    supported("Manifold Mouse");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Manifold Mouse");
    act(&mut g, Action::CastKicked(m));
    settle(&mut g);
    let copy = tokens(&g, 0, "Manifold Mouse");
    assert_eq!(copy.len(), 1, "offspring paid");
    assert_eq!(pt(&g, copy[0]), (1, 1));
    let copy = copy[0];
    // Beginning of combat: a trigger for each Mouse.
    advance(&mut g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_))
    });
    let mut offered = vec![];
    let mut answer = choose(vec![Action::Mode(1), Action::Target(obj(copy))]);
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) && offered.is_empty() {
            offered = object_targets(g);
        }
        answer(g)
    });
    assert!(offered.contains(&m) && offered.contains(&copy));
    assert!(!offered.contains(&bear), "a Mouse");
    assert!(kw(&g, copy, Keywords::TRAMPLE) && !kw(&g, copy, Keywords::DOUBLE_STRIKE));
    turn_of(&mut g, 4, 1);
    assert!(!kw(&g, copy, Keywords::TRAMPLE), "until end of turn");
    turn_of(&mut g, 5, 0);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_))
    });
    run(&mut g, choose(vec![Action::Mode(0), Action::Target(obj(m))]));
    assert!(kw(&g, m, Keywords::DOUBLE_STRIKE) && !kw(&g, m, Keywords::TRAMPLE));
}

#[test]
fn nettle_sentinel_untaps_only_on_a_green_spell_if_you_choose() {
    supported("Nettle Sentinel");
    let mut g = game2();
    let n = put(&mut g, 0, "Nettle Sentinel");
    tapped(&mut g, n);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, yes_or_first);
    assert!(g.obj(n).tapped, "a red spell");
    let e = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Cast(e));
    run(&mut g, no_or_first);
    assert!(g.obj(n).tapped, "declined");
    let e = hand(&mut g, 0, "Elvish Mystic");
    act(&mut g, Action::Cast(e));
    run(&mut g, yes_or_first);
    assert!(!g.obj(n).tapped, "a green spell");
    tapped(&mut g, n);
    turn_of(&mut g, 5, 0);
    assert!(g.obj(n).tapped, "doesn't untap in your untap step");
}

#[test]
fn royal_treatment_gives_hexproof_and_a_royal_role() {
    supported("Royal Treatment");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Royal Treatment");
    act(&mut g, Action::Cast(c));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(theirs))),
        "you control"
    );
    act(&mut g, Action::Target(obj(bear)));
    settle(&mut g);
    assert!(kw(&g, bear, Keywords::HEXPROOF));
    assert_eq!(pt(&g, bear), (3, 3), "the Royal Role");
    assert_eq!(tokens(&g, 0, "Royal Role").len(), 1);
    turn_of(&mut g, 4, 1);
    assert!(!kw(&g, bear, Keywords::HEXPROOF), "hexproof until end of turn");
    assert_eq!(pt(&g, bear), (3, 3), "the Role stays");
}

#[test]
fn monstrous_rage_pumps_and_attaches_a_monster_role() {
    supported("Monstrous Rage");
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Monstrous Rage");
    cast_at(&mut g, c, &[obj(theirs)]);
    assert_eq!(pt(&g, theirs), (5, 3));
    assert!(kw(&g, theirs, Keywords::TRAMPLE));
    assert_eq!(tokens(&g, 0, "Monster Role").len(), 1, "you create the Role");
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, theirs), (3, 3));
}

#[test]
fn tyvar_jubilant_brawler_haste_untap_and_mill_return() {
    supported("Tyvar, Jubilant Brawler");
    let mut g = game2();
    let t = hand(&mut g, 0, "Tyvar, Jubilant Brawler");
    cast_with(&mut g, t, first);
    let tyvar = named(&g, 0, "Tyvar, Jubilant Brawler")[0];
    assert_eq!(g.obj(tyvar).loyalty, 3);
    let pyro = hand(&mut g, 0, "Gelectrode");
    cast_with(&mut g, pyro, first);
    assert!(
        g.legal_actions().contains(&Action::Activate(pyro, 0)),
        "abilities of creatures as though they had haste"
    );
    let bear = put(&mut g, 0, "Grizzly Bears");
    tapped(&mut g, bear);
    act(&mut g, Action::Loyalty(tyvar, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert!(!g.obj(bear).tapped);
    assert_eq!(g.obj(tyvar).loyalty, 4);
    turn_of(&mut g, 5, 0);
    let small = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
    let big = g.add_card(0, cid("Serra Angel"), Zone::Library);
    act(&mut g, Action::Loyalty(tyvar, 1));
    run(&mut g, choose(vec![Action::Pick(small)]));
    assert_eq!(g.obj(small).zone, Zone::Battlefield, "mana value 2 or less");
    assert_eq!(g.obj(big).zone, Zone::Graveyard, "milled, too big");
    assert_eq!(g.obj(tyvar).loyalty, 2);
}

#[test]
fn tyvar_the_pummeler_taps_another_and_pumps_by_greatest_power() {
    supported("Tyvar, the Pummeler");
    let mut g = game2();
    let tyvar = put(&mut g, 0, "Tyvar, the Pummeler");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let l = g.legal_actions();
    assert!(
        !l.contains(&Action::ActivateWith(tyvar, 0, tyvar)),
        "another creature"
    );
    act(&mut g, Action::ActivateWith(tyvar, 0, bear));
    settle(&mut g);
    assert!(g.obj(bear).tapped && g.obj(tyvar).tapped, "tap it");
    assert!(kw(&g, tyvar, Keywords::INDESTRUCTIBLE));
    put(&mut g, 0, "Serra Angel");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    act(&mut g, Action::Activate(tyvar, 1));
    settle(&mut g);
    assert_eq!(pt(&g, bear), (6, 6), "X = 4, your greatest power");
    assert_eq!(pt(&g, tyvar), (7, 7));
    assert_eq!(pt(&g, big), (6, 6), "not theirs");
}

#[test]
fn flamecache_gecko_adds_mana_only_after_an_opponent_lost_life() {
    supported("Flamecache Gecko");
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Flamecache Gecko");
    cast_with(&mut g, c, first);
    assert!(g.players[0].pool.is_empty(), "no opponent lost life");
    let spike = hand(&mut g, 0, "Lava Spike");
    cast_at(&mut g, spike, &[Target::Player(2)]);
    let c = hand(&mut g, 0, "Flamecache Gecko");
    cast_with(&mut g, c, first);
    let pool = &g.players[0].pool;
    assert_eq!(pool.len(), 2, "{{B}}{{R}}");
    assert!(pool.iter().any(|m| m.colors[2]) && pool.iter().any(|m| m.colors[3]));
    let gecko = named(&g, 0, "Flamecache Gecko")[0];
    let junk = hand(&mut g, 0, "Grizzly Bears");
    let before = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(gecko, 0, junk));
    settle(&mut g);
    assert_eq!(g.obj(junk).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before, "discard one, draw one");
}

#[test]
fn bloodthorn_flail_equips_for_three_or_a_discard() {
    supported("Bloodthorn Flail");
    let mut g = game2();
    let flail = put(&mut g, 0, "Bloodthorn Flail");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Activate(flail, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(pt(&g, bear), (4, 3));
    let junk = hand(&mut g, 0, "Serra Angel");
    act(&mut g, Action::ActivateWith(flail, 1, junk));
    run(&mut g, pick(vec![obj(elves)]));
    assert_eq!(g.obj(junk).zone, Zone::Graveyard, "discarded for the equip");
    assert_eq!(pt(&g, elves), (3, 2));
    assert_eq!(pt(&g, bear), (2, 2));
}

#[test]
fn shard_volley_sacrifices_a_land_for_three_damage() {
    supported("Shard Volley");
    let mut g = game2();
    let c = hand(&mut g, 0, "Shard Volley");
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "a land must be sacrificed"
    );
    let land = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Mountain")
        .expect("a Mountain");
    act(&mut g, Action::CastWith(c, land));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    assert_eq!(g.obj(land).zone, Zone::Graveyard);
    assert_eq!(life(&g), [40, 37]);
}

#[test]
fn atog_sacrifices_an_artifact_for_two_two() {
    supported("Atog");
    let mut g = game2();
    let atog = put(&mut g, 0, "Atog");
    let ring = put(&mut g, 0, "Sol Ring");
    act(&mut g, Action::ActivateWith(atog, 0, ring));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(pt(&g, atog), (3, 4));
}

#[test]
fn echoing_truth_bounces_the_target_and_its_namesakes() {
    supported("Echoing Truth");
    let mut g = game2();
    let rings = [
        put(&mut g, 1, "Sol Ring"),
        put(&mut g, 1, "Sol Ring"),
        put(&mut g, 0, "Sol Ring"),
    ];
    let stone = put(&mut g, 1, "Mind Stone");
    let c = hand(&mut g, 0, "Echoing Truth");
    cast_at(&mut g, c, &[obj(rings[0])]);
    for x in rings {
        assert_eq!(g.obj(x).zone, Zone::Hand);
    }
    assert!(
        g.players[1].hand.contains(&rings[1]) && g.players[0].hand.contains(&rings[2]),
        "owners' hands"
    );
    assert_eq!(g.obj(stone).zone, Zone::Battlefield);
}

#[test]
fn rough_tumble_splits_fliers_and_nonfliers() {
    supported("Rough // Tumble");
    let mut g = game_with(2, 8);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Rough // Tumble");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Rough // Tumble");
    act(&mut g, Action::CastOmen(c));
    settle(&mut g);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard, "six to each flier");
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn dead_gone_damages_or_bounces_one_you_dont_control() {
    supported("Dead // Gone");
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Dead // Gone");
    cast_at(&mut g, c, &[obj(theirs)]);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    let theirs = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Dead // Gone");
    act(&mut g, Action::CastOmen(c));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(mine))),
        "you don't control"
    );
    act(&mut g, Action::Target(obj(theirs)));
    settle(&mut g);
    assert_eq!(g.obj(theirs).zone, Zone::Hand);
}

#[test]
fn flameblade_adept_grows_on_a_discard() {
    supported("Flameblade Adept");
    let mut g = game2();
    let adept = put(&mut g, 0, "Flameblade Adept");
    assert!(kw(&g, adept, Keywords::MENACE));
    let gecko = put(&mut g, 0, "Flamecache Gecko");
    let junk = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(gecko, 0, junk));
    settle(&mut g);
    assert_eq!(pt(&g, adept), (2, 2));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, adept), (1, 2));
}

#[test]
fn wildfire_wickerfolk_has_delirium() {
    supported("Wildfire Wickerfolk");
    let mut g = game2();
    let w = put(&mut g, 0, "Wildfire Wickerfolk");
    assert!(kw(&g, w, Keywords::HASTE));
    for c in ["Lightning Bolt", "Grizzly Bears", "Forest"] {
        graveyard(&mut g, 0, c);
    }
    graveyard(&mut g, 1, "Sol Ring");
    assert_eq!(pt(&g, w), (3, 2), "three types in your graveyard");
    assert!(!kw(&g, w, Keywords::TRAMPLE));
    graveyard(&mut g, 0, "Sol Ring");
    assert_eq!(pt(&g, w), (4, 3));
    assert!(kw(&g, w, Keywords::TRAMPLE));
}

#[test]
fn faerie_trickery_exiles_a_non_faerie_spell() {
    supported("Faerie Trickery");
    let mut g = game2();
    let seer = hand(&mut g, 0, "Faerie Seer");
    act(&mut g, Action::Cast(seer));
    let t = hand(&mut g, 0, "Faerie Trickery");
    assert!(
        !g.legal_actions().contains(&Action::Cast(t)),
        "a Faerie spell is no target"
    );
    settle(&mut g);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::Cast(t));
    act(&mut g, Action::Target(obj(bolt)));
    settle(&mut g);
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
    assert_eq!(life(&g), [40, 40]);
}

// ---- Batch 2 ----

#[test]
fn cursed_recording_counts_time_and_copies_the_next_spell() {
    supported("Cursed Recording");
    let mut g = game_with(2, 8);
    let rec = put(&mut g, 0, "Cursed Recording");
    g.objects[rec.0 as usize].time_counters = 5;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, bolt, &[Target::Player(1)]);
    assert_eq!(g.obj(rec).time_counters, 6);
    assert_eq!(life(&g), [40, 37]);
    // {T}: the next instant or sorcery is copied (the copy may take a new target).
    act(&mut g, Action::Activate(rec, 0));
    settle(&mut g);
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, choose(vec![Action::Target(Target::Player(1))]));
    assert_eq!(
        life(&g),
        [20, 33],
        "seventh counter: 20 to you; Shock and its copy: 4"
    );
    assert_eq!(g.obj(rec).time_counters, 0, "removed");
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    assert_eq!(
        g.obj(rec).time_counters,
        1,
        "the copy was this turn's next spell only"
    );
}

#[test]
fn kraul_harpooner_pumps_then_may_fight_a_flier() {
    supported("Kraul Harpooner");
    let mut g = game2();
    for c in ["Grizzly Bears", "Llanowar Elves"] {
        graveyard(&mut g, 0, c);
    }
    graveyard(&mut g, 1, "Serra Angel");
    let bird = put(&mut g, 1, "Serra Angel");
    let walker = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Serra Angel");
    let k = hand(&mut g, 0, "Kraul Harpooner");
    act(&mut g, Action::Cast(k));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let offered = object_targets(&g);
    assert!(offered.contains(&bird));
    assert!(
        !offered.contains(&walker) && !offered.contains(&mine),
        "a flier you don't control"
    );
    run(&mut g, choose(vec![Action::Target(obj(bird)), Action::Yes]));
    assert_eq!(g.obj(bird).zone, Zone::Graveyard, "5 damage to the 4/4");
    assert!(named(&g, 0, "Kraul Harpooner").is_empty(), "4 damage back");
    let dead = g.players[0]
        .graveyard
        .iter()
        .filter(|&&x| g.def_of(x).name == "Kraul Harpooner")
        .count();
    assert_eq!(dead, 1);
    // Declined: pumped, no fight.
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    let bird = put(&mut g, 1, "Serra Angel");
    let k = hand(&mut g, 0, "Kraul Harpooner");
    act(&mut g, Action::Cast(k));
    run(&mut g, choose(vec![Action::Target(obj(bird)), Action::No]));
    let harpooner = named(&g, 0, "Kraul Harpooner")[0];
    assert_eq!(pt(&g, harpooner), (4, 2), "one creature card in your graveyard");
    assert_eq!(g.obj(bird).damage, 0, "no fight");
}

#[test]
fn felidar_guardian_may_blink_another_permanent_you_control() {
    supported("Felidar Guardian");
    let mut g = game2();
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    tapped(&mut g, ring);
    let c = hand(&mut g, 0, "Felidar Guardian");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let offered = object_targets(&g);
    assert!(offered.contains(&ring) && !offered.contains(&theirs));
    assert!(
        !offered.iter().any(|&x| g.def_of(x).name == "Felidar Guardian"),
        "another"
    );
    run(&mut g, choose(vec![Action::Target(obj(ring)), Action::Yes]));
    let rings = named(&g, 0, "Sol Ring");
    assert_eq!(rings.len(), 1);
    assert!(!g.obj(rings[0]).tapped, "a new object");
}

#[test]
fn dewdrop_cure_returns_two_or_three_with_the_gift() {
    supported("Dewdrop Cure");
    let mut g = game_n(4);
    let small: Vec<ObjId> = ["Grizzly Bears", "Llanowar Elves", "Elvish Mystic"]
        .into_iter()
        .map(|c| graveyard(&mut g, 0, c))
        .collect();
    let big = graveyard(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Dewdrop Cure");
    act(&mut g, Action::Cast(c));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Target(obj(big))), "mana value 2 or less");
    run(
        &mut g,
        choose(small.iter().map(|&x| Action::Target(obj(x))).collect()),
    );
    let back = small
        .iter()
        .filter(|&&x| g.obj(x).zone == Zone::Battlefield)
        .count();
    assert_eq!(back, 2, "up to two without the gift");
    // With the gift: seat 2 draws first, then three come back.
    let mut g = game_n(4);
    let small: Vec<ObjId> = ["Grizzly Bears", "Llanowar Elves", "Elvish Mystic"]
        .into_iter()
        .map(|c| graveyard(&mut g, 0, c))
        .collect();
    let hands: Vec<usize> = (0..4).map(|q| g.players[q].hand.len()).collect();
    let c = hand(&mut g, 0, "Dewdrop Cure");
    act(&mut g, Action::CastKicked(c));
    let mut want: Vec<Action> = small.iter().map(|&x| Action::Target(obj(x))).collect();
    want.extend([Action::ChoosePlayer(2), Action::Target(Target::Player(2))]);
    run(&mut g, choose(want));
    assert!(
        small.iter().all(|&x| g.obj(x).zone == Zone::Battlefield),
        "up to three with the gift"
    );
    let now: Vec<usize> = (0..4).map(|q| g.players[q].hand.len()).collect();
    assert_eq!(now[2], hands[2] + 1, "the gift goes to the chosen opponent");
    assert_eq!((now[1], now[3]), (hands[1], hands[3]));
}

#[test]
fn power_conduit_removes_the_chosen_kind_for_a_charge_counter() {
    supported("Power Conduit");
    let mut g = game2();
    let pc = put(&mut g, 0, "Power Conduit");
    let ring = put(&mut g, 0, "Sol Ring");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 1, "Grizzly Bears");
    g.objects[foe.0 as usize].counters = 1;
    let l = g.legal_actions();
    assert!(
        !l.iter()
            .any(|a| matches!(a, Action::ActivateWith(x, _, _) if *x == pc)),
        "no counter on your permanents"
    );
    g.objects[bears.0 as usize].counters = 1;
    g.objects[bears.0 as usize].stun = 1;
    let l = g.legal_actions();
    assert!(l.contains(&Action::ActivateWith(pc, 0, bears)));
    assert!(
        !l.contains(&Action::ActivateWith(pc, 0, foe)),
        "a permanent you control"
    );
    act(&mut g, Action::ActivateWith(pc, 0, bears));
    let mut kinds = Vec::new();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(2)) {
            kinds = l.clone();
            return Action::Mode(2); // stun, not the first kind
        }
        pick(vec![obj(ring)])(g)
    });
    assert!(kinds.contains(&Action::Mode(0)), "the player names the kind");
    assert_eq!((g.obj(bears).stun, g.obj(bears).counters), (0, 1));
    assert_eq!(g.obj(ring).kind_counters, 1, "a charge counter");
    assert!(g.obj(pc).tapped);
}

#[test]
fn power_conduit_moves_a_charge_counter_into_a_plus_one_counter() {
    let mut g = game2();
    let pc = put(&mut g, 0, "Power Conduit");
    let ring = put(&mut g, 0, "Sol Ring");
    g.objects[ring.0 as usize].kind_counters = 1;
    let foe = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(pc, 1, ring));
    run(&mut g, pick(vec![obj(foe)]));
    assert_eq!(
        g.obj(ring).kind_counters,
        0,
        "removed from a noncreature permanent"
    );
    assert_eq!(g.obj(foe).counters, 1, "any target creature");
    assert!(g.obj(pc).tapped);
}

#[test]
fn every_lane_w5_mo_card_is_supported() {
    // Parked, one line per card (what's missing in bolt-core):
    // Hurkyl's Recall: [needs:other] return all artifacts target player OWNS (the bounce-all effects read "controls").
    // Soul Spike: [needs:cost] exile two black cards from hand instead of the mana cost (pitch_blue is blue only).
    // Stoic Sphinx: [needs:other] hexproof as long as you haven't cast a spell this turn (no such static condition).
    // Ancient Stirrings: [needs:other] look-and-take pick for a colorless card (no colorless Pick); the rest on the bottom in any order.
    // Halo Forager: [needs:cost][needs:zone-cast] may pay {X}, then a reflexive free cast of an instant or sorcery with mana value X from any graveyard, exiled after.
    // Graveyard Trespasser // Graveyard Glutton: [needs:other] daybound/nightbound (day and night).
    // Endbringer: [needs:other] "target creature can't attack or block this turn" (only can't-block grants exist).
    // Karn's Sylex: [needs:other] "players can't pay life to cast spells or to activate abilities that aren't mana abilities".
    // Split Up: [needs:other] destroy all untapped creatures (no untapped test in the mass effects).
    // Hidetsugu Consumes All // Vessel of the All-Consuming: [needs:count] the back's "dealt 10 or more damage to that player this turn, they lose the game".
    // Nourishing Shoal: [needs:cost] pitch a green card with mana value X (pitch_mv_is_x reads blue cards only).
    // Kozilek's Return: [needs:zone-cast] graveyard trigger on casting an Eldrazi creature spell with mana value 7+ (may exile it, 5 to each creature).
    // Chandra, Awakened Inferno: [needs:multiplayer][needs:other] +2 gives EACH opponent an emblem (EmblemForTarget is one player); −X's "exile instead" for planeswalkers.
    // Elixir of Immortality: [needs:other] shuffle the source permanent and your graveyard into the library.
    // Mount Doom: [needs:cost][needs:choice] sacrifice it and a legendary artifact; choose up to two creatures, destroy the rest.
    // Whispers of Emrakul: [needs:branch][needs:random] delirium turns one random discard into two.
    // Murderous Rider // Swift End: [needs:other] "when this creature dies, put it on the bottom of its owner's library" (no source-to-library-bottom effect).
    // Lord of Atlantis: [needs:other] "other Merfolk" lord over every player's Merfolk (LpJSubtypeCreatures includes the source).
    // Nishoba Brawler: [needs:count] domain power (basic land types among lands you control).
    // Lithomantic Barrage: [needs:branch] 5 damage instead if the target is white and/or blue.
    // Shape Anew: [needs:other] reveal until an artifact card, put it onto the battlefield, shuffle the rest in.
    // Chancellor of the Dross: [needs:other] reveal from the opening hand for a first-upkeep drain.
    // Satoru, the Infiltrator: [needs:other] enters trigger "if none of them were cast or no mana was spent to cast them".
    // Thought-Stalker Warlock: [needs:branch] if target opponent lost life this turn (no per-target life-lost condition).
    // Valley Flamecaller: [needs:other] +1 damage replacement for Lizards, Mice, Otters and Raccoons you control.
    // Veteran Survivor: [needs:count] three or more cards exiled with it for +3/+3 and hexproof.
    // Fomori Vault: [needs:count] look at the top X cards, X the artifacts you control.
    // Creeping Chill: [needs:other] trigger when it's put into your graveyard from your library (may exile it, drain 3).
    // Fanged Flames: [needs:other] "exile instead" for a planeswalker (ExileIfDiesThisTurn is creature-only).
    // Tezzeret the Seeker: [needs:other] −5 sets base 5/5 on artifact creatures too (NoncreatureArtifactsBecomeCreatures skips them).
    // Molten Rain: [needs:branch] 2 damage to the land's controller if that land was nonbasic.
    // Alpine Moon: [needs:choice] choose a nonbasic land card name; those lands lose their types and abilities.
    // Searing Blood: [needs:other] the delayed dies trigger can't reach that creature's controller (DelayedWhenSlotDiesThisTurn has no extra).
    // Scarscale Ritual: [needs:cost] additional cost "put a -1/-1 counter on a creature you control".
    // Shadow of Doubt: [needs:other] "players can't search libraries this turn".
    // Asmoranomardicadaistinaculdacar: [needs:cost] {B/R} if you discarded a card this turn; sacrifice two Foods; "deals 6 damage to itself".
    // Ovalchase Daredevil: [needs:zone-cast] graveyard trigger on an artifact you control entering (graveyard_triggers cover lands and creatures).
    // Zabaz, the Glimmerwasp: [needs:counters] modular and its +1 replacement.
    // Simulacrum Synthesizer: [needs:other] "another artifact you control with mana value 3 or greater enters" checked as it triggers (a triggering slot is re-checked on resolution and fizzles if that artifact left)
    // Specter's Shriek: [needs:branch] may choose a nonland card; exile a card from your hand if it was nonblack.
    // Brazen Borrower // Petty Theft: [needs:other] "can block only creatures with flying".
    // Sunfire Torch: [needs:other] granted attack trigger: may sacrifice the Equipment, reflexive 2 damage.
    // Sorin, Imperious Bloodlord: [needs:branch][needs:other] counter only on a Vampire; may sacrifice a Vampire (reflexive); Vampire card from hand.
    // Break Out: [needs:branch] a revealed creature onto the battlefield with haste if mana value 2 or less, else to hand.
    // Yggdrasil, Rebirth Engine: [needs:other] creature cards "exiled with" it from the library.
    // Mistcaller: [needs:other] until end of turn, nontoken creatures that weren't cast are exiled instead of entering.
    // Cheeky House-Mouse // Squeak By: [needs:other] "can't be blocked by creatures with power 3 or greater this turn".
    // Qasali Ambusher: [needs:cost][needs:zone-cast] free flash cast while a creature attacks you and you control a Forest and a Plains.
    // Path of Peril: [needs:cost] cleave switches what the sweep destroys (only Wash Away's counter reads cleave).
    // Amulet of Safekeeping: [needs:other] trigger when you (the player) become a target; "creature tokens get -1/-0" for every player.
    // Cosi's Trickster: [needs:keyword-trigger] whenever an opponent shuffles their library.
    // Enhanced Surveillance: [needs:other] surveil looks at two more cards.
    // Cease // Desist: [needs:other] optional graveyard-card slots before a mandatory target player (same_graveyard reads slot 0).
    // Aloe Alchemist: [needs:keyword-trigger] "when this card becomes plotted".
    // Mistveil Plains: [needs:other] activate only if you control two or more white permanents.
    // Crime // Punishment: [needs:other] a "creature or enchantment card" graveyard target; Punishment is an {X} split half.
    // Jack-o'-Lantern: [needs:zone-cast] a mana ability activated from the graveyard.
    for name in bolt_cards::scripts::W5_MO_SCRIPTED {
        supported(name);
    }
}
