//! Cards push 5, round 2, core lane oth5: the cards its pieces unlock (src/scripts/w5_oth5.rs).
//! Helpers copied from tests/w5_cond.rs and tests/w5_post1.rs.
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
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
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
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn game2() -> Game {
    game_with(2, 3)
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

/// Puts a card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

fn settle(g: &mut Game) {
    run(g, first);
}

fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

/// The cards offered to `Pick` now.
fn offered(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

/// Answers the first target or pick offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .flat_map(|&t| {
                let p = match t {
                    Target::Object(x) => Some(Action::Pick(x)),
                    _ => None,
                };
                [Some(Action::Target(t)), p]
            })
            .flatten()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn obj(x: ObjId) -> Target {
    Target::Object(x)
}

fn cast_at(g: &mut Game, action: Action, want: Vec<Target>) {
    act(g, action);
    run(g, pick(want));
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn turn_of(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

fn to_attacks(g: &mut Game) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
}

/// The active player attacks seat `q` with `attackers`; `blocks` (blocker, attacker) are declared;
/// then on through combat damage to the second main phase.
fn combat(g: &mut Game, attackers: &[ObjId], q: usize, blocks: &[(ObjId, ObjId)]) {
    to_attacks(g);
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if can(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(_)) || g.step == Step::Main2
    });
    if matches!(g.pending, Pending::DeclareBlockers(_)) {
        for &(blocker, attacker) in blocks {
            act(g, Action::Block { blocker, attacker });
        }
        act(g, Action::FinishBlocks);
    }
    advance(g, |g| g.step == Step::Main2);
}

fn bolt(g: &mut Game, p: usize, t: Target) {
    let b = hand(g, p, "Lightning Bolt");
    cast_at(g, Action::Cast(b), vec![t]);
}

// ---- protection ----

#[test]
fn teysa_destroys_a_creature_that_hits_you_and_creatures_cant_damage_her() {
    supported("Teysa, Envoy of Ghosts");
    let mut g = game2();
    put(&mut g, 1, "Teysa, Envoy of Ghosts");
    let bear = put(&mut g, 0, "Grizzly Bears");
    combat(&mut g, &[bear], 1, &[]);
    assert_eq!(life(&g)[1], 38);
    assert_eq!(zone(&g, bear), Zone::Graveyard, "destroy that creature");
    let spirits = tokens(&g, 1, "Spirit");
    assert_eq!(spirits.len(), 1);
    assert!(g.keywords(spirits[0]).has(Keywords::FLYING));
    // A creature's combat damage to her is prevented; hers isn't.
    let mut g = game2();
    let teysa = put(&mut g, 1, "Teysa, Envoy of Ghosts");
    let angel = put(&mut g, 0, "Serra Angel");
    assert!(g.keywords(teysa).has(Keywords::VIGILANCE));
    combat(&mut g, &[angel], 1, &[(teysa, angel)]);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    assert_eq!(zone(&g, teysa), Zone::Battlefield);
    assert_eq!(g.obj(teysa).damage, 0, "protection from creatures");
    // A noncreature source still damages her.
    bolt(&mut g, 0, obj(teysa));
    assert_eq!(g.obj(teysa).damage, 3);
}

#[test]
fn eldritch_immunity_protects_one_creature_or_all_of_yours_overloaded() {
    supported("Eldritch Immunity");
    let mut g = game2();
    put(&mut g, 0, "Sol Ring");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Eldritch Immunity");
    act(&mut g, Action::Cast(c));
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(!object_targets(&g).contains(&theirs), "a creature you control");
    run(&mut g, pick(vec![obj(bear)]));
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    let offered = object_targets(&g);
    assert!(!offered.contains(&bear), "protection from red");
    assert!(offered.contains(&theirs));
    run(&mut g, pick(vec![Target::Player(1)]));
    // Overloaded: each creature you control.
    let mut g = game2();
    put(&mut g, 0, "Sol Ring");
    let mine = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Serra Angel")];
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Eldritch Immunity");
    assert!(can(&g, Action::CastAlternative(c)));
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    let offered = object_targets(&g);
    assert!(!offered.contains(&mine[0]) && !offered.contains(&mine[1]));
    assert!(offered.contains(&theirs));
    run(&mut g, pick(vec![Target::Player(1)]));
}

