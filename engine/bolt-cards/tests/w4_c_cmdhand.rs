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

// ---------------------------------------------------------------- the search's guesses (`determinize`)

/// Commander `c` of `p` in its hand or library without anyone knowing: placed there by hand.
fn hide(g: &mut Game, p: usize, zone: Zone) -> ObjId {
    let c = commander(g, p);
    g.battlefield.retain(|&x| x != c);
    g.objects[c.0 as usize].zone = zone;
    match zone {
        Zone::Hand => g.players[p].hand.push(c),
        _ => g.players[p].library.insert(50, c),
    }
    c
}

/// The worlds `viewer`'s search imagines, each checked: `c` is still its card, no other object is, and
/// it's in one place, its zone's list. Hands and libraries keep their sizes.
fn imagined(g: &Game, viewer: usize, c: ObjId, seeds: u64) -> Vec<Game> {
    let p = g.obj(c).owner;
    let sizes = |g: &Game| -> Vec<(usize, usize)> {
        let all = g.players.iter();
        all.map(|q| (q.hand.len(), q.library.len())).collect()
    };
    let world = |seed| {
        let mut h = g.clone();
        h.determinize(viewer, seed);
        assert_eq!(h.obj(c).def, g.obj(c).def, "seed {seed}: it's still that card");
        let same = |o: &&bolt_core::game::Object| o.owner == p && o.def == g.obj(c).def;
        assert_eq!(h.objects.iter().filter(same).count(), 1, "seed {seed}: one of it");
        let count = |v: &[ObjId]| v.iter().filter(|&&x| x == c).count();
        let places = (count(&h.players[p].hand), count(&h.players[p].library));
        assert_eq!(
            places,
            match h.obj(c).zone {
                Zone::Hand => (1, 0),
                Zone::Library => (0, 1),
                _ => (0, 0),
            }
        );
        for q in &h.players {
            assert!(q.hand.iter().all(|&x| h.obj(x).zone == Zone::Hand));
            assert!(q.library.iter().all(|&x| h.obj(x).zone == Zone::Library));
        }
        assert_eq!(sizes(&h), sizes(g), "seed {seed}");
        h
    };
    (0..seeds).map(world).collect()
}

/// In how many of these worlds `c` is in its owner's hand.
fn in_hand(worlds: &[Game], c: ObjId) -> usize {
    worlds.iter().filter(|h| zone(h, c) == Zone::Hand).count()
}

fn library_place(g: &Game, c: ObjId) -> Option<usize> {
    let lib = &g.players[g.obj(c).owner].library;
    lib.iter().position(|&x| x == c)
}

/// How many different places in the library `c` has in these worlds.
fn library_places(worlds: &[Game], c: ObjId) -> usize {
    let places = worlds.iter().filter_map(|h| library_place(h, c));
    places.collect::<std::collections::BTreeSet<_>>().len()
}

/// Answers `No` to the question about `c`, at the first chance.
fn stays(g: &mut Game, p: usize, c: ObjId) {
    if matches!(g.pending, Pending::Priority(_)) {
        act(g, Action::PassPriority);
    }
    asked(g, p, c);
    act(g, Action::No);
}

#[test]
fn a_hidden_commander_is_itself_somewhere_among_its_owners_hidden_cards() {
    for n in [2, 4] {
        for place in [Zone::Hand, Zone::Library] {
            let (mut g, p) = (game(n), n - 1);
            let c = hide(&mut g, p, place);
            for _ in 0..30 {
                hand(&mut g, p, "Plains");
            }
            let worlds = imagined(&g, 0, c, 200);
            // About a quarter of the hidden cards are in hand, wherever it really is.
            let k = in_hand(&worlds, c);
            assert!(
                (20..=80).contains(&k),
                "{n} seats, really in {place:?}: {k} of 200"
            );
            assert!(library_places(&worlds, c) > 30);
        }
    }
}

