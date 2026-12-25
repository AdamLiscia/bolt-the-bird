//! Cards push 4, core lane trigcond (triggers that know what caused them, or how many). Scripts in
//! src/scripts/w4_c_trigcond.rs. General helpers as in tests/w3_c_f.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step,
    Target, Trigger, W4cTrigcondEffect, W4cTrigcondSpell, W4cTrigcondWhen, When, Zone,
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
    game_defs(set("CMD").unwrap().defs.clone(), n, k)
}

/// `game_with` on these card definitions, the CMD pool first.
fn game_defs(defs: Arc<Vec<CardDef>>, n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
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
            Pending::DeclareAttackers(_) if g.legal_actions().contains(&Action::FinishAttacks) => {
                Action::FinishAttacks
            }
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g), // a creature that has to attack, too
        };
        act(g, a);
    }
}

/// Plays on to seat `q`'s next turn, at its first main phase with priority: turns are played
/// through, as `start_turn` would skip the cleanup step that ends "until end of turn" effects.
fn turn_of(g: &mut Game, q: usize) {
    let now = g.turn;
    advance(g, |g| {
        (g.turn > now && g.active == q && g.step == Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
    let seats = g.n_players() as u32;
    assert_eq!(
        (g.turn + seats - 3) % seats,
        q as u32,
        "turn {} isn't seat {q}'s",
        g.turn
    );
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

/// The far opponent: seat 1 of two, seat 2 of four (not next to player 0).
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Passes to the active player's declare attackers step.
fn to_attacks(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            first(g)
        };
        act(g, a);
    }
}

#[test]
fn every_lane_trigcond_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_TRIGCOND_SCRIPTED {
        supported(name);
    }
    // Waiting:
    // T'Challa, the Black Panther: [needs:lane-casttrig] ready once merged: `W4cCasttrigSpell` with kind Artifact and
    // min_mana_value 4; the Vibranium token exists.
    // Black Bolt, Inhuman King: [needs:lane-p910] ready once merged: `W4cP910When::ThisTargetedByOpponent` names the
    // player, `Filter::lppa_about_controls` limits the target to theirs.
    // Namor, Atlantean King: [needs:token=merfolk_1_1_blue] ready once merged (the token is on core-w4-tokens):
    // `ThisAttacksPlayerWithMoreLife`, `OthersAttackingThatPlayerGet`.
    // The Fantasticar: [needs:token=construct_4_4_flying_haste] 4/4 colorless Construct artifact creature with flying
    // and haste, on no branch: `YouCastNth` with Noncreature and 4.
}

// ---- Helpers of this lane ----

/// `name` (an Aura or Equipment), controlled by `p`, attached to `c`.
fn attach(g: &mut Game, p: usize, name: &str, c: ObjId) -> ObjId {
    let x = put(g, p, name);
    let zcc = g.obj(c).zcc;
    g.objects[x.0 as usize].attached_to = Some((c, zcc));
    x
}

fn walker(g: &mut Game, p: usize) -> ObjId {
    let w = put(g, p, "Jace, the Mind Sculptor");
    g.objects[w.0 as usize].loyalty = 5;
    w
}

/// `x` is now controlled by `p`: stolen.
fn steal(g: &mut Game, x: ObjId, p: usize) {
    g.objects[x.0 as usize].controller = p;
}

/// What a creature attacks.
#[derive(Clone, Copy)]
enum At {
    P(usize),
    W(ObjId),
}

/// Declares these attacks, without resolving anything.
fn declare(g: &mut Game, who: &[(ObjId, At)]) {
    to_attacks(g);
    for &(c, at) in who {
        let a = match at {
            At::P(q) if g.n_players() > 2 => Action::AttackPlayer(c, q),
            At::P(_) => Action::Attack(c),
            At::W(w) => Action::AttackPlaneswalker(c, w),
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Resolves the attack triggers and declares `pairs` of (blocker, attacker), without resolving the
/// triggers of that.
fn block(g: &mut Game, pairs: &[(ObjId, ObjId)]) {
    settle(g);
    let mut guard = 0;
    let mut done = 0;
    while !(g.step == Step::DeclareBlockers && matches!(g.pending, Pending::Priority(_))) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        if matches!(g.pending, Pending::DeclareBlockers(_)) {
            for &(blocker, attacker) in pairs {
                let b = Action::Block { blocker, attacker };
                if g.legal_actions().contains(&b) {
                    act(g, b);
                    done += 1;
                }
            }
            act(g, Action::FinishBlocks);
        } else if matches!(g.pending, Pending::Priority(_)) {
            act(g, Action::PassPriority);
        } else {
            let a = first(g);
            act(g, a);
        }
    }
    assert_eq!(done, pairs.len(), "every block was legal");
}

/// Plays on to the second main phase, without blocks.
fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

/// Passes until `p` has priority, the stack staying as it is.
fn priority_to(g: &mut Game, p: usize) {
    let (n, step) = (g.items.len(), g.step);
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
        assert_eq!((g.items.len(), g.step), (n, step), "seat {p} got no priority");
    }
}

/// `p` activates ability `n` of `x`, targeting `at`, and everything resolves.
fn activate(g: &mut Game, p: usize, x: ObjId, n: usize, at: Target) {
    priority_to(g, p);
    act(g, Action::Activate(x, n));
    run(g, pick(vec![at]));
}

/// `p` casts `name` at `at` in response to what's on the stack; everything resolves.
fn respond(g: &mut Game, p: usize, name: &str, at: ObjId) {
    let c = hand(g, p, name);
    priority_to(g, p);
    act(g, Action::Cast(c));
    run(g, pick(vec![obj(at)]));
}

/// `g.items`' and the waiting triggers of `src`.
fn waiting(g: &Game, src: ObjId) -> usize {
    g.items
        .iter()
        .chain(&g.triggered)
        .filter(|i| i.source == src)
        .count()
}

/// Untaps `x` without anything noticing.
fn quietly_untap(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].tapped = false;
}

// ---- Nothing changes without these cards ----

#[test]
fn without_these_cards_the_lane_does_nothing() {
    let defs = &set("CMD").unwrap().defs;
    let mine = bolt_cards::scripts::W4_C_TRIGCOND_SCRIPTED;
    // Push 5 card lanes that borrow this lane's pieces: Namor, Atlantean King (w5_t); Agent 13, Sharon Carter (w5_sb).
    let borrowers = ["Namor, Atlantean King", "Agent 13, Sharon Carter"];
    for d in defs.iter() {
        let uses = d.triggers.iter().any(|t| matches!(t.when, When::W4cTrigcond(_)));
        let name = d.name.as_str();
        assert_eq!(uses, mine.contains(&name) || borrowers.contains(&name), "{name}");
    }
    for n in [2, 4] {
        let mut g = multi(n);
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 1, "Aegis Turtle");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![obj(b)]));
        declare(&mut g, &[(a, At::P(1))]);
        block(&mut g, &[(b, a)]);
        to_main2(&mut g);
        assert!(!g.w4ctc.on);
        let untouched = format!("{:?}", game_n(2).w4ctc);
        assert_eq!(format!("{:?}", g.w4ctc), untouched, "no record is kept");
    }
}

