//! Cards push 5, round 2 core lane stdm2: the cards its pieces unlock (src/scripts/w5_stdm2.rs).
//! Helpers copied from tests/w5_cond.rs.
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
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::act;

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
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn game2() -> Game {
    game_with(2, 3)
}

/// Player 0 with exactly these lands (no others); the other seats with three of each basic.
fn with_lands(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for p in 1..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..3 {
                put(&mut g, p, land);
            }
        }
    }
    for l in lands {
        put(&mut g, 0, l);
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.objects[x.0 as usize].tapped)
        .count()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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
        assert!(guard < 3000, "stuck at {:?}", g.pending);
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
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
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

fn obj(x: ObjId) -> Target {
    Target::Object(x)
}

/// Casts `card` with `action`, answering targets with `want` in order, and resolves everything.
fn cast_at(g: &mut Game, action: Action, want: Vec<Target>) {
    act(g, action);
    run(g, pick(want));
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes priority around until seat `q` has it (the stack and step unchanged by the passes, as
/// long as nothing resolves).
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

fn o(g: &Game, x: ObjId) -> &bolt_core::game::Object {
    &g.objects[x.0 as usize]
}

/// A card on top of `p`'s library.
fn library_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

// ---- return from the graveyard with a finality counter ----

#[test]
fn gastal_thrillroller_returns_with_finality_for_a_discard() {
    supported("Gastal Thrillroller");
    let mut g = with_lands(2, &["Mountain", "Mountain", "Mountain"]);
    let v = graveyard(&mut g, 0, "Gastal Thrillroller");
    let opt = hand(&mut g, 0, "Opt");
    assert!(can(&g, Action::ActivateWith(v, 1, opt)));
    act(&mut g, Action::ActivateWith(v, 1, opt));
    settle(&mut g);
    assert_eq!(zone(&g, v), Zone::Battlefield);
    assert_eq!(zone(&g, opt), Zone::Graveyard, "discarded as the cost");
    assert!(o(&g, v).finality);
    assert_eq!(untapped_lands(&g, 0), 0);
    assert!(g.types_of(v).creature, "its enters trigger animates it");
    // Dying with a finality counter exiles it.
    let m = hand(&mut g, 0, "Murder");
    let mut g2 = g.clone();
    for _ in 0..3 {
        put(&mut g2, 0, "Swamp");
    }
    cast_at(&mut g2, Action::Cast(m), vec![obj(v)]);
    assert_eq!(zone(&g2, v), Zone::Exile);
    // Only as a sorcery: not on an opponent's turn.
    let mut g = game2();
    let v = graveyard(&mut g, 0, "Gastal Thrillroller");
    let opt = hand(&mut g, 0, "Opt");
    turn_of(&mut g, 4, 1);
    priority_to(&mut g, 0);
    assert!(!can(&g, Action::ActivateWith(v, 1, opt)));
}

#[test]
fn balustrade_wurm_returns_only_with_delirium() {
    supported("Balustrade Wurm");
    let mut g = game2();
    let w = graveyard(&mut g, 0, "Balustrade Wurm");
    graveyard(&mut g, 0, "Opt");
    graveyard(&mut g, 0, "Divination");
    assert!(!can(&g, Action::Activate(w, 0)), "three card types");
    graveyard(&mut g, 0, "Forest");
    assert!(
        can(&g, Action::Activate(w, 0)),
        "creature, instant, sorcery, land"
    );
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(zone(&g, w), Zone::Battlefield);
    assert!(o(&g, w).finality);
    assert!(g.def_of(w).uncounterable);
}

// ---- static conditions ----

#[test]
fn stoic_sphinx_has_hexproof_until_you_cast_a_spell() {
    supported("Stoic Sphinx");
    let mut g = game2();
    let s = put(&mut g, 0, "Stoic Sphinx");
    assert!(g.keywords(s).has(Keywords::HEXPROOF));
    assert!(g.keywords(s).has(Keywords::FLYING));
    let opt = hand(&mut g, 0, "Opt");
    cast_at(&mut g, Action::Cast(opt), vec![]);
    assert!(!g.keywords(s).has(Keywords::HEXPROOF));
    // Its controller's spells only: on seat 1's turn, seat 1 casting doesn't matter.
    turn_of(&mut g, 4, 1);
    assert!(g.keywords(s).has(Keywords::HEXPROOF));
    let opt = hand(&mut g, 1, "Opt");
    cast_at(&mut g, Action::Cast(opt), vec![]);
    assert!(g.keywords(s).has(Keywords::HEXPROOF));
}

#[test]
fn essence_channeler_flies_after_life_loss_grows_and_passes_its_counters() {
    supported("Essence Channeler");
    let mut g = game2();
    let e = put(&mut g, 0, "Essence Channeler");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.keywords(e).has(Keywords::FLYING));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(bolt), vec![Target::Player(0)]);
    assert!(g.keywords(e).has(Keywords::FLYING) && g.keywords(e).has(Keywords::VIGILANCE));
    let r = hand(&mut g, 0, "Revitalize");
    cast_at(&mut g, Action::Cast(r), vec![]);
    assert_eq!(o(&g, e).counters, 1);
    let r = hand(&mut g, 0, "Revitalize");
    cast_at(&mut g, Action::Cast(r), vec![]);
    assert_eq!(o(&g, e).counters, 2);
    let m = hand(&mut g, 0, "Murder");
    cast_at(&mut g, Action::Cast(m), vec![obj(e), obj(bears)]);
    assert_eq!(zone(&g, e), Zone::Graveyard);
    assert_eq!(o(&g, bears).counters, 2, "its counters, as it last existed");
}

// ---- enters tapped if it's not your turn ----

#[test]
fn eddymurk_crab_costs_less_and_enters_tapped_off_turn() {
    supported("Eddymurk Crab");
    // {5}{U}{U} less two: five Islands pay for it.
    let mut g = with_lands(2, &["Island"; 5]);
    graveyard(&mut g, 0, "Opt");
    graveyard(&mut g, 0, "Divination");
    let b1 = put(&mut g, 1, "Grizzly Bears");
    let b2 = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Eddymurk Crab");
    assert!(can(&g, Action::Cast(c)));
    cast_at(&mut g, Action::Cast(c), vec![obj(b1), obj(b2)]);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert!(!o(&g, c).tapped, "your turn");
    assert!(o(&g, b1).tapped && o(&g, b2).tapped);
    // Flashed in on an opponent's turn, it enters tapped.
    let mut g = game2();
    for _ in 0..2 {
        put(&mut g, 0, "Island");
    }
    let c = hand(&mut g, 0, "Eddymurk Crab");
    turn_of(&mut g, 4, 1);
    priority_to(&mut g, 0);
    cast_at(&mut g, Action::Cast(c), vec![]);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert!(o(&g, c).tapped, "not your turn");
}

