//! Push 4 core piece dmgtrig2. Scripts in src/scripts/w4_c_dmgtrig2.rs. Helpers copied from tests/w4_c_dmgtrig.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ManaSource, ObjId, Pending, Step, Target, Zone,
};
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
    game_seeded(n, k, 7)
}

/// `game_with` on another seed.
fn game_seeded(n: usize, k: usize, seed: u64) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, seed, 0);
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

/// Seat 0's next attack: `attackers` at seat `q`, each blocked as in `blocks` (blocker, attacker), then
/// on to the second main phase. Triggers and decisions are answered with `f`.
fn fight(
    g: &mut Game,
    q: usize,
    attackers: &[ObjId],
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    declare(g, q, attackers);
    let mut left = blocks.to_vec();
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => match left.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            _ => f(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "every block was made");
}

fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// `p` casts Lightning Bolt at `t`: the active player, with an empty stack.
fn bolt(g: &mut Game, p: usize, t: Target) {
    let card = hand(g, p, "Lightning Bolt");
    cast_with(g, card, pick(vec![t]));
}

/// The life seat `p` loses to `f`.
fn lost(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> i32 {
    let before = g.players[p].life;
    f(g);
    before - g.players[p].life
}

fn equip_to(g: &mut Game, gear: ObjId, on: ObjId) {
    act(g, Action::Activate(gear, 0));
    run(g, pick(vec![obj(on)]));
    let zcc = g.obj(on).zcc;
    assert_eq!(g.obj(gear).attached_to, Some((on, zcc)));
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// The change of each player's life by `f`.
fn change(g: &mut Game, f: impl FnOnce(&mut Game)) -> Vec<i32> {
    let before = life(g);
    f(g);
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

/// Puts the Aura or Equipment `name` of player `p` on `host`.
fn put_on(g: &mut Game, p: usize, name: &str, host: ObjId) -> ObjId {
    let x = put(g, p, name);
    let zcc = g.obj(host).zcc;
    g.objects[x.0 as usize].attached_to = Some((host, zcc));
    x
}

/// `multi` with `k` of each basic land per player, on this seed.
fn seeded(n: usize, k: usize, seed: u64) -> Game {
    let mut g = game_seeded(n, k, seed);
    g.multi_combat = n > 2;
    g
}

/// Passes until the stack's top entry has resolved, with triggers waiting for a target answered by `f`.
fn resolve_one(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let top = g.items.last().expect("something to resolve").clone();
    while g.items.contains(&top) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = f(g);
        act(g, a);
    }
}

const SEAT1: Target = Target::Player(1);
const SEAT2: Target = Target::Player(2);
const SEAT3: Target = Target::Player(3);

/// Goads `c` for a long time (seat 0 did it).
fn goad(g: &mut Game, c: ObjId) {
    let (zcc, until) = (g.obj(c).zcc, g.turn + 8);
    g.goaded.push((c, zcc, until, 0));
}

fn skulk(g: &mut Game, c: ObjId) {
    let (zcc, turn) = (g.obj(c).zcc, g.turn);
    g.w4c_dmgtrig2.skulk.push((c, zcc, turn));
}

/// The active player's next attack, each attacker at its own player, unblocked; then on to the second
/// main phase, with triggers answered by `f`.
fn attack_each(g: &mut Game, attacks: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(a, q) in attacks {
        act(g, Action::AttackPlayer(a, q));
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.obj(id).counters
}

fn cards(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Passes priority until seat `p` has it, in the same step.
fn priority_to(g: &mut Game, p: usize) {
    let step = g.step;
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
        assert_eq!(g.step, step);
    }
}

#[test]
fn every_lane_w4_c_dmgtrig2_card_is_supported() {
    // Parked:
    // Cramped Vents // Access Maze: [needs:alt-cost] "Once during each of your turns, you may cast a spell from your hand by paying life equal to its mana value rather than paying its mana cost." The first door is ready: `excess(ExcessDeal::Damage { slot: 0, n: 6 }, vec![Effect::GainLifeAmount])`
    // Orbital Plunge: [needs:token=lander] excess damage is ready
    // Bolg of the North: [needs:token=goblin_army, 0/0 black Goblin Army] everything else exists
    // Violent Echoes: [needs:token=jace, blue Jace planeswalker][needs:other] empower Jace X
    for name in bolt_cards::scripts::W4_C_DMGTRIG2_SCRIPTED {
        supported(name);
    }
}

#[test]
fn the_piece_is_off_without_its_cards() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    bolt(&mut g, 0, obj(bear));
    assert!(!g.w4c_dmgtrig2.on && g.w4c_dmgtrig2.excess.is_empty());
}

#[test]
fn puppet_master_makes_a_treasure_for_each_player_hit() {
    // Seat 1's three goaded creatures: two hit seat 2 and one seat 3.
    let mut g = multi(4);
    put(&mut g, 0, "Puppet Master, String Puller");
    let bears: Vec<ObjId> = (0..4).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
    for &b in &bears[..3] {
        goad(&mut g, b);
    }
    turn_of(&mut g, 4, 1);
    let attacks = [(bears[0], 2), (bears[1], 2), (bears[2], 3)];
    attack_each(&mut g, &attacks, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2, "once for each player");
}

#[test]
fn puppet_master_ignores_damage_to_you_and_creatures_not_goaded() {
    let mut g = multi(4);
    put(&mut g, 0, "Puppet Master, String Puller");
    let (goaded, free) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Memnite"));
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(goaded, 0));
    act(&mut g, Action::AttackPlayer(free, 2));
    act(&mut g, Action::FinishAttacks);
    goad(&mut g, goaded); // only now, so that it could attack seat 0
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), [38, 40, 39, 40]);
    assert!(tokens(&g, 0, "Treasure").is_empty());
}

