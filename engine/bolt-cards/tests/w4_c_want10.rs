//! Engine lane want10: Classes, a Case and other single cards (bolt-core game/w4c_want10.rs).
//! Helpers from tests/w4_c_defender.rs.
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

fn at(id: ObjId) -> Target {
    Target::Object(id)
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Cards in the graveyards of seats 1, 2 and 3.
fn yards(g: &Game) -> Vec<usize> {
    (1..4).map(|q| g.players[q].graveyard.len()).collect()
}

/// Cards in the hands of seats 1, 2 and 3.
fn hands(g: &Game) -> Vec<usize> {
    (1..4).map(|q| g.players[q].hand.len()).collect()
}

/// Seat 0 attacks: each creature the player given. The attack triggers are on the stack after.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in attacks {
        let a = if g.n_players() == 2 {
            Action::Attack(c)
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Passes (no blocks) until something is on the stack: a combat damage trigger, say.
fn until_stack(g: &mut Game) {
    advance(g, |g| {
        !g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(g.pending, Pending::Priority(0));
}

/// Seat 0 casts the instant `name` at `to` and only it resolves: what was on the stack stays.
fn respond(g: &mut Game, name: &str, to: ObjId) {
    assert_eq!(g.pending, Pending::Priority(0));
    let below = g.items.len();
    assert!(below > 0, "nothing to respond to");
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    act(g, Action::Target(at(to)));
    while g.items.len() > below {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), below, "{name} resolved alone");
}

/// To seat 0's second main phase without blocks, the first legal answer to anything asked.
fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2);
}

fn to_attacks(g: &mut Game, p: usize) {
    advance(g, |g| {
        g.active == p && matches!(g.pending, Pending::DeclareAttackers(_))
    });
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// A nonland card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// `run`, choosing player `q` wherever one can be chosen.
fn choosing(q: usize) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let a = Action::ChoosePlayer(q);
        if l.contains(&a) {
            a
        } else {
            l[0]
        }
    }
}

fn block(g: &mut Game, blocker: ObjId, attacker: ObjId) {
    act(g, Action::Block { blocker, attacker });
}

fn to_blocks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(g, Action::PassPriority);
    }
}

/// The definition number of the token called `name`.
fn token_def(name: &str) -> usize {
    let s = set("CMD").unwrap();
    (0..s.defs.len())
        .find(|&i| s.defs[i].token && s.defs[i].name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
}

/// A token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, token_def(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

fn keyword(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

/// Seat 0's untapped lands again, so that each cost is counted from nothing.
fn untap_all(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

#[test]
fn every_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_WANT10_SCRIPTED {
        supported(name);
    }
}

// ---- Amphibian Downpour ----

#[test]
fn amphibian_downpour_and_its_storm_copy_each_make_a_frog() {
    let mut g = multi(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(3)]));
    let downpour = hand(&mut g, 0, "Amphibian Downpour");
    act(&mut g, Action::Cast(downpour));
    act(&mut g, Action::Target(at(bears)));
    run(&mut g, pick(vec![at(angel)])); // the copy's new target
    for x in [bears, angel] {
        assert_eq!((g.power(x), g.toughness(x)), (1, 1));
        assert_eq!(g.colors_of(x), [false, true, false, false, false]);
        assert!(g.has_subtype(x, "Frog"));
        assert!(!keyword(&g, x, Keywords::FLYING));
    }
    assert!(!g.has_subtype(angel, "Angel") && !g.has_subtype(bears, "Bear"));
    let copies = tokens(&g, 0, "Amphibian Downpour");
    assert_eq!(
        copies.len(),
        1,
        "one spell was cast before it; the copy is a token"
    );
    assert_eq!(g.obj(copies[0]).attached_to.map(|a| a.0), Some(angel));
    assert_eq!(g.obj(downpour).attached_to.map(|a| a.0), Some(bears));
}

// ---- Artist's Talent ----

#[test]
fn artists_talent_may_discard_to_draw_for_a_noncreature_spell() {
    let mut g = game2();
    put(&mut g, 0, "Artist's Talent");
    let spare = hand(&mut g, 0, "Ornithopter");
    let shock = hand(&mut g, 0, "Shock");
    let library = g.players[0].library.len();
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, |g| {
        let discard = Action::Discard(spare);
        if legal(g, discard) {
            discard
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(zone(&g, spare), Zone::Graveyard);
    assert_eq!(g.players[0].library.len(), library - 1);
    // Declined: nothing is discarded or drawn.
    let shock = hand(&mut g, 0, "Shock");
    let (library, cards) = (g.players[0].library.len(), g.players[0].hand.len());
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, no_or_first);
    assert_eq!(g.players[0].library.len(), library);
    assert_eq!(g.players[0].hand.len(), cards - 1);
    // A creature spell doesn't trigger it.
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    assert_eq!(g.items.len() + g.triggered.len(), 1);
}

#[test]
fn artists_talent_level_two_discounts_noncreature_spells() {
    let mut g = game2();
    let talent = put(&mut g, 0, "Artist's Talent");
    let first = hand(&mut g, 0, "Divination");
    cast_with(&mut g, first, no_or_first);
    assert_eq!(tapped_lands(&g, 0), 3, "level 1: no discount");
    untap_all(&mut g, 0);
    act(&mut g, Action::Activate(talent, 0));
    settle(&mut g);
    assert_eq!((g.class_level(talent), tapped_lands(&g, 0)), (2, 3));
    untap_all(&mut g, 0);
    let second = hand(&mut g, 0, "Divination");
    cast_with(&mut g, second, no_or_first);
    assert_eq!(tapped_lands(&g, 0), 2);
    untap_all(&mut g, 0);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first_action);
    assert_eq!(tapped_lands(&g, 0), 2, "a creature spell costs what it did");
}

fn first_action(g: &Game) -> Action {
    g.legal_actions()[0]
}

#[test]
fn artists_talent_level_three_adds_two_noncombat_damage_to_opponents() {
    let mut g = multi(4);
    let talent = put(&mut g, 0, "Artist's Talent");
    let mine = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 2, "Serra Angel");
    let shock_at = |g: &mut Game, t: Target| {
        let shock = hand(g, 0, "Shock");
        act(g, Action::Cast(shock));
        act(g, Action::Target(t));
        run(g, no_or_first);
    };
    g.objects[talent.0 as usize].class_level = 2;
    shock_at(&mut g, Target::Player(2));
    assert_eq!(life(&g), [40, 40, 38, 40], "not before level 3");
    g.objects[talent.0 as usize].class_level = 3;
    shock_at(&mut g, Target::Player(2));
    assert_eq!(life(&g), [40, 40, 34, 40]);
    shock_at(&mut g, Target::Player(0));
    assert_eq!(life(&g), [38, 40, 34, 40], "you aren't an opponent");
    shock_at(&mut g, at(mine));
    assert_eq!(zone(&g, mine), Zone::Battlefield, "2 damage to your own 4/4");
    shock_at(&mut g, at(theirs));
    assert_eq!(zone(&g, theirs), Zone::Graveyard, "4 damage to theirs");
    // Combat damage isn't changed.
    attack(&mut g, &[(mine, 2)]);
    to_main2(&mut g);
    assert_eq!(life(&g), [38, 40, 30, 40]);
}

