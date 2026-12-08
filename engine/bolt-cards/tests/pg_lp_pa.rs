//! Mac lane PA: the missing cards of Grande's Maralen, Fae Ascendant (NL 553) and DonSpider's
//! Lasagna Fritters (NL 343). Engine pieces in game/lp_pa.rs. Cards whose text mentions opponents
//! or players are also tested at 4 seats.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, resolve_all};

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
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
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
            for _ in 0..5 {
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

fn game2() -> Game {
    game_n(2)
}

fn game4() -> Game {
    game_n(4)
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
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

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
}

fn settle(g: &mut Game) {
    run(g, first);
}

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn decision(g: &Game) -> Decision {
    g.decision
        .clone()
        .unwrap_or_else(|| panic!("no decision: {:?}", g.pending))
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

#[test]
fn every_lane_lp_pa_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_PA_SCRIPTED {
        supported(name);
    }
}

// ---- Grande: Maralen, Fae Ascendant (NL 553) ----

#[test]
fn assert_perfection_pumps_then_bites_any_opponents_creature() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let mine = put(&mut g, 0, "Savannah Lions"); // 2/1
        let theirs = put(&mut g, n - 1, "Serra Angel"); // 4/4
        let c = hand(&mut g, 0, "Assert Perfection");
        act(&mut g, Action::Cast(c));
        act(&mut g, Action::Target(obj(mine)));
        act(&mut g, Action::Target(obj(theirs)));
        settle(&mut g);
        assert_eq!(g.power(mine), 3, "+1/+0");
        assert_eq!(g.obj(theirs).damage, 3, "{n} seats: damage equal to its power");
    }
    // "Up to one": no second target.
    let mut g = game2();
    let mine = put(&mut g, 0, "Savannah Lions");
    let c = hand(&mut g, 0, "Assert Perfection");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(mine)));
    if g.pending != Pending::Priority(0) {
        let a = no_or_first(&g);
        act(&mut g, a);
    }
    settle(&mut g);
    assert_eq!(g.power(mine), 3);
}

#[test]
fn aurora_awakener_reveals_until_x_permanents_and_puts_any_number() {
    let mut g = game2();
    put(&mut g, 0, "Savannah Lions"); // white: with the Awakener (green), two colors
                                      // Top of the library, first revealed first: Lightning Bolt, Sol Ring, Dark Ritual, Ornithopter.
    let orni = top(&mut g, 0, "Ornithopter");
    let rit = top(&mut g, 0, "Dark Ritual");
    let ring = top(&mut g, 0, "Sol Ring");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let below = g.players[0].library[g.players[0].library.len() - 5];
    let a = hand(&mut g, 0, "Aurora Awakener");
    act(&mut g, Action::Cast(a));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        if let Some(Decision::PutFromAmong { .. }) = g.decision {
            if offered.is_empty() {
                offered = g.legal_actions();
                return Action::Pick(ring);
            }
            return Action::No;
        }
        first(g)
    });
    assert!(offered.contains(&Action::Pick(ring)) && offered.contains(&Action::Pick(orni)));
    assert!(
        !offered.contains(&Action::Pick(bolt)) && !offered.contains(&Action::Pick(rit)),
        "permanent cards only"
    );
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert_eq!(g.obj(orni).zone, Zone::Library);
    let lib = &g.players[0].library;
    assert_eq!(lib.last(), Some(&below), "the revealed cards left the top");
    assert!(
        lib[..3].contains(&orni) && lib[..3].contains(&bolt) && lib[..3].contains(&rit),
        "on the bottom"
    );
}

#[test]
fn blight_rot_puts_four_minus_counters() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Blight Rot");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(angel)));
    settle(&mut g);
    assert_eq!(
        g.obj(angel).zone,
        Zone::Graveyard,
        "a 4/4 with four -1/-1 counters"
    );
}

#[test]
fn chomping_changeling_is_an_elf_and_destroys_up_to_one() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Chomping Changeling");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Target(obj(ring))) {
            Action::Target(obj(ring))
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert!(
        g.has_subtype(c, "Elf") && g.has_subtype(c, "Faerie"),
        "changeling"
    );
}

#[test]
fn creakwood_safewright_sheds_a_counter_with_an_elf_card_in_the_graveyard() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Creakwood Safewright");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!((g.power(c), g.toughness(c)), (2, 2), "three -1/-1 counters");
    // No Elf card: nothing at the end step.
    advance(&mut g, |g| g.step == Step::Cleanup || g.turn > 3);
    assert_eq!(g.power(c), 2);
    graveyard(&mut g, 0, "Iron-Shield Elf");
    g.start_turn(5, 0);
    advance(&mut g, |g| g.turn > 5 || g.step == Step::Cleanup);
    assert_eq!(g.power(c), 3, "one removed");
}

#[test]
fn dawnhand_eulogist_drains_each_opponent_only_with_an_elf_card() {
    for (n, elf) in [(2, false), (2, true), (4, true)] {
        let mut g = game_n(n);
        if elf {
            graveyard(&mut g, 0, "Scarblade Scout");
        }
        let l = g.players[0].library.len();
        let c = hand(&mut g, 0, "Dawnhand Eulogist");
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        assert_eq!(g.players[0].library.len(), l - 3, "mill three");
        let mut want = vec![40; n];
        if elf {
            want[0] = 42;
            for q in 1..n {
                want[q] = 38;
            }
        }
        assert_eq!(life(&g), want, "{n} seats, Elf card {elf}");
        assert!(g.keywords(c).has(Keywords::MENACE));
    }
}

#[test]
fn harmonized_crescendo_draws_for_each_permanent_of_the_chosen_type() {
    let mut g = game2();
    put(&mut g, 0, "Scarblade Scout"); // Elf Scout
    put(&mut g, 0, "Iron-Shield Elf"); // Elf Warrior
    put(&mut g, 0, "Chomping Changeling"); // every type
    put(&mut g, 0, "Savannah Lions"); // Cat
    let h = g.players[0].hand.len();
    let c = hand(&mut g, 0, "Harmonized Crescendo");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| match g.decision.clone() {
        Some(Decision::ChooseCreatureType { options, .. }) => {
            let i = options.iter().position(|o| o == "Elf").expect("Elf offered");
            Action::Mode(i as u8)
        }
        _ => first(g),
    });
    assert_eq!(g.players[0].hand.len(), h + 3);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert!(g.def_of(c).mana_ext.convoke);
}

