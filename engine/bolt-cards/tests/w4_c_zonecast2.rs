//! Push 4 core, lane zonecast2: the next spell you cast has cascade, and more ways to cast cards.
//! Scripts in src/scripts/w4_c_zonecast2.rs, engine in bolt-core/src/game/w4c_zonecast2.rs and
//! lane E's w3c_e.rs. Helpers copied from w3_c_e.rs.
//!
//! Not scripted yet, claimed by this lane:
//! - [needs:lane=p2] Bigger on the Inside; [needs:lane=casting] Progenitor's Icon; [needs:lane=J]
//!   Yuna's Decision
//! - [needs:hidden face-down exile] Intet, Kheru Mind-Eater, Lobelia, Smuggler's Buggy, Ethereal
//!   Valkyrie, Shared Fate, Vivien, Champion of the Wilds
// Primeval Spawn: [needs:copy][needs:zone-cast] a clone choosing Spawn without mana spent must be exiled INSTEAD of entering; needs the copy choice asked before the card enters (bugs2 / bugs16b clone work)
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, LpPbWhy, ObjId, Pending, Step, Target, W4zc2Why, Zone,
};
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
    // No opening hands or draw: each test deals its own.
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

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Whether any action now casts or plays `c`.
fn castable(g: &Game, c: ObjId) -> bool {
    g.legal_actions().iter().any(|a| {
        matches!(*a,
            Action::Cast(x)
            | Action::PlayLand(x)
            | Action::CastKicked(x)
            | Action::CastX(x, _)
            | Action::CastAlternative(x)
            | Action::CastFlashback(x)
            | Action::CastFromGraveyard(x)
            | Action::CastFromGraveyardAs(x, _)
            | Action::CastWith(x, _)
            | Action::CastModal(x, _) if x == c)
    })
}

/// The first of lane E's ways to cast `c` offered now.
fn way(g: &Game, c: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
}

fn use_way(g: &mut Game, c: ObjId) {
    let a = way(g, c).unwrap_or_else(|| panic!("no way to cast {c:?}: {:?}", g.legal_actions()));
    act(g, a);
}

/// `c` attacks seat `q` alone.
fn attack(g: &mut Game, c: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| match *a {
            Action::Attack(x) => x == c,
            Action::AttackPlayer(x, r) => x == c && r == q,
            _ => false,
        })
        .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
    act(g, a);
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
}

/// Passes to a cast window, answering any target asked for on the way with `want`.
fn to_window(g: &mut Game, want: Vec<Target>) {
    let mut f = pick(want);
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 100, "no window: {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            f(g)
        };
        act(g, a);
    }
}

fn next_turn(g: &mut Game) {
    let turn = g.turn;
    advance(g, |g| {
        g.turn > turn && g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
    });
}

fn target_player(q: usize) -> impl FnMut(&Game) -> Action {
    pick(vec![Target::Player(q)])
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.obj(x).tapped && g.def_of(x).types.land)
        .count()
}

/// Seat 0 kills `c`.
fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    let mut f = pick(vec![Target::Object(c)]);
    run(g, |g| if can(g, Action::Yes) { Action::Yes } else { f(g) });
}

/// The question is asked of seat `p`, with something to answer, and only in ways the bots' encoder
/// knows (known_actions.txt): `Pick`, `Yes` and `No`.
fn asked(g: &Game, p: usize) -> Vec<Action> {
    assert!(
        matches!(g.decision, Some(Decision::W3cE { .. })),
        "{:?}",
        g.decision
    );
    assert_eq!(g.pending, Pending::Decide(p));
    let legal = g.legal_actions();
    assert!(!legal.is_empty());
    assert!(
        legal
            .iter()
            .all(|a| matches!(a, Action::Pick(_) | Action::Yes | Action::No)),
        "{legal:?}"
    );
    legal
}

/// Applies `a`, then resolves everything, taking the first cast every free-cast window offers. How
/// many windows opened.
fn cast_counting(g: &mut Game, a: Action) -> usize {
    act(g, a);
    let mut windows = 0;
    for _ in 0..300 {
        match g.pending {
            Pending::FreeCast(_) => {
                windows += 1;
                let casts = g.legal_actions();
                let cast = casts.into_iter().find(|a| matches!(a, Action::Cast(_)));
                act(g, cast.expect("a cast in the window"));
            }
            Pending::Priority(_) if g.items.is_empty() && g.triggered.is_empty() => return windows,
            Pending::Priority(_) => {
                act(g, Action::PassPriority);
            }
            _ => {
                let a = first(g);
                act(g, a);
            }
        }
    }
    panic!("stuck at {:?}", g.pending);
}

/// Passes to seat `p`'s second main phase, everything resolved.
fn main2(g: &mut Game, p: usize) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(p)
    });
}

/// Attaches `gear` to `c`.
fn attach(g: &mut Game, gear: ObjId, c: ObjId) {
    let zcc = g.obj(c).zcc;
    g.objects[gear.0 as usize].attached_to = Some((c, zcc));
}

/// Hands `c` to seat `q`, as an effect that changes control does.
fn steal(g: &mut Game, c: ObjId, q: usize) {
    g.objects[c.0 as usize].controller = q;
    g.objects[c.0 as usize].since_turn = 0;
}

/// Casts `c` with the first way offered for it, which asks nothing, and resolves it.
fn cast_way(g: &mut Game, c: ObjId) {
    use_way(g, c);
    act(g, Action::Cast(c));
    settle(g);
}

#[test]
fn every_lane_zonecast2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_ZONECAST2_SCRIPTED {
        supported(name);
    }
}

/// The lane's hooks do nothing to other cards: the same games with its flag on and off.
#[test]
fn other_cards_play_the_same_with_the_lanes_hooks_on() {
    let pool = [
        "Faithless Looting",
        "Treasure Cruise",
        "Muldrotha, the Gravetide",
        "Squee, Dubious Monarch",
        "Gravecrawler",
        "Bloodbraid Elf",
        "Light Up the Stage",
        "Counterspell",
        "Lightning Bolt",
        "Consider",
        "Glarb, Calamity's Augur",
        "Ragavan, Nimble Pilferer",
        "Lidless Gaze",
        "Grizzly Bears",
        "Mind Stone",
        "Forest",
        "Island",
        "Swamp",
        "Mountain",
    ];
    let set = set("CMD").unwrap();
    let known: Vec<usize> = pool
        .iter()
        .filter_map(|n| set.index_of(n))
        .filter(|&d| set.supported[d])
        .collect();
    assert!(known.len() >= 15, "{} cards", known.len());
    for (seats, seed) in [(2, 1u64), (2, 2), (4, 3), (4, 4)] {
        let mut g = multi(seats);
        for p in 0..seats {
            for (i, &d) in known.iter().enumerate() {
                let zone = [Zone::Hand, Zone::Graveyard, Zone::Library][(i + p) % 3];
                g.add_card(p, d, zone);
            }
        }
        let mut on = g.clone();
        on.w4zc2.on = true;
        let mut roll = seed;
        for _ in 0..500 {
            if g.is_over() {
                break;
            }
            let (a, b) = (g.legal_actions(), on.legal_actions());
            assert_eq!(a, b);
            roll = roll
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let pick = a[(roll >> 33) as usize % a.len()];
            act(&mut g, pick);
            act(&mut on, pick);
            let state = |g: &Game| {
                let o: Vec<_> = g.objects.iter().map(|o| (o.zone, o.zcc, o.def)).collect();
                (o, life(g))
            };
            assert_eq!(state(&g), state(&on), "after {pick:?}");
        }
        assert!(!g.w4zc2.on, "set only by the lane's own cards");
    }
}

// ----- The next spell you cast -----

#[test]
fn dark_apostle_gives_the_next_noncreature_spell_cascade_once() {
    let mut g = game2();
    let apostle = put(&mut g, 0, "Dark Apostle");
    let goblins: Vec<ObjId> = (0..2).map(|_| library(&mut g, 0, "Swab Goblin")).collect();
    act(&mut g, Action::Activate(apostle, 0));
    settle(&mut g);
    // "The next noncreature spell": a creature spell in between changes nothing.
    let vampire = hand(&mut g, 0, "Highborn Vampire");
    assert_eq!(cast_counting(&mut g, Action::Cast(vampire)), 0);
    let first_spell = hand(&mut g, 0, "Divination");
    assert_eq!(cast_counting(&mut g, Action::Cast(first_spell)), 1);
    assert_eq!(zone(&g, goblins[1]), Zone::Battlefield, "cast off the cascade");
    let second = hand(&mut g, 0, "Divination");
    assert_eq!(
        cast_counting(&mut g, Action::Cast(second)),
        0,
        "only the next one"
    );
}

#[test]
fn two_dark_apostles_give_the_next_spell_two_cascades() {
    let mut g = game2();
    let apostles = [put(&mut g, 0, "Dark Apostle"), put(&mut g, 0, "Dark Apostle")];
    for _ in 0..2 {
        library(&mut g, 0, "Swab Goblin");
    }
    for a in apostles {
        act(&mut g, Action::Activate(a, 0));
        settle(&mut g);
    }
    let spell = hand(&mut g, 0, "Divination");
    assert_eq!(cast_counting(&mut g, Action::Cast(spell)), 2);
    assert_eq!(named(&g, 0, "Swab Goblin").len(), 2);
}

#[test]
fn dark_apostles_cascade_doesnt_need_the_apostle_and_ends_with_the_turn() {
    let mut g = game2();
    let apostle = put(&mut g, 0, "Dark Apostle");
    let goblin = library(&mut g, 0, "Swab Goblin");
    act(&mut g, Action::Activate(apostle, 0));
    settle(&mut g);
    let mut later = g.clone();
    g.move_card(apostle, Zone::Exile);
    let spell = hand(&mut g, 0, "Divination");
    assert_eq!(cast_counting(&mut g, Action::Cast(spell)), 1);
    assert_eq!(zone(&g, goblin), Zone::Battlefield);
    // "This turn".
    next_turn(&mut later);
    next_turn(&mut later);
    assert_eq!(later.active, 0);
    let spell = hand(&mut later, 0, "Divination");
    library(&mut later, 0, "Swab Goblin");
    assert_eq!(cast_counting(&mut later, Action::Cast(spell)), 0);
}