#[test]
fn cliffside_rescuer_protects_from_each_opponent_not_from_you() {
    supported("Cliffside Rescuer");
    let mut g = game_with(4, 1);
    let r = put(&mut g, 0, "Cliffside Rescuer");
    let bear = put(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, Action::Activate(r, 0), vec![obj(bear)]);
    assert_eq!(zone(&g, r), Zone::Graveyard, "sacrificed");
    // Seat 2 (not next to seat 0) can't target it.
    priority_to(&mut g, 2);
    let b = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    assert!(!object_targets(&g).contains(&bear), "protection from seat 2");
    run(&mut g, pick(vec![Target::Player(1)]));
    // Seat 0's own spells can.
    priority_to(&mut g, 0);
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    assert!(object_targets(&g).contains(&bear));
    run(&mut g, pick(vec![Target::Player(1)]));
    // Seat 2's creature can't block it.
    let mut g = game_with(4, 1);
    let r = put(&mut g, 0, "Cliffside Rescuer");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let blocker = put(&mut g, 2, "Wall of Omens");
    cast_at(&mut g, Action::Activate(r, 0), vec![obj(bear)]);
    to_attacks(&mut g);
    act(&mut g, Action::AttackPlayer(bear, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(_)) || g.step == Step::Main2
    });
    assert!(!can(
        &g,
        Action::Block {
            blocker,
            attacker: bear
        }
    ));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[2], 38);
}

#[test]
fn stonecoil_serpent_enters_with_x_and_has_protection_from_multicolored() {
    supported("Stonecoil Serpent");
    let mut g = game_with(2, 5);
    let c = hand(&mut g, 0, "Stonecoil Serpent");
    act(&mut g, Action::CastX(c, 3));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!((g.power(c), g.toughness(c)), (3, 3));
    assert!(g.keywords(c).has(Keywords::REACH) && g.keywords(c).has(Keywords::TRAMPLE));
    let helix = hand(&mut g, 0, "Lightning Helix");
    act(&mut g, Action::Cast(helix));
    assert!(
        !object_targets(&g).contains(&c),
        "Lightning Helix is multicolored"
    );
    run(&mut g, pick(vec![Target::Player(1)]));
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    assert!(object_targets(&g).contains(&c), "Lightning Bolt is monocolored");
    run(&mut g, pick(vec![Target::Player(1)]));
}

// ---- put into your graveyard this turn ----

#[test]
fn twilight_shepherd_returns_cards_put_there_from_the_battlefield_this_turn() {
    supported("Twilight Shepherd");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let old = graveyard(&mut g, 0, "Serra Angel"); // not put there this turn
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(b), vec![obj(bear)]);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    let c = hand(&mut g, 0, "Twilight Shepherd");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Hand, "from the battlefield this turn");
    assert_eq!(zone(&g, b), Zone::Graveyard, "the Bolt came from the stack");
    assert_eq!(zone(&g, old), Zone::Graveyard);
}

#[test]
fn fell_shepherd_returns_creature_cards_that_died_this_turn_and_shrinks() {
    supported("Fell Shepherd");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    bolt(&mut g, 0, obj(bear));
    let fs = put(&mut g, 0, "Fell Shepherd");
    combat(&mut g, &[fs], 1, &[]);
    assert_eq!(life(&g)[1], 32);
    assert_eq!(zone(&g, bear), Zone::Hand);
    // {B}, Sacrifice another creature: -2/-2.
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    cast_at(&mut g, Action::ActivateWith(fs, 0, elf), vec![obj(theirs)]);
    assert_eq!(zone(&g, elf), Zone::Graveyard, "the sacrifice");
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
}

#[test]
fn garna_returns_creature_cards_put_there_this_turn_and_gives_haste() {
    supported("Garna, the Bloodflame");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    bolt(&mut g, 0, obj(bear));
    let b = g.players[0].graveyard.clone();
    let c = hand(&mut g, 0, "Garna, the Bloodflame");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Hand);
    assert!(
        b.iter()
            .filter(|&&x| x != bear)
            .all(|&x| zone(&g, x) == Zone::Graveyard),
        "creature cards only"
    );
    let elf = g.add_card(0, cid("Llanowar Elves"), Zone::Battlefield);
    assert!(
        g.keywords(elf).has(Keywords::HASTE),
        "other creatures you control"
    );
    let theirs = put(&mut g, 1, "Llanowar Elves");
    assert!(!g.keywords(theirs).has(Keywords::HASTE));
}

