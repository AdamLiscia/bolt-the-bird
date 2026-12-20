//! NL Commander precons, lane RC (commanders). Scripts in src/scripts/pre_rc.rs. Helpers copied from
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

/// Seat 1 declares `attacker` at seat 0 (or at seat 0's planeswalker `walker`), then everything
/// resolves with `f` answering.
fn opponent_attacks(g: &mut Game, attacker: ObjId, walker: Option<ObjId>, f: impl FnMut(&Game) -> Action) {
    turn_of(g, 4, 1);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    match walker {
        Some(w) => act(g, Action::AttackPlaneswalker(attacker, w)),
        None => act(g, Action::Attack(attacker)),
    };
    act(g, Action::FinishAttacks);
    run(g, f);
}

// Parked commanders (need bolt-core pieces; see the lane report): Kathril, Perrie, Henzie,
// Wyleth, Dihada, Gimbal, Kotori, Killian, Mizzix, Jirina Kudro, Jared Carthalion, Aminatou, Omo,
// Leinore, Chishiro, Yennett, Strefan, Daretti, Ezuri, Kalamax, Auntie Ool, Doctor Doom, Breya,
// Riku, Commodore Guff, Tidus, Galadriel, Ulalek, Kamiz, Zimone, Galea, Ob Nixilis of the Black
// Oath, Gavi, Willowdusk, Nalia, T'Challa, Anhelo, Olivia, Zada, Rootha, Obuun, Abaddon, Ghired,
// Zaffai, Admiral Brass, Eowyn, Captain America, Invisible Woman, Anowon, Kalemne, Saheeli the
// Gifted, Ranar, The Wise Mothman, Nahiri, Kaust, Mirko, Kasla, Millicent, Jeleva, Teferi Temporal
// Archmage, Lord Windgrace, Otrimi, Saheeli Radiant Creator, Satya, Quintorius, Szarekh, Bright-Palm,
// Yuma, The Swarmlord, Arahbo, Estrid, Kadena, Sevinne, Gonti. Kept parked from week_wa: Daxos the
// Returned.
// Parked deck cards (Token Triumph, First Flight, Eternal Might, Wretched Ranks): Angler Turtle,
// Aven Gagglemaster, Cartographer's Hawk, Ever-Watching Threshold, Gideon Jura, Inspired Sphinx
// (draws per opponent), Kangee's Lieutenant (encore), Kangee and Steel-Plume Marshal (attacking
// fliers pump), Staggering Insight (granted trigger), Tide Skimmer, Windreader Sphinx, Winged Words,
// Bad Moon, Cemetery Recruitment, Consuming Corruption and Tendrils of Corruption (X = Swamps
// damage + life), Death Baron, Diregraf Colossus, Endless Ranks of the Dead, Headless Rider
// (nontoken-only), Kalitas, Lord of the Accursed, Lord of the Undead (anyone's Zombies, others),
// Necrotic Hex (each player sacrifices six at once), Noxious Ghoul, Razorlash Transmogrant,
// Soulless One, Syphon Flesh, Undead Butler (reflexive target), Vengeful Dead, Citywide Bust,
// Holdout Settlement (two mana abilities), Karametra's Favor (granted mana ability), Maja (Human
// Warrior token), Mentor of the Meek, Voice of Many, Commence the Endgame, Corpse Augur, Crowded
// Crypt, Eternal Skylord (Zombie-token scope), Forgotten Creation (skulk), Gate to the Afterlife,
// Gempalm Polluter, God-Eternal Oketra (Zombie Warrior token), God-Pharaoh's Gift, Hashaton,
// Liliana Death's Majesty (reanimate as black), Lost Monarch of Ifnir, Murderous Rider (dies to
// library bottom), On Wings of Gold, Priest of the Crossing, Prophet of the Scarab, Renewed
// Solidarity, Rot Hulk, Vizier of Many Faces and Angel of Sanctions (embalm), Wizened Mentor,
// Zombie Master.
#[test]
fn every_lane_pre_rc_card_is_supported() {
    for &name in bolt_cards::scripts::PRE_RC_SCRIPTED {
        supported(name);
    }
}

