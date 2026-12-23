//! NL Commander precons, lane PA. Scripts in src/scripts/pre_pa.rs. Helpers copied from
//! tests/trc_tb.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with the first legal one.
fn attack(g: &mut Game, attacker: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// The top `n` cards of `p`'s library (top first).
fn top_cards(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    g.players[p].library.iter().rev().take(n).copied().collect()
}

// Parked (need bolt-core pieces; one line each in the lane report). Already parked by other lanes
// (same reason): Angelic Sleuth, Destroy Evil, Valorous Stance, Mana Geyser, Ghoulish Impetus,
// Tragic Arrogance, Noxious Gearhulk. Lane PB's (shared): Search the Premises, Whirler Rogue.
// Calling All Angels: Always Watching, Thraben Watcher (no "nontoken creatures you control" scope),
// Linvala, the Preserver (no "an opponent has more life / creatures than you" condition), Merchant
// of Truth (exalted for Clues), Seraph of the Sword (combat-only damage prevention to itself),
// Serra Avenger (first-three-turns cast lock), Wojek Investigator (per-opponent hand comparison).
// Reign of Dragons: Anger (graveyard static), Goddric (Celebration), Hit the Mother Lode (Treasures
// for the MV difference), Leyline Tyrant (red mana kept, pay-any-R), Magmaquake (creatures without
// flying and planeswalkers), Minion of the Mighty (pack tactics), Orb of Dragonkind (mana for Dragon
// abilities), Parapet Thrasher (unchosen-mode trigger), Skyline Despot (no "if you're the monarch"
// condition), The Elder Dragon War (read ahead).
// Read ahead, for whoever builds it: also test it with Doubling Season (CR 715.3b, 702.155a). It
// enters with twice the chosen number of lore counters, and that turn only a chapter with "exactly the
// number of lore counters on it" can trigger: choose 1, and II triggers with two counters, not I.
// 20 Ways to Win: Biovisionary, Halo Fountain (untap-creatures cost), Happily Ever After, Heliod's
// Intervention (target player gains 2X), Helix Pinnacle ({X} kind counters), Liliana's Contract,
// Mayael's Aria, Drown in Dreams (target player mills 2X), The Eternal Wanderer.
// Urza's Iron Alliance: Armix, Chrome Courier, Hexavus, Kayla's Music Box, One with the Machine,
// Relic of Progenitus, Sai (sacrifice-two-artifacts cost), Sanwell, Scholar of New Horizons, Tawnos,
// Thopter Shop, Wire Surgeons, Wreck Hunter.
// Tramplesaurus Rex: Challenger Troll, Monstrous Onslaught, Rhonas (attack/block unless another
// power 4+), Surrak (total power condition), Tangleweave Armor (commander MV), Whiptongue Hydra,
// Witch's Clinic (target commander).
#[test]
fn every_lane_pre_pa_card_is_supported() {
    for &name in bolt_cards::scripts::PRE_PA_SCRIPTED {
        supported(name);
    }
}

#[test]
fn fire_diamond_enters_tapped_and_makes_red() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Fire Diamond");
    cast_with(&mut g, c, first);
    assert!(g.obj(c).tapped, "enters tapped");
    assert_eq!(
        g.def_of(c).mana,
        Some(bolt_core::ManaSource::of(&[bolt_core::Color::Red]))
    );
}

#[test]
fn radiant_fountain_gains_two_as_it_enters() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Radiant Fountain");
    let before = life(&g)[0];
    act(&mut g, Action::PlayLand(c));
    settle(&mut g);
    assert_eq!(life(&g)[0], before + 2);
}

