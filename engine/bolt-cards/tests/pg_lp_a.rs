//! Mac lane A: Adam's Angels (NL 101, Giada, Font of Hope). One behaviour test (or a few) per
//! card; the engine pieces are in bolt-core/src/game/lp_a.rs.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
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

/// A Commander game on the CMD pool (99 Plains each), at player 0's first main phase on turn 3,
/// five of each basic for both players.
fn table() -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for p in 0..2 {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

/// A permanent that has been under its controller's control since their turn began.
fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn grave(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

/// Adds a card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Passes (no attacks, no blocks, the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    while !done(g) {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => *g
                .legal_actions()
                .first()
                .unwrap_or_else(|| panic!("{:?}", g.pending)),
        };
        act(g, a);
    }
}

fn untap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = false;
    }
}

/// Untaps the lands of the card's owner, then casts `card` and resolves (common::play).
fn play(g: &mut Game, card: ObjId, targets: &[Target], answers: &[Action]) {
    let p = g.obj(card).controller;
    untap_lands(g, p);
    common::play(g, card, false, targets, answers);
}

/// Casts `name` from `p`'s hand (lands untapped) with these targets and answers.
fn cast(g: &mut Game, p: usize, name: &str, targets: &[Target], answers: &[Action]) -> ObjId {
    let c = hand(g, p, name);
    play(g, c, targets, answers);
    c
}

/// Casts `card` (its owner's lands untapped) and returns how many lands its cost tapped.
fn cast_cost(g: &mut Game, card: ObjId) -> usize {
    let p = g.obj(card).owner;
    untap_lands(g, p);
    let before = untapped_lands(g, p);
    act(g, Action::Cast(card));
    before - untapped_lands(g, p)
}

/// Goes to player 0's declare attackers step and attacks with `attackers`.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

fn kw(g: &Game, c: ObjId, k: Keywords) -> bool {
    g.keywords(c).has(k)
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

/// The number of untapped lands `p` controls.
fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

fn life(g: &Game, p: usize) -> i32 {
    g.players[p].life
}

fn decision(g: &Game) -> Decision {
    match (&g.pending, &g.decision) {
        (Pending::Decide(_), Some(d)) => d.clone(),
        _ => panic!("no decision pending: {:?}", g.pending),
    }
}

/// Starts `p`'s turn `turn` and passes to its first main phase, answering any decision with its
/// first legal action.
fn next_turn(g: &mut Game, turn: u32, p: usize) {
    g.start_turn(turn, p);
    advance(g, |g| g.result.is_some() || g.step == Step::Main1);
}

/// Passes until `p`'s turn's end step is over and the next turn is about to start (the cleanup).
fn to_end_of_turn(g: &mut Game) {
    let turn = g.turn;
    advance(g, |g| g.turn != turn || g.step == Step::Cleanup);
}

#[test]
fn every_lane_lp_a_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_A_SCRIPTED {
        supported(name);
    }
}

// ---- Angelic Field Marshal ----

#[test]
fn angelic_field_marshal_lieutenant_needs_your_commander() {
    let mut g = table();
    let marshal = ready(&mut g, 0, "Angelic Field Marshal");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let theirs = ready(&mut g, 1, "Grizzly Bears");
    assert_eq!(pt(&g, marshal), (3, 3));
    assert!(!kw(&g, bears, Keywords::VIGILANCE));
    let bello = g.commanders[0].expect("a commander");
    act(&mut g, Action::Cast(bello));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bello).zone, Zone::Battlefield);
    assert_eq!(pt(&g, marshal), (5, 5));
    assert_eq!(pt(&g, bears), (2, 2), "only this creature gets +2/+2");
    assert!(kw(&g, bears, Keywords::VIGILANCE) && kw(&g, marshal, Keywords::VIGILANCE));
    assert!(kw(&g, bello, Keywords::VIGILANCE));
    assert!(!kw(&g, theirs, Keywords::VIGILANCE));
}

// ---- Bishop of Wings ----

#[test]
fn bishop_of_wings_gains_four_for_an_angel_and_makes_a_spirit_when_one_dies() {
    let mut g = table();
    put(&mut g, 0, "Bishop of Wings");
    let before = life(&g, 0);
    let angel = cast(&mut g, 0, "Serra Angel", &[], &[]);
    assert_eq!(life(&g, 0), before + 4);
    cast(&mut g, 0, "Grizzly Bears", &[], &[]);
    assert_eq!(life(&g, 0), before + 4, "not an Angel");
    let murder = hand(&mut g, 0, "Hero's Downfall");
    play(&mut g, murder, &[obj(angel)], &[]);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 1);
    assert_eq!(pt(&g, spirits[0]), (1, 1));
    assert!(kw(&g, spirits[0], Keywords::FLYING));
    assert_eq!(g.colors_of(spirits[0]), [true, false, false, false, false]);
}

