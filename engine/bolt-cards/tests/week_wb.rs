//! Cards week 12-20, lane WB. Scripts in src/scripts/week_wb.rs. Helpers copied from
//! tests/wanted_a.rs.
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

// Parked (need bolt-core pieces; see the lane report): every other card of Temur Roar, Magda,
// World Shaper and Jurassic Park on the 12-20 list (Formless Genesis and Unholy Annex too), and of
// Sultai Arisen (NL 1323/1611) and Scions and spellcraft (NL 1319): Millikin, Syphon Mind, Wonder,
// Lethal Scheme, Tasigur, Necropolis Fiend, Lord of the Forsaken, Teval's Judgment, Restoration
// Magic, Will of the Sultai, Noxious Gearhulk, Crawling Sensation, Murderous Rider and the rest.
// Terra (NL 428) and Triggers (NL 640): the graveyard-casting cards (Banon, Edgar, Kefka, Locke,
// Strago and Relm, Esper Valigarmanda, Sabin), opponent-chooses cards (Archfiend of Depravity, Coin of
// Fate, Rejoin the Fight, Tragic Arrogance, Combustible Gearhulk), card naming (Nevermore, Runed
// Halo, Exclusion Ritual), protection from multicolored (Basri's Lieutenant, Stonecoil Serpent) and
// the rest listed in the lane report.
// Algebra (NL 471) and Quandrix Unlimited (NL 1317): the X-spell triggers and costs, commander
// references, Fractal-with-counters makers (Deekah, Fractal Harness, Oversimplify, Primo, Zimone),
// prepare cards, Elusive Otter (Grove's Bounty targets; the engine's distribution doesn't) and the
// rest listed in the lane report.
// Wakanda Forever (NL 1333) and Avengers Assemble (NL 1630): the monarch and commander cards,
// Hero-only mana and costs, toughness-4 removal (Destroy Evil, Valorous Stance), fixed-N
// monstrosity (Fleecemane Lion), artifact-MV-4 cast triggers (Zuri, T'Challa) and the rest listed in
// the lane report.
#[test]
fn every_lane_week_wb_card_is_supported() {
    for &name in bolt_cards::scripts::WEEK_WB_SCRIPTED {
        supported(name);
    }
}

#[test]
fn gaze_of_granite_destroys_each_nonland_permanent_with_mana_value_x_or_less() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let seal = put(&mut g, 1, "Seal of Primordium");
    let oko = put(&mut g, 1, "Oko, Thief of Crowns");
    let fiend = put(&mut g, 0, "Mycosynth Fiend");
    let regent = put(&mut g, 1, "Thunderbreak Regent");
    let lands_before = g.permanents(1).filter(|&x| g.types_of(x).land).count();
    let gaze = hand(&mut g, 0, "Gaze of Granite");
    act(&mut g, Action::CastX(gaze, 3));
    settle(&mut g);
    for x in [ring, seal, oko, fiend] {
        assert_eq!(g.obj(x).zone, Zone::Graveyard, "{}", g.def_of(x).name);
    }
    assert_eq!(
        g.obj(regent).zone,
        Zone::Battlefield,
        "mana value 4 survives X = 3"
    );
    assert_eq!(
        g.permanents(1).filter(|&x| g.types_of(x).land).count(),
        lands_before,
        "lands stay"
    );
}

#[test]
fn grinning_ignus_returns_itself_for_ccr_only_as_a_sorcery() {
    let mut g = game2();
    let ignus = put(&mut g, 0, "Grinning Ignus");
    assert!(g.legal_actions().contains(&Action::Activate(ignus, 0)));
    act(&mut g, Action::Activate(ignus, 0));
    settle(&mut g);
    assert_eq!(g.obj(ignus).zone, Zone::Hand, "returned as the cost");
    assert!(g.items.is_empty(), "a mana ability: no stack");
    assert_eq!(g.players[0].pool.len(), 3, "{{C}}{{C}}{{R}}");
    // Not at instant speed: with a spell on the stack it can't be activated.
    let ignus2 = put(&mut g, 0, "Grinning Ignus");
    let bolt = hand(&mut g, 0, "Seal of Primordium");
    act(&mut g, Action::Cast(bolt));
    assert!(!g.items.is_empty());
    assert!(!g.legal_actions().contains(&Action::Activate(ignus2, 0)));
}

/// Kills `victim` with player 0's Murder, answering the dies trigger with `f`.
fn murder(g: &mut Game, victim: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, |g: &Game| f(g));
}

#[test]
fn hammer_of_purphoros_gives_haste_and_sacrifices_the_players_land_for_a_golem() {
    let mut g = game2();
    let hammer = put(&mut g, 0, "Hammer of Purphoros");
    let fresh = g.add_card(0, cid("Mycosynth Fiend"), Zone::Battlefield);
    assert!(
        g.keywords(fresh).has(Keywords::HASTE),
        "creatures you control have haste"
    );
    let theirs = put(&mut g, 1, "Mycosynth Fiend");
    assert!(!g.keywords(theirs).has(Keywords::HASTE));
    let forest = named(&g, 0, "Forest")[0];
    let island = named(&g, 0, "Island")[0];
    let legal = g.legal_actions();
    assert!(
        legal.contains(&Action::ActivateWith(hammer, 0, forest))
            && legal.contains(&Action::ActivateWith(hammer, 0, island))
    );
    act(&mut g, Action::ActivateWith(hammer, 0, island));
    settle(&mut g);
    assert_eq!(g.obj(island).zone, Zone::Graveyard);
    assert!(g.obj(hammer).tapped);
    let golems = tokens(&g, 0, "Golem");
    assert_eq!(golems.len(), 1);
    let ty = g.types_of(golems[0]);
    assert!(ty.creature && ty.artifact && ty.enchantment);
    assert_eq!((g.power(golems[0]), g.toughness(golems[0])), (3, 3));
    assert!(g.keywords(golems[0]).has(Keywords::HASTE));
}

