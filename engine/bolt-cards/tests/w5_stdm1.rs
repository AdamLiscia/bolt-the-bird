//! Cards push 5, lane stdm1: the cards core lane stdm1's pieces unlock, and the cards earlier
//! lanes' pieces now cover (src/scripts/w5_stdm1.rs). Helpers copied from tests/w5_post1.rs.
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

fn set_speed(g: &mut Game, p: usize, n: u8) {
    g.w5cp1.speed[p] = n;
}

/// Casts `card` from hand, answering with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Seat `p` casts Lightning Bolt at `t` and resolves it (seat `p` must have priority).
fn bolt(g: &mut Game, p: usize, t: Target) {
    let b = hand(g, p, "Lightning Bolt");
    cast_with(g, b, pick(vec![t]));
}

/// Seat 0 casts Opt and passes until seat `q` has priority with it on the stack.
fn to_priority(g: &mut Game, q: usize) {
    let opt = hand(g, 0, "Opt");
    act(g, Action::Cast(opt));
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
}

fn token_def(g: &Game, name: &str) -> usize {
    g.defs
        .iter()
        .position(|d| d.token && d.name == name)
        .unwrap_or_else(|| panic!("{name} token"))
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

// ---- earlier lanes' pieces ----

#[test]
fn hidden_lair_makes_blue_or_black_only_when_new_or_with_a_basic() {
    supported("Hidden Lair");
    let mut g = game_with(2, 0);
    let lair = put(&mut g, 0, "Hidden Lair");
    let c = hand(&mut g, 0, "Opt");
    assert!(!legal(&g, Action::Cast(c)), "only {{C}}");
    g.objects[lair.0 as usize].entered_turn = g.turn;
    assert!(legal(&g, Action::Cast(c)), "entered this turn");
    g.objects[lair.0 as usize].entered_turn = 0;
    put(&mut g, 0, "Swamp");
    assert!(legal(&g, Action::Cast(c)), "a basic land");
}

#[test]
fn gathering_place_makes_green_or_white_only_when_new_or_with_a_basic() {
    supported("Gathering Place");
    let mut g = game_with(2, 0);
    let place = put(&mut g, 0, "Gathering Place");
    let elves = hand(&mut g, 0, "Llanowar Elves");
    let lions = hand(&mut g, 0, "Savannah Lions");
    assert!(!legal(&g, Action::Cast(elves)));
    assert!(!legal(&g, Action::Cast(lions)));
    put(&mut g, 0, "Island");
    assert!(legal(&g, Action::Cast(elves)));
    assert!(legal(&g, Action::Cast(lions)));
    let _ = place;
}

#[test]
fn burnout_bashtronaut_pumps_and_has_double_strike_at_max_speed() {
    supported("Burnout Bashtronaut");
    let mut g = game_with(2, 1);
    let b = put(&mut g, 0, "Burnout Bashtronaut");
    assert!(g.keywords(b).has(Keywords::MENACE));
    assert!(!g.keywords(b).has(Keywords::DOUBLE_STRIKE));
    set_speed(&mut g, 0, 4);
    assert!(g.keywords(b).has(Keywords::DOUBLE_STRIKE));
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert_eq!(g.power(b), 2);
}

#[test]
fn patchwork_beastie_fights_only_with_delirium_and_may_mill() {
    supported("Patchwork Beastie");
    let mut g = game_with(2, 1);
    let b = put(&mut g, 0, "Patchwork Beastie");
    for name in ["Plains", "Grizzly Bears", "Lightning Bolt"] {
        graveyard(&mut g, 0, name);
    }
    to_attacks(&mut g);
    assert!(!may_attack(&g, b), "three card types");
    let mut g = game_with(2, 1);
    let b = put(&mut g, 0, "Patchwork Beastie");
    for name in ["Plains", "Grizzly Bears", "Lightning Bolt", "Sol Ring"] {
        graveyard(&mut g, 0, name);
    }
    to_attacks(&mut g);
    assert!(may_attack(&g, b), "four card types");
    // The upkeep mill is a "may".
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Patchwork Beastie");
    let before = library(&g, 0);
    let mut guard = 0;
    while !(g.turn == 5 && g.step == Step::Main1) {
        guard += 1;
        assert!(guard < 3000);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(library(&g, 0), before - 2, "yes to the mill, then the draw");
    assert_eq!(g.players[0].graveyard.len(), 1);
}

#[test]
fn tiger_dillo_fights_only_beside_another_power_four_creature() {
    supported("Tiger-Dillo");
    let mut g = game_with(2, 1);
    let t = put(&mut g, 0, "Tiger-Dillo");
    to_attacks(&mut g);
    assert!(!may_attack(&g, t), "its own power doesn't count");
    let mut g = game_with(2, 1);
    let t = put(&mut g, 0, "Tiger-Dillo");
    put(&mut g, 0, "Colossal Dreadmaw");
    to_attacks(&mut g);
    assert!(may_attack(&g, t));
}

/// 4 seats: the token sacrifice drains the chosen opponent across the table.
#[test]
fn the_sackville_bagginses_sacrifice_a_token_for_a_card_and_a_treasure() {
    supported("The Sackville-Bagginses");
    let mut g = game_with(4, 1);
    let treasure = token_def(&g, "Treasure");
    let t = g.add_card(0, treasure, Zone::Battlefield);
    let s = hand(&mut g, 0, "The Sackville-Bagginses");
    let hand_before = g.players[0].hand.len();
    cast_with(&mut g, s, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(t)) {
            Action::Pick(t)
        } else if l.contains(&Action::Target(Target::Player(2))) {
            Action::Target(Target::Player(2))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(zone(&g, t), Zone::Gone);
    assert_eq!(g.players[0].hand.len(), hand_before, "cast one, drew one");
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "a new Treasure");
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    // `No`: nothing more.
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "The Sackville-Bagginses");
    cast_with(&mut g, s, |g| {
        if legal(g, Action::No) {
            Action::No
        } else {
            first(g)
        }
    });
    assert_eq!(tokens(&g, 0, "Treasure").len(), 0);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
}

// ---- this lane's pieces ----

#[test]
fn georgiou_survives_at_zero_life_and_makes_ten_officers() {
    supported("Georgiou, Terran Emperor");
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Georgiou, Terran Emperor");
    g.players[0].life = 2;
    let before = g.players[0].hand.len();
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.players[0].life, -1);
    assert!(!g.players[0].lost);
    assert_eq!(g.players[0].hand.len(), before + 1);
    let officers = tokens(&g, 0, "Officer");
    assert_eq!(officers.len(), 10);
    assert!(officers.iter().all(|&o| g.power(o) == 1 && g.toughness(o) == 1));
    // Above 0: no Officers.
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Georgiou, Terran Emperor");
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.players[0].life, 37);
    assert!(tokens(&g, 0, "Officer").is_empty());
}

