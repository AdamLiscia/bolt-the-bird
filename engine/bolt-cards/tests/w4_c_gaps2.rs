//! Cards push 4, lane gaps2: ten precon cards (game/w4c_gaps2.rs). Helpers copied from
//! handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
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

/// The seat pointed at: the only opponent, or seat 2 of four.
fn seat(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Seat 0 casts `spell` at `x`; other choices: the first legal answer.
fn at(g: &mut Game, spell: &str, x: ObjId) {
    supported(spell);
    let c = hand(g, 0, spell);
    cast_with(g, c, pick(vec![Target::Object(x)]));
}

/// Passes until a player has something to choose.
fn until_asked(g: &mut Game) {
    while !matches!(g.pending, Pending::Decide(_)) {
        assert_eq!(
            g.pending,
            Pending::Priority(g.pending.player().unwrap()),
            "{:?}",
            g.pending
        );
        act(g, Action::PassPriority);
    }
}

fn picks(all: &[ObjId]) -> Vec<Action> {
    all.iter().map(|&x| Action::Pick(x)).collect()
}

const BEARS: &str = "Grizzly Bears";
const ANGEL: &str = "Serra Angel";

#[test]
fn every_gaps2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_GAPS2_SCRIPTED {
        supported(name);
    }
}

#[test]
fn finale_of_revelation_draws_x() {
    for n in [2, 4] {
        let mut g = multi(n);
        let dead = graveyard(&mut g, 0, BEARS);
        let c = hand(&mut g, 0, "Finale of Revelation");
        let before = g.players[0].hand.len();
        act(&mut g, Action::CastX(c, 9));
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before - 1 + 9);
        assert_eq!((zone(&g, dead), zone(&g, c)), (Zone::Graveyard, Zone::Exile));
    }
}

#[test]
fn finale_of_revelation_for_ten() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let dead = graveyard(&mut g, 0, BEARS);
        let theirs = named(&g, q, "Island")[0];
        g.objects[theirs.0 as usize].tapped = true;
        let c = hand(&mut g, 0, "Finale of Revelation");
        let (cards, library) = (g.players[0].hand.len(), g.players[0].library.len());
        act(&mut g, Action::CastX(c, 10));
        until_asked(&mut g);
        assert_ne!(zone(&g, dead), Zone::Graveyard, "shuffled in before the draws");
        assert_eq!(g.players[0].hand.len(), cards - 1 + 10);
        assert_eq!(g.players[0].library.len(), library + 1 - 10);
        let tapped = |g: &Game| g.permanents(0).filter(|&x| g.obj(x).tapped).count();
        assert_eq!(tapped(&g), 12);
        // Any five lands: one of an opponent's, then four of these.
        assert!(g.legal_actions().contains(&Action::No));
        act(&mut g, Action::Pick(theirs));
        assert!(!g.obj(theirs).tapped);
        for k in 1..=4 {
            assert_eq!(g.pending, Pending::Decide(0));
            let a = first(&g);
            act(&mut g, a);
            assert_eq!(tapped(&g), 12 - k);
        }
        assert!(matches!(g.pending, Pending::Priority(_)), "no sixth land");
        assert_eq!(zone(&g, c), Zone::Exile);
        let held = g.players[0].hand.len();
        assert!(held > 7);
        advance(&mut g, |g| {
            g.turn == 4 && matches!(g.pending, Pending::Priority(_))
        });
        assert_eq!(g.players[0].hand.len(), held, "no maximum hand size");
    }
}

/// Seat 0 with a Diabolic Servitude that returned a Serra Angel.
fn servitude(n: usize) -> (Game, ObjId, ObjId) {
    let mut g = multi(n);
    let angel = graveyard(&mut g, 0, ANGEL);
    graveyard(&mut g, 0, BEARS);
    let c = hand(&mut g, 0, "Diabolic Servitude");
    cast_with(&mut g, c, pick(vec![Target::Object(angel)]));
    assert_eq!((zone(&g, angel), g.obj(angel).controller), (Zone::Battlefield, 0));
    (g, c, angel)
}

#[test]
fn diabolic_servitude_follows_its_creature() {
    for n in [2, 4] {
        // It dies: exiled, and the enchantment goes back to its owner's hand.
        let (mut g, c, angel) = servitude(n);
        at(&mut g, "Murder", angel);
        assert_eq!((zone(&g, angel), zone(&g, c)), (Zone::Exile, Zone::Hand));
        // The enchantment leaves: the creature is exiled.
        let (mut g, c, angel) = servitude(n);
        at(&mut g, "Disenchant", c);
        assert_eq!((zone(&g, angel), zone(&g, c)), (Zone::Exile, Zone::Graveyard));
        // Returned to its owner's hand it's another object, in the graveyard and on the
        // battlefield too.
        let (mut g, c, angel) = servitude(n);
        at(&mut g, "Unsummon", angel);
        assert_eq!((zone(&g, angel), zone(&g, c)), (Zone::Hand, Zone::Battlefield));
        g.move_card(angel, Zone::Battlefield);
        at(&mut g, "Disenchant", c);
        assert_eq!(
            (zone(&g, angel), zone(&g, c)),
            (Zone::Battlefield, Zone::Graveyard)
        );
        // Another creature's death is nothing to it.
        let (mut g, c, angel) = servitude(n);
        let bears = put(&mut g, 0, BEARS);
        at(&mut g, "Murder", bears);
        assert_eq!(
            (zone(&g, angel), zone(&g, c)),
            (Zone::Battlefield, Zone::Battlefield)
        );
    }
}

