//! Cards push 3, core lane I: beam me up (bolt-core's game/w3c_i.rs). Scripts in
//! src/scripts/w3_c_i.rs. Helpers copied from tests/w3_s18.rs.
#![allow(dead_code)]

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::game::{BEAM_CAST, BEAM_SCOTTY_CAST, MAX_SEATS};
use bolt_core::{Action, CardDef, CommanderOptions, Decision, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game at player 0's first main phase on turn 3: `lands` of each basic land
/// for each player, libraries of Plains, on the card definitions `defs`.
fn game_defs(defs: Arc<Vec<CardDef>>, n: usize, lands: &[(&str, usize)]) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    if n > 2 {
        g.multi_combat = true;
    }
    for p in 0..n {
        for &(land, k) in lands {
            for _ in 0..k {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

fn game_lands(n: usize, lands: &[(&str, usize)]) -> Game {
    game_defs(set("CMD").unwrap().defs.clone(), n, lands)
}

/// Five of each basic land for each player.
fn game_n(n: usize) -> Game {
    game_lands(
        n,
        &[
            ("Plains", 5),
            ("Island", 5),
            ("Swamp", 5),
            ("Mountain", 5),
            ("Forest", 5),
        ],
    )
}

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

fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && !g.obj(x).tapped)
        .count()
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

/// The first of `want` that's legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn at(id: ObjId) -> Action {
    Action::Target(Target::Object(id))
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

/// Seat `q`'s turn `turn`, played through, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

fn beam_of(card: ObjId) -> Action {
    Action::CastFromGraveyardAs(card, BEAM_CAST)
}

fn scotty_of(card: ObjId) -> Action {
    Action::CastFromGraveyardAs(card, BEAM_SCOTTY_CAST)
}

/// Begins the cast `a` and returns `creature` for it; stops at the next choice.
fn begin(g: &mut Game, a: Action, creature: ObjId) {
    act(g, a);
    assert!(matches!(g.decision, Some(Decision::W3cIBeamCreature { .. })));
    act(g, Action::Pick(creature));
}

/// Beams `card` up returning `creature`, answering with the first legal of `want`, and resolves it.
fn beam(g: &mut Game, card: ObjId, creature: ObjId, want: Vec<Action>) {
    begin(g, beam_of(card), creature);
    run(g, prefer(want));
    assert_eq!(zone(g, card), Zone::Exile, "exiled once it left the stack");
    assert_eq!(zone(g, creature), Zone::Hand);
}

/// The creatures `W3cIBeamCreature` offers for `a`.
fn returnable(g: &Game, a: Action) -> Vec<ObjId> {
    let mut h = g.clone();
    act(&mut h, a);
    match h.decision {
        Some(Decision::W3cIBeamCreature { options, .. }) => options,
        d => panic!("{d:?}"),
    }
}

/// Every answer is one the table can show and send. No passing `_`: a new Action kind breaks this.
fn known(a: Action) -> bool {
    match a {
        Action::Keep
        | Action::Mulligan
        | Action::Bottom(_)
        | Action::PassPriority
        | Action::PlayLand(_)
        | Action::Cast(_)
        | Action::Activate(..)
        | Action::ActivateWith(..)
        | Action::CastKicked(_)
        | Action::CastWith(..)
        | Action::CastFlashback(_)
        | Action::CastModal(..)
        | Action::CastAlternative(_)
        | Action::CastX(..)
        | Action::AttackPlaneswalker(..)
        | Action::Loyalty(..)
        | Action::ActivateX { .. }
        | Action::Target(_)
        | Action::Yes
        | Action::No
        | Action::Pick(_)
        | Action::Mode(_)
        | Action::Attack(_)
        | Action::FinishAttacks
        | Action::Block { .. }
        | Action::ResetBlocks
        | Action::FinishBlocks
        | Action::Discard(_)
        | Action::Amount(_)
        | Action::CastFromGraveyard(_)
        | Action::CastFromGraveyardAs(..)
        | Action::CastHarmonize(..)
        | Action::CastOmen(_)
        | Action::ChoosePlayer(_)
        | Action::AttackPlayer(..) => true,
        Action::TapForMana(..) => false,
    }
}

#[test]
fn every_lane_w3_c_i_card_is_supported() {
    for name in bolt_cards::scripts::W3_C_I_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

// ---- the mechanic ----

#[test]
fn the_creature_decision_offers_each_creature_and_returns_the_one_picked() {
    let mut g = game_n(2);
    let (a, b) = (put(&mut g, 0, "Llanowar Elves"), put(&mut g, 0, "Elvish Mystic"));
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let card = graveyard(&mut g, 0, "Open Communications");
    let library = g.players[0].library.len();
    act(&mut g, beam_of(card));
    let Some(Decision::W3cIBeamCreature { card: asked, .. }) = g.decision else {
        panic!("{:?}", g.decision);
    };
    assert_eq!(asked, card);
    assert_eq!(g.pending, Pending::Decide(0));
    let l = g.legal_actions();
    assert!(!l.is_empty() && l.iter().all(|&x| known(x)));
    assert_eq!(l, vec![Action::Pick(a), Action::Pick(b)], "yours only");
    act(&mut g, Action::Pick(b));
    // Returned as the cost is paid, before anyone can respond.
    assert_eq!(g.pending, Pending::Priority(0));
    assert_eq!((zone(&g, card), zone(&g, b)), (Zone::Stack, Zone::Hand));
    assert_eq!(
        (zone(&g, a), zone(&g, theirs)),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert_eq!(untapped_lands(&g, 0), 25 - 3 + usize::from(g.obj(a).tapped));
    run(&mut g, first);
    assert_eq!(g.players[0].library.len(), library - 1);
    assert_eq!(zone(&g, card), Zone::Exile);
    assert!(!can(&g, beam_of(card)));
}

#[test]
fn the_way_decision_offers_the_modes_and_casts_the_one_picked() {
    let mut g = game_n(2);
    put(&mut g, 0, "Scotty, Miracle Worker");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let charm = graveyard(&mut g, 0, "Boros Charm");
    act(&mut g, scotty_of(charm));
    act(&mut g, Action::Pick(elf));
    let Some(Decision::W3cIBeamWay { card, creature, .. }) = g.decision else {
        panic!("{:?}", g.decision);
    };
    assert_eq!((card, creature), (charm, elf));
    let l = g.legal_actions();
    assert!(!l.is_empty() && l.iter().all(|&x| known(x)));
    let modes: Vec<Action> = (0..3).map(|m| Action::CastModal(charm, m)).collect();
    assert_eq!(l, modes);
    assert_eq!(zone(&g, elf), Zone::Battlefield, "nothing is paid yet");
    act(&mut g, Action::CastModal(charm, 0));
    run(&mut g, prefer(vec![Action::Target(Target::Player(1))]));
    assert_eq!(g.players[1].life, 36);
    assert_eq!((zone(&g, charm), zone(&g, elf)), (Zone::Exile, Zone::Hand));
}

#[test]
fn without_a_creature_or_the_mana_it_is_not_offered() {
    let mut g = game_lands(2, &[("Island", 3)]);
    let card = graveyard(&mut g, 0, "Open Communications");
    put(&mut g, 1, "Llanowar Elves");
    assert!(!can(&g, beam_of(card)), "no creature of yours");
    put(&mut g, 0, "Goblin Electromancer");
    assert!(can(&g, beam_of(card)));
    let mut poor = game_lands(2, &[("Island", 2)]);
    let card = graveyard(&mut poor, 0, "Open Communications");
    put(&mut poor, 0, "Zealous Conscripts");
    assert!(!can(&poor, beam_of(card)), "two mana for {{2}}{{U}}");
}

#[test]
fn increases_and_reductions_change_the_beam_cost() {
    let mut g = game_lands(2, &[("Island", 3)]);
    let card = graveyard(&mut g, 0, "Open Communications");
    let other = put(&mut g, 0, "Zealous Conscripts");
    assert!(can(&g, beam_of(card)));
    put(&mut g, 1, "Thalia, Guardian of Thraben");
    assert!(!can(&g, beam_of(card)), "{{3}}{{U}} with Thalia");
    let mentor = put(&mut g, 0, "Goblin Electromancer");
    assert!(can(&g, beam_of(card)));
    // Returned as a cost: the reduction was locked in before it left (CR 601.2f).
    begin(&mut g, beam_of(card), mentor);
    assert_eq!((zone(&g, card), zone(&g, mentor)), (Zone::Stack, Zone::Hand));
    assert_eq!((untapped_lands(&g, 0), zone(&g, other)), (0, Zone::Battlefield));
}

#[test]
fn a_sorcery_is_beamed_only_at_sorcery_speed() {
    let mut g = game_n(2);
    put(&mut g, 0, "Zealous Conscripts");
    let card = graveyard(&mut g, 0, "Open Communications");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    assert!(!can(&g, beam_of(card)), "something is on the stack");
    run(&mut g, first);
    assert!(can(&g, beam_of(card)));
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
    assert!(!can(&g, beam_of(card)));
    advance(&mut g, |g| {
        (g.turn, g.step) == (4, Step::Main1) && g.pending == Pending::Priority(0)
    });
    assert!(!can(&g, beam_of(card)), "an opponent's turn");
}

#[test]
fn cast_from_hand_it_goes_to_the_graveyard() {
    let mut g = game_n(2);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let card = hand(&mut g, 0, "Open Communications");
    assert!(!can(&g, beam_of(card)));
    act(&mut g, Action::Cast(card));
    run(&mut g, first);
    assert_eq!(
        (zone(&g, card), zone(&g, elf)),
        (Zone::Graveyard, Zone::Battlefield)
    );
    assert!(can(&g, beam_of(card)));
}

#[test]
fn a_countered_beam_cast_is_exiled() {
    for (name, to_hand) in [("Counterspell", false), ("Remand", true)] {
        let mut g = game_n(2);
        let elf = put(&mut g, 0, "Llanowar Elves");
        let card = graveyard(&mut g, 0, "Open Communications");
        let counter = hand(&mut g, 1, name);
        begin(&mut g, beam_of(card), elf);
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::Cast(counter));
        run(&mut g, prefer(vec![at(card)]));
        assert_eq!(zone(&g, card), Zone::Exile, "{name}");
        assert_eq!(zone(&g, elf), Zone::Hand, "the cost stays paid");
        // The same card countered from hand goes where the counterspell says.
        let mut g = game_n(2);
        let card = hand(&mut g, 0, "Open Communications");
        let counter = hand(&mut g, 1, name);
        act(&mut g, Action::Cast(card));
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::Cast(counter));
        run(&mut g, prefer(vec![at(card)]));
        let want = if to_hand { Zone::Hand } else { Zone::Graveyard };
        assert_eq!(zone(&g, card), want, "{name}");
    }
}

#[test]
fn a_beam_cast_without_its_target_is_exiled() {
    let mut g = game_n(2);
    let (elf, theirs) = (put(&mut g, 0, "Llanowar Elves"), put(&mut g, 1, "Elvish Mystic"));
    let card = graveyard(&mut g, 0, "Energize");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    begin(&mut g, beam_of(card), elf);
    act(&mut g, at(theirs));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, prefer(vec![at(theirs)]));
    assert_eq!((zone(&g, theirs), zone(&g, card)), (Zone::Graveyard, Zone::Exile));
}

#[test]
fn a_token_returned_ceases_to_exist() {
    let mut g = game_n(2);
    let action = hand(&mut g, 0, "Boarding Action");
    act(&mut g, Action::Cast(action));
    run(&mut g, first);
    let klingon = g.creatures(0).next().expect("a token");
    assert!(g.is_token(klingon));
    let card = graveyard(&mut g, 0, "Open Communications");
    let cards = g.players[0].hand.len();
    begin(&mut g, beam_of(card), klingon);
    assert_eq!(g.creatures(0).count(), 0);
    run(&mut g, first);
    assert_eq!(g.players[0].hand.len(), cards + 1, "only the card drawn");
    assert_eq!(zone(&g, card), Zone::Exile);
}

#[test]
fn a_stolen_creature_goes_to_its_owners_hand() {
    let mut g = game_n(4);
    let theirs = put(&mut g, 2, "Llanowar Elves");
    let claim = hand(&mut g, 0, "Claim the Firstborn");
    act(&mut g, Action::Cast(claim));
    run(&mut g, prefer(vec![at(theirs)]));
    assert_eq!(g.obj(theirs).controller, 0);
    let card = graveyard(&mut g, 0, "Open Communications");
    begin(&mut g, beam_of(card), theirs);
    assert!(g.players[2].hand.contains(&theirs) && !g.players[0].hand.contains(&theirs));
}

#[test]
fn a_creature_can_tap_for_the_mana_and_be_returned_but_not_be_sacrificed_for_it() {
    let mut g = game_lands(2, &[("Island", 2)]);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let card = graveyard(&mut g, 0, "Open Communications");
    begin(&mut g, beam_of(card), elf);
    assert_eq!((zone(&g, card), zone(&g, elf)), (Zone::Stack, Zone::Hand));
    // Tinder Wall makes {R}{R} by being sacrificed, so it can't also be returned.
    let mut g = game_lands(2, &[("Island", 2)]);
    let wall = put(&mut g, 0, "Tinder Wall");
    let card = graveyard(&mut g, 0, "Open Communications");
    assert!(!can(&g, beam_of(card)));
    let other = put(&mut g, 0, "Zealous Conscripts");
    assert_eq!(returnable(&g, beam_of(card)), vec![other]);
    begin(&mut g, beam_of(card), other);
    assert_eq!((zone(&g, wall), zone(&g, other)), (Zone::Graveyard, Zone::Hand));
}

/// CR 903.9b lets the owner choose between the hand and the command zone. The engine doesn't ask:
/// `Game::move_to` always sends a commander headed for a hand to the command zone, for every bounce.
#[test]
fn a_commander_returned_goes_to_the_command_zone_unasked() {
    for choice in [false, true] {
        let mut g = game_n(2);
        g.commander_choice = choice; // asks about graveyards and exile only
        let commander = g.command.iter().copied().find(|&c| g.obj(c).owner == 0).unwrap();
        act(&mut g, Action::Cast(commander));
        run(&mut g, first);
        assert_eq!(zone(&g, commander), Zone::Battlefield);
        let card = graveyard(&mut g, 0, "Open Communications");
        begin(&mut g, beam_of(card), commander);
        assert_eq!(
            (zone(&g, commander), zone(&g, card)),
            (Zone::Command, Zone::Stack)
        );
        run(&mut g, |g| panic!("asked {:?}", g.decision));
        assert_eq!(
            (zone(&g, commander), zone(&g, card)),
            (Zone::Command, Zone::Exile)
        );
    }
}

#[test]
fn an_unpayable_beam_cast_rolls_back_to_the_graveyard() {
    // Both after the creature alone, and after a way to cast it was picked too.
    for way in [false, true] {
        let mut g = game_n(2);
        put(&mut g, 0, "Scotty, Miracle Worker");
        let elf = put(&mut g, 0, "Llanowar Elves");
        let name = if way { "Boros Charm" } else { "Open Communications" };
        let card = graveyard(&mut g, 0, name);
        let a = if way { scotty_of(card) } else { beam_of(card) };
        g.fail_next_payment = true;
        begin(&mut g, a, elf);
        if way {
            act(&mut g, Action::CastModal(card, 1));
        }
        assert_eq!(g.pending, Pending::Priority(0));
        assert_eq!(
            (zone(&g, card), zone(&g, elf)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!(untapped_lands(&g, 0), 25);
        assert!(!can(&g, a), "not offered again this step");
    }
}

#[test]
fn a_game_without_beam_cards_is_untouched() {
    let mut g = game_n(4);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let twice = graveyard(&mut g, 0, "Think Twice");
    let rites = hand(&mut g, 0, "Village Rites");
    graveyard(&mut g, 0, "Lightning Bolt");
    assert!(!g.w3ci.on);
    let beams = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .any(|a| matches!(a, Action::CastFromGraveyardAs(..)))
    };
    assert!(!beams(&g));
    // Flashback and a creature sacrificed as a cost, as before; and the same with a beam card about.
    for on in [false, true] {
        let mut g = g.clone();
        if on {
            graveyard(&mut g, 1, "Open Communications");
        }
        assert_eq!(g.w3ci.on, on);
        assert!(!beams(&g), "an opponent's card");
        act(&mut g, Action::CastFlashback(twice));
        run(&mut g, first);
        assert_eq!(zone(&g, twice), Zone::Exile);
        act(&mut g, Action::CastWith(rites, elf));
        run(&mut g, first);
        assert_eq!(
            (zone(&g, rites), zone(&g, elf)),
            (Zone::Graveyard, Zone::Graveyard)
        );
    }
}

// ---- Scotty, Miracle Worker ----

#[test]
fn scotty_gives_beam_to_instants_and_sorceries_and_stays() {
    let mut g = game_n(2);
    let scotty = put(&mut g, 0, "Scotty, Miracle Worker");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let bear = graveyard(&mut g, 0, "Llanowar Elves");
    let theirs = graveyard(&mut g, 1, "Lightning Bolt");
    assert!(!can(&g, scotty_of(bolt)), "Scotty can't be beamed up for it");
    let elf = put(&mut g, 0, "Elvish Mystic");
    assert_eq!(returnable(&g, scotty_of(bolt)), vec![elf]);
    assert!(!can(&g, scotty_of(bear)) && !can(&g, scotty_of(theirs)));
    begin(&mut g, scotty_of(bolt), elf);
    act(&mut g, Action::Target(Target::Player(1)));
    assert_eq!(untapped_lands(&g, 0), 24);
    run(&mut g, first);
    assert_eq!(g.players[1].life, 37);
    assert_eq!(
        (zone(&g, bolt), zone(&g, elf), zone(&g, scotty)),
        (Zone::Exile, Zone::Hand, Zone::Battlefield)
    );
}

#[test]
fn scotty_works_during_your_main_phases_only() {
    let mut g = game_n(4);
    for p in 0..2 {
        put(&mut g, p, "Scotty, Miracle Worker");
        put(&mut g, p, "Elvish Mystic");
    }
    let bolts: Vec<ObjId> = (0..4).map(|p| graveyard(&mut g, p, "Lightning Bolt")).collect();
    assert!(can(&g, scotty_of(bolts[0])));
    // An instant with something on the stack, still in the main phase.
    let card = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(card));
    act(&mut g, Action::Target(Target::Player(1)));
    assert!(can(&g, scotty_of(bolts[0])));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    assert!(!can(&g, scotty_of(bolts[1])), "not seat 1's main phase");
    run(&mut g, first);
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
    assert!(!can(&g, scotty_of(bolts[0])));
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    assert!(can(&g, scotty_of(bolts[0])));
    turn_of(&mut g, 4, 1);
    assert!(can(&g, scotty_of(bolts[1])) && !can(&g, scotty_of(bolts[0])));
    turn_of(&mut g, 5, 2);
    assert!(!can(&g, scotty_of(bolts[2])), "seat 2 has no Scotty");
}

#[test]
fn a_printed_beam_card_has_both_costs_with_scotty() {
    let mut g = game_lands(2, &[("Island", 1)]);
    let scotty = put(&mut g, 0, "Scotty, Miracle Worker");
    let card = graveyard(&mut g, 0, "Open Communications");
    let other = put(&mut g, 0, "Zealous Conscripts");
    assert!(
        can(&g, scotty_of(card)) && !can(&g, beam_of(card)),
        "{{U}}, not {{2}}{{U}}"
    );
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Island");
    assert_eq!(returnable(&g, scotty_of(card)), vec![other]);
    assert_eq!(
        returnable(&g, beam_of(card)),
        vec![scotty, other],
        "the printed one can return Scotty"
    );
    beam(&mut g, card, scotty, vec![]);
}

#[test]
fn an_additional_cost_is_paid_with_another_creature() {
    let mut g = game_n(2);
    let scotty = put(&mut g, 0, "Scotty, Miracle Worker");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let rites = graveyard(&mut g, 0, "Village Rites");
    begin(&mut g, scotty_of(rites), elf);
    // The elf is returned, so only Scotty is left to sacrifice: the one way there is.
    assert_eq!((zone(&g, elf), zone(&g, scotty)), (Zone::Hand, Zone::Graveyard));
    run(&mut g, first);
    assert_eq!(zone(&g, rites), Zone::Exile);
}

#[test]
fn discards_as_an_additional_cost_are_picked() {
    let mut g = game_n(2);
    put(&mut g, 0, "Scotty, Miracle Worker");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let reunion = graveyard(&mut g, 0, "Cathartic Reunion");
    g.players[0].hand.clear();
    let kept = hand(&mut g, 0, "Sol Ring");
    assert!(!can(&g, scotty_of(reunion)), "two cards to discard");
    let (a, b) = (hand(&mut g, 0, "Plains"), hand(&mut g, 0, "Plains"));
    begin(&mut g, scotty_of(reunion), elf);
    assert!(matches!(
        g.decision,
        Some(Decision::DiscardCardsForCost { need: 2, .. })
    ));
    let mut off = g.clone();
    act(&mut off, Action::No); // called off: nothing happened, and it can begin again
    assert_eq!(
        (zone(&off, reunion), zone(&off, elf)),
        (Zone::Graveyard, Zone::Battlefield)
    );
    assert!(can(&off, scotty_of(reunion)));
    act(&mut g, Action::Pick(a));
    act(&mut g, Action::Pick(b));
    assert_eq!(
        (zone(&g, a), zone(&g, b), zone(&g, kept)),
        (Zone::Graveyard, Zone::Graveyard, Zone::Hand)
    );
    run(&mut g, first);
    assert_eq!((zone(&g, reunion), zone(&g, elf)), (Zone::Exile, Zone::Hand));
    assert_eq!(g.players[0].hand.len(), 1 + 1 + 3);
}

#[test]
fn x_kicks_and_a_modal_x_are_chosen() {
    // {X}, and "shuffle it into its owner's library" gives way to the exile.
    let mut g = game_lands(2, &[("Island", 5)]);
    put(&mut g, 0, "Scotty, Miracle Worker");
    let other = put(&mut g, 0, "Zealous Conscripts");
    let zenith = graveyard(&mut g, 0, "Blue Sun's Zenith");
    begin(&mut g, scotty_of(zenith), other);
    let xs: Vec<Action> = (0..3).map(|x| Action::CastX(zenith, x)).collect();
    assert_eq!(g.legal_actions(), xs);
    act(&mut g, Action::CastX(zenith, 2));
    let library = g.players[1].library.len();
    run(&mut g, prefer(vec![Action::Target(Target::Player(1))]));
    assert_eq!(g.players[1].library.len(), library - 2);
    assert_eq!(zone(&g, zenith), Zone::Exile);
    // Kicker.
    let mut g = game_n(2);
    put(&mut g, 0, "Scotty, Miracle Worker");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Elvish Mystic");
    let tear = graveyard(&mut g, 0, "Tear Asunder");
    begin(&mut g, scotty_of(tear), elf);
    run(&mut g, prefer(vec![at(theirs)]));
    assert_eq!(
        (zone(&g, theirs), zone(&g, tear)),
        (Zone::Exile, Zone::Exile),
        "kicked: no artifact to hit"
    );
    // A modal spell with {X}.
    let mut g = game_n(2);
    put(&mut g, 0, "Scotty, Miracle Worker");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let command = graveyard(&mut g, 0, "Kozilek's Command");
    assert!(!can(&g, scotty_of(command)), "no colorless mana for {{C}}{{C}}");
    put(&mut g, 0, "Sol Ring");
    begin(&mut g, scotty_of(command), elf);
    let way = first(&g);
    assert!(matches!(way, Action::CastModal(..)));
    act(&mut g, way);
    assert!(
        matches!(g.decision, Some(Decision::ChooseCastX { .. })),
        "{:?}",
        g.decision
    );
    act(&mut g, Action::Amount(3));
    run(&mut g, first);
    assert_eq!((zone(&g, command), zone(&g, elf)), (Zone::Exile, Zone::Hand));
    // Comet Storm: {X} and multikicker.
    let mut g = game_n(2);
    put(&mut g, 0, "Scotty, Miracle Worker");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Elvish Mystic");
    let storm = graveyard(&mut g, 0, "Comet Storm");
    begin(&mut g, scotty_of(storm), elf);
    act(&mut g, Action::CastX(storm, 2));
    assert!(
        matches!(g.decision, Some(Decision::ChooseKickCount { .. })),
        "{:?}",
        g.decision
    );
    act(&mut g, Action::Amount(1));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, at(theirs));
    run(&mut g, first);
    assert_eq!((g.players[1].life, zone(&g, theirs)), (38, Zone::Graveyard));
    assert_eq!(zone(&g, storm), Zone::Exile);
}

#[test]
fn phyrexian_mana_may_be_paid_with_life_but_no_second_alternative_cost() {
    let mut g = game_lands(2, &[("Island", 1)]);
    put(&mut g, 0, "Scotty, Miracle Worker");
    let other = put(&mut g, 0, "Zealous Conscripts");
    let shot = graveyard(&mut g, 0, "Gut Shot");
    begin(&mut g, scotty_of(shot), other);
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, first);
    assert_eq!((g.players[0].life, g.players[1].life), (38, 39));
    assert_eq!((zone(&g, shot), zone(&g, other)), (Zone::Exile, Zone::Hand));
    // Force of Will: exiling a blue card is another alternative cost (CR 118.9a).
    let mut g = game_lands(2, &[("Island", 1)]);
    put(&mut g, 0, "Scotty, Miracle Worker");
    put(&mut g, 0, "Zealous Conscripts");
    let force = graveyard(&mut g, 0, "Force of Will");
    hand(&mut g, 0, "Counterspell");
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(!can(&g, scotty_of(force)), "five mana, or not at all");
    for _ in 0..5 {
        put(&mut g, 0, "Island");
    }
    assert!(can(&g, scotty_of(force)));
}

