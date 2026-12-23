//! Cards push 3, desktop lane D5. Scripts in src/scripts/w3_d5.rs. Helpers copied from
//! tests/trc_tb.rs.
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

#[test]
fn every_lane_w3_d5_card_is_supported() {
    for name in bolt_cards::scripts::W3_D5_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => first(g),
    };
    act(g, a);
}

/// Seat 0 attacks seat `q` with `attackers` (no blocks), through combat damage, answering every
/// choice with `answer`.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize, mut answer: impl FnMut(&Game) -> Action) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        match g.pending {
            Pending::Decide(_) | Pending::ChooseTarget(_) => {
                let a = answer(g);
                act(g, a);
            }
            _ => step(g),
        }
    }
    for &x in attackers {
        if g.multi_combat {
            act(g, Action::AttackPlayer(x, q));
        } else {
            act(g, Action::Attack(x));
        }
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        match g.pending {
            Pending::Decide(_) | Pending::ChooseTarget(_) => {
                let a = answer(g);
                act(g, a);
            }
            _ => step(g),
        }
    }
}

/// On to the next turn's first main phase, through this turn's cleanup.
fn next_turn(g: &mut Game) {
    let t = g.turn;
    advance(g, |g| {
        g.turn > t && g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(g.active)
    });
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

// ---- Batch 1 ----

#[test]
fn deathbringer_thoctar_grows_on_deaths_and_shoots_its_counters() {
    let mut g = game2();
    let t = put(&mut g, 0, "Deathbringer Thoctar");
    let bears = put(&mut g, 1, "Grizzly Bears");
    assert!(!legal(&g, Action::Activate(t, 0)), "no counter to remove");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(bears))) {
            Action::Target(Target::Object(bears))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(counters(&g, t), 1);
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!((counters(&g, t), life(&g)[1]), (0, 39));
    // "You may": declined.
    let bears = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(bears))) {
            Action::Target(Target::Object(bears))
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(counters(&g, t), 0);
}

#[test]
fn nekrataal_destroys_a_nonartifact_nonblack_creature() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let ghoul = put(&mut g, 1, "Hungry Ghoul");
    let memnite = put(&mut g, 1, "Memnite");
    let n = hand(&mut g, 0, "Nekrataal");
    cast_with(&mut g, n, |g| {
        assert_eq!(object_targets(g), vec![bears], "not black, not an artifact");
        first(g)
    });
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(ghoul).zone, Zone::Battlefield);
    assert_eq!(g.obj(memnite).zone, Zone::Battlefield);
    assert!(g.keywords(n).has(Keywords::FIRST_STRIKE));
}

#[test]
fn leatherhead_grows_your_whole_team_as_it_attacks() {
    let mut g = game2();
    let l = put(&mut g, 0, "Leatherhead, Iron Gator");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[l], 1, first);
    assert_eq!(
        (counters(&g, l), counters(&g, bears), counters(&g, theirs)),
        (2, 2, 0)
    );
    assert_eq!(life(&g)[1], 40 - 7);
    assert!(g.keywords(l).has(Keywords::TRAMPLE) && g.keywords(l).has(Keywords::HASTE));
}

#[test]
fn magus_of_the_disk_enters_tapped_and_blows_everything_up() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Magus of the Disk");
    cast_with(&mut g, m, first);
    assert!(g.obj(m).tapped);
    g.objects[m.0 as usize].tapped = false;
    g.objects[m.0 as usize].since_turn = 0;
    let gone = [
        put(&mut g, 1, "Grizzly Bears"),
        put(&mut g, 1, "Sol Ring"),
        put(&mut g, 0, "Glorious Anthem"),
        m,
    ];
    let lands = g.permanents(1).filter(|&x| g.types_of(x).land).count();
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    for x in gone {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    assert_eq!(g.permanents(1).filter(|&x| g.types_of(x).land).count(), lands);
}

