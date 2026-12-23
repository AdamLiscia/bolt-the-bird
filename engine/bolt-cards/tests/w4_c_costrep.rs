//! Cards push 4, core lane costrep: cost reductions and "instead" effects. Scripts in
//! src/scripts/w4_c_costrep.rs; the rules are bolt-core game/w4c_costrep.rs. Helpers copied from
//! tests/w3_c_d.rs.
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
use bolt_core::{LpPbWhy, W4cCostrepAsk};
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
    if let Some(n) = g.def_of(id).loyalty {
        g.objects[id.0 as usize].loyalty = n;
    }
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

/// Passes until `done` (no blocks, and only the attacks it must make; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) if can(g, Action::FinishAttacks) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Seat `q`'s next turn, at its first main phase with priority: every turn before it is played
/// through, cleanup steps included.
fn turn_of(g: &mut Game, q: usize) {
    let now = g.turn;
    advance(g, |g| {
        g.turn > now
            && (g.active, g.step) == (q, Step::Main1)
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

#[test]
fn every_lane_w4_c_costrep_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_COSTREP_SCRIPTED {
        supported(name);
    }
}

// ---- Helpers ----

/// The opponent of seat 0 a test looks at: the only one, or seat 2, who isn't next to seat 0.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn lands_untapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && !g.obj(x).tapped)
        .count()
}

/// Leaves `p` exactly these untapped lands (of the basics `game_n` gives them).
fn leave(g: &mut Game, p: usize, want: &[(&str, usize)]) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for &x in &lands {
        g.objects[x.0 as usize].tapped = true;
    }
    tap_rocks(g, p);
    for &(name, n) in want {
        let mut left = n;
        for &x in &lands {
            if left > 0 && g.def_of(x).name == name {
                g.objects[x.0 as usize].tapped = false;
                left -= 1;
            }
        }
        assert_eq!(left, 0, "{name}");
    }
}

/// Taps `p`'s nonland mana sources, which a count of lands doesn't see.
fn tap_rocks(g: &mut Game, p: usize) {
    let rocks: Vec<ObjId> = g
        .permanents(p)
        .filter(|&x| ["Llanowar Elves", "Sol Ring"].contains(&g.def_of(x).name.as_str()))
        .collect();
    for x in rocks {
        g.objects[x.0 as usize].tapped = true;
    }
}

fn untap(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// The mana it takes to cast `card` with `a` at `targets` (no more than those): what's tapped.
fn paid(g: &Game, p: usize, a: Action, targets: &[ObjId]) -> usize {
    let mut h = g.clone();
    tap_rocks(&mut h, p);
    let before = lands_untapped(&h, p);
    act(&mut h, a);
    for &t in targets {
        act(&mut h, Action::Target(obj(t)));
    }
    if matches!(h.pending, Pending::ChooseTarget(_)) && can(&h, Action::No) {
        act(&mut h, Action::No);
    }
    before - lands_untapped(&h, p)
}

/// `card`, untargeted, costs `p` exactly `n`: that's what's paid, `exact` lands are enough, and with
/// one land fewer (any one of them) it can't be cast.
fn costs(g: &Game, p: usize, card: ObjId, exact: &[(&str, usize)]) {
    let a = Action::Cast(card);
    let n: usize = exact.iter().map(|e| e.1).sum();
    assert_eq!(paid(g, p, a, &[]), n, "the mana paid");
    let mut h = g.clone();
    leave(&mut h, p, exact);
    assert!(can(&h, a), "castable with {exact:?}");
    for i in 0..exact.len() {
        if exact[i].1 == 0 {
            continue;
        }
        let mut less = exact.to_vec();
        less[i].1 -= 1;
        let mut h = g.clone();
        leave(&mut h, p, &less);
        assert!(!can(&h, a), "not castable with {less:?}");
    }
}

/// Passes until player `p` has priority.
fn until_priority(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
}

/// Attacks with `attackers`, each at the player given, from the active player's main phase.
fn attack(g: &mut Game, attackers: &[(ObjId, usize)]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &(c, q) in attackers {
        let a = if g.n_players() == 2 {
            Action::Attack(c)
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// `card` at `target`, cast by seat 0, costs exactly `n`: that's what's paid, `exact` lands are
/// enough for it, and `short` (one land fewer) aren't.
fn costs_at(g: &Game, card: ObjId, target: ObjId, exact: &[(&str, usize)], short: &[(&str, usize)]) {
    let a = Action::Cast(card);
    let n: usize = exact.iter().map(|e| e.1).sum();
    assert_eq!(paid(g, 0, a, &[target]), n, "the mana paid");
    let mut h = g.clone();
    leave(&mut h, 0, exact);
    assert!(can(&h, a), "castable with {exact:?}");
    leave(&mut h, 0, short);
    assert!(!can(&h, a), "not castable with {short:?}");
}

/// Seat `p`'s hand is made to hold exactly `n` cards: Plains come and go.
fn hand_of(g: &mut Game, p: usize, n: usize) {
    while g.players[p].hand.len() < n {
        hand(g, p, "Plains");
    }
    while g.players[p].hand.len() > n {
        let i = g.players[p]
            .hand
            .iter()
            .position(|&c| g.def_of(c).name == "Plains")
            .expect("a Plains to take out");
        let c = g.players[p].hand.remove(i);
        g.objects[c.0 as usize].zone = Zone::Library;
        g.players[p].library.insert(0, c);
    }
}

/// A card on top of seat `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    g.players[p].library.retain(|&x| x != c);
    g.players[p].library.push(c);
    c
}

/// A creature token for `p`: a copy of this card.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].copy_token = true;
    c
}

fn why(g: &Game) -> Option<W4cCostrepAsk> {
    match &g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cCostrepPick(ask),
            ..
        }) => Some(*ask),
        _ => None,
    }
}

/// Passes and takes the first answers until `done`.
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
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

// ---- "... cost {N} less to cast" ----

/// "Killian can't reduce the colored mana requirement of a spell's mana cost." (2021-04-16)
#[test]
fn killian_discounts_spells_that_target_a_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, far(n), "Grizzly Bears");
        let murder = hand(&mut g, 0, "Murder"); // {1}{B}{B}
        assert_eq!(paid(&g, 0, Action::Cast(murder), &[bears]), 3);
        let killian = put(&mut g, 0, "Killian, Ink Duelist");
        costs_at(&g, murder, bears, &[("Swamp", 2)], &[("Swamp", 1), ("Plains", 4)]);
        // It's for "spells you cast", at any creature: his own too.
        assert_eq!(paid(&g, 0, Action::Cast(murder), &[killian]), 2);
        // Nothing off a spell without a creature target.
        let divination = hand(&mut g, 0, "Divination");
        assert_eq!(paid(&g, 0, Action::Cast(divination), &[]), 3);
        // An opponent's Killian isn't yours.
        g.objects[killian.0 as usize].controller = 1;
        assert_eq!(paid(&g, 0, Action::Cast(murder), &[bears]), 3);
    }
}