#[test]
fn emmara_makes_a_lifelink_soldier_when_she_becomes_tapped() {
    let mut g = game2();
    let e = put(&mut g, 0, "Emmara, Soul of the Accord");
    attack(&mut g, e, 1);
    let soldiers = tokens(&g, 0, "Soldier");
    assert_eq!(soldiers.len(), 1);
    assert!(g.keywords(soldiers[0]).has(Keywords::LIFELINK));
}

#[test]
fn isperia_may_draw_when_a_creature_attacks_you() {
    let mut g = game2();
    put(&mut g, 0, "Isperia, Supreme Judge");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let before = g.players[0].hand.len();
    opponent_attacks(&mut g, bears, None, yes_or_first);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn isperia_may_decline() {
    let mut g = game2();
    put(&mut g, 0, "Isperia, Supreme Judge");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let before = g.players[0].hand.len();
    opponent_attacks(&mut g, bears, None, no_or_first);
    assert_eq!(g.players[0].hand.len(), before);
}

#[test]
fn isperia_draws_when_your_planeswalker_is_attacked() {
    let mut g = game2();
    put(&mut g, 0, "Isperia, Supreme Judge");
    let vivien = put(&mut g, 0, "Vivien on the Hunt");
    g.objects[vivien.0 as usize].loyalty = 5;
    let bears = put(&mut g, 1, "Grizzly Bears");
    let before = g.players[0].hand.len();
    opponent_attacks(&mut g, bears, Some(vivien), yes_or_first);
    assert_eq!(g.players[0].hand.len(), before + 1);
}

#[test]
fn temmet_loots_on_attack_and_pumps_zombies_per_draw() {
    let mut g = game2();
    let t = put(&mut g, 0, "Temmet, Naktamun's Will");
    let hand_before = g.players[0].hand.len();
    let gy_before = g.players[0].graveyard.len();
    attack(&mut g, t, 1);
    assert_eq!(g.players[0].hand.len(), hand_before, "drew one, discarded one");
    assert_eq!(g.players[0].graveyard.len(), gy_before + 1);
    assert_eq!((g.power(t), g.toughness(t)), (5, 5), "one draw: Zombies +1/+1");
}

#[test]
fn ghoulcaller_gisa_makes_zombies_equal_to_the_sacrificed_power() {
    let mut g = game2();
    let gisa = put(&mut g, 0, "Ghoulcaller Gisa");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(gisa, 0, bears));
    settle(&mut g);
    assert!(named(&g, 0, "Grizzly Bears").is_empty(), "sacrificed");
    assert!(g.obj(gisa).tapped);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 2);
}

// ---- the four decks' missing cards ----

#[test]
fn anthems_pump_the_right_creatures() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let isperia = put(&mut g, 0, "Isperia, Supreme Judge");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 0, "Collective Blessing");
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 5));
    put(&mut g, 0, "Dictate of Heliod");
    assert_eq!(g.power(bears), 7);
    put(&mut g, 0, "Favorable Winds");
    assert_eq!(g.power(bears), 7, "no flying");
    assert_eq!(g.power(isperia), 6 + 5 + 1);
    let wyvern = put(&mut g, 0, "Thunderclap Wyvern");
    assert_eq!(g.power(isperia), 6 + 5 + 2);
    assert_eq!(g.power(wyvern), 2 + 5 + 1, "not its own bonus");
    assert_eq!(g.power(theirs), 2);
    put(&mut g, 0, "True Conviction");
    let k = g.keywords(bears);
    assert!(k.has(Keywords::DOUBLE_STRIKE) && k.has(Keywords::LIFELINK));
    assert!(!g.keywords(theirs).has(Keywords::LIFELINK));
}

#[test]
fn lilianas_mastery_champion_and_wayward_servant() {
    let mut g = game2();
    let champ = put(&mut g, 0, "Champion of the Perished");
    let servant = put(&mut g, 0, "Wayward Servant");
    let m = hand(&mut g, 0, "Liliana's Mastery");
    let before = life(&g);
    cast_with(&mut g, m, first);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 2);
    assert_eq!(g.power(tokens(&g, 0, "Zombie")[0]), 3, "Zombies +1/+1");
    assert_eq!(g.power(champ), 1 + 2 + 1, "two counters and the anthem");
    assert_eq!(g.power(servant), 3);
    assert_eq!(life(&g), vec![before[0] + 2, before[1] - 2]);
}

