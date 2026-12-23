//! Cards push 4, core lane bugs46: {X} spells cast with another card's permission. Helpers copied from
//! tests/w4_c_bugs35.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{DISSIDENT_CAST, KARADOR_CAST, KESS_CAST, MAX_SEATS, PARAGON_CAST, YAWGMOTH_CAST};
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
            | Action::CastAlternative(x) | Action::CastModal(x, _) | Action::CastX(x, _) | Action::CastOmen(x) if *x == c)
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

/// Chooses `targets` in order, then no more; anything else gets the first legal answer.
fn targets(targets: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    let mut targets = targets.into_iter();
    move |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => targets
            .next()
            .map_or(Action::No, |x| Action::Target(Target::Object(x))),
        _ => first(g),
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

/// The seat counts every test here plays.
fn seats() -> [usize; 2] {
    [2, 4]
}

/// The cards or permanents `Decision::PickOneOf` or `Decision::DiscardCardsForCost` offers.
fn picked(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

/// Seat 0 casts Yawgmoth's Will, with an empty hand and graveyard otherwise.
fn yawgmoth(n: usize) -> Game {
    supported("Yawgmoth's Will");
    let mut g = multi(n);
    g.players[0].hand.clear();
    let will = hand(&mut g, 0, "Yawgmoth's Will");
    cast_with(&mut g, will, first);
    g
}

/// `Action::CastFromGraveyardAs`'s number for a creature spell with Muldrotha's permission.
const CREATURE_TYPE: u8 = 1;

/// A game where seat 0 may cast instants and sorceries from the graveyard with `tag`.
fn permitted(n: usize, tag: u8) -> Game {
    if tag == YAWGMOTH_CAST {
        return yawgmoth(n);
    }
    supported("Kess, Dissident Mage");
    let mut g = multi(n);
    g.players[0].hand.clear();
    put(&mut g, 0, "Kess, Dissident Mage");
    g
}

/// The numbers offered now.
fn amounts(g: &Game) -> Vec<u8> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Amount(x) => Some(x),
            _ => None,
        })
        .collect()
}

/// The first answer that isn't declining.
fn take(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter().copied().find(|&a| a != Action::No).unwrap_or(l[0])
}

/// Seat 0 has exactly these untapped lands.
fn only_lands(g: &mut Game, lands: &[&str]) {
    leave_each(g, 0, 0);
    for land in lands {
        put(g, 0, land);
    }
}

// ------------------------------------------------------------ X is chosen (CR 107.3a, 601.2b)

/// Every X the mana pays for is offered, and the spell has the X chosen.
#[test]
fn kess_and_yawgmoths_will_ask_for_x() {
    supported("Stroke of Genius");
    for n in seats() {
        for tag in [KESS_CAST, YAWGMOTH_CAST] {
            let mut g = permitted(n, tag);
            let q = n - 1;
            let stroke = graveyard(&mut g, 0, "Stroke of Genius");
            let (tapped, cards) = (tapped_lands(&g, 0), g.players[q].hand.len());
            act(&mut g, Action::CastFromGraveyardAs(stroke, tag));
            let most = (25 - tapped - 3) as u8;
            assert_eq!(amounts(&g), (0..=most).collect::<Vec<_>>());
            assert!(!can(&g, Action::No), "the permission is used: the cast goes on");
            act(&mut g, Action::Amount(3));
            run(&mut g, pick(vec![Target::Player(q)]));
            assert_eq!(g.players[q].hand.len(), cards + 3);
            assert_eq!(tapped_lands(&g, 0), tapped + 6);
            assert_eq!(zone(&g, stroke), Zone::Exile);
        }
    }
}