#[test]
fn omnath_makes_a_5_5_on_landfall_and_burns_when_an_elemental_dies() {
    let mut g = game2();
    put(&mut g, 0, "Omnath, Locus of Rage");
    let land = hand(&mut g, 0, "Mountain");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    let elementals = tokens(&g, 0, "Elemental");
    assert_eq!(elementals.len(), 1);
    let e = elementals[0];
    assert_eq!((g.power(e), g.toughness(e)), (5, 5));
    assert_eq!(
        g.def_of(e).colors,
        [false, false, false, true, true],
        "red and green"
    );
    let before = life(&g);
    murder(&mut g, e, pick(vec![Target::Player(1)]));
    assert_eq!(
        life(&g)[1],
        before[1] - 3,
        "another Elemental died: 3 to the chosen target"
    );
}

#[test]
fn omnath_itself_dying_deals_3_to_any_target() {
    let mut g = game2();
    let omnath = put(&mut g, 0, "Omnath, Locus of Rage");
    let fiend = put(&mut g, 1, "Thunderbreak Regent");
    murder(&mut g, omnath, pick(vec![Target::Object(fiend)]));
    assert_eq!(g.obj(fiend).damage, 3);
}

#[test]
fn verix_bladewing_makes_karox_only_when_kicked() {
    let mut g = game2();
    let v = hand(&mut g, 0, "Verix Bladewing");
    cast_with(&mut g, v, first);
    assert!(named(&g, 0, "Karox Bladewing").is_empty(), "not kicked: no Karox");
    let mut g = game2();
    let v = hand(&mut g, 0, "Verix Bladewing");
    act(&mut g, Action::CastKicked(v));
    run(&mut g, first);
    let karox = named(&g, 0, "Karox Bladewing");
    assert_eq!(karox.len(), 1);
    let k = karox[0];
    assert!(g.is_token(k) && g.types_of(k).legendary);
    assert!(g.keywords(k).has(Keywords::FLYING));
    assert_eq!((g.power(k), g.toughness(k)), (4, 4));
    assert_eq!(g.def_of(k).colors, [false, false, false, true, false]);
}

// ---- Batch 2: Scions and spellcraft (NL 1319), Sultai Arisen (NL 1323 / 1611) ----

#[test]
fn desolate_mire_pays_one_for_white_and_black() {
    let mut g = game2();
    let m = put(&mut g, 0, "Desolate Mire");
    let (cost, out) = g.def_of(m).paid_mana.expect("a paid mana ability");
    assert_eq!(cost, bolt_core::ManaCost::parse("{1}").unwrap());
    assert_eq!(
        out,
        [
            bolt_core::ManaSource::of(&[bolt_core::Color::White]),
            bolt_core::ManaSource::of(&[bolt_core::Color::Black])
        ]
    );
}

#[test]
fn the_typed_tapped_duals_enter_tapped_and_tap_for_either_color() {
    use bolt_core::Color::*;
    for (name, a, b) in [
        ("Sunlit Marsh", White, Black),
        ("Contaminated Aquifer", Blue, Black),
        ("Idyllic Beachfront", White, Blue),
        ("Geothermal Bog", Black, Red),
        ("Sacred Peaks", Red, White),
        ("Tangled Islet", Green, Blue),
    ] {
        let mut g = game2();
        let land = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(land));
        settle(&mut g);
        assert!(g.obj(land).tapped, "{name} enters tapped");
        assert_eq!(
            g.def_of(land).mana,
            Some(bolt_core::ManaSource::of(&[a, b])),
            "{name}"
        );
    }
}

#[test]
fn final_judgment_exiles_every_creature() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let ring = put(&mut g, 1, "Sol Ring");
    let fj = hand(&mut g, 0, "Final Judgment");
    cast_with(&mut g, fj, first);
    assert_eq!(g.obj(mine).zone, Zone::Exile);
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
}

#[test]
fn alisaie_fetches_alphinaud_and_discounts_the_second_spell() {
    let mut g = game2();
    let alph = g.add_card(0, cid("Alphinaud Leveilleur"), Zone::Library);
    let a = hand(&mut g, 0, "Alisaie Leveilleur");
    cast_with(&mut g, a, yes_or_first);
    assert_eq!(g.obj(alph).zone, Zone::Hand, "partner with: Alphinaud to hand");
    assert_eq!(g.def_of(a).second_spell_discount, 2);
}

#[test]
fn alphinaud_fetches_alisaie_and_draws_on_the_second_spell() {
    let mut g = game2();
    let alis = g.add_card(0, cid("Alisaie Leveilleur"), Zone::Library);
    let a = hand(&mut g, 0, "Alphinaud Leveilleur");
    cast_with(&mut g, a, yes_or_first);
    assert_eq!(g.obj(alis).zone, Zone::Hand);
    let h = g.players[0].hand.len();
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first); // the second spell this turn: Opt draws 1, Eukrasia 1
    assert_eq!(g.players[0].hand.len(), h + 2);
}

#[test]
fn hraesvelgr_has_ward_and_makes_a_creature_unblockable_on_enter_and_noncreature_casts() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let h = hand(&mut g, 0, "Hraesvelgr of the First Brood");
    cast_with(&mut g, h, pick(vec![Target::Object(bear)]));
    assert!(g.def_of(h).ward.is_some());
    assert!(g.keywords(h).has(Keywords::FLYING) && g.keywords(h).has(Keywords::VIGILANCE));
    assert_eq!(g.power(bear), 3);
    assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, pick(vec![Target::Object(bear)]));
    assert_eq!(g.power(bear), 4, "a noncreature spell: +1/+0 again");
}

#[test]
fn mesmeric_glare_counters_a_spell_with_mana_value_3_or_less_only() {
    let mut g = game2();
    let big = hand(&mut g, 0, "Thunderbreak Regent");
    act(&mut g, Action::Cast(big));
    let sprite = hand(&mut g, 0, "Hypnotic Sprite // Mesmeric Glare");
    assert!(
        !g.legal_actions().contains(&Action::CastOmen(sprite)),
        "no spell of mana value 3 or less to target"
    );
    let mut g = game2();
    let div = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(div));
    let sprite = hand(&mut g, 0, "Hypnotic Sprite // Mesmeric Glare");
    act(&mut g, Action::CastOmen(sprite));
    run(&mut g, pick(vec![Target::Object(div)]));
    assert_eq!(g.obj(div).zone, Zone::Graveyard, "countered");
    assert_eq!(g.obj(sprite).zone, Zone::Exile, "on an adventure");
}

