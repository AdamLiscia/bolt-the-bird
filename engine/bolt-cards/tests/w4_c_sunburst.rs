//! Push 4 core, lane "sunburst": the mana spent on a spell, and new protections (bolt-core's
//! game/w4c_sunburst.rs).
//! Scripts in src/scripts/w4_c_sunburst.rs. Helpers copied from tests/w3_s18.rs.

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::game::w4c_sunburst::{W4cSunburstAsk, W4cSunburstEffect};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step,
    Target, Zone,
};
use common::{act, obj};

const W: u8 = 1;
const U: u8 = 2;
const B: u8 = 4;
const R: u8 = 8;
const G: u8 = 16;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at seat 0's first main phase on turn
/// 3, with nothing on the battlefield but seat 0's `mine`, there since before this turn.
fn bare(n: usize, mine: &[&str]) -> (Game, Vec<ObjId>) {
    bare_with(n, mine, None)
}

/// `bare` with one more card, made up for the test: number `made_up()`, and seat 0's commander.
fn bare_with(n: usize, mine: &[&str], extra: Option<CardDef>) -> (Game, Vec<ObjId>) {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let mut cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let mut defs = set("CMD").unwrap().defs.clone();
    if let Some(d) = extra {
        cmd[0] = vec![defs.len()];
        let mut all = (*defs).clone();
        all.push(d);
        defs = Arc::new(all);
    }
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = n > 2;
    let ids = mine.iter().map(|m| put(&mut g, 0, m)).collect();
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    (g, ids)
}

/// The number of `bare_with`'s made-up card.
fn made_up() -> usize {
    set("CMD").unwrap().defs.len()
}

/// Casts the made-up card from seat 0's hand (as `a`), answering what its casting asks with `f`.
fn start_made_up(g: &mut Game, a: impl Fn(ObjId) -> Action, mut f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = g.add_card(0, made_up(), Zone::Hand);
    act(g, a(c));
    while asking(g) {
        let a = f(g);
        act(g, a);
    }
    c
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.obj(id).counters
}

fn charges(g: &Game, id: ObjId) -> i32 {
    g.obj(id).kind_counters
}

