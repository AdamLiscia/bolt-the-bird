//! Cards push 4, core lane cmdhand: with `Game::commander_choice` on, a commander that would be put into
//! its owner's hand or library is asked about too (CR 903.9b), with the question a commander in a
//! graveyard or exile already asks (`Decision::CommanderToCommandZone`). Engine: game/w4c_cmdhand.rs.

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

/// An `n`-seat Commander game: 99 Plains and Llanowar Elves as the commander for every player, five
/// of each basic land each, every commander on the battlefield, no cards in hand, in `first`'s first
/// main phase. `choice` is `Game::commander_choice`; `auto` the option that answers for a seat.
fn game_as(n: usize, first: usize, choice: bool, auto: bool) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let elves = [cid("Llanowar Elves")];
    let cmd: Vec<&[usize]> = (0..n).map(|_| elves.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [auto; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    g.commander_choice = choice;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
        let c = commander(&g, p);
        g.move_card(c, Zone::Battlefield);
    }
    g.start_turn(3, first);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
    }
    g
}

fn game(n: usize) -> Game {
    game_as(n, 0, true, false)
}

fn commander(g: &Game, p: usize) -> ObjId {
    g.commanders[p].unwrap()
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn lands(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.types_of(x).land).count()
}

/// Casts `card` at `targets`.
fn cast_at(g: &mut Game, card: ObjId, targets: &[Target]) {
    act(g, Action::Cast(card));
    for &t in targets {
        act(g, Action::Target(t));
    }
}