// ---- Captain America, Living Legend ----

// "Whenever a creature you control becomes tapped during your turn, if it's the first time that
// creature has become tapped this turn, untap it."

#[test]
fn captain_america_untaps_attackers_once_each_turn() {
    let mut g = multi(4);
    put(&mut g, 0, "Captain America, Living Legend");
    let a = put(&mut g, 0, "Grizzly Bears");
    let stolen = put(&mut g, 2, "Grizzly Bears");
    steal(&mut g, stolen, 0);
    declare(&mut g, &[(a, At::P(1)), (stolen, At::P(3))]);
    assert!(g.obj(a).tapped && g.obj(stolen).tapped);
    settle(&mut g);
    assert!(
        !g.obj(a).tapped && !g.obj(stolen).tapped,
        "your creatures, split attack"
    );
}

#[test]
fn captain_america_only_the_first_time_each_turn() {
    let mut g = multi(4);
    let cap = put(&mut g, 0, "Captain America, Living Legend");
    let h = put(&mut g, 0, "Hawkeye, Avenging Archer");
    activate(&mut g, 0, h, 0, Target::Player(1));
    assert!(!g.obj(h).tapped, "the first time");
    activate(&mut g, 0, h, 0, Target::Player(1));
    assert!(g.obj(h).tapped, "the second time");
    assert_eq!(life(&g), vec![40, 38, 40, 40]);
    assert_eq!(waiting(&g, cap), 0);
}

/// "It" in "if it's the first time" is the tap that triggered this. That's as true on resolution as
/// it was then (CR 603.4), whatever happens in response; the second tap has no trigger of its own.
#[test]
fn captain_america_still_untaps_after_a_second_tap_in_response() {
    let mut g = multi(4);
    let cap = put(&mut g, 0, "Captain America, Living Legend");
    let h = put(&mut g, 0, "Hawkeye, Avenging Archer");
    declare(&mut g, &[(h, At::P(1))]);
    assert!(g.obj(h).tapped);
    assert_eq!(waiting(&g, cap), 1, "the first time");
    quietly_untap(&mut g, h);
    priority_to(&mut g, 0);
    act(&mut g, Action::Activate(h, 0));
    act(&mut g, Action::Target(Target::Player(3)));
    assert!(g.obj(h).tapped, "again, as a cost");
    assert_eq!(waiting(&g, cap), 1, "none for the second time");
    settle(&mut g);
    assert_eq!(g.players[3].life, 39);
    assert!(!g.obj(h).tapped, "the first time's trigger untaps it");
}

#[test]
fn captain_america_counts_taps_from_before_he_entered() {
    let mut g = multi(2);
    let cap = hand(&mut g, 0, "Captain America, Living Legend");
    let h = put(&mut g, 0, "Hawkeye, Avenging Archer");
    activate(&mut g, 0, h, 0, Target::Player(1));
    assert!(g.obj(h).tapped);
    quietly_untap(&mut g, h);
    cast_with(&mut g, cap, first);
    assert_eq!(g.obj(cap).zone, Zone::Battlefield);
    activate(&mut g, 0, h, 0, Target::Player(1));
    assert!(g.obj(h).tapped, "tapped before he entered");
}

#[test]
fn captain_america_works_on_his_controllers_turn_only() {
    let mut g = multi(4);
    put(&mut g, 1, "Captain America, Living Legend");
    let theirs = put(&mut g, 1, "Hawkeye, Avenging Archer");
    let mine = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, 1, theirs, 0, Target::Player(2));
    assert!(g.obj(theirs).tapped, "seat 0's turn");
    declare(&mut g, &[(mine, At::P(2))]);
    settle(&mut g);
    assert!(g.obj(mine).tapped, "not seat 1's creature");
}

// ---- Hawkeye, Avenging Archer ----

#[test]
fn hawkeye_draws_for_opponents_creatures_he_damaged() {
    for q in [1, 2] {
        let mut g = multi(4);
        let h = put(&mut g, 0, "Hawkeye, Avenging Archer");
        let elf = put(&mut g, q, "Llanowar Elves");
        let n = hand_len(&g, 0);
        activate(&mut g, 0, h, 0, obj(elf));
        assert_ne!(g.obj(elf).zone, Zone::Battlefield);
        assert_eq!(hand_len(&g, 0), n + 1, "seat {q}'s");
    }
}

