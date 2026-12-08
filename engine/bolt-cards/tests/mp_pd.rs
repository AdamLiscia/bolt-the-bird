//! Lane PD (multiplayer phase 2): lane PD's cards at a 4-seat Commander table on the CMD pool. Each
//! test asserts who is hit, who chooses and who is asked with three opponents. Seat 0 is the active
//! player unless a test says otherwise; seats 1, 2 and 3 follow in turn order.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, ObjId, Pending, PlayerPurpose, Step, Target, Zone,
};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A 4-seat Commander game on the CMD pool (99 Plains each) at seat 0's first main phase on turn 3:
/// every seat has 5 of each basic land; nothing is auto-passed. `multi_combat`: per-attacker
/// combat (phase 1c).
fn game4(multi_combat: bool) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![&plains; 4];
    let cmds = [
        cid("Bello, Bard of the Brambles"),
        cid("Ms. Bumbleflower"),
        cid("Glarb, Calamity's Augur"),
        cid("Kaalia of the Vast"),
    ];
    let cm: Vec<&[usize]> = cmds.iter().map(std::slice::from_ref).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; bolt_core::game::MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cm, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = multi_combat;
    for p in 0..4 {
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
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[c.0 as usize].since_turn = 0; // no summoning sickness
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn grave(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..4).map(|p| g.players[p].life).collect()
}

/// Every creature on the battlefield tapped (so only the ones a test puts later can attack or
/// block).
fn tap_all_creatures(g: &mut Game) {
    for c in g.battlefield.clone() {
        if g.types_of(c).creature {
            g.objects[c.0 as usize].tapped = true;
        }
    }
}

/// Plays on until the stack is empty and nothing is being asked: priority is passed; every target
/// or decision is answered by `f` (which panics on anything it doesn't expect).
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

fn no_questions(g: &Game) -> Action {
    panic!(
        "unexpected question: {:?} {:?} {:?}",
        g.pending,
        g.decision,
        g.legal_actions()
    )
}

/// Passes priority until the active player declares attackers (combat-lite: answering the attack
/// target choice with `lite_target`).
fn to_attacks(g: &mut Game, lite_target: usize) {
    for _ in 0..50 {
        match (&g.pending, &g.decision) {
            (Pending::DeclareAttackers(_), _) => return,
            (
                Pending::Decide(_),
                Some(Decision::ChooseOpponent {
                    purpose: PlayerPurpose::AttackTarget,
                }),
            ) => {
                act(g, Action::ChoosePlayer(lite_target));
            }
            (Pending::Priority(_), _) => {
                act(g, Action::PassPriority);
            }
            _ => panic!("before attacks: {:?} {:?}", g.pending, g.decision),
        }
    }
    panic!("no attack step");
}

/// Declares `attacks` (multi_combat: `AttackPlayer`; combat-lite: `Attack`, at the chosen target),
/// then plays to the end of combat with no blocks, answering triggers' questions with `f`.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], f: &mut dyn FnMut(&Game) -> Action) {
    to_attacks(g, attacks.first().map_or(1, |a| a.1));
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    for _ in 0..500 {
        if g.step == Step::Main2 {
            return;
        }
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::ChooseTarget(_) | Pending::Decide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    panic!("combat didn't end");
}

// ---- "that player" / "defending player" (Who::OpponentThatPlayer) ----

#[test]
fn massacre_wurm_drains_only_the_controller_of_the_creature_that_died() {
    let mut g = game4(false);
    // Seat 2's 1/1 dies to the wurm's own trigger (cast from hand, -2/-2).
    put(&mut g, 2, "Savannah Lions");
    let w = hand(&mut g, 0, "Massacre Wurm");
    let before = life(&g);
    act(&mut g, Action::Cast(w));
    settle(&mut g, &mut no_questions);
    let after = life(&g);
    assert_eq!(before[2] - after[2], 2, "seat 2 lost 2: {before:?} -> {after:?}");
    assert_eq!(after[1], before[1]);
    assert_eq!(after[3], before[3]);
}

/// `game4` with `active` the active player (its first main phase on turn 3).
fn game4_turn(multi_combat: bool, active: usize) -> Game {
    let mut g = game4(multi_combat);
    if active != 0 {
        g.start_turn(4, active);
        while g.step != Step::Main1 {
            act(&mut g, Action::PassPriority);
        }
    }
    g
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

/// Answers sacrifice questions with the first option and records who was asked.
fn record_asked(who: &mut Vec<usize>) -> impl FnMut(&Game) -> Action + '_ {
    move |g: &Game| {
        if let Pending::Decide(p) | Pending::ChooseTarget(p) = g.pending {
            who.push(p);
        }
        first(g)
    }
}