fn tapped(g: &Game, id: ObjId) -> bool {
    g.obj(id).tapped
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn asking(g: &Game) -> bool {
    matches!(
        g.pending,
        Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
    )
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    for _ in 0..500 {
        if g.items.is_empty() && g.triggered.is_empty() && !asking(g) {
            return;
        }
        let a = if asking(g) { f(g) } else { Action::PassPriority };
        act(g, a);
    }
    panic!("stuck at {:?} {:?}", g.pending, g.decision);
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..2000 {
        if done(g) {
            return;
        }
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    panic!("stuck at {:?}", g.pending);
}

/// Casts `name` from seat 0's hand and answers what its casting asks with `f`: it's on the stack.
fn start(g: &mut Game, name: &str, a: impl Fn(ObjId) -> Action, mut f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    act(g, a(c));
    while asking(g) {
        let a = f(g);
        act(g, a);
    }
    c
}

/// Casts `name` from seat 0's hand and resolves everything. Fails if it asks which mana to spend.
fn cast(g: &mut Game, name: &str) -> ObjId {
    let c = start(g, name, Action::Cast, unasked);
    run(g, unasked);
    c
}

fn unasked(g: &Game) -> Action {
    assert!(ask(g).is_none(), "asked {:?}", g.decision);
    first(g)
}

/// Asked which colors to spend: the most. Else the first answer.
fn most(g: &Game) -> Action {
    match ask(g) {
        Some(W4cSunburstAsk::Colors { sets }) => {
            let n = sets.iter().map(|s| s.count_ones()).max();
            let i = sets.iter().position(|s| Some(s.count_ones()) == n).unwrap();
            Action::Mode(i as u8)
        }
        _ => first(g),
    }
}

/// `cast`, spending as many colors as it can.
fn cast_most(g: &mut Game, name: &str) -> ObjId {
    let c = start(g, name, Action::Cast, most);
    run(g, unasked);
    c
}

fn target(id: ObjId) -> impl Fn(&Game) -> Action {
    move |g| {
        let a = Action::Target(obj(id));
        if g.legal_actions().contains(&a) {
            a
        } else {
            first(g)
        }
    }
}

/// This lane's question, if it's what's being asked.
fn ask(g: &Game) -> Option<W4cSunburstAsk> {
    match &g.decision {
        Some(Decision::LaneW4cSunburst { ask, .. }) => Some((**ask).clone()),
        _ => None,
    }
}

fn color_sets(g: &Game) -> Vec<u8> {
    match ask(g) {
        Some(W4cSunburstAsk::Colors { sets }) => sets,
        a => panic!("not asked for colors: {a:?} {:?}", g.pending),
    }
}

/// The colors spent on the spell `c` on the stack.
fn spent(g: &Game, c: ObjId) -> u8 {
    g.w4c_sunburst_spent_on(c, false)
        .expect("cast and recorded")
        .colors
}

#[test]
fn every_lane_w4_c_sunburst_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_SUNBURST_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

// ---- what counts ----

#[test]
fn each_color_counts_once_and_colorless_mana_not_at_all() {
    for (lands, n) in [
        (["Wastes", "Wastes", "Wastes", "Wastes"], 0),
        (["Plains", "Plains", "Plains", "Plains"], 1),
        (["Plains", "Plains", "Island", "Wastes"], 2),
        (["Plains", "Island", "Swamp", "Forest"], 4),
    ] {
        let (mut g, _) = bare(2, &lands);
        let c = cast(&mut g, "Crystalline Crawler");
        assert_eq!(counters(&g, c), n, "{lands:?}");
        assert_eq!((g.power(c), g.toughness(c)), (1 + n, 1 + n));
    }
}

#[test]
fn a_hybrid_pip_counts_the_mana_that_paid_it() {
    for (land, color) in [("Swamp", B), ("Forest", G)] {
        let (mut g, _) = bare(2, &["Lux Artillery", land]);
        let c = start(&mut g, "Ravenous Squirrel", Action::Cast, unasked);
        assert_eq!(spent(&g, c), color, "{land}");
    }
}

#[test]
fn life_paid_for_phyrexian_mana_isnt_mana() {
    // Dismember {1}{B/P}{B/P}: a Plains and 4 life, or a Plains and two Swamps.
    let (mut g, ids) = bare(2, &["Grizzly Bears", "Lux Artillery", "Plains"]);
    let c = start(&mut g, "Dismember", Action::CastAlternative, target(ids[0]));
    assert_eq!(g.players[0].life, 36);
    assert_eq!(spent(&g, c), W);
    let (mut g, ids) = bare(2, &["Grizzly Bears", "Lux Artillery", "Plains", "Swamp", "Swamp"]);
    let c = start(&mut g, "Dismember", Action::Cast, target(ids[0]));
    assert_eq!(g.players[0].life, 40);
    assert_eq!(spent(&g, c), W | B);
}

// No Gatherer ruling says this in so many words (looked for on 2026-12-23). The rules do: CR 702.51a,
// "For each colored mana in this spell's total cost, you may tap an untapped creature of that color you
// control rather than pay that mana"; and 702.51b's example, "You may tap up to two green creatures and up
// to three other creatures to pay that cost, and the remainder is paid with mana."
#[test]
fn creatures_tapped_for_convoke_arent_mana() {
    // {4}: Chief Engineer (blue), Grizzly Bears (green), a Plains and a Wastes.
    let (mut g, ids) = bare(2, &["Chief Engineer", "Grizzly Bears", "Plains", "Wastes"]);
    let c = cast(&mut g, "Crystalline Crawler");
    assert!(ids.iter().all(|&x| tapped(&g, x)), "all four paid");
    assert_eq!(counters(&g, c), 1, "white only");
}

#[test]
fn an_artifact_tapped_for_improvise_isnt_mana_from_an_artifact() {
    let (mut g, ids) = bare(2, &["Inspiring Statuary", "Coin of Mastery", "Forest"]);
    g.objects[ids[0].0 as usize].tapped = true;
    let bears = cast(&mut g, "Grizzly Bears");
    assert!(tapped(&g, ids[1]), "the Coin improvised");
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(counters(&g, bears), 0);
}

#[test]
fn cards_exiled_for_delve_arent_mana() {
    let (mut g, _) = bare(2, &["Lux Artillery", "Island"]);
    for _ in 0..7 {
        g.add_card(0, cid("Plains"), Zone::Graveyard);
    }
    let c = start(&mut g, "Treasure Cruise", Action::Cast, unasked);
    assert_eq!(spent(&g, c), U);
}

#[test]
fn a_cost_reduction_leaves_less_mana_to_count() {
    let (mut g, _) = bare(2, &["Etherium Sculptor", "Plains", "Island", "Wastes"]);
    let c = cast(&mut g, "Crystalline Crawler");
    assert_eq!(counters(&g, c), 2, "{{3}} from W, U and {{C}}");
}

#[test]
fn a_spell_cast_free_has_no_mana_spent_on_it() {
    let (mut g, _) = bare(2, &["Omniscience"]);
    let c = cast(&mut g, "Crystalline Crawler");
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(counters(&g, c), 0);
    let o = cast(&mut g, "Etched Oracle");
    assert_eq!(g.obj(o).zone, Zone::Graveyard, "a 0/0");
}

#[test]
fn a_permanent_that_wasnt_cast_has_none_even_if_its_card_was_before() {
    let (mut g, _) = bare(2, &["Plains", "Island", "Swamp", "Mountain"]);
    let c = cast(&mut g, "Crystalline Crawler");
    assert_eq!(counters(&g, c), 4);
    for _ in 0..7 {
        put(&mut g, 0, "Swamp");
    }
    start(&mut g, "Murder", Action::Cast, target(c));
    run(&mut g, first);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    start(&mut g, "Zombify", Action::Cast, target(c));
    run(&mut g, first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(counters(&g, c), 0);
}

#[test]
fn a_copy_of_the_spell_had_no_mana_spent_on_it() {
    // Gatherer, on converge (2021-06-18): "If a spell with a converge ability is copied, no mana was
    // spent to cast the copy, so the number of colors of mana spent to cast the spell will be zero. The
    // number of colors spent to cast the original spell is not copied." Also CR 702.44b, 707.10.
    let lands = [
        "Lithoform Engine",
        "Plains",
        "Island",
        "Swamp",
        "Mountain",
        "Wastes",
        "Wastes",
        "Wastes",
        "Wastes",
    ];
    let (mut g, ids) = bare(2, &lands);
    let c = start(&mut g, "Crystalline Crawler", Action::Cast, most);
    assert_eq!(spent(&g, c), W | U | B | R);
    act(&mut g, Action::Activate(ids[0], 2));
    act(&mut g, Action::Target(obj(c)));
    run(&mut g, unasked);
    assert_eq!(counters(&g, c), 4);
    let copies: Vec<ObjId> = g
        .creatures(0)
        .filter(|&x| x != c && g.def_of(x).name == "Crystalline Crawler")
        .collect();
    assert_eq!(copies.len(), 1);
    assert!(g.is_token(copies[0]));
    assert_eq!(counters(&g, copies[0]), 0);
}

#[test]
fn mana_paying_for_x_counts() {
    // Walking Ballista {X}{X}, X = 2, from four colors; Lux Artillery gives it sunburst.
    let (mut g, _) = bare(2, &["Lux Artillery", "Plains", "Island", "Swamp", "Forest"]);
    let c = start(&mut g, "Walking Ballista", |c| Action::CastX(c, 2), unasked);
    run(&mut g, unasked);
    assert_eq!(counters(&g, c), 2 + 4);
}

#[test]
fn mana_spent_as_though_of_any_color_keeps_its_own() {
    let (mut g, ids) = bare(2, &["Chromatic Orrery", "Island", "Island"]);
    put(&mut g, 0, "Lux Artillery");
    g.objects[ids[0].0 as usize].tapped = true;
    let c = start(&mut g, "Grizzly Bears", Action::Cast, unasked);
    assert_eq!(spent(&g, c), U, "{{G}} paid with blue mana");
}

#[test]
fn mana_restricted_to_some_spells_counts() {
    // Rivaz's two mana in any combination of colors, for a Dragon creature spell; four lands.
    let mine = [
        "Rivaz of the Claw",
        "Lux Artillery",
        "Plains",
        "Island",
        "Swamp",
        "Mountain",
    ];
    let (mut g, ids) = bare(2, &mine);
    act(&mut g, Action::Activate(ids[0], 0));
    run(&mut g, first);
    let c = start(&mut g, "Steel Hellkite", Action::Cast, most);
    assert_eq!(spent(&g, c), W | U | B | R | G);
    run(&mut g, unasked);
    assert_eq!(counters(&g, c), 5);
}

#[test]
fn mana_spent_on_a_signet_isnt_spent_on_the_spell() {
    // {4} from three Plains and an Izzet Signet: one Plains pays the Signet, which makes {U}{R}.
    let mine = ["Coin of Mastery", "Izzet Signet", "Plains", "Plains", "Plains"];
    let (mut g, _) = bare(2, &mine);
    let c = cast(&mut g, "Crystalline Crawler");
    assert_eq!(counters(&g, c), 3 + 2, "W, U and R; two mana from the Signet");
}

#[test]
fn floating_mana_counts() {
    let (mut g, ids) = bare(2, &["Plains", "Island", "Wastes", "Wastes"]);
    g.manual_mana[0] = true;
    put(&mut g, 1, "Lux Artillery");
    act(&mut g, Action::TapForMana(ids[0], 0));
    act(&mut g, Action::TapForMana(ids[1], 1));
    let c = cast(&mut g, "Crystalline Crawler");
    assert_eq!(counters(&g, c), 2);
}

// ---- the player's say ----

/// Four Plains and one of each other basic: {4} can be paid with one to four colors.
const MANY: [&str; 8] = [
    "Plains", "Plains", "Plains", "Plains", "Island", "Swamp", "Mountain", "Forest",
];

/// Casts `name` and answers its question about colors each way there is: each option is paid for as it
/// says. Returns the sets offered, the automatic payment's first.
fn try_each_answer(g: &Game, name: &str) -> Vec<u8> {
    try_each_answer_def(g, cid(name))
}

fn try_each_answer_def(g: &Game, def: usize) -> Vec<u8> {
    let mut g = g.clone();
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    assert!(matches!(g.pending, Pending::Decide(0)), "{:?}", g.pending);
    let sets = color_sets(&g);
    let modes: Vec<Action> = (0..sets.len() as u8).map(Action::Mode).collect();
    assert_eq!(g.legal_actions(), modes);
    for (i, &set) in sets.iter().enumerate() {
        assert_eq!(sets.iter().filter(|&&s| s == set).count(), 1);
        let differs = set.count_ones() != sets[0].count_ones();
        assert!(i == 0 || differs, "another number of colors: {sets:?}");
        let mut g = g.clone();
        act(&mut g, modes[i]);
        assert!(ask(&g).is_none());
        assert_eq!(spent(&g, c), set, "exactly the colors chosen");
    }
    sets
}

fn sizes(sets: &[u8]) -> Vec<u32> {
    let mut n: Vec<u32> = sets.iter().map(|s| s.count_ones()).collect();
    n.sort_unstable();
    n.dedup();
    n
}

#[test]
fn the_caster_chooses_which_colors_to_spend() {
    for seats in [2, 4] {
        let (mut g, lands) = bare(seats, &MANY);
        let sets = try_each_answer(&g, "Crystalline Crawler");
        assert_eq!(sizes(&sets), [1, 2, 3, 4]);
        // The most, and the least: that many counters, four lands tapped.
        for (n, set) in [(4, sets.iter().max_by_key(|s| s.count_ones())), (1, Some(&W))] {
            let i = sets.iter().position(|s| Some(s) == set).unwrap();
            let mut g = g.clone();
            let c = start(&mut g, "Crystalline Crawler", Action::Cast, |_| {
                Action::Mode(i as u8)
            });
            assert_eq!(lands.iter().filter(|&&l| tapped(&g, l)).count(), 4);
            run(&mut g, unasked);
            assert_eq!(counters(&g, c), n);
        }
        // What it chose and what was left is up to the player: white and blue leave the rest.
        let i = sets.iter().position(|&s| s == W | U).unwrap();
        start(&mut g, "Crystalline Crawler", Action::Cast, |_| {
            Action::Mode(i as u8)
        });
        assert!(!tapped(&g, lands[5]) && !tapped(&g, lands[6]) && !tapped(&g, lands[7]));
    }
}

#[test]
fn the_caster_is_asked_when_only_fewer_colors_are_possible() {
    // {4} from four of W, U, B, R and {C}: whatever the engine picks, three and four can be spent.
    let (g, _) = bare(2, &["Plains", "Island", "Swamp", "Mountain", "Wastes"]);
    assert_eq!(sizes(&try_each_answer(&g, "Crystalline Crawler")), [3, 4]);
    // A source of any color can repeat one: the engine would count two.
    let (g, _) = bare(2, &["Plains", "City of Brass"]);
    let sets = try_each_answer(&g, "Pentad Prism");
    assert_eq!(sets[0].count_ones(), 2, "{sets:?}");
    assert_eq!(sets[1..], [W]);
}

#[test]
fn nothing_is_asked_when_only_one_number_of_colors_is_possible() {
    for (mine, n) in [
        (vec!["Plains"; 7], 1),
        (vec!["Wastes"; 7], 0),
        // One color or another, but always one.
        (vec!["City of Brass"], 1),
        // Everything has to be tapped.
        (vec!["Plains", "Island", "Swamp", "Mountain"], 4),
    ] {
        let (mut g, _) = bare(2, &mine);
        let name = if mine.len() == 1 {
            put(&mut g, 0, "Etherium Sculptor");
            "Pentad Prism"
        } else {
            "Crystalline Crawler"
        };
        let c = start(&mut g, name, Action::Cast, unasked);
        assert_eq!(spent(&g, c).count_ones(), n, "{mine:?}");
    }
}

#[test]
fn floating_mana_of_another_color_can_be_left() {
    // Blue mana floats; the Prism is paid with two Plains instead, and the blue is still there.
    let (mut g, ids) = bare(2, &["Island", "Plains", "Plains"]);
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(ids[0], 1));
    let sets = try_each_answer(&g, "Pentad Prism");
    assert!(sets.contains(&W) && sets.contains(&(W | U)), "{sets:?}");
    let i = sets.iter().position(|&s| s == W).unwrap();
    let c = start(&mut g, "Pentad Prism", Action::Cast, |_| Action::Mode(i as u8));
    assert_eq!(spent(&g, c), W);
    assert_eq!(g.players[0].pool.len(), 1, "the blue mana");
    assert!(tapped(&g, ids[1]) && tapped(&g, ids[2]));
}

#[test]
fn a_spell_that_doesnt_count_colors_doesnt_ask() {
    let (mut g, _) = bare(2, &MANY);
    put(&mut g, 0, "Pentad Prism");
    let j = cast(&mut g, "Juggernaut");
    assert_eq!(counters(&g, j), 0);
}

#[test]
fn a_chosen_color_can_come_from_a_flexible_source() {
    // {2} from two of: Plains, Plains, a source of any color (Solar Array would ask for itself).
    let (mut g, _) = bare(2, &["Plains", "Plains", "City of Brass"]);
    let c = start(&mut g, "Pentad Prism", Action::Cast, |g| {
        let sets = color_sets(g);
        let i = sets.iter().position(|&s| s == W | R).expect("white and red");
        Action::Mode(i as u8)
    });
    assert_eq!(spent(&g, c), W | R);
    run(&mut g, first);
    assert_eq!(charges(&g, c), 2);
}

#[test]
fn paying_with_mana_instead_of_convoke_is_a_choice() {
    // Chief Engineer and Bears could convoke; two lands of new colors are worth more.
    let mine = [
        "Chief Engineer",
        "Grizzly Bears",
        "Plains",
        "Island",
        "Swamp",
        "Mountain",
    ];
    let (mut g, ids) = bare(2, &mine);
    let c = start(&mut g, "Crystalline Crawler", Action::Cast, |g| {
        assert!(color_sets(g).contains(&(W | U | B | R)));
        most(g)
    });
    assert_eq!(spent(&g, c), W | U | B | R);
    assert!(!tapped(&g, ids[0]) && !tapped(&g, ids[1]));
}

// ---- Coin of Mastery ----

#[test]
fn coin_of_mastery_counts_mana_from_artifacts_for_your_creatures() {
    // {4} from Sol Ring and two Plains.
    let (mut g, _) = bare(4, &["Coin of Mastery", "Sol Ring", "Plains", "Plains"]);
    let j = cast(&mut g, "Juggernaut");
    assert_eq!(counters(&g, j), 2);
    // Two Coins: each counts.
    let mine = [
        "Coin of Mastery",
        "Coin of Mastery",
        "Sol Ring",
        "Plains",
        "Plains",
    ];
    let (mut g, _) = bare(2, &mine);
    let j = cast(&mut g, "Juggernaut");
    assert_eq!(counters(&g, j), 4);
    // Another player's Coin does nothing for you.
    let (mut g, _) = bare(4, &["Sol Ring", "Plains", "Plains"]);
    put(&mut g, 2, "Coin of Mastery");
    let j = cast(&mut g, "Juggernaut");
    assert_eq!(counters(&g, j), 0);
}

#[test]
fn coin_of_mastery_makes_a_treasure_and_asks_before_leaving_it_out() {
    let mine = ["Coin of Mastery", "Plains", "Plains", "Plains", "Plains"];
    let (mut g, ids) = bare(4, &mine);
    act(&mut g, Action::Activate(ids[0], 0));
    run(&mut g, first);
    let treasure = g.permanents(0).find(|&x| g.is_token(x)).expect("a Treasure");
    let j = hand(&mut g, 0, "Juggernaut");
    act(&mut g, Action::Cast(j));
    let want = W4cSunburstAsk::Artifacts {
        chosen: vec![],
        options: vec![treasure],
    };
    assert_eq!(ask(&g), Some(want), "four Plains would pay");
    assert_eq!(g.legal_actions(), vec![Action::Pick(treasure), Action::No]);

    let mut with = g.clone();
    act(&mut with, Action::Pick(treasure));
    assert!(ask(&with).is_none(), "nothing more to use");
    assert_ne!(with.obj(treasure).zone, Zone::Battlefield, "sacrificed");
    assert_eq!(ids[1..].iter().filter(|&&l| tapped(&with, l)).count(), 3);
    run(&mut with, unasked);
    assert_eq!(counters(&with, j), 1);

    act(&mut g, Action::No);
    assert_eq!(g.obj(treasure).zone, Zone::Battlefield);
    run(&mut g, unasked);
    assert_eq!(counters(&g, j), 0);
}

#[test]
fn floating_artifact_mana_is_still_from_an_artifact() {
    let mine = ["Coin of Mastery", "Sol Ring", "Plains", "Plains"];
    let (mut g, ids) = bare(2, &mine);
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(ids[1], 5));
    assert_eq!(g.players[0].pool.len(), 2);
    act(&mut g, Action::TapForMana(ids[2], 0));
    let j = cast(&mut g, "Juggernaut");
    assert_eq!(counters(&g, j), 2);
}

// ---- Lux Artillery ----

#[test]
fn lux_artillery_gives_an_artifact_creature_spell_sunburst() {
    let lands = ["Plains", "Island", "Swamp", "Forest"];
    let mine: Vec<&str> = [&["Lux Artillery"][..], &lands].concat();
    let (mut g, _) = bare(2, &mine);
    let j = cast(&mut g, "Juggernaut");
    assert_eq!(counters(&g, j), 4);
    // With two, and converge of its own: each counts (CR 702.44d).
    let mine: Vec<&str> = [&["Lux Artillery", "Lux Artillery"][..], &lands].concat();
    let (mut g, _) = bare(2, &mine);
    let c = cast(&mut g, "Crystalline Crawler");
    assert_eq!(counters(&g, c), 12);
    // Not an artifact that isn't a creature, nor a creature that isn't an artifact.
    let (mut g, _) = bare(2, &["Lux Artillery", "Plains", "Forest", "Forest"]);
    let ring = cast(&mut g, "Sol Ring");
    assert_eq!((charges(&g, ring), counters(&g, ring)), (0, 0));
    g.objects[ring.0 as usize].tapped = true;
    let bears = cast(&mut g, "Grizzly Bears");
    assert_eq!(counters(&g, bears), 0);
}

/// Seat 0's Lux Artillery at a table of four, with `n` counters of three kinds among its artifacts and
/// creatures, and more on what doesn't count.
fn artillery(n: i32) -> Game {
    let mine = [
        "Lux Artillery",
        "Pentad Prism",
        "Grizzly Bears",
        "Druids' Repository",
    ];
    let (mut g, ids) = bare(4, &mine);
    let theirs = put(&mut g, 2, "Pentad Prism");
    g.objects[ids[1].0 as usize].kind_counters = 10;
    g.objects[ids[2].0 as usize].counters = n - 11;
    g.objects[ids[2].0 as usize].stun = 1;
    g.objects[ids[3].0 as usize].kind_counters = 50; // an enchantment
    g.objects[theirs.0 as usize].kind_counters = 50;
    g
}

#[test]
fn lux_artillery_fires_at_thirty_counters() {
    for (n, after) in [(29, [40, 40, 40, 40]), (30, [40, 30, 30, 30])] {
        let mut g = artillery(n);
        advance(&mut g, |g| g.turn == 4);
        assert_eq!(life(&g), after, "{n} counters");
    }
}

/// One counter of each other kind is the thirtieth.
#[test]
fn lux_artillery_counts_every_kind_of_counter() {
    type Set = fn(&mut bolt_core::game::Object);
    let kinds: [(&str, Set); 9] = [
        ("-1/-1", |o| o.counters = -1),
        ("lore", |o| o.lore = 1),
        ("quest", |o| o.quest = 1),
        ("time", |o| o.time_counters = 1),
        ("shield", |o| o.shield_counters = 1),
        ("finality", |o| o.finality = true),
        ("decayed", |o| o.decayed = true),
        ("flying", |o| o.keyword_counters = Keywords::FLYING),
        ("vigilance", |o| o.keyword_counters = Keywords::VIGILANCE),
    ];
    for (kind, set) in kinds {
        let mut g = artillery(29);
        let angel = put(&mut g, 0, "Serra Angel");
        set(&mut g.objects[angel.0 as usize]);
        advance(&mut g, |g| g.turn == 4);
        assert_eq!(life(&g), [40, 30, 30, 30], "{kind}");
    }
    // Loyalty and defense only while it's a creature or an artifact.
    let mut g = artillery(29);
    let walker = put(&mut g, 0, "Ugin, the Ineffable");
    g.objects[walker.0 as usize].loyalty = 4;
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(life(&g), [40; 4], "a planeswalker that is neither");
}

/// Gisa's "They gain decayed" puts no counter on them.
#[test]
fn lux_artillery_does_not_count_decayed_without_a_counter() {
    let mut g = artillery(29);
    put(&mut g, 0, "Gisa, Glorious Resurrector");
    for _ in 0..3 {
        put(&mut g, 0, "Swamp");
    }
    let lions = put(&mut g, 1, "Savannah Lions");
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    act(&mut g, Action::Target(Target::Object(lions)));
    run(&mut g, first);
    assert_eq!(g.obj(lions).zone, Zone::Exile);
    g.start_turn(7, 0);
    advance(&mut g, |g| g.turn == 8);
    let o = g.obj(lions);
    assert_eq!((o.zone, o.controller), (Zone::Battlefield, 0));
    assert!(o.gained_decayed);
    assert_eq!(life(&g), [40; 4]);
}

#[test]
fn lux_artillery_counts_again_as_it_resolves() {
    let mut g = artillery(30);
    advance(&mut g, |g| g.step == Step::End && !g.items.is_empty());
    let prism = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Pentad Prism")
        .unwrap();
    g.objects[prism.0 as usize].kind_counters = 0;
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(life(&g), [40; 4]);
}

// ---- Pentad Prism, Solar Array, Etched Oracle, Crystalline Crawler ----

/// Sunburst's charge counters are counters like any other (CR 614.1, 614.12).
#[test]
fn sunburst_charge_counters_are_doubled_and_halved() {
    for (whose, name, want) in [
        (0, "Doubling Season", 4),
        (0, "Vorinclex, Monstrous Raider", 4),
        (1, "Vorinclex, Monstrous Raider", 1),
        (1, "Doubling Season", 2),
        (0, "Hardened Scales", 2), // +1/+1 counters only
    ] {
        let (mut g, _) = bare(2, &["Plains", "Island"]);
        put(&mut g, whose, name);
        let prism = cast(&mut g, "Pentad Prism");
        assert_eq!(
            (charges(&g, prism), counters(&g, prism)),
            (want, 0),
            "{name} of {whose}"
        );
    }
}

#[test]
fn pentad_prism_stores_a_mana_for_each_color() {
    let (mut g, _) = bare(2, &["Plains", "Island"]);
    let prism = cast(&mut g, "Pentad Prism");
    assert_eq!((charges(&g, prism), counters(&g, prism)), (2, 0));
    // Its two counters pay {1}{G}, with no {T}.
    let bears = cast(&mut g, "Grizzly Bears");
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(charges(&g, prism), 0);
    assert!(!tapped(&g, prism));
}

#[test]
fn solar_array_gives_the_next_artifact_spell_sunburst() {
    // It pays for the Prism itself: white from the Plains, another color from the Array.
    let (mut g, _) = bare(2, &["Solar Array", "Plains"]);
    let prism = cast_most(&mut g, "Pentad Prism");
    assert_eq!(charges(&g, prism), 4, "two colors, sunburst twice");
    put(&mut g, 0, "Plains");
    g.objects[prism.0 as usize].kind_counters = 0; // nothing else to pay with
    let ring = cast(&mut g, "Sol Ring");
    assert_eq!(charges(&g, ring), 0, "only the next one");
    // Two Arrays: two instances more.
    let (mut g, _) = bare(2, &["Solar Array", "Solar Array"]);
    let prism = cast_most(&mut g, "Pentad Prism");
    assert_eq!(charges(&g, prism), 6);
}

#[test]
fn solar_array_waits_for_an_artifact_spell_until_the_turn_ends() {
    let (mut g, ids) = bare(2, &["Solar Array", "Forest"]);
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(ids[0], 4));
    let bears = cast(&mut g, "Grizzly Bears");
    assert_eq!(counters(&g, bears), 0, "not an artifact");
    let mut later = g.clone();
    put(&mut g, 0, "Plains");
    let ring = cast(&mut g, "Sol Ring");
    assert_eq!(
        charges(&g, ring),
        1,
        "not a creature: a charge counter for its color"
    );

    advance(&mut later, |g| {
        g.turn == 5 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    later.objects[ids[0].0 as usize].tapped = true;
    let ring = cast(&mut later, "Sol Ring");
    assert_eq!(charges(&later, ring), 0, "\"this turn\"");
}

#[test]
fn solar_array_gives_an_artifact_creature_plus_counters() {
    let mine = ["Solar Array", "Plains", "Island", "Wastes"];
    let (mut g, _) = bare(2, &mine);
    let j = cast_most(&mut g, "Juggernaut");
    assert_eq!((counters(&g, j), charges(&g, j)), (3, 0));
}

#[test]
fn etched_oracle_trades_four_counters_for_three_cards() {
    let mine = ["Plains", "Island", "Swamp", "Mountain", "Wastes"];
    let (mut g, _) = bare(4, &mine);
    let o = start(&mut g, "Etched Oracle", Action::Cast, most);
    run(&mut g, unasked);
    assert_eq!((g.power(o), g.toughness(o)), (4, 4));
    let before: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    act(&mut g, Action::Activate(o, 0));
    act(&mut g, Action::Target(Target::Player(2)));
    run(&mut g, unasked);
    let after: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    assert_eq!(after, [before[0], before[1], before[2] + 3, before[3]]);
    assert_eq!(g.obj(o).zone, Zone::Graveyard, "a 0/0 without them");
}

#[test]
fn etched_oracle_needs_four_counters() {
    let mine = ["Plains", "Island", "Swamp", "Wastes", "Wastes"];
    let (mut g, _) = bare(2, &mine);
    let o = start(&mut g, "Etched Oracle", Action::Cast, most);
    run(&mut g, unasked);
    assert_eq!(counters(&g, o), 3);
    assert!(!g.legal_actions().contains(&Action::Activate(o, 0)));
}

#[test]
fn crystalline_crawler_turns_counters_into_mana() {
    let (mut g, ids) = bare(2, &["Crystalline Crawler"]);
    let crawler = ids[0];
    let bears = hand(&mut g, 0, "Grizzly Bears");
    g.objects[crawler.0 as usize].counters = 1;
    g.objects[crawler.0 as usize].kind_counters = 2; // charge counters aren't what it removes
    assert!(!g.legal_actions().contains(&Action::Cast(bears)));
    act(&mut g, Action::Activate(crawler, 0));
    run(&mut g, unasked);
    assert_eq!(counters(&g, crawler), 2);
    assert!(tapped(&g, crawler), "its mana needs no {{T}}");
    act(&mut g, Action::Cast(bears));
    run(&mut g, unasked);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!((counters(&g, crawler), charges(&g, crawler)), (0, 2));
}

#[test]
fn crystalline_crawler_makes_one_floating_mana_at_a_time() {
    let (mut g, ids) = bare(2, &["Crystalline Crawler"]);
    g.manual_mana[0] = true;
    g.objects[ids[0].0 as usize].counters = 2;
    act(&mut g, Action::TapForMana(ids[0], 3));
    assert_eq!((g.players[0].pool.len(), counters(&g, ids[0])), (1, 1));
    act(&mut g, Action::TapForMana(ids[0], 0));
    assert_eq!((g.players[0].pool.len(), counters(&g, ids[0])), (2, 0));
    assert!(!tapped(&g, ids[0]));
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::TapForMana(..))));
}