#[test]
fn horned_loch_whale_enters_tapped_off_turn_and_its_adventure_tucks_an_attacker() {
    supported("Horned Loch-Whale // Lagoon Breach");
    let mut g = game2();
    let w = hand(&mut g, 0, "Horned Loch-Whale // Lagoon Breach");
    cast_at(&mut g, Action::Cast(w), vec![]);
    assert!(!o(&g, w).tapped, "your turn");
    // Lagoon Breach on seat 1's attacker: seat 1 (the owner) chooses; Yes is the top.
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let w = hand(&mut g, 0, "Horned Loch-Whale // Lagoon Breach");
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(1)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    priority_to(&mut g, 0);
    let omen = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::CastOmen(c) if *c == w))
        .expect("the adventure is castable");
    act(&mut g, omen);
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(bears))) {
            Action::Target(Target::Object(bears))
        } else if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, bears), Zone::Library);
    assert_eq!(
        g.players[1].library.last(),
        Some(&bears),
        "on top, its owner's choice"
    );
    assert_eq!(zone(&g, w), Zone::Exile, "on an adventure");
    // Then cast from exile on seat 1's turn: it enters tapped.
    if can(&g, Action::Cast(w)) {
        cast_at(&mut g, Action::Cast(w), vec![]);
        assert!(o(&g, w).tapped, "not your turn");
    }
}

// ---- healing damage ----

#[test]
fn wolverine_fights_and_each_new_damage_heals_the_old() {
    supported("Wolverine, Fierce Fighter");
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let w = hand(&mut g, 0, "Wolverine, Fierce Fighter");
    cast_at(&mut g, Action::Cast(w), vec![obj(bears)]);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(o(&g, w).damage, 2);
    // 3 more would be lethal to a 3/5; instead only the new 3 is marked.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(bolt), vec![obj(w)]);
    assert_eq!(zone(&g, w), Zone::Battlefield);
    assert_eq!(o(&g, w).damage, 3);
    let shock = hand(&mut g, 0, "Shock");
    cast_at(&mut g, Action::Cast(shock), vec![obj(w)]);
    assert_eq!(o(&g, w).damage, 2);
}

// ---- effects ----

#[test]
fn amalia_explores_on_life_gain_and_wipes_the_board_at_exactly_twenty() {
    supported("Amalia Benavides Aguirre");
    for (start, wiped) in [(17, true), (16, false)] {
        let mut g = game2();
        let a = put(&mut g, 0, "Amalia Benavides Aguirre");
        g.objects[a.0 as usize].counters = start;
        let bears = put(&mut g, 1, "Grizzly Bears");
        let mine = put(&mut g, 0, "Serra Angel");
        library_top(&mut g, 0, "Grizzly Bears"); // a nonland: +1/+1 counter
        library_top(&mut g, 0, "Opt"); // Revitalize draws this first
        let gain = hand(&mut g, 0, "Revitalize");
        cast_at(&mut g, Action::Cast(gain), vec![]);
        assert_eq!(o(&g, a).counters, start + 1);
        assert_eq!(zone(&g, a), Zone::Battlefield, "it isn't another creature");
        assert_eq!(zone(&g, bears) == Zone::Graveyard, wiped, "start {start}");
        assert_eq!(zone(&g, mine) == Zone::Graveyard, wiped, "start {start}");
    }
}

#[test]
fn settle_the_wreckage_exiles_one_players_attackers_and_they_fetch_basics() {
    supported("Settle the Wreckage");
    let mut g = game_with(4, 3);
    let (a1, a2) = (put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Serra Angel"));
    let stay = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Settle the Wreckage");
    turn_of(&mut g, 5, 2);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(2)));
    for a in [a1, a2] {
        let at = Action::AttackPlayer(a, 0);
        let a = if can(&g, at) { at } else { Action::Attack(a) };
        act(&mut g, a);
    }
    act(&mut g, Action::FinishAttacks);
    priority_to(&mut g, 0);
    let lands_before = g.permanents(2).filter(|&x| g.types_of(x).land).count();
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(2))) {
            Action::Target(Target::Player(2))
        } else {
            l[0]
        }
    });
    assert_eq!(zone(&g, a1), Zone::Exile);
    assert_eq!(zone(&g, a2), Zone::Exile);
    assert_eq!(zone(&g, stay), Zone::Battlefield, "not attacking");
    let lands: Vec<ObjId> = g.permanents(2).filter(|&x| g.types_of(x).land).collect();
    assert_eq!(lands.len(), lands_before + 2, "two basics for two creatures");
    assert!(lands.iter().filter(|&&x| o(&g, x).tapped).count() >= 2);
}

#[test]
fn perilous_snare_exiles_and_counters_at_max_speed() {
    supported("Perilous Snare");
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Perilous Snare");
    cast_at(&mut g, Action::Cast(s), vec![obj(bears)]);
    assert_eq!(zone(&g, bears), Zone::Exile);
    assert_eq!(g.w5cp1.speed[0], 1, "start your engines");
    assert!(!can(&g, Action::Activate(s, 0)), "not at max speed");
    g.w5cp1.speed[0] = 4;
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![obj(mine)]));
    assert_eq!(o(&g, mine).counters, 1);
}

#[test]
fn sunderflock_costs_less_by_your_biggest_elemental_and_bounces_the_rest() {
    supported("Sunderflock");
    let mut g = with_lands(2, &["Island"; 4]);
    let fusion = put(&mut g, 0, "Fusion Elemental");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Sunderflock");
    assert!(can(&g, Action::Cast(c)), "{{7}}{{U}}{{U}} less 5");
    cast_at(&mut g, Action::Cast(c), vec![]);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(zone(&g, fusion), Zone::Battlefield);
    assert_eq!(zone(&g, mine), Zone::Hand);
    assert_eq!(zone(&g, theirs), Zone::Hand);
}

