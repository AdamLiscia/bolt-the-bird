//! Push 4 core, lane casttrig: "whenever [a player] casts [a spell]", and abilities that trigger from
//! a graveyard. Scripts in src/scripts/w4_c_casttrig.rs, engine in bolt-core/src/game/w4c_casttrig.rs.
//! Helpers copied from w3_c_e.rs.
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
fn every_casttrig_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_CASTTRIG_SCRIPTED {
        supported(name);
    }
}

/// The lane's hooks do nothing to other cards: games of cards that pass through every hook (spells
/// with X, targets and two halves, life gain, draws, deaths, board wipes, end steps) go the same way
/// with the lane's flag on and off.
#[test]
fn other_cards_play_the_same_with_the_lanes_hooks_on() {
    let pool = [
        "Lightning Bolt",
        "Grizzly Bears",
        "Divination",
        "Quick Study",
        "Murder",
        "Counterspell",
        "Shivan Dragon",
        "Electrolyze",
        "Brainstorm",
        "Swords to Plowshares",
        "Damnation",
        "Giant Growth",
        "Hydroid Krasis",
        "Walking Ballista",
        "Exsanguinate",
        "Healer's Hawk",
        "Soul Warden",
        "Harmonic Prodigy",
        "Roaming Throne",
        "Fire // Ice",
        "Twincast",
        "Pelakka Wurm",
        "Mother of Runes",
        "Bonesplitter",
        "Forest",
        "Swamp",
    ];
    let set = set("CMD").unwrap();
    let known: Vec<usize> = pool
        .iter()
        .filter_map(|n| set.index_of(n))
        .filter(|&d| set.supported[d])
        .collect();
    assert!(known.len() >= 20, "{} cards", known.len());
    for (seats, seed) in [(2, 1u64), (2, 2), (4, 3), (4, 4)] {
        let mut g = multi(seats);
        for p in 0..seats {
            for (i, &d) in known.iter().enumerate() {
                let zone = [Zone::Hand, Zone::Graveyard, Zone::Library][(i + p) % 3];
                g.add_card(p, d, zone);
            }
        }
        let mut on = g.clone();
        on.w4ccasttrig.on = true;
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
                (o, life(g), g.items.len(), g.triggered.len())
            };
            assert_eq!(state(&g), state(&on), "after {pick:?}");
        }
        assert!(!g.w4ccasttrig.on, "set only by the lane's own cards");
        g.add_card(0, cid("Lunar Mystic"), Zone::Library);
        assert!(g.w4ccasttrig.on);
    }
}

/// No player was asked.
const NOBODY: Vec<usize> = Vec::new();

/// Resolves everything, answering `Yes` or `No` to each "you may [pay]" (else `want`, then the first
/// legal action). Returns the players asked, in order.
fn answer(g: &mut Game, yes: bool, want: Vec<Target>) -> Vec<usize> {
    let mut asked = Vec::new();
    let mut other = pick(want);
    run(g, |g| match (&g.decision, g.pending) {
        (Some(Decision::MayPay { .. } | Decision::May), Pending::Decide(p)) => {
            asked.push(p);
            let a = if yes { Action::Yes } else { Action::No };
            assert!(can(g, a), "{a:?}: {:?}", g.legal_actions());
            a
        }
        _ => other(g),
    });
    asked
}

/// Casts `name` from `p`'s hand (with priority), as `answer`.
fn play(g: &mut Game, p: usize, name: &str, yes: bool, want: Vec<Target>) -> Vec<usize> {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    answer(g, yes, want)
}

fn play_x(g: &mut Game, p: usize, name: &str, x: u8, want: Vec<Target>) -> Vec<usize> {
    let c = hand(g, p, name);
    act(g, Action::CastX(c, x));
    answer(g, true, want)
}

fn untap(g: &mut Game) {
    for o in &mut g.objects {
        o.tapped = false;
    }
}

fn counters(g: &Game, c: ObjId) -> i32 {
    g.obj(c).counters
}

/// `source`'s abilities on the stack or waiting.
fn waiting(g: &Game, source: ObjId) -> usize {
    let all = g.items.iter().chain(&g.triggered);
    all.filter(|i| i.source == source).count()
}

/// Plays on until `p`'s turn ends (no attacks, first answers), stopping early once `done`.
fn rest_of_turn(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let turn = g.turn;
    advance(g, |g| g.turn > turn || done(g));
}

// ----- From the graveyard -----

#[test]
fn masked_admirers_return_for_your_creature_spells_only() {
    let mut g = multi(4);
    let a = graveyard(&mut g, 0, "Masked Admirers");
    assert_eq!(play(&mut g, 0, "Divination", true, vec![]), NOBODY);
    untap(&mut g);
    assert_eq!(play(&mut g, 0, "Grizzly Bears", false, vec![]), vec![0]);
    assert_eq!(zone(&g, a), Zone::Graveyard, "declined");
    untap(&mut g);
    assert_eq!(play(&mut g, 0, "Grizzly Bears", true, vec![]), vec![0]);
    assert_eq!(zone(&g, a), Zone::Hand);
    assert_eq!(tapped_lands(&g, 0), 4, "{{1}}{{G}} and {{G}}{{G}}");
    // Another player's creature spell isn't "you cast".
    let b = graveyard(&mut g, 0, "Masked Admirers");
    turn_of(&mut g, 5, 2);
    assert_eq!(play(&mut g, 2, "Grizzly Bears", true, vec![]), NOBODY);
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

#[test]
fn masked_admirers_draw_and_do_nothing_from_the_battlefield_or_hand() {
    let mut g = game2();
    put(&mut g, 0, "Masked Admirers");
    hand(&mut g, 0, "Masked Admirers");
    let c = hand(&mut g, 0, "Masked Admirers");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Cast(c));
    assert_eq!(answer(&mut g, true, vec![]), NOBODY, "no return trigger");
    assert_eq!(hand_len(&g, 0), n, "cast one, drew one");
}

/// CR 400.7: a card that left the graveyard and came back is a new object.
#[test]
fn a_card_that_left_the_graveyard_isnt_returned() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Masked Admirers");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    assert_eq!(waiting(&g, a), 1);
    g.objects[a.0 as usize].zcc += 2; // as if it had left and come back
    answer(&mut g, true, vec![]);
    assert_eq!(zone(&g, a), Zone::Graveyard);
}

/// "A triggered ability of a [Shaman] you control triggers an additional time": a card in a graveyard
/// is no one's to control.
#[test]
fn harmonic_prodigy_doesnt_double_a_graveyard_cards_trigger() {
    let mut g = game2();
    put(&mut g, 0, "Harmonic Prodigy");
    let a = graveyard(&mut g, 0, "Masked Admirers"); // an Elf Shaman
    assert_eq!(play(&mut g, 0, "Grizzly Bears", false, vec![]), vec![0], "once");
    assert_eq!(zone(&g, a), Zone::Graveyard);
}

#[test]
fn shambling_cieth_enters_tapped_and_returns_for_a_noncreature_spell() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Shambling Cie'th");
    cast_with(&mut g, c, first);
    assert!(g.obj(c).tapped);
    let d = graveyard(&mut g, 0, "Shambling Cie'th");
    assert_eq!(play(&mut g, 0, "Grizzly Bears", true, vec![]), NOBODY);
    assert_eq!(play(&mut g, 0, "Divination", true, vec![]), vec![0]);
    assert_eq!(zone(&g, d), Zone::Hand);
}

