//! Cards push 4, core lane counters2. Scripts in src/scripts/w4_c_counters2.rs. Helpers copied from
//! tests/w3_c_h.rs.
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
use bolt_core::W4cCounters2Ask;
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

fn rad(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.t8.rad[p].0).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

fn kinds(g: &Game, id: ObjId) -> i32 {
    g.obj(id).kind_counters
}

fn set_kinds(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].kind_counters = n;
}

#[test]
fn every_lane_w4_c_counters2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_COUNTERS2_SCRIPTED {
        supported(name);
    }
}

#[test]
fn marcus_grows_the_creature_that_hit_or_draws() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        put(&mut g, 0, "Marcus, Mutant Mayor");
        let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Llanowar Elves"));
        plus(&mut g, b, 1);
        g.objects[a.0 as usize].stun = 1; // another kind doesn't count
        let h = hands(&g);
        combat(&mut g, &[(a, q), (b, q)], first);
        assert_eq!((g.obj(a).counters, g.obj(b).counters), (1, 1));
        let mut want = h;
        want[0] += 1;
        assert_eq!(hands(&g), want);
    }
}

/// Attacks seat `q` with `c`, up to Marcus's trigger on the stack, and seat 0 blinks `c` in response.
fn hit_then_blink(g: &mut Game, c: ObjId, q: usize) {
    attack(g, &[(c, q)], first);
    let mut guard = 0;
    while g.items.is_empty() {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    zap(g, "Cloudshift", c, first);
}

/// CR 400.7, 608.2h: the creature that hit is gone; what it last had counts, and its card's new
/// object gets nothing.
#[test]
fn marcus_remembers_a_blinked_creature_as_it_was() {
    for (n, q) in [(2, 1), (4, 2)] {
        for (had, cards) in [(1, 1), (0, 0)] {
            let mut g = multi(n);
            put(&mut g, 0, "Marcus, Mutant Mayor");
            let bear = put(&mut g, 0, "Grizzly Bears");
            plus(&mut g, bear, had);
            let before = hands(&g)[0];
            hit_then_blink(&mut g, bear, q);
            assert_eq!((g.obj(bear).zone, g.obj(bear).counters), (Zone::Battlefield, 0));
            assert_eq!(hands(&g)[0], before + cards);
        }
    }
}

#[test]
fn geometric_nexus_stores_every_players_spells() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 0, "Geometric Nexus");
        let foe = put(&mut g, 1, "Serra Angel");
        zap(&mut g, "Murder", foe, first);
        assert_eq!(kinds(&g, x), 3);
        cast(&mut g, "Grizzly Bears", first);
        assert_eq!(kinds(&g, x), 3, "instants and sorceries only");
        let q = n - 1;
        let bolt = hand(&mut g, q, "Lightning Bolt");
        while g.pending != Pending::Priority(q) {
            act(&mut g, Action::PassPriority);
        }
        cast_with(&mut g, bolt, pick(vec![Target::Player(0)]));
        assert_eq!(kinds(&g, x), 4);
        if n == 4 {
            continue;
        }
        turn_of(&mut g, 5, 0);
        act(
            &mut g,
            Action::ActivateX {
                id: x,
                n: 0,
                victim: None,
                x: 4,
            },
        );
        settle(&mut g);
        let t = tokens(&g, 0, "Fractal");
        assert_eq!((kinds(&g, x), t.len(), g.power(t[0])), (0, 1, 4));
    }
}

#[test]
fn trenzalore_clocktower_needs_twelve_counters_and_a_time_lord() {
    let mut g = game2();
    let c = put(&mut g, 0, "Trenzalore Clocktower");
    act(&mut g, Action::Activate(c, 0));
    assert_eq!((g.obj(c).time_counters, g.players[0].pool.len()), (1, 1));
    g.objects[c.0 as usize].tapped = false;
    g.objects[c.0 as usize].time_counters = 12;
    assert!(!can(&g, Action::Activate(c, 1)), "no Time Lord");
    put(&mut g, 0, "The Fifth Doctor");
    g.objects[c.0 as usize].time_counters = 11;
    assert!(!can(&g, Action::Activate(c, 1)), "eleven");
    g.objects[c.0 as usize].time_counters = 12;
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Grizzly Bears");
    let lib = g.players[0].library.len();
    activate(&mut g, c, 1, first);
    assert_eq!((g.obj(c).zone, g.players[0].hand.len()), (Zone::Exile, 7));
    assert_eq!(g.players[0].library.len(), lib + 2 - 7);
    assert_ne!(g.obj(dead).zone, Zone::Graveyard);
}

#[test]
fn lavabrink_floodgates_burst_at_three() {
    for n in [2, 4] {
        let mut g = multi(n);
        let f = put(&mut g, 0, "Lavabrink Floodgates");
        let (small, big) = (put(&mut g, 0, "Serra Angel"), put(&mut g, n - 1, "Grizzly Bears"));
        let mut t = g.turn;
        // Each player in turn: put, put, remove, put, put.
        for (k, want) in [(0u8, 1), (0, 2), (1, 1), (0, 2)] {
            t += 1;
            let q = (t as usize - 3) % n;
            let mut asked = vec![];
            turn_with(&mut g, t, q, |g| {
                if can(g, Action::No) {
                    asked.push(g.pending);
                    Action::Mode(k)
                } else {
                    first(g)
                }
            });
            assert_eq!(
                (kinds(&g, f), asked),
                (want, vec![Pending::Decide(q)]),
                "that player decides"
            );
        }
        assert_eq!(g.obj(small).zone, Zone::Battlefield);
        t += 1;
        turn_of(&mut g, t, (t as usize - 3) % n);
        let z = |x| g.obj(x).zone;
        assert_eq!(
            (z(f), z(small), z(big)),
            (Zone::Graveyard, Zone::Graveyard, Zone::Graveyard)
        );
    }
}

/// CR 400.7: a Floodgates that left and came back is a new object the old trigger can't find.
#[test]
fn lavabrink_floodgates_blinked_in_response_get_no_counter() {
    for n in [2, 4] {
        let mut g = multi(n);
        let f = put(&mut g, 0, "Lavabrink Floodgates");
        set_kinds(&mut g, f, 2);
        advance(&mut g, |g| g.turn == 4 && !g.items.is_empty());
        let mut guard = 0;
        while g.pending != Pending::Priority(0) {
            guard += 1;
            assert!(guard < 10, "stuck at {:?}", g.pending);
            act(&mut g, Action::PassPriority);
        }
        zap(&mut g, "Ghostly Flicker", f, |g| {
            assert!(!matches!(g.pending, Pending::Decide(_)), "asked {:?}", g.decision);
            first(g)
        });
        assert_eq!((g.obj(f).zone, kinds(&g, f)), (Zone::Battlefield, 0));
    }
}

