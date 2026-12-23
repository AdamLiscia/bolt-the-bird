//! Push 4 core lane entercopy2: the older cards that enter as a copy are asked what to copy however they
//! enter: reanimated, blinked, put onto the battlefield (game/w4c_entercopy.rs). Helpers copied from
//! tests/w4_c_entercopy.rs.

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Zone};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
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

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

/// A player is asked what a permanent enters as a copy of.
fn enters_as_copy(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::EnterAsCopy { .. }))
}

/// Seat 0 casts `spell` (at `targets`, in order) and it resolves up to the first question of a card that
/// enters as a copy, or until nothing is left to do.
fn cast_until_asked(g: &mut Game, spell: &str, targets: &[ObjId]) {
    let card = hand(g, 0, spell);
    act(g, Action::Cast(card));
    let mut targets = targets.iter();
    resolve(g, |g| match g.pending {
        Pending::ChooseTarget(_) => match targets.next() {
            Some(&t) => Action::Target(obj(t)),
            None => first(g),
        },
        _ => first(g),
    });
}

/// Goes on until `enters_as_copy` or nothing is left on the stack.
fn resolve(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !enters_as_copy(g)
        && (!g.items.is_empty() || !g.triggered.is_empty() || !matches!(g.pending, Pending::Priority(_)))
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// The cards offered to be copied (`No` is always offered too).
fn offered(g: &Game) -> Vec<ObjId> {
    assert!(enters_as_copy(g), "asked: {:?}", g.pending);
    let l = g.legal_actions();
    assert!(l.contains(&Action::No));
    let mut v: Vec<ObjId> = l
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect();
    v.sort_by_key(|x| x.0);
    v
}

fn name(g: &Game, x: ObjId) -> String {
    g.def_of(x).name.clone()
}

#[test]
fn every_older_clone_is_asked_when_it_is_put_onto_the_battlefield() {
    // (clone, the spell that puts it there, what it copies, whose)
    for (clone, by, of, whose) in [
        ("Phantasmal Image", "Zombify", "Elvish Visionary", 1),
        ("Naga Fleshcrafter", "Zombify", "Elvish Visionary", 1),
        ("Clever Impersonator", "Zombify", "Sol Ring", 1),
        ("Phyrexian Metamorph", "Zombify", "Sol Ring", 1),
        ("Sakashima the Impostor", "Zombify", "Elvish Visionary", 1),
        ("Sakashima of a Thousand Faces", "Zombify", "Elvish Visionary", 0),
        ("Mockingbird", "Zombify", "Memnite", 1),
        (
            "Glasspool Mimic // Glasspool Shore",
            "Zombify",
            "Elvish Visionary",
            0,
        ),
        ("Spark Double", "Zombify", "Elvish Visionary", 0),
        ("Omni-Changeling", "Zombify", "Elvish Visionary", 1),
        ("Flesh Duplicate", "Zombify", "Elvish Visionary", 1),
        ("Progenitor Mimic", "Zombify", "Elvish Visionary", 1),
        ("Chameleon, Master of Disguise", "Zombify", "Elvish Visionary", 0),
        ("Altered Ego", "Zombify", "Elvish Visionary", 1),
        ("Cursed Mirror", "Open the Vaults", "Elvish Visionary", 1),
        ("Mirrormade", "Open the Vaults", "Sol Ring", 1),
        ("Sculpting Steel", "Open the Vaults", "Sol Ring", 1),
        ("Masterwork of Ingenuity", "Open the Vaults", "Swiftfoot Boots", 1),
        ("Copy Artifact", "Open the Vaults", "Sol Ring", 1),
        ("Copy Enchantment", "Open the Vaults", "Propaganda", 1),
        ("Imposter Mech", "Open the Vaults", "Elvish Visionary", 1),
    ] {
        for n in [2, 4] {
            let mut g = multi(n);
            let of = put(&mut g, if whose == 0 { 0 } else { n - 1 }, of);
            let card = graveyard(&mut g, 0, clone);
            let targets = if by == "Zombify" { vec![card] } else { vec![] };
            cast_until_asked(&mut g, by, &targets);
            assert_eq!(
                g.obj(card).zone,
                Zone::Battlefield,
                "{clone}: asked before it dies as a 0/0"
            );
            assert_eq!(g.pending, Pending::Decide(0), "{clone}");
            assert_eq!(offered(&g), [of], "{clone}");
            act(&mut g, Action::Pick(of));
            resolve(&mut g, first);
            assert_eq!(g.obj(card).zone, Zone::Battlefield, "{clone}");
            assert_eq!(name(&g, card), name(&g, of), "{clone}");
        }
    }
}

#[test]
fn clones_of_cards_in_graveyards_are_asked_too() {
    for n in [2, 4] {
        // Body Double: any creature card in a graveyard (it has left its own).
        let mut g = multi(n);
        let bears = graveyard(&mut g, n - 1, "Grizzly Bears");
        let card = graveyard(&mut g, 0, "Body Double");
        cast_until_asked(&mut g, "Zombify", &[card]);
        assert_eq!(offered(&g), [bears]);
        act(&mut g, Action::Pick(bears));
        resolve(&mut g, first);
        assert_eq!(name(&g, card), "Grizzly Bears");

        // Activated Sleeper: only one that died this turn.
        let mut g = multi(n);
        graveyard(&mut g, 0, "Elvish Visionary");
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        g.objects[bears.0 as usize].damage = 5;
        let card = graveyard(&mut g, 0, "Activated Sleeper");
        cast_until_asked(&mut g, "Zombify", &[card]);
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        assert_eq!(offered(&g), [bears]);
        act(&mut g, Action::Pick(bears));
        resolve(&mut g, first);
        assert_eq!(name(&g, card), "Grizzly Bears");

        // The Mimeoplasm: the card to copy, then the one whose power is the counters.
        let mut g = multi(n);
        let bears = graveyard(&mut g, n - 1, "Grizzly Bears");
        let visionary = graveyard(&mut g, 0, "Elvish Visionary");
        let card = graveyard(&mut g, 0, "The Mimeoplasm");
        cast_until_asked(&mut g, "Zombify", &[card]);
        assert_eq!(offered(&g).len(), 2);
        act(&mut g, Action::Pick(visionary));
        assert_eq!(g.legal_actions(), [Action::Pick(bears)]);
        act(&mut g, Action::Pick(bears));
        resolve(&mut g, first);
        assert_eq!(name(&g, card), "Elvish Visionary");
        assert_eq!(g.obj(card).counters, 2);
        assert!([bears, visionary].iter().all(|&x| g.obj(x).zone == Zone::Exile));
    }
}

#[test]
fn a_reanimated_image_triggers_as_what_it_copies() {
    for n in [2, 4] {
        let mut g = multi(n);
        let visionary = put(&mut g, n - 1, "Elvish Visionary");
        let card = graveyard(&mut g, 0, "Phantasmal Image");
        cast_until_asked(&mut g, "Zombify", &[card]);
        let before = g.players[0].hand.len();
        act(&mut g, Action::Pick(visionary));
        resolve(&mut g, first);
        assert_eq!(g.players[0].hand.len(), before + 1, "it drew a card");
        assert!(g.has_subtype(card, "Illusion") && g.has_subtype(card, "Elf"));
    }
}

/// Blinked, it's a new object and may copy something else, or nothing.
#[test]
fn a_blinked_image_is_asked_again() {
    for n in [2, 4] {
        for again in [true, false] {
            let mut g = multi(n);
            let bears = put(&mut g, n - 1, "Grizzly Bears");
            let visionary = put(&mut g, n - 1, "Elvish Visionary");
            let card = graveyard(&mut g, 0, "Naga Fleshcrafter");
            cast_until_asked(&mut g, "Zombify", &[card]);
            act(&mut g, Action::Pick(bears));
            resolve(&mut g, first);
            assert_eq!(name(&g, card), "Grizzly Bears");
            cast_until_asked(&mut g, "Cloudshift", &[card]);
            assert_eq!(offered(&g), [bears, visionary]);
            act(
                &mut g,
                if again {
                    Action::Pick(visionary)
                } else {
                    Action::No
                },
            );
            resolve(&mut g, first);
            if again {
                assert_eq!(name(&g, card), "Elvish Visionary");
            } else {
                assert_eq!(g.obj(card).zone, Zone::Graveyard, "a 0/0");
            }
        }
    }
}

/// Mockingbird: "with mana value less than or equal to the amount of mana spent to cast this creature":
/// none for the object that comes back.
#[test]
fn a_blinked_mockingbird_had_no_mana_spent_on_it() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, n - 1, "Grizzly Bears");
        let card = hand(&mut g, 0, "Mockingbird");
        act(&mut g, Action::CastX(card, 2));
        resolve(&mut g, first);
        assert_eq!(offered(&g), [bears]);
        act(&mut g, Action::Pick(bears));
        resolve(&mut g, first);
        cast_until_asked(&mut g, "Cloudshift", &[card]);
        assert!(!enters_as_copy(&g), "nothing it may copy");
        assert_eq!(name(&g, card), "Mockingbird");
        let memnite = put(&mut g, n - 1, "Memnite");
        cast_until_asked(&mut g, "Cloudshift", &[card]);
        assert_eq!(offered(&g), [memnite]);
    }
}

