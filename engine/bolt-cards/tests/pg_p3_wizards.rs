//! Part 3, Mac lane PA: the missing cards of Spr3adsh33t's Wizards (NL 172, Inalla). Engine
//! pieces in game/lp_pa.rs. Cards whose text mentions players are also tested at 4 seats.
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

/// Resolves everything, picking `c` whenever it's offered (else the first answer).
fn run_picking(g: &mut Game, cs: &[ObjId]) {
    let cs = cs.to_vec();
    run(g, |g| {
        let l = g.legal_actions();
        cs.iter()
            .map(|&c| Action::Pick(c))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
}

/// The cards the current search offers.
fn offered(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(c),
            _ => None,
        })
        .collect()
}

/// Casts `c` with `cast` and resolves it up to the first search, returning what it offers.
fn cast_to_search(g: &mut Game, cast: Action) -> Vec<ObjId> {
    act(g, cast);
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::Search { .. })) {
        guard += 1;
        assert!(guard < 100, "no search: {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Decide(_) | Pending::ChooseTarget(_) => first(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    offered(g)
}

fn lib_top(g: &Game, p: usize, k: usize) -> ObjId {
    let lib = &g.players[p].library;
    lib[lib.len() - 1 - k]
}

#[test]
fn every_wizards_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_WIZARDS_SCRIPTED {
        supported(name);
    }
}

/// Answers targets with `t` when offered, else `pick_any`-style defaults.
fn targeting(ts: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        ts.iter()
            .copied()
            .find(|a| l.contains(a))
            .or_else(|| l.contains(&Action::Yes).then_some(Action::Yes))
            .unwrap_or(l[0])
    }
}

fn cast_resolve(g: &mut Game, name: &str, ts: Vec<Action>) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    run(g, targeting(ts));
    c
}

#[test]
fn academy_elite_counts_graveyard_spells_and_loots() {
    let mut g = game2();
    graveyard(&mut g, 0, "Lightning Bolt");
    graveyard(&mut g, 1, "Wrath of God");
    graveyard(&mut g, 1, "Serra Angel");
    let e = cast_resolve(&mut g, "Academy Elite", vec![]);
    assert_eq!(g.obj(e).counters, 2);
    let h = g.players[0].hand.len();
    act(&mut g, Action::Activate(e, 0));
    run(&mut g, first);
    assert_eq!(g.obj(e).counters, 1);
    assert_eq!(g.players[0].hand.len(), h, "drew one, discarded one");
}

#[test]
fn aether_adept_and_galecaster_bounce() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    cast_resolve(&mut g, "Aether Adept", vec![Action::Target(obj(angel))]);
    assert_eq!(g.obj(angel).zone, Zone::Hand);

    let mut g = game2();
    let col = put(&mut g, 0, "Galecaster Colossus");
    let ring = put(&mut g, 1, "Sol Ring");
    let mine = put(&mut g, 0, "Sol Ring");
    act(&mut g, Action::ActivateWith(col, 0, col));
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Target(obj(mine))), "you don't control");
    act(&mut g, Action::Target(obj(ring)));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    assert!(g.obj(col).tapped, "it tapped itself (a Wizard)");
}

#[test]
fn anathemancer_counts_the_target_players_nonbasic_lands() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = n - 1;
        put(&mut g, q, "Temple of Malice");
        put(&mut g, q, "Sol Ring");
        put(&mut g, q, "Frostboil Snarl");
        let a = cast_resolve(&mut g, "Anathemancer", vec![Action::Target(Target::Player(q))]);
        assert_eq!(g.players[q].life, 38, "{n} seats");
        // Unearth from the graveyard.
        g.move_card(a, Zone::Graveyard);
        for _ in 0..3 {
            put(&mut g, 0, "Swamp");
        }
        assert!(g.legal_actions().contains(&Action::Activate(a, 0)));
    }
}