#[test]
fn pucas_covenant_returns_another_cheap_enough_card_once() {
    let mut g = game2();
    put(&mut g, 0, "Puca's Covenant");
    let (a, b, c) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Grizzly Bears"),
    );
    let (elf, angel) = (
        graveyard(&mut g, 0, "Llanowar Elves"),
        graveyard(&mut g, 0, "Serra Angel"),
    );
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    plus(&mut g, a, 2);
    g.objects[b.0 as usize].stun = 2;
    plus(&mut g, c, 5);
    let mut offered = vec![];
    zap(&mut g, "Murder", a, |g| {
        if !object_targets(g).is_empty() {
            offered = object_targets(g);
            return Action::Target(obj(elf));
        }
        no_or_first(g)
    });
    assert_eq!(
        offered,
        vec![elf],
        "not itself, not too costly, not an instant ({angel:?}, {bolt:?})"
    );
    assert_eq!(g.obj(elf).zone, Zone::Graveyard, "declined");
    zap(&mut g, "Murder", b, |g| {
        if can(g, Action::Target(obj(elf))) {
            Action::Target(obj(elf))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(elf).zone, Zone::Hand, "declining didn't use it");
    zap(&mut g, "Murder", c, |g| {
        assert!(!can(g, Action::Yes), "once each turn");
        first(g)
    });
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
}

#[test]
fn era_of_innovation_buys_energy_and_cards() {
    let mut g = game2();
    let e = put(&mut g, 0, "Era of Innovation");
    cast(&mut g, "Sol Ring", no_or_first);
    assert_eq!(g.players[0].energy, 0);
    cast(&mut g, "Sol Ring", yes_or_first);
    assert_eq!(g.players[0].energy, 2);
    let mut asked = false;
    cast(&mut g, "Grizzly Bears", |g| {
        asked = true;
        first(g)
    });
    assert!(!asked, "neither an artifact nor an Artificer");
    assert!(!can(&g, Action::Activate(e, 0)));
    g.players[0].energy = 6;
    let h = g.players[0].hand.len();
    activate(&mut g, e, 0, first);
    assert_eq!(
        (g.players[0].energy, g.players[0].hand.len(), g.obj(e).zone),
        (0, h + 3, Zone::Graveyard)
    );
}

#[test]
fn mizzix_learns_from_bigger_spells_and_discounts_them() {
    let mut g = game2();
    put(&mut g, 0, "Mizzix of the Izmagnus");
    let bolt = |g: &mut Game| {
        let b = hand(g, 0, "Lightning Bolt");
        cast_with(g, b, pick(vec![Target::Player(1)]));
    };
    bolt(&mut g);
    assert_eq!(g.grpd.experience[..2], [1, 0]);
    bolt(&mut g);
    assert_eq!(g.grpd.experience[0], 1, "one isn't greater than one");
    let tapped = |g: &Game| g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    let foe = put(&mut g, 1, "Serra Angel");
    zap(&mut g, "Murder", foe, first);
    assert_eq!((tapped(&g), g.grpd.experience[0]), (2, 2), "{{1}} less");
    cast(&mut g, "Serra Angel", first);
    assert_eq!(tapped(&g), 5, "a creature spell costs the same");
}

/// The half of a card cast as a sorcery is a sorcery spell (CR 715.3b); the creature isn't.
#[test]
fn mizzix_discounts_the_sorcery_half_of_a_creature_card() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Mizzix of the Izmagnus");
        g.grpd.experience[0] = 1;
        let tapped = |g: &Game| g.permanents(0).filter(|&x| g.obj(x).tapped).count();
        let giant = hand(&mut g, 0, "Beanstalk Giant // Fertile Footsteps");
        act(&mut g, Action::CastOmen(giant));
        assert_eq!(tapped(&g), 2, "{{2}}{{G}}, {{1}} less");
        settle(&mut g);
        assert_eq!(g.grpd.experience[0], 2);
        untap_basics(&mut g);
        let before = tapped(&g);
        act(&mut g, Action::Cast(giant));
        assert_eq!(tapped(&g) - before, 7, "the creature costs the same");
    }
}

#[test]
fn behemoth_pays_a_permanents_mana_value_to_destroy_it() {
    for yes in [true, false] {
        let mut g = game2();
        let b = cast(&mut g, "Behemoth of Vault 0", first);
        assert_eq!(g.players[0].energy, 4);
        let foe = put(&mut g, 1, "Grizzly Bears");
        zap(&mut g, "Murder", b, |g| {
            if can(g, Action::Target(obj(foe))) {
                Action::Target(obj(foe))
            } else if yes {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        let want = if yes {
            (2, Zone::Graveyard)
        } else {
            (4, Zone::Battlefield)
        };
        assert_eq!((g.players[0].energy, g.obj(foe).zone), want);
    }
    let mut g = game2();
    let b = put(&mut g, 0, "Behemoth of Vault 0");
    let foe = put(&mut g, 1, "Serra Angel");
    g.players[0].energy = 4;
    zap(&mut g, "Murder", b, |g| {
        assert!(!can(g, Action::Yes), "five energy needed");
        Action::Target(obj(foe))
    });
    assert_eq!(g.obj(foe).zone, Zone::Battlefield);
}

#[test]
fn gatewatch_beacon_hands_out_its_loyalty() {
    let mut g = game2();
    let b = cast(&mut g, "Gatewatch Beacon", first);
    assert_eq!(kinds(&g, b), 3);
    cast(&mut g, "Grizzly Bears", |_| panic!("not a planeswalker"));
    let c = cast(&mut g, "Chandra, Legacy of Fire", yes_or_first);
    let l = g.obj(c).loyalty;
    assert_eq!(kinds(&g, b), 2);
    let mut g = game2();
    let b = cast(&mut g, "Gatewatch Beacon", first);
    let c = cast(&mut g, "Chandra, Legacy of Fire", no_or_first);
    assert_eq!((kinds(&g, b), g.obj(c).loyalty), (3, l - 1));
    set_kinds(&mut g, b, 0);
    let w = hand(&mut g, 0, "Liliana, Death Wielder");
    untap_basics(&mut g);
    cast_with(&mut g, w, |_| panic!("no loyalty counters left"));
}

// ---- counters put, and by whom (game/w4c_counters2.rs) ----

/// What the lane's own question asks now, if that's what's being decided.
fn asked(g: &Game) -> Option<W4cCounters2Ask> {
    match g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cCounters2(ask),
            ..
        }) => Some(ask),
        _ => None,
    }
}

