//! Cards push 4, core lane cmdr2: precon commanders. Scripts in src/scripts/w4_c_cmdr2.rs. Helpers
//! copied from tests/w3_c_h.rs.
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

// ---- this lane's helpers ----

/// Puts `name` on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Seat 0's untapped lands.
fn untapped_lands(g: &Game) -> usize {
    g.permanents(0)
        .filter(|&x| g.def_of(x).types.land && !g.obj(x).tapped)
        .count()
}

/// Leaves seat 0 with only `k` untapped lands of each basic type.
fn leave_lands(g: &mut Game, k: usize) {
    untap_basics(g);
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, 0, land).into_iter().skip(k) {
            g.objects[id.0 as usize].tapped = true;
        }
    }
}

/// `name` as seat 0's commander, in the command zone.
fn commander(g: &mut Game, name: &str) -> ObjId {
    let c = g.add_card(0, cid(name), Zone::Command);
    g.commanders[0] = Some(c);
    c
}

/// Casts `name` from the command zone twice: for its mana value `mv`, then for {2} more (CR 903.8);
/// one land fewer isn't enough the second time. The commander on the battlefield after that.
fn from_the_command_zone(g: &mut Game, name: &str, mv: usize) -> ObjId {
    let c = commander(g, name);
    untap_basics(g);
    let before = untapped_lands(g);
    act(g, Action::Cast(c));
    settle(g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "{name}");
    assert_eq!(before - untapped_lands(g), mv, "{name}: no tax the first time");
    g.move_card(c, Zone::Command);
    untap_basics(g);
    let before = untapped_lands(g);
    act(g, Action::Cast(c));
    settle(g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "{name}");
    assert_eq!(
        before - untapped_lands(g),
        mv + 2,
        "{name}: {{2}} the second time"
    );
    c
}

/// Seat 0 casts `spell` at player `q`.
fn burn(g: &mut Game, spell: &str, q: usize) {
    untap_basics(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    run(g, pick(vec![Target::Player(q)]));
}

/// Attaches the Aura or Equipment `a` to `c`.
fn attach(g: &mut Game, a: ObjId, c: ObjId) {
    let zcc = g.obj(c).zcc;
    g.objects[a.0 as usize].attached_to = Some((c, zcc));
}

#[test]
fn every_lane_w4_c_cmdr2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_CMDR2_SCRIPTED {
        supported(name);
    }
}

// ---- Chishiro, the Shattered Blade ----

#[test]
fn chishiro_makes_a_spirit_for_each_aura_and_equipment_you_control() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Chishiro, the Shattered Blade");
        let bear = put(&mut g, 0, "Runeclaw Bear");
        let spirits = |g: &Game| tokens(g, 0, "Spirit").len();
        cast(&mut g, "Bonesplitter", first);
        assert_eq!(spirits(&g), 1, "{n} seats: an Equipment");
        cast(&mut g, "Rancor", pick(vec![obj(bear)]));
        assert_eq!(spirits(&g), 2, "{n} seats: an Aura");
        cast(&mut g, "Sol Ring", first);
        cast(&mut g, "Impact Tremors", first);
        assert_eq!(spirits(&g), 2, "{n} seats: neither");
        let s = tokens(&g, 0, "Spirit")[0];
        assert_eq!((g.power(s), g.toughness(s)), (2, 2));
        assert!(g.keywords(s).has(Keywords::MENACE));
        assert_eq!(g.colors_of(s), [false, false, false, true, false]);
        // An opponent's Equipment makes nothing.
        let q = n - 1;
        turn_of(&mut g, 3 + q as u32, q);
        let theirs = hand(&mut g, q, "Bonesplitter");
        cast_with(&mut g, theirs, first);
        assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
        assert_eq!(spirits(&g), 2);
        assert!(tokens(&g, q, "Spirit").is_empty());
    }
}

#[test]
fn chishiro_puts_a_counter_on_each_modified_creature_you_control() {
    for n in [2, 4] {
        let mut g = multi(n);
        let chishiro = put(&mut g, 0, "Chishiro, the Shattered Blade");
        let [equipped, enchanted, counted, plain, theirs] =
            [0, 0, 0, 0, n - 1].map(|p| put(&mut g, p, "Runeclaw Bear"));
        let blade = put(&mut g, 0, "Bonesplitter");
        attach(&mut g, blade, equipped);
        let rancor = put(&mut g, 0, "Rancor");
        attach(&mut g, rancor, enchanted);
        plus(&mut g, counted, 1);
        plus(&mut g, theirs, 1);
        // An opponent's Aura doesn't modify your creature.
        let pacifism = put(&mut g, n - 1, "Pacifism");
        attach(&mut g, pacifism, plain);
        drive(&mut g, Step::End, first);
        let count = |x| g.obj(x).counters;
        assert_eq!([equipped, enchanted, counted].map(count), [1, 1, 2], "{n} seats");
        assert_eq!([chishiro, plain, theirs].map(count), [0, 0, 1], "{n} seats");
        // Only at the beginning of your own end step.
        turn_of(&mut g, 4, 1);
        drive(&mut g, Step::End, first);
        assert_eq!(g.obj(equipped).counters, 1);
    }
}

// ---- Breya, Etherium Shaper ----

/// Activates Breya's ability `n`, sacrificing `a` and `b`, with the target `t`.
fn breya(g: &mut Game, id: ObjId, n: usize, a: ObjId, b: ObjId, t: Option<Target>) {
    act(g, Action::ActivateWith(id, n, a));
    assert!(matches!(
        g.decision,
        Some(Decision::PayWithObjects { need: 2, .. })
    ));
    act(g, Action::Pick(b));
    run(g, pick(t.into_iter().collect()));
}

#[test]
fn breya_makes_two_blue_thopters() {
    for n in [2, 4] {
        let mut g = multi(n);
        cast(&mut g, "Breya, Etherium Shaper", first);
        let t = tokens(&g, 0, "Thopter");
        assert_eq!(t.len(), 2, "{n} seats");
        for x in t {
            assert_eq!((g.power(x), g.toughness(x)), (1, 1));
            assert!(g.keywords(x).has(Keywords::FLYING));
            assert!(g.types_of(x).artifact && g.types_of(x).creature);
            assert_eq!(g.colors_of(x), [false, true, false, false, false]);
        }
    }
}

