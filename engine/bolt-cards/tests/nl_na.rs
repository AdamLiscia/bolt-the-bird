//! NL league decks, lane NA. Scripts in src/scripts/nl_na.rs. Helpers copied from
//! tests/trc_tb.rs.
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
    game_with(n, 5)
}

/// `game_n` with `k` of each basic land per player.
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

fn game2() -> Game {
    game_n(2)
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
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

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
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

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
    });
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.

#[test]
fn every_lane_nl_na_card_is_supported() {
    // Parked (each needs a bolt-core piece): Dr. Beverly Crusher (life-gain trigger doubler),
    // Withering Curse (no spell-level Infusion else), Child of Alara (DestroyAllNonland lets them
    // regenerate), Overseer of the Damned (no nontoken-opponent-creature-dies trigger), Winged
    // Words (no "control a creature with flying" reduction), Fervent Charge (no per-attacker
    // +2/+2), Transit Mage (no artifact mv 4-or-5 search), Hindering Light (no "targets you or a
    // permanent you control" filter), Little Bear (no counter if the target is a Bear), Spirit of
    // the Labyrinth (draw limit is opponents-only), Sea Gate Loremaster (no draw per Ally you
    // control), Ondu Cleric (life per Ally counts every player's), Aegis Angel (no "for as long as
    // you control this creature" grant), Erratic Portal (no bounce-unless-pays), Cavalry Pegasus
    // (no grant to attacking Humans only).
    for name in bolt_cards::scripts::NL_NA_SCRIPTED {
        supported(name);
    }
}

#[test]
fn owlbear_draws_on_entering() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Owlbear");
    let before = g.players[0].hand.len();
    cast_with(&mut g, o, first);
    assert_eq!(named(&g, 0, "Owlbear").len(), 1);
    assert_eq!(g.players[0].hand.len(), before); // -1 cast, +1 draw
}

#[test]
fn gigantic_big_bear_cant_be_countered() {
    let g = game2();
    let def = &g.defs[cid("Gigantic Big Bear")];
    assert!(def.uncounterable);
    assert!(def.keywords.has(Keywords::HEXPROOF) && def.keywords.has(Keywords::HASTE));
}

