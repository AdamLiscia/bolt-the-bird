//! Push 4, lane p4: the top cards of a library (game/w4c_p4.rs). The cards' own tests are in
//! bolt-cards' tests/w4_c_p4.rs.

use std::sync::Arc;

use bolt_core::{
    Ability, Action, CardDef, Color, Decision, Effect, Game, Keywords, ObjId, Pending, Pick, Step, Trigger,
    W4cP4Ask, W4cP4Count, W4cP4Effect, W4cP4From, W4cP4How, W4cP4HowMany, W4cP4If, W4cP4Look, W4cP4Match,
    W4cP4Rest, W4cP4Take, W4cP4To, W4cP4Who, When, Who, Zone,
};

const FOREST: usize = 0;
const BEAR: usize = 1; // 2/2
const WATCHER: usize = 2; // 1/1, whenever another creature you control enters: gain 1 life
const MUST_TWO: usize = 3; // look at three, exactly two to hand, the rest to the graveyard
const ALL_BEARS: usize = 4; // reveal four, all creatures onto the battlefield, the rest stay
const UNTIL: usize = 5; // reveal until two lands, any number of them to hand, then gain 5 life if none
const X_LAND: usize = 6; // {X}: X can't be more than the players
const X_FREE: usize = 7; // {X}: gains 0 life
const PINGER: usize = 8; // 0/1

const ANY_TWO: &[W4cP4Take] = &[W4cP4Take::new(
    W4cP4HowMany::Exactly(2),
    W4cP4Match::Any,
    W4cP4To::Hand,
)];
const LOOK_MUST_TWO: W4cP4Look = W4cP4Look {
    who: W4cP4Who::You,
    from: W4cP4From::Top(W4cP4Count::Fixed(3)),
    how: W4cP4How::Look,
    takes: ANY_TWO,
    rest: W4cP4Rest::Graveyard,
};
const CREATURES: &[W4cP4Take] = &[W4cP4Take::new(
    W4cP4HowMany::All,
    W4cP4Match::Creature,
    W4cP4To::Battlefield,
)];
const LOOK_ALL_BEARS: W4cP4Look = W4cP4Look {
    who: W4cP4Who::You,
    from: W4cP4From::Top(W4cP4Count::Fixed(4)),
    how: W4cP4How::Reveal,
    takes: CREATURES,
    rest: W4cP4Rest::Stay,
};
const LANDS: &[W4cP4Take] = &[W4cP4Take::new(
    W4cP4HowMany::AnyNumber,
    W4cP4Match::Land,
    W4cP4To::Hand,
)];
const LOOK_UNTIL: W4cP4Look = W4cP4Look {
    who: W4cP4Who::You,
    from: W4cP4From::Until(W4cP4Match::Land, W4cP4Count::Fixed(2)),
    how: W4cP4How::Reveal,
    takes: LANDS,
    rest: W4cP4Rest::BottomAnyOrder,
};

fn sorcery(name: &str, cost: &str, effects: Vec<Effect>) -> CardDef {
    CardDef::spell(name, cost, false, Ability::new(vec![], effects))
}

fn defs() -> Arc<Vec<CardDef>> {
    let look = |l: &'static W4cP4Look| Effect::LaneW4cP4(W4cP4Effect::Look(l));
    let mut watcher = CardDef::creature("Watcher", "{G}", 1, 1, Keywords::NONE);
    watcher.triggers.push(Trigger {
        when: When::AnotherCreatureYouControlEnters,
        ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]),
    });
    let gain = |n| Effect::GainLife { who: Who::You, n };
    let mut capped = sorcery("Capped", "{X}{G}", vec![gain(0)]);
    capped.mana_ext.w4c_p4.x_at_most_players = true;
    Arc::new(vec![
        CardDef::basic_land("Forest", Color::Green),
        CardDef::creature("Bear", "{1}{G}", 2, 2, Keywords::NONE),
        watcher,
        sorcery("Must Two", "{G}", vec![look(&LOOK_MUST_TWO)]),
        sorcery("All Bears", "{G}", vec![look(&LOOK_ALL_BEARS)]),
        sorcery(
            "Until",
            "{G}",
            vec![
                look(&LOOK_UNTIL),
                Effect::LaneW4cP4(W4cP4Effect::OnlyIf(W4cP4If::TookNone)),
                gain(5),
            ],
        ),
        capped,
        sorcery("Free X", "{X}{G}", vec![gain(0)]),
        CardDef::creature("Pinger", "{G}", 0, 1, Keywords::NONE),
    ])
}