#[test]
fn with_nothing_to_copy_there_is_no_question() {
    for n in [2, 4] {
        let mut g = multi(n);
        let card = graveyard(&mut g, 0, "Phantasmal Image");
        cast_until_asked(&mut g, "Zombify", &[card]);
        assert!(!enters_as_copy(&g));
        assert_eq!(g.obj(card).zone, Zone::Graveyard, "a 0/0");
    }
}

/// Who puts it onto the battlefield under their control chooses, not its owner.
#[test]
fn its_controller_chooses() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let card = graveyard(&mut g, n - 1, "Spark Double");
        cast_until_asked(&mut g, "Reanimate", &[card]);
        assert_eq!(g.pending, Pending::Decide(0));
        assert_eq!(offered(&g), [bears], "a creature its controller controls");
        act(&mut g, Action::Pick(bears));
        resolve(&mut g, first);
        assert_eq!((g.obj(card).controller, g.obj(card).counters), (0, 1));
    }
}

/// CR 614.12: what enters at the same time isn't on the battlefield yet when it's chosen what to copy.
/// Synth Infiltrator is one of the newer cards.
#[test]
fn clones_do_not_copy_what_enters_with_them() {
    for n in [2, 4] {
        for clone in ["Phantasmal Image", "Synth Infiltrator"] {
            let mut g = multi(n);
            let there = put(&mut g, n - 1, "Elvish Visionary");
            let bears = graveyard(&mut g, 0, "Grizzly Bears");
            let two = [0; 2].map(|_| graveyard(&mut g, 0, clone));
            cast_until_asked(&mut g, "Rise of the Dark Realms", &[]);
            for k in 0..2 {
                assert_eq!(offered(&g), [there], "{clone}, number {k}");
                act(&mut g, Action::Pick(there));
            }
            resolve(&mut g, first);
            for x in two {
                assert_eq!(name(&g, x), "Elvish Visionary");
            }
            assert_eq!(g.obj(bears).zone, Zone::Battlefield);
            // One that comes later may.
            let late = graveyard(&mut g, 0, clone);
            cast_until_asked(&mut g, "Zombify", &[late]);
            assert_eq!(offered(&g), [there, bears, two[0], two[1]], "{clone}");
        }
    }
}