#[test]
fn breya_sacrifices_the_two_artifacts_named_for_each_mode() {
    for n in [2, 4] {
        let mut g = multi(n);
        let b = put(&mut g, 0, "Breya, Etherium Shaper");
        let ring = put(&mut g, 0, "Skullclamp");
        let keep = put(&mut g, 0, "Bonesplitter");
        let bear = put(&mut g, 0, "Runeclaw Bear");
        let theirs = put(&mut g, n - 1, "Memnite");
        // The first artifact named: any of yours, Breya too; no other permanent.
        let mut offered: Vec<ObjId> = g
            .legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::ActivateWith(s, 0, v) if s == b => Some(v),
                _ => None,
            })
            .collect();
        offered.sort();
        let mut want = vec![b, ring, keep];
        want.sort();
        assert_eq!(offered, want, "{n} seats");
        assert!(!offered.contains(&bear) && !offered.contains(&theirs));
        // 3 damage to a player.
        let lands = untapped_lands(&g);
        let memnite = put(&mut g, 0, "Memnite");
        breya(&mut g, b, 0, ring, memnite, Some(Target::Player(n - 1)));
        assert_eq!(lands - untapped_lands(&g), 2);
        assert_eq!(g.obj(ring).zone, Zone::Graveyard);
        assert_eq!(g.obj(memnite).zone, Zone::Graveyard);
        assert_eq!(g.obj(keep).zone, Zone::Battlefield);
        for p in 0..n {
            assert_eq!(life(&g)[p], if p == n - 1 { 37 } else { 40 }, "{n} seats");
        }
        // -4/-4.
        let angel = put(&mut g, n - 1, "Serra Angel");
        let (x, y) = (put(&mut g, 0, "Sol Ring"), put(&mut g, 0, "Memnite"));
        breya(&mut g, b, 1, x, y, Some(obj(angel)));
        assert_eq!(g.obj(angel).zone, Zone::Graveyard);
        // 5 life, with Breya herself as one of the two.
        breya(&mut g, b, 2, b, keep, None);
        assert_eq!(life(&g)[0], 45);
        assert_eq!(g.obj(keep).zone, Zone::Graveyard);
        assert_ne!(g.obj(b).zone, Zone::Battlefield);
    }
}

#[test]
fn breya_deals_damage_to_a_planeswalker_but_not_to_a_creature() {
    let mut g = game2();
    let b = put(&mut g, 0, "Breya, Etherium Shaper");
    let ring = put(&mut g, 0, "Sol Ring");
    let bear = put(&mut g, 1, "Runeclaw Bear");
    let walker = put(&mut g, 1, "Freyalise, Llanowar's Fury");
    g.objects[walker.0 as usize].loyalty = 5;
    act(&mut g, Action::ActivateWith(b, 0, b));
    act(&mut g, Action::Pick(ring));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Target(Target::Player(0))) && l.contains(&Action::Target(Target::Player(1))));
    assert!(!l.contains(&Action::Target(obj(bear))));
    act(&mut g, Action::Target(obj(walker)));
    settle(&mut g);
    assert_eq!(g.obj(walker).loyalty, 2);
}

#[test]
fn breya_alone_is_one_artifact_too_few() {
    let mut g = game2();
    let b = put(&mut g, 0, "Breya, Etherium Shaper");
    let uses = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .filter(|a| matches!(a, Action::ActivateWith(s, ..) | Action::Activate(s, _) if *s == b))
            .count()
    };
    assert_eq!(uses(&g), 0);
    let ring = put(&mut g, 0, "Darksteel Ingot");
    assert!(uses(&g) > 0);
    // Changing their mind while naming the artifacts pays nothing.
    act(&mut g, Action::ActivateWith(b, 2, b));
    act(&mut g, Action::No);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert_eq!(untapped_lands(&g), 25);
}

// ---- Szarekh, the Silent King ----

/// The cards offered to pick now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

#[test]
fn szarekh_may_take_an_artifact_creature_or_vehicle_it_milled() {
    for n in [2, 4] {
        for take in [true, false] {
            let mut g = multi(n);
            let king = put(&mut g, 0, "Szarekh, the Silent King");
            graveyard(&mut g, 0, "Memnite"); // there already: not milled this way
            let bolt = top(&mut g, 0, "Lightning Bolt");
            let copter = top(&mut g, 0, "Smuggler's Copter");
            let myr = top(&mut g, 0, "Silver Myr");
            let mut asked = Vec::new();
            attack(&mut g, &[(king, n - 1)], |g| {
                let Pending::Decide(p) = g.pending else {
                    return first(g);
                };
                asked.push((p, picks(g), can(g, Action::No)));
                if take {
                    Action::Pick(copter)
                } else {
                    Action::No
                }
            });
            let mut offer = vec![copter, myr];
            offer.sort();
            assert_eq!(asked.len(), 1, "{n} seats");
            asked[0].1.sort();
            assert_eq!(asked[0], (0, offer, true), "{n} seats");
            let there = if take { Zone::Hand } else { Zone::Graveyard };
            assert_eq!(g.obj(copter).zone, there);
            assert_eq!(g.obj(myr).zone, Zone::Graveyard);
            assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
        }
    }
}

#[test]
fn szarekh_asks_nothing_when_no_milled_card_fits() {
    let mut g = game2();
    let king = put(&mut g, 0, "Szarekh, the Silent King");
    let milled: Vec<ObjId> = ["Sol Ring", "Runeclaw Bear", "Plains"]
        .into_iter()
        .map(|c| top(&mut g, 0, c))
        .collect();
    attack(&mut g, &[(king, 1)], |g| panic!("asked {:?}", g.decision));
    assert!(milled.iter().all(|&c| g.obj(c).zone == Zone::Graveyard));
    assert!(g.players[0].hand.is_empty());
}

#[test]
fn szarekh_finds_a_milled_card_that_was_exiled_instead() {
    // CR 701.17c: a milled card is found in the public zone it went to.
    let mut g = game2();
    let king = put(&mut g, 0, "Szarekh, the Silent King");
    put(&mut g, 1, "Rest in Peace");
    top(&mut g, 0, "Plains");
    top(&mut g, 0, "Plains");
    let myr = top(&mut g, 0, "Silver Myr");
    attack(&mut g, &[(king, 1)], |g| {
        assert_eq!(g.obj(myr).zone, Zone::Exile);
        Action::Pick(myr)
    });
    assert_eq!(g.obj(myr).zone, Zone::Hand);
}

// ---- Davros, Dalek Creator ----

/// To seat 0's end step: who was asked which question, answering the villainous choice of seat `q`
/// with `yes(q)` (`Yes`: Davros's controller draws; `No`: they discard) and the discard with the
/// last card offered.
fn davros_end(g: &mut Game, yes: impl Fn(usize) -> bool) -> Vec<(usize, bool)> {
    let mut asked = Vec::new();
    drive(g, Step::End, |g| {
        let Pending::Decide(q) = g.pending else {
            return first(g);
        };
        let l = g.legal_actions();
        let villain = l.contains(&Action::Yes);
        asked.push((q, villain));
        if !villain {
            *l.last().unwrap()
        } else if yes(q) {
            Action::Yes
        } else {
            Action::No
        }
    });
    asked
}

#[test]
fn davros_makes_one_dalek_and_each_wounded_opponent_faces_the_choice() {
    let mut g = multi(4);
    put(&mut g, 0, "Davros, Dalek Creator");
    let cards: Vec<Vec<ObjId>> = (0..4)
        .map(|p| ["Shock", "Opt"].map(|c| hand(&mut g, p, c)).to_vec())
        .collect();
    burn(&mut g, "Lightning Bolt", 1);
    burn(&mut g, "Shock", 2);
    burn(&mut g, "Lightning Bolt", 3);
    burn(&mut g, "Shock", 3);
    let before = hands(&g);
    let asked = davros_end(&mut g, |q| q == 1);
    // Seat 1 first, then seat 3, who discards a card of their own choice; seat 2 lost only 2.
    assert_eq!(asked, vec![(1, true), (3, true), (3, false)]);
    let d = tokens(&g, 0, "Dalek");
    assert_eq!(d.len(), 1, "one Dalek, whatever the number of opponents");
    assert_eq!((g.power(d[0]), g.toughness(d[0])), (3, 3));
    assert!(g.keywords(d[0]).has(Keywords::MENACE) && g.types_of(d[0]).artifact);
    assert_eq!(hands(&g), vec![before[0] + 1, 2, 2, 1]);
    assert_eq!(
        cards[3]
            .iter()
            .filter(|&&c| g.obj(c).zone == Zone::Graveyard)
            .count(),
        1
    );
}

