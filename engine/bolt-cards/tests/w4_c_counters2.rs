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
