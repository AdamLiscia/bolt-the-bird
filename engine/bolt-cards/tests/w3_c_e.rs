//! Push 3 core, lane E: cards cast or played from a graveyard or exile. Scripts in
//! src/scripts/w3_c_e.rs, engine in bolt-core/src/game/w3c_e.rs. Helpers copied from w2_l8.rs.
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

#[test]
fn every_lane_e_card_is_supported() {
    for name in bolt_cards::scripts::W3_C_E_SCRIPTED {
        supported(name);
    }
}

/// Lane E's hooks do nothing to other cards: games of cards that pass through every hook
/// (flashback, escape, delve, unearth, cycling, land plays from graveyards, free casts,
/// exile-then-play, counterspells) go the same way with the lane's flag on and off.
#[test]
fn other_cards_play_the_same_with_the_lanes_hooks_on() {
    let pool = [
        "Faithless Looting",
        "Think Twice",
        "Treasure Cruise",
        "Dig Through Time",
        "Tranquil Thicket",
        "Muldrotha, the Gravetide",
        "Squee, the Immortal",
        "Gravecrawler",
        "Uro, Titan of Nature's Wrath",
        "Blessed Ghoul",
        "Bloodbraid Elf",
        "Light Up the Stage",
        "Counterspell",
        "Lightning Bolt",
        "Ragavan, Nimble Pilferer",
        "Grizzly Bears",
        "Behold the Multiverse",
        "Mind Stone",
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
    assert!(known.len() >= 16, "{} cards", known.len());
    for (seats, seed) in [(2, 1u64), (2, 2), (4, 3), (4, 4)] {
        let mut g = multi(seats);
        for p in 0..seats {
            for (i, &d) in known.iter().enumerate() {
                let zone = [Zone::Hand, Zone::Graveyard, Zone::Library][(i + p) % 3];
                g.add_card(p, d, zone);
            }
        }
        let mut on = g.clone();
        on.w3ce.on = true;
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
        assert!(!g.w3ce.on, "set only by the lane's own cards");
    }
}

// ----- Decision::W3cE: every question it asks -----

/// The question is asked of seat `p`, with something to answer, and only in ways the bots' encoder
/// knows (known_actions.txt): `Pick`, `Yes` and `No`.
fn asked(g: &Game, p: usize) -> Vec<Action> {
    assert!(
        matches!(g.decision, Some(Decision::W3cE { .. })),
        "{:?}",
        g.decision
    );
    assert_eq!(g.pending, Pending::Decide(p));
    let legal = g.legal_actions();
    assert!(!legal.is_empty());
    assert!(
        legal
            .iter()
            .all(|a| matches!(a, Action::Pick(_) | Action::Yes | Action::No)),
        "{legal:?}"
    );
    legal
}

fn until_asked(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::W3cE { .. })) {
        guard += 1;
        assert!(guard < 100, "never asked: {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            f(g)
        };
        act(g, a);
    }
}

#[test]
fn w3ce_asks_which_card_to_exile_as_a_cost() {
    let mut g = game2();
    let squee = graveyard(&mut g, 0, "Squee, Dubious Monarch");
    let fodder: Vec<ObjId> = (0..5).map(|_| graveyard(&mut g, 0, "Grizzly Bears")).collect();
    use_way(&mut g, squee);
    let legal = asked(&g, 0);
    assert_eq!(legal.len(), 6, "five cards, or no");
    assert!(legal.contains(&Action::No));
    let mut no = g.clone();
    act(&mut no, Action::No);
    assert_eq!(no.pending, Pending::Priority(0));
    assert!(fodder.iter().all(|&c| zone(&no, c) == Zone::Graveyard));
    for &c in &fodder[1..] {
        assert!(asked(&g, 0).contains(&Action::Pick(c)));
        act(&mut g, Action::Pick(c));
    }
    act(&mut g, Action::Cast(squee));
    assert_eq!(zone(&g, fodder[0]), Zone::Graveyard);
    assert!(fodder[1..].iter().all(|&c| zone(&g, c) == Zone::Exile));
}

#[test]
fn w3ce_asks_which_creature_card_to_exile_as_a_cost() {
    let mut g = game2();
    let brute = graveyard(&mut g, 0, "Helbrute");
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Highborn Vampire");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    use_way(&mut g, brute);
    let legal = asked(&g, 0);
    assert_eq!(legal.len(), 3);
    assert!(!legal.contains(&Action::Pick(bolt)));
    act(&mut g, Action::Pick(b));
    act(&mut g, Action::Cast(brute));
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Graveyard, Zone::Exile));
}

#[test]
fn w3ce_asks_which_card_to_discard_as_a_cost() {
    let mut g = game2();
    let spell = graveyard(&mut g, 0, "Chemister's Insight");
    let a = hand(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Highborn Vampire");
    use_way(&mut g, spell);
    assert_eq!(asked(&g, 0).len(), 3);
    act(&mut g, Action::Pick(b));
    act(&mut g, Action::Cast(spell));
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Hand, Zone::Graveyard));
}

#[test]
fn w3ce_asks_which_card_looked_at_to_exile() {
    let mut g = multi(4);
    let bolt = library(&mut g, 2, "Lightning Bolt");
    let bears = library(&mut g, 2, "Grizzly Bears");
    let spell = hand(&mut g, 0, "Siphon Insight");
    act(&mut g, Action::Cast(spell));
    until_asked(&mut g, target_player(2));
    let legal = asked(&g, 0);
    assert_eq!(legal.len(), 2);
    assert!(legal.contains(&Action::Pick(bolt)) && legal.contains(&Action::Pick(bears)));
    act(&mut g, Action::Pick(bolt));
    assert_eq!((zone(&g, bolt), zone(&g, bears)), (Zone::Exile, Zone::Library));
}

#[test]
fn w3ce_asks_whether_to_exile_the_card_looked_at() {
    let mut g = game2();
    let urianger = put(&mut g, 0, "Urianger Augurelt");
    let giant = library(&mut g, 0, "Highborn Vampire");
    act(&mut g, Action::Activate(urianger, 0));
    until_asked(&mut g, first);
    let legal = asked(&g, 0);
    assert_eq!(legal.len(), 2);
    let mut no = g.clone();
    act(&mut no, Action::No);
    assert_eq!(zone(&no, giant), Zone::Library);
    act(&mut g, Action::Yes);
    assert_eq!(zone(&g, giant), Zone::Exile);
}

// ----- Permissions for exiled cards -----

#[test]
fn lidless_gaze_lasts_until_the_end_of_your_next_turn_at_two_and_four_seats() {
    for n in [2, 4] {
        let mut g = multi(n);
        let tops: Vec<ObjId> = (0..n).map(|q| library(&mut g, q, "Grizzly Bears")).collect();
        let gaze = hand(&mut g, 0, "Lidless Gaze");
        act(&mut g, Action::Cast(gaze));
        settle(&mut g);
        for &c in &tops {
            assert_eq!(zone(&g, c), Zone::Exile);
            assert!(can(&g, Action::Cast(c)), "{n} seats: seat 0 may cast each");
        }
        for (q, &top) in tops.iter().enumerate().skip(1) {
            next_turn(&mut g);
            assert_eq!(g.active, q);
            assert!(!castable(&g, top), "not its owner's to cast");
            assert_eq!(g.obj(tops[0]).playable.map(|p| p.0), Some(0));
        }
        next_turn(&mut g);
        assert_eq!(g.active, 0);
        let last = tops[n - 1];
        act(&mut g, Action::Cast(last));
        settle(&mut g);
        assert_eq!(g.obj(last).controller, 0, "{n} seats: your next turn");
        next_turn(&mut g);
        assert_eq!(g.obj(tops[0]).playable, None, "{n} seats: over");
        for _ in 1..n {
            next_turn(&mut g);
        }
        assert_eq!(g.active, 0);
        assert!(!castable(&g, tops[0]));
    }
}