// ---- void ----

#[test]
fn tragic_trajectory_is_minus_ten_only_after_a_nonland_permanent_left() {
    supported("Tragic Trajectory");
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Tragic Trajectory");
    cast_at(&mut g, Action::Cast(c), vec![obj(angel)]);
    assert_eq!(zone(&g, angel), Zone::Battlefield, "-2/-2 on a 4/4");
    assert_eq!(g.power(angel), 2);
    // A land leaving doesn't count; a creature dying does.
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let rhino = put(&mut g, 1, "Siege Rhino");
    let land = g.permanents(1).find(|&x| g.types_of(x).land).unwrap();
    g.move_card(land, Zone::Graveyard);
    let c = hand(&mut g, 0, "Tragic Trajectory");
    cast_at(&mut g, Action::Cast(c), vec![obj(rhino)]);
    assert_eq!(zone(&g, rhino), Zone::Battlefield, "a land left: -2/-2 only");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(bolt), vec![obj(bears)]);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    let c = hand(&mut g, 0, "Tragic Trajectory");
    cast_at(&mut g, Action::Cast(c), vec![obj(angel)]);
    assert_eq!(zone(&g, angel), Zone::Graveyard, "void: -10/-10");
    // Two turns later the record is stale.
    turn_of(&mut g, 4, 1);
    turn_of(&mut g, 5, 0);
    let c = hand(&mut g, 0, "Tragic Trajectory");
    cast_at(&mut g, Action::Cast(c), vec![obj(rhino)]);
    assert_eq!(zone(&g, rhino), Zone::Battlefield);
}

#[test]
fn elegy_acolyte_draws_on_combat_damage_and_makes_a_robot_with_void() {
    supported("Elegy Acolyte");
    let mut g = game2();
    let a = put(&mut g, 0, "Elegy Acolyte");
    let n = hand_len(&g, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(life(&g), vec![40 + 4 - 1, 36], "lifelink 4, lost 1");
    // Nothing left the battlefield: no Robot at the end step.
    advance(&mut g, |g| g.turn == 4);
    assert!(g.permanents(0).all(|x| !g.is_token(x)));
    turn_of(&mut g, 5, 0);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(bolt), vec![obj(bears)]);
    advance(&mut g, |g| g.turn == 6);
    assert_eq!(g.permanents(0).filter(|&x| g.is_token(x)).count(), 1, "a Robot");
}

// ---- attack conditions ----

/// Seat 0 attacks seat `q` with `a` (declaration only; triggers resolve).
fn declare(g: &mut Game, a: ObjId, q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    let at = Action::AttackPlayer(a, q);
    let at = if can(g, at) { at } else { Action::Attack(a) };
    act(g, at);
    act(g, Action::FinishAttacks);
    run(g, first);
}

fn vampires(g: &Game) -> usize {
    g.permanents(0).filter(|&x| g.is_token(x)).count()
}

#[test]
fn preacher_of_the_schism_checks_life_as_it_attacks() {
    supported("Preacher of the Schism");
    // Tied at 40: both trigger.
    let mut g = game2();
    let p = put(&mut g, 0, "Preacher of the Schism");
    let n = hand_len(&g, 0);
    declare(&mut g, p, 1);
    assert_eq!(vampires(&g), 1);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(life(&g)[0], 39);
    // The defender behind: only the draw.
    let mut g = game2();
    g.players[1].life = 30;
    let p = put(&mut g, 0, "Preacher of the Schism");
    declare(&mut g, p, 1);
    assert_eq!(vampires(&g), 0);
    assert_eq!(life(&g)[0], 39);
    // You behind: only the Vampire.
    let mut g = game2();
    g.players[0].life = 30;
    let p = put(&mut g, 0, "Preacher of the Schism");
    let n = hand_len(&g, 0);
    declare(&mut g, p, 1);
    assert_eq!(vampires(&g), 1);
    assert_eq!(hand_len(&g, 0), n);
    // Four seats: attacking seat 2 counts only if seat 2 has the most life (seat 3 has more).
    let mut g = game_with(4, 1);
    g.players[3].life = 50;
    let p = put(&mut g, 0, "Preacher of the Schism");
    declare(&mut g, p, 2);
    assert_eq!(vampires(&g), 0);
    let mut g = game_with(4, 1);
    g.players[1].life = 30;
    g.players[3].life = 30;
    let p = put(&mut g, 0, "Preacher of the Schism");
    declare(&mut g, p, 2);
    assert_eq!(vampires(&g), 1, "seat 2 tied with you for the most");
}

#[test]
fn preacher_of_the_schism_trigger_isnt_rechecked_on_resolution() {
    let mut g = game2();
    let p = put(&mut g, 0, "Preacher of the Schism");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(p));
    act(&mut g, Action::FinishAttacks);
    // Both triggers are on the stack; the defender then drops below you before they resolve.
    assert!(!g.items.is_empty() || !g.triggered.is_empty());
    g.players[1].life = 10;
    run(&mut g, first);
    assert_eq!(vampires(&g), 1, "checked as it triggered");
}

// ---- counters ----

#[test]
fn leatherhead_enters_hexproof_and_trades_a_counter_for_an_artifact() {
    supported("Leatherhead, Swamp Stalker");
    let mut g = game2();
    let l = hand(&mut g, 0, "Leatherhead, Swamp Stalker");
    cast_at(&mut g, Action::Cast(l), vec![]);
    assert!(g.keywords(l).has(Keywords::HEXPROOF), "a hexproof counter");
    let ring = put(&mut g, 1, "Spellbook");
    let mine = put(&mut g, 0, "Ornithopter");
    turn_of(&mut g, 5, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(l));
    act(&mut g, Action::FinishAttacks);
    // Remove the counter (any answer but No), then target seat 1's artifact.
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            Pending::ChooseTarget(_) => {
                assert!(!l.contains(&Action::Target(obj(mine))), "that player's only");
                Action::Target(obj(ring))
            }
            _ => l.iter().copied().find(|&a| a != Action::No).unwrap_or(l[0]),
        };
        act(&mut g, a);
    }
    assert_eq!(life(&g)[1], 35);
    assert!(!g.keywords(l).has(Keywords::HEXPROOF), "the counter came off");
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(zone(&g, mine), Zone::Battlefield, "that player's only");
    // Declining removes nothing and destroys nothing.
    let mut g = game2();
    let l = hand(&mut g, 0, "Leatherhead, Swamp Stalker");
    cast_at(&mut g, Action::Cast(l), vec![]);
    let ring = put(&mut g, 1, "Spellbook");
    turn_of(&mut g, 5, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(l));
    act(&mut g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 200);
        let l = g.legal_actions();
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ if l.contains(&Action::No) => Action::No,
            _ => l[0],
        };
        act(&mut g, a);
    }
    assert!(g.keywords(l).has(Keywords::HEXPROOF));
    assert_eq!(zone(&g, ring), Zone::Battlefield);
}

