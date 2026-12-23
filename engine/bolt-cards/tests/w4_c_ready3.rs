//! Cards push 4, core lane ready3: cards waiting for other core lanes' pieces. Scripts in
//! src/scripts/w4_c_ready3.rs. Helpers copied from tests/w4_c_small.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::W4cSmallAsk as Ask;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Event, Filter, Game, Keywords, LpPbWhy,
    ManaCost, ObjId, Pending, SecretChoice, Step, Target, Trigger, W3cHEffect, W3cHFrom, W3cHKinds,
    W4cSmallEffect, When, Zone,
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
    // Empty hands: no discards in cleanup steps, and hand sizes count what a test did.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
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

/// Seat `q`'s turn `turn`, at its first main phase with priority, answering with `f`. Played through,
/// not `start_turn`, which skips the cleanup step's "until end of turn".
fn turn_with(g: &mut Game, turn: u32, q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 5000, "stuck at {:?}", g.pending);
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn turn_of(g: &mut Game, turn: u32, q: usize) {
    turn_with(g, turn, q, first);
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

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn plus(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters += n;
}

/// Passes to `step` of the active player's turn, answering everything with `f`; no attacks or blocks.
fn drive(g: &mut Game, step: Step, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != step || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers, answering with `f`.
fn attack(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// `attack`, then the rest of combat with no blocks, to the second main phase.
fn combat(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    attack(g, who, &mut f);
    drive(g, Step::Main2, f);
}

/// Seat 0's basic lands untap, so that each spell a test casts can be paid for.
fn untap_basics(g: &mut Game) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, 0, land) {
            g.objects[id.0 as usize].tapped = false;
        }
    }
}

/// Seat 0 casts `spell` at `t` and everything resolves, answering with `f`.
fn zap(g: &mut Game, spell: &str, t: ObjId, mut f: impl FnMut(&Game) -> Action) {
    untap_basics(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(t)));
    run(g, &mut f);
}

/// Seat 0 casts `name` from hand; the permanent it became.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

/// Lane small's question asked now (Master of Predicaments).
fn why(g: &Game) -> Option<Ask> {
    match g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cSmall(k),
            ..
        }) => Some(k),
        _ => None,
    }
}

// ---------------------------------------------------------------- lane ready3

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn at(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// Chooses `a` if a choice is asked (a lone legal target may be taken without asking).
fn choose(g: &mut Game, a: Action) {
    if !matches!(g.pending, Pending::Priority(_)) {
        act(g, a);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Seat `q`'s commander, a Tuktuk, on the battlefield.
fn tuktuk(g: &mut Game, q: usize) -> ObjId {
    let t = put(g, q, "Tuktuk the Explorer");
    g.commanders[q] = Some(t);
    t
}

#[test]
fn every_lane_w4_c_ready3_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_READY3_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- Ancient Cornucopia

/// Seat 0 casts `name`; how often it was asked "you may", each answered with `yes`.
fn cast_asked(g: &mut Game, name: &str, yes: bool) -> usize {
    let mut asked = 0;
    cast(g, name, |g| {
        if g.decision == Some(Decision::May) {
            assert_eq!(g.pending, Pending::Decide(0));
            asked += 1;
            return if yes { Action::Yes } else { Action::No };
        }
        first(g)
    });
    asked
}

#[test]
fn ancient_cornucopia_gains_life_for_each_color_once_each_turn() {
    let mut g = multi(4);
    put(&mut g, 0, "Ancient Cornucopia");
    assert_eq!(cast_asked(&mut g, "Sol Ring", true), 0, "colorless");
    // Saying no doesn't use it up.
    assert_eq!(cast_asked(&mut g, "Baleful Strix", false), 1);
    assert_eq!(life(&g), vec![40; 4]);
    assert_eq!(cast_asked(&mut g, "Baleful Strix", true), 1);
    assert_eq!(life(&g), vec![42, 40, 40, 40], "blue and black");
    assert_eq!(cast_asked(&mut g, "Llanowar Elves", true), 0, "done this turn");
    assert_eq!(life(&g), vec![42, 40, 40, 40]);
    // Seat 1's spell isn't yours; on your next turn it works again.
    turn_of(&mut g, 4, 1);
    let theirs = hand(&mut g, 1, "Llanowar Elves");
    cast_with(&mut g, theirs, |g| panic!("asked {:?}", g.decision));
    turn_of(&mut g, 7, 0);
    assert_eq!(cast_asked(&mut g, "Llanowar Elves", true), 1);
    assert_eq!(life(&g), vec![43, 40, 40, 40]);
}

#[test]
fn ancient_cornucopia_taps_for_any_color() {
    let mut g = game2();
    let c = put(&mut g, 0, "Ancient Cornucopia");
    let mana = g.def_of(c).mana.as_ref().expect("a mana ability");
    assert_eq!((mana.colors, mana.colorless), ([true; 5], false));
}

// ---------------------------------------------------------------- Greven, Predator Captain

#[test]
fn greven_grows_with_the_life_you_lost_this_turn() {
    let mut g = multi(4);
    let greven = put(&mut g, 0, "Greven, Predator Captain");
    assert_eq!(pt(&g, greven), (5, 5));
    for (q, want) in [(2, 5), (0, 8), (0, 11)] {
        untap_basics(&mut g);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, at(q));
        settle(&mut g);
        assert_eq!(pt(&g, greven), (want, 5), "after a Bolt at seat {q}");
    }
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, greven), (5, 5), "only this turn's");
}

