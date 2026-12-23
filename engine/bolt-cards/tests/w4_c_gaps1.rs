//! Cards push 4, core lane gaps1. Scripts in src/scripts/w4_c_gaps1.rs, engine piece in
//! bolt-core/src/game/w4c_gaps1.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

/// Takes each of `want` that is offered, in order, then stops choosing.
fn only(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&x| Action::Target(Target::Object(x)))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| if l.contains(&Action::No) { Action::No } else { l[0] })
    }
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

/// `answer` when it's legal, else what `f` says.
fn or_else(answer: Action, f: impl Fn(&Game) -> Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| if can(g, answer) { answer } else { f(g) }
}

/// Seat 0 controls `c`, which seat `p` owns.
fn stolen(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].controller = 0;
    c
}

/// Seat 0's creatures attack seat `q`; what triggers on that resolves, answered by `f`.
fn attack(g: &mut Game, who: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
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

/// The rest of combat with these blocks (blocker, attacker), to the second main phase.
fn to_main2(g: &mut Game, blocks: &[(ObjId, ObjId)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let block = blocks
            .iter()
            .map(|&(blocker, attacker)| Action::Block { blocker, attacker })
            .find(|&a| can(g, a));
        let a = match g.pending {
            Pending::DeclareBlockers(_) => block.unwrap_or(Action::FinishBlocks),
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Everyone passes until seat `q` has priority, in the same step.
fn priority_to(g: &mut Game, q: usize) {
    let step = g.step;
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
        assert_eq!(g.step, step, "seat {q} never had priority");
    }
}

fn untap(g: &mut Game, c: ObjId) {
    g.objects[c.0 as usize].tapped = false;
}

fn tap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = true;
    }
}

fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, only(vec![c]));
}

/// The player asked now, if a decision is waiting.
fn asked(g: &Game) -> Option<usize> {
    match g.pending {
        Pending::Decide(q) => Some(q),
        _ => None,
    }
}

/// Picks what's listed for the player asked, in order; else the first legal answer. Notes who was
/// asked.
fn picks<'a>(want: &'a [ObjId], order: &'a mut Vec<usize>) -> impl FnMut(&Game) -> Action + 'a {
    move |g: &Game| {
        let l = g.legal_actions();
        let a = want.iter().map(|&c| Action::Pick(c)).find(|a| l.contains(a));
        if let (Some(q), Some(_)) = (asked(g), a) {
            order.push(q);
        }
        a.unwrap_or(l[0])
    }
}

/// The creatures seat `p` controls.
fn creatures(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).types.creature).collect()
}

/// Seat 0's next upkeep, with its trigger waiting to resolve.
fn next_upkeep(g: &mut Game) {
    let turn = g.turn + g.n_players() as u32;
    advance(g, |g| {
        (g.turn, g.step) == (turn, Step::Upkeep) && !g.items.is_empty()
    });
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn all_seats(n: usize) -> Vec<usize> {
    (0..n).collect()
}

#[test]
fn every_lane_gaps1_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_GAPS1_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- helpers of this lane

/// Passes from the main phase until the beginning of combat has a trigger waiting (or its target).
fn begin_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::BeginCombat
            && (!g.items.is_empty() || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)))
    });
}

