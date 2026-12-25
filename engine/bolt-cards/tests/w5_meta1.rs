//! Push 5, engine-plus-cards lane meta1: scripts in src/scripts/w5_meta1.rs (the pieces they use:
//! bolt-core game/w5c_meta.rs, tested in tests/w5_core_meta.rs). Helpers copied from
//! handoff/push4/test_helpers.rs.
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
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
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
            for _ in 0..5 {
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Taps every land `p` controls.
fn tap_lands(g: &mut Game, p: usize) {
    for l in g.permanents(p).collect::<Vec<_>>() {
        if g.types_of(l).land {
            g.objects[l.0 as usize].tapped = true;
        }
    }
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

/// The first of `want` that's legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// A `Pick` if one is offered, then `yes_no`, else the first legal action.
fn pick_then(yes_no: Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if let Some(a) = l.iter().find(|a| matches!(a, Action::Pick(_))) {
            return *a;
        }
        if l.contains(&yes_no) {
            return yes_no;
        }
        l[0]
    }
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

fn new_permanents(g: &Game, p: usize, before: &[ObjId]) -> Vec<ObjId> {
    g.permanents(p).filter(|x| !before.contains(x)).collect()
}

// ---- Elven Passage ----

#[test]
fn elven_passage_untaps_the_found_land_when_an_elf_is_beheld() {
    let mut g = game_n(2);
    put(&mut g, 0, "Llanowar Elves");
    let passage = put(&mut g, 0, "Elven Passage");
    let before: Vec<ObjId> = g.permanents(0).collect();
    act(&mut g, Action::Activate(passage, 0));
    run(&mut g, pick_then(Action::Yes));
    assert_eq!(g.obj(passage).zone, Zone::Graveyard, "sacrificed");
    assert_eq!(g.players[0].life, 39, "paid 1 life");
    let found = new_permanents(&g, 0, &before);
    assert_eq!(found.len(), 1);
    assert_eq!(g.def_of(found[0]).name, "Plains");
    assert!(!g.obj(found[0]).tapped, "beheld an Elf: untapped");
}

#[test]
fn elven_passage_leaves_the_land_tapped_without_a_behold() {
    // No: the land stays tapped.
    let mut g = game_n(2);
    put(&mut g, 0, "Llanowar Elves");
    let passage = put(&mut g, 0, "Elven Passage");
    let before: Vec<ObjId> = g.permanents(0).collect();
    act(&mut g, Action::Activate(passage, 0));
    run(&mut g, pick_then(Action::No));
    let found = new_permanents(&g, 0, &before);
    assert_eq!(found.len(), 1);
    assert!(g.obj(found[0]).tapped, "declined: tapped");
    assert!(!g.w5cm.watching, "stopped keeping zone changes");
    // No Elf at all: not asked, tapped.
    let mut g = game_n(2);
    let passage = put(&mut g, 0, "Elven Passage");
    let before: Vec<ObjId> = g.permanents(0).collect();
    act(&mut g, Action::Activate(passage, 0));
    let mut asked = false;
    run(&mut g, |g: &Game| {
        asked |= matches!(g.decision, Some(Decision::May));
        pick_then(Action::Yes)(g)
    });
    assert!(!asked, "nothing to behold");
    let found = new_permanents(&g, 0, &before);
    assert!(g.obj(found[0]).tapped);
    // An Elf card in hand can be beheld too.
    let mut g = game_n(2);
    hand(&mut g, 0, "Elvish Mystic");
    let passage = put(&mut g, 0, "Elven Passage");
    let before: Vec<ObjId> = g.permanents(0).collect();
    act(&mut g, Action::Activate(passage, 0));
    run(&mut g, pick_then(Action::Yes));
    let found = new_permanents(&g, 0, &before);
    assert!(!g.obj(found[0]).tapped, "an Elf card in hand");
}

// ---- Great Hall of the Biblioplex ----

#[test]
fn great_hall_mana_pays_only_for_instants_and_sorceries() {
    let mut g = game_n(2);
    tap_lands(&mut g, 0);
    let hall = put(&mut g, 0, "Great Hall of the Biblioplex");
    let opt = hand(&mut g, 0, "Opt");
    let elves = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Activate(hall, 0));
    assert_eq!(g.players[0].life, 39, "paid 1 life");
    assert!(g.obj(hall).tapped);
    assert!(!can(&g, Action::Cast(elves)), "not for a creature spell");
    assert!(can(&g, Action::Cast(opt)), "for an instant");
    act(&mut g, Action::Cast(opt));
    run(&mut g, first);
    assert_eq!(g.obj(opt).zone, Zone::Graveyard, "Opt resolved");
}

#[test]
fn great_hall_becomes_a_wizard_for_good_and_grows_on_instants() {
    let mut g = game_n(2);
    let hall = put(&mut g, 0, "Great Hall of the Biblioplex");
    // Not a creature: an instant doesn't trigger it.
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    run(&mut g, first);
    assert!(!g.types_of(hall).creature);
    act(&mut g, Action::Activate(hall, 1));
    run(&mut g, first);
    let t = g.types_of(hall);
    assert!(t.creature && t.land, "a creature land");
    assert!(g.has_subtype(hall, "Wizard"));
    assert_eq!((g.power(hall), g.toughness(hall)), (2, 4));
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    run(&mut g, first);
    assert_eq!(g.power(hall), 3, "+1/+0 for the instant");
    // A creature spell doesn't trigger it.
    let elves = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Cast(elves));
    run(&mut g, first);
    assert_eq!(g.power(hall), 3);
    // For good: still a 2/4 Wizard on its next turn (the pump ended).
    turn_of(&mut g, 5, 0);
    assert!(g.types_of(hall).creature);
    assert_eq!((g.power(hall), g.toughness(hall)), (2, 4));
    // Already a creature: activating again changes nothing.
    act(&mut g, Action::Activate(hall, 1));
    run(&mut g, first);
    assert_eq!((g.power(hall), g.toughness(hall)), (2, 4));
}

