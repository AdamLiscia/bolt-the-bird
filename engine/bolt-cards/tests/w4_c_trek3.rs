//! Cards push 4, core lane trek3: Gift of Perfection, U.S.S. Stargazer and Ginger. Scripts in
//! src/scripts/w4_c_trek3.rs. Helpers copied from tests/w4_c_trek.rs.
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
use bolt_core::W4cTrekAsk;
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

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

/// The lane's question being asked.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Library);
    let library = &mut g.players[p].library;
    library.retain(|&x| x != id);
    library.push(id);
    id
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn tap_lands(g: &mut Game, p: usize) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, p, land) {
            g.objects[id.0 as usize].tapped = true;
        }
    }
}

fn attach(g: &mut Game, equipment: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[equipment.0 as usize].attached_to = Some((to, zcc));
}

/// To the active player's attack declaration.
fn to_attacks(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// The seats `c` may attack now.
fn may_attack(g: &Game, c: ObjId) -> Vec<usize> {
    let mut v: Vec<usize> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::AttackPlayer(x, q) if x == c => Some(q),
            _ => None,
        })
        .collect();
    v.sort();
    v
}

#[test]
fn every_lane_w4_c_trek3_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_TREK3_SCRIPTED {
        supported(name);
    }
}

fn is_assimilate_question(g: &Game) -> bool {
    matches!(
        g.decision,
        Some(Decision::LpPbAsk {
            player: 0,
            why: LpPbWhy::W4cTrekPick(W4cTrekAsk::AssimilateRevealed),
            ..
        })
    )
}

/// The `n` lowest cards of `p`'s library, in id order.
fn bottom(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    let mut v = g.players[p].library[..n].to_vec();
    v.sort_by_key(|c| c.0);
    v
}

// ---- Gift of Perfection ----

/// One creature card revealed: it's the one, and nothing is asked.
#[test]
fn gift_of_perfection_assimilates_the_only_creature_card() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let q = seats - 1; // the other opponents' libraries are all Plains
        let deeper = top(&mut g, q, "Savannah Lions");
        let bear = top(&mut g, q, "Grizzly Bears");
        let mountain = top(&mut g, q, "Mountain");
        let murder = top(&mut g, q, "Murder");
        let sizes: Vec<usize> = (0..seats).map(|p| g.players[p].library.len()).collect();
        let yours = g.players[0].library.clone();
        let mut asked = false;
        let gift = cast(&mut g, "Gift of Perfection", |g| {
            asked |= is_assimilate_question(g);
            first(g)
        });
        assert!(!asked, "{seats} seats: nothing to choose");
        assert_eq!(zone(&g, gift), Zone::Graveyard);
        assert_eq!((zone(&g, bear), o(&g, bear).controller), (Zone::Battlefield, 0));
        assert_eq!(o(&g, bear).owner, q);
        assert!(g.has_subtype(bear, "Borg") && !g.has_subtype(bear, "Bear"));
        assert!(g.types_of(bear).artifact && g.types_of(bear).creature);
        assert_eq!((g.power(bear), g.toughness(bear)), (3, 3), "{seats} seats");
        assert_eq!(g.players[q].library.len(), sizes[q] - 1);
        assert_eq!(bottom(&g, q, 2), [mountain, murder], "{seats} seats");
        assert_eq!(g.players[q].library.last(), Some(&deeper), "not revealed");
        for p in 1..q {
            assert_eq!(g.players[p].library.len(), sizes[p], "all revealed, all put back");
        }
        assert_eq!(g.players[0].library, yours, "only opponents reveal");
    }
}

/// Four seats: its controller chooses among the creature cards, one for each opponent who revealed
/// one; the others go to the bottom with the rest.
#[test]
fn gift_of_perfection_takes_one_of_the_revealed_creature_cards() {
    let mut g = game_n(4);
    let bear = top(&mut g, 1, "Grizzly Bears");
    let murder = top(&mut g, 1, "Murder");
    let lions = top(&mut g, 2, "Savannah Lions");
    let mountain = top(&mut g, 2, "Mountain");
    let sizes: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    let mut offered = Vec::new();
    cast(&mut g, "Gift of Perfection", |g| {
        if is_assimilate_question(g) {
            offered = g.legal_actions();
            return Action::Pick(lions);
        }
        first(g)
    });
    assert_eq!(
        offered,
        [Action::Pick(bear), Action::Pick(lions)],
        "it isn't a may"
    );
    assert_eq!((zone(&g, lions), o(&g, lions).controller), (Zone::Battlefield, 0));
    assert_eq!((g.power(lions), g.toughness(lions)), (3, 2));
    assert!(g.has_subtype(lions, "Borg") && !g.has_subtype(lions, "Cat"));
    assert_eq!(zone(&g, bear), Zone::Library);
    assert_eq!(bottom(&g, 1, 2), [bear, murder]);
    assert_eq!(bottom(&g, 2, 1), [mountain]);
    let now: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    assert_eq!(now, [sizes[0], sizes[1], sizes[2] - 1, sizes[3]]);
}