/// "The next spell you cast" counts a spell cast during a resolution (CR 601.2).
#[test]
fn a_spell_cast_off_another_cascade_is_the_next_spell() {
    let mut g = game2();
    let apostle = put(&mut g, 0, "Dark Apostle");
    let walker = library(&mut g, 0, "Phyrexian Walker"); // mana value 0
    let bolt = library(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Activate(apostle, 0));
    settle(&mut g);
    let elf = hand(&mut g, 0, "Bloodbraid Elf");
    // The Elf's own cascade finds the Bolt, and the Bolt has the Apostle's.
    assert_eq!(cast_counting(&mut g, Action::Cast(elf)), 2);
    assert_eq!(
        (zone(&g, bolt), zone(&g, walker)),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

#[test]
fn sloppity_bilepiper_sacrifices_a_creature_even_itself() {
    let mut g = game2();
    let piper = put(&mut g, 0, "Sloppity Bilepiper");
    library(&mut g, 0, "Swab Goblin");
    act(&mut g, Action::ActivateWith(piper, 0, piper));
    settle(&mut g);
    assert_eq!(zone(&g, piper), Zone::Graveyard);
    let spell = hand(&mut g, 0, "Divination");
    assert_eq!(
        cast_counting(&mut g, Action::Cast(spell)),
        0,
        "the next creature spell"
    );
    library(&mut g, 0, "Swab Goblin");
    let vampire = hand(&mut g, 0, "Highborn Vampire");
    assert_eq!(cast_counting(&mut g, Action::Cast(vampire)), 1);
}

#[test]
fn the_tardis_needs_a_time_lord_as_it_attacks_and_as_it_resolves() {
    for (n, q) in [(2, 1), (4, 2)] {
        let ready = |lord: bool| {
            let mut g = multi(n);
            let tardis = put(&mut g, 0, "TARDIS");
            let crew = put(&mut g, 0, "Grizzly Bears");
            let susan = lord.then(|| put(&mut g, 0, "Susan Foreman"));
            act(&mut g, Action::ActivateWith(tardis, 0, crew));
            settle(&mut g);
            attack(&mut g, tardis, q);
            (g, susan)
        };
        let cascades = |g: &mut Game| {
            main2(g, 0);
            library(g, 0, "Swab Goblin");
            let vampire = hand(g, 0, "Highborn Vampire");
            cast_counting(g, Action::Cast(vampire))
        };
        let (mut g, _) = ready(true);
        assert_eq!(g.items.len(), 1, "{n} seats");
        assert_eq!(cascades(&mut g), 1, "{n} seats");
        let (mut g, _) = ready(false);
        assert!(g.items.is_empty(), "no Time Lord, no trigger (CR 603.4)");
        assert_eq!(cascades(&mut g), 0);
        let (mut g, susan) = ready(true);
        g.move_card(susan.unwrap(), Zone::Exile);
        assert_eq!(cascades(&mut g), 0, "checked again on resolution");
    }
}

// ----- One with the Multiverse -----

#[test]
fn one_with_the_multiverse_casts_one_spell_free_each_of_your_turns() {
    let mut g = game2();
    put(&mut g, 0, "One with the Multiverse");
    let top = library(&mut g, 0, "Quakestrider Ceratops");
    let big = hand(&mut g, 0, "Gigantosaurus");
    let land = hand(&mut g, 0, "Forest");
    assert!(way(&g, top).is_some() && way(&g, big).is_some());
    assert!(way(&g, land).is_none(), "a land isn't cast");
    assert!(
        can(&g, Action::Cast(top)),
        "or for its mana cost, any number of times"
    );
    let mut other = g.clone();
    cast_way(&mut g, big);
    assert_eq!((zone(&g, big), tapped_lands(&g, 0)), (Zone::Battlefield, 0));
    assert!(way(&g, top).is_none(), "once during each of your turns");
    // From the library.
    cast_way(&mut other, top);
    assert_eq!(
        (zone(&other, top), tapped_lands(&other, 0)),
        (Zone::Battlefield, 0)
    );
    assert!(way(&other, big).is_none());
    // Not on another player's turn, and again on your next.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    advance(&mut g, |g| g.active == 1 && g.pending == Pending::Priority(0));
    assert!(castable(&g, bolt) && way(&g, bolt).is_none());
    advance(&mut g, |g| {
        (g.active, g.step) == (0, Step::Main1) && g.pending == Pending::Priority(0)
    });
    assert!(way(&g, top).is_some());
}

#[test]
fn two_copies_of_one_with_the_multiverse_cast_two_spells() {
    let mut g = game2();
    put(&mut g, 0, "One with the Multiverse");
    put(&mut g, 0, "One with the Multiverse");
    let [a, b, c] =
        ["Gigantosaurus", "Quakestrider Ceratops", "Highborn Vampire"].map(|n| hand(&mut g, 0, n));
    cast_way(&mut g, a);
    cast_way(&mut g, b);
    assert!(way(&g, c).is_none());
}

/// Without paying its mana cost, {X} is 0 (CR 107.3b), and the spell keeps its own timing.
#[test]
fn one_with_the_multiverse_has_no_x_and_grants_no_flash() {
    let mut g = game2();
    put(&mut g, 0, "One with the Multiverse");
    let ballista = hand(&mut g, 0, "Walking Ballista");
    let vampire = hand(&mut g, 0, "Highborn Vampire");
    use_way(&mut g, ballista);
    let legal = g.legal_actions();
    assert_eq!(legal, vec![Action::CastX(ballista, 0)]);
    act(&mut g, legal[0]);
    settle(&mut g);
    assert_eq!(zone(&g, ballista), Zone::Graveyard, "a 0/0");
    advance(&mut g, |g| {
        (g.active, g.step) == (0, Step::Main1) && g.turn > 3 && g.pending == Pending::Priority(0)
    });
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
    assert!(way(&g, vampire).is_none(), "a creature spell at sorcery timing");
}

/// "Once during each of your turns, you may cast a spell ...": a static ability, so it's the
/// current controller's.
#[test]
fn a_stolen_one_with_the_multiverse_works_for_its_new_controller() {
    let mut g = game2();
    let one = put(&mut g, 0, "One with the Multiverse");
    let mine = hand(&mut g, 0, "Gigantosaurus");
    let theirs = hand(&mut g, 1, "Gigantosaurus");
    steal(&mut g, one, 1);
    assert!(way(&g, mine).is_none());
    next_turn(&mut g);
    assert_eq!(g.active, 1);
    assert!(way(&g, theirs).is_some());
}

// ----- Exploration Broodship -----

fn broodship(g: &mut Game, charge: i32) -> ObjId {
    let ship = put(g, 0, "Exploration Broodship");
    g.objects[ship.0 as usize].kind_counters = charge;
    ship
}

#[test]
fn exploration_broodship_asks_which_land_to_sacrifice() {
    let mut g = game_with(2, 0);
    broodship(&mut g, 8);
    let lands = [put(&mut g, 0, "Forest"), put(&mut g, 0, "Mountain")];
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let other = graveyard(&mut g, 0, "Llanowar Elves");
    assert!(way(&g, bolt).is_none(), "a permanent spell");
    use_way(&mut g, bears);
    let mut legal = asked(&g, 0);
    legal.sort_by_key(|a| format!("{a:?}"));
    let mut want = vec![Action::Pick(lands[0]), Action::Pick(lands[1]), Action::No];
    want.sort_by_key(|a| format!("{a:?}"));
    assert_eq!(legal, want);
    let mut no = g.clone();
    act(&mut no, Action::No);
    assert_eq!(no.pending, Pending::Priority(0));
    assert!(way(&no, bears).is_some(), "nothing used up");
    // The land taps for mana, then it's sacrificed.
    act(&mut g, Action::Pick(lands[0]));
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(
        (zone(&g, bears), zone(&g, lands[0])),
        (Zone::Battlefield, Zone::Graveyard)
    );
    assert_eq!(zone(&g, lands[1]), Zone::Battlefield);
    put(&mut g, 0, "Forest");
    assert!(way(&g, other).is_none(), "once during each of your turns");
}

#[test]
fn exploration_broodship_needs_its_counters_and_a_land() {
    let mut g = game2();
    let ship = broodship(&mut g, 7);
    let walker = graveyard(&mut g, 0, "Phyrexian Walker");
    assert!(way(&g, walker).is_none(), "8+");
    g.objects[ship.0 as usize].kind_counters = 8;
    assert!(way(&g, walker).is_some());
    let mut g = game_with(2, 0);
    broodship(&mut g, 8);
    let walker = graveyard(&mut g, 0, "Phyrexian Walker");
    assert!(way(&g, walker).is_none(), "no land to sacrifice");
}

#[test]
fn exploration_broodship_gives_a_land_play_at_three_counters() {
    for (charge, plays) in [(2, 1), (3, 2)] {
        let mut g = game2();
        broodship(&mut g, charge);
        let lands: Vec<ObjId> = (0..3).map(|_| hand(&mut g, 0, "Forest")).collect();
        let mut played = 0;
        for &l in &lands {
            if can(&g, Action::PlayLand(l)) {
                act(&mut g, Action::PlayLand(l));
                played += 1;
            }
        }
        assert_eq!(played, plays, "{charge} counters");
    }
}

// ----- Coram -----

/// Coram attacks in a four-player game; what each player milled.
fn coram_mills(tops: [&str; 4]) -> (Game, ObjId, [ObjId; 4]) {
    let mut g = multi(4);
    let coram = put(&mut g, 0, "Coram, the Undertaker");
    let mut q = 0;
    let milled = tops.map(|name| {
        q += 1;
        library(&mut g, q - 1, name)
    });
    attack(&mut g, coram, 1);
    main2(&mut g, 0);
    for c in milled {
        assert_eq!(zone(&g, c), Zone::Graveyard);
    }
    (g, coram, milled)
}

#[test]
fn coram_plays_one_land_and_casts_one_spell_milled_this_turn_from_any_graveyard() {
    let (mut g, coram, [bears, vampire, forest, bolt]) =
        coram_mills(["Grizzly Bears", "Highborn Vampire", "Forest", "Lightning Bolt"]);
    assert_eq!(g.power(coram), 4, "the Vampire's");
    let old = graveyard(&mut g, 2, "Grizzly Bears");
    assert!(way(&g, old).is_none(), "not put there from a library this turn");
    for c in [bears, vampire, forest, bolt] {
        assert!(way(&g, c).is_some(), "{}", g.def_of(c).name);
    }
    use_way(&mut g, forest);
    settle(&mut g);
    assert_eq!(zone(&g, forest), Zone::Battlefield);
    cast_way(&mut g, vampire);
    assert_eq!(
        (zone(&g, vampire), g.obj(vampire).controller),
        (Zone::Battlefield, 0)
    );
    assert_eq!(g.power(coram), 2, "the Bears' now");
    assert!(
        way(&g, bears).is_none() && way(&g, bolt).is_none(),
        "a spell: one"
    );
    // Its rulings: another Coram gives another land and another spell.
    put(&mut g, 0, "Coram, the Undertaker");
    assert!(way(&g, bears).is_some());
}

/// The player who plays a land controls it (CR 110.2a, 305.1), at two and four seats: from another
/// player's graveyard (Coram), as already from exile (lane E's Hedonist's Trove).
#[test]
fn a_land_played_from_exile_or_another_graveyard_enters_under_who_plays_it() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let coram = put(&mut g, 0, "Coram, the Undertaker");
        let forest = library(&mut g, q, "Forest");
        attack(&mut g, coram, 1);
        main2(&mut g, 0);
        assert_eq!(zone(&g, forest), Zone::Graveyard);
        use_way(&mut g, forest);
        settle(&mut g);
        assert_eq!(zone(&g, forest), Zone::Battlefield, "{n} seats");
        assert_eq!((g.obj(forest).controller, g.obj(forest).owner), (0, q));
        // Its next land is an ordinary one again.
        g.extra_lands_this_turn[0] += 1;
        let own = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(own));
        assert_eq!(g.obj(own).controller, 0);

        let mut g = multi(n);
        let land = graveyard(&mut g, q, "Forest");
        let trove = hand(&mut g, 0, "Hedonist's Trove");
        cast_with(&mut g, trove, target_player(q));
        assert_eq!(zone(&g, land), Zone::Exile);
        act(&mut g, Action::PlayLand(land));
        settle(&mut g);
        assert_eq!((g.obj(land).controller, g.obj(land).owner), (0, q), "{n} seats");
    }
}

#[test]
fn coram_plays_only_one_land_whatever_the_land_plays_left() {
    let (mut g, _, [a, b, ..]) = coram_mills(["Forest", "Mountain", "Grizzly Bears", "Grizzly Bears"]);
    g.extra_lands_this_turn[0] += 2;
    use_way(&mut g, a);
    settle(&mut g);
    assert!(way(&g, b).is_none(), "\"you may play a land\"");
    let own = hand(&mut g, 0, "Forest");
    assert!(can(&g, Action::PlayLand(own)));
    next_turn(&mut g);
    assert!(!castable(&g, b), "during your turns, and this turn's cards");
}

// ----- Eye of Duskmantle -----

/// Seat 0 surveils its top two cards into its graveyard.
fn surveil_two(g: &mut Game) {
    let glarb = put(g, 0, "Glarb, Calamity's Augur");
    act(g, Action::Activate(glarb, 0));
    run(g, yes_or_first);
}

