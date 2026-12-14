//! Wanted cards, lane C (Spr3adsh33t's World Shaper lands deck). Helpers copied from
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

/// Passes until a decision is asked (resolving what's on the stack).
fn pass_to_decision(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::Decide(_)) {
        guard += 1;
        assert!(guard < 200, "no decision: {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

fn playable(g: &Game, c: ObjId) -> bool {
    let legal = g.legal_actions();
    legal.contains(&Action::Cast(c)) || legal.contains(&Action::PlayLand(c))
}

fn is_search(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::Search { .. }))
}

fn is_dredge(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::Dredge { .. })) && matches!(g.pending, Pending::Decide(_))
}

fn picks(l: &[Action]) -> Vec<ObjId> {
    l.iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(*c),
            _ => None,
        })
        .collect()
}

#[test]
fn every_lane_c_card_is_supported() {
    for &name in bolt_cards::scripts::WANTED_C_SCRIPTED {
        supported(name);
    }
}

// ---- Mountain Valley, Rocky Tar Pit ----

#[test]
fn mountain_valley_and_rocky_tar_pit_enter_tapped_and_fetch_either_type_untapped() {
    for (name, want, other) in [
        ("Mountain Valley", "Forest", "Swamp"),
        ("Rocky Tar Pit", "Swamp", "Forest"),
    ] {
        let mut g = game2();
        let played = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(played));
        assert!(g.obj(played).tapped, "{name} enters tapped");

        let land = put(&mut g, 0, name);
        let wrong = top(&mut g, 0, other);
        let right = top(&mut g, 0, want);
        act(&mut g, Action::Activate(land, 0));
        let mut offered = vec![];
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if is_search(g) {
                offered = picks(&l);
                if l.contains(&Action::Pick(right)) {
                    return Action::Pick(right);
                }
            }
            l[0]
        });
        assert!(offered.contains(&right), "{name}: {want} offered");
        assert!(!offered.contains(&wrong), "{name}: {other} isn't");
        assert!(
            offered.iter().all(|&c| g.def_of(c).name != "Plains"),
            "{name}: no Plains"
        );
        assert_eq!(g.obj(land).zone, Zone::Graveyard, "{name}: sacrificed");
        assert_eq!(g.obj(right).zone, Zone::Battlefield);
        assert!(!g.obj(right).tapped, "{name}: the fetched land enters untapped");
        assert_eq!(g.obj(wrong).zone, Zone::Library);
    }
}

// ---- Dakmor Salvage ----

#[test]
fn dakmor_salvage_enters_tapped_and_dredges_two_instead_of_a_draw() {
    let mut g = game2();
    let played = hand(&mut g, 0, "Dakmor Salvage");
    act(&mut g, Action::PlayLand(played));
    assert!(g.obj(played).tapped, "enters tapped");
    assert!(g.def_of(played).mana.is_some(), "taps for {{B}}");

    let dakmor = graveyard(&mut g, 0, "Dakmor Salvage");
    advance(&mut g, |g| is_dredge(g) || g.turn > 5);
    assert!(is_dredge(&g), "dredge is offered for the draw");
    assert!(g.legal_actions().contains(&Action::Pick(dakmor)));
    let library = g.players[0].library.len();
    act(&mut g, Action::Pick(dakmor));
    assert_eq!(g.obj(dakmor).zone, Zone::Hand, "returned instead of drawing");
    assert_eq!(g.players[0].library.len(), library - 2, "milled two");
}

#[test]
fn dakmor_salvage_cant_dredge_from_a_library_of_one() {
    let mut g = game2();
    let dakmor = graveyard(&mut g, 0, "Dakmor Salvage");
    let keep = g.players[0].library.len() - 1;
    for _ in 0..keep {
        let t = *g.players[0].library.last().unwrap();
        g.move_card(t, Zone::Exile);
    }
    advance(&mut g, |g| is_dredge(g) || (g.turn == 5 && g.step == Step::Main1));
    assert!(!is_dredge(&g), "dredge 2 needs two cards in the library");
    assert_eq!(g.obj(dakmor).zone, Zone::Graveyard);
    assert_eq!(g.players[0].library.len(), 0, "drew normally");
}

