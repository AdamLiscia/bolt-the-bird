//! Push 5 core round 2, lane choice: each piece of bolt-core game/w5c_choice.rs on a made-up card
//! that opts in. The real cards are in tests/w5_choice.rs. Helpers copied from tests/w5_core_cond.rs.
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
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step,
    Target, W5cChoiceAct, W5cChoiceAnother, W5cChoiceCard, W5cChoiceEffect, W5cChoiceTake, W5cChoiceTo,
    W5cChoiceWho, Zone,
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

fn pass_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

fn sorcery(name: &str, cost: &str, targets: Vec<Filter>, effects: Vec<Effect>) -> CardDef {
    CardDef::spell(name, cost, false, Ability::new(targets, effects))
}

fn lane(e: W5cChoiceEffect) -> Effect {
    Effect::LaneW5cChoice(e)
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

#[test]
fn the_lane_is_off_without_its_cards() {
    let g = game_with(2, 1);
    assert!(!g.w5cch.on);
}

#[test]
fn keyword_choice_on_a_target_offers_only_its_options() {
    let mut g = game_with(2, 1);
    let e = lane(W5cChoiceEffect::GainKeywordChoice {
        who: W5cChoiceWho::Slot(0),
        options: [Keywords::FLYING, Keywords::MENACE, Keywords::NONE],
    });
    let def = made_up(
        &mut g,
        sorcery("Test Choice", "{W}", vec![Filter::CREATURE], vec![e]),
    );
    let bears = put(&mut g, 0, "Grizzly Bears");
    let card = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(card));
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            return Action::Target(Target::Object(bears));
        }
        assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
        Action::Mode(1)
    });
    assert!(g.keywords(bears).has(Keywords::MENACE));
    assert!(!g.keywords(bears).has(Keywords::FLYING));
}

fn returner(g: &mut Game) -> usize {
    let mut d = CardDef::creature("Test Returner", "{W}", 1, 1, Keywords::NONE);
    let back = lane(W5cChoiceEffect::MayAnother {
        what: W5cChoiceAnother::Permanent,
        act: W5cChoiceAct::ReturnToHand,
    });
    d.triggers.push(Trigger {
        when: When::Enters,
        ability: Ability::new(vec![], vec![back, gain(3)]),
    });
    made_up(g, d)
}

#[test]
fn may_another_returns_another_permanent_then_the_rest_happens() {
    let mut g = game_with(2, 1);
    let def = returner(&mut g);
    let land = g.permanents(0).next().unwrap();
    let card = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(card));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Pick(card)), "another");
    assert!(l.contains(&Action::No));
    act(&mut g, Action::Pick(land));
    run(&mut g, first);
    assert_eq!(zone(&g, land), Zone::Hand);
    assert_eq!(g.players[0].life, 43);
}

#[test]
fn may_another_declined_stops_the_rest() {
    let mut g = game_with(2, 1);
    let def = returner(&mut g);
    let card = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(card));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::No);
    run(&mut g, first);
    assert_eq!(g.players[0].life, 40);
}

#[test]
fn mill_then_take_up_to_two_from_among_the_milled_cards() {
    let mut g = game_with(2, 1);
    let take = W5cChoiceTake {
        card: W5cChoiceCard::Creature,
        from_milled: true,
        to: W5cChoiceTo::Hand,
        up_to: 2,
        optional: true,
    };
    let def = made_up(
        &mut g,
        sorcery(
            "Test Mill",
            "{W}",
            vec![],
            vec![lane(W5cChoiceEffect::MillThenTake { n: 4, take })],
        ),
    );
    let old = g.add_card(0, cid("Serra Angel"), Zone::Graveyard);
    let a = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let b = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let c = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let card = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(card));
    let mut asked = 0;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        asked += 1;
        assert!(!l.contains(&Action::Pick(old)), "only the milled cards");
        assert!(l.contains(&Action::No));
        l.iter().copied().find(|x| matches!(x, Action::Pick(_))).unwrap()
    });
    assert_eq!(asked, 2, "up to two");
    let in_hand = [a, b, c].iter().filter(|&&x| zone(&g, x) == Zone::Hand).count();
    assert_eq!(in_hand, 2);
}