#[test]
fn liliana_the_faultless_gains_on_creatures_and_planeswalkers_and_grants_hexproof() {
    supported("Liliana the Faultless");
    let mut g = game_with(2, 2);
    let l = put(&mut g, 0, "Liliana the Faultless");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(g.players[0].life, 41);
    let ajani = hand(&mut g, 0, "Ajani Goldmane");
    cast_with(&mut g, ajani, first);
    assert_eq!(g.players[0].life, 42);
    let bears = named(&g, 0, "Grizzly Bears")[0];
    hand(&mut g, 0, "Opt");
    let card = *g.players[0].hand.last().expect("Opt");
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::ActivateWith(x, 0, _) if *x == l))
        .unwrap_or(Action::Activate(l, 0));
    act(&mut g, a);
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert!(g.keywords(bears).has(Keywords::HEXPROOF));
    assert_eq!(zone(&g, card), Zone::Graveyard);
}

/// 4 seats: the counters go on the target player's creatures, across the table.
#[test]
fn practiced_offense_counters_a_players_creatures_and_asks_the_keyword_on_resolution() {
    supported("Practiced Offense");
    let mut g = game_with(4, 1);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Practiced Offense");
    let mut asked = false;
    cast_with(&mut g, c, |g| {
        if matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
            asked = true;
            return Action::Mode(1);
        }
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(2))) {
            Action::Target(Target::Player(2))
        } else if l.contains(&Action::Target(Target::Object(mine))) {
            Action::Target(Target::Object(mine))
        } else {
            first(g)
        }
    });
    assert!(asked);
    assert_eq!(counters(&g, theirs), 1);
    assert_eq!(counters(&g, mine), 0);
    assert_eq!(counters(&g, other), 0);
    assert!(g.keywords(mine).has(Keywords::LIFELINK));
    assert!(!g.keywords(mine).has(Keywords::DOUBLE_STRIKE));
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