#[test]
fn halves_and_back_faces_are_cast_for_their_own_cost() {
    // An enchantment's adventure, a sorcery at {1}{B} (the card itself costs seven).
    let mut g = game_lands(2, &[("Swamp", 2)]);
    put(&mut g, 0, "Scotty, Miracle Worker");
    let other = put(&mut g, 0, "Zealous Conscripts");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let virtue = graveyard(&mut g, 0, "Virtue of Persistence // Locthwain Scorn");
    begin(&mut g, scotty_of(virtue), other);
    run(&mut g, prefer(vec![at(theirs)]));
    assert_eq!(
        (zone(&g, theirs), zone(&g, virtue)),
        (Zone::Graveyard, Zone::Exile)
    );
    assert_eq!((g.players[0].life, untapped_lands(&g, 0)), (42, 0));
    // A split card's halves, each for its own cost.
    let mut g = game_lands(2, &[("Island", 2)]);
    put(&mut g, 0, "Scotty, Miracle Worker");
    let other = put(&mut g, 0, "Zealous Conscripts");
    let split = graveyard(&mut g, 0, "Fire // Ice");
    begin(&mut g, scotty_of(split), other);
    run(&mut g, first);
    assert_eq!(zone(&g, split), Zone::Exile);
    // A modal double-faced card with an instant on its back.
    let mut defs = set("CMD").unwrap().defs.to_vec();
    let bolt = defs[cid("Lightning Bolt")].clone();
    let front = cid("Llanowar Elves");
    defs[front].back = Some(Box::new(bolt));
    defs[front].modal_back = true;
    let mut g = game_defs(Arc::new(defs), 2, &[("Mountain", 1)]);
    put(&mut g, 0, "Scotty, Miracle Worker");
    let other = put(&mut g, 0, "Zealous Conscripts");
    let card = graveyard(&mut g, 0, "Llanowar Elves");
    begin(&mut g, scotty_of(card), other);
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, first);
    assert_eq!((g.players[1].life, zone(&g, card)), (37, Zone::Exile));
}