#[test]
fn eye_of_duskmantle_pays_life_for_cards_surveilled_this_turn() {
    let mut g = game2();
    put(&mut g, 0, "Eye of Duskmantle");
    let forest = library(&mut g, 0, "Forest");
    let vampire = library(&mut g, 0, "Highborn Vampire");
    let milled = graveyard(&mut g, 0, "Swab Goblin");
    let halves = graveyard(&mut g, 0, KNIGHT);
    surveil_two(&mut g);
    assert_eq!(
        (zone(&g, forest), zone(&g, vampire)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert!(way(&g, milled).is_none(), "put there another way");
    assert!(way(&g, halves).is_none(), "neither of its halves");
    let mut later = g.clone();
    let mut poor = g.clone();
    poor.players[0].life = 3;
    assert!(way(&poor, vampire).is_none(), "4 life to pay");
    cast_way(&mut g, vampire);
    assert_eq!((zone(&g, vampire), tapped_lands(&g, 0)), (Zone::Battlefield, 0));
    assert_eq!(life(&g), [36, 40]);
    use_way(&mut g, forest);
    settle(&mut g);
    assert_eq!(
        (zone(&g, forest), life(&g)[0]),
        (Zone::Battlefield, 36),
        "a land costs no life"
    );
    next_turn(&mut later);
    next_turn(&mut later);
    assert_eq!(later.active, 0);
    assert!(way(&later, vampire).is_none(), "surveilled this turn");
}

// ----- Whispersteel Dagger -----

#[test]
fn whispersteel_dagger_casts_one_creature_spell_from_the_damaged_players_graveyard() {
    let mut g = game_with(4, 0);
    g.multi_combat = true;
    for _ in 0..9 {
        put(&mut g, 0, "Island");
    }
    let dagger = put(&mut g, 0, "Whispersteel Dagger");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, dagger, bears);
    let theirs = graveyard(&mut g, 2, "Gigantosaurus");
    let second = graveyard(&mut g, 2, "Highborn Vampire");
    let bolt = graveyard(&mut g, 2, "Lightning Bolt");
    let elsewhere = [
        graveyard(&mut g, 1, "Swab Goblin"),
        graveyard(&mut g, 0, "Swab Goblin"),
    ];
    attack(&mut g, bears, 2);
    main2(&mut g, 0);
    assert_eq!(life(&g), [40, 40, 36, 40]);
    assert!(way(&g, bolt).is_none(), "a creature spell");
    assert!(
        elsewhere.iter().all(|&c| way(&g, c).is_none()),
        "that player's graveyard"
    );
    assert!(way(&g, second).is_some());
    // The permission came from a resolved effect: it stays without the Dagger.
    let mut later = g.clone();
    steal(&mut g, dagger, 1);
    cast_way(&mut g, theirs);
    assert_eq!(
        (zone(&g, theirs), g.obj(theirs).controller),
        (Zone::Battlefield, 0),
        "Islands pay {{G}}"
    );
    assert_eq!(tapped_lands(&g, 0), 5);
    assert!(way(&g, second).is_none(), "a creature spell: one");
    for _ in 0..4 {
        next_turn(&mut later);
    }
    assert_eq!(later.active, 0);
    assert!(way(&later, second).is_none(), "this turn");
}

// ----- Haldan and Pako -----

#[test]
fn pako_fetches_and_haldan_plays_what_his_controller_exiled() {
    let mut g = multi(4);
    let haldan = put(&mut g, 0, "Haldan, Avid Arcanist");
    put(&mut g, 1, "Haldan, Avid Arcanist");
    let pako = put(&mut g, 0, "Pako, Arcane Retriever");
    let bolt = library(&mut g, 0, "Lightning Bolt");
    let bears = library(&mut g, 1, "Grizzly Bears");
    let forest = library(&mut g, 2, "Forest");
    let divination = library(&mut g, 3, "Divination");
    attack(&mut g, pako, 1);
    main2(&mut g, 0);
    let all = [bolt, bears, forest, divination];
    assert!(all.iter().all(|&c| zone(&g, c) == Zone::Exile));
    assert_eq!(g.obj(pako).counters, 3, "for each noncreature card");
    for c in [bolt, forest, divination] {
        assert!(way(&g, c).is_some(), "{}", g.def_of(c).name);
    }
    assert!(way(&g, bears).is_none(), "a creature card that isn't a land");
    // Pako leaving changes nothing; without a Haldan there's no permission.
    g.move_card(pako, Zone::Graveyard);
    let mut gone = g.clone();
    gone.move_card(haldan, Zone::Exile);
    assert!(way(&gone, bolt).is_none());
    use_way(&mut g, forest);
    settle(&mut g);
    assert_eq!((g.obj(forest).controller, g.obj(forest).owner), (0, 2));
    let before = hand_len(&g, 0);
    cast_way(&mut g, divination);
    assert_eq!(hand_len(&g, 0), before + 2);
    // "Cards you exiled": seat 1's Haldan has none.
    next_turn(&mut g);
    assert_eq!(g.active, 1);
    assert!(way(&g, bolt).is_none());
    // No duration: still seat 0's on a later turn.
    for _ in 0..3 {
        next_turn(&mut g);
    }
    assert_eq!(g.active, 0);
    assert!(way(&g, bolt).is_some());
}

#[test]
fn haldan_and_pako_find_each_other() {
    for (one, other) in [
        ("Haldan, Avid Arcanist", "Pako, Arcane Retriever"),
        ("Pako, Arcane Retriever", "Haldan, Avid Arcanist"),
    ] {
        let mut g = multi(4);
        let partner = library(&mut g, 2, other);
        let card = hand(&mut g, 0, one);
        act(&mut g, Action::Cast(card));
        run(&mut g, |g| {
            let l = g.legal_actions();
            [
                Action::Target(Target::Player(2)),
                Action::Pick(partner),
                Action::Yes,
            ]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
        });
        assert_eq!(
            zone(&g, partner),
            Zone::Hand,
            "{one}: target player's own library"
        );
    }
}

// ----- Xander's Pact -----

#[test]
fn xanders_pact_casts_the_opponents_top_cards_for_life() {
    let mut g = multi(4);
    let own = library(&mut g, 0, "Swab Goblin");
    let vampire = library(&mut g, 1, "Highborn Vampire");
    let forest = library(&mut g, 2, "Forest");
    let bears = library(&mut g, 3, "Grizzly Bears");
    let pact = hand(&mut g, 0, "Xander's Pact");
    act(&mut g, Action::Cast(pact));
    settle(&mut g);
    assert_eq!(zone(&g, own), Zone::Library, "each opponent");
    assert!(way(&g, forest).is_none(), "\"cast spells\"");
    let mut later = g.clone();
    let paid = tapped_lands(&g, 0);
    cast_way(&mut g, vampire);
    cast_way(&mut g, bears);
    assert_eq!(life(&g), [34, 40, 40, 40]);
    assert_eq!(tapped_lands(&g, 0), paid, "life rather than mana");
    assert_eq!((g.obj(vampire).controller, g.obj(bears).controller), (0, 0));
    for _ in 0..4 {
        next_turn(&mut later);
    }
    assert_eq!(later.active, 0);
    assert!(way(&later, vampire).is_none(), "this turn");
}

#[test]
fn xanders_pact_and_its_casualty_copy_each_exile_a_card_from_each_opponent() {
    let mut g = multi(4);
    let cards: Vec<ObjId> = (1..4)
        .flat_map(|q| [(q, "Swab Goblin"), (q, "Grizzly Bears")])
        .map(|(q, name)| library(&mut g, q, name))
        .collect();
    let victim = put(&mut g, 0, "Grizzly Bears");
    let pact = hand(&mut g, 0, "Xander's Pact");
    act(&mut g, Action::CastWith(pact, victim));
    settle(&mut g);
    for c in cards {
        assert_eq!(zone(&g, c), Zone::Exile);
        assert!(way(&g, c).is_some());
    }
}

// ----- Casts during a resolution -----

/// The cards the open window offers seat `p`.
fn window(g: &Game, p: usize) -> Vec<ObjId> {
    assert_eq!(g.pending, Pending::FreeCast(p));
    let mut v = Vec::new();
    for a in g.legal_actions() {
        let c = match a {
            Action::PassPriority => continue,
            Action::Cast(c) | Action::CastModal(c, _) | Action::PlayLand(c) => c,
            _ => panic!("{a:?} in the window"),
        };
        if !v.contains(&c) {
            v.push(c);
        }
    }
    v
}

/// The cards seat `p` is asked to choose one of, by this lane's own question, with only actions the
/// bots' encoder knows.
fn choice(g: &Game, p: usize, why: W4zc2Why) -> Vec<ObjId> {
    match &g.decision {
        Some(Decision::LpPbAsk {
            player,
            why: LpPbWhy::W4cZonecast2(w),
            ..
        }) => assert_eq!((*player, *w), (p, why)),
        d => panic!("{d:?}"),
    }
    assert_eq!(g.pending, Pending::Decide(p));
    let legal = g.legal_actions();
    let picks: Vec<ObjId> = legal
        .iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(*c),
            _ => None,
        })
        .collect();
    assert_eq!(picks.len(), legal.len(), "{legal:?}");
    picks
}

/// Passes until seat `p` must answer one of this lane's own questions.
fn to_choice(g: &mut Game) {
    advance(g, |g| {
        matches!(
            g.decision,
            Some(Decision::LpPbAsk {
                why: LpPbWhy::W4cZonecast2(_),
                ..
            })
        )
    });
}

fn to_any_window(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::FreeCast(_)));
}

/// These creatures attack these seats, together.
fn attack_with(g: &mut Game, attacks: &[(ObjId, usize)]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &(c, q) in attacks {
        let a = g.legal_actions().into_iter().find(|a| match *a {
            Action::Attack(x) => x == c,
            Action::AttackPlayer(x, r) => x == c && r == q,
            _ => false,
        });
        act(g, a.expect("can attack"));
    }
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
}

#[test]
fn west_coast_expansion_casts_a_hero_free_at_five_or_more() {
    for (x, open) in [(5, true), (4, false)] {
        let mut g = game2();
        let spell = hand(&mut g, 0, "West Coast Expansion");
        let hulk = hand(&mut g, 0, "Professor Hulk");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::CastX(spell, x));
        if !open {
            settle(&mut g);
            assert_eq!(hand_len(&g, 0), 2 + x as usize);
            continue;
        }
        to_window(&mut g, vec![]);
        assert_eq!(hand_len(&g, 0), 2 + 5, "the cards are drawn first");
        assert_eq!(window(&g, 0), [hulk]);
        act(&mut g, Action::Cast(hulk));
        settle(&mut g);
        assert_eq!(zone(&g, hulk), Zone::Battlefield);
        assert_eq!(zone(&g, bears), Zone::Hand);
        assert_eq!(tapped_lands(&g, 0), 7, "only the Expansion was paid for");
    }
}

/// The Hero may be one of the cards just drawn, and may be left in hand.
#[test]
fn west_coast_expansion_sees_a_hero_it_drew_and_may_be_declined() {
    let mut g = game2();
    let hulk = library(&mut g, 0, "Professor Hulk");
    let spell = hand(&mut g, 0, "West Coast Expansion");
    act(&mut g, Action::CastX(spell, 5));
    to_window(&mut g, vec![]);
    assert_eq!(window(&g, 0), [hulk]);
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert_eq!(zone(&g, hulk), Zone::Hand);
    assert_eq!(g.pending, Pending::Priority(0));
}

#[test]
fn esper_valigarmanda_exiles_a_card_from_each_graveyard_and_casts_them() {
    let mut g = multi(4);
    let shock = graveyard(&mut g, 0, "Shock");
    let divination = graveyard(&mut g, 0, "Divination");
    let counterspell = graveyard(&mut g, 1, "Counterspell");
    let bears = graveyard(&mut g, 2, "Grizzly Bears");
    let opt = graveyard(&mut g, 3, "Opt");
    let brainstorm = graveyard(&mut g, 3, "Brainstorm");
    let esper = hand(&mut g, 0, "Summon: Esper Valigarmanda");
    act(&mut g, Action::Cast(esper));
    to_choice(&mut g);
    // Its controller chooses for every graveyard with a choice.
    assert_eq!(
        choice(&g, 0, W4zc2Why::ExileFromGraveyard(0)),
        [shock, divination]
    );
    act(&mut g, Action::Pick(divination));
    assert_eq!(zone(&g, divination), Zone::Graveyard, "all are exiled together");
    assert_eq!(choice(&g, 0, W4zc2Why::ExileFromGraveyard(3)), [opt, brainstorm]);
    act(&mut g, Action::Pick(opt));
    settle(&mut g);
    for c in [divination, counterspell, opt] {
        assert_eq!(zone(&g, c), Zone::Exile);
    }
    for c in [shock, bears, brainstorm] {
        assert_eq!(zone(&g, c), Zone::Graveyard);
    }

    // II, on seat 0's next turn: {R} for each of two lore counters, then a cast.
    to_any_window(&mut g);
    assert_eq!((g.turn, g.active, g.step), (7, 0, Step::Main1));
    assert_eq!(g.players[0].pool.len(), 2);
    let mut offered = window(&g, 0);
    offered.sort();
    let mut expected = vec![divination, opt];
    expected.sort();
    assert_eq!(offered, expected, "Counterspell has no target");
    let had = hand_len(&g, 0);
    act(&mut g, Action::Cast(divination));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), had + 2);
    assert_eq!(
        tapped_lands(&g, 0),
        1,
        "{{R}}{{R}} paid for the rest, of any type"
    );
    assert_eq!(zone(&g, divination), Zone::Graveyard);

    // III: another player's card, declined; then IV, and the Saga goes.
    to_any_window(&mut g);
    assert_eq!((g.turn, g.players[0].pool.len()), (11, 3));
    assert_eq!(window(&g, 0), [opt]);
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    to_any_window(&mut g);
    assert_eq!((g.turn, g.players[0].pool.len()), (15, 4));
    act(&mut g, Action::Cast(opt));
    settle(&mut g);
    assert!(g.players[3].graveyard.contains(&opt));
    assert_eq!(zone(&g, esper), Zone::Graveyard);
}

#[test]
fn amped_raptor_pays_energy_for_the_card() {
    let mut g = game2();
    let bears = library(&mut g, 0, "Grizzly Bears");
    let forest = library(&mut g, 0, "Forest");
    let raptor = hand(&mut g, 0, "Amped Raptor");
    act(&mut g, Action::Cast(raptor));
    to_window(&mut g, vec![]);
    assert_eq!(g.players[0].energy, 2);
    assert_eq!(window(&g, 0), [bears]);
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 0);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(zone(&g, forest), Zone::Exile);
    assert_eq!(tapped_lands(&g, 0), 2, "only Raptor was paid for with mana");
}

#[test]
fn amped_raptor_needs_the_energy_and_a_cast_from_hand() {
    // Mana value 3 for two energy: it stays exiled, and the energy is kept.
    let mut g = game2();
    let divination = library(&mut g, 0, "Divination");
    let raptor = hand(&mut g, 0, "Amped Raptor");
    act(&mut g, Action::Cast(raptor));
    settle(&mut g);
    assert_eq!(zone(&g, divination), Zone::Exile);
    assert_eq!(g.players[0].energy, 2);
    assert!(!castable(&g, divination));
    // It enters again, not cast: energy only. The same card was cast from hand before.
    let bears = library(&mut g, 0, "Grizzly Bears");
    let blink = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, blink, pick(vec![Target::Object(raptor)]));
    assert_eq!(zone(&g, raptor), Zone::Battlefield);
    assert_eq!(g.players[0].energy, 4);
    assert_eq!(zone(&g, bears), Zone::Library);
}

/// "Then if you cast it from your hand" looks back at the creature the trigger is about, even if it's
/// gone by then.
#[test]
fn amped_raptor_killed_in_response_was_still_cast_from_hand() {
    let mut g = game2();
    let bears = library(&mut g, 0, "Grizzly Bears");
    let raptor = hand(&mut g, 0, "Amped Raptor");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(raptor));
    advance(&mut g, |g| {
        zone(g, raptor) == Zone::Battlefield && !g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Object(raptor)));
    to_window(&mut g, vec![]);
    assert_eq!(zone(&g, raptor), Zone::Graveyard);
    assert_eq!(window(&g, 0), [bears]);
}