/// Passes until seat 0's declare attackers step, checking nothing triggered on the way.
fn no_begin_combat_trigger(g: &mut Game) {
    advance(g, |g| {
        assert!(
            g.step != Step::BeginCombat || g.items.is_empty(),
            "nothing triggers"
        );
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
}

/// Seat 0's creatures attack one seat each.
fn attack_each(g: &mut Game, who: &[(ObjId, usize)], f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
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

/// `Yes` where it's offered, else what `f` says.
fn yes_and(f: impl Fn(&Game) -> Action) -> impl FnMut(&Game) -> Action {
    or_else(Action::Yes, f)
}

fn target(c: ObjId) -> impl Fn(&Game) -> Action {
    move |g: &Game| {
        let a = Action::Target(Target::Object(c));
        if can(g, a) {
            a
        } else {
            first(g)
        }
    }
}

fn cards(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    let lands = g.permanents(p).filter(|&x| g.types_of(x).land);
    lands.filter(|&x| g.obj(x).tapped).count()
}

/// A token of this definition for seat 0, there since before this turn, made by copying what a
/// resolving Dragon Fodder makes.
fn goblins(g: &mut Game) -> Vec<ObjId> {
    let c = hand(g, 0, "Dragon Fodder");
    cast_with(g, c, first);
    let made = tokens(g, 0, "Goblin");
    for &t in &made {
        g.objects[t.0 as usize].since_turn = 0;
    }
    made
}

// ---------------------------------------------------------------- Star Trek

/// Spock attacks with `top` on top of the library.
fn spock(n: usize, top: &str, f: impl FnMut(&Game) -> Action) -> (Game, ObjId) {
    let mut g = multi(n);
    let s = put(&mut g, 0, "Commander Spock");
    let c = library(&mut g, 0, top);
    attack(&mut g, &[s], n - 1, f);
    (g, c)
}

#[test]
fn commander_spock_casts_a_card_up_to_his_differently_named_lands() {
    for n in [2, 4] {
        // Five names among the lands: Serra Angel (5) may be cast.
        let (mut g, angel) = spock(n, "Serra Angel", first);
        assert_eq!(g.pending, Pending::FreeCast(0));
        let (held, untapped) = (cards(&g, 0), tapped_lands(&g, 0));
        act(&mut g, Action::Cast(angel));
        run(&mut g, first);
        assert_eq!(zone(&g, angel), Zone::Battlefield);
        assert_eq!((cards(&g, 0), tapped_lands(&g, 0)), (held, untapped));
        // Not cast: still on top, so it's drawn.
        let (mut g, angel) = spock(n, "Serra Angel", first);
        let held = cards(&g, 0);
        act(&mut g, Action::PassPriority);
        run(&mut g, first);
        assert_eq!((zone(&g, angel), cards(&g, 0)), (Zone::Hand, held + 1));
        assert!(!g.obj(angel).cast_free);
        // Wurmcoil Engine (6) can't be: it's drawn without asking.
        let (g, wurm) = spock(n, "Wurmcoil Engine", first);
        assert_eq!(zone(&g, wurm), Zone::Hand);
        assert_ne!(g.pending, Pending::FreeCast(0));
    }
}

#[test]
fn commander_spock_puts_a_land_onto_the_battlefield_tapped_or_draws_it() {
    for n in [2, 4] {
        let (g, land) = spock(n, "Forest", yes_or_first);
        assert_eq!((zone(&g, land), g.obj(land).tapped), (Zone::Battlefield, true));
        assert_eq!(cards(&g, 0), 0);
        let (g, land) = spock(n, "Forest", no_or_first);
        assert_eq!(zone(&g, land), Zone::Hand);
    }
}

#[test]
fn commander_spock_also_looks_as_he_enters() {
    let mut g = multi(2);
    let bear = library(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Commander Spock");
    cast_with(&mut g, s, first);
    act(&mut g, Action::Cast(bear));
    run(&mut g, first);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
}

#[test]
fn the_borg_queen_assimilates_the_first_creature_card() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n - 1;
        let elf = library(&mut g, q, "Llanowar Elves");
        let murder = library(&mut g, q, "Murder");
        let size = g.players[q].library.len();
        let queen = hand(&mut g, 0, "The Borg Queen");
        cast_with(&mut g, queen, pick(vec![Target::Player(q)]));
        assert_eq!((zone(&g, elf), g.obj(elf).controller), (Zone::Battlefield, 0));
        assert!(g.has_subtype(elf, "Borg") && !g.has_subtype(elf, "Elf") && !g.has_subtype(elf, "Druid"));
        assert!(g.types_of(elf).artifact && g.types_of(elf).creature);
        assert_eq!(pt(&g, elf), (4, 4), "a counter, and the Queen's +2/+2");
        assert_eq!(pt(&g, queen), (6, 6));
        assert_eq!(g.players[q].library.len(), size - 1);
        assert_eq!(g.players[q].library[0], murder, "the rest on the bottom");
        // Back in its owner's hands it's an Elf again.
        self::murder(&mut g, elf);
        assert_eq!(zone(&g, elf), Zone::Graveyard);
        assert!(g.players[q].graveyard.contains(&elf));
        let again = Action::Cast(elf);
        assert!(!can(&g, again));
        assert!(g.def_of(elf).subtypes.iter().any(|s| s == "Elf"));
    }
}

#[test]
fn an_assimilated_card_enters_as_a_borg() {
    let mut g = multi(2);
    let galadriel = put(&mut g, 0, "Galadriel, Elven-Queen");
    library(&mut g, 1, "Llanowar Elves");
    let queen = hand(&mut g, 0, "The Borg Queen");
    cast_with(&mut g, queen, pick(vec![Target::Player(1)]));
    assert_eq!(zone(&g, galadriel), Zone::Battlefield);
    no_begin_combat_trigger(&mut g); // no Elf entered
}

#[test]
fn worf_exiles_a_card_for_each_opponent_attacked() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Worf, Defiant Commander");
        cast_with(&mut g, c, first);
        let klingon = tokens(&g, 0, "Klingon Warrior");
        assert_eq!(klingon.len(), 1);
        assert!(g.keywords(klingon[0]).has(Keywords::HASTE));
        g.objects[c.0 as usize].since_turn = 0;
        library(&mut g, 0, "Mountain");
        let second = library(&mut g, 0, "Forest");
        let top = library(&mut g, 0, "Grizzly Bears");
        attack_each(&mut g, &[(c, 1), (klingon[0], n - 1)], first);
        assert_eq!(zone(&g, top), Zone::Exile);
        let two = if n == 4 { Zone::Exile } else { Zone::Library };
        assert_eq!(zone(&g, second), two, "two opponents attacked");
        to_main2(&mut g, &[], first);
        assert!(can(&g, Action::Cast(top)));
        let turn = g.turn + n as u32;
        turn_of(&mut g, turn, 0);
        assert!(can(&g, Action::Cast(top)), "until the end of your next turn");
        assert_eq!(can(&g, Action::PlayLand(second)), n == 4);
        turn_of(&mut g, turn + n as u32, 0);
        assert!(!can(&g, Action::Cast(top)));
    }
}

// ---------------------------------------------------------------- commanders

#[test]
fn jace_asks_each_opponent_to_pay_or_leave_him_alone() {
    for n in [2, 4] {
        for q in 1..n {
            for (pays, able) in [(true, true), (false, true), (false, false)] {
                let mut g = multi(n);
                let jace = put(&mut g, 0, "Jace, Multiverse Architect");
                g.objects[jace.0 as usize].loyalty = 4;
                let bear = put(&mut g, q, "Grizzly Bears");
                advance(&mut g, |g| g.active == q && g.step == Step::Upkeep);
                if able {
                    advance(&mut g, |g| g.pending == Pending::Decide(q));
                    assert_eq!((g.active, g.step), (q, Step::BeginCombat));
                    let before = tapped_lands(&g, q);
                    act(&mut g, if pays { Action::Yes } else { Action::No });
                    assert_eq!(tapped_lands(&g, q) - before, if pays { 2 } else { 0 });
                } else {
                    tap_lands(&mut g, q); // nothing to pay with: not asked
                }
                advance(&mut g, |g| {
                    assert_ne!(g.pending, Pending::Decide(q));
                    matches!(g.pending, Pending::DeclareAttackers(_))
                });
                let at_jace = Action::AttackPlaneswalker(bear, jace);
                assert_eq!(can(&g, at_jace), pays, "seat {q}");
                let him = if g.multi_combat {
                    Action::AttackPlayer(bear, 0)
                } else {
                    Action::Attack(bear)
                };
                assert!(can(&g, him), "only Jaces");
            }
        }
    }
}

#[test]
fn jace_puts_a_card_on_the_bottom_and_trades_a_permanent() {
    for n in [2, 4] {
        let mut g = multi(n);
        let jace = put(&mut g, 0, "Jace, Multiverse Architect");
        g.objects[jace.0 as usize].loyalty = 4;
        let kept = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Loyalty(jace, 0));
        run(&mut g, |g| {
            if can(g, Action::Pick(kept)) {
                Action::Pick(kept)
            } else {
                first(g)
            }
        });
        assert_eq!(cards(&g, 0), 2);
        assert_eq!(g.players[0].library[0], kept);
        assert_eq!(g.obj(jace).loyalty, 5);
        let turn = g.turn + n as u32;
        turn_of(&mut g, turn, 0);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let angel = library(&mut g, 0, "Serra Angel");
        let bolt = library(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Loyalty(jace, 1));
        run(&mut g, |g| {
            assert!(!object_targets(g).contains(&jace), "another");
            target(bear)(g)
        });
        assert_eq!(
            (zone(&g, bear), zone(&g, angel)),
            (Zone::Exile, Zone::Battlefield)
        );
        assert_eq!(g.players[0].library[0], bolt);
    }
}