#[test]
fn continue_returns_up_to_four_creature_cards_that_died_this_turn() {
    supported("Continue?");
    let mut g = game2();
    let bears: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    for &b in &bears {
        bolt(&mut g, 0, obj(b));
    }
    let old = graveyard(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Continue?");
    act(&mut g, Action::Cast(c));
    let mut seen = Vec::new();
    run(&mut g, |g| {
        let t = object_targets(g);
        seen.extend(t.iter().copied());
        t.first()
            .copied()
            .map_or_else(|| first(g), |x| Action::Target(Target::Object(x)))
    });
    assert!(
        !seen.contains(&old),
        "only cards put there from the battlefield this turn"
    );
    assert_eq!([zone(&g, bears[0]), zone(&g, bears[1])], [Zone::Battlefield; 2]);
    assert_eq!(zone(&g, old), Zone::Graveyard);
}

// ---- reveal the top N and take ----

#[test]
fn kruphixs_insight_takes_up_to_three_enchantments_and_mills_the_rest() {
    supported("Kruphix's Insight");
    let mut g = game2();
    let seventh = on_top(&mut g, 0, "Island");
    let six: Vec<ObjId> = [
        "Pacifism",
        "Rancor",
        "Pacifism",
        "Pacifism",
        "Grizzly Bears",
        "Sol Ring",
    ]
    .iter()
    .map(|n| on_top(&mut g, 0, n))
    .collect();
    let c = hand(&mut g, 0, "Kruphix's Insight");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    let in_hand = six.iter().filter(|&&x| zone(&g, x) == Zone::Hand).count();
    let milled = six.iter().filter(|&&x| zone(&g, x) == Zone::Graveyard).count();
    assert_eq!((in_hand, milled), (3, 3));
    assert!(six
        .iter()
        .filter(|&&x| zone(&g, x) == Zone::Hand)
        .all(|&x| g.def_of(x).types.enchantment));
    assert_eq!(*g.players[0].library.last().unwrap(), seventh);
}

#[test]
fn sylvan_messenger_takes_every_elf_card_and_bottoms_the_rest() {
    supported("Sylvan Messenger");
    let mut g = game2();
    let fifth = on_top(&mut g, 0, "Elvish Mystic");
    let plains = on_top(&mut g, 0, "Plains");
    let bear = on_top(&mut g, 0, "Grizzly Bears");
    let outcast = on_top(&mut g, 0, "Changeling Outcast");
    let elves = on_top(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Sylvan Messenger");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(zone(&g, elves), Zone::Hand);
    assert_eq!(zone(&g, outcast), Zone::Hand, "a changeling card is an Elf card");
    let lib = &g.players[0].library;
    assert_eq!(*lib.last().unwrap(), fifth);
    assert!(
        lib[..2].contains(&bear) && lib[..2].contains(&plains),
        "on the bottom"
    );
}

#[test]
fn glint_raker_gets_the_greatest_artifact_mana_value_and_takes_one_artifact() {
    supported("Glint Raker");
    let mut g = game2();
    let raker = put(&mut g, 0, "Glint Raker");
    assert_eq!(g.power(raker), 1);
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Thran Dynamo");
    assert_eq!(g.power(raker), 5, "+4 from Thran Dynamo");
    let top: Vec<ObjId> = ["Plains", "Mind Stone", "Plains", "Sol Ring", "Plains"]
        .iter()
        .map(|n| on_top(&mut g, 0, n))
        .collect();
    let sixth_before = g.players[0].library[g.players[0].library.len() - 6];
    combat(&mut g, &[raker], 1, &[]);
    assert_eq!(life(&g)[1], 35);
    let taken: Vec<&ObjId> = top.iter().filter(|&&x| zone(&g, x) == Zone::Hand).collect();
    assert_eq!(taken.len(), 1);
    assert!(g.def_of(*taken[0]).types.artifact);
    assert_eq!(top.iter().filter(|&&x| zone(&g, x) == Zone::Graveyard).count(), 4);
    assert_eq!(
        *g.players[0].library.last().unwrap(),
        sixth_before,
        "only five revealed"
    );
}

#[test]
fn gishath_puts_any_number_of_dinosaurs_onto_the_battlefield() {
    supported("Gishath, Sun's Avatar");
    let mut g = game2();
    let gishath = put(&mut g, 0, "Gishath, Sun's Avatar");
    let mut top = Vec::new();
    for n in [
        "Plains",
        "Plains",
        "Regisaur Alpha",
        "Grizzly Bears",
        "Plains",
        "Ghalta, Primal Hunger",
        "Plains",
    ] {
        top.push(on_top(&mut g, 0, n));
    }
    combat(&mut g, &[gishath], 1, &[]);
    assert_eq!(life(&g)[1], 33);
    assert_eq!(zone(&g, top[2]), Zone::Battlefield);
    assert_eq!(zone(&g, top[5]), Zone::Battlefield);
    assert_eq!(zone(&g, top[3]), Zone::Library, "not a Dinosaur");
    let lib = &g.players[0].library;
    assert!(lib[..5].contains(&top[3]), "the rest on the bottom");
}

#[test]
fn augury_adept_takes_the_top_card_and_gains_its_mana_value() {
    supported("Augury Adept");
    let mut g = game2();
    let a = put(&mut g, 0, "Augury Adept");
    let top = on_top(&mut g, 0, "Colossal Dreadmaw");
    combat(&mut g, &[a], 1, &[]);
    assert_eq!(zone(&g, top), Zone::Hand);
    assert_eq!(life(&g), vec![46, 38]);
}

// ---- searches ----

#[test]
fn transit_mage_finds_an_artifact_with_mana_value_four_or_five() {
    supported("Transit Mage");
    let mut g = game2();
    let (dynamo, lotus, ring) = (
        on_top(&mut g, 0, "Thran Dynamo"),
        on_top(&mut g, 0, "Gilded Lotus"),
        on_top(&mut g, 0, "Sol Ring"),
    );
    let c = hand(&mut g, 0, "Transit Mage");
    act(&mut g, Action::Cast(c));
    let mut seen = Vec::new();
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::Search { .. })) {
            seen = offered(g);
            return Action::Pick(lotus);
        }
        first(g)
    });
    assert!(seen.contains(&dynamo) && seen.contains(&lotus) && !seen.contains(&ring));
    assert_eq!(zone(&g, lotus), Zone::Hand);
}