#[test]
fn davros_at_two_seats() {
    // Loses 3, with an empty hand: they may still choose to discard (CR 701.55b).
    let mut g = game2();
    put(&mut g, 0, "Davros, Dalek Creator");
    burn(&mut g, "Lightning Bolt", 1);
    assert_eq!(davros_end(&mut g, |_| false), vec![(1, true)]);
    assert_eq!(tokens(&g, 0, "Dalek").len(), 1);
    assert_eq!(hands(&g), vec![0, 0]);
    // Loses 2: no Dalek and no choice.
    let mut g = game2();
    put(&mut g, 0, "Davros, Dalek Creator");
    burn(&mut g, "Shock", 1);
    assert_eq!(davros_end(&mut g, |_| true), vec![]);
    assert!(tokens(&g, 0, "Dalek").is_empty());
    // Your own loss counts for nothing.
    let mut g = game2();
    put(&mut g, 0, "Davros, Dalek Creator");
    burn(&mut g, "Lightning Bolt", 0);
    assert_eq!(davros_end(&mut g, |_| true), vec![]);
    assert!(tokens(&g, 0, "Dalek").is_empty());
}

// ---- Frodo, Adventurous Hobbit ----

/// Seat 0 gains the power of its own `name` with Swords to Plowshares.
fn gain(g: &mut Game, name: &str) {
    let c = put(g, 0, name);
    zap(g, "Swords to Plowshares", c, first);
}

#[test]
fn frodo_is_tempted_after_three_life_and_draws_from_the_second_time() {
    for n in [2, 4] {
        // 2 life gained: nothing.
        let mut g = multi(n);
        let frodo = put(&mut g, 0, "Frodo, Adventurous Hobbit");
        gain(&mut g, "Runeclaw Bear");
        attack(&mut g, &[(frodo, n - 1)], first);
        assert_eq!(g.ring_tempted[0], 0, "{n} seats");
        // 4 life gained, the first temptation: no card.
        let mut g = multi(n);
        let frodo = put(&mut g, 0, "Frodo, Adventurous Hobbit");
        gain(&mut g, "Serra Angel");
        attack(&mut g, &[(frodo, n - 1)], first);
        assert_eq!(g.ring_tempted[0], 1, "{n} seats");
        assert!(g.is_ring_bearer(frodo));
        assert!(g.players[0].hand.is_empty());
        // The second: a card.
        let mut g = multi(n);
        let frodo = put(&mut g, 0, "Frodo, Adventurous Hobbit");
        gain(&mut g, "Serra Angel");
        g.ring_tempts(0);
        attack(&mut g, &[(frodo, n - 1)], first);
        assert_eq!(g.ring_tempted[0], 2, "{n} seats");
        assert_eq!(g.players[0].hand.len(), 1, "{n} seats");
    }
}

#[test]
fn frodo_draws_nothing_when_another_creature_bears_the_ring() {
    for n in [2, 4] {
        for bearer_is_frodo in [true, false] {
            let mut g = multi(n);
            let frodo = put(&mut g, 0, "Frodo, Adventurous Hobbit");
            gain(&mut g, "Serra Angel");
            g.ring_tempts(0);
            let bear = put(&mut g, 0, "Runeclaw Bear");
            let chosen = if bearer_is_frodo { frodo } else { bear };
            attack(&mut g, &[(frodo, n - 1)], |g| {
                let a = Action::Pick(chosen);
                if can(g, a) {
                    a
                } else {
                    first(g)
                }
            });
            assert!(g.is_ring_bearer(chosen));
            assert_eq!(g.players[0].hand.len(), usize::from(bearer_is_frodo), "{n} seats");
        }
    }
}

#[test]
fn frodo_lets_the_target_player_fetch_sam() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n - 1;
        let sam: Vec<ObjId> = (0..n).map(|p| top(&mut g, p, "Sam, Loyal Attendant")).collect();
        let mut asked = Vec::new();
        cast(&mut g, "Frodo, Adventurous Hobbit", |g| {
            if let Pending::Decide(p) = g.pending {
                asked.push(p);
            }
            let l = g.legal_actions();
            [Action::Target(Target::Player(q)), Action::Pick(sam[q])]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
        assert_eq!(asked, vec![q], "{n} seats: the target player searches");
        for p in 0..n {
            let zone = if p == q { Zone::Hand } else { Zone::Library };
            assert_eq!(g.obj(sam[p]).zone, zone);
        }
    }
}

// ---- Nalia de'Arnise ----

#[test]
fn nalia_casts_party_spells_from_the_top_of_the_library() {
    for n in [2, 4] {
        let mut g = multi(n);
        // A Cleric, a Rogue and changelings (one an instant); no Bear and no land.
        for (name, castable) in [
            ("Soul Warden", true),
            ("Zulaport Cutthroat", true),
            ("Nameless Inversion", true),
            ("Runeclaw Bear", false),
            ("Lightning Bolt", false),
            ("Plains", false),
        ] {
            let mut h = g.clone();
            let c = top(&mut h, 0, name);
            assert!(!can(&h, Action::Cast(c)), "{name} without Nalia");
            put(&mut h, 0, "Nalia de'Arnise");
            assert_eq!(can(&h, Action::Cast(c)), castable, "{n} seats: {name}");
            assert!(!can(&h, Action::PlayLand(c)));
        }
        put(&mut g, 0, "Nalia de'Arnise");
        let c = top(&mut g, 0, "Soul Warden");
        let under = top(&mut g, 1, "Soul Warden"); // an opponent's top card stays theirs
        let lands = untapped_lands(&g);
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
        assert_eq!(lands - untapped_lands(&g), 1, "it costs its mana");
        assert!(!can(&g, Action::Cast(under)));
    }
}

#[test]
fn nalia_grows_your_creatures_with_a_full_party() {
    for n in [2, 4] {
        let mut g = multi(n);
        let nalia = put(&mut g, 0, "Nalia de'Arnise"); // the Rogue
        let more: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Universal Automaton")).collect();
        let bear = put(&mut g, 0, "Runeclaw Bear");
        let theirs = put(&mut g, n - 1, "Runeclaw Bear");
        drive(&mut g, Step::BeginCombat, first);
        for x in [nalia, more[0], more[1], more[2], bear] {
            assert_eq!(g.obj(x).counters, 1, "{n} seats");
            assert!(g.keywords(x).has(Keywords::DEATHTOUCH));
        }
        assert_eq!(g.obj(theirs).counters, 0);
        assert!(!g.keywords(theirs).has(Keywords::DEATHTOUCH));
        // Until end of turn, and not in an opponent's turn.
        turn_of(&mut g, 4, 1);
        assert!(!g.keywords(bear).has(Keywords::DEATHTOUCH));
        drive(&mut g, Step::BeginCombat, first);
        assert_eq!(g.obj(bear).counters, 1);
    }
}