#[test]
fn thornglint_bridge_is_an_indestructible_tapped_dual() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Thornglint Bridge");
    act(&mut g, Action::PlayLand(c));
    settle(&mut g);
    assert!(g.obj(c).tapped);
    assert!(g.keywords(c).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn carnage_tyrant_cant_be_countered() {
    let g = game2();
    let d = &g.defs[cid("Carnage Tyrant")];
    assert!(d.uncounterable && d.keywords.has(Keywords::TRAMPLE) && d.keywords.has(Keywords::HEXPROOF));
}

#[test]
fn steel_leaf_champion_dodges_small_blockers() {
    let g = game2();
    assert_eq!(
        g.defs[cid("Steel Leaf Champion")].not_blocked_by_power_at_most,
        Some(2)
    );
}

#[test]
fn regal_imperiosaur_pumps_other_dinosaurs() {
    let mut g = game2();
    let rex = put(&mut g, 0, "Regal Imperiosaur");
    let dino = put(&mut g, 0, "Carnage Tyrant");
    assert_eq!((g.power(dino), g.toughness(dino)), (8, 7));
    assert_eq!(g.power(rex), 5, "not itself");
}

#[test]
fn dungrove_elder_counts_forests() {
    let mut g = game2();
    let c = put(&mut g, 0, "Dungrove Elder");
    assert_eq!((g.power(c), g.toughness(c)), (5, 5), "five Forests");
    put(&mut g, 0, "Forest");
    assert_eq!(g.power(c), 6);
}

#[test]
fn ripjaw_raptor_draws_when_dealt_damage() {
    let mut g = game2();
    let c = put(&mut g, 0, "Ripjaw Raptor");
    let bolt = hand(&mut g, 0, "Breath Weapon");
    let before = g.players[0].hand.len();
    cast_with(&mut g, bolt, first);
    assert_eq!(g.obj(c).damage, 2);
    assert_eq!(
        g.players[0].hand.len(),
        before,
        "Breath Weapon left the hand, one card drawn"
    );
}

#[test]
fn colossal_majesty_draws_only_with_a_big_creature() {
    let mut g = game2();
    put(&mut g, 0, "Colossal Majesty");
    let hand_before = g.players[0].hand.len();
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[0].hand.len(), hand_before + 1, "draw step only");
    put(&mut g, 0, "Ripjaw Raptor");
    let hand_before = g.players[0].hand.len();
    turn_of(&mut g, 7, 0);
    assert_eq!(
        g.players[0].hand.len(),
        hand_before + 2,
        "draw step and the Majesty"
    );
}

#[test]
fn hulking_raptor_adds_two_green_in_the_first_main_phase() {
    let mut g = game2();
    put(&mut g, 0, "Hulking Raptor");
    assert!(g.defs[cid("Hulking Raptor")].ward.is_some());
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[0].pool.len(), 2);
}

#[test]
fn overwhelming_stampede_pumps_by_greatest_power_with_trample() {
    let mut g = game2();
    let big = put(&mut g, 0, "Carnage Tyrant");
    let small = put(&mut g, 0, "Dungrove Elder");
    let c = hand(&mut g, 0, "Overwhelming Stampede");
    cast_with(&mut g, c, first);
    assert_eq!(g.power(big), 14);
    assert_eq!(g.power(small), 12);
    assert!(g.keywords(small).has(Keywords::TRAMPLE));
}

#[test]
fn crucible_of_fire_pumps_dragons_only() {
    let mut g = game2();
    put(&mut g, 0, "Crucible of Fire");
    let dragon = put(&mut g, 0, "Terror of Mount Velus");
    let other = put(&mut g, 0, "Ripjaw Raptor");
    assert_eq!((g.power(dragon), g.toughness(dragon)), (8, 8));
    assert_eq!(g.power(other), 4);
}

