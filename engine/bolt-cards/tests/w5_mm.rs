//! Cards push 5, lane MM: current Modern meta cards (src/scripts/w5_mm.rs). Helpers from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::scripts::W5_MM_SCRIPTED;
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

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Passes priority (first legal answer to anything else) until `done`.
fn pass_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => first(g),
        };
        act(g, a);
    }
}

// ---------------------------------------------------------------- batch 1

/// Fight Rigging cast with `hidden` hidden away, then combat with `body` on the battlefield.
fn rigging(body: &str) -> (Game, ObjId, ObjId) {
    let mut g = game2();
    let hidden = top(&mut g, 0, "Colossal Dreadmaw");
    for _ in 0..4 {
        top(&mut g, 0, "Opt");
    }
    let c = hand(&mut g, 0, "Fight Rigging");
    act(&mut g, Action::Cast(c));
    pass_until(&mut g, |g| {
        matches!(g.decision, Some(Decision::HideawayPick { .. }))
    });
    assert_eq!(g.legal_actions().len(), 5, "hideaway 5");
    act(&mut g, Action::Pick(hidden));
    settle(&mut g);
    assert_eq!(zone(&g, hidden), Zone::Exile);
    let b = put(&mut g, 0, body);
    pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.step, Step::BeginCombat);
    act(&mut g, Action::Target(obj(b)));
    (g, hidden, b)
}

#[test]
fn fight_rigging_counter_then_free_play_at_power_seven() {
    let (mut g, hidden, b) = rigging("Colossal Dreadmaw");
    pass_until(&mut g, |g| matches!(g.pending, Pending::FreeCast(_)));
    assert_eq!(g.obj(b).counters, 1);
    let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    act(&mut g, Action::Cast(hidden));
    settle(&mut g);
    assert_eq!(zone(&g, hidden), Zone::Battlefield);
    assert_eq!(
        g.permanents(0).filter(|&x| g.obj(x).tapped).count(),
        tapped,
        "free"
    );
}

#[test]
fn fight_rigging_no_free_play_below_power_seven() {
    let (mut g, hidden, b) = rigging("Grizzly Bears");
    let mut guard = 0;
    while !g.items.is_empty() || matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 50);
        assert!(
            !matches!(g.pending, Pending::FreeCast(_)),
            "no free play at power 3"
        );
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.obj(b).counters, 1);
    assert_eq!(zone(&g, hidden), Zone::Exile);
}

#[test]
fn galvanic_discharge_deals_the_energy_paid() {
    for (pay, dies) in [(4u8, true), (3, false)] {
        let mut g = game2();
        g.players[0].energy = 2;
        let angel = put(&mut g, 1, "Serra Angel");
        let c = hand(&mut g, 0, "Galvanic Discharge");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(obj(angel)));
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            assert!(
                l.contains(&Action::Mode(5)) && !l.contains(&Action::Mode(6)),
                "2 + 3 energy"
            );
            Action::Mode(pay)
        });
        assert_eq!(zone(&g, angel) == Zone::Graveyard, dies);
        if !dies {
            assert_eq!(g.obj(angel).damage, 3);
        }
        assert_eq!(g.players[0].energy, 5 - pay as u32);
    }
    // A planeswalker; declining keeps the energy.
    let mut g = game2();
    let jace = put(&mut g, 1, "Jace Beleren");
    g.objects[jace.0 as usize].loyalty = 3;
    let loyalty = 3;
    let c = hand(&mut g, 0, "Galvanic Discharge");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(jace)));
    run(&mut g, |_| Action::Mode(2));
    assert_eq!(g.obj(jace).loyalty, loyalty - 2);
    assert_eq!(g.players[0].energy, 1);
    let c = hand(&mut g, 0, "Galvanic Discharge");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(jace)));
    run(&mut g, |_| Action::No);
    assert_eq!(g.obj(jace).loyalty, loyalty - 2);
    assert_eq!(g.players[0].energy, 4);
}

#[test]
fn hooting_mandrills_delves() {
    let mut g = game2();
    for _ in 0..5 {
        graveyard(&mut g, 0, "Opt");
    }
    let c = hand(&mut g, 0, "Hooting Mandrills");
    act(&mut g, Action::Cast(c));
    assert!(
        matches!(g.decision, Some(Decision::ChooseDelve { max: 5, .. })),
        "{:?}",
        g.decision
    );
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert!(g.keywords(c).has(Keywords::TRAMPLE));
}