// ---- Bag of Holding ----

#[test]
fn bag_of_holding_keeps_discarded_cards_and_gives_them_back() {
    let mut g = game2();
    let bag = put(&mut g, 0, "Bag of Holding");
    let kept = hand(&mut g, 0, "Ornithopter");
    let elsewhere = g.add_card(0, cid("Memnite"), Zone::Exile);
    act(&mut g, Action::Activate(bag, 0));
    run(&mut g, |g| {
        let discard = Action::Discard(kept);
        if legal(g, discard) {
            discard
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, kept), Zone::Exile);
    untap_all(&mut g, 0);
    act(&mut g, Action::Activate(bag, 1));
    assert_eq!(zone(&g, bag), Zone::Graveyard, "sacrificed as a cost");
    settle(&mut g);
    assert_eq!(zone(&g, kept), Zone::Hand);
    assert_eq!(zone(&g, elsewhere), Zone::Exile, "only what it exiled itself");
}

#[test]
fn bag_of_holding_that_returned_has_forgotten_the_old_cards() {
    let mut g = game2();
    let bag = put(&mut g, 0, "Bag of Holding");
    let kept = hand(&mut g, 0, "Ornithopter");
    act(&mut g, Action::Activate(bag, 0));
    run(&mut g, |g| {
        let discard = Action::Discard(kept);
        if legal(g, discard) {
            discard
        } else {
            first(g)
        }
    });
    g.objects[bag.0 as usize].zcc += 2; // it left and came back: a new object (CR 400.7)
    untap_all(&mut g, 0);
    act(&mut g, Action::Activate(bag, 1));
    settle(&mut g);
    assert_eq!(zone(&g, kept), Zone::Exile);
}

// ---- Breaker of Creation ----

#[test]
fn breaker_of_creation_gains_life_as_it_is_cast() {
    let mut g = game_with(2, 2); // ten colorless lands
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Grizzly Bears"); // green
    put(&mut g, 1, "Sol Ring");
    let breaker = hand(&mut g, 0, "Breaker of Creation");
    act(&mut g, Action::Cast(breaker));
    while zone(&g, breaker) == Zone::Stack && g.players[0].life == 40 {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(
        zone(&g, breaker),
        Zone::Stack,
        "the trigger resolves before the spell"
    );
    assert_eq!(life(&g), [51, 40], "ten lands and a Sol Ring");
}

#[test]
fn breaker_of_creation_has_hexproof_from_colors_only() {
    let mut g = multi(4);
    let breaker = put(&mut g, 2, "Breaker of Creation");
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    assert!(!object_targets(&g).contains(&breaker));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    let obelisk = put(&mut g, 0, "Unstable Obelisk");
    act(&mut g, Action::Activate(obelisk, 0));
    assert!(
        object_targets(&g).contains(&breaker),
        "a colorless source may target it"
    );
}

#[test]
fn breaker_of_creation_can_be_targeted_by_its_controller() {
    let mut g = game2();
    let breaker = put(&mut g, 0, "Breaker of Creation");
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    assert!(object_targets(&g).contains(&breaker));
}

#[test]
fn breaker_of_creation_annihilates_the_defending_player_only() {
    let mut g = multi(4);
    let breaker = put(&mut g, 0, "Breaker of Creation");
    let before: Vec<usize> = (0..4).map(|q| g.permanents(q).count()).collect();
    attack(&mut g, &[(breaker, 2)]);
    settle(&mut g);
    let after: Vec<usize> = (0..4).map(|q| g.permanents(q).count()).collect();
    assert_eq!(after, [before[0], before[1], before[2] - 2, before[3]]);
}

// ---- Campsite Cuisine ----

#[test]
fn campsite_cuisine_makes_food_for_itself_and_your_legendary_creatures() {
    let mut g = multi(4);
    let cuisine = hand(&mut g, 0, "Campsite Cuisine");
    cast_with(&mut g, cuisine, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 1, "not legendary");
    let torbran = hand(&mut g, 0, "Torbran, Thane of Red Fell");
    cast_with(&mut g, torbran, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 2);
    untap_all(&mut g, 0);
    let skull = hand(&mut g, 0, "Crystal Skull, Isu Spyglass");
    cast_with(&mut g, skull, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 2, "legendary, but no creature");
    turn_of(&mut g, 4, 1);
    let theirs = hand(&mut g, 1, "Torbran, Thane of Red Fell");
    cast_with(&mut g, theirs, first);
    assert_eq!(zone(&g, theirs), Zone::Battlefield);
    let foods: Vec<usize> = (0..4).map(|q| tokens(&g, q, "Food").len()).collect();
    assert_eq!(foods, [2, 0, 0, 0], "not yours");
}

/// Seat 0 with a Campsite Cuisine and two Foods.
fn cuisine_table() -> (Game, Vec<ObjId>) {
    let mut g = multi(4);
    let cuisine = hand(&mut g, 0, "Campsite Cuisine");
    cast_with(&mut g, cuisine, first);
    let torbran = hand(&mut g, 0, "Torbran, Thane of Red Fell");
    cast_with(&mut g, torbran, first);
    let foods = tokens(&g, 0, "Food");
    assert_eq!(foods.len(), 2);
    (g, foods)
}

#[test]
fn campsite_cuisine_sacrifices_x_foods_for_up_to_x_attackers() {
    let (mut g, foods) = cuisine_table();
    let crew: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let home = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(crew[0], 2), (crew[1], 2), (crew[2], 3)]);
    let mut eaten = foods.clone();
    let mut fed = vec![crew[0], crew[2]];
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(at(home))), "attacking creatures only");
        if let Some(i) = eaten.iter().position(|&f| l.contains(&Action::Pick(f))) {
            return Action::Pick(eaten.remove(i));
        }
        if let Some(i) = fed.iter().position(|&c| l.contains(&Action::Target(at(c)))) {
            return Action::Target(at(fed.remove(i)));
        }
        no_or_first(g)
    });
    assert!(tokens(&g, 0, "Food").is_empty());
    for c in [crew[0], crew[2]] {
        assert_eq!((g.power(c), g.toughness(c)), (5, 5));
        assert!(keyword(&g, c, Keywords::TRAMPLE) && keyword(&g, c, Keywords::INDESTRUCTIBLE));
    }
    assert_eq!(g.power(crew[1]), 2, "two Foods, two creatures");
}

#[test]
fn campsite_cuisine_one_food_reaches_one_attacker() {
    let (mut g, foods) = cuisine_table();
    let crew: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    attack(&mut g, &[(crew[0], 2), (crew[1], 2)]);
    let mut picked = false;
    let mut targeted = 0;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if !picked && l.contains(&Action::Pick(foods[0])) {
            picked = true;
            return Action::Pick(foods[0]);
        }
        if picked && l.contains(&Action::Pick(foods[1])) {
            return Action::No; // no more
        }
        let a = l
            .iter()
            .copied()
            .find(|a| matches!(a, Action::Target(_)))
            .unwrap_or(l[0]);
        targeted += usize::from(matches!(a, Action::Target(_)));
        a
    });
    assert_eq!(targeted, 1);
    assert_eq!(tokens(&g, 0, "Food"), [foods[1]]);
    assert_eq!(g.power(crew[0]) + g.power(crew[1]), 7);
}