fn graveyard_len(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

fn permanents_of(g: &Game, p: usize) -> usize {
    g.permanents(p).count()
}

#[test]
fn annihilator_hits_only_the_defending_player() {
    // Kozilek, Butcher of Truth (annihilator 4), per-attacker combat: it attacks seat 2.
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let k = put(&mut g, 0, "Kozilek, Butcher of Truth");
    let before: Vec<usize> = (0..4).map(|p| permanents_of(&g, p)).collect();
    let mut asked = Vec::new();
    attack(&mut g, &[(k, 2)], &mut record_asked(&mut asked));
    assert!(asked.iter().all(|&p| p == 2), "only seat 2 sacrifices: {asked:?}");
    assert_eq!(permanents_of(&g, 2), before[2] - 4);
    assert_eq!(permanents_of(&g, 1), before[1]);
    assert_eq!(permanents_of(&g, 3), before[3]);
}

#[test]
fn annihilator_hits_the_combat_lite_defender_and_from_an_aura() {
    // Ulamog, the Infinite Gyre (annihilator 4), combat-lite: the chosen opponent, seat 3.
    let mut g = game4(false);
    tap_all_creatures(&mut g);
    let u = put(&mut g, 0, "Ulamog, the Infinite Gyre");
    let before: Vec<usize> = (0..4).map(|p| permanents_of(&g, p)).collect();
    let mut asked = Vec::new();
    attack(&mut g, &[(u, 3)], &mut record_asked(&mut asked));
    assert!(asked.iter().all(|&p| p == 3), "only seat 3 sacrifices: {asked:?}");
    assert_eq!(permanents_of(&g, 3), before[3] - 4);
    assert_eq!(permanents_of(&g, 1), before[1]);

    // Eldrazi Conscription (annihilator 2 granted by an Aura), per-attacker combat, at seat 1.
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let c = put(&mut g, 0, "Grizzly Bears");
    let aura = put(&mut g, 0, "Eldrazi Conscription");
    let zcc = g.obj(c).zcc;
    g.objects[aura.0 as usize].attached_to = Some((c, zcc));
    let before: Vec<usize> = (0..4).map(|p| permanents_of(&g, p)).collect();
    let mut asked = Vec::new();
    attack(&mut g, &[(c, 1)], &mut record_asked(&mut asked));
    assert!(asked.iter().all(|&p| p == 1), "only seat 1 sacrifices: {asked:?}");
    assert_eq!(permanents_of(&g, 1), before[1] - 2);
    assert_eq!(permanents_of(&g, 2), before[2]);
}

#[test]
fn defending_player_triggers_terisian_mindbreaker_and_silumgar() {
    // Terisian Mindbreaker attacks seat 3: seat 3 mills half their library, rounded up.
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let m = put(&mut g, 0, "Terisian Mindbreaker");
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    attack(&mut g, &[(m, 3)], &mut no_questions);
    assert_eq!(g.players[3].library.len(), libs[3] - libs[3].div_ceil(2));
    assert_eq!(g.players[1].library.len(), libs[1]);
    assert_eq!(g.players[2].library.len(), libs[2]);

    // Silumgar (a Dragon) attacks seat 2: only seat 2's creatures get -1/-1.
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let s = put(&mut g, 0, "Silumgar, the Drifting Death");
    let lions: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Savannah Lions")).collect();
    for &l in &lions {
        g.objects[l.0 as usize].tapped = true; // no blocks
    }
    attack(&mut g, &[(s, 2)], &mut no_questions);
    assert_eq!(g.obj(lions[1]).zone, Zone::Graveyard, "seat 2's 2/1 died");
    assert_eq!(g.obj(lions[0]).zone, Zone::Battlefield);
    assert_eq!(g.obj(lions[2]).zone, Zone::Battlefield);
}

#[test]
fn neheb_afflict_makes_the_blocking_defender_lose_life() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let n = put(&mut g, 0, "Neheb, the Eternal");
    let blocker = put(&mut g, 2, "Grizzly Bears");
    let before = life(&g);
    to_attacks(&mut g, 2);
    act(&mut g, Action::AttackPlayer(n, 2));
    act(&mut g, Action::FinishAttacks);
    for _ in 0..200 {
        if g.step == Step::Main2 {
            break;
        }
        let a = match g.pending {
            Pending::DeclareBlockers(2) if g.combat.as_ref().is_some_and(|c| c.blocks.is_empty()) => {
                Action::Block { attacker: n, blocker }
            }
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Decide(_) | Pending::ChooseTarget(_) => first(&g),
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    let after = life(&g);
    assert_eq!(before[2] - after[2], 3, "afflict 3 to seat 2");
    assert_eq!(after[1], before[1]);
    assert_eq!(after[3], before[3]);
}

#[test]
fn shadow_in_the_warp_burns_only_the_caster() {
    let mut g = game4(false);
    put(&mut g, 0, "Shadow in the Warp");
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(2));
    let before = life(&g);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g, &mut no_questions);
    let after = life(&g);
    assert_eq!(before[2] - after[2], 2, "Shadow in the Warp hits seat 2");
    assert_eq!(before[1] - after[1], 3, "the Bolt");
    assert_eq!(after[3], before[3]);
}

#[test]
fn cavern_hoard_dragon_counts_the_damaged_players_artifacts() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let d = put(&mut g, 0, "Cavern-Hoard Dragon");
    for _ in 0..2 {
        put(&mut g, 1, "Mind Stone");
    }
    for _ in 0..3 {
        put(&mut g, 2, "Mind Stone");
    }
    attack(&mut g, &[(d, 1)], &mut no_questions);
    let treasures = g
        .permanents(0)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == "Treasure")
        .count();
    assert_eq!(treasures, 2, "one Treasure for each of seat 1's two artifacts");
}

#[test]
fn natures_will_taps_only_the_damaged_players_lands() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    put(&mut g, 0, "Nature's Will");
    let c = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(c, 3)], &mut no_questions);
    let tapped = |g: &Game, p: usize| {
        g.permanents(p)
            .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
            .count()
    };
    assert_eq!(tapped(&g, 3), 25, "all of seat 3's lands");
    assert_eq!(tapped(&g, 1), 0);
    assert_eq!(tapped(&g, 2), 0);
}

