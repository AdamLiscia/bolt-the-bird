//! Push 4 core, lane count3. Scripts in src/scripts/w4_c_count3.rs, engine in game/w4c_count3.rs (with its
//! own tests of the pieces no card uses yet). Helpers copied from handoff/push4/test_helpers.rs.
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

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// The first of `want` offered (as a target), else yes, else the first legal action.
fn aim(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
}

/// Passes until seat `q` has priority.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// `card` attacks one player each, unblocked, to the second main phase.
fn attack_each(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in attacks {
        act(g, Action::AttackPlayer(c, q));
    }
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

#[test]
fn every_lane_w4_c_count3_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_COUNT3_SCRIPTED {
        supported(name);
    }
}

fn set_life(g: &mut Game, lives: &[i32]) {
    for (p, &n) in lives.iter().enumerate() {
        g.players[p].life = n;
    }
}

fn hand_size(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn lands(g: &Game) -> Vec<usize> {
    (0..g.n_players())
        .map(|p| g.permanents(p).filter(|&x| g.types_of(x).land).count())
        .collect()
}

#[test]
fn arbiter_of_knollridge_raises_everyone_to_the_highest() {
    let mut g = multi(4);
    set_life(&mut g, &[12, 25, 47, 33]);
    let card = hand(&mut g, 0, "Arbiter of Knollridge");
    cast_with(&mut g, card, first);
    assert_eq!(life(&g), vec![47; 4]);

    // Seat 1's opponents can't gain life.
    let mut g = multi(4);
    put(&mut g, 1, "Archfiend of Despair");
    set_life(&mut g, &[12, 25, 47, 33]);
    let card = hand(&mut g, 0, "Arbiter of Knollridge");
    cast_with(&mut g, card, first);
    assert_eq!(life(&g), vec![12, 47, 47, 33]);
}

#[test]
fn invincible_hymn_sets_your_life_to_your_library() {
    for n in [2, 4] {
        let mut g = multi(n);
        let mut want = life(&g);
        want[0] = g.players[0].library.len() as i32;
        assert!(want[0] > 40);
        let card = hand(&mut g, 0, "Invincible Hymn");
        cast_with(&mut g, card, first);
        assert_eq!(life(&g), want);
        assert_eq!(g.life_gained_this_turn[0], want[0] - 40);
    }

    // Down as well, as life lost.
    let mut g = multi(4);
    g.players[0].library.truncate(7);
    let card = hand(&mut g, 0, "Invincible Hymn");
    cast_with(&mut g, card, first);
    assert_eq!(life(&g), vec![7, 40, 40, 40]);
    assert!(g.life_lost_this_turn[0]);

    // CR 119.7: nothing happens if you can't gain life.
    let mut g = multi(4);
    put(&mut g, 2, "Giant Cindermaw");
    let card = hand(&mut g, 0, "Invincible Hymn");
    cast_with(&mut g, card, first);
    assert_eq!(life(&g), vec![40; 4]);
}

#[test]
fn lilianas_contract_draws_four_and_wins_with_four_names() {
    let mut g = multi(4);
    let card = hand(&mut g, 0, "Liliana's Contract");
    let held = hand_size(&g, 0);
    cast_with(&mut g, card, first);
    assert_eq!(hand_size(&g, 0), held - 1 + 4);
    assert_eq!(life(&g), vec![36, 40, 40, 40]);

    // Three names among four of yours; the fourth name is an opponent's.
    for demon in [
        "Rot-Curse Rakshasa",
        "Archfiend of Ifnir",
        "Desecration Demon",
        "Desecration Demon",
    ] {
        put(&mut g, 0, demon);
    }
    put(&mut g, 2, "Bloodletter of Aclazotz");
    advance(&mut g, |g| (g.turn, g.step) == (7, Step::Upkeep));
    assert!(g.items.is_empty(), "it didn't trigger");
    turn_of(&mut g, 7, 0);
    assert!(!g.is_over());

    // A changeling is a Demon.
    put(&mut g, 0, "Changeling Outcast");
    advance(&mut g, |g| g.is_over());
    assert_eq!((g.turn, g.step), (11, Step::Upkeep));
    assert!(!g.players[0].lost);
    assert!((1..4).all(|p| g.players[p].lost));
}

#[test]
fn lion_sash_grows_for_permanent_cards_and_its_wearer_with_it() {
    let mut g = multi(4);
    let sash = put(&mut g, 0, "Lion Sash");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    for (p, name, counters) in [(1, "Shock", 0), (2, "Grizzly Bears", 1), (3, "Plains", 2)] {
        let card = graveyard(&mut g, p, name);
        act(&mut g, Action::Activate(sash, 0));
        run(&mut g, aim(vec![Target::Object(card)]));
        assert_eq!(g.obj(card).zone, Zone::Exile, "{name}");
        assert_eq!(g.obj(sash).counters, counters, "{name}");
    }
    assert_eq!((g.power(sash), g.toughness(sash)), (3, 3));
    assert_eq!((g.power(bear), g.toughness(bear)), (2, 2), "not attached");

    act(&mut g, Action::Activate(sash, 1));
    run(&mut g, aim(vec![Target::Object(bear)]));
    assert!(!g.types_of(sash).creature);
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 4));
    let card = graveyard(&mut g, 3, "Sol Ring");
    act(&mut g, Action::Activate(sash, 0));
    run(&mut g, aim(vec![Target::Object(card)]));
    assert_eq!((g.power(bear), g.toughness(bear)), (5, 5));
    assert_eq!(g.power(theirs), 2);

    act(&mut g, Action::Activate(sash, 2));
    settle(&mut g);
    assert_eq!((g.power(bear), g.power(sash)), (2, 4));
}

