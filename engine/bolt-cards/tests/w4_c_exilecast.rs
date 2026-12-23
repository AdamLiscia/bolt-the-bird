//! Push 4 core, lane exilecast: cards that cast one of the cards they just exiled, and lasting
//! permissions for one. Scripts in src/scripts/w4_c_exilecast.rs, engine in
//! bolt-core/src/game/w4c_exilecast.rs. Helpers copied from w3_c_e.rs.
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
    Action, CommanderOptions, Decision, Game, Keywords, LpPbWhy, ObjId, Pending, Step, Target, W4cxWhy, Zone,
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
    // No opening hands or draw: each test deals its own.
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Whether any action now casts or plays `c`.
fn castable(g: &Game, c: ObjId) -> bool {
    g.legal_actions().iter().any(|a| {
        matches!(*a,
            Action::Cast(x)
            | Action::PlayLand(x)
            | Action::CastKicked(x)
            | Action::CastX(x, _)
            | Action::CastAlternative(x)
            | Action::CastFlashback(x)
            | Action::CastFromGraveyard(x)
            | Action::CastFromGraveyardAs(x, _)
            | Action::CastWith(x, _)
            | Action::CastModal(x, _) if x == c)
    })
}

/// The first of lane E's ways to cast `c` offered now.
fn way(g: &Game, c: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
}

fn use_way(g: &mut Game, c: ObjId) {
    let a = way(g, c).unwrap_or_else(|| panic!("no way to cast {c:?}: {:?}", g.legal_actions()));
    act(g, a);
}

/// `c` attacks seat `q` alone.
fn attack(g: &mut Game, c: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| match *a {
            Action::Attack(x) => x == c,
            Action::AttackPlayer(x, r) => x == c && r == q,
            _ => false,
        })
        .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
    act(g, a);
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
}

/// Passes to a cast window, answering any target asked for on the way with `want`.
fn to_window(g: &mut Game, want: Vec<Target>) {
    let mut f = pick(want);
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 100, "no window: {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            f(g)
        };
        act(g, a);
    }
}

fn next_turn(g: &mut Game) {
    let turn = g.turn;
    advance(g, |g| {
        g.turn > turn && g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
    });
}

fn target_player(q: usize) -> impl FnMut(&Game) -> Action {
    pick(vec![Target::Player(q)])
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.obj(x).tapped && g.def_of(x).types.land)
        .count()
}

/// Seat 0 kills `c`.
fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    let mut f = pick(vec![Target::Object(c)]);
    run(g, |g| if can(g, Action::Yes) { Action::Yes } else { f(g) });
}

/// Plays on to `done`, answering what isn't priority or combat with `f`.
fn drive(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) | Pending::FreeCast(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn window(g: &Game) -> bool {
    matches!(g.pending, Pending::FreeCast(_))
}

fn quiet(g: &Game) -> bool {
    g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_))
}

/// Seat 0's second main phase this turn, with nothing on the stack.
fn main2(g: &Game) -> bool {
    g.step == Step::Main2 && quiet(g) && g.pending == Pending::Priority(0)
}

/// This lane's question, if it's asked now.
fn mine(g: &Game) -> Option<W4cxWhy> {
    match g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cExilecast(why),
            ..
        }) => Some(why),
        _ => None,
    }
}

/// The question is asked of seat 0, with these answers.
fn asked(g: &Game, why: W4cxWhy, want: &[Action]) {
    assert_eq!(mine(g), Some(why));
    assert_eq!(g.pending, Pending::Decide(0));
    let legal = g.legal_actions();
    assert_eq!(legal.len(), want.len(), "{legal:?}");
    assert!(want.iter().all(|a| legal.contains(a)), "{legal:?}");
}

/// Seat `p`'s library is these cards, the last on top. The others go to their graveyard.
fn only_library(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    for c in std::mem::take(&mut g.players[p].library) {
        g.objects[c.0 as usize].zone = Zone::Graveyard;
        g.players[p].graveyard.push(c);
    }
    names.iter().map(|n| library(g, p, n)).collect()
}

#[test]
fn every_lane_exilecast_card_is_supported() {
    // Living Lore: [needs:choice] exile choice must be made as it enters (614.12)
    for name in bolt_cards::scripts::W4_C_EXILECAST_SCRIPTED {
        supported(name);
    }
}

/// The lane's hooks do nothing to other cards: the same games with its flag on and off.
#[test]
fn other_cards_play_the_same_with_the_lanes_hooks_on() {
    let pool = [
        "Faithless Looting",
        "Think Twice",
        "Treasure Cruise",
        "Muldrotha, the Gravetide",
        "Gravecrawler",
        "Bloodbraid Elf",
        "Light Up the Stage",
        "Counterspell",
        "Lightning Bolt",
        "Ragavan, Nimble Pilferer",
        "Grizzly Bears",
        "Swab Goblin",
        "Behold the Multiverse",
        "Mind Stone",
        "Reanimate",
        "Forest",
        "Island",
        "Swamp",
        "Mountain",
    ];
    let set = set("CMD").unwrap();
    let known: Vec<usize> = pool
        .iter()
        .filter_map(|n| set.index_of(n))
        .filter(|&d| set.supported[d])
        .collect();
    assert!(known.len() >= 14, "{} cards", known.len());
    for (seats, seed) in [(2, 1u64), (2, 2), (4, 3), (4, 4)] {
        let mut g = multi(seats);
        for p in 0..seats {
            for (i, &d) in known.iter().enumerate() {
                let zone = [Zone::Hand, Zone::Graveyard, Zone::Library][(i + p) % 3];
                g.add_card(p, d, zone);
            }
        }
        let mut on = g.clone();
        on.w4cx.on = true;
        let mut roll = seed;
        for _ in 0..500 {
            if g.is_over() {
                break;
            }
            let (a, b) = (g.legal_actions(), on.legal_actions());
            assert_eq!(a, b);
            roll = roll
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let pick = a[(roll >> 33) as usize % a.len()];
            act(&mut g, pick);
            act(&mut on, pick);
            let state = |g: &Game| {
                let o: Vec<_> = g.objects.iter().map(|o| (o.zone, o.zcc, o.def)).collect();
                (o, life(g))
            };
            assert_eq!(state(&g), state(&on), "after {pick:?}");
        }
        assert!(!g.w4cx.on, "set only by the lane's own cards");
    }
}

// ----- Cast as the spell or ability resolves -----

#[test]
fn power_pack_casts_the_card_at_your_next_upkeep_and_exiles_it() {
    let mut g = multi(4);
    let pack = put(&mut g, 0, "Power Pack");
    let div = graveyard(&mut g, 0, "Divination");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    attack(&mut g, pack, 2);
    advance(&mut g, main2);
    assert_eq!((zone(&g, div), zone(&g, bears)), (Zone::Exile, Zone::Graveyard));
    assert!(!castable(&g, div), "not before the upkeep");
    advance(&mut g, window);
    assert_eq!(
        (g.turn, g.step, g.pending),
        (7, Step::Upkeep, Pending::FreeCast(0))
    );
    let mut no = g.clone();
    act(&mut no, Action::PassPriority);
    turn_of(&mut no, 7, 0);
    assert_eq!(zone(&no, div), Zone::Exile);
    assert!(!castable(&no, div), "only as the ability resolves");
    let cards = hand_len(&g, 0);
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), tapped_lands(&g, 0)), (cards + 2, 0));
    assert_eq!(zone(&g, div), Zone::Exile, "exile it instead");
}