#[test]
fn carpet_of_flowers_counts_the_chosen_opponents_islands() {
    let mut g = game4(false);
    put(&mut g, 0, "Carpet of Flowers");
    for _ in 0..3 {
        put(&mut g, 3, "Island");
    }
    // Its main-phase trigger (this turn's first main phase or the postcombat one).
    let mut chose = false;
    let mut n_offered = 0;
    while n_offered == 0 && g.step != Step::End {
        let a = match (&g.pending, &g.decision) {
            (
                _,
                Some(Decision::ChooseOpponent {
                    purpose: PlayerPurpose::Opponent,
                }),
            ) => {
                chose = true;
                Action::ChoosePlayer(3)
            }
            (_, Some(Decision::ChooseOpponent { .. })) => Action::ChoosePlayer(1),
            (_, Some(Decision::ManaOfOneColor { n, .. })) => {
                n_offered = *n;
                first(&g)
            }
            (Pending::Decide(_), _) => Action::Yes,
            (Pending::DeclareAttackers(_), _) => Action::FinishAttacks,
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert!(chose, "the opponent is chosen");
    assert_eq!(n_offered, 8, "seat 3's eight Islands");
}

#[test]
fn chandras_incinerator_targets_only_that_players_permanents() {
    let mut g = game4(false);
    put(&mut g, 0, "Chandra's Incinerator");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(2)));
    let mut offered = Vec::new();
    settle(&mut g, &mut |g: &Game| {
        offered = g.legal_actions();
        Action::Target(obj(theirs))
    });
    assert!(offered.contains(&Action::Target(obj(theirs))));
    assert!(
        !offered.contains(&Action::Target(obj(other))),
        "seat 1's creature: {offered:?}"
    );
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

#[test]
fn tyrants_familiar_targets_only_the_defending_players_creatures() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let cmd = put(&mut g, 0, "Bello, Bard of the Brambles");
    g.commanders[0] = Some(cmd);
    g.objects[cmd.0 as usize].tapped = true;
    let f = put(&mut g, 0, "Tyrant's Familiar");
    let theirs = put(&mut g, 3, "Grizzly Bears");
    let other = put(&mut g, 1, "Grizzly Bears");
    g.objects[theirs.0 as usize].tapped = true;
    g.objects[other.0 as usize].tapped = true;
    let mut offered = Vec::new();
    attack(&mut g, &[(f, 3)], &mut |g: &Game| {
        offered = g.legal_actions();
        Action::Target(obj(theirs))
    });
    assert!(offered.contains(&Action::Target(obj(theirs))));
    assert!(!offered.contains(&Action::Target(obj(other))), "{offered:?}");
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

#[test]
fn o_kagachi_needs_that_player_to_have_attacked_you() {
    // Seat 2 attacked seat 0 on its last turn (turn 2); seat 1 attacked seat 3 on turn 1.
    let setup = |g: &mut Game| {
        g.lpu.turn_began[2] = 2;
        g.lpu.attacked_player_turn[2] = 2;
        g.lpu.attacked_whom.push((2, 0, 2));
        g.lpu.turn_began[1] = 1;
        g.lpu.attacked_player_turn[1] = 1;
        g.lpu.attacked_whom.push((1, 3, 1));
    };
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    setup(&mut g);
    let o = put(&mut g, 0, "O-Kagachi, Vengeful Kami");
    let theirs = put(&mut g, 2, "Mind Stone");
    let other = put(&mut g, 1, "Mind Stone");
    let mut offered = Vec::new();
    attack(&mut g, &[(o, 2)], &mut |g: &Game| {
        offered = g.legal_actions();
        Action::Target(obj(theirs))
    });
    assert!(offered.contains(&Action::Target(obj(theirs))));
    assert!(!offered.contains(&Action::Target(obj(other))), "{offered:?}");
    assert_eq!(g.obj(theirs).zone, Zone::Exile);

    // Seat 1 attacked someone else: no trigger.
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    setup(&mut g);
    let o = put(&mut g, 0, "O-Kagachi, Vengeful Kami");
    attack(&mut g, &[(o, 1)], &mut no_questions);
}

#[test]
fn scalelord_reckoner_destroys_a_permanent_of_the_player_who_targeted() {
    let mut g = game4(false);
    let s = put(&mut g, 0, "Scalelord Reckoner");
    let theirs = put(&mut g, 2, "Mind Stone");
    let other = put(&mut g, 1, "Mind Stone");
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(s)));
    let mut offered = Vec::new();
    settle(&mut g, &mut |g: &Game| {
        offered = g.legal_actions();
        Action::Target(obj(theirs))
    });
    assert!(offered.contains(&Action::Target(obj(theirs))));
    assert!(!offered.contains(&Action::Target(obj(other))), "{offered:?}");
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

#[test]
fn hydra_omnivore_hits_each_other_opponent() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let h = put(&mut g, 0, "Hydra Omnivore");
    let p = g.power(h);
    let before = life(&g);
    attack(&mut g, &[(h, 1)], &mut no_questions);
    let after = life(&g);
    for q in 1..4 {
        assert_eq!(before[q] - after[q], p, "seat {q} took {p}");
    }
    assert_eq!(after[0], before[0]);
}

#[test]
fn jolene_gives_a_treasure_to_another_player_attacking_your_opponent() {
    let treasures = |g: &Game, p: usize| {
        g.permanents(p)
            .filter(|&x| g.is_token(x) && g.def_of(x).name == "Treasure")
            .count()
    };
    // Seat 1's turn; seat 0 controls Jolene. Seat 1 attacks seat 2: seat 1 creates one Treasure.
    let mut g = game4_turn(true, 1);
    tap_all_creatures(&mut g);
    put(&mut g, 0, "Jolene, the Plunder Queen");
    g.objects[g.battlefield.last().unwrap().0 as usize].tapped = true;
    let c = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[(c, 2)], &mut no_questions);
    assert_eq!(treasures(&g, 1), 1, "the attacking player's Treasure");
    assert_eq!(treasures(&g, 0), 0);

    // Seat 1 attacks only Jolene's controller: no trigger.
    let mut g = game4_turn(true, 1);
    tap_all_creatures(&mut g);
    put(&mut g, 0, "Jolene, the Plunder Queen");
    g.objects[g.battlefield.last().unwrap().0 as usize].tapped = true;
    let c = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[(c, 0)], &mut no_questions);
    assert_eq!(treasures(&g, 1), 0);

    // Seat 0 (Jolene's controller) attacks: one Treasure plus Jolene's extra one, once.
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    put(&mut g, 0, "Jolene, the Plunder Queen");
    g.objects[g.battlefield.last().unwrap().0 as usize].tapped = true;
    let c = put(&mut g, 0, "Grizzly Bears");
    let d = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(c, 2), (d, 3)], &mut no_questions);
    assert_eq!(treasures(&g, 0), 2);
}