#[test]
fn archmages_charm_counters_draws_or_steals() {
    // Counter target spell.
    let mut g = game2();
    let div = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(div));
    let charm = hand(&mut g, 0, "Archmage's Charm");
    act(&mut g, Action::CastModal(charm, 0));
    act(&mut g, Action::Target(obj(div)));
    settle(&mut g);
    assert_eq!(zone(&g, div), Zone::Graveyard);
    // Target player draws two, at four seats a non-adjacent one.
    let mut g = game_n(4);
    let hands: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    let charm = hand(&mut g, 0, "Archmage's Charm");
    act(&mut g, Action::CastModal(charm, 1));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    let now: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    assert_eq!(now, vec![hands[0], hands[1], hands[2] + 2, hands[3]]);
    // Gain control of a nonland permanent with mana value 1 or less.
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let stone = put(&mut g, 1, "Mind Stone");
    let charm = hand(&mut g, 0, "Archmage's Charm");
    act(&mut g, Action::CastModal(charm, 2));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&ring) && !offered.contains(&stone),
        "mana value 1 or less"
    );
    act(&mut g, Action::Target(obj(ring)));
    settle(&mut g);
    assert_eq!(g.obj(ring).controller, 0);
}

#[test]
fn violent_outburst_cascades_and_pumps_your_creatures() {
    let mut g = game2();
    let lions = put(&mut g, 0, "Savannah Lions");
    let foe = put(&mut g, 1, "Grizzly Bears");
    let bears = top(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Violent Outburst");
    act(&mut g, Action::Cast(c));
    let mut offered = false;
    for _ in 0..60 {
        if zone(&g, bears) == Zone::Exile && g.legal_actions().contains(&Action::Cast(bears)) {
            offered = true;
            act(&mut g, Action::Cast(bears));
        } else if g.items.is_empty() && g.triggered.is_empty() {
            break;
        } else {
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
        }
    }
    settle(&mut g);
    assert!(offered, "cascade");
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!((g.power(lions), g.toughness(lions)), (3, 1));
    assert_eq!(g.power(bears), 3, "the cascaded creature resolved first");
    assert_eq!(g.power(foe), 2);
}

#[test]
fn shrapnel_blast_sacrifices_an_artifact() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Shrapnel Blast");
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Cast(x) | Action::CastWith(x, _) if *x == c)),
        "no artifact: no cast"
    );
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Mind Stone");
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastWith(c, ring)) && !l.contains(&Action::CastWith(c, theirs)));
    act(&mut g, Action::CastWith(c, ring));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 35]);
}

#[test]
fn pyretic_ritual_adds_three_red() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Pyretic Ritual");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.players[0].pool.len(), 3);
}

// ---------------------------------------------------------------- batch 2

#[test]
fn fatal_push_checks_mana_value_on_resolution_with_revolt() {
    // No revolt: mana value 2 dies; 3 can be targeted but stays.
    let mut g = game2();
    let push = hand(&mut g, 0, "Fatal Push");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let rager = put(&mut g, 1, "Phyrexian Rager");
    act(&mut g, Action::Cast(push));
    assert!(object_targets(&g).contains(&rager), "any creature");
    act(&mut g, Action::Target(obj(rager)));
    settle(&mut g);
    assert_eq!(zone(&g, rager), Zone::Battlefield);
    let push = hand(&mut g, 0, "Fatal Push");
    act(&mut g, Action::Cast(push));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    // Revolt (a permanent of yours left): mana value 4 dies, 5 stays.
    let mut g = game2();
    let push = hand(&mut g, 0, "Fatal Push");
    let digger = put(&mut g, 1, "Gravedigger");
    let angel = put(&mut g, 1, "Serra Angel");
    let bauble = put(&mut g, 0, "Mishra's Bauble");
    act(&mut g, Action::Activate(bauble, 0));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    assert_eq!(zone(&g, bauble), Zone::Graveyard);
    act(&mut g, Action::Cast(push));
    act(&mut g, Action::Target(obj(angel)));
    settle(&mut g);
    assert_eq!(zone(&g, angel), Zone::Battlefield);
    let push = hand(&mut g, 0, "Fatal Push");
    act(&mut g, Action::Cast(push));
    act(&mut g, Action::Target(obj(digger)));
    settle(&mut g);
    assert_eq!(zone(&g, digger), Zone::Graveyard);
}