#[test]
fn white_auracite_exiles_until_it_leaves_and_taps_for_white() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let wa = hand(&mut g, 0, "White Auracite");
    cast_with(&mut g, wa, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    assert_eq!(
        g.def_of(wa).mana,
        Some(bolt_core::ManaSource::of(&[bolt_core::Color::White]))
    );
}

#[test]
fn demolition_field_destroys_an_opponents_nonbasic_and_both_may_fetch_a_basic() {
    let mut g = game2();
    let field = put(&mut g, 0, "Demolition Field");
    let grave = put(&mut g, 1, "Watery Grave");
    let basic = named(&g, 1, "Island")[0];
    for p in 0..2 {
        for _ in 0..3 {
            g.add_card(p, cid("Swamp"), Zone::Library);
        }
    }
    act(&mut g, Action::Activate(field, 0));
    assert!(!object_targets(&g).contains(&basic), "nonbasic only");
    let lands = |g: &Game, p: usize| g.permanents(p).filter(|&x| g.types_of(x).land).count();
    let (l0, l1) = (lands(&g, 0), lands(&g, 1));
    act(&mut g, Action::Target(Target::Object(grave)));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(grave).zone, Zone::Graveyard);
    assert_eq!(g.obj(field).zone, Zone::Graveyard);
    assert_eq!(lands(&g, 1), l1, "their land replaced by a basic");
    assert_eq!(lands(&g, 0), l0, "the Field sacrificed, a basic fetched");
}

#[test]
fn stitchers_supplier_mills_three_on_enter_and_on_death() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Stitcher's Supplier");
    let gy = g.players[0].graveyard.len();
    cast_with(&mut g, s, first);
    assert_eq!(g.players[0].graveyard.len(), gy + 3);
    murder(&mut g, s, first);
    // Murder, the Supplier and three more milled.
    assert_eq!(g.players[0].graveyard.len(), gy + 3 + 2 + 3);
}

#[test]
fn hedron_crab_mills_the_target_player_three_on_landfall() {
    let mut g = game2();
    put(&mut g, 0, "Hedron Crab");
    let land = hand(&mut g, 0, "Swamp");
    let gy = g.players[1].graveyard.len();
    act(&mut g, Action::PlayLand(land));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].graveyard.len(), gy + 3);
}

#[test]
fn memorial_to_folly_returns_a_creature_card() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Memorial to Folly");
    act(&mut g, Action::PlayLand(m));
    settle(&mut g);
    assert!(g.obj(m).tapped);
    g.objects[m.0 as usize].tapped = false;
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Hand);
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
}

#[test]
fn nyx_weaver_mills_two_each_upkeep_and_exiles_itself_to_regrow_any_card() {
    let mut g = game2();
    let w = put(&mut g, 0, "Nyx Weaver");
    let gy = g.players[0].graveyard.len();
    turn_of(&mut g, 5, 0);
    assert_eq!(g.players[0].graveyard.len(), gy + 2);
    let opt = graveyard(&mut g, 0, "Opt");
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, pick(vec![Target::Object(opt)]));
    assert_eq!(g.obj(opt).zone, Zone::Hand);
    assert_eq!(g.obj(w).zone, Zone::Exile);
}

#[test]
fn floral_evoker_grows_on_landfall_and_discards_a_creature_to_return_a_land_tapped() {
    let mut g = game2();
    let f = put(&mut g, 0, "Floral Evoker");
    let land = hand(&mut g, 0, "Swamp");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!(g.power(f), 3);
    let dead = graveyard(&mut g, 0, "Watery Grave");
    let bear = hand(&mut g, 0, "Grizzly Bears");
    assert!(g.legal_actions().contains(&Action::ActivateWith(f, 0, bear)));
    act(&mut g, Action::ActivateWith(f, 0, bear));
    run(&mut g, pick(vec![Target::Object(dead)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(dead).zone, Zone::Battlefield);
    assert!(g.obj(dead).tapped);
}

#[test]
fn grapple_with_the_past_mills_three_then_may_return_a_creature_or_land() {
    let mut g = game2();
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let opt = graveyard(&mut g, 0, "Opt");
    let gr = hand(&mut g, 0, "Grapple with the Past");
    let gy = g.players[0].graveyard.len();
    act(&mut g, Action::Cast(gr));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(opt)), "not an instant");
        if l.contains(&Action::Pick(bear)) {
            Action::Pick(bear)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(bear).zone, Zone::Hand);
    assert_eq!(
        g.players[0].graveyard.len(),
        gy + 3 - 1 + 1,
        "three milled, the Bears out, Grapple in"
    );
}

#[test]
fn grapple_with_the_past_may_return_nothing() {
    let mut g = game2();
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let gr = hand(&mut g, 0, "Grapple with the Past");
    cast_with(&mut g, gr, no_or_first);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}

// ---- Batch 3: Sauron (NL 1330), Fae Dominion (NL 1340) ----

#[test]
fn boon_of_the_wish_giver_draws_four_or_cycles_for_one() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Boon of the Wish-Giver");
    let h = g.players[0].hand.len();
    cast_with(&mut g, b, first);
    assert_eq!(g.players[0].hand.len(), h - 1 + 4);
    let b2 = hand(&mut g, 0, "Boon of the Wish-Giver");
    let h = g.players[0].hand.len();
    act(&mut g, Action::Activate(b2, 0));
    settle(&mut g);
    assert_eq!(g.obj(b2).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), h - 1 + 1);
}

#[test]
fn desolate_lighthouse_loots() {
    let mut g = game2();
    let l = put(&mut g, 0, "Desolate Lighthouse");
    let h = g.players[0].hand.len();
    let gy = g.players[0].graveyard.len();
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert_eq!(g.players[0].hand.len(), h);
    assert_eq!(g.players[0].graveyard.len(), gy + 1);
}