// ---- Cleansing Nova ----

#[test]
fn cleansing_nova_destroys_all_creatures_or_all_artifacts_and_enchantments() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let pacifism = put(&mut g, 1, "Phyrexian Arena");
    let nova = hand(&mut g, 0, "Cleansing Nova");
    untap_lands(&mut g, 0);
    act(&mut g, Action::CastModal(nova, 1));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(pacifism).zone, Zone::Graveyard);
    let nova = hand(&mut g, 0, "Cleansing Nova");
    let ring2 = put(&mut g, 1, "Sol Ring");
    untap_lands(&mut g, 0);
    act(&mut g, Action::CastModal(nova, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(ring2).zone, Zone::Battlefield);
}

// ---- Dismantling Wave ----

#[test]
fn dismantling_wave_destroys_up_to_one_opposing_artifact_or_enchantment() {
    let mut g = table();
    let ring = put(&mut g, 1, "Sol Ring");
    let mine = put(&mut g, 0, "Sol Ring");
    let wave = hand(&mut g, 0, "Dismantling Wave");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(wave));
    let offered = g.legal_actions();
    assert!(offered.contains(&Action::Target(obj(ring))));
    assert!(
        !offered.contains(&Action::Target(obj(mine))),
        "that player controls"
    );
    act(&mut g, Action::Target(obj(ring)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
}

#[test]
fn dismantling_wave_cycled_destroys_all_artifacts_and_enchantments() {
    let mut g = table();
    let ring = put(&mut g, 1, "Sol Ring");
    let mine = put(&mut g, 0, "Sol Ring");
    let pacifism = put(&mut g, 1, "Phyrexian Arena");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let wave = hand(&mut g, 0, "Dismantling Wave");
    let hand_before = g.players[0].hand.len();
    untap_lands(&mut g, 0);
    let n = g
        .legal_actions()
        .into_iter()
        .find_map(|a| match a {
            Action::Activate(x, n) if x == wave => Some(n),
            _ => None,
        })
        .expect("cycling");
    act(&mut g, Action::Activate(wave, n));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(wave).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), hand_before, "discarded it, drew one");
    for c in [ring, mine, pacifism] {
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

// ---- Emeria, the Sky Ruin ----

#[test]
fn emeria_the_sky_ruin_reanimates_with_seven_plains() {
    let mut g = table();
    let emeria = put(&mut g, 0, "Emeria, the Sky Ruin");
    assert!(g.def_of(emeria).enters_tapped);
    let angel = grave(&mut g, 0, "Serra Angel");
    // Five Plains: nothing happens.
    next_turn(&mut g, 5, 0);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    put(&mut g, 0, "Plains");
    put(&mut g, 0, "Plains");
    g.start_turn(7, 0);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_))
    });
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(obj(angel)));
    }
    advance(&mut g, |g| {
        matches!(g.pending, Pending::Decide(_)) || g.step == Step::Main1
    });
    if matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::Yes);
    }
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
    assert_eq!(g.obj(angel).controller, 0);
}

// ---- Invoke the Divine ----

#[test]
fn invoke_the_divine_destroys_an_artifact_and_gains_four() {
    let mut g = table();
    let ring = put(&mut g, 1, "Sol Ring");
    let before = life(&g, 0);
    cast(&mut g, 0, "Invoke the Divine", &[obj(ring)], &[]);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(life(&g, 0), before + 4);
}

// ---- Marble Diamond ----

#[test]
fn marble_diamond_enters_tapped_and_taps_for_white() {
    let mut g = table();
    let diamond = cast(&mut g, 0, "Marble Diamond", &[], &[]);
    assert_eq!(g.obj(diamond).zone, Zone::Battlefield);
    assert!(g.obj(diamond).tapped);
    let src = g.def_of(diamond).mana.expect("a mana ability");
    assert_eq!(src.colors, [true, false, false, false, false]);
    assert!(!src.colorless);
}

// ---- Pearl Medallion ----

#[test]
fn pearl_medallion_makes_white_spells_cheaper() {
    let mut g = table();
    put(&mut g, 0, "Pearl Medallion");
    let angel = hand(&mut g, 0, "Serra Angel"); // {3}{W}{W}
    assert_eq!(cast_cost(&mut g, angel), 4);
    resolve_all(&mut g, &[]);
    let bears = hand(&mut g, 0, "Grizzly Bears"); // green: full price
    assert_eq!(cast_cost(&mut g, bears), 2);
}

// ---- Seraph Sanctuary ----

