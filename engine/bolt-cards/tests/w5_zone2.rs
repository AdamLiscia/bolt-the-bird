//! Cards push 5, round 2, lane zone2: the cards core lane zone2's pieces unlock
//! (src/scripts/w5_zone2.rs). Helpers copied from tests/w5_post1.rs; tests/w5_core_zone2.rs plays the
//! pieces on made-up cards.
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

/// A card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Whether some legal action plays or casts `c`.
fn offers(g: &Game, c: ObjId) -> bool {
    g.legal_actions().iter().any(|a| {
        matches!(*a,
            Action::Cast(x) | Action::CastKicked(x) | Action::CastWith(x, _) | Action::CastModal(x, _)
            | Action::CastX(x, _) | Action::CastAlternative(x) | Action::CastFromGraveyard(x)
            | Action::CastFromGraveyardAs(x, _) | Action::PlayLand(x) | Action::CastFlashback(x) | Action::CastWith(x, _) | Action::CastOmen(x) if x == c)
    })
}

/// The first legal action that plays or casts `c`.
fn offer(g: &Game, c: ObjId) -> Action {
    g.legal_actions()
        .into_iter()
        .find(|a| {
            matches!(*a,
                Action::Cast(x) | Action::CastAlternative(x) | Action::CastFromGraveyard(x)
                | Action::CastFromGraveyardAs(x, _) | Action::PlayLand(x) | Action::CastFlashback(x) | Action::CastWith(x, _) if x == c)
        })
        .unwrap_or_else(|| panic!("no way to play {c:?}: {:?}", g.legal_actions()))
}

fn obj(g: &Game, x: ObjId) -> &bolt_core::game::Object {
    &g.objects[x.0 as usize]
}

/// Untapped lands `p` controls.
fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && !g.objects[x.0 as usize].tapped)
        .count()
}

/// Passes to the next free-cast window (answering anything else with `f`).
fn to_free_cast(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::FreeCast(_)));
}

/// Seat 0 attacks seat `q` with `attackers`, answering targets and decisions with `f`, through
/// combat to its second main phase.
fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    to_attacks(g);
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if legal(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

// ---- suspend from other zones ----

#[test]
fn sinister_concierge_suspends_itself_and_a_creature() {
    supported("Sinister Concierge");
    let mut g = game_with(4, 1);
    let c = put(&mut g, 0, "Sinister Concierge");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, pick(vec![Target::Object(c), Target::Object(bears)]));
    assert_eq!((zone(&g, c), obj(&g, c).time_counters), (Zone::Exile, 3));
    assert_eq!((zone(&g, bears), obj(&g, bears).time_counters), (Zone::Exile, 3));
    // Seat 2 owns the Bears: its upkeep removes a counter.
    turn_of(&mut g, 5, 2);
    assert_eq!(obj(&g, bears).time_counters, 2);
    assert_eq!(obj(&g, c).time_counters, 3);
}

#[test]
fn sinister_concierge_may_decline() {
    let mut g = game_with(2, 1);
    let c = put(&mut g, 0, "Sinister Concierge");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, b, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::No) {
            Action::No
        } else {
            pick(vec![Target::Object(c), Target::Object(bears)])(g)
        }
    });
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
}

#[test]
fn doom_time_platform_suspends_a_graveyard_card_on_attack() {
    supported("Doom's Time Platform");
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Doom's Time Platform");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let div = graveyard(&mut g, 0, "Divination");
    attack_with(&mut g, &[bears], 1, pick(vec![Target::Object(div)]));
    assert_eq!((zone(&g, div), obj(&g, div).time_counters), (Zone::Exile, 2));
}

#[test]
fn kang_prime_suspends_the_first_nonland_card() {
    supported("Kang Prime");
    let mut g = game_with(2, 2);
    let div = on_top(&mut g, 0, "Divination");
    let plains = on_top(&mut g, 0, "Plains");
    let k = hand(&mut g, 0, "Kang Prime");
    cast_with(&mut g, k, first);
    assert_eq!((zone(&g, div), obj(&g, div).time_counters), (Zone::Exile, 2));
    assert_eq!(
        (zone(&g, plains), obj(&g, plains).time_counters),
        (Zone::Exile, 0)
    );
    // Its upkeep: one counter off; the next, cast free.
    turn_of(&mut g, 5, 0);
    assert_eq!(obj(&g, div).time_counters, 1);
}