#[test]
fn lidless_gaze_plays_a_land_with_mana_of_any_type_for_spells() {
    let mut g = game_with(2, 0);
    for _ in 0..4 {
        put(&mut g, 0, "Badlands");
    }
    let land = library(&mut g, 0, "Forest");
    let bears = library(&mut g, 1, "Grizzly Bears");
    let gaze = hand(&mut g, 0, "Lidless Gaze");
    act(&mut g, Action::Cast(gaze));
    settle(&mut g);
    assert!(can(&g, Action::PlayLand(land)));
    assert!(!castable(&g, bears), "no mana left");
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Cast(bears)); // {1}{G} with black and red mana
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
}

#[test]
fn stolen_strategy_exiles_from_each_opponent_for_this_turn_only() {
    let mut g = multi(4);
    put(&mut g, 0, "Stolen Strategy");
    turn_of(&mut g, 6, 3); // past the other players' draws
    let mine = library(&mut g, 0, "Grizzly Bears");
    let tops: Vec<ObjId> = (1..4)
        .map(|q| library(&mut g, q, if q == 1 { "Forest" } else { "Grizzly Bears" }))
        .collect();
    turn_of(&mut g, 7, 0);
    assert_ne!(zone(&g, mine), Zone::Exile, "drawn");
    assert!(tops.iter().all(|&c| zone(&g, c) == Zone::Exile));
    assert!(!castable(&g, tops[0]), "a land isn't cast");
    assert!(can(&g, Action::Cast(tops[1])) && can(&g, Action::Cast(tops[2])));
    next_turn(&mut g);
    assert_eq!(g.obj(tops[2]).playable, None);
}

#[test]
fn savvy_trader_plays_the_exiled_card_for_less_while_it_stays_exiled() {
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let trader = hand(&mut g, 0, "Savvy Trader");
    act(&mut g, Action::Cast(trader));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&bolt), "a permanent card");
        pick(vec![Target::Object(bears)])(g)
    });
    assert_eq!(zone(&g, bears), Zone::Exile);
    for _ in 0..4 {
        next_turn(&mut g);
    }
    assert_eq!(g.active, 0);
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 0), 1, "{{1}}{{G}} for {{1}} less");
}

#[test]
fn bruse_tarl_makes_an_ox_from_a_land_or_lets_you_cast_the_card() {
    let mut g = game2();
    library(&mut g, 0, "Forest");
    let tarl = hand(&mut g, 0, "Bruse Tarl, Roving Rancher");
    act(&mut g, Action::Cast(tarl));
    settle(&mut g);
    let ox = tokens(&g, 0, "Ox")[0];
    assert!(g.keywords(ox).has(Keywords::DOUBLE_STRIKE));
    assert!(!g.keywords(tarl).has(Keywords::DOUBLE_STRIKE));
    turn_of(&mut g, 5, 0);
    let bears = library(&mut g, 0, "Grizzly Bears");
    attack(&mut g, tarl, 1);
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Ox").len(), 1);
    advance(&mut g, |g| g.step == Step::Main2);
    assert!(can(&g, Action::Cast(bears)));
    next_turn(&mut g);
    next_turn(&mut g);
    assert!(can(&g, Action::Cast(bears)), "your next turn");
}

#[test]
fn heartless_conscription_takes_every_creature_at_four_seats() {
    let mut g = game_with(4, 6);
    let bears: Vec<ObjId> = (0..4).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
    let spell = hand(&mut g, 0, "Heartless Conscription");
    act(&mut g, Action::Cast(spell));
    settle(&mut g);
    assert_eq!(zone(&g, spell), Zone::Exile);
    for &b in &bears {
        assert_eq!(zone(&g, b), Zone::Exile);
        assert!(can(&g, Action::Cast(b)));
    }
    assert!(!castable(&g, spell));
    act(&mut g, Action::Cast(bears[2]));
    settle(&mut g);
    assert_eq!(g.obj(bears[2]).controller, 0);
}

#[test]
fn gonti_exiles_one_of_the_chosen_opponents_top_four_face_down() {
    let mut g = multi(4);
    let cards: Vec<ObjId> = ["Grizzly Bears", "Lightning Bolt", "Forest", "Highborn Vampire"]
        .iter()
        .map(|n| library(&mut g, 2, n))
        .collect();
    let size = g.players[2].library.len();
    let gonti = hand(&mut g, 0, "Gonti, Lord of Luxury");
    act(&mut g, Action::Cast(gonti));
    until_asked(&mut g, target_player(2));
    assert_eq!(asked(&g, 0).len(), 4);
    act(&mut g, Action::Pick(cards[3]));
    settle(&mut g);
    assert_eq!(zone(&g, cards[3]), Zone::Exile);
    assert_eq!(g.players[2].library.len(), size - 1);
    assert!(
        g.players[2].library[..3].iter().all(|c| cards.contains(c)),
        "the rest at the bottom"
    );
    // Hidden from everyone but Gonti's controller.
    for q in 1..4 {
        assert!(g.hidden_face_down(q).iter().any(|e| e.0 == cards[3]));
    }
    assert!(!g.hidden_face_down(0).iter().any(|e| e.0 == cards[3]));
    turn_of(&mut g, 7, 0);
    assert!(can(&g, Action::Cast(cards[3])));
}

#[test]
fn siphon_insight_may_play_a_land_too() {
    let mut g = multi(4);
    let bolt = library(&mut g, 2, "Lightning Bolt");
    let land = library(&mut g, 2, "Forest");
    let spell = hand(&mut g, 0, "Siphon Insight");
    act(&mut g, Action::Cast(spell));
    until_asked(&mut g, target_player(2));
    act(&mut g, Action::Pick(land));
    settle(&mut g);
    assert_eq!(g.players[2].library[0], bolt, "the other on the bottom");
    act(&mut g, Action::PlayLand(land));
    assert_eq!(zone(&g, land), Zone::Battlefield);
    assert_eq!(g.obj(land).controller, 0);
    assert!(can(&g, Action::CastFlashback(spell)));
}

#[test]
fn klaw_takes_the_damaged_players_top_card() {
    let mut g = multi(4);
    let klaw = put(&mut g, 0, "Klaw, Master of Sound");
    let tops: Vec<ObjId> = (0..4).map(|q| library(&mut g, q, "Grizzly Bears")).collect();
    attack(&mut g, klaw, 2);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    for q in [0, 1, 3] {
        assert_eq!(zone(&g, tops[q]), Zone::Library);
    }
    assert_eq!(zone(&g, tops[2]), Zone::Exile);
    assert!(!g.keywords(klaw).has(Keywords::INDESTRUCTIBLE));
    act(&mut g, Action::Cast(tops[2]));
    settle(&mut g);
    assert!(g.keywords(klaw).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn narset_casts_the_noncreature_spells_free_this_turn() {
    let mut g = game_with(2, 0);
    let narset = put(&mut g, 0, "Narset, Enlightened Master");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let bolt = library(&mut g, 0, "Lightning Bolt");
    let land = library(&mut g, 0, "Forest");
    let blaze = library(&mut g, 0, "Death Grasp");
    attack(&mut g, narset, 1);
    settle(&mut g);
    assert!(!castable(&g, bears) && !castable(&g, land));
    for _ in 0..4 {
        put(&mut g, 0, "Mountain");
    }
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    let xs: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(*a, Action::CastX(c, _) if c == blaze))
        .collect();
    assert_eq!(xs, vec![Action::CastX(blaze, 0)], "X is 0");
    let before = g.players[1].life;
    act(&mut g, Action::Cast(bolt));
    run(&mut g, target_player(1));
    assert_eq!(g.players[1].life, before - 3);
    assert_eq!(tapped_lands(&g, 0), 0);
    next_turn(&mut g);
    assert_eq!(g.obj(blaze).playable, None);
}

#[test]
fn magus_of_the_mind_counts_every_players_spells() {
    let mut g = multi(4);
    let magus = put(&mut g, 0, "Magus of the Mind");
    let theirs = hand(&mut g, 2, "Lightning Bolt");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(theirs));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    let size = g.players[0].library.len();
    act(&mut g, Action::Activate(magus, 0));
    settle(&mut g);
    assert_eq!(zone(&g, magus), Zone::Graveyard);
    assert_eq!(size - g.players[0].library.len(), 3, "one plus two spells");
    assert!(g.exile.clone().iter().any(|&c| can(&g, Action::PlayLand(c))));
}

