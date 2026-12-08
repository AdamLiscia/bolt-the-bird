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

const BATCH_B: [&str; 8] = [
    "Coiling Rebirth",
    "Graveyard Shift",
    "Thwart the Grave",
    "Coveted Prize",
    "Land Grant",
    "Reach the Horizon",
    "Magewright's Stone",
    "Cauldron Dance",
];

#[test]
fn batch_b_is_supported() {
    let helpers = [
        "Merfolk Looter",
        "Elvish Warrior",
        "Thought Courier",
        "Yotian Medic",
        "Divination",
    ];
    let missing: Vec<&str> = BATCH_B
        .iter()
        .chain(helpers.iter())
        .copied()
        .filter(|n| !set("CMD").unwrap().supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

fn hand_size_of_others(g: &Game, seats: usize) -> usize {
    (1..seats).map(|q| g.players[q].hand.len()).sum()
}

/// Empties `p`'s hand onto the bottom of their library.
fn empty_hand(g: &mut Game, p: usize) {
    for c in g.players[p].hand.clone() {
        g.move_card(c, Zone::Library);
    }
}

#[test]
fn coiling_rebirth_gift_makes_a_one_one_copy_of_a_nonlegendary() {
    for seats in [2, 4] {
        // No gift: only the creature.
        let mut g = table(seats);
        let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
        let cr = hand(&mut g, 0, "Coiling Rebirth");
        cast(&mut g, cr, &[Target::Object(bears)]);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(g.permanents(0).filter(|&x| g.is_token(x)).count(), 0);
        // Gift promised: an opponent draws, and a 1/1 copy.
        let mut g = table(seats);
        let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
        let cr = hand(&mut g, 0, "Coiling Rebirth");
        let others = hand_size_of_others(&g, seats);
        act(&mut g, Action::CastKicked(cr));
        act(&mut g, Action::Target(Target::Object(bears)));
        settle(&mut g, &mut first);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
        assert_eq!(
            hand_size_of_others(&g, seats),
            others + 1,
            "{seats} seats: one opponent drew"
        );
        let copy = g
            .permanents(0)
            .find(|&x| g.is_token(x) && g.def_of(x).name == "Grizzly Bears")
            .expect("a copy");
        assert_eq!((g.power(copy), g.toughness(copy)), (1, 1));
        // A legendary creature: no copy.
        let mut g = table(seats);
        let thalia = g.add_card(0, cid("Thalia, Guardian of Thraben"), Zone::Graveyard);
        let cr = hand(&mut g, 0, "Coiling Rebirth");
        act(&mut g, Action::CastKicked(cr));
        act(&mut g, Action::Target(Target::Object(thalia)));
        settle(&mut g, &mut first);
        assert_eq!(g.obj(thalia).zone, Zone::Battlefield);
        assert_eq!(g.permanents(0).filter(|&x| g.is_token(x)).count(), 0, "legendary");
    }
}

#[test]
fn graveyard_shift_has_flash_with_five_mana_values() {
    for seats in [2, 4] {
        for five in [false, true] {
            let mut g = table(seats);
            let mut names = vec!["Plains", "Llanowar Elves", "Grizzly Bears", "Divination"];
            if five {
                names.push("Shivan Dragon"); // mana values 0, 1, 2, 3 and 6
            }
            for n in names {
                g.add_card(0, cid(n), Zone::Graveyard);
            }
            let gs = hand(&mut g, 0, "Graveyard Shift");
            advance(&mut g, |g| {
                g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
            });
            let legal = g.legal_actions();
            assert_eq!(
                legal.contains(&Action::Cast(gs)),
                five,
                "{seats} seats, five: {five}"
            );
            if five {
                let dragon = g.players[0]
                    .graveyard
                    .iter()
                    .copied()
                    .find(|&x| g.def_of(x).name == "Shivan Dragon")
                    .unwrap();
                cast(&mut g, gs, &[Target::Object(dragon)]);
                assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
            }
        }
    }
}

#[test]
fn thwart_the_grave_returns_a_party_member_too_and_costs_less() {
    for seats in [2, 4] {
        let mut g = table(seats);
        put(&mut g, 0, "Merfolk Looter"); // Rogue
        put(&mut g, 0, "Elvish Warrior"); // Warrior
        let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
        let courier = g.add_card(0, cid("Thought Courier"), Zone::Graveyard); // Wizard
        let tg = hand(&mut g, 0, "Thwart the Grave");
        let before = tapped_lands(&g, 0);
        act(&mut g, Action::Cast(tg));
        act(&mut g, Action::Target(Target::Object(bears)));
        let legal = g.legal_actions();
        assert!(
            legal.contains(&Action::Target(Target::Object(courier))),
            "{legal:?}"
        );
        let bears2 = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
        assert!(
            !g.legal_actions()
                .contains(&Action::Target(Target::Object(bears2))),
            "not party"
        );
        act(&mut g, Action::Target(Target::Object(courier)));
        settle(&mut g, &mut first);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(g.obj(courier).zone, Zone::Battlefield);
        assert_eq!(tapped_lands(&g, 0) - before, 4, "a party of two: {{2}} less");
        // Up to one: a single target is enough.
        let mut g = table(seats);
        let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
        let tg = hand(&mut g, 0, "Thwart the Grave");
        cast(&mut g, tg, &[Target::Object(bears)]);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    }
}

#[test]
fn coveted_prize_tutors_and_casts_free_with_a_full_party() {
    for seats in [2, 4] {
        let mut g = table(seats);
        for n in [
            "Yotian Medic",
            "Merfolk Looter",
            "Elvish Warrior",
            "Thought Courier",
        ] {
            put(&mut g, 0, n);
        }
        let div = hand(&mut g, 0, "Divination");
        let cp = hand(&mut g, 0, "Coveted Prize");
        let before = tapped_lands(&g, 0);
        act(&mut g, Action::Cast(cp));
        settle(&mut g, &mut first);
        // The free-cast window (CR 608.2g), as the spell finishes resolving.
        assert_eq!(g.pending, Pending::FreeCast(0), "{seats} seats");
        act(&mut g, Action::Cast(div));
        settle(&mut g, &mut first);
        assert_eq!(
            tapped_lands(&g, 0) - before,
            1,
            "{seats} seats: {{4}}{{B}} less four"
        );
        assert_eq!(g.obj(div).zone, Zone::Graveyard, "Divination cast free");
        // No full party: no free cast.
        let mut g = table(seats);
        let div = hand(&mut g, 0, "Divination");
        let cp = hand(&mut g, 0, "Coveted Prize");
        act(&mut g, Action::Cast(cp));
        settle(&mut g, &mut first);
        assert_ne!(g.pending, Pending::FreeCast(0), "no full party");
        assert_eq!(g.obj(div).zone, Zone::Hand);
    }
}

#[test]
fn land_grant_is_free_without_lands_in_hand() {
    for seats in [2, 4] {
        for lands in [false, true] {
            let mut g = table(seats);
            empty_hand(&mut g, 0);
            if lands {
                hand(&mut g, 0, "Plains");
            }
            let forest = g.add_card(0, cid("Forest"), Zone::Library);
            let lg = hand(&mut g, 0, "Land Grant");
            let before = tapped_lands(&g, 0);
            let legal = g.legal_actions();
            assert_eq!(
                legal.contains(&Action::CastAlternative(lg)),
                !lands,
                "{seats} seats, lands: {lands}"
            );
            act(
                &mut g,
                if lands {
                    Action::Cast(lg)
                } else {
                    Action::CastAlternative(lg)
                },
            );
            settle(&mut g, &mut first);
            assert_eq!(g.obj(forest).zone, Zone::Hand);
            assert_eq!(tapped_lands(&g, 0) - before, if lands { 2 } else { 0 });
        }
    }
}

#[test]
fn reach_the_horizon_finds_two_different_names() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let forest = g.add_card(0, cid("Forest"), Zone::Library);
        let rh = hand(&mut g, 0, "Reach the Horizon");
        act(&mut g, Action::Cast(rh));
        let mut picks = 0;
        settle(&mut g, &mut |g: &Game| {
            let legal = g.legal_actions();
            if matches!(g.decision, Some(Decision::Search { .. })) {
                picks += 1;
                if picks == 2 {
                    let plains = legal
                        .iter()
                        .any(|a| matches!(a, Action::Pick(c) if g.def_of(*c).name == "Plains"));
                    assert!(!plains, "a second Plains has the same name");
                    return Action::Pick(forest);
                }
                return *legal
                    .iter()
                    .find(|a| matches!(a, Action::Pick(c) if g.def_of(*c).name == "Plains"))
                    .unwrap();
            }
            legal[0]
        });
        assert_eq!(picks, 2, "{seats} seats");
        assert_eq!(g.obj(forest).zone, Zone::Battlefield);
        assert!(g.obj(forest).tapped);
    }
}