#[test]
fn iron_shield_elf_discards_for_indestructible_and_taps() {
    let mut g = game2();
    let e = put(&mut g, 0, "Iron-Shield Elf");
    let card = hand(&mut g, 0, "Savannah Lions");
    act(&mut g, Action::ActivateWith(e, 0, card));
    settle(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert!(g.keywords(e).has(Keywords::INDESTRUCTIBLE) && g.obj(e).tapped);
}

#[test]
fn lluwen_mills_four_and_may_top_a_creature_or_land() {
    let mut g = game2();
    let lions = top(&mut g, 0, "Savannah Lions");
    top(&mut g, 0, "Lightning Bolt");
    top(&mut g, 0, "Dark Ritual");
    top(&mut g, 0, "Brainstorm");
    let c = hand(&mut g, 0, "Lluwen, Imperfect Naturalist");
    act(&mut g, Action::Cast(c));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = g.legal_actions();
        Action::Pick(lions)
    });
    assert_eq!(
        offered,
        vec![Action::Pick(lions), Action::No],
        "creature or land cards only, optional"
    );
    assert_eq!(g.players[0].library.last(), Some(&lions), "on top");
    assert_eq!(g.players[0].graveyard.len(), 3);
    // {2}{B/G}{B/G}{B/G}, {T}, discard a land card: a Worm for each land card in the graveyard.
    graveyard(&mut g, 0, "Forest");
    g.objects[c.0 as usize].since_turn = 0;
    let land = hand(&mut g, 0, "Swamp");
    act(&mut g, Action::ActivateWith(c, 0, land));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Worm"), 2, "the Forest and the discarded Swamp");
}

/// Maralen's exile trigger at `n` seats targeting `victim`; returns the game and the two cards.
fn maralen_exiles(n: usize, victim: usize, cards: [&str; 2]) -> (Game, ObjId, [ObjId; 2]) {
    let mut g = game_n(n);
    let a = top(&mut g, victim, cards[1]);
    let b = top(&mut g, victim, cards[0]);
    let m = hand(&mut g, 0, "Maralen, Fae Ascendant");
    act(&mut g, Action::Cast(m));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered = player_targets(g);
        Action::Target(Target::Player(victim))
    });
    let opponents: Vec<usize> = (1..n).collect();
    assert_eq!(offered, opponents, "target opponent");
    (g, m, [b, a])
}

#[test]
fn maralen_exiles_the_top_two_of_target_opponent_and_casts_one_free() {
    for n in [2, 4] {
        let victim = n - 1;
        let (mut g, _m, [bolt, orni]) = maralen_exiles(n, victim, ["Lightning Bolt", "Ornithopter"]);
        assert_eq!((g.obj(bolt).zone, g.obj(orni).zone), (Zone::Exile, Zone::Exile));
        // One Elf/Faerie (Maralen): mana value 1 or less.
        let l = g.legal_actions();
        assert!(l.contains(&Action::Cast(bolt)) && l.contains(&Action::Cast(orni)));
        let lands = |g: &Game| {
            g.permanents(0)
                .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
                .count()
        };
        let before = lands(&g);
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(victim)));
        settle(&mut g);
        assert_eq!(lands(&g), before, "{n} seats: without paying its mana cost");
        assert_eq!(g.players[victim].life, 37);
        assert!(!g.legal_actions().contains(&Action::Cast(orni)), "once each turn");
    }
}

#[test]
fn maralen_counts_elves_and_faeries_for_mana_value() {
    let (mut g, _m, [ring, orni]) = maralen_exiles(2, 1, ["Mind Stone", "Ornithopter"]);
    assert!(
        !g.legal_actions().contains(&Action::Cast(ring)),
        "mana value 2 > one Elf/Faerie"
    );
    assert!(g.legal_actions().contains(&Action::Cast(orni)));
    put(&mut g, 0, "Scarblade Scout"); // put, so its own trigger isn't involved
    settle(&mut g);
    assert!(g.legal_actions().contains(&Action::Cast(ring)), "two now");
    // Not on a later turn.
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert!(!g.legal_actions().contains(&Action::Cast(ring)), "this turn only");
}

#[test]
fn maralen_triggers_for_another_elf_or_faerie_and_needs_maralen() {
    let (mut g, m, [_, _]) = maralen_exiles(2, 1, ["Plains", "Plains"]);
    let l = g.players[1].library.len();
    let e = hand(&mut g, 0, "Scarblade Scout");
    act(&mut g, Action::Cast(e));
    run(&mut g, |g| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(Target::Player(1)),
        _ => first(g),
    });
    assert_eq!(g.players[1].library.len(), l - 2, "another Elf entered");
    let exiled: Vec<ObjId> = g
        .objects
        .iter()
        .filter(|o| o.zone == Zone::Exile && o.owner == 1)
        .map(|o| o.id)
        .collect();
    let _ = exiled;
    // Maralen leaves: no more casting.
    let top_now = g.players[1].library.len();
    let _ = top_now;
    let card = g.add_card(1, cid("Ornithopter"), Zone::Library);
    let e2 = hand(&mut g, 0, "Iron-Shield Elf");
    act(&mut g, Action::Cast(e2));
    run(&mut g, |g| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(Target::Player(1)),
        _ => first(g),
    });
    assert_eq!(g.obj(card).zone, Zone::Exile);
    assert!(g.legal_actions().contains(&Action::Cast(card)));
    g.move_card(m, Zone::Graveyard);
    assert!(
        !g.legal_actions().contains(&Action::Cast(card)),
        "cast only while Maralen is there"
    );
}

#[test]
fn moonglove_extractor_draws_and_loses_on_attack() {
    let mut g = game2();
    let c = put(&mut g, 0, "Moonglove Extractor");
    let h = g.players[0].hand.len();
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(c));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), h + 1);
    assert_eq!(g.players[0].life, 39);
}