#[test]
fn kozileks_return_deals_two_then_five_from_the_graveyard() {
    let mut g = multi(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let dragon = put(&mut g, 3, "Shivan Dragon"); // 5/5
    let r = hand(&mut g, 0, "Kozilek's Return");
    cast_with(&mut g, r, first);
    assert!(!g.colors_of(r).iter().any(|&c| c), "devoid");
    assert_eq!(
        (zone(&g, bears), zone(&g, dragon)),
        (Zone::Graveyard, Zone::Battlefield)
    );
    next_turn(&mut g); // the damage wears off
    turn_of(&mut g, 7, 0);
    // Big enough, but no Eldrazi.
    assert_eq!(play(&mut g, 0, "Pelakka Wurm", true, vec![]), NOBODY);
    untap(&mut g);
    assert_eq!(play(&mut g, 0, "Ulamog's Crusher", false, vec![]), vec![0]);
    assert_eq!(
        (zone(&g, r), zone(&g, dragon)),
        (Zone::Graveyard, Zone::Battlefield)
    );
    untap(&mut g);
    assert_eq!(play(&mut g, 0, "Ulamog's Crusher", true, vec![]), vec![0]);
    assert_eq!((zone(&g, r), zone(&g, dragon)), (Zone::Exile, Zone::Graveyard));
}

/// "If you do": already gone from the graveyard, no damage.
#[test]
fn kozileks_return_does_nothing_once_it_left_the_graveyard() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let r = graveyard(&mut g, 0, "Kozilek's Return");
    let c = hand(&mut g, 0, "Ulamog's Crusher");
    act(&mut g, Action::Cast(c));
    g.objects[r.0 as usize].zcc += 2;
    answer(&mut g, true, vec![]);
    assert_eq!(
        (zone(&g, r), zone(&g, bears)),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

#[test]
fn skyfire_phoenix_returns_for_your_own_commander() {
    let mut g = multi(4);
    let p = graveyard(&mut g, 0, "Skyfire Phoenix");
    let theirs = graveyard(&mut g, 3, "Skyfire Phoenix");
    play(&mut g, 0, "Grizzly Bears", true, vec![]);
    assert_eq!(zone(&g, p), Zone::Graveyard);
    let chief = g.commanders[0].expect("a commander");
    act(&mut g, Action::Cast(chief));
    assert_eq!((waiting(&g, p), waiting(&g, theirs)), (1, 0));
    settle(&mut g);
    assert_eq!(
        (zone(&g, p), zone(&g, chief)),
        (Zone::Battlefield, Zone::Battlefield)
    );
    // Another player's commander isn't yours.
    let q = graveyard(&mut g, 0, "Skyfire Phoenix");
    turn_of(&mut g, 5, 2);
    let chief = g.commanders[2].expect("a commander");
    act(&mut g, Action::Cast(chief));
    settle(&mut g);
    assert_eq!(zone(&g, q), Zone::Graveyard);
}

#[test]
fn sproutback_trudge_costs_less_and_is_cast_from_the_graveyard() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Sproutback Trudge");
    g.life_gained_this_turn[0] = 4;
    act(&mut g, Action::Cast(c));
    assert_eq!(tapped_lands(&g, 0), 5, "nine, four less");
    settle(&mut g);
    untap(&mut g);
    let t = graveyard(&mut g, 0, "Sproutback Trudge");
    let theirs = graveyard(&mut g, 2, "Sproutback Trudge");
    g.life_gained_this_turn[2] = 4; // not their end step
    to_window(&mut g, vec![]);
    assert_eq!((g.pending, g.active), (Pending::FreeCast(0), 0));
    assert!(castable(&g, t) && !castable(&g, theirs));
    act(&mut g, Action::Cast(t));
    assert_eq!(tapped_lands(&g, 0), 5, "it isn't free");
    settle(&mut g);
    assert_eq!(
        (zone(&g, t), zone(&g, theirs)),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn sproutback_trudge_stays_without_life_gained_or_if_you_decline() {
    let mut g = game2();
    let t = graveyard(&mut g, 0, "Sproutback Trudge");
    rest_of_turn(&mut g, |g| waiting(g, t) > 0);
    assert_eq!((g.turn, waiting(&g, t)), (4, 0), "it didn't trigger");
    turn_of(&mut g, 5, 0);
    g.life_gained_this_turn[0] = 1;
    to_window(&mut g, vec![]);
    act(&mut g, Action::PassPriority);
    turn_of(&mut g, 6, 1);
    assert_eq!(zone(&g, t), Zone::Graveyard);
}

#[test]
fn silversmote_ghoul_returns_tapped_after_three_life() {
    let mut g = multi(4);
    let c = graveyard(&mut g, 0, "Silversmote Ghoul");
    g.life_gained_this_turn[0] = 2;
    g.life_gained_this_turn[1] = 9;
    rest_of_turn(&mut g, |_| false);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    turn_of(&mut g, 7, 0);
    g.life_gained_this_turn[0] = 3;
    rest_of_turn(&mut g, |g| zone(g, c) == Zone::Battlefield);
    assert_eq!((g.turn, zone(&g, c)), (7, Zone::Battlefield));
    assert!(g.obj(c).tapped);
    turn_of(&mut g, 11, 0);
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!((zone(&g, c), hand_len(&g, 0)), (Zone::Graveyard, n + 1));
}

#[test]
fn boneyard_scourge_returns_when_a_dragon_you_control_dies() {
    let mut g = multi(4);
    let s = graveyard(&mut g, 0, "Boneyard Scourge");
    let theirs = graveyard(&mut g, 2, "Boneyard Scourge");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 3, "Shivan Dragon");
    for x in [bears, other] {
        let want = vec![Target::Object(x)];
        assert_eq!(play(&mut g, 0, "Murder", true, want), NOBODY);
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    untap(&mut g);
    // Seat 2's Dragon, which seat 0 controls: seat 0's Scourge triggers, seat 2's doesn't.
    let stolen = put(&mut g, 2, "Shivan Dragon");
    g.objects[stolen.0 as usize].controller = 0;
    let want = vec![Target::Object(stolen)];
    assert_eq!(play(&mut g, 0, "Murder", true, want), vec![0]);
    assert_eq!(
        (zone(&g, s), zone(&g, theirs)),
        (Zone::Battlefield, Zone::Graveyard)
    );
    assert_eq!(tapped_lands(&g, 0), 5);
}

#[test]
fn boneyard_scourge_sees_each_dragon_of_a_wipe_but_not_one_that_dies_with_it() {
    let mut g = game2();
    put(&mut g, 0, "Shivan Dragon");
    let s = put(&mut g, 0, "Boneyard Scourge");
    assert_eq!(
        play(&mut g, 0, "Damnation", true, vec![]),
        NOBODY,
        "it wasn't in the graveyard yet"
    );
    assert_eq!(zone(&g, s), Zone::Graveyard);
    untap(&mut g);
    put(&mut g, 0, "Shivan Dragon");
    put(&mut g, 0, "Shivan Dragon");
    assert_eq!(play(&mut g, 0, "Damnation", false, vec![]), vec![0, 0]);
    assert_eq!(zone(&g, s), Zone::Graveyard);
}

#[test]
fn punishing_fire_returns_when_any_opponent_gains_life() {
    let mut g = multi(4);
    let f = hand(&mut g, 0, "Punishing Fire");
    cast_with(&mut g, f, target_player(3));
    assert_eq!(life(&g), vec![40, 40, 40, 38]);
    // You gain: nothing.
    let mine = put(&mut g, 0, "Soul Warden");
    assert_eq!(play(&mut g, 0, "Grizzly Bears", true, vec![]), NOBODY);
    assert_eq!(life(&g)[0], 41);
    g.objects[mine.0 as usize].controller = 2; // now it's seat 2 who gains
    assert_eq!(play(&mut g, 0, "Grizzly Bears", true, vec![]), vec![0]);
    assert_eq!((zone(&g, f), life(&g)[2]), (Zone::Hand, 41));
}

#[test]
fn dogged_detective_returns_on_an_opponents_second_draw() {
    let mut g = multi(4);
    let d = graveyard(&mut g, 0, "Dogged Detective");
    assert_eq!(
        play(&mut g, 0, "Divination", true, vec![]),
        NOBODY,
        "your own draws"
    );
    turn_of(&mut g, 5, 2);
    let drawn = g.draws_this_turn[2];
    assert_eq!(drawn, 1, "the draw step's");
    // The second and third cards: once.
    assert_eq!(play(&mut g, 2, "Divination", true, vec![]), vec![0]);
    assert_eq!(zone(&g, d), Zone::Hand);
}

/// Surveils (each answer: into the graveyard) and checks that it was exactly the top `n` cards.
fn surveils(g: &mut Game, p: usize, n: usize) {
    let lib = &g.players[p].library;
    let mut top: Vec<ObjId> = lib[lib.len() - n..].to_vec();
    let mut binned = Vec::new();
    run(g, |g| match &g.decision {
        Some(Decision::Surveil { cards }) => {
            assert_eq!(g.pending, Pending::Decide(p));
            binned.push(cards[0]);
            Action::Yes
        }
        _ => first(g),
    });
    top.sort_by_key(|c| c.0);
    binned.sort_by_key(|c| c.0);
    assert_eq!(binned, top);
    assert!(top.iter().all(|&c| zone(g, c) == Zone::Graveyard));
}

#[test]
fn dogged_detective_surveils_two() {
    for n in [2, 4] {
        let mut g = multi(n);
        let d = hand(&mut g, 0, "Dogged Detective");
        act(&mut g, Action::Cast(d));
        surveils(&mut g, 0, 2);
    }
}

// ----- From the battlefield -----

#[test]
fn lunar_mystic_draws_for_instants_and_not_for_copies() {
    let mut g = game2();
    put(&mut g, 0, "Lunar Mystic");
    assert_eq!(play(&mut g, 0, "Divination", true, vec![]), NOBODY, "a sorcery");
    let n = hand_len(&g, 0);
    assert_eq!(play(&mut g, 0, "Quick Study", true, vec![]), vec![0]);
    assert_eq!(hand_len(&g, 0), n + 3);
    untap(&mut g);
    let study = hand(&mut g, 0, "Quick Study");
    let copy = hand(&mut g, 0, "Twincast");
    act(&mut g, Action::Cast(study));
    act(&mut g, Action::Cast(copy));
    let asked = answer(&mut g, false, vec![Target::Object(study)]);
    assert_eq!(asked, vec![0, 0], "the two spells cast, not the copy");
}

#[test]
fn bygone_bishop_counts_x_in_the_mana_value() {
    let mut g = game2();
    put(&mut g, 0, "Bygone Bishop");
    play_x(&mut g, 0, "Hydroid Krasis", 2, vec![]); // {X}{G}{U}: 4
    assert_eq!(tokens(&g, 0, "Clue").len(), 0);
    play_x(&mut g, 0, "Hydroid Krasis", 1, vec![]);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    play(&mut g, 0, "Mind Stone", true, vec![]);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1, "not a creature");
    play(&mut g, 0, "Grizzly Bears", true, vec![]);
    assert_eq!(tokens(&g, 0, "Clue").len(), 2);
}

#[test]
fn paradise_plume_watches_every_player_for_its_color() {
    let mut g = multi(4);
    let p = hand(&mut g, 0, "Paradise Plume");
    act(&mut g, Action::Cast(p));
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::ChooseColor { .. })) {
            Action::Mode(4)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(p).chosen_color, Some(4));
    assert_eq!(play(&mut g, 0, "Grizzly Bears", true, vec![]), vec![0]);
    assert_eq!(play(&mut g, 0, "Divination", true, vec![]), NOBODY);
    assert_eq!(life(&g), vec![41, 40, 40, 40]);
    turn_of(&mut g, 5, 2);
    assert_eq!(
        play(&mut g, 2, "Grizzly Bears", true, vec![]),
        vec![0],
        "its controller is asked"
    );
    assert_eq!(play(&mut g, 2, "Grizzly Bears", false, vec![]), vec![0]);
    assert_eq!(life(&g), vec![42, 40, 40, 40]);
}