// ---- Rockface Village ----

#[test]
fn rockface_village_red_only_for_creatures_and_pumps_its_kin() {
    let mut g = game_n(2);
    tap_lands(&mut g, 0);
    let village = put(&mut g, 0, "Rockface Village");
    let shock = hand(&mut g, 0, "Shock");
    let monk = hand(&mut g, 0, "Monastery Swiftspear");
    act(&mut g, Action::Activate(village, 0));
    assert!(!can(&g, Action::Cast(shock)), "not for an instant");
    assert!(can(&g, Action::Cast(monk)), "for a creature spell");
    // The pump: a Mouse, not a Bear; sorcery speed.
    let mut g = game_n(2);
    let village = put(&mut g, 0, "Rockface Village");
    let hero = put(&mut g, 0, "Manifold Mouse");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(village, 1));
    let offered = g.legal_actions();
    assert!(offered.contains(&Action::Target(Target::Object(hero))));
    assert!(
        !offered.contains(&Action::Target(Target::Object(bears))),
        "not a Lizard, Mouse, Otter or Raccoon"
    );
    act(&mut g, Action::Target(Target::Object(hero)));
    run(&mut g, first);
    assert_eq!(g.power(hero), 2, "+1/+0");
    assert!(g.keywords(hero).has(Keywords::HASTE));
}

// ---- Esper Origins // Summon: Esper Maduin ----

#[test]
fn esper_origins_from_hand_goes_to_the_graveyard() {
    let mut g = game_n(2);
    let c = hand(&mut g, 0, "Esper Origins // Summon: Esper Maduin");
    act(&mut g, Action::Cast(c));
    run(&mut g, prefer(vec![Action::No]));
    assert_eq!(g.players[0].life, 42, "gained 2");
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "cast from hand: not returned");
}

#[test]
fn esper_origins_flashback_returns_transformed_with_a_finality_counter() {
    let mut g = game_n(2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = graveyard(&mut g, 0, "Esper Origins // Summon: Esper Maduin");
    let hand_before = g.players[0].hand.len();
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, prefer(vec![Action::No]));
    assert_eq!(g.players[0].life, 42);
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "returned");
    assert!(g.obj(c).transformed, "transformed");
    assert!(g.obj(c).finality, "a finality counter");
    assert_eq!(g.obj(c).controller, 0);
    assert!(g.types_of(c).creature && g.types_of(c).enchantment);
    assert_eq!((g.power(c), g.toughness(c)), (4, 4));
    // Chapter I: the top card (a Plains, a permanent card) went to the hand.
    assert_eq!(g.obj(c).lore, 1);
    assert_eq!(g.players[0].hand.len(), hand_before + 1, "chapter I");
    // Chapter III on its second turn after: other creatures +2/+2 and trample; then sacrificed,
    // and its finality counter exiles it.
    turn_of(&mut g, 7, 0);
    assert_eq!(g.power(bears), 4, "+2/+2");
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    assert_eq!(
        g.obj(c).zone,
        Zone::Exile,
        "sacrificed after III, exiled by its finality counter"
    );
}