#[test]
fn campsite_cuisine_may_sacrifice_nothing() {
    let (mut g, foods) = cuisine_table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(bears, 2)]);
    run(&mut g, no_or_first);
    assert_eq!(tokens(&g, 0, "Food"), foods);
    assert_eq!(g.power(bears), 2);
}

// ---- Case of the Locked Hothouse ----

#[test]
fn case_of_the_locked_hothouse_allows_another_land() {
    let mut g = game2();
    let lands: Vec<ObjId> = (0..3).map(|_| hand(&mut g, 0, "Forest")).collect();
    put(&mut g, 0, "Case of the Locked Hothouse");
    act(&mut g, Action::PlayLand(lands[0]));
    act(&mut g, Action::PlayLand(lands[1]));
    assert!(!legal(&g, Action::PlayLand(lands[2])), "one more, not two");
}

#[test]
fn case_of_the_locked_hothouse_solves_with_seven_lands_and_opens_the_library() {
    let mut g = game_with(4, 1); // five lands each
    let case = put(&mut g, 0, "Case of the Locked Hothouse");
    put(&mut g, 0, "Forest");
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    assert!(!legal(&g, Action::Cast(bears)), "unsolved");
    turn_of(&mut g, 4, 1);
    assert!(g.obj(case).class_level < 2, "six lands");
    put(&mut g, 0, "Forest");
    turn_of(&mut g, 5, 2);
    assert!(g.obj(case).class_level < 2, "your end step only");
    turn_of(&mut g, 7, 0);
    turn_of(&mut g, 8, 1);
    assert_eq!(g.obj(case).class_level, 2);
    turn_of(&mut g, 11, 0);
    let forest = on_top(&mut g, 0, "Forest");
    assert!(legal(&g, Action::PlayLand(forest)));
    let shock = on_top(&mut g, 0, "Shock");
    assert!(
        !legal(&g, Action::Cast(shock)),
        "neither a creature nor an enchantment"
    );
    let ring = on_top(&mut g, 0, "Sol Ring");
    assert!(!legal(&g, Action::Cast(ring)));
    let anthem = on_top(&mut g, 0, "Glorious Anthem");
    assert!(legal(&g, Action::Cast(anthem)));
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    assert!(legal(&g, Action::Cast(bears)));
    cast_with(&mut g, bears, first);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
}

/// CR 709.5a: both doors of a Room are enchantment spells.
#[test]
fn case_of_the_locked_hothouse_opens_either_door_of_a_room() {
    const ROOM: &str = "Dazzling Theater // Prop Room";
    for n in [2, 4] {
        let mut g = multi(n);
        let case = put(&mut g, 0, "Case of the Locked Hothouse");
        let room = on_top(&mut g, 0, ROOM);
        assert!(!legal(&g, Action::CastOmen(room)), "unsolved");
        g.objects[case.0 as usize].class_level = 2;
        assert!(legal(&g, Action::Cast(room)));
        act(&mut g, Action::CastOmen(room));
        settle(&mut g);
        assert_eq!(zone(&g, room), Zone::Battlefield);
        assert_eq!(tapped_lands(&g, 0), 3, "Prop Room's {{2}}{{W}}");
        untap_all(&mut g, 0);
        let giant = on_top(&mut g, 0, "Realm-Cloaked Giant // Cast Off");
        assert!(legal(&g, Action::Cast(giant)));
        assert!(!legal(&g, Action::CastOmen(giant)), "that half is a sorcery");
    }
}

// ---- Crystal Skull, Isu Spyglass ----

#[test]
fn crystal_skull_plays_historic_cards_from_the_top() {
    let mut g = game2();
    let skull = put(&mut g, 0, "Crystal Skull, Isu Spyglass");
    let forest = on_top(&mut g, 0, "Forest");
    assert!(!legal(&g, Action::PlayLand(forest)));
    let boseiju = on_top(&mut g, 0, "Boseiju, Who Endures");
    assert!(legal(&g, Action::PlayLand(boseiju)), "a legendary land");
    let saga = on_top(&mut g, 0, "Urza's Saga");
    assert!(legal(&g, Action::PlayLand(saga)), "a Saga land");
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    assert!(!legal(&g, Action::Cast(bears)));
    let torbran = on_top(&mut g, 0, "Torbran, Thane of Red Fell");
    assert!(legal(&g, Action::Cast(torbran)), "legendary");
    let ring = on_top(&mut g, 0, "Sol Ring");
    assert!(!legal(&g, Action::Cast(torbran)), "the top card only");
    cast_with(&mut g, ring, first);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
    act(&mut g, Action::TapForMana(skull, 1));
    assert!(g.obj(skull).tapped);
    assert_eq!(g.players[0].pool.len(), 1);
}

// ---- Defiler of Dreams ----

#[test]
fn defiler_of_dreams_pays_life_for_blue_and_draws() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Defiler of Dreams");
        let library = g.players[0].library.len();
        let guard = hand(&mut g, 0, "Maritime Guard"); // {1}{U}
        act(&mut g, Action::Cast(guard));
        assert_eq!(g.pending, Pending::Decide(0));
        assert!(legal(&g, Action::Yes) && legal(&g, Action::No));
        act(&mut g, Action::Yes);
        assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (38, 1));
        settle(&mut g);
        assert_eq!(zone(&g, guard), Zone::Battlefield);
        assert_eq!(g.players[0].library.len(), library - 1);
        untap_all(&mut g, 0);
        let second = hand(&mut g, 0, "Maritime Guard");
        cast_with(&mut g, second, no_or_first);
        assert_eq!(
            (g.players[0].life, tapped_lands(&g, 0)),
            (38, 2),
            "the life is optional"
        );
        assert_eq!(g.players[0].library.len(), library - 2);
        // Asked again for the next spell.
        untap_all(&mut g, 0);
        let third = hand(&mut g, 0, "Maritime Guard");
        act(&mut g, Action::Cast(third));
        act(&mut g, Action::Yes);
        assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (36, 1));
    }
}

/// Casting `card` with `a` asks nothing about life.
fn not_asked(g: &mut Game, a: Action) {
    let life = g.players[0].life;
    act(g, a);
    assert!(!matches!(g.pending, Pending::Decide(_)), "{:?}", g.decision);
    settle(g);
    assert_eq!(g.players[0].life, life);
    untap_all(g, 0);
}

#[test]
fn defiler_of_dreams_leaves_other_spells_alone() {
    let mut g = game2();
    put(&mut g, 0, "Defiler of Dreams");
    let library = g.players[0].library.len();
    let opt = hand(&mut g, 0, "Counterspell");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears)); // not blue
    act(&mut g, Action::Cast(opt)); // not a permanent spell
    assert!(matches!(g.pending, Pending::ChooseTarget(0)));
    act(&mut g, Action::Target(at(bears)));
    settle(&mut g);
    assert_eq!((g.players[0].life, g.players[0].library.len()), (40, library));
    untap_all(&mut g, 0);
    let guard = hand(&mut g, 0, "Maritime Guard");
    g.players[0].life = 1;
    not_asked(&mut g, Action::Cast(guard)); // 2 life can't be paid
    g.players[0].life = 40;
    let face_down = hand(&mut g, 0, "Willbender");
    // A colorless 2/2 spell (CR 708.2a).
    not_asked(&mut g, Action::CastAlternative(face_down));
    // Defiler of Vigor beside it works as it did, for green ones.
    put(&mut g, 0, "Defiler of Vigor");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastAlternative(bears));
    assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (38, 1));
}

