//! Cards push 4, lane ones1: cards that each need one small piece of their own (bolt-core game/w4c_ones1.rs).
//! Helpers as in w4_c_bugs17.rs.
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

/// A seat that isn't next to seat 0: the only opponent, or seat 2 of four.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Seat `p` attacks seat `q` with `c` at its next declare attackers step.
fn attack(g: &mut Game, p: usize, q: usize, c: ObjId) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(p));
    let a = if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    };
    act(g, a);
    act(g, Action::FinishAttacks);
}

/// Attaches `aura` to `to`.
fn attach(g: &mut Game, aura: ObjId, to: ObjId) {
    g.objects[aura.0 as usize].attached_to = Some((to, g.obj(to).zcc));
}

/// Seat 0 activates `id`'s ability `k`, aiming at `at` if it asks, and everything resolves.
fn activate(g: &mut Game, id: ObjId, k: usize, at: Option<ObjId>) {
    act(g, Action::Activate(id, k));
    run(g, pick(at.map(Target::Object).into_iter().collect()));
}

/// Everything until the next turn begins, "until end of turn" effects included.
fn end_turn(g: &mut Game) {
    let turn = g.turn;
    advance(g, |g| g.turn > turn);
}

/// The cards or creatures offered as `Pick`s now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

/// Passes priority until a question comes up or the stack is empty.
fn to_question(g: &mut Game) {
    while matches!(g.pending, Pending::Priority(_)) && !(g.items.is_empty() && g.triggered.is_empty()) {
        act(g, Action::PassPriority);
    }
}

/// `advance`, but creatures that must attack do.
fn advance_forced(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 4000, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let want = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => l[0],
        };
        let a = if l.contains(&want) { want } else { l[0] };
        act(g, a);
    }
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Taps every land of `p` but `keep` of the ones named `name`.
fn keep_lands(g: &mut Game, p: usize, name: &str, keep: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut left = keep;
    for x in lands {
        if left > 0 && g.def_of(x).name == name {
            left -= 1;
        } else {
            g.objects[x.0 as usize].tapped = true;
        }
    }
}

#[test]
fn every_card_is_scripted() {
    for name in [
        "Murasa Rootgrazer",
        "Leadership Vacuum",
        "Gorgon Recluse",
        "Nightshade Assassin",
        "Ace's Baseball Bat",
        "Last Night Together",
        "Stitcher Geralf",
        "Barbflare Gremlin",
        "Sally Sparrow",
        "The War Games",
        "Everybody Lives!",
        "Molecule Man",
        "Expert-Level Safe",
        "Curie, Emergent Intelligence",
        "Elbrus, the Binding Blade",
        "Aradesh, the Founder",
    ] {
        supported(name);
    }
}

// ------------------------------------------------------------------------------ Murasa Rootgrazer

#[test]
fn rootgrazer_puts_a_basic_land_card_from_hand_onto_the_battlefield_untapped() {
    for n in [2, 4] {
        let mut g = multi(n);
        let grazer = put(&mut g, 0, "Murasa Rootgrazer");
        let forest = hand(&mut g, 0, "Forest");
        let dual = hand(&mut g, 0, "Stomping Ground");
        act(&mut g, Action::Activate(grazer, 0));
        to_question(&mut g);
        let offered = picks(&g);
        assert!(
            offered.contains(&forest) && !offered.contains(&dual),
            "basic only"
        );
        assert!(g.legal_actions().contains(&Action::No), "may");
        act(&mut g, Action::Pick(forest));
        settle(&mut g);
        assert_eq!(zone(&g, forest), Zone::Battlefield);
        assert!(!g.obj(forest).tapped && g.obj(forest).controller == 0);
        assert!(g.obj(grazer).tapped);
    }
}

#[test]
fn rootgrazer_may_put_nothing() {
    for n in [2, 4] {
        let mut g = multi(n);
        let grazer = put(&mut g, 0, "Murasa Rootgrazer");
        let forest = hand(&mut g, 0, "Forest");
        act(&mut g, Action::Activate(grazer, 0));
        run(&mut g, no_or_first);
        assert_eq!(zone(&g, forest), Zone::Hand);
    }
}

#[test]
fn rootgrazer_returns_your_own_basic_land() {
    for n in [2, 4] {
        let mut g = multi(n);
        let grazer = put(&mut g, 0, "Murasa Rootgrazer");
        let mine = put(&mut g, 0, "Swamp");
        let dual = put(&mut g, 0, "Stomping Ground");
        let theirs = put(&mut g, far(n), "Swamp");
        act(&mut g, Action::Activate(grazer, 1));
        let offered = object_targets(&g);
        assert!(offered.contains(&mine) && !offered.contains(&dual) && !offered.contains(&theirs));
        run(&mut g, pick(vec![obj(mine)]));
        assert_eq!(zone(&g, mine), Zone::Hand);
        assert!(g.players[0].hand.contains(&mine));
    }
}

// ------------------------------------------------------------------------------ Leadership Vacuum

#[test]
fn leadership_vacuum_sends_home_each_commander_that_player_controls() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let ours = g.commanders[0].expect("a commander");
        let theirs = g.commanders[q].expect("a commander");
        cast_with(&mut g, ours, first);
        let turn = 3 + q as u32;
        turn_of(&mut g, turn, q);
        cast_with(&mut g, theirs, first);
        let turn = 3 + n as u32;
        turn_of(&mut g, turn, 0);
        assert_eq!(
            (zone(&g, ours), zone(&g, theirs)),
            (Zone::Battlefield, Zone::Battlefield)
        );
        let bears = put(&mut g, q, "Grizzly Bears");
        g.objects[ours.0 as usize].controller = q; // seat `q` controls both
        let vacuum = hand(&mut g, 0, "Leadership Vacuum");
        let cards = g.players[0].hand.len();
        act(&mut g, Action::Cast(vacuum));
        for p in 0..n {
            assert!(
                g.legal_actions().contains(&Action::Target(Target::Player(p))),
                "any player"
            );
        }
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!((zone(&g, ours), zone(&g, theirs)), (Zone::Command, Zone::Command));
        assert_eq!((g.obj(ours).owner, g.obj(theirs).owner), (0, q));
        assert_eq!(zone(&g, bears), Zone::Battlefield, "not a commander");
        assert_eq!(g.players[0].hand.len(), cards, "the spell for the card drawn");
    }
}

