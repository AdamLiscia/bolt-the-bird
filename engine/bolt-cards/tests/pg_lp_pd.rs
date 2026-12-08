//! Mac lane PD: the missing cards of DonSpider's The Goat (NL 55). Engine pieces in
//! game/lp_pd.rs. Two-player tests unless named "four seats" (seat 0 active; 1, 2, 3 follow).
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, PlayerPurpose, Step, Target, Zone,
};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool (99 Plains each) with `seats` players, at seat 0's first main
/// phase on turn 3; every seat has five of each basic.
fn table(seats: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let names = [
        "Bello, Bard of the Brambles",
        "Ms. Bumbleflower",
        "Glarb, Calamity's Augur",
        "Kaalia of the Vast",
    ];
    let cmds: Vec<usize> = names[..seats].iter().map(|n| cid(n)).collect();
    let mut g = if seats == 2 {
        Game::new_commander(
            set("CMD").unwrap().defs.clone(),
            [&plains, &plains],
            [cmds[0], cmds[1]],
            7,
            0,
        )
    } else {
        let decks: Vec<&[usize]> = vec![&plains; seats];
        let cm: Vec<&[usize]> = cmds.iter().map(std::slice::from_ref).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; bolt_core::game::MAX_SEATS],
        };
        Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cm, options, 7, 0)
    };
    g.auto_pass = false;
    for p in 0..seats {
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
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn first(g: &Game) -> Action {
    *g.legal_actions()
        .first()
        .unwrap_or_else(|| panic!("{:?}", g.pending))
}

/// Passes (no attacks, no blocks, the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..5000 {
        if done(g) {
            return;
        }
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    panic!("never done: {:?} {:?}", g.pending, g.decision);
}

/// Passes priority until the stack is empty, answering questions with `f`.
fn settle(g: &mut Game, f: &mut dyn FnMut(&Game) -> Action) {
    for _ in 0..500 {
        let asking = matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_));
        if g.items.is_empty() && g.triggered.is_empty() && !asking {
            return;
        }
        let a = if asking { f(g) } else { Action::PassPriority };
        act(g, a);
    }
    panic!("didn't settle: {:?} {:?}", g.pending, g.decision);
}

fn cast(g: &mut Game, c: ObjId, targets: &[Target]) {
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g, &mut first);
}

fn activate(g: &mut Game, id: ObjId, n: usize, targets: &[Target]) {
    act(g, Action::Activate(id, n));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g, &mut first);
}

fn controller(g: &Game, id: ObjId) -> usize {
    g.obj(id).controller
}

fn treasures(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&c| g.is_token(c) && g.def_of(c).name == "Treasure")
        .collect()
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

#[test]
fn every_lane_lp_pd_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_PD_SCRIPTED {
        supported(name);
    }
}

// ---- giving permanents away ----

#[test]
fn donate_harmless_offering_and_wrong_turn_give_control() {
    let mut g = table(2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let d = hand(&mut g, 0, "Donate");
    cast(&mut g, d, &[Target::Player(1), obj(bears)]);
    assert_eq!(controller(&g, bears), 1);
    assert_eq!(g.obj(bears).owner, 0);

    // Harmless Offering: only opponents are offered (four seats).
    let mut g = table(4);
    let stone = put(&mut g, 0, "Mind Stone");
    let h = hand(&mut g, 0, "Harmless Offering");
    act(&mut g, Action::Cast(h));
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::Target(Target::Player(0))));
    assert!(legal.contains(&Action::Target(Target::Player(3))));
    act(&mut g, Action::Target(Target::Player(3)));
    act(&mut g, Action::Target(obj(stone)));
    settle(&mut g, &mut first);
    assert_eq!(controller(&g, stone), 3);

    // Wrong Turn: an opponent's creature to another opponent, removed from combat isn't needed here.
    let mut g = table(4);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let w = hand(&mut g, 0, "Wrong Turn");
    cast(&mut g, w, &[Target::Player(2), obj(theirs)]);
    assert_eq!(controller(&g, theirs), 2);
}

#[test]
fn a_creature_given_away_has_summoning_sickness_and_leaves_combat() {
    // Seat 0 attacks seat 1 with Bears, then gives them to seat 1 with Wrong Turn (an instant)
    // before blocks: removed from combat (CR 506.4); no damage.
    let mut g = table(2);
    for c in g.battlefield.clone() {
        if g.types_of(c).creature {
            g.objects[c.0 as usize].tapped = true;
        }
    }
    let bears = put(&mut g, 0, "Grizzly Bears");
    let w = hand(&mut g, 0, "Wrong Turn");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    let life = g.players[1].life;
    cast(&mut g, w, &[Target::Player(1), obj(bears)]);
    assert_eq!(controller(&g, bears), 1);
    assert!(!g.combat.as_ref().is_some_and(|c| c.attackers.contains(&bears)));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, life);
    assert_eq!(g.obj(bears).since_turn, g.turn, "CR 302.6");
}

#[test]
fn bazaar_trader_gives_your_land_to_target_player() {
    let mut g = table(4);
    let t = put(&mut g, 0, "Bazaar Trader");
    let land = g.permanents(0).find(|&x| g.types_of(x).land).unwrap();
    activate(&mut g, t, 0, &[Target::Player(2), obj(land)]);
    assert_eq!(controller(&g, land), 2);
}