#[test]
fn martyrs_bond_makes_each_opponent_sacrifice_what_shares_a_type() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Martyr's Bond");
        let mine = put(&mut g, 0, BEARS);
        let theirs: Vec<Vec<ObjId>> = (1..n)
            .map(|q| [BEARS, ANGEL, "Sol Ring"].map(|c| put(&mut g, q, c)).to_vec())
            .collect();
        let c = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Object(mine)));
        for q in 1..n {
            until_asked(&mut g);
            assert_eq!(g.pending, Pending::Decide(q));
            assert_eq!(g.legal_actions(), picks(&theirs[q - 1][..2]), "a creature");
            for t in &theirs {
                assert!(
                    t.iter().all(|&x| zone(&g, x) == Zone::Battlefield),
                    "all choose first"
                );
            }
            act(&mut g, Action::Pick(theirs[q - 1][1]));
        }
        settle(&mut g);
        for t in &theirs {
            let want = [Zone::Battlefield, Zone::Graveyard, Zone::Battlefield];
            assert_eq!([0, 1, 2].map(|i| zone(&g, t[i])), want);
        }
    }
}

#[test]
fn martyrs_bond_sees_itself_and_what_leaves_with_it() {
    for n in [2, 4] {
        for early in [true, false] {
            let q = seat(n);
            let mut g = multi(n);
            let there = early.then(|| put(&mut g, 0, "Martyr's Bond"));
            put(&mut g, 0, BEARS);
            put(&mut g, 0, "Sol Ring");
            if there.is_none() {
                put(&mut g, 0, "Martyr's Bond");
            }
            // Akroma's Vengeance leaves only the Citadels: one artifact is sacrificed for the Ring,
            // nothing for the creature and the enchantment. A land of yours doesn't count.
            let citadels = [(); 3].map(|()| put(&mut g, q, "Darksteel Citadel"));
            let c = hand(&mut g, 0, "Akroma's Vengeance");
            cast_with(&mut g, c, first);
            let left = citadels
                .iter()
                .filter(|&&x| zone(&g, x) == Zone::Battlefield)
                .count();
            assert_eq!(left, 2, "{n} seats, first: {early}");
        }
        // Its own trigger.
        let q = seat(n);
        let mut g = multi(n);
        let bond = put(&mut g, 0, "Martyr's Bond");
        let anthem = put(&mut g, q, "Glorious Anthem");
        let bears = put(&mut g, q, BEARS);
        at(&mut g, "Disenchant", bond);
        assert_eq!(
            (zone(&g, anthem), zone(&g, bears)),
            (Zone::Graveyard, Zone::Battlefield)
        );
    }
}

#[test]
fn grave_peril_takes_the_next_nonblack_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let peril = put(&mut g, seat(n), "Grave Peril");
        let black = hand(&mut g, 0, "Vampire Nighthawk");
        cast_with(&mut g, black, first);
        assert_eq!(
            (zone(&g, black), zone(&g, peril)),
            (Zone::Battlefield, Zone::Battlefield)
        );
        let lions = hand(&mut g, 0, "Savannah Lions");
        cast_with(&mut g, lions, first);
        assert_eq!(
            (zone(&g, lions), zone(&g, peril)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        // Creatures entering don't cause abilities to trigger.
        let mut g = multi(n);
        let peril = put(&mut g, seat(n), "Grave Peril");
        put(&mut g, 0, "Torpor Orb");
        let lions = hand(&mut g, 0, "Savannah Lions");
        cast_with(&mut g, lions, first);
        assert_eq!(
            (zone(&g, lions), zone(&g, peril)),
            (Zone::Battlefield, Zone::Battlefield)
        );
    }
}

#[test]
fn reincarnation_returns_a_creature_of_its_owner() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let bears = put(&mut g, q, BEARS);
        let angel = graveyard(&mut g, q, ANGEL);
        graveyard(&mut g, q, "Sol Ring");
        graveyard(&mut g, 0, "Savannah Lions");
        at(&mut g, "Reincarnation", bears);
        let c = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Object(bears)));
        until_asked(&mut g);
        assert_eq!(g.pending, Pending::Decide(0), "the spell's controller chooses");
        let mut l = g.legal_actions();
        l.sort_by_key(|a| format!("{a:?}"));
        let mut want = picks(&[angel, bears]);
        want.sort_by_key(|a| format!("{a:?}"));
        assert_eq!(l, want);
        act(&mut g, Action::Pick(angel));
        settle(&mut g);
        assert_eq!((zone(&g, angel), g.obj(angel).controller), (Zone::Battlefield, q));
        assert_eq!(zone(&g, bears), Zone::Graveyard);
        // Only this turn.
        let mut g = multi(n);
        let bears = put(&mut g, 0, BEARS);
        at(&mut g, "Reincarnation", bears);
        turn_of(&mut g, 3 + n as u32, 0);
        at(&mut g, "Murder", bears);
        assert_eq!(zone(&g, bears), Zone::Graveyard);
    }
}

