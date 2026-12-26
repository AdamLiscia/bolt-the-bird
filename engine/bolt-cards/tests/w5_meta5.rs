//! Cards push 5, lane meta5: the cards core lane meta5's pieces unlock (src/scripts/w5_meta5.rs).
//! Helpers copied from tests/w5_std1.rs (handoff/push4/test_helpers.rs).
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with `k` of each basic land and an empty hand. Every priority stop is
/// visible.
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
    for p in 0..n {
        for c in g.players[p].hand.clone() {
            g.move_card(c, Zone::Library);
        }
    }
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// Player 0 with exactly these lands (no others), two seats unless `n`.
fn with_lands(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for l in lands {
        put(&mut g, 0, l);
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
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

/// Answers with the first of `want` that's legal (else the first legal action).
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn obj(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn player(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

/// The objects offered as targets now.
fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

fn cast(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Declares the attackers (at seat 1) and stops with the attack triggers waiting.
fn attack(g: &mut Game, who: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, 1)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn bottom(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    g.players[p].library[..n].to_vec()
}

// ---- look at the top X ----

#[test]
fn consult_the_star_charts_takes_one_of_x_rest_bottom() {
    let mut g = with_lands(2, &["Island", "Island", "Island"]);
    let cards: Vec<ObjId> = ["Mountain", "Forest", "Swamp", "Sol Ring"]
        .iter()
        .map(|n| top(&mut g, 0, n))
        .collect();
    let c = hand(&mut g, 0, "Consult the Star Charts");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::LookPick { .. })));
    // X = 3 lands: the top three, and one must be taken.
    let l = g.legal_actions();
    assert_eq!(l.len(), 3, "{l:?}");
    assert!(!l.contains(&Action::No));
    assert!(
        !l.contains(&Action::Pick(cards[0])),
        "the fourth card from the top isn't looked at"
    );
    act(&mut g, Action::Pick(cards[2]));
    run(&mut g, first);
    assert_eq!(zone(&g, cards[2]), Zone::Hand);
    let mut b = bottom(&g, 0, 2);
    b.sort();
    let mut want = vec![cards[1], cards[3]];
    want.sort();
    assert_eq!(b, want);
    assert_eq!(*g.players[0].library.last().unwrap(), cards[0]);
}

#[test]
fn consult_the_star_charts_kicked_takes_two() {
    let mut g = with_lands(2, &["Island", "Island", "Island", "Island", "Island"]);
    let cards: Vec<ObjId> = ["Mountain", "Forest", "Swamp", "Sol Ring", "Opt", "Island"]
        .iter()
        .map(|n| top(&mut g, 0, n))
        .collect();
    let c = hand(&mut g, 0, "Consult the Star Charts");
    act(&mut g, Action::CastKicked(c));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::LookPick { .. })));
    assert_eq!(g.legal_actions().len(), 5);
    act(&mut g, Action::Pick(cards[5]));
    assert!(
        matches!(g.decision, Some(Decision::LookPick { .. })),
        "a second pick"
    );
    assert!(!g.legal_actions().contains(&Action::No));
    act(&mut g, Action::Pick(cards[4]));
    run(&mut g, first);
    assert_eq!(zone(&g, cards[5]), Zone::Hand);
    assert_eq!(zone(&g, cards[4]), Zone::Hand);
    assert_eq!(*g.players[0].library.last().unwrap(), cards[0]);
    let b = bottom(&g, 0, 3);
    for c in &cards[1..4] {
        assert!(b.contains(c));
    }
}

#[test]
fn fomori_vault_looks_at_x_artifacts() {
    let mut g = with_lands(2, &["Island", "Island", "Island"]);
    let vault = put(&mut g, 0, "Fomori Vault");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Arcane Signet");
    let cards: Vec<ObjId> = ["Mountain", "Forest", "Swamp"]
        .iter()
        .map(|n| top(&mut g, 0, n))
        .collect();
    let fodder = hand(&mut g, 0, "Opt");
    act(&mut g, Action::ActivateWith(vault, 0, fodder));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::LookPick { .. })));
    assert_eq!(zone(&g, fodder), Zone::Graveyard);
    let l = g.legal_actions();
    assert_eq!(l.len(), 2, "two artifacts: the top two");
    act(&mut g, Action::Pick(cards[1]));
    run(&mut g, first);
    assert_eq!(zone(&g, cards[1]), Zone::Hand);
    assert_eq!(bottom(&g, 0, 1), vec![cards[2]]);
    assert_eq!(*g.players[0].library.last().unwrap(), cards[0]);
}

#[test]
fn flow_state_one_or_two() {
    for both in [false, true] {
        let mut g = with_lands(2, &["Island", "Island"]);
        graveyard(&mut g, 0, "Lightning Bolt");
        if both {
            graveyard(&mut g, 0, "Divination");
        }
        let cards: Vec<ObjId> = ["Mountain", "Forest", "Swamp"]
            .iter()
            .map(|n| top(&mut g, 0, n))
            .collect();
        let c = hand(&mut g, 0, "Flow State");
        act(&mut g, Action::Cast(c));
        advance(&mut g, |g| matches!(g.decision, Some(Decision::LookPick { .. })));
        act(&mut g, Action::Pick(cards[2]));
        if both {
            assert!(matches!(g.decision, Some(Decision::LookPick { .. })));
            act(&mut g, Action::Pick(cards[1]));
        }
        run(&mut g, first);
        assert_eq!(zone(&g, cards[2]), Zone::Hand);
        assert_eq!(zone(&g, cards[1]) == Zone::Hand, both);
        assert_eq!(hand_len(&g, 0), if both { 2 } else { 1 });
    }
}