#[test]
fn quandrix_apprentice_may_take_a_land_from_the_top_three() {
    for take in [true, false] {
        let mut g = game2();
        put(&mut g, 0, "Quandrix Apprentice");
        let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
        let island = g.add_card(0, cid("Island"), Zone::Library);
        let shock = hand(&mut g, 0, "Shock");
        let mut asked = false;
        cast_with(&mut g, shock, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Pick(island)) && !l.contains(&Action::Pick(bears)) {
                asked = true;
                return if take {
                    Action::Pick(island)
                } else {
                    *l.iter().find(|a| !matches!(a, Action::Pick(_))).unwrap()
                };
            }
            if l.contains(&Action::Target(Target::Player(1))) {
                return Action::Target(Target::Player(1));
            }
            l[0]
        });
        assert!(asked);
        assert_eq!(g.obj(island).zone, if take { Zone::Hand } else { Zone::Library });
        assert_eq!(g.obj(bears).zone, Zone::Library);
        let left = if take { 2 } else { 3 };
        let bottom: Vec<ObjId> = g.players[0].library[..left].to_vec();
        assert!(bottom.contains(&bears), "the rest went to the bottom");
    }
}

#[test]
fn undermine_counters_a_spell_and_costs_its_controller_three() {
    let mut g = game2();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let u = hand(&mut g, 1, "Undermine");
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(u));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![37, 40]);
}

#[test]
fn salt_marsh_enters_tapped_and_makes_blue_or_black() {
    let mut g = game_with(2, 0);
    g.manual_mana[0] = true;
    let m = hand(&mut g, 0, "Salt Marsh");
    act(&mut g, Action::PlayLand(m));
    settle(&mut g);
    assert!(g.obj(m).tapped);
    g.objects[m.0 as usize].tapped = false;
    assert!(legal(&g, Action::TapForMana(m, 1)) && legal(&g, Action::TapForMana(m, 2)));
    assert!(!legal(&g, Action::TapForMana(m, 0)) && !legal(&g, Action::TapForMana(m, 4)));
}

#[test]
fn zendikar_incarnate_has_power_equal_to_your_lands() {
    let mut g = game_with(2, 1);
    let z = put(&mut g, 0, "Zendikar Incarnate");
    assert_eq!((g.power(z), g.toughness(z)), (5, 4));
    put(&mut g, 0, "Forest");
    put(&mut g, 1, "Forest");
    assert_eq!((g.power(z), g.toughness(z)), (6, 4));
}

#[test]
fn geralfs_mindcrusher_mills_five_and_comes_back_once() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Geralf's Mindcrusher");
    let mill = |g: &Game| {
        let l = g.legal_actions();
        let p = Action::Target(Target::Player(1));
        if l.contains(&p) {
            p
        } else {
            l[0]
        }
    };
    cast_with(&mut g, m, mill);
    assert_eq!(g.players[1].graveyard.len(), 5);
    for (n, zone, milled) in [(1, Zone::Battlefield, 10), (2, Zone::Graveyard, 10)] {
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, |g| {
            let t = Action::Target(Target::Object(m));
            if g.legal_actions().contains(&t) {
                t
            } else {
                mill(g)
            }
        });
        assert_eq!(g.obj(m).zone, zone, "death {n}");
        assert_eq!(g.players[1].graveyard.len(), milled);
        if n == 1 {
            assert_eq!(counters(&g, m), 1);
        }
    }
}

#[test]
fn hieroglyphic_illumination_draws_two_or_cycles() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Hieroglyphic Illumination");
    let n = hand_len(&g, 0);
    cast_with(&mut g, h, first);
    assert_eq!(hand_len(&g, 0), n + 1);
    let h = hand(&mut g, 0, "Hieroglyphic Illumination");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), g.obj(h).zone), (n, Zone::Graveyard));
}

#[test]
fn sygg_may_draw_at_each_end_step_once_an_opponent_lost_three() {
    for (n, turn, drawn) in [(1, 3, 0), (2, 3, 1), (2, 4, 1)] {
        let mut g = game2();
        put(&mut g, 0, "Sygg, River Cutthroat");
        if turn == 4 {
            turn_of(&mut g, 4, 1);
        }
        for _ in 0..n {
            let s = hand(&mut g, 0, "Shock");
            if g.pending != Pending::Priority(0) {
                act(&mut g, Action::PassPriority);
            }
            cast_with(&mut g, s, pick(vec![Target::Player(1)]));
        }
        let before = hand_len(&g, 0);
        let mut guard = 0;
        while !matches!(g.step, Step::End)
            || !g.items.is_empty()
            || !g.triggered.is_empty()
            || matches!(g.pending, Pending::Decide(_))
        {
            guard += 1;
            assert!(guard < 200);
            let a = match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => yes_or_first(&g),
            };
            act(&mut g, a);
        }
        assert_eq!(hand_len(&g, 0), before + drawn, "{n} Shocks, turn {turn}");
    }
}

