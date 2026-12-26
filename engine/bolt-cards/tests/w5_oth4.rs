//! Cards push 5, round 2, core lane oth4: the cards its pieces unlock (src/scripts/w5_oth4.rs).
//! Helpers copied from tests/w5_cond.rs and tests/w5_post1.rs.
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
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::act;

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

fn game2() -> Game {
    game_with(2, 3)
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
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

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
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

/// Answers the first target offered of `want` (else yes, else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| yes_or_first(g))
    }
}

fn obj(x: ObjId) -> Target {
    Target::Object(x)
}

/// Takes `action`, answering targets with `want` in order, and resolves everything.
fn cast_at(g: &mut Game, action: Action, want: Vec<Target>) {
    act(g, action);
    run(g, pick(want));
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes priority around until seat `q` has it.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// The active player attacks with `attackers` (seat `q` where a seat is asked for), the defenders
/// block as `blocks` says (blocker, attacker), through combat damage to the second main phase;
/// triggers are answered with `f`.
fn combat_with(
    g: &mut Game,
    attackers: &[ObjId],
    q: usize,
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if can(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareBlockers(_)) && g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    if matches!(g.pending, Pending::DeclareBlockers(_)) {
        for &(blocker, attacker) in blocks {
            act(g, Action::Block { blocker, attacker });
        }
        act(g, Action::FinishBlocks);
    }
    advance(g, |g| g.step == Step::Main2);
}

fn combat(g: &mut Game, attackers: &[ObjId], q: usize, blocks: &[(ObjId, ObjId)]) {
    combat_with(g, attackers, q, blocks, first);
}

/// Player `p` casts Lightning Bolt (3 damage) at `t` and resolves it.
fn bolt(g: &mut Game, p: usize, t: Target) {
    // Its lands untapped first, so a test may cast several.
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = false;
    }
    let b = hand(g, p, "Lightning Bolt");
    priority_to(g, p);
    act(g, Action::Cast(b));
    run(g, pick(vec![t]));
}

// ---- prevention statics ----

#[test]
fn seraph_of_the_sword_takes_no_combat_damage() {
    supported("Seraph of the Sword");
    let mut g = game2();
    let seraph = put(&mut g, 1, "Seraph of the Sword");
    let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
    combat(&mut g, &[dreadmaw], 1, &[(seraph, dreadmaw)]);
    assert_eq!(zone(&g, seraph), Zone::Battlefield);
    assert_eq!(dmg(&g, seraph), 0);
    assert_eq!(dmg(&g, dreadmaw), 3, "it deals its own");
    assert!(g.keywords(seraph).has(Keywords::FLYING));
    bolt(&mut g, 0, obj(seraph));
    assert_eq!(
        zone(&g, seraph),
        Zone::Graveyard,
        "noncombat damage isn't prevented"
    );
}

#[test]
fn fog_bank_neither_takes_nor_deals_combat_damage() {
    supported("Fog Bank");
    let mut g = game2();
    let bank = put(&mut g, 1, "Fog Bank");
    let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
    combat(&mut g, &[dreadmaw], 1, &[(bank, dreadmaw)]);
    assert_eq!((dmg(&g, bank), dmg(&g, dreadmaw)), (0, 0));
    assert!(g.keywords(bank).has(Keywords::DEFENDER));
}

#[test]
fn emmara_tandris_protects_your_creature_tokens() {
    supported("Emmara Tandris");
    let mut g = game2();
    put(&mut g, 0, "Emmara Tandris");
    let alarm = hand(&mut g, 0, "Raise the Alarm");
    act(&mut g, Action::Cast(alarm));
    settle(&mut g);
    let soldiers = tokens(&g, 0, "Soldier");
    assert_eq!(soldiers.len(), 2);
    bolt(&mut g, 1, obj(soldiers[0]));
    assert_eq!(zone(&g, soldiers[0]), Zone::Battlefield);
    let bear = put(&mut g, 0, "Grizzly Bears");
    bolt(&mut g, 1, obj(bear));
    assert_eq!(zone(&g, bear), Zone::Graveyard, "not a nontoken creature");
}