#[test]
fn puppet_master_goads_a_creature_that_cant_block() {
    let mut g = multi(4);
    let master = put(&mut g, 0, "Puppet Master, String Puller");
    let bear = put(&mut g, 2, "Grizzly Bears");
    declare(&mut g, 2, &[master]);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert!(g.is_goaded(bear));
    assert_eq!(life(&g), [40, 40, 38, 40], "not blocked");
    turn_of(&mut g, 5, 2);
    assert!(g.is_goaded(bear), "until seat 0's next turn");
}

#[test]
fn donna_noble_triggers_for_herself_and_her_partner() {
    let mut g = multi(4);
    let donna = put(&mut g, 0, "Donna Noble");
    let (partner, other) = (put(&mut g, 0, "Fire Elemental"), put(&mut g, 0, "Serra Angel"));
    let (dz, pz) = (g.obj(donna).zcc, g.obj(partner).zcc);
    g.objects[donna.0 as usize].paired_with = Some((partner, pz));
    g.objects[partner.0 as usize].paired_with = Some((donna, dz));
    let c = change(&mut g, |g| {
        let b = hand(g, 0, "Lightning Bolt");
        cast_with(g, b, pick(vec![obj(partner), SEAT2]));
    });
    assert_eq!(c, [0, 0, -3, 0]);
    let c = change(&mut g, |g| {
        let b = hand(g, 0, "Lightning Bolt");
        cast_with(g, b, pick(vec![obj(other), SEAT2]));
    });
    assert_eq!(c, [0; 4], "not a creature she's paired with");
    // Both at once, and both die: two triggers, each with its own target.
    let act_card = hand(&mut g, 0, "Blasphemous Act");
    let mut targets = vec![SEAT1, SEAT3];
    let c = change(&mut g, |g| {
        cast_with(g, act_card, |g| match g.pending {
            Pending::ChooseTarget(_) => {
                assert!(!g.legal_actions().contains(&Action::Target(Target::Player(0))));
                Action::Target(targets.pop().expect("two targets"))
            }
            _ => first(g),
        })
    });
    assert_eq!(c, [0, -13, 0, -13]);
}

#[test]
fn the_beast_steals_a_creature_that_hits_its_owner() {
    let mut g = multi(4);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Memnite");
    let beast = hand(&mut g, 0, "The Beast, Deathless Prince");
    cast_with(&mut g, beast, pick(vec![obj(bear)]));
    assert_eq!(g.obj(bear).controller, 0);
    assert!(g.keywords(bear).has(Keywords::MENACE.with(Keywords::HASTE)));
    assert!(g.obj(beast).tapped);
    assert_eq!(g.obj(beast).stun, 6);
    let hand_before = cards(&g, 0);
    attack_each(&mut g, &[(bear, 1), (mine, 1)], first);
    assert_eq!(
        cards(&g, 0),
        hand_before + 1,
        "only the creature its owner was hit by"
    );
    assert_eq!((g.obj(beast).tapped, g.obj(beast).stun), (true, 5));
}