#[test]
fn your_own_commander_in_your_library_is_somewhere_in_it() {
    for n in [2, 4] {
        let mut g = game(n);
        let c = hide(&mut g, 0, Zone::Library);
        let kept = [hand(&mut g, 0, "Plains"), hand(&mut g, 0, "Unsummon")];
        let worlds = imagined(&g, 0, c, 60);
        assert_eq!(in_hand(&worlds, c), 0);
        assert!(library_places(&worlds, c) > 20);
        assert!(worlds.iter().all(|h| h.players[0].hand == kept));
        // In your own hand you see it.
        let mut g = game(n);
        let c = hide(&mut g, 0, Zone::Hand);
        assert_eq!(in_hand(&imagined(&g, 0, c, 20), c), 20);
    }
}

#[test]
fn a_commander_everyone_saw_go_to_a_hand_stays_there_while_thats_certain() {
    for n in [2, 4] {
        let (mut g, p) = (game(n), n - 1);
        let c = aim(&mut g, "Unsummon", p);
        act(&mut g, Action::No);
        let certain = |g: &Game| in_hand(&imagined(g, 0, c, 40), c) == 40;
        assert!(certain(&g));
        let top = *g.players[p].library.last().unwrap();
        g.move_card(top, Zone::Hand); // a draw changes nothing about it
        assert!(certain(&g));
        // Another card of that hand goes face down into exile: it could be the commander.
        g.move_card(top, Zone::Exile);
        assert!(certain(&g), "face up it isn't");
        let zcc = g.obj(top).zcc;
        g.face_down_exiled.push((top, zcc));
        assert!(!certain(&g));
        g.face_down_exiled.clear();
        assert!(certain(&g));
        // A card of that hand goes to the library, and nobody else sees which.
        let other = hand(&mut g, p, "Plains");
        g.move_card(other, Zone::Library);
        assert!(!certain(&g));
    }
}

#[test]
fn a_commander_everyone_saw_go_on_top_is_there_until_its_drawn() {
    for (n, p) in [(2, 1), (4, 2)] {
        let mut g = game(n);
        let c = commander(&g, p);
        g.move_card(c, Zone::Graveyard);
        stays(&mut g, p, c);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        aim(&mut g, "Noxious Revival", p);
        act(&mut g, Action::No);
        let top = |h: &Game| h.players[p].library.last() == Some(&c);
        assert!(imagined(&g, 0, c, 40).iter().all(top));
        // Cards that come and go on top of it don't matter.
        let plains = hand(&mut g, p, "Plains");
        g.move_card(plains, Zone::Library);
        let place = library_place(&g, c);
        let worlds = imagined(&g, 0, c, 40);
        assert!(worlds.iter().all(|h| library_place(h, c) == place));
        g.move_card(plains, Zone::Hand);
        // Drawn from there, it's in hand for all to know.
        g.move_card(c, Zone::Hand);
        stays(&mut g, p, c);
        assert_eq!(in_hand(&imagined(&g, 0, c, 40), c), 40);
    }
}

#[test]
fn once_its_owner_could_have_moved_it_only_they_know_where_it_is() {
    let mut g = game(4);
    let c = commander(&g, 0);
    g.move_card(c, Zone::Graveyard);
    stays(&mut g, 0, c);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    aim(&mut g, "Noxious Revival", 0);
    act(&mut g, Action::No);
    let s = hand(&mut g, 0, "Opt"); // "Scry 1. Draw a card."
    cast_at(&mut g, s, &[]);
    run(&mut g);
    assert!(
        matches!(g.decision, Some(Decision::Scry { .. })),
        "{:?}",
        g.decision
    );
    let place = library_place(&g, c);
    let worlds = imagined(&g, 0, c, 20);
    assert!(worlds.iter().all(|h| library_place(h, c) == place));
    assert!(library_places(&imagined(&g, 2, c, 40), c) > 10);
}