/// A creature spell with {X} enters with its counters; the permission is used.
#[test]
fn muldrotha_and_karador_ask_for_x() {
    supported("Hormagaunt Horde");
    for n in seats() {
        for (leader, tag) in [
            ("Muldrotha, the Gravetide", CREATURE_TYPE),
            ("Karador, Ghost Chieftain", KARADOR_CAST),
        ] {
            supported(leader);
            let mut g = multi(n);
            put(&mut g, 0, leader);
            let horde = graveyard(&mut g, 0, "Hormagaunt Horde");
            let other = graveyard(&mut g, 0, "Grizzly Bears");
            act(&mut g, Action::CastFromGraveyardAs(horde, tag));
            act(&mut g, Action::Amount(3));
            settle(&mut g);
            assert_eq!(zone(&g, horde), Zone::Battlefield, "{leader}");
            assert_eq!((counters(&g, horde), tapped_lands(&g, 0)), (3, 4), "{leader}");
            assert!(!can(&g, Action::CastFromGraveyardAs(other, tag)), "{leader}");
        }
    }
}

/// "A permanent spell with mana value 3 or less": the X chosen counts (CR 202.3e).
#[test]
fn serra_paragon_counts_x_in_the_mana_value() {
    supported("Serra Paragon");
    for n in seats() {
        let mut g = multi(n);
        put(&mut g, 0, "Serra Paragon");
        let horde = graveyard(&mut g, 0, "Hormagaunt Horde");
        act(&mut g, Action::CastFromGraveyardAs(horde, PARAGON_CAST));
        assert_eq!(amounts(&g), vec![0, 1, 2]);
        act(&mut g, Action::Amount(2));
        settle(&mut g);
        assert_eq!((zone(&g, horde), counters(&g, horde)), (Zone::Battlefield, 2));
    }
}

/// Sanctum Prelate forbids one mana value, so one X, not the spell.
#[test]
fn sanctum_prelate_forbids_only_the_x_with_its_number() {
    supported("Sanctum Prelate");
    for n in seats() {
        for number in [3u8, 5] {
            let mut g = permitted(n, KESS_CAST);
            let prelate = put(&mut g, n - 1, "Sanctum Prelate");
            g.objects[prelate.0 as usize].chosen_number = Some(number);
            let stroke = graveyard(&mut g, 0, "Stroke of Genius");
            act(&mut g, Action::CastFromGraveyardAs(stroke, KESS_CAST));
            let offered = amounts(&g);
            assert!(!offered.contains(&(number - 3)), "mana value {number}");
            assert_eq!(offered.len(), 22, "all others, 0 to 22");
        }
    }
}

/// "X can't be 0": not offered with mana for X = 0 only.
#[test]
fn mind_grind_needs_mana_for_x_1() {
    supported("Mind Grind");
    for n in seats() {
        for tag in [KESS_CAST, YAWGMOTH_CAST] {
            let mut g = permitted(n, tag);
            let grind = graveyard(&mut g, 0, "Mind Grind");
            only_lands(&mut g, &["Island", "Swamp"]);
            assert!(!can(&g, Action::CastFromGraveyardAs(grind, tag)));
            put(&mut g, 0, "Plains");
            act(&mut g, Action::CastFromGraveyardAs(grind, tag));
            assert_eq!(amounts(&g), vec![1]);
            act(&mut g, Action::Amount(1));
            settle(&mut g);
            assert_eq!(zone(&g, grind), Zone::Exile);
        }
    }
}

/// Creatures tapped for convoke pay for X as they do from hand.
#[test]
fn convoke_pays_for_x_with_yawgmoths_will() {
    supported("Chord of Calling");
    for n in seats() {
        let mut g = yawgmoth(n);
        let chord = graveyard(&mut g, 0, "Chord of Calling");
        g.add_card(0, cid("Grizzly Bears"), Zone::Library);
        only_lands(&mut g, &["Forest", "Forest", "Forest"]);
        for _ in 0..2 {
            put(&mut g, 0, "Grizzly Bears");
        }
        act(&mut g, Action::CastFromGraveyardAs(chord, YAWGMOTH_CAST));
        assert_eq!(amounts(&g), vec![0, 1, 2]);
        act(&mut g, Action::Amount(2));
        run(&mut g, take);
        let bears = named(&g, 0, "Grizzly Bears");
        assert_eq!(bears.len(), 3);
        assert_eq!(bears.iter().filter(|&&x| g.obj(x).tapped).count(), 2);
    }
}