#[test]
fn the_beast_triggers_for_each_creature_but_not_for_another_player() {
    let mut g = multi(4);
    put(&mut g, 0, "The Beast, Deathless Prince");
    let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
    for &b in &bears {
        g.objects[b.0 as usize].controller = 0;
    }
    let before = cards(&g, 0);
    attack_each(&mut g, &[(bears[0], 1), (bears[1], 1), (bears[2], 2)], first);
    assert_eq!(cards(&g, 0), before + 2);
}

#[test]
fn the_master_triggers_for_each_skulking_creature() {
    let mut g = multi(4);
    let master = put(&mut g, 0, "The Master, Mesmerist");
    let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
    let big = put(&mut g, 1, "Fire Elemental");
    let guard = put(&mut g, 2, "Vampire Nighthawk"); // 2/3
    turn_of(&mut g, 4, 1);
    priority_to(&mut g, 0);
    act(&mut g, Action::Activate(master, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&bears[0]) && offered.contains(&guard) && !offered.contains(&big));
    run(&mut g, pick(vec![obj(bears[0])]));
    assert!(g.is_goaded(bears[0]));
    skulk(&mut g, bears[1]);
    let before = cards(&g, 0);
    attack_each(&mut g, &[(bears[0], 2), (bears[1], 2), (bears[2], 3)], first);
    assert_eq!((counters(&g, master), cards(&g, 0)), (2, before + 2), "each one");
}

#[test]
fn skulk_keeps_creatures_with_greater_power_from_blocking() {
    let mut g = multi(4);
    put(&mut g, 0, "The Master, Mesmerist");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let (same, big) = (put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Fire Elemental"));
    skulk(&mut g, bear);
    declare(&mut g, 2, &[bear]);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    let blocks = g.legal_actions();
    let by = |blocker| Action::Block {
        blocker,
        attacker: bear,
    };
    assert!(blocks.contains(&by(same)) && !blocks.contains(&by(big)));
}

#[test]
fn the_red_terror_grows_once_for_each_red_source() {
    let mut g = multi(4);
    let terror = put(&mut g, 0, "The Red Terror");
    bolt(&mut g, 0, SEAT1);
    assert_eq!(counters(&g, terror), 1);
    // Damage to many at once is one trigger. (The Act kills 4/3s, so the Terror needs the counters.)
    g.objects[terror.0 as usize].counters = 20;
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 2, "Grizzly Bears");
    let act_card = hand(&mut g, 0, "Blasphemous Act");
    cast_with(&mut g, act_card, first);
    assert_eq!(counters(&g, terror), 21);
    // Two red attackers and one that isn't: one each for the red ones.
    let (red, white) = (put(&mut g, 0, "Fire Elemental"), put(&mut g, 0, "Serra Angel"));
    attack_each(&mut g, &[(terror, 1), (red, 2), (white, 3)], first);
    assert_eq!(counters(&g, terror), 23);
    // Someone else's red source.
    turn_of(&mut g, 4, 1);
    bolt(&mut g, 1, SEAT2);
    assert_eq!(counters(&g, terror), 23);
}

#[test]
fn strax_fights_a_creature_of_a_random_player() {
    let mut fought = [0; 4];
    for seed in 0..40 {
        let mut g = seeded(4, 5, seed);
        let strax = put(&mut g, 0, "Strax, Sontaran Nurse");
        let ring = put(&mut g, 0, "Sol Ring");
        let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        act(&mut g, Action::ActivateWith(strax, 0, ring));
        run(&mut g, |g| {
            if let Pending::ChooseTarget(_) = g.pending {
                let offered = object_targets(g);
                assert_eq!(offered.len(), 1, "one player's creatures, not Strax");
                assert!(bears.contains(&offered[0]));
            }
            first(g)
        });
        assert!(!alive(&g, ring));
        let dead: Vec<usize> = (0..4).filter(|&p| !alive(&g, bears[p])).collect();
        assert_eq!(dead.len(), 1);
        fought[dead[0]] += 1;
        assert_eq!((g.obj(strax).damage, counters(&g, strax)), (2, 1));
    }
    assert!(fought.iter().all(|&n| n > 0), "any player, you too: {fought:?}");
}

