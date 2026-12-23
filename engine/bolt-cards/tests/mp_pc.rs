//! Lane PC (multiplayer phase 2): lane PC's cards at a 4-seat Commander table on the CMD pool. Each
//! test asserts who is hit, who chooses and who is asked with three opponents. Seat 0 is the active
//! player unless a test says otherwise; seats 1, 2 and 3 follow in turn order.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, ObjId, Pending, PlayerPurpose, Step, Target, Zone,
};
use common::act;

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

/// `game4` with `active` the active player (its first main phase).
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

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[c.0 as usize].since_turn = 0; // no summoning sickness
    c
}

/// A token's def (tokens aren't looked up by name in the pool).
fn token_def(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .defs
        .iter()
        .position(|d| d.token && d.name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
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

fn deltas(before: &[i32], after: &[i32]) -> Vec<i32> {
    before.iter().zip(after).map(|(b, a)| b - a).collect()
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

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

/// Answers with the first option and records who was asked.
fn record_asked(who: &mut Vec<usize>) -> impl FnMut(&Game) -> Action + '_ {
    move |g: &Game| {
        if let Pending::Decide(p) | Pending::ChooseTarget(p) = g.pending {
            who.push(p);
        }
        first(g)
    }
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
    declare(g, attacks);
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

/// Declares `attacks` and finishes the declaration (the attack triggers are then waiting).
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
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
}

/// What can change about a seat: life, hand, library, graveyard, permanents, poison.
fn seat(g: &Game, p: usize) -> [i64; 6] {
    [
        g.players[p].life as i64,
        g.players[p].hand.len() as i64,
        g.players[p].library.len() as i64,
        g.players[p].graveyard.len() as i64,
        g.battlefield
            .iter()
            .filter(|&&x| g.obj(x).controller == p)
            .count() as i64,
        g.players[p].poison as i64,
    ]
}

fn seats(g: &Game) -> Vec<[i64; 6]> {
    (0..4).map(|p| seat(g, p)).collect()
}

fn creature_count(g: &Game, p: usize) -> usize {
    g.battlefield
        .iter()
        .filter(|&&x| g.obj(x).controller == p && g.types_of(x).creature)
        .count()
}

// ---- "defending player" / "that player" (MpPcRole::ThatPlayer) ----

#[test]
fn annihilator_and_the_haunt_hit_only_the_defending_player() {
    // (attacker, permanents (annihilator) or cards in hand (the Haunt) the defender loses)
    for &(card, n) in &[
        ("Pathrazer of Ulamog", 3),
        ("Artisan of Kozilek", 2),
        ("The Haunt of Hightower", 1),
    ] {
        for multi_combat in [false, true] {
            let mut g = game4(multi_combat);
            tap_all_creatures(&mut g);
            for p in 1..4 {
                hand(&mut g, p, "Plains");
            }
            let a = put(&mut g, 0, card);
            let before = seats(&g);
            let mut asked = Vec::new();
            attack(&mut g, &[(a, 2)], &mut record_asked(&mut asked));
            let after = seats(&g);
            assert!(asked.iter().all(|&p| p == 2), "{card}: asked {asked:?}");
            let field = card != "The Haunt of Hightower";
            for p in 1..4 {
                let lost = if field {
                    before[p][4] - after[p][4]
                } else {
                    before[p][1] - after[p][1]
                };
                assert_eq!(
                    lost,
                    if p == 2 { n } else { 0 },
                    "{card} seat {p} (multi_combat {multi_combat})"
                );
            }
        }
    }
}

#[test]
fn flayer_of_loyalties_granted_annihilator_hits_the_stolen_creatures_defender() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let flayer = grave(&mut g, 0, "Flayer of Loyalties");
    let stolen = put(&mut g, 1, "Grizzly Bears");
    g.objects[stolen.0 as usize].controller = 0;
    let zcc = g.obj(stolen).zcc;
    let turn = g.turn;
    g.granted_attack.push((stolen, zcc, flayer, 1, turn));
    let before = seats(&g);
    let mut asked = Vec::new();
    attack(&mut g, &[(stolen, 3)], &mut record_asked(&mut asked));
    let after = seats(&g);
    assert!(asked.iter().all(|&p| p == 3), "asked {asked:?}");
    assert_eq!(before[3][4] - after[3][4], 2);
    assert_eq!(before[1][4], after[1][4]);
    assert_eq!(before[2][4], after[2][4]);
}

#[test]
fn balefire_dragon_burns_only_the_damaged_players_creatures() {
    for multi_combat in [false, true] {
        let mut g = game4(multi_combat);
        tap_all_creatures(&mut g);
        let bears: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        for &b in &bears {
            g.objects[b.0 as usize].tapped = true;
        }
        let dragon = put(&mut g, 0, "Balefire Dragon");
        attack(&mut g, &[(dragon, 2)], &mut first);
        for (i, &b) in bears.iter().enumerate() {
            let dead = g.obj(b).zone == Zone::Graveyard;
            assert_eq!(
                dead,
                i + 1 == 2,
                "seat {}'s bear (multi_combat {multi_combat})",
                i + 1
            );
        }
    }
}

#[test]
fn hellkite_tyrant_takes_only_the_damaged_players_artifacts() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let stones: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Mind Stone")).collect();
    let kite = put(&mut g, 0, "Hellkite Tyrant");
    attack(&mut g, &[(kite, 3)], &mut first);
    let owners: Vec<usize> = stones.iter().map(|&s| g.obj(s).controller).collect();
    assert_eq!(owners, vec![1, 2, 0]);
}

/// The object targets offered at the first target question of the attack (or damage) triggers,
/// answered by the first; the rest answered by the first option.
fn first_targets_offered(g: &mut Game, attacks: &[(ObjId, usize)]) -> Vec<ObjId> {
    let mut offered: Option<Vec<ObjId>> = None;
    attack(g, attacks, &mut |g: &Game| {
        let legal = g.legal_actions();
        if offered.is_none() && matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = Some(
                legal
                    .iter()
                    .filter_map(|a| match a {
                        Action::Target(Target::Object(x)) => Some(*x),
                        _ => None,
                    })
                    .collect(),
            );
        }
        legal[0]
    });
    offered.expect("a target was asked")
}