#[test]
fn greven_sacrifices_for_cards_and_life() {
    let mut g = multi(4);
    let greven = put(&mut g, 0, "Greven, Predator Captain");
    let big = put(&mut g, 0, "Fire Elemental");
    let wall = put(&mut g, 0, "Steel Wall");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    plus(&mut g, big, 1); // 6/5: its power and toughness as it last was
    for (pick, draws, loses) in [(Some(big), 6, 5), (Some(wall), 0, 4), (None, 0, 0)] {
        let mut h = g.clone();
        let (cards, mut asked) = (hand_len(&h, 0), 0);
        attack(&mut h, &[(greven, 2)], |g| {
            assert!(matches!(g.decision, Some(Decision::SacrificeAnother { .. })));
            assert_eq!(g.pending, Pending::Decide(0));
            let l = g.legal_actions();
            assert!(!l.contains(&Action::Pick(greven)) && !l.contains(&Action::Pick(theirs)));
            asked += 1;
            pick.map_or(Action::No, Action::Pick)
        });
        assert_eq!(asked, 1);
        assert_eq!(hand_len(&h, 0), cards + draws, "{pick:?}");
        assert_eq!(life(&h), vec![40 - loses, 40, 40, 40], "{pick:?}");
        for x in [big, wall] {
            let gone = o(&h, x).zone == Zone::Graveyard;
            assert_eq!(gone, pick == Some(x));
        }
        // The life lost makes Greven bigger before damage.
        assert_eq!(pt(&h, greven), (5 + loses, 5));
        drive(&mut h, Step::Main2, first);
        assert_eq!(h.players[2].life, 40 - 5 - loses);
    }
}

#[test]
fn greven_alone_asks_nothing() {
    let mut g = multi(4);
    let greven = put(&mut g, 0, "Greven, Predator Captain");
    let cards = hand_len(&g, 0);
    attack(&mut g, &[(greven, 3)], |g| panic!("asked {:?}", g.decision));
    assert_eq!((hand_len(&g, 0), g.players[0].life), (cards, 40));
}

// ---------------------------------------------------------------- Runic Repetition

