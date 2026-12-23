//! Mac lane W, Witherbloom, the Balancer (NL 608): the deck's cards and their engine pieces in
//! game/lp_w.rs. One behaviour test per card, plus regressions for the shared paths they touch
//! (crew power, buyback, instant and sorcery cost reductions).
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, play, resolve_all};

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

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn decision(g: &Game) -> Decision {
    match (&g.pending, &g.decision) {
        (Pending::Decide(_), Some(d)) => d.clone(),
        _ => panic!("no decision pending: {:?}", g.pending),
    }
}

fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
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

/// Adds a card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

#[test]
fn every_lane_lp_w_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_W_SCRIPTED {
        supported(name);
    }
}

fn grave(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Taps every land `p` controls except one of each name in `keep` (repeat a name for more).
fn leave_untapped(g: &mut Game, p: usize, keep: &[&str]) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for &l in &lands {
        g.objects[l.0 as usize].tapped = true;
    }
    for name in keep {
        let l = lands
            .iter()
            .copied()
            .find(|&l| g.objects[l.0 as usize].tapped && g.def_of(l).name == *name)
            .unwrap_or_else(|| panic!("an untapped {name}"));
        g.objects[l.0 as usize].tapped = false;
    }
}

fn untap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = false;
    }
}

/// Stops choosing optional ("up to", "any number of") targets if the engine is still asking.
fn stop_targets(g: &mut Game) {
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::No);
    }
}

/// Player 1's first main phase (a turn of theirs after player 0's).
fn to_player_1_main(g: &mut Game) {
    g.start_turn(4, 1);
    advance(g, |g| g.step == Step::Main1);
}

// ---- Modal double-faced spells and their land backs ----

#[test]
fn agadeems_awakening_returns_creatures_with_different_mana_values_x_or_less() {
    let mut g = table();
    let lions = grave(&mut g, 0, "Savannah Lions"); // 1
    let elves = grave(&mut g, 0, "Fyndhorn Elves"); // 1
    let bears = grave(&mut g, 0, "Grizzly Bears"); // 2
    let angel = grave(&mut g, 0, "Serra Angel"); // 5
    let theirs = grave(&mut g, 1, "Hungry Ghoul"); // 2, not yours
    let aa = hand(&mut g, 0, "Agadeem's Awakening // Agadeem, the Undercrypt");
    act(&mut g, Action::CastX(aa, 2));
    assert!(legal(&g, Action::Target(obj(lions))));
    assert!(!legal(&g, Action::Target(obj(angel))), "mana value 5 > X");
    assert!(!legal(&g, Action::Target(obj(theirs))), "from your graveyard");
    act(&mut g, Action::Target(obj(lions)));
    assert!(!legal(&g, Action::Target(obj(elves))), "mana value 1 is taken");
    assert!(legal(&g, Action::Target(obj(bears))));
    act(&mut g, Action::Target(obj(bears)));
    stop_targets(&mut g);
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(lions).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(elves).zone, Zone::Graveyard);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).controller, 0);
}

#[test]
fn the_zendikar_rising_backs_ask_three_life_or_enter_tapped() {
    for (name, back) in [
        (
            "Agadeem's Awakening // Agadeem, the Undercrypt",
            "Agadeem, the Undercrypt",
        ),
        (
            "Bridgeworks Battle // Tanglespan Bridgeworks",
            "Tanglespan Bridgeworks",
        ),
        (
            "Disciple of Freyalise // Garden of Freyalise",
            "Garden of Freyalise",
        ),
        ("Fell the Profane // Fell Mire", "Fell Mire"),
    ] {
        for pay in [true, false] {
            let mut g = table();
            let land = hand(&mut g, 0, name);
            let life = g.players[0].life;
            act(&mut g, Action::PlayLand(land));
            resolve_all(&mut g, &[if pay { Action::Yes } else { Action::No }]);
            assert_eq!(g.def_of(land).name, back);
            assert_eq!(g.players[0].life, if pay { life - 3 } else { life }, "{back}");
            assert_eq!(g.obj(land).tapped, !pay, "{back}");
        }
    }
}

