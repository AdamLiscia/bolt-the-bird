//! Push 5 core, lane std1: converge, tokens with counters, power-up and teamwork (bolt-core
//! game/w5c_std1.rs), each tested on a made-up card that opts in. The real cards are in
//! tests/w5_std1.rs. Helpers copied from tests/w5_core_small.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAWho};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, Activated, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ManaCost, ObjId,
    Pending, Step, Trigger, W5cStd1Count, W5cStd1Effect, When, Who, Zone,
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

fn converge() -> W3cACount {
    W3cACount::W5cStd1(W5cStd1Count::ConvergeSource)
}

fn gain_x(count: W3cACount) -> Effect {
    W3cAEffect::Run(count, W3cADo::GainLife(W3cAWho::You)).effect()
}

fn sorcery(name: &str, cost: &str, effects: Vec<Effect>) -> CardDef {
    CardDef::spell(name, cost, false, Ability::new(vec![], effects))
}

fn life(g: &Game) -> i32 {
    g.players[0].life
}

// ---- converge ----

/// "X is the number of colors of mana spent to cast this spell": {3} paid with a Plains, an Island
/// and a Swamp is three colors; {W}{W} is one.
#[test]
fn converge_counts_the_colors_of_mana_that_paid() {
    let mut g = game_with(2, 0);
    for land in ["Plains", "Island", "Swamp"] {
        put(&mut g, 0, land);
    }
    let def = made_up(&mut g, sorcery("Test Converge", "{3}", vec![gain_x(converge())]));
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(life(&g), 43);

    let mut g = game_with(2, 0);
    for _ in 0..3 {
        put(&mut g, 0, "Plains");
    }
    let def = made_up(
        &mut g,
        sorcery("Test Converge", "{1}{W}", vec![gain_x(converge())]),
    );
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(life(&g), 41);
}

/// "This creature enters with a +1/+1 counter on it for each color of mana spent to cast it", and
/// an enters trigger's converge: only for the permanent that was cast.
#[test]
fn converge_enters_counts_only_the_cast_permanent() {
    let mut g = game_with(2, 0);
    for land in ["Plains", "Island"] {
        put(&mut g, 0, land);
    }
    let mut d = CardDef::creature("Test Archaic", "{W}{U}", 0, 0, Keywords::NONE);
    d.lp_pb.w5c_std1.converge_enters = true;
    d.triggers.push(Trigger {
        when: When::Enters,
        ability: Ability::new(vec![], vec![gain_x(converge())]),
    });
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(g.objects[c.0 as usize].zone, Zone::Battlefield);
    assert_eq!(g.objects[c.0 as usize].counters, 2);
    assert_eq!(life(&g), 42, "the enters trigger counts the two colors");

    // Put onto the battlefield, not cast: nothing.
    let other = put_def(&mut g, 0, def);
    assert_eq!(g.objects[other.0 as usize].counters, 0);
}

/// "For each color of mana spent to cast that spell": the trigger's spell.
#[test]
fn converge_of_the_triggering_spell() {
    let mut g = game_with(2, 0);
    for land in ["Plains", "Island", "Swamp"] {
        put(&mut g, 0, land);
    }
    let mut d = CardDef::creature("Test Watcher", "{0}", 1, 1, Keywords::NONE);
    d.triggers.push(Trigger {
        when: When::YouCastInstantOrSorcery,
        ability: Ability::new(
            vec![],
            vec![gain_x(W3cACount::W5cStd1(W5cStd1Count::ConvergeExtra))],
        ),
    });
    let watcher = made_up(&mut g, d);
    put_def(&mut g, 0, watcher);
    let def = made_up(&mut g, sorcery("Test Spell", "{W}{B}", vec![]));
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(life(&g), 42);
}

// ---- tokens with counters ----