#[test]
fn leadership_vacuum_leaves_other_players_commanders() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ours = g.commanders[0].expect("a commander");
        cast_with(&mut g, ours, first);
        let vacuum = hand(&mut g, 0, "Leadership Vacuum");
        cast_with(&mut g, vacuum, pick(vec![Target::Player(far(n))]));
        assert_eq!(zone(&g, ours), Zone::Battlefield);
    }
}

// --------------------------------------------------------------------------------- Gorgon Recluse

fn block(g: &mut Game, blocker: ObjId, attacker: ObjId) {
    act(g, Action::Block { blocker, attacker });
}

#[test]
fn gorgon_recluse_destroys_each_nonblack_blocker_at_end_of_combat() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let gorgon = put(&mut g, 0, "Gorgon Recluse");
        let ancients = put(&mut g, q, "Indomitable Ancients"); // 2/10, white
        let elf = put(&mut g, q, "Elvish Warrior"); // 2/3, green
        attack(&mut g, 0, q, gorgon);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        block(&mut g, ancients, gorgon);
        block(&mut g, elf, gorgon);
        act(&mut g, Action::FinishBlocks);
        assert_eq!(g.items.len(), 2, "one trigger for each of them");
        advance(&mut g, |g| g.step == Step::CombatDamage);
        assert_eq!(zone(&g, gorgon), Zone::Graveyard, "4 damage");
        assert_eq!(
            zone(&g, ancients),
            Zone::Battlefield,
            "not before the end of combat"
        );
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(zone(&g, ancients), Zone::Graveyard);
        assert_eq!(zone(&g, elf), Zone::Graveyard);
    }
}

#[test]
fn gorgon_recluse_spares_a_black_blocker() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let gorgon = put(&mut g, 0, "Gorgon Recluse");
        let vampire = put(&mut g, q, "Highborn Vampire"); // 4/3, black
        attack(&mut g, 0, q, gorgon);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        block(&mut g, vampire, gorgon);
        act(&mut g, Action::FinishBlocks);
        assert!(g.items.is_empty());
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(zone(&g, vampire), Zone::Battlefield);
    }
}

#[test]
fn gorgon_recluse_destroys_what_it_blocks() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let gorgon = put(&mut g, 0, "Gorgon Recluse");
        let ancients = put(&mut g, q, "Indomitable Ancients");
        turn_of(&mut g, 3 + q as u32, q);
        attack(&mut g, q, 0, ancients);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        block(&mut g, gorgon, ancients);
        act(&mut g, Action::FinishBlocks);
        assert_eq!(g.items.len(), 1);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(zone(&g, ancients), Zone::Graveyard);
        assert_eq!(zone(&g, gorgon), Zone::Battlefield, "2 damage on 4 toughness");
    }
}

/// Discards `card` to a Bitter Triumph aimed at a creature of `q`; stops at the madness window.
fn discard_to_bitter_triumph(g: &mut Game, card: ObjId, q: usize) {
    let bears = put(g, q, "Grizzly Bears");
    let triumph = hand(g, 0, "Bitter Triumph");
    act(g, Action::CastWith(triumph, card));
    act(g, Action::Target(obj(bears)));
    while !g.items.is_empty() && !matches!(g.pending, Pending::FreeCast(_)) {
        act(g, Action::PassPriority);
    }
}

#[test]
fn both_madness_creatures_are_cast_for_their_madness_costs() {
    // {B}{B} and {1}{B}: with Bitter Triumph's {1}{B}, four Swamps are enough.
    for name in ["Gorgon Recluse", "Nightshade Assassin"] {
        for n in [2, 4] {
            let mut g = multi(n);
            keep_lands(&mut g, 0, "Swamp", 4);
            let card = hand(&mut g, 0, name);
            discard_to_bitter_triumph(&mut g, card, far(n));
            assert_eq!(zone(&g, card), Zone::Exile, "{name}");
            act(&mut g, Action::CastAlternative(card));
            settle(&mut g);
            assert_eq!(zone(&g, card), Zone::Battlefield, "{name}");
            assert_eq!(untapped_lands(&g, 0), 0, "{name}");
        }
    }
}

// ---------------------------------------------------------------------------- Nightshade Assassin

#[test]
fn nightshade_assassin_gives_minus_one_for_each_black_card_revealed() {
    for n in [2, 4] {
        for shown in 0..=2usize {
            let q = far(n);
            let mut g = multi(n);
            let ancients = put(&mut g, q, "Indomitable Ancients"); // 2/10
            let black = [
                hand(&mut g, 0, "Highborn Vampire"),
                hand(&mut g, 0, "Gorgon Recluse"),
            ];
            let bears = hand(&mut g, 0, "Grizzly Bears");
            let assassin = hand(&mut g, 0, "Nightshade Assassin");
            act(&mut g, Action::Cast(assassin));
            let mut left = black[..shown].to_vec();
            run(&mut g, |g| {
                let l = g.legal_actions();
                if l.contains(&Action::Target(obj(ancients))) {
                    return Action::Target(obj(ancients));
                }
                assert!(!picks(g).contains(&bears), "not black");
                match left.pop() {
                    Some(c) => Action::Pick(c),
                    None => Action::No,
                }
            });
            let x = shown as i32;
            assert_eq!((g.power(ancients), g.toughness(ancients)), (2 - x, 10 - x));
            assert!(black.iter().all(|&c| zone(&g, c) == Zone::Hand), "only revealed");
            end_turn(&mut g);
            assert_eq!((g.power(ancients), g.toughness(ancients)), (2, 10));
        }
    }
}

// ----------------------------------------------------------------------------- Ace's Baseball Bat

