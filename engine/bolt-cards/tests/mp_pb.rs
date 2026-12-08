//! Multiplayer phase 2, lane PB: each of the lane's cards whose text mentions opponents or players,
//! in a 4-seat Commander game on the CMD pool: who is hit, who chooses, who is asked.
#![allow(dead_code, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A 4-seat Commander game on the CMD pool (99 Plains each, 40 life), at seat 0's first main phase
/// on turn 3. Every seat has 5 of each basic land. `multi_combat` (per-attacker combat) is on.
fn game4() -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![&plains; 4];
    let (a, b) = ([cid("Bello, Bard of the Brambles")], [cid("Ms. Bumbleflower")]);
    let cms: Vec<&[usize]> = vec![&a, &b, &a, &b];
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; bolt_core::game::MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cms, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = true;
    for p in 0..4 {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    to_main1(&mut g, 3, 0);
    g
}

fn to_main1(g: &mut Game, turn: u32, active: usize) {
    g.start_turn(turn, active);
    while g.step != Step::Main1 || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        drive(g, &mut [].iter());
    }
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

/// A creature for `p` that can attack this turn.
fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn life(g: &Game) -> [i32; 4] {
    std::array::from_fn(|p| g.players[p].life)
}

fn hands(g: &Game) -> [usize; 4] {
    std::array::from_fn(|p| g.players[p].hand.len())
}

/// One step of the game with no choice of ours: passes priority, declares no attacks and no
/// blocks; a decision or target takes the next `(player, action)` answer, which must be asked of
/// that player.
fn drive(g: &mut Game, answers: &mut std::slice::Iter<(usize, Action)>) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        Pending::Discard(_) => g.legal_actions()[0], // cleanup: down to the hand size
        Pending::Decide(p) | Pending::ChooseTarget(p) => {
            let &(who, a) = answers.next().unwrap_or_else(|| {
                panic!("no answer for seat {p}: {:?} {:?}", g.decision, g.legal_actions())
            });
            assert_eq!(p, who, "asked seat {p} ({:?}), expected seat {who}", g.decision);
            a
        }
        ref other => panic!("unexpected {other:?}"),
    };
    act(g, a);
}

/// Passes (answering as `drive`) until the stack is empty and nothing is being decided.
fn settle(g: &mut Game, answers: &[(usize, Action)]) {
    let mut it = answers.iter();
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_))
    {
        drive(g, &mut it);
    }
    assert!(it.next().is_none(), "unused answers");
}

/// `p` acts with `a` (casting, activating), with `targets`, then everything resolves.
fn play(g: &mut Game, a: Action, targets: &[Target], answers: &[(usize, Action)]) {
    act(g, a);
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g, answers);
}

/// Passes priority (seat after seat) until `p` has priority with an empty stack, answering as
/// `drive`.
fn priority_to(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) || !g.items.is_empty() {
        drive(g, &mut [].iter());
    }
}

/// From the active player's main phase: to their declaration of attackers, declares `attacks`,
/// then plays the combat out (no blocks), answering decisions from `answers`. Stops at the
/// second main phase.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], answers: &[(usize, Action)]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &(c, q) in attacks {
        act(g, Action::AttackPlayer(c, q));
    }
    act(g, Action::FinishAttacks);
    let mut it = answers.iter();
    while g.step != Step::Main2 {
        drive(g, &mut it);
    }
    assert!(it.next().is_none(), "unused answers");
}

fn obj(id: ObjId) -> Target {
    Target::Object(id)
}

fn opp(q: usize) -> Action {
    Action::ChoosePlayer(q)
}

// ---- "that player": the trigger is about one opponent ----

#[test]
fn draw_punishers_hit_only_the_opponent_who_drew() {
    // Fate Unraveler, Underworld Dreams, Ob Nixilis: 1 damage to the player who drew, not to each
    // opponent. Consecrated Sphinx: its controller may draw two (asked once per draw).
    let mut g = game4();
    put(&mut g, 0, "Fate Unraveler");
    put(&mut g, 0, "Underworld Dreams");
    let ob = hand(&mut g, 0, "Ob Nixilis, the Hate-Twisted");
    play(&mut g, Action::Cast(ob), &[], &[]);
    put(&mut g, 1, "Consecrated Sphinx");
    let before = life(&g);
    let h1 = g.players[1].hand.len();
    // Seat 2's draw step: only seat 2 drew.
    g.start_turn(4, 2);
    let mut it = [(1, Action::Yes)].iter();
    while g.step != Step::Main1 || !g.items.is_empty() || !g.triggered.is_empty() {
        drive(&mut g, &mut it);
    }
    let now = life(&g);
    assert_eq!(now[2], before[2] - 3, "three pings to the player who drew");
    assert_eq!(now[3], before[3], "the other opponents aren't hit");
    assert_eq!(
        g.players[1].hand.len(),
        h1 + 2,
        "Consecrated Sphinx: seat 1 drew two"
    );
    assert_eq!(
        now[1],
        before[1] - 6,
        "and seat 1 is punished for those two draws"
    );
}

#[test]
fn cindervines_and_silence_hit_the_caster_only() {
    // Cindervines: 1 damage to the opponent who cast the noncreature spell. Silence: the caster's
    // opponents (every other seat) can't cast spells this turn.
    let mut g = game4();
    put(&mut g, 0, "Cindervines");
    let silence = hand(&mut g, 2, "Silence");
    let before = life(&g);
    priority_to(&mut g, 0);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority); // seat 1
    play(&mut g, Action::Cast(silence), &[], &[]);
    let now = life(&g);
    assert_eq!(now[2], before[2] - 1);
    assert_eq!((now[0], now[1], now[3]), (before[0], before[1], before[3]));
    for q in [0, 1, 3] {
        let c = hand(&mut g, q, "Silence");
        priority_to(&mut g, q);
        assert!(
            !g.legal_actions().contains(&Action::Cast(c)),
            "seat {q} is silenced"
        );
    }
    let mine = hand(&mut g, 2, "Blossoming Defense");
    put(&mut g, 2, "Grizzly Bears");
    priority_to(&mut g, 2);
    assert!(
        g.legal_actions().contains(&Action::Cast(mine)),
        "the caster isn't"
    );
}

#[test]
fn lilianas_caress_and_geier_reach_each_player_discards_in_turn() {
    // Geier Reach Sanitarium: each player draws, then discards (each chooses, in turn from you).
    // Liliana's Caress: 2 life from each opponent who discarded, once each.
    let mut g = game4();
    put(&mut g, 0, "Liliana's Caress");
    let geier = put(&mut g, 0, "Geier Reach Sanitarium");
    for p in 0..4 {
        hand(&mut g, p, "Plains");
    }
    let before = life(&g);
    act(&mut g, Action::Activate(geier, 0));
    // Draws, then each discards: you, then seats 1, 2, 3 in turn order.
    let mut asked = Vec::new();
    while !g.items.is_empty() || matches!(g.pending, Pending::Decide(_)) {
        if let Pending::Decide(p) = g.pending {
            asked.push(p);
            let pick = g.legal_actions()[0];
            act(&mut g, pick);
        } else {
            act(&mut g, Action::PassPriority);
        }
    }
    assert_eq!(asked, vec![0, 1, 2, 3]);
    let now = life(&g);
    assert_eq!(now[0], before[0]);
    for q in 1..4 {
        assert_eq!(now[q], before[q] - 2, "seat {q} loses 2 once");
    }
}

#[test]
fn emissary_and_sword_punish_the_player_they_hit() {
    // Emissary of Despair: the player it hit loses 1 per artifact they control. Sword of Feast and
    // Famine: the player it hit discards; you untap your lands.
    let mut g = game4();
    let e = ready(&mut g, 0, "Emissary of Despair");
    let bear = ready(&mut g, 0, "Grizzly Bears");
    let sword = put(&mut g, 0, "Sword of Feast and Famine");
    play(&mut g, Action::Activate(sword, 0), &[obj(bear)], &[]);
    for q in 1..4 {
        put(&mut g, q, "Sol Ring");
        put(&mut g, q, "Sol Ring");
        hand(&mut g, q, "Plains");
    }
    let (before, h) = (life(&g), hands(&g));
    let card = g.players[3].hand[0];
    attack(&mut g, &[(e, 2), (bear, 3)], &[(3, Action::Discard(card))]);
    let now = life(&g);
    assert_eq!(
        now[2],
        before[2] - 2 - 2,
        "2 combat damage, then 1 per artifact (2)"
    );
    assert_eq!(now[1], before[1], "seat 1 wasn't hit");
    assert_eq!(now[3], before[3] - 4, "the Sword's bearer: 4 combat damage");
    assert_eq!(
        g.players[3].hand.len(),
        h[3] - 1,
        "the player the Sword hit discards"
    );
    assert_eq!((g.players[1].hand.len(), g.players[2].hand.len()), (h[1], h[2]));
}

// ---- new pieces for more than two players ----

#[test]
fn mob_verdict_counts_each_players_vote() {
    // Secret council: each player votes for another player, you first, then in turn order.
    let mut g = game4();
    let bears: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
    let verdict = hand(&mut g, 0, "Mob Verdict");
    let (before, h0) = (life(&g), g.players[0].hand.len());
    play(
        &mut g,
        Action::Cast(verdict),
        &[],
        &[(0, opp(1)), (1, opp(0)), (2, opp(1)), (3, opp(1))],
    );
    let now = life(&g);
    assert_eq!(now[1], before[1] - 6, "three votes: 6 damage");
    assert_eq!(
        g.obj(bears[0]).zone,
        Zone::Graveyard,
        "and 6 to each of their creatures"
    );
    assert_eq!((now[2], now[3]), (before[2], before[3]), "no votes, no damage");
    assert_eq!(g.obj(bears[1]).zone, Zone::Battlefield);
    assert_eq!(g.players[0].hand.len(), h0 - 1 + 1, "one vote for you: a card");
}

#[test]
fn anya_grows_for_each_opponent_below_half() {
    let mut g = game4();
    let anya = put(&mut g, 0, "Anya, Merciless Angel");
    let base = g.power(anya);
    g.players[1].life = 19;
    assert_eq!(g.power(anya), base + 3);
    g.players[2].life = 10;
    assert_eq!(g.power(anya), base + 6, "+3/+3 for each opponent below half");
    assert!(g.keywords(anya).has(bolt_core::Keywords::INDESTRUCTIBLE));
}

#[test]
fn frontier_warmonger_gives_menace_to_creatures_attacking_its_opponents() {
    let mut g = game4();
    put(&mut g, 1, "Frontier Warmonger");
    let a = ready(&mut g, 0, "Grizzly Bears");
    let b = ready(&mut g, 0, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(a, 2));
    act(&mut g, Action::AttackPlayer(b, 1));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g, &[]);
    let menace = bolt_core::Keywords::MENACE;
    assert!(g.keywords(a).has(menace), "attacking seat 1's opponent");
    assert!(!g.keywords(b).has(menace), "attacking seat 1 itself");
}

#[test]
fn edric_and_nelly_reward_creatures_hitting_your_opponents() {
    // Edric (seat 1): seat 0's creature hit seat 2, one of seat 1's opponents: seat 0 may draw.
    // Nelly Borca (seat 3): seat 0's creatures hit one of seat 3's opponents: seats 3 and 0 draw.
    let mut g = game4();
    put(&mut g, 1, "Edric, Spymaster of Trest");
    put(&mut g, 3, "Nelly Borca, Impulsive Accuser");
    let a = ready(&mut g, 0, "Grizzly Bears");
    let h = hands(&g);
    attack(&mut g, &[(a, 2)], &[(0, Action::Yes)]);
    let now = hands(&g);
    assert_eq!(now[0], h[0] + 2, "Edric's draw and Nelly's");
    assert_eq!((now[1], now[2], now[3]), (h[1], h[2], h[3] + 1));
}