/// A modal {X} spell: its mode is the action, then X.
#[test]
fn a_modal_x_spell_asks_for_x_too() {
    supported("Fascination");
    for n in seats() {
        for tag in [KESS_CAST, YAWGMOTH_CAST] {
            let mut g = permitted(n, tag);
            let card = graveyard(&mut g, 0, "Fascination");
            let libraries: Vec<usize> = (0..n).map(|p| g.players[p].library.len()).collect();
            act(&mut g, Action::CastModal(card, 1));
            act(&mut g, Action::Amount(2));
            settle(&mut g);
            for p in 0..n {
                assert_eq!(g.players[p].library.len(), libraries[p] - 2);
            }
            assert_eq!(zone(&g, card), Zone::Exile);
        }
    }
}

// ------------------------------------------------------- and additional costs (CR 118.8, 601.2b)

/// Buyback is asked for once X is chosen, and paid with it.
#[test]
fn an_x_spell_may_be_bought_back() {
    supported("Fanning the Flames");
    for n in seats() {
        for buyback in [true, false] {
            for breach in [true, false] {
                let mut g = if breach { multi(n) } else { yawgmoth(n) };
                let flames = graveyard(&mut g, 0, "Fanning the Flames");
                let tapped = tapped_lands(&g, 0);
                if breach {
                    put(&mut g, 0, "Underworld Breach");
                    let others: Vec<ObjId> = (0..3).map(|_| graveyard(&mut g, 0, "Plains")).collect();
                    act(&mut g, Action::CastFromGraveyard(flames));
                    for x in others {
                        act(&mut g, Action::Pick(x));
                    }
                } else {
                    act(&mut g, Action::CastFromGraveyardAs(flames, YAWGMOTH_CAST));
                }
                act(&mut g, Action::Amount(2));
                assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(2)]);
                act(&mut g, Action::Mode(if buyback { 2 } else { 0 }));
                run(&mut g, pick(vec![Target::Player(n - 1)]));
                assert_eq!(g.players[n - 1].life, 38);
                assert_eq!(tapped_lands(&g, 0), tapped + if buyback { 7 } else { 4 });
                let to = match (buyback, breach) {
                    (true, _) => Zone::Hand,
                    (false, true) => Zone::Graveyard,
                    (false, false) => Zone::Exile,
                };
                assert_eq!(zone(&g, flames), to);
            }
        }
    }
}

/// Reshape: X, then which artifact is sacrificed.
#[test]
fn reshape_asks_for_x_and_the_artifact() {
    supported("Reshape");
    for n in seats() {
        for tag in [KESS_CAST, YAWGMOTH_CAST] {
            let mut g = permitted(n, tag);
            let reshape = graveyard(&mut g, 0, "Reshape");
            let overseer = g.add_card(0, cid("Steel Overseer"), Zone::Library);
            let cast = Action::CastFromGraveyardAs(reshape, tag);
            assert!(!can(&g, cast), "no artifact to sacrifice");
            let stone = put(&mut g, 0, "Mind Stone");
            let coat = put(&mut g, 0, "Coat of Arms");
            act(&mut g, cast);
            act(&mut g, Action::Amount(2));
            let mut offered = picked(&g);
            offered.sort_unstable_by_key(|x| x.0);
            assert_eq!(offered, vec![stone, coat]);
            act(&mut g, Action::Pick(coat));
            run(&mut g, take);
            assert_ne!(zone(&g, coat), Zone::Battlefield); // Yawgmoth's Will exiles it
            assert_eq!(zone(&g, stone), Zone::Battlefield);
            assert_eq!(zone(&g, overseer), Zone::Battlefield);
        }
    }
}

