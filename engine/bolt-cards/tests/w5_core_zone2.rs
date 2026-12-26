//! Push 5 core, round 2, lane zone2: the top-of-library permissions, the graveyard permissions,
//! exiled cards playable while something holds, exile until a nonland card and suspend from other
//! zones (bolt-core game/w5c_zone2.rs), each on a made-up card that opts in. The real cards are in
//! tests/w5_zone2.rs. Helpers copied from tests/w5_post1.rs and tests/w5_core_cond.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Filter, Trigger, When};
use bolt_core::game::w3c_e::{W3cECards, W3cEPlay, W3cEUntil, W3cEWay};
use bolt_core::game::MAX_SEATS;
use bolt_core::{Ability, Activated, ManaCost, W5cZ2Bound, W5cZ2Hold, W5cZ2Top, W5cZone2Effect};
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

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

/// Answers targets with the first offered of `want` (else yes, else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_)
                | Pending::Decide(_)
                | Pending::Divide(_)
                | Pending::FreeCast(_)
                | Pending::RemoveCounters(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_)
            | Pending::Decide(_)
            | Pending::Divide(_)
            | Pending::FreeCast(_)
            | Pending::RemoveCounters(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn settle(g: &mut Game) {
    run(g, first);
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
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Passes to the declare-attackers step of this turn (or its second main phase, when nothing can
/// attack and the step offers no declaration).
fn to_attacks(g: &mut Game) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
}

/// Whether `a` may attack now (at declare attackers).
fn may_attack(g: &Game, a: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|x| matches!(*x, Action::Attack(c) | Action::AttackPlayer(c, _) if c == a))
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat damage, answering with `f`.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    to_attacks(g);
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if legal(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2);
}

/// Casts `card` from hand, answering with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Player 0 casts Lightning Bolt at `t` and resolves it.
fn bolt(g: &mut Game, t: Target) {
    let b = hand(g, 0, "Lightning Bolt");
    cast_with(g, b, pick(vec![t]));
}

/// Picks a card when asked to (a search), else the first legal action.
fn pick_card(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(_)))
        .unwrap_or(l[0])
}

fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn offers(g: &Game, c: ObjId) -> bool {
    g.legal_actions().iter().any(|a| {
        matches!(*a,
            Action::Cast(x) | Action::CastKicked(x) | Action::CastWith(x, _) | Action::CastModal(x, _)
            | Action::CastX(x, _) | Action::CastAlternative(x) | Action::CastFromGraveyard(x)
            | Action::CastFromGraveyardAs(x, _) | Action::PlayLand(x) | Action::CastFlashback(x) | Action::CastWith(x, _) | Action::CastOmen(x) if x == c)
    })
}

fn obj(g: &Game, x: ObjId) -> &bolt_core::game::Object {
    &g.objects[x.0 as usize]
}

/// Adds a made-up card to the game's definitions; its index.
fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

/// A made-up 1/1 for `{0}` with this lane's text set by `f`.
fn tester(g: &mut Game, p: usize, f: impl FnOnce(&mut CardDef)) -> ObjId {
    let mut d = CardDef::creature("Test Zone Two", "{0}", 1, 1, Keywords::NONE);
    f(&mut d);
    let def = made_up(g, d);
    put_def(g, p, def)
}

/// "{0}: [effect]" on a made-up creature.
fn with_ability(d: &mut CardDef, targets: Vec<Filter>, e: W5cZone2Effect) {
    d.activated.push(Activated {
        ability: Ability::new(targets, vec![Effect::LaneW5cZone2(e)]),
        ..Activated::default()
    });
}

// ---- gating ----

#[test]
fn the_lane_stays_off_without_its_cards() {
    let mut g = game_with(2, 1);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bolt_card = on_top(&mut g, 0, "Lightning Bolt");
    assert!(!g.w5cz2.on);
    assert!(!offers(&g, bolt_card));
    bolt(&mut g, Target::Object(bears));
    assert!(!g.w5cz2.on);
    // A card with the lane's text turns it on.
    tester(&mut g, 0, |d| {
        d.lp_pb.w5c_zone2.graveyard_cast_if_gained_life = true
    });
    assert!(g.w5cz2.on);
}

// ---- the top of your library ----