#[test]
fn ace_s_baseball_bat_equips_a_legendary_creature_for_one() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bat = put(&mut g, 0, "Ace's Baseball Bat");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let sally = put(&mut g, 0, "Sally Sparrow");
        let lands = untapped_lands(&g, 0);
        act(&mut g, Action::Activate(bat, 0));
        assert_eq!(object_targets(&g), vec![sally], "legendary only");
        run(&mut g, pick(vec![obj(sally)]));
        assert_eq!((g.power(sally), g.toughness(sally)), (5, 3));
        assert_eq!(untapped_lands(&g, 0), lands - 1);
        activate(&mut g, bat, 1, Some(bears));
        assert_eq!((g.power(sally), g.power(bears)), (2, 5));
        assert_eq!(untapped_lands(&g, 0), lands - 4);
    }
}

#[test]
fn the_bat_s_bearer_has_first_strike_while_attacking_and_a_dalek_must_block_it() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bat = put(&mut g, 0, "Ace's Baseball Bat");
        let ancients = put(&mut g, 0, "Indomitable Ancients");
        attach(&mut g, bat, ancients);
        let daleks = [put(&mut g, q, "Dalek Squadron"), put(&mut g, q, "Dalek Squadron")];
        let bears = put(&mut g, q, "Grizzly Bears");
        assert!(!g.keywords(ancients).has(Keywords::FIRST_STRIKE), "not attacking");
        attack(&mut g, 0, q, ancients);
        assert!(g.keywords(ancients).has(Keywords::FIRST_STRIKE));
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        assert!(!g.legal_actions().contains(&Action::FinishBlocks), "a Dalek must");
        block(&mut g, bears, ancients);
        assert!(
            !g.legal_actions().contains(&Action::FinishBlocks),
            "the Bears aren't one"
        );
        block(&mut g, daleks[1], ancients);
        assert!(
            g.legal_actions().contains(&Action::FinishBlocks),
            "one Dalek is enough"
        );
        act(&mut g, Action::FinishBlocks);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(zone(&g, daleks[0]), Zone::Battlefield);
        assert!(!g.keywords(ancients).has(Keywords::FIRST_STRIKE));
    }
}

#[test]
fn the_bat_asks_nothing_of_other_creatures_or_of_a_dalek_that_can_t_block() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bat = put(&mut g, 0, "Ace's Baseball Bat");
        let ancients = put(&mut g, 0, "Indomitable Ancients");
        attach(&mut g, bat, ancients);
        put(&mut g, q, "Grizzly Bears");
        let dalek = put(&mut g, q, "Dalek Squadron");
        g.objects[dalek.0 as usize].tapped = true;
        attack(&mut g, 0, q, ancients);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        assert!(g.legal_actions().contains(&Action::FinishBlocks));
    }
}

#[test]
fn a_dalek_without_the_bat_needn_t_block() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        put(&mut g, 0, "Ace's Baseball Bat"); // not attached
        let ancients = put(&mut g, 0, "Indomitable Ancients");
        put(&mut g, q, "Dalek Squadron");
        attack(&mut g, 0, q, ancients);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        assert!(g.legal_actions().contains(&Action::FinishBlocks));
    }
}

// ---------------------------------------------------------------------------- Last Night Together

fn cast_last_night(g: &mut Game, a: ObjId, b: ObjId) {
    let s = hand(g, 0, "Last Night Together");
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(a)));
    assert!(!object_targets(g).contains(&a), "two different creatures");
    act(g, Action::Target(obj(b)));
    settle(g);
}

/// The creatures that may be declared as attackers now.
fn can_attack(g: &Game) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Attack(x) | Action::AttackPlayer(x, _) => Some(x),
            _ => None,
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

/// The main phases and declare attackers steps (with who can attack) of the rest of the turn.
fn rest_of_turn(g: &mut Game) -> Vec<(Step, Vec<ObjId>)> {
    let turn = g.turn;
    let mut seen = Vec::new();
    let mut last = g.step;
    while g.turn == turn {
        if g.step != last {
            last = g.step;
            if g.step == Step::Main2 {
                seen.push((Step::Main2, Vec::new()));
            }
            if g.pending == Pending::DeclareAttackers(0) {
                seen.push((Step::DeclareAttackers, can_attack(g)));
            }
        }
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    seen
}

#[test]
fn last_night_together_adds_a_combat_for_the_chosen_two() {
    for n in [2, 4] {
        let mut g = multi(n);
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Elvish Warrior");
        let c = put(&mut g, 0, "Indomitable Ancients");
        g.objects[a.0 as usize].tapped = true;
        g.objects[b.0 as usize].since_turn = g.turn; // summoning sick
        cast_last_night(&mut g, a, b);
        assert!(!g.obj(a).tapped);
        assert_eq!((g.power(a), g.power(b), g.power(c)), (4, 4, 2));
        for x in [a, b] {
            for k in [Keywords::VIGILANCE, Keywords::INDESTRUCTIBLE, Keywords::HASTE] {
                assert!(g.keywords(x).has(k));
            }
        }
        assert_eq!(
            rest_of_turn(&mut g),
            vec![
                (Step::DeclareAttackers, vec![a, b]),
                (Step::DeclareAttackers, vec![a, b, c]),
                (Step::Main2, vec![]),
            ],
            "no main phase after the additional combat"
        );
        assert!(!g.keywords(a).has(Keywords::HASTE), "until end of turn");
    }
}

#[test]
fn last_night_together_in_the_second_main_phase() {
    for n in [2, 4] {
        let mut g = multi(n);
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Elvish Warrior");
        put(&mut g, 0, "Indomitable Ancients");
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.pending == Pending::Priority(0)
        });
        cast_last_night(&mut g, a, b);
        assert_eq!(rest_of_turn(&mut g), vec![(Step::DeclareAttackers, vec![a, b])]);
    }
}

#[test]
fn two_last_nights_add_two_combats_the_latest_first() {
    for n in [2, 4] {
        let mut g = game_with(n, 7);
        g.multi_combat = n > 2;
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Elvish Warrior");
        let c = put(&mut g, 0, "Indomitable Ancients");
        cast_last_night(&mut g, a, b);
        cast_last_night(&mut g, b, c);
        assert_eq!(
            rest_of_turn(&mut g),
            vec![
                (Step::DeclareAttackers, vec![b, c]),
                (Step::DeclareAttackers, vec![a, b]),
                (Step::DeclareAttackers, vec![a, b, c]),
                (Step::Main2, vec![]),
            ]
        );
    }
}

