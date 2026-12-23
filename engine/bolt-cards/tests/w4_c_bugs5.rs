//! Cards push 4, core lane bugs5: rules faults in live cards (engine/bolt-core/src/game/w4c_bugs5.rs).
//! Helpers copied from tests/w4_c_trek.rs.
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

// ---- 1. "Search your library and/or graveyard" ----

/// Finale of Devastation: "Search your library and/or graveyard for a creature card with mana value X
/// or less and put it onto the battlefield. If you search your library this way, shuffle." Invasion of
/// Ikoria and Invasion of Arcavios have the same words: the player says which zones are searched.
#[test]
fn library_and_or_graveyard_asks_whether_the_library_is_searched() {
    for seats in [2, 4] {
        for (name, find, x) in [
            ("Finale of Devastation", "Grizzly Bears", true),
            (
                "Invasion of Ikoria // Zilortha, Apex of Ikoria",
                "Grizzly Bears",
                true,
            ),
            (
                "Invasion of Arcavios // Invocation of the Founders",
                "Lightning Bolt",
                false,
            ),
        ] {
            for library in [false, true] {
                let mut g = game_n(seats);
                let w = seats - 1;
                put(&mut g, w, "Archivist of Oghma");
                let deep = g.add_card(0, cid(find), Zone::Library);
                let dead = graveyard(&mut g, 0, find);
                let c = hand(&mut g, 0, name);
                let (order, gained) = (g.players[0].library.clone(), g.players[w].life);
                act(&mut g, if x { Action::CastX(c, 2) } else { Action::Cast(c) });
                let (mut asked, mut offered) = (0, Vec::new());
                run(&mut g, |g| {
                    if let Some(Decision::LpPbAsk {
                        why: LpPbWhy::SearchLibraryToo,
                        ..
                    }) = g.decision
                    {
                        asked += 1;
                        return if library { Action::Yes } else { Action::No };
                    }
                    let p = picks(g);
                    if p.contains(&dead) {
                        offered = p;
                        return Action::Pick(if library { deep } else { dead });
                    }
                    first(g)
                });
                let at = format!("{name}, {seats} seats, library {library}");
                assert_eq!(asked, 1, "{at}: which zones is the player's choice");
                assert_eq!(offered.contains(&deep), library, "{at}");
                let found = if library { deep } else { dead };
                let to = if x { Zone::Battlefield } else { Zone::Hand };
                assert_eq!(zone(&g, found), to, "{at}");
                let watched = g.players[w].life - gained;
                assert_eq!(watched, i32::from(library), "{at}: searched the library or not");
                if !library {
                    assert_eq!(g.players[0].library, order, "{at}: not searched, not shuffled");
                }
            }
        }
    }
}

/// The same Finale of Devastation cast again in one turn: each time only that spell's own choice
/// counts ("If you search your library this way, shuffle."), whatever was searched the time before.
#[test]
fn each_finale_in_a_turn_is_its_own_search() {
    for seats in [2, 4] {
        for choices in [&[false, true][..], &[true, false, true], &[true, true]] {
            let mut g = game_n(seats);
            let w = seats - 1;
            put(&mut g, w, "Archivist of Oghma");
            let finale = hand(&mut g, 0, "Finale of Devastation");
            for (n, &library) in choices.iter().enumerate() {
                let at = format!("{seats} seats, {choices:?}, cast {}", n + 1);
                if n > 0 {
                    let back = hand(&mut g, 0, "Regrowth");
                    cast_with(&mut g, back, |g| {
                        let t = Action::Target(Target::Object(finale));
                        if can(g, t) {
                            t
                        } else {
                            first(g)
                        }
                    });
                    assert_eq!(zone(&g, finale), Zone::Hand, "{at}");
                    untap_basics(&mut g);
                }
                let dead = graveyard(&mut g, 0, "Grizzly Bears");
                g.add_card(0, cid("Grizzly Bears"), Zone::Library);
                let (order, gained) = (g.players[0].library.clone(), g.players[w].life);
                act(&mut g, Action::CastX(finale, 2));
                run(&mut g, |g| match g.decision {
                    Some(Decision::LpPbAsk {
                        why: LpPbWhy::SearchLibraryToo,
                        ..
                    }) if !library => Action::No,
                    // The one in the graveyard, so only a shuffle changes the library.
                    _ if can(g, Action::Pick(dead)) => Action::Pick(dead),
                    _ => yes_or_first(g),
                });
                assert_eq!(zone(&g, dead), Zone::Battlefield, "{at}");
                let searches = g.players[w].life - gained;
                assert_eq!(searches, i32::from(library), "{at}: searches seen");
                let shuffled = g.players[0].library != order;
                assert_eq!(shuffled, library, "{at}: shuffled");
            }
        }
    }
}

