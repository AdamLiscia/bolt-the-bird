//! 12-14 unbans (f3): Griselbrand and Sylvan Primordial. Helpers copied from
//! tests/pg_grow_r14_cs.rs.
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

fn game4() -> Game {
    game_n(4)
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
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

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn decision(g: &Game) -> Decision {
    g.decision
        .clone()
        .unwrap_or_else(|| panic!("no decision: {:?}", g.pending))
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

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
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

/// Taps all of `p`'s lands except `keep` of the land named `name`.
fn only_lands(g: &mut Game, p: usize, name: &str, keep: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut kept = 0;
    for x in lands {
        if g.def_of(x).name == name && kept < keep {
            kept += 1;
            continue;
        }
        g.objects[x.0 as usize].tapped = true;
    }
}

fn pool_can(g: &Game, p: usize, color: usize) -> usize {
    g.players[p].pool.iter().filter(|m| m.colors[color]).count()
}

#[test]
fn both_unbanned_cards_are_supported() {
    for &name in bolt_cards::scripts::UNBAN_1214_SCRIPTED {
        supported(name);
    }
}

#[test]
fn griselbrand_pays_seven_life_to_draw_seven() {
    let mut g = game2();
    let gris = put(&mut g, 0, "Griselbrand");
    let kw = g.keywords(gris);
    assert!(
        kw.has(Keywords::FLYING) && kw.has(Keywords::LIFELINK),
        "flying, lifelink"
    );
    for _ in 0..10 {
        top(&mut g, 0, "Plains");
    }
    let (hand0, life0) = (g.players[0].hand.len(), life(&g)[0]);
    act(&mut g, Action::Activate(gris, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], life0 - 7, "pay 7 life");
    assert_eq!(g.players[0].hand.len(), hand0 + 7, "draw seven");
    assert_eq!(g.obj(gris).zone, Zone::Battlefield, "no tap, no sacrifice");
}

#[test]
fn griselbrand_cant_pay_more_life_than_it_has() {
    let mut g = game2();
    let gris = put(&mut g, 0, "Griselbrand");
    g.players[0].life = 6;
    assert!(
        !g.legal_actions().contains(&Action::Activate(gris, 0)),
        "6 life can't pay 7"
    );
}

fn forests_on_battlefield(g: &Game, p: usize) -> Vec<ObjId> {
    named(g, p, "Forest")
}

/// Casts Sylvan Primordial for player 0 and answers its targets with `want` (in order), then each
/// Forest search pick; returns the most Forests the search offered to take.
fn primordial(g: &mut Game, want: Vec<Target>, offered: &mut Vec<Vec<Target>>) -> Option<u8> {
    let sp = hand(g, 0, "Sylvan Primordial");
    let mut left_seen = None;
    let mut want = want.into_iter();
    act(g, Action::Cast(sp));
    run(g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered.push(
                l.iter()
                    .filter_map(|a| match a {
                        Action::Target(t) => Some(*t),
                        _ => None,
                    })
                    .collect(),
            );
            if let Some(t) = want.next() {
                assert!(l.contains(&Action::Target(t)), "{t:?} offered");
                return Action::Target(t);
            }
            return l[0];
        }
        if let Some(Decision::Search { left, .. }) = g.decision {
            left_seen = Some(left_seen.unwrap_or(0).max(left));
            if let Some(a) = l
                .iter()
                .find(|a| matches!(a, Action::Pick(c) if g.def_of(*c).name == "Forest"))
            {
                return *a;
            }
        }
        l[0]
    });
    left_seen
}

#[test]
fn sylvan_primordial_one_target_per_opponent_and_a_forest_per_destroyed() {
    let mut g = multi(4);
    let ring = put(&mut g, 1, "Sol Ring");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let citadel = put(&mut g, 2, "Darksteel Citadel"); // indestructible: not destroyed, not counted
    let island = named(&g, 3, "Island")[0];
    for _ in 0..3 {
        g.add_card(0, cid("Forest"), Zone::Library);
    }
    let before = forests_on_battlefield(&g, 0).len();
    let mut offered = vec![];
    let left = primordial(
        &mut g,
        vec![
            Target::Object(ring),
            Target::Object(citadel),
            Target::Object(island),
        ],
        &mut offered,
    );
    assert_eq!(offered.len(), 3, "one target per opponent: {offered:?}");
    assert!(
        offered.iter().all(|o| !o.contains(&Target::Object(bears))),
        "creatures aren't offered"
    );
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(island).zone, Zone::Graveyard);
    assert_eq!(g.obj(citadel).zone, Zone::Battlefield, "indestructible");
    assert_eq!(left, Some(2), "up to two Forests: two were destroyed");
    let after = forests_on_battlefield(&g, 0);
    assert_eq!(after.len(), before + 2);
    let new: Vec<_> = after.iter().filter(|&&f| g.obj(f).tapped).collect();
    assert!(new.len() >= 2, "the fetched Forests enter tapped");
}

#[test]
fn sylvan_primordial_in_a_two_player_game_takes_one_target() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    g.add_card(0, cid("Forest"), Zone::Library);
    let before = forests_on_battlefield(&g, 0).len();
    let mut offered = vec![];
    let left = primordial(&mut g, vec![Target::Object(ring)], &mut offered);
    assert_eq!(offered.len(), 1, "{offered:?}");
    assert!(offered[0].iter().all(|t| matches!(t, Target::Object(x) if g.obj(*x).controller == 1 || g.obj(*x).zone != Zone::Battlefield)), "only the opponent's");
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(left, Some(1));
    assert_eq!(forests_on_battlefield(&g, 0).len(), before + 1);
}