#[test]
fn kogla_targets_only_the_defending_players_artifacts() {
    // Kogla: "destroy target artifact or enchantment defending player controls".
    for multi_combat in [false, true] {
        let mut g = game4(multi_combat);
        tap_all_creatures(&mut g);
        let stones: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Mind Stone")).collect();
        let kogla = put(&mut g, 0, "Kogla, the Titan Ape");
        let offered = first_targets_offered(&mut g, &[(kogla, 2)]);
        assert_eq!(offered, vec![stones[1]], "Kogla (multi_combat {multi_combat})");
    }
}

#[test]
fn questing_beast_targets_only_that_players_planeswalkers() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let walkers: Vec<ObjId> = (1..4)
        .map(|p| put(&mut g, p, "Jace, the Mind Sculptor"))
        .collect();
    for &w in &walkers {
        g.objects[w.0 as usize].loyalty = 3;
    }
    let beast = put(&mut g, 0, "Questing Beast");
    let offered = first_targets_offered(&mut g, &[(beast, 3)]);
    assert_eq!(offered, vec![walkers[2]], "Questing Beast");
}

#[test]
fn deus_of_calamity_destroys_only_that_players_land() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let deus = put(&mut g, 0, "Deus of Calamity"); // a 6/6 trampler
    let offered = first_targets_offered(&mut g, &[(deus, 1)]);
    assert!(!offered.is_empty());
    assert!(
        offered.iter().all(|&l| g.obj(l).controller == 1),
        "Deus: only seat 1's lands"
    );
}

#[test]
fn kogla_entering_may_fight_any_opponents_creature() {
    let mut g = game4(true);
    let bears: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let kogla = hand(&mut g, 0, "Kogla, the Titan Ape");
    act(&mut g, Action::Cast(kogla));
    let mut offered = Vec::new();
    settle(&mut g, &mut |g: &Game| {
        let legal = g.legal_actions();
        if offered.is_empty() {
            offered = legal.clone();
        }
        legal[0]
    });
    for b in bears {
        assert!(offered.contains(&Action::Target(Target::Object(b))));
    }
}

#[test]
fn bloodroot_apothecary_poisons_only_the_player_who_sacrificed() {
    let mut g = game4(false);
    put(&mut g, 0, "Bloodroot Apothecary");
    let clue = g.add_card(2, token_def("Clue"), Zone::Battlefield);
    // Seat 0 casts a spell; seat 2, holding priority, sacrifices its Clue.
    let c = hand(&mut g, 0, "Mind Stone");
    act(&mut g, Action::Cast(c));
    while g.pending != Pending::Priority(2) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Activate(clue, 0));
    settle(&mut g, &mut first);
    let poison: Vec<i32> = (0..4).map(|p| g.players[p].poison).collect();
    assert_eq!(poison, vec![0, 0, 2, 0]);
}

#[test]
fn the_great_work_burns_only_the_target_opponents_creatures() {
    let mut g = game4(false);
    let urabrask = put(&mut g, 0, "Urabrask // The Great Work");
    let bears: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    for _ in 0..3 {
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(1)));
        settle(&mut g, &mut |_| Action::Target(Target::Player(1)));
    }
    let before = life(&g);
    act(&mut g, Action::Activate(urabrask, 0));
    settle(&mut g, &mut |_| Action::Target(Target::Player(3)));
    assert!(g.obj(urabrask).transformed);
    let d = deltas(&before, &life(&g));
    assert_eq!(d, vec![0, 0, 0, 3]);
    let dead: Vec<bool> = bears.iter().map(|&b| g.obj(b).zone == Zone::Graveyard).collect();
    assert_eq!(dead, vec![false, false, true]);
}

// ---- gifts (MpPcRole::GiftOpponent) ----

#[test]
fn a_promised_gift_goes_to_the_chosen_opponent_only() {
    // (card, what the gift is): Dawn's Truce and Peerless Recycling a card, Octomancer an Octopus.
    for card in ["Dawn's Truce", "Peerless Recycling", "Octomancer"] {
        let mut g = game4(false);
        grave(&mut g, 0, "Grizzly Bears");
        grave(&mut g, 0, "Mind Stone");
        let c = hand(&mut g, 0, card);
        let before = seats(&g);
        act(&mut g, Action::CastKicked(c));
        let mut asked = 0;
        settle(&mut g, &mut |g: &Game| match (&g.pending, &g.decision) {
            (Pending::Decide(0), Some(Decision::ChooseOpponent { purpose })) => {
                assert_eq!(*purpose, PlayerPurpose::Opponent);
                asked += 1;
                Action::ChoosePlayer(2)
            }
            _ => first(g),
        });
        assert_eq!(asked, 1, "{card}: the caster chooses the gift's opponent once");
        let after = seats(&g);
        let field = card == "Octomancer";
        for p in 1..4 {
            let got = if field {
                after[p][4] - before[p][4]
            } else {
                after[p][1] - before[p][1]
            };
            assert_eq!(got, i64::from(p == 2), "{card}: seat {p}");
        }
    }
}

// ---- the rest of the fixes ----

#[test]
fn cut_a_deal_draws_one_for_each_opponent_who_drew() {
    let mut g = game4(false);
    let before = seats(&g);
    let c = hand(&mut g, 0, "Cut a Deal");
    act(&mut g, Action::Cast(c));
    settle(&mut g, &mut no_questions);
    let after = seats(&g);
    for p in 1..4 {
        assert_eq!(after[p][1] - before[p][1], 1, "seat {p} drew");
    }
    assert_eq!(
        after[0][1] - before[0][1],
        3,
        "you draw three (the card cast was added)"
    );
}