/// CR 701.23: only the graveyard is left to a player who can't search their library.
#[test]
fn library_and_or_graveyard_under_stranglehold_is_the_graveyard_alone() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        put(&mut g, seats - 1, "Stranglehold");
        let deep = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
        let dead = graveyard(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Finale of Devastation");
        let order = g.players[0].library.clone();
        act(&mut g, Action::CastX(c, 2));
        let mut offered = Vec::new();
        run(&mut g, |g| {
            offered.extend(picks(g));
            pick_or_yes(g)
        });
        assert_eq!(offered, vec![dead], "{seats} seats");
        assert_eq!(zone(&g, dead), Zone::Battlefield);
        assert_eq!(zone(&g, deep), Zone::Library);
        assert_eq!(
            g.players[0].library, order,
            "{seats} seats: not searched, not shuffled"
        );
    }
}

// ---- 1b. Declining to search isn't searching ----

/// Sets up `name`'s "may search" and answers it with `answer`: whether it was asked, whether the
/// searching player's opponent saw a search, and whether the library was shuffled.
fn may_search(seats: usize, name: &str, answer: Action) -> (bool, bool, bool) {
    let mut g = game_n(seats);
    // Path to Exile: the exiled creature's controller searches.
    let (p, w) = if name == "Path to Exile" {
        (1, 0)
    } else {
        (0, seats - 1)
    };
    put(&mut g, w, "Archivist of Oghma");
    let order = g.players[p].library.clone();
    let gained = g.players[w].life;
    let mut asked = false;
    let f = |g: &Game| {
        let search = matches!(
            g.decision,
            Some(
                Decision::Search { .. }
                    | Decision::AttachAura { .. }
                    | Decision::LpPbAsk {
                        why: LpPbWhy::G13Pick,
                        ..
                    }
            )
        );
        if search && can(g, Action::Yes) && can(g, Action::No) {
            assert_eq!(g.pending, Pending::Decide(p));
            asked = true;
            return answer;
        }
        no_or_first(g)
    };
    match name {
        "Farhaven Elf" => {
            cast(&mut g, name, f);
        }
        "Remembrance" => {
            put(&mut g, 0, name);
            let bears = put(&mut g, 0, "Grizzly Bears"); // no other one in the library
            zap(&mut g, "Lightning Bolt", bears, f);
        }
        "Light-Paws, Emperor's Voice" => {
            let paws = put(&mut g, 0, name);
            zap(&mut g, "Eel Umbra", paws, f);
        }
        _ => {
            let bears = put(&mut g, 1, "Grizzly Bears");
            zap(&mut g, name, bears, f);
        }
    }
    (asked, g.players[w].life > gained, g.players[p].library != order)
}

/// "You may search your library for [a card] ..., then shuffle." A player who declines hasn't
/// searched; one who searches may still find nothing (CR 701.23b: "that player isn't required to find
/// some or all of those cards even if they're present in that zone"). `No` declines, `Yes` searches
/// and finds nothing.
#[test]
fn declining_a_may_search_is_not_searching() {
    for seats in [2, 4] {
        for name in [
            "Farhaven Elf",
            "Remembrance",
            "Light-Paws, Emperor's Voice",
            "Path to Exile",
        ] {
            let declined = may_search(seats, name, Action::No);
            assert_eq!(declined, (true, false, false), "{name}, {seats} seats: declined");
            let empty = may_search(seats, name, Action::Yes);
            assert_eq!(empty, (true, true, true), "{name}, {seats} seats: found nothing");
        }
    }
}

