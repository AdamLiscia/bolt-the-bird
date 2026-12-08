//! Part 3, Mac lane PA: the missing cards of Y Combinator (NL 98, Brimaz). Engine pieces
//! in game/lp_pa.rs. Cards whose text mentions players are also tested at 4 seats.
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

/// Answers a proliferate with the objects in `these` (and the players in `players`), else `f`.
fn proliferating(these: Vec<ObjId>, players: Vec<u8>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if let Some(Decision::Proliferate {
            picked, players: ps, ..
        }) = &g.decision
        {
            for &x in &these {
                if !picked.contains(&x) && l.contains(&Action::Pick(x)) {
                    return Action::Pick(x);
                }
            }
            for &q in &players {
                if !ps[q as usize] && l.contains(&Action::Mode(q)) {
                    return Action::Mode(q);
                }
            }
            return Action::Yes;
        }
        yes_or_first(g)
    }
}

fn untap_all(g: &mut Game) {
    for x in g.permanents(0).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

fn incubators(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.has_subtype(x, "Incubator"))
        .collect()
}

#[test]
fn every_y_combinator_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_YCOMB_SCRIPTED {
        supported(name);
    }
}

#[test]
fn norns_inquisitor_incubates_and_counts_the_transform() {
    let mut g = game2();
    cast_resolve(&mut g, "Norn's Inquisitor", vec![]);
    let inc = incubators(&g, 0);
    assert_eq!(inc.len(), 1);
    let i = inc[0];
    assert_eq!(g.obj(i).counters, 2);
    assert!(!g.types_of(i).creature);
    act(&mut g, Action::Activate(i, 0));
    run(&mut g, yes_or_first);
    assert!(g.types_of(i).creature && g.has_subtype(i, "Phyrexian"));
    assert_eq!(
        g.obj(i).counters,
        3,
        "Inquisitor's +1/+1 counter as it transforms into a Phyrexian"
    );
    assert_eq!(g.power(i), 3);
}

#[test]
fn progenitor_exarch_incubates_3_x_times_and_transforms_one() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Progenitor Exarch");
    act(&mut g, Action::CastX(c, 2));
    run(&mut g, yes_or_first);
    let inc = incubators(&g, 0);
    assert_eq!(inc.len(), 2);
    assert!(inc.iter().all(|&i| g.obj(i).counters == 3));
    g.objects[c.0 as usize].since_turn = 0;
    act(&mut g, Action::Activate(c, 0));
    act(&mut g, Action::Target(Target::Object(inc[1])));
    run(&mut g, yes_or_first);
    assert!(g.types_of(inc[1]).creature && !g.types_of(inc[0]).creature);
}

#[test]
fn blight_titan_mills_then_counts_creature_cards() {
    let mut g = game2();
    graveyard(&mut g, 0, "Serra Angel");
    top(&mut g, 0, "Savannah Lions");
    top(&mut g, 0, "Lightning Bolt");
    cast_resolve(&mut g, "Blight Titan", vec![]);
    let inc = incubators(&g, 0);
    assert_eq!(
        g.obj(inc[0]).counters,
        2,
        "Serra Angel and the milled Savannah Lions"
    );
}

#[test]
fn bloated_processor_eats_another_phyrexian_then_incubates_its_power() {
    let mut g = game2();
    let b = put(&mut g, 0, "Bloated Processor");
    let rat = put(&mut g, 0, "Blightbelly Rat");
    let l = g.legal_actions();
    assert!(!l.contains(&Action::ActivateWith(b, 0, b)), "another Phyrexian");
    act(&mut g, Action::ActivateWith(b, 0, rat));
    run(&mut g, proliferating(vec![], vec![])); // the Rat's proliferate
    assert_eq!(g.obj(b).counters, 1);
    destroy(&mut g, b);
    let inc = incubators(&g, 0);
    assert_eq!(g.obj(inc[0]).counters, 4, "its power as it last existed");
}

#[test]
fn compleated_huntmaster_sacrifices_another() {
    let mut g = game2();
    let h = put(&mut g, 0, "Compleated Huntmaster");
    let ring = put(&mut g, 0, "Sol Ring");
    let l = g.legal_actions();
    assert!(!l.contains(&Action::ActivateWith(h, 0, h)));
    act(&mut g, Action::ActivateWith(h, 0, ring));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(incubators(&g, 0)[0]).counters, 3);
}

#[test]
fn brimaz_incubates_phyrexian_casts_and_proliferates_after_a_phyrexian_died() {
    let mut g = game2();
    put(&mut g, 0, "Brimaz, Blight of Oreskos");
    cast_resolve(&mut g, "Savannah Lions", vec![]);
    assert!(incubators(&g, 0).is_empty(), "not a Phyrexian");
    let rat = cast_resolve(&mut g, "Blightbelly Rat", vec![]);
    let inc = incubators(&g, 0);
    assert_eq!(g.obj(inc[0]).counters, 2, "the Rat's mana value");
    // No Phyrexian died yet this turn: no proliferate at this end step... after one dies, one.
    destroy(&mut g, rat);
    run(&mut g, proliferating(vec![], vec![])); // the Rat's own proliferate: nothing chosen
    advance(&mut g, |g| g.active != 0);
    assert_eq!(g.obj(inc[0]).counters, 3, "proliferated at the end step");
}