#[test]
fn zedruu_gives_away_and_then_gains_and_draws_per_owned_permanent() {
    let mut g = table(2);
    let z = put(&mut g, 0, "Zedruu the Greathearted");
    let stone = put(&mut g, 0, "Mind Stone");
    let bears = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, z, 0, &[Target::Player(1), obj(stone)]);
    activate(&mut g, z, 0, &[Target::Player(1), obj(bears)]);
    assert_eq!((controller(&g, stone), controller(&g, bears)), (1, 1));
    // Seat 0's next upkeep: X = 2.
    let (life, hand) = (g.players[0].life, g.players[0].hand.len());
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.players[0].life, life + 2);
    assert_eq!(
        g.players[0].hand.len(),
        hand + 2 + 1,
        "two from Zedruu, one from the draw step"
    );
}

#[test]
fn stiltzkin_gives_another_permanent_and_draws_if_it_moved() {
    let mut g = table(2);
    let s = put(&mut g, 0, "Stiltzkin, Moogle Merchant");
    let stone = put(&mut g, 0, "Mind Stone");
    act(&mut g, Action::Activate(s, 0));
    act(&mut g, Action::Target(Target::Player(1)));
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::Target(obj(s))), "another permanent");
    act(&mut g, Action::Target(obj(stone)));
    let hand = g.players[0].hand.len();
    settle(&mut g, &mut first);
    assert_eq!(controller(&g, stone), 1);
    assert_eq!(g.players[0].hand.len(), hand + 1);
}

#[test]
fn yes_man_goes_to_an_opponent_draws_two_and_leaves_soldiers_for_its_owner() {
    let mut g = table(2);
    let y = put(&mut g, 0, "Yes Man, Personal Securitron");
    let hand = g.players[0].hand.len();
    activate(&mut g, y, 0, &[Target::Player(1)]);
    assert_eq!(controller(&g, y), 1);
    assert_eq!(g.players[0].hand.len(), hand + 2);
    assert_eq!(g.obj(y).quest, 1);
    // It dies under seat 1's control: its owner (seat 0) creates one tapped Soldier.
    let bolt = hand_card(&mut g, 0, "Lightning Bolt");
    cast(&mut g, bolt, &[obj(y)]);
    assert_eq!(g.obj(y).zone, Zone::Graveyard);
    let soldiers: Vec<ObjId> = g
        .permanents(0)
        .filter(|&c| g.is_token(c) && g.def_of(c).name == "Soldier")
        .collect();
    assert_eq!(soldiers.len(), 1);
    assert!(g.obj(soldiers[0]).tapped);
    // Only during your turn.
    let mut g = table(2);
    let y = put(&mut g, 0, "Yes Man, Personal Securitron");
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    g.objects[y.0 as usize].controller = 1;
    assert!(
        !g.legal_actions().contains(&Action::Activate(y, 0)),
        "not seat 1's turn"
    );
}

fn hand_card(g: &mut Game, p: usize, name: &str) -> ObjId {
    hand(g, p, name)
}

#[test]
fn jinxed_choker_moves_at_your_end_step_and_burns_its_controller() {
    let mut g = table(2);
    let j = put(&mut g, 0, "Jinxed Choker");
    advance(&mut g, |g| {
        g.step == Step::End && g.pending == Pending::ChooseTarget(0)
    });
    act(&mut g, Action::Target(Target::Player(1)));
    advance(&mut g, |g| controller(g, j) == 1);
    assert_eq!(g.obj(j).kind_counters, 1);
    let life = g.players[1].life;
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    assert_eq!(g.players[1].life, life - 1, "its upkeep trigger");
    // {3}: put one, or remove one.
    activate(&mut g, j, 0, &[]);
    assert_eq!(g.obj(j).kind_counters, 2);
    activate(&mut g, j, 1, &[]);
    activate(&mut g, j, 1, &[]);
    activate(&mut g, j, 1, &[]);
    assert_eq!(g.obj(j).kind_counters, 0);
}

#[test]
fn purse_and_rope_go_to_the_player_on_your_right_four_seats() {
    let mut g = table(4);
    let purse = put(&mut g, 0, "Bucknard's Everfull Purse");
    activate(&mut g, purse, 0, &[]);
    let n = treasures(&g, 0).len();
    assert!((1..=4).contains(&n), "{n}");
    assert_eq!(controller(&g, purse), 3, "the player before seat 0 in turn order");
    let rope = put(&mut g, 1, "Hithlain Rope");
    g.objects[rope.0 as usize].controller = 2;
    // Seat 2 draws with it on its priority: then seat 1 has it.
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(2));
    let hand = g.players[2].hand.len();
    activate(&mut g, rope, 1, &[]);
    assert_eq!(g.players[2].hand.len(), hand + 1);
    assert_eq!(controller(&g, rope), 1);
}

#[test]
fn hithlain_rope_fetches_a_basic_and_moves_two_players() {
    let mut g = table(2);
    let rope = put(&mut g, 0, "Hithlain Rope");
    let basic = g.add_card(0, cid("Forest"), Zone::Library);
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    act(&mut g, Action::Activate(rope, 0));
    settle(&mut g, &mut |g: &Game| {
        if g.legal_actions().contains(&Action::Pick(basic)) {
            Action::Pick(basic)
        } else {
            first(g)
        }
    });
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands + 1);
    assert_eq!(controller(&g, rope), 1);
}

