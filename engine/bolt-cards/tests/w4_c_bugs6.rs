//! Push 4, lane bugs6: suspected engine faults noted by the card lanes while reading. Only the
//! ones a live card shows, each fixed here.
//! Helpers copied from w4_c_bugs.rs.
//!
//! Tested where they are fixed: a blocker that leaves combat (`Combat::blocks`, w4_c_bugs.rs) and
//! Olivia Voldaren's stolen attacker (lane control).
//!
//! Suspected, but no live card shows it at a3fa55aa (no test):
//! - `w3c_h.remove` with `Kinds::Any`: every live cost names a kind (+1/+1, -1/-1, indestructible).
//! - {X} in a morph cost: only Bane of the Living has one, and it has no script.
//! - `DelayedWhenSlotDiesThisTurn` doesn't say which creature died: no live user asks.
//! - `CreaturesPutIntoGraveyard` leaves out tokens: its one user, Caller of the Claw, says "nontoken".
//! - `Drawn(Opponents)` adds the players up: its one user, Fists of Flame, counts only you.
//! - `same_graveyard`: every live user is "up to two target cards from a single graveyard".
//! - `has_base_subtype` in a static's count: no live count names a type a bestow card has, or Auras.
//!   The same reading in costs does go wrong: see the bestow tests.
//! - `YouAttackWithSubtype` counts tokens and `YouScryOrSurveil` fires on both: so say all live users.
//! - `basic_only` for cards in graveyards: only Groundskeeper would need it, and it has no script.
//! - `DelayedThisTurn` with lane C's events: its one user, Theoretical Duplication, turns
//!   `w3cc.watch` on itself.
//! - `MaySacrificeNonland` offers the source: Felothar says "a nonland permanent", so she may go too,
//!   and nothing asks what was sacrificed.
//! - `W3cHCount::ManaValueOfSlot` without X: its one user, Confiscation Coup, targets a permanent,
//!   whose X is 0 (CR 202.3e).
//! - `ReflexiveWithDiscardedManaValue` for a land: The Ancient One says "a card" (it mills 0).
//! - The damaged player missing from two combat damage events: Bred for the Hunt and the live users
//!   of the other don't ask; Fynn does, and `grpc_combat_hit` fills it in.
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

// ---------------------------------------------------------------- combat helpers