/// 4 seats: seat 2's Bolts at seat 0 and seat 0's Bear are prevented; seat 0's combat damage
/// isn't, nor damage to the Wanderer itself. Its −2 exiles only power 4 or greater.
#[test]
fn the_wanderer_prevents_noncombat_damage_to_you_and_your_other_permanents() {
    supported("The Wanderer");
    let mut g = game_with(4, 2);
    let w = put(&mut g, 0, "The Wanderer");
    g.objects[w.0 as usize].loyalty = 5; // as it would enter
    let bear = put(&mut g, 0, "Grizzly Bears");
    bolt(&mut g, 2, Target::Player(0));
    bolt(&mut g, 2, obj(bear));
    assert_eq!(life(&g)[0], 40);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    bolt(&mut g, 2, obj(w));
    assert_eq!(g.objects[w.0 as usize].loyalty, 2, "not itself");
    let (big, small) = (
        put(&mut g, 2, "Colossal Dreadmaw"),
        put(&mut g, 2, "Grizzly Bears"),
    );
    priority_to(&mut g, 0);
    act(&mut g, Action::Loyalty(w, 0));
    let t = object_targets(&g);
    assert!(t.contains(&big) && !t.contains(&small));
    run(&mut g, pick(vec![obj(big)]));
    assert_eq!(zone(&g, big), Zone::Exile);
}

#[test]
fn temple_altisaur_prevents_all_but_one_to_another_dinosaur() {
    supported("Temple Altisaur");
    let mut g = game2();
    let alt = put(&mut g, 0, "Temple Altisaur");
    let dino = put(&mut g, 0, "Pugnacious Hammerskull");
    let theirs = put(&mut g, 1, "Pugnacious Hammerskull");
    bolt(&mut g, 1, obj(dino));
    assert_eq!(dmg(&g, dino), 1);
    bolt(&mut g, 1, obj(alt));
    assert_eq!(dmg(&g, alt), 3, "not itself");
    bolt(&mut g, 0, obj(theirs));
    assert_eq!(dmg(&g, theirs), 3, "not an opponent's Dinosaur");
}

#[test]
fn panther_habit_turns_damage_into_counters() {
    supported("Panther Habit");
    let mut g = game2();
    let habit = put(&mut g, 0, "Panther Habit");
    let bear = put(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, Action::Activate(habit, 0), vec![obj(bear)]);
    assert_eq!(g.objects[habit.0 as usize].attached_to.map(|a| a.0), Some(bear));
    bolt(&mut g, 1, obj(bear));
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!((dmg(&g, bear), g.objects[bear.0 as usize].counters), (0, 3));
}

// ---- prevention this turn ----

#[test]
fn loyal_unicorn_shields_your_creatures_while_you_control_your_commander() {
    supported("Loyal Unicorn");
    // Without the commander: nothing.
    let mut g = game2();
    put(&mut g, 0, "Loyal Unicorn");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let blocker = put(&mut g, 1, "Colossal Dreadmaw");
    combat(&mut g, &[bear], 1, &[(blocker, bear)]);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    // With it: combat damage to your creatures is prevented and the others gain vigilance.
    let mut g = game2();
    put(&mut g, 0, "Loyal Unicorn");
    let cmd = put(&mut g, 0, "Bello, Bard of the Brambles");
    g.commanders[0] = Some(cmd);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let blocker = put(&mut g, 1, "Colossal Dreadmaw");
    combat(&mut g, &[bear], 1, &[(blocker, bear)]);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert!(!g.objects[bear.0 as usize].tapped, "vigilance");
    assert_eq!(dmg(&g, blocker), 2, "only your creatures");
}

#[test]
fn pack_leader_pumps_dogs_and_shields_them_when_it_attacks() {
    supported("Pack Leader");
    let mut g = game2();
    let leader = put(&mut g, 0, "Pack Leader");
    let hound = put(&mut g, 0, "Patrol Hound");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(hound), 3, "Other Dogs get +1/+1");
    assert_eq!(g.power(leader), 2);
    let (b1, b2, b3) = (
        put(&mut g, 1, "Colossal Dreadmaw"),
        put(&mut g, 1, "Colossal Dreadmaw"),
        put(&mut g, 1, "Colossal Dreadmaw"),
    );
    combat(
        &mut g,
        &[leader, hound, bear],
        1,
        &[(b1, leader), (b2, hound), (b3, bear)],
    );
    assert_eq!(zone(&g, leader), Zone::Battlefield);
    assert_eq!(zone(&g, hound), Zone::Battlefield);
    assert_eq!(zone(&g, bear), Zone::Graveyard, "not a Dog");
}

