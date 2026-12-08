//! Part 3 (lane PD): Signets, Spheres, Lockets, Cluestones, Keyrunes and Monuments. Scripts in
//! scripts/pg_p3_rocks.rs. Two-player tests.
//!
//! Parked (see phase2/progress_pd.md): The Soul Stone, The Mind Stone, Oblivion Stone, Thrumming
//! Stone, Gathering Stone, Riverchurn Monument, Loreseeker's Stone, Chromatic Sphere, Shield
//! Sphere, Magewright's Stone, Dark Sphere, Catalyst Stone.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, PlayerPurpose, Step, Target, Zone,
};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool (99 Plains each) with `seats` players, at seat 0's first main
/// phase on turn 3; every seat has five of each basic.
fn table(seats: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let names = [
        "Bello, Bard of the Brambles",
        "Ms. Bumbleflower",
        "Glarb, Calamity's Augur",
        "Kaalia of the Vast",
    ];
    let cmds: Vec<usize> = names[..seats].iter().map(|n| cid(n)).collect();
    let mut g = if seats == 2 {
        Game::new_commander(
            set("CMD").unwrap().defs.clone(),
            [&plains, &plains],
            [cmds[0], cmds[1]],
            7,
            0,
        )
    } else {
        let decks: Vec<&[usize]> = vec![&plains; seats];
        let cm: Vec<&[usize]> = cmds.iter().map(std::slice::from_ref).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; bolt_core::game::MAX_SEATS],
        };
        Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cm, options, 7, 0)
    };
    g.auto_pass = false;
    for p in 0..seats {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn first(g: &Game) -> Action {
    *g.legal_actions()
        .first()
        .unwrap_or_else(|| panic!("{:?}", g.pending))
}

/// Passes (no attacks, no blocks, the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..5000 {
        if done(g) {
            return;
        }
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    panic!("never done: {:?} {:?}", g.pending, g.decision);
}

/// Passes priority until the stack is empty, answering questions with `f`.
fn settle(g: &mut Game, f: &mut dyn FnMut(&Game) -> Action) {
    for _ in 0..500 {
        let asking = matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_));
        if g.items.is_empty() && g.triggered.is_empty() && !asking {
            return;
        }
        let a = if asking { f(g) } else { Action::PassPriority };
        act(g, a);
    }
    panic!("didn't settle: {:?} {:?}", g.pending, g.decision);
}

fn cast(g: &mut Game, c: ObjId, targets: &[Target]) {
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g, &mut first);
}

fn activate(g: &mut Game, id: ObjId, n: usize, targets: &[Target]) {
    act(g, Action::Activate(id, n));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g, &mut first);
}

fn controller(g: &Game, id: ObjId) -> usize {
    g.obj(id).controller
}

fn treasures(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&c| g.is_token(c) && g.def_of(c).name == "Treasure")
        .collect()
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

#[test]
fn every_rock_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_ROCKS_SCRIPTED {
        supported(name);
    }
}

fn hand_size(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

#[test]
fn lockets_and_cluestones_sacrifice_to_draw() {
    let mut g = table(2);
    let locket = put(&mut g, 0, "Izzet Locket");
    let stone = put(&mut g, 0, "Orzhov Cluestone");
    assert!(g.def_of(locket).mana.is_some() && g.def_of(stone).mana.is_some());
    let n = hand_size(&g, 0);
    activate(&mut g, locket, 0, &[]);
    assert_eq!(g.obj(locket).zone, Zone::Graveyard);
    assert_eq!(hand_size(&g, 0), n + 2);
    activate(&mut g, stone, 0, &[]);
    assert_eq!(g.obj(stone).zone, Zone::Graveyard);
    assert_eq!(hand_size(&g, 0), n + 3);
}

#[test]
fn keyrunes_become_creatures_until_end_of_turn() {
    let mut g = table(2);
    let k = put(&mut g, 0, "Azorius Keyrune");
    let r = put(&mut g, 0, "Boros Keyrune");
    assert!(!g.types_of(k).creature);
    activate(&mut g, k, 0, &[]);
    activate(&mut g, r, 0, &[]);
    assert!(g.types_of(k).creature && g.types_of(k).artifact);
    assert_eq!((g.power(k), g.toughness(k)), (2, 2));
    assert!(g.keywords(k).has(Keywords::FLYING));
    assert_eq!((g.power(r), g.toughness(r)), (1, 1));
    assert!(g.keywords(r).has(Keywords::DOUBLE_STRIKE));
    advance(&mut g, |g| g.active == 1);
    assert!(!g.types_of(k).creature && !g.types_of(r).creature);
}

#[test]
fn kefnets_monument_discounts_blue_creatures_and_freezes_a_target() {
    let mut g = table(2);
    put(&mut g, 0, "Kefnet's Monument");
    let theirs = put(&mut g, 1, "Elvish Visionary");
    let looter = hand(&mut g, 0, "Merfolk Looter");
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    let island = *lands.iter().find(|&&x| g.def_of(x).name == "Island").unwrap();
    for &l in &lands {
        g.objects[l.0 as usize].tapped = l != island;
    }
    assert!(
        g.legal_actions().contains(&Action::Cast(looter)),
        "{{1}}{{U}} for {{U}}"
    );
    act(&mut g, Action::Cast(looter));
    settle(&mut g, &mut |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(Target::Object(theirs)),
        _ => first(g),
    });
    assert_eq!(g.obj(looter).zone, Zone::Battlefield);
    assert!(g.obj(theirs).skip_untap);
}