#[test]
fn thranduils_decree_steals_a_permanent_spell_but_not_an_instant() {
    let mut g = multi(4);
    turn_of(&mut g, 5, 2);
    let giant = hand(&mut g, 2, "Highborn Vampire");
    let decree = hand(&mut g, 0, "Thranduil's Decree");
    act(&mut g, Action::Cast(giant));
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(decree));
    act(&mut g, Action::Target(Target::Object(giant)));
    settle(&mut g);
    assert_eq!(zone(&g, giant), Zone::Exile);
    turn_of(&mut g, 7, 0);
    act(&mut g, Action::Cast(giant));
    settle(&mut g);
    assert_eq!(g.obj(giant).controller, 0);
    assert_eq!(tapped_lands(&g, 0), 0, "without paying its mana cost");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let decree = hand(&mut g, 0, "Thranduil's Decree");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::Cast(decree));
    act(&mut g, Action::Target(Target::Object(bolt)));
    settle(&mut g);
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
}

#[test]
fn chiss_goria_casts_one_artifact_with_affinity() {
    let mut g = game_with(2, 0);
    let dragon = put(&mut g, 0, "Chiss-Goria, Forge Tyrant");
    for _ in 0..2 {
        put(&mut g, 0, "Ornithopter");
    }
    let a = library(&mut g, 0, "Mind Stone");
    let b = library(&mut g, 0, "Mind Stone");
    let bolt = library(&mut g, 0, "Lightning Bolt");
    attack(&mut g, dragon, 1);
    settle(&mut g);
    advance(&mut g, |g| g.step == Step::Main2);
    assert!(!castable(&g, bolt));
    assert!(
        can(&g, Action::Cast(a)) && can(&g, Action::Cast(b)),
        "{{2}} less two artifacts"
    );
    act(&mut g, Action::Cast(a));
    settle(&mut g);
    assert_eq!(zone(&g, a), Zone::Battlefield);
    assert!(!castable(&g, b), "only one");
}

#[test]
fn rooting_moloch_plays_the_cycling_card_through_your_next_turn_at_four_seats() {
    let mut g = multi(4);
    let land = graveyard(&mut g, 0, "Tranquil Thicket");
    graveyard(&mut g, 0, "Grizzly Bears");
    let moloch = hand(&mut g, 0, "Rooting Moloch");
    act(&mut g, Action::Cast(moloch));
    run(&mut g, |g| {
        assert_eq!(object_targets(g), vec![land]);
        first(g)
    });
    assert_eq!(zone(&g, land), Zone::Exile);
    for _ in 0..4 {
        next_turn(&mut g);
    }
    assert_eq!(g.active, 0);
    assert!(can(&g, Action::PlayLand(land)));
    next_turn(&mut g);
    assert_eq!(g.obj(land).playable, None);
}

// ----- Ways to cast from a graveyard -----

#[test]
fn titania_plays_forests_from_your_graveyard_only() {
    let mut g = multi(4);
    let titania = put(&mut g, 0, "Titania, Nature's Force");
    let forest = graveyard(&mut g, 0, "Forest");
    let plains = graveyard(&mut g, 0, "Plains");
    let theirs = graveyard(&mut g, 2, "Forest");
    assert!(can(&g, Action::PlayLand(forest)));
    assert!(!castable(&g, plains) && !castable(&g, theirs));
    act(&mut g, Action::PlayLand(forest));
    settle(&mut g);
    assert_eq!(zone(&g, forest), Zone::Battlefield);
    let token = tokens(&g, 0, "Elemental")[0];
    assert_eq!((g.power(token), g.toughness(token)), (5, 3));
    let second = graveyard(&mut g, 0, "Forest");
    assert!(!castable(&g, second), "one land a turn");
    let size = g.players[0].library.len();
    murder(&mut g, token);
    assert_eq!(size - g.players[0].library.len(), 3);
    assert_eq!(zone(&g, titania), Zone::Battlefield);
}

#[test]
fn a_land_played_with_a_way_leaves_muldrothas_permission() {
    let mut g = game2();
    put(&mut g, 0, "Titania, Nature's Force");
    put(&mut g, 0, "Muldrotha, the Gravetide");
    put(&mut g, 0, "Exploration");
    let forest = graveyard(&mut g, 0, "Forest");
    let plains = graveyard(&mut g, 0, "Plains");
    act(&mut g, Action::PlayLand(forest));
    settle(&mut g);
    act(&mut g, Action::PlayLand(plains)); // Muldrotha's
    settle(&mut g);
    assert_eq!(zone(&g, plains), Zone::Battlefield);
}

#[test]
fn squee_costs_four_mana_and_four_cards_the_player_picks() {
    let mut g = game_with(2, 1);
    let squee = graveyard(&mut g, 0, "Squee, Dubious Monarch");
    let three: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 0, "Grizzly Bears")).collect();
    assert!(way(&g, squee).is_none(), "three other cards");
    let keep = graveyard(&mut g, 0, "Lightning Bolt");
    let last = graveyard(&mut g, 0, "Highborn Vampire");
    use_way(&mut g, squee);
    assert!(!can(&g, Action::Pick(squee)));
    for &c in &three {
        act(&mut g, Action::Pick(c));
    }
    assert_eq!(zone(&g, three[0]), Zone::Graveyard, "paid as it's cast");
    act(&mut g, Action::Pick(last));
    assert_eq!(g.legal_actions(), vec![Action::Cast(squee)]);
    act(&mut g, Action::Cast(squee));
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(three.iter().chain([&last]).all(|&c| zone(&g, c) == Zone::Exile));
    assert_eq!(zone(&g, keep), Zone::Graveyard);
    assert_eq!(tapped_lands(&g, 0), 4, "{{3}}{{R}}");
    settle(&mut g);
    assert_eq!(zone(&g, squee), Zone::Battlefield);
    attack(&mut g, squee, 1);
    settle(&mut g);
    assert!(g.obj(tokens(&g, 0, "Goblin")[0]).tapped);
}

#[test]
fn demonic_embrace_costs_three_life_and_a_card_from_the_graveyard() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let embrace = graveyard(&mut g, 0, "Demonic Embrace");
    assert!(way(&g, embrace).is_none(), "no card to discard");
    let a = hand(&mut g, 0, "Forest");
    let b = hand(&mut g, 0, "Highborn Vampire");
    let life = g.players[0].life;
    use_way(&mut g, embrace);
    act(&mut g, Action::Pick(b));
    act(&mut g, Action::Cast(embrace));
    act(&mut g, Action::Target(Target::Object(bears)));
    assert_eq!(g.players[0].life, life - 3);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Hand, Zone::Graveyard));
    settle(&mut g);
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 3));
    assert!(g.has_subtype(bears, "Demon") && g.has_subtype(bears, "Bear"));
    // From hand it's an ordinary cast.
    let other = hand(&mut g, 0, "Demonic Embrace");
    act(&mut g, Action::Cast(other));
    act(&mut g, Action::Target(Target::Object(bears)));
    assert_eq!(g.players[0].life, life - 3);
}