/// 4 seats: seat 2 can't target Captain America's controller or another Hero while he's shielded.
#[test]
fn captain_america_shields_you_and_other_heroes() {
    supported("Captain America, Super-Soldier");
    let mut g = game_with(4, 2);
    let cap = hand(&mut g, 0, "Captain America, Super-Soldier");
    cast_with(&mut g, cap, first);
    assert_eq!(g.objects[cap.0 as usize].shield_counters, 1);
    assert!(g.keywords(cap).has(Keywords::FIRST_STRIKE));
    let hero = put(&mut g, 0, "Valeria Richards, Precocious");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(hero).has(Keywords::HEXPROOF));
    assert!(!g.keywords(bears).has(Keywords::HEXPROOF), "Heroes only");
    assert!(!g.keywords(cap).has(Keywords::HEXPROOF), "other Heroes");
    to_priority(&mut g, 2);
    let b = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Target(Target::Player(0))));
    assert!(!l.contains(&Action::Target(Target::Object(hero))));
    assert!(l.contains(&Action::Target(Target::Object(cap))));
    act(&mut g, Action::Target(Target::Object(cap)));
    run(&mut g, first);
    assert_eq!(
        g.objects[cap.0 as usize].shield_counters, 0,
        "the shield took the damage"
    );
    assert_eq!(zone(&g, cap), Zone::Battlefield);
    assert!(!g.keywords(hero).has(Keywords::HEXPROOF));
    to_priority(&mut g, 2);
    let b = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    assert!(legal(&g, Action::Target(Target::Player(0))));
}

#[test]
fn rewrite_regrets_returns_a_planeswalker_card_and_empowers_jace() {
    supported("Rewrite Regrets");
    let mut g = game_with(2, 2);
    let ajani = graveyard(&mut g, 0, "Ajani Goldmane");
    let big = graveyard(&mut g, 0, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Rewrite Regrets");
    act(&mut g, Action::Cast(c));
    assert!(legal(&g, Action::Target(Target::Object(ajani))));
    assert!(legal(&g, Action::Target(Target::Object(big))), "mana value 6");
    act(&mut g, Action::Target(Target::Object(ajani)));
    run(&mut g, first);
    assert_eq!(zone(&g, ajani), Zone::Battlefield);
    let jace: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.is_token(x) && g.def_of(x).subtypes.iter().any(|s| s == "Jace"))
        .collect();
    assert_eq!(jace.len(), 1);
    assert_eq!(g.objects[jace[0].0 as usize].loyalty, 2);
}

#[test]
fn molten_collapse_offers_both_only_after_descending() {
    supported("Molten Collapse");
    let mut g = game_with(2, 1);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Molten Collapse");
    assert!(legal(&g, Action::CastModal(c, 0)));
    assert!(legal(&g, Action::CastModal(c, 1)));
    assert!(!legal(&g, Action::CastModal(c, 2)), "not descended");
    // An instant card into the graveyard isn't a descent; a creature card is.
    bolt(&mut g, 0, Target::Player(1));
    assert!(!legal(&g, Action::CastModal(c, 2)));
    let mine = put(&mut g, 0, "Grizzly Bears");
    bolt(&mut g, 0, Target::Object(mine));
    assert!(legal(&g, Action::CastModal(c, 2)));
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, pick(vec![Target::Object(bears), Target::Object(ring)]));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
}