#[test]
fn radioactive_spider_finds_a_spider_hero() {
    supported("Radioactive Spider");
    let mut g = game2();
    let s = put(&mut g, 0, "Radioactive Spider");
    let hero = on_top(&mut g, 0, "Spider-Man, Brooklyn Visionary");
    let bear = on_top(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    let mut seen = Vec::new();
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::Search { .. })) {
            seen = offered(g);
        }
        first(g)
    });
    assert_eq!(seen, vec![hero]);
    assert_eq!(zone(&g, hero), Zone::Hand);
    assert_eq!(zone(&g, s), Zone::Graveyard);
    let _ = bear;
}

#[test]
fn delivery_moogle_searches_library_and_or_graveyard() {
    supported("Delivery Moogle");
    // Graveyard only: a matching card there must be taken.
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let stone = on_top(&mut g, 0, "Mind Stone");
    let c = hand(&mut g, 0, "Delivery Moogle");
    act(&mut g, Action::Cast(c));
    let mut legal = Vec::new();
    run(&mut g, |g| match g.decision {
        Some(Decision::LpPbAsk { .. }) if g.legal_actions().contains(&Action::Yes) => Action::No,
        Some(Decision::LpPbAsk { .. }) => {
            legal = g.legal_actions();
            first(g)
        }
        _ => first(g),
    });
    assert_eq!(
        legal,
        vec![Action::Pick(ring)],
        "no library card, and the graveyard's must be found"
    );
    assert_eq!(zone(&g, ring), Zone::Hand);
    assert_eq!(zone(&g, stone), Zone::Library);
    // Library too: either zone, and finding nothing is allowed.
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let stone = on_top(&mut g, 0, "Mind Stone");
    let dynamo = on_top(&mut g, 0, "Thran Dynamo");
    let c = hand(&mut g, 0, "Delivery Moogle");
    act(&mut g, Action::Cast(c));
    let mut legal = Vec::new();
    run(&mut g, |g| match g.decision {
        Some(Decision::LpPbAsk { .. }) if g.legal_actions().contains(&Action::Yes) => Action::Yes,
        Some(Decision::LpPbAsk { .. }) => {
            legal = g.legal_actions();
            Action::Pick(stone)
        }
        _ => first(g),
    });
    assert!(legal.contains(&Action::Pick(ring)) && legal.contains(&Action::Pick(stone)));
    assert!(legal.contains(&Action::No) && !legal.contains(&Action::Pick(dynamo)));
    assert_eq!(zone(&g, stone), Zone::Hand);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
}

