//! Push 4 core, lane bugs83: a prototype card cast by an effect may be prototyped. Engine in
//! bolt-core/src/game/w4c_bugs83.rs. Helpers copied from w4_c_freecast2.rs.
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
    Action, CommanderOptions, Decision, Game, Keywords, LpPbWhy, ObjId, Pending, Step, Target, Zone,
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

/// Passes until something is asked, a window opens or the stack is empty.
fn until_asked(g: &mut Game) {
    while matches!(g.pending, Pending::Priority(_)) && !(g.items.is_empty() && g.triggered.is_empty()) {
        act(g, Action::PassPriority);
    }
}

const KNIGHT: &str = "Foulmire Knight // Profane Insight"; // {B}, {2}{B} instant
const BIRGI: &str = "Birgi, God of Storytelling // Harnfel, Horn of Bounty"; // {2}{R}, {4}{R} artifact

/// `p`'s cards in the open window, sorted.
fn offered(g: &Game) -> Vec<Action> {
    let mut v = g.legal_actions();
    v.retain(|a| *a != Action::PassPriority);
    v.sort_by_key(|a| format!("{a:?}"));
    v
}

fn sorted(mut v: Vec<Action>) -> Vec<Action> {
    v.sort_by_key(|a| format!("{a:?}"));
    v
}

/// Casts `name` (no targets) from seat 0's hand, up to the free-cast window it opens.
fn window_of(g: &mut Game, name: &str) {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    until_asked(g);
    assert_eq!(g.pending, Pending::FreeCast(0), "{name}");
}

fn tap_out(g: &mut Game, p: usize) {
    for x in g.battlefield.clone() {
        if g.obj(x).controller == p && g.types_of(x).land {
            g.objects[x.0 as usize].tapped = true;
        }
    }
}

const HALVAR: &str = "Halvar, God of Battle // Sword of the Realms"; // {2}{W}{W}, {1}{W} Equipment

/// Lands tapped by casting with `a`, up to its targets.
fn pays(g: &Game, a: Action) -> usize {
    let mut h = g.clone();
    let before = tapped_lands(&h, 0);
    act(&mut h, a);
    let mut guard = 0;
    while matches!(h.pending, Pending::ChooseTarget(0)) {
        guard += 1;
        assert!(guard < 10);
        let first = h.legal_actions()[0];
        act(&mut h, first);
    }
    tapped_lands(&h, 0) - before
}

fn untap_lands(g: &mut Game) {
    for x in g.battlefield.clone() {
        if g.types_of(x).land {
            g.objects[x.0 as usize].tapped = false;
        }
    }
}

// ----- Prototype -----

const CUTTER: &str = "Cradle Clearcutter"; // {6} 3/6; prototype {2}{G} 1/3
const BATTALION: &str = "Skitterbeam Battalion"; // {9} 4/4; prototype {3}{R}{R} 2/2

fn proto(c: ObjId) -> Action {
    Action::CastAlternative(c)
}

/// Casts `c` prototyped; no mana is spent, and `p` controls a green 1/3 then.
fn cast_cutter_free(g: &mut Game, p: usize, c: ObjId) {
    let lands = tapped_lands(g, p);
    act(g, proto(c));
    settle(g);
    assert_eq!((zone(g, c), g.obj(c).controller), (Zone::Battlefield, p));
    assert_eq!((g.power(c), g.toughness(c)), (1, 3));
    assert!(g.colors_of(c)[4], "green");
    assert_eq!(tapped_lands(g, p), lands, "without paying its mana cost");
}

/// From hand, "a spell with mana value 5 or less" (or 3): only the prototype's mana cost counts for a
/// prototyped spell (CR 719.3a).
#[test]
fn a_cap_looks_at_the_prototypes_mana_value() {
    for n in [2, 4] {
        let mut g = multi(n);
        let cutter = hand(&mut g, 0, CUTTER);
        let battalion = hand(&mut g, 0, BATTALION);
        let mut five = g.clone();
        put(&mut g, n - 1, "Sol Ring");
        window_of(&mut g, "Sram's Expertise"); // 3 or less
        assert_eq!(offered(&g), vec![proto(cutter)]);
        cast_cutter_free(&mut g, 0, cutter);
        window_of(&mut five, "Rishkar's Expertise"); // 5 or less
        assert_eq!(offered(&five), sorted(vec![proto(cutter), proto(battalion)]));
        let lands = tapped_lands(&five, 0);
        act(&mut five, proto(battalion));
        settle(&mut five);
        assert_eq!((five.power(battalion), tapped_lands(&five, 0)), (2, lands));
        assert_eq!(zone(&five, cutter), Zone::Hand, "one spell");
    }
}

