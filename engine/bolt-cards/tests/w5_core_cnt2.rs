//! Push 5 core, lane cnt2: counts, count-driven effects, a scope and a target check (bolt-core
//! game/w5c_cnt2.rs), each tested on a made-up card. The real cards are in tests/w5_cnt2.rs.
//! Helpers copied from tests/w5_core_post1.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAWhat, W3cAWho};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, Activated, CardDef, CommanderOptions, Controller, Effect, Filter, Game, Keywords,
    LpPdCheck, ManaCost, ObjId, Pending, Scope, Static, Step, Target, W5cCnt2Count, W5cCnt2Effect, Zone,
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

/// A made-up 1/1 with "{0}: [effects]" (targets `targets`), on `p`'s battlefield.
fn tester(g: &mut Game, p: usize, targets: Vec<Filter>, effects: Vec<Effect>) -> ObjId {
    let mut d = CardDef::creature("Test Counter", "{1}", 1, 1, Keywords::NONE);
    d.activated.push(Activated {
        mana: ManaCost::parse("").expect("free"),
        ability: Ability::new(targets, effects),
        ..Activated::default()
    });
    let def = made_up(g, d);
    put_def(g, p, def)
}

/// Gains life equal to the count, so the count can be read off the life total.
fn gain_count(c: W3cACount) -> Effect {
    W3cAEffect::Run(c, W3cADo::GainLife(W3cAWho::You)).effect()
}

/// Activates the tester and returns the life it gained.
fn measured(g: &mut Game, t: ObjId) -> i32 {
    let before = g.players[0].life;
    act(g, Action::Activate(t, 0));
    settle(g);
    g.players[0].life - before
}

const LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    ..Filter::ANY
};

#[test]
fn opponents_with_more_cards_in_hand_at_four_seats() {
    let mut g = game_with(4, 1);
    let t = tester(
        &mut g,
        0,
        vec![],
        vec![gain_count(W3cACount::W5cCnt2(
            W5cCnt2Count::OpponentsWithMoreCardsInHand,
        ))],
    );
    // Seat 0 drew for the turn: it has one card more than each opponent.
    assert_eq!(g.players[0].hand.len(), g.players[2].hand.len() + 1);
    assert_eq!(measured(&mut g, t), 0, "no opponent has more");
    g.add_card(2, cid("Plains"), Zone::Hand);
    assert_eq!(measured(&mut g, t), 0, "equal isn't more");
    g.add_card(2, cid("Plains"), Zone::Hand);
    assert_eq!(measured(&mut g, t), 1, "seat 2 alone");
    g.add_card(0, cid("Plains"), Zone::Hand);
    assert_eq!(measured(&mut g, t), 0, "equal again");
}

#[test]
fn greatest_commander_mana_value_owned_or_controlled() {
    let mut g = game_with(2, 1);
    let own = tester(
        &mut g,
        0,
        vec![],
        vec![gain_count(W3cACount::W5cCnt2(
            W5cCnt2Count::GreatestCommanderMv { controlled: false },
        ))],
    );
    let mv = g.def_of(g.commanders[0].unwrap()).cost.mana_value() as i32;
    assert!(mv > 0);
    assert_eq!(measured(&mut g, own), mv, "in the command zone");
    let ctl = tester(
        &mut g,
        0,
        vec![],
        vec![gain_count(W3cACount::W5cCnt2(
            W5cCnt2Count::GreatestCommanderMv { controlled: true },
        ))],
    );
    assert_eq!(measured(&mut g, ctl), 0);
    // A commander of seat 0's on the battlefield, but controlled by seat 1: owned, not controlled.
    let dm = put(&mut g, 1, "Colossal Dreadmaw");
    g.objects[dm.0 as usize].owner = 0;
    g.commanders[0] = Some(dm);
    assert_eq!(measured(&mut g, own), 6);
    assert_eq!(measured(&mut g, ctl), 0);
    let mine = put(&mut g, 0, "Grizzly Bears");
    g.commanders[0] = Some(mine);
    assert_eq!(measured(&mut g, ctl), 2);
}

#[test]
fn multicolored_permanents_you_control() {
    let mut g = game_with(2, 1);
    let t = tester(
        &mut g,
        0,
        vec![],
        vec![gain_count(W3cACount::W5cCnt2(
            W5cCnt2Count::MulticoloredPermanents,
        ))],
    );
    put(&mut g, 0, "Yargle and Multani");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Yargle and Multani");
    assert_eq!(measured(&mut g, t), 1);
}

#[test]
fn most_creatures_sharing_a_type_counts_changelings_for_every_type() {
    let mut g = game_with(2, 1);
    let t = tester(
        &mut g,
        0,
        vec![],
        vec![gain_count(W3cACount::W5cCnt2(
            W5cCnt2Count::MostCreaturesSharingAType,
        ))],
    );
    assert_eq!(measured(&mut g, t), 0, "the tester has no creature type");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 0, "Elvish Mystic");
    assert_eq!(measured(&mut g, t), 2);
    put(&mut g, 0, "Mistwalker");
    assert_eq!(measured(&mut g, t), 3);
}