#[test]
fn captain_america_greets_another_hero() {
    for n in [2, 4] {
        let mut g = multi(n);
        let cap = put(&mut g, 0, "Captain America, Team Leader");
        let bear = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bear, first);
        assert_eq!(pt(&g, cap), (3, 3), "a Bear isn't a Hero");
        let sue = hand(&mut g, 0, "Invisible Woman");
        cast_with(&mut g, sue, first);
        assert_eq!((pt(&g, cap), pt(&g, sue)), ((4, 4), (4, 4)));
        let k = g.keywords(sue);
        assert!(k.has(Keywords::VIGILANCE) && k.has(Keywords::HASTE));
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!g.keywords(sue).has(Keywords::VIGILANCE));
    }
}

#[test]
fn invisible_woman_makes_a_wall_and_hides_an_attacker() {
    for n in [2, 4] {
        let mut g = multi(n);
        let sue = put(&mut g, 0, "Invisible Woman");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Opt");
        cast_with(&mut g, c, first);
        begin_combat(&mut g);
        settle(&mut g);
        let wall = tokens(&g, 0, "Wall")[0];
        assert_eq!(pt(&g, wall), (0, 3));
        assert!(g.keywords(wall).has(Keywords::DEFENDER) && g.keywords(wall).has(Keywords::REACH));
        assert_eq!(g.colors_of(wall), [false; 5]);
        attack(&mut g, &[sue, bear], n - 1, yes_and(target(bear)));
        assert_eq!(pt(&g, bear), (5, 2), "three creatures");
        assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
        // No spell this turn: no Wall.
        let mut g = multi(n);
        put(&mut g, 0, "Invisible Woman");
        no_begin_combat_trigger(&mut g);
    }
}

#[test]
fn dina_draws_once_each_turn_and_turns_power_into_counters() {
    for n in [2, 4] {
        let mut g = multi(n);
        let dina = put(&mut g, 0, "Dina, Essence Brewer");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, 0, "Serra Angel");
        let fodder = put(&mut g, 0, "Memnite");
        let seer = put(&mut g, 0, "Viscera Seer");
        assert!(!can(&g, Action::ActivateWith(dina, 0, dina)), "another creature");
        act(&mut g, Action::ActivateWith(dina, 0, angel));
        run(&mut g, target(bear));
        assert_eq!(life(&g)[0], 44);
        assert_eq!(pt(&g, bear), (6, 6));
        assert_eq!(cards(&g, 0), 1);
        act(&mut g, Action::ActivateWith(seer, 0, fodder));
        settle(&mut g);
        assert_eq!(
            (zone(&g, fodder), cards(&g, 0)),
            (Zone::Graveyard, 1),
            "once each turn"
        );
    }
}

#[test]
fn quintorius_makes_spirits_and_rummages() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = put(&mut g, 0, "Quintorius, History Chaser");
        g.objects[q.0 as usize].loyalty = 5;
        let thrown = hand(&mut g, 0, "Murder");
        let size = g.players[0].library.len();
        act(&mut g, Action::Loyalty(q, 0));
        run(&mut g, first);
        assert_eq!((zone(&g, thrown), cards(&g, 0)), (Zone::Graveyard, 2));
        assert_eq!(g.players[0].library.len(), size - 3, "two drawn, one milled");
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Grave Upheaval");
        cast_with(&mut g, c, target(bear));
        let spirit = tokens(&g, 0, "Spirit")[0];
        assert_eq!(pt(&g, spirit), (3, 2));
        turn_of(&mut g, 3 + n as u32, 0);
        act(&mut g, Action::Loyalty(q, 1));
        settle(&mut g);
        let k = g.keywords(spirit);
        assert!(k.has(Keywords::DOUBLE_STRIKE) && k.has(Keywords::VIGILANCE));
        assert!(!g.keywords(bear).has(Keywords::VIGILANCE));
    }
}

#[test]
fn quintorius_draws_nothing_without_a_discard() {
    let mut g = multi(2);
    let q = put(&mut g, 0, "Quintorius, History Chaser");
    g.objects[q.0 as usize].loyalty = 5;
    hand(&mut g, 0, "Murder");
    let size = g.players[0].library.len();
    act(&mut g, Action::Loyalty(q, 0));
    run(&mut g, no_or_first);
    assert_eq!((cards(&g, 0), g.players[0].library.len()), (1, size));
}

#[test]
fn rootha_makes_an_elemental_as_big_as_the_greatest_spell() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Rootha, Mastering the Moment");
        for name in ["Divination", "Opt", "Grizzly Bears"] {
            let c = hand(&mut g, 0, name);
            cast_with(&mut g, c, first);
        }
        begin_combat(&mut g);
        settle(&mut g);
        let e = tokens(&g, 0, "Elemental")[0];
        assert_eq!(pt(&g, e), (3, 3));
        assert!(g.keywords(e).has(Keywords::FLYING) && g.keywords(e).has(Keywords::HASTE));
        assert_eq!(g.colors_of(e), [false, true, false, true, false]);
        // The next turn, with only a creature spell cast: nothing.
        turn_of(&mut g, 3 + n as u32, 0);
        let c = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, c, first);
        no_begin_combat_trigger(&mut g);
    }
}

#[test]
fn zimone_discounts_the_first_x_spell_of_each_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        let z = put(&mut g, 0, "Zimone, Infinite Analyst");
        g.objects[z.0 as usize].counters = 3;
        let c = hand(&mut g, 0, "Stroke of Genius");
        act(&mut g, Action::CastX(c, 2));
        run(&mut g, pick(vec![Target::Player(0)]));
        assert_eq!(tapped_lands(&g, 0), 2, "{{2}}{{2}}{{U}} less {{3}}");
        assert_eq!((g.obj(z).counters, cards(&g, 0)), (5, 2));
        let c = hand(&mut g, 0, "Exsanguinate");
        act(&mut g, Action::CastX(c, 1));
        run(&mut g, first);
        assert_eq!(tapped_lands(&g, 0), 5, "the second costs all of it");
        assert_eq!(g.obj(z).counters, 5);
    }
}

