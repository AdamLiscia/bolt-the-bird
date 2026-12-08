//! Part 3 (lane PD): staples, simple burn and draw, pain lands. Scripts in
//! scripts/pg_p3_staples.rs. Two-player tests.
//!
//! Windfall, Reality Shift, Rancor and The Locust God are other lanes' (pa, pb).
//!
//! Staples parked (see phase2/progress_pd.md): Kutzil, Malamet Exemplar; Wear // Tear; Tamiyo,
//! Field Researcher; Teysa Karlov; Sanctum of All; Reflections of Littjara; Kaya's Ghostform;
//! Avatar's Wrath; Ripples of Potential; Sarkhan, Soul Aflame; Solphim, Mayhem Dominus; Brudiclad,
//! Telchor Engineer. Pain lands parked: Tomb of Urami (pain unless you control an Ogre;
//! "Sacrifice all lands you control" cost; the Urami token).
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{
    Action, CommanderOptions, Decision, Filter, Game, Keywords, ObjId, Pending, PlayerPurpose, Step, Target,
    Zone,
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
fn every_staple_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_STAPLES_SCRIPTED {
        supported(name);
    }
}

fn play(g: &mut Game, name: &str, targets: &[Target]) -> ObjId {
    let c = hand(g, 0, name);
    cast(g, c, targets);
    c
}

/// Attacks player 1 with `attackers` and plays combat out with no blocks.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in attackers {
        act(g, Action::Attack(c));
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

#[test]
fn shalai_gives_you_your_planeswalkers_and_other_creatures_hexproof() {
    let mut g = table(2);
    let shalai = put(&mut g, 0, "Shalai, Voice of Plenty");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let walker = put(&mut g, 0, "Tamiyo, Field Researcher");
    g.objects[walker.0 as usize].loyalty = 5;
    let any = Filter::ANY;
    assert!(!g.target_ok(&any, 1, Target::Player(0)));
    assert!(!g.target_ok(&any, 1, Target::Object(bear)));
    assert!(!g.target_ok(&any, 1, Target::Object(walker)));
    assert!(g.target_ok(&any, 1, Target::Object(shalai)), "not Shalai herself");
    assert!(g.target_ok(&any, 0, Target::Object(bear)), "you still can");
    activate(&mut g, shalai, 0, &[]);
    assert_eq!(g.power(bear), 3);
}

#[test]
fn dualcaster_mage_copies_an_instant() {
    let mut g = table(2);
    let life = g.players[1].life;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    let mage = hand(&mut g, 0, "Dualcaster Mage");
    act(&mut g, Action::Cast(mage));
    settle(&mut g, &mut |g: &Game| match g.pending {
        Pending::ChooseTarget(_) if g.legal_actions().contains(&Action::Target(Target::Object(bolt))) => {
            Action::Target(Target::Object(bolt))
        }
        Pending::ChooseTarget(_) => Action::Target(Target::Player(1)), // the copy's new target
        _ => {
            let l = g.legal_actions();
            if l.contains(&Action::No) {
                Action::No
            } else {
                l[0]
            }
        }
    });
    assert_eq!(g.players[1].life, life - 6);
}

#[test]
fn bartolome_sacrifices_another_creature_or_artifact() {
    let mut g = table(2);
    let bart = put(&mut g, 0, "Bartolomé del Presidio");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::ActivateWith(bart, 0, bart)), "another");
    assert!(legal.contains(&Action::ActivateWith(bart, 0, bear)));
    assert!(legal.contains(&Action::ActivateWith(bart, 0, ring)));
    act(&mut g, Action::ActivateWith(bart, 0, ring));
    settle(&mut g, &mut first);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.power(bart), 3);
}

#[test]
fn haliya_gains_on_entries_and_has_warp() {
    let mut g = table(2);
    let life = g.players[0].life;
    play(&mut g, "Haliya, Guided by Light", &[]);
    play(&mut g, "Sol Ring", &[]);
    assert_eq!(g.players[0].life, life + 2);
    assert!(set("CMD").unwrap().defs[cid("Haliya, Guided by Light")]
        .warp
        .is_some());
}

#[test]
fn aurelia_draws_on_three_attackers_and_burns_on_five() {
    for (n, drew, burn) in [(2, 0, 0), (3, 1, 0), (5, 1, 3)] {
        let mut g = table(2);
        put(&mut g, 0, "Aurelia, the Law Above");
        let bears: Vec<ObjId> = (0..n).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        let (cards, life) = (g.players[0].hand.len(), g.players[1].life);
        attack(&mut g, &bears);
        assert_eq!(g.players[0].hand.len(), cards + drew, "{n} attackers");
        assert_eq!(g.players[1].life, life - 2 * n - burn, "{n} attackers");
    }
}