#[test]
fn magewrights_stone_untaps_a_tapper() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let stone = put(&mut g, 0, "Magewright's Stone");
        let looter = put(&mut g, 0, "Merfolk Looter");
        let bears = put(&mut g, 0, "Grizzly Bears");
        g.objects[looter.0 as usize].tapped = true;
        act(&mut g, Action::Activate(stone, 0));
        let legal = g.legal_actions();
        assert!(
            !legal.contains(&Action::Target(Target::Object(bears))),
            "{seats} seats: no {{T}} ability"
        );
        act(&mut g, Action::Target(Target::Object(looter)));
        settle(&mut g, &mut first);
        assert!(!g.obj(looter).tapped);
    }
}

#[test]
fn cauldron_dance_only_in_combat_and_both_halves_leave_at_end() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
        let dragon = hand(&mut g, 0, "Shivan Dragon");
        let cd = hand(&mut g, 0, "Cauldron Dance");
        assert!(
            !g.legal_actions().contains(&Action::Cast(cd)),
            "{seats} seats: main phase"
        );
        advance(&mut g, |g| {
            g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
        });
        act(&mut g, Action::Cast(cd));
        act(&mut g, Action::Target(Target::Object(bears)));
        settle(&mut g, &mut |g: &Game| {
            let legal = g.legal_actions();
            if legal.contains(&Action::Pick(dragon)) {
                Action::Pick(dragon)
            } else {
                legal[0]
            }
        });
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
        assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
        assert!(g.keywords(bears).has(Keywords::HASTE) && g.keywords(dragon).has(Keywords::HASTE));
        advance(&mut g, |g| g.active != 0);
        assert_eq!(g.obj(bears).zone, Zone::Hand, "returned at the end step");
        assert_eq!(g.obj(dragon).zone, Zone::Graveyard, "sacrificed at the end step");
    }
}

