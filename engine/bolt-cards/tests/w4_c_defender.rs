//! Engine lane defender: a trigger remembers its defending or damaged player (CR 508.5, 603.10).
//! Helpers from tests/w4_pc12.rs.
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
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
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

fn at(id: ObjId) -> Target {
    Target::Object(id)
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Cards in the graveyards of seats 1, 2 and 3.
fn yards(g: &Game) -> Vec<usize> {
    (1..4).map(|q| g.players[q].graveyard.len()).collect()
}

/// Cards in the hands of seats 1, 2 and 3.
fn hands(g: &Game) -> Vec<usize> {
    (1..4).map(|q| g.players[q].hand.len()).collect()
}

/// Seat 0 attacks: each creature the player given. The attack triggers are on the stack after.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(c, q) in attacks {
        let a = if g.n_players() == 2 {
            Action::Attack(c)
        } else {
            Action::AttackPlayer(c, q)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Passes (no blocks) until something is on the stack: a combat damage trigger, say.
fn until_stack(g: &mut Game) {
    advance(g, |g| {
        !g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(g.pending, Pending::Priority(0));
}

/// Seat 0 casts the instant `name` at `to` and only it resolves: what was on the stack stays.
fn respond(g: &mut Game, name: &str, to: ObjId) {
    assert_eq!(g.pending, Pending::Priority(0));
    let below = g.items.len();
    assert!(below > 0, "nothing to respond to");
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    act(g, Action::Target(at(to)));
    while g.items.len() > below {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), below, "{name} resolved alone");
}

/// To seat 0's second main phase without blocks, the first legal answer to anything asked.
fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2);
}

/// Attaches Captain America's Shield to `to`.
fn shield(g: &mut Game, to: ObjId) {
    let shield = put(g, 0, "Captain America's Shield");
    let zcc = g.obj(to).zcc;
    g.objects[shield.0 as usize].attached_to = Some((to, zcc));
}

/// The attacker dies, is returned to hand, or comes back as a new object.
const GONE: [&str; 3] = ["Murder", "Unsummon", "Cloudshift"];

// ---- "Whenever this creature attacks, defending player ..." ----

#[test]
fn defending_player_is_known_after_the_attacker_is_gone() {
    for way in GONE {
        let mut g = multi(4);
        let nemesis = put(&mut g, 0, "Nemesis of Reason");
        attack(&mut g, &[(nemesis, 2)]);
        respond(&mut g, way, nemesis);
        settle(&mut g);
        assert_eq!(yards(&g), vec![0, 10, 0], "{way}");
    }
}

#[test]
fn a_lane_a_effect_knows_the_defending_player_after_the_attacker_is_gone() {
    // `W3cAWho::About`, as on Burakos, Party Leader.
    for way in GONE {
        let mut g = multi(4);
        let barret = put(&mut g, 0, "Barret Wallace");
        let bears = put(&mut g, 0, "Grizzly Bears");
        shield(&mut g, bears);
        attack(&mut g, &[(barret, 2)]);
        respond(&mut g, way, barret);
        settle(&mut g);
        assert_eq!(life(&g), vec![40, 40, 39, 40], "{way}");
    }
}

#[test]
fn two_attackers_keep_their_own_defending_players() {
    let mut g = multi(4);
    let nemesis = put(&mut g, 0, "Nemesis of Reason");
    let haunt = put(&mut g, 0, "The Haunt of Hightower");
    for q in 1..4 {
        hand(&mut g, q, "Grizzly Bears");
    }
    let before = hands(&g);
    attack(&mut g, &[(nemesis, 2), (haunt, 3)]);
    respond(&mut g, "Murder", nemesis);
    respond(&mut g, "Unsummon", haunt);
    settle(&mut g);
    assert_eq!(yards(&g), vec![0, 10, 1]);
    assert_eq!(hands(&g), vec![before[0], before[1], before[2] - 1]);
}

#[test]
fn an_attacked_planeswalkers_controller_is_the_defending_player() {
    // CR 508.5.
    let mut g = multi(4);
    let nemesis = put(&mut g, 0, "Nemesis of Reason");
    let walker = put(&mut g, 2, "Garruk Wildspeaker");
    g.objects[walker.0 as usize].loyalty = 5;
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlaneswalker(nemesis, walker));
    act(&mut g, Action::FinishAttacks);
    respond(&mut g, "Murder", nemesis);
    settle(&mut g);
    assert_eq!(yards(&g), vec![0, 10, 0]);
}