/// Player 0's first main phase of turn 3 with ten Forests; empty hands; Forests in the libraries.
fn game() -> Game {
    let mut g = Game::empty(defs(), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..10 {
            g.add_card(p, FOREST, Zone::Library);
            g.add_card(p, FOREST, Zone::Battlefield);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn act(g: &mut Game, a: Action) {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
}

/// Cards on top of player 0's library, the first on top.
fn top(g: &mut Game, cards: &[usize]) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = cards
        .iter()
        .rev()
        .map(|&d| g.add_card(0, d, Zone::Library))
        .collect();
    v.reverse();
    v
}

/// Casts `def` and passes until something is asked or the stack is empty.
fn cast(g: &mut Game, def: usize) {
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    settle(g);
}

fn settle(g: &mut Game) {
    let done =
        |g: &Game| matches!(g.pending, Pending::Decide(_)) || (g.items.is_empty() && g.triggered.is_empty());
    while !done(g) {
        act(g, Action::PassPriority);
    }
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

#[test]
fn a_mandatory_pick_offers_no_way_out_and_nothing_moves_until_its_complete() {
    let mut g = game();
    let t = top(&mut g, &[BEAR, FOREST, WATCHER]);
    cast(&mut g, MUST_TWO);
    assert!(matches!(
        g.decision,
        Some(Decision::LookPick {
            pick: Pick::W4cP4(W4cP4Ask::ToHand),
            ..
        })
    ));
    assert_eq!(
        g.legal_actions(),
        t.iter().map(|&c| Action::Pick(c)).collect::<Vec<_>>()
    );
    act(&mut g, Action::Pick(t[1]));
    assert_eq!(zone(&g, t[1]), Zone::Library);
    assert_eq!(g.legal_actions(), [Action::Pick(t[0]), Action::Pick(t[2])]);
    act(&mut g, Action::Pick(t[2]));
    assert!(zone(&g, t[1]) == Zone::Hand && zone(&g, t[2]) == Zone::Hand);
    assert_eq!(zone(&g, t[0]), Zone::Graveyard);
}

#[test]
fn a_short_library_gives_what_it_has() {
    // CR 609.3: as much as possible. Two cards for "exactly two": nothing to choose.
    let mut g = game();
    g.players[0].library.clear();
    let t = top(&mut g, &[BEAR, FOREST]);
    cast(&mut g, MUST_TWO);
    assert!(g.decision.is_none());
    assert!(t.iter().all(|&c| zone(&g, c) == Zone::Hand));
    // None at all: nothing happens.
    cast(&mut g, MUST_TWO);
    cast(&mut g, ALL_BEARS);
    cast(&mut g, UNTIL);
    assert!(g.decision.is_none() && g.result.is_none());
}

#[test]
fn cards_entering_together_all_see_each_other() {
    // CR 603.6a: two Watchers and a Bear: each Watcher sees the other two, wherever they were.
    for order in [
        [WATCHER, BEAR, WATCHER],
        [BEAR, WATCHER, WATCHER],
        [WATCHER, WATCHER, BEAR],
    ] {
        let mut g = game();
        let old = g.add_card(0, WATCHER, Zone::Battlefield);
        let t = top(&mut g, &order);
        let life = g.players[0].life;
        cast(&mut g, ALL_BEARS);
        settle(&mut g);
        assert!(t.iter().all(|&c| zone(&g, c) == Zone::Battlefield), "{order:?}");
        assert_eq!(zone(&g, old), Zone::Battlefield);
        // Three for the one that was there, two for each of the new ones.
        assert_eq!(g.players[0].life, life + 7, "{order:?}");
    }
}

#[test]
fn until_with_a_choice_then_what_happened() {
    for take in [false, true] {
        let mut g = game();
        let t = top(&mut g, &[BEAR, FOREST, WATCHER, FOREST, PINGER]);
        let life = g.players[0].life;
        cast(&mut g, UNTIL);
        assert_eq!(
            g.legal_actions(),
            [Action::Pick(t[1]), Action::Pick(t[3]), Action::No],
            "the lands"
        );
        act(&mut g, if take { Action::Pick(t[3]) } else { Action::No });
        if take {
            act(&mut g, Action::No);
        }
        // The rest: in the order the player chooses.
        while matches!(g.decision, Some(Decision::BottomOrder { .. })) {
            let a = g.legal_actions()[0];
            act(&mut g, a);
        }
        settle(&mut g);
        assert_eq!(zone(&g, t[3]) == Zone::Hand, take);
        assert_eq!(g.players[0].life, life + if take { 0 } else { 5 });
        assert_eq!(g.players[0].library.last(), Some(&t[4]), "not revealed");
    }
}

#[test]
fn the_x_cap_is_only_for_the_card_that_has_it() {
    let xs = |g: &Game, c: ObjId| {
        g.legal_actions()
            .iter()
            .filter(|a| matches!(**a, Action::CastX(d, _) if d == c))
            .count()
    };
    let mut g = game();
    let free = g.add_card(0, X_FREE, Zone::Hand);
    assert!(!g.w4p4.on);
    let before = g.legal_actions();
    assert_eq!(xs(&g, free), 10); // 0 through 9
    let capped = g.add_card(0, X_LAND, Zone::Hand);
    assert!(g.w4p4.on);
    assert_eq!(xs(&g, capped), 3); // 0, 1, 2
    let others: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|a| !matches!(*a, Action::CastX(c, _) if c == capped))
        .collect();
    assert_eq!(others, before);
}