#[test]
fn a_commander_shuffled_in_is_anywhere() {
    let mut g = game(4);
    let c = aim(&mut g, "Chaos Warp", 2);
    act(&mut g, Action::No);
    if zone(&g, c) == Zone::Library {
        assert!(library_places(&imagined(&g, 0, c, 60), c) > 20);
    }
}

/// In how many different places of its library `c` ends up in these worlds if its owner says `No`.
fn places_after_no(worlds: Vec<Game>, c: ObjId) -> usize {
    let no = |mut h: Game| {
        act(&mut h, Action::No);
        assert_eq!(zone(&h, c), Zone::Library);
        h
    };
    let after: Vec<Game> = worlds.into_iter().map(no).collect();
    library_places(&after, c)
}

/// Its place is hidden from the first and the last seat: while its owner is asked, and after `No`.
fn is_anywhere(g: &Game, c: ObjId, what: &str) {
    for viewer in [0, g.n_players() - 1] {
        let k = places_after_no(imagined(g, viewer, c, 60), c);
        assert!(k > 20, "{what}, asked, seat {viewer}: {k} places");
        let mut g = g.clone();
        act(&mut g, Action::No);
        assert_eq!(zone(&g, c), Zone::Library);
        assert!(g.players[g.obj(c).owner].library.contains(&c));
        let k = library_places(&imagined(&g, viewer, c, 60), c);
        assert!(k > 20, "{what}, seat {viewer}: {k} places");
    }
}

/// Seat `p`'s commander, now `name`, is sacrificed with `left` cards in the library, if that's given:
/// up to the question.
fn sacrificed(n: usize, p: usize, name: &str, left: Option<usize>) -> (Game, ObjId) {
    let mut g = game(n);
    let c = commander(&g, p);
    g.objects[c.0 as usize].def = cid(name);
    while left.is_some_and(|k| g.players[p].library.len() > k) {
        let top = *g.players[p].library.last().unwrap();
        g.move_card(top, Zone::Exile);
    }
    let edict = hand(&mut g, 0, "Diabolic Edict"); // "Target player sacrifices a creature ..."
    cast_at(&mut g, edict, &[Target::Player(p)]);
    for _ in 0..50 {
        if g.decision == Some(Decision::CommanderToCommandZone { card: c }) {
            break;
        }
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => g.legal_actions()[0],
        };
        act(&mut g, a);
    }
    asked(&g, p, c);
    waits(&g, p, c);
    (g, c)
}

/// "If [this] would be put into a graveyard from anywhere, reveal [it] and shuffle it into its owner's
/// library instead."
#[test]
fn a_commander_shuffled_in_instead_of_dying_is_anywhere() {
    for name in ["Progenitus", "Blightsteel Colossus"] {
        for (n, p) in [(2, 0), (2, 1), (4, 0), (4, 2)] {
            let (g, c) = sacrificed(n, p, name, None);
            is_anywhere(&g, c, &format!("{name} of seat {p}, {n} seats"));
        }
    }
}

/// Milled, it goes from the library to the library, and is put there all the same (CR 903.9b: "from
/// anywhere").
#[test]
fn a_milled_commander_that_is_shuffled_back_is_asked_about() {
    for (n, p) in [(2, 0), (2, 1), (4, 0), (4, 2)] {
        let mut g = game(n);
        let c = hide(&mut g, p, Zone::Library);
        g.objects[c.0 as usize].def = cid("Progenitus");
        g.players[p].library.retain(|&x| x != c);
        g.players[p].library.push(c); // on top
        let size = g.players[p].library.len();
        let mill = hand(&mut g, 0, "Brain Freeze"); // "Target player mills three cards."
        cast_at(&mut g, mill, &[Target::Player(p)]);
        run(&mut g);
        asked(&g, p, c);
        waits(&g, p, c);
        is_anywhere(&g, c, &format!("milled, seat {p} of {n}"));
        for yes in [true, false] {
            let mut g = g.clone();
            act(&mut g, if yes { Action::Yes } else { Action::No });
            assert!(matches!(g.pending, Pending::Priority(_)), "asked once");
            assert_eq!(zone(&g, c), if yes { Zone::Command } else { Zone::Library });
            assert_eq!(g.players[p].library.contains(&c), !yes);
            assert_eq!(g.players[p].library.len(), size - 2 - usize::from(yes));
        }
    }
}

