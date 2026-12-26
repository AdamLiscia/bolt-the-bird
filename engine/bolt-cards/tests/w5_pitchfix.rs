//! core-pitchfix: a two-card pitch cost (Commandeer, "exile two blue cards from your hand", the
//! only card with `gr_pc.pitch_blue = 2`) can't name the first pitched card as the second.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A 2-seat Commander game on the CMD pool at player 0's first main phase, five of each basic each.
fn game2() -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![plains.as_slice(), plains.as_slice()];
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..2).map(|p| vec![cid(names[p])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                let id = g.add_card(p, cid(land), Zone::Battlefield);
                g.objects[id.0 as usize].since_turn = 0;
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

/// Player 1 casts `name` on their turn; returns at player 0's priority with it on the stack.
fn opponent_casts(g: &mut Game, name: &str) -> ObjId {
    g.start_turn(4, 1);
    let mut guard = 0;
    while g.step != Step::Main1 {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    let c = hand(g, 1, name);
    act(g, Action::Cast(c));
    while matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) {
        let a = first(g);
        act(g, a);
    }
    while !matches!(g.pending, Pending::Priority(0)) {
        act(g, Action::PassPriority);
    }
    c
}

/// Resolves everything, answering with the first of `want` offered (else the first legal action).
fn run(g: &mut Game, want: &[Action]) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => {
                let l = g.legal_actions();
                want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
            }
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

#[test]
fn commandeer_second_blue_card_is_not_the_first() {
    let mut g = game2();
    let ring = opponent_casts(&mut g, "Sol Ring");
    let c = hand(&mut g, 0, "Commandeer");
    let a = hand(&mut g, 0, "Remand");
    let b = hand(&mut g, 0, "Twincast");
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastWith(c, a)) && l.contains(&Action::CastWith(c, b)));
    act(&mut g, Action::CastWith(c, a));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Pick(b)), "{l:?}");
    assert!(
        !l.contains(&Action::Pick(a)),
        "the first pitched card again: {l:?}"
    );
    assert!(!l.contains(&Action::Pick(c)), "the spell itself: {l:?}");
    act(&mut g, Action::Pick(b));
    run(&mut g, &[Action::Target(Target::Object(ring)), Action::No]);
    assert_eq!(g.obj(a).zone, Zone::Exile, "the first pitched card is paid");
    assert_eq!(g.obj(b).zone, Zone::Exile, "the second pitched card is paid");
    assert_eq!(g.obj(ring).controller, 0);
}

#[test]
fn commandeer_with_three_blue_cards_offers_only_the_other_two() {
    let mut g = game2();
    let _ring = opponent_casts(&mut g, "Sol Ring");
    let c = hand(&mut g, 0, "Commandeer");
    let a = hand(&mut g, 0, "Remand");
    let b = hand(&mut g, 0, "Twincast");
    let d = hand(&mut g, 0, "Disrupting Shoal");
    act(&mut g, Action::CastWith(c, b));
    let picks: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|x| matches!(x, Action::Pick(_)))
        .collect();
    assert_eq!(picks.len(), 2, "{picks:?}");
    assert!(picks.contains(&Action::Pick(a)) && picks.contains(&Action::Pick(d)));
}

#[test]
fn commandeer_with_one_other_blue_card_offers_no_pitch() {
    let mut g = game2();
    let _ring = opponent_casts(&mut g, "Sol Ring");
    let c = hand(&mut g, 0, "Commandeer");
    let a = hand(&mut g, 0, "Remand");
    let _bears = hand(&mut g, 0, "Grizzly Bears"); // not blue
    let l = g.legal_actions();
    assert!(
        !l.iter().any(|x| matches!(x, Action::CastWith(s, _) if *s == c)),
        "only one other blue card: {l:?}"
    );
    assert!(!l.contains(&Action::CastWith(c, a)));
}