#[test]
fn skyscanner_draws_and_jade_mage_makes_saprolings() {
    let mut g = game2();
    let sky = hand(&mut g, 0, "Skyscanner");
    let n = g.players[0].hand.len();
    cast_with(&mut g, sky, first);
    assert_eq!(g.players[0].hand.len(), n - 1 + 1);
    let mage = put(&mut g, 0, "Jade Mage");
    act(&mut g, Action::Activate(mage, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 1);
}

#[test]
fn tapped_duals_enter_tapped() {
    for name in ["Elfhame Palace", "Tranquil Expanse", "Coastal Tower"] {
        let mut g = game2();
        let land = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(land));
        settle(&mut g);
        assert!(g.obj(land).tapped, "{name}");
    }
}

#[test]
fn open_the_graves_replaces_a_dead_nontoken_creature() {
    let mut g = game2();
    put(&mut g, 0, "Open the Graves");
    let bears = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, bears, first);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
}

#[test]
fn mire_triton_mills_two_and_gains_two() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Mire Triton");
    let (gy, l) = (g.players[0].graveyard.len(), g.players[0].life);
    cast_with(&mut g, t, first);
    assert_eq!(g.players[0].graveyard.len(), gy + 2);
    assert_eq!(g.players[0].life, l + 2);
}

#[test]
fn absorb_counters_and_gains_three() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(bears)));
    let a = hand(&mut g, 0, "Absorb");
    let l = g.players[0].life;
    cast_with(&mut g, a, first);
    assert_eq!(named(&g, 1, "Grizzly Bears").len(), 1, "Murder was countered");
    assert_eq!(g.players[0].life, l + 3);
}

#[test]
fn infernal_idol_draws_two_for_two_life() {
    let mut g = game2();
    let idol = put(&mut g, 0, "Infernal Idol");
    let (n, l) = (g.players[0].hand.len(), g.players[0].life);
    act(&mut g, Action::Activate(idol, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), n + 2);
    assert_eq!(g.players[0].life, l - 2);
    assert!(named(&g, 0, "Infernal Idol").is_empty());
}

#[test]
fn remorseful_cleric_exiles_a_graveyard() {
    let mut g = game2();
    let cleric = put(&mut g, 0, "Remorseful Cleric");
    graveyard(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(cleric, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert!(g.players[1].graveyard.is_empty());
    assert!(named(&g, 0, "Remorseful Cleric").is_empty());
}

#[test]
fn moorland_haunt_makes_a_flying_spirit_from_a_dead_creature() {
    let mut g = game2();
    let haunt = put(&mut g, 0, "Moorland Haunt");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(haunt, 0, bears));
    settle(&mut g);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 1);
    assert!(g.keywords(spirits[0]).has(Keywords::FLYING));
    assert!(g.players[0]
        .graveyard
        .iter()
        .all(|&c| g.def_of(c).name != "Grizzly Bears"));
}

#[test]
fn crush_contraband_can_exile_both() {
    let mut g = game2();
    let idol = put(&mut g, 1, "Infernal Idol");
    let graves = put(&mut g, 1, "Open the Graves");
    let c = hand(&mut g, 0, "Crush Contraband");
    act(&mut g, Action::CastModal(c, 2)); // the third mode is both
    run(&mut g, pick(vec![Target::Object(idol), Target::Object(graves)]));
    assert!(named(&g, 1, "Infernal Idol").is_empty());
    assert!(named(&g, 1, "Open the Graves").is_empty());
}

#[test]
fn overwhelming_instinct_draws_on_three_attackers() {
    let mut g = game2();
    put(&mut g, 0, "Overwhelming Instinct");
    let a: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let n = g.players[0].hand.len();
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    for &x in &a {
        act(&mut g, Action::Attack(x));
    }
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), n + 1);
}

