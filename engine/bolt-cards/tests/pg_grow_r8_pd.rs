//! Pool-grow round 8 (lane PD): the 51 cards of grow_rounds.json[7]. Engine pieces in game/gr_pd.rs.
//! Cards whose text mentions opponents or players are also tested at 4 seats.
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

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn tapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// What casting `card` taps (its mana cost after reductions and taxes), resolved with `first`.
fn cost_paid(g: &mut Game, card: ObjId) -> usize {
    let before = tapped(g, card_owner(g, card));
    let p = card_owner(g, card);
    cast_with(g, card, first);
    tapped(g, p) - before
}

fn card_owner(g: &Game, c: ObjId) -> usize {
    g.obj(c).owner
}

fn ask_why(g: &Game) -> Option<String> {
    match g.decision.clone() {
        Some(Decision::LpPbAsk { why, .. }) => Some(format!("{why:?}")),
        _ => None,
    }
}

fn advance_to_main(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
    });
}

fn answer(g: &mut Game, a: Action) {
    act(g, a);
}

#[test]
fn every_round_eight_card_is_supported() {
    for &name in bolt_cards::scripts::PG_GROW_R8_PD_SCRIPTED {
        supported(name);
    }
}

/// Player 1 casts a blue instant in response to player 0's Seedtime.
fn seedtime_with_blue_response(n: usize, pendant: bool) -> Game {
    let mut g = game_n(n);
    if pendant {
        put(&mut g, n - 1, "Gerrard's Hourglass Pendant");
    }
    let seed = hand(&mut g, 0, "Seedtime");
    let opt = hand(&mut g, 1, "Opt");
    act(&mut g, Action::Cast(seed));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    act(&mut g, Action::Cast(opt));
    run(&mut g, first);
    g
}

#[test]
fn seedtime_takes_an_extra_turn_after_an_opponents_blue_spell() {
    for n in [2, 4] {
        let mut g = seedtime_with_blue_response(n, false);
        assert_eq!(g.extra_turns, vec![0]);
        advance(&mut g, |g| g.turn == 4);
        assert_eq!(g.active, 0, "{n} seats: the extra turn");
    }
    // Without a blue spell: no extra turn.
    let mut g = game2();
    let seed = hand(&mut g, 0, "Seedtime");
    cast_with(&mut g, seed, first);
    assert!(g.extra_turns.is_empty());
}

#[test]
fn seedtime_is_cast_only_during_your_turn() {
    let mut g = game2();
    let seed = hand(&mut g, 1, "Seedtime");
    g.start_turn(4, 1);
    advance_to_main(&mut g);
    assert!(g.legal_actions().contains(&Action::Cast(seed)));
    g.start_turn(5, 0);
    advance(&mut g, |g| g.pending == Pending::Priority(1));
    assert!(!g.legal_actions().contains(&Action::Cast(seed)));
}

#[test]
fn gerrards_hourglass_pendant_skips_extra_turns() {
    for n in [2, 4] {
        let mut g = seedtime_with_blue_response(n, true);
        advance(&mut g, |g| g.turn == 4);
        assert_eq!(g.active, 1, "{n} seats: the extra turn is skipped (CR 614.10)");
    }
}