/// The seat attacked: the only opponent, or seat 2 of four.
fn attacked(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn alive(g: &Game, x: ObjId) -> bool {
    g.obj(x).zone == Zone::Battlefield
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

// ---------------------------------------------------------------- two commanders

#[test]
fn command_beacon_lets_you_choose_between_two_commanders() {
    // "{T}, Sacrifice this land: Put your commander into your hand from the command zone." Ruling:
    // with two commanders there, you choose one of them.
    supported("Command Beacon");
    for n in [2, 4] {
        for want in 0..2 {
            let plains = vec![cid("Plains"); 99];
            let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
            let pair = [cid("Tana, the Bloodsower"), cid("Tymna the Weaver")];
            let other = [cid("Ms. Bumbleflower")];
            let cmd: Vec<&[usize]> = (0..n)
                .map(|p| if p == 0 { &pair[..] } else { &other[..] })
                .collect();
            let options = CommanderOptions {
                starting_life: 40,
                auto_command_zone: [false; MAX_SEATS],
            };
            let defs = set("CMD").unwrap().defs.clone();
            let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
            g.auto_pass = false;
            let beacon = put(&mut g, 0, "Command Beacon");
            g.start_turn(3, 0);
            while g.step != Step::Main1 {
                act(&mut g, Action::PassPriority);
            }
            let mine = [g.commanders[0].unwrap(), g.partners[0].unwrap()];
            activate_picking(&mut g, beacon, mine[want]);
            assert_eq!(g.obj(mine[want]).zone, Zone::Hand, "{n} seats, commander {want}");
            assert_eq!(g.obj(mine[1 - want]).zone, Zone::Command, "only the one chosen");
        }
    }
}

/// Activates `land`'s first ability and answers its question with `want`.
fn activate_picking(g: &mut Game, land: ObjId, want: ObjId) {
    act(g, Action::Activate(land, 0));
    run(g, |g| {
        let l = g.legal_actions();
        assert_eq!(g.pending, Pending::Decide(0), "the controller chooses");
        let a = Action::Pick(want);
        assert!(l.contains(&a), "{l:?}");
        a
    });
}

// ---------------------------------------------------------------- bestow and Aura costs
//
// CR 702.103b: a spell cast bestowed "becomes an Aura enchantment spell with enchant creature". The
// cost is worked out for that spell, so what makes Aura spells cheaper, or pays only for them,
// applies.

/// The lands seat 0 taps to cast Boon Satyr ({1}{G}{G}, bestow {3}{G}{G}) with `helper` in play.
fn satyr_cost(helper: &str, bestow: bool) -> usize {
    supported(helper);
    supported("Boon Satyr");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, helper);
    let satyr = hand(&mut g, 0, "Boon Satyr");
    let before = untapped_lands(&g, 0);
    let a = if bestow {
        Action::CastAlternative(satyr)
    } else {
        Action::Cast(satyr)
    };
    act(&mut g, a);
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(g.obj(satyr).attached_to.is_some(), bestow);
    before - untapped_lands(&g, 0)
}

#[test]
fn danitha_makes_a_bestowed_spell_cheaper() {
    // "Aura and Equipment spells you cast cost {1} less to cast."
    assert_eq!(
        satyr_cost("Danitha Capashen, Paragon", false),
        3,
        "a creature spell"
    );
    assert_eq!(satyr_cost("Danitha Capashen, Paragon", true), 4, "an Aura spell");
}

#[test]
fn hero_of_iroas_and_transcendent_envoy_make_a_bestowed_spell_cheaper() {
    // "Aura spells you cast cost {1} less to cast."
    for helper in ["Hero of Iroas", "Transcendent Envoy"] {
        assert_eq!(satyr_cost(helper, false), 3, "{helper}: a creature spell");
        assert_eq!(satyr_cost(helper, true), 4, "{helper}: an Aura spell");
    }
}

#[test]
fn a_bestowed_spell_is_taxed_and_discounted_as_a_noncreature_spell() {
    // Thalia: "Noncreature spells cost {1} more to cast." Nylea: "Creature spells you cast cost {1} less
    // to cast." Lyse: "Noncreature spells you cast cost {1} less to cast."
    let thalia = "Thalia, Guardian of Thraben";
    assert_eq!((satyr_cost(thalia, false), satyr_cost(thalia, true)), (3, 6));
    let nylea = "Nylea, Keen-Eyed";
    assert_eq!((satyr_cost(nylea, false), satyr_cost(nylea, true)), (2, 5));
    let lyse = "Lyse Hext";
    assert_eq!((satyr_cost(lyse, false), satyr_cost(lyse, true)), (3, 4));
}

#[test]
fn creature_spell_mana_doesnt_pay_for_a_bestowed_spell() {
    // Ancient Ziggurat: "Add one mana of any color. Spend this mana only to cast a creature spell."
    supported("Ancient Ziggurat");
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Ancient Ziggurat");
    for _ in 0..4 {
        put(&mut g, 0, "Forest");
    }
    let satyr = hand(&mut g, 0, "Boon Satyr");
    assert!(g.legal_actions().contains(&Action::Cast(satyr)));
    assert!(
        !g.legal_actions().contains(&Action::CastAlternative(satyr)),
        "four of the five"
    );
    put(&mut g, 0, "Forest");
    assert!(g.legal_actions().contains(&Action::CastAlternative(satyr)));
}

#[test]
fn codsworths_mana_pays_for_a_bestowed_spell() {
    // "{T}: Add {W}{W}. Spend this mana only to cast Aura and/or Equipment spells."
    supported("Codsworth, Handy Helper");
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Codsworth, Handy Helper");
    let satyr = hand(&mut g, 0, "Boon Satyr");
    for _ in 0..2 {
        put(&mut g, 0, "Forest");
    }
    assert!(
        !g.legal_actions().contains(&Action::Cast(satyr)),
        "a creature spell"
    );
    put(&mut g, 0, "Forest");
    assert!(
        g.legal_actions().contains(&Action::CastAlternative(satyr)),
        "{{G}}{{G}}{{G}} and Codsworth's {{W}}{{W}} are the bestow cost"
    );
}

// ---------------------------------------------------------------- "if you cast this spell"

#[test]
fn a_copy_of_unbreakable_formation_has_no_addendum() {
    // "Addendum - If you cast this spell during your main phase, put a +1/+1 counter on each of those
    // creatures ..." CR 707.10: a copy of a spell isn't cast.
    supported("Unbreakable Formation");
    for copier in ["Reverberate", "Twincast"] {
        supported(copier);
        for n in [2, 4] {
            let mut g = multi(n);
            let bears = put(&mut g, 0, "Grizzly Bears");
            let formation = hand(&mut g, 0, "Unbreakable Formation");
            let copy = hand(&mut g, 0, copier);
            act(&mut g, Action::Cast(formation));
            act(&mut g, Action::Cast(copy));
            run(&mut g, pick(vec![obj(formation)]));
            assert!(
                g.keywords(bears).has(Keywords::VIGILANCE),
                "the spell itself was cast"
            );
            assert_eq!(g.power(bears), 3, "{copier}, {n} seats: one counter, not two");
        }
    }
}

// ---------------------------------------------------------------- "whenever you sacrifice" looks back
//
// CR 603.10a: leaves-the-battlefield abilities look back in time, so a permanent sees itself and
// everything sacrificed at the same time leave (`Game::sacrificed_watchers`).

#[test]
fn skittering_precursor_sees_itself_sacrificed() {
    // "Whenever you sacrifice a nontoken permanent, create a 0/1 colorless Eldrazi Spawn ..."
    supported("Skittering Precursor");
    supported("Village Rites");
    let mut g = game2();
    let precursor = put(&mut g, 0, "Skittering Precursor");
    let rites = hand(&mut g, 0, "Village Rites"); // sacrifice a creature: draw two cards
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| *a == Action::CastWith(rites, precursor) || *a == Action::Cast(rites))
        .expect("Village Rites");
    act(&mut g, a);
    run(&mut g, |g| {
        let l = g.legal_actions();
        let own = Action::Pick(precursor);
        if l.contains(&own) {
            own
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(precursor).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 1);
}

#[test]
fn skittering_precursor_sees_what_is_sacrificed_with_it() {
    // Living Death: "Each player ... sacrifices all creatures they control": all at once.
    supported("Living Death");
    for n in [2, 4] {
        let mut g = multi(n);
        let precursor = put(&mut g, 0, "Skittering Precursor");
        let bears = [0, 1].map(|_| put(&mut g, 0, "Grizzly Bears")); // after it in battlefield order
        put(&mut g, 1, "Grizzly Bears");
        let death = hand(&mut g, 0, "Living Death");
        cast_with(&mut g, death, first);
        assert!(!alive(&g, precursor) && !alive(&g, bears[0]) && !alive(&g, bears[1]));
        let spawn = tokens(&g, 0, "Eldrazi Spawn").len();
        assert_eq!(spawn, 3, "{n} seats: itself and both Bears");
    }
}

/// Seat 0 sacrifices `x` to Altar of Dementia ("Sacrifice a creature: Target player mills cards equal
/// to the sacrificed creature's power"), aimed at seat 1; other questions are answered with `Yes`.
fn altar(g: &mut Game, x: ObjId) {
    supported("Altar of Dementia");
    let a = put(g, 0, "Altar of Dementia");
    act(g, Action::ActivateWith(a, 0, x));
    run(g, |g| {
        let l = g.legal_actions();
        let seat1 = Action::Target(Target::Player(1));
        if l.contains(&seat1) {
            seat1
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
}

/// Felothar enters: "you may sacrifice a nonland permanent": `x`. Targets are seat 1.
fn felothar(g: &mut Game, x: ObjId) {
    supported("Felothar, Dawn of the Abzan");
    let c = hand(g, 0, "Felothar, Dawn of the Abzan");
    act(g, Action::Cast(c));
    run(g, |g| {
        let l = g.legal_actions();
        [Action::Pick(x), Action::Target(Target::Player(1))]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
}

#[test]
fn korvold_sees_itself_sacrificed() {
    // "Whenever you sacrifice a permanent, put a +1/+1 counter on Korvold and draw a card."
    supported("Korvold, Fae-Cursed King");
    let mut g = game2();
    let korvold = put(&mut g, 0, "Korvold, Fae-Cursed King");
    let before = g.players[0].hand.len();
    altar(&mut g, korvold);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn korvold_sees_what_is_sacrificed_with_it() {
    supported("Living Death");
    let mut g = game2();
    put(&mut g, 0, "Korvold, Fae-Cursed King");
    for _ in 0..2 {
        put(&mut g, 0, "Grizzly Bears");
    }
    let before = g.players[0].hand.len();
    let c = hand(&mut g, 0, "Living Death");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), before + 3, "itself and both Bears");
}

/// Seat 0 pays Zopandrel's "Sacrifice two other creatures", picking `a` first, and everything
/// resolves with `f`.
fn zopandrel(g: &mut Game, a: ObjId, b: ObjId, mut f: impl FnMut(&Game) -> Action) {
    supported("Zopandrel, Hunger Dominus");
    let z = put(g, 0, "Zopandrel, Hunger Dominus");
    act(g, Action::ActivateWith(z, 0, a));
    run(g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(b)) {
            Action::Pick(b)
        } else {
            f(g)
        }
    });
    assert!(!alive(g, a) && !alive(g, b));
}

/// Both orders of two permanents.
fn both_orders(a: ObjId, b: ObjId) -> [(ObjId, ObjId); 2] {
    [(a, b), (b, a)]
}

#[test]
fn korvold_sees_what_is_sacrificed_with_it_as_a_cost() {
    // One cost takes both at once (CR 603.10a), whichever is picked first.
    for order in 0..2 {
        let mut g = game2();
        let korvold = put(&mut g, 0, "Korvold, Fae-Cursed King");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let before = g.players[0].hand.len();
        let (a, b) = both_orders(korvold, bears)[order];
        zopandrel(&mut g, a, b, first);
        assert_eq!(
            g.players[0].hand.len(),
            before + 2,
            "order {order}: itself and the Bears"
        );
    }
}

#[test]
fn a_korvold_that_stays_sees_both_sacrificed_as_a_cost() {
    let mut g = game2();
    put(&mut g, 0, "Korvold, Fae-Cursed King");
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    let before = g.players[0].hand.len();
    zopandrel(&mut g, a, b, first);
    assert_eq!(g.players[0].hand.len(), before + 2);
}

#[test]
fn skittering_precursor_sees_the_bears_sacrificed_with_it_in_either_order() {
    // As a cost, picked first or second.
    for order in 0..2 {
        let mut g = game2();
        let precursor = put(&mut g, 0, "Skittering Precursor");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let (a, b) = both_orders(precursor, bears)[order];
        zopandrel(&mut g, a, b, first);
        assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 2, "order {order}");
    }
    // Living Death: older or newer than the Bears on the battlefield.
    for bears_first in [false, true] {
        let mut g = game2();
        if bears_first {
            put(&mut g, 0, "Grizzly Bears");
        }
        put(&mut g, 0, "Skittering Precursor");
        if !bears_first {
            put(&mut g, 0, "Grizzly Bears");
        }
        let death = hand(&mut g, 0, "Living Death");
        cast_with(&mut g, death, first);
        assert_eq!(
            tokens(&g, 0, "Eldrazi Spawn").len(),
            2,
            "the Bears first: {bears_first}"
        );
    }
}

#[test]
fn mayhem_devil_sees_what_is_sacrificed_with_it_in_either_order() {
    // "Whenever a player sacrifices a permanent, this creature deals 1 damage to any target."
    supported("Mayhem Devil");
    for order in 0..2 {
        let mut g = game2();
        let devil = put(&mut g, 0, "Mayhem Devil");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let (a, b) = both_orders(devil, bears)[order];
        let before = life(&g)[1];
        zopandrel(&mut g, a, b, |g| {
            let l = g.legal_actions();
            let seat1 = Action::Target(Target::Player(1));
            if l.contains(&seat1) {
                seat1
            } else {
                l[0]
            }
        });
        assert_eq!(life(&g)[1], before - 2, "order {order}: itself and the Bears");
    }
}

#[test]
fn korvold_sees_what_is_picked_with_it_for_an_effect() {
    // Liliana's -4: "Each player sacrifices two creatures of their choice." They are picked one by one
    // and go at once.
    let name = "Liliana, Dreadhorde General";
    supported(name);
    for order in 0..2 {
        let mut g = game2();
        let lili = hand(&mut g, 0, name);
        cast_with(&mut g, lili, first); // enters with its loyalty
        let korvold = put(&mut g, 0, "Korvold, Fae-Cursed King");
        let bears = put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Grizzly Bears"); // stays: there is something to choose
        let (a, b) = both_orders(korvold, bears)[order];
        let before = g.players[0].hand.len();
        act(&mut g, Action::Loyalty(lili, 1));
        run(&mut g, |g| {
            let l = g.legal_actions();
            [Action::Pick(a), Action::Pick(b)]
                .into_iter()
                .find(|x| l.contains(x))
                .unwrap_or(l[0])
        });
        assert!(!alive(&g, korvold) && !alive(&g, bears));
        // Two for Korvold, two for Liliana ("whenever a creature you control dies, draw a card").
        assert_eq!(g.players[0].hand.len(), before + 4, "order {order}");
    }
}

#[test]
fn korvold_sees_what_is_sacrificed_with_it_for_plumb_the_forbidden() {
    // "As an additional cost to cast this spell, you may sacrifice one or more creatures. When you do,
    // copy this spell for each creature sacrificed this way. You draw a card and you lose 1 life."
    let name = "Plumb the Forbidden";
    supported(name);
    for order in 0..2 {
        let mut g = game2();
        let korvold = put(&mut g, 0, "Korvold, Fae-Cursed King");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let (a, b) = both_orders(korvold, bears)[order];
        let before = g.players[0].hand.len();
        let plumb = hand(&mut g, 0, name);
        act(&mut g, Action::CastWith(plumb, a));
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Pick(b)) {
                Action::Pick(b)
            } else {
                l[0]
            }
        });
        assert!(!alive(&g, korvold) && !alive(&g, bears));
        // Korvold's two and the spell's three (itself and two copies).
        assert_eq!(g.players[0].hand.len(), before + 5, "order {order}");
    }
}