/// Comet Storm: X, then how many times it's kicked.
#[test]
fn comet_storm_asks_for_x_and_the_kicks() {
    supported("Comet Storm");
    for n in seats() {
        for tag in [KESS_CAST, YAWGMOTH_CAST] {
            let mut g = permitted(n, tag);
            let tapped = tapped_lands(&g, 0);
            let storm = graveyard(&mut g, 0, "Comet Storm");
            act(&mut g, Action::CastFromGraveyardAs(storm, tag));
            act(&mut g, Action::Amount(2));
            assert!(amounts(&g).starts_with(&[0, 1]));
            act(&mut g, Action::Amount(1));
            run(&mut g, pick(vec![Target::Player(n - 1), Target::Player(0)]));
            assert_eq!((g.players[n - 1].life, g.players[0].life), (38, 38));
            assert_eq!(tapped_lands(&g, 0), tapped + 5);
        }
    }
}

/// March of Swirling Mist: blue cards exiled from hand, {2} less for each.
#[test]
fn march_of_swirling_mist_exiles_blue_cards() {
    supported("March of Swirling Mist");
    for n in seats() {
        for tag in [KESS_CAST, YAWGMOTH_CAST] {
            let mut g = permitted(n, tag);
            let march = graveyard(&mut g, 0, "March of Swirling Mist");
            only_lands(&mut g, &["Island"]);
            let opt = hand(&mut g, 0, "Opt");
            let (a, b) = (
                put(&mut g, n - 1, "Grizzly Bears"),
                put(&mut g, n - 1, "Serra Angel"),
            );
            act(&mut g, Action::CastFromGraveyardAs(march, tag));
            assert_eq!(amounts(&g), vec![0, 1, 2]);
            act(&mut g, Action::Amount(2));
            assert_eq!(
                g.legal_actions(),
                vec![Action::Pick(opt)],
                "the Island pays {{U}}"
            );
            act(&mut g, Action::Pick(opt));
            run(&mut g, targets(vec![a, b]));
            assert_eq!(zone(&g, opt), Zone::Exile);
            for x in [a, b] {
                assert!(g.phased_out.iter().any(|e| e.0 == x));
            }
        }
    }
}

/// Offspring from Zinnia and casualty from Silverquill are asked for after X.
#[test]
fn additional_costs_other_cards_give_come_after_x() {
    supported("Zinnia, Valley's Voice");
    supported("Silverquill, the Disputant");
    for n in seats() {
        let mut g = multi(n);
        put(&mut g, 0, "Muldrotha, the Gravetide");
        put(&mut g, 0, "Zinnia, Valley's Voice");
        let horde = graveyard(&mut g, 0, "Hormagaunt Horde");
        act(&mut g, Action::CastFromGraveyardAs(horde, CREATURE_TYPE));
        act(&mut g, Action::Amount(1));
        act(&mut g, Action::Mode(2));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Hormagaunt Horde").len(), 1);
        assert_eq!((counters(&g, horde), tapped_lands(&g, 0)), (1, 4));

        let mut g = permitted(n, KESS_CAST);
        put(&mut g, 0, "Silverquill, the Disputant");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let stroke = graveyard(&mut g, 0, "Stroke of Genius");
        let q = n - 1;
        let cards = g.players[q].hand.len();
        act(&mut g, Action::CastFromGraveyardAs(stroke, KESS_CAST));
        act(&mut g, Action::Amount(1));
        act(&mut g, Action::Mode(1));
        act(&mut g, Action::Pick(bears));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(zone(&g, bears), Zone::Graveyard);
        assert_eq!(g.players[q].hand.len(), cards + 2, "the spell and its copy");
    }
}

// ------------------------------------------------ from hand: buyback and offspring (CR 601.2b)

/// Fanning the Flames from hand: X is in the action, then buyback is asked for.
#[test]
fn an_x_spell_from_hand_may_be_bought_back() {
    supported("Fanning the Flames");
    for n in seats() {
        for buyback in [true, false] {
            let mut g = multi(n);
            let flames = hand(&mut g, 0, "Fanning the Flames");
            act(&mut g, Action::CastX(flames, 2));
            assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(2)]);
            act(&mut g, Action::Mode(if buyback { 2 } else { 0 }));
            run(&mut g, pick(vec![Target::Player(n - 1)]));
            assert_eq!(g.players[n - 1].life, 38);
            assert_eq!(tapped_lands(&g, 0), if buyback { 7 } else { 4 });
            let to = if buyback { Zone::Hand } else { Zone::Graveyard };
            assert_eq!(zone(&g, flames), to);
        }
    }
}

