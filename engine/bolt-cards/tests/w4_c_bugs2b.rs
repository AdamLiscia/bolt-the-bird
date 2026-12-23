//! Push 4 core, lane bugs2b: a clone that returns together with other cards can't copy them
//! (`Game::w4bugs2_effect_next`, game/w4c_bugs2.rs). Helpers copied from handoff/push4/test_helpers.rs.
mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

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

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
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
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

/// The seat pointed at: the only opponent, or seat 2 of four.
fn seat(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// The first of `want` that's legal now, else the first legal action.
fn want(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

/// `cards` were put into player 0's graveyard from the battlefield this turn.
fn died_this_turn(g: &mut Game, cards: &[ObjId]) {
    let turn = g.turn;
    for &c in cards {
        let o = &mut g.objects[c.0 as usize];
        (o.graveyard_turn, o.graveyard_from_battlefield) = (turn, true);
    }
}

/// Runs everything, and what the clone `image` was offered each time it was asked about; it copies
/// `of` if it can.
fn offers(g: &mut Game, image: ObjId, of: ObjId) -> Vec<Vec<Action>> {
    let mut offered = Vec::new();
    run(g, |g: &Game| {
        if matches!(g.decision, Some(Decision::EnterAsCopy { card }) if card == image) {
            offered.push(g.legal_actions());
        }
        want(vec![Action::Pick(of)])(g)
    });
    offered
}

/// What a clone copies is chosen before it enters (CR 614.12a), so not a card that returns with it
/// in the same instruction (CR 608.2f), whichever of the two was chosen first.
#[test]
fn a_clone_cant_copy_the_card_that_returns_with_it() {
    for name in ["Brought Back", "Phantasmal Image"] {
        supported(name);
    }
    for n in [2, 4] {
        for image_first in [false, true] {
            for another in [true, false] {
                let what = format!("Image first: {image_first}, another: {another}, {n} seats");
                let mut g = multi(n);
                let bears = graveyard(&mut g, 0, "Grizzly Bears");
                let image = graveyard(&mut g, 0, "Phantasmal Image");
                let visionary = another.then(|| put(&mut g, seat(n), "Elvish Visionary"));
                died_this_turn(&mut g, &[bears, image]);
                let back = hand(&mut g, 0, "Brought Back");
                act(&mut g, Action::Cast(back));
                let mut order = [bears, image];
                if image_first {
                    order.reverse();
                }
                for c in order {
                    act(&mut g, at(c));
                }
                let offered = offers(&mut g, image, visionary.unwrap_or(bears));
                assert_eq!(g.obj(bears).zone, Zone::Battlefield, "{what}");
                if let Some(v) = visionary {
                    assert_eq!(offered, [vec![Action::Pick(v), Action::No]], "{what}");
                    assert_eq!(g.def_of(image).name, "Elvish Visionary", "{what}");
                } else {
                    // Nothing to copy: a 0/0.
                    assert!(offered.is_empty(), "{what}: {offered:?}");
                    assert_eq!(g.obj(image).zone, Zone::Graveyard, "{what}");
                }
            }
        }
    }
}

/// Moment of Reckoning's "return" chosen twice is two instructions in sequence (CR 700.2d): the
/// clone returned second can copy the card returned first.
#[test]
fn a_clone_can_copy_the_card_an_earlier_mode_returned() {
    supported("Moment of Reckoning");
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let image = graveyard(&mut g, 0, "Phantasmal Image");
        let spell = hand(&mut g, 0, "Moment of Reckoning");
        // The modes are listed by how many are chosen (four first), then by how many destroy: of
        // 5 + 4 + 3, the last is "return" twice.
        act(&mut g, Action::CastModal(spell, 11));
        for c in [bears, image] {
            act(&mut g, at(c));
        }
        let offered = offers(&mut g, image, bears);
        assert_eq!(offered, [vec![Action::Pick(bears), Action::No]], "{n} seats");
        assert_eq!(g.def_of(image).name, "Grizzly Bears", "{n} seats");
        assert_eq!(g.obj(image).zone, Zone::Battlefield, "{n} seats");
    }
}