#[test]
fn hawkeye_counts_earlier_damage_but_not_your_creatures_or_undamaged_ones() {
    // (Hawkeye damages it, its owner, its controller, whether a card is drawn)
    let cases = [
        (true, 1, 1, true),
        (false, 1, 1, false),
        (true, 0, 0, false),
        (true, 1, 0, false), // stolen by you
        (true, 0, 3, true),  // stolen from you
    ];
    for (hits, owner, controller, draws) in cases {
        let mut g = multi(4);
        let h = put(&mut g, 0, "Hawkeye, Avenging Archer");
        let x = put(&mut g, owner, "Grizzly Bears");
        steal(&mut g, x, controller);
        let at = if hits { obj(x) } else { Target::Player(2) };
        activate(&mut g, 0, h, 0, at);
        assert_eq!(g.obj(x).zone, Zone::Battlefield);
        let n = hand_len(&g, 0);
        respond(&mut g, 0, "Murder", x);
        assert_ne!(g.obj(x).zone, Zone::Battlefield);
        assert_eq!(
            hand_len(&g, 0),
            n + usize::from(draws),
            "{hits} {owner} {controller}"
        );
    }
}

#[test]
fn hawkeye_forgets_damage_from_an_earlier_turn() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Hawkeye, Avenging Archer");
    let x = put(&mut g, 2, "Grizzly Bears");
    activate(&mut g, 0, h, 0, obj(x));
    turn_of(&mut g, 1);
    let n = hand_len(&g, 0);
    respond(&mut g, 0, "Murder", x);
    assert_ne!(g.obj(x).zone, Zone::Battlefield);
    assert_eq!(hand_len(&g, 0), n);
}

#[test]
fn hawkeye_draws_for_a_creature_dying_with_him() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Hawkeye, Avenging Archer");
    g.objects[h.0 as usize].damage = 2;
    let x = put(&mut g, 2, "Grizzly Bears");
    declare(&mut g, &[(h, At::P(2))]);
    block(&mut g, &[(x, h)]);
    let n = hand_len(&g, 0);
    to_main2(&mut g);
    assert_ne!(g.obj(h).zone, Zone::Battlefield);
    assert_ne!(g.obj(x).zone, Zone::Battlefield);
    assert_eq!(hand_len(&g, 0), n + 1, "he saw it die (CR 603.10a)");
}

/// `name` ("enter as a copy"), cast by seat 0 as a copy of `of`; it can attack and tap at once.
fn copy_of(g: &mut Game, name: &str, of: ObjId) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, |g| {
        if g.legal_actions().contains(&Action::Pick(of)) {
            Action::Pick(of)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.def_of(c).name, g.def_of(of).name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

/// CR 400.7: the new Hawkeye or Vein Drinker isn't the one whose ability deals the damage.
#[test]
fn a_blinked_source_isnt_credited_with_its_old_abilitys_damage() {
    for (name, blinked) in [
        ("Hawkeye, Avenging Archer", false),
        ("Hawkeye, Avenging Archer", true),
        ("Vein Drinker", false),
        ("Vein Drinker", true),
    ] {
        let mut g = multi(4);
        let x = put(&mut g, 0, name);
        let elves = put(&mut g, 2, "Llanowar Elves");
        priority_to(&mut g, 0);
        act(&mut g, Action::Activate(x, 0));
        act(&mut g, Action::Target(obj(elves)));
        let before = hand_len(&g, 0);
        if blinked {
            respond(&mut g, 0, "Cloudshift", x);
        } else {
            settle(&mut g);
        }
        assert_eq!(g.obj(elves).zone, Zone::Graveyard);
        assert_eq!(g.obj(x).zone, Zone::Battlefield);
        let got = hand_len(&g, 0) - before + g.obj(x).counters as usize;
        assert_eq!(got, usize::from(!blinked), "{name}, blinked: {blinked}");
    }
}

/// A copy that dies at the same time as the creature it damaged still sees it (CR 603.10a),
/// whichever of them is moved first.
#[test]
fn a_copy_of_hawkeye_dying_with_its_victim_draws() {
    for (copier, victims) in [(0, 2), (3, 2), (1, 0)] {
        let mut g = multi(4);
        let hawk = put(&mut g, 2, "Hawkeye, Avenging Archer");
        let copy = copy_of(&mut g, "Clever Impersonator", hawk);
        steal(&mut g, copy, copier);
        let angel = put(&mut g, victims, "Serra Angel");
        activate(&mut g, copier, copy, 0, obj(angel));
        assert_eq!(g.obj(angel).zone, Zone::Battlefield);
        let wrath = hand(&mut g, 0, "Wrath of God");
        act(&mut g, Action::Cast(wrath));
        let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
        settle(&mut g);
        assert_eq!(g.obj(copy).zone, Zone::Graveyard);
        assert_eq!(g.def_of(copy).name, "Clever Impersonator");
        for p in 0..4 {
            let drawn = hand_len(&g, p) - before[p];
            assert_eq!(drawn, usize::from(p == copier), "{copier} {victims}: {p}");
        }
    }
}

// ---- She-Hulk, Wallbreaker ----

#[test]
fn she_hulk_counts_each_heros_own_blockers() {
    let mut g = multi(4);
    let hulk = put(&mut g, 0, "She-Hulk, Wallbreaker");
    let nakia = put(&mut g, 0, "Nakia, Wakandan Operative");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let free = put(&mut g, 0, "Hawkeye, Avenging Archer");
    assert!(g.keywords(nakia).has(Keywords::TRAMPLE));
    assert!(!g.keywords(bears).has(Keywords::TRAMPLE));
    let b: Vec<ObjId> = (0..2).map(|_| put(&mut g, 1, "Aegis Turtle")).collect();
    let c = put(&mut g, 2, "Aegis Turtle");
    let e = put(&mut g, 3, "Aegis Turtle");
    // Each defending player blocks what attacks them.
    declare(
        &mut g,
        &[
            (hulk, At::P(1)),
            (nakia, At::P(2)),
            (bears, At::P(3)),
            (free, At::P(3)),
        ],
    );
    block(&mut g, &[(b[0], hulk), (b[1], hulk), (c, nakia), (e, bears)]);
    assert_eq!(waiting(&g, hulk), 2, "one for each blocked Hero");
    settle(&mut g);
    let counters = |x: ObjId| g.obj(x).counters;
    assert_eq!(
        (counters(hulk), counters(nakia), counters(bears), counters(free)),
        (2, 1, 0, 0)
    );
}

#[test]
fn she_hulk_counts_the_blockers_left_as_it_resolves() {
    let mut g = multi(4);
    let hulk = put(&mut g, 0, "She-Hulk, Wallbreaker");
    let b: Vec<ObjId> = (0..2).map(|_| put(&mut g, 1, "Aegis Turtle")).collect();
    declare(&mut g, &[(hulk, At::P(1))]);
    block(&mut g, &[(b[0], hulk), (b[1], hulk)]);
    respond(&mut g, 0, "Murder", b[0]);
    assert_eq!(g.obj(hulk).counters, 1);
}

// ---- Storm, Queen of Wakanda ----

#[test]
fn storm_lifts_another_attacker() {
    let mut g = multi(4);
    let storm = put(&mut g, 0, "Storm, Queen of Wakanda");
    let a = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears"); // stays home
    declare(&mut g, &[(storm, At::P(1)), (a, At::P(3))]);
    assert_eq!(object_targets(&g), vec![a]);
    run(&mut g, first);
    assert_eq!((g.power(a), g.toughness(a)), (6, 2));
    assert!(g.keywords(a).has(Keywords::FLYING));
    turn_of(&mut g, 1);
    assert_eq!(g.power(a), 2);
    assert!(!g.keywords(a).has(Keywords::FLYING));
}

#[test]
fn storm_uses_the_power_she_last_had() {
    let mut g = multi(4);
    let storm = put(&mut g, 0, "Storm, Queen of Wakanda");
    g.objects[storm.0 as usize].counters = 1;
    let a = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(storm, At::P(1)), (a, At::P(3))]);
    act(&mut g, Action::Target(obj(a)));
    respond(&mut g, 0, "Murder", storm);
    assert_ne!(g.obj(storm).zone, Zone::Battlefield);
    assert_eq!(g.power(a), 7);
}