#[test]
fn tokens_with_counters_puts_x_on_each_token_created() {
    let mut g = game_with(2, 1);
    let bear = {
        let mut t = CardDef::creature("Test Fractal", "", 0, 0, Keywords::NONE);
        t.token = true;
        made_up(&mut g, t)
    };
    let count: &'static W3cACount = Box::leak(Box::new(W3cACount::Fixed(3)));
    let e = Effect::LaneW5cStd1(W5cStd1Effect::TokensWithCounters {
        def: bear,
        n: 2,
        count,
    });
    let def = made_up(&mut g, sorcery("Test Song", "{0}", vec![e]));
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    let made: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.def_of(x).name == "Test Fractal")
        .collect();
    assert_eq!(made.len(), 2);
    for t in made {
        assert_eq!(g.objects[t.0 as usize].counters, 3);
        assert_eq!(g.power(t), 3);
    }
}

// ---- power-up ----

fn power_upper(g: &mut Game, name: &str, cost: &str, ability_cost: &str) -> usize {
    let mut d = CardDef::creature(name, cost, 2, 2, Keywords::NONE);
    d.activated.push(Activated {
        mana: ManaCost::parse(ability_cost).unwrap(),
        w5c_power_up: true,
        ability: Ability::new(vec![], vec![Effect::CountersSelf { n: 2 }]),
        ..Activated::default()
    });
    made_up(g, d)
}

fn can_activate(g: &Game, id: ObjId) -> bool {
    g.legal_actions().contains(&Action::Activate(id, 0))
}

fn activate(g: &mut Game, id: ObjId) {
    act(g, Action::Activate(id, 0));
    run(g, first);
}

/// "Activate each power-up ability only once": per object.
#[test]
fn power_up_activates_only_once_per_object() {
    let mut g = game_with(2, 4);
    let def = power_upper(&mut g, "Test Brawler", "{1}{W}", "{4}{W}");
    let b = put_def(&mut g, 0, def);
    assert!(can_activate(&g, b));
    let before = untapped_lands(&g, 0);
    activate(&mut g, b);
    assert_eq!(
        before - untapped_lands(&g, 0),
        5,
        "full cost: it didn't enter this turn"
    );
    assert_eq!(g.objects[b.0 as usize].counters, 2);
    assert!(!can_activate(&g, b), "once");
}

/// "Reduce the cost by its mana cost if it entered this turn": {4}{W} less {1}{W} is {3}.
#[test]
fn power_up_costs_its_mana_cost_less_the_turn_it_entered() {
    let mut g = game_with(2, 4);
    let def = power_upper(&mut g, "Test Brawler", "{1}{W}", "{4}{W}");
    let b = g.add_card(0, def, Zone::Battlefield);
    g.objects[b.0 as usize].entered_turn = g.turn;
    let before = untapped_lands(&g, 0);
    activate(&mut g, b);
    assert_eq!(before - untapped_lands(&g, 0), 3);
    assert_eq!(g.objects[b.0 as usize].counters, 2);
}

/// Hulk: "Power-up abilities of other creatures you control cost {3} less"; Wonder Man: "can be
/// activated an additional time".
#[test]
fn power_up_discounts_and_extra_uses() {
    let mut g = game_with(2, 4);
    let def = power_upper(&mut g, "Test Brawler", "{1}{W}", "{4}{W}");
    let b = put_def(&mut g, 0, def);
    let mut hulk = CardDef::creature("Test Hulk", "{3}{R}{G}", 6, 5, Keywords::NONE);
    hulk.lp_pb.w5c_std1.power_up_less_others = 3;
    let hulk = made_up(&mut g, hulk);
    put_def(&mut g, 0, hulk);
    let mut wonder = CardDef::creature("Test Wonder", "{3}{R}{R}", 4, 4, Keywords::NONE);
    wonder.lp_pb.w5c_std1.power_up_extra_use = true;
    let wonder = made_up(&mut g, wonder);
    put_def(&mut g, 0, wonder);
    let before = untapped_lands(&g, 0);
    activate(&mut g, b);
    assert_eq!(before - untapped_lands(&g, 0), 2, "{{4}}{{W}} less {{3}}");
    assert!(can_activate(&g, b), "a second time");
    activate(&mut g, b);
    assert_eq!(g.objects[b.0 as usize].counters, 4);
    assert!(!can_activate(&g, b), "not a third");
}

