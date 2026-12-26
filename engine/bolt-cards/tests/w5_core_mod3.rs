//! Push 5 core, lane mod3: Damping Sphere's mana and tax, the pitch color, "until your next turn"
//! at more than two seats, the snow-or-{C} land check and ward until end of turn (bolt-core
//! game/w5c_mod3.rs), each tested on a made-up card that opts in. The real cards are in
//! tests/w5_mod3.rs. Helpers copied from tests/w5_core_cond.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Condition, Filter, Trigger, When, Who};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Effect, Game, Keywords, ManaSource, ObjId, Pending, Step,
    Target, W5cMod3Check, W5cMod3Effect, W5cMod3Ext, Zone,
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

fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

fn sorcery(name: &str, cost: &str, targets: Vec<Filter>, effects: Vec<Effect>) -> CardDef {
    CardDef::spell(name, cost, false, Ability::new(targets, effects))
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn hand_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    g.add_card(p, def, Zone::Hand)
}

fn colorless() -> ManaSource {
    ManaSource {
        colorless: true,
        ..ManaSource::default()
    }
}

/// A made-up land: "{T}: Add {C}{C}."
fn two_land() -> CardDef {
    let mut d = CardDef::spell("Test Two Land", "", false, Ability::new(vec![], vec![]));
    d.spell = None;
    d.types = bolt_core::Types::parse("Land");
    d.mana = Some(colorless());
    d.mana_amount = 2;
    d
}

/// A made-up artifact with Damping Sphere's text.
fn sphere() -> CardDef {
    let mut d = CardDef::spell("Test Sphere", "{2}", false, Ability::new(vec![], vec![]));
    d.spell = None;
    d.types = bolt_core::Types::parse("Artifact");
    d.lp_pb.w5c_mod3 = W5cMod3Ext {
        damping_sphere: true,
        ..W5cMod3Ext::default()
    };
    d
}

// ---- the gate ----

/// No card here has a `W5cMod3Ext` piece, so the lane's hooks stay off; one that does turns them on,
/// and so does a resolved turn-wide rule.
#[test]
fn the_gate_stays_off_without_the_lanes_cards() {
    let mut g = game_with(2, 1);
    assert!(!g.w5cmod3.on);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Hurkyl's Recall"); // an effect only: no rule left behind
    assert!(!g.w5cmod3.on);
    let mut g = game_with(2, 1);
    g.add_card(0, cid("Damping Sphere"), Zone::Hand);
    assert!(g.w5cmod3.on);
    let mut g = game_with(2, 1);
    let rule = made_up(
        &mut g,
        sorcery(
            "Test Rule",
            "",
            vec![],
            vec![Effect::LaneW5cMod3(W5cMod3Effect::PlayersCantGainLifeThisTurn)],
        ),
    );
    let c = hand_def(&mut g, 0, rule);
    assert!(!g.w5cmod3.on);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert!(g.w5cmod3.on);
}

// ---- Damping Sphere ----

#[test]
fn a_damped_land_makes_one_colorless_and_the_tax_counts_other_spells() {
    let mut g = game_with(2, 0);
    let land = made_up(&mut g, two_land());
    let sph = made_up(&mut g, sphere());
    put_def(&mut g, 0, land);
    let two = made_up(&mut g, sorcery("Test Two", "{2}", vec![], vec![gain(1)]));
    let c = hand_def(&mut g, 0, two);
    assert!(can(&g, Action::Cast(c)));
    put_def(&mut g, 1, sph);
    assert!(g.w5cmod3.on);
    assert!(!can(&g, Action::Cast(c)), "one {{C}} now");
    // The tax: a {0} spell after one other costs {1}; two spheres, {2}.
    let free = made_up(&mut g, sorcery("Test Free", "", vec![], vec![gain(1)]));
    let a = hand_def(&mut g, 0, free);
    act(&mut g, Action::Cast(a));
    run(&mut g, first);
    let b = hand_def(&mut g, 0, free);
    assert!(can(&g, Action::Cast(b)), "{{1}}: the damped land pays it");
    put_def(&mut g, 1, sph);
    assert!(!can(&g, Action::Cast(b)), "{{2}} with two spheres");
}

// ---- pitch color ----