#[test]
fn strax_grows_for_each_creature_damaged_at_once() {
    let mut g = multi(4);
    let strax = put(&mut g, 0, "Strax, Sontaran Nurse");
    let (a, b) = (put(&mut g, 2, "Grizzly Bears"), put(&mut g, 2, "Grizzly Bears"));
    fight(&mut g, 2, &[strax], &[(a, strax), (b, strax)], first);
    assert!(!alive(&g, a) && !alive(&g, b));
    assert_eq!(counters(&g, strax), 2);
}

#[test]
fn foot_chopper_makes_a_ninja_and_trades_it_for_cards() {
    let mut g = multi(4);
    let chopper = hand(&mut g, 0, "Foot Chopper");
    cast_with(&mut g, chopper, first);
    let ninja = tokens(&g, 0, "Ninja")[0];
    assert_eq!(g.obj(chopper).attached_to, Some((ninja, g.obj(ninja).zcc)));
    assert!(g.keywords(ninja).has(Keywords::FLYING));
    let elemental = put(&mut g, 0, "Fire Elemental");
    equip_to(&mut g, chopper, elemental);
    let before = cards(&g, 0);
    attack_each(&mut g, &[(elemental, 3)], no_or_first);
    assert!(alive(&g, elemental));
    assert_eq!(cards(&g, 0), before, "declined");

    let mut g = multi(4);
    let elemental = put(&mut g, 0, "Fire Elemental");
    put_on(&mut g, 0, "Foot Chopper", elemental);
    let before = cards(&g, 0);
    attack_each(&mut g, &[(elemental, 3)], yes_or_first);
    assert!(!alive(&g, elemental));
    assert_eq!(cards(&g, 0), before + 5, "its power as it last was");
}

#[test]
fn blazing_sunsteel_counts_opponents_and_deals_the_damage_back() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        put_on(&mut g, 0, "Blazing Sunsteel", bear);
        assert_eq!((g.power(bear), g.toughness(bear)), (1 + n as i32, 2));
        // It dies, and deals the damage all the same.
        let c = change(&mut g, |g| {
            let b = hand(g, 0, "Lightning Bolt");
            cast_with(g, b, pick(vec![obj(bear), SEAT1]));
        });
        assert!(!alive(&g, bear));
        let mut want = vec![0; n];
        want[1] = -3;
        assert_eq!(c, want);
    }
}

#[test]
fn the_rani_marks_as_she_enters_and_investigates() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2; // seat 1, or seat 2 of four
        let bear = put(&mut g, q, "Grizzly Bears");
        let plain = put(&mut g, q, "Grizzly Bears");
        let rani = hand(&mut g, 0, "The Rani");
        cast_with(&mut g, rani, pick(vec![obj(bear)]));
        let mark = tokens(&g, 0, "Mark of the Rani");
        assert_eq!(mark.len(), 1);
        assert_eq!(g.obj(mark[0]).attached_to, Some((bear, g.obj(bear).zcc)));
        assert_eq!((g.power(bear), g.power(plain)), (4, 2));
        assert!(g.is_goaded(bear) && !g.is_goaded(plain));
        // It hits one of your opponents (a Clue for you), or you with nobody else to attack.
        turn_of(&mut g, 3 + q as u32, q);
        let hit = if n == 2 { 0 } else { 1 };
        fight(&mut g, hit, &[bear], &[], first);
        assert_eq!(g.players[hit].life, 36, "{n} seats");
        assert_eq!(tokens(&g, 0, "Clue").len(), hit, "{n} seats");
    }
}

#[test]
fn the_rani_marks_another_creature_as_she_attacks() {
    for n in [2, 4] {
        let mut g = multi(n);
        let rani = put(&mut g, 0, "The Rani");
        let bear = put(&mut g, 1, "Grizzly Bears");
        let plain = put(&mut g, 1, "Grizzly Bears");
        declare(&mut g, 1, &[rani]);
        assert_eq!(object_targets(&g), [bear, plain], "another creature");
        run(&mut g, pick(vec![obj(bear)]));
        assert!(g.is_goaded(bear) && g.power(bear) == 4);
        assert!(tokens(&g, 0, "Clue").is_empty());
    }
}