#[test]
fn seraph_sanctuary_gains_one_as_it_enters_and_for_each_angel() {
    let mut g = table();
    let before = life(&g, 0);
    let sanctuary = hand(&mut g, 0, "Seraph Sanctuary");
    act(&mut g, Action::PlayLand(sanctuary));
    resolve_all(&mut g, &[]);
    assert_eq!(life(&g, 0), before + 1);
    cast(&mut g, 0, "Serra Angel", &[], &[]);
    assert_eq!(life(&g, 0), before + 2);
    assert!(g.def_of(sanctuary).mana.expect("mana").colorless);
}

// ---- Shattered Angel ----

#[test]
fn shattered_angel_may_gain_three_when_an_opponents_land_enters() {
    let mut g = table();
    put(&mut g, 0, "Shattered Angel");
    let before = life(&g, 0);
    put(&mut g, 0, "Plains");
    resolve_all(&mut g, &[]);
    assert_eq!(life(&g, 0), before, "your own land: nothing");
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    let land = hand(&mut g, 1, "Plains");
    act(&mut g, Action::PlayLand(land));
    resolve_all(&mut g, &[Action::Yes]);
    assert_eq!(life(&g, 0), before + 3);
}

// ---- Starnheim Aspirant ----

#[test]
fn starnheim_aspirant_makes_angel_spells_two_cheaper() {
    let mut g = table();
    put(&mut g, 0, "Starnheim Aspirant");
    let angel = hand(&mut g, 0, "Serra Angel"); // {3}{W}{W}
    assert_eq!(cast_cost(&mut g, angel), 3);
    resolve_all(&mut g, &[]);
    let knight = hand(&mut g, 0, "Savannah Lions"); // a Cat: full price
    assert_eq!(cast_cost(&mut g, knight), 1);
}

/// The index of the first activated ability of `id` offered right now.
fn ability(g: &Game, id: ObjId) -> Option<usize> {
    g.legal_actions().into_iter().find_map(|a| match a {
        Action::Activate(x, n) if x == id => Some(n),
        _ => None,
    })
}

/// Player 0 destroys `c` with Murder (lands untapped).
fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Hero's Downfall");
    play(g, m, &[obj(c)], &[]);
}

/// Player 0 gains 4 life now (Invoke the Divine on an opposing Sol Ring).
fn gain_four(g: &mut Game) {
    let ring = put(g, 1, "Sol Ring");
    cast(g, 0, "Invoke the Divine", &[obj(ring)], &[]);
}

// ---- Angel of Serenity ----

#[test]
fn angel_of_serenity_exiles_creatures_and_graveyard_cards_and_returns_them_to_hand() {
    let mut g = table();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let dead = grave(&mut g, 1, "Shivan Dragon");
    let mine = grave(&mut g, 0, "Llanowar Elves");
    let ring = grave(&mut g, 1, "Sol Ring");
    let angel = hand(&mut g, 0, "Angel of Serenity");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(angel));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let legal = g.legal_actions();
    for c in [bears, dead, mine] {
        assert!(legal.contains(&Action::Target(obj(c))), "{c:?}");
    }
    assert!(!legal.contains(&Action::Target(obj(angel))), "other");
    assert!(!legal.contains(&Action::Target(obj(ring))), "creature cards only");
    act(&mut g, Action::Target(obj(bears)));
    act(&mut g, Action::Target(obj(dead)));
    act(&mut g, Action::Target(obj(mine)));
    resolve_all(&mut g, &[]);
    for c in [bears, dead, mine] {
        assert_eq!(g.obj(c).zone, Zone::Exile);
    }
    murder(&mut g, angel);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    for c in [bears, dead] {
        assert_eq!(g.obj(c).zone, Zone::Hand);
        assert!(g.players[1].hand.contains(&c), "its owner's hand");
    }
    assert!(g.players[0].hand.contains(&mine));
}

#[test]
fn angel_of_serenity_may_exile_nothing() {
    let mut g = table();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = hand(&mut g, 0, "Angel of Serenity");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(angel));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::No);
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
}

// ---- Angel of Vitality ----

#[test]
fn angel_of_vitality_adds_one_to_each_life_gain_and_grows_at_25_life() {
    let mut g = table();
    let angel = put(&mut g, 0, "Angel of Vitality");
    assert_eq!(pt(&g, angel), (4, 4), "40 life");
    g.players[0].life = 20;
    assert_eq!(pt(&g, angel), (2, 2));
    gain_four(&mut g);
    assert_eq!(life(&g, 0), 25);
    assert_eq!(pt(&g, angel), (4, 4));
    // With Alhammarret's Archive the +1 comes first: (4 + 1) * 2.
    put(&mut g, 0, "Alhammarret's Archive");
    gain_four(&mut g);
    assert_eq!(life(&g, 0), 35);
    // An opponent's life gain isn't changed.
    let before = life(&g, 1);
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    let ring = put(&mut g, 0, "Sol Ring");
    cast(&mut g, 1, "Invoke the Divine", &[obj(ring)], &[]);
    assert_eq!(life(&g, 1), before + 4);
}