#[test]
fn runic_repetition_returns_your_exiled_flashback_card() {
    let mut g = multi(4);
    let none = hand(&mut g, 0, "Runic Repetition");
    let [mine, second, not_mine, plain] = [
        (0, "Sevinne's Reclamation"),
        (0, "Sorceress's Schemes"),
        (1, "Sevinne's Reclamation"),
        (0, "Dragon Fodder"),
    ]
    .map(|(p, c)| g.add_card(p, cid(c), Zone::Exile));
    graveyard(&mut g, 0, "Sevinne's Reclamation");
    put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(none));
    let mut offered = object_targets(&g);
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, vec![mine, second], "not {not_mine:?} or {plain:?}");
    for q in 0..4 {
        assert!(!can(&g, at(q)), "a player isn't a card");
    }
    act(&mut g, Action::Target(obj(mine)));
    settle(&mut g);
    assert!(g.players[0].hand.contains(&mine));
    assert_eq!(o(&g, second).zone, Zone::Exile);
}

#[test]
fn runic_repetition_needs_an_exiled_card() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Runic Repetition");
    graveyard(&mut g, 0, "Sevinne's Reclamation");
    put(&mut g, 0, "Grizzly Bears");
    g.add_card(1, cid("Sevinne's Reclamation"), Zone::Exile);
    assert!(!can(&g, Action::Cast(r)));
    g.add_card(0, cid("Sevinne's Reclamation"), Zone::Exile);
    act(&mut g, Action::PassPriority);
    turn_of(&mut g, 5, 0);
    assert!(can(&g, Action::Cast(r)));
}

// ---------------------------------------------------------------- Sanctum of Eternity

#[test]
fn sanctum_of_eternity_returns_a_commander_you_own() {
    let mut g = multi(4);
    let land = put(&mut g, 0, "Sanctum of Eternity");
    let mana = g.def_of(land).mana.as_ref().expect("a mana ability");
    assert_eq!((mana.colors, mana.colorless), ([false; 5], true));
    // A legend that's no commander, and seat 2's commander that seat 0 controls, aren't targets.
    put(&mut g, 0, "Greven, Predator Captain");
    let theirs = tuktuk(&mut g, 2);
    g.objects[theirs.0 as usize].controller = 0;
    assert!(!can(&g, Action::Activate(land, 0)));
    // Your own is one, whoever controls it.
    let mine = tuktuk(&mut g, 0);
    g.objects[mine.0 as usize].controller = 3;
    act(&mut g, Action::PassPriority);
    turn_of(&mut g, 7, 0);
    act(&mut g, Action::Activate(land, 0));
    choose(&mut g, Action::Target(obj(mine)));
    settle(&mut g);
    // Today the engine puts a commander that would go to a hand into the command zone without asking.
    // Whether its owner gets CR 903.9b's choice is an open decision.
    assert_eq!(o(&g, mine).zone, Zone::Command);
    assert!((0..4).all(|q| !g.players[q].hand.contains(&mine)));
    assert_eq!(o(&g, theirs).zone, Zone::Battlefield);
    assert!(o(&g, land).tapped);
}

#[test]
fn sanctum_of_eternity_only_on_your_turn() {
    let mut g = multi(4);
    let land = put(&mut g, 0, "Sanctum of Eternity");
    tuktuk(&mut g, 0);
    turn_of(&mut g, 4, 1);
    while g.pending != Pending::Priority(0) {
        assert_eq!((g.turn, g.step), (4, Step::Main1));
        act(&mut g, Action::PassPriority);
    }
    assert!(!can(&g, Action::Activate(land, 0)));
    turn_of(&mut g, 7, 0);
    assert!(can(&g, Action::Activate(land, 0)));
}

// ---------------------------------------------------------------- Kestia, the Cultivator

/// Kestia bestowed on `on`.
fn bestow_kestia(g: &mut Game, on: ObjId) -> ObjId {
    untap_basics(g);
    let k = hand(g, 0, "Kestia, the Cultivator");
    act(g, Action::CastAlternative(k));
    act(g, Action::Target(obj(on)));
    settle(g);
    k
}