#[test]
fn rust_elemental_cant_sacrifice_hithlain_rope_so_it_taps_and_you_lose_four() {
    let mut g = table(2);
    let r = put(&mut g, 0, "Rust Elemental");
    put(&mut g, 0, "Hithlain Rope");
    let life = g.players[0].life;
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert!(g.obj(r).tapped);
    assert_eq!(g.players[0].life, life - 4);
    // With a Mind Stone: it's sacrificed instead.
    let mut g = table(2);
    let r = put(&mut g, 0, "Rust Elemental");
    let stone = put(&mut g, 0, "Mind Stone");
    let life = g.players[0].life;
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(stone).zone, Zone::Graveyard);
    assert!(!g.obj(r).tapped);
    assert_eq!(g.players[0].life, life);
}

#[test]
fn pendant_of_prosperity_enters_under_an_opponent_and_both_draw() {
    let mut g = table(2);
    let p = hand(&mut g, 0, "Pendant of Prosperity");
    cast(&mut g, p, &[]);
    assert_eq!(controller(&g, p), 1, "two players: the opponent");
    // Four seats: the chosen opponent.
    let mut g = table(4);
    let p = hand(&mut g, 0, "Pendant of Prosperity");
    act(&mut g, Action::Cast(p));
    let mut asked = false;
    for _ in 0..50 {
        if let Some(Decision::ChooseOpponent {
            purpose: PlayerPurpose::Opponent,
        }) = g.decision
        {
            asked = true;
            act(&mut g, Action::ChoosePlayer(2));
            break;
        }
        act(&mut g, Action::PassPriority);
    }
    assert!(asked);
    assert_eq!(controller(&g, p), 2);
    // Seat 2 activates it: seat 2 draws, then seat 0 (its owner) draws.
    g.objects[p.0 as usize].since_turn = 0;
    while g.pending != Pending::Priority(2) {
        act(&mut g, Action::PassPriority);
    }
    let (h0, h2) = (g.players[0].hand.len(), g.players[2].hand.len());
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g, &mut |g: &Game| match g.decision {
        Some(Decision::LandFromHand) => *g.legal_actions().last().unwrap(),
        _ => first(g),
    });
    assert_eq!(g.players[2].hand.len(), h2 + 1);
    assert_eq!(g.players[0].hand.len(), h0 + 1);
}

#[test]
fn contested_war_zone_goes_to_the_player_whose_creature_hit_you() {
    let mut g = table(2);
    let z = put(&mut g, 0, "Contested War Zone");
    for c in g.battlefield.clone() {
        if g.types_of(c).creature {
            g.objects[c.0 as usize].tapped = true;
        }
    }
    let bears = put(&mut g, 1, "Grizzly Bears");
    g.start_turn(4, 1);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(controller(&g, z), 1);
}

// ---- exchanges ----

#[test]
fn vedalken_plotter_exchanges_lands() {
    let mut g = table(2);
    let mine = put(&mut g, 0, "Forest");
    let theirs = put(&mut g, 1, "Island");
    let v = hand(&mut g, 0, "Vedalken Plotter");
    act(&mut g, Action::Cast(v));
    settle(&mut g, &mut |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => {
            let l = g.legal_actions();
            if l.contains(&Action::Target(obj(mine))) {
                Action::Target(obj(mine))
            } else {
                Action::Target(obj(theirs))
            }
        }
        _ => first(g),
    });
    assert_eq!((controller(&g, mine), controller(&g, theirs)), (1, 0));
}

#[test]
fn role_reversal_and_legerdemain_pair_targets_that_share_a_type() {
    let mut g = table(2);
    let stone = put(&mut g, 0, "Mind Stone");
    let their_stone = put(&mut g, 1, "Mind Stone");
    let their_bears = put(&mut g, 1, "Grizzly Bears");
    let r = hand(&mut g, 0, "Role Reversal");
    act(&mut g, Action::Cast(r));
    act(&mut g, Action::Target(obj(stone)));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(obj(their_stone))));
    assert!(
        !legal.contains(&Action::Target(obj(their_bears))),
        "no shared type"
    );
    assert!(!legal.contains(&Action::Target(obj(stone))));
    act(&mut g, Action::Target(obj(their_stone)));
    settle(&mut g, &mut first);
    assert_eq!((controller(&g, stone), controller(&g, their_stone)), (1, 0));

    // Legerdemain: the first target is an artifact or creature (never a land).
    let mut g = table(2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let land = g.permanents(0).find(|&x| g.types_of(x).land).unwrap();
    let l = hand(&mut g, 0, "Legerdemain");
    act(&mut g, Action::Cast(l));
    assert!(!g.legal_actions().contains(&Action::Target(obj(land))));
    act(&mut g, Action::Target(obj(bears)));
    act(&mut g, Action::Target(obj(angel)));
    settle(&mut g, &mut first);
    assert_eq!((controller(&g, bears), controller(&g, angel)), (1, 0));
}

#[test]
fn modify_memory_needs_different_controllers_and_draws_if_neither_is_yours() {
    let mut g = table(4);
    let a = put(&mut g, 1, "Grizzly Bears");
    let a2 = put(&mut g, 1, "Savannah Lions");
    let b = put(&mut g, 2, "Serra Angel");
    let m = hand(&mut g, 0, "Modify Memory");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(obj(a)));
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::Target(obj(a2))), "same controller");
    assert!(legal.contains(&Action::Target(obj(b))));
    act(&mut g, Action::Target(obj(b)));
    let hand = g.players[0].hand.len();
    settle(&mut g, &mut first);
    assert_eq!((controller(&g, a), controller(&g, b)), (2, 1));
    assert_eq!(g.players[0].hand.len(), hand + 3);
}