const BATCH_C: [&str; 6] = [
    "Teysa Karlov",
    "Alena, Kessig Trapper",
    "Orochi Merge-Keeper",
    "Catalyst Stone",
    "Bring to Light",
    "Emergent Sequence",
];

#[test]
fn batch_c_is_supported() {
    let helpers = ["Blood Artist", "Think Twice", "Hardened Scales"];
    let missing: Vec<&str> = BATCH_C
        .iter()
        .chain(helpers.iter())
        .copied()
        .filter(|n| !set("CMD").unwrap().supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// How many mana `id` makes in one activation, as `p`'s mana sources list it.
fn mana_from(g: &Game, p: usize, id: ObjId) -> usize {
    g.mana_sources(p).iter().filter(|e| e.0 == id).count()
}

/// Targets seat 1 where it can, else the first legal action.
fn at_seat_one(g: &Game) -> Action {
    let legal = g.legal_actions();
    if legal.contains(&Action::Target(Target::Player(1))) {
        Action::Target(Target::Player(1))
    } else {
        legal[0]
    }
}

#[test]
fn teysa_karlov_doubles_dying_triggers_and_arms_tokens() {
    for seats in [2, 4] {
        for teysa in [false, true] {
            let mut g = table(seats);
            if teysa {
                put(&mut g, 0, "Teysa Karlov");
            }
            put(&mut g, 0, "Blood Artist");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let life = g.players[0].life;
            g.move_card(bears, Zone::Graveyard);
            settle(&mut g, &mut at_seat_one);
            let want = if teysa { 2 } else { 1 };
            assert_eq!(g.players[0].life, life + want, "{seats} seats, Teysa: {teysa}");
        }
        // An opponent's creature dying triggers your Blood Artist: doubled too.
        let mut g = table(seats);
        put(&mut g, 0, "Teysa Karlov");
        put(&mut g, 0, "Blood Artist");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let life = g.players[0].life;
        g.move_card(theirs, Zone::Graveyard);
        settle(&mut g, &mut at_seat_one);
        assert_eq!(g.players[0].life, life + 2, "{seats} seats: any creature dying");
        // Creature tokens have vigilance and lifelink; nontoken creatures don't.
        let koh = put(&mut g, 0, "Realm of Koh");
        activate(&mut g, koh, 0, &[]);
        let token = g.permanents(0).find(|&x| g.is_token(x)).expect("a token");
        let k = g.keywords(token);
        assert!(k.has(Keywords::VIGILANCE) && k.has(Keywords::LIFELINK));
        let artist = g
            .permanents(0)
            .find(|&x| g.def_of(x).name == "Blood Artist")
            .unwrap();
        assert!(!g.keywords(artist).has(Keywords::LIFELINK));
    }
}

#[test]
fn alena_adds_the_greatest_power_among_creatures_that_entered_this_turn() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let alena = put(&mut g, 0, "Alena, Kessig Trapper");
        put(&mut g, 0, "Shivan Dragon"); // entered on an earlier turn
        assert_eq!(
            mana_from(&g, 0, alena),
            0,
            "{seats} seats: nothing entered this turn"
        );
        let bears = hand(&mut g, 0, "Grizzly Bears");
        cast(&mut g, bears, &[]);
        assert_eq!(mana_from(&g, 0, alena), 2, "Grizzly Bears entered this turn");
    }
}