#[test]
fn blue_mages_cane_copies_a_card_from_the_defending_players_graveyard_for_three() {
    let mut g = multi(4);
    let cane = put(&mut g, 0, "Blue Mage's Cane");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, cane, bears);
    assert_eq!((g.power(bears), g.toughness(bears)), (2, 4));
    assert!(g.has_subtype(bears, "Wizard") && g.has_subtype(bears, "Bear"));
    let other = graveyard(&mut g, 1, "Shock");
    let divination = graveyard(&mut g, 2, "Divination");
    let forest = graveyard(&mut g, 2, "Forest");
    attack(&mut g, bears, 2);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(object_targets(&g), [divination], "not {other:?} or {forest:?}");
    act(&mut g, Action::Target(Target::Object(divination)));
    to_window(&mut g, vec![]);
    assert_eq!(zone(&g, divination), Zone::Exile);
    let copies = window(&g, 0);
    let &[copy] = copies.as_slice() else {
        panic!("{copies:?}");
    };
    assert_ne!(copy, divination, "the copy is cast, not the card");
    let had = hand_len(&g, 0);
    act(&mut g, Action::Cast(copy));
    main2(&mut g, 0);
    assert_eq!(hand_len(&g, 0), had + 2);
    assert_eq!(tapped_lands(&g, 0), 3);
    assert_eq!(zone(&g, divination), Zone::Exile);
    assert_eq!(zone(&g, copy), Zone::Gone);
}

/// {3} is an alternative cost, so a card with no mana cost can be cast for it (CR 118.6a), and a
/// discount applies to it (CR 118.9b, 601.2f).
#[test]
fn blue_mages_canes_price_covers_a_card_without_a_mana_cost_and_is_reduced() {
    for (discount, paid) in [(false, 3), (true, 2)] {
        let mut g = game2();
        let cane = put(&mut g, 0, "Blue Mage's Cane");
        let bears = put(&mut g, 0, "Grizzly Bears");
        attach(&mut g, cane, bears);
        if discount {
            put(&mut g, 0, "Goblin Electromancer");
        }
        let vision = graveyard(&mut g, 1, "Ancestral Vision");
        attack(&mut g, bears, 1);
        to_window(&mut g, vec![Target::Object(vision)]);
        let copy = window(&g, 0)[0];
        act(&mut g, Action::Cast(copy));
        run(&mut g, target_player(0));
        assert_eq!(hand_len(&g, 0), 3);
        assert_eq!(tapped_lands(&g, 0), paid);
    }
}

#[test]
fn blue_mages_cane_may_be_declined_and_comes_with_a_hero() {
    let mut g = game2();
    let cane = hand(&mut g, 0, "Blue Mage's Cane");
    act(&mut g, Action::Cast(cane));
    settle(&mut g);
    let hero = g.obj(cane).attached_to.expect("job select attaches it").0;
    assert!(g.is_token(hero) && g.has_subtype(hero, "Hero") && g.has_subtype(hero, "Wizard"));
    assert_eq!((g.power(hero), g.toughness(hero)), (1, 3));
    let shock = graveyard(&mut g, 1, "Shock");
    g.objects[hero.0 as usize].since_turn = 0;
    attack(&mut g, hero, 1);
    to_window(&mut g, vec![Target::Object(shock)]);
    let copy = window(&g, 0)[0];
    act(&mut g, Action::PassPriority);
    main2(&mut g, 0);
    assert_eq!((zone(&g, shock), zone(&g, copy)), (Zone::Exile, Zone::Gone));
    assert!(!castable(&g, shock));
}

#[test]
fn ryan_sinclair_casts_up_to_his_power_and_puts_the_rest_on_the_bottom() {
    // Mana value 2 for power 2.
    let mut g = multi(4);
    let ryan = put(&mut g, 0, "Ryan Sinclair");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let forest = library(&mut g, 0, "Forest");
    attack(&mut g, ryan, 1);
    to_window(&mut g, vec![]);
    assert_eq!(window(&g, 0), [bears]);
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(g.players[0].library[0], forest);
    assert_eq!(tapped_lands(&g, 0), 0);

    // Mana value 3 isn't offered, and both go to the bottom.
    let mut g = multi(4);
    let ryan = put(&mut g, 0, "Ryan Sinclair");
    let grizzly = library(&mut g, 0, "Alpine Grizzly");
    let forest = library(&mut g, 0, "Forest");
    attack(&mut g, ryan, 1);
    settle(&mut g);
    let bottom = &g.players[0].library[..2];
    assert!(bottom.contains(&grizzly) && bottom.contains(&forest));

    // A card with {X} counts as mana value 0 for it, and X is 0 (CR 107.3b, 202.3e).
    let mut g = multi(4);
    let ryan = put(&mut g, 0, "Ryan Sinclair");
    let ballista = library(&mut g, 0, "Walking Ballista");
    attack(&mut g, ryan, 1);
    to_window(&mut g, vec![]);
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::CastX(_, 1..))));
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert_eq!(g.players[0].library[0], ballista, "declined");
}

#[test]
fn the_ur_sphinx_mills_everyone_and_casts_one_card_of_each_player() {
    let mut g = multi(4);
    let ur = put(&mut g, 0, "The Ur-Sphinx");
    let other = put(&mut g, 0, "Sphinx of Jwar Isle");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let land = library(&mut g, 0, "Forest");
    let concentrate = library(&mut g, 1, "Concentrate");
    let divination = library(&mut g, 1, "Divination");
    let lions = library(&mut g, 2, "Savannah Lions");
    let crab = library(&mut g, 2, "Ancient Crab");
    // Seat 3 mills two Plains. Two Sphinxes attack: two cards each.
    attack_with(&mut g, &[(ur, 1), (other, 2)]);
    to_window(&mut g, vec![]);
    for q in 0..4 {
        assert_eq!(g.players[q].graveyard.len(), 2, "seat {q}");
    }
    let has = |g: &Game, want: &[ObjId]| {
        let mut v = window(g, 0);
        v.sort();
        let mut want = want.to_vec();
        want.sort();
        assert_eq!(v, want);
    };
    has(&g, &[bears, concentrate, divination, lions, crab]);
    act(&mut g, Action::Cast(divination));
    has(&g, &[bears, lions, crab]);
    act(&mut g, Action::Cast(crab));
    has(&g, &[bears]);
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 0), 0);
    assert_eq!(hand_len(&g, 0), 2);
    assert_eq!((g.obj(crab).controller, g.obj(crab).owner), (0, 2));
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert!(g.players[1].graveyard.contains(&divination));
    for c in [land, concentrate, lions] {
        assert_eq!(zone(&g, c), Zone::Graveyard);
        assert!(!castable(&g, c));
    }
}

#[test]
fn the_ur_sphinx_makes_other_sphinxes_cheaper() {
    let mut g = game2();
    put(&mut g, 0, "The Ur-Sphinx");
    let sphinx = hand(&mut g, 0, "Sphinx of Jwar Isle");
    cast_with(&mut g, sphinx, first);
    assert_eq!(tapped_lands(&g, 0), 5);
}

#[test]
fn djinn_of_wishes_plays_the_top_card_or_exiles_it() {
    let mut g = game_with(2, 12);
    let djinn = hand(&mut g, 0, "Djinn of Wishes");
    act(&mut g, Action::Cast(djinn));
    settle(&mut g);
    assert_eq!(g.obj(djinn).kind_counters, 3);
    let wish = |g: &mut Game| {
        act(g, Action::Activate(djinn, 0));
        while matches!(g.pending, Pending::Priority(_)) && !g.items.is_empty() {
            act(g, Action::PassPriority);
        }
    };
    // A spell, free.
    let bears = library(&mut g, 0, "Grizzly Bears");
    wish(&mut g);
    assert_eq!(window(&g, 0), [bears]);
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(tapped_lands(&g, 0), 9);
    // A land, as the turn's land play.
    let forest = library(&mut g, 0, "Forest");
    wish(&mut g);
    assert_eq!(window(&g, 0), [forest]);
    act(&mut g, Action::PlayLand(forest));
    assert_eq!(
        (zone(&g, forest), g.players[0].lands_played),
        (Zone::Battlefield, 1)
    );
    assert_eq!(g.pending, Pending::Priority(0));
    // No land play left: it's exiled, not put on the bottom.
    let island = library(&mut g, 0, "Island");
    wish(&mut g);
    assert_eq!(g.pending, Pending::Priority(0));
    assert_eq!(zone(&g, island), Zone::Exile);
    assert!(!can(&g, Action::Activate(djinn, 0)), "no wish counters left");
}

#[test]
fn djinn_of_wishes_exiles_a_card_not_played() {
    let mut g = game2();
    let djinn = put(&mut g, 0, "Djinn of Wishes");
    g.objects[djinn.0 as usize].kind_counters = 1;
    let bears = library(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(djinn, 0));
    to_window(&mut g, vec![]);
    act(&mut g, Action::PassPriority);
    assert_eq!(zone(&g, bears), Zone::Exile);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(!castable(&g, bears));
}

/// Seat 1's Troi, on seat 0's turn, aimed at seat 0; the window is open.
fn troi(g: &mut Game) -> ObjId {
    let troi = put(g, 1, "Cmdr. Troi, Outgoing Empath");
    act(g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    act(g, Action::Activate(troi, 0));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        let players: Vec<Action> = (0..g.n_players())
            .map(|q| Action::Target(Target::Player(q)))
            .collect();
        let legal = g.legal_actions();
        let offered: Vec<&Action> = players.iter().filter(|a| legal.contains(a)).collect();
        assert_eq!(offered, [&players[0]], "only the opponent whose turn it is");
        act(g, players[0]);
    }
    while matches!(g.pending, Pending::Priority(_)) && !g.items.is_empty() {
        act(g, Action::PassPriority);
    }
    troi
}

#[test]
fn troi_copies_the_spell_the_active_opponent_casts() {
    let mut g = multi(4);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let forest = hand(&mut g, 0, "Forest");
    let before = life(&g);
    troi(&mut g);
    assert_eq!(window(&g, 0), [bolt], "not {forest:?}");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(2)));
    // The copy goes on the stack before anyone has priority; seat 1 chooses its target.
    assert_eq!(g.pending, Pending::ChooseTarget(1));
    act(&mut g, Action::Target(Target::Player(0)));
    assert_eq!(g.pending, Pending::Priority(0));
    assert_eq!(g.items.len(), 2);
    settle(&mut g);
    assert_eq!(life(&g), [before[0] - 3, before[1], before[2] - 3, before[3]]);
    assert_eq!(tapped_lands(&g, 0), 0);
    assert_eq!(hand_len(&g, 1), 0, "no card drawn");
}

#[test]
fn trois_copy_of_a_creature_spell_becomes_a_token_of_hers() {
    let mut g = multi(4);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    troi(&mut g);
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).controller, 0);
    assert_eq!(tokens(&g, 1, "Grizzly Bears").len(), 1);
}

#[test]
fn troi_draws_if_nothing_is_cast() {
    for castable_card in [true, false] {
        let mut g = multi(4);
        if castable_card {
            hand(&mut g, 0, "Lightning Bolt");
        }
        troi(&mut g);
        if castable_card {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(hand_len(&g, 1), 1);
        assert_eq!(g.pending, Pending::Priority(0));
    }
}

/// The draw after a declined cast can be replaced by dredge, and the game goes on from there.
#[test]
fn trois_draw_can_be_dredged() {
    let mut g = multi(4);
    hand(&mut g, 0, "Lightning Bolt");
    let loam = graveyard(&mut g, 1, "Life from the Loam");
    troi(&mut g);
    act(&mut g, Action::PassPriority);
    assert!(matches!(g.decision, Some(Decision::Dredge { .. })));
    assert_eq!(g.pending, Pending::Decide(1));
    act(&mut g, Action::Pick(loam));
    assert_eq!(zone(&g, loam), Zone::Hand);
    assert_eq!(g.players[1].graveyard.len(), 3);
    assert_eq!(g.pending, Pending::Priority(0));
}

#[test]
fn troi_does_nothing_on_her_controllers_own_turn() {
    let mut g = multi(4);
    let troi = put(&mut g, 0, "Cmdr. Troi, Outgoing Empath");
    assert!(!can(&g, Action::Activate(troi, 0)));
}

// ----- Permissions -----

/// "During any turn you attacked with a commander, you may play those cards."
#[test]
fn neriv_exiles_by_token_names_and_plays_on_turns_with_a_commander_attack() {
    let mut g = multi(4);
    let neriv = hand(&mut g, 0, "Neriv, Crackling Vanguard");
    let girl = hand(&mut g, 0, "The Unbeatable Squirrel Girl");
    act(&mut g, Action::Cast(neriv));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 2);
    act(&mut g, Action::Cast(girl));
    settle(&mut g);
    // Goblin, Goblin and Squirrel: two names, two cards.
    let deep = library(&mut g, 0, "Divination");
    let shock = library(&mut g, 0, "Shock");
    let forest = library(&mut g, 0, "Forest");
    g.objects[neriv.0 as usize].since_turn = 0;
    attack(&mut g, neriv, 1);
    main2(&mut g, 0);
    assert_eq!(
        (zone(&g, forest), zone(&g, shock), zone(&g, deep)),
        (Zone::Exile, Zone::Exile, Zone::Library)
    );
    assert!(
        !castable(&g, shock) && !castable(&g, forest),
        "Neriv isn't a commander here"
    );

    // Any commander, even another player's (CR 903.3), and not Neriv herself.
    turn_of(&mut g, 7, 0);
    assert!(!castable(&g, shock));
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.commanders[2] = Some(bears);
    steal(&mut g, neriv, 3); // the permission stays with the player who got it
    attack(&mut g, bears, 1);
    main2(&mut g, 0);
    assert!(castable(&g, shock) && castable(&g, forest));
    act(&mut g, Action::PlayLand(forest));
    assert_eq!(zone(&g, forest), Zone::Battlefield);

    // Not on the next turn, without such an attack.
    turn_of(&mut g, 8, 1);
    assert!(!castable(&g, shock));
    turn_of(&mut g, 11, 0);
    assert!(!castable(&g, shock));
    attack(&mut g, bears, 1);
    main2(&mut g, 0);
    act(&mut g, Action::Cast(shock));
    run(&mut g, target_player(2));
    assert_eq!(zone(&g, shock), Zone::Graveyard);
}

