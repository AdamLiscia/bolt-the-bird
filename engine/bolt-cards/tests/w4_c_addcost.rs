//! Cards push 4, core lane addcost: extra and alternative costs of casting a spell. Scripts in
//! src/scripts/w4_c_addcost.rs; the rules are bolt-core game/w4c_addcost.rs. Helpers copied from
//! handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::LpPbWhy;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, W4cAddcostAsk, Zone,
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
    game_led_by(n, k, "Bello, Bard of the Brambles")
}

/// `game_with` with `leader` as the commander of players 0 and 2.
fn game_led_by(n: usize, k: usize, leader: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = [leader, "Ms. Bumbleflower"];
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Whether any way to cast `c` is offered.
fn castable(g: &Game, c: ObjId) -> bool {
    g.legal_actions().iter().any(|a| {
        matches!(a, Action::Cast(x) | Action::CastKicked(x) | Action::CastWith(x, _) | Action::CastFlashback(x)
            | Action::CastModal(x, _) | Action::CastX(x, _) | Action::CastOmen(x) if *x == c)
    })
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && g.obj(x).tapped)
        .count()
}

/// Leaves `p` exactly `n` untapped lands of each basic type.
fn leave_each(g: &mut Game, p: usize, n: usize) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for (i, x) in named(g, p, land).into_iter().enumerate() {
            g.objects[x.0 as usize].tapped = i >= n;
        }
    }
}

fn tap(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].tapped = true;
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// What this lane asks now, if it does.
fn asked(g: &Game) -> Option<W4cAddcostAsk> {
    match &g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cAddcostPick(k),
            ..
        }) => Some(*k),
        _ => None,
    }
}

/// Answers `targets` in order as targets are asked for, and `picks` in order for this lane's
/// questions; stops choosing targets when they run out.
fn answers<'a>(targets: &'a [Target], picks: &'a [ObjId]) -> impl FnMut(&Game) -> Action + 'a {
    let (mut targets, mut picks) = (targets.iter().copied(), picks.iter().copied());
    move |g: &Game| {
        if asked(g).is_some() {
            return Action::Pick(picks.next().expect("an object to pick"));
        }
        if let Pending::ChooseTarget(_) = g.pending {
            return targets.next().map_or(Action::No, Action::Target);
        }
        yes_or_first(g)
    }
}

/// Declares `attacks` (attacker, player attacked) and stops with priority once blocks are declared.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &(a, q) in attacks {
        let multi = Action::AttackPlayer(a, q);
        let a = if can(g, multi) { multi } else { Action::Attack(a) };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Plays on to the second main phase with no blocks, answering with `f`.
fn to_main2(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Passes, with no blocks, to `p`'s priority in the declare blockers step.
fn to_blocks(g: &mut Game, p: usize) {
    advance(g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(p) && g.items.is_empty()
    });
}

// Parked:
// Silk, Web Weaver: [needs:token=1/1 green and white Human Citizen] web-slinging is here
// Formless Genesis: [needs:token=X/X colorless Shapeshifter with changeling and deathtouch] retrace exists
#[test]
fn supported_cards() {
    for name in bolt_cards::scripts::W4_C_ADDCOST_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- objects as an additional cost

#[test]
fn goblin_grenade_sacrifices_a_goblin_you_pick() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Goblin Grenade");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Goblin Motivator");
    assert!(!castable(&g, card), "no Goblin of yours");
    let a = put(&mut g, 0, "Goblin Motivator");
    let b = put(&mut g, 0, "Goblin Motivator");
    assert!(!can(&g, Action::Cast(card)) && can(&g, Action::CastWith(card, a)));
    act(&mut g, Action::CastWith(card, b));
    act(&mut g, Action::Target(Target::Player(1)));
    assert_eq!(zone(&g, b), Zone::Graveyard, "paid as it's cast (CR 601.2h)");
    settle(&mut g);
    assert_eq!(life(&g), [40, 35]);
    assert_eq!((zone(&g, a), tapped_lands(&g, 0)), (Zone::Battlefield, 1));
}

#[test]
fn magmatic_insight_discards_a_land() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Magmatic Insight");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let land = hand(&mut g, 0, "Forest");
    assert!(!can(&g, Action::Cast(card)) && !can(&g, Action::CastWith(card, bear)));
    let before = g.players[0].hand.len();
    act(&mut g, Action::CastWith(card, land));
    settle(&mut g);
    assert_eq!(zone(&g, land), Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before - 2 + 2);
}

#[test]
fn grab_the_prize_burns_each_opponent_for_a_nonland() {
    for n in [2, 4] {
        let mut g = multi(n);
        let first_card = hand(&mut g, 0, "Grab the Prize");
        let second = hand(&mut g, 0, "Grab the Prize");
        let bear = hand(&mut g, 0, "Grizzly Bears");
        let land = hand(&mut g, 0, "Forest");
        act(&mut g, Action::CastWith(first_card, land));
        settle(&mut g);
        assert_eq!(life(&g), vec![40; n], "a land was discarded");
        act(&mut g, Action::CastWith(second, bear));
        settle(&mut g);
        assert_eq!(life(&g)[0], 40);
        assert!(life(&g)[1..].iter().all(|&l| l == 38));
        assert_eq!(zone(&g, bear), Zone::Graveyard);
    }
}

#[test]
fn a_copy_of_grab_the_prize_has_the_discarded_card_too() {
    // CR 707.10: the copy keeps what was paid for the original, and nothing is paid for it.
    let mut g = game2();
    let card = hand(&mut g, 0, "Grab the Prize");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let copier = hand(&mut g, 0, "Reverberate");
    act(&mut g, Action::CastWith(card, bear));
    let hand_size = g.players[0].hand.len();
    act(&mut g, Action::Cast(copier));
    run(&mut g, pick(vec![obj(card)]));
    assert_eq!(life(&g), [40, 36]);
    assert_eq!(g.players[0].hand.len(), hand_size - 1 + 4);
}

