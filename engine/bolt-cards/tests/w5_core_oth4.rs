//! Push 5 core, round 2, lane oth4: damage prevention, "plus N" damage, target checks and
//! "target creature becomes (un)prepared" (bolt-core game/w5c_oth4.rs), each tested on a made-up
//! card that opts in. The real cards are in tests/w5_oth4.rs. Helpers copied from
//! tests/w5_core_cond.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Condition, Filter, Recipient, Trigger, When, Who};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Effect, Game, Keywords, ObjId, Pending, Step, Target,
    W5cOth4Check, W5cOth4Effect, W5cOth4Ext, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    put_def(g, p, cid(name))
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

/// Adds a made-up card to the game's definitions; its index.
fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

/// A made-up creature with this lane's text.
fn with_ext(g: &mut Game, name: &str, p: i32, t: i32, e: W5cOth4Ext) -> usize {
    let mut d = CardDef::creature(name, "{1}", p, t, Keywords::NONE);
    d.lp_pb.w5c_oth4 = e;
    made_up(g, d)
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

fn settle(g: &mut Game) {
    run(g, first);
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

fn obj(x: ObjId) -> Target {
    Target::Object(x)
}

fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn dmg(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].damage
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// The active player attacks with `attackers` (seat `q` where a seat is asked for), the defenders
/// block as `blocks` says (blocker, attacker), through combat damage to the second main phase.
fn combat(g: &mut Game, attackers: &[ObjId], q: usize, blocks: &[(ObjId, ObjId)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if can(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(_)) || g.step == Step::Main2
    });
    if matches!(g.pending, Pending::DeclareBlockers(_)) {
        for &(blocker, attacker) in blocks {
            act(g, Action::Block { blocker, attacker });
        }
        act(g, Action::FinishBlocks);
    }
    advance(g, |g| g.step == Step::Main2);
}

/// Player `p` casts Lightning Bolt (3 damage) at `t` and resolves it.
fn bolt(g: &mut Game, p: usize, t: Target) {
    // Its lands untapped first, so a test may cast several.
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = false;
    }
    let b = hand(g, p, "Lightning Bolt");
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
    act(g, Action::Cast(b));
    run(g, pick(vec![t]));
}

// ---- the gate ----

/// No card here has a `W5cOth4Ext` piece, so the lane's hooks stay off; one that does turns them on.
#[test]
fn the_gate_stays_off_without_the_lanes_cards() {
    let mut g = game_with(2, 1);
    assert!(!g.w5co4.on);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Fog");
    assert!(!g.w5co4.on);
    g.add_card(0, cid("Seraph of the Sword"), Zone::Hand);
    assert!(g.w5co4.on);
    // An effect-only card opts in with `effects`.
    let mut g = game_with(2, 1);
    g.add_card(0, cid("Impractical Joke"), Zone::Library);
    assert!(g.w5co4.on);
}

/// With the gate forced on and no lane card in play, damage is dealt exactly as before.
#[test]
fn the_hooks_change_nothing_without_a_lane_permanent() {
    let mut g = game_with(2, 1);
    g.w5co4.on = true;
    let bear = put(&mut g, 1, "Grizzly Bears");
    let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
    combat(&mut g, &[dreadmaw], 1, &[(bear, dreadmaw)]);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(dmg(&g, dreadmaw), 2);
    assert_eq!(life(&g)[1], 36, "trample: 4 over the Bear");
    bolt(&mut g, 0, Target::Player(1));
    assert_eq!(life(&g)[1], 33);
}

// ---- prevention statics ----