// ---- 2. Leonin Arbiter ----

/// Leonin Arbiter, 2011-01-01: a player who hasn't paid can't choose to search with "you may search
/// your library ... then shuffle", so they don't shuffle either.
#[test]
fn an_unpaid_leonin_arbiter_stops_a_may_search_without_a_shuffle() {
    for seats in [2, 4] {
        for name in ["Farhaven Elf", "Solemn Simulacrum"] {
            for paid in [false, true] {
                let mut g = game_n(seats);
                let w = seats - 1;
                put(&mut g, w, "Leonin Arbiter");
                put(&mut g, w, "Archivist of Oghma");
                let (order, gained) = (g.players[0].library.clone(), g.players[w].life);
                let mut asked = 0;
                cast(&mut g, name, |g| match g.decision {
                    Some(Decision::MayPay { .. }) => {
                        asked += 1;
                        if paid {
                            Action::Yes
                        } else {
                            Action::No
                        }
                    }
                    _ => pick_or_yes(g),
                });
                let at = format!("{name}, {seats} seats, paid {paid}");
                assert_eq!(asked, 1, "{at}");
                assert_eq!(g.players[0].library != order, paid, "{at}");
                assert_eq!(g.players[w].life - gained, i32::from(paid), "{at}");
            }
        }
    }
}

/// "Players can't search libraries. Any player may pay {2} for that player to ignore this effect until
/// end of turn." Every kind of search is one.
#[test]
fn leonin_arbiter_asks_for_the_searches_it_missed() {
    for seats in [2, 4] {
        for name in [
            "Intuition",
            "Transmute Artifact",
            "Remembrance",
            "Praetor's Grasp",
        ] {
            let mut g = game_n(seats);
            put(&mut g, seats - 1, "Leonin Arbiter");
            let from = if name == "Praetor's Grasp" { 1 } else { 0 };
            for card in ["Sol Ring", "Mind Stone", "Grizzly Bears"] {
                g.add_card(from, cid(card), Zone::Library);
            }
            let before = g.players[from].library.len();
            let mut asked = 0;
            let f = |g: &Game| {
                if let Some(Decision::MayPay { .. }) = g.decision {
                    asked += 1;
                    return Action::No;
                }
                assert!(
                    picks(g).iter().all(|&c| zone(g, c) != Zone::Library),
                    "{name}: nothing in a library can be found"
                );
                pick_or_yes(g)
            };
            if name == "Remembrance" {
                put(&mut g, 0, name);
                let bears = put(&mut g, 0, "Grizzly Bears");
                zap(&mut g, "Lightning Bolt", bears, f);
            } else {
                put(&mut g, 0, "Mind Stone");
                cast(&mut g, name, f);
            }
            assert_eq!(asked, 1, "{name}, {seats} seats");
            assert_eq!(g.players[from].library.len(), before, "{name}, {seats} seats");
        }
    }
}

// ---- 3. "Whenever an opponent searches their library" ----

/// Archivist of Oghma: "Whenever an opponent searches their library, you gain 1 life and draw a card."
/// Protean Hulk's search counts, whether or not anything is found (CR 701.23b).
#[test]
fn protean_hulks_search_is_seen() {
    for seats in [2, 4] {
        for creatures in [0, 2] {
            for watcher in ["Archivist of Oghma", "Wan Shi Tong, Librarian"] {
                let mut g = game_n(seats);
                let w = seats - 1;
                let seen = put(&mut g, w, watcher);
                if watcher.starts_with("Wan") {
                    plus(&mut g, seen, 1);
                }
                for _ in 0..creatures {
                    g.add_card(0, cid("Grizzly Bears"), Zone::Library);
                }
                let cards = g.players[w].hand.len();
                let hulk = put(&mut g, 0, "Protean Hulk");
                zap(&mut g, "Murder", hulk, pick_or_yes);
                assert_eq!(named(&g, 0, "Grizzly Bears").len(), creatures, "{seats} seats");
                let drew = g.players[w].hand.len() - cards;
                assert_eq!(
                    drew, 1,
                    "{watcher}, {seats} seats, {creatures} creatures: one search"
                );
            }
        }
    }
}