// ---- branches ----

#[test]
fn torch_the_tower_plain_and_bargained() {
    let mut g = with_lands(2, &["Mountain", "Mountain"]);
    let elf = put(&mut g, 1, "Elvish Warrior");
    let c = hand(&mut g, 0, "Torch the Tower");
    cast(&mut g, c, prefer(vec![obj(elf)]));
    assert_eq!(zone(&g, elf), Zone::Battlefield, "2 damage to a 2/3");
    assert_eq!(g.objects[elf.0 as usize].damage, 2);

    let mut g = with_lands(2, &["Mountain", "Mountain"]);
    let elf = put(&mut g, 1, "Elvish Warrior");
    let ring = put(&mut g, 0, "Sol Ring");
    let library = g.players[0].library.len();
    let c = hand(&mut g, 0, "Torch the Tower");
    act(&mut g, Action::CastWith(c, ring));
    run(&mut g, prefer(vec![obj(elf)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard, "bargained");
    assert_eq!(
        zone(&g, elf),
        Zone::Exile,
        "3 damage, and exiled instead of dying"
    );
    assert_eq!(g.players[0].library.len(), library);
}

#[test]
fn violent_urge_double_strike_with_delirium() {
    for delirium in [false, true] {
        let mut g = with_lands(2, &["Mountain"]);
        let bear = put(&mut g, 0, "Grizzly Bears");
        if delirium {
            for n in ["Forest", "Grizzly Bears", "Sol Ring", "Lightning Bolt"] {
                graveyard(&mut g, 0, n);
            }
        }
        let c = hand(&mut g, 0, "Violent Urge");
        cast(&mut g, c, prefer(vec![obj(bear)]));
        assert_eq!(g.power(bear), 3);
        assert!(g.keywords(bear).has(Keywords::FIRST_STRIKE));
        assert_eq!(g.keywords(bear).has(Keywords::DOUBLE_STRIKE), delirium);
    }
}

#[test]
fn boomerang_basics_draws_only_for_your_permanent_four_seats() {
    let mut g = with_lands(4, &["Island", "Island"]);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Boomerang Basics");
    cast(&mut g, c, prefer(vec![obj(mine)]));
    assert_eq!(zone(&g, mine), Zone::Hand);
    assert_eq!(hand_len(&g, 0), 2, "the Bears and a card");
    let c = hand(&mut g, 0, "Boomerang Basics");
    cast(&mut g, c, prefer(vec![obj(theirs)]));
    assert_eq!(zone(&g, theirs), Zone::Hand);
    assert!(g.players[2].hand.contains(&theirs));
    assert_eq!(hand_len(&g, 0), 2, "no card for an opponent's permanent");
}

#[test]
fn quag_feast_destroys_if_mana_value_at_most_graveyard() {
    for extra in [false, true] {
        let mut g = with_lands(2, &["Swamp", "Swamp"]);
        let tribe = put(&mut g, 1, "Llanowar Tribe");
        if extra {
            graveyard(&mut g, 0, "Opt");
        }
        let c = hand(&mut g, 0, "Quag Feast");
        cast(&mut g, c, prefer(vec![obj(tribe)]));
        // Mill two: 2 (or 3) cards, Quag Feast still on the stack; Llanowar Tribe is mana value 3.
        assert_eq!(zone(&g, tribe) == Zone::Graveyard, extra);
    }
}

#[test]
fn quag_feast_targets_creatures_planeswalkers_and_vehicles_only() {
    let mut g = with_lands(2, &["Swamp", "Swamp"]);
    let jace = put(&mut g, 1, "Jace, the Mind Sculptor");
    let copter = put(&mut g, 1, "Smuggler's Copter");
    let stone = put(&mut g, 1, "Mind Stone");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Quag Feast");
    act(&mut g, Action::Cast(c));
    let t = object_targets(&g);
    assert!(t.contains(&jace), "a planeswalker: {t:?}");
    assert!(t.contains(&copter), "an uncrewed Vehicle");
    assert!(t.contains(&bear));
    assert!(!t.contains(&stone), "a non-Vehicle artifact isn't a legal target");
}

#[test]
fn cut_propulsion_twice_with_flying() {
    let mut g = with_lands(
        2,
        &[
            "Mountain", "Mountain", "Mountain", "Mountain", "Mountain", "Mountain",
        ],
    );
    let falcon = put(&mut g, 1, "Rustwing Falcon");
    let guard = put(&mut g, 1, "Maritime Guard");
    let c = hand(&mut g, 0, "Cut Propulsion");
    cast(&mut g, c, prefer(vec![obj(falcon)]));
    assert_eq!(zone(&g, falcon), Zone::Graveyard, "a 1/2 flyer deals itself 2");
    let c = hand(&mut g, 0, "Cut Propulsion");
    cast(&mut g, c, prefer(vec![obj(guard)]));
    assert_eq!(zone(&g, guard), Zone::Battlefield);
    assert_eq!(g.objects[guard.0 as usize].damage, 1, "a 1/3 deals itself 1");
}

#[test]
fn the_misty_mountains_cold_sacrifices_for_a_dragon() {
    for more in [false, true] {
        let mut g = with_lands(2, &[]);
        for _ in 0..12 {
            put(&mut g, 0, "Mountain");
        }
        if more {
            // Three other copies' chapter I make three Treasures (each keeps its Saga: 1, 2, 3).
            for _ in 0..3 {
                let s = hand(&mut g, 0, "The Misty Mountains Cold");
                cast(&mut g, s, first);
            }
            assert_eq!(tokens(&g, 0, "Treasure").len(), 3);
            assert!(tokens(&g, 0, "Dragon").is_empty());
        }
        let saga = hand(&mut g, 0, "The Misty Mountains Cold");
        cast(&mut g, saga, first);
        if more {
            assert_eq!(zone(&g, saga), Zone::Graveyard, "four Treasures: sacrificed");
            let dragons = tokens(&g, 0, "Dragon");
            assert_eq!(dragons.len(), 1);
            assert_eq!((g.power(dragons[0]), g.toughness(dragons[0])), (6, 6));
            assert!(g.keywords(dragons[0]).has(Keywords::FLYING));
            assert_eq!(tokens(&g, 0, "Treasure").len(), 4);
        } else {
            assert_eq!(zone(&g, saga), Zone::Battlefield);
            assert!(tokens(&g, 0, "Dragon").is_empty());
            assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
        }
    }
}

#[test]
fn raven_eagle_clue_only_for_a_creature_card() {
    let mut g = with_lands(2, &["Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp"]);
    let bear = graveyard(&mut g, 1, "Grizzly Bears");
    let land = graveyard(&mut g, 1, "Forest");
    let c = hand(&mut g, 0, "Raven Eagle");
    cast(&mut g, c, prefer(vec![obj(bear)]));
    assert_eq!(zone(&g, bear), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    let c = hand(&mut g, 0, "Raven Eagle");
    cast(&mut g, c, prefer(vec![obj(land)]));
    assert_eq!(zone(&g, land), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1, "no Clue for a land card");
}

#[test]
fn raven_eagle_second_draw_drains_each_opponent_four_seats() {
    let mut g = with_lands(4, &["Island", "Island", "Island"]);
    put(&mut g, 0, "Raven Eagle");
    let c = hand(&mut g, 0, "Divination");
    cast(&mut g, c, first);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
}

#[test]
fn emergency_eject_lander_for_its_controller_four_seats() {
    let mut g = with_lands(4, &["Plains", "Plains", "Plains"]);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Emergency Eject");
    cast(&mut g, c, prefer(vec![obj(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    for p in 0..4 {
        assert_eq!(tokens(&g, p, "Lander").len(), usize::from(p == 2), "seat {p}");
    }
}

// ---- counts ----

#[test]
fn tribal_flames_deals_domain_four_seats() {
    let mut g = with_lands(4, &["Mountain", "Island", "Swamp", "Mountain"]);
    let c = hand(&mut g, 0, "Tribal Flames");
    cast(&mut g, c, prefer(vec![player(2)]));
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
}

#[test]
fn territorial_kavu_domain_and_loot() {
    let mut g = with_lands(2, &["Mountain", "Forest", "Plains"]);
    let kavu = put(&mut g, 0, "Territorial Kavu");
    assert_eq!((g.power(kavu), g.toughness(kavu)), (3, 3));
    put(&mut g, 0, "Island");
    assert_eq!(g.power(kavu), 4);
    let card = hand(&mut g, 0, "Opt");
    attack(&mut g, &[kavu]);
    run(&mut g, prefer(vec![Action::Mode(0), Action::Discard(card)]));
    assert_eq!(zone(&g, card), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), 1, "discarded one, drew one");
}

#[test]
fn territorial_kavu_exiles_a_graveyard_card() {
    let mut g = with_lands(2, &["Mountain"]);
    let kavu = put(&mut g, 0, "Territorial Kavu");
    let dead = graveyard(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[kavu]);
    run(&mut g, prefer(vec![Action::Mode(1), obj(dead)]));
    assert_eq!(zone(&g, dead), Zone::Exile);
}

#[test]
fn seasoned_pyromancer_elementals_for_nonland_discards() {
    let mut g = with_lands(2, &["Mountain", "Mountain", "Mountain"]);
    let land = hand(&mut g, 0, "Forest");
    let spell = hand(&mut g, 0, "Opt");
    let c = hand(&mut g, 0, "Seasoned Pyromancer");
    cast(
        &mut g,
        c,
        prefer(vec![Action::Discard(land), Action::Discard(spell)]),
    );
    assert_eq!(zone(&g, land), Zone::Graveyard);
    assert_eq!(zone(&g, spell), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), 2);
    let e = tokens(&g, 0, "Elemental");
    assert_eq!(e.len(), 1, "one nonland card discarded");
    assert_eq!((g.power(e[0]), g.toughness(e[0])), (1, 1));
}

#[test]
fn seasoned_pyromancer_with_one_card_in_hand_and_from_graveyard() {
    let mut g = with_lands(2, &["Mountain", "Mountain", "Mountain", "Mountain", "Mountain"]);
    let spell = hand(&mut g, 0, "Opt");
    let c = hand(&mut g, 0, "Seasoned Pyromancer");
    cast(&mut g, c, first);
    assert_eq!(zone(&g, spell), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Elemental").len(), 1);
    assert_eq!(hand_len(&g, 0), 2);

    let mut g = with_lands(2, &["Mountain", "Mountain", "Mountain", "Mountain", "Mountain"]);
    let p = graveyard(&mut g, 0, "Seasoned Pyromancer");
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, p), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Elemental").len(), 2);
}

#[test]
fn obsessive_pursuit_counters_per_sacrifice_and_lifelink_at_three() {
    let mut g = with_lands(2, &["Swamp", "Swamp", "Swamp", "Swamp", "Swamp"]);
    let c = hand(&mut g, 0, "Obsessive Pursuit");
    cast(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    assert_eq!(life(&g)[0], 39);
    let bear = put(&mut g, 0, "Grizzly Bears");
    for _ in 0..3 {
        let stone = put(&mut g, 0, "Mind Stone");
        act(&mut g, Action::Activate(stone, 0));
        run(&mut g, first);
        assert_eq!(zone(&g, stone), Zone::Graveyard);
    }
    attack(&mut g, &[bear]);
    run(&mut g, prefer(vec![obj(bear)]));
    assert_eq!(counters(&g, bear), 3);
    assert!(g.keywords(bear).has(Keywords::LIFELINK));
}

#[test]
fn obsessive_pursuit_no_lifelink_below_three() {
    let mut g = with_lands(2, &["Swamp", "Swamp"]);
    put(&mut g, 0, "Obsessive Pursuit");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let stone = put(&mut g, 0, "Mind Stone");
    act(&mut g, Action::Activate(stone, 0));
    run(&mut g, first);
    attack(&mut g, &[bear]);
    run(&mut g, prefer(vec![obj(bear)]));
    assert_eq!(counters(&g, bear), 1);
    assert!(!g.keywords(bear).has(Keywords::LIFELINK));
}

#[test]
fn dark_matter_manipulator_per_seven_cards() {
    let mut g = with_lands(2, &[]);
    let m = put(&mut g, 0, "Dark Matter Manipulator");
    for _ in 0..13 {
        graveyard(&mut g, 0, "Plains");
    }
    assert_eq!(g.power(m), 3);
    graveyard(&mut g, 0, "Plains");
    assert_eq!((g.power(m), g.toughness(m)), (5, 2));
}

#[test]
fn dark_matter_manipulator_mills_three() {
    let mut g = with_lands(2, &["Swamp"]);
    let c = hand(&mut g, 0, "Dark Matter Manipulator");
    cast(&mut g, c, first);
    assert_eq!(g.players[0].graveyard.len(), 3);
}

#[test]
fn mathemagics_draws_two_to_the_x_four_seats() {
    let mut g = with_lands(4, &["Island", "Island", "Island", "Island", "Island", "Island"]);
    let c = hand(&mut g, 0, "Mathemagics");
    let before = hand_len(&g, 2);
    act(&mut g, Action::CastX(c, 2));
    run(&mut g, prefer(vec![player(2)]));
    assert_eq!(hand_len(&g, 2), before + 4);
    assert_eq!(hand_len(&g, 0), 0);
}

#[test]
fn cruel_calculations_counts_cards_milled_from_the_target_four_seats() {
    let mut g = with_lands(
        4,
        &[
            "Island", "Island", "Island", "Island", "Island", "Island", "Island",
        ],
    );
    // Both copies are in the game first (in a real game the deck is there from the start).
    let calc = [
        hand(&mut g, 0, "Cruel Calculations"),
        hand(&mut g, 0, "Cruel Calculations"),
    ];
    let scour = hand(&mut g, 0, "Thought Scour");
    cast(&mut g, scour, prefer(vec![player(2)]));
    assert_eq!(g.players[2].graveyard.len(), 2);
    let drawn = hand_len(&g, 0);
    cast(&mut g, calc[0], prefer(vec![player(2)]));
    assert_eq!(hand_len(&g, 0), drawn - 1 + 2);
    // Seat 1 milled nothing this turn.
    let before = hand_len(&g, 0);
    cast(&mut g, calc[1], prefer(vec![player(1)]));
    assert_eq!(hand_len(&g, 0), before - 1);
}

#[test]
fn kutzils_flanker_counters_for_creatures_that_left() {
    let mut g = with_lands(2, &["Island", "Island", "Plains", "Plains", "Plains"]);
    let k = hand(&mut g, 0, "Kutzil's Flanker");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Memnite");
    for x in [a, b] {
        let c = hand(&mut g, 0, "Boomerang Basics");
        cast(&mut g, c, prefer(vec![obj(x)]));
    }
    cast(&mut g, k, prefer(vec![Action::Mode(0)]));
    assert_eq!(counters(&g, k), 2);
}

#[test]
fn kutzils_flanker_counts_a_crewed_vehicle_that_left() {
    let mut g = with_lands(2, &["Island", "Plains", "Plains", "Plains"]);
    let k = hand(&mut g, 0, "Kutzil's Flanker");
    let copter = put(&mut g, 0, "Smuggler's Copter");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(copter, 0, bears));
    run(&mut g, first);
    assert!(g.types_of(copter).creature, "crewed");
    let c = hand(&mut g, 0, "Boomerang Basics");
    cast(&mut g, c, prefer(vec![obj(copter)]));
    assert_eq!(zone(&g, copter), Zone::Hand);
    // A creature as it last existed on the battlefield, though only an artifact in hand.
    cast(&mut g, k, prefer(vec![Action::Mode(0)]));
    assert_eq!(counters(&g, k), 1);
}

#[test]
fn fallaji_archaeologist_card_taken_counts_as_milled() {
    // "Mill three cards. You may put ... from among the cards milled this way into your hand":
    // all three were put into the graveyard from the library, the one taken included.
    let mut g = with_lands(2, &["Island", "Island", "Island", "Forest", "Forest"]);
    let calc = hand(&mut g, 0, "Cruel Calculations");
    for n in ["Grizzly Bears", "Opt", "Forest"] {
        top(&mut g, 0, n);
    }
    let f = hand(&mut g, 0, "Fallaji Archaeologist");
    act(&mut g, Action::Cast(f));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::LookPick { .. })));
    let opt = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Pick(x) if g.def_of(*x).name == "Opt"))
        .expect("Opt offered");
    act(&mut g, opt);
    run(&mut g, first);
    assert_eq!(g.players[0].graveyard.len(), 2);
    let before = hand_len(&g, 0);
    cast(&mut g, calc, prefer(vec![player(0)]));
    assert_eq!(hand_len(&g, 0), before - 1 + 3);
}