/// "to this creature" stops combat damage to it only; "by this creature" stops combat damage it
/// deals. Noncombat damage is still dealt.
#[test]
fn combat_damage_to_and_by_a_creature_is_prevented() {
    let mut g = game_with(2, 2);
    let to = with_ext(
        &mut g,
        "Test Shielded",
        2,
        4,
        W5cOth4Ext {
            prevent_combat_to_self: true,
            ..Default::default()
        },
    );
    let wall = put_def(&mut g, 1, to);
    let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
    combat(&mut g, &[dreadmaw], 1, &[(wall, dreadmaw)]);
    assert_eq!(dmg(&g, wall), 0, "combat damage to it is prevented");
    assert_eq!(dmg(&g, dreadmaw), 2, "it still deals its own");
    bolt(&mut g, 0, obj(wall));
    assert_eq!(dmg(&g, wall), 3, "noncombat damage isn't");
    // By: it deals no combat damage to a blocker or a player, and still takes it.
    let mut g = game_with(2, 2);
    let by = with_ext(
        &mut g,
        "Test Harmless",
        5,
        5,
        W5cOth4Ext {
            prevent_combat_by_self: true,
            ..Default::default()
        },
    );
    let by = put_def(&mut g, 0, by);
    let bear = put(&mut g, 1, "Grizzly Bears");
    combat(&mut g, &[by], 1, &[(bear, by)]);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(dmg(&g, by), 2);
    let mut g2 = game_with(2, 2);
    let d = with_ext(
        &mut g2,
        "Test Harmless",
        5,
        5,
        W5cOth4Ext {
            prevent_combat_by_self: true,
            ..Default::default()
        },
    );
    let by = put_def(&mut g2, 0, d);
    combat(&mut g2, &[by], 1, &[]);
    assert_eq!(life(&g2)[1], 40);
}

/// Damage that can't be prevented ignores the statics.
#[test]
fn unpreventable_damage_ignores_the_statics() {
    let mut g = game_with(2, 2);
    let to = with_ext(
        &mut g,
        "Test Shielded",
        2,
        4,
        W5cOth4Ext {
            prevent_combat_to_self: true,
            ..Default::default()
        },
    );
    let wall = put_def(&mut g, 1, to);
    let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
    g.w5co4.unpreventable_turn = g.turn;
    combat(&mut g, &[dreadmaw], 1, &[(wall, dreadmaw)]);
    assert_eq!(zone(&g, wall), Zone::Graveyard);
}

/// Creature tokens you control; not nontoken creatures, not an opponent's tokens.
#[test]
fn damage_to_your_creature_tokens_is_prevented() {
    let mut g = game_with(2, 2);
    let e = with_ext(
        &mut g,
        "Test Tokenguard",
        1,
        1,
        W5cOth4Ext {
            prevent_to_your_creature_tokens: true,
            ..Default::default()
        },
    );
    let mut tok = CardDef::creature("Test Token", "", 1, 1, Keywords::NONE);
    tok.token = true;
    let tok = made_up(&mut g, tok);
    put_def(&mut g, 0, e);
    let mine = put_def(&mut g, 0, tok);
    let theirs = put_def(&mut g, 1, tok);
    let bear = put(&mut g, 0, "Grizzly Bears");
    bolt(&mut g, 0, obj(mine));
    assert_eq!(zone(&g, mine), Zone::Battlefield);
    bolt(&mut g, 0, obj(theirs));
    assert_ne!(
        zone(&g, theirs),
        Zone::Battlefield,
        "an opponent's token isn't yours"
    );
    bolt(&mut g, 0, obj(bear));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

/// Noncombat damage to you and your other permanents, not to itself and not combat damage.
#[test]
fn noncombat_damage_to_you_and_your_other_permanents_is_prevented() {
    let mut g = game_with(2, 2);
    let e = with_ext(
        &mut g,
        "Test Wanderer",
        2,
        4,
        W5cOth4Ext {
            prevent_noncombat_to_you_and_others: true,
            ..Default::default()
        },
    );
    let w = put_def(&mut g, 1, e);
    let bear = put(&mut g, 1, "Grizzly Bears");
    bolt(&mut g, 0, Target::Player(1));
    bolt(&mut g, 0, obj(bear));
    assert_eq!(life(&g)[1], 40);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    bolt(&mut g, 0, obj(w));
    assert_eq!(dmg(&g, w), 3, "not itself");
    let goblin = put(&mut g, 0, "Goblin Guide");
    combat(&mut g, &[goblin], 1, &[]);
    assert_eq!(life(&g)[1], 38, "combat damage isn't");
}

/// "Prevent all but 1" to another creature of the subtype its controller controls.
#[test]
fn all_but_one_damage_to_another_subtype_creature() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::creature("Test Altisaur", "{1}", 3, 4, Keywords::NONE);
    d.subtypes = vec!["Dinosaur".into()];
    d.lp_pb.w5c_oth4.all_but_one_to_other = Some("Dinosaur");
    let a = made_up(&mut g, d);
    let alt = put_def(&mut g, 1, a);
    let dino = put(&mut g, 1, "Pugnacious Hammerskull");
    let bear = put(&mut g, 1, "Grizzly Bears");
    bolt(&mut g, 0, obj(dino));
    assert_eq!(dmg(&g, dino), 1);
    bolt(&mut g, 0, obj(alt));
    assert_eq!(dmg(&g, alt), 3, "not itself");
    bolt(&mut g, 0, obj(bear));
    assert_eq!(zone(&g, bear), Zone::Graveyard, "not a non-Dinosaur");
}