#[test]
fn hagra_broodpit_and_old_growth_grove_enter_tapped() {
    for (name, back, colors) in [
        ("Hagra Mauling // Hagra Broodpit", "Hagra Broodpit", 1),
        ("Revitalizing Repast // Old-Growth Grove", "Old-Growth Grove", 2),
    ] {
        let mut g = table();
        let land = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(land));
        resolve_all(&mut g, &[]);
        assert_eq!(g.def_of(land).name, back);
        assert!(g.obj(land).tapped, "{back}");
        let mana = g.def_of(land).mana.expect("a mana ability");
        assert_eq!(mana.colors.iter().filter(|&&c| c).count(), colors, "{back}");
    }
}

#[test]
fn bridgeworks_battle_pumps_then_fights_up_to_one() {
    let mut g = table();
    let lions = put(&mut g, 0, "Savannah Lions"); // 2/1
    let bears = put(&mut g, 1, "Grizzly Bears"); // 2/2
    let bb = hand(&mut g, 0, "Bridgeworks Battle // Tanglespan Bridgeworks");
    play(&mut g, bb, false, &[obj(lions), obj(bears)], &[]);
    assert_eq!((g.power(lions), g.toughness(lions)), (4, 3));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "4 damage");
    assert_eq!(g.obj(lions).zone, Zone::Battlefield, "2 damage on a 4/3");

    let mut g = table();
    let lions = put(&mut g, 0, "Savannah Lions");
    let bb = hand(&mut g, 0, "Bridgeworks Battle // Tanglespan Bridgeworks");
    act(&mut g, Action::Cast(bb));
    act(&mut g, Action::Target(obj(lions)));
    stop_targets(&mut g);
    resolve_all(&mut g, &[]);
    assert_eq!(g.power(lions), 4, "no creature to fight");
}

#[test]
fn disciple_of_freyalise_may_sacrifice_for_life_and_cards_equal_to_its_power() {
    let mut g = table();
    let dragon = put(&mut g, 0, "Shivan Dragon"); // 5 power
    let d = hand(&mut g, 0, "Disciple of Freyalise // Garden of Freyalise");
    let (life, cards) = (g.players[0].life, g.players[0].hand.len());
    play(&mut g, d, false, &[], &[Action::Yes, Action::Pick(dragon)]);
    assert_eq!(g.obj(dragon).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, life + 5);
    assert_eq!(g.players[0].hand.len(), cards - 1 + 5);

    let mut g = table();
    let dragon = put(&mut g, 0, "Shivan Dragon");
    let d = hand(&mut g, 0, "Disciple of Freyalise // Garden of Freyalise");
    let life = g.players[0].life;
    play(&mut g, d, false, &[], &[Action::No]);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield, "you may not");
    assert_eq!(g.players[0].life, life);
}

#[test]
fn fell_the_profane_destroys_a_planeswalker() {
    let mut g = table();
    let ugin = put(&mut g, 1, "Ugin, the Ineffable");
    g.objects[ugin.0 as usize].loyalty = 4;
    let f = hand(&mut g, 0, "Fell the Profane // Fell Mire");
    play(&mut g, f, false, &[obj(ugin)], &[]);
    assert_eq!(g.obj(ugin).zone, Zone::Graveyard);
}