#[test]
fn edric_and_nelly_ignore_creatures_hitting_you() {
    let mut g = game4();
    put(&mut g, 1, "Edric, Spymaster of Trest");
    put(&mut g, 1, "Nelly Borca, Impulsive Accuser");
    let a = ready(&mut g, 0, "Grizzly Bears");
    let h = hands(&g);
    attack(&mut g, &[(a, 1)], &[]);
    assert_eq!(hands(&g), h);
}

#[test]
fn super_state_hits_each_other_opponent() {
    let mut g = game4();
    let bear = ready(&mut g, 0, "Grizzly Bears");
    let ss = hand(&mut g, 0, "Super State");
    play(&mut g, Action::Cast(ss), &[obj(bear)], &[]);
    let before = life(&g);
    attack(&mut g, &[(bear, 1)], &[]);
    let now = life(&g);
    assert_eq!(now[1], before[1] - 9, "the 9/9 hit seat 1");
    assert_eq!(
        (now[2], now[3]),
        (before[2] - 9, before[3] - 9),
        "and each other opponent"
    );
    assert_eq!(now[0], before[0]);
}

#[test]
fn citadel_siege_dragons_taps_only_the_active_players_creature() {
    let mut g = game4();
    let siege = put(&mut g, 0, "Citadel Siege");
    g.objects[siege.0 as usize].chosen_mode = Some(1); // Dragons
    let mine = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 3, "Grizzly Bears");
    to_main1(&mut g, 4, 2);
    act(&mut g, Action::PassPriority); // seat 2 to combat
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(obj(mine))));
    assert!(
        !legal.contains(&Action::Target(obj(other))),
        "only seat 2's creatures"
    );
    act(&mut g, Action::Target(obj(mine)));
    settle(&mut g, &[]);
    assert!(g.obj(mine).tapped);
}

#[test]
fn stalking_leonin_chooses_an_opponent_and_exiles_only_their_attacker() {
    let mut g = game4();
    let leonin = hand(&mut g, 0, "Stalking Leonin");
    play(&mut g, Action::Cast(leonin), &[], &[(0, opp(2))]);
    let a = ready(&mut g, 2, "Grizzly Bears");
    let b = ready(&mut g, 2, "Grizzly Bears");
    to_main1(&mut g, 4, 2);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(a, 0));
    act(&mut g, Action::AttackPlayer(b, 1));
    act(&mut g, Action::FinishAttacks);
    priority_to(&mut g, 0);
    act(&mut g, Action::Activate(leonin, 0));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(obj(a))), "attacking you");
    assert!(!legal.contains(&Action::Target(obj(b))), "attacking someone else");
    act(&mut g, Action::Target(obj(a)));
    settle(&mut g, &[]);
    assert_eq!(g.obj(a).zone, Zone::Exile, "the chosen player's attacker");
}

#[test]
fn stalking_leonin_spares_an_attacker_of_another_opponent() {
    let mut g = game4();
    let leonin = hand(&mut g, 0, "Stalking Leonin");
    play(&mut g, Action::Cast(leonin), &[], &[(0, opp(3))]);
    let a = ready(&mut g, 2, "Grizzly Bears");
    to_main1(&mut g, 4, 2);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(a, 0));
    act(&mut g, Action::FinishAttacks);
    priority_to(&mut g, 0);
    play(&mut g, Action::Activate(leonin, 0), &[obj(a)], &[]);
    assert_eq!(g.obj(a).zone, Zone::Battlefield, "seat 3 was chosen, not seat 2");
}

#[test]
fn hot_pursuit_steals_goaded_creatures_once_two_players_lost() {
    let mut g = game4();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[theirs.0 as usize].tapped = true;
    let hp = hand(&mut g, 0, "Hot Pursuit");
    play(&mut g, Action::Cast(hp), &[], &[(0, Action::Target(obj(theirs)))]);
    assert!(g.is_goaded(theirs));
    g.concede(2);
    g.concede(3);
    assert_eq!(g.live_players(), 2);
    while g.step != Step::BeginCombat || !g.items.is_empty() || !g.triggered.is_empty() {
        drive(&mut g, &mut [].iter());
        if g.step == Step::BeginCombat && matches!(g.pending, Pending::Priority(_)) && g.items.is_empty() {
            break;
        }
    }
    assert_eq!(g.obj(theirs).controller, 0, "gained control");
    assert!(!g.obj(theirs).tapped, "untapped");
    assert!(g.keywords(theirs).has(bolt_core::Keywords::HASTE));
}

#[test]
fn hot_pursuit_waits_for_two_players_to_lose() {
    let mut g = game4();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let hp = hand(&mut g, 0, "Hot Pursuit");
    play(&mut g, Action::Cast(hp), &[], &[(0, Action::Target(obj(theirs)))]);
    g.concede(2);
    while g.step != Step::Main2 {
        drive(&mut g, &mut [].iter());
    }
    assert_eq!(g.obj(theirs).controller, 1);
}

#[test]
fn scourge_of_the_throne_dethrones_the_player_it_attacks() {
    // Dethrone: the player it attacks has the most life (seat 2), not combat-lite's target.
    let mut g = game4();
    g.players[2].life = 50;
    let s = ready(&mut g, 0, "Scourge of the Throne");
    let p0 = g.power(s);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(s, 2));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g, &[]);
    assert_eq!(g.power(s), p0 + 1, "a +1/+1 counter");
}

#[test]
fn scourge_of_the_throne_doesnt_dethrone_a_player_without_the_most_life() {
    let mut g = game4();
    g.players[2].life = 50;
    let s = ready(&mut g, 0, "Scourge of the Throne");
    let p0 = g.power(s);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(s, 1));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g, &[]);
    assert_eq!(g.power(s), p0);
}

/// Passes until everything resolves; each decision or target takes the first legal answer.
/// Returns the seats asked, in order.
fn settle_auto(g: &mut Game) -> Vec<usize> {
    let mut asked = Vec::new();
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_))
    {
        match g.pending {
            Pending::Decide(p) | Pending::ChooseTarget(p) => {
                asked.push(p);
                let a = g.legal_actions()[0];
                act(g, a);
            }
            _ => drive(g, &mut [].iter()),
        }
    }
    asked
}

fn player(q: usize) -> Target {
    Target::Player(q)
}

/// Every opponent of seat 0 lost `n` since `before`.
#[track_caller]
fn each_opponent_lost(g: &Game, before: [i32; 4], n: i32) {
    for q in 1..4 {
        assert_eq!(g.players[q].life, before[q] - n, "seat {q}");
    }
}

// ---- "each opponent": every opponent, once each ----

#[test]
fn skirmish_rhino_and_epicure_drain_each_opponent() {
    let mut g = game4();
    put(&mut g, 0, "Epicure of Blood");
    let rhino = hand(&mut g, 0, "Skirmish Rhino");
    let before = life(&g);
    play(&mut g, Action::Cast(rhino), &[], &[]);
    each_opponent_lost(&g, before, 3);
    assert_eq!(g.players[0].life, before[0] + 2);
}