// ---- printed web-slinging ----

#[test]
fn spider_sense_counters_instants_sorceries_and_triggers_only() {
    supported("Spider-Sense");
    // Seat 1 casts Divination; seat 0 counters it.
    let mut g = game2();
    turn_of(&mut g, 4, 1);
    let div = hand(&mut g, 1, "Divination");
    let ss = hand(&mut g, 0, "Spider-Sense");
    act(&mut g, Action::Cast(div));
    let n = hand_len(&g, 1);
    priority_to(&mut g, 0);
    act(&mut g, Action::Cast(ss));
    run(&mut g, pick(vec![obj(div)]));
    assert_eq!(zone(&g, div), Zone::Graveyard);
    assert_eq!(hand_len(&g, 1), n, "countered: no draws");
    // A creature spell isn't a legal target: with only one on the stack it can't be cast.
    let mut g = game2();
    turn_of(&mut g, 4, 1);
    let bears = hand(&mut g, 1, "Grizzly Bears");
    let ss = hand(&mut g, 0, "Spider-Sense");
    act(&mut g, Action::Cast(bears));
    priority_to(&mut g, 0);
    assert!(!can(&g, Action::Cast(ss)));
    // An activated ability isn't either.
    let mut g = game2();
    let pyro = put(&mut g, 1, "Prodigal Pyromancer");
    let ss = hand(&mut g, 0, "Spider-Sense");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::Activate(pyro, 0));
    run_targets_only(&mut g, Target::Player(0));
    priority_to(&mut g, 0);
    assert!(!can(&g, Action::Cast(ss)), "an activated ability");
    // A triggered ability is: Soul Warden's gain.
    let mut g = game2();
    put(&mut g, 1, "Soul Warden");
    let ss = hand(&mut g, 0, "Spider-Sense");
    turn_of(&mut g, 4, 1);
    let bears = hand(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    let mut guard = 0;
    while g
        .items
        .iter()
        .all(|i| !matches!(i.kind, bolt_core::StackKind::Trigger(_)))
    {
        guard += 1;
        assert!(guard < 20);
        act(&mut g, Action::PassPriority);
    }
    priority_to(&mut g, 0);
    assert!(can(&g, Action::Cast(ss)));
    act(&mut g, Action::Cast(ss));
    run(&mut g, first);
    assert_eq!(life(&g)[1], 40, "Soul Warden's trigger was countered");
}

/// Answers only the pending target with `t`.
fn run_targets_only(g: &mut Game, t: Target) {
    if let Pending::ChooseTarget(_) = g.pending {
        act(g, Action::Target(t));
    }
}

#[test]
fn spider_sense_web_slings_for_u_returning_a_tapped_creature() {
    let mut g = with_lands(2, &["Island"]);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let ss = hand(&mut g, 0, "Spider-Sense");
    turn_of(&mut g, 4, 1);
    let div = hand(&mut g, 1, "Divination");
    act(&mut g, Action::Cast(div));
    priority_to(&mut g, 0);
    assert!(!can(&g, Action::CastWith(ss, elf)), "the Elves are untapped");
    g.objects[elf.0 as usize].tapped = true;
    assert!(!can(&g, Action::Cast(ss)), "one Island: {{1}}{{U}} isn't payable");
    assert!(can(&g, Action::CastWith(ss, elf)));
    act(&mut g, Action::CastWith(ss, elf));
    run(&mut g, pick(vec![obj(div)]));
    assert_eq!(zone(&g, elf), Zone::Hand, "returned as the cost");
    assert_eq!(zone(&g, div), Zone::Graveyard);
    assert_eq!(untapped_lands(&g, 0), 0);
}

// ---- a graveyard card to play ----

#[test]
fn thor_exiles_an_equipment_instant_or_sorcery_to_play_through_your_next_turn() {
    supported("Thor, God of Thunder");
    // Four seats: playable through seat 0's next turn (turn 7), not just two turns on.
    let mut g = game_with(4, 1);
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let thor = hand(&mut g, 0, "Thor, God of Thunder");
    for _ in 0..4 {
        put(&mut g, 0, "Mountain");
    }
    let t = g.turn;
    act(&mut g, Action::Cast(thor));
    let mut offered_bears = true;
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered_bears = can(g, Action::Target(obj(bears)));
            return Action::Target(obj(bolt));
        }
        first(g)
    });
    assert!(!offered_bears, "a creature card isn't one");
    assert_eq!(zone(&g, bolt), Zone::Exile);
    assert_eq!(o(&g, bolt).playable, Some((0, t + 4)));
    // Two seats: through turn 5.
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let thor = hand(&mut g, 0, "Thor, God of Thunder");
    put(&mut g, 0, "Mountain");
    put(&mut g, 0, "Mountain");
    cast_at(&mut g, Action::Cast(thor), vec![obj(bolt)]);
    assert_eq!(o(&g, bolt).playable, Some((0, 5)));
}

#[test]
fn thor_deals_damage_equal_to_the_noncreature_spells_mana_value() {
    let mut g = game2();
    put(&mut g, 0, "Thor, God of Thunder");
    let div = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(div));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 37, "Divination's mana value is 3");
    // A creature spell doesn't trigger it.
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 37);
}

// ---- discards counted ----