#[test]
fn auntie_ools_ward_is_paid_by_blighting() {
    for n in [2, 4] {
        for pays in [true, false] {
            let mut g = multi(n);
            let q = n - 1;
            let ool = put(&mut g, q, "Auntie Ool, Cursewretch");
            let angel = put(&mut g, 0, "Serra Angel");
            let m = hand(&mut g, 0, "Murder");
            cast_with(&mut g, m, |g| {
                let a = if pays { Action::Pick(angel) } else { Action::No };
                if can(g, a) {
                    a
                } else {
                    target(ool)(g)
                }
            });
            let gone = zone(&g, ool) == Zone::Graveyard;
            assert_eq!(gone, pays, "countered unless paid");
            let (size, lost) = if pays { ((2, 2), 1) } else { ((4, 4), 0) };
            assert_eq!(pt(&g, angel), size);
            assert_eq!(life(&g)[0], 40 - lost, "her second ability");
        }
        // Nothing to blight: countered without asking.
        let mut g = multi(n);
        let ool = put(&mut g, n - 1, "Auntie Ool, Cursewretch");
        murder(&mut g, ool);
        assert_eq!(zone(&g, ool), Zone::Battlefield);
    }
}

#[test]
fn auntie_ool_draws_for_yours_and_drains_for_theirs() {
    for n in [2, 4] {
        let q = n - 1;
        for whose in [0, q] {
            let mut g = multi(n);
            put(&mut g, 0, "Auntie Ool, Cursewretch");
            let angel = put(&mut g, whose, "Serra Angel");
            let c = hand(&mut g, 0, "Skinrender");
            cast_with(&mut g, c, target(angel));
            assert_eq!(pt(&g, angel), (1, 1), "three at once: one trigger");
            assert_eq!(cards(&g, 0), usize::from(whose == 0));
            assert_eq!(life(&g)[q], if whose == 0 { 40 } else { 39 });
        }
    }
}

#[test]
fn heroes_in_a_half_shell_grow_those_that_connected() {
    for n in [2, 4] {
        let mut g = multi(n);
        let heroes = put(&mut g, 0, "Heroes in a Half Shell");
        let bear = put(&mut g, 0, "Grizzly Bears");
        // A changeling is a Turtle too: each of the two that connected grows, for one card.
        let turtle = put(&mut g, 0, "Changeling Outcast");
        let home = put(&mut g, 0, "Changeling Outcast");
        attack(&mut g, &[heroes, bear, turtle], n - 1, first);
        to_main2(&mut g, &[], first);
        assert_eq!((pt(&g, heroes), pt(&g, bear)), ((6, 6), (2, 2)));
        assert_eq!((pt(&g, turtle), pt(&g, home)), ((2, 2), (1, 1)));
        assert_eq!(cards(&g, 0), 1);
        assert_eq!(life(&g)[n - 1], 32);
    }
}

#[test]
fn shiko_and_narset_copy_a_second_spell_with_a_target_or_draw() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        put(&mut g, 0, "Shiko and Narset, Unified");
        for _ in 0..2 {
            let c = hand(&mut g, 0, "Shock");
            cast_with(&mut g, c, |g| {
                if can(g, Action::No) {
                    Action::No
                } else {
                    pick(vec![Target::Player(q)])(g)
                }
            });
        }
        assert_eq!(life(&g)[q], 34, "two Shocks and a copy");
        assert_eq!(cards(&g, 0), 0);
        // A second spell without targets: a card.
        let mut g = multi(n);
        put(&mut g, 0, "Shiko and Narset, Unified");
        for name in ["Memnite", "Grizzly Bears"] {
            let c = hand(&mut g, 0, name);
            cast_with(&mut g, c, first);
        }
        assert_eq!(cards(&g, 0), 1);
        assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
    }
}

#[test]
fn saheeli_gets_energy_and_copies_a_permanent_for_the_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Saheeli, Radiant Creator");
        for name in ["Sol Ring", "Grizzly Bears", "Memnite"] {
            let c = hand(&mut g, 0, name);
            cast_with(&mut g, c, first);
        }
        assert_eq!(g.players[0].energy, 2, "two artifact spells");
        g.players[0].energy = 3;
        let ring = named(&g, 0, "Sol Ring")[0];
        begin_combat(&mut g);
        run(&mut g, yes_and(target(ring)));
        assert_eq!(g.players[0].energy, 0);
        let copy = tokens(&g, 0, "Sol Ring")[0];
        assert_eq!(pt(&g, copy), (5, 5));
        assert!(g.types_of(copy).creature && g.types_of(copy).artifact);
        assert!(g.keywords(copy).has(Keywords::HASTE));
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(tokens(&g, 0, "Sol Ring").is_empty(), "sacrificed");
    }
}

#[test]
fn neyalis_card_is_playable_in_any_turn_a_token_attacked() {
    for n in [2, 4] {
        let mut g = multi(n);
        let neyali = put(&mut g, 0, "Neyali, Suns' Vanguard");
        let goblin = goblins(&mut g);
        let bottom = library(&mut g, 0, "Lightning Bolt");
        let top = library(&mut g, 0, "Shock");
        attack_each(&mut g, &[(neyali, 1), (goblin[0], 1), (goblin[1], n - 1)], first);
        assert!(g.keywords(goblin[0]).has(Keywords::DOUBLE_STRIKE));
        assert!(!g.keywords(neyali).has(Keywords::DOUBLE_STRIKE));
        assert_eq!(zone(&g, top), Zone::Exile);
        let both = if n == 4 { Zone::Exile } else { Zone::Library };
        assert_eq!(zone(&g, bottom), both, "once for each player attacked");
        to_main2(&mut g, &[], first);
        assert!(can(&g, Action::Cast(top)));
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!can(&g, Action::Cast(top)), "no token attacked this turn");
        attack(&mut g, &[goblin[0]], 1, first);
        to_main2(&mut g, &[], first);
        assert!(can(&g, Action::Cast(top)));
    }
}