// ---- reveal until ----

#[test]
fn treasure_hunt_takes_every_card_down_to_a_nonland() {
    supported("Treasure Hunt");
    let mut g = game2();
    let under = on_top(&mut g, 0, "Sol Ring");
    let bear = on_top(&mut g, 0, "Grizzly Bears");
    let lands = [on_top(&mut g, 0, "Plains"), on_top(&mut g, 0, "Island")];
    let c = hand(&mut g, 0, "Treasure Hunt");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(
        [zone(&g, bear), zone(&g, lands[0]), zone(&g, lands[1])],
        [Zone::Hand; 3]
    );
    assert_eq!(zone(&g, under), Zone::Library);
}

#[test]
fn will_riker_puts_two_lands_onto_the_battlefield_until_the_end_step() {
    supported("Will Riker, First in the Field");
    let mut g = game2();
    put(&mut g, 0, "Will Riker, First in the Field");
    let fifth = on_top(&mut g, 0, "Llanowar Elves");
    let forest = on_top(&mut g, 0, "Forest");
    let pacifism = on_top(&mut g, 0, "Pacifism");
    let plains = on_top(&mut g, 0, "Plains");
    let bear = on_top(&mut g, 0, "Grizzly Bears");
    to_attacks(&mut g);
    assert_eq!([zone(&g, plains), zone(&g, forest)], [Zone::Battlefield; 2]);
    let lib = &g.players[0].library;
    assert_eq!(*lib.last().unwrap(), fifth);
    assert!(lib[..2].contains(&bear) && lib[..2].contains(&pacifism));
    turn_of(&mut g, 4, 1);
    assert_eq!(
        [zone(&g, plains), zone(&g, forest)],
        [Zone::Graveyard; 2],
        "sacrificed at the end step"
    );
}

#[test]
fn aspiring_champion_sacrifices_itself_for_a_creature_and_a_demon_hits_each_opponent() {
    supported("Aspiring Champion");
    let mut g = game_with(4, 1);
    let champ = put(&mut g, 0, "Aspiring Champion");
    let briar = put(&mut g, 0, "Bloodbriar");
    let demon = on_top(&mut g, 0, "Archfiend of Despair");
    on_top(&mut g, 0, "Plains");
    combat(&mut g, &[champ], 2, &[]);
    assert_eq!(zone(&g, champ), Zone::Graveyard);
    assert_eq!(zone(&g, demon), Zone::Battlefield);
    assert_eq!(
        life(&g),
        vec![40, 34, 31, 34],
        "3 combat damage to seat 2, then 6 to each opponent"
    );
    assert_eq!(g.power(briar), 3, "you sacrificed it: Bloodbriar's trigger");
}

// ---- graveyards into libraries ----