/// Ruling: "If you choose not to cast the card, it remains in exile."
#[test]
fn bismuth_mindrender_casts_the_damaged_players_card_for_life() {
    let mut g = multi(4);
    let mindrender = put(&mut g, 0, "Bismuth Mindrender");
    let div = library(&mut g, 2, "Divination");
    let land = library(&mut g, 2, "Plains");
    let mut poor = g.clone();
    attack(&mut g, mindrender, 2);
    advance(&mut g, window);
    assert_eq!((zone(&g, div), zone(&g, land)), (Zone::Exile, Zone::Exile));
    let mut no = g.clone();
    act(&mut no, Action::PassPriority);
    advance(&mut no, main2);
    assert_eq!((zone(&no, div), life(&no)[0]), (Zone::Exile, 40));
    assert!(!castable(&no, div));
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!((life(&g)[0], hand_len(&g, 0), tapped_lands(&g, 0)), (37, 2, 0));
    assert_eq!(life(&g)[1..], [40, 36, 40]);
    assert_eq!((zone(&g, div), g.obj(div).owner), (Zone::Graveyard, 2));
    // CR 119.4: 2 life can't pay 3.
    poor.players[0].life = 2;
    attack(&mut poor, mindrender, 2);
    drive(&mut poor, |g| window(g) || main2(g), first);
    assert!(main2(&poor), "nothing to offer");
    assert_eq!((zone(&poor, div), life(&poor)[0]), (Zone::Exile, 2));
}

/// Ruling: "Timing restrictions based on their types are ignored": a sorcery and a creature, in the end step.
#[test]
fn kefka_casts_any_number_and_each_owner_loses_that_much() {
    let mut g = multi(4);
    let kefka = put(&mut g, 0, "Kefka, Dancing Mad");
    let div = graveyard(&mut g, 1, "Divination");
    let shock = graveyard(&mut g, 2, "Shock");
    let bears = graveyard(&mut g, 3, "Grizzly Bears");
    let own = graveyard(&mut g, 0, "Think Twice");
    assert!(g.keywords(kefka).has(Keywords::INDESTRUCTIBLE));
    advance(&mut g, window);
    assert_eq!((g.turn, g.step), (3, Step::End));
    assert_eq!(zone(&g, own), Zone::Graveyard, "opponents' graveyards only");
    act(&mut g, Action::Cast(div));
    assert!(window(&g), "any number");
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::PassPriority);
    assert_eq!(life(&g), [40, 37, 40, 38], "as the ability resolves");
    assert_eq!(zone(&g, shock), Zone::Exile);
    settle(&mut g);
    assert_eq!(g.obj(bears).controller, 0);
    assert_eq!((zone(&g, bears), tapped_lands(&g, 0)), (Zone::Battlefield, 0));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(kefka).has(Keywords::INDESTRUCTIBLE));
}

/// "If you cast a creature spell this way, it gains haste and 'At the beginning of the end step, sacrifice
/// this creature.'"
#[test]
fn strago_and_relm_casts_a_creature_that_is_sacrificed_at_the_end_step() {
    let mut g = multi(4);
    let strago = put(&mut g, 0, "Strago and Relm");
    let deeper = library(&mut g, 2, "Divination");
    let bears = library(&mut g, 2, "Grizzly Bears");
    let rock = library(&mut g, 2, "Mind Stone");
    act(&mut g, Action::Activate(strago, 0));
    to_window(&mut g, vec![Target::Player(2)]);
    assert_eq!((zone(&g, rock), zone(&g, deeper)), (Zone::Exile, Zone::Library));
    assert!(!castable(&g, rock), "only the last card");
    let mut no = g.clone();
    act(&mut no, Action::PassPriority);
    assert_eq!(zone(&no, bears), Zone::Exile);
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!((zone(&g, bears), g.obj(bears).controller), (Zone::Battlefield, 0));
    assert!(g.keywords(bears).has(Keywords::HASTE));
    assert_eq!(tapped_lands(&g, 0), 3);
    advance(&mut g, |g| g.obj(bears).zone == Zone::Graveyard);
    assert_eq!((g.turn, g.step, g.obj(bears).owner), (3, Step::End, 2));
}

#[test]
fn vault_112_pays_energy_and_plays_one_of_that_many_cards() {
    let mut g = multi(4);
    let saga = hand(&mut g, 0, "Vault 112: Sadistic Simulation");
    let bears = put(&mut g, 2, "Grizzly Bears");
    cast_with(&mut g, saga, pick(vec![Target::Object(bears)]));
    let b = g.obj(bears);
    assert_eq!((b.tapped, b.stun, g.players[0].energy), (true, 1, 2));
    turn_of(&mut g, 7, 0);
    assert_eq!(g.players[0].energy, 4);
    let third = |g: &Game| g.turn == 11 && matches!(g.pending, Pending::Decide(0)) && g.step == Step::Main1;
    advance(&mut g, third);
    let mut none = g.clone();
    let before = none.players[0].library.clone();
    act(&mut none, Action::No);
    settle(&mut none);
    assert_eq!(none.players[0].library, before, "not shuffled");
    act(&mut g, Action::Mode(3));
    assert!(window(&g));
    assert_eq!((g.players[0].energy, g.exile.len()), (1, 3));
    let land = g.exile[1];
    assert!(can(&g, Action::PlayLand(land)));
    act(&mut g, Action::PlayLand(land));
    assert!(!window(&g), "one of those cards");
    settle(&mut g);
    assert_eq!((zone(&g, land), g.exile.len()), (Zone::Battlefield, 2));
    assert_eq!(zone(&g, saga), Zone::Graveyard);
}

/// Rulings: "If the card exiled with Chandra's first ability is a land card, you can't play it and
/// Chandra deals 2 damage to each opponent." "You pay the costs for the exiled card if you cast it."
#[test]
fn chandra_casts_the_card_for_its_cost_or_hits_each_opponent() {
    let mut g = multi(4);
    let chandra = put(&mut g, 0, "Chandra, Torch of Defiance");
    g.objects[chandra.0 as usize].loyalty = 4;
    let mut land = g.clone();
    act(&mut land, Action::Loyalty(chandra, 0));
    settle(&mut land);
    assert_eq!((life(&land), land.exile.len()), (vec![40, 38, 38, 38], 1));
    let div = library(&mut g, 0, "Divination");
    act(&mut g, Action::Loyalty(chandra, 0));
    advance(&mut g, window);
    let mut no = g.clone();
    act(&mut no, Action::PassPriority);
    assert_eq!(life(&no), [40, 38, 38, 38]);
    assert!(!castable(&no, div), "only as it resolves");
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!((life(&g), tapped_lands(&g, 0)), (vec![40; 4], 3));
    assert_eq!((hand_len(&g, 0), g.obj(chandra).loyalty), (2, 5));
}

/// Ruling: "Chandra's emblem's ability resolves before the spell that caused it to trigger."
#[test]
fn chandras_other_abilities() {
    let mut g = multi(4);
    let chandra = put(&mut g, 0, "Chandra, Torch of Defiance");
    g.objects[chandra.0 as usize].loyalty = 7;
    let angel = put(&mut g, 2, "Serra Angel");
    let mut three = g.clone();
    act(&mut three, Action::Loyalty(chandra, 2));
    run(&mut three, pick(vec![Target::Object(angel)]));
    assert_eq!(
        (zone(&three, angel), three.obj(chandra).loyalty),
        (Zone::Graveyard, 4)
    );
    act(&mut g, Action::Loyalty(chandra, 3));
    settle(&mut g);
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, target_player(2));
    assert_eq!(life(&g), [40, 40, 33, 40]);
}

/// Rulings: "You can look at each card you exile before deciding whether to push your luck or stop."
/// "Any cards not cast, including land cards, remain in exile."
#[test]
fn dance_with_calamity_offers_the_cards_up_to_thirteen() {
    let mut g = multi(4);
    let dance = hand(&mut g, 0, "Dance with Calamity");
    let mut over = g.clone();
    let cards = only_library(&mut g, 0, &["Divination", "Time Warp", "Gigantosaurus"]); // 3 + 5 + 5
    act(&mut g, Action::Cast(dance));
    drive(&mut g, |g| mine(g).is_some(), first);
    asked(&g, W4cxWhy::May, &[Action::Yes, Action::No]);
    let mut stop = g.clone();
    act(&mut stop, Action::Yes);
    act(&mut stop, Action::No);
    let exiled = |g: &Game, all: &[ObjId]| all.iter().filter(|&&c| zone(g, c) == Zone::Exile).count();
    assert_eq!((exiled(&stop, &cards), window(&stop)), (1, true));
    drive(&mut g, window, yes_or_first);
    assert_eq!(exiled(&g, &cards), 3);
    act(&mut g, Action::Cast(cards[2]));
    act(&mut g, Action::Cast(cards[1]));
    let mut f = target_player(0);
    drive(&mut g, window, &mut f);
    act(&mut g, Action::PassPriority);
    run(&mut g, f);
    assert_eq!(
        (zone(&g, cards[2]), zone(&g, cards[1])),
        (Zone::Battlefield, Zone::Graveyard)
    );
    assert_eq!(zone(&g, cards[0]), Zone::Exile);
    assert!(!castable(&g, cards[0]));
    assert_eq!(tapped_lands(&g, 0), 8);
    // 14: none may be cast.
    let cards = only_library(
        &mut over,
        0,
        &["Divination", "Time Warp", "Gigantosaurus", "Shock"],
    );
    act(&mut over, Action::Cast(dance));
    drive(&mut over, |g| window(g) || quiet(g), yes_or_first);
    assert!(!window(&over));
    assert_eq!(exiled(&over, &cards), 4);
}

