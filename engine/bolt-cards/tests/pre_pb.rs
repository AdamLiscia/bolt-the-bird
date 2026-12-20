//! NL Commander precons, lane PB. Scripts in src/scripts/pre_pb.rs. Helpers copied from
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

/// A second draw this turn (the draw step was the first), as tests/trc_ta.rs.
fn second_draw(g: &mut Game) {
    let sailor = put(g, 0, "Spectral Sailor");
    act(g, Action::Activate(sailor, 0));
    settle(g);
}

// Parked (need bolt-core pieces; see the lane report). Kept parked from week_wa: Arcane
// Bombardment, Blazing Archon, Bloodthirsty Adversary, Crackling Spellslinger, Curse of the Swine,
// Deep Analysis, Eris, Finale of Revelation, Forger's Foundry, Glass-Cast Heart, Kaza, Leyline
// Dowser, Lock and Load, Mana Geyser, Midnight Clock, Octavia, Pteramander, Pyretic Charge, Radical
// Idea, Rousing Refrain, Smoldering Stagecoach, Stella Lee, Thunderclap Drake, Volcanic Torrent.
// Lane PB parks: Shiko and Narset (copy only if the spell targets), Clavileño (granted dies
// trigger + type change), Order of Sacred Dusk and Merchant of Truth (granted exalted), Empyrial
// Plate (no per-card-in-your-hand scale), Rubblehulk (bloodrush), Seeds of Renewal (undaunted),
// Sidar Kondo (flanking), Follow the Bodies (gravestorm), Manaform Hellkite (mana spent, not mana
// value; end-step exile), Oathsworn Vampire (gy cast if you gained life), Dusk Legion Sergeant
// (granted persist), Crossway Troublemakers (attacking-Vampires scope), Mavren Fein (nontoken-only
// attack trigger), Carmen (a player sacrificing Carmen itself; mv <= power reanimation), Redemption
// Choir (coven trigger condition), March of the Canonized (devotion condition), Sorin, Lord of
// Innistrad (+1/+0 emblem; -6 steal), Bloodtracker (draw per +1/+1 counter on leaving), Killer
// Service (pay and sacrifice a token as one cost), Aligned Heart (tokens per rally counter),
// Adaptive Training Post (charge-counter cap), Master of Dark Rites and Voldaren Estate (Vampire/
// Cleric/Demon mana restriction; Blood cost per Vampire), Treacherous Terrain (damage per that
// player's lands), Realm Seekers (counters per cards in all hands), Compulsive Research (discard
// unless a land), Oblation, Olivia's Wrath, Wave of Reckoning, Reverse the Sands, Timothar, Promise
// of Aclazotz, Akroan Horse, Assault Suit, Entrapment Maneuver, Prismatic Geoscope, Oath of Druids,
// Gwafa Hazid, Esix, Innocuous Researcher, Serene Sleuth (goad count), Tezzeret, Betrayer of Flesh,
// Tangletrove Kelp, Armed with Proof, Disorder in the Court, Aerial Extortionist, Sophia, Lier,
// Will of the Jeskai, Velomachus Lorehold, Voracious Bibliophile, Transcendent Dragon, Transforming
// Flourish, Sublime Epiphany, Baral and Kari Zev, Tempest Technique, Magma Opus.
#[test]
fn every_lane_pre_pb_card_is_supported() {
    for &name in bolt_cards::scripts::PRE_PB_SCRIPTED {
        supported(name);
    }
}