#[test]
fn martial_impetus_pumps_only_creatures_attacking_the_auras_controllers_opponents() {
    // Seat 1's turn: its goaded creature (enchanted by seat 0's Impetus) attacks seat 2; another
    // of seat 1's creatures attacks seat 2, a third attacks seat 0 (the Aura's controller).
    let mut g = game4_turn(true, 1);
    tap_all_creatures(&mut g);
    let goaded = put(&mut g, 1, "Grizzly Bears");
    let at_two = put(&mut g, 1, "Grizzly Bears");
    let at_zero = put(&mut g, 1, "Grizzly Bears");
    let aura = g.add_card(0, cid("Martial Impetus"), Zone::Battlefield);
    let zcc = g.obj(goaded).zcc;
    g.objects[aura.0 as usize].attached_to = Some((goaded, zcc));
    declare(&mut g, &[(goaded, 2), (at_two, 2), (at_zero, 0)]);
    settle(&mut g, &mut first);
    let pumped: Vec<i32> = [at_two, at_zero].iter().map(|&c| g.power(c)).collect();
    assert_eq!(pumped, vec![3, 2], "+1/+1 only for the creature attacking seat 2");
}

#[test]
fn mardu_siegebreaker_makes_a_copy_attacking_each_opponent() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let breaker = hand(&mut g, 0, "Mardu Siegebreaker");
    act(&mut g, Action::Cast(breaker));
    settle(&mut g, &mut |g: &Game| {
        let legal = g.legal_actions();
        if legal.contains(&Action::Target(Target::Object(bears))) {
            Action::Target(Target::Object(bears))
        } else {
            legal[0]
        }
    });
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    g.objects[breaker.0 as usize].since_turn = 0;
    declare(&mut g, &[(breaker, 1)]);
    settle(&mut g, &mut first);
    let c = g.combat.as_ref().expect("in combat");
    let mut at: Vec<usize> = c
        .attacked
        .iter()
        .filter(|e| e.0 != breaker && g.def_of(e.0).name == "Grizzly Bears")
        .map(|e| e.1)
        .collect();
    at.sort();
    assert_eq!(at, vec![1, 2, 3], "one copy attacking each opponent");
}

#[test]
fn echoing_assault_triggers_for_each_player_attacked() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    put(&mut g, 0, "Echoing Assault");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Savannah Lions");
    declare(&mut g, &[(a, 1), (b, 3)]);
    let mut offers: Vec<Vec<Action>> = Vec::new();
    settle(&mut g, &mut |g: &Game| {
        let legal = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offers.push(legal.clone());
        }
        legal[0]
    });
    assert_eq!(
        offers.len(),
        2,
        "one trigger for each player attacked: {offers:?}"
    );
    for o in &offers {
        assert_eq!(o.len(), 1, "only the creature attacking that player: {o:?}");
    }
    let c = g.combat.as_ref().expect("in combat");
    let mut tokens: Vec<(String, usize)> = c
        .attacked
        .iter()
        .filter(|e| g.is_token(e.0))
        .map(|e| (g.def_of(e.0).name.clone(), e.1))
        .collect();
    tokens.sort();
    assert_eq!(
        tokens,
        vec![
            ("Grizzly Bears".to_string(), 1),
            ("Savannah Lions".to_string(), 3)
        ]
    );
}

#[test]
fn quartzwood_crasher_makes_a_dinosaur_for_each_player_hit() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let crasher = put(&mut g, 0, "Quartzwood Crasher");
    let other = put(&mut g, 0, "Colossal Dreadmaw");
    attack(&mut g, &[(crasher, 1), (other, 2)], &mut first);
    let mut dinos: Vec<i32> = g
        .battlefield
        .iter()
        .filter(|&&x| g.is_token(x) && g.obj(x).controller == 0 && g.def_of(x).name.contains("Dinosaur"))
        .map(|&x| g.power(x))
        .collect();
    dinos.sort();
    let mut want = vec![g.power(crasher), g.power(other)];
    want.sort();
    assert_eq!(
        dinos, want,
        "one X/X for each player, X = the damage to that player"
    );
}

#[test]
fn expropriate_asks_every_player_to_vote_in_turn_order() {
    let mut g = game4(false);
    let c = hand(&mut g, 0, "Expropriate");
    act(&mut g, Action::Cast(c));
    let mut voters = Vec::new();
    let stone = put(&mut g, 2, "Mind Stone");
    settle(&mut g, &mut |g: &Game| match (&g.pending, &g.decision) {
        (Pending::Decide(p), Some(Decision::ExpropriateVote { .. })) => {
            voters.push(*p);
            if *p == 2 {
                Action::No // money
            } else {
                Action::Yes // time
            }
        }
        (Pending::Decide(0), Some(Decision::ExpropriatePick { owner, .. })) => {
            assert_eq!(*owner, 2);
            Action::Pick(stone)
        }
        _ => panic!("{:?} {:?}", g.pending, g.decision),
    });
    assert_eq!(voters, vec![0, 1, 2, 3]);
    assert_eq!(
        g.extra_turns.iter().filter(|&&p| p == 0).count(),
        3,
        "three time votes"
    );
    assert_eq!(g.obj(stone).controller, 0, "seat 2's money vote");
}

#[test]
fn expropriate_with_no_pick_to_make_still_finishes_resolving() {
    // The farm's r7 panic (12-08): when the last vote asks nothing more (every vote time, or a
    // money voter owns no permanent), the spell must go on resolving, not leave the game on a
    // decision that isn't there (game.rs `decision_answers`: "a decision").
    {
        let money_seat: Option<usize> = None; // every vote time: no pick follows
        let mut g = game4(false);
        let c = hand(&mut g, 0, "Expropriate");
        act(&mut g, Action::Cast(c));
        let mut votes = 0;
        settle(&mut g, &mut |g: &Game| match (&g.pending, &g.decision) {
            (Pending::Decide(p), Some(Decision::ExpropriateVote { .. })) => {
                votes += 1;
                if Some(*p) == money_seat {
                    Action::No
                } else {
                    Action::Yes // time
                }
            }
            (Pending::Decide(_), d) => panic!("no pick expected: {d:?}"),
            _ => first(g),
        });
        assert_eq!(votes, 4);
        assert!(g.decision.is_none() || !matches!(g.pending, Pending::Decide(_)));
        let _ = g.legal_actions(); // panicked before the fix
        assert_eq!(g.obj(c).zone, Zone::Exile, "Expropriate exiled itself");
        assert_eq!(g.extra_turns.iter().filter(|&&p| p == 0).count(), 4);
    }
}