#[test]
fn mill_then_take_mandatory_has_no_decline_and_nothing_to_take_asks_nothing() {
    let mut g = game_with(2, 1);
    let take = W5cChoiceTake {
        card: W5cChoiceCard::Artifact,
        from_milled: false,
        to: W5cChoiceTo::Hand,
        up_to: 1,
        optional: false,
    };
    let def = made_up(
        &mut g,
        sorcery(
            "Test Mill",
            "{W}",
            vec![],
            vec![lane(W5cChoiceEffect::MillThenTake { n: 2, take })],
        ),
    );
    let card = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(card));
    run(&mut g, |g: &Game| panic!("nothing to take: {:?}", g.decision));
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Graveyard);
    let card = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(card));
    run(&mut g, |g: &Game| {
        assert_eq!(g.legal_actions(), vec![Action::Pick(ring)]);
        Action::Pick(ring)
    });
    assert_eq!(zone(&g, ring), Zone::Hand);
}

#[test]
fn determinize_keeps_the_cards_being_looked_at() {
    let mut g = game_with(2, 1);
    let def = made_up(
        &mut g,
        sorcery(
            "Test Look",
            "{W}",
            vec![],
            vec![lane(W5cChoiceEffect::LookTopLandsTapped(5))],
        ),
    );
    for _ in 0..3 {
        g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    }
    g.add_card(0, cid("Forest"), Zone::Library);
    for _ in 0..3 {
        g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    }
    let card = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(card));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let before = g.legal_actions();
    for seed in 0..8 {
        let mut h = g.clone();
        h.determinize(0, seed);
        assert_eq!(h.legal_actions(), before, "seed {seed}");
    }
}

fn asked(g: &Game) -> Option<usize> {
    match g.decision {
        Some(Decision::LpPbAsk { player, .. }) => Some(player),
        _ => None,
    }
}

#[test]
fn each_player_sacrifices_asks_only_those_with_a_choice_in_turn_order_at_four_seats() {
    let mut g = game_with(4, 1);
    let e = lane(W5cChoiceEffect::EachSacrificesCreatures(1));
    let def = made_up(&mut g, sorcery("Test Edict", "{W}", vec![], vec![e]));
    let mine = put(&mut g, 0, "Grizzly Bears");
    let two: Vec<ObjId> = (0..2).map(|_| put(&mut g, 2, "Grizzly Bears")).collect();
    let card = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(card));
    let mut who = Vec::new();
    run(&mut g, |g: &Game| {
        if let Some(p) = asked(g) {
            who.push(p);
        }
        first(g)
    });
    assert_eq!(who, vec![2], "seat 0 had one creature, seats 1 and 3 none");
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    assert_eq!(
        two.iter().filter(|&&x| zone(&g, x) == Zone::Battlefield).count(),
        1
    );
}

#[test]
fn may_draw_seven_redraws_only_the_players_who_say_yes_at_four_seats() {
    let mut g = game_with(4, 1);
    let e = lane(W5cChoiceEffect::EachMayDrawSeven {
        shuffle_graveyard: false,
    });
    let def = made_up(&mut g, sorcery("Test Wheel", "{W}", vec![], vec![e]));
    let card = g.add_card(0, def, Zone::Hand);
    let before: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    let kept = g.players[1].hand.clone();
    act(&mut g, Action::Cast(card));
    let mut order = Vec::new();
    run(&mut g, |g: &Game| match asked(g) {
        Some(p) => {
            order.push(p);
            if p == 2 {
                Action::Yes
            } else {
                Action::No
            }
        }
        None => first(g),
    });
    assert_eq!(order, vec![0, 1, 2, 3]);
    assert_eq!(g.players[0].hand.len(), before[0] - 1);
    assert_eq!(g.players[1].hand, kept);
    assert_eq!(g.players[2].hand.len(), 7);
    assert_eq!(g.players[2].graveyard.len(), before[2]);
}

#[test]
fn choose_type_with_no_creature_of_it_destroys_every_creature() {
    let mut g = game_with(2, 1);
    let e = lane(W5cChoiceEffect::EachChoosesTypeDestroyOtherCreatures);
    let def = made_up(&mut g, sorcery("Test Mercy", "{W}", vec![], vec![e]));
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let card = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(card));
    run(&mut g, |g: &Game| match asked(g) {
        Some(_) => {
            let l = g.legal_actions();
            assert_eq!(l.len(), g.w5cch.types.len());
            *l.last().unwrap() // the type no creature has
        }
        None => first(g),
    });
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

#[test]
fn may_sacrifice_or_discard_declined_stops_the_rest() {
    let mut g = game_with(2, 1);
    let e = lane(W5cChoiceEffect::MaySacrificeArtifactOrDiscard);
    let def = made_up(&mut g, sorcery("Test Vision", "{W}", vec![], vec![e, gain(5)]));
    let card = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(card));
    run(&mut g, |g: &Game| {
        if asked(g).is_some() {
            assert!(g.legal_actions().contains(&Action::No));
            return Action::No;
        }
        first(g)
    });
    assert_eq!(g.players[0].life, 40);
}