#[test]
fn terror_of_mount_velus_gives_your_team_double_strike() {
    let mut g = game2();
    let other = put(&mut g, 0, "Ripjaw Raptor");
    let foe = put(&mut g, 1, "Regal Imperiosaur");
    let c = hand(&mut g, 0, "Terror of Mount Velus");
    cast_with(&mut g, c, first);
    assert!(g.keywords(other).has(Keywords::DOUBLE_STRIKE));
    assert!(!g.keywords(foe).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn breath_weapon_spares_dragons() {
    let mut g = game2();
    let dragon = put(&mut g, 0, "Terror of Mount Velus");
    let other = put(&mut g, 1, "Ripjaw Raptor");
    let c = hand(&mut g, 0, "Breath Weapon");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(dragon).damage, 0);
    assert_eq!(g.obj(other).damage, 2);
}

#[test]
fn shivan_devastator_enters_with_x_counters() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Shivan Devastator");
    act(&mut g, Action::CastX(c, 4));
    settle(&mut g);
    assert_eq!(g.power(c), 4);
    assert!(g.keywords(c).has(Keywords::HASTE));
}

#[test]
fn count_on_luck_exiles_a_playable_card_each_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Count on Luck");
    let top = top_cards(&g, 0, 1)[0];
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(top).zone, Zone::Exile);
    assert!(
        g.legal_actions().contains(&Action::PlayLand(top)),
        "the exiled Plains is playable"
    );
}

#[test]
fn darksteel_juggernaut_counts_artifacts_and_must_attack() {
    let mut g = game2();
    let c = put(&mut g, 0, "Darksteel Juggernaut");
    assert_eq!(g.power(c), 1, "itself");
    put(&mut g, 0, "Fire Diamond");
    assert_eq!((g.power(c), g.toughness(c)), (2, 2));
    assert!(g.defs[cid("Darksteel Juggernaut")].must_attack);
}

#[test]
fn sphinxs_revelation_gains_and_draws_x() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Sphinx's Revelation");
    let (life0, hand0) = (life(&g)[0], g.players[0].hand.len());
    act(&mut g, Action::CastX(c, 3));
    settle(&mut g);
    assert_eq!(life(&g)[0], life0 + 3);
    assert_eq!(g.players[0].hand.len(), hand0 - 1 + 3);
}

#[test]
fn pugnacious_hammerskull_is_stunned_attacking_without_another_dinosaur() {
    let mut g = game2();
    let c = put(&mut g, 0, "Pugnacious Hammerskull");
    attack(&mut g, c, 1);
    assert_eq!(g.obj(c).stun, 1);
    let mut g = game2();
    let c = put(&mut g, 0, "Pugnacious Hammerskull");
    put(&mut g, 0, "Carnage Tyrant");
    attack(&mut g, c, 1);
    assert_eq!(g.obj(c).stun, 0, "another Dinosaur");
}

#[test]
fn clifftop_lookout_puts_a_land_onto_the_battlefield_tapped() {
    let mut g = game2();
    let plains = named(&g, 0, "Plains").len();
    let c = hand(&mut g, 0, "Clifftop Lookout");
    cast_with(&mut g, c, first);
    let now = named(&g, 0, "Plains");
    assert_eq!(now.len(), plains + 1);
    assert!(now
        .iter()
        .any(|&x| g.obj(x).tapped && g.obj(x).since_turn == g.turn));
}

#[test]
fn scrapshooter_destroys_only_when_the_gift_is_promised() {
    let mut g = game2();
    let rock = put(&mut g, 1, "Fire Diamond");
    let c = hand(&mut g, 0, "Scrapshooter");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(rock).zone, Zone::Battlefield, "no gift");
    let mut g = game2();
    let rock = put(&mut g, 1, "Fire Diamond");
    let c = hand(&mut g, 0, "Scrapshooter");
    let theirs = g.players[1].hand.len();
    act(&mut g, Action::CastKicked(c));
    run(&mut g, pick(vec![Target::Object(rock)]));
    assert_eq!(g.obj(rock).zone, Zone::Graveyard);
    assert_eq!(g.players[1].hand.len(), theirs + 1, "the gift");
}