/// Passes until seat `q` has priority with nothing on the stack.
fn to_seat(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// Seat `q`'s High Sentinels of Arashin `by` puts a +1/+1 counter on `t`; how many questions of the
/// lane's own followed, each answered `yes` or not.
fn grow(g: &mut Game, q: usize, by: ObjId, t: ObjId, yes: bool) -> usize {
    to_seat(g, q);
    act(g, Action::Activate(by, 0));
    act(g, Action::Target(obj(t)));
    counting(g, yes)
}

/// Resolves everything; how many of the lane's own questions came up.
fn counting(g: &mut Game, yes: bool) -> usize {
    let mut n = 0;
    run(g, |g| {
        if asked(g) == Some(W4cCounters2Ask::PutSame) {
            n += 1;
        }
        if yes {
            yes_or_first(g)
        } else {
            no_or_first(g)
        }
    });
    n
}

/// Answers `want` in order as each becomes legal, else the first legal action.
fn answers(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut left = want;
    move |g: &Game| {
        let l = g.legal_actions();
        if left.first().is_some_and(|a| l.contains(a)) {
            left.remove(0)
        } else {
            l[0]
        }
    }
}

fn counter_words(g: &Game, id: ObjId) -> Keywords {
    g.obj(id).keyword_counters
}

const SENTINELS: &str = "High Sentinels of Arashin";
const MARVEL: &str = "Captain Marvel, Apex Avenger";

#[test]
fn captain_marvel_copies_what_you_put_on_others() {
    for n in [2, 4] {
        let q = if n == 4 { 2 } else { 1 };
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let foe = put(&mut g, q, "Serra Angel");
        let (mine, theirs) = (put(&mut g, 0, SENTINELS), put(&mut g, q, SENTINELS));
        let cap = put(&mut g, 0, MARVEL);
        assert_eq!(grow(&mut g, 0, mine, bear, true), 1);
        assert_eq!((g.obj(bear).counters, g.obj(cap).counters), (1, 1));
        // Anyone's creature, and "you may".
        assert_eq!(grow(&mut g, 0, mine, foe, false), 1);
        assert_eq!((g.obj(foe).counters, g.obj(cap).counters), (1, 1));
        // Not Captain Marvel, not a Kree, and not counters an opponent puts.
        assert_eq!(grow(&mut g, 0, mine, cap, true), 0);
        assert_eq!(g.obj(cap).counters, 2);
        let kree = put(&mut g, q, MARVEL);
        assert_eq!(grow(&mut g, 0, mine, kree, true), 0);
        // The opponent's own Captain Marvel sees it: seat `q` put that one.
        assert_eq!(grow(&mut g, q, theirs, foe, true), 1);
        assert_eq!((g.obj(cap).counters, g.obj(kree).counters), (2, 2));
    }
}

#[test]
fn captain_marvel_copies_the_kind_and_the_number() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 1, "Colossal Dreadmaw");
    plus(&mut g, foe, 1);
    let cap = put(&mut g, 0, MARVEL);
    // Three -1/-1 counters, on a creature that had a +1/+1 counter.
    let skin = hand(&mut g, 0, "Skinrender");
    cast_with(&mut g, skin, answers(vec![Action::Target(obj(foe)), Action::Yes]));
    assert_eq!((g.obj(foe).counters, g.obj(cap).counters), (-2, -3));
    // A keyword counter.
    untap_basics(&mut g);
    let curdle = hand(&mut g, 0, "Blood Curdle");
    let want = vec![Action::Target(obj(foe)), Action::Pick(bear), Action::Yes];
    cast_with(&mut g, curdle, answers(want));
    assert_eq!(g.obj(foe).zone, Zone::Graveyard);
    assert!(counter_words(&g, bear).has(Keywords::MENACE));
    assert!(counter_words(&g, cap).has(Keywords::MENACE));
    // Another menace counter on the same creature is put too, though it can't be told from the first.
    let foe = put(&mut g, 1, "Llanowar Elves");
    untap_basics(&mut g);
    let curdle = hand(&mut g, 0, "Blood Curdle");
    act(&mut g, Action::Cast(curdle));
    act(&mut g, Action::Target(obj(foe)));
    let mut asks = 0;
    run(&mut g, |g| {
        asks += usize::from(asked(g) == Some(W4cCounters2Ask::PutSame));
        answers(vec![Action::Pick(bear)])(g)
    });
    assert_eq!(asks, 1);
}

/// A keyword counter of a kind it already has, put by an ability on itself and by one with a target.
#[test]
fn captain_marvel_copies_a_second_keyword_counter() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mondrak = put(&mut g, 0, "Mondrak, Glory Dominus");
        let bear = put(&mut g, 0, "Grizzly Bears");
        g.objects[mondrak.0 as usize].keyword_counters = Keywords::INDESTRUCTIBLE;
        g.objects[bear.0 as usize].keyword_counters = Keywords::TRAMPLE;
        for _ in 0..2 {
            put(&mut g, 0, "Ornithopter");
        }
        let cap = put(&mut g, 0, MARVEL);
        let fodder = named(&g, 0, "Ornithopter");
        let way = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(*a, Action::ActivateWith(x, _, v) if x == mondrak && fodder.contains(&v)));
        act(&mut g, way.expect("Mondrak's ability"));
        let mut asks = 0;
        run(&mut g, |g| {
            asks += usize::from(asked(g) == Some(W4cCounters2Ask::PutSame));
            let l = g.legal_actions();
            let other = fodder.iter().map(|&x| Action::Pick(x)).find(|a| l.contains(a));
            other.unwrap_or_else(|| yes_or_first(g))
        });
        assert_eq!(asks, 1);
        assert_eq!(counter_words(&g, cap), Keywords::INDESTRUCTIBLE);
        untap_basics(&mut g);
        let rex = hand(&mut g, 0, "Titanoth Rex");
        act(&mut g, Action::Activate(rex, 0));
        run(&mut g, answers(vec![Action::Target(obj(bear)), Action::Yes]));
        assert!(counter_words(&g, cap).has(Keywords::TRAMPLE));
    }
}

#[test]
fn moving_proliferating_and_entering_put_counters() {
    let mut g = game2();
    let (bear, elf) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Llanowar Elves"));
    let grounds = put(&mut g, 0, "Nesting Grounds");
    let clasp = put(&mut g, 0, "Contagion Clasp");
    plus(&mut g, bear, 3);
    g.objects[bear.0 as usize].stun = 1;
    let cap = put(&mut g, 0, MARVEL);
    // One counter moved: it's put on the Elves, and nothing on the Bears.
    act(&mut g, Action::Activate(grounds, 0));
    act(&mut g, Action::Target(obj(bear)));
    act(&mut g, Action::Target(obj(elf)));
    let mut asks = 0;
    run(&mut g, |g| {
        asks += usize::from(asked(g).is_some());
        answers(vec![Action::Mode(0), Action::Yes])(g)
    });
    assert_eq!((g.obj(bear).counters, g.obj(elf).counters), (2, 1));
    assert_eq!((asks, g.obj(cap).counters), (1, 1));
    // Proliferate: both of the Bears' kinds are one event, copied together.
    act(&mut g, Action::Activate(clasp, 0));
    let mut asks = 0;
    let mut picked = false;
    run(&mut g, |g| {
        asks += usize::from(asked(g).is_some());
        let l = g.legal_actions();
        if !picked && l.contains(&Action::Pick(bear)) {
            picked = true;
            return Action::Pick(bear);
        }
        // Then no more permanents; and yes to Captain Marvel.
        if asked(g).is_some() {
            Action::Yes
        } else {
            *l.iter()
                .find(|a| matches!(a, Action::No | Action::Yes))
                .unwrap_or(&l[0])
        }
    });
    assert_eq!((g.obj(bear).counters, g.obj(bear).stun), (3, 2));
    assert_eq!((asks, g.obj(cap).counters, g.obj(cap).stun), (1, 2, 1));
    // Entering with counters (CR 122.6).
    untap_basics(&mut g);
    let ballista = hand(&mut g, 0, "Walking Ballista");
    act(&mut g, Action::CastX(ballista, 2));
    assert_eq!(counting(&mut g, true), 1);
    assert_eq!((g.obj(ballista).counters, g.obj(cap).counters), (2, 4));
}