#[test]
fn shifting_grift_exchanges_two_creatures() {
    let mut g = table(2);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let s = hand(&mut g, 0, "Shifting Grift");
    act(&mut g, Action::CastModal(s, 0));
    act(&mut g, Action::Target(obj(mine)));
    act(&mut g, Action::Target(obj(theirs)));
    settle(&mut g, &mut first);
    assert_eq!((controller(&g, mine), controller(&g, theirs)), (1, 0));
}

#[test]
fn reins_of_power_swaps_creatures_until_end_of_turn_with_haste() {
    let mut g = table(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Serra Angel");
    let other = put(&mut g, 1, "Savannah Lions");
    g.objects[theirs.0 as usize].tapped = true;
    let r = hand(&mut g, 0, "Reins of Power");
    cast(&mut g, r, &[Target::Player(2)]);
    assert_eq!(
        (
            controller(&g, mine),
            controller(&g, theirs),
            controller(&g, other)
        ),
        (2, 0, 1)
    );
    assert!(!g.obj(theirs).tapped);
    assert!(g.keywords(theirs).has(Keywords::HASTE));
    advance(&mut g, |g| g.active == 1);
    assert_eq!(
        (controller(&g, mine), controller(&g, theirs)),
        (0, 2),
        "back at the cleanup step"
    );
}

// ---- the rest ----

#[test]
fn aggressive_mining_stops_land_plays_and_trades_a_land_for_two_cards_once_a_turn() {
    let mut g = table(2);
    let m = put(&mut g, 0, "Aggressive Mining");
    let land = hand(&mut g, 0, "Forest");
    assert!(!g.legal_actions().contains(&Action::PlayLand(land)));
    let victim = g.permanents(0).find(|&x| g.types_of(x).land).unwrap();
    let hand = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(m, 0, victim));
    settle(&mut g, &mut first);
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), hand + 2);
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::ActivateWith(x, ..) if *x == m)));
}

#[test]
fn grid_monitor_stops_creature_spells_only() {
    let mut g = table(2);
    put(&mut g, 0, "Grid Monitor");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let stone = hand(&mut g, 0, "Mind Stone");
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::Cast(bears)));
    assert!(legal.contains(&Action::Cast(stone)));
}

#[test]
fn godhead_of_awe_makes_other_creatures_one_one() {
    let mut g = table(2);
    let godhead = put(&mut g, 0, "Godhead of Awe");
    let angel = put(&mut g, 1, "Serra Angel");
    assert_eq!((g.power(angel), g.toughness(angel)), (1, 1));
    assert_eq!((g.power(godhead), g.toughness(godhead)), (4, 4));
}

#[test]
fn illusions_of_grandeur_gains_twenty_and_loses_it_when_it_leaves() {
    let mut g = table(2);
    let i = hand(&mut g, 0, "Illusions of Grandeur");
    let life = g.players[0].life;
    cast(&mut g, i, &[]);
    assert_eq!(g.players[0].life, life + 20);
    // Cumulative upkeep {2}: not paid, sacrificed: lose 20.
    g.start_turn(5, 0);
    advance(&mut g, |g| {
        g.step == Step::Main1 || matches!(g.decision, Some(Decision::PayUpkeep { .. }))
    });
    act(&mut g, Action::No);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(i).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, life);
}

#[test]
fn tataru_taru_draws_and_makes_a_treasure_once_on_your_turn() {
    let mut g = table(2);
    let t = hand(&mut g, 0, "Tataru Taru");
    let (h0, h1) = (g.players[0].hand.len(), g.players[1].hand.len());
    act(&mut g, Action::Cast(t));
    settle(&mut g, &mut |g: &Game| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(Target::Player(1)),
        Pending::Decide(1) => Action::Yes,
        _ => first(g),
    });
    assert_eq!(g.players[0].hand.len(), h0 - 1 + 1);
    assert_eq!(
        g.players[1].hand.len(),
        h1 + 1,
        "the opponent drew on seat 0's turn"
    );
    let tr = treasures(&g, 0);
    assert_eq!(tr.len(), 1, "once each turn");
    assert!(g.obj(tr[0]).tapped);
    // On seat 1's own turn: its draw step draw makes nothing.
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(treasures(&g, 0).len(), 1);
}

#[test]
fn taunt_from_the_rampart_goads_and_stops_blocks_four_seats() {
    let mut g = table(4);
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let t = hand(&mut g, 0, "Taunt from the Rampart");
    cast(&mut g, t, &[]);
    for &c in &theirs {
        assert!(g.goaded.iter().any(|e| e.0 == c), "goaded");
    }
    for c in g.battlefield.clone() {
        if g.types_of(c).creature && !theirs.contains(&c) {
            g.objects[c.0 as usize].tapped = true;
        }
    }
    let mine = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    let target = if g.multi_combat {
        Action::AttackPlayer(mine, 1)
    } else {
        Action::Attack(mine)
    };
    act(&mut g, target);
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(_)) || g.step == Step::Main2
    });
    if let Pending::DeclareBlockers(_) = g.pending {
        assert!(
            !g.legal_actions()
                .iter()
                .any(|a| matches!(a, Action::Block { .. })),
            "can't block"
        );
    }
}

#[test]
fn valley_floodcaller_flashes_noncreature_spells_and_pumps_otters() {
    let mut g = table(2);
    let v = put(&mut g, 0, "Valley Floodcaller");
    g.objects[v.0 as usize].tapped = true;
    let stone = hand(&mut g, 0, "Mind Stone");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    // Seat 1's turn: seat 0 may cast the artifact, not the creature.
    g.start_turn(4, 1);
    advance(&mut g, |g| {
        g.pending == Pending::Priority(0) && g.step == Step::Main1
    });
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Cast(stone)));
    assert!(!legal.contains(&Action::Cast(bears)));
    let p = g.power(v);
    cast(&mut g, stone, &[]);
    assert_eq!(g.power(v), p + 1, "an Otter");
    assert!(!g.obj(v).tapped, "untapped");
}