#[test]
fn defiler_of_dreams_works_only_for_its_controller() {
    let mut g = multi(4);
    put(&mut g, 2, "Defiler of Dreams");
    let guard = hand(&mut g, 0, "Maritime Guard");
    let before = hands(&g);
    not_asked(&mut g, Action::Cast(guard));
    assert_eq!(hands(&g), before);
    turn_of(&mut g, 5, 2);
    let guard = hand(&mut g, 2, "Maritime Guard");
    act(&mut g, Action::Cast(guard));
    assert_eq!(g.pending, Pending::Decide(2));
    act(&mut g, Action::Yes);
    assert_eq!((g.players[2].life, tapped_lands(&g, 2)), (38, 1));
}

/// CR 601.2b: X is the player's choice, whether or not the life is paid.
#[test]
fn defiler_of_dreams_leaves_x_to_the_player() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Defiler of Dreams");
        let owl = hand(&mut g, 0, "Wan Shi Tong, Librarian"); // {X}{U}{U}
        act(&mut g, Action::CastX(owl, 3));
        act(&mut g, Action::Yes);
        assert_eq!(g.pending, Pending::Priority(0), "one Defiler, one payment");
        assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (38, 4));
        settle(&mut g);
        assert_eq!(g.obj(owl).counters, 3);
    }
}

/// CR 118.8a: any number of additional costs.
#[test]
fn two_defilers_of_dreams_take_two_payments() {
    let mut g = multi(4);
    put(&mut g, 0, "Defiler of Dreams");
    put(&mut g, 0, "Defiler of Dreams");
    let owl = hand(&mut g, 0, "Wan Shi Tong, Librarian");
    act(&mut g, Action::CastX(owl, 2));
    act(&mut g, Action::Yes);
    assert_eq!(g.pending, Pending::Decide(0));
    act(&mut g, Action::Yes);
    assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (36, 2));
    settle(&mut g);
    untap_all(&mut g, 0);
    // One {U} in the cost: the second payment would save nothing.
    let guard = hand(&mut g, 0, "Maritime Guard");
    act(&mut g, Action::Cast(guard));
    act(&mut g, Action::Yes);
    assert_eq!(g.pending, Pending::Priority(0));
    assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (34, 1));
}

#[test]
fn defiler_of_dreams_can_be_what_makes_a_spell_affordable() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Plains");
    let guard = hand(&mut g, 0, "Maritime Guard");
    assert!(!legal(&g, Action::Cast(guard)));
    put(&mut g, 0, "Defiler of Dreams");
    act(&mut g, Action::Cast(guard)); // {1}, and 2 life for the {U}
    assert_eq!(g.legal_actions(), [Action::Yes], "it can't be cast without");
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert_eq!(zone(&g, guard), Zone::Battlefield);
    assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (38, 1));
}

/// CR 118.9d: additional costs apply to an alternative cost too.
#[test]
fn defiler_of_dreams_goes_with_alternative_costs() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Defiler of Dreams");
        let drifter = hand(&mut g, 0, "Mulldrifter");
        act(&mut g, Action::CastAlternative(drifter)); // evoke {2}{U}
        act(&mut g, Action::Yes);
        assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (38, 2));
        settle(&mut g);
        assert_eq!(zone(&g, drifter), Zone::Graveyard, "evoked");
        untap_all(&mut g, 0);
        // Fist of Suns keeps its own offer: {W}{U}{B}{R}{G}, here without the {U}.
        put(&mut g, 0, "Fist of Suns");
        let guard = hand(&mut g, 0, "Maritime Guard");
        act(&mut g, Action::CastAlternative(guard));
        act(&mut g, Action::Yes);
        assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (36, 4));
        settle(&mut g);
        untap_all(&mut g, 0);
        // Both Defilers for a green and blue spell.
        put(&mut g, 0, "Defiler of Vigor");
        let oracle = hand(&mut g, 0, "Coiling Oracle"); // {G}{U}
        act(&mut g, Action::CastAlternative(oracle)); // Defiler of Vigor's 2 life for {G}
        act(&mut g, Action::Yes);
        assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (32, 0));
    }
}

// ---- Dragon's Rage Channeler ----

#[test]
fn dragons_rage_channeler_surveils_for_noncreature_spells() {
    let mut g = game2();
    put(&mut g, 0, "Dragon's Rage Channeler");
    let top = on_top(&mut g, 0, "Grizzly Bears");
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, yes_or_first);
    assert_eq!(zone(&g, top), Zone::Graveyard);
}

#[test]
fn dragons_rage_channeler_with_delirium_grows_flies_and_must_attack() {
    for n in [2, 4] {
        let mut g = multi(n);
        let drc = put(&mut g, 0, "Dragon's Rage Channeler");
        for name in ["Shock", "Divination", "Memnite"] {
            graveyard(&mut g, 0, name); // instant, sorcery, artifact and creature
        }
        assert_eq!((g.power(drc), g.toughness(drc)), (3, 3));
        assert!(keyword(&g, drc, Keywords::FLYING));
        to_attacks(&mut g, 0);
        assert!(!legal(&g, Action::FinishAttacks), "{n} players: it has to attack");
        let a = if n == 2 {
            Action::Attack(drc)
        } else {
            Action::AttackPlayer(drc, 2)
        };
        act(&mut g, a);
        assert!(legal(&g, Action::FinishAttacks));
    }
}

#[test]
fn dragons_rage_channeler_without_delirium_is_a_plain_one_one() {
    let mut g = game2();
    let drc = put(&mut g, 0, "Dragon's Rage Channeler");
    graveyard(&mut g, 0, "Shock");
    graveyard(&mut g, 0, "Memnite");
    assert_eq!((g.power(drc), g.toughness(drc)), (1, 1));
    assert!(!keyword(&g, drc, Keywords::FLYING));
    to_attacks(&mut g, 0);
    assert!(legal(&g, Action::FinishAttacks));
}

// ---- Druid Class ----

#[test]
fn druid_class_levels_one_and_two() {
    let mut g = game2();
    let class = put(&mut g, 0, "Druid Class");
    let lands: Vec<ObjId> = (0..3).map(|_| hand(&mut g, 0, "Forest")).collect();
    act(&mut g, Action::PlayLand(lands[0]));
    settle(&mut g);
    assert_eq!(g.players[0].life, 41);
    assert!(!legal(&g, Action::PlayLand(lands[1])), "level 1: one land");
    act(&mut g, Action::Activate(class, 0));
    settle(&mut g);
    act(&mut g, Action::PlayLand(lands[1]));
    settle(&mut g);
    assert_eq!(g.players[0].life, 42);
    assert!(!legal(&g, Action::PlayLand(lands[2])));
}