#[test]
fn flamer_and_papalymo_ping_each_opponent_end_the_festivities_hits_their_creatures() {
    let mut g = game4();
    put(&mut g, 0, "Exalted Flamer of Tzeentch");
    put(&mut g, 0, "Papalymo Totolymo");
    let mine = put(&mut g, 0, "Llanowar Elves");
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Llanowar Elves")).collect();
    let etf = hand(&mut g, 0, "End the Festivities");
    let before = life(&g);
    play(&mut g, Action::Cast(etf), &[], &[]);
    each_opponent_lost(&g, before, 3);
    assert_eq!(g.players[0].life, before[0] + 1);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    for c in theirs {
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
}

#[test]
fn tectonic_hazard_and_smash_to_dust_hit_every_opponents_creatures() {
    let mut g = game4();
    let mine = put(&mut g, 0, "Llanowar Elves");
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Llanowar Elves")).collect();
    let th = hand(&mut g, 0, "Tectonic Hazard");
    let before = life(&g);
    play(&mut g, Action::Cast(th), &[], &[]);
    each_opponent_lost(&g, before, 1);
    assert!(theirs.iter().all(|&c| g.obj(c).zone == Zone::Graveyard));
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Llanowar Elves")).collect();
    let smash = hand(&mut g, 0, "Smash to Dust");
    play(&mut g, Action::CastModal(smash, 2), &[], &[]);
    assert!(theirs.iter().all(|&c| g.obj(c).zone == Zone::Graveyard));
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
}

#[test]
fn debt_to_the_deathless_gains_what_every_opponent_lost() {
    let mut g = game4();
    let debt = hand(&mut g, 0, "Debt to the Deathless");
    let before = life(&g);
    play(&mut g, Action::CastX(debt, 2), &[], &[]);
    each_opponent_lost(&g, before, 4);
    assert_eq!(g.players[0].life, before[0] + 12);
}

#[test]
fn archfiend_of_ifnir_shrinks_every_opponents_creatures() {
    let mut g = game4();
    put(&mut g, 0, "Archfiend of Ifnir");
    let mine = put(&mut g, 0, "Llanowar Elves");
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Llanowar Elves")).collect();
    let card = hand(&mut g, 0, "Plains");
    let cycler = hand(&mut g, 0, "Archfiend of Ifnir");
    let _ = card;
    play(&mut g, Action::Activate(cycler, 0), &[], &[]);
    assert!(theirs.iter().all(|&c| g.obj(c).zone == Zone::Graveyard));
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
}

#[test]
fn blizzard_and_elesh_norn_weaken_every_opponents_creatures() {
    let mut g = game4();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
    let bb = hand(&mut g, 0, "Bewildering Blizzard");
    play(&mut g, Action::Cast(bb), &[], &[]);
    for &c in &theirs {
        assert_eq!(g.power(c), -1);
    }
    assert_eq!(g.power(mine), 2);
    let elves: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Llanowar Elves")).collect();
    put(&mut g, 0, "Elesh Norn, Grand Cenobite");
    settle(&mut g, &[]);
    act(&mut g, Action::PassPriority); // state-based actions
    assert!(elves.iter().all(|&c| g.obj(c).zone == Zone::Graveyard));
    assert_eq!(g.power(mine), 4);
}

#[test]
fn portal_to_phyrexia_asks_each_opponent_in_turn() {
    let mut g = game4();
    for q in 1..4 {
        for _ in 0..4 {
            put(&mut g, q, "Grizzly Bears");
        }
    }
    let portal = hand(&mut g, 0, "Portal to Phyrexia");
    act(&mut g, Action::Cast(portal));
    let asked = settle_auto(&mut g);
    let mut seats = asked.clone();
    seats.dedup();
    assert_eq!(seats, vec![1, 2, 3], "each opponent chooses, in turn order");
    for q in 1..4 {
        assert_eq!(g.creatures(q).count(), 1, "seat {q} sacrificed three");
    }
}

#[test]
fn master_of_the_feast_feeds_each_opponent() {
    let mut g = game4();
    put(&mut g, 0, "Master of the Feast");
    let h = hands(&g);
    to_main1(&mut g, 7, 0);
    let now = hands(&g);
    for q in 1..4 {
        assert_eq!(now[q], h[q] + 1, "seat {q}");
    }
}

#[test]
fn fleshbag_and_meathook_each_player_sacrifices() {
    // Fleshbag Marauder: you, then each opponent in turn, sacrifice a creature. The Meathook
    // Massacre: your creature died (each opponent loses 1); three of theirs (you gain 3).
    let mut g = game4();
    put(&mut g, 0, "The Meathook Massacre");
    for q in 1..4 {
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Llanowar Elves");
    }
    let fb = hand(&mut g, 0, "Fleshbag Marauder");
    let before = life(&g);
    act(&mut g, Action::Cast(fb));
    let asked = settle_auto(&mut g);
    assert_eq!(
        asked,
        vec![1, 2, 3],
        "you have only the Marauder; then each opponent in turn"
    );
    each_opponent_lost(&g, before, 1);
    assert_eq!(g.players[0].life, before[0] + 3);
    for q in 1..4 {
        assert_eq!(g.creatures(q).count(), 1);
    }
}

#[test]
fn accursed_marauder_asks_each_player_from_the_active_player() {
    let mut g = game4();
    for q in 0..4 {
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Llanowar Elves");
    }
    let am = hand(&mut g, 0, "Accursed Marauder");
    act(&mut g, Action::Cast(am));
    let asked = settle_auto(&mut g);
    assert_eq!(asked, vec![0, 1, 2, 3]);
    for q in 1..4 {
        assert_eq!(g.creatures(q).count(), 1);
    }
}

#[test]
fn gixian_puppeteer_and_temple_bell_each_player_draws() {
    let mut g = game4();
    put(&mut g, 0, "Gixian Puppeteer");
    let bell = put(&mut g, 0, "Temple Bell");
    let (before, h) = (life(&g), hands(&g));
    play(&mut g, Action::Activate(bell, 0), &[], &[]);
    let now = hands(&g);
    for q in 0..4 {
        assert_eq!(now[q], h[q] + 1, "Temple Bell: seat {q} draws");
    }
    each_opponent_lost(&g, before, 2);
    assert_eq!(g.players[0].life, before[0] + 2, "seat 0's second card this turn");
}

#[test]
fn mikokoro_and_skyscribing_each_player_draws() {
    let mut g = game4();
    let m = put(&mut g, 0, "Mikokoro, Center of the Sea");
    let h = hands(&g);
    play(&mut g, Action::Activate(m, 0), &[], &[]);
    let sky = hand(&mut g, 0, "Skyscribing");
    play(&mut g, Action::CastX(sky, 2), &[], &[]);
    let now = hands(&g);
    assert_eq!(now[0], h[0] + 3);
    for q in 1..4 {
        assert_eq!(now[q], h[q] + 3, "seat {q}");
    }
}

#[test]
fn sanctum_seeker_drains_each_opponent_when_a_vampire_attacks() {
    let mut g = game4();
    let s = ready(&mut g, 0, "Sanctum Seeker");
    let before = life(&g);
    attack(&mut g, &[(s, 1)], &[]);
    assert_eq!(g.players[1].life, before[1] - 1 - 3);
    for q in 2..4 {
        assert_eq!(g.players[q].life, before[q] - 1);
    }
    assert_eq!(g.players[0].life, before[0] + 1, "you gain 1 (not per opponent)");
}

#[test]
fn delta_bloodflies_drains_each_opponent() {
    let mut g = game4();
    let b = ready(&mut g, 0, "Delta Bloodflies");
    g.objects[b.0 as usize].counters = 1;
    let before = life(&g);
    attack(&mut g, &[(b, 2)], &[]);
    assert_eq!(g.players[1].life, before[1] - 1);
    assert_eq!(g.players[3].life, before[3] - 1);
    assert_eq!(g.players[2].life, before[2] - 1 - 2);
}

#[test]
fn the_scarab_god_drains_each_opponent_per_zombie() {
    let mut g = game4();
    put(&mut g, 0, "The Scarab God");
    put(&mut g, 0, "Fleshbag Marauder"); // a Zombie
    let before = life(&g);
    g.start_turn(7, 0);
    let mut it = [(0, Action::No)].iter();
    while g.step != Step::Main1 || !g.items.is_empty() || !g.triggered.is_empty() {
        match g.pending {
            Pending::Decide(_) => {
                let a = g.legal_actions()[0];
                act(&mut g, a);
            }
            _ => drive(&mut g, &mut it),
        }
    }
    each_opponent_lost(&g, before, 1);
}

#[test]
fn betor_halves_each_opponents_life() {
    let mut g = game4();
    put(&mut g, 0, "Betor, Kin to All");
    for _ in 0..6 {
        put(&mut g, 0, "Archon of Cruelty");
    }
    g.players[1].life = 21;
    let before = life(&g);
    while g.step != Step::End {
        drive(&mut g, &mut [].iter());
    }
    settle(&mut g, &[]);
    assert_eq!(g.players[1].life, 10, "half of 21, rounded up, is lost");
    assert_eq!(g.players[2].life, before[2] - 20);
    assert_eq!(g.players[3].life, before[3] - 20);
}

#[test]
fn professor_onyx_drains_and_edicts_each_opponent() {
    let mut g = game4();
    let onyx = hand(&mut g, 0, "Professor Onyx");
    play(&mut g, Action::Cast(onyx), &[], &[]);
    let th = hand(&mut g, 0, "Tectonic Hazard");
    let before = life(&g);
    play(&mut g, Action::Cast(th), &[], &[]);
    each_opponent_lost(&g, before, 3);
    for q in 1..4 {
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Archon of Cruelty");
    }
    act(&mut g, Action::Loyalty(onyx, 1));
    settle_auto(&mut g);
    for q in 1..4 {
        assert_eq!(
            g.creatures(q).count(),
            1,
            "seat {q} sacrificed its greatest power"
        );
        assert!(g.creatures(q).all(|c| g.def_of(c).name == "Grizzly Bears"));
    }
}

#[test]
fn professor_onyx_ultimate_asks_each_opponent_seven_times() {
    let mut g = game4();
    let onyx = hand(&mut g, 0, "Professor Onyx");
    play(&mut g, Action::Cast(onyx), &[], &[]);
    g.objects[onyx.0 as usize].loyalty = 9;
    let before = life(&g);
    act(&mut g, Action::Loyalty(onyx, 2));
    let mut asked = Vec::new();
    while !g.items.is_empty() || matches!(g.pending, Pending::Decide(_)) {
        if let Pending::Decide(p) = g.pending {
            asked.push(p);
            act(&mut g, Action::No);
        } else {
            act(&mut g, Action::PassPriority);
        }
    }
    for q in 1..4 {
        assert_eq!(
            asked.iter().filter(|&&s| s == q).count(),
            7,
            "seat {q}: {asked:?}"
        );
    }
    each_opponent_lost(&g, before, 21);
}

#[test]
fn tithe_drinker_extort_drains_each_opponent() {
    let mut g = game4();
    put(&mut g, 0, "Tithe Drinker");
    let th = hand(&mut g, 0, "Llanowar Elves");
    let before = life(&g);
    act(&mut g, Action::Cast(th));
    let mut it = [(0, Action::Yes)].iter();
    while !g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::Decide(_)) {
        drive(&mut g, &mut it);
    }
    each_opponent_lost(&g, before, 1);
    assert_eq!(g.players[0].life, before[0] + 3, "you gain the total lost");
}

#[test]
fn blind_obedience_taps_every_opponents_entering_creatures() {
    let mut g = game4();
    put(&mut g, 0, "Blind Obedience");
    to_main1(&mut g, 4, 2);
    let e = hand(&mut g, 2, "Llanowar Elves");
    play(&mut g, Action::Cast(e), &[], &[]);
    assert!(g.obj(e).tapped);
}

// ---- "target player" / "target opponent": real targets, any seat ----

#[test]
fn inspired_ultimatum_targets_any_player() {
    let mut g = game4();
    let iu = hand(&mut g, 0, "Inspired Ultimatum");
    let before = life(&g);
    play(&mut g, Action::Cast(iu), &[player(2), player(3)], &[]);
    let now = life(&g);
    assert_eq!(
        (now[1], now[2], now[3]),
        (before[1], before[2] + 5, before[3] - 5)
    );
}

#[test]
fn boros_charm_and_chandra_hit_the_targeted_player() {
    let mut g = game4();
    let bc = hand(&mut g, 0, "Boros Charm");
    let before = life(&g);
    play(&mut g, Action::CastModal(bc, 0), &[player(3)], &[]);
    let ch = hand(&mut g, 0, "Chandra, Dressed to Kill");
    play(&mut g, Action::Cast(ch), &[], &[]);
    play(&mut g, Action::Loyalty(ch, 0), &[player(2)], &[]);
    let now = life(&g);
    assert_eq!(
        (now[1], now[2], now[3]),
        (before[1], before[2] - 1, before[3] - 4)
    );
}

#[test]
fn damnable_pact_and_pact_of_the_serpent_hit_the_targeted_player() {
    let mut g = game4();
    let dp = hand(&mut g, 0, "Damnable Pact");
    let (before, h) = (life(&g), hands(&g));
    act(&mut g, Action::CastX(dp, 2));
    act(&mut g, Action::Target(player(2)));
    settle(&mut g, &[]);
    assert_eq!(g.players[2].life, before[2] - 2);
    assert_eq!(g.players[2].hand.len(), h[2] + 2);
    assert_eq!((g.players[1].life, g.players[3].life), (before[1], before[3]));
    put(&mut g, 3, "Grizzly Bears");
    let ps = hand(&mut g, 0, "Pact of the Serpent");
    act(&mut g, Action::Cast(ps));
    act(&mut g, Action::Target(player(3)));
    settle_auto(&mut g);
    assert!(g.players[3].life <= before[3]);
    assert_eq!(g.players[1].life, before[1]);
}

#[test]
fn brain_freeze_and_bruvac_mill_the_targeted_opponent_twice() {
    let mut g = game4();
    put(&mut g, 0, "Bruvac the Grandiloquent");
    let bf = hand(&mut g, 0, "Brain Freeze");
    let libs: Vec<usize> = (0..4).map(|q| g.players[q].library.len()).collect();
    play(&mut g, Action::Cast(bf), &[player(3)], &[]);
    assert_eq!(g.players[3].library.len(), libs[3] - 6, "3 doubled by Bruvac");
    assert_eq!(g.players[2].library.len(), libs[2]);
}

#[test]
fn altar_of_dementia_mills_the_targeted_player() {
    let mut g = game4();
    let altar = put(&mut g, 0, "Altar of Dementia");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let libs: Vec<usize> = (0..4).map(|q| g.players[q].library.len()).collect();
    let pick = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::ActivateWith(x, 0, v) if *x == altar && *v == bear))
        .expect("sacrifice the Bears");
    play(&mut g, pick, &[player(2)], &[]);
    assert_eq!(g.players[2].library.len(), libs[2] - 2);
    assert_eq!(g.players[3].library.len(), libs[3]);
}

#[test]
fn time_warp_gives_the_targeted_player_the_next_turn() {
    let mut g = game4();
    let tw = hand(&mut g, 0, "Time Warp");
    play(&mut g, Action::Cast(tw), &[player(2)], &[]);
    while g.active == 0 {
        drive(&mut g, &mut [].iter());
    }
    assert_eq!(g.active, 2, "the extra turn");
    let t = g.turn;
    while g.turn == t {
        drive(&mut g, &mut [].iter());
    }
    assert_eq!(g.active, 1, "then turn order goes on after seat 0");
}

#[test]
fn sudden_spoiling_and_trystans_command_affect_the_targeted_players_creatures() {
    let mut g = game4();
    let two = put(&mut g, 2, "Grizzly Bears");
    let three = put(&mut g, 3, "Grizzly Bears");
    let ss = hand(&mut g, 0, "Sudden Spoiling");
    play(&mut g, Action::Cast(ss), &[player(3)], &[]);
    assert_eq!(g.power(three), 0);
    assert_eq!(g.power(two), 2);
    let tc = hand(&mut g, 0, "Trystan's Command");
    let victim = put(&mut g, 1, "Llanowar Elves");
    play(&mut g, Action::CastModal(tc, 5), &[obj(victim), player(2)], &[]);
    assert_eq!(g.power(two), 5);
    assert_eq!(g.power(three), 0);
}

#[test]
fn vraska_poisons_the_targeted_player() {
    let mut g = game4();
    let v = hand(&mut g, 0, "Vraska, Betrayal's Sting");
    act(&mut g, Action::Cast(v));
    settle_auto(&mut g);
    g.objects[v.0 as usize].loyalty = 10;
    play(&mut g, Action::Loyalty(v, 2), &[player(3)], &[]);
    assert_eq!(g.players[3].poison, 9);
    assert_eq!(g.players[2].poison, 0);
}