#[test]
fn nine_lives_prevents_damage_counts_to_nine_then_you_lose() {
    let mut g = table(4);
    let n = put(&mut g, 1, "Nine Lives");
    let life = g.players[1].life;
    for i in 0..9 {
        for x in g.permanents(0).collect::<Vec<_>>() {
            g.objects[x.0 as usize].tapped = false;
        }
        let b = hand(&mut g, 0, "Lightning Bolt");
        cast(&mut g, b, &[Target::Player(1)]);
        assert_eq!(g.players[1].life, life, "prevented");
        if i < 8 {
            assert_eq!(g.obj(n).kind_counters, i + 1);
        }
    }
    assert_ne!(
        g.obj(n).zone,
        Zone::Battlefield,
        "exiled (then gone with its owner)"
    );
    assert!(g.has_left(1), "seat 1 lost the game");
    assert!(!g.is_over());
}

#[test]
fn pumpkin_bombs_discards_two_draws_three_burns_and_moves() {
    let mut g = table(4);
    let b = put(&mut g, 0, "Pumpkin Bombs");
    let cards: Vec<ObjId> = ["Plains", "Island", "Swamp"]
        .iter()
        .map(|n| hand(&mut g, 0, n))
        .collect();
    let hand_before = g.players[0].hand.len();
    let life = g.players[2].life;
    act(&mut g, Action::ActivateWith(b, 0, cards[0]));
    settle(&mut g, &mut |g: &Game| match (&g.pending, &g.decision) {
        (_, Some(Decision::PayWithObjects { .. })) => Action::Pick(cards[1]),
        (Pending::ChooseTarget(_), _) => Action::Target(Target::Player(2)),
        _ => first(g),
    });
    assert_eq!(g.obj(cards[0]).zone, Zone::Graveyard);
    assert_eq!(g.obj(cards[1]).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), hand_before - 2 + 3);
    assert_eq!(g.players[2].life, life - 1, "one fuse counter");
    assert_eq!(controller(&g, b), 2);
    assert_eq!(g.obj(b).kind_counters, 1);
}

// ---- Soulless Jailer ----

#[test]
fn soulless_jailer_keeps_permanent_cards_in_graveyards() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let bears = g.add_card(1, cid("Grizzly Bears"), Zone::Graveyard);
        let jailer = put(&mut g, 0, "Soulless Jailer");
        g.move_card(bears, Zone::Battlefield);
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "can't enter");
        // A real return: Reanimate targets it and does nothing; the next permanent enters
        // normally, under its own controller.
        let r = hand(&mut g, 0, "Reanimate");
        cast(&mut g, r, &[Target::Object(bears)]);
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        let ring = hand(&mut g, 0, "Sol Ring");
        cast(&mut g, ring, &[]);
        assert_eq!((g.obj(ring).zone, controller(&g, ring)), (Zone::Battlefield, 0));
        // Gone: it returns.
        g.move_card(jailer, Zone::Graveyard);
        g.move_card(bears, Zone::Battlefield);
        assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    }
}

#[test]
fn soulless_jailer_stops_noncreature_casts_from_graveyards() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let tt = g.add_card(0, cid("Think Twice"), Zone::Graveyard);
        let casts_it = |g: &Game| {
            g.legal_actions()
                .iter()
                .any(|a| matches!(a, Action::CastFlashback(c) if *c == tt))
        };
        assert!(casts_it(&g));
        put(&mut g, 1, "Soulless Jailer"); // anyone's
        assert!(!casts_it(&g));
    }
}

// ---- per-player attack restrictions: Pramikon, Sky Rampart; The Second Doctor ----