/// 4 seats: the opponent who sacrificed is the one dealt damage.
#[test]
fn vengeful_tracker_hits_the_opponent_who_sacrifices_an_artifact() {
    supported("Vengeful Tracker");
    let mut g = game_with(4, 1);
    put(&mut g, 0, "Vengeful Tracker");
    let treasure = token_def(&g, "Treasure");
    g.add_card(2, treasure, Zone::Battlefield);
    g.add_card(0, treasure, Zone::Battlefield);
    // Seat 2 sacrifices its Treasure to The Sackville-Bagginses on its own turn.
    turn_of(&mut g, 5, 2);
    let t2 = g.permanents(2).find(|&x| g.def_of(x).name == "Treasure").unwrap();
    let s = hand(&mut g, 2, "The Sackville-Bagginses");
    cast_with(&mut g, s, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(t2)) {
            Action::Pick(t2)
        } else if l.contains(&Action::Target(Target::Player(1))) {
            Action::Target(Target::Player(1))
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, t2), Zone::Gone);
    assert_eq!(life(&g), vec![40, 39, 38, 40]);
}

/// 4 seats: the fight hits a creature of seat 2's.
#[test]
fn meltstriders_resolve_fights_and_limits_blockers() {
    supported("Meltstrider's Resolve");
    let mut g = game_with(4, 1);
    let mine = put(&mut g, 0, "Colossal Dreadmaw");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let aura = hand(&mut g, 0, "Meltstrider's Resolve");
    cast_with(
        &mut g,
        aura,
        pick(vec![Target::Object(mine), Target::Object(theirs)]),
    );
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    assert_eq!(g.objects[mine.0 as usize].damage, 2);
    assert_eq!(g.toughness(mine), 8);
    // Up to one: no target, no fight.
    let mut g = game_with(2, 1);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let aura = hand(&mut g, 0, "Meltstrider's Resolve");
    act(&mut g, Action::Cast(aura));
    act(&mut g, Action::Target(Target::Object(mine)));
    run(&mut g, |g| {
        if legal(g, Action::No) {
            Action::No
        } else {
            first(g)
        }
    });
    assert_eq!(g.objects[mine.0 as usize].damage, 0);
    assert_eq!(g.toughness(mine), 4);
}

#[test]
fn master_of_barbs_pumps_once_for_noncombat_damage_to_opponents() {
    supported("Master of Barbs");
    let mut g = game_with(4, 2);
    let m = put(&mut g, 0, "Master of Barbs");
    assert!(g.keywords(m).has(Keywords::MENACE));
    bolt(&mut g, 0, Target::Player(2));
    assert_eq!(g.power(m), 3);
    // Damage to a creature isn't damage to an opponent.
    let bears = put(&mut g, 2, "Grizzly Bears");
    bolt(&mut g, 0, Target::Object(bears));
    assert_eq!(g.power(m), 3);
}

#[test]
fn chainsaw_hits_on_entering_and_revs_once_per_batch_of_deaths() {
    supported("Chainsaw");
    let mut g = game_with(2, 2);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let saw = hand(&mut g, 0, "Chainsaw");
    cast_with(&mut g, saw, pick(vec![Target::Object(bears)]));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(g.objects[saw.0 as usize].kind_counters, 1, "the Bears died");
    let mine = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(saw, 0));
    run(&mut g, pick(vec![Target::Object(mine)]));
    assert_eq!(g.power(mine), 3);
}

#[test]
fn suki_pumps_others_and_makes_one_ally_a_turn_on_your_turn() {
    supported("Suki, Courageous Rescuer");
    let mut g = game_with(2, 2);
    let suki = put(&mut g, 0, "Suki, Courageous Rescuer");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(a), 3);
    assert_eq!(g.power(suki), 2);
    bolt(&mut g, 0, Target::Object(a));
    bolt(&mut g, 0, Target::Object(b));
    assert_eq!(tokens(&g, 0, "Ally").len(), 1, "once each turn");
}