/// Passes until a decision is asked or the stack is empty.
fn run(g: &mut Game) {
    let mut guard = 0;
    while matches!(g.pending, Pending::Priority(_)) && !g.items.is_empty() {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// `p` is being asked about commander `c`, with the existing question and its two answers.
fn asked(g: &Game, p: usize, c: ObjId) {
    assert_eq!(g.pending, Pending::Decide(p), "its owner is asked");
    assert_eq!(g.decision, Some(Decision::CommanderToCommandZone { card: c }));
    assert_eq!(g.legal_actions(), [Action::Yes, Action::No]);
}

/// Player 0's `spell` aimed at commander `c` of player `p`, up to the question.
fn aim(g: &mut Game, spell: &str, p: usize) -> ObjId {
    let c = commander(g, p);
    let s = hand(g, 0, spell);
    cast_at(g, s, &[obj(c)]);
    run(g);
    asked(g, p, c);
    c
}

// ---------------------------------------------------------------- hand

#[test]
fn a_bounced_commander_may_stay_in_hand() {
    for (n, p) in [(2, 0), (2, 1), (4, 0), (4, 2)] {
        let mut g = game(n);
        let c = aim(&mut g, "Unsummon", p);
        assert_eq!(zone(&g, c), Zone::Hand);
        act(&mut g, Action::No);
        assert_eq!(zone(&g, c), Zone::Hand);
        assert!(g.players[p].hand.contains(&c));
        assert!(matches!(g.pending, Pending::Priority(_)), "asked once");
        if p == 0 {
            // Cast from hand: no tax now, and none added for later (CR 903.8).
            cast_at(&mut g, c, &[]);
            run(&mut g);
            assert_eq!(zone(&g, c), Zone::Battlefield);
            assert_eq!((g.obj(c).command_zone_casts, g.commander_casts[0]), (0, 0));
        }
    }
}

#[test]
fn a_bounced_commander_may_go_to_the_command_zone() {
    for (n, p) in [(2, 0), (2, 1), (4, 0), (4, 3)] {
        let mut g = game(n);
        let c = aim(&mut g, "Unsummon", p);
        act(&mut g, Action::Yes);
        assert_eq!(zone(&g, c), Zone::Command);
        assert!(!g.players[p].hand.contains(&c));
        assert!(matches!(g.pending, Pending::Priority(_)));
        if p == 0 {
            cast_at(&mut g, c, &[]);
            run(&mut g);
            assert_eq!((g.obj(c).command_zone_casts, g.commander_casts[0]), (1, 1));
        }
    }
}

#[test]
fn the_question_comes_before_the_spells_next_effect() {
    for yes in [true, false] {
        let mut g = game(4);
        let c = aim(&mut g, "Repulse", 1); // "Return target creature to its owner's hand. Draw a card."
        assert!(g.players[0].hand.is_empty(), "the draw waits");
        act(&mut g, if yes { Action::Yes } else { Action::No });
        run(&mut g);
        assert_eq!(g.players[0].hand.len(), 1);
        assert_eq!(zone(&g, c), if yes { Zone::Command } else { Zone::Hand });
    }
}

#[test]
fn several_owners_are_asked_in_turn_order() {
    for n in [2, 4] {
        let first = n / 2;
        let mut g = game_as(n, first, true, false);
        let s = hand(&mut g, first, "Evacuation");
        cast_at(&mut g, s, &[]);
        run(&mut g);
        for k in 0..n {
            let p = (first + k) % n;
            let c = commander(&g, p);
            asked(&g, p, c);
            act(&mut g, if k % 2 == 0 { Action::Yes } else { Action::No });
        }
        assert!(matches!(g.pending, Pending::Priority(_)));
        for k in 0..n {
            let c = commander(&g, (first + k) % n);
            assert_eq!(zone(&g, c), if k % 2 == 0 { Zone::Command } else { Zone::Hand });
        }
    }
}

#[test]
fn commanders_that_died_together_are_asked_about_in_turn_order_too() {
    let mut g = game_as(4, 2, true, false);
    let s = hand(&mut g, 2, "Damnation");
    cast_at(&mut g, s, &[]);
    run(&mut g);
    for p in [2, 3, 0, 1] {
        let c = commander(&g, p);
        asked(&g, p, c);
        act(&mut g, Action::No);
        assert_eq!(zone(&g, c), Zone::Graveyard);
    }
}

#[test]
fn a_stolen_commander_is_its_owners_choice() {
    for (n, p) in [(2, 1), (4, 3)] {
        for yes in [true, false] {
            let mut g = game(n);
            let c = commander(&g, p);
            let steal = hand(&mut g, 0, "Control Magic");
            cast_at(&mut g, steal, &[obj(c)]);
            run(&mut g);
            assert_eq!(g.obj(c).controller, 0);
            aim(&mut g, "Unsummon", p);
            act(&mut g, if yes { Action::Yes } else { Action::No });
            assert_eq!(zone(&g, c), if yes { Zone::Command } else { Zone::Hand });
            assert_eq!(g.players[p].hand.contains(&c), !yes);
            assert!(!g.players[0].hand.contains(&c));
        }
    }
}

#[test]
fn a_commander_returned_as_a_cost_is_asked_about_before_anyone_acts() {
    for yes in [true, false] {
        let mut g = game(4);
        let c = commander(&g, 0);
        // "Return an Elf you control to its owner's hand: Untap target creature."
        let symbiote = put(&mut g, 0, "Wirewood Symbiote");
        act(&mut g, Action::ActivateWith(symbiote, 0, c));
        act(&mut g, Action::Target(obj(symbiote)));
        asked(&g, 0, c);
        assert_eq!(g.items.len(), 1, "the ability is on the stack");
        act(&mut g, if yes { Action::Yes } else { Action::No });
        assert_eq!(g.pending, Pending::Priority(0));
        assert_eq!(g.items.len(), 1);
        assert_eq!(zone(&g, c), if yes { Zone::Command } else { Zone::Hand });
    }
}

#[test]
fn a_drawn_commander_is_asked_about() {
    for yes in [true, false] {
        let mut g = game(4);
        let c = commander(&g, 0);
        g.move_card(c, Zone::Library);
        let s = hand(&mut g, 0, "Harmonize");
        cast_at(&mut g, s, &[]);
        asked(&g, 0, c); // the move above, asked at the first chance
        act(&mut g, Action::No);
        assert_eq!(g.players[0].library.last(), Some(&c));
        run(&mut g);
        asked(&g, 0, c);
        act(&mut g, if yes { Action::Yes } else { Action::No });
        run(&mut g);
        assert_eq!(zone(&g, c), if yes { Zone::Command } else { Zone::Hand });
        assert_eq!(g.players[0].hand.len(), if yes { 2 } else { 3 });
    }
}

#[test]
fn triggers_see_the_zone_that_was_chosen() {
    // Reyhan: "Whenever a creature you control dies or is put into the command zone, if it had one or
    // more +1/+1 counters on it, ..."
    for yes in [true, false] {
        let mut g = game(4);
        put(&mut g, 0, "Reyhan, Last of the Abzan");
        let c = commander(&g, 0);
        g.objects[c.0 as usize].counters = 2;
        aim(&mut g, "Unsummon", 0);
        act(&mut g, if yes { Action::Yes } else { Action::No });
        let triggered = !g.items.is_empty() || matches!(g.pending, Pending::ChooseTarget(0));
        assert_eq!(triggered, yes);
    }
}

// ---------------------------------------------------------------- library

/// `c` waits for its owner's answer where everyone sees it, not in the library.
fn waits(g: &Game, p: usize, c: ObjId) {
    assert_eq!(zone(g, c), Zone::Command);
    assert!(!g.players[p].library.contains(&c));
}

#[test]
fn tucked_on_top() {
    for (n, p) in [(2, 1), (4, 0), (4, 2)] {
        for yes in [true, false] {
            let mut g = game(n);
            let c = commander(&g, p);
            g.move_card(c, Zone::Graveyard);
            act(&mut g, Action::PassPriority);
            asked(&g, p, c);
            act(&mut g, Action::No);
            while g.pending != Pending::Priority(0) {
                act(&mut g, Action::PassPriority);
            }
            aim(&mut g, "Noxious Revival", p); // "Put target card from a graveyard on top ..."
            waits(&g, p, c);
            let size = g.players[p].library.len();
            act(&mut g, if yes { Action::Yes } else { Action::No });
            if yes {
                assert_eq!(zone(&g, c), Zone::Command);
                assert_eq!(g.players[p].library.len(), size);
            } else {
                assert_eq!(zone(&g, c), Zone::Library);
                assert_eq!(g.players[p].library.last(), Some(&c));
                assert_eq!(g.players[p].library.len(), size + 1);
            }
        }
    }
}

#[test]
fn tucked_to_the_bottom() {
    for n in [2, 4] {
        for yes in [true, false] {
            let mut g = game(n);
            let c = commander(&g, 0);
            while !matches!(g.pending, Pending::DeclareAttackers(_)) {
                act(&mut g, Action::PassPriority);
            }
            let hit = if g.multi_combat {
                Action::AttackPlayer(c, 1)
            } else {
                Action::Attack(c)
            };
            act(&mut g, hit);
            act(&mut g, Action::FinishAttacks);
            aim(&mut g, "Condemn", 0); // to the bottom; its controller gains its toughness
            waits(&g, 0, c);
            act(&mut g, if yes { Action::Yes } else { Action::No });
            run(&mut g);
            assert_eq!(g.players[0].life, 41);
            if yes {
                assert_eq!(zone(&g, c), Zone::Command);
                assert!(!g.players[0].library.contains(&c));
            } else {
                assert_eq!(zone(&g, c), Zone::Library);
                assert_eq!(g.players[0].library.first(), Some(&c));
            }
        }
    }
}

#[test]
fn shuffled_in_asks_before_the_top_card_is_revealed() {
    for (n, p) in [(2, 0), (2, 1), (4, 3)] {
        for yes in [true, false] {
            let mut g = game(n);
            let (size, before) = (g.players[p].library.len(), lands(&g, p));
            let c = aim(&mut g, "Chaos Warp", p);
            waits(&g, p, c);
            assert_eq!(lands(&g, p), before, "nothing revealed yet");
            assert_eq!(g.players[p].library.len(), size);
            act(&mut g, if yes { Action::Yes } else { Action::No });
            run(&mut g);
            if yes {
                assert_eq!(zone(&g, c), Zone::Command);
                assert_eq!(lands(&g, p), before + 1, "the top card is a Plains");
                assert_eq!(g.players[p].library.len(), size - 1);
            } else {
                assert_eq!(g.players[p].library.len(), size);
                assert!(matches!(zone(&g, c), Zone::Library | Zone::Battlefield));
            }
        }
    }
}

#[test]
fn a_wheel_asks_between_shuffling_and_drawing() {
    // "Each player shuffles the cards from their hand into their library, then draws that many cards."
    for n in [2, 4] {
        for yes in [true, false] {
            let mut g = game(n);
            let c = commander(&g, 0);
            g.move_card(c, Zone::Hand);
            hand(&mut g, 0, "Plains");
            hand(&mut g, 0, "Plains");
            hand(&mut g, 1, "Plains");
            let s = hand(&mut g, 0, "Winds of Change");
            cast_at(&mut g, s, &[]);
            asked(&g, 0, c);
            act(&mut g, Action::No); // it stays in hand, so the wheel takes it
            run(&mut g);
            asked(&g, 0, c);
            waits(&g, 0, c);
            assert!((0..n).all(|p| g.players[p].hand.is_empty()), "nothing drawn yet");
            act(&mut g, if yes { Action::Yes } else { Action::No });
            while matches!(g.pending, Pending::Decide(_)) {
                asked(&g, 0, c); // drawn again: asked again
                act(&mut g, Action::No);
            }
            run(&mut g);
            assert_eq!((g.players[0].hand.len(), g.players[1].hand.len()), (3, 1));
            if yes {
                assert_eq!(zone(&g, c), Zone::Command);
            } else {
                assert!(matches!(zone(&g, c), Zone::Library | Zone::Hand));
            }
        }
    }
}

#[test]
fn timetwister_asks_every_owner_before_anyone_draws() {
    let mut g = game_as(4, 3, true, false);
    let all: Vec<ObjId> = (0..4).map(|p| commander(&g, p)).collect();
    for &c in &all {
        g.move_card(c, Zone::Graveyard);
    }
    let s = hand(&mut g, 3, "Timetwister");
    cast_at(&mut g, s, &[]);
    for p in [3, 0, 1, 2] {
        asked(&g, p, all[p]);
        act(&mut g, Action::No);
    }
    run(&mut g);
    for p in [3, 0, 1, 2] {
        asked(&g, p, all[p]);
        assert!((0..4).all(|q| g.players[q].hand.is_empty()), "nothing drawn yet");
        act(&mut g, Action::Yes);
    }
    run(&mut g);
    assert!((0..4).all(|q| g.players[q].hand.len() == 7));
    assert!(all.iter().all(|&c| zone(&g, c) == Zone::Command));
}

// ---------------------------------------------------------------- nothing else changes

#[test]
fn with_the_choice_off_it_still_goes_to_the_command_zone() {
    for spell in ["Unsummon", "Chaos Warp"] {
        let mut g = game_as(4, 0, false, false);
        let c = commander(&g, 1);
        let s = hand(&mut g, 0, spell);
        cast_at(&mut g, s, &[obj(c)]);
        run(&mut g);
        assert!(matches!(g.pending, Pending::Priority(_)), "nobody is asked");
        assert_eq!(zone(&g, c), Zone::Command);
    }
}

#[test]
fn the_automatic_answer_covers_hand_and_library() {
    for spell in ["Unsummon", "Chaos Warp"] {
        let mut g = game_as(4, 0, true, true);
        let c = commander(&g, 1);
        let s = hand(&mut g, 0, spell);
        cast_at(&mut g, s, &[obj(c)]);
        run(&mut g);
        assert!(matches!(g.pending, Pending::Priority(_)), "nobody is asked");
        assert_eq!(zone(&g, c), Zone::Command);
    }
}

#[test]
fn a_creature_that_is_no_commander_asks_nothing() {
    let mut g = game(4);
    let elf = put(&mut g, 1, "Llanowar Elves");
    let s = hand(&mut g, 0, "Unsummon");
    cast_at(&mut g, s, &[obj(elf)]);
    run(&mut g);
    assert!(matches!(g.pending, Pending::Priority(_)));
    assert_eq!(zone(&g, elf), Zone::Hand);
}

// Sanctum of Eternity ("{2}, {T}: Return target commander you own from the battlefield to your hand.
// Activate only during your turn.") is on lane ready3's branch: goes live once merged with ready3.
//
// #[test]
// fn sanctum_of_eternity_as_printed() {
//     for yes in [true, false] {
//         let mut g = game(4);
//         let land = put(&mut g, 0, "Sanctum of Eternity");
//         let c = commander(&g, 0);
//         act(&mut g, Action::Activate(land, 0));
//         act(&mut g, Action::Target(obj(c)));
//         run(&mut g);
//         asked(&g, 0, c);
//         act(&mut g, if yes { Action::Yes } else { Action::No });
//         assert_eq!(zone(&g, c), if yes { Zone::Command } else { Zone::Hand });
//     }
// }