/// Stranglehold: "Your opponents can't search libraries." A search that can't happen isn't seen. Told to
/// "search ... then shuffle", the player still shuffles (Leonin Arbiter, 2011-01-01).
#[test]
fn a_player_who_cant_search_hasnt_searched() {
    for seats in [2, 4] {
        for (lock, pay, seen) in [
            ("Stranglehold", false, 0),
            ("Leonin Arbiter", false, 0),
            ("Leonin Arbiter", true, 1),
        ] {
            let mut g = game_n(seats);
            let w = seats - 1;
            put(&mut g, w, lock);
            put(&mut g, w, "Archivist of Oghma");
            let (order, gained) = (g.players[0].library.clone(), g.players[w].life);
            cast(&mut g, "Demonic Tutor", |g| match g.decision {
                Some(Decision::MayPay { .. }) if !pay => Action::No,
                _ => yes_or_first(g),
            });
            let at = format!("{lock}, {seats} seats, paid {pay}");
            assert_eq!(g.players[w].life - gained, seen, "{at}");
            assert_ne!(g.players[0].library, order, "{at}: shuffled");
        }
    }
}

/// Archivist of Oghma, 2022-06-10: it doesn't trigger when an opponent searches another player's
/// library.
#[test]
fn searching_another_players_library_is_not_seen() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        put(&mut g, seats - 1, "Archivist of Oghma");
        g.add_card(1, cid("Serra Angel"), Zone::Library);
        let gained = g.players[seats - 1].life;
        cast(&mut g, "Bribery", |g| {
            let l = g.legal_actions();
            let at_one = Action::Target(Target::Player(1));
            if l.contains(&at_one) {
                at_one
            } else {
                pick_or_yes(g)
            }
        });
        assert_eq!(named(&g, 0, "Serra Angel").len(), 1);
        assert_eq!(g.players[seats - 1].life, gained, "{seats} seats");
    }
}

// ---- 4. Evolve ----

/// CR 702.100a: "Whenever a creature you control enters, if that creature's power is greater than this
/// creature's power and/or that creature's toughness is greater than this creature's toughness, put a
/// +1/+1 counter on this creature." An intervening "if" (CR 603.4): otherwise it doesn't trigger.
#[test]
fn evolve_does_not_trigger_for_a_creature_that_is_not_bigger() {
    for seats in [2, 4] {
        for (evolver, small, big) in [
            ("Experiment One", "Memnite", "Grizzly Bears"),
            ("Gyre Sage", "Memnite", "Savannah Lions"),
        ] {
            let mut g = game_n(seats);
            let e = put(&mut g, 0, evolver);
            for (name, triggers) in [(small, 0), (big, 1)] {
                let c = hand(&mut g, 0, name);
                act(&mut g, Action::Cast(c));
                pass_until(&mut g, |g| zone(g, c) == Zone::Battlefield);
                assert_eq!(from_source(&g, e), triggers, "{evolver}: {name}, {seats} seats");
                settle(&mut g);
            }
            assert_eq!(o(&g, e).counters, 1);
        }
    }
}