// ---- Angelic Accord ----

#[test]
fn angelic_accord_makes_an_angel_at_each_end_step_after_four_life() {
    let mut g = table();
    put(&mut g, 0, "Angelic Accord");
    to_end_of_turn(&mut g);
    assert!(tokens(&g, 0, "Angel").is_empty(), "no life gained");
    next_turn(&mut g, 5, 0);
    gain_four(&mut g);
    to_end_of_turn(&mut g);
    let angels = tokens(&g, 0, "Angel");
    assert_eq!(angels.len(), 1);
    assert_eq!(pt(&g, angels[0]), (4, 4));
    assert!(kw(&g, angels[0], Keywords::FLYING));
}

#[test]
fn angelic_accord_triggers_on_the_opponents_end_step_too() {
    let mut g = table();
    put(&mut g, 0, "Angelic Accord");
    next_turn(&mut g, 4, 1);
    g.life_gained_this_turn[0] = 4;
    to_end_of_turn(&mut g);
    assert_eq!(tokens(&g, 0, "Angel").len(), 1);
}

// ---- Arch of Orazca ----

#[test]
fn arch_of_orazca_draws_only_with_the_citys_blessing() {
    let mut g = table();
    let arch = put(&mut g, 0, "Arch of Orazca");
    assert!(g.def_of(arch).mana.expect("mana").colorless);
    // The blessing comes from ascend (ten permanents) at a state-based check; set it by hand.
    g.city_blessing[0] = false;
    assert_eq!(ability(&g, arch), None, "no blessing: can't activate");
    g.city_blessing[0] = true;
    let before = g.players[0].hand.len();
    let n = ability(&g, arch).expect("draw");
    act(&mut g, Action::Activate(arch, n));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

// ---- Arden Angel ----

#[test]
fn arden_angel_rolls_each_upkeep_from_the_graveyard() {
    let mut g = table();
    let angel = grave(&mut g, 0, "Arden Angel");
    let mut turn = 5;
    let mut rolls = 0;
    while g.obj(angel).zone == Zone::Graveyard && rolls < 60 {
        next_turn(&mut g, turn, 0);
        turn += 2;
        rolls += 1;
    }
    assert_eq!(g.obj(angel).zone, Zone::Battlefield, "a 1 comes up eventually");
    assert_eq!(g.obj(angel).controller, 0);
    assert!(rolls > 0);
}

#[test]
fn arden_angel_does_nothing_on_the_battlefield_or_on_the_opponents_upkeep() {
    let mut g = table();
    let angel = put(&mut g, 0, "Arden Angel");
    let theirs = grave(&mut g, 1, "Arden Angel");
    for t in 0..20 {
        next_turn(&mut g, 5 + 2 * t, 0);
    }
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "only its owner's upkeep");
}

// ---- Cosmos Elixir ----

#[test]
fn cosmos_elixir_draws_above_starting_life_and_otherwise_gains_two() {
    let mut g = table();
    put(&mut g, 0, "Cosmos Elixir");
    let hand_before = g.players[0].hand.len();
    to_end_of_turn(&mut g);
    assert_eq!(life(&g, 0), 42, "40 is not greater than 40");
    assert_eq!(g.players[0].hand.len(), hand_before);
    next_turn(&mut g, 5, 0);
    let hand_before = g.players[0].hand.len();
    to_end_of_turn(&mut g);
    assert_eq!(life(&g, 0), 42, "drew instead");
    assert_eq!(g.players[0].hand.len(), hand_before + 1);
}

// ---- Emeria Shepherd ----

#[test]
fn emeria_shepherd_returns_to_hand_or_with_a_plains_to_the_battlefield() {
    let mut g = table();
    put(&mut g, 0, "Emeria Shepherd");
    let ring = grave(&mut g, 0, "Sol Ring");
    let opt = grave(&mut g, 0, "Opt");
    let island = hand(&mut g, 0, "Island");
    act(&mut g, Action::PlayLand(island));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(obj(ring))));
    assert!(
        !legal.contains(&Action::Target(obj(opt))),
        "a nonland permanent card"
    );
    act(&mut g, Action::Target(obj(ring)));
    resolve_all(&mut g, &[Action::Yes]);
    assert_eq!(g.obj(ring).zone, Zone::Hand, "an Island: to hand");
    let ring2 = grave(&mut g, 0, "Mind Stone");
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    let plains = hand(&mut g, 0, "Plains");
    act(&mut g, Action::PlayLand(plains));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(obj(ring2)));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::Yes); // you may
    assert_eq!(decision(&g), Decision::LpAShepherdToBattlefield { card: ring2 });
    resolve_all(&mut g, &[Action::Yes]);
    assert_eq!(g.obj(ring2).zone, Zone::Battlefield);
}

// ---- Endless Atlas ----