#[test]
fn storm_strikes_fliers_attacking_her_controller_only() {
    let mut g = multi(4);
    let storm = put(&mut g, 1, "Storm, Queen of Wakanda");
    let w = walker(&mut g, 1);
    let names = ["Serra Angel", "Serra Angel", "Serra Angel", "Grizzly Bears"];
    let v: Vec<ObjId> = names.iter().map(|n| put(&mut g, 0, n)).collect();
    // At her controller, at their planeswalker, at another player; and one that doesn't fly.
    declare(
        &mut g,
        &[
            (v[0], At::P(1)),
            (v[1], At::W(w)),
            (v[2], At::P(2)),
            (v[3], At::P(1)),
        ],
    );
    assert_eq!(waiting(&g, storm), 1);
    settle(&mut g);
    assert_ne!(g.obj(v[0]).zone, Zone::Battlefield, "4 damage");
    assert!(v[1..].iter().all(|&x| g.obj(x).damage == 0));
}

#[test]
fn storm_strikes_even_after_she_left() {
    for n in [2, 4] {
        let mut g = multi(n);
        let storm = put(&mut g, 1, "Storm, Queen of Wakanda");
        let a = put(&mut g, 0, "Serra Angel");
        declare(&mut g, &[(a, At::P(1))]);
        respond(&mut g, 0, "Murder", storm);
        assert_ne!(g.obj(storm).zone, Zone::Battlefield);
        assert_ne!(g.obj(a).zone, Zone::Battlefield, "{n} seats");
    }
}

// ---- Love on the Battlefield ----

#[test]
fn love_on_the_battlefield_needs_exactly_two_attackers() {
    for k in 1..=3 {
        let mut g = multi(4);
        let love = put(&mut g, 0, "Love on the Battlefield");
        let v: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        let n = hand_len(&g, 0);
        // Together they attack two players.
        let who: Vec<_> = (0..k).map(|i| (v[i], At::P(1 + i % 2))).collect();
        declare(&mut g, &who);
        assert_eq!(waiting(&g, love), usize::from(k == 2));
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), n + usize::from(k == 2));
        for i in 0..3 {
            let strikes = g.keywords(v[i]).has(Keywords::FIRST_STRIKE);
            assert_eq!(strikes, k == 2 && i < 2, "{k} attackers");
        }
        to_main2(&mut g);
        for i in 0..3 {
            assert_eq!(g.obj(v[i]).counters, i32::from(k == 2 && i < 2), "{k} attackers");
        }
    }
}

#[test]
fn love_on_the_battlefield_only_for_those_that_hit_a_player() {
    let mut g = multi(4);
    let love = put(&mut g, 0, "Love on the Battlefield");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let wall = put(&mut g, 3, "Aegis Turtle");
    declare(&mut g, &[(a, At::P(1)), (b, At::P(3))]);
    block(&mut g, &[(wall, b)]);
    // The second ability works without the enchantment.
    respond(&mut g, 0, "Disenchant", love);
    assert_ne!(g.obj(love).zone, Zone::Battlefield);
    to_main2(&mut g);
    assert_eq!((g.obj(a).counters, g.obj(b).counters), (1, 0));
}