#[test]
fn nalia_needs_all_four() {
    let mut g = game2();
    let nalia = put(&mut g, 0, "Nalia de'Arnise");
    put(&mut g, 0, "Universal Automaton");
    put(&mut g, 0, "Universal Automaton");
    put(&mut g, 0, "Zulaport Cutthroat"); // a second Rogue
    drive(&mut g, Step::BeginCombat, first);
    assert_eq!(g.obj(nalia).counters, 0);
    assert!(!g.keywords(nalia).has(Keywords::DEATHTOUCH));
}

// ---- Winter, Cynical Opportunist ----

/// To seat 0's end step, answering each question with the next of `answers` (then `No` or the first
/// legal action).
fn winter_end(g: &mut Game, answers: &[Action]) -> usize {
    let mut asked = 0;
    drive(g, Step::End, |g| {
        let a = answers.get(asked).copied().unwrap_or_else(|| no_or_first(g));
        asked += 1;
        assert!(can(g, a), "{a:?} of {:?}", g.legal_actions());
        a
    });
    asked
}

#[test]
fn winter_mills_three_as_it_attacks() {
    for n in [2, 4] {
        let mut g = multi(n);
        let winter = put(&mut g, 0, "Winter, Cynical Opportunist");
        attack(&mut g, &[(winter, n - 1)], first);
        assert_eq!(g.players[0].graveyard.len(), 3, "{n} seats");
        assert!((1..n).all(|q| g.players[q].graveyard.is_empty()));
    }
}

#[test]
fn winter_exiles_four_card_types_and_puts_one_back_with_finality() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Winter, Cynical Opportunist");
        let [bear, bolt, ring, tremors, plains] = [
            "Runeclaw Bear",
            "Lightning Bolt",
            "Sol Ring",
            "Impact Tremors",
            "Plains",
        ]
        .map(|c| graveyard(&mut g, 0, c));
        let mut chosen = Vec::new();
        let mut offered = Vec::new();
        drive(&mut g, Step::End, |g| {
            let next = [bear, bolt, ring, tremors].get(chosen.len()).copied();
            // `No` at any time while picking; `Yes` only with four types.
            if g.obj(bear).zone == Zone::Graveyard {
                assert!(can(g, Action::No));
                assert_eq!(can(g, Action::Yes), next.is_none());
                let Some(c) = next else {
                    return Action::Yes;
                };
                chosen.push(c);
                return Action::Pick(c);
            }
            offered = picks(g);
            Action::Pick(bear)
        });
        // The Bolt isn't a permanent card.
        offered.sort();
        let mut want = vec![bear, ring, tremors];
        want.sort();
        assert_eq!(offered, want, "{n} seats");
        assert_eq!(g.obj(bear).zone, Zone::Battlefield);
        assert!(g.obj(bear).finality);
        for c in [bolt, ring, tremors] {
            assert_eq!(g.obj(c).zone, Zone::Exile);
        }
        assert_eq!(g.obj(plains).zone, Zone::Graveyard, "not picked");
        zap(&mut g, "Murder", bear, first);
        assert_eq!(g.obj(bear).zone, Zone::Exile, "finality");
    }
}

#[test]
fn winter_may_decline_and_needs_four_types() {
    let cards = ["Runeclaw Bear", "Lightning Bolt", "Sol Ring", "Impact Tremors"];
    // Declined after picking: nothing is exiled.
    let mut g = game2();
    put(&mut g, 0, "Winter, Cynical Opportunist");
    let c = cards.map(|c| graveyard(&mut g, 0, c));
    assert_eq!(
        winter_end(&mut g, &[Action::Pick(c[0]), Action::Pick(c[1]), Action::No]),
        3
    );
    assert!(c.iter().all(|&x| g.obj(x).zone == Zone::Graveyard));
    // Three types: no question. Two creatures are one type.
    let mut g = game2();
    put(&mut g, 0, "Winter, Cynical Opportunist");
    for c in &cards[..3] {
        graveyard(&mut g, 0, c);
    }
    graveyard(&mut g, 0, "Serra Angel");
    assert_eq!(winter_end(&mut g, &[]), 0);
    // Kindred is a card type (CR 308): a kindred instant is two.
    let mut g = game2();
    put(&mut g, 0, "Winter, Cynical Opportunist");
    let c = ["Nameless Inversion", "Runeclaw Bear", "Sol Ring"].map(|c| graveyard(&mut g, 0, c));
    let mut answers: Vec<Action> = c.iter().map(|&x| Action::Pick(x)).collect();
    answers.extend([Action::Yes, Action::Pick(c[2])]);
    assert_eq!(winter_end(&mut g, &answers), 5);
    assert_eq!(g.obj(c[2]).zone, Zone::Battlefield);
    // Not in an opponent's end step.
    let mut g = game2();
    put(&mut g, 1, "Winter, Cynical Opportunist");
    for c in cards {
        graveyard(&mut g, 1, c);
    }
    assert_eq!(winter_end(&mut g, &[]), 0);
}

#[test]
fn winter_attaches_the_aura_it_puts_onto_the_battlefield() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Winter, Cynical Opportunist");
        let theirs = put(&mut g, n - 1, "Runeclaw Bear");
        let c = ["Pacifism", "Lightning Bolt", "Sol Ring", "Plains"].map(|c| graveyard(&mut g, 0, c));
        let mut answers: Vec<Action> = c.iter().map(|&x| Action::Pick(x)).collect();
        answers.extend([Action::Yes, Action::Pick(c[0]), Action::Pick(theirs)]);
        assert_eq!(winter_end(&mut g, &answers), 7, "{n} seats");
        assert_eq!(g.obj(c[0]).zone, Zone::Battlefield);
        assert_eq!(g.obj(c[0]).attached_to.map(|a| a.0), Some(theirs));
        assert!(g.obj(c[0]).finality);
    }
}

#[test]
fn winter_puts_a_curse_on_a_player() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Winter, Cynical Opportunist");
        let c = ["Paradox Haze", "Lightning Bolt", "Sol Ring", "Plains"].map(|c| graveyard(&mut g, 0, c));
        let mut answers: Vec<Action> = c.iter().map(|&x| Action::Pick(x)).collect();
        answers.extend([Action::Yes, Action::Pick(c[0]), Action::ChoosePlayer(n - 1)]);
        assert_eq!(winter_end(&mut g, &answers), 7, "{n} seats");
        assert_eq!(g.obj(c[0]).zone, Zone::Battlefield);
        assert_eq!(g.obj(c[0]).enchanted_player, Some(n - 1));
        assert!(g.obj(c[0]).finality);
    }
}

// ---- Estrid, the Masked ----

/// A planeswalker for `p` with `loyalty`.
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let w = put(g, p, name);
    g.objects[w.0 as usize].loyalty = loyalty;
    w
}

fn loyalty_ability(g: &mut Game, w: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Loyalty(w, n));
    run(g, f);
}