/// Rulings: "Check the number of artifacts you control as the ability resolves, including the Treasure
/// token you just created." "If you don't cast it without paying its mana cost but rather cast it later
/// in the turn, you must pay its costs, and you must follow all applicable timing rules."
#[test]
fn rashmi_and_ragavan_casts_free_below_your_artifacts_or_later_for_its_cost() {
    let mut g = multi(4);
    put(&mut g, 0, "Rashmi and Ragavan");
    let div = library(&mut g, 2, "Divination");
    let shock = hand(&mut g, 0, "Shock");
    let mut rich = g.clone();
    act(&mut g, Action::Cast(shock));
    drive(&mut g, |g| window(g) || quiet(g), target_player(2));
    assert!(quiet(&g), "3 isn't less than 1");
    assert_eq!((zone(&g, div), tokens(&g, 0, "Treasure").len()), (Zone::Exile, 1));
    assert!(castable(&g, div));
    let mut later = g.clone();
    turn_of(&mut later, 7, 0);
    assert!(!castable(&later, div), "this turn");
    let taps = tapped_lands(&g, 0);
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!((zone(&g, div), tapped_lands(&g, 0)), (Zone::Graveyard, taps + 3));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "the first spell only");
    for _ in 0..3 {
        put(&mut rich, 0, "Mind Stone");
    }
    act(&mut rich, Action::Cast(shock));
    drive(&mut rich, window, target_player(2));
    let mut no = rich.clone();
    act(&mut no, Action::PassPriority);
    settle(&mut no);
    assert!(castable(&no, div), "this turn, for its cost");
    act(&mut rich, Action::Cast(div));
    settle(&mut rich);
    assert_eq!((zone(&rich, div), tapped_lands(&rich, 0)), (Zone::Graveyard, 1));
    // Another player's turn: not one of yours.
    turn_of(&mut rich, 4, 1);
    while rich.pending != Pending::Priority(0) {
        act(&mut rich, Action::PassPriority);
    }
    let think = hand(&mut rich, 0, "Think Twice");
    let treasures = tokens(&rich, 0, "Treasure").len();
    act(&mut rich, Action::Cast(think));
    settle(&mut rich);
    assert_eq!(tokens(&rich, 0, "Treasure").len(), treasures);
}

/// Ruling: "You don't have to cast an instant or sorcery spell this way. If you don't, all exiled
/// instant or sorcery cards will be put into your hand."
#[test]
fn muse_vortex_casts_one_and_takes_the_other_spells() {
    let mut g = game2();
    let deeper = library(&mut g, 0, "Shock");
    let warp = library(&mut g, 0, "Time Warp");
    let div = library(&mut g, 0, "Divination");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let land = library(&mut g, 0, "Plains");
    let vortex = hand(&mut g, 0, "Muse Vortex");
    act(&mut g, Action::CastX(vortex, 4));
    advance(&mut g, window);
    assert!(can(&g, Action::Cast(div)));
    assert!(!castable(&g, warp), "5 is more than X");
    assert!(!castable(&g, bears) && !castable(&g, land));
    let bottom = |g: &Game| {
        let mut low = g.players[0].library[..2].to_vec();
        low.sort();
        low
    };
    let mut no = g.clone();
    act(&mut no, Action::PassPriority);
    assert_eq!((zone(&no, div), zone(&no, warp)), (Zone::Hand, Zone::Hand));
    assert_eq!(bottom(&no), [bears, land]);
    act(&mut g, Action::Cast(div));
    assert_eq!((zone(&g, div), zone(&g, warp)), (Zone::Stack, Zone::Hand));
    assert_eq!(bottom(&g), [bears, land]);
    settle(&mut g);
    assert_eq!((zone(&g, deeper), tapped_lands(&g, 0)), (Zone::Hand, 6), "drawn");
}

#[test]
fn plargg_reveals_to_a_cheap_nonlegendary_card_and_bottoms_the_rest() {
    let mut g = multi(4);
    let plargg = put(&mut g, 0, "Plargg, Dean of Chaos");
    let shock = library(&mut g, 0, "Shock");
    let giant = library(&mut g, 0, "Gigantosaurus");
    let legend = library(&mut g, 0, "Tyrox, Saurid Tyrant"); // mana value 2
    let land = library(&mut g, 0, "Plains");
    let card = hand(&mut g, 0, "Divination");
    let mut loot = g.clone();
    act(&mut loot, Action::ActivateWith(plargg, 0, card));
    settle(&mut loot);
    assert_eq!(
        (zone(&loot, card), zone(&loot, land)),
        (Zone::Graveyard, Zone::Hand)
    );
    act(&mut g, Action::Activate(plargg, 1));
    advance(&mut g, window);
    assert!(can(&g, Action::Cast(shock)));
    assert!(![giant, legend, land].iter().any(|&c| castable(&g, c)));
    let low = |g: &Game, n: usize| {
        let mut v = g.players[0].library[..n].to_vec();
        v.sort();
        v
    };
    let mut no = g.clone();
    act(&mut no, Action::PassPriority);
    assert_eq!(low(&no, 4), [shock, giant, legend, land]);
    act(&mut g, Action::Cast(shock));
    run(&mut g, target_player(2));
    assert_eq!((life(&g)[2], tapped_lands(&g, 0)), (38, 5));
    assert_eq!(low(&g, 3), [giant, legend, land]);
}

/// Rulings: "Untapping an attacking creature doesn't remove it from combat." "Then you choose which
/// creatures to tap, if any."
#[test]
fn augusta_untaps_the_team_then_taps_any_number() {
    let mut g = multi(4);
    let card = hand(&mut g, 0, "Plargg, Dean of Chaos");
    act(&mut g, Action::CastModal(card, 1));
    settle(&mut g);
    assert_eq!(g.def_of(card).name, "Augusta, Dean of Order");
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Balduvian Bears"));
    let theirs = put(&mut g, 2, "Runeclaw Bear");
    let size = |g: &Game, c: ObjId| (g.power(c), g.toughness(c));
    assert_eq!(
        (size(&g, a), size(&g, card), size(&g, theirs)),
        ((2, 3), (1, 3), (2, 2))
    );
    attack(&mut g, a, 2);
    drive(&mut g, |g| mine(g).is_some(), first);
    assert!(!g.obj(a).tapped, "untapped");
    let all = [Action::Pick(card), Action::Pick(a), Action::Pick(b), Action::No];
    asked(&g, W4cxWhy::Pick, &all);
    act(&mut g, Action::Pick(a));
    act(&mut g, Action::No);
    assert_eq!((size(&g, a), size(&g, b)), ((3, 2), (2, 3)));
    advance(&mut g, main2);
    assert_eq!(life(&g)[2], 37);
}

// ----- A lasting permission -----

