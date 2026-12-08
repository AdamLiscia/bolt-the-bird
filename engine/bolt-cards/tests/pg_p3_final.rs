//! Part 3 (lane PD) final sweep: scripts/pg_p3_final.rs. Two- and four-seat tests (seat 0 active).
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

const BATCH1: [&str; 10] = [
    "Life's Legacy",
    "Nasty End",
    "Kitchen Finks",
    "Woodfall Primus",
    "Bloodflow Connoisseur",
    "Slate of Ancestry",
    "Fiend Hunter",
    "Leonin Relic-Warder",
    "Rocco, Cabaretti Caterer",
    "Samwise the Stouthearted",
];

#[test]
fn batch_one_is_supported() {
    for n in BATCH1 {
        supported(n);
    }
}

/// Casts `c` sacrificing player 0's only creature, answering every choice with the first legal one.
fn cast_first(g: &mut Game, c: ObjId) {
    let victim = g.creatures(0).next().expect("a creature to sacrifice");
    act(g, Action::CastWith(c, victim));
    settle(g, &mut first);
}

#[test]
fn lifes_legacy_draws_the_sacrificed_power_and_nasty_end_counts_legendary() {
    for seats in [2, 4] {
        let mut g = table(seats);
        put(&mut g, 0, "Serra Angel"); // 4 power
        let h = g.players[0].hand.len();
        let l = hand(&mut g, 0, "Life's Legacy");
        cast_first(&mut g, l);
        assert_eq!(g.players[0].hand.len(), h + 4, "{seats} seats");
        let mut g = table(seats);
        put(&mut g, 0, "Ragavan, Nimble Pilferer");
        let h = g.players[0].hand.len();
        let e = hand(&mut g, 0, "Nasty End");
        cast_first(&mut g, e);
        assert_eq!(g.players[0].hand.len(), h + 3, "legendary: three");
        let mut g = table(seats);
        put(&mut g, 0, "Grizzly Bears");
        let h = g.players[0].hand.len();
        let e = hand(&mut g, 0, "Nasty End");
        cast_first(&mut g, e);
        assert_eq!(g.players[0].hand.len(), h + 2);
    }
}

#[test]
fn kitchen_finks_gains_and_persists_once() {
    let mut g = table(2);
    let f = hand(&mut g, 0, "Kitchen Finks");
    let life = g.players[0].life;
    cast(&mut g, f, &[]);
    assert_eq!(g.players[0].life, life + 2);
    let mut g = table(2);
    let f = put(&mut g, 0, "Kitchen Finks");
    // Persist: a -1/-1 counter the first time, not the second.
    g.move_card(f, Zone::Graveyard);
    settle(&mut g, &mut first);
    let back: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.def_of(x).name == "Kitchen Finks")
        .collect();
    assert_eq!(back.len(), 1, "returned with persist");
    assert_eq!(g.obj(back[0]).counters, -1);
    g.move_card(back[0], Zone::Graveyard);
    settle(&mut g, &mut first);
    assert_eq!(
        g.permanents(0)
            .filter(|&x| g.def_of(x).name == "Kitchen Finks")
            .count(),
        0
    );
}

#[test]
fn woodfall_primus_destroys_a_noncreature_permanent() {
    let mut g = table(4);
    let ring = put(&mut g, 2, "Sol Ring");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let p = hand(&mut g, 0, "Woodfall Primus");
    act(&mut g, Action::Cast(p));
    settle(&mut g, &mut |g: &Game| {
        let legal = g.legal_actions();
        assert!(
            !legal.contains(&Action::Target(Target::Object(bears))),
            "noncreature only"
        );
        if legal.contains(&Action::Target(Target::Object(ring))) {
            Action::Target(Target::Object(ring))
        } else {
            legal[0]
        }
    });
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
}