#[test]
fn satyas_copy_stays_only_for_its_mana_value_in_energy() {
    for n in [2, 4] {
        for pays in [true, false] {
            let mut g = multi(n);
            let satya = put(&mut g, 0, "Satya, Aetherflux Genius");
            let bear = put(&mut g, 0, "Grizzly Bears");
            attack(&mut g, &[satya], n - 1, target(bear));
            let copy = tokens(&g, 0, "Grizzly Bears")[0];
            assert!(g.obj(copy).tapped);
            assert!(g.combat.as_ref().is_some_and(|c| c.attackers.contains(&copy)));
            assert_eq!(g.players[0].energy, 2);
            advance(&mut g, |g| {
                g.step == Step::End && matches!(g.pending, Pending::Decide(_))
            });
            act(&mut g, if pays { Action::Yes } else { Action::No });
            settle(&mut g);
            assert_eq!(g.players[0].energy, if pays { 0 } else { 2 });
            assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), usize::from(pays));
            assert_eq!(zone(&g, bear), Zone::Battlefield);
        }
        // Too little energy: sacrificed.
        let mut g = multi(n);
        let satya = put(&mut g, 0, "Satya, Aetherflux Genius");
        let angel = put(&mut g, 0, "Serra Angel");
        attack(&mut g, &[satya], n - 1, target(angel));
        assert_eq!(tokens(&g, 0, "Serra Angel").len(), 1);
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(tokens(&g, 0, "Serra Angel").is_empty());
    }
}

#[test]
fn pantlaza_discovers_the_toughness_once_each_turn() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Pantlaza, Sun-Favored");
        let angel = library(&mut g, 0, "Serra Angel");
        let engine = library(&mut g, 0, "Ghalta, Primal Hunger");
        let c = hand(&mut g, 0, "Colossal Dreadmaw");
        cast_with(&mut g, c, yes_or_first);
        assert_eq!(g.pending, Pending::FreeCast(0));
        assert_eq!(zone(&g, engine), Zone::Library, "12 is more than 6");
        act(&mut g, Action::Cast(angel));
        settle(&mut g);
        assert_eq!(zone(&g, angel), Zone::Battlefield);
        let size = g.players[0].library.len();
        let c = hand(&mut g, 0, "Colossal Dreadmaw");
        cast_with(&mut g, c, yes_or_first);
        assert_eq!(g.players[0].library.len(), size, "only once each turn");
    }
}

#[test]
fn clavileno_makes_a_demon_that_leaves_a_token() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Clavileño, First of the Blessed");
        let hawk = put(&mut g, 0, "Vampire Nighthawk");
        let bear = put(&mut g, 0, "Grizzly Bears");
        attack(&mut g, &[hawk, bear], n - 1, |g| {
            assert!(!object_targets(g).contains(&bear));
            target(hawk)(g)
        });
        assert!(g.has_subtype(hawk, "Demon") && g.has_subtype(hawk, "Vampire"));
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(g.has_subtype(hawk, "Demon"), "for good");
        let before = cards(&g, 0);
        murder(&mut g, hawk);
        assert_eq!(cards(&g, 0), before + 1);
        let demon = tokens(&g, 0, "Vampire Demon")[0];
        assert_eq!((pt(&g, demon), g.obj(demon).tapped), ((4, 3), true));
        murder(&mut g, bear);
        assert_eq!(tokens(&g, 0, "Vampire Demon").len(), 1);
    }
}

#[test]
fn admiral_brass_brings_back_a_pirate_once() {
    for n in [2, 4] {
        let mut g = multi(n);
        let brass = hand(&mut g, 0, "Admiral Brass, Unsinkable");
        cast_with(&mut g, brass, first);
        assert_eq!(g.players[0].graveyard.len(), 4);
        let pirate = graveyard(&mut g, 0, "Siren Stormtamer");
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        begin_combat(&mut g);
        run(&mut g, |g| {
            assert!(!object_targets(g).contains(&bear));
            yes_or_first(g)
        });
        assert_eq!(zone(&g, pirate), Zone::Battlefield);
        assert_eq!(pt(&g, pirate), (4, 4));
        assert!(g.keywords(pirate).has(Keywords::HASTE) && g.keywords(pirate).has(Keywords::FLYING));
        turn_of(&mut g, 4, 1);
        assert_eq!(pt(&g, pirate), (4, 4), "no duration");
        assert!(!g.keywords(pirate).has(Keywords::HASTE));
        turn_of(&mut g, 3 + n as u32, 0);
        murder(&mut g, pirate);
        assert_eq!(zone(&g, pirate), Zone::Exile, "a finality counter");
    }
}

#[test]
fn sidar_jabari_loots_from_the_command_zone_and_returns_a_knight() {
    for n in [2, 4] {
        // In the command zone.
        let mut g = multi(n);
        g.add_card(0, cid("Sidar Jabari of Zhalfir"), Zone::Command);
        let knight = put(&mut g, 0, "Knight Exemplar");
        let bear = put(&mut g, 0, "Grizzly Bears");
        attack(&mut g, &[knight, bear], n - 1, first);
        assert_eq!(
            (cards(&g, 0), g.players[0].graveyard.len()),
            (0, 1),
            "one trigger"
        );
        // An opponent's Sidar Jabari there says nothing about seat 0's attack.
        let mut g = multi(n);
        let q = n - 1;
        g.add_card(q, cid("Sidar Jabari of Zhalfir"), Zone::Command);
        let knight = put(&mut g, 0, "Knight Exemplar");
        let before = (cards(&g, 0), cards(&g, q));
        attack(&mut g, &[knight], q, first);
        assert_eq!((cards(&g, 0), cards(&g, q)), before);
        assert!(g.players[0].graveyard.is_empty() && g.players[q].graveyard.is_empty());
        // Without a Knight attacking.
        let mut g = multi(n);
        g.add_card(0, cid("Sidar Jabari of Zhalfir"), Zone::Command);
        let bear = put(&mut g, 0, "Grizzly Bears");
        attack(&mut g, &[bear], n - 1, first);
        assert!(g.players[0].graveyard.is_empty());
        // On the battlefield: he's a Knight himself.
        let mut g = multi(n);
        let sidar = put(&mut g, 0, "Sidar Jabari of Zhalfir");
        let knight = graveyard(&mut g, 0, "Knight Exemplar");
        attack(&mut g, &[sidar], n - 1, first);
        assert_eq!(g.players[0].graveyard.len(), 2);
        to_main2(&mut g, &[], target(knight));
        assert_eq!(zone(&g, knight), Zone::Battlefield);
    }
}