#[test]
fn akiri_draws_once_for_each_player_attacked_with_equipment() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    put(&mut g, 0, "Akiri, Fearless Voyager");
    g.objects[g.battlefield.last().unwrap().0 as usize].tapped = true;
    let mut attackers = Vec::new();
    for _ in 0..3 {
        let c = put(&mut g, 0, "Grizzly Bears");
        let e = put(&mut g, 0, "Lavaspur Boots");
        let zcc = g.obj(c).zcc;
        g.objects[e.0 as usize].attached_to = Some((c, zcc));
        attackers.push(c);
    }
    let hand_before = g.players[0].hand.len();
    // Two at seat 1, one at seat 3: two players attacked.
    attack(
        &mut g,
        &[(attackers[0], 1), (attackers[1], 1), (attackers[2], 3)],
        &mut no_questions,
    );
    assert_eq!(g.players[0].hand.len(), hand_before + 2);
}

#[test]
fn port_razer_may_attack_a_player_it_has_not_attacked_this_turn() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let r = put(&mut g, 0, "Port Razer");
    to_attacks(&mut g, 1);
    act(&mut g, Action::AttackPlayer(r, 1));
    act(&mut g, Action::FinishAttacks);
    // Its damage trigger: untap, and an additional combat phase.
    let mut combats = 0;
    while combats < 1 || !matches!(g.pending, Pending::DeclareAttackers(_)) {
        assert!(g.step != Step::End, "no additional combat");
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Decide(_) | Pending::ChooseTarget(_) => first(&g),
            _ => Action::PassPriority,
        };
        if g.step == Step::CombatDamage {
            combats = 1;
        }
        act(&mut g, a);
    }
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::AttackPlayer(r, 1)),
        "already attacked seat 1"
    );
    assert!(legal.contains(&Action::AttackPlayer(r, 2)));
    assert!(legal.contains(&Action::AttackPlayer(r, 3)));
}

#[test]
fn rakdos_patron_of_chaos_draws_two_at_four_seats() {
    let mut g = game4(false);
    put(&mut g, 0, "Rakdos, Patron of Chaos");
    let hand_before = g.players[0].hand.len();
    while g.step != Step::End {
        match g.pending {
            Pending::DeclareAttackers(_) => act(&mut g, Action::FinishAttacks),
            Pending::Decide(_) => act(&mut g, Action::ChoosePlayer(1)),
            _ => act(&mut g, Action::PassPriority),
        };
    }
    // Target opponent seat 2: only lands, so it can't sacrifice two nonland permanents.
    settle(&mut g, &mut |_| Action::Target(Target::Player(2)));
    assert_eq!(g.players[0].hand.len(), hand_before + 2);
}

#[test]
fn wand_of_wonder_lets_you_pick_up_to_x_of_every_opponents_hits() {
    let mut g = game4(false);
    let w = put(&mut g, 0, "Wand of Wonder");
    let hits: Vec<ObjId> = (1..4)
        .map(|p| g.add_card(p, cid("Lightning Bolt"), Zone::Library))
        .collect();
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g, &mut no_questions);
    for &c in &hits {
        assert_eq!(g.obj(c).zone, Zone::Exile);
        assert!(g.free_casts.contains(&c), "every opponent's hit can be cast");
    }
    assert!(
        (1..=3).contains(&g.free_casts_max),
        "up to X: {}",
        g.free_casts_max
    );
}

#[test]
fn sewer_nemesis_chooses_which_opponent() {
    let mut g = game4(false);
    for _ in 0..5 {
        grave(&mut g, 2, "Plains");
    }
    let s = hand(&mut g, 0, "Sewer Nemesis");
    act(&mut g, Action::Cast(s));
    let mut asked = false;
    settle(&mut g, &mut |g: &Game| match &g.decision {
        Some(Decision::ChooseEnterMode { .. }) => Action::Mode(0),
        Some(Decision::ChooseOpponent { .. }) => {
            asked = true;
            Action::ChoosePlayer(2)
        }
        _ => panic!("{:?}", g.decision),
    });
    assert!(asked);
    assert_eq!(g.power(s), 5, "seat 2's graveyard");
    // Seat 1 casts a spell: nothing; seat 2 casts one: seat 2 mills a card.
    act(&mut g, Action::PassPriority);
    let b1 = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(b1));
    act(&mut g, Action::Target(Target::Player(3)));
    settle(&mut g, &mut no_questions);
    assert_eq!(graveyard_len(&g, 1), 1, "just the Bolt");
    assert_eq!(g.pending, Pending::Priority(0));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    let b2 = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Cast(b2));
    act(&mut g, Action::Target(Target::Player(3)));
    settle(&mut g, &mut no_questions);
    assert_eq!(graveyard_len(&g, 2), 7, "5 + the Bolt + one milled");
}

#[test]
fn kaalia_puts_its_angel_attacking_the_same_opponent() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let k = put(&mut g, 0, "Kaalia of the Vast");
    let angel = hand(&mut g, 0, "Serra Angel");
    to_attacks(&mut g, 3);
    act(&mut g, Action::AttackPlayer(k, 3));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g, &mut |g: &Game| match &g.decision {
        Some(Decision::CreatureFromHandAttacking { .. }) => Action::Pick(angel),
        _ => first(g),
    });
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
    assert_eq!(g.defending_player(angel), 3);
}