// ---- protection ----

/// The objects offered as targets for `name` as seat 0 casts it, on a copy of the game.
fn targets_for(g: &Game, name: &str) -> Vec<ObjId> {
    let mut g = g.clone();
    let c = hand(&mut g, 0, name);
    if !g.legal_actions().contains(&Action::Cast(c)) {
        return Vec::new();
    }
    act(&mut g, Action::Cast(c));
    offered(&g)
}

fn offered(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

/// `aura` or an Equipment on `host`, put there directly.
fn attach(g: &mut Game, aura: ObjId, host: ObjId) {
    let zcc = g.obj(host).zcc;
    g.objects[aura.0 as usize].attached_to = Some((host, zcc));
}

/// Seat 0 attacks `q` with `attackers`; `block` is (blocker, attacker). Up to the second main phase.
fn fight(g: &mut Game, q: usize, attackers: &[ObjId], block: Option<(ObjId, ObjId)>) {
    declare(g, q, attackers);
    let mut block = block;
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(p) if p == q => match block.take() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

const FIVE_EACH: [&str; 10] = [
    "Plains", "Plains", "Swamp", "Swamp", "Swamp", "Mountain", "Mountain", "Forest", "Island", "Wastes",
];

#[test]
fn stonecoil_serpent_enters_with_x_counters() {
    let (mut g, _) = bare(2, &["Plains", "Island", "Wastes"]);
    let c = start(&mut g, "Stonecoil Serpent", |c| Action::CastX(c, 3), unasked);
    run(&mut g, unasked);
    assert_eq!((g.power(c), g.toughness(c)), (3, 3));
    let k = g.keywords(c);
    assert!(k.has(Keywords::REACH) && k.has(Keywords::TRAMPLE));
}

#[test]
fn protection_from_multicolored_stops_targeting_by_two_colors_or_more() {
    for seats in [2, 4] {
        let (mut g, _) = bare(seats, &FIVE_EACH);
        let q = seats - 2; // seat 2 of four; your own, of two
        let serpent = put(&mut g, q, "Stonecoil Serpent");
        g.objects[serpent.0 as usize].counters = 3;
        let lieutenant = put(&mut g, q, "Basri's Lieutenant");
        let bears = put(&mut g, q, "Grizzly Bears");
        assert_eq!(targets_for(&g, "Terminate"), vec![bears], "black and red");
        let mut mono = targets_for(&g, "Murder");
        mono.sort_unstable();
        assert_eq!(mono, vec![serpent, lieutenant, bears], "black only");
    }
}

#[test]
fn protection_from_multicolored_stops_damage_and_blocks() {
    // Seat 2's Serpent blocks a five-color 8/8 and isn't dealt damage by it.
    let (mut g, ids) = bare(4, &["Fusion Elemental", "Grizzly Bears"]);
    let serpent = put(&mut g, 2, "Stonecoil Serpent");
    g.objects[serpent.0 as usize].counters = 3;
    let mut other = g.clone();
    fight(&mut g, 2, &[ids[0]], Some((serpent, ids[0])));
    assert_eq!(g.obj(serpent).zone, Zone::Battlefield);
    assert_eq!(g.obj(serpent).damage, 0);
    assert_eq!(g.obj(ids[0]).damage, 3);
    // From a mono-colored creature it is.
    fight(&mut other, 2, &[ids[1]], Some((serpent, ids[1])));
    assert_eq!(other.obj(serpent).damage, 2);

    // Attacking, it can't be blocked by a multicolored creature.
    let (mut g, ids) = bare(4, &["Stonecoil Serpent"]);
    g.objects[ids[0].0 as usize].counters = 3;
    let fusion = put(&mut g, 2, "Fusion Elemental");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let courier = put(&mut g, 2, "Darksteel Citadel"); // not a creature
    declare(&mut g, 2, &[ids[0]]);
    advance(&mut g, |g| g.pending == Pending::DeclareBlockers(2));
    let blockers: Vec<ObjId> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, .. } => Some(blocker),
            _ => None,
        })
        .collect();
    assert_eq!(blockers, vec![bears], "not {fusion:?} or {courier:?}");
}