/// With mana for X but not for buyback too, there is nothing to ask.
#[test]
fn buyback_that_cannot_be_paid_is_not_asked_for() {
    for n in seats() {
        let mut g = multi(n);
        only_lands(&mut g, &["Mountain"; 6]);
        let flames = hand(&mut g, 0, "Fanning the Flames");
        assert_eq!(xs(&g, flames), vec![0, 1, 2, 3, 4]);
        act(&mut g, Action::CastX(flames, 2));
        assert_eq!(zone(&g, flames), Zone::Stack);
        assert!(matches!(g.pending, Pending::ChooseTarget(0)));
        let mut g = multi(n);
        only_lands(&mut g, &["Mountain"; 6]);
        let flames = hand(&mut g, 0, "Fanning the Flames");
        act(&mut g, Action::CastX(flames, 1));
        assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(2)]);
    }
}

/// An {X} creature spell with Zinnia, from hand.
#[test]
fn zinnia_gives_an_x_creature_from_hand_offspring() {
    supported("Zinnia, Valley's Voice");
    supported("Hormagaunt Horde");
    for n in seats() {
        for offspring in [true, false] {
            let mut g = multi(n);
            put(&mut g, 0, "Zinnia, Valley's Voice");
            let horde = hand(&mut g, 0, "Hormagaunt Horde");
            act(&mut g, Action::CastX(horde, 2));
            assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(2)]);
            act(&mut g, Action::Mode(if offspring { 2 } else { 0 }));
            settle(&mut g);
            assert_eq!((zone(&g, horde), counters(&g, horde)), (Zone::Battlefield, 2));
            let copies = tokens(&g, 0, "Hormagaunt Horde").len();
            assert_eq!(copies, usize::from(offspring));
            assert_eq!(tapped_lands(&g, 0), if offspring { 5 } else { 3 });
        }
    }
}

/// And a commander with {X}, from the command zone.
#[test]
fn zinnia_gives_an_x_commander_offspring() {
    supported("The Master of Keys");
    for n in seats() {
        let mut g = game_led_by(n, 5, "The Master of Keys");
        put(&mut g, 0, "Zinnia, Valley's Voice");
        let keys = *g.players[0].command.first().expect("the commander");
        act(&mut g, Action::CastX(keys, 1));
        assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(2)]);
        act(&mut g, Action::Mode(2));
        assert_eq!(zone(&g, keys), Zone::Stack);
        assert_eq!(tapped_lands(&g, 0), 6);
    }
}

/// An {X} spell with no such cost is cast at once, as before: no question, the same mana. Another
/// player's Zinnia gives it nothing.
#[test]
fn an_x_spell_without_such_a_cost_is_cast_as_before() {
    for n in seats() {
        for (name, cost) in [
            ("Stroke of Genius", 5),
            ("Hormagaunt Horde", 3),
            ("Meteor Blast", 5),
        ] {
            supported(name);
            let mut g = multi(n);
            put(&mut g, n - 1, "Zinnia, Valley's Voice");
            let c = hand(&mut g, 0, name);
            act(&mut g, Action::CastX(c, 2));
            assert_eq!(zone(&g, c), Zone::Stack, "{name}");
            assert!(g.decision.is_none(), "{name}");
            assert!(!can(&g, Action::Mode(0)), "{name}");
            if name == "Hormagaunt Horde" {
                assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
            } else {
                assert!(matches!(g.pending, Pending::ChooseTarget(0)), "{name}");
            }
            settle(&mut g);
            assert_eq!(tapped_lands(&g, 0), cost, "{name}");
        }
    }
}

/// The X offered for `c`, cast by `Action::CastX`.
fn xs(g: &Game, c: ObjId) -> Vec<u8> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::CastX(x, n) if x == c => Some(n),
            _ => None,
        })
        .collect()
}
