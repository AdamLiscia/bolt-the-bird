//! Cards push 4, engine lane cond. Scripts in src/scripts/w4_c_cond.rs, the conditions in bolt-core
//! game/w4c_cond.rs. Helpers copied from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::scripts::W4_C_COND_SCRIPTED;
use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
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

// ---- this lane's helpers ----

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn kw(g: &Game, x: ObjId, k: Keywords) -> bool {
    g.keywords(x).has(k)
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn untap(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

/// Seat 0 attacks seat `q` with `who`; stops after the declaration.
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat && g.n_players() > 2 {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// The first stop with priority in `step` of turn `turn`, what triggered then still on the stack.
fn at(g: &mut Game, turn: u32, step: Step) {
    advance(g, |g| {
        assert!(g.turn <= turn, "past turn {turn}");
        (g.turn, g.step) == (turn, step) && g.pending == Pending::Priority(g.active)
    });
}

/// `at`, then everything on the stack resolves.
fn through(g: &mut Game, turn: u32, step: Step) {
    at(g, turn, step);
    settle(g);
}

/// Wants these answers, the first that's legal; else the first legal action.
fn want(list: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        list.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at_object(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn at_player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// Casts `card` and passes until it has resolved, leaving what it triggered on the stack.
fn cast_only(g: &mut Game, card: ObjId) {
    act(g, Action::Cast(card));
    while zone(g, card) != Zone::Battlefield {
        act(g, Action::PassPriority);
    }
}

/// Seat 0 kills `x`.
fn murder(g: &mut Game, x: ObjId) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, at_object(x));
    while zone(g, m) == Zone::Stack {
        act(g, Action::PassPriority);
    }
    assert_ne!(zone(g, x), Zone::Battlefield);
}

/// The ability of `card` offered now (cycling, foretell), used and resolved.
fn use_from_hand(g: &mut Game, card: ObjId) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(x, _) if x == card))
        .expect("an ability in hand");
    act(g, a);
    settle(g);
}

/// Foretells `card`, then plays on to seat 0's next turn, `turn`.
fn foretell(g: &mut Game, card: ObjId, turn: u32) {
    use_from_hand(g, card);
    assert_eq!(zone(g, card), Zone::Exile);
    turn_of(g, turn, 0);
}

fn choose_type(g: &Game, t: &str) -> Action {
    let i = g.creature_type_options().iter().position(|o| o == t);
    Action::Mode(i.unwrap_or_else(|| panic!("{t} isn't offered")) as u8)
}

#[test]
fn every_lane_w4_c_cond_card_is_supported() {
    // Yavimaya Bloomsage: [needs:other] its prepared spell Channel gives a special action: "any time you
    // could activate a mana ability, you may pay 1 life. If you do, add {C}", until end of turn.
    for name in W4_C_COND_SCRIPTED {
        supported(name);
    }
}

// ---- An intervening "if" (CR 603.4) ----

#[test]
fn linvala_compares_with_one_opponent_at_a_time_four_seats() {
    let mut g = game_n(4);
    g.players[2].life = 41;
    put(&mut g, 2, "Bear Cub");
    put(&mut g, 2, "Grizzly Bears");
    let l = hand(&mut g, 0, "Linvala, the Preserver");
    cast_with(&mut g, l, first);
    assert_eq!(life(&g), [45, 40, 41, 40]);
    let angels = tokens(&g, 0, "Angel");
    assert_eq!(angels.len(), 1);
    assert_eq!(pt(&g, angels[0]), (3, 3));

    // One creature each is no more than Linvala alone, however many opponents have one.
    let mut g = game_n(4);
    for q in 1..4 {
        put(&mut g, q, "Bear Cub");
    }
    let l = hand(&mut g, 0, "Linvala, the Preserver");
    cast_only(&mut g, l);
    assert!(g.items.is_empty() && g.triggered.is_empty(), "neither triggers");
}

#[test]
fn linvala_checks_again_as_each_trigger_resolves() {
    let mut g = game_with(2, 8);
    g.players[1].life = 41;
    let bears = [put(&mut g, 1, "Bear Cub"), put(&mut g, 1, "Grizzly Bears")];
    let l = hand(&mut g, 0, "Linvala, the Preserver");
    cast_only(&mut g, l);
    assert_eq!(g.items.len(), 2);
    murder(&mut g, bears[0]); // one creature each now
    settle(&mut g);
    assert_eq!(life(&g), [45, 41]);
    assert!(tokens(&g, 0, "Angel").is_empty());
}