/// 4 seats: seat 0's Chant, seat 0 attacks seat 2 whose Bear blocks: both creatures' damage is
/// prevented and seat 0 gains 4.
#[test]
fn chant_of_vitu_ghazi_prevents_creature_damage_and_gains_that_much() {
    supported("Chant of Vitu-Ghazi");
    let mut g = game_with(4, 2);
    let goblin = put(&mut g, 0, "Goblin Guide");
    let bear = put(&mut g, 2, "Grizzly Bears");
    let chant = hand(&mut g, 0, "Chant of Vitu-Ghazi");
    act(&mut g, Action::Cast(chant));
    settle(&mut g);
    assert_eq!(zone(&g, chant), Zone::Graveyard);
    combat(&mut g, &[goblin], 2, &[(bear, goblin)]);
    assert_eq!((dmg(&g, goblin), dmg(&g, bear)), (0, 0));
    assert_eq!(life(&g), vec![44, 40, 40, 40]);
    bolt(&mut g, 2, Target::Player(0));
    assert_eq!(life(&g)[0], 41, "a spell isn't a creature");
}

#[test]
fn impractical_joke_stops_prevention_and_deals_three() {
    supported("Impractical Joke");
    let mut g = game2();
    let seraph = put(&mut g, 1, "Seraph of the Sword");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let joke = hand(&mut g, 0, "Impractical Joke");
    cast_at(&mut g, Action::Cast(joke), vec![obj(bear)]);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
    combat(&mut g, &[dreadmaw], 1, &[(seraph, dreadmaw)]);
    assert_eq!(
        zone(&g, seraph),
        Zone::Graveyard,
        "combat damage can't be prevented this turn"
    );
    // Up to one: no target at all.
    let mut g = game2();
    let joke = hand(&mut g, 0, "Impractical Joke");
    act(&mut g, Action::Cast(joke));
    run(&mut g, |g| if can(g, Action::No) { Action::No } else { first(g) });
    assert_eq!(zone(&g, joke), Zone::Graveyard);
    assert_eq!(g.w5co4.unpreventable_turn, g.turn);
}

// ---- "plus N" ----

/// 4 seats: Bolts at seat 2 and seat 2's creature get +1; at you, at yours, or seat 2's own source
/// don't. Prowess.
#[test]
fn tomik_adds_one_to_noncombat_damage_to_opponents() {
    supported("Tomik, Izzet Sparkmage");
    let mut g = game_with(4, 2);
    let tomik = put(&mut g, 0, "Tomik, Izzet Sparkmage");
    let mine = put(&mut g, 0, "Siege Rhino");
    let theirs = put(&mut g, 2, "Siege Rhino");
    bolt(&mut g, 0, Target::Player(2));
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    assert_eq!(g.power(tomik), 2, "prowess");
    bolt(&mut g, 0, obj(theirs));
    assert_eq!(dmg(&g, theirs), 4);
    bolt(&mut g, 0, obj(mine));
    assert_eq!(dmg(&g, mine), 3);
    bolt(&mut g, 2, Target::Player(1));
    assert_eq!(life(&g)[1], 37, "not seat 2's source");
}

#[test]
fn hawkeye_adds_his_power_to_noncombat_damage_to_opponents() {
    supported("Hawkeye, Young Avenger");
    let mut g = game2();
    let h = put(&mut g, 0, "Hawkeye, Young Avenger");
    bolt(&mut g, 0, Target::Player(1));
    assert_eq!(life(&g)[1], 35, "3 plus 2");
    g.objects[h.0 as usize].counters = 2;
    bolt(&mut g, 0, Target::Player(1));
    assert_eq!(life(&g)[1], 28, "3 plus 4");
    let goblin = put(&mut g, 0, "Goblin Guide");
    combat(&mut g, &[goblin], 1, &[]);
    assert_eq!(life(&g)[1], 26, "combat damage isn't noncombat");
    assert!(g.keywords(h).has(Keywords::REACH));
}