#[test]
fn seasoned_cryomancer_taps_up_to_as_many_creatures_as_nonland_discards() {
    supported("Seasoned Cryomancer");
    // Two nonland cards discarded: two creatures tapped and stunned.
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let opt = hand(&mut g, 0, "Opt");
    let murder = hand(&mut g, 0, "Murder");
    let c = hand(&mut g, 0, "Seasoned Cryomancer");
    act(&mut g, Action::Cast(c));
    let mut targets = vec![bears, elves];
    run(&mut g, |g| {
        let l = g.legal_actions();
        for x in [opt, murder] {
            if l.contains(&Action::Discard(x)) {
                return Action::Discard(x);
            }
        }
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            if let Some(x) = targets.first().copied() {
                targets.remove(0);
                return Action::Target(obj(x));
            }
            return Action::No;
        }
        l[0]
    });
    assert_eq!(zone(&g, opt), Zone::Graveyard);
    assert!(o(&g, bears).tapped && o(&g, elves).tapped);
    // One nonland card and a land: only one creature.
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let elves = put(&mut g, 1, "Llanowar Elves");
    g.players[0].hand.clear();
    let opt = hand(&mut g, 0, "Opt");
    let c = hand(&mut g, 0, "Seasoned Cryomancer");
    act(&mut g, Action::Cast(c));
    let mut tried = false;
    let mut offered_second = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Discard(opt)) {
            return Action::Discard(opt);
        }
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            if !tried {
                tried = true;
                return Action::Target(obj(bears));
            }
            offered_second |= l.contains(&Action::Target(obj(elves)));
            return Action::No;
        }
        l[0]
    });
    assert!(o(&g, bears).tapped);
    assert!(!offered_second, "only one nonland card was discarded");
    assert!(!o(&g, elves).tapped);
    // Only lands discarded: no trigger.
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    g.players[0].hand.clear();
    let c = hand(&mut g, 0, "Seasoned Cryomancer");
    cast_at(&mut g, Action::Cast(c), vec![obj(bears)]);
    assert!(!o(&g, bears).tapped, "two Plains discarded");
}

#[test]
fn seasoned_cryomancer_exiles_itself_from_the_graveyard_to_draw_two() {
    let mut g = with_lands(2, &["Island", "Island", "Island", "Island", "Island"]);
    let c = graveyard(&mut g, 0, "Seasoned Cryomancer");
    let n = hand_len(&g, 0);
    assert!(can(&g, Action::Activate(c, 0)));
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Exile);
    assert_eq!(hand_len(&g, 0), n + 2);
}

// ---- granted triggers ----

#[test]
fn dreadmaws_ire_destroys_an_artifact_of_the_player_damaged() {
    supported("Dreadmaw's Ire");
    // Four seats: seat 0 attacks seat 2; seat 1's Sol Ring isn't "that player's".
    let mut g = game_with(4, 1);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ire = hand(&mut g, 0, "Dreadmaw's Ire");
    let ring1 = put(&mut g, 1, "Sol Ring");
    let ring2 = put(&mut g, 2, "Sol Ring");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::AttackPlayer(bears, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    cast_at(&mut g, Action::Cast(ire), vec![obj(bears)]);
    assert_eq!(g.power(bears), 4);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    let mut offered_ring1 = false;
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 300, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            Pending::ChooseTarget(_) => {
                offered_ring1 |= l.contains(&Action::Target(obj(ring1)));
                Action::Target(obj(ring2))
            }
            _ => l[0],
        };
        act(&mut g, a);
    }
    assert_eq!(life(&g)[2], 36);
    assert!(!offered_ring1, "only the damaged player's artifacts");
    assert_eq!(zone(&g, ring2), Zone::Graveyard);
    assert_eq!(zone(&g, ring1), Zone::Battlefield);
}

// ---- more lane pieces ----

#[test]
fn full_bore_adds_trample_and_haste_only_for_a_warped_creature() {
    supported("Full Bore");
    supported("Bygone Colossus");
    let mut g = game2();
    let colossus = hand(&mut g, 0, "Bygone Colossus");
    let bears = put(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, Action::CastAlternative(colossus), vec![]);
    assert_eq!(zone(&g, colossus), Zone::Battlefield);
    let fb = hand(&mut g, 0, "Full Bore");
    cast_at(&mut g, Action::Cast(fb), vec![obj(colossus)]);
    assert_eq!((g.power(colossus), g.toughness(colossus)), (12, 11));
    assert!(g.keywords(colossus).has(Keywords::TRAMPLE) && g.keywords(colossus).has(Keywords::HASTE));
    let fb = hand(&mut g, 0, "Full Bore");
    cast_at(&mut g, Action::Cast(fb), vec![obj(bears)]);
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 4));
    assert!(!g.keywords(bears).has(Keywords::TRAMPLE) && !g.keywords(bears).has(Keywords::HASTE));
}

#[test]
fn nighthowl_pursuer_checks_ferocious_as_it_attacks() {
    supported("Nighthowl Pursuer");
    let mut g = game2();
    let n = put(&mut g, 0, "Nighthowl Pursuer");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(n));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, first);
    assert_eq!(g.power(n), 1, "no creature with power 4");
    let mut g = game2();
    let n = put(&mut g, 0, "Nighthowl Pursuer");
    let big = put(&mut g, 0, "Bygone Colossus");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(n));
    act(&mut g, Action::FinishAttacks);
    let _ = big;
    run(&mut g, first);
    assert_eq!((g.power(n), g.toughness(n)), (3, 3));
}

#[test]
fn brightglass_gearhulk_finds_small_artifacts_creatures_and_enchantments() {
    supported("Brightglass Gearhulk");
    let mut g = game2();
    let elves = library_top(&mut g, 0, "Llanowar Elves");
    let ring = library_top(&mut g, 0, "Sol Ring");
    let bolt = library_top(&mut g, 0, "Lightning Bolt");
    let bears = library_top(&mut g, 0, "Grizzly Bears");
    let gh = hand(&mut g, 0, "Brightglass Gearhulk");
    act(&mut g, Action::Cast(gh));
    let mut seen_bolt = false;
    let mut seen_bears = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        seen_bolt |= l.contains(&Action::Pick(bolt));
        seen_bears |= l.contains(&Action::Pick(bears));
        for x in [elves, ring] {
            if l.contains(&Action::Pick(x)) {
                return Action::Pick(x);
            }
        }
        if l.contains(&Action::Yes) {
            return Action::Yes;
        }
        l[0]
    });
    assert!(!seen_bolt, "an instant isn't one");
    assert!(!seen_bears, "mana value 2");
    assert_eq!(zone(&g, elves), Zone::Hand);
    assert_eq!(zone(&g, ring), Zone::Hand);
}

