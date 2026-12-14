//! Dryad Arbor taps for {G} (12-13, Adam's 4-seat game on 8790): its "{T}: Add {G}" is only reminder
//! text, so it had no mana ability; with Forest, Dryad Arbor and Karplusan Forest he had two mana, and
//! Cradle Clearcutter's {2}{G} prototype was never offered. A nonbasic land with basic land types now
//! has their mana abilities (CR 305.6). Helpers copied from tests/bond_lands_mp.rs.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Step, Zone};
use common::{act, resolve_all};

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

fn game4() -> Game {
    game_n(4)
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

/// A card on top of `p`'s library.
/// Adam's board: Forest, Dryad Arbor, Karplusan Forest; Cradle Clearcutter in hand.
fn adams_board(n: usize) -> (Game, ObjId, ObjId) {
    let mut g = game_with(n, 0);
    put(&mut g, 0, "Forest");
    let arbor = put(&mut g, 0, "Dryad Arbor");
    put(&mut g, 0, "Karplusan Forest");
    let cc = hand(&mut g, 0, "Cradle Clearcutter");
    (g, arbor, cc)
}

#[test]
fn dryad_arbor_is_a_forest_that_taps_for_green() {
    supported("Dryad Arbor");
    let defs = &set("CMD").unwrap().defs;
    let d = &defs[cid("Dryad Arbor")];
    let m = d.mana.expect("Dryad Arbor: {T}: Add {G}");
    assert_eq!(m.colors, [false, false, false, false, true]);
    assert!(!m.colorless);
    // Lands that print their mana keep their own (Karplusan Forest: {C}, or {R}/{G} with damage).
    let k = &defs[cid("Karplusan Forest")];
    assert!(k.mana.is_none() || !k.mana.unwrap().colors[0]);
}

#[test]
fn dryad_arbor_pays_for_the_clearcutter_prototype_in_2_and_4_seat_games() {
    for n in [2, 4] {
        let (mut g, arbor, cc) = adams_board(n);
        // Forest and Karplusan Forest are two mana; the third is Dryad Arbor's {G}.
        let legal = g.legal_actions();
        assert!(
            legal.contains(&Action::CastAlternative(cc)),
            "{n} seats: {{2}}{{G}} prototype from three lands"
        );
        assert!(!legal.contains(&Action::Cast(cc)), "{n} seats: not {{6}}");
        act(&mut g, Action::CastAlternative(cc));
        resolve_all(&mut g, &[]);
        assert_eq!(g.obj(cc).zone, Zone::Battlefield, "{n} seats");
        assert_eq!((g.power(cc), g.toughness(cc)), (1, 3), "{n} seats");
        assert!(g.obj(arbor).tapped, "{n} seats: Arbor paid");
    }
}

#[test]
fn a_dryad_arbor_played_this_turn_is_summoning_sick() {
    // Adam's board, but the Arbor arrived this turn: two mana, so no {2}{G} prototype (CR 302.6).
    let mut g = game_with(4, 0);
    put(&mut g, 0, "Forest");
    put(&mut g, 0, "Karplusan Forest");
    let cc = hand(&mut g, 0, "Cradle Clearcutter");
    let arbor = g.add_card(0, cid("Dryad Arbor"), Zone::Hand);
    act(&mut g, Action::PlayLand(arbor));
    assert_eq!(g.obj(arbor).zone, Zone::Battlefield);
    assert!(
        !g.legal_actions().contains(&Action::CastAlternative(cc)),
        "a land creature can't tap the turn it arrives"
    );
    // From the next turn on it can (its controller has had it since the start of the turn).
    g.objects[arbor.0 as usize].since_turn = 0;
    assert!(g.legal_actions().contains(&Action::CastAlternative(cc)));
}
