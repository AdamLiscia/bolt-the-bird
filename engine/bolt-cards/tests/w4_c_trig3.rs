//! Push 4 core piece trig3. Scripts in src/scripts/w4_c_trig3.rs. Helpers copied from tests/w4_c_dmgtrig2.rs.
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
/// Aims at `want` if it's a legal target, says yes to a question, else the first legal action.
fn aim(want: Target) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if g.legal_actions().contains(&Action::Target(want)) {
            Action::Target(want)
        } else {
            yes_or_first(g)
        }
    }
}

/// How many cards each player has in hand.
fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| cards(g, p)).collect()
}

#[test]
fn every_lane_w4_c_trig3_card_is_supported() {
    // Parked:
    // Level Up: ready once merged: lane p2 (W4cP2Grant: the enchanted creature has a trigger). `d.aura = true; spell(d, vec![CREATURE], vec![]); on(d, When::Enters, vec![], vec![Effect::CountersOnAttached(1)]); let big = &W3cBCond::Holds(Condition::W3cC(W3cIf::PowerAtLeast(10))); let then_draw = Effect::LaneW3cB(W3cBEffect::If { cond: big, then: fx(vec![draw(1)]), otherwise: &[] }); d.mana_ext.w4c_p2.grant(W4cP2Who::ATTACHED, W4cP2Gives::trigger(When::Attacks, vec![], vec![Effect::DoubleCountersSelf, then_draw]));`
    for &name in bolt_cards::scripts::W4_C_TRIG3_SCRIPTED {
        supported(name);
    }
}

#[test]
fn the_piece_is_off_without_its_cards() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    fight(&mut g, 1, &[bear], &[], first);
    assert!(!g.w4c_trig3.on);
}

#[test]
fn awaken_the_sky_tyrant_becomes_a_dragon() {
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Awaken the Sky Tyrant");
    let mine = put(&mut g, 0, "Awaken the Sky Tyrant");
    bolt(&mut g, 0, SEAT1);
    bolt(&mut g, 0, Target::Player(0));
    assert!(
        alive(&g, theirs) && alive(&g, mine),
        "another player; your own source"
    );
    bolt(&mut g, 0, SEAT2);
    assert!(!alive(&g, theirs) && alive(&g, mine));
    let dragons = tokens(&g, 2, "Dragon");
    assert_eq!(dragons.len(), 1);
    assert_eq!((g.power(dragons[0]), g.toughness(dragons[0])), (5, 5));
    assert!(g.keywords(dragons[0]).has(Keywords::FLYING));
}

#[test]
fn awaken_the_sky_tyrant_makes_one_dragon_for_several_sources() {
    let mut g = multi(4);
    let x = put(&mut g, 2, "Awaken the Sky Tyrant");
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    fight(&mut g, 2, &[a, b], &[], first);
    assert!(!alive(&g, x));
    assert_eq!(tokens(&g, 2, "Dragon").len(), 1);
}