/// Ruling: "The card exiled by the second ability is exiled face up. Casting it follows the normal rules
/// for casting that card."
#[test]
fn conspiracy_theorist_exiles_one_of_the_cards_discarded_together() {
    let mut g = multi(4);
    let theorist = put(&mut g, 0, "Conspiracy Theorist");
    let looting = hand(&mut g, 0, "Faithless Looting");
    let div = library(&mut g, 0, "Divination");
    let shock = library(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(looting));
    drive(&mut g, |g| mine(g).is_some(), first);
    let want = [Action::Pick(div), Action::Pick(shock), Action::No];
    asked(&g, W4cxWhy::Pick, &want);
    let mut no = g.clone();
    act(&mut no, Action::No);
    settle(&mut no);
    assert_eq!(
        (zone(&no, div), zone(&no, shock)),
        (Zone::Graveyard, Zone::Graveyard)
    );
    act(&mut g, Action::Pick(div));
    settle(&mut g); // one trigger for both cards
    assert_eq!((zone(&g, div), zone(&g, shock)), (Zone::Exile, Zone::Graveyard));
    assert!(castable(&g, div));
    let mut later = g.clone();
    turn_of(&mut later, 7, 0);
    assert!(!castable(&later, div), "this turn");
    let taps = tapped_lands(&g, 0);
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!((zone(&g, div), tapped_lands(&g, 0)), (Zone::Graveyard, taps + 3));
    // Attacking: {1} and a card for a card. A land discarded doesn't count.
    let (cards, taps) = (hand_len(&g, 0), tapped_lands(&g, 0));
    for c in g.players[0].hand.clone() {
        assert!(g.def_of(c).types.land, "only lands left");
    }
    attack(&mut g, theorist, 2);
    drive(&mut g, main2, yes_or_first);
    assert_eq!((hand_len(&g, 0), tapped_lands(&g, 0)), (cards, taps + 1));
}

#[test]
fn heaven_sent_comes_back_until_an_opponent_dies() {
    let mut g = multi(4);
    let saga = hand(&mut g, 0, "Heaven Sent");
    cast_with(&mut g, saga, first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    turn_of(&mut g, 7, 0);
    assert_eq!(tokens(&g, 0, "Clue").len(), 2);
    let mut kill = g.clone();
    kill.players[2].life = 1;
    turn_of(&mut g, 11, 0);
    turn_of(&mut kill, 11, 0);
    assert_eq!((life(&g), zone(&g, saga)), (vec![40, 39, 39, 39], Zone::Exile));
    assert!(kill.has_left(2));
    assert_eq!(hand_len(&kill, 0), hand_len(&g, 0) + 7);
    assert_eq!(zone(&kill, saga), Zone::Graveyard, "sacrificed, not exiled");
    let mut later = g.clone();
    turn_of(&mut later, 15, 0);
    assert!(!castable(&later, saga), "this turn");
    cast_with(&mut g, saga, first);
    assert_eq!(
        (tokens(&g, 0, "Clue").len(), zone(&g, saga)),
        (3, Zone::Battlefield)
    );
}

/// Rulings: "This will give you the ability to cast the card later without paying its mana cost." "If
/// the card has {X} in its mana cost, you must choose 0."
#[test]
fn kheru_spellsnatcher_takes_the_countered_spell() {
    let mut g = multi(4);
    let snake = hand(&mut g, 0, "Kheru Spellsnatcher");
    act(&mut g, Action::CastAlternative(snake));
    settle(&mut g);
    let think = hand(&mut g, 2, "Think Twice");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(think));
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Activate(snake, 0)); // turned face up
    run(&mut g, pick(vec![Target::Object(think)]));
    assert_eq!((zone(&g, think), hand_len(&g, 2)), (Zone::Exile, 0));
    turn_of(&mut g, 7, 0);
    assert!(castable(&g, think), "as long as it remains exiled");
    let cards = hand_len(&g, 0);
    act(&mut g, Action::Cast(think));
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), tapped_lands(&g, 0)), (cards + 1, 0));
    assert_eq!((zone(&g, think), g.obj(think).owner), (Zone::Graveyard, 2));
}

/// Ruling: "The effect of Dire Fleet Daredevil doesn't change when you can cast the exiled card."
#[test]
fn dire_fleet_daredevil_casts_with_any_mana_then_exiles() {
    let mut g = multi(4);
    let pirate = hand(&mut g, 0, "Dire Fleet Daredevil");
    let div = graveyard(&mut g, 2, "Divination");
    let own = graveyard(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(pirate));
    let offered = std::cell::RefCell::new(Vec::new());
    run(&mut g, |g| {
        offered.borrow_mut().extend(object_targets(g));
        first(g)
    });
    assert!(!offered.borrow().contains(&own), "an opponent's graveyard");
    for x in named(&g, 0, "Island") {
        g.objects[x.0 as usize].tapped = true;
    }
    assert!(castable(&g, div));
    let mut later = g.clone();
    turn_of(&mut later, 7, 0);
    assert!(!castable(&later, div), "this turn");
    let cards = hand_len(&g, 0);
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), zone(&g, div)), (cards + 2, Zone::Exile));
}

#[test]
fn synth_eradicator_gets_energy_or_the_card() {
    let mut g = multi(4);
    let synth = put(&mut g, 0, "Synth Eradicator");
    attack(&mut g, synth, 2);
    drive(&mut g, |g| mine(g).is_some(), first);
    asked(&g, W4cxWhy::May, &[Action::Yes, Action::No]);
    let card = g.exile[0];
    let mut energy = g.clone();
    act(&mut energy, Action::Yes);
    advance(&mut energy, main2);
    assert_eq!(energy.players[0].energy, 2);
    assert!(!castable(&energy, card));
    act(&mut g, Action::No);
    advance(&mut g, main2);
    assert_eq!(g.players[0].energy, 0);
    act(&mut g, Action::PlayLand(card));
    assert_eq!(zone(&g, card), Zone::Battlefield);
    // {T}, pay three {E}.
    turn_of(&mut g, 7, 0);
    assert!(!can(&g, Action::Activate(synth, 0)));
    g.players[0].energy = 4;
    let mut hit = g.clone();
    act(&mut hit, Action::Activate(synth, 0));
    run(&mut hit, target_player(3));
    assert_eq!((hit.players[0].energy, life(&hit)), (1, vec![40, 40, 37, 37]));
}

/// The permission is the owner's, whoever controlled the permanent; casting it draws you a card.
#[test]
fn aerial_extortionist_lets_the_owner_cast_the_card() {
    let mut g = multi(4);
    let bird = hand(&mut g, 0, "Aerial Extortionist");
    let bears = put(&mut g, 2, "Grizzly Bears");
    g.objects[bears.0 as usize].controller = 3; // stolen
    let none = {
        let mut g = g.clone();
        act(&mut g, Action::Cast(bird));
        run(&mut g, |g| {
            let l = g.legal_actions();
            *l.iter()
                .find(|a| !matches!(a, Action::Target(_)))
                .unwrap_or(&l[0])
        });
        g
    };
    assert_eq!(zone(&none, bears), Zone::Battlefield, "up to one");
    cast_with(&mut g, bird, pick(vec![Target::Object(bears)]));
    assert_eq!(zone(&g, bears), Zone::Exile);
    assert!(!castable(&g, bears));
    turn_of(&mut g, 5, 2);
    let cards = hand_len(&g, 0);
    let own = hand(&mut g, 2, "Balduvian Bears");
    act(&mut g, Action::Cast(own));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), cards, "from their hand");
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!((zone(&g, bears), g.obj(bears).controller), (Zone::Battlefield, 2));
    assert_eq!(hand_len(&g, 0), cards + 1);
}

/// Rulings: "You'll exile a card from each opponent who was dealt damage, not from all of your
/// opponents." "It won't be available to be played on future turns."
#[test]
fn breeches_takes_a_card_from_each_opponent_hit() {
    let mut g = multi(4);
    let breeches = put(&mut g, 0, "Breeches, Brazen Plunderer");
    let goblin = put(&mut g, 0, "Swab Goblin");
    let div = library(&mut g, 2, "Divination");
    let land = library(&mut g, 3, "Plains");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(breeches, 2));
    act(&mut g, Action::AttackPlayer(goblin, 3));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, main2);
    assert_eq!(life(&g), [40, 40, 37, 38]);
    let mut exiled = g.exile.clone();
    exiled.sort();
    assert_eq!(exiled, [div, land], "one trigger, one card from each of the two");
    for x in named(&g, 0, "Island") {
        g.objects[x.0 as usize].tapped = true;
    }
    assert!(castable(&g, div) && can(&g, Action::PlayLand(land)));
    let mut later = g.clone();
    turn_of(&mut later, 7, 0);
    assert!(!castable(&later, div) && !castable(&later, land));
    act(&mut g, Action::PlayLand(land));
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!((g.obj(land).controller, hand_len(&g, 0)), (0, 2));
}