#[test]
fn foster_digs_for_a_creature_if_you_pay() {
    supported("Foster");
    for n in [2, 4] {
        for pay in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Foster");
            let bears = put(&mut g, 0, BEARS);
            let lions = g.add_card(0, cid("Savannah Lions"), Zone::Library);
            let above = ["Plains", "Sol Ring"].map(|c| g.add_card(0, cid(c), Zone::Library));
            assert_eq!(g.players[0].library.last(), Some(&above[1]), "on top");
            let c = hand(&mut g, 0, "Murder");
            act(&mut g, Action::Cast(c));
            act(&mut g, Action::Target(Target::Object(bears)));
            until_asked(&mut g);
            act(&mut g, if pay { Action::Yes } else { Action::No });
            settle(&mut g);
            let (card, rest) = if pay {
                (Zone::Hand, Zone::Graveyard)
            } else {
                (Zone::Library, Zone::Library)
            };
            assert_eq!(zone(&g, lions), card);
            assert_eq!(above.map(|x| zone(&g, x)), [rest; 2]);
        }
    }
}

#[test]
fn vish_kal_grows_and_shrinks() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let vish = put(&mut g, 0, "Vish Kal, Blood Arbiter");
        let mine = put(&mut g, 0, ANGEL);
        let theirs = put(&mut g, q, ANGEL);
        act(&mut g, Action::ActivateWith(vish, 0, mine));
        settle(&mut g);
        assert_eq!((zone(&g, mine), g.obj(vish).counters), (Zone::Graveyard, 4));
        let removes: Vec<Action> = g
            .legal_actions()
            .into_iter()
            .filter(|a| {
                matches!(*a, Action::ActivateX { id, n: 1, .. } if id == vish)
                    || *a == Action::Activate(vish, 1)
            })
            .collect();
        assert_eq!(removes.len(), 1, "all of them: {removes:?}");
        act(&mut g, removes[0]);
        assert_eq!(g.obj(vish).counters, 0, "a cost");
        run(&mut g, pick(vec![Target::Object(theirs)]));
        assert_eq!(zone(&g, theirs), Zone::Graveyard);
    }
}

#[test]
fn ravenous_slime_eats_opponents_creatures() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let slime = put(&mut g, 0, "Ravenous Slime");
        let theirs = put(&mut g, q, ANGEL);
        let mine = put(&mut g, 0, BEARS);
        at(&mut g, "Murder", theirs);
        assert_eq!((zone(&g, theirs), g.obj(slime).counters), (Zone::Exile, 4));
        at(&mut g, "Doom Blade", mine);
        assert_eq!((zone(&g, mine), g.obj(slime).counters), (Zone::Graveyard, 4));
    }
}

#[test]
fn shattergang_brothers_make_each_other_player_sacrifice() {
    for n in [2, 4] {
        for (k, what) in [BEARS, "Sol Ring", "Glorious Anthem"].into_iter().enumerate() {
            let mut g = multi(n);
            let goblins = put(&mut g, 0, "Shattergang Brothers");
            let mine = put(&mut g, 0, what);
            let spare = put(&mut g, 0, what);
            let theirs: Vec<[ObjId; 3]> = (1..n)
                .map(|q| [BEARS, "Sol Ring", "Glorious Anthem"].map(|c| put(&mut g, q, c)))
                .collect();
            act(&mut g, Action::ActivateWith(goblins, k, mine));
            assert_eq!(zone(&g, mine), Zone::Graveyard, "a cost");
            settle(&mut g);
            assert_eq!(zone(&g, spare), Zone::Battlefield, "each other player");
            for t in theirs {
                for (i, x) in t.into_iter().enumerate() {
                    let want = if i == k {
                        Zone::Graveyard
                    } else {
                        Zone::Battlefield
                    };
                    assert_eq!(zone(&g, x), want, "{what}, {n} seats");
                }
            }
        }
    }
}

#[test]
fn wasitora_takes_a_creature_or_brings_a_cat_dragon() {
    for n in [2, 4] {
        for creatures in [0, 2] {
            let q = seat(n);
            let mut g = multi(n);
            let cat = put(&mut g, 0, "Wasitora, Nekoru Queen");
            let theirs: Vec<ObjId> = (0..creatures).map(|_| put(&mut g, q, BEARS)).collect();
            advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
            let attack = if n > 2 {
                Action::AttackPlayer(cat, q)
            } else {
                Action::Attack(cat)
            };
            act(&mut g, attack);
            act(&mut g, Action::FinishAttacks);
            if creatures > 0 {
                advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
                assert_eq!(g.pending, Pending::Decide(q), "that player chooses");
                assert_eq!(g.legal_actions(), picks(&theirs));
                act(&mut g, Action::Pick(theirs[1]));
            }
            advance(&mut g, |g| g.step == Step::Main2);
            assert_eq!(life(&g)[q], 35);
            let dragons = g.permanents(0).filter(|&x| g.is_token(x)).count();
            assert_eq!(dragons, usize::from(creatures == 0), "{n} seats");
            assert_eq!(named(&g, q, BEARS).len(), usize::from(creatures == 2));
        }
    }
}

