//! Cards push 5, lane H. Scripts in src/scripts/w5_h.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Library);
    let lib = &mut g.players[p].library;
    lib.retain(|&x| x != id);
    lib.push(id);
    id
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// Passes until `step` with an empty stack and priority (no attacks or blocks), answering with `f`.
fn drive(g: &mut Game, step: Step, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != step || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers, answering with `f`.
fn attack(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// `attack`, then the rest of combat with no blocks, to the second main phase.
fn combat(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    attack(g, who, &mut f);
    drive(g, Step::Main2, f);
}

fn lands(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    named(g, p, name)
}

// ---- batch 1 ----

#[test]
fn alchemists_retrieval_bounces_yours_or_cleaved_anything() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Alchemist's Retrieval");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&mine) && !t.contains(&theirs), "uncleaved: yours only");
    act(&mut g, Action::Target(obj(mine)));
    settle(&mut g);
    assert_eq!(zone(&g, mine), Zone::Hand);
    let c2 = hand(&mut g, 0, "Alchemist's Retrieval");
    act(&mut g, Action::CastAlternative(c2));
    assert!(object_targets(&g).contains(&theirs), "cleaved: anyone's");
    act(&mut g, Action::Target(obj(theirs)));
    settle(&mut g);
    assert!(g.players[1].hand.contains(&theirs));
}

#[test]
fn tinkers_tote_makes_two_gnomes_and_sacrifices_for_life() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Tinker's Tote");
    cast_with(&mut g, c, first);
    let gnomes = tokens(&g, 0, "Gnome");
    assert_eq!(gnomes.len(), 2);
    let t = g.types_of(gnomes[0]);
    assert!(t.artifact && t.creature);
    assert_eq!((g.power(gnomes[0]), g.toughness(gnomes[0])), (1, 1));
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 43);
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn kami_of_false_hope_prevents_combat_damage() {
    let mut g = game2();
    let kami = put(&mut g, 0, "Kami of False Hope");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(kami, 0));
    settle(&mut g);
    assert_eq!(zone(&g, kami), Zone::Graveyard);
    combat(&mut g, &[(bears, 1)], first);
    assert_eq!(life(&g)[1], 40);
}

#[test]
fn ransack_the_lab_takes_one_of_three() {
    let mut g = game2();
    let t: Vec<ObjId> = (0..3).map(|_| top(&mut g, 0, "Plains")).collect();
    let c = hand(&mut g, 0, "Ransack the Lab");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        assert!(!g.legal_actions().contains(&Action::No), "one must be taken");
        Action::Pick(t[2])
    });
    let z: Vec<Zone> = t.iter().map(|&x| zone(&g, x)).collect();
    assert_eq!(z, vec![Zone::Graveyard, Zone::Graveyard, Zone::Hand]);
}

#[test]
fn jori_en_draws_on_the_second_spell_only() {
    let mut g = game2();
    put(&mut g, 0, "Jori En, Ruin Diver");
    let o: Vec<ObjId> = (0..3).map(|_| hand(&mut g, 0, "Ornithopter")).collect();
    let n = hand_len(&g, 0);
    cast_with(&mut g, o[0], first);
    assert_eq!(hand_len(&g, 0), n - 1);
    cast_with(&mut g, o[1], first);
    assert_eq!(hand_len(&g, 0), n - 1, "second spell: a card drawn");
    cast_with(&mut g, o[2], first);
    assert_eq!(hand_len(&g, 0), n - 2, "third: none");
}

#[test]
fn slickshot_show_off_pumps_on_noncreature_spells_and_plots() {
    let mut g = game2();
    let s = put(&mut g, 0, "Slickshot Show-Off");
    let o = hand(&mut g, 0, "Ornithopter");
    cast_with(&mut g, o, first);
    assert_eq!(g.power(s), 1, "a creature spell");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    assert_eq!(g.power(s), 3);
    let p = hand(&mut g, 0, "Slickshot Show-Off");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(zone(&g, p), Zone::Exile, "plotted");
    assert!(!g.legal_actions().contains(&Action::Cast(p)), "not this turn");
    turn_of(&mut g, 5, 0);
    assert!(g.legal_actions().contains(&Action::Cast(p)));
}

