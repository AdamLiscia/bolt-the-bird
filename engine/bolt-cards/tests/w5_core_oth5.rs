//! Push 5 core, round 2, lane oth5: protection, "this turn" graveyard returns, reveal-and-take,
//! reveal-until, searches, graveyard shuffles and type changes (bolt-core game/w5c_oth5.rs), each
//! tested on a made-up card that opts in. The real cards are in tests/w5_oth5.rs. Helpers copied
//! from tests/w5_core_cond.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Filter, StaticCondition, Trigger, When, Who};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, SearchFor,
    Step, Target, W5cOth5Card as Card, W5cOth5Effect as E, W5cOth5Ext, W5cOth5N as N, W5cOth5Pro,
    W5cOth5Rest as Rest, W5cOth5Take as Take, W5cOth5To as To, W5cOth5Until as Until, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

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

fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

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

fn sorcery(name: &str, targets: Vec<Filter>, effects: Vec<Effect>) -> CardDef {
    CardDef::spell(name, "{0}", false, Ability::new(targets, effects))
}

/// Casts a made-up {0} sorcery for player 0 and resolves it, answering with `f`.
fn cast_made_up(g: &mut Game, d: CardDef, f: impl FnMut(&Game) -> Action) -> ObjId {
    let def = made_up(g, d);
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    run(g, f);
    c
}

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

fn lane(e: E) -> Effect {
    Effect::LaneW5cOth5(e)
}

const YOURS: Filter = Filter::CREATURE.controlled_by(bolt_core::effect::Controller::You);

// ---- the gate ----

#[test]
fn the_gate_stays_off_without_the_lanes_cards() {
    let mut g = game_with(2, 1);
    assert!(!g.w5co5.on);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Kruphix's Insight"); // only an effect: on as it resolves, not before
    assert!(!g.w5co5.on);
    let mut g = game_with(2, 1);
    g.add_card(0, cid("Stonecoil Serpent"), Zone::Hand);
    assert!(g.w5co5.on, "printed protection turns the hook on");
}

// ---- protection ----

#[test]
fn printed_protection_from_creatures_stops_blocks_and_creature_damage() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Ghost", "{0}", 3, 3, Keywords::NONE);
    d.lp_pb.w5c_oth5 = W5cOth5Ext {
        pro: W5cOth5Pro::Creatures,
    };
    let def = made_up(&mut g, d);
    let ghost = put_def(&mut g, 0, def);
    let bear = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(ghost));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(_)) || g.step == Step::Main2
    });
    assert!(
        !can(
            &g,
            Action::Block {
                blocker: bear,
                attacker: ghost
            }
        ),
        "can't be blocked by creatures"
    );
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, 37);
}

#[test]
fn printed_protection_from_multicolored_only() {
    let mut g = game_with(2, 3);
    let mut d = CardDef::creature("Test Serpent", "{0}", 3, 3, Keywords::NONE);
    d.lp_pb.w5c_oth5 = W5cOth5Ext {
        pro: W5cOth5Pro::Multicolored,
    };
    let def = made_up(&mut g, d);
    let s = put_def(&mut g, 1, def);
    let helix = g.add_card(0, cid("Lightning Helix"), Zone::Hand);
    act(&mut g, Action::Cast(helix));
    assert!(!object_targets(&g).contains(&s));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    act(&mut g, Action::Cast(bolt));
    assert!(object_targets(&g).contains(&s));
    act(&mut g, Action::Target(Target::Object(s)));
    settle(&mut g);
    assert_eq!(zone(&g, s), Zone::Graveyard);
}