// ---- exiled cards to play ----

#[test]
fn mezzio_mugger_exiles_each_top_card_playable_with_any_color() {
    supported("Mezzio Mugger");
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Island");
    let m = put(&mut g, 0, "Mezzio Mugger");
    let mine = on_top(&mut g, 0, "Lightning Bolt");
    let theirs = on_top(&mut g, 1, "Shock");
    attack_with(&mut g, &[m], 1, first);
    assert_eq!((zone(&g, mine), zone(&g, theirs)), (Zone::Exile, Zone::Exile));
    assert!(offers(&g, theirs), "Shock with an Island's mana");
    assert!(offers(&g, mine));
    turn_of(&mut g, 4, 1);
    turn_of(&mut g, 5, 0);
    assert!(!offers(&g, theirs), "this turn only");
}

#[test]
fn extract_power_plays_each_top_card_free() {
    supported("Extract Power");
    let mut g = game_with(2, 0);
    for _ in 0..6 {
        put(&mut g, 0, "Island");
    }
    let bolt_card = on_top(&mut g, 0, "Lightning Bolt");
    let bears = on_top(&mut g, 1, "Grizzly Bears");
    let e = hand(&mut g, 0, "Extract Power");
    cast_with(&mut g, e, first);
    assert_eq!(untapped_lands(&g, 0), 0);
    assert!(offers(&g, bears) && offers(&g, bolt_card));
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(g.objects[bears.0 as usize].controller, 0);
}

#[test]
fn dream_thief_bandana_exiles_the_damaged_players_top_card() {
    supported("Dream-Thief's Bandana");
    let mut g = game_with(4, 1);
    let b = put(&mut g, 0, "Dream-Thief's Bandana");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    let shock = on_top(&mut g, 2, "Shock");
    let libs: Vec<usize> = (0..4).map(|p| library(&g, p)).collect();
    attack_with(&mut g, &[bears], 2, first);
    assert_eq!(zone(&g, shock), Zone::Exile);
    assert_eq!(library(&g, 2), libs[2] - 1);
    assert_eq!((library(&g, 1), library(&g, 3)), (libs[1], libs[3]));
    assert!(offers(&g, shock));
}

#[test]
fn raphael_plays_one_card_exiled_with_it_when_it_attacks() {
    supported("Raphael, Most Attitude");
    let mut g = game_with(2, 2);
    let r = put(&mut g, 0, "Raphael, Most Attitude");
    let shock = on_top(&mut g, 0, "Shock");
    let b1 = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b1, yes_or_first);
    let opt = on_top(&mut g, 0, "Opt");
    let b2 = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b2, yes_or_first);
    assert_eq!((zone(&g, shock), zone(&g, opt)), (Zone::Exile, Zone::Exile));
    assert!(!offers(&g, shock), "not before it attacks");
    attack_with(&mut g, &[r], 1, first);
    assert!(offers(&g, shock) && offers(&g, opt));
    act(&mut g, Action::Cast(opt));
    settle(&mut g);
    assert!(!offers(&g, shock), "a card: one");
}

#[test]
fn lightning_plays_the_card_while_you_control_it() {
    supported("Lightning, Security Sergeant");
    let mut g = game_with(2, 2);
    let l = put(&mut g, 0, "Lightning, Security Sergeant");
    let div = on_top(&mut g, 0, "Divination");
    attack_with(&mut g, &[l], 1, first);
    assert_eq!(zone(&g, div), Zone::Exile);
    assert!(offers(&g, div));
    // Another player gains control of it: the permission ends (for good).
    g.objects[l.0 as usize].controller = 1;
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
    assert!(!offers(&g, div), "no longer yours");
    g.objects[l.0 as usize].controller = 0;
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
    assert!(!offers(&g, div), "the duration is over");
}

#[test]
fn possibility_technician_plays_the_card_while_you_control_a_kavu() {
    supported("Possibility Technician");
    let mut g = game_with(2, 2);
    let div = on_top(&mut g, 0, "Divination");
    let t = hand(&mut g, 0, "Possibility Technician");
    cast_with(&mut g, t, first);
    assert_eq!(zone(&g, div), Zone::Exile);
    assert!(offers(&g, div));
    bolt(&mut g, Target::Object(t));
    assert!(!offers(&g, div), "no Kavu");
    put(&mut g, 0, "Possibility Technician");
    assert!(offers(&g, div), "a Kavu again");
}