#[test]
fn candelabra_of_tawnos_untaps_x_lands() {
    let mut g = game2();
    let c = put(&mut g, 0, "Candelabra of Tawnos");
    let forests = lands(&g, 0, "Forest");
    for &f in &forests {
        g.objects[f.0 as usize].tapped = true;
    }
    for p in ["Plains", "Island", "Swamp", "Mountain"] {
        for x in lands(&g, 0, p) {
            g.objects[x.0 as usize].tapped = true;
        }
    }
    // Two untapped lands left to pay X = 2.
    g.objects[forests[0].0 as usize].tapped = false;
    g.objects[forests[1].0 as usize].tapped = false;
    let x = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::ActivateX { id, x: 2, .. } if *id == c))
        .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
    act(&mut g, x);
    let want = vec![obj(forests[2]), obj(forests[3])];
    run(&mut g, pick(want));
    assert!(g.obj(c).tapped);
    assert!(!g.obj(forests[2]).tapped && !g.obj(forests[3]).tapped);
    assert!(g.obj(forests[4]).tapped);
}

#[test]
fn dromars_cavern_returns_a_land_and_taps_for_three_colors() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Dromar's Cavern");
    let plains = lands(&g, 0, "Plains").len();
    act(&mut g, Action::PlayLand(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(x) | Action::Target(Target::Object(x)) if g.def_of(*x).name == "Plains"))
            .or_else(|| l.iter().copied().find(|a| *a == Action::Yes))
            .unwrap_or(l[0])
    });
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(lands(&g, 0, "Plains").len(), plains - 1);
    let m = g.def_of(c).mana.expect("mana");
    assert_eq!(
        m,
        bolt_core::ManaSource::of(&[
            bolt_core::Color::White,
            bolt_core::Color::Blue,
            bolt_core::Color::Black
        ])
    );
}

// ---- batch 2 ----

/// Passes to seat `q`'s turn `turn`, first main phase, answering every decision with `f`.
fn play_to(g: &mut Game, turn: u32, q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

#[test]
fn crystal_shard_bounces_unless_its_controller_pays() {
    let mut g = game2();
    let shard = put(&mut g, 0, "Crystal Shard");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(shard, 1));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Target(obj(bears)), Action::Yes]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(zone(&g, bears), Zone::Battlefield, "{{1}} paid");
    assert!(g.obj(shard).tapped);
    g.objects[shard.0 as usize].tapped = false;
    act(&mut g, Action::Activate(shard, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Target(obj(bears)), Action::No]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert!(g.players[1].hand.contains(&bears), "not paid");
}

#[test]
fn thicket_crasher_gives_other_elementals_trample() {
    let mut g = game2();
    let c = put(&mut g, 0, "Thicket Crasher");
    let fe = put(&mut g, 0, "Fire Elemental");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Fire Elemental");
    assert!(g.keywords(c).has(Keywords::TRAMPLE));
    assert!(g.keywords(fe).has(Keywords::TRAMPLE));
    assert!(!g.keywords(bears).has(Keywords::TRAMPLE));
    assert!(!g.keywords(theirs).has(Keywords::TRAMPLE));
}

#[test]
fn replenish_returns_every_enchantment_card() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Rhystic Study");
    let b = graveyard(&mut g, 0, "Glorious Anthem");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Glorious Anthem");
    let c = hand(&mut g, 0, "Replenish");
    cast_with(&mut g, c, first);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Battlefield, Zone::Battlefield));
    assert_eq!(
        (zone(&g, bears), zone(&g, theirs)),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn the_mightstone_and_weakstone_draws_or_shrinks_and_makes_artifact_mana() {
    let mut g = game2();
    let m = hand(&mut g, 0, "The Mightstone and Weakstone");
    let n = hand_len(&g, 0);
    cast_with(&mut g, m, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(0)) {
            Action::Mode(0)
        } else {
            l[0]
        }
    });
    assert_eq!(hand_len(&g, 0), n - 1 + 2);
    let d = g.def_of(m);
    assert!(d.zones.mana_not_for_nonartifact_spells && d.mana_amount == 2);
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let m = hand(&mut g, 0, "The Mightstone and Weakstone");
    cast_with(&mut g, m, |g| {
        let l = g.legal_actions();
        [Action::Mode(1), Action::Target(obj(angel))]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

#[test]
fn kazuuls_fury_flings_the_sacrificed_creatures_power() {
    let mut g = game2();
    let fe = put(&mut g, 0, "Fire Elemental");
    let c = hand(&mut g, 0, "Kazuul's Fury // Kazuul's Cliffs");
    act(&mut g, Action::CastWith(c, fe));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(zone(&g, fe), Zone::Graveyard);
    assert_eq!(life(&g)[1], 35);
    let back = g.def_of(c).back.as_ref().expect("Kazuul's Cliffs");
    assert!(back.enters_tapped && back.types.land);
}

#[test]
fn spitting_spider_pings_every_flier() {
    let mut g = game2();
    let sp = put(&mut g, 0, "Spitting Spider");
    let birds = put(&mut g, 1, "Birds of Paradise");
    let angel = put(&mut g, 0, "Serra Angel");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if *x == sp))
        .expect("the ability");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands - 1);
    assert_eq!(zone(&g, birds), Zone::Graveyard);
    assert_eq!(g.obj(angel).damage, 1);
    assert_eq!((g.obj(bears).damage, g.obj(sp).damage), (0, 0));
}