#[test]
fn sower_of_discord_links_the_two_chosen_players() {
    let mut g = game4(false);
    let sower = hand(&mut g, 0, "Sower of Discord");
    act(&mut g, Action::Cast(sower));
    let mut asked: Vec<Vec<Action>> = Vec::new();
    settle(&mut g, &mut |g: &Game| match (&g.pending, &g.decision) {
        (Pending::Decide(0), Some(Decision::ChoosePlayer { .. })) => {
            let legal = g.legal_actions();
            asked.push(legal.clone());
            if asked.len() == 1 {
                Action::ChoosePlayer(1)
            } else {
                Action::ChoosePlayer(3)
            }
        }
        _ => first(g),
    });
    assert_eq!(asked.len(), 2, "two players are chosen: {asked:?}");
    assert_eq!(asked[0].len(), 4, "any player, you too");
    assert!(
        !asked[1].contains(&Action::ChoosePlayer(1)),
        "not the first again"
    );
    // Damage to seat 1 makes seat 3 lose that much; damage to seat 2 does nothing more.
    let before = life(&g);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g, &mut first);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g, &mut first);
    assert_eq!(deltas(&before, &life(&g)), vec![0, 3, 3, 3]);
}

#[test]
fn illusionists_gambits_creatures_attack_again_but_not_the_caster() {
    // Seat 1 attacks seat 0 with two creatures; seat 0 casts the Gambit in the declare blockers
    // step. In the additional combat they must attack, and not seat 0.
    let mut g = game4_turn(true, 1);
    tap_all_creatures(&mut g);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Savannah Lions");
    let gambit = hand(&mut g, 0, "Illusionist's Gambit");
    declare(&mut g, &[(a, 0), (b, 0)]);
    for _ in 0..50 {
        if g.step == Step::DeclareBlockers && g.pending == Pending::Priority(1) {
            break;
        }
        let x = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, x);
    }
    act(&mut g, Action::PassPriority); // seat 1 passes; seat 2, 3 pass; seat 0 casts
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(gambit));
    settle(&mut g, &mut first);
    for _ in 0..80 {
        if matches!(g.pending, Pending::DeclareAttackers(1)) {
            break;
        }
        let x = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        act(&mut g, x);
    }
    assert_eq!(g.pending, Pending::DeclareAttackers(1), "the additional combat");
    let legal = g.legal_actions();
    for c in [a, b] {
        assert!(
            !legal.contains(&Action::AttackPlayer(c, 0)),
            "can't attack the caster"
        );
        assert!(legal.contains(&Action::AttackPlayer(c, 2)));
    }
    assert!(!legal.contains(&Action::FinishAttacks), "they attack if able");
}

// ---- correct at N seats (phase 1b's and 1c's generic changes): one test or table row each ----

/// Seat `p` casts `c` (mode `m` when it's modal), then everything settles with `f`.
fn cast_mode(g: &mut Game, c: ObjId, m: Option<u8>, f: &mut dyn FnMut(&Game) -> Action) {
    let a = match m {
        Some(m) => Action::CastModal(c, m),
        None => Action::Cast(c),
    };
    act(g, a);
    settle(g, f);
}

/// Answers a player target with seat `q` when it's offered, else the first option.
fn target_seat(q: usize) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let legal = g.legal_actions();
        let want = Action::Target(Target::Player(q));
        if legal.contains(&want) {
            want
        } else {
            legal[0]
        }
    }
}

#[test]
fn each_opponent_drains_and_pings_hit_all_three_opponents() {
    // (permanent of seat 0, the card seat 0 then casts)
    let table: &[(&str, &str)] = &[
        ("Agate Instigator", "Grizzly Bears"),
        ("Electrostatic Field", "Opt"),
        ("Erebor Flamesmith", "Opt"),
        ("Kessig Flamebreather", "Opt"),
        ("Fiery Inscription", "Opt"),
        ("Teapot Slinger", "Colossal Dreadmaw"),
        ("Ingenious Artillerist", "Mind Stone"),
        ("Cliffhaven Vampire", "Inspiring Overseer"),
        ("Grim Guardian", "Wild Growth"),
        ("Bastion of Remembrance", "Wrath of God"),
        ("Zulaport Cutthroat", "Wrath of God"),
    ];
    for &(perm, spell) in table {
        let mut g = game4(false);
        put(&mut g, 0, perm);
        put(&mut g, 0, "Grizzly Bears");
        let before = life(&g);
        let c = hand(&mut g, 0, spell);
        cast_mode(&mut g, c, None, &mut first);
        let d = deltas(&before, &life(&g));
        assert!(d[1] > 0 && d[1] == d[2] && d[2] == d[3], "{perm}: {d:?}");
        if perm == "Zulaport Cutthroat" {
            assert_eq!(d[1], 2, "itself and the Bears that died with it (CR 603.10a)");
        }
    }
    // Activated: "{T}: This creature deals 1 damage to each opponent."
    for perm in ["Blisterspit Gremlin", "Thermo-Alchemist", "Unruly Catapult"] {
        let mut g = game4(false);
        let x = put(&mut g, 0, perm);
        let before = life(&g);
        act(&mut g, Action::Activate(x, 0));
        settle(&mut g, &mut first);
        assert_eq!(deltas(&before, &life(&g)), vec![0, 1, 1, 1], "{perm}");
    }
}

#[test]
fn kwain_asks_every_player_and_life_gain_locks_cover_every_opponent() {
    // Kwain: each player, in turn, may draw; each who drew gains 1. Archfiend of Despair and
    // Erebos: opponents can't gain life; Plague Drone: they lose it instead.
    for (perm, want) in [
        (None, -1),
        (Some("Archfiend of Despair"), 0),
        (Some("Erebos, God of the Dead"), 0),
        (Some("Plague Drone"), 1),
    ] {
        let mut g = game4(false);
        if let Some(perm) = perm {
            put(&mut g, 0, perm);
        }
        let kwain = put(&mut g, 0, "Kwain, Itinerant Meddler");
        let before = seats(&g);
        let lb = life(&g);
        act(&mut g, Action::Activate(kwain, 0));
        let mut asked = Vec::new();
        settle(&mut g, &mut |g: &Game| {
            if let Pending::Decide(p) = g.pending {
                asked.push(p);
            }
            Action::Yes
        });
        assert_eq!(asked, vec![0, 1, 2, 3], "{perm:?}");
        let d = deltas(&lb, &life(&g));
        assert_eq!(d, vec![-1, want, want, want], "{perm:?}");
        let after = seats(&g);
        for p in 0..4 {
            assert_eq!(after[p][1] - before[p][1], 1, "seat {p} drew");
        }
    }
}