/// The second ability works though the copy that made it is its own card again (CR 603.7e), whether
/// it left before or after the first one resolved.
#[test]
fn a_copy_of_love_on_the_battlefield_may_leave() {
    for early in [true, false] {
        let mut g = multi(4);
        let love = put(&mut g, 1, "Love on the Battlefield");
        let copy = copy_of(&mut g, "Copy Enchantment", love);
        let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
        declare(&mut g, &[(a, At::P(2)), (b, At::P(3))]);
        assert_eq!(waiting(&g, copy), 1);
        if !early {
            settle(&mut g);
        }
        respond(&mut g, 1, "Disenchant", copy);
        assert_eq!(g.obj(copy).zone, Zone::Graveyard);
        to_main2(&mut g);
        assert_eq!((g.obj(a).counters, g.obj(b).counters), (1, 1), "{early}");
    }
}

// ---- Lady Loki, Agent of Chaos ----

/// Lady Loki for seat 0, whose library is Grizzly Bears under a Forest. Returns (Loki, bears,
/// forest).
fn loki(n: usize) -> (Game, ObjId, ObjId, ObjId) {
    let mut g = multi(n);
    let l = put(&mut g, 0, "Lady Loki, Agent of Chaos");
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    (g, l, bears, forest)
}

#[test]
fn lady_loki_swaps_the_first_spell_for_the_next_nonland() {
    for n in [2, 4] {
        let (mut g, l, bears, forest) = loki(n);
        let div = hand(&mut g, 0, "Divination");
        let cards = hand_len(&g, 0);
        act(&mut g, Action::Cast(div));
        run(&mut g, first);
        assert_eq!(g.obj(div).zone, Zone::Exile);
        assert_eq!(hand_len(&g, 0), cards - 1, "Divination never resolved");
        assert_eq!(g.obj(forest).zone, Zone::Exile);
        assert_eq!(g.obj(bears).zone, Zone::Exile);
        let mut want = vec![39; n];
        want[0] = 40;
        assert_eq!(life(&g), want, "3 - 2, to each opponent");
        assert_eq!(g.pending, Pending::FreeCast(0));
        let lands = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
        act(&mut g, Action::Cast(bears));
        run(&mut g, first);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
        assert_eq!(
            g.permanents(0).filter(|&x| g.obj(x).tapped).count(),
            lands,
            "for free"
        );
        // The second one this turn.
        let shock = hand(&mut g, 0, "Shock");
        act(&mut g, Action::Cast(shock));
        run(&mut g, |g| {
            assert_eq!(waiting(g, l), 0);
            pick(vec![Target::Player(1)])(g)
        });
        assert_eq!(g.players[1].life, 37);
    }
}

#[test]
fn lady_loki_may_leave_the_card_in_exile() {
    let (mut g, _, bears, _) = loki(4);
    let div = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(div));
    run(&mut g, first);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert!(!g.legal_actions().contains(&Action::Cast(bears)));
}

#[test]
fn lady_loki_counts_only_instants_sorceries_and_villains() {
    // A creature spell that's no Villain doesn't use up the first one.
    let (mut g, _, bears, _) = loki(4);
    let elf = hand(&mut g, 0, "Elvish Warrior");
    cast_with(&mut g, elf, first);
    assert_eq!(g.obj(elf).zone, Zone::Battlefield);
    let div = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(div));
    run(&mut g, first);
    assert_eq!(g.obj(bears).zone, Zone::Exile);

    // Loki is a Villain spell herself: the first one of the turn she's cast.
    let mut g = multi(4);
    let l = hand(&mut g, 0, "Lady Loki, Agent of Chaos");
    cast_with(&mut g, l, first);
    assert_eq!(g.obj(l).zone, Zone::Battlefield);
    let n = hand_len(&g, 0);
    let div = hand(&mut g, 0, "Divination");
    cast_with(&mut g, div, first);
    assert_eq!(g.obj(div).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 2, "Divination resolved");
}

/// Only your own spells count, from the start of each turn (another player's turn is one too).
#[test]
fn lady_loki_counts_your_spells_of_this_turn() {
    let (mut g, l, _, _) = loki(4);
    let shock = |g: &mut Game, p: usize| {
        let s = hand(g, p, "Shock");
        priority_to(g, p);
        act(g, Action::Cast(s));
        act(g, Action::Target(Target::Player(3)));
    };
    for p in [1, 2] {
        shock(&mut g, p);
        assert_eq!(waiting(&g, l), 0, "seat {p}'s");
        settle(&mut g);
    }
    shock(&mut g, 0);
    assert_eq!(waiting(&g, l), 1, "your first");
    run(&mut g, first);
    if g.pending == Pending::FreeCast(0) {
        act(&mut g, Action::PassPriority);
    }
    shock(&mut g, 0);
    assert_eq!(waiting(&g, l), 0, "your second");
    settle(&mut g);
    turn_of(&mut g, 1);
    shock(&mut g, 1);
    assert_eq!(waiting(&g, l), 0);
    settle(&mut g);
    shock(&mut g, 0);
    assert_eq!(waiting(&g, l), 1, "your first in seat 1's turn");
}

#[test]
fn lady_loki_goes_on_if_the_spell_was_countered() {
    let (mut g, _, bears, _) = loki(4);
    let div = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(div));
    respond(&mut g, 1, "Counterspell", div);
    assert_eq!(g.obj(div).zone, Zone::Graveyard, "not exiled any more");
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert_eq!(
        life(&g),
        vec![40, 39, 39, 39],
        "its mana value on the stack was 3"
    );
}

#[test]
fn lady_loki_counts_the_x_that_was_chosen() {
    let (mut g, _, _, _) = loki(2);
    let mind = hand(&mut g, 0, "Mind Spring");
    act(&mut g, Action::CastX(mind, 4));
    run(&mut g, first);
    assert_eq!(life(&g), vec![40, 36], "6 - 2");
}

