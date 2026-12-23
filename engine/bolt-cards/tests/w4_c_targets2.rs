//! Cards push 4, core lane targets2. Scripts in src/scripts/w4_c_targets2.rs. The unchanged-game
//! tests of the hooks it shares with lane targets are in bolt-core/tests/w4c_targets.rs. Helpers from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::rng::Rng;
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

/// Answers the first target offered of `want`; when none is, stops choosing (else the first legal
/// action).
fn choose(want: &[ObjId]) -> impl FnMut(&Game) -> Action {
    let want: Vec<Action> = want.iter().map(|&x| target(x)).collect();
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .copied()
            .find(|a| l.contains(a))
            .unwrap_or_else(|| no_or_first(g))
    }
}

fn target(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn on_field(g: &Game, xs: &[ObjId]) -> Vec<bool> {
    xs.iter().map(|&x| zone(g, x) == Zone::Battlefield).collect()
}

/// Passes until the next target choice.
fn to_targets(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
}

/// `p`'s library now has `name` on top.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn at(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

/// The +1/+1 counters on each.
fn counters(g: &Game, xs: &[ObjId]) -> Vec<i32> {
    xs.iter().map(|&x| g.objects[x.0 as usize].counters).collect()
}

fn damage(g: &Game, xs: &[ObjId]) -> Vec<i32> {
    xs.iter().map(|&x| g.objects[x.0 as usize].damage).collect()
}

/// `x` is `p`'s commander.
fn commander(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = put(g, p, name);
    g.commanders[p] = Some(id);
    id
}

/// Both numbers of seats a card is tested at, with the opponent it's used on.
fn tables() -> [(Game, usize); 2] {
    [(game2(), 1), (multi(4), 2)]
}

/// Passes until a decision is asked.
fn to_decision(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::Decide(_)));
}

/// The next coin is won (0) or lost (1).
fn coin(g: &mut Game, side: usize) {
    let seed = (0..1000u64).find(|&s| Rng::new(s).below(2) == side);
    g.w3cg_seed(seed.expect("a seed for this coin"));
}

/// `who` attacks seat `q`.
fn attack(g: &mut Game, who: ObjId, q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let one = Action::AttackPlayer(who, q);
    let a = if g.legal_actions().contains(&one) {
        one
    } else {
        Action::Attack(who)
    };
    act(g, a);
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
}

fn block(g: &mut Game, blocker: ObjId, attacker: ObjId) {
    advance(g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(g, Action::Block { blocker, attacker });
    while matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(g, Action::FinishBlocks);
    }
}

#[test]
fn every_lane_w4_c_targets2_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_TARGETS2_SCRIPTED {
        supported(name);
    }
}

// ---- target tests ----

#[test]
fn krile_baldesion_returns_a_creature_of_the_same_mana_value_once() {
    for (mut g, q) in tables() {
        put(&mut g, 0, "Krile Baldesion");
        let elf = graveyard(&mut g, 0, "Llanowar Elves"); // 1
        let elf2 = graveyard(&mut g, 0, "Elvish Mystic"); // 1
        let bear = graveyard(&mut g, 0, "Grizzly Bears"); // 2
        graveyard(&mut g, q, "Llanowar Elves");
        let bolts = [0; 2].map(|_| hand(&mut g, 0, "Lightning Bolt"));
        act(&mut g, Action::Cast(bolts[0]));
        act(&mut g, at(q));
        assert_eq!(object_targets(&g), [elf, elf2], "mana value 1, your graveyard");
        act(&mut g, target(elf));
        run(&mut g, yes_or_first);
        assert_eq!((zone(&g, elf), zone(&g, bear)), (Zone::Hand, Zone::Graveyard));
        act(&mut g, Action::Cast(bolts[1]));
        act(&mut g, at(q));
        assert_eq!(g.pending, Pending::Priority(0), "it doesn't trigger (CR 603.2h)");
        assert_eq!(g.items.len(), 1);
        run(&mut g, yes_or_first);
        assert_eq!(zone(&g, elf2), Zone::Graveyard, "only once each turn");
    }
}

#[test]
fn do_this_only_once_each_turn_doesnt_trigger_again_that_turn() {
    // CR 603.2h: "This ability triggers only if its source's controller has not yet taken the
    // indicated action that turn."
    for name in ["Cosmic Crucible", "G'raha Tia, Scion Reborn"] {
        for (mut g, _) in tables() {
            let n = g.n_players() as u32;
            put(&mut g, 0, name);
            let cast = |g: &mut Game, on_stack: usize, take: bool| {
                let stone = hand(g, 0, "Mind Stone");
                act(g, Action::Cast(stone));
                assert_eq!(g.items.len(), on_stack, "{name}, {n} seats, turn {}", g.turn);
                run(g, if take { yes_or_first } else { no_or_first });
            };
            cast(&mut g, 2, false); // declined: not taken yet
            cast(&mut g, 2, true);
            cast(&mut g, 1, true);
            turn_of(&mut g, 3 + n, 0);
            cast(&mut g, 2, true);
        }
    }
}