#[test]
fn control_changes_blinks_copies_and_phasing_put_nothing() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let own = put(&mut g, 0, "Serra Angel");
    for c in [bear, elf, own] {
        plus(&mut g, c, 2);
    }
    let cap = put(&mut g, 0, MARVEL);
    zap_with(&mut g, "Claim the Firstborn", elf, 0);
    assert_eq!((g.obj(elf).controller, g.obj(elf).counters), (0, 2));
    zap_with(&mut g, "Cloudshift", own, 0);
    assert_eq!((g.obj(own).zone, g.obj(own).counters), (Zone::Battlefield, 0));
    zap_with(&mut g, "Cackling Counterpart", bear, 0);
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
    assert_eq!(g.obj(cap).counters, 0);
    // The counter is put before it phases out; phasing in with its counters puts none.
    zap_with(&mut g, "Slip Out the Back", bear, 1);
    assert!(g.phased_out_now(bear));
    assert_eq!(g.obj(bear).counters, 3);
    let before = g.obj(cap).counters;
    let mut asks = 0;
    turn_with(&mut g, 5, 0, |g| {
        asks += usize::from(asked(g).is_some());
        first(g)
    });
    assert!(!g.phased_out_now(bear));
    assert_eq!((asks, g.obj(bear).counters, g.obj(cap).counters), (0, 3, before));
}

/// `zap`, and how many of the lane's questions it raised (answered no).
fn zap_with(g: &mut Game, spell: &str, t: ObjId, asks: usize) {
    untap_basics(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(t)));
    assert_eq!(counting(g, false), asks, "{spell}");
}

#[test]
fn the_thing_grows_and_doubles() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        g.objects[bear.0 as usize].stun = 2;
        let thing = put(&mut g, 0, "The Thing");
        zap(&mut g, "Honor", bear, first); // a noncreature spell, and a +1/+1 counter
        let want = vec![
            Action::Yes,
            Action::Target(obj(thing)),
            Action::Target(obj(bear)),
            Action::No,
        ];
        attack(&mut g, &[(thing, q)], answers(want));
        assert_eq!(g.obj(thing).counters, 8, "four, doubled");
        assert_eq!((g.obj(bear).counters, g.obj(bear).stun), (2, 4));
    }
    // No noncreature spell, and nothing paid.
    let mut g = game2();
    let thing = put(&mut g, 0, "The Thing");
    attack(&mut g, &[(thing, 1)], no_or_first);
    assert_eq!(g.obj(thing).counters, 0);
}

#[test]
fn bold_plagiarist_gets_what_opponents_put_on_their_own() {
    for n in [2, 4] {
        let q = if n == 4 { 2 } else { 1 };
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let foe = put(&mut g, q, "Serra Angel");
        let (mine, theirs) = (put(&mut g, 0, SENTINELS), put(&mut g, q, SENTINELS));
        let thief = put(&mut g, 0, "Bold Plagiarist");
        grow(&mut g, q, theirs, foe, true);
        assert_eq!((g.obj(foe).counters, g.obj(thief).counters), (1, 1));
        // Theirs on yours, and yours on theirs.
        grow(&mut g, q, theirs, bear, true);
        grow(&mut g, 0, mine, foe, true);
        assert_eq!((g.obj(foe).counters, g.obj(thief).counters), (2, 1));
        // "They put": their Vorinclex doubles both.
        put(&mut g, q, "Vorinclex, Monstrous Raider");
        grow(&mut g, q, theirs, foe, true);
        assert_eq!((g.obj(foe).counters, g.obj(thief).counters), (4, 5));
    }
}

#[test]
fn kros_shields_taps_and_goads() {
    for n in [2, 4] {
        let q = if n == 4 { 2 } else { 1 };
        let mut g = multi(n);
        let foe = put(&mut g, q, "Serra Angel");
        let other = put(&mut g, q, "Grizzly Bears");
        let mine = put(&mut g, 0, SENTINELS);
        let bear = put(&mut g, 0, "Llanowar Elves");
        put(&mut g, 0, "Kros, Defense Contractor");
        grow(&mut g, 0, mine, bear, true);
        assert!(!g.obj(bear).tapped, "a creature you don't control");
        grow(&mut g, 0, mine, other, true);
        assert!(g.obj(other).tapped && g.keywords(other).has(Keywords::TRAMPLE));
        assert!(g.goaded.iter().any(|e| e.0 == other && e.3 == 0));
        let turn = 3 + n as u32;
        turn_with(&mut g, turn, 0, pick(vec![obj(foe)]));
        assert_eq!(g.obj(foe).shield_counters, 1);
        assert!(g.obj(foe).tapped && g.keywords(foe).has(Keywords::TRAMPLE));
        assert!(!g.keywords(other).has(Keywords::TRAMPLE), "until your next turn");
    }
}

#[test]
fn blood_curdle_needs_no_choice_for_one_creature() {
    let mut g = game2();
    let foe = put(&mut g, 1, "Serra Angel");
    let bear = put(&mut g, 0, "Grizzly Bears");
    zap(&mut g, "Blood Curdle", foe, |g| panic!("asked {:?}", g.decision));
    assert_eq!(g.obj(foe).zone, Zone::Graveyard);
    assert!(g.keywords(bear).has(Keywords::MENACE));
}