/// `cat` (seat 0) attacks seat `q` unblocked, up to its trigger on the stack.
fn hits(g: &mut Game, cat: ObjId, q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let attack = if g.multi_combat {
        Action::AttackPlayer(cat, q)
    } else {
        Action::Attack(cat)
    };
    act(g, attack);
    act(g, Action::FinishAttacks);
    advance(g, |g| !g.items.is_empty());
    assert_eq!(g.pending, Pending::Priority(0));
}

/// Seat `p`, who has priority, casts `spell` at `x`: on the stack.
fn cast_at(g: &mut Game, p: usize, spell: &str, x: ObjId) {
    supported(spell);
    let c = hand(g, p, spell);
    act(g, Action::Cast(c));
    act(g, Action::Target(Target::Object(x)));
}

/// "That player" is the one the damage was dealt to, also when Wasitora isn't attacking any more.
#[test]
fn wasitora_remembers_the_player_after_she_dies() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let cat = put(&mut g, 0, "Wasitora, Nekoru Queen");
        let bears: Vec<[ObjId; 2]> = (1..n).map(|q| [(); 2].map(|()| put(&mut g, q, BEARS))).collect();
        hits(&mut g, cat, q);
        cast_at(&mut g, 0, "Murder", cat);
        until_asked(&mut g);
        assert_eq!(zone(&g, cat), Zone::Graveyard);
        assert_eq!(g.pending, Pending::Decide(q), "{n} seats");
        assert_eq!(g.legal_actions(), picks(&bears[q - 1]), "{n} seats");
        act(&mut g, Action::Pick(bears[q - 1][0]));
        settle(&mut g);
        for p in 1..n {
            let left = if p == q { 1 } else { 2 };
            assert_eq!(named(&g, p, BEARS).len(), left, "{n} seats, seat {p}");
        }
        assert!(tokens(&g, 0, "Cat Dragon").is_empty(), "{n} seats");
    }
}

/// CR 101.3: a player who has left can't sacrifice. Nobody else does it for them. (With two seats
/// the game is over.)
#[test]
fn wasitora_brings_a_cat_dragon_if_the_damage_kills_the_player() {
    let mut g = multi(4);
    let cat = put(&mut g, 0, "Wasitora, Nekoru Queen");
    for q in 1..4 {
        put(&mut g, q, BEARS);
    }
    g.players[2].life = 5;
    hits(&mut g, cat, 2);
    assert!(g.has_left(2));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Cat Dragon").len(), 1);
    assert_eq!((named(&g, 1, BEARS).len(), named(&g, 3, BEARS).len()), (1, 1));
}

/// The same for cards from before: Ragavan, "exile the top card of that player's library".
#[test]
fn ragavan_remembers_the_player_after_it_dies() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let monkey = put(&mut g, 0, "Ragavan, Nimble Pilferer");
        hits(&mut g, monkey, q);
        let before: Vec<usize> = (0..n).map(|p| g.players[p].library.len()).collect();
        cast_at(&mut g, 0, "Murder", monkey);
        settle(&mut g);
        assert_eq!(zone(&g, monkey), Zone::Graveyard);
        for p in 0..n {
            let want = before[p] - usize::from(p == q);
            assert_eq!(g.players[p].library.len(), want, "{n} seats, seat {p}");
        }
    }
}

/// A player who isn't the one asked concedes, and the cards to choose from leave with them (CR
/// 800.4a): nothing is left to do (CR 609.3), and the game goes on.
#[test]
fn reincarnation_goes_on_if_the_owner_concedes() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let bears = put(&mut g, q, BEARS);
        graveyard(&mut g, q, ANGEL);
        at(&mut g, "Reincarnation", bears);
        cast_at(&mut g, 0, "Murder", bears);
        until_asked(&mut g);
        assert_eq!(g.pending, Pending::Decide(0));
        g.concede(q);
        if n == 2 {
            assert!(g.is_over());
            continue;
        }
        assert_eq!(g.legal_actions(), [Action::No]);
        act(&mut g, Action::No);
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
    }
}

/// The same for a sacrifice among permanents of the player who left: the next player is asked.
#[test]
fn a_sacrifice_goes_on_if_the_stolen_permanents_leave() {
    let mut g = multi(4);
    let goblins = put(&mut g, 0, "Shattergang Brothers");
    let mine = put(&mut g, 0, BEARS);
    let stolen = [(); 2].map(|()| put(&mut g, 2, BEARS));
    for x in stolen {
        g.objects[x.0 as usize].controller = 1;
    }
    let last = [(); 2].map(|()| put(&mut g, 3, BEARS));
    act(&mut g, Action::ActivateWith(goblins, 0, mine));
    until_asked(&mut g);
    assert_eq!(g.pending, Pending::Decide(1));
    assert_eq!(g.legal_actions(), picks(&stolen));
    g.concede(2);
    assert_eq!(g.legal_actions(), [Action::No]);
    act(&mut g, Action::No);
    assert_eq!(g.pending, Pending::Decide(3));
    act(&mut g, Action::Pick(last[1]));
    settle(&mut g);
    assert_eq!(last.map(|x| zone(&g, x)), [Zone::Battlefield, Zone::Graveyard]);
}