#[test]
fn krile_baldesion_may_decline_and_do_it_later() {
    let mut g = game2();
    put(&mut g, 0, "Krile Baldesion");
    let elf = graveyard(&mut g, 0, "Llanowar Elves");
    let bolts = [0; 2].map(|_| hand(&mut g, 0, "Lightning Bolt"));
    let ring = hand(&mut g, 0, "Mind Stone");
    for (bolt, back) in [(bolts[0], Zone::Graveyard), (bolts[1], Zone::Hand)] {
        act(&mut g, Action::Cast(bolt));
        act(&mut g, at(1));
        run(&mut g, |g| {
            if back == Zone::Hand {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(zone(&g, elf), back);
    }
    act(&mut g, Action::Cast(ring));
    settle(&mut g);
    assert_eq!(zone(&g, ring), Zone::Battlefield, "nothing with mana value 2");
}

#[test]
fn tato_farmer_gets_rad_and_plants_a_milled_land() {
    for (mut g, q) in tables() {
        let farmer = put(&mut g, 0, "Tato Farmer");
        let old = graveyard(&mut g, 0, "Forest");
        assert!(!g.legal_actions().contains(&Action::Activate(farmer, 0)));
        let land = on_top(&mut g, q, "Forest");
        let scour = hand(&mut g, 0, "Thought Scour");
        cast_with(&mut g, scour, pick(vec![Target::Player(q)]));
        assert_eq!(
            (zone(&g, land), zone(&g, old)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        act(&mut g, Action::Activate(farmer, 0));
        assert!(object_targets(&g).contains(&land), "in any graveyard");
        assert!(!object_targets(&g).contains(&old), "not milled this turn");
        act(&mut g, target(land));
        run(&mut g, yes_or_first);
        let o = &g.objects[land.0 as usize];
        assert_eq!((o.zone, o.tapped, o.controller), (Zone::Battlefield, true, 0));
        assert_eq!(g.t8.rad[0].0, 2, "landfall");
        assert_eq!(g.t8.rad[q].0, 0);
    }
}

#[test]
fn tato_farmer_doesnt_take_a_milled_land_that_came_back_from_the_battlefield() {
    // CR 400.7: put into the graveyard from the battlefield, it's a new object that wasn't milled.
    for (mut g, q) in tables() {
        let farmer = put(&mut g, 0, "Tato Farmer");
        let plains = on_top(&mut g, q, "Plains");
        let wilds = on_top(&mut g, q, "Evolving Wilds");
        let scour = hand(&mut g, 0, "Thought Scour");
        cast_with(&mut g, scour, pick(vec![Target::Player(q)]));
        act(&mut g, Action::Activate(farmer, 0));
        act(&mut g, target(wilds));
        run(&mut g, no_or_first);
        assert_eq!(zone(&g, wilds), Zone::Battlefield);
        for x in [farmer, wilds] {
            g.objects[x.0 as usize].tapped = false;
        }
        act(&mut g, Action::Activate(wilds, 0));
        run(&mut g, no_or_first);
        assert_eq!(
            (zone(&g, wilds), zone(&g, plains)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        act(&mut g, Action::Activate(farmer, 0));
        assert_eq!(object_targets(&g), [plains], "milled and not moved since");
    }
}

/// A bear with the Plasma Caster attacks and an angel blocks it, with a second creature waiting.
fn plasma(mut g: Game, q: usize) -> (Game, ObjId, ObjId, ObjId, ObjId) {
    let caster = put(&mut g, 0, "Plasma Caster");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let blocker = put(&mut g, q, "Serra Angel");
    let idle = put(&mut g, q, "Serra Angel");
    let zcc = g.objects[bear.0 as usize].zcc;
    g.objects[caster.0 as usize].attached_to = Some((bear, zcc));
    assert_eq!((g.power(bear), g.toughness(bear)), (3, 3));
    attack(&mut g, bear, q);
    settle(&mut g);
    assert_eq!(g.players[0].energy, 2);
    assert!(
        !g.legal_actions().contains(&Action::Activate(caster, 0)),
        "no blocker"
    );
    block(&mut g, blocker, bear);
    (g, caster, bear, blocker, idle)
}

#[test]
fn plasma_caster_exiles_or_burns_a_blocker() {
    for side in [0, 1] {
        for (g, q) in tables() {
            let (mut g, caster, _, blocker, _) = plasma(g, q);
            act(&mut g, Action::Activate(caster, 0));
            assert_eq!(object_targets(&g), [blocker]);
            act(&mut g, target(blocker));
            assert_eq!(g.players[0].energy, 0);
            coin(&mut g, side);
            settle(&mut g);
            let won = side == 0;
            assert_eq!(zone(&g, blocker) == Zone::Exile, won);
            assert_eq!(damage(&g, &[blocker]), [i32::from(!won)]);
        }
    }
}

#[test]
fn plasma_caster_still_works_once_it_has_moved() {
    let (mut g, caster, _, blocker, _) = plasma(game2(), 1);
    let other = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(caster, 0));
    act(&mut g, target(blocker));
    let zcc = g.objects[other.0 as usize].zcc;
    g.objects[caster.0 as usize].attached_to = Some((other, zcc));
    coin(&mut g, 0);
    settle(&mut g);
    assert_eq!(
        zone(&g, blocker),
        Zone::Exile,
        "it blocks the creature that was equipped"
    );
}

/// Casts Heliod's Intervention in `mode` with this X, up to its first target.
fn intervention(g: &mut Game, mode: u8, x: u8) -> ObjId {
    let c = hand(g, 0, "Heliod's Intervention");
    act(g, Action::CastModal(c, mode));
    act(g, Action::Amount(x));
    c
}

#[test]
fn heliods_intervention_destroys_exactly_x() {
    for (mut g, q) in tables() {
        let ring = put(&mut g, q, "Sol Ring");
        let anthem = put(&mut g, q, "Glorious Anthem");
        let mine = put(&mut g, 0, "Mind Stone");
        put(&mut g, q, "Grizzly Bears");
        intervention(&mut g, 0, 2);
        assert_eq!(object_targets(&g).len(), 3);
        assert!(!g.legal_actions().contains(&Action::No), "exactly X");
        act(&mut g, target(ring));
        assert!(!g.legal_actions().contains(&Action::No), "exactly X");
        act(&mut g, target(anthem));
        assert!(matches!(g.pending, Pending::Priority(_)), "X are chosen");
        settle(&mut g);
        assert_eq!(on_field(&g, &[ring, anthem, mine]), [false, false, true]);
    }
}

#[test]
fn heliods_intervention_offers_only_an_x_with_enough_targets() {
    let mut g = game2();
    put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Heliod's Intervention");
    act(&mut g, Action::CastModal(c, 0));
    assert_eq!(g.legal_actions(), [Action::Amount(0), Action::Amount(1)]);
}

#[test]
fn heliods_intervention_gives_twice_x_life() {
    for (mut g, q) in tables() {
        intervention(&mut g, 1, 3);
        act(&mut g, at(q));
        settle(&mut g);
        assert_eq!(life(&g)[q], 46);
        assert_eq!(life(&g)[0], 40);
    }
}

#[test]
fn midnight_arsonist_destroys_up_to_one_for_each_vampire() {
    for (mut g, q) in tables() {
        put(&mut g, 0, "Vampire Nighthawk");
        let blade = put(&mut g, q, "Bonesplitter");
        let boots = put(&mut g, q, "Swiftfoot Boots");
        let cloak = put(&mut g, 0, "Whispersilk Cloak");
        let mana = ["Sol Ring", "Mind Stone", "Caged Sun"].map(|n| put(&mut g, q, n));
        let c = hand(&mut g, 0, "Midnight Arsonist");
        act(&mut g, Action::Cast(c));
        to_targets(&mut g);
        let offered = object_targets(&g);
        assert_eq!(offered.len(), 3, "without mana abilities, triggered ones too");
        assert!(mana.iter().all(|m| !offered.contains(m)));
        act(&mut g, target(blade));
        act(&mut g, target(boots));
        assert_eq!(object_targets(&g), [], "two Vampires, itself included");
        run(&mut g, no_or_first);
        assert_eq!(on_field(&g, &[blade, boots, cloak]), [false, false, true]);
    }
}

#[test]
fn midnight_arsonist_may_destroy_nothing() {
    let mut g = game2();
    let blade = put(&mut g, 1, "Bonesplitter");
    let c = hand(&mut g, 0, "Midnight Arsonist");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(on_field(&g, &[c, blade]), [true, true]);
}

#[test]
fn dimension_x_pizzasaur_grows_then_destroys() {
    for (mut g, q) in tables() {
        let mine = put(&mut g, 0, "Grizzly Bears");
        g.objects[mine.0 as usize].counters = 1;
        let small = put(&mut g, q, "Vampire Nighthawk"); // 3
        let big = put(&mut g, q, "Serra Angel"); // 5
        let c = hand(&mut g, 0, "Dimension X Pizzasaur");
        act(&mut g, Action::Cast(c));
        to_targets(&mut g);
        act(&mut g, target(mine));
        to_targets(&mut g);
        assert_eq!(counters(&g, &[mine]), [3]);
        let offered = object_targets(&g);
        assert!(
            offered.contains(&small) && !offered.contains(&big),
            "three counters"
        );
        assert!(g.legal_actions().contains(&Action::No), "up to one");
        act(&mut g, target(small));
        settle(&mut g);
        assert_eq!(on_field(&g, &[small, big]), [false, true]);
    }
}

#[test]
fn dimension_x_pizzasaur_is_eaten() {
    for (mut g, _) in tables() {
        let c = put(&mut g, 0, "Dimension X Pizzasaur");
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        assert_eq!(zone(&g, c), Zone::Graveyard);
        let l = life(&g);
        assert_eq!(l[0], 43);
        assert!(l[1..].iter().all(|&x| x == 37), "each opponent: {l:?}");
    }
}

#[test]
fn fiery_justice_divides_five_and_gives_five() {
    for (mut g, q) in tables() {
        let angel = put(&mut g, q, "Serra Angel");
        let bear = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Fiery Justice");
        act(&mut g, Action::Cast(c));
        assert!(!g.legal_actions().contains(&at(0)), "an opponent gains the life");
        act(&mut g, at(q));
        act(&mut g, target(angel));
        act(&mut g, target(bear));
        act(&mut g, Action::No);
        act(&mut g, Action::Amount(4));
        settle(&mut g);
        assert_eq!(on_field(&g, &[angel]), [false]);
        assert_eq!(damage(&g, &[bear]), [1]);
        assert_eq!(life(&g)[q], 45);
        assert_eq!(life(&g)[0], 40);
    }
}

#[test]
fn fiery_justice_can_burn_the_opponent_who_gains_life() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fiery Justice");
    act(&mut g, Action::Cast(c));
    act(&mut g, at(1));
    assert!(
        g.legal_actions().contains(&at(1)),
        "another \"target\" (CR 115.3)"
    );
    act(&mut g, at(1));
    assert!(!g.legal_actions().contains(&at(1)), "but once for this one");
    act(&mut g, target(bear));
    act(&mut g, Action::No);
    act(&mut g, Action::Amount(3));
    settle(&mut g);
    assert_eq!(life(&g), [40, 42]);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

#[test]
fn spurnmage_advocate_returns_two_from_one_graveyard() {
    let mut g = multi(4);
    let advocate = put(&mut g, 2, "Spurnmage Advocate");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let idle = put(&mut g, 0, "Serra Angel");
    let cards = ["Sol Ring", "Mind Stone", "Forest"].map(|n| graveyard(&mut g, 0, n));
    let lone = graveyard(&mut g, 1, "Sol Ring");
    let own = [0; 2].map(|_| graveyard(&mut g, 2, "Sol Ring"));
    attack(&mut g, bear, 2);
    advance(&mut g, |g| g.pending == Pending::Priority(2));
    act(&mut g, Action::Activate(advocate, 0));
    let offered = object_targets(&g);
    assert!(cards.iter().all(|c| offered.contains(c)));
    assert!(!offered.contains(&lone), "no second card in that graveyard");
    assert!(!offered.contains(&own[0]), "an opponent's");
    act(&mut g, target(cards[0]));
    assert_eq!(object_targets(&g), [cards[1], cards[2]], "the same graveyard");
    act(&mut g, target(cards[2]));
    assert_eq!(object_targets(&g), [bear]);
    act(&mut g, target(bear));
    settle(&mut g);
    let zones = cards.map(|c| zone(&g, c));
    assert_eq!(zones, [Zone::Hand, Zone::Graveyard, Zone::Hand]);
    assert_eq!(on_field(&g, &[bear, idle]), [false, true]);
}

#[test]
fn spurnmage_advocate_needs_two_cards_and_an_attacker() {
    let mut g = game2();
    let advocate = put(&mut g, 1, "Spurnmage Advocate");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let first = graveyard(&mut g, 0, "Sol Ring");
    attack(&mut g, bear, 1);
    advance(&mut g, |g| g.pending == Pending::Priority(1));
    let ability = Action::Activate(advocate, 0);
    assert!(!g.legal_actions().contains(&ability), "one card");
    let second = graveyard(&mut g, 0, "Mind Stone");
    assert!(g.legal_actions().contains(&ability));
    act(&mut g, ability);
    act(&mut g, target(first));
    act(&mut g, target(second));
    act(&mut g, target(bear));
    settle(&mut g);
    assert_eq!((zone(&g, first), zone(&g, second)), (Zone::Hand, Zone::Hand));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

#[test]
fn witchs_clinic_gives_any_commander_lifelink() {
    for (mut g, q) in tables() {
        let clinic = put(&mut g, 0, "Witch's Clinic");
        put(&mut g, 0, "Grizzly Bears");
        assert!(!g.legal_actions().contains(&Action::Activate(clinic, 0)));
        let mine = commander(&mut g, 0, "Serra Angel");
        let theirs = commander(&mut g, q, "Serra Angel");
        act(&mut g, Action::Activate(clinic, 0));
        assert_eq!(object_targets(&g), [mine, theirs]);
        act(&mut g, target(mine));
        settle(&mut g);
        attack(&mut g, mine, q);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!((life(&g)[0], life(&g)[q]), (44, 36));
    }
}

#[test]
fn forge_of_heroes_counts_by_type() {
    for (mut g, q) in tables() {
        let forge = put(&mut g, 0, "Forge of Heroes");
        let old = commander(&mut g, 0, "Serra Angel");
        assert!(
            !g.legal_actions().contains(&Action::Activate(forge, 0)),
            "since before"
        );
        let new = commander(&mut g, q, "Serra Angel");
        g.objects[new.0 as usize].entered_turn = g.turn;
        act(&mut g, Action::Activate(forge, 0));
        assert_eq!(object_targets(&g), [new]);
        act(&mut g, target(new));
        settle(&mut g);
        assert_eq!(counters(&g, &[old, new]), [0, 1]);
        assert_eq!(g.objects[new.0 as usize].loyalty, 0);
    }
}

#[test]
fn forge_of_heroes_on_a_planeswalker_commander() {
    let mut g = game2();
    let forge = put(&mut g, 0, "Forge of Heroes");
    let szat = commander(&mut g, 0, "Tevesh Szat, Doom of Fools");
    g.objects[szat.0 as usize].entered_turn = g.turn;
    let before = g.objects[szat.0 as usize].loyalty;
    act(&mut g, Action::Activate(forge, 0));
    act(&mut g, target(szat));
    settle(&mut g);
    assert_eq!(g.objects[szat.0 as usize].loyalty, before + 1);
    assert_eq!(counters(&g, &[szat]), [0], "not a creature");
}

#[test]
fn suffer_the_past_drains_for_each_card() {
    for (mut g, q) in tables() {
        let cards = ["Sol Ring", "Mind Stone", "Forest"].map(|n| graveyard(&mut g, q, n));
        graveyard(&mut g, 0, "Sol Ring");
        let c = hand(&mut g, 0, "Suffer the Past");
        act(&mut g, Action::CastX(c, 2));
        assert_eq!(g.legal_actions(), [at(q)], "two cards must be there");
        act(&mut g, at(q));
        assert_eq!(object_targets(&g), cards);
        act(&mut g, target(cards[0]));
        assert!(!g.legal_actions().contains(&Action::No), "exactly X");
        act(&mut g, target(cards[2]));
        settle(&mut g);
        let zones = cards.map(|c| zone(&g, c));
        assert_eq!(zones, [Zone::Exile, Zone::Graveyard, Zone::Exile]);
        assert_eq!((life(&g)[0], life(&g)[q]), (42, 38));
    }
}

#[test]
fn suffer_the_past_offers_only_an_x_with_enough_cards() {
    let mut g = game2();
    graveyard(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Suffer the Past");
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastX(c, 0)) && l.contains(&Action::CastX(c, 1)));
    assert!(!l.contains(&Action::CastX(c, 2)));
}

#[test]
fn suffer_the_past_counts_only_the_cards_it_exiles() {
    let mut g = game2();
    let cards = [0; 2].map(|_| graveyard(&mut g, 1, "Sol Ring"));
    let c = hand(&mut g, 0, "Suffer the Past");
    act(&mut g, Action::CastX(c, 2));
    act(&mut g, at(1));
    act(&mut g, target(cards[0]));
    act(&mut g, target(cards[1]));
    g.objects[cards[0].0 as usize].zcc += 1; // it left the graveyard and came back
    settle(&mut g);
    assert_eq!(
        (zone(&g, cards[0]), zone(&g, cards[1])),
        (Zone::Graveyard, Zone::Exile)
    );
    assert_eq!(life(&g), [41, 39]);
}

#[test]
fn smelting_vat_reveals_up_to_two_within_the_total() {
    for (mut g, q) in tables() {
        let vat = put(&mut g, 0, "Smelting Vat");
        let ingot = put(&mut g, 0, "Darksteel Ingot"); // 3
        let theirs = put(&mut g, q, "Sol Ring");
        let deep = on_top(&mut g, 0, "Sol Ring");
        for _ in 0..2 {
            on_top(&mut g, 0, "Plains");
        }
        let ring = on_top(&mut g, 0, "Sol Ring"); // 1
        let stone = on_top(&mut g, 0, "Mind Stone"); // 2
        let boots = on_top(&mut g, 0, "Swiftfoot Boots"); // 2
        let sun = on_top(&mut g, 0, "Caged Sun"); // 6
        let thopter = on_top(&mut g, 0, "Ornithopter"); // a creature
        on_top(&mut g, 0, "Glorious Anthem"); // the eighth card down is a Plains
        let l = g.legal_actions();
        assert!(
            !l.contains(&Action::ActivateWith(vat, 0, vat)),
            "ANOTHER artifact"
        );
        assert!(!l.contains(&Action::ActivateWith(vat, 0, theirs)));
        act(&mut g, Action::ActivateWith(vat, 0, ingot));
        assert_eq!(zone(&g, ingot), Zone::Graveyard);
        to_decision(&mut g);
        let l = g.legal_actions();
        assert!([ring, stone, boots].iter().all(|&c| l.contains(&Action::Pick(c))));
        assert!([deep, sun, thopter]
            .iter()
            .all(|&c| !l.contains(&Action::Pick(c))));
        assert!(l.contains(&Action::No), "up to two");
        act(&mut g, Action::Pick(stone));
        let l = g.legal_actions();
        assert!(
            l.contains(&Action::Pick(ring)) && !l.contains(&Action::Pick(boots)),
            "3 in total"
        );
        act(&mut g, Action::Pick(ring));
        settle(&mut g);
        assert_eq!(on_field(&g, &[stone, ring]), [true, true]);
        assert!([boots, sun, thopter, deep]
            .iter()
            .all(|&c| zone(&g, c) == Zone::Library));
        assert_eq!(
            *g.players[0].library.last().unwrap(),
            deep,
            "the rest on the bottom"
        );
    }
}

#[test]
fn curse_of_the_swine_turns_x_creatures_into_boars() {
    for (mut g, q) in tables() {
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs = [0; 3].map(|_| put(&mut g, q, "Serra Angel"));
        let c = hand(&mut g, 0, "Curse of the Swine");
        act(&mut g, Action::CastX(c, 3));
        act(&mut g, target(mine));
        act(&mut g, target(theirs[0]));
        assert!(!g.legal_actions().contains(&Action::No), "exactly X");
        act(&mut g, target(theirs[1]));
        settle(&mut g);
        assert!([mine, theirs[0], theirs[1]]
            .iter()
            .all(|&x| zone(&g, x) == Zone::Exile));
        assert_eq!(on_field(&g, &[theirs[2]]), [true]);
        let boars = (0..g.n_players()).map(|p| tokens(&g, p, "Boar").len());
        let want = (0..g.n_players()).map(|p| {
            if p == 0 {
                1
            } else if p == q {
                2
            } else {
                0
            }
        });
        assert_eq!(boars.collect::<Vec<_>>(), want.collect::<Vec<_>>());
        let boar = tokens(&g, q, "Boar")[0];
        assert_eq!((g.power(boar), g.toughness(boar)), (2, 2));
        assert_eq!(g.colors_of(boar), [false, false, false, false, true]);
    }
}

#[test]
fn curse_of_the_swine_exiles_tokens_too() {
    for (mut g, q) in tables() {
        put(&mut g, q, "Grizzly Bears");
        let first = hand(&mut g, 0, "Curse of the Swine");
        let second = hand(&mut g, 0, "Curse of the Swine");
        act(&mut g, Action::CastX(first, 1));
        settle(&mut g);
        let boar = tokens(&g, q, "Boar");
        assert_eq!(boar.len(), 1);
        assert!(
            !g.legal_actions().contains(&Action::CastX(second, 2)),
            "one creature"
        );
        act(&mut g, Action::CastX(second, 1));
        settle(&mut g);
        let next = tokens(&g, q, "Boar");
        assert_eq!(next.len(), 1);
        assert_ne!(next, boar, "a new Boar for the one exiled");
    }
}

/// Guff Rewrites History at `n` seats, each with one creature it can target. The libraries are all
/// Plains, so the creature shuffled away is the only nonland card in one.
fn guff(n: usize) -> (Game, ObjId, Vec<ObjId>) {
    let mut g = multi(n);
    let lost = (0..n).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    for p in 0..n {
        put(&mut g, p, "Glorious Anthem");
    }
    let c = hand(&mut g, 0, "Guff Rewrites History");
    (g, c, lost)
}

#[test]
fn guff_rewrites_history_shuffles_and_casts_in_turn_order() {
    for n in [2, 4] {
        let (mut g, c, lost) = guff(n);
        act(&mut g, Action::Cast(c));
        for _ in 0..n {
            let offered = object_targets(&g);
            assert!(
                !offered.is_empty() && offered.iter().all(|x| lost.contains(x)),
                "{offered:?}"
            );
            assert!(!g.legal_actions().contains(&Action::No), "one for each player");
            act(&mut g, target(offered[0]));
        }
        let mut asked = Vec::new();
        for _ in 0..n * 4 {
            match g.pending {
                Pending::FreeCast(p) => {
                    asked.push(p);
                    // Each library is Plains but for the Bears: the only nonland card.
                    assert!(g.legal_actions().contains(&Action::Cast(lost[p])), "seat {p}");
                    act(
                        &mut g,
                        if p == 0 {
                            Action::PassPriority
                        } else {
                            Action::Cast(lost[p])
                        },
                    );
                }
                Pending::Priority(_) if asked.len() < n => act(&mut g, Action::PassPriority),
                _ => break,
            }
        }
        assert_eq!(asked, (0..n).collect::<Vec<_>>());
        assert_eq!(g.items.len(), n - 1, "the spells are on the stack");
        assert_eq!(zone(&g, lost[0]), Zone::Exile, "not cast: it stays exiled");
        settle(&mut g);
        for p in 1..n {
            assert_eq!(
                (zone(&g, lost[p]), g.objects[lost[p].0 as usize].controller),
                (Zone::Battlefield, p)
            );
        }
        for p in 0..n {
            let exiled = g.exile.iter().filter(|&&x| g.objects[x.0 as usize].owner == p);
            let want = usize::from(p == 0);
            assert_eq!(exiled.count(), want, "the lands went to the bottom");
        }
    }
}

#[test]
fn guff_rewrites_history_skips_a_player_without_a_permanent() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 1, "Glorious Anthem");
    let c = hand(&mut g, 0, "Guff Rewrites History");
    let before: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    act(&mut g, Action::Cast(c));
    act(&mut g, target(mine));
    assert_eq!(object_targets(&g), [theirs]);
    act(&mut g, target(theirs));
    let mut asked = Vec::new();
    while asked.len() < 2 {
        if let Pending::FreeCast(p) = g.pending {
            asked.push(p);
        }
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(asked, [0, 2]);
    let after: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    assert_eq!(after, before);
    assert_eq!((zone(&g, mine), zone(&g, theirs)), (Zone::Exile, Zone::Exile));
}

#[test]
fn guff_rewrites_history_finds_a_card_and_not_the_token_shuffled_in() {
    // CR 111.8: "A token that has left the battlefield can't move to another zone".
    for n in [2, 4] {
        for seed in 0..10 {
            let (mut g, q) = (multi(n), n - 1);
            let mine = put(&mut g, 0, "Grizzly Bears");
            let theirs = put(&mut g, q, "Grizzly Bears");
            let curse = hand(&mut g, 0, "Curse of the Swine");
            act(&mut g, Action::CastX(curse, 1));
            act(&mut g, target(theirs));
            settle(&mut g);
            let boar = tokens(&g, q, "Boar")[0];
            let angel = on_top(&mut g, q, "Serra Angel");
            let guff = hand(&mut g, 0, "Guff Rewrites History");
            g.w3cg_seed(seed);
            act(&mut g, Action::Cast(guff));
            act(&mut g, target(mine));
            act(&mut g, target(boar));
            advance(&mut g, |g| g.pending == Pending::FreeCast(0));
            act(&mut g, Action::PassPriority);
            assert_eq!(g.pending, Pending::FreeCast(q), "{n} seats, seed {seed}");
            assert_eq!(
                g.legal_actions(),
                [Action::PassPriority, Action::Cast(angel)],
                "{n} seats, seed {seed}"
            );
            assert!(!g.players[q].library.contains(&boar) && !g.exile.contains(&boar));
            act(&mut g, Action::Cast(angel));
            settle(&mut g);
            assert_eq!(on_field(&g, &[angel, boar]), [true, false]);
        }
    }
}

#[test]
fn guff_rewrites_history_goes_on_when_a_player_concedes_in_their_window() {
    // With two players conceding ends the game.
    for quitter in 0..4 {
        let (mut g, c, lost) = guff(4);
        act(&mut g, Action::Cast(c));
        for x in &lost {
            act(&mut g, target(*x));
        }
        advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(_)));
        for p in 0..4 {
            assert_eq!(g.pending, Pending::FreeCast(p), "seat {quitter} concedes");
            if p == quitter {
                g.concede(p);
            } else {
                act(&mut g, Action::Cast(lost[p]));
            }
        }
        assert_eq!(g.items.len(), 3, "the others' spells");
        while !g.items.is_empty() {
            assert!(
                matches!(g.pending, Pending::Priority(_)),
                "no window is left over: {:?}",
                g.pending
            );
            act(&mut g, Action::PassPriority);
        }
        for p in (0..4).filter(|&p| p != quitter) {
            assert_eq!(zone(&g, lost[p]), Zone::Battlefield, "seat {p}'s");
        }
    }
}

#[test]
fn guff_rewrites_history_skips_a_target_that_became_illegal() {
    // CR 608.2b: it isn't shuffled away, and its controller had none "of those permanents".
    for n in [2, 4] {
        let (mut g, c, lost) = guff(n);
        let q = n - 1;
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(c));
        for x in &lost {
            act(&mut g, target(*x));
        }
        act(&mut g, Action::Cast(bolt));
        act(&mut g, target(lost[q]));
        let mut asked = Vec::new();
        while asked.len() < n - 1 {
            if let Pending::FreeCast(p) = g.pending {
                asked.push(p);
            }
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(asked, (0..q).collect::<Vec<_>>());
        assert_eq!(g.pending, Pending::Priority(0));
        assert_eq!(zone(&g, lost[q]), Zone::Graveyard);
        assert!(g.exile.iter().all(|&x| g.objects[x.0 as usize].owner != q));
    }
}

// ---- distributed counters ----

#[test]
fn groves_bounty_distributes_x() {
    for (mut g, q) in tables() {
        let bears = [0; 2].map(|_| put(&mut g, 0, "Grizzly Bears"));
        let theirs = put(&mut g, q, "Grizzly Bears");
        let c = hand(&mut g, 0, "Elusive Otter // Grove's Bounty");
        act(&mut g, Action::CastOmen(c));
        act(&mut g, Action::Amount(3));
        assert_eq!(object_targets(&g), bears, "creatures you control");
        act(&mut g, target(bears[0]));
        act(&mut g, target(bears[1]));
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Amount(2)) {
                Action::Amount(2)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(counters(&g, &[bears[0], bears[1], theirs]), [2, 1, 0]);
        assert_eq!(zone(&g, c), Zone::Exile, "on an adventure");
    }
}

#[test]
fn elusive_otter_has_prowess_and_dodges_smaller_blockers() {
    for (mut g, q) in tables() {
        let otter = put(&mut g, 0, "Elusive Otter // Grove's Bounty");
        let elf = put(&mut g, q, "Llanowar Elves");
        let bear = put(&mut g, q, "Grizzly Bears");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![Target::Player(q)]));
        assert_eq!(g.power(otter), 2, "prowess");
        attack(&mut g, otter, q);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
        let l = g.legal_actions();
        let by = |blocker| Action::Block {
            blocker,
            attacker: otter,
        };
        assert!(l.contains(&by(bear)) && !l.contains(&by(elf)));
    }
}

#[test]
fn numa_pays_twice_x_for_elves() {
    for (mut g, q) in tables() {
        let numa = put(&mut g, 0, "Numa, Joraga Chieftain");
        let elf = put(&mut g, q, "Llanowar Elves");
        let bear = put(&mut g, 0, "Grizzly Bears");
        to_decision(&mut g);
        assert_eq!(g.step, Step::BeginCombat);
        let l = g.legal_actions();
        assert!(l.contains(&Action::Amount(0)) && l.contains(&Action::Amount(12)));
        assert!(!l.contains(&Action::Amount(13)), "25 lands");
        act(&mut g, Action::Amount(3));
        let untapped = g.permanents(0).filter(|&x| !g.objects[x.0 as usize].tapped);
        assert_eq!(untapped.count(), 25 + 2 - 6);
        to_targets(&mut g);
        let offered = object_targets(&g);
        assert!(offered.contains(&numa) && offered.contains(&elf) && !offered.contains(&bear));
        act(&mut g, target(numa));
        act(&mut g, target(elf));
        act(&mut g, Action::Amount(1));
        settle(&mut g);
        assert_eq!(counters(&g, &[numa, elf, bear]), [1, 2, 0]);
    }
}

#[test]
fn numa_may_not_pay() {
    let mut g = game2();
    let numa = put(&mut g, 0, "Numa, Joraga Chieftain");
    to_decision(&mut g);
    act(&mut g, Action::Amount(0));
    settle(&mut g);
    assert_eq!(counters(&g, &[numa]), [0]);
    assert!(g.permanents(0).all(|x| !g.objects[x.0 as usize].tapped));
}

#[test]
fn stumpsquall_hydra_shares_with_commanders() {
    for (mut g, q) in tables() {
        let mine = commander(&mut g, 0, "Serra Angel");
        let theirs = commander(&mut g, q, "Serra Angel");
        put(&mut g, 0, "Grizzly Bears");
        let hydra = hand(&mut g, 0, "Stumpsquall Hydra");
        act(&mut g, Action::CastX(hydra, 3));
        to_decision(&mut g);
        let want = [mine, theirs, hydra].map(Action::Pick);
        let l = g.legal_actions();
        assert!(l.len() == 3 && want.iter().all(|a| l.contains(a)), "{l:?}");
        act(&mut g, Action::Pick(hydra));
        act(&mut g, Action::Pick(theirs));
        assert_eq!(counters(&g, &[hydra, theirs]), [0, 0], "all at once");
        act(&mut g, Action::Pick(hydra));
        settle(&mut g);
        assert_eq!(counters(&g, &[hydra, mine, theirs]), [2, 0, 1]);
    }
}

#[test]
fn stumpsquall_hydra_gets_at_least_one_counter() {
    // CR 608.2d: each object the counters are distributed among gets at least one. "Any number" is said
    // of the commanders only, so the Hydra is always one of them (our reading, no ruling found).
    for x in [1, 3] {
        for (mut g, q) in tables() {
            let mine = commander(&mut g, 0, "Serra Angel");
            let theirs = commander(&mut g, q, "Serra Angel");
            let hydra = hand(&mut g, 0, "Stumpsquall Hydra");
            act(&mut g, Action::CastX(hydra, x));
            to_decision(&mut g);
            for _ in 1..x {
                assert_eq!(g.legal_actions().len(), 3);
                act(&mut g, Action::Pick(theirs));
            }
            assert_eq!(g.legal_actions(), [Action::Pick(hydra)], "X = {x}");
            act(&mut g, Action::Pick(hydra));
            settle(&mut g);
            assert_eq!(counters(&g, &[hydra, mine, theirs]), [1, 0, x as i32 - 1]);
        }
    }
}

#[test]
fn stumpsquall_hydra_with_a_counter_leaves_the_last_one_free() {
    for (mut g, q) in tables() {
        let mine = commander(&mut g, 0, "Serra Angel");
        let theirs = commander(&mut g, q, "Serra Angel");
        let hydra = hand(&mut g, 0, "Stumpsquall Hydra");
        act(&mut g, Action::CastX(hydra, 2));
        to_decision(&mut g);
        act(&mut g, Action::Pick(hydra));
        let l = g.legal_actions();
        let want = [mine, theirs, hydra].map(Action::Pick);
        assert!(l.len() == 3 && want.iter().all(|a| l.contains(a)), "{l:?}");
        act(&mut g, Action::Pick(mine));
        settle(&mut g);
        assert_eq!(counters(&g, &[hydra, mine, theirs]), [1, 1, 0]);
    }
}

#[test]
fn stumpsquall_hydra_that_left_still_helps_commanders() {
    for (mut g, q) in tables() {
        let mine = commander(&mut g, 0, "Serra Angel");
        let theirs = commander(&mut g, q, "Serra Angel");
        let hydra = hand(&mut g, 0, "Stumpsquall Hydra");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::CastX(hydra, 2));
        advance(&mut g, |g| {
            zone(g, hydra) == Zone::Battlefield && g.pending == Pending::Priority(0)
        });
        act(&mut g, Action::Cast(bolt));
        act(&mut g, target(hydra));
        to_decision(&mut g);
        assert_eq!(zone(&g, hydra), Zone::Graveyard);
        assert!(
            matches!(g.decision, Some(Decision::May)),
            "any number may be none"
        );
        act(&mut g, Action::Yes);
        assert_eq!(g.legal_actions(), [mine, theirs].map(Action::Pick));
        act(&mut g, Action::Pick(theirs));
        act(&mut g, Action::Pick(mine));
        settle(&mut g);
        assert_eq!(counters(&g, &[mine, theirs]), [1, 1]);
    }
}