#[test]
fn archon_of_cruelty_punishes_the_targeted_opponent() {
    let mut g = game4();
    for q in 1..4 {
        put(&mut g, q, "Grizzly Bears");
        hand(&mut g, q, "Plains");
    }
    let archon = hand(&mut g, 0, "Archon of Cruelty");
    let (before, h) = (life(&g), hands(&g));
    act(&mut g, Action::Cast(archon));
    let mut asked = Vec::new();
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_))
    {
        match g.pending {
            Pending::ChooseTarget(_) => {
                act(&mut g, Action::Target(player(3)));
            }
            Pending::Decide(p) => {
                asked.push(p);
                let a = g.legal_actions()[0];
                act(&mut g, a);
            }
            _ => {
                act(&mut g, Action::PassPriority);
            }
        }
    }
    assert!(
        asked.iter().all(|&p| p == 3),
        "only the target chooses: {asked:?}"
    );
    assert_eq!(g.players[3].life, before[3] - 3);
    assert_eq!(g.creatures(3).count(), 0);
    assert_eq!(g.players[3].hand.len(), h[3] - 1);
    assert_eq!((g.players[1].life, g.players[2].life), (before[1], before[2]));
    assert_eq!(g.creatures(2).count(), 1);
}

#[test]
fn strategic_betrayal_and_jirina_exile_the_targeted_players_things() {
    let mut g = game4();
    put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 3, "Grizzly Bears");
    g.add_card(2, cid("Plains"), Zone::Graveyard);
    g.add_card(3, cid("Plains"), Zone::Graveyard);
    let sb = hand(&mut g, 0, "Strategic Betrayal");
    act(&mut g, Action::Cast(sb));
    act(&mut g, Action::Target(player(2)));
    let asked = settle_auto(&mut g);
    assert!(asked.iter().all(|&p| p == 2));
    assert_eq!(g.creatures(2).count(), 0);
    assert!(g.players[2].graveyard.is_empty());
    assert_eq!(g.creatures(3).count(), 1);
    let j = hand(&mut g, 0, "Jirina, Dauntless General");
    play(&mut g, Action::Cast(j), &[], &[(0, Action::Target(player(3)))]);
    assert!(g.players[3].graveyard.is_empty());
}

#[test]
fn rakdos_charm_exiles_the_targeted_graveyard_and_burns_each_controller() {
    let mut g = game4();
    g.add_card(2, cid("Plains"), Zone::Graveyard);
    g.add_card(3, cid("Plains"), Zone::Graveyard);
    let rc = hand(&mut g, 0, "Rakdos Charm");
    play(&mut g, Action::CastModal(rc, 0), &[player(3)], &[]);
    assert!(g.players[3].graveyard.is_empty());
    assert_eq!(g.players[2].graveyard.len(), 1);
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 2, "Grizzly Bears");
    let before = life(&g);
    let rc = hand(&mut g, 0, "Rakdos Charm");
    play(&mut g, Action::CastModal(rc, 2), &[], &[]);
    let now = life(&g);
    assert_eq!(
        (now[1], now[2], now[3]),
        (before[1] - 1, before[2] - 2, before[3])
    );
}

#[test]
fn shocking_sharpshooter_pings_the_chosen_target_opponent() {
    let mut g = game4();
    put(&mut g, 0, "Shocking Sharpshooter");
    let e = hand(&mut g, 0, "Llanowar Elves");
    let before = life(&g);
    act(&mut g, Action::Cast(e));
    let mut offered = Vec::new();
    while !g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::ChooseTarget(_)) {
        if let Pending::ChooseTarget(_) = g.pending {
            offered = g.legal_actions();
            act(&mut g, Action::Target(player(3)));
        } else {
            act(&mut g, Action::PassPriority);
        }
    }
    for q in 1..4 {
        assert!(offered.contains(&Action::Target(player(q))));
    }
    assert!(!offered.contains(&Action::Target(player(0))));
    assert_eq!(g.players[3].life, before[3] - 1);
    assert_eq!(g.players[2].life, before[2]);
}

// ---- "each player": everyone, choices in turn ----

/// Seat `q`'s permanents named `name`.
fn named(g: &Game, q: usize, name: &str) -> usize {
    g.permanents(q).filter(|&x| g.def_of(x).name == name).count()
}

#[test]
fn all_is_dust_and_fade_from_history_reach_every_player() {
    let mut g = game4();
    for q in 0..4 {
        put(&mut g, q, "Grizzly Bears");
    }
    put(&mut g, 1, "Sol Ring");
    let aid = hand(&mut g, 0, "All Is Dust");
    play(&mut g, Action::Cast(aid), &[], &[]);
    for q in 0..4 {
        assert_eq!(named(&g, q, "Grizzly Bears"), 0, "seat {q}");
    }
    assert_eq!(named(&g, 1, "Sol Ring"), 1, "colorless stays");
    let ffh = hand(&mut g, 0, "Fade from History");
    play(&mut g, Action::Cast(ffh), &[], &[]);
    assert_eq!(named(&g, 1, "Sol Ring"), 0);
    assert_eq!(g.creatures(1).count(), 1, "seat 1 had an artifact: a Bear");
    assert_eq!(g.creatures(2).count(), 0, "seat 2 had none");
}

#[test]
fn burning_inquiry_every_player_draws_and_discards_three() {
    let mut g = game4();
    let bi = hand(&mut g, 0, "Burning Inquiry");
    let h = hands(&g);
    play(&mut g, Action::Cast(bi), &[], &[]);
    let now = hands(&g);
    assert_eq!(now[0], h[0] - 1);
    for q in 1..4 {
        assert_eq!(now[q], h[q], "seat {q}");
        assert_eq!(g.players[q].graveyard.len(), 3, "seat {q} discarded three");
    }
}

#[test]
fn gearhulk_single_combat_and_deadly_brew_ask_each_player_in_turn() {
    for card in ["Cataclysmic Gearhulk", "Single Combat", "Deadly Brew"] {
        let mut g = game4();
        for q in 0..4 {
            put(&mut g, q, "Grizzly Bears");
            put(&mut g, q, "Llanowar Elves");
        }
        let c = hand(&mut g, 0, card);
        act(&mut g, Action::Cast(c));
        let mut asked = settle_auto(&mut g);
        asked.dedup();
        assert_eq!(&asked[..4], &[0, 1, 2, 3], "{card}: {asked:?}");
        for q in 1..4 {
            assert_eq!(g.creatures(q).count(), 1, "{card}: seat {q}");
        }
    }
}

#[test]
fn consuming_tide_each_player_keeps_one_and_you_draw_per_opponent_with_more_cards() {
    let mut g = game4();
    for q in 0..4 {
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Sol Ring");
    }
    for _ in 0..5 {
        hand(&mut g, 2, "Plains");
        hand(&mut g, 3, "Plains");
    }
    let ct = hand(&mut g, 0, "Consuming Tide");
    act(&mut g, Action::Cast(ct));
    let h0 = g.players[0].hand.len();
    let mut asked = settle_auto(&mut g);
    asked.dedup();
    assert_eq!(asked, vec![0, 1, 2, 3]);
    for q in 0..4 {
        assert_eq!(
            g.permanents(q).filter(|&x| !g.types_of(x).land).count(),
            1,
            "seat {q}"
        );
    }
    // You got one nonland back (h0 + 1); seats 2 and 3 have more; seat 1 has 1 more too (its
    // bounce) and the same base hand as you.
    let mine = h0 + 1;
    let more = (1..4).filter(|&q| g.players[q].hand.len() > mine).count();
    assert_eq!(g.players[0].hand.len(), mine + more);
    assert!(more >= 2);
}

#[test]
fn death_cloud_reaches_each_player() {
    let mut g = game4();
    for q in 0..4 {
        put(&mut g, q, "Grizzly Bears");
        hand(&mut g, q, "Plains");
    }
    let dc = hand(&mut g, 0, "Death Cloud");
    let (before, lands): ([i32; 4], Vec<usize>) = (
        life(&g),
        (0..4)
            .map(|q| g.permanents(q).filter(|&x| g.types_of(x).land).count())
            .collect(),
    );
    act(&mut g, Action::CastX(dc, 1));
    let asked = settle_auto(&mut g);
    for q in 1..4 {
        assert!(asked.contains(&q), "seat {q} chooses: {asked:?}");
        assert_eq!(g.players[q].life, before[q] - 1);
        assert_eq!(g.creatures(q).count(), 0);
        assert_eq!(
            g.permanents(q).filter(|&x| g.types_of(x).land).count(),
            lands[q] - 1
        );
    }
}

#[test]
fn exhume_and_living_death_return_each_players_creatures() {
    let mut g = game4();
    for q in 0..4 {
        g.add_card(q, cid("Grizzly Bears"), Zone::Graveyard);
        g.add_card(q, cid("Llanowar Elves"), Zone::Graveyard);
    }
    let ex = hand(&mut g, 0, "Exhume");
    act(&mut g, Action::Cast(ex));
    let mut asked = settle_auto(&mut g);
    asked.dedup();
    assert_eq!(asked, vec![0, 1, 2, 3]);
    for q in 0..4 {
        assert_eq!(g.creatures(q).count(), 1, "seat {q}");
    }
    let ld = hand(&mut g, 0, "Living Death");
    play(&mut g, Action::Cast(ld), &[], &[]);
    for q in 0..4 {
        assert_eq!(g.creatures(q).count(), 1, "seat {q}: the other card came back");
        assert_eq!(
            g.players[q]
                .graveyard
                .iter()
                .filter(|&&c| g.types_of(c).creature)
                .count(),
            1
        );
    }
}

#[test]
fn promise_of_loyalty_vowed_creatures_cant_attack_you_but_can_attack_others() {
    let mut g = game4();
    for q in 0..4 {
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Llanowar Elves");
    }
    let pol = hand(&mut g, 0, "Promise of Loyalty");
    act(&mut g, Action::Cast(pol));
    let mut asked = settle_auto(&mut g);
    asked.dedup();
    assert_eq!(asked, vec![0, 1, 2, 3]);
    let c = g.creatures(2).next().expect("seat 2 kept one");
    g.objects[c.0 as usize].since_turn = 0;
    to_main1(&mut g, 4, 2);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::AttackPlayer(c, 0)),
        "it can't attack you"
    );
    assert!(legal.contains(&Action::AttackPlayer(c, 1)));
}

#[test]
fn wave_of_vitriol_each_player_searches_for_their_lands() {
    let mut g = game4();
    for q in 0..4 {
        put(&mut g, q, "Command Tower");
        put(&mut g, q, "Sol Ring");
        g.add_card(q, cid("Forest"), Zone::Library);
    }
    let wv = hand(&mut g, 0, "Wave of Vitriol");
    act(&mut g, Action::Cast(wv));
    let mut asked = settle_auto(&mut g);
    asked.dedup();
    assert_eq!(asked, vec![0, 1, 2, 3]);
    for q in 0..4 {
        assert_eq!(named(&g, q, "Command Tower") + named(&g, q, "Sol Ring"), 0);
    }
}

#[test]
fn weird_harvest_each_player_may_search() {
    let mut g = game4();
    for q in 0..4 {
        g.add_card(q, cid("Grizzly Bears"), Zone::Library);
    }
    let wh = hand(&mut g, 0, "Weird Harvest");
    act(&mut g, Action::CastX(wh, 1));
    let mut asked = settle_auto(&mut g);
    asked.dedup();
    assert_eq!(asked, vec![0, 1, 2, 3]);
}

#[test]
fn torment_of_hailfire_asks_each_opponent() {
    let mut g = game4();
    for q in 1..4 {
        put(&mut g, q, "Sol Ring");
    }
    let th = hand(&mut g, 0, "Torment of Hailfire");
    act(&mut g, Action::CastX(th, 1));
    let mut asked = settle_auto(&mut g);
    asked.dedup();
    assert_eq!(asked, vec![1, 2, 3]);
}