/// With mana for the discounted price only, the targets that don't get the discount aren't offered.
#[test]
fn killian_prices_each_target() {
    let mut g = game2();
    put(&mut g, 0, "Killian, Ink Duelist");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let spear = hand(&mut g, 0, "Mortality Spear"); // {2}{B}{G}, a nonland permanent
    leave(&mut g, 0, &[("Swamp", 1), ("Forest", 1)]);
    assert!(can(&g, Action::Cast(spear)));
    act(&mut g, Action::Cast(spear));
    let targets = object_targets(&g);
    assert!(
        targets.contains(&bears) && !targets.contains(&ring),
        "{targets:?}"
    );
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(lands_untapped(&g, 0), 0);
}

#[test]
fn mortality_spear_costs_two_less_after_gaining_life() {
    let mut g = game2();
    let ezz = put(&mut g, 0, "Ezzaroot Channeler"); // {T}: You gain 2 life.
    let angel = put(&mut g, 1, "Serra Angel");
    let ring = put(&mut g, 1, "Sol Ring");
    let spear = hand(&mut g, 0, "Mortality Spear");
    costs_at(
        &g,
        spear,
        angel,
        &[("Swamp", 1), ("Forest", 1), ("Plains", 2)],
        &[("Swamp", 1), ("Forest", 1), ("Plains", 1)],
    );
    act(&mut g, Action::Activate(ezz, 0));
    settle(&mut g);
    costs_at(
        &g,
        spear,
        ring,
        &[("Swamp", 1), ("Forest", 1)],
        &[("Swamp", 1), ("Plains", 5)],
    );
    cast_with(&mut g, spear, pick(vec![obj(ring)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    // Only this turn's life counts.
    let again = hand(&mut g, 0, "Mortality Spear");
    turn_of(&mut g, 1);
    turn_of(&mut g, 0);
    untap(&mut g, 0);
    assert_eq!(paid(&g, 0, Action::Cast(again), &[angel]), 4);
}

#[test]
fn grim_reapers_sprint_costs_three_less_after_a_death() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let sprint = hand(&mut g, 0, "Grim Reaper's Sprint"); // {4}{R}
    assert_eq!(paid(&g, 0, Action::Cast(sprint), &[bears]), 5);
    let victim = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(victim)]));
    costs_at(
        &g,
        sprint,
        bears,
        &[("Mountain", 1), ("Plains", 1)],
        &[("Mountain", 1)],
    );
}

/// The additional combat comes after the main phase it entered in, then the turn goes on: no main
/// phase follows that combat, and nothing untaps as it begins.
#[test]
fn grim_reapers_sprint_untaps_and_adds_a_combat() {
    for from_second in [false, true] {
        let mut g = game2();
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, 0, "Llanowar Elves");
        let sprint = hand(&mut g, 0, "Grim Reaper's Sprint");
        if from_second {
            until(&mut g, |g| {
                g.step == Step::Main2 && g.pending == Pending::Priority(0)
            });
        }
        g.objects[bears.0 as usize].tapped = true;
        g.objects[angel.0 as usize].tapped = true;
        cast_with(&mut g, sprint, pick(vec![obj(bears)]));
        assert!(
            !g.obj(bears).tapped && !g.obj(angel).tapped,
            "each creature untapped"
        );
        assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
        assert!(g.keywords(bears).has(Keywords::HASTE));
        g.objects[angel.0 as usize].tapped = true; // it stays tapped as that combat begins
        let turn = g.turn;
        let mut steps = vec![g.step];
        let mut guard = 0;
        while g.turn == turn {
            guard += 1;
            assert!(guard < 500);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                _ => first(&g),
            };
            act(&mut g, a);
            if g.turn == turn && steps.last() != Some(&g.step) {
                steps.push(g.step);
                if g.step == Step::BeginCombat {
                    assert!(g.obj(angel).tapped, "no untapping");
                }
            }
        }
        let combats = steps.iter().filter(|&&s| s == Step::DeclareAttackers).count();
        let mains = steps.iter().filter(|&&s| s == Step::Main2).count();
        assert_eq!(combats, if from_second { 1 } else { 2 }, "{steps:?}");
        assert_eq!(mains, 1, "{steps:?}");
    }
}

/// "If the creature Grim Reaper's Sprint would enchant is an illegal target ... you won't untap your
/// creatures or get an additional combat phase." (2024-03-08)
#[test]
fn grim_reapers_sprint_does_nothing_without_its_target() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 0, "Llanowar Elves");
    g.objects[elves.0 as usize].tapped = true;
    let sprint = hand(&mut g, 0, "Grim Reaper's Sprint");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(sprint));
    act(&mut g, Action::Target(obj(bears)));
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!(zone(&g, sprint), Zone::Graveyard);
    assert!(g.obj(elves).tapped);
    assert!(g.extra_combats.is_empty());
}

#[test]
fn banish_to_another_universe_counts_each_historic_permanent_once() {
    for n in [2, 4] {
        let mut g = multi(n);
        let angel = put(&mut g, far(n), "Serra Angel");
        let banish = hand(&mut g, 0, "Banish to Another Universe"); // {4}{W}
        costs(&g, 0, banish, &[("Plains", 1), ("Island", 4)]);
        put(&mut g, 0, "Mox Amber"); // a legendary artifact: once
        put(&mut g, 0, "Serra Angel"); // not historic
        put(&mut g, 1, "Sol Ring"); // not yours
        let amber = named(&g, 0, "Mox Amber")[0];
        g.objects[amber.0 as usize].tapped = true;
        costs(&g, 0, banish, &[("Plains", 1), ("Island", 3)]);
        put(&mut g, 0, "Killian, Ink Duelist"); // legendary
        let saga = put(&mut g, 0, "Urza's Saga");
        g.objects[saga.0 as usize].tapped = true;
        assert_eq!(paid(&g, 0, Action::Cast(banish), &[]), 2);
        // Exiled until it leaves.
        cast_with(&mut g, banish, pick(vec![obj(angel)]));
        assert_eq!(zone(&g, angel), Zone::Exile);
        let spear = hand(&mut g, 0, "Mortality Spear");
        untap(&mut g, 0);
        cast_with(&mut g, spear, pick(vec![obj(banish)]));
        assert_eq!(zone(&g, angel), Zone::Battlefield);
        assert_eq!(g.obj(angel).controller, far(n));
    }
}

/// "To determine the total cost of a spell, start with the mana cost or alternative cost (such as a
/// flashback cost) you're paying, add any cost increases, then apply any cost reductions." The
/// reduction is only for this way (flashback).
#[test]
fn visions_of_glory_flashback_counts_your_commander() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    let held = hand(&mut g, 0, "Visions of Glory"); // {4}{W}
    costs(&g, 0, held, &[("Plains", 1), ("Island", 4)]);
    let visions = graveyard(&mut g, 0, "Visions of Glory"); // flashback {8}{W}{W}
    let bello = g.commanders[0].expect("a commander");
    let mv = g.def_of(bello).cost.mana_value() as usize;
    assert!(mv > 0 && mv < 8);
    let a = Action::CastFlashback(visions);
    assert_eq!(paid(&g, 0, a, &[]), 10 - mv, "in the command zone");
    leave(&mut g, 0, &[("Plains", 5), ("Island", 5 - mv)]);
    assert!(can(&g, a));
    leave(&mut g, 0, &[("Plains", 5), ("Island", 4 - mv)]);
    assert!(!can(&g, a));
    untap(&mut g, 0);
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Human").len(), 1);
    assert_eq!(zone(&g, visions), Zone::Exile);
    // The next one sees two creatures, whatever an opponent controls.
    untap(&mut g, 0);
    put(&mut g, 1, "Serra Angel");
    cast_with(&mut g, held, first);
    assert_eq!(tokens(&g, 0, "Human").len(), 3);
}