#[test]
fn endless_atlas_needs_three_lands_with_the_same_name() {
    let mut g = table();
    let atlas = put(&mut g, 0, "Endless Atlas");
    let n = ability(&g, atlas).expect("five Plains");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(atlas, n));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].hand.len(), before + 1);
    let mut g = table();
    let atlas = put(&mut g, 0, "Endless Atlas");
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].zone = Zone::Gone;
        g.battlefield.retain(|&x| x != l);
    }
    put(&mut g, 0, "Plains");
    put(&mut g, 0, "Plains");
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Island");
    g.objects[atlas.0 as usize].tapped = false;
    assert_eq!(ability(&g, atlas), None, "two and two");
    put(&mut g, 0, "Island");
    assert!(ability(&g, atlas).is_some());
}

// ---- Griffin Aerie ----

#[test]
fn griffin_aerie_makes_a_griffin_after_three_life() {
    let mut g = table();
    put(&mut g, 0, "Griffin Aerie");
    gain_four(&mut g);
    to_end_of_turn(&mut g);
    let griffins = tokens(&g, 0, "Griffin");
    assert_eq!(griffins.len(), 1);
    assert_eq!(pt(&g, griffins[0]), (2, 2));
    assert!(kw(&g, griffins[0], Keywords::FLYING));
    assert_eq!(g.colors_of(griffins[0]), [true, false, false, false, false]);
    next_turn(&mut g, 4, 1);
    g.life_gained_this_turn[0] = 5;
    to_end_of_turn(&mut g);
    assert_eq!(tokens(&g, 0, "Griffin").len(), 1, "your end step only");
}

// ---- Heirloom Blade ----

#[test]
fn heirloom_blade_pumps_and_finds_a_creature_sharing_a_type() {
    let mut g = table();
    let elves = put(&mut g, 0, "Llanowar Elves"); // Elf Druid
    let blade = put(&mut g, 0, "Heirloom Blade");
    let n = ability(&g, blade).expect("equip");
    act(&mut g, Action::Activate(blade, n));
    act(&mut g, Action::Target(obj(elves)));
    resolve_all(&mut g, &[]);
    assert_eq!(pt(&g, elves), (4, 2));
    let archdruid = library(&mut g, 0, "Elvish Archdruid");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let opt = library(&mut g, 0, "Opt"); // top
    let m = hand(&mut g, 0, "Hero's Downfall");
    play(&mut g, m, &[obj(elves)], &[Action::Yes]);
    assert_eq!(g.obj(archdruid).zone, Zone::Hand);
    assert_eq!(g.obj(bears).zone, Zone::Library);
    let lib = &g.players[0].library;
    assert!(
        lib[..2].contains(&bears) && lib[..2].contains(&opt),
        "the rest on the bottom"
    );
}

// ---- Karoo ----

#[test]
fn karoo_returns_an_untapped_plains_or_is_sacrificed() {
    let mut g = table();
    let plains: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.def_of(x).name == "Plains")
        .collect();
    g.objects[plains[0].0 as usize].tapped = true;
    let island = g.permanents(0).find(|&x| g.def_of(x).name == "Island").unwrap();
    let karoo = hand(&mut g, 0, "Karoo");
    act(&mut g, Action::PlayLand(karoo));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert!(matches!(
        decision(&g),
        Decision::LpAReturnUntappedOrSacrifice { .. }
    ));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Pick(plains[1])));
    assert!(!legal.contains(&Action::Pick(plains[0])), "untapped only");
    assert!(!legal.contains(&Action::Pick(island)), "a Plains");
    assert!(legal.contains(&Action::No));
    resolve_all(&mut g, &[Action::Pick(plains[1])]);
    assert_eq!(g.obj(plains[1]).zone, Zone::Hand);
    assert_eq!(g.obj(karoo).zone, Zone::Battlefield);
    assert!(g.obj(karoo).tapped, "enters tapped");
    let (_, sources) = g.def_of(karoo).paid_mana.expect("{C}{W}");
    assert!(sources[0].colorless && sources[1].colors[0]);
    // Declined: sacrificed.
    let mut g = table();
    let karoo = hand(&mut g, 0, "Karoo");
    act(&mut g, Action::PlayLand(karoo));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    resolve_all(&mut g, &[Action::No]);
    assert_eq!(g.obj(karoo).zone, Zone::Graveyard);
}

// ---- Keeper of the Accord ----