#[test]
fn helbrute_exiles_another_creature_card() {
    let mut g = game2();
    let brute = graveyard(&mut g, 0, "Helbrute");
    graveyard(&mut g, 0, "Lightning Bolt");
    assert!(way(&g, brute).is_none());
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    use_way(&mut g, brute); // the only creature card: nothing to choose
    act(&mut g, Action::Cast(brute));
    settle(&mut g);
    assert_eq!(zone(&g, brute), Zone::Battlefield);
    assert_eq!(zone(&g, bears), Zone::Exile);
}

#[test]
fn haakon_is_cast_only_from_the_graveyard_and_opens_it_for_knights() {
    let mut g = game2();
    let held = hand(&mut g, 0, "Haakon, Stromgald Scourge");
    let haakon = graveyard(&mut g, 0, "Haakon, Stromgald Scourge");
    let knight = graveyard(&mut g, 0, "Leonin Skyhunter");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    assert!(!castable(&g, held));
    assert!(!castable(&g, knight));
    act(&mut g, Action::Cast(haakon));
    settle(&mut g);
    assert!(can(&g, Action::Cast(knight)));
    assert!(!castable(&g, bears) && !castable(&g, held));
    let life = g.players[0].life;
    murder(&mut g, haakon);
    assert_eq!(g.players[0].life, life - 2);
    assert!(!castable(&g, knight));
}

#[test]
fn marang_river_prowler_needs_a_black_or_green_permanent() {
    let mut g = game2();
    let prowler = graveyard(&mut g, 0, "Marang River Prowler");
    put(&mut g, 1, "Grizzly Bears");
    assert!(!castable(&g, prowler));
    put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(prowler));
    settle(&mut g);
    assert_eq!(zone(&g, prowler), Zone::Battlefield);
    assert!(g.keywords(prowler).has(Keywords::UNBLOCKABLE));
}

#[test]
fn the_indomitable_needs_three_tapped_pirates_or_vehicles() {
    let mut g = multi(4);
    let ship = graveyard(&mut g, 0, "The Indomitable");
    let crew: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Smuggler's Copter")).collect();
    for &c in &crew[..2] {
        g.objects[c.0 as usize].tapped = true;
    }
    assert!(!castable(&g, ship));
    g.objects[crew[2].0 as usize].tapped = true;
    act(&mut g, Action::Cast(ship));
    settle(&mut g);
    assert_eq!(zone(&g, ship), Zone::Battlefield);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let before = hand_len(&g, 0);
    attack(&mut g, bears, 2);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(hand_len(&g, 0), before + 1);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn chemisters_insight_jump_starts_once() {
    let mut g = game2();
    let spell = graveyard(&mut g, 0, "Chemister's Insight");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    use_way(&mut g, spell);
    act(&mut g, Action::Cast(spell));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), 2);
    assert_eq!(zone(&g, spell), Zone::Exile);
}

#[test]
fn lier_gives_flashback_and_stops_counterspells() {
    let mut g = game2();
    put(&mut g, 0, "Lier, Disciple of the Drowned");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    assert!(!castable(&g, bears));
    use_way(&mut g, bolt);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    let counter = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(counter));
    act(&mut g, Action::Target(Target::Object(bolt)));
    let life = g.players[1].life;
    settle(&mut g);
    assert_eq!(g.players[1].life, life - 3, "it can't be countered");
    assert_eq!(zone(&g, bolt), Zone::Exile);
    assert_eq!(zone(&g, counter), Zone::Graveyard);
}

#[test]
fn liliana_drains_each_opponent_and_opens_the_graveyard_for_zombies() {
    let mut g = multi(4);
    let lili = put(&mut g, 0, "Liliana, Untouched by Death");
    g.objects[lili.0 as usize].loyalty = 4;
    let zombie = library(&mut g, 0, "Diregraf Ghoul");
    act(&mut g, Action::Loyalty(lili, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![42, 38, 38, 38]);
    assert_eq!(zone(&g, zombie), Zone::Graveyard);
    turn_of(&mut g, 7, 0);
    assert!(!castable(&g, zombie));
    act(&mut g, Action::Loyalty(lili, 2));
    settle(&mut g);
    act(&mut g, Action::Cast(zombie));
    settle(&mut g);
    assert_eq!(zone(&g, zombie), Zone::Battlefield);
    let giant = put(&mut g, 2, "Highborn Vampire");
    let other = graveyard(&mut g, 0, "Diregraf Ghoul");
    assert!(castable(&g, other));
    next_turn(&mut g);
    turn_of(&mut g, 11, 0);
    assert!(!castable(&g, other), "that turn only");
    act(&mut g, Action::Loyalty(lili, 1));
    act(&mut g, Action::Target(Target::Object(giant)));
    settle(&mut g);
    assert_eq!((g.power(giant), g.toughness(giant)), (3, 2));
}

#[test]
fn the_eighth_doctor_plays_one_historic_card_a_turn_and_exiles_it_later() {
    let mut g = game2();
    put(&mut g, 0, "The Eighth Doctor");
    let stone = graveyard(&mut g, 0, "Mind Stone");
    let stone2 = graveyard(&mut g, 0, "Mind Stone");
    let land = graveyard(&mut g, 0, "Darksteel Citadel");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    assert!(way(&g, land).is_some() && way(&g, stone).is_some() && !castable(&g, bears));
    let mut g2 = g.clone();
    use_way(&mut g, stone);
    act(&mut g, Action::Cast(stone));
    settle(&mut g);
    assert_eq!(zone(&g, stone), Zone::Battlefield);
    assert!(
        way(&g, stone2).is_none() && way(&g, land).is_none(),
        "once each turn"
    );
    let shatter = hand(&mut g, 0, "Naturalize");
    act(&mut g, Action::Cast(shatter));
    run(&mut g, pick(vec![Target::Object(stone)]));
    assert_eq!(zone(&g, stone), Zone::Exile);
    // The land instead.
    use_way(&mut g2, land);
    assert_eq!(zone(&g2, land), Zone::Battlefield);
    assert!(way(&g2, stone).is_none());
    turn_of(&mut g2, 4, 1);
    act(&mut g2, Action::PassPriority);
    assert!(way(&g2, stone).is_none(), "not on another's turn");
    turn_of(&mut g2, 5, 0);
    assert!(way(&g2, stone).is_some());
}

#[test]
fn desdemona_gives_escape_until_end_of_turn() {
    let mut g = game2();
    let desdemona = put(&mut g, 0, "Desdemona, Freedom's Edge");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let giant = graveyard(&mut g, 0, "Highborn Vampire");
    let fodder = graveyard(&mut g, 0, "Lightning Bolt");
    attack(&mut g, desdemona, 1);
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&giant), "mana value 4");
        pick(vec![Target::Object(bears)])(g)
    });
    assert!(way(&g, bears).is_none(), "sorcery timing");
    advance(&mut g, |g| g.step == Step::Main2);
    let mut late = g.clone();
    next_turn(&mut late);
    turn_of(&mut late, 5, 0);
    assert!(way(&late, bears).is_none());
    use_way(&mut g, bears);
    act(&mut g, Action::Cast(bears));
    assert_eq!((zone(&g, giant), zone(&g, fodder)), (Zone::Exile, Zone::Exile));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
}

// ----- Triggers and riders -----

#[test]
fn secrets_of_the_dead_draws_for_a_flashback_cast() {
    let mut g = game2();
    put(&mut g, 0, "Secrets of the Dead");
    let spell = graveyard(&mut g, 0, "Think Twice");
    let held = hand(&mut g, 0, "Think Twice");
    act(&mut g, Action::Cast(held));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), 1, "from hand: no trigger");
    act(&mut g, Action::CastFlashback(spell));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), 3);
}