#[test]
fn lightning_staggers_the_damaged_player_until_your_next_turn() {
    supported("Lightning, Army of One");
    // Four seats: Lightning hits seat 2; damage to seat 2 and its creatures doubles, not seat 1's.
    let mut g = game_with(4, 1);
    let l = put(&mut g, 0, "Lightning, Army of One");
    let theirs2 = put(&mut g, 2, "Llanowar Elves");
    let theirs1 = put(&mut g, 1, "Llanowar Elves");
    for _ in 0..3 {
        put(&mut g, 0, "Mountain");
    }
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::AttackPlayer(l, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[2], 37, "the first hit isn't doubled");
    assert_eq!(life(&g)[0], 43, "lifelink");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(bolt), vec![Target::Player(2)]);
    assert_eq!(life(&g)[2], 31, "doubled to 6");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(bolt), vec![Target::Player(1)]);
    assert_eq!(life(&g)[1], 37, "seat 1 isn't staggered");
    let _ = (theirs1, theirs2);
    // Seat 1's turn: still on. Seat 0's next turn: over.
    turn_of(&mut g, 4, 1);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::PassPriority);
    priority_to(&mut g, 0);
    cast_at(&mut g, Action::Cast(bolt), vec![Target::Player(2)]);
    assert_eq!(life(&g)[2], 25);
    turn_of(&mut g, 7, 0);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(bolt), vec![Target::Player(2)]);
    assert_eq!(life(&g)[2], 22, "ended as seat 0's next turn began");
}

#[test]
fn secret_identity_changes_creature_type_and_base_size_only() {
    supported("Secret Identity");
    let mut g = game2();
    let elves = put(&mut g, 0, "Llanowar Elves");
    let si = hand(&mut g, 0, "Secret Identity");
    act(&mut g, Action::CastModal(si, 1));
    run(&mut g, pick(vec![obj(elves)]));
    assert_eq!((g.power(elves), g.toughness(elves)), (3, 4));
    assert!(g.has_subtype(elves, "Hero") && !g.has_subtype(elves, "Elf") && !g.has_subtype(elves, "Druid"));
    assert!(g.keywords(elves).has(Keywords::FLYING) && g.keywords(elves).has(Keywords::VIGILANCE));
    assert!(g.colors_of(elves)[4], "still green");
    let si = hand(&mut g, 0, "Secret Identity");
    act(&mut g, Action::CastModal(si, 0));
    run(&mut g, pick(vec![obj(elves)]));
    assert_eq!(
        (g.power(elves), g.toughness(elves)),
        (1, 1),
        "the later base size"
    );
    assert!(g.has_subtype(elves, "Citizen") && !g.has_subtype(elves, "Hero"));
    assert!(g.keywords(elves).has(Keywords::HEXPROOF));
    turn_of(&mut g, 4, 1);
    assert!(g.has_subtype(elves, "Elf") && !g.has_subtype(elves, "Citizen"));
    assert_eq!(g.power(elves), 1);
}

#[test]
fn solitary_cell_exiles_a_small_permanent_and_loots_legendary_cards() {
    supported("Solitary Cell");
    let mut g = game2();
    let elves = put(&mut g, 1, "Llanowar Elves");
    let cell = hand(&mut g, 0, "Solitary Cell");
    cast_at(&mut g, Action::Cast(cell), vec![obj(elves)]);
    assert_eq!(zone(&g, elves), Zone::Exile);
    g.objects[cell.0 as usize].since_turn = 0;
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let legend = hand(&mut g, 0, "Lightning, Army of One");
    assert!(!can(&g, Action::ActivateWith(cell, 0, bears)), "not legendary");
    assert!(can(&g, Action::ActivateWith(cell, 0, legend)));
    let n = hand_len(&g, 0);
    act(&mut g, Action::ActivateWith(cell, 0, legend));
    settle(&mut g);
    assert_eq!(zone(&g, legend), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n);
    assert!(o(&g, cell).tapped);
}

#[test]
fn hemosymbic_mite_pumps_by_its_power_even_once_gone() {
    supported("Hemosymbic Mite");
    let mut g = game2();
    let mite = put(&mut g, 0, "Hemosymbic Mite");
    g.objects[mite.0 as usize].counters = 2; // a 3/3
    let bears = put(&mut g, 0, "Grizzly Bears");
    let murder = hand(&mut g, 0, "Murder");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(mite));
    act(&mut g, Action::FinishAttacks);
    let mut guard = 0;
    while g.items.is_empty() || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        let a = if matches!(g.pending, Pending::ChooseTarget(_)) {
            Action::Target(obj(bears))
        } else {
            first(&g)
        };
        act(&mut g, a);
    }
    // In response, the Mite dies: X is its last power, 3.
    act(&mut g, Action::Cast(murder));
    run(&mut g, pick(vec![obj(mite)]));
    assert_eq!(zone(&g, mite), Zone::Graveyard);
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 5));
}

#[test]
fn lost_in_the_maze_taps_x_and_stuns_only_the_others() {
    supported("Lost in the Maze");
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 1, "Llanowar Elves");
    let b = put(&mut g, 1, "Serra Angel");
    let maze = hand(&mut g, 0, "Lost in the Maze");
    if !can(&g, Action::CastX(maze, 2)) {
        act(&mut g, Action::Cast(maze));
    }
    act(&mut g, Action::CastX(maze, 2));
    let mut want = vec![mine, a];
    run(&mut g, |g| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!l.contains(&Action::No) || want.is_empty(), "exactly X");
            if let Some(x) = want.first().copied() {
                want.remove(0);
                return Action::Target(obj(x));
            }
        }
        l[0]
    });
    assert!(o(&g, mine).tapped && o(&g, a).tapped && !o(&g, b).tapped);
    assert_eq!((o(&g, mine).stun, o(&g, a).stun), (0, 1), "yours isn't stunned");
    assert!(g.keywords(mine).has(Keywords::HEXPROOF), "tapped and yours");
    assert!(!g.keywords(a).has(Keywords::HEXPROOF));
}