/// The equipped creature's damage becomes +1/+1 counters on it.
#[test]
fn damage_to_the_equipped_creature_becomes_counters() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::creature("Test Habit", "{1}", 0, 1, Keywords::NONE);
    d.lp_pb.w5c_oth4.equipped_damage_becomes_counters = true;
    let h = made_up(&mut g, d);
    let habit = put_def(&mut g, 0, h);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let zcc = g.objects[bear.0 as usize].zcc;
    g.objects[habit.0 as usize].attached_to = Some((bear, zcc));
    bolt(&mut g, 1, obj(bear));
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(dmg(&g, bear), 0);
    assert_eq!(g.objects[bear.0 as usize].counters, 3);
    assert_eq!(g.power(bear), 5);
}

// ---- "plus N" ----

/// Noncombat damage plus 1 (and plus the source's power) to an opponent or their permanents; not
/// to you or yours, not combat damage. Kind counters add to any damage.
#[test]
fn plus_n_damage_to_opponents_and_their_permanents() {
    let mut g = game_with(2, 2);
    let one = with_ext(
        &mut g,
        "Test Plus One",
        1,
        1,
        W5cOth4Ext {
            noncombat_plus_one: true,
            ..Default::default()
        },
    );
    let pow = with_ext(
        &mut g,
        "Test Plus Power",
        2,
        2,
        W5cOth4Ext {
            noncombat_plus_power: true,
            ..Default::default()
        },
    );
    put_def(&mut g, 0, one);
    bolt(&mut g, 0, Target::Player(1));
    assert_eq!(life(&g)[1], 36, "3 plus 1");
    bolt(&mut g, 0, Target::Player(0));
    assert_eq!(life(&g)[0], 37, "not to you");
    let rhino = put(&mut g, 1, "Siege Rhino");
    bolt(&mut g, 0, obj(rhino));
    assert_eq!(dmg(&g, rhino), 4);
    put_def(&mut g, 0, pow);
    bolt(&mut g, 0, Target::Player(1));
    assert_eq!(life(&g)[1], 30, "3 plus 1 plus 2");
    // An opponent's source isn't yours.
    bolt(&mut g, 1, Target::Player(0));
    assert_eq!(life(&g)[0], 34);
    // Combat damage isn't noncombat.
    let goblin = put(&mut g, 0, "Goblin Guide");
    combat(&mut g, &[goblin], 1, &[]);
    assert_eq!(life(&g)[1], 28);
    // Kind counters: any damage, combat too.
    let mut g = game_with(2, 2);
    let k = with_ext(
        &mut g,
        "Test Firepower",
        0,
        1,
        W5cOth4Ext {
            plus_kind_counters: true,
            ..Default::default()
        },
    );
    let f = put_def(&mut g, 0, k);
    g.objects[f.0 as usize].kind_counters = 2;
    let goblin = put(&mut g, 0, "Goblin Guide");
    combat(&mut g, &[goblin], 1, &[]);
    assert_eq!(life(&g)[1], 36, "2 plus 2");
}

// ---- this-turn effects ----

#[test]
fn damage_cant_be_prevented_this_turn_then_can_again() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::spell(
        "Test Joke",
        "{R}",
        false,
        Ability::new(
            vec![],
            vec![Effect::LaneW5cOth4(W5cOth4Effect::DamageCantBePreventedThisTurn)],
        ),
    );
    d.lp_pb.w5c_oth4.effects = true;
    let j = made_up(&mut g, d);
    let to = with_ext(
        &mut g,
        "Test Shielded",
        2,
        4,
        W5cOth4Ext {
            prevent_combat_to_self: true,
            ..Default::default()
        },
    );
    let wall = put_def(&mut g, 1, to);
    let joke = g.add_card(0, j, Zone::Hand);
    act(&mut g, Action::Cast(joke));
    settle(&mut g);
    assert_eq!(g.w5co4.unpreventable_turn, g.turn);
    let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
    combat(&mut g, &[dreadmaw], 1, &[(wall, dreadmaw)]);
    assert_eq!(zone(&g, wall), Zone::Graveyard);
}