/// CR 800.4d: "If a triggered ability that would be controlled by a player who has left the game would
/// be put onto the stack, it isn't put on the stack." (With two seats the game is over.)
#[test]
fn reincarnation_does_nothing_after_its_controller_left() {
    for leaves in [false, true] {
        let mut g = multi(4);
        let bears = put(&mut g, 2, BEARS);
        at(&mut g, "Reincarnation", bears);
        if leaves {
            g.concede(0);
            assert_eq!(g.pending, Pending::Priority(1));
        } else {
            act(&mut g, Action::PassPriority);
        }
        cast_at(&mut g, 1, "Murder", bears);
        settle(&mut g);
        let want = if leaves {
            Zone::Graveyard
        } else {
            Zone::Battlefield
        };
        assert_eq!(zone(&g, bears), want, "left: {leaves}");
    }
}

/// A player chose a permanent they had stolen and left before the others had chosen: it's its owner's
/// again (CR 800.4a), who only loses what they choose themselves.
#[test]
fn a_chosen_stolen_permanent_is_not_sacrificed_for_its_owner() {
    let mut g = multi(4);
    let goblins = put(&mut g, 0, "Shattergang Brothers");
    let mine = put(&mut g, 0, BEARS);
    let stolen = put(&mut g, 3, ANGEL);
    g.objects[stolen.0 as usize].controller = 1;
    put(&mut g, 1, BEARS);
    let theirs: Vec<[ObjId; 2]> = [2, 3].map(|q| [(); 2].map(|()| put(&mut g, q, BEARS))).to_vec();
    act(&mut g, Action::ActivateWith(goblins, 0, mine));
    until_asked(&mut g);
    assert_eq!(g.pending, Pending::Decide(1));
    act(&mut g, Action::Pick(stolen));
    assert_eq!(g.pending, Pending::Decide(2));
    g.concede(1);
    assert_eq!(g.pending, Pending::Decide(2));
    act(&mut g, Action::Pick(theirs[0][0]));
    assert_eq!(g.pending, Pending::Decide(3));
    act(&mut g, Action::Pick(theirs[1][0]));
    settle(&mut g);
    assert_eq!(
        (zone(&g, stolen), g.obj(stolen).controller),
        (Zone::Battlefield, 3)
    );
    for t in theirs {
        assert_eq!(t.map(|x| zone(&g, x)), [Zone::Graveyard, Zone::Battlefield]);
    }
}

/// Seat `p` casts `spell` at `x` on seat 0's turn, the players before them passing.
fn cast_by(g: &mut Game, p: usize, spell: &str, x: ObjId) {
    while g.pending != Pending::Priority(p) {
        assert!(matches!(g.pending, Pending::Priority(_)));
        act(g, Action::PassPriority);
    }
    cast_at(g, p, spell, x);
}

/// Ravenous Slime's controller puts the counters, whoever's spell is resolving. Lae'zel: "If you would
/// put one or more counters on a creature or planeswalker you control ..., put that many plus one".
/// Vorinclex: "If you would put one or more counters on a permanent or player, put twice that many
/// ... If an opponent would put one or more counters ..., they put half that many".
#[test]
fn ravenous_slimes_controller_puts_its_counters() {
    let laezel = "Lae'zel, Vlaakith's Champion";
    let vorinclex = "Vorinclex, Monstrous Raider";
    for n in [2, 4] {
        let q = seat(n);
        for (owner, card, want) in [
            (0, BEARS, 4),
            (0, laezel, 5),
            (0, vorinclex, 8),
            (q, vorinclex, 2),
        ] {
            supported(card);
            let mut g = multi(n);
            let slime = put(&mut g, 0, "Ravenous Slime");
            put(&mut g, owner, card);
            let angel = put(&mut g, q, ANGEL);
            cast_by(&mut g, q, "Murder", angel);
            settle(&mut g);
            assert_eq!(zone(&g, angel), Zone::Exile);
            assert_eq!(g.obj(slime).counters, want, "{n} seats, seat {owner}'s {card}");
        }
    }
}

/// "Equal to that creature's power": as it last existed, with everything that leaves at the same time
/// still there (CR 608.2h). Crusader of Odric's power is the number of creatures its controller has.
#[test]
fn ravenous_slime_counts_what_leaves_together_by_its_last_power() {
    for card in ["Plague Wind", "Crusader of Odric"] {
        supported(card);
    }
    for n in [2, 4] {
        for first in [true, false] {
            let q = seat(n);
            let mut g = multi(n);
            let slime = put(&mut g, 0, "Ravenous Slime");
            if first {
                put(&mut g, q, "Crusader of Odric");
            }
            put(&mut g, q, BEARS);
            put(&mut g, q, BEARS);
            if !first {
                put(&mut g, q, "Crusader of Odric");
            }
            let c = hand(&mut g, 0, "Plague Wind");
            cast_with(&mut g, c, |g| g.legal_actions()[0]);
            assert_eq!(g.permanents(q).filter(|&x| g.types_of(x).creature).count(), 0);
            assert_eq!(
                g.obj(slime).counters,
                3 + 2 + 2,
                "{n} seats, Crusader first: {first}"
            );
        }
    }
}