#[test]
fn kutzils_flanker_exiles_a_graveyard_four_seats() {
    let mut g = with_lands(4, &["Plains", "Plains", "Plains"]);
    let dead = graveyard(&mut g, 2, "Grizzly Bears");
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    let k = hand(&mut g, 0, "Kutzil's Flanker");
    cast(&mut g, k, prefer(vec![Action::Mode(2), player(2)]));
    assert_eq!(zone(&g, dead), Zone::Exile);
    assert_eq!(zone(&g, mine), Zone::Graveyard);
}

#[test]
fn gev_counters_per_opponent_who_lost_life_four_seats() {
    let mut g = with_lands(4, &[]);
    for l in ["Mountain", "Forest", "Swamp"] {
        for _ in 0..4 {
            put(&mut g, 0, l);
        }
    }
    put(&mut g, 0, "Gev, Scaled Scorch");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast(&mut g, bear, first);
    assert_eq!(counters(&g, bear), 0, "nobody lost life yet");
    let flames = hand(&mut g, 0, "Tribal Flames");
    cast(&mut g, flames, prefer(vec![player(2)]));
    let lizard = hand(&mut g, 0, "Scarland Thrinax");
    cast(&mut g, lizard, prefer(vec![player(3)]));
    assert_eq!(life(&g)[3], 39, "the Lizard spell's 1 damage");
    assert_eq!(counters(&g, lizard), 2, "seats 2 and 3 lost life");
    assert_eq!(life(&g)[1], 40);
}