#[test]
fn loyal_guardian_needs_the_commander() {
    let mut g = game2();
    let guardian = put(&mut g, 0, "Loyal Guardian");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    assert_eq!(g.power(guardian), 4, "commander still in the command zone");
    let mut g = game2();
    let guardian = put(&mut g, 0, "Loyal Guardian");
    let cmd = put(&mut g, 0, "Bello, Bard of the Brambles");
    g.commanders[0] = Some(cmd);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    assert_eq!(g.power(guardian), 5);
}

#[test]
fn twisted_abomination_swampcycles_and_regenerates() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Twisted Abomination");
    act(&mut g, Action::Activate(t, 1));
    settle(&mut g);
    assert!(
        g.players[0].graveyard.contains(&t),
        "cycled (the library has no Swamp to find)"
    );
    let mut g = game2();
    let t = put(&mut g, 0, "Twisted Abomination");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    murder(&mut g, t, first);
    assert_eq!(named(&g, 0, "Twisted Abomination").len(), 1, "regenerated");
}

#[test]
fn moan_and_scatter_make_tokens() {
    let mut g = game2();
    let moan = hand(&mut g, 0, "Moan of the Unhallowed");
    cast_with(&mut g, moan, first);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 2);
    let seeds = hand(&mut g, 0, "Scatter the Seeds");
    cast_with(&mut g, seeds, first);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 3);
}

#[test]
fn warden_of_evos_isle_discounts_fliers() {
    for (warden, castable) in [(false, false), (true, true)] {
        let mut g = game_with(2, 0);
        if warden {
            put(&mut g, 0, "Warden of Evos Isle");
        }
        for _ in 0..2 {
            put(&mut g, 0, "Island");
        }
        let sky = hand(&mut g, 0, "Skyscanner");
        assert_eq!(
            g.legal_actions().contains(&Action::Cast(sky)),
            castable,
            "warden {warden}"
        );
    }
}

#[test]
fn cemetery_reaper_pumps_zombies_and_turns_a_dead_creature_into_one() {
    let mut g = game2();
    let reaper = put(&mut g, 0, "Cemetery Reaper");
    let servant = put(&mut g, 0, "Wayward Servant");
    assert_eq!(g.power(servant), 3);
    assert_eq!(g.power(reaper), 2, "other Zombies only");
    let card = graveyard(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(reaper, 0));
    run(&mut g, pick(vec![Target::Object(card)]));
    assert!(g.players[1].graveyard.is_empty());
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1);
    assert_eq!(g.power(z[0]), 3);
}

#[test]
fn devouring_light_exiles_an_attacker() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let light = hand(&mut g, 0, "Devouring Light");
    turn_of(&mut g, 4, 1);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    cast_with(&mut g, light, pick(vec![Target::Object(bears)]));
    assert!(named(&g, 1, "Grizzly Bears").is_empty());
}

#[test]
fn conclave_tribunal_exiles_until_it_leaves() {
    let mut g = game2();
    let idol = put(&mut g, 1, "Infernal Idol");
    let t = hand(&mut g, 0, "Conclave Tribunal");
    cast_with(&mut g, t, pick(vec![Target::Object(idol)]));
    assert!(named(&g, 1, "Infernal Idol").is_empty());
}

#[test]
fn rootborn_defenses_populates_then_grants_indestructible() {
    let mut g = game2();
    let moan = hand(&mut g, 0, "Moan of the Unhallowed");
    cast_with(&mut g, moan, first);
    let r = hand(&mut g, 0, "Rootborn Defenses");
    cast_with(&mut g, r, first);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 3);
    assert!(z.iter().all(|&x| g.keywords(x).has(Keywords::INDESTRUCTIBLE)));
}

#[test]
fn valor_in_akros_pumps_on_each_creature_entering() {
    let mut g = game2();
    put(&mut g, 0, "Valor in Akros");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Moan of the Unhallowed");
    cast_with(&mut g, m, first);
    assert_eq!(g.power(bears), 4, "two creatures entered");
}

#[test]
fn accursed_duneyard_regenerates_a_zombie() {
    let mut g = game2();
    let yard = put(&mut g, 0, "Accursed Duneyard");
    let servant = put(&mut g, 0, "Wayward Servant");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(yard, 0));
    assert!(!object_targets(&g).contains(&bears), "not a listed type");
    run(&mut g, pick(vec![Target::Object(servant)]));
    murder(&mut g, servant, first);
    assert_eq!(named(&g, 0, "Wayward Servant").len(), 1, "regenerated");
}