/// A Commander game as `table`, but player 1's lands are `theirs` only.
fn table_with_opponent_lands(theirs: &[&str]) -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for _ in 0..5 {
            put(&mut g, 0, land);
        }
    }
    for land in theirs {
        put(&mut g, 1, land);
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

#[test]
fn hagra_mauling_costs_one_less_if_the_opponent_controls_no_basic_lands() {
    let mut g = table_with_opponent_lands(&["Tectonic Edge"]);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let h = hand(&mut g, 0, "Hagra Mauling // Hagra Broodpit");
    leave_untapped(&mut g, 0, &["Swamp", "Swamp", "Swamp"]);
    assert!(legal(&g, Action::Cast(h)), "{{1}}{{B}}{{B}}");
    play(&mut g, h, false, &[obj(bears)], &[]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);

    let mut g = table_with_opponent_lands(&["Tectonic Edge", "Forest"]);
    put(&mut g, 1, "Grizzly Bears");
    let h = hand(&mut g, 0, "Hagra Mauling // Hagra Broodpit");
    leave_untapped(&mut g, 0, &["Swamp", "Swamp", "Swamp"]);
    assert!(
        !legal(&g, Action::Cast(h)),
        "a basic Forest: full {{2}}{{B}}{{B}}"
    );
}

#[test]
fn revitalizing_repast_adds_a_counter_and_indestructible() {
    let mut g = table();
    let lions = put(&mut g, 0, "Savannah Lions");
    let r = hand(&mut g, 0, "Revitalizing Repast // Old-Growth Grove");
    play(&mut g, r, false, &[obj(lions)], &[]);
    assert_eq!(g.obj(lions).counters, 1);
    assert_eq!(g.power(lions), 3);
    assert!(g.keywords(lions).has(Keywords::INDESTRUCTIBLE));
}

// ---- Sorceries and instants ----

#[test]
fn army_of_the_damned_makes_thirteen_tapped_zombies_and_flashes_back() {
    let mut g = table();
    let a = hand(&mut g, 0, "Army of the Damned");
    play(&mut g, a, false, &[], &[]);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 13);
    assert!(z.iter().all(|&x| g.obj(x).tapped));
    assert_eq!((g.power(z[0]), g.toughness(z[0])), (2, 2));
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    untap_lands(&mut g, 0);
    assert!(legal(&g, Action::CastFlashback(a)), "{{7}}{{B}}{{B}}{{B}}");
    act(&mut g, Action::CastFlashback(a));
    resolve_all(&mut g, &[]);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 26);
    assert_eq!(g.obj(a).zone, Zone::Exile);
}

#[test]
fn defend_the_rider_protects_a_permanent_or_makes_a_pilot_that_crews_with_power_three() {
    let mut g = table();
    let lions = put(&mut g, 0, "Savannah Lions");
    let d = hand(&mut g, 0, "Defend the Rider");
    act(&mut g, Action::CastModal(d, 0));
    act(&mut g, Action::Target(obj(lions)));
    resolve_all(&mut g, &[]);
    assert!(g.keywords(lions).has(Keywords::HEXPROOF));
    assert!(g.keywords(lions).has(Keywords::INDESTRUCTIBLE));

    let mut g = table();
    let skiff = put(&mut g, 0, "Cryptcaller Chariot"); // crew 2
    let lions = put(&mut g, 0, "Llanowar Elves"); // power 1: not enough alone
    let crews = |g: &Game, c: ObjId| {
        g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::ActivateWith(v, _, x) if *v == skiff && *x == c))
    };
    assert!(!crews(&g, lions), "1 < 2");
    let d = hand(&mut g, 0, "Defend the Rider");
    act(&mut g, Action::CastModal(d, 1));
    resolve_all(&mut g, &[]);
    let pilot = tokens(&g, 0, "Pilot");
    assert_eq!(pilot.len(), 1);
    assert_eq!((g.power(pilot[0]), g.toughness(pilot[0])), (1, 1));
    assert_eq!(g.def_of(pilot[0]).colors, [false; 5], "colorless");
    assert!(crews(&g, pilot[0]), "crews as though its power were 3");
    let a = *g
        .legal_actions()
        .iter()
        .find(|a| matches!(a, Action::ActivateWith(v, _, x) if *v == skiff && *x == pilot[0]))
        .unwrap();
    act(&mut g, a);
    resolve_all(&mut g, &[]);
    assert!(g.obj(pilot[0]).tapped);
    assert!(g.types_of(skiff).creature, "crewed by the Pilot alone");
}

#[test]
fn diabolic_revelation_finds_up_to_x_cards() {
    let mut g = table();
    let bolt = library(&mut g, 0, "Lightning Bolt");
    let ring = library(&mut g, 0, "Sol Ring");
    let dragon = library(&mut g, 0, "Shivan Dragon");
    let d = hand(&mut g, 0, "Diabolic Revelation");
    act(&mut g, Action::CastX(d, 2));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::Pick(bolt));
    act(&mut g, Action::Pick(ring));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    assert_eq!(g.obj(dragon).zone, Zone::Library, "only X = 2");
}