#[test]
fn keeper_of_the_accord_catches_up_on_creatures_and_lands_at_opponents_end_steps() {
    let mut g = table();
    put(&mut g, 0, "Keeper of the Accord");
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 1, "Forest");
    let plains = library(&mut g, 0, "Plains");
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    // Your own end step: nothing.
    to_end_of_turn(&mut g);
    assert!(tokens(&g, 0, "Soldier").is_empty());
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)) || g.turn != 4);
    if matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::Yes);
    }
    advance(&mut g, |g| {
        matches!(g.pending, Pending::Decide(_)) || g.step == Step::Cleanup || g.turn != 4
    });
    if matches!(g.pending, Pending::Decide(_)) {
        let a = g
            .legal_actions()
            .into_iter()
            .find(|a| *a == Action::Pick(plains))
            .unwrap_or(Action::Yes);
        act(&mut g, a);
    }
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn != 4);
    let soldiers = tokens(&g, 0, "Soldier");
    assert_eq!(soldiers.len(), 1);
    assert_eq!(pt(&g, soldiers[0]), (1, 1));
    assert_eq!(g.obj(plains).zone, Zone::Battlefield);
    assert!(g.obj(plains).tapped);
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands + 1);
}

// ---- Kindred Boon ----

#[test]
fn kindred_boon_gives_divinity_counters_and_indestructible_to_the_chosen_type() {
    let mut g = table();
    let angel = put(&mut g, 0, "Serra Angel");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let boon = hand(&mut g, 0, "Kindred Boon");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(boon));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let Decision::ChooseCreatureType { options, .. } = decision(&g) else {
        panic!("a creature type choice");
    };
    let i = options.iter().position(|t| t == "Angel").expect("Angel offered");
    resolve_all(&mut g, &[Action::Mode(i as u8)]);
    untap_lands(&mut g, 0);
    let n = ability(&g, boon).expect("divinity");
    act(&mut g, Action::Activate(boon, n));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(obj(angel))));
    assert!(!legal.contains(&Action::Target(obj(bears))), "of the chosen type");
    act(&mut g, Action::Target(obj(angel)));
    resolve_all(&mut g, &[]);
    assert!(kw(&g, angel, Keywords::INDESTRUCTIBLE));
    assert!(!kw(&g, bears, Keywords::INDESTRUCTIBLE));
    murder(&mut g, angel);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield, "indestructible");
}

// ---- Mazemind Tome ----

#[test]
fn mazemind_tome_scries_and_draws_with_page_counters_then_exiles_for_four_life() {
    let mut g = table();
    let tome = put(&mut g, 0, "Mazemind Tome");
    let abilities: Vec<usize> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Activate(x, n) if x == tome => Some(n),
            _ => None,
        })
        .collect();
    assert_eq!(abilities, vec![0, 1]);
    act(&mut g, Action::Activate(tome, 0));
    assert_eq!(g.obj(tome).kind_counters, 1, "a page counter as the cost");
    resolve_all(&mut g, &[Action::No]);
    let life_before = life(&g, 0);
    for turn in [5, 7, 9] {
        next_turn(&mut g, turn, 0);
        let before = g.players[0].hand.len();
        untap_lands(&mut g, 0);
        act(&mut g, Action::Activate(tome, 1));
        resolve_all(&mut g, &[]);
        assert_eq!(g.players[0].hand.len(), before + 1);
    }
    assert_eq!(g.obj(tome).zone, Zone::Exile, "four page counters");
    assert_eq!(life(&g, 0), life_before + 4);
}

// ---- Oketra's Monument ----

#[test]
fn oketras_monument_discounts_white_creatures_and_makes_warriors() {
    let mut g = table();
    put(&mut g, 0, "Oketra's Monument");
    let angel = hand(&mut g, 0, "Serra Angel");
    assert_eq!(cast_cost(&mut g, angel), 4);
    resolve_all(&mut g, &[]);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    assert_eq!(cast_cost(&mut g, bears), 2, "green: full price");
    resolve_all(&mut g, &[]);
    let invoke = hand(&mut g, 0, "Invoke the Divine");
    let ring = put(&mut g, 1, "Sol Ring");
    play(&mut g, invoke, &[obj(ring)], &[]);
    let warriors = tokens(&g, 0, "Warrior");
    assert_eq!(warriors.len(), 2, "one per creature spell");
    assert!(kw(&g, warriors[0], Keywords::VIGILANCE));
    assert_eq!(pt(&g, warriors[0]), (1, 1));
}

// ---- Righteous Valkyrie ----

#[test]
fn righteous_valkyrie_gains_toughness_and_pumps_seven_above_starting() {
    let mut g = table();
    let valkyrie = put(&mut g, 0, "Righteous Valkyrie");
    let before = life(&g, 0);
    cast(&mut g, 0, "Serra Angel", &[], &[]);
    assert_eq!(life(&g, 0), before + 4, "Serra Angel's toughness");
    cast(&mut g, 0, "Abzan Devotee", &[], &[]); // a Dog Cleric, 2/1
    assert_eq!(life(&g, 0), before + 5);
    cast(&mut g, 0, "Grizzly Bears", &[], &[]);
    assert_eq!(life(&g, 0), before + 5, "not an Angel or Cleric");
    assert_eq!(pt(&g, valkyrie), (2, 4), "45 is less than 40 + 7");
    g.players[0].life = 47;
    assert_eq!(pt(&g, valkyrie), (4, 6), "47 is 40 + 7");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert_eq!(pt(&g, theirs), (2, 2));
    g.players[0].life = 46;
    assert_eq!(pt(&g, valkyrie), (2, 4));
}