#[test]
fn morcants_eyes_surveils_and_makes_an_elf_per_elf_card() {
    let mut g = game2();
    let eyes = put(&mut g, 0, "Morcant's Eyes");
    graveyard(&mut g, 0, "Scarblade Scout");
    graveyard(&mut g, 0, "Savannah Lions");
    let n = g.def_of(eyes).activated.len() - 1;
    act(&mut g, Action::Activate(eyes, n));
    settle(&mut g);
    assert_eq!(
        tokens(&g, 0, "Elf"),
        2,
        "the Scout and the sacrificed Kindred Elf enchantment"
    );
    // Upkeep: surveil 1.
    let mut g = game2();
    put(&mut g, 0, "Morcant's Eyes");
    let t = top(&mut g, 0, "Lightning Bolt");
    g.start_turn(5, 0);
    let mut asked = false;
    while g.step != Step::Draw {
        let a = match g.pending {
            Pending::Decide(_) => {
                asked = true;
                g.legal_actions()[0]
            }
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert!(asked, "surveil 1");
    let _ = t;
}

#[test]
fn rimefire_torque_counts_its_type_and_copies_the_next_instant() {
    let mut g = game2();
    hand(&mut g, 0, "Iron-Shield Elf"); // an Elf to name
    let t = hand(&mut g, 0, "Rimefire Torque");
    act(&mut g, Action::Cast(t));
    run(&mut g, |g| match g.decision.clone() {
        Some(Decision::ChooseCreatureType { options, .. }) => {
            Action::Mode(options.iter().position(|o| o == "Elf").expect("Elf") as u8)
        }
        _ => first(g),
    });
    assert_eq!(g.obj(t).chosen_type.as_deref(), Some("Elf"));
    for _ in 0..3 {
        let e = hand(&mut g, 0, "Iron-Shield Elf");
        act(&mut g, Action::Cast(e));
        settle(&mut g);
    }
    let c = hand(&mut g, 0, "Savannah Lions");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.obj(t).kind_counters, 3, "Elves only");
    g.objects[t.0 as usize].since_turn = 0;
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(g.obj(t).kind_counters, 0);
    let b = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(Target::Player(1)));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(1))) {
            Action::Target(Target::Player(1))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.players[1].life, 34, "the Bolt and its copy");
}

#[test]
fn scarblade_scout_mills_two_with_lifelink() {
    let mut g = game2();
    let l = g.players[0].library.len();
    let c = hand(&mut g, 0, "Scarblade Scout");
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.players[0].library.len(), l - 2);
    assert!(g.keywords(c).has(Keywords::LIFELINK));
}

/// Trystan on the battlefield for player 0, at their next turn's first main phase trigger.
#[test]
fn trystan_mills_gains_and_transforms_both_ways() {
    for n in [2, 4] {
        let mut g = game_n(n);
        graveyard(&mut g, 0, "Iron-Shield Elf");
        let t = hand(
            &mut g,
            0,
            "Trystan, Callous Cultivator // Trystan, Penitent Culler",
        );
        let l = g.players[0].library.len();
        act(&mut g, Action::Cast(t));
        settle(&mut g);
        assert_eq!(g.players[0].library.len(), l - 3);
        assert_eq!(g.players[0].life, 42, "an Elf card: gain 2");
        // Next turn: pay {B}, transform; mill three, exile an Elf card, each opponent loses 2.
        g.start_turn(5, 0);
        let elf = g.players[0]
            .graveyard
            .iter()
            .copied()
            .find(|&c| g.def_of(c).name == "Iron-Shield Elf")
            .unwrap();
        let mut guard = 0;
        while !(g.obj(t).transformed
            && g.items.is_empty()
            && g.triggered.is_empty()
            && g.pending == Pending::Priority(0))
        {
            guard += 1;
            assert!(guard < 200, "{:?}", g.pending);
            let a = match g.pending {
                Pending::Decide(_) => match g.decision {
                    Some(Decision::ExileFromGraveyard { .. }) => Action::Pick(elf),
                    _ => yes_or_first(&g),
                },
                Pending::ChooseTarget(_) => first(&g),
                _ => Action::PassPriority,
            };
            act(&mut g, a);
        }
        let mut want = vec![38; n];
        want[0] = 42;
        assert_eq!(
            life(&g),
            want,
            "{n} seats: paid {{B}}, transformed, exiled the Elf card"
        );
    }
}

#[test]
fn trystan_penitent_culler_exiles_only_elf_cards_and_drains_each_opponent() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let t = put(
            &mut g,
            0,
            "Trystan, Callous Cultivator // Trystan, Penitent Culler",
        );
        let elf = graveyard(&mut g, 0, "Iron-Shield Elf");
        let lions = graveyard(&mut g, 0, "Savannah Lions");
        g.start_turn(5, 0);
        let mut offered = Vec::new();
        let mut paid = false;
        while !(g.step == Step::Main1
            && g.items.is_empty()
            && g.triggered.is_empty()
            && matches!(g.pending, Pending::Priority(_)))
            || !paid
        {
            let a = match (&g.pending, &g.decision) {
                (Pending::Decide(_), Some(Decision::ExileFromGraveyard { .. })) => {
                    offered = g.legal_actions();
                    Action::Pick(elf)
                }
                (Pending::Decide(_), _) => {
                    paid = true;
                    yes_or_first(&g)
                }
                (Pending::ChooseTarget(_), _) => first(&g),
                _ => Action::PassPriority,
            };
            act(&mut g, a);
        }
        assert!(g.obj(t).transformed);
        assert!(offered.contains(&Action::Pick(elf)) && offered.contains(&Action::No));
        assert!(!offered.contains(&Action::Pick(lions)), "Elf cards only");
        assert_eq!(g.obj(elf).zone, Zone::Exile);
        let mut want = vec![38; n];
        want[0] = 40;
        assert_eq!(life(&g), want, "{n} seats: each opponent loses 2");
    }
}

#[test]
fn unforgiving_aim_modes() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Unforgiving Aim");
    act(&mut g, Action::CastModal(c, 0));
    act(&mut g, Action::Target(obj(angel)));
    settle(&mut g);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    let c = hand(&mut g, 0, "Unforgiving Aim");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Elf"), 1);
    let elf = g.permanents(0).find(|&x| g.def_of(x).name == "Elf").unwrap();
    assert_eq!((g.power(elf), g.toughness(elf)), (2, 2));
    assert_eq!(g.colors_of(elf), [false, false, true, false, true]);
}

#[test]
fn eclipsed_realms_names_one_of_eight_and_pays_for_that_type_only() {
    let (mut g, _) = (game2(), ());
    // Only Eclipsed Realms for mana: no other lands for player 0.
    for x in g.permanents(0).collect::<Vec<_>>() {
        g.move_card(x, Zone::Graveyard);
    }
    let r = hand(&mut g, 0, "Eclipsed Realms");
    act(&mut g, Action::PlayLand(r));
    let options = match decision(&g) {
        Decision::ChooseCreatureType { options, .. } => options,
        d => panic!("{d:?}"),
    };
    assert_eq!(
        options,
        [
            "Elemental",
            "Elf",
            "Faerie",
            "Giant",
            "Goblin",
            "Kithkin",
            "Merfolk",
            "Treefolk"
        ]
    );
    act(&mut g, Action::Mode(1));
    assert_eq!(g.obj(r).chosen_type.as_deref(), Some("Elf"));
    // {B}: an Elf creature spell, and a Kindred Elf... but not a Cat.
    let elf = hand(&mut g, 0, "Scarblade Scout"); // {1}{B}: two mana, one land: not castable
    let ritual = hand(&mut g, 0, "Dark Ritual");
    assert!(
        !g.legal_actions().contains(&Action::Cast(ritual)),
        "not an Elf spell"
    );
    let _ = elf;
    let one = hand(&mut g, 0, "Creakwood Safewright"); // {1}{B}
    let _ = one;
    put(&mut g, 0, "Forest");
    assert!(
        g.legal_actions().contains(&Action::Cast(one)),
        "{{B}} from the Realms for an Elf"
    );
    assert!(!g.legal_actions().contains(&Action::Cast(ritual)));
}