#[test]
fn rite_of_oblivion_sacrifices_for_its_flashback_too() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Rite of Oblivion");
    let fodder = put(&mut g, 0, "Sol Ring");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lion = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Serra Angel");
    let more = put(&mut g, 1, "Mind Stone");
    let land = named(&g, 0, "Plains")[0];
    assert!(!can(&g, Action::CastWith(card, land)) && !can(&g, Action::Cast(card)));
    act(&mut g, Action::CastWith(card, bear));
    run(&mut g, pick(vec![obj(theirs)]));
    assert_eq!((zone(&g, theirs), zone(&g, bear)), (Zone::Exile, Zone::Graveyard));
    // CR 702.34a, 118.8: the additional cost with the flashback cost, picked as it's cast.
    act(&mut g, Action::CastFlashback(card));
    assert_eq!(asked(&g), Some(W4cAddcostAsk::Sacrifice));
    let offered = g.legal_actions();
    assert_eq!(offered.len(), 2, "{offered:?}");
    assert!(offered.contains(&Action::Pick(fodder)) && offered.contains(&Action::Pick(lion)));
    run(&mut g, answers(&[obj(more)], &[lion]));
    assert_eq!((zone(&g, more), zone(&g, lion)), (Zone::Exile, Zone::Graveyard));
    assert_eq!(
        (zone(&g, card), zone(&g, fodder)),
        (Zone::Exile, Zone::Battlefield)
    );
}

#[test]
fn immoral_bargain_sacrifices_x_and_destroys_x() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Immoral Bargain");
    let mine: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let a = put(&mut g, 1, "Sol Ring");
    let b = put(&mut g, 1, "Serra Angel");
    let l = g.legal_actions();
    for x in 0..=3 {
        assert!(l.contains(&Action::CastX(card, x)), "X = {x}");
    }
    assert!(!l.contains(&Action::CastX(card, 4)), "only three creatures");
    act(&mut g, Action::CastX(card, 2));
    run(&mut g, answers(&[obj(a), obj(b)], &[mine[0], mine[2]]));
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(
        mine.iter().map(|&x| zone(&g, x)).collect::<Vec<_>>(),
        [Zone::Graveyard, Zone::Battlefield, Zone::Graveyard]
    );
    assert_eq!(tapped_lands(&g, 0), 3, "X costs no mana");
}

#[test]
fn immoral_bargain_for_zero_targets_nothing() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Immoral Bargain");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastX(card, 0));
    assert!(object_targets(&g).is_empty());
    run(&mut g, first);
    assert_eq!(
        (zone(&g, card), zone(&g, bear)),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

#[test]
fn pumpkin_bombardment_discards_or_pays_two_more() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Pumpkin Bombardment");
    let again = hand(&mut g, 0, "Pumpkin Bombardment");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let angel = put(&mut g, 1, "Serra Angel");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::CastWith(card, bolt));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(
        (zone(&g, bear), zone(&g, bolt)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(tapped_lands(&g, 0), 1);
    let cards = g.players[0].hand.len();
    act(&mut g, Action::Cast(again));
    run(&mut g, pick(vec![obj(angel)]));
    assert_eq!((g.obj(angel).damage, tapped_lands(&g, 0)), (3, 4));
    assert_eq!(g.players[0].hand.len(), cards - 1, "nothing discarded");
}

#[test]
fn soaring_stoneglider_exiles_two_cards_or_pays() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Soaring Stoneglider");
    let again = hand(&mut g, 0, "Soaring Stoneglider");
    let a = graveyard(&mut g, 0, "Opt");
    assert!(!can(&g, Action::CastWith(card, a)), "one card isn't two");
    let b = graveyard(&mut g, 0, "Murder");
    let c = graveyard(&mut g, 0, "Shock");
    act(&mut g, Action::CastWith(card, a));
    assert_eq!(asked(&g), Some(W4cAddcostAsk::ExileFromGraveyard));
    run(&mut g, answers(&[], &[c]));
    assert_eq!(zone(&g, card), Zone::Battlefield);
    assert_eq!(
        (zone(&g, a), zone(&g, b), zone(&g, c)),
        (Zone::Exile, Zone::Graveyard, Zone::Exile)
    );
    assert_eq!(tapped_lands(&g, 0), 3);
    cast_with(&mut g, again, first);
    assert_eq!((zone(&g, again), tapped_lands(&g, 0)), (Zone::Battlefield, 8));
}

#[test]
fn my_precious_and_its_adventure() {
    let mut g = game2();
    let card = hand(&mut g, 0, "My Precious // Allure of Power");
    assert!(!can(&g, Action::CastOmen(card)), "nothing to sacrifice");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lion = put(&mut g, 0, "Savannah Lions");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::CastOmen(card));
    run(&mut g, answers(&[], &[bear]));
    assert_eq!((zone(&g, bear), zone(&g, card)), (Zone::Graveyard, Zone::Exile));
    assert_eq!(g.players[0].hand.len(), cards - 1 + 2);
    act(&mut g, Action::Cast(card));
    settle(&mut g);
    assert_eq!(
        zone(&g, card),
        Zone::Battlefield,
        "cast from exile, no sacrifice (CR 715.3d)"
    );
    assert_eq!(zone(&g, lion), Zone::Battlefield);
    act(&mut g, Action::Activate(card, 0));
    run(&mut g, pick(vec![obj(lion)]));
    assert_eq!(life(&g), [38, 40]);
    assert!(g.keywords(lion).has(Keywords::HEXPROOF) && g.keywords(lion).has(Keywords::UNBLOCKABLE));
}

#[test]
fn an_additional_costs_x_is_free_to_choose_without_a_mana_cost() {
    // CR 107.3b is about {X} in a mana cost; Immoral Bargain has none.
    let mut g = game2();
    put(&mut g, 0, "Omniscience");
    let card = hand(&mut g, 0, "Immoral Bargain");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::CastX(card, 1));
    run(&mut g, pick(vec![obj(ring)]));
    assert_eq!(
        (zone(&g, ring), zone(&g, bear)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(tapped_lands(&g, 0), 0);
}

#[test]
fn fling_throws_the_creatures_last_power() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Fling");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let growth = hand(&mut g, 0, "Giant Growth");
    cast_with(&mut g, growth, pick(vec![obj(bear)]));
    act(&mut g, Action::CastWith(card, bear));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!((life(&g), zone(&g, bear)), (vec![40, 35], Zone::Graveyard));
}

