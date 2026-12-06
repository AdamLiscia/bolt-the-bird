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

// ---- Prosper (NL 2346) ----

fn red() -> bolt_core::ManaSource {
    bolt_core::ManaSource::of(&[bolt_core::Color::Red])
}

fn reds(g: &Game, p: usize) -> usize {
    g.players[p].pool.iter().filter(|&&m| m == red()).count()
}

fn playable(g: &Game, c: ObjId) -> bool {
    let legal = g.legal_actions();
    legal.contains(&Action::Cast(c)) || legal.contains(&Action::PlayLand(c))
}

/// Taps all of `p`'s untapped lands named `name`.
fn tap_all(g: &mut Game, p: usize, name: &str) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).name == name).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = true;
    }
}

// ---- Birgi, God of Storytelling // Harnfel, Horn of Bounty ----

#[test]
fn birgi_adds_red_on_each_spell_that_lasts_until_end_of_turn() {
    let mut g = table();
    put(&mut g, 0, "Birgi, God of Storytelling // Harnfel, Horn of Bounty");
    let opt = hand(&mut g, 0, "Opt");
    cast(&mut g, opt, &[], &[Action::Yes]);
    assert_eq!(reds(&g, 0), 1, "{{R}} for casting Opt");
    advance(&mut g, |g| g.step == Step::BeginCombat);
    assert_eq!(reds(&g, 0), 1, "kept as the main phase ends");
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(reds(&g, 0), 1);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(reds(&g, 0), 0, "gone at end of turn");
}

#[test]
fn birgi_keeps_only_its_own_unspent_red() {
    let mut g = table();
    put(&mut g, 0, "Birgi, God of Storytelling // Harnfel, Horn of Bounty");
    let opt = hand(&mut g, 0, "Opt");
    cast(&mut g, opt, &[], &[Action::Yes]);
    g.players[0].pool.push(red()); // red from elsewhere: lost as the step ends
    assert_eq!(reds(&g, 0), 2);
    advance(&mut g, |g| g.step == Step::BeginCombat);
    assert_eq!(reds(&g, 0), 1);
}

#[test]
fn harnfel_discards_to_exile_two_playable_this_turn() {
    let mut g = table();
    let birgi = hand(&mut g, 0, "Birgi, God of Storytelling // Harnfel, Horn of Bounty");
    act(&mut g, Action::CastModal(birgi, 1));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(birgi).zone, Zone::Battlefield);
    assert_eq!(g.def_of(birgi).name, "Harnfel, Horn of Bounty");
    let opt = library(&mut g, 0, "Opt");
    let forest = library(&mut g, 0, "Forest");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(birgi, 0, bears));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "discarded");
    for c in [opt, forest] {
        assert_eq!(g.obj(c).zone, Zone::Exile);
        assert!(playable(&g, c));
    }
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    assert!(!playable(&g, opt), "this turn only");
}

// ---- Commune with Lava ----

#[test]
fn commune_with_lava_exiles_x_playable_until_end_of_next_turn() {
    let mut g = table();
    let third = library(&mut g, 0, "Opt");
    let second = library(&mut g, 0, "Forest");
    let first = library(&mut g, 0, "Grizzly Bears");
    let cwl = hand(&mut g, 0, "Commune with Lava");
    act(&mut g, Action::CastX(cwl, 2));
    resolve_all(&mut g, &[]);
    for c in [first, second] {
        assert_eq!(g.obj(c).zone, Zone::Exile);
        assert_eq!(g.obj(c).playable, Some((0, 5)), "through your next turn");
    }
    assert_eq!(g.obj(third).zone, Zone::Library);
    assert!(playable(&g, first) && playable(&g, second));
}

// ---- Decadent Dragon // Expensive Taste ----

#[test]
fn decadent_dragon_makes_a_treasure_when_it_attacks() {
    let mut g = table();
    let dragon = put(&mut g, 0, "Decadent Dragon // Expensive Taste");
    attack_with(&mut g, &[dragon]);
    assert_eq!(tokens(&g, 0, "Treasure"), 1);
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&c| g.def_of(c).token && g.def_of(c).name == name)
        .count()
}