#[test]
fn opponents_statics_apply_to_every_opponent() {
    // Grand Abolisher, Voice of Victory: no opponent can cast spells during your turn; Void
    // Winnower: even mana values; Brisela: mana value 3 or less.
    for (perm, spell) in [
        ("Grand Abolisher", "Opt"),
        ("Voice of Victory", "Opt"),
        ("Void Winnower", "Counterspell"),
    ] {
        let mut g = game4(false);
        put(&mut g, 0, perm);
        let mine = hand(&mut g, 0, "Mind Stone");
        let theirs: Vec<ObjId> = (1..4).map(|p| hand(&mut g, p, spell)).collect();
        act(&mut g, Action::Cast(mine));
        for (i, &c) in theirs.iter().enumerate() {
            let q = i + 1;
            while g.pending != Pending::Priority(q) {
                act(&mut g, Action::PassPriority);
            }
            let legal = g.legal_actions();
            assert!(
                !legal.iter().any(|a| matches!(a, Action::Cast(x) if *x == c)),
                "{perm}: seat {q}"
            );
        }
        settle(&mut g, &mut first);
    }
    // Maha: every opponent's creatures have base toughness 1; Malignus: half the highest
    // opponent's life; Jin-Gitaxias: every opponent's hand size is reduced.
    let mut g = game4(false);
    put(&mut g, 0, "Maha, Its Feathers Night");
    let bears: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let mine = put(&mut g, 0, "Grizzly Bears");
    for b in bears {
        assert_eq!(g.toughness(b), 1);
    }
    assert_eq!(g.toughness(mine), 2);
    let mut g = game4(false);
    g.players[2].life = 51;
    let m = put(&mut g, 0, "Malignus");
    assert_eq!(g.power(m), 26);
}

#[test]
fn opponents_wipes_take_every_opponents_permanents() {
    for card in ["Ruinous Ultimatum", "In Garruk's Wake", "Plague Wind"] {
        let mut g = game4(false);
        let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let mine = put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, card);
        cast_mode(&mut g, c, None, &mut first);
        for b in theirs {
            assert_eq!(g.obj(b).zone, Zone::Graveyard, "{card}");
        }
        assert_eq!(g.obj(mine).zone, Zone::Battlefield, "{card}");
    }
    // Vandalblast overloaded; Ajani, Strength of the Pride's 0.
    let mut g = game4(false);
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Mind Stone")).collect();
    let mine = put(&mut g, 0, "Mind Stone");
    let c = hand(&mut g, 0, "Vandalblast");
    act(&mut g, Action::CastKicked(c));
    settle(&mut g, &mut first);
    assert!(theirs.iter().all(|&x| g.obj(x).zone == Zone::Graveyard));
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    let mut g = game4(false);
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let ajani = put(&mut g, 0, "Ajani, Strength of the Pride");
    g.objects[ajani.0 as usize].loyalty = 5;
    g.players[0].life = 60;
    act(&mut g, Action::Loyalty(ajani, 2));
    settle(&mut g, &mut first);
    assert!(theirs.iter().all(|&x| g.obj(x).zone == Zone::Exile));
}

#[test]
fn edicts_make_each_opponent_sacrifice() {
    // (card, its mode, whether you sacrifice too)
    let table: &[(&str, Option<u8>, bool)] = &[
        ("Soul Shatter", None, false),
        ("Sheoldred's Edict", Some(0), false),
        ("Vona's Hunger", None, false),
        ("Kaya's Guile", Some(0), false),
        ("Szat's Will", Some(0), false),
        ("Gix's Command", Some(5), false),
        ("Sheoldred // The True Scriptures", None, false),
        ("Demon's Disciple", None, true),
        ("Plaguecrafter", None, true),
    ];
    for &(card, m, you) in table {
        let mut g = game4(false);
        for p in 0..4 {
            put(&mut g, p, "Grizzly Bears");
            put(&mut g, p, "Savannah Lions");
        }
        let before: Vec<usize> = (0..4).map(|p| creature_count(&g, p)).collect();
        let c = hand(&mut g, 0, card);
        let mut asked = Vec::new();
        cast_mode(&mut g, c, m, &mut record_asked(&mut asked));
        let after: Vec<usize> = (0..4).map(|p| creature_count(&g, p)).collect();
        for p in 1..4 {
            assert_eq!(before[p] - after[p], 1, "{card}: seat {p}");
        }
        let enters = i64::from(g.types_of(c).creature);
        let mine = after[0] as i64 - before[0] as i64;
        assert_eq!(mine, enters - i64::from(you), "{card}: you");
        let opp_asks: Vec<usize> = asked.iter().copied().filter(|&p| p != 0).collect();
        assert!(
            opp_asks.windows(2).all(|w| w[0] <= w[1]),
            "{card}: asked in turn order {asked:?}"
        );
    }
}