#[test]
fn ajanis_anguish_deals_x_and_gives_trample() {
    supported("Ajani's Anguish");
    let mut g = game_with(4, 2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Ajani's Anguish");
    act(&mut g, Action::CastX(c, 3));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn ghost_vacuum_exiles_then_returns_creature_cards_as_flying_spirits() {
    supported("Ghost Vacuum");
    let mut g = game_with(4, 2);
    let v = put(&mut g, 0, "Ghost Vacuum");
    let dread = graveyard(&mut g, 2, "Colossal Dreadmaw");
    act(&mut g, Action::Activate(v, 0));
    run(&mut g, pick(vec![Target::Object(dread)]));
    assert_eq!(zone(&g, dread), Zone::Exile);
    g.objects[v.0 as usize].tapped = false;
    let bolt_card = graveyard(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Activate(v, 0));
    run(&mut g, pick(vec![Target::Object(bolt_card)]));
    g.objects[v.0 as usize].tapped = false;
    let other = graveyard(&mut g, 1, "Grizzly Bears");
    g.objects[other.0 as usize].zone = Zone::Graveyard;
    act(&mut g, Action::Activate(v, 1));
    run(&mut g, first);
    assert_eq!(zone(&g, v), Zone::Graveyard);
    assert_eq!(zone(&g, dread), Zone::Battlefield);
    assert_eq!(g.objects[dread.0 as usize].controller, 0);
    assert_eq!((g.power(dread), g.toughness(dread)), (1, 1));
    assert!(g.keywords(dread).has(Keywords::FLYING));
    assert!(
        g.keywords(dread).has(Keywords::TRAMPLE),
        "keeps its own abilities"
    );
    assert!(g.has_subtype(dread, "Spirit") && g.has_subtype(dread, "Dinosaur"));
    assert_eq!(zone(&g, bolt_card), Zone::Exile, "creature cards only");
    assert_eq!(zone(&g, other), Zone::Graveyard, "only cards exiled with it");
    // Once it leaves, it's a new object: no longer a Spirit.
    bolt(&mut g, 0, Target::Object(dread));
    assert_eq!(zone(&g, dread), Zone::Graveyard);
    assert!(!g.has_subtype(dread, "Spirit"));
}

/// 4 seats: seat 2's spell targets a creature of seat 0's.
#[test]
fn pawpatch_recruit_counters_another_creature_when_one_is_targeted() {
    supported("Pawpatch Recruit");
    let mut g = game_with(4, 2);
    let paw = put(&mut g, 0, "Pawpatch Recruit");
    assert!(g.keywords(paw).has(Keywords::TRAMPLE));
    let bears = put(&mut g, 0, "Grizzly Bears");
    to_priority(&mut g, 2);
    let b = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(Target::Object(bears)));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(0)) && offered.is_empty() {
            offered = g.legal_actions();
        }
        first(g)
    });
    assert!(
        !offered.contains(&Action::Target(Target::Object(bears))),
        "other than that creature"
    );
    assert_eq!(counters(&g, paw), 1);
    // Your own spell doesn't trigger it.
    let bears = put(&mut g, 0, "Grizzly Bears");
    bolt(&mut g, 0, Target::Object(bears));
    assert_eq!(counters(&g, paw), 1);
}