/// Everything resolves: every Mayhem Devil's damage goes to its own controller, permanents named `name`
/// are picked first, else the first legal answer.
fn own_faces(g: &mut Game, name: &str) {
    run(g, |g| {
        let l = g.legal_actions();
        let own = Action::Target(Target::Player(g.chooser().expect("a chooser")));
        if l.contains(&own) {
            return own;
        }
        let named = |a: &&Action| matches!(a, Action::Pick(c) if g.def_of(*c).name == name);
        l.iter().find(named).copied().unwrap_or(l[0])
    });
}

/// What each player lost since `before`.
fn lost(g: &Game, before: &[i32]) -> Vec<i32> {
    before.iter().zip(life(g)).map(|(b, now)| b - now).collect()
}

/// Four seats; each of `seats` has the permanents `names`.
fn four_with(seats: std::ops::Range<usize>, names: &[&str]) -> Game {
    let mut g = multi(4);
    for q in seats {
        for name in names {
            supported(name);
            put(&mut g, q, name);
        }
    }
    g
}

/// Seat 0 casts `name`, and everything resolves as `own_faces` says, Mayhem Devils being picked first.
/// What each player lost.
fn cast_and_count(mut g: Game, name: &str) -> Vec<i32> {
    supported(name);
    let before = life(&g);
    let c = hand(&mut g, 0, name);
    act(&mut g, Action::Cast(c));
    own_faces(&mut g, "Mayhem Devil");
    lost(&g, &before)
}

