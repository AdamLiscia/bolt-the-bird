//! Push 4 core, lane bugs69: what a copy of a spell is, on the stack and as the token it becomes, when the
//! spell was cast as something other than its card's front. Engine in bolt-core/src/game/w4c_bugs69.rs.
//!
//! The rules (Comprehensive Rules effective November 6, 2026):
//!
//! - 719.3c: "If a prototyped spell is copied, the copy is also a prototyped spell."
//! - 707.2: the copiable values are what's printed "as modified by [...] its face-down status"; its Clone
//!   example: a copy of a face-down Grinning Demon is a face-up 2/2 with no name and no abilities.
//! - 707.10g: "If the spell it is a copy of has its back face up, the copy is created with its back face up."
//! - 709.5d: a Room gets the unlocked designation of the half that was cast.
//! - 707.10: a copy is a spell of its own, so it stays what it is when the original leaves the stack.
mod common;

use bolt_cards::set;
use bolt_core::game::{StackKind, MAX_SEATS};
use bolt_core::{Action, CommanderOptions, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::act;

const BEANSTALK: &str = "Beanstalk Giant // Fertile Footsteps"; // a creature; a sorcery
const KNIGHT: &str = "Rimrock Knight // Boulder Rush"; // a creature; an instant
const HALVAR: &str = "Halvar, God of Battle // Sword of the Realms";
const CLOSET: &str = "Walk-In Closet // Forgotten Cellar";
const PROTOTYPE: &str = "Cradle Clearcutter"; // {6}, 3 power; prototype {2}{G}, 1/3
const MORPH: &str = "Aphetto Alchemist";
const GREEN: [bool; 5] = [false, false, false, false, true];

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

/// Resolves everything on the stack.
fn settle(g: &mut Game) {
    for _ in 0..500 {
        let a = if asked(g) {
            answer(g)
        } else if g.items.is_empty() && g.triggered.is_empty() {
            return;
        } else {
            Action::PassPriority
        };
        act(g, a);
    }
    panic!("stuck at {:?} {:?}", g.pending, g.decision);
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes until `q` has priority.
fn priority(g: &mut Game, q: usize) {
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
}

/// Answers what's asked while a spell is cast or a copy is put onto the stack.
fn answers(g: &mut Game) {
    while asked(g) {
        let a = answer(g);
        act(g, a);
    }
}

/// Player 0 does `cast`; the spell on the stack.
fn begin(g: &mut Game, cast: Action) -> ObjId {
    act(g, cast);
    answers(g);
    g.items.last().expect("the spell on the stack").source
}

/// Player 0 does `cast` and `q` copies that spell with See Double: the spell, with its copy above it.
fn copied(g: &mut Game, cast: Action, q: usize) -> ObjId {
    let spell = begin(g, cast);
    priority(g, q);
    let double = hand(g, q, "See Double");
    act(g, Action::CastModal(double, 0));
    act(g, Action::Target(Target::Object(spell)));
    for _ in 0..50 {
        if g.items.iter().any(|i| i.kind == StackKind::SpellCopy) {
            return spell;
        }
        if asked(g) {
            answers(g);
        } else {
            act(g, Action::PassPriority);
        }
    }
    panic!("no copy");
}

/// The source of the copy of a spell on the stack.
fn the_copy(g: &Game) -> ObjId {
    let copy = |i: &&bolt_core::game::StackItem| i.kind == StackKind::SpellCopy;
    g.items.iter().find(copy).expect("the copy").source
}

/// `q` counters `spell`, whose copy stays on the stack.
fn counter(g: &mut Game, spell: ObjId, q: usize) {
    priority(g, q);
    let c = hand(g, q, "Counterspell");
    act(g, Action::Cast(c));
    act(g, Action::Target(Target::Object(spell)));
    while g.obj(spell).zone == Zone::Stack {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.obj(spell).zone, Zone::Graveyard);
    assert_eq!(g.items.len(), 1, "only the copy is left");
}

/// Resolves everything: `q` has one token, the copy; nobody else has any.
fn one_token(g: &mut Game, q: usize) -> ObjId {
    settle(g);
    let t = tokens(g, q);
    assert_eq!(t.len(), 1, "seat {q}'s copy became a token");
    for p in (0..g.n_players()).filter(|&p| p != q) {
        assert!(tokens(g, p).is_empty(), "seat {p}");
    }
    t[0]
}

/// Nothing made for a copy is left on the stack.
fn stack_is_empty(g: &Game) {
    let left = g.objects.iter().filter(|o| o.zone == Zone::Stack).count();
    assert_eq!(left, 0);
}

// ----------------------------------------------------------------------- a) prototyped spells

fn is_prototyped(g: &Game, t: ObjId) {
    assert_eq!(g.name_of(t), PROTOTYPE);
    assert_eq!((g.power(t), g.toughness(t)), (1, 3));
    assert_eq!(g.colors_of(t), GREEN);
}

#[test]
fn a_copy_of_a_prototyped_spell_is_prototyped() {
    for (n, q) in TABLES {
        for gone in [false, true] {
            let mut g = game_n(n);
            let c = hand(&mut g, 0, PROTOTYPE);
            let spell = copied(&mut g, Action::CastAlternative(c), q);
            if gone {
                counter(&mut g, spell, q);
            }
            let t = one_token(&mut g, q);
            is_prototyped(&g, t);
            stack_is_empty(&g);
        }
        // Cast for its full cost, it isn't.
        let mut g = game_n(n);
        let c = hand(&mut g, 0, PROTOTYPE);
        copied(&mut g, Action::Cast(c), q);
        let t = one_token(&mut g, q);
        assert_eq!((g.power(t), g.colors_of(t)), (3, [false; 5]));
    }
}

#[test]
fn lithoform_engines_copy_of_a_prototyped_spell_is_prototyped() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let engine = put(&mut g, 0, "Lithoform Engine");
        let c = hand(&mut g, 0, PROTOTYPE);
        begin(&mut g, Action::CastAlternative(c));
        act(&mut g, Action::Activate(engine, 2));
        act(&mut g, Action::Target(Target::Object(c)));
        let t = one_token(&mut g, 0);
        is_prototyped(&g, t);
        is_prototyped(&g, c);
    }
}