#[test]
fn olivia_asks_which_opponent_the_returned_creature_attacks() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let o = put(&mut g, 0, "Olivia, Crimson Bride");
    let c = grave(&mut g, 0, "Serra Angel");
    to_attacks(&mut g, 1);
    act(&mut g, Action::AttackPlayer(o, 1));
    act(&mut g, Action::FinishAttacks);
    let mut asked = false;
    settle(&mut g, &mut |g: &Game| match (&g.pending, &g.decision) {
        (Pending::ChooseTarget(_), _) => Action::Target(obj(c)),
        (_, Some(Decision::ChooseOpponent { .. })) => {
            asked = true;
            Action::ChoosePlayer(2)
        }
        _ => first(g),
    });
    assert!(asked);
    assert_eq!(g.defending_player(c), 2);
}

#[test]
fn screeching_scorchbeast_gives_every_player_rad_counters() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let s = put(&mut g, 0, "Screeching Scorchbeast");
    to_attacks(&mut g, 1);
    act(&mut g, Action::AttackPlayer(s, 1));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g, &mut first);
    for q in 0..4 {
        assert_eq!(g.t8.rad[q].0, 2, "seat {q}");
    }
}

#[test]
fn valley_rotcaller_gains_x_not_x_per_opponent() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let v = put(&mut g, 0, "Valley Rotcaller");
    for _ in 0..2 {
        let x = put(&mut g, 0, "Mirkwood Bats");
        g.objects[x.0 as usize].tapped = true;
    }
    let before = life(&g);
    to_attacks(&mut g, 1);
    act(&mut g, Action::AttackPlayer(v, 1));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g, &mut first);
    let after = life(&g);
    let x = before[1] - after[1];
    for q in 2..4 {
        assert_eq!(before[q] - after[q], x);
    }
    assert_eq!(after[0] - before[0], x, "you gain X");
}

// ---- correct at N seats (phase 1b's generic changes): one test or table row each ----

/// Casts `card` from seat `p`'s hand with `targets`, then settles answering with `f`.
fn cast_with(
    g: &mut Game,
    p: usize,
    card: &str,
    targets: &[Target],
    f: &mut dyn FnMut(&Game) -> Action,
) -> ObjId {
    let c = hand(g, p, card);
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g, f);
    c
}

fn deltas(before: &[i32], after: &[i32]) -> Vec<i32> {
    before.iter().zip(after).map(|(b, a)| b - a).collect()
}

#[test]
fn each_opponent_drains_and_pings_hit_all_three_opponents() {
    // (permanent on the battlefield, card seat 0 then casts)
    let table: &[(&str, &str)] = &[
        ("Purphoros, God of the Forge", "Grizzly Bears"),
        ("Impact Tremors", "Grizzly Bears"),
        ("Reckless Fireweaver", "Mind Stone"),
        ("Weftstalker Ardent", "Mind Stone"),
        ("Bontu's Monument", "Grizzly Bears"),
        ("Ayara, First of Locthwain", "Mirkwood Bats"),
        ("Kambal, Profiteering Mayor", "Circle of Power"),
        ("The Destined Black Mage", "Mind Stone"),
    ];
    for &(perm, spell) in table {
        let mut g = game4(false);
        put(&mut g, 0, perm);
        let before = life(&g);
        let c = hand(&mut g, 0, spell);
        act(&mut g, Action::Cast(c));
        settle(&mut g, &mut first);
        let d = deltas(&before, &life(&g));
        assert!(d[1] > 0 && d[1] == d[2] && d[2] == d[3], "{perm}: {d:?}");
    }
}

#[test]
fn black_mages_rod_and_wizard_tokens_ping_each_opponent() {
    // Black Mage's Rod (job select: a Hero equipped), Circle of Power and Transpose's Wizard tokens:
    // each noncreature spell then deals 1 to each opponent per source.
    for setup in ["Black Mage's Rod", "Circle of Power", "Transpose"] {
        let mut g = game4(false);
        cast_with(&mut g, 0, setup, &[], &mut first);
        let before = life(&g);
        cast_with(&mut g, 0, "Mind Stone", &[], &mut first);
        let d = deltas(&before, &life(&g));
        assert!(d[1] > 0 && d[1] == d[2] && d[2] == d[3], "{setup}: {d:?}");
    }
}

#[test]
fn gray_merchant_drains_each_opponent_and_gains_the_total() {
    let mut g = game4(false);
    let before = life(&g);
    cast_with(&mut g, 0, "Gray Merchant of Asphodel", &[], &mut no_questions);
    let d = deltas(&before, &life(&g));
    assert_eq!((d[1], d[2], d[3]), (2, 2, 2), "devotion 2");
    assert_eq!(d[0], -6, "gains the life lost: 3 x 2");
}

#[test]
fn edicts_ask_each_opponent_in_turn_order() {
    // Each opponent (and for "each player" you too) sacrifices; asked one at a time.
    let table: &[&str] = &[
        "Crackling Doom",
        "Merciless Executioner",
        "Rise of the Witch-king",
        "Flare of Malice",
    ];
    for &spell in table {
        let mut g = game4(false);
        for p in 0..4 {
            put(&mut g, p, "Grizzly Bears");
            put(&mut g, p, "Savannah Lions");
        }
        let mut asked = Vec::new();
        cast_with(&mut g, 0, spell, &[], &mut |g: &Game| {
            if let Pending::Decide(p) = g.pending {
                asked.push(p);
            }
            if matches!(g.decision, Some(Decision::May)) {
                return Action::No;
            }
            first(g)
        });
        for q in 1..4 {
            assert_eq!(g.creatures(q).count(), 1, "{spell}: seat {q} sacrificed one");
        }
        let opps: Vec<usize> = asked.iter().copied().filter(|&p| p != 0).collect();
        let mut sorted = opps.clone();
        sorted.sort();
        assert_eq!(opps, sorted, "{spell}: turn order {asked:?}");
    }
    // Butcher of Malakir / Dictate of Erebos: a creature of yours dies.
    for perm in ["Butcher of Malakir", "Dictate of Erebos"] {
        let mut g = game4(false);
        put(&mut g, 0, perm);
        for p in 1..4 {
            put(&mut g, p, "Grizzly Bears");
        }
        let mine = put(&mut g, 0, "Savannah Lions");
        cast_with(&mut g, 0, "Lightning Bolt", &[obj(mine)], &mut first);
        for q in 1..4 {
            assert_eq!(g.creatures(q).count(), 0, "{perm}: seat {q}");
        }
    }
    // Cornered by Black Mages: only the target opponent.
    let mut g = game4(false);
    for p in 1..4 {
        put(&mut g, p, "Grizzly Bears");
    }
    cast_with(
        &mut g,
        0,
        "Cornered by Black Mages",
        &[Target::Player(2)],
        &mut first,
    );
    assert_eq!(g.creatures(2).count(), 0);
    assert_eq!(g.creatures(1).count(), 1);
    assert_eq!(g.creatures(3).count(), 1);
}