#[test]
fn kestia_bestowed_pumps_then_becomes_a_creature() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let k = bestow_kestia(&mut g, bears);
    assert_eq!(pt(&g, bears), (6, 6));
    assert!(!g.types_of(k).creature, "an Aura");
    let cards = hand_len(&g, 0);
    let mut h = g.clone();
    attack(&mut h, &[(bears, 2)], first);
    assert_eq!(hand_len(&h, 0), cards + 1, "an enchanted creature");
    zap(&mut g, "Murder", bears, first);
    assert!(g.types_of(k).creature && o(&g, k).zone == Zone::Battlefield);
    assert_eq!(pt(&g, k), (4, 4));
}

#[test]
fn kestia_draws_once_for_each_fitting_attacker() {
    let mut g = multi(4);
    let k = put(&mut g, 0, "Kestia, the Cultivator");
    let satyr = put(&mut g, 0, "Boon Satyr");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Boon Satyr");
    let cards = hand_len(&g, 0);
    let mut h = g.clone();
    attack(&mut h, &[(k, 1), (satyr, 2), (elves, 3)], first);
    assert_eq!(hand_len(&h, 0), cards + 2, "not for the Elves");
    // Only creatures you control.
    turn_of(&mut g, 4, 1);
    let before = [0, 1].map(|p| hand_len(&g, p));
    attack(&mut g, &[(theirs, 2)], first);
    assert_eq!([0, 1].map(|p| hand_len(&g, p)), before);
}

#[test]
fn kestia_draws_one_card_for_an_enchanted_enchantment_creature() {
    let mut g = multi(4);
    let satyr = put(&mut g, 0, "Boon Satyr");
    bestow_kestia(&mut g, satyr);
    let cards = hand_len(&g, 0);
    attack(&mut g, &[(satyr, 3)], first);
    assert_eq!(hand_len(&g, 0), cards + 1);
}

// ---------------------------------------------------------------- Master of Predicaments

/// Master of Predicaments hits seat 2 with these cards in seat 0's hand.
fn master(names: &[&str]) -> (Game, Vec<ObjId>) {
    let mut g = multi(4);
    let m = put(&mut g, 0, "Master of Predicaments");
    let cards = names.iter().map(|n| hand(&mut g, 0, n)).collect();
    attack(&mut g, &[(m, 2)], first);
    let mut guard = 0;
    while why(&g).is_none() && g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    (g, cards)
}

/// `master`, then you choose the first card and the damaged player says whether it's greater than 4.
fn guessed(name: &str, greater: bool) -> (Game, ObjId) {
    let (mut g, cards) = master(&[name]);
    assert_eq!((g.pending, why(&g)), (Pending::Decide(0), Some(Ask::SecretCard)));
    act(&mut g, Action::Pick(cards[0]));
    assert_eq!(
        (g.pending, why(&g)),
        (Pending::Decide(2), Some(Ask::GuessGreater)),
        "the damaged player guesses"
    );
    act(&mut g, if greater { Action::Yes } else { Action::No });
    assert_eq!((g.pending, why(&g)), (Pending::Decide(0), Some(Ask::CastGuessed)));
    (g, cards[0])
}

#[test]
fn master_of_predicaments_casts_the_card_free_after_a_wrong_guess() {
    for (name, said) in [("Colossal Dreadmaw", false), ("Highborn Vampire", true)] {
        let (mut g, card) = guessed(name, said);
        assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
        let mut no = g.clone();
        act(&mut no, Action::No);
        assert_eq!(o(&no, card).zone, Zone::Hand, "you may");
        act(&mut g, Action::Yes);
        assert_eq!(g.pending, Pending::FreeCast(0));
        act(&mut g, Action::Cast(card));
        settle(&mut g);
        assert_eq!(o(&g, card).zone, Zone::Battlefield);
        assert!(g.permanents(0).all(|x| !g.types_of(x).land || !o(&g, x).tapped));
    }
}