// ---- teamwork ----

fn teamwork_spell(g: &mut Game) -> usize {
    let mut d = sorcery(
        "Test Teamwork",
        "{0}",
        vec![Effect::GainLife { who: Who::You, n: 1 }],
    );
    d.kicked_spell = Some(Ability::new(
        vec![],
        vec![Effect::GainLife { who: Who::You, n: 5 }],
    ));
    d.lp_pb.w5c_std1.teamwork = 3;
    made_up(g, d)
}

fn creature(g: &mut Game, power: i32) -> ObjId {
    let def = made_up(
        g,
        CardDef::creature("Test Body", "{0}", power, power, Keywords::NONE),
    );
    put_def(g, 0, def)
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

/// Teamwork 3: cast plainly, or naming a creature to tap; enough alone casts at once.
#[test]
fn teamwork_casts_plainly_or_tapping_enough_power() {
    let mut g = game_with(2, 0);
    let small = creature(&mut g, 1);
    let big = creature(&mut g, 3);
    let def = teamwork_spell(&mut g);
    let c = g.add_card(0, def, Zone::Hand);
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(c)));
    assert!(l.contains(&Action::CastWith(c, small)) && l.contains(&Action::CastWith(c, big)));
    act(&mut g, Action::CastWith(c, big));
    run(&mut g, first);
    assert!(tapped(&g, big) && !tapped(&g, small));
    assert_eq!(life(&g), 45, "cast using teamwork");

    let c = g.add_card(0, def, Zone::Hand);
    assert!(
        !g.legal_actions().contains(&Action::CastWith(c, small)),
        "1 power isn't enough"
    );
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(life(&g), 46, "plain");
}

/// Not enough alone: the player picks the rest; `No` casts nothing and taps nothing.
#[test]
fn teamwork_picks_the_rest_or_cancels() {
    let mut g = game_with(2, 0);
    let one = creature(&mut g, 1);
    let two = creature(&mut g, 2);
    let other = creature(&mut g, 2);
    let def = teamwork_spell(&mut g);
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::CastWith(c, one));
    assert!(matches!(
        g.decision,
        Some(Decision::PayWithObjects { need: 3, .. })
    ));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Pick(two)) && l.contains(&Action::Pick(other)) && l.contains(&Action::No));
    assert!(!l.contains(&Action::Pick(one)));
    act(&mut g, Action::No);
    assert!(!tapped(&g, one) && g.objects[c.0 as usize].zone == Zone::Hand);

    act(&mut g, Action::CastWith(c, one));
    act(&mut g, Action::Pick(two));
    run(&mut g, first);
    assert!(tapped(&g, one) && tapped(&g, two) && !tapped(&g, other));
    assert_eq!(life(&g), 45);
}

/// "Choose one. If this spell was cast using teamwork, choose both instead.": the both-modes
/// ability only with teamwork.
#[test]
fn teamwork_modal_chooses_both_only_with_teamwork() {
    let mut g = game_with(2, 0);
    let big = creature(&mut g, 3);
    let gain = |n| Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n }]);
    let mut d = sorcery("Test Modal", "{0}", vec![]);
    d.spell = None;
    d.modes = vec![gain(1), gain(2), gain(3)];
    d.lp_pb.w5c_std1.teamwork = 3;
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastModal(c, 0)) && l.contains(&Action::CastModal(c, 1)));
    assert!(!l.contains(&Action::CastModal(c, 2)), "both only with teamwork");
    act(&mut g, Action::CastWith(c, big));
    run(&mut g, first);
    assert_eq!(life(&g), 43);
}