#[test]
fn braids_each_opponent_may_sacrifice_else_loses_two() {
    let mut g = game4();
    put(&mut g, 0, "Braids, Arisen Nightmare");
    let b0 = put(&mut g, 0, "Grizzly Bears");
    let b1 = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 3, "Grizzly Bears");
    let (before, h0) = (life(&g), g.players[0].hand.len());
    while g.step != Step::End {
        drive(&mut g, &mut [].iter());
    }
    settle(
        &mut g,
        &[(0, Action::Pick(b0)), (1, Action::Pick(b1)), (3, Action::No)],
    );
    let now = life(&g);
    assert_eq!(now[1], before[1], "seat 1 sacrificed");
    assert_eq!((now[2], now[3]), (before[2] - 2, before[3] - 2));
    assert_eq!(g.players[0].hand.len(), h0 + 2);
}

#[test]
fn each_players_turn_triggers_are_for_that_player_only() {
    // Seizan (each upkeep: that player loses 2, draws 2), Font of Mythos (each draw step: that
    // player draws two more), Rite of the Raging Storm (each upkeep: that player gets a Rager,
    // which can't attack you).
    let mut g = game4();
    put(&mut g, 0, "Seizan, Perverter of Truth");
    put(&mut g, 0, "Font of Mythos");
    put(&mut g, 0, "Rite of the Raging Storm");
    let (before, h) = (life(&g), hands(&g));
    to_main1(&mut g, 4, 2);
    let now = life(&g);
    assert_eq!(now[2], before[2] - 2);
    assert_eq!((now[1], now[3], now[0]), (before[1], before[3], before[0]));
    assert_eq!(g.players[2].hand.len(), h[2] + 2 + 1 + 2);
    assert_eq!(g.players[1].hand.len(), h[1]);
    assert_eq!(named(&g, 2, "Lightning Rager"), 1);
    assert_eq!(
        named(&g, 1, "Lightning Rager") + named(&g, 3, "Lightning Rager"),
        0
    );
    let rager = g
        .permanents(2)
        .find(|&x| g.def_of(x).name == "Lightning Rager")
        .unwrap();
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::AttackPlayer(rager, 0)),
        "can't attack the Rite's controller"
    );
    assert!(legal.contains(&Action::AttackPlayer(rager, 1)));
}

#[test]
fn teferis_puzzle_box_is_for_the_drawing_player_only() {
    let mut g = game4();
    put(&mut g, 0, "Teferi's Puzzle Box");
    for _ in 0..3 {
        hand(&mut g, 2, "Grizzly Bears");
    }
    let mine = g.players[0].hand.clone();
    let h2 = g.players[2].hand.len();
    g.start_turn(4, 2);
    while g.step != Step::Main1 || !g.items.is_empty() || !g.triggered.is_empty() {
        match g.pending {
            Pending::Decide(p) => {
                assert_eq!(p, 2);
                let a = g.legal_actions()[0];
                act(&mut g, a);
            }
            _ => drive(&mut g, &mut [].iter()),
        }
    }
    assert_eq!(g.players[0].hand, mine);
    assert_eq!(g.players[2].hand.len(), h2 + 1);
    assert!(
        g.players[2].hand.iter().all(|&c| g.def_of(c).name == "Plains"),
        "a new hand"
    );
}

// ---- triggers about one player; combat with several defenders ----

#[test]
fn orzhov_advokist_each_player_may_and_then_cant_attack_you() {
    let mut g = game4();
    put(&mut g, 0, "Orzhov Advokist");
    let c2 = put(&mut g, 2, "Grizzly Bears");
    let c3 = put(&mut g, 3, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    g.start_turn(5, 0);
    let mut asked = Vec::new();
    while g.step != Step::Main1 || !g.items.is_empty() || !g.triggered.is_empty() {
        match g.pending {
            Pending::Decide(p) => {
                asked.push(p);
                let a = if p == 2 { Action::Pick(c2) } else { Action::No };
                act(&mut g, a);
            }
            _ => drive(&mut g, &mut [].iter()),
        }
    }
    assert_eq!(
        asked,
        vec![0, 1, 2, 3],
        "each player in turn (seat 0 has a creature)"
    );
    assert_eq!(g.obj(c2).counters, 2);
    for c in [c2, c3] {
        g.objects[c.0 as usize].since_turn = 0;
    }
    to_main1(&mut g, 6, 2);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::AttackPlayer(c2, 0)),
        "accepted: can't attack you"
    );
    assert!(
        legal.contains(&Action::AttackPlayer(c2, 1)),
        "but can attack the others"
    );
    to_main1(&mut g, 7, 3);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert!(
        g.legal_actions().contains(&Action::AttackPlayer(c3, 0)),
        "declined: free to"
    );
}

#[test]
fn agitator_ant_goads_for_you_and_the_creature_attacks_someone_else() {
    let mut g = game4();
    put(&mut g, 0, "Agitator Ant");
    let c2 = put(&mut g, 2, "Grizzly Bears");
    let mut asked = Vec::new();
    while g.step != Step::End {
        drive(&mut g, &mut [].iter());
    }
    while !g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::Decide(_)) {
        match g.pending {
            Pending::Decide(p) => {
                asked.push(p);
                let a = if p == 2 { Action::Pick(c2) } else { Action::No };
                act(&mut g, a);
            }
            _ => {
                act(&mut g, Action::PassPriority);
            }
        }
    }
    assert_eq!(asked, vec![0, 2], "each player with a creature, in turn");
    assert!(g.is_goaded(c2));
    g.objects[c2.0 as usize].since_turn = 0;
    to_main1(&mut g, 4, 2);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::AttackPlayer(c2, 0)), "goaded by seat 0");
    assert!(legal.contains(&Action::AttackPlayer(c2, 1)));
    assert!(!legal.contains(&Action::FinishAttacks), "it must attack");
}

#[test]
fn keeper_of_the_accord_compares_with_the_player_whose_end_step_it_is() {
    let mut g = game4();
    put(&mut g, 0, "Keeper of the Accord");
    put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 2, "Grizzly Bears");
    to_main1(&mut g, 4, 3); // seat 3: as many creatures as seat 0 (none), as many lands
    while g.active == 3 {
        drive(&mut g, &mut [].iter());
    }
    assert_eq!(named(&g, 0, "Soldier"), 0);
    to_main1(&mut g, 5, 2);
    while g.active == 2 {
        drive(&mut g, &mut [].iter());
    }
    assert_eq!(g.creatures(0).count(), 2, "a Soldier at seat 2's end step");
}

#[test]
fn dawnbreak_reclaimer_that_player_is_the_owner_of_the_chosen_card() {
    let mut g = game4();
    put(&mut g, 0, "Dawnbreak Reclaimer");
    let theirs = g.add_card(3, cid("Grizzly Bears"), Zone::Graveyard);
    let mine = g.add_card(0, cid("Llanowar Elves"), Zone::Graveyard);
    while g.step != Step::End {
        drive(&mut g, &mut [].iter());
    }
    let mut asked = Vec::new();
    while !g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::Decide(_)) {
        match g.pending {
            Pending::Decide(p) => {
                asked.push(p);
                let a = g.legal_actions()[0];
                act(&mut g, a);
            }
            _ => {
                act(&mut g, Action::PassPriority);
            }
        }
    }
    assert_eq!(asked.first(), Some(&0));
    assert!(
        asked.contains(&3),
        "the owner of the card you chose picks yours: {asked:?}"
    );
    assert!(!asked.contains(&1) && !asked.contains(&2));
    let _ = (theirs, mine);
}

#[test]
fn curse_of_opulence_pays_the_attacker_of_the_enchanted_player() {
    let mut g = game4();
    let curse = hand(&mut g, 1, "Curse of Opulence");
    priority_to(&mut g, 0);
    let _ = curse;
    // The curse, cast by seat 1 earlier, enchants seat 2.
    g.objects[curse.0 as usize].zone = Zone::Hand;
    let c = put(&mut g, 1, "Curse of Opulence");
    g.objects[c.0 as usize].enchanted_player = Some(2);
    let a = ready(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(a, 3)], &[]);
    assert_eq!(
        named(&g, 0, "Gold") + named(&g, 1, "Gold"),
        0,
        "seat 3 isn't cursed"
    );
    let a2 = ready(&mut g, 0, "Grizzly Bears");
    to_main1(&mut g, 5, 0);
    g.objects[a2.0 as usize].since_turn = 0;
    attack(&mut g, &[(a2, 2)], &[]);
    assert_eq!(named(&g, 1, "Gold"), 1);
    assert_eq!(named(&g, 0, "Gold"), 1, "the attacking opponent too");
}

#[test]
fn fiendish_duo_doubles_damage_to_any_opponent() {
    let mut g = game4();
    put(&mut g, 0, "Fiendish Duo");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let before = life(&g);
    play(&mut g, Action::Cast(bolt), &[player(2)], &[]);
    assert_eq!(g.players[2].life, before[2] - 6);
    let other = hand(&mut g, 3, "Lightning Bolt");
    priority_to(&mut g, 0);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    play(&mut g, Action::Cast(other), &[player(1)], &[]);
    assert_eq!(
        g.players[1].life,
        before[1] - 6,
        "seat 3's Bolt at seat 1, another opponent"
    );
}

#[test]
fn kazuul_triggers_only_when_you_are_attacked() {
    let mut g = game4();
    put(&mut g, 1, "Kazuul, Tyrant of the Cliffs");
    let a = ready(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(a, 2)], &[]);
    assert_eq!(
        g.creatures(1).count(),
        1,
        "seat 2 was attacked, not Kazuul's controller"
    );
    to_main1(&mut g, 5, 0);
    attack(&mut g, &[(a, 1)], &[(0, Action::No)]);
    assert_eq!(
        g.creatures(1).count(),
        2,
        "an Ogre: seat 0 (the attacker) didn't pay"
    );
}

#[test]
fn trouble_in_pairs_counts_attacks_on_you() {
    let mut g = game4();
    put(&mut g, 1, "Trouble in Pairs");
    let a = ready(&mut g, 0, "Grizzly Bears");
    let b = ready(&mut g, 0, "Grizzly Bears");
    let h1 = g.players[1].hand.len();
    attack(&mut g, &[(a, 2), (b, 2)], &[]);
    assert_eq!(g.players[1].hand.len(), h1, "two attackers, but at seat 2");
    to_main1(&mut g, 5, 0);
    attack(&mut g, &[(a, 1), (b, 1)], &[]);
    assert_eq!(g.players[1].hand.len(), h1 + 1);
}

#[test]
fn brash_taunter_and_chains_of_custody_target_any_opponent() {
    let mut g = game4();
    let bt = put(&mut g, 0, "Brash Taunter");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let before = life(&g);
    play(
        &mut g,
        Action::Cast(bolt),
        &[obj(bt)],
        &[(0, Action::Target(player(3)))],
    );
    assert_eq!(g.players[3].life, before[3] - 3);
    assert_eq!(g.players[2].life, before[2]);
    let theirs = put(&mut g, 3, "Sol Ring");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let chains = hand(&mut g, 0, "Chains of Custody");
    play(
        &mut g,
        Action::Cast(chains),
        &[obj(bear)],
        &[(0, Action::Target(obj(theirs)))],
    );
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
}

#[test]
fn notion_thief_steals_every_opponents_extra_draws() {
    let mut g = game4();
    put(&mut g, 0, "Notion Thief");
    let m = put(&mut g, 0, "Mikokoro, Center of the Sea");
    let h = hands(&g);
    play(&mut g, Action::Activate(m, 0), &[], &[]);
    let now = hands(&g);
    assert_eq!(now[0], h[0] + 4);
    for q in 1..4 {
        assert_eq!(now[q], h[q], "seat {q} skipped the draw");
    }
}

#[test]
fn rapacious_guest_drains_the_targeted_opponent() {
    let mut g = game4();
    let rg = ready(&mut g, 0, "Rapacious Guest");
    attack(&mut g, &[(rg, 2)], &[]);
    assert_eq!(named(&g, 0, "Food"), 1);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let before = life(&g);
    let power = g.power(rg);
    play(
        &mut g,
        Action::Cast(bolt),
        &[obj(rg)],
        &[(0, Action::Target(player(3)))],
    );
    assert_eq!(g.players[3].life, before[3] - power);
    assert_eq!(g.players[2].life, before[2]);
}