#[test]
fn hellish_rebuke_sacrifices_what_damages_its_caster() {
    let mut g = multi(4);
    let (at_me, at_two) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    turn_of(&mut g, 4, 1);
    priority_to(&mut g, 0);
    let rebuke = hand(&mut g, 0, "Hellish Rebuke");
    cast_with(&mut g, rebuke, first);
    let late = put(&mut g, 1, "Memnite");
    attack_each(&mut g, &[(at_me, 0), (at_two, 2), (late, 0)], first);
    assert!(!alive(&g, at_me), "damaged the caster");
    assert!(alive(&g, at_two), "damaged someone else");
    assert!(alive(&g, late), "wasn't there as it resolved (CR 611.2c)");
    assert_eq!(life(&g), [37, 38, 38, 40], "its controller loses 2 life");
}

/// Seat 1's turn: Hellish Rebuke from seat 0, then `attacker` attacks seat 0.
fn rebuked_attack(g: &mut Game, attacker: ObjId, blocks: &[(ObjId, ObjId)]) {
    priority_to(g, 0);
    let rebuke = hand(g, 0, "Hellish Rebuke");
    cast_with(g, rebuke, first);
    fight(g, 0, &[attacker], blocks, yes_or_first);
}

#[test]
fn hellish_rebuke_still_costs_life_if_the_creature_dies_in_the_same_combat() {
    // The trigger waits while its source dies: as itself, as a copy, or with its other face up.
    for n in [2, 4] {
        for how in 0..3 {
            let mut g = multi(n);
            let trampler = put(&mut g, 1, "Colossal Dreadmaw");
            let rats = put(&mut g, 0, "Typhoid Rats");
            match how {
                1 => g.objects[trampler.0 as usize].printed_def = Some(cid("Memnite")),
                2 => g.objects[trampler.0 as usize].transformed = true,
                _ => {}
            }
            turn_of(&mut g, 4, 1);
            rebuked_attack(&mut g, trampler, &[(rats, trampler)]);
            assert!(!alive(&g, trampler), "deathtouch");
            assert_eq!(life(&g)[..2], [35, 38], "{n} seats, case {how}");
        }
    }
}

#[test]
fn hellish_rebukes_trigger_waits_beside_a_batched_damage_trigger() {
    // Broodcaller Scourge's trigger is looked up by its number while the Rebuke's waits.
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 1, "Broodcaller Scourge");
        let dragon = put(&mut g, 1, "Shivan Dragon");
        turn_of(&mut g, 4, 1);
        hand(&mut g, 1, "Memnite");
        let before = cards(&g, 1);
        rebuked_attack(&mut g, dragon, &[]);
        assert!(!alive(&g, dragon), "sacrificed");
        assert_eq!(life(&g)[..2], [35, 38], "{n} seats");
        assert_eq!(
            cards(&g, 1),
            before - 1,
            "Broodcaller Scourge put one onto the battlefield"
        );
    }
}

#[test]
fn sword_of_hours_doubles_counters_on_a_high_roll() {
    // 7 damage: a roll of 8 or more. 17 damage: only a 12.
    let (mut doubled, mut not) = (0, 0);
    for seed in 0..24 {
        let mut g = seeded(4, 5, seed);
        let bear = put(&mut g, 0, "Grizzly Bears");
        put_on(&mut g, 0, "Sword of Hours", bear);
        g.objects[bear.0 as usize].counters = 4;
        attack_each(&mut g, &[(bear, 2)], first);
        assert_eq!(g.players[2].life, 33, "2 power and 5 counters");
        match counters(&g, bear) {
            10 => doubled += 1,
            5 => not += 1,
            n => panic!("{n} counters"),
        }
    }
    assert!(doubled > 0 && not > 0, "{doubled} {not}");
    let mut doubled = 0;
    for seed in 0..24 {
        let mut g = seeded(4, 5, seed);
        let bear = put(&mut g, 0, "Grizzly Bears");
        put_on(&mut g, 0, "Sword of Hours", bear);
        g.objects[bear.0 as usize].counters = 14;
        attack_each(&mut g, &[(bear, 2)], first);
        doubled += (counters(&g, bear) == 30) as i32;
    }
    assert!(doubled < 12, "only a 12: {doubled}");
}