#[test]
fn steady_progress_proliferates_then_draws() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].counters = 1;
    let sp = hand(&mut g, 0, "Steady Progress");
    let before = g.players[0].hand.len();
    let mut answers = vec![Action::Pick(bear), Action::Yes].into_iter();
    cast_with(&mut g, sp, move |g| {
        let l = g.legal_actions();
        answers.next().filter(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert_eq!(g.obj(bear).counters, 2);
    assert_eq!(g.players[0].hand.len(), before);
}

#[test]
fn atomize_destroys_a_nonland_permanent_and_proliferates() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    g.objects[mine.0 as usize].counters = 1;
    let theirs = put(&mut g, 1, "Sol Ring");
    let a = hand(&mut g, 0, "Atomize");
    let mut answers = vec![
        Action::Target(Target::Object(theirs)),
        Action::Pick(mine),
        Action::Yes,
    ]
    .into_iter();
    cast_with(&mut g, a, move |g| {
        let l = g.legal_actions();
        answers.next().filter(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert!(named(&g, 1, "Sol Ring").is_empty());
    assert_eq!(g.obj(mine).counters, 2);
}

#[test]
fn quarrel_has_my_creature_deal_its_power_to_theirs() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Owlbear");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let q = hand(&mut g, 0, "Quarrel");
    cast_with(
        &mut g,
        q,
        pick(vec![Target::Object(mine), Target::Object(theirs)]),
    );
    assert!(named(&g, 1, "Grizzly Bears").is_empty());
    assert!(!named(&g, 0, "Owlbear").is_empty());
}
/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

fn attach(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks), through combat damage, answering every
/// choice with the first legal one.
fn attack(g: &mut Game, attacker: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    if g.multi_combat {
        act(g, Action::AttackPlayer(attacker, q));
    } else {
        act(g, Action::Attack(attacker));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// The top `n` cards of `p`'s library (top first).
fn top_cards(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    g.players[p].library.iter().rev().take(n).copied().collect()
}

/// Kills `victim` with player 0's Murder, answering the dies trigger with `f`.
fn murder(g: &mut Game, victim: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, |g: &Game| f(g));
}

#[test]
fn sandstone_oracle_draws_up_to_the_chosen_opponents_hand() {
    let mut g = game2();
    for _ in 0..5 {
        hand(&mut g, 1, "Plains");
    }
    let o = hand(&mut g, 0, "Sandstone Oracle");
    cast_with(&mut g, o, first);
    assert_eq!(g.players[0].hand.len(), g.players[1].hand.len());
}

#[test]
fn skyknight_vanguard_brings_an_attacking_soldier() {
    let mut g = game2();
    let k = put(&mut g, 0, "Skyknight Vanguard");
    attack(&mut g, k, 1);
    let soldiers: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(soldiers.len(), 1);
    assert_eq!(g.players[1].life, 38, "the Vanguard and the Soldier both hit");
}

#[test]
fn jund_panorama_fetches_a_basic_swamp_mountain_or_forest_tapped() {
    let mut g = game2();
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    let p = put(&mut g, 0, "Jund Panorama");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert!(named(&g, 0, "Jund Panorama").is_empty());
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
    assert!(g.obj(forest).tapped);
}

#[test]
fn greenseeker_discards_to_find_a_basic_land() {
    let mut g = game2();
    let gs = put(&mut g, 0, "Greenseeker");
    let junk = hand(&mut g, 0, "Grizzly Bears");
    let before = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(gs, 0, junk));
    settle(&mut g);
    assert_eq!(g.obj(junk).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before, "-1 discarded, +1 basic land");
}

#[test]
fn demon_of_loathing_makes_the_damaged_player_sacrifice() {
    let mut g = multi(3);
    let d = put(&mut g, 0, "Demon of Loathing");
    let b1 = put(&mut g, 1, "Grizzly Bears");
    let b2 = put(&mut g, 2, "Grizzly Bears");
    attack(&mut g, d, 2);
    assert_eq!(g.players[2].life, 33);
    assert_eq!(g.obj(b2).zone, Zone::Graveyard, "the damaged player sacrifices");
    assert_eq!(g.obj(b1).zone, Zone::Battlefield);
}

#[test]
fn copper_host_crusher_is_a_hexproof_trampler() {
    let g = game2();
    let k = g.defs[cid("Copper Host Crusher")].keywords;
    assert!(k.has(Keywords::HEXPROOF) && k.has(Keywords::TRAMPLE));
}

#[test]
fn tocatli_honor_guard_stops_enter_triggers() {
    let mut g = game2();
    put(&mut g, 1, "Tocatli Honor Guard");
    let o = hand(&mut g, 0, "Owlbear");
    let before = g.players[0].hand.len();
    cast_with(&mut g, o, first);
    assert_eq!(g.players[0].hand.len(), before - 1, "no Keen Senses draw");
}

#[test]
fn blade_historian_gives_attackers_double_strike() {
    let mut g = game2();
    put(&mut g, 0, "Blade Historian");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, b, 1);
    assert_eq!(g.players[1].life, 36);
}

#[test]
fn friendly_teddy_has_each_player_draw_when_it_dies() {
    let mut g = game2();
    let t = put(&mut g, 0, "Friendly Teddy");
    let (h0, h1) = (g.players[0].hand.len(), g.players[1].hand.len());
    murder(&mut g, t, first);
    assert_eq!(g.players[0].hand.len(), h0 + 1);
    assert_eq!(g.players[1].hand.len(), h1 + 1);
}

#[test]
fn long_bodied_grey_dog_brings_a_tapped_treasure() {
    let mut g = game2();
    let d = hand(&mut g, 0, "Long-Bodied Grey Dog");
    cast_with(&mut g, d, first);
    let t = tokens(&g, 0, "Treasure");
    assert_eq!(t.len(), 1);
    assert!(g.obj(t[0]).tapped);
}

#[test]
fn vampire_of_the_dire_moon_has_deathtouch_and_lifelink() {
    let g = game2();
    let k = g.defs[cid("Vampire of the Dire Moon")].keywords;
    assert!(k.has(Keywords::DEATHTOUCH) && k.has(Keywords::LIFELINK));
}

#[test]
fn impervious_greatwurm_has_convoke_and_indestructible() {
    let g = game2();
    let d = &g.defs[cid("Impervious Greatwurm")];
    assert!(d.mana_ext.convoke && d.keywords.has(Keywords::INDESTRUCTIBLE));
}

fn cascades_into_bears(name: &str) {
    let mut g = game2();
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let lib = &mut g.players[0].library;
    lib.retain(|&x| x != bears);
    lib.push(bears); // on top
    let c = hand(&mut g, 0, name);
    act(&mut g, Action::Cast(c));
    for _ in 0..50 {
        if g.legal_actions().contains(&Action::Cast(bears)) {
            act(&mut g, Action::Cast(bears));
            break;
        }
        step(&mut g);
    }
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "{name} cascades");
    assert_eq!(named(&g, 0, name).len(), 1);
}

#[test]
fn maelstrom_colossus_cascades() {
    cascades_into_bears("Maelstrom Colossus");
}

#[test]
fn annoyed_altisaur_cascades() {
    cascades_into_bears("Annoyed Altisaur");
}

#[test]
fn audacious_thief_draws_and_loses_one_on_attack() {
    let mut g = game2();
    let t = put(&mut g, 0, "Audacious Thief");
    let h = g.players[0].hand.len();
    attack(&mut g, t, 1);
    assert_eq!(g.players[0].hand.len(), h + 1);
    assert_eq!(g.players[0].life, 39);
}

#[test]
fn hinterland_sanctifier_gains_one_per_other_creature() {
    let mut g = game2();
    put(&mut g, 0, "Hinterland Sanctifier");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.players[0].life, 41);
}