#[test]
fn obsessive_skinner_grows_on_each_opponents_upkeep_four_seats() {
    let mut g = game_n(4);
    let x = hand(&mut g, 0, "Obsessive Skinner");
    cast_with(&mut g, x, pick(vec![Target::Object(x)]));
    assert_eq!(g.obj(x).counters, 1, "as it enters");
    for c in ["Bear Cub", "Murder", "Divination"] {
        graveyard(&mut g, 0, c);
    }
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(x).counters, 1, "three card types");
    graveyard(&mut g, 0, "Forest");
    turn_of(&mut g, 5, 2);
    assert_eq!(g.obj(x).counters, 2, "seat 2's upkeep");
    turn_of(&mut g, 7, 0);
    assert_eq!(g.obj(x).counters, 3, "seat 3's, not seat 0's own");
}

/// Ian with a Bonesplitter attacks seat `q`, the trigger aimed at the same player.
fn ian(g: &mut Game, q: usize) -> (ObjId, ObjId) {
    let ian = put(g, 0, "Ian the Reckless");
    let axe = put(g, 0, "Bonesplitter");
    let zcc = g.obj(ian).zcc;
    g.objects[axe.0 as usize].attached_to = Some((ian, zcc));
    attack(g, &[ian], q);
    act(g, at_player(q));
    (ian, axe)
}

#[test]
fn ian_the_reckless_hits_you_and_seat_2_four_seats() {
    let mut g = multi(4);
    ian(&mut g, 2);
    run(&mut g, yes_or_first);
    assert_eq!(life(&g), [36, 40, 36, 40], "power 4, before combat damage");

    let mut g = multi(4);
    ian(&mut g, 2);
    run(&mut g, no_or_first);
    assert_eq!(life(&g), [40; 4], "you may");

    let mut g = multi(4);
    let plain = put(&mut g, 0, "Ian the Reckless");
    attack(&mut g, &[plain], 2);
    assert!(g.items.is_empty(), "not modified");
    assert!(matches!(g.pending, Pending::Priority(_)));
}

#[test]
fn ian_the_reckless_is_looked_at_as_he_last_was() {
    // Killed in response: he was modified, with power 4 (CR 608.2h).
    let mut g = game2();
    let (x, _) = ian(&mut g, 1);
    murder(&mut g, x);
    run(&mut g, yes_or_first);
    assert_eq!(life(&g), [36, 36]);
    // The Equipment destroyed in response: he isn't modified as the trigger resolves.
    let mut g = game2();
    let (_, axe) = ian(&mut g, 1);
    let d = hand(&mut g, 0, "Disenchant");
    act(&mut g, Action::Cast(d));
    act(&mut g, at_object(axe));
    run(&mut g, yes_or_first);
    assert_eq!(zone(&g, axe), Zone::Graveyard);
    assert_eq!(life(&g), [40, 40]);
}

/// Redemption Choir cast with creatures of two other powers, and `card` in the graveyard.
fn choir(g: &mut Game, card: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    put(g, 0, "Memnite");
    let c = graveyard(g, 0, card);
    let x = hand(g, 0, "Redemption Choir");
    cast_with(g, x, f);
    c
}

#[test]
fn redemption_choir_returns_a_card_with_coven() {
    let mut g = game2();
    let c = choir(&mut g, "Sol Ring", first);
    assert_eq!(zone(&g, c), Zone::Graveyard, "powers 1 and 3 only");
    let mut g = game2();
    put(&mut g, 0, "Bear Cub");
    let c = choir(&mut g, "Sol Ring", first);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    // And as it attacks, on a later turn.
    let again = graveyard(&mut g, 0, "Sol Ring");
    turn_of(&mut g, 5, 0);
    let x = named(&g, 0, "Redemption Choir")[0];
    attack(&mut g, &[x], 1);
    settle(&mut g);
    assert_eq!(zone(&g, again), Zone::Battlefield);
}