#[test]
fn a_multicolored_aura_or_equipment_comes_off() {
    let mine = [
        "Stonecoil Serpent",
        "Behemoth Sledge",
        "Unflinching Courage",
        "Bonesplitter",
    ];
    let (mut g, ids) = bare(2, &[]);
    let _ = ids;
    let ids: Vec<ObjId> = mine.iter().map(|m| put(&mut g, 0, m)).collect();
    g.objects[ids[0].0 as usize].counters = 3;
    for &x in &ids[1..] {
        attach(&mut g, x, ids[0]);
    }
    act(&mut g, Action::PassPriority);
    assert_eq!(g.obj(ids[1]).zone, Zone::Battlefield);
    assert_eq!(
        g.obj(ids[1]).attached_to,
        None,
        "Behemoth Sledge, green and white"
    );
    assert_eq!(
        g.obj(ids[2]).zone,
        Zone::Graveyard,
        "Unflinching Courage, green and white"
    );
    assert!(g.obj(ids[3]).attached_to.is_some(), "Bonesplitter is colorless");
    assert_eq!((g.power(ids[0]), g.toughness(ids[0])), (5, 3));
}

#[test]
fn a_multicolored_equipment_cant_be_attached() {
    let mut mine = vec!["Behemoth Sledge", "Stonecoil Serpent", "Grizzly Bears"];
    mine.extend(FIVE_EACH);
    let (mut g, ids) = bare(2, &["Wastes"]);
    let _ = ids;
    let ids: Vec<ObjId> = mine.iter().map(|m| put(&mut g, 0, m)).collect();
    g.objects[ids[1].0 as usize].counters = 3;
    act(&mut g, Action::Activate(ids[0], 0));
    assert_eq!(offered(&g), vec![ids[2]]);
}