/// "Hamza's first ability affects only generic mana costs. It can't reduce the total cost to cast the
/// spell below {G}{W}." (2020-11-10)
#[test]
fn hamza_counts_creatures_with_plus_counters() {
    let mut g = game2();
    let hamza = hand(&mut g, 0, "Hamza, Guardian of Arashin"); // {4}{G}{W}
    costs(&g, 0, hamza, &[("Forest", 1), ("Plains", 1), ("Island", 4)]);
    for i in 0..5 {
        let c = put(&mut g, 0, "Grizzly Bears");
        g.objects[c.0 as usize].counters = 1 + i; // each creature once, however many counters
    }
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[theirs.0 as usize].counters = 1;
    put(&mut g, 0, "Grizzly Bears"); // no counter
    costs(&g, 0, hamza, &[("Forest", 1), ("Plains", 1)]);
    let angel = hand(&mut g, 0, "Serra Angel"); // {3}{W}{W}
    assert_eq!(paid(&g, 0, Action::Cast(angel), &[]), 5);
    put(&mut g, 0, "Hamza, Guardian of Arashin");
    costs(&g, 0, angel, &[("Plains", 2)]);
    let divination = hand(&mut g, 0, "Divination");
    assert_eq!(
        paid(&g, 0, Action::Cast(divination), &[]),
        3,
        "creature spells only"
    );
}

#[test]
fn valiant_changeling_counts_creature_types_up_to_five() {
    let mut g = game2();
    let valiant = hand(&mut g, 0, "Valiant Changeling"); // {5}{W}{W}
    costs(&g, 0, valiant, &[("Plains", 2), ("Island", 5)]);
    put(&mut g, 0, "Serra Angel"); // Angel
    put(&mut g, 0, "Serra Angel"); // the same type
    put(&mut g, 1, "Grizzly Bears"); // not yours
    assert_eq!(paid(&g, 0, Action::Cast(valiant), &[]), 6);
    let elves = put(&mut g, 0, "Llanowar Elves"); // Elf Druid
    g.objects[elves.0 as usize].tapped = true;
    assert_eq!(paid(&g, 0, Action::Cast(valiant), &[]), 4);
    put(&mut g, 0, "Changeling Outcast"); // every creature type: {5} at most
    costs(&g, 0, valiant, &[("Plains", 2)]);
    cast_with(&mut g, valiant, first);
    assert!(g.has_subtype(valiant, "Goblin"));
    assert!(g.keywords(valiant).has(Keywords::DOUBLE_STRIKE));
}

/// "Primeval Protector's ability can't reduce its cost below {G}." (2016-11-08) All opponents count.
#[test]
fn primeval_protector_counts_every_opponents_creatures() {
    let mut g = multi(4);
    let protector = hand(&mut g, 0, "Primeval Protector"); // {10}{G}
    assert_eq!(paid(&g, 0, Action::Cast(protector), &[]), 11);
    let mine = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 3, "Grizzly Bears");
    assert_eq!(paid(&g, 0, Action::Cast(protector), &[]), 8);
    for _ in 0..10 {
        put(&mut g, 2, "Grizzly Bears");
    }
    costs(&g, 0, protector, &[("Forest", 1)]);
    cast_with(&mut g, protector, first);
    assert_eq!(g.obj(mine).counters, 1);
    assert_eq!(g.obj(theirs).counters, 0);
    assert_eq!(g.obj(protector).counters, 0, "each other creature");
}

/// "The mana value of a land card is 0." (2022-04-29)
#[test]
fn oskar_counts_mana_values_in_your_graveyard() {
    let mut g = game2();
    let oskar = hand(&mut g, 0, "Oskar, Rubbish Reclaimer"); // {3}{U}{B}
    costs(&g, 0, oskar, &[("Island", 1), ("Swamp", 1), ("Plains", 3)]);
    graveyard(&mut g, 0, "Lightning Bolt");
    graveyard(&mut g, 0, "Sol Ring"); // 1 again
    graveyard(&mut g, 1, "Serra Angel"); // not yours
    costs(&g, 0, oskar, &[("Island", 1), ("Swamp", 1), ("Plains", 2)]);
    graveyard(&mut g, 0, "Plains"); // 0
    graveyard(&mut g, 0, "Grizzly Bears"); // 2
    graveyard(&mut g, 0, "Serra Angel"); // 5
    costs(&g, 0, oskar, &[("Island", 1), ("Swamp", 1)]);
}

/// "You may cast the spell immediately. You must pay all costs for a spell cast this way."
/// (2022-04-29) A discarded land doesn't trigger it.
#[test]
fn oskar_casts_what_you_discard() {
    for (name, land) in [("Lightning Bolt", false), ("Plains", true)] {
        let mut g = game2();
        put(&mut g, 0, "Oskar, Rubbish Reclaimer");
        let looter = put(&mut g, 0, "Merfolk Looter"); // {T}: Draw a card, then discard a card.
        let card = hand(&mut g, 0, name);
        act(&mut g, Action::Activate(looter, 0));
        until(&mut g, |g| can(g, Action::Discard(card)));
        act(&mut g, Action::Discard(card));
        if land {
            settle(&mut g);
            assert_eq!(zone(&g, card), Zone::Graveyard);
            assert!(!can(&g, Action::Cast(card)));
            continue;
        }
        assert!(!g.items.is_empty() || !g.triggered.is_empty(), "the trigger");
        until(&mut g, |g| can(g, Action::Cast(card)));
        let mut declined = g.clone();
        let (before, theirs) = (lands_untapped(&g, 0), g.players[1].life);
        act(&mut g, Action::Cast(card));
        act(&mut g, Action::Target(Target::Player(1)));
        assert_eq!(before - lands_untapped(&g, 0), 1, "paid for");
        settle(&mut g);
        assert_eq!(g.players[1].life, theirs - 3);
        assert_eq!(zone(&g, card), Zone::Graveyard);
        // "You may": passing leaves it there, and the chance is gone.
        act(&mut declined, Action::PassPriority);
        settle(&mut declined);
        assert_eq!(zone(&declined, card), Zone::Graveyard);
        assert!(!can(&declined, Action::Cast(card)));
    }
}

// ---- "This ability costs {N} less to activate ..." ----

/// One opponent must control the four nonbasic lands alone (four seats: seat 2, not next to you).
#[test]
fn razorlash_transmogrant_comes_back_cheaper() {
    let mut g = multi(4);
    let zombie = graveyard(&mut g, 0, "Razorlash Transmogrant");
    let a = Action::Activate(zombie, 0); // {4}{B}{B}
    assert_eq!(paid(&g, 0, a, &[]), 6);
    let nonbasics = |g: &mut Game, p: usize, n: usize| {
        for _ in 0..n {
            put(g, p, "Darksteel Citadel");
        }
    };
    nonbasics(&mut g, 1, 2);
    nonbasics(&mut g, 2, 3);
    assert_eq!(paid(&g, 0, a, &[]), 6, "no opponent has four");
    nonbasics(&mut g, 2, 1);
    assert_eq!(paid(&g, 0, a, &[]), 2);
    leave(&mut g, 0, &[("Swamp", 2)]);
    assert!(can(&g, a));
    let mut h = g.clone();
    leave(&mut h, 0, &[("Swamp", 1), ("Plains", 5)]);
    assert!(!can(&h, a), "{{B}}{{B}} stays");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(zone(&g, zombie), Zone::Battlefield);
    assert_eq!((g.obj(zombie).counters, g.power(zombie)), (1, 4));
    assert!(g.def_of(zombie).cant_block);
}