#[test]
fn champions_of_the_perfect_beholds_and_exiles_an_elf_and_returns_it() {
    let mut g = game2();
    let scout = put(&mut g, 0, "Scarblade Scout");
    let in_hand = hand(&mut g, 0, "Iron-Shield Elf");
    let lions = hand(&mut g, 0, "Savannah Lions");
    let c = hand(&mut g, 0, "Champions of the Perfect");
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Cast(c)), "the behold isn't optional");
    assert!(l.contains(&Action::CastWith(c, scout)) && l.contains(&Action::CastWith(c, in_hand)));
    assert!(!l.contains(&Action::CastWith(c, lions)) && !l.contains(&Action::CastWith(c, c)));
    act(&mut g, Action::CastWith(c, in_hand));
    assert_eq!(g.obj(in_hand).zone, Zone::Exile);
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    let h = g.players[0].hand.len();
    act(&mut g, Action::Cast(lions));
    settle(&mut g);
    assert_eq!(
        g.players[0].hand.len(),
        h,
        "cast a creature spell: drew one (and the Lions left)"
    );
    let b = hand(&mut g, 1, "Hero's Downfall");
    let _ = b;
    g.move_card(c, Zone::Graveyard);
    settle(&mut g);
    assert_eq!(g.obj(in_hand).zone, Zone::Hand, "returned to its owner's hand");
    // Beholding one you control exiles it from the battlefield.
    let c2 = hand(&mut g, 0, "Champions of the Perfect");
    act(&mut g, Action::CastWith(c2, scout));
    assert_eq!(g.obj(scout).zone, Zone::Exile);
}

#[test]
fn champions_isnt_castable_without_an_elf() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Champions of the Perfect");
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Cast(x) | Action::CastWith(x, _) if *x == c)));
}

// ---- DonSpider: Lasagna Fritters (NL 343) ----

/// Casts Aura `name` from player 0's hand on creature `c`, resolving it.
fn enchant(g: &mut Game, name: &str, c: ObjId) -> ObjId {
    let a = hand(g, 0, name);
    act(g, Action::Cast(a));
    act(g, Action::Target(obj(c)));
    settle(g);
    a
}

/// Destroys `c` with a Hero's Downfall cast by player 0.
fn destroy(g: &mut Game, c: ObjId) {
    let d = hand(g, 0, "Hero's Downfall");
    act(g, Action::Cast(d));
    act(g, Action::Target(obj(c)));
    run(g, yes_or_first);
}

#[test]
fn returning_auras_aspect_of_mongoose_rancor_fortitude() {
    let mut g = game2();
    let c = put(&mut g, 0, "Savannah Lions");
    let r = enchant(&mut g, "Rancor", c);
    assert_eq!(g.power(c), 4);
    assert!(g.keywords(c).has(Keywords::TRAMPLE));
    let m = enchant(&mut g, "Aspect of Mongoose", c);
    assert!(g.keywords(c).has(Keywords::SHROUD));
    let d = hand(&mut g, 0, "Hero's Downfall");
    assert!(!g.legal_actions().contains(&Action::Cast(d)), "shroud: no target");
    g.move_card(d, Zone::Graveyard);
    let wrath = hand(&mut g, 0, "Wrath of God");
    act(&mut g, Action::Cast(wrath));
    settle(&mut g);
    assert_eq!(
        (g.obj(m).zone, g.obj(r).zone),
        (Zone::Hand, Zone::Hand),
        "both back to hand"
    );

    let mut g = game2();
    let c = put(&mut g, 0, "Savannah Lions");
    let f = enchant(&mut g, "Fortitude", c);
    let forest = g.permanents(0).find(|&x| g.def_of(x).name == "Forest").unwrap();
    act(&mut g, Action::ActivateWith(f, 0, forest));
    settle(&mut g);
    assert_eq!(g.obj(forest).zone, Zone::Graveyard, "sacrificed a Forest");
    destroy(&mut g, c);
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "regenerated");
    assert!(g.obj(c).tapped);
}

#[test]
fn canoptek_scarab_swarm_exiles_any_players_graveyard_for_insects() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = n - 1;
        graveyard(&mut g, q, "Sol Ring");
        graveyard(&mut g, q, "Forest");
        graveyard(&mut g, q, "Lightning Bolt");
        let c = hand(&mut g, 0, "Canoptek Scarab Swarm");
        act(&mut g, Action::Cast(c));
        let mut offered = Vec::new();
        run(&mut g, |g| {
            offered = player_targets(g);
            Action::Target(Target::Player(q))
        });
        assert_eq!(offered, (0..n).collect::<Vec<_>>(), "target player");
        assert!(g.players[q].graveyard.is_empty());
        assert_eq!(tokens(&g, 0, "Insect"), 2, "the artifact and the land");
        let i = g.permanents(0).find(|&x| g.def_of(x).name == "Insect").unwrap();
        assert!(g.types_of(i).artifact && g.keywords(i).has(Keywords::FLYING));
    }
}

#[test]
fn dockside_chef_sacrifices_an_artifact_or_creature_to_draw() {
    let mut g = game2();
    let chef = put(&mut g, 0, "Dockside Chef");
    let ring = put(&mut g, 0, "Sol Ring");
    let h = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(chef, 0, ring));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), h + 1);
}

#[test]
fn gloomshrieker_returns_a_permanent_card_and_is_exiled_if_it_would_die() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Gloomshrieker");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        if g.legal_actions().contains(&Action::Target(obj(ring))) {
            Action::Target(obj(ring))
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    destroy(&mut g, c);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn kayas_ghostform_returns_the_creature_that_died_or_was_exiled() {
    let mut g = game2();
    let c = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Serra Angel");
    let a = hand(&mut g, 0, "Kaya's Ghostform");
    act(&mut g, Action::Cast(a));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(theirs))),
        "you control"
    );
    act(&mut g, Action::Target(obj(c)));
    settle(&mut g);
    destroy(&mut g, c);
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "returned");
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
}