#[test]
fn caves_of_androzani_stuns_adds_and_finds_a_doctor() {
    for n in [2, 4] {
        let q = if n == 4 { 2 } else { 1 };
        let mut g = multi(n);
        let (a, b) = (put(&mut g, q, "Serra Angel"), put(&mut g, q, "Grizzly Bears"));
        let mine = put(&mut g, 0, "Llanowar Elves");
        plus(&mut g, mine, 1);
        g.objects[mine.0 as usize].quest = 1;
        for c in [a, b] {
            g.objects[c.0 as usize].tapped = true;
        }
        let want = vec![Action::Target(obj(a)), Action::Target(obj(b))];
        let saga = cast(&mut g, "The Caves of Androzani", answers(want));
        assert_eq!((g.obj(a).stun, g.obj(b).stun), (2, 2));
        // II: one question for each permanent with counters, the Saga left out.
        let mut seen = Vec::new();
        turn_with(&mut g, 3 + n as u32, 0, |g| {
            let Some(Decision::LpPbAsk { source, .. }) = g.decision else {
                return first(g);
            };
            assert_eq!(asked(g), Some(W4cCounters2Ask::AnotherCounter));
            seen.push(source);
            if source == mine {
                assert_eq!(
                    g.legal_actions(),
                    vec![Action::Mode(0), Action::Mode(8), Action::No]
                );
                Action::Mode(8)
            } else if source == a {
                Action::Mode(2)
            } else {
                Action::No
            }
        });
        seen.sort_by_key(|x| x.0);
        assert_eq!(seen, [a, b, mine]);
        assert_eq!((g.obj(mine).counters, g.obj(mine).quest), (1, 2));
        assert_eq!(
            (g.obj(a).stun, g.obj(b).stun),
            (2, 1),
            "one each came off as they untapped"
        );
        let doctor = g.add_card(0, cid("The Fifth Doctor"), Zone::Library);
        turn_with(&mut g, 3 + 3 * n as u32, 0, |g| {
            let l = g.legal_actions();
            let find = Action::Pick(doctor);
            if l.contains(&find) {
                find
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(g.obj(doctor).zone, Zone::Hand);
        assert_eq!(g.obj(saga).zone, Zone::Graveyard);
    }
}

#[test]
fn enduring_scalelord_grows_with_your_others() {
    for n in [2, 4] {
        let q = if n == 4 { 2 } else { 1 };
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let foe = put(&mut g, q, "Serra Angel");
        let (mine, theirs) = (put(&mut g, 0, SENTINELS), put(&mut g, q, SENTINELS));
        let lord = put(&mut g, 0, "Enduring Scalelord");
        grow(&mut g, 0, mine, bear, true);
        assert_eq!(g.obj(lord).counters, 1);
        grow(&mut g, 0, mine, bear, false);
        grow(&mut g, 0, mine, foe, true);
        assert_eq!(g.obj(lord).counters, 1);
        grow(&mut g, 0, mine, lord, true);
        assert_eq!(g.obj(lord).counters, 2, "another creature");
        grow(&mut g, q, theirs, bear, true);
        assert_eq!(g.obj(lord).counters, 3, "whoever puts them");
    }
}

#[test]
fn venerated_loxodon_thanks_its_convokers() {
    let mut g = game_with(2, 0);
    for _ in 0..3 {
        put(&mut g, 0, "Plains");
    }
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Serra Angel"));
    let c = hand(&mut g, 0, "Venerated Loxodon");
    act(&mut g, Action::Cast(c));
    let late = put(&mut g, 0, "Llanowar Elves");
    settle(&mut g);
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    assert_eq!([a, b, late, c].map(|x| g.obj(x).counters), [1, 1, 0, 0]);
}

#[test]
fn familys_favor_shields_then_draws() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        put(&mut g, 0, "Family's Favor");
        let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Serra Angel"));
        let cards = hands(&g)[0];
        attack(&mut g, &[(a, q), (b, q)], pick(vec![obj(a)]));
        assert_eq!((g.obj(a).shield_counters, g.obj(b).shield_counters), (1, 0));
        drive(&mut g, Step::Main2, first);
        assert_eq!(g.obj(a).shield_counters, 0);
        assert_eq!(hands(&g)[0], cards + 1);
        // "Until end of turn": next turn only the other creature, which gets the shield now, draws.
        turn_of(&mut g, 3 + n as u32, 0);
        let cards = hands(&g)[0];
        g.objects[a.0 as usize].shield_counters = 1;
        attack(&mut g, &[(a, q), (b, q)], pick(vec![obj(b)]));
        drive(&mut g, Step::Main2, first);
        assert_eq!((g.obj(a).shield_counters, g.obj(b).shield_counters), (1, 0));
        assert_eq!(hands(&g)[0], cards + 1);
    }
}

#[test]
fn familys_favor_draws_nothing_without_a_shield() {
    let mut g = game2();
    put(&mut g, 0, "Family's Favor");
    let a = put(&mut g, 0, "Grizzly Bears");
    let cards = hands(&g)[0];
    attack(&mut g, &[(a, 1)], pick(vec![obj(a)]));
    g.objects[a.0 as usize].shield_counters = 0;
    drive(&mut g, Step::Main2, first);
    assert_eq!(hands(&g)[0], cards);
}

#[test]
fn me_keeps_its_counters_but_not_in_hand() {
    let mut g = game2();
    let me = put(&mut g, 0, "Me, the Immortal");
    // First strike, the second of the card's four.
    drive(&mut g, Step::BeginCombat, answers(vec![Action::Mode(1)]));
    assert!(g.keywords(me).has(Keywords::FIRST_STRIKE));
    drive(&mut g, Step::Main2, first);
    plus(&mut g, me, 2);
    let watcher = put(&mut g, 0, MARVEL);
    zap(&mut g, "Murder", me, first);
    assert_eq!((g.obj(me).zone, g.obj(me).counters), (Zone::Graveyard, 2));
    assert!(counter_words(&g, me).has(Keywords::FIRST_STRIKE));
    // From the graveyard, discarding two of three cards.
    turn_of(&mut g, 5, 0);
    for c in std::mem::take(&mut g.players[0].hand) {
        g.objects[c.0 as usize].zone = Zone::Library;
        g.players[0].library.insert(0, c);
    }
    let cards = ["Shock", "Murder", "Honor"].map(|c| hand(&mut g, 0, c));
    let way = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(c, _) if c == me));
    act(&mut g, way.expect("castable from the graveyard"));
    act(&mut g, Action::Pick(cards[0]));
    act(&mut g, Action::Pick(cards[1]));
    act(&mut g, Action::Cast(me));
    assert_eq!(counting(&mut g, true), 0, "they stay: none is put");
    assert_eq!(
        cards.map(|c| g.obj(c).zone),
        [Zone::Graveyard, Zone::Graveyard, Zone::Hand]
    );
    assert_eq!((g.obj(me).zone, g.obj(me).counters), (Zone::Battlefield, 2));
    assert!(g.keywords(me).has(Keywords::FIRST_STRIKE));
    assert_eq!(g.obj(watcher).counters, 0);
    zap(&mut g, "Unsummon", me, first);
    assert_eq!((g.obj(me).zone, g.obj(me).counters), (Zone::Hand, 0));
    assert_eq!(counter_words(&g, me), Keywords::NONE);
}

/// CR 122.2: they go to no hand, from the graveyard either, and don't come back from there.
#[test]
fn me_loses_its_counters_from_the_graveyard_to_hand() {
    for n in [2, 4] {
        let mut g = multi(n);
        let me = put(&mut g, 0, "Me, the Immortal");
        drive(&mut g, Step::BeginCombat, answers(vec![Action::Mode(1)]));
        drive(&mut g, Step::Main2, first);
        plus(&mut g, me, 2);
        g.objects[me.0 as usize].stun = 1;
        zap(&mut g, "Murder", me, first);
        assert_eq!((g.obj(me).zone, g.obj(me).stun), (Zone::Graveyard, 1));
        assert!(counter_words(&g, me).has(Keywords::FIRST_STRIKE));
        zap(&mut g, "Regrowth", me, first);
        assert_eq!(g.obj(me).zone, Zone::Hand);
        assert_eq!((g.obj(me).counters, g.obj(me).stun), (0, 0));
        assert_eq!(counter_words(&g, me), Keywords::NONE);
        untap_basics(&mut g);
        cast_with(&mut g, me, first);
        assert_eq!((g.obj(me).zone, g.obj(me).counters), (Zone::Battlefield, 0));
        assert!(!g.keywords(me).has(Keywords::FIRST_STRIKE));
    }
}