#[test]
fn trash_for_treasure_cant_return_what_it_sacrifices() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Trash for Treasure");
    let ring = put(&mut g, 0, "Sol Ring");
    assert!(
        !castable(&g, card),
        "the target is chosen before the sacrifice (CR 601.2c, h)"
    );
    let hammer = graveyard(&mut g, 0, "Loxodon Warhammer");
    graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastWith(card, ring));
    assert_eq!(object_targets(&g), [hammer]);
    settle(&mut g);
    assert_eq!(
        (zone(&g, hammer), zone(&g, ring)),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn skeletal_scrying_exiles_x_cards() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Skeletal Scrying");
    let pile: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 0, "Opt")).collect();
    let l = g.legal_actions();
    assert!((0..=3).all(|x| l.contains(&Action::CastX(card, x))));
    assert!(!l.contains(&Action::CastX(card, 4)), "three cards");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::CastX(card, 2));
    run(&mut g, answers(&[], &[pile[2], pile[0]]));
    assert_eq!((g.players[0].hand.len(), life(&g)[0]), (cards - 1 + 2, 38));
    assert_eq!(
        (zone(&g, pile[0]), zone(&g, pile[1]), zone(&g, pile[2])),
        (Zone::Exile, Zone::Graveyard, Zone::Exile)
    );
    assert_eq!(tapped_lands(&g, 0), 3);
}

#[test]
fn eliminate_the_competition_destroys_x_creatures() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Eliminate the Competition");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let lion = put(&mut g, 1, "Savannah Lions");
    act(&mut g, Action::CastX(card, 2));
    run(&mut g, answers(&[obj(angel), obj(lion)], &[]));
    for x in [a, b, angel, lion] {
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    assert_eq!(tapped_lands(&g, 0), 5);
}

#[test]
fn stir_up_trouble_deadly_precision_and_silence_the_echo() {
    for (name, sacrificed, paid) in [
        ("Stir Up Trouble", 1, 5),
        ("Deadly Precision", 1, 5),
        ("Silence the Echo", 2, 5),
    ] {
        let mut g = game2();
        let card = hand(&mut g, 0, name);
        let again = hand(&mut g, 0, name);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let ring = put(&mut g, 0, "Sol Ring");
        let angel = put(&mut g, 1, "Serra Angel");
        let lion = put(&mut g, 1, "Savannah Lions");
        tap(&mut g, ring);
        assert_eq!(can(&g, Action::CastWith(card, ring)), name != "Silence the Echo");
        act(&mut g, Action::CastWith(card, bear));
        run(&mut g, pick(vec![obj(angel)]));
        assert_eq!(
            (zone(&g, angel), zone(&g, bear)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!(tapped_lands(&g, 0), sacrificed, "{name}");
        cast_with(&mut g, again, pick(vec![obj(lion)]));
        assert_eq!(
            (zone(&g, lion), zone(&g, ring)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!(tapped_lands(&g, 0), sacrificed + paid, "{name}");
    }
}

// ---------------------------------------------------------------- kickers

#[test]
fn stomped_by_the_foot_vaynes_treachery_and_eject_the_warp_core() {
    for (name, kicked) in [
        ("Stomped by the Foot", 5),
        ("Vayne's Treachery", 6),
        ("Eject the Warp Core", 6),
    ] {
        let mut g = game2();
        let card = hand(&mut g, 0, name);
        let again = hand(&mut g, 0, name);
        let ring = put(&mut g, 0, "Sol Ring");
        let wurm = put(&mut g, 1, "Shivan Dragon");
        let dino = put(&mut g, 1, "Colossal Dreadmaw");
        cast_with(&mut g, card, pick(vec![obj(wurm)]));
        assert_eq!((g.power(wurm), g.toughness(wurm)), (3, 3));
        assert_eq!(zone(&g, ring), Zone::Battlefield);
        act(&mut g, Action::CastWith(again, ring));
        run(&mut g, pick(vec![obj(dino)]));
        assert_eq!(zone(&g, ring), Zone::Graveyard);
        if kicked == 6 {
            assert_eq!(zone(&g, dino), Zone::Graveyard);
        } else {
            assert_eq!((g.power(dino), g.toughness(dino)), (1, 1));
        }
    }
}

#[test]
fn chocobo_kick_doubles_for_a_returned_land() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n - 1 - (n == 4) as usize;
        let card = hand(&mut g, 0, "Chocobo Kick");
        let again = hand(&mut g, 0, "Chocobo Kick");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let dino = put(&mut g, q, "Colossal Dreadmaw");
        cast_with(&mut g, card, pick(vec![obj(bear), obj(dino)]));
        assert_eq!(g.obj(dino).damage, 2);
        let land = named(&g, 0, "Island")[0];
        act(&mut g, Action::CastWith(again, land));
        run(&mut g, pick(vec![obj(bear), obj(dino)]));
        assert_eq!((zone(&g, land), zone(&g, dino)), (Zone::Hand, Zone::Graveyard));
    }
}

#[test]
fn thieving_skydiver_steals_up_to_x() {
    let mut g = game2();
    let sky = hand(&mut g, 0, "Thieving Skydiver");
    let plain = hand(&mut g, 0, "Thieving Skydiver");
    let ring = put(&mut g, 1, "Sol Ring");
    let hammer = put(&mut g, 1, "Loxodon Warhammer");
    assert!(!can(&g, Action::CastX(sky, 0)), "X can't be 0");
    act(&mut g, Action::Cast(plain));
    settle(&mut g);
    assert_eq!(
        (g.obj(ring).controller, tapped_lands(&g, 0)),
        (1, 2),
        "not kicked"
    );
    act(&mut g, Action::CastX(sky, 2));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = object_targets(g);
        first(g)
    });
    assert_eq!(offered, [ring], "the Warhammer costs {{3}}");
    assert_eq!((g.obj(ring).controller, tapped_lands(&g, 0)), (0, 6));
    let third = hand(&mut g, 0, "Thieving Skydiver");
    act(&mut g, Action::CastX(third, 3));
    run(&mut g, pick(vec![obj(hammer)]));
    assert_eq!(g.obj(hammer).controller, 0);
    assert_eq!(g.obj(hammer).attached_to.map(|t| t.0), Some(third));
    assert_eq!(g.power(third), 5);
}