#[test]
fn liquimetal_coating_and_torque_make_an_artifact_until_end_of_turn() {
    let mut g = game2();
    let coat = put(&mut g, 0, "Liquimetal Coating");
    let land = g.permanents(1).find(|&x| g.def_of(x).name == "Forest").unwrap();
    act(&mut g, Action::Activate(coat, 0));
    act(&mut g, Action::Target(obj(land)));
    settle(&mut g);
    assert!(g.types_of(land).artifact && g.types_of(land).land);
    put(&mut g, 1, "Savannah Lions");
    let torque = put(&mut g, 0, "Liquimetal Torque");
    let n = g.def_of(torque).activated.len() - 1;
    act(&mut g, Action::Activate(torque, n));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Target(obj(land))), "nonland");
    let commander = l
        .iter()
        .find_map(|a| match a {
            Action::Target(Target::Object(x)) if !g.def_of(*x).types.artifact => Some(*x),
            _ => None,
        })
        .expect("a nonartifact nonland permanent");
    act(&mut g, Action::Target(obj(commander)));
    settle(&mut g);
    assert!(g.types_of(commander).artifact);
    g.start_turn(4, 1);
    assert!(
        !g.types_of(land).artifact && !g.types_of(commander).artifact,
        "until end of turn"
    );
}

#[test]
fn not_dead_after_all_returns_it_tapped_with_a_wicked_role() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let c = put(&mut g, 0, "Savannah Lions");
        let s = hand(&mut g, 0, "Not Dead After All");
        act(&mut g, Action::Cast(s));
        act(&mut g, Action::Target(obj(c)));
        settle(&mut g);
        destroy(&mut g, c);
        assert_eq!(g.obj(c).zone, Zone::Battlefield, "{n} seats");
        assert!(g.obj(c).tapped);
        assert_eq!(tokens(&g, 0, "Wicked Role"), 1);
        assert_eq!(g.power(c), 3, "+1/+1");
        // Only this turn, and only once.
        destroy(&mut g, c);
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
}

#[test]
fn rendmaw_gives_each_player_a_goaded_bird_on_entry_and_two_type_cards() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let r = hand(&mut g, 0, "Rendmaw, Creaking Nest");
        act(&mut g, Action::Cast(r));
        settle(&mut g);
        for q in 0..n {
            assert_eq!(tokens(&g, q, "Bird"), 1, "{n} seats: player {q}");
            let b = g.permanents(q).find(|&x| g.def_of(x).name == "Bird").unwrap();
            assert!(g.obj(b).tapped && g.goaded.iter().any(|e| e.0 == b && e.2 == u32::MAX && e.3 == 0));
        }
        // An artifact creature spell (two card types), and an artifact land (Tree of Tales).
        let o = hand(&mut g, 0, "Ornithopter");
        act(&mut g, Action::Cast(o));
        settle(&mut g);
        assert_eq!(tokens(&g, 1, "Bird"), 2);
        let t = hand(&mut g, 0, "Tree of Tales");
        act(&mut g, Action::PlayLand(t));
        settle(&mut g);
        assert_eq!(tokens(&g, 1, "Bird"), 3);
        // One type: nothing.
        let l = hand(&mut g, 0, "Savannah Lions");
        act(&mut g, Action::Cast(l));
        settle(&mut g);
        assert_eq!(tokens(&g, 1, "Bird"), 3);
        // A Kindred artifact counts.
        let s = hand(&mut g, 0, "Thornbite Staff");
        act(&mut g, Action::Cast(s));
        settle(&mut g);
        assert_eq!(tokens(&g, 1, "Bird"), 4);
    }
}

#[test]
fn revive_the_shire_returns_a_permanent_card_and_makes_food() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let s = hand(&mut g, 0, "Revive the Shire");
    act(&mut g, Action::Cast(s));
    act(&mut g, Action::Target(obj(ring)));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    assert_eq!(tokens(&g, 0, "Food"), 1);
}

#[test]
fn sting_pumps_untaps_each_combat_and_first_strikes_against_goblins() {
    let mut g = game2();
    let c = put(&mut g, 0, "Savannah Lions");
    let st = put(&mut g, 0, "Sting, the Glinting Dagger");
    act(&mut g, Action::Activate(st, 0));
    act(&mut g, Action::Target(obj(c)));
    settle(&mut g);
    assert_eq!(g.power(c), 3);
    assert!(g.keywords(c).has(Keywords::HASTE));
    assert!(!g.keywords(c).has(Keywords::FIRST_STRIKE));
    g.objects[c.0 as usize].tapped = true;
    advance(&mut g, |g| {
        g.step == Step::BeginCombat
            && g.items.is_empty()
            && g.triggered.is_empty()
            && g.pending == Pending::Priority(0)
            && !g.obj(c).tapped
    });
    assert!(!g.obj(c).tapped, "untapped at the beginning of combat");
    // Blocked by a Goblin: first strike.
    let gob = put(&mut g, 1, "Goblin Bushwhacker");
    let _ = gob;
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(c));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(1)));
    act(
        &mut g,
        Action::Block {
            blocker: gob,
            attacker: c,
        },
    );
    act(&mut g, Action::FinishBlocks);
    assert!(g.keywords(c).has(Keywords::FIRST_STRIKE), "blocked by a Goblin");
}

#[test]
fn thornbite_staff_grants_a_ping_and_untap_and_attaches_to_shamans() {
    let mut g = game2();
    let c = put(&mut g, 0, "Savannah Lions");
    let staff = put(&mut g, 0, "Thornbite Staff");
    let equip = g.def_of(staff).activated.len() - 1;
    act(&mut g, Action::Activate(staff, equip));
    act(&mut g, Action::Target(obj(c)));
    settle(&mut g);
    act(&mut g, Action::Activate(staff, 0));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    assert_eq!(g.players[1].life, 39);
    assert!(g.obj(c).tapped, "{{T}}: the creature taps");
    let l = put(&mut g, 1, "Savannah Lions");
    destroy(&mut g, l);
    assert!(!g.obj(c).tapped, "a creature died: untap");
    assert!(g.types_of(staff).artifact);
    // A Shaman enters (anyone's): you may attach it.
    let shaman = hand(&mut g, 1, "Vampire Nighthawk");
    g.move_card(shaman, Zone::Battlefield);
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(staff).attached_to.map(|a| a.0), Some(shaman));
}