#[test]
fn diamond_mare_gains_for_your_own_spells() {
    for n in [2, 4] {
        let mut g = multi(n);
        let m = hand(&mut g, 0, "Diamond Mare");
        act(&mut g, Action::Cast(m));
        let mut asked = Vec::new();
        run(&mut g, |g| match (&g.decision, g.pending) {
            (Some(Decision::ChooseColor { .. }), Pending::Decide(p)) => {
                asked.push(p);
                Action::Mode(1)
            }
            _ => first(g),
        });
        assert_eq!((asked, g.obj(m).chosen_color), (vec![0], Some(1)));
        play(&mut g, 0, "Divination", true, vec![]);
        play(&mut g, 0, "Grizzly Bears", true, vec![]);
        assert_eq!(life(&g)[0], 41);
        turn_of(&mut g, 4, 1);
        play(&mut g, 1, "Divination", true, vec![]);
        assert_eq!(life(&g)[0], 41);
    }
}

#[test]
fn voracious_bibliophile_draws_once_for_each_target() {
    let mut g = multi(4);
    put(&mut g, 0, "Voracious Bibliophile");
    let a = put(&mut g, 2, "Grizzly Bears");
    let b = put(&mut g, 3, "Grizzly Bears");
    let n = hand_len(&g, 0);
    let want = vec![Target::Object(a), Target::Object(b)];
    play(&mut g, 0, "Electrolyze", true, want);
    assert_eq!(hand_len(&g, 0), n + 3, "two targets, and its own card");
    play(&mut g, 0, "Lightning Bolt", true, vec![Target::Player(2)]);
    assert_eq!(hand_len(&g, 0), n + 4);
    play(&mut g, 0, "Divination", true, vec![]);
    assert_eq!(hand_len(&g, 0), n + 6, "no targets");
}

#[test]
fn zaxara_makes_a_hydra_with_x_counters() {
    let mut g = multi(4);
    put(&mut g, 0, "Zaxara, the Exemplary");
    play(&mut g, 0, "Grizzly Bears", true, vec![]);
    assert!(tokens(&g, 0, "Hydra").is_empty());
    play_x(&mut g, 0, "Exsanguinate", 3, vec![]);
    let h = tokens(&g, 0, "Hydra");
    assert_eq!(h.iter().map(|&x| counters(&g, x)).collect::<Vec<_>>(), vec![3]);
    // {X}{X}: X is 2, not 4.
    untap(&mut g);
    play_x(&mut g, 0, "Walking Ballista", 2, vec![]);
    let h = tokens(&g, 0, "Hydra");
    assert_eq!(h.iter().map(|&x| counters(&g, x)).collect::<Vec<_>>(), vec![3, 2]);
    // X = 0: a 0/0, gone at once.
    play_x(&mut g, 0, "Walking Ballista", 0, vec![]);
    assert_eq!(tokens(&g, 0, "Hydra").len(), 2);
}

#[test]
fn zaxara_with_doubling_season_grows_both_hydras() {
    let mut g = game2();
    put(&mut g, 0, "Zaxara, the Exemplary");
    put(&mut g, 0, "Doubling Season");
    play_x(&mut g, 0, "Exsanguinate", 2, vec![]);
    let h = tokens(&g, 0, "Hydra");
    assert_eq!(h.iter().map(|&x| counters(&g, x)).collect::<Vec<_>>(), vec![4, 4]);
}

fn spite(g: &Game, c: ObjId) -> i32 {
    g.w3ch_count_on(c, bolt_core::W3cHKinds::OWN)
}

#[test]
fn curse_of_vengeance_pays_out_when_the_enchanted_player_leaves() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Curse of Vengeance");
    cast_with(&mut g, c, target_player(2));
    assert_eq!(g.obj(c).enchanted_player, Some(2));
    play(&mut g, 0, "Grizzly Bears", true, vec![]);
    assert_eq!(spite(&g, c), 0);
    turn_of(&mut g, 5, 2);
    play(&mut g, 2, "Grizzly Bears", true, vec![]);
    play(&mut g, 2, "Divination", true, vec![]);
    play(&mut g, 2, "Quick Study", true, vec![]);
    assert_eq!(spite(&g, c), 3);
    turn_of(&mut g, 7, 0);
    let n = hand_len(&g, 0);
    g.concede(1);
    settle(&mut g);
    assert_eq!((life(&g)[0], hand_len(&g, 0)), (40, n), "someone else lost");
    g.concede(2);
    settle(&mut g);
    assert_eq!((life(&g)[0], hand_len(&g, 0)), (43, n + 3));
    assert_eq!(zone(&g, c), Zone::Graveyard, "attached to no one (CR 704.5m)");
}

/// The Aura's controller gets it, whoever owns the Aura, and also when the loss is a state-based action.
#[test]
fn a_stolen_curse_of_vengeance_pays_its_controller() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Curse of Vengeance");
    g.objects[c.0 as usize].enchanted_player = Some(3);
    g.objects[c.0 as usize].controller = 1;
    turn_of(&mut g, 6, 3);
    play(&mut g, 3, "Divination", true, vec![]);
    assert_eq!(spite(&g, c), 1);
    turn_of(&mut g, 7, 0);
    g.players[3].life = 3;
    let n = hand_len(&g, 1);
    play(&mut g, 0, "Lightning Bolt", true, vec![Target::Player(3)]);
    assert!(g.has_left(3));
    assert_eq!((life(&g)[0], life(&g)[1], hand_len(&g, 1)), (40, 41, n + 1));
}

