//! Push 4 core, lane morphcost: casting a card face down costs {3} and no life (CR 702.37a, 702.37c, 702.168a). It
//! also took 2 life, as if a Phyrexian pip had been paid with life: by then the card read as the blank 2/2.

mod common;

use bolt_cards::set;
use bolt_core::{Action, Game, ObjId, Step, Zone};
use common::{act, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// Player 0's first main phase on turn 3 with three Plains.
fn game() -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for _ in 0..3 {
        g.add_card(0, cid("Plains"), Zone::Battlefield);
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn untapped(g: &Game) -> usize {
    g.permanents(0)
        .filter(|&c: &ObjId| g.def_of(c).types.land && !g.obj(c).tapped)
        .count()
}

/// Every nonland card of the pool with morph, megamorph or disguise: three lands tapped, no life lost by anybody.
#[test]
fn a_face_down_cast_costs_three_mana_and_no_life() {
    let set = set("CMD").unwrap();
    let mut seen = Vec::new();
    for (i, d) in set.defs.iter().enumerate() {
        // A land with morph (Zoetic Cavern) isn't offered face down at all yet: an older gap, not this lane's.
        if d.morph.is_none() || d.types.land {
            continue;
        }
        let mut g = game();
        let c = g.add_card(0, i, Zone::Hand);
        let life = [g.players[0].life, g.players[1].life];
        assert!(
            g.legal_actions().contains(&Action::CastAlternative(c)),
            "{} can be cast face down",
            d.name
        );
        act(&mut g, Action::CastAlternative(c));
        assert!(g.obj(c).face_down, "{}", d.name);
        assert_eq!(
            [g.players[0].life, g.players[1].life],
            life,
            "{}: no life is paid",
            d.name
        );
        assert_eq!(untapped(&g), 0, "{}: {{3}}", d.name);
        resolve_all(&mut g, &[]);
        assert_eq!(
            (g.obj(c).zone, g.obj(c).face_down),
            (Zone::Battlefield, true),
            "{}",
            d.name
        );
        assert_eq!(
            [g.players[0].life, g.players[1].life],
            life,
            "{}: nor later",
            d.name
        );
        seen.push(d.name.clone());
    }
    for name in ["Grim Haruspex", "Rattleclaw Mystic", "Sagu Mauler"] {
        assert!(seen.iter().any(|n| n == name), "{name} is in the pool: {seen:?}");
    }
}

/// At 2 life or less it can still be cast, and its caster lives.
#[test]
fn a_face_down_cast_at_one_life_is_safe() {
    let mut g = game();
    let c = g.add_card(0, cid("Grim Haruspex"), Zone::Hand);
    g.players[0].life = 1;
    act(&mut g, Action::CastAlternative(c));
    resolve_all(&mut g, &[]);
    assert_eq!((g.players[0].life, g.obj(c).zone), (1, Zone::Battlefield));
}