#[test]
fn waker_of_waves_shrinks_opponents_and_digs_from_hand() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 0, "Waker of Waves");
    assert_eq!((g.power(mine), g.power(theirs), g.toughness(theirs)), (2, 1, 2));
    let opt = top(&mut g, 0, "Opt");
    let div = top(&mut g, 0, "Divination");
    let w = hand(&mut g, 0, "Waker of Waves");
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(div)) {
            Action::Pick(div)
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, w), Zone::Graveyard, "discarded");
    assert_eq!(zone(&g, div), Zone::Hand);
    assert_eq!(zone(&g, opt), Zone::Graveyard);
}

/// Plays on from a suspended card with one time counter left, casting it when offered, until seat
/// `q`'s turn `turn` (main phase, empty stack); answers targets with `f`.
fn unsuspend(g: &mut Game, card: ObjId, turn: u32, q: usize, mut f: impl FnMut(&Game) -> Action) -> bool {
    g.objects[card.0 as usize].time_counters = 1;
    let mut cast = false;
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?} {:?}", g.pending, g.decision);
        let l = g.legal_actions();
        let a = if l.contains(&Action::Cast(card)) {
            cast = true;
            Action::Cast(card)
        } else {
            match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::ChooseTarget(_) => f(g),
                _ if l.contains(&Action::Yes) => Action::Yes,
                _ => f(g),
            }
        };
        act(g, a);
    }
    cast
}

