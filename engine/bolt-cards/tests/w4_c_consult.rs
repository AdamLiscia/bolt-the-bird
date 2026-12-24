//! Push 4 core, lane consult: Demonic Consultation's question (bolt-core/src/game/w4c_consult.rs).

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// Bottom to top; the top six are exiled whatever is named.
const LIBRARY: [&str; 10] = [
    "Grizzly Bears",
    "Sol Ring",
    "Wurmcoil Engine",
    "Lightning Bolt",
    "Llanowar Elves",
    "Forest",
    "Ornithopter",
    "Forest",
    "Serra Angel",
    "Colossal Dreadmaw",
];

/// Four seats; seat 0 has this library and has cast Demonic Consultation, whose question is waiting.
fn asked(ready: impl FnOnce(&mut Game)) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..4).map(|_| plains.as_slice()).collect();
    let cmd = vec![cid("Ms. Bumbleflower")];
    let cmd: Vec<&[usize]> = (0..4).map(|_| cmd.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    // The opening library goes to the exile zone, so that no object is lost.
    for c in std::mem::take(&mut g.players[0].library) {
        g.objects[c.0 as usize].zone = Zone::Exile;
        g.exile.push(c);
    }
    for name in LIBRARY {
        g.add_card(0, cid(name), Zone::Library);
    }
    g.add_card(0, cid("Swamp"), Zone::Battlefield);
    ready(&mut g);
    let c = g.add_card(0, cid("Demonic Consultation"), Zone::Hand);
    act(&mut g, Action::Cast(c));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(matches!(g.decision, Some(Decision::NameCardInLibrary { .. })));
    g
}

fn offered(g: &Game) -> Vec<ObjId> {
    let legal = g.legal_actions();
    assert_eq!(legal.last(), Some(&Action::No));
    let cards = legal.into_iter().filter_map(|a| match a {
        Action::Pick(c) => Some(c),
        _ => None,
    });
    cards.collect()
}

fn names(g: &Game) -> Vec<String> {
    offered(g).iter().map(|&c| g.def_of(c).name.clone()).collect()
}

fn library_names(g: &Game, p: usize) -> Vec<String> {
    let cards = g.players[p].library.iter();
    let mut v: Vec<String> = cards.map(|&c| g.def_of(c).name.clone()).collect();
    v.sort();
    v.dedup();
    v
}

/// Seat 0 names this card, or one that isn't offered.
fn name(g: &mut Game, name: &str) {
    let of = |c: &&ObjId| g.def_of(**c).name == name;
    let a = offered(g)
        .iter()
        .find(of)
        .map_or(Action::No, |&c| Action::Pick(c));
    act(g, a);
}

#[test]
fn the_names_dont_give_away_the_order_of_the_library() {
    let g = asked(|_| {});
    assert_eq!(names(&g), library_names(&g, 0), "each name once, by name");
    g.check_invariants().expect("a consistent game");
    let mut tops = Vec::new();
    for seed in 0..40 {
        let mut h = g.clone();
        h.determinize(0, seed);
        assert_eq!(h.legal_actions(), g.legal_actions());
        assert_eq!(names(&h), names(&g));
        let top = *h.players[0].library.last().expect("a card");
        tops.push(h.def_of(top).name.clone());
    }
    tops.sort();
    tops.dedup();
    assert!(tops.len() > 3, "always the same cards on top: {tops:?}");
}

#[test]
fn a_card_of_the_library_itself_is_no_answer() {
    let g = asked(|_| {});
    let legal = g.legal_actions();
    for &c in &g.players[0].library {
        assert!(!legal.contains(&Action::Pick(c)));
        assert!(g.clone().apply(Action::Pick(c)).is_err());
    }
}

#[test]
fn the_named_card_is_dug_up() {
    let mut g = asked(|_| {});
    let ring = g.players[0].library[1];
    name(&mut g, "Sol Ring");
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    assert_eq!(library_names(&g, 0), ["Grizzly Bears"]);
    // One that's only among the top six is exiled with them, and then all the rest.
    let mut g = asked(|_| {});
    name(&mut g, "Serra Angel");
    assert!(g.players[0].library.is_empty());
    // So does naming a card that isn't there.
    let mut g = asked(|_| {});
    name(&mut g, "Demonic Consultation");
    assert!(g.players[0].library.is_empty());
}

#[test]
fn a_face_down_card_of_yours_isnt_given_away_by_a_missing_name() {
    let g = asked(|g| {
        let c = g.add_card(0, cid("Murder"), Zone::Exile);
        g.objects[c.0 as usize].face_down = true;
        g.add_card(0, cid("Duress"), Zone::Exile);
    });
    let v = names(&g);
    assert!(
        v.contains(&"Murder".to_string()),
        "for all you know it's in there"
    );
    assert!(!v.contains(&"Duress".to_string()), "face up in exile");
}

#[test]
fn another_player_imagines_a_library_that_fits_the_names() {
    let g = asked(|g| {
        for name in ["Murder", "Duress"] {
            g.add_card(0, cid(name), Zone::Hand);
        }
    });
    assert_eq!(names(&g), library_names(&g, 0), "not the hand's");
    let mut differs = false;
    for seed in 0..20 {
        let mut h = g.clone();
        h.determinize(1, seed);
        assert_eq!(names(&h), library_names(&h, 0));
        differs |= names(&h) != names(&g);
    }
    assert!(differs, "the names would tell what is in seat 0's hand");
}