#[test]
fn tree_of_tales_is_an_artifact_land_tapping_for_green() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tree of Tales");
    assert!(g.types_of(t).artifact && g.types_of(t).land);
    assert_eq!(
        g.def_of(t).mana.expect("mana").colors,
        [false, false, false, false, true]
    );
}

#[test]
fn overlord_of_the_hauntwoods_impending_and_everywhere() {
    let mut g = game2();
    for _ in 0..3 {
        put(&mut g, 0, "Forest");
    }
    let o = hand(&mut g, 0, "Overlord of the Hauntwoods");
    act(&mut g, Action::CastAlternative(o));
    settle(&mut g);
    assert_eq!(g.obj(o).zone, Zone::Battlefield);
    assert_eq!(g.obj(o).time_counters, 4);
    assert!(
        !g.types_of(o).creature && g.types_of(o).enchantment,
        "not a creature yet"
    );
    let e = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Everywhere")
        .expect("Everywhere");
    assert!(g.obj(e).tapped && g.types_of(e).land && !g.types_of(e).creature);
    assert!(["Plains", "Island", "Swamp", "Mountain", "Forest"]
        .iter()
        .all(|s| g.has_subtype(e, s)));
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(o).time_counters, 3, "your end step: remove one");
    advance(&mut g, |g| g.active == 0 && g.step == Step::Main1);
    assert_eq!(g.obj(o).time_counters, 3, "not on an opponent's end step");
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(o).time_counters, 2);
    g.objects[o.0 as usize].time_counters = 0;
    assert!(g.types_of(o).creature, "the last one removed");
    // Cast for its mana cost: a creature at once.
    let mut g = game2();
    let o = put(&mut g, 0, "Overlord of the Hauntwoods");
    assert!(g.types_of(o).creature && g.obj(o).time_counters == 0);
}

#[test]
fn yedora_returns_a_dying_creature_as_a_face_down_forest() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Yedora, Grave Gardener");
        let c = put(&mut g, 0, "Serra Angel");
        destroy(&mut g, c);
        assert_eq!(g.obj(c).zone, Zone::Battlefield, "{n} seats");
        assert!(g.obj(c).face_down);
        let t = g.types_of(c);
        assert!(t.land && !t.creature && g.has_subtype(c, "Forest"));
        assert!(
            !g.legal_actions().contains(&Action::Activate(c, 0)),
            "not turned up for its cost"
        );
        // It leaves: a card again.
        g.move_card(c, Zone::Hand);
        assert!(!g.obj(c).face_down);
        assert_eq!(g.def_of(c).name, "Serra Angel");
    }
}

/// Activates Baba Lysaga sacrificing `picks` (none: `Activate`), then resolves.
fn baba(g: &mut Game, b: ObjId, picks: &[ObjId]) {
    if picks.is_empty() {
        act(g, Action::Activate(b, 0));
    } else {
        act(g, Action::ActivateWith(b, 0, picks[0]));
        for &c in &picks[1..] {
            act(g, Action::Pick(c));
        }
        if picks.len() < 3 {
            assert!(g.legal_actions().contains(&Action::Yes), "up to three: done");
            act(g, Action::Yes);
        }
    }
    settle(g);
}

#[test]
fn baba_lysaga_needs_three_card_types_among_the_sacrificed() {
    for n in [2, 4] {
        // Land, artifact, creature: three types.
        let mut g = game_n(n);
        let b = put(&mut g, 0, "Baba Lysaga, Night Witch");
        let land = put(&mut g, 0, "Mountain");
        let ring = put(&mut g, 0, "Sol Ring");
        let lions = put(&mut g, 0, "Savannah Lions");
        let h = g.players[0].hand.len();
        baba(&mut g, b, &[land, ring, lions]);
        for c in [land, ring, lions] {
            assert_eq!(g.obj(c).zone, Zone::Graveyard, "{n} seats");
        }
        assert!(g.obj(b).tapped);
        assert_eq!(g.players[0].life, 43);
        assert_eq!(g.players[0].hand.len(), h + 3);
        for q in 1..n {
            assert_eq!(g.players[q].life, 37, "each opponent");
        }
    }
    // Two lands and a creature: two types, nothing happens.
    let mut g = game2();
    let b = put(&mut g, 0, "Baba Lysaga, Night Witch");
    let l1 = put(&mut g, 0, "Mountain");
    let l2 = put(&mut g, 0, "Forest");
    let lions = put(&mut g, 0, "Savannah Lions");
    baba(&mut g, b, &[l1, l2, lions]);
    assert_eq!(life(&g), vec![40, 40]);
    // An artifact creature and a land, stopping at two: still three types.
    let mut g = game2();
    let b = put(&mut g, 0, "Baba Lysaga, Night Witch");
    let myr = put(&mut g, 0, "Myr Convert");
    let land = put(&mut g, 0, "Mountain");
    baba(&mut g, b, &[myr, land]);
    assert_eq!(life(&g), vec![43, 37]);
    // None at all: just tapped.
    let mut g = game2();
    let b = put(&mut g, 0, "Baba Lysaga, Night Witch");
    baba(&mut g, b, &[]);
    assert!(g.obj(b).tapped);
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn baba_lysaga_may_sacrifice_herself_and_cancel() {
    let mut g = game2();
    let b = put(&mut g, 0, "Baba Lysaga, Night Witch");
    let ring = put(&mut g, 0, "Sol Ring");
    act(&mut g, Action::ActivateWith(b, 0, ring));
    assert!(
        g.legal_actions().contains(&Action::Pick(b)),
        "she's a permanent too"
    );
    act(&mut g, Action::No);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield, "cancelled: nothing paid");
    assert!(!g.obj(b).tapped);
}

#[test]
fn biotransference_makes_your_creatures_artifacts_everywhere() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let lions = put(&mut g, 0, "Savannah Lions");
        let in_hand = hand(&mut g, 0, "Serra Angel");
        let in_yard = graveyard(&mut g, 0, "Llanowar Elves");
        let theirs = put(&mut g, n - 1, "Savannah Lions");
        let their_hand = hand(&mut g, n - 1, "Serra Angel");
        assert!(!g.types_of(lions).artifact);
        let bio = put(&mut g, 0, "Biotransference");
        for c in [lions, in_hand, in_yard] {
            assert!(g.types_of(c).artifact, "{n} seats");
        }
        assert!(
            !g.types_of(theirs).artifact && !g.types_of(their_hand).artifact,
            "only yours"
        );
        // Casting a creature spell: an artifact spell.
        let c = hand(&mut g, 0, "Llanowar Elves");
        act(&mut g, Action::Cast(c));
        settle(&mut g);
        assert_eq!(g.players[0].life, 39);
        assert_eq!(tokens(&g, 0, "Necron Warrior"), 1);
        let t = g
            .permanents(0)
            .find(|&x| g.def_of(x).name == "Necron Warrior")
            .unwrap();
        assert!(g.types_of(t).artifact && g.types_of(t).creature);
        // Gone: back to normal.
        g.move_card(bio, Zone::Graveyard);
        assert!(!g.types_of(lions).artifact && !g.types_of(in_hand).artifact);
    }
}