#[test]
fn longstalk_brawl_fights_and_grows_if_the_gift_was_promised() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Longstalk Brawl");
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![obj(mine), obj(elves)]));
    assert_eq!(zone(&g, elves), Zone::Graveyard);
    assert_eq!((counters(&g, mine), g.obj(mine).damage), (0, 1));
    assert!(tokens(&g, 1, "Fish").is_empty(), "no gift");
    // Four players: the gift goes to the opponent chosen, seat 2.
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Longstalk Brawl");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [
            Action::ChoosePlayer(2),
            Action::Target(obj(mine)),
            Action::Target(obj(theirs)),
        ]
        .into_iter()
        .find(|a| l.contains(a))
        .unwrap_or(l[0])
    });
    assert_eq!(counters(&g, mine), 1);
    assert_eq!(zone(&g, mine), Zone::Battlefield);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    let fish = tokens(&g, 2, "Fish");
    assert_eq!(fish.len(), 1);
    assert!(g.obj(fish[0]).tapped);
    assert!(tokens(&g, 1, "Fish").is_empty() && tokens(&g, 3, "Fish").is_empty());
}

#[test]
fn luminarch_ascension_counts_each_opponents_end_step_without_life_loss() {
    let mut g = multi(4);
    let la = put(&mut g, 0, "Luminarch Ascension");
    play_to(&mut g, 7, 0, yes_or_first);
    assert_eq!(g.obj(la).quest, 3, "seats 1, 2 and 3's end steps, not seat 0's");
    assert!(
        !g.legal_actions().contains(&Action::Activate(la, 0)),
        "three counters"
    );
    // Seat 0 loses life on seat 1's turn: no counter at that end step.
    play_to(&mut g, 8, 1, yes_or_first);
    let shock = hand(&mut g, 1, "Shock");
    act(&mut g, Action::Cast(shock));
    run(&mut g, pick(vec![Target::Player(0)]));
    play_to(&mut g, 9, 2, yes_or_first);
    assert_eq!(g.obj(la).quest, 3);
    play_to(&mut g, 11, 0, yes_or_first);
    assert_eq!(g.obj(la).quest, 5, "seats 2 and 3's end steps");
    act(&mut g, Action::Activate(la, 0));
    settle(&mut g);
    let angels = tokens(&g, 0, "Angel");
    assert_eq!(angels.len(), 1);
    assert_eq!((g.power(angels[0]), g.toughness(angels[0])), (4, 4));
    assert!(g.keywords(angels[0]).has(Keywords::FLYING));
}

#[test]
fn troi_makes_a_faerie_per_card_opponents_draw_on_your_turn() {
    let mut g = multi(4);
    put(&mut g, 0, "Troi, Winging It");
    let v = hand(&mut g, 0, "Vision Skeins");
    cast_with(&mut g, v, first);
    let f = tokens(&g, 0, "Faerie");
    assert_eq!(f.len(), 6, "three opponents, two cards each");
    assert!(g.keywords(f[0]).has(Keywords::FLYING));
    assert_eq!(g.def_of(f[0]).colors, [false, true, false, false, false]);
    turn_of(&mut g, 4, 1);
    let v = hand(&mut g, 1, "Vision Skeins");
    cast_with(&mut g, v, first);
    assert_eq!(tokens(&g, 0, "Faerie").len(), 6, "not on an opponent's turn");
}