#[test]
fn superior_foes_plays_the_card_until_another_is_exiled_with_it() {
    supported("Superior Foes of Spider-Man");
    let mut g = game_with(2, 4);
    put(&mut g, 0, "Superior Foes of Spider-Man");
    let div = on_top(&mut g, 0, "Divination");
    let d = hand(&mut g, 0, "Colossal Dreadmaw");
    cast_with(&mut g, d, yes_or_first);
    assert_eq!(zone(&g, div), Zone::Exile);
    assert!(offers(&g, div));
    let opt = on_top(&mut g, 0, "Opt");
    let s = hand(&mut g, 0, "Shivan Dragon");
    cast_with(&mut g, s, yes_or_first);
    for _ in 0..3 {
        put(&mut g, 0, "Island");
    }
    assert_eq!(zone(&g, opt), Zone::Exile);
    assert!(offers(&g, opt), "{:?} {:?}", g.pending, g.legal_actions());
    assert!(!offers(&g, div), "another card exiled with it");
}

#[test]
fn territorial_bruntar_casts_the_nonland_card_this_turn() {
    supported("Territorial Bruntar");
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Territorial Bruntar");
    let div = on_top(&mut g, 0, "Divination");
    let plains = on_top(&mut g, 0, "Plains");
    let forest = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(forest));
    settle(&mut g);
    assert_eq!((zone(&g, div), zone(&g, plains)), (Zone::Exile, Zone::Exile));
    assert!(offers(&g, div));
    assert!(!offers(&g, plains), "cast, not play");
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!(zone(&g, div), Zone::Graveyard);
    assert_eq!(untapped_lands(&g, 0), 6 - 3, "paid for");
}

#[test]
fn dream_harvest_exiles_each_opponents_cards_to_mana_value_five() {
    supported("Dream Harvest");
    let mut g = game_with(4, 2);
    let maw = on_top(&mut g, 1, "Colossal Dreadmaw");
    let div = on_top(&mut g, 2, "Divination");
    let bears = on_top(&mut g, 2, "Grizzly Bears");
    let shock = on_top(&mut g, 2, "Shock");
    let maw3 = on_top(&mut g, 3, "Colossal Dreadmaw");
    let libs: Vec<usize> = (0..4).map(|p| library(&g, p)).collect();
    let h = hand(&mut g, 0, "Dream Harvest");
    cast_with(&mut g, h, first);
    for c in [maw, div, bears, shock, maw3] {
        assert_eq!(zone(&g, c), Zone::Exile);
    }
    assert_eq!(
        (library(&g, 0), library(&g, 1), library(&g, 2), library(&g, 3)),
        (libs[0], libs[1] - 1, libs[2] - 3, libs[3] - 1)
    );
    assert!(offers(&g, maw) && offers(&g, shock));
    act(&mut g, Action::Cast(maw));
    settle(&mut g);
    assert_eq!(g.objects[maw.0 as usize].controller, 0);
    assert_eq!(zone(&g, maw), Zone::Battlefield);
}

// ---- exile until a nonland card, free within a bound ----

#[test]
fn bre_casts_free_up_to_the_life_gained_else_hand() {
    supported("Bre of Clan Stoutarm");
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Bre of Clan Stoutarm");
    let div = on_top(&mut g, 0, "Divination");
    g.life_gained_this_turn[0] = 3;
    to_free_cast(&mut g);
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!(zone(&g, div), Zone::Graveyard);
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Bre of Clan Stoutarm");
    let div = on_top(&mut g, 0, "Divination");
    g.life_gained_this_turn[0] = 2;
    advance(&mut g, |g| g.step == Step::Cleanup || g.active == 1);
    assert_eq!(zone(&g, div), Zone::Hand);
    // No life gained: no trigger.
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Bre of Clan Stoutarm");
    let div = on_top(&mut g, 0, "Divination");
    advance(&mut g, |g| g.active == 1);
    assert_eq!(zone(&g, div), Zone::Library);
}

#[test]
fn bre_grants_flying_and_lifelink_to_another_creature() {
    let mut g = game_with(2, 1);
    let b = put(&mut g, 0, "Bre of Clan Stoutarm");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert!(g.keywords(bears).has(Keywords::FLYING) && g.keywords(bears).has(Keywords::LIFELINK));
}