#[test]
fn target_player_cards_touch_only_the_target() {
    // (card, its mode, whether it's put onto the battlefield and activated / its loyalty ability)
    // Seat 3 is the target each time; seats 1 and 2 must be untouched.
    enum How {
        Cast(Option<u8>),
        CastX(u8),
        Activate(usize),
    }
    let table: &[(&str, How)] = &[
        ("Stroke of Genius", How::CastX(2)),
        ("Malik, Grim Manipulator", How::Cast(None)),
        ("Secret Rendezvous", How::Cast(None)),
        ("Sphinx of Enlightenment", How::Cast(None)),
        ("Aggressive Negotiations", How::Cast(None)),
        ("Severance Priest", How::Cast(None)),
        ("Wail of War", How::Cast(Some(0))),
        ("Bribery", How::Cast(None)),
        ("Rite of Renewal", How::Cast(None)),
        ("Echocasting Symposium", How::Cast(None)),
        ("Verdant Command", How::Cast(Some(2))),
        ("Rootcast Apprenticeship", How::Cast(Some(19))),
        ("Loran of the Third Path", How::Activate(0)),
    ];
    for (card, how) in table {
        let mut g = game4(false);
        for p in 0..4 {
            put(&mut g, p, "Grizzly Bears");
            put(&mut g, p, "Mind Stone");
            put(&mut g, p, "Savannah Lions");
            hand(&mut g, p, "Opt");
            hand(&mut g, p, "Grizzly Bears");
            grave(&mut g, p, "Savannah Lions");
            g.add_card(p, cid("Grizzly Bears"), Zone::Library);
        }
        let before = seats(&g);
        match *how {
            How::Cast(m) => {
                let c = hand(&mut g, 0, card);
                cast_mode(&mut g, c, m, &mut target_seat(3));
            }
            How::CastX(x) => {
                let c = hand(&mut g, 0, card);
                act(&mut g, Action::CastX(c, x));
                settle(&mut g, &mut target_seat(3));
            }
            How::Activate(n) => {
                let c = put(&mut g, 0, card);
                act(&mut g, Action::Activate(c, n));
                settle(&mut g, &mut target_seat(3));
            }
        }
        let after = seats(&g);
        assert_eq!(after[1], before[1], "{card}: seat 1");
        assert_eq!(after[2], before[2], "{card}: seat 2");
        assert_ne!(after[3], before[3], "{card}: seat 3, the target");
    }
    // Walk the Aeons: the target takes the extra turn.
    let mut g = game4(false);
    let c = hand(&mut g, 0, "Walk the Aeons");
    cast_mode(&mut g, c, None, &mut target_seat(3));
    assert_eq!(g.extra_turns, vec![3]);
    // Bojuka Bog: only the target's graveyard.
    let mut g = game4(false);
    for p in 1..4 {
        grave(&mut g, p, "Savannah Lions");
    }
    g.players[0].lands_played = 0;
    let bog = hand(&mut g, 0, "Bojuka Bog");
    act(&mut g, Action::PlayLand(bog));
    settle(&mut g, &mut target_seat(3));
    let gy: Vec<usize> = (1..4).map(|p| g.players[p].graveyard.len()).collect();
    assert_eq!(gy, vec![1, 1, 0]);
}

#[test]
fn that_player_pays_for_rhystic_study_and_friends() {
    // Seat 2 casts Opt (a noncreature spell; it draws) on seat 0's turn: Esper Sentinel, Mystic
    // Remora, Rhystic Study and Smothering Tithe ask seat 2 to pay; Steelburr Champion and Sunscorch
    // Regent grow.
    let mut g = game4(false);
    for perm in [
        "Esper Sentinel",
        "Mystic Remora",
        "Rhystic Study",
        "Smothering Tithe",
    ] {
        put(&mut g, 0, perm);
    }
    let growers: Vec<ObjId> = ["Steelburr Champion", "Sunscorch Regent"]
        .iter()
        .map(|n| put(&mut g, 0, n))
        .collect();
    let powers: Vec<i32> = growers.iter().map(|&c| g.power(c)).collect();
    let opt = hand(&mut g, 2, "Opt");
    let mine = hand(&mut g, 0, "Mind Stone");
    act(&mut g, Action::Cast(mine));
    while g.pending != Pending::Priority(2) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(opt));
    let mut payers = Vec::new();
    settle(&mut g, &mut |g: &Game| match (&g.pending, &g.decision) {
        (Pending::Decide(p), Some(Decision::PayToStop { .. })) => {
            payers.push(*p);
            Action::No
        }
        _ => first(g),
    });
    assert!(payers.len() >= 4, "{payers:?}");
    assert!(
        payers.iter().all(|&p| p == 2),
        "only the caster is asked to pay: {payers:?}"
    );
    for (i, &c) in growers.iter().enumerate() {
        assert!(g.power(c) > powers[i], "grower {i}");
    }
}

#[test]
fn each_player_choices_go_round_the_table() {
    // Rankle, Master of Pranks (each player discards) and Rankle and Torbran (each player creates a
    // Treasure), dealing combat damage to seat 1.
    for (card, hand_change, field_change) in
        [("Rankle, Master of Pranks", -1, 0), ("Rankle and Torbran", 0, 1)]
    {
        let mut g = game4(true);
        tap_all_creatures(&mut g);
        for p in 0..4 {
            hand(&mut g, p, "Plains");
        }
        let r = put(&mut g, 0, card);
        let before = seats(&g);
        attack(&mut g, &[(r, 1)], &mut first);
        let after = seats(&g);
        for p in 0..4 {
            assert_eq!(after[p][1] - before[p][1], hand_change, "{card}: seat {p} hand");
            assert_eq!(
                after[p][4] - before[p][4],
                field_change,
                "{card}: seat {p} permanents"
            );
        }
    }
    // Selvala, Explorer Returned: each player draws; Selvala's Stampede: each player votes.
    let mut g = game4(false);
    let s = put(&mut g, 0, "Selvala, Explorer Returned");
    let before = seats(&g);
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g, &mut first);
    let after = seats(&g);
    assert!((0..4).all(|p| after[p][1] - before[p][1] == 1));
    let mut g = game4(false);
    let c = hand(&mut g, 0, "Selvala's Stampede");
    act(&mut g, Action::Cast(c));
    let mut voters = Vec::new();
    settle(&mut g, &mut |g: &Game| {
        if let (Pending::Decide(p), Some(Decision::WildOrFreeVote { .. })) = (&g.pending, &g.decision) {
            voters.push(*p);
        }
        first(g)
    });
    assert_eq!(voters, vec![0, 1, 2, 3]);
    // Make an Example: each opponent separates; the caster picks each pile.
    let mut g = game4(false);
    for p in 1..4 {
        put(&mut g, p, "Grizzly Bears");
        put(&mut g, p, "Savannah Lions");
    }
    let c = hand(&mut g, 0, "Make an Example");
    act(&mut g, Action::Cast(c));
    let mut who = Vec::new();
    settle(&mut g, &mut |g: &Game| {
        match (&g.pending, &g.decision) {
            (Pending::Decide(p), Some(Decision::CreaturePiles { .. })) => who.push(("separate", *p)),
            (Pending::Decide(p), Some(Decision::SacrificePile { .. })) => who.push(("pick", *p)),
            _ => {}
        }
        first(g)
    });
    let separators: Vec<usize> = who.iter().filter(|w| w.0 == "separate").map(|w| w.1).collect();
    let mut seps = separators.clone();
    seps.dedup();
    assert_eq!(seps, vec![1, 2, 3]);
    assert!(who.iter().filter(|w| w.0 == "pick").all(|w| w.1 == 0));
    assert_eq!(who.iter().filter(|w| w.0 == "pick").count(), 3);
    // Tempt with Discovery: each opponent is offered in turn.
    let mut g = game4(false);
    let c = hand(&mut g, 0, "Tempt with Discovery");
    act(&mut g, Action::Cast(c));
    let mut offered = Vec::new();
    settle(&mut g, &mut |g: &Game| {
        if let (Pending::Decide(p), Some(Decision::TemptOffer)) = (&g.pending, &g.decision) {
            offered.push(*p);
            return Action::No;
        }
        first(g)
    });
    assert_eq!(offered, vec![1, 2, 3]);
}