#[test]
fn a_commander_shuffled_into_an_empty_library_is_all_of_it() {
    for (n, p) in [(2, 1), (4, 2)] {
        let (mut g, c) = sacrificed(n, p, "Progenitus", Some(0));
        for _ in 0..5 {
            hand(&mut g, p, "Plains");
        }
        act(&mut g, Action::No);
        assert_eq!(g.players[p].library, [c]);
        assert_eq!(in_hand(&imagined(&g, 0, c, 40), c), 0, "it can't be in hand");
    }
}

/// Endurance: "... puts all the cards from their graveyard on the bottom of their library in a random
/// order."
#[test]
fn a_commander_put_on_the_bottom_in_a_random_order_is_anywhere() {
    for (n, p) in [(2, 1), (4, 2)] {
        let mut g = game(n);
        let c = commander(&g, p);
        g.move_card(c, Zone::Graveyard);
        stays(&mut g, p, c);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        for _ in 0..20 {
            g.add_card(p, cid("Plains"), Zone::Graveyard);
        }
        let endurance = hand(&mut g, 0, "Endurance");
        cast_at(&mut g, endurance, &[]);
        run(&mut g);
        act(&mut g, Action::Target(Target::Player(p)));
        run(&mut g);
        asked(&g, p, c);
        is_anywhere(&g, c, "on the bottom in a random order");
    }
}

/// Timetwister: while the first owner is asked, the others' commanders are in their shuffled libraries.
#[test]
fn commanders_still_to_be_asked_about_are_anywhere_too() {
    let mut g = game(4);
    let all: Vec<ObjId> = (0..4).map(|p| commander(&g, p)).collect();
    for &c in &all {
        g.move_card(c, Zone::Graveyard);
    }
    let s = hand(&mut g, 0, "Timetwister");
    cast_at(&mut g, s, &[]);
    for (p, &c) in all.iter().enumerate() {
        asked(&g, p, c);
        act(&mut g, Action::No);
    }
    run(&mut g);
    asked(&g, 0, all[0]);
    for viewer in [0, 2] {
        assert!(library_places(&imagined(&g, viewer, all[2], 60), all[2]) > 20);
        assert!(places_after_no(imagined(&g, viewer, all[0], 60), all[0]) > 20);
    }
}

#[test]
fn two_partners_are_both_themselves() {
    let mut g = game(4);
    let c = hide(&mut g, 2, Zone::Hand);
    let partner = g.add_card(2, cid("Reyhan, Last of the Abzan"), Zone::Library);
    g.partners[2] = Some(partner);
    for _ in 0..30 {
        hand(&mut g, 2, "Plains");
    }
    let (a, b) = (imagined(&g, 0, c, 200), imagined(&g, 0, partner, 200));
    for (worlds, x) in [(a, c), (b, partner)] {
        let k = in_hand(&worlds, x);
        assert!((20..=80).contains(&k), "{k} of 200");
    }
}

#[test]
fn while_its_owner_is_asked_the_commander_stays_put() {
    for viewer in [0, 1, 2] {
        let mut g = game(4);
        let c = aim(&mut g, "Unsummon", 2);
        assert_eq!(in_hand(&imagined(&g, viewer, c, 20), c), 20);
        act(&mut g, Action::Yes);
        let mut g = game(4);
        let c = aim(&mut g, "Chaos Warp", 2);
        for h in imagined(&g, viewer, c, 20) {
            waits(&h, 2, c);
            asked(&h, 2, c);
        }
    }
}