#[test]
fn apprentice_necromancer_reanimates_with_haste_then_sacrifices() {
    let mut g = game2();
    let n = put(&mut g, 0, "Apprentice Necromancer");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Activate(n, 0));
    act(&mut g, Action::Target(obj(angel)));
    settle(&mut g);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
    assert_eq!(g.obj(n).zone, Zone::Graveyard);
    assert!(g.keywords(angel).has(Keywords::HASTE));
    advance(&mut g, |g| g.active == 1);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard, "sacrificed at the end step");
}

#[test]
fn azami_taps_any_untapped_wizard_herself_included() {
    let mut g = game2();
    let az = put(&mut g, 0, "Azami, Lady of Scrolls");
    let other = put(&mut g, 0, "Sea Gate Oracle");
    let lions = put(&mut g, 0, "Savannah Lions");
    let l = g.legal_actions();
    assert!(l.contains(&Action::ActivateWith(az, 0, az)) && l.contains(&Action::ActivateWith(az, 0, other)));
    assert!(!l.contains(&Action::ActivateWith(az, 0, lions)));
    let h = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(az, 0, other));
    settle(&mut g);
    assert!(g.obj(other).tapped && !g.obj(az).tapped);
    assert_eq!(g.players[0].hand.len(), h + 1);
}

#[test]
fn basalt_ravager_counts_the_biggest_shared_type() {
    let mut g = game2();
    put(&mut g, 0, "Sea Gate Oracle"); // Human Wizard
    put(&mut g, 0, "Azami, Lady of Scrolls"); // Human Wizard
    put(&mut g, 0, "Savannah Lions"); // Cat
    cast_resolve(&mut g, "Basalt Ravager", vec![Action::Target(Target::Player(1))]);
    assert_eq!(
        g.players[1].life, 37,
        "three Wizards with the Ravager (a Giant Wizard)"
    );
}

#[test]
fn bloodline_necromancer_returns_a_vampire_or_wizard() {
    let mut g = game2();
    let wiz = graveyard(&mut g, 0, "Sea Gate Oracle");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Bloodline Necromancer");
    act(&mut g, Action::Cast(c));
    let mut offered_angel = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        offered_angel |= l.contains(&Action::Target(obj(angel)));
        targeting(vec![Action::Target(obj(wiz))])(g)
    });
    assert!(!offered_angel);
    assert_eq!(g.obj(wiz).zone, Zone::Battlefield);
    assert!(g.keywords(c).has(Keywords::LIFELINK));
}

#[test]
fn dire_fleet_ravager_each_player_loses_a_third_rounded_up() {
    for n in [2, 4] {
        let mut g = game_n(n);
        g.players[n - 1].life = 10;
        cast_resolve(&mut g, "Dire Fleet Ravager", vec![]);
        assert_eq!(g.players[0].life, 26, "{n} seats");
        assert_eq!(g.players[n - 1].life, 6);
    }
}

#[test]
fn docent_makes_wizards_then_transforms_at_three() {
    let mut g = game2();
    let d = put(&mut g, 0, "Docent of Perfection // Final Iteration");
    put(&mut g, 0, "Sea Gate Oracle");
    for k in 0..2 {
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        run(&mut g, targeting(vec![Action::Target(Target::Player(1))]));
        assert_eq!(tokens(&g, 0, "Human Wizard"), k + 1);
    }
    assert!(g.obj(d).transformed, "three Wizards");
    let w = put(&mut g, 0, "Sea Gate Oracle");
    assert_eq!(g.power(w), 3);
    assert!(g.keywords(w).has(Keywords::FLYING));
}

#[test]
fn dualcaster_and_naru_meha_copy_an_instant() {
    let mut g = game2();
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    let m = hand(&mut g, 0, "Dualcaster Mage");
    act(&mut g, Action::Cast(m));
    run(
        &mut g,
        targeting(vec![
            Action::Target(Target::Object(bolt)),
            Action::Target(Target::Player(1)),
        ]),
    );
    assert_eq!(g.players[1].life, 34, "two Bolts");

    let mut g = game2();
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    let m = hand(&mut g, 0, "Naru Meha, Master Wizard");
    act(&mut g, Action::Cast(m));
    run(
        &mut g,
        targeting(vec![
            Action::Target(Target::Object(bolt)),
            Action::Target(Target::Player(1)),
        ]),
    );
    assert_eq!(g.players[1].life, 34);
    let w = put(&mut g, 0, "Sea Gate Oracle");
    assert_eq!(g.power(w), 2, "other Wizards +1/+1");
    assert_eq!(g.power(m), 3, "not itself");
}