#[test]
fn solstice_revelations_casts_free_below_the_mountain_count() {
    supported("Solstice Revelations");
    let mut g = game_with(2, 0);
    for _ in 0..3 {
        put(&mut g, 0, "Mountain");
    }
    let opt = on_top(&mut g, 0, "Opt");
    let s = hand(&mut g, 0, "Solstice Revelations");
    act(&mut g, Action::Cast(s));
    run(&mut g, |g: &Game| {
        if legal(g, Action::Cast(opt)) {
            Action::Cast(opt)
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, opt), Zone::Graveyard);
    // Three Mountains: Divination (3) isn't less, so it goes to hand.
    let mut g = game_with(2, 0);
    for _ in 0..3 {
        put(&mut g, 0, "Mountain");
    }
    let div = on_top(&mut g, 0, "Divination");
    let s = hand(&mut g, 0, "Solstice Revelations");
    cast_with(&mut g, s, first);
    assert_eq!(zone(&g, div), Zone::Hand);
}

// ---- the top of your library ----

#[test]
fn mikey_and_don_cast_turtles_and_ninjas_from_the_top_with_a_counter() {
    supported("Mikey & Don, Party Planners");
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Mikey & Don, Party Planners");
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    assert!(!offers(&g, bears));
    let ninja = on_top(&mut g, 0, "Ninja of the Deep Hours");
    assert!(offers(&g, ninja));
    act(&mut g, Action::Cast(ninja));
    settle(&mut g);
    assert_eq!(zone(&g, ninja), Zone::Battlefield);
    assert_eq!(obj(&g, ninja).counters, 1);
    let plains = on_top(&mut g, 0, "Plains");
    assert!(legal(&g, Action::PlayLand(plains)));
    // Ward {2}.
    assert!(g
        .def_of(named(&g, 0, "Mikey & Don, Party Planners")[0])
        .ward
        .is_some());
}

#[test]
fn madame_web_casts_noncreature_spells_from_the_top_and_may_mill() {
    supported("Madame Web, Clairvoyant");
    let mut g = game_with(2, 1);
    let w = put(&mut g, 0, "Madame Web, Clairvoyant");
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    assert!(!offers(&g, bears));
    let shock = on_top(&mut g, 0, "Shock");
    assert!(offers(&g, shock));
    let plains = on_top(&mut g, 0, "Plains");
    assert!(!legal(&g, Action::PlayLand(plains)), "no lands");
    let lib = library(&g, 0);
    attack_with(&mut g, &[w], 1, yes_or_first);
    assert_eq!(library(&g, 0), lib - 1);
    assert_eq!(zone(&g, plains), Zone::Graveyard);
}

#[test]
fn lunar_whale_plays_the_top_card_once_it_attacked() {
    supported("The Lunar Whale");
    let mut g = game_with(2, 1);
    let whale = put(&mut g, 0, "The Lunar Whale");
    put(&mut g, 0, "Grizzly Bears");
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    assert!(!offers(&g, bears));
    let crew = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if x == whale))
        .expect("crew");
    act(&mut g, crew);
    run(&mut g, first);
    attack_with(&mut g, &[whale], 1, first);
    assert!(offers(&g, bears), "it attacked this turn");
}

// ---- your graveyard ----

#[test]
fn oathsworn_vampire_casts_from_the_graveyard_after_life_gain() {
    supported("Oathsworn Vampire");
    let mut g = game_with(2, 1);
    let v = graveyard(&mut g, 0, "Oathsworn Vampire");
    assert!(!offers(&g, v));
    g.life_gained_this_turn[0] = 1;
    assert!(offers(&g, v));
    act(&mut g, Action::Cast(v));
    settle(&mut g);
    assert_eq!(zone(&g, v), Zone::Battlefield);
    assert!(tapped(&g, v));
}

#[test]
fn deeproot_historian_gives_merfolk_and_druids_retrace() {
    supported("Deeproot Historian");
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Deeproot Historian");
    let looter = graveyard(&mut g, 0, "Merfolk Looter");
    let elves = graveyard(&mut g, 0, "Llanowar Elves");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let plains = hand(&mut g, 0, "Plains");
    assert!(offers(&g, looter) && offers(&g, elves));
    assert!(!offers(&g, bears));
    let play = Action::CastWith(looter, plains);
    act(&mut g, play);
    run(&mut g, pick_card);
    settle(&mut g);
    assert_eq!(zone(&g, looter), Zone::Battlefield);
    assert_eq!(zone(&g, plains), Zone::Graveyard);
}