#[test]
fn drannith_magistrate_and_rest_in_peace() {
    let mut g = game_n(2);
    put(&mut g, 0, "Scotty, Miracle Worker");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let (card, bolt) = (
        graveyard(&mut g, 0, "Open Communications"),
        graveyard(&mut g, 0, "Lightning Bolt"),
    );
    assert!(can(&g, beam_of(card)) && can(&g, scotty_of(bolt)));
    let magistrate = put(&mut g, 1, "Drannith Magistrate");
    assert!(
        !can(&g, beam_of(card)) && !can(&g, scotty_of(bolt)),
        "only from hand"
    );
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    run(&mut g, prefer(vec![at(magistrate)]));
    beam(&mut g, card, elf, vec![]);
}

// ---- the cards ----

#[test]
fn federation_resupply_finds_an_aura_equipment_or_spacecraft() {
    let mut g = game_n(2);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let boots = top(&mut g, 0, "Swiftfoot Boots");
    let aura = top(&mut g, 0, "Pacifism");
    let craft = top(&mut g, 0, "Entropic Battlecruiser");
    let ring = top(&mut g, 0, "Sol Ring");
    let card = hand(&mut g, 0, "Federation Resupply");
    act(&mut g, Action::Cast(card));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = g.legal_actions();
        Action::Pick(boots)
    });
    for x in [boots, aura, craft] {
        assert!(offered.contains(&Action::Pick(x)));
    }
    assert!(!offered.contains(&Action::Pick(ring)));
    assert_eq!((zone(&g, boots), zone(&g, card)), (Zone::Hand, Zone::Graveyard));
    beam(&mut g, card, elf, vec![Action::Pick(craft)]);
    assert_eq!(zone(&g, craft), Zone::Hand);
}