/// "If two players control a Ravenous Slime, a creature controlled by a third player will be exiled by
/// the Ravenous Slime of that third player's choice, and the other Ravenous Slime won't get +1/+1
/// counters." (ruling; CR 616.1). Killed by an effect, and by damage.
#[test]
fn the_dying_creatures_controller_chooses_the_slime() {
    for n in [2, 4] {
        for (spell, victim, power) in [("Murder", ANGEL, 4), ("Lightning Bolt", BEARS, 2)] {
            for k in [0, 1] {
                let mut g = multi(n);
                let q = n - 1;
                let other = if n == 2 { 0 } else { 1 };
                let slimes = [0, other].map(|p| put(&mut g, p, "Ravenous Slime"));
                let x = put(&mut g, q, victim);
                cast_at(&mut g, 0, spell, x);
                until_asked(&mut g);
                assert_eq!(zone(&g, x), Zone::Exile);
                assert_eq!(g.pending, Pending::Decide(q), "{n} seats, {spell}");
                assert_eq!(g.legal_actions(), picks(&slimes));
                act(&mut g, Action::Pick(slimes[k]));
                assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
                let got = slimes.map(|s| g.obj(s).counters);
                assert_eq!((got[k], got[1 - k]), (power, 0), "{n} seats, {spell}");
            }
        }
    }
}

/// The same choice between a Slime and Gisa: "If a creature an opponent controls would die, exile it
/// instead." Her upkeep ability only finds the ones she exiled.
#[test]
fn the_dying_creatures_controller_chooses_between_slime_and_gisa() {
    supported("Gisa, Glorious Resurrector");
    for n in [2, 4] {
        for by_gisa in [false, true] {
            let q = seat(n);
            let mut g = multi(n);
            let gisa = put(&mut g, 0, "Gisa, Glorious Resurrector");
            let slime = put(&mut g, 0, "Ravenous Slime");
            let x = put(&mut g, q, ANGEL);
            cast_at(&mut g, 0, "Murder", x);
            until_asked(&mut g);
            assert_eq!(g.pending, Pending::Decide(q));
            assert_eq!(g.legal_actions(), picks(&[gisa, slime]));
            act(&mut g, Action::Pick(if by_gisa { gisa } else { slime }));
            assert_eq!(zone(&g, x), Zone::Exile);
            assert_eq!(g.obj(slime).counters, if by_gisa { 0 } else { 4 }, "{n} seats");
            let hers = g.exiled_with.iter().any(|e| (e.0, e.2) == (gisa, x));
            assert_eq!(hers, by_gisa, "{n} seats");
        }
    }
}

/// The player to choose leaves: the next player in turn order does (CR 800.4h); a Slime that left with
/// its owner isn't offered.
#[test]
fn the_choice_of_a_slime_survives_a_concession() {
    let table = || {
        let mut g = multi(4);
        let slimes = [0, 1].map(|p| put(&mut g, p, "Ravenous Slime"));
        let x = put(&mut g, 2, ANGEL);
        cast_at(&mut g, 0, "Murder", x);
        until_asked(&mut g);
        assert_eq!(g.pending, Pending::Decide(2));
        (g, slimes)
    };
    let (mut g, slimes) = table();
    g.concede(2);
    assert_eq!(g.pending, Pending::Decide(3));
    assert_eq!(g.legal_actions(), picks(&slimes));
    act(&mut g, Action::Pick(slimes[1]));
    assert_eq!(slimes.map(|s| g.obj(s).counters), [0, 4]);
    // CR 117.3b: "The active player receives priority after a spell or ability ... resolves."
    assert_eq!(g.pending, Pending::Priority(0));
    let (mut g, slimes) = table();
    g.concede(1);
    assert_eq!(g.legal_actions(), picks(&slimes[..1]));
    act(&mut g, Action::Pick(slimes[0]));
    assert_eq!(g.obj(slimes[0]).counters, 4);
}

/// "If Ravenous Slime dies at the same time as an opponent's creatures, the opponent's creatures are
/// exiled." (ruling), wherever it stands. Tokens too.
#[test]
fn ravenous_slime_exiles_what_dies_with_it() {
    for n in [2, 4] {
        for early in [true, false] {
            let q = seat(n);
            let mut g = multi(n);
            let first = early.then(|| put(&mut g, 0, "Ravenous Slime"));
            let theirs = put(&mut g, q, ANGEL);
            let mine = put(&mut g, 0, BEARS);
            let slime = first.unwrap_or_else(|| put(&mut g, 0, "Ravenous Slime"));
            let c = hand(&mut g, 0, "Wrath of God");
            cast_with(&mut g, c, |g| g.legal_actions()[0]);
            assert_eq!(
                [theirs, mine, slime].map(|x| zone(&g, x)),
                [Zone::Exile, Zone::Graveyard, Zone::Graveyard],
                "{n} seats, first: {early}"
            );
        }
    }
}

