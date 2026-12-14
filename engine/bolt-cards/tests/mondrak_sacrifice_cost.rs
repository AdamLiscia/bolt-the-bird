//! Audit 3 (12-14): Mondrak, Glory Dominus's "{1}{W/P}{W/P}, Sacrifice two other artifacts and/or
//! creatures" was offered when the sacrifice would take the only mana for its {1} (a Sol Ring, a
//! Treasure): the two are sacrificed when chosen, before the mana, so the payment failed and the
//! engine rolled the move back (21 times in 20,000 replayed training games).
#![allow(dead_code)]

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Step, Zone};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name}"))
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Player 0's main phase, nothing on the battlefield.
fn bare() -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![plains.as_slice(), plains.as_slice()];
    let c0 = [cid("Najeela, the Blade-Blossom")];
    let c1 = [cid("Ms. Bumbleflower")];
    let cmd: Vec<&[usize]> = vec![&c0, &c1];
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        g.apply(Action::PassPriority).unwrap();
    }
    g
}

fn mondrak_moves(g: &Game, m: ObjId) -> Vec<Action> {
    g.legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::ActivateWith(x, _, _) if *x == m))
        .collect()
}

#[test]
fn mondrak_isnt_offered_when_the_sacrifice_takes_its_only_mana() {
    // Sol Ring is the only mana; the only two victims are Sol Ring and the Bears.
    let mut g = bare();
    let m = put(&mut g, 0, "Mondrak, Glory Dominus");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Grizzly Bears");
    assert!(
        mondrak_moves(&g, m).is_empty(),
        "no pair leaves {{1}} payable: {:?}",
        mondrak_moves(&g, m)
    );
}

#[test]
fn mondrak_spares_the_mana_and_pays() {
    // Sol Ring pays the {1}; the two Bears are the victims. Sol Ring is never offered as one.
    let mut g = bare();
    let m = put(&mut g, 0, "Mondrak, Glory Dominus");
    let ring = put(&mut g, 0, "Sol Ring");
    let b1 = put(&mut g, 0, "Grizzly Bears");
    let b2 = put(&mut g, 0, "Grizzly Bears");
    let moves = mondrak_moves(&g, m);
    assert!(
        !moves
            .iter()
            .any(|a| matches!(a, Action::ActivateWith(_, _, v) if *v == ring)),
        "{moves:?}"
    );
    let first = *moves
        .iter()
        .find(|a| matches!(a, Action::ActivateWith(_, _, v) if *v == b1))
        .expect("the Bears are offered");
    g.apply(first).unwrap();
    let mut guard = 0;
    while !matches!(g.pending, bolt_core::Pending::Priority(_)) && guard < 6 {
        let legal = g.legal_actions();
        assert!(
            !legal.contains(&Action::Pick(ring)),
            "Sol Ring isn't offered as the second: {legal:?}"
        );
        let a = if legal.contains(&Action::Pick(b2)) {
            Action::Pick(b2)
        } else {
            *legal.iter().find(|a| **a != Action::No).unwrap_or(&legal[0])
        };
        g.apply(a).unwrap();
        guard += 1;
    }
    assert_eq!(
        g.objects[ring.0 as usize].zone,
        Zone::Battlefield,
        "Sol Ring stays"
    );
    assert_eq!(g.objects[b1.0 as usize].zone, Zone::Graveyard);
    assert_eq!(g.objects[b2.0 as usize].zone, Zone::Graveyard);
    assert!(
        !g.items.is_empty(),
        "the ability is on the stack, not rolled back"
    );
}