#[test]
fn ertai_counters_or_destroys_and_its_controller_draws() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = n - 1;
        let angel = put(&mut g, q, "Serra Angel");
        let h = g.players[q].hand.len();
        let e = hand(&mut g, 0, "Ertai Resurrected");
        act(&mut g, Action::Cast(e));
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Mode(1)) && matches!(g.decision, Some(Decision::ChooseMode)) {
                Action::Mode(1)
            } else if l.contains(&Action::Target(obj(angel))) {
                Action::Target(obj(angel))
            } else {
                l[0]
            }
        });
        assert_eq!(g.obj(angel).zone, Zone::Graveyard, "{n} seats");
        assert_eq!(g.players[q].hand.len(), h + 1, "its controller draws");
    }
}

#[test]
fn firefist_adept_deals_damage_per_wizard() {
    let mut g = game2();
    put(&mut g, 0, "Sea Gate Oracle");
    let angel = put(&mut g, 1, "Serra Angel");
    cast_resolve(&mut g, "Firefist Adept", vec![Action::Target(obj(angel))]);
    assert_eq!(g.obj(angel).damage, 2, "two Wizards");
}

#[test]
fn flame_of_anor_chooses_two_only_with_a_wizard() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let c = hand(&mut g, 0, "Flame of Anor");
        assert!(!g.legal_actions().contains(&Action::CastModal(c, 4)), "no Wizard");
        put(&mut g, 0, "Sea Gate Oracle");
        assert!(g.legal_actions().contains(&Action::CastModal(c, 4)));
        let q = n - 1;
        let angel = put(&mut g, q, "Serra Angel");
        let h = g.players[q].hand.len();
        act(&mut g, Action::CastModal(c, 4));
        run(
            &mut g,
            targeting(vec![
                Action::Target(Target::Player(q)),
                Action::Target(obj(angel)),
            ]),
        );
        assert_eq!(g.players[q].hand.len(), h + 2, "{n} seats");
        assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    }
}

#[test]
fn inalla_copies_entering_wizards_from_the_command_zone_and_drains_7() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let inalla = g.add_card(0, cid("Inalla, Archmage Ritualist"), Zone::Command);
        let _ = inalla;
        let c = hand(&mut g, 0, "Sea Gate Oracle");
        act(&mut g, Action::Cast(c));
        run(&mut g, yes_or_first);
        let copies = g
            .permanents(0)
            .filter(|&x| g.is_token(x) && g.def_of(x).name == "Sea Gate Oracle")
            .count();
        assert_eq!(copies, 1, "{n} seats: a hasty copy");
        let copy = g
            .permanents(0)
            .find(|&x| g.is_token(x) && g.def_of(x).name == "Sea Gate Oracle")
            .unwrap();
        assert!(g.keywords(copy).has(Keywords::HASTE));
        advance(&mut g, |g| g.active != 0);
        assert!(g.obj(copy).zone != Zone::Battlefield, "exiled at the end step");
    }
    // On the battlefield: tap five Wizards (Inalla among them) to drain a player for 7.
    let mut g = game_n(4);
    let i = put(&mut g, 0, "Inalla, Archmage Ritualist");
    for _ in 0..4 {
        put(&mut g, 0, "Sea Gate Oracle");
    }
    act(&mut g, Action::ActivateWith(i, 0, i));
    run(&mut g, targeting(vec![Action::Target(Target::Player(2))]));
    assert_eq!(g.players[2].life, 33);
    assert_eq!(
        g.permanents(0)
            .filter(|&x| g.obj(x).tapped && g.has_subtype(x, "Wizard"))
            .count(),
        5
    );
}