#[test]
fn mariposa_military_base_offers_rad_counters_for_entering_tapped() {
    for yes in [true, false] {
        let mut g = game2();
        let base = hand(&mut g, 0, "Mariposa Military Base");
        act(&mut g, Action::PlayLand(base));
        assert_eq!(why(&g), Some(W4cCostrepAsk::EnterTappedRad));
        assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
        act(&mut g, if yes { Action::Yes } else { Action::No });
        assert_eq!(g.pending, Pending::Priority(0), "you keep priority");
        assert_eq!(g.obj(base).tapped, yes);
        assert_eq!(g.t8.rad[0].0, if yes { 2 } else { 0 });
        assert_eq!(g.t8.rad[1].0, 0);
        g.objects[base.0 as usize].tapped = false;
        let a = Action::Activate(base, 0); // {5}, {T}
                                           // `paid` counts the Base too: it taps as part of the cost.
        assert_eq!(paid(&g, 0, a, &[]), 1 + if yes { 3 } else { 5 });
        leave(&mut g, 0, &[("Plains", if yes { 3 } else { 5 })]);
        let mut short = g.clone();
        leave(&mut short, 0, &[("Plains", if yes { 2 } else { 4 })]);
        // The land itself can't pay for its own {T} ability.
        g.objects[base.0 as usize].tapped = false;
        short.objects[base.0 as usize].tapped = false;
        assert!(can(&g, a) && !can(&short, a));
        let cards = g.players[0].hand.len();
        act(&mut g, a);
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), cards + 1);
    }
}

/// "As this enters" choices are made before anything sees it enter (CR 614.12): Amulet of Vigor
/// ("whenever a permanent you control enters tapped, untap it") triggers for a tapped Base only,
/// played or put onto the battlefield, for seat 2 at four seats too.
#[test]
fn mariposa_is_seen_entering_tapped_or_untapped() {
    for (n, seat, yes, played) in [
        (2, 0, true, true),
        (2, 0, false, true),
        (2, 0, true, false),
        (2, 0, false, false),
        (4, 2, true, true),
        (4, 2, false, true),
    ] {
        let mut g = multi(n);
        if seat != 0 {
            turn_of(&mut g, seat);
        }
        put(&mut g, seat, "Amulet of Vigor");
        let atlas = put(&mut g, seat, "Walking Atlas"); // {T}: put a land card from your hand
        let base = hand(&mut g, seat, "Mariposa Military Base");
        if played {
            act(&mut g, Action::PlayLand(base));
        } else {
            act(&mut g, Action::Activate(atlas, 0));
            let mut guard = 0;
            while why(&g).is_none() {
                guard += 1;
                assert!(guard < 50, "stuck at {:?} {:?}", g.pending, g.decision);
                let a = if can(&g, Action::Pick(base)) {
                    Action::Pick(base)
                } else if matches!(g.pending, Pending::Priority(_)) {
                    Action::PassPriority
                } else {
                    yes_or_first(&g)
                };
                act(&mut g, a);
            }
        }
        assert_eq!(why(&g), Some(W4cCostrepAsk::EnterTappedRad));
        assert_eq!(g.pending, Pending::Decide(seat));
        assert!(g.items.is_empty() && g.triggered.is_empty(), "nothing saw it yet");
        act(&mut g, if yes { Action::Yes } else { Action::No });
        assert_eq!(g.obj(base).tapped, yes);
        let saw =
            !g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::ChooseTarget(_));
        assert_eq!(saw, yes, "Amulet of Vigor sees it enter tapped");
        settle(&mut g);
        assert!(!g.obj(base).tapped);
        assert_eq!(g.t8.rad[seat].0, if yes { 2 } else { 0 });
    }
}

/// Whether the game is asking which of "enters tapped" and "enter untapped" comes last (lane bugs16).
fn asks_untapped(g: &Game) -> bool {
    matches!(
        &g.decision,
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4Bugs16EntersUntapped,
            ..
        })
    )
}

/// "Lands you control enter untapped" (Horizon Explorer, Spelunking) applies to it as well: its
/// controller orders the two (CR 616.1), and gets the rad counters whichever comes last. Declined,
/// there's nothing to order.
#[test]
fn mariposa_and_lands_enter_untapped_ask_the_order() {
    for n in [2, 4] {
        for name in ["Horizon Explorer", "Spelunking"] {
            let mut g = multi(n);
            put(&mut g, 0, name);
            let base = hand(&mut g, 0, "Mariposa Military Base");
            act(&mut g, Action::PlayLand(base));
            let mut no = g.clone();
            act(&mut g, Action::Yes);
            assert!(asks_untapped(&g), "{name}: {:?}", g.decision);
            assert_eq!(g.pending, Pending::Decide(0));
            assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
            for (a, tapped) in [(Action::Yes, false), (Action::No, true)] {
                let mut h = g.clone();
                act(&mut h, a);
                assert_eq!(h.pending, Pending::Priority(0), "{name}: asked once");
                assert_eq!((h.obj(base).tapped, h.t8.rad[0].0), (tapped, 2), "{name}");
            }
            act(&mut no, Action::No);
            assert_eq!(no.pending, Pending::Priority(0), "{name}");
            assert_eq!((no.obj(base).tapped, no.t8.rad[0].0), (false, 0), "{name}");
        }
    }
}

/// An opponent's Archon of Emeria has it enter tapped as well: the order is still asked once, whether
/// its controller takes the rad counters or not.
#[test]
fn mariposa_under_spelunking_and_archon_of_emeria_asks_the_order_once() {
    for take in [true, false] {
        for untapped in [true, false] {
            let mut g = game2();
            put(&mut g, 0, "Spelunking");
            put(&mut g, 1, "Archon of Emeria");
            let base = hand(&mut g, 0, "Mariposa Military Base");
            act(&mut g, Action::PlayLand(base));
            assert_eq!(why(&g), Some(W4cCostrepAsk::EnterTappedRad));
            act(&mut g, if take { Action::Yes } else { Action::No });
            assert!(asks_untapped(&g), "{:?}", g.decision);
            act(&mut g, if untapped { Action::Yes } else { Action::No });
            assert_eq!(g.pending, Pending::Priority(0), "asked once");
            assert_eq!(g.obj(base).tapped, !untapped);
            assert_eq!(g.t8.rad[0].0, if take { 2 } else { 0 });
        }
    }
}

