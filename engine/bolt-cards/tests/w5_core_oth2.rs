//! Push 5 core round 2, lane oth2: evasion, opponents' artifact abilities, damage doublers, "draw two
//! instead", the first-turns cast lock, creature-or-X targets and the delayed token removals
//! (bolt-core game/w5c_oth2.rs), each tested on a made-up card that opts in. The real cards are in
//! tests/w5_oth2.rs. Helpers copied from tests/w5_core_post1.rs.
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
    Ability, Action, Activated, CardDef, CommanderOptions, Condition, Controller, Decision, Effect, Filter,
    Game, Keywords, ManaCost, ObjId, Pending, Step, Target, Trigger, W5cOth2Effect, W5cOth2Only,
    W5cOth2Sources, When, Who, Zone,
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

/// Adds a made-up card to the game's definitions; its index.
fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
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

/// Answers targets with the first offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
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

/// Passes to the declare-attackers step of this turn (or its second main phase, when nothing can
/// attack and the step offers no declaration).
fn to_attacks(g: &mut Game) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
}

fn may_attack(g: &Game, a: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|x| matches!(*x, Action::Attack(c) | Action::AttackPlayer(c, _) if c == a))
}

/// Player 0 casts Lightning Bolt at `t` and resolves it (and any triggers).
fn bolt(g: &mut Game, t: Target) {
    let b = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    act(g, Action::Cast(b));
    run(g, pick(vec![t]));
}

/// Seat `q`'s turn `turn`, at its first main phase with priority (played through).
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

fn bear(g: &mut Game) -> usize {
    made_up(g, CardDef::creature("Test Bear", "{1}", 2, 2, Keywords::NONE))
}

/// Seat 0 attacks with `a` (two seats) and stops at declare blockers.
fn to_blocks(g: &mut Game, a: ObjId) {
    to_attacks(g);
    act(g, Action::Attack(a));
    act(g, Action::FinishAttacks);
    advance(g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
}

fn may_block(g: &Game, blocker: ObjId, attacker: ObjId) -> bool {
    legal(g, Action::Block { blocker, attacker })
}

/// A made-up permanent (an enchantment) with this lane text.
fn with_text(g: &mut Game, name: &str, f: impl Fn(&mut CardDef)) -> usize {
    let mut d = CardDef::creature(name, "{1}", 0, 1, Keywords::NONE);
    f(&mut d);
    made_up(g, d)
}

/// A made-up "{0}: [effects]" artifact.
fn activator(g: &mut Game, name: &str, targets: Vec<Filter>, effects: Vec<Effect>) -> usize {
    let mut d = CardDef::creature(name, "{1}", 0, 1, Keywords::NONE);
    d.types.creature = false;
    d.types.artifact = true;
    d.activated.push(Activated {
        ability: Ability::new(targets, effects),
        ..Activated::default()
    });
    made_up(g, d)
}

#[test]
fn the_gate_stays_off_without_lane_cards() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Grizzly Bears");
    assert!(!g.w5co2.on);
    let d = with_text(&mut g, "Test Spock", |d| {
        d.lp_pb.w5c_oth2.draws_two_instead = true
    });
    put_def(&mut g, 0, d);
    assert!(g.w5co2.on);
}

// ---- evasion ----