#[test]
fn in_garruks_wake_destroys_only_what_you_dont_control() {
    let mut g = table();
    let mine = put(&mut g, 0, "Shivan Dragon");
    let my_ugin = put(&mut g, 0, "Ugin, the Ineffable");
    g.objects[my_ugin.0 as usize].loyalty = 4;
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let ugin = put(&mut g, 1, "Ugin, the Ineffable");
    g.objects[ugin.0 as usize].loyalty = 4;
    let ring = put(&mut g, 1, "Sol Ring");
    let w = hand(&mut g, 0, "In Garruk's Wake");
    play(&mut g, w, false, &[], &[]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(g.obj(ugin).zone, Zone::Graveyard);
    assert_eq!(
        g.obj(ring).zone,
        Zone::Battlefield,
        "not a creature or planeswalker"
    );
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    assert_eq!(g.obj(my_ugin).zone, Zone::Battlefield);
}

#[test]
fn plague_wind_destroys_only_creatures_you_dont_control() {
    let mut g = table();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let ugin = put(&mut g, 1, "Ugin, the Ineffable");
    g.objects[ugin.0 as usize].loyalty = 4;
    let w = hand(&mut g, 0, "Plague Wind");
    play(&mut g, w, false, &[], &[]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(ugin).zone, Zone::Battlefield, "creatures only");
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
}

#[test]
fn lifestream_blessing_draws_the_greatest_power_as_cast_and_gains_life_if_foretold() {
    let mut g = table();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Shivan Dragon"); // 5
    let l = hand(&mut g, 0, "Lifestream's Blessing");
    let (life, cards) = (g.players[0].life, g.players[0].hand.len());
    act(&mut g, Action::Cast(l));
    // A bigger creature after it's cast doesn't change X.
    put(&mut g, 0, "Inferno Titan");
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].hand.len(), cards - 1 + 5);
    assert_eq!(g.players[0].life, life, "cast from your hand");

    let mut g = table();
    put(&mut g, 0, "Savannah Lions"); // 2
    let l = hand(&mut g, 0, "Lifestream's Blessing");
    act(&mut g, Action::Activate(l, 0)); // foretell for {2}
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(l).zone, Zone::Exile);
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    let (life, cards) = (g.players[0].life, g.players[0].hand.len());
    act(&mut g, Action::Cast(l));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].hand.len(), cards + 2);
    assert_eq!(g.players[0].life, life + 4, "twice X from exile");
}

#[test]
fn pest_infestation_destroys_up_to_x_and_makes_twice_x_pests() {
    let mut g = table();
    let ring = put(&mut g, 1, "Sol Ring");
    let snack = put(&mut g, 1, "Midnight Snack");
    let stone = put(&mut g, 1, "Mind Stone");
    let p = hand(&mut g, 0, "Pest Infestation");
    act(&mut g, Action::CastX(p, 2)); // {X}{X}{G}: five mana
    act(&mut g, Action::Target(obj(ring)));
    act(&mut g, Action::Target(obj(snack)));
    assert!(!legal(&g, Action::Target(obj(stone))), "up to X = 2");
    stop_targets(&mut g);
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(snack).zone, Zone::Graveyard);
    assert_eq!(g.obj(stone).zone, Zone::Battlefield);
    let pests = tokens(&g, 0, "Pest");
    assert_eq!(pests.len(), 4);
    assert_eq!((g.power(pests[0]), g.toughness(pests[0])), (1, 1));
}