#[test]
fn plague_belcher_shrinks_your_creature_and_drains_on_zombie_deaths() {
    let mut g = game2();
    let servant = put(&mut g, 0, "Wayward Servant");
    let b = hand(&mut g, 0, "Plague Belcher");
    cast_with(&mut g, b, pick(vec![Target::Object(servant)]));
    let belcher = named(&g, 0, "Plague Belcher")[0];
    assert_eq!(g.power(belcher), 5);
    let before = life(&g);
    let other = put(&mut g, 0, "Champion of the Perished");
    murder(&mut g, other, first);
    assert_eq!(life(&g)[1], before[1] - 1);
    let before = life(&g);
    murder(&mut g, belcher, first);
    assert_eq!(life(&g)[1], before[1], "not for itself");
}

#[test]
fn archon_of_redemption_gains_the_flier_power() {
    let mut g = game2();
    put(&mut g, 0, "Archon of Redemption");
    let l = g.players[0].life;
    let sky = hand(&mut g, 0, "Skyscanner");
    cast_with(&mut g, sky, yes_or_first);
    assert_eq!(g.players[0].life, l + 1);
    let l = g.players[0].life;
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, yes_or_first);
    assert_eq!(g.players[0].life, l, "no flying");
}

#[test]
fn binding_mummy_taps_when_a_zombie_enters() {
    let mut g = game2();
    put(&mut g, 0, "Binding Mummy");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Champion of the Perished");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(theirs))) {
            Action::Target(Target::Object(theirs))
        } else {
            yes_or_first(g)
        }
    });
    assert!(g.obj(theirs).tapped);
}

#[test]
fn eternal_taskmaster_enters_tapped_and_pays_to_regrow() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Eternal Taskmaster");
    cast_with(&mut g, t, first);
    assert!(g.obj(t).tapped);
    let mut g = game2();
    let t = put(&mut g, 0, "Eternal Taskmaster");
    let card = graveyard(&mut g, 0, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(t));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(card))) {
            Action::Target(Target::Object(card))
        } else {
            yes_or_first(g)
        }
    });
    assert!(g.players[0].hand.contains(&card));
}

#[test]
fn undead_warchief_pumps_zombies_and_discounts_them() {
    let mut g = game_with(2, 0);
    let w = put(&mut g, 0, "Undead Warchief");
    let servant = put(&mut g, 0, "Wayward Servant");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(w), g.toughness(w)), (3, 2));
    assert_eq!((g.power(servant), g.toughness(servant)), (4, 3));
    assert_eq!(g.power(bears), 2);
    // Cemetery Reaper ({1}{B}{B}) for two Swamps.
    for _ in 0..2 {
        put(&mut g, 0, "Swamp");
    }
    let reaper = hand(&mut g, 0, "Cemetery Reaper");
    assert!(g.legal_actions().contains(&Action::Cast(reaper)));
}

#[test]
fn trostani_discordant_makes_soldiers_and_pumps_the_others() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Trostani Discordant");
    cast_with(&mut g, t, first);
    let soldiers = tokens(&g, 0, "Soldier");
    assert_eq!(soldiers.len(), 2);
    assert_eq!(g.power(soldiers[0]), 2);
    assert_eq!(g.power(bears), 3);
    let trostani = named(&g, 0, "Trostani Discordant")[0];
    assert_eq!(g.power(trostani), 1, "others only");
}

#[test]
fn timeless_dragon_cycles_and_eternalizes() {
    let mut g = game2();
    let d = hand(&mut g, 0, "Timeless Dragon");
    let n = g.players[0].hand.len();
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    assert!(g.players[0].graveyard.contains(&d));
    assert_eq!(g.players[0].hand.len(), n, "a Plains for the cycled card");
    act(&mut g, Action::Activate(d, 1));
    settle(&mut g);
    let token = tokens(&g, 0, "Timeless Dragon");
    assert_eq!(token.len(), 1);
    assert_eq!(g.power(token[0]), 4);
    assert!(g.keywords(token[0]).has(Keywords::FLYING));
}