#[test]
fn protection_doesnt_stop_destroying_all_creatures() {
    let (mut g, _) = bare(4, &FIVE_EACH);
    let theirs = put(&mut g, 2, "Teysa, Envoy of Ghosts");
    let lieutenant = put(&mut g, 2, "Basri's Lieutenant");
    start(&mut g, "Damnation", Action::Cast, first);
    run(&mut g, first);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(lieutenant).zone, Zone::Graveyard);
}

// ---- Basri's Lieutenant ----

#[test]
fn basris_lieutenant_puts_a_counter_and_makes_knights() {
    let (mut g, _) = bare(4, &["Plains", "Plains", "Plains", "Plains"]);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let c = start(&mut g, "Basri's Lieutenant", Action::Cast, unasked);
    let mut seen = Vec::new();
    run(&mut g, |g| {
        seen = offered(g);
        target(bears)(g)
    });
    seen.sort_unstable();
    let mut mine = vec![bears, lions, c];
    mine.sort_unstable();
    assert_eq!(seen, mine, "a creature you control");
    assert_eq!(counters(&g, bears), 1);
    // Without a counter, or another player's: nothing.
    g.objects[theirs.0 as usize].counters = 1;
    g.objects[theirs.0 as usize].damage = 9;
    g.objects[lions.0 as usize].damage = 9;
    act(&mut g, Action::PassPriority);
    run(&mut g, first);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(lions).zone, Zone::Graveyard);
    assert!(tokens(&g, 0, "Knight").is_empty());
}