#[test]
fn naban_doubles_wizard_enter_triggers() {
    let mut g = game2();
    put(&mut g, 0, "Naban, Dean of Iteration");
    let angel = put(&mut g, 1, "Serra Angel");
    let lions = put(&mut g, 1, "Savannah Lions");
    let c = hand(&mut g, 0, "Aether Adept");
    act(&mut g, Action::Cast(c));
    let mut used = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        for t in [Action::Target(obj(angel)), Action::Target(obj(lions))] {
            if l.contains(&t) && !used.contains(&t) {
                used.push(t);
                return t;
            }
        }
        l[0]
    });
    assert_eq!(
        (g.obj(angel).zone, g.obj(lions).zone),
        (Zone::Hand, Zone::Hand),
        "triggered twice"
    );
}

#[test]
fn obeka_lets_the_active_player_end_the_turn() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let o = put(&mut g, 0, "Obeka, Brute Chronologist");
        act(&mut g, Action::Activate(o, 0));
        let mut asked = None;
        run(&mut g, |g| {
            if matches!(g.decision, Some(Decision::May)) {
                asked = Some(g.pending);
                Action::Yes
            } else {
                first(g)
            }
        });
        assert_eq!(
            asked,
            Some(Pending::Decide(0)),
            "{n} seats: the player whose turn it is"
        );
        advance(&mut g, |g| g.active != 0 || g.step == Step::Main2);
        assert_ne!(g.active, 0, "the turn ended");
    }
}

#[test]
fn patron_wizard_counters_unless_its_controller_pays_1() {
    let mut g = game2();
    let p = put(&mut g, 0, "Patron Wizard");
    g.start_turn(4, 1);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    // Player 1 taps out, then casts a Bolt.
    for x in g.permanents(1).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = true;
    }
    let mountain = put(&mut g, 1, "Mountain");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(0)));
    assert!(g.obj(mountain).tapped);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::ActivateWith(p, 0, p));
    act(&mut g, Action::Target(Target::Object(bolt)));
    run(&mut g, first);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    assert_eq!(g.players[0].life, 40, "countered");
}

#[test]
fn reflections_of_littjara_copies_spells_of_the_chosen_type() {
    let mut g = game2();
    hand(&mut g, 0, "Sea Gate Oracle"); // a Wizard among your cards, so the type is offered
    let r = hand(&mut g, 0, "Reflections of Littjara");
    act(&mut g, Action::Cast(r));
    run(&mut g, |g| {
        if let Some(Decision::ChooseCreatureType { options, .. }) = &g.decision {
            let i = options
                .iter()
                .position(|o| o == "Wizard")
                .expect("Wizard offered");
            Action::Mode(i as u8)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(r).chosen_type.as_deref(), Some("Wizard"));
    cast_resolve(&mut g, "Sea Gate Oracle", vec![]);
    let n = g
        .permanents(0)
        .filter(|&x| g.def_of(x).name == "Sea Gate Oracle")
        .count();
    assert_eq!(n, 2, "the spell and its copy");
}

#[test]
fn sage_of_fables_counters_and_draws() {
    let mut g = game2();
    put(&mut g, 0, "Sage of Fables");
    let w = cast_resolve(&mut g, "Sea Gate Oracle", vec![]);
    assert_eq!(g.obj(w).counters, 1);
    let l = cast_resolve(&mut g, "Savannah Lions", vec![]);
    assert_eq!(g.obj(l).counters, 0, "not a Wizard");
}

#[test]
fn sea_gate_oracle_one_to_hand_one_to_bottom() {
    let mut g = game2();
    let a = top(&mut g, 0, "Lightning Bolt");
    let b = top(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Sea Gate Oracle");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(a)) {
            Action::Pick(a)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(a).zone, Zone::Hand);
    assert_eq!(g.players[0].library[0], b, "the other on the bottom");
}

#[test]
fn sower_of_temptation_keeps_it_while_on_the_battlefield() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let s = cast_resolve(&mut g, "Sower of Temptation", vec![Action::Target(obj(angel))]);
    assert_eq!(g.obj(angel).controller, 0);
    destroy(&mut g, s);
    assert_eq!(g.obj(angel).controller, 1, "back when Sower leaves");
}

#[test]
fn step_through_bounces_two_and_wizardcycles() {
    let mut g = game2();
    let a = put(&mut g, 1, "Serra Angel");
    let b = put(&mut g, 1, "Savannah Lions");
    cast_resolve(
        &mut g,
        "Step Through",
        vec![Action::Target(obj(a)), Action::Target(obj(b))],
    );
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Hand, Zone::Hand));
    let mut g = game2();
    let wiz = top(&mut g, 0, "Sea Gate Oracle");
    let st = hand(&mut g, 0, "Step Through");
    act(&mut g, Action::Activate(st, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(wiz)) {
            Action::Pick(wiz)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(wiz).zone, Zone::Hand);
}