#[test]
fn plunder_the_trollshaws_draws_more_from_the_graveyard() {
    let mut g = game2();
    let spell = hand(&mut g, 0, "Plunder the Trollshaws");
    act(&mut g, Action::Cast(spell));
    settle(&mut g);
    let first = hand_len(&g, 0);
    act(&mut g, Action::CastFlashback(spell));
    settle(&mut g);
    assert!(hand_len(&g, 0) - first > first);
    assert_eq!(zone(&g, spell), Zone::Exile);
}

#[test]
fn increasing_devotion_makes_ten_from_the_graveyard() {
    let mut g = game_with(2, 9);
    let spell = hand(&mut g, 0, "Increasing Devotion");
    act(&mut g, Action::Cast(spell));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Human").len(), 5);
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::CastFlashback(spell));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Human").len(), 15);
}

// ----- Granted graveyard abilities -----

fn graveyard_ability(g: &Game, c: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(x, _) if x == c))
}

#[test]
fn solemn_doomguide_unearths_party_creatures() {
    let mut g = game2();
    let guide = put(&mut g, 0, "Solemn Doomguide");
    let wizard = graveyard(&mut g, 0, "Azure Mage");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    assert!(graveyard_ability(&g, bears).is_none());
    let a = graveyard_ability(&g, wizard).expect("unearth");
    act(&mut g, a);
    // The ability is on the stack: it resolves even if the source of the grant is gone.
    murder(&mut g, guide);
    assert_eq!(zone(&g, wizard), Zone::Battlefield);
    assert!(g.keywords(wizard).has(Keywords::HASTE));
    next_turn(&mut g);
    assert_eq!(zone(&g, wizard), Zone::Exile);
}

#[test]
fn young_deathclaws_scavenge_for_the_cards_power() {
    let mut g = game2();
    let claws = put(&mut g, 0, "Young Deathclaws");
    let giant = graveyard(&mut g, 0, "Highborn Vampire");
    let theirs = graveyard(&mut g, 1, "Highborn Vampire");
    assert!(graveyard_ability(&g, theirs).is_none());
    let a = graveyard_ability(&g, giant).expect("scavenge");
    act(&mut g, a);
    act(&mut g, Action::Target(Target::Object(claws)));
    assert_eq!(zone(&g, giant), Zone::Exile, "exiled as a cost");
    settle(&mut g);
    assert_eq!(g.obj(claws).counters, 4);
    assert_eq!(tapped_lands(&g, 0), 4);
}

// ----- Casts during a resolution -----

#[test]
fn torrential_gearhulk_casts_an_instant_free_and_exiles_it() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let sorcery = graveyard(&mut g, 0, "Divination");
    let hulk = hand(&mut g, 0, "Torrential Gearhulk");
    act(&mut g, Action::Cast(hulk));
    to_window(&mut g, vec![Target::Object(bolt)]);
    assert!(can(&g, Action::PassPriority), "you may");
    assert!(!castable(&g, sorcery));
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    assert_eq!(g.players[1].life, 37);
    assert_eq!(zone(&g, bolt), Zone::Exile);
}

#[test]
fn spectral_arcanist_looks_in_every_graveyard_up_to_its_spirits() {
    let mut g = multi(4);
    let bolt = graveyard(&mut g, 2, "Lightning Bolt");
    let divination = graveyard(&mut g, 3, "Divination");
    let arcanist = hand(&mut g, 0, "Spectral Arcanist");
    act(&mut g, Action::Cast(arcanist));
    to_window(&mut g, vec![]);
    assert!(!castable(&g, divination), "mana value 3, one Spirit");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    assert_eq!(zone(&g, bolt), Zone::Exile);
}

#[test]
fn counterpoint_casts_up_to_the_countered_spells_mana_value() {
    let mut g = game2();
    turn_of(&mut g, 4, 1);
    let giant = hand(&mut g, 1, "Highborn Vampire");
    let mine = graveyard(&mut g, 0, "Highborn Vampire");
    let big = graveyard(&mut g, 0, "Brilliant Plan");
    let stone = graveyard(&mut g, 0, "Mind Stone");
    let spell = hand(&mut g, 0, "Counterpoint");
    act(&mut g, Action::Cast(giant));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(spell));
    act(&mut g, Action::Target(Target::Object(giant)));
    to_window(&mut g, vec![]);
    assert_eq!(zone(&g, giant), Zone::Graveyard);
    assert!(!castable(&g, big) && !castable(&g, stone));
    act(&mut g, Action::Cast(mine)); // on the opponent's turn
    settle(&mut g);
    assert_eq!(zone(&g, mine), Zone::Battlefield);
}

#[test]
fn villainous_wealth_casts_any_number_from_the_chosen_opponent() {
    let mut g = multi(4);
    let bears = library(&mut g, 2, "Grizzly Bears");
    let bolt = library(&mut g, 2, "Lightning Bolt");
    let giant = library(&mut g, 2, "Highborn Vampire");
    let other = library(&mut g, 1, "Grizzly Bears");
    let spell = hand(&mut g, 0, "Villainous Wealth");
    act(&mut g, Action::CastX(spell, 3));
    act(&mut g, Action::Target(Target::Player(2)));
    to_window(&mut g, vec![]);
    assert_eq!(zone(&g, other), Zone::Library);
    assert!(!castable(&g, giant), "mana value 4");
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(3)));
    settle(&mut g);
    assert_eq!(g.obj(bears).controller, 0);
    assert_eq!(life(&g), vec![40, 40, 40, 37]);
    assert_eq!(zone(&g, giant), Zone::Exile);
    assert!(!castable(&g, giant));
}

#[test]
fn herald_of_amity_casts_an_aura_and_bottoms_the_rest() {
    let mut g = game2();
    let aura = library(&mut g, 0, "Demonic Embrace");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let size = g.players[0].library.len();
    let giant = put(&mut g, 1, "Highborn Vampire");
    let herald = hand(&mut g, 0, "Herald of Amity");
    act(&mut g, Action::Cast(herald));
    to_window(&mut g, vec![]);
    assert!(!castable(&g, bears));
    act(&mut g, Action::Cast(aura));
    if can(&g, Action::Target(Target::Object(giant))) {
        act(&mut g, Action::Target(Target::Object(giant)));
    }
    settle(&mut g);
    assert_eq!(zone(&g, aura), Zone::Battlefield);
    assert_eq!(g.obj(aura).attached_to.map(|a| a.0), Some(giant));
    assert_eq!(g.players[0].library.len(), size - 1);
    assert!(g.players[0].library[..7].contains(&bears));
    turn_of(&mut g, 5, 0);
    let before = g.power(herald);
    attack(&mut g, herald, 1);
    settle(&mut g);
    assert!(g.power(herald) > before);
}

#[test]
fn jeleva_exiles_from_each_player_and_casts_free() {
    let mut g = multi(4);
    let bolt = library(&mut g, 2, "Lightning Bolt");
    let bears = library(&mut g, 3, "Grizzly Bears");
    let sizes: Vec<usize> = (0..4).map(|q| g.players[q].library.len()).collect();
    let jeleva = hand(&mut g, 0, "Jeleva, Nephalia's Scourge");
    act(&mut g, Action::Cast(jeleva));
    settle(&mut g);
    for (q, &size) in sizes.iter().enumerate() {
        assert_eq!(size - g.players[q].library.len(), 4);
    }
    assert!(!castable(&g, bolt));
    turn_of(&mut g, 7, 0);
    attack(&mut g, jeleva, 2);
    to_window(&mut g, vec![]);
    assert!(!castable(&g, bears));
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(3)));
    settle(&mut g);
    assert_eq!(g.players[3].life, 37);
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
}