#[test]
fn rhonass_monument_pumps_and_grants_trample() {
    let mut g = table(2);
    put(&mut g, 0, "Rhonas's Monument");
    let mine = put(&mut g, 0, "Merfolk Looter");
    let elf = hand(&mut g, 0, "Elvish Visionary");
    act(&mut g, Action::Cast(elf));
    settle(&mut g, &mut |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(Target::Object(mine)),
        _ => first(g),
    });
    assert_eq!((g.power(mine), g.toughness(mine)), (3, 3));
    assert!(g.keywords(mine).has(Keywords::TRAMPLE));
}

#[test]
fn keening_stone_mills_as_many_as_the_graveyard_holds() {
    let mut g = table(2);
    let stone = put(&mut g, 0, "Keening Stone");
    for _ in 0..3 {
        g.add_card(1, cid("Plains"), Zone::Graveyard);
    }
    let lib = g.players[1].library.len();
    activate(&mut g, stone, 0, &[Target::Player(1)]);
    assert_eq!(g.players[1].graveyard.len(), 6);
    assert_eq!(g.players[1].library.len(), lib - 3);
}

#[test]
fn mnemonic_sphere_channels_from_hand_or_sacrifices_for_two() {
    let mut g = table(2);
    let a = hand(&mut g, 0, "Mnemonic Sphere");
    let n = hand_size(&g, 0);
    activate(&mut g, a, 1, &[]);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(hand_size(&g, 0), n);
    let b = put(&mut g, 0, "Mnemonic Sphere");
    activate(&mut g, b, 0, &[]);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(hand_size(&g, 0), n + 2);
}

#[test]
fn commanders_sphere_and_armillary_sphere() {
    let mut g = table(2);
    let c = put(&mut g, 0, "Commander's Sphere");
    assert!(g.def_of(c).mana_commander_identity);
    let n = hand_size(&g, 0);
    activate(&mut g, c, 0, &[]);
    assert_eq!(hand_size(&g, 0), n + 1);
    let a = put(&mut g, 0, "Armillary Sphere");
    activate(&mut g, a, 0, &[]);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(hand_size(&g, 0), n + 3, "two basics");
}

#[test]
fn borg_scout_sphere_stations_into_a_flier_that_gives_artifact_creatures_flying() {
    let mut g = table(2);
    let s = put(&mut g, 0, "Borg Scout Sphere");
    let big = put(&mut g, 0, "Quilled Greatwurm");
    let k = put(&mut g, 0, "Azorius Keyrune");
    activate(&mut g, k, 0, &[]);
    let rune = put(&mut g, 0, "Boros Keyrune");
    activate(&mut g, rune, 0, &[]);
    assert!(!g.keywords(rune).has(Keywords::FLYING));
    act(&mut g, Action::ActivateWith(s, 0, big));
    settle(&mut g, &mut first);
    assert!(g.obj(big).tapped);
    assert!(g.types_of(s).creature);
    assert_eq!(g.power(s), 5);
    assert!(g.keywords(s).has(Keywords::FLYING));
    assert!(g.keywords(rune).has(Keywords::FLYING));
}

#[test]
fn hazorets_monument_may_loot_on_a_creature_spell() {
    let mut g = table(2);
    put(&mut g, 0, "Hazoret's Monument");
    let elf = hand(&mut g, 0, "Elvish Visionary");
    let junk = hand(&mut g, 0, "Plains");
    let n = g.players[0].hand.len(); // the elf and junk leave; the loot and the elf's draw come back
    act(&mut g, Action::Cast(elf));
    settle(&mut g, &mut |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Discard(junk)) {
            Action::Discard(junk)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(junk).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), n, "Elvish Visionary also draws");
}

#[test]
fn sapphire_medallion_discounts_blue_spells() {
    let d = &set("CMD").unwrap().defs[cid("Sapphire Medallion")];
    assert_eq!(
        d.mana_ext.colored_spell_discount,
        Some(([false, true, false, false, false], 1))
    );
}