#[test]
fn gerrards_hourglass_pendant_returns_permanents_that_died_this_turn_tapped() {
    let mut g = game2();
    let pendant = put(&mut g, 0, "Gerrard's Hourglass Pendant");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let wrath = hand(&mut g, 0, "Duneblast");
    let old = graveyard(&mut g, 0, "Serra Angel");
    cast_with(&mut g, wrath, no_or_first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    act(&mut g, Action::Activate(pendant, 0));
    run(&mut g, first);
    assert_eq!(g.obj(pendant).zone, Zone::Exile);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!(g.obj(bears).tapped);
    assert_eq!(g.obj(old).zone, Zone::Graveyard, "not put there this turn");
}

#[test]
fn duneblast_keeps_the_chosen_creature() {
    let mut g = game4();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let blast = hand(&mut g, 0, "Duneblast");
    act(&mut g, Action::Cast(blast));
    run(&mut g, |g| {
        if ask_why(g).as_deref() == Some("GrPdDuneblastKeep") {
            Action::Pick(mine)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    for t in theirs {
        assert_eq!(g.obj(t).zone, Zone::Graveyard);
    }
}

#[test]
fn ghoulish_procession_triggers_once_each_turn() {
    let mut g = game4();
    put(&mut g, 0, "Ghoulish Procession");
    for p in 0..4 {
        put(&mut g, p, "Grizzly Bears");
    }
    let blast = hand(&mut g, 0, "Duneblast");
    cast_with(&mut g, blast, no_or_first);
    assert_eq!(tokens(&g, 0, "Zombie"), 1);
    put(&mut g, 1, "Serra Angel");
    for x in g.permanents(0).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
    let blast = hand(&mut g, 0, "Duneblast");
    cast_with(&mut g, blast, no_or_first);
    assert_eq!(
        tokens(&g, 0, "Zombie"),
        0,
        "the Zombie died too, and no second trigger"
    );
}

#[test]
fn barrenton_medic_prevents_one_damage_to_a_player() {
    let mut g = game2();
    let medic = put(&mut g, 0, "Barrenton Medic");
    act(&mut g, Action::Activate(medic, 0));
    run(&mut g, pick(vec![Target::Player(0)]));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let before = life(&g)[0];
    cast_with(&mut g, bolt, pick(vec![Target::Player(0)]));
    assert_eq!(life(&g)[0], before - 2);
    // Untap it by putting a -1/-1 counter on it.
    assert!(g.obj(medic).tapped);
    act(&mut g, Action::Activate(medic, 1));
    run(&mut g, first);
    assert!(!g.obj(medic).tapped);
}

#[test]
fn karn_stops_opponents_artifacts_and_animates_one_until_your_next_turn() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let karn = put(&mut g, 0, "Karn, the Great Creator");
        g.objects[karn.0 as usize].loyalty = 5;
        let mine = put(&mut g, 0, "Sol Ring");
        let theirs = put(&mut g, n - 1, "Sol Ring");
        assert!(g.mana_sources(0).iter().any(|s| s.0 == mine));
        assert!(!g.mana_sources(n - 1).iter().any(|s| s.0 == theirs), "{n} seats");
        act(&mut g, Action::Loyalty(karn, 0));
        run(&mut g, pick(vec![Target::Object(mine)]));
        assert!(g.types_of(mine).creature);
        assert_eq!(g.power(mine), 1);
        g.start_turn(4, 1);
        assert!(g.types_of(mine).creature, "until your next turn");
        g.start_turn(5, 0);
        assert!(!g.types_of(mine).creature);
    }
}

#[test]
fn karn_minus_two_returns_an_exiled_artifact() {
    let mut g = game2();
    let karn = put(&mut g, 0, "Karn, the Great Creator");
    g.objects[karn.0 as usize].loyalty = 5;
    let ring = g.add_card(0, cid("Sol Ring"), Zone::Exile);
    act(&mut g, Action::Loyalty(karn, 1));
    run(&mut g, |g| {
        if ask_why(g).as_deref() == Some("GrPdKarnExiled") {
            Action::Pick(ring)
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(ring).zone, Zone::Hand);
}

#[test]
fn ninja_pizza_foods_tap_for_any_color() {
    let mut g = game2();
    put(&mut g, 0, "Ninja Pizza");
    let food = put(&mut g, 0, "Experimental Confectioner");
    let _ = food;
    let foods: Vec<ObjId> = g.permanents(0).filter(|&x| g.def_of(x).name == "Food").collect();
    assert!(foods.is_empty(), "put directly: no enters trigger");
    let conf = hand(&mut g, 0, "Experimental Confectioner");
    cast_with(&mut g, conf, first);
    let food = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Food")
        .expect("a Food");
    let m = g
        .mana_sources(0)
        .into_iter()
        .find(|s| s.0 == food)
        .expect("a mana source");
    assert_eq!(m.1.colors, [true; 5]);
}

#[test]
fn grinding_station_untaps_when_an_artifact_enters() {
    let mut g = game2();
    let station = put(&mut g, 0, "Grinding Station");
    g.objects[station.0 as usize].tapped = true;
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, yes_or_first);
    assert!(!g.obj(station).tapped);
}

#[test]
fn tragic_slip_is_minus_thirteen_with_morbid() {
    let mut g = game2();
    let giant = put(&mut g, 1, "Serra Angel");
    let slip = hand(&mut g, 0, "Tragic Slip");
    cast_with(&mut g, slip, pick(vec![Target::Object(giant)]));
    assert_eq!(g.obj(giant).zone, Zone::Battlefield, "-1/-1 only");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(bears)]));
    let slip = hand(&mut g, 0, "Tragic Slip");
    cast_with(&mut g, slip, pick(vec![Target::Object(giant)]));
    assert_eq!(g.obj(giant).zone, Zone::Graveyard, "morbid");
}