#[test]
fn mister_negative_may_exchange_and_draws_the_life_lost() {
    // (lives, exchange?, lives after, cards drawn)
    let cases = [
        ([40, 30, 35, 22], true, [22, 30, 35, 40], 18),
        ([40, 30, 35, 22], false, [40, 30, 35, 22], 0),
        ([10, 30, 35, 22], true, [22, 30, 35, 10], 0),
        ([22, 30, 35, 22], true, [22, 30, 35, 22], 0),
    ];
    for (before, yes, after, drawn) in cases {
        let mut g = multi(4);
        set_life(&mut g, &before);
        let card = hand(&mut g, 0, "Mister Negative");
        let held = hand_size(&g, 0) - 1;
        cast_with(&mut g, card, |g| {
            let l = g.legal_actions();
            assert!(!l.contains(&Action::Target(Target::Player(0))), "an opponent");
            let three = Action::Target(Target::Player(3));
            match l.contains(&three) {
                true => three,
                false if yes => yes_or_first(g),
                false => no_or_first(g),
            }
        });
        assert_eq!(life(&g), after.to_vec(), "{before:?} {yes}");
        assert_eq!(hand_size(&g, 0), held + drawn, "{before:?} {yes}");
    }
}

#[test]
fn mister_negative_exchanges_nothing_if_one_side_cant() {
    // Seat 3 would gain: nobody can (Giant Cindermaw), or only seat 1's opponents can't. Then you don't lose
    // either, and draw nothing (CR 119.7, 701.12a).
    for stopper in ["Giant Cindermaw", "Archfiend of Despair"] {
        let mut g = multi(4);
        put(&mut g, 1, stopper);
        set_life(&mut g, &[40, 40, 40, 22]);
        let card = hand(&mut g, 0, "Mister Negative");
        let held = hand_size(&g, 0) - 1;
        cast_with(&mut g, card, aim(vec![Target::Player(3)]));
        assert_eq!(life(&g), vec![40, 40, 40, 22], "{stopper}");
        assert_eq!(hand_size(&g, 0), held, "{stopper}");
    }

    // Seat 3's life total can't change (Teferi's Protection does that).
    let mut g = multi(4);
    g.life_locked_until[3] = Some(g.turn + 1);
    set_life(&mut g, &[40, 40, 40, 22]);
    let card = hand(&mut g, 0, "Mister Negative");
    cast_with(&mut g, card, aim(vec![Target::Player(3)]));
    assert_eq!(life(&g), vec![40, 40, 40, 22]);
}

#[test]
fn rescue_returns_one_of_yours_and_grows_for_an_artifact() {
    for (which, counters) in [(Some(0), 1), (Some(1), 0), (None, 0)] {
        let mut g = multi(4);
        let mine = [put(&mut g, 0, "Sol Ring"), put(&mut g, 0, "Grizzly Bears")];
        let theirs = [put(&mut g, 1, "Sol Ring"), put(&mut g, 2, "Grizzly Bears")];
        let rescue = hand(&mut g, 0, "Rescue, Pepper Potts");
        cast_with(&mut g, rescue, |g| {
            let offered = object_targets(g);
            assert!(mine.iter().all(|x| offered.contains(x)));
            assert!(!theirs.iter().any(|x| offered.contains(x)) && !offered.contains(&rescue));
            match which {
                Some(i) => Action::Target(Target::Object(mine[i])),
                None => Action::No,
            }
        });
        for i in 0..2 {
            let zone = if which == Some(i) {
                Zone::Hand
            } else {
                Zone::Battlefield
            };
            assert_eq!(g.obj(mine[i]).zone, zone);
        }
        assert_eq!(
            (g.power(rescue), g.toughness(rescue)),
            (2 + counters, 1 + counters)
        );
    }
}