#[test]
fn noctis_casts_artifacts_from_the_graveyard_for_three_life_with_finality() {
    supported("Noctis, Prince of Lucis");
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Noctis, Prince of Lucis");
    let stone = graveyard(&mut g, 0, "Mind Stone");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    assert!(offers(&g, stone));
    assert!(!offers(&g, bears));
    let play = offer(&g, stone);
    act(&mut g, play);
    settle(&mut g);
    assert_eq!(zone(&g, stone), Zone::Battlefield);
    assert!(obj(&g, stone).finality);
    assert_eq!(g.players[0].life, 37);
}

#[test]
fn alien_symbiosis_pumps_and_casts_from_the_graveyard_by_discarding() {
    supported("Alien Symbiosis");
    let mut g = game_with(2, 1);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Alien Symbiosis");
    cast_with(&mut g, a, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    assert!(g.keywords(bears).has(Keywords::MENACE));
    assert!(g.has_subtype(bears, "Symbiote"));
    let mut g = game_with(2, 1);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = graveyard(&mut g, 0, "Alien Symbiosis");
    let div = hand(&mut g, 0, "Divination");
    assert!(offers(&g, a));
    let play = offer(&g, a);
    act(&mut g, play);
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(div)) {
            Action::Pick(div)
        } else {
            pick(vec![Target::Object(bears)])(g)
        }
    });
    assert_eq!(zone(&g, div), Zone::Graveyard);
    assert_eq!(zone(&g, a), Zone::Battlefield);
    assert_eq!(g.power(bears), 3);
}

#[test]
fn confession_dial_grants_escape_to_a_legendary_creature_card() {
    supported("Confession Dial");
    let mut g = game_with(2, 2);
    let dial = put(&mut g, 0, "Confession Dial");
    let krenko = graveyard(&mut g, 0, "Krenko, Mob Boss");
    for _ in 0..3 {
        graveyard(&mut g, 0, "Divination");
    }
    assert!(!offers(&g, krenko));
    act(&mut g, Action::Activate(dial, 0));
    run(&mut g, pick(vec![Target::Object(krenko)]));
    assert!(offers(&g, krenko));
    let play = offer(&g, krenko);
    act(&mut g, play);
    run(&mut g, pick_card);
    settle(&mut g);
    assert_eq!(zone(&g, krenko), Zone::Battlefield);
    assert_eq!(g.players[0].graveyard.len(), 0, "three others exiled");
}

#[test]
fn horde_of_notions_plays_an_elemental_from_the_graveyard_free() {
    supported("Horde of Notions");
    let mut g = game_with(2, 1);
    let h = put(&mut g, 0, "Horde of Notions");
    let e = graveyard(&mut g, 0, "Icewind Elemental");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(h, 0));
    let mut targets = Vec::new();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        for a in &l {
            if let Action::Target(Target::Object(x)) = a {
                targets.push(*x);
            }
        }
        if l.contains(&Action::Cast(e)) {
            Action::Cast(e)
        } else {
            pick(vec![Target::Object(e)])(g)
        }
    });
    assert!(!targets.contains(&bears), "Elementals only");
    assert_eq!(zone(&g, e), Zone::Battlefield);
}

#[test]
fn seifer_almasy_doubles_a_lone_attacker_and_casts_from_the_graveyard() {
    supported("Seifer Almasy");
    let mut g = game_with(2, 1);
    let s = put(&mut g, 0, "Seifer Almasy");
    let shock = graveyard(&mut g, 0, "Shock");
    let div = graveyard(&mut g, 0, "Divination");
    attack_with(&mut g, &[s], 1, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Cast(shock)) {
            Action::Cast(shock)
        } else {
            pick(vec![Target::Object(shock), Target::Player(1)])(g)
        }
    });
    assert_eq!(zone(&g, shock), Zone::Exile, "exiled instead");
    assert_eq!(zone(&g, div), Zone::Graveyard, "mana value 3 isn't offered");
    // Double strike: 3 + 3, and Shock's 2.
    assert_eq!(g.players[1].life, 40 - 6 - 2);
}