#[test]
fn a_top_permission_offers_only_its_cards() {
    let mut g = game_with(2, 1);
    tester(&mut g, 0, |d| {
        d.lp_pb.w5c_zone2.top = Some(W5cZ2Top {
            lands: true,
            cards: W3cECards::Instant,
            if_attacked: false,
        })
    });
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    assert!(!offers(&g, bears));
    let b = on_top(&mut g, 0, "Lightning Bolt");
    assert!(offers(&g, b));
    let theirs = on_top(&mut g, 1, "Lightning Bolt");
    assert!(!offers(&g, theirs), "your library only");
    let plains = on_top(&mut g, 0, "Plains");
    assert!(legal(&g, Action::PlayLand(plains)));
}

#[test]
fn an_if_attacked_top_permission_waits_for_this_permanent_to_attack() {
    let mut g = game_with(2, 1);
    let t = tester(&mut g, 0, |d| {
        d.lp_pb.w5c_zone2.top = Some(W5cZ2Top {
            lands: false,
            cards: W3cECards::Any,
            if_attacked: true,
        })
    });
    let other = put(&mut g, 0, "Grizzly Bears");
    let div = on_top(&mut g, 0, "Divination");
    assert!(!offers(&g, div));
    attack_seat(&mut g, &[other], 1);
    assert!(!offers(&g, div), "another creature attacked");
    let mut g = game_with(2, 1);
    let t2 = tester(&mut g, 0, |d| {
        d.lp_pb.w5c_zone2.top = Some(W5cZ2Top {
            lands: false,
            cards: W3cECards::Any,
            if_attacked: true,
        })
    });
    let div = on_top(&mut g, 0, "Divination");
    attack_seat(&mut g, &[t2], 1);
    assert!(offers(&g, div));
    let _ = t;
}

#[test]
fn the_top_counter_is_for_creatures_cast_from_the_top_only() {
    let mut g = game_with(2, 2);
    tester(&mut g, 0, |d| {
        d.lp_pb.w5c_zone2.top = Some(W5cZ2Top {
            lands: false,
            cards: W3cECards::Creature,
            if_attacked: false,
        });
        d.lp_pb.w5c_zone2.top_creature_counter = true;
    });
    let a = on_top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(a));
    settle(&mut g);
    assert_eq!(obj(&g, a).counters, 1);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(obj(&g, b).counters, 0, "from hand");
}

// ---- your graveyard ----

#[test]
fn a_graveyard_cast_after_life_gain_is_its_owners() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Zone Two Grave", "{1}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_zone2.graveyard_cast_if_gained_life = true;
    let def = made_up(&mut g, d);
    let mine = g.add_card(0, def, Zone::Graveyard);
    let theirs = g.add_card(1, def, Zone::Graveyard);
    assert!(!offers(&g, mine));
    g.life_gained_this_turn[0] = 2;
    assert!(offers(&g, mine));
    assert!(!offers(&g, theirs));
}

#[test]
fn granted_retrace_covers_its_subtypes_only() {
    let mut g = game_with(2, 1);
    let t = tester(&mut g, 0, |d| d.lp_pb.w5c_zone2.retrace_subtypes = &["Bear"]);
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let elves = graveyard(&mut g, 0, "Llanowar Elves");
    hand(&mut g, 0, "Plains");
    assert!(offers(&g, bears));
    assert!(!offers(&g, elves));
    // Its abilities lost: no retrace.
    bolt(&mut g, Target::Object(t));
    assert!(!offers(&g, bears));
}

#[test]
fn a_finality_way_marks_only_the_spells_it_casts() {
    let mut g = game_with(2, 1);
    tester(&mut g, 0, |d| {
        d.zones.w3c_e.ways = vec![W3cEWay {
            cards: W3cECards::Creature,
            life: 1,
            ..W3cEWay::NONE
        }];
        d.lp_pb.w5c_zone2.finality_way = true;
    });
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, _) if x == bears))
        .expect("the way");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert!(obj(&g, bears).finality);
    assert_eq!(g.players[0].life, 39);
    put(&mut g, 0, "Forest");
    let elves = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, elves, first);
    assert!(!obj(&g, elves).finality, "from hand");
}

// ---- exiled cards playable while something holds ----