/// 4 seats: X = 2 fire counters; combat and noncombat damage to seat 2 get +2.
#[test]
fn fated_firepower_adds_its_fire_counters() {
    supported("Fated Firepower");
    let mut g = game_with(4, 3);
    let f = hand(&mut g, 0, "Fated Firepower");
    act(&mut g, Action::CastX(f, 2));
    settle(&mut g);
    assert_eq!(zone(&g, f), Zone::Battlefield);
    assert_eq!(g.objects[f.0 as usize].kind_counters, 2);
    bolt(&mut g, 0, Target::Player(2));
    assert_eq!(life(&g), vec![40, 40, 35, 40]);
    let goblin = put(&mut g, 0, "Goblin Guide");
    combat(&mut g, &[goblin], 2, &[]);
    assert_eq!(life(&g)[2], 31);
    bolt(&mut g, 0, Target::Player(0));
    assert_eq!(life(&g)[0], 37, "not to you");
}

// ---- target checks ----

#[test]
fn white_widow_counters_two_or_returns_an_artifact_or_enchantment_card() {
    supported("White Widow, Free Agent");
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let pacifism = graveyard(&mut g, 0, "Pacifism");
    let bear_card = graveyard(&mut g, 0, "Grizzly Bears");
    let w = hand(&mut g, 0, "White Widow, Free Agent");
    act(&mut g, Action::Cast(w));
    run(&mut g, |g| {
        if can(g, Action::Mode(1)) {
            return Action::Mode(1);
        }
        let t = object_targets(g);
        assert!(t.contains(&ring) && t.contains(&pacifism) && !t.contains(&bear_card));
        Action::Target(obj(pacifism))
    });
    assert_eq!(zone(&g, pacifism), Zone::Hand);
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let w = hand(&mut g, 0, "White Widow, Free Agent");
    act(&mut g, Action::Cast(w));
    let mut want = vec![a, b];
    run(&mut g, |g| {
        if can(g, Action::Mode(0)) {
            return Action::Mode(0);
        }
        Action::Target(obj(want.remove(0)))
    });
    assert_eq!(
        (g.objects[a.0 as usize].counters, g.objects[b.0 as usize].counters),
        (1, 1)
    );
}

#[test]
fn hanna_returns_an_artifact_or_enchantment_card() {
    supported("Hanna, Ship's Navigator");
    let mut g = game2();
    let hanna = put(&mut g, 0, "Hanna, Ship's Navigator");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(hanna, 0));
    let t = object_targets(&g);
    assert!(t.contains(&ring) && !t.contains(&bear));
    run(&mut g, pick(vec![obj(ring)]));
    assert_eq!(zone(&g, ring), Zone::Hand);
    assert!(g.objects[hanna.0 as usize].tapped);
}

#[test]
fn obscura_charm_modes() {
    supported("Obscura Charm");
    let mut g = game2();
    let finks = graveyard(&mut g, 0, "Kitchen Finks");
    let rhino = graveyard(&mut g, 0, "Siege Rhino");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let helix = graveyard(&mut g, 0, "Lightning Helix");
    let c = hand(&mut g, 0, "Obscura Charm");
    act(&mut g, Action::CastModal(c, 0));
    assert_eq!(
        object_targets(&g),
        vec![finks],
        "not {rhino:?} (mana value 4), {bear:?} (mono) or {helix:?} (not a permanent card)"
    );
    run(&mut g, pick(vec![obj(finks)]));
    assert_eq!(zone(&g, finks), Zone::Battlefield);
    assert!(g.objects[finks.0 as usize].tapped);
    // Destroy a creature or planeswalker with mana value 3 or less.
    let (small, big) = (
        put(&mut g, 1, "Grizzly Bears"),
        put(&mut g, 1, "Colossal Dreadmaw"),
    );
    let c = hand(&mut g, 0, "Obscura Charm");
    act(&mut g, Action::CastModal(c, 2));
    let t = object_targets(&g);
    assert!(t.contains(&small) && !t.contains(&big));
    run(&mut g, pick(vec![obj(small)]));
    assert_eq!(zone(&g, small), Zone::Graveyard);
    // Counter an instant.
    let b = hand(&mut g, 1, "Lightning Bolt");
    priority_to(&mut g, 1);
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(Target::Player(0)));
    priority_to(&mut g, 0);
    let c = hand(&mut g, 0, "Obscura Charm");
    let before = life(&g)[0];
    cast_at(&mut g, Action::CastModal(c, 1), vec![obj(b)]);
    assert_eq!(life(&g)[0], before, "countered");
}

