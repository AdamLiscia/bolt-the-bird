//! Mac lane D: Faerie Tribal (NL 103) and Prosper (NL 2346), engine pieces in game/lp_d.rs. One
//! behaviour test (or more) per card.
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
fn every_lane_lp_d_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_D_SCRIPTED {
        supported(name);
    }
}

/// Casts `card` from player 0's hand, then resolves everything, answering from `answers`.
fn cast(g: &mut Game, card: ObjId, targets: &[Target], answers: &[Action]) {
    play(g, card, false, targets, answers);
}

// ---- Black Market ----

#[test]
fn black_market_counts_deaths_and_adds_black_at_your_first_main_phase() {
    let mut g = table();
    let market = put(&mut g, 0, "Black Market");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 1, "Llanowar Elves");
    let wrath = hand(&mut g, 0, "Day of Judgment");
    cast(&mut g, wrath, &[], &[]);
    assert_eq!(
        g.obj(market).kind_counters,
        3,
        "one charge counter per creature that died"
    );
    // The opponent's first main phase adds nothing for us.
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(g.players[0].pool.is_empty());
    advance(&mut g, |g| {
        g.turn == 5 && g.step == Step::Main1 && g.items.is_empty() && !g.players[0].pool.is_empty()
    });
    assert_eq!(g.players[0].pool.len(), 3);
    assert!(g.players[0]
        .pool
        .iter()
        .all(|m| *m == bolt_core::ManaSource::of(&[bolt_core::Color::Black])));
}

// ---- Ethersworn Adjudicator ----

#[test]
fn ethersworn_adjudicator_destroys_a_creature_or_enchantment_and_untaps() {
    let mut g = table();
    let adj = put(&mut g, 0, "Ethersworn Adjudicator");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let market = put(&mut g, 1, "Black Market");
    let ring = put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Activate(adj, 0));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(obj(bears))));
    assert!(legal.contains(&Action::Target(obj(market))));
    assert!(!legal.contains(&Action::Target(obj(ring))), "not an artifact");
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert!(g.obj(adj).tapped);
    act(&mut g, Action::Activate(adj, 1));
    resolve_all(&mut g, &[]);
    assert!(!g.obj(adj).tapped, "{{2}}{{U}}: untap it");
    act(&mut g, Action::Activate(adj, 0));
    act(&mut g, Action::Target(obj(market)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(market).zone, Zone::Graveyard);
}

// ---- Filigree Angel ----

#[test]
fn filigree_angel_gains_three_life_per_artifact_you_control() {
    let mut g = table();
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Mind Stone");
    put(&mut g, 1, "Sol Ring"); // the opponent's doesn't count
    let life = g.players[0].life;
    let angel = hand(&mut g, 0, "Filigree Angel");
    cast(&mut g, angel, &[], &[]);
    assert_eq!(g.players[0].life, life + 9, "two artifacts and the Angel itself");
}

// ---- Magister Sphinx ----

#[test]
fn magister_sphinx_sets_target_players_life_to_ten() {
    let mut g = table();
    let sphinx = hand(&mut g, 0, "Magister Sphinx");
    cast(&mut g, sphinx, &[], &[Action::Target(Target::Player(1))]);
    assert_eq!(g.players[1].life, 10);
    let mut g = table();
    g.players[0].life = 4;
    let sphinx = hand(&mut g, 0, "Magister Sphinx");
    cast(&mut g, sphinx, &[], &[Action::Target(Target::Player(0))]);
    assert_eq!(g.players[0].life, 10, "it can raise a life total too");
}

// ---- Platinum Angel ----

#[test]
fn platinum_angel_keeps_you_in_the_game_at_zero_life() {
    let mut g = table();
    let angel = put(&mut g, 0, "Platinum Angel");
    g.players[0].life = 0;
    let opt = hand(&mut g, 0, "Opt");
    cast(&mut g, opt, &[], &[Action::Yes]); // state-based actions are checked
    assert!(!g.is_over(), "you can't lose");
    let blade = hand(&mut g, 0, "Doom Blade");
    cast(&mut g, blade, &[obj(angel)], &[]);
    assert!(g.is_over(), "without the Angel, you lose");
}