/// Combat damage to your creatures (or your [subtype] permanents) this turn; the set is read as the
/// damage is dealt.
#[test]
fn combat_shields_this_turn() {
    let mut g = game_with(2, 2);
    let mk = |g: &mut Game, sub: Option<&'static str>| {
        let mut d = CardDef::spell(
            "Test Shield",
            "{W}",
            true,
            Ability::new(
                vec![],
                vec![Effect::LaneW5cOth4(
                    W5cOth4Effect::PreventCombatDamageToYoursThisTurn(sub),
                )],
            ),
        );
        d.lp_pb.w5c_oth4.effects = true;
        made_up(g, d)
    };
    let all = mk(&mut g, None);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
    let c = g.add_card(1, all, Zone::Hand);
    // Seat 1 casts it in seat 0's main phase.
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    combat(&mut g, &[dreadmaw], 1, &[(bear, dreadmaw)]);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(dmg(&g, dreadmaw), 2, "only seat 1's creatures");
    // Subtype: Dogs only.
    let mut g = game_with(2, 2);
    let dogs = mk(&mut g, Some("Dog"));
    let hound = put(&mut g, 0, "Patrol Hound");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let (b1, b2) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = g.add_card(0, dogs, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    combat(&mut g, &[hound, bear], 1, &[(b1, hound), (b2, bear)]);
    assert_eq!(dmg(&g, hound), 0);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

/// Damage by creatures this turn, combat or not, is prevented and gains the caster that much life.
#[test]
fn damage_by_creatures_is_prevented_and_gains_life() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::spell(
        "Test Chant",
        "{W}",
        true,
        Ability::new(
            vec![],
            vec![Effect::LaneW5cOth4(
                W5cOth4Effect::PreventDamageByCreaturesGainLife,
            )],
        ),
    );
    d.lp_pb.w5c_oth4.effects = true;
    let chant = made_up(&mut g, d);
    let goblin = put(&mut g, 0, "Goblin Guide");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = g.add_card(1, chant, Zone::Hand);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    combat(&mut g, &[goblin], 1, &[(bear, goblin)]);
    assert_eq!(zone(&g, goblin), Zone::Battlefield);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(
        life(&g)[1],
        44,
        "both creatures' 2 damage, to seat 1 (the caster)"
    );
    bolt(&mut g, 0, Target::Player(1));
    assert_eq!(life(&g)[1], 41, "a spell isn't a creature");
}

// ---- target checks ----

#[test]
fn target_checks() {
    let mut g = game_with(2, 2);
    let rhino = put(&mut g, 1, "Siege Rhino");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let goblin = put(&mut g, 1, "Goblin Guide");
    let mk = |g: &mut Game, f: Filter| {
        let d = CardDef::spell(
            "Test Check",
            "{0}",
            true,
            Ability::new(vec![f], vec![Effect::Destroy(0)]),
        );
        let d = made_up(g, d);
        g.add_card(0, d, Zone::Hand)
    };
    let any = Filter {
        players: false,
        ..Filter::ANY
    };
    let perm = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        nonland_permanents: true,
        ..Filter::ANY
    };
    let c = mk(
        &mut g,
        Filter {
            w5c_oth4: W5cOth4Check::Multicolored,
            ..any
        },
    );
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![rhino]);
    run(&mut g, pick(vec![]));
    let c = mk(
        &mut g,
        Filter {
            w5c_oth4: W5cOth4Check::Colorless,
            ..perm
        },
    );
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![ring]);
    run(&mut g, pick(vec![]));
    let c = mk(
        &mut g,
        Filter {
            w5c_oth4: W5cOth4Check::RedOrWhite,
            ..any
        },
    );
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&goblin), "red");
    assert!(!t.contains(&bear));
    run(&mut g, pick(vec![obj(goblin)]));
    // Nonattacking: an attacker isn't offered.
    let mut g = game_with(2, 2);
    let a = put(&mut g, 0, "Goblin Guide");
    let b = put(&mut g, 0, "Grizzly Bears");
    let d = CardDef::spell(
        "Test Nonattacking",
        "{0}",
        true,
        Ability::new(
            vec![Filter {
                w5c_oth4: W5cOth4Check::Nonattacking,
                ..Filter::CREATURE
            }],
            vec![Effect::Grant {
                slot: 0,
                keywords: Keywords::INDESTRUCTIBLE,
            }],
        ),
    );
    let d = made_up(&mut g, d);
    let c = g.add_card(0, d, Zone::Hand);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::DeclareAttackers && g.pending == Pending::Priority(0)
    });
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&b) && !t.contains(&a));
}