// ---- Escape to the Wilds ----

#[test]
fn escape_to_the_wilds_exiles_five_to_play_through_next_turn_and_gives_a_land_drop() {
    let mut g = game2();
    let under = top(&mut g, 0, "Grizzly Bears");
    let five: Vec<ObjId> = ["Forest", "Mountain", "Swamp", "Sol Ring", "Grizzly Bears"]
        .iter()
        .map(|n| top(&mut g, 0, n))
        .collect();
    let e = hand(&mut g, 0, "Escape to the Wilds");
    cast_with(&mut g, e, first);
    assert_eq!(g.obj(under).zone, Zone::Library, "only the top five");
    let turn = g.turn;
    for &c in &five {
        assert_eq!(g.obj(c).zone, Zone::Exile);
        assert!(playable(&g, c), "{}", g.def_of(c).name);
        assert!(
            matches!(g.obj(c).playable, Some((0, t)) if t > turn),
            "until the end of your next turn: {:?}",
            g.obj(c).playable
        );
    }
    // Two land plays this turn: the normal one and the additional one.
    act(&mut g, Action::PlayLand(five[0]));
    assert!(
        g.legal_actions().contains(&Action::PlayLand(five[1])),
        "an additional land"
    );
    act(&mut g, Action::PlayLand(five[1]));
    assert!(
        !g.legal_actions().contains(&Action::PlayLand(five[2])),
        "only one additional land"
    );
}

// ---- Satyr Wayfinder ----

fn wayfinder_table() -> (Game, ObjId, [ObjId; 4]) {
    let mut g = game2();
    let under = top(&mut g, 0, "Mountain");
    let bears = top(&mut g, 0, "Grizzly Bears");
    let forest = top(&mut g, 0, "Forest");
    let tower = top(&mut g, 0, "Command Tower");
    let ring = top(&mut g, 0, "Sol Ring");
    let w = hand(&mut g, 0, "Satyr Wayfinder");
    act(&mut g, Action::Cast(w));
    pass_to_decision(&mut g);
    (g, under, [bears, forest, tower, ring])
}

#[test]
fn satyr_wayfinder_takes_a_land_of_the_top_four_and_bins_the_rest() {
    let (mut g, under, [bears, forest, tower, ring]) = wayfinder_table();
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Pick(forest)) && legal.contains(&Action::Pick(tower)));
    assert!(!legal.contains(&Action::Pick(bears)) && !legal.contains(&Action::Pick(ring)));
    assert!(!legal.contains(&Action::Pick(under)), "only the top four");
    assert!(legal.contains(&Action::No), "you may");
    act(&mut g, Action::Pick(forest));
    settle(&mut g);
    assert_eq!(g.obj(forest).zone, Zone::Hand);
    for c in [bears, tower, ring] {
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(under).zone, Zone::Library);
}

#[test]
fn satyr_wayfinder_may_take_nothing() {
    let (mut g, under, four) = wayfinder_table();
    act(&mut g, Action::No);
    settle(&mut g);
    for c in four {
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(under).zone, Zone::Library);
}

// ---- Sprouting Goblin ----

#[test]
fn sprouting_goblin_kicked_searches_a_land_with_a_basic_land_type() {
    let mut g = game2();
    let tower = top(&mut g, 0, "Command Tower");
    let forest = top(&mut g, 0, "Forest");
    let bears = top(&mut g, 0, "Grizzly Bears");
    let gob = hand(&mut g, 0, "Sprouting Goblin");
    act(&mut g, Action::CastKicked(gob));
    let mut offered = vec![];
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if is_search(g) {
            offered = picks(&l);
            if l.contains(&Action::Pick(forest)) {
                return Action::Pick(forest);
            }
        }
        l[0]
    });
    assert!(offered.contains(&forest), "the player picks the land");
    assert!(!offered.contains(&tower), "Command Tower has no basic land type");
    assert!(!offered.contains(&bears), "land cards only");
    assert_eq!(g.obj(forest).zone, Zone::Hand);
    assert_eq!(g.obj(gob).zone, Zone::Battlefield);
}