#[test]
fn bloodflow_connoisseur_and_slate_of_ancestry() {
    let mut g = table(2);
    let b = put(&mut g, 0, "Bloodflow Connoisseur");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(b, 0, bears));
    settle(&mut g, &mut first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).counters, 1);
    let mut g = table(2);
    let s = put(&mut g, 0, "Slate of Ancestry");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Serra Angel");
    hand(&mut g, 0, "Grizzly Bears");
    let n = g
        .def_of(s)
        .activated
        .iter()
        .position(|a| !a.ability.effects.is_empty())
        .unwrap();
    let go = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(x, k) | Action::ActivateWith(x, k, _) if x == s && k == n))
        .expect("Slate can activate");
    act(&mut g, go);
    settle(&mut g, &mut first);
    assert_eq!(g.players[0].hand.len(), 2, "hand discarded, a card per creature");
}

#[test]
fn fiend_hunter_and_relic_warder_return_what_they_exiled() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let angel = put(&mut g, seats - 1, "Serra Angel");
        let ring = put(&mut g, 1, "Sol Ring");
        let fh = hand(&mut g, 0, "Fiend Hunter");
        act(&mut g, Action::Cast(fh));
        settle(&mut g, &mut |g: &Game| {
            let legal = g.legal_actions();
            if legal.contains(&Action::Target(Target::Object(angel))) {
                Action::Target(Target::Object(angel))
            } else if legal.contains(&Action::Yes) {
                Action::Yes
            } else {
                legal[0]
            }
        });
        assert_eq!(g.obj(angel).zone, Zone::Exile, "{seats} seats");
        g.move_card(fh, Zone::Graveyard);
        settle(&mut g, &mut first);
        let back = g
            .battlefield
            .iter()
            .any(|&x| g.def_of(x).name == "Serra Angel" && g.obj(x).owner == seats - 1);
        assert!(back, "returned when Fiend Hunter left");
        let rw = hand(&mut g, 0, "Leonin Relic-Warder");
        act(&mut g, Action::Cast(rw));
        settle(&mut g, &mut |g: &Game| {
            let legal = g.legal_actions();
            if legal.contains(&Action::Target(Target::Object(ring))) {
                Action::Target(Target::Object(ring))
            } else if legal.contains(&Action::Yes) {
                Action::Yes
            } else {
                legal[0]
            }
        });
        assert_eq!(g.obj(ring).zone, Zone::Exile);
    }
}

/// Old wording: if Fiend Hunter leaves before its enters ability resolves, the creature is exiled
/// for good.
#[test]
fn fiend_hunter_gone_first_exiles_for_good() {
    let mut g = table(2);
    let angel = put(&mut g, 1, "Serra Angel");
    let fh = hand(&mut g, 0, "Fiend Hunter");
    act(&mut g, Action::Cast(fh));
    // Resolve the creature spell; stop when the trigger asks for its target.
    advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
    act(&mut g, Action::Target(Target::Object(angel)));
    g.move_card(fh, Zone::Graveyard);
    settle(&mut g, &mut |g: &Game| {
        let legal = g.legal_actions();
        if legal.contains(&Action::Yes) {
            Action::Yes
        } else {
            legal[0]
        }
    });
    assert_eq!(g.obj(angel).zone, Zone::Exile);
}

#[test]
fn rocco_searches_up_to_x_only_when_cast() {
    let mut g = table(2);
    let big = g.add_card(0, cid("Serra Angel"), Zone::Library); // mana value 5
    let small = g.add_card(0, cid("Grizzly Bears"), Zone::Library); // 2
    let r = hand(&mut g, 0, "Rocco, Cabaretti Caterer");
    act(&mut g, Action::CastX(r, 2));
    let mut offered_big = false;
    settle(&mut g, &mut |g: &Game| {
        let legal = g.legal_actions();
        offered_big |= legal.contains(&Action::Pick(big));
        if legal.contains(&Action::Pick(small)) {
            Action::Pick(small)
        } else if legal.contains(&Action::Yes) {
            Action::Yes
        } else {
            legal[0]
        }
    });
    assert!(!offered_big, "mana value X or less");
    assert_eq!(g.obj(small).zone, Zone::Battlefield);
}

