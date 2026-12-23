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
    // Ian the Reckless: [needs:other] whether he was modified as he last existed, when his Equipment
    // left in the same event (lane p1's memory of the battlefield).
    // Akoum Hellkite: [needs:other] whether the land was a Mountain as it last existed, when what made
    // it one (Blood Moon) left in the same event (lane p1's memory).
    // Shelinda, Yevon Acolyte: [needs:other] comparing two creatures' powers as they last existed, when
    // what raised one left in the same event (lane p1's memory). Queen Marchesa and March of the
    // Canonized wait for their tokens (the conditions are there).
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

// ---- Batch 2 ----

/// Cards of four types in seat 0's graveyard.
fn delirium(g: &mut Game) {
    for c in ["Forest", "Murder", "Sol Ring", "Bear Cub"] {
        graveyard(g, 0, c);
    }
}

/// Taps seat 0's lands but these.
fn leave_untapped(g: &mut Game, names: &[&str]) {
    let mut names = names.to_vec();
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for x in lands {
        let keep = names.iter().position(|&n| g.def_of(x).name == n);
        if let Some(i) = keep {
            names.remove(i);
        }
        g.objects[x.0 as usize].tapped = keep.is_none();
    }
    assert!(names.is_empty());
}

fn bolt(g: &mut Game, q: usize) {
    let b = hand(g, 0, "Lightning Bolt");
    cast_with(g, b, pick(vec![Target::Player(q)]));
}

#[test]
fn skyline_despot_wants_you_to_be_the_monarch_twice() {
    // As it triggers and as it resolves (CR 603.4).
    for (then, later, dragons) in [(0, 0, 1), (1, 1, 0), (0, 1, 0)] {
        let mut g = game_with(2, 8);
        let d = hand(&mut g, 0, "Skyline Despot");
        cast_with(&mut g, d, first);
        assert_eq!(g.monarch.map(|m| m.0), Some(0));
        g.monarch = Some((then, d));
        at(&mut g, 5, Step::Upkeep);
        assert_eq!(g.items.len(), 1 - then);
        g.monarch = Some((later, d));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Dragon").len(), dragons);
    }
}

#[test]
fn grave_venerations_returns_a_card_and_drains_four_seats() {
    let mut g = game_with(4, 8);
    let v = hand(&mut g, 0, "Grave Venerations");
    cast_with(&mut g, v, first);
    let bear = put(&mut g, 0, "Bear Cub");
    let theirs = put(&mut g, 2, "Bear Cub");
    murder(&mut g, theirs);
    settle(&mut g);
    assert_eq!(life(&g), [40; 4], "not yours");
    murder(&mut g, bear);
    settle(&mut g);
    assert_eq!(life(&g), [41, 39, 39, 39]);
    let mut without = g.clone();
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.step, Step::End);
    act(&mut g, at_object(bear));
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Hand);
    without.monarch = Some((2, v));
    turn_of(&mut without, 4, 1);
    assert_eq!(zone(&without, bear), Zone::Graveyard);
}

#[test]
fn fall_from_favor_lets_the_monarch_untap_four_seats() {
    let mut g = game_n(4);
    let bear = put(&mut g, 2, "Bear Cub");
    let f = hand(&mut g, 0, "Fall from Favor");
    cast_with(&mut g, f, pick(vec![Target::Object(bear)]));
    assert_eq!((g.obj(bear).tapped, g.monarch.map(|m| m.0)), (true, Some(0)));
    turn_of(&mut g, 5, 2);
    assert!(g.obj(bear).tapped, "seat 0 is the monarch");
    g.monarch = Some((1, f));
    turn_of(&mut g, 9, 2);
    assert!(g.obj(bear).tapped, "seat 1 is");
    g.monarch = Some((2, f));
    turn_of(&mut g, 13, 2);
    assert!(!g.obj(bear).tapped, "its controller is");
}

#[test]
fn demolisher_spawn_pumps_the_other_attackers_with_delirium() {
    for with in [false, true] {
        let mut g = game2();
        if with {
            delirium(&mut g);
        }
        let spawn = put(&mut g, 0, "Demolisher Spawn");
        let bear = put(&mut g, 0, "Bear Cub");
        let home = put(&mut g, 0, "Bear Cub");
        attack(&mut g, &[spawn, bear], 1);
        settle(&mut g);
        assert_eq!(pt(&g, bear), if with { (6, 6) } else { (2, 2) });
        assert_eq!((pt(&g, spawn), pt(&g, home)), ((7, 7), (2, 2)));
    }
}

#[test]
fn ishkanah_makes_spiders_and_drains_seat_2_four_seats() {
    for (with, spiders) in [(false, 0), (true, 3)] {
        let mut g = game_n(4);
        if with {
            delirium(&mut g);
        }
        let x = hand(&mut g, 0, "Ishkanah, Grafwidow");
        cast_with(&mut g, x, first);
        let made = tokens(&g, 0, "Spider");
        assert_eq!(made.len(), spiders);
        assert!(made
            .iter()
            .all(|&s| pt(&g, s) == (1, 2) && kw(&g, s, Keywords::REACH)));
        act(&mut g, Action::Activate(x, 0));
        act(&mut g, at_player(2));
        settle(&mut g);
        assert_eq!(
            life(&g),
            [40, 40, 39 - spiders as i32, 40],
            "Ishkanah is a Spider too"
        );
    }
}

#[test]
fn fear_of_burning_alive_hits_a_creature_of_the_damaged_player_four_seats() {
    for with in [false, true] {
        let mut g = game_n(4);
        if with {
            delirium(&mut g);
        }
        let mine = put(&mut g, 0, "Bear Cub");
        let theirs = [1, 2, 3].map(|q| put(&mut g, q, "Bear Cub"));
        let f = hand(&mut g, 0, "Fear of Burning Alive");
        let mut offered = Vec::new();
        cast_with(&mut g, f, |g| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                offered.push(object_targets(g));
            }
            first(g)
        });
        assert_eq!(life(&g), [40, 36, 36, 36]);
        offered.sort_by_key(|o| o[0].0);
        let each: Vec<Vec<ObjId>> = theirs.iter().map(|&b| vec![b]).collect();
        assert_eq!(offered, if with { each } else { Vec::new() });
        for b in theirs {
            assert_eq!(zone(&g, b) == Zone::Graveyard, with);
        }
        assert_eq!(zone(&g, mine), Zone::Battlefield);
        // Another source of yours, 3 damage to seat 2.
        let next = put(&mut g, 2, "Bear Cub");
        bolt(&mut g, 2);
        assert_eq!(zone(&g, next) == Zone::Graveyard, with);
    }
}