/// All of `set` have lethal damage, seen together by the next state-based actions (CR 704.3), after
/// seat 0 cast a Lightning Bolt.
fn die_together(g: &mut Game, set: &[ObjId]) {
    for &x in set {
        g.objects[x.0 as usize].damage = 99;
    }
    let c = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(c));
    act(g, player(1));
}

/// CR 616.1: "the affected object's controller ... chooses one to apply": also a Slime that died at the
/// same time, so that nobody gets the counters.
#[test]
fn a_slime_that_died_with_the_creature_may_be_chosen() {
    for n in [2, 4] {
        for k in [0, 1] {
            let mut g = multi(n);
            let q = n - 1;
            let other = if n == 2 { 0 } else { 1 };
            let slimes = [0, other].map(|p| put(&mut g, p, "Ravenous Slime"));
            g.objects[slimes[0].0 as usize].counters = 5;
            // With four seats the dying Slime is an opponent's creature too.
            let eaten = if n == 2 { 0 } else { g.power(slimes[1]) };
            let bears = put(&mut g, q, BEARS);
            die_together(&mut g, &[slimes[1], bears]);
            assert_eq!(g.pending, Pending::Decide(q), "{n} seats");
            assert_eq!(zone(&g, bears), Zone::Exile);
            assert_ne!(zone(&g, slimes[1]), Zone::Battlefield);
            assert_eq!(g.legal_actions(), picks(&slimes), "{n} seats");
            act(&mut g, Action::Pick(slimes[k]));
            let got = if k == 0 { 2 } else { 0 };
            assert_eq!(g.obj(slimes[0]).counters, 5 + eaten + got, "{n} seats, {k}");
        }
    }
}

/// Every Slime died too: the answer would change nothing, and nobody is asked.
#[test]
fn nobody_is_asked_if_every_slime_died_with_the_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let slimes = [0, 0].map(|p| put(&mut g, p, "Ravenous Slime"));
        let bears = put(&mut g, n - 1, BEARS);
        die_together(&mut g, &[slimes[0], slimes[1], bears]);
        assert_eq!(g.pending, Pending::Priority(0), "{n} seats");
        assert_eq!(zone(&g, bears), Zone::Exile, "{n} seats");
    }
}

/// Two Slimes, or a Slime and Gisa, of different players dying together: each is an opponent's creature
/// for the other, so both are exiled (ruling: "If Ravenous Slime dies at the same time as an
/// opponent's creatures, the opponent's creatures are exiled"), in either order. A third player's
/// creature too.
#[test]
fn slimes_of_different_players_exile_each_other() {
    for n in [2, 4] {
        for other in ["Ravenous Slime", "Gisa, Glorious Resurrector"] {
            for slime_first in [true, false] {
                let q = seat(n);
                let mut g = multi(n);
                let cards = if slime_first {
                    [(0, "Ravenous Slime"), (q, other)]
                } else {
                    [(q, other), (0, "Ravenous Slime")]
                };
                let mut all = cards.map(|(p, c)| put(&mut g, p, c)).to_vec();
                if n == 4 && other == "Ravenous Slime" {
                    all.push(put(&mut g, 1, BEARS));
                }
                let c = hand(&mut g, 0, "Wrath of God");
                cast_with(&mut g, c, |g| panic!("asked {:?}", g.decision));
                for x in all {
                    assert_eq!(
                        zone(&g, x),
                        Zone::Exile,
                        "{n} seats, {other}, slime first: {slime_first}, {}",
                        g.def_of(x).name
                    );
                }
            }
        }
    }
}

/// CR 514.3a: if state-based actions are performed in the cleanup step, "then the active player gets
/// priority": the question comes there too, not in the next turn.
#[test]
fn the_slime_is_chosen_in_the_cleanup_step() {
    supported("Savannah Lions");
    for n in [2, 4] {
        for k in [0, 1] {
            let mut g = multi(n);
            let q = n - 1;
            let other = if n == 2 { 0 } else { 1 };
            let slimes = [0, other].map(|p| put(&mut g, p, "Ravenous Slime"));
            let lions = put(&mut g, q, "Savannah Lions");
            at(&mut g, "Giant Growth", lions);
            g.objects[lions.0 as usize].counters = -1; // 1/0 once Giant Growth ends
            advance(&mut g, |g| zone(g, lions) != Zone::Battlefield);
            assert_eq!((g.turn, g.step), (3, Step::Cleanup), "{n} seats");
            assert_eq!(g.pending, Pending::Decide(q), "{n} seats");
            assert_eq!(g.legal_actions(), picks(&slimes));
            act(&mut g, Action::Pick(slimes[k]));
            assert_eq!(g.obj(slimes[k]).counters, 1, "{n} seats");
            assert_eq!((g.turn, g.step), (3, Step::Cleanup), "{n} seats");
            assert_eq!(g.pending, Pending::Priority(0), "{n} seats");
            // Another cleanup step, then the next turn.
            advance(&mut g, |g| g.turn == 4);
        }
    }
}