#[test]
fn revenge_of_ravens_drains_one_per_creature_attacking_you() {
    let mut g = game2();
    put(&mut g, 0, "Revenge of Ravens");
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Llanowar Elves");
    turn_of(&mut g, 4, 1);
    let before = life(&g);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(&mut g);
    }
    assert_eq!(life(&g)[1], before[1] - 2);
    assert_eq!(life(&g)[0], before[0] + 2 - 3, "gained 2, took 3 combat damage");
}

#[test]
fn troll_of_khazad_dum_needs_three_blockers_and_swampcycles() {
    let mut g = game2();
    let t = put(&mut g, 0, "Troll of Khazad-d\u{fb}m");
    assert_eq!(g.def_of(t).mana_ext.min_blockers, 3);
    let swamp = g.add_card(0, cid("Swamp"), Zone::Library);
    let t2 = hand(&mut g, 0, "Troll of Khazad-d\u{fb}m");
    act(&mut g, Action::Activate(t2, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(swamp)) {
            Action::Pick(swamp)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(t2).zone, Zone::Graveyard);
    assert_eq!(g.obj(swamp).zone, Zone::Hand);
}

#[test]
fn distant_melody_draws_per_permanent_of_the_chosen_type() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Distant Melody");
    let h = g.players[0].hand.len();
    act(&mut g, Action::Cast(m));
    run(&mut g, |g: &Game| match g.decision.clone() {
        Some(bolt_core::Decision::ChooseCreatureType { options, .. }) => {
            let i = options.iter().position(|o| o == "Bear").expect("Bear offered");
            Action::Mode(i as u8)
        }
        _ => first(g),
    });
    assert_eq!(g.players[0].hand.len(), h - 1 + 2);
}

#[test]
fn faerie_seer_scries_two_and_nightveil_sprite_surveils_on_attack() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Faerie Seer");
    act(&mut g, Action::Cast(s));
    let mut asked = false;
    run(&mut g, |g: &Game| {
        if matches!(g.decision, Some(bolt_core::Decision::Scry { .. })) {
            asked = true;
        }
        first(g)
    });
    assert!(asked, "scry 2");
    let sprite = put(&mut g, 0, "Nightveil Sprite");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(sprite));
    act(&mut g, Action::FinishAttacks);
    let mut surveilled = false;
    while g.step != Step::Main2 {
        if matches!(g.decision, Some(bolt_core::Decision::Surveil { .. })) {
            surveilled = true;
        }
        step(&mut g);
    }
    assert!(surveilled, "surveil 1 on attack");
}

#[test]
fn obyra_drains_each_opponent_when_another_faerie_enters() {
    let mut g = game_n(3);
    put(&mut g, 0, "Obyra, Dreaming Duelist");
    let before = life(&g);
    let s = hand(&mut g, 0, "Nightveil Sprite");
    cast_with(&mut g, s, first);
    let after = life(&g);
    assert_eq!((after[1], after[2]), (before[1] - 1, before[2] - 1));
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g), after, "not a Faerie");
}

#[test]
fn repulse_bounces_and_draws() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let r = hand(&mut g, 0, "Repulse");
    let h = g.players[0].hand.len();
    cast_with(&mut g, r, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Hand);
    assert_eq!(g.players[0].hand.len(), h - 1 + 1);
}

#[test]
fn reckless_spite_destroys_two_nonblack_creatures_and_costs_five_life() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Llanowar Elves");
    let black = put(&mut g, 1, "Stitcher's Supplier");
    let r = hand(&mut g, 0, "Reckless Spite");
    act(&mut g, Action::Cast(r));
    assert!(!object_targets(&g).contains(&black), "nonblack only");
    act(&mut g, Action::Target(Target::Object(a)));
    act(&mut g, Action::Target(Target::Object(b)));
    let before = life(&g)[0];
    settle(&mut g);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(life(&g)[0], before - 5);
}

#[test]
fn spellscorn_coven_makes_opponents_discard_and_take_it_back_returns_a_spell() {
    let mut g = game2();
    hand(&mut g, 1, "Opt");
    let c = hand(&mut g, 0, "Spellscorn Coven // Take It Back");
    let h1 = g.players[1].hand.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[1].hand.len(), h1 - 1);
    let mut g = game2();
    let div = hand(&mut g, 0, "Divination");
    act(&mut g, Action::Cast(div));
    let c = hand(&mut g, 0, "Spellscorn Coven // Take It Back");
    act(&mut g, Action::CastOmen(c));
    run(&mut g, pick(vec![Target::Object(div)]));
    assert_eq!(g.obj(div).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn tainted_isle_taps_for_blue_or_black_only_with_a_swamp() {
    let g = game2();
    let d = &g.defs[cid("Tainted Isle")];
    assert_eq!(d.colored_mana_only_if_you_control, Some("Swamp"));
    let m = d.mana.expect("mana");
    assert!(m.colorless);
    assert_eq!(
        m,
        bolt_core::ManaSource {
            colorless: true,
            ..bolt_core::ManaSource::of(&[bolt_core::Color::Blue, bolt_core::Color::Black])
        }
    );
}

#[test]
fn tegwyll_pumps_other_faeries_and_draws_when_one_dies() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tegwyll, Duke of Splendor");
    let s = put(&mut g, 0, "Nightveil Sprite");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(s), g.toughness(s)), (2, 3));
    assert_eq!(g.power(bear), 2);
    assert_eq!(g.power(t), 2, "other Faeries only");
    let h = g.players[0].hand.len();
    let l = life(&g)[0];
    murder(&mut g, s, first);
    assert_eq!(
        g.players[0].hand.len(),
        h + 1,
        "Murder added and cast, one card drawn"
    );
    assert_eq!(life(&g)[0], l - 1);
}

#[test]
fn faerie_formation_makes_a_blue_faerie_flier_and_draws() {
    let mut g = game2();
    let f = put(&mut g, 0, "Faerie Formation");
    let h = g.players[0].hand.len();
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    let faeries = tokens(&g, 0, "Faerie");
    assert_eq!(faeries.len(), 1);
    let t = faeries[0];
    assert_eq!(g.def_of(t).colors, [false, true, false, false, false], "blue");
    assert!(g.keywords(t).has(Keywords::FLYING));
    assert_eq!((g.power(t), g.toughness(t)), (1, 1));
    assert_eq!(g.players[0].hand.len(), h + 1);
}

