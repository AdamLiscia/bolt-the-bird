//! Multiplayer phase 2, lane PB: each of the lane's cards whose text mentions opponents or players,
//! in a 4-seat Commander game on the CMD pool: who is hit, who chooses, who is asked.
#![allow(dead_code)]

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