#[test]
fn niv_mizzet_draws_for_damage_to_any_player() {
    let mut g = multi(4);
    let niv = put(&mut g, 0, "Niv-Mizzet, Dracogenius");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let mut draws = Vec::new();
    for t in [SEAT2, Target::Player(0), obj(bear)] {
        let before = cards(&g, 0);
        act(&mut g, Action::Activate(niv, 0));
        run(&mut g, aim(t));
        draws.push(cards(&g, 0) - before);
    }
    assert_eq!(draws, [1, 1, 0], "an opponent, yourself, a creature");
    let before = cards(&g, 0);
    let c = change(&mut g, |g| fight(g, 3, &[niv], &[], yes_or_first));
    assert_eq!((c, cards(&g, 0) - before), (vec![0, 0, 0, -5], 1));
    let before = cards(&g, 0);
    act(&mut g, Action::Activate(niv, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(SEAT2)) {
            Action::Target(SEAT2)
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(cards(&g, 0), before, "you may");
}

#[test]
fn ohran_viper_destroys_what_it_damages_at_end_of_combat() {
    let mut g = multi(4);
    let viper = put(&mut g, 0, "Ohran Viper");
    let blocker = put(&mut g, 2, "Colossal Dreadmaw");
    let other = put(&mut g, 2, "Grizzly Bears");
    let before = cards(&g, 0);
    declare(&mut g, 2, &[viper]);
    advance(&mut g, |g| g.pending == Pending::DeclareBlockers(2));
    act(
        &mut g,
        Action::Block {
            blocker,
            attacker: viper,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| {
        g.step == Step::CombatDamage && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    assert!(alive(&g, blocker), "not before the end of combat");
    advance(&mut g, |g| g.step == Step::Main2);
    assert!(!alive(&g, viper), "6 damage: it left before the end of combat");
    assert!(!alive(&g, blocker) && alive(&g, other));
    assert_eq!(cards(&g, 0), before);
}

#[test]
fn ohran_viper_draws_for_a_player() {
    let mut g = multi(4);
    let viper = put(&mut g, 0, "Ohran Viper");
    let before = cards(&g, 0);
    fight(&mut g, 3, &[viper], &[], yes_or_first);
    assert_eq!(cards(&g, 0), before + 1);
}

#[test]
fn szadek_mills_the_player_and_grows() {
    let mut g = multi(4);
    let szadek = put(&mut g, 0, "Szadek, Lord of Secrets");
    let yard = |g: &Game| -> Vec<usize> { (0..4).map(|p| g.players[p].graveyard.len()).collect() };
    let before = yard(&g);
    let c = change(&mut g, |g| fight(g, 2, &[szadek], &[], first));
    assert_eq!(c, [0; 4], "no damage is dealt");
    assert_eq!(counters(&g, szadek), 5);
    let milled: Vec<usize> = yard(&g).iter().zip(before).map(|(a, b)| a - b).collect();
    assert_eq!(milled, [0, 0, 5, 0]);
}

#[test]
fn szadek_damages_creatures_as_usual() {
    let mut g = multi(4);
    let szadek = put(&mut g, 0, "Szadek, Lord of Secrets");
    let blocker = put(&mut g, 1, "Serra Angel");
    fight(&mut g, 1, &[szadek], &[(blocker, szadek)], first);
    assert!(!alive(&g, blocker));
    assert_eq!(counters(&g, szadek), 0);
}

#[test]
fn mathas_pays_the_opponents_of_the_creatures_controller() {
    let mut g = multi(4);
    put(&mut g, 0, "Mathas, Fiend Seeker");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 4, 1); // through seat 0's end step: the only creature an opponent controls
    assert_eq!(g.counter_kinds_on(bear), [16], "a bounty counter");
    let before = hands(&g);
    let c = change(&mut g, |g| bolt(g, 1, obj(mine)));
    assert_eq!((c, hands(&g)), (vec![0; 4], before.clone()), "no bounty on it");
    let c = change(&mut g, |g| bolt(g, 1, obj(bear)));
    assert_eq!(c, [2, 0, 2, 2]);
    let drawn: Vec<usize> = hands(&g).iter().zip(before).map(|(a, b)| a - b).collect();
    assert_eq!(drawn, [1, 0, 1, 1]);
}

/// Puts a bounty counter's ability on `creature`.
fn bounty_on(g: &mut Game, creature: ObjId) {
    let zcc = g.obj(creature).zcc;
    g.w4c_trig3.on = true;
    g.w4c_trig3.bounties.push((creature, zcc));
    g.objects[creature.0 as usize].w4cdr_counters[1] += 1;
}

#[test]
fn a_bountied_creature_sacrificed_to_cast_a_spell_pays() {
    // The bounty's trigger waits while the cast looks up Raggadragga's by its number.
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 1, "Raggadragga, Goreguts Boss");
        let bear = put(&mut g, 1, "Grizzly Bears");
        turn_of(&mut g, 4, 1);
        bounty_on(&mut g, bear);
        let rites = hand(&mut g, 1, "Village Rites");
        let c = change(&mut g, |g| {
            act(g, Action::CastWith(rites, bear));
            settle(g);
        });
        assert!(!alive(&g, bear));
        let want: Vec<i32> = (0..n).map(|p| if p == 1 { 0 } else { 2 }).collect();
        assert_eq!(c, want);
    }
}

#[test]
fn bountied_creatures_pay_when_they_die_with_others() {
    // As themselves, as copies, or with their other faces up; Kokusho's trigger waits beside theirs.
    for n in [2, 4] {
        for how in 0..3 {
            let mut g = multi(n);
            put(&mut g, 1, "Kokusho, the Evening Star");
            for _ in 0..2 {
                let bear = put(&mut g, 1, "Grizzly Bears");
                match how {
                    1 => g.objects[bear.0 as usize].printed_def = Some(cid("Memnite")),
                    2 => g.objects[bear.0 as usize].transformed = true,
                    _ => {}
                }
                bounty_on(&mut g, bear);
            }
            let wipe = hand(&mut g, 0, "Damnation");
            let c = change(&mut g, |g| cast_with(g, wipe, first));
            // Two bounties, and 5 life drained from each of seat 1's opponents.
            let drained = 5 * (n as i32 - 1);
            let want: Vec<i32> = (0..n).map(|p| if p == 1 { drained } else { 4 - 5 }).collect();
            assert_eq!(c, want, "{n} seats, case {how}");
        }
    }
}

#[test]
fn blood_tyrant_feeds_on_every_player() {
    let mut g = multi(4);
    let tyrant = put(&mut g, 0, "Blood Tyrant");
    let c = change(&mut g, |g| turn_of(g, 7, 0));
    assert_eq!((c, counters(&g, tyrant)), (vec![-1; 4], 4));
}

#[test]
fn blood_tyrant_grows_when_a_player_loses() {
    let mut g = multi(4);
    let tyrant = put(&mut g, 0, "Blood Tyrant");
    g.players[3].life = 3;
    bolt(&mut g, 0, SEAT3);
    assert!(g.has_left(3));
    assert_eq!(counters(&g, tyrant), 5);
}

#[test]
fn treasury_thrull_extorts_every_opponent() {
    let mut g = multi(4);
    put(&mut g, 0, "Treasury Thrull");
    let card = hand(&mut g, 0, "Lightning Bolt");
    let c = change(&mut g, |g| cast_with(g, card, aim(SEAT1)));
    assert_eq!(c, [3, -4, -1, -1]);
}

#[test]
fn treasury_thrull_returns_three_kinds_of_cards() {
    let mut g = multi(4);
    let thrull = put(&mut g, 0, "Treasury Thrull");
    let good = ["Sol Ring", "Grizzly Bears", "Soul Link"].map(|n| graveyard(&mut g, 0, n));
    for n in ["Lightning Bolt", "Plains"] {
        graveyard(&mut g, 0, n);
    }
    graveyard(&mut g, 1, "Sol Ring");
    let mut offered = Vec::new();
    fight(&mut g, 2, &[thrull], &[], |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered = object_targets(g);
            Action::Target(obj(good[2]))
        } else {
            yes_or_first(g)
        }
    });
    offered.sort_by_key(|x| x.0);
    assert_eq!(offered, good);
    assert_eq!(g.obj(good[2]).zone, Zone::Hand);
    assert_eq!(g.obj(good[0]).zone, Zone::Graveyard);
}