fn gain_life_grows(name: &str) -> ObjId {
    let mut g = game2();
    let x = put(&mut g, 0, name);
    put(&mut g, 0, "Hinterland Sanctifier");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.obj(x).counters, 1, "{name}");
    x
}

#[test]
fn mj_grows_on_life_gain() {
    gain_life_grows("MJ, Rising Star");
}

#[test]
fn trelasarra_grows_and_scries_on_life_gain() {
    gain_life_grows("Trelasarra, Moon Dancer");
}

fn taps_a_creature_for_any_color(name: &str, ability: usize) {
    let mut g = game2();
    let src = put(&mut g, 0, name);
    let elf = put(&mut g, 0, "Grizzly Bears");
    let n = g.players[0].pool.len();
    act(&mut g, Action::ActivateWith(src, ability, elf));
    settle(&mut g);
    assert!(g.obj(elf).tapped && g.obj(src).tapped, "{name}");
    assert_eq!(g.players[0].pool.len(), n + 1);
}

#[test]
fn loam_dryad_taps_another_creature_for_mana() {
    taps_a_creature_for_any_color("Loam Dryad", 0);
}

#[test]
fn saruli_caretaker_taps_another_creature_for_mana() {
    taps_a_creature_for_any_color("Saruli Caretaker", 0);
}

#[test]
fn holdout_settlement_taps_a_creature_for_any_color() {
    taps_a_creature_for_any_color("Holdout Settlement", 0);
}

#[test]
fn survivors_encampment_taps_a_creature_for_any_color() {
    taps_a_creature_for_any_color("Survivors' Encampment", 0);
}