#[test]
fn basris_lieutenant_sees_creatures_die_with_it() {
    // Each order of death: the Lieutenant before and after the Bears on the battlefield.
    for order in [
        ["Basri's Lieutenant", "Grizzly Bears", "Savannah Lions"],
        ["Savannah Lions", "Grizzly Bears", "Basri's Lieutenant"],
    ] {
        for wrath in [true, false] {
            let (mut g, _) = bare(4, &FIVE_EACH);
            for name in order {
                let c = put(&mut g, 0, name);
                if name != "Savannah Lions" {
                    g.objects[c.0 as usize].counters = 1;
                }
                if !wrath {
                    g.objects[c.0 as usize].damage = 9; // all at the next state-based check
                }
            }
            if wrath {
                start(&mut g, "Damnation", Action::Cast, first);
            } else {
                act(&mut g, Action::PassPriority);
            }
            run(&mut g, first);
            let knights = tokens(&g, 0, "Knight");
            assert_eq!(knights.len(), 2, "itself and the Bears: {order:?} {wrath}");
            assert_eq!((g.power(knights[0]), g.toughness(knights[0])), (2, 2));
            assert!(g.keywords(knights[0]).has(Keywords::VIGILANCE));
        }
    }
}

#[test]
fn a_copy_of_basris_lieutenant_sees_its_own_death() {
    let (mut g, _) = bare(2, &["Island", "Island", "Basri's Lieutenant"]);
    let original = g
        .creatures(0)
        .find(|&x| g.def_of(x).name == "Basri's Lieutenant")
        .unwrap();
    let image = start(&mut g, "Phantasmal Image", Action::Cast, first);
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Pick(original), Action::Target(obj(original))]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.def_of(image).name, "Basri's Lieutenant");
    g.objects[original.0 as usize].counters = 0;
    g.objects[image.0 as usize].counters = 1;
    g.objects[image.0 as usize].damage = 9;
    act(&mut g, Action::PassPriority);
    run(&mut g, first);
    assert_eq!(g.obj(image).zone, Zone::Graveyard);
    assert_eq!(
        tokens(&g, 0, "Knight").len(),
        2,
        "the original's trigger and its own"
    );
}

// ---- Eldritch Immunity ----

/// Mana for Eldritch Immunity's overload, Lightning Bolt and Blasphemous Act.
const IMMUNE: [&str; 9] = [
    "Wastes", "Wastes", "Wastes", "Wastes", "Wastes", "Mountain", "Mountain", "Mountain", "Mountain",
];

#[test]
fn eldritch_immunity_protects_one_creature_from_every_color_this_turn() {
    for seats in [2, 4] {
        let (mut g, _) = bare(seats, &IMMUNE);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let lions = put(&mut g, 0, "Savannah Lions");
        let theirs = put(&mut g, seats - 1, "Grizzly Bears");
        let pacifism = put(&mut g, seats - 1, "Pacifism");
        attach(&mut g, pacifism, bears);
        let axe = put(&mut g, 0, "Bonesplitter");
        attach(&mut g, axe, bears);
        assert!(targets_for(&g, "Eldritch Immunity").iter().all(|&x| x != theirs));

        start(&mut g, "Eldritch Immunity", Action::Cast, target(bears));
        run(&mut g, first);
        assert_eq!(g.obj(pacifism).zone, Zone::Graveyard, "white");
        assert!(g.obj(axe).attached_to.is_some(), "colorless");
        let bolt = targets_for(&g, "Lightning Bolt");
        assert!(!bolt.contains(&bears) && bolt.contains(&lions));
        // A colorless source still reaches it.
        let trike = put(&mut g, 0, "Triskelion");
        g.objects[trike.0 as usize].counters = 3;
        let mut shot = g.clone();
        act(&mut shot, Action::Activate(trike, 0));
        assert!(offered(&shot).contains(&bears));
        act(&mut shot, Action::Target(obj(bears)));
        run(&mut shot, first);
        assert_eq!(shot.obj(bears).damage, 1);

        // "Until end of turn".
        advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
        advance(&mut g, |g| {
            g.turn == 3 + seats as u32 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
        });
        assert!(targets_for(&g, "Lightning Bolt").contains(&bears));
    }
}