/// Gyre Sage, 2013-04-15: "If the creature that entered the battlefield leaves the battlefield before
/// evolve tries to resolve, use its last known power and toughness to compare the stats." (CR 608.2h)
#[test]
fn evolve_uses_last_known_power_and_toughness() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let e = put(&mut g, 0, "Experiment One");
        let c = hand(&mut g, 0, "Alpine Grizzly");
        act(&mut g, Action::Cast(c));
        pass_until(&mut g, |g| zone(g, c) == Zone::Battlefield);
        assert_eq!(from_source(&g, e), 1);
        zap(&mut g, "Unsummon", c, first);
        assert_eq!(zone(&g, c), Zone::Hand);
        assert_eq!(o(&g, e).counters, 1, "{seats} seats: 4/2 was bigger than 1/1");
    }
}

// ---- 5. Exert ----

/// To the declare attackers step, `who` attacking seat 1; stops right after the declaration.
fn declare(g: &mut Game, who: &[ObjId]) {
    pass_until(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        act(g, Action::Attack(c));
    }
    act(g, Action::FinishAttacks);
}

/// CR 701.43d: "You may exert [this creature] as it attacks" is "an optional cost to attack" (CR
/// 508.1g). Combat Celebrant, 2017-04-18: it's chosen as attackers are declared, before anyone can
/// respond; only "When you do" uses the stack.
#[test]
fn combat_celebrant_is_exerted_as_it_attacks() {
    for seats in [2, 4] {
        for yes in [true, false] {
            let mut g = game_n(seats);
            let c = put(&mut g, 0, "Combat Celebrant");
            let bears = put(&mut g, 0, "Grizzly Bears");
            declare(&mut g, &[c, bears]);
            assert_eq!(g.pending, Pending::Decide(0), "{seats} seats: asked at once");
            assert_eq!(from_source(&g, c), 0, "nothing on the stack yet");
            act(&mut g, if yes { Action::Yes } else { Action::No });
            assert_eq!(g.pending, Pending::Priority(0));
            assert_eq!(
                from_source(&g, c),
                usize::from(yes),
                "{seats} seats: \"when you do\""
            );
            settle(&mut g);
            assert_eq!(o(&g, bears).tapped, !yes);
            assert!(o(&g, c).tapped);
        }
    }
}

/// CR 701.43a: "To exert a permanent, you choose to have it not untap during your next untap step."
/// Combat Celebrant, 2017-04-18: under another player's control it untaps during their untap step.
#[test]
fn an_exerted_permanent_stays_tapped_only_in_the_exerting_players_untap_step() {
    for seats in [2, 4] {
        for name in ["Combat Celebrant", "Arena of Glory"] {
            let mut g = game_n(seats);
            let c = put(&mut g, 0, name);
            if name == "Arena of Glory" {
                act(&mut g, Action::Activate(c, 0));
            } else {
                declare(&mut g, &[c]);
                run(&mut g, yes_or_first);
            }
            assert!(o(&g, c).tapped);
            g.objects[c.0 as usize].controller = 1;
            turn_of(&mut g, 4, 1);
            assert!(
                !o(&g, c).tapped,
                "{name}, {seats} seats: it isn't seat 1's untap step it misses"
            );
            // Back with the player who exerted it, before their next untap step.
            g.objects[c.0 as usize].controller = 0;
            g.objects[c.0 as usize].tapped = true;
            turn_of(&mut g, 3 + seats as u32, 0);
            assert!(o(&g, c).tapped, "{name}, {seats} seats: still exerted");
            turn_of(&mut g, 3 + 2 * seats as u32, 0);
            assert!(!o(&g, c).tapped, "{name}, {seats} seats: only the next one");
        }
    }
}

// ---- 6. Scry 0 ----

/// CR 701.22b: "If a player is instructed to scry 0, no scry event occurs. Abilities that trigger
/// whenever a player scries won't trigger."
#[test]
fn scry_zero_is_not_a_scry() {
    for seats in [2, 4] {
        for x in [0, 1] {
            let mut g = game_n(seats);
            let m = put(&mut g, 0, "Matoya, Archon Elder"); // "Whenever you scry or surveil, draw a card."
            put(&mut g, 0, "Sol Ring");
            put(&mut g, 0, "Sol Ring");
            let c = hand(&mut g, 0, "Kozilek's Command");
            act(&mut g, Action::CastModal(c, 0));
            let mut drawn = 0;
            run(&mut g, |g| {
                drawn = drawn.max(from_source(g, m));
                let l = g.legal_actions();
                let want = [Action::Amount(x), Action::Target(Target::Player(0))];
                want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
            });
            // The mode's own card, and Matoya's for a real scry.
            assert_eq!(g.players[0].hand.len(), 1 + x as usize, "{seats} seats, X = {x}");
        }
    }
}