#[test]
fn darklight_phoenix_returns_after_two_deaths() {
    for deaths in [1, 2] {
        let mut g = with_lands(2, &["Mountain", "Mountain"]);
        let phoenix = graveyard(&mut g, 0, "Darklight Phoenix");
        let bears: Vec<ObjId> = (0..2).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
        for &b in &bears[..deaths] {
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast(&mut g, bolt, prefer(vec![obj(b)]));
        }
        advance(&mut g, |g| {
            g.step == Step::BeginCombat && g.items.is_empty() && g.triggered.is_empty()
        });
        run(&mut g, first);
        assert_eq!(
            zone(&g, phoenix) == Zone::Battlefield,
            deaths == 2,
            "{deaths} died"
        );
    }
}

#[test]
fn omnath_first_second_third_landfall_four_seats() {
    let mut g = game_with(4, 1);
    let omnath = put(&mut g, 0, "Omnath, Locus of Creation");
    let walker = put(&mut g, 2, "Chandra, Torch of Defiance");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    run(&mut g, first);
    assert_eq!(life(&g), vec![44, 40, 40, 40]);
    let growth = hand(&mut g, 0, "Rampant Growth");
    cast(&mut g, growth, first);
    assert_eq!(g.players[0].pool.len(), 4, "{{R}}{{G}}{{W}}{{U}}");
    let growth = hand(&mut g, 0, "Rampant Growth");
    cast(&mut g, growth, first);
    assert_eq!(life(&g), vec![44, 36, 36, 36]);
    assert_eq!(
        zone(&g, walker),
        Zone::Graveyard,
        "4 damage to a 4-loyalty planeswalker"
    );
    let _ = omnath;
}