#[test]
fn protection_from_your_opponents_prevents_their_damage_and_ends_with_the_turn() {
    let mut g = game_with(4, 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    cast_made_up(
        &mut g,
        sorcery("Test Ward", vec![YOURS], vec![lane(E::ProOpponentsEot(0))]),
        |g| {
            if can(g, Action::Target(Target::Object(bear))) {
                Action::Target(Target::Object(bear))
            } else {
                first(g)
            }
        },
    );
    assert!(g.w5co5.pro_opponents.iter().any(|e| e.0 == bear && e.3 == 0));
    // Seat 3's spell can't target it (CR 702.16j).
    while g.pending != Pending::Priority(3) {
        act(&mut g, Action::PassPriority);
    }
    let b = g.add_card(3, cid("Lightning Bolt"), Zone::Hand);
    act(&mut g, Action::Cast(b));
    assert!(!object_targets(&g).contains(&bear));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    let turn = g.turn;
    advance(&mut g, |g| g.turn > turn);
    assert!(
        g.w5co5.pro_opponents.iter().all(|e| e.2 == turn),
        "kept only for its turn"
    );
}

// ---- graveyard this turn ----

#[test]
fn returning_cards_put_there_this_turn_by_where_from() {
    let mut g = game_with(2, 3);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Object(bear)));
    settle(&mut g);
    let shatter = sorcery("Test Shatter", vec![], vec![Effect::DestroyAllArtifacts]);
    let s = cast_made_up(&mut g, shatter, first);
    let _ = s;
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    // Creature cards from anywhere: the bear only (the Bolt is an instant).
    let back = lane(E::ReturnThisTurnToHand {
        creature: true,
        from_battlefield: false,
    });
    cast_made_up(&mut g, sorcery("Test Recall", vec![], vec![back]), first);
    assert_eq!(
        (zone(&g, bear), zone(&g, ring), zone(&g, bolt)),
        (Zone::Hand, Zone::Graveyard, Zone::Graveyard)
    );
    // Any card from the battlefield: the Sol Ring, not the Bolt.
    let back = lane(E::ReturnThisTurnToHand {
        creature: false,
        from_battlefield: true,
    });
    cast_made_up(&mut g, sorcery("Test Recall 2", vec![], vec![back]), first);
    assert_eq!((zone(&g, ring), zone(&g, bolt)), (Zone::Hand, Zone::Graveyard));
}

// ---- reveal and take ----

#[test]
fn reveal_take_up_to_stops_at_the_limit_or_on_no() {
    let mut g = game_with(2, 1);
    let cards: Vec<ObjId> = (0..4).map(|_| on_top(&mut g, 0, "Grizzly Bears")).collect();
    let fx = lane(E::RevealTake {
        n: N::Fixed(3),
        what: Card::CreatureOfType("Bear"),
        take: Take::UpTo(2),
        to: To::Hand,
        rest: Rest::Graveyard,
    });
    let mut asked = 0;
    cast_made_up(&mut g, sorcery("Test Look", vec![], vec![fx]), |g| {
        if matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
            asked += 1;
            assert!(g.legal_actions().contains(&Action::No), "up to");
            return if asked == 1 { first(g) } else { Action::No };
        }
        first(g)
    });
    assert_eq!(asked, 2);
    let z: Vec<Zone> = cards.iter().map(|&c| zone(&g, c)).collect();
    assert_eq!(z.iter().filter(|&&z| z == Zone::Hand).count(), 1);
    assert_eq!(z.iter().filter(|&&z| z == Zone::Graveyard).count(), 2);
    assert_eq!(z[0], Zone::Library, "only three revealed");
}

#[test]
fn reveal_take_one_must_take_and_x_counts() {
    let mut g = game_with(2, 1);
    let deep = on_top(&mut g, 0, "Sol Ring");
    let top = [on_top(&mut g, 0, "Plains"), on_top(&mut g, 0, "Mind Stone")];
    let fx = lane(E::RevealTake {
        n: N::X,
        what: Card::Artifact,
        take: Take::One,
        to: To::Battlefield,
        rest: Rest::BottomRandom,
    });
    let def = made_up(
        &mut g,
        CardDef::spell("Test X", "{X}", false, Ability::new(vec![], vec![fx])),
    );
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::CastX(c, 2));
    let mut legal = Vec::new();
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
            legal = g.legal_actions();
        }
        first(g)
    });
    assert_eq!(legal, vec![Action::Pick(top[1])], "exactly one, and X = 2 cards");
    assert_eq!(zone(&g, top[1]), Zone::Battlefield);
    assert_eq!(g.players[0].library[0], top[0], "the rest on the bottom");
    assert_eq!(*g.players[0].library.last().unwrap(), deep);
}