#[test]
fn orochi_merge_keeper_makes_two_while_modified() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let orochi = put(&mut g, 0, "Orochi Merge-Keeper");
        assert_eq!(mana_from(&g, 0, orochi), 1, "{seats} seats");
        g.objects[orochi.0 as usize].counters = 1;
        assert_eq!(mana_from(&g, 0, orochi), 2, "a counter");
    }
}

#[test]
fn catalyst_stone_changes_flashback_costs() {
    for seats in [2, 4] {
        for (owner, want) in [(None, 3), (Some(0), 1), (Some(1), 5)] {
            let mut g = table(seats);
            if let Some(q) = owner {
                put(&mut g, q, "Catalyst Stone");
            }
            let tt = g.add_card(0, cid("Think Twice"), Zone::Graveyard);
            let before = tapped_lands(&g, 0);
            act(&mut g, Action::CastFlashback(tt));
            settle(&mut g, &mut first);
            assert_eq!(
                tapped_lands(&g, 0) - before,
                want,
                "{seats} seats, Stone: {owner:?}"
            );
        }
    }
}

/// Taps every land `p` controls but the ones named.
fn tap_all_but(g: &mut Game, p: usize, keep: &[&str]) {
    let mut keep: Vec<&str> = keep.to_vec();
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for x in lands {
        let name = g.def_of(x).name.clone();
        if let Some(i) = keep.iter().position(|&k| k == name.as_str()) {
            keep.remove(i);
        } else {
            g.objects[x.0 as usize].tapped = true;
        }
    }
}

#[test]
fn bring_to_light_converges_and_casts_free() {
    for seats in [2, 4] {
        // Five colors: Kitchen Finks (3) and Grizzly Bears (2) can be found, Shivan Dragon (6) can't.
        let mut g = table(seats);
        let finks = g.add_card(0, cid("Kitchen Finks"), Zone::Library);
        let dragon = g.add_card(0, cid("Shivan Dragon"), Zone::Library);
        tap_all_but(&mut g, 0, &["Plains", "Island", "Swamp", "Mountain", "Forest"]);
        let btl = hand(&mut g, 0, "Bring to Light");
        act(&mut g, Action::Cast(btl));
        settle(&mut g, &mut |g: &Game| {
            let legal = g.legal_actions();
            if matches!(g.decision, Some(Decision::Search { .. })) {
                assert!(legal.contains(&Action::Pick(finks)), "{seats} seats");
                assert!(!legal.contains(&Action::Pick(dragon)));
                return Action::Pick(finks);
            }
            legal[0]
        });
        assert_eq!(g.obj(finks).zone, Zone::Exile);
        assert_eq!(g.pending, Pending::FreeCast(0));
        act(&mut g, Action::Cast(finks));
        settle(&mut g, &mut first);
        assert_eq!(g.obj(finks).zone, Zone::Battlefield, "cast without paying");
        // Two colors: Kitchen Finks (3) is too big.
        let mut g = table(seats);
        let finks = g.add_card(0, cid("Kitchen Finks"), Zone::Library);
        let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
        tap_all_but(&mut g, 0, &["Forest", "Forest", "Island", "Island", "Island"]);
        let btl = hand(&mut g, 0, "Bring to Light");
        act(&mut g, Action::Cast(btl));
        settle(&mut g, &mut |g: &Game| {
            let legal = g.legal_actions();
            if matches!(g.decision, Some(Decision::Search { .. })) {
                assert!(!legal.contains(&Action::Pick(finks)), "{seats} seats: converge 2");
                assert!(legal.contains(&Action::Pick(bears)));
                return Action::Pick(bears);
            }
            legal[0]
        });
        assert_eq!(g.obj(bears).zone, Zone::Exile);
    }
}