#[test]
fn defending_player_triggers_hit_the_player_attacked() {
    // Master of Cruelties: that player's life becomes 1. Ulamog: defending player exiles twenty.
    // Mr. Foxglove: draws up to the defending player's hand. Gisa's Favorite Shovel: defending
    // player sacrifices. All attacking seat 2.
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let m = put(&mut g, 0, "Master of Cruelties");
    attack(&mut g, &[(m, 2)], &mut first);
    assert_eq!(life(&g), vec![40, 40, 1, 40]);

    let mut g = game4(true);
    tap_all_creatures(&mut g);
    for _ in 0..30 {
        for p in 1..4 {
            g.add_card(p, cid("Plains"), Zone::Library);
        }
    }
    let u = put(&mut g, 0, "Ulamog, the Ceaseless Hunger");
    let before = seats(&g);
    attack(&mut g, &[(u, 2)], &mut first);
    let after = seats(&g);
    let lib: Vec<i64> = (1..4).map(|p| before[p][2] - after[p][2]).collect();
    assert_eq!(lib, vec![0, 20, 0]);

    let mut g = game4(true);
    tap_all_creatures(&mut g);
    for _ in 0..5 {
        hand(&mut g, 2, "Plains");
    }
    let f = put(&mut g, 0, "Mr. Foxglove");
    let h0 = g.players[0].hand.len();
    let want = g.players[2].hand.len() - h0;
    attack(&mut g, &[(f, 2)], &mut first);
    assert_eq!(g.players[0].hand.len(), h0 + want);

    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let bears: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    for &b in &bears {
        g.objects[b.0 as usize].tapped = true;
    }
    let a = put(&mut g, 0, "Savannah Lions");
    let shovel = put(&mut g, 0, "Gisa's Favorite Shovel");
    let zcc = g.obj(a).zcc;
    g.objects[shovel.0 as usize].attached_to = Some((a, zcc));
    attack(&mut g, &[(a, 2)], &mut first);
    let gone: Vec<bool> = bears.iter().map(|&b| g.obj(b).zone == Zone::Graveyard).collect();
    assert_eq!(gone, vec![false, true, false]);
}

#[test]
fn coveted_jewel_goes_to_the_player_who_attacked_its_controller() {
    // Seat 1's turn: seat 1 attacks seat 2 (who has the Jewel) and seat 3 (who has one too, but
    // a blocker stops it). Seat 2's Jewel goes to seat 1; seat 3's stays.
    let mut g = game4_turn(true, 1);
    tap_all_creatures(&mut g);
    let j2 = put(&mut g, 2, "Coveted Jewel");
    let j3 = put(&mut g, 3, "Coveted Jewel");
    let a = put(&mut g, 1, "Grizzly Bears");
    let h = g.players[1].hand.len();
    attack(&mut g, &[(a, 2)], &mut first);
    assert_eq!(g.obj(j2).controller, 1);
    assert_eq!(g.obj(j3).controller, 3);
    assert_eq!(g.players[1].hand.len(), h + 3);
}

#[test]
fn scurry_of_squirrels_offers_a_copy_for_each_other_opponent() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let s = put(&mut g, 0, "Scurry of Squirrels");
    declare(&mut g, &[(s, 1)]);
    let mut asks = Vec::new();
    settle(&mut g, &mut |g: &Game| {
        if let Some(Decision::MyriadCopy { to, .. }) = &g.decision {
            asks.push(*to);
            return Action::Yes;
        }
        first(g)
    });
    asks.sort();
    assert_eq!(asks, vec![2, 2, 3, 3], "myriad twice, for seats 2 and 3");
}

#[test]
fn damage_to_players_scales_for_every_opponent() {
    // Squall Line: X to each player. Gisela and Bloodletter: double to any opponent.
    let mut g = game4(false);
    let before = life(&g);
    let c = hand(&mut g, 0, "Squall Line");
    act(&mut g, Action::CastX(c, 2));
    settle(&mut g, &mut first);
    assert_eq!(deltas(&before, &life(&g)), vec![2, 2, 2, 2]);
    for perm in ["Gisela, Blade of Goldnight", "Bloodletter of Aclazotz"] {
        let mut g = game4(false);
        put(&mut g, 0, perm);
        let before = life(&g);
        for q in [2, 3] {
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            act(&mut g, Action::Cast(bolt));
            act(&mut g, Action::Target(Target::Player(q)));
            settle(&mut g, &mut first);
        }
        assert_eq!(deltas(&before, &life(&g)), vec![0, 0, 6, 6], "{perm}");
    }
}