#[test]
fn titanias_chosen_grows_for_anyones_green_spell() {
    let mut g = multi(4);
    let t = put(&mut g, 0, "Titania's Chosen");
    play(&mut g, 0, "Grizzly Bears", true, vec![]);
    play(&mut g, 0, "Divination", true, vec![]);
    assert_eq!(counters(&g, t), 1);
    turn_of(&mut g, 5, 2);
    play(&mut g, 2, "Grizzly Bears", true, vec![]);
    assert_eq!(counters(&g, t), 2);
}

#[test]
fn screamer_killer_hits_for_big_creature_spells() {
    let mut g = multi(4);
    put(&mut g, 0, "Screamer-Killer");
    let want = vec![Target::Player(2)];
    play_x(&mut g, 0, "Hydroid Krasis", 2, want.clone()); // 4
    assert_eq!(life(&g)[2], 40);
    untap(&mut g);
    play_x(&mut g, 0, "Hydroid Krasis", 3, want.clone()); // 5
    assert_eq!(life(&g)[2], 35);
    untap(&mut g);
    play(&mut g, 0, "Gilded Lotus", true, want);
    assert_eq!(life(&g)[2], 35, "not a creature");
}

#[test]
fn zuri_grows_your_creatures_for_big_artifact_spells() {
    let mut g = multi(4);
    let z = put(&mut g, 0, "Zuri, Warrior of Wakanda");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    play(&mut g, 0, "Mind Stone", true, vec![]);
    assert_eq!(counters(&g, z), 0);
    play(&mut g, 0, "Gilded Lotus", true, vec![]);
    play_x(&mut g, 0, "Walking Ballista", 2, vec![]); // {X}{X}: 4
    let all = [z, mine, theirs].map(|c| counters(&g, c));
    assert_eq!(all, [2, 2, 0]);
}

#[test]
fn kalemne_grows_with_your_experience() {
    let mut g = multi(4);
    let k = put(&mut g, 0, "Kalemne, Disciple of Iroas");
    let theirs = put(&mut g, 2, "Kalemne, Disciple of Iroas");
    play(&mut g, 0, "Grizzly Bears", true, vec![]);
    assert_eq!(g.power(k), 3);
    play(&mut g, 0, "Pelakka Wurm", true, vec![]);
    assert_eq!((g.power(k), g.toughness(k)), (4, 4));
    assert_eq!(g.power(theirs), 3, "its controller has none");
}

#[test]
fn solarium_sentry_gains_for_opponents_cheap_spells() {
    let mut g = multi(4);
    put(&mut g, 0, "Solarium Sentry");
    play(&mut g, 0, "Grizzly Bears", true, vec![]);
    assert_eq!(life(&g)[0], 40);
    turn_of(&mut g, 5, 2);
    play(&mut g, 2, "Divination", true, vec![]);
    assert_eq!(life(&g)[0], 40);
    play(&mut g, 2, "Grizzly Bears", true, vec![]);
    assert_eq!(life(&g)[0], 42);
}

#[test]
fn mindsparker_hits_the_player_who_cast_it() {
    let mut g = multi(4);
    put(&mut g, 0, "Mindsparker");
    play(&mut g, 0, "Divination", true, vec![]);
    turn_of(&mut g, 5, 2);
    play(&mut g, 2, "Healer's Hawk", true, vec![]); // white, a creature
    play(&mut g, 2, "Night's Whisper", true, vec![]); // black: costs them 2 life
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    play(&mut g, 2, "Divination", true, vec![]);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
}

#[test]
fn mold_adder_may_grow_for_opponents_blue_or_black_spells() {
    let mut g = multi(4);
    let m = put(&mut g, 0, "Mold Adder");
    assert_eq!(play(&mut g, 0, "Divination", true, vec![]), NOBODY);
    turn_of(&mut g, 5, 2);
    assert_eq!(play(&mut g, 2, "Grizzly Bears", true, vec![]), NOBODY);
    assert_eq!(play(&mut g, 2, "Divination", true, vec![]), vec![0]);
    assert_eq!(play(&mut g, 2, "Night's Whisper", false, vec![]), vec![0]);
    assert_eq!(counters(&g, m), 1);
}

#[test]
fn spells_that_target_your_creatures_or_your_opponents() {
    let mut g = multi(4);
    let bird = put(&mut g, 0, "Mockingbird, Ace Agent");
    let wing = put(&mut g, 0, "Colleen Wing, Street Samurai");
    let spear = put(&mut g, 0, "Danitha, Spear of Agony");
    let theirs = put(&mut g, 2, "Shivan Dragon");
    let stolen = put(&mut g, 3, "Shivan Dragon");
    g.objects[stolen.0 as usize].controller = 0;
    let all = |g: &Game| [bird, wing, spear].map(|c| counters(g, c));
    play(&mut g, 0, "Giant Growth", true, vec![Target::Object(stolen)]); // yours while you control it
    assert_eq!(all(&g), [1, 1, 0]);
    play(&mut g, 0, "Giant Growth", true, vec![Target::Object(theirs)]);
    assert_eq!(all(&g), [1, 1, 1]);
    play(&mut g, 0, "Lightning Bolt", true, vec![Target::Player(3)]);
    assert_eq!(all(&g), [1, 1, 2]);
    play(&mut g, 0, "Lightning Bolt", true, vec![Target::Player(0)]);
    play(&mut g, 0, "Divination", true, vec![]);
    assert_eq!(all(&g), [1, 1, 2]);
    // Another player's spell at your creature.
    turn_of(&mut g, 5, 2);
    play(&mut g, 2, "Giant Growth", true, vec![Target::Object(bird)]);
    assert_eq!(all(&g), [1, 1, 2]);
}

#[test]
fn mana_cannons_count_the_spells_colors() {
    let mut g = multi(4);
    put(&mut g, 0, "Mana Cannons");
    let bears = put(&mut g, 3, "Grizzly Bears");
    let want = vec![Target::Player(2), Target::Object(bears)]; // Terminate can't take the player
    play(&mut g, 0, "Terminate", true, want);
    assert_eq!((zone(&g, bears), life(&g)[2]), (Zone::Graveyard, 38));
    play(&mut g, 0, "Divination", true, vec![]);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn crystal_hits_each_opponent_for_the_colors_cast() {
    let mut g = multi(4);
    put(&mut g, 0, "Crystal, Inhuman Princess");
    let bears = put(&mut g, 3, "Grizzly Bears");
    play(&mut g, 0, "Terminate", true, vec![Target::Object(bears)]);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
    play(&mut g, 0, "Mind Stone", true, vec![]); // colorless
    play(&mut g, 0, "Grizzly Bears", true, vec![]); // a creature
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
    // Only the half that's cast: Ice is blue.
    let ice = hand(&mut g, 0, "Fire // Ice");
    act(&mut g, Action::CastOmen(ice));
    answer(&mut g, true, vec![]);
    assert_eq!(life(&g), vec![40, 37, 37, 37]);
}

/// CR 115.3: one object may be chosen for each instance of the word "target", and is a target each
/// time. An Aura spell has the one target its enchant ability gives it (ruling of 2025-04-04).
#[test]
fn voracious_bibliophile_counts_each_target_word_and_an_auras_target() {
    let mut g = multi(4);
    put(&mut g, 0, "Voracious Bibliophile");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let n = hand_len(&g, 0);
    // "Target creature you control deals damage ... to target creature or planeswalker."
    let only_mine = vec![Target::Object(mine)];
    play(&mut g, 0, "Piercing Exhale", true, only_mine);
    assert_eq!(hand_len(&g, 0), n + 2, "chosen for both");
    assert_eq!(zone(&g, mine), Zone::Graveyard, "it hit itself");
    play(&mut g, 0, "Control Magic", true, vec![Target::Object(theirs)]);
    assert_eq!(hand_len(&g, 0), n + 3);
    assert_eq!(g.obj(theirs).controller, 0);
}

// ----- What the spell cost -----

fn play_fresh(g: &mut Game, name: &str) {
    untap(g);
    play(g, 0, name, true, vec![]);
}

#[test]
fn thunderdrum_soloist_hits_each_opponent_for_one_or_three() {
    let mut g = multi(4);
    put(&mut g, 0, "Thunderdrum Soloist");
    play_fresh(&mut g, "Pelakka Wurm"); // no instant or sorcery, and 7 life
    assert_eq!(life(&g), vec![47, 40, 40, 40]);
    play_fresh(&mut g, "Divination");
    assert_eq!(life(&g), vec![47, 39, 39, 39]);
    play_fresh(&mut g, "Tidings");
    assert_eq!(life(&g), vec![47, 36, 36, 36]);
}

/// The mana spent counts, not the mana value.
#[test]
fn tackle_artist_grows_by_the_mana_spent() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Tackle Artist");
    play_fresh(&mut g, "Divination");
    assert_eq!(counters(&g, a), 1);
    play_fresh(&mut g, "Tidings");
    assert_eq!(counters(&g, a), 3);
    put(&mut g, 0, "Helm of Awakening"); // spells cost {1} less
    play_fresh(&mut g, "Tidings");
    assert_eq!(counters(&g, a), 4, "four mana");
    turn_of(&mut g, 5, 2);
    play(&mut g, 2, "Tidings", true, vec![]);
    assert_eq!(counters(&g, a), 4, "not yours");
}