#[test]
fn esper_maduin_chapter_one_leaves_a_nonpermanent_card_on_top() {
    let mut g = game_n(2);
    let c = graveyard(&mut g, 0, "Esper Origins // Summon: Esper Maduin");
    let opt = g.add_card(0, cid("Opt"), Zone::Library); // on top, over a Plains
    let hand_before = g.players[0].hand.len();
    act(&mut g, Action::CastFlashback(c));
    // Surveil 2: keep Opt on top, the Plains under it to the graveyard.
    run(&mut g, |g: &Game| match &g.decision {
        Some(Decision::Surveil { cards }) => {
            if cards[0] == opt {
                Action::No
            } else {
                Action::Yes
            }
        }
        _ => first(g),
    });
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(g.obj(c).lore, 1, "chapter I resolved");
    assert_eq!(
        g.players[0].library.last(),
        Some(&opt),
        "not a permanent card: stays on top"
    );
    assert_eq!(g.players[0].hand.len(), hand_before);
}

// ---- Scalding Viper // Steam Clean ----

#[test]
fn scalding_viper_pings_the_opponent_who_casts_a_small_spell() {
    let mut g = game_n(4);
    put(&mut g, 0, "Scalding Viper // Steam Clean");
    // Seat 0's own spell doesn't trigger it.
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    run(&mut g, first);
    assert_eq!(life(&g), vec![40, 40, 40, 40]);
    // Seat 2 (not adjacent) casts a mana value 1 spell: seat 2 takes 1.
    turn_of(&mut g, 5, 2);
    let opt = hand(&mut g, 2, "Opt");
    act(&mut g, Action::Cast(opt));
    run(&mut g, first);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    // Mana value 4: nothing.
    let big = hand(&mut g, 2, "Concentrate");
    act(&mut g, Action::Cast(big));
    run(&mut g, first);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
}

#[test]
fn steam_clean_bounces_and_the_viper_goes_on_an_adventure() {
    let mut g = game_n(2);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let viper = hand(&mut g, 0, "Scalding Viper // Steam Clean");
    act(&mut g, Action::CastOmen(viper));
    run(&mut g, prefer(vec![Action::Target(Target::Object(bears))]));
    assert_eq!(g.obj(bears).zone, Zone::Hand, "returned to its owner's hand");
    assert_eq!(g.obj(viper).zone, Zone::Exile, "on an adventure");
    assert!(can(&g, Action::Cast(viper)));
    act(&mut g, Action::Cast(viper));
    run(&mut g, first);
    assert_eq!(g.obj(viper).zone, Zone::Battlefield);
}

// ---- Keen-Eyed Curator ----

#[test]
fn keen_eyed_curator_grows_with_four_card_types_exiled() {
    let mut g = game_n(2);
    let curator = put(&mut g, 0, "Keen-Eyed Curator");
    let cards = [
        graveyard(&mut g, 0, "Plains"),
        graveyard(&mut g, 1, "Grizzly Bears"),
        graveyard(&mut g, 1, "Opt"),
        graveyard(&mut g, 0, "Divination"),
    ];
    for (i, &c) in cards.iter().enumerate() {
        assert_eq!(g.power(curator), 3, "{i} types: no bonus");
        act(&mut g, Action::Activate(curator, 0));
        act(&mut g, Action::Target(Target::Object(c)));
        run(&mut g, first);
        assert_eq!(g.obj(c).zone, Zone::Exile);
    }
    assert_eq!(
        (g.power(curator), g.toughness(curator)),
        (7, 7),
        "four card types"
    );
    assert!(g.keywords(curator).has(Keywords::TRAMPLE));
}

// ---- Ill-Timed Explosion ----

#[test]
fn ill_timed_explosion_deals_the_greatest_discarded_mana_value_to_each_creature() {
    let mut g = game_n(2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let concentrate = hand(&mut g, 0, "Concentrate");
    let opt = hand(&mut g, 0, "Opt");
    let c = hand(&mut g, 0, "Ill-Timed Explosion");
    act(&mut g, Action::Cast(c));
    run(
        &mut g,
        prefer(vec![
            Action::Yes,
            Action::Discard(concentrate),
            Action::Discard(opt),
        ]),
    );
    assert_eq!(g.obj(concentrate).zone, Zone::Graveyard);
    assert_eq!(g.obj(opt).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "4 damage");
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(big).zone, Zone::Battlefield, "6/6 survives");
    assert_eq!(g.obj(big).damage, 4);
}

#[test]
fn ill_timed_explosion_without_the_discard_deals_nothing() {
    let mut g = game_n(2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Ill-Timed Explosion");
    let hand_before = g.players[0].hand.len();
    act(&mut g, Action::Cast(c));
    run(&mut g, prefer(vec![Action::No]));
    assert_eq!(
        g.players[0].hand.len(),
        hand_before - 1 + 2,
        "drew two, discarded none"
    );
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).damage, 0);
}

#[test]
fn every_lane_w5_meta1_card_is_supported() {
    for name in bolt_cards::scripts::W5_META1_SCRIPTED {
        supported(name);
    }
    // Practiced Offense: [needs:choices-lane] keyword of the caster's choice (GainsChoiceOf) comes with the encoding train
}