#[test]
fn fleecemane_lion_is_monstrous_once() {
    let mut g = game2();
    let lion = put(&mut g, 0, "Fleecemane Lion");
    let bear = put(&mut g, 0, "Grizzly Bears");
    plus(&mut g, bear, 1);
    let both = |g: &Game| {
        let k = g.keywords(lion);
        (k.has(Keywords::HEXPROOF), k.has(Keywords::INDESTRUCTIBLE))
    };
    assert_eq!(both(&g), (false, false));
    activate(&mut g, lion, 0, first);
    assert_eq!((g.obj(lion).counters, both(&g)), (1, (true, true)));
    activate(&mut g, lion, 0, first);
    assert_eq!(g.obj(lion).counters, 1);
    zap(&mut g, "Cloudshift", lion, first);
    assert_eq!((g.obj(lion).counters, both(&g)), (0, (false, false)));
}

#[test]
fn stormbreath_dragon_burns_each_opponents_hand() {
    for n in [2, 4] {
        let mut g = multi(n);
        let dragon = put(&mut g, 0, "Stormbreath Dragon");
        assert!(g.protection(dragon)[0]);
        assert!(g.keywords(dragon).has(Keywords::HASTE));
        let mut want = life(&g);
        for (q, total) in want.iter_mut().enumerate().skip(1) {
            for _ in 0..q {
                hand(&mut g, q, "Shock");
            }
            *total -= q as i32;
        }
        hand(&mut g, 0, "Shock");
        activate(&mut g, dragon, 0, first);
        assert_eq!((g.obj(dragon).counters, life(&g)), (3, want.clone()));
        activate(&mut g, dragon, 0, first);
        assert_eq!((g.obj(dragon).counters, life(&g)), (3, want));
    }
}

#[test]
fn optimization_annex_adds_one_charge_counter() {
    let mut g = game2();
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    let clock = put(&mut g, 0, "Midnight Clock");
    set_kinds(&mut g, clock, 1);
    let clasp = put(&mut g, 0, "Contagion Clasp");
    let tappers = [0; 4].map(|p| put(&mut g, p, "Coretapper"));
    put(&mut g, 0, "Optimization Annex");
    let charge = |g: &mut Game, by: ObjId, t: ObjId| {
        act(g, Action::Activate(by, 0));
        act(g, Action::Target(obj(t)));
        settle(g);
    };
    // Coretapper's word for it: Sol Ring names no kind.
    charge(&mut g, tappers[0], ring);
    assert_eq!(kinds(&g, ring), 2);
    charge(&mut g, tappers[1], ring);
    assert_eq!(kinds(&g, ring), 4);
    charge(&mut g, tappers[2], theirs);
    assert_eq!(kinds(&g, theirs), 1, "an artifact you control");
    // X charge counters as it enters.
    untap_basics(&mut g);
    let horn = hand(&mut g, 0, "Astral Cornucopia");
    act(&mut g, Action::CastX(horn, 2));
    settle(&mut g);
    assert_eq!(kinds(&g, horn), 3);
    // Proliferate: one more of each kind, two of charge; hour counters aren't charge counters.
    untap_basics(&mut g);
    act(&mut g, Action::Activate(clasp, 0));
    let mut left = vec![horn, clock];
    run(&mut g, |g| {
        let l = g.legal_actions();
        match left.pop() {
            Some(x) => Action::Pick(x),
            None => *l
                .iter()
                .find(|a| matches!(a, Action::No | Action::Yes))
                .unwrap_or(&l[0]),
        }
    });
    assert_eq!((kinds(&g, horn), kinds(&g, clock)), (5, 2));
    // Two of them: one more each.
    put(&mut g, 0, "Optimization Annex");
    charge(&mut g, tappers[3], ring);
    assert_eq!(kinds(&g, ring), 7);
}

/// With Annex and one doubler, the affected permanent's controller should choose the order (CR 616.1):
/// 2n + 2 or 2n + 1. The engine applies "plus one" first, always, as it does for +1/+1 counters: a
/// known limit, so this pins 2n + 2.
#[test]
fn optimization_annex_comes_before_doubling_season() {
    let mut g = game2();
    let relic = put(&mut g, 0, "Coalition Relic");
    put(&mut g, 0, "Doubling Season");
    put(&mut g, 0, "Optimization Annex");
    activate(&mut g, relic, 0, first);
    assert_eq!(kinds(&g, relic), 4);
}

/// "Plus one" before the halving: (1 + 1) / 2, (3 + 1) / 2. However they're put: by an effect, as the
/// artifact enters, by proliferating.
#[test]
fn optimization_annex_comes_before_an_opponents_vorinclex() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let nexus = put(&mut g, 0, "Geometric Nexus");
        let clasp = put(&mut g, 0, "Contagion Clasp");
        put(&mut g, 0, "Optimization Annex");
        put(&mut g, q, "Vorinclex, Monstrous Raider");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Player(q)]));
        assert_eq!(kinds(&g, nexus), 1);
        let foe = put(&mut g, q, "Serra Angel");
        zap(&mut g, "Murder", foe, first);
        assert_eq!(kinds(&g, nexus), 3);
        untap_basics(&mut g);
        let horn = hand(&mut g, 0, "Astral Cornucopia");
        act(&mut g, Action::CastX(horn, 3));
        settle(&mut g);
        assert_eq!(kinds(&g, horn), 2);
        untap_basics(&mut g);
        act(&mut g, Action::Activate(clasp, 0));
        let mut left = vec![nexus];
        run(&mut g, |g| {
            let l = g.legal_actions();
            match left.pop() {
                Some(x) => Action::Pick(x),
                None => *l
                    .iter()
                    .find(|a| matches!(a, Action::No | Action::Yes))
                    .unwrap_or(&l[0]),
            }
        });
        assert_eq!((kinds(&g, nexus), kinds(&g, horn)), (4, 2));
    }
}

#[test]
fn cards_name_their_own_kind_of_counter() {
    let set = set("CMD").unwrap();
    let kind = |name: &str| set.defs[cid(name)].lp_pb.w4c_counters2.own_kind.as_str();
    assert_eq!(kind("Astral Cornucopia"), "charge");
    assert_eq!(kind("Coretapper"), "charge");
    assert_eq!(kind("Midnight Clock"), "hour");
    assert_eq!(kind("Lavabrink Floodgates"), "doom");
    for none in ["Sol Ring", "Walking Ballista", "Grizzly Bears", MARVEL, "Murder"] {
        assert_eq!(kind(none), "", "{none}");
    }
}