/// The two rad counters mill at your next precombat main phase, as any rad counters do.
#[test]
fn mariposa_rad_counters_mill() {
    let mut g = game2();
    let base = hand(&mut g, 0, "Mariposa Military Base");
    act(&mut g, Action::PlayLand(base));
    act(&mut g, Action::Yes);
    turn_of(&mut g, 1);
    let life = g.players[0].life;
    let top = on_top(&mut g, 0, "Grizzly Bears");
    let second = on_top(&mut g, 0, "Grizzly Bears");
    let drawn = on_top(&mut g, 0, "Plains");
    turn_of(&mut g, 0);
    settle(&mut g);
    assert_eq!(zone(&g, drawn), Zone::Hand);
    assert_eq!(
        (zone(&g, top), zone(&g, second)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(g.players[0].life, life - 2);
    assert_eq!(g.t8.rad[0].0, 0);
}

/// "The card you wish to cycle counts when determining whether you have seven or more cards in
/// hand." "You still discard the card with cycling to activate the ability." (2017-04-18)
#[test]
fn new_perspectives_cycles_for_nothing_with_seven_cards() {
    let mut g = game2();
    let decree = hand(&mut g, 0, "Decree of Pain"); // cycling {3}{B}{B}
    let a = Action::Activate(decree, 0);
    hand_of(&mut g, 0, 7);
    assert_eq!(paid(&g, 0, a, &[]), 5);
    let new = put(&mut g, 0, "New Perspectives");
    assert_eq!(paid(&g, 0, a, &[]), 0);
    leave(&mut g, 0, &[]);
    assert!(can(&g, a));
    let mut h = g.clone();
    hand_of(&mut h, 0, 6);
    assert!(!can(&h, a), "six cards");
    let mut h = g.clone();
    h.objects[new.0 as usize].controller = 1;
    assert!(!can(&h, a), "an opponent's");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(zone(&g, decree), Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), 7, "one discarded, one drawn");
}

/// Every cycling cost, not only mana; increases still apply to the {0} (CR 118.9d), and an {X} other
/// than 0 needs the printed cost.
#[test]
fn new_perspectives_replaces_the_whole_cycling_cost() {
    let mut g = game2();
    put(&mut g, 0, "New Perspectives");
    let wraith = hand(&mut g, 0, "Street Wraith"); // Cycling—Pay 2 life.
    let autumn = hand(&mut g, 0, "Edge of Autumn"); // Cycling—Sacrifice a land.
    let typhoon = hand(&mut g, 0, "Shark Typhoon"); // Cycling {X}{1}{U}
    hand_of(&mut g, 0, 8);
    let life = g.players[0].life;
    let mut h = g.clone();
    act(&mut h, Action::Activate(wraith, 0));
    settle(&mut h);
    assert_eq!((h.players[0].life, zone(&h, wraith)), (life, Zone::Graveyard));
    let mut h = g.clone();
    let lands = h.permanents(0).count();
    act(&mut h, Action::Activate(autumn, 0));
    settle(&mut h);
    assert_eq!(
        (h.permanents(0).count(), zone(&h, autumn)),
        (lands, Zone::Graveyard)
    );
    let x = |x: u8| Action::ActivateX {
        id: typhoon,
        n: 0,
        victim: None,
        x,
    };
    assert_eq!(paid(&g, 0, x(0), &[]), 0);
    assert_eq!(paid(&g, 0, x(1), &[]), 3);
    leave(&mut g, 0, &[]);
    assert!(can(&g, x(0)) && !can(&g, x(1)));
    put(&mut g, 1, "Suppression Field"); // activated abilities cost {2} more
    assert!(!can(&g, Action::Activate(wraith, 0)));
    untap(&mut g, 0);
    assert_eq!(paid(&g, 0, Action::Activate(wraith, 0), &[]), 2);
}

/// "Certain older cards have variants of cycling, such as basic landcycling or Wizardcycling. New
/// Perspectives gives these abilities an alternate activation cost as well." (2017-04-18)
#[test]
fn new_perspectives_covers_landcycling_and_typecycling() {
    for (name, cost) in [("Ash Barrens", 1), ("Step Through", 2)] {
        let mut g = game2();
        let card = hand(&mut g, 0, name);
        let n = g
            .def_of(card)
            .activated
            .iter()
            .position(|a| a.from_hand_discard)
            .expect("cycling");
        let a = Action::Activate(card, n);
        hand_of(&mut g, 0, 7);
        assert_eq!(paid(&g, 0, a, &[]), cost, "{name}");
        put(&mut g, 0, "New Perspectives");
        assert_eq!(paid(&g, 0, a, &[]), 0, "{name}");
        leave(&mut g, 0, &[]);
        let mut six = g.clone();
        hand_of(&mut six, 0, 6);
        assert!(can(&g, a) && !can(&six, a), "{name}");
        act(&mut g, a);
        assert_eq!(zone(&g, card), Zone::Graveyard, "{name} is discarded");
    }
}

#[test]
fn new_perspectives_draws_three() {
    let mut g = game2();
    let new = hand(&mut g, 0, "New Perspectives");
    let before = g.players[0].hand.len();
    cast_with(&mut g, new, first);
    assert_eq!(g.players[0].hand.len(), before - 1 + 3);
}

// ---- "That much life plus 1" (CR 616.1) ----

/// "If you somehow control two Bilbo, Birthday Celebrants and you would gain life, you gain that much
/// life plus 2." (2023-06-16)
#[test]
fn bilbo_and_honor_troll_add_one_each() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ezz = put(&mut g, 0, "Ezzaroot Channeler"); // {T}: You gain 2 life.
        let pridemate = put(&mut g, 0, "Ajani's Pridemate"); // whenever you gain life, a counter
        put(&mut g, 0, "Bilbo, Birthday Celebrant");
        put(&mut g, 0, "Honor Troll");
        put(&mut g, 0, "Honor Troll");
        put(&mut g, 0, "Angel of Vitality"); // the same words
        put(&mut g, far(n), "Honor Troll"); // not yours
        let before = life(&g);
        act(&mut g, Action::Activate(ezz, 0));
        settle(&mut g);
        let mut after = before.clone();
        after[0] += 2 + 4;
        assert_eq!(life(&g), after);
        assert_eq!(g.obj(pridemate).counters, 1, "one event");
    }
}

#[test]
fn honor_troll_grows_at_25_life() {
    let mut g = game2();
    let troll = put(&mut g, 0, "Honor Troll");
    assert_eq!((g.power(troll), g.toughness(troll)), (4, 4));
    assert!(g.keywords(troll).has(Keywords::VIGILANCE));
    g.players[0].life = 24;
    assert_eq!((g.power(troll), g.toughness(troll)), (2, 3));
}