#[test]
fn brimaz_skips_the_end_step_without_a_death() {
    let mut g = game2();
    put(&mut g, 0, "Brimaz, Blight of Oreskos");
    let rat = cast_resolve(&mut g, "Blightbelly Rat", vec![]);
    let _ = rat;
    let inc = incubators(&g, 0);
    advance(&mut g, |g| g.active != 0);
    assert_eq!(g.obj(inc[0]).counters, 2);
}

#[test]
fn darksteel_splicer_makes_a_golem_per_opponent() {
    for n in [2, 4] {
        let mut g = game_n(n);
        cast_resolve(&mut g, "Darksteel Splicer", vec![]);
        assert_eq!(tokens(&g, 0, "Phyrexian Golem"), n - 1, "{n} seats");
        cast_resolve(&mut g, "Blightbelly Rat", vec![]);
        assert_eq!(
            tokens(&g, 0, "Phyrexian Golem"),
            2 * (n - 1),
            "another nontoken Phyrexian"
        );
        let golem = g
            .permanents(0)
            .find(|&x| g.def_of(x).name == "Phyrexian Golem")
            .unwrap();
        assert!(g.keywords(golem).has(Keywords::INDESTRUCTIBLE));
    }
}

#[test]
fn essence_of_orthodoxy_incubates_for_itself_and_other_phyrexians() {
    let mut g = game2();
    cast_resolve(&mut g, "Essence of Orthodoxy", vec![]);
    assert_eq!(incubators(&g, 0).len(), 1);
    untap_all(&mut g);
    cast_resolve(&mut g, "Savannah Lions", vec![]);
    assert_eq!(incubators(&g, 0).len(), 1);
    cast_resolve(&mut g, "Blightbelly Rat", vec![]);
    assert_eq!(incubators(&g, 0).len(), 2);
}

#[test]
fn injector_and_communion_grant_toxic() {
    let mut g = game2();
    let lions = put(&mut g, 0, "Savannah Lions");
    let inj = put(&mut g, 0, "Prosthetic Injector");
    act(&mut g, Action::Activate(inj, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(lions))) {
            Action::Target(Target::Object(lions))
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(inj).attached_to.map(|a| a.0), Some(lions));
    assert_eq!(g.toxic_of(lions), 1);
    assert_eq!(g.toughness(lions), 3);
    let c = hand(&mut g, 0, "Necrogen Communion");
    act(&mut g, Action::Cast(c));
    run(&mut g, targeting(vec![Action::Target(Target::Object(lions))]));
    assert_eq!(g.toxic_of(lions), 3);
    destroy(&mut g, lions);
    assert_eq!(
        g.obj(lions).zone,
        Zone::Battlefield,
        "returned under your control"
    );
    assert_eq!(g.toxic_of(lions), 0, "a new object");
}

#[test]
fn necrogen_communion_ignores_exile() {
    let mut g = game2();
    let lions = put(&mut g, 0, "Savannah Lions");
    let c = hand(&mut g, 0, "Necrogen Communion");
    act(&mut g, Action::Cast(c));
    run(&mut g, targeting(vec![Action::Target(Target::Object(lions))]));
    let s = hand(&mut g, 0, "Sunfall");
    act(&mut g, Action::Cast(s));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(lions).zone, Zone::Exile);
}

#[test]
fn sunfall_exiles_all_and_incubates_the_count() {
    let mut g = game2();
    put(&mut g, 0, "Savannah Lions");
    put(&mut g, 1, "Serra Angel");
    put(&mut g, 1, "Blightbelly Rat");
    cast_resolve(&mut g, "Sunfall", vec![]);
    assert_eq!(g.creatures(1).count(), 0);
    assert_eq!(g.obj(incubators(&g, 0)[0]).counters, 3);
}

#[test]
fn white_suns_twilight_at_5_wipes_all_but_the_mites() {
    for x in [3, 5] {
        let mut g = game2();
        let angel = put(&mut g, 1, "Serra Angel");
        let c = hand(&mut g, 0, "White Sun's Twilight");
        act(&mut g, Action::CastX(c, x));
        run(&mut g, yes_or_first);
        assert_eq!(g.players[0].life, 40 + x as i32);
        assert_eq!(tokens(&g, 0, "Phyrexian Mite"), x as usize);
        assert_eq!(g.obj(angel).zone == Zone::Battlefield, x < 5);
    }
}