#[test]
fn master_of_predicaments_right_guess_casts_nothing() {
    // Mana value 4 isn't greater than 4.
    for (name, said) in [("Colossal Dreadmaw", true), ("Highborn Vampire", false)] {
        let (mut g, card) = guessed(name, said);
        assert_eq!(g.legal_actions(), vec![Action::No]);
        act(&mut g, Action::No);
        assert_eq!(o(&g, card).zone, Zone::Hand);
    }
}

#[test]
fn master_of_predicaments_without_a_card_asks_nothing() {
    let (g, _) = master(&[]);
    assert_eq!((why(&g), g.step), (None, Step::Main2));
}

#[test]
fn two_masters_of_predicaments_have_each_damaged_player_guess() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Master of Predicaments");
    let b = put(&mut g, 0, "Master of Predicaments");
    let card = hand(&mut g, 0, "Colossal Dreadmaw");
    let mut guessers = Vec::new();
    combat(&mut g, &[(a, 1), (b, 3)], |g| match (why(g), g.pending) {
        (Some(Ask::SecretCard), Pending::Decide(0)) => Action::Pick(card),
        (Some(Ask::GuessGreater), Pending::Decide(q)) => {
            guessers.push(q);
            Action::Yes // right
        }
        (Some(k), p) => {
            assert_eq!((k, p), (Ask::CastGuessed, Pending::Decide(0)));
            Action::No
        }
        _ => first(g),
    });
    guessers.sort();
    assert_eq!(guessers, vec![1, 3]);
    assert_eq!(o(&g, card).zone, Zone::Hand);
}

// ---------------------------------------------------------------- Brenard, Ginger Sculptor

/// `id` gets lethal damage; what follows is answered with `f`.
fn kill(g: &mut Game, id: ObjId, f: impl FnMut(&Game) -> Action) {
    g.objects[id.0 as usize].damage = 50;
    act(g, Action::PassPriority);
    run(g, f);
    assert_ne!(o(g, id).zone, Zone::Battlefield);
}

#[test]
fn brenard_strengthens_your_food_and_golem_creatures() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Brenard, Ginger Sculptor");
    let golem = put(&mut g, 0, "Solemn Simulacrum");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Solemn Simulacrum");
    assert_eq!(
        [b, golem, bears, theirs].map(|x| pt(&g, x)),
        [(3, 3), (4, 4), (2, 2), (2, 2)]
    );
    assert_eq!(
        [b, golem, bears, theirs].map(|x| g.keywords(x).has(Keywords::TRAMPLE)),
        [false, true, false, false]
    );
}

#[test]
fn brenard_bakes_a_copy_of_the_dead_creature() {
    let mut g = multi(4);
    put(&mut g, 0, "Brenard, Ginger Sculptor");
    let vampire = put(&mut g, 0, "Highborn Vampire");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let mut no = g.clone();
    kill(&mut no, vampire, no_or_first);
    assert_eq!(o(&no, vampire).zone, Zone::Graveyard, "you may");
    assert!(tokens(&no, 0, "Highborn Vampire").is_empty());

    kill(&mut g, vampire, yes_or_first);
    assert_eq!(o(&g, vampire).zone, Zone::Exile);
    let made = tokens(&g, 0, "Highborn Vampire");
    assert_eq!(made.len(), 1);
    let t = made[0];
    // A 1/1 that's a Food and a Golem: Brenard's +2/+2 once.
    assert_eq!(pt(&g, t), (3, 3));
    assert!(g.keywords(t).has(Keywords::TRAMPLE));
    assert!(g.types_of(t).artifact && g.types_of(t).creature);
    for s in ["Food", "Golem", "Vampire", "Warrior"] {
        assert!(g.has_subtype(t, s), "{s}");
    }
    // Another player's creature isn't yours.
    kill(&mut g, theirs, |g| panic!("asked {:?}", g.decision));
    assert_eq!(o(&g, theirs).zone, Zone::Graveyard);

    // "{2}, {T}, Sacrifice this token: You gain 3 life." It's a creature, so not the turn it came.
    let act_it = Action::Activate(t, 0);
    let ready = |g: &mut Game| {
        turn_of(g, 7, 0);
        untap_basics(g);
    };
    let mut h = g.clone();
    ready(&mut h);
    assert!(can(&h, act_it));
    act(&mut h, act_it);
    run(&mut h, |g| panic!("a token died, asked {:?}", g.decision));
    assert_eq!(life(&h), vec![43, 40, 40, 40]);
    assert!(tokens(&h, 0, "Highborn Vampire").is_empty());
}