/// CR 614.12: what's already on the battlefield counts. Under Dress Down ("Creatures lose all abilities.") a
/// creature has no "you may have this creature enter as a copy".
#[test]
fn a_clone_put_under_dress_down_has_nothing_to_ask() {
    for n in [2, 4] {
        for clone in ["Phantasmal Image", "Synth Infiltrator"] {
            let mut g = multi(n);
            put(&mut g, n - 1, "Elvish Visionary");
            put(&mut g, n - 1, "Dress Down");
            let card = graveyard(&mut g, 0, clone);
            cast_until_asked(&mut g, "Zombify", &[card]);
            assert!(!enters_as_copy(&g), "{clone}, {n} seats");
            assert_eq!(g.obj(card).zone, Zone::Graveyard, "{clone}: a 0/0");
        }
    }
}

/// Voq, Torchbearer copies a creature card in a graveyard and keeps his own exceptions.
#[test]
fn a_reanimated_voq_is_asked() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = graveyard(&mut g, n - 1, "Grizzly Bears");
        let card = graveyard(&mut g, 0, "Voq, Torchbearer");
        cast_until_asked(&mut g, "Zombify", &[card]);
        assert_eq!(offered(&g), [bears]);
        act(&mut g, Action::Pick(bears));
        resolve(&mut g, first);
        assert_eq!(name(&g, card), "Grizzly Bears");
        assert!(g.has_subtype(card, "Klingon") && g.has_subtype(card, "Bear"));
    }
}