#[test]
fn samwise_returns_a_permanent_card_that_died_this_turn() {
    let mut g = table(2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let old = g.add_card(0, cid("Sol Ring"), Zone::Graveyard);
    g.move_card(bears, Zone::Graveyard);
    settle(&mut g, &mut first);
    let s = hand(&mut g, 0, "Samwise the Stouthearted");
    act(&mut g, Action::Cast(s));
    let mut offered_old = false;
    settle(&mut g, &mut |g: &Game| {
        let legal = g.legal_actions();
        offered_old |= legal.contains(&Action::Target(Target::Object(old)));
        if legal.contains(&Action::Target(Target::Object(bears))) {
            Action::Target(Target::Object(bears))
        } else {
            legal[0]
        }
    });
    assert!(
        !offered_old,
        "only cards put there from the battlefield this turn"
    );
    assert_eq!(g.obj(bears).zone, Zone::Hand);
}

// ---- Batch 2: the statics (each behind a per-game seen bit) and the rest ----

const BATCH2: [&str; 9] = [
    "Torpor Orb",
    "Leonin Arbiter",
    "Sanctum Prelate",
    "Kataki, War's Wage",
    "Shield Sphere",
    "Gandalf the White",
    "Tenuous Truce",
    "Ratadrabik of Urborg",
    "War of the Last Alliance",
];

#[test]
fn batch_two_is_supported() {
    for n in BATCH2 {
        supported(n);
    }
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

fn attack(g: &mut Game, seats: usize, c: ObjId, q: usize) {
    if seats == 2 {
        act(g, Action::Attack(c));
    } else {
        act(g, Action::AttackPlayer(c, q));
    }
}

#[test]
fn torpor_orb_stops_creatures_entering_from_triggering() {
    for seats in [2, 4] {
        let mut g = table(seats);
        put(&mut g, seats - 1, "Torpor Orb");
        let life = g.players[0].life;
        let finks = hand(&mut g, 0, "Kitchen Finks");
        cast(&mut g, finks, &[]);
        assert_eq!(g.obj(finks).zone, Zone::Battlefield);
        assert_eq!(g.players[0].life, life, "{seats} seats: no enters trigger");
        // A creature dying still triggers (persist).
        g.move_card(finks, Zone::Graveyard);
        settle(&mut g, &mut first);
        let back = g.permanents(0).any(|x| g.def_of(x).name == "Kitchen Finks");
        assert!(back, "persist still triggers");
        assert_eq!(g.players[0].life, life, "and returning doesn't gain");
    }
}

#[test]
fn leonin_arbiter_asks_for_two_once_a_turn() {
    for seats in [2, 4] {
        let mut g = table(seats);
        put(&mut g, seats - 1, "Leonin Arbiter");
        for name in [
            "Sol Ring",
            "Mind Stone",
            "Arcane Signet",
            "Llanowar Elves",
            "Serra Angel",
        ] {
            g.add_card(0, cid(name), Zone::Library);
        }
        // Not paid: the search finds nothing (no library card on offer), and still shuffles.
        let dt = hand(&mut g, 0, "Demonic Tutor");
        let hand_before = g.players[0].hand.len();
        let order = g.players[0].library.clone();
        let (mut asked, mut offered) = (0, Vec::new());
        act(&mut g, Action::Cast(dt));
        settle(&mut g, &mut |g: &Game| {
            match g.decision {
                Some(Decision::MayPay { .. }) => {
                    asked += 1;
                    return Action::No;
                }
                Some(Decision::Search { .. }) => offered = g.legal_actions(),
                _ => {}
            }
            first(g)
        });
        assert_eq!(asked, 1, "{seats} seats");
        assert_eq!(offered, vec![Action::No], "nothing in the library can be found");
        assert_eq!(g.obj(dt).zone, Zone::Graveyard);
        assert_eq!(g.players[0].hand.len(), hand_before - 1);
        assert_ne!(g.players[0].library, order, "then shuffle still happens");
        // Paid: the search happens, and the rest of the turn needs no more payments.
        for round in 0..2 {
            let dt = hand(&mut g, 0, "Demonic Tutor");
            let (mut asked, mut searched) = (0, false);
            act(&mut g, Action::Cast(dt));
            settle(&mut g, &mut |g: &Game| {
                match g.decision {
                    Some(Decision::MayPay { .. }) => {
                        asked += 1;
                        return Action::Yes;
                    }
                    Some(Decision::Search { .. }) => searched = g.legal_actions().len() > 1,
                    _ => {}
                }
                first(g)
            });
            assert_eq!(
                (asked, searched),
                (1 - round, true),
                "{seats} seats, round {round}"
            );
        }
    }
}

#[test]
fn leonin_arbiter_covers_every_kind_of_library_search() {
    for seats in [2, 4] {
        // Bribery searches an opponent's library: not paid, nothing is found; they still shuffle.
        let mut g = table(seats);
        put(&mut g, seats - 1, "Leonin Arbiter");
        let angel = g.add_card(1, cid("Serra Angel"), Zone::Library);
        let order = g.players[1].library.clone();
        let bribery = hand(&mut g, 0, "Bribery");
        let mut asked = 0;
        act(&mut g, Action::Cast(bribery));
        settle(&mut g, &mut |g: &Game| {
            if matches!(g.decision, Some(Decision::MayPay { .. })) {
                asked += 1;
                return Action::No;
            }
            if g.legal_actions().contains(&Action::Target(Target::Player(1))) {
                return Action::Target(Target::Player(1));
            }
            let legal = g.legal_actions();
            assert!(
                !legal.contains(&Action::Pick(angel)),
                "{seats} seats: the Angel isn't findable"
            );
            legal[0]
        });
        assert_eq!(asked, 1, "{seats} seats");
        assert_eq!(g.obj(angel).zone, Zone::Library);
        assert_ne!(g.players[1].library, order, "that player still shuffles");
        // Finale of Devastation (library and/or graveyard): not paid, only the graveyard is searched.
        let mut g = table(seats);
        put(&mut g, seats - 1, "Leonin Arbiter");
        let elves = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
        let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
        let finale = hand(&mut g, 0, "Finale of Devastation");
        let mut picks = Vec::new();
        act(&mut g, Action::CastX(finale, 2));
        settle(&mut g, &mut |g: &Game| {
            if matches!(g.decision, Some(Decision::MayPay { .. })) {
                return Action::No;
            }
            if matches!(g.decision, Some(Decision::LookPick { .. })) {
                picks = g.legal_actions();
                return Action::Pick(bears);
            }
            first(g)
        });
        assert!(picks.contains(&Action::Pick(bears)), "{seats} seats: {picks:?}");
        assert!(!picks.contains(&Action::Pick(elves)));
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    }
}

#[test]
fn sanctum_prelate_locks_noncreature_spells_of_the_chosen_value() {
    for seats in [2, 4] {
        let mut g = table(seats);
        // An opponent's Prelate, already on the battlefield with 1 chosen.
        let prelate = put(&mut g, seats - 1, "Sanctum Prelate");
        g.objects[prelate.0 as usize].chosen_number = Some(1);
        let ring = hand(&mut g, 0, "Sol Ring");
        let elves = hand(&mut g, 0, "Llanowar Elves");
        let stone = hand(&mut g, 0, "Mind Stone");
        let legal = g.legal_actions();
        assert!(
            !legal.contains(&Action::Cast(ring)),
            "{seats} seats: mana value 1"
        );
        assert!(legal.contains(&Action::Cast(elves)), "creatures aren't locked");
        assert!(legal.contains(&Action::Cast(stone)), "mana value 2 isn't");
    }
    // Cast, it asks for the number as it enters.
    let mut g = table(2);
    let pr = hand(&mut g, 0, "Sanctum Prelate");
    let mut chose = false;
    act(&mut g, Action::Cast(pr));
    settle(&mut g, &mut |g: &Game| {
        if matches!(g.decision, Some(Decision::ChooseNumber { .. })) {
            chose = true;
            return Action::Amount(2);
        }
        first(g)
    });
    advance(&mut g, |g| {
        g.pending == Pending::Priority(0) && g.items.is_empty() && g.decision.is_none()
    });
    assert!(chose);
    assert_eq!(g.obj(pr).chosen_number, Some(2));
    let stone = hand(&mut g, 0, "Mind Stone");
    assert!(!g.legal_actions().contains(&Action::Cast(stone)));
}

#[test]
fn sanctum_prelate_forbids_free_casts_too() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let prelate = put(&mut g, seats - 1, "Sanctum Prelate");
        g.objects[prelate.0 as usize].chosen_number = Some(1);
        put(&mut g, 0, "Serra Angel");
        let ring = hand(&mut g, 0, "Sol Ring");
        let elves = hand(&mut g, 0, "Llanowar Elves");
        let rishkar = hand(&mut g, 0, "Rishkar's Expertise");
        act(&mut g, Action::Cast(rishkar));
        advance(&mut g, |g| g.pending == Pending::FreeCast(0));
        let legal = g.legal_actions();
        assert!(legal.contains(&Action::Cast(elves)), "{seats} seats: {legal:?}");
        assert!(
            !legal.contains(&Action::Cast(ring)),
            "a free cast is still a cast"
        );
    }
}