#[test]
fn redemption_choir_returns_auras_attached() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Bear Cub");
    let c = choir(&mut g, "Rancor", want(vec![Action::Pick(bear)])); // chosen, not targeted (CR 303.4f)
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(bear));
    assert_eq!(pt(&g, bear), (4, 2));

    // Animate Dead enters enchanting a creature card in a graveyard, and brings it back.
    let mut g = game2();
    put(&mut g, 0, "Bear Cub");
    let big = graveyard(&mut g, 1, "Colossal Dreadmaw");
    let c = choir(&mut g, "Animate Dead", want(vec![Action::Pick(big)]));
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(big));
    assert_eq!((zone(&g, big), g.obj(big).controller), (Zone::Battlefield, 0));
}

#[test]
fn redemption_choir_returns_a_curse_on_seat_2_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Bear Cub");
    let c = choir(&mut g, "Curse of Opulence", want(vec![Action::ChoosePlayer(2)]));
    assert_eq!(
        (zone(&g, c), g.obj(c).enchanted_player),
        (Zone::Battlefield, Some(2))
    );
}

#[test]
fn dawnhart_wardens_pump_with_coven() {
    let mut g = game2();
    put(&mut g, 0, "Dawnhart Wardens");
    let bear = put(&mut g, 0, "Bear Cub");
    through(&mut g, 3, Step::BeginCombat);
    assert_eq!(pt(&g, bear), (2, 2), "two different powers");
    let mut g = game2();
    let w = put(&mut g, 0, "Dawnhart Wardens");
    let bear = put(&mut g, 0, "Bear Cub");
    put(&mut g, 0, "Memnite");
    through(&mut g, 3, Step::BeginCombat);
    assert_eq!((pt(&g, w), pt(&g, bear)), ((4, 3), (3, 2)));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, bear), (2, 2), "until end of turn");
}

#[test]
fn titan_hunter_hits_the_player_whose_end_step_it_is_four_seats() {
    let mut g = game_n(4);
    let x = put(&mut g, 0, "Titan Hunter");
    let bear = put(&mut g, 0, "Bear Cub");
    act(&mut g, Action::ActivateWith(x, 0, bear));
    settle(&mut g);
    assert_eq!(life(&g), [44, 40, 40, 40]);
    turn_of(&mut g, 4, 1);
    assert_eq!(life(&g), [44, 40, 40, 40], "a creature died");
    turn_of(&mut g, 6, 3);
    assert_eq!(
        life(&g),
        [44, 36, 36, 40],
        "seats 1 and 2, each on their own turn"
    );
}

#[test]
fn titan_hunter_checks_again_as_it_resolves() {
    let mut g = game2();
    put(&mut g, 0, "Titan Hunter");
    let bear = put(&mut g, 1, "Bear Cub");
    at(&mut g, 3, Step::End);
    assert_eq!(g.items.len(), 1);
    murder(&mut g, bear);
    settle(&mut g);
    assert_eq!(life(&g), [40, 40]);
}

#[test]
fn tallyman_of_nurgle_counts_the_creatures_that_died() {
    for (n, change) in [(0, 0), (1, 1), (6, 1), (7, 7)] {
        let mut g = game2();
        // On either side; they needn't be yours.
        for i in 0..n {
            put(&mut g, i % 2, "Bear Cub");
        }
        let w = hand(&mut g, 0, "Wrath of God");
        cast_with(&mut g, w, first);
        put(&mut g, 0, "Tallyman of Nurgle");
        at(&mut g, 3, Step::End);
        let before = g.players[0].hand.len();
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before + change, "{n} died");
        assert_eq!(life(&g), [40 - change as i32, 40], "{n} died");
    }
}

#[test]
fn archpriest_of_iona_counts_the_party() {
    let mut g = game2();
    let a = put(&mut g, 0, "Archpriest of Iona"); // a Cleric
    assert_eq!(pt(&g, a), (1, 2));
    put(&mut g, 0, "Elvish Warrior");
    put(&mut g, 0, "Elvish Warrior");
    assert_eq!(pt(&g, a), (2, 2), "up to one of each");
    put(&mut g, 0, "Picklock Prankster // Free the Fae"); // a Rogue
    at(&mut g, 3, Step::BeginCombat);
    assert!(g.items.is_empty(), "three isn't a full party");

    let mut g = game2();
    let a = put(&mut g, 0, "Archpriest of Iona");
    for c in [
        "Elvish Warrior",
        "Picklock Prankster // Free the Fae",
        "Snapcaster Mage",
    ] {
        put(&mut g, 0, c);
    }
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.step, Step::BeginCombat);
    act(&mut g, at_object(a));
    settle(&mut g);
    assert!(pt(&g, a) == (5, 3) && kw(&g, a, Keywords::FLYING));
}

