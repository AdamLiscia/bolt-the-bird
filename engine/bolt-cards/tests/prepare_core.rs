//! Prepare (Secrets of Strixhaven), the shared core piece in bolt-core/src/game/prepare.rs, on a
//! test card: Grizzly Bears that enters prepared, with "Test Study: Draw a card." as its spell.
#![allow(dead_code)]

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::card::Prepare;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CommanderOptions, Effect, Game, ManaCost, ObjId, Omen, Pending, Step, Who, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD").unwrap().index_of(name).unwrap()
}

/// An `n`-seat Commander game with the test card appended to the pool; returns its number.
fn game(n: usize) -> (Game, usize) {
    let mut defs = set("CMD").unwrap().defs.as_ref().clone();
    let mut d = defs[cid("Grizzly Bears")].clone();
    d.name = "Test Bear // Test Study".into();
    d.prepare = Prepare {
        card: true,
        enters_prepared: true,
    };
    d.omen = Some(Omen {
        name: "Test Study".into(),
        cost: ManaCost::parse("{1}{U}").expect("cost"),
        instant: false,
        spell: Ability::new(vec![], vec![Effect::Draw { who: Who::You, n: 1 }]),
    });
    let bear = defs.len();
    defs.push(d);
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let cmd: Vec<Vec<usize>> = (0..n).map(|_| vec![cid("Bello, Bard of the Brambles")]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(Arc::new(defs), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for land in ["Island", "Forest"] {
            for _ in 0..3 {
                let id = g.add_card(p, cid(land), Zone::Battlefield);
                g.objects[id.0 as usize].since_turn = 0;
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    (g, bear)
}

fn resolve(g: &mut Game) {
    let mut guard = 0;
    while !g.items.is_empty() || !g.triggered.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => g.legal_actions()[0],
        };
        act(g, a);
    }
}

#[test]
fn a_prepared_permanent_casts_one_copy_of_its_spell() {
    for n in [2, 4] {
        let (mut g, bear) = game(n);
        let card = g.add_card(0, bear, Zone::Hand);
        assert!(
            !g.legal_actions().contains(&Action::CastOmen(card)),
            "not from hand"
        );
        act(&mut g, Action::Cast(card));
        resolve(&mut g);
        assert_eq!(g.obj(card).zone, Zone::Battlefield);
        assert!(g.is_prepared(card), "enters prepared");
        assert!(g.legal_actions().contains(&Action::CastOmen(card)));
        let hand = g.players[0].hand.len();
        act(&mut g, Action::CastOmen(card));
        assert!(!g.is_prepared(card), "casting the copy unprepares it");
        resolve(&mut g);
        assert_eq!(
            g.players[0].hand.len(),
            hand + 1,
            "{n} seats: Test Study drew a card"
        );
        assert_eq!(g.obj(card).zone, Zone::Battlefield, "the permanent stays");
        assert!(g.players[0].graveyard.is_empty(), "the copy ceased to exist");
        assert!(!g.legal_actions().contains(&Action::CastOmen(card)), "used up");
        // Prepared again, then a new object: not prepared (CR 400.7).
        g.become_prepared(card);
        assert!(g.is_prepared(card));
        let id: ObjId = card;
        g.objects[id.0 as usize].zcc += 1;
        assert!(!g.is_prepared(card));
    }
}