#[test]
fn monumental_corruption_draws_and_loses_per_your_artifact() {
    let mut g = game4();
    for _ in 0..3 {
        put(&mut g, 0, "Sol Ring");
    }
    let mc = hand(&mut g, 0, "Monumental Corruption");
    let (h, l) = (g.players[2].hand.len(), life(&g)[2]);
    cast_with(&mut g, mc, pick(vec![Target::Player(2)]));
    assert_eq!(g.players[2].hand.len(), h + 3);
    assert_eq!(life(&g)[2], l - 3);
}

#[test]
fn vivien_mills_and_picks_creatures_then_sacrifices_to_search() {
    let mut g = game2();
    let viv = put(&mut g, 0, "Vivien on the Hunt");
    g.objects[viv.0 as usize].loyalty = 5;
    let a = top(&mut g, 0, "Grizzly Bears");
    let b = top(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Loyalty(viv, 1));
    let mut picked = 0;
    run(&mut g, |g| {
        if ask_why(g).as_deref() == Some("GrPdVivienMilled") {
            picked += 1;
            if picked == 1 {
                Action::Pick(b)
            } else {
                Action::No
            }
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(b).zone, Zone::Hand);
    assert_eq!(g.obj(a).zone, Zone::Graveyard, "the player stopped");
    // +2 next turn: sacrifice a 2-drop for a 3-drop.
    g.start_turn(5, 0);
    advance_to_main(&mut g);
    let bears = put(&mut g, 0, "Savannah Lions");
    let giant = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    act(&mut g, Action::Loyalty(viv, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if ask_why(g).as_deref() == Some("GrPdVivienSacrifice") {
            Action::Pick(bears)
        } else if l.contains(&Action::Pick(giant)) {
            Action::Pick(giant)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(giant).zone, Zone::Battlefield);
}

#[test]
fn into_the_pit_casts_the_top_card_by_sacrificing_a_nonland_permanent() {
    let mut g = game2();
    put(&mut g, 0, "Into the Pit");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let giant = top(&mut g, 0, "Serra Angel");
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastWith(giant, bears)));
    assert!(!l.contains(&Action::Cast(giant)));
    act(&mut g, Action::CastWith(giant, bears));
    run(&mut g, first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(giant).zone, Zone::Battlefield);
}

#[test]
fn the_tomb_of_aclazotz_casts_a_creature_from_the_graveyard_with_finality() {
    let mut g = game2();
    let journal = put(&mut g, 0, "Tarrian's Journal // The Tomb of Aclazotz");
    act(&mut g, Action::Activate(journal, 1));
    run(&mut g, first);
    assert_eq!(g.def_of(journal).name, "The Tomb of Aclazotz");
    g.objects[journal.0 as usize].tapped = false;
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    assert!(!g
        .legal_actions()
        .contains(&Action::CastFromGraveyardAs(bears, bolt_core::game::TOMB_CAST)));
    act(&mut g, Action::Activate(journal, 0));
    run(&mut g, first);
    act(
        &mut g,
        Action::CastFromGraveyardAs(bears, bolt_core::game::TOMB_CAST),
    );
    run(&mut g, first);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!(g.obj(bears).finality);
    assert!(g.has_subtype(bears, "Vampire"));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Exile, "finality");
}

#[test]
fn activated_sleeper_copies_a_creature_that_died_this_turn() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    let old = graveyard(&mut g, 0, "Savannah Lions");
    let sleeper = hand(&mut g, 0, "Activated Sleeper");
    act(&mut g, Action::Cast(sleeper));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        if let Some(Decision::EnterAsCopy { .. }) = g.decision {
            offered = g.legal_actions();
            Action::Pick(bears)
        } else {
            first(g)
        }
    });
    assert!(offered.contains(&Action::Pick(bears)));
    assert!(!offered.contains(&Action::Pick(old)), "not put there this turn");
    assert_eq!(g.def_of(sleeper).name, "Grizzly Bears");
    assert!(g.has_subtype(sleeper, "Phyrexian"));
}