// ---- Nakia, Wakandan Operative ----

// "Whenever your commander enters, you become the monarch." Not "enters under your control".

#[test]
fn nakia_makes_her_controller_the_monarch_for_their_own_commander() {
    // (Nakia's owner, her controller, whether seat 0's commander makes them the monarch)
    for (owner, controller, monarch) in [(0, 0, true), (1, 0, true), (1, 1, false), (0, 2, false)] {
        let mut g = multi(4);
        let nakia = put(&mut g, owner, "Nakia, Wakandan Operative");
        steal(&mut g, nakia, controller);
        let bello = g.commanders[0].unwrap();
        cast_with(&mut g, bello, first);
        assert_eq!(g.obj(bello).zone, Zone::Battlefield);
        let want = monarch.then_some(controller);
        assert_eq!(g.monarch.map(|m| m.0), want, "{owner} {controller}");
    }
}

#[test]
fn nakia_counts_your_commander_entering_under_another_players_control() {
    let mut g = multi(4);
    put(&mut g, 1, "Nakia, Wakandan Operative");
    let c = graveyard(&mut g, 1, "Grizzly Bears");
    g.commanders[1] = Some(c);
    let reanimate = hand(&mut g, 0, "Reanimate");
    cast_with(&mut g, reanimate, pick(vec![obj(c)]));
    assert_eq!((g.obj(c).zone, g.obj(c).controller), (Zone::Battlefield, 0));
    assert_eq!(g.monarch.map(|m| m.0), Some(1));
}

#[test]
fn nakia_ignores_other_creatures() {
    let mut g = multi(4);
    put(&mut g, 0, "Nakia, Wakandan Operative");
    let elf = hand(&mut g, 0, "Elvish Warrior");
    cast_with(&mut g, elf, first);
    assert_eq!(g.monarch, None);
}

#[test]
fn nakia_grows_a_vehicle_too() {
    let mut g = multi(4);
    let nakia = put(&mut g, 0, "Nakia, Wakandan Operative");
    let copter = put(&mut g, 2, "Smuggler's Copter");
    let stone = put(&mut g, 0, "Mind Stone");
    act(&mut g, Action::Activate(nakia, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&copter) && offered.contains(&nakia) && !offered.contains(&stone));
    run(&mut g, pick(vec![obj(copter)]));
    assert_eq!(g.obj(copter).counters, 2);
    assert!(g.obj(nakia).tapped);
    quietly_untap(&mut g, nakia);
    let bears = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[(bears, At::P(1))]);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(
        !g.legal_actions().contains(&Action::Activate(nakia, 0)),
        "as a sorcery"
    );
}

/// They see each other enter, whichever is moved first (CR 603.6a).
#[test]
fn nakia_sees_a_commander_entering_with_her() {
    for commander_first in [true, false] {
        for mine in [true, false] {
            let mut g = multi(4);
            let mut c = None;
            for bears in [commander_first, !commander_first] {
                let name = if bears {
                    "Grizzly Bears"
                } else {
                    "Nakia, Wakandan Operative"
                };
                let id = graveyard(&mut g, 0, name);
                if bears {
                    c = Some(id);
                }
            }
            if mine {
                g.commanders[0] = c;
            }
            let rise = hand(&mut g, 0, "Rise of the Dark Realms");
            cast_with(&mut g, rise, first);
            assert_eq!(g.obj(c.unwrap()).zone, Zone::Battlefield);
            let want = mine.then_some(0);
            assert_eq!(g.monarch.map(|m| m.0), want, "{commander_first} {mine}");
        }
    }
}

// ---- W'Kabi, Shield of the Nation ----

// "Whenever you attack with your commander, if you control an artifact with mana value 4 or greater,
// create a 4/4 green Rhino creature token with trample." One trigger for each attack.

#[test]
fn wkabi_needs_your_commander_and_a_big_artifact() {
    // (the attacking commander's owner, the artifact, Rhinos)
    let cases = [
        (0, Some("Hedron Archive"), 1),
        (0, Some("Mind Stone"), 0),
        (0, None, 0),
        (1, Some("Hedron Archive"), 0), // stolen: not your commander
    ];
    for (owner, artifact, rhinos) in cases {
        let mut g = multi(4);
        put(&mut g, 0, "W'Kabi, Shield of the Nation");
        if let Some(name) = artifact {
            put(&mut g, 0, name);
        }
        let c = put(&mut g, owner, "Grizzly Bears");
        steal(&mut g, c, 0);
        g.commanders[owner] = Some(c);
        let other = put(&mut g, 0, "Grizzly Bears");
        declare(&mut g, &[(other, At::P(1)), (c, At::P(2))]);
        settle(&mut g);
        let made = tokens(&g, 0, "Rhino");
        assert_eq!(made.len(), rhinos, "{owner} {artifact:?}");
        for &r in &made {
            assert_eq!((g.power(r), g.toughness(r)), (4, 4));
            assert!(g.keywords(r).has(Keywords::TRAMPLE));
        }
    }
}

#[test]
fn wkabi_checks_the_artifact_again_and_triggers_once() {
    let mut g = multi(4);
    let wkabi = put(&mut g, 0, "W'Kabi, Shield of the Nation");
    let archive = put(&mut g, 0, "Hedron Archive");
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    g.commanders[0] = Some(a);
    g.partners[0] = Some(b);
    declare(&mut g, &[(a, At::P(1)), (b, At::P(3))]);
    assert_eq!(waiting(&g, wkabi), 1, "once for both partners");
    respond(&mut g, 1, "Disenchant", archive);
    assert!(tokens(&g, 0, "Rhino").is_empty(), "checked again (CR 603.4)");
}