/// The cards a search offers.
fn found(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

#[test]
fn sisay_counts_colors_and_finds_below_her_power() {
    let mut g = multi(4);
    let sisay = put(&mut g, 0, "Sisay, Weatherlight Captain");
    put(&mut g, 1, "Kess, Dissident Mage");
    put(&mut g, 0, "Llanowar Elves");
    assert_eq!(
        (g.power(sisay), g.toughness(sisay)),
        (2, 2),
        "nothing of yours is legendary"
    );
    put(&mut g, 0, "Jenara, Asura of War");
    assert_eq!(
        (g.power(sisay), g.toughness(sisay)),
        (5, 5),
        "green, white and blue"
    );

    let kess = library(&mut g, 0, "Kess, Dissident Mage");
    let mox = library(&mut g, 0, "Mox Amber");
    let land = library(&mut g, 0, "Urborg, Tomb of Yawgmoth");
    library(&mut g, 0, "Tatyova, Benthic Druid"); // mana value 5: not less than 5
    library(&mut g, 0, "Grizzly Bears"); // not legendary
    let ruinous = library(&mut g, 0, "Urza's Ruinous Blast"); // mana value 5
    act(&mut g, Action::Activate(sisay, 0));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = found(g);
        Action::Pick(kess)
    });
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, vec![kess, mox, land]);
    assert_eq!((g.obj(kess).zone, g.obj(kess).tapped), (Zone::Battlefield, false));
    assert_eq!((g.power(sisay), g.toughness(sisay)), (7, 7), "all five colors");

    // Now 5 is less, and still only permanent cards.
    act(&mut g, Action::Activate(sisay, 0));
    run(&mut g, |g| {
        assert_eq!(found(g).len(), 3);
        assert!(!found(g).contains(&ruinous));
        Action::Pick(mox)
    });
    assert_eq!(g.obj(mox).zone, Zone::Battlefield);
}

#[test]
fn sisays_search_uses_her_last_power_once_shes_gone() {
    let mut g = multi(4);
    let sisay = put(&mut g, 0, "Sisay, Weatherlight Captain");
    put(&mut g, 0, "Jenara, Asura of War");
    let kess = library(&mut g, 0, "Kess, Dissident Mage");
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Activate(sisay, 0));
    act(&mut g, Action::Cast(murder));
    run(&mut g, |g| {
        let kill = Action::Target(Target::Object(sisay));
        if can(g, kill) {
            kill
        } else {
            Action::Pick(kess)
        }
    });
    assert_eq!(g.obj(sisay).zone, Zone::Graveyard);
    assert_eq!(g.obj(kess).zone, Zone::Battlefield);
}

/// Tectonic Hellion attacks seat 2; every land choice is the last one offered. Returns who was asked, in
/// order.
fn hellion_attacks(g: &mut Game) -> Vec<usize> {
    let hellion = put(g, 0, "Tectonic Hellion");
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(g, Action::AttackPlayer(hellion, 2));
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
    let before = lands(g);
    let mut asked: Vec<usize> = Vec::new();
    let mut chosen: Vec<ObjId> = Vec::new();
    run(g, |g| {
        let Pending::Decide(p) = g.pending else {
            panic!("{:?}", g.pending);
        };
        assert!(matches!(g.decision, Some(Decision::SacrificeLands { .. })));
        assert_eq!(lands(g), before, "nothing leaves until all have chosen");
        let offered = found(g);
        assert_eq!(offered.len(), g.legal_actions().len(), "it isn't optional");
        assert!(offered
            .iter()
            .all(|&x| g.obj(x).controller == p && g.types_of(x).land && !chosen.contains(&x)));
        asked.push(p);
        chosen.push(*offered.last().expect("a land"));
        Action::Pick(chosen[chosen.len() - 1])
    });
    assert!(chosen.iter().all(|&x| g.obj(x).zone == Zone::Graveyard));
    asked
}

#[test]
fn tectonic_hellion_every_player_tied_for_the_most_lands_sacrifices_two() {
    // Seats 1 and 3 tie; neither is the player attacked.
    let mut g = multi(4);
    put(&mut g, 1, "Forest");
    put(&mut g, 3, "Island");
    assert_eq!(hellion_attacks(&mut g), vec![1, 1, 3, 3]);
    assert_eq!(lands(&g), vec![25, 24, 25, 24]);

    // One alone.
    let mut g = multi(4);
    put(&mut g, 2, "Forest");
    assert_eq!(hellion_attacks(&mut g), vec![2, 2]);
    assert_eq!(lands(&g), vec![25, 25, 24, 25]);

    // All four, you first.
    let mut g = multi(4);
    assert_eq!(hellion_attacks(&mut g), vec![0, 0, 1, 1, 2, 2, 3, 3]);
    assert_eq!(lands(&g), vec![23; 4]);

    let mut g = game2();
    assert_eq!(lands(&g), vec![25; 2]);
    put(&mut g, 0, "Forest");
    let hellion = put(&mut g, 0, "Tectonic Hellion");
    attack_each(&mut g, &[(hellion, 1)]);
    assert_eq!(lands(&g), vec![24, 25], "two seats: yours");
}