#[test]
fn lord_of_the_void_exiles_the_damaged_players_library() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    for _ in 0..10 {
        for p in 1..4 {
            g.add_card(p, cid("Grizzly Bears"), Zone::Library);
        }
    }
    let lord = put(&mut g, 0, "Lord of the Void");
    let before = seats(&g);
    attack(&mut g, &[(lord, 3)], &mut first);
    let after = seats(&g);
    let lib: Vec<i64> = (1..4).map(|p| before[p][2] - after[p][2]).collect();
    assert_eq!(lib, vec![0, 0, 7]);
}

#[test]
fn bloodthirster_may_attack_another_player_in_the_additional_combat() {
    let mut g = game4(true);
    tap_all_creatures(&mut g);
    let b = put(&mut g, 0, "Bloodthirster");
    declare(&mut g, &[(b, 1)]);
    for _ in 0..200 {
        if g.pending == Pending::DeclareAttackers(0) {
            break;
        }
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::ChooseTarget(_) | Pending::Decide(_) => first(&g),
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::AttackPlayer(b, 1)),
        "not the player it attacked"
    );
    assert!(legal.contains(&Action::AttackPlayer(b, 2)));
}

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

/// Correct at N seats per review (each uses phase 1b/1c's seat helpers: each opponent, APNAP
/// chains, the caster's opponents, the trigger's player, target players): each one is cast (or put
/// onto the battlefield and every ability used) by seat 0 at a 4-seat table with creatures, cards
/// in hand and graveyards everywhere, then a full round of four turns is played with seeded random
/// answers and attacks, under both combat models. Any two-seat assumption (`the_opponent` with
/// four live players, seat indexing `% 2`) panics in this debug build.
const ROUND_CARDS: &[&str] = &[
    "Cephalid Coliseum",
    "Gluttonous Hellkite",
    "Horn of Greed",
    "Kozilek's Command",
    "Mythos of Snapdax",
    "Paradox Haze",
    "Chatterfang, Squirrel General",
    "Rites of Flourishing",
    "Aegis Sculptor",
    "Glacierwood Siege",
    "Veteran Ice Climber",
    "Lolth, Spider Queen",
    "Ob Nixilis Reignited",
    "Professor Dellian Fel",
    "Sedgemoor Witch",
    "Geth, Lord of the Vault",
    "Agent of the Iron Throne",
    "Bolas's Citadel",
    "Dauthi Voidwalker",
    "Glen Elendra's Answer",
    "Jin-Gitaxias, Core Augur",
    "Kogla and Yidaro",
    "Monument to Endurance",
    "Narset, Parter of Veils",
    "Reckless Handling",
    "Sheltered by Ghosts",
    "Sigarda, Host of Herons",
    "Tectonic Edge",
    "Teferi, Master of Time",
    "Valgavoth, Terror Eater",
    "Binding the Old Gods",
    "Exotic Orchard",
    "Fellwar Stone",
    "Loyal Warhound",
    "Mangara, the Diplomat",
    "Perch Protection",
    "Pollywog Prodigy",
    "Riot Control",
    "Shield Broker",
    "Barrensteppe Siege",
    "Emergent Ultimatum",
    "Surrak, Elusive Hunter",
    "Unsparing Boltcaster",
    "Ureni, the Song Unending",
    "Boom // Bust",
    "Bridgeworks Battle // Tanglespan Bridgeworks",
    "Eternal Scourge",
    "Hagra Mauling // Hagra Broodpit",
    "Grave Betrayal",
    "Myojin of Night's Reach",
    "Realms Uncharted",
    "Brisela, Voice of Nightmares",
    "From the Catacombs",
    "Imoen, Mystic Trickster",
    "Safana, Calimport Cutthroat",
    "White Plume Adventurer",
];

fn play_round(g: &mut Game, card: &str, rng: &mut Lcg) {
    let mut used: Vec<Action> = Vec::new();
    for _ in 0..6000 {
        if g.is_over() || g.turn >= 7 {
            return;
        }
        let legal = g.legal_actions();
        assert!(!legal.is_empty(), "{card}: no legal action at {:?}", g.pending);
        if let (Pending::Decide(p), Some(Decision::ChooseOpponent { .. })) = (&g.pending, &g.decision) {
            for a in &legal {
                assert!(
                    !matches!(a, Action::ChoosePlayer(q) if q == p),
                    "{card}: offered yourself"
                );
            }
        }
        let a = match g.pending {
            Pending::Priority(0) => legal
                .iter()
                .copied()
                .find(|a| {
                    matches!(
                        a,
                        Action::Cast(_)
                            | Action::CastX(..)
                            | Action::CastModal(..)
                            | Action::Activate(..)
                            | Action::Loyalty(..)
                            | Action::PlayLand(_)
                    ) && !used.contains(a)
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
    for (i, &card) in ROUND_CARDS.iter().enumerate() {
        for multi_combat in [false, true] {
            let mut g = game4(multi_combat);
            for p in 0..4 {
                put(&mut g, p, "Grizzly Bears");
                put(&mut g, p, "Mind Stone");
                hand(&mut g, p, "Lightning Bolt");
                hand(&mut g, p, "Opt");
                hand(&mut g, p, "Plains");
                grave(&mut g, p, "Savannah Lions");
                grave(&mut g, p, "Shock");
                for _ in 0..10 {
                    g.add_card(p, cid("Grizzly Bears"), Zone::Library);
                }
            }
            let c = hand(&mut g, 0, card);
            let castable = g.legal_actions().iter().any(|a| {
                matches!(a, Action::Cast(x) | Action::CastX(x, _) | Action::CastModal(x, _) | Action::PlayLand(x) if *x == c)
            });
            if !castable {
                // Not castable now (no mana for it): on the battlefield instead.
                g.players[0].hand.retain(|&x| x != c);
                g.objects[c.0 as usize].zone = Zone::Exile;
                let x = put(&mut g, 0, card);
                g.objects[x.0 as usize].loyalty = g.objects[x.0 as usize].loyalty.max(8);
            }
            let mut rng = Lcg(i as u64 * 2 + multi_combat as u64);
            play_round(&mut g, card, &mut rng);
        }
    }
}