#[test]
fn morska_investigates_each_upkeep_and_grows_on_the_second_draw() {
    let mut g = game2();
    let m = put(&mut g, 0, "Morska, Undersea Sleuth");
    assert_eq!(g.power(m), 2);
    second_draw(&mut g);
    assert_eq!(g.power(m), 4, "two +1/+1 counters");
    turn_of(&mut g, 5, 0);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn magnifying_glass_investigates_for_four() {
    let mut g = game2();
    let glass = put(&mut g, 0, "Magnifying Glass");
    act(&mut g, Action::Activate(glass, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    assert!(g.obj(glass).tapped);
}

#[test]
fn search_the_premises_investigates_per_attacker() {
    let mut g = game2();
    put(&mut g, 0, "Search the Premises");
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    g.start_turn(4, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(tokens(&g, 0, "Clue").len(), 2);
}

#[test]
fn whirler_rogue_makes_thopters_that_tap_to_make_a_creature_unblockable() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Whirler Rogue");
    cast_with(&mut g, w, first);
    let t = tokens(&g, 0, "Thopter");
    assert_eq!(t.len(), 2);
    for &x in &t {
        g.objects[x.0 as usize].since_turn = 0;
    }
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(w, 0, t[0]));
    run(&mut g, pick(vec![Target::Object(bear), Target::Object(t[1])]));
    assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
    assert!(t.iter().all(|&x| g.obj(x).tapped));
}

#[test]
fn dusk_legion_zealot_draws_and_loses_one() {
    let mut g = game2();
    let size = g.players[0].hand.len();
    let z = hand(&mut g, 0, "Dusk Legion Zealot");
    cast_with(&mut g, z, first);
    assert_eq!(g.players[0].hand.len(), size + 1);
    assert_eq!(life(&g), vec![39, 40]);
}

#[test]
fn martyr_of_dusk_leaves_a_lifelink_vampire() {
    let mut g = game2();
    let m = put(&mut g, 0, "Martyr of Dusk");
    murder(&mut g, m, first);
    let v = tokens(&g, 0, "Vampire");
    assert_eq!(v.len(), 1);
    assert!(g.keywords(v[0]).has(Keywords::LIFELINK));
}

#[test]
fn falkenrath_noble_drains_on_any_creature_death_including_its_own() {
    let mut g = game2();
    let n = put(&mut g, 0, "Falkenrath Noble");
    let bear = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, bear, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![41, 39]);
    murder(&mut g, n, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![42, 38]);
}

#[test]
fn elendas_hierophant_grows_on_life_gain_and_leaves_that_many_vampires() {
    let mut g = game2();
    let h = put(&mut g, 0, "Elenda's Hierophant");
    let m = put(&mut g, 0, "Martyr of Dusk");
    murder(&mut g, m, first);
    let v = tokens(&g, 0, "Vampire")[0];
    g.objects[v.0 as usize].since_turn = 0;
    attack(&mut g, v, 1);
    assert_eq!(g.power(h), 2, "lifelink gain: one counter");
    murder(&mut g, h, first);
    assert_eq!(tokens(&g, 0, "Vampire").len(), 3, "the Martyr's plus two");
}

#[test]
fn hushwing_gryff_stops_enter_triggers() {
    let mut g = game2();
    put(&mut g, 0, "Hushwing Gryff");
    let size = g.players[0].hand.len();
    let z = hand(&mut g, 0, "Dusk Legion Zealot");
    cast_with(&mut g, z, first);
    assert_eq!(g.players[0].hand.len(), size);
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn transguild_promenade_is_sacrificed_unless_one_is_paid() {
    for (pay, stays) in [(true, true), (false, false)] {
        let mut g = game2();
        let l = hand(&mut g, 0, "Transguild Promenade");
        act(&mut g, Action::PlayLand(l));
        run(&mut g, if pay { yes_or_first } else { no_or_first });
        assert_eq!(g.obj(l).zone == Zone::Battlefield, stays, "pay {pay}");
        if stays {
            assert!(g.obj(l).tapped);
        }
    }
}

#[test]
fn migratory_route_makes_four_white_flying_birds_or_cycles_for_a_basic() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Migratory Route");
    cast_with(&mut g, r, first);
    let birds = tokens(&g, 0, "Bird");
    assert_eq!(birds.len(), 4);
    assert!(birds.iter().all(|&b| g.keywords(b).has(Keywords::FLYING)));
    let mut g = game2();
    g.add_card(0, cid("Island"), Zone::Library);
    let r = hand(&mut g, 0, "Migratory Route");
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!(g.obj(r).zone, Zone::Graveyard);
}

#[test]
fn sylvan_reclamation_exiles_up_to_two_artifacts_or_enchantments() {
    let mut g = game2();
    let a = put(&mut g, 1, "Memnite");
    let e = put(&mut g, 1, "Search the Premises");
    let s = hand(&mut g, 0, "Sylvan Reclamation");
    cast_with(&mut g, s, pick(vec![Target::Object(a), Target::Object(e)]));
    assert_eq!(g.obj(a).zone, Zone::Exile);
    assert_eq!(g.obj(e).zone, Zone::Exile);
}

#[test]
fn elsha_makes_a_prowess_monk_per_combat_damage() {
    let mut g = game2();
    let e = put(&mut g, 0, "Elsha, Threefold Master");
    let z = hand(&mut g, 0, "Search the Premises");
    cast_with(&mut g, z, first);
    assert_eq!(g.power(e), 2, "prowess");
    attack(&mut g, e, 1);
    assert_eq!(tokens(&g, 0, "Monk").len(), 2);
}

#[test]
fn nettlecyst_makes_a_germ_that_grows_with_artifacts_and_enchantments() {
    let mut g = game2();
    put(&mut g, 0, "Search the Premises");
    let n = hand(&mut g, 0, "Nettlecyst");
    cast_with(&mut g, n, first);
    let germ = g.obj(n).attached_to.expect("attached").0;
    assert_eq!(g.power(germ), 2, "Nettlecyst + Search the Premises");
}

#[test]
fn nadir_kraken_pays_one_per_draw_for_a_counter_and_a_tentacle() {
    let mut g = game2();
    let k = put(&mut g, 0, "Nadir Kraken");
    let sailor = put(&mut g, 0, "Spectral Sailor");
    act(&mut g, Action::Activate(sailor, 0));
    run(&mut g, yes_or_first);
    assert_eq!(g.power(k), 3);
    assert_eq!(tokens(&g, 0, "Tentacle").len(), 1);
    let mut g = game2();
    let k = put(&mut g, 0, "Nadir Kraken");
    let sailor = put(&mut g, 0, "Spectral Sailor");
    act(&mut g, Action::Activate(sailor, 0));
    run(&mut g, no_or_first);
    assert_eq!(g.power(k), 2, "declined");
    assert!(tokens(&g, 0, "Tentacle").is_empty());
}

#[test]
fn detective_of_the_month_makes_detectives_unblockable_only_with_the_blessing() {
    let mut g = game_with(2, 0);
    for _ in 0..4 {
        put(&mut g, 0, "Island");
    }
    let d = put(&mut g, 0, "Detective of the Month");
    second_draw(&mut g);
    let tok = tokens(&g, 0, "Detective");
    assert_eq!(tok.len(), 1, "the second draw");
    assert!(!g.keywords(d).has(Keywords::UNBLOCKABLE), "no blessing yet");
    for _ in 0..8 {
        put(&mut g, 0, "Plains");
    }
    turn_of(&mut g, 5, 0);
    assert!(g.city_blessing[0]);
    assert!(g.keywords(d).has(Keywords::UNBLOCKABLE));
    assert!(g.keywords(tok[0]).has(Keywords::UNBLOCKABLE));
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.keywords(bear).has(Keywords::UNBLOCKABLE), "not a Detective");
}

