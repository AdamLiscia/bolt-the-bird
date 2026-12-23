//! Push 4, lane bugs92: what makes a triggered ability trigger an additional time leaves delayed and
//! reflexive triggers alone (CR 603.2d). Helpers copied from tests/w4_c_cmdr2.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, resolve_all};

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
    // Empty hands: no discards in cleanup steps, and hand sizes count what a test did.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
    }
    g
}

fn game2() -> Game {
    game_n(2)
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

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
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

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
}

fn settle(g: &mut Game) {
    run(g, first);
}

/// The objects offered as targets now.
fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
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
}

/// Seat `q`'s turn `turn`, at its first main phase with priority, answering with `f`. Played through,
/// not `start_turn`, which skips the cleanup step's "until end of turn".
fn turn_with(g: &mut Game, turn: u32, q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 5000, "stuck at {:?}", g.pending);
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn turn_of(g: &mut Game, turn: u32, q: usize) {
    turn_with(g, turn, q, first);
}

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn plus(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters += n;
}

/// Passes to `step` of the active player's turn, answering everything with `f`; no attacks or blocks.
fn drive(g: &mut Game, step: Step, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != step || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers, answering with `f`.
fn attack(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

// ---------------------------------------------------------------- lane bugs92

use bolt_core::effect::When;

/// Puts Equipment `e` on `on`.
fn wear(g: &mut Game, e: &str, on: ObjId) {
    let e = put(g, 0, e);
    let zcc = g.obj(on).zcc;
    g.objects[e.0 as usize].attached_to = Some((on, zcc));
}

/// Seat 0's Roaming Throne with `ty` chosen.
fn throne(g: &mut Game, ty: &str) -> ObjId {
    let t = put(g, 0, "Roaming Throne");
    g.objects[t.0 as usize].chosen_type = Some(ty.to_string());
    t
}

/// Seat 0's `name` (nothing if empty), set up to double the triggers of `s`, whose type is `ty`.
fn doubler(g: &mut Game, name: &str, s: ObjId, ty: &str) {
    match name {
        "" => {}
        "Roaming Throne" => {
            throne(g, ty);
        }
        "The Masamune" => wear(g, name, s),
        _ => {
            put(g, 0, name);
        }
    }
}

/// Aims at seat 1 where that's offered; keeps nothing else to choose.
fn at_seat_1(g: &Game) -> Action {
    let l = g.legal_actions();
    let you = Action::Target(Target::Player(1));
    if l.contains(&you) {
        you
    } else {
        yes_or_first(g)
    }
}

/// "When you do" of an enters trigger: the enters trigger is doubled, each sacrifice destroys one.
#[test]
fn roaming_throne_doubles_the_enters_trigger_and_not_its_when_you_do() {
    for seats in [2, 4] {
        for (doubled, gone) in [(false, 1), (true, 2)] {
            let mut g = multi(seats);
            if doubled {
                throne(&mut g, "Spider");
            }
            let fodder: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
            let rings: Vec<ObjId> = (0..6).map(|_| put(&mut g, 1, "Sol Ring")).collect();
            let spider = hand(&mut g, 0, "Skyfisher Spider");
            let (f, r) = (fodder.clone(), rings.clone());
            cast_with(&mut g, spider, move |g: &Game| {
                let l = g.legal_actions();
                f.iter()
                    .map(|&x| Action::Pick(x))
                    .chain(r.iter().map(|&x| Action::Target(Target::Object(x))))
                    .find(|a| l.contains(a))
                    .unwrap_or_else(|| yes_or_first(g))
            });
            let left = |v: &[ObjId]| v.iter().filter(|&&x| g.obj(x).zone != Zone::Battlefield).count();
            assert_eq!(left(&fodder), gone, "{seats} seats: sacrificed");
            assert_eq!(
                left(&rings),
                gone,
                "{seats} seats: one destroyed for each sacrifice"
            );
        }
    }
}

/// Delney: Sutina's attack trigger is doubled (two lands back), and each land makes one counter.
#[test]
fn delney_doubles_an_attack_trigger_and_not_its_when_you_do() {
    for seats in [2, 4] {
        for (with, n) in [("", 1), ("Delney, Streetwise Lookout", 2)] {
            let mut g = multi(seats);
            let s = put(&mut g, 0, "Sutina, Speaker of the Tajuru");
            doubler(&mut g, with, s, "Elf");
            let cards = g.players[0].hand.len();
            attack(&mut g, &[(s, 1)], |g: &Game| {
                let mine = Action::Target(Target::Object(s));
                if g.legal_actions().contains(&mine) {
                    mine
                } else {
                    yes_or_first(g)
                }
            });
            assert_eq!(
                g.players[0].hand.len(),
                cards + n,
                "{seats} seats, {with:?}: lands"
            );
            assert_eq!(g.obj(s).counters, n as i32, "{seats} seats, {with:?}: counters");
        }
    }
}

/// "Whenever a creature dies this turn" (Massacre Girl) is a delayed trigger: once for each creature,
/// whatever doubles the triggers of a creature dying.
#[test]
fn a_delayed_dies_trigger_is_never_doubled() {
    for seats in [2, 4] {
        for with in [
            "",
            "Roaming Throne",
            "Teysa Karlov",
            "Gandalf the White",
            "The Masamune",
        ] {
            let mut g = multi(seats);
            let girl = put(&mut g, 0, "Massacre Girl");
            doubler(&mut g, with, girl, "Assassin");
            let big = put(&mut g, 1, "Colossal Dreadmaw");
            let hero = put(&mut g, 0, "Rograkh, Son of Rohgahh");
            let turn = g.turn;
            g.delayed_this_turn
                .push((When::CreatureDiesThisTurn, girl, 1, 0, turn));
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, bolt, pick(vec![Target::Object(hero)]));
            assert_ne!(g.obj(hero).zone, Zone::Battlefield);
            assert_eq!(g.toughness(big), 5, "{seats} seats, {with:?}: -1/-1 once");
        }
    }
}

/// The same doublers still double an ability the creature has.
#[test]
fn a_creatures_own_dies_trigger_is_still_doubled() {
    for seats in [2, 4] {
        for (with, n) in [
            ("", 1),
            ("Roaming Throne", 2),
            ("Teysa Karlov", 2),
            ("Gandalf the White", 2),
            ("The Masamune", 2),
        ] {
            let mut g = multi(seats);
            let artist = put(&mut g, 0, "Blood Artist");
            doubler(&mut g, with, artist, "Vampire");
            let hero = put(&mut g, 0, "Rograkh, Son of Rohgahh");
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            act(&mut g, Action::Cast(bolt));
            let mut aimed = false;
            run(&mut g, |g: &Game| {
                let it = Action::Target(Target::Object(hero));
                if !aimed && g.legal_actions().contains(&it) {
                    aimed = true;
                    it
                } else {
                    at_seat_1(g)
                }
            });
            assert_eq!(life(&g)[1], 40 - n, "{seats} seats, {with:?}");
        }
    }
}

/// "Whenever a creature you control enters this turn" (Thunder of Unity's chapters) happens once;
/// Impact Tremors' own trigger is doubled.
#[test]
fn a_delayed_enters_trigger_is_never_doubled() {
    for seats in [2, 4] {
        for (with, card, tremors) in [
            ("", "Ornithopter", 1),
            ("Yarok, the Desecrated", "Ornithopter", 2),
            ("Gandalf the White", "Ornithopter", 2),
            ("Traveling Chocobo", "Birds of Paradise", 2),
        ] {
            let mut g = multi(seats);
            let thunder = put(&mut g, 0, "Thunder of Unity");
            put(&mut g, 0, "Impact Tremors");
            doubler(&mut g, with, thunder, "");
            let turn = g.turn;
            let when = When::CreatureYouControlEntersThisTurn;
            g.delayed_this_turn.push((when, thunder, 3, 0, turn));
            let c = hand(&mut g, 0, card);
            cast_with(&mut g, c, yes_or_first);
            assert_eq!(g.obj(c).zone, Zone::Battlefield);
            assert_eq!(life(&g)[0], 41, "{seats} seats, {with:?}: 1 life once");
            assert_eq!(life(&g)[1], 40 - 1 - tremors, "{seats} seats, {with:?}");
        }
    }
}

/// Dalkovan Encampment's "whenever you attack this turn" makes its two Warriors once; the mobilize 3
/// of Dalkovan Packbeasts is doubled by Windcrag Siege.
#[test]
fn windcrag_siege_leaves_a_delayed_attack_trigger_alone() {
    for seats in [2, 4] {
        for (siege, warriors) in [(false, 3 + 2), (true, 6 + 2)] {
            let mut g = multi(seats);
            let beasts = put(&mut g, 0, "Dalkovan Packbeasts");
            let camp = put(&mut g, 0, "Dalkovan Encampment");
            if siege {
                let s = put(&mut g, 0, "Windcrag Siege");
                g.objects[s.0 as usize].chosen_mode = Some(0); // Mardu
            }
            let turn = g.turn;
            g.delayed_on_attack.push((camp, 0, 0, turn));
            attack(&mut g, &[(beasts, 1)], yes_or_first);
            assert_eq!(tokens(&g, 0, "Warrior").len(), warriors, "{seats} seats, {siege}");
        }
    }
}

/// Vizkopa Guildmage's "whenever you gain life this turn": once for each time life is gained. Soul
/// Warden's own trigger is doubled by Delney, so life is gained twice.
#[test]
fn a_delayed_life_gain_trigger_is_never_doubled() {
    for seats in [2, 4] {
        for (with, gains) in [
            ("", 1),
            ("Harmonic Prodigy", 1),
            ("Roaming Throne", 1),
            ("Delney, Streetwise Lookout", 2),
        ] {
            let mut g = multi(seats);
            let mage = put(&mut g, 0, "Vizkopa Guildmage");
            put(&mut g, 0, "Soul Warden");
            doubler(&mut g, with, mage, "Wizard");
            let turn = g.turn;
            g.delayed_this_turn.push((When::YouGainLife, mage, 0, 0, turn));
            let c = hand(&mut g, 0, "Ornithopter");
            cast_with(&mut g, c, yes_or_first);
            assert_eq!(life(&g)[0], 40 + gains, "{seats} seats, {with:?}: gained");
            for q in 1..seats {
                assert_eq!(life(&g)[q], 40 - gains, "{seats} seats, {with:?}: seat {q} lost");
            }
        }
    }
}

/// Flamehold Grappler's "copy the next spell you cast this turn": one copy.
#[test]
fn a_copy_the_next_spell_trigger_is_never_doubled() {
    for seats in [2, 4] {
        for with in ["", "Roaming Throne", "Veyran, Voice of Duality"] {
            let mut g = multi(seats);
            let monk = put(&mut g, 0, "Flamehold Grappler");
            doubler(&mut g, with, monk, "Monk");
            let turn = g.turn;
            g.copy_next_spell.push((monk, 1, 0, turn));
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, bolt, at_seat_1);
            assert_eq!(life(&g)[1], 40 - 3 - 3, "{seats} seats, {with:?}: one copy");
        }
    }
}