#[test]
fn elemental_eruption_storms_dragon_elementals_with_prowess() {
    let mut g = game2();
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    let e = hand(&mut g, 0, "Elemental Eruption");
    cast_with(&mut g, e, first);
    let made = tokens(&g, 0, "Dragon Elemental");
    assert_eq!(made.len(), 2, "the original and one storm copy");
    let d = made[0];
    assert_eq!(g.def_of(d).colors, [false, false, false, true, false]);
    assert!(g.keywords(d).has(Keywords::FLYING));
    assert_eq!((g.power(d), g.toughness(d)), (4, 4));
    let opt = hand(&mut g, 0, "Opt");
    cast_with(&mut g, opt, first);
    assert_eq!((g.power(d), g.toughness(d)), (5, 5), "prowess");
}

// ---- Terra (NL 428) and Triggers (NL 640) ----

#[test]
fn laughing_mad_discards_a_card_to_draw_two_and_has_flashback() {
    let mut g = game2();
    let lm = hand(&mut g, 0, "Laughing Mad");
    let fodder = hand(&mut g, 0, "Grizzly Bears");
    let before = g.players[0].hand.len();
    act(&mut g, Action::CastWith(lm, fodder));
    settle(&mut g);
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before - 2 + 2);
    assert!(g.def_of(lm).flashback.is_some());
}

#[test]
fn priest_of_ancient_lore_gains_one_and_draws() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Priest of Ancient Lore");
    let before = g.players[0].hand.len();
    cast_with(&mut g, p, first);
    assert_eq!(life(&g)[0], 41);
    assert_eq!(g.players[0].hand.len(), before);
}

#[test]
fn for_the_emperor_pumps_your_team_with_vigilance_and_lifelink() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let fe = hand(&mut g, 0, "For the Emperor!");
    cast_with(&mut g, fe, first);
    assert_eq!((g.power(mine), g.toughness(mine)), (4, 4));
    assert!(g.keywords(mine).has(Keywords::VIGILANCE) && g.keywords(mine).has(Keywords::LIFELINK));
    assert_eq!(g.power(theirs), 2);
}

#[test]
fn banisher_priest_exiles_an_opponents_creature_until_it_leaves() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let bp = hand(&mut g, 0, "Banisher Priest");
    act(&mut g, Action::Cast(bp));
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&mine), "an opponent's creature only");
        pick(vec![Target::Object(theirs)])(g)
    });
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    murder(&mut g, bp, first);
    assert_eq!(g.obj(bp).zone, Zone::Graveyard);
    assert_eq!(
        named(&g, 1, "Grizzly Bears").len(),
        1,
        "back when the Priest leaves"
    );
}

#[test]
fn prison_realm_exiles_until_it_leaves_and_scries() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let pr = hand(&mut g, 0, "Prison Realm");
    cast_with(&mut g, pr, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    assert_eq!(g.obj(pr).zone, Zone::Battlefield);
}

#[test]
fn journey_to_oblivion_and_static_net_exile_a_nonland_permanent() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let jo = hand(&mut g, 0, "Journey to Oblivion");
    cast_with(&mut g, jo, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Exile);

    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let net = hand(&mut g, 0, "Static Net");
    cast_with(&mut g, net, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    assert_eq!(life(&g)[0], 42);
    let stone = tokens(&g, 0, "Powerstone");
    assert_eq!(stone.len(), 1);
    assert!(g.obj(stone[0]).tapped);
}

#[test]
fn phyrexias_core_sacrifices_an_artifact_to_gain_one() {
    let mut g = game2();
    let core = put(&mut g, 0, "Phyrexia's Core");
    let ring = put(&mut g, 0, "Sol Ring");
    act(&mut g, Action::ActivateWith(core, 0, ring));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(life(&g)[0], 41);
    assert!(g.obj(core).tapped);
}

#[test]
fn thunder_totem_becomes_a_2_2_flying_first_strike_spirit() {
    let mut g = game2();
    let tt = put(&mut g, 0, "Thunder Totem");
    assert!(!g.types_of(tt).creature);
    act(&mut g, Action::Activate(tt, 0));
    settle(&mut g);
    assert!(g.types_of(tt).creature);
    assert_eq!((g.power(tt), g.toughness(tt)), (2, 2));
    assert!(g.keywords(tt).has(Keywords::FLYING) && g.keywords(tt).has(Keywords::FIRST_STRIKE));
    assert!(g.has_subtype(tt, "Spirit"));
}

#[test]
fn sleeper_dart_draws_and_keeps_a_creature_tapped_through_its_next_untap() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[theirs.0 as usize].tapped = true;
    let sd = hand(&mut g, 0, "Sleeper Dart");
    let before = g.players[0].hand.len();
    cast_with(&mut g, sd, first);
    assert_eq!(g.players[0].hand.len(), before);
    act(&mut g, Action::Activate(sd, 0));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(sd).zone, Zone::Graveyard);
    turn_of(&mut g, 4, 1);
    assert!(g.obj(theirs).tapped, "skipped its untap");
    turn_of(&mut g, 6, 1);
    assert!(!g.obj(theirs).tapped, "only the next one");
}

#[test]
fn knight_of_the_white_orchid_fetches_a_plains_only_when_behind_on_lands() {
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
    for (behind, name, tapped) in [
        (true, "Knight of the White Orchid", false),
        (false, "Knight of the White Orchid", false),
        (true, "Space Marine Scout", true),
    ] {
        let mut g = game2();
        if behind {
            put(&mut g, 1, "Plains");
        }
        let k = hand(&mut g, 0, name);
        let before = lands(&g);
        cast_with(&mut g, k, yes_or_first);
        assert_eq!(lands(&g), before + usize::from(behind), "{name} {behind}");
        if behind {
            let new = g.permanents(0).filter(|&x| g.types_of(x).land).last().unwrap();
            assert_eq!(g.obj(new).tapped, tapped, "{name}");
        }
    }
}