#[test]
fn inscription_of_abundance_one_or_any_number() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = if n == 4 { 2 } else { 1 };
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Savannah Lions");
        let angel = put(&mut g, q, "Serra Angel");
        let one = hand(&mut g, 0, "Inscription of Abundance");
        act(&mut g, Action::CastModal(one, 1));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!((life(&g)[q], tapped_lands(&g, 0)), (44, 2));
        // All three, kicked: the counters before the fight, in the order printed.
        let all = hand(&mut g, 0, "Inscription of Abundance");
        act(&mut g, Action::CastModal(all, 10));
        run(
            &mut g,
            answers(&[obj(bear), Target::Player(0), obj(bear), obj(theirs)], &[]),
        );
        assert_eq!((counters(&g, bear), g.obj(bear).damage), (2, 2));
        assert_eq!((life(&g)[0], zone(&g, theirs)), (44, Zone::Graveyard));
        assert_eq!((tapped_lands(&g, 0), zone(&g, angel)), (7, Zone::Battlefield));
        // "Any number" may be none (CR 700.2).
        let none = hand(&mut g, 0, "Inscription of Abundance");
        act(&mut g, Action::CastModal(none, 3));
        settle(&mut g);
        assert_eq!((tapped_lands(&g, 0), counters(&g, bear)), (12, 2));
    }
}

// ---------------------------------------------------------------- escalate, tiered, strive

#[test]
fn collective_effort_taps_a_creature_for_each_mode_past_the_first() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = if n == 4 { 2 } else { 1 };
        let card = hand(&mut g, 0, "Collective Effort");
        let angel = put(&mut g, q, "Serra Angel");
        let anthem = put(&mut g, q, "Glorious Anthem");
        let bear = put(&mut g, q, "Grizzly Bears");
        assert!(can(&g, Action::CastModal(card, 0)) && !can(&g, Action::CastModal(card, 3)));
        let elf = put(&mut g, 0, "Llanowar Elves");
        let lion = put(&mut g, 0, "Savannah Lions");
        let other = put(&mut g, 0, "Savannah Lions");
        g.objects[elf.0 as usize].since_turn = g.turn; // summoning sick: still a cost (CR 302.6)
        act(&mut g, Action::CastModal(card, 6));
        assert_eq!(asked(&g), Some(W4cAddcostAsk::Tap));
        run(
            &mut g,
            answers(&[obj(angel), obj(anthem), Target::Player(q)], &[elf, other]),
        );
        assert_eq!(
            (zone(&g, angel), zone(&g, anthem)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert_eq!((counters(&g, bear), counters(&g, lion)), (1, 0));
        assert!(g.obj(elf).tapped && g.obj(other).tapped && !g.obj(lion).tapped);
        assert_eq!(tapped_lands(&g, 0), 3);
    }
}

#[test]
fn clouds_limit_break_tiers() {
    let mut g = multi(4);
    let theirs: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let second = put(&mut g, 2, "Serra Angel");
    let ready = put(&mut g, 3, "Savannah Lions");
    for &x in theirs.iter().chain([&second]) {
        tap(&mut g, x);
    }
    let cross = hand(&mut g, 0, "Cloud's Limit Break");
    act(&mut g, Action::CastModal(cross, 0));
    assert!(!object_targets(&g).contains(&ready), "untapped");
    run(&mut g, pick(vec![obj(theirs[1])]));
    assert_eq!((zone(&g, theirs[1]), tapped_lands(&g, 0)), (Zone::Graveyard, 2));
    let beam = hand(&mut g, 0, "Cloud's Limit Break");
    act(&mut g, Action::CastModal(beam, 1));
    act(&mut g, Action::Target(obj(second)));
    assert!(!object_targets(&g).contains(&theirs[2]), "the same controller");
    run(&mut g, answers(&[obj(theirs[3])], &[]));
    assert_eq!(
        (zone(&g, second), zone(&g, theirs[3])),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!((zone(&g, theirs[2]), tapped_lands(&g, 0)), (Zone::Battlefield, 5));
    // The first two tiers may have used up the Plains: this one needs {W}{W}.
    leave_each(&mut g, 0, 5);
    let omni = hand(&mut g, 0, "Cloud's Limit Break");
    act(&mut g, Action::CastModal(omni, 2));
    settle(&mut g);
    assert_eq!(
        (zone(&g, theirs[0]), zone(&g, theirs[2])),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!((zone(&g, ready), tapped_lands(&g, 0)), (Zone::Battlefield, 6));
}

#[test]
fn launch_the_fleet_costs_more_for_each_target() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Launch the Fleet");
    let team: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    leave_each(&mut g, 0, 0);
    let plains = named(&g, 0, "Plains");
    for &x in &plains[..3] {
        g.objects[x.0 as usize].tapped = false;
    }
    act(&mut g, Action::Cast(card));
    for &t in &team[..3] {
        act(&mut g, Action::Target(obj(t)));
    }
    assert!(object_targets(&g).is_empty(), "three mana pays for three targets");
    run(&mut g, first);
    assert_eq!(tapped_lands(&g, 0), 25);
    attack(&mut g, &[(team[0], 1), (team[1], 1), (team[3], 1)]);
    to_main2(&mut g, first);
    let soldiers = tokens(&g, 0, "Soldier");
    assert_eq!(soldiers.len(), 2);
    assert!(soldiers.iter().all(|&s| g.obj(s).tapped));
    assert_eq!(life(&g)[1], 40 - 6 - 2);
    // Until end of turn.
    turn_of(&mut g, 5, 0);
    attack(&mut g, &[(team[0], 1)]);
    to_main2(&mut g, first);
    assert_eq!(tokens(&g, 0, "Soldier").len(), 2);
}

#[test]
fn launch_the_fleets_soldier_attacks_who_you_choose() {
    let mut g = multi(4);
    let card = hand(&mut g, 0, "Launch the Fleet");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(card));
    run(&mut g, answers(&[obj(bear)], &[]));
    attack(&mut g, &[(bear, 2)]);
    let mut choices = Vec::new();
    to_main2(&mut g, |g| {
        choices = g.legal_actions();
        Action::ChoosePlayer(3)
    });
    for q in 1..4 {
        assert!(choices.contains(&Action::ChoosePlayer(q)), "{choices:?}");
    }
    assert_eq!(life(&g), [40, 40, 38, 39]);
}