#[test]
fn tectonic_hellion_and_a_player_who_cant_be_made_to_sacrifice() {
    // Seat 1 ties for the most, but Sigarda stops it; seat 3 still sacrifices.
    let mut g = multi(4);
    put(&mut g, 1, "Sigarda, Host of Herons");
    put(&mut g, 1, "Forest");
    put(&mut g, 3, "Forest");
    assert_eq!(hellion_attacks(&mut g), vec![3, 3]);
    assert_eq!(lands(&g), vec![25, 26, 25, 24]);
}

#[test]
fn tectonic_hellion_goes_on_when_someone_leaves_during_the_round() {
    // Seats 1 and 3 tie. Seat 1 has chosen one land of two when somebody concedes: seat 1 itself, seat 3
    // (still to choose), or seat 0, whose ability it is (CR 608.2m: it goes on).
    for gone in [1, 3, 0] {
        let mut g = multi(4);
        put(&mut g, 1, "Forest");
        put(&mut g, 3, "Forest");
        let hellion = put(&mut g, 0, "Tectonic Hellion");
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        act(&mut g, Action::AttackPlayer(hellion, 2));
        if matches!(g.pending, Pending::DeclareAttackers(_)) {
            act(&mut g, Action::FinishAttacks);
        }
        advance(&mut g, |g| {
            matches!(g.decision, Some(Decision::SacrificeLands { .. }))
        });
        assert_eq!(g.pending, Pending::Decide(1));
        let first_land = found(&g)[0];
        act(&mut g, Action::Pick(first_land));
        assert_eq!(g.pending, Pending::Decide(1));
        g.concede(gone);
        let mut asked: Vec<usize> = Vec::new();
        while let Pending::Decide(p) = g.pending {
            assert!(asked.len() < 5, "{gone} left: asked {asked:?}");
            assert!(matches!(g.decision, Some(Decision::SacrificeLands { .. })));
            assert!(found(&g).iter().all(|&x| g.obj(x).controller == p));
            asked.push(p);
            let land = found(&g)[0];
            act(&mut g, Action::Pick(land));
        }
        let (want_asked, want_lands) = match gone {
            1 => (vec![3, 3], vec![25, 0, 25, 24]),
            3 => (vec![1], vec![25, 24, 25, 0]),
            _ => (vec![1, 3, 3], vec![0, 24, 25, 24]),
        };
        assert_eq!(asked, want_asked, "{gone} left");
        assert_eq!(lands(&g), want_lands, "{gone} left");
        assert!(g.w4c_count3.picks.is_none(), "{gone} left: the round is over");
    }
}

#[test]
fn an_older_land_sacrifice_is_unchanged() {
    // `Decision::SacrificeLands` asked by another card: each land goes as it's chosen.
    let mut g = multi(4);
    let cloud = hand(&mut g, 0, "Death Cloud");
    act(&mut g, Action::CastX(cloud, 2));
    let mut counts = Vec::new();
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::SacrificeLands { .. })) {
            counts.push(lands(g).iter().sum::<usize>());
        }
        first(g)
    });
    assert_eq!(lands(&g), vec![23; 4]);
    assert_eq!(counts, (93..=100).rev().collect::<Vec<_>>());
}

#[test]
fn the_endstone_draws_and_sets_your_life_to_half() {
    let mut g = multi(4);
    put(&mut g, 0, "The Endstone");
    let (land, thopter) = (hand(&mut g, 0, "Forest"), hand(&mut g, 0, "Ornithopter"));
    let held = hand_size(&g, 0);
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!(hand_size(&g, 0), held, "one played, one drawn");
    cast_with(&mut g, thopter, first);
    assert_eq!(hand_size(&g, 0), held, "one cast, one drawn");

    turn_of(&mut g, 4, 1);
    assert_eq!(life(&g), vec![20, 40, 40, 40]);
    let held = hand_size(&g, 0);
    let (land, thopter) = (hand(&mut g, 1, "Forest"), hand(&mut g, 1, "Ornithopter"));
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    cast_with(&mut g, thopter, first);
    assert_eq!(hand_size(&g, 0), held, "an opponent's don't count");

    // Up as well, rounded up.
    set_life(&mut g, &[3, 40, 40, 40]);
    g.starting_life = 25;
    turn_of(&mut g, 8, 1);
    assert_eq!(life(&g), vec![13, 40, 40, 40]);
}