#[test]
fn wkabi_doesnt_watch_other_players_attacks() {
    let mut g = multi(4);
    let wkabi = put(&mut g, 1, "W'Kabi, Shield of the Nation");
    put(&mut g, 1, "Hedron Archive");
    // Seat 0 took seat 1's commander and attacks with it.
    let c = put(&mut g, 1, "Grizzly Bears");
    steal(&mut g, c, 0);
    g.commanders[1] = Some(c);
    declare(&mut g, &[(c, At::P(1))]);
    assert_eq!(waiting(&g, wkabi), 0);
}

// ---- The others ----

#[test]
fn hawkeyes_bow_hits_each_opponent() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, 0, "Hawkeye's Bow", a);
    assert_eq!((g.power(a), g.keywords(a).has(Keywords::REACH)), (3, true));
    declare(&mut g, &[(a, At::P(1)), (b, At::P(2))]);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
}

#[test]
fn cryoshatter_destroys_what_taps_or_is_damaged() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Relic Golem");
    let turtle = put(&mut g, 0, "Aegis Turtle");
    let plain = put(&mut g, 0, "Aegis Turtle");
    attach(&mut g, 1, "Cryoshatter", turtle);
    assert_eq!(g.power(turtle), -5);
    for x in [plain, turtle] {
        let shock = hand(&mut g, 0, "Shock");
        cast_with(&mut g, shock, pick(vec![obj(x)]));
    }
    assert_eq!(g.obj(plain).zone, Zone::Battlefield);
    assert_ne!(g.obj(turtle).zone, Zone::Battlefield, "dealt damage");
    assert_eq!(g.obj(a).zone, Zone::Battlefield);

    let mut g = multi(4);
    let a = put(&mut g, 0, "Serra Angel"); // vigilance: attacking doesn't tap it
    let b = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, 1, "Cryoshatter", a);
    attach(&mut g, 1, "Cryoshatter", b);
    declare(&mut g, &[(a, At::P(2)), (b, At::P(2))]);
    settle(&mut g);
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert_ne!(g.obj(b).zone, Zone::Battlefield, "tapped");
}

#[test]
fn vein_drinker_trades_damage_and_grows() {
    let mut g = multi(4);
    let v = put(&mut g, 0, "Vein Drinker");
    let x = put(&mut g, 0, "Grizzly Bears"); // your own counts too
    activate(&mut g, 0, v, 0, obj(x));
    assert_ne!(g.obj(x).zone, Zone::Battlefield);
    assert_eq!((g.obj(v).damage, g.obj(v).counters), (2, 1));

    // Killed in response: it still deals the damage, and gets none.
    let mut g = multi(4);
    let v = put(&mut g, 0, "Vein Drinker");
    let x = put(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::Activate(v, 0));
    act(&mut g, Action::Target(obj(x)));
    respond(&mut g, 1, "Murder", v);
    assert_ne!(g.obj(v).zone, Zone::Battlefield);
    assert_ne!(g.obj(x).zone, Zone::Battlefield);
}

#[test]
fn sabotage_strategist_shrinks_those_attacking_you() {
    let mut g = multi(4);
    let s = put(&mut g, 1, "Sabotage Strategist");
    let w = walker(&mut g, 1);
    let v: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    declare(
        &mut g,
        &[
            (v[0], At::P(1)),
            (v[1], At::P(1)),
            (v[2], At::P(2)),
            (v[3], At::W(w)),
        ],
    );
    assert_eq!(waiting(&g, s), 1, "one trigger");
    settle(&mut g);
    let power: Vec<i32> = v.iter().map(|&x| g.power(x)).collect();
    assert_eq!(power, vec![1, 1, 2, 2]);
}

#[test]
fn dont_move_lasts_until_your_next_turn() {
    let mut g = multi(4);
    let down = put(&mut g, 2, "Grizzly Bears");
    g.objects[down.0 as usize].tapped = true;
    let a = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Don't Move");
    cast_with(&mut g, c, first);
    assert_ne!(g.obj(down).zone, Zone::Battlefield, "already tapped");
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    turn_of(&mut g, 1);
    declare(&mut g, &[(a, At::P(3))]);
    settle(&mut g);
    assert_ne!(g.obj(a).zone, Zone::Battlefield, "another player's turn");
    turn_of(&mut g, 0);
    declare(&mut g, &[(mine, At::P(3))]);
    settle(&mut g);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield, "your next turn began");
}