#[test]
fn last_night_together_after_aggravated_assault() {
    // CR 500.8: the most recently created phase occurs first; the Assault's combat and main phase
    // follow, then the turn's own combat.
    for n in [2, 4] {
        let mut g = game_with(n, 7);
        g.multi_combat = n > 2;
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Elvish Warrior");
        let c = put(&mut g, 0, "Indomitable Ancients");
        let assault = put(&mut g, 0, "Aggravated Assault");
        activate(&mut g, assault, 0, None);
        cast_last_night(&mut g, a, b);
        assert_eq!(
            rest_of_turn(&mut g),
            vec![
                (Step::DeclareAttackers, vec![a, b]),
                (Step::DeclareAttackers, vec![a, b, c]),
                (Step::Main2, vec![]),
                (Step::DeclareAttackers, vec![a, b, c]),
                (Step::Main2, vec![]),
            ]
        );
    }
}

// -------------------------------------------------------------------------------- Stitcher Geralf

#[test]
fn stitcher_geralf_makes_a_zombie_of_the_total_power_exiled() {
    for n in [2, 4] {
        for take in 0..=2usize {
            let q = far(n);
            let mut g = multi(n);
            let geralf = put(&mut g, 0, "Stitcher Geralf");
            let library = |g: &mut Game, p: usize, name: &str| g.add_card(p, cid(name), Zone::Library);
            let vampire = library(&mut g, 0, "Highborn Vampire"); // 4/3
            let bears = library(&mut g, q, "Grizzly Bears"); // 2/2
            let elf = library(&mut g, q, "Elvish Warrior"); // 2/3
            let old = graveyard(&mut g, q, "Indomitable Ancients"); // there already
            let before: Vec<usize> = (0..n).map(|p| g.players[p].library.len()).collect();
            act(&mut g, Action::Activate(geralf, 0));
            to_question(&mut g);
            for p in 0..n {
                assert_eq!(g.players[p].library.len(), before[p] - 3);
            }
            let offered = picks(&g);
            assert_eq!(offered.len(), 3);
            assert!(!offered.contains(&old), "not put there this way");
            let mut left = [bears, vampire][..take].to_vec();
            run(&mut g, |_| match left.pop() {
                Some(c) => Action::Pick(c),
                None => Action::No,
            });
            let zombie = tokens(&g, 0, "Zombie");
            let x = [0, 2, 6][take];
            if x == 0 {
                assert!(zombie.is_empty(), "a 0/0");
            } else {
                assert_eq!(zombie.len(), 1);
                assert_eq!((g.power(zombie[0]), g.toughness(zombie[0])), (x, x));
                assert_eq!(g.colors_of(zombie[0]), [false, true, false, false, false]);
            }
            let exiled = [bears, vampire]
                .iter()
                .filter(|&&c| zone(&g, c) == Zone::Exile)
                .count();
            assert_eq!(exiled, take);
            assert_eq!(zone(&g, elf), Zone::Graveyard);
        }
    }
}

// ------------------------------------------------------------------------------ Barbflare Gremlin

#[test]
fn barbflare_gremlin_s_lands_make_two_and_burn_while_it_s_tapped() {
    for n in [2, 4] {
        for tapped in [false, true] {
            let mut g = multi(n);
            let gremlin = put(&mut g, far(n), "Barbflare Gremlin"); // an opponent's: any player's land
            g.objects[gremlin.0 as usize].tapped = tapped;
            keep_lands(&mut g, 0, "Forest", 1);
            let bears = hand(&mut g, 0, "Grizzly Bears"); // {1}{G}
            assert_eq!(g.legal_actions().contains(&Action::Cast(bears)), tapped);
            if tapped {
                cast_with(&mut g, bears, first);
                assert_eq!(zone(&g, bears), Zone::Battlefield);
                assert_eq!(g.players[0].life, 39, "1 damage from the land");
            }
        }
    }
}

#[test]
fn barbflare_gremlin_burns_each_player_for_their_own_lands() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let gremlin = put(&mut g, 0, "Barbflare Gremlin");
        turn_of(&mut g, 3 + q as u32, q);
        g.objects[gremlin.0 as usize].tapped = true;
        let ring = put(&mut g, q, "Sol Ring");
        g.manual_mana[q] = true;
        let forest = g
            .permanents(q)
            .find(|&x| g.def_of(x).name == "Forest")
            .expect("a Forest");
        act(&mut g, Action::TapForMana(forest, 4));
        assert_eq!(g.players[q].pool.len(), 2);
        let mut want = vec![40; n];
        want[q] = 39;
        assert_eq!(life(&g), want);
        assert!(g.items.is_empty(), "a mana ability doesn't use the stack");
        act(&mut g, Action::TapForMana(ring, 5));
        assert_eq!(g.players[q].pool.len(), 4, "not a land");
        assert_eq!(life(&g), want);
    }
}

// ---------------------------------------------------------------------------------- Sally Sparrow

#[test]
fn sally_sparrow_gives_your_creature_spells_flash() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let sorcery = hand(&mut g, 0, "Last Night Together");
        let theirs = hand(&mut g, q, "Grizzly Bears");
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.pending == Pending::Priority(0)
        });
        put(&mut g, 0, "Elvish Warrior");
        put(&mut g, 0, "Elvish Warrior");
        let at_end = |g: &mut Game| {
            advance(g, |g| g.step == Step::End && g.pending == Pending::Priority(0));
            g.legal_actions()
        };
        assert!(!at_end(&mut g).contains(&Action::Cast(bears)));
        put(&mut g, 0, "Sally Sparrow");
        let l = g.legal_actions();
        assert!(l.contains(&Action::Cast(bears)));
        assert!(!l.contains(&Action::Cast(sorcery)), "creature spells only");
        advance(&mut g, |g| g.pending == Pending::Priority(q));
        assert!(!g.legal_actions().contains(&Action::Cast(theirs)), "yours only");
    }
}