/// Damage dealt at once outside combat makes one trigger, about each opponent it was dealt to.
#[test]
fn breeches_triggers_once_for_a_pirates_damage_to_each_opponent() {
    let mut g = multi(4);
    let breeches = put(&mut g, 0, "Breeches, Brazen Plunderer");
    let goblin = put(&mut g, 0, "Swab Goblin");
    let tops: Vec<ObjId> = (0..4).map(|p| library(&mut g, p, "Divination")).collect();
    let ignition = hand(&mut g, 0, "Chandra's Ignition");
    act(&mut g, Action::Cast(ignition));
    let mut f = pick(vec![Target::Object(goblin)]);
    // To the moment the spell has resolved.
    let hit = |g: &Game| life(g)[1..] == [38, 38, 38];
    drive(&mut g, hit, &mut f);
    let of_breeches = |g: &Game| {
        let all = g.items.iter().chain(&g.triggered);
        all.filter(|i| i.source == breeches).count()
    };
    assert_eq!(of_breeches(&g), 1, "one trigger for the three opponents");
    run(&mut g, f);
    let mut exiled = g.exile.clone();
    exiled.sort();
    assert_eq!(exiled, tops[1..], "one card from each");
    assert!(tops[1..].iter().all(|&c| castable(&g, c)));
    assert_eq!(life(&g)[0], 40);
}

/// Two abilities that resolve one after the other deal damage twice; an opponent's Pirate and a source
/// that isn't a Pirate don't count.
#[test]
fn breeches_triggers_again_for_other_damage_by_your_pirates_only() {
    let mut g = multi(4);
    put(&mut g, 0, "Breeches, Brazen Plunderer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let mut not = g.clone();
    let ignition = hand(&mut not, 0, "Chandra's Ignition");
    cast_with(&mut not, ignition, pick(vec![Target::Object(bears)]));
    assert_eq!(life(&not), [40, 38, 38, 38]);
    assert!(not.exile.is_empty(), "no Pirate");
    put(&mut g, 0, "Glint-Horn Buccaneer");
    let looting = hand(&mut g, 0, "Faithless Looting");
    let mut theirs = g.clone();
    cast_with(&mut g, looting, first); // two discards: 1 damage to each opponent, twice
    assert_eq!(life(&g), [40, 38, 38, 38]);
    assert_eq!(g.exile.len(), 6, "two triggers");
    for x in named(&theirs, 0, "Glint-Horn Buccaneer") {
        theirs.objects[x.0 as usize].controller = 2; // stolen: seat 2's Pirate
    }
    let looting = hand(&mut theirs, 2, "Faithless Looting");
    turn_of(&mut theirs, 5, 2);
    let before = theirs.exile.len();
    cast_with(&mut theirs, looting, first);
    assert_eq!(life(&theirs)[1], 38);
    assert_eq!(theirs.exile.len(), before);
}

/// Ruling: "For each graveyard, you may exile a creature or planeswalker card that was just milled or
/// one that was already there. You choose which cards are exiled."
#[test]
fn king_narfis_betrayal_takes_one_card_from_each_graveyard() {
    let mut g = multi(4);
    let saga = hand(&mut g, 0, "King Narfi's Betrayal");
    let giant = graveyard(&mut g, 2, "Gigantosaurus");
    let bears = library(&mut g, 2, "Grizzly Bears");
    let turtle = library(&mut g, 3, "Aegis Turtle");
    let libraries: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    act(&mut g, Action::Cast(saga));
    drive(&mut g, |g| mine(g).is_some(), first);
    for p in 0..4 {
        assert_eq!(
            g.players[p].library.len(),
            libraries[p] - 4,
            "seat {p} mills four"
        );
    }
    asked(
        &g,
        W4cxWhy::Pick,
        &[Action::Pick(giant), Action::Pick(bears), Action::No],
    );
    act(&mut g, Action::Pick(giant));
    asked(&g, W4cxWhy::Pick, &[Action::Pick(turtle), Action::No]);
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(
        (zone(&g, giant), zone(&g, turtle)),
        (Zone::Exile, Zone::Graveyard)
    );
    assert!(!castable(&g, giant), "chapters II and III");
    turn_of(&mut g, 7, 0);
    for x in named(&g, 0, "Forest") {
        g.objects[x.0 as usize].tapped = true;
    }
    assert!(castable(&g, giant), "mana of any color");
    let mut third = g.clone();
    turn_of(&mut third, 11, 0);
    assert!(castable(&third, giant), "chapter III");
    assert_eq!(zone(&third, saga), Zone::Graveyard);
    turn_of(&mut third, 15, 0);
    assert!(!castable(&third, giant), "until end of turn");
    act(&mut g, Action::Cast(giant));
    settle(&mut g);
    assert_eq!((zone(&g, giant), g.obj(giant).controller), (Zone::Battlefield, 0));
}

/// Rulings: "use the enchanted creature's power as it last existed on the battlefield"; the cards come
/// from its owner's library, whoever controls it.
#[test]
fn dead_mans_chest_exiles_from_the_owners_library() {
    let mut g = multi(4);
    let chest = hand(&mut g, 0, "Dead Man's Chest");
    let bears = put(&mut g, 1, "Grizzly Bears");
    g.objects[bears.0 as usize].controller = 2; // seat 2 stole seat 1's
    let deeper = library(&mut g, 1, "Shock");
    let div = library(&mut g, 1, "Divination");
    let land = library(&mut g, 1, "Plains");
    cast_with(&mut g, chest, pick(vec![Target::Object(bears)]));
    murder(&mut g, bears);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(
        (zone(&g, div), zone(&g, land), zone(&g, deeper)),
        (Zone::Exile, Zone::Exile, Zone::Library)
    );
    assert!(!castable(&g, land), "spells only");
    turn_of(&mut g, 7, 0);
    for x in named(&g, 0, "Island") {
        g.objects[x.0 as usize].tapped = true;
    }
    let cards = hand_len(&g, 0);
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), zone(&g, div)), (cards + 2, Zone::Graveyard));
}

#[test]
fn author_of_shadows_chooses_one_card_of_all_opponents_graveyards() {
    let mut g = multi(4);
    let author = hand(&mut g, 0, "Author of Shadows");
    let div = graveyard(&mut g, 1, "Divination");
    let giant = graveyard(&mut g, 2, "Gigantosaurus");
    let land = graveyard(&mut g, 3, "Plains");
    let own = graveyard(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(author));
    drive(&mut g, |g| mine(g).is_some(), first);
    asked(&g, W4cxWhy::Pick, &[Action::Pick(div), Action::Pick(giant)]);
    act(&mut g, Action::Pick(giant));
    settle(&mut g);
    assert_eq!((zone(&g, land), zone(&g, own)), (Zone::Exile, Zone::Graveyard));
    turn_of(&mut g, 7, 0);
    for x in named(&g, 0, "Forest") {
        g.objects[x.0 as usize].tapped = true;
    }
    assert!(castable(&g, giant) && !castable(&g, div));
    act(&mut g, Action::Cast(giant));
    settle(&mut g);
    assert_eq!(zone(&g, giant), Zone::Battlefield);
}