// ---------------------------------------------------------------- flashback costs

#[test]
fn deep_analysis_flashback_pays_life() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = if n == 4 { 2 } else { 1 };
        let card = hand(&mut g, 0, "Deep Analysis");
        let cards = g.players[q].hand.len();
        cast_with(&mut g, card, pick(vec![Target::Player(q)]));
        assert_eq!(g.players[q].hand.len(), cards + 2);
        assert_eq!((life(&g)[0], tapped_lands(&g, 0)), (40, 4));
        g.players[0].life = 2;
        assert!(!can(&g, Action::CastFlashback(card)), "CR 119.4");
        g.players[0].life = 40;
        act(&mut g, Action::CastFlashback(card));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(g.players[q].hand.len(), cards + 4);
        assert_eq!((life(&g)[0], tapped_lands(&g, 0)), (37, 6));
        assert_eq!(zone(&g, card), Zone::Exile);
    }
}

#[test]
fn battle_screech_flashback_taps_three_white_creatures() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Battle Screech");
    let lion = put(&mut g, 0, "Savannah Lions");
    let bear = put(&mut g, 0, "Grizzly Bears");
    leave_each(&mut g, 0, 5);
    cast_with(&mut g, card, first);
    let birds = tokens(&g, 0, "Bird");
    assert_eq!(birds.len(), 2);
    assert!(g.keywords(birds[0]).has(Keywords::FLYING));
    leave_each(&mut g, 0, 0);
    tap(&mut g, lion);
    assert!(
        !can(&g, Action::CastFlashback(card)),
        "two untapped white creatures"
    );
    g.objects[lion.0 as usize].tapped = false;
    let angel = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::CastFlashback(card));
    assert!(!can(&g, Action::Pick(bear)), "not white");
    run(&mut g, answers(&[], &[lion, birds[0], birds[1]]));
    assert_eq!(tokens(&g, 0, "Bird").len(), 4);
    assert!([lion, birds[0], birds[1]].iter().all(|&x| g.obj(x).tapped));
    assert!(!g.obj(angel).tapped && !g.obj(bear).tapped);
    assert_eq!(zone(&g, card), Zone::Exile);
}

// ---------------------------------------------------------------- life instead of mana

#[test]
fn demon_of_fates_design_casts_one_enchantment_a_turn_for_life() {
    let mut g = game2();
    let demon = put(&mut g, 0, "Demon of Fate's Design");
    let study = hand(&mut g, 0, "Rhystic Study");
    let anthem = hand(&mut g, 0, "Glorious Anthem");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    assert!(can(&g, Action::Cast(study)) && !can(&g, Action::CastWith(bear, demon)));
    g.players[0].life = 2;
    assert!(!can(&g, Action::CastWith(study, demon)), "CR 119.4");
    g.players[0].life = 40;
    act(&mut g, Action::CastWith(study, demon));
    settle(&mut g);
    assert_eq!((life(&g)[0], tapped_lands(&g, 0)), (37, 0));
    assert_eq!(
        (zone(&g, study), zone(&g, demon)),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert!(
        !can(&g, Action::CastWith(anthem, demon)),
        "once each of your turns"
    );
    assert!(can(&g, Action::Cast(anthem)));
    // "Another enchantment": the Demon is one too.
    assert!(!can(&g, Action::ActivateWith(demon, 0, demon)));
    act(&mut g, Action::ActivateWith(demon, 0, study));
    settle(&mut g);
    assert_eq!((g.power(demon), g.toughness(demon)), (9, 6));
    assert_eq!((zone(&g, study), tapped_lands(&g, 0)), (Zone::Graveyard, 3));
    turn_of(&mut g, 5, 0);
    assert_eq!(g.power(demon), 6);
    act(&mut g, Action::CastWith(anthem, demon));
    settle(&mut g);
    assert_eq!(life(&g)[0], 34);
}

#[test]
fn a_spell_cast_for_life_still_pays_increases() {
    // CR 118.9d: Thalia's {1} applies to an alternative cost too.
    let mut g = game2();
    let demon = put(&mut g, 0, "Demon of Fate's Design");
    put(&mut g, 1, "Thalia, Guardian of Thraben");
    let study = hand(&mut g, 0, "Rhystic Study");
    act(&mut g, Action::CastWith(study, demon));
    settle(&mut g);
    assert_eq!((life(&g)[0], tapped_lands(&g, 0)), (37, 1));
}

#[test]
fn anrakyr_casts_an_artifact_for_life() {
    let mut g = game2();
    let anrakyr = put(&mut g, 0, "Anrakyr the Traveller");
    let ring = hand(&mut g, 0, "Sol Ring");
    let stone = graveyard(&mut g, 0, "Mind Stone");
    let hammer = graveyard(&mut g, 0, "Loxodon Warhammer");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    leave_each(&mut g, 0, 0);
    g.players[0].life = 2;
    attack(&mut g, &[(anrakyr, 1)]);
    while !matches!(g.pending, Pending::FreeCast(_)) {
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    assert!(
        l.contains(&Action::Cast(ring)) && l.contains(&Action::Cast(stone)),
        "{l:?}"
    );
    assert!(
        !l.contains(&Action::Cast(hammer)),
        "3 life, and only 2 to pay (CR 119.4)"
    );
    assert!(!l.contains(&Action::Cast(bear)) && l.contains(&Action::PassPriority));
    g.players[0].life = 40;
    act(&mut g, Action::Cast(stone));
    assert!(!matches!(g.pending, Pending::FreeCast(_)), "one spell");
    settle(&mut g);
    assert_eq!((life(&g)[0], zone(&g, stone)), (38, Zone::Battlefield));
    assert_eq!((zone(&g, ring), zone(&g, hammer)), (Zone::Hand, Zone::Graveyard));
}

#[test]
fn liesa_pays_her_commander_tax_in_life() {
    let mut g = game_led_by(2, 5, "Liesa, Shroud of Dusk");
    let liesa = *g
        .command
        .iter()
        .find(|&&c| g.obj(c).owner == 0)
        .expect("the commander");
    g.objects[liesa.0 as usize].command_zone_casts = 2;
    g.players[0].life = 3;
    assert!(
        !can(&g, Action::Cast(liesa)),
        "4 life, and only 3 to pay (CR 119.4)"
    );
    g.players[0].life = 40;
    leave_each(&mut g, 0, 1);
    for x in named(&g, 0, "Plains").into_iter().take(2) {
        g.objects[x.0 as usize].tapped = false;
    }
    let before = tapped_lands(&g, 0);
    act(&mut g, Action::Cast(liesa));
    settle(&mut g);
    assert_eq!(zone(&g, liesa), Zone::Battlefield);
    assert_eq!(
        (life(&g)[0], tapped_lands(&g, 0) - before),
        (36, 5),
        "{{2}}{{W}}{{W}}{{B}} and 4 life"
    );
    assert_eq!(g.obj(liesa).command_zone_casts, 3);
}

#[test]
fn liesa_costs_the_caster_two_life() {
    let mut g = multi(4);
    put(&mut g, 0, "Liesa, Shroud of Dusk");
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    assert_eq!(life(&g), [38, 40, 40, 40]);
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(2));
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), [38, 40, 38, 37], "only the player who cast it");
}