// ---- Render Silent ----

#[test]
fn render_silent_counters_and_stops_that_player_casting_this_turn() {
    let mut g = table();
    let opt = hand(&mut g, 0, "Opt");
    let opt2 = hand(&mut g, 0, "Opt");
    let hand_before = g.players[0].hand.len();
    act(&mut g, Action::Cast(opt));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    let rs = hand(&mut g, 1, "Render Silent");
    act(&mut g, Action::Cast(rs));
    act(&mut g, Action::Target(obj(opt)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(opt).zone, Zone::Graveyard);
    assert_eq!(
        g.players[0].hand.len(),
        hand_before - 1,
        "countered: no card drawn"
    );
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(
        !g.legal_actions().contains(&Action::Cast(opt2)),
        "Opt's controller can't cast spells"
    );
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    assert!(g.legal_actions().contains(&Action::Cast(opt2)), "only this turn");
}

// ---- Sharuum the Hegemon ----

#[test]
fn sharuum_returns_an_artifact_card_from_your_graveyard() {
    let mut g = table();
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Graveyard);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let sharuum = hand(&mut g, 0, "Sharuum the Hegemon");
    act(&mut g, Action::Cast(sharuum));
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(obj(ring))));
    assert!(
        !legal.contains(&Action::Target(obj(bears))),
        "artifact cards only"
    );
    resolve_all(&mut g, &[Action::Target(obj(ring)), Action::Yes]);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert_eq!(g.obj(ring).controller, 0);
}

// ---- Sphinx Summoner ----

#[test]
fn sphinx_summoner_tutors_an_artifact_creature_card() {
    let mut g = table();
    let ring = library(&mut g, 0, "Sol Ring");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let thopter = library(&mut g, 0, "Ornithopter");
    let summoner = hand(&mut g, 0, "Sphinx Summoner");
    act(&mut g, Action::Cast(summoner));
    advance(&mut g, |g| {
        matches!(g.pending, Pending::Decide(_)) && picks(g).is_empty()
    });
    act(&mut g, Action::Yes);
    let offered = picks(&g);
    assert_eq!(offered, vec![thopter], "artifact creature cards only");
    resolve_all(&mut g, &[Action::Pick(thopter)]);
    assert_eq!(g.obj(thopter).zone, Zone::Hand);
    assert_eq!(g.obj(ring).zone, Zone::Library);
    assert_eq!(g.obj(bears).zone, Zone::Library);
}

// ---- Jubilant Skybonder ----

/// Untapped lands `p` controls.
fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

#[test]
fn jubilant_skybonder_taxes_opponents_spells_targeting_your_fliers() {
    let mut g = table();
    let sky = put(&mut g, 0, "Jubilant Skybonder");
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    let before = untapped_lands(&g, 1);
    let blade = hand(&mut g, 1, "Doom Blade");
    act(&mut g, Action::Cast(blade));
    act(&mut g, Action::Target(obj(sky)));
    assert_eq!(before - untapped_lands(&g, 1), 4, "{{1}}{{B}} and {{2}} more");
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(sky).zone, Zone::Graveyard);
    // A creature without flying isn't taxed.
    let mut g = table();
    put(&mut g, 0, "Jubilant Skybonder");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::PassPriority);
    let before = untapped_lands(&g, 1);
    let blade = hand(&mut g, 1, "Doom Blade");
    act(&mut g, Action::Cast(blade));
    act(&mut g, Action::Target(obj(bears)));
    assert_eq!(before - untapped_lands(&g, 1), 2);
    // Your own spells aren't taxed.
    let mut g = table();
    let sky = put(&mut g, 0, "Jubilant Skybonder");
    let before = untapped_lands(&g, 0);
    let blade = hand(&mut g, 0, "Doom Blade");
    act(&mut g, Action::Cast(blade));
    act(&mut g, Action::Target(obj(sky)));
    assert_eq!(before - untapped_lands(&g, 0), 2);
}