#[test]
fn surrak_gives_haste_with_total_power_8() {
    let mut g = game2();
    put(&mut g, 0, "Surrak, the Hunt Caller"); // 5
    put(&mut g, 0, "Bear Cub");
    put(&mut g, 1, "Colossal Dreadmaw");
    at(&mut g, 3, Step::BeginCombat);
    assert!(g.items.is_empty(), "7");

    let mut g = game2();
    put(&mut g, 0, "Surrak, the Hunt Caller");
    put(&mut g, 0, "Bear Cub");
    let small = put(&mut g, 0, "Memnite");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.step, Step::BeginCombat);
    act(&mut g, at_object(small));
    settle(&mut g);
    assert!(kw(&g, small, Keywords::HASTE));
}

#[test]
fn wingmantle_chaplain_counts_and_watches_defenders() {
    let mut g = game2();
    put(&mut g, 0, "Wall of Omens");
    put(&mut g, 1, "Wall of Omens");
    let c = hand(&mut g, 0, "Wingmantle Chaplain");
    cast_with(&mut g, c, first);
    let birds = |g: &Game| tokens(g, 0, "Bird").len();
    assert_eq!(birds(&g), 2, "the Wall and the Chaplain");
    let bear = hand(&mut g, 0, "Bear Cub");
    cast_with(&mut g, bear, first);
    assert_eq!(birds(&g), 2);
    let wall = hand(&mut g, 0, "Wall of Omens");
    cast_with(&mut g, wall, first);
    assert_eq!(birds(&g), 3);
}

#[test]
fn padeem_wants_the_greatest_artifact_four_seats() {
    for (yours, theirs, draws) in [
        (None, None, false),
        (Some("Sol Ring"), None, true),
        (Some("Mind Stone"), Some("Mind Stone"), true),
        (Some("Sol Ring"), Some("Mind Stone"), false),
    ] {
        let mut g = game_n(4);
        put(&mut g, 0, "Padeem, Consul of Innovation");
        if let Some(name) = yours {
            let a = put(&mut g, 0, name);
            assert!(kw(&g, a, Keywords::HEXPROOF));
        }
        if let Some(name) = theirs {
            let a = put(&mut g, 2, name);
            assert!(!kw(&g, a, Keywords::HEXPROOF));
        }
        at(&mut g, 7, Step::Upkeep);
        assert_eq!(g.items.len() == 1, draws, "{yours:?} against {theirs:?}");
        let before = g.players[0].hand.len();
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before + draws as usize);
    }
}

#[test]
fn crawling_sensation_makes_one_insect_each_turn() {
    let mut g = game2();
    put(&mut g, 0, "Crawling Sensation");
    let insects = |g: &Game| tokens(g, 0, "Insect").len();
    bolt(&mut g, 1);
    assert_eq!(insects(&g), 0, "not a land card");
    for _ in 0..2 {
        let w = put(&mut g, 0, "Evolving Wilds");
        act(&mut g, Action::Activate(w, 0));
        settle(&mut g);
        assert_eq!(zone(&g, w), Zone::Graveyard);
        assert_eq!(insects(&g), 1, "the first time each turn");
    }
    at(&mut g, 5, Step::Upkeep);
    run(&mut g, yes_or_first); // two Plains milled at once
    assert_eq!(insects(&g), 2);
}

#[test]
fn kotis_grows_for_creatures_from_a_graveyard() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kotis, Sibsig Champion");
    let bear = hand(&mut g, 0, "Bear Cub");
    cast_with(&mut g, bear, first);
    assert_eq!(g.obj(k).counters, 0, "from the hand");
    let dead = graveyard(&mut g, 0, "Bear Cub");
    let z = hand(&mut g, 0, "Zombify");
    cast_with(&mut g, z, pick(vec![Target::Object(dead)]));
    assert_eq!(zone(&g, dead), Zone::Battlefield);
    assert_eq!(g.obj(k).counters, 2, "entered from a graveyard");

    // Cast from it, three other cards exiled: once during each of your turns.
    let again = [graveyard(&mut g, 0, "Bear Cub"), graveyard(&mut g, 0, "Bear Cub")];
    for _ in 0..6 {
        graveyard(&mut g, 0, "Plains");
    }
    let way = |g: &Game, c: ObjId| {
        let l = g.legal_actions();
        l.into_iter()
            .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, _) if x == c))
    };
    let a = way(&g, again[0]).expect("a creature card in your graveyard");
    let plains = |g: &Game| {
        let grave = g.players[0].graveyard.iter();
        grave.filter(|&&c| g.def_of(c).name == "Plains").count()
    };
    act(&mut g, a);
    let keep = again[1];
    run(&mut g, |g| {
        let l = g.legal_actions();
        let plains = |a: &&Action| matches!(**a, Action::Pick(c) if g.def_of(c).name == "Plains");
        l.iter().find(plains).copied().unwrap_or(l[0])
    });
    assert_eq!((zone(&g, again[0]), plains(&g)), (Zone::Battlefield, 3));
    assert_eq!(g.obj(k).counters, 4);
    assert_eq!(way(&g, keep), None, "once");
}

#[test]
fn ancient_cellarspawn_drains_the_difference_from_seat_2_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Ancient Cellarspawn");
    let bear = hand(&mut g, 0, "Bear Cub");
    act(&mut g, Action::Cast(bear));
    assert!(g.items.len() == 1 && g.triggered.is_empty(), "paid in full");
    settle(&mut g);
    // A Horror: {5}{G}{G} for {4}{G}{G}.
    let d = hand(&mut g, 0, "Demolisher Spawn");
    cast_with(&mut g, d, pick(vec![Target::Player(2)]));
    assert_eq!(zone(&g, d), Zone::Battlefield);
    assert_eq!(life(&g), [40, 40, 39, 40]);
}