#[test]
fn helmut_zemo_pays_for_the_spell_and_grows() {
    let mut g = game2();
    let zemo = put(&mut g, 0, "Helmut Zemo, Mastermind");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let divination = graveyard(&mut g, 0, "Divination");
    let power = g.power(zemo);
    attack(&mut g, zemo, 1);
    assert_eq!(object_targets(&g).contains(&divination), power >= 3);
    to_window(&mut g, vec![Target::Object(bolt)]);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    assert_eq!(tapped_lands(&g, 0), 1);
    settle(&mut g);
    assert_eq!(g.obj(zemo).counters, 1);
    assert_eq!(zone(&g, bolt), Zone::Exile);
}

#[test]
fn kaylas_music_box_plays_what_it_exiled_when_asked() {
    let mut g = game2();
    let music = put(&mut g, 0, "Kayla's Music Box");
    let bears = library(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(music, 0));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Exile);
    assert!(g.hidden_face_down(1).iter().any(|e| e.0 == bears));
    turn_of(&mut g, 5, 0);
    assert!(!castable(&g, bears));
    act(&mut g, Action::Activate(music, 1));
    settle(&mut g);
    assert!(can(&g, Action::Cast(bears)));
    next_turn(&mut g);
    assert_eq!(g.obj(bears).playable, None);
}

#[test]
fn urianger_may_exile_then_plays_for_two_less() {
    let mut g = game2();
    let urianger = put(&mut g, 0, "Urianger Augurelt");
    let giant = library(&mut g, 0, "Highborn Vampire");
    act(&mut g, Action::Activate(urianger, 0));
    run(&mut g, yes_or_first);
    assert_eq!(zone(&g, giant), Zone::Exile);
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Activate(urianger, 1));
    settle(&mut g);
    let before = g.players[0].life;
    act(&mut g, Action::Cast(giant));
    settle(&mut g);
    assert_eq!(g.players[0].life, before + 2);
    assert_eq!(tapped_lands(&g, 0), 2);
}

#[test]
fn hedonists_trove_plays_lands_and_one_spell_each_turn() {
    let mut g = multi(4);
    let cards: Vec<ObjId> = ["Forest", "Lightning Bolt", "Lightning Bolt"]
        .iter()
        .map(|n| graveyard(&mut g, 2, n))
        .collect();
    let other = graveyard(&mut g, 1, "Grizzly Bears");
    let trove = hand(&mut g, 0, "Hedonist's Trove");
    act(&mut g, Action::Cast(trove));
    run(&mut g, target_player(2));
    assert!(cards.iter().all(|&c| zone(&g, c) == Zone::Exile));
    assert_eq!(zone(&g, other), Zone::Graveyard);
    act(&mut g, Action::PlayLand(cards[0]));
    assert_eq!(g.obj(cards[0]).controller, 0);
    turn_of(&mut g, 7, 0);
    use_way(&mut g, cards[1]);
    act(&mut g, Action::Cast(cards[1]));
    act(&mut g, Action::Target(Target::Player(3)));
    settle(&mut g);
    assert_eq!(g.players[3].life, 37);
    assert_eq!(zone(&g, cards[1]), Zone::Graveyard);
    assert!(!castable(&g, cards[2]), "one spell each turn");
    turn_of(&mut g, 11, 0);
    assert!(way(&g, cards[2]).is_some());
}

// ----- Second batch -----

#[test]
fn abandoned_sarcophagus_casts_cycling_cards_and_exiles_the_uncycled() {
    let mut g = game2();
    put(&mut g, 0, "Abandoned Sarcophagus");
    let moloch = graveyard(&mut g, 0, "Rooting Moloch");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let land = graveyard(&mut g, 0, "Tranquil Thicket");
    assert!(can(&g, Action::Cast(moloch)));
    assert!(!castable(&g, bears) && !castable(&g, land), "spells only");
    act(&mut g, Action::Cast(moloch));
    run(&mut g, first);
    murder(&mut g, moloch);
    assert_eq!(zone(&g, moloch), Zone::Exile, "it wasn't cycled");
    // Cycled: it goes to the graveyard.
    let cycled = hand(&mut g, 0, "Rooting Moloch");
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(x, _) if x == cycled))
        .expect("cycling");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(zone(&g, cycled), Zone::Graveyard);
    // Another player's cards aren't affected.
    let theirs = put(&mut g, 1, "Rooting Moloch");
    murder(&mut g, theirs);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
}

#[test]
fn thalias_geistcaller_makes_spirits_and_sacrifices_them() {
    let mut g = game2();
    let caller = put(&mut g, 0, "Thalia's Geistcaller");
    let spell = graveyard(&mut g, 0, "Think Twice");
    let held = hand(&mut g, 0, "Think Twice");
    act(&mut g, Action::Cast(held));
    settle(&mut g);
    assert!(tokens(&g, 0, "Spirit").is_empty());
    act(&mut g, Action::CastFlashback(spell));
    settle(&mut g);
    let spirit = tokens(&g, 0, "Spirit")[0];
    assert!(g.keywords(spirit).has(Keywords::FLYING));
    act(&mut g, Action::ActivateWith(caller, 0, spirit));
    settle(&mut g);
    assert!(tokens(&g, 0, "Spirit").is_empty());
    assert!(g.keywords(caller).has(Keywords::INDESTRUCTIBLE));
    next_turn(&mut g);
    assert!(!g.keywords(caller).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn poxwalkers_return_tapped_for_a_spell_not_from_hand() {
    let mut g = game2();
    let pox = graveyard(&mut g, 0, "Poxwalkers");
    let spell = graveyard(&mut g, 0, "Think Twice");
    let held = hand(&mut g, 0, "Think Twice");
    act(&mut g, Action::Cast(held));
    settle(&mut g);
    assert_eq!(zone(&g, pox), Zone::Graveyard);
    act(&mut g, Action::CastFlashback(spell));
    settle(&mut g);
    assert_eq!(zone(&g, pox), Zone::Battlefield);
    assert!(g.obj(pox).tapped);
}

#[test]
fn raul_mills_everyone_and_casts_one_milled_spell() {
    let mut g = multi(4);
    let raul = put(&mut g, 0, "Raul, Trouble Shooter");
    let old = graveyard(&mut g, 0, "Lightning Bolt");
    let bolt = library(&mut g, 0, "Lightning Bolt");
    let tops: Vec<ObjId> = (1..4).map(|q| library(&mut g, q, "Lightning Bolt")).collect();
    act(&mut g, Action::Activate(raul, 0));
    settle(&mut g);
    assert!(tops.iter().all(|&c| zone(&g, c) == Zone::Graveyard));
    assert!(!castable(&g, old), "not milled this turn");
    assert!(tops.iter().all(|&c| !castable(&g, c)), "your graveyard");
    let mut late = g.clone();
    next_turn(&mut late);
    act(&mut late, Action::PassPriority);
    assert!(!castable(&late, bolt), "your turns only");
    use_way(&mut g, bolt);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    assert!(!castable(&g, bolt), "once");
}

#[test]
fn skyclave_shade_is_cast_from_the_graveyard_after_landfall() {
    let mut g = game2();
    let shade = graveyard(&mut g, 0, "Skyclave Shade");
    assert!(!castable(&g, shade));
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert!(can(&g, Action::Cast(shade)));
    let mut late = g.clone();
    next_turn(&mut late);
    next_turn(&mut late);
    assert!(!castable(&late, shade), "this turn only");
    act(&mut g, Action::CastKicked(shade));
    settle(&mut g);
    assert_eq!(zone(&g, shade), Zone::Battlefield);
    assert_eq!((g.obj(shade).counters, g.power(shade)), (2, 5));
}

#[test]
fn smirking_spelljacker_takes_a_spell_and_casts_it() {
    let mut g = multi(4);
    turn_of(&mut g, 5, 2);
    let giant = hand(&mut g, 2, "Highborn Vampire");
    let jacker = hand(&mut g, 0, "Smirking Spelljacker");
    act(&mut g, Action::Cast(giant));
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(jacker));
    run(&mut g, pick(vec![Target::Object(giant)]));
    assert_eq!(zone(&g, jacker), Zone::Battlefield);
    assert_eq!(zone(&g, giant), Zone::Exile);
    turn_of(&mut g, 7, 0);
    assert!(!castable(&g, giant));
    attack(&mut g, jacker, 2);
    to_window(&mut g, vec![]);
    act(&mut g, Action::Cast(giant));
    settle(&mut g);
    assert_eq!((zone(&g, giant), g.obj(giant).controller), (Zone::Battlefield, 0));
    assert_eq!(tapped_lands(&g, 0), 0);
}

#[test]
fn dazzling_sphinx_digs_in_the_damaged_players_library() {
    let mut g = multi(4);
    let sphinx = put(&mut g, 0, "Dazzling Sphinx");
    let deep = library(&mut g, 2, "Lightning Bolt");
    let bolt = library(&mut g, 2, "Lightning Bolt");
    let bears = library(&mut g, 2, "Grizzly Bears");
    let other = library(&mut g, 1, "Lightning Bolt");
    let sizes: Vec<usize> = (0..4).map(|q| g.players[q].library.len()).collect();
    attack(&mut g, sphinx, 2);
    while g.step != Step::CombatDamage {
        let a = if matches!(g.pending, Pending::DeclareBlockers(_)) {
            Action::FinishBlocks
        } else {
            Action::PassPriority
        };
        act(&mut g, a);
    }
    to_window(&mut g, vec![]);
    assert_eq!((zone(&g, deep), zone(&g, other)), (Zone::Library, Zone::Library));
    assert!(!castable(&g, bears));
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(3)));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 36, 37]);
    assert_eq!(
        g.players[2].library[0], bears,
        "its owner's library, at the bottom"
    );
    let after: Vec<usize> = (0..4).map(|q| g.players[q].library.len()).collect();
    assert_eq!(after, vec![sizes[0], sizes[1], sizes[2] - 1, sizes[3]]);
}