#[test]
fn bane_of_bala_ged_makes_the_defending_player_exile() {
    let mut g = game4();
    let bane = ready(&mut g, 0, "Bane of Bala Ged");
    for q in 1..4 {
        put(&mut g, q, "Sol Ring");
    }
    let mut asked = Vec::new();
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(bane, 3));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        match g.pending {
            Pending::Decide(p) => {
                asked.push(p);
                let a = g.legal_actions()[0];
                act(&mut g, a);
            }
            _ => drive(&mut g, &mut [].iter()),
        }
    }
    assert!(!asked.is_empty() && asked.iter().all(|&p| p == 3), "{asked:?}");
    assert_eq!(
        g.players[3].graveyard.len() + g.exile.iter().filter(|&&x| g.obj(x).owner == 3).count(),
        2
    );
}

#[test]
fn boseiju_lets_the_lands_controller_search() {
    let mut g = game4();
    let bo = hand(&mut g, 0, "Boseiju, Who Endures");
    let tower = put(&mut g, 3, "Command Tower");
    g.add_card(3, cid("Forest"), Zone::Library);
    act(&mut g, Action::Activate(bo, 0));
    act(&mut g, Action::Target(obj(tower)));
    let asked = settle_auto(&mut g);
    assert!(asked.iter().all(|&p| p == 3), "{asked:?}");
    assert_eq!(g.obj(tower).zone, Zone::Graveyard);
}

#[test]
fn gifts_ungiven_asks_which_opponent_then_they_choose() {
    let mut g = game4();
    for n in ["Grizzly Bears", "Llanowar Elves", "Sol Ring", "Shock"] {
        g.add_card(0, cid(n), Zone::Library);
    }
    let gifts = hand(&mut g, 0, "Gifts Ungiven");
    act(&mut g, Action::Cast(gifts));
    let mut asked = Vec::new();
    while !g.items.is_empty() || matches!(g.pending, Pending::Decide(_)) {
        match (&g.pending, &g.decision) {
            (Pending::Decide(p), Some(bolt_core::Decision::ChooseOpponent { .. })) => {
                asked.push(*p);
                act(&mut g, opp(2));
            }
            (Pending::Decide(p), _) => {
                asked.push(*p);
                let a = g.legal_actions()[0];
                act(&mut g, a);
            }
            _ => {
                act(&mut g, Action::PassPriority);
            }
        }
    }
    assert!(asked.contains(&2), "the chosen opponent picks: {asked:?}");
    assert!(!asked.contains(&1) && !asked.contains(&3));
}

#[test]
fn adrix_and_nev_ward_taxes_any_opponent() {
    let mut g = game4();
    let an = put(&mut g, 0, "Adrix and Nev, Twincasters");
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    priority_to(&mut g, 0);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(an)));
    settle(&mut g, &[(2, Action::No)]);
    assert_eq!(g.obj(an).zone, Zone::Battlefield, "seat 2 didn't pay the ward");
}

// ---- "an opponent", "your opponents", "you don't control": any opponent counts ----

/// Lets seat `q` cast `a` (an instant, with `targets`) during seat 0's main phase, then resolves.
fn respond(g: &mut Game, q: usize, a: Action, targets: &[Target], answers: &[(usize, Action)]) {
    priority_to(g, q);
    play(g, a, targets, answers);
}

#[test]
fn papalymo_sacrifice_asks_only_opponents_who_lost_life() {
    let mut g = game4();
    let pap = put(&mut g, 0, "Papalymo Totolymo");
    for q in 1..4 {
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Llanowar Elves");
    }
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, Action::Cast(bolt), &[player(2)], &[]); // Papalymo: each opponent loses 1 too
    g.life_lost_turn[3] = (0, 0); // as if seat 3 hadn't
    act(&mut g, Action::Activate(pap, 0));
    let _ = settle_auto(&mut g);
    assert_eq!(named(&g, 1, "Grizzly Bears"), 0);
    assert_eq!(named(&g, 2, "Grizzly Bears"), 0);
    assert_eq!(named(&g, 3, "Grizzly Bears"), 1, "seat 3 lost no life");
}

#[test]
fn jin_gitaxias_counters_any_opponents_first_artifact_spell() {
    let mut g = game4();
    put(&mut g, 0, "Jin-Gitaxias, Progress Tyrant");
    to_main1(&mut g, 4, 2);
    let ring = hand(&mut g, 2, "Sol Ring");
    play(&mut g, Action::Cast(ring), &[], &[]);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard, "seat 2's Sol Ring countered");
    let ring2 = hand(&mut g, 2, "Sol Ring");
    play(&mut g, Action::Cast(ring2), &[], &[]);
    assert_eq!(g.obj(ring2).zone, Zone::Battlefield, "only once each turn");
}

#[test]
fn drannith_and_ranger_captain_stop_every_opponent() {
    let mut g = game4();
    put(&mut g, 0, "Drannith Magistrate");
    let pd = g.add_card(3, cid("Prisoner's Dilemma"), Zone::Graveyard);
    let rc = put(&mut g, 0, "Ranger-Captain of Eos");
    let bolts: Vec<ObjId> = (1..4).map(|q| hand(&mut g, q, "Lightning Bolt")).collect();
    play(&mut g, Action::Activate(rc, 0), &[], &[]);
    for (i, q) in (1..4).enumerate() {
        priority_to(&mut g, q);
        let legal = g.legal_actions();
        assert!(
            !legal.contains(&Action::Cast(bolts[i])),
            "seat {q}: no noncreature spells"
        );
        assert!(!legal.contains(&Action::CastFlashback(pd)));
    }
}

#[test]
fn veil_of_summer_draws_if_any_opponent_cast_blue_or_black() {
    let mut g = game4();
    let br = hand(&mut g, 3, "Brainstorm");
    priority_to(&mut g, 3);
    act(&mut g, Action::Cast(br));
    let _ = settle_auto(&mut g);
    priority_to(&mut g, 0);
    let veil = hand(&mut g, 0, "Veil of Summer");
    let h = g.players[0].hand.len();
    play(&mut g, Action::Cast(veil), &[], &[]);
    assert_eq!(g.players[0].hand.len(), h, "cast Veil (-1), drew (+1)");
}

#[test]
fn whirlwind_denial_taxes_every_opponents_spell() {
    let mut g = game4();
    let b2 = hand(&mut g, 2, "Lightning Bolt");
    let b3 = hand(&mut g, 3, "Lightning Bolt");
    priority_to(&mut g, 2);
    act(&mut g, Action::Cast(b2));
    act(&mut g, Action::Target(player(0)));
    while g.pending != Pending::Priority(3) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(b3));
    act(&mut g, Action::Target(player(0)));
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    let wd = hand(&mut g, 0, "Whirlwind Denial");
    let before = g.players[0].life;
    act(&mut g, Action::Cast(wd));
    let mut asked = Vec::new();
    while !g.items.is_empty() || matches!(g.pending, Pending::Decide(_)) {
        match g.pending {
            Pending::Decide(p) => {
                asked.push(p);
                act(&mut g, Action::No);
            }
            _ => {
                act(&mut g, Action::PassPriority);
            }
        }
    }
    asked.sort();
    assert_eq!(asked, vec![2, 3]);
    assert_eq!(g.players[0].life, before, "both Bolts countered");
}

#[test]
fn hexproof_from_any_opponent_and_shadowspear_strips_all() {
    let mut g = game4();
    put(&mut g, 3, "Privileged Position");
    let b3 = put(&mut g, 3, "Grizzly Bears");
    let kg = put(&mut g, 2, "Karakyk Guardian");
    let shanna = put(&mut g, 1, "Shanna, Sisay's Legacy");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let legal: Vec<Action> = {
        act(&mut g, Action::Cast(bolt));
        g.legal_actions()
    };
    assert!(!legal.contains(&Action::Target(obj(b3))), "Privileged Position");
    assert!(!legal.contains(&Action::Target(obj(kg))), "Karakyk Guardian");
    assert!(
        legal.contains(&Action::Target(obj(shanna))),
        "Shanna stops abilities, not spells"
    );
    act(&mut g, Action::Target(player(1)));
    settle(&mut g, &[]);
    let spear = put(&mut g, 0, "Shadowspear");
    play(&mut g, Action::Activate(spear, 0), &[], &[]);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, Action::Cast(bolt), &[obj(b3)], &[]);
    assert_eq!(g.obj(b3).zone, Zone::Graveyard);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, Action::Cast(bolt), &[obj(kg)], &[]);
    assert_eq!(
        g.obj(kg).zone,
        Zone::Battlefield,
        "5 toughness: targetable, survives"
    );
}

#[test]
fn shanna_cant_be_targeted_by_any_opponents_abilities() {
    let mut g = game4();
    let shanna = put(&mut g, 0, "Shanna, Sisay's Legacy");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 2, "Shocking Sharpshooter");
    to_main1(&mut g, 4, 2);
    let e = hand(&mut g, 2, "Llanowar Elves");
    act(&mut g, Action::Cast(e));
    let mut offered = Vec::new();
    while !g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::ChooseTarget(_)) {
        if let Pending::ChooseTarget(_) = g.pending {
            offered = g.legal_actions();
            act(&mut g, Action::Target(player(1)));
        } else {
            act(&mut g, Action::PassPriority);
        }
    }
    assert!(!offered.is_empty());
    assert!(!offered.contains(&Action::Target(obj(shanna))));
}

#[test]
fn comeuppance_reflects_damage_from_every_opponent() {
    let mut g = game4();
    let cu = hand(&mut g, 0, "Comeuppance");
    play(&mut g, Action::Cast(cu), &[], &[]);
    let before = life(&g);
    let bolt = hand(&mut g, 3, "Lightning Bolt");
    respond(&mut g, 3, Action::Cast(bolt), &[player(0)], &[]);
    assert_eq!(g.players[0].life, before[0]);
    assert_eq!(
        g.players[3].life,
        before[3] - 3,
        "to the noncreature source's controller"
    );
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    respond(&mut g, 2, Action::Cast(bolt), &[player(0)], &[]);
    assert_eq!(g.players[2].life, before[2] - 3);
}

#[test]
fn winds_of_abandon_overloaded_each_opponent_searches() {
    let mut g = game4();
    let mine = put(&mut g, 0, "Grizzly Bears");
    for q in 1..4 {
        put(&mut g, q, "Grizzly Bears");
    }
    let wa = hand(&mut g, 0, "Winds of Abandon");
    act(&mut g, Action::CastKicked(wa));
    let mut asked = settle_auto(&mut g);
    asked.dedup();
    assert_eq!(asked, vec![1, 2, 3]);
    for q in 1..4 {
        assert_eq!(g.creatures(q).count(), 0);
    }
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
}

#[test]
fn opposition_agent_exiles_what_any_opponent_finds() {
    let mut g = game4();
    put(&mut g, 0, "Opposition Agent");
    let wilds = put(&mut g, 3, "Evolving Wilds");
    let lands = g.permanents(3).count();
    priority_to(&mut g, 3);
    act(&mut g, Action::Activate(wilds, 0));
    let _ = settle_auto(&mut g);
    assert_eq!(
        g.permanents(3).count(),
        lands - 1,
        "the Wilds went, nothing came in"
    );
    assert_eq!(
        g.exile.iter().filter(|&&x| g.obj(x).owner == 3).count(),
        1,
        "exiled for seat 0"
    );
}