#[test]
fn nobody_stands_in_for_a_defending_player_who_left() {
    // CR 800.4a: the ability does nothing to a player who left, and nobody takes their place.
    let mut g = multi(4);
    let nemesis = put(&mut g, 0, "Nemesis of Reason");
    attack(&mut g, &[(nemesis, 2)]);
    g.concede(2);
    settle(&mut g);
    assert_eq!((yards(&g)[0], yards(&g)[2]), (0, 0));

    // Its effect asks for the source's defending player as it resolves.
    let count = |g: &Game| [0, 1, 3].map(|p| g.permanents(p).count());
    let mut g = multi(4);
    let bane = put(&mut g, 0, "Bane of Bala Ged");
    let before = count(&g);
    attack(&mut g, &[(bane, 2)]);
    g.concede(2);
    settle(&mut g);
    assert_eq!(count(&g), before);
}

#[test]
fn an_equipments_defending_player_outlives_the_equipped_creature() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    shield(&mut g, bears);
    put(&mut g, 1, "Aegis Turtle");
    let theirs = put(&mut g, 2, "Aegis Turtle");
    attack(&mut g, &[(bears, 2)]);
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert_eq!(object_targets(&g), vec![theirs]);
        act(&mut g, Action::Target(at(theirs)));
    }
    respond(&mut g, "Murder", bears);
    settle(&mut g);
    assert!(g.obj(theirs).tapped);
}

#[test]
fn afflict_knows_the_defending_player_after_the_attacker_is_gone() {
    let mut g = multi(4);
    let neheb = put(&mut g, 0, "Neheb, the Eternal");
    let turtle = put(&mut g, 2, "Aegis Turtle");
    attack(&mut g, &[(neheb, 2)]);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::DeclareBlockers(2));
    act(
        &mut g,
        Action::Block {
            blocker: turtle,
            attacker: neheb,
        },
    );
    act(&mut g, Action::FinishBlocks);
    respond(&mut g, "Murder", neheb);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
}

/// Resolves everything, answering whom each creature put in attacking attacks with `whom` in order.
fn choosing(g: &mut Game, whom: &[usize]) {
    let mut left = whom.to_vec();
    run(g, |g| {
        if matches!(g.decision, Some(Decision::ChooseOpponent { .. })) {
            assert_eq!(g.pending, Pending::Decide(0), "its controller chooses");
            assert!(!left.is_empty(), "asked too often");
            return Action::ChoosePlayer(left.remove(0));
        }
        first(g)
    });
    assert!(left.is_empty(), "not asked for {left:?}");
}

/// Whom each of these attacks, in seat order. All of them are attacking.
fn attacked(g: &Game, who: &[ObjId]) -> Vec<usize> {
    let c = g.combat.as_ref().expect("combat");
    assert!(who.iter().all(|x| c.attackers.contains(x)), "attacking");
    let mut v: Vec<usize> = who.iter().map(|&x| g.defending_player(x)).collect();
    v.sort_unstable();
    v
}

#[test]
fn the_controller_chooses_whom_attacking_tokens_attack() {
    // CR 508.4: one at a time, and not only the player its source attacks.
    for (name, token, whom) in [
        ("Hero of Bladehold", "Soldier", [3, 1].as_slice()),
        ("Skyknight Vanguard", "Soldier", [1].as_slice()),
        ("General Kreat, the Boltbringer", "Goblin", [3].as_slice()),
        ("Suki, Kyoshi Warrior", "Ally", [2].as_slice()),
    ] {
        let mut g = multi(4);
        let source = put(&mut g, 0, name);
        attack(&mut g, &[(source, 2)]);
        choosing(&mut g, whom);
        let mut want = whom.to_vec();
        want.sort_unstable();
        assert_eq!(attacked(&g, &tokens(&g, 0, token)), want, "{name}");
        assert_eq!(attacked(&g, &[source]), vec![2]);
    }
}

#[test]
fn with_one_opponent_nobody_is_asked_whom_a_token_attacks() {
    let mut g = game2();
    let hero = put(&mut g, 0, "Hero of Bladehold");
    attack(&mut g, &[(hero, 1)]);
    choosing(&mut g, &[]);
    assert_eq!(attacked(&g, &tokens(&g, 0, "Soldier")), vec![1, 1]);

    let mut g = multi(4);
    let hero = put(&mut g, 0, "Hero of Bladehold");
    g.concede(1);
    g.concede(3);
    attack(&mut g, &[(hero, 2)]);
    choosing(&mut g, &[]);
    assert_eq!(attacked(&g, &tokens(&g, 0, "Soldier")), vec![2, 2]);
}