#[test]
fn galadriels_council_votes_in_turn_order() {
    for n in [2, 4] {
        // Seats that vote for dominion.
        for dominion in [vec![], vec![0], all_seats(n)] {
            let mut g = multi(n);
            let galadriel = put(&mut g, 0, "Galadriel, Elven-Queen");
            let elf = hand(&mut g, 0, "Llanowar Elves");
            cast_with(&mut g, elf, first);
            begin_combat(&mut g);
            let mut order = Vec::new();
            run(&mut g, |g| {
                let q = asked(g).expect("only votes and the Ring");
                if can(g, Action::Yes) {
                    order.push(q);
                    return if dominion.contains(&q) {
                        Action::Yes
                    } else {
                        Action::No
                    };
                }
                Action::Pick(galadriel)
            });
            assert_eq!(order, all_seats(n));
            if 2 * dominion.len() > n {
                assert_eq!(g.ring_bearer(0), Some(galadriel));
                assert_eq!((g.obj(galadriel).counters, cards(&g, 0)), (1, 0));
            } else {
                // Guidance, or a tie.
                assert_eq!((g.ring_bearer(0), cards(&g, 0)), (None, 1));
            }
        }
        let mut g = multi(n);
        put(&mut g, 0, "Galadriel, Elven-Queen");
        no_begin_combat_trigger(&mut g);
    }
}

#[test]
fn a_council_goes_on_when_a_voter_leaves() {
    let mut g = multi(4);
    put(&mut g, 0, "Galadriel, Elven-Queen");
    let elf = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, elf, first);
    begin_combat(&mut g);
    let mut order = Vec::new();
    for _ in 0..40 {
        match asked(&g) {
            Some(1) => g.concede(1),
            Some(q) => {
                order.push(q);
                act(&mut g, Action::No);
            }
            None if g.items.is_empty() => break,
            None => {
                act(&mut g, Action::PassPriority);
            }
        }
    }
    assert_eq!((order, cards(&g, 0)), (vec![0, 2, 3], 1));
}

#[test]
fn eowyn_calls_knights_after_another_human() {
    for n in [2, 4] {
        for more in [0, 2] {
            let mut g = multi(n);
            put(&mut g, 0, "Éowyn, Shieldmaiden");
            for _ in 0..more {
                put(&mut g, 0, "Young Pyromancer");
            }
            let c = hand(&mut g, 0, "Avacyn's Pilgrim");
            cast_with(&mut g, c, first);
            // It still entered, though it's gone.
            if more == 0 {
                murder(&mut g, c);
            }
            begin_combat(&mut g);
            settle(&mut g);
            assert_eq!(tokens(&g, 0, "Human Knight").len(), 2);
            assert_eq!(cards(&g, 0), usize::from(more == 2), "six Humans");
        }
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Éowyn, Shieldmaiden");
        cast_with(&mut g, c, first);
        no_begin_combat_trigger(&mut g); // herself isn't another
    }
}

#[test]
fn osgir_rebuilds_an_artifact_twice() {
    for n in [2, 4] {
        let mut g = multi(n);
        let osgir = put(&mut g, 0, "Osgir, the Reconstructor");
        let stone = graveyard(&mut g, 0, "Mind Stone");
        let bear = graveyard(&mut g, 0, "Grizzly Bears");
        let ring = put(&mut g, 0, "Sol Ring");
        let with = |c, x| Action::ActivateX {
            id: osgir,
            n: 1,
            victim: Some(c),
            x,
        };
        assert!(can(&g, with(stone, 2)) && !can(&g, with(stone, 1)) && !can(&g, with(bear, 2)));
        act(&mut g, with(stone, 2));
        assert_eq!((zone(&g, stone), g.obj(osgir).tapped), (Zone::Exile, true));
        let paid = tapped_lands(&g, 0) + 2 * usize::from(g.obj(ring).tapped);
        assert_eq!(paid, 2, "X is paid");
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Mind Stone").len(), 2);
        act(&mut g, Action::ActivateWith(osgir, 0, ring));
        run(&mut g, target(osgir));
        assert_eq!((pt(&g, osgir), zone(&g, ring)), ((6, 4), Zone::Graveyard));
        // Ten lands' worth: Wurmcoil Engine needs six.
        untap(&mut g, osgir);
        tap_lands(&mut g, 0);
        let stones = tokens(&g, 0, "Mind Stone");
        for s in stones {
            g.objects[s.0 as usize].tapped = true;
        }
        let worm = graveyard(&mut g, 0, "Wurmcoil Engine");
        assert!(!can(&g, with(worm, 6)), "no mana for it");
    }
}

#[test]
fn ghireds_populated_token_attacks() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ghired = hand(&mut g, 0, "Ghired, Conclave Exile");
        cast_with(&mut g, ghired, first);
        assert_eq!(tokens(&g, 0, "Rhino").len(), 1);
        turn_of(&mut g, 3 + n as u32, 0);
        attack(&mut g, &[ghired], n - 1, first);
        let rhinos = tokens(&g, 0, "Rhino");
        assert_eq!(rhinos.len(), 2);
        let attackers = g.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        assert!(!attackers.contains(&rhinos[0]));
        assert!(attackers.contains(&rhinos[1]) && g.obj(rhinos[1]).tapped);
        assert_eq!(pt(&g, rhinos[1]), (4, 4));
    }
    // Without a creature token nothing is created, and nothing else joins the attack.
    let mut g = multi(2);
    let ghired = put(&mut g, 0, "Ghired, Conclave Exile");
    attack(&mut g, &[ghired], 1, first);
    assert_eq!(g.combat.as_ref().map(|c| c.attackers.len()), Some(1));
}

#[test]
fn leinore_draws_with_three_different_powers() {
    for n in [2, 4] {
        for (other, draws) in [
            ("Serra Angel", 1),
            ("Memnite", 1),
            ("Alesha, Who Smiles at Death", 0),
        ] {
            let mut g = multi(n);
            put(&mut g, 0, "Leinore, Autumn Sovereign"); // power 0
            let bear = put(&mut g, 0, "Grizzly Bears");
            put(&mut g, 0, other);
            begin_combat(&mut g);
            run(&mut g, target(bear));
            assert_eq!(pt(&g, bear), (3, 3), "the counter first");
            assert_eq!(cards(&g, 0), draws, "{other}");
        }
    }
}

