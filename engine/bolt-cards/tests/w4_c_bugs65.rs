//! Push 4 core, lane bugs65: a copy of a spell becomes a token only if the half that was cast is a
//! permanent spell (CR 707.10f): an Adventure, an Omen or a prepared spell is an instant or a
//! sorcery, whatever the card it's printed on. The copies are See Double's ("Copy target spell"),
//! by the caster and by another seat, at 2 and 4 seats.
mod common;

use bolt_cards::set;
use bolt_core::game::{StackKind, MAX_SEATS};
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

const BEAR: &str = "Studious First-Year // Rampant Growth";

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game (99 Plains each), at player 0's first main phase on turn 3, every
/// player with ten of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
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
            for _ in 0..10 {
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

/// The seats and who casts See Double: player 0, who cast the spell, or another seat.
const TABLES: [(usize, usize); 4] = [(2, 0), (2, 1), (4, 0), (4, 2)];

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    g.add_card(p, cid(name), Zone::Hand)
}

fn tokens(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.is_token(x)).collect()
}

fn no_tokens(g: &Game, what: &str) {
    for p in 0..g.n_players() {
        let names: Vec<&str> = tokens(g, p).iter().map(|&x| g.name_of(x)).collect();
        assert!(names.is_empty(), "{what}: seat {p} has the tokens {names:?}");
    }
}

/// A target, a card found or yes: the first of these offered, else the first legal action.
fn answer(g: &Game) -> Action {
    let l = g.legal_actions();
    let wanted = |a: &&Action| matches!(a, Action::Target(_) | Action::Pick(_) | Action::Yes);
    *l.iter().find(wanted).unwrap_or(&l[0])
}

fn asked(g: &Game) -> bool {
    matches!(
        g.pending,
        Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
    )
}

/// Resolves everything on the stack; true if a copy of a spell was ever on it.
fn settle(g: &mut Game) -> bool {
    let mut copied = false;
    for _ in 0..500 {
        copied |= g.items.iter().any(|i| i.kind == StackKind::SpellCopy);
        let a = if asked(g) {
            answer(g)
        } else if g.items.is_empty() && g.triggered.is_empty() {
            return copied;
        } else {
            Action::PassPriority
        };
        act(g, a);
    }
    panic!("stuck at {:?} {:?}", g.pending, g.decision);
}

/// Player 0 does `cast`; `q` copies that spell with See Double, and everything resolves.
fn copied(g: &mut Game, cast: Action, q: usize) {
    act(g, cast);
    while asked(g) {
        let a = answer(g);
        act(g, a);
    }
    let spell = g.items.last().expect("the spell on the stack").source;
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
    let double = hand(g, q, "See Double");
    act(g, Action::CastModal(double, 0));
    act(g, Action::Target(Target::Object(spell)));
    assert!(settle(g), "a copy was made");
}

// ------------------------------------------------------------------ halves that make no token

#[test]
fn a_copied_adventure_on_a_creature_makes_no_token() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
        let knight = hand(&mut g, 0, "Rimrock Knight // Boulder Rush");
        copied(&mut g, Action::CastOmen(knight), q);
        assert_eq!(g.power(dreadmaw), 6 + 2 + 2, "{n}, {q}: both pumped it");
        no_tokens(&g, "Boulder Rush");
        assert_eq!(g.obj(knight).zone, Zone::Exile, "the card is on its adventure");
    }
}

#[test]
fn a_copied_adventure_on_an_enchantment_makes_no_token() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        put(&mut g, 0, "Colossal Dreadmaw");
        let virtue = hand(&mut g, 0, "Virtue of Persistence // Locthwain Scorn");
        copied(&mut g, Action::CastOmen(virtue), q);
        for p in 0..n {
            // "You gain 2 life", once for the spell and once for its copy.
            let gains = i32::from(p == 0) + i32::from(p == q);
            assert_eq!(g.players[p].life, 40 + 2 * gains, "{n}, {q}: seat {p}");
        }
        no_tokens(&g, "Locthwain Scorn");
    }
}

#[test]
fn a_copied_adventure_on_a_land_makes_no_token() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let midgar = hand(&mut g, 0, "Midgar, City of Mako // Reactor Raid");
        copied(&mut g, Action::CastOmen(midgar), q);
        no_tokens(&g, "Reactor Raid");
    }
}