#[test]
fn attacking_that_player_isnt_a_choice() {
    let mut g = multi(4);
    let light = put(&mut g, 0, "Soaring Lightbringer");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(light, 2), (bear, 3)]);
    choosing(&mut g, &[]);
    assert_eq!(attacked(&g, &tokens(&g, 0, "Glimmer")), vec![2, 3]);
}

#[test]
fn a_creature_attacking_a_player_who_left_isnt_attacking() {
    // CR 508.4a.
    let mut g = multi(4);
    let light = put(&mut g, 0, "Soaring Lightbringer");
    attack(&mut g, &[(light, 2)]);
    g.concede(2);
    choosing(&mut g, &[]);
    let glimmer = tokens(&g, 0, "Glimmer");
    assert_eq!(glimmer.len(), 1);
    assert!(g.obj(glimmer[0]).tapped);
    let attacking = |g: &Game, x: ObjId| g.combat.as_ref().is_some_and(|c| c.attackers.contains(&x));
    assert!(!attacking(&g, glimmer[0]));

    let mut g = multi(4);
    let kaalia = put(&mut g, 0, "Kaalia of the Vast");
    let angel = hand(&mut g, 0, "Serra Angel");
    attack(&mut g, &[(kaalia, 2)]);
    g.concede(2);
    with_angel(&mut g, angel);
    assert_eq!((zone(&g, angel), g.obj(angel).tapped), (Zone::Battlefield, true));
    assert!(!attacking(&g, angel));
}

/// Resolves everything, with `angel` for Kaalia.
fn with_angel(g: &mut Game, angel: ObjId) {
    run(g, |g| match g.decision {
        Some(Decision::CreatureFromHandAttacking { .. }) => Action::Pick(angel),
        _ => first(g),
    });
}

/// With seat 0's attack triggers on the stack, seat 2's Portal Mage turns `attacker` to `to`. Everything
/// resolves, with `angel` for Kaalia.
fn turn_attack(g: &mut Game, attacker: ObjId, to: Action, angel: Option<ObjId>) {
    let mage = hand(g, 2, "Portal Mage");
    while g.pending != Pending::Priority(2) {
        act(g, Action::PassPriority);
    }
    act(g, Action::Cast(mage));
    let mut asked = false;
    run(g, |g| {
        let l = g.legal_actions();
        match (&g.decision, angel) {
            (Some(Decision::LpPaReselectAttack { .. }), _) => {
                asked = true;
                return to;
            }
            (Some(Decision::CreatureFromHandAttacking { .. }), Some(x)) => return Action::Pick(x),
            _ => {}
        }
        let aim = Action::Target(at(attacker));
        if l.contains(&aim) {
            aim
        } else {
            l[0]
        }
    });
    assert!(asked);
}

#[test]
fn a_reselected_attack_doesnt_change_who_was_attacked() {
    // CR 508.7a: "it's still considered to have attacked the player" chosen as it was declared.
    for walker in [false, true] {
        let mut g = multi(4);
        let garruk = put(&mut g, 3, "Garruk Wildspeaker");
        g.objects[garruk.0 as usize].loyalty = 5;
        let to = if walker {
            Action::Pick(garruk)
        } else {
            Action::ChoosePlayer(3)
        };
        let brain = put(&mut g, 0, "Elder Brain");
        let held = [2, 3].map(|q| hand(&mut g, q, "Grizzly Bears"));
        attack(&mut g, &[(brain, 2)]);
        turn_attack(&mut g, brain, to, None);
        assert_eq!(held.map(|c| zone(&g, c)), [Zone::Exile, Zone::Hand], "{to:?}");
    }

    let mut g = multi(4);
    let kaalia = put(&mut g, 0, "Kaalia of the Vast");
    let angel = hand(&mut g, 0, "Serra Angel");
    attack(&mut g, &[(kaalia, 2)]);
    turn_attack(&mut g, kaalia, Action::ChoosePlayer(3), Some(angel));
    assert_eq!(
        (attacked(&g, &[kaalia]), attacked(&g, &[angel])),
        (vec![3], vec![2])
    );
}