#[test]
fn minus_counter_watchers_count_as_their_text_says() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let foe = put(&mut g, q, "Colossal Dreadmaw");
        put(&mut g, 0, "Flourishing Defenses");
        put(&mut g, 0, "Hapatra, Vizier of Poisons");
        let tools = put(&mut g, 0, "Wickersmith's Tools");
        // Three at once: one Elf each, one Snake, one charge counter.
        let skin = hand(&mut g, 0, "Skinrender");
        let mut picked = pick(vec![obj(foe)]);
        cast_with(&mut g, skin, |g| {
            if g.legal_actions().contains(&Action::Yes) {
                Action::Yes
            } else {
                picked(g)
            }
        });
        assert_eq!(tokens(&g, 0, "Elf Warrior").len(), 3);
        let snakes = tokens(&g, 0, "Snake");
        assert_eq!((snakes.len(), kinds(&g, tools)), (1, 1));
        assert!(g.keywords(snakes[0]).has(Keywords::DEATHTOUCH));
        // The Tools count what they had when sacrificed.
        set_kinds(&mut g, tools, 3);
        untap_basics(&mut g);
        activate(&mut g, tools, 0, first);
        let crows = tokens(&g, 0, "Scarecrow");
        assert_eq!(crows.len(), 3);
        assert!(crows.iter().all(|&c| g.obj(c).tapped));
    }
}

#[test]
fn only_your_minus_counters_feed_hapatra() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let foe = put(&mut g, q, "Colossal Dreadmaw");
        let hapatra = put(&mut g, 0, "Hapatra, Vizier of Poisons");
        let mut want = answers(vec![Action::Yes, Action::Target(obj(foe)), Action::Yes]);
        combat(&mut g, &[(hapatra, q)], &mut want);
        assert_eq!(g.obj(foe).counters, -1);
        assert_eq!(tokens(&g, 0, "Snake").len(), 1);
        // An opponent's -1/-1 counter: Flourishing Defenses' "is put", not Hapatra's "you put".
        put(&mut g, 0, "Flourishing Defenses");
        put(&mut g, q, "Sinister Gnarlbark");
        let turn = 3 + q as u32;
        turn_with(&mut g, turn, q, first);
        drive(&mut g, Step::End, |g| {
            let l = g.legal_actions();
            [Action::Pick(foe), Action::Yes]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
        assert_eq!(g.obj(foe).counters, -2);
        assert_eq!(tokens(&g, 0, "Snake").len(), 1);
        assert_eq!(tokens(&g, 0, "Elf Warrior").len(), 1);
    }
}

/// CR 701.68a: blighting puts -1/-1 counters on a creature, one with +1/+1 counters too: as an effect,
/// as an ability's cost and as a spell's additional cost.
#[test]
fn hapatra_sees_blight_on_a_creature_with_plus_counters() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        put(&mut g, 0, "Hapatra, Vizier of Poisons");
        put(&mut g, q, "Hapatra, Vizier of Poisons");
        let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
        plus(&mut g, dreadmaw, 5);
        cast(
            &mut g,
            "Dream Seizer",
            answers(vec![Action::Yes, Action::Pick(dreadmaw)]),
        );
        assert_eq!(g.obj(dreadmaw).counters, 4);
        assert_eq!(tokens(&g, 0, "Snake").len(), 1);
        let slinger = put(&mut g, 0, "Sting-Slinger");
        untap_basics(&mut g);
        act(&mut g, Action::ActivateWith(slinger, 0, dreadmaw));
        settle(&mut g);
        assert_eq!(g.obj(dreadmaw).counters, 3);
        assert_eq!(tokens(&g, 0, "Snake").len(), 2);
        let foe = put(&mut g, q, "Serra Angel");
        untap_basics(&mut g);
        let embrace = hand(&mut g, 0, "Bogslither's Embrace");
        act(&mut g, Action::CastWith(embrace, dreadmaw));
        act(&mut g, Action::Target(obj(foe)));
        settle(&mut g);
        assert_eq!((g.obj(dreadmaw).counters, g.obj(foe).zone), (2, Zone::Exile));
        assert_eq!(tokens(&g, 0, "Snake").len(), 3);
        assert!(tokens(&g, q, "Snake").is_empty(), "seat 0 put them all");
    }
}

/// "Each creature": every one of them had a -1/-1 counter put on it, whatever else it has.
#[test]
fn hapatra_sees_a_minus_counter_on_each_creature() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let hapatra = put(&mut g, 0, "Hapatra, Vizier of Poisons");
        let (mine, theirs) = (put(&mut g, 0, "Serra Angel"), put(&mut g, q, "Serra Angel"));
        let bare = put(&mut g, q, "Colossal Dreadmaw");
        for c in [hapatra, mine, theirs] {
            plus(&mut g, c, 3);
        }
        // Soul Snuffers itself, and the four.
        cast(&mut g, "Soul Snuffers", first);
        assert_eq!([mine, theirs, bare].map(|c| g.obj(c).counters), [2, 2, -1]);
        assert_eq!(tokens(&g, 0, "Snake").len(), 5);
        // Two on each: one Snake for each creature. The five Snakes die of it, and are counted.
        let zenith = hand(&mut g, 0, "Black Sun's Zenith");
        untap_basics(&mut g);
        act(&mut g, Action::CastX(zenith, 2));
        settle(&mut g);
        assert_eq!([mine, theirs, bare].map(|c| g.obj(c).counters), [0, 0, -3]);
        assert_eq!(tokens(&g, 0, "Snake").len(), 10);
    }
}

#[test]
fn sinister_gnarlbark_draws_and_blights_your_creature() {
    let mut g = game2();
    put(&mut g, 1, "Serra Angel");
    let bark = put(&mut g, 0, "Sinister Gnarlbark");
    let angel = put(&mut g, 0, "Serra Angel");
    let cards = hands(&g)[0];
    let mut offered = Vec::new();
    drive(&mut g, Step::End, |g| {
        assert_eq!(asked(g), Some(W4cCounters2Ask::PutOnYourCreature));
        offered = g.legal_actions();
        Action::Pick(angel)
    });
    assert_eq!(offered, [Action::Pick(bark), Action::Pick(angel)]);
    assert_eq!(hands(&g)[0], cards + 1);
    assert_eq!((g.obj(bark).counters, g.obj(angel).counters), (0, -1));
}

#[test]
fn titan_of_industry_does_two_of_four() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let bear = put(&mut g, 0, "Grizzly Bears");
    // The first pair: destroy an artifact, gain 5 life.
    let want = vec![
        Action::Mode(0),
        Action::Target(obj(ring)),
        Action::Target(Target::Player(0)),
    ];
    let total = life(&g)[0];
    cast(&mut g, "Titan of Industry", answers(want));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(life(&g)[0], total + 5);
    // The last: the Rhino Warrior, then a shield counter on a creature you control.
    let want = vec![Action::Mode(5), Action::Pick(bear)];
    cast(&mut g, "Titan of Industry", answers(want));
    assert_eq!(tokens(&g, 0, "Rhino Warrior").len(), 1);
    assert_eq!(g.obj(bear).shield_counters, 1);
}

/// A game without this lane's cards never turns its hooks on, and plays the same cards as before.
#[test]
fn other_cards_play_as_before() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let sentinels = put(&mut g, 0, SENTINELS);
    let tapper = put(&mut g, 0, "Coretapper");
    grow(&mut g, 0, sentinels, bear, true);
    act(&mut g, Action::Activate(tapper, 0));
    act(&mut g, Action::Target(obj(ring)));
    settle(&mut g);
    assert_eq!((g.obj(bear).counters, kinds(&g, ring)), (1, 1));
    assert!(!g.w4cc2.on);
}