#[test]
fn four_players_sacrifice_at_once_and_each_devil_counts_them_all() {
    // Mayhem Devil: "Whenever a player sacrifices a permanent, this creature deals 1 damage to any
    // target." Fleshbag Marauder: "each player sacrifices a creature of their choice". Four at once (CR
    // 101.4), so each of the four Devils sacrificed sees all four (CR 603.10a).
    let g = four_with(0..4, &["Mayhem Devil", "Grizzly Bears"]);
    assert_eq!(cast_and_count(g, "Fleshbag Marauder"), [4, 4, 4, 4]);

    // Two Devils go, at seats 1 and 2; seat 3's Skittering Precursor counts its own player's only; seat 0
    // sacrifices the Marauder.
    let mut g = four_with(1..3, &["Mayhem Devil"]);
    put(&mut g, 3, "Skittering Precursor");
    let before = life(&g);
    let c = hand(&mut g, 0, "Fleshbag Marauder");
    act(&mut g, Action::Cast(c));
    own_faces(&mut g, "Mayhem Devil");
    assert_eq!(lost(&g, &before), [0, 4, 4, 0]);
    let spawn: Vec<usize> = (0..4).map(|q| tokens(&g, q, "Eldrazi Spawn").len()).collect();
    assert_eq!(spawn, [0, 0, 0, 1]);
}

#[test]
fn plaguecrafters_sacrifices_are_one_event() {
    // "Each player sacrifices a creature or planeswalker of their choice." With a choice, and without.
    let g = four_with(0..4, &["Mayhem Devil", "Grizzly Bears"]);
    assert_eq!(cast_and_count(g, "Plaguecrafter"), [4, 4, 4, 4]);
    let g = four_with(1..4, &["Mayhem Devil"]);
    assert_eq!(cast_and_count(g, "Plaguecrafter"), [0, 4, 4, 4]);
}

#[test]
fn crackling_dooms_sacrifices_are_one_event() {
    // 2 damage to each opponent, and each sacrifices a creature with the greatest power among theirs.
    let g = four_with(1..4, &["Mayhem Devil", "Grizzly Bears"]);
    assert_eq!(cast_and_count(g, "Crackling Doom"), [0, 5, 5, 5]);
    // Two with the greatest power: one is chosen, and the Devil that stays sees the three too.
    let g = four_with(1..4, &["Mayhem Devil", "Mayhem Devil"]);
    assert_eq!(cast_and_count(g, "Crackling Doom"), [0, 8, 8, 8]);
}

#[test]
fn lilianas_ultimate_is_one_event() {
    // "Each opponent chooses a permanent they control of each permanent type and sacrifices the rest":
    // each keeps the Bears.
    supported("Liliana, Dreadhorde General");
    let mut g = game_with(4, 0);
    g.multi_combat = true;
    for q in 1..4 {
        put(&mut g, q, "Mayhem Devil");
        put(&mut g, q, "Grizzly Bears");
    }
    let lili = put(&mut g, 0, "Liliana, Dreadhorde General");
    g.objects[lili.0 as usize].loyalty = 10;
    let before = life(&g);
    act(&mut g, Action::Loyalty(lili, 2));
    own_faces(&mut g, "Grizzly Bears");
    assert_eq!(lost(&g, &before), [0, 3, 3, 3]);
}

#[test]
fn make_an_examples_piles_are_one_event() {
    // "Each opponent separates the creatures they control into two piles. For each opponent, you choose
    // one of their piles. Each opponent sacrifices the creatures in their chosen pile." All go in the
    // first pile, which is the one chosen.
    let g = four_with(1..4, &["Mayhem Devil"]);
    assert_eq!(cast_and_count(g, "Make an Example"), [0, 3, 3, 3]);
}

/// Seat 0 casts `name`; seat `at`'s Mayhem Devil goes, every other seat sacrifices what it's offered
/// first, each having `bears` Bears too. Each Devil trigger hits seat 1. Returns the damage.
fn each_player_sacrifices(n: usize, name: &str, at: usize, bears: usize) -> i32 {
    supported("Mayhem Devil");
    supported(name);
    let mut g = multi(n);
    let devil = put(&mut g, at, "Mayhem Devil");
    for q in 0..n {
        for _ in 0..bears {
            put(&mut g, q, "Grizzly Bears");
        }
    }
    let before = life(&g)[1];
    let c = hand(&mut g, 0, name);
    cast_with(&mut g, c, |g| {
        let l = g.legal_actions();
        [Action::Pick(devil), Action::Target(Target::Player(1))]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert!(!alive(&g, devil), "{name}, {n} seats, seat {at}");
    before - life(&g)[1]
}

#[test]
fn each_player_sacrifices_at_the_same_time() {
    // CR 101.4: the choices are made in turn order, then the sacrifices happen at the same time.
    for n in [2, 4] {
        for at in [0, 1, n - 1] {
            for (name, each) in [
                ("Fleshbag Marauder", 1),
                ("Merciless Executioner", 1),
                ("Barter in Blood", 2),
                ("Tergrid's Shadow", 2),
                ("Taste of Death", 3),
            ] {
                let hit = each_player_sacrifices(n, name, at, each + 1);
                assert_eq!(
                    hit,
                    (n * each) as i32,
                    "{name}, {n} seats, the Devil at seat {at}"
                );
            }
            // One Bears each and the Devil: nothing to choose.
            let hit = each_player_sacrifices(n, "Barter in Blood", at, 1);
            assert_eq!(hit, n as i32 + 1, "{n} seats, the Devil at seat {at}");
        }
    }
}

#[test]
fn a_permanent_already_picked_isnt_offered_again() {
    // The first creature picked is still there as the second is chosen, and can't be chosen twice.
    supported("Barter in Blood");
    let mut g = game2();
    let mine: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Barter in Blood");
    let mut asked = 0;
    cast_with(&mut g, c, |g| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::SacrificeCreatures { .. })) {
            asked += 1;
            assert_eq!(l.len(), 4 - asked);
            assert!(
                mine.iter().all(|&x| alive(g, x)),
                "nothing leaves before the choices are made"
            );
        }
        l[0]
    });
    assert_eq!(asked, 2);
    assert_eq!(mine.iter().filter(|&&x| alive(&g, x)).count(), 1);
}

/// Picks `left` in order when it can; else the target `t` when offered, `No` when offered, or the first
/// legal action.
fn in_order(mut left: Vec<ObjId>, t: Target) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if left.first().is_some_and(|&c| l.contains(&Action::Pick(c))) {
            return Action::Pick(left.remove(0));
        }
        [Action::Target(t), Action::No]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