#[test]
fn neriv_as_a_commander_plays_the_cards_the_same_turn() {
    let mut g = multi(4);
    let neriv = put(&mut g, 0, "Neriv, Crackling Vanguard");
    g.commanders[0] = Some(neriv);
    let girl = hand(&mut g, 0, "The Unbeatable Squirrel Girl");
    act(&mut g, Action::Cast(girl));
    settle(&mut g);
    let shock = library(&mut g, 0, "Shock");
    attack(&mut g, neriv, 1);
    main2(&mut g, 0);
    assert!(castable(&g, shock));
}

/// "Whenever an opponent attacks you and/or one or more planeswalkers you control": once for the
/// declaration, only for the player attacked.
#[test]
fn cunning_rhetoric_takes_the_attackers_top_card_once() {
    let mut g = multi(4);
    let rhetoric = put(&mut g, 1, "Cunning Rhetoric");
    let theirs = put(&mut g, 2, "Cunning Rhetoric");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let deep = library(&mut g, 0, "Shock");
    let divination = library(&mut g, 0, "Divination");
    attack_with(&mut g, &[(a, 1), (b, 1)]);
    settle(&mut g);
    assert_eq!(zone(&g, divination), Zone::Exile);
    assert_eq!(zone(&g, deep), Zone::Library, "one card, and none for {theirs:?}");
    main2(&mut g, 0);
    assert!(!castable(&g, divination), "not its owner");
    // It stays with the player who got it, whoever has the enchantment.
    steal(&mut g, rhetoric, 3);
    let islands: Vec<ObjId> = g
        .permanents(1)
        .filter(|&x| g.def_of(x).types.land && g.def_of(x).name != "Forest")
        .collect();
    for x in islands {
        g.objects[x.0 as usize].controller = 3;
    }
    turn_of(&mut g, 4, 1);
    let had = hand_len(&g, 1);
    act(&mut g, Action::Cast(divination)); // {2}{U} from Forests
    settle(&mut g);
    assert_eq!(hand_len(&g, 1), had + 2);
    assert!(g.players[0].graveyard.contains(&divination));
}

#[test]
fn cunning_rhetoric_sees_an_attack_on_a_planeswalker_and_plays_a_land() {
    let mut g = multi(4);
    put(&mut g, 1, "Cunning Rhetoric");
    let teferi = put(&mut g, 1, "Teferi, Time Raveler");
    g.objects[teferi.0 as usize].loyalty = 4;
    let bears = put(&mut g, 0, "Grizzly Bears");
    let forest = library(&mut g, 0, "Forest");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlaneswalker(bears, teferi));
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::FinishAttacks);
    }
    settle(&mut g);
    assert_eq!(zone(&g, forest), Zone::Exile);
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PlayLand(forest));
    assert_eq!((g.obj(forest).controller, g.obj(forest).owner), (1, 0));
}

/// "You may play that card for as long as it remains exiled": the player who controlled the ability.
#[test]
fn fiend_of_the_shadows_plays_the_card_the_damaged_player_chose() {
    let mut g = multi(4);
    let fiend = put(&mut g, 0, "Fiend of the Shadows");
    let shock = hand(&mut g, 2, "Shock");
    let divination = hand(&mut g, 2, "Divination");
    let other = hand(&mut g, 1, "Divination");
    attack(&mut g, fiend, 2);
    to_choice(&mut g);
    assert_eq!(choice(&g, 2, W4zc2Why::ExileFromHand), [shock, divination]);
    act(&mut g, Action::Pick(divination));
    assert_eq!(
        (zone(&g, divination), zone(&g, shock), zone(&g, other)),
        (Zone::Exile, Zone::Hand, Zone::Hand)
    );
    steal(&mut g, fiend, 3);
    turn_of(&mut g, 7, 0);
    act(&mut g, Action::Cast(divination));
    settle(&mut g);
    assert!(g.players[2].graveyard.contains(&divination));
}

#[test]
fn fiend_of_the_shadows_regenerates_for_a_human_and_an_empty_hand_gives_nothing() {
    let mut g = game2();
    let fiend = put(&mut g, 0, "Fiend of the Shadows");
    let human = put(&mut g, 0, "Benevolent Bodyguard");
    act(&mut g, Action::ActivateWith(fiend, 0, human));
    settle(&mut g);
    assert_eq!(zone(&g, human), Zone::Graveyard);
    murder(&mut g, fiend);
    assert_eq!(zone(&g, fiend), Zone::Battlefield, "regenerated");
    assert!(g.obj(fiend).tapped);

    let mut g = game2();
    let fiend = put(&mut g, 0, "Fiend of the Shadows");
    attack(&mut g, fiend, 1);
    main2(&mut g, 0);
    assert_eq!(life(&g), [40, 37]);
}

// ----- Cards other lanes parked -----

fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort();
    v
}

/// What seat `p` may answer to this lane's own question.
fn answers(g: &Game, p: usize, why: W4zc2Why) -> Vec<Action> {
    match &g.decision {
        Some(Decision::LpPbAsk {
            player,
            why: LpPbWhy::W4cZonecast2(w),
            ..
        }) => assert_eq!((*player, *w), (p, why)),
        d => panic!("{d:?}"),
    }
    assert_eq!(g.pending, Pending::Decide(p));
    g.legal_actions()
}

#[test]
fn hostage_takers_card_is_cast_with_any_mana_or_given_back() {
    let mut g = multi(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let taker = hand(&mut g, 0, "Hostage Taker");
    cast_with(&mut g, taker, pick(vec![Target::Object(bears)]));
    assert_eq!(zone(&g, bears), Zone::Exile);
    // It leaves with the card still exiled: given back, and no longer castable.
    let mut back = g.clone();
    murder(&mut back, taker);
    assert_eq!(
        (zone(&back, bears), back.obj(bears).controller),
        (Zone::Battlefield, 2)
    );
    // Cast without green mana: no Forest untapped.
    for x in named(&g, 0, "Forest") {
        g.objects[x.0 as usize].tapped = true;
    }
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!((zone(&g, bears), g.obj(bears).controller), (Zone::Battlefield, 0));
    // Exiled again by something else, it isn't the Taker's to give back.
    let plow = hand(&mut g, 0, "Swords to Plowshares");
    cast_with(&mut g, plow, pick(vec![Target::Object(bears)]));
    murder(&mut g, taker);
    assert_eq!(zone(&g, bears), Zone::Exile);
}

#[test]
fn nashi_plays_one_of_the_top_cards_for_life() {
    let mut g = multi(4);
    let nashi = put(&mut g, 0, "Nashi, Moon Sage's Scion");
    let forest = library(&mut g, 0, "Forest");
    let vampire = library(&mut g, 1, "Highborn Vampire");
    let bears = library(&mut g, 2, "Grizzly Bears");
    attack(&mut g, nashi, 1);
    main2(&mut g, 0);
    for c in [forest, vampire, bears] {
        assert_eq!(zone(&g, c), Zone::Exile);
        assert!(way(&g, c).is_some());
        assert!(!can(&g, Action::Cast(c)), "for life, not mana");
    }
    let mut land = g.clone();
    use_way(&mut land, forest);
    settle(&mut land);
    assert_eq!(zone(&land, forest), Zone::Battlefield);
    assert!(way(&land, bears).is_none(), "\"one of those cards\"");
    cast_way(&mut g, bears);
    assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (38, 0));
    assert_eq!(g.obj(bears).controller, 0);
    assert!(way(&g, vampire).is_none() && way(&g, forest).is_none());
}

#[test]
fn nashi_has_ninjutsu() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let nashi = hand(&mut g, 0, "Nashi, Moon Sage's Scion");
    attack(&mut g, bears, 1);
    let swap = Action::ActivateWith(nashi, 0, bears);
    advance(&mut g, |g| can(g, swap));
    act(&mut g, swap);
    main2(&mut g, 0);
    assert_eq!(
        (zone(&g, bears), zone(&g, nashi)),
        (Zone::Hand, Zone::Battlefield)
    );
    assert_eq!(g.players[1].life, 37);
    assert_eq!(g.exile.len(), 4, "its trigger");
}

#[test]
fn silent_blade_oni_casts_a_spell_from_the_damaged_players_hand() {
    let mut g = multi(4);
    let oni = put(&mut g, 0, "Silent-Blade Oni");
    let forest = hand(&mut g, 2, "Forest");
    let bears = hand(&mut g, 2, "Grizzly Bears");
    let divination = hand(&mut g, 2, "Divination");
    hand(&mut g, 1, "Divination");
    attack(&mut g, oni, 2);
    to_choice(&mut g);
    let shown = [forest, bears, divination].map(Action::Pick);
    assert_eq!(
        answers(&g, 0, W4zc2Why::LookAtHand(2)),
        [&shown[..], &[Action::No]].concat()
    );
    let mut none = g.clone();
    act(&mut none, Action::Pick(forest));
    main2(&mut none, 0);
    assert_eq!(zone(&none, forest), Zone::Hand, "a land isn't a spell");
    act(&mut g, Action::Pick(bears));
    assert_eq!(window(&g, 0), [bears]);
    act(&mut g, Action::Cast(bears));
    main2(&mut g, 0);
    assert_eq!((zone(&g, bears), g.obj(bears).controller), (Zone::Battlefield, 0));
    assert_eq!(tapped_lands(&g, 0), 0);
    assert_eq!(
        (hand_len(&g, 2), zone(&g, divination)),
        (2, Zone::Hand),
        "one spell"
    );
}

#[test]
fn stolen_goods_casts_the_opponents_card_free_this_turn() {
    let mut g = multi(4);
    let bears = library(&mut g, 2, "Grizzly Bears");
    let forest = library(&mut g, 2, "Forest");
    let goods = hand(&mut g, 0, "Stolen Goods");
    cast_with(&mut g, goods, target_player(2));
    assert_eq!((zone(&g, bears), zone(&g, forest)), (Zone::Exile, Zone::Exile));
    assert!(!castable(&g, forest));
    let mut later = g.clone();
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!((g.obj(bears).controller, tapped_lands(&g, 0)), (0, 4));
    turn_of(&mut later, 7, 0);
    assert!(!castable(&later, bears), "until end of turn");
}

#[test]
fn arcade_gannon_casts_one_artifact_or_human_up_to_the_quest_counters() {
    let mut g = game2();
    let gannon = put(&mut g, 0, "Arcade Gannon");
    let disciple = graveyard(&mut g, 0, "Disciple of the Vault");
    let stone = graveyard(&mut g, 0, "Mind Stone");
    let lions = graveyard(&mut g, 0, "Savannah Lions");
    let ballista = graveyard(&mut g, 0, "Walking Ballista");
    assert!(way(&g, disciple).is_none(), "no quest counters");
    act(&mut g, Action::Activate(gannon, 0));
    settle(&mut g);
    assert_eq!((g.obj(gannon).quest, hand_len(&g, 0)), (1, 0));
    assert!(way(&g, disciple).is_some());
    assert!(way(&g, stone).is_none(), "mana value 2");
    assert!(way(&g, lions).is_none(), "no artifact or Human");
    g.objects[gannon.0 as usize].quest = 2;
    // X counts: 2 for X = 1, 4 for X = 2.
    let mut x = g.clone();
    use_way(&mut x, ballista);
    assert!(can(&x, Action::CastX(ballista, 1)) && !can(&x, Action::CastX(ballista, 2)));
    let mut again = g.clone();
    cast_way(&mut g, stone);
    assert_eq!((zone(&g, stone), tapped_lands(&g, 0)), (Zone::Battlefield, 2));
    assert!(way(&g, disciple).is_none(), "once");
    turn_of(&mut again, 5, 0);
    assert!(way(&again, disciple).is_some());
}

#[test]
fn return_the_past_flashes_back_instants_and_sorceries_on_your_turn() {
    let mut g = game2();
    put(&mut g, 0, "Return the Past");
    let divination = graveyard(&mut g, 0, "Divination");
    let shock = graveyard(&mut g, 0, "Shock");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = graveyard(&mut g, 1, "Shock");
    assert!(way(&g, shock).is_some());
    assert!(way(&g, bears).is_none() && way(&g, theirs).is_none());
    cast_way(&mut g, divination);
    assert_eq!((zone(&g, divination), hand_len(&g, 0)), (Zone::Exile, 2));
    assert_eq!(tapped_lands(&g, 0), 3);
    next_turn(&mut g);
    act(&mut g, Action::PassPriority);
    assert_eq!((g.active, g.pending), (1, Pending::Priority(0)));
    assert!(way(&g, shock).is_none(), "during your turn");
}