/// Artifact or enchantment cards (either type) and creature or planeswalker cards in a graveyard;
/// creature or planeswalker spells on the stack.
#[test]
fn card_and_spell_checks() {
    let mut g = game_with(2, 2);
    let gy = |g: &mut Game, n: &str| g.add_card(0, cid(n), Zone::Graveyard);
    let (ring, pacifism, bear, bolt_card, jace) = (
        gy(&mut g, "Sol Ring"),
        gy(&mut g, "Pacifism"),
        gy(&mut g, "Grizzly Bears"),
        gy(&mut g, "Lightning Bolt"),
        gy(&mut g, "Jace Beleren"),
    );
    let cards = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        graveyard: Some(false),
        ..Filter::ANY
    };
    let mk = |g: &mut Game, f: Filter| {
        let d = CardDef::spell(
            "Test Card Check",
            "{0}",
            true,
            Ability::new(vec![f], vec![Effect::Bounce(0)]),
        );
        let d = made_up(g, d);
        g.add_card(0, d, Zone::Hand)
    };
    let c = mk(
        &mut g,
        Filter {
            w5c_oth4: W5cOth4Check::ArtifactOrEnchantmentCard,
            ..cards
        },
    );
    act(&mut g, Action::Cast(c));
    let mut t = object_targets(&g);
    t.sort();
    let mut want = vec![ring, pacifism];
    want.sort();
    assert_eq!(t, want);
    run(&mut g, pick(vec![obj(ring)]));
    let c = mk(
        &mut g,
        Filter {
            w5c_oth4: W5cOth4Check::CreatureOrPlaneswalker,
            ..cards
        },
    );
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&bear) && t.contains(&jace) && !t.contains(&bolt_card) && !t.contains(&pacifism));
    run(&mut g, pick(vec![obj(jace)]));
    assert_eq!(zone(&g, jace), Zone::Hand);
}

// ---- prepare a target ----

#[test]
fn target_creature_becomes_prepared_and_unprepared() {
    let mut g = game_with(2, 2);
    let student = put(&mut g, 1, "Studious First-Year // Rampant Growth");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let mk = |g: &mut Game, e: W5cOth4Effect| {
        let mut d = CardDef::spell(
            "Test Prepare",
            "{0}",
            true,
            Ability::new(vec![Filter::CREATURE], vec![Effect::LaneW5cOth4(e)]),
        );
        d.lp_pb.w5c_oth4.effects = true;
        let d = made_up(g, d);
        g.add_card(0, d, Zone::Hand)
    };
    let c = mk(&mut g, W5cOth4Effect::BecomePrepared(0));
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![obj(student)]));
    assert!(g.is_prepared(student));
    let c = mk(&mut g, W5cOth4Effect::BecomePrepared(0));
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![obj(bear)]));
    assert!(!g.is_prepared(bear), "no prepare spell");
    let c = mk(&mut g, W5cOth4Effect::BecomeUnprepared(0));
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![obj(student)]));
    assert!(!g.is_prepared(student));
}

// ---- scopes and the static condition ----

fn static_of(scope: bolt_core::effect::Scope, p: i32, t: i32, k: Keywords) -> bolt_core::effect::Static {
    bolt_core::effect::Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only: false,
        condition: None,
        power: p,
        toughness: t,
        keywords: k,
        set_colors: None,
        becomes_land: false,
    }
}