#[test]
fn sprout_swarm_has_convoke_and_buyback() {
    let mut g = table();
    let s = hand(&mut g, 0, "Sprout Swarm");
    assert!(legal(&g, Action::CastKicked(s)), "buyback {{3}}");
    act(&mut g, Action::CastKicked(s));
    resolve_all(&mut g, &[]);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 1);
    assert_eq!(g.obj(s).zone, Zone::Hand, "bought back");
    act(&mut g, Action::Cast(s));
    resolve_all(&mut g, &[Action::Yes]); // mana pays, the Saproling doesn't convoke
    assert_eq!(tokens(&g, 0, "Saproling").len(), 2);
    assert_eq!(g.obj(s).zone, Zone::Graveyard, "no buyback paid");

    // Convoke: two green creatures pay for it with no land untapped.
    let mut g = table();
    put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 0, "Fyndhorn Elves");
    let s = hand(&mut g, 0, "Sprout Swarm");
    leave_untapped(&mut g, 0, &[]);
    assert!(legal(&g, Action::Cast(s)));
    act(&mut g, Action::Cast(s));
    resolve_all(&mut g, &[]);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 1);
}

#[test]
fn szats_will_sacrifices_the_greatest_power_or_exiles_graveyards_for_thrulls() {
    let mut g = table();
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let lions = put(&mut g, 1, "Savannah Lions");
    let w = hand(&mut g, 0, "Szat's Will");
    assert!(
        !legal(&g, Action::CastModal(w, 2)),
        "both only with a commander out"
    );
    act(&mut g, Action::CastModal(w, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(dragon).zone, Zone::Graveyard);
    assert_eq!(g.obj(lions).zone, Zone::Battlefield);

    let mut g = table();
    let dragon = grave(&mut g, 1, "Shivan Dragon"); // 5
    let bolt = grave(&mut g, 1, "Lightning Bolt");
    let mine = grave(&mut g, 0, "Serra Angel");
    let w = hand(&mut g, 0, "Szat's Will");
    act(&mut g, Action::CastModal(w, 1));
    resolve_all(&mut g, &[]);
    assert_eq!((g.obj(dragon).zone, g.obj(bolt).zone), (Zone::Exile, Zone::Exile));
    assert_eq!(g.obj(mine).zone, Zone::Graveyard, "only opponents' graveyards");
    let thrulls = tokens(&g, 0, "Thrull");
    assert_eq!(thrulls.len(), 5);
    assert_eq!((g.power(thrulls[0]), g.toughness(thrulls[0])), (0, 1));
    assert_eq!(g.def_of(thrulls[0]).colors, [false, false, true, false, false]);

    // With a commander out, both.
    let mut g = table();
    let bello = g.commanders[0].unwrap();
    play(&mut g, bello, false, &[], &[]);
    assert_eq!(g.obj(bello).zone, Zone::Battlefield);
    let bears = put(&mut g, 1, "Grizzly Bears");
    grave(&mut g, 1, "Grizzly Bears");
    let w = hand(&mut g, 0, "Szat's Will");
    assert!(legal(&g, Action::CastModal(w, 2)));
    act(&mut g, Action::CastModal(w, 2));
    resolve_all(&mut g, &[]);
    assert_eq!(
        g.obj(bears).zone,
        Zone::Exile,
        "sacrificed, then its graveyard exiled"
    );
    assert_eq!(tokens(&g, 0, "Thrull").len(), 2, "two Bears exiled: X is 2");
}

#[test]
fn tend_the_pests_makes_pests_equal_to_the_sacrificed_creatures_power() {
    let mut g = table();
    let dragon = put(&mut g, 0, "Shivan Dragon");
    let t = hand(&mut g, 0, "Tend the Pests");
    assert!(!legal(&g, Action::Cast(t)), "the sacrifice is required");
    act(&mut g, Action::CastWith(t, dragon));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(dragon).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Pest").len(), 5);
}

#[test]
fn verdant_command_counters_a_loyalty_ability_and_gains_life() {
    let mut g = table();
    let ugin = put(&mut g, 1, "Ugin, the Ineffable");
    g.objects[ugin.0 as usize].loyalty = 4;
    let vc = hand(&mut g, 0, "Verdant Command");
    // Mode 0 (Squirrels + counter) needs a loyalty ability to target.
    assert!(!legal(&g, Action::CastModal(vc, 0)));
    to_player_1_main(&mut g);
    act(&mut g, Action::Loyalty(ugin, 0)); // +1: exile the top card, make a Spirit
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    // Mode 4: counter target loyalty ability, target player gains 3 life.
    act(&mut g, Action::CastModal(vc, 4));
    act(&mut g, Action::Target(obj(ugin)));
    act(&mut g, Action::Target(Target::Player(0)));
    let life = g.players[0].life;
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].life, life + 3);
    assert!(tokens(&g, 1, "Spirit").is_empty(), "countered");
    assert_eq!(g.obj(ugin).loyalty, 5, "the +1 was a cost");
}