#[test]
fn river_songs_diary_keeps_the_spells_cast_from_hand_and_casts_one() {
    let mut g = game2();
    put(&mut g, 0, "River Song's Diary");
    let mut cards = Vec::new();
    for _ in 0..3 {
        let c = hand(&mut g, 0, "Divination");
        cast_with(&mut g, c, first);
        assert_eq!(zone(&g, c), Zone::Exile);
        cards.push(c);
    }
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(zone(&g, bears), Zone::Battlefield, "an instant or sorcery spell");
    let mut three = g.clone();
    turn_of(&mut three, 5, 0);
    assert!(
        cards.iter().all(|&c| zone(&three, c) == Zone::Exile),
        "four or more"
    );
    // Any player's.
    next_turn(&mut g);
    let c = hand(&mut g, 1, "Divination");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, c), Zone::Exile);
    cards.push(c);
    to_any_window(&mut g);
    assert_eq!((g.turn, g.step), (5, Step::Upkeep));
    let offered = window(&g, 0);
    assert!(offered.len() == 1 && cards.contains(&offered[0]), "{offered:?}");
    act(&mut g, Action::Cast(offered[0]));
    settle(&mut g);
    assert_eq!(
        zone(&g, offered[0]),
        Zone::Graveyard,
        "cast from exile, not from hand"
    );
    assert_eq!(tapped_lands(&g, 0), 0);
}

#[test]
fn the_day_of_the_doctor_plays_a_legendary_card_while_it_remains() {
    let mut g = game2();
    let gannon = library(&mut g, 0, "Arcade Gannon");
    let forest = library(&mut g, 0, "Forest");
    let day = hand(&mut g, 0, "The Day of the Doctor");
    cast_with(&mut g, day, first);
    assert_eq!((zone(&g, gannon), g.players[0].library[0]), (Zone::Exile, forest));
    assert!(castable(&g, gannon));
    // The Saga leaves: so does the permission.
    let mut gone = g.clone();
    let naturalize = hand(&mut gone, 0, "Naturalize");
    cast_with(&mut gone, naturalize, pick(vec![Target::Object(day)]));
    assert_eq!(
        (zone(&gone, day), zone(&gone, gannon)),
        (Zone::Graveyard, Zone::Exile)
    );
    assert!(!castable(&gone, gannon));

    act(&mut g, Action::Cast(gannon));
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 0), 9, "paid for");
    let own = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    // IV, on turn 9.
    to_choice(&mut g);
    assert_eq!((g.turn, g.active), (9, 0));
    assert_eq!(
        answers(&g, 0, W4zc2Why::ChooseDoctor),
        [Action::Pick(gannon), Action::No]
    );
    let mut none = g.clone();
    act(&mut none, Action::No);
    assert_eq!(
        answers(&none, 0, W4zc2Why::ExileOthers),
        [Action::Yes, Action::No]
    );
    act(&mut none, Action::No);
    settle(&mut none);
    assert_eq!((zone(&none, own), none.players[0].life), (Zone::Battlefield, 40));

    act(&mut g, Action::Pick(gannon));
    answers(&g, 0, W4zc2Why::ExileOthers); // no other Doctor to choose
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert_eq!((zone(&g, own), zone(&g, theirs)), (Zone::Exile, Zone::Exile));
    assert_eq!((zone(&g, gannon), g.players[0].life), (Zone::Battlefield, 27));
    assert_eq!(zone(&g, day), Zone::Graveyard);
}

#[test]
fn skyway_robber_casts_a_card_its_escape_exiled() {
    let mut g = multi(4);
    let robber = graveyard(&mut g, 0, "Skyway Robber");
    let stone = graveyard(&mut g, 0, "Mind Stone");
    let divination = graveyard(&mut g, 0, "Divination");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Forest");
    assert!(way(&g, robber).is_none(), "five others");
    graveyard(&mut g, 0, "Forest");
    cast_way(&mut g, robber);
    assert_eq!(zone(&g, robber), Zone::Battlefield);
    assert_eq!((g.players[0].graveyard.len(), tapped_lands(&g, 0)), (0, 4));
    g.objects[robber.0 as usize].since_turn = 0;
    // One that didn't escape has no such ability.
    let plain = put(&mut g, 0, "Skyway Robber");
    attack_with(&mut g, &[(robber, 1), (plain, 2)]);
    to_window(&mut g, vec![]);
    assert!(g.items.is_empty(), "one trigger");
    assert_eq!(
        sorted(window(&g, 0)),
        sorted(vec![stone, divination]),
        "not {bears:?}"
    );
    act(&mut g, Action::Cast(stone));
    main2(&mut g, 0);
    assert_eq!((zone(&g, stone), tapped_lands(&g, 0)), (Zone::Battlefield, 4));
    assert_eq!(zone(&g, divination), Zone::Exile);
}

#[test]
fn the_ruinous_powers_costs_the_cards_owner_life() {
    let mut g = multi(4);
    put(&mut g, 0, "The Ruinous Powers");
    turn_of(&mut g, 6, 3);
    let cards: Vec<ObjId> = (1..4).map(|q| library(&mut g, q, "Divination")).collect();
    turn_of(&mut g, 7, 0);
    let exiled: Vec<ObjId> = cards
        .iter()
        .copied()
        .filter(|&c| zone(&g, c) == Zone::Exile)
        .collect();
    let &[card] = exiled.as_slice() else {
        panic!("one opponent's: {exiled:?}");
    };
    for x in named(&g, 0, "Island") {
        g.objects[x.0 as usize].tapped = true; // any color
    }
    let mut later = g.clone();
    let owner = g.obj(card).owner;
    act(&mut g, Action::Cast(card));
    settle(&mut g);
    let expected: Vec<i32> = (0..4).map(|q| if q == owner { 37 } else { 40 }).collect();
    assert_eq!(life(&g), expected);
    assert!(g.players[owner].graveyard.contains(&card));
    next_turn(&mut later);
    act(&mut later, Action::PassPriority);
    turn_of(&mut later, 11, 0);
    assert!(!castable(&later, card), "until end of turn");
}

#[test]
fn durnan_exiles_a_creature_card_that_costs_less_for_each_opponent() {
    for (seats, paid) in [(2, 5), (4, 3)] {
        let mut g = multi(seats);
        let durnan = put(&mut g, 0, "Durnan of the Yawning Portal");
        let stone = library(&mut g, 0, "Mind Stone");
        let dreadmaw = library(&mut g, 0, "Colossal Dreadmaw");
        attack(&mut g, durnan, 1);
        advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
        assert_eq!(g.legal_actions(), [Action::Pick(dreadmaw), Action::No]);
        act(&mut g, Action::Pick(dreadmaw));
        main2(&mut g, 0);
        assert_eq!(zone(&g, dreadmaw), Zone::Exile);
        assert!(g.players[0].library[..3].contains(&stone), "on the bottom");
        // For as long as it remains exiled.
        let turn = 3 + 2 * seats as u32;
        turn_of(&mut g, turn, 0);
        act(&mut g, Action::Cast(dreadmaw));
        settle(&mut g);
        assert_eq!(zone(&g, dreadmaw), Zone::Battlefield);
        assert_eq!(tapped_lands(&g, 0), paid, "{seats} seats");
    }
}

#[test]
fn audacious_swap_gives_the_owner_the_top_card() {
    let mut g = multi(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let anthem = put(&mut g, 2, "Glorious Anthem");
    let swap = hand(&mut g, 0, "Audacious Swap");
    // A library of nothing else: the card shuffled in is the one exiled.
    let mut alone = g.clone();
    for c in std::mem::take(&mut alone.players[2].library) {
        alone.objects[c.0 as usize].zone = Zone::Graveyard;
        alone.players[2].graveyard.push(c);
    }
    act(&mut alone, Action::Cast(swap));
    let targets = object_targets(&alone);
    assert!(targets.contains(&bears) && !targets.contains(&anthem));
    act(&mut alone, Action::Target(Target::Object(bears)));
    to_window(&mut alone, vec![]);
    assert_eq!(window(&alone, 2), [bears], "its owner casts it");
    act(&mut alone, Action::Cast(bears));
    settle(&mut alone);
    assert_eq!(
        (zone(&alone, bears), alone.obj(bears).controller),
        (Zone::Battlefield, 2)
    );
    assert_eq!(tapped_lands(&alone, 2), 0);

    // A library of lands, once the target is a token: the land enters.
    let hero = {
        let cane = hand(&mut g, 0, "Blue Mage's Cane");
        cast_with(&mut g, cane, first);
        g.obj(cane).attached_to.expect("a Hero").0
    };
    let plains = named(&g, 0, "Plains").len();
    cast_with(&mut g, swap, pick(vec![Target::Object(hero)]));
    assert_eq!(zone(&g, hero), Zone::Gone);
    assert_eq!(named(&g, 0, "Plains").len(), plains + 1);
}

#[test]
fn sarevoks_tome_makes_two_mana_with_the_initiative() {
    let mut g = game_with(2, 0);
    let tome = put(&mut g, 0, "Sarevok's Tome");
    let stone = hand(&mut g, 0, "Mind Stone");
    assert!(!castable(&g, stone), "one mana");
    g.initiative = Some((1, tome));
    assert!(!castable(&g, stone), "another player's initiative");
    g.initiative = Some((0, tome));
    act(&mut g, Action::Cast(stone));
    settle(&mut g);
    assert!(g.obj(tome).tapped);
    assert_eq!(zone(&g, stone), Zone::Battlefield);
}

#[test]
fn sarevoks_tome_casts_a_card_once_a_dungeon_is_completed() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Sarevok's Tome");
    cast_with(&mut g, card, first);
    assert_eq!(g.initiative.map(|e| e.0), Some(0), "taken as it enters");

    let mut g = game2();
    let tome = put(&mut g, 0, "Sarevok's Tome");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let forest = library(&mut g, 0, "Forest");
    let activate = Action::Activate(tome, 0);
    assert!(!can(&g, activate));
    g.completed_dungeons[0] = 1;
    act(&mut g, activate);
    to_window(&mut g, vec![]);
    assert_eq!(window(&g, 0), [bears]);
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(
        (zone(&g, bears), zone(&g, forest)),
        (Zone::Battlefield, Zone::Exile)
    );
    assert_eq!(tapped_lands(&g, 0), 3);
}

#[test]
fn great_intelligences_plan_lets_the_opponent_choose() {
    let mut g = multi(4);
    for _ in 0..4 {
        hand(&mut g, 2, "Divination");
    }
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let plan = hand(&mut g, 0, "Great Intelligence's Plan");
    act(&mut g, Action::Cast(plan));
    act(&mut g, Action::Target(Target::Player(2)));
    to_choice(&mut g);
    assert_eq!(hand_len(&g, 0), 4, "three cards drawn first");
    assert_eq!(answers(&g, 2, W4zc2Why::Villainous), [Action::Yes, Action::No]);
    let mut discards = g.clone();
    act(&mut discards, Action::Yes);
    settle(&mut discards);
    assert_eq!((hand_len(&discards, 2), hand_len(&discards, 0)), (1, 4));
    act(&mut g, Action::No);
    to_window(&mut g, vec![]);
    assert_eq!(window(&g, 0), [bears]);
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!((zone(&g, bears), hand_len(&g, 2)), (Zone::Battlefield, 4));
    assert_eq!(tapped_lands(&g, 0), 6);
}

#[test]
fn aminatous_augury_casts_one_spell_of_each_type() {
    let mut g = game2();
    let deep = library(&mut g, 0, "Divination");
    let names = [
        "Forest",
        "Plains",
        "Grizzly Bears",
        "Colossal Dreadmaw",
        "Mind Stone",
        "Ornithopter",
        "Divination",
        "Shock",
    ];
    let cards: Vec<ObjId> = names.iter().map(|n| library(&mut g, 0, n)).collect();
    let &[forest, plains, bears, dreadmaw, stone, thopter, divination, shock] = cards.as_slice() else {
        unreachable!()
    };
    let augury = hand(&mut g, 0, "Aminatou's Augury");
    act(&mut g, Action::Cast(augury));
    to_choice(&mut g);
    let asked = answers(&g, 0, W4zc2Why::PutLand);
    assert_eq!(asked.len(), 3);
    for a in [Action::Pick(forest), Action::Pick(plains), Action::No] {
        assert!(asked.contains(&a));
    }
    act(&mut g, Action::Pick(forest));
    settle(&mut g);
    assert_eq!(
        (zone(&g, forest), zone(&g, plains)),
        (Zone::Battlefield, Zone::Exile)
    );
    assert_eq!(zone(&g, deep), Zone::Library, "eight cards");
    cast_way(&mut g, bears);
    assert!(way(&g, dreadmaw).is_none(), "one creature spell");
    assert!(way(&g, thopter).is_some(), "as the artifact spell");
    cast_way(&mut g, stone);
    assert!(way(&g, thopter).is_none(), "both its types are used");
    assert!(way(&g, shock).is_some() && way(&g, plains).is_none());
    cast_way(&mut g, divination);
    assert_eq!(hand_len(&g, 0), 2);
    assert_eq!(tapped_lands(&g, 0), 8, "only the Augury was paid for");
    next_turn(&mut g);
    next_turn(&mut g);
    assert!(way(&g, shock).is_none(), "until end of turn");
}

