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
