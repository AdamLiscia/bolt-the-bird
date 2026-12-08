//! Part 4 (lane PD) in-pool: scripts/pg_p4_inpool.rs. Two- and four-seat tests (seat 0 active).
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
    g.multi_combat = seats > 2;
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

const BATCH_A: [&str; 10] = [
    "Mines of Moria",
    "Temple of the Dragon Queen",
    "Realm of Koh",
    "The Lonely Mountain",
    "The Mind Stone",
    "Chromatic Sphere",
    "Thunderherd Migration",
    "Heroic Return",
    "Prison Break",
    "Writ of Return",
];

#[test]
fn batch_a_is_supported() {
    let missing: Vec<&str> = BATCH_A
        .iter()
        .copied()
        .filter(|n| !set("CMD").unwrap().supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// Answers Yes where offered, else the first legal action.
fn yes(g: &Game) -> Action {
    let legal = g.legal_actions();
    if legal.contains(&Action::Yes) {
        Action::Yes
    } else {
        legal[0]
    }
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// Puts `name` onto the battlefield from `p`'s hand (so it enters, with its replacements).
fn enter(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = hand(g, p, name);
    g.move_card(c, Zone::Battlefield);
    settle(g, &mut first);
    c
}

#[test]
fn mines_of_moria_enters_tapped_and_exiles_three_named_cards() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let mines = enter(&mut g, 0, "Mines of Moria");
        assert!(g.obj(mines).tapped, "{seats} seats: no legendary creature");
        put(&mut g, 0, "Thalia, Guardian of Thraben");
        let mines = enter(&mut g, 0, "Mines of Moria");
        assert!(!g.obj(mines).tapped, "a legendary creature");
        let cards: Vec<ObjId> = ["Sol Ring", "Mind Stone", "Grizzly Bears", "Llanowar Elves"]
            .iter()
            .map(|n| g.add_card(0, cid(n), Zone::Graveyard))
            .collect();
        let legal = g.legal_actions();
        assert!(
            legal.contains(&Action::ActivateWith(mines, 0, cards[0])),
            "{legal:?}"
        );
        act(&mut g, Action::ActivateWith(mines, 0, cards[0]));
        settle(&mut g, &mut |g: &Game| {
            if matches!(g.decision, Some(Decision::PayWithObjects { .. })) {
                let legal = g.legal_actions();
                for c in [cards[1], cards[2]] {
                    if legal.contains(&Action::Pick(c)) {
                        return Action::Pick(c);
                    }
                }
            }
            first(g)
        });
        assert_eq!(treasures(&g, 0).len(), 2);
        let exiled = cards.iter().filter(|&&c| g.obj(c).zone == Zone::Exile).count();
        assert_eq!(exiled, 3);
        assert_eq!(
            g.obj(cards[3]).zone,
            Zone::Graveyard,
            "the player's three, not the engine's"
        );
    }
}

/// Plays the land `name` from `p`'s hand (answering its "as this enters" choices).
fn play_land(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::PlayLand(c));
    settle(g, &mut first);
    c
}

#[test]
fn temple_of_the_dragon_queen_reveals_or_controls_a_dragon() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let t = play_land(&mut g, 0, "Temple of the Dragon Queen");
        assert!(g.obj(t).tapped, "{seats} seats: no Dragon");
        assert!(g.obj(t).chosen_color.is_some(), "a color chosen");
        let mut g = table(seats);
        hand(&mut g, 0, "Shivan Dragon");
        let t = play_land(&mut g, 0, "Temple of the Dragon Queen");
        assert!(!g.obj(t).tapped, "a Dragon card revealed");
        let mut g = table(seats);
        put(&mut g, 0, "Shivan Dragon");
        let t = play_land(&mut g, 0, "Temple of the Dragon Queen");
        assert!(!g.obj(t).tapped, "a Dragon controlled");
    }
}

#[test]
fn realm_of_koh_spirit_only_fights_spirits() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let mine = enter(&mut g, 0, "Realm of Koh");
        assert!(!g.obj(mine).tapped, "{seats} seats: a basic land");
        g.objects[mine.0 as usize].since_turn = 0;
        activate(&mut g, mine, 0, &[]);
        let spirit = g
            .permanents(0)
            .find(|&x| g.is_token(x) && g.def_of(x).name == "Spirit")
            .expect("a Spirit token");
        g.objects[spirit.0 as usize].since_turn = 0;
        let bears = put(&mut g, 0, "Grizzly Bears");
        let their_bears = put(&mut g, 1, "Grizzly Bears");
        let their_spirit = g.add_card(1, g.obj(spirit).def, Zone::Battlefield);
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
        attack(&mut g, seats, spirit, 1);
        attack(&mut g, seats, bears, 1);
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(1));
        let mut blocks: Vec<(ObjId, ObjId)> = g
            .legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::Block { blocker, attacker } => Some((blocker, attacker)),
                _ => None,
            })
            .collect();
        blocks.sort();
        let mut want = vec![(their_bears, bears), (their_spirit, spirit)];
        want.sort();
        assert_eq!(blocks, want, "{seats} seats: Spirits only fight Spirits");
    }
}

fn attack(g: &mut Game, seats: usize, c: ObjId, q: usize) {
    if seats == 2 {
        act(g, Action::Attack(c));
    } else {
        act(g, Action::AttackPlayer(c, q));
    }
}