#[test]
fn estrid_untaps_each_enchanted_permanent_you_control() {
    for n in [2, 4] {
        let mut g = multi(n);
        let estrid = walker(&mut g, 0, "Estrid, the Masked", 3);
        let [enchanted, plain, equipped, theirs] = [0, 0, 0, n - 1].map(|p| put(&mut g, p, "Runeclaw Bear"));
        // Whoever controls the Aura.
        for (p, c) in [(n - 1, enchanted), (0, theirs)] {
            let a = put(&mut g, p, "Pacifism");
            attach(&mut g, a, c);
        }
        let blade = put(&mut g, 0, "Bonesplitter");
        attach(&mut g, blade, equipped);
        for c in [enchanted, plain, equipped, theirs] {
            g.objects[c.0 as usize].tapped = true;
        }
        loyalty_ability(&mut g, estrid, 0, first);
        assert_eq!(g.obj(estrid).loyalty, 5);
        let tapped = [enchanted, plain, equipped, theirs].map(|c| g.obj(c).tapped);
        assert_eq!(tapped, [false, true, true, true], "{n} seats");
    }
}

#[test]
fn estrid_masks_another_permanent_which_survives_once() {
    for n in [2, 4] {
        let mut g = multi(n);
        let estrid = walker(&mut g, 0, "Estrid, the Masked", 3);
        let bear = put(&mut g, 0, "Runeclaw Bear");
        let theirs = put(&mut g, n - 1, "Sol Ring");
        let land = named(&g, 0, "Plains")[0];
        let mut offered = Vec::new();
        loyalty_ability(&mut g, estrid, 1, |g| {
            offered = object_targets(g);
            Action::Target(obj(bear))
        });
        assert_eq!(g.obj(estrid).loyalty, 2);
        assert!([bear, theirs, land].iter().all(|x| offered.contains(x)));
        assert!(!offered.contains(&estrid), "another");
        let masks = tokens(&g, 0, "Mask");
        assert_eq!(masks.len(), 1, "{n} seats");
        assert_eq!(g.obj(masks[0]).attached_to.map(|a| a.0), Some(bear));
        assert_eq!(g.colors_of(masks[0]), [true, false, false, false, false]);
        assert!(g.has_subtype(masks[0], "Aura") && g.types_of(masks[0]).enchantment);
        zap(&mut g, "Murder", bear, first);
        assert_eq!(g.obj(bear).zone, Zone::Battlefield);
        assert!(tokens(&g, 0, "Mask").is_empty());
        zap(&mut g, "Murder", bear, first);
        assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    }
}

#[test]
fn estrids_mask_stays_on_an_enchantment() {
    let mut g = game2();
    let estrid = walker(&mut g, 0, "Estrid, the Masked", 3);
    let tremors = put(&mut g, 0, "Impact Tremors");
    loyalty_ability(&mut g, estrid, 1, pick(vec![obj(tremors)]));
    assert_eq!(tokens(&g, 0, "Mask").len(), 1);
    zap(&mut g, "Vindicate", tremors, first);
    assert_eq!(g.obj(tremors).zone, Zone::Battlefield);
    assert!(tokens(&g, 0, "Mask").is_empty());
}

#[test]
fn estrid_returns_the_enchantments_and_then_the_auras() {
    for n in [2, 4] {
        let mut g = multi(n);
        let estrid = walker(&mut g, 0, "Estrid, the Masked", 7);
        let courser = graveyard(&mut g, 0, "Courser of Kruphix"); // there already: returned too
        let theirs = graveyard(&mut g, n - 1, "Impact Tremors");
        let [bolt, bear, tremors, rancor, eidolon] = [
            "Lightning Bolt",
            "Runeclaw Bear",
            "Impact Tremors",
            "Rancor",
            "Eidolon of Blossoms",
        ]
        .map(|c| top(&mut g, 0, c));
        top(&mut g, 0, "Plains");
        top(&mut g, 0, "Plains");
        let mut hosts = Vec::new();
        loyalty_ability(&mut g, estrid, 2, |g| {
            if can(g, Action::Pick(eidolon)) {
                hosts = picks(g);
                Action::Pick(eidolon)
            } else {
                first(g)
            }
        });
        for c in [courser, tremors, eidolon, rancor] {
            assert_eq!(g.obj(c).zone, Zone::Battlefield, "{n} seats");
        }
        for c in [bolt, bear, theirs, estrid] {
            assert_eq!(g.obj(c).zone, Zone::Graveyard);
        }
        // The Aura saw the creatures that had just returned.
        hosts.sort();
        let mut want = vec![courser, eidolon];
        want.sort();
        assert_eq!(hosts, want);
        assert_eq!(g.obj(rancor).attached_to.map(|a| a.0), Some(eidolon));
    }
}

#[test]
fn estrid_returns_auras_onto_players_and_creature_cards() {
    // CR 303.4f-g: a returning Aura is attached to an object or player its controller chooses.
    for n in [2, 4] {
        let mut g = multi(n);
        let estrid = walker(&mut g, 0, "Estrid, the Masked", 7);
        let haze = graveyard(&mut g, 0, "Paradox Haze");
        let animate = graveyard(&mut g, 0, "Animate Dead");
        let pacifism = graveyard(&mut g, 0, "Pacifism"); // no creature to enchant: it stays
        let angel = graveyard(&mut g, n - 1, "Serra Angel");
        let mut players = Vec::new();
        loyalty_ability(&mut g, estrid, 2, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::ChoosePlayer(n - 1)) {
                players = l;
                Action::ChoosePlayer(n - 1)
            } else {
                assert_eq!(l, [Action::Pick(angel)]);
                Action::Pick(angel)
            }
        });
        let all: Vec<Action> = (0..n).map(Action::ChoosePlayer).collect();
        assert_eq!(players, all, "{n} seats");
        assert_eq!(g.obj(haze).zone, Zone::Battlefield);
        assert_eq!(g.obj(haze).enchanted_player, Some(n - 1));
        assert_eq!(g.obj(animate).attached_to.map(|a| a.0), Some(angel));
        assert_eq!(
            (g.obj(angel).zone, g.obj(angel).controller),
            (Zone::Battlefield, 0)
        );
        assert_eq!(g.obj(pacifism).zone, Zone::Graveyard, "nothing to enchant");
    }
}

#[test]
fn estrid_returns_necromancy_with_the_other_enchantments() {
    // Not an Aura card: it returns first, and its trigger works as it enters.
    let mut g = game2();
    let estrid = walker(&mut g, 0, "Estrid, the Masked", 7);
    let necromancy = graveyard(&mut g, 0, "Necromancy");
    let angel = graveyard(&mut g, 1, "Serra Angel");
    loyalty_ability(&mut g, estrid, 2, pick(vec![obj(angel)]));
    assert_eq!(g.obj(necromancy).zone, Zone::Battlefield);
    assert_eq!(
        (g.obj(angel).zone, g.obj(angel).controller),
        (Zone::Battlefield, 0)
    );
}

#[test]
fn retether_enchants_only_creatures() {
    // "Only creatures can be enchanted this way": no player, and no creature card in a graveyard.
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = put(&mut g, n - 1, "Runeclaw Bear");
        let haze = graveyard(&mut g, 0, "Paradox Haze");
        let animate = graveyard(&mut g, 0, "Animate Dead");
        let pacifism = graveyard(&mut g, 0, "Pacifism");
        let angel = graveyard(&mut g, n - 1, "Serra Angel");
        cast(&mut g, "Retether", first);
        for c in [haze, animate, angel] {
            assert_eq!(g.obj(c).zone, Zone::Graveyard, "{n} seats");
        }
        assert_eq!(g.obj(pacifism).attached_to.map(|a| a.0), Some(bear));
    }
}