#[test]
fn quistis_casts_from_any_graveyard_with_any_mana() {
    supported("Quistis Trepe");
    let mut g = game_with(4, 0);
    for _ in 0..6 {
        put(&mut g, 0, "Island");
    }
    let shock = graveyard(&mut g, 2, "Shock");
    let q = hand(&mut g, 0, "Quistis Trepe");
    act(&mut g, Action::Cast(q));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Cast(shock)) {
            Action::Cast(shock)
        } else {
            pick(vec![Target::Object(shock), Target::Player(2)])(g)
        }
    });
    assert_eq!(
        zone(&g, shock),
        Zone::Exile,
        "Shock, paid with an Island, then exiled"
    );
    assert_eq!(g.players[2].life, 38);
}

#[test]
fn long_range_sensor_counts_attacked_players_and_discovers() {
    supported("Long-Range Sensor");
    let mut g = game_with(4, 1);
    let s = put(&mut g, 0, "Long-Range Sensor");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    to_attacks(&mut g);
    act(&mut g, Action::AttackPlayer(a, 1));
    act(&mut g, Action::AttackPlayer(b, 3));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(obj(&g, s).kind_counters, 2, "two players attacked");
    let div = on_top(&mut g, 0, "Divination");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Cast(div)) {
            Action::Cast(div)
        } else {
            first(g)
        }
    });
    assert_eq!(obj(&g, s).kind_counters, 0);
    assert_eq!(zone(&g, div), Zone::Graveyard);
}

#[test]
fn from_father_to_son_finds_a_vehicle_to_hand_or_from_a_graveyard_to_the_battlefield() {
    supported("From Father to Son");
    let mut g = game_with(2, 3);
    for _ in 0..4 {
        put(&mut g, 0, "Plains");
    }
    let copter = g.add_card(0, cid("Smuggler's Copter"), Zone::Library);
    g.players[0].library.rotate_right(1);
    let f = hand(&mut g, 0, "From Father to Son");
    cast_with(&mut g, f, pick_card);
    assert_eq!(zone(&g, copter), Zone::Hand);
    assert_eq!(zone(&g, f), Zone::Graveyard);
    let copter2 = g.add_card(0, cid("Smuggler's Copter"), Zone::Library);
    g.players[0].library.rotate_right(1);
    let play = offer(&g, f);
    act(&mut g, play);
    run(&mut g, pick_card);
    assert_eq!(zone(&g, copter2), Zone::Battlefield);
    assert_eq!(zone(&g, f), Zone::Exile, "flashback");
}

// ---- batch 2 ----