#[test]
fn sally_sparrow_investigates_once_each_turn_as_others_leave() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let sally = put(&mut g, 0, "Sally Sparrow");
        let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        let theirs = put(&mut g, q, "Grizzly Bears");
        let unsummon = |g: &mut Game, x: ObjId| {
            let s = hand(g, 0, "Unsummon");
            cast_with(g, s, pick(vec![obj(x)]));
            assert_eq!(zone(g, x), Zone::Hand);
        };
        unsummon(&mut g, theirs);
        assert_eq!(tokens(&g, 0, "Clue").len(), 0, "not yours");
        unsummon(&mut g, bears[0]);
        assert_eq!(tokens(&g, 0, "Clue").len(), 1);
        unsummon(&mut g, bears[1]);
        assert_eq!(tokens(&g, 0, "Clue").len(), 1, "once each turn");
        turn_of(&mut g, 3 + n as u32, 0);
        unsummon(&mut g, bears[2]);
        assert_eq!(tokens(&g, 0, "Clue").len(), 2, "a new turn");
        turn_of(&mut g, 3 + 2 * n as u32, 0);
        unsummon(&mut g, sally);
        assert_eq!(tokens(&g, 0, "Clue").len(), 2, "other creatures");
    }
}

// ---------------------------------------------------------------------------------- The War Games

/// Seat 0's War Games just resolved its first chapter.
fn war_games(n: usize) -> (Game, ObjId) {
    let mut g = multi(n);
    let saga = hand(&mut g, 0, "The War Games");
    cast_with(&mut g, saga, first);
    (g, saga)
}

#[test]
fn the_war_games_gives_each_player_three_tapped_goaded_warriors() {
    for n in [2, 4] {
        let q = far(n);
        let (mut g, saga) = war_games(n);
        for p in 0..n {
            let made = tokens(&g, p, "Warrior");
            assert_eq!(made.len(), 3, "seat {p}");
            for x in made {
                assert!(g.obj(x).tapped && g.is_goaded(x));
                assert_eq!((g.power(x), g.toughness(x)), (1, 1));
                assert_eq!(g.colors_of(x), [true, false, false, false, false]);
            }
        }
        advance_forced(&mut g, |g| g.pending == Pending::DeclareAttackers(q));
        let l = g.legal_actions();
        assert!(!l.contains(&Action::FinishAttacks), "they attack if able");
        let w = tokens(&g, q, "Warrior")[0];
        if n > 2 {
            assert!(!l.contains(&Action::AttackPlayer(w, 0)), "someone else");
            assert!(l.contains(&Action::AttackPlayer(w, 1)) && l.contains(&Action::AttackPlayer(w, 3)));
        }
        // Without the Saga they aren't goaded any more.
        let disenchant = hand(&mut g, 0, "Disenchant");
        advance_forced(&mut g, |g| g.active == 0 && g.pending == Pending::Priority(0));
        cast_with(&mut g, disenchant, pick(vec![obj(saga)]));
        assert_eq!(zone(&g, saga), Zone::Graveyard);
        for p in 0..n {
            assert!(tokens(&g, p, "Warrior").iter().all(|&x| !g.is_goaded(x)));
        }
    }
}

#[test]
fn the_war_games_counters_and_its_end() {
    for n in [2, 4] {
        for exile in [true, false] {
            let (mut g, saga) = war_games(n);
            let elf = put(&mut g, far(n), "Elvish Warrior");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let ours = put(&mut g, 0, "Grizzly Bears");
            // Out of combat, so all of them are still there.
            for p in 0..n {
                for x in tokens(&g, p, "Warrior") {
                    g.objects[x.0 as usize].skip_untap = true;
                }
            }
            let next = 3 + n as u32;
            advance_forced(&mut g, |g| {
                g.turn == next
                    && g.step == Step::Main1
                    && g.items.is_empty()
                    && g.pending == Pending::Priority(0)
            });
            assert_eq!(g.obj(saga).lore, 2);
            assert_eq!(
                (g.power(elf), g.toughness(elf)),
                (3, 4),
                "every Warrior, a card too"
            );
            assert_eq!(g.power(bears), 2);
            for p in 0..n {
                assert!(tokens(&g, p, "Warrior").iter().all(|&x| g.power(x) == 2));
            }
            g.objects[saga.0 as usize].lore = 3;
            let last = 3 + 2 * n as u32;
            advance_forced(&mut g, |g| {
                g.turn == last && matches!(g.pending, Pending::Decide(0)) && !picks(g).is_empty()
            });
            assert!(picks(&g).contains(&bears) && !picks(&g).contains(&elf));
            let own = tokens(&g, 0, "Warrior");
            assert!(own.iter().all(|x| !picks(&g).contains(x)), "nontoken");
            act(&mut g, if exile { Action::Pick(bears) } else { Action::No });
            settle(&mut g);
            let gone = if exile { Zone::Exile } else { Zone::Battlefield };
            assert_eq!((zone(&g, bears), zone(&g, elf)), (gone, gone));
            let left: usize = (0..n).map(|p| tokens(&g, p, "Warrior").len()).sum();
            assert_eq!(left == 0, exile);
            assert_eq!(zone(&g, ours), Zone::Battlefield);
            assert_eq!(zone(&g, saga), Zone::Graveyard, "after its last chapter");
        }
    }
}

// -------------------------------------------------------- Last Night Together and Moraug together

/// CR 500.8: two additional combats with no main phase after them, the most recently created first.
#[test]
fn last_night_together_and_moraug_add_one_combat_each() {
    for n in [2, 4] {
        for moraug_first in [true, false] {
            let mut g = game_with(n, 7);
            g.multi_combat = n > 2;
            let moraug = put(&mut g, 0, "Moraug, Fury of Akoum");
            let a = put(&mut g, 0, "Grizzly Bears");
            let b = put(&mut g, 0, "Elvish Warrior");
            let forest = hand(&mut g, 0, "Forest");
            if moraug_first {
                act(&mut g, Action::PlayLand(forest));
                settle(&mut g);
            }
            cast_last_night(&mut g, a, b);
            if !moraug_first {
                act(&mut g, Action::PlayLand(forest));
                settle(&mut g);
            }
            let two = (Step::DeclareAttackers, vec![a, b]);
            let all = (Step::DeclareAttackers, vec![moraug, a, b]);
            let mut want = if moraug_first {
                vec![two, all.clone()]
            } else {
                vec![all.clone(), two]
            };
            want.extend([all, (Step::Main2, vec![])]);
            assert_eq!(rest_of_turn(&mut g), want, "Moraug first {moraug_first}");
        }
    }
}