// ---- Search for Glory ----

#[test]
fn search_for_glory_finds_a_legendary_snow_or_saga_card() {
    let mut g = table();
    let giada = library(&mut g, 0, "Giada, Font of Hope");
    let saga = library(&mut g, 0, "Roar of Endless Song");
    let druid = library(&mut g, 0, "Boreal Druid");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let search = hand(&mut g, 0, "Search for Glory");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(search));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let legal = g.legal_actions();
    for c in [giada, saga, druid] {
        assert!(legal.contains(&Action::Pick(c)), "{c:?}");
    }
    assert!(!legal.contains(&Action::Pick(bears)));
    let before = life(&g, 0);
    resolve_all(&mut g, &[Action::Pick(giada)]);
    assert_eq!(g.obj(giada).zone, Zone::Hand);
    assert_eq!(life(&g, 0), before, "no snow mana spent");
}

// ---- Speaker of the Heavens ----

#[test]
fn speaker_of_the_heavens_makes_an_angel_at_seven_above_starting() {
    let mut g = table();
    let speaker = ready(&mut g, 0, "Speaker of the Heavens");
    assert_eq!(ability(&g, speaker), None, "40 life");
    g.players[0].life = 47;
    let n = ability(&g, speaker).expect("47 life");
    act(&mut g, Action::Activate(speaker, n));
    resolve_all(&mut g, &[]);
    let angels = tokens(&g, 0, "Angel");
    assert_eq!(angels.len(), 1);
    assert_eq!(pt(&g, angels[0]), (4, 4));
    // Only as a sorcery: not in combat.
    g.objects[speaker.0 as usize].tapped = false;
    let bears = ready(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[bears]);
    advance(&mut g, |g| matches!(g.pending, Pending::Priority(0)));
    assert_eq!(ability(&g, speaker), None);
}

// ---- The Book of Exalted Deeds ----

#[test]
fn the_book_of_exalted_deeds_makes_angels_and_enlightens_one() {
    let mut g = table();
    let book = put(&mut g, 0, "The Book of Exalted Deeds");
    gain_four(&mut g);
    to_end_of_turn(&mut g);
    let angels = tokens(&g, 0, "Angel");
    assert_eq!(angels.len(), 1);
    assert_eq!(pt(&g, angels[0]), (3, 3));
    assert!(kw(&g, angels[0], Keywords::FLYING));
    next_turn(&mut g, 5, 0);
    let bears = put(&mut g, 0, "Grizzly Bears");
    untap_lands(&mut g, 0);
    let n = ability(&g, book).expect("enlighten");
    act(&mut g, Action::Activate(book, n));
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::Target(obj(bears))), "an Angel");
    act(&mut g, Action::Target(obj(angels[0])));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(book).zone, Zone::Exile);
    g.players[0].life = 0;
    next_turn(&mut g, 7, 0);
    assert!(g.result.is_none(), "can't lose the game");
    murder(&mut g, angels[0]);
    advance(&mut g, |g| g.result.is_some() || g.step == Step::End);
    assert!(g.result.is_some(), "the Angel gone, 0 life loses");
}

// ---- Tome of Legends ----

#[test]
fn tome_of_legends_counts_pages_from_the_commander_and_draws() {
    let mut g = table();
    let tome = cast(&mut g, 0, "Tome of Legends", &[], &[]);
    assert_eq!(g.obj(tome).kind_counters, 1, "enters with a page counter");
    let bello = g.commanders[0].expect("a commander");
    untap_lands(&mut g, 0);
    act(&mut g, Action::Cast(bello));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(tome).kind_counters, 2, "your commander entered");
    untap_lands(&mut g, 0);
    let before = g.players[0].hand.len();
    let n = ability(&g, tome).expect("draw");
    act(&mut g, Action::Activate(tome, n));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].hand.len(), before + 1);
    assert_eq!(g.obj(tome).kind_counters, 1);
    next_turn(&mut g, 5, 0);
    attack(&mut g, &[bello]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(tome).kind_counters, 2, "your commander attacked");
    put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.obj(tome).kind_counters, 2, "only your commander");
}

// ---- Valkyrie Harbinger ----