#[test]
fn emergent_sequence_animates_the_land_it_finds() {
    for seats in [2, 4] {
        for played in [false, true] {
            let mut g = table(seats);
            if played {
                let land = g.players[0]
                    .hand
                    .iter()
                    .copied()
                    .find(|&x| g.types_of(x).land)
                    .unwrap();
                act(&mut g, Action::PlayLand(land));
                settle(&mut g, &mut first);
            }
            let es = hand(&mut g, 0, "Emergent Sequence");
            let before: Vec<ObjId> = g.permanents(0).collect();
            cast(&mut g, es, &[]);
            let found = g.permanents(0).find(|x| !before.contains(x)).expect("a land");
            assert!(
                g.types_of(found).land && g.types_of(found).creature,
                "{seats} seats"
            );
            assert!(g.has_subtype(found, "Fractal"));
            assert!(g.obj(found).tapped);
            let want = if played { 2 } else { 1 };
            assert_eq!(g.power(found), want, "{seats} seats, played a land: {played}");
            assert_eq!(g.toughness(found), want);
        }
    }
}

const ROUND_6: [&str; 4] = ["Verdant Mastery", "Scuttlemutt", "Dark Sphere", "Toxicrene"];

#[test]
fn round_6_is_supported() {
    let missing: Vec<&str> = ROUND_6
        .iter()
        .copied()
        .filter(|n| !set("CMD").unwrap().supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn alena_doesnt_count_a_creature_only_gained_this_turn() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let alena = put(&mut g, 0, "Alena, Kessig Trapper");
        let dragon = put(&mut g, 1, "Shivan Dragon");
        g.objects[dragon.0 as usize].entered_turn = 0; // entered on an earlier turn
                                                       // Control of it changes this turn (as Threaten would): it didn't enter.
        let turn = g.turn;
        g.objects[dragon.0 as usize].controller = 0;
        g.objects[dragon.0 as usize].since_turn = turn;
        assert_eq!(mana_from(&g, 0, alena), 0, "{seats} seats");
    }
}

/// Answers a search with the cards named, in order, then `No`.
fn search_for(names: &'static [&'static str]) -> impl FnMut(&Game) -> Option<Action> {
    let mut i = 0;
    move |g: &Game| {
        let legal = g.legal_actions();
        let want = names.get(i)?;
        let a = legal
            .iter()
            .find(|a| matches!(a, Action::Pick(c) if g.def_of(*c).name == *want))
            .copied();
        i += 1;
        a.or(Some(Action::No))
    }
}

#[test]
fn verdant_mastery_the_player_places_every_land() {
    for seats in [2, 4] {
        for alt in [true, false] {
            let mut g = table(seats);
            for n in ["Forest", "Island", "Swamp", "Mountain"] {
                g.add_card(0, cid(n), Zone::Library);
            }
            let vm = hand(&mut g, 0, "Verdant Mastery");
            let before = tapped_lands(&g, 0);
            act(
                &mut g,
                if alt {
                    Action::CastAlternative(vm)
                } else {
                    Action::Cast(vm)
                },
            );
            let mut search = search_for(&["Forest", "Island", "Swamp", "Mountain"]);
            let mut asked_player = false;
            settle(&mut g, &mut |g: &Game| {
                let legal = g.legal_actions();
                let pick = |n: &str| {
                    *legal
                        .iter()
                        .find(|a| matches!(a, Action::Pick(c) if g.def_of(*c).name == n))
                        .unwrap()
                };
                match &g.decision {
                    Some(Decision::Search { .. }) => search(g).unwrap(),
                    Some(Decision::LpPdVerdantPlace { stage: 0, .. }) => pick("Forest"),
                    Some(Decision::LpPdVerdantPlace { stage: 1, .. }) => {
                        asked_player = true;
                        Action::ChoosePlayer(seats - 1)
                    }
                    Some(Decision::LpPdVerdantPlace { cards, .. }) => {
                        let names: Vec<&str> = cards.iter().map(|&c| g.def_of(c).name.as_str()).collect();
                        if names.contains(&"Island") {
                            pick("Island")
                        } else {
                            pick("Swamp")
                        }
                    }
                    _ => legal[0],
                }
            });
            let placed = |g: &Game, n: &str, zone: Zone| {
                g.objects
                    .iter()
                    .filter(|o| o.zone == zone && g.def_of(o.id).name == n)
                    .filter(|o| zone != Zone::Battlefield || o.tapped && o.since_turn == g.turn)
                    .map(|o| o.controller)
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                tapped_lands(&g, 0) - before - 2,
                if alt { 4 } else { 6 },
                "{seats} seats, alt {alt}"
            );
            if alt {
                assert_eq!(
                    placed(&g, "Forest", Zone::Battlefield),
                    vec![seats - 1],
                    "{seats} seats: the opponent's"
                );
                assert_eq!(asked_player, seats > 2, "which opponent, only with a choice");
            } else {
                assert!(
                    placed(&g, "Forest", Zone::Hand).len() == 1
                        || placed(&g, "Forest", Zone::Battlefield) == vec![0]
                );
            }
            assert_eq!(placed(&g, "Island", Zone::Battlefield), vec![0]);
            assert_eq!(placed(&g, "Swamp", Zone::Battlefield), vec![0]);
            assert_eq!(placed(&g, "Mountain", Zone::Hand).len(), 1, "the rest to hand");
        }
    }
}