/// CR 702.85a, 719.4: cascade stops at a card by its own mana value, and it's cast either way.
#[test]
fn cascade_offers_both_ways() {
    for n in [2, 4] {
        let mut g = multi(n);
        let cutter = library(&mut g, 0, CUTTER);
        library(&mut g, 0, BATTALION); // 9: exiled on the way, whatever its prototype costs
        window_of(&mut g, "Maelstrom Wanderer"); // 8
        assert_eq!(offered(&g), sorted(vec![Action::Cast(cutter), proto(cutter)]));
        let mut whole = g.clone();
        let lands = tapped_lands(&g, 0);
        act(&mut g, proto(cutter));
        advance(&mut g, |g| zone(g, cutter) == Zone::Battlefield);
        assert_eq!((g.power(cutter), tapped_lands(&g, 0)), (1, lands));
        act(&mut whole, Action::Cast(cutter));
        advance(&mut whole, |g| zone(g, cutter) == Zone::Battlefield);
        assert_eq!((whole.power(cutter), tapped_lands(&whole, 0)), (3, lands));
    }
}

/// "You may cast it without paying its mana cost if that spell's mana value is 8 or less. If you don't, put
/// that card into your hand."
#[test]
fn a_card_over_the_cap_is_offered_prototyped_only() {
    for n in [2, 4] {
        let mut g = multi(n);
        let battalion = library(&mut g, 0, BATTALION);
        window_of(&mut g, "Breaching Dragonstorm");
        assert_eq!(offered(&g), vec![proto(battalion)]);
        let mut no = g.clone();
        act(&mut no, Action::PassPriority);
        settle(&mut no);
        assert_eq!(zone(&no, battalion), Zone::Hand);
        act(&mut g, proto(battalion));
        settle(&mut g);
        assert_eq!((zone(&g, battalion), g.power(battalion)), (Zone::Battlefield, 2));
    }
}

/// Any number of spells from among an opponent's cards (game/w3c_e.rs).
#[test]
fn villainous_wealth_casts_a_prototyped_spell() {
    for (n, x, whole) in [(2, 3, false), (4, 3, false), (2, 6, true), (4, 6, true)] {
        let mut g = multi(n);
        let q = n - 1;
        let cutter = library(&mut g, q, CUTTER);
        let wealth = hand(&mut g, 0, "Villainous Wealth");
        act(&mut g, Action::CastX(wealth, x));
        act(&mut g, Action::Target(Target::Player(q)));
        to_window(&mut g, vec![]);
        let v = offered(&g);
        assert_eq!(
            (v.contains(&proto(cutter)), v.contains(&Action::Cast(cutter))),
            (true, whole)
        );
        act(&mut g, proto(cutter));
        while matches!(g.pending, Pending::FreeCast(_)) {
            act(&mut g, Action::PassPriority);
        }
        settle(&mut g);
        assert_eq!(
            (g.obj(cutter).controller, g.power(cutter)),
            (0, 1),
            "{n} seats, X {x}"
        );
    }
}

/// Wild Evocation: "Otherwise, the player casts it without paying its mana cost if able."
#[test]
fn a_forced_cast_may_be_prototyped_and_costs_nothing() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Wild Evocation");
        let cutter = hand(&mut g, 1, CUTTER);
        advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(1)));
        assert_eq!(
            sorted(g.legal_actions()),
            sorted(vec![Action::Cast(cutter), proto(cutter)]),
            "no pass"
        );
        cast_cutter_free(&mut g, 1, cutter);
    }
}