#[test]
fn valkyrie_harbinger_makes_a_vigilant_angel_at_each_end_step_after_four_life() {
    let mut g = table();
    put(&mut g, 0, "Valkyrie Harbinger");
    gain_four(&mut g);
    to_end_of_turn(&mut g);
    let angels = tokens(&g, 0, "Angel");
    assert_eq!(angels.len(), 1);
    assert_eq!(pt(&g, angels[0]), (4, 4));
    assert!(kw(&g, angels[0], Keywords::FLYING) && kw(&g, angels[0], Keywords::VIGILANCE));
    next_turn(&mut g, 4, 1);
    g.life_gained_this_turn[0] = 3;
    to_end_of_turn(&mut g);
    assert_eq!(tokens(&g, 0, "Angel").len(), 1, "three isn't four");
}

// ---- Breathkeeper Seraph ----

/// Casts Breathkeeper Seraph (player 0) and pairs it with `partner`.
fn seraph_paired_with(g: &mut Game, partner: ObjId) -> ObjId {
    let seraph = hand(g, 0, "Breathkeeper Seraph");
    untap_lands(g, 0);
    act(g, Action::Cast(seraph));
    while !g.items.is_empty() || matches!(g.pending, Pending::Decide(_)) {
        let legal = g.legal_actions();
        let a = if legal.contains(&Action::Pick(partner)) {
            Action::Pick(partner)
        } else if matches!(g.pending, Pending::Decide(_)) {
            Action::Yes
        } else {
            Action::PassPriority
        };
        act(g, a);
    }
    assert_eq!(g.paired_partner(seraph), Some(partner));
    seraph
}

#[test]
fn breathkeeper_seraph_returns_its_partner_at_your_next_upkeep() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let seraph = seraph_paired_with(&mut g, bears);
    assert!(kw(&g, seraph, Keywords::FLYING));
    murder(&mut g, bears);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    g.start_turn(5, 0);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::Decide(_)) || g.step == Step::Main1
    });
    assert!(matches!(g.pending, Pending::Decide(0)), "you may return it");
    act(&mut g, Action::Yes);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).controller, 0);
}

#[test]
fn breathkeeper_seraph_itself_comes_back_and_an_unpaired_creature_does_not() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let seraph = seraph_paired_with(&mut g, bears);
    let lions = put(&mut g, 0, "Savannah Lions");
    murder(&mut g, lions);
    murder(&mut g, seraph);
    assert_eq!(g.obj(seraph).zone, Zone::Graveyard);
    g.start_turn(5, 0);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::Decide(_)) || g.step == Step::Main1
    });
    act(&mut g, Action::Yes);
    // Back, it may pair again: decline.
    while g.step != Step::Main1 {
        let a = match g.pending {
            Pending::Decide(_) => Action::No,
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(g.obj(seraph).zone, Zone::Battlefield, "the Seraph had it too");
    assert_eq!(g.paired_partner(seraph), None);
    assert_eq!(g.obj(lions).zone, Zone::Graveyard, "never paired");
    // Bears, now unpaired, dies: nothing comes back.
    murder(&mut g, bears);
    next_turn(&mut g, 7, 0);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

// ---- Dawnbreak Reclaimer ----

#[test]
fn dawnbreak_reclaimer_trades_creature_cards_between_graveyards() {
    let mut g = table();
    put(&mut g, 0, "Dawnbreak Reclaimer");
    let dragon = grave(&mut g, 1, "Shivan Dragon");
    let theirs_ring = grave(&mut g, 1, "Sol Ring");
    let elves = grave(&mut g, 0, "Llanowar Elves");
    let serra = grave(&mut g, 0, "Serra Angel");
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.pending, Pending::Decide(0));
    assert_eq!(decision(&g), Decision::LpAReclaimerTheirs { controller: 0 });
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Pick(dragon)) && !legal.contains(&Action::Pick(theirs_ring)));
    act(&mut g, Action::Pick(dragon));
    assert_eq!(g.pending, Pending::Decide(1), "then that player chooses");
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Pick(elves)) && legal.contains(&Action::Pick(serra)));
    act(&mut g, Action::Pick(elves));
    assert_eq!(g.pending, Pending::Decide(0));
    act(&mut g, Action::Yes);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
    assert_eq!(g.obj(dragon).controller, 1, "under its owner's control");
    assert_eq!(g.obj(elves).zone, Zone::Battlefield);
    assert_eq!(g.obj(elves).controller, 0);
    assert_eq!(g.obj(serra).zone, Zone::Graveyard);
}

#[test]
fn dawnbreak_reclaimer_may_decline_and_works_with_one_side_empty() {
    let mut g = table();
    put(&mut g, 0, "Dawnbreak Reclaimer");
    let elves = grave(&mut g, 0, "Llanowar Elves");
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(
        g.pending,
        Pending::Decide(1),
        "nothing in theirs: they choose from yours"
    );
    act(&mut g, Action::Pick(elves));
    act(&mut g, Action::No);
    assert_eq!(g.obj(elves).zone, Zone::Graveyard);
}