// ---- Sacrifice as a cost (phase 2) ----

#[test]
fn tomb_of_urami_hurts_without_an_ogre() {
    for ogre in [false, true] {
        let mut g = game2();
        let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
        for x in lands {
            g.objects[x.0 as usize].tapped = true;
        }
        let tomb = put(&mut g, 0, "Tomb of Urami");
        if ogre {
            put(&mut g, 0, "Ogre Slumlord");
        }
        let ring = hand(&mut g, 0, "Sol Ring");
        act(&mut g, Action::Cast(ring));
        settle(&mut g);
        assert!(g.obj(tomb).tapped);
        assert_eq!(g.obj(ring).zone, Zone::Battlefield);
        assert_eq!(g.players[0].life, if ogre { 40 } else { 39 }, "ogre {ogre}");
    }
}

#[test]
fn tomb_of_urami_sacrifices_all_your_lands_for_urami() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let tomb = put(&mut g, 0, "Tomb of Urami");
        let artifact = put(&mut g, 0, "Sol Ring");
        let before: Vec<usize> = (0..n)
            .map(|p| g.permanents(p).filter(|&x| g.types_of(x).land).count())
            .collect();
        assert!(g.legal_actions().contains(&Action::Activate(tomb, 0)));
        act(&mut g, Action::Activate(tomb, 0));
        assert!(
            g.permanents(0).all(|x| !g.types_of(x).land),
            "every land of yours is gone"
        );
        assert_eq!(g.obj(tomb).zone, Zone::Graveyard);
        assert_eq!(g.obj(artifact).zone, Zone::Battlefield);
        for p in 1..n {
            let lands = g.permanents(p).filter(|&x| g.types_of(x).land).count();
            assert_eq!(lands, before[p], "player {p} keeps their lands");
        }
        settle(&mut g);
        let urami: Vec<ObjId> = g.permanents(0).filter(|&x| g.def_of(x).name == "Urami").collect();
        assert_eq!(urami.len(), 1);
        let u = urami[0];
        assert!(g.is_token(u) && g.types_of(u).legendary && g.types_of(u).creature);
        assert_eq!((g.power(u), g.toughness(u)), (5, 5));
        assert!(g.keywords(u).has(Keywords::FLYING));
        assert!(g.has_subtype(u, "Demon") && g.has_subtype(u, "Spirit"));
        assert_eq!(
            g.players[0].life, 40,
            "the ability's mana came from the other lands"
        );
    }
}

// ---- Copy / become a copy (phase 2) ----

fn token_defs() -> bolt_cards::scripts::Tokens {
    bolt_cards::scripts::Tokens::starting_at(set("CMD").unwrap().card_count())
}

fn put_token(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Passes to the first decision Brudiclad's beginning-of-combat trigger asks (or to declare
/// attackers when it asks none).
fn to_brudiclad_choice(g: &mut Game) {
    advance(g, |g| {
        matches!(g.decision, Some(Decision::May)) || matches!(g.pending, Pending::DeclareAttackers(_))
    });
}

#[test]
fn brudiclad_makes_a_hasty_myr_then_other_tokens_copy_the_chosen_one() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let t = token_defs();
        let brudiclad = put(&mut g, 0, "Brudiclad, Telchor Engineer");
        let food = put_token(&mut g, 0, t.food);
        let insect = put_token(&mut g, 0, t.insect_artifact_flying);
        let theirs = put_token(&mut g, 1, t.food);
        to_brudiclad_choice(&mut g);
        assert_eq!(g.pending, Pending::Decide(0));
        let myr: Vec<ObjId> = g
            .permanents(0)
            .filter(|&x| g.def_of(x).name == "Phyrexian Myr")
            .collect();
        assert_eq!(myr.len(), 1);
        let myr = myr[0];
        assert!(
            g.keywords(myr).has(Keywords::HASTE),
            "creature tokens you control have haste"
        );
        act(&mut g, Action::Yes);
        let o: Vec<ObjId> = g
            .legal_actions()
            .into_iter()
            .filter_map(|a| match a {
                Action::Pick(c) => Some(c),
                _ => None,
            })
            .collect();
        assert!(o.contains(&food) && o.contains(&insect) && o.contains(&myr));
        assert!(!o.contains(&brudiclad) && !o.contains(&theirs));
        act(&mut g, Action::Pick(insect));
        for x in [food, myr] {
            assert_eq!(g.def_of(x).name, "Insect");
            assert!(g.types_of(x).artifact && g.types_of(x).creature);
            assert_eq!((g.power(x), g.toughness(x)), (1, 1));
            assert!(g.keywords(x).has(Keywords::FLYING) && g.keywords(x).has(Keywords::HASTE));
            assert!(g.is_token(x));
        }
        assert_eq!(g.def_of(insect).name, "Insect");
        assert_eq!(g.def_of(theirs).name, "Food", "only your tokens");
        assert_eq!(g.def_of(brudiclad).name, "Brudiclad, Telchor Engineer");
        // For good: still copies next turn.
        advance(&mut g, |g| g.turn == 4);
        assert_eq!(g.def_of(food).name, "Insect");
    }
}

#[test]
fn brudiclad_may_choose_no_token_and_asks_nothing_with_only_the_myr() {
    let mut g = game2();
    let t = token_defs();
    put(&mut g, 0, "Brudiclad, Telchor Engineer");
    to_brudiclad_choice(&mut g);
    assert!(g.decision.is_none(), "only the new Myr: no choice");
    let mut g = game2();
    put(&mut g, 0, "Brudiclad, Telchor Engineer");
    let food = put_token(&mut g, 0, t.food);
    to_brudiclad_choice(&mut g);
    act(&mut g, Action::No);
    assert_eq!(g.def_of(food).name, "Food");
    assert!(g.decision.is_none());
}

