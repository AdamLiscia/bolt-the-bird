//! Cards push 4, core lane bugs71: what a permanent is as it enters (engine/bolt-core/src/game/w4c_bugs71.rs).
//! Helpers copied from tests/w4_c_bugs59.rs.
//!
//! CR 603.6a: "Whenever a [type] enters" is checked against the permanent on the battlefield, so by its
//! types there, not the printed ones. CR 614.12: a replacement effect ("enters tapped", "enters with")
//! looks at the permanent as it would exist on the battlefield.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::LpPbWhy;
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

/// `attack`, then the rest of combat with no blocks, to the second main phase.
fn combat(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    attack(g, who, &mut f);
    drive(g, Step::Main2, f);
}

/// Seat 0's basic lands untap, so that each spell a test casts can be paid for.
fn untap_basics(g: &mut Game) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, 0, land) {
            g.objects[id.0 as usize].tapped = false;
        }
    }
}

/// Seat 0 casts `spell` at `t` and everything resolves, answering with `f`.
fn zap(g: &mut Game, spell: &str, t: ObjId, mut f: impl FnMut(&Game) -> Action) {
    untap_basics(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(t)));
    run(g, &mut f);
}

/// Seat 0 casts `name` from hand; the permanent it became.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// A card from the library or among the choices, else yes, else the first legal action.
fn pick_or_yes(g: &Game) -> Action {
    let l = g.legal_actions();
    let picked = l.iter().copied().find(|a| matches!(a, Action::Pick(_)));
    picked.unwrap_or_else(|| yes_or_first(g))
}

/// The cards `Pick` offers now.
fn picks(g: &Game) -> Vec<ObjId> {
    let l = g.legal_actions();
    l.iter()
        .filter_map(|a| if let Action::Pick(c) = a { Some(*c) } else { None })
        .collect()
}

/// Passes priority until `done`.
fn pass_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?} {:?}", g.pending, g.decision);
        act(g, Action::PassPriority);
    }
}

/// The entries on the stack (and waiting to go there) from `c`.
fn from_source(g: &Game, c: ObjId) -> usize {
    g.items
        .iter()
        .chain(&g.triggered)
        .filter(|i| i.source == c)
        .count()
}

/// Seat 0 casts `name` from hand and it enters; what that triggers is on the stack, unresolved.
fn enters(g: &mut Game, name: &str) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    pass_until(g, |g| zone(g, c) == Zone::Battlefield);
    c
}

/// The opponent of seat 0 a test looks at: the only one, or seat 2, who isn't next to seat 0.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// `n` seats; seat 0 has Soul Warden ("whenever another creature enters, you gain 1 life") and `far`
/// has Authority of the Consuls (opponents' creatures enter tapped, and 1 life for each).
fn watched(n: usize) -> Game {
    let mut g = multi(n);
    put(&mut g, 0, "Soul Warden");
    put(&mut g, far(n), "Authority of the Consuls");
    g
}

/// How many creatures seat 0 was seen to have enter since the start: by itself and by `far`.
fn seen(g: &Game) -> (i32, i32) {
    let l = life(g);
    (l[0] - 40, l[far(g.n_players())] - 40)
}

/// Casts `name` from seat 0's hand.
fn cast_it(g: &mut Game, name: &str) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, first);
    assert_eq!(o(g, c).zone, Zone::Battlefield, "{name}");
    c
}

#[test]
fn creatures_and_other_permanents_enter_as_before() {
    for n in [2, 4] {
        let mut g = watched(n);
        let fire = cast_it(&mut g, "Fire Elemental");
        assert_eq!((seen(&g), o(&g, fire).tapped), ((1, 1), true));
        let ring = cast_it(&mut g, "Sol Ring");
        assert_eq!((seen(&g), o(&g, ring).tapped), ((1, 1), false));
    }
}

/// Its ruling: triggers count the God's own mana symbols, replacement effects don't.
#[test]
fn a_god_enters_as_a_creature_only_with_enough_devotion() {
    for n in [2, 4] {
        // (Fire Elementals, {R}{R} each, seen as a creature, enters tapped)
        for (fires, creature, tapped) in [
            (0, false, false),
            (1, false, false),
            (2, true, false),
            (3, true, true),
        ] {
            let mut g = watched(n);
            for _ in 0..fires {
                put(&mut g, 0, "Fire Elemental");
            }
            let god = cast_it(&mut g, "Purphoros, God of the Forge");
            let what = format!("{n} seats, {fires} Fire Elementals");
            assert_eq!(g.types_of(god).creature, creature, "{what}");
            assert_eq!(seen(&g), (creature as i32, creature as i32), "{what}");
            assert_eq!(o(&g, god).tapped, tapped, "{what}");
        }
    }
}