/// With a doubler the player who gains the life chooses the order: 2, plus 1, doubled is 6; doubled,
/// plus 1 is 5. Each applies once.
#[test]
fn the_player_orders_plus_one_and_a_doubler() {
    let mut g = game2();
    let ezz = put(&mut g, 0, "Ezzaroot Channeler");
    let bilbo = put(&mut g, 0, "Bilbo, Birthday Celebrant");
    let double = put(&mut g, 0, "Rhox Faithmender");
    let pridemate = put(&mut g, 0, "Ajani's Pridemate");
    let start = g.players[0].life;
    act(&mut g, Action::Activate(ezz, 0));
    until(&mut g, |g| g.decision.is_some());
    assert_eq!(why(&g), Some(W4cCostrepAsk::LifeNext));
    assert_eq!(g.pending, Pending::Decide(0));
    assert_eq!(g.players[0].life, start, "nothing gained yet");
    let mut l = g.legal_actions();
    l.sort_by_key(|a| format!("{a:?}"));
    let mut want = vec![Action::Pick(bilbo), Action::Pick(double)];
    want.sort_by_key(|a| format!("{a:?}"));
    assert_eq!(l, want);
    for (pick, total) in [(bilbo, 6), (double, 5)] {
        let mut h = g.clone();
        act(&mut h, Action::Pick(pick));
        settle(&mut h);
        assert_eq!(h.players[0].life, start + total);
        assert_eq!(h.obj(pridemate).counters, 1, "one life gain");
        assert_eq!(h.life_gained_this_turn[0], total);
    }
}

/// Plague Drone: "that player loses that much life instead". Applied first, it's no longer a life
/// gain, so the +1 has nothing to apply to. Seat 2's Drone, at four seats.
#[test]
fn the_player_orders_plus_one_and_losing_it_instead() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ezz = put(&mut g, 0, "Ezzaroot Channeler");
        let troll = put(&mut g, 0, "Honor Troll");
        let drone = put(&mut g, far(n), "Plague Drone");
        let pridemate = put(&mut g, 0, "Ajani's Pridemate");
        let start = g.players[0].life;
        act(&mut g, Action::Activate(ezz, 0));
        until(&mut g, |g| g.decision.is_some());
        assert_eq!(g.pending, Pending::Decide(0), "whose life it is chooses");
        for (pick, lost) in [(troll, 3), (drone, 2)] {
            let mut h = g.clone();
            act(&mut h, Action::Pick(pick));
            settle(&mut h);
            assert_eq!(h.players[0].life, start - lost);
            assert_eq!(h.obj(pridemate).counters, 0, "no life was gained");
        }
    }
}

/// "Each creature with lifelink dealing combat damage causes a separate life-gaining event."
/// (2023-06-16) The question comes before anyone could lose the game to the damage.
#[test]
fn lifelink_damage_asks_before_state_based_actions() {
    let mut g = game2();
    let killian = put(&mut g, 0, "Killian, Ink Duelist"); // 2/2 lifelink
    let bilbo = put(&mut g, 0, "Bilbo, Birthday Celebrant");
    put(&mut g, 0, "Rhox Faithmender");
    let start = g.players[0].life;
    attack(&mut g, &[(killian, 1)]);
    until(&mut g, |g| g.decision.is_some());
    assert_eq!(why(&g), Some(W4cCostrepAsk::LifeNext));
    act(&mut g, Action::Pick(bilbo));
    assert_eq!(g.players[0].life, start + 6);
    assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
}

#[test]
fn bilbo_searches_for_any_number_of_creatures() {
    let mut g = game2();
    let bilbo = put(&mut g, 0, "Bilbo, Birthday Celebrant");
    let found: Vec<ObjId> = (0..3).map(|_| on_top(&mut g, 0, "Grizzly Bears")).collect();
    let left = on_top(&mut g, 0, "Serra Angel");
    let warden = put(&mut g, 1, "Soul Warden");
    let a = Action::Activate(bilbo, 0);
    g.players[0].life = 110;
    assert!(!can(&g, a));
    g.players[0].life = 111;
    let theirs = g.players[1].life;
    assert!(can(&g, a));
    act(&mut g, a);
    assert_eq!(zone(&g, bilbo), Zone::Exile, "a cost");
    run(&mut g, |g| {
        let l = g.legal_actions();
        found
            .iter()
            .map(|&c| Action::Pick(c))
            .find(|a| l.contains(a))
            .unwrap_or(if l.contains(&Action::No) { Action::No } else { l[0] })
    });
    assert!(found.iter().all(|&c| zone(&g, c) == Zone::Battlefield));
    assert_eq!(zone(&g, left), Zone::Library, "any number");
    assert_eq!(g.players[1].life, theirs + 3, "Soul Warden {warden:?} saw each");
}

// ---- Exploring twice ----

/// The Map that Topography Tracker makes, on the Tracker itself.
fn explore_with(g: &mut Game, who: ObjId, f: impl FnMut(&Game) -> Action) {
    let map = tokens(g, 0, "Map")[0];
    act(g, Action::Activate(map, 0));
    act(g, Action::Target(obj(who)));
    run(g, f);
}

/// "If you reveal a nonland card when a creature explores and leave it on top of your library, then
/// the creature explores again immediately afterwards, you'll reveal the same card again."
/// (2023-11-10)
#[test]
fn topography_tracker_explores_again() {
    let mut g = game2();
    let tracker = hand(&mut g, 0, "Topography Tracker");
    cast_with(&mut g, tracker, first);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let under = on_top(&mut g, 0, "Plains");
    let top = on_top(&mut g, 0, "Serra Angel");
    let mut kept = g.clone();
    explore_with(&mut kept, bears, no_or_first);
    assert_eq!(kept.obj(bears).counters, 2, "the same card, twice");
    assert_eq!(kept.players[0].library.last(), Some(&top));
    explore_with(&mut g, bears, |g| {
        assert_eq!(why(g), Some(W4cCostrepAsk::ExploreGraveyard));
        assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
        Action::Yes
    });
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(zone(&g, top), Zone::Graveyard);
    assert_eq!(zone(&g, under), Zone::Hand, "then a land");
}

/// Two Trackers: each applies once to every exploring, so four times; an opponent's doesn't help you.
#[test]
fn two_topography_trackers_explore_four_times() {
    let mut g = game2();
    let tracker = hand(&mut g, 0, "Topography Tracker");
    cast_with(&mut g, tracker, first);
    put(&mut g, 1, "Topography Tracker");
    let lands: Vec<ObjId> = (0..5).map(|_| on_top(&mut g, 0, "Plains")).collect();
    let mut one = g.clone();
    explore_with(&mut one, tracker, first);
    assert_eq!(lands.iter().filter(|&&c| zone(&one, c) == Zone::Hand).count(), 2);
    put(&mut g, 0, "Topography Tracker");
    explore_with(&mut g, tracker, first);
    assert_eq!(lands.iter().filter(|&&c| zone(&g, c) == Zone::Hand).count(), 4);
    assert_eq!(g.obj(tracker).counters, 0);
}

// ---- The Master, Multiplied ----

/// "The ability will trigger, but you won't exile the tokens when it resolves. Since the tokens also
/// have myriad, attacking with each of them will cause that myriad ability to trigger, causing the
/// Master to, well ... multiply." (2023-10-13)
#[test]
fn the_masters_copies_stay() {
    let mut g = multi(4);
    put(&mut g, 0, "The Master, Multiplied");
    let master = named(&g, 0, "The Master, Multiplied")[0];
    attack(&mut g, &[(master, 1)]);
    let turn = g.turn;
    until_yes(&mut g, |g| g.step == Step::Main2 && g.turn == turn);
    let all = named(&g, 0, "The Master, Multiplied");
    assert_eq!(all.len(), 3, "one card, two tokens: no legend rule, no exile");
    turn_of(&mut g, 1);
    turn_of(&mut g, 0);
    assert_eq!(named(&g, 0, "The Master, Multiplied").len(), 3);
    // "If, while you control The Master, Multiplied, you also control a token legendary permanent and
    // a single nontoken legendary permanent with the same name, the legend rule will not cause you to
    // put either one into your graveyard." (2024-04-12)
    assert_eq!(zone(&g, master), Zone::Battlefield);
    // Another card with that name is under the rule with the first (the tokens aren't).
    let other = hand(&mut g, 0, "The Master, Multiplied");
    cast_with(&mut g, other, first);
    assert_eq!(named(&g, 0, "The Master, Multiplied").len(), 3);
    assert_eq!(tokens(&g, 0, "The Master, Multiplied").len(), 2);
}