#[test]
fn verdant_command_gives_a_player_tapped_squirrels_and_exiles_a_graveyard_card() {
    let mut g = table();
    let card = grave(&mut g, 1, "Shivan Dragon");
    let vc = hand(&mut g, 0, "Verdant Command");
    // Mode 1: Squirrels and exile a card from a graveyard.
    act(&mut g, Action::CastModal(vc, 1));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::Target(obj(card)));
    resolve_all(&mut g, &[]);
    let squirrels = tokens(&g, 1, "Squirrel");
    assert_eq!(squirrels.len(), 2, "the target player's");
    assert!(squirrels.iter().all(|&x| g.obj(x).tapped));
    assert_eq!(g.obj(card).zone, Zone::Exile);
}

// ---- Creatures and lands ----

#[test]
fn eternal_scourge_is_exiled_when_an_opponent_targets_it_and_cast_from_exile() {
    let mut g = table();
    let scourge = put(&mut g, 1, "Eternal Scourge");
    let shock = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(obj(scourge)));
    resolve_all(&mut g, &[]);
    assert_eq!(
        g.obj(scourge).zone,
        Zone::Exile,
        "exiled before the Shock resolves"
    );
    to_player_1_main(&mut g);
    assert!(
        legal(&g, Action::Cast(scourge)),
        "its owner may cast it from exile"
    );
    act(&mut g, Action::Cast(scourge));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(scourge).zone, Zone::Battlefield);

    // Its controller's own spell doesn't exile it.
    let mut g = table();
    let scourge = put(&mut g, 0, "Eternal Scourge");
    let growth = hand(&mut g, 0, "Giant Growth");
    play(&mut g, growth, false, &[obj(scourge)], &[]);
    assert_eq!(g.obj(scourge).zone, Zone::Battlefield);
    assert_eq!(g.power(scourge), 6);
}

#[test]
fn khalni_garden_enters_tapped_with_a_plant() {
    let mut g = table();
    let k = hand(&mut g, 0, "Khalni Garden");
    act(&mut g, Action::PlayLand(k));
    resolve_all(&mut g, &[]);
    assert!(g.obj(k).tapped);
    let plant = tokens(&g, 0, "Plant");
    assert_eq!(plant.len(), 1);
    assert_eq!((g.power(plant[0]), g.toughness(plant[0])), (0, 1));
    assert!(g.def_of(k).mana.is_some_and(|m| m.colors[4]), "{{T}}: Add {{G}}");
}

#[test]
fn mycoloth_devours_two_and_makes_a_saproling_per_counter_each_upkeep() {
    let mut g = table();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Savannah Lions");
    let m = hand(&mut g, 0, "Mycoloth");
    play(&mut g, m, false, &[], &[Action::Pick(a), Action::Pick(b)]);
    assert_eq!(g.obj(m).counters, 4, "devour 2: two sacrificed");
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Graveyard, Zone::Graveyard));
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 4);
}

#[test]
fn sedgemoor_witch_makes_a_pest_on_magecraft_and_has_ward_three_life() {
    let mut g = table();
    put(&mut g, 0, "Sedgemoor Witch");
    let opt = hand(&mut g, 0, "Opt");
    play(&mut g, opt, false, &[], &[Action::Yes]);
    let pests = tokens(&g, 0, "Pest");
    assert_eq!(pests.len(), 1);
    assert_eq!((g.power(pests[0]), g.toughness(pests[0])), (1, 1));

    let mut g = table();
    let witch = put(&mut g, 1, "Sedgemoor Witch");
    assert!(g.keywords(witch).has(Keywords::MENACE));
    let shock = hand(&mut g, 0, "Lightning Bolt");
    let life = g.players[0].life;
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(obj(witch)));
    resolve_all(&mut g, &[Action::No]); // don't pay 3 life: countered
    assert_eq!(g.obj(witch).zone, Zone::Battlefield);
    assert_eq!(g.players[0].life, life);
}