/// 4 seats: the creature hits seat 2, then is sacrificed; it can't hit itself.
#[test]
fn callous_sell_sword_grows_from_deaths_and_burns_together() {
    supported("Callous Sell-Sword // Burn Together");
    let mut g = game_with(4, 2);
    let dread = put(&mut g, 0, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Callous Sell-Sword // Burn Together");
    act(&mut g, Action::CastOmen(c));
    act(&mut g, Action::Target(Target::Object(dread)));
    assert!(
        !legal(&g, Action::Target(Target::Object(dread))),
        "any other target"
    );
    act(&mut g, Action::Target(Target::Player(2)));
    run(&mut g, first);
    assert_eq!(life(&g), vec![40, 40, 34, 40]);
    assert_eq!(zone(&g, dread), Zone::Graveyard);
    // One creature died under your control this turn: the Sell-Sword enters with a counter.
    assert_eq!(zone(&g, c), Zone::Exile, "on an adventure");
    let id = format!("{c:?}");
    let cast = g
        .legal_actions()
        .into_iter()
        .find(|a| format!("{a:?}").contains(&id))
        .expect("cast from exile");
    act(&mut g, cast);
    run(&mut g, first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(counters(&g, c), 1);
}

#[test]
fn hearth_elemental_costs_less_for_instants_sorceries_and_adventures() {
    supported("Hearth Elemental // Stoke Genius");
    let mut g = game_with(2, 0);
    graveyard(&mut g, 0, "Lightning Bolt");
    graveyard(&mut g, 0, "Opt");
    graveyard(&mut g, 0, "Callous Sell-Sword // Burn Together");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 1, "Lightning Bolt");
    let h = hand(&mut g, 0, "Hearth Elemental // Stoke Genius");
    // Three count: {5}{R} costs {2}{R}, so three lands cast it and two don't.
    for _ in 0..2 {
        put(&mut g, 0, "Mountain");
    }
    assert!(!legal(&g, Action::Cast(h)));
    put(&mut g, 0, "Mountain");
    assert!(legal(&g, Action::Cast(h)));
    act(&mut g, Action::Cast(h));
    run(&mut g, first);
    assert_eq!(zone(&g, h), Zone::Battlefield);
}

#[test]
fn thranduils_company_extra_land_with_another_elf_and_landfall() {
    supported("Thranduil's Company");
    let mut g = game_with(2, 0);
    let t = put(&mut g, 0, "Thranduil's Company");
    let lands: Vec<_> = (0..3).map(|_| hand(&mut g, 0, "Forest")).collect();
    act(&mut g, Action::PlayLand(lands[0]));
    run(&mut g, first);
    assert_eq!(counters(&g, t), 2);
    assert!(g.keywords(t).has(Keywords::VIGILANCE));
    assert!(!legal(&g, Action::PlayLand(lands[1])), "no other Elf: one land");
    put(&mut g, 0, "Llanowar Elves");
    assert!(legal(&g, Action::PlayLand(lands[1])));
    act(&mut g, Action::PlayLand(lands[1]));
    run(&mut g, first);
    assert!(!legal(&g, Action::PlayLand(lands[2])), "one additional land");
}

/// 4 seats: the Warlock chooses seat 2.
#[test]
fn thought_stalker_warlock_branches_on_whether_the_opponent_lost_life() {
    supported("Thought-Stalker Warlock");
    let mut g = game_with(4, 2);
    let n = g.players[2].hand.len();
    let w = hand(&mut g, 0, "Thought-Stalker Warlock");
    cast_with(&mut g, w, pick(vec![Target::Player(2)]));
    assert_eq!(g.players[2].hand.len(), n - 1, "they discard a card");
    // After they lose life: you choose a nonland card (their only one), and they discard it.
    let spell = hand(&mut g, 2, "Lightning Bolt");
    bolt(&mut g, 0, Target::Player(2));
    let w = hand(&mut g, 0, "Thought-Stalker Warlock");
    cast_with(&mut g, w, pick(vec![Target::Player(2)]));
    assert_eq!(zone(&g, spell), Zone::Graveyard);
    assert_eq!(g.players[2].hand.len(), n - 1, "only that card");
}

#[test]
fn bulwark_ox_counters_only_when_it_attacks_saddled() {
    supported("Bulwark Ox");
    let mut g = game_with(2, 0);
    let ox = put(&mut g, 0, "Bulwark Ox");
    let lions = put(&mut g, 0, "Savannah Lions");
    turn_of(&mut g, 3, 0);
    // Unsaddled: no trigger.
    attack_seat(&mut g, &[ox], 1);
    assert_eq!(counters(&g, ox) + counters(&g, lions), 0);
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::ActivateWith(ox, 1, lions));
    run(&mut g, first);
    assert!(g.objects[lions.0 as usize].tapped);
    attack_seat(&mut g, &[ox], 1);
    assert_eq!(counters(&g, ox) + counters(&g, lions), 1);
    // The sacrifice: creatures you control with counters gain hexproof and indestructible.
    act(&mut g, Action::Activate(ox, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, ox), Zone::Graveyard);
    if counters(&g, lions) == 1 {
        assert!(g.keywords(lions).has(Keywords::INDESTRUCTIBLE));
    }
}