// ---------------------------------------------------------------- timing

#[test]
fn harbinger_of_the_tides_has_flash_for_two_more() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = if n == 4 { 2 } else { 1 };
        let card = hand(&mut g, 0, "Harbinger of the Tides");
        let main = g.legal_actions();
        assert!(main.contains(&Action::Cast(card)) && !main.contains(&Action::CastKicked(card)));
        turn_of(&mut g, 3 + q as u32, q);
        let dino = put(&mut g, q, "Colossal Dreadmaw");
        let ready = put(&mut g, q, "Grizzly Bears");
        let mine = put(&mut g, 0, "Grizzly Bears");
        tap(&mut g, dino);
        tap(&mut g, mine);
        while g.pending != Pending::Priority(0) {
            act(&mut g, Action::PassPriority);
        }
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Cast(card)) && l.contains(&Action::CastKicked(card)));
        act(&mut g, Action::CastKicked(card));
        let mut offered = Vec::new();
        run(&mut g, |g| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                offered = object_targets(g);
            }
            yes_or_first(g)
        });
        assert_eq!((zone(&g, card), tapped_lands(&g, 0)), (Zone::Battlefield, 4));
        assert_eq!(
            offered,
            [dino],
            "tapped, and an opponent's (not {ready:?} or {mine:?})"
        );
        assert_eq!(zone(&g, dino), Zone::Hand);
    }
}

#[test]
fn rout_on_an_opponents_turn() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Rout");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    assert!(can(&g, Action::Cast(card)) && !can(&g, Action::CastKicked(card)));
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    assert!(!can(&g, Action::Cast(card)));
    act(&mut g, Action::CastKicked(card));
    settle(&mut g);
    assert_eq!(
        (zone(&g, mine), zone(&g, theirs)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    assert_eq!(tapped_lands(&g, 0), 7);
}

#[test]
fn harbinger_with_three_lands_waits_for_your_main_phase() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Harbinger of the Tides");
    turn_of(&mut g, 4, 1);
    leave_each(&mut g, 0, 0);
    for x in named(&g, 0, "Island").into_iter().take(3) {
        g.objects[x.0 as usize].tapped = false;
    }
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(!castable(&g, card));
}

// ---------------------------------------------------------------- commander ninjutsu

#[test]
fn yuriko_enters_attacking_from_the_command_zone() {
    for n in [2, 4] {
        let mut g = game_led_by(n, 5, "Yuriko, the Tiger's Shadow");
        g.multi_combat = n > 2;
        let q = if n == 4 { 2 } else { 1 };
        let yuriko = *g
            .command
            .iter()
            .find(|&&c| g.obj(c).owner == 0)
            .expect("the commander");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let top = g.add_card(0, cid("Serra Angel"), Zone::Library);
        assert!(
            !can(&g, Action::ActivateWith(yuriko, 1, bear)),
            "only once it's unblocked"
        );
        attack(&mut g, &[(bear, q)]);
        to_blocks(&mut g, 0);
        act(&mut g, Action::ActivateWith(yuriko, 1, bear));
        assert_eq!((zone(&g, bear), zone(&g, yuriko)), (Zone::Hand, Zone::Command));
        to_main2(&mut g, first);
        assert_eq!((zone(&g, yuriko), zone(&g, top)), (Zone::Battlefield, Zone::Hand));
        assert!(g.obj(yuriko).tapped);
        assert_eq!(g.obj(yuriko).command_zone_casts, 0, "not cast (CR 702.49d)");
        assert_eq!(tapped_lands(&g, 0), 2);
        let want: Vec<i32> = (0..n)
            .map(|p| 40 - if p == 0 { 0 } else { 5 } - (p == q) as i32)
            .collect();
        assert_eq!(life(&g), want, "1 damage to seat {q}, then 5 life each");
    }
}