#[test]
fn sprouting_goblin_unkicked_doesnt_search() {
    let mut g = game2();
    let gob = hand(&mut g, 0, "Sprouting Goblin");
    let hand0 = g.players[0].hand.len();
    act(&mut g, Action::Cast(gob));
    let mut searched = false;
    run(&mut g, |g: &Game| {
        searched |= is_search(g);
        first(g)
    });
    assert!(!searched, "no search unless kicked");
    assert_eq!(g.players[0].hand.len(), hand0 - 1);
    assert_eq!(g.obj(gob).zone, Zone::Battlefield);
}

#[test]
fn sprouting_goblin_taps_and_sacrifices_a_land_of_your_choice_to_draw() {
    let mut g = game2();
    let gob = put(&mut g, 0, "Sprouting Goblin");
    let forest = named(&g, 0, "Forest")[0];
    let island = named(&g, 0, "Island")[0];
    let legal = g.legal_actions();
    assert!(
        legal.contains(&Action::ActivateWith(gob, 0, forest))
            && legal.contains(&Action::ActivateWith(gob, 0, island)),
        "any land you control"
    );
    let hand0 = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(gob, 0, forest));
    settle(&mut g);
    assert_eq!(g.obj(forest).zone, Zone::Graveyard);
    assert_eq!(g.obj(island).zone, Zone::Battlefield);
    assert!(g.obj(gob).tapped);
    assert_eq!(g.players[0].hand.len(), hand0 + 1);
}

// ---- World Breaker ----

#[test]
fn world_breaker_cast_trigger_exiles_any_players_artifact_enchantment_or_land() {
    let mut g = multi(4);
    let ring = put(&mut g, 1, "Sol Ring");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let island = named(&g, 3, "Island")[0];
    let wb = hand(&mut g, 0, "World Breaker");
    act(&mut g, Action::Cast(wb));
    let mut offered = vec![];
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = l.clone();
            if l.contains(&Action::Target(Target::Object(island))) {
                return Action::Target(Target::Object(island));
            }
        }
        l[0]
    });
    assert!(
        offered.contains(&Action::Target(Target::Object(ring))),
        "an artifact"
    );
    assert!(
        !offered.contains(&Action::Target(Target::Object(bears))),
        "not a creature"
    );
    assert!(
        offered
            .iter()
            .all(|a| !matches!(a, Action::Target(Target::Player(_)))),
        "not a player"
    );
    assert_eq!(g.obj(island).zone, Zone::Exile, "the player's pick");
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert_eq!(g.obj(wb).zone, Zone::Battlefield);
    assert!(g.keywords(wb).has(Keywords::REACH), "reach");
    assert!(g.def_of(wb).colors.iter().all(|&c| !c), "devoid: colorless");
}

#[test]
fn world_breaker_returns_from_the_graveyard_for_colorless_mana_and_a_land() {
    let mut g = game2();
    let wb = graveyard(&mut g, 0, "World Breaker");
    let forest = named(&g, 0, "Forest")[0];
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(wb, 0, forest)),
        "{{C}} needs colorless mana: basic lands can't pay it"
    );
    put(&mut g, 0, "Sol Ring");
    assert!(g.legal_actions().contains(&Action::ActivateWith(wb, 0, forest)));
    act(&mut g, Action::ActivateWith(wb, 0, forest));
    settle(&mut g);
    assert_eq!(g.obj(wb).zone, Zone::Hand);
    assert_eq!(g.obj(forest).zone, Zone::Graveyard, "the land the player chose");
}