#[test]
fn grima_casts_an_instant_or_sorcery_from_the_damaged_players_library_free() {
    supported("Gr\u{ed}ma, Saruman's Footman");
    let mut g = game_with(4, 1);
    let grima = put(&mut g, 0, "Gr\u{ed}ma, Saruman's Footman");
    assert!(g.keywords(grima).has(Keywords::UNBLOCKABLE));
    let opt = on_top(&mut g, 2, "Opt");
    let plains = on_top(&mut g, 2, "Plains");
    let lib = library(&g, 2);
    attack_with(&mut g, &[grima], 2, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Cast(opt)) {
            Action::Cast(opt)
        } else if l.contains(&Action::Pick(opt)) {
            Action::Pick(opt)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(
        zone(&g, opt),
        Zone::Graveyard,
        "cast, then to its owner's graveyard"
    );
    assert_eq!(zone(&g, plains), Zone::Library, "back on the bottom");
    assert_eq!(g.players[2].library[0], plains);
    assert_eq!(library(&g, 2), lib - 1);
}

#[test]
fn krang_and_shredder_exile_until_nonland_and_disappear_casts_one_free() {
    supported("Krang & Shredder");
    let mut g = game_with(3, 2);
    let shock = on_top(&mut g, 1, "Shock");
    let p1 = on_top(&mut g, 1, "Plains");
    let opt = on_top(&mut g, 2, "Opt");
    let mine = on_top(&mut g, 0, "Divination");
    let k = hand(&mut g, 0, "Krang & Shredder");
    cast_with(&mut g, k, first);
    assert_eq!(
        (zone(&g, shock), zone(&g, p1), zone(&g, opt)),
        (Zone::Exile, Zone::Exile, Zone::Exile)
    );
    assert_eq!(zone(&g, mine), Zone::Library, "opponents only");
    assert!(!offers(&g, shock));
    // No permanent left: the end step does nothing.
    let mut g2 = g.clone();
    advance(&mut g2, |g| g.active == 1);
    assert_eq!(zone(&g2, opt), Zone::Exile);
    // A permanent leaves: the end step casts one free.
    let bears = put(&mut g, 0, "Grizzly Bears");
    bolt(&mut g, Target::Object(bears));
    advance(&mut g, |g| {
        g.active == 1
            || g.legal_actions()
                .iter()
                .any(|a| matches!(*a, Action::Cast(x) | Action::Pick(x) if x == opt))
    });
    let a = if legal(&g, Action::Cast(opt)) {
        Action::Cast(opt)
    } else {
        Action::Pick(opt)
    };
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(zone(&g, opt), Zone::Graveyard);
    assert_eq!(zone(&g, shock), Zone::Exile, "one card");
}

#[test]
fn triple_triad_plays_yours_and_each_lesser_card_free() {
    supported("Triple Triad");
    let mut g = game_with(3, 0);
    put(&mut g, 0, "Triple Triad");
    // Set after the other seats' draws.
    turn_of(&mut g, 5, 2);
    let div = on_top(&mut g, 0, "Divination");
    let shock = on_top(&mut g, 1, "Shock");
    let maw = on_top(&mut g, 2, "Colossal Dreadmaw");
    turn_of(&mut g, 6, 0);
    for c in [div, shock, maw] {
        assert_eq!(zone(&g, c), Zone::Exile);
    }
    assert!(offers(&g, div) && offers(&g, shock));
    assert!(!offers(&g, maw), "greater mana value");
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!(zone(&g, div), Zone::Graveyard, "free with no lands");
}

#[test]
fn clives_hideaway_plays_the_card_with_four_legendary_creatures() {
    supported("Clive's Hideaway");
    let mut g = game_with(2, 1);
    let shock = on_top(&mut g, 0, "Shock");
    let h = hand(&mut g, 0, "Clive's Hideaway");
    act(&mut g, Action::PlayLand(h));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(shock)) {
            Action::Pick(shock)
        } else {
            first(g)
        }
    });
    settle(&mut g);
    assert_eq!(zone(&g, shock), Zone::Exile);
    for name in ["Krenko, Mob Boss", "Seifer Almasy", "Quistis Trepe"] {
        put(&mut g, 0, name);
    }
    let mut g3 = g.clone();
    act(&mut g3, Action::Activate(h, 0));
    run(&mut g3, first);
    assert!(!offers(&g3, shock), "three legends");
    put(&mut g, 0, "Noctis, Prince of Lucis");
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, first);
    assert!(offers(&g, shock));
}

#[test]
fn emet_selch_loots_and_transforms_into_hades() {
    supported("Emet-Selch, Unsundered // Hades, Sorcerer of Eld");
    let mut g = game_with(2, 2);
    let e = hand(&mut g, 0, "Emet-Selch, Unsundered // Hades, Sorcerer of Eld");
    let hand0 = g.players[0].hand.len();
    let grave0 = g.players[0].graveyard.len();
    cast_with(&mut g, e, first);
    assert_eq!(
        g.players[0].hand.len(),
        hand0 - 1,
        "cast, drew one, discarded one"
    );
    assert_eq!(g.players[0].graveyard.len(), grave0 + 1);
    let div = graveyard(&mut g, 0, "Divination");
    for _ in 0..12 {
        graveyard(&mut g, 0, "Plains");
    }
    // "You may transform": yes.
    let mut guard = 0;
    while !(g.turn == 5 && g.step == Step::Main1 && g.pending == Pending::Priority(0) && g.items.is_empty()) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    assert!(obj(&g, e).transformed, "fourteen cards");
    // Hades: play cards from your graveyard during your turn; cards go to exile instead.
    assert!(offers(&g, div));
    let plains = *g.players[0].graveyard.last().unwrap();
    assert!(legal(&g, Action::PlayLand(plains)));
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!(zone(&g, div), Zone::Exile);
}