// ---- 7. "It enters with a finality counter" ----

/// Storied Veteran: "You may cast this card from your graveyard. If you do, it enters with a finality
/// counter on it." Countered, it's a new object later (CR 400.7), cast from the hand with none.
#[test]
fn a_countered_graveyard_cast_leaves_no_finality_behind() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let v = graveyard(&mut g, 0, "Storied Veteran");
        act(&mut g, Action::CastFromGraveyard(v));
        zap(&mut g, "Counterspell", v, first);
        assert_eq!(zone(&g, v), Zone::Graveyard);
        g.move_card(v, Zone::Hand);
        untap_basics(&mut g);
        cast_with(&mut g, v, first);
        assert_eq!(zone(&g, v), Zone::Battlefield);
        assert!(!o(&g, v).finality, "{seats} seats");
        // From the graveyard again: with one.
        g.move_card(v, Zone::Graveyard);
        untap_basics(&mut g);
        act(&mut g, Action::CastFromGraveyard(v));
        settle(&mut g);
        assert!(o(&g, v).finality, "{seats} seats");
    }
}

/// Meathook Massacre II returns a creature with a finality counter; bounced and cast again it's a new
/// object (CR 400.7) without one.
#[test]
fn a_returned_creature_cast_again_has_no_finality_counter() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        put(&mut g, 0, "Meathook Massacre II");
        let bears = put(&mut g, 0, "Grizzly Bears");
        zap(&mut g, "Lightning Bolt", bears, yes_or_first);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
        assert!(o(&g, bears).finality);
        zap(&mut g, "Unsummon", bears, first);
        assert_eq!(zone(&g, bears), Zone::Hand);
        untap_basics(&mut g);
        cast_with(&mut g, bears, first);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
        assert!(!o(&g, bears).finality, "{seats} seats");
    }
}

// ---- 8. Curses on a player who left ----

/// CR 704.5m: "If an Aura is attached to an illegal object or player, or is not attached to an object
/// or player, that Aura is put into its owner's graveyard." A player who left is no player to enchant.
#[test]
fn a_curse_on_a_player_who_left_goes_to_the_graveyard() {
    let mut g = game_n(4);
    let gone = put(&mut g, 0, "Curse of Opulence");
    let stays = put(&mut g, 1, "Curse of Opulence");
    g.objects[gone.0 as usize].enchanted_player = Some(2);
    g.objects[stays.0 as usize].enchanted_player = Some(3);
    g.players[2].life = 0;
    drive(&mut g, Step::Main2, first);
    assert!(g.players[2].lost);
    assert_eq!(zone(&g, gone), Zone::Graveyard);
    assert!(g.players[0].graveyard.contains(&gone));
    assert_eq!(
        zone(&g, stays),
        Zone::Battlefield,
        "that player is still in the game"
    );
}