#[test]
fn a_copied_omen_makes_no_token() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let sagu = hand(&mut g, 0, "Sagu Wildling");
        let cards = |g: &Game| g.players.iter().map(|p| p.hand.len()).collect::<Vec<_>>();
        let mut expected = cards(&g);
        copied(&mut g, Action::CastOmen(sagu), q);
        expected[q] += 1; // the caster's own land replaces the card cast
        assert_eq!(cards(&g), expected, "{n}, {q}: a basic land each");
        no_tokens(&g, "Roost Seek");
        assert!(g.players.iter().all(|p| p.life == 40), "no Wildling entered");
        assert_eq!(g.obj(sagu).zone, Zone::Library, "the card is shuffled in");
    }
}

#[test]
fn a_copied_prepared_spell_makes_no_token() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let bear = hand(&mut g, 0, BEAR);
        act(&mut g, Action::Cast(bear));
        settle(&mut g);
        assert!(g.is_prepared(bear));
        copied(&mut g, Action::CastOmen(bear), q);
        for p in 0..n {
            let lands = g.permanents(p).filter(|&x| g.types_of(x).land).count();
            let grown = usize::from(p == 0) + usize::from(p == q);
            assert_eq!(lands, 50 + grown, "{n}, {q}: seat {p}");
        }
        no_tokens(&g, "Rampant Growth");
    }
}

#[test]
fn a_copied_right_half_of_a_split_card_makes_no_token() {
    // As before this lane: neither half is a permanent.
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let fire = hand(&mut g, 0, "Fire // Ice");
        copied(&mut g, Action::CastOmen(fire), q);
        no_tokens(&g, "Ice");
    }
}

// ------------------------------------------------------------------ copies that become tokens

/// `q` copies the spell `cast` and has one token, a copy of it; nobody else has any.
fn one_token(g: &mut Game, cast: Action, q: usize) -> ObjId {
    copied(g, cast, q);
    let t = tokens(g, q);
    assert_eq!(t.len(), 1, "seat {q}'s copy became a token");
    for p in (0..g.n_players()).filter(|&p| p != q) {
        assert!(tokens(g, p).is_empty(), "seat {p}");
    }
    t[0]
}

#[test]
fn a_copied_creature_spell_becomes_a_token() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let c = hand(&mut g, 0, "Colossal Dreadmaw");
        let t = one_token(&mut g, Action::Cast(c), q);
        assert_eq!(g.name_of(t), "Colossal Dreadmaw");
        assert_eq!(g.obj(c).zone, Zone::Battlefield, "the card too");
    }
}

#[test]
fn the_creature_half_of_an_adventure_or_omen_card_becomes_a_token() {
    for (n, q) in TABLES {
        for name in ["Rimrock Knight // Boulder Rush", "Sagu Wildling", BEAR] {
            let mut g = game_n(n);
            let c = hand(&mut g, 0, name);
            let t = one_token(&mut g, Action::Cast(c), q);
            assert_eq!(g.name_of(t), g.name_of(c), "{name}");
            assert!(g.types_of(t).creature, "{name}");
        }
    }
}

#[test]
fn a_copied_prototyped_spell_becomes_a_token() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let c = hand(&mut g, 0, "Cradle Clearcutter");
        let t = one_token(&mut g, Action::CastAlternative(c), q);
        assert_eq!(g.power(c), 1, "cast as its prototype");
        assert_eq!(g.name_of(t), "Cradle Clearcutter");
    }
}

#[test]
fn a_copied_face_down_spell_becomes_a_token() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let c = hand(&mut g, 0, "Aphetto Alchemist");
        let t = one_token(&mut g, Action::CastAlternative(c), q);
        assert!(g.obj(c).face_down, "cast for its morph cost");
        assert!(g.types_of(t).creature);
    }
}

#[test]
fn either_door_of_a_copied_room_becomes_a_token() {
    for (n, q) in TABLES {
        for right in [false, true] {
            let mut g = game_n(n);
            let room = hand(&mut g, 0, "Walk-In Closet // Forgotten Cellar");
            let cast = if right {
                Action::CastOmen(room)
            } else {
                Action::Cast(room)
            };
            let t = one_token(&mut g, cast, q);
            assert!(g.types_of(t).enchantment, "right door: {right}");
        }
    }
}