// ---- Ob Nixilis of the Black Oath ----

#[test]
fn ob_nixilis_drains_and_makes_a_demon() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ob = walker(&mut g, 0, "Ob Nixilis of the Black Oath", 3);
        loyalty_ability(&mut g, ob, 0, first);
        assert_eq!(g.obj(ob).loyalty, 5);
        let mut want = vec![39; n];
        want[0] = 40 + n as i32 - 1;
        assert_eq!(life(&g), want, "{n} seats");
        let mut g = multi(n);
        let ob = walker(&mut g, 0, "Ob Nixilis of the Black Oath", 3);
        loyalty_ability(&mut g, ob, 1, first);
        assert_eq!(g.obj(ob).loyalty, 1);
        assert_eq!(life(&g)[0], 38);
        let d = tokens(&g, 0, "Demon");
        assert_eq!(d.len(), 1);
        assert_eq!((g.power(d[0]), g.toughness(d[0])), (5, 5));
        assert!(g.keywords(d[0]).has(Keywords::FLYING));
    }
}

/// The emblem abilities offered now: the emblem and the creature to sacrifice.
fn emblem_uses(g: &Game) -> Vec<(ObjId, ObjId)> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateWith(e, 0, v) if g.w4c_cmdr2.emblems.contains(&e) => Some((e, v)),
            _ => None,
        })
        .collect()
}

#[test]
fn ob_nixilis_leaves_an_emblem_that_turns_creatures_into_life_and_cards() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ob = walker(&mut g, 0, "Ob Nixilis of the Black Oath", 8);
        let angel = put(&mut g, 0, "Serra Angel");
        let wall = put(&mut g, 0, "Wall of Omens");
        put(&mut g, n - 1, "Runeclaw Bear");
        assert!(emblem_uses(&g).is_empty());
        loyalty_ability(&mut g, ob, 2, first);
        assert_eq!(g.obj(ob).zone, Zone::Graveyard, "{n} seats: loyalty 0");
        assert_eq!(g.emblems.len(), 1);
        assert_eq!(g.emblems[0].0, 0);
        let uses = emblem_uses(&g);
        let mut victims: Vec<ObjId> = uses.iter().map(|u| u.1).collect();
        victims.sort();
        let mut want = vec![angel, wall];
        want.sort();
        assert_eq!(victims, want, "your creatures only");
        let emblem = uses[0].0;
        let lands = untapped_lands(&g);
        act(&mut g, Action::ActivateWith(emblem, 0, angel));
        assert_eq!(g.obj(angel).zone, Zone::Graveyard, "a cost");
        settle(&mut g);
        assert_eq!(lands - untapped_lands(&g), 2);
        assert_eq!((life(&g)[0], g.players[0].hand.len()), (44, 4), "{n} seats");
        // In an opponent's turn too, and that opponent can't use it. X is 0 for the Wall.
        while g.active == 0 || !matches!(g.pending, Pending::Priority(_)) {
            let a = match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
        }
        assert_eq!(g.pending, Pending::Priority(1));
        assert!(emblem_uses(&g).is_empty());
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        untap_basics(&mut g);
        assert_eq!(emblem_uses(&g), vec![(emblem, wall)]);
        let cards = g.players[0].hand.len();
        act(&mut g, Action::ActivateWith(emblem, 0, wall));
        settle(&mut g);
        assert_eq!((life(&g)[0], g.players[0].hand.len()), (44, cards));
    }
}

// ---- Yuma, Proud Protector ----

#[test]
fn yuma_costs_one_less_for_each_land_card_in_your_graveyard() {
    for n in [2, 4] {
        for (lands, cost) in [(0, 8), (2, 6), (5, 3), (7, 3)] {
            let mut g = multi(n);
            for _ in 0..lands {
                graveyard(&mut g, 0, "Plains");
            }
            graveyard(&mut g, 0, "Runeclaw Bear"); // no land
            graveyard(&mut g, n - 1, "Plains"); // not yours
            let before = untapped_lands(&g);
            let yuma = hand(&mut g, 0, "Yuma, Proud Protector");
            cast_with(&mut g, yuma, no_or_first);
            assert_eq!(g.obj(yuma).zone, Zone::Battlefield);
            assert_eq!(before - untapped_lands(&g), cost, "{n} seats, {lands} lands");
        }
        // From the command zone, with two lands: the full tax the second time (CR 903.8, 601.2f).
        let mut g = multi(n);
        let yuma = commander(&mut g, "Yuma, Proud Protector");
        for _ in 0..2 {
            graveyard(&mut g, 0, "Plains");
        }
        for tax in [0, 2] {
            untap_basics(&mut g);
            let before = untapped_lands(&g);
            act(&mut g, Action::Cast(yuma));
            run(&mut g, no_or_first);
            assert_eq!(g.obj(yuma).zone, Zone::Battlefield);
            assert_eq!(before - untapped_lands(&g), 6 + tax, "{n} seats");
            g.move_card(yuma, Zone::Command);
        }
    }
}

#[test]
fn yuma_may_sacrifice_a_land_to_draw_as_he_enters_and_attacks() {
    for n in [2, 4] {
        for yes in [true, false] {
            let mut g = multi(n);
            let island = named(&g, 0, "Island")[0];
            let forest = named(&g, 0, "Forest")[0];
            let answer = |land: ObjId| {
                move |g: &Game| {
                    if yes && can(g, Action::Pick(land)) {
                        Action::Pick(land)
                    } else {
                        no_or_first(g)
                    }
                }
            };
            let yuma = cast(&mut g, "Yuma, Proud Protector", answer(island));
            let k = usize::from(yes);
            assert_eq!(g.players[0].hand.len(), k, "{n} seats");
            assert_eq!(g.obj(island).zone == Zone::Graveyard, yes);
            g.objects[yuma.0 as usize].since_turn = 0;
            attack(&mut g, &[(yuma, n - 1)], answer(forest));
            assert_eq!(g.players[0].hand.len(), 2 * k, "{n} seats");
            assert_eq!(g.obj(forest).zone == Zone::Graveyard, yes);
            assert!(tokens(&g, 0, "Plant Warrior").is_empty(), "no Desert");
        }
    }
}

#[test]
fn yuma_makes_a_plant_for_each_desert_card_put_into_your_graveyard() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Yuma, Proud Protector");
        let plants = |g: &Game| tokens(g, 0, "Plant Warrior").len();
        // From the battlefield, a hand and a library; not into an opponent's graveyard.
        let desert = put(&mut g, 0, "Desert");
        g.move_card(desert, Zone::Graveyard);
        settle(&mut g);
        assert_eq!(plants(&g), 1, "{n} seats");
        let p = tokens(&g, 0, "Plant Warrior")[0];
        assert_eq!((g.power(p), g.toughness(p)), (4, 2));
        assert!(g.keywords(p).has(Keywords::REACH));
        assert_eq!(g.colors_of(p), [false, false, false, false, true]);
        let desert = hand(&mut g, 0, "Desert");
        g.move_card(desert, Zone::Graveyard);
        settle(&mut g);
        assert_eq!(plants(&g), 2);
        let desert = top(&mut g, 0, "Desert");
        g.move_card(desert, Zone::Graveyard);
        settle(&mut g);
        assert_eq!(plants(&g), 3);
        let theirs = hand(&mut g, n - 1, "Desert");
        g.move_card(theirs, Zone::Graveyard);
        let plain = hand(&mut g, 0, "Plains");
        g.move_card(plain, Zone::Graveyard);
        settle(&mut g);
        assert_eq!(plants(&g), 3);
        assert!(tokens(&g, n - 1, "Plant Warrior").is_empty());
    }
}