// ---- target restrictions against a count ----

#[test]
fn drown_in_the_loch_destroy_needs_enough_graveyard() {
    let mut g = with_lands(2, &["Island", "Swamp"]);
    put(&mut g, 1, "Grizzly Bears");
    graveyard(&mut g, 1, "Plains");
    let c = hand(&mut g, 0, "Drown in the Loch");
    assert!(
        !g.legal_actions().contains(&Action::CastModal(c, 1)),
        "mana value 2, one card in its controller's graveyard: no target"
    );
    graveyard(&mut g, 1, "Plains");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::CastModal(c, 1));
    assert!(object_targets(&g).contains(&bear));
    run(&mut g, prefer(vec![obj(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

#[test]
fn drown_in_the_loch_counters_a_small_spell() {
    let mut g = with_lands(2, &["Island", "Swamp", "Mountain", "Mountain", "Mountain"]);
    for _ in 0..2 {
        graveyard(&mut g, 0, "Plains");
    }
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, player(1));
    let c = hand(&mut g, 0, "Drown in the Loch");
    act(&mut g, Action::CastModal(c, 0));
    assert!(
        object_targets(&g).contains(&bolt),
        "mana value 1, two cards in its controller's graveyard"
    );
    run(&mut g, prefer(vec![obj(bolt)]));
    assert_eq!(life(&g)[1], 40);
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
}

#[test]
fn spellstutter_sprite_counters_up_to_its_faeries() {
    let mut g = with_lands(2, &["Island", "Island", "Mountain", "Forest", "Forest"]);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, player(1));
    let sprite = hand(&mut g, 0, "Spellstutter Sprite");
    act(&mut g, Action::Cast(sprite));
    // The Sprite resolves first; its trigger targets the Bolt (mana value 1, one Faerie).
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert!(object_targets(&g).contains(&bolt));
    run(&mut g, prefer(vec![obj(bolt)]));
    assert_eq!(life(&g)[1], 40);
    assert_eq!(zone(&g, bolt), Zone::Graveyard);
}

#[test]
fn spellstutter_sprite_cant_target_a_bigger_spell() {
    let mut g = with_lands(2, &["Island", "Island", "Island", "Island", "Island"]);
    let div = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(div));
    let sprite = hand(&mut g, 0, "Spellstutter Sprite");
    act(&mut g, Action::Cast(sprite));
    run(&mut g, first);
    assert_eq!(zone(&g, div), Zone::Graveyard);
    assert_eq!(
        hand_len(&g, 0),
        2,
        "Divination resolved: no legal target for the trigger"
    );
}

// ---- reveal until, exile until ----

#[test]
fn madcap_experiment_artifact_and_damage() {
    let mut g = with_lands(2, &["Mountain", "Mountain", "Mountain", "Mountain"]);
    let ring = top(&mut g, 0, "Sol Ring");
    let a = top(&mut g, 0, "Forest");
    let b = top(&mut g, 0, "Opt");
    let c = hand(&mut g, 0, "Madcap Experiment");
    cast(&mut g, c, first);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
    assert_eq!(life(&g)[0], 37);
    let mut low = bottom(&g, 0, 2);
    low.sort();
    let mut want = vec![a, b];
    want.sort();
    assert_eq!(low, want);
}

#[test]
fn goblin_charbelcher_doubles_for_a_mountain_four_seats() {
    for mountain in [false, true] {
        let mut g = with_lands(4, &["Plains", "Plains", "Plains"]);
        let belcher = put(&mut g, 0, "Goblin Charbelcher");
        top(&mut g, 0, if mountain { "Mountain" } else { "Forest" });
        top(&mut g, 0, "Opt");
        top(&mut g, 0, "Sol Ring");
        act(&mut g, Action::Activate(belcher, 0));
        run(&mut g, prefer(vec![player(2)]));
        let want = if mountain { 36 } else { 38 };
        assert_eq!(life(&g), vec![40, 40, want, 40]);
        let n = g.players[0].library.len();
        let top3: Vec<&str> = g.players[0].library[n - 3..]
            .iter()
            .map(|&x| g.def_of(x).name.as_str())
            .collect();
        assert!(
            top3.iter().all(|&s| s == "Plains"),
            "revealed cards went to the bottom"
        );
    }
}

#[test]
fn tashas_hideous_laughter_exiles_to_twenty_four_seats() {
    let mut g = with_lands(4, &["Island", "Island", "Island"]);
    top(&mut g, 2, "Opt");
    top(&mut g, 2, "Emrakul, the Aeons Torn");
    top(&mut g, 2, "Ulamog, the Infinite Gyre");
    let lib0 = g.players[0].library.len();
    let lib2 = g.players[2].library.len();
    let c = hand(&mut g, 0, "Tasha's Hideous Laughter");
    cast(&mut g, c, first);
    assert_eq!(g.players[2].library.len(), lib2 - 2, "11 + 15 is 20 or greater");
    assert_eq!(g.players[0].library.len(), lib0);
    assert!(g.players[1].library.is_empty(), "all Plains: every card");
}

// ---- static ----

#[test]
fn ensnaring_bridge_stops_big_attackers() {
    let mut g = with_lands(2, &[]);
    put(&mut g, 0, "Ensnaring Bridge");
    let small = put(&mut g, 0, "Memnite");
    let big = put(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Opt");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Attack(small)));
    assert!(!l.contains(&Action::Attack(big)), "power 2 > one card in hand");
}

#[test]
fn ensnaring_bridge_counts_its_controllers_hand() {
    let mut g = with_lands(2, &[]);
    put(&mut g, 1, "Ensnaring Bridge");
    let big = put(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 1, "Opt");
    hand(&mut g, 1, "Opt");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    assert!(
        g.legal_actions().contains(&Action::Attack(big)),
        "two cards in the Bridge controller's hand"
    );
}

#[test]
fn fallaji_archaeologist_card_or_counter() {
    let mut g = with_lands(2, &["Island", "Island"]);
    let ring = top(&mut g, 0, "Sol Ring");
    top(&mut g, 0, "Forest");
    top(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fallaji Archaeologist");
    cast(&mut g, c, prefer(vec![Action::Pick(ring)]));
    assert_eq!(zone(&g, ring), Zone::Hand);
    assert_eq!(counters(&g, c), 0);
    let mut g = with_lands(2, &["Island", "Island"]);
    let c = hand(&mut g, 0, "Fallaji Archaeologist");
    cast(&mut g, c, prefer(vec![Action::No]));
    assert_eq!(counters(&g, c), 1);
    assert_eq!(g.players[0].graveyard.len(), 3);
}

// ---- second batch ----

#[test]
fn gleaming_bastion_colors_only_if_new_or_with_a_basic() {
    let mut g = with_lands(2, &[]);
    let old = put(&mut g, 0, "Gleaming Bastion");
    let c = hand(&mut g, 0, "Opt");
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "only {{C}}: no {{U}}"
    );
    g.objects[old.0 as usize].entered_turn = g.turn;
    assert!(
        g.legal_actions().contains(&Action::Cast(c)),
        "entered this turn: {{U}}"
    );
    g.objects[old.0 as usize].entered_turn = 0;
    put(&mut g, 0, "Plains");
    assert!(
        g.legal_actions().contains(&Action::Cast(c)),
        "a basic land: {{U}}"
    );
}

#[test]
fn training_compound_colors_with_a_basic() {
    let mut g = with_lands(2, &[]);
    put(&mut g, 0, "Training Compound");
    let c = hand(&mut g, 0, "Lightning Bolt");
    assert!(!g.legal_actions().contains(&Action::Cast(c)));
    put(&mut g, 0, "Island");
    assert!(
        g.legal_actions().contains(&Action::Cast(c)),
        "the Compound's {{R}}"
    );
}

#[test]
fn kroxa_each_opponent_without_a_nonland_discard_loses_three_four_seats() {
    let mut g = with_lands(4, &[]);
    let kroxa = put(&mut g, 0, "Kroxa, Titan of Death's Hunger");
    let land = hand(&mut g, 1, "Forest");
    let spell = hand(&mut g, 2, "Opt");
    attack(&mut g, &[kroxa]);
    run(
        &mut g,
        prefer(vec![Action::Discard(land), Action::Discard(spell)]),
    );
    assert_eq!(zone(&g, land), Zone::Graveyard);
    assert_eq!(zone(&g, spell), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 37, 40, 37], "seat 3 had nothing to discard");
}

#[test]
fn kroxa_sacrificed_unless_escaped() {
    let mut g = with_lands(2, &["Swamp", "Mountain"]);
    let k = hand(&mut g, 0, "Kroxa, Titan of Death's Hunger");
    cast(&mut g, k, first);
    assert_eq!(zone(&g, k), Zone::Graveyard);
    assert_eq!(life(&g)[1], 37, "the enters trigger still resolves");
}

#[test]
fn fear_of_missing_out_loots_and_extra_combat_with_delirium() {
    let mut g = with_lands(2, &["Mountain", "Mountain"]);
    let card = hand(&mut g, 0, "Opt");
    let f = hand(&mut g, 0, "Fear of Missing Out");
    cast(&mut g, f, prefer(vec![Action::Discard(card)]));
    assert_eq!(zone(&g, card), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), 1);

    for delirium in [false, true] {
        let mut g = with_lands(2, &[]);
        let fomo = put(&mut g, 0, "Fear of Missing Out");
        let other = put(&mut g, 0, "Grizzly Bears");
        if delirium {
            for n in ["Forest", "Grizzly Bears", "Sol Ring", "Lightning Bolt"] {
                graveyard(&mut g, 0, n);
            }
        }
        attack(&mut g, &[fomo, other]);
        run(&mut g, prefer(vec![obj(other)]));
        assert_eq!(g.objects[other.0 as usize].tapped, !delirium);
    }
}