#[test]
fn tlincalli_hunter_casts_a_creature_from_exile_for_nothing_once_each_turn() {
    let mut g = multi(4);
    let hunter = hand(&mut g, 0, "Tlincalli Hunter // Retrieve Prey");
    let dreadmaw = graveyard(&mut g, 0, "Colossal Dreadmaw");
    let divination = graveyard(&mut g, 0, "Divination");
    act(&mut g, Action::CastOmen(hunter));
    assert_eq!(object_targets(&g), [dreadmaw], "not {divination:?}");
    act(&mut g, Action::Target(Target::Object(dreadmaw)));
    settle(&mut g);
    assert_eq!((zone(&g, dreadmaw), zone(&g, hunter)), (Zone::Exile, Zone::Exile));
    assert!(
        castable(&g, dreadmaw) && way(&g, dreadmaw).is_none(),
        "for its mana cost"
    );
    // Until the end of your next turn.
    let mut later = g.clone();
    turn_of(&mut later, 7, 0);
    assert!(castable(&later, dreadmaw));
    turn_of(&mut later, 11, 0);
    assert!(!castable(&later, dreadmaw));

    put(&mut g, 0, "Tlincalli Hunter // Retrieve Prey");
    assert!(way(&g, hunter).is_some(), "on an adventure");
    cast_way(&mut g, dreadmaw);
    assert_eq!((zone(&g, dreadmaw), tapped_lands(&g, 0)), (Zone::Battlefield, 2));
    assert!(way(&g, hunter).is_none(), "once each turn");
    assert!(can(&g, Action::Cast(hunter)), "for its mana cost");
}

/// Two "exile it instead" effects apply to one spell: its controller chooses (CR 616.1).
#[test]
fn with_two_river_songs_diaries_the_spells_controller_chooses() {
    let mut g = game2();
    let mine = put(&mut g, 0, "River Song's Diary");
    let theirs = put(&mut g, 1, "River Song's Diary");
    let kept = |g: &Game, c: ObjId| -> Vec<ObjId> {
        g.exiled_with.iter().filter(|e| e.2 == c).map(|e| e.0).collect()
    };
    next_turn(&mut g);
    assert_eq!(g.active, 1);
    let c = hand(&mut g, 1, "Divination");
    act(&mut g, Action::Cast(c));
    to_choice(&mut g);
    assert_eq!(zone(&g, c), Zone::Stack);
    assert_eq!(
        hand_len(&g, 1),
        3,
        "one drawn for the turn, and two as it resolved"
    );
    let asked = answers(&g, 1, W4zc2Why::ExiledWithWhich);
    assert_eq!(asked.len(), 2, "{asked:?}");
    for diary in [mine, theirs] {
        assert!(asked.contains(&Action::Pick(diary)));
        let mut g = g.clone();
        act(&mut g, Action::Pick(diary));
        settle(&mut g);
        assert_eq!((zone(&g, c), kept(&g, c)), (Zone::Exile, vec![diary]));
        assert_eq!(hand_len(&g, 1), 3, "it resolved once");
    }
}

/// "You could cast one artifact creature as your artifact card and another artifact creature as your
/// creature card." No card's type is fixed as it's cast: only whether all of them can differ counts.
#[test]
fn aminatous_augury_never_fixes_which_type_a_spell_was_cast_as() {
    let mut g = game2();
    let names = [
        "Ornithopter",
        "Memnite",
        "Mind Stone",
        "Grizzly Bears",
        "Plains",
        "Plains",
        "Plains",
        "Plains",
    ];
    let cards: Vec<ObjId> = names.iter().map(|n| library(&mut g, 0, n)).collect();
    let &[thopter, memnite, stone, bears, ..] = cards.as_slice() else {
        unreachable!()
    };
    let augury = hand(&mut g, 0, "Aminatou's Augury");
    act(&mut g, Action::Cast(augury));
    to_choice(&mut g);
    act(&mut g, Action::No);
    settle(&mut g);
    let offered = |g: &Game| -> Vec<ObjId> {
        let all = [thopter, memnite, stone, bears];
        all.into_iter().filter(|&c| way(g, c).is_some()).collect()
    };
    assert_eq!(offered(&g), [thopter, memnite, stone, bears]);
    cast_way(&mut g, thopter);
    assert_eq!(
        offered(&g),
        [memnite, stone, bears],
        "as the artifact or the creature"
    );
    // Both types are used by any second one: three cards can't share two types.
    for second in [memnite, stone, bears] {
        let mut g = g.clone();
        cast_way(&mut g, second);
        assert_eq!(
            (zone(&g, thopter), zone(&g, second)),
            (Zone::Battlefield, Zone::Battlefield)
        );
        assert!(offered(&g).is_empty(), "after {}", g.def_of(second).name);
    }
}

// ----- The other half or face of a card (game/w4c_freecast.rs) -----

const KNIGHT: &str = "Foulmire Knight // Profane Insight"; // {B} creature; {2}{B} instant: draw, lose 1 life
const HALVAR: &str = "Halvar, God of Battle // Sword of the Realms"; // {2}{W}{W}; {1}{W} Equipment

/// The casts offered now, in the order of `want` where they're the same.
fn assert_offered(g: &Game, want: &[Action]) {
    let mut casts = g.legal_actions();
    casts.retain(|a| *a != Action::PassPriority);
    assert_eq!(casts.len(), want.len(), "{casts:?}");
    assert!(want.iter().all(|a| casts.contains(a)), "{casts:?}");
}

/// "A spell from their hand": the Adventure too. The copy is of the Adventure: no creature token.
#[test]
fn trois_opponent_can_cast_an_adventure_and_she_copies_that() {
    let mut g = multi(4);
    let knight = hand(&mut g, 0, KNIGHT);
    let before = life(&g);
    troi(&mut g);
    assert_eq!(g.pending, Pending::FreeCast(0));
    assert_offered(&g, &[Action::Cast(knight), Action::CastOmen(knight)]);
    let mut creature = g.clone();
    act(&mut g, Action::CastOmen(knight));
    settle(&mut g);
    assert_eq!(life(&g), [before[0] - 1, before[1] - 1, before[2], before[3]]);
    assert_eq!((hand_len(&g, 0), hand_len(&g, 1)), (1, 1), "one from each spell");
    assert_eq!(zone(&g, knight), Zone::Exile);
    assert!(can(&g, Action::Cast(knight)), "on an adventure");
    assert!((0..4).all(|p| g.permanents(p).all(|x| !g.is_token(x))));
    assert_eq!(tapped_lands(&g, 0), 0);

    act(&mut creature, Action::Cast(knight));
    settle(&mut creature);
    assert_eq!(zone(&creature, knight), Zone::Battlefield);
    let copies = creature.permanents(1).filter(|&x| creature.is_token(x)).count();
    assert_eq!((copies, hand_len(&creature, 1)), (1, 0));
}

/// Either half of a split card, and a modal card's back.
#[test]
fn trois_opponent_can_cast_a_right_half_or_a_back_face() {
    let mut g = multi(4);
    let fire = hand(&mut g, 0, "Fire // Ice");
    let halvar = hand(&mut g, 0, HALVAR);
    let commit = hand(&mut g, 0, "Commit // Memory"); // an aftermath half: from a graveyard only
    let bears = put(&mut g, 2, "Grizzly Bears");
    let elves = put(&mut g, 3, "Llanowar Elves");
    troi(&mut g);
    let casts = g.legal_actions();
    for a in [
        Action::CastOmen(fire),
        Action::Cast(halvar),
        Action::CastModal(halvar, 1),
    ] {
        assert!(casts.contains(&a), "{a:?} not in {casts:?}");
    }
    assert!(!casts.contains(&Action::CastOmen(commit)));
    let mut sword = g.clone();
    act(&mut g, Action::CastOmen(fire));
    act(&mut g, Action::Target(Target::Object(bears)));
    assert_eq!(g.pending, Pending::ChooseTarget(1), "Troi's player aims the copy");
    act(&mut g, Action::Target(Target::Object(elves)));
    settle(&mut g);
    assert!(g.obj(bears).tapped && g.obj(elves).tapped);
    assert_eq!((hand_len(&g, 0), hand_len(&g, 1)), (3, 1));
    assert_eq!(zone(&g, fire), Zone::Graveyard);

    act(&mut sword, Action::CastModal(halvar, 1));
    settle(&mut sword);
    assert_eq!(zone(&sword, halvar), Zone::Battlefield);
    assert_eq!(sword.def_of(halvar).name, "Sword of the Realms");
    assert_eq!((sword.obj(halvar).controller, tapped_lands(&sword, 0)), (0, 0));
    // Troi's player has a token of it. Which face it has up waits for the shared copy code (CR 707.10g).
    let copies: Vec<ObjId> = sword.permanents(1).filter(|&x| sword.is_token(x)).collect();
    assert_eq!((copies.len(), hand_len(&sword, 1)), (1, 0));
    assert_eq!(sword.obj(copies[0]).def, sword.obj(halvar).def);
    assert_eq!(sword.permanents(0).filter(|&x| sword.is_token(x)).count(), 0);
}