#[test]
fn rakdos_waits_for_an_opponent_to_lose_life_four_seats() {
    let mut g = game_n(4);
    let r = hand(&mut g, 0, "Rakdos, Lord of Riots");
    assert!(!can(&g, Action::Cast(r)));
    bolt(&mut g, 0);
    assert!(!can(&g, Action::Cast(r)), "you aren't your opponent");
    bolt(&mut g, 2);
    assert!(can(&g, Action::Cast(r)));
    cast_with(&mut g, r, first);
    assert_eq!(zone(&g, r), Zone::Battlefield);
    // {3}{W}{W} for {W}{W}: 3 life lost.
    let angel = hand(&mut g, 0, "Serra Angel");
    leave_untapped(&mut g, &["Plains", "Plains"]);
    assert!(can(&g, Action::Cast(angel)));
    leave_untapped(&mut g, &["Plains", "Island"]);
    assert!(!can(&g, Action::Cast(angel)));
}

#[test]
fn sulfurous_blast_deals_3_only_if_cast_in_your_main_phase() {
    let mut g = game2();
    let big = put(&mut g, 1, "Serra Angel");
    let b = hand(&mut g, 0, "Sulfurous Blast");
    cast_with(&mut g, b, first);
    assert_eq!((life(&g), zone(&g, big)), (vec![37, 37], Zone::Battlefield));

    // On the opponent's turn.
    let mut g = game2();
    turn_of(&mut g, 4, 1);
    let b = hand(&mut g, 0, "Sulfurous Blast");
    act(&mut g, Action::PassPriority);
    cast_with(&mut g, b, first);
    assert_eq!(life(&g), [38, 38]);

    // A copy was never cast: 2 more.
    let mut g = game_with(2, 8);
    let b = hand(&mut g, 0, "Sulfurous Blast");
    let r = hand(&mut g, 0, "Reverberate");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Cast(r));
    run(&mut g, first);
    assert_eq!(life(&g), [35, 35]);
}

#[test]
fn case_of_the_shifting_visage_is_solved_with_fifteen_cards() {
    for (n, copies) in [(14, 0), (15, 1)] {
        let mut g = game2();
        put(&mut g, 0, "Case of the Shifting Visage");
        for _ in 0..n {
            graveyard(&mut g, 0, "Plains");
        }
        let early = hand(&mut g, 0, "Bear Cub");
        cast_with(&mut g, early, first);
        assert!(tokens(&g, 0, "Bear Cub").is_empty(), "not solved yet");
        through(&mut g, 3, Step::End);
        let mut surveils = 0;
        at(&mut g, 5, Step::Upkeep);
        run(&mut g, |g| {
            surveils += 1;
            no_or_first(g)
        });
        assert_eq!(surveils, 1);
        turn_of(&mut g, 5, 0);
        let bear = hand(&mut g, 0, "Bear Cub");
        cast_with(&mut g, bear, first);
        assert_eq!(tokens(&g, 0, "Bear Cub").len(), copies, "{n} cards");
        let legend = hand(&mut g, 0, "Surrak, the Hunt Caller");
        cast_with(&mut g, legend, first);
        assert!(tokens(&g, 0, "Surrak, the Hunt Caller").is_empty(), "legendary");
    }
}

#[test]
fn enterprising_scallywag_wants_a_permanent_card_in_your_graveyard() {
    for (owner, treasures) in [(None, 0), (Some(1), 0), (Some(0), 1)] {
        let mut g = game2();
        put(&mut g, 0, "Enterprising Scallywag");
        bolt(&mut g, 1); // an instant card isn't one
        if let Some(p) = owner {
            let bear = put(&mut g, p, "Bear Cub");
            murder(&mut g, bear);
        }
        turn_of(&mut g, 4, 1);
        assert_eq!(tokens(&g, 0, "Treasure").len(), treasures, "{owner:?}");
    }
}

#[test]
fn verge_rangers_play_lands_from_the_top_when_behind_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Verge Rangers");
    let top = library(&mut g, 0, "Taiga");
    put(&mut g, 1, "Bear Cub");
    assert!(!can(&g, Action::PlayLand(top)), "25 lands each");
    put(&mut g, 2, "Plains");
    act(&mut g, Action::PlayLand(top));
    assert_eq!(zone(&g, top), Zone::Battlefield);
    let next = library(&mut g, 0, "Taiga");
    put(&mut g, 2, "Plains");
    assert!(!can(&g, Action::PlayLand(next)), "no land play left");
}

// Not tested: Gau leaving at the same time as what raises his power (his +1/+1 counters aren't
// affected). His last-known power is then the engine's, taken one permanent at a time, as for every
// older card that deals damage equal to its power.
#[test]
fn gau_hits_each_opponent_when_a_card_left_four_seats() {
    let mut g = multi(4);
    let x = put(&mut g, 0, "Gau, Feral Youth");
    attack(&mut g, &[x], 2);
    settle(&mut g);
    assert_eq!(pt(&g, x), (3, 3));
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(life(&g), [40, 40, 37, 40]);
    let c = graveyard(&mut g, 0, "Murder");
    let r = hand(&mut g, 0, "Regrowth");
    cast_with(&mut g, r, pick(vec![Target::Object(c)]));
    turn_of(&mut g, 5, 2);
    assert_eq!(life(&g), [40, 37, 34, 37], "once: nothing left on seat 1's turn");
}