// ---- Latchkey Faerie ----

/// Player 0 attacks with `attackers` (no blocks) and the game goes on to the second main phase.
fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

#[test]
fn latchkey_faerie_prowls_after_a_faerie_hits_and_draws() {
    let mut g = table();
    let scout = put(&mut g, 0, "Latchkey Faerie");
    let latch = hand(&mut g, 0, "Latchkey Faerie");
    assert!(
        !g.legal_actions().contains(&Action::CastAlternative(latch)),
        "no prowl before a Faerie or Rogue dealt combat damage"
    );
    let life = g.players[1].life;
    attack_with(&mut g, &[scout]);
    assert_eq!(g.players[1].life, life - 3);
    assert!(g.legal_actions().contains(&Action::CastAlternative(latch)));
    let lands = untapped_lands(&g, 0);
    let hand_size = g.players[0].hand.len();
    act(&mut g, Action::CastAlternative(latch));
    assert_eq!(lands - untapped_lands(&g, 0), 3, "prowl {{2}}{{U}}");
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(latch).zone, Zone::Battlefield);
    assert_eq!(
        g.players[0].hand.len(),
        hand_size,
        "cast it (-1), drew a card (+1)"
    );
}

#[test]
fn latchkey_faerie_cast_normally_draws_nothing() {
    let mut g = table();
    let latch = hand(&mut g, 0, "Latchkey Faerie");
    let hand_size = g.players[0].hand.len();
    cast(&mut g, latch, &[], &[]);
    assert_eq!(g.obj(latch).zone, Zone::Battlefield);
    assert_eq!(g.players[0].hand.len(), hand_size - 1);
}

#[test]
fn prowl_needs_a_creature_sharing_a_type() {
    let mut g = table();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let latch = hand(&mut g, 0, "Latchkey Faerie");
    attack_with(&mut g, &[bears]);
    assert!(
        !g.legal_actions().contains(&Action::CastAlternative(latch)),
        "a Bear isn't a Faerie or Rogue"
    );
}

// ---- Steel Hellkite ----

#[test]
fn steel_hellkite_pumps_and_its_x_ability_needs_combat_damage_first() {
    let mut g = table();
    let kite = put(&mut g, 0, "Steel Hellkite");
    let ring = put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Activate(kite, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(g.power(kite), 6, "{{2}}: +1/+0");
    // Before it deals combat damage, the {X} ability destroys nothing.
    act(
        &mut g,
        Action::ActivateX {
            id: kite,
            n: 1,
            victim: None,
            x: 1,
        },
    );
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::ActivateX { id, .. } if *id == kite)),
        "only once each turn"
    );
    let life = g.players[1].life;
    attack_with(&mut g, &[kite]);
    assert_eq!(g.players[1].life, life - 6, "pumped");
}

#[test]
fn steel_hellkite_x_ability_after_combat_damage() {
    let mut g = table();
    let kite = put(&mut g, 0, "Steel Hellkite");
    let ring = put(&mut g, 1, "Sol Ring");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let land = put(&mut g, 1, "Forest");
    let my_ring = put(&mut g, 0, "Sol Ring");
    attack_with(&mut g, &[kite]);
    act(
        &mut g,
        Action::ActivateX {
            id: kite,
            n: 1,
            victim: None,
            x: 1,
        },
    );
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(elves).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "mana value 2");
    assert_eq!(g.obj(land).zone, Zone::Battlefield);
    assert_eq!(
        g.obj(my_ring).zone,
        Zone::Battlefield,
        "you weren't dealt damage by it"
    );
}