#[test]
fn aven_interrupter_plots_a_spell_and_taxes_opponents() {
    let mut g = multi(4);
    turn_of(&mut g, 5, 2);
    let giant = hand(&mut g, 2, "Highborn Vampire");
    let theirs = graveyard(&mut g, 2, "Think Twice");
    let mine = graveyard(&mut g, 0, "Think Twice");
    let bird = hand(&mut g, 0, "Aven Interrupter");
    act(&mut g, Action::Cast(giant));
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(bird));
    run(&mut g, pick(vec![Target::Object(giant)]));
    assert_eq!(zone(&g, giant), Zone::Exile);
    assert!(!castable(&g, giant), "a later turn");
    turn_of(&mut g, 7, 0);
    assert!(!castable(&g, giant), "its owner's");
    act(&mut g, Action::CastFlashback(mine)); // {2}{U}
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 0), 3, "your own aren't taxed");
    turn_of(&mut g, 9, 2);
    act(&mut g, Action::Cast(giant));
    settle(&mut g);
    assert_eq!((zone(&g, giant), g.obj(giant).controller), (Zone::Battlefield, 2));
    assert_eq!(tapped_lands(&g, 2), 2, "free, plus the tax");
    act(&mut g, Action::CastFlashback(theirs));
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 2), 2 + 5);
}

#[test]
fn gonti_canny_acquisitor_steals_from_each_damaged_player_for_less() {
    let mut g = multi(4);
    let gonti = put(&mut g, 0, "Gonti, Canny Acquisitor");
    let tops: Vec<ObjId> = (0..4).map(|q| library(&mut g, q, "Highborn Vampire")).collect();
    attack(&mut g, gonti, 2);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(zone(&g, tops[2]), Zone::Exile);
    for q in [0, 1, 3] {
        assert_eq!(zone(&g, tops[q]), Zone::Library);
    }
    assert!(g.hidden_face_down(2).iter().any(|e| e.0 == tops[2]));
    turn_of(&mut g, 7, 0);
    act(&mut g, Action::Cast(tops[2]));
    settle(&mut g);
    assert_eq!(g.obj(tops[2]).controller, 0);
    assert_eq!(tapped_lands(&g, 0), 3, "{{3}}{{B}} for {{1}} less");
    let own = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(own));
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 0), 5, "your own cost the same");
}

#[test]
fn florian_looks_at_as_many_cards_as_opponents_lost_life() {
    let mut g = multi(4);
    let florian = put(&mut g, 0, "Florian, Voldaren Scion");
    let bolts = [
        hand(&mut g, 0, "Lightning Bolt"),
        hand(&mut g, 0, "Lightning Bolt"),
    ];
    for (c, q) in bolts.into_iter().zip([1, 3]) {
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Player(q)));
        settle(&mut g);
    }
    let land = library(&mut g, 0, "Forest");
    attack(&mut g, florian, 2);
    until_asked(&mut g, first);
    assert_eq!(g.step, Step::Main2);
    assert_eq!(asked(&g, 0).len(), 9, "3 + 3 + 3 life lost");
    act(&mut g, Action::Pick(land));
    settle(&mut g);
    assert_eq!(zone(&g, land), Zone::Exile);
    assert!(g.hidden_face_down(1).iter().all(|e| e.0 != land), "face up");
    let mut late = g.clone();
    next_turn(&mut late);
    assert_eq!(late.obj(land).playable, None);
    act(&mut g, Action::PlayLand(land));
    assert_eq!(zone(&g, land), Zone::Battlefield);
}

#[test]
fn devils_play_flashes_back_for_x() {
    let mut g = game2();
    let spell = hand(&mut g, 0, "Devil's Play");
    act(&mut g, Action::CastX(spell, 1));
    run(&mut g, target_player(1));
    assert_eq!(g.players[1].life, 39);
    turn_of(&mut g, 5, 0);
    use_way(&mut g, spell);
    act(&mut g, Action::CastX(spell, 4));
    run(&mut g, target_player(1));
    assert_eq!(g.players[1].life, 35);
    assert_eq!(tapped_lands(&g, 0), 7, "{{X}}{{R}}{{R}}{{R}}");
    assert_eq!(zone(&g, spell), Zone::Exile);
}

#[test]
fn stella_lee_exiles_on_the_second_spell_and_copies_after_three() {
    let mut g = multi(4);
    let stella = put(&mut g, 0, "Stella Lee, Wild Card");
    let card = library(&mut g, 0, "Grizzly Bears");
    let bolts: Vec<ObjId> = (0..3).map(|_| hand(&mut g, 0, "Lightning Bolt")).collect();
    for (i, &c) in bolts.iter().enumerate() {
        assert_eq!(zone(&g, card) == Zone::Exile, i == 2);
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(Target::Player(1)));
        assert_eq!(
            can(&g, Action::Activate(stella, 0)),
            i == 2,
            "three or more spells"
        );
        if i < 2 {
            settle(&mut g);
        }
    }
    act(&mut g, Action::Activate(stella, 0));
    let mut new = false;
    run(&mut g, |g| {
        for a in [
            Action::Target(Target::Object(bolts[2])),
            Action::Yes,
            Action::Target(Target::Player(2)),
        ] {
            if can(g, a) {
                new |= a == Action::Target(Target::Player(2));
                return a;
            }
        }
        first(g)
    });
    assert!(new, "a new target for the copy");
    assert_eq!(life(&g), vec![40, 31, 37, 40]);
    for _ in 0..4 {
        next_turn(&mut g);
    }
    assert!(can(&g, Action::Cast(card)), "your next turn");
    next_turn(&mut g);
    assert_eq!(g.obj(card).playable, None);
}