#[test]
fn earthbend_by_a_count() {
    let mut g = game_with(2, 1);
    static LANDS: W3cACount = W3cACount::Permanents(W3cAWho::You, W3cAWhat::LAND);
    let yours = Filter {
        controller: Controller::You,
        ..LAND
    };
    let t = tester(
        &mut g,
        0,
        vec![yours],
        vec![Effect::LaneW5cCnt2(W5cCnt2Effect::Earthbend {
            slot: 0,
            count: &LANDS,
        })],
    );
    let forest = g.permanents(0).find(|&x| g.def_of(x).name == "Forest").unwrap();
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, pick(vec![Target::Object(forest)]));
    assert_eq!(g.objects[forest.0 as usize].counters, 5);
    assert!(g.types_of(forest).creature);
}

#[test]
fn search_investigate_and_life_by_counts() {
    let mut g = game_with(2, 1);
    static TWO: W3cACount = W3cACount::Fixed(2);
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let before = lands(&g);
    let t = tester(
        &mut g,
        0,
        vec![],
        vec![Effect::LaneW5cCnt2(W5cCnt2Effect::SearchBasicsTapped(&TWO))],
    );
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(l[0])
    });
    assert_eq!(lands(&g), before + 2);
    assert!(
        g.permanents(0)
            .filter(|&x| g.types_of(x).land && g.objects[x.0 as usize].tapped)
            .count()
            >= 2
    );
    let clue = g
        .defs
        .iter()
        .position(|d| d.token && d.name == "Clue")
        .expect("a Clue");
    let t = tester(
        &mut g,
        0,
        vec![],
        vec![Effect::LaneW5cCnt2(W5cCnt2Effect::Investigate {
            def: clue,
            count: &TWO,
        })],
    );
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(g.permanents(0).filter(|&x| g.def_of(x).name == "Clue").count(), 2);
    let t = tester(
        &mut g,
        0,
        vec![],
        vec![Effect::LaneW5cCnt2(W5cCnt2Effect::LifeBecomesHalfStarting)],
    );
    g.players[0].life = 7;
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(g.players[0].life, 20);
}

#[test]
fn reveal_until_stops_at_the_count_and_a_short_library_gives_what_it_has() {
    let mut g = game_with(2, 1);
    static ONE: W3cACount = W3cACount::Fixed(1);
    let low = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let top = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
    let t = tester(
        &mut g,
        0,
        vec![],
        vec![Effect::LaneW5cCnt2(W5cCnt2Effect::RevealUntilCreatureCards(&ONE))],
    );
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(g.objects[top.0 as usize].zone, Zone::Battlefield);
    assert_eq!(g.objects[low.0 as usize].zone, Zone::Library);
}

#[test]
fn artifact_creature_or_subtype_scope_counts_each_once() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::creature("Test Lord", "{1}", 1, 1, Keywords::NONE);
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::W5cCnt2YourArtifactCreaturesOrSubtype("Bear"),
        your_turn_only: false,
        condition: None,
        power: 1,
        toughness: 1,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    });
    let def = made_up(&mut g, d);
    put_def(&mut g, 0, def);
    let memnite = put(&mut g, 0, "Memnite");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Memnite");
    assert_eq!(g.power(memnite), 2);
    assert_eq!(g.power(bear), 3);
    assert_eq!(g.power(elf), 1);
    assert_eq!(g.power(theirs), 1);
}

#[test]
fn land_creature_or_nonbasic_check() {
    let mut g = game_with(2, 1);
    let f = Filter {
        lp_pd_check: LpPdCheck::W5cCnt2LandCreatureOrNonbasicLand,
        ..LAND
    };
    let t = tester(&mut g, 0, vec![f], vec![Effect::Destroy(0)]);
    let tower = put(&mut g, 1, "Command Tower");
    let forest = g.permanents(1).find(|&x| g.def_of(x).name == "Forest").unwrap();
    act(&mut g, Action::Activate(t, 0));
    assert!(legal(&g, Action::Target(Target::Object(tower))));
    assert!(!legal(&g, Action::Target(Target::Object(forest))));
}

#[test]
fn the_hooks_stay_off_without_a_lane_card() {
    let mut g = game_with(2, 1);
    assert!(!g.w5ccnt2.on);
    put(&mut g, 0, "Grizzly Bears");
    assert!(!g.w5ccnt2.on);
    let mut d = CardDef::creature("Test Immune", "{1}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_cnt2.immune_to_combat_damage = true;
    let def = made_up(&mut g, d);
    g.add_card(0, def, Zone::Hand);
    assert!(g.w5ccnt2.on, "noted as the card is added to the game");
}

#[test]
fn enters_with_counted_kind_counters() {
    let mut g = game_with(4, 1);
    for _ in 0..2 {
        put(&mut g, 3, "Grizzly Bears");
    }
    let mut d = CardDef::creature("Test Journal", "{0}", 1, 1, Keywords::NONE);
    d.lp_pb.w5c_cnt2.enters_kind_counters =
        Some(W3cACount::W5cCnt2(W5cCnt2Count::GreatestCreaturesAPlayerControls));
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    // Itself (a creature here, on the battlefield as it enters) and seat 3's two Bears.
    assert_eq!(g.objects[c.0 as usize].kind_counters, 2);
}