/// Plays on to seat `q`'s next turn, at its first main phase: `turn_of` for a game with extra turns
/// or without some seats.
fn next_main_of(g: &mut Game, q: usize) {
    let now = g.turn;
    advance(g, |g| {
        (g.turn > now && g.active == q && g.step == Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Whether a creature of the active player's survives becoming tapped to attack seat `at`.
fn survives_tapping(g: &mut Game, at: usize) -> bool {
    let p = g.active;
    let c = put(g, p, "Grizzly Bears");
    declare(g, &[(c, At::P(at))]);
    assert!(g.obj(c).tapped);
    settle(g);
    g.obj(c).zone == Zone::Battlefield
}

fn time_warp(g: &mut Game, p: usize) {
    let c = hand(g, p, "Time Warp");
    cast_with(g, c, pick(vec![Target::Player(p)]));
}

#[test]
fn dont_move_ends_with_your_own_extra_turn() {
    let mut g = multi(2);
    // Ten lands of each: both spells this turn.
    for land in ["Plains", "Island"] {
        for _ in 0..5 {
            put(&mut g, 0, land);
        }
    }
    let c = hand(&mut g, 0, "Don't Move");
    cast_with(&mut g, c, first);
    time_warp(&mut g, 0);
    let now = g.turn;
    next_main_of(&mut g, 0);
    assert_eq!(g.turn, now + 1, "the extra turn");
    assert!(survives_tapping(&mut g, 1));
    next_main_of(&mut g, 1);
    assert!(survives_tapping(&mut g, 0), "it doesn't start again");
}

#[test]
fn dont_move_lasts_through_an_opponents_extra_turn() {
    let mut g = multi(2);
    let c = hand(&mut g, 0, "Don't Move");
    cast_with(&mut g, c, first);
    next_main_of(&mut g, 1);
    time_warp(&mut g, 1);
    assert!(!survives_tapping(&mut g, 0));
    let now = g.turn;
    next_main_of(&mut g, 1);
    assert_eq!(g.turn, now + 1, "the extra turn");
    assert!(!survives_tapping(&mut g, 0), "not your turn yet");
    next_main_of(&mut g, 0);
    assert!(survives_tapping(&mut g, 1));
}

#[test]
fn dont_move_ends_on_your_turn_though_a_player_left() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Don't Move");
    cast_with(&mut g, c, first);
    let now = g.turn;
    next_main_of(&mut g, 1);
    g.concede(2);
    assert!(!survives_tapping(&mut g, 3));
    next_main_of(&mut g, 3);
    assert!(!survives_tapping(&mut g, 1));
    next_main_of(&mut g, 0);
    assert_eq!(g.turn, now + 3);
    assert!(survives_tapping(&mut g, 1));
}

#[test]
fn dont_move_does_nothing_once_its_caster_left() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Don't Move");
    cast_with(&mut g, c, first);
    next_main_of(&mut g, 1);
    g.concede(0);
    assert!(survives_tapping(&mut g, 3), "CR 800.4d");
}

// ---- Events whose cards wait for a token, on made-up cards ----

/// The CMD pool with two made-up cards after it: (the pool, Namor's attack ability, The
/// Fantasticar's fourth spell).
fn made_up() -> (Arc<Vec<CardDef>>, usize, usize) {
    let mut defs: Vec<CardDef> = set("CMD").unwrap().defs.to_vec();
    let n = defs.len();
    let watch = |name: &str, w: W4cTrigcondWhen, e: Effect| {
        let mut d = CardDef::creature(name, "{1}", 2, 2, Keywords::NONE);
        d.triggers.push(Trigger {
            when: When::W4cTrigcond(w),
            ability: Ability::new(vec![], vec![e]),
        });
        d
    };
    let others = W4cTrigcondEffect::OthersAttackingThatPlayerGet {
        power: 2,
        toughness: 0,
    };
    defs.push(watch(
        "King",
        W4cTrigcondWhen::ThisAttacksPlayerWithMoreLife,
        Effect::LaneW4cTrigcond(others),
    ));
    let fourth = W4cTrigcondWhen::YouCastNth {
        what: W4cTrigcondSpell::Noncreature,
        nth: 4,
    };
    defs.push(watch("Car", fourth, Effect::CountersSelf { n: 1 }));
    (Arc::new(defs), n, n + 1)
}

fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

#[test]
fn attacking_a_player_with_more_life_helps_the_others_attacking_them() {
    let (defs, king, _) = made_up();
    for (theirs, pumped) in [(41, true), (40, false)] {
        let mut g = game_defs(defs.clone(), 4, 5);
        g.multi_combat = true;
        g.players[2].life = theirs;
        g.players[1].life = 50; // attacked too, but not by the king
        let k = put_def(&mut g, 0, king);
        let v: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        let w = walker(&mut g, 2);
        declare(
            &mut g,
            &[
                (k, At::P(2)),
                (v[0], At::P(2)),
                (v[1], At::P(1)),
                (v[2], At::W(w)),
            ],
        );
        settle(&mut g);
        let power: Vec<i32> = [k, v[0], v[1], v[2]].iter().map(|&x| g.power(x)).collect();
        assert_eq!(power, vec![2, if pumped { 4 } else { 2 }, 2, 2]);
    }
}

#[test]
fn the_fourth_noncreature_spell_counts_those_from_before() {
    let (defs, _, car) = made_up();
    let mut g = game_defs(defs, 4, 8);
    g.multi_combat = true;
    let c = g.add_card(0, car, Zone::Hand);
    let zap = |g: &mut Game| {
        let s = hand(g, 0, "Shock");
        cast_with(g, s, pick(vec![Target::Player(1)]));
    };
    zap(&mut g);
    zap(&mut g);
    cast_with(&mut g, c, first); // a creature spell
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    zap(&mut g);
    assert_eq!(g.obj(c).counters, 0, "the third");
    zap(&mut g);
    assert_eq!(g.obj(c).counters, 1, "the fourth");
    zap(&mut g);
    assert_eq!(g.obj(c).counters, 1, "the fifth");
}

#[test]
fn the_fourth_noncreature_spell_is_your_own_and_of_this_turn() {
    let (defs, _, car) = made_up();
    let mut g = game_defs(defs, 4, 8);
    g.multi_combat = true;
    let c = put_def(&mut g, 0, car);
    let zap = |g: &mut Game, p: usize| {
        let s = hand(g, p, "Shock");
        priority_to(g, p);
        cast_with(g, s, pick(vec![Target::Player(3)]));
    };
    for p in [0, 1, 0, 2, 1, 0, 1, 1] {
        zap(&mut g, p); // three of yours, four of seat 1's
    }
    assert_eq!(g.obj(c).counters, 0, "other players' spells don't count");
    turn_of(&mut g, 1);
    zap(&mut g, 0);
    assert_eq!(g.obj(c).counters, 0, "the first of this turn");
    for _ in 0..2 {
        zap(&mut g, 0);
        zap(&mut g, 1);
    }
    assert_eq!(g.obj(c).counters, 0, "the third");
    zap(&mut g, 0);
    assert_eq!(g.obj(c).counters, 1, "the fourth, in seat 1's turn");
}