#[test]
fn stumpsquall_hydra_blinked_in_response_keeps_the_first_triggers_x() {
    // CR 107.3m: X is the one chosen for the spell that became the object that triggered. What came
    // back is a new object (CR 400.7), with an X of 0, and isn't the "it" of the first trigger.
    for (mut g, q) in tables() {
        let mine = commander(&mut g, 0, "Serra Angel");
        let theirs = commander(&mut g, q, "Serra Angel");
        let hydra = hand(&mut g, 0, "Stumpsquall Hydra");
        let shift = hand(&mut g, 0, "Cloudshift");
        act(&mut g, Action::CastX(hydra, 3));
        advance(&mut g, |g| {
            zone(g, hydra) == Zone::Battlefield && g.pending == Pending::Priority(0)
        });
        act(&mut g, Action::Cast(shift));
        act(&mut g, target(hydra));
        to_decision(&mut g);
        assert_eq!(
            g.items.len(),
            0,
            "the new one's trigger had nothing to distribute"
        );
        assert_eq!(g.decision, Some(Decision::May));
        act(&mut g, Action::Yes);
        assert_eq!(g.legal_actions(), [mine, theirs].map(Action::Pick));
        for c in [theirs, mine, theirs] {
            act(&mut g, Action::Pick(c));
        }
        settle(&mut g);
        assert_eq!(counters(&g, &[hydra, mine, theirs]), [0, 1, 2]);
    }
}