#[test]
fn spectacular_skywhale_pumps_or_grows() {
    let mut g = game2();
    let w = put(&mut g, 0, "Spectacular Skywhale");
    play_fresh(&mut g, "Divination");
    assert_eq!((g.power(w), g.toughness(w), counters(&g, w)), (4, 4, 0));
    play_fresh(&mut g, "Tidings");
    assert_eq!((g.power(w), g.toughness(w), counters(&g, w)), (7, 7, 3));
}

#[test]
fn expressive_firedancer_also_gains_double_strike() {
    let mut g = game2();
    let f = put(&mut g, 0, "Expressive Firedancer");
    play_fresh(&mut g, "Divination");
    assert_eq!((g.power(f), g.toughness(f)), (3, 3));
    assert!(!g.keywords(f).has(Keywords::DOUBLE_STRIKE));
    play_fresh(&mut g, "Tidings");
    assert_eq!((g.power(f), g.toughness(f)), (4, 4));
    assert!(g.keywords(f).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn deluge_virtuoso_stuns_and_pumps() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 3, "Grizzly Bears");
    let v = hand(&mut g, 0, "Deluge Virtuoso");
    act(&mut g, Action::Cast(v));
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert!(!object_targets(g).contains(&mine));
        }
        first(g)
    });
    assert!(g.obj(theirs).tapped);
    assert_eq!(g.obj(theirs).stun, 1);
    play_fresh(&mut g, "Divination");
    assert_eq!((g.power(v), g.toughness(v)), (3, 3));
    play_fresh(&mut g, "Tidings");
    assert_eq!((g.power(v), g.toughness(v)), (5, 5));
}

#[test]
fn exhibition_tidecaller_mills_the_player_chosen() {
    let mut g = multi(4);
    put(&mut g, 0, "Exhibition Tidecaller");
    let f = |g: &mut Game, name: &str| {
        untap(g);
        play(g, 0, name, true, vec![Target::Player(3)]);
        (1..4).map(|p| g.players[p].graveyard.len()).collect::<Vec<_>>()
    };
    assert_eq!(f(&mut g, "Divination"), vec![0, 0, 3]);
    assert_eq!(f(&mut g, "Tidings"), vec![0, 0, 13]);
}

#[test]
fn muse_seeker_discards_unless_five_was_spent() {
    let mut g = game2();
    put(&mut g, 0, "Muse Seeker");
    let n = hand_len(&g, 0);
    play_fresh(&mut g, "Divination");
    assert_eq!(hand_len(&g, 0), n + 2, "drew three, discarded one");
    assert_eq!(g.players[0].graveyard.len(), 2);
    play_fresh(&mut g, "Tidings");
    assert_eq!(hand_len(&g, 0), n + 7, "drew five");
    assert_eq!(g.players[0].graveyard.len(), 3);
}

#[test]
fn shantotto_gets_the_mana_spent_and_draws_from_four() {
    let mut g = game2();
    let s = put(&mut g, 0, "Shantotto, Tactician Magician");
    let n = hand_len(&g, 0);
    play_fresh(&mut g, "Pelakka Wurm");
    assert_eq!((g.power(s), hand_len(&g, 0)), (0, n));
    play_fresh(&mut g, "Divination");
    assert_eq!((g.power(s), hand_len(&g, 0)), (3, n + 2));
    play_fresh(&mut g, "Tidings");
    assert_eq!((g.power(s), hand_len(&g, 0)), (8, n + 7));
    assert_eq!(g.toughness(s), 4);
}

#[test]
fn aberrant_manawurm_gets_the_mana_spent() {
    let mut g = game2();
    let w = put(&mut g, 0, "Aberrant Manawurm");
    play_fresh(&mut g, "Glorious Anthem"); // no instant or sorcery; itself +1/+1
    assert_eq!((g.power(w), g.toughness(w)), (3, 6));
    play_fresh(&mut g, "Divination");
    assert_eq!((g.power(w), g.toughness(w)), (6, 6));
}

#[test]
fn ultros_asks_for_four_and_for_eight() {
    let mut g = multi(4);
    let u = put(&mut g, 0, "Ultros, Obnoxious Octopus");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let stun = |g: &Game| g.obj(theirs).stun;
    play_fresh(&mut g, "Divination");
    play_fresh(&mut g, "Pelakka Wurm");
    assert_eq!((stun(&g), counters(&g, u)), (0, 0));
    play_fresh(&mut g, "Tidings");
    assert_eq!((stun(&g), counters(&g, u)), (1, 0));
    assert!(g.obj(theirs).tapped);
    untap(&mut g);
    play_x(&mut g, 0, "Exsanguinate", 6, vec![]); // {6}{B}{B}
    assert_eq!((stun(&g), counters(&g, u)), (2, 8));
}

#[test]
fn tokka_and_rahzar_hit_whoever_paid_less() {
    let mut g = multi(4);
    put(&mut g, 0, "Tokka & Rahzar, Terrible Twos");
    play_fresh(&mut g, "Divination");
    assert_eq!(life(&g), vec![40; 4]);
    put(&mut g, 0, "Helm of Awakening");
    play_fresh(&mut g, "Divination");
    assert_eq!(life(&g), vec![37, 40, 40, 40], "their own controller too");
    turn_of(&mut g, 5, 2);
    play(&mut g, 2, "Divination", true, vec![]);
    assert_eq!(life(&g), vec![37, 40, 37, 40]);
    // Two players: still the player who cast it.
    let mut g = game2();
    put(&mut g, 0, "Tokka & Rahzar, Terrible Twos");
    put(&mut g, 0, "Helm of Awakening");
    play_fresh(&mut g, "Divination");
    assert_eq!(life(&g), vec![37, 40]);
}

#[test]
fn tokka_and_rahzar_cant_be_countered() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Tokka & Rahzar, Terrible Twos");
    act(&mut g, Action::Cast(t));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    play(&mut g, 1, "Counterspell", true, vec![Target::Object(t)]);
    assert_eq!(zone(&g, t), Zone::Battlefield);
}

// ----- Other casts -----

#[test]
fn tuvasa_draws_for_your_first_enchantment_each_turn() {
    let mut g = multi(4);
    let t = put(&mut g, 0, "Tuvasa the Sunlit");
    let n = hand_len(&g, 0);
    play_fresh(&mut g, "Divination");
    assert_eq!((g.power(t), hand_len(&g, 0)), (1, n + 2));
    play_fresh(&mut g, "Glorious Anthem");
    assert_eq!((g.power(t), hand_len(&g, 0)), (3, n + 3), "itself, the Anthem");
    play_fresh(&mut g, "Glorious Anthem");
    assert_eq!((g.power(t), hand_len(&g, 0)), (5, n + 3));
    turn_of(&mut g, 7, 0);
    let n = hand_len(&g, 0);
    play_fresh(&mut g, "Glorious Anthem");
    assert_eq!(hand_len(&g, 0), n + 1, "a new turn");
}

#[test]
fn tuvasa_counts_an_enchantment_cast_before_it() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Tuvasa the Sunlit");
    play_fresh(&mut g, "Glorious Anthem");
    untap(&mut g);
    cast_with(&mut g, t, first);
    let n = hand_len(&g, 0);
    play_fresh(&mut g, "Glorious Anthem");
    assert_eq!(hand_len(&g, 0), n, "the second this turn");
}