#[test]
fn soldier_military_program_offers_both_with_a_commander() {
    let program = |g: &mut Game| {
        put(g, 0, "SOLDIER Military Program");
        advance(g, |g| matches!(g.decision, Some(Decision::ChooseMode)));
        assert_eq!(g.step, Step::BeginCombat);
    };
    let mut g = game2();
    program(&mut g);
    assert_eq!(g.legal_actions(), [Action::Mode(0), Action::Mode(1)]);
    act(&mut g, Action::Mode(0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Soldier").len(), 1);

    let mut g = game2();
    let bello = g.commanders[0].expect("Bello");
    cast_with(&mut g, bello, first);
    assert_eq!(zone(&g, bello), Zone::Battlefield);
    let mut one = g.clone();
    program(&mut g);
    assert_eq!(g.legal_actions(), [0, 1, 2].map(Action::Mode));
    act(&mut g, Action::Mode(2));
    // The token is there to be chosen; one counter each, and not on Bello.
    run(&mut g, |g| {
        assert!(!can(g, Action::Pick(bello)));
        g.legal_actions()[0]
    });
    let made = tokens(&g, 0, "Soldier");
    assert_eq!(made.len(), 1);
    assert_eq!(g.obj(made[0]).counters, 1);

    // "Up to": none, and no target is asked for.
    program(&mut one);
    act(&mut one, Action::Mode(2));
    run(&mut one, |g| {
        assert!(!matches!(g.pending, Pending::ChooseTarget(_)));
        no_or_first(g)
    });
    let made = tokens(&one, 0, "Soldier");
    assert_eq!(one.obj(made[0]).counters, 0);
}

#[test]
fn nerd_rage_reads_the_hand_of_the_creatures_controller() {
    // Seat 0's Aura on its own creature.
    for (cards, power) in [(9, 2), (10, 12)] {
        let mut g = game2();
        let bear = put(&mut g, 0, "Bear Cub");
        let land = g.players[0].hand[0]; // one card fewer: seven with nothing else in hand
        act(&mut g, Action::PlayLand(land));
        let n = hand(&mut g, 0, "Nerd Rage");
        let before = g.players[0].hand.len();
        cast_with(&mut g, n, pick(vec![Target::Object(bear)]));
        assert_eq!(g.players[0].hand.len(), before + 1, "two for one");
        assert!(g.players[0].hand.len() <= cards);
        while g.players[0].hand.len() < cards {
            hand(&mut g, 0, "Plains");
        }
        attack(&mut g, &[bear], 1);
        settle(&mut g);
        assert_eq!(pt(&g, bear), (power, power), "{cards} cards");
        turn_of(&mut g, 4, 1);
        assert_eq!(g.players[0].hand.len(), cards, "no maximum hand size");
    }
    // On the opponent's: it's their trigger and their hand, and yours still has a maximum.
    let mut g = game2();
    let bear = put(&mut g, 1, "Bear Cub");
    let n = hand(&mut g, 0, "Nerd Rage");
    cast_with(&mut g, n, pick(vec![Target::Object(bear)]));
    for _ in 0..12 {
        hand(&mut g, 0, "Plains");
        hand(&mut g, 1, "Plains");
    }
    turn_of(&mut g, 4, 1);
    assert_eq!(g.players[0].hand.len(), 7);
    attack(&mut g, &[bear], 0);
    assert_eq!(g.items.last().map(|i| i.controller), Some(1));
    settle(&mut g);
    assert_eq!(pt(&g, bear), (12, 12));
}

// ---- pc11's parks, and cards with two missing conditions ----

/// Seat `p` gets cards or loses them until it has `n` in hand.
fn hand_size(g: &mut Game, p: usize, n: usize) {
    while g.players[p].hand.len() < n {
        hand(g, p, "Plains");
    }
    g.players[p].hand.truncate(n);
}

#[test]
fn motivated_pony_untaps_attackers_after_a_food() {
    for (food, eaten) in [(false, false), (true, false), (true, true)] {
        let mut g = game2();
        let pony = put(&mut g, 0, "Motivated Pony");
        let ghoul = put(&mut g, 0, "Diregraf Ghoul");
        let home = put(&mut g, 0, "Llanowar Elves");
        let theirs = put(&mut g, 1, "Diregraf Ghoul");
        if food {
            let goose = hand(&mut g, 0, "Gilded Goose");
            cast_with(&mut g, goose, first);
            let food = tokens(&g, 0, "Food");
            assert_eq!(food.len(), 1);
            if eaten {
                act(&mut g, Action::Activate(food[0], 0));
                settle(&mut g);
                assert!(tokens(&g, 0, "Food").is_empty());
            }
        }
        attack(&mut g, &[pony, ghoul], 1);
        assert!(g.obj(pony).tapped && g.obj(ghoul).tapped);
        settle(&mut g);
        assert_eq!(g.step, Step::DeclareAttackers);
        let n = if food { 3 } else { 1 };
        assert_eq!((pt(&g, pony), pt(&g, ghoul)), ((3 + n, 3 + n), (2 + n, 2 + n)));
        assert_eq!((g.obj(pony).tapped, g.obj(ghoul).tapped), (!food, !food));
        assert_eq!((pt(&g, home), pt(&g, theirs)), ((1, 1), (2, 2)), "not attacking");
    }
}

#[test]
fn motivated_pony_wants_your_own_food_from_this_turn() {
    let mut g = game2();
    let pony = put(&mut g, 0, "Motivated Pony");
    let goose = hand(&mut g, 0, "Gilded Goose");
    cast_with(&mut g, goose, first);
    turn_of(&mut g, 5, 0); // two turns later
    attack(&mut g, &[pony], 1);
    settle(&mut g);
    assert!(pt(&g, pony) == (4, 4) && g.obj(pony).tapped);
}

#[test]
fn laboratory_drudge_wants_a_graveyard_used() {
    // Nothing; a spell cast from a graveyard; an ability of a card in one.
    for (how, drawn) in [(0, 0), (1, 1), (2, 1)] {
        let mut g = game2();
        put(&mut g, 0, "Laboratory Drudge");
        match how {
            0 => {
                let c = hand(&mut g, 0, "Think Twice");
                cast_with(&mut g, c, first); // from hand
            }
            1 => {
                let c = graveyard(&mut g, 0, "Think Twice");
                act(&mut g, Action::CastFlashback(c));
                settle(&mut g);
                assert_eq!(zone(&g, c), Zone::Exile);
            }
            _ => {
                let c = graveyard(&mut g, 0, "Perennial Behemoth");
                let unearth = g.legal_actions();
                let unearth = unearth
                    .into_iter()
                    .find(|a| matches!(a, Action::Activate(x, _) if *x == c));
                act(&mut g, unearth.expect("unearth"));
                settle(&mut g);
                assert_eq!(zone(&g, c), Zone::Battlefield);
            }
        }
        at(&mut g, 3, Step::End);
        assert!(!g.items.is_empty(), "it triggers either way");
        let before = g.players[0].hand.len();
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before + drawn, "{how}");
        // The next end step, seat 1's: nothing was used that turn.
        at(&mut g, 4, Step::End);
        let before = g.players[0].hand.len();
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), before);
    }
}

#[test]
fn laboratory_drudge_is_about_you() {
    let mut g = game2();
    put(&mut g, 1, "Laboratory Drudge");
    let c = graveyard(&mut g, 0, "Think Twice");
    act(&mut g, Action::CastFlashback(c));
    settle(&mut g);
    at(&mut g, 3, Step::End);
    let before = g.players[1].hand.len();
    settle(&mut g);
    assert_eq!(g.players[1].hand.len(), before);
}