/// Two players: nothing changes for a curse on a player still in the game.
#[test]
fn a_curse_on_a_player_still_in_the_game_stays() {
    let mut g = game2();
    let c = put(&mut g, 0, "Curse of Opulence");
    g.objects[c.0 as usize].enchanted_player = Some(1);
    drive(&mut g, Step::Main2, first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
}

// ---- 9. Returning this card from the graveyard ----

/// CR 400.7: "An object that moves from one zone to another becomes a new object with no memory of, or
/// relation to, its previous existence." Endless Cockroaches' trigger can't find a card that left the
/// graveyard and came back.
#[test]
fn a_dies_trigger_returns_only_the_object_that_died() {
    for seats in [2, 4] {
        for moved in [false, true] {
            let mut g = game_n(seats);
            let c = put(&mut g, 0, "Endless Cockroaches");
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            act(&mut g, Action::Cast(bolt));
            act(&mut g, Action::Target(obj(c)));
            pass_until(&mut g, |g| g.items.iter().any(|i| i.source == c));
            assert_eq!(zone(&g, c), Zone::Graveyard);
            if moved {
                g.move_card(c, Zone::Exile);
                g.move_card(c, Zone::Graveyard);
            }
            settle(&mut g);
            let want = if moved { Zone::Graveyard } else { Zone::Hand };
            assert_eq!(zone(&g, c), want, "{seats} seats, moved {moved}");
        }
    }
}

// ---- 10. Furious Forebear ----

/// Furious Forebear, 2025-04-04: "If Furious Forebear dies at the same time as one or more creatures
/// you control, its ability won't trigger." It has to be in the graveyard already.
#[test]
fn furious_forebear_ignores_creatures_that_die_with_it() {
    for seats in [2, 4] {
        for forebear_first in [true, false] {
            let mut g = game_n(seats);
            let names = ["Furious Forebear", "Grizzly Bears"];
            let order = if forebear_first { [0, 1] } else { [1, 0] };
            let both = order.map(|i| put(&mut g, 0, names[i]));
            let f = both[usize::from(!forebear_first)];
            let mut asked = 0;
            let mut answer = |g: &Game| {
                if let Some(Decision::MayPay { .. }) = g.decision {
                    asked += 1;
                    return Action::No;
                }
                first(g)
            };
            cast(&mut g, "Damnation", &mut answer);
            assert!(both.iter().all(|&c| zone(&g, c) == Zone::Graveyard));
            let later = put(&mut g, 0, "Runeclaw Bear");
            zap(&mut g, "Lightning Bolt", later, &mut answer);
            assert_eq!(zone(&g, f), Zone::Graveyard);
            assert_eq!(
                asked, 1,
                "{seats} seats, first {forebear_first}: only the later one"
            );
        }
    }
}

// ---- 11. Adventure halves ----

/// CR 716.3b: "While on the stack as an Adventure, the spell has only its alternative
/// characteristics." Boulder Rush is an instant that targets only Zada.
#[test]
fn an_adventure_half_is_an_instant_or_sorcery_spell() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let zada = put(&mut g, 0, "Zada, Hedron Grinder");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let k = hand(&mut g, 0, "Rimrock Knight // Boulder Rush");
        act(&mut g, Action::CastOmen(k));
        run(&mut g, pick(vec![Target::Object(zada)]));
        assert_eq!(g.power(zada), 5, "{seats} seats");
        assert_eq!(g.power(bears), 4, "{seats} seats: copied for the other creature");
    }
}

/// CR 716.3b: Take a Glance is neither legendary nor a creature, though Bilbo Baggins is both.
#[test]
fn an_adventure_half_is_not_the_creature_card() {
    for seats in [2, 4] {
        for half in [true, false] {
            let mut g = game_n(seats);
            let doctor = put(&mut g, 0, "The Sixth Doctor");
            let b = hand(&mut g, 0, "Bilbo Baggins, Burglar // Take a Glance");
            act(
                &mut g,
                if half {
                    Action::CastOmen(b)
                } else {
                    Action::Cast(b)
                },
            );
            assert_eq!(
                from_source(&g, doctor),
                usize::from(!half),
                "{seats} seats, half {half}"
            );
        }
    }
}

// ---- 12. A villainous choice for several players ----