#[test]
fn charging_cinderhorn_burns_whoever_didnt_attack_four_seats() {
    let mut g = game_n(4);
    let x = put(&mut g, 0, "Charging Cinderhorn");
    turn_of(&mut g, 6, 3);
    assert_eq!(life(&g), [39, 38, 37, 40]);
    assert_eq!(g.obj(x).kind_counters, 3);

    let mut g = game2();
    let x = put(&mut g, 0, "Charging Cinderhorn");
    attack(&mut g, &[x], 1);
    turn_of(&mut g, 4, 1);
    assert_eq!(
        (life(&g), g.obj(x).kind_counters),
        (vec![40, 36], 0),
        "a creature attacked"
    );
}

#[test]
fn relic_retriever_makes_a_treasure_when_a_card_left_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Relic Retriever");
    let c = graveyard(&mut g, 0, "Murder");
    let r = hand(&mut g, 0, "Regrowth");
    cast_with(&mut g, r, pick(vec![Target::Object(c)]));
    assert_eq!(zone(&g, c), Zone::Hand);
    turn_of(&mut g, 4, 1);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    turn_of(&mut g, 7, 0);
    assert_eq!(
        tokens(&g, 0, "Treasure").len(),
        1,
        "nothing left on the others' turns"
    );
}

#[test]
fn sigil_captain_grows_a_1_1_checked_twice() {
    let mut g = game2();
    put(&mut g, 0, "Sigil Captain");
    let small = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, small, first);
    assert_eq!(pt(&g, small), (3, 3));
    let bear = hand(&mut g, 0, "Bear Cub");
    cast_with(&mut g, bear, first);
    assert_eq!(pt(&g, bear), (2, 2));
    // No longer 1/1 as the trigger resolves.
    let small = hand(&mut g, 0, "Memnite");
    cast_only(&mut g, small);
    assert_eq!(g.items.len(), 1);
    g.objects[small.0 as usize].counters = 1;
    settle(&mut g);
    assert_eq!(pt(&g, small), (2, 2));
}

#[test]
fn spellpyre_phoenix_returns_after_two_cycled_cards() {
    for n in [1, 2] {
        let mut g = game2();
        let x = graveyard(&mut g, 0, "Spellpyre Phoenix");
        for name in ["Neutralize", "Miscalculation"].iter().take(n) {
            let c = hand(&mut g, 0, name);
            use_from_hand(&mut g, c);
            assert_eq!(zone(&g, c), Zone::Graveyard);
        }
        through(&mut g, 3, Step::End);
        assert_eq!(zone(&g, x) == Zone::Hand, n == 2, "{n} cycled");
    }
}

#[test]
fn spellpyre_phoenix_takes_back_a_card_with_cycling() {
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Neutralize");
    graveyard(&mut g, 0, "Murder"); // no cycling
    graveyard(&mut g, 0, "Krosan Tusker"); // a creature
    graveyard(&mut g, 1, "Miscalculation"); // not yours
    let x = hand(&mut g, 0, "Spellpyre Phoenix");
    let mut asked = false;
    cast_with(&mut g, x, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            asked = true;
            assert_eq!(object_targets(g), [c]);
        }
        yes_or_first(g)
    });
    assert!(asked);
    assert_eq!(zone(&g, c), Zone::Hand);
}

// ---- "Activate only if" ----

#[test]
fn baxter_building_draws_with_a_tough_creature() {
    let mut g = game2();
    let b = put(&mut g, 0, "Baxter Building");
    put(&mut g, 0, "Bear Cub");
    put(&mut g, 1, "Aegis Turtle");
    assert!(can(&g, Action::Activate(b, 0)) && !can(&g, Action::Activate(b, 1)));
    put(&mut g, 0, "Aegis Turtle"); // 0/5
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(b, 1));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), before + 1);

    let mut g = game2();
    let b = put(&mut g, 0, "Baxter Building");
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert_eq!(g.players[0].pool.len(), 4);
}