#[test]
fn cut_short_wants_a_used_planeswalker_or_a_tapped_creature() {
    let mut g = game2();
    let walker = put(&mut g, 0, "Ob Nixilis Reignited");
    g.objects[walker.0 as usize].loyalty = 5;
    let ghoul = put(&mut g, 1, "Diregraf Ghoul");
    let c = hand(&mut g, 0, "Cut Short");
    assert!(
        !can(&g, Action::Cast(c)),
        "an unused planeswalker, an untapped creature"
    );
    g.objects[ghoul.0 as usize].tapped = true;
    let mut tapped = g.clone();
    act(&mut tapped, Action::Cast(c));
    assert_eq!(object_targets(&tapped), [ghoul]);
    act(&mut tapped, at_object(ghoul));
    settle(&mut tapped);
    assert_eq!(zone(&tapped, ghoul), Zone::Graveyard);

    act(&mut g, Action::Loyalty(walker, 0));
    settle(&mut g);
    g.objects[ghoul.0 as usize].tapped = false;
    let mut later = g.clone();
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), [walker]);
    act(&mut g, at_object(walker));
    settle(&mut g);
    assert_eq!(zone(&g, walker), Zone::Graveyard);
    // Only this turn.
    turn_of(&mut later, 4, 1);
    advance(&mut later, |g| g.pending == Pending::Priority(0));
    assert!(!can(&later, Action::Cast(c)));
}

#[test]
fn deathleaper_gives_new_creatures_double_strike() {
    let mut g = game2();
    let old = put(&mut g, 0, "Diregraf Ghoul");
    let new = hand(&mut g, 0, "Diregraf Ghoul");
    cast_with(&mut g, new, first); // before Deathleaper is there
    let d = hand(&mut g, 0, "Deathleaper, Terror Weapon");
    cast_with(&mut g, d, first);
    let ds = Keywords::DOUBLE_STRIKE;
    assert!(kw(&g, d, ds) && kw(&g, new, ds) && !kw(&g, old, ds));
    turn_of(&mut g, 4, 1);
    let theirs = hand(&mut g, 1, "Diregraf Ghoul");
    cast_with(&mut g, theirs, first);
    assert!(!kw(&g, d, ds) && !kw(&g, new, ds) && !kw(&g, theirs, ds));
}

#[test]
fn sunset_revelry_asks_about_one_opponent_each_time() {
    // Seat 1 of two, then seat 2 of four.
    for (n, q) in [(2, 1), (4, 2)] {
        for i in 0..4 {
            let mut g = game_n(n);
            for p in 0..n {
                hand_size(&mut g, p, 3);
            }
            match i {
                0 => g.players[q].life = 41,
                1 => {
                    put(&mut g, q, "Llanowar Elves");
                }
                2 => hand_size(&mut g, q, 4),
                _ => {} // all the same: nothing
            }
            let c = hand(&mut g, 0, "Sunset Revelry");
            cast_with(&mut g, c, first);
            assert_eq!(g.players[0].life, if i == 0 { 44 } else { 40 });
            assert_eq!(tokens(&g, 0, "Human").len(), if i == 1 { 2 } else { 0 });
            assert_eq!(g.players[0].hand.len(), if i == 2 { 4 } else { 3 });
        }
    }
}

/// `blocker`, seat `q`'s, blocks `attacker`; nothing else blocks. What triggers resolves.
fn block(g: &mut Game, q: usize, blocker: ObjId, attacker: ObjId) {
    advance(g, |g| g.pending == Pending::DeclareBlockers(q));
    act(g, Action::Block { blocker, attacker });
    act(g, Action::FinishBlocks);
    advance(g, |g| {
        g.step == Step::DeclareBlockers && matches!(g.pending, Pending::Priority(_))
    });
    settle(g);
}

#[test]
fn lost_monarch_gives_zombies_afflict_and_mills_after_a_hit() {
    for (n, q) in [(2, 1), (4, 2)] {
        for hit in [true, false] {
            let mut g = multi(n);
            let monarch = put(&mut g, 0, "Lost Monarch of Ifnir");
            let ghoul = put(&mut g, 0, "Diregraf Ghoul");
            let elf = put(&mut g, 0, "Llanowar Elves");
            let wall = put(&mut g, q, "Llanowar Elves");
            let dragon = library(&mut g, 0, "Shivan Dragon");
            let who = if hit { vec![monarch, ghoul] } else { vec![ghoul] };
            attack(&mut g, &who, q);
            block(&mut g, q, wall, ghoul);
            let mut want_life = vec![40; n];
            want_life[q] -= 3; // the Ghoul's afflict
            assert_eq!(life(&g), want_life);
            at(&mut g, 3, Step::Main2);
            want_life[q] -= if hit { 4 } else { 0 };
            assert_eq!(life(&g), want_life);
            assert_eq!(g.items.len(), usize::from(hit));
            let cards = g.players[0].library.len();
            run(&mut g, want(vec![Action::Pick(dragon)]));
            assert_eq!(g.players[0].library.len(), cards - if hit { 3 } else { 0 });
            assert_eq!(zone(&g, dragon), if hit { Zone::Hand } else { Zone::Library });
            assert_eq!(zone(&g, elf), Zone::Battlefield);
        }
    }
}

#[test]
fn lost_monarch_has_afflict_and_others_that_arent_zombies_dont() {
    for zombie in [true, false] {
        let mut g = game2();
        let monarch = put(&mut g, 0, "Lost Monarch of Ifnir");
        let elf = put(&mut g, 0, "Llanowar Elves");
        let wall = put(&mut g, 1, "Llanowar Elves");
        let a = if zombie { monarch } else { elf };
        attack(&mut g, &[a], 1);
        block(&mut g, 1, wall, a);
        assert_eq!(life(&g), [40, if zombie { 37 } else { 40 }]);
    }
    // "You may": the card stays in the graveyard; a creature that was there already will do.
    let mut g = game2();
    let monarch = put(&mut g, 0, "Lost Monarch of Ifnir");
    let old = graveyard(&mut g, 0, "Shivan Dragon");
    attack(&mut g, &[monarch], 1);
    at(&mut g, 3, Step::Main2);
    let mut no = g.clone();
    run(&mut no, no_or_first);
    assert_eq!(zone(&no, old), Zone::Graveyard);
    run(&mut g, want(vec![Action::Pick(old)]));
    assert_eq!(zone(&g, old), Zone::Hand);
}