#[test]
fn living_end_suspends_then_swaps_graveyards_and_battlefields() {
    let mut g = game2();
    let le = hand(&mut g, 0, "Living End");
    assert!(!g.legal_actions().contains(&Action::Cast(le)), "no mana cost");
    act(&mut g, Action::Activate(le, 0));
    settle(&mut g);
    assert_eq!((zone(&g, le), g.obj(le).time_counters), (Zone::Exile, 3));
    let lions = put(&mut g, 0, "Savannah Lions");
    let angel = put(&mut g, 1, "Serra Angel");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let rager = graveyard(&mut g, 1, "Phyrexian Rager");
    assert!(
        unsuspend(&mut g, le, 5, 0, first),
        "cast as the last counter left"
    );
    assert_eq!(zone(&g, le), Zone::Graveyard);
    assert_eq!(
        (zone(&g, lions), zone(&g, angel)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(
        (zone(&g, bears), zone(&g, rager)),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert_eq!((g.obj(bears).controller, g.obj(rager).controller), (0, 1));
}

#[test]
fn violent_outburst_cascades_into_a_free_living_end() {
    let mut g = game2();
    let lions = put(&mut g, 0, "Savannah Lions");
    let angel = put(&mut g, 1, "Serra Angel");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let rager = graveyard(&mut g, 1, "Phyrexian Rager");
    let le = top(&mut g, 0, "Living End");
    let c = hand(&mut g, 0, "Violent Outburst");
    act(&mut g, Action::Cast(c));
    let mut offered = false;
    for _ in 0..80 {
        if zone(&g, le) == Zone::Exile && g.legal_actions().contains(&Action::Cast(le)) {
            offered = true;
            act(&mut g, Action::Cast(le));
        } else if g.items.is_empty() && g.triggered.is_empty() {
            break;
        } else {
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
        }
    }
    settle(&mut g);
    assert!(
        offered,
        "cascade hits the mana value 0 Living End and offers the free cast"
    );
    assert_eq!(zone(&g, le), Zone::Graveyard);
    assert_eq!(
        (zone(&g, lions), zone(&g, angel)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(
        (zone(&g, bears), zone(&g, rager)),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert_eq!((g.obj(bears).controller, g.obj(rager).controller), (0, 1));
    assert_eq!(g.power(bears), 3, "Living End resolved first, then the pump");
    assert_eq!(g.power(rager), 2, "the pump is yours only");
}

#[test]
fn inevitable_betrayal_takes_a_creature_from_a_non_adjacent_opponent() {
    let mut g = game_n(4);
    let ib = hand(&mut g, 0, "Inevitable Betrayal");
    act(&mut g, Action::Activate(ib, 0));
    settle(&mut g);
    assert_eq!((zone(&g, ib), g.obj(ib).time_counters), (Zone::Exile, 3));
    let angel = top(&mut g, 2, "Serra Angel");
    for _ in 0..3 {
        top(&mut g, 2, "Plains"); // seat 2's draw step doesn't find it first
    }
    let cast = unsuspend(&mut g, ib, 7, 0, |g: &Game| {
        let l = g.legal_actions();
        [Action::Target(Target::Player(2)), Action::Pick(angel)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert!(cast);
    assert_eq!((zone(&g, angel), g.obj(angel).controller), (Zone::Battlefield, 0));
}

#[test]
fn mishras_bauble_draws_at_the_next_upkeep() {
    let mut g = game_n(4);
    let b = put(&mut g, 0, "Mishra's Bauble");
    act(&mut g, Action::Activate(b, 0));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    turn_of(&mut g, 4, 1);
    let now: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    assert_eq!(
        now,
        vec![libs[0] - 1, libs[1] - 1, libs[2], libs[3]],
        "seat 1's own draw step too"
    );
}

#[test]
fn experimental_synthesizer_impulses_twice_and_makes_a_samurai() {
    let mut g = game2();
    let second = top(&mut g, 0, "Savannah Lions");
    let first_card = top(&mut g, 0, "Grizzly Bears");
    let es = hand(&mut g, 0, "Experimental Synthesizer");
    act(&mut g, Action::Cast(es));
    settle(&mut g);
    assert_eq!(zone(&g, first_card), Zone::Exile);
    assert!(
        g.legal_actions().contains(&Action::Cast(first_card)),
        "playable this turn"
    );
    act(&mut g, Action::Activate(es, 0));
    settle(&mut g);
    assert_eq!(zone(&g, es), Zone::Graveyard);
    assert_eq!(zone(&g, second), Zone::Exile, "leaves trigger");
    assert!(g.legal_actions().contains(&Action::Cast(second)));
    let sam = tokens(&g, 0, "Samurai");
    assert_eq!(sam.len(), 1);
    assert_eq!((g.power(sam[0]), g.toughness(sam[0])), (2, 2));
    assert!(g.keywords(sam[0]).has(Keywords::VIGILANCE));
    assert_eq!(g.def_of(sam[0]).colors, [true, false, false, false, false]);
}

#[test]
fn legion_extruder_pings_and_sacrifices_another_artifact_for_a_golem() {
    let mut g = game2();
    let le = hand(&mut g, 0, "Legion Extruder");
    act(&mut g, Action::Cast(le));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 38]);
    let ring = put(&mut g, 0, "Sol Ring");
    let l = g.legal_actions();
    assert!(l.contains(&Action::ActivateWith(le, 0, ring)));
    assert!(!l.contains(&Action::ActivateWith(le, 0, le)), "another artifact");
    act(&mut g, Action::ActivateWith(le, 0, ring));
    settle(&mut g);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    let golem = tokens(&g, 0, "Golem");
    assert_eq!(golem.len(), 1);
    assert_eq!((g.power(golem[0]), g.toughness(golem[0])), (3, 3));
    assert!(g.def_of(golem[0]).types.artifact);
    assert_eq!(g.def_of(golem[0]).colors, [false; 5]);
}

/// The lands seat 0 controls.
fn lands(g: &Game) -> Vec<ObjId> {
    g.permanents(0).filter(|&x| g.def_of(x).types.land).collect()
}

/// Answers a "may" yes, then picks each of `picks` in order while offered, then `No`.
fn titan_picks(picks: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            return Action::Yes;
        }
        if let Some(&c) = picks.iter().find(|&&c| l.contains(&Action::Pick(c))) {
            return Action::Pick(c);
        }
        if l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    }
}

#[test]
fn primeval_titan_may_fetch_two_lands_tapped() {
    for yes in [true, false] {
        let mut g = game2();
        let before = named(&g, 0, "Plains").len();
        let t = hand(&mut g, 0, "Primeval Titan");
        act(&mut g, Action::Cast(t));
        run(&mut g, if yes { yes_or_first } else { no_or_first });
        let plains = named(&g, 0, "Plains");
        assert_eq!(plains.len(), before + if yes { 2 } else { 0 });
    }
}

#[test]
fn primeval_titan_the_player_picks_the_lands_and_only_they_enter_tapped() {
    let mut g = game2();
    let island = top(&mut g, 0, "Island");
    let mountain = top(&mut g, 0, "Mountain");
    let forest = top(&mut g, 0, "Forest");
    let old = lands(&g);
    let t = hand(&mut g, 0, "Primeval Titan");
    act(&mut g, Action::Cast(t));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if offered.is_empty() && l.contains(&Action::Pick(island)) {
            offered = l.clone();
        }
        titan_picks(vec![forest, mountain])(g)
    });
    assert!(offered.contains(&Action::No), "up to two");
    for c in [island, mountain, forest] {
        assert!(offered.contains(&Action::Pick(c)), "every land is offered");
    }
    let new: Vec<ObjId> = lands(&g).into_iter().filter(|x| !old.contains(x)).collect();
    assert_eq!(new.len(), 2, "exactly the two picked lands entered");
    assert!(new.contains(&mountain) && new.contains(&forest));
    assert!(new.iter().all(|&x| g.obj(x).tapped), "the new lands enter tapped");
    assert_eq!(zone(&g, island), Zone::Library);
}

#[test]
fn primeval_titan_up_to_two_pick_one_then_stop() {
    let mut g = game2();
    let island = top(&mut g, 0, "Island");
    let mountain = top(&mut g, 0, "Mountain");
    let old = lands(&g);
    let t = hand(&mut g, 0, "Primeval Titan");
    act(&mut g, Action::Cast(t));
    run(&mut g, titan_picks(vec![mountain]));
    let new: Vec<ObjId> = lands(&g).into_iter().filter(|x| !old.contains(x)).collect();
    assert_eq!(new, vec![mountain], "one land, then No");
    assert!(g.obj(mountain).tapped);
    assert_eq!(zone(&g, island), Zone::Library);
}

#[test]
fn primeval_titan_attack_trigger_fetches_two_lands_tapped() {
    let mut g = game2();
    let t = put(&mut g, 0, "Primeval Titan");
    let island = top(&mut g, 0, "Island");
    let forest = top(&mut g, 0, "Forest");
    let old = lands(&g);
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    let at = Action::AttackPlayer(t, 1);
    act(&mut g, if l.contains(&at) { at } else { Action::Attack(t) });
    act(&mut g, Action::FinishAttacks);
    run(&mut g, titan_picks(vec![island, forest]));
    let new: Vec<ObjId> = lands(&g).into_iter().filter(|x| !old.contains(x)).collect();
    assert_eq!(new.len(), 2);
    assert!(new.contains(&island) && new.contains(&forest));
    assert!(new.iter().all(|&x| g.obj(x).tapped));
}

#[test]
fn eldrazi_linebreaker_pumps_by_eldrazi_and_grants_haste() {
    let mut g = game2();
    put(&mut g, 0, "Eldrazi Linebreaker");
    put(&mut g, 0, "Matter Reshaper");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].since_turn = g.turn;
    pass_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(obj(bears)));
    pass_until(&mut g, |g| {
        g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(g.power(bears), 4, "two Eldrazi");
    assert!(g.keywords(bears).has(Keywords::HASTE));
}

#[test]
fn leyline_binding_costs_less_by_domain_and_exiles_until_it_leaves() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let tapped = |g: &Game| g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    let lb = hand(&mut g, 0, "Leyline Binding");
    act(&mut g, Action::Cast(lb));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(tapped(&g), 1, "five basic land types: {{W}}");
    assert_eq!(zone(&g, ring), Zone::Exile);
}

#[test]
fn every_lane_w5_mm_card_is_supported() {
    // Parked, one line per card:
    // Damping Sphere: [needs:cost][needs:other] tax per other spell that player cast this turn; lands tapped for two or more mana make {C} instead.
    // Wrenn and Six: [needs:zone-cast] emblem giving instant and sorcery cards in your graveyard retrace (no such EmblemKind).
    // Mine Collapse: [needs:cost] "if it's your turn, sacrifice a Mountain" alternative cost (alt costs sacrifice only creatures).
    // Trinisphere: [needs:cost] spells that would cost less than three cost three while it's untapped.
    // Chalice of the Void: [needs:other] counter each spell whose mana value equals the source's charge counters (to the engine lane, per f3).
    // Consign to Memory: [needs:other] target "triggered ability (any controller) or colorless spell": lppc_triggered_only needs abilities you control; replicate exists.
    // Psychic Frog: [needs:keyword-trigger] combat damage to a player or planeswalker; [needs:choice] exile three graveyard cards as a cost.
    // Wrath of the Skies: [needs:count] handed to the engine lane (f3); a card-only recipe exists: W3cH With{X,Energy} + MayPayAnyEnergy{With{Removed, W4cMass All artifact/creature/enchantment MV<=XPlus(0)}} + If{Removed<1: MV 0 ones}.
    // Sanctifier en-Vec: [needs:other] black or red permanents, spells and cards are exiled instead of going to a graveyard; ETB exile by colour from all graveyards.
    // Birthing Ritual: [needs:branch][needs:count] look at seven, may sacrifice, a creature with MV up to 1 plus the sacrificed one's (to the engine lane, per f3).
    // Anointed Peacekeeper: [needs:choice] look at an opponent's hand, choose any card name; tax spells and non-mana abilities by name.
    // March of Otherworldly Light: [needs:cost] exile any number of white cards from hand, {2} less each.
    // Phelia, Exuberant Shepherd: [needs:branch] delayed return at the next end step, then a +1/+1 counter on Phelia only if it entered under your control.
    // Atraxa, Grand Unifier: [needs:choice] one card of each card type from the top ten.
    // Allosaurus Rider: [needs:cost] exile two green cards from hand instead of the mana cost (pitch_blue only); P/T 1 plus lands.
    // Planar Genesis: [needs:branch] may put a land onto the battlefield tapped; if you don't, a card into your hand.
    // Vengevine: [needs:zone-cast] return from the graveyard when you cast your second creature spell each turn.
    // Eyetwitch: [needs:other] learn (no outside-the-game Lessons; the rummage half is a non-cycling discard-draw).
    // Harbinger of the Seas: [needs:other] "Nonbasic lands are Islands" (only Blood Moon's Mountains exists).
    // Hall of Storm Giants: [needs:other] ward {3} only while animated (d.ward would give the land ward always); entry and animation exist.
    // Pithing Needle: [needs:choice] choose any card name (Revoker's pick is nonland permanents on the battlefield only); mana abilities exempt.
    // Disruptor Flute: [needs:choice] choose any card name; {3} tax by name and non-mana abilities stopped.
    // Agatha's Soul Cauldron: [needs:other] creatures with +1/+1 counters gain activated abilities of exiled creature cards; spend mana as any color for them.
    // Suncleanser: [needs:counters] "can't have counters put on it" / "can't get counters" while the source remains.
    // Pick Your Poison: [needs:other] no "sacrifices a creature with flying" pick (W4cP3What has no flier).
    // Test of Talents: [needs:other] search graveyard, hand and library for the same name; draw per card exiled from hand.
    // Cryptic Coat: [needs:other] cloak the top card, then attach this Equipment to it (CloakTop exists, no attach).
    // Colossus Hammer: [needs:other] equipped creature loses flying.
    // Obsidian Charmaw: [needs:cost] {1} less per land opponents control that could produce {C}.
    // Engineered Explosives: [needs:counters] sunburst.
    // Murktide Regent: [needs:counters] counters per instant/sorcery exiled with it by delve; trigger on an instant or sorcery card leaving your graveyard.
    // Tamiyo, Inquisitive Student // Tamiyo, Seasoned Scholar: [needs:keyword-trigger] when you draw your third card in a turn, exile and return transformed.
    // Surgical Extraction: [needs:other] search graveyard, hand and library for the same name.
    // Firespout: [needs:branch] damage by which colors ({R}, {G}) were spent, on a sorcery.
    // Choke: [needs:other] Islands don't untap (only nonbasic lands / creatures exist).
    // Prismatic Ending: [needs:branch][needs:count] target's mana value vs the converge count on resolution (no count comparison; converge only in specific effects).
    // Grist, the Hunger Tide: [needs:other] a 1/1 Insect creature while not on the battlefield; +1 repeats while an Insect card is milled.
    // Dredger's Insight: [needs:keyword-trigger] artifact and/or creature cards leave your graveyard on any turn (Thran Vigil's is your turn only).
    // Desperate Ritual: [needs:other] splice onto Arcane.
    // Galvanic Relay: [needs:zone-cast] play the exiled card only during your next turn; storm exists.
    // Artist's Talent: [needs:other] level 1 is a non-cycling discard-draw; level 3 noncombat damage +2 replacement.
    // Wish: [needs:other] play a card from outside the game.
    // Devourer of Destiny: [needs:other] opening-hand reveal (to the engine lane, per f3); cast trigger exiling a colored permanent exists.
    // Wastescape Battlemage: [needs:cost] two separate kickers ({G} and/or {1}{U}).
    // Field of Ruin: [needs:other] each player searches for one basic land (only Veteran Explorer's two-basic search).
    // Madcap Experiment: [needs:count] reveal until an artifact, damage equal to the cards revealed.
    // Sunken Citadel: [needs:other] {T}: two mana spendable only on abilities of land sources.
    // Platinum Emperion: [needs:other] your life total can't change.
    // Territorial Kavu: [needs:count] domain P/T (no basic-land-type count); attack mode 1 is a non-cycling discard-draw.
    // Tribal Flames: [needs:count] domain damage (no basic-land-type count).
    for name in W5_MM_SCRIPTED {
        supported(name);
    }
}