#[test]
fn sapseep_forest_wants_two_green_permanents() {
    let mut g = game2();
    let f = put(&mut g, 0, "Sapseep Forest");
    put(&mut g, 0, "Bear Cub");
    put(&mut g, 1, "Bear Cub");
    assert!(
        !can(&g, Action::Activate(f, 0)),
        "lands are colorless; theirs don't count"
    );
    put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert_eq!(life(&g), [41, 40]);
    let f = hand(&mut g, 0, "Sapseep Forest");
    act(&mut g, Action::PlayLand(f));
    assert!(g.obj(f).tapped);
}

/// Activates the Watchtower keeping the card it scries, then answers with `f`.
fn watchtower(g: &mut Game, w: ObjId, f: impl Fn(&Game) -> Action) {
    untap(g, 0);
    act(g, Action::Activate(w, 0));
    run(g, |g| match g.decision {
        Some(Decision::Scry { .. }) => Action::No,
        _ => f(g),
    });
}

#[test]
fn isolated_watchtower_wants_an_opponent_two_lands_ahead_four_seats() {
    let mut g = game_n(4);
    let w = put(&mut g, 0, "Isolated Watchtower"); // 26 lands
    for q in [1, 2, 2] {
        put(&mut g, q, "Plains");
    }
    assert!(!can(&g, Action::Activate(w, 0)), "seat 2 is one ahead");
    put(&mut g, 2, "Plains");
    let top = library(&mut g, 0, "Taiga");
    watchtower(&mut g, w, yes_or_first);
    assert_eq!(g.players[0].library.last(), Some(&top), "not a basic land");

    let top = library(&mut g, 0, "Island");
    watchtower(&mut g, w, no_or_first);
    assert_eq!(zone(&g, top), Zone::Library, "you may");
    watchtower(&mut g, w, yes_or_first);
    assert!(zone(&g, top) == Zone::Battlefield && g.obj(top).tapped);
}

#[test]
fn oathsworn_vampire_is_cast_from_the_graveyard_after_gaining_life() {
    let mut g = game2();
    let v = graveyard(&mut g, 0, "Oathsworn Vampire");
    let way = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, _) if x == v))
    };
    assert_eq!(way(&g), None);
    let f = put(&mut g, 0, "Sapseep Forest");
    put(&mut g, 0, "Bear Cub");
    put(&mut g, 0, "Bear Cub");
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    let a = way(&g).expect("life was gained");
    act(&mut g, a);
    settle(&mut g);
    assert!(zone(&g, v) == Zone::Battlefield && g.obj(v).tapped);
}

// ---- "As long as" ----

#[test]
fn soaring_thought_thief_watches_each_graveyard_four_seats() {
    let mut g = multi(4);
    let t = put(&mut g, 0, "Soaring Thought-Thief");
    let rogue = put(&mut g, 0, "Picklock Prankster // Free the Fae");
    let bear = put(&mut g, 0, "Bear Cub");
    let theirs = put(&mut g, 2, "Picklock Prankster // Free the Fae");
    for q in [1, 2] {
        for _ in 0..7 {
            graveyard(&mut g, q, "Plains");
        }
    }
    assert_eq!(pt(&g, t), (1, 3), "seven each");
    let sizes = |g: &Game| -> Vec<usize> { (0..4).map(|q| g.players[q].library.len()).collect() };
    let before = sizes(&g);
    attack(&mut g, &[t, rogue], 2);
    settle(&mut g);
    let after = sizes(&g);
    let milled: Vec<usize> = (0..4).map(|q| before[q] - after[q]).collect();
    assert_eq!(milled, [0, 2, 2, 2], "once, however many Rogues attack");
    assert_eq!((pt(&g, t), pt(&g, rogue)), ((2, 3), (2, 3)));
    assert_eq!((pt(&g, bear), pt(&g, theirs)), ((2, 2), (1, 3)));
}

// ---- An "if" in the effect: read only as it resolves (CR 608.2c) ----

#[test]
fn descend_upon_the_sinful_counts_after_exiling() {
    for (fourth, angels) in [(Zone::Graveyard, 1), (Zone::Battlefield, 0)] {
        let mut g = game2();
        for c in ["Forest", "Murder", "Sol Ring"] {
            graveyard(&mut g, 0, c);
        }
        let bear = g.add_card(0, cid("Bear Cub"), fourth);
        let theirs = put(&mut g, 1, "Bear Cub");
        let d = hand(&mut g, 0, "Descend upon the Sinful");
        cast_with(&mut g, d, first);
        assert_eq!(zone(&g, theirs), Zone::Exile);
        assert_eq!(zone(&g, bear) == Zone::Exile, fourth == Zone::Battlefield);
        // It's still on the stack itself: no sorcery in the graveyard yet.
        assert_eq!(tokens(&g, 0, "Angel").len(), angels);
    }
}