#[test]
fn the_three_evasion_texts() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Sneak", "{1}", 2, 2, Keywords::NONE);
    d.lp_pb.w5c_oth2.unblockable_by_color = Some(4);
    let green = made_up(&mut g, d);
    let mut d = CardDef::creature("Test Glider", "{1}", 2, 2, Keywords::NONE);
    d.lp_pb.w5c_oth2.unblockable_except_flying = true;
    let glider = made_up(&mut g, d);
    let mut d = CardDef::creature("Test Organic", "{1}", 2, 2, Keywords::NONE);
    d.lp_pb.w5c_oth2.unblockable_by_artifact_creatures = true;
    let organic = made_up(&mut g, d);
    let elf = put(&mut g, 1, "Llanowar Elves");
    let thopter = put(&mut g, 1, "Ornithopter");
    let lions = put(&mut g, 1, "Savannah Lions");
    let a = put_def(&mut g, 0, green);
    to_blocks(&mut g, a);
    assert!(!may_block(&g, elf, a), "green");
    assert!(may_block(&g, lions, a) && may_block(&g, thopter, a));

    let defs = g.defs.clone();
    let mut g = game_with(2, 1);
    g.defs = defs; // the made-up cards above
    let elf = put(&mut g, 1, "Llanowar Elves");
    let thopter = put(&mut g, 1, "Ornithopter");
    let a = put_def(&mut g, 0, glider);
    to_blocks(&mut g, a);
    assert!(may_block(&g, thopter, a), "flying");
    assert!(!may_block(&g, elf, a));

    let defs = g.defs.clone();
    let mut g = game_with(2, 1);
    g.defs = defs; // the made-up cards above
    let elf = put(&mut g, 1, "Llanowar Elves");
    let thopter = put(&mut g, 1, "Ornithopter");
    let a = put_def(&mut g, 0, organic);
    to_blocks(&mut g, a);
    assert!(!may_block(&g, thopter, a), "an artifact creature");
    assert!(may_block(&g, elf, a));
}

// ---- damage doublers ----

#[test]
fn doublers_multiply_and_each_reads_its_kind() {
    let mut g = game_with(2, 1);
    let all = with_text(&mut g, "Test Doubler", |d| {
        d.lp_pb.w5c_oth2.doubles_damage = Some(W5cOth2Sources::All)
    });
    put_def(&mut g, 0, all);
    put_def(&mut g, 0, all);
    bolt(&mut g, Target::Player(1));
    assert_eq!(g.players[1].life, 40 - 12, "two doublers: four times");
    // A subtype doubler: a Goblin source only.
    let defs = g.defs.clone();
    let mut g = game_with(2, 1);
    g.defs = defs; // the made-up cards above
    let gob = with_text(&mut g, "Test Goblin Boss", |d| {
        d.lp_pb.w5c_oth2.doubles_damage = Some(W5cOth2Sources::Subtype("Goblin"))
    });
    put_def(&mut g, 0, gob);
    bolt(&mut g, Target::Player(1));
    assert_eq!(g.players[1].life, 37, "Lightning Bolt isn't a Goblin");
    // An opponent's source isn't yours.
    let defs = g.defs.clone();
    let mut g = game_with(2, 1);
    g.defs = defs; // the made-up cards above
    put_def(&mut g, 1, all);
    bolt(&mut g, Target::Player(1));
    assert_eq!(g.players[1].life, 37);
}

#[test]
fn chosen_type_and_counter_doublers() {
    let mut g = game_with(2, 1);
    let chosen = with_text(&mut g, "Test Banner", |d| {
        d.lp_pb.w5c_oth2.doubles_damage = Some(W5cOth2Sources::ChosenType)
    });
    put_def(&mut g, 0, chosen);
    let gob = put(&mut g, 0, "Goblin Guide");
    to_attacks(&mut g);
    act(&mut g, Action::Attack(gob));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, 38, "no type chosen: nothing doubles");
    let defs = g.defs.clone();
    let mut g = game_with(2, 1);
    g.defs = defs; // the made-up cards above
    let x = put_def(&mut g, 0, chosen);
    g.objects[x.0 as usize].chosen_type = Some("Goblin".to_string());
    let gob = put(&mut g, 0, "Goblin Guide");
    to_attacks(&mut g);
    act(&mut g, Action::Attack(gob));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, 36);
    // A +1/+1 counter doubler: only creatures with one.
    let defs = g.defs.clone();
    let mut g = game_with(2, 1);
    g.defs = defs; // the made-up cards above
    let c = with_text(&mut g, "Test Unrest", |d| {
        d.lp_pb.w5c_oth2.doubles_damage = Some(W5cOth2Sources::CreatureWithPlusCounter)
    });
    let doubler = put_def(&mut g, 0, c);
    g.objects[doubler.0 as usize].counters = 1;
    let b = bear(&mut g);
    let a = put_def(&mut g, 0, b);
    to_attacks(&mut g);
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, 38, "the attacker has no counter");
}

// ---- draws ----