#[test]
fn vastwood_hydra_leaves_its_counters() {
    for (mut g, q) in tables() {
        let bears = [0; 2].map(|_| put(&mut g, 0, "Grizzly Bears"));
        put(&mut g, q, "Grizzly Bears");
        let hydra = hand(&mut g, 0, "Vastwood Hydra");
        let kill = hand(&mut g, 0, "Murder");
        act(&mut g, Action::CastX(hydra, 3));
        settle(&mut g);
        assert_eq!(counters(&g, &[hydra]), [3]);
        act(&mut g, Action::Cast(kill));
        act(&mut g, target(hydra));
        to_decision(&mut g);
        act(&mut g, Action::Yes);
        let l = g.legal_actions();
        assert_eq!(l.len(), 2, "creatures you control: {l:?}");
        for b in [bears[1], bears[0], bears[1]] {
            act(&mut g, Action::Pick(b));
        }
        settle(&mut g);
        assert_eq!(counters(&g, &bears), [1, 2]);
    }
}

/// Seat 0's Vastwood Hydra asks, `answers` are given, and seat 0 concedes.
fn conceded_while_distributing(answers: usize) -> Game {
    let mut g = multi(4);
    put(&mut g, 0, "Grizzly Bears");
    let hydra = hand(&mut g, 0, "Vastwood Hydra");
    let kill = hand(&mut g, 0, "Murder");
    act(&mut g, Action::CastX(hydra, 3));
    settle(&mut g);
    act(&mut g, Action::Cast(kill));
    act(&mut g, target(hydra));
    to_decision(&mut g);
    for _ in 0..answers {
        let a = yes_or_first(&g);
        act(&mut g, a);
    }
    assert_eq!(g.pending, Pending::Decide(0));
    g.concede(0);
    assert!(
        matches!(g.pending, Pending::Priority(p) if p != 0) && g.decision.is_none(),
        "{:?} {:?}",
        g.pending,
        g.decision
    );
    g
}