/// Rulings: "If Planeswalker's Mischief leaves the battlefield, any cards it exiled are still under the
/// effect of the ability." "When cast, the card goes to its owner's graveyard after it resolves."
#[test]
fn planeswalkers_mischief_gives_the_card_back_at_the_next_end_step() {
    let mut g = multi(4);
    let mischief = put(&mut g, 0, "Planeswalker's Mischief");
    let mut creature = g.clone();
    let div = hand(&mut g, 2, "Divination");
    act(&mut g, Action::Activate(mischief, 0));
    run(&mut g, target_player(2));
    assert_eq!((zone(&g, div), tapped_lands(&g, 0)), (Zone::Exile, 4));
    let mut kept = g.clone();
    let vindicate = hand(&mut kept, 0, "Vindicate");
    cast_with(&mut kept, vindicate, pick(vec![Target::Object(mischief)]));
    assert!(castable(&kept, div));
    advance(&mut kept, |g| g.obj(div).zone == Zone::Hand);
    assert_eq!((kept.turn, kept.step), (3, Step::End));
    assert_eq!(kept.players[2].hand, [div]);
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), tapped_lands(&g, 0)), (2, 4));
    // "If you haven't cast it" (CR 603.4): it doesn't trigger.
    advance(&mut g, |g| {
        g.step == Step::End && matches!(g.pending, Pending::Priority(_))
    });
    assert!(quiet(&g), "{:?}", g.items);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!((zone(&g, div), hand_len(&g, 2)), (Zone::Graveyard, 0));
    let bears = hand(&mut creature, 2, "Grizzly Bears");
    act(&mut creature, Action::Activate(mischief, 0));
    run(&mut creature, target_player(2));
    assert_eq!(zone(&creature, bears), Zone::Hand);
}

/// Rulings: "Additional land cards milled beyond the first won't cause you to create additional
/// Treasures." "You must pay the costs to cast that spell."
#[test]
fn locke_casts_one_of_the_milled_cards_from_any_graveyard() {
    let mut g = multi(4);
    let locke = put(&mut g, 0, "Locke, Treasure Hunter");
    let old = graveyard(&mut g, 1, "Mind Stone");
    let rock = library(&mut g, 0, "Mind Stone");
    let div = library(&mut g, 1, "Divination");
    attack(&mut g, locke, 2);
    advance(&mut g, main2);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "seats 2 and 3 milled lands");
    assert!(way(&g, div).is_some() && way(&g, rock).is_some());
    assert!(!castable(&g, old), "only the cards milled this way");
    let mut later = g.clone();
    turn_of(&mut later, 7, 0);
    assert!(!castable(&later, div), "until end of turn");
    use_way(&mut g, div);
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), tapped_lands(&g, 0)), (2, 3));
    assert_eq!((zone(&g, div), g.obj(div).owner), (Zone::Graveyard, 1));
    assert!(!castable(&g, rock) && !castable(&g, div), "a spell: one");
}

#[test]
fn locke_cant_be_blocked_by_greater_power() {
    let mut g = multi(4);
    let locke = put(&mut g, 0, "Locke, Treasure Hunter");
    let giant = put(&mut g, 2, "Gigantosaurus");
    let bears = put(&mut g, 2, "Grizzly Bears");
    attack(&mut g, locke, 2);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let block = |blocker| Action::Block {
        blocker,
        attacker: locke,
    };
    assert!(can(&g, block(bears)));
    assert!(!can(&g, block(giant)));
}

// ----- A card's other half or its back face -----

const BADGER: &str = "Brightcap Badger // Fungus Frolic"; // {3}{G}, {2}{G} instant Adventure
const GIANT: &str = "Realm-Cloaked Giant // Cast Off"; // {5}{W}{W}, {3}{W}{W} sorcery Adventure
const HALVAR: &str = "Halvar, God of Battle // Sword of the Realms"; // {2}{W}{W}, {1}{W} artifact
const BIRGI: &str = "Birgi, God of Storytelling // Harnfel, Horn of Bounty"; // {2}{R}, {4}{R} artifact

/// `c` may be cast now in exactly these ways.
fn ways_to_cast(g: &Game, c: ObjId, want: &[Action]) {
    let all = [Action::Cast(c), Action::CastOmen(c), Action::CastModal(c, 1)];
    let legal = g.legal_actions();
    for a in all {
        assert_eq!(legal.contains(&a), want.contains(&a), "{a:?}: {legal:?}");
    }
}

/// "By paying life equal to the spell's mana value": the Adventure's own. Then it's exiled, and the
/// player who cast it may cast the creature.
#[test]
fn bismuth_mindrender_pays_life_for_the_adventure() {
    let mut g = multi(4);
    let mindrender = put(&mut g, 0, "Bismuth Mindrender");
    let badger = library(&mut g, 2, BADGER);
    let mut poor = g.clone();
    attack(&mut g, mindrender, 2);
    advance(&mut g, window);
    ways_to_cast(&g, badger, &[Action::Cast(badger), Action::CastOmen(badger)]);
    let mut front = g.clone();
    act(&mut front, Action::Cast(badger));
    settle(&mut front);
    assert_eq!((life(&front)[0], zone(&front, badger)), (36, Zone::Battlefield));
    act(&mut g, Action::CastOmen(badger));
    advance(&mut g, main2);
    assert_eq!((life(&g)[0], tapped_lands(&g, 0)), (37, 0));
    assert_eq!(tokens(&g, 0, "Saproling").len(), 2);
    assert_eq!(zone(&g, badger), Zone::Exile);
    ways_to_cast(&g, badger, &[Action::Cast(badger)]);
    // 3 life pays for the Adventure only.
    poor.players[0].life = 3;
    attack(&mut poor, mindrender, 2);
    advance(&mut poor, window);
    ways_to_cast(&poor, badger, &[Action::CastOmen(badger)]);
}

/// "An instant or sorcery spell with mana value X or less": each half by itself.
#[test]
fn muse_vortex_offers_only_the_halves_within_x() {
    let mut g = multi(4);
    let giant = library(&mut g, 0, GIANT); // its sorcery is 5
    let badger = library(&mut g, 0, BADGER); // its instant is 3, the creature isn't one
    let boom = library(&mut g, 0, "Boom // Bust"); // 2 and 6
    let vortex = hand(&mut g, 0, "Muse Vortex");
    act(&mut g, Action::CastX(vortex, 3));
    advance(&mut g, window);
    ways_to_cast(&g, giant, &[]);
    ways_to_cast(&g, badger, &[Action::CastOmen(badger)]);
    ways_to_cast(&g, boom, &[Action::Cast(boom)]);
    act(&mut g, Action::CastOmen(badger));
    assert_eq!((zone(&g, boom), zone(&g, giant)), (Zone::Hand, Zone::Library));
    assert_eq!(g.players[0].library[0], giant, "a creature card: on the bottom");
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 2);
    assert_eq!(zone(&g, badger), Zone::Exile);
}

/// "If it's a spell with mana value less than the number of artifacts you control": the face being cast.
#[test]
fn rashmi_and_ragavan_measures_the_face_being_cast() {
    // With the Treasure: 3 artifacts, then 4.
    for (name, stones, back) in [(HALVAR, 2, true), (BIRGI, 3, false)] {
        let mut g = multi(4);
        put(&mut g, 0, "Rashmi and Ragavan");
        for _ in 0..stones {
            put(&mut g, 0, "Mind Stone");
        }
        let card = library(&mut g, 2, name);
        let shock = hand(&mut g, 0, "Shock");
        act(&mut g, Action::Cast(shock));
        drive(&mut g, window, target_player(2));
        let faces = [Action::Cast(card), Action::CastModal(card, 1)];
        ways_to_cast(&g, card, &faces[back as usize..][..1]);
        let mut no = g.clone();
        act(&mut no, Action::PassPriority);
        settle(&mut no);
        ways_to_cast(&no, card, &faces); // for its cost, no limit
        act(&mut g, faces[back as usize]);
        settle(&mut g);
        assert_eq!((zone(&g, card), g.obj(card).controller), (Zone::Battlefield, 0));
        assert_eq!(g.types_of(card).artifact, back, "{name}");
        assert_eq!(tapped_lands(&g, 0), 1, "the Shock's");
    }
}