#[test]
fn lu_xun_rides_past_those_on_foot_and_may_draw() {
    for n in [2, 4] {
        for draws in [true, false] {
            let q = n - 1;
            let mut g = multi(n);
            let lu = put(&mut g, 0, "Lu Xun, Scholar General");
            let bear = put(&mut g, q, "Grizzly Bears");
            let rider = put(&mut g, q, "Herald of Hoofbeats");
            attack(&mut g, &[lu], q, first);
            advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
            let block = |blocker| Action::Block {
                blocker,
                attacker: lu,
            };
            assert!(!can(&g, block(bear)) && can(&g, block(rider)));
            to_main2(&mut g, &[], if draws { yes_or_first } else { no_or_first });
            assert_eq!((life(&g)[q], cards(&g, 0)), (39, usize::from(draws)));
        }
    }
}

// ---------------------------------------------------------------- spells

#[test]
fn scrap_mastery_trades_battlefields_for_graveyards() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n - 1;
        let ring = put(&mut g, 0, "Sol Ring");
        let stone = graveyard(&mut g, 0, "Mind Stone");
        let memnite = put(&mut g, q, "Memnite");
        let worm = graveyard(&mut g, q, "Wurmcoil Engine");
        let bear = graveyard(&mut g, q, "Grizzly Bears");
        let c = hand(&mut g, 0, "Scrap Mastery");
        cast_with(&mut g, c, first);
        assert_eq!(
            (zone(&g, ring), zone(&g, memnite)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!((zone(&g, stone), g.obj(stone).controller), (Zone::Battlefield, 0));
        assert_eq!((zone(&g, worm), g.obj(worm).controller), (Zone::Battlefield, q));
        assert_eq!(zone(&g, bear), Zone::Graveyard);
    }
}

#[test]
fn grip_of_phyresis_arms_a_germ_with_a_stolen_equipment() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ring = put(&mut g, n - 1, "Sol Ring");
        let sword = put(&mut g, n - 1, "Sword of the Animist");
        let c = hand(&mut g, 0, "Grip of Phyresis");
        cast_with(&mut g, c, |g| {
            assert!(!object_targets(g).contains(&ring));
            target(sword)(g)
        });
        assert_eq!(g.obj(sword).controller, 0);
        let germ = tokens(&g, 0, "Phyrexian Germ")[0];
        assert_eq!(pt(&g, germ), (1, 1));
        assert_eq!(g.obj(sword).attached_to.map(|e| e.0), Some(germ));
    }
}

#[test]
fn ancient_excavation_draws_and_discards_the_same_number() {
    for n in [2, 4] {
        let mut g = multi(n);
        for _ in 0..3 {
            hand(&mut g, 0, "Murder");
        }
        let c = hand(&mut g, 0, "Ancient Excavation");
        let size = g.players[0].library.len();
        cast_with(&mut g, c, first);
        assert_eq!(g.players[0].library.len(), size - 3);
        assert_eq!((cards(&g, 0), g.players[0].graveyard.len()), (3, 4));
        let c = hand(&mut g, 0, "Ancient Excavation");
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        assert_eq!((zone(&g, c), cards(&g, 0)), (Zone::Graveyard, 4));
    }
}

// ---------------------------------------------------------------- found in the review

/// Seat 0's Progenitor Mimic enters as a copy of `of`.
fn mimic(g: &mut Game, of: ObjId) -> ObjId {
    let c = hand(g, 0, "Progenitor Mimic");
    cast_with(g, c, |g| {
        let l = g.legal_actions();
        let want = [Action::Pick(of), Action::Target(Target::Object(of)), Action::Yes];
        *want.iter().find(|a| l.contains(a)).unwrap_or(&l[0])
    });
    assert_eq!(g.def_of(c).name, g.def_of(of).name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

/// CR 716.3a: an Adventure is cast with its own characteristics only.
#[test]
fn an_adventure_half_counts_for_what_it_is() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Rootha, Mastering the Moment");
        let ring = put(&mut g, n - 1, "Sol Ring");
        let knight = hand(&mut g, 0, "Embereth Shieldbreaker // Battle Display");
        act(&mut g, Action::CastOmen(knight)); // {R}, a sorcery
        run(&mut g, target(ring));
        assert_eq!(zone(&g, ring), Zone::Graveyard);
        begin_combat(&mut g);
        settle(&mut g);
        assert_eq!(pt(&g, tokens(&g, 0, "Elemental")[0]), (1, 1));

        let mut g = multi(n);
        put(&mut g, 0, "Saheeli, Radiant Creator");
        let manual = hand(&mut g, 0, "Monster Manual // Zoological Study");
        act(&mut g, Action::CastOmen(manual)); // a sorcery, no artifact
        settle(&mut g);
        assert_eq!(g.players[0].energy, 0);
        let manual = hand(&mut g, 0, "Monster Manual // Zoological Study");
        cast_with(&mut g, manual, first);
        assert_eq!(g.players[0].energy, 1);
    }
}

/// CR 603.10a: Dina looks back at her own sacrifice.
#[test]
fn dina_draws_for_her_own_sacrifice() {
    for n in [2, 4] {
        for before in [false, true] {
            let mut g = multi(n);
            let dina = put(&mut g, 0, "Dina, Essence Brewer");
            let fodder = put(&mut g, 0, "Memnite");
            let seer = put(&mut g, 0, "Viscera Seer");
            if before {
                act(&mut g, Action::ActivateWith(seer, 0, fodder));
                settle(&mut g);
                assert_eq!(cards(&g, 0), 1);
            }
            act(&mut g, Action::ActivateWith(seer, 0, dina));
            settle(&mut g);
            assert_eq!(
                (zone(&g, dina), cards(&g, 0)),
                (Zone::Graveyard, 1),
                "once each turn"
            );
            if !before {
                act(&mut g, Action::ActivateWith(seer, 0, fodder));
                settle(&mut g);
                assert_eq!(cards(&g, 0), 1, "she's gone");
            }
        }
    }
}