#[test]
fn magistrates_scepter_charges_and_takes_an_extra_turn() {
    let mut g = game2();
    let s = put(&mut g, 0, "Magistrate's Scepter");
    assert!(
        !g.legal_actions().contains(&Action::Activate(s, 1)),
        "no counters"
    );
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(g.obj(s).kind_counters, 1);
    g.objects[s.0 as usize].kind_counters = 3;
    g.objects[s.0 as usize].tapped = false;
    act(&mut g, Action::Activate(s, 1));
    settle(&mut g);
    assert_eq!(g.obj(s).kind_counters, 0);
    assert_eq!(g.extra_turns, vec![0]);
}

// ---- batch 3 ----

/// Manual mana for seat 0: taps `n` of each named land for color `c` (WUBRG 0-4) into the pool
/// (what was spent is then exact, as pg_d1's Wistfulness tests).
fn pool(g: &mut Game, lands: &[(&str, usize, u8)]) {
    g.manual_mana[0] = true;
    for &(name, n, c) in lands {
        for l in named(g, 0, name).into_iter().take(n) {
            act(g, Action::TapForMana(l, c));
        }
    }
}

/// The first legal action naming `x` (a pick, discard or target), else `fallback`.
fn about(g: &Game, x: ObjId, fallback: Action) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(y) | Action::Discard(y) | Action::Target(Target::Object(y)) if *y == x))
        .unwrap_or(if l.contains(&fallback) { fallback } else { l[0] })
}

#[test]
fn rot_tide_gargantua_exploits_and_each_opponent_sacrifices() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Rot-Tide Gargantua");
    cast_with(&mut g, c, |g| about(g, mine, Action::Yes));
    assert_eq!(zone(&g, mine), Zone::Graveyard, "exploited");
    assert_eq!(zone(&g, c), Zone::Battlefield);
    for t in theirs {
        assert_eq!(zone(&g, t), Zone::Graveyard, "every opponent sacrificed");
    }
}

#[test]
fn aerid_konstrari_makes_heartwoods_and_pumps_per_artifact() {
    let mut g = game2();
    let a = hand(&mut g, 0, "Aerid Konstrari");
    cast_with(&mut g, a, first);
    assert_eq!(tokens(&g, 0, "Heartwood").len(), 1);
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Heartwood").len(), 2);
    assert_eq!(g.power(a), 5 + 2, "two artifacts");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(a)]));
    assert_eq!(zone(&g, a), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Heartwood").len(), 3, "dies: another");
}

#[test]
fn deceit_bounces_for_blue_and_strips_for_black() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let theirs = hand(&mut g, 1, "Grizzly Bears");
    pool(&mut g, &[("Plains", 4, 0), ("Island", 2, 1)]);
    let c = hand(&mut g, 0, "Deceit");
    cast_with(&mut g, c, |g| about(g, ring, Action::Yes));
    assert!(g.players[1].hand.contains(&ring), "{{U}}{{U}}: bounced");
    assert!(g.players[1].hand.contains(&theirs), "no {{B}}{{B}}: no discard");
    assert_eq!(zone(&g, c), Zone::Battlefield);
    // Four players, {B}{B}: seat 2 discards the card chosen.
    let mut g = multi(4);
    let bears = hand(&mut g, 2, "Grizzly Bears");
    hand(&mut g, 2, "Plains");
    let ring = put(&mut g, 1, "Sol Ring");
    pool(&mut g, &[("Plains", 4, 0), ("Swamp", 2, 2)]);
    let c = hand(&mut g, 0, "Deceit");
    cast_with(&mut g, c, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(2))) {
            Action::Target(Target::Player(2))
        } else {
            about(g, bears, Action::No)
        }
    });
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, ring), Zone::Battlefield, "no {{U}}{{U}}");
    // Evoked, it's sacrificed.
    let mut g = game2();
    let c = hand(&mut g, 0, "Deceit");
    pool(&mut g, &[("Island", 2, 1)]);
    act(&mut g, Action::CastAlternative(c));
    run(&mut g, no_or_first);
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn risk_factor_lets_the_target_opponent_choose_at_four_seats() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Risk Factor");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, |g| {
        let l = g.legal_actions();
        [Action::Target(Target::Player(2)), Action::Yes]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    assert_eq!(hand_len(&g, 0), n - 1);
    let c = hand(&mut g, 0, "Risk Factor");
    cast_with(&mut g, c, |g| {
        let l = g.legal_actions();
        [Action::Target(Target::Player(2)), Action::No]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    assert_eq!(hand_len(&g, 0), n - 1 + 3);
    // Jump-start from the graveyard, discarding a card; then it's exiled.
    hand(&mut g, 0, "Plains");
    let h = hand_len(&g, 0);
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::CastFromGraveyardAs(x, _) if *x == c))
        .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
    act(&mut g, a);
    // The cost's card is picked, then the cast goes ahead (w3c_e's escape test).
    let p = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Pick(_)))
        .expect("a card to discard");
    act(&mut g, p);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Target(Target::Player(1)), Action::Yes]
            .into_iter()
            .find(|a| l.contains(a))
            .or_else(|| l.iter().copied().find(|a| matches!(a, Action::Pick(_))))
            .unwrap_or_else(|| panic!("{:?} {:?}", g.decision, l))
    });
    assert_eq!(hand_len(&g, 0), h - 1, "a card discarded");
    assert_eq!(zone(&g, c), Zone::Exile);
    assert_eq!(life(&g)[1], 36);
}