#[test]
fn stonybrook_banneret_discounts_wizards() {
    let mut g = game2();
    for x in g.permanents(0).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = true;
    }
    put(&mut g, 0, "Stonybrook Banneret");
    put(&mut g, 0, "Island");
    put(&mut g, 0, "Island");
    let c = hand(&mut g, 0, "Sea Gate Oracle"); // {2}{U}
    assert!(
        g.legal_actions().contains(&Action::Cast(c)),
        "{{1}}{{U}} with two Islands"
    );
}

#[test]
fn sundial_ends_the_turn_on_your_turn() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sundial of the Infinite");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    advance(&mut g, |g| g.active != 0 || g.step == Step::Main2);
    assert_eq!(g.active, 1);
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Activate(s, 0)), "only during your turn");
}

#[test]
fn tempest_caller_taps_the_target_opponents_creatures() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = n - 1;
        let a = put(&mut g, q, "Serra Angel");
        let other = if n > 2 {
            Some(put(&mut g, 1, "Serra Angel"))
        } else {
            None
        };
        cast_resolve(&mut g, "Tempest Caller", vec![Action::Target(Target::Player(q))]);
        assert!(g.obj(a).tapped, "{n} seats");
        if let Some(o) = other {
            assert!(!g.obj(o).tapped, "only that opponent's");
        }
    }
}

#[test]
fn timestream_navigator_needs_the_blessing() {
    let mut g = game2();
    let t = put(&mut g, 0, "Timestream Navigator");
    assert!(
        !g.legal_actions().contains(&Action::Activate(t, 0)),
        "no blessing yet"
    );
    g.city_blessing[0] = true;
    assert!(g.legal_actions().contains(&Action::Activate(t, 0)));
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(g.players[0].library[0], t, "on the bottom");
    advance(&mut g, |g| g.turn > 3);
    assert_eq!(g.active, 0, "an extra turn");
}

#[test]
fn vedalken_aethermage_and_watcher_for_tomorrow() {
    let mut g = game2();
    let c = cast_resolve(&mut g, "Vedalken Aethermage", vec![]);
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "no Sliver: no target");

    let mut g = game2();
    let card = top(&mut g, 0, "Lightning Bolt");
    let w = hand(&mut g, 0, "Watcher for Tomorrow");
    act(&mut g, Action::Cast(w));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(card)) {
            Action::Pick(card)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(card).zone, Zone::Exile);
    assert!(g.obj(w).tapped);
    destroy(&mut g, w);
    assert_eq!(g.obj(card).zone, Zone::Hand, "put into your hand as it leaves");
}

#[test]
fn wizards_retort_costs_1_less_with_a_wizard() {
    for wizard in [false, true] {
        let mut g = game2();
        for x in g.permanents(0).collect::<Vec<_>>() {
            g.objects[x.0 as usize].tapped = true;
        }
        let m = put(&mut g, 0, "Mountain");
        put(&mut g, 0, "Island");
        put(&mut g, 0, "Island");
        if wizard {
            put(&mut g, 0, "Sea Gate Oracle");
        }
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(1)));
        assert!(g.obj(m).tapped);
        let r = hand(&mut g, 0, "Wizard's Retort");
        let can = g.legal_actions().contains(&Action::Cast(r));
        assert_eq!(can, wizard, "{{U}}{{U}} with a Wizard");
        if wizard {
            act(&mut g, Action::Cast(r));
            run(&mut g, targeting(vec![Action::Target(Target::Object(bolt))]));
            assert_eq!(g.players[1].life, 40, "countered");
        }
    }
}