// ---- review of lane cmdr2: players who left, copies, dying together, new objects ----

/// CR 800.4i: what a player who left the game lost this turn still counts for the Dalek. The choice
/// is only for those still there.
#[test]
fn davros_counts_the_life_of_an_opponent_who_left() {
    for wounded_too in [false, true] {
        let mut g = multi(4);
        put(&mut g, 0, "Davros, Dalek Creator");
        g.players[1].life = 3;
        burn(&mut g, "Lightning Bolt", 1);
        assert!(g.players[1].lost, "seat 1 is out");
        if wounded_too {
            burn(&mut g, "Lightning Bolt", 3);
        }
        let asked = davros_end(&mut g, |_| true);
        let want = if wounded_too { vec![(3, true)] } else { vec![] };
        assert_eq!(asked, want);
        assert_eq!(tokens(&g, 0, "Dalek").len(), 1, "one Dalek");
        assert_eq!(g.players[0].hand.len(), usize::from(wounded_too));
    }
    // Two seats: the game is over when the only opponent is out. Nobody lost life: no Dalek.
    let mut g = game2();
    put(&mut g, 0, "Davros, Dalek Creator");
    assert_eq!(davros_end(&mut g, |_| true), vec![]);
    assert!(tokens(&g, 0, "Dalek").is_empty());
}

/// Passes until seat `q` is asked to face the villainous choice.
fn until_asked(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Decide(q) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

/// An opponent who concedes while facing the choice doesn't end it for those after them (CR 701.55d).
#[test]
fn davros_goes_on_with_the_next_opponent_when_one_concedes() {
    for gone in [1, 2] {
        let mut g = multi(4);
        put(&mut g, 0, "Davros, Dalek Creator");
        for q in 1..4 {
            burn(&mut g, "Lightning Bolt", q);
        }
        until_asked(&mut g, 1);
        if gone == 2 {
            act(&mut g, Action::Yes);
            assert_eq!(g.pending, Pending::Decide(2));
        }
        g.concede(gone);
        for q in gone + 1..4 {
            assert_eq!(
                g.pending,
                Pending::Decide(q),
                "seat {gone} conceded: seat {q} next"
            );
            act(&mut g, Action::Yes);
        }
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), 2, "one card for each who chose");
        assert_eq!(tokens(&g, 0, "Dalek").len(), 1);
    }
}

/// The live Sycorax Commander asks in the same way.
#[test]
fn sycorax_commander_goes_on_with_the_next_opponent_when_one_concedes() {
    for gone in [1, 2] {
        let mut g = multi(4);
        for q in 1..4 {
            for _ in 0..3 {
                hand(&mut g, q, "Plains");
            }
        }
        untap_basics(&mut g);
        let c = hand(&mut g, 0, "Sycorax Commander");
        act(&mut g, Action::Cast(c));
        until_asked(&mut g, 1);
        if gone == 2 {
            act(&mut g, Action::Yes);
            assert_eq!(g.pending, Pending::Decide(2));
        }
        g.concede(gone);
        for q in gone + 1..4 {
            assert_eq!(
                g.pending,
                Pending::Decide(q),
                "seat {gone} conceded: seat {q} next"
            );
            act(&mut g, Action::Yes);
        }
        settle(&mut g);
        for q in gone + 1..4 {
            assert_eq!(g.players[q].hand.len(), 2, "discarded three, drew two");
        }
    }
    // Two seats: one question, as before.
    let mut g = game2();
    hand(&mut g, 1, "Plains");
    untap_basics(&mut g);
    let c = hand(&mut g, 0, "Sycorax Commander");
    act(&mut g, Action::Cast(c));
    until_asked(&mut g, 1);
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(life(&g), [40, 39]);
}

fn plants(g: &Game) -> usize {
    tokens(g, 0, "Plant Warrior").len()
}

/// A copy of a Desert isn't a Desert card once it's in the graveyard, and a Desert card is one
/// whatever it was a copy of (CR 707.2, 400.7).
#[test]
fn yuma_looks_at_the_card_not_at_what_it_was_a_copy_of() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Yuma, Proud Protector");
        let desert = put(&mut g, n - 1, "Desert");
        let stage = put(&mut g, 0, "Thespian's Stage");
        act(&mut g, Action::Activate(stage, 0));
        act(&mut g, Action::Target(obj(desert)));
        settle(&mut g);
        assert_eq!(g.def_of(stage).name, "Desert");
        g.move_card(stage, Zone::Graveyard);
        settle(&mut g);
        assert_eq!(g.def_of(stage).name, "Thespian's Stage");
        assert_eq!(plants(&g), 0, "{n} seats: no Desert card");
        // A Desert card that is a copy of a Plains.
        let desert = put(&mut g, 0, "Desert");
        let o = &mut g.objects[desert.0 as usize];
        o.printed_def = Some(o.def);
        o.def = cid("Plains");
        g.move_card(desert, Zone::Graveyard);
        settle(&mut g);
        assert_eq!(g.def_of(desert).name, "Desert");
        assert_eq!(plants(&g), 1, "{n} seats: a Desert card");
    }
}

/// "This land is every nonbasic land type" works in every zone (CR 604.3), and Desert is one of them
/// (CR 205.3i).
#[test]
fn yuma_sees_planar_nexus_as_a_desert_card() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Yuma, Proud Protector");
        let nexus = [
            put(&mut g, 0, "Planar Nexus"),
            hand(&mut g, 0, "Planar Nexus"),
            top(&mut g, 0, "Planar Nexus"),
        ];
        for (k, c) in nexus.into_iter().enumerate() {
            g.move_card(c, Zone::Graveyard);
            settle(&mut g);
            assert_eq!(plants(&g), k + 1, "{n} seats");
        }
    }
}