#[test]
fn eldritch_immunity_overloaded_protects_each_of_your_creatures() {
    let (mut g, _) = bare(4, &IMMUNE);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let lions = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Eldritch Immunity");
    act(&mut g, Action::CastAlternative(c));
    assert!(offered(&g).is_empty(), "it has no targets");
    run(&mut g, first);
    // Damage to each creature from a red source: none to yours, though it doesn't target.
    let late = put(&mut g, 0, "Grizzly Bears");
    for _ in 0..9 {
        put(&mut g, 0, "Mountain");
    }
    start(&mut g, "Blasphemous Act", Action::Cast, first);
    run(&mut g, first);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(lions).zone, Zone::Battlefield);
    assert_eq!((g.obj(bears).damage, g.obj(lions).damage), (0, 0));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(late).zone, Zone::Graveyard, "it came later");
}

// ---- Teysa, Envoy of Ghosts ----

#[test]
fn teysa_destroys_what_hits_you_and_makes_a_spirit() {
    let (mut g, ids) = bare(4, &["Grizzly Bears", "Grizzly Bears"]);
    put(&mut g, 2, "Teysa, Envoy of Ghosts");
    let mut other = g.clone();
    fight(&mut g, 2, &ids, None);
    assert_eq!(life(&g), [40, 40, 36, 40]);
    for &x in &ids {
        assert_eq!(g.obj(x).zone, Zone::Graveyard);
    }
    let spirits = tokens(&g, 2, "Spirit");
    assert_eq!(spirits.len(), 2, "one for each creature");
    assert_eq!((g.power(spirits[0]), g.toughness(spirits[0])), (1, 1));
    assert!(g.keywords(spirits[0]).has(Keywords::FLYING));
    assert_eq!(g.colors_of(spirits[0]), [true, false, true, false, false]);
    // Another player hit: nothing.
    fight(&mut other, 1, &ids, None);
    assert_eq!(life(&other), [40, 36, 40, 40]);
    assert!(tokens(&other, 2, "Spirit").is_empty());
    assert_eq!(other.obj(ids[0]).zone, Zone::Battlefield);
}

#[test]
fn teysa_makes_the_spirit_even_if_the_creature_is_gone() {
    let mut mine = vec!["Grizzly Bears"];
    mine.extend(FIVE_EACH);
    let (mut g, ids) = bare(2, &mine);
    put(&mut g, 1, "Teysa, Envoy of Ghosts");
    declare(&mut g, 1, &ids[..1]);
    advance(&mut g, |g| {
        !g.items.is_empty() && g.pending == Pending::Priority(0)
    });
    start(&mut g, "Murder", Action::Cast, target(ids[0]));
    run(&mut g, first);
    assert_eq!(g.obj(ids[0]).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 1, "Spirit").len(), 1);
}

#[test]
fn teysa_has_protection_from_creatures_and_nothing_else() {
    let mut mine = vec!["Mogg Fanatic", "Goblin Bombardment", "Grizzly Bears"];
    mine.extend(FIVE_EACH);
    let (mut g, ids) = bare(4, &mine);
    let teysa = put(&mut g, 2, "Teysa, Envoy of Ghosts");
    let mut fanatic = g.clone();
    act(&mut fanatic, Action::Activate(ids[0], 0));
    assert!(!offered(&fanatic).contains(&teysa), "a creature's ability");
    assert!(offered(&fanatic).contains(&ids[2]));
    assert!(targets_for(&g, "Murder").contains(&teysa));
    assert!(
        targets_for(&g, "Terminate").contains(&teysa),
        "multicolored is fine"
    );
    // An enchantment's damage gets through.
    let mut shot = g.clone();
    act(&mut shot, Action::Activate(ids[1], 0));
    while asking(&shot) {
        let l = shot.legal_actions();
        let a = [Action::Target(obj(teysa)), Action::Pick(ids[2])]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0]);
        act(&mut shot, a);
    }
    run(&mut shot, first);
    assert_eq!(shot.obj(teysa).damage, 1);
    // A creature's combat damage doesn't: she blocks the Bears.
    fight(&mut g, 2, &[ids[2]], Some((teysa, ids[2])));
    assert_eq!(g.obj(teysa).damage, 0);
    assert_eq!(g.obj(ids[2]).zone, Zone::Graveyard);

    // And creatures can't block her.
    let (mut g, ids) = bare(4, &["Teysa, Envoy of Ghosts"]);
    put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 2, "Juggernaut");
    fight(&mut g, 2, &ids, None);
    assert_eq!(life(&g), [40, 40, 36, 40]);
    let (mut g, ids) = bare(4, &["Teysa, Envoy of Ghosts"]);
    put(&mut g, 2, "Grizzly Bears");
    declare(&mut g, 2, &ids);
    for _ in 0..50 {
        if g.step == Step::Main2 {
            break;
        }
        assert!(!g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Block { .. })));
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
}

// ---- pieces for other lanes, on made-up cards ----

/// Radiant Flames' text: "Converge — This spell deals X damage to each creature, where X is the number
/// of colors of mana spent to cast this spell."
fn flames() -> CardDef {
    let burn = Effect::LaneW4cSunburst(W4cSunburstEffect::DamageEachCreaturePerColor);
    let mut d = CardDef::spell("Test Flames", "{2}{R}", false, Ability::new(vec![], vec![burn]));
    d.zones.w4c_sunburst.converge = true;
    d
}

#[test]
fn fewer_colors_can_be_chosen_for_a_converge_spell() {
    for seats in [2, 4] {
        let mine = ["Mountain", "Mountain", "Mountain", "Plains", "Island"];
        let (mut g, _) = bare_with(seats, &mine, Some(flames()));
        let bears = put(&mut g, 0, "Grizzly Bears"); // 2/2
        let theirs = put(&mut g, seats - 1, "Juggernaut"); // 5/3
        let sets = try_each_answer_def(&g, made_up());
        assert_eq!(sizes(&sets), [1, 2, 3], "from red only to red, white and blue");
        for (i, set) in sets.iter().enumerate() {
            let mut g = g.clone();
            start_made_up(&mut g, Action::Cast, |_| Action::Mode(i as u8));
            run(&mut g, unasked);
            let n = set.count_ones() as i32;
            let zone = |n, toughness| {
                if n < toughness {
                    Zone::Battlefield
                } else {
                    Zone::Graveyard
                }
            };
            assert_eq!(g.obj(bears).zone, zone(n, 2), "{n} damage");
            assert_eq!(g.obj(theirs).zone, zone(n, 3), "{n} damage");
        }
    }
}

#[test]
fn a_converge_spell_is_asked_about_when_only_fewer_colors_are_possible() {
    // Three colors is the most there can be, and what the engine counts; two and one are possible too.
    let mine = ["Mountain", "City of Brass", "City of Brass"];
    let (g, _) = bare_with(2, &mine, Some(flames()));
    let sets = try_each_answer_def(&g, made_up());
    assert_eq!(sets[0].count_ones(), 3, "the automatic payment has the most");
    assert_eq!(sizes(&sets), [1, 2, 3]);
    assert!(sets.contains(&R));
}

#[test]
fn a_converge_spell_isnt_asked_about_with_one_color_available() {
    let (mut g, _) = bare_with(2, &["Mountain"; 6], Some(flames()));
    let c = start_made_up(&mut g, Action::Cast, unasked);
    assert_eq!(spent(&g, c), R);
}

/// The whole of what was spent on the spell `c` on the stack.
fn total(g: &Game, c: ObjId) -> u32 {
    g.w4c_sunburst_spent_on(c, false).expect("recorded").total
}