#[test]
fn writhing_chrysalis_makes_spawn_on_cast_and_grows_on_eldrazi_sacrifices() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Writhing Chrysalis");
    assert_eq!(g.def_of(c).colors, [false; 5], "devoid");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 2, "on cast");
    assert_eq!(zone(&g, c), Zone::Battlefield);
    g.manual_mana[0] = true;
    let spawn = tokens(&g, 0, "Eldrazi Spawn");
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) | Action::TapForMana(x, _) if *x == spawn[0]))
        .expect("the spawn's mana ability");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(counters(&g, c), 1);
}

#[test]
fn bebop_and_rocksteady_sacrifice_a_permanent_unless_you_discard() {
    let mut g = game2();
    let b = put(&mut g, 0, "Bebop & Rocksteady");
    let card = hand(&mut g, 0, "Plains");
    let perms = g.permanents(0).count();
    attack(&mut g, &[(b, 1)], |g| about(g, card, Action::Yes));
    assert_eq!(zone(&g, card), Zone::Graveyard, "discarded");
    assert_eq!(g.permanents(0).count(), perms);
    drive(&mut g, Step::Main2, first);
    play_to(&mut g, 5, 0, first);
    let perms = g.permanents(0).count();
    attack(&mut g, &[(b, 1)], no_or_first);
    assert_eq!(g.permanents(0).count(), perms - 1, "sacrificed one");
}

#[test]
fn jailbreak_scheme_grows_and_tucks_by_spree() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Jailbreak Scheme");
    act(&mut g, Action::CastModal(c, 2));
    let mut order = vec![obj(angel), obj(bears)];
    run(&mut g, move |g| {
        let l = g.legal_actions();
        match order.last() {
            Some(&t) if l.contains(&Action::Target(t)) => {
                order.pop();
                Action::Target(t)
            }
            _ => l[0],
        }
    });
    assert_eq!(counters(&g, bears), 1);
    assert!(g.keywords(bears).has(Keywords::UNBLOCKABLE));
    assert_eq!(zone(&g, angel), Zone::Library);
    assert!(g.players[1].library.contains(&angel));
}

// ---- batch 4 ----

#[test]
fn lluwen_enters_prepared_and_reprepares_from_the_graveyard() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Lluwen, Exchange Student // Pest Friend");
    cast_with(&mut g, l, first);
    assert!(g.is_prepared(l));
    act(&mut g, Action::CastOmen(l));
    settle(&mut g);
    let pests = tokens(&g, 0, "Pest");
    assert_eq!(pests.len(), 1);
    assert_eq!(g.def_of(pests[0]).colors, [false, false, true, false, true]);
    assert!(!g.is_prepared(l));
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if *x == l))
        .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
    act(&mut g, a);
    run(&mut g, |g| about(g, bears, Action::Yes));
    assert_eq!(zone(&g, bears), Zone::Exile);
    assert!(g.is_prepared(l));
}