#[test]
fn benefactors_draught_draws_for_blocks_by_any_opponent() {
    let mut g = game4();
    let a = ready(&mut g, 0, "Grizzly Bears");
    let b = ready(&mut g, 0, "Grizzly Bears");
    let blk2 = put(&mut g, 2, "Grizzly Bears");
    let blk3 = put(&mut g, 3, "Grizzly Bears");
    let bd = hand(&mut g, 0, "Benefactor's Draught");
    play(&mut g, Action::Cast(bd), &[], &[]);
    let h = g.players[0].hand.len();
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(a, 2));
    act(&mut g, Action::AttackPlayer(b, 3));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        match g.pending {
            Pending::DeclareBlockers(2) => {
                act(
                    &mut g,
                    Action::Block {
                        blocker: blk2,
                        attacker: a,
                    },
                );
                act(&mut g, Action::FinishBlocks);
            }
            Pending::DeclareBlockers(3) => {
                act(
                    &mut g,
                    Action::Block {
                        blocker: blk3,
                        attacker: b,
                    },
                );
                act(&mut g, Action::FinishBlocks);
            }
            _ => drive(&mut g, &mut [].iter()),
        }
    }
    assert_eq!(g.players[0].hand.len(), h + 2);
}

#[test]
fn burning_rune_demon_an_opponent_you_choose_picks() {
    let mut g = game4();
    g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    g.add_card(0, cid("Sol Ring"), Zone::Library);
    let brd = hand(&mut g, 0, "Burning-Rune Demon");
    act(&mut g, Action::Cast(brd));
    let mut asked = Vec::new();
    while !g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::Decide(_)) {
        match (&g.pending, &g.decision) {
            (Pending::Decide(p), Some(bolt_core::Decision::ChooseOpponent { .. })) => {
                asked.push(*p);
                act(&mut g, opp(3));
            }
            (Pending::Decide(p), _) => {
                asked.push(*p);
                let a = g.legal_actions()[0];
                act(&mut g, a);
            }
            _ => {
                act(&mut g, Action::PassPriority);
            }
        }
    }
    assert!(asked.contains(&3), "{asked:?}");
    assert!(!asked.contains(&1) && !asked.contains(&2), "{asked:?}");
}

#[test]
fn defense_of_the_heart_and_gift_of_estates_look_at_every_opponent() {
    let mut g = game4();
    put(&mut g, 0, "Defense of the Heart");
    for _ in 0..3 {
        put(&mut g, 3, "Grizzly Bears");
    }
    g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    g.start_turn(5, 0);
    let mut fired = false;
    while g.step != Step::Main1 || !g.items.is_empty() || !g.triggered.is_empty() {
        match g.pending {
            Pending::Decide(_) => {
                fired = true;
                let a = g.legal_actions()[0];
                act(&mut g, a);
            }
            _ => drive(&mut g, &mut [].iter()),
        }
    }
    assert!(
        fired || named(&g, 0, "Defense of the Heart") == 0,
        "seat 3 has three creatures"
    );
    assert_eq!(named(&g, 0, "Defense of the Heart"), 0);
    put(&mut g, 2, "Command Tower");
    for _ in 0..3 {
        g.add_card(0, cid("Plains"), Zone::Library);
    }
    let goe = hand(&mut g, 0, "Gift of Estates");
    let h = g.players[0].hand.len();
    act(&mut g, Action::Cast(goe));
    let _ = settle_auto(&mut g);
    assert!(g.players[0].hand.len() > h - 1, "seat 2 has more lands: searched");
}

#[test]
fn target_creature_an_opponent_controls_means_any_opponent() {
    // Elspeth -3, Archdruid's Charm, Masked Vandal, Cavalier of Night, Gurmag Rakshasa,
    // Knockout Maneuver, Ram Through, Magmatic Hellkite, Patron of the Vein, Faith Unbroken,
    // Ossification: each offers the creatures (or permanents) of every opponent.
    let mut g = game4();
    let mine = ready(&mut g, 0, "Karakyk Guardian"); // trample
    let t3 = put(&mut g, 3, "Serra Angel");
    let t2 = put(&mut g, 2, "Grizzly Bears");
    let ring = put(&mut g, 3, "Sol Ring");
    let tower = put(&mut g, 3, "Command Tower");
    let km = hand(&mut g, 0, "Knockout Maneuver");
    act(&mut g, Action::Cast(km));
    act(&mut g, Action::Target(obj(mine)));
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(obj(t3))) && legal.contains(&Action::Target(obj(t2))));
    act(&mut g, Action::Target(obj(t3)));
    settle(&mut g, &[]);
    assert_eq!(g.obj(t3).zone, Zone::Graveyard);
    let rt = hand(&mut g, 0, "Ram Through");
    let before = g.players[2].life;
    play(&mut g, Action::Cast(rt), &[obj(mine), obj(t2)], &[]);
    assert_eq!(
        g.players[2].life,
        before - (g.power(mine) - 2),
        "excess to that creature's controller"
    );
    let hk = hand(&mut g, 0, "Magmatic Hellkite");
    g.add_card(3, cid("Forest"), Zone::Library);
    act(&mut g, Action::Cast(hk));
    let mut asked = Vec::new();
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_))
    {
        match g.pending {
            Pending::ChooseTarget(_) => {
                act(&mut g, Action::Target(obj(tower)));
            }
            Pending::Decide(p) => {
                asked.push(p);
                let a = g.legal_actions()[0];
                act(&mut g, a);
            }
            _ => {
                act(&mut g, Action::PassPriority);
            }
        }
    }
    assert_eq!(g.obj(tower).zone, Zone::Graveyard);
    assert!(
        asked.iter().all(|&p| p == 3),
        "its controller searches: {asked:?}"
    );
    let ac = hand(&mut g, 0, "Archdruid's Charm");
    play(&mut g, Action::CastModal(ac, 2), &[obj(ring)], &[]);
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    // The rest offer any opponent's creature.
    let x = put(&mut g, 3, "Serra Angel");
    let gr = hand(&mut g, 0, "Gurmag Rakshasa");
    act(&mut g, Action::Cast(gr));
    let mut seen = false;
    while !g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::ChooseTarget(_)) {
        if let Pending::ChooseTarget(_) = g.pending {
            let l = g.legal_actions();
            if l.contains(&Action::Target(obj(x))) {
                seen = true;
                act(&mut g, Action::Target(obj(x)));
            } else {
                act(&mut g, l[0]);
            }
        } else {
            act(&mut g, Action::PassPriority);
        }
    }
    assert!(seen);
    assert_eq!(g.power(x), 2);
}

#[test]
fn faith_unbroken_ossification_patron_and_cavalier_reach_any_opponent() {
    for (card, host) in [
        ("Faith Unbroken", Some("Grizzly Bears")),
        ("Ossification", Some("Plains")),
        ("Patron of the Vein", None),
        ("Cavalier of Night", None),
    ] {
        let mut g = game4();
        let h = host.map(|n| put(&mut g, 0, n));
        put(&mut g, 0, "Llanowar Elves");
        let victim = put(&mut g, 3, "Serra Angel");
        let c = hand(&mut g, 0, card);
        act(&mut g, Action::Cast(c));
        let mut hit = false;
        while !g.items.is_empty()
            || !g.triggered.is_empty()
            || matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_))
        {
            match g.pending {
                Pending::ChooseTarget(_) => {
                    let l = g.legal_actions();
                    if l.contains(&Action::Target(obj(victim))) {
                        hit = true;
                        act(&mut g, Action::Target(obj(victim)));
                    } else if let Some(hh) = h.filter(|&hh| l.contains(&Action::Target(obj(hh)))) {
                        act(&mut g, Action::Target(obj(hh)));
                    } else {
                        act(&mut g, l[0]);
                    }
                }
                Pending::Decide(_) => {
                    let l = g.legal_actions();
                    let a = *l
                        .iter()
                        .find(|a| matches!(a, Action::Yes | Action::Pick(_)))
                        .unwrap_or(&l[0]);
                    act(&mut g, a);
                }
                _ => {
                    act(&mut g, Action::PassPriority);
                }
            }
        }
        assert!(hit, "{card}: seat 3's creature offered");
        assert_ne!(g.obj(victim).zone, Zone::Battlefield, "{card}");
    }
}

#[test]
fn bowmasters_pings_for_every_opponents_extra_draw() {
    let mut g = game4();
    put(&mut g, 0, "Orcish Bowmasters");
    let bell = put(&mut g, 0, "Temple Bell");
    let before = life(&g);
    act(&mut g, Action::Activate(bell, 0));
    let mut n = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_))
    {
        match g.pending {
            Pending::ChooseTarget(_) => {
                n += 1;
                act(&mut g, Action::Target(player(2)));
            }
            Pending::Decide(_) => {
                let a = g.legal_actions()[0];
                act(&mut g, a);
            }
            _ => {
                act(&mut g, Action::PassPriority);
            }
        }
    }
    assert_eq!(n, 3, "one per opponent's draw");
    assert_eq!(g.players[2].life, before[2] - 3);
}

#[test]
fn vile_mutilator_each_opponent_sacrifices_in_turn() {
    let mut g = game4();
    let fodder = put(&mut g, 0, "Grizzly Bears");
    for q in 1..4 {
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Privileged Position");
        put(&mut g, q, "Blind Obedience");
    }
    let vm = hand(&mut g, 0, "Vile Mutilator");
    act(&mut g, Action::CastWith(vm, fodder));
    let mut asked = settle_auto(&mut g);
    asked.dedup();
    assert_eq!(asked, vec![1, 2, 3, 1, 2, 3], "enchantments, then creatures");
    for q in 1..4 {
        assert_eq!(g.creatures(q).count(), 1);
        assert_eq!(
            named(&g, q, "Privileged Position") + named(&g, q, "Blind Obedience"),
            1
        );
    }
}

#[test]
fn hearthhull_klothys_and_thunder_of_unity_drain_each_opponent() {
    let mut g = game4();
    put(&mut g, 0, "Hearthhull, the Worldseed");
    let wilds = put(&mut g, 0, "Evolving Wilds");
    let before = life(&g);
    act(&mut g, Action::Activate(wilds, 0));
    let _ = settle_auto(&mut g);
    each_opponent_lost(&g, before, 2);

    let mut g = game4();
    put(&mut g, 0, "Klothys, God of Destiny");
    let card = g.add_card(2, cid("Lightning Bolt"), Zone::Graveyard);
    let before = life(&g);
    g.start_turn(5, 0);
    while g.step != Step::Main1 || !g.items.is_empty() || !g.triggered.is_empty() {
        match g.pending {
            Pending::ChooseTarget(_) => {
                act(&mut g, Action::Target(obj(card)));
            }
            Pending::Decide(_) => {
                let a = g.legal_actions()[0];
                act(&mut g, a);
            }
            _ => drive(&mut g, &mut [].iter()),
        }
    }
    while !matches!(g.pending, Pending::ChooseTarget(_))
        && g.step == Step::Main1
        && g.obj(card).zone == Zone::Graveyard
    {
        act(&mut g, Action::PassPriority);
    }
    if let Pending::ChooseTarget(_) = g.pending {
        act(&mut g, Action::Target(obj(card)));
    }
    let _ = settle_auto(&mut g);
    each_opponent_lost(&g, before, 2);

    let mut g = game4();
    let tu = hand(&mut g, 0, "Thunder of Unity");
    play(&mut g, Action::Cast(tu), &[], &[]);
    to_main1(&mut g, 5, 0); // chapter II
    let before = life(&g);
    let e = hand(&mut g, 0, "Llanowar Elves");
    play(&mut g, Action::Cast(e), &[], &[]);
    each_opponent_lost(&g, before, 1);
    assert_eq!(g.players[0].life, before[0] + 1);
}

#[test]
fn wan_shi_tong_grows_when_any_opponent_searches() {
    let mut g = game4();
    let wst = put(&mut g, 0, "Wan Shi Tong, Librarian");
    let wilds = put(&mut g, 3, "Evolving Wilds");
    g.add_card(3, cid("Forest"), Zone::Library);
    let (p, h) = (g.power(wst), g.players[0].hand.len());
    priority_to(&mut g, 3);
    act(&mut g, Action::Activate(wilds, 0));
    let _ = settle_auto(&mut g);
    assert_eq!(g.power(wst), p + 1);
    assert_eq!(g.players[0].hand.len(), h + 1);
}

// ---- goad: the goaded creature attacks someone other than its goader ----