#[test]
fn cosmic_cube_casts_from_the_top_six_by_attacking_power() {
    let mut g = multi(4);
    let cube = put(&mut g, 0, "Cosmic Cube");
    assert!(g.def_of(cube).ward.is_some());
    let deep = library(&mut g, 0, "Lightning Bolt");
    let six: Vec<ObjId> = [
        "Forest",
        "Forest",
        "Forest",
        "Lightning Bolt",
        "Highborn Vampire",
        "Grizzly Bears",
    ]
    .iter()
    .map(|n| library(&mut g, 0, n))
    .collect();
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Highborn Vampire"); // stays home
    attack(&mut g, bears, 2);
    to_window(&mut g, vec![]);
    assert!(castable(&g, six[3]) && castable(&g, six[5]));
    assert!(!castable(&g, six[4]) && !castable(&g, six[0]) && !castable(&g, deep));
    act(&mut g, Action::Cast(six[3]));
    act(&mut g, Action::Target(Target::Player(3)));
    settle(&mut g);
    assert_eq!(g.players[3].life, 37);
    assert_eq!(*g.players[0].library.last().unwrap(), deep);
    let bottom = &g.players[0].library[..5];
    assert!(six.iter().all(|c| *c == six[3] || bottom.contains(c)));
    assert_eq!(tapped_lands(&g, 0), 0);
}

#[test]
fn knowledge_pool_swaps_spells_cast_from_hand() {
    let mut g = multi(4);
    let pool = hand(&mut g, 0, "Knowledge Pool");
    act(&mut g, Action::Cast(pool));
    settle(&mut g);
    assert_eq!(g.exile.len(), 12, "three from each player");
    turn_of(&mut g, 5, 2);
    let giant = hand(&mut g, 2, "Highborn Vampire");
    act(&mut g, Action::Cast(giant));
    settle(&mut g);
    assert_eq!(zone(&g, giant), Zone::Exile, "only Plains there: nothing to cast");
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(0)));
    to_window(&mut g, vec![]);
    assert_eq!(g.pending, Pending::FreeCast(2));
    assert!(!castable(&g, bolt), "another card");
    act(&mut g, Action::Cast(giant));
    settle(&mut g);
    assert_eq!((zone(&g, giant), g.obj(giant).controller), (Zone::Battlefield, 2));
    assert_eq!(zone(&g, bolt), Zone::Exile);
    assert_eq!(life(&g), vec![40; 4]);
    // From exile or a graveyard: no trigger.
    let think = graveyard(&mut g, 2, "Think Twice");
    let held = hand_len(&g, 2);
    act(&mut g, Action::CastFlashback(think));
    settle(&mut g);
    assert_eq!(hand_len(&g, 2), held + 1);
}

#[test]
fn the_master_of_keys_mills_and_gives_enchantments_escape() {
    let mut g = game2();
    let keys = hand(&mut g, 0, "The Master of Keys");
    act(&mut g, Action::CastX(keys, 2));
    settle(&mut g);
    assert_eq!((g.obj(keys).counters, g.power(keys)), (2, 5));
    assert_eq!(g.players[0].graveyard.len(), 4, "twice X");
    let trove = graveyard(&mut g, 0, "Secrets of the Dead");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    use_way(&mut g, trove);
    for _ in 0..3 {
        let a = asked(&g, 0)[0];
        act(&mut g, a);
    }
    act(&mut g, Action::Cast(trove));
    settle(&mut g);
    assert_eq!(zone(&g, trove), Zone::Battlefield);
    assert_eq!(g.players[0].graveyard.len(), 2);
    assert!(!castable(&g, bears));
}

#[test]
fn scarlet_witch_exiles_two_and_casts_from_all_she_exiled() {
    let mut g = multi(4);
    let witch = put(&mut g, 0, "Scarlet Witch, Chaotic Avenger");
    let bolt = library(&mut g, 0, "Lightning Bolt");
    let bears = library(&mut g, 0, "Grizzly Bears");
    attack(&mut g, witch, 2);
    while !matches!(g.pending, Pending::FreeCast(_)) {
        let a = if matches!(g.pending, Pending::DeclareBlockers(_)) {
            Action::FinishBlocks
        } else {
            Action::PassPriority
        };
        act(&mut g, a);
    }
    assert!(!castable(&g, bears), "a creature that's no Hero");
    assert!(g.hidden_face_down(2).iter().any(|e| e.0 == bears));
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(3)));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 37, 37]);
    assert_eq!(zone(&g, bears), Zone::Exile);
}

#[test]
fn riveteers_charm_modes_at_four_seats() {
    let mut g = multi(4);
    let small = put(&mut g, 2, "Grizzly Bears");
    let a = put(&mut g, 2, "Highborn Vampire");
    let b = put(&mut g, 2, "Highborn Vampire");
    let other = put(&mut g, 1, "Highborn Vampire");
    let theirs = graveyard(&mut g, 2, "Forest");
    let kept = graveyard(&mut g, 3, "Forest");
    let mut two = g.clone();
    let mut three = g.clone();
    let charm = hand(&mut g, 0, "Riveteers Charm");
    act(&mut g, Action::CastModal(charm, 0));
    act(&mut g, Action::Target(Target::Player(2)));
    while g.pending != Pending::Decide(2) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.legal_actions().len(), 2, "their choice between the two");
    act(&mut g, Action::Pick(b));
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert!([small, a, other]
        .iter()
        .all(|&c| zone(&g, c) == Zone::Battlefield));

    let top = library(&mut two, 0, "Forest");
    let charm = hand(&mut two, 0, "Riveteers Charm");
    act(&mut two, Action::CastModal(charm, 1));
    settle(&mut two);
    assert_eq!(two.exile.len(), 3);
    assert!(can(&two, Action::PlayLand(top)));

    let charm = hand(&mut three, 0, "Riveteers Charm");
    act(&mut three, Action::CastModal(charm, 2));
    act(&mut three, Action::Target(Target::Player(2)));
    settle(&mut three);
    assert_eq!(
        (zone(&three, theirs), zone(&three, kept)),
        (Zone::Exile, Zone::Graveyard)
    );
}

#[test]
fn banon_rummages_and_casts_the_discarded_creature() {
    let mut g = game2();
    let banon = put(&mut g, 0, "Banon, the Returners' Leader");
    let old = put(&mut g, 0, "Grizzly Bears");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    murder(&mut g, old);
    assert!(!castable(&g, old), "it died");
    let mut empty = g.clone();
    empty.players[0].hand.clear();
    attack(&mut empty, banon, 1);
    settle(&mut empty);
    assert_eq!(hand_len(&empty, 0), 0, "nothing to discard");
    attack(&mut g, banon, 1);
    run(&mut g, |g| {
        let discard = Action::Discard(bears);
        match (can(g, Action::Yes), can(g, discard)) {
            (true, _) => Action::Yes,
            (_, true) => discard,
            _ => first(g),
        }
    });
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), 1);
    assert_eq!(tapped_lands(&g, 0), 3 + 1);
    advance(&mut g, |g| g.step == Step::Main2);
    use_way(&mut g, bears);
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
}

#[test]
fn faldorn_makes_wolves_for_spells_and_lands_from_exile() {
    let mut g = game2();
    let faldorn = put(&mut g, 0, "Faldorn, Dread Wolf Herald");
    let land = library(&mut g, 0, "Forest");
    let cost = hand(&mut g, 0, "Lightning Bolt");
    let held = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(faldorn, 0, cost));
    settle(&mut g);
    assert_eq!(zone(&g, cost), Zone::Graveyard);
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Wolf").len(), 1);
    act(&mut g, Action::Cast(held));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Wolf").len(), 1, "from hand");
    let top = library(&mut g, 0, "Grizzly Bears");
    let gaze = hand(&mut g, 0, "Lidless Gaze");
    act(&mut g, Action::Cast(gaze));
    settle(&mut g);
    act(&mut g, Action::Cast(top));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Wolf").len(), 2);
}