// ---- simple burn ----

#[test]
fn burn_spells_deal_their_damage_to_what_they_may_target() {
    let mut g = table(2);
    let tribe = put(&mut g, 1, "Llanowar Tribe");
    let life = g.players[1].life;
    play(&mut g, "Lightning Strike", &[Target::Player(1)]);
    play(&mut g, "Shock", &[Target::Player(1)]);
    play(&mut g, "Gut Shot", &[Target::Player(1)]);
    assert_eq!(g.players[1].life, life - 6);
    for card in [
        "Flame Slash",
        "Scorching Shot",
        "Repulsor Rays",
        "Bathe in Dragonfire",
    ] {
        let d = &set("CMD").unwrap().defs[cid(card)];
        let f = d.spell.as_ref().unwrap().targets[0];
        assert!(!g.target_ok(&f, 0, Target::Player(1)), "{card}: creatures only");
        assert!(g.target_ok(&f, 0, Target::Object(tribe)), "{card}");
    }
    play(&mut g, "Repulsor Rays", &[Target::Object(tribe)]);
    settle(&mut g, &mut first);
    assert_eq!(g.obj(tribe).zone, Zone::Graveyard);
}

#[test]
fn last_kiss_gains_two_and_judgment_bolt_hits_the_controller_per_equipment() {
    let mut g = table(2);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let life = g.players[0].life;
    play(&mut g, "Last Kiss", &[Target::Object(bear)]);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, life + 2);
    for _ in 0..2 {
        put(&mut g, 0, "Swiftfoot Boots");
    }
    let tribe = put(&mut g, 1, "Llanowar Tribe");
    let theirs = g.players[1].life;
    for l in g.permanents(0).collect::<Vec<_>>() {
        g.objects[l.0 as usize].tapped = false;
    }
    play(&mut g, "Judgment Bolt", &[Target::Object(tribe)]);
    assert_eq!(g.obj(tribe).zone, Zone::Graveyard);
    assert_eq!(g.players[1].life, theirs - 2, "two Equipment");
}

#[test]
fn conduct_electricity_needs_a_token_for_its_second_target() {
    let mut g = table(2);
    let tribe = put(&mut g, 1, "Llanowar Tribe");
    let c = hand(&mut g, 0, "Conduct Electricity");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(tribe)));
    // No creature token: the second target is skipped (up to one).
    settle(&mut g, &mut first);
    assert_eq!(g.obj(tribe).zone, Zone::Graveyard);
}

// ---- simple draw ----

#[test]
fn draw_spells_draw_and_ancient_craving_costs_three_life() {
    let mut g = table(2);
    for (card, n) in [
        ("Concentrate", 3),
        ("Brilliant Plan", 3),
        ("Reach Through Mists", 1),
        ("Quick Study", 2),
        ("Divination", 2),
    ] {
        for l in g.permanents(0).collect::<Vec<_>>() {
            g.objects[l.0 as usize].tapped = false;
        }
        let before = g.players[0].hand.len();
        play(&mut g, card, &[]);
        assert_eq!(g.players[0].hand.len(), before + n, "{card}");
    }
    for l in g.permanents(0).collect::<Vec<_>>() {
        g.objects[l.0 as usize].tapped = false;
    }
    let (before, life) = (g.players[0].hand.len(), g.players[0].life);
    play(&mut g, "Ancient Craving", &[]);
    assert_eq!(g.players[0].hand.len(), before + 3);
    assert_eq!(g.players[0].life, life - 3);
}

// ---- pain / horizon lands ----

#[test]
fn horizon_lands_enter_tapped_and_centaur_garden_needs_threshold() {
    for land in ["Skyshroud Forest", "Pine Barrens", "Caldera Lake"] {
        let d = &set("CMD").unwrap().defs[cid(land)];
        assert!(d.enters_tapped && d.pain_colored, "{land}");
        assert!(d.mana.as_ref().unwrap().colorless, "{land}");
    }
    let mut g = table(2);
    let garden = put(&mut g, 0, "Centaur Garden");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Activate(x, _) if *x == garden)),
        "no threshold"
    );
    for _ in 0..7 {
        g.add_card(0, cid("Plains"), Zone::Graveyard);
    }
    activate(&mut g, garden, 0, &[Target::Object(bear)]);
    assert_eq!(g.obj(garden).zone, Zone::Graveyard);
    assert_eq!(g.power(bear), 5);
}