#[test]
fn walking_atlas_puts_a_land_from_hand() {
    let mut g = game2();
    let w = put(&mut g, 0, "Walking Atlas");
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Pick(f), Action::Yes]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(f).zone, Zone::Battlefield);
}

#[test]
fn elvish_piper_puts_a_creature_from_hand() {
    let mut g = game2();
    let e = put(&mut g, 0, "Elvish Piper");
    let c = hand(&mut g, 0, "Copper Host Crusher");
    act(&mut g, Action::Activate(e, 0));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Pick(c), Action::Yes]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

#[test]
fn enter_the_enigma_makes_a_creature_unblockable_and_draws() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Enter the Enigma");
    let h = g.players[0].hand.len();
    cast_with(&mut g, e, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::UNBLOCKABLE));
    assert_eq!(g.players[0].hand.len(), h);
}

#[test]
fn assault_intercessor_drains_two_when_an_opponents_creature_dies() {
    let mut g = game2();
    put(&mut g, 0, "Assault Intercessor");
    let b = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, b, first);
    assert_eq!(g.players[1].life, 38);
}

#[test]
fn venser_returns_a_permanent_to_hand() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let v = hand(&mut g, 0, "Venser, Shaper Savant");
    cast_with(&mut g, v, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Hand);
}

#[test]
fn thalia_heretic_cathar_taps_opposing_creatures_and_nonbasics() {
    let mut g = game2();
    put(&mut g, 0, "Thalia, Heretic Cathar");
    turn_of(&mut g, 4, 1);
    let b = hand(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, b, first);
    let land = hand(&mut g, 1, "Holdout Settlement");
    act(&mut g, Action::PlayLand(land));
    assert!(g.obj(b).tapped && g.obj(land).tapped);
}

#[test]
fn kykar_makes_spirits_that_sacrifice_for_red() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kykar, Wind's Fury");
    let sp = hand(&mut g, 0, "Steady Progress");
    cast_with(&mut g, sp, first);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 1);
    let n = g.players[0].pool.len();
    act(&mut g, Action::ActivateWith(k, 0, spirits[0]));
    settle(&mut g);
    assert!(tokens(&g, 0, "Spirit").is_empty());
    assert_eq!(g.players[0].pool.len(), n + 1);
}

#[test]
fn coastal_piracy_may_draw_on_combat_damage() {
    let mut g = game2();
    put(&mut g, 0, "Coastal Piracy");
    let b = put(&mut g, 0, "Grizzly Bears");
    let h = g.players[0].hand.len();
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        if g.legal_actions().contains(&Action::Yes) {
            act(&mut g, Action::Yes);
        } else {
            step(&mut g);
        }
    }
    assert_eq!(g.players[0].hand.len(), h + 1);
    assert_eq!(g.players[1].life, 38);
}

#[test]
fn snowfield_sinkhole_enters_tapped_for_w_or_b() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Snowfield Sinkhole");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert!(g.def_of(l).mana.is_some());
}

#[test]
fn wilson_is_uncounterable_with_ward_two() {
    let g = game2();
    let d = &g.defs[cid("Wilson, Refined Grizzly")];
    assert!(d.uncounterable && d.ward.is_some());
    assert!(d.keywords.has(Keywords::TRAMPLE) && d.keywords.has(Keywords::REACH));
}

#[test]
fn erinis_returns_a_land_from_the_graveyard_on_attack() {
    let mut g = game2();
    let e = put(&mut g, 0, "Erinis, Gloom Stalker");
    let land = graveyard(&mut g, 0, "Forest");
    attack(&mut g, e, 1);
    assert_eq!(g.obj(land).zone, Zone::Battlefield);
}

#[test]
fn lantern_scout_gives_your_creatures_lifelink_on_rally() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let l = hand(&mut g, 0, "Lantern Scout");
    cast_with(&mut g, l, first);
    assert!(g.keywords(b).has(Keywords::LIFELINK));
}