#[test]
fn target_player_spells_affect_only_the_target() {
    // (spell, what changes for the target)
    let table: &[&str] = &[
        "Sign in Blood",
        "Opportunity",
        "Traumatize",
        "Peer into the Abyss",
        "Chain of Smog",
    ];
    for &spell in table {
        let mut g = game4(false);
        for p in 1..4 {
            for _ in 0..3 {
                hand(&mut g, p, "Plains");
            }
        }
        let snap = |g: &Game| -> Vec<(usize, usize, i32)> {
            (0..4)
                .map(|p| {
                    (
                        g.players[p].hand.len(),
                        g.players[p].library.len(),
                        g.players[p].life,
                    )
                })
                .collect()
        };
        let before = snap(&g);
        let mut chain_asked = Vec::new();
        cast_with(&mut g, 0, spell, &[Target::Player(2)], &mut |g: &Game| {
            if let (Pending::Decide(p), Some(Decision::ChainCopy { .. })) = (g.pending, &g.decision) {
                chain_asked.push(p);
                let modes: Vec<Action> = g.legal_actions();
                assert!(
                    modes.len() >= 4,
                    "any player with cards may be the copy's target: {modes:?}"
                );
                return Action::No;
            }
            first(g)
        });
        let after = snap(&g);
        assert_ne!(after[2], before[2], "{spell}: seat 2 changed");
        for q in [1, 3] {
            assert_eq!(after[q], before[q], "{spell}: seat {q} untouched");
        }
        if spell == "Chain of Smog" {
            assert_eq!(chain_asked, vec![2], "that player may copy it");
        }
    }
}

#[test]
fn combat_damage_triggers_use_the_damaged_player() {
    // Ragavan and Rev exile from the damaged player's library; Elder Brain exiles the hand of the
    // player it attacks; Oakhame Adversary and Looter il-Kor draw for their controller.
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let r = put(&mut g, 0, "Ragavan, Nimble Pilferer");
    let e = put(&mut g, 0, "Elder Brain");
    let o = put(&mut g, 0, "Oakhame Adversary");
    let l = put(&mut g, 0, "Looter il-Kor");
    put(&mut g, 0, "Rev, Tithe Extractor");
    g.objects[g.battlefield.last().unwrap().0 as usize].tapped = true;
    for p in 1..4 {
        hand(&mut g, p, "Plains");
    }
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    let hand2 = g.players[2].hand.len();
    let hand0 = g.players[0].hand.len();
    attack(
        &mut g,
        &[(r, 3), (e, 2), (o, 1), (l, 1)],
        &mut |g: &Game| match g.pending {
            Pending::ChooseTarget(_) => g
                .legal_actions()
                .into_iter()
                .find(|a| matches!(a, Action::Target(_)))
                .unwrap(),
            _ => first(g),
        },
    );
    assert!(
        g.players[3].library.len() < libs[3],
        "Ragavan/Rev exiled seat 3's top card"
    );
    // Rev triggers once for each player dealt damage (seats 1, 2 and 3): one card from each.
    assert_eq!(
        g.players[2].library.len(),
        libs[2] - hand2 - 1,
        "Elder Brain redraw + Rev"
    );
    assert_eq!(g.players[1].library.len(), libs[1] - 1, "seat 1: Rev");
    assert!(g.players[0].hand.len() > hand0, "Oakhame draws");
}

#[test]
fn blade_of_selves_makes_myriad_copies_for_the_other_opponents() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let c = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Blade of Selves");
    let zcc = g.obj(c).zcc;
    g.objects[b.0 as usize].attached_to = Some((c, zcc));
    to_attacks(&mut g, 1);
    act(&mut g, Action::AttackPlayer(c, 1));
    act(&mut g, Action::FinishAttacks);
    let mut asked = Vec::new();
    settle(&mut g, &mut |g: &Game| match &g.decision {
        Some(Decision::MyriadCopy { to, .. }) => {
            asked.push(*to);
            Action::Yes
        }
        _ => first(g),
    });
    assert_eq!(asked, vec![2, 3]);
}

#[test]
fn monarch_cards_court_of_grace_and_forth_eorlingas() {
    let mut g = game4(true);
    cast_with(&mut g, 0, "Court of Grace", &[], &mut first);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    // Seat 2's creature deals combat damage to seat 0 on seat 2's turn: seat 2 becomes the monarch.
    let mut g = game4_turn(true, 2);
    tap_all_creatures(&mut g);
    let court = put(&mut g, 0, "Court of Grace");
    g.monarch = Some((0, court));
    let c = put(&mut g, 2, "Grizzly Bears");
    attack(&mut g, &[(c, 0)], &mut first);
    assert_eq!(g.monarch.map(|m| m.0), Some(2));
    // Forth Eorlingas!: knights deal combat damage to seat 3: you become the monarch.
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let f = hand(&mut g, 0, "Forth Eorlingas!");
    act(&mut g, Action::CastX(f, 1));
    settle(&mut g, &mut first);
    let k = g.creatures(0).find(|&x| g.is_token(x)).expect("a knight");
    attack(&mut g, &[(k, 3)], &mut first);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
}