#[test]
fn the_lonely_mountain_checks_equipment_and_discounts() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let m = enter(&mut g, 0, "The Lonely Mountain");
        assert!(g.obj(m).tapped, "{seats} seats: no Equipment");
        put(&mut g, 0, "Adventuring Gear");
        put(&mut g, 0, "Fishing Pole");
        let m = enter(&mut g, 0, "The Lonely Mountain");
        assert!(!g.obj(m).tapped);
        g.objects[m.0 as usize].since_turn = 0;
        let before = tapped_lands(&g, 0);
        activate(&mut g, m, 0, &[]);
        let dwarves = g
            .permanents(0)
            .filter(|&x| g.is_token(x) && g.def_of(x).name == "Dwarf")
            .count();
        assert_eq!(dwarves, 1);
        assert_eq!(tapped_lands(&g, 0), before + 4, "itself plus {{2}}{{R}}");
    }
}

#[test]
fn the_mind_stone_harnessed_blinks_at_your_end_step() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let stone = put(&mut g, 0, "The Mind Stone");
        let finks = put(&mut g, 0, "Kitchen Finks");
        // Not harnessed: nothing at the end step.
        let life = g.players[0].life;
        advance(&mut g, |g| g.step == Step::Cleanup || g.active != 0);
        assert_eq!(g.players[0].life, life, "{seats} seats");
        // Harnessed on a later turn of seat 0.
        advance(&mut g, |g| g.active == 0 && g.step == Step::Main1);
        activate(&mut g, stone, 0, &[]); // harness (its mana ability isn't an `activated` entry)
        let life = g.players[0].life;
        advance(&mut g, |g| {
            g.active == 0 && g.step == Step::End && g.pending == Pending::ChooseTarget(0)
        });
        act(&mut g, Action::Target(Target::Object(finks)));
        settle(&mut g, &mut first);
        assert_eq!(g.players[0].life, life + 2, "Kitchen Finks re-entered");
    }
}

#[test]
fn chromatic_sphere_makes_mana_and_draws() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let s = put(&mut g, 0, "Chromatic Sphere");
        let lib = g.players[0].library.len();
        activate(&mut g, s, 0, &[]);
        assert_eq!(g.obj(s).zone, Zone::Graveyard, "{seats} seats");
        assert_eq!(g.players[0].library.len(), lib - 1);
    }
}

#[test]
fn thunderherd_migration_reveals_a_dinosaur_or_pays_one() {
    for seats in [2, 4] {
        for dino in [None, Some(true), Some(false)] {
            let mut g = table(seats);
            match dino {
                Some(true) => {
                    hand(&mut g, 0, "Needletooth Pack");
                }
                Some(false) => {
                    put(&mut g, 0, "Needletooth Pack"); // controlled, not revealed: still pays
                }
                None => {}
            }
            let before = tapped_lands(&g, 0);
            let tm = hand(&mut g, 0, "Thunderherd Migration");
            let legal = g.legal_actions();
            let a = if legal.contains(&Action::CastKicked(tm)) {
                Action::CastKicked(tm)
            } else {
                Action::Cast(tm)
            };
            if dino != Some(true) {
                assert!(
                    !legal.contains(&Action::CastKicked(tm)),
                    "{seats} seats, {dino:?}"
                );
            }
            act(&mut g, a);
            settle(&mut g, &mut first);
            let paid = tapped_lands(&g, 0) - before - 1; // minus the land it found, tapped
            let want = if dino == Some(true) { 2 } else { 3 };
            assert_eq!(paid, want, "{seats} seats, {dino:?}");
        }
    }
}

#[test]
fn heroic_return_counts_heroes_and_is_cheaper_when_attacked() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let shuri = g.add_card(0, cid("Shuri, Wakandan Inventor"), Zone::Graveyard);
        let hr = hand(&mut g, 0, "Heroic Return");
        cast(&mut g, hr, &[Target::Object(shuri)]);
        assert_eq!(g.obj(shuri).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(g.obj(shuri).counters, 2, "a Hero");
        let mut g = table(seats);
        let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
        let hr = hand(&mut g, 0, "Heroic Return");
        cast(&mut g, hr, &[Target::Object(bears)]);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
        assert_eq!(g.obj(bears).counters, 0, "not a Hero");
        // Seat 1 attacks seat 0: it costs {3}{W}.
        let mut g = table(seats);
        let attacker = put(&mut g, 1, "Grizzly Bears");
        let dead = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
        let hr = hand(&mut g, 0, "Heroic Return");
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
        if seats == 2 {
            act(&mut g, Action::Attack(attacker));
        } else {
            act(&mut g, Action::AttackPlayer(attacker, 0));
        }
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        let before = tapped_lands(&g, 0);
        cast(&mut g, hr, &[Target::Object(dead)]);
        assert_eq!(g.obj(dead).zone, Zone::Battlefield);
        assert_eq!(tapped_lands(&g, 0) - before, 4, "{seats} seats: {{2}} less");
    }
}

#[test]
fn prison_break_and_writ_of_return() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
        let pb = hand(&mut g, 0, "Prison Break");
        cast(&mut g, pb, &[Target::Object(bears)]);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(g.obj(bears).counters, 1);
        let elves = g.add_card(0, cid("Llanowar Elves"), Zone::Graveyard);
        let writ = hand(&mut g, 0, "Writ of Return");
        cast(&mut g, writ, &[Target::Object(elves)]);
        assert_eq!(g.obj(elves).zone, Zone::Battlefield);
        assert!(g.obj(elves).tapped, "tapped");
    }
}