#[test]
fn matterbending_mage_bounces_and_cant_be_blocked_after_an_x_spell() {
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let m = hand(&mut g, 0, "Matterbending Mage");
    cast_with(&mut g, m, pick(vec![Target::Object(theirs)]));
    assert_eq!((zone(&g, theirs), zone(&g, m)), (Zone::Hand, Zone::Battlefield));
    let free = |g: &Game| g.keywords(m).has(Keywords::UNBLOCKABLE);
    play_fresh(&mut g, "Divination");
    assert!(!free(&g));
    untap(&mut g);
    play_x(&mut g, 0, "Exsanguinate", 1, vec![]);
    assert!(free(&g));
    turn_of(&mut g, 4, 1);
    assert!(!free(&g), "this turn only");
}

/// Casts `name` from `p`'s hand at `t` alone, and stops there.
fn aim(g: &mut Game, p: usize, name: &str, t: Target) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::Cast(c));
    act(g, Action::Target(t));
    c
}

#[test]
fn unwelcome_sprite_surveils_for_spells_on_opponents_turns() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Unwelcome Sprite");
    aim(&mut g, 0, "Lightning Bolt", Target::Player(2));
    assert_eq!(waiting(&g, s), 0, "your own turn");
    settle(&mut g);
    turn_of(&mut g, 5, 2);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    aim(&mut g, 0, "Lightning Bolt", Target::Player(2));
    assert_eq!(waiting(&g, s), 1);
    surveils(&mut g, 0, 2);
}

#[test]
fn pearl_ear_draws_for_auras_on_your_modified_permanents() {
    let mut g = multi(4);
    put(&mut g, 0, "Pearl-Ear, Imperial Advisor");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    g.objects[theirs.0 as usize].counters = 1;
    let n = hand_len(&g, 0);
    play(&mut g, 0, "Rancor", true, vec![Target::Object(theirs)]);
    assert_eq!(hand_len(&g, 0), n, "modified, but not yours");
    play(&mut g, 0, "Rancor", true, vec![Target::Object(mine)]);
    assert_eq!(hand_len(&g, 0), n, "not modified yet");
    play(&mut g, 0, "Ethereal Armor", true, vec![Target::Object(mine)]);
    assert_eq!(hand_len(&g, 0), n + 1, "enchanted by your Aura");
    // No Aura spell.
    play(&mut g, 0, "Giant Growth", true, vec![Target::Object(mine)]);
    assert_eq!(hand_len(&g, 0), n + 1);
    // Three Auras: the Anthem's {1} is gone, its {W}{W} isn't.
    untap(&mut g);
    play(&mut g, 0, "Glorious Anthem", true, vec![]);
    assert_eq!(tapped_lands(&g, 0), 2);
}

/// An Aura an opponent controls doesn't modify your permanent (CR 700.9); a counter does.
#[test]
fn pearl_ear_ignores_an_opponents_aura() {
    let mut g = multi(4);
    put(&mut g, 0, "Pearl-Ear, Imperial Advisor");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Rancor");
    g.objects[theirs.0 as usize].attached_to = Some((mine, g.obj(mine).zcc));
    let n = hand_len(&g, 0);
    play(&mut g, 0, "Ethereal Armor", true, vec![Target::Object(mine)]);
    assert_eq!(hand_len(&g, 0), n);
    let other = put(&mut g, 0, "Grizzly Bears");
    g.objects[other.0 as usize].counters = 1;
    play(&mut g, 0, "Ethereal Armor", true, vec![Target::Object(other)]);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn dirgur_focusmage_prepares_for_big_spells_from_your_hand() {
    let mut g = multi(4);
    let d = put(&mut g, 0, "Dirgur Focusmage");
    play_fresh(&mut g, "Divination");
    play_fresh(&mut g, "Pelakka Wurm");
    assert!(!g.is_prepared(d));
    play_fresh(&mut g, "Tidings");
    assert_eq!(tapped_lands(&g, 0), 4, "{{1}} less");
    assert!(g.is_prepared(d), "its mana value is still 5");
    // Braingeyser, X = 2, for seat 2.
    untap(&mut g);
    let n = hand_len(&g, 2);
    act(&mut g, Action::CastOmen(d));
    run(&mut g, |g| {
        let l = g.legal_actions();
        let want = [Action::Amount(2), Action::Target(Target::Player(2))];
        want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert_eq!(hand_len(&g, 2), n + 2);
    assert!(!g.is_prepared(d));
}

#[test]
fn dirgur_focusmage_ignores_big_spells_from_the_graveyard() {
    let mut g = game2();
    let d = put(&mut g, 0, "Dirgur Focusmage");
    let c = graveyard(&mut g, 0, "Increasing Devotion");
    act(&mut g, Action::CastFlashback(c));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Exile);
    assert!(!g.is_prepared(d));
}

/// Bill Potts and a Bear of seat 0's, with Nylea ("{3}{G}: Target creature gets +2/+2").
fn bill() -> (Game, ObjId, ObjId, ObjId) {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Bill Potts"); // 2/4
    let bears = put(&mut g, 0, "Grizzly Bears");
    let nylea = put(&mut g, 0, "Nylea, God of the Hunt");
    (g, b, bears, nylea)
}

#[test]
fn bill_potts_copies_a_spell_once_each_turn() {
    let (mut g, b, bears, _) = bill();
    aim(&mut g, 0, "Giant Growth", Target::Object(bears));
    assert_eq!(waiting(&g, b), 0, "another creature");
    settle(&mut g);
    assert_eq!((g.power(b), g.power(bears)), (2, 5));
    aim(&mut g, 0, "Giant Growth", Target::Object(b));
    assert_eq!(waiting(&g, b), 1);
    run(&mut g, pick(vec![Target::Object(bears)])); // a new target for the copy
    assert_eq!((g.power(b), g.power(bears)), (5, 8));
    aim(&mut g, 0, "Giant Growth", Target::Object(b));
    assert_eq!(waiting(&g, b), 0, "once each turn");
    settle(&mut g);
    assert_eq!((g.power(b), g.power(bears)), (8, 8));
}

#[test]
fn bill_potts_copies_an_activated_ability() {
    let (mut g, b, bears, nylea) = bill();
    act(&mut g, Action::Activate(nylea, 0));
    act(&mut g, Action::Target(Target::Object(b)));
    assert_eq!(waiting(&g, b), 1);
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(b), g.power(bears)), (4, 4));
    assert_eq!(tapped_lands(&g, 0), 4, "the copy costs nothing");
    // The same ability, so spells and abilities share the one time each turn.
    aim(&mut g, 0, "Giant Growth", Target::Object(b));
    assert_eq!(waiting(&g, b), 0);
}

#[test]
fn bill_potts_is_the_only_target_and_you_cast_it() {
    let (mut g, b, bears, _) = bill();
    // Two targets.
    let e = hand(&mut g, 0, "Electrolyze");
    act(&mut g, Action::Cast(e));
    let mut both = pick(vec![Target::Object(b), Target::Object(bears)]);
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = both(&g);
        act(&mut g, a);
    }
    assert_eq!(
        g.items.iter().find(|i| i.source == e).map(|i| i.targets.len()),
        Some(2)
    );
    assert_eq!(waiting(&g, b), 0);
    settle(&mut g);
    // Another player's spell; then stolen, it's theirs.
    turn_of(&mut g, 5, 2);
    aim(&mut g, 2, "Giant Growth", Target::Object(b));
    assert_eq!(waiting(&g, b), 0);
    settle(&mut g);
    g.objects[b.0 as usize].controller = 2;
    aim(&mut g, 2, "Giant Growth", Target::Object(b));
    let of: Vec<usize> = g
        .items
        .iter()
        .chain(&g.triggered)
        .filter(|i| i.source == b)
        .map(|i| i.controller)
        .collect();
    assert_eq!(of, vec![2]);
}