#[test]
fn druid_class_level_three_makes_a_land_as_big_as_your_lands() {
    let mut g = game_with(2, 2); // ten lands each
    let class = put(&mut g, 0, "Druid Class");
    g.objects[class.0 as usize].class_level = 2;
    let land = put(&mut g, 0, "Ghost Quarter");
    let theirs = put(&mut g, 1, "Ghost Quarter");
    act(&mut g, Action::Activate(class, 1));
    run(&mut g, |g| {
        assert!(!legal(g, Action::Target(at(theirs))), "a land you control");
        pick(vec![at(land)])(g)
    });
    let t = g.types_of(land);
    assert!(t.creature && t.land);
    assert!(keyword(&g, land, Keywords::HASTE));
    assert_eq!((g.power(land), g.toughness(land)), (11, 11));
    put(&mut g, 0, "Forest");
    assert_eq!(
        (g.power(land), g.toughness(land)),
        (12, 12),
        "it counts again and again"
    );
    put(&mut g, 1, "Forest");
    assert_eq!(g.power(land), 12, "your lands only");
    // It lasts: next turn it's still a creature.
    turn_of(&mut g, 5, 0);
    assert_eq!(g.power(land), 12);
}

/// CR 613.7: of two effects that set its size, the later one.
#[test]
fn druid_classs_land_takes_the_size_of_a_later_effect() {
    for n in [2, 4] {
        let mut g = game_with(n, 3); // fifteen lands each
        let class = put(&mut g, 0, "Druid Class");
        g.objects[class.0 as usize].class_level = 2;
        let land = put(&mut g, 0, "Ghost Quarter");
        act(&mut g, Action::Activate(class, 1));
        run(&mut g, pick(vec![at(land)]));
        assert_eq!((g.power(land), g.toughness(land)), (16, 16));
        untap_all(&mut g, 0);
        // "Put four +1/+1 counters on target land you control. It becomes a 0/0 Elemental creature"
        let titania = put(&mut g, 0, "Titania, Gaea Incarnate");
        act(&mut g, Action::Activate(titania, 0));
        run(&mut g, pick(vec![at(land)]));
        assert_eq!((g.power(land), g.toughness(land)), (4, 4));
        untap_all(&mut g, 0);
        // A second Druid Class after that: as big as your lands again.
        let class = put(&mut g, 0, "Druid Class");
        g.objects[class.0 as usize].class_level = 2;
        act(&mut g, Action::Activate(class, 1));
        run(&mut g, pick(vec![at(land)]));
        assert_eq!((g.power(land), g.toughness(land)), (20, 20));
    }
}

#[test]
fn druid_classs_level_three_after_an_earthbend_sets_the_size() {
    let mut g = game_with(2, 2);
    let land = put(&mut g, 0, "Ghost Quarter");
    let cub = hand(&mut g, 0, "Badgermole Cub"); // earthbend 1
    cast_with(&mut g, cub, pick(vec![at(land)]));
    assert_eq!((g.power(land), g.toughness(land)), (1, 1));
    untap_all(&mut g, 0);
    let class = put(&mut g, 0, "Druid Class");
    g.objects[class.0 as usize].class_level = 2;
    act(&mut g, Action::Activate(class, 1));
    run(&mut g, pick(vec![at(land)]));
    assert_eq!((g.power(land), g.toughness(land)), (12, 12));
}

// ---- Elspeth Conquers Death ----

#[test]
fn elspeth_conquers_death_exiles_taxes_and_returns() {
    let mut g = multi(4);
    let small = put(&mut g, 2, "Grizzly Bears");
    let angel = put(&mut g, 2, "Serra Angel");
    let mine = put(&mut g, 0, "Serra Angel");
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    let saga = hand(&mut g, 0, "Elspeth Conquers Death");
    act(&mut g, Action::Cast(saga));
    run(&mut g, |g| {
        let t = object_targets(g);
        assert!(!t.contains(&small) && !t.contains(&mine));
        pick(vec![at(angel)])(g)
    });
    assert_eq!(zone(&g, angel), Zone::Exile);
    // Chapter II on seat 0's next turn.
    turn_of(&mut g, 7, 0);
    let own = hand(&mut g, 0, "Shock");
    cast_with(&mut g, own, pick(vec![Target::Player(1)]));
    assert_eq!(tapped_lands(&g, 0), 1, "yours cost what they did");
    for (turn, q) in [(8, 1), (9, 2), (10, 3)] {
        turn_of(&mut g, turn, q);
        let shock = hand(&mut g, q, "Shock");
        cast_with(&mut g, shock, pick(vec![Target::Player(q)]));
        assert_eq!(tapped_lands(&g, q), 3, "seat {q}");
        untap_all(&mut g, q);
        let bears = hand(&mut g, q, "Grizzly Bears");
        cast_with(&mut g, bears, first);
        assert_eq!(tapped_lands(&g, q), 2, "a creature spell");
    }
    // Chapter III: the tax is over, and the Bears are back with the counter chosen.
    advance(&mut g, |g| {
        g.turn == 11 && matches!(g.pending, Pending::ChooseTarget(0))
    });
    assert_eq!(object_targets(&g), [dead]);
    act(&mut g, Action::Target(at(dead)));
    while zone(&g, dead) != Zone::Battlefield {
        act(&mut g, Action::PassPriority);
    }
    assert!(legal(&g, Action::Mode(0)) && legal(&g, Action::Mode(1)));
    act(&mut g, Action::Mode(0)); // a +1/+1 counter
    assert_eq!((g.power(dead), g.toughness(dead)), (3, 3));
    advance(&mut g, |g| {
        g.items.is_empty() && matches!(g.pending, Pending::Priority(0))
    });
    untap_all(&mut g, 2);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(2));
    let shock = hand(&mut g, 2, "Shock");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Player(2)));
    assert_eq!(tapped_lands(&g, 2), 1, "until your next turn");
}

#[test]
fn elspeth_conquers_death_returns_a_planeswalker_with_a_loyalty_counter() {
    let mut g = game2();
    let garruk = graveyard(&mut g, 0, "Garruk Wildspeaker");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    let saga = hand(&mut g, 0, "Elspeth Conquers Death");
    cast_with(&mut g, saga, first);
    turn_of(&mut g, 5, 0);
    advance(&mut g, |g| {
        g.turn == 7 && matches!(g.pending, Pending::ChooseTarget(0))
    });
    let t = object_targets(&g);
    assert!(t.contains(&garruk) && !t.contains(&ring) && !t.contains(&theirs));
    act(&mut g, Action::Target(at(garruk)));
    while zone(&g, garruk) != Zone::Battlefield {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Mode(1));
    assert_eq!(g.obj(garruk).loyalty, 4, "three and one more");
}