#[test]
fn gift_of_perfection_without_a_creature_card_does_nothing_more() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let before: Vec<Vec<ObjId>> = (0..seats).map(|p| g.players[p].library.clone()).collect();
        let creatures = g.creatures(0).count();
        let gift = cast(&mut g, "Gift of Perfection", first);
        assert_eq!(zone(&g, gift), Zone::Graveyard);
        assert_eq!(g.creatures(0).count(), creatures);
        for p in 0..seats {
            let (mut a, mut b) = (before[p].clone(), g.players[p].library.clone());
            a.sort_by_key(|c| c.0);
            b.sort_by_key(|c| c.0);
            assert_eq!(a, b, "{seats} seats: the same cards");
        }
    }
}

/// An opponent who leaves takes their revealed cards along (CR 800.4a), and a search keeps every
/// revealed card what it is.
#[test]
fn gift_of_perfection_goes_on_when_an_opponent_leaves() {
    for leavers in [vec![1], vec![1, 2]] {
        let mut g = game_n(4);
        let bear = top(&mut g, 1, "Grizzly Bears");
        let lions = top(&mut g, 2, "Savannah Lions");
        let mountain = top(&mut g, 2, "Mountain");
        let gift = hand(&mut g, 0, "Gift of Perfection");
        act(&mut g, Action::Cast(gift));
        while !is_assimilate_question(&g) {
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => first(&g),
            };
            act(&mut g, a);
        }
        for viewer in 0..4 {
            let mut h = g.clone();
            h.determinize(viewer, 5);
            for c in [bear, lions, mountain] {
                assert_eq!(h.def_of(c).name, g.def_of(c).name, "viewer {viewer}");
            }
        }
        for &q in &leavers {
            g.concede(q);
        }
        let want = if leavers.len() == 1 {
            Action::Pick(lions)
        } else {
            Action::No
        };
        assert_eq!(g.legal_actions(), [want]);
        act(&mut g, want);
        settle(&mut g);
        assert_eq!(zone(&g, bear), Zone::Left);
        assert!(g.players[1].library.is_empty() && matches!(g.pending, Pending::Priority(_)));
        if leavers.len() == 1 {
            assert_eq!(zone(&g, lions), Zone::Battlefield);
            assert_eq!(bottom(&g, 2, 1), [mountain]);
        }
    }
}

// ---- U.S.S. Stargazer, Here and There ----

const ILLUSION: &str = "Spacecraft Illusion";

/// Two players: the token attacks the only opponent. It wasn't declared, so it makes no other.
#[test]
fn stargazer_attacks_with_an_illusion_until_end_of_combat() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let ship = put(&mut g, 0, "U.S.S. Stargazer, Here and There");
        g.objects[ship.0 as usize].kind_counters = 6;
        let last = seats - 1;
        let mut asked = Vec::new();
        attack(&mut g, &[(ship, 1)], |g| {
            let l = g.legal_actions();
            let want = Action::ChoosePlayer(last);
            if l.contains(&want) {
                asked.push(l);
                return want;
            }
            l[0]
        });
        if seats == 4 {
            let all: Vec<Action> = (1..4).map(Action::ChoosePlayer).collect();
            assert_eq!(
                asked,
                [all],
                "whom it attacks is its controller's choice, asked once"
            );
        } else {
            assert!(asked.is_empty());
        }
        let made = tokens(&g, 0, ILLUSION);
        assert_eq!(made.len(), 1, "{seats} seats");
        let token = made[0];
        assert!(o(&g, token).tapped);
        assert_eq!((g.power(token), g.toughness(token)), (4, 3));
        assert!(g.keywords(token).has(Keywords::FLYING) && g.keywords(ship).has(Keywords::FLYING));
        assert!(g.types_of(token).artifact && g.types_of(token).creature);
        assert_eq!(g.colors_of(token), [false; 5]);
        drive(&mut g, Step::Main2, first);
        let mut want = vec![40; seats];
        want[1] -= 4;
        want[last] -= 4;
        assert_eq!(life(&g), want, "{seats} seats: the ship's 4 and the token's 4");
        assert!(tokens(&g, 0, ILLUSION).is_empty(), "exiled at end of combat");
        assert_eq!(zone(&g, ship), Zone::Battlefield);
    }
}