/// "If it's a spell with mana value less than or equal to Ryan's power" (2): the half or face cast.
#[test]
fn ryan_sinclair_measures_the_half_or_face_that_is_cast() {
    type Offer = (&'static str, fn(ObjId) -> Action);
    let offer: [Offer; 2] = [(KNIGHT, Action::Cast), (HALVAR, |c| Action::CastModal(c, 1))];
    for (name, only) in offer {
        let mut g = multi(4);
        let ryan = put(&mut g, 0, "Ryan Sinclair");
        let card = library(&mut g, 0, name);
        attack(&mut g, ryan, 1);
        to_window(&mut g, vec![]);
        assert_offered(&g, &[only(card)]);
        act(&mut g, only(card));
        settle(&mut g);
        assert_eq!(zone(&g, card), Zone::Battlefield, "{name}");
        assert_eq!(tapped_lands(&g, 0), 0);
    }
}

/// "An amount of {E} equal to its mana value": the spell's own.
#[test]
fn amped_raptor_pays_the_energy_of_the_half_that_is_cast() {
    for (more, both) in [(0, false), (2, true)] {
        let mut g = multi(4);
        g.players[0].energy = more;
        let knight = library(&mut g, 0, KNIGHT);
        let raptor = hand(&mut g, 0, "Amped Raptor");
        act(&mut g, Action::Cast(raptor));
        to_window(&mut g, vec![]);
        assert_eq!(g.players[0].energy, 2 + more);
        if !both {
            assert_offered(&g, &[Action::Cast(knight)]);
            continue;
        }
        assert_offered(&g, &[Action::Cast(knight), Action::CastOmen(knight)]);
        act(&mut g, Action::CastOmen(knight));
        settle(&mut g);
        assert_eq!((g.players[0].energy, hand_len(&g, 0)), (1, 1));
    }
}

/// "Pay life equal to its mana value rather than paying its mana cost", for the half too.
#[test]
fn nashi_casts_an_adventure_for_its_own_mana_value_in_life() {
    let mut g = multi(4);
    let nashi = put(&mut g, 0, "Nashi, Moon Sage's Scion");
    let knight = library(&mut g, 2, KNIGHT);
    attack(&mut g, nashi, 1);
    main2(&mut g, 0);
    // Life for the creature (1), not for the instant (3).
    let mut poor = g.clone();
    poor.players[0].life = 2;
    use_way(&mut poor, knight);
    assert_offered(&poor, &[Action::Cast(knight)]);

    use_way(&mut g, knight);
    assert_offered(&g, &[Action::Cast(knight), Action::CastOmen(knight)]);
    let (before, cards) = (g.players[0].life, hand_len(&g, 0));
    act(&mut g, Action::CastOmen(knight));
    settle(&mut g);
    assert_eq!(g.players[0].life, before - 3 - 1);
    assert_eq!((hand_len(&g, 0), tapped_lands(&g, 0)), (cards + 1, 0));
}

/// "Noncreature spells": the instant only, and at instant speed on another player's turn.
#[test]
fn haldan_casts_the_noncreature_half_of_a_creature_card_at_its_timing() {
    let mut g = multi(4);
    put(&mut g, 0, "Haldan, Avid Arcanist");
    let pako = put(&mut g, 0, "Pako, Arcane Retriever");
    let knight = library(&mut g, 1, KNIGHT);
    let divination = library(&mut g, 2, "Divination");
    attack(&mut g, pako, 1);
    main2(&mut g, 0);
    let mut now = g.clone();
    use_way(&mut now, knight);
    assert_offered(&now, &[Action::CastOmen(knight)]);
    advance(&mut g, |g| g.active == 1 && g.pending == Pending::Priority(0));
    assert!(way(&g, divination).is_none(), "a sorcery");
    use_way(&mut g, knight);
    assert_offered(&g, &[Action::CastOmen(knight)]);
}

/// "An artifact or Human spell ... with mana value less than or equal to the number of quest counters".
#[test]
fn arcade_gannon_casts_an_artifact_back_within_his_quest_counters() {
    let mut g = multi(4);
    let gannon = put(&mut g, 0, "Arcade Gannon");
    let halvar = graveyard(&mut g, 0, HALVAR);
    g.objects[gannon.0 as usize].quest = 1;
    assert!(way(&g, halvar).is_none());
    g.objects[gannon.0 as usize].quest = 9;
    use_way(&mut g, halvar);
    assert_offered(&g, &[Action::CastModal(halvar, 1)]);
    act(&mut g, Action::CastModal(halvar, 1));
    settle(&mut g);
    assert_eq!(g.def_of(halvar).name, "Sword of the Realms");
    assert_eq!(tapped_lands(&g, 0), 2);
}

/// "For each nonland card type, a spell of that type": a creature card's Adventure is an instant spell.
#[test]
fn aminatous_augury_counts_the_type_of_the_half_that_is_cast() {
    let mut g = multi(4);
    let cards: Vec<ObjId> = [
        "Plains",
        "Plains",
        "Plains",
        "Plains",
        "Shock",
        "Grizzly Bears",
        KNIGHT,
        KNIGHT,
    ]
    .iter()
    .map(|n| library(&mut g, 0, n))
    .collect();
    let (shock, bears, knight, other) = (cards[4], cards[5], cards[6], cards[7]);
    let augury = hand(&mut g, 0, "Aminatou's Augury");
    act(&mut g, Action::Cast(augury));
    to_choice(&mut g);
    act(&mut g, Action::No);
    settle(&mut g);
    cast_way(&mut g, bears);
    use_way(&mut g, knight);
    assert_offered(&g, &[Action::CastOmen(knight)]);
    act(&mut g, Action::CastOmen(knight));
    settle(&mut g);
    assert!(way(&g, shock).is_none() && way(&g, other).is_none());
    assert_eq!(tapped_lands(&g, 0), 8, "only the Augury was paid for");
}

/// "A creature spell you cast from exile": not that card's Adventure.
#[test]
fn tlincalli_hunter_pays_only_for_the_creature() {
    let mut g = multi(4);
    let hunter = hand(&mut g, 0, "Tlincalli Hunter // Retrieve Prey");
    let knight = graveyard(&mut g, 0, KNIGHT);
    act(&mut g, Action::CastOmen(hunter));
    act(&mut g, Action::Target(Target::Object(knight)));
    settle(&mut g);
    assert!(can(&g, Action::Cast(knight)) && can(&g, Action::CastOmen(knight)));
    put(&mut g, 0, "Tlincalli Hunter // Retrieve Prey");
    use_way(&mut g, knight);
    assert_offered(&g, &[Action::Cast(knight)]);
}

// ----- After the review of 1efd3898 -----

/// "You may play lands and cast spells from among" cards: a modal card as whichever face fits.
#[test]
fn haldan_plays_the_land_back_of_a_creature_card() {
    let mut g = multi(4);
    put(&mut g, 0, "Haldan, Avid Arcanist");
    let pako = put(&mut g, 0, "Pako, Arcane Retriever");
    let mimic = library(&mut g, 1, "Glasspool Mimic // Glasspool Shore");
    attack(&mut g, pako, 1);
    main2(&mut g, 0);
    let mut full = g.clone();
    full.players[0].lands_played = 1;
    assert!(way(&full, mimic).is_none(), "no land play left");
    use_way(&mut g, mimic);
    assert_offered(&g, &[Action::PlayLand(mimic)]);
    act(&mut g, Action::PlayLand(mimic));
    settle(&mut g);
    assert_eq!((zone(&g, mimic), g.obj(mimic).controller), (Zone::Battlefield, 0));
    assert_eq!(g.def_of(mimic).name, "Glasspool Shore");
    assert_eq!((g.players[0].lands_played, g.pending), (1, Pending::Priority(0)));
}

const RECOVERY: &str = "Bala Ged Recovery // Bala Ged Sanctuary"; // {2}{G} sorcery; a land

/// "You may play one of those cards": the spell for life, or the land for nothing; then no other card.
#[test]
fn nashi_plays_either_face_of_a_modal_card() {
    let mut g = multi(4);
    let nashi = put(&mut g, 0, "Nashi, Moon Sage's Scion");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let recovery = library(&mut g, 2, RECOVERY);
    let other = library(&mut g, 1, "Grizzly Bears");
    attack(&mut g, nashi, 1);
    main2(&mut g, 0);
    let before = g.players[0].life;
    use_way(&mut g, recovery);
    assert_offered(&g, &[Action::Cast(recovery), Action::PlayLand(recovery)]);
    let mut spell = g.clone();
    act(&mut g, Action::PlayLand(recovery));
    settle(&mut g);
    assert_eq!(
        (zone(&g, recovery), g.obj(recovery).controller),
        (Zone::Battlefield, 0)
    );
    assert_eq!((g.def_of(recovery).types.land, g.players[0].life), (true, before));
    assert!(way(&g, other).is_none(), "one of those cards");

    act(&mut spell, Action::Cast(recovery));
    run(&mut spell, pick(vec![Target::Object(bears)]));
    assert_eq!(
        (zone(&spell, bears), spell.players[0].life),
        (Zone::Hand, before - 3)
    );
    assert_eq!(spell.players[0].lands_played, 0);
}

/// "You may play a land and cast a spell from among cards": the land back takes the land, not the spell.
#[test]
fn coram_plays_the_land_back_of_a_milled_card() {
    let (mut g, _, [recovery, forest, bolt, _]) =
        coram_mills([RECOVERY, "Forest", "Lightning Bolt", "Grizzly Bears"]);
    graveyard(&mut g, 0, "Grizzly Bears");
    let old = graveyard(&mut g, 0, "Glasspool Mimic // Glasspool Shore");
    assert!(way(&g, old).is_none(), "not milled this turn");
    let ways: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(*a, Action::CastFromGraveyardAs(x, _) if x == recovery))
        .collect();
    assert_eq!(ways.len(), 2, "as the land, as the spell: {ways:?}");
    let mut spell = g.clone();
    act(&mut spell, ways[1]);
    assert_offered(&spell, &[Action::Cast(recovery)]);
    act(&mut g, ways[0]);
    assert_offered(&g, &[Action::PlayLand(recovery)]);
    act(&mut g, Action::PlayLand(recovery));
    settle(&mut g);
    assert_eq!(zone(&g, recovery), Zone::Battlefield);
    g.extra_lands_this_turn[0] += 1;
    assert!(way(&g, forest).is_none(), "a land: one");
    assert!(way(&g, bolt).is_some(), "the spell is still to come");
}

#[test]
fn eye_of_duskmantle_plays_the_land_back_of_a_surveilled_card() {
    let mut g = multi(4);
    put(&mut g, 0, "Eye of Duskmantle");
    let old = graveyard(&mut g, 0, RECOVERY);
    library(&mut g, 0, "Grizzly Bears");
    let recovery = library(&mut g, 0, RECOVERY);
    surveil_two(&mut g);
    assert_eq!(zone(&g, recovery), Zone::Graveyard);
    assert!(way(&g, old).is_none());
    use_way(&mut g, recovery);
    assert!(can(&g, Action::PlayLand(recovery)));
    act(&mut g, Action::PlayLand(recovery));
    settle(&mut g);
    assert_eq!((zone(&g, recovery), g.players[0].life), (Zone::Battlefield, 40));
}

/// Whatever lets you cast it from exile: here the cards' own text.
#[test]
fn tlincalli_hunter_pays_for_a_card_castable_from_exile_by_itself() {
    let mut g = multi(4);
    let [squee, scourge, bears] = ["Squee, the Immortal", "Eternal Scourge", "Grizzly Bears"]
        .map(|n| g.add_card(0, cid(n), Zone::Exile));
    let theirs = g.add_card(1, cid("Eternal Scourge"), Zone::Exile);
    put(&mut g, 0, "Tlincalli Hunter // Retrieve Prey");
    assert!(way(&g, squee).is_some() && way(&g, scourge).is_some());
    assert!(way(&g, bears).is_none() && way(&g, theirs).is_none());
    cast_way(&mut g, squee);
    assert_eq!((zone(&g, squee), tapped_lands(&g, 0)), (Zone::Battlefield, 0));
    assert!(way(&g, scourge).is_none(), "once each turn");
}

/// "If you cast it from your hand": a Clone was cast from hand too.
#[test]
fn a_copy_of_amped_raptor_was_cast_from_hand() {
    let mut g = multi(4);
    let raptor = put(&mut g, 1, "Amped Raptor");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let image = hand(&mut g, 0, "Phantasmal Image");
    act(&mut g, Action::Cast(image));
    while !matches!(g.pending, Pending::FreeCast(_)) {
        let legal = g.legal_actions();
        let a = [Action::Pick(raptor), Action::Yes, Action::PassPriority];
        let a = a.into_iter().find(|a| legal.contains(a)).unwrap_or(legal[0]);
        act(&mut g, a);
        assert!(
            !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)),
            "no window"
        );
    }
    assert_eq!(g.players[0].energy, 2);
    assert_eq!(window(&g, 0), [bears]);
}

/// Escaped with Underworld Breach's escape: "this creature escapes with" its ability all the same.
#[test]
fn skyway_robber_escapes_with_underworld_breach() {
    let mut g = multi(4);
    put(&mut g, 0, "Underworld Breach");
    let robber = graveyard(&mut g, 0, "Skyway Robber");
    let others = ["Divination", "Grizzly Bears", "Forest"].map(|n| graveyard(&mut g, 0, n));
    assert!(way(&g, robber).is_none(), "its own escape needs five");
    act(&mut g, Action::CastFromGraveyard(robber));
    for c in others {
        act(&mut g, Action::Pick(c));
    }
    settle(&mut g);
    assert_eq!(zone(&g, robber), Zone::Battlefield);
    g.objects[robber.0 as usize].since_turn = 0;
    attack(&mut g, robber, 1);
    to_window(&mut g, vec![]);
    assert_eq!(window(&g, 0), [others[0]]);
}

/// "The number of quest counters on Arcade Gannon": on the one whose permission is used.
#[test]
fn each_arcade_gannon_counts_his_own_quest_counters_for_x() {
    let mut g = multi(4);
    put(&mut g, 0, "Sakashima of a Thousand Faces"); // no legend rule
    for quest in [1, 4] {
        let gannon = put(&mut g, 0, "Arcade Gannon");
        g.objects[gannon.0 as usize].quest = quest;
    }
    let ballista = graveyard(&mut g, 0, "Walking Ballista");
    let ways: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(*a, Action::CastFromGraveyardAs(x, _) if x == ballista))
        .collect();
    let most = |a: &Action| {
        let mut h = g.clone();
        act(&mut h, *a);
        let casts = h.legal_actions().into_iter();
        let xs = casts.filter_map(|a| match a {
            Action::CastX(c, x) if c == ballista => Some(x),
            _ => None,
        });
        xs.max()
    };
    assert_eq!(ways.iter().map(most).collect::<Vec<_>>(), [Some(0), Some(2)]);
}

const CLEARCUTTER: &str = "Cradle Clearcutter"; // {6}; prototype {2}{G}, 1/3

/// "Cast it normally or ... as a prototyped spell. In either case, you won't pay its mana cost."
#[test]
fn free_casts_offer_prototype() {
    let mut g = multi(4);
    put(&mut g, 0, "One with the Multiverse");
    let card = hand(&mut g, 0, CLEARCUTTER);
    use_way(&mut g, card);
    assert_offered(&g, &[Action::Cast(card), Action::CastAlternative(card)]);
    act(&mut g, Action::CastAlternative(card));
    settle(&mut g);
    assert_eq!((g.power(card), g.toughness(card)), (1, 3));
    assert_eq!(tapped_lands(&g, 0), 0);

    let mut g = multi(4);
    let card = hand(&mut g, 0, CLEARCUTTER);
    troi(&mut g);
    assert_offered(&g, &[Action::Cast(card), Action::CastAlternative(card)]);
    act(&mut g, Action::CastAlternative(card));
    settle(&mut g);
    assert_eq!((g.power(card), tapped_lands(&g, 0)), (1, 0));
}

/// From a library too, and its mana value is then the prototype's (3, not 6).
#[test]
fn amped_raptor_pays_the_energy_of_a_prototyped_spell() {
    let mut g = multi(4);
    g.players[0].energy = 1;
    let card = library(&mut g, 0, CLEARCUTTER);
    let raptor = hand(&mut g, 0, "Amped Raptor");
    act(&mut g, Action::Cast(raptor));
    to_window(&mut g, vec![]);
    assert_offered(&g, &[Action::CastAlternative(card)]);
    act(&mut g, Action::CastAlternative(card));
    settle(&mut g);
    assert_eq!((g.players[0].energy, g.power(card)), (0, 1));
}

/// "Look at that player's hand": all of it, for that seat only, whether or not any of it can be cast.
#[test]
fn silent_blade_oni_shows_the_whole_hand() {
    let mut g = multi(4);
    let oni = put(&mut g, 0, "Silent-Blade Oni");
    let forest = hand(&mut g, 2, "Forest");
    let counter = hand(&mut g, 2, "Counterspell"); // nothing to counter
    attack(&mut g, oni, 2);
    to_choice(&mut g);
    let shown = answers(&g, 0, W4zc2Why::LookAtHand(2));
    assert_eq!(shown, [Action::Pick(forest), Action::Pick(counter), Action::No]);
    act(&mut g, Action::Pick(counter));
    assert!(!matches!(g.pending, Pending::FreeCast(_)));
    main2(&mut g, 0);
    assert_eq!(hand_len(&g, 2), 2);
}

/// While they choose how to cast it, the seat that looked still knows the hand; nobody else does.
#[test]
fn the_hand_silent_blade_oni_shows_stays_known_to_that_seat() {
    let mut g = multi(4);
    let oni = put(&mut g, 0, "Silent-Blade Oni");
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    let counter = hand(&mut g, 2, "Counterspell");
    attack(&mut g, oni, 2);
    to_choice(&mut g);
    act(&mut g, Action::Pick(bolt));
    assert_eq!(window(&g, 0), [bolt]);
    let same = |viewer: usize| {
        (0..20u64)
            .filter(|&seed| {
                let mut h = g.clone();
                h.determinize(viewer, seed);
                h.obj(counter).def == g.obj(counter).def
            })
            .count()
    };
    assert_eq!(same(0), 20);
    assert!(same(1) < 20);
}