#[test]
fn kataki_makes_each_artifact_ask_at_its_controllers_upkeep() {
    for seats in [2, 4] {
        let mut g = table(seats);
        put(&mut g, 0, "Kataki, War's Wage");
        let ring = put(&mut g, 1, "Sol Ring");
        let stone = put(&mut g, 1, "Mind Stone");
        advance(&mut g, |g| matches!(g.decision, Some(Decision::PayUpkeep { .. })));
        assert_eq!(g.active, 1, "{seats} seats");
        let Some(Decision::PayUpkeep { source, .. }) = g.decision else {
            unreachable!()
        };
        assert_eq!(source, ring);
        act(&mut g, Action::Yes);
        let Some(Decision::PayUpkeep { source, .. }) = g.decision else {
            panic!("the second artifact asks: {:?}", g.decision)
        };
        assert_eq!(source, stone);
        act(&mut g, Action::No);
        assert_eq!(g.obj(ring).zone, Zone::Battlefield);
        assert_eq!(g.obj(stone).zone, Zone::Graveyard);
    }
}

#[test]
fn shield_sphere_loses_toughness_each_block() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let angel = put(&mut g, 0, "Grizzly Bears"); // no flying
        let sphere = put(&mut g, 1, "Shield Sphere");
        assert_eq!(g.toughness(sphere), 6);
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
        attack(&mut g, seats, angel, 1);
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(1));
        act(
            &mut g,
            Action::Block {
                blocker: sphere,
                attacker: angel,
            },
        );
        act(&mut g, Action::FinishBlocks);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(
            g.obj(sphere).zone,
            Zone::Battlefield,
            "{seats} seats: 2 damage, toughness 5"
        );
        assert_eq!(g.toughness(sphere), 5);
    }
}

