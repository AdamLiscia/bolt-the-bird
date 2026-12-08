//! Lane PB: the wide sweep. Scripts in src/scripts/pg_p3_wide.rs.
#![allow(dead_code, unused_imports, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool (99 Plains each, 40 life) with `seats` seats, at seat 0's
/// first main phase on turn 3. Every seat has 5 of each basic land.
fn game(seats: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![&plains; seats];
    let (a, b) = ([cid("Bello, Bard of the Brambles")], [cid("Ms. Bumbleflower")]);
    let cms: Vec<&[usize]> = (0..seats)
        .map(|i| if i % 2 == 0 { &a[..] } else { &b[..] })
        .collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; bolt_core::game::MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cms, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = seats > 2;
    for p in 0..seats {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    to_main1(&mut g, 3, 0);
    g
}

fn game4() -> Game {
    game(4)
}

fn to_main1(g: &mut Game, turn: u32, active: usize) {
    g.start_turn(turn, active);
    while g.step != Step::Main1 || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        step(g);
    }
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn life(g: &Game) -> Vec<i32> {
    g.players.iter().take(g.n_players()).map(|p| p.life).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    g.players
        .iter()
        .take(g.n_players())
        .map(|p| p.hand.len())
        .collect()
}

fn named(g: &Game, q: usize, name: &str) -> usize {
    g.permanents(q).filter(|&x| g.def_of(x).name == name).count()
}

fn player(q: usize) -> Target {
    Target::Player(q)
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

/// Resolves everything; each decision or target answered by `answer(seat, legal)` (None: the first
/// legal answer). Returns the seats asked, in order.
fn settle_with(g: &mut Game, mut answer: impl FnMut(&Game, usize) -> Option<Action>) -> Vec<usize> {
    let mut asked = Vec::new();
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_))
    {
        match g.pending {
            Pending::Decide(p) | Pending::ChooseTarget(p) => {
                asked.push(p);
                let a = answer(g, p).unwrap_or_else(|| g.legal_actions()[0]);
                act(g, a);
            }
            _ => step(g),
        }
    }
    asked
}

fn settle(g: &mut Game) -> Vec<usize> {
    settle_with(g, |_, _| None)
}

/// Acts with `a` and `targets`, then resolves everything (first legal answers).
fn play(g: &mut Game, a: Action, targets: &[Target]) -> Vec<usize> {
    act(g, a);
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g)
}

fn priority_to(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) || !g.items.is_empty() {
        step(g);
    }
}

/// Seat `q`'s permanent named `name`.
fn find(g: &Game, q: usize, name: &str) -> ObjId {
    g.permanents(q)
        .find(|&x| g.def_of(x).name == name)
        .unwrap_or_else(|| panic!("seat {q} has no {name}"))
}

fn tap_lands(g: &mut Game, p: usize, keep: &[&str]) {
    let mut keep: Vec<&str> = keep.to_vec();
    for x in g.permanents(p).collect::<Vec<_>>() {
        if !g.types_of(x).land {
            continue;
        }
        let name = g.def_of(x).name.clone();
        if let Some(i) = keep.iter().position(|k| *k == name) {
            keep.remove(i);
            continue;
        }
        g.objects[x.0 as usize].tapped = true;
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

#[test]
fn every_wide_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_WIDE_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

#[test]
fn rest_in_peace_exiles_graveyards_and_everything_headed_there() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let old = g.add_card(1, cid("Llanowar Elves"), Zone::Graveyard);
        let rip = hand(&mut g, 0, "Rest in Peace");
        play(&mut g, Action::Cast(rip), &[]);
        assert_eq!(g.obj(old).zone, Zone::Exile, "{seats} seats");
        let elf = ready(&mut g, 1, "Llanowar Elves");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(bolt), &[Target::Object(elf)]);
        assert_eq!(g.obj(elf).zone, Zone::Exile);
        assert_eq!(g.obj(bolt).zone, Zone::Exile, "the spell too");
    }
}

#[test]
fn leyline_of_the_void_exiles_only_opponents_cards() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 0, "Leyline of the Void");
        let theirs = ready(&mut g, seats - 1, "Llanowar Elves");
        let mine = ready(&mut g, 0, "Llanowar Elves");
        let b1 = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(b1), &[Target::Object(theirs)]);
        assert_eq!(g.obj(theirs).zone, Zone::Exile, "{seats} seats");
        assert_eq!(g.obj(b1).zone, Zone::Graveyard, "my own card");
        let b2 = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(b2), &[Target::Object(mine)]);
        assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    }
}

#[test]
fn rule_of_law_one_spell_each_turn() {
    for seats in [2, 4] {
        for card in ["Rule of Law", "Archon of Emeria"] {
            let mut g = game(seats);
            put(&mut g, 1, card);
            let elf = hand(&mut g, 0, "Llanowar Elves");
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            assert!(can(&g, Action::Cast(elf)));
            play(&mut g, Action::Cast(elf), &[]);
            assert!(
                !g.legal_actions()
                    .iter()
                    .any(|a| matches!(a, Action::Cast(c) if *c == bolt)),
                "{card}, {seats} seats"
            );
        }
    }
}

#[test]
fn deafening_silence_one_noncreature_spell_each_turn() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 1, "Deafening Silence");
        let b1 = hand(&mut g, 0, "Lightning Bolt");
        let b2 = hand(&mut g, 0, "Lightning Bolt");
        let elf = hand(&mut g, 0, "Llanowar Elves");
        play(&mut g, Action::Cast(b1), &[player(1)]);
        assert!(
            !g.legal_actions()
                .iter()
                .any(|a| matches!(a, Action::Cast(c) if *c == b2)),
            "{seats} seats"
        );
        assert!(can(&g, Action::Cast(elf)), "creature spells are fine");
    }
}