#[test]
fn armory_paladin_exiles_a_card_to_play_for_auras_and_equipment() {
    let mut g = game2();
    let p = put(&mut g, 0, "Armory Paladin");
    let top = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let b = hand(&mut g, 0, "Bonesplitter");
    cast_with(&mut g, b, first);
    assert_eq!(g.obj(top).zone, Zone::Exile);
    assert!(legal(&g, Action::Cast(top)));
    let top2 = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let r = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, r, first);
    assert_eq!(
        g.obj(top2).zone,
        Zone::Library,
        "neither an Aura nor an Equipment"
    );
    let r = hand(&mut g, 0, "Rancor");
    cast_with(&mut g, r, pick(vec![Target::Object(p)]));
    assert_eq!(g.obj(top2).zone, Zone::Exile);
    turn_of(&mut g, 5, 0);
    assert!(legal(&g, Action::Cast(top)), "until the end of your next turn");
    turn_of(&mut g, 7, 0);
    assert!(!legal(&g, Action::Cast(top)));
}

#[test]
fn ghirapur_aether_grid_taps_two_artifacts_for_one_damage() {
    let mut g = game_with(2, 0);
    let grid = put(&mut g, 0, "Ghirapur Aether Grid");
    let a = put(&mut g, 0, "Memnite");
    put(&mut g, 1, "Memnite");
    assert!(
        !legal(&g, Action::ActivateWith(grid, 0, a)),
        "one artifact of your own"
    );
    let b = put(&mut g, 0, "Phyrexian Walker");
    act(&mut g, Action::ActivateWith(grid, 0, a));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 39);
    assert!(g.obj(a).tapped && g.obj(b).tapped);
}

#[test]
fn vibrant_cityscape_fetches_a_tapped_basic() {
    let mut g = game_with(2, 0);
    let v = put(&mut g, 0, "Vibrant Cityscape");
    act(&mut g, Action::Activate(v, 0));
    run(&mut g, first);
    assert_eq!(g.obj(v).zone, Zone::Graveyard);
    let p = named(&g, 0, "Plains");
    assert_eq!(p.len(), 1);
    assert!(g.obj(p[0]).tapped);
}

#[test]
fn krosan_colossus_and_cloudscraper_turn_face_up() {
    for (name, size) in [("Krosan Colossus", 9), ("Krosan Cloudscraper", 13)] {
        let mut g = game2();
        let k = hand(&mut g, 0, name);
        act(&mut g, Action::CastAlternative(k));
        settle(&mut g);
        assert!(g.obj(k).face_down);
        assert_eq!((g.power(k), g.toughness(k)), (2, 2));
        act(&mut g, Action::Activate(k, 0));
        assert_eq!((g.power(k), g.toughness(k)), (size, size));
    }
}

#[test]
fn krosan_cloudscraper_wants_two_green_each_upkeep() {
    for pay in [true, false] {
        let mut g = game2();
        let k = put(&mut g, 0, "Krosan Cloudscraper");
        g.start_turn(4, 1);
        advance(&mut g, |g| matches!(g.decision, Some(Decision::PayUpkeep { .. })));
        assert_eq!(g.active, 0, "your upkeep, not theirs");
        act(&mut g, if pay { Action::Yes } else { Action::No });
        settle(&mut g);
        assert_eq!(
            g.obj(k).zone,
            if pay { Zone::Battlefield } else { Zone::Graveyard }
        );
        let tapped = named(&g, 0, "Forest")
            .iter()
            .filter(|&&x| g.obj(x).tapped)
            .count();
        assert_eq!(tapped, if pay { 2 } else { 0 });
    }
}