// ------------------------------------------------------------------------------ Everybody Lives!

fn everybody_lives(g: &mut Game) {
    let c = hand(g, 0, "Everybody Lives!");
    cast_with(g, c, first);
}

/// CR 119.8: "If an effect says that a player can't lose life, [...] a cost that involves having that
/// player pay life can't be paid."
#[test]
fn everybody_lives_stops_life_loss_and_life_payments_for_the_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let wraith = hand(&mut g, 0, "Street Wraith"); // cycling: pay 2 life
        let whisper = hand(&mut g, 0, "Night's Whisper");
        let gary = hand(&mut g, 0, "Gray Merchant of Asphodel");
        for q in 1..n {
            g.players[q].life = 1;
        }
        assert!(g.legal_actions().contains(&Action::Activate(wraith, 0)));
        everybody_lives(&mut g);
        assert!(!g.legal_actions().contains(&Action::Activate(wraith, 0)));
        let cards = g.players[0].hand.len();
        cast_with(&mut g, whisper, first);
        assert_eq!(g.players[0].hand.len(), cards - 1 + 2, "drawn all the same");
        cast_with(&mut g, gary, first);
        let mut want = vec![1; n];
        want[0] = 40;
        assert_eq!(life(&g), want, "none lost, so none gained");
        // Only this turn.
        end_turn(&mut g);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Activate(wraith, 0));
        assert_eq!(g.players[0].life, 38);
    }
}

#[test]
fn everybody_lives_gives_every_creature_and_player_hexproof() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Elvish Warrior");
        let bolt = hand(&mut g, q, "Lightning Bolt");
        everybody_lives(&mut g);
        for x in [mine, theirs] {
            assert!(g.keywords(x).has(Keywords::HEXPROOF) && g.keywords(x).has(Keywords::INDESTRUCTIBLE));
        }
        while g.pending != Pending::Priority(q) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Cast(bolt));
        let l = g.legal_actions();
        for p in 0..n {
            assert_eq!(l.contains(&Action::Target(Target::Player(p))), p == q, "seat {p}");
        }
        assert_eq!(object_targets(&g), vec![theirs], "your own, only");
        act(&mut g, Action::Target(obj(theirs)));
        run(&mut g, first);
        assert_eq!(zone(&g, theirs), Zone::Battlefield, "indestructible");
        end_turn(&mut g);
        assert!(!g.keywords(mine).has(Keywords::HEXPROOF));
    }
}

/// CR 704.5b: "If a player attempted to draw a card from a library with no cards in it since the last
/// time state-based actions were checked, that player loses the game."
#[test]
fn nobody_loses_or_wins_the_game_that_turn() {
    for n in [2, 4] {
        // A draw from an empty library: never punished later.
        let mut g = multi(n);
        g.players[0].library.clear();
        let whisper = hand(&mut g, 0, "Night's Whisper");
        everybody_lives(&mut g);
        cast_with(&mut g, whisper, first);
        turn_of(&mut g, 4, 1);
        assert!(!g.players[0].lost && !g.is_over());
        // Ten poison counters are still there once the turn ends.
        let q = far(n);
        let mut g = multi(n);
        everybody_lives(&mut g);
        g.players[q].poison = 10;
        advance(&mut g, |g| g.step == Step::End);
        assert!(!g.players[q].lost && !g.is_over());
        advance(&mut g, |g| g.is_over() || g.turn > 3 && g.step != Step::Untap);
        assert!(g.players[q].lost);
        // "Players can't ... win the game": Thassa's Oracle with an empty library.
        let mut g = multi(n);
        g.players[0].library.clear();
        let oracle = hand(&mut g, 0, "Thassa's Oracle");
        everybody_lives(&mut g);
        cast_with(&mut g, oracle, first);
        assert!(!g.is_over() && (0..n).all(|p| !g.players[p].lost));
    }
}

// ---------------------------------------------------------------------------------- Molecule Man

/// `name` on top of seat 0's library.
fn on_top(g: &mut Game, name: &str) -> ObjId {
    let c = g.add_card(0, cid(name), Zone::Library);
    g.players[0].library.retain(|&x| x != c);
    g.players[0].library.push(c);
    c
}

fn reveal_asked(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::LpNsMiracleReveal { .. }))
}

/// Seat 0 with Molecule Man, in its next turn's draw step, asked about `name`, the card it drew.
fn molecule_draws(n: usize, name: &str) -> (Game, ObjId) {
    let mut g = multi(n);
    put(&mut g, 0, "Molecule Man");
    let c = on_top(&mut g, name);
    advance(&mut g, reveal_asked);
    assert_eq!((g.turn, g.step), (3 + n as u32, Step::Draw));
    assert_eq!(g.pending, Pending::Decide(0));
    (g, c)
}

/// Passes until the revealed card may be cast.
fn to_window(g: &mut Game) {
    while matches!(g.pending, Pending::Priority(_)) {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::FreeCast(0));
}

#[test]
fn molecule_man_casts_the_first_card_drawn_for_nothing() {
    for n in [2, 4] {
        for cast_it in [true, false] {
            let (mut g, maw) = molecule_draws(n, "Colossal Dreadmaw");
            act(&mut g, Action::Yes);
            to_window(&mut g);
            let lands = untapped_lands(&g, 0);
            assert!(g.legal_actions().contains(&Action::Cast(maw)));
            if cast_it {
                act(&mut g, Action::Cast(maw));
                settle(&mut g);
                assert_eq!(zone(&g, maw), Zone::Battlefield, "a creature in the draw step");
            } else {
                act(&mut g, Action::PassPriority);
                assert_eq!(zone(&g, maw), Zone::Hand);
                assert!(!g.legal_actions().contains(&Action::Cast(maw)), "only then");
            }
            assert_eq!(untapped_lands(&g, 0), lands);
        }
        // Not revealed: it stays in hand.
        let (mut g, maw) = molecule_draws(n, "Colossal Dreadmaw");
        act(&mut g, Action::No);
        assert!(g.items.is_empty() && zone(&g, maw) == Zone::Hand);
    }
}