#[test]
fn reya_dawnbringer_may_reanimate_each_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Reya Dawnbringer");
    let dead = graveyard(&mut g, 0, "Carnage Tyrant");
    g.start_turn(5, 0);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) || g.step == Step::Main1
    });
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(dead).zone, Zone::Battlefield);
}

#[test]
fn metropolis_reformer_gains_the_damage_and_gives_hexproof() {
    let mut g = game2();
    let c = put(&mut g, 0, "Metropolis Reformer");
    assert!(g.defs[cid("Metropolis Reformer")].player_hexproof);
    let before = life(&g)[0];
    let w = hand(&mut g, 0, "Breath Weapon");
    cast_with(&mut g, w, first);
    assert_eq!(g.obj(c).damage, 2);
    assert_eq!(life(&g)[0], before + 2);
}

#[test]
fn fateful_absence_gives_the_controller_a_clue() {
    let mut g = game2();
    let foe = put(&mut g, 1, "Carnage Tyrant");
    let victim = put(&mut g, 1, "Ripjaw Raptor");
    let c = hand(&mut g, 0, "Fateful Absence");
    cast_with(&mut g, c, pick(vec![Target::Object(victim)]));
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
    assert_eq!(g.obj(foe).zone, Zone::Battlefield);
    assert_eq!(tokens(&g, 1, "Clue").len(), 1);
    assert_eq!(tokens(&g, 0, "Clue").len(), 0);
}

#[test]
fn souls_attendant_may_gain_on_any_creature_entering() {
    let mut g = game2();
    put(&mut g, 0, "Soul's Attendant");
    let before = life(&g)[0];
    let c = hand(&mut g, 0, "Ripjaw Raptor");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(life(&g)[0], before + 1);
    let c = hand(&mut g, 0, "Regal Imperiosaur");
    cast_with(&mut g, c, no_or_first);
    assert_eq!(life(&g)[0], before + 1, "declined");
}

#[test]
fn auriok_champion_has_protection_from_black_and_red() {
    let mut g = game2();
    let c = put(&mut g, 0, "Auriok Champion");
    let w = hand(&mut g, 0, "Breath Weapon");
    let before = life(&g)[0];
    cast_with(&mut g, w, first);
    assert_eq!(g.obj(c).damage, 0, "red damage prevented");
    let r = hand(&mut g, 0, "Ripjaw Raptor");
    cast_with(&mut g, r, yes_or_first);
    assert_eq!(life(&g)[0], before + 1);
}

#[test]
fn alseid_sacrifices_to_protect_a_creature() {
    let mut g = game2();
    let c = put(&mut g, 0, "Alseid of Life's Bounty");
    let t = put(&mut g, 0, "Ripjaw Raptor");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        [Action::Target(Target::Object(t)), Action::Mode(3)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    let w = hand(&mut g, 0, "Breath Weapon");
    cast_with(&mut g, w, first);
    assert_eq!(g.obj(t).damage, 0, "protection from red");
}

#[test]
fn lignify_makes_a_vanilla_zero_four() {
    let mut g = game2();
    let t = put(&mut g, 0, "Carnage Tyrant");
    let c = hand(&mut g, 0, "Lignify");
    cast_with(&mut g, c, pick(vec![Target::Object(t)]));
    assert_eq!((g.power(t), g.toughness(t)), (0, 4));
    assert!(!g.keywords(t).has(Keywords::TRAMPLE));
}

#[test]
fn grasp_of_fate_exiles_until_it_leaves() {
    let mut g = multi(3);
    let a = put(&mut g, 1, "Fire Diamond");
    let b = put(&mut g, 2, "Ripjaw Raptor");
    let c = hand(&mut g, 0, "Grasp of Fate");
    cast_with(&mut g, c, pick(vec![Target::Object(a), Target::Object(b)]));
    assert_eq!(g.obj(a).zone, Zone::Exile);
    assert_eq!(g.obj(b).zone, Zone::Exile);
}