/// "If you cast a creature spell this way": a back face that's an artifact isn't one.
#[test]
fn strago_and_relm_keeps_an_artifact_back_face() {
    let mut g = multi(4);
    let strago = put(&mut g, 0, "Strago and Relm");
    let egon = library(&mut g, 2, "Egon, God of Death // Throne of Death");
    act(&mut g, Action::Activate(strago, 0));
    to_window(&mut g, vec![Target::Player(2)]);
    ways_to_cast(&g, egon, &[Action::Cast(egon), Action::CastModal(egon, 1)]);
    act(&mut g, Action::CastModal(egon, 1));
    settle(&mut g);
    assert!(g.types_of(egon).artifact && !g.keywords(egon).has(Keywords::HASTE));
    turn_of(&mut g, 4, 1);
    assert_eq!((zone(&g, egon), g.obj(egon).controller), (Zone::Battlefield, 0));
}

/// "Loses life equal to its mana value": the spell's, not the card's.
#[test]
fn kefka_counts_the_adventures_mana_value() {
    let mut g = multi(4);
    put(&mut g, 0, "Kefka, Dancing Mad");
    let badger = graveyard(&mut g, 2, BADGER);
    advance(&mut g, window);
    act(&mut g, Action::CastOmen(badger));
    act(&mut g, Action::PassPriority);
    assert_eq!(life(&g), [40, 40, 37, 40]);
}

/// "You may play one of those cards": a modal card's land back too.
#[test]
fn vault_112_plays_a_land_back() {
    let mut g = multi(4);
    let saga = hand(&mut g, 0, "Vault 112: Sadistic Simulation");
    cast_with(&mut g, saga, first);
    advance(&mut g, |g| {
        g.turn == 11 && matches!(g.pending, Pending::Decide(0)) && g.step == Step::Main1
    });
    let card = only_library(&mut g, 0, &["Bala Ged Recovery // Bala Ged Sanctuary"])[0];
    act(&mut g, Action::Mode(1));
    assert!(window(&g) && can(&g, Action::PlayLand(card)) && can(&g, Action::Cast(card)));
    act(&mut g, Action::PlayLand(card));
    settle(&mut g);
    assert_eq!(zone(&g, card), Zone::Battlefield);
    assert_eq!(g.def_of(card).name, "Bala Ged Sanctuary");
}

/// A lasting permission: either half for its cost, each with its own timing.
#[test]
fn locke_casts_either_half_with_its_own_timing() {
    let mut g = multi(4);
    let locke = put(&mut g, 0, "Locke, Treasure Hunter");
    let badger = library(&mut g, 1, BADGER);
    attack(&mut g, locke, 2);
    advance(&mut g, |g| {
        g.pending == Pending::Priority(0) && way(g, badger).is_some()
    });
    assert_ne!(g.step, Step::Main2, "still combat");
    let mut later = g.clone();
    use_way(&mut g, badger);
    ways_to_cast(&g, badger, &[Action::CastOmen(badger)]);
    act(&mut g, Action::CastOmen(badger));
    settle(&mut g);
    assert_eq!((tokens(&g, 0, "Saproling").len(), tapped_lands(&g, 0)), (2, 3));
    assert_eq!((zone(&g, badger), g.obj(badger).owner), (Zone::Exile, 1));
    advance(&mut later, main2);
    use_way(&mut later, badger);
    ways_to_cast(&later, badger, &[Action::Cast(badger), Action::CastOmen(badger)]);
}

#[test]
fn synth_eradicators_card_is_played_as_either_half() {
    let mut g = multi(4);
    let synth = put(&mut g, 0, "Synth Eradicator");
    let badger = library(&mut g, 0, BADGER);
    attack(&mut g, synth, 2);
    drive(&mut g, |g| mine(g).is_some(), first);
    act(&mut g, Action::No);
    advance(&mut g, |g| {
        g.pending == Pending::Priority(0) && g.items.is_empty()
    });
    ways_to_cast(&g, badger, &[Action::CastOmen(badger)]);
    advance(&mut g, main2);
    ways_to_cast(&g, badger, &[Action::Cast(badger), Action::CastOmen(badger)]);
    turn_of(&mut g, 7, 0);
    ways_to_cast(&g, badger, &[]);
}

// ----- A player leaves (CR 800.4a) -----

/// The game went on to seat 1 without seat 0, and nothing waits for a cast of theirs.
fn goes_on_without_seat_0(g: &mut Game) {
    assert!(g.has_left(0));
    assert_eq!(g.pending, Pending::Priority(1));
    assert!(g.free_casts.is_empty() && g.items.is_empty());
    let shock = hand(g, 1, "Shock");
    cast_with(g, shock, target_player(3));
    assert_eq!(life(g)[3], 38);
    assert!(quiet(g) && !window(g), "{:?}", g.pending);
    turn_of(g, 4, 1);
}

#[test]
fn a_player_who_leaves_during_their_window_casts_nothing_more() {
    let mut g = multi(4);
    let strago = put(&mut g, 0, "Strago and Relm");
    let bears = library(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::Activate(strago, 0));
    to_window(&mut g, vec![Target::Player(2)]);
    // The card's owner leaves instead: nothing to cast, and seat 0 goes on.
    let mut owner = g.clone();
    owner.concede(2);
    assert_eq!(
        (zone(&owner, bears), owner.pending),
        (Zone::Left, Pending::FreeCast(0))
    );
    assert!(!castable(&owner, bears));
    act(&mut owner, Action::PassPriority);
    assert_eq!(owner.pending, Pending::Priority(0));

    g.concede(0);
    assert_eq!(zone(&g, bears), Zone::Exile);
    assert!(!g.obj(bears).cast_free);
    goes_on_without_seat_0(&mut g);
    assert_eq!(zone(&g, bears), Zone::Exile);
    assert!(!castable(&g, bears));
}

/// What the ability had still to do doesn't happen: it no longer exists.
#[test]
fn kefkas_ability_ends_with_the_player_who_leaves() {
    let mut g = multi(4);
    put(&mut g, 0, "Kefka, Dancing Mad");
    let div = graveyard(&mut g, 1, "Divination");
    let bears = graveyard(&mut g, 3, "Grizzly Bears");
    advance(&mut g, window);
    act(&mut g, Action::Cast(div));
    assert!(window(&g), "any number");
    g.concede(0);
    assert_eq!(life(&g)[1..], [40, 40, 40], "nobody loses life for the spell");
    assert_eq!((zone(&g, div), zone(&g, bears)), (Zone::Exile, Zone::Exile));
    goes_on_without_seat_0(&mut g);
}

#[test]
fn a_player_who_leaves_at_a_question_is_offered_nothing() {
    let mut g = multi(4);
    let strago = put(&mut g, 0, "Strago and Relm");
    let bears = library(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::Activate(strago, 0));
    to_window(&mut g, vec![Target::Player(2)]);
    act(&mut g, Action::PassPriority); // the bears stay in exile
    let dance = hand(&mut g, 0, "Dance with Calamity");
    act(&mut g, Action::Cast(dance));
    drive(&mut g, |g| mine(g).is_some(), first);
    g.concede(0);
    assert_eq!((g.decision.is_none(), zone(&g, bears)), (true, Zone::Exile));
    goes_on_without_seat_0(&mut g);
}

/// The owner of one of the cards leaves: that one can't be chosen any more.
#[test]
fn a_question_goes_on_without_the_cards_of_a_player_who_left() {
    let mut g = multi(4);
    let shock = graveyard(&mut g, 1, "Shock");
    let div = graveyard(&mut g, 2, "Divination");
    let think = graveyard(&mut g, 3, "Think Twice");
    let author = hand(&mut g, 0, "Author of Shadows");
    act(&mut g, Action::Cast(author));
    drive(&mut g, |g| mine(g).is_some(), first);
    let picks = [Action::Pick(shock), Action::Pick(div), Action::Pick(think)];
    asked(&g, W4cxWhy::Pick, &picks);
    g.concede(2);
    asked(&g, W4cxWhy::Pick, &[picks[0], picks[2]]);
    act(&mut g, picks[2]);
    settle(&mut g);
    assert!(castable(&g, think) && !castable(&g, shock));
}

// ----- What a spell costs, and where a card is found -----