#[test]
fn meren_returns_or_bounces_by_experience() {
    let mut g = game2();
    let meren = put(&mut g, 0, "Meren of Clan Nel Toth");
    let _ = meren;
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(bears)]));
    assert_eq!(g.grpd.experience[0], 1);
    let wurm = graveyard(&mut g, 0, "Serra Angel");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.step, Step::End);
    run(&mut g, pick(vec![Target::Object(wurm)]));
    assert_eq!(g.obj(wurm).zone, Zone::Hand, "mana value 5 > 1 experience");
}

#[test]
fn yenna_copies_an_enchantment_as_a_nonlegendary_token() {
    let mut g = game2();
    let yenna = put(&mut g, 0, "Yenna, Redtooth Regent");
    let ench = put(&mut g, 0, "Ghoulish Procession");
    act(&mut g, Action::Activate(yenna, 0));
    run(&mut g, pick(vec![Target::Object(ench)]));
    assert_eq!(tokens(&g, 0, "Ghoulish Procession"), 1);
    assert!(g.obj(yenna).tapped, "not an Aura: Yenna stays tapped");
    // Now two share the name: no legal target.
    g.objects[yenna.0 as usize].tapped = false;
    assert!(!g.legal_actions().contains(&Action::Activate(yenna, 0)));
}

#[test]
fn tezzeret_untaps_and_counters_an_artifact_creature() {
    let mut g = game2();
    let tez = put(&mut g, 0, "Tezzeret, Cruel Captain");
    g.objects[tez.0 as usize].loyalty = 4;
    let golem = put(&mut g, 0, "Ornithopter");
    g.objects[golem.0 as usize].tapped = true;
    act(&mut g, Action::Loyalty(tez, 0));
    run(&mut g, pick(vec![Target::Object(golem)]));
    assert!(!g.obj(golem).tapped);
    assert_eq!(g.power(golem), 1);
}

#[test]
fn bone_shards_sacrifices_a_creature_or_discards() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let card = hand(&mut g, 0, "Serra Angel");
    let shards = hand(&mut g, 0, "Bone Shards");
    let target = put(&mut g, 1, "Serra Angel");
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastWith(shards, bears)));
    assert!(l.contains(&Action::CastWith(shards, card)));
    assert!(
        !l.contains(&Action::CastWith(shards, ring)),
        "an artifact isn't a creature"
    );
    act(&mut g, Action::CastWith(shards, card));
    run(&mut g, pick(vec![Target::Object(target)]));
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert_eq!(g.obj(target).zone, Zone::Graveyard);
}

#[test]
fn dina_gets_the_sacrificed_creatures_power() {
    let mut g = game2();
    let dina = put(&mut g, 0, "Dina, Soul Steeper");
    let giant = put(&mut g, 0, "Serra Angel");
    let p0 = g.power(dina);
    act(&mut g, Action::ActivateWith(dina, 0, giant));
    run(&mut g, first);
    assert_eq!(g.power(dina), p0 + 4);
}

#[test]
fn oswald_finds_an_artifact_with_one_more_mana_value() {
    let mut g = game2();
    let oswald = put(&mut g, 0, "Oswald Fiddlebender");
    let ring = put(&mut g, 0, "Sol Ring");
    let two = g.add_card(0, cid("Mind Stone"), Zone::Library);
    act(&mut g, Action::ActivateWith(oswald, 0, ring));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(two)) {
            Action::Pick(two)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(two).zone, Zone::Battlefield);
}