#[test]
fn scarlet_spider_web_slings_and_enters_with_the_returned_creatures_mana_value() {
    supported("Scarlet Spider, Ben Reilly");
    let mut g = with_lands(2, &["Mountain", "Forest"]);
    let angel = put(&mut g, 0, "Serra Angel");
    g.objects[angel.0 as usize].tapped = true;
    let spider = hand(&mut g, 0, "Scarlet Spider, Ben Reilly");
    assert!(!can(&g, Action::Cast(spider)), "{{1}}{{R}}{{G}} with two lands");
    act(&mut g, Action::CastWith(spider, angel));
    settle(&mut g);
    assert_eq!(zone(&g, angel), Zone::Hand);
    assert_eq!(o(&g, spider).counters, 5, "Serra Angel's mana value");
    // Cast normally: no counters.
    let mut g = game2();
    let spider = hand(&mut g, 0, "Scarlet Spider, Ben Reilly");
    cast_at(&mut g, Action::Cast(spider), vec![]);
    assert_eq!(o(&g, spider).counters, 0);
}

#[test]
fn sunfire_torch_is_sacrificed_for_the_equipped_creature_to_deal_two() {
    supported("Sunfire Torch");
    for yes in [true, false] {
        let mut g = game2();
        let bears = put(&mut g, 0, "Grizzly Bears");
        let torch = put(&mut g, 0, "Sunfire Torch");
        act(&mut g, Action::Activate(torch, 0));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(g.power(bears), 3);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
        act(&mut g, Action::Attack(bears));
        act(&mut g, Action::FinishAttacks);
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(Target::Player(1))) {
                return Action::Target(Target::Player(1));
            }
            if l.contains(&Action::Yes) {
                return if yes { Action::Yes } else { Action::No };
            }
            l[0]
        });
        let want = if yes { 38 } else { 40 };
        assert_eq!(life(&g)[1], want, "before combat damage");
        assert_eq!(zone(&g, torch) == Zone::Graveyard, yes);
    }
}

/// Seat 0 attacks seat 1 with `a`; seat 1 blocks it with `blockers`; combat ends.
fn attack_into_blocks(g: &mut Game, a: ObjId, blockers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(g, Action::Attack(a));
    act(g, Action::FinishAttacks);
    advance(g, |g| matches!(g.pending, Pending::DeclareBlockers(1)));
    for &b in blockers {
        act(
            g,
            Action::Block {
                blocker: b,
                attacker: a,
            },
        );
    }
    act(g, Action::FinishBlocks);
    advance(g, |g| g.step == Step::Main2);
}

#[test]
fn wolverine_combat_damage_is_dealt_at_once_so_none_of_it_is_healed() {
    // Two 3/3s: 6 damage in one event kills a 3/5.
    let mut g = game2();
    let w = put(&mut g, 0, "Wolverine, Fierce Fighter");
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[a.0 as usize].counters = 1;
    g.objects[b.0 as usize].counters = 1;
    attack_into_blocks(&mut g, w, &[a, b]);
    assert_eq!(zone(&g, w), Zone::Graveyard, "6 damage at once");
    // A 1/1 deathtouch and a 2/2: the deathtouch damage isn't healed by the simultaneous 2.
    let mut g = game2();
    let w = put(&mut g, 0, "Wolverine, Fierce Fighter");
    let rats = put(&mut g, 1, "Typhoid Rats");
    let bears = put(&mut g, 1, "Grizzly Bears");
    attack_into_blocks(&mut g, w, &[rats, bears]);
    assert_eq!(zone(&g, w), Zone::Graveyard, "deathtouch");
    // Damage from before combat is still healed by the combat damage.
    let mut g = game2();
    let w = put(&mut g, 0, "Wolverine, Fierce Fighter");
    g.objects[w.0 as usize].damage = 4;
    let bears = put(&mut g, 1, "Grizzly Bears");
    attack_into_blocks(&mut g, w, &[bears]);
    assert_eq!(zone(&g, w), Zone::Battlefield);
    assert_eq!(o(&g, w).damage, 2);
}

#[test]
fn lightning_remembers_that_player_after_leaving_combat() {
    // Four seats: Lightning hits seat 2 and dies before the trigger resolves.
    let mut g = game_with(4, 1);
    let l = put(&mut g, 0, "Lightning, Army of One");
    for _ in 0..3 {
        put(&mut g, 0, "Swamp");
        put(&mut g, 0, "Mountain");
    }
    let murder = hand(&mut g, 0, "Murder");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::AttackPlayer(l, 2));
    act(&mut g, Action::FinishAttacks);
    let mut guard = 0;
    while !(g.items.iter().any(|i| i.source == l) && g.pending == Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(life(&g)[2], 37);
    let t = g.items.iter().find(|i| i.source == l).unwrap();
    assert_eq!(t.about, Some(2), "that player, recorded as it triggered");
    act(&mut g, Action::Cast(murder));
    run(&mut g, pick(vec![obj(l)]));
    assert_eq!(zone(&g, l), Zone::Graveyard);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    advance(&mut g, |g| g.step == Step::Main2);
    cast_at(&mut g, Action::Cast(bolt), vec![Target::Player(2)]);
    assert_eq!(life(&g)[2], 31, "seat 2 is still staggered");
}

#[test]
fn sunfire_torch_damage_uses_the_creatures_last_known_information() {
    let mut g = game2();
    for _ in 0..3 {
        put(&mut g, 0, "Swamp");
    }
    let bears = put(&mut g, 0, "Grizzly Bears");
    let torch = put(&mut g, 0, "Sunfire Torch");
    let collar = put(&mut g, 0, "Basilisk Collar");
    act(&mut g, Action::Activate(torch, 0));
    run(&mut g, pick(vec![obj(bears)]));
    act(&mut g, Action::Activate(collar, 0));
    run(&mut g, pick(vec![obj(bears)]));
    let murder = hand(&mut g, 0, "Murder");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    // Sacrifice the Torch; the reflexive trigger targets seat 1; then the Bears die in response.
    let mut guard = 0;
    while !(g.items.iter().any(|i| i.extra == Some(bears)) && g.pending == Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let a = if l.contains(&Action::Target(Target::Player(1))) {
            Action::Target(Target::Player(1))
        } else if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        };
        act(&mut g, a);
    }
    act(&mut g, Action::Cast(murder));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(life(&g)[1], 38, "it still deals the 2");
    assert_eq!(life(&g)[0], 42, "with the lifelink it had from the Collar");
}

