//! Opposition Agent (lane BX, game/oa.rs): its controller answers each opponent's search of their
//! own library (`Game::chooser`, CR 722.2), and what they find is exiled for the Agent's
//! controller to play. At 2 and 4 seats.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), seat 0's first main phase on turn
/// 3, five of each basic for every seat.
fn table(n: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![&plains; n];
    let (a, b) = ([cid("Bello, Bard of the Brambles")], [cid("Ms. Bumbleflower")]);
    let cms: Vec<&[usize]> = (0..n).map(|p| if p % 2 == 0 { &a[..] } else { &b[..] }).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; bolt_core::game::MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cms, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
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

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// `active`'s turn, their first main phase with priority, the library cards added after the draw.
fn turn_of(g: &mut Game, active: usize) {
    g.start_turn(5, active);
    while !(g.step == Step::Main1 && g.pending == Pending::Priority(active)) {
        act(g, Action::PassPriority);
    }
}

/// Resolves everything. A search decision is answered by `pick` (asserted to be asked of `searcher`
/// and answered by `chooser`); anything else with the first legal answer. Returns how many search
/// decisions were asked.
fn resolve(g: &mut Game, searcher: usize, chooser: usize, pick: &mut dyn FnMut(&Game) -> Action) -> usize {
    let mut searches = 0;
    for _ in 0..200 {
        let asking = matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_));
        if g.items.is_empty() && g.triggered.is_empty() && !asking {
            return searches;
        }
        let a = match (g.pending, g.decision.as_ref()) {
            (Pending::Decide(p), Some(d)) if is_search(d) => {
                searches += 1;
                assert_eq!(p, searcher, "the searcher's decision: {d:?}");
                assert_eq!(g.chooser(), Some(chooser), "answered by: {d:?}");
                pick(g)
            }
            (Pending::Decide(p) | Pending::ChooseTarget(p), _) => {
                assert_eq!(g.chooser(), Some(p), "not a search: its own player answers");
                g.legal_actions()[0]
            }
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    panic!("didn't settle: {:?} {:?}", g.pending, g.decision);
}

fn is_search(d: &Decision) -> bool {
    matches!(
        d,
        Decision::Search { .. } | Decision::LpGRealmsSearch { .. } | Decision::SearchDifferentNames { .. }
    )
}

#[track_caller]
fn exiled_for(g: &Game, c: ObjId, k: usize) {
    assert_eq!(g.obj(c).zone, Zone::Exile, "exiled instead");
    assert_eq!(
        g.obj(c).playable.map(|p| p.0),
        Some(k),
        "the Agent's controller may play it"
    );
    assert!(g.obj(c).any_color_mana);
}

#[test]
fn a_fetch_land_search_is_answered_by_the_agents_controller_and_exiled() {
    for n in [2, 4] {
        let searcher = n - 1;
        let mut g = table(n);
        put(&mut g, 0, "Opposition Agent");
        let wilds = put(&mut g, searcher, "Evolving Wilds");
        turn_of(&mut g, searcher);
        let forest = library(&mut g, searcher, "Forest");
        let island = library(&mut g, searcher, "Island");
        act(&mut g, Action::Activate(wilds, 0));
        // The controller picks the Island (not the first answer).
        let asked = resolve(&mut g, searcher, 0, &mut |g| {
            assert!(g.legal_actions().contains(&Action::Pick(forest)));
            Action::Pick(island)
        });
        assert_eq!(asked, 1, "{n} seats");
        exiled_for(&g, island, 0);
        assert_eq!(g.obj(forest).zone, Zone::Library);
        assert_eq!(g.obj(wilds).zone, Zone::Graveyard);
    }
}

#[test]
fn a_tutor_for_any_card_is_exiled_for_the_controller_who_may_find_nothing() {
    for n in [2, 4] {
        let searcher = 1;
        let mut g = table(n);
        put(&mut g, 0, "Opposition Agent");
        turn_of(&mut g, searcher);
        let bolt = library(&mut g, searcher, "Lightning Bolt");
        let dt = hand(&mut g, searcher, "Demonic Tutor");
        act(&mut g, Action::Cast(dt));
        resolve(&mut g, searcher, 0, &mut |_| Action::Pick(bolt));
        exiled_for(&g, bolt, 0);
        assert!(!g.players[searcher].hand.contains(&bolt));
        // The searcher's "may fail to find" (CR 701.19b) is the controller's too.
        let lib = g.players[searcher].library.len();
        let dt = hand(&mut g, searcher, "Demonic Tutor");
        act(&mut g, Action::Cast(dt));
        resolve(&mut g, searcher, 0, &mut |g| {
            assert!(g.legal_actions().contains(&Action::No));
            Action::No
        });
        assert_eq!(g.players[searcher].library.len(), lib, "{n} seats: found nothing");
    }
}

#[test]
fn the_controller_may_play_what_was_found() {
    let mut g = table(2);
    put(&mut g, 0, "Opposition Agent");
    let wilds = put(&mut g, 1, "Evolving Wilds");
    turn_of(&mut g, 1);
    let forest = library(&mut g, 1, "Forest");
    act(&mut g, Action::Activate(wilds, 0));
    resolve(&mut g, 1, 0, &mut |_| Action::Pick(forest));
    exiled_for(&g, forest, 0);
    // On the controller's next turn, the Forest is one of their plays.
    g.start_turn(6, 0);
    while !(g.step == Step::Main1 && g.pending == Pending::Priority(0)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(
        g.legal_actions().contains(&Action::PlayLand(forest)),
        "{:?}",
        g.legal_actions()
    );
    act(&mut g, Action::PlayLand(forest));
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
    assert_eq!(g.obj(forest).controller, 0);
}

#[test]
fn your_own_search_and_your_own_agent_are_yours() {
    let mut g = table(2);
    put(&mut g, 0, "Opposition Agent");
    let wilds = put(&mut g, 0, "Evolving Wilds");
    let forest = library(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(wilds, 0));
    resolve(&mut g, 0, 0, &mut |_| Action::Pick(forest));
    assert_eq!(g.obj(forest).zone, Zone::Battlefield, "not exiled");
}

#[test]
fn with_two_agents_the_latest_ones_controller_answers() {
    // Our choice (CR 613.7, later timestamp wins): the most recent Agent's controller; here the Agent with the later
    // timestamp (entered last).
    let mut g = table(4);
    put(&mut g, 0, "Opposition Agent");
    put(&mut g, 2, "Opposition Agent");
    let wilds = put(&mut g, 3, "Evolving Wilds");
    turn_of(&mut g, 3);
    let forest = library(&mut g, 3, "Forest");
    act(&mut g, Action::Activate(wilds, 0));
    resolve(&mut g, 3, 2, &mut |_| Action::Pick(forest));
    exiled_for(&g, forest, 2);
    // Seat 2 searching: only seat 0's Agent is an opponent's.
    let wilds = put(&mut g, 2, "Evolving Wilds");
    turn_of(&mut g, 2);
    let island = library(&mut g, 2, "Island");
    act(&mut g, Action::Activate(wilds, 0));
    resolve(&mut g, 2, 0, &mut |_| Action::Pick(island));
    exiled_for(&g, island, 0);
}

#[test]
fn a_may_search_trigger_asks_the_searcher_whether_to_search() {
    // Solemn Simulacrum: "you may search": whether to search is decided before the search, by the
    // searcher; the search itself is the Agent's controller's.
    let mut g = table(2);
    put(&mut g, 0, "Opposition Agent");
    turn_of(&mut g, 1);
    let forest = library(&mut g, 1, "Forest");
    let solemn = hand(&mut g, 1, "Solemn Simulacrum");
    act(&mut g, Action::Cast(solemn));
    let mut asked_may = false;
    for _ in 0..100 {
        match (g.pending, g.decision.as_ref()) {
            (Pending::Decide(1), Some(Decision::May)) => {
                asked_may = true;
                assert_eq!(g.chooser(), Some(1));
                act(&mut g, Action::Yes);
            }
            (Pending::Decide(1), Some(Decision::Search { .. })) => {
                assert_eq!(g.chooser(), Some(0));
                act(&mut g, Action::Pick(forest));
            }
            (Pending::Decide(_) | Pending::ChooseTarget(_), _) => {
                let a = g.legal_actions()[0];
                act(&mut g, a);
            }
            _ if g.items.is_empty() && g.triggered.is_empty() => break,
            _ => {
                act(&mut g, Action::PassPriority);
            }
        }
    }
    assert!(asked_may);
    exiled_for(&g, forest, 0);
}

#[test]
fn realms_uncharted_finds_are_exiled_even_after_the_split() {
    // The four found lands are picked in the controlled search; the split that moves them comes
    // after it, and they're still exiled (each card they find).
    let mut g = table(2);
    put(&mut g, 0, "Opposition Agent");
    turn_of(&mut g, 1);
    let lands: Vec<ObjId> = ["Forest", "Island", "Swamp", "Mountain"]
        .iter()
        .map(|n| library(&mut g, 1, n))
        .collect();
    let ru = hand(&mut g, 1, "Realms Uncharted");
    act(&mut g, Action::Cast(ru));
    let mut left = lands.clone();
    resolve(&mut g, 1, 0, &mut |g| {
        let legal = g.legal_actions();
        match left.iter().position(|c| legal.contains(&Action::Pick(*c))) {
            Some(i) => Action::Pick(left.remove(i)),
            None => Action::No,
        }
    });
    for c in lands {
        assert_ne!(g.obj(c).zone, Zone::Hand, "never to the searcher's hand");
        assert_ne!(g.obj(c).zone, Zone::Graveyard);
    }
}