#[test]
fn goblin_cratermaker_shocks_a_creature_or_destroys_a_colorless_permanent() {
    supported("Goblin Cratermaker");
    let mut g = game2();
    let cm = put(&mut g, 0, "Goblin Cratermaker");
    let ring = put(&mut g, 1, "Sol Ring");
    let pacifism = put(&mut g, 1, "Pacifism");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(cm, 1));
    let t = object_targets(&g);
    assert!(t.contains(&ring) && !t.contains(&pacifism) && !t.contains(&bear));
    run(&mut g, pick(vec![obj(ring)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(zone(&g, cm), Zone::Graveyard);
    let cm = put(&mut g, 0, "Goblin Cratermaker");
    cast_at(&mut g, Action::Activate(cm, 0), vec![obj(bear)]);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

#[test]
fn launch_mishap_counters_a_creature_spell_and_makes_a_thopter() {
    supported("Launch Mishap");
    let mut g = game2();
    let bear = hand(&mut g, 1, "Grizzly Bears");
    let b = hand(&mut g, 1, "Lightning Bolt");
    priority_to(&mut g, 1);
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(Target::Player(0)));
    priority_to(&mut g, 0);
    let m = hand(&mut g, 0, "Launch Mishap");
    assert!(
        !can(&g, Action::Cast(m)),
        "an instant isn't a creature or planeswalker spell"
    );
    settle(&mut g);
    // Seat 1's turn: it casts the Bear.
    advance(&mut g, |g| {
        g.active == 1 && g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    act(&mut g, Action::Cast(bear));
    priority_to(&mut g, 0);
    cast_at(&mut g, Action::Cast(m), vec![obj(bear)]);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Thopter").len(), 1);
}

#[test]
fn flourishing_grapple_hits_a_red_or_white_permanent() {
    supported("Flourishing Grapple");
    let mut g = game2();
    let goblin = put(&mut g, 1, "Goblin Guide");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Flourishing Grapple");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&goblin) && !t.contains(&bear));
    run(&mut g, pick(vec![obj(goblin), obj(dreadmaw)]));
    assert_eq!(zone(&g, goblin), Zone::Graveyard);
    assert_eq!(dmg(&g, dreadmaw), 0, "a bite, not a fight");
}

#[test]
fn spider_man_taps_to_make_a_nonattacking_creature_indestructible() {
    supported("Spider-Man, To the Rescue");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Spider-Man, To the Rescue");
    act(&mut g, Action::Cast(s));
    run(&mut g, |g| {
        let t = object_targets(g);
        if !t.is_empty() {
            assert!(!t.contains(&s), "another");
            return Action::Target(obj(bear));
        }
        yes_or_first(g)
    });
    assert!(g.objects[s.0 as usize].tapped);
    assert!(g.keywords(bear).has(Keywords::INDESTRUCTIBLE));
    let k = g.keywords(s);
    assert!(k.has(Keywords::REACH) && k.has(Keywords::VIGILANCE));
}

#[test]
fn rewrite_regrets_returns_a_planeswalker_card_and_empowers_jace() {
    supported("Rewrite Regrets");
    let mut g = game2();
    let jace = graveyard(&mut g, 0, "Jace Beleren");
    let bolt_card = graveyard(&mut g, 0, "Lightning Bolt");
    let ghalta = graveyard(&mut g, 0, "Ghalta, Primal Hunger");
    let c = hand(&mut g, 0, "Rewrite Regrets");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&jace) && !t.contains(&bolt_card) && !t.contains(&ghalta));
    run(&mut g, pick(vec![obj(jace)]));
    assert_eq!(zone(&g, jace), Zone::Battlefield);
    let tok: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.is_token(x) && g.types_of(x).planeswalker)
        .collect();
    assert_eq!(tok.len(), 1);
    assert_eq!(g.objects[tok[0].0 as usize].loyalty, 2);
}

// ---- prepare a target ----

#[test]
fn biblioplex_tomekeeper_prepares_or_unprepares_a_creature() {
    supported("Biblioplex Tomekeeper");
    let mut g = game2();
    let student = put(&mut g, 1, "Studious First-Year // Rampant Growth");
    let t = hand(&mut g, 0, "Biblioplex Tomekeeper");
    act(&mut g, Action::Cast(t));
    run(&mut g, |g| {
        if can(g, Action::Mode(0)) {
            return Action::Mode(0);
        }
        Action::Target(obj(student))
    });
    assert!(g.is_prepared(student));
    let t = hand(&mut g, 0, "Biblioplex Tomekeeper");
    act(&mut g, Action::Cast(t));
    run(&mut g, |g| {
        if can(g, Action::Mode(1)) {
            return Action::Mode(1);
        }
        Action::Target(obj(student))
    });
    assert!(!g.is_prepared(student));
}

#[test]
fn skycoach_waypoint_taps_for_colorless_or_prepares_a_creature() {
    supported("Skycoach Waypoint");
    let mut g = game2();
    let w = put(&mut g, 0, "Skycoach Waypoint");
    let student = put(&mut g, 0, "Studious First-Year // Rampant Growth");
    cast_at(&mut g, Action::Activate(w, 0), vec![obj(student)]);
    assert!(g.is_prepared(student));
    assert!(g.objects[w.0 as usize].tapped);
}

// ---- scopes and a static condition ----

#[test]
fn harmonious_archon_makes_other_creatures_three_three() {
    supported("Harmonious Archon");
    let mut g = game2();
    let dreadmaw = put(&mut g, 1, "Colossal Dreadmaw");
    let a = hand(&mut g, 0, "Harmonious Archon");
    act(&mut g, Action::Cast(a));
    settle(&mut g);
    let humans = tokens(&g, 0, "Human");
    assert_eq!(humans.len(), 2);
    assert_eq!((g.power(humans[0]), g.toughness(humans[0])), (3, 3));
    assert_eq!((g.power(dreadmaw), g.toughness(dreadmaw)), (3, 3), "anyone's");
    assert_eq!((g.power(a), g.toughness(a)), (4, 5), "not an Archon");
    // Counters still count on top of the base 3/3 (layer 7c).
    g.objects[dreadmaw.0 as usize].counters = 1;
    assert_eq!(g.power(dreadmaw), 4);
}

#[test]
fn on_the_shoulders_of_giants_gives_historic_creatures_flying() {
    supported("On the Shoulders of Giants");
    let mut g = game2();
    put(&mut g, 0, "On the Shoulders of Giants");
    let ghalta = put(&mut g, 0, "Ghalta, Primal Hunger");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Ghalta, Primal Hunger");
    assert!(g.keywords(ghalta).has(Keywords::FLYING), "legendary");
    assert!(!g.keywords(bear).has(Keywords::FLYING));
    assert!(!g.keywords(theirs).has(Keywords::FLYING), "you control");
}

#[test]
fn kirri_pumps_other_plants_and_treefolk_and_returns_a_card() {
    supported("Kirri, Talented Sprout");
    let mut g = game2();
    let kirri = put(&mut g, 0, "Kirri, Talented Sprout");
    let wall = put(&mut g, 0, "Wall of Blossoms");
    let ancients = put(&mut g, 0, "Indomitable Ancients");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(
        (g.power(wall), g.power(ancients), g.power(bear), g.power(kirri)),
        (2, 4, 2, 0)
    );
    let forest = graveyard(&mut g, 0, "Forest");
    let bear_card = graveyard(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| {
        g.step == Step::Main2 && (!g.items.is_empty() || matches!(g.pending, Pending::ChooseTarget(_)))
    });
    let t = object_targets(&g);
    assert!(t.contains(&forest) && !t.contains(&bear_card));
    run(&mut g, pick(vec![obj(forest)]));
    assert_eq!(zone(&g, forest), Zone::Hand);
}

#[test]
fn bristlebane_outrider_gets_two_once_another_creature_entered() {
    supported("Bristlebane Outrider");
    let mut g = game2();
    let o = put(&mut g, 0, "Bristlebane Outrider");
    assert_eq!(g.power(o), 3);
    put(&mut g, 1, "Grizzly Bears"); // not under your control
    assert_eq!(g.power(o), 3);
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bear));
    settle(&mut g);
    assert_eq!(g.power(o), 5);
    // Next turn: gone again.
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    assert_eq!(g.power(o), 3);
}