#[test]
fn yuriko_enters_from_the_hand_too() {
    let mut g = game2();
    let yuriko = hand(&mut g, 0, "Yuriko, the Tiger's Shadow");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let blocked = put(&mut g, 0, "Savannah Lions");
    let wall = put(&mut g, 1, "Aegis Turtle");
    attack(&mut g, &[(bear, 1), (blocked, 1)]);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let block = Action::Block {
        blocker: wall,
        attacker: blocked,
    };
    act(&mut g, block);
    act(&mut g, Action::FinishBlocks);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    assert!(!can(&g, Action::ActivateWith(yuriko, 0, blocked)), "blocked");
    assert!(
        !can(&g, Action::ActivateWith(yuriko, 1, bear)),
        "that one's from the command zone"
    );
    act(&mut g, Action::ActivateWith(yuriko, 0, bear));
    to_main2(&mut g, first);
    assert_eq!(
        (zone(&g, yuriko), zone(&g, bear)),
        (Zone::Battlefield, Zone::Hand)
    );
    assert_eq!(life(&g), [40, 39], "a Plains has mana value 0");
}

// ---------------------------------------------------------------- web-slinging

#[test]
fn web_slinging_returns_a_tapped_creature() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Spider-Man, Web-Slinger");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    tap(&mut g, theirs);
    assert!(!can(&g, Action::CastWith(card, bear)), "untapped");
    tap(&mut g, bear);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(card)) && l.contains(&Action::CastWith(card, bear)));
    assert!(!l.contains(&Action::CastWith(card, theirs)));
    act(&mut g, Action::CastWith(card, bear));
    assert_eq!(zone(&g, bear), Zone::Hand, "a cost");
    settle(&mut g);
    assert_eq!((zone(&g, card), tapped_lands(&g, 0)), (Zone::Battlefield, 1));
}

#[test]
fn brooklyn_visionary_finds_a_land() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Spider-Man, Brooklyn Visionary");
    let bear = put(&mut g, 0, "Grizzly Bears");
    tap(&mut g, bear);
    let lands = named(&g, 0, "Plains").len();
    act(&mut g, Action::CastWith(card, bear));
    settle(&mut g);
    assert_eq!((zone(&g, card), zone(&g, bear)), (Zone::Battlefield, Zone::Hand));
    assert_eq!(named(&g, 0, "Plains").len(), lands + 1);
    assert_eq!(
        tapped_lands(&g, 0),
        3 + 1,
        "{{2}}{{G}}, and the land entered tapped"
    );
}

#[test]
fn two_web_slinging_costs_are_a_choice() {
    // Amazing Spider-Man gives each legendary colored spell you cast web-slinging {G}{W}{U}
    // (CR 702.188): a card with its own has both, and its caster picks one (CR 118.9a).
    for (answer, cost) in [(0, 1), (1, 3)] {
        let mut g = game2();
        let peter = put(&mut g, 0, "Peter Parker // Amazing Spider-Man");
        act(&mut g, Action::Activate(peter, 0));
        settle(&mut g);
        assert_eq!(g.def_of(peter).name, "Amazing Spider-Man");
        leave_each(&mut g, 0, 5);
        let card = hand(&mut g, 0, "Spider-Man, Web-Slinger");
        let bear = put(&mut g, 0, "Grizzly Bears");
        tap(&mut g, bear);
        let same = g
            .legal_actions()
            .into_iter()
            .filter(|&a| a == Action::CastWith(card, bear))
            .count();
        assert_eq!(same, 1);
        act(&mut g, Action::CastWith(card, bear));
        assert_eq!(asked(&g), Some(W4cAddcostAsk::WebSlingingCost));
        assert_eq!(g.legal_actions(), [Action::Mode(0), Action::Mode(1)]);
        act(&mut g, Action::Mode(answer));
        settle(&mut g);
        assert_eq!((zone(&g, card), tapped_lands(&g, 0)), (Zone::Battlefield, cost));
        assert_eq!(zone(&g, bear), Zone::Hand);
    }
}

#[test]
fn spider_man_india_grows_a_creature_for_each_creature_spell() {
    let mut g = game2();
    let india = put(&mut g, 0, "Spider-Man India");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    assert_eq!(counters(&g, bear), 0);
    let lion = hand(&mut g, 0, "Savannah Lions");
    cast_with(&mut g, lion, pick(vec![obj(bear)]));
    assert_eq!((counters(&g, bear), counters(&g, india)), (1, 0));
    assert!(g.keywords(bear).has(Keywords::FLYING));
    // Web-slinging {1}{G}{W}.
    let second = hand(&mut g, 0, "Spider-Man India");
    tap(&mut g, bear);
    leave_each(&mut g, 0, 5);
    act(&mut g, Action::CastWith(second, bear));
    assert_eq!(tapped_lands(&g, 0), 3);
}

#[test]
fn spider_uk_draws_for_two_creatures() {
    for both in [false, true] {
        let mut g = game2();
        let uk = hand(&mut g, 0, "Spider-UK");
        let bear = put(&mut g, 0, "Grizzly Bears");
        tap(&mut g, bear);
        act(&mut g, Action::CastWith(uk, bear));
        settle(&mut g);
        assert_eq!(tapped_lands(&g, 0), 3);
        if both {
            cast_with(&mut g, bear, first);
        }
        let library = g.players[0].library.len();
        advance(&mut g, |g| g.turn == 4);
        let drawn = library - g.players[0].library.len();
        assert_eq!((life(&g)[0], drawn), if both { (42, 1) } else { (40, 0) });
    }
}

#[test]
fn spiders_man_remembers_web_slinging() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Spiders-Man, Heroic Horde");
    cast_with(&mut g, card, first);
    assert_eq!(
        (life(&g)[0], tokens(&g, 0, "Spider").len()),
        (40, 0),
        "cast for its mana cost"
    );
    let mut g = game2();
    let card = hand(&mut g, 0, "Spiders-Man, Heroic Horde");
    let bear = put(&mut g, 0, "Grizzly Bears");
    tap(&mut g, bear);
    act(&mut g, Action::CastWith(card, bear));
    settle(&mut g);
    let spiders = tokens(&g, 0, "Spider");
    assert_eq!((life(&g)[0], spiders.len(), tapped_lands(&g, 0)), (43, 2, 6));
    assert_eq!((g.power(spiders[0]), g.toughness(spiders[0])), (2, 1));
    assert!(g.keywords(spiders[0]).has(Keywords::REACH));
}

