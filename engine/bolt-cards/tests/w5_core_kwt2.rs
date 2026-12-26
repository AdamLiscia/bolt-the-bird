//! Push 5 core, lane kwt2: void, "attacks while saddled", becoming saddled or an artifact
//! creature, and the exhaust and saddle/crew triggers (bolt-core game/w5c_kwt2.rs), each tested on
//! a made-up card that opts in. The real cards are in tests/w5_kwt2.rs. Helpers copied from
//! tests/w5_core_cond.rs.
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
    Ability, Action, Activated, CardDef, CommanderOptions, Effect, Game, Keywords, ManaCost, ObjId, Pending,
    Step, Target, W5cKwt2Cond, W5cKwt2Effect, W5cKwt2When, Zone,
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

/// Answers targets with the first offered of `want` (else yes, else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| {
                if l.contains(&Action::Yes) {
                    Action::Yes
                } else {
                    l[0]
                }
            })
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

fn obj(x: ObjId) -> Target {
    Target::Object(x)
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn lane(e: W5cKwt2Effect) -> Effect {
    Effect::LaneW5cKwt2(e)
}

/// Casts `card` from hand, answering with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Player 0 casts Lightning Bolt at `t` and resolves it.
fn bolt(g: &mut Game, t: Target) {
    let b = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    cast_with(g, b, pick(vec![t]));
}

/// A made-up sorcery: "You gain 5 life. Void — gain 1 instead without void." (reads void)
fn void_sorcery(g: &mut Game) -> usize {
    const FIVE: &[Effect] = &[Effect::GainLife { who: Who::You, n: 5 }];
    const ONE: &[Effect] = &[Effect::GainLife { who: Who::You, n: 1 }];
    let branch = lane(W5cKwt2Effect::IfVoid {
        then: FIVE,
        otherwise: ONE,
    });
    let mut d = CardDef::spell("Test Void", "{1}", false, Ability::new(vec![], vec![branch]));
    d.lp_pb.w5c_kwt2.void = true;
    made_up(g, d)
}

/// A made-up 2/1 Mount: "Whenever this creature attacks while saddled, you gain 3 life. Saddle 1"
fn test_mount(g: &mut Game) -> usize {
    let mut d = CardDef::creature("Test Mount", "{1}", 2, 1, Keywords::NONE);
    d.subtypes = vec!["Horse".into(), "Mount".into()];
    let mut ability = Ability::new(vec![], vec![gain(3)]);
    ability.condition = Some(Condition::W5cKwt2(W5cKwt2Cond::SourceSaddled));
    d.triggers.push(Trigger {
        when: When::Attacks,
        ability,
    });
    d.activated.push(Activated {
        mana: ManaCost::parse("").unwrap(),
        saddle: 1,
        sorcery: true,
        victim_in_extra: true,
        ability: Ability::new(vec![], vec![Effect::BecomeSaddled]),
        ..Activated::default()
    });
    made_up(g, d)
}

fn life(g: &Game, p: usize) -> i32 {
    g.players[p].life
}

// ---- void ----

#[test]
fn void_counts_any_players_nonland_permanent_leaving_this_turn() {
    let mut g = game_with(4, 2);
    let v = void_sorcery(&mut g);
    let c = g.add_card(0, v, Zone::Hand);
    assert!(g.w5ckwt2.on, "a card that reads void");
    cast_with(&mut g, c, pick(vec![]));
    assert_eq!(life(&g, 0), 41, "no void yet");
    // A land leaving isn't void.
    let exile_land = CardDef::spell(
        "Test Land Exile",
        "{1}",
        false,
        Ability::new(
            vec![Filter {
                any_permanent: true,
                ..Filter::ANY
            }],
            vec![Effect::Exile(0)],
        ),
    );
    let el = made_up(&mut g, exile_land);
    let plains = g
        .battlefield
        .iter()
        .copied()
        .find(|&x| g.obj(x).controller == 2)
        .unwrap();
    assert!(g.types_of(plains).land);
    let c = g.add_card(0, el, Zone::Hand);
    cast_with(&mut g, c, pick(vec![obj(plains)]));
    assert_eq!(g.obj(plains).zone, Zone::Exile);
    assert!(!g.w5ckwt2_void(), "a land left");
    // The non-adjacent opponent's creature dying is.
    let bear = put(&mut g, 2, "Grizzly Bears");
    bolt(&mut g, obj(bear));
    assert!(g.w5ckwt2_void());
    let c = g.add_card(0, v, Zone::Hand);
    cast_with(&mut g, c, pick(vec![]));
    assert_eq!(life(&g, 0), 46, "void");
    // This turn only.
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(!g.w5ckwt2_void());
}

#[test]
fn void_counts_a_warped_spell_as_it_is_cast() {
    let mut g = game_with(2, 2);
    let v = void_sorcery(&mut g);
    g.add_card(0, v, Zone::Hand);
    let w = g.add_card(0, cid("Weftstalker Ardent"), Zone::Hand);
    assert!(legal(&g, Action::CastAlternative(w)), "its warp");
    act(&mut g, Action::CastAlternative(w));
    assert!(g.w5ckwt2_void(), "warped as it's cast, before it resolves");
    // Cast normally: not warped.
    let mut g = game_with(2, 2);
    let v = void_sorcery(&mut g);
    g.add_card(0, v, Zone::Hand);
    let w = g.add_card(0, cid("Weftstalker Ardent"), Zone::Hand);
    cast_with(&mut g, w, first);
    assert!(!g.w5ckwt2_void());
}

#[test]
fn void_is_not_kept_without_a_card_that_reads_it() {
    let mut g = game_with(2, 2);
    let bear = put(&mut g, 1, "Grizzly Bears");
    bolt(&mut g, obj(bear));
    assert!(!g.w5ckwt2.on);
    assert_eq!(g.w5ckwt2.void_turn, 0);
}

#[test]
fn void_intervening_if_end_step_trigger() {
    fn watcher() -> CardDef {
        let mut d = CardDef::creature("Test Void Watcher", "{1}", 1, 1, Keywords::NONE);
        let mut ability = Ability::new(vec![], vec![gain(2)]);
        ability.condition = Some(Condition::W5cKwt2(W5cKwt2Cond::Void));
        d.triggers.push(Trigger {
            when: When::EndStep { your_turn_only: true },
            ability,
        });
        d
    }
    let mut g = game_with(2, 2);
    let w = made_up(&mut g, watcher());
    put_def(&mut g, 0, w);
    assert!(g.w5ckwt2.on);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(life(&g, 0), 40, "no void");
    let mut g = game_with(2, 2);
    let w = made_up(&mut g, watcher());
    put_def(&mut g, 0, w);
    let bear = put(&mut g, 0, "Grizzly Bears");
    bolt(&mut g, obj(bear)); // your own permanent counts too
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(life(&g, 0), 42);
}

// ---- attacks while saddled ----

#[test]
fn attacks_while_saddled_triggers_only_saddled_and_resolves_after_it_leaves() {
    let mut g = game_with(2, 2);
    let m = test_mount(&mut g);
    let mount = put_def(&mut g, 0, m);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(mount));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g, 0), 40, "not saddled");

    let mut g = game_with(2, 2);
    let m = test_mount(&mut g);
    let mount = put_def(&mut g, 0, m);
    let rider = put(&mut g, 0, "Memnite");
    act(&mut g, Action::ActivateWith(mount, 0, rider));
    run(&mut g, first);
    assert!(g.w5ckwt2_saddled(mount));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(mount));
    act(&mut g, Action::FinishAttacks);
    // The trigger is on the stack: kill the Mount in response.
    while g.pending != Pending::Priority(0) || g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    let b = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(obj(mount)));
    run(&mut g, first);
    assert_eq!(g.obj(mount).zone, Zone::Graveyard);
    assert_eq!(life(&g, 0), 43, "not an intervening if: it resolves anyway");
}