#[test]
fn attacking_a_planeswalker_isnt_attacking_a_player() {
    for n in [2, 4] {
        for name in ["Elder Brain", "Kaalia of the Vast"] {
            let mut g = game_n(n);
            g.multi_combat = n > 2;
            let source = put(&mut g, 0, name);
            hand(&mut g, 0, "Serra Angel");
            let garruk = put(&mut g, 1, "Garruk Wildspeaker");
            g.objects[garruk.0 as usize].loyalty = 5;
            advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
            act(&mut g, Action::AttackPlaneswalker(source, garruk));
            act(&mut g, Action::FinishAttacks);
            assert!(g.items.iter().all(|t| t.source != source), "{name} at {n}");
        }
    }
}

#[test]
fn a_reselected_attack_moves_silumgars_defending_player() {
    // CR 508.5: "defending player" is whoever the other Dragon is attacking.
    let mut g = multi(4);
    put(&mut g, 0, "Silumgar, the Drifting Death");
    let dragon = put(&mut g, 0, "Dromoka, the Eternal");
    let bears = [2, 3].map(|q| put(&mut g, q, "Grizzly Bears"));
    attack(&mut g, &[(dragon, 2)]);
    turn_attack(&mut g, dragon, Action::ChoosePlayer(3), None);
    assert_eq!(bears.map(|b| g.power(b)), [2, 1]);
}

#[test]
fn what_a_planeswalker_does_after_the_attack_doesnt_matter() {
    // CR 508.5: "the controller of the planeswalker that creature was attacking before".
    for leaves in [true, false] {
        let mut g = multi(4);
        let nemesis = put(&mut g, 0, "Nemesis of Reason");
        let walker = put(&mut g, 2, "Garruk Wildspeaker");
        g.objects[walker.0 as usize].loyalty = 5;
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        act(&mut g, Action::AttackPlaneswalker(nemesis, walker));
        act(&mut g, Action::FinishAttacks);
        if leaves {
            g.move_card(walker, Zone::Exile);
        } else {
            g.objects[walker.0 as usize].controller = 3;
        }
        settle(&mut g);
        assert_eq!(yards(&g), vec![0, 10, 0], "leaves: {leaves}");
    }
}

#[test]
fn a_battles_protector_is_the_defending_player() {
    let mut g = multi(4);
    let nemesis = put(&mut g, 0, "Nemesis of Reason");
    let battle = put(&mut g, 0, "Invasion of Ikoria // Zilortha, Apex of Ikoria");
    let zcc = g.obj(battle).zcc;
    g.objects[battle.0 as usize].defense = 6;
    g.protectors.retain(|e| e.0 != battle);
    g.protectors.push((battle, zcc, 3));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlaneswalker(nemesis, battle));
    act(&mut g, Action::FinishAttacks);
    respond(&mut g, "Murder", nemesis);
    settle(&mut g);
    assert_eq!(yards(&g), vec![0, 0, 10]);
}

#[test]
fn a_reselected_attack_moves_the_defending_player() {
    // CR 508.5: the player it's attacking as the ability resolves. Right before the fix too.
    let mut g = multi(4);
    let nemesis = put(&mut g, 0, "Nemesis of Reason");
    let mage = hand(&mut g, 2, "Portal Mage");
    attack(&mut g, &[(nemesis, 2)]);
    while g.pending != Pending::Priority(2) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(mage));
    let mut asked = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::LpPaReselectAttack { .. })) {
            asked = true;
            return Action::ChoosePlayer(3);
        }
        l.iter()
            .copied()
            .find(|a| *a == Action::Target(at(nemesis)))
            .unwrap_or(l[0])
    });
    assert!(asked);
    assert_eq!(yards(&g), vec![0, 0, 10]);
}

// ---- "Whenever this creature deals combat damage to a player, that player ..." ----

#[test]
fn the_damaged_player_is_known_after_the_creature_is_gone() {
    for way in GONE {
        let mut g = multi(4);
        let reaver = put(&mut g, 0, "Liliana's Reaver");
        for q in 1..4 {
            hand(&mut g, q, "Grizzly Bears");
        }
        let before = hands(&g);
        attack(&mut g, &[(reaver, 2)]);
        until_stack(&mut g);
        respond(&mut g, way, reaver);
        settle(&mut g);
        assert_eq!(hands(&g), vec![before[0], before[1] - 1, before[2]], "{way}");
    }
}