#[test]
fn a_distribution_left_unfinished_by_a_player_who_conceded_is_over() {
    // At "you may", at the first counter, and with one chosen.
    for answers in 0..3 {
        let mut g = conceded_while_distributing(answers);
        let bear = put(&mut g, 1, "Grizzly Bears");
        let kill = hand(&mut g, 1, "Murder");
        advance(&mut g, |g| g.pending == Pending::Priority(1));
        let hydra = put(&mut g, 1, "Vastwood Hydra");
        g.objects[hydra.0 as usize].counters = 2;
        act(&mut g, Action::Cast(kill));
        act(&mut g, target(hydra));
        to_decision(&mut g);
        assert_eq!(g.pending, Pending::Decide(1));
        assert_eq!(g.decision, Some(Decision::May), "asked anew, {answers} answers");
        act(&mut g, Action::Yes);
        assert_eq!(g.legal_actions(), [Action::Pick(bear)]);
        settle(&mut g);
        assert_eq!(counters(&g, &[bear]), [2]);
    }
}

#[test]
fn numas_payment_isnt_asked_of_another_card_after_a_concession() {
    let mut g = multi(4);
    put(&mut g, 0, "Numa, Joraga Chieftain");
    to_decision(&mut g);
    assert!(matches!(g.decision, Some(Decision::ChooseNumber { .. })));
    g.concede(0);
    turn_of(&mut g, 4, 1);
    let talion = hand(&mut g, 1, "Talion, the Kindly Lord");
    act(&mut g, Action::Cast(talion));
    to_decision(&mut g);
    assert!(matches!(g.decision, Some(Decision::ChooseNumber { card, .. }) if card == talion));
    let tapped = |g: &Game| {
        g.permanents(1)
            .filter(|&x| g.objects[x.0 as usize].tapped)
            .count()
    };
    let before = tapped(&g);
    act(&mut g, Action::Amount(3));
    assert_eq!(g.objects[talion.0 as usize].chosen_number, Some(3));
    assert_eq!(tapped(&g), before, "nothing is paid");
}

