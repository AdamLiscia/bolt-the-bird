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