#[test]
fn a_lane_a_effect_knows_the_damaged_player_after_the_creature_is_gone() {
    let mut g = multi(4);
    let marauder = put(&mut g, 0, "Graveblade Marauder");
    graveyard(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(marauder, 2)]);
    until_stack(&mut g);
    respond(&mut g, "Unsummon", marauder);
    settle(&mut g);
    // 1 combat damage and 1 creature card.
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn creatures_damaging_different_players_each_record_theirs() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Liliana's Reaver");
    let b = put(&mut g, 0, "Liliana's Reaver");
    attack(&mut g, &[(a, 3), (b, 2)]);
    until_stack(&mut g);
    let mut about: Vec<_> = g.items.iter().map(|t| (t.source, t.about)).collect();
    about.sort_by_key(|e| e.0 .0);
    assert_eq!(about, vec![(a, Some(3)), (b, Some(2))]);
}

#[test]
fn a_watcher_knows_which_player_another_creature_damaged() {
    // Captain N'ghathrod stays home: "that player" is the one the other Horror hit.
    let mut g = multi(4);
    put(&mut g, 0, "Captain N'ghathrod");
    let nemesis = put(&mut g, 0, "Nemesis of Reason"); // a Horror
    attack(&mut g, &[(nemesis, 2)]);
    to_main2(&mut g);
    assert_eq!(yards(&g), vec![0, 13, 0], "10 as it attacked, 3 for the damage");
}

/// A Liliana's Reaver with double strike, and two more cards in each opponent's hand.
fn double_striker(g: &mut Game) -> ObjId {
    let reaver = put(g, 0, "Liliana's Reaver");
    let k = g.obj(reaver).granted.with(Keywords::DOUBLE_STRIKE);
    g.objects[reaver.0 as usize].granted = k;
    for q in 1..4 {
        for _ in 0..2 {
            hand(g, q, "Grizzly Bears");
        }
    }
    reaver
}

#[test]
fn double_strike_damages_the_same_player_twice() {
    let mut g = multi(4);
    let reaver = double_striker(&mut g);
    let before = hands(&g);
    attack(&mut g, &[(reaver, 2)]);
    to_main2(&mut g);
    assert_eq!(hands(&g), vec![before[0], before[1] - 2, before[2]]);
    assert_eq!(life(&g), vec![40, 40, 32, 40]);

    // Gone after the first strike damage: its trigger is still about seat 2.
    let mut g = multi(4);
    let reaver = double_striker(&mut g);
    let before = hands(&g);
    attack(&mut g, &[(reaver, 2)]);
    until_stack(&mut g);
    assert_eq!(g.step, Step::FirstStrikeDamage);
    respond(&mut g, "Unsummon", reaver);
    to_main2(&mut g);
    assert_eq!(hands(&g), vec![before[0], before[1] - 1, before[2]]);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
}

#[test]
fn nobody_stands_in_for_a_damaged_player_who_left() {
    // The first strike damage kills the player: nobody else discards or is damaged.
    let mut g = multi(4);
    let reaver = double_striker(&mut g);
    let before = hands(&g);
    g.players[2].life = 4;
    attack(&mut g, &[(reaver, 2)]);
    to_main2(&mut g);
    assert!(g.has_left(2));
    assert_eq!((hands(&g)[0], hands(&g)[2]), (before[0], before[2]));
    assert_eq!((life(&g)[1], life(&g)[3]), (40, 40));
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1, "you still create the token");

    // The player concedes with the trigger on the stack.
    let mut g = multi(4);
    let slasher = put(&mut g, 0, "Unstoppable Slasher");
    attack(&mut g, &[(slasher, 2)]);
    until_stack(&mut g);
    g.concede(2);
    let theirs = life(&g)[2];
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, theirs, 40]);
}

// ---- Two players: nothing changes ----