#[test]
fn witherbloom_has_affinity_for_creatures_and_gives_it_to_instants_and_sorceries() {
    let mut g = table();
    for _ in 0..3 {
        put(&mut g, 0, "Grizzly Bears");
    }
    let w = hand(&mut g, 0, "Witherbloom, the Balancer");
    leave_untapped(&mut g, 0, &["Swamp", "Forest", "Plains", "Plains"]);
    assert!(!legal(&g, Action::Cast(w)), "{{6}}{{B}}{{G}} less 3 is five mana");
    leave_untapped(&mut g, 0, &["Swamp", "Forest", "Plains", "Plains", "Plains"]);
    assert!(legal(&g, Action::Cast(w)));
    play(&mut g, w, false, &[], &[]);
    assert!(g.keywords(w).has(Keywords::FLYING) && g.keywords(w).has(Keywords::DEATHTOUCH));

    // Four creatures now: Doom Blade ({1}{B}) costs {B}; a creature spell gets nothing.
    let bears = put(&mut g, 1, "Grizzly Bears");
    let blade = hand(&mut g, 0, "Doom Blade");
    let lions = hand(&mut g, 0, "Grizzly Bears"); // {1}{G}
    leave_untapped(&mut g, 0, &["Swamp"]);
    assert!(legal(&g, Action::Cast(blade)));
    leave_untapped(&mut g, 0, &["Forest"]);
    assert!(
        !legal(&g, Action::Cast(lions)),
        "creature spells don't have affinity"
    );
    leave_untapped(&mut g, 0, &["Swamp"]);
    play(&mut g, blade, false, &[obj(bears)], &[]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);

    // Without Witherbloom, Doom Blade needs its {1}.
    let mut g = table();
    for _ in 0..4 {
        put(&mut g, 0, "Grizzly Bears");
    }
    let blade = hand(&mut g, 0, "Doom Blade");
    leave_untapped(&mut g, 0, &["Swamp"]);
    assert!(!legal(&g, Action::Cast(blade)));
}

#[test]
fn plumb_the_forbidden_copies_itself_for_each_creature_sacrificed() {
    let mut g = table();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Savannah Lions");
    let c = put(&mut g, 0, "Llanowar Elves");
    let witch = put(&mut g, 0, "Sedgemoor Witch");
    let plumb = hand(&mut g, 0, "Plumb the Forbidden");
    let (life, cards) = (g.players[0].life, g.players[0].hand.len());
    assert!(legal(&g, Action::CastWith(plumb, a)));
    act(&mut g, Action::CastWith(plumb, a));
    assert!(matches!(
        decision(&g),
        Decision::LpWSacrificeMoreCreatures { card, .. } if card == plumb
    ));
    assert!(legal(&g, Action::Pick(b)) && legal(&g, Action::Pick(witch)));
    assert!(!legal(&g, Action::Pick(a)), "already chosen");
    act(&mut g, Action::Pick(b));
    act(&mut g, Action::Yes);
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    resolve_all(&mut g, &[]);
    // The spell and two copies: three cards, three life; magecraft for the cast and both copies.
    assert_eq!(g.players[0].hand.len(), cards - 1 + 3);
    assert_eq!(g.players[0].life, life - 3);
    assert_eq!(tokens(&g, 0, "Pest").len(), 3);
    assert_eq!(g.obj(plumb).zone, Zone::Graveyard);

    // Cast with nothing sacrificed: no copies.
    let mut g = table();
    put(&mut g, 0, "Grizzly Bears");
    let plumb = hand(&mut g, 0, "Plumb the Forbidden");
    let (life, cards) = (g.players[0].life, g.players[0].hand.len());
    play(&mut g, plumb, false, &[], &[]);
    assert_eq!(g.players[0].hand.len(), cards);
    assert_eq!(g.players[0].life, life - 1);
}