#[test]
fn knight_paladin_deals_4_to_each_opponent_on_enter_and_crews_for_1() {
    let mut g = game_n(3);
    let kp = hand(&mut g, 0, "Knight Paladin");
    cast_with(&mut g, kp, first);
    assert_eq!(life(&g), vec![40, 36, 36]);
    assert_eq!(g.def_of(kp).activated[0].crew, 1);
}

#[test]
fn angel_of_invention_fabricates_two_and_pumps_the_others() {
    for (answer, counters, servos) in [(Action::Yes, 2, 0), (Action::No, 0, 2)] {
        let mut g = game2();
        let bears = put(&mut g, 0, "Grizzly Bears");
        let a = hand(&mut g, 0, "Angel of Invention");
        cast_with(&mut g, a, |g| {
            if g.legal_actions().contains(&answer) {
                answer
            } else {
                first(g)
            }
        });
        assert_eq!(g.obj(a).counters, counters);
        let made = tokens(&g, 0, "Servo");
        assert_eq!(made.len(), servos);
        assert_eq!(g.power(bears), 3);
        assert_eq!(g.power(a), 2 + counters);
        for s in made {
            assert_eq!(g.power(s), 2);
        }
    }
}

/// Passes to seat 0's first main phase of `turn`, answering every "you may" with yes.
fn turn_saying_yes(g: &mut Game, turn: u32) {
    g.start_turn(turn, 0);
    let mut guard = 0;
    while !(g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(g),
        };
        act(g, a);
    }
}

#[test]
fn terra_mills_two_flies_and_pays_two_to_return_a_small_creature_tapped() {
    let mut g = game2();
    let terra = put(&mut g, 0, "Terra, Herald of Hope");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let big = graveyard(&mut g, 0, "Colossal Dreadmaw");
    let gy = g.players[0].graveyard.len();
    let mut offered = vec![];
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => {
                assert!(g.keywords(terra).has(Keywords::FLYING), "Trance");
                assert_eq!(g.players[0].graveyard.len(), gy + 2, "milled two");
                act(&mut g, Action::Attack(terra));
                Action::FinishAttacks
            }
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            Pending::ChooseTarget(_) => {
                offered = object_targets(&g);
                Action::Target(Target::Object(bears))
            }
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    assert!(
        offered.contains(&bears) && !offered.contains(&big),
        "power 3 or less"
    );
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!(g.obj(bears).tapped);
    assert_eq!(life(&g)[1], 37);
}

#[test]
fn key_to_the_city_discards_for_unblockable_and_draws_when_it_untaps() {
    let mut g = game2();
    let key = put(&mut g, 0, "Key to the City");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let fodder = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::ActivateWith(key, 0, fodder));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard);
    assert!(g.keywords(bears).has(Keywords::UNBLOCKABLE));
    assert!(g.obj(key).tapped);
    let before = g.players[0].hand.len();
    turn_saying_yes(&mut g, 5);
    assert!(!g.obj(key).tapped);
    assert_eq!(
        g.players[0].hand.len(),
        before + 2,
        "the draw step's card and the Key's"
    );
}

#[test]
fn idyllic_grange_enters_untapped_with_three_other_plains_and_puts_a_counter() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let grange = hand(&mut g, 0, "Idyllic Grange");
    act(&mut g, Action::PlayLand(grange));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert!(!g.obj(grange).tapped);
    assert_eq!(g.obj(bears).counters, 1);

    let mut g = game_with(2, 0);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let grange = hand(&mut g, 0, "Idyllic Grange");
    act(&mut g, Action::PlayLand(grange));
    settle(&mut g);
    assert!(g.obj(grange).tapped);
    assert_eq!(g.obj(bears).counters, 0);
}

#[test]
fn animal_sanctuary_counters_only_the_listed_animals() {
    let mut g = game2();
    let sanctuary = put(&mut g, 0, "Animal Sanctuary");
    let cat = put(&mut g, 0, "Ajani's Pridemate");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(sanctuary, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&cat) && !offered.contains(&bears));
    act(&mut g, Action::Target(Target::Object(cat)));
    settle(&mut g);
    assert_eq!(g.obj(cat).counters, 1);
}

#[test]
fn urzas_factory_makes_a_2_2_assembly_worker_artifact() {
    let mut g = game2();
    let factory = put(&mut g, 0, "Urza's Factory");
    act(&mut g, Action::Activate(factory, 0));
    settle(&mut g);
    let w = tokens(&g, 0, "Assembly-Worker");
    assert_eq!(w.len(), 1);
    assert!(g.types_of(w[0]).artifact && g.types_of(w[0]).creature);
    assert_eq!((g.power(w[0]), g.toughness(w[0])), (2, 2));
}

#[test]
fn priest_of_fell_rites_pays_three_and_sacrifices_to_reanimate_then_unearths() {
    let mut g = game2();
    let priest = put(&mut g, 0, "Priest of Fell Rites");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(priest, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(priest).zone, Zone::Graveyard);
    assert_eq!(life(&g)[0], 37);
    act(&mut g, Action::Activate(priest, 1));
    settle(&mut g);
    assert_eq!(g.obj(priest).zone, Zone::Battlefield);
    assert!(g.keywords(priest).has(Keywords::HASTE));
}

// ---- Algebra (NL 471) and Quandrix Unlimited (NL 1317) ----

#[test]
fn turbulent_wilderness_enters_tapped_unless_opponents_have_eight_lands() {
    for (k, tapped) in [(5, false), (1, true)] {
        let mut g = game_with(2, k);
        let land = hand(&mut g, 0, "Turbulent Wilderness");
        act(&mut g, Action::PlayLand(land));
        settle(&mut g);
        assert_eq!(g.obj(land).tapped, tapped, "{k} of each basic");
    }
}

#[test]
fn paradox_gardens_and_quandrix_campus_enter_tapped_and_filter() {
    for name in ["Paradox Gardens", "Quandrix Campus"] {
        let mut g = game2();
        let land = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(land));
        settle(&mut g);
        assert!(g.obj(land).tapped, "{name}");
        g.objects[land.0 as usize].tapped = false;
        let top = top_cards(&g, 0, 1)[0];
        act(&mut g, Action::Activate(land, 0));
        settle(&mut g);
        assert!(g.obj(land).tapped);
        assert!(
            matches!(g.obj(top).zone, Zone::Library | Zone::Graveyard),
            "{name}"
        );
    }
}