#[test]
fn goddric_is_a_dragon_while_celebrating() {
    let mut g = game2();
    let dragon = put(&mut g, 0, "Shivan Dragon");
    let theirs = put(&mut g, 1, "Shivan Dragon");
    let x = hand(&mut g, 0, "Goddric, Cloaked Reveler");
    cast_with(&mut g, x, first);
    let fire = Action::Activate(x, 0);
    let is = |g: &Game, s: &str| g.has_subtype(x, s);
    let human = |g: &Game| {
        assert!(pt(g, x) == (3, 3) && is(g, "Human") && is(g, "Noble") && !is(g, "Dragon"));
        assert!(!kw(g, x, Keywords::FLYING) && kw(g, x, Keywords::HASTE) && !can(g, fire));
    };
    human(&g); // he is the first
    let elf = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, elf, first);
    assert!(pt(&g, x) == (4, 4) && is(&g, "Dragon") && !is(&g, "Human") && !is(&g, "Noble"));
    assert!(kw(&g, x, Keywords::FLYING) && kw(&g, x, Keywords::HASTE));
    act(&mut g, fire);
    settle(&mut g);
    assert_eq!((pt(&g, x), pt(&g, dragon)), ((5, 4), (6, 5)));
    assert_eq!((pt(&g, theirs), pt(&g, elf)), ((5, 5), (1, 1)));
    turn_of(&mut g, 5, 0);
    human(&g);
}

// ---- Older cards at the hooks: the same with a card of this lane in the game ----

/// What was offered and what happened, step by step.
struct Log(Vec<String>);

impl Log {
    fn act(&mut self, g: &mut Game, a: Action) {
        let offered = format!("{:?} {:?} {:?}", g.pending, g.decision, g.legal_actions());
        let events = g.apply(a).unwrap_or_else(|e| panic!("{e}"));
        self.0.push(format!("{offered} | {a:?} {events:?} {:?}", life(g)));
    }

    /// Until `done`, answering with `f`; `None`: pass, attack and block with nothing, or the first.
    fn until(
        &mut self,
        g: &mut Game,
        done: impl Fn(&Game) -> bool,
        mut f: impl FnMut(&Game) -> Option<Action>,
    ) {
        while !done(g) {
            assert!(self.0.len() < 3000, "stuck at {:?}", g.pending);
            let a = f(g).unwrap_or_else(|| match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => first(g),
            });
            self.act(g, a);
        }
    }

    fn cast(&mut self, g: &mut Game, card: ObjId, target: Option<ObjId>) {
        self.act(g, Action::Cast(card));
        self.until(g, quiet, |g| target.map(at_object).filter(|&a| can(g, a)));
    }
}

fn quiet(g: &Game) -> bool {
    g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_))
}

/// Plays `play` with an older card in exile and again with one of this lane's, at 2 and 4 seats: the
/// logs must be equal.
fn unchanged(play: impl Fn(&mut Game, &mut Log)) {
    for n in [2, 4] {
        let logs = ["Diregraf Ghoul", "Spellpyre Phoenix"].map(|beside| {
            let mut g = multi(n);
            g.add_card(n - 1, cid(beside), Zone::Exile);
            assert_eq!(g.w4ccond.on, beside == "Spellpyre Phoenix");
            let mut log = Log(Vec::new());
            play(&mut g, &mut log);
            log.0
        });
        assert!(!logs[0].is_empty());
        for (a, b) in logs[0].iter().zip(&logs[1]) {
            assert_eq!(a, b, "{n} seats");
        }
        assert_eq!(logs[0].len(), logs[1].len());
    }
}

#[test]
fn an_older_modal_trigger_is_unchanged() {
    unchanged(|g, log| {
        put(g, 0, "Gala Greeters");
        let mut offered = Vec::new();
        for _ in 0..2 {
            let c = hand(g, 0, "Llanowar Elves");
            log.act(g, Action::Cast(c));
            log.until(g, |g| matches!(g.decision, Some(Decision::ChooseMode)), |_| None);
            offered.push(g.legal_actions().len());
            log.until(g, quiet, |_| None);
        }
        assert_eq!(offered, [3, 2], "each mode once a turn");
    });
}

#[test]
fn older_auras_and_hand_sizes_are_unchanged() {
    unchanged(|g, log| {
        // Starlight Snare: tapped, and it stays tapped in its controller's untap step.
        let q = g.n_players() - 1;
        let theirs = put(g, q, "Diregraf Ghoul");
        let free = put(g, q, "Llanowar Elves");
        g.objects[free.0 as usize].tapped = true;
        let snare = hand(g, 0, "Starlight Snare");
        log.cast(g, snare, Some(theirs));
        // Martial Impetus's attack trigger.
        let mine = put(g, 0, "Llanowar Elves");
        let impetus = hand(g, 0, "Martial Impetus");
        log.cast(g, impetus, Some(mine));
        let attack = if g.n_players() > 2 {
            Action::AttackPlayer(mine, 1)
        } else {
            Action::Attack(mine)
        };
        log.until(
            g,
            |g| g.step == Step::Main2,
            |g| Some(attack).filter(|&a| can(g, a)),
        );
        assert_eq!(life(g)[1], 38, "a 2/2 hit seat 1");
        // More than seven cards: seat 0 has no maximum hand size, seat 1 discards.
        put(g, 0, "Reliquary Tower");
        hand_size(g, 0, 10);
        hand_size(g, 1, 9);
        log.until(g, |g| g.turn == 4, |_| None);
        assert_eq!(g.players[0].hand.len(), 10);
        let last = q as u32 + 3;
        log.until(g, |g| (g.turn, g.step) == (last, Step::Main1), |_| None);
        assert!(g.obj(theirs).tapped && !g.obj(free).tapped);
        log.until(g, |g| g.turn == last + 1, |_| None);
        assert_eq!(g.players[1].hand.len(), 7);
    });
}