#[test]
fn ajanis_chosen_may_attach_an_entering_aura_to_the_cat() {
    let mut g = game2();
    put(&mut g, 0, "Ajani's Chosen");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let aura = hand(&mut g, 0, "Strength of the Harvest // Haven of the Harvest");
    cast_with(&mut g, aura, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(bears))) {
            Action::Target(Target::Object(bears))
        } else {
            yes_or_first(g)
        }
    });
    let cat = g
        .permanents(0)
        .find(|&x| g.is_token(x) && g.def_of(x).name == "Cat")
        .expect("a Cat");
    assert_eq!(g.obj(aura).attached_to.map(|a| a.0), Some(cat));
}

#[test]
fn thran_vigil_counts_a_creature_card_leaving_your_graveyard_on_your_turn() {
    let mut g = game2();
    put(&mut g, 0, "Thran Vigil");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let card = graveyard(&mut g, 0, "Serra Angel");
    let ld = hand(&mut g, 0, "Life // Death");
    act(&mut g, Action::CastOmen(ld));
    run(&mut g, pick(vec![Target::Object(card), Target::Object(bears)]));
    assert_eq!(g.obj(card).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).counters + g.obj(card).counters, 1);
}

#[test]
fn she_hulk_deals_the_damage_once_each_turn() {
    let mut g = game2();
    let jen = put(&mut g, 0, "Jennifer Walters // The Sensational She-Hulk");
    act(&mut g, Action::Activate(jen, 0));
    run(&mut g, first);
    assert_eq!(g.def_of(jen).name, "The Sensational She-Hulk");
    let bears = put(&mut g, 0, "Serra Angel");
    let before = life(&g)[1];
    for _ in 0..2 {
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(Target::Object(bears)))
                && g.items.iter().all(|i| i.source != jen)
                && g.triggered.is_empty()
            {
                Action::Target(Target::Object(bears))
            } else if l.contains(&Action::Target(Target::Player(1))) {
                Action::Target(Target::Player(1))
            } else {
                yes_or_first(g)
            }
        });
    }
    assert_eq!(life(&g)[1], before - 3, "only once each turn");
}

#[test]
fn gerrards_pendant_returns_them_entering_tapped() {
    // "Return ... tapped" is a replacement (CR 614.1c): it was never untapped on the battlefield.
    let mut g = game2();
    let pendant = put(&mut g, 0, "Gerrard's Hourglass Pendant");
    let blast = hand(&mut g, 0, "Duneblast");
    let bears = put(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, blast, no_or_first);
    act(&mut g, Action::Activate(pendant, 0));
    run(&mut g, first);
    assert!(g.obj(bears).tapped);
    assert!(g.grpd.enter_tapped.is_empty());
}

#[test]
fn innocent_blood_chooses_in_turn_order_then_sacrifices_together() {
    for n in [2, 4] {
        let mut g = game_n(n);
        put(&mut g, 0, "Midnight Reaper");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let theirs: Vec<(ObjId, ObjId)> = (1..n)
            .map(|p| (put(&mut g, p, "Grizzly Bears"), put(&mut g, p, "Savannah Lions")))
            .collect();
        let blood = hand(&mut g, 0, "Innocent Blood");
        act(&mut g, Action::Cast(blood));
        let mut askers = Vec::new();
        let mut boards = Vec::new();
        run(&mut g, |g| {
            if let Some(Decision::LpPbAsk { player, why, .. }) = g.decision.clone() {
                if format!("{why:?}") == "GrPdEachSacrifice" {
                    askers.push(player);
                    boards.push(g.battlefield.len());
                    return if player == 0 {
                        Action::Pick(mine)
                    } else {
                        Action::Pick(theirs[player - 1].1)
                    };
                }
            }
            first(g)
        });
        assert_eq!(askers, (0..n).collect::<Vec<_>>(), "{n} seats: turn order");
        assert!(
            boards.windows(2).all(|w| w[0] == w[1]),
            "nothing is sacrificed until all chose"
        );
        assert_eq!(g.obj(mine).zone, Zone::Graveyard);
        for &(b, l) in &theirs {
            assert_eq!(g.obj(b).zone, Zone::Battlefield);
            assert_eq!(g.obj(l).zone, Zone::Graveyard);
        }
    }
}