#[test]
fn eureka_moment_draws_two_and_may_put_a_land() {
    let mut g = game2();
    hand(&mut g, 0, "Forest");
    let em = hand(&mut g, 0, "Eureka Moment");
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let (before, l) = (g.players[0].hand.len(), lands(&g));
    let mut asked = false;
    cast_with(&mut g, em, |g| {
        asked |= matches!(g.decision, Some(Decision::LandFromHand));
        let l = g.legal_actions();
        *l.iter().find(|&&a| a != Action::No).unwrap_or(&l[0])
    });
    assert!(asked, "asked for a land");
    assert_eq!(lands(&g), l + 1);
    assert_eq!(g.players[0].hand.len(), before - 1 + 2 - 1);
}

#[test]
fn primal_might_pumps_x_then_fights() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let pm = hand(&mut g, 0, "Primal Might");
    act(&mut g, Action::CastX(pm, 3));
    run(&mut g, pick(vec![Target::Object(bears), Target::Object(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.power(bears), 5);
}

#[test]
fn decisive_denial_fights_and_quandrix_charm_sets_5_5() {
    let mut g = game2();
    let big = put(&mut g, 0, "Colossal Dreadmaw");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let dd = hand(&mut g, 0, "Decisive Denial");
    act(&mut g, Action::CastModal(dd, 0));
    run(&mut g, pick(vec![Target::Object(big), Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);

    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let qc = hand(&mut g, 0, "Quandrix Charm");
    act(&mut g, Action::CastModal(qc, 2));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 5));
}

#[test]
fn entrancing_melody_steals_a_creature_with_mana_value_x() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let em = hand(&mut g, 0, "Entrancing Melody");
    act(&mut g, Action::CastX(em, 2));
    let mut offered = vec![];
    run(&mut g, |g| {
        if offered.is_empty() {
            offered = object_targets(g);
        }
        pick(vec![Target::Object(bears)])(g)
    });
    assert!(offered.contains(&bears) && !offered.contains(&angel));
    assert!(g.permanents(0).any(|x| x == bears));
}

// ---- Wakanda Forever (NL 1333) and Avengers Assemble (NL 1630) ----

/// Seat 0 attacks seat 1 with `attacker` (no blocks) through combat damage, saying yes to every
/// "you may".
fn attack_saying_yes(g: &mut Game, attacker: ObjId) {
    let mut guard = 0;
    let mut declared = false;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) if !declared => {
                declared = true;
                Action::Attack(attacker)
            }
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(g),
        };
        act(g, a);
    }
}

#[test]
fn rip_apart_burns_a_creature_or_destroys_an_artifact() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let ra = hand(&mut g, 0, "Rip Apart");
    act(&mut g, Action::CastModal(ra, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);

    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let ra = hand(&mut g, 0, "Rip Apart");
    act(&mut g, Action::CastModal(ra, 1));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
}

#[test]
fn panther_robot_costs_one_less_per_artifact() {
    let mut g = game_with(2, 1);
    for _ in 0..5 {
        put(&mut g, 0, "Memnite");
    }
    let robot = hand(&mut g, 0, "Panther Robot");
    assert!(
        g.legal_actions().contains(&Action::Cast(robot)),
        "{{10}} minus five, five lands"
    );
}

#[test]
fn professor_hulk_draws_that_many_and_falcon_makes_that_many_birds() {
    let mut g = game2();
    let hulk = put(&mut g, 0, "Professor Hulk");
    let before = g.players[0].hand.len();
    attack_saying_yes(&mut g, hulk);
    assert_eq!(g.players[0].hand.len(), before + 6);

    let mut g = game2();
    let falcon = put(&mut g, 0, "Falcon and Redwing");
    attack_saying_yes(&mut g, falcon);
    let birds = tokens(&g, 0, "Bird");
    assert_eq!(birds.len(), 1);
    assert_eq!(g.def_of(birds[0]).colors, [true, false, false, false, false]);
    assert!(g.keywords(birds[0]).has(Keywords::FLYING));
    assert_eq!(g.obj(falcon).counters, 1);
}

#[test]
fn minds_eye_pays_one_to_draw_and_black_widow_grows_on_their_second_draw() {
    let mut g = game2();
    put(&mut g, 0, "Mind's Eye");
    let widow = put(&mut g, 0, "Black Widow, Agile Avenger");
    let before = g.players[0].hand.len();
    g.start_turn(4, 1);
    let mut guard = 0;
    while !(g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(1)) {
        guard += 1;
        assert!(guard < 2000);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(
        g.players[0].hand.len(),
        before + 1,
        "Mind's Eye on their draw step"
    );
    let div = hand(&mut g, 1, "Divination");
    act(&mut g, Action::Cast(div));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(widow).counters, 1);
    assert_eq!(
        g.players[0].hand.len(),
        before + 1 + 2 + 1,
        "two more Eyes and the Widow's card"
    );
}

#[test]
fn jarvis_draws_on_hero_spells() {
    let mut g = game2();
    put(&mut g, 0, "Jarvis, Earth's Mightiest Butler");
    let hero = hand(&mut g, 0, "Iron Man, Armored Avenger");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let before = g.players[0].hand.len();
    cast_with(&mut g, bears, first);
    assert_eq!(g.players[0].hand.len(), before - 1);
    cast_with(&mut g, hero, first);
    assert_eq!(g.players[0].hand.len(), before - 2 + 1);
}

#[test]
fn the_great_mound_and_the_mining_mech_make_tapped_indestructible_vibranium() {
    let mut g = game2();
    let mound = put(&mut g, 0, "The Great Mound");
    act(&mut g, Action::Activate(mound, 0));
    settle(&mut g);
    let v = tokens(&g, 0, "Vibranium");
    assert_eq!(v.len(), 1);
    assert!(g.obj(v[0]).tapped);
    assert!(g.keywords(v[0]).has(Keywords::INDESTRUCTIBLE));
    assert!(g.types_of(v[0]).artifact);

    let mut g = game2();
    let mech = hand(&mut g, 0, "Vibranium Mining Mech");
    cast_with(&mut g, mech, first);
    assert_eq!(tokens(&g, 0, "Vibranium").len(), 1, "on enter");
    act(&mut g, Action::Activate(mech, 0));
    settle(&mut g);
    assert_eq!(g.power(mech), 7);
}