#[test]
fn dryad_militant_exiles_instants_and_sorceries() {
    supported("Dryad Militant");
    let mut g = game2();
    put(&mut g, 1, "Dryad Militant");
    let b = hand(&mut g, 0, "Lightning Bolt");
    cast_at(&mut g, Action::Cast(b), vec![Target::Player(1)]);
    assert_eq!(zone(&g, b), Zone::Exile);
    let bear = put(&mut g, 0, "Grizzly Bears");
    bolt(&mut g, 0, obj(bear));
    assert_eq!(zone(&g, bear), Zone::Graveyard, "not a creature card");
}

// ---- small effects ----

#[test]
fn panther_pounce_target_player_investigates_and_the_creature_flies() {
    supported("Panther Pounce");
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Panther Pounce");
    cast_at(&mut g, Action::Cast(c), vec![Target::Player(1), obj(bear)]);
    assert_eq!(tokens(&g, 1, "Clue").len(), 1, "seat 1 investigates");
    assert_eq!(tokens(&g, 0, "Clue").len(), 0);
    assert_eq!(g.power(bear), 3);
    assert!(g.keywords(bear).has(Keywords::FLYING));
    assert!(!g.objects[bear.0 as usize].tapped);
}

#[test]
fn live_long_and_prosper_doubles_life_and_draws_a_hand() {
    supported("Live Long and Prosper");
    let mut g = game2();
    let c = hand(&mut g, 0, "Live Long and Prosper");
    let n = g.players[0].hand.len() - 1;
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(life(&g)[0], 80);
    assert_eq!(g.players[0].hand.len(), 2 * n);
    assert_eq!(g.no_max_hand_turn[0], g.turn);
}