#[test]
fn spiders_man_killed_in_response_still_pays_off() {
    // The trigger's "if" looks at how that permanent was cast, though it's gone (CR 603.4, 608.2h).
    let mut g = game2();
    let card = hand(&mut g, 0, "Spiders-Man, Heroic Horde");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    tap(&mut g, bear);
    act(&mut g, Action::CastWith(card, bear));
    while zone(&g, card) != Zone::Battlefield {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), 1, "its trigger");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(card)));
    settle(&mut g);
    assert_eq!(zone(&g, card), Zone::Graveyard);
    assert_eq!((life(&g)[0], tokens(&g, 0, "Spider").len()), (43, 2));
}

#[test]
fn scarlet_spider_grows_by_the_returned_creature() {
    let mut g = game2();
    let card = hand(&mut g, 0, "Scarlet Spider, Ben Reilly");
    let angel = put(&mut g, 0, "Serra Angel");
    tap(&mut g, angel);
    act(&mut g, Action::CastWith(card, angel));
    settle(&mut g);
    assert_eq!(
        (counters(&g, card), g.power(card), tapped_lands(&g, 0)),
        (5, 9, 2)
    );
    let mut g = game2();
    let card = hand(&mut g, 0, "Scarlet Spider, Ben Reilly");
    cast_with(&mut g, card, first);
    assert_eq!((counters(&g, card), g.power(card)), (0, 4));
}

// ---------------------------------------------------------------- existing cards unchanged

/// Plays the same random game twice, one with this lane's hooks on, and checks that every offer,
/// in content and order, and every outcome is the same.
fn same_with_hooks_on(n: usize, seed: u64, cards: &[&str]) {
    let mut a = multi(n);
    for p in 0..n {
        for (i, name) in cards.iter().enumerate() {
            let zones = [
                Zone::Hand,
                Zone::Library,
                Zone::Hand,
                Zone::Graveyard,
                Zone::Battlefield,
            ];
            a.add_card(p, cid(name), zones[(i + p + seed as usize) % 5]);
        }
    }
    let mut b = a.clone();
    assert!(!a.w4ac.on);
    b.w4ac.on = true;
    let mut r = seed | 1;
    for step in 0..600 {
        let l = a.legal_actions();
        assert_eq!(l, b.legal_actions(), "seed {seed} step {step}: {:?}", a.pending);
        if l.is_empty() {
            break;
        }
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        let x = l[(r >> 8) as usize % l.len()];
        let (ea, eb) = (act(&mut a, x), act(&mut b, x));
        assert_eq!(
            format!("{ea:?}"),
            format!("{eb:?}"),
            "seed {seed} step {step}: {x:?}"
        );
        assert_eq!(life(&a), life(&b));
        assert_eq!((a.turn, a.step, a.pending), (b.turn, b.step, b.pending));
        assert_eq!(a.objects.len(), b.objects.len());
        for (x, y) in a.objects.iter().zip(&b.objects) {
            assert_eq!(
                (x.zone, x.controller, x.tapped, x.counters, x.zcc, x.x, x.kicked),
                (y.zone, y.controller, y.tapped, y.counters, y.zcc, y.x, y.kicked)
            );
        }
    }
}

#[test]
fn games_without_this_lanes_cards_are_unchanged() {
    // One or more existing cards at each hook: kicker, X, modes with costs, strive, a cost discount
    // by target, flash, sacrifice and discard costs, delve and flashback, ninjutsu, granted
    // web-slinging, sacrifice abilities, alternative costs, copies, commanders.
    let cards = [
        "Burst Lightning",
        "Starstorm",
        "Collective Resistance",
        "Solidarity of Heroes",
        "Cut Down",
        "Spectral Sailor",
        "Dread Return",
        "Think Twice",
        "Ink-Eyes, Servant of Oni",
        "Peter Parker // Amazing Spider-Man",
        "Skirk Prospector",
        "Viscera Seer",
        "Reverberate",
        "Requisition Raid",
        "Tear Asunder",
        "Captain Sisay",
        "Goblin Instigator",
        "Llanowar Elves",
        "Grizzly Bears",
        "Rhystic Study",
        "Snapcaster Mage",
        "Loxodon Warhammer",
        "Force of Will",
        "Dig Through Time",
        "Birthing Pod",
    ];
    let known: Vec<&str> = cards
        .into_iter()
        .filter(|n| {
            set("CMD")
                .unwrap()
                .index_of(n)
                .is_some_and(|i| set("CMD").unwrap().supported[i])
        })
        .collect();
    assert!(known.len() >= 20, "{known:?}");
    for seed in 1..=8 {
        same_with_hooks_on(2, seed * 7919, &known);
    }
    for seed in 1..=4 {
        same_with_hooks_on(4, seed * 104_729, &known);
    }
}

/// Random games with this lane's own cards: nothing offered is ever unpayable, and nothing panics.
#[test]
fn random_games_with_this_lanes_cards() {
    for seed in 1..=12u64 {
        let n = if seed % 3 == 0 { 4 } else { 2 };
        let mut g = multi(n);
        let names = bolt_cards::scripts::W4_C_ADDCOST_SCRIPTED;
        for p in 0..n {
            for (i, name) in names.iter().enumerate() {
                let zones = [
                    Zone::Hand,
                    Zone::Library,
                    Zone::Graveyard,
                    Zone::Library,
                    Zone::Battlefield,
                ];
                let z = zones[(i + p + seed as usize) % 5];
                let spell = !set("CMD").unwrap().defs[cid(name)].types.is_permanent();
                g.add_card(
                    p,
                    cid(name),
                    if spell && z == Zone::Battlefield {
                        Zone::Hand
                    } else {
                        z
                    },
                );
            }
        }
        g.cast_guard = false; // an offered cast that can't be paid panics instead of rolling back
        let mut r = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        for _ in 0..500 {
            let l = g.legal_actions();
            if l.is_empty() {
                break;
            }
            r ^= r << 13;
            r ^= r >> 7;
            r ^= r << 17;
            act(&mut g, l[(r >> 8) as usize % l.len()]);
        }
    }
}