#[test]
fn gandalf_flashes_legendary_and_artifact_spells_and_doubles_their_triggers() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let ring = hand(&mut g, 0, "Sol Ring");
        let thalia = hand(&mut g, 0, "Thalia, Guardian of Thraben");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(1)));
        assert_eq!(g.pending, Pending::Priority(0));
        assert!(
            !g.legal_actions().contains(&Action::Cast(ring)),
            "no flash without Gandalf"
        );
        put(&mut g, 0, "Gandalf the White");
        let legal = g.legal_actions();
        assert!(legal.contains(&Action::Cast(ring)), "{seats} seats: artifact");
        assert!(legal.contains(&Action::Cast(thalia)), "legendary");
        assert!(!legal.contains(&Action::Cast(bears)), "neither");
        settle(&mut g, &mut first);
        // Solemn Simulacrum (an artifact): entering searches twice, dying draws twice.
        let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
        let before = lands(&g);
        let solemn = hand(&mut g, 0, "Solemn Simulacrum");
        act(&mut g, Action::Cast(solemn));
        settle(&mut g, &mut yes);
        assert_eq!(lands(&g), before + 2, "{seats} seats: enters trigger twice");
        let library = g.players[0].library.len();
        g.move_card(solemn, Zone::Graveyard);
        settle(&mut g, &mut yes);
        assert_eq!(g.players[0].library.len(), library - 2, "dies trigger twice");
        // A nonlegendary, nonartifact creature isn't doubled.
        let before = g.players[0].life;
        let finks = hand(&mut g, 0, "Kitchen Finks");
        cast(&mut g, finks, &[]);
        assert_eq!(g.players[0].life, before + 2);
    }
}