#[test]
fn brenard_himself_dying_makes_nothing() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Brenard, Ginger Sculptor");
    // It isn't a commander here: a card of the same name.
    kill(&mut g, b, |g| panic!("asked {:?}", g.decision));
    assert_eq!(o(&g, b).zone, Zone::Graveyard);
}

// ---------------------------------------------------------------- Nameless Inversion

#[test]
fn nameless_inversion_takes_the_creature_types_with_it() {
    let mut g = multi(4);
    let elves = put(&mut g, 2, "Llanowar Elves");
    put(&mut g, 2, "Elvish Archdruid");
    plus(&mut g, elves, 4);
    assert_eq!(pt(&g, elves), (6, 6));
    zap(&mut g, "Nameless Inversion", elves, first);
    assert_eq!(pt(&g, elves), (8, 2), "+3/-3, and no longer an Elf");
    assert!(!g.has_subtype(elves, "Elf") && !g.has_subtype(elves, "Druid"));
    assert!(g.types_of(elves).creature);
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, elves), (6, 6), "until end of turn");
    assert!(g.has_subtype(elves, "Elf"));
}

#[test]
fn nameless_inversion_kills_and_is_every_creature_type() {
    let mut g = multi(4);
    let bears = put(&mut g, 3, "Grizzly Bears");
    let s = hand(&mut g, 0, "Nameless Inversion");
    assert!(g.has_subtype(s, "Goblin") && g.has_subtype(s, "Shapeshifter"));
    act(&mut g, Action::Cast(s));
    choose(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!(o(&g, bears).zone, Zone::Graveyard);
    assert_eq!(o(&g, s).zone, Zone::Graveyard);
}

// ---------------------------------------------------------------- Shields of Velis Vel

#[test]
fn shields_of_velis_vel_changes_one_players_creatures() {
    let mut g = multi(4);
    let bears = [0, 1, 2, 2].map(|p| put(&mut g, p, "Grizzly Bears"));
    let s = hand(&mut g, 0, "Shields of Velis Vel");
    act(&mut g, Action::Cast(s));
    for q in 0..4 {
        assert!(can(&g, at(q)), "seat {q}");
    }
    act(&mut g, at(2));
    settle(&mut g);
    let late = put(&mut g, 2, "Grizzly Bears");
    let sizes = |g: &Game| bears.map(|x| pt(g, x));
    assert_eq!(sizes(&g), [(2, 2), (2, 2), (2, 3), (2, 3)]);
    assert_eq!(
        bears.map(|x| g.has_subtype(x, "Goblin")),
        [false, false, true, true]
    );
    assert_eq!((pt(&g, late), g.has_subtype(late, "Goblin")), ((2, 2), false));
    let one = bears[2];
    assert!(g.has_subtype(one, "Bear") && !g.has_subtype(one, "Food") && !g.has_subtype(one, "Forest"));
    // Seat 2's lord counts them now.
    let mut h = g.clone();
    put(&mut h, 2, "Goblin Chieftain");
    assert_eq!(sizes(&h), [(2, 2), (2, 2), (3, 4), (3, 4)]);
    turn_of(&mut g, 4, 1);
    assert_eq!(sizes(&g), [(2, 2); 4], "until end of turn");
    assert!(!g.has_subtype(one, "Goblin"));
}