#[test]
fn bottle_cap_blast_makes_tapped_treasures_for_the_excess() {
    let blast = |g: &mut Game, t: Target| {
        let card = hand(g, 0, "Bottle-Cap Blast");
        cast_with(g, card, pick(vec![t]));
        let made = tokens(g, 0, "Treasure");
        assert!(made.iter().all(|&x| g.obj(x).tapped));
        made.len()
    };
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    assert_eq!(blast(&mut g, obj(bear)), 3);
    // Damage already marked counts.
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    g.objects[bear.0 as usize].damage = 1;
    assert_eq!(blast(&mut g, obj(bear)), 4);
    let mut g = multi(4);
    assert_eq!(blast(&mut g, SEAT3), 0, "none to a player");
    assert_eq!(g.players[3].life, 35);
    let mut g = multi(4);
    let big = put(&mut g, 2, "Colossal Dreadmaw");
    assert_eq!(blast(&mut g, obj(big)), 0, "not even lethal");
    // A planeswalker: beyond its loyalty.
    let mut g = multi(4);
    let w = put(&mut g, 2, "The Wanderer");
    g.objects[w.0 as usize].loyalty = 2;
    assert_eq!(blast(&mut g, obj(w)), 3);
}

#[test]
fn overclocked_electromancer_turns_excess_damage_into_energy() {
    let mut g = multi(4);
    let e = put(&mut g, 0, "Overclocked Electromancer");
    let bear = put(&mut g, 2, "Grizzly Bears");
    g.players[0].energy = 4;
    advance(&mut g, |g| g.pending == Pending::Decide(0));
    act(&mut g, Action::Yes);
    fight(&mut g, 2, &[e], &[(bear, e)], first);
    // Pays 3 for a counter: 3 power, doubled to 6, 4 more than the Bears could take.
    assert_eq!((counters(&g, e), g.players[0].energy), (1, 1 + 4));
    // Not paid: 4 power against 4 toughness, no excess.
    let mut g = multi(4);
    let e = put(&mut g, 0, "Overclocked Electromancer");
    let angel = put(&mut g, 2, "Serra Angel");
    g.players[0].energy = 4;
    advance(&mut g, |g| g.pending == Pending::Decide(0));
    act(&mut g, Action::No);
    fight(&mut g, 2, &[e], &[(angel, e)], first);
    assert!(!alive(&g, angel));
    assert_eq!(g.players[0].energy, 4);
}

#[test]
fn windswift_slice_makes_elves_for_the_excess() {
    let elves = |mine: &str, theirs: &str| {
        let mut g = multi(4);
        let (a, b) = (put(&mut g, 0, mine), put(&mut g, 2, theirs));
        let card = hand(&mut g, 0, "Windswift Slice");
        cast_with(&mut g, card, pick(vec![obj(b), obj(a)]));
        assert!(alive(&g, a), "it isn't a fight");
        tokens(&g, 0, "Elf Warrior").len()
    };
    assert_eq!(elves("Fire Elemental", "Grizzly Bears"), 3);
    assert_eq!(elves("Grizzly Bears", "Serra Angel"), 0);
    assert_eq!(
        elves("Vampire Nighthawk", "Serra Angel"),
        1,
        "one deathtouch damage is lethal"
    );
}

#[test]
fn razor_rings_gains_the_excess() {
    let mut g = multi(4);
    let (mine, other) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Serra Angel"));
    put(&mut g, 2, "Grizzly Bears"); // at home
    declare(&mut g, 2, &[mine, other]);
    let rings = hand(&mut g, 0, "Razor Rings");
    priority_to(&mut g, 0);
    act(&mut g, Action::Cast(rings));
    assert_eq!(object_targets(&g), [mine, other], "attacking or blocking");
    let c = change(&mut g, |g| run(g, pick(vec![obj(mine)])));
    assert!(!alive(&g, mine));
    assert_eq!(c, [2, 0, 0, 0]);
}