// ------------------------------------------------------------------------- b) face-down spells

/// `t` is a 2/2 with nothing else, and says nothing of the card that was copied.
fn is_a_blank(g: &Game, t: ObjId) {
    let d = g.def_of(t);
    assert_eq!((g.name_of(t), g.power(t), g.toughness(t)), ("", 2, 2));
    assert_eq!(g.colors_of(t), [false; 5]);
    assert!(g.types_of(t).creature && d.subtypes.is_empty() && d.activated.is_empty());
    assert!(d.morph.is_none(), "it can't be turned face up");
    assert_eq!(d.cost.mana_value(), 0);
    let card = &g.defs[g.obj(t).def].name;
    assert_ne!(card, MORPH, "its card number would show what it was");
}

#[test]
fn a_copy_of_a_face_down_spell_is_a_nameless_2_2() {
    for (n, q) in TABLES {
        for gone in [false, true] {
            let mut g = game_n(n);
            let c = hand(&mut g, 0, MORPH);
            let spell = copied(&mut g, Action::CastAlternative(c), q);
            if gone {
                counter(&mut g, spell, q);
                is_a_blank(&g, the_copy(&g));
            }
            let t = one_token(&mut g, q);
            is_a_blank(&g, t);
            assert!(gone || g.obj(c).face_down, "the card itself is still face down");
            stack_is_empty(&g);
        }
    }
}

#[test]
fn choreographed_sparks_copies_a_face_down_spell_with_haste() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let c = hand(&mut g, 0, MORPH);
        begin(&mut g, Action::CastAlternative(c));
        let sparks = hand(&mut g, 0, "Choreographed Sparks");
        act(&mut g, Action::CastModal(sparks, 1));
        act(&mut g, Action::Target(Target::Object(c)));
        let t = one_token(&mut g, 0);
        is_a_blank(&g, t);
        assert!(g.keywords(t).has(Keywords::HASTE));
    }
}

// ----------------------------------------------- c) what a half is to the cards that copy spells