#[test]
fn becomes_saddled_and_becomes_an_artifact_creature_until_end_of_turn() {
    let mut g = game_with(2, 2);
    let m = test_mount(&mut g);
    let effects = vec![
        lane(W5cKwt2Effect::Saddle {
            slot: 0,
            if_mount: true,
        }),
        lane(W5cKwt2Effect::ArtifactCreature {
            slot: 0,
            if_vehicle: true,
        }),
    ];
    let any = Filter {
        any_permanent: true,
        ..Filter::ANY
    };
    let s = made_up(
        &mut g,
        CardDef::spell("Test Saddler", "{1}", false, Ability::new(vec![any], effects)),
    );
    let mount = put_def(&mut g, 0, m);
    let copter = put(&mut g, 0, "Smuggler's Copter");
    assert!(g.w5ckwt2.on, "the Mount's trigger");
    let c = g.add_card(0, s, Zone::Hand);
    cast_with(&mut g, c, pick(vec![obj(mount)]));
    assert!(g.w5ckwt2_saddled(mount), "saddled with no rider");
    assert_eq!(
        (g.power(mount), g.toughness(mount)),
        (2, 1),
        "a Mount isn't a Vehicle"
    );
    let c = g.add_card(0, s, Zone::Hand);
    cast_with(&mut g, c, pick(vec![obj(copter)]));
    assert!(g.types_of(copter).creature && g.types_of(copter).artifact);
    assert_eq!((g.power(copter), g.toughness(copter)), (3, 3));
    assert!(!g.w5ckwt2_saddled(copter), "a Vehicle isn't a Mount");
    assert!(g.crewed.is_empty(), "not crewed");
    // It attacks while saddled.
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(mount));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g, 0), 43);
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(
        !g.w5ckwt2_saddled(mount) && !g.types_of(copter).creature,
        "until end of turn"
    );
}

