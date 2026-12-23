//! Cards push 4, core lane oneoff: the pieces on their own (src/game/w4c_oneoff.rs). The cards are
//! tested in bolt-cards/tests/w4_c_oneoff.rs.

use std::sync::Arc;

use bolt_core::{
    Ability, Action, Activated, CardDef, Color, CommanderOptions, Condition, Decision, Effect, Game,
    Keywords, ManaCost, ObjId, Pending, Step, Trigger, W4cOneoffActivated, W4cOneoffCond, W4cOneoffEffect,
    W4cOneoffWhen, When, Who, Zone,
};

const MOUNTAIN: usize = 0;
const BEAR: usize = 1; // 2/2 {1}{R}
const WARDEN: usize = 2; // another creature entering: gain 1 life
const PROCTOR: usize = 3; // Strict Proctor
const CURSE: usize = 4; // enchanted player draws: loses 2, you gain 2
const PUMPER: usize = 5; // {R}: +1/+0, at most twice each turn
const FREE: usize = 6; // {R}: +1/+0, no limit
const INSIGHT: usize = 7; // sorcery: each player draws a card
const CHIEF: usize = 8; // everyone's commander, which nobody can cast
const NAMESAKES: usize = 9; // another creature entering, with two creatures named Bear: gain 5 life

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn trigger(d: &mut CardDef, when: When, effect: Effect) {
    d.triggers.push(Trigger {
        when,
        ability: Ability::new(vec![], vec![effect]),
    });
}

fn defs() -> Vec<CardDef> {
    let k = Keywords::NONE;
    let oo = Effect::LaneW4cOneoff;
    let mut warden = CardDef::creature("Warden", "{R}", 1, 1, k);
    trigger(&mut warden, When::AnotherCreatureYouControlEnters, gain(1));
    let mut proctor = CardDef::creature("Proctor", "{1}{R}", 1, 3, k);
    trigger(
        &mut proctor,
        When::W4cOneoff(W4cOneoffWhen::EnteringCausesTrigger),
        oo(W4cOneoffEffect::CounterTriggerUnlessPaysTwo),
    );
    let mut curse = CardDef::creature("Curse", "{R}", 1, 1, k);
    trigger(
        &mut curse,
        When::W4cOneoff(W4cOneoffWhen::EnchantedPlayerDraws),
        oo(W4cOneoffEffect::AboutLosesYouGain(2)),
    );
    let pump = |name: &str, max_per_turn: u8| {
        let mut d = CardDef::creature(name, "{R}", 1, 1, k);
        d.activated.push(Activated {
            mana: ManaCost::parse("{R}").expect("cost"),
            ability: Ability::new(
                vec![],
                vec![Effect::PumpSelf {
                    power: 1,
                    toughness: 0,
                }],
            ),
            w4c_oneoff: W4cOneoffActivated { max_per_turn },
            ..Activated::default()
        });
        d
    };
    let everyone = vec![
        Effect::Draw { who: Who::You, n: 1 },
        Effect::Draw {
            who: Who::EachOpponent,
            n: 1,
        },
    ];
    let mut chief = CardDef::creature("Chief", "{W}{W}", 2, 2, k);
    chief.types.legendary = true;
    let mut namesakes = CardDef::creature("Namesakes", "{R}", 1, 1, k);
    trigger(&mut namesakes, When::AnotherCreatureYouControlEnters, gain(5));
    namesakes.triggers[0].ability.condition = Some(Condition::W4cOneoffIf(
        W4cOneoffCond::CreaturesNamedAtLeast("Bear", 2),
    ));
    vec![
        CardDef::basic_land("Mountain", Color::Red),
        CardDef::creature("Bear", "{1}{R}", 2, 2, k),
        warden,
        proctor,
        curse,
        pump("Pumper", 2),
        pump("Free", 0),
        CardDef::spell("Insight", "{R}", false, Ability::new(vec![], everyone)),
        chief,
        namesakes,
    ]
}

fn act(g: &mut Game, a: Action) {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
}

fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// An `n`-seat game at player 0's main phase, turn 3, twelve Mountains each.
fn game(n: usize) -> Game {
    let library = vec![MOUNTAIN; 60];
    let decks: Vec<&[usize]> = (0..n).map(|_| library.as_slice()).collect();
    let chiefs: Vec<&[usize]> = (0..n).map(|_| &[CHIEF][..]).collect();
    let options = CommanderOptions {
        starting_life: 40,
        ..CommanderOptions::default()
    };
    let mut g = Game::new_commander_seats(Arc::new(defs()), &decks, &chiefs, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = n > 2;
    for p in 0..n {
        for _ in 0..12 {
            put(&mut g, p, MOUNTAIN);
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

/// Casts `def` for player 0 and resolves everything, answering each question with `answer`; how
/// many times someone was asked to pay.
fn cast(g: &mut Game, def: usize, mut answer: impl FnMut(usize) -> Action) -> usize {
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    let mut asked = 0;
    while !g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::Decide(_)) {
        let a = match g.pending {
            Pending::Decide(_) => {
                assert!(
                    matches!(g.decision, Some(Decision::MayPay { .. })),
                    "{:?}",
                    g.decision
                );
                asked += 1;
                answer(asked)
            }
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    asked
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

#[test]
fn proctor_tells_equal_triggers_apart() {
    // Three Wardens trigger at once: each is asked about by itself, whichever one is paid for.
    for paid in 1..=3 {
        let mut g = game(2);
        put(&mut g, 1, PROCTOR);
        for _ in 0..3 {
            put(&mut g, 0, WARDEN);
        }
        let asked = cast(&mut g, BEAR, |i| if i == paid { Action::Yes } else { Action::No });
        assert_eq!((asked, life(&g)[0]), (3, 41));
    }
}

#[test]
fn proctors_triggers_go_above_every_trigger_that_was_waiting() {
    let mut g = game(4);
    put(&mut g, 0, PROCTOR);
    put(&mut g, 0, WARDEN);
    put(&mut g, 0, WARDEN);
    let c = g.add_card(0, BEAR, Zone::Hand);
    act(&mut g, Action::Cast(c));
    while g.triggered.is_empty() && g.items.len() != 4 {
        act(&mut g, Action::PassPriority);
    }
    let names: Vec<String> = g.items.iter().map(|i| g.def_of(i.source).name.clone()).collect();
    assert_eq!(names, ["Warden", "Warden", "Proctor", "Proctor"]);
    // Nothing of the mark is left on the stack.
    assert!(g.items.iter().all(|i| i.division.is_empty()));
}

#[test]
fn a_proctor_that_came_later_does_nothing_to_older_triggers() {
    let mut g = game(2);
    put(&mut g, 0, WARDEN);
    let c = g.add_card(0, BEAR, Zone::Hand);
    act(&mut g, Action::Cast(c));
    while g.items.len() != 1 || g.obj(c).zone == Zone::Stack {
        act(&mut g, Action::PassPriority);
    }
    put(&mut g, 1, PROCTOR);
    while !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn enchanted_players_draws_trigger_for_that_player_only() {
    for (n, foe) in [(2, 1), (4, 2)] {
        let mut g = game(n);
        let curse = put(&mut g, 0, CURSE);
        g.objects[curse.0 as usize].enchanted_player = Some(foe);
        cast(&mut g, INSIGHT, |_| Action::No);
        let mut want = vec![40; n];
        (want[0], want[foe]) = (42, 38);
        assert_eq!(life(&g), want);
    }
}

#[test]
fn a_limited_ability_is_a_new_one_after_it_moves() {
    let mut g = game(2);
    let (c, free) = (put(&mut g, 0, PUMPER), put(&mut g, 0, FREE));
    for _ in 0..2 {
        act(&mut g, Action::Activate(c, 0));
    }
    assert!(!g.legal_actions().contains(&Action::Activate(c, 0)));
    for _ in 0..4 {
        act(&mut g, Action::Activate(free, 0)); // no limit of its own
    }
    // A new object (CR 400.7) hasn't been activated yet.
    g.objects[c.0 as usize].zcc += 1;
    assert!(g.legal_actions().contains(&Action::Activate(c, 0)));
}

#[test]
fn creatures_with_a_name_are_counted_under_your_control() {
    let mut g = game(2);
    put(&mut g, 0, NAMESAKES);
    put(&mut g, 1, BEAR);
    cast(&mut g, BEAR, |_| Action::No);
    assert_eq!(life(&g)[0], 40, "one is an opponent's");
    cast(&mut g, BEAR, |_| Action::No);
    assert_eq!(life(&g)[0], 45);
}

#[test]
fn without_the_lanes_cards_nothing_is_switched_on() {
    let mut g = game(4);
    put(&mut g, 0, WARDEN);
    let free = put(&mut g, 0, FREE);
    cast(&mut g, BEAR, |_| Action::No);
    for _ in 0..3 {
        act(&mut g, Action::Activate(free, 0));
    }
    assert_eq!(g.items.len(), 3);
    assert_eq!(life(&g), [41, 40, 40, 40]);
    assert!(!g.w4c_oneoff.on && !g.w4c_oneoff.proctor);
}