#[test]
fn dread_returns_three_creatures_are_one_cost() {
    // "Flashback - Sacrifice three creatures."
    supported("Dread Return");
    for at in 0..3 {
        let mut g = game2();
        let korvold = put(&mut g, 0, "Korvold, Fae-Cursed King");
        let mut order = vec![put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears")];
        order.insert(at, korvold);
        let angel = graveyard(&mut g, 0, "Serra Angel");
        let dread = graveyard(&mut g, 0, "Dread Return");
        let before = g.players[0].hand.len();
        act(&mut g, Action::CastFlashback(dread));
        run(&mut g, in_order(order.clone(), Target::Object(angel)));
        assert!(order.iter().all(|&c| !alive(&g, c)) && alive(&g, angel));
        assert_eq!(g.players[0].hand.len(), before + 3, "Korvold picked at {at}");
    }
}

#[test]
fn what_bontu_takes_is_one_event() {
    // "When God-Eternal Bontu enters, sacrifice any number of other permanents, then draw that many cards."
    supported("God-Eternal Bontu");
    for at in 0..3 {
        let mut g = game2();
        let korvold = put(&mut g, 0, "Korvold, Fae-Cursed King");
        let mut order = vec![put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Mind Stone")];
        order.insert(at, korvold);
        let before = g.players[0].hand.len();
        let bontu = hand(&mut g, 0, "God-Eternal Bontu");
        cast_with(&mut g, bontu, in_order(order, Target::Player(1)));
        assert!(!alive(&g, korvold));
        // Three for Bontu, three for Korvold.
        assert_eq!(g.players[0].hand.len(), before + 6, "Korvold picked at {at}");
    }
}

#[test]
#[ignore = "needs core-w4-bugs18: creatures that die together see each other die"]
fn blood_artist_sees_what_is_sacrificed_with_it_die() {
    // "Whenever this creature or another creature dies, target player loses 1 life and you gain 1 life."
    supported("Blood Artist");
    supported("Taste of Death");
    // Taste of Death: "Each player sacrifices three creatures of their choice."
    for choice in [false, true] {
        for artist_first in [true, false] {
            let mut g = game2();
            let mut order = Vec::new();
            if artist_first {
                order.push(put(&mut g, 0, "Blood Artist"));
            }
            order.push(put(&mut g, 0, "Grizzly Bears"));
            order.push(put(&mut g, 0, "Grizzly Bears"));
            if !artist_first {
                order.push(put(&mut g, 0, "Blood Artist"));
            }
            if choice {
                put(&mut g, 0, "Grizzly Bears"); // stays
            }
            let before = life(&g);
            let c = hand(&mut g, 0, "Taste of Death");
            cast_with(&mut g, c, in_order(order.clone(), Target::Player(1)));
            assert!(order.iter().all(|&c| !alive(&g, c)));
            let now = life(&g);
            assert_eq!(
                (now[0] - before[0], before[1] - now[1]),
                (3, 3),
                "a choice: {choice}, the Artist first: {artist_first}"
            );
        }
    }
}

#[test]
fn savra_sees_herself_sacrificed() {
    // Black and green: "Whenever you sacrifice a black creature, you may pay 2 life. If you do, each
    // other player sacrifices a creature of their choice." and "... a green creature, you may gain 2 life."
    supported("Savra, Queen of the Golgari");
    let mut g = game2();
    let savra = put(&mut g, 0, "Savra, Queen of the Golgari");
    let angel = put(&mut g, 1, "Serra Angel");
    altar(&mut g, savra);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard, "their only creature");
    assert_eq!(life(&g), vec![40, 40], "2 life paid and 2 gained");
}

#[test]
fn scavengers_talent_sees_itself_sacrificed() {
    // Level 2: "Whenever you sacrifice a permanent, target player mills two cards." Its level is read as
    // it last existed: `move_to` sets `class_level` to 0 as it leaves.
    supported("Scavenger's Talent");
    let mut g = game2();
    let talent = put(&mut g, 0, "Scavenger's Talent");
    act(&mut g, Action::Activate(talent, 0));
    settle(&mut g);
    let before = g.players[1].graveyard.len();
    felothar(&mut g, talent);
    assert_eq!(g.players[1].graveyard.len(), before + 2);
}

#[test]
fn tolls_of_war_sees_itself_sacrificed() {
    // "Whenever you sacrifice a permanent during your turn, create a 1/1 white Ally creature token."
    supported("Tolls of War");
    let mut g = game2();
    let tolls = put(&mut g, 0, "Tolls of War");
    felothar(&mut g, tolls);
    assert_eq!(tokens(&g, 0, "Ally").len(), 1);
}

#[test]
fn tolls_of_war_sacrificed_after_it_triggered_makes_no_second_ally() {
    // "This ability triggers only once each turn."
    let mut g = game2();
    let tolls = put(&mut g, 0, "Tolls of War");
    let elves = put(&mut g, 0, "Llanowar Elves");
    altar(&mut g, elves);
    assert_eq!(tokens(&g, 0, "Ally").len(), 1);
    felothar(&mut g, tolls);
    assert_eq!(tokens(&g, 0, "Ally").len(), 1);
}

#[test]
fn evin_sees_himself_sacrificed() {
    // "Whenever one or more players sacrifice one or more creatures, you create a tapped Treasure token."
    supported("Evin, Waterdeep Opportunist");
    let mut g = game2();
    let evin = put(&mut g, 0, "Evin, Waterdeep Opportunist");
    altar(&mut g, evin);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn evin_sacrificed_after_he_triggered_makes_no_second_treasure() {
    // "This ability triggers only once each turn."
    let mut g = game2();
    let evin = put(&mut g, 0, "Evin, Waterdeep Opportunist");
    let elves = put(&mut g, 0, "Llanowar Elves");
    altar(&mut g, elves);
    altar(&mut g, evin);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn zhao_doesnt_see_himself_sacrificed() {
    // "Whenever you sacrifice another permanent, creatures you control get +1/+0 until end of turn."
    supported("Zhao, Ruthless Admiral");
    let mut g = game2();
    let zhao = put(&mut g, 0, "Zhao, Ruthless Admiral");
    let bears = put(&mut g, 0, "Grizzly Bears");
    altar(&mut g, zhao);
    assert_eq!(g.power(bears), 2);
    let other = put(&mut g, 0, "Llanowar Elves");
    let zhao = put(&mut g, 0, "Zhao, Ruthless Admiral");
    altar(&mut g, other);
    assert_eq!((g.power(bears), g.power(zhao)), (3, 4), "another one counts");
}

// ---------------------------------------------------------------- "can't block this turn"
//
// CR 611.2c: the set of objects is fixed as the effect begins only if it changes characteristics or
// controllers. One that doesn't "modifies the rules of the game, so it can affect objects that
// weren't affected when that continuous effect began". Sundering Eruption: "Creatures without flying
// can't block this turn."

/// Seat 0 casts Sundering Eruption on a land of the seat to be attacked.
fn erupt(g: &mut Game) {
    let name = "Sundering Eruption // Volcanic Fissure";
    supported(name);
    let land = named(g, attacked(g.n_players()), "Forest")[0];
    let c = hand(g, 0, name);
    cast_with(g, c, pick(vec![obj(land)]));
    assert_eq!(g.obj(land).zone, Zone::Graveyard);
}

/// Seat 0 attacks with `attacker`; whether each of `blockers` may block it. The defending seat needs
/// some creature that can.
fn may_block(g: &mut Game, attacker: ObjId, blockers: &[ObjId]) -> Vec<bool> {
    let q = attacked(g.n_players());
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    if g.n_players() == 2 {
        act(g, Action::Attack(attacker));
    } else {
        act(g, Action::AttackPlayer(attacker, q));
    }
    act(g, Action::FinishAttacks);
    while g.pending != Pending::DeclareBlockers(q) {
        assert!(matches!(g.step, Step::DeclareAttackers | Step::DeclareBlockers));
        act(g, Action::PassPriority);
    }
    let l = g.legal_actions();
    blockers
        .iter()
        .map(|&blocker| l.contains(&Action::Block { blocker, attacker }))
        .collect()
}

#[test]
fn a_creature_that_enters_after_sundering_eruption_cant_block() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = attacked(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, q, "Serra Angel");
        let there = put(&mut g, q, "Aegis Turtle");
        erupt(&mut g);
        let late = put(&mut g, q, "Aegis Turtle");
        let can = may_block(&mut g, bears, &[angel, there, late]);
        assert_eq!(can, [true, false, false], "{n} seats: Angel, Turtle, late Turtle");
    }
}

#[test]
fn a_creature_that_gains_flying_after_sundering_eruption_can_block() {
    // Hamato Guardian Stance: "Target creature gets +1/+3 and gains flying until end of turn."
    supported("Hamato Guardian Stance");
    for n in [2, 4] {
        let mut g = multi(n);
        let q = attacked(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, q, "Serra Angel");
        let turtle = put(&mut g, q, "Aegis Turtle");
        erupt(&mut g);
        let stance = hand(&mut g, 0, "Hamato Guardian Stance");
        cast_with(&mut g, stance, pick(vec![obj(turtle)]));
        assert!(g.keywords(turtle).has(Keywords::FLYING));
        let can = may_block(&mut g, bears, &[angel, turtle]);
        assert_eq!(can, [true, true], "{n} seats: Angel, flying Turtle");
    }
}

// ---------------------------------------------------------------- what can't be sacrificed

/// A creature token of the pool's named `name`, for `p`.
fn put_token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.name == name && d.types.creature)
        .unwrap_or_else(|| panic!("no {name} token"));
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Seat 0's end step this turn, with priority and nothing on the stack.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
}