#[test]
fn theres_coffee_in_that_nebula_takes_a_plains_or_a_cheap_nonland_permanent() {
    let mut g = game_n(2);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let six = top(&mut g, 0, "Sol Ring"); // the sixth card down
    let big = top(&mut g, 0, "Zealous Conscripts");
    let island = top(&mut g, 0, "Island");
    let plains = top(&mut g, 0, "Plains");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let three = top(&mut g, 0, "Control Magic"); // mana value 4
    let card = hand(&mut g, 0, "There's Coffee in that Nebula");
    act(&mut g, Action::Cast(card));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = g.legal_actions();
        Action::Pick(plains)
    });
    assert!(
        offered.contains(&Action::Pick(plains)) && offered.contains(&Action::No),
        "{offered:?}"
    );
    for x in [six, big, island, bolt, three] {
        assert!(!offered.contains(&Action::Pick(x)));
    }
    assert_eq!(zone(&g, plains), Zone::Hand);
    // The other four went to the bottom, so the sixth card is on top now.
    assert_eq!(g.players[0].library.last(), Some(&six));
    beam(&mut g, card, elf, vec![Action::Pick(six)]);
    assert_eq!(zone(&g, six), Zone::Hand, "an artifact with mana value 1");
}

#[test]
fn energize_returns_an_opponents_creature_at_four_seats() {
    let mut g = game_n(4);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Elvish Mystic")).collect();
    let card = graveyard(&mut g, 0, "Energize");
    begin(&mut g, beam_of(card), elf);
    let want: Vec<Action> = theirs.iter().map(|&x| at(x)).collect();
    assert_eq!(g.legal_actions(), want, "any opponent's, not yours");
    act(&mut g, at(theirs[1]));
    run(&mut g, first);
    assert!(g.players[2].hand.contains(&theirs[1]));
    assert_eq!((zone(&g, card), zone(&g, elf)), (Zone::Exile, Zone::Hand));
    let again = hand(&mut g, 0, "Energize");
    act(&mut g, Action::Cast(again));
    run(&mut g, prefer(vec![at(theirs[2])]));
    assert_eq!(
        (zone(&g, theirs[2]), zone(&g, again)),
        (Zone::Hand, Zone::Graveyard)
    );
}