/// 4 seats: seat 2's creature dies and seat 2 amasses; your own creature also draws you a card.
#[test]
fn azog_makes_the_destroyed_creatures_controller_amass() {
    supported("Azog, Moria's Ruin");
    let mut g = game_with(4, 2);
    let dread = put(&mut g, 2, "Colossal Dreadmaw");
    let a = hand(&mut g, 0, "Azog, Moria's Ruin");
    let n = g.players[0].hand.len();
    cast_with(&mut g, a, pick(vec![Target::Object(dread)]));
    assert_eq!(zone(&g, dread), Zone::Graveyard);
    let army: Vec<ObjId> = g.permanents(2).filter(|&x| g.has_subtype(x, "Army")).collect();
    assert_eq!(army.len(), 1);
    assert!(g.has_subtype(army[0], "Goblin"));
    assert_eq!(counters(&g, army[0]), 6);
    assert_eq!(g.permanents(0).filter(|&x| g.has_subtype(x, "Army")).count(), 0);
    assert_eq!(g.players[0].hand.len(), n - 1, "not yours: no card");
    // Your own creature: you amass and draw.
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a2 = hand(&mut g, 0, "Azog, Moria's Ruin");
    let n = g.players[0].hand.len();
    cast_with(&mut g, a2, pick(vec![Target::Object(bears)]));
    let army: Vec<ObjId> = g.permanents(0).filter(|&x| g.has_subtype(x, "Army")).collect();
    assert_eq!(army.len(), 1);
    assert_eq!(counters(&g, army[0]), 2);
    assert_eq!(g.players[0].hand.len(), n, "cast one, drew one");
}

#[test]
fn every_lane_w5_stdm1_card_is_supported() {
    for name in bolt_cards::scripts::W5_STDM1_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Petrified Hamlet: [needs:choice] the land-card name is chosen from every name, not from cards in the game.
    // Outrageous Robbery: [needs:zone-cast] another player's face-down exiled cards, played with mana of any type.
    // Theorist's Sanctum: [needs:choice] behold a Jace: the engine would pick the card beheld.
    // Superior Spider-Man: [needs:copy] a copy of a graveyard card with its own name and a 4/4 body.
    // Tablet of Discovery: [needs:zone-cast] mill-then-play this turn, and instant/sorcery-only mana.
    // Kaito, Bane of Nightmares: [needs:other] a planeswalker that's a creature during your turn; emblem.
    // Magda, the Hoardmaster: [needs:token=4/4 red Scorpion Dragon creature token with flying and haste].
    // Ancient Vendetta: [needs:choice] a card name chosen from every name.
    // Elusive Otter // Grove's Bounty: [needs:other] distribute X +1/+1 counters among any number of targets.
    // Doomsday Excruciator: [needs:other] each library exiled face down down to its bottom six.
    // Nowhere to Run: [needs:other] targeting through hexproof and ward for one player's spells and abilities.
    // Cruelclaw's Heist: [needs:zone-cast][needs:choice] cast a card chosen from a revealed hand.
    // Oildeep Gearhulk: [needs:choice] may choose a card from a looked-at hand; "if you do".
    // Kíli the Resourceful: [needs:keyword-trigger] storied; a free first equip each turn.
    // Dwalin, Weaponmaster: [needs:counters] hone counters on Equipment.
    // Arachne, Psionic Weaver: [needs:cost][needs:choice] web-slinging; a card type named after a look.
    // Zoraline, Cosmos Caller: [needs:other] "you may pay {W}{B} and 2 life. When you do" (no mana-and-life reflexive).
    // Ral Zarek, Guest Lecturer: [needs:choice] surveil order.
    // Bringer of the Last Gift: [needs:other] mass sacrifice then return the cards not put there this way.
    // The End: [needs:other] search graveyard, hand and library for same-name cards.
    // Emptiness: [needs:cost] colours spent to cast it.
    // Head of the Hunt: [needs:choice] with two opponents' exile replacements, the affected player picks
    //   which applies (and whose "when you do" Wolf comes), mid zone change.
}

#[test]
fn only_lane_w5_stdm1_cards_use_the_stdm1_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_STDM1_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_stdm1 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.mana_ext.w3c_d,
                    f.enters_counters,
                    f.omen
                );
                s.contains("LaneW5cStdm1") || s.contains("W5cStdm1(")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane stdm1's pieces",
                d.name
            );
        }
    }
}