/// Destroys `c` with a Hero's Downfall cast by player 0.
fn destroy(g: &mut Game, c: ObjId) {
    let d = hand(g, 0, "Hero's Downfall");
    act(g, Action::Cast(d));
    act(g, Action::Target(obj(c)));
    run(g, yes_or_first);
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// From player 0's first main phase: declares `attacks` (two players: `Attack`; more, under
/// multi_combat: `AttackPlayer`) and finishes.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    for &(c, q) in attacks {
        if g.n_players() == 2 || !g.multi_combat {
            act(g, Action::Attack(c));
        } else {
            act(g, Action::AttackPlayer(c, q));
        }
    }
    act(g, Action::FinishAttacks);
}

#[test]
fn beguiler_of_wills_steals_up_to_your_creature_count() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let b = put(&mut g, 0, "Beguiler of Wills");
        put(&mut g, 0, "Savannah Lions");
        let q = n - 1;
        let elf = put(&mut g, q, "Llanowar Elves");
        let angel = put(&mut g, q, "Serra Angel");
        act(&mut g, Action::Activate(b, 0));
        let l = g.legal_actions();
        assert!(l.contains(&Action::Target(Target::Object(elf))));
        assert!(
            !l.contains(&Action::Target(Target::Object(angel))),
            "power 4 > 2 creatures"
        );
        run(&mut g, targeting(vec![Action::Target(Target::Object(elf))]));
        assert_eq!(g.obj(elf).controller, 0, "{n} seats");
        assert!(g.creatures(0).any(|c| c == elf));
    }
}

#[test]
fn black_suns_twilight_shrinks_and_returns_at_five() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = n - 1;
        let angel = put(&mut g, q, "Serra Angel");
        let five = graveyard(&mut g, 0, "Serra Angel");
        let eight = graveyard(&mut g, 0, "Craterhoof Behemoth");
        let theirs = graveyard(&mut g, q, "Sun Titan");
        let c = hand(&mut g, 0, "Black Sun's Twilight");
        act(&mut g, Action::CastX(c, 5));
        act(&mut g, Action::Target(Target::Object(angel)));
        let mut offered_cards = Vec::new();
        run(&mut g, |g| {
            if let Some(Decision::PickOneOf { cards, .. }) = &g.decision {
                offered_cards = cards.clone();
            }
            first(g)
        });
        assert_eq!(
            offered_cards,
            vec![five],
            "{n} seats: your creature cards with mana value 5 or less"
        );
        assert_eq!(g.obj(angel).zone, Zone::Graveyard);
        assert_eq!(g.obj(five).zone, Zone::Battlefield);
        assert!(g.obj(five).tapped, "tapped");
        assert_eq!(g.obj(five).controller, 0);
        assert_eq!(g.obj(eight).zone, Zone::Graveyard);
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    }
    // X = 4, no target: nothing returns.
    let mut g = game2();
    let back = graveyard(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Black Sun's Twilight");
    act(&mut g, Action::CastX(c, 4));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::No) {
            Action::No
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(back).zone, Zone::Graveyard);
    assert!(!g.lppa.pick_one_tapped);
}

#[test]
fn marchesa_dethrones_every_attacker_and_returns_countered_dead() {
    for n in [2, 4] {
        let mut g = multi(n);
        let m = put(&mut g, 0, "Marchesa, the Black Rose");
        let lions = put(&mut g, 0, "Savannah Lions");
        let other = put(&mut g, 0, "Savannah Lions");
        let q = n - 1;
        if n > 2 {
            g.players[1].life = 30; // not the most life
        }
        let attacks = if n > 2 {
            vec![(m, q), (lions, q), (other, 1)]
        } else {
            vec![(m, 1), (lions, 1), (other, 1)]
        };
        attack(&mut g, &attacks);
        run(&mut g, first);
        assert_eq!(g.obj(m).counters, 1, "{n} seats: her own dethrone");
        assert_eq!(g.obj(lions).counters, 1, "granted dethrone");
        assert_eq!(
            g.obj(other).counters,
            if n > 2 { 0 } else { 1 },
            "attacking a player without the most life"
        );
        // A creature with a +1/+1 counter dies: back under your control at the next end step.
        g.move_card(lions, Zone::Graveyard);
        run(&mut g, first);
        assert_eq!(g.obj(lions).zone, Zone::Graveyard);
        advance(&mut g, |g| g.step == Step::End);
        settle(&mut g);
        assert_eq!(g.obj(lions).zone, Zone::Battlefield, "{n} seats: returned");
        assert_eq!(g.obj(lions).controller, 0);
        // One without a counter stays dead.
        let plain = put(&mut g, 0, "Llanowar Elves");
        g.move_card(plain, Zone::Graveyard);
        run(&mut g, first);
        assert!(g.lppa.end_returns.is_empty());
    }
}