#[test]
fn learn_from_the_past_shuffles_the_target_players_graveyard() {
    supported("Learn from the Past");
    let mut g = game2();
    let theirs = [
        graveyard(&mut g, 1, "Grizzly Bears"),
        graveyard(&mut g, 1, "Sol Ring"),
    ];
    let mine = graveyard(&mut g, 0, "Serra Angel");
    let n = hand_len(&g, 0);
    let c = hand(&mut g, 0, "Learn from the Past");
    cast_at(&mut g, Action::Cast(c), vec![Target::Player(1)]);
    assert_eq!([zone(&g, theirs[0]), zone(&g, theirs[1])], [Zone::Library; 2]);
    assert!(g.players[1].library.contains(&theirs[0]));
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn perpetual_timepiece_mills_two_and_shuffles_chosen_cards_back() {
    supported("Perpetual Timepiece");
    let mut g = game2();
    let t = put(&mut g, 0, "Perpetual Timepiece");
    let gy = g.players[0].graveyard.len();
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(g.players[0].graveyard.len(), gy + 2);
    let cards = [
        graveyard(&mut g, 0, "Grizzly Bears"),
        graveyard(&mut g, 0, "Sol Ring"),
    ];
    let left = graveyard(&mut g, 0, "Serra Angel");
    let theirs = graveyard(&mut g, 1, "Pacifism");
    act(&mut g, Action::Activate(t, 1));
    let mut want = vec![obj(cards[1]), obj(cards[0])];
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(obj(theirs))), "your graveyard");
        if let Some(&w) = want.last() {
            if l.contains(&Action::Target(w)) {
                want.pop();
                return Action::Target(w);
            }
        }
        if l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    });
    assert_eq!([zone(&g, cards[0]), zone(&g, cards[1])], [Zone::Library; 2]);
    assert_eq!(zone(&g, left), Zone::Graveyard);
    assert_eq!(zone(&g, t), Zone::Exile);
}

#[test]
fn struggle_scales_with_lands_and_survive_shuffles_every_graveyard() {
    supported("Struggle // Survive");
    let mut g = game2();
    let wall = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Struggle // Survive");
    cast_at(&mut g, Action::Cast(c), vec![obj(wall)]);
    assert_eq!(zone(&g, wall), Zone::Graveyard, "15 lands: 15 damage");
    assert_eq!(zone(&g, c), Zone::Graveyard);
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastOmen(c));
    settle(&mut g);
    assert_eq!(zone(&g, mine), Zone::Library);
    assert_eq!(zone(&g, wall), Zone::Library, "each player");
    assert_eq!(zone(&g, c), Zone::Exile, "aftermath");
}

// ---- type and color changes ----

#[test]
fn i_am_iron_man_animates_an_artifact_until_end_of_turn() {
    supported("I Am Iron Man");
    let mut g = game2();
    let ring = put(&mut g, 0, "Sol Ring");
    let n = hand_len(&g, 0);
    let c = hand(&mut g, 0, "I Am Iron Man");
    cast_at(&mut g, Action::Cast(c), vec![obj(ring)]);
    let t = g.types_of(ring);
    assert!(t.artifact && t.creature);
    assert_eq!((g.power(ring), g.toughness(ring)), (4, 4));
    assert!(g.keywords(ring).has(Keywords::FLYING));
    assert_eq!(hand_len(&g, 0), n + 1);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "I Am Iron Man");
    cast_at(&mut g, Action::Cast(c), vec![obj(bear)]);
    assert!(g.types_of(bear).artifact);
    assert_eq!(g.power(bear), 4);
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(ring).creature && !g.types_of(bear).artifact);
    assert_eq!(g.power(bear), 2);
}

#[test]
fn becoming_an_artifact_creature_replaces_the_other_card_types() {
    let mut g = game_with(2, 5);
    let tree = put(&mut g, 0, "Tree of Tales");
    assert!(g.types_of(tree).land);
    let c = hand(&mut g, 0, "I Am Iron Man");
    cast_at(&mut g, Action::Cast(c), vec![obj(tree)]);
    let t = g.types_of(tree);
    assert!(
        t.artifact && t.creature && !t.land,
        "no longer a land (CR 205.1a)"
    );
    let courser = put(&mut g, 1, "Courser of Kruphix");
    assert!(g.types_of(courser).enchantment);
    let c = hand(&mut g, 0, "Mind Transfer Protocol");
    cast_at(&mut g, Action::Cast(c), vec![obj(courser)]);
    let t = g.types_of(courser);
    assert!(
        t.artifact && t.creature && !t.enchantment,
        "no longer an enchantment"
    );
    assert!(g.has_subtype(courser, "Centaur"), "creature types stay");
    turn_of(&mut g, 4, 1);
    assert!(g.types_of(tree).land && g.types_of(courser).enchantment);
}

#[test]
fn mind_transfer_protocol_makes_a_four_five_artifact_creature() {
    supported("Mind Transfer Protocol");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Mind Transfer Protocol");
    cast_at(&mut g, Action::Cast(c), vec![obj(bear)]);
    assert!(g.types_of(bear).artifact && g.types_of(bear).creature);
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 5));
    assert!(!g.keywords(bear).has(Keywords::FLYING));
}