/// Lasting permissions: Omniscience for cards in hand, Maralen for cards in exile, with her cap.
#[test]
fn a_free_permission_covers_the_prototype() {
    for n in [2, 4] {
        let mut g = multi(n);
        let cutter = hand(&mut g, 0, CUTTER);
        assert!(
            can(&g, proto(cutter)) && pays(&g, proto(cutter)) == 3,
            "for its cost"
        );
        tap_out(&mut g, 0);
        assert!(!castable(&g, cutter));
        put(&mut g, 0, "Omniscience");
        assert!(can(&g, Action::Cast(cutter)));
        cast_cutter_free(&mut g, 0, cutter);

        let q = n - 1;
        let mut g = multi(n);
        library(&mut g, q, "Forest");
        let cutter = library(&mut g, q, CUTTER);
        let maralen = hand(&mut g, 0, "Maralen, Fae Ascendant");
        act(&mut g, Action::Cast(maralen));
        run(&mut g, target_player(q));
        assert_eq!(zone(&g, cutter), Zone::Exile);
        assert!(!castable(&g, cutter), "one Elf Faerie");
        put(&mut g, 0, "Llanowar Elves");
        put(&mut g, 0, "Llanowar Elves");
        tap_out(&mut g, 0);
        assert!(can(&g, proto(cutter)) && !can(&g, Action::Cast(cutter)), "3");
        let mut six = g.clone();
        for _ in 0..3 {
            put(&mut six, 0, "Llanowar Elves");
        }
        assert!(can(&six, proto(cutter)) && can(&six, Action::Cast(cutter)), "6");
        cast_cutter_free(&mut g, 0, cutter);
    }
}

/// "You may play those cards": for the prototype's cost. Airbent: for {2} rather than its mana cost.
#[test]
fn an_exiled_card_is_cast_prototyped_for_its_cost() {
    for n in [2, 4] {
        let mut g = multi(n);
        let cutter = library(&mut g, 0, CUTTER);
        let lava = hand(&mut g, 0, "Commune with Lava");
        act(&mut g, Action::CastX(lava, 1));
        settle(&mut g);
        assert_eq!(zone(&g, cutter), Zone::Exile);
        assert_eq!(pays(&g, Action::Cast(cutter)), 6);
        assert_eq!(pays(&g, proto(cutter)), 3);
        act(&mut g, proto(cutter));
        settle(&mut g);
        assert_eq!((zone(&g, cutter), g.power(cutter)), (Zone::Battlefield, 1));
        // It's a {6} card again in exile (CR 719.4).
        untap_lands(&mut g);
        let lesson = hand(&mut g, 0, "Airbending Lesson");
        act(&mut g, Action::Cast(lesson));
        act(&mut g, Action::Target(Target::Object(cutter)));
        settle(&mut g);
        assert_eq!(zone(&g, cutter), Zone::Exile);
        untap_lands(&mut g);
        assert_eq!(pays(&g, Action::Cast(cutter)), 2);
        assert_eq!(pays(&g, proto(cutter)), 2);
        // Exiled with no permission: not at all.
        let other = g.add_card(0, cid(CUTTER), Zone::Exile);
        let buried = graveyard(&mut g, 0, CUTTER);
        assert!(!castable(&g, other) && !castable(&g, buried));
    }
}

/// Bolas's Citadel and Valgavoth: "pay life equal to its mana value rather than pay its mana cost".
#[test]
fn life_is_paid_for_the_prototypes_mana_value() {
    for n in [2, 4] {
        for citadel in [true, false] {
            let mut g = multi(n);
            let cutter = if citadel {
                put(&mut g, 0, "Bolas's Citadel");
                library(&mut g, 0, CUTTER)
            } else {
                put(&mut g, 0, "Valgavoth, Terror Eater");
                let c = put(&mut g, n - 1, CUTTER);
                murder(&mut g, c);
                assert_eq!(zone(&g, c), Zone::Exile);
                c
            };
            assert!(can(&g, Action::Cast(cutter)) && can(&g, proto(cutter)));
            let mut whole = g.clone();
            act(&mut whole, Action::Cast(cutter));
            settle(&mut whole);
            assert_eq!((life(&whole)[0], whole.power(cutter)), (34, 3));
            let mut poor = g.clone();
            poor.players[0].life = 5;
            assert!(!can(&poor, Action::Cast(cutter)) && can(&poor, proto(cutter)));
            poor.players[0].life = 2;
            assert!(!castable(&poor, cutter));
            cast_cutter_free(&mut g, 0, cutter);
            assert_eq!(life(&g)[0], 37, "{n} seats, citadel: {citadel}");
        }
    }
}