#[test]
fn the_pitch_color_replaces_blue_only_for_its_card() {
    let mut g = game_with(2, 0);
    let mut d = sorcery("Test Pitch", "{5}", vec![], vec![gain(3)]);
    d.gr_pc.pitch_blue = 2;
    d.lp_pb.w5c_mod3.pitch_color = Some(3); // red
    let pitch = made_up(&mut g, d);
    g.add_card(1, cid("Commandeer"), Zone::Library); // the pitch-cost hooks' own gate, as in a real pool
    let c = hand_def(&mut g, 0, pitch);
    let (r1, r2) = (hand(&mut g, 0, "Shock"), hand(&mut g, 0, "Lightning Bolt"));
    let blue = hand(&mut g, 0, "Opt");
    assert!(can(&g, Action::CastWith(c, r1)) && can(&g, Action::CastWith(c, r2)));
    assert!(!can(&g, Action::CastWith(c, blue)));
    act(&mut g, Action::CastWith(c, r1));
    let offered: Vec<Action> = g.legal_actions();
    assert!(
        offered.contains(&Action::Pick(r2)),
        "the second red card: {offered:?}"
    );
    act(&mut g, Action::Pick(r2));
    run(&mut g, first);
    assert_eq!(g.players[0].life, 43);
    assert_eq!(
        (g.objects[r1.0 as usize].zone, g.objects[r2.0 as usize].zone),
        (Zone::Exile, Zone::Exile)
    );
    // A pitch card with no pitch color still pitches blue cards only (the lane is on).
    let mut g = game_with(2, 0);
    let mut d = sorcery("Test Blue Pitch", "{5}", vec![], vec![gain(3)]);
    d.gr_pc.pitch_blue = 2;
    let pitch = made_up(&mut g, d);
    g.add_card(1, cid("Commandeer"), Zone::Library);
    g.add_card(0, cid("Damping Sphere"), Zone::Hand);
    assert!(g.w5cmod3.on);
    let c = hand_def(&mut g, 0, pitch);
    let (b1, red) = (hand(&mut g, 0, "Opt"), hand(&mut g, 0, "Shock"));
    hand(&mut g, 0, "Brainstorm");
    assert!(can(&g, Action::CastWith(c, b1)));
    assert!(!can(&g, Action::CastWith(c, red)));
}

// ---- until your next turn ----

#[test]
fn until_your_next_turn_lasts_to_the_controllers_turn_at_three_seats() {
    let mut g = game_with(3, 1);
    let shrink = Effect::LaneW5cMod3(W5cMod3Effect::PumpUntilYourNextTurn {
        slot: 0,
        power: -1,
        toughness: 0,
    });
    let d = made_up(
        &mut g,
        sorcery("Test Shrink", "", vec![Filter::CREATURE], vec![shrink]),
    );
    let bear = put(&mut g, 2, "Grizzly Bears");
    let c = hand_def(&mut g, 0, d);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Target(Target::Object(bear))) {
            Action::Target(Target::Object(bear))
        } else {
            first(g)
        }
    });
    assert_eq!(g.power(bear), 1);
    let mut guard = 0;
    while g.turn < 5 {
        guard += 1;
        assert!(guard < 2000);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(g.power(bear), 1, "seat 2's turn (turn 5) isn't seat 0's");
    while g.turn < 6 {
        guard += 1;
        assert!(guard < 4000);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(g.active, 0);
    assert_eq!(g.power(bear), 2, "over at seat 0's next turn");
}

// ---- target check ----

#[test]
fn the_snow_or_colorless_check_reads_what_a_land_could_produce() {
    let mut g = game_with(2, 1);
    let f = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        lands: true,
        w5c_mod3: W5cMod3Check::SnowOrColorlessLand,
        ..Filter::ANY
    };
    let d = made_up(
        &mut g,
        sorcery("Test Raze", "", vec![f], vec![Effect::Destroy(0)]),
    );
    let tomb = put(&mut g, 1, "Ancient Tomb");
    let tower = put(&mut g, 1, "Urza's Tower");
    let snow = put(&mut g, 1, "Snow-Covered Forest");
    let island = g.permanents(1).find(|&x| g.def_of(x).name == "Island").unwrap();
    let c = hand_def(&mut g, 0, d);
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&tomb) && offered.contains(&tower) && offered.contains(&snow));
    assert!(!offered.contains(&island));
    assert!(!g.w5cmod3.on, "a filter needs no gate");
}

// ---- effects ----

#[test]
fn ward_until_end_of_turn_is_granted_by_the_effect_only() {
    for activate in [true, false] {
        let mut g = game_with(2, 3);
        let mut d = CardDef::creature("Test Warded", "", 2, 2, Keywords::NONE);
        d.activated.push(bolt_core::Activated {
            ability: Ability::new(vec![], vec![Effect::LaneW5cMod3(W5cMod3Effect::WardUntilEot(2))]),
            ..Default::default()
        });
        let warded = made_up(&mut g, d);
        let w = put_def(&mut g, 0, warded);
        if activate {
            act(&mut g, Action::Activate(w, 0));
            run(&mut g, first);
        }
        act(&mut g, Action::PassPriority);
        assert_eq!(g.pending, Pending::Priority(1));
        let shock = hand(&mut g, 1, "Shock");
        act(&mut g, Action::Cast(shock));
        act(&mut g, Action::Target(Target::Object(w)));
        let ward = g
            .triggered
            .iter()
            .chain(g.items.iter())
            .any(|i| matches!(i.kind, bolt_core::StackKind::Ward { .. }));
        assert_eq!(ward, activate);
    }
}