#[test]
fn transporter_malfunction_may_target_the_creature_it_returns() {
    let mut g = game_n(4);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let card = hand(&mut g, 0, "Transporter Malfunction");
    act(&mut g, Action::Cast(card));
    run(&mut g, prefer(vec![Action::Target(Target::Player(3))]));
    assert_eq!(g.players[3].life, 37);
    // Targets are chosen before costs are paid, so this fizzles (and is exiled).
    beam(&mut g, card, elf, vec![at(elf)]);
    let mut g = game_n(2);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let card = graveyard(&mut g, 0, "Transporter Malfunction");
    beam(&mut g, card, elf, vec![Action::Target(Target::Player(1))]);
    assert_eq!(g.players[1].life, 37);
    assert_eq!(25 - untapped_lands(&g, 0), 6, "{{3}}{{R}}{{R}}{{R}}");
}

#[test]
fn pure_energy_distributes_two_counters() {
    let mut g = game_n(2);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let (a, b) = (put(&mut g, 0, "Elvish Mystic"), put(&mut g, 1, "Elvish Mystic"));
    let card = hand(&mut g, 0, "Pure Energy");
    act(&mut g, Action::Cast(card));
    run(&mut g, prefer(vec![at(a), at(b), Action::Amount(1)]));
    assert_eq!((g.power(a), g.power(b)), (2, 2));
    beam(&mut g, card, elf, vec![at(a), Action::No, Action::Amount(2)]);
    assert_eq!((g.power(a), g.toughness(a), g.power(b)), (4, 4, 2));
}