#[test]
fn ice_magic_tiers() {
    supported("Ice Magic");
    let mut g = game2();
    let d = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Ice Magic");
    let lib = g.players[1].library.len();
    cast_at(&mut g, Action::CastModal(c, 2), vec![obj(d)]);
    assert_eq!(zone(&g, d), Zone::Library);
    assert_eq!(g.players[1].library.len(), lib + 1, "its owner's library");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = false;
    }
    let c = hand(&mut g, 0, "Ice Magic");
    cast_at(&mut g, Action::CastModal(c, 0), vec![obj(bear)]);
    assert_eq!(zone(&g, bear), Zone::Hand);
}

// ---- searches ----

fn pick_card(want: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(want)) {
            Action::Pick(want)
        } else {
            yes_or_first(g)
        }
    }
}

#[test]
fn mystical_teachings_finds_an_instant_or_a_flash_card() {
    supported("Mystical Teachings");
    let mut g = game2();
    let viper = g.add_card(0, cid("Ambush Viper"), Zone::Library);
    let bolt_card = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let c = hand(&mut g, 0, "Mystical Teachings");
    act(&mut g, Action::Cast(c));
    let mut seen = Vec::new();
    run(&mut g, |g| {
        let picks: Vec<ObjId> = g
            .legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::Pick(x) => Some(x),
                _ => None,
            })
            .collect();
        if !picks.is_empty() {
            seen = picks;
            return Action::Pick(viper);
        }
        yes_or_first(g)
    });
    assert!(seen.contains(&viper) && seen.contains(&bolt_card) && !seen.contains(&bear));
    assert_eq!(zone(&g, viper), Zone::Hand);
}

#[test]
fn loyal_tutor_puts_a_planeswalker_on_top() {
    supported("Loyal Tutor");
    let mut g = game2();
    let jace = g.add_card(0, cid("Jace Beleren"), Zone::Library);
    for _ in 0..3 {
        g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    }
    let c = hand(&mut g, 0, "Loyal Tutor");
    act(&mut g, Action::Cast(c));
    run(&mut g, pick_card(jace));
    assert_eq!(g.players[0].library.last(), Some(&jace));
}

#[test]
fn eccentric_pestfinder_prepares_after_you_gain_life() {
    supported("Eccentric Pestfinder");
    // No life gained: not prepared at the end step.
    let mut g = game_with(2, 2);
    let p = put(&mut g, 0, "Eccentric Pestfinder");
    advance(&mut g, |g| g.active == 1);
    assert!(!g.is_prepared(p));
    // Life gained (Lightning Helix): prepared at this end step; Turn Stones makes a Pest for each
    // opponent.
    let mut g = game_with(4, 2);
    let p = put(&mut g, 0, "Eccentric Pestfinder");
    let h = hand(&mut g, 0, "Lightning Helix");
    cast_at(&mut g, Action::Cast(h), vec![Target::Player(2)]);
    assert!(!g.is_prepared(p));
    advance(&mut g, |g| g.active == 1);
    assert!(g.is_prepared(p));
    advance(&mut g, |g| g.active == 0 && g.step == Step::Main1);
    act(&mut g, Action::CastOmen(p));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Pest").len(), 3);
    assert!(!g.is_prepared(p));
}