/// "Enters with a number of +1/+1 counters on it equal to the amount of mana spent to cast it": what's
/// spent is kept for it as it enters.
fn thrifty(cost: &str) -> CardDef {
    let mut d = CardDef::creature("Test Hydra", cost, 3, 3, Keywords::NONE);
    d.types.artifact = true; // for Chief Engineer
    d.zones.w4c_sunburst.counts_mana_spent = true;
    d
}

#[test]
fn the_total_counts_x_and_commander_tax() {
    let (mut g, _) = bare_with(4, &["Forest"; 12], Some(thrifty("{X}{G}")));
    let c = g.commanders[0].expect("the made-up commander");
    for (i, x) in [(0, 2), (1, 3)] {
        act(&mut g, Action::CastX(c, x));
        assert!(!asking(&g), "{:?}", g.decision);
        assert_eq!(total(&g, c), 1 + x as u32 + 2 * i, "cast {i} times before");
        run(&mut g, unasked);
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
        let entered = g.w4c_sunburst_spent_on(c, true).expect("as it entered");
        assert_eq!(entered.total, 1 + x as u32 + 2 * i);
        g.objects[c.0 as usize].damage = 9;
        act(&mut g, Action::PassPriority);
        run(&mut g, |g| {
            if g.legal_actions().contains(&Action::Yes) {
                Action::Yes // to the command zone
            } else {
                first(g)
            }
        });
        assert_eq!(g.obj(c).zone, Zone::Command);
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.pending == Pending::Priority(0) && g.items.is_empty()
        });
    }
}

#[test]
fn the_total_leaves_out_convoke_and_life() {
    // {3}{G} from Chief Engineer, Bears and two Forests: two mana.
    let mine = ["Chief Engineer", "Grizzly Bears", "Forest", "Forest"];
    let (mut g, _) = bare_with(2, &mine, Some(thrifty("{3}{G}")));
    let c = start_made_up(&mut g, Action::Cast, unasked);
    assert_eq!(total(&g, c), 2);
    // Dismember {1}{B/P}{B/P} with 4 life.
    let (mut g, ids) = bare(2, &["Grizzly Bears", "Lux Artillery", "Plains"]);
    let c = start(&mut g, "Dismember", Action::CastAlternative, target(ids[0]));
    assert_eq!(total(&g, c), 1);
    // K'rrik: {B}{B} with 4 life.
    let mine = ["K'rrik, Son of Yawgmoth", "Forest", "Forest"];
    let (mut g, _) = bare_with(2, &mine, Some(thrifty("{1}{B}{B}{G}")));
    let c = start_made_up(&mut g, Action::Cast, unasked);
    assert_eq!(g.players[0].life, 36);
    assert_eq!(total(&g, c), 2);
    // Free.
    let (mut g, _) = bare_with(2, &["Omniscience"], Some(thrifty("{3}{G}")));
    let c = start_made_up(&mut g, Action::Cast, unasked);
    assert_eq!(total(&g, c), 0);
}

#[test]
fn the_total_counts_mana_of_every_kind() {
    // Through a Signet: {3}{G} is four mana, though five were made.
    let mine = ["Izzet Signet", "Forest", "Forest", "Forest"];
    let (mut g, _) = bare_with(2, &mine, Some(thrifty("{3}{G}")));
    let c = start_made_up(&mut g, Action::Cast, unasked);
    assert_eq!(total(&g, c), 4);
    // Somberwald Sage's three, for creature spells only, and a Forest.
    let (mut g, ids) = bare_with(2, &["Somberwald Sage", "Forest"], Some(thrifty("{3}{G}")));
    act(&mut g, Action::Activate(ids[0], 4));
    run(&mut g, first);
    let c = start_made_up(&mut g, Action::Cast, unasked);
    assert_eq!(total(&g, c), 4);
    assert_eq!(spent(&g, c), G);
}

/// "For each mana from a Desert spent to cast this spell": what's counted.
fn prospecting() -> CardDef {
    let mut d = CardDef::spell(
        "Test Prospecting",
        "{X}{R}{R}",
        false,
        Ability::new(vec![], vec![]),
    );
    d.zones.w4c_sunburst.counts_desert_mana = true;
    d
}

fn from_deserts(g: &Game, c: ObjId) -> u32 {
    g.w4c_sunburst_spent_on(c, false).expect("recorded").desert
}

#[test]
fn mana_from_deserts_is_counted() {
    // Everything is needed: nothing to ask.
    let mine = [
        "Desert of the Fervent",
        "Mountain",
        "Scavenger Grounds",
        "Mountain",
    ];
    let (mut g, _) = bare_with(2, &mine, Some(prospecting()));
    let c = start_made_up(&mut g, |c| Action::CastX(c, 2), unasked);
    assert_eq!(from_deserts(&g, c), 2);
    // Floating mana is still from a Desert.
    let (mut g, ids) = bare_with(2, &mine, Some(prospecting()));
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(ids[2], 5));
    act(&mut g, Action::TapForMana(ids[1], 3));
    let c = start_made_up(&mut g, |c| Action::CastX(c, 2), unasked);
    assert_eq!(from_deserts(&g, c), 2);
}

#[test]
fn the_caster_is_asked_about_deserts_that_would_be_left_out() {
    // {R}{R} from three Mountains or a red Desert, which comes last.
    let mine = ["Mountain", "Mountain", "Mountain", "Desert of the Fervent"];
    for seats in [2, 4] {
        let (mut g, ids) = bare_with(seats, &mine, Some(prospecting()));
        let c = g.add_card(0, made_up(), Zone::Hand);
        act(&mut g, Action::CastX(c, 0));
        let want = W4cSunburstAsk::Deserts {
            chosen: vec![],
            options: vec![ids[3]],
        };
        assert_eq!(ask(&g), Some(want));
        assert_eq!(g.legal_actions(), vec![Action::Pick(ids[3]), Action::No]);
        let mut with = g.clone();
        act(&mut with, Action::Pick(ids[3]));
        assert!(ask(&with).is_none());
        assert!(tapped(&with, ids[3]));
        assert_eq!((from_deserts(&with, c), total(&with, c)), (1, 2));
        act(&mut g, Action::No);
        assert!(!tapped(&g, ids[3]));
        assert_eq!((from_deserts(&g, c), total(&g, c)), (0, 2));
    }
}

// ---- other games ----

/// Every hook is behind the lane's flag, and with it set a spell that counts nothing is paid for with
/// the same permanents.
#[test]
fn other_spells_are_paid_for_as_before() {
    let mine = [
        "Plains",
        "Island",
        "Swamp",
        "Mountain",
        "Forest",
        "Command Tower",
        "Sol Ring",
        "Izzet Signet",
        "Forest",
        "City of Brass",
    ];
    for name in [
        "Grizzly Bears",
        "Raffine, Scheming Seer",
        "Solemn Simulacrum",
        "Sol Ring",
    ] {
        let paid = |other: &str| {
            let (mut g, ids) = bare(2, &mine);
            g.add_card(1, cid(other), Zone::Graveyard);
            assert_eq!(g.w4c_sunburst.on, other == "Lux Artillery");
            let c = start(&mut g, name, Action::Cast, first);
            assert_eq!(g.w4c_sunburst.spent.is_empty(), !g.w4c_sunburst.on);
            let taps: Vec<bool> = ids.iter().map(|&x| tapped(&g, x)).collect();
            run(&mut g, first);
            (taps, life(&g), g.colors_spent(c), g.obj(c).counters)
        };
        assert_eq!(paid("Mind Stone"), paid("Lux Artillery"), "{name}");
    }
}