#[test]
fn varina_loots_for_each_attacking_zombie() {
    let mut g = multi(4);
    let varina = put(&mut g, 0, "Varina, Lich Queen");
    let ghoul = put(&mut g, 0, "Hungry Ghoul");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let (hand_before, yard) = (cards(&g, 0), g.players[0].graveyard.len());
    let library = g.players[0].library.len();
    let c = change(&mut g, |g| {
        attack_each(g, &[(varina, 1), (ghoul, 2), (bear, 3)], first)
    });
    assert_eq!(c, [2, -4, -2, -2], "two Zombies, at two players");
    assert_eq!(library - g.players[0].library.len(), 2);
    assert_eq!(cards(&g, 0), hand_before);
    assert_eq!(g.players[0].graveyard.len(), yard + 2);
}

#[test]
fn varina_ignores_an_attack_without_zombies() {
    let mut g = multi(4);
    put(&mut g, 0, "Varina, Lich Queen");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let library = g.players[0].library.len();
    let c = change(&mut g, |g| fight(g, 1, &[bear], &[], first));
    assert_eq!(c, [0, -2, 0, 0]);
    assert_eq!(library, g.players[0].library.len());
}

#[test]
fn varina_exiles_the_two_cards_you_name() {
    let mut g = multi(4);
    let varina = put(&mut g, 0, "Varina, Lich Queen");
    let a = graveyard(&mut g, 0, "Lightning Bolt");
    let name = |c| Action::ActivateWith(varina, 0, c);
    assert!(!g.legal_actions().contains(&name(a)), "one card isn't enough");
    let b = graveyard(&mut g, 0, "Sol Ring");
    let c = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, name(c));
    assert!(matches!(g.pending, Pending::Decide(0)));
    act(&mut g, Action::Pick(a));
    settle(&mut g);
    let zones = [a, b, c].map(|x| g.obj(x).zone);
    assert_eq!(zones, [Zone::Exile, Zone::Graveyard, Zone::Exile]);
    let made = tokens(&g, 0, "Zombie");
    assert_eq!(made.len(), 1);
    assert!(g.obj(made[0]).tapped);
}