#[test]
fn a_god_that_isnt_a_creature_gets_no_riot() {
    for n in [2, 4] {
        for (fires, riot) in [(0, false), (3, true)] {
            let mut g = multi(n);
            put(&mut g, 0, "Rhythm of the Wild");
            for _ in 0..fires {
                put(&mut g, 0, "Fire Elemental");
            }
            let god = cast_it(&mut g, "Purphoros, God of the Forge");
            let got = o(&g, god).counters > 0 || g.keywords(god).has(Keywords::HASTE);
            assert_eq!(got, riot, "{n} seats, {fires} Fire Elementals");
        }
    }
}

#[test]
fn a_bestowed_aura_is_no_creature_entering() {
    for n in [2, 4] {
        for bestowed in [true, false] {
            let mut g = watched(n);
            let fire = put(&mut g, 0, "Fire Elemental");
            let satyr = hand(&mut g, 0, "Boon Satyr");
            act(
                &mut g,
                if bestowed {
                    Action::CastAlternative(satyr)
                } else {
                    Action::Cast(satyr)
                },
            );
            run(&mut g, pick(vec![obj(fire)]));
            assert_eq!(o(&g, satyr).zone, Zone::Battlefield);
            let k = !bestowed as i32;
            assert_eq!((seen(&g), o(&g, satyr).tapped), ((k, k), !bestowed), "{n} seats");
        }
    }
}

#[test]
fn an_impending_overlord_is_no_creature_entering() {
    for n in [2, 4] {
        for impending in [true, false] {
            let mut g = watched(n);
            let lord = hand(&mut g, 0, "Overlord of the Mistmoors");
            act(
                &mut g,
                if impending {
                    Action::CastAlternative(lord)
                } else {
                    Action::Cast(lord)
                },
            );
            settle(&mut g);
            assert_eq!(tokens(&g, 0, "Insect").len(), 2);
            // Its two Insects, and the Overlord itself only without impending.
            let k = 2 + !impending as i32;
            assert_eq!((seen(&g), o(&g, lord).tapped), ((k, k), !impending), "{n} seats");
        }
    }
}

#[test]
fn an_enduring_glimmer_returns_as_an_enchantment() {
    for n in [2, 4] {
        for priest in [false, true] {
            let mut g = watched(n);
            if priest {
                put(&mut g, far(n), "Containment Priest");
            }
            let elk = put(&mut g, 0, "Enduring Vitality");
            let murder = hand(&mut g, 0, "Murder");
            cast_with(&mut g, murder, pick(vec![obj(elk)]));
            // Not a creature as it would enter, so Containment Priest lets it (CR 614.12).
            assert_eq!(o(&g, elk).zone, Zone::Battlefield, "Priest: {priest}");
            assert!(g.types_of(elk).enchantment && !g.types_of(elk).creature);
            assert_eq!((seen(&g), o(&g, elk).tapped), ((0, 0), false), "{n} seats");
        }
    }
}

/// Seat 0 casts Dance of the Manse for `x` at two artifact cards in its graveyard.
fn manse(g: &mut Game, x: u8) -> [ObjId; 2] {
    let cards = [graveyard(g, 0, "Sol Ring"), graveyard(g, 0, "Mind Stone")];
    let dance = hand(g, 0, "Dance of the Manse");
    act(g, Action::CastX(dance, x));
    for c in cards {
        act(g, Action::Target(obj(c)));
    }
    run(g, no_or_first);
    cards
}

/// Its ruling: "They don't enter as noncreature permanents and then become creatures."
#[test]
fn dance_of_the_manse_for_six_returns_creatures() {
    for n in [2, 4] {
        for (x, k) in [(4, 0), (6, 2)] {
            let mut g = watched(n);
            for c in manse(&mut g, x) {
                assert_eq!(o(&g, c).zone, Zone::Battlefield);
                assert_eq!(
                    (g.types_of(c).creature, o(&g, c).tapped),
                    (k > 0, k > 0),
                    "X = {x}"
                );
            }
            assert_eq!(seen(&g), (k, k), "X = {x}, {n} seats");
        }
    }
}