#[test]
fn radiant_destiny_pumps_the_chosen_type_and_adds_vigilance_with_the_blessing() {
    let mut g = game_with(2, 0);
    let rd = put(&mut g, 0, "Radiant Destiny");
    g.objects[rd.0 as usize].chosen_type = Some("Bear".to_string());
    let bear = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Memnite");
    assert_eq!(g.power(bear), 3);
    assert_eq!(g.power(other), 1, "not the chosen type");
    assert!(!g.keywords(bear).has(Keywords::VIGILANCE));
    for _ in 0..8 {
        put(&mut g, 0, "Plains");
    }
    turn_of(&mut g, 5, 0);
    assert!(g.keywords(bear).has(Keywords::VIGILANCE));
}

#[test]
fn ancestral_vision_suspends_for_u_and_draws_three_later() {
    let mut g = game2();
    for _ in 0..5 {
        g.add_card(0, cid("Island"), Zone::Library);
    }
    let v = hand(&mut g, 0, "Ancestral Vision");
    assert!(!g.legal_actions().contains(&Action::Cast(v)), "no mana cost");
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    assert_eq!(g.obj(v).zone, Zone::Exile);
    assert_eq!(g.obj(v).time_counters, 4);
    g.objects[v.0 as usize].time_counters = 1;
    let hand_before = g.players[0].hand.len();
    g.start_turn(5, 0);
    let mut guard = 0;
    while !(g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => pick(vec![Target::Player(0)])(&g),
        };
        let a = if g.legal_actions().contains(&Action::Cast(v)) {
            Action::Cast(v)
        } else if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            a
        };
        act(&mut g, a);
    }
    assert_eq!(
        (
            g.obj(v).zone,
            g.obj(v).time_counters,
            g.players[0].hand.len(),
            g.players[1].hand.len()
        ),
        (Zone::Graveyard, 0, hand_before + 4, 7),
        "the draw step's card and three"
    );
    assert_eq!(g.obj(v).zone, Zone::Graveyard, "cast after the last counter");
}

#[test]
fn caldera_pyremaw_grows_then_burns_an_opponent_for_its_power() {
    let mut g = game2();
    let c = put(&mut g, 0, "Caldera Pyremaw");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(1)]));
    assert_eq!(g.power(c), 4);
    assert_eq!(life(&g)[1], 40 - 4 - 3);
}