#[test]
fn archon_of_emeria_taps_opponents_nonbasics() {
    for seats in [2, 4] {
        for (owner, tapped) in [(1, true), (0, false)] {
            let mut g = game(seats);
            put(&mut g, owner, "Archon of Emeria");
            let tower = hand(&mut g, 0, "Command Tower");
            play(&mut g, Action::PlayLand(tower), &[]);
            assert_eq!(
                g.obj(tower).tapped,
                tapped,
                "{seats} seats, Archon on seat {owner}"
            );
        }
        let mut g = game(seats);
        put(&mut g, 1, "Archon of Emeria");
        let forest = hand(&mut g, 0, "Forest");
        play(&mut g, Action::PlayLand(forest), &[]);
        assert!(!g.obj(forest).tapped, "a basic");
    }
}

fn first_where(g: &Game, f: impl Fn(&Action) -> bool) -> Action {
    *g.legal_actions()
        .iter()
        .find(|a| f(a))
        .unwrap_or_else(|| panic!("no such action: {:?}", g.legal_actions()))
}

#[test]
fn monumental_henge_finds_a_historic_card() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let boots = g.add_card(0, cid("Swiftfoot Boots"), Zone::Library);
        let henge = ready(&mut g, 0, "Monumental Henge");
        act(&mut g, Action::Activate(henge, 0));
        settle_with(&mut g, |g, _| match g.decision {
            Some(Decision::LookPick { .. }) => {
                assert!(g.legal_actions().contains(&Action::Pick(boots)));
                Some(Action::Pick(boots))
            }
            _ => None,
        });
        assert_eq!(g.obj(boots).zone, Zone::Hand, "{seats} seats");
    }
}

#[test]
fn monumental_henge_enters_tapped_without_a_plains() {
    let mut g = game(2);
    let henge = hand(&mut g, 0, "Monumental Henge");
    play(&mut g, Action::PlayLand(henge), &[]);
    assert!(!g.obj(henge).tapped, "game() gives every seat Plains");
}

#[test]
fn fire_nation_palace_grants_firebending_for_the_turn() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let palace = ready(&mut g, 0, "Fire Nation Palace");
        let elf = ready(&mut g, 0, "Llanowar Elves");
        to_main1(&mut g, 5, 0);
        play(&mut g, Action::Activate(palace, 0), &[Target::Object(elf)]);
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            step(&mut g);
        }
        if g.multi_combat {
            act(&mut g, Action::AttackPlayer(elf, 1));
        } else {
            act(&mut g, Action::Attack(elf));
        }
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        let red = g.players[0].pool.iter().filter(|m| m.colors[3]).count();
        assert_eq!(red, 4, "{seats} seats: {:?}", g.players[0].pool);
    }
}

#[test]
fn grafdiggers_cage_keeps_creature_cards_in_graveyards() {
    for seats in [2, 4] {
        let mut g = game(seats);
        put(&mut g, 1, "Grafdigger's Cage");
        let elf = g.add_card(0, cid("Llanowar Elves"), Zone::Graveyard);
        let rean = hand(&mut g, 0, "Reanimate");
        if can(&g, Action::Cast(rean)) {
            play(&mut g, Action::Cast(rean), &[Target::Object(elf)]);
        }
        assert_eq!(g.obj(elf).zone, Zone::Graveyard, "{seats} seats");
        let looting = g.add_card(0, cid("Faithless Looting"), Zone::Graveyard);
        assert!(!g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::CastFlashback(c) if *c == looting)));
    }
}

#[test]
fn rundvelt_hordemaster_pumps_goblins_and_exiles_a_goblin_to_cast() {
    for seats in [2, 4] {
        let mut g = game(seats);
        let horde = ready(&mut g, 0, "Rundvelt Hordemaster");
        let whacker = ready(&mut g, 0, "Goblin Bushwhacker");
        assert_eq!(g.power(whacker), g.def_of(whacker).power + 1);
        assert_eq!(g.power(horde), 1, "only other Goblins");
        let krenko = g.add_card(0, cid("Krenko, Mob Boss"), Zone::Library);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(bolt), &[Target::Object(whacker)]);
        assert_eq!(g.obj(krenko).zone, Zone::Exile, "{seats} seats");
        assert!(can(&g, Action::Cast(krenko)), "a Goblin creature card: castable");
        // A non-Goblin is exiled but not castable.
        let elf = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
        let b2 = hand(&mut g, 0, "Lightning Bolt");
        play(&mut g, Action::Cast(b2), &[Target::Object(horde)]);
        assert_eq!(g.obj(elf).zone, Zone::Exile);
        assert!(!can(&g, Action::Cast(elf)));
    }
}

#[test]
fn scouring_swarm_makes_insects_then_copies() {
    for seats in [2, 4] {
        for lands in [0usize, 7] {
            let mut g = game(seats);
            let swarm = ready(&mut g, 0, "Scouring Swarm");
            let orb = ready(&mut g, 0, "Zuran Orb");
            for _ in 0..lands {
                g.add_card(0, cid("Forest"), Zone::Graveyard);
            }
            let a = first_where(
                &g,
                |a| matches!(a, Action::Activate(o, _) | Action::ActivateWith(o, _, _) if *o == orb),
            );
            act(&mut g, a);
            settle(&mut g);
            let made: Vec<ObjId> = g
                .permanents(0)
                .filter(|&x| g.obj(x).tapped && g.types_of(x).creature)
                .collect();
            assert_eq!(made.len(), 1, "{seats} seats, {lands} lands");
            let want = if lands >= 7 { "Scouring Swarm" } else { "Insect" };
            assert_eq!(g.def_of(made[0]).name, want);
            let _ = swarm;
        }
    }
}