#[test]
fn archaics_agony_exiles_cards_for_the_excess() {
    // One of each land: five colors.
    let mut g = seeded(4, 1, 7);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let agony = hand(&mut g, 0, "Archaic's Agony");
    let library = g.players[0].library.len();
    cast_with(&mut g, agony, pick(vec![obj(bear)]));
    let playable = (g.objects.iter())
        .filter(|o| o.zone == Zone::Exile && o.playable.is_some_and(|p| p.0 == 0))
        .count();
    assert_eq!((library - g.players[0].library.len(), playable), (3, 3));
}

#[test]
fn the_last_agni_kai_adds_red_mana_that_lasts_the_turn() {
    let red = |g: &Game| g.players[0].pool.iter().filter(|m| m.colors[3]).count();
    let green = |g: &Game| g.players[0].pool.iter().filter(|m| m.colors[4]).count();
    let mut g = multi(4);
    let (mine, theirs) = (put(&mut g, 0, "Fire Elemental"), put(&mut g, 2, "Grizzly Bears"));
    let kai = hand(&mut g, 0, "The Last Agni Kai");
    cast_with(&mut g, kai, pick(vec![obj(theirs), obj(mine)]));
    assert!(!alive(&g, theirs) && alive(&g, mine));
    assert_eq!(red(&g), 3);
    g.players[0].pool.push(ManaSource {
        colors: [false, false, false, false, true],
        colorless: false,
    });
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(
        (red(&g), green(&g)),
        (3, 0),
        "only the red is kept through combat"
    );
    turn_of(&mut g, 4, 1);
    assert_eq!(red(&g), 0);
}

#[test]
fn pain_for_all_hits_another_target_then_each_opponent() {
    let mut g = multi(4);
    let elemental = put(&mut g, 0, "Fire Elemental");
    let pain = hand(&mut g, 0, "Pain for All");
    act(&mut g, Action::Cast(pain));
    let mut entered = false;
    let c = change(&mut g, |g| {
        run(g, |g| {
            let it = Action::Target(obj(elemental));
            if g.obj(pain).zone != Zone::Battlefield {
                return it;
            }
            entered = true;
            assert!(!g.legal_actions().contains(&it), "any other target");
            Action::Target(SEAT2)
        })
    });
    assert!(entered);
    assert_eq!(c, [0, 0, -5, 0]);
    assert_eq!(change(&mut g, |g| bolt(g, 0, obj(elemental))), [0, -3, -3, -3]);
}

#[test]
fn pain_for_all_still_deals_damage_if_its_creature_dies_first() {
    let mut g = multi(4);
    let elemental = put(&mut g, 0, "Fire Elemental");
    let (pain, murder) = (hand(&mut g, 0, "Pain for All"), hand(&mut g, 0, "Murder"));
    act(&mut g, Action::Cast(pain));
    if let Pending::ChooseTarget(_) = g.pending {
        act(&mut g, Action::Target(obj(elemental)));
    }
    resolve_one(&mut g, |_| Action::Target(SEAT3));
    assert_eq!(g.items.len(), 1, "its enters trigger");
    let c = change(&mut g, |g| cast_with(g, murder, pick(vec![obj(elemental)])));
    assert!(!alive(&g, elemental) && !alive(&g, pain));
    assert_eq!(c, [0, 0, 0, -5]);
}

#[test]
fn soul_link_gains_life_both_ways() {
    let mut g = multi(4);
    let bear = put(&mut g, 1, "Grizzly Bears");
    put_on(&mut g, 0, "Soul Link", bear);
    assert_eq!(change(&mut g, |g| bolt(g, 0, obj(bear))), [3, 0, 0, 0], "it died");
    let mut g = multi(4);
    let (bear, blocker) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 2, "Memnite"));
    put_on(&mut g, 0, "Soul Link", bear);
    let c = change(&mut g, |g| fight(g, 2, &[bear], &[(blocker, bear)], first));
    assert_eq!(c, [3, 0, 0, 0], "2 dealt and 1 taken");
}

#[test]
fn sleep_magic_ends_as_the_creature_is_dealt_damage() {
    let mut g = multi(4);
    let big = put(&mut g, 1, "Fire Elemental");
    let magic = hand(&mut g, 0, "Sleep Magic");
    cast_with(&mut g, magic, pick(vec![obj(big)]));
    assert!(g.obj(big).tapped);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(big).tapped, "doesn't untap");
    bolt(&mut g, 1, obj(big));
    assert!(alive(&g, big) && !alive(&g, magic));
}