/// Ruling: "If you cast Toxic Deluge without paying its mana cost, you'll still choose a value for X and
/// pay X life." Both payments have to fit (CR 119.4), and no mana is paid besides.
#[test]
fn bismuth_mindrender_and_an_additional_cost_of_x_life() {
    let mut g = multi(4);
    let mindrender = put(&mut g, 0, "Bismuth Mindrender");
    let deluge = library(&mut g, 2, "Toxic Deluge");
    let bears = put(&mut g, 3, "Grizzly Bears");
    g.players[0].life = 6;
    attack(&mut g, mindrender, 2);
    advance(&mut g, window);
    assert!(can(&g, Action::CastX(deluge, 0)) && can(&g, Action::CastX(deluge, 3)));
    assert!(!can(&g, Action::CastX(deluge, 4)), "3 + 4");
    act(&mut g, Action::CastX(deluge, 2));
    assert_eq!((life(&g)[0], tapped_lands(&g, 0)), (1, 0));
    settle(&mut g);
    assert_eq!(
        (zone(&g, bears), zone(&g, mindrender)),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

/// CR 118.9a: "Only one alternative cost can be applied to any one spell as it's being cast."
#[test]
fn energy_isnt_paid_for_a_spell_thats_free_already() {
    let mut g = multi(4);
    let strago = put(&mut g, 0, "Strago and Relm");
    let nissa = put(&mut g, 0, "Nissa, Worldsoul Speaker");
    let bears = library(&mut g, 2, "Grizzly Bears");
    g.players[0].energy = 8;
    let own = hand(&mut g, 0, "Grizzly Bears");
    assert!(can(&g, Action::CastWith(own, nissa)));
    act(&mut g, Action::Activate(strago, 0));
    to_window(&mut g, vec![Target::Player(2)]);
    assert!(can(&g, Action::Cast(bears)) && !can(&g, Action::CastWith(bears, nissa)));
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!((zone(&g, bears), g.players[0].energy), (Zone::Battlefield, 8));
}

const CRADLE: &str = "Cradle Clearcutter"; // {6}, power 3; prototype {2}{G}, 1/3

/// The card came in prototyped, for this many lands in all.
fn prototyped(g: &Game, c: ObjId, lands: usize) {
    assert_eq!((zone(g, c), g.obj(c).controller), (Zone::Battlefield, 0));
    assert_eq!((g.power(c), g.toughness(c), tapped_lands(g, 0)), (1, 3, lands));
}

/// Rulings (Phyrexian Fleshgorger): "The prototype ability functions in any zone that the spell could be
/// cast from." "If an effect allows you to cast an artifact card without paying its mana cost, you could
/// either cast Blitz Automaton normally, or as a prototyped spell."
#[test]
fn a_prototype_card_is_cast_either_way_from_a_window() {
    // For its cost.
    let mut g = multi(4);
    let chandra = put(&mut g, 0, "Chandra, Torch of Defiance");
    g.objects[chandra.0 as usize].loyalty = 4;
    let c = library(&mut g, 0, CRADLE);
    act(&mut g, Action::Loyalty(chandra, 0));
    advance(&mut g, window);
    assert!(can(&g, Action::Cast(c)) && can(&g, Action::CastAlternative(c)));
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    prototyped(&g, c, 3);
    // Free: only Strago's own {2}{R} is paid.
    let mut g = multi(4);
    let strago = put(&mut g, 0, "Strago and Relm");
    let c = library(&mut g, 2, CRADLE);
    act(&mut g, Action::Activate(strago, 0));
    to_window(&mut g, vec![Target::Player(2)]);
    let mut whole = g.clone();
    act(&mut whole, Action::Cast(c));
    settle(&mut whole);
    assert_eq!((whole.power(c), tapped_lands(&whole, 0)), (3, 3));
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    prototyped(&g, c, 3);
}

/// CR 719.3a: a prototyped spell has the mana value of its prototype cost.
#[test]
fn a_prototyped_spell_is_measured_by_its_own_cost() {
    // Life equal to it: 3, where the whole card is 6.
    let mut g = multi(4);
    let mindrender = put(&mut g, 0, "Bismuth Mindrender");
    let c = library(&mut g, 2, CRADLE);
    g.players[0].life = 5;
    attack(&mut g, mindrender, 2);
    advance(&mut g, window);
    assert!(!can(&g, Action::Cast(c)) && can(&g, Action::CastAlternative(c)));
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!(life(&g)[0], 2);
    prototyped(&g, c, 0);
    // Less than four artifacts, the Treasure among them.
    let mut g = multi(4);
    put(&mut g, 0, "Rashmi and Ragavan");
    for _ in 0..3 {
        put(&mut g, 0, "Mind Stone");
    }
    let c = library(&mut g, 2, CRADLE);
    let shock = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(shock));
    drive(&mut g, window, target_player(2));
    assert!(!can(&g, Action::Cast(c)) && can(&g, Action::CastAlternative(c)));
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    prototyped(&g, c, 1);
}

#[test]
fn a_permission_lets_a_card_be_prototyped() {
    let mut g = multi(4);
    let synth = put(&mut g, 0, "Synth Eradicator");
    let c = library(&mut g, 0, CRADLE);
    attack(&mut g, synth, 2);
    drive(&mut g, main2, no_or_first);
    assert!(can(&g, Action::Cast(c)) && can(&g, Action::CastAlternative(c)));
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    prototyped(&g, c, 3);
    // One of the milled cards.
    let mut g = multi(4);
    let locke = put(&mut g, 0, "Locke, Treasure Hunter");
    let c = library(&mut g, 2, CRADLE);
    attack(&mut g, locke, 2);
    advance(&mut g, main2);
    use_way(&mut g, c);
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    prototyped(&g, c, 3);
}

/// CR 701.17c: "An effect that refers to a milled card can find that card in the zone it moved to from the
/// library, as long as that zone is a public zone."
#[test]
fn locke_finds_the_milled_cards_in_exile() {
    let mut g = multi(4);
    let locke = put(&mut g, 0, "Locke, Treasure Hunter");
    let rock = library(&mut g, 0, "Mind Stone");
    let div = library(&mut g, 1, "Divination");
    put(&mut g, 3, "Rest in Peace");
    attack(&mut g, locke, 2);
    advance(&mut g, main2);
    assert_eq!((zone(&g, rock), zone(&g, div)), (Zone::Exile, Zone::Exile));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert!(way(&g, div).is_some() && way(&g, rock).is_some());
    let mut later = g.clone();
    turn_of(&mut later, 7, 0);
    assert!(!castable(&later, div), "until end of turn");
    use_way(&mut g, div);
    act(&mut g, Action::Cast(div));
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), tapped_lands(&g, 0)), (2, 3));
    assert!(!castable(&g, rock) && !castable(&g, div), "a spell: one");
}

/// Ruling: "If Planeswalker's Mischief leaves the battlefield, any cards it exiled are still under the
/// effect of the ability ... (and if they are not cast, they are returned to the owner's hand)." A copy is
/// its own card again by then.
#[test]
fn a_copy_of_planeswalkers_mischief_that_left_still_gives_the_card_back() {
    let mut g = multi(4);
    let mischief = put(&mut g, 3, "Planeswalker's Mischief");
    let copy = hand(&mut g, 0, "Mirrormade");
    cast_with(&mut g, copy, |g| {
        let pick = Action::Pick(mischief);
        if can(g, pick) {
            pick
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.def_of(copy).name, "Planeswalker's Mischief");
    let div = hand(&mut g, 2, "Divination");
    act(&mut g, Action::Activate(copy, 0));
    run(&mut g, target_player(2));
    assert_eq!(zone(&g, div), Zone::Exile);
    let vindicate = hand(&mut g, 0, "Vindicate");
    cast_with(&mut g, vindicate, pick(vec![Target::Object(copy)]));
    assert_eq!(
        (zone(&g, copy), g.def_of(copy).name.as_str()),
        (Zone::Graveyard, "Mirrormade")
    );
    assert!(castable(&g, div));
    advance(&mut g, |g| g.obj(div).zone == Zone::Hand);
    assert_eq!((g.turn, g.step), (3, Step::End));
    assert_eq!(g.players[2].hand, [div]);
}