#[test]
fn nazgul_battle_mace_annihilates_and_steals_at_four_seats() {
    const MACE: &str = "Nazg\u{fb}l Battle-Mace // Nazg\u{fb}l Battle-Mace";
    let mut g = multi(4);
    let mace = put(&mut g, 0, MACE);
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(mace, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert!(g.keywords(bears).has(Keywords::MENACE.with(Keywords::DEATHTOUCH)));
    let counts: Vec<usize> = (0..4).map(|p| g.permanents(p).count()).collect();
    attack(&mut g, &[(bears, 2)], no_or_first);
    assert_eq!(g.permanents(2).count(), counts[2] - 1, "seat 2 sacrificed one");
    assert!(
        g.permanents(0).any(|x| g.obj(x).owner == 2),
        "and didn't pay 3 life"
    );
    assert_eq!(life(&g)[2], 40);
    assert_eq!(
        (g.permanents(1).count(), g.permanents(3).count()),
        (counts[1], counts[3])
    );
}

#[test]
fn every_lane_w5_h_card_is_supported() {
    // Parked (card-only isn't enough):
    // Worldwalker Helm: [needs:other] artifact-token creation replacement (an additional Map token); copy of target artifact token you control
    // Zombie Trailblazer: [needs:other][needs:choice] "target land becomes a Swamp until end of turn"; "tap an untapped Zombie you control" may tap itself, but `tap_untapped` excludes the source and the engine picks
    // Urabrask's Forge: [needs:counters][needs:token=X/1 red Phyrexian Horror creature with trample and haste] oil counter count as X, sacrificed at the next end step
    // Drafna, Founder of Lat-Nam: [needs:copy] copy target artifact spell you control (the copy becomes a token)
    // Nylea's Intervention: [needs:count] search for up to X land cards
    // Sanctuary Warden: [needs:counters][needs:choice] "remove a counter from a creature or planeswalker you control. If you do" (any kind, the player's choice)
    // Angel of Condemnation: [needs:cost] "Exert this creature" as an activation cost
    // Nicol Bolas, God-Pharaoh: [needs:other] +1: each opponent exiles two cards from their hand (their choice)
    // Fugitive Droid: [needs:branch][needs:other] unblockable if an artifact entered under your control this turn; "spell that targets an artifact or creature you control" filter
    // Celestial Reunion: [needs:cost][needs:choice] optional behold-two-of-a-chosen-type additional cost
    // Toby, Beastie Befriender: [needs:token=4/4 white Beast creature with "This token can't attack or block alone."][needs:count] creature tokens fly with four or more creature tokens
    // Lich Lord of Unx: [needs:token=1/1 blue and black Zombie Wizard creature]
    // Dyadrine, Synthesis Amalgam: [needs:counters] enters with counters equal to the mana spent; "remove a +1/+1 counter from each of two creatures you control. If you do"
    // Loki, God of Mischief: [needs:keyword-trigger] a player or permanent becomes the target of an ability you control, once each turn
    // Doom Reigns Supreme: [needs:counters][needs:zone-cast] plan counters, "when the fifth plan counter is put", free casts from the opponent's exiled five
    // Carnage, Crimson Chaos: [needs:other][needs:zone-cast] reanimated creature gains two abilities; mayhem
    // Diamond Weapon: [needs:cost] {1} less for each permanent card in your graveyard; combat damage to itself prevented
    // Venom, Deadly Devourer: [needs:other] reflexive "when you do" with a second target and X the exiled card's toughness
    // Patrician Geist: [needs:cost] spells you cast from your graveyard cost {1} less
    // Mindsplice Apparatus: [needs:cost][needs:counters] instant and sorcery discount per oil counter
    // Mystic Reflection: [needs:copy] the next creatures or planeswalkers to enter this turn enter as copies
    // Winding Canyons: [needs:other] creature spells (only) as though they had flash this turn
    // Fecund Greenshell: [needs:keyword-trigger][needs:count] "this or another creature you control with toughness greater than its power enters"; +2/+2 with ten or more lands
    // Zanarkand, Ancient Metropolis // Lasting Fayth: [needs:count][needs:zone-cast] Hero token with a +1/+1 counter per land you control; playing the land from the Adventure's exile
    // Agrus Kos, Spirit of Justice: [needs:branch] "If it's suspected, exile it. Otherwise, suspect it."
    // Venat, Heart of Hydaelyn // Hydaelyn, the Mothercrystal: [needs:other][needs:branch] back: the target gains indestructible until your next turn; "if that creature is legendary"
    // Summoner's Grimoire: [needs:other] granted attack trigger: a creature card from hand, an enchantment one tapped and attacking
    // War's Toll: [needs:keyword-trigger][needs:multiplayer] an opponent taps a land for mana; "all creatures that opponent controls attack"
    // Tamiyo, the Moon Sage: [needs:keyword-trigger] emblem: "Whenever a card is put into your graveyard from anywhere, you may return it to your hand"
    // Liliana, the Last Hope: [needs:multiplayer] PumpUntilYourNextTurn ends at the next turn (alternating turns): at 4 seats the -2/-1 ended on seat 1's turn
    // Night Dealings: [needs:counters] theft counters equal to damage; remove X as a cost
    // The Brothers' War: [needs:multiplayer][needs:choice] two target players attack each other until your next turn; "any other target"
    // Get Out: [needs:other] "creature or enchantment spell" filter; "one or two target creatures and/or enchantments you own"
    // The Final Days: [needs:branch][needs:count][needs:token=2/2 black Horror creature] X tokens if cast from a graveyard
    // Herigast, Erupting Nullkite: [needs:cost] emerge, granted to each creature spell
    // Witch's Oven: [needs:branch] two Foods if the sacrificed creature's toughness was 4 or greater
    // Madame Null, Power Broker: [needs:cost] pay life equal to the entering creature's power
    // Ognis, the Dragon's Lash: [needs:keyword-trigger] a creature you control with haste attacks
    // Shadow the Hedgehog: [needs:keyword-trigger][needs:other] dies trigger for creatures with flash or haste; split second if artifact mana was spent
    // Falco Spara, Pactweaver: [needs:zone-cast][needs:cost] cast from the top of your library by removing a counter
    // Minsc & Boo, Timeless Heroes: [needs:token=Boo, a legendary 1/1 red Hamster creature with trample and haste][needs:branch] "If the sacrificed creature was a Hamster"
    // Lieutenant Commander Data: [needs:cost] remove three counters from among creatures you control, itself included
    // Baron Helmut Zemo: [needs:keyword-trigger][needs:copy] black spell from your hand; boast copies
    // Snarling Gorehound: [needs:keyword-trigger] ANOTHER creature you control with power 2 or less enters (W3cH's includes the source)
    // Invasion of Zendikar // Awakened Skyclave: [needs:other] back face is a land in addition to its other types while on the battlefield
    // Lae'zel's Acrobatics: [needs:random] d20
    // Dredger's Insight: [needs:keyword-trigger] one or more artifact and/or creature cards leave your graveyard
    // Officious Interrogation: [needs:cost][needs:count] {W}{U} more per target beyond the first; investigate per creature those players control
    // Emeritus of Truce // Swords to Plowshares: [needs:branch] "if an opponent controls more creatures than you"
    // Syr Vondam, Sunstar Exemplar: [needs:keyword-trigger] another creature you control dies or is put into exile; leaves while its power is 4 or greater
    // Thrull Parasite: [needs:choice] remove a counter of the player's choice of kind from target nonland permanent
    // Petrified Hamlet: [needs:other] choose a land card name; stop activated abilities; grant "{T}: Add {C}."
    // Tony Stark // The Invincible Iron Man: [needs:other] back: put an artifact card from hand onto the battlefield and attach it if it's an Equipment
    // Memories Returning: [needs:choice][needs:multiplayer] alternating picks with a chosen opponent
    // Rewrite History: [needs:counters] plan counters; "when the fourth plan counter is put"
    // Iron Man Armor: [needs:count][needs:other] becomes a 0/0 Construct Hero with +1/+1 per artifact you control if it isn't a creature
    // Balin, Loremaster: [needs:count][needs:branch] draw X equal to the cards discarded; enduring story
    // Roads Go Ever, Ever On: [needs:other] cards exiled with the Saga to hand; IV: per-attack trigger this turn counting Plains
    // Moment of Glory: [needs:branch] "If this spell was cast from a graveyard"
    for name in bolt_cards::scripts::W5_H_SCRIPTED {
        supported(name);
    }
}
