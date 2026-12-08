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