#[test]
fn molecule_man_gives_no_miracle_to_lands_or_later_draws() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Molecule Man");
        let whisper = hand(&mut g, 0, "Night's Whisper");
        on_top(&mut g, "Grizzly Bears");
        on_top(&mut g, "Grizzly Bears");
        on_top(&mut g, "Forest");
        advance(&mut g, |g| {
            assert!(!reveal_asked(g), "a land");
            (g.turn, g.step) == (3 + n as u32, Step::Main1) && g.pending == Pending::Priority(0)
        });
        act(&mut g, Action::Cast(whisper));
        run(&mut g, |g| {
            assert!(!reveal_asked(g), "not the first card drawn this turn");
            first(g)
        });
    }
}

/// The cost is {0} and any increases: Thalia's {1} for a noncreature spell.
#[test]
fn a_tax_is_added_to_miracle_zero() {
    for n in [2, 4] {
        let (mut g, bolt) = molecule_draws(n, "Lightning Bolt");
        put(&mut g, 1, "Thalia, Guardian of Thraben");
        act(&mut g, Action::Yes);
        to_window(&mut g);
        let lands = untapped_lands(&g, 0);
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(far(n))));
        settle(&mut g);
        assert_eq!(untapped_lands(&g, 0), lands - 1);
        assert_eq!(g.players[far(n)].life, 37);
    }
}

/// Entreat the Angels has miracle {X}{W}{W} of its own: the player may reveal it for either.
#[test]
fn a_card_with_its_own_miracle_may_be_revealed_for_either_cost() {
    for n in [2, 4] {
        for own in [true, false] {
            let (mut g, entreat) = molecule_draws(n, "Entreat the Angels");
            act(&mut g, if own { Action::Yes } else { Action::No });
            assert!(reveal_asked(&g), "then the other one");
            act(&mut g, if own { Action::No } else { Action::Yes });
            to_window(&mut g);
            let l = g.legal_actions();
            assert_eq!(l.contains(&Action::Cast(entreat)), !own);
            assert_eq!(l.contains(&Action::CastAlternative(entreat)), own);
            if !own {
                act(&mut g, Action::Cast(entreat));
                settle(&mut g);
                assert!(tokens(&g, 0, "Angel").is_empty(), "X is 0 (CR 107.3b)");
            }
        }
    }
}

// ------------------------------------------------------------------------------ Expert-Level Safe

#[test]
fn expert_level_safe_opens_on_a_match_and_takes_a_card_otherwise() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let top: Vec<ObjId> = ["Grizzly Bears", "Sol Ring", "Murder"]
            .iter()
            .map(|name| on_top(&mut g, name))
            .collect();
        let safe = hand(&mut g, 0, "Expert-Level Safe");
        cast_with(&mut g, safe, first);
        assert_eq!(zone(&g, top[0]), Zone::Library);
        for &c in &top[1..] {
            assert!(zone(&g, c) == Zone::Exile && g.exiled_face_down(c));
        }
        for (mine, theirs) in [(1, 3), (2, 2)] {
            g.objects[safe.0 as usize].tapped = false;
            act(&mut g, Action::Activate(safe, 0));
            let mut chosen = Vec::new();
            run(&mut g, |g| {
                let l = g.legal_actions();
                let at = Action::Target(Target::Player(q));
                if l.contains(&at) {
                    return at;
                }
                assert_eq!(l, (1..=3).map(Action::Amount).collect::<Vec<_>>());
                let Pending::Decide(p) = g.pending else {
                    unreachable!()
                };
                chosen.push(p);
                if p == 0 {
                    return Action::Amount(mine);
                }
                let vote = g.mpmd.vote.as_ref().expect("still secret");
                assert_eq!(vote.waiting(), vec![q]);
                Action::Amount(theirs)
            });
            assert_eq!(chosen, vec![0, q]);
            let shut = mine != theirs;
            assert_eq!(zone(&g, safe) == Zone::Battlefield, shut);
            for &c in &top {
                assert_eq!(zone(&g, c), if shut { Zone::Exile } else { Zone::Hand });
            }
        }
    }
}

// ----------------------------------------------------------------- Curie, Emergent Intelligence

/// Attacks `q` with `c`, unblocked: how many cards seat 0 drew for it.
fn drawn_by_hit(g: &mut Game, q: usize, c: ObjId) -> usize {
    let before = g.players[0].hand.len();
    attack(g, 0, q, c);
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    g.players[0].hand.len() - before
}

#[test]
fn curie_draws_for_her_base_power() {
    for n in [2, 4] {
        let mut g = multi(n);
        let curie = put(&mut g, 0, "Curie, Emergent Intelligence"); // 1/3
        g.objects[curie.0 as usize].counters = 2;
        let q = far(n);
        assert_eq!(drawn_by_hit(&mut g, q, curie), 1);
        assert_eq!(g.players[q].life, 37);
    }
}

#[test]
fn curie_becomes_a_copy_of_the_artifact_creature_she_exiles() {
    for n in [2, 4] {
        let mut g = multi(n);
        let curie = put(&mut g, 0, "Curie, Emergent Intelligence");
        let solemn = put(&mut g, 0, "Solemn Simulacrum"); // 2/2
        let bears = put(&mut g, 0, "Grizzly Bears");
        let ring = put(&mut g, 0, "Sol Ring");
        let theirs = put(&mut g, 1, "Solemn Simulacrum");
        let l = g.legal_actions();
        assert!(l.contains(&Action::ActivateWith(curie, 0, solemn)));
        for x in [curie, bears, ring, theirs] {
            assert!(
                !l.contains(&Action::ActivateWith(curie, 0, x)),
                "{}",
                g.def_of(x).name
            );
        }
        act(&mut g, Action::ActivateWith(curie, 0, solemn));
        assert_eq!(zone(&g, solemn), Zone::Exile, "a cost");
        settle(&mut g);
        assert_eq!(g.def_of(curie).name, "Solemn Simulacrum");
        assert_eq!((g.power(curie), g.toughness(curie)), (2, 2));
        assert!(g.def_of(curie).activated.is_empty(), "no longer Curie's ability");
        assert_eq!(drawn_by_hit(&mut g, far(n), curie), 2);
    }
}