#[test]
fn two_draw_doublers_draw_four_times() {
    let mut g = game_with(2, 2);
    let d = with_text(&mut g, "Test Spock", |d| {
        d.lp_pb.w5c_oth2.draws_two_instead = true
    });
    put_def(&mut g, 0, d);
    put_def(&mut g, 0, d);
    let lib = g.players[0].library.len();
    let c = g.add_card(0, cid("Divination"), Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.players[0].library.len(), lib - 8);
    // An opponent's doesn't double yours.
    let defs = g.defs.clone();
    let mut g = game_with(2, 2);
    g.defs = defs; // the made-up cards above
    put_def(&mut g, 1, d);
    let lib = g.players[0].library.len();
    let c = g.add_card(0, cid("Divination"), Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.players[0].library.len(), lib - 2);
}

// ---- casting turns ----

#[test]
fn the_cast_lock_counts_your_own_turns() {
    let mut g = game_with(2, 3);
    let mut d = CardDef::creature("Test Avenger", "{W}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_oth2.cant_cast_in_first_turns = 3;
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    assert_eq!(g.w5co2.turns[0], 0);
    assert!(!legal(&g, Action::Cast(c)));
    for (k, turn) in [5u32, 7, 9, 11].into_iter().enumerate() {
        turn_of(&mut g, turn, 0);
        // A fresh copy each turn (cleanup may have discarded the last).
        let c = g.add_card(0, def, Zone::Hand);
        assert_eq!(g.w5co2.turns[0], k as u32 + 1);
        assert_eq!(g.w5co2.turns[1], k as u32 + 1, "seat 1's turns count for seat 1");
        assert_eq!(
            legal(&g, Action::Cast(c)),
            k == 3,
            "turn {turn}: locked through your third turn"
        );
    }
}

// ---- targets ----

#[test]
fn creature_or_enchantment_card_targets() {
    let mut g = game_with(2, 1);
    let f = Filter {
        w5c_oth2: W5cOth2Only::CreatureOrEnchantment,
        players: false,
        creatures: false,
        planeswalkers: false,
        graveyard: Some(false),
        controller: Controller::You,
        ..Filter::ANY
    };
    let a = activator(&mut g, "Test Raiser", vec![f], vec![Effect::Bounce(0)]);
    let x = put_def(&mut g, 0, a);
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let ench = g.add_card(0, cid("Rancor"), Zone::Graveyard);
    let stone = g.add_card(0, cid("Mind Stone"), Zone::Graveyard);
    act(&mut g, Action::Activate(x, 0));
    assert!(legal(&g, Action::Target(Target::Object(bear))));
    assert!(legal(&g, Action::Target(Target::Object(ench))));
    assert!(!legal(&g, Action::Target(Target::Object(stone))));
    act(&mut g, Action::Target(Target::Object(ench)));
    settle(&mut g);
    assert_eq!(g.objects[ench.0 as usize].zone, Zone::Hand);
}

#[test]
fn creature_or_planeswalker_and_subtype_targets() {
    let mut g = game_with(2, 1);
    let f = Filter {
        w5c_oth2: W5cOth2Only::CreatureOrPlaneswalker,
        players: false,
        creatures: false,
        planeswalkers: false,
        graveyard: Some(false),
        controller: Controller::You,
        ..Filter::ANY
    };
    let a = activator(&mut g, "Test Raiser", vec![f], vec![Effect::Bounce(0)]);
    let x = put_def(&mut g, 0, a);
    let pw = g.add_card(0, cid("Garruk Wildspeaker"), Zone::Graveyard);
    let ench = g.add_card(0, cid("Rancor"), Zone::Graveyard);
    act(&mut g, Action::Activate(x, 0));
    assert!(legal(&g, Action::Target(Target::Object(pw))));
    assert!(!legal(&g, Action::Target(Target::Object(ench))));
    // "creature or Spacecraft" on the battlefield: a creature or a Spacecraft, not another artifact.
    let mut g = game_with(2, 1);
    let f = Filter {
        artifacts: true,
        w5c_oth2: W5cOth2Only::CreatureOrSubtype("Spacecraft"),
        ..Filter::CREATURE
    };
    let a = activator(&mut g, "Test Gun", vec![f], vec![Effect::Tap(0)]);
    let x = put_def(&mut g, 0, a);
    let ship = put(&mut g, 1, "Uthros Scanship");
    let stone = put(&mut g, 1, "Mind Stone");
    let elf = put(&mut g, 1, "Llanowar Elves");
    act(&mut g, Action::Activate(x, 0));
    assert!(legal(&g, Action::Target(Target::Object(ship))));
    assert!(legal(&g, Action::Target(Target::Object(elf))));
    assert!(!legal(&g, Action::Target(Target::Object(stone))));
}

// ---- delayed token removal ----

#[test]
fn sacrifice_at_your_next_end_waits_for_your_turn() {
    let mut g = game_with(2, 1);
    let lander = g
        .defs
        .iter()
        .position(|d| d.token && d.name == "Lander")
        .expect("Lander token");
    let a = activator(
        &mut g,
        "Test Lander Maker",
        vec![],
        vec![
            Effect::CreateToken {
                who: Who::You,
                def: lander,
                n: 1,
            },
            Effect::LaneW5cOth2(W5cOth2Effect::SacrificeCreatedAtYourNextEnd),
        ],
    );
    let x = put_def(&mut g, 0, a);
    let landers = |g: &Game| g.permanents(0).filter(|&c| g.def_of(c).name == "Lander").count();
    // Made on seat 1's turn: seat 0's next turn is turn 5.
    advance(&mut g, |g| {
        g.active == 1 && g.step == Step::Main1 && g.items.is_empty()
    });
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(landers(&g), 1);
    turn_of(&mut g, 5, 0);
    assert_eq!(landers(&g), 1, "seat 1's end step passed");
    advance(&mut g, |g| g.active == 1);
    assert_eq!(landers(&g), 0, "the end step of seat 0's next turn");
}

#[test]
fn destroy_at_next_end_respects_indestructible() {
    let mut g = game_with(2, 1);
    let lander = g
        .defs
        .iter()
        .position(|d| d.token && d.name == "Lander")
        .expect("Lander token");
    let a = activator(
        &mut g,
        "Test Doomed Maker",
        vec![],
        vec![
            Effect::CreateToken {
                who: Who::You,
                def: lander,
                n: 1,
            },
            Effect::GrantCreated(Keywords::INDESTRUCTIBLE),
            Effect::LaneW5cOth2(W5cOth2Effect::DoomCreatedAtNextEnd),
            Effect::CreateToken {
                who: Who::You,
                def: lander,
                n: 1,
            },
            Effect::LaneW5cOth2(W5cOth2Effect::DoomCreatedAtNextEnd),
        ],
    );
    let x = put_def(&mut g, 0, a);
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    let landers = |g: &Game| g.permanents(0).filter(|&c| g.def_of(c).name == "Lander").count();
    assert_eq!(landers(&g), 2);
    advance(&mut g, |g| g.active == 1);
    assert_eq!(landers(&g), 1, "the indestructible one survives");
}

#[test]
fn all_creature_types_end_with_the_turn() {
    let mut g = game_with(2, 1);
    let a = activator(
        &mut g,
        "Test Mirror",
        vec![],
        vec![Effect::LaneW5cOth2(W5cOth2Effect::AllCreatureTypesEot(Who::You))],
    );
    let x = put_def(&mut g, 0, a);
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert!(g.has_subtype(bear, "Sliver"));
    assert!(!g.has_subtype(bear, "Forest"), "creature types only");
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    assert!(!g.has_subtype(bear, "Sliver"));
}

#[test]
fn each_player_reveal_skips_an_empty_library() {
    let mut g = game_with(2, 1);
    let a = activator(
        &mut g,
        "Test Seer",
        vec![],
        vec![Effect::LaneW5cOth2(
            W5cOth2Effect::EachPlayerRevealsTopLosesManaValueToHand,
        )],
    );
    let x = put_def(&mut g, 0, a);
    g.players[1].library.clear();
    g.add_card(0, cid("Colossal Dreadmaw"), Zone::Library);
    let h = (g.players[0].hand.len(), g.players[1].hand.len());
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!((g.players[0].life, g.players[1].life), (34, 40));
    assert_eq!((g.players[0].hand.len(), g.players[1].hand.len()), (h.0 + 1, h.1));
}