/// Casualty's "when you cast this spell" is the spell's ability (CR 702.153a), not one of
/// Silverquill's, so a Roaming Throne for Dragons doesn't double it.
#[test]
fn silverquills_casualty_copies_once_next_to_a_roaming_throne() {
    for seats in [2, 4] {
        for with in ["", "Roaming Throne"] {
            let mut g = multi(seats);
            let quill = put(&mut g, 0, "Silverquill, the Disputant");
            doubler(&mut g, with, quill, "Dragon");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            act(&mut g, Action::CastWith(bolt, bears));
            run(&mut g, at_seat_1);
            assert_eq!(g.obj(bears).zone, Zone::Graveyard);
            assert_eq!(life(&g)[1], 40 - 3 - 3, "{seats} seats, {with:?}: one copy");
        }
    }
}

/// Phyrexian Vindicator's "When damage is prevented this way" stands in one paragraph with its static
/// ability: linked to it (CR 607.2h), an ability the Vindicator has, so it's doubled.
#[test]
fn a_linked_trigger_of_the_creature_itself_is_doubled() {
    for seats in [2, 4] {
        for (with, n) in [("", 1), ("Roaming Throne", 2)] {
            let mut g = multi(seats);
            let v = put(&mut g, 0, "Phyrexian Vindicator");
            doubler(&mut g, with, v, "Phyrexian");
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            act(&mut g, Action::Cast(bolt));
            let mut aimed = false;
            run(&mut g, |g: &Game| {
                let it = Action::Target(Target::Object(v));
                if !aimed && g.legal_actions().contains(&it) {
                    aimed = true;
                    it
                } else {
                    at_seat_1(g)
                }
            });
            assert_eq!(life(&g)[1], 40 - 3 * n, "{seats} seats, {with:?}");
        }
    }
}