#[test]
fn sarkhan_becomes_a_copy_of_an_entering_dragon_until_end_of_turn_keeping_his_name() {
    let mut g = game2();
    let sarkhan = put(&mut g, 0, "Sarkhan, Soul Aflame");
    let dragon = hand(&mut g, 0, "Shivan Dragon");
    let before = g
        .permanents(0)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count();
    act(&mut g, Action::Cast(dragon));
    let after = g
        .permanents(0)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count();
    assert_eq!(before - after, 5, "{{4}}{{R}}{{R}} costs {{1}} less");
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
    assert_eq!(g.name_of(sarkhan), "Sarkhan, Soul Aflame");
    assert!(g.types_of(sarkhan).legendary);
    assert!(g.has_subtype(sarkhan, "Dragon"));
    assert_eq!((g.power(sarkhan), g.toughness(sarkhan)), (5, 5));
    assert!(g.keywords(sarkhan).has(Keywords::FLYING));
    // The legend rule doesn't apply: different names.
    assert_eq!(g.obj(sarkhan).zone, Zone::Battlefield);
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.def_of(sarkhan).name, "Sarkhan, Soul Aflame");
    assert_eq!((g.power(sarkhan), g.toughness(sarkhan)), (2, 4));
}

#[test]
fn sarkhan_may_decline() {
    let mut g = game2();
    let sarkhan = put(&mut g, 0, "Sarkhan, Soul Aflame");
    let dragon = hand(&mut g, 0, "Shivan Dragon");
    act(&mut g, Action::Cast(dragon));
    run(&mut g, no_or_first);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
    assert_eq!((g.power(sarkhan), g.toughness(sarkhan)), (2, 4));
}

/// Passes until player `q` holds priority with nothing on the stack in `p`'s main phase.
fn to_priority_of(g: &mut Game, q: usize) {
    advance(g, |g| g.pending == Pending::Priority(q) && g.items.is_empty());
}

#[test]
fn perplexing_chimera_trades_itself_for_an_opponents_spell_and_retargets_it() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let caster = n - 1;
        let chimera = put(&mut g, 0, "Perplexing Chimera");
        let bolt = hand(&mut g, caster, "Lightning Bolt");
        to_priority_of(&mut g, caster);
        act(&mut g, Action::Cast(bolt));
        if g.pending == Pending::ChooseTarget(caster) {
            act(&mut g, Action::Target(Target::Player(0)));
        }
        // The trigger: Chimera's controller may exchange.
        advance(&mut g, |g| matches!(g.decision, Some(Decision::May)));
        assert_eq!(g.pending, Pending::Decide(0));
        act(&mut g, Action::Yes);
        assert_eq!(g.obj(chimera).controller, caster);
        assert_eq!(g.obj(bolt).controller, 0);
        assert!(
            matches!(g.decision, Some(Decision::ChooseNewTarget { .. })),
            "{:?}",
            g.decision
        );
        assert_eq!(g.pending, Pending::Decide(0));
        act(&mut g, Action::Target(Target::Player(caster)));
        let lives = life(&g);
        run(&mut g, no_or_first);
        assert_eq!(life(&g)[caster], lives[caster] - 3);
        assert_eq!(life(&g)[0], lives[0]);
        assert_eq!(g.obj(bolt).owner, caster);
    }
}

#[test]
fn perplexing_chimera_may_decline_and_ignores_its_controllers_spells() {
    let mut g = game2();
    let chimera = put(&mut g, 0, "Perplexing Chimera");
    let mine = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(mine));
    act(&mut g, Action::Target(Target::Player(1)));
    assert!(g.triggered.is_empty() && !matches!(g.decision, Some(Decision::May)));
    settle(&mut g);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    to_priority_of(&mut g, 1);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(0)));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::May)));
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.obj(chimera).controller, 0);
    assert_eq!(g.players[0].life, 37);
}

// ---- Phasing (phase 2) ----

#[test]
fn ripples_of_potential_phases_out_chosen_permanents_you_control_that_got_counters() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let mine = put(&mut g, 0, "Grizzly Bears");
        let kept = put(&mut g, 0, "Savannah Lions");
        let plain = put(&mut g, 0, "Llanowar Elves"); // no counter: never offered
        let theirs = put(&mut g, 1, "Grizzly Bears");
        for x in [mine, kept, theirs] {
            g.objects[x.0 as usize].counters = 1;
        }
        if n == 4 {
            g.players[3].poison = 2;
        }
        let c = hand(&mut g, 0, "Ripples of Potential");
        act(&mut g, Action::Cast(c));
        advance(&mut g, |g| {
            matches!(g.decision, Some(Decision::Proliferate { .. }))
        });
        for x in [mine, kept, theirs] {
            act(&mut g, Action::Pick(x));
        }
        if n == 4 {
            act(&mut g, Action::Mode(3)); // seat 3, not seat 1
        }
        act(&mut g, Action::Yes);
        for x in [mine, kept, theirs] {
            assert_eq!(g.obj(x).counters, 2);
        }
        if n == 4 {
            assert_eq!((g.players[3].poison, g.players[1].poison), (3, 0));
        }
        // The phase-out choice: your permanents that got a counter this way.
        assert!(
            matches!(g.decision, Some(Decision::Proliferate { .. })),
            "{:?}",
            g.decision
        );
        let l = g.legal_actions();
        assert!(l.contains(&Action::Pick(mine)) && l.contains(&Action::Pick(kept)));
        assert!(!l.contains(&Action::Pick(theirs)) && !l.contains(&Action::Pick(plain)));
        assert!(!l.iter().any(|a| matches!(a, Action::Mode(_))));
        act(&mut g, Action::Pick(mine));
        act(&mut g, Action::Yes);
        settle(&mut g);
        assert!(g.phased_out_now(mine));
        assert!(!g.phased_out_now(kept) && !g.phased_out_now(theirs));
        assert!(g.lppa.proliferated.is_none() && !g.lppa.phase_out_choosing);
        // It phases back in on its controller's next untap step, counters and all.
        advance(&mut g, |g| g.turn == 4);
        assert!(g.phased_out_now(mine), "still out on the next player's turn");
        advance(&mut g, |g| g.active == 0 && g.step == Step::Main1);
        assert!(!g.phased_out_now(mine));
        assert_eq!(g.obj(mine).counters, 2);
    }
}

#[test]
fn ripples_of_potential_asks_nothing_more_without_counters_put_on_yours() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[theirs.0 as usize].counters = 1;
    let c = hand(&mut g, 0, "Ripples of Potential");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| {
        matches!(g.decision, Some(Decision::Proliferate { .. }))
    });
    act(&mut g, Action::Pick(theirs));
    act(&mut g, Action::Yes);
    assert!(g.decision.is_none());
    settle(&mut g);
    assert_eq!(g.obj(theirs).counters, 2);
    assert!(!g.phased_out_now(theirs));
    assert!(g.lppa.proliferated.is_none());
}