#[test]
fn every_lane_w5_stdm2_card_is_supported() {
    for name in bolt_cards::scripts::W5_STDM2_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Deadly Cover-Up: [needs:cost][needs:other] collect evidence; search graveyard, hand and library for the same name.
    // Jace's Machinations: [needs:other] loyalty abilities at instant speed.
    // Storm, Windrider: [needs:other] fliers can't attack you or block; a trigger on what a spell targets.
    // Uldaros Theorix: [needs:copy] cast copies of exiled cards within a total mana value.
    // Pinnacle Starcage: [needs:other] mass exile until it leaves, then those cards to graveyards for Robots.
    // Q, Stacking the Deck: [needs:copy] a granted copy ability on an exiled card.
    // Hydro-Man, Fluid Felon: [needs:other] becomes a land with a mana ability until your next turn.
    // The Legend of Roku // Avatar Roku: [needs:multiplayer] ExileTopToPlayAll's window closes early with 3+ players.
    // Abhorrent Oculus: [needs:cost][needs:other] exile six graveyard cards as a cost; manifest dread each opponent's upkeep.
    // Zack Fair: [needs:other] move all its counters and an Equipment to the target as it's sacrificed.
    // Vren, the Relentless: [needs:count][needs:token=1/1 black Rat creature token with "This token gets +1/+1 for each other Rat you control"].
    // Thorin, Mountain-king: [needs:choice] attach any number of target Equipment.
    // Chandra, Chill of Compliance: [needs:branch] conditional surveil to hand.
    // Garruk, Veiled Butcher: [needs:branch][needs:count][needs:multiplayer] sacrifice-gated token; per-opponent discard count.
    // Chandra, Spark Hunter: [needs:branch][needs:other][needs:token=3/2 colorless Vehicle artifact with crew 1].
    // North Wind Avatar: [needs:other] cards from outside the game.
    // Carnage, Crimson Chaos: [needs:other] lasting granted must-attack and sacrifice-on-damage on the returned creature.
    // The Last Ronin's Technique: [needs:token=1/1 W Ninja Turtle Spirit creature][needs:branch].
    // Oblivious Bookworm: [needs:branch] no record of a permanent entering face down or being turned face up this turn.
    // Elektra, Daughter of the Hand: [needs:cost] sneak for creatures (enters tapped and attacking).
    // Sanctum Lurker: [needs:other] planeswalkers not dying at 0 loyalty; empower.
    // Syr Vondam, Sunstar Exemplar: [needs:other] "dies or is put into exile" triggers.
    // Dr. Joseph M'Benga: [needs:counters] doubling every kind of counter put on your creatures.
    // Town Greeter: [needs:choice][needs:branch] take a land from the milled cards; 2 life for a Town.
    // Chandra, Torch of Defiance: [needs:zone-cast] "you may cast that card. If you don't" during resolution.
    // Cecil, Dark Knight // Cecil, Redeemed Paladin: [needs:branch] half your starting life; transform on that much life lost.
    // Anzrag's Rampage: [needs:count][needs:zone-cast] artifacts to graveyards this turn; an exiled creature onto the battlefield.
    // Dark Leo & Shredder: [needs:other][needs:token=1/1 B Ninja] sneak on a permanent.
    // Zhao, the Moon Slayer: [needs:counters] a counter-gated Blood Moon.
    // Captain Jean-Luc Picard: [needs:other] search a Spacecraft onto the battlefield with seven charge counters.
    // Simulacrum Synthesizer: [needs:other] a triggering slot checked only as it triggers.
    // Mosswood Dreadknight // Dread Whispers: [needs:zone-cast] cast from the graveyard as an Adventure.
    // Ajani Unrelenting: [needs:other] "whenever you activate a loyalty ability".
    // Fireglass Mentor: [needs:other] "your second main phase" (once a turn, not each postcombat main); play it this turn only.
    // Laughing Jasper Flint: [needs:count][needs:zone-cast] exile X of an opponent's cards and play them.
    // Dredger's Insight: [needs:other] "cards leave your graveyard" on any turn.
    // Scout for Survivors: [needs:counters] up to three targets with a total mana value cap.
    // The Enigma Jewel // Locus of Enlightenment: [needs:cost] craft; mana only for activated abilities.
    // Roaring Furnace // Steaming Sauna: [needs:other] no maximum hand size and an end-step draw.
    // The Legend of Kuruk // Avatar Kuruk: [needs:cost][needs:token=1/1 colorless Spirit with "This token can't block or be blocked by non-Spirit creatures."].
    // Bristlebud Farmer: [needs:branch] sacrifice a Food, mill three, return a permanent card.
    // U.S.S. Enterprise-D, Galaxy-Class: [needs:counters] charge counters put on it the first time each turn.
    // Ajani, Outland Chaperone: [needs:count] top X cards, X your life total.
    // Aang's Iceberg: [needs:cost] waterbend as an activation cost.
    // Weapons Manufacturing: [needs:token=colorless artifact named Munitions, "When this token leaves the battlefield, it deals 2 damage to any target."].
    // Nexus of Becoming: [needs:copy] a token copy of a card in hand as a 3/3 Golem artifact.
    // Sorceress's Schemes: [needs:other] an exile-zone target.
    // Adagia, Windswept Bastion: [needs:copy] a token copy "except it's legendary".
    // Nog, Ambitious Cadet: [needs:other] level-up type changes with gained abilities.
    // Aang, Swift Savior // Aang and La, Ocean's Fury: [needs:cost] waterbend activation cost; airbend on a creature or spell.
    // Proft, Sinister Mastermind: [needs:cost] "can't cast unless seven or more cards in your graveyard" must hold on every cast path.
}

/// Only this lane's cards use core lane stdm2's pieces (`Effect::LaneW5cStdm2`,
/// `StaticCondition::W5cStdm2`, `W5cStdm2Ext`).
#[test]
fn only_lane_w5_stdm2_cards_use_the_stdm2_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_STDM2_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_stdm2 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.mana_ext.w3c_d,
                    f.omen
                );
                s.contains("LaneW5cStdm2")
                    || s.contains("W5cStdm2(")
                    || s.contains("w5c_stdm2: AbilityIsTriggered")
                    || s.contains("w5c_stdm2: EquipmentInstantOrSorcery")
                    || s.contains("W5cStdm2AnyOf")
                    || s.contains("w5csm2_discard_legendary: true")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane stdm2's pieces",
                d.name
            );
        }
    }
}