#[test]
fn older_lands_from_the_top_and_legendary_sorceries_are_unchanged() {
    unchanged(|g, log| {
        let rebirth = hand(g, 0, "Primevals' Glorious Rebirth");
        let top = library(g, 0, "Forest");
        assert!(!can(g, Action::PlayLand(top)) && !can(g, Action::Cast(rebirth)));
        put(g, 0, "Courser of Kruphix");
        log.act(g, Action::PlayLand(top));
        log.until(g, quiet, |_| None);
        assert_eq!(zone(g, top), Zone::Battlefield);
        assert_eq!(life(g)[0], 41);
        put(g, 0, "Diregraf Ghoul"); // not legendary, and not this lane's (it would turn the lane on)
        assert!(!can(g, Action::Cast(rebirth)));
        let bello = g.commanders[0].expect("Bello");
        log.cast(g, bello, None);
        let bello = graveyard(g, 0, "Ms. Bumbleflower");
        log.cast(g, rebirth, None);
        assert_eq!(zone(g, bello), Zone::Battlefield);
    });
}

#[test]
fn older_blocks_and_tapped_targets_are_unchanged() {
    // The hooks for afflict, combat damage by Zombies, graveyard abilities and target slots.
    unchanged(|g, log| {
        let c = graveyard(g, 0, "Perennial Behemoth");
        let unearth = g.legal_actions();
        let unearth = unearth
            .into_iter()
            .find(|a| matches!(a, Action::Activate(x, _) if *x == c));
        log.act(g, unearth.expect("unearth"));
        log.until(g, quiet, |_| None);
        let neheb = put(g, 0, "Neheb, the Eternal");
        let ghoul = put(g, 0, "Diregraf Ghoul");
        let wall = put(g, 1, "Llanowar Elves");
        let blocks = Action::Block {
            blocker: wall,
            attacker: neheb,
        };
        let many = g.n_players() > 2;
        log.until(
            g,
            |g| g.step == Step::Main2,
            |g| {
                let l = g.legal_actions();
                let attack = |a| {
                    if many {
                        Action::AttackPlayer(a, 1)
                    } else {
                        Action::Attack(a)
                    }
                };
                [attack(neheb), attack(ghoul), blocks]
                    .into_iter()
                    .find(|a| l.contains(a))
            },
        );
        assert_eq!(life(g)[1], 35, "afflict 3, and the Ghoul's 2");
    });
}

// ---- After the review of 4ccd99c2 ----

/// "Rather than pay that mana" (CR 702.51a, 702.126a): what's convoked or improvised isn't mana spent.
#[test]
fn ancient_cellarspawn_counts_only_mana() {
    supported("Ancient Cellarspawn");
    for (n, q) in [(2, 1), (4, 2)] {
        // Scatter the Seeds ({3}{G}{G}): two Forests and all three creatures.
        let mut g = game_n(n);
        put(&mut g, 0, "Ancient Cellarspawn");
        let cubs = [put(&mut g, 0, "Bear Cub"), put(&mut g, 0, "Bear Cub")];
        let full = g.clone();
        leave_untapped(&mut g, &["Forest", "Forest"]);
        let c = hand(&mut g, 0, "Scatter the Seeds");
        cast_with(&mut g, c, pick(vec![Target::Player(q)]));
        assert_eq!(tokens(&g, 0, "Saproling").len(), 3);
        assert_eq!((life(&g)[0], life(&g)[q]), (40, 37), "three creatures");

        // The player picks two, and pays the rest with lands.
        let mut g = full.clone();
        let c = hand(&mut g, 0, "Scatter the Seeds");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Pick(cubs[0]));
        act(&mut g, Action::Pick(cubs[1]));
        act(&mut g, Action::Yes);
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(life(&g)[q], 38, "two creatures");

        // None: all of it is mana.
        let mut g = full;
        let c = hand(&mut g, 0, "Scatter the Seeds");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Yes);
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(life(&g)[q], 40);

        // Herald of Anguish, a Demon: {4}{B}{B} of its {5}{B}{B}, two of it improvised.
        let mut g = game_n(n);
        put(&mut g, 0, "Ancient Cellarspawn");
        for _ in 0..2 {
            put(&mut g, 0, "Memnite");
        }
        leave_untapped(&mut g, &["Swamp", "Swamp", "Plains", "Plains"]);
        let c = hand(&mut g, 0, "Herald of Anguish");
        cast_with(&mut g, c, pick(vec![Target::Player(q)]));
        assert_eq!(zone(&g, c), Zone::Battlefield);
        assert_eq!(life(&g)[q], 37, "7 - 4");
    }
}

/// K'rrik: "For each {B} in a cost, you may pay 2 life rather than pay that mana."
#[test]
fn ancient_cellarspawn_counts_no_life() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = game_n(n);
        put(&mut g, 0, "Ancient Cellarspawn");
        put(&mut g, 0, "K'rrik, Son of Yawgmoth");
        leave_untapped(&mut g, &[]);
        let c = hand(&mut g, 0, "Dark Ritual");
        cast_with(&mut g, c, pick(vec![Target::Player(q)]));
        assert_eq!((life(&g)[0], life(&g)[q]), (38, 39));
    }
}

/// CR 508.5: for a creature removed from combat, "the defending player" is "the player that creature was
/// attacking before it was removed from combat".
#[test]
fn afflict_hits_the_attacked_player_after_the_attacker_died() {
    for name in ["Lost Monarch of Ifnir", "Neheb, the Eternal"] {
        supported(name);
        for (n, q) in [(2, 1), (4, 2), (4, 3)] {
            for dies in [false, true] {
                let mut g = multi(n);
                let a = put(&mut g, 0, name);
                let wall = put(&mut g, q, "Llanowar Elves");
                attack(&mut g, &[a], q);
                advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
                act(
                    &mut g,
                    Action::Block {
                        blocker: wall,
                        attacker: a,
                    },
                );
                act(&mut g, Action::FinishBlocks);
                advance(&mut g, |g| {
                    g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)
                });
                assert_eq!(g.items.len(), 1, "afflict on the stack");
                if dies {
                    murder(&mut g, a);
                }
                settle(&mut g);
                let mut want_life = vec![40; n];
                want_life[q] = 37;
                assert_eq!(life(&g), want_life, "{name}, seat {q}, dies: {dies}");
            }
        }
    }
}