/// CR 702.103b: a spell cast bestowed is an Aura spell, not a creature spell.
#[test]
fn elspeth_conquers_death_taxes_a_bestowed_creature_card() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 1, "Serra Angel");
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let saga = hand(&mut g, 0, "Elspeth Conquers Death");
        cast_with(&mut g, saga, first);
        turn_of(&mut g, 3 + n as u32, 0); // chapter II
        turn_of(&mut g, 4 + n as u32, 1);
        let nantuko = hand(&mut g, 1, "Springheart Nantuko"); // {1}{G}, bestow {1}{G}
        cast_with(&mut g, nantuko, first);
        assert_eq!(tapped_lands(&g, 1), 2, "a creature spell");
        untap_all(&mut g, 1);
        let nantuko = hand(&mut g, 1, "Springheart Nantuko");
        act(&mut g, Action::CastAlternative(nantuko));
        run(&mut g, pick(vec![at(theirs)]));
        assert_eq!(tapped_lands(&g, 1), 4);
        assert_eq!(g.obj(nantuko).attached_to.map(|a| a.0), Some(theirs));
    }
}

// ---- Elvish Mariner ----

#[test]
fn elvish_mariner_taps_as_many_as_you_looked_at() {
    let mut g = multi(4);
    put(&mut g, 0, "Elvish Mariner");
    let theirs: Vec<ObjId> = [1, 2, 3]
        .into_iter()
        .map(|q| put(&mut g, q, "Grizzly Bears"))
        .collect();
    let land = g.permanents(2).find(|&x| g.types_of(x).land).unwrap();
    let preordain = hand(&mut g, 0, "Preordain"); // scry 2
    act(&mut g, Action::Cast(preordain));
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(at(land))), "nonland");
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Target(_)))
            .unwrap_or(l[0])
    });
    let tapped = theirs.iter().filter(|&&x| g.obj(x).tapped).count();
    let own = g
        .permanents(0)
        .filter(|&x| !g.types_of(x).land && g.obj(x).tapped)
        .count();
    assert_eq!(tapped + own, 2);
}

#[test]
fn elvish_mariner_scries_as_it_attacks_and_ignores_surveil() {
    let mut g = multi(4);
    let mariner = put(&mut g, 0, "Elvish Mariner");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let consider = hand(&mut g, 0, "Consider"); // surveil 1
    act(&mut g, Action::Cast(consider));
    run(&mut g, pick(vec![at(bears)]));
    assert!(!g.obj(bears).tapped);
    attack(&mut g, &[(mariner, 2)]);
    run(&mut g, pick(vec![at(bears)]));
    assert!(g.obj(bears).tapped);
}

