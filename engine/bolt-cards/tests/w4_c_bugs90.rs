//! Push 4 core, lane bugs90: amass that makes several Armies itself asks which one gets the counters
//! (`Effect::Amass`, game/w3c_p.rs). Helpers copied from w3_c_p.rs.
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

fn token_def(name: &str) -> usize {
    let s = set("CMD").unwrap();
    (0..s.defs.len())
        .find(|&i| s.defs[i].token && s.defs[i].name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
}

/// A token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, token_def(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn picks(g: &Game) -> Vec<ObjId> {
    let pick = |a| match a {
        Action::Pick(x) => Some(x),
        _ => None,
    };
    g.legal_actions().into_iter().filter_map(pick).collect()
}

/// The decision `f` recognizes is asked now; then there's something to answer, and only with actions
/// the bots' encoder knows (it doesn't know `TapForMana`; these are lane P's).
fn asked(g: &Game, f: impl Fn(&Decision) -> bool) -> bool {
    let yes = matches!(g.pending, Pending::Decide(_)) && g.decision.as_ref().is_some_and(f);
    if yes {
        let legal = g.legal_actions();
        assert!(!legal.is_empty(), "{:?}", g.decision);
        for a in legal {
            assert!(
                matches!(
                    a,
                    Action::Pick(_)
                        | Action::Mode(_)
                        | Action::Yes
                        | Action::No
                        | Action::Amount(_)
                        | Action::Target(_)
                ),
                "{a:?}"
            );
        }
    }
    yes
}

fn pass_until(g: &mut Game, f: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !f(g) {
        guard += 1;
        assert!(guard < 400, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

fn is_army_question(g: &Game) -> bool {
    asked(g, |d| matches!(d, Decision::W3cPAmassArmy { .. }))
}

/// Seat 0 casts `name`, and everything goes on until it's asked for an Army.
fn cast_until_asked(g: &mut Game, name: &str) {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    pass_until(g, is_army_question);
    assert_eq!(g.pending, Pending::Decide(0), "{name}");
}

/// CR 701.47a: "... create a 0/0 black [subtype] Army creature token. Choose an Army creature you control. Put
/// N +1/+1 counters on that creature." With a token doubler there are several to choose from.
#[test]
fn amass_that_makes_several_armies_asks_which() {
    for seats in [2, 4] {
        for doublers in [1, 2] {
            for last in [false, true] {
                let mut g = game_n(seats);
                for _ in 0..doublers {
                    put(&mut g, 0, "Parallel Lives");
                }
                cast_until_asked(&mut g, "Lazotep Reaver");
                let armies = tokens(&g, 0, "Zombie Army");
                assert_eq!(armies.len(), 2 * doublers, "{seats} seats");
                assert_eq!(picks(&g), armies, "{seats} seats: any of them, and nothing else");
                assert!(
                    armies.iter().all(|&a| g.obj(a).counters == 0),
                    "none before the choice"
                );
                let c = armies[if last { armies.len() - 1 } else { 0 }];
                act(&mut g, Action::Pick(c));
                run(&mut g, |g| panic!("asked once: {:?}", g.decision));
                assert_eq!(
                    tokens(&g, 0, "Zombie Army"),
                    vec![c],
                    "{seats} seats: the others are 0/0"
                );
                assert_eq!((g.power(c), g.toughness(c)), (1, 1), "{seats} seats");
            }
        }
    }
}

/// What the spell does after it amasses still happens, once the Army is chosen.
#[test]
fn the_rest_of_the_spell_follows_the_choice() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        put(&mut g, 0, "Parallel Lives");
        let bear = put(&mut g, 0, "Llanowar Elves");
        cast_until_asked(&mut g, "Lazotep Plating");
        assert!(!g.keywords(bear).has(Keywords::HEXPROOF), "{seats} seats");
        let c = tokens(&g, 0, "Zombie Army")[1];
        act(&mut g, Action::Pick(c));
        settle_all(&mut g);
        assert_eq!(tokens(&g, 0, "Zombie Army"), vec![c], "{seats} seats");
        for x in [bear, c] {
            assert!(g.keywords(x).has(Keywords::HEXPROOF), "{seats} seats");
        }
    }
}

fn settle_all(g: &mut Game) {
    run(g, first);
}

/// One Army there already: no token, so the doubler does nothing and there's no question. The same without a
/// doubler and without an Army.
#[test]
fn one_army_and_no_question() {
    for seats in [2, 4] {
        for army in [false, true] {
            let mut g = game_n(seats);
            if army {
                put(&mut g, 0, "Parallel Lives");
                let a = token(&mut g, 0, "Orc Army");
                g.objects[a.0 as usize].counters = 2;
            }
            // Only your own doubler and Armies count.
            put(&mut g, seats - 1, "Parallel Lives");
            let theirs = token(&mut g, seats - 1, "Orc Army");
            g.objects[theirs.0 as usize].counters = 2;
            let reaver = hand(&mut g, 0, "Lazotep Reaver");
            act(&mut g, Action::Cast(reaver));
            run(&mut g, |g| panic!("nothing to choose: {:?}", g.decision));
            let name = if army { "Orc Army" } else { "Zombie Army" };
            let mine = tokens(&g, 0, name);
            assert_eq!(mine.len(), 1, "{seats} seats");
            assert_eq!(g.power(mine[0]), if army { 3 } else { 1 }, "{seats} seats");
            assert_eq!(g.power(theirs), 2, "{seats} seats");
        }
    }
}