#[test]
fn expensive_taste_exiles_two_of_theirs_face_down_for_you_to_play() {
    let mut g = table();
    let forest = library(&mut g, 1, "Forest");
    let dragon_card = library(&mut g, 1, "Shivan Dragon");
    let dd = hand(&mut g, 0, "Decadent Dragon // Expensive Taste");
    act(&mut g, Action::CastOmen(dd));
    act(&mut g, Action::Target(Target::Player(1)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(dd).zone, Zone::Exile, "on an adventure");
    for c in [forest, dragon_card] {
        assert_eq!(g.obj(c).zone, Zone::Exile);
        assert!(g.exiled_face_down(c));
        assert!(playable(&g, c), "you may play it");
    }
    advance(&mut g, |g| g.turn == 7 && g.step == Step::Main1);
    assert!(playable(&g, forest), "for as long as it remains exiled");
    act(&mut g, Action::PlayLand(forest));
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
    assert_eq!(g.obj(forest).controller, 0);
}

// ---- Delayed Blast Fireball ----

#[test]
fn delayed_blast_fireball_deals_two_from_hand_and_five_foretold() {
    let mut g = table();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let shivan = put(&mut g, 1, "Shivan Dragon");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let life = g.players[1].life;
    let dbf = hand(&mut g, 0, "Delayed Blast Fireball");
    cast(&mut g, dbf, &[], &[]);
    assert_eq!(g.players[1].life, life - 2);
    assert_eq!(g.players[0].life, 40);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(shivan).zone, Zone::Battlefield);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield, "only their creatures");
    // Foretold, then cast from exile on a later turn: 5 instead.
    let dbf = hand(&mut g, 0, "Delayed Blast Fireball");
    act(&mut g, Action::Activate(dbf, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(dbf).zone, Zone::Exile);
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    let life = g.players[1].life;
    cast(&mut g, dbf, &[], &[]);
    assert_eq!(g.players[1].life, life - 5);
    assert_eq!(g.obj(shivan).zone, Zone::Graveyard);
}

// ---- Fevered Suspicion ----

#[test]
fn fevered_suspicion_casts_their_first_nonland_free_and_rebounds() {
    let mut g = table();
    let bears = library(&mut g, 1, "Grizzly Bears");
    let forest = library(&mut g, 1, "Forest");
    let mine = library(&mut g, 0, "Shivan Dragon"); // your library is untouched
    let fs = hand(&mut g, 0, "Fevered Suspicion");
    cast(&mut g, fs, &[], &[]);
    assert_eq!(g.obj(forest).zone, Zone::Exile);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert_eq!(g.obj(mine).zone, Zone::Library);
    assert_eq!(g.obj(fs).zone, Zone::Exile, "rebound");
    assert!(g.legal_actions().contains(&Action::Cast(bears)), "free");
    assert!(!g.legal_actions().contains(&Action::PlayLand(forest)));
    let lands = untapped_lands(&g, 0);
    act(&mut g, Action::Cast(bears));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).controller, 0);
    assert_eq!(untapped_lands(&g, 0), lands, "without paying its mana cost");
}

// ---- Hex Magic ----

#[test]
fn hex_magic_exiles_your_hand_draws_that_many_and_lets_you_play_them() {
    let mut g = table();
    let a = hand(&mut g, 0, "Opt");
    let b = hand(&mut g, 0, "Forest");
    let hex = hand(&mut g, 0, "Hex Magic");
    let others: Vec<ObjId> = g.players[0].hand.iter().copied().filter(|&c| c != hex).collect();
    let n = others.len();
    cast(&mut g, hex, &[], &[]);
    for &c in &others {
        assert_eq!(g.obj(c).zone, Zone::Exile);
        assert_eq!(g.obj(c).playable, Some((0, 5)));
    }
    assert_eq!(g.players[0].hand.len(), n, "drew that many");
    assert!(playable(&g, a) && playable(&g, b));
}

// ---- Hurl Through Hell ----

#[test]
fn hurl_through_hell_exiles_a_creature_you_may_cast_with_any_mana() {
    let mut g = table();
    let shivan = put(&mut g, 1, "Shivan Dragon");
    let hth = hand(&mut g, 0, "Hurl Through Hell");
    cast(&mut g, hth, &[obj(shivan)], &[]);
    assert_eq!(g.obj(shivan).zone, Zone::Exile);
    tap_all(&mut g, 0, "Mountain"); // no red mana left
    assert!(
        g.legal_actions().contains(&Action::Cast(shivan)),
        "any color pays {{R}}{{R}}"
    );
    cast(&mut g, shivan, &[], &[]);
    assert_eq!(g.obj(shivan).zone, Zone::Battlefield);
    assert_eq!(g.obj(shivan).controller, 0);
}

// ---- Ignite the Future ----

#[test]
fn ignite_the_future_from_hand_is_paid_for_and_flashback_is_free() {
    let mut g = table();
    let a = library(&mut g, 0, "Grizzly Bears");
    let ig = hand(&mut g, 0, "Ignite the Future");
    cast(&mut g, ig, &[], &[]);
    assert_eq!(g.obj(a).playable, Some((0, 5)));
    assert!(!g.obj(a).cast_free, "cast from hand: pay for them");
    assert_eq!(g.obj(ig).zone, Zone::Graveyard);
    let shivan = library(&mut g, 0, "Shivan Dragon");
    for _ in 0..2 {
        library(&mut g, 0, "Plains");
    }
    act(&mut g, Action::CastFlashback(ig));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(ig).zone, Zone::Exile, "flashback");
    assert_eq!(g.obj(shivan).zone, Zone::Exile);
    let lands = untapped_lands(&g, 0);
    act(&mut g, Action::Cast(shivan));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(shivan).zone, Zone::Battlefield);
    assert_eq!(untapped_lands(&g, 0), lands, "free: cast from a graveyard");
}