/// CR 603.6c: "from anywhere" is never a leaves-the-battlefield ability, so it doesn't look back:
/// Yuma and a Desert that die together make no token, whichever the engine moves first.
#[test]
fn yuma_makes_nothing_of_a_desert_that_dies_with_him() {
    for n in [2, 4] {
        for yuma_first in [false, true] {
            let mut g = multi(n);
            let early = yuma_first.then(|| put(&mut g, 0, "Yuma, Proud Protector"));
            let desert = put(&mut g, 0, "Desert");
            let yuma = early.unwrap_or_else(|| put(&mut g, 0, "Yuma, Proud Protector"));
            let turn = g.turn;
            // The Desert is a creature this turn.
            g.objects[desert.0 as usize].eot_creature = Some((turn, 1, 1, "Elemental", Keywords::NONE));
            cast(&mut g, "Wrath of God", first);
            assert_eq!(g.obj(desert).zone, Zone::Graveyard);
            assert_ne!(g.obj(yuma).zone, Zone::Battlefield);
            assert_eq!(plants(&g), 0, "{n} seats, Yuma first: {yuma_first}");
        }
        // Two Deserts, one before and one after him: nothing either.
        let mut g = multi(n);
        let one = put(&mut g, 0, "Desert");
        put(&mut g, 0, "Yuma, Proud Protector");
        let two = put(&mut g, 0, "Desert");
        let turn = g.turn;
        for d in [one, two] {
            g.objects[d.0 as usize].eot_creature = Some((turn, 1, 1, "Elemental", Keywords::NONE));
        }
        cast(&mut g, "Damnation", first);
        assert_eq!(plants(&g), 0, "{n} seats");
        // The Desert dies first, and Yuma only after that: the token is made.
        let mut g = multi(n);
        let desert = put(&mut g, 0, "Desert");
        let yuma = put(&mut g, 0, "Yuma, Proud Protector");
        g.move_card(desert, Zone::Graveyard);
        zap(&mut g, "Murder", yuma, first);
        assert_ne!(g.obj(yuma).zone, Zone::Battlefield);
        assert_eq!(plants(&g), 1, "{n} seats");
        // The same Desert creature, and Yuma stays.
        let mut g = multi(n);
        let desert = put(&mut g, 0, "Desert");
        put(&mut g, 0, "Yuma, Proud Protector");
        let turn = g.turn;
        g.objects[desert.0 as usize].eot_creature = Some((turn, 1, 1, "Elemental", Keywords::NONE));
        zap(&mut g, "Murder", desert, first);
        assert_eq!(plants(&g), 1, "{n} seats");
    }
}

/// CR 400.7: a Frodo who left and came back is a new object, not the one the ability is about, even
/// if he is the one chosen as the Ring-bearer.
#[test]
fn frodo_who_came_back_draws_nothing_for_the_old_one() {
    for n in [2, 4] {
        for blink in [false, true] {
            let mut g = multi(n);
            let frodo = put(&mut g, 0, "Frodo, Adventurous Hobbit");
            gain(&mut g, "Serra Angel");
            g.ring_tempts(0);
            settle(&mut g);
            to_the_attack(&mut g, frodo, n - 1);
            assert!(!g.items.is_empty(), "the trigger waits");
            let mut want = 1;
            if blink {
                untap_basics(&mut g);
                let shift = hand(&mut g, 0, "Cloudshift");
                act(&mut g, Action::Cast(shift));
                act(&mut g, Action::Target(obj(frodo)));
                want = 0;
            }
            run(&mut g, first);
            assert_eq!(g.obj(frodo).zone, Zone::Battlefield);
            assert!(g.is_ring_bearer(frodo));
            assert_eq!(g.ring_tempted[0], 2);
            assert_eq!(g.players[0].hand.len(), want, "{n} seats, blinked: {blink}");
        }
    }
}

/// Declares `c` attacking seat `q` and stops with seat 0's priority.
fn to_the_attack(g: &mut Game, c: ObjId, q: usize) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    let a = if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    };
    act(g, a);
    act(g, Action::FinishAttacks);
    assert_eq!(g.pending, Pending::Priority(0));
}

/// "Onto the battlefield with a finality counter on it": it has the counter as it enters, so what
/// looks for the counter triggers before the creature's own "when this enters" (it's put on the stack
/// below it, both being the same player's and in the order they happened).
#[test]
fn winter_puts_the_card_in_with_its_counter() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Winter, Cynical Opportunist");
        let watcher = put(&mut g, 0, "Danny Pink");
        let c = ["Elvish Visionary", "Lightning Bolt", "Sol Ring", "Impact Tremors"]
            .map(|c| graveyard(&mut g, 0, c));
        let mut answers = c.iter().map(|&x| Action::Pick(x)).collect::<Vec<_>>();
        answers.extend([Action::Yes, Action::Pick(c[0])]);
        let mut answers = answers.into_iter();
        let mut guard = 0;
        while !g.items.iter().any(|i| i.source == c[0]) {
            guard += 1;
            assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
            let a = match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => answers.next().expect("one more question"),
            };
            act(&mut g, a);
        }
        assert!(g.obj(c[0]).finality, "{n} seats");
        let order: Vec<ObjId> = g.items.iter().map(|i| i.source).collect();
        assert_eq!(order, [watcher, c[0]], "{n} seats");
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), 2, "{n} seats: one card for each");
        assert!(g.obj(c[0]).finality);
    }
}

// ---- from the command zone ----

#[test]
fn each_commander_is_cast_from_the_command_zone_with_its_tax() {
    for n in [2, 4] {
        for (name, mv) in [
            ("Chishiro, the Shattered Blade", 4),
            ("Breya, Etherium Shaper", 4),
            ("Szarekh, the Silent King", 4),
            ("Davros, Dalek Creator", 4),
            ("Frodo, Adventurous Hobbit", 2),
            ("Nalia de'Arnise", 3),
            ("Winter, Cynical Opportunist", 4),
            ("Estrid, the Masked", 4),
            ("Ob Nixilis of the Black Oath", 5),
        ] {
            let mut g = multi(n);
            from_the_command_zone(&mut g, name, mv);
        }
        // And they work as they do from the hand.
        let mut g = multi(n);
        from_the_command_zone(&mut g, "Breya, Etherium Shaper", 4);
        assert_eq!(tokens(&g, 0, "Thopter").len(), 4, "two each time she enters");
        let mut g = multi(n);
        let c = from_the_command_zone(&mut g, "Chishiro, the Shattered Blade", 4);
        cast(&mut g, "Bonesplitter", first);
        assert_eq!(tokens(&g, 0, "Spirit").len(), 1);
        // The third time costs {4} more: with only 7 untapped lands it can't be cast.
        g.move_card(c, Zone::Command);
        leave_lands(&mut g, 1);
        for land in named(&g, 0, "Island").into_iter().take(3) {
            g.objects[land.0 as usize].tapped = false;
        }
        assert_eq!(untapped_lands(&g), 7);
        assert!(!can(&g, Action::Cast(c)));
        let one = named(&g, 0, "Island")[3];
        g.objects[one.0 as usize].tapped = false;
        assert!(can(&g, Action::Cast(c)), "{n} seats: 8 lands");
    }
}

// ---- older cards are unchanged ----

#[test]
fn older_cards_are_unchanged_at_every_hook() {
    // The top-of-library and named-cost hooks, with none of this lane's cards in the game.
    let mut g = game2();
    put(&mut g, 0, "Traveling Chocobo");
    let cleric = top(&mut g, 0, "Soul Warden");
    assert!(!can(&g, Action::Cast(cleric)));
    let bird = top(&mut g, 0, "Traveling Chocobo");
    assert!(can(&g, Action::Cast(bird)));
    let forge = put(&mut g, 0, "Kuldotha Forgemaster");
    let ring = put(&mut g, 0, "Sol Ring");
    let first_named = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::ActivateWith(s, ..) if *s == forge))
    };
    assert_eq!(first_named(&g), None, "two artifacts of three");
    put(&mut g, 0, "Darksteel Ingot");
    let Some(Action::ActivateWith(_, n, _)) = first_named(&g) else {
        panic!("three artifacts");
    };
    act(&mut g, Action::ActivateWith(forge, n, ring));
    assert!(matches!(
        g.decision,
        Some(Decision::PayWithObjects { need: 3, .. })
    ));
}