/// CR 616.1: "If two or more players have to make these choices at the same time, choices are made in
/// APNAP order", whatever order the creatures are in.
#[test]
fn the_slimes_are_chosen_in_apnap_order() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let mine = [0, 0].map(|p| put(&mut g, p, "Ravenous Slime"));
        let theirs = [q, q].map(|p| put(&mut g, p, "Ravenous Slime"));
        let second = put(&mut g, q, BEARS);
        let first = put(&mut g, 0, BEARS);
        die_together(&mut g, &[second, first]);
        assert_eq!([first, second].map(|x| zone(&g, x)), [Zone::Exile; 2]);
        assert_eq!(
            g.pending,
            Pending::Decide(0),
            "{n} seats: the active player first"
        );
        assert_eq!(g.legal_actions(), picks(&theirs), "{n} seats");
        act(&mut g, Action::Pick(theirs[0]));
        assert_eq!(g.pending, Pending::Decide(q), "{n} seats");
        assert_eq!(g.legal_actions(), picks(&mine), "{n} seats");
        act(&mut g, Action::Pick(mine[1]));
        assert_eq!(g.pending, Pending::Priority(0), "{n} seats");
        let got = [theirs[0], theirs[1], mine[0], mine[1]].map(|s| g.obj(s).counters);
        assert_eq!(got, [2, 0, 0, 2], "{n} seats");
    }
}

/// "This creature can't be blocked by creatures with power 2 or less."
#[test]
fn small_creatures_cannot_block_ravenous_slime() {
    for n in [2, 4] {
        let q = seat(n);
        let mut g = multi(n);
        let slime = put(&mut g, 0, "Ravenous Slime");
        let bears = put(&mut g, q, BEARS);
        let angel = put(&mut g, q, ANGEL);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let attack = if n > 2 {
            Action::AttackPlayer(slime, q)
        } else {
            Action::Attack(slime)
        };
        act(&mut g, attack);
        act(&mut g, Action::FinishAttacks);
        while matches!(g.pending, Pending::Priority(_)) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.pending, Pending::DeclareBlockers(q), "{n} seats");
        let blocks = |blocker| Action::Block {
            blocker,
            attacker: slime,
        };
        let l = g.legal_actions();
        assert!(l.contains(&blocks(angel)), "{n} seats: {l:?}");
        assert!(!l.contains(&blocks(bears)), "{n} seats");
    }
}

/// Both leave at once: the creature is exiled from the graveyard; the enchantment, which left with it,
/// is another object there (CR 400.7) and stays.
#[test]
fn diabolic_servitude_and_its_creature_leave_together() {
    for n in [2, 4] {
        let (mut g, c, angel) = servitude(n);
        let v = hand(&mut g, 0, "Akroma's Vengeance");
        cast_with(&mut g, v, |g| g.legal_actions()[0]);
        assert_eq!((zone(&g, angel), zone(&g, c)), (Zone::Exile, Zone::Graveyard));
    }
}

/// Plays the same random game twice, one with this lane's hooks on, and checks that every offer,
/// in content and order, and every outcome is the same.
fn same_with_hooks_on(n: usize, seed: u64, cards: &[&str]) {
    let mut a = multi(n);
    for p in 0..n {
        for (i, name) in cards.iter().enumerate() {
            let zones = [
                Zone::Hand,
                Zone::Library,
                Zone::Hand,
                Zone::Graveyard,
                Zone::Battlefield,
            ];
            a.add_card(p, cid(name), zones[(i + p + seed as usize) % 5]);
        }
    }
    let mut b = a.clone();
    assert!(!a.w4cg2.on);
    b.w4cg2.on = true;
    let mut r = seed | 1;
    for step in 0..600 {
        let l = a.legal_actions();
        assert_eq!(l, b.legal_actions(), "seed {seed} step {step}: {:?}", a.pending);
        if l.is_empty() {
            break;
        }
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        let x = l[(r >> 8) as usize % l.len()];
        let (ea, eb) = (act(&mut a, x), act(&mut b, x));
        assert_eq!(
            format!("{ea:?}"),
            format!("{eb:?}"),
            "seed {seed} step {step}: {x:?}"
        );
        assert_eq!(life(&a), life(&b));
        assert_eq!((a.turn, a.step, a.pending), (b.turn, b.step, b.pending));
        assert_eq!(a.objects.len(), b.objects.len());
        for (x, y) in a.objects.iter().zip(&b.objects) {
            assert_eq!(
                (x.zone, x.controller, x.tapped, x.counters, x.zcc, x.x, x.kicked),
                (y.zone, y.controller, y.tapped, y.counters, y.zcc, y.x, y.kicked)
            );
        }
    }
}

#[test]
fn games_without_this_lanes_cards_are_unchanged() {
    let cards = [
        "Murder",
        "Wrath of God",
        "Zombify",
        "Disenchant",
        "Unsummon",
        "Cloudshift",
        "Blood Artist",
        "Viscera Seer",
        "Mayhem Devil",
        "Serra Angel",
        "Grizzly Bears",
        "Llanowar Elves",
        "Sol Ring",
        "Pacifism",
        "Lightning Bolt",
        "Rhystic Study",
    ];
    for name in cards {
        supported(name);
    }
    for seed in 1..=8 {
        same_with_hooks_on(2, seed * 7919, &cards);
    }
    for seed in 1..=4 {
        same_with_hooks_on(4, seed * 104_729, &cards);
    }
}