#[test]
fn akoum_hellkite_hits_seat_2_harder_for_a_mountain_four_seats() {
    for (land, damage) in [("Mountain", 2), ("Taiga", 2), ("Plains", 1)] {
        let mut g = game_n(4);
        put(&mut g, 0, "Akoum Hellkite");
        let l = hand(&mut g, 0, land);
        act(&mut g, Action::PlayLand(l));
        run(&mut g, pick(vec![Target::Player(2)]));
        assert_eq!(life(&g), [40, 40, 40 - damage, 40], "{land}");
    }
}

#[test]
fn akoum_hellkite_remembers_a_land_that_left() {
    for (land, damage) in [("Mountain", 2), ("Plains", 1)] {
        let mut g = game2();
        put(&mut g, 0, "Akoum Hellkite");
        let l = hand(&mut g, 0, land);
        act(&mut g, Action::PlayLand(l));
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        act(&mut g, at_player(1));
        let b = hand(&mut g, 0, "Beast Within");
        cast_with(&mut g, b, pick(vec![Target::Object(l)]));
        assert_eq!(zone(&g, l), Zone::Graveyard);
        assert_eq!(life(&g), [40, 40 - damage], "{land}, as it last existed");
    }
}

#[test]
fn poison_the_cup_scries_when_foretold() {
    for foretold in [false, true] {
        let mut g = game2();
        let bear = put(&mut g, 1, "Bear Cub");
        let c = hand(&mut g, 0, "Poison the Cup");
        if foretold {
            foretell(&mut g, c, 5);
        }
        let mut scried = 0;
        cast_with(&mut g, c, |g| {
            scried += matches!(g.decision, Some(Decision::Scry { .. })) as u8;
            first(g)
        });
        assert_eq!(zone(&g, bear), Zone::Graveyard);
        assert_eq!(scried, if foretold { 2 } else { 0 });
    }
}

#[test]
fn haunting_voyage_returns_two_or_all_of_a_type() {
    for foretold in [false, true] {
        let mut g = game2();
        let bears = ["Bear Cub", "Grizzly Bears", "Runeclaw Bear"].map(|c| graveyard(&mut g, 0, c));
        let other = graveyard(&mut g, 0, "Memnite");
        let v = hand(&mut g, 0, "Haunting Voyage");
        if foretold {
            foretell(&mut g, v, 5);
        }
        cast_with(&mut g, v, |g| match &g.decision {
            Some(Decision::ChooseCreatureType { .. }) => choose_type(g, "Bear"),
            Some(Decision::LookPick { cards, .. }) => {
                assert!(!cards.contains(&other) && can(g, Action::No), "up to two");
                want(vec![Action::Pick(bears[2]), Action::Pick(bears[0])])(g)
            }
            _ => first(g),
        });
        let back = bears.map(|b| zone(&g, b) == Zone::Battlefield);
        assert_eq!(back, [true, foretold, true]);
        assert_eq!(zone(&g, other), Zone::Graveyard);
    }
}

#[test]
fn majestic_myriarch_copies_keywords_each_combat_four_seats() {
    let mut g = game_n(4);
    let m = put(&mut g, 0, "Majestic Myriarch");
    assert_eq!(pt(&g, m), (2, 2));
    put(&mut g, 0, "Suntail Hawk");
    put(&mut g, 2, "Typhoid Rats"); // not yours
    assert_eq!(pt(&g, m), (4, 4));
    assert!(!kw(&g, m, Keywords::FLYING));
    through(&mut g, 3, Step::BeginCombat);
    assert!(kw(&g, m, Keywords::FLYING) && !kw(&g, m, Keywords::DEATHTOUCH));
    turn_of(&mut g, 5, 2);
    assert!(!kw(&g, m, Keywords::FLYING), "until end of turn");
    through(&mut g, 5, Step::BeginCombat);
    assert!(kw(&g, m, Keywords::FLYING), "each combat, seat 2's too");
}