#[test]
fn scheming_aspirant_drains_each_opponent_on_proliferate() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Scheming Aspirant");
        let lions = put(&mut g, 1, "Savannah Lions");
        let _ = lions;
        let angel = put(&mut g, 1, "Serra Angel");
        let c = hand(&mut g, 0, "Drown in Ichor");
        act(&mut g, Action::Cast(c));
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(Target::Object(angel))) {
                Action::Target(Target::Object(angel))
            } else {
                proliferating(vec![], vec![])(g)
            }
        });
        assert_eq!(g.obj(angel).zone, Zone::Graveyard, "{n} seats: -4/-4");
        assert_eq!(g.players[0].life, 42);
        for q in 1..n {
            assert_eq!(g.players[q].life, 38);
        }
    }
}

#[test]
fn mirrex_makes_any_color_only_the_turn_it_entered() {
    for fresh in [true, false] {
        let mut g = game2();
        for x in g.permanents(0).collect::<Vec<_>>() {
            g.objects[x.0 as usize].tapped = true;
        }
        let m = put(&mut g, 0, "Mirrex");
        if fresh {
            g.objects[m.0 as usize].since_turn = g.turn;
        }
        let lions = hand(&mut g, 0, "Savannah Lions");
        assert_eq!(g.legal_actions().contains(&Action::Cast(lions)), fresh);
    }
}

#[test]
fn the_seedcore_pumps_a_1_1_only_when_corrupted() {
    let mut g = game2();
    let s = put(&mut g, 0, "The Seedcore");
    let rat = put(&mut g, 0, "Bilious Skulldweller");
    let lions = put(&mut g, 0, "Savannah Lions");
    assert!(
        !g.legal_actions().contains(&Action::Activate(s, 0)),
        "no poisoned opponent"
    );
    g.players[1].poison = 3;
    act(&mut g, Action::Activate(s, 0));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Target(Target::Object(rat))));
    assert!(!l.contains(&Action::Target(Target::Object(lions))), "a 2/1");
    act(&mut g, Action::Target(Target::Object(rat)));
    run(&mut g, first);
    assert_eq!((g.power(rat), g.toughness(rat)), (3, 2));
}

#[test]
fn chittering_skitterling_needs_corruption_and_once_a_turn() {
    let mut g = game2();
    let s = put(&mut g, 0, "Chittering Skitterling");
    let a = put(&mut g, 0, "Sol Ring");
    let b = put(&mut g, 0, "Mind Stone");
    assert!(!g.legal_actions().contains(&Action::ActivateWith(s, 0, a)));
    g.players[1].poison = 3;
    act(&mut g, Action::ActivateWith(s, 0, a));
    run(&mut g, first);
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(s, 0, b)),
        "once each turn"
    );
}

#[test]
fn annex_sentry_and_bone_shredder_filters() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel"); // mana value 5
    let lions = put(&mut g, 1, "Savannah Lions");
    let c = hand(&mut g, 0, "Annex Sentry");
    act(&mut g, Action::Cast(c));
    let mut saw_angel = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        saw_angel |= l.contains(&Action::Target(Target::Object(angel)));
        targeting(vec![Action::Target(Target::Object(lions))])(g)
    });
    assert!(!saw_angel);
    assert_eq!(g.obj(lions).zone, Zone::Exile);
    destroy(&mut g, c);
    assert_eq!(
        g.obj(lions).zone,
        Zone::Battlefield,
        "back when the Sentry leaves"
    );

    let mut g = game2();
    let black = put(&mut g, 1, "Blightbelly Rat");
    let white = put(&mut g, 1, "Savannah Lions");
    let c = hand(&mut g, 0, "Bone Shredder");
    act(&mut g, Action::Cast(c));
    let mut saw_black = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        saw_black |= l.contains(&Action::Target(Target::Object(black)));
        targeting(vec![Action::Target(Target::Object(white))])(g)
    });
    assert!(!saw_black);
    assert_eq!(g.obj(white).zone, Zone::Graveyard);
}

#[test]
fn grafted_butcher_pumps_phyrexians_and_returns_from_the_graveyard() {
    let mut g = game2();
    let rat = put(&mut g, 0, "Blightbelly Rat");
    let lions = put(&mut g, 0, "Savannah Lions");
    let b = cast_resolve(&mut g, "Grafted Butcher", vec![]);
    assert_eq!(g.power(rat), 3);
    assert!(g.keywords(rat).has(Keywords::MENACE));
    assert_eq!(g.power(lions), 2);
    destroy(&mut g, b);
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    act(&mut g, Action::ActivateWith(b, 0, lions));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert_eq!(g.obj(lions).zone, Zone::Graveyard);
}

/// Destroys `c` with a Hero's Downfall cast by player 0.
fn destroy(g: &mut Game, c: ObjId) {
    let d = hand(g, 0, "Hero's Downfall");
    act(g, Action::Cast(d));
    act(g, Action::Target(obj(c)));
    run(g, yes_or_first);
}