#[test]
fn vastwood_hydra_may_leave_nothing() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let hydra = hand(&mut g, 0, "Vastwood Hydra");
    let kill = hand(&mut g, 0, "Murder");
    act(&mut g, Action::CastX(hydra, 2));
    settle(&mut g);
    act(&mut g, Action::Cast(kill));
    act(&mut g, target(hydra));
    run(&mut g, no_or_first);
    assert_eq!(zone(&g, hydra), Zone::Graveyard);
    assert_eq!(counters(&g, &[bear]), [0]);
    // The next distribution isn't taken for the one declined.
    let again = hand(&mut g, 0, "Vastwood Hydra");
    act(&mut g, Action::CastX(again, 1));
    settle(&mut g);
    assert_eq!(counters(&g, &[again]), [1]);
}

#[test]
fn lathiel_distributes_up_to_the_life_gained() {
    for (mut g, q) in tables() {
        let lathiel = put(&mut g, 0, "Lathiel, the Bounteous Dawn");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Grizzly Bears");
        let elixir = put(&mut g, 0, "Elixir of Immortality"); // 5 life
        act(&mut g, Action::Activate(elixir, 0));
        settle(&mut g);
        assert_eq!(life(&g)[0], 45);
        to_targets(&mut g);
        assert_eq!(g.step, Step::End);
        let offered = object_targets(&g);
        assert!(!offered.contains(&lathiel), "OTHER target creatures");
        act(&mut g, target(bear));
        act(&mut g, target(theirs));
        act(&mut g, Action::No);
        assert!(
            g.legal_actions().contains(&Action::Amount(4)) && !g.legal_actions().contains(&Action::Amount(5))
        );
        act(&mut g, Action::Amount(2));
        let l = g.legal_actions();
        assert_eq!(
            l,
            [1, 2, 3].map(Action::Amount),
            "up to that many: the last share too"
        );
        act(&mut g, Action::Amount(1));
        settle(&mut g);
        assert_eq!(counters(&g, &[lathiel, bear, theirs]), [0, 2, 1]);
    }
}