#[test]
fn tenuous_truce_draws_on_their_end_step_and_breaks_on_attack() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let truce = hand(&mut g, 0, "Tenuous Truce");
        cast(&mut g, truce, &[Target::Player(1)]);
        assert_eq!(g.obj(truce).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(g.obj(truce).enchanted_player, Some(1));
        let libs = |g: &Game| (g.players[0].library.len(), g.players[1].library.len());
        advance(&mut g, |g| g.active == 1 && g.step == Step::Main2);
        let (a, b) = libs(&g);
        advance(&mut g, |g| g.active != 1);
        assert_eq!(
            libs(&g),
            (a - 1, b - 1),
            "both draw on the enchanted player's end step"
        );
        // On the controller's next turn: attacking someone else is fine, the enchanted player isn't.
        let angel = put(&mut g, 0, "Serra Angel");
        advance(&mut g, |g| {
            g.active == 0 && g.pending == Pending::DeclareAttackers(0)
        });
        if seats == 4 {
            attack(&mut g, seats, angel, 2);
            act(&mut g, Action::FinishAttacks);
            settle(&mut g, &mut first);
            assert_eq!(g.obj(truce).zone, Zone::Battlefield, "attacking another player");
            advance(&mut g, |g| {
                g.active == 0 && g.pending == Pending::DeclareAttackers(0)
            });
        }
        attack(&mut g, seats, angel, 1);
        act(&mut g, Action::FinishAttacks);
        settle(&mut g, &mut first);
        assert_eq!(
            g.obj(truce).zone,
            Zone::Graveyard,
            "attacking the enchanted player"
        );
    }
}

#[test]
fn ratadrabik_copies_dying_legends_as_zombies() {
    for seats in [2, 4] {
        let mut g = table(seats);
        put(&mut g, 0, "Ratadrabik of Urborg");
        let thalia = put(&mut g, 0, "Thalia, Guardian of Thraben");
        let bears = put(&mut g, 0, "Grizzly Bears");
        g.move_card(bears, Zone::Graveyard);
        settle(&mut g, &mut first);
        g.move_card(thalia, Zone::Graveyard);
        settle(&mut g, &mut first);
        let copies: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
        assert_eq!(copies.len(), 1, "{seats} seats: only the legend is copied");
        let t = copies[0];
        assert_eq!(g.def_of(t).name, "Thalia, Guardian of Thraben");
        assert!(!g.types_of(t).legendary);
        assert!(g.has_subtype(t, "Zombie"));
        assert!(g.colors_of(t)[2], "black");
        assert_eq!((g.power(t), g.toughness(t)), (2, 2));
    }
}