/// "Although the tokens enter the battlefield attacking, they were never declared as attackers.
/// Abilities that trigger whenever a creature attacks won't trigger, including the myriad ability of
/// the tokens." (2023-10-13) Shared Animosity would make a token that triggered it bigger.
#[test]
fn the_masters_copies_arent_declared_as_attackers() {
    let mut g = multi(4);
    let master = put(&mut g, 0, "The Master, Multiplied");
    put(&mut g, 0, "Shared Animosity"); // whenever a creature you control attacks
    attack(&mut g, &[(master, 1)]);
    until_yes(&mut g, |g| g.step != Step::DeclareAttackers);
    let made = tokens(&g, 0, "The Master, Multiplied");
    assert_eq!(made.len(), 2, "their own myriad didn't trigger");
    for &t in &made {
        assert!(g.combat.as_ref().expect("in combat").attackers.contains(&t));
        assert_eq!(g.power(t), 4, "Shared Animosity didn't trigger for it");
    }
}

/// A token you control but don't own (taken from an opponent) is protected from your triggers.
#[test]
fn the_master_protects_a_token_you_took() {
    let mut g = game2();
    put(&mut g, 0, "The Master, Multiplied");
    let bears = token(&mut g, 1, "Grizzly Bears");
    g.objects[bears.0 as usize].controller = 0;
    assert_eq!((g.obj(bears).owner, g.obj(bears).controller), (1, 0));
    let fleshbag = hand(&mut g, 0, "Fleshbag Marauder");
    let mut mine = Vec::new();
    cast_with(&mut g, fleshbag, |g| {
        if g.pending == Pending::Decide(0) {
            mine.extend(g.legal_actions());
        }
        first(g)
    });
    assert!(!mine.contains(&Action::Pick(bears)), "{mine:?}");
    assert_eq!(zone(&g, bears), Zone::Battlefield);
}

/// Delayed triggers on a token you took: yours (made after you took it) does nothing to it and is used
/// up; its creator's is an opponent's trigger, so it still exiles or sacrifices the token.
#[test]
fn the_master_stops_only_your_own_delayed_triggers() {
    for exile in [true, false] {
        for theirs in [true, false] {
            let mut g = game2();
            put(&mut g, 0, "The Master, Multiplied");
            let ezz = put(&mut g, 0, "Ezzaroot Channeler");
            let bears = token(&mut g, 1, "Grizzly Bears");
            let delay = |g: &mut Game| {
                let o = &mut g.objects[bears.0 as usize];
                if exile {
                    o.exile_at_end = true;
                } else {
                    o.sacrifice_at_end = true;
                }
            };
            if theirs {
                delay(&mut g);
            }
            act(&mut g, Action::Activate(ezz, 0)); // something resolves
            settle(&mut g);
            g.objects[bears.0 as usize].controller = 0;
            if !theirs {
                delay(&mut g);
            }
            let turn = g.turn;
            until(&mut g, |g| g.turn > turn);
            assert_eq!(
                zone(&g, bears) == Zone::Battlefield,
                !theirs,
                "exile {exile}, theirs {theirs}"
            );
            if !theirs {
                turn_of(&mut g, 0);
                turn_of(&mut g, 1);
                assert_eq!(zone(&g, bears), Zone::Battlefield, "used up");
            }
        }
    }
}

/// Costs aren't stopped: a token can be sacrificed to cast a spell with your own trigger on the stack,
/// and to cast one your own trigger lets you cast (Oskar).
#[test]
fn the_masters_tokens_can_pay_costs() {
    let mut g = game2();
    put(&mut g, 0, "The Master, Multiplied");
    let bears = token(&mut g, 0, "Grizzly Bears");
    let rites = hand(&mut g, 0, "Village Rites"); // additional cost: sacrifice a creature
    let mut h = g.clone();
    let fleshbag = hand(&mut g, 0, "Fleshbag Marauder");
    let pay = Action::CastWith(rites, bears);
    act(&mut g, Action::Cast(fleshbag));
    until(&mut g, |g| {
        zone(g, fleshbag) == Zone::Battlefield && !g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    assert!(can(&g, pay));
    act(&mut g, pay);
    assert_ne!(zone(&g, bears), Zone::Battlefield);
    // Cast in the window Oskar's trigger opens.
    put(&mut h, 0, "Oskar, Rubbish Reclaimer");
    let looter = put(&mut h, 0, "Merfolk Looter");
    act(&mut h, Action::Activate(looter, 0));
    until(&mut h, |g| can(g, Action::Discard(rites)));
    act(&mut h, Action::Discard(rites));
    until(&mut h, |g| matches!(g.pending, Pending::FreeCast(_)));
    assert!(can(&h, pay), "{:?}", h.legal_actions());
    act(&mut h, pay);
    assert_ne!(zone(&h, bears), Zone::Battlefield);
}

/// `until`, answering yes where that's offered.
fn until_yes(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => yes_or_first(g),
        };
        act(g, a);
    }
}