/// Changeling: "This object is every creature type" (CR 702.73a).
#[test]
fn soaring_thought_thief_pumps_changelings() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = game_n(n);
        put(&mut g, 0, "Soaring Thought-Thief");
        let mine = put(&mut g, 0, "Universal Automaton");
        let theirs = put(&mut g, q, "Universal Automaton");
        for i in 0..8 {
            assert_eq!(pt(&g, mine), (1, 1), "{i} cards");
            graveyard(&mut g, q, "Plains");
        }
        assert_eq!((pt(&g, mine), pt(&g, theirs)), ((2, 1), (1, 1)));
    }
}

#[test]
fn ancient_cellarspawn_makes_changelings_cheaper() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = game_n(n);
        let c = hand(&mut g, 0, "Impostor of the Sixth Pride"); // {1}{W}
        let bear = hand(&mut g, 0, "Bear Cub"); // {1}{G}
        leave_untapped(&mut g, &["Plains"]);
        assert!(!can(&g, Action::Cast(c)));
        put(&mut g, 0, "Ancient Cellarspawn");
        assert!(can(&g, Action::Cast(c)));
        cast_with(&mut g, c, pick(vec![Target::Player(q)]));
        assert_eq!(zone(&g, c), Zone::Battlefield);
        assert_eq!(life(&g)[q], 39, "2 - 1");
        leave_untapped(&mut g, &["Forest"]);
        assert!(!can(&g, Action::Cast(bear)));
    }
}

/// CR 800.4i: what a player did or lost this turn still counts once that player has left the game.
#[test]
fn rakdos_remembers_an_opponent_who_left() {
    let mut g = game_n(4);
    let r = hand(&mut g, 0, "Rakdos, Lord of Riots");
    assert!(!can(&g, Action::Cast(r)));
    g.players[2].life = 3;
    bolt(&mut g, 2);
    assert!(g.has_left(2));
    assert!(can(&g, Action::Cast(r)));
    cast_with(&mut g, r, first);
    // {3}{W}{W} for {W}{W}: 3 life lost.
    let angel = hand(&mut g, 0, "Serra Angel");
    leave_untapped(&mut g, &["Plains", "Plains"]);
    assert!(can(&g, Action::Cast(angel)));
    leave_untapped(&mut g, &["Plains", "Island"]);
    assert!(!can(&g, Action::Cast(angel)));
    // Only this turn.
    turn_of(&mut g, 4, 1);
    turn_of(&mut g, 5, 3);
    turn_of(&mut g, 6, 0);
    let again = hand(&mut g, 0, "Rakdos, Lord of Riots");
    assert!(!can(&g, Action::Cast(again)));
}

#[test]
fn lictor_remembers_a_creature_of_an_opponent_who_left() {
    for enters in [false, true] {
        let mut g = game_n(4);
        if enters {
            let bear = hand(&mut g, 2, "Ashcoat Bear");
            act(&mut g, Action::PassPriority);
            act(&mut g, Action::PassPriority);
            act(&mut g, Action::Cast(bear)); // flash
            settle(&mut g);
            assert_eq!(zone(&g, bear), Zone::Battlefield);
        }
        g.players[2].life = 3;
        bolt(&mut g, 2);
        assert!(g.has_left(2));
        let l = hand(&mut g, 0, "Lictor");
        cast_with(&mut g, l, first);
        assert_eq!(tokens(&g, 0, "Tyranid Warrior").len(), usize::from(enters));
    }
}

/// A prototyped permanent has the prototype's mana cost only (CR 719.3b).
#[test]
fn padeem_counts_a_prototyped_artifact_at_its_smaller_cost() {
    for (n, q) in [(2, 1), (4, 2)] {
        // Yours: Skitterbeam Battalion for {3}{R}{R} instead of {9}. Theirs: 6, or 3 as a prototype.
        for (theirs, small, draws) in [
            ("Mind Stone", false, true),
            ("Cradle Clearcutter", false, false),
            ("Cradle Clearcutter", true, true),
        ] {
            let mut g = game_n(n);
            put(&mut g, 0, "Padeem, Consul of Innovation");
            let c = hand(&mut g, 0, "Skitterbeam Battalion");
            act(&mut g, Action::CastAlternative(c));
            settle(&mut g);
            assert!(g.obj(c).prototyped);
            let x = put(&mut g, q, theirs);
            g.objects[x.0 as usize].prototyped = small;
            at(&mut g, 3 + n as u32, Step::Upkeep);
            assert_eq!(
                g.items.len() == 1,
                draws,
                "5 against {theirs}, prototype: {small}"
            );
        }
    }
}

/// "Whenever one or more creatures you control enter, if one or more of them entered from a graveyard or was
/// cast from a graveyard, put two +1/+1 counters on Kotis."
#[test]
fn kotis_triggers_once_for_creatures_that_enter_together() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let k = put(&mut g, 0, "Kotis, Sibsig Champion");
        let dead: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 0, "Bear Cub")).collect();
        let c = hand(&mut g, 0, "Raise the Past");
        cast_with(&mut g, c, first);
        assert!(dead.iter().all(|&x| zone(&g, x) == Zone::Battlefield));
        assert_eq!(g.obj(k).counters, 2, "three together, one trigger");
        // And again for the next one.
        let x = graveyard(&mut g, 0, "Bear Cub");
        let z = hand(&mut g, 0, "Zombify");
        cast_with(&mut g, z, pick(vec![Target::Object(x)]));
        assert_eq!(g.obj(k).counters, 4);
    }
}

/// A copy of a spell copies whether it was foretold (CR 707.10).
#[test]
fn a_copy_of_a_foretold_spell_was_foretold() {
    for foretold in [false, true] {
        for n in [2, 4] {
            let mut g = game_n(n);
            let bears = [put(&mut g, 1, "Bear Cub"), put(&mut g, n - 1, "Bear Cub")];
            let c = hand(&mut g, 0, "Poison the Cup");
            if foretold {
                foretell(&mut g, c, 3 + n as u32);
            }
            act(&mut g, Action::Cast(c));
            act(&mut g, at_object(bears[0]));
            let twin = hand(&mut g, 0, "Twincast");
            act(&mut g, Action::Cast(twin));
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                act(&mut g, at_object(c));
            }
            let mut scried = 0;
            run(&mut g, |g| {
                scried += matches!(g.decision, Some(Decision::Scry { .. })) as u8;
                pick(vec![Target::Object(bears[1])])(g)
            });
            assert!(bears.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
            assert_eq!(scried, if foretold { 4 } else { 0 }, "scry 2 each");
        }
    }
}