#[test]
fn ratadrabik_copy_has_its_exceptions_as_it_enters() {
    for seats in [2, 4] {
        let mut g = table(seats);
        put(&mut g, 0, "Ratadrabik of Urborg");
        put(&mut g, 0, "Gandalf the White");
        put(&mut g, 0, "Virulent Emissary");
        let jirina = put(&mut g, 0, "Jirina, Dauntless General");
        let life = g.players[0].life;
        g.move_card(jirina, Zone::Graveyard);
        // Each copy's own enters trigger (target player's graveyard) stops here: it already is a
        // nonlegendary 2/2 black Zombie.
        let mut checked = 0;
        settle(&mut g, &mut |g: &Game| {
            for t in g.permanents(0).filter(|&x| g.is_token(x)) {
                assert!(!g.types_of(t).legendary);
                assert!(g.has_subtype(t, "Zombie"));
                assert_eq!((g.power(t), g.toughness(t)), (2, 2));
                checked += 1;
            }
            first(g)
        });
        assert!(checked > 0, "{seats} seats");
        let copies = g.permanents(0).filter(|&x| g.is_token(x)).count();
        // Gandalf: a legendary creature leaving triggers Ratadrabik twice; the copies aren't
        // legendary as they enter, so Virulent Emissary triggers once for each.
        assert_eq!(copies, 2, "{seats} seats");
        assert_eq!(g.players[0].life, life + 2);
    }
}

#[test]
fn war_of_the_last_alliance_tutors_legends() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let thalia = g.add_card(0, cid("Thalia, Guardian of Thraben"), Zone::Library);
        let war = hand(&mut g, 0, "War of the Last Alliance");
        cast(&mut g, war, &[]);
        assert_eq!(g.obj(thalia).zone, Zone::Hand, "{seats} seats: chapter I");
    }
}

/// Puts a new `name` card on top of seat `p`'s library.
fn on_top_of(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    let lib = &mut g.players[p].library;
    lib.retain(|&x| x != c);
    lib.push(c);
    c
}

/// Integration (p2-r4): Leonin Arbiter (lane PD) and Aven Mindcensor (lane PB) both out. Not paid:
/// nothing from the library; paid: only the top four as the search began.
#[test]
fn leonin_arbiter_and_aven_mindcensor_together() {
    for seats in [2, 4] {
        let mut g = table(seats);
        put(&mut g, seats - 1, "Leonin Arbiter");
        put(&mut g, seats - 1, "Aven Mindcensor");
        let fifth = on_top_of(&mut g, 0, "Serra Angel");
        let mut top = Vec::new();
        for name in ["Mind Stone", "Arcane Signet", "Llanowar Elves", "Sol Ring"] {
            top.push(on_top_of(&mut g, 0, name));
        }
        for paid in [false, true] {
            let dt = hand(&mut g, 0, "Demonic Tutor");
            let mut offered: Vec<Action> = Vec::new();
            act(&mut g, Action::Cast(dt));
            settle(&mut g, &mut |g: &Game| {
                match g.decision {
                    Some(Decision::MayPay { .. }) => return if paid { Action::Yes } else { Action::No },
                    Some(Decision::Search { .. }) if offered.is_empty() => offered = g.legal_actions(),
                    _ => {}
                }
                first(g)
            });
            let picks: Vec<ObjId> = offered
                .iter()
                .filter_map(|a| match *a {
                    Action::Pick(c) if g.obj(c).owner == 0 => Some(c),
                    _ => None,
                })
                .collect();
            if paid {
                assert!(
                    !picks.is_empty(),
                    "{seats} seats: paid, the search finds something"
                );
                assert!(!picks.contains(&fifth), "{seats} seats: not the fifth card");
                assert!(
                    picks.iter().all(|c| top.contains(c)),
                    "{seats} seats: only the top four: {picks:?}"
                );
            } else {
                assert_eq!(
                    offered,
                    vec![Action::No],
                    "{seats} seats: not paid, nothing found"
                );
                // The unpaid search shuffled: put the five back on top for the paid round.
                for &c in std::iter::once(&fifth).chain(&top) {
                    let lib = &mut g.players[0].library;
                    lib.retain(|&x| x != c);
                    lib.push(c);
                }
            }
        }
    }
}
