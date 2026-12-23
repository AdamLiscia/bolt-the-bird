//! Lane bugs88: a blinked token doesn't come back (CR 111.8), and Teysa Karlov and Gandalf the White
//! as they leave themselves (CR 603.10a). Table helpers copied from pg_p4_inpool.rs. At 2 and 4 seats.

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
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

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// A Spirit token of seat 0's, made by Realm of Koh.
fn spirit(g: &mut Game) -> ObjId {
    let koh = put(g, 0, "Realm of Koh");
    act(g, Action::Activate(koh, 0));
    settle(g, &mut first);
    let token = g.permanents(0).find(|&x| g.is_token(x));
    token.expect("a Spirit token")
}

/// Both numbers of seats, with the opponent a test uses.
fn tables() -> [(Game, usize); 2] {
    [(table(2), 1), (table(4), 2)]
}

// ---- 1. Blinked tokens ----

#[test]
fn a_blinked_token_stays_away() {
    // CR 111.8: a token that has left the battlefield can't come back onto it.
    for card in [
        "Cloudshift",
        "Ephemerate",
        "Acrobatic Maneuver",
        "Momentary Blink",
        "Essence Flux",
        "Daydream",
    ] {
        supported(card);
        for (mut g, _) in tables() {
            let token = spirit(&mut g);
            put(&mut g, 0, "Virulent Emissary"); // "Whenever another creature you control enters, you gain 1 life."
            let life = g.players[0].life;
            let c = hand(&mut g, 0, card);
            cast(&mut g, c, &[obj(token)]);
            assert_ne!(g.obj(token).zone, Zone::Battlefield, "{card}");
            assert!(g.permanents(0).all(|x| !g.is_token(x)), "{card}");
            assert_eq!(g.players[0].life, life, "{card}: nothing entered");
        }
    }
}

#[test]
fn a_blinked_card_comes_back_beside_a_token_that_doesnt() {
    supported("Ghostly Flicker");
    for (mut g, _) in tables() {
        let token = spirit(&mut g);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let zcc = g.obj(bears).zcc;
        put(&mut g, 0, "Virulent Emissary");
        let life = g.players[0].life;
        let c = hand(&mut g, 0, "Ghostly Flicker");
        cast(&mut g, c, &[obj(token), obj(bears)]);
        assert_ne!(g.obj(token).zone, Zone::Battlefield);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
        assert_ne!(g.obj(bears).zcc, zcc, "a new object");
        assert_eq!(g.players[0].life, life + 1, "only the Bears entered");
    }
}

#[test]
fn tokens_still_enter() {
    for (mut g, _) in tables() {
        let token = spirit(&mut g);
        assert_eq!(g.obj(token).zone, Zone::Battlefield);
        let bounce = hand(&mut g, 0, "Unsummon");
        cast(&mut g, bounce, &[obj(token)]);
        assert_ne!(g.obj(token).zone, Zone::Battlefield);
        let next = spirit(&mut g);
        assert_eq!(g.obj(next).zone, Zone::Battlefield, "another one");
    }
}
