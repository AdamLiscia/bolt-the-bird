//! Core lane scales (game/w4c_scales.rs, game/lp_hs.rs): the +1/+1 counters a permanent enters with
//! are one event (CR 122.6, 614.1c), so each counter replacement applies once, to their total. The
//! card tests are in bolt-cards/tests/w4_c_scales.rs.

use std::sync::Arc;

use bolt_core::{
    Ability, Action, CardDef, Color, Condition, Effect, Filter, Game, Keywords, ObjId, Recipient, Step,
    Target, Zone,
};

const MOUNTAIN: usize = 0;
const BEAR: usize = 1;
const SCALES: usize = 2; // "that many plus one"
const SEASON: usize = 3; // "twice that many"
const VORINCLEX: usize = 4; // doubles yours, halves theirs
const HELPER: usize = 5; // "each other non-Human creature you control enters with an additional +1/+1 counter"
const HYDRA: usize = 6; // enters with two +1/+1 counters
const BLOOD: usize = 7; // bloodthirst 3
const THRONE: usize = 8; // the top card onto the battlefield with three +1/+1 counters (Undercity)
const SPITE: usize = 9; // 1 damage to each opponent
const GROW: usize = 10; // a +1/+1 counter on target creature

fn defs() -> Arc<Vec<CardDef>> {
    let bear = |name: &str| CardDef::creature(name, "{R}", 2, 2, Keywords::NONE);
    let sorcery =
        |name: &str, targets, effect| CardDef::spell(name, "{R}", false, Ability::new(targets, vec![effect]));
    let mut scales = bear("Scales");
    scales.counters_plus_one = true;
    let mut season = bear("Season");
    season.doubles_tokens_and_counters = true;
    let mut vorinclex = bear("Vorinclex");
    vorinclex.mana_ext.doubles_your_counters_halves_theirs = true;
    let mut helper = bear("Helper");
    helper.other_non_subtype_enters_with_counter = Some("Human");
    let mut hydra = bear("Hydra");
    hydra.enters_counters = Some((2, Condition::Always));
    let mut blood = bear("Blood");
    blood.lp_v.bloodthirst = 3;
    Arc::new(vec![
        CardDef::basic_land("Mountain", Color::Red),
        bear("Bear"),
        scales,
        season,
        vorinclex,
        helper,
        hydra,
        blood,
        sorcery(
            "Throne",
            vec![],
            Effect::RevealTopCreatureOntoBattlefield {
                n: 1,
                counters: 3,
                keywords: Keywords::HEXPROOF,
            },
        ),
        sorcery(
            "Spite",
            vec![],
            Effect::Damage {
                amount: 1,
                kicked: None,
                to: Recipient::EachOpponent,
            },
        ),
        sorcery("Grow", vec![Filter::CREATURE], Effect::Counters { slot: 0, n: 1 }),
    ])
}

fn act(g: &mut Game, a: Action) {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
}

/// Player 0's main phase on turn 3 with `on` ((player, card)) on the battlefield and bears in both
/// libraries.
fn table(on: &[(usize, usize)]) -> Game {
    let mut g = Game::empty(defs(), 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..10 {
            g.add_card(p, BEAR, Zone::Library);
            g.add_card(p, MOUNTAIN, Zone::Battlefield);
        }
    }
    for &(p, c) in on {
        g.add_card(p, c, Zone::Battlefield);
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn cast(g: &mut Game, card: usize, target: Option<ObjId>) -> ObjId {
    let c = g.add_card(0, card, Zone::Hand);
    act(g, Action::Cast(c));
    if let Some(t) = target {
        act(g, Action::Target(Target::Object(t)));
    }
    while !g.items.is_empty() {
        act(g, Action::PassPriority);
    }
    c
}

/// The counters the creature from each path enters with: a plain Bear, Hydra (2), Blood (3) and
/// Throne's Bear (3).
fn paths(on: &[(usize, usize)]) -> [i32; 4] {
    let mut plain = table(on);
    let bear = cast(&mut plain, BEAR, None);
    let mut hydras = table(on);
    let hydra = cast(&mut hydras, HYDRA, None);
    let mut bloods = table(on);
    cast(&mut bloods, SPITE, None);
    let blood = cast(&mut bloods, BLOOD, None);
    let mut thrones = table(on);
    let top = *thrones.players[0].library.last().expect("a library");
    cast(&mut thrones, THRONE, None);
    assert_eq!(thrones.obj(top).zone, Zone::Battlefield);
    [
        plain.obj(bear).counters,
        hydras.obj(hydra).counters,
        bloods.obj(blood).counters,
        thrones.obj(top).counters,
    ]
}

#[test]
fn without_a_modifier_the_parts_add_up() {
    assert_eq!(paths(&[]), [0, 2, 3, 3]);
    assert_eq!(paths(&[(0, HELPER)]), [1, 3, 4, 4]);
    assert_eq!(paths(&[(0, HELPER), (0, HELPER)]), [2, 4, 5, 5]);
}

#[test]
fn plus_one_applies_once_to_an_entry() {
    assert_eq!(paths(&[(0, SCALES)]), [0, 3, 4, 4]);
    assert_eq!(paths(&[(0, SCALES), (0, HELPER)]), [2, 4, 5, 5]);
    assert_eq!(paths(&[(0, SCALES), (0, SCALES), (0, HELPER)]), [3, 5, 6, 6]);
    assert_eq!(paths(&[(1, SCALES), (0, HELPER)]), [1, 3, 4, 4], "an opponent's");
}

#[test]
fn doublers_and_vorinclex_apply_to_the_total_after_every_plus_one() {
    assert_eq!(paths(&[(0, SEASON), (0, HELPER)]), [2, 6, 8, 8]);
    assert_eq!(paths(&[(0, SCALES), (0, SEASON), (0, HELPER)]), [4, 8, 10, 10]);
    assert_eq!(paths(&[(0, VORINCLEX), (0, HELPER)]), [2, 6, 8, 8]);
    // Halved once, rounded down once.
    assert_eq!(paths(&[(1, VORINCLEX), (0, HELPER)]), [0, 1, 2, 2]);
    assert_eq!(paths(&[(1, VORINCLEX), (0, HELPER), (0, HELPER)]), [1, 2, 2, 2]);
    assert_eq!(
        paths(&[(1, VORINCLEX), (0, SCALES), (0, HELPER)]),
        [1, 2, 2, 2],
        "plus one first, halving last"
    );
}

#[test]
fn an_entry_is_forgotten_once_it_is_over() {
    let mut g = table(&[(0, SCALES), (0, HELPER)]);
    let hydra = cast(&mut g, HYDRA, None);
    assert_eq!(g.obj(hydra).counters, 4);
    assert!(g.lphs.entries.is_empty());
    cast(&mut g, GROW, Some(hydra));
    assert_eq!(g.obj(hydra).counters, 6, "a counter put later is its own event");
    assert!(g.lphs.entries.is_empty());
}