/// How many of the opponents' creatures are tapped once everything has resolved, tapping as many as
/// the Mariner's trigger allows.
fn taps(g: &mut Game, theirs: &[ObjId]) -> usize {
    run(g, |g| {
        let l = g.legal_actions();
        theirs
            .iter()
            .map(|&x| Action::Target(at(x)))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    theirs.iter().filter(|&&x| g.obj(x).tapped).count()
}

/// X is the number of cards looked at (CR 701.22): fewer than N from a small library.
#[test]
fn elvish_mariner_counts_the_cards_there_were() {
    let mut g = multi(4);
    put(&mut g, 0, "Elvish Mariner");
    let theirs: Vec<ObjId> = [1, 2, 3].map(|q| put(&mut g, q, "Grizzly Bears")).to_vec();
    g.players[0].library.truncate(1);
    let preordain = hand(&mut g, 0, "Preordain"); // scry 2
    act(&mut g, Action::Cast(preordain));
    assert_eq!(taps(&mut g, &theirs), 1);
}

/// The two other ways to scry: an effect's own scry X (The Scarab God) and "target player scries X"
/// (Kozilek's Command).
#[test]
fn elvish_mariner_sees_every_kind_of_scry() {
    let mut g = multi(4);
    put(&mut g, 0, "Elvish Mariner");
    put(&mut g, 0, "The Scarab God");
    for _ in 0..2 {
        put(&mut g, 0, "Llanowar Dead"); // Zombies
    }
    advance(&mut g, |g| g.turn == 6 && g.step == Step::Main1);
    let theirs: Vec<ObjId> = [1, 2, 3].map(|q| put(&mut g, q, "Grizzly Bears")).to_vec();
    advance(&mut g, |g| {
        g.turn == 7 && !g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(taps(&mut g, &theirs), 2, "scry 2");

    let mut g = multi(4);
    put(&mut g, 0, "Elvish Mariner");
    let theirs: Vec<ObjId> = [1, 2, 3].map(|q| put(&mut g, q, "Grizzly Bears")).to_vec();
    for _ in 0..2 {
        put(&mut g, 0, "Ghost Quarter"); // {C}
    }
    let command = hand(&mut g, 0, "Kozilek's Command"); // {X}{C}{C}
    let modes: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::CastModal(c, _) if *c == command))
        .collect();
    act(&mut g, modes[0]); // Spawn, and scry X
    act(&mut g, Action::Amount(2));
    let me = Action::Target(Target::Player(0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        std::iter::once(me)
            .chain(theirs.iter().map(|&x| Action::Target(at(x))))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(theirs.iter().filter(|&&x| g.obj(x).tapped).count(), 2);
}

// ---- Golgari Grave-Troll ----

#[test]
fn golgari_grave_troll_counts_creature_cards_and_regenerates() {
    let mut g = game2();
    for name in ["Grizzly Bears", "Memnite", "Serra Angel", "Shock"] {
        graveyard(&mut g, 0, name);
    }
    graveyard(&mut g, 1, "Grizzly Bears");
    let troll = hand(&mut g, 0, "Golgari Grave-Troll");
    cast_with(&mut g, troll, first);
    assert_eq!((g.power(troll), g.toughness(troll)), (3, 3));
    act(&mut g, Action::Activate(troll, 0));
    assert_eq!(g.obj(troll).counters, 2, "a counter is the cost");
    settle(&mut g);
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![at(troll)]));
    assert_eq!(zone(&g, troll), Zone::Battlefield);
    assert!(g.obj(troll).tapped);
}

#[test]
fn golgari_grave_troll_counts_itself_from_your_graveyard() {
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    let troll = graveyard(&mut g, 0, "Golgari Grave-Troll");
    let reanimate = hand(&mut g, 0, "Reanimate");
    cast_with(&mut g, reanimate, pick(vec![at(troll)]));
    assert_eq!(g.obj(troll).counters, 2);
    // From another player's graveyard it isn't in yours.
    let theirs = graveyard(&mut g, 1, "Golgari Grave-Troll");
    let reanimate = hand(&mut g, 0, "Reanimate");
    cast_with(&mut g, reanimate, pick(vec![at(theirs)]));
    assert_eq!(g.obj(theirs).counters, 1, "the Bears");
}

#[test]
fn golgari_grave_troll_dredges_six() {
    let mut g = game2();
    let troll = graveyard(&mut g, 0, "Golgari Grave-Troll");
    let library = g.players[0].library.len();
    let divination = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(divination));
    run(&mut g, |g| {
        let dredge = Action::Pick(troll);
        if legal(g, dredge) {
            dredge
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(zone(&g, troll), Zone::Hand);
    assert_eq!(g.players[0].library.len(), library - 7, "six milled, one drawn");
}

// ---- Grave Researcher ----

const RESEARCHER: &str = "Grave Researcher // Reanimate";

#[test]
fn grave_researcher_counts_after_its_surveil_and_reanimates() {
    let mut g = multi(4);
    let researcher = put(&mut g, 0, RESEARCHER);
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Memnite");
    let angel = graveyard(&mut g, 2, "Serra Angel");
    advance(&mut g, |g| g.turn == 6 && g.step == Step::Main1);
    on_top(&mut g, 0, "Ornithopter");
    advance(&mut g, |g| g.turn == 7 && matches!(g.pending, Pending::Decide(0)));
    act(&mut g, Action::Yes); // the third creature card
    turn_of(&mut g, 7, 0);
    assert!(g.is_prepared(researcher));
    act(&mut g, Action::CastOmen(researcher));
    run(&mut g, pick(vec![at(angel)]));
    assert_eq!((zone(&g, angel), g.obj(angel).controller), (Zone::Battlefield, 0));
    assert_eq!(g.players[0].life, 35);
    assert!(!g.is_prepared(researcher));
}

#[test]
fn grave_researcher_needs_three_creature_cards() {
    let mut g = game2();
    let researcher = put(&mut g, 0, RESEARCHER);
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Memnite");
    graveyard(&mut g, 0, "Shock");
    advance(&mut g, |g| g.turn == 5 && matches!(g.pending, Pending::Decide(0)));
    act(&mut g, Action::No);
    turn_of(&mut g, 5, 0);
    assert!(!g.is_prepared(researcher));
}

/// CR 400.7: back on the battlefield it's a new object, which that trigger doesn't know.
#[test]
fn grave_researcher_that_left_and_came_back_isnt_prepared() {
    for n in [2, 4] {
        let mut g = multi(n);
        let researcher = put(&mut g, 0, RESEARCHER);
        for name in ["Grizzly Bears", "Memnite", "Ornithopter"] {
            graveyard(&mut g, 0, name);
        }
        let turn = 3 + n as u32;
        advance(&mut g, |g| {
            g.turn == turn && !g.items.is_empty() && g.pending == Pending::Priority(0)
        });
        respond(&mut g, "Cloudshift", researcher);
        assert_eq!(zone(&g, researcher), Zone::Battlefield);
        turn_of(&mut g, turn, 0);
        assert!(!g.is_prepared(researcher));
    }
}

// ---- Halana and Alena, Partners ----

#[test]
fn halana_and_alena_give_their_power_in_counters_and_haste() {
    let mut g = multi(4);
    let partners = put(&mut g, 0, "Halana and Alena, Partners");
    g.objects[partners.0 as usize].counters = 1; // power 3
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    assert_eq!(g.step, Step::BeginCombat);
    let t = object_targets(&g);
    assert!(t.contains(&bears) && !t.contains(&partners) && !t.contains(&theirs));
    act(&mut g, Action::Target(at(bears)));
    settle(&mut g);
    assert_eq!(g.obj(bears).counters, 3);
    assert!(keyword(&g, bears, Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert!(!keyword(&g, bears, Keywords::HASTE));
}

#[test]
fn halana_and_alena_gone_give_their_last_power() {
    let mut g = game2();
    let partners = put(&mut g, 0, "Halana and Alena, Partners");
    let bears = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(0)));
    act(&mut g, Action::Target(at(bears)));
    respond(&mut g, "Murder", partners);
    assert_eq!(zone(&g, partners), Zone::Graveyard);
    settle(&mut g);
    assert_eq!(g.obj(bears).counters, 2, "power 2 as it left (CR 608.2h)");
}

// ---- Hopeful Initiate ----

#[test]
fn hopeful_initiate_trains() {
    let mut g = game2();
    let initiate = put(&mut g, 0, "Hopeful Initiate");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(initiate, 1), (bears, 1)]);
    settle(&mut g);
    assert_eq!(g.obj(initiate).counters, 1);
}

#[test]
fn hopeful_initiate_removes_two_counters_of_your_choice() {
    let mut g = multi(4);
    let initiate = put(&mut g, 0, "Hopeful Initiate");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let ring = put(&mut g, 2, "Sol Ring");
    let act0 = Action::Activate(initiate, 0);
    g.objects[bears.0 as usize].counters = 1;
    g.objects[theirs.0 as usize].counters = 5;
    assert!(!legal(&g, act0), "one counter among yours");
    g.objects[initiate.0 as usize].counters = 1;
    g.objects[angel.0 as usize].counters = 1;
    act(&mut g, act0);
    assert!(!legal(&g, Action::Pick(theirs)));
    act(&mut g, Action::Pick(initiate));
    assert!(!legal(&g, Action::Pick(initiate)), "its only counter is taken");
    act(&mut g, Action::Pick(angel));
    act(&mut g, Action::Target(at(ring)));
    let counters = |g: &Game| [initiate, bears, angel, theirs].map(|x| g.obj(x).counters);
    assert_eq!(counters(&g), [0, 1, 0, 5]);
    settle(&mut g);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
}

#[test]
fn hopeful_initiate_may_take_both_from_one_creature_or_stop() {
    let mut g = game2();
    let initiate = put(&mut g, 0, "Hopeful Initiate");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    g.objects[bears.0 as usize].counters = 2;
    act(&mut g, Action::Activate(initiate, 0));
    act(&mut g, Action::Pick(bears));
    act(&mut g, Action::No);
    assert_eq!(g.obj(bears).counters, 2, "taken back: nothing was paid");
    assert_eq!((tapped_lands(&g, 0), g.pending), (0, Pending::Priority(0)));
    act(&mut g, Action::Activate(initiate, 0));
    act(&mut g, Action::Pick(bears));
    act(&mut g, Action::Pick(bears));
    run(&mut g, pick(vec![at(ring)]));
    assert_eq!(g.obj(bears).counters, 0);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
}

/// Hazel's Brewmaster gives a Food the ability, cost and all.
#[test]
fn hopeful_initiates_ability_costs_counters_wherever_it_is() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let ring = put(&mut g, 1, "Sol Ring");
        let card = graveyard(&mut g, 1, "Hopeful Initiate");
        let brewmaster = hand(&mut g, 0, "Hazel's Brewmaster");
        cast_with(&mut g, brewmaster, pick(vec![at(card)]));
        assert_eq!(zone(&g, card), Zone::Exile);
        untap_all(&mut g, 0);
        let food = tokens(&g, 0, "Food")[0];
        let borrowed = Action::Activate(food, g.def_of(food).activated.len());
        assert!(!legal(&g, borrowed), "no counters to remove");
        g.objects[bears.0 as usize].counters = 3;
        act(&mut g, borrowed);
        act(&mut g, Action::Pick(bears));
        act(&mut g, Action::Pick(bears));
        run(&mut g, pick(vec![at(ring)]));
        assert_eq!(g.obj(bears).counters, 1);
        assert_eq!(zone(&g, ring), Zone::Graveyard);
    }
}

// ---- Kozilek's Unsealing ----