#[test]
fn marooned_keeps_it_tapped_and_off_the_transporter() {
    let mut g = game_n(2);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let card = graveyard(&mut g, 0, "Open Communications");
    let ring = put(&mut g, 1, "Sol Ring");
    let aura = hand(&mut g, 0, "Marooned");
    act(&mut g, Action::Cast(aura));
    let mut free = g.clone();
    let targets = g.legal_actions();
    assert!(
        targets.contains(&at(elf)) && targets.contains(&at(ring)),
        "artifact or creature"
    );
    run(&mut g, prefer(vec![at(elf), Action::Yes]));
    assert!(g.obj(elf).tapped);
    assert_eq!(untapped_lands(&g, 0), 25 - 1 - 3);
    assert!(!can(&g, beam_of(card)), "the only creature is marooned");
    let other = put(&mut g, 0, "Elvish Mystic");
    assert_eq!(returnable(&g, beam_of(card)), vec![other]);
    turn_of(&mut g, 5, 0);
    assert!(g.obj(elf).tapped, "it doesn't untap");
    // Not paying: it stays as it was.
    run(&mut free, prefer(vec![at(ring), Action::No]));
    assert!(!free.obj(ring).tapped && can(&free, beam_of(card)));
}

#[test]
fn pattern_buffer_preservation_keeps_one_of_two() {
    let mut g = game_n(2);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let (c, d) = (top(&mut g, 0, "Opt"), top(&mut g, 0, "Sol Ring"));
    let (a, b) = (top(&mut g, 0, "Murder"), top(&mut g, 0, "Counterspell"));
    let card = hand(&mut g, 0, "Pattern Buffer Preservation");
    act(&mut g, Action::Cast(card));
    run(&mut g, |g| {
        assert_eq!(g.legal_actions(), vec![Action::Pick(b), Action::Pick(a)]);
        Action::Pick(a)
    });
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Hand, Zone::Graveyard));
    beam(&mut g, card, elf, vec![Action::Pick(d)]);
    assert_eq!((zone(&g, d), zone(&g, c)), (Zone::Hand, Zone::Graveyard));
}