#[test]
fn price_of_knowledge_hurts_each_opponent_in_their_upkeep() {
    let mut g = multi(4);
    put(&mut g, 0, "Price of Knowledge");
    for p in [0, 2] {
        for _ in 0..10 {
            hand(&mut g, p, "Plains");
        }
    }
    let before = hands(&g);
    let c = change(&mut g, |g| turn_of(g, 7, 0));
    // Each hand as it was in its owner's upkeep; nobody discarded to seven.
    let want: Vec<i32> = (0..4)
        .map(|p| if p == 0 { 0 } else { -(before[p] as i32) })
        .collect();
    assert_eq!(c, want);
    let after: Vec<usize> = before.iter().map(|n| n + 1).collect();
    assert_eq!(hands(&g), after, "each has drawn once and played nothing");
}

#[test]
fn lone_revenant_looks_only_when_alone() {
    for alone in [true, false] {
        let mut g = multi(4);
        let revenant = put(&mut g, 0, "Lone Revenant");
        if !alone {
            put(&mut g, 0, "Grizzly Bears");
        }
        put(&mut g, 1, "Grizzly Bears");
        let (in_hand, library) = (cards(&g, 0), g.players[0].library.len());
        let c = change(&mut g, |g| fight(g, 2, &[revenant], &[], first));
        assert_eq!(c, [0, 0, -4, 0]);
        let took = usize::from(alone);
        assert_eq!(cards(&g, 0), in_hand + took, "alone: {alone}");
        assert_eq!(g.players[0].library.len(), library - took);
    }
}

/// Seat 0 attacks seat `q` with two creatures, seat 2 cursed by seat 3. Who was asked what: the target
/// chooser and who said yes or no; and whether seat 1's Sol Ring is tapped after it.
fn cursed_attack(q: usize, yes: bool, tapped: bool) -> (Vec<usize>, Vec<usize>, bool) {
    let mut g = multi(4);
    let curse = put(&mut g, 3, "Curse of Inertia");
    g.objects[curse.0 as usize].enchanted_player = Some(2);
    let ring = put(&mut g, 1, "Sol Ring");
    g.objects[ring.0 as usize].tapped = tapped;
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    let (mut chose, mut answered) = (Vec::new(), Vec::new());
    fight(&mut g, q, &[a, b], &[], |g| match g.pending {
        Pending::ChooseTarget(p) => {
            chose.push(p);
            Action::Target(obj(ring))
        }
        Pending::Decide(p) => {
            answered.push(p);
            if yes {
                Action::Yes
            } else {
                Action::No
            }
        }
        _ => first(g),
    });
    (chose, answered, g.obj(ring).tapped)
}

#[test]
fn curse_of_inertia_lets_the_attacker_tap_or_untap() {
    assert_eq!(cursed_attack(2, true, false), (vec![0], vec![0], true), "taps");
    assert_eq!(cursed_attack(2, true, true), (vec![0], vec![0], false), "untaps");
    assert_eq!(cursed_attack(2, false, false), (vec![0], vec![0], false), "may");
    assert_eq!(
        cursed_attack(1, true, false),
        (vec![], vec![], false),
        "another player"
    );
}

#[test]
fn varchild_gives_survivors_and_takes_them_all_back() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2; // seat 1, or seat 2 of four
        let varchild = put(&mut g, 0, "Varchild, Betrayer of Kjeldor");
        let bear = put(&mut g, q, "Grizzly Bears");
        fight(&mut g, q, &[varchild], &[], first);
        assert_eq!(g.players[q].life, 37);
        for p in 0..n {
            assert_eq!(
                tokens(&g, p, "Survivor").len(),
                if p == q { 3 } else { 0 },
                "{n} seats"
            );
        }
        let survivor = tokens(&g, q, "Survivor")[0];
        // They can attack anyone but Varchild's controller.
        advance(&mut g, |g| g.pending == Pending::DeclareAttackers(q));
        let l = g.legal_actions();
        if n == 2 {
            assert!(!l.contains(&Action::Attack(survivor)));
        } else {
            assert!(!l.contains(&Action::AttackPlayer(survivor, 0)));
            assert!(l.contains(&Action::AttackPlayer(survivor, 1)));
        }
        // The Bears can block, the Survivors can't: three more.
        turn_of(&mut g, 3 + n as u32, 0);
        declare(&mut g, q, &[varchild]);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
        let l = g.legal_actions();
        let block = |blocker| Action::Block {
            blocker,
            attacker: varchild,
        };
        assert!(l.contains(&block(bear)) && !l.contains(&block(survivor)));
        advance(&mut g, |g| g.step == Step::Main2);
        let downfall = hand(&mut g, 0, "Hero's Downfall");
        cast_with(&mut g, downfall, pick(vec![obj(varchild)]));
        assert!(!alive(&g, varchild));
        assert_eq!(tokens(&g, 0, "Survivor").len(), 6, "{n} seats");
    }
}