/// Seat `q`'s turn `turn`, to its declaration of attackers; the legal actions there.
fn attacks_of(g: &mut Game, turn: u32, q: usize) -> Vec<Action> {
    to_main1(g, turn, q);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    g.legal_actions()
}

/// `c` (goaded by seat 0) must attack, and not seat 0.
#[track_caller]
fn goaded_by_seat0(legal: &[Action], c: ObjId, owner: usize) {
    assert!(!legal.contains(&Action::AttackPlayer(c, 0)), "not the goader");
    let others: Vec<usize> = (1..4).filter(|&q| q != owner).collect();
    assert!(others
        .iter()
        .any(|&q| legal.contains(&Action::AttackPlayer(c, q))));
    assert!(!legal.contains(&Action::FinishAttacks), "it must attack");
}

#[test]
fn goad_cards_goad_for_their_controller_at_a_four_seat_table() {
    // Disrupt Decorum: every opponent's creatures.
    let mut g = game4();
    let cs: Vec<ObjId> = (1..4).map(|q| ready(&mut g, q, "Grizzly Bears")).collect();
    let dd = hand(&mut g, 0, "Disrupt Decorum");
    play(&mut g, Action::Cast(dd), &[], &[]);
    assert!(cs.iter().all(|&c| g.is_goaded(c)));
    let legal = attacks_of(&mut g, 4, 2);
    goaded_by_seat0(&legal, cs[1], 2);

    // Spectacular Showdown (target), Ransom Note, Vengeful Ancestor: one creature of seat 3's.
    for card in ["Spectacular Showdown", "Ransom Note", "Vengeful Ancestor"] {
        let mut g = game4();
        let c = ready(&mut g, 3, "Grizzly Bears");
        match card {
            "Ransom Note" => {
                let rn = put(&mut g, 0, card);
                act(&mut g, Action::Activate(rn, 1));
                act(&mut g, Action::Target(obj(c)));
                let _ = settle_auto(&mut g);
            }
            "Vengeful Ancestor" => {
                let va = hand(&mut g, 0, card);
                play(&mut g, Action::Cast(va), &[], &[(0, Action::Target(obj(c)))]);
            }
            _ => {
                let s = hand(&mut g, 0, card);
                play(&mut g, Action::Cast(s), &[obj(c)], &[]);
            }
        }
        assert!(g.is_goaded(c), "{card}");
        let legal = attacks_of(&mut g, 4, 3);
        goaded_by_seat0(&legal, c, 3);
    }
}

#[test]
fn spectacular_showdown_overloaded_goads_every_creature() {
    let mut g = game4();
    let cs: Vec<ObjId> = (1..4).map(|q| ready(&mut g, q, "Grizzly Bears")).collect();
    let ss = hand(&mut g, 0, "Spectacular Showdown");
    play(&mut g, Action::CastKicked(ss), &[], &[]);
    assert!(cs.iter().all(|&c| g.is_goaded(c)));
}

#[test]
fn attached_goad_cards_goad_for_the_attachments_controller() {
    for card in ["Bloodthirsty Blade", "Redemption Arc", "Shiny Impetus"] {
        let mut g = game4();
        let c = ready(&mut g, 2, "Grizzly Bears");
        if card == "Bloodthirsty Blade" {
            let b = put(&mut g, 0, card);
            play(&mut g, Action::Activate(b, 0), &[obj(c)], &[]);
        } else {
            let a = hand(&mut g, 0, card);
            play(&mut g, Action::Cast(a), &[obj(c)], &[]);
        }
        assert!(g.is_goaded(c), "{card}");
        let legal = attacks_of(&mut g, 4, 2);
        goaded_by_seat0(&legal, c, 2);
        if card == "Shiny Impetus" {
            act(&mut g, Action::AttackPlayer(c, 3));
            act(&mut g, Action::FinishAttacks);
            let _ = settle_auto(&mut g);
            assert_eq!(
                named(&g, 0, "Treasure"),
                1,
                "the Aura's controller gets the Treasure"
            );
        }
    }
}

#[test]
fn immortal_obligation_returns_from_any_opponents_graveyard() {
    let mut g = game4();
    let c = g.add_card(3, cid("Grizzly Bears"), Zone::Graveyard);
    let io = hand(&mut g, 0, "Immortal Obligation");
    play(&mut g, Action::Cast(io), &[obj(c)], &[]);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(g.obj(c).controller, 3);
    g.objects[c.0 as usize].since_turn = 0;
    let legal = attacks_of(&mut g, 4, 3);
    goaded_by_seat0(&legal, c, 3);
}

#[test]
fn take_the_bait_goads_the_attackers_and_they_attack_someone_else_next() {
    let mut g = game4();
    let a = ready(&mut g, 2, "Grizzly Bears");
    let tb = hand(&mut g, 0, "Take the Bait");
    to_main1(&mut g, 4, 2);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(a, 0));
    act(&mut g, Action::FinishAttacks);
    let before = g.players[0].life;
    priority_to(&mut g, 0);
    play(&mut g, Action::Cast(tb), &[], &[]);
    assert!(g.is_goaded(a));
    let mut second = None;
    while g.step != Step::Main2 {
        if let Pending::DeclareAttackers(_) = g.pending {
            second = Some(g.legal_actions());
            act(&mut g, Action::AttackPlayer(a, 1));
            act(&mut g, Action::FinishAttacks);
        } else {
            drive(&mut g, &mut [].iter());
        }
    }
    assert_eq!(g.players[0].life, before, "prevented");
    let legal = second.expect("an additional combat");
    assert!(!legal.contains(&Action::AttackPlayer(a, 0)));
}

// ---- the rest of the lane ----

#[test]
fn throne_of_the_high_city_monarch_passes_to_any_opponent_who_hits_you() {
    let mut g = game4();
    let t = put(&mut g, 0, "Throne of the High City");
    play(&mut g, Action::Activate(t, 0), &[], &[]);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    let c = ready(&mut g, 3, "Grizzly Bears");
    to_main1(&mut g, 4, 3);
    attack(&mut g, &[(c, 0)], &[]);
    assert_eq!(g.monarch.map(|m| m.0), Some(3));
}

#[test]
fn smugglers_share_counts_each_opponent() {
    let mut g = game4();
    put(&mut g, 0, "Smuggler's Share");
    let bell = put(&mut g, 0, "Temple Bell");
    let m = put(&mut g, 0, "Mikokoro, Center of the Sea");
    play(&mut g, Action::Activate(bell, 0), &[], &[]); // everyone draws one
    play(&mut g, Action::Activate(m, 0), &[], &[]); // and a second
    let h = g.players[0].hand.len();
    while g.step != Step::End {
        drive(&mut g, &mut [].iter());
    }
    let _ = settle_auto(&mut g);
    assert_eq!(g.players[0].hand.len(), h + 3, "three opponents drew two");
}

#[test]
fn prisoners_dilemma_each_opponent_chooses() {
    let mut g = game4();
    let pd = hand(&mut g, 0, "Prisoner's Dilemma");
    act(&mut g, Action::Cast(pd));
    let before = life(&g);
    let mut asked = settle_auto(&mut g);
    asked.dedup();
    assert_eq!(asked, vec![1, 2, 3]);
    for q in 1..4 {
        assert!(g.players[q].life < before[q], "seat {q} took damage");
    }
}

#[test]
fn vampire_lane_cards_look_at_every_opponent() {
    let mut g = game4();
    // Blood Baron: one opponent (seat 3) at 10 or less.
    let bb = put(&mut g, 0, "Blood Baron of Vizkopa");
    assert_eq!(g.power(bb), 4);
    g.players[3].life = 10;
    assert_eq!(g.power(bb), 10);
    // Nighthawk Scavenger: card types across every opponent's graveyard.
    let nh = put(&mut g, 0, "Nighthawk Scavenger");
    g.add_card(1, cid("Lightning Bolt"), Zone::Graveyard);
    g.add_card(2, cid("Grizzly Bears"), Zone::Graveyard);
    g.add_card(3, cid("Sol Ring"), Zone::Graveyard);
    g.add_card(0, cid("Plains"), Zone::Graveyard);
    assert_eq!(g.power(nh), 4);
    // Bloodlord of Vaasgoth: bloodthirst after damage to any opponent.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, Action::Cast(bolt), &[player(3)], &[]);
    let bl = hand(&mut g, 0, "Bloodlord of Vaasgoth");
    play(&mut g, Action::Cast(bl), &[], &[]);
    assert_eq!(g.power(bl), 6);
    // Patron of the Vein: a creature of any opponent dies.
    put(&mut g, 0, "Patron of the Vein");
    let v = put(&mut g, 2, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let p = g.power(bl);
    play(&mut g, Action::Cast(bolt), &[obj(v)], &[]);
    assert_eq!(g.obj(v).zone, Zone::Exile);
    assert_eq!(g.power(bl), p + 1);
}

#[test]
fn shattered_angel_sees_any_opponents_land() {
    let mut g = game4();
    put(&mut g, 0, "Shattered Angel");
    to_main1(&mut g, 4, 2);
    let l = hand(&mut g, 2, "Forest");
    let before = g.players[0].life;
    act(&mut g, Action::PlayLand(l));
    settle(&mut g, &[(0, Action::Yes)]);
    assert_eq!(g.players[0].life, before + 3);
}

#[test]
fn book_of_exalted_deeds_you_cant_lose_at_a_four_seat_table() {
    let mut g = game4();
    let book = put(&mut g, 0, "The Book of Exalted Deeds");
    let angel = put(&mut g, 0, "Serra Angel");
    play(&mut g, Action::Activate(book, 0), &[obj(angel)], &[]);
    g.players[0].life = 0;
    act(&mut g, Action::PassPriority);
    let _ = settle_auto(&mut g);
    assert!(!g.has_left(0), "seat 0 can't lose");
    g.players[1].life = 0;
    act(&mut g, Action::PassPriority);
    let _ = settle_auto(&mut g);
    assert!(g.has_left(1), "the others still can");
}

#[test]
fn angelic_field_marshal_lieutenant_with_your_commander() {
    let mut g = game4();
    let afm = put(&mut g, 0, "Angelic Field Marshal");
    assert_eq!(g.power(afm), 3);
    let cmd = g.commanders[0].expect("Bello");
    play(&mut g, Action::Cast(cmd), &[], &[]);
    assert_eq!(g.power(afm), 5);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    assert!(!g.keywords(theirs).has(bolt_core::Keywords::VIGILANCE));
}

#[test]
fn dismantling_wave_cycled_destroys_every_players_artifacts() {
    let mut g = game4();
    let rings: Vec<ObjId> = (0..4).map(|q| put(&mut g, q, "Sol Ring")).collect();
    let dw = hand(&mut g, 0, "Dismantling Wave");
    let n = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == dw))
        .expect("cycling");
    play(&mut g, n, &[], &[]);
    assert!(rings.iter().all(|&r| g.obj(r).zone == Zone::Graveyard));
}

#[test]
fn elspeth_and_masked_vandal_target_any_opponents_permanent() {
    let mut g = game4();
    let angel = put(&mut g, 3, "Serra Angel");
    let el = hand(&mut g, 0, "Elspeth, Storm Slayer");
    play(&mut g, Action::Cast(el), &[], &[]);
    g.objects[el.0 as usize].loyalty = 5;
    play(&mut g, Action::Loyalty(el, 2), &[obj(angel)], &[]);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    let ring = put(&mut g, 2, "Sol Ring");
    g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let mv = hand(&mut g, 0, "Masked Vandal");
    act(&mut g, Action::Cast(mv));
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_))
    {
        match g.pending {
            Pending::ChooseTarget(_) => {
                act(&mut g, Action::Target(obj(ring)));
            }
            Pending::Decide(_) => {
                let l = g.legal_actions();
                let a = *l
                    .iter()
                    .find(|a| matches!(a, Action::Yes | Action::Pick(_)))
                    .unwrap_or(&l[0]);
                act(&mut g, a);
            }
            _ => {
                act(&mut g, Action::PassPriority);
            }
        }
    }
    assert_eq!(g.obj(ring).zone, Zone::Exile);
}