#[test]
fn boarding_action_makes_a_hasty_klingon() {
    let mut g = game_n(2);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let card = graveyard(&mut g, 0, "Boarding Action");
    beam(&mut g, card, elf, vec![]);
    let made: Vec<ObjId> = g.creatures(0).collect();
    assert_eq!(made.len(), 1);
    let t = made[0];
    assert!(g.is_token(t) && g.def_of(t).colors == [false, false, false, true, false]);
    assert_eq!((g.power(t), g.toughness(t)), (2, 1));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    assert!(can(&g, Action::Attack(t)), "haste");
}

#[test]
fn final_frontier_finds_a_basic_or_a_planet_tapped() {
    let mut g = game_n(2);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let planet = top(&mut g, 0, "Andoria");
    let ring = top(&mut g, 0, "Sol Ring");
    let card = hand(&mut g, 0, "Final Frontier");
    act(&mut g, Action::Cast(card));
    run(&mut g, |g| {
        assert!(!can(g, Action::Pick(ring)));
        Action::Pick(planet)
    });
    assert!(zone(&g, planet) == Zone::Battlefield && g.obj(planet).tapped);
    let lands = g.permanents(0).filter(|&x| g.def_of(x).types.land).count();
    beam(&mut g, card, elf, vec![]);
    assert_eq!(
        g.permanents(0).filter(|&x| g.def_of(x).types.land).count(),
        lands + 1
    );
}