#[test]
fn reveal_top_to_hand_gains_its_mana_value_and_reveal_until_lands() {
    let mut g = game_with(2, 1);
    on_top(&mut g, 0, "Colossal Dreadmaw");
    cast_made_up(
        &mut g,
        sorcery("Test Augur", vec![], vec![lane(E::RevealTopToHandGainMv)]),
        first,
    );
    assert_eq!(g.players[0].life, 46);
    let l2 = on_top(&mut g, 0, "Forest");
    let x = on_top(&mut g, 0, "Grizzly Bears");
    let l1 = on_top(&mut g, 0, "Island");
    let fx = lane(E::RevealUntil(Until::TwoLandsSacrificeAtEnd));
    cast_made_up(&mut g, sorcery("Test Riker", vec![], vec![fx]), first);
    assert_eq!(
        (zone(&g, l1), zone(&g, l2)),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert!(g.obj(l1).sacrifice_at_end && g.obj(l2).sacrifice_at_end);
    assert_eq!(g.players[0].library[0], x);
}

#[test]
fn reveal_until_nonland_with_no_nonland_takes_the_whole_library() {
    let mut g = game_with(2, 1);
    g.players[0].library.clear();
    let lands = [on_top(&mut g, 0, "Plains"), on_top(&mut g, 0, "Island")];
    cast_made_up(
        &mut g,
        sorcery(
            "Test Hunt",
            vec![],
            vec![lane(E::RevealUntil(Until::NonlandAllToHand))],
        ),
        first,
    );
    assert_eq!([zone(&g, lands[0]), zone(&g, lands[1])], [Zone::Hand; 2]);
    assert!(g.players[0].library.is_empty());
}

// ---- searches ----

#[test]
fn card_kinds_match_their_cards() {
    let cmd = set("CMD").unwrap();
    let d = |n: &str| &cmd.defs[cid(n)];
    assert!(Card::ArtifactMv(4, 5).matches(d("Thran Dynamo")));
    assert!(!Card::ArtifactMv(4, 5).matches(d("Sol Ring")));
    assert!(Card::ArtifactCreatureEnchantmentMvAtMost(1).matches(d("Llanowar Elves")));
    assert!(Card::ArtifactCreatureEnchantmentMvAtMost(1).matches(d("Rancor")));
    assert!(!Card::ArtifactCreatureEnchantmentMvAtMost(1).matches(d("Lightning Bolt")));
    assert!(Card::AllSubtypes(&["Spider", "Hero"]).matches(d("Spider-Man, Brooklyn Visionary")));
    assert!(!Card::AllSubtypes(&["Spider", "Hero"]).matches(d("Radioactive Spider")));
    assert!(
        Card::AllSubtypes(&["Spider", "Hero"]).matches(d("Changeling Outcast")),
        "changeling"
    );
    assert!(Card::CreatureOfType("Dinosaur").matches(d("Regisaur Alpha")));
    assert!(Card::Named("Sol Ring").matches(d("Sol Ring")));
}

#[test]
fn search_zones_with_the_hand_too_takes_a_named_card_from_hand() {
    let mut g = game_with(2, 1);
    let held = g.add_card(0, cid("Sol Ring"), Zone::Hand);
    let fx = lane(E::SearchZones {
        what: Card::Named("Sol Ring"),
        to: To::Battlefield,
        hand: true,
    });
    let mut legal = Vec::new();
    cast_made_up(&mut g, sorcery("Test Gate", vec![], vec![fx]), |g| {
        match g.decision {
            Some(Decision::LpPbAsk { .. }) if g.legal_actions().contains(&Action::Yes) => Action::No,
            Some(Decision::LpPbAsk { .. }) => {
                legal = g.legal_actions();
                Action::Pick(held)
            }
            _ => first(g),
        }
    });
    assert!(legal.contains(&Action::Pick(held)), "the hand is searched too");
    assert!(
        legal.contains(&Action::No),
        "a hidden zone's card needn't be found"
    );
    assert_eq!(zone(&g, held), Zone::Battlefield);
}

// ---- graveyards into libraries ----

#[test]
fn shuffle_graveyard_each_player() {
    let mut g = game_with(3, 1);
    let cards: Vec<ObjId> = (0..3)
        .map(|p| g.add_card(p, cid("Grizzly Bears"), Zone::Graveyard))
        .collect();
    cast_made_up(
        &mut g,
        sorcery("Test Survive", vec![], vec![lane(E::ShuffleGraveyard(None))]),
        first,
    );
    for (p, &c) in cards.iter().enumerate() {
        assert!(g.players[p].library.contains(&c));
    }
}

#[test]
fn shuffle_targets_into_their_owners_libraries() {
    let mut g = game_with(2, 1);
    let mine = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let any = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        graveyard: Some(false),
        ..Filter::ANY
    };
    let fx = lane(E::ShuffleTargetsIntoLibrary);
    cast_made_up(&mut g, sorcery("Test Tidy", vec![any], vec![fx]), |g| {
        if can(g, Action::Target(Target::Object(mine))) {
            Action::Target(Target::Object(mine))
        } else {
            first(g)
        }
    });
    assert!(g.players[0].library.contains(&mine));
}