/// Casts Pramikon for seat 0, choosing direction `mode` (0 left, 1 right) as it enters.
fn pramikon(g: &mut Game, mode: u8) {
    let c = hand(g, 0, "Pramikon, Sky Rampart");
    act(g, Action::Cast(c));
    settle(g, &mut |g| {
        if g.legal_actions().contains(&Action::Mode(mode)) {
            Action::Mode(mode)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(c).chosen_mode, Some(mode));
}

#[test]
fn pramikon_four_seats_attack_only_the_nearest_opponent_in_the_chosen_direction() {
    for multi in [false, true] {
        for (mode, only) in [(0, 1), (1, 3)] {
            let mut g = table(4);
            g.multi_combat = multi;
            let bears = put(&mut g, 0, "Grizzly Bears");
            pramikon(&mut g, mode);
            advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
            let legal = g.legal_actions();
            if multi {
                for q in 1..4 {
                    let ok = legal.contains(&Action::AttackPlayer(bears, q));
                    assert_eq!(ok, q == only, "mode {mode}, seat {q}");
                }
            } else {
                // Combat-lite: one opponent can be attacked, so no choice is asked.
                assert_eq!(g.defender(), only, "mode {mode}");
                assert!(legal.contains(&Action::Attack(bears)));
            }
        }
    }
}

#[test]
fn pramikon_two_seats_changes_nothing_for_the_one_opponent() {
    let mut g = table(2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    pramikon(&mut g, 1);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    assert!(g.legal_actions().contains(&Action::Attack(bears)));
}

/// Plays to seat 0's end step and answers The Second Doctor's "may draw" for each seat
/// (`yes[q]`), checking they're asked in turn order from seat 0.
fn doctor_round(g: &mut Game, yes: &[bool]) {
    advance(g, |g| matches!(g.decision, Some(Decision::MayDrawCard { .. })));
    let mut asked = Vec::new();
    while let (Pending::Decide(q), Some(Decision::MayDrawCard { .. })) = (g.pending, g.decision.clone()) {
        asked.push(q);
        act(g, if yes[q] { Action::Yes } else { Action::No });
    }
    assert_eq!(
        asked,
        (0..yes.len()).collect::<Vec<_>>(),
        "each player, in turn order from you"
    );
}

#[test]
fn the_second_doctor_four_seats_an_opponent_who_drew_cant_attack_you() {
    for multi in [false, true] {
        let mut g = table(4);
        g.multi_combat = multi;
        put(&mut g, 0, "The Second Doctor");
        let b1 = put(&mut g, 1, "Grizzly Bears");
        let hands: Vec<usize> = (0..4).map(|q| g.players[q].hand.len()).collect();
        doctor_round(&mut g, &[true, true, false, true]);
        assert_eq!(g.players[2].hand.len(), hands[2], "seat 2 declined");
        assert_eq!(g.players[1].hand.len(), hands[1] + 1);
        if multi {
            advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
            let legal = g.legal_actions();
            assert!(
                !legal.contains(&Action::AttackPlayer(b1, 0)),
                "seat 1 drew: not you"
            );
            assert!(legal.contains(&Action::AttackPlayer(b1, 2)));
        } else {
            advance(&mut g, |g| {
                matches!(g.decision, Some(Decision::ChooseOpponent { .. }))
            });
            assert_eq!(g.active, 1);
            let legal = g.legal_actions();
            assert!(!legal.contains(&Action::ChoosePlayer(0)), "{legal:?}");
            assert!(legal.contains(&Action::ChoosePlayer(2)) && legal.contains(&Action::ChoosePlayer(3)));
        }
    }
}

#[test]
fn the_second_doctor_two_seats_no_attack_after_drawing_and_no_maximum_hand_size() {
    for drew in [true, false] {
        let mut g = table(2);
        put(&mut g, 0, "The Second Doctor");
        let b1 = put(&mut g, 1, "Grizzly Bears");
        for _ in 0..6 {
            g.add_card(1, cid("Plains"), Zone::Hand);
        }
        doctor_round(&mut g, &[true, drew]);
        let can_attack = |g: &mut Game| {
            advance(g, |g| {
                g.active == 1 && (g.pending == Pending::DeclareAttackers(1) || g.step == Step::Main2)
            });
            g.pending == Pending::DeclareAttackers(1) && g.legal_actions().contains(&Action::Attack(b1))
        };
        assert_eq!(can_attack(&mut g), !drew);
        let n = g.players[1].hand.len();
        assert!(n > 7);
        advance(&mut g, |g| g.active == 0);
        assert!(g.players[1].hand.len() >= n, "no discard to hand size");
        // Seat 1 declines the next time: their following turn is free.
        doctor_round(&mut g, &[true, false]);
        assert!(can_attack(&mut g));
    }
}

// ---- Sokrates, Athenian Teacher ----

#[test]
fn sokrates_has_hexproof_while_untapped() {
    let mut g = table(2);
    let s = put(&mut g, 0, "Sokrates, Athenian Teacher");
    assert!(g.keywords(s).has(Keywords::HEXPROOF));
    g.objects[s.0 as usize].tapped = true;
    assert!(!g.keywords(s).has(Keywords::HEXPROOF));
}

#[test]
fn sokratic_dialogue_turns_combat_damage_to_a_player_into_cards() {
    for seats in [2, 4] {
        let mut g = table(seats);
        g.multi_combat = seats > 2;
        for c in g.battlefield.clone() {
            if g.types_of(c).creature {
                g.objects[c.0 as usize].tapped = true;
            }
        }
        let s = put(&mut g, 0, "Sokrates, Athenian Teacher");
        g.objects[s.0 as usize].since_turn = 0;
        let tribe = put(&mut g, 0, "Llanowar Tribe"); // 3/3: one card each
        activate(&mut g, s, 0, &[obj(tribe)]);
        let target = if seats > 2 { 2 } else { 1 };
        let (life, mine, theirs) = (
            g.players[target].life,
            g.players[0].hand.len(),
            g.players[target].hand.len(),
        );
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
        let attack = if g.multi_combat {
            Action::AttackPlayer(tribe, target)
        } else {
            Action::Attack(tribe)
        };
        act(&mut g, attack);
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(g.players[target].life, life, "prevented");
        assert_eq!(
            (g.players[0].hand.len(), g.players[target].hand.len()),
            (mine + 1, theirs + 1)
        );
    }
}

// ---- Khârn the Betrayer ----

fn tap_creatures(g: &mut Game) {
    for c in g.battlefield.clone() {
        if g.types_of(c).creature {
            g.objects[c.0 as usize].tapped = true;
        }
    }
}

#[test]
fn kharn_two_seats_damage_hands_it_over_and_you_draw_two() {
    let mut g = table(2);
    let k = put(&mut g, 0, "Khârn the Betrayer");
    let hand0 = g.players[0].hand.len();
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast(&mut g, b, &[obj(k)]);
    assert_eq!(g.obj(k).zone, Zone::Battlefield, "prevented");
    assert_eq!(controller(&g, k), 1);
    assert_eq!(g.players[0].hand.len(), hand0 + 2, "Bolt cast, two drawn");
}

#[test]
fn kharn_four_seats_an_opponent_of_your_choice_gains_control() {
    let mut g = table(4);
    let k = put(&mut g, 0, "Khârn the Betrayer");
    let hand0 = g.players[0].hand.len();
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(obj(k)));
    let mut asked = false;
    settle(&mut g, &mut |g| match g.decision {
        Some(Decision::ChooseOpponent { .. }) if g.pending == Pending::Decide(0) => {
            asked = true;
            Action::ChoosePlayer(2)
        }
        _ => first(g),
    });
    assert!(asked, "you choose the opponent");
    assert_eq!(controller(&g, k), 2);
    assert_eq!(g.players[0].hand.len(), hand0 + 2);
    assert_eq!(
        g.players[2].hand.len(),
        7,
        "only the player who lost control draws"
    );
}

#[test]
fn kharn_attacks_or_blocks_each_combat_if_able() {
    // Attacks: its controller can't finish declaring without it.
    let mut g = table(2);
    tap_creatures(&mut g);
    let k = put(&mut g, 0, "Khârn the Betrayer");
    g.objects[k.0 as usize].since_turn = 0;
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    assert!(!g.legal_actions().contains(&Action::FinishAttacks));
    // Blocks: the defending player must block with it if able.
    let mut g = table(2);
    tap_creatures(&mut g);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let k = put(&mut g, 1, "Khârn the Betrayer");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.pending == Pending::DeclareBlockers(1));
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::FinishBlocks), "{legal:?}");
    assert!(legal.iter().any(|a| matches!(a, Action::Block { .. })));
    let _ = k;
}