#[test]
fn lazotep_chancellor_amasses_on_discard() {
    let mut g = game2();
    put(&mut g, 0, "Lazotep Chancellor");
    let t = put(&mut g, 0, "Temmet, Naktamun's Will");
    attack(&mut g, t, 1); // Temmet loots: one discard
    let army = tokens(&g, 0, "Zombie Army");
    assert_eq!(army.len(), 1);
    assert_eq!(g.power(army[0]), 2 + 1, "two counters, plus Temmet's draw pump");
}

#[test]
fn unholy_grotto_stacks_a_zombie_card_on_top() {
    let mut g = game2();
    let grotto = put(&mut g, 0, "Unholy Grotto");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let servant = graveyard(&mut g, 0, "Wayward Servant");
    act(&mut g, Action::Activate(grotto, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&servant) && !offered.contains(&bears));
    run(&mut g, pick(vec![Target::Object(servant)]));
    assert_eq!(top_cards(&g, 0, 1), vec![servant]);
}

#[test]
fn lilianas_reaver_makes_them_discard_and_a_tapped_zombie() {
    let mut g = game2();
    let r = put(&mut g, 0, "Liliana's Reaver");
    hand(&mut g, 1, "Grizzly Bears");
    let n = g.players[1].hand.len();
    attack(&mut g, r, 1);
    assert_eq!(g.players[1].hand.len(), n - 1);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1);
    assert!(g.obj(z[0]).tapped);
}

#[test]
fn consumed_by_greed_takes_the_biggest_and_regrows_with_the_gift() {
    let mut g = game2();
    let small = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 1, "Isperia, Supreme Judge");
    let card = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Consumed by Greed");
    let n1 = g.players[1].hand.len();
    act(&mut g, Action::CastKicked(c));
    run(&mut g, pick(vec![Target::Player(1), Target::Object(card)]));
    assert!(named(&g, 1, "Isperia, Supreme Judge").is_empty());
    assert_eq!(named(&g, 1, "Grizzly Bears"), vec![small]);
    assert!(g.players[0].hand.contains(&card));
    assert_eq!(g.players[1].hand.len(), n1 + 1, "the gift");
}

#[test]
fn marchesas_decree_crowns_you_and_taxes_attackers() {
    let mut g = game2();
    let decree = hand(&mut g, 0, "Marchesa's Decree");
    cast_with(&mut g, decree, first);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    let bears = put(&mut g, 1, "Grizzly Bears");
    let before = life(&g);
    opponent_attacks(&mut g, bears, None, first);
    assert_eq!(life(&g)[1], before[1] - 1);
}

#[test]
fn marchesas_decree_four_players_taxes_the_attackers_controller() {
    let mut g = multi(4);
    put(&mut g, 0, "Marchesa's Decree");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let before = life(&g);
    turn_of(&mut g, 4, 2);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::AttackPlayer(bears, 0));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    let after = life(&g);
    assert_eq!(after[2], before[2] - 1);
    assert_eq!((after[1], after[3]), (before[1], before[3]));
}

#[test]
fn never_destroys_then_return_exiles_a_card_for_a_zombie() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Never // Return");
    assert!(
        !g.legal_actions().contains(&Action::CastOmen(c)),
        "Return only from the graveyard"
    );
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert!(named(&g, 1, "Grizzly Bears").is_empty());
    let dead = g.players[1].graveyard[0];
    act(&mut g, Action::CastOmen(c));
    run(&mut g, pick(vec![Target::Object(dead)]));
    assert!(g.players[1].graveyard.is_empty());
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
    assert!(!g.players[0].graveyard.contains(&c), "exiled");
}

#[test]
fn rally_of_wings_untaps_and_pumps_fliers() {
    let mut g = game2();
    let isperia = put(&mut g, 0, "Isperia, Supreme Judge");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    let r = hand(&mut g, 0, "Rally of Wings");
    cast_with(&mut g, r, first);
    assert!(!g.obj(bears).tapped);
    assert_eq!(g.power(isperia), 8);
    assert_eq!(g.power(bears), 2);
}