#[test]
fn contested_cliffs_makes_your_beast_fight() {
    let mut g = game2();
    let c = put(&mut g, 0, "Contested Cliffs");
    let beast = put(&mut g, 0, "Affectionate Indrik");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Hungry Ghoul");
    act(&mut g, Action::Activate(c, 0));
    assert_eq!(object_targets(&g), vec![beast], "a Beast you control");
    run(&mut g, pick(vec![Target::Object(beast), Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.objects[beast.0 as usize].damage, 2);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!(g.obj(c).tapped);
}

#[test]
fn might_sliver_pumps_every_sliver() {
    let mut g = game2();
    let m = put(&mut g, 0, "Might Sliver");
    let theirs = put(&mut g, 1, "Might Sliver");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(m), g.toughness(m)), (6, 6), "both, itself included");
    assert_eq!((g.power(theirs), g.toughness(theirs)), (6, 6));
    assert_eq!((g.power(bears), g.toughness(bears)), (2, 2));
}

#[test]
fn skorpekh_destroyer_gains_first_strike_as_artifacts_enter() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Skorpekh Destroyer");
    cast_with(&mut g, s, first);
    assert!(
        g.keywords(s).has(Keywords::FIRST_STRIKE),
        "it's an artifact itself"
    );
    next_turn(&mut g);
    next_turn(&mut g);
    assert!(!g.keywords(s).has(Keywords::FIRST_STRIKE), "until end of turn");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert!(!g.keywords(s).has(Keywords::FIRST_STRIKE));
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    assert!(g.keywords(s).has(Keywords::FIRST_STRIKE) && g.keywords(s).has(Keywords::DEATHTOUCH));
}

#[test]
fn dismantling_blow_draws_two_when_kicked() {
    for kicked in [false, true] {
        let mut g = game2();
        let ring = put(&mut g, 1, "Sol Ring");
        let b = hand(&mut g, 0, "Dismantling Blow");
        let before = hand_len(&g, 0) - 1;
        act(
            &mut g,
            if kicked {
                Action::CastKicked(b)
            } else {
                Action::Cast(b)
            },
        );
        run(&mut g, pick(vec![Target::Object(ring)]));
        assert_eq!(g.obj(ring).zone, Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), before + if kicked { 2 } else { 0 });
    }
}

#[test]
fn bloodtithe_harvester_shrinks_by_twice_your_bloods() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Bloodtithe Harvester");
    cast_with(&mut g, h, first);
    assert_eq!(tokens(&g, 0, "Blood").len(), 1);
    let h2 = put(&mut g, 0, "Bloodtithe Harvester");
    let t = put(&mut g, 1, "Terrian, World Tyrant");
    act(&mut g, Action::Activate(h2, 0));
    run(&mut g, pick(vec![Target::Object(t)]));
    assert_eq!((g.power(t), g.toughness(t)), (7, 5));
    assert_eq!(g.obj(h2).zone, Zone::Graveyard);
    next_turn(&mut g);
    assert_eq!((g.power(t), g.toughness(t)), (9, 7));
}

#[test]
fn carmen_grows_on_sacrifices_and_returns_a_cheap_permanent() {
    let mut g = game2();
    let c = put(&mut g, 0, "Carmen, Cruel Skymarcher");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let indrik = graveyard(&mut g, 0, "Affectionate Indrik");
    let anthem = graveyard(&mut g, 0, "Glorious Anthem");
    let shock = graveyard(&mut g, 0, "Shock");
    let theirs = graveyard(&mut g, 1, "Sol Ring");
    let seer = put(&mut g, 1, "Viscera Seer");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::ActivateWith(seer, 0, seer));
    settle(&mut g);
    assert_eq!((counters(&g, c), life(&g)[0]), (1, 41), "any player's sacrifice");
    let mut offered = Vec::new();
    attack(&mut g, &[c], 1, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = object_targets(g);
            Action::Target(Target::Object(anthem))
        } else {
            first(g)
        }
    });
    assert!(offered.contains(&ring) && offered.contains(&anthem));
    assert!(!offered.contains(&indrik) && !offered.contains(&shock) && !offered.contains(&theirs));
    assert_eq!(g.obj(anthem).zone, Zone::Battlefield);
    assert_eq!(life(&g)[1], 40 - 4, "2 + 1 + the Anthem");
}