// ---- Cultural Exchange ----

/// Casts Cultural Exchange for seat 0 targeting `a` then `b`, picking `from_a` (then `No` if
/// that's short of the limit) and `from_b`.
fn exchange(g: &mut Game, a: usize, b: usize, from_a: &[ObjId], from_b: &[ObjId]) -> Vec<Vec<Action>> {
    let c = hand(g, 0, "Cultural Exchange");
    act(g, Action::Cast(c));
    act(g, Action::Target(Target::Player(a)));
    assert!(
        !g.legal_actions().contains(&Action::Target(Target::Player(a))),
        "another target player"
    );
    act(g, Action::Target(Target::Player(b)));
    let (mut ia, mut ib) = (from_a.iter(), from_b.iter());
    let mut seen = Vec::new();
    settle(g, &mut |g| match &g.decision {
        Some(Decision::ExchangeCreaturesPick { second, .. }) => {
            seen.push(g.legal_actions());
            let next = if *second { ib.next() } else { ia.next() };
            next.map_or(Action::No, |&x| Action::Pick(x))
        }
        _ => first(g),
    });
    seen
}

#[test]
fn cultural_exchange_two_seats_swaps_the_same_number() {
    let mut g = table(2);
    tap_creatures(&mut g);
    let mine = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Llanowar Tribe")];
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let n_theirs = g.creatures(1).count();
    let asked = exchange(&mut g, 0, 1, &[mine[1]], &[theirs]);
    // First side: any of yours, or stop; second side: theirs only, no stopping.
    assert!(asked[0].contains(&Action::No) && asked[0].contains(&Action::Pick(mine[0])));
    let last = asked.last().unwrap();
    assert!(!last.contains(&Action::No) && last.contains(&Action::Pick(theirs)));
    if n_theirs == 1 {
        assert_eq!(asked.len(), 2, "one of theirs: the first side stops by itself");
    }
    assert_eq!((controller(&g, mine[1]), controller(&g, theirs)), (1, 0));
    assert_eq!(controller(&g, mine[0]), 0);
}

#[test]
fn cultural_exchange_choosing_none_exchanges_nothing() {
    let mut g = table(2);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    exchange(&mut g, 0, 1, &[], &[]);
    assert_eq!((controller(&g, mine), controller(&g, theirs)), (0, 1));
}

#[test]
fn cultural_exchange_four_seats_between_two_other_players() {
    let mut g = table(4);
    let one = put(&mut g, 1, "Grizzly Bears");
    let three = [put(&mut g, 3, "Grizzly Bears"), put(&mut g, 3, "Llanowar Tribe")];
    exchange(&mut g, 3, 1, &three, &[one]);
    // Seat 1 has one creature (plus whatever it started with): the second side takes as many.
    let ones = g.creatures(1).filter(|&c| g.obj(c).owner == 3).count();
    let threes = g.creatures(3).filter(|&c| g.obj(c).owner == 1).count();
    assert_eq!(ones, threes);
    assert_eq!(controller(&g, one), 3);
    assert_eq!(controller(&g, three[0]), 1);
}

/// CR 614.12: "As Pramikon enters, choose left or right" however it enters (here, Reanimate).
#[test]
fn pramikon_put_onto_the_battlefield_still_chooses_a_direction() {
    for seats in [2, 4] {
        let mut g = table(seats);
        g.multi_combat = seats > 2;
        let pk = g.add_card(0, cid("Pramikon, Sky Rampart"), Zone::Graveyard);
        let r = hand(&mut g, 0, "Reanimate");
        act(&mut g, Action::Cast(r));
        act(&mut g, Action::Target(obj(pk)));
        let mut asked = 0;
        settle(&mut g, &mut |g| match g.decision {
            Some(Decision::ChooseEnterMode { card }) if card == pk => {
                asked += 1;
                Action::Mode(1)
            }
            _ => first(g),
        });
        assert_eq!(asked, 1, "asked once, by its controller");
        assert_eq!(g.obj(pk).chosen_mode, Some(1));
        assert_eq!(
            g.pending,
            Pending::Priority(0),
            "priority back to the active player"
        );
        if seats > 2 {
            let bears = put(&mut g, 0, "Grizzly Bears");
            advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
            let legal = g.legal_actions();
            assert!(
                legal.contains(&Action::AttackPlayer(bears, 3))
                    && !legal.contains(&Action::AttackPlayer(bears, 1))
            );
        }
    }
}