#[test]
fn we_ride_at_dawn_makes_a_mercenary_when_your_commander_attacks() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "We Ride at Dawn");
        let mine = put(&mut g, 0, "Serra Angel");
        let other = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, 1, "Serra Angel");
        g.commanders[0] = Some(mine);
        g.commanders[1] = Some(theirs);
        let made = |g: &Game| -> Vec<usize> { (0..n).map(|p| tokens(g, p, "Mercenary").len()).collect() };
        let mut want = vec![0; n];
        // Another creature of yours, or an opponent's commander, isn't your commander.
        fight(&mut g, 1, &[other], &[], first);
        assert_eq!(made(&g), want, "{n} seats");
        turn_of(&mut g, 4, 1);
        fight(&mut g, 0, &[theirs], &[], first);
        assert_eq!(made(&g), want, "{n} seats");
        turn_of(&mut g, 3 + n as u32, 0);
        fight(&mut g, n - 1, &[mine, other], &[], first);
        want[0] = 1;
        assert_eq!(made(&g), want, "{n} seats");
        // Its ability, once it can tap.
        let mercenary = tokens(&g, 0, "Mercenary")[0];
        turn_of(&mut g, 3 + 2 * n as u32, 0);
        act(&mut g, Action::Activate(mercenary, 0));
        run(&mut g, pick(vec![obj(other)]));
        assert_eq!(g.power(other), 3, "{n} seats");
    }
}

#[test]
fn we_ride_at_dawn_lets_creatures_pay_for_a_legendary_creature() {
    for dawn in [false, true] {
        let mut g = game_with(4, 0);
        if dawn {
            put(&mut g, 0, "We Ride at Dawn");
        }
        for _ in 0..7 {
            put(&mut g, 0, "Serra Angel");
        }
        let kokusho = hand(&mut g, 0, "Kokusho, the Evening Star");
        let bear = hand(&mut g, 0, "Grizzly Bears");
        assert!(
            !g.legal_actions().contains(&Action::Cast(kokusho)),
            "no black creature"
        );
        for _ in 0..2 {
            put(&mut g, 0, "Typhoid Rats");
        }
        assert_eq!(g.legal_actions().contains(&Action::Cast(kokusho)), dawn);
        assert!(!g.legal_actions().contains(&Action::Cast(bear)));
    }
}

#[test]
fn ohran_vipers_trigger_waits_for_nobody_who_has_left() {
    // Seat 2's Viper blocks. CR 800.4d: a trigger of a player who has left "isn't put on the stack".
    for leaves in [false, true] {
        let mut g = multi(4);
        let elemental = put(&mut g, 0, "Fire Elemental");
        let viper = put(&mut g, 2, "Ohran Viper");
        declare(&mut g, 2, &[elemental]);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(2));
        act(
            &mut g,
            Action::Block {
                blocker: viper,
                attacker: elemental,
            },
        );
        act(&mut g, Action::FinishBlocks);
        advance(&mut g, |g| {
            g.step == Step::CombatDamage && g.items.is_empty() && g.pending == Pending::Priority(0)
        });
        assert!(alive(&g, elemental));
        if leaves {
            g.players[2].life = 3;
            bolt(&mut g, 0, SEAT2);
        }
        assert_eq!(g.has_left(2), leaves);
        advance(&mut g, |g| g.step == Step::Main2);
        assert_eq!(alive(&g, elemental), leaves);
    }
}