/// What a commander is besides its card (`w3cc.form`: Clara Oswald's chosen color) stays with it.
#[test]
fn a_hidden_commander_keeps_its_own_form() {
    for place in [Zone::Hand, Zone::Library] {
        let mut g = game(4);
        let c = hide(&mut g, 2, place);
        let mut d = g.def_of(c).clone();
        d.name = "Blue Elves".to_string();
        g.w3cc.forms.push(std::sync::Arc::new(d));
        g.objects[c.0 as usize].w3cc.form = g.w3cc.forms.len() as u32;
        for h in imagined(&g, 0, c, 40) {
            assert_eq!(h.def_of(c).name, "Blue Elves");
            let blue = h.objects.iter().filter(|o| h.def_of(o.id).name == "Blue Elves");
            assert_eq!(blue.count(), 1);
        }
    }
}

/// Face down (manifested) it may be guessed to be another card, and its form is then on the object that
/// is guessed to be it, through every later redeal too: never on another card, and never on two.
#[test]
fn a_face_down_commanders_form_goes_with_its_card() {
    for n in [2, 4] {
        let mut g = game(n);
        let p = n - 1;
        let c = commander(&g, p);
        let mut d = g.def_of(c).clone();
        d.name = "Blue Elves".to_string();
        g.w3cc.forms.push(std::sync::Arc::new(d));
        let form = g.w3cc.forms.len() as u32;
        g.objects[c.0 as usize].w3cc.form = form;
        g.objects[c.0 as usize].face_down = true;
        for name in ["Unsummon", "Harmonize", "Damnation"] {
            hand(&mut g, p, name);
        }
        // Another one, redealt after it.
        let second = put(&mut g, p, "Plains");
        g.objects[second.0 as usize].face_down = true;
        let elves = g.obj(c).def;
        let (mut there, mut elsewhere) = (0, 0);
        for seed in 0..400 {
            let mut h = g.clone();
            h.determinize(0, seed);
            let of_p = || h.objects.iter().filter(|o| o.owner == p);
            let formed: Vec<ObjId> = of_p().filter(|o| o.w3cc.form == form).map(|o| o.id).collect();
            let cards: Vec<ObjId> = of_p().filter(|o| o.def == elves).map(|o| o.id).collect();
            assert_eq!(formed.len(), 1, "{n} seats, seed {seed}: one form");
            assert_eq!(formed, cards, "{n} seats, seed {seed}: the form is on its card");
            if formed == [c] {
                there += 1;
            } else {
                elsewhere += 1;
            }
        }
        assert!(
            there > 0 && elsewhere > 0,
            "{n} seats: {there} there, {elsewhere} elsewhere"
        );
    }
}

/// With no commander in a hidden zone the guesses are the ones made before: the same random numbers for
/// the same cards.
#[test]
fn without_a_hidden_commander_the_guesses_are_as_before() {
    for n in [2, 4] {
        let mut g = game(n);
        for p in 0..n {
            for name in ["Unsummon", "Harmonize", "Damnation", "Plains"] {
                hand(&mut g, p, name);
                g.add_card(p, cid(name), Zone::Library);
            }
        }
        for seed in 0..10 {
            let mut h = g.clone();
            h.determinize(0, seed);
            let mut rng = bolt_core::rng::Rng::new(seed);
            for p in (1..n).chain([0]) {
                let q = &g.players[p];
                let mut ids = q.library.clone();
                if p != 0 {
                    ids = [&q.hand[..], &q.library].concat();
                }
                let mut defs: Vec<usize> = ids.iter().map(|&c| g.obj(c).def).collect();
                rng.shuffle(&mut defs);
                let guessed: Vec<usize> = ids.iter().map(|&c| h.obj(c).def).collect();
                assert_eq!(guessed, defs, "{n} seats, player {p}");
            }
            let next = bolt_core::rng::Rng::new(rng.next_u64());
            assert_eq!(h.rng_state(), next.state());
        }
    }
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
