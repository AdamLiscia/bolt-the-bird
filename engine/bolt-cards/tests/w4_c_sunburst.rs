//! Push 4 core, lane "sunburst": the mana spent on a spell (bolt-core's game/w4c_sunburst.rs).
//! Scripts in src/scripts/w4_c_sunburst.rs. Helpers copied from tests/w3_s18.rs.

mod common;

use bolt_cards::set;
use bolt_core::game::w4c_sunburst::W4cSunburstAsk;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Target, Zone};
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
    g.multi_combat = n > 2;
    let ids = mine.iter().map(|m| put(&mut g, 0, m)).collect();
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    (g, ids)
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
    // CR 702.44b, 707.10, and the converge rulings: the original's count isn't copied.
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
    let c = start(&mut g, "Crystalline Crawler", Action::Cast, first);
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
    let c = start(&mut g, "Steel Hellkite", Action::Cast, unasked);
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

#[test]
fn the_caster_chooses_which_colors_to_spend() {
    for seats in [2, 4] {
        let (mut g, lands) = bare(seats, &MANY);
        let c = hand(&mut g, 0, "Crystalline Crawler");
        act(&mut g, Action::Cast(c));
        assert!(matches!(g.pending, Pending::Decide(0)), "{:?}", g.pending);
        let sets = color_sets(&g);
        let auto = *sets.last().unwrap();
        assert!(
            auto.count_ones() < 4,
            "it's asked only if the engine would spend fewer"
        );
        assert_eq!(sets[0].count_ones(), 4, "most colors first: {sets:?}");
        assert!(sets[..sets.len() - 1]
            .iter()
            .all(|s| s.count_ones() > auto.count_ones()));
        let legal = g.legal_actions();
        assert_eq!(legal.len(), sets.len());
        for (i, &set) in sets.iter().enumerate() {
            assert_eq!(legal[i], Action::Mode(i as u8));
            let mut g = g.clone();
            act(&mut g, legal[i]);
            assert_eq!(spent(&g, c), set, "exactly the colors chosen");
            assert_eq!(lands.iter().filter(|&&l| tapped(&g, l)).count(), 4);
            run(&mut g, unasked);
            assert_eq!(counters(&g, c), set.count_ones() as i32);
        }
    }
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
        assert!(sets[0].count_ones() == 2 && sets[0] & W != 0, "{sets:?}");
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
        assert_eq!(color_sets(g)[0], W | U | B | R);
        Action::Mode(0)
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
    let prism = cast(&mut g, "Pentad Prism");
    assert_eq!(charges(&g, prism), 4, "two colors, sunburst twice");
    put(&mut g, 0, "Plains");
    g.objects[prism.0 as usize].kind_counters = 0; // nothing else to pay with
    let ring = cast(&mut g, "Sol Ring");
    assert_eq!(charges(&g, ring), 0, "only the next one");
    // Two Arrays: two instances more.
    let (mut g, _) = bare(2, &["Solar Array", "Solar Array"]);
    let prism = cast(&mut g, "Pentad Prism");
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
    let j = cast(&mut g, "Juggernaut");
    assert_eq!((counters(&g, j), charges(&g, j)), (3, 0));
}

#[test]
fn etched_oracle_trades_four_counters_for_three_cards() {
    let mine = ["Plains", "Island", "Swamp", "Mountain", "Wastes"];
    let (mut g, _) = bare(4, &mine);
    let o = start(&mut g, "Etched Oracle", Action::Cast, first); // the most colors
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
    let o = start(&mut g, "Etched Oracle", Action::Cast, first);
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