#[test]
fn lithoform_engine_targets_a_permanent_spell_or_an_instant_or_sorcery() {
    for n in [2, 4] {
        // The {3} ability copies an instant or sorcery spell, the {4} one a permanent spell.
        for (name, half, instant_or_sorcery) in [
            (BEANSTALK, true, true),
            (BEANSTALK, false, false),
            (KNIGHT, true, true),
            ("Sagu Wildling", true, true),
            ("Fire // Ice", true, true),
            ("Divination", false, true),
            ("Colossal Dreadmaw", false, false),
            (CLOSET, true, false),
        ] {
            let mut g = game_n(n);
            put(&mut g, 0, "Colossal Dreadmaw"); // a target
            let engine = put(&mut g, 0, "Lithoform Engine");
            let c = hand(&mut g, 0, name);
            begin(
                &mut g,
                if half {
                    Action::CastOmen(c)
                } else {
                    Action::Cast(c)
                },
            );
            let what = format!("{n} seats, {name}, half: {half}");
            assert_eq!(can(&g, Action::Activate(engine, 1)), instant_or_sorcery, "{what}");
            assert_eq!(
                can(&g, Action::Activate(engine, 2)),
                !instant_or_sorcery,
                "{what}"
            );
        }
    }
}

fn treasures(g: &Game) -> usize {
    tokens(g, 0)
        .iter()
        .filter(|&&t| g.name_of(t) == "Treasure")
        .count()
}

#[test]
fn copying_a_half_triggers_magecraft() {
    for n in [2, 4] {
        for (name, half) in [("Divination", false), (BEANSTALK, true), (KNIGHT, true)] {
            let mut g = game_n(n);
            put(&mut g, 0, "Colossal Dreadmaw"); // a target
            put(&mut g, 0, "Storm-Kiln Artist");
            let c = hand(&mut g, 0, name);
            copied(
                &mut g,
                if half {
                    Action::CastOmen(c)
                } else {
                    Action::Cast(c)
                },
                0,
            );
            settle(&mut g);
            assert_eq!(treasures(&g), 3, "{n} seats, {name}: it, See Double and the copy");
        }
    }
}

#[test]
fn copying_a_half_that_has_left_the_stack_triggers_magecraft() {
    // Thousand-Year Storm copies the spell though it was countered in response.
    for n in [2, 4] {
        for (name, half) in [("Divination", false), (BEANSTALK, true)] {
            let mut g = game_n(n);
            put(&mut g, 0, "Storm-Kiln Artist");
            put(&mut g, 0, "Thousand-Year Storm");
            let before = hand(&mut g, 0, "Divination");
            act(&mut g, Action::Cast(before));
            settle(&mut g);
            assert_eq!(treasures(&g), 1);
            let c = hand(&mut g, 0, name);
            act(
                &mut g,
                if half {
                    Action::CastOmen(c)
                } else {
                    Action::Cast(c)
                },
            );
            let q = n / 2;
            priority(&mut g, q);
            let counter = hand(&mut g, q, "Counterspell");
            act(&mut g, Action::Cast(counter));
            act(&mut g, Action::Target(Target::Object(c)));
            settle(&mut g);
            assert_eq!(g.obj(c).zone, Zone::Graveyard, "{n} seats, {name}");
            assert_eq!(treasures(&g), 3, "{n} seats, {name}: cast, and copied once");
            stack_is_empty(&g);
        }
    }
}

// ----------------------------------------------------- d) a copy whose original has left the stack

#[test]
fn a_copied_half_stays_that_half_without_its_original() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
        let c = hand(&mut g, 0, KNIGHT);
        let spell = copied(&mut g, Action::CastOmen(c), q);
        counter(&mut g, spell, q);
        let copy = the_copy(&g);
        let t = g.types_of(copy);
        assert!(t.instant && !t.creature, "{n}, {q}: Boulder Rush");
        assert_eq!(
            g.obj(copy).zone,
            Zone::Stack,
            "{n}, {q}: a spell, not the card in the graveyard"
        );
        settle(&mut g);
        assert_eq!(g.power(dreadmaw), 6 + 2, "{n}, {q}: the copy resolved");
        assert!((0..n).all(|p| tokens(&g, p).is_empty()), "{n}, {q}");
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
        stack_is_empty(&g);
    }
}