// --------------------------------------------------------------------- Elbrus, the Binding Blade

#[test]
fn elbrus_becomes_withengar_who_grows_as_a_player_loses() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let elbrus = put(&mut g, 0, "Elbrus, the Binding Blade");
        activate(&mut g, elbrus, 0, Some(bears));
        assert_eq!((g.power(bears), g.toughness(bears)), (3, 2));
        attack(&mut g, 0, q, bears);
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
        });
        assert_eq!(g.players[q].life, 37);
        assert_eq!(g.def_of(elbrus).name, "Withengar Unbound");
        assert_eq!(g.obj(elbrus).attached_to, None);
        assert_eq!(
            (g.power(bears), g.power(elbrus), g.toughness(elbrus)),
            (2, 13, 13)
        );
        for k in [Keywords::FLYING, Keywords::INTIMIDATE, Keywords::TRAMPLE] {
            assert!(g.keywords(elbrus).has(k));
        }
        if n > 2 {
            // "Whenever a player loses the game": seats 1 and 3 at once.
            g.players[1].life = 0;
            g.players[3].life = 0;
            act(&mut g, Action::PassPriority);
            run(&mut g, first);
            assert!(g.players[1].lost && g.players[3].lost && !g.is_over());
            assert_eq!(g.obj(elbrus).counters, 26, "thirteen for each");
        }
    }
}

// -------------------------------------------------------------------------- Aradesh, the Founder

#[test]
fn aradesh_enlists_a_creature_and_strikes_twice() {
    for n in [2, 4] {
        // The creature tapped, the power it adds, whether a card is drawn.
        for (helper, power, drawn) in [("Grizzly Bears", 3, 0), ("Colossal Dreadmaw", 7, 1)] {
            let q = far(n);
            let mut g = multi(n);
            let aradesh = put(&mut g, 0, "Aradesh, the Founder"); // 1/4
            let helper = put(&mut g, 0, helper);
            let sick = put(&mut g, 0, "Elvish Warrior");
            let tapped = put(&mut g, 0, "Elvish Warrior");
            put(&mut g, q, "Elvish Warrior");
            g.objects[sick.0 as usize].since_turn = g.turn;
            g.objects[tapped.0 as usize].tapped = true;
            let cards = g.players[0].hand.len();
            attack(&mut g, 0, q, aradesh);
            assert_eq!(g.pending, Pending::Decide(0));
            assert_eq!(
                picks(&g),
                vec![helper],
                "not attacking, untapped, not summoning sick"
            );
            act(&mut g, Action::Pick(helper));
            assert!(g.obj(helper).tapped && g.step == Step::DeclareAttackers);
            settle(&mut g);
            assert!(g.keywords(aradesh).has(Keywords::DOUBLE_STRIKE));
            assert_eq!(g.power(aradesh), power);
            advance(&mut g, |g| g.step == Step::Main2);
            assert_eq!(g.players[q].life, 40 - 2 * power);
            assert_eq!(g.players[0].hand.len() - cards, drawn, "power 4 or greater");
            end_turn(&mut g);
            assert_eq!(g.power(aradesh), 1);
        }
    }
}

#[test]
fn enlist_may_be_declined_and_asks_only_when_a_creature_can_be_tapped() {
    for n in [2, 4] {
        let q = far(n);
        let mut g = multi(n);
        let aradesh = put(&mut g, 0, "Aradesh, the Founder");
        put(&mut g, 0, "Grizzly Bears");
        attack(&mut g, 0, q, aradesh);
        act(&mut g, Action::No);
        assert!(g.items.is_empty() && !g.keywords(aradesh).has(Keywords::DOUBLE_STRIKE));
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.players[q].life, 39);
        // Nobody else: no question.
        let mut g = multi(n);
        let aradesh = put(&mut g, 0, "Aradesh, the Founder");
        attack(&mut g, 0, q, aradesh);
        assert_eq!(g.pending, Pending::Priority(0));
    }
}

// ----------------------------------------------------------------- Games without these cards

/// The gates turned on by cards that stay in a library change nothing: a turn with a creature cast,
/// lands tapped, an attack, blocks by a Dalek and an extra combat goes the same.
#[test]
fn games_without_these_cards_in_play_go_the_same() {
    for n in [2, 4] {
        let run_one = |gate: bool| {
            let q = far(n);
            let mut g = multi(n);
            if gate {
                for name in [
                    "Ace's Baseball Bat",
                    "Sally Sparrow",
                    "Barbflare Gremlin",
                    "Gorgon Recluse",
                    "Molecule Man",
                    "Elbrus, the Binding Blade",
                ] {
                    let x = g.add_card(1, cid(name), Zone::Library);
                    let bottom = g.players[1].library.pop().expect("just added");
                    assert_eq!(x, bottom);
                    g.players[1].library.insert(0, bottom);
                }
            }
            assert_eq!((g.ones1.on, g.ones1.bat), (gate, gate));
            let ancients = put(&mut g, 0, "Indomitable Ancients");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let assault = put(&mut g, 0, "Aggravated Assault");
            let dalek = put(&mut g, q, "Dalek Squadron");
            let elf = hand(&mut g, 0, "Elvish Warrior");
            let mut seen = Vec::new();
            cast_with(&mut g, elf, first);
            activate(&mut g, assault, 0, None);
            for block_it in [true, false] {
                attack(&mut g, 0, q, ancients);
                advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
                seen.push(format!("{:?}", g.legal_actions()));
                if block_it {
                    block(&mut g, dalek, ancients);
                    seen.push(format!("{:?}", g.legal_actions()));
                }
                act(&mut g, Action::FinishBlocks);
                advance(&mut g, |g| {
                    g.step == Step::Main2 && g.pending == Pending::Priority(0)
                });
                seen.push(format!(
                    "{:?} {:?} {}",
                    life(&g),
                    zone(&g, bears),
                    untapped_lands(&g, 0)
                ));
                g.objects[ancients.0 as usize].tapped = false;
            }
            turn_of(&mut g, 4, 1);
            seen.push(format!("{:?} {:?}", life(&g), zone(&g, dalek)));
            seen
        };
        assert_eq!(run_one(false), run_one(true));
    }
}