/// Seat 0's Hithlain Rope ("This artifact can't be sacrificed."), a 4/4 creature this turn: Cyberdrive
/// Awakener entered, and is back in hand.
fn rope_creature(g: &mut Game) -> ObjId {
    supported("Hithlain Rope");
    supported("Cyberdrive Awakener");
    let rope = put(g, 0, "Hithlain Rope");
    let awakener = hand(g, 0, "Cyberdrive Awakener");
    cast_with(g, awakener, first);
    g.move_card(awakener, Zone::Hand);
    assert!(g.types_of(rope).creature);
    rope
}

/// Resolves everything; what `Decision::SacrificeNonland` offers, answered `No`.
fn nonland_offered(g: &mut Game) -> Vec<Action> {
    let mut offered = Vec::new();
    run(g, |g| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::SacrificeNonland)) {
            offered = l;
            return Action::No;
        }
        l[0]
    });
    offered
}

#[test]
fn ziatora_isnt_offered_warrior_tokens_that_cant_be_sacrificed() {
    // Zurgo: "During your end step, Warrior tokens you control have 'This token can't be sacrificed.'"
    // Ziatora: "At the beginning of your end step, you may sacrifice another creature."
    supported("Zurgo, Thunder's Decree");
    supported("Ziatora, the Incinerator");
    for n in [2, 4] {
        let mut g = multi(n);
        let zurgo = put(&mut g, 0, "Zurgo, Thunder's Decree");
        put(&mut g, 0, "Ziatora, the Incinerator");
        let bears = put(&mut g, 0, "Grizzly Bears");
        put_token(&mut g, 0, "Warrior");
        advance(&mut g, |g| {
            matches!(g.decision, Some(Decision::SacrificeAnother { .. }))
        });
        let mut l = g.legal_actions();
        l.sort_by_key(|a| format!("{a:?}"));
        let mut want = vec![Action::Pick(zurgo), Action::Pick(bears), Action::No];
        want.sort_by_key(|a| format!("{a:?}"));
        assert_eq!(l, want, "{n} seats");
    }
}

#[test]
fn hithlain_rope_isnt_offered_to_effects_that_sacrifice_a_permanent() {
    // Felothar: "you may sacrifice a nonland permanent". Witherbloom Charm: "You may sacrifice a
    // permanent."
    supported("Hithlain Rope");
    supported("Felothar, Dawn of the Abzan");
    supported("Witherbloom Charm");
    let mut g = game2();
    let rope = put(&mut g, 0, "Hithlain Rope");
    let felothar = hand(&mut g, 0, "Felothar, Dawn of the Abzan");
    act(&mut g, Action::Cast(felothar));
    let l = nonland_offered(&mut g);
    assert!(l.contains(&Action::Pick(felothar)), "{l:?}");
    assert!(!l.contains(&Action::Pick(rope)), "{l:?}");
    let charm = hand(&mut g, 0, "Witherbloom Charm");
    act(&mut g, Action::CastModal(charm, 0));
    let l = nonland_offered(&mut g);
    assert!(l.contains(&Action::Pick(felothar)), "{l:?}");
    assert!(!l.contains(&Action::Pick(rope)), "{l:?}");
}

#[test]
fn victimize_with_only_hithlain_rope_returns_nothing() {
    // "Sacrifice a creature. If you do, return the chosen cards to the battlefield tapped."
    supported("Victimize");
    let mut g = game2();
    let rope = rope_creature(&mut g);
    let (a, b) = (
        graveyard(&mut g, 0, "Grizzly Bears"),
        graveyard(&mut g, 0, "Serra Angel"),
    );
    let c = hand(&mut g, 0, "Victimize");
    cast_with(&mut g, c, pick(vec![obj(a), obj(b)]));
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "it resolved");
    assert!(alive(&g, rope));
    assert_eq!([g.obj(a).zone, g.obj(b).zone], [Zone::Graveyard; 2]);
}

#[test]
fn a_token_that_couldnt_be_sacrificed_at_the_end_step_stays_for_good() {
    // Kiki-Jiki: "Sacrifice it at the beginning of the next end step", once. Every creature is a Warrior
    // with Maskwood Nexus.
    for name in [
        "Zurgo, Thunder's Decree",
        "Maskwood Nexus",
        "Kiki-Jiki, Mirror Breaker",
    ] {
        supported(name);
    }
    for n in [2, 4] {
        let mut g = multi(n);
        let zurgo = put(&mut g, 0, "Zurgo, Thunder's Decree");
        put(&mut g, 0, "Maskwood Nexus");
        let kiki = put(&mut g, 0, "Kiki-Jiki, Mirror Breaker");
        let bears = put(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Activate(kiki, 0));
        run(&mut g, pick(vec![obj(bears)]));
        let copy = tokens(&g, 0, "Grizzly Bears");
        assert_eq!(copy.len(), 1);
        end_step(&mut g);
        assert!(alive(&g, copy[0]), "{n} seats: your end step");
        advance(&mut g, |g| g.turn == 5 || g.turn == 4 && g.step == Step::Cleanup);
        assert!(alive(&g, copy[0]), "{n} seats: the next player's end step");
        g.move_card(zurgo, Zone::Exile);
        let next = 4 + n as u32;
        advance(&mut g, |g| g.turn == next);
        assert!(alive(&g, copy[0]), "{n} seats: your next end step, without Zurgo");
    }
}