#[test]
fn a_copied_half_without_its_original_can_be_countered() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
        let c = hand(&mut g, 0, KNIGHT);
        let spell = copied(&mut g, Action::CastOmen(c), q);
        counter(&mut g, spell, q);
        let copy = the_copy(&g);
        priority(&mut g, 0);
        let dispel = hand(&mut g, 0, "Dispel"); // "Counter target instant spell."
        act(&mut g, Action::Cast(dispel));
        act(&mut g, Action::Target(Target::Object(copy)));
        settle(&mut g);
        assert_eq!(g.power(dreadmaw), 6, "{n}, {q}: neither resolved");
        assert_eq!(g.players[0].graveyard.iter().filter(|&&x| x == copy).count(), 0);
        stack_is_empty(&g);
    }
}

#[test]
fn a_copy_of_an_ordinary_spell_keeps_its_card_as_before() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let c = hand(&mut g, 0, "Colossal Dreadmaw");
        let spell = copied(&mut g, Action::Cast(c), q);
        counter(&mut g, spell, q);
        assert_eq!(the_copy(&g), c);
        let t = one_token(&mut g, q);
        assert_eq!(g.name_of(t), "Colossal Dreadmaw");
    }
}

// ------------------------------------------------------------------------------- e) back faces

#[test]
fn a_copy_of_a_back_face_has_its_back_face_up() {
    for (n, q) in TABLES {
        for gone in [false, true] {
            let mut g = game_n(n);
            let c = hand(&mut g, 0, HALVAR);
            let spell = copied(&mut g, Action::CastModal(c, 1), q);
            if gone {
                counter(&mut g, spell, q);
                assert!(!g.types_of(the_copy(&g)).creature, "{n}, {q}");
            }
            // Looked at before the card resolves: the Sword is legendary.
            while tokens(&g, q).is_empty() {
                assert!(!g.items.is_empty(), "{n}, {q}: no token");
                act(&mut g, Action::PassPriority);
            }
            let t = tokens(&g, q)[0];
            assert!(g.obj(t).transformed, "{n}, {q}, countered: {gone}");
            assert!(
                g.types_of(t).artifact && !g.types_of(t).creature,
                "{n}, {q}: the Sword"
            );
            settle(&mut g);
            stack_is_empty(&g);
        }
        // Its front is still its front.
        let mut g = game_n(n);
        let c = hand(&mut g, 0, HALVAR);
        copied(&mut g, Action::Cast(c), q);
        settle(&mut g);
        // Halvar is legendary: where the caster has both, one is put into the graveyard.
        let creatures = |p: usize| g.permanents(p).filter(|&x| g.types_of(x).creature).count();
        assert_eq!(creatures(q), 1, "{n}, {q}");
        assert!(g.permanents(q).all(|x| !g.obj(x).transformed), "{n}, {q}");
    }
}

// ------------------------------------------------------------------------------------ f) Rooms

/// The doors of the Room `id` that are unlocked (1 the left one, 2 the right one).
fn doors(g: &Game, id: ObjId) -> u8 {
    let zcc = g.obj(id).zcc;
    let here = g.room_doors.iter().find(|&&(x, z, _)| x == id && z == zcc);
    here.map_or(0, |e| e.2)
}

#[test]
fn a_copied_room_enters_with_the_door_that_was_cast_unlocked() {
    for (n, q) in TABLES {
        for (right, unlocked) in [(false, 1), (true, 2)] {
            for gone in [false, true] {
                let mut g = game_n(n);
                let c = hand(&mut g, 0, CLOSET);
                let cast = if right {
                    Action::CastOmen(c)
                } else {
                    Action::Cast(c)
                };
                let spell = copied(&mut g, cast, q);
                if gone {
                    counter(&mut g, spell, q);
                }
                let t = one_token(&mut g, q);
                let what = format!("{n}, {q}, right door: {right}, countered: {gone}");
                assert!(g.types_of(t).enchantment, "{what}");
                assert_eq!(doors(&g, t), unlocked, "{what}");
                stack_is_empty(&g);
            }
        }
    }
}