#[test]
fn hexhaven_invigorator_searches_up_to_the_damage() {
    let mut g = with_lands(2, &["Mountain", "Mountain"]);
    let hex = put(&mut g, 0, "Hexhaven Invigorator");
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, obj(hex));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l.iter()
                .copied()
                .find(|a| matches!(a, Action::Pick(_)))
                .unwrap_or(l[0])
        }
    });
    assert_eq!(zone(&g, hex), Zone::Battlefield);
    let now = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    assert_eq!(now, lands + 3, "3 damage: three lands");
}

#[test]
fn every_lane_w5_meta5_card_is_supported() {
    for name in bolt_cards::scripts::W5_META5_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // Seasoned Cryomancer: [needs:other] "tap up to that many target creatures": a number of target slots set by a count.
    // Captain James T. Kirk: [needs:choice] "choose one or more instead" with no cards in hand: a mode decision that picks several.
    // Leatherhead, Swamp Stalker: [needs:counters] enters with a hexproof counter; "remove a counter" of the player's choice, then a reflexive trigger.
    // Molten Collapse: [needs:cost] "if you descended this turn, you may choose both": a cast-time mode option on a turn condition.
    // Full Bore: [needs:branch] "if that creature was cast for its warp cost": nothing remembers how a permanent was cast.
    // Chandra, Chill of Compliance: [needs:branch] surveil 1, then the card to hand if it was put into the graveyard this way.
    // Garruk, Veiled Butcher: [needs:branch] "for each opponent who didn't discard two nonland cards this way": per-player discard records.
    // The Last Ronin's Technique: [needs:branch] no sneak-paid condition.
    // Oblivious Bookworm: [needs:branch] "a permanent entered face down or was turned face up this turn": no such record.
    // Town Greeter: [needs:branch] gain life if the land card taken from among the milled cards is a Town.
    // Vren, the Relentless: [needs:count][needs:token=1/1 black Rat creature token with "This token gets +1/+1 for each other Rat you control"] creatures exiled under opponents' control this turn.
    // Cruelclaw's Heist: [needs:zone-cast] cast the exiled card while it stays exiled, any mana, only if the gift was promised.
    // Oildeep Gearhulk: [needs:choice] look at target player's hand and choose a card from it.
    // Cecil, Dark Knight // Cecil, Redeemed Paladin: [needs:branch] half the starting life total, then untap and transform.
    // Luxior, Giada's Gift: [needs:other] equip planeswalker; the equipped permanent stops being a planeswalker.
    // Sorin of House Markov // Sorin, Ravenous Neonate: [needs:other] exile and return transformed at a postcombat main phase.
    // Indomitable Creativity: [needs:other] X targets; each controller reveals until an artifact or creature and puts it onto the battlefield.
    // Shelldock Isle: [needs:branch] hideaway play only if a library has twenty or fewer cards.
    // Searing Blaze: [needs:other] "target creature that player controls" tied to the first target, plus landfall.
    // Chandra, Spark Hunter: [needs:token=3/2 colorless Vehicle artifact token with crew 1] and a Vehicle animation.
    // Eddie Brock // Venom, Lethal Protector: [needs:count] sacrifice with X its mana value on the back face.
    // Namor the Sub-Mariner: [needs:count][needs:token=1/1 blue Merfolk creature] blue mana symbols in the cast spell's cost.
    // Chandra, Torch of Defiance: [needs:zone-cast] "you may cast that card. If you don't, ..." during resolution.
    // Anzrag's Rampage: [needs:count][needs:zone-cast] artifacts put into graveyards this turn; put an exiled creature onto the battlefield.
    // Wasteland Strangler: [needs:choice] a card an opponent owns from exile into its owner's graveyard.
    // Bristlebud Farmer: [needs:branch] "you may sacrifice a Food": no non-creature sacrifice in a "may ... if you do".
    // Nighthowl Pursuer: [needs:branch] "attacks while": checked only as it attacks.
    // The Wandering Minstrel: [needs:token=2/2 Elemental creature token that's all colors] and Towns you control.
    // Thief of Existence: [needs:branch] "if you do, it gains" a leaves-the-battlefield trigger.
    // Tune Up: [needs:other] a returned Vehicle becomes an artifact creature for good.
    // Laughing Jasper Flint: [needs:zone-cast] exile X of an opponent's cards and cast them this turn.
    // Sorin, Imperious Bloodlord: [needs:branch] "if it's a Vampire" counter; reflexive sacrifice of a Vampire.
    // Ajani, Outland Chaperone: [needs:choice] any number of small nonland permanent cards from among the top X.
    // Unlicensed Hearse: [needs:count] cards exiled with it; two targets from a single graveyard.
}