#[test]
fn each_player_effects_cover_every_seat() {
    // Biorhythm: each player's life becomes their creature count.
    let mut g = game4(false);
    put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, 0, "Biorhythm", &[], &mut first);
    assert_eq!(life(&g), vec![2, 0, 1, 0]);
    // Otherworld Atlas: each player draws per counter.
    let mut g = game4(false);
    let a = put(&mut g, 0, "Otherworld Atlas");
    g.objects[a.0 as usize].kind_counters = 2;
    let hands: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    act(&mut g, Action::Activate(a, 1));
    settle(&mut g, &mut first);
    for (p, &h) in hands.iter().enumerate() {
        assert_eq!(g.players[p].hand.len(), h + 2, "seat {p}");
    }
    // Homeward Path: each player gets back the creatures they own.
    let mut g = game4(false);
    let hp = put(&mut g, 0, "Homeward Path");
    let mine = put(&mut g, 1, "Grizzly Bears");
    g.objects[mine.0 as usize].controller = 3;
    act(&mut g, Action::Activate(hp, 0));
    settle(&mut g, &mut first);
    assert_eq!(g.obj(mine).controller, 1);
    // Liege of the Hollows: each player in turn from the active player may pay.
    let mut g = game4(false);
    let liege = put(&mut g, 0, "Liege of the Hollows");
    let mut payers = Vec::new();
    cast_with(&mut g, 0, "Doom Blade", &[obj(liege)], &mut |g: &Game| {
        if let Some(Decision::PayAnyAmountForTokens { player, .. }) = &g.decision {
            payers.push(*player);
            return Action::Amount(1);
        }
        first(g)
    });
    assert_eq!(payers, vec![0, 1, 2, 3]);
    for p in 0..4 {
        assert_eq!(
            g.creatures(p).filter(|&x| g.is_token(x)).count(),
            1,
            "seat {p}'s Squirrel"
        );
    }
}

#[test]
fn platinum_angel_keeps_its_controller_in_a_four_player_game() {
    let mut g = game4(false);
    put(&mut g, 1, "Platinum Angel");
    g.players[1].life = 0;
    g.players[3].life = 0;
    act(&mut g, Action::PassPriority);
    assert!(!g.has_left(1), "can't lose");
    assert!(g.has_left(3));
    assert!(!g.is_over());
}

#[test]
fn opponents_restrictions_apply_to_every_opponent() {
    // Dragonlord Dromoka: no opponent may cast spells during your turn.
    let mut g = game4(false);
    put(&mut g, 0, "Dragonlord Dromoka");
    let bolts: Vec<ObjId> = (1..4).map(|p| hand(&mut g, p, "Lightning Bolt")).collect();
    for (i, q) in (1..4).enumerate() {
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(q));
        assert!(!g.legal_actions().contains(&Action::Cast(bolts[i])), "seat {q}");
    }
    // Manglehorn: an opponent's artifact enters tapped (seat 1's turn), yours doesn't; Linvala
    // stops every opponent's creature abilities.
    let mut g = game4_turn(false, 1);
    put(&mut g, 0, "Manglehorn");
    put(&mut g, 0, "Linvala, Keeper of Silence");
    let elves: Vec<ObjId> = (0..4).map(|q| put(&mut g, q, "Llanowar Elves")).collect();
    let legal = g.legal_actions();
    assert!(!legal
        .iter()
        .any(|a| matches!(a, Action::Activate(x, _) if *x == elves[1])));
    let stone = cast_with_priority(&mut g, 1, "Mind Stone");
    assert!(
        g.obj(stone).tapped,
        "Manglehorn: seat 1's artifact entered tapped"
    );
    let mut g = game4(false);
    put(&mut g, 0, "Manglehorn");
    let stone = cast_with_priority(&mut g, 0, "Mind Stone");
    assert!(!g.obj(stone).tapped);
    let elf = put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 2, "Linvala, Keeper of Silence");
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Activate(x, _) if *x == elf)));
    for q in [1, 3] {
        let e = put(&mut g, q, "Llanowar Elves");
        let _ = e;
    }
}

/// Seat `q` (holding priority) casts `card`; everyone passes until it resolves; priority returns
/// to... whoever the engine gives it to.
fn cast_with_priority(g: &mut Game, q: usize, card: &str) -> ObjId {
    let c = hand(g, q, card);
    act(g, Action::Cast(c));
    settle(g, &mut first);
    c
}