#[test]
fn control_source_ends_for_good_when_control_changes() {
    let mut g = game_with(2, 2);
    let t = tester(&mut g, 0, |d| {
        with_ability(d, vec![], W5cZone2Effect::ExileTopHeld(W5cZ2Hold::ControlSource))
    });
    let div = on_top(&mut g, 0, "Divination");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(zone(&g, div), Zone::Exile);
    assert!(offers(&g, div));
    g.objects[t.0 as usize].controller = 1;
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
    assert!(!offers(&g, div));
    g.objects[t.0 as usize].controller = 0;
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
    assert!(!offers(&g, div), "the duration is over");
}

#[test]
fn if_you_control_a_subtype_is_checked_as_offered() {
    let mut g = game_with(2, 2);
    let t = tester(&mut g, 0, |d| {
        with_ability(
            d,
            vec![],
            W5cZone2Effect::ExileTopHeld(W5cZ2Hold::IfYouControlSubtype("Bear")),
        )
    });
    let div = on_top(&mut g, 0, "Divination");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert!(!offers(&g, div), "no Bear");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(offers(&g, div));
    bolt(&mut g, Target::Object(bears));
    assert!(!offers(&g, div));
}

#[test]
fn until_another_ends_the_earlier_card_from_the_same_source_only() {
    let mut g = game_with(2, 2);
    let hold = W5cZone2Effect::ExileTopHeld(W5cZ2Hold::UntilAnotherWithSource);
    let a = tester(&mut g, 0, |d| with_ability(d, vec![], hold));
    let b = tester(&mut g, 0, |d| with_ability(d, vec![], hold));
    let div = on_top(&mut g, 0, "Divination");
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    let opt = on_top(&mut g, 0, "Opt");
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert!(offers(&g, div) && offers(&g, opt), "different sources");
    let shock = on_top(&mut g, 0, "Shock");
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert!(!offers(&g, div) && offers(&g, opt) && offers(&g, shock));
}

// ---- exile until a nonland card ----

#[test]
fn a_bound_below_zero_sends_the_card_to_hand() {
    let mut g = game_with(2, 0);
    let t = tester(&mut g, 0, |d| {
        with_ability(
            d,
            vec![],
            W5cZone2Effect::ExileUntilNonlandFreeIf(W5cZ2Bound::LessThanYourSubtype("Forest")),
        )
    });
    let opt = on_top(&mut g, 0, "Opt");
    let plains = on_top(&mut g, 0, "Plains");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!((zone(&g, opt), zone(&g, plains)), (Zone::Hand, Zone::Exile));
}

#[test]
fn exile_until_nonland_play_gives_lane_e_permission() {
    let mut g = game_with(2, 1);
    let play = W3cEPlay::cast(W3cEUntil::EndOfTurn);
    let t = tester(&mut g, 0, |d| {
        with_ability(d, vec![], W5cZone2Effect::ExileFromTopUntilNonlandPlay(play))
    });
    let opt = on_top(&mut g, 0, "Opt");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert!(offers(&g, opt));
}

// ---- suspend ----

#[test]
fn a_suspended_graveyard_card_is_cast_free_by_its_owner() {
    let mut g = game_with(2, 1);
    let card = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        graveyard: Some(false),
        ..Filter::ANY
    };
    let t = tester(&mut g, 0, |d| {
        with_ability(d, vec![card], W5cZone2Effect::SuspendSlot { slot: 0, n: 1 })
    });
    let bears = graveyard(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!((zone(&g, bears), obj(&g, bears).time_counters), (Zone::Exile, 1));
    // Seat 1's upkeep: the last counter comes off, and seat 1 may cast it free.
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(1)));
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(g.objects[bears.0 as usize].controller, 1);
}

#[test]
fn opponents_exile_until_the_total_mana_value() {
    let mut g = game_with(3, 1);
    let t = tester(&mut g, 0, |d| {
        with_ability(d, vec![], W5cZone2Effect::OpponentsExileFromTopUntilTotalMv(3))
    });
    let shock = on_top(&mut g, 1, "Shock");
    let bears = on_top(&mut g, 1, "Grizzly Bears");
    let div = on_top(&mut g, 2, "Divination");
    let mine = on_top(&mut g, 0, "Opt");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(
        (zone(&g, shock), zone(&g, bears), zone(&g, div)),
        (Zone::Exile, Zone::Exile, Zone::Exile)
    );
    assert_eq!(zone(&g, mine), Zone::Library);
    assert!(offers(&g, shock), "cast free this turn");
}