#[test]
fn kozileks_unsealing_looks_at_the_mana_value() {
    let mut g = game2();
    let unsealing = put(&mut g, 0, "Kozilek's Unsealing");
    assert_eq!(g.colors_of(unsealing), [false; 5], "devoid");
    let library = g.players[0].library.len();
    let spawn = |g: &Game| tokens(g, 0, "Eldrazi Spawn").len();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(spawn(&g), 0);
    untap_all(&mut g, 0);
    let angel = hand(&mut g, 0, "Serra Angel");
    cast_with(&mut g, angel, first);
    assert_eq!(spawn(&g), 2);
    // X counts: {X}{X} with X = 2 is 4.
    untap_all(&mut g, 0);
    let ballista = hand(&mut g, 0, "Walking Ballista");
    act(&mut g, Action::CastX(ballista, 2));
    settle(&mut g);
    assert_eq!(spawn(&g), 4);
    assert_eq!(g.players[0].library.len(), library);
    // 7 or greater: three cards, no tokens.
    untap_all(&mut g, 0);
    let ballista = hand(&mut g, 0, "Walking Ballista");
    act(&mut g, Action::CastX(ballista, 4));
    settle(&mut g);
    assert_eq!(spawn(&g), 4);
    assert_eq!(g.players[0].library.len(), library - 3);
    // A noncreature spell with mana value 5 doesn't.
    untap_all(&mut g, 0);
    let saga = hand(&mut g, 0, "Elspeth Conquers Death");
    cast_with(&mut g, saga, first);
    assert_eq!(spawn(&g), 4);
}

// ---- Lagomos, Hand of Hatred ----

#[test]
fn lagomos_makes_an_elemental_until_the_end_step() {
    let mut g = game2();
    put(&mut g, 0, "Lagomos, Hand of Hatred");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    let made = tokens(&g, 0, "Elemental");
    assert_eq!(made.len(), 1);
    let e = made[0];
    assert_eq!((g.power(e), g.toughness(e)), (2, 1));
    assert_eq!(g.colors_of(e), [false, false, false, true, false]);
    assert!(keyword(&g, e, Keywords::TRAMPLE) && keyword(&g, e, Keywords::HASTE));
    act(&mut g, Action::Attack(e));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.players[1].life, 38);
    assert!(tokens(&g, 0, "Elemental").is_empty());
}

#[test]
fn lagomos_searches_after_five_creatures_died() {
    let mut g = multi(4);
    let lagomos = put(&mut g, 0, "Lagomos, Hand of Hatred");
    let wanted = on_top(&mut g, 0, "Sol Ring");
    let doomed: Vec<ObjId> = [0, 1, 2, 3, 2]
        .into_iter()
        .map(|q| put(&mut g, q, "Grizzly Bears"))
        .collect();
    for (i, &x) in doomed.iter().enumerate() {
        assert!(!legal(&g, Action::Activate(lagomos, 0)), "{i} died");
        let shock = hand(&mut g, 0, "Shock");
        cast_with(&mut g, shock, pick(vec![at(x)]));
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    act(&mut g, Action::Activate(lagomos, 0));
    run(&mut g, |g| {
        let a = Action::Pick(wanted);
        if legal(g, a) {
            a
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, wanted), Zone::Hand);
}

// ---- Magda, the Hoardmaster ----

#[test]
fn magda_makes_one_tapped_treasure_a_turn() {
    let mut g = multi(4);
    put(&mut g, 0, "Magda, the Hoardmaster");
    let own = hand(&mut g, 0, "Shock");
    cast_with(&mut g, own, pick(vec![Target::Player(0)]));
    assert!(tokens(&g, 0, "Treasure").is_empty(), "no crime");
    for _ in 0..2 {
        let shock = hand(&mut g, 0, "Shock");
        cast_with(&mut g, shock, pick(vec![Target::Player(2)]));
        let made = tokens(&g, 0, "Treasure");
        assert_eq!(made.len(), 1);
        assert!(g.obj(made[0]).tapped);
    }
}

#[test]
fn magda_turns_three_treasures_of_your_choice_into_a_dragon() {
    let mut g = game2();
    let magda = put(&mut g, 0, "Magda, the Hoardmaster");
    let hoard: Vec<ObjId> = (0..4).map(|_| token(&mut g, 0, "Treasure")).collect();
    act(&mut g, Action::ActivateWith(magda, 0, hoard[0]));
    act(&mut g, Action::Pick(hoard[2]));
    act(&mut g, Action::Pick(hoard[3]));
    settle(&mut g);
    assert_eq!(named(&g, 0, "Treasure"), [hoard[1]]);
    let made = tokens(&g, 0, "Scorpion Dragon");
    assert_eq!(made.len(), 1);
    let d = made[0];
    assert_eq!((g.power(d), g.toughness(d)), (4, 4));
    assert_eq!(g.colors_of(d), [false, false, false, true, false]);
    assert!(g.has_subtype(d, "Scorpion") && g.has_subtype(d, "Dragon"));
    assert!(keyword(&g, d, Keywords::FLYING) && keyword(&g, d, Keywords::HASTE));
}

#[test]
fn magda_works_at_sorcery_speed_only() {
    let mut g = game2();
    let magda = put(&mut g, 0, "Magda, the Hoardmaster");
    let hoard: Vec<ObjId> = (0..3).map(|_| token(&mut g, 0, "Treasure")).collect();
    let use_it = Action::ActivateWith(magda, 0, hoard[0]);
    assert!(legal(&g, use_it));
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && matches!(g.pending, Pending::Priority(0))
    });
    assert!(!legal(&g, use_it));
}

// ---- cards of before, with the lane's hooks on ----

/// A game where one of the lane's cards is around, so every hook runs.
fn hooked() -> Game {
    let mut g = game2();
    hand(&mut g, 1, "Druid Class");
    g
}

#[test]
fn oracle_of_mul_daya_still_gives_one_land_and_the_top_land() {
    let mut g = hooked();
    put(&mut g, 0, "Oracle of Mul Daya");
    let lands: Vec<ObjId> = (0..2).map(|_| hand(&mut g, 0, "Forest")).collect();
    let bears = on_top(&mut g, 0, "Grizzly Bears");
    assert!(!legal(&g, Action::Cast(bears)));
    let top = on_top(&mut g, 0, "Forest");
    assert!(legal(&g, Action::PlayLand(top)));
    act(&mut g, Action::PlayLand(lands[0]));
    act(&mut g, Action::PlayLand(lands[1]));
    assert!(!legal(&g, Action::PlayLand(top)));
}

#[test]
fn torbran_and_plain_damage_are_unchanged() {
    let mut g = hooked();
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].life, 38);
    put(&mut g, 0, "Torbran, Thane of Red Fell");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].life, 34);
}

#[test]
fn an_ordinary_creature_can_be_targeted_and_stays_home() {
    let mut g = hooked();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    assert!(object_targets(&g).contains(&theirs));
    act(&mut g, Action::Target(at(theirs)));
    settle(&mut g);
    to_attacks(&mut g, 0);
    assert!(legal(&g, Action::FinishAttacks));
    assert_eq!(zone(&g, mine), Zone::Battlefield);
}

#[test]
fn walking_ballista_still_removes_its_own_counter() {
    let mut g = hooked();
    let ballista = hand(&mut g, 0, "Walking Ballista");
    act(&mut g, Action::CastX(ballista, 2));
    settle(&mut g);
    let n = (0..2)
        .find(|&n| {
            legal(&g, Action::Activate(ballista, n))
                && g.def_of(ballista).activated[n].remove_plus_counters > 0
        })
        .expect("its second ability");
    act(&mut g, Action::Activate(ballista, n));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!((g.obj(ballista).counters, g.players[1].life), (1, 39));
}