// ---- triggers ----

#[test]
fn you_activate_an_exhaust_ability_triggers_its_controllers_permanents_only() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::creature("Test Exhaust Watcher", "{1}", 1, 1, Keywords::NONE);
    d.triggers.push(Trigger {
        when: When::LaneW5cKwt2(W5cKwt2When::YouActivateExhaust),
        ability: Ability::new(vec![], vec![gain(1)]),
    });
    let w = made_up(&mut g, d);
    put_def(&mut g, 0, w);
    put_def(&mut g, 1, w);
    assert!(g.w5ckwt2.on);
    let p = put(&mut g, 0, "Pacesetter Paragon");
    let n = g.def_of(p).activated.iter().position(|a| a.exhaust).unwrap();
    act(&mut g, Action::Activate(p, n));
    // The trigger goes on the stack above the exhaust ability.
    run(&mut g, first);
    assert_eq!((life(&g, 0), life(&g, 1)), (41, 40));
    assert_eq!(g.obj(p).counters, 1);
}

#[test]
fn saddles_or_crews_triggers_in_your_main_phase_only() {
    fn test_pilot() -> CardDef {
        let mut d = CardDef::creature("Test Pilot", "{1}", 2, 2, Keywords::NONE);
        let it = Filter {
            triggering: true,
            any_permanent: true,
            ..Filter::CREATURE
        };
        d.triggers.push(Trigger {
            when: When::LaneW5cKwt2(W5cKwt2When::SaddlesOrCrewsInYourMain),
            ability: Ability::new(
                vec![it],
                vec![Effect::Grant {
                    slot: 0,
                    keywords: Keywords::HASTE,
                }],
            ),
        });
        d
    }
    let mut g = game_with(2, 2);
    let pilot = made_up(&mut g, test_pilot());
    let a = put_def(&mut g, 0, pilot);
    let copter = put(&mut g, 0, "Smuggler's Copter");
    act(&mut g, Action::ActivateWith(copter, 0, a));
    run(&mut g, first);
    assert!(
        g.keywords(copter).has(Keywords::HASTE),
        "crewed in the main phase"
    );
    // A Mount it saddles.
    let m = test_mount(&mut g);
    let mount = put_def(&mut g, 0, m);
    let b = put_def(&mut g, 0, pilot);
    act(&mut g, Action::ActivateWith(mount, 0, b));
    run(&mut g, first);
    assert!(
        g.keywords(mount).has(Keywords::HASTE),
        "saddled in the main phase"
    );
    // Crewed at the beginning of combat: no trigger.
    let mut g = game_with(2, 2);
    let pilot = made_up(&mut g, test_pilot());
    let a = put_def(&mut g, 0, pilot);
    let copter = put(&mut g, 0, "Smuggler's Copter");
    advance(&mut g, |g| {
        g.step == Step::BeginCombat && g.pending == Pending::Priority(0)
    });
    act(&mut g, Action::ActivateWith(copter, 0, a));
    assert!(
        g.triggered.is_empty() && g.items.len() == 1,
        "only the crew ability"
    );
    run(&mut g, first);
    assert!(g.types_of(copter).creature);
    assert!(!g.keywords(copter).has(Keywords::HASTE));
}

#[test]
fn search_finds_a_nonland_permanent_card_with_mana_value_n_or_less() {
    let mut g = game_with(2, 2);
    let what = bolt_core::effect::SearchFor::W5cKwt2NonlandPermanentMvAtMost(3);
    let search = Effect::Search {
        what,
        to: bolt_core::effect::SearchTo::Hand,
        n: 1,
        kicked_n: None,
    };
    let s = made_up(
        &mut g,
        CardDef::spell("Test Search", "{1}", false, Ability::new(vec![], vec![search])),
    );
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
    let angel = g.add_card(0, cid("Serra Angel"), Zone::Library); // mana value 5
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Library); // not a permanent
    let c = g.add_card(0, s, Zone::Hand);
    act(&mut g, Action::Cast(c));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        for a in &l {
            if let Action::Pick(x) = a {
                offered.push(*x);
            }
        }
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(l[0])
    });
    assert!(offered.contains(&ring));
    assert!(!offered.contains(&angel) && !offered.contains(&bolt));
    assert!(offered.iter().all(|&x| !g.types_of(x).land), "no Plains");
    assert_eq!(g.obj(ring).zone, Zone::Hand);
}