#[test]
fn noctis_finality_mark_ends_with_the_spell() {
    // Countered, returned to hand and cast normally: no finality counter (CR 400.7).
    let mut g = game_with(2, 4);
    for _ in 0..3 {
        put(&mut g, 0, "Island");
    }
    put(&mut g, 0, "Noctis, Prince of Lucis");
    let stone = graveyard(&mut g, 0, "Mind Stone");
    let play = offer(&g, stone);
    act(&mut g, play);
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = first(&g);
        act(&mut g, a); // the way's costs
    }
    assert_eq!(zone(&g, stone), Zone::Stack, "{:?}", g.pending);
    let c = hand(&mut g, 0, "Counterspell");
    cast_with(&mut g, c, pick(vec![Target::Object(stone)]));
    assert_eq!(zone(&g, stone), Zone::Graveyard, "countered");
    let r = hand(&mut g, 0, "Regrowth");
    cast_with(&mut g, r, pick(vec![Target::Object(stone)]));
    assert_eq!(zone(&g, stone), Zone::Hand);
    act(&mut g, Action::Cast(stone));
    settle(&mut g);
    assert_eq!(zone(&g, stone), Zone::Battlefield);
    assert!(!obj(&g, stone).finality, "cast from hand");
}

#[test]
fn superior_foes_keeps_the_card_when_nothing_new_is_exiled() {
    let mut g = game_with(2, 4);
    put(&mut g, 0, "Superior Foes of Spider-Man");
    let div = on_top(&mut g, 0, "Divination");
    let d = hand(&mut g, 0, "Colossal Dreadmaw");
    cast_with(&mut g, d, yes_or_first);
    assert_eq!(zone(&g, div), Zone::Exile);
    g.players[0].library.clear();
    let s = hand(&mut g, 0, "Shivan Dragon");
    cast_with(&mut g, s, yes_or_first);
    for _ in 0..3 {
        put(&mut g, 0, "Island");
    }
    assert!(offers(&g, div), "no other card was exiled with it");
}

#[test]
fn every_lane_w5_zone2_card_is_supported() {
    for name in bolt_cards::scripts::W5_ZONE2_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Indulge // Excess: [needs:other] a delayed "whenever a creature you control attacks this turn" with a tapped-and-attacking token, and a count of creatures that dealt combat damage to a player this turn
    // Leonardo, Sewer Samurai: [needs:other] sneak for creature spells (the sneak engine casts instants and sorceries only)
    // Ninja Teen: [needs:other] sneak granted to creature cards in your graveyard, on a Class level
    // Rashmi and Ragavan: [needs:other] "your first spell during each of your turns", then free if under the artifact count, else castable this turn
    // Jaya's Phoenix: [needs:copy] copy the next loyalty ability you activate this turn
    // Guff Rewrites History: [needs:multiplayer] one target per player, then each player's own free cast
    // Planetarium of Wan Shi Tong: [needs:other] a scry-or-surveil trigger with a once-each-turn free cast from the top
    // Charnel Serenade: [needs:other] the spell exiles itself with three time counters as it resolves
    // Watcher of Hours: [needs:other] a trigger on removing a time counter from this card in exile
    // Boiling Rock Rioter: [needs:cost] "tap an untapped Ally you control" as a cost, linked exile
    // Vault 101: Birthday Party: [needs:choice] an Aura or Equipment from hand or graveyard, then an optional attach
    // Forger's Foundry: [needs:other] a trigger on spending this land's mana
    // Screams from Within: [needs:other] return from the graveyard when the enchanted creature dies
    // Power Pack: [needs:random] a graveyard card chosen at random
    // Gwen Stacy // Ghost-Spider: [needs:other] the back's "remove two counters" cost and cast-from-exile trigger
    // Black Cat, Cunning Thief: [needs:choice] exile two of an opponent's top nine face down
    // Molecule Man: [needs:other] miracle granted to cards in hand
    // Lady Octopus, Inspired Inventor: [needs:other] a first-or-second-draw trigger
    // Oscorp Industries: [needs:other] mayhem on a land and an enters-from-a-graveyard trigger
    // Conspicuous Snoop: [needs:other] gains the activated abilities of the top card
    // Mm'menon, the Right Hand: [needs:other] mana spendable only on spells cast from outside your hand
    // Ishgard, the Holy See // Faith & Grief: [needs:other] an Omen on a land
    // Summon: Brynhildr: [needs:other] play the card during any turn a lore counter is put on the Saga
    // Shambling Cie'th: [needs:other] a graveyard trigger on casting a noncreature spell, paying {B}
}

#[test]
fn only_lane_w5_zone2_cards_use_the_zone2_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_ZONE2_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_zone2 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell, f.kicked_spell, f.modes, f.triggers, f.activated, f.statics, f.omen
                );
                s.contains("LaneW5cZone2")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane zone2's pieces",
                d.name
            );
        }
    }
}