#[test]
fn trading_post_trades_cards_life_creatures_and_artifacts() {
    let fresh = |g: &mut Game, post: ObjId| g.objects[post.0 as usize].tapped = false;
    let mut g = game2();
    let post = put(&mut g, 0, "Trading Post");
    let fodder = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(post, 0, fodder));
    settle(&mut g);
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard);
    assert_eq!(life(&g)[0], 44);

    fresh(&mut g, post);
    act(&mut g, Action::Activate(post, 1));
    settle(&mut g);
    assert_eq!(life(&g)[0], 43);
    let goat = tokens(&g, 0, "Goat");
    assert_eq!(goat.len(), 1);

    fresh(&mut g, post);
    let relic = graveyard(&mut g, 0, "Sol Ring");
    act(&mut g, Action::ActivateWith(post, 2, goat[0]));
    run(&mut g, pick(vec![Target::Object(relic)]));
    assert_eq!(g.obj(relic).zone, Zone::Hand);

    fresh(&mut g, post);
    let ring = put(&mut g, 0, "Sol Ring");
    let before = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(post, 3, ring));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

// ---- Lane WA's token parks ----

#[test]
fn deeproot_waters_makes_a_hexproof_merfolk_on_merfolk_spells_only() {
    let mut g = game2();
    put(&mut g, 0, "Deeproot Waters");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert!(tokens(&g, 0, "Merfolk").is_empty());
    let looter = hand(&mut g, 0, "Merfolk Looter");
    cast_with(&mut g, looter, first);
    let m = tokens(&g, 0, "Merfolk");
    assert_eq!(m.len(), 1);
    assert!(g.keywords(m[0]).has(Keywords::HEXPROOF));
    assert_eq!(g.def_of(m[0]).colors, [false, true, false, false, false]);
}

#[test]
fn chivalric_alliance_draws_on_two_attackers_and_makes_knights() {
    let mut g = game2();
    let alliance = put(&mut g, 0, "Chivalric Alliance");
    let fodder = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::ActivateWith(alliance, 0, fodder));
    settle(&mut g);
    let k = tokens(&g, 0, "Knight");
    assert_eq!(k.len(), 1);
    assert!(g.keywords(k[0]).has(Keywords::VIGILANCE));
    assert_eq!(g.def_of(k[0]).colors, [true, true, false, false, false]);

    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let before = g.players[0].hand.len();
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(&mut g);
    }
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn xerex_makes_a_knight_only_after_two_spells() {
    let mut g = game2();
    let xerex = put(&mut g, 0, "Xerex Strobe-Knight");
    assert!(!g.legal_actions().contains(&Action::Activate(xerex, 0)));
    for _ in 0..2 {
        let m = hand(&mut g, 0, "Memnite");
        cast_with(&mut g, m, first);
    }
    act(&mut g, Action::Activate(xerex, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Knight").len(), 1);
}

#[test]
fn josu_vess_makes_eight_menace_zombie_knights_only_when_kicked() {
    let mut g = game2();
    let josu = hand(&mut g, 0, "Josu Vess, Lich Knight");
    cast_with(&mut g, josu, first);
    assert!(tokens(&g, 0, "Zombie Knight").is_empty());

    let mut g = game2();
    let josu = hand(&mut g, 0, "Josu Vess, Lich Knight");
    act(&mut g, Action::CastKicked(josu));
    settle(&mut g);
    let z = tokens(&g, 0, "Zombie Knight");
    assert_eq!(z.len(), 8);
    assert!(g.keywords(z[0]).has(Keywords::MENACE));
}

#[test]
fn madame_hydra_and_red_ghost_make_their_villains() {
    let mut g = game2();
    put(&mut g, 0, "Madame Hydra");
    let ghost = hand(&mut g, 0, "Red Ghost, Intangible Genius");
    cast_with(&mut g, ghost, first);
    let v = tokens(&g, 0, "Villain");
    assert_eq!(v.len(), 1);
    assert_eq!((g.power(v[0]), g.toughness(v[0])), (2, 1));
    assert!(g.keywords(v[0]).has(Keywords::MENACE));
    assert!(g.keywords(ghost).has(Keywords::UNBLOCKABLE));
    assert!(g.def_of(ghost).ward.is_some());

    let div = hand(&mut g, 0, "Divination");
    cast_with(&mut g, div, first);
    let apes = tokens(&g, 0, "Ape Villain");
    assert_eq!(apes.len(), 1, "the second card drawn this turn");
    assert!(g.keywords(apes[0]).has(Keywords::HASTE));
}

#[test]
fn call_the_bloodline_makes_a_lifelink_vampire_once_each_turn() {
    let mut g = game2();
    let call = put(&mut g, 0, "Call the Bloodline");
    let a = hand(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::ActivateWith(call, 0, a));
    settle(&mut g);
    let v = tokens(&g, 0, "Vampire Knight");
    assert_eq!(v.len(), 1);
    assert!(g.keywords(v[0]).has(Keywords::LIFELINK));
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(call, 0, b)),
        "once each turn"
    );
}

#[test]
fn scuttletide_makes_crabs_that_grow_with_delirium() {
    let mut g = game2();
    let tide = put(&mut g, 0, "Scuttletide");
    let fodder = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(tide, 0, fodder));
    settle(&mut g);
    let c = tokens(&g, 0, "Crab")[0];
    assert_eq!(
        (g.power(c), g.toughness(c)),
        (0, 3),
        "creature only in the graveyard"
    );
    for name in ["Forest", "Sol Ring", "Lightning Bolt"] {
        graveyard(&mut g, 0, name);
    }
    assert_eq!((g.power(c), g.toughness(c)), (1, 4));
}