#[test]
fn portal_mage_reselects_the_attack() {
    // 4 seats, multi_combat: the defender flashes it in and sends the attacker at player 2.
    let mut g = multi(4);
    let lions = put(&mut g, 0, "Savannah Lions");
    let mage = hand(&mut g, 1, "Portal Mage");
    attack(&mut g, &[(lions, 1)]);
    advance(&mut g, |g| g.pending == Pending::Priority(1));
    assert_eq!(g.step, Step::DeclareAttackers);
    act(&mut g, Action::Cast(mage));
    let mut asked = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::LpPaReselectAttack { attacker }) if attacker == lions) {
            asked = true;
            assert!(l.contains(&Action::ChoosePlayer(1)) && l.contains(&Action::ChoosePlayer(3)));
            assert!(!l.contains(&Action::ChoosePlayer(0)), "not its controller");
            return Action::ChoosePlayer(2);
        }
        l.iter()
            .copied()
            .find(|a| *a == Action::Target(Target::Object(lions)))
            .unwrap_or(l[0])
    });
    assert!(asked);
    assert_eq!(g.defending_player(lions), 2);
    // 2 seats: only the one player, so nothing to reselect; with a planeswalker, Pick it.
    let mut g = game2();
    let lions = put(&mut g, 0, "Savannah Lions");
    let mage = hand(&mut g, 1, "Portal Mage");
    let walker = put(&mut g, 1, "Ajani, Mentor of Heroes");
    g.objects[walker.0 as usize].loyalty = 4;
    attack(&mut g, &[(lions, 1)]);
    advance(&mut g, |g| g.pending == Pending::Priority(1));
    act(&mut g, Action::Cast(mage));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::LpPaReselectAttack { .. })) {
            assert!(l.contains(&Action::ChoosePlayer(1)) && l.contains(&Action::No));
            return Action::Pick(walker);
        }
        l.iter()
            .copied()
            .find(|a| *a == Action::Target(Target::Object(lions)))
            .unwrap_or(l[0])
    });
    assert!(g
        .combat
        .as_ref()
        .unwrap()
        .at_planeswalker
        .contains(&(lions, walker)));
    // Outside the declare attackers step it does nothing.
    let mut g = game2();
    let mage = hand(&mut g, 0, "Portal Mage");
    act(&mut g, Action::Cast(mage));
    run(&mut g, first);
    assert!(g.decision.is_none());
}

#[test]
fn spawnbroker_exchanges_with_a_lesser_opposing_creature() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let q = n - 1;
        let lions = put(&mut g, 0, "Savannah Lions");
        let elf = put(&mut g, q, "Llanowar Elves");
        let angel = put(&mut g, q, "Serra Angel");
        let c = hand(&mut g, 0, "Spawnbroker");
        act(&mut g, Action::Cast(c));
        let mut saw = false;
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(Target::Object(lions))) {
                return Action::Target(Target::Object(lions));
            }
            if l.contains(&Action::Target(Target::Object(elf))) {
                saw = true;
                assert!(!l.contains(&Action::Target(Target::Object(angel))), "power 4 > 2");
                return Action::Target(Target::Object(elf));
            }
            if l.contains(&Action::Yes) {
                return Action::Yes;
            }
            l[0]
        });
        assert!(saw);
        assert_eq!(g.obj(elf).controller, 0, "{n} seats");
        assert_eq!(g.obj(lions).controller, q);
    }
}