#[test]
fn varchild_makes_no_survivors_for_a_player_she_kills() {
    // CR 800.4d: "If an object that would be owned by a player who has left the game would be created in
    // any zone, it isn't created."
    let mut g = multi(4);
    let varchild = put(&mut g, 0, "Varchild, Betrayer of Kjeldor");
    g.players[2].life = 3;
    fight(&mut g, 2, &[varchild], &[], first);
    assert!(g.has_left(2));
    let survivors = |g: &Game| -> usize { (0..4).map(|p| tokens(g, p, "Survivor").len()).sum() };
    assert_eq!(survivors(&g), 0);
    let downfall = hand(&mut g, 0, "Hero's Downfall");
    cast_with(&mut g, downfall, pick(vec![obj(varchild)]));
    assert!(!alive(&g, varchild));
    assert_eq!(survivors(&g), 0, "nor any to take");
}

#[test]
fn varchild_takes_attacking_survivors_out_of_combat() {
    // CR 506.4: "A permanent is removed from combat if ... its controller or protector changes".
    let mut g = multi(4);
    let varchild = put(&mut g, 0, "Varchild, Betrayer of Kjeldor");
    fight(&mut g, 2, &[varchild], &[], first);
    let survivors = tokens(&g, 2, "Survivor");
    let bear = put(&mut g, 2, "Grizzly Bears");
    turn_of(&mut g, 5, 2);
    declare(&mut g, 3, &[survivors[0], survivors[1], bear]);
    priority_to(&mut g, 0);
    let downfall = hand(&mut g, 0, "Hero's Downfall");
    cast_with(&mut g, downfall, pick(vec![obj(varchild)]));
    assert_eq!(tokens(&g, 0, "Survivor").len(), 3);
    assert_eq!(g.combat.as_ref().map(|c| c.attackers.clone()), Some(vec![bear]));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[3].life, 38, "only the Bears");
}

#[test]
fn szadeks_damage_is_prevented_before_it_mills() {
    // The damaged player orders the effects (CR 616.1): prevention first leaves less to mill. Seat 3's
    // Gisela would double damage to seat 2.
    for doubled in [false, true] {
        let mut g = multi(4);
        let szadek = put(&mut g, 0, "Szadek, Lord of Secrets");
        put(&mut g, 2, "Gisela, Blade of Goldnight");
        if doubled {
            put(&mut g, 3, "Gisela, Blade of Goldnight");
        }
        let before = g.players[2].graveyard.len();
        let c = change(&mut g, |g| fight(g, 2, &[szadek], &[], first));
        assert_eq!(c, [0; 4]);
        assert_eq!(counters(&g, szadek), 2, "half of 5, rounded up, is prevented");
        assert_eq!(g.players[2].graveyard.len() - before, 2);
    }
}

#[test]
fn a_bounty_ends_with_its_counter() {
    let mut g = multi(4);
    put(&mut g, 0, "Mathas, Fiend Seeker");
    let bear = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    let hexmage = put(&mut g, 1, "Vampire Hexmage");
    act(&mut g, Action::Activate(hexmage, 0));
    run(&mut g, pick(vec![obj(bear)]));
    assert!(g.counter_kinds_on(bear).is_empty());
    let before = hands(&g);
    let c = change(&mut g, |g| bolt(g, 1, obj(bear)));
    assert!(!alive(&g, bear));
    assert_eq!((c, hands(&g)), (vec![0; 4], before));
}

#[test]
fn awaken_the_sky_tyrant_asks_who_last_controlled_a_source() {
    // CR 608.2h: a source that has left is as it last was.
    for taken in [false, true] {
        let mut g = multi(4);
        let tyrant = put(&mut g, 2, "Awaken the Sky Tyrant");
        let niv = put(&mut g, 0, "Niv-Mizzet, Dracogenius");
        act(&mut g, Action::Activate(niv, 0));
        while matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::Target(SEAT2));
        }
        // It dies before its ability resolves; `taken`: under seat 2's control by then.
        if taken {
            g.objects[niv.0 as usize].controller = 2;
        }
        g.objects[niv.0 as usize].damage = 5;
        settle(&mut g);
        assert!(!alive(&g, niv));
        assert_eq!(g.players[2].life, 39);
        assert_eq!(alive(&g, tyrant), taken, "your own source, if it was yours");
    }
    // Stolen by seat 0 and sacrificed as the cost: seat 2's card again, but seat 0's damage.
    let mut g = multi(4);
    let tyrant = put(&mut g, 2, "Awaken the Sky Tyrant");
    let fanatic = put(&mut g, 2, "Mogg Fanatic");
    g.objects[fanatic.0 as usize].controller = 0;
    act(&mut g, Action::Activate(fanatic, 0));
    run(&mut g, pick(vec![SEAT2]));
    assert!(!alive(&g, tyrant));
}