// ---- the exchange-of-control trio (Adam's Chaos) ----

fn yes_else_first(g: &Game) -> Action {
    let legal = g.legal_actions();
    if legal.contains(&Action::Yes) {
        Action::Yes
    } else {
        legal[0]
    }
}

fn target_options(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

/// The entering permanent's controller chooses (here the opponent), among permanents other
/// players control that share a card type with it; the two are exchanged.
#[test]
fn confusion_in_the_ranks_lets_the_entering_permanents_controller_choose() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let conf = put(&mut g, 0, "Confusion in the Ranks");
        let my_bears = put(&mut g, 0, "Grizzly Bears");
        let my_ring = put(&mut g, 0, "Sol Ring");
        let q = seats - 1;
        let theirs = g.add_card(q, cid("Serra Angel"), Zone::Hand);
        g.move_card(theirs, Zone::Battlefield);
        act(&mut g, Action::PassPriority);
        assert_eq!(
            g.pending,
            Pending::ChooseTarget(q),
            "{seats} seats: the entering creature's controller"
        );
        let opts = target_options(&g);
        assert!(opts.contains(&my_bears), "a creature another player controls");
        assert!(!opts.contains(&my_ring) && !opts.contains(&conf) && !opts.contains(&theirs));
        act(&mut g, Action::Target(Target::Object(my_bears)));
        settle(&mut g, &mut first);
        assert_eq!(
            (controller(&g, my_bears), controller(&g, theirs)),
            (q, 0),
            "{seats} seats"
        );
        assert_eq!(controller(&g, conf), 0, "the enchantment stays");
    }
}

/// A permanent entering with nothing to share a type with: no target, the trigger is removed
/// (CR 603.3d). An artifact entering under its controller: they pick an artifact of another's.
#[test]
fn confusion_in_the_ranks_without_a_match_does_nothing() {
    let mut g = table(2);
    put(&mut g, 0, "Confusion in the Ranks");
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Hand);
    g.move_card(ring, Zone::Battlefield);
    act(&mut g, Action::PassPriority);
    assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
    let signet = put(&mut g, 1, "Arcane Signet");
    let bauble = g.add_card(0, cid("Wayfarer's Bauble"), Zone::Hand);
    g.move_card(bauble, Zone::Battlefield);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::ChooseTarget(0));
    assert_eq!(target_options(&g), vec![signet]);
    act(&mut g, Action::Target(Target::Object(signet)));
    settle(&mut g, &mut first);
    assert_eq!((controller(&g, signet), controller(&g, bauble)), (0, 1));
}

/// Conjured Currency trades itself for a permanent you neither own nor control; on its new
/// controller's upkeep the permanent it went for (owned by them) isn't a legal target.
#[test]
fn conjured_currency_trades_itself_away() {
    let mut g = table(2);
    let cc = put(&mut g, 0, "Conjured Currency");
    let bears = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
    assert!(target_options(&g).contains(&bears));
    assert!(!target_options(&g).contains(&cc));
    act(&mut g, Action::Target(Target::Object(bears)));
    settle(&mut g, &mut yes_else_first);
    assert_eq!((controller(&g, cc), controller(&g, bears)), (1, 0));
    // Player 1's upkeep: they own the Bears, so they can't target them.
    advance(&mut g, |g| {
        g.pending == Pending::ChooseTarget(1) || (g.active == 1 && g.step == Step::Main1)
    });
    if g.pending == Pending::ChooseTarget(1) {
        assert!(!target_options(&g).contains(&bears));
    }
}

/// Puca's Mischief: your nonland permanent for an opponent's with equal or lesser mana value.
#[test]
fn pucas_mischief_exchanges_for_equal_or_lesser_mana_value() {
    let mut g = table(2);
    put(&mut g, 0, "Puca's Mischief");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let angel = put(&mut g, 1, "Serra Angel");
    advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
    assert!(target_options(&g).contains(&bears));
    act(&mut g, Action::Target(Target::Object(bears)));
    let opts = target_options(&g);
    assert!(
        opts.contains(&ring) && !opts.contains(&angel),
        "mana value 1, not 5"
    );
    act(&mut g, Action::Target(Target::Object(ring)));
    settle(&mut g, &mut yes_else_first);
    assert_eq!((controller(&g, bears), controller(&g, ring)), (1, 0));
}

/// Path of the Animist: up to two basics onto the battlefield tapped (its Planechase vote does
/// nothing outside Planechase).
#[test]
fn path_of_the_animist_fetches_two_tapped_basics() {
    let mut g = table(2);
    let before: Vec<ObjId> = g.permanents(0).collect();
    let p = hand(&mut g, 0, "Path of the Animist");
    cast(&mut g, p, &[]);
    let new: Vec<ObjId> = g.permanents(0).filter(|x| !before.contains(x)).collect();
    assert_eq!(new.len(), 2, "two basics");
    assert!(new.iter().all(|&x| g.obj(x).tapped && g.types_of(x).land));
}