/// CR 701.55d: "If more than one player is instructed to face a villainous choice, the entire process
/// described in rule 701.55a is performed for each of those players one at a time in APNAP order."
#[test]
fn a_villainous_choice_is_faced_in_apnap_order() {
    for (seats, turn, active, order) in [
        (4, 3, 0, vec![1, 2, 3]),
        (4, 5, 2, vec![2, 3, 1]),
        (4, 6, 3, vec![3, 1, 2]),
        (2, 4, 1, vec![1]),
    ] {
        let mut g = game_n(seats);
        if turn > 3 {
            turn_of(&mut g, turn, active);
        }
        for q in 0..seats {
            hand(&mut g, q, "Plains");
        }
        let c = hand(&mut g, 0, "Sycorax Commander");
        g.move_card(c, Zone::Battlefield);
        let mut asked = Vec::new();
        run(&mut g, |g| {
            if let Some(Decision::LpPbAsk {
                player,
                why: LpPbWhy::VillainousChoice,
                ..
            }) = g.decision
            {
                asked.push(player);
            }
            first(g)
        });
        assert_eq!(asked, order, "seat {active} active");
    }
}

/// How many of `d`'s abilities ask "you may" before they search a library: `may(...)` around the
/// search, or `Effect::MayContinue` before it.
fn asks_before_searching(d: &bolt_core::CardDef) -> usize {
    let searches = |e: &[bolt_core::Effect]| {
        let s = format!("{e:?}");
        s.contains("Search") || s.contains("FromLibrary")
    };
    let mut all: Vec<&bolt_core::Ability> = d.spell.iter().chain(&d.kicked_spell).chain(&d.modes).collect();
    all.extend(d.triggers.iter().map(|t| &t.ability));
    all.extend(d.activated.iter().map(|a| &a.ability));
    all.extend(d.loyalty_abilities.iter().map(|(_, a)| a));
    all.extend(d.omen.iter().map(|o| &o.spell));
    let asks = |a: &&bolt_core::Ability| {
        let after = a
            .effects
            .iter()
            .position(|e| *e == bolt_core::Effect::MayContinue);
        (a.optional && searches(&a.effects)) || after.is_some_and(|k| searches(&a.effects[k + 1..]))
    };
    let back = d.back.as_ref().map_or(0, |b| asks_before_searching(b));
    all.into_iter().filter(asks).count() + back
}

/// CR 701.23a: "To search for a card in a zone, look at all cards in that zone (even if it's a hidden
/// zone) and find a card that matches the given description." Declining a "may search" does neither. Every implemented card with those words either asks first, or is listed in
/// `MAY_SEARCH`. A new card failing here: put `may(...)` around its search if the whole ability is
/// "you may search", else add its name to `MAY_SEARCH` (engine/bolt-core/src/game/w4c_bugs5.rs).
#[test]
fn every_may_search_card_can_be_declined() {
    use bolt_core::game::w4c_bugs5::MAY_SEARCH;
    // Asked with a question of their own (`Decision::TemptOffer`).
    const OWN_QUESTION: &[&str] = &["Tempt with Discovery"];
    let mut missing = Vec::new();
    let mut seen = Vec::new();
    for code in ["FDN", "TDM", "BLC", "CMD"] {
        let s = set(code).unwrap();
        for (k, o) in s.oracle.iter().enumerate() {
            let c = s.card_number(k);
            let faces = [
                Some(&o.oracle_text),
                o.omen.as_ref().map(|f| &f.oracle_text),
                o.back.as_ref().map(|f| &f.oracle_text),
                o.split.as_ref().map(|f| &f.oracle_text),
            ];
            let times: usize = faces
                .into_iter()
                .flatten()
                .flatten()
                .map(|t| t.to_lowercase().matches("may search").count())
                .sum();
            if times == 0 || !s.is_supported(c) {
                continue;
            }
            let name = o.name.as_str();
            seen.push(name);
            let listed = MAY_SEARCH.contains(&name) || OWN_QUESTION.contains(&name);
            if !listed && asks_before_searching(&s.defs[c]) < times {
                missing.push(format!("{code}: {name}"));
            }
        }
    }
    assert!(missing.is_empty(), "not in MAY_SEARCH: {missing:#?}");
    // A misspelled or renamed entry would do nothing.
    for name in MAY_SEARCH {
        assert!(
            seen.contains(name),
            "{name} is in MAY_SEARCH, but no such card may search"
        );
    }
}