/// The First Doctor enters with a TARDIS in the library and `old` in the graveyard. `search`: search
/// the library; `take`: what to take when offered cards of the library, then of the graveyard. Returns
/// where both are, the questions asked, and whether the library kept its order.
fn find_tardis(old: &str, search: bool, take: [bool; 2]) -> (Zone, Zone, Vec<&'static str>, bool) {
    let mut g = multi(4);
    let shelf = library(&mut g, 0, "TARDIS");
    for name in ["Island", "Swamp", "Mountain", "Forest", "Divination", "Murder"] {
        library(&mut g, 0, name);
    }
    let old = graveyard(&mut g, 0, old);
    let before = g.players[0].library.clone();
    let d = hand(&mut g, 0, "The First Doctor");
    act(&mut g, Action::Cast(d));
    let mut asked = Vec::new();
    run(&mut g, |g| {
        let (name, a) = match &g.decision {
            Some(Decision::LpPbAsk { .. }) => ("library?", if search { Action::Yes } else { Action::No }),
            Some(Decision::Search { .. }) => {
                ("search", if take[0] { Action::Pick(shelf) } else { Action::No })
            }
            Some(Decision::LookPick { .. }) => {
                ("graveyard", if take[1] { Action::Pick(old) } else { Action::No })
            }
            _ => return first(g),
        };
        assert_eq!(g.pending, Pending::Decide(0));
        asked.push(name);
        a
    });
    (
        zone(&g, shelf),
        zone(&g, old),
        asked,
        g.players[0].library == before,
    )
}

#[test]
fn the_first_doctor_searches_the_zones_you_choose() {
    let (l, gy, h) = (Zone::Library, Zone::Graveyard, Zone::Hand);
    // Only the graveyard: the library isn't looked at or shuffled.
    assert_eq!(
        find_tardis("Murder", false, [true; 2]),
        (l, gy, vec!["library?"], true)
    );
    assert_eq!(
        find_tardis("TARDIS", false, [true; 2]),
        (l, h, vec!["library?"], true)
    );
    // The library, too: the card found there, or once it was seen the graveyard's, or none.
    let both = vec!["library?", "search", "graveyard"];
    let found = vec!["library?", "search"];
    assert_eq!(
        find_tardis("TARDIS", true, [true, true]),
        (h, gy, found.clone(), false)
    );
    assert_eq!(
        find_tardis("TARDIS", true, [false, true]),
        (l, h, both.clone(), false),
        "and shuffled"
    );
    assert_eq!(find_tardis("TARDIS", true, [false, false]), (l, gy, both, false));
    assert_eq!(find_tardis("Murder", true, [false, true]), (l, gy, found, false));
}

/// "Instant and sorcery spells you cast from your hand have cascade."
#[test]
fn the_first_doctor_sees_quandrix_give_cascade() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "The First Doctor");
        let q = put(&mut g, 0, "Quandrix, the Proof");
        let a = put(&mut g, 1, "Bonesplitter");
        let want = || vec![Target::Object(a)];
        play(&mut g, 0, "Divination", true, want());
        assert_eq!(counters(&g, a), 1);
        play(&mut g, 0, "Grizzly Bears", true, want());
        assert_eq!(counters(&g, a), 1, "a creature");
        untap(&mut g);
        let t = graveyard(&mut g, 0, "Think Twice");
        act(&mut g, Action::CastFlashback(t));
        run(&mut g, pick(want()));
        assert_eq!(counters(&g, a), 1, "not from hand");
        g.objects[q.0 as usize].controller = 1;
        play(&mut g, 0, "Divination", true, want());
        assert_eq!(counters(&g, a), 1, "another player's Quandrix");
    }
}

#[test]
fn the_first_doctor_grows_an_artifact_or_creature_for_cascade() {
    let mut g = multi(4);
    let d = put(&mut g, 0, "The First Doctor");
    let a = put(&mut g, 2, "Bonesplitter"); // any player's
    let want = || vec![Target::Object(a)];
    play(&mut g, 0, "Grizzly Bears", true, want());
    assert_eq!(counters(&g, a), 0);
    untap(&mut g);
    play(&mut g, 0, "Bloodbraid Elf", true, want());
    assert_eq!(counters(&g, a), 1);
    // Cascade given to the spell: Imoti's, for mana value 6 or greater.
    put(&mut g, 0, "Imoti, Celebrant of Bounty");
    untap(&mut g);
    play(&mut g, 0, "Grizzly Bears", true, want());
    assert_eq!(counters(&g, a), 1);
    play(&mut g, 0, "Pelakka Wurm", true, want());
    assert_eq!(counters(&g, a), 2);
    // An opponent's.
    turn_of(&mut g, 5, 2);
    let c = hand(&mut g, 2, "Bloodbraid Elf");
    act(&mut g, Action::Cast(c));
    assert_eq!(waiting(&g, d), 0);
}

/// "The first spell you cast each turn that mana from a Treasure was spent to cast has cascade."
#[test]
fn the_first_doctor_sees_rain_of_riches_give_cascade_once() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Rain of Riches");
    let d = put(&mut g, 0, "The First Doctor");
    let treasure = g.defs.iter().position(|d| d.token && d.name == "Treasure");
    for _ in 0..2 {
        g.add_card(0, treasure.expect("Treasure"), Zone::Battlefield);
    }
    let mut seen = Vec::new();
    for _ in 0..2 {
        let c = hand(&mut g, 0, "Llanowar Elves");
        act(&mut g, Action::Cast(c));
        run(&mut g, pick(vec![Target::Object(d)]));
        seen.push(counters(&g, d));
    }
    assert_eq!(seen, vec![1, 1]);
}

#[test]
fn the_thirteenth_doctor_grows_for_spells_from_elsewhere() {
    let mut g = multi(4);
    put(&mut g, 0, "The Thirteenth Doctor");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let want = || vec![Target::Object(bears)];
    let t = hand(&mut g, 0, "Think Twice");
    cast_with(&mut g, t, pick(want()));
    assert_eq!(counters(&g, bears), 0, "from hand");
    act(&mut g, Action::CastFlashback(t));
    run(&mut g, pick(want()));
    assert_eq!(counters(&g, bears), 1);
}

#[test]
fn the_thirteenth_doctor_untaps_your_creatures_with_counters() {
    let mut g = multi(4);
    put(&mut g, 0, "The Thirteenth Doctor");
    let grown = put(&mut g, 0, "Grizzly Bears");
    let plain = put(&mut g, 0, "Grizzly Bears");
    let stunned = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    for c in [grown, plain, stunned, theirs] {
        g.objects[c.0 as usize].tapped = true;
    }
    g.objects[grown.0 as usize].counters = 1;
    g.objects[theirs.0 as usize].counters = 1;
    g.objects[stunned.0 as usize].stun = 1;
    let turn = g.turn;
    rest_of_turn(&mut g, |g| !g.obj(grown).tapped);
    assert_eq!((g.turn, g.step), (turn, Step::End));
    let tapped = |c: ObjId| g.obj(c).tapped;
    assert!(tapped(plain) && tapped(theirs));
    assert!(tapped(stunned), "a stun counter goes instead (CR 122.1d)");
    assert_eq!(g.obj(stunned).stun, 0);
}

#[test]
fn darklight_phoenix_returns_after_two_deaths() {
    let mut g = multi(4);
    let p = graveyard(&mut g, 0, "Darklight Phoenix");
    let a = put(&mut g, 2, "Grizzly Bears");
    let b = put(&mut g, 3, "Grizzly Bears");
    let mut one = g.clone();
    murder(&mut one, a);
    rest_of_turn(&mut one, |_| false);
    assert_eq!(zone(&one, p), Zone::Graveyard, "one death");
    murder(&mut g, a);
    murder(&mut g, b);
    assert_eq!(zone(&g, p), Zone::Graveyard, "not yet");
    let turn = g.turn;
    rest_of_turn(&mut g, |g| zone(g, p) == Zone::Battlefield);
    assert_eq!((g.turn, zone(&g, p)), (turn, Zone::Battlefield));
    assert_eq!(g.obj(p).controller, 0);
}

/// Another player's combat isn't yours.
#[test]
fn darklight_phoenix_stays_on_an_opponents_turn() {
    let mut g = multi(4);
    let p = graveyard(&mut g, 0, "Darklight Phoenix");
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 3, "Grizzly Bears");
    turn_of(&mut g, 5, 2);
    for c in [a, b] {
        aim(&mut g, 2, "Murder", Target::Object(c));
        settle(&mut g);
    }
    rest_of_turn(&mut g, |_| false);
    assert_eq!(zone(&g, p), Zone::Graveyard);
}