// ---- the lane ----

#[test]
fn every_lane_w5_oth4_card_is_supported() {
    for name in bolt_cards::scripts::W5_OTH4_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // - Scripted by lane core-scope (not in this base): Death Baron, Crossway Troublemakers, Always
    //   Watching, Thraben Watcher, Lord of the Undead, Bad Moon.
    // - Firebending (mana that lasts until end of combat), left to the keyword-trigger lanes that
    //   hold it too: Azula, On the Hunt; Rough Rhino Cavalry; Fire Sages; Tundra Tank; Uncle Iroh.
    // - Prepare: Lorehold Archivist (an "artifact and/or creature cards" count and a plain token
    //   copy of a graveyard card); Yavimaya Bloomsage (Channel's life-for-mana); Jadzi (no Oracle's
    //   Gift text in the pool).
    // - Attack restrictions and attack counts: Pet Sehlat ("can't attack alone" needs a check when
    //   attackers are finished); Sokka; Avengers Assemble!; Yuriko; Crowd of True Believers;
    //   Angler Turtle; Tomik, Orzhov Lawmage; Rocksteady and Flopsie (blocked by no more than one,
    //   per subtype or power); Kira Nerys (enters attacking).
    // - Triggers the engine has no event for: Danitha, Sword of Hope; Danitha, Spear of Agony;
    //   Mockingbird; Loki; Rewrite History; Attuma; The Chief Warg; Killian's Confidence; Tetsuko
    //   Umezawa; Fblthp; Tinybones; Titanbones; The Master of Lake-town; Mindsparker; Virulent
    //   Silencer; Arnyn; Retched Wretch; Long Feng; Curzon Dax; Merry; Super Intelligence; Aang
    //   (next upkeep); Champion of the Path; Koth; The War Doctor.
    // - Return/zone replacements: Zuko (under an opponent's control); Thunderbolts Conspiracy;
    //   Hellcat; Dr. McCoy (destroy replacement); Scorching Dragonfire (planeswalkers); Supper for
    //   Spiders; Worlds Within Worlds; Wilt-Leaf Liege (discard replacement); Sothera.
    // - Mass and odd effects: Curious Colossus; The City on the Edge of Forever; Out of Time;
    //   Immovable Rod; Tangletrove Kelp; Toph (artifacts are lands); Lifecraft Engine; Mornsong Aria;
    //   Mister Negative (exchange life totals); V'Ger; Bartz and Boko; Pitiless Fists (enchanted
    //   creature fights); Ancient Adamantoise (redirect to it); Loot (negative power damage);
    //   Speedball (new targets); Symbiote Spider-Man; Terminal Velocity; Rabid Attack; Barbed
    //   Bloodletter (granted wither); Lo and Li (lifelink for spells); Nameless Inversion (lose all
    //   creature types); Honest Work (renames); Foraging Wickermaw; Quark (can't sacrifice); Romulan
    //   Bird-of-Prey; Seht's Tiger (player protection from a colour); Unbury; Rick Jones; Identity
    //   Echo, Skyserpent Seeker, U.S.S. Voyager (reveal until N); Elemental Teachings (opponent
    //   splits); Scientist Supreme of A.I.M. (ability from an artifact source); Captain Mar-Vell (its
    //   flash condition lives in lane pa's module).
}

/// Only this lane's cards use core lane oth4's pieces (`Filter::w5c_oth4`, `Effect::LaneW5cOth4`,
/// `W5cOth4Ext`).
#[test]
fn only_lane_w5_oth4_cards_use_the_oth4_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_OTH4_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_oth4 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.loyalty_abilities,
                    f.omen
                );
                s.contains("LaneW5cOth4")
                    || s.matches("w5c_oth4: ").count() != s.matches("w5c_oth4: None").count()
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane oth4's pieces",
                d.name
            );
        }
    }
}