#[test]
fn scopes_non_subtype_historic_and_other_any_of() {
    use bolt_core::effect::Scope;
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Lord", "{1}", 1, 1, Keywords::NONE);
    d.subtypes = vec!["Archon".into()];
    d.statics.push(static_of(
        Scope::W5cOth4NonSubtypeCreatures("Archon"),
        1,
        0,
        Keywords::NONE,
    ));
    d.statics.push(static_of(
        Scope::W5cOth4YourHistoricCreatures,
        0,
        0,
        Keywords::FLYING,
    ));
    d.statics.push(static_of(
        Scope::W5cOth4OtherYourAnyOf(&["Bear", "Dinosaur"]),
        0,
        1,
        Keywords::NONE,
    ));
    let lord = made_up(&mut g, d);
    let lord = put_def(&mut g, 0, lord);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ghalta = put(&mut g, 0, "Ghalta, Primal Hunger");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert_eq!(g.power(lord), 1, "an Archon");
    assert_eq!(
        (g.power(bear), g.toughness(bear)),
        (3, 3),
        "non-Archon +1/+0 and a Bear +0/+1"
    );
    assert_eq!(
        (g.power(theirs), g.toughness(theirs)),
        (3, 2),
        "anyone's non-Archon; only yours get the other"
    );
    assert!(g.keywords(ghalta).has(Keywords::FLYING) && !g.keywords(bear).has(Keywords::FLYING));
    assert!(g.keywords(lord).has(Keywords::FLYING) == g.types_of(lord).legendary);
    assert_eq!(g.toughness(lord), 1, "not itself");
}

#[test]
fn another_creature_entered_under_your_control_this_turn() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::creature("Test Outrider", "{1}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_oth4.effects = true;
    let mut s = static_of(bolt_core::effect::Scope::This, 2, 0, Keywords::NONE);
    s.condition = Some(bolt_core::effect::StaticCondition::W5cOth4OtherCreatureEntered);
    d.statics.push(s);
    let o = made_up(&mut g, d);
    // It entering itself doesn't count.
    let c = g.add_card(0, o, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.power(c), 1);
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bear));
    settle(&mut g);
    assert_eq!(g.power(c), 3);
    // It stays true after that creature leaves.
    bolt(&mut g, 0, obj(bear));
    assert_eq!(g.power(c), 3);
}

// ---- Dryad Militant's replacement and the small effects ----

#[test]
fn instant_and_sorcery_cards_are_exiled_instead() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::creature("Test Militant", "{1}", 2, 1, Keywords::NONE);
    d.lp_pb.w5c_oth4.exile_instant_sorcery_cards = true;
    let m = made_up(&mut g, d);
    let m = put_def(&mut g, 1, m);
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(zone(&g, b), Zone::Exile);
    bolt(&mut g, 0, obj(m));
    assert_eq!(zone(&g, m), Zone::Graveyard, "a creature card isn't");
    let b2 = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b2));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(zone(&g, b2), Zone::Graveyard, "the Militant is gone");
}

#[test]
fn double_life_shuffle_and_target_player_investigates() {
    let mut g = game_with(2, 2);
    let mk = |g: &mut Game, targets: Vec<Filter>, e: W5cOth4Effect| {
        let mut d = CardDef::spell(
            "Test Effect",
            "{0}",
            true,
            Ability::new(targets, vec![Effect::LaneW5cOth4(e)]),
        );
        d.lp_pb.w5c_oth4.effects = true;
        let d = made_up(g, d);
        g.add_card(0, d, Zone::Hand)
    };
    g.players[0].life = 15;
    let c = mk(&mut g, vec![], W5cOth4Effect::DoubleLifeDrawHandNoMaximum);
    let n = g.players[0].hand.len() - 1;
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.players[0].life, 30);
    assert_eq!(g.players[0].hand.len(), 2 * n);
    g.players[0].life = 40;
    let bear = put(&mut g, 1, "Grizzly Bears");
    let lib = g.players[1].library.len();
    let c = mk(
        &mut g,
        vec![Filter::CREATURE],
        W5cOth4Effect::ShuffleIntoOwnersLibrary(0),
    );
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![obj(bear)]));
    assert_eq!(zone(&g, bear), Zone::Library);
    assert_eq!(g.players[1].library.len(), lib + 1);
    let clue = g
        .defs
        .iter()
        .position(|d| d.token && d.name == "Clue")
        .expect("Clue");
    let c = mk(
        &mut g,
        vec![Filter::PLAYER],
        W5cOth4Effect::TargetPlayerInvestigates { slot: 0, def: clue },
    );
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![Target::Player(1)]));
    let clues = g.permanents(1).filter(|&x| g.def_of(x).name == "Clue").count();
    assert_eq!(clues, 1);
}
