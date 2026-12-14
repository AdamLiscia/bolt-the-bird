//! Wanted cards, lane B: Time's Magda deck (handoff/wanted/lane_b.txt). Helpers copied from
//! tests/unban_1214.rs.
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

fn game4() -> Game {
    game_n(4)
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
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

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn decision(g: &Game) -> Decision {
    g.decision
        .clone()
        .unwrap_or_else(|| panic!("no decision: {:?}", g.pending))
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

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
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

/// Taps all of `p`'s lands except `keep` of the land named `name`.
fn only_lands(g: &mut Game, p: usize, name: &str, keep: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut kept = 0;
    for x in lands {
        if g.def_of(x).name == name && kept < keep {
            kept += 1;
            continue;
        }
        g.objects[x.0 as usize].tapped = true;
    }
}

fn pool_can(g: &Game, p: usize, color: usize) -> usize {
    g.players[p].pool.iter().filter(|m| m.colors[color]).count()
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

#[test]
fn every_lane_b_card_is_supported() {
    for &name in bolt_cards::scripts::WANTED_B_SCRIPTED {
        supported(name);
    }
}

// ---- Cryptic Caves ----

#[test]
fn cryptic_caves_draws_only_with_five_lands() {
    let mut g = game_with(2, 0);
    let caves = put(&mut g, 0, "Cryptic Caves");
    for _ in 0..3 {
        put(&mut g, 0, "Mountain");
    }
    assert!(
        !g.legal_actions().contains(&Action::Activate(caves, 0)),
        "four lands: can't activate"
    );
    put(&mut g, 0, "Mountain");
    assert!(
        g.legal_actions().contains(&Action::Activate(caves, 0)),
        "five lands (the Caves count)"
    );
    top(&mut g, 0, "Plains");
    let hand0 = g.players[0].hand.len();
    act(&mut g, Action::Activate(caves, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), hand0 + 1, "draw a card");
    assert_eq!(g.obj(caves).zone, Zone::Graveyard, "sacrificed");
}

// ---- Dwarven Forge-Chanter ----

#[test]
fn dwarven_forge_chanter_has_ward_pay_two_life_and_prowess() {
    let mut g = game2();
    let fc = put(&mut g, 0, "Dwarven Forge-Chanter");
    assert_eq!(g.def_of(fc).ward_life, Some(2), "ward—pay 2 life");
    let shock = hand(&mut g, 0, "Sudden Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(1)]));
    assert_eq!(g.power(fc), 2, "prowess: +1/+1");
    assert_eq!(g.toughness(fc), 4);
    assert_eq!(life(&g)[1], 38, "the Shock hit player 1");
}

// ---- Gimli, Counter of Kills ----

#[test]
fn gimli_damages_the_dead_creatures_controller_in_multiplayer() {
    let mut g = multi(4);
    let gimli = put(&mut g, 0, "Gimli, Counter of Kills");
    assert!(g.keywords(gimli).has(Keywords::TRAMPLE));
    let bears = put(&mut g, 2, "Grizzly Bears");
    let shock = hand(&mut g, 0, "Sudden Shock");
    cast_with(&mut g, shock, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 39, 40], "only the creature's controller");
}

#[test]
fn gimli_ignores_your_own_creatures_and_hits_the_one_opponent() {
    let mut g = game2();
    put(&mut g, 0, "Gimli, Counter of Kills");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let shock = hand(&mut g, 0, "Sudden Shock");
    cast_with(&mut g, shock, pick(vec![Target::Object(mine)]));
    assert_eq!(life(&g), vec![40, 40], "your own creature: nothing");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let shock = hand(&mut g, 0, "Sudden Shock");
    cast_with(&mut g, shock, pick(vec![Target::Object(theirs)]));
    assert_eq!(life(&g), vec![40, 39]);
}

// ---- Goblin Matron ----

/// Casts Goblin Matron, answering its "you may" with `yes` and picking `want` in the search.
fn matron(g: &mut Game, yes: bool, want: ObjId) {
    let m = hand(g, 0, "Goblin Matron");
    act(g, Action::Cast(m));
    run(g, |g: &Game| {
        let l = g.legal_actions();
        if let Some(Decision::Search { .. }) = g.decision {
            assert!(yes, "declined: no search");
            assert!(l.contains(&Action::Pick(want)), "{want:?} offered");
            return Action::Pick(want);
        }
        let answer = if yes { Action::Yes } else { Action::No };
        if l.contains(&answer) {
            return answer;
        }
        l[0]
    });
}

#[test]
fn goblin_matron_may_tutor_the_goblin_the_player_picks() {
    let mut g = game2();
    let loyalist = top(&mut g, 0, "Legion Loyalist");
    let other = top(&mut g, 0, "Goblin Matron");
    matron(&mut g, true, loyalist);
    assert_eq!(g.obj(loyalist).zone, Zone::Hand, "the picked Goblin");
    assert_eq!(g.obj(other).zone, Zone::Library, "only one");
}

#[test]
fn goblin_matron_can_decline() {
    let mut g = game2();
    let loyalist = top(&mut g, 0, "Legion Loyalist");
    matron(&mut g, false, loyalist);
    assert_eq!(g.obj(loyalist).zone, Zone::Library);
}

// ---- Rimrock Knight // Boulder Rush ----

#[test]
fn rimrock_knight_cant_block_and_goes_on_an_adventure() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let knight = hand(&mut g, 0, "Rimrock Knight // Boulder Rush");
    assert!(g.def_of(knight).cant_block, "can't block");
    act(&mut g, Action::CastOmen(knight));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 4, "+2/+0");
    assert_eq!(g.toughness(bears), 2);
    assert_eq!(g.obj(knight).zone, Zone::Exile, "on an adventure");
    assert!(g.legal_actions().contains(&Action::Cast(knight)));
    cast_with(&mut g, knight, first);
    assert_eq!(g.obj(knight).zone, Zone::Battlefield);
    assert_eq!(g.power(knight), 3);
}

// ---- Sudden Shock ----

#[test]
fn sudden_shock_has_split_second() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let shock = hand(&mut g, 0, "Sudden Shock");
    let second = hand(&mut g, 0, "Sudden Shock");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(Target::Object(bears)));
    assert!(
        !g.legal_actions().contains(&Action::Cast(second)),
        "split second: no spells while it's on the stack"
    );
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