#[test]
fn two_player_games_record_no_player() {
    // With two players the player is always the opponent and nothing is written on the trigger, so
    // it's the same game as before. Right before the fix too.
    let quiet = |g: &Game| g.items.iter().chain(&g.triggered).all(|t| t.about.is_none());
    for way in ["", "Murder", "Unsummon", "Cloudshift"] {
        let mut g = game2();
        let nemesis = put(&mut g, 0, "Nemesis of Reason");
        attack(&mut g, &[(nemesis, 1)]);
        assert!(!g.items.is_empty() && quiet(&g));
        if !way.is_empty() {
            respond(&mut g, way, nemesis);
        }
        settle(&mut g);
        assert_eq!(g.players[1].graveyard.len(), 10, "{way}");

        let mut g = game2();
        let reaver = put(&mut g, 0, "Liliana's Reaver");
        hand(&mut g, 1, "Grizzly Bears");
        let before = g.players[1].hand.len();
        attack(&mut g, &[(reaver, 1)]);
        until_stack(&mut g);
        assert!(quiet(&g));
        if !way.is_empty() {
            respond(&mut g, way, reaver);
        }
        settle(&mut g);
        assert_eq!(g.players[1].hand.len(), before - 1, "{way}");
        assert_eq!(life(&g), vec![40, 36]);
    }
}

// ---- Cards exiled with a permanent that was sacrificed as a cost: Izzet Chemister ----

#[test]
fn every_lane_defender_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_DEFENDER_SCRIPTED {
        supported(name);
    }
}

/// Izzet Chemister's first ability, exiling `card`; it's untapped again before and not resolved yet.
fn exile_with(g: &mut Game, chemister: ObjId, card: ObjId) {
    g.objects[chemister.0 as usize].tapped = false;
    act(g, Action::Activate(chemister, 0));
    act(g, Action::Target(at(card)));
}

/// Its second ability: whether anything can be cast as it resolves. Stops there if so.
fn sacrifice_opens_a_window(g: &mut Game, chemister: ObjId) -> bool {
    g.objects[chemister.0 as usize].tapped = false;
    act(g, Action::Activate(chemister, 1));
    assert_eq!(zone(g, chemister), Zone::Graveyard, "sacrificed as a cost");
    while !g.items.is_empty() {
        if matches!(g.pending, Pending::FreeCast(_)) {
            return true;
        }
        act(g, Action::PassPriority);
    }
    matches!(g.pending, Pending::FreeCast(_))
}

#[test]
fn izzet_chemister_casts_what_it_exiled_after_its_sacrifice() {
    for n in [2, 4] {
        let mut g = multi(n);
        let chemister = put(&mut g, 0, "Izzet Chemister");
        let strike = graveyard(&mut g, 0, "Lightning Strike");
        let divination = graveyard(&mut g, 0, "Divination");
        for card in [strike, divination] {
            exile_with(&mut g, chemister, card);
            settle(&mut g);
            assert_eq!(zone(&g, card), Zone::Exile);
        }
        let cards = g.players[0].hand.len();
        assert!(sacrifice_opens_a_window(&mut g, chemister), "{n} seats");
        act(&mut g, Action::Cast(strike));
        act(&mut g, Action::Target(Target::Player(n - 1)));
        act(&mut g, Action::Cast(divination));
        settle(&mut g);
        assert_eq!(life(&g)[n - 1], 37);
        assert_eq!(g.players[0].hand.len(), cards + 2);
        let lands = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
        assert_eq!(lands, 4, "only the abilities were paid for");
    }
}

#[test]
fn a_blinked_izzet_chemister_is_a_new_object() {
    // CR 400.7: blinked with its ability on the stack, the card is exiled with the old one.
    let mut g = multi(4);
    let chemister = put(&mut g, 0, "Izzet Chemister");
    let strike = graveyard(&mut g, 0, "Lightning Strike");
    exile_with(&mut g, chemister, strike);
    respond(&mut g, "Cloudshift", chemister);
    settle(&mut g);
    assert_eq!(zone(&g, strike), Zone::Exile);
    let now = (chemister, g.obj(chemister).zcc);
    assert!(g.exiled_with.iter().all(|e| (e.0, e.1) != now));
    assert!(!sacrifice_opens_a_window(&mut g, chemister));
    assert_eq!(zone(&g, strike), Zone::Exile);

    // Blinked after the card was exiled: the same.
    let mut g = multi(4);
    let chemister = put(&mut g, 0, "Izzet Chemister");
    let strike = graveyard(&mut g, 0, "Lightning Strike");
    let divination = graveyard(&mut g, 0, "Divination");
    exile_with(&mut g, chemister, strike);
    settle(&mut g);
    exile_with(&mut g, chemister, divination);
    respond(&mut g, "Cloudshift", chemister);
    settle(&mut g);
    assert!(!sacrifice_opens_a_window(&mut g, chemister));
}