/// Correct at N seats per review (they use phase 1b's seat helpers: each opponent, APNAP chains,
/// effect_opponent for "an opponent", the caster's opponents): each one is cast (or put onto the
/// battlefield and every ability used) by seat 0 at a 4-seat table with creatures, cards in hand and
/// graveyards everywhere, then a full round of four turns is played with seeded random answers and
/// attacks. Any two-seat assumption (`the_opponent` with 4 live players, seat indexing `% 2`) panics.
const ROUND_CARDS: &[&str] = &[
    "Ashiok, Nightmare Muse",
    "Dance of the Dead",
    "Deep-Cavern Bat",
    "Etali, Primal Conqueror // Etali, Primal Sickness",
    "Galadriel's Dismissal",
    "Humble Defector",
    "Jace, the Mind Sculptor",
    "Lonis, Cryptozoologist",
    "Ob Nixilis, the Fallen",
    "Pippin, Warden of Isengard",
    "Ulamog, the Defiler",
    "Yavimaya Dryad",
    "Blood Artist",
    "Dictate of Karametra",
    "Emrakul, the World Anew",
    "Endurance",
    "Forbidden Orchard",
    "Gitaxian Probe",
    "Herald of Leshrac",
    "High Tide",
    "Iridescent Vinelasher",
    "Jeska's Will",
    "Lavaleaper",
    "Marionette Master",
    "Rise of the Eldrazi",
    "Sazacap's Brew",
    "Mindcrank",
    "Mirelurk Queen",
    "Phenax, God of Deception",
    "Tree of Perdition",
    "Zellix, Sanity Flayer",
    "Wildfire Awakener",
    "Magister Sphinx",
    "Theater of Horrors",
    "You Find Some Prisoners",
    "Alchemist's Talent",
    "Aquitect's Defenses",
    "Assassin's Trophy",
    "Cyclonic Rift",
    "Dragonhawk, Fate's Tempest",
    "Ezuri's Predation",
    "Final Act",
    "Gilded Drake",
    "Gisa, Glorious Resurrector",
    "Ixhel, Scion of Atraxa",
    "Khalni Ambush // Khalni Territory",
    "Lurking Predators",
    "Moria Scavenger",
    "Puppeteer Clique",
    "Sarkhan's Unsealing",
    "See Double",
    "Spinerock Knoll",
    "Summon: Bahamut",
    "Tergrid, God of Fright // Tergrid's Lantern",
    "Terror of the Peaks",
    "Toxrill, the Corrosive",
    "Vohar, Vodalian Desecrator",
    "Vorinclex, Voice of Hunger",
    "Wandering Archaic // Explore the Vastlands",
    "Wishclaw Talisman",
    "Witch's Mark",
    "Baleful Mastery",
    "Buried in the Garden",
    "Crypt Ghast",
    "Deathrite Shaman",
    "Glistening Sphere",
    "Grove of the Burnwillows",
    "Into the Story",
    "Invigorate",
    "Jarad, Golgari Lich Lord",
    "Light Up the Stage",
    "Marionette Apprentice",
    "Sorcerer Class",
    "Wistfulness",
    "Memory Plunder",
    "Mind Grind",
    "Uchuulon",
    "Bilbo's Gambit",
    "The Cabbage Merchant",
    "Delayed Blast Fireball",
    "Fevered Suspicion",
    "Jubilant Skybonder",
    "Ecological Appreciation",
    "Gargos, Vicious Watcher",
];

struct Lcg(u64);
impl Lcg {
    fn pick(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n.max(1)
    }
}

fn play_round(g: &mut Game, card: &str, rng: &mut Lcg) {
    let mut used: Vec<Action> = Vec::new();
    for _ in 0..6000 {
        if g.is_over() || g.turn >= 7 {
            return;
        }
        let legal = g.legal_actions();
        assert!(!legal.is_empty(), "{card}: no legal action at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(0) => legal
                .iter()
                .copied()
                .find(|a| {
                    matches!(a, Action::Cast(_) | Action::CastX(..) | Action::Activate(..))
                        && !used.contains(a)
                })
                .unwrap_or(Action::PassPriority),
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) | Pending::DeclareBlockers(_) => {
                if rng.pick(3) == 0 {
                    legal[rng.pick(legal.len())]
                } else {
                    *legal
                        .iter()
                        .find(|a| matches!(a, Action::FinishAttacks | Action::FinishBlocks))
                        .unwrap_or(&legal[0])
                }
            }
            _ => legal[rng.pick(legal.len())],
        };
        if matches!(g.pending, Pending::Priority(0)) && a != Action::PassPriority {
            used.push(a);
        }
        act(g, a);
    }
    panic!(
        "{card}: the round didn't finish: {:?} {:?}",
        g.pending, g.decision
    );
}

#[test]
fn correct_cards_play_a_full_four_seat_round() {
    let mut put_count = 0;
    for (i, &card) in ROUND_CARDS.iter().enumerate() {
        for multi_combat in [false, true] {
            let mut g = game4(multi_combat);
            for p in 0..4 {
                put(&mut g, p, "Grizzly Bears");
                put(&mut g, p, "Mind Stone");
                hand(&mut g, p, "Lightning Bolt");
                hand(&mut g, p, "Plains");
                grave(&mut g, p, "Savannah Lions");
                grave(&mut g, p, "Shock");
            }
            let c = hand(&mut g, 0, card);
            if !g
                .legal_actions()
                .iter()
                .any(|a| matches!(a, Action::Cast(x) | Action::CastX(x, _) if *x == c))
            {
                // Not castable now (a land, or no mana for it): on the battlefield instead.
                g.players[0].hand.retain(|&x| x != c);
                g.objects[c.0 as usize].zone = Zone::Exile;
                put(&mut g, 0, card);
                put_count += 1;
            }
            let mut rng = Lcg(i as u64 * 2 + multi_combat as u64);
            play_round(&mut g, card, &mut rng);
        }
    }
    eprintln!(
        "{put_count} of {} put onto the battlefield",
        ROUND_CARDS.len() * 2
    );
}

#[test]
fn proliferate_can_choose_any_seat() {
    // Seats 2 and 3 have poison: proliferate offers both, and choosing seat 3 gives seat 3 the
    // counter (it used to be read as seat 1, `q % 2`).
    let mut g = game4(false);
    g.players[2].poison = 1;
    g.players[3].poison = 1;
    let plan = hand(&mut g, 0, "Contentious Plan");
    act(&mut g, Action::Cast(plan));
    let mut offered = Vec::new();
    settle(&mut g, &mut |g: &Game| match g.decision {
        Some(Decision::Proliferate { players, .. }) => {
            offered = g.legal_actions();
            if players[3] {
                Action::Yes
            } else {
                Action::Mode(3)
            }
        }
        _ => first(g),
    });
    assert!(offered.contains(&Action::Mode(2)));
    let poison: Vec<i32> = (0..4).map(|p| g.players[p].poison).collect();
    assert_eq!(poison, vec![0, 0, 1, 2]);
}
