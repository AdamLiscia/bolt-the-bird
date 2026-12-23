//! Cards push 3, desktop lane D9. Scripts in src/scripts/w3_d9.rs. Helpers copied from
//! tests/trc_tb.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// `p`'s untapped lands (what's left to pay with).
fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Puts `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Player 0 attacks (the player on the left) with `who`; stops with the attack triggers waiting.
fn attack_with(g: &mut Game, who: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &a in who {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// Everything unblocked, to the second main phase.
fn to_main2(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
}

#[test]
fn every_lane_w3_d9_card_is_supported() {
    // Parked, one line per card (what each is missing):
    for name in bolt_cards::scripts::W3_D9_SCRIPTED {
        supported(name);
    }
}

#[test]
fn woodland_chasm_enters_tapped_and_taps_for_black_or_green() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Woodland Chasm");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    let l = put(&mut g, 0, "Woodland Chasm");
    g.manual_mana[0] = true;
    let legal = g.legal_actions();
    let colors: Vec<u8> = (0..5)
        .filter(|&c| legal.contains(&Action::TapForMana(l, c)))
        .collect();
    assert_eq!(colors, [2, 4], "black and green only");
    act(&mut g, Action::TapForMana(l, 4));
    assert!(g.players[0].pool[0].colors[4]);
}

#[test]
fn carnage_altar_sacrifices_a_creature_to_draw() {
    let mut g = game2();
    let c = put(&mut g, 0, "Carnage Altar");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let uses = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .filter(|a| matches!(*a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if x == c))
            .collect::<Vec<_>>()
    };
    assert!(uses(&g).is_empty(), "no creature of yours to sacrifice");
    let b = put(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    let a = uses(&g)[0];
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
    assert_eq!(hand_len(&g, 0), h + 1);
    assert_eq!(untapped_lands(&g, 0), 22);
    assert!(!g.obj(c).tapped, "no tap in the cost");
}

#[test]
fn frost_titan_freezes_a_permanent_entering_and_attacking() {
    let mut g = game2();
    let a = put(&mut g, 1, "Sol Ring");
    let b = put(&mut g, 1, "Grizzly Bears");
    let free = put(&mut g, 1, "Llanowar Elves");
    g.objects[free.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Frost Titan");
    cast_with(&mut g, c, pick(vec![Target::Object(a)]));
    assert!(g.obj(a).tapped);
    g.objects[c.0 as usize].since_turn = 0;
    attack_with(&mut g, &[c]);
    run(&mut g, pick(vec![Target::Object(b)]));
    assert!(g.obj(b).tapped);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(a).tapped && g.obj(b).tapped, "neither untaps this time");
    assert!(!g.obj(free).tapped, "the others do");
    turn_of(&mut g, 6, 1);
    assert!(!g.obj(a).tapped && !g.obj(b).tapped, "only the next untap step");
}

#[test]
fn frost_titan_counters_an_opponents_spell_unless_they_pay_two() {
    for (lands, pay, dies) in [(5, true, true), (5, false, false), (4, true, false)] {
        let mut g = game2();
        let t = put(&mut g, 0, "Frost Titan");
        let m = hand(&mut g, 1, "Murder");
        turn_of(&mut g, 4, 1);
        // Leave the opponent `lands` untapped lands, three of them Swamps for Murder.
        let swamps: Vec<ObjId> = named(&g, 1, "Swamp").into_iter().take(lands).collect();
        for l in g.permanents(1).collect::<Vec<_>>() {
            g.objects[l.0 as usize].tapped = !swamps.contains(&l);
        }
        act(&mut g, Action::Cast(m));
        act(&mut g, Action::Target(Target::Object(t)));
        run(&mut g, if pay { yes_or_first } else { no_or_first });
        assert_eq!(g.obj(t).zone == Zone::Graveyard, dies, "{lands} lands, pay {pay}");
        assert_eq!(g.obj(m).zone, Zone::Graveyard);
    }
}

#[test]
fn april_oneil_investigates_for_mutants_ninjas_and_turtles() {
    let mut g = game2();
    put(&mut g, 0, "April O'Neil, Live on the Scene");
    let mut want = 0;
    // A Mutant, a Ninja, a Turtle, then neither.
    for (name, hit) in [
        ("Mona Lisa, Science Geek", true),
        ("Fang of Shigeki", true),
        ("Aegis Turtle", true),
        ("Grizzly Bears", false),
    ] {
        let c = hand(&mut g, 0, name);
        cast_with(&mut g, c, first);
        want += hit as usize;
        assert_eq!(tokens(&g, 0, "Clue").len(), want, "{name}");
    }
    let c = hand(&mut g, 1, "Aegis Turtle");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Clue").len(), want, "an opponent's Turtle");
}

#[test]
fn mirror_of_galadriel_costs_less_for_your_legendary_creatures() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mirror of Galadriel");
    put(&mut g, 0, "Captain Lannery Storm");
    put(&mut g, 0, "Mona Lisa, Science Geek");
    put(&mut g, 0, "Grizzly Bears"); // not legendary
    put(&mut g, 1, "Captain Lannery Storm"); // not yours
    let bolt = on_top(&mut g, 0, "Lightning Bolt");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(m, 0));
    assert_eq!(untapped_lands(&g, 0), 25 - 3, "{{5}} less two");
    let mut scried = false;
    run(&mut g, |g| {
        scried |= matches!(g.pending, Pending::Decide(_));
        first(g)
    });
    assert!(scried, "a choice for the scry");
    assert_eq!(hand_len(&g, 0), h + 1);
    assert!(g.obj(m).tapped);
    let _ = bolt;
}

#[test]
fn notion_rain_surveils_draws_two_and_burns_you() {
    let mut g = game2();
    let deep = on_top(&mut g, 0, "Grizzly Bears");
    let next = on_top(&mut g, 0, "Llanowar Elves");
    let a = on_top(&mut g, 0, "Lightning Bolt");
    let b = on_top(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Notion Rain");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Cast(c));
    // Bin both cards looked at.
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Pick(a), Action::Pick(b), Action::Yes]
            .into_iter()
            .find(|x| l.contains(x))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(g.obj(next).zone, Zone::Hand);
    assert_eq!(g.obj(deep).zone, Zone::Hand);
    assert_eq!(hand_len(&g, 0), h - 1 + 2);
    assert_eq!(life(&g), [38, 40]);
}