#[test]
fn seascape_aerialist_may_give_allies_flying() {
    let mut g = game2();
    let scout = put(&mut g, 0, "Lantern Scout");
    let b = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Seascape Aerialist");
    cast_with(&mut g, a, yes_or_first);
    assert!(g.keywords(scout).has(Keywords::FLYING) && g.keywords(a).has(Keywords::FLYING));
    assert!(!g.keywords(b).has(Keywords::FLYING), "Allies only");
}

#[test]
fn theoden_gives_double_strike_when_a_human_enters() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Théoden, King of Rohan");
    cast_with(&mut g, t, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::DOUBLE_STRIKE));
    let thief = hand(&mut g, 0, "Audacious Thief"); // a Human
    let o = named(&g, 0, "Théoden, King of Rohan")[0];
    cast_with(&mut g, thief, pick(vec![Target::Object(o)]));
    assert!(g.keywords(o).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn bruse_tarl_gives_double_strike_and_lifelink_on_enter_and_attack() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Bruse Tarl, Boorish Herder");
    cast_with(&mut g, t, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::DOUBLE_STRIKE) && g.keywords(b).has(Keywords::LIFELINK));

    let mut g = game2();
    let bruse = put(&mut g, 0, "Bruse Tarl, Boorish Herder");
    attack(&mut g, bruse, 1);
    let p = g.power(bruse);
    assert_eq!(
        g.players[1].life,
        40 - 2 * p,
        "double strike on the attack trigger"
    );
    assert_eq!(g.players[0].life, 40 + 2 * p, "lifelink");
}

#[test]
fn polluted_bonds_drains_the_player_whose_land_entered() {
    let mut g = multi(3);
    put(&mut g, 0, "Polluted Bonds");
    turn_of(&mut g, 4, 2);
    let land = hand(&mut g, 2, "Forest");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!(life(&g), vec![42, 40, 38]);
}

#[test]
fn primeval_herald_fetches_a_basic_tapped_on_enter_and_attack() {
    let mut g = game2();
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.def_of(x).name == "Plains").count();
    let n = lands(&g);
    let h = hand(&mut g, 0, "Primeval Herald");
    cast_with(&mut g, h, yes_or_first);
    assert_eq!(lands(&g), n + 1, "on entering");
    let mut g = game2();
    let n = lands(&g);
    let h = put(&mut g, 0, "Primeval Herald");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(h));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        if g.legal_actions().contains(&Action::Yes) {
            act(&mut g, Action::Yes);
        } else {
            step(&mut g);
        }
    }
    assert_eq!(lands(&g), n + 1, "on attacking");
}

#[test]
fn mother_bear_exiles_from_the_graveyard_for_two_bears() {
    let mut g = game2();
    let m = graveyard(&mut g, 0, "Mother Bear");
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(g.obj(m).zone, Zone::Exile);
    assert_eq!(tokens(&g, 0, "Bear").len(), 2);
}

#[test]
fn primaris_eliminator_destroys_or_shrinks_a_players_creatures() {
    let mut g = multi(3);
    let b1 = put(&mut g, 1, "Grizzly Bears");
    let b2 = put(&mut g, 2, "Grizzly Bears");
    let p = hand(&mut g, 0, "Primaris Eliminator");
    act(&mut g, Action::Cast(p));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    common::resolve_all(&mut g, &[Action::Mode(1), Action::Target(Target::Player(2))]);
    assert_eq!(
        g.obj(b2).zone,
        Zone::Graveyard,
        "-2/-2 to the target player's creatures"
    );
    assert_eq!(g.obj(b1).zone, Zone::Battlefield);
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let p = hand(&mut g, 0, "Primaris Eliminator");
    act(&mut g, Action::Cast(p));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    common::resolve_all(&mut g, &[Action::Mode(0), Action::Target(Target::Object(b))]);
    assert_eq!(g.obj(b).zone, Zone::Graveyard, "destroy");
}