#[test]
fn what_cant_be_sacrificed_cant_pay_a_cost() {
    // Mogg Fanatic: "Sacrifice this creature: ..."; Altar of Dementia: "Sacrifice a creature: ...";
    // Eldrazi Spawn: "Sacrifice this token: Add {C}."
    for name in ["Kiki-Jiki, Mirror Breaker", "Mogg Fanatic", "Altar of Dementia"] {
        supported(name);
    }
    let mut g = game2();
    let zurgo = put(&mut g, 0, "Zurgo, Thunder's Decree");
    put(&mut g, 0, "Maskwood Nexus");
    let kiki = put(&mut g, 0, "Kiki-Jiki, Mirror Breaker");
    let fanatic = put(&mut g, 0, "Mogg Fanatic");
    let altar = put(&mut g, 0, "Altar of Dementia");
    let spawn = put_token(&mut g, 0, "Eldrazi Spawn");
    act(&mut g, Action::Activate(kiki, 0));
    run(&mut g, pick(vec![obj(fanatic)]));
    let copy = tokens(&g, 0, "Mogg Fanatic")[0];
    let can = |g: &Game| {
        let l = g.legal_actions();
        [
            l.contains(&Action::Activate(fanatic, 0)),
            l.contains(&Action::Activate(copy, 0)),
            l.contains(&Action::ActivateWith(altar, 0, zurgo)),
            l.contains(&Action::ActivateWith(altar, 0, copy)),
            g.mana_sources(0).iter().any(|s| s.0 == spawn),
        ]
    };
    assert_eq!(can(&g), [true; 5]);
    end_step(&mut g);
    assert!(alive(&g, copy) && alive(&g, spawn));
    assert_eq!(can(&g), [true, false, true, false, false]);
}

#[test]
fn chatterfangs_x_counts_only_what_can_be_sacrificed() {
    // "{B}, Sacrifice X Squirrels: Target creature gets +X/-X until end of turn."
    supported("Chatterfang, Squirrel General");
    let mut g = game2();
    let zurgo = put(&mut g, 0, "Zurgo, Thunder's Decree");
    put(&mut g, 0, "Maskwood Nexus");
    let chatter = put(&mut g, 0, "Chatterfang, Squirrel General");
    let warriors = [put_token(&mut g, 0, "Warrior"), put_token(&mut g, 0, "Warrior")];
    let bears = put(&mut g, 1, "Grizzly Bears");
    let most = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::ActivateX { id, x, .. } if id == chatter => Some(x),
                _ => None,
            })
            .max()
    };
    assert_eq!(most(&g), Some(4));
    end_step(&mut g);
    assert_eq!(most(&g), Some(2));
    act(
        &mut g,
        Action::ActivateX {
            id: chatter,
            n: 0,
            victim: None,
            x: 2,
        },
    );
    run(&mut g, pick(vec![obj(bears)]));
    assert!(warriors.iter().all(|&w| alive(&g, w)));
    assert_eq!(
        [zurgo, chatter, bears].map(|x| g.obj(x).zone),
        [Zone::Graveyard; 3]
    );
}

#[test]
fn a_player_who_cant_sacrifice_doesnt_when_each_player_does() {
    // Barter in Blood: "Each player sacrifices two creatures of their choice."
    supported("Barter in Blood");
    supported("Sigarda, Host of Herons");
    let bears = |g: &Game| -> Vec<usize> { (0..4).map(|q| named(g, q, "Grizzly Bears").len()).collect() };
    // Seat 2: "Spells and abilities your opponents control can't cause you to sacrifice permanents."
    let mut g = four_with(0..4, &["Grizzly Bears", "Grizzly Bears", "Grizzly Bears"]);
    let sigarda = put(&mut g, 2, "Sigarda, Host of Herons");
    let c = hand(&mut g, 0, "Barter in Blood");
    cast_with(&mut g, c, first);
    assert_eq!(bears(&g), [1, 1, 3, 1]);
    assert!(alive(&g, sigarda));
    // Seat 0's only creature is one that can't be sacrificed.
    let mut g = four_with(1..4, &["Grizzly Bears", "Grizzly Bears", "Grizzly Bears"]);
    let rope = rope_creature(&mut g);
    let c = hand(&mut g, 0, "Barter in Blood");
    cast_with(&mut g, c, first);
    assert_eq!(bears(&g), [0, 1, 1, 1]);
    assert!(alive(&g, rope));
}

#[test]
fn a_finished_saga_that_cant_be_sacrificed_stays() {
    // CR 714.4: with its final chapter's lore counters, its controller sacrifices it. One that can't be
    // sacrificed stays, and nothing was done, so the state-based actions aren't checked again (CR 704.3).
    supported("Summon: Fat Chocobo");
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Zurgo, Thunder's Decree");
        put(&mut g, 0, "Maskwood Nexus");
        let kiki = put(&mut g, 0, "Kiki-Jiki, Mirror Breaker");
        let saga = put(&mut g, 0, "Summon: Fat Chocobo");
        act(&mut g, Action::Activate(kiki, 0));
        run(&mut g, pick(vec![obj(saga)]));
        let copy = tokens(&g, 0, "Summon: Fat Chocobo")[0];
        end_step(&mut g);
        assert!(alive(&g, saga) && alive(&g, copy));
        for x in [saga, copy] {
            g.objects[x.0 as usize].lore = 9;
        }
        for _ in 0..2 {
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
            assert_eq!(g.step, Step::End);
            assert!(!alive(&g, saga), "{n} seats: the card is sacrificed");
            assert!(alive(&g, copy), "{n} seats: the Warrior token can't be");
        }
        turn_of(&mut g, 4, 1);
        assert!(!alive(&g, copy), "{n} seats: it can be now");
    }
}

#[test]
fn egon_turned_into_hithlain_rope_isnt_sacrificed_but_draws() {
    // "At the beginning of your upkeep, exile two cards from your graveyard. If you can't, sacrifice Egon
    // and draw a card." Mirrorform, in response: "Each nonland permanent you control becomes a copy of
    // target non-Aura permanent."
    let name = "Egon, God of Death // Throne of Death";
    supported(name);
    supported("Mirrorform");
    for (n, rope) in [(2, false), (2, true), (4, false), (4, true)] {
        let mut g = multi(n);
        let egon = put(&mut g, 0, name);
        let theirs = put(&mut g, 1, "Hithlain Rope");
        let turn = 3 + n as u32;
        advance(&mut g, |g| {
            (g.turn, g.step, g.items.len()) == (turn, Step::Upkeep, 1) && g.pending == Pending::Priority(0)
        });
        for c in g.players[0].graveyard.clone() {
            g.move_card(c, Zone::Exile);
        }
        let cards = g.players[0].hand.len();
        if rope {
            let c = hand(&mut g, 0, "Mirrorform");
            cast_with(&mut g, c, pick(vec![obj(theirs)]));
        } else {
            settle(&mut g);
        }
        assert_eq!(g.step, Step::Upkeep);
        assert_eq!(alive(&g, egon), rope, "{n} seats");
        assert_eq!(
            g.players[0].hand.len(),
            cards + 1,
            "{n} seats, Mirrorform: {rope}"
        );
    }
}