#[test]
fn tchalla_makes_tapped_vibranium_as_he_enters_and_attacks() {
    let mut g = multi(4);
    let made = |g: &Game| {
        let v = tokens(g, 0, "Vibranium");
        assert!(v.iter().all(|&x| g.obj(x).tapped && g.types_of(x).artifact));
        assert!(v.iter().all(|&x| g.keywords(x).has(Keywords::INDESTRUCTIBLE)));
        v.len()
    };
    let c = hand(&mut g, 0, "T'Challa, the Black Panther");
    cast_with(&mut g, c, first);
    assert_eq!(made(&g), 1);
    g.objects[c.0 as usize].since_turn = 0; // no summoning sickness
    attack(&mut g, c, 2);
    settle(&mut g);
    assert_eq!(made(&g), 2);
    assert_eq!(counters(&g, c), 0, "the tokens weren't cast");
}

#[test]
fn tchalla_grows_for_big_artifacts_you_cast_not_for_token_copies() {
    let mut g = multi(4);
    let t = put(&mut g, 0, "T'Challa, the Black Panther");
    let lotus = put(&mut g, 0, "Gilded Lotus"); // mana value 5
    play(&mut g, 0, "Relm's Sketching", true, vec![Target::Object(lotus)]);
    assert_eq!(tokens(&g, 0, "Gilded Lotus").len(), 1);
    assert_eq!(counters(&g, t), 0, "a token copy, not cast");
    untap(&mut g);
    play(&mut g, 0, "Mind Stone", true, vec![]);
    play(&mut g, 0, "Pelakka Wurm", true, vec![]);
    assert_eq!(counters(&g, t), 0, "too cheap; no artifact");
    untap(&mut g);
    play(&mut g, 0, "Gilded Lotus", true, vec![]);
    assert_eq!((counters(&g, t), g.power(t), g.toughness(t)), (2, 4, 4));
    turn_of(&mut g, 5, 2);
    play(&mut g, 2, "Gilded Lotus", true, vec![]);
    assert_eq!(counters(&g, t), 2, "not yours");
}

/// CR 400.7: Bill Potts who left and came back is another object. Each trigger copies its own spell.
#[test]
fn bill_potts_who_came_back_copies_the_right_spells() {
    let (mut g, b, bears, _) = bill();
    aim(&mut g, 0, "Giant Growth", Target::Object(b));
    assert_eq!(waiting(&g, b), 1);
    g.objects[b.0 as usize].zcc += 2; // as if he had been exiled and returned
    aim(&mut g, 0, "Lightning Bolt", Target::Object(b));
    assert_eq!(waiting(&g, b), 2);
    // The Bolt's copy may hit a player; the Growth's can't.
    run(&mut g, pick(vec![Target::Player(3), Target::Object(bears)]));
    assert_eq!(life(&g), vec![40, 40, 40, 37], "one Bolt was copied");
    assert_eq!(g.power(bears), 5, "and one Growth");
    assert_eq!(g.power(b), 2, "the Growth's target was the Bill who left");
}

/// CR 800.4a: the caster left with the trigger on the stack.
#[test]
fn tokka_and_rahzar_dont_damage_a_player_who_left() {
    let mut g = multi(4);
    let t = put(&mut g, 0, "Tokka & Rahzar, Terrible Twos");
    put(&mut g, 0, "Helm of Awakening");
    while g.pending != Pending::Priority(2) {
        act(&mut g, Action::PassPriority);
    }
    let c = hand(&mut g, 2, "Quick Study");
    act(&mut g, Action::Cast(c));
    assert_eq!(waiting(&g, t), 1);
    g.concede(2);
    assert!(g.has_left(2));
    let before = life(&g);
    settle(&mut g);
    assert_eq!(waiting(&g, t), 0);
    assert_eq!(life(&g), before);
}

/// Three lands and two Bears for a five-mana spell with convoke: `watcher`, tapped, sees it cast.
fn convoked(n: usize, watcher: &str) -> (Game, ObjId) {
    let mut g = game_with(n, 0);
    g.multi_combat = n > 2;
    let w = put(&mut g, 0, watcher);
    g.objects[w.0 as usize].tapped = true; // it can't convoke
    for name in ["Island", "Island", "Island", "Grizzly Bears", "Grizzly Bears"] {
        put(&mut g, 0, name);
    }
    let c = hand(&mut g, 0, "Unexpected Assistance"); // {3}{U}{U}
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    (g, w)
}

/// CR 702.51a: a creature is tapped "rather than pay that mana".
#[test]
#[ignore = "the engine's mana_spent counts convoke until lane bugs3 is merged"]
fn convoking_isnt_mana_spent() {
    for n in [2, 4] {
        let (g, a) = convoked(n, "Tackle Artist");
        assert_eq!(counters(&g, a), 1, "{n} seats: three mana, not five");
        let (g, _) = convoked(n, "Tokka & Rahzar, Terrible Twos");
        assert_eq!(life(&g)[0], 37, "{n} seats: less than its mana value");
    }
}

/// The colors `c` can be tapped for now (0-4 WUBRG, 5 colorless).
fn taps_for(g: &mut Game, c: ObjId) -> Vec<u8> {
    g.manual_mana[0] = true;
    let l = g.legal_actions();
    (0..6)
        .filter(|&k| l.contains(&Action::TapForMana(c, k)))
        .collect()
}

/// Taps `c` for color `k`: the colors of each mana made.
fn tap_for(g: &mut Game, c: ObjId, k: u8) -> Vec<[bool; 5]> {
    g.manual_mana[0] = true;
    let n = g.players[0].pool.len();
    act(g, Action::TapForMana(c, k));
    assert!(g.obj(c).tapped);
    g.players[0].pool[n..].iter().map(|m| m.colors).collect()
}

#[test]
fn mana_abilities_make_what_they_say() {
    let one = |k: usize| std::array::from_fn::<bool, 5, _>(|i| i == k);
    let mut g = game2();
    let z = put(&mut g, 0, "Zaxara, the Exemplary");
    assert_eq!(taps_for(&mut g, z), vec![0, 1, 2, 3, 4]);
    assert_eq!(tap_for(&mut g, z, 2), vec![one(2); 2], "two of one color");
    let c = put(&mut g, 0, "Crystal, Inhuman Princess");
    assert_eq!(taps_for(&mut g, c), vec![0, 1, 3, 4], "no black");
    assert_eq!(tap_for(&mut g, c, 3), vec![one(3)]);
    let p = put(&mut g, 0, "Paradise Plume");
    g.objects[p.0 as usize].chosen_color = Some(4);
    assert_eq!(taps_for(&mut g, p), vec![4], "the chosen color");
    assert_eq!(tap_for(&mut g, p, 4), vec![one(4)]);
}

/// Cards that count your spells, with two and with four players: an opponent's spell is nothing to
/// them, yours is.
#[test]
fn your_spells_only_at_two_and_four_seats() {
    let cards = [
        "Kalemne, Disciple of Iroas",
        "Tackle Artist",
        "Spectacular Skywhale",
        "Expressive Firedancer",
        "Aberrant Manawurm",
        "Shantotto, Tactician Magician",
        "T'Challa, the Black Panther",
        "Tuvasa the Sunlit",
    ];
    for n in [2, 4] {
        for name in cards {
            let mut g = multi(n);
            let c = put(&mut g, 0, name);
            let spell = match name {
                "Kalemne, Disciple of Iroas" => "Pelakka Wurm",
                "T'Challa, the Black Panther" => "Gilded Lotus",
                "Tuvasa the Sunlit" => "Glorious Anthem",
                _ => "Tidings",
            };
            let was = g.power(c);
            turn_of(&mut g, 4, 1);
            let had = hand_len(&g, 0);
            play(&mut g, 1, spell, true, vec![]);
            assert_eq!(
                (g.power(c), hand_len(&g, 0)),
                (was, had),
                "{name}, {n} seats: theirs"
            );
            turn_of(&mut g, 3 + n as u32, 0);
            play(&mut g, 0, spell, true, vec![]);
            assert!(g.power(c) > was, "{name}, {n} seats: yours");
        }
    }
}

/// "Each opponent" and "that player" with two players.
#[test]
fn opponents_are_hit_at_two_seats() {
    let mut g = game2();
    put(&mut g, 0, "Thunderdrum Soloist");
    put(&mut g, 0, "Mindsparker");
    play(&mut g, 0, "Divination", true, vec![]);
    assert_eq!(life(&g), vec![40, 39]);
    turn_of(&mut g, 4, 1);
    play(&mut g, 1, "Divination", true, vec![]);
    assert_eq!(life(&g), vec![40, 37]);
}