#[test]
fn red_hulk_hits_back_with_his_counters() {
    let mut g = multi(4);
    let hulk = put(&mut g, 0, "Red Hulk");
    g.objects[hulk.0 as usize].counters = 2;
    let b = hand(&mut g, 0, "Lightning Bolt");
    let mut asked = 0;
    let c = change(&mut g, |g| {
        cast_with(g, b, |g| {
            asked += 1;
            if asked == 1 {
                return Action::Target(obj(hulk));
            }
            assert!(
                !g.legal_actions().contains(&Action::Target(obj(hulk))),
                "any other target"
            );
            Action::Target(SEAT3)
        })
    });
    assert_eq!((c, counters(&g, hulk)), (vec![0, 0, 0, -3], 3));
}

#[test]
fn self_destruct_hits_another_target_and_itself() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let card = hand(&mut g, 0, "Self-Destruct");
    let c = change(&mut g, |g| {
        cast_with(g, card, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(SEAT2)) {
                assert!(!l.contains(&Action::Target(obj(bear))), "any other target");
                Action::Target(SEAT2)
            } else {
                l[0]
            }
        })
    });
    assert_eq!(c, [0, 0, -2, 0]);
    assert!(!alive(&g, bear));
}

#[test]
fn the_red_terror_asks_who_controlled_a_source_that_left() {
    let mut g = multi(4);
    let terror = put(&mut g, 0, "The Red Terror");
    // Seat 1's Fanatic, which you control: sacrificed, it's seat 1's card again.
    let stolen = put(&mut g, 1, "Mogg Fanatic");
    g.objects[stolen.0 as usize].controller = 0;
    act(&mut g, Action::Activate(stolen, 0));
    run(&mut g, pick(vec![SEAT2]));
    assert_eq!((g.players[2].life, counters(&g, terror)), (39, 1));
    // Yours, controlled by seat 1.
    let lent = put(&mut g, 0, "Mogg Fanatic");
    g.objects[lent.0 as usize].controller = 1;
    priority_to(&mut g, 1);
    act(&mut g, Action::Activate(lent, 0));
    run(&mut g, pick(vec![SEAT3]));
    assert_eq!((g.players[3].life, counters(&g, terror)), (39, 1));
}

#[test]
fn puppet_master_counts_a_player_who_loses_to_the_damage() {
    let mut g = multi(4);
    put(&mut g, 0, "Puppet Master, String Puller");
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    goad(&mut g, a);
    goad(&mut g, b);
    g.players[2].life = 2;
    turn_of(&mut g, 4, 1);
    attack_each(&mut g, &[(a, 2), (b, 3)], first);
    assert!(g.has_left(2));
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
}

/// The energy seat 0's Electromancer (2/2) earns by blocking a Colossal Dreadmaw (6/6) beside
/// `other`, for both orders of the two on the battlefield and of the blocks.
fn energy_beside(other: &str) -> Vec<u32> {
    let mut got = Vec::new();
    for case in 0..4 {
        let mut g = multi(4);
        let names = ["Overclocked Electromancer", other];
        let (i, j) = (case % 2, 1 - case % 2);
        let (x, y) = (put(&mut g, 0, names[i]), put(&mut g, 0, names[j]));
        let maw = put(&mut g, 1, "Colossal Dreadmaw");
        turn_of(&mut g, 4, 1);
        let mut blocks = [(x, maw), (y, maw)];
        if case > 1 {
            blocks.reverse();
        }
        fight(&mut g, 0, &[maw], &blocks, first);
        assert!(!alive(&g, maw));
        got.push(g.players[0].energy);
    }
    got
}

#[test]
fn excess_damage_dealt_at_once_doesnt_depend_on_the_order() {
    // CR 120.10: "If those sources together dealt an amount of damage to a creature greater than lethal
    // damage, excess damage equal to the difference was dealt to that creature."
    assert_eq!(
        energy_beside("Fire Elemental"),
        [1; 4],
        "2 and 5 damage, 6 toughness"
    );
    // CR 702.2c: any nonzero damage by a source with deathtouch is lethal, so 1 of the 2 + 1 is.
    assert_eq!(energy_beside("Typhoid Rats"), [2; 4]);
    assert_eq!(energy_beside("Serra Angel"), [0; 4], "2 and 4: just lethal");
}