// ---- Reckless Impulse, Wrenn's Resolve ----

#[test]
fn reckless_impulse_and_wrenns_resolve_exile_two_to_play() {
    for name in ["Reckless Impulse", "Wrenn's Resolve"] {
        let mut g = table();
        let third = library(&mut g, 0, "Opt");
        let forest = library(&mut g, 0, "Forest");
        let bears = library(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, name);
        cast(&mut g, c, &[], &[]);
        assert_eq!(g.obj(third).zone, Zone::Library, "{name}");
        assert!(playable(&g, forest) && playable(&g, bears), "{name}");
        assert_eq!(g.obj(bears).playable, Some((0, 5)), "{name}");
    }
}

// ---- Theater of Horrors ----

#[test]
fn theater_of_horrors_exiles_at_upkeep_and_plays_them_after_an_opponent_loses_life() {
    let mut g = table();
    let theater = put(&mut g, 0, "Theater of Horrors");
    let bears = library(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| {
        g.turn == 5 && g.step == Step::Main1 && g.items.is_empty()
    });
    assert_eq!(g.obj(bears).zone, Zone::Exile, "exiled at your upkeep");
    assert!(!playable(&g, bears), "no opponent lost life this turn");
    act(&mut g, Action::Activate(theater, 0));
    act(&mut g, Action::Target(Target::Player(1)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[1].life, 39);
    assert!(playable(&g, bears), "now you may cast it");
    cast(&mut g, bears, &[], &[]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

#[test]
fn theater_of_horrors_only_during_your_turn() {
    let mut g = table();
    put(&mut g, 0, "Theater of Horrors");
    let opt = library(&mut g, 0, "Opt");
    advance(&mut g, |g| {
        g.turn == 5 && g.step == Step::Main1 && g.items.is_empty()
    });
    assert_eq!(g.obj(opt).zone, Zone::Exile);
    g.players[1].life -= 1;
    g.life_lost_this_turn[1] = true;
    assert!(playable(&g, opt));
    advance(&mut g, |g| g.turn == 6 && g.step == Step::Main1);
    assert_eq!(g.pending, Pending::Priority(1));
    g.life_lost_this_turn[1] = true;
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(
        !g.legal_actions().contains(&Action::Cast(opt)),
        "not on their turn"
    );
}

// ---- Wild-Magic Sorcerer ----

#[test]
fn wild_magic_sorcerer_gives_the_first_exile_spell_cascade() {
    let mut g = table();
    put(&mut g, 0, "Wild-Magic Sorcerer");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let shivan = g.add_card(0, cid("Shivan Dragon"), Zone::Exile);
    g.objects[shivan.0 as usize].playable = Some((0, 5));
    let opt = g.add_card(0, cid("Opt"), Zone::Exile);
    g.objects[opt.0 as usize].playable = Some((0, 5));
    act(&mut g, Action::Cast(shivan));
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
    assert_eq!(g.obj(bears).zone, Zone::Exile, "cascaded into");
    act(&mut g, Action::Cast(bears));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(shivan).zone, Zone::Battlefield);
    // The second spell from exile this turn: no cascade.
    let top = library(&mut g, 0, "Grizzly Bears");
    cast(&mut g, opt, &[], &[Action::Yes]);
    assert!(!matches!(g.pending, Pending::FreeCast(_)));
    assert_eq!(g.obj(opt).zone, Zone::Graveyard);
    assert_ne!(g.obj(top).zone, Zone::Exile, "nothing was cascaded");
}

// ---- You Find Some Prisoners ----

#[test]
fn you_find_some_prisoners_destroys_an_artifact() {
    let mut g = table();
    let ring = put(&mut g, 1, "Sol Ring");
    let yfsp = hand(&mut g, 0, "You Find Some Prisoners");
    act(&mut g, Action::CastModal(yfsp, 0));
    act(&mut g, Action::Target(obj(ring)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
}

#[test]
fn you_find_some_prisoners_interrogates_and_you_play_one_with_any_mana() {
    let mut g = table();
    let forest = library(&mut g, 1, "Forest");
    let opt = library(&mut g, 1, "Opt");
    let shivan = library(&mut g, 1, "Shivan Dragon");
    let yfsp = hand(&mut g, 0, "You Find Some Prisoners");
    act(&mut g, Action::CastModal(yfsp, 1));
    act(&mut g, Action::Target(Target::Player(1)));
    resolve_all(&mut g, &[Action::Pick(shivan)]);
    for c in [forest, opt, shivan] {
        assert_eq!(g.obj(c).zone, Zone::Exile);
    }
    assert!(!playable(&g, opt) && !playable(&g, forest), "only the chosen one");
    assert_eq!(g.obj(shivan).playable, Some((0, 5)));
    tap_all(&mut g, 0, "Mountain");
    assert!(playable(&g, shivan), "any color pays {{R}}{{R}}");
    cast(&mut g, shivan, &[], &[]);
    assert_eq!(g.obj(shivan).controller, 0);
}