#[test]
fn containment_priest_stops_what_would_enter_as_a_creature() {
    for n in [2, 4] {
        for (x, zone) in [(4, Zone::Battlefield), (6, Zone::Exile)] {
            let mut g = multi(n);
            put(&mut g, far(n), "Containment Priest");
            for c in manse(&mut g, x) {
                assert_eq!(o(&g, c).zone, zone, "X = {x}, {n} seats");
            }
        }
    }
}

/// Its ruling: "it doesn't enter and then become a 7/7 Dinosaur creature".
#[test]
fn displaced_dinosaurs_artifact_enters_as_a_creature() {
    for n in [2, 4] {
        let mut g = watched(n);
        put(&mut g, 0, "Displaced Dinosaurs");
        let ring = cast_it(&mut g, "Sol Ring");
        assert!(g.types_of(ring).creature && g.power(ring) == 7);
        assert_eq!((seen(&g), o(&g, ring).tapped), ((1, 1), true), "{n} seats");
        // Not historic.
        let tremors = cast_it(&mut g, "Impact Tremors");
        assert_eq!((seen(&g), o(&g, tremors).tapped), ((1, 1), false), "{n} seats");
    }
}

/// Ashaya's ruling: creature cards "enter the battlefield as lands (in addition to their other types)".
#[test]
fn ashayas_creatures_are_lands_entering() {
    for n in [2, 4] {
        for ashaya in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Lotus Cobra"); // "Whenever a land you control enters, add one mana"
            if ashaya {
                put(&mut g, 0, "Ashaya, Soul of the Wild");
            }
            cast_it(&mut g, "Llanowar Elves");
            assert_eq!(g.players[0].pool.len(), ashaya as usize, "{n} seats");
        }
    }
}

/// "Put it onto the battlefield tapped, then shuffle. That land becomes ...": it enters as a land.
#[test]
fn emergent_sequences_land_becomes_a_creature_only_afterwards() {
    for n in [2, 4] {
        let mut g = watched(n);
        let before: Vec<ObjId> = g.permanents(0).collect();
        let c = hand(&mut g, 0, "Emergent Sequence");
        cast_with(&mut g, c, |g| {
            let l = g.legal_actions();
            let found = l.iter().find(|a| !matches!(a, Action::No | Action::PassPriority));
            *found.unwrap_or(&l[0])
        });
        let new: Vec<ObjId> = g.permanents(0).filter(|x| !before.contains(x)).collect();
        assert_eq!(new.len(), 1);
        assert!(g.types_of(new[0]).creature && g.types_of(new[0]).land);
        assert_eq!(seen(&g), (0, 0), "{n} seats");
    }
}

/// Storm of Souls: they enter as 1/1 Spirits, so with power 2 or less.
#[test]
fn storm_of_souls_creatures_enter_with_power_one() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Welcoming Vampire"); // "one or more other creatures ... with power 2 or less"
        let fire = graveyard(&mut g, 0, "Fire Elemental");
        let storm = hand(&mut g, 0, "Storm of Souls");
        cast_with(&mut g, storm, first);
        assert_eq!((o(&g, fire).zone, g.power(fire)), (Zone::Battlefield, 1));
        assert_eq!(g.players[0].hand.len(), 1, "{n} seats");
    }
}

/// CR 716.3b: "While on the stack as an Adventure, the spell has only its alternative characteristics."
/// Foulmire Knight costs {B}, Profane Insight {2}{B}; Beanstalk Giant {6}{G}, Fertile Footsteps {2}{G}.
#[test]
fn an_adventure_on_the_stack_has_its_own_mana_value() {
    for n in [2, 4] {
        for (name, counter, knight, adventure) in [
            ("Foulmire Knight // Profane Insight", "Minor Misstep", true, false), // 1 or less
            (
                "Beanstalk Giant // Fertile Footsteps",
                "Disdainful Stroke",
                true,
                false,
            ), // 4 or greater
        ] {
            for (second, want) in [(false, knight), (true, adventure)] {
                let mut g = multi(n);
                let c = hand(&mut g, 0, name);
                let answer = hand(&mut g, far(n), counter);
                act(
                    &mut g,
                    if second {
                        Action::CastOmen(c)
                    } else {
                        Action::Cast(c)
                    },
                );
                pass_until(&mut g, |g| g.pending == Pending::Priority(far(n)));
                assert_eq!(
                    can(&g, Action::Cast(answer)),
                    want,
                    "{name}, {n} seats, Adventure: {second}"
                );
            }
        }
    }
}