/// Station: another creature's power in charge counters, as a sorcery; a creature at six.
#[test]
fn stargazer_is_a_creature_at_six_counters() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let ship = put(&mut g, 0, "U.S.S. Stargazer, Here and There");
        let bear = put(&mut g, 0, "Grizzly Bears");
        g.objects[ship.0 as usize].kind_counters = 4;
        assert!(!g.types_of(ship).creature);
        assert!(can(&g, Action::ActivateWith(ship, 0, bear)), "{seats} seats");
        act(&mut g, Action::ActivateWith(ship, 0, bear));
        settle(&mut g);
        assert!(o(&g, bear).tapped);
        assert_eq!(o(&g, ship).kind_counters, 6);
        assert!(g.types_of(ship).creature && g.types_of(ship).artifact);
        assert_eq!((g.power(ship), g.toughness(ship)), (4, 3));
    }
}

// ---- Ginger, Queen of Sweets ----

#[test]
fn ginger_makes_a_gingerbrute_each_upkeep_while_you_are_the_monarch() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        assert!(g.monarch.is_none());
        let ginger = cast(&mut g, "Ginger, Queen of Sweets", first);
        assert_eq!(g.monarch.map(|m| m.0), Some(0));
        assert!(tokens(&g, 0, "Gingerbrute").is_empty());
        for k in 1..=seats {
            turn_of(&mut g, 3 + k as u32, k % seats);
            assert_eq!(
                tokens(&g, 0, "Gingerbrute").len(),
                k,
                "{seats} seats: each upkeep"
            );
        }
        let brute = tokens(&g, 0, "Gingerbrute")[0];
        let d = g.def_of(brute);
        assert_eq!(d.cost.mana_value(), 1, "a copy of the card, mana cost and all");
        assert!(d.types.artifact && d.types.creature && !d.types.legendary);
        assert_eq!(d.subtypes, ["Food", "Golem"]);
        assert_eq!((g.power(brute), g.toughness(brute)), (1, 1));
        assert!(g.keywords(brute).has(Keywords::HASTE));
        assert_eq!(g.colors_of(brute), [false; 5]);
        // Someone else is the monarch: no more of them.
        g.monarch = Some((1, ginger));
        turn_of(&mut g, 4 + seats as u32, 1);
        assert_eq!(tokens(&g, 0, "Gingerbrute").len(), seats, "{seats} seats");
        for p in 1..seats {
            assert!(tokens(&g, p, "Gingerbrute").is_empty());
        }
    }
}

/// "If you're the monarch" is checked again as the ability resolves (CR 603.4).
#[test]
fn ginger_makes_nothing_if_you_lose_the_monarchy_in_response() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let ginger = cast(&mut g, "Ginger, Queen of Sweets", first);
        advance(&mut g, |g| {
            g.turn == 4 && g.step == Step::Upkeep && !g.items.is_empty()
        });
        g.monarch = Some((1, ginger));
        settle(&mut g);
        assert!(tokens(&g, 0, "Gingerbrute").is_empty(), "{seats} seats");
    }
}

#[test]
fn ginger_and_her_gingerbrutes_are_food() {
    for seats in [2, 4] {
        let mut g = game_n(seats);
        let ginger = cast(&mut g, "Ginger, Queen of Sweets", first);
        turn_of(&mut g, 3 + seats as u32, 0);
        let brutes = tokens(&g, 0, "Gingerbrute");
        assert_eq!(brutes.len(), seats);
        activate(&mut g, brutes[0], 1, first);
        assert_eq!(g.players[0].life, 43, "{seats} seats");
        assert_eq!(tokens(&g, 0, "Gingerbrute").len(), seats - 1, "sacrificed");
        activate(&mut g, ginger, 0, first);
        assert_eq!(g.players[0].life, 49, "{seats} seats");
        assert_eq!(zone(&g, ginger), Zone::Graveyard);
    }
}

/// The token's first ability, as the card's.
#[test]
fn a_gingerbrute_token_slips_past_creatures_without_haste() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        cast(&mut g, "Ginger, Queen of Sweets", first);
        turn_of(&mut g, 3 + seats as u32, 0);
        let brutes = tokens(&g, 0, "Gingerbrute");
        let bear = put(&mut g, 1, "Grizzly Bears");
        let hasty = put(&mut g, 1, "Goblin Smuggler");
        activate(&mut g, brutes[0], 0, first);
        attack(&mut g, &[(brutes[0], 1), (brutes[1], 1)], first);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(1)));
        let blocks = |blocker, attacker| can(&g, Action::Block { blocker, attacker });
        assert!(!blocks(bear, brutes[0]), "{seats} seats");
        assert!(blocks(hasty, brutes[0]), "{seats} seats");
        assert!(blocks(bear, brutes[1]), "only the one that used it");
    }
}

// ---- games without these cards ----

/// The lane adds one effect and one question; no other card has the effect.
#[test]
fn no_other_card_reveals_and_assimilates() {
    for d in set("CMD").unwrap().defs.iter() {
        let text = format!("{:?} {:?} {:?}", d.spell, d.triggers, d.activated);
        let has = text.contains("OpponentsRevealAssimilateOne");
        assert_eq!(has, d.name == "Gift of Perfection", "{}", d.name);
    }
}