// ---- Tyrite Sanctum ----

#[test]
fn tyrite_sanctum_makes_a_god_then_makes_it_indestructible() {
    let mut g = game2();
    let sanctum = put(&mut g, 0, "Tyrite Sanctum");
    let gimli = put(&mut g, 0, "Gimli, Counter of Kills");
    let magda = put(&mut g, 1, "Magda, the Hoardmaster");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(sanctum, 0));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&gimli) && offered.contains(&magda),
        "any legendary creature: {offered:?}"
    );
    assert!(!offered.contains(&bears), "not a nonlegendary one");
    run(&mut g, pick(vec![Target::Object(gimli)]));
    assert!(g.has_subtype(gimli, "God"), "becomes a God");
    assert!(g.has_subtype(gimli, "Dwarf"), "in addition to its other types");
    assert_eq!(g.obj(gimli).counters, 1, "a +1/+1 counter");
    assert!(!g.has_subtype(magda, "God"));
    g.objects[sanctum.0 as usize].tapped = false;
    act(&mut g, Action::Activate(sanctum, 1));
    let offered = object_targets(&g);
    assert!(offered.contains(&gimli), "the God: {offered:?}");
    assert!(!offered.contains(&magda), "not a God");
    run(&mut g, pick(vec![Target::Object(gimli)]));
    assert!(
        g.keywords(gimli).has(Keywords::INDESTRUCTIBLE),
        "an indestructible counter"
    );
    assert_eq!(g.obj(sanctum).zone, Zone::Graveyard, "sacrificed");
}

// ---- Vault Robber ----

#[test]
fn vault_robber_exiles_the_creature_card_the_player_names_for_a_treasure() {
    let mut g = game2();
    let robber = put(&mut g, 0, "Vault Robber");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let l = g.legal_actions();
    assert!(
        l.contains(&Action::ActivateWith(robber, 0, bears)),
        "a creature card"
    );
    assert!(
        !l.contains(&Action::ActivateWith(robber, 0, ring)),
        "not a noncreature card"
    );
    act(&mut g, Action::ActivateWith(robber, 0, bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure"), 1);
    assert!(g.obj(robber).tapped);
}

// ---- Zealous Conscripts ----

#[test]
fn zealous_conscripts_threatens_any_permanent_until_end_of_turn() {
    let mut g = multi(4);
    let bears = put(&mut g, 3, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    let ring = put(&mut g, 2, "Sol Ring");
    let zc = hand(&mut g, 0, "Zealous Conscripts");
    let mut offered = vec![];
    act(&mut g, Action::Cast(zc));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = object_targets(g);
            return Action::Target(Target::Object(bears));
        }
        first(g)
    });
    assert!(offered.contains(&ring), "any permanent, noncreature too");
    assert!(g.keywords(zc).has(Keywords::HASTE), "Conscripts has haste");
    assert_eq!(g.obj(bears).controller, 0, "gain control");
    assert!(!g.obj(bears).tapped, "untapped");
    assert!(g.keywords(bears).has(Keywords::HASTE), "haste");
    advance(&mut g, |g| g.active != 0);
    assert_eq!(g.obj(bears).controller, 3, "until end of turn");
}