/// Only this lane's cards use core lane meta5's pieces (`LaneW5cMeta5`, `W5cMeta5` counts,
/// conditions and target restrictions, `W5cMeta5Ext`).
#[test]
fn only_lane_w5_meta5_cards_use_the_meta5_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_META5_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_meta5 != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.loyalty_abilities,
                    f.subsystems.w3c_a,
                    f.mana_ext,
                );
                s.contains("W5cMeta5") || s.contains("w5c_meta5: Mv")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str())
                    || ["Hidden Lair", "Gathering Place"].contains(&d.name.as_str()) // w5_stdm1
                    || d.name == "Kuja, Genome Sorcerer // Trance Kuja, Fate Defied" // w5_oth2
                    || d.name == "Seismic Sense" // w5_cnt2
                    || ["Hammerhead Tyrant", "Biovisionary", "Liliana's Contract", "Audacious Reshapers", "Heroes' Podium", "Archpriest of Iona", "Seven of Nine, Unassimilated", "Sarek, Federation Ambassador", "Hoshi Sato, Exolinguist", "Recursive Recruitment", "Geometer's Arthropod", "Sundering Archaic", "Transcendent Archaic", "Stirring Honormancer"].contains(&d.name.as_str()), // w5_cnt1
                "{} uses lane meta5's pieces",
                d.name
            );
        }
    }
}