#[test]
fn lathiel_needs_life_gained() {
    let mut g = game2();
    put(&mut g, 0, "Lathiel, the Bounteous Dawn");
    let bear = put(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    assert_eq!(counters(&g, &[bear]), [0]);
}

#[test]
fn yannik_exiles_until_it_leaves_and_shares_the_power() {
    for (mut g, q) in tables() {
        let angel = put(&mut g, 0, "Serra Angel"); // power 4
        let bear = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Grizzly Bears");
        let yannik = hand(&mut g, 0, "Yannik, Scavenging Sentinel");
        let kill = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(yannik));
        let mut step = 0;
        run(&mut g, |g| match g.pending {
            Pending::Decide(_) if matches!(g.decision, Some(Decision::PickOneOf { .. })) => {
                let l = g.legal_actions();
                assert!(!l.contains(&Action::Pick(yannik)), "ANOTHER creature you control");
                assert_eq!(l.contains(&Action::Pick(angel)), l.contains(&Action::Pick(bear)));
                if l.contains(&Action::Pick(angel)) {
                    Action::Pick(angel)
                } else {
                    l[0]
                }
            }
            Pending::ChooseTarget(_) if g.legal_actions().contains(&target(bear)) && step == 0 => {
                step = 1;
                let l = g.legal_actions();
                assert!(l.contains(&target(theirs)), "anyone's creatures");
                assert!(!l.contains(&target(angel)), "the exiled one");
                target(bear)
            }
            Pending::ChooseTarget(_) if g.legal_actions().contains(&target(yannik)) && step == 1 => {
                step = 2;
                target(yannik)
            }
            Pending::Divide(_) => Action::Amount(3),
            _ => no_or_first(g),
        });
        assert_eq!(zone(&g, angel), Zone::Exile);
        assert_eq!(counters(&g, &[bear, yannik, theirs]), [3, 1, 0]);
        cast_with(&mut g, kill, choose(&[yannik]));
        assert_eq!(on_field(&g, &[yannik, angel]), [false, true], "back");
        assert_eq!(counters(&g, &[angel]), [0]);
    }
}

#[test]
fn yannik_alone_exiles_nothing() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let yannik = hand(&mut g, 0, "Yannik, Scavenging Sentinel");
    cast_with(&mut g, yannik, no_or_first);
    assert_eq!(on_field(&g, &[yannik, theirs]), [true, true]);
    assert_eq!(counters(&g, &[yannik, theirs]), [0, 0]);
}

// ---- cards of other lanes at the same hooks ----

#[test]
fn a_plain_x_spell_and_distribution_are_unchanged() {
    // The offers of an X spell without "X target ...", with and without one in the game.
    let offers = |with: bool| {
        let mut g = game2();
        let fire = hand(&mut g, 0, "Crackle with Power");
        if with {
            graveyard(&mut g, 1, "Suffer the Past");
        }
        assert_eq!(g.w4ct.on, with);
        let l = g.legal_actions();
        assert!(l.contains(&Action::CastX(fire, 1)));
        l
    };
    assert_eq!(offers(false), offers(true));
}