#[test]
fn rocketeer_boostbuggy_exhausts_into_a_creature_for_good_and_makes_treasure() {
    supported("Rocketeer Boostbuggy");
    let mut g = game2();
    let v = put(&mut g, 0, "Rocketeer Boostbuggy");
    assert!(!g.types_of(v).creature);
    let ex = (0..g.def_of(v).activated.len())
        .find(|&n| g.def_of(v).activated[n].exhaust)
        .unwrap();
    act(&mut g, Action::Activate(v, ex));
    settle(&mut g);
    assert!(g.types_of(v).creature);
    assert_eq!((g.power(v), g.toughness(v)), (4, 3));
    assert!(!can(&g, Action::Activate(v, ex)), "only once");
    combat(&mut g, &[v], 1, &[]);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert_eq!(life(&g)[1], 36);
    turn_of(&mut g, 5, 0);
    assert!(g.types_of(v).creature, "for good");
}

#[test]
fn marshals_pathcruiser_finds_a_basic_and_exhausts_for_two_counters() {
    supported("Marshals' Pathcruiser");
    let mut g = game_with(2, 5);
    let forest = on_top(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Marshals' Pathcruiser");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        if can(g, Action::Pick(forest)) {
            Action::Pick(forest)
        } else {
            first(g)
        }
    });
    assert_eq!(zone(&g, forest), Zone::Hand);
    let ex = (0..g.def_of(c).activated.len())
        .find(|&n| g.def_of(c).activated[n].exhaust)
        .unwrap();
    act(&mut g, Action::Activate(c, ex));
    settle(&mut g);
    assert!(g.types_of(c).creature && g.types_of(c).artifact);
    assert_eq!((g.power(c), g.toughness(c)), (8, 7));
}

#[test]
fn crimson_wisps_makes_a_creature_red_with_haste() {
    supported("Crimson Wisps");
    let mut g = game2();
    let elf = g.add_card(0, cid("Llanowar Elves"), Zone::Battlefield);
    let n = hand_len(&g, 0);
    let c = hand(&mut g, 0, "Crimson Wisps");
    cast_at(&mut g, Action::Cast(c), vec![obj(elf)]);
    assert_eq!(
        g.colors_of(elf),
        [false, false, false, true, false],
        "red, not green"
    );
    assert!(g.keywords(elf).has(Keywords::HASTE));
    assert_eq!(hand_len(&g, 0), n + 1);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.colors_of(elf), [false, false, false, false, true]);
}

#[test]
fn kitesail_corsair_flies_only_while_attacking() {
    supported("Kitesail Corsair");
    let mut g = game2();
    let k = put(&mut g, 0, "Kitesail Corsair");
    assert!(!g.keywords(k).has(Keywords::FLYING));
    let wall = put(&mut g, 1, "Wall of Omens");
    to_attacks(&mut g);
    act(&mut g, Action::Attack(k));
    act(&mut g, Action::FinishAttacks);
    assert!(g.keywords(k).has(Keywords::FLYING));
    advance(&mut g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(_)) || g.step == Step::Main2
    });
    assert!(
        !can(
            &g,
            Action::Block {
                blocker: wall,
                attacker: k
            }
        ),
        "flying while attacking"
    );
    advance(&mut g, |g| g.step == Step::Main2);
    assert!(!g.keywords(k).has(Keywords::FLYING));
}

// ---- the lane ----

#[test]
fn every_lane_w5_oth5_card_is_supported() {
    for name in bolt_cards::scripts::W5_OTH5_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces), see the lane report for the full list.
}

/// Only this lane's cards use core lane oth5's pieces (`Effect::LaneW5cOth5`, `SearchFor::W5cOth5`,
/// `StaticCondition::W5cOth5`, `W5cOth5Ext`).
#[test]
fn only_lane_w5_oth5_cards_use_the_oth5_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_OTH5_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_oth5 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.omen,
                    f.overload_spell
                );
                s.contains("LaneW5cOth5") || s.contains("W5cOth5(")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane oth5's pieces",
                d.name
            );
        }
    }
}