/// Assimilation takes the creature types changeling gives too (CR 613.3); as it dies it's looked at as
/// it was (CR 603.10a).
#[test]
fn an_assimilated_changeling_is_a_borg_and_nothing_else() {
    for n in [2, 4] {
        for (kind, draws) in [("Zombie", 0), ("Borg", 1)] {
            let mut g = multi(n);
            let free = put(&mut g, 0, "Changeling Outcast");
            let watcher = put(&mut g, 0, "Species Specialist");
            g.objects[watcher.0 as usize].chosen_type = Some(kind.to_string());
            let c = library(&mut g, n - 1, "Changeling Outcast");
            let queen = hand(&mut g, 0, "The Borg Queen");
            cast_with(&mut g, queen, pick(vec![Target::Player(n - 1)]));
            assert_eq!((zone(&g, c), g.obj(c).controller), (Zone::Battlefield, 0));
            assert!(g.has_subtype(c, "Borg"));
            for t in ["Shapeshifter", "Elf", "Zombie"] {
                assert!(!g.has_subtype(c, t) && g.has_subtype(free, t), "{t}");
            }
            let held = cards(&g, 0);
            let m = hand(&mut g, 0, "Murder");
            cast_with(&mut g, m, yes_and(target(c))); // "you may draw a card"
            assert_eq!(
                (zone(&g, c), cards(&g, 0)),
                (Zone::Graveyard, held + draws),
                "{kind}"
            );
        }
    }
}

/// "With a finality counter on it" and "it has base power and toughness 4/4" are so as it enters
/// (CR 611.2e): Elemental Bond sees a creature with power 4.
#[test]
fn admiral_brasss_pirate_enters_as_a_4_4() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Admiral Brass, Unsinkable");
        put(&mut g, 0, "Elemental Bond");
        let pirate = graveyard(&mut g, 0, "Siren Stormtamer"); // 1/1
        begin_combat(&mut g);
        run(&mut g, yes_or_first);
        assert_eq!((zone(&g, pirate), pt(&g, pirate)), (Zone::Battlefield, (4, 4)));
        assert_eq!(cards(&g, 0), 1);
        assert!(g.obj(pirate).finality);
    }
}

/// CR 603.6a: what enters at the same time is seen, whichever card was moved first.
#[test]
fn scrap_masterys_artifacts_see_each_other_enter() {
    for n in [2, 4] {
        for watcher_first in [true, false] {
            let q = n - 1;
            let mut g = multi(n);
            let mut watchers = Vec::new();
            for (p, others) in [(0, vec!["Sol Ring", "Mind Stone"]), (q, vec!["Memnite"])] {
                if watcher_first {
                    watchers.push(graveyard(&mut g, p, "Machinesmith Automaton"));
                }
                for other in others {
                    graveyard(&mut g, p, other);
                }
                if !watcher_first {
                    watchers.push(graveyard(&mut g, p, "Machinesmith Automaton"));
                }
            }
            let c = hand(&mut g, 0, "Scrap Mastery");
            cast_with(&mut g, c, first);
            assert_eq!(
                (zone(&g, watchers[0]), zone(&g, watchers[1])),
                (Zone::Battlefield, Zone::Battlefield)
            );
            assert_eq!(g.obj(watchers[1]).controller, q);
            let grew = (g.obj(watchers[0]).counters, g.obj(watchers[1]).counters);
            assert_eq!(grew, (2, 1), "another artifact you control");
        }
    }
}

/// The later trigger is the copied card's, also once the copy has left.
#[test]
fn a_copy_of_clavileno_or_satya_leaves_its_later_trigger() {
    for n in [2, 4] {
        let mut g = multi(n);
        let theirs = put(&mut g, n - 1, "Clavileño, First of the Blessed");
        let copy = mimic(&mut g, theirs);
        let hawk = put(&mut g, 0, "Vampire Nighthawk");
        attack(&mut g, &[hawk], n - 1, target(hawk));
        assert!(g.has_subtype(hawk, "Demon"));
        to_main2(&mut g, &[], first);
        murder(&mut g, copy);
        let before = cards(&g, 0);
        murder(&mut g, hawk);
        assert_eq!(cards(&g, 0), before + 1);
        assert_eq!(tokens(&g, 0, "Vampire Demon").len(), 1);

        let mut g = multi(n);
        let theirs = put(&mut g, n - 1, "Satya, Aetherflux Genius");
        let copy = mimic(&mut g, theirs);
        let bear = put(&mut g, 0, "Grizzly Bears");
        attack(&mut g, &[copy], n - 1, target(bear));
        assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
        to_main2(&mut g, &[], first);
        murder(&mut g, copy);
        advance(&mut g, |g| {
            assert_eq!(g.turn, 3, "asked at this turn's end step");
            g.step == Step::End && matches!(g.pending, Pending::Decide(0))
        });
        act(&mut g, Action::No);
        settle(&mut g);
        assert!(tokens(&g, 0, "Grizzly Bears").is_empty());
    }
}

/// Layer 6 in timestamp order (CR 613.7): a later "loses all abilities" takes what Clavileño gave, an
/// earlier one doesn't.
#[test]
fn clavilenos_gift_goes_with_a_later_loss_of_abilities() {
    for n in [2, 4] {
        for loss_first in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Clavileño, First of the Blessed");
            let hawk = put(&mut g, 0, "Vampire Nighthawk");
            let aura = hand(&mut g, 0, "Fresh Start"); // -5/-0 and loses all abilities
            if loss_first {
                cast_with(&mut g, aura, target(hawk));
            }
            attack(&mut g, &[hawk], n - 1, target(hawk));
            assert!(g.has_subtype(hawk, "Demon"));
            to_main2(&mut g, &[], first);
            if !loss_first {
                cast_with(&mut g, aura, target(hawk));
            }
            assert!(!g.keywords(hawk).has(Keywords::FLYING));
            let before = cards(&g, 0);
            murder(&mut g, hawk);
            assert_eq!(zone(&g, hawk), Zone::Graveyard);
            assert_eq!(cards(&g, 0) - before, usize::from(loss_first));
            assert_eq!(tokens(&g, 0, "Vampire Demon").len(), usize::from(loss_first));
        }
    }
}

// ---------------------------------------------------------------- other games

/// A game without these cards never touches the lane's state.
#[test]
fn other_games_keep_the_lane_switched_off() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, 0, "Serra Angel");
        attack(&mut g, &[angel], n - 1, first);
        to_main2(&mut g, &[], first);
        murder(&mut g, bear);
        turn_of(&mut g, 3 + n as u32, 0);
        let empty = format!("{:?}", bolt_core::game::w4c_gaps1::W4cGaps1State::default());
        assert_eq!(format!("{:?}", g.w4c_gaps1), empty);
    }
}