// ---- type and color changes ----

#[test]
fn artifact_creature_until_end_of_turn_and_for_good() {
    let mut g = game_with(2, 1);
    let relic = put(&mut g, 0, "Darksteel Relic");
    let any = Filter {
        players: false,
        planeswalkers: false,
        artifacts: true,
        ..Filter::ANY
    };
    let fx = lane(E::BecomeArtifactCreatureEot {
        slot: 0,
        power: 2,
        toughness: 7,
    });
    cast_made_up(&mut g, sorcery("Test Animate", vec![any], vec![fx]), first);
    assert!(g.types_of(relic).creature);
    assert_eq!((g.power(relic), g.toughness(relic)), (2, 7));
    // A made-up Vehicle that becomes an artifact creature for good keeps its printed P/T.
    let mut v = CardDef::creature("Test Vehicle", "{0}", 5, 4, Keywords::NONE);
    v.types.creature = false;
    v.types.artifact = true;
    let n = v.activated.len();
    v.activated.push(bolt_core::Activated {
        ability: Ability::new(vec![], vec![lane(E::SourceBecomesArtifactCreature)]),
        ..bolt_core::Activated::default()
    });
    let def = made_up(&mut g, v);
    let car = put_def(&mut g, 0, def);
    act(&mut g, Action::Activate(car, n));
    settle(&mut g);
    assert!(g.types_of(car).creature);
    assert_eq!((g.power(car), g.toughness(car)), (5, 4));
    let turn = g.turn;
    advance(&mut g, |g| g.turn > turn && g.step == Step::Main1);
    assert!(!g.types_of(relic).creature, "until end of turn");
    assert!(g.types_of(car).creature, "for good");
}

#[test]
fn color_change_until_end_of_turn() {
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let fx = lane(E::BecomeColorEot {
        slot: 0,
        colors: [true, false, false, false, false],
    });
    cast_made_up(
        &mut g,
        sorcery("Test Paint", vec![Filter::CREATURE], vec![fx]),
        first,
    );
    assert_eq!(g.colors_of(bear), [true, false, false, false, false]);
}
