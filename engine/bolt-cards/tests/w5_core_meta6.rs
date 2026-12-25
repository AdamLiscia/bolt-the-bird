//! Push 5 core, lane meta6: sunburst, combat damage to a player or planeswalker, N-card graveyard costs, target checks (bolt-core
//! game/w5c_meta6.rs), each tested on a made-up card that opts in. The real cards are in
//! tests/w5_meta6.rs. Helpers copied from tests/w5_core_std1.rs.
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
    Ability, Action, Activated, CardDef, CommanderOptions, Decision, Effect, Filter, Game, Keywords,
    LpPdCheck, ManaCost, ObjId, Pending, Step, Target, Trigger, W5cMeta6Effect, W5cMeta6When, When, Who,
    Zone,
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

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.objects[x.0 as usize].tapped)
        .count()
}

fn sorcery(name: &str, cost: &str, effects: Vec<Effect>) -> CardDef {
    CardDef::spell(name, cost, false, Ability::new(vec![], effects))
}

fn life(g: &Game) -> i32 {
    g.players[0].life
}

fn hand_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    g.add_card(p, def, Zone::Hand)
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn lands(g: &mut Game, p: usize, names: &[&str]) {
    for n in names {
        put(g, p, n);
    }
}

fn cast_and_resolve(g: &mut Game, a: Action) {
    act(g, a);
    run(g, first);
}

// ---- sunburst ----

#[test]
fn sunburst_creature_enters_with_a_counter_per_color_spent() {
    let mut g = game_with(2, 0);
    lands(&mut g, 0, &["Plains", "Island", "Island"]);
    let mut d = CardDef::creature("Test Sunburst Beast", "{3}", 0, 0, Keywords::NONE);
    d.lp_pb.w5c_meta6.sunburst = true;
    let def = made_up(&mut g, d);
    let c = hand_def(&mut g, 0, def);
    cast_and_resolve(&mut g, Action::Cast(c));
    assert_eq!(g.objects[c.0 as usize].zone, Zone::Battlefield);
    assert_eq!(g.objects[c.0 as usize].counters, 2, "white and blue");
    assert_eq!(g.objects[c.0 as usize].kind_counters, 0);
}

#[test]
fn sunburst_artifact_gets_its_own_kind_and_destroys_by_it() {
    let mut g = game_with(2, 0);
    lands(&mut g, 0, &["Swamp", "Forest"]);
    let mut d = CardDef::creature("Test Sunburst Rock", "{2}", 0, 0, Keywords::NONE);
    d.types.creature = false;
    d.types.artifact = true;
    d.lp_pb.w5c_meta6.sunburst = true;
    d.lp_pb.w4c_mass_fresh_kind_counters = true;
    d.activated.push(Activated {
        sacrifice_self: true,
        ability: Ability::new(
            vec![],
            vec![Effect::LaneW5cMeta6(
                W5cMeta6Effect::DestroyNonlandManaValueIsKindCounters,
            )],
        ),
        ..Activated::default()
    });
    let def = made_up(&mut g, d);
    let c = hand_def(&mut g, 0, def);
    cast_and_resolve(&mut g, Action::Cast(c));
    assert_eq!(g.objects[c.0 as usize].kind_counters, 2);
    let two = put(&mut g, 1, "Grizzly Bears");
    let one = put(&mut g, 1, "Llanowar Elves");
    let land = put(&mut g, 1, "Island");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, first);
    assert_eq!(g.objects[two.0 as usize].zone, Zone::Graveyard);
    assert_eq!(g.objects[one.0 as usize].zone, Zone::Battlefield);
    assert_eq!(g.objects[land.0 as usize].zone, Zone::Battlefield);
}

#[test]
fn sunburst_free_cast_or_put_gives_none() {
    let mut g = game_with(2, 0);
    let mut d = CardDef::creature("Test Sunburst Beast", "{3}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_meta6.sunburst = true;
    let def = made_up(&mut g, d);
    let c = put_def(&mut g, 0, def);
    assert_eq!(g.objects[c.0 as usize].counters, 0);
}

// ---- combat damage to a player or planeswalker ----

fn hitter(g: &mut Game) -> usize {
    let mut d = CardDef::creature("Test Hitter", "{1}", 1, 1, Keywords::NONE);
    d.triggers.push(Trigger {
        when: When::LaneW5cMeta6(W5cMeta6When::CombatDamageToPlayerOrPlaneswalker),
        ability: Ability::new(vec![], vec![gain(1)]),
    });
    made_up(g, d)
}

#[test]
fn combat_damage_to_a_non_adjacent_player_triggers() {
    let mut g = game_with(4, 0);
    g.multi_combat = true;
    let def = hitter(&mut g);
    let c = put_def(&mut g, 0, def);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(c, 2));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(g.players[2].life, 39);
    assert_eq!(life(&g), 41);
}

#[test]
fn combat_damage_blocked_by_a_creature_doesnt_trigger() {
    let mut g = game_with(2, 0);
    let def = hitter(&mut g);
    let c = put_def(&mut g, 0, def);
    let wall = put(&mut g, 1, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(c));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(
        &mut g,
        Action::Block {
            blocker: wall,
            attacker: c,
        },
    );
    act(&mut g, Action::FinishBlocks);
    while g.step != Step::Main2 {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(life(&g), 40);
}

// ---- "Exile N cards from your graveyard" ----

#[test]
fn exile_two_graveyard_cards_cost_asks_for_the_second() {
    let mut g = game_with(2, 0);
    let mut d = CardDef::creature("Test Delver", "{1}", 1, 1, Keywords::NONE);
    d.activated.push(Activated {
        exile_graveyard_card: true,
        ability: Ability::new(vec![], vec![gain(1)]),
        ..Activated::default()
    });
    d.lp_pb.w5c_meta6.exile_graveyard_n = 2;
    let def = made_up(&mut g, d);
    let c = put_def(&mut g, 0, def);
    let a = g.add_card(0, cid("Plains"), Zone::Graveyard);
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(c, 0, a)),
        "one card isn't two"
    );
    let b = g.add_card(0, cid("Island"), Zone::Graveyard);
    act(&mut g, Action::ActivateWith(c, 0, a));
    assert_eq!(g.legal_actions(), vec![Action::Pick(b), Action::No]);
    act(&mut g, Action::Pick(b));
    run(&mut g, first);
    assert_eq!(g.objects[a.0 as usize].zone, Zone::Exile);
    assert_eq!(g.objects[b.0 as usize].zone, Zone::Exile);
    assert_eq!(life(&g), 41);
}

// ---- target checks ----

#[test]
fn no_counters_check_sees_any_kind() {
    let mut g = game_with(2, 0);
    lands(&mut g, 0, &["Swamp"]);
    let f = Filter {
        lp_pd_check: LpPdCheck::W5cM6NoCounters,
        ..Filter::CREATURE
    };
    let d = CardDef::spell(
        "Test Snuff",
        "{B}",
        true,
        Ability::new(vec![f], vec![Effect::Destroy(0)]),
    );
    let def = made_up(&mut g, d);
    let bare = put(&mut g, 1, "Grizzly Bears");
    let shielded = put(&mut g, 1, "Llanowar Elves");
    g.objects[shielded.0 as usize].shield_counters = 1;
    let c = hand_def(&mut g, 0, def);
    act(&mut g, Action::Cast(c));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Target(Target::Object(bare))));
    assert!(!l.contains(&Action::Target(Target::Object(shielded))));
}