/// Everything resolves; what each choice offers, answered `No`.
fn say_no(g: &mut Game) -> Vec<Vec<Action>> {
    let mut offered = Vec::new();
    run(g, |g| {
        offered.push(g.legal_actions());
        Action::No
    });
    offered
}

#[test]
fn mogis_doesnt_offer_a_creature_that_cant_be_sacrificed() {
    // "At the beginning of each opponent's upkeep, Mogis deals 2 damage to that player unless they
    // sacrifice a creature of their choice."
    supported("Mogis, God of Slaughter");
    supported("Leyline of Anticipation");
    supported("Cyberdrive Awakener");
    let upkeep = |g: &mut Game| {
        advance(g, |g| {
            (g.turn, g.step, g.items.len()) == (4, Step::Upkeep, 1) && g.pending == Pending::Priority(1)
        });
    };
    for (n, with_bears) in [(2, false), (2, true), (4, false), (4, true)] {
        // In response, seat 1's Rope becomes a creature.
        let mut g = multi(n);
        put(&mut g, 0, "Mogis, God of Slaughter");
        put(&mut g, 1, "Leyline of Anticipation");
        let rope = put(&mut g, 1, "Hithlain Rope");
        let bears = with_bears.then(|| put(&mut g, 1, "Grizzly Bears"));
        upkeep(&mut g);
        let awakener = hand(&mut g, 1, "Cyberdrive Awakener");
        act(&mut g, Action::Cast(awakener));
        advance(&mut g, |g| {
            g.types_of(rope).creature && g.items.len() == 1 && g.pending == Pending::Priority(1)
        });
        g.move_card(awakener, Zone::Hand);
        let before = life(&g)[1];
        let offered = say_no(&mut g);
        let want: Vec<Vec<Action>> = bears
            .map(|b| vec![Action::Pick(b), Action::No])
            .into_iter()
            .collect();
        assert_eq!(offered, want, "{n} seats");
        assert_eq!(life(&g)[1], before - 2, "{n} seats");
        assert!(alive(&g, rope));
    }
    for n in [2, 4] {
        // Sigarda's ruling (2018-12-07): her controller can't choose to sacrifice.
        let mut g = multi(n);
        put(&mut g, 0, "Mogis, God of Slaughter");
        let sigarda = put(&mut g, 1, "Sigarda, Host of Herons");
        let bears = put(&mut g, 1, "Grizzly Bears");
        upkeep(&mut g);
        let before = life(&g)[1];
        assert_eq!(say_no(&mut g), Vec::<Vec<Action>>::new(), "{n} seats");
        assert_eq!(life(&g)[1], before - 2, "{n} seats");
        assert!(alive(&g, sigarda) && alive(&g, bears));
    }
}

#[test]
fn killing_wave_lets_a_player_who_cant_sacrifice_pay_or_not() {
    // "For each creature, its controller sacrifices it unless they pay X life." With Sigarda the player
    // still chooses for each one; without paying, it stays.
    supported("Killing Wave");
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let rope = rope_creature(&mut g);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = [
            put(&mut g, q, "Sigarda, Host of Herons"),
            put(&mut g, q, "Grizzly Bears"),
        ];
        let before = life(&g);
        let c = hand(&mut g, 0, "Killing Wave");
        act(&mut g, Action::CastX(c, 3));
        // Seat q pays for one of its two; seat 0 for nothing.
        let mut asked = vec![0; n];
        run(&mut g, |g| {
            let l = g.legal_actions();
            assert!(l.contains(&Action::Yes) && l.contains(&Action::No), "{l:?}");
            let p = g.chooser().expect("a chooser");
            asked[p] += 1;
            if p == q && asked[p] == 1 {
                Action::Yes
            } else {
                Action::No
            }
        });
        assert_eq!((asked[0], asked[q]), (2, 2), "{n} seats");
        assert!(theirs.iter().all(|&x| alive(&g, x)), "{n} seats");
        assert!(alive(&g, rope), "{n} seats: nor can the Rope be");
        assert!(!alive(&g, bears), "{n} seats");
        let mut want = before;
        want[q] -= 3;
        assert_eq!(life(&g), want, "{n} seats");
    }
}

#[test]
fn spelltithe_enforcer_lets_sigardas_controller_pay_or_not() {
    // "Whenever an opponent casts a spell, that player sacrifices a permanent of their choice unless they
    // pay {1}."
    supported("Spelltithe Enforcer");
    for (n, pays) in [(2, false), (2, true), (4, false), (4, true)] {
        let mut g = multi(n);
        put(&mut g, 0, "Spelltithe Enforcer");
        put(&mut g, 1, "Sigarda, Host of Herons");
        advance(&mut g, |g| g.pending == Pending::Priority(1));
        let bolt = hand(&mut g, 1, "Lightning Bolt");
        let (there, lands) = (g.permanents(1).count(), untapped_lands(&g, 1));
        let mut asked = 0;
        cast_with(&mut g, bolt, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Yes) {
                assert_eq!(g.chooser(), Some(1));
                asked += 1;
                return if pays { Action::Yes } else { Action::No };
            }
            let face = Action::Target(Target::Player(0));
            assert!(l.contains(&face), "nothing to sacrifice is offered: {l:?}");
            face
        });
        assert_eq!(asked, 1, "{n} seats");
        assert_eq!(g.permanents(1).count(), there, "{n} seats");
        assert_eq!(untapped_lands(&g, 1), lands - 1 - pays as usize, "{n} seats");
    }
}

#[test]
fn an_x_cost_with_another_creature_offers_only_what_can_be_sacrificed() {
    // No live card has both {X} and "Sacrifice another creature" in one cost, so Bontu's gets an {X}.
    supported("Bontu the Glorified");
    let mut g = game2();
    let mut defs = (*g.defs).clone();
    defs[cid("Bontu the Glorified")].activated[0].mana.x = 1;
    g.defs = std::sync::Arc::new(defs);
    let zurgo = put(&mut g, 0, "Zurgo, Thunder's Decree");
    let bontu = put(&mut g, 0, "Bontu the Glorified");
    let warrior = put_token(&mut g, 0, "Warrior");
    let victims = |g: &Game| {
        let mut v: Vec<ObjId> = g
            .legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::ActivateX { id, victim, .. } if id == bontu => victim,
                _ => None,
            })
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    assert_eq!(victims(&g), [zurgo, warrior]);
    end_step(&mut g);
    assert_eq!(victims(&g), [zurgo]);
}