#[test]
fn titan_of_industry_heals_any_player() {
    let mut g = multi(4);
    let ring = put(&mut g, 2, "Sol Ring");
    let want = vec![
        Action::Mode(0),
        Action::Target(obj(ring)),
        Action::Target(Target::Player(2)),
    ];
    let mut total = life(&g);
    cast(&mut g, "Titan of Industry", answers(want));
    total[2] += 5;
    assert_eq!((g.obj(ring).zone, life(&g)), (Zone::Graveyard, total));
}

// ---- named kinds: feather and contested ----

const FEATHER: u8 = bolt_core::W4C_COUNTERS2_FEATHER;
const CONTESTED: u8 = bolt_core::W4C_COUNTERS2_CONTESTED;

#[test]
fn aven_mimeomancer_feathers_last_as_long_as_the_counter() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let foe = put(&mut g, q, "Colossal Dreadmaw");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let grounds = put(&mut g, 0, "Nesting Grounds");
        put(&mut g, 0, "Aven Mimeomancer");
        let size = |g: &Game, c: ObjId| {
            let flies = g.keywords(c).has(Keywords::FLYING);
            (g.power(c), g.toughness(c), flies)
        };
        let mut want = answers(vec![Action::Target(obj(bear)), Action::Yes]);
        turn_with(&mut g, 3 + n as u32, 0, &mut want);
        assert_eq!(g.w4c_counters2_named(bear, FEATHER), 1);
        assert_eq!(size(&g, bear), (3, 1, true));
        // Not this turn: it lasts, and "you may".
        let mut want = answers(vec![Action::Target(obj(foe)), Action::No]);
        turn_with(&mut g, 3 + 2 * n as u32, 0, &mut want);
        assert_eq!(size(&g, bear), (3, 1, true));
        assert_eq!(size(&g, foe), (6, 6, false));
        // The counter moves: its effect ends, and a feather counter alone does nothing.
        act(&mut g, Action::Activate(grounds, 0));
        act(&mut g, Action::Target(obj(bear)));
        act(&mut g, Action::Target(obj(foe)));
        settle(&mut g);
        assert_eq!(g.w4c_counters2_named(bear, FEATHER), 0);
        assert_eq!(g.w4c_counters2_named(foe, FEATHER), 1);
        assert_eq!(size(&g, bear), (2, 2, false));
        assert_eq!(size(&g, foe), (6, 6, false));
    }
}

#[test]
fn named_counters_are_seen_by_proliferate_and_by_kind_questions() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 1, "Colossal Dreadmaw");
    let grounds = put(&mut g, 0, "Nesting Grounds");
    let clasp = put(&mut g, 0, "Contagion Clasp");
    put(&mut g, 0, "Aven Mimeomancer");
    let mut want = answers(vec![Action::Target(obj(bear)), Action::Yes]);
    turn_with(&mut g, 5, 0, &mut want);
    act(&mut g, Action::Activate(clasp, 0));
    let mut want = answers(vec![Action::Pick(bear)]);
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Pick(bear)) {
            want(g)
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(g.w4c_counters2_named(bear, FEATHER), 2);
    // Two kinds: which one moves is asked by number.
    plus(&mut g, bear, 1);
    untap_basics(&mut g);
    act(&mut g, Action::Activate(grounds, 0));
    act(&mut g, Action::Target(obj(bear)));
    act(&mut g, Action::Target(obj(foe)));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = g.legal_actions();
        Action::Mode(FEATHER)
    });
    assert_eq!(offered, [Action::Mode(0), Action::Mode(FEATHER)]);
    assert_eq!(g.w4c_counters2_named(bear, FEATHER), 1);
    assert_eq!(g.w4c_counters2_named(foe, FEATHER), 1);
    assert_eq!(
        (g.power(bear), g.toughness(bear)),
        (4, 2),
        "3/1 and a +1/+1 counter"
    );
}

#[test]
fn turf_war_contests_a_land_of_each_player() {
    for n in [2, 4] {
        let q = if n == 4 { 2 } else { 1 };
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let foe = put(&mut g, q, "Serra Angel");
        // A land of each player's for each of two Turf Wars.
        let lands: Vec<Vec<ObjId>> = ["Forest", "Swamp"]
            .iter()
            .map(|l| (0..n).map(|p| named(&g, p, l)[0]).collect())
            .collect();
        for set in &lands {
            let want = set.iter().map(|&x| obj(x)).collect();
            cast(&mut g, "Turf War", pick(want));
            for &x in set {
                assert_eq!(g.w4c_counters2_named(x, CONTESTED), 1);
            }
        }
        let (a, b) = (lands[0][q], lands[1][q]);
        for x in [a, b] {
            g.objects[x.0 as usize].tapped = true;
        }
        // Two triggers: the first asks, the second has one land left.
        let mut asks = 0;
        combat(&mut g, &[(bear, q)], |g| {
            if asked(g) == Some(W4cCounters2Ask::TakeLand) {
                asks += 1;
                let mut l = g.legal_actions();
                l.sort_by_key(|x| format!("{x:?}"));
                let mut both = vec![Action::Pick(a), Action::Pick(b)];
                both.sort_by_key(|x| format!("{x:?}"));
                assert_eq!(l, both);
                return Action::Pick(b);
            }
            first(g)
        });
        assert_eq!(asks, 1);
        for x in [a, b] {
            assert_eq!((g.obj(x).controller, g.obj(x).tapped), (0, false));
            assert_eq!(g.w4c_counters2_named(x, CONTESTED), 1);
        }
        // An opponent's creature hits seat 0: that creature's controller chooses and takes.
        turn_of(&mut g, 3 + q as u32, q);
        let mut takers = Vec::new();
        combat(&mut g, &[(foe, 0)], |g| {
            if let Some(Decision::LpPbAsk { player, .. }) = g.decision {
                takers.push(player);
            }
            first(g)
        });
        assert_eq!(takers, [q, q], "four lands, then three");
        let back = lands.iter().flatten().filter(|&&x| g.obj(x).controller == q);
        assert_eq!(back.count(), 2);
    }
}

/// CR 613.7: the newer control effect wins, so an older one that ends doesn't give the land back.
/// (With two players it could only go back to the player who took it.)
#[test]
fn turf_war_keeps_a_land_borrowed_until_end_of_turn() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lands: Vec<ObjId> = (0..4).map(|p| named(&g, p, "Forest")[0]).collect();
    let want = lands.iter().map(|&x| obj(x)).collect();
    cast(&mut g, "Turf War", pick(want));
    // Seat 2 has seat 3's land until end of turn.
    let land = lands[3];
    let zcc = g.obj(land).zcc;
    g.objects[land.0 as usize].controller = 2;
    g.control_until_eot.push((land, zcc, 3));
    combat(&mut g, &[(bear, 2)], answers(vec![Action::Pick(land)]));
    assert_eq!(g.obj(land).controller, 0);
    assert_eq!(g.obj(lands[2]).controller, 2);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(land).controller, 0);
}