/// Your own trigger's sacrifice can't take a creature token; an opponent's can.
#[test]
fn the_masters_tokens_survive_your_own_sacrifice_triggers() {
    let mut g = game2();
    let master = put(&mut g, 0, "The Master, Multiplied");
    let bears = token(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let fleshbag = hand(&mut g, 0, "Fleshbag Marauder"); // each player sacrifices a creature
    let mut mine = Vec::new();
    cast_with(&mut g, fleshbag, |g| {
        if g.pending == Pending::Decide(0) {
            mine.extend(g.legal_actions());
        }
        first(g)
    });
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert!(!mine.contains(&Action::Pick(bears)), "{mine:?}");
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert!(zone(&g, master) == Zone::Graveyard || zone(&g, fleshbag) == Zone::Graveyard);
    // An opponent's trigger: only the token is left to sacrifice.
    let mut g = game2();
    put(&mut g, 0, "The Master, Multiplied");
    let bears = token(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 1);
    let fleshbag = hand(&mut g, 1, "Fleshbag Marauder");
    let mut mine = Vec::new();
    cast_with(&mut g, fleshbag, |g| {
        if g.pending == Pending::Decide(0) {
            mine.extend(g.legal_actions());
        }
        first(g)
    });
    assert!(
        mine.iter()
            .any(|a| format!("{a:?}").contains(&format!("{bears:?}"))),
        "the token can be chosen: {mine:?}"
    );
}

/// Conjurer's Closet's trigger can't exile a creature token, so it doesn't return either; a spell
/// (Cloudshift) can.
#[test]
fn the_masters_tokens_cant_be_exiled_by_your_triggers() {
    let mut g = game2();
    put(&mut g, 0, "The Master, Multiplied");
    put(&mut g, 0, "Conjurer's Closet");
    let bears = token(&mut g, 0, "Grizzly Bears");
    let zcc = g.obj(bears).zcc;
    let shift = hand(&mut g, 0, "Cloudshift");
    let mut h = g.clone();
    let turn = g.turn;
    let mut guard = 0;
    while g.turn == turn {
        guard += 1;
        assert!(guard < 500);
        let l = g.legal_actions();
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            _ if l.contains(&Action::Target(obj(bears))) => Action::Target(obj(bears)),
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!((zone(&g, bears), g.obj(bears).zcc), (Zone::Battlefield, zcc));
    cast_with(&mut h, shift, pick(vec![obj(bears)]));
    assert_ne!(zone(&h, bears), Zone::Battlefield);
}

// ---- Don't Blink ----

/// The creature doesn't enter: Soul Warden sees nothing, and it isn't in exile.
#[test]
fn dont_blink_shuffles_a_returning_creature_away() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Soul Warden");
    let start = life(&g);
    let blink = hand(&mut g, 0, "Don't Blink");
    let shift = hand(&mut g, 0, "Cloudshift");
    let later = hand(&mut g, 0, "Cloudshift");
    let mut before = g.clone();
    cast_with(&mut before, shift, pick(vec![obj(bears)]));
    assert_eq!(zone(&before, bears), Zone::Battlefield);
    assert_eq!(before.players[1].life, start[1] + 1);
    cast_with(&mut g, blink, first);
    cast_with(&mut g, shift, pick(vec![obj(bears)]));
    assert_eq!(zone(&g, bears), Zone::Library);
    assert_eq!(life(&g), start, "nothing entered");
    // Casting a creature from hand is untouched, and it ends with the turn.
    let held = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, held, first);
    assert_eq!(zone(&g, held), Zone::Battlefield);
    turn_of(&mut g, 1);
    turn_of(&mut g, 0);
    untap(&mut g, 0);
    cast_with(&mut g, later, pick(vec![obj(held)]));
    assert_eq!(zone(&g, held), Zone::Battlefield);
}

/// "... or after being cast from exile": the spell is cast and resolves, but the creature is shuffled
/// into its owner's library. An opponent's effect, at four seats.
#[test]
fn dont_blink_stops_creatures_cast_from_exile() {
    let mut g = multi(4);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Exile);
    let turn = g.turn;
    g.objects[bears.0 as usize].playable = Some((0, turn));
    let blink = hand(&mut g, 2, "Don't Blink");
    act(&mut g, Action::Cast(bears));
    until_priority(&mut g, 2);
    act(&mut g, Action::Cast(blink));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Library);
    assert!(g.players[0].library.contains(&bears), "its owner's");
    assert!(g.check_invariants().is_ok());
}

/// Containment Priest would leave it in exile, Don't Blink shuffles it away: its owner chooses which
/// applies (CR 616.1).
#[test]
fn dont_blink_and_containment_priest_ask_the_owner() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Containment Priest");
    let blink = hand(&mut g, 0, "Don't Blink");
    let shift = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, blink, first);
    act(&mut g, Action::Cast(shift));
    act(&mut g, Action::Target(obj(bears)));
    until(&mut g, |g| g.decision.is_some());
    assert_eq!(why(&g), Some(W4cCostrepAsk::ShuffleOrExile));
    assert_eq!(g.pending, Pending::Decide(0));
    assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
    for (a, to) in [(Action::Yes, Zone::Library), (Action::No, Zone::Exile)] {
        let mut h = g.clone();
        act(&mut h, a);
        settle(&mut h);
        assert_eq!(zone(&h, bears), to);
        assert_eq!(zone(&h, shift), Zone::Graveyard);
    }
}

#[test]
fn dont_blink_cycles() {
    let mut g = game2();
    let blink = hand(&mut g, 0, "Don't Blink");
    assert_eq!(paid(&g, 0, Action::Activate(blink, 0), &[]), 2);
}

// ---- Games without this lane's cards ----

/// With none of the lane's cards in the game its hooks are off, and the older cards they sit next to
/// play as before: a +1 is added before doubling without a question, Plague Drone turns a gain into a
/// loss, a creature explores once, and costs are the printed ones.
#[test]
fn without_the_lanes_cards_nothing_changes() {
    let mut g = game2();
    let ezz = put(&mut g, 0, "Ezzaroot Channeler");
    put(&mut g, 0, "Angel of Vitality");
    put(&mut g, 0, "Rhox Faithmender");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let murder = hand(&mut g, 0, "Murder");
    let wraith = hand(&mut g, 0, "Street Wraith");
    let looter = put(&mut g, 0, "Merfolk Looter");
    hand_of(&mut g, 0, 7);
    assert_eq!(paid(&g, 0, Action::Cast(murder), &[bears]), 3);
    let start = g.players[0].life;
    act(&mut g, Action::Activate(ezz, 0));
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    assert_eq!(g.players[0].life, start + 6);
    act(&mut g, Action::Activate(wraith, 0));
    settle(&mut g);
    assert_eq!(g.players[0].life, start + 4, "2 life to cycle");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Activate(looter, 0));
    until(&mut g, |g| can(g, Action::Discard(bolt)));
    act(&mut g, Action::Discard(bolt));
    settle(&mut g);
    assert!(!can(&g, Action::Cast(bolt)));
    put(&mut g, 0, "Captain Kathryn Janeway"); // each creature you control explores as it enters
    let top = on_top(&mut g, 0, "Serra Angel");
    let explorer = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, explorer, no_or_first);
    assert_eq!(g.obj(explorer).counters, 1, "it explores once");
    assert_eq!(g.players[0].library.last(), Some(&top));
    assert_eq!(g.w4cr.seen, bolt_core::W4cCostrepFlags::default());
}

// ---- Cards this lane didn't script ----
//
// Ready once another lane is merged:
// Thought Reflection: [needs:other] core-w3-n's `W3cNExt::draw_two_instead` is this card's whole text; its order against Notion Thief or Alhammarret's Archive isn't asked there.
//
// Parked:
// Tezzeret, Betrayer of Flesh: [needs:cost] mana abilities count as "the first activated ability of an artifact you activate each turn" (2022-02-18), and the engine taps artifacts for mana by itself while paying, so the player can't choose which ability gets {2} off (a Signet's {1} would be {0})
// Crafty Cutpurse: [needs:token] who a token is created under can only be changed in each of the places that make tokens (core-w4-doublers is rewriting them), before the doublers of its new controller are counted
// Alms Collector: [needs:other] no "draw N cards" event: every effect draws one card at a time, so "two or more" can't be told from separate draws
// Cosmic Intervention: [needs:zone-cast] foretell puts it in exile face down (hidden information), and no piece exiles any permanent of yours that would go to the graveyard and returns each at the next end step
// Valentin, Dean of the Vein: [needs:other] core-w4-replace's "opponents' nontoken creatures are exiled instead" has no "when you do, you may pay {2}" trigger to go with it
// Rayami, First of the Fallen: [needs:counters] core-w4-replace exiles opponents' creatures only, with no blood counter on the card in exile, and nothing shares keywords from exiled cards with a counter