#[test]
fn scuttlemutt_makes_a_creature_the_chosen_colors() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let sm = put(&mut g, 0, "Scuttlemutt");
        let bears = put(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Activate(sm, 0));
        act(&mut g, Action::Target(Target::Object(bears)));
        settle(&mut g, &mut |g: &Game| match &g.decision {
            Some(Decision::LpPdColorsOfChoice { next, .. }) => {
                if *next == 1 || *next == 3 {
                    Action::Yes
                } else {
                    Action::No
                }
            }
            _ => first(g),
        });
        assert_eq!(
            g.colors_of(bears),
            [false, true, false, true, false],
            "{seats} seats: blue and red"
        );
        advance(&mut g, |g| g.active != 0);
        assert_eq!(
            g.colors_of(bears),
            [false, false, false, false, true],
            "until end of turn"
        );
        // At least one color: with none chosen, the last is Yes only.
        let mut g = table(seats);
        let sm = put(&mut g, 0, "Scuttlemutt");
        let bears = put(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Activate(sm, 0));
        act(&mut g, Action::Target(Target::Object(bears)));
        let mut last = Vec::new();
        settle(&mut g, &mut |g: &Game| match &g.decision {
            Some(Decision::LpPdColorsOfChoice { next: 4, .. }) => {
                last = g.legal_actions();
                Action::Yes
            }
            Some(Decision::LpPdColorsOfChoice { .. }) => Action::No,
            _ => first(g),
        });
        assert_eq!(last, vec![Action::Yes]);
        assert_eq!(g.colors_of(bears), [false, false, false, false, true]);
    }
}

#[test]
fn dark_sphere_prevents_half_rounded_down() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let sphere = put(&mut g, 0, "Dark Sphere");
        let dragon = put(&mut g, 1, "Shivan Dragon"); // 5/5 flying
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
        if seats == 2 {
            act(&mut g, Action::Attack(dragon));
        } else {
            act(&mut g, Action::AttackPlayer(dragon, 0));
        }
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        act(&mut g, Action::Activate(sphere, 0));
        settle(&mut g, &mut |g: &Game| {
            if matches!(g.decision, Some(Decision::ChooseDamageSource { .. })) {
                Action::Pick(dragon)
            } else {
                first(g)
            }
        });
        let life = g.players[0].life;
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(
            life - g.players[0].life,
            3,
            "{seats} seats: 5 damage, 2 prevented"
        );
    }
}

#[test]
fn toxicrene_lands_tap_for_any_color_and_lose_other_abilities() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let koh = put(&mut g, 0, "Realm of Koh");
        assert!(
            g.legal_actions().contains(&Action::Activate(koh, 0)),
            "{seats} seats"
        );
        let theirs = put(&mut g, 1, "Realm of Koh");
        put(&mut g, 1, "Toxicrene"); // anyone's: "All lands"
        assert!(
            !g.legal_actions().contains(&Action::Activate(koh, 0)),
            "lost its other ability"
        );
        for (p, land) in [(0, koh), (1, theirs)] {
            let m: Vec<_> = g.mana_sources(p).into_iter().filter(|e| e.0 == land).collect();
            assert_eq!(m.len(), 1);
            assert!(m[0].1.colors.iter().all(|&c| c), "any color");
        }
        let plains = g.permanents(0).find(|&x| g.def_of(x).name == "Plains").unwrap();
        let m: Vec<_> = g.mana_sources(0).into_iter().filter(|e| e.0 == plains).collect();
        assert!(
            m.len() == 1 && m[0].1.colors.iter().all(|&c| c),
            "a basic too (its intrinsic ability is gone)"
        );
    }
}