#[test]
fn majestic_myriarch_only_looks_as_it_resolves() {
    // Its "if" ends the sentence: the ability triggers without a flier, and one that came since counts.
    let mut g = game2();
    let m = put(&mut g, 0, "Majestic Myriarch");
    at(&mut g, 3, Step::BeginCombat);
    assert_eq!(g.items.len(), 1);
    put(&mut g, 0, "Suntail Hawk");
    settle(&mut g);
    assert!(kw(&g, m, Keywords::FLYING));
}

#[test]
fn azors_gateway_turns_with_five_mana_values() {
    let mut g = game2();
    let a = put(&mut g, 0, "Azor's Gateway");
    // Mana values 0, 1, 2, 2 again, 3 and 5.
    let names = [
        "Memnite",
        "Dragon Sniper",
        "Bear Cub",
        "Grizzly Bears",
        "Murder",
        "Serra Angel",
    ];
    for (i, name) in names.iter().enumerate() {
        assert_eq!(
            (g.def_of(a).name.as_str(), g.players[0].life),
            ("Azor's Gateway", 40),
            "{i} exiled"
        );
        g.objects[a.0 as usize].tapped = false;
        let c = hand(&mut g, 0, name);
        act(&mut g, Action::Activate(a, 0));
        run(&mut g, want(vec![Action::Pick(c)]));
        assert_eq!(zone(&g, c), Zone::Exile);
    }
    assert_eq!(
        (g.def_of(a).name.as_str(), g.players[0].life),
        ("Sanctum of the Sun", 45)
    );
    assert!(!g.obj(a).tapped);
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!(g.players[0].pool.len(), 45);
}

#[test]
fn azors_gateway_forgets_what_another_object_exiled() {
    let mut g = game_with(2, 8);
    let a = put(&mut g, 0, "Azor's Gateway");
    for (i, name) in ["Memnite", "Dragon Sniper", "Bear Cub", "Murder", "Serra Angel"]
        .iter()
        .enumerate()
    {
        if i == 4 {
            // The Gateway leaves and comes back: a new object (CR 400.7).
            let d = hand(&mut g, 0, "Disenchant");
            cast_with(&mut g, d, pick(vec![Target::Object(a)]));
            let r = hand(&mut g, 0, "Regrowth");
            cast_with(&mut g, r, pick(vec![Target::Object(a)]));
            cast_with(&mut g, a, first);
        }
        g.objects[a.0 as usize].tapped = false;
        let c = hand(&mut g, 0, name);
        act(&mut g, Action::Activate(a, 0));
        run(&mut g, want(vec![Action::Pick(c)]));
        assert_eq!(zone(&g, c), Zone::Exile);
    }
    assert_eq!(
        (g.def_of(a).name.as_str(), g.players[0].life),
        ("Azor's Gateway", 40)
    );
}

#[test]
fn lictor_sees_a_creature_that_entered_under_seat_2_four_seats() {
    let mut g = game_n(4);
    let own = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, own, first);
    let l = hand(&mut g, 0, "Lictor");
    cast_with(&mut g, l, first);
    assert!(
        tokens(&g, 0, "Tyranid Warrior").is_empty(),
        "only your own entered"
    );

    let mut g = game_n(4);
    let bear = hand(&mut g, 2, "Ashcoat Bear");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(bear)); // flash
    settle(&mut g);
    murder(&mut g, bear); // gone again: it still entered
    let l = hand(&mut g, 0, "Lictor");
    cast_with(&mut g, l, first);
    let t = tokens(&g, 0, "Tyranid Warrior");
    assert_eq!(t.len(), 1);
    assert!(pt(&g, t[0]) == (3, 3) && kw(&g, t[0], Keywords::TRAMPLE));
}

#[test]
fn druidic_satchel_does_what_the_card_is() {
    for (card, saprolings, on_field, gained) in [
        ("Bear Cub", 1, false, 0),
        ("Taiga", 0, true, 0),
        ("Murder", 0, false, 2),
        ("Dryad Arbor", 1, true, 0), // a creature and a land
    ] {
        let mut g = game2();
        let s = put(&mut g, 0, "Druidic Satchel");
        let c = library(&mut g, 0, card);
        act(&mut g, Action::Activate(s, 0));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Saproling").len(), saprolings, "{card}");
        assert_eq!(zone(&g, c) == Zone::Battlefield, on_field, "{card}");
        assert_eq!(life(&g), [40 + gained, 40], "{card}");
    }
}
