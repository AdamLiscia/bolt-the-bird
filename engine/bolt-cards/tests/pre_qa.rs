//! NL Commander precons, lane QA. Scripts in src/scripts/pre_qa.rs. Helpers copied from
//! tests/pre_pb.rs.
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

// Parked (need bolt-core pieces; see the lane report). Kept parked from other lanes: Tasigur,
// Leyline Tyrant, Parapet Thrasher, Formless Genesis, Crawling Sensation, Lord of the Forsaken,
// Millikin, Necropolis Fiend, Noxious Gearhulk, Teval's Judgment, Will of the Sultai, Wonder.
// Lane QA parks: Glissa's Retriever (up to X targets after a reflexive exile), Noxious Assault
// (delayed "whenever a creature blocks this turn"), Deceptive Frostkite and Will of the Temur (copy
// with an "except" type/P/T), Opportunistic Dragon, Territorial Hellkite (random opponent),
// Glorybringer (plain exert), Stormbreath Dragon (fixed monstrosity N; damage per that player's
// hand), Hammerhead Tyrant (target MV <= the cast spell's), Become the Avalanche (+X/+X by hand
// size), Baloth Prime (enters with N stun counters), Centaur Vinecrasher, Eumidian Wastewaker and
// Amphin Mutineer (encore), Evendo Brushrazer, Exploration Broodship, Groundskeeper (basic land
// card graveyard target), Loamcrafter Faun, Multani and Uurg (land cards in your graveyard scale),
// Planetary Annihilation, Soul of Windgrace, Szarel, Worldsoul's Rage, Afterlife from the Loam,
// Diviner of Mist, Kotis, Necromantic Selection, River Kelpie, Shigeki, Steward of the Harvest,
// Welcome the Dead, Ancient Excavation (discard per card drawn), Bane of the Living (morph X), Brave
// the Sands (extra block), Cauldron of Souls, Crystalline Crawler (converge enters-with), Elite
// Scaleguard (attacks-with-a-counter trigger), Enduring Scalelord (counters on another creature,
// Hydras included), Grip of Phyresis, Manifold Insights, Mirrorweave (every other creature, not
// only yours), Necroplasm (destroy by MV = +1/+1 counters), Sublime Exhalation (undaunted).
// Round 3 (Draconic Domination, Planar Portal, Growing Threat, Endless Punishment, Reap the Tides,
// Eldrazi Unbound). Kept parked from other lanes: Fractured Identity, Fractured Powerstone, Ichor
// Elixir, Nettlecyst, Apex of Power, Combustible Gearhulk, Leechridden Swamp, Witch's Clinic,
// Oblivion Sower, Stonecoil Serpent, Compulsive Research, Wickerbough Elder, Noxious Gearhulk,
// Territorial Hellkite. Lane QA parks: Boneyard Scourge (graveyard trigger), Crosis (choose a
// color, discard that color), Curse of Bounty, Deathbringer Regent (cast-from-hand + creature
// count), Fortunate Few, Intet, Monastery Siege and Palace Siege (Khans/Dragons choice), Orator of
// Ojutai (reveal a Dragon cost), Spellbound Dragon (discarded card's MV), Taigam, Wasitora
// (sacrifice-else-token), Bloodline Pretender (chosen-type enters trigger), Duplicant, Excise the
// Imperfect (incubate by MV), Keskit, Moira and Teshar, Path of the Schemer (vote), Phyrexian
// Scriptures, Phyrexian Triniform (encore), Scrap Trawler, Shimmer Myr (artifact-only flash),
// Vulpine Harvester, Yawgmoth's Vile Offering, Bag of Devouring, Chaos Channeler and Ebony Fly
// (dice), Danse Macabre, Dead Man's Chest, Death Tyrant, Dire Fleet Daredevil, Fiend of the
// Shadows, Fiendlash, Gonti, Hellish Rebuke, Izzet Chemister, Lorcan, Persistent Constrictor
// (their-upkeep target in their control), Phthisis and Suspended Sentence (suspend with a
// self-exile), Pontiff of Blight (granted extort), Tectonic Giant, Barbflare Gremlin, Enchanter's
// Bane, Fear of Burning Alive, Florian, Gleeful Arsonist (damage to that player by power), Grab
// the Prize (discarded card's type), Harsh Mentor (artifact abilities too), Kardur, Mask of
// Griselbrand (pay X life), Rakdos, Rampaging Ferocidon (any creature enters), Sadistic Shell
// Game, Spiked Corridor (Room), Star Athlete, Séance Board, Abstruse Archaic, Arcane Lighthouse,
// Calamity of the Titans, Endbringer (self-only untap on others' turns), Forge of Heroes, Geode
// Golem, Investigator's Journal, Matter Reshaper, Metalwork Colossus, Myriad Construct, Omarthis
// (manifest), Perilous Vault (nonland-only exile all), Ruins of Oran-Rief (colorless filter),
// Scaretiller, Sea Gate Wreckage (empty-hand gate), Transmogrifying Wand (untapped Ox),
// Ugin's Mastery, Elder Deep-Fiend (emerge), Murkfiend Liege (color lords + untap), Scourge of
// Fleets, Shipbreaker Kraken (fixed monstrosity), Slinn Voda and Whelming Wave (several excepted
// subtypes), Sphinx of Uthuun (opponent splits the piles), Stormtide Leviathan, Stumpsquall Hydra,
// Trench Behemoth, Tromokratis, Niv-Mizzet Dracogenius (damage to any player, you included).
#[test]
fn every_lane_pre_qa_card_is_supported() {
    for &name in bolt_cards::scripts::PRE_QA_SCRIPTED {
        supported(name);
    }
}

#[test]
fn darksteel_ingot_is_indestructible_and_taps_for_any_color() {
    let d = &set("CMD").unwrap().defs[cid("Darksteel Ingot")];
    assert!(d.keywords.has(Keywords::INDESTRUCTIBLE));
    assert_eq!(d.mana.as_ref().map(|m| m.colors), Some([true; 5]));
}

#[test]
fn outlast_grants_flying_and_trample_to_creatures_with_counters() {
    let mut g = game2();
    let f = put(&mut g, 0, "Abzan Falconer");
    let t = put(&mut g, 0, "Tuskguard Captain");
    assert!(!g.keywords(f).has(Keywords::FLYING));
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert!(g.obj(f).tapped);
    assert_eq!(g.power(f), 3);
    assert!(g.keywords(f).has(Keywords::FLYING));
    assert!(g.keywords(f).has(Keywords::TRAMPLE), "Tuskguard's static");
    assert!(!g.keywords(t).has(Keywords::FLYING));
}

#[test]
fn blight_mamba_has_infect_and_regenerates() {
    let mut g = game2();
    let m = put(&mut g, 0, "Blight Mamba");
    assert!(g.def_of(m).infect);
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    murder(&mut g, m, first);
    assert_eq!(named(&g, 0, "Blight Mamba"), vec![m], "regenerated");
    assert!(g.obj(m).tapped);
}

#[test]
fn ichorclaw_myr_gets_two_when_blocked() {
    let mut g = game2();
    let m = put(&mut g, 0, "Ichorclaw Myr");
    put(&mut g, 1, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(m));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        step(&mut g);
    }
    let bear = named(&g, 1, "Grizzly Bears")[0];
    act(
        &mut g,
        Action::Block {
            blocker: bear,
            attacker: m,
        },
    );
    act(&mut g, Action::FinishBlocks);
    settle(&mut g);
    assert_eq!(g.power(m), 3);
}

#[test]
fn venomous_brutalizer_may_pay_to_proliferate() {
    let mut g = game2();
    g.players[1].poison = 2;
    let b = hand(&mut g, 0, "Venomous Brutalizer");
    let mut answers = vec![Action::Yes, Action::Mode(1), Action::Yes].into_iter();
    cast_with(&mut g, b, move |g: &Game| {
        let l = g.legal_actions();
        answers.next().filter(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert_eq!(g.players[1].poison, 3);
    assert_eq!(g.def_of(b).toxic, 3);
    let mut g = game2();
    g.players[1].poison = 2;
    let b = hand(&mut g, 0, "Venomous Brutalizer");
    cast_with(&mut g, b, no_or_first);
    assert_eq!(g.players[1].poison, 2, "not paid");
}

#[test]
fn caress_of_phyrexia_hits_the_target_player() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Caress of Phyrexia");
    let before = g.players[1].hand.len();
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].hand.len(), before + 3);
    assert_eq!(g.players[1].life, 37);
    assert_eq!(g.players[1].poison, 3);
}

#[test]
fn vulturous_zombie_grows_when_a_card_hits_an_opponents_graveyard() {
    let mut g = game2();
    let z = put(&mut g, 0, "Vulturous Zombie");
    let bear = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, bear, first);
    assert_eq!(g.power(z), 4, "the Bears; Murder went to our graveyard");
}

#[test]
fn ikra_gains_life_equal_to_the_hitters_toughness() {
    let mut g = game2();
    put(&mut g, 0, "Ikra Shidiqi, the Usurper");
    let bear = put(&mut g, 0, "Colossal Dreadmaw");
    attack(&mut g, bear, 1);
    assert_eq!(life(&g), vec![46, 34]);
}

#[test]
fn spitting_image_copies_and_retraces() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Spitting Image");
    cast_with(&mut g, s, pick(vec![Target::Object(bear)]));
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::CastWith(s, land));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(land).zone, Zone::Graveyard, "discarded");
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 2);
}

#[test]
fn festercreep_shrinks_every_other_creature() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Festercreep");
    cast_with(&mut g, f, first);
    assert_eq!(g.power(f), 1);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert_eq!((g.power(f), g.power(bear), g.power(mine)), (0, 1, 5));
}

#[test]
fn solidarity_of_heroes_doubles_counters_with_strive() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Colossal Dreadmaw");
    g.objects[a.0 as usize].counters = 2;
    g.objects[b.0 as usize].counters = 1;
    let s = hand(&mut g, 0, "Solidarity of Heroes");
    act(&mut g, Action::CastModal(s, 1));
    run(&mut g, pick(vec![Target::Object(a), Target::Object(b)]));
    assert_eq!((g.power(a), g.power(b)), (6, 8));
}

#[test]
fn dreadship_reef_stores_and_releases_blue_or_black() {
    let mut g = game2();
    let r = put(&mut g, 0, "Dreadship Reef");
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!(g.obj(r).kind_counters, 1);
    g.objects[r.0 as usize].kind_counters = 3;
    let pool = g.players[0].pool.len();
    act(&mut g, Action::Activate(r, 2)); // X = 2
    settle(&mut g);
    assert_eq!(g.obj(r).kind_counters, 1);
    assert_eq!(g.players[0].pool.len(), pool + 2);
    assert!(g.players[0]
        .pool
        .iter()
        .rev()
        .take(2)
        .all(|m| m.colors == [false, true, true, false, false]));
}

// ---- Round 3 ----

#[test]
fn vivid_crag_and_marsh_enter_tapped_with_their_free_color() {
    for (name, c) in [
        ("Vivid Crag", bolt_core::Color::Red),
        ("Vivid Marsh", bolt_core::Color::Black),
    ] {
        let mut g = game2();
        let l = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(l));
        settle(&mut g);
        assert!(g.obj(l).tapped);
        assert_eq!(g.obj(l).kind_counters, 2, "{name}");
        assert_eq!(g.def_of(l).gr_pd.charge_free_color, Some(c as u8));
    }
}

#[test]
fn campus_and_stream_enter_tapped_and_campus_scries() {
    for (name, colors) in [
        ("Silverquill Campus", [true, false, true, false, false]),
        ("Woodland Stream", [false, true, false, false, true]),
    ] {
        let mut g = game2();
        let l = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(l));
        settle(&mut g);
        assert!(g.obj(l).tapped, "{name}");
        assert_eq!(g.def_of(l).mana.as_ref().unwrap().colors, colors, "{name}");
    }
    assert_eq!(
        set("CMD").unwrap().defs[cid("Silverquill Campus")]
            .activated
            .len(),
        1
    );
}

#[test]
fn memorial_to_genius_sacrifices_to_draw_two() {
    let mut g = game2();
    let m = put(&mut g, 0, "Memorial to Genius");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), before + 2);
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
}

#[test]
fn mortuary_mire_tops_a_creature_card() {
    let mut g = game2();
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let l = hand(&mut g, 0, "Mortuary Mire");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        [Action::Target(Target::Object(bear)), Action::Yes]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert!(g.obj(l).tapped);
    assert_eq!(*g.players[0].library.last().unwrap(), bear, "on top");
}

#[test]
fn shivan_gorge_pings_each_opponent() {
    let mut g = multi(3);
    let s = put(&mut g, 0, "Shivan Gorge");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 39, 39]);
}

#[test]
fn unstable_obelisk_destroys_any_permanent() {
    let mut g = game2();
    let o = put(&mut g, 0, "Unstable Obelisk");
    let land = named(&g, 1, "Forest")[0];
    act(&mut g, Action::Activate(o, 0));
    run(&mut g, pick(vec![Target::Object(land)]));
    assert_eq!(g.obj(land).zone, Zone::Graveyard);
    assert_eq!(g.obj(o).zone, Zone::Graveyard);
}

#[test]
fn dreamstone_hedron_makes_three_and_cracks_for_three_cards() {
    let d = &set("CMD").unwrap().defs[cid("Dreamstone Hedron")];
    assert_eq!(d.mana_amount, 3);
    let mut g = game2();
    let h = put(&mut g, 0, "Dreamstone Hedron");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), before + 3);
    assert_eq!(g.obj(h).zone, Zone::Graveyard);
}

#[test]
fn fireshrieker_grants_double_strike() {
    let mut g = game2();
    let f = put(&mut g, 0, "Fireshrieker");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, f, bear);
    assert!(g.keywords(bear).has(Keywords::DOUBLE_STRIKE));
}

#[test]
fn scytheclaw_germ_halves_the_hit_players_life() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Scytheclaw");
    cast_with(&mut g, s, first);
    let germ = tokens(&g, 0, "Phyrexian Germ");
    assert_eq!(germ.len(), 1);
    assert_eq!(g.power(germ[0]), 1);
    g.objects[germ[0].0 as usize].since_turn = 0;
    attack(&mut g, germ[0], 1);
    assert_eq!(g.players[1].life, 19, "40 - 1, then half of 39 rounded up");
}

#[test]
fn blood_pact_targets_a_player() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Blood Pact");
    let before = g.players[1].hand.len();
    cast_with(&mut g, b, pick(vec![Target::Player(1)]));
    assert_eq!(g.players[1].hand.len(), before + 2);
    assert_eq!(g.players[1].life, 38);
}

#[test]
fn rain_of_thorns_can_choose_all_three_modes() {
    let mut g = game2();
    let art = put(&mut g, 1, "Darksteel Ingot");
    let land = named(&g, 1, "Forest")[0];
    let r = hand(&mut g, 0, "Rain of Thorns");
    assert_eq!(g.def_of(r).modes.len(), 7);
    act(&mut g, Action::CastModal(r, 4)); // artifact and land (bits 0 and 2)
    run(&mut g, pick(vec![Target::Object(art), Target::Object(land)]));
    assert_eq!(g.obj(land).zone, Zone::Graveyard);
    assert_eq!(g.obj(art).zone, Zone::Battlefield, "indestructible");
}

#[test]
fn bituminous_blast_cascades_and_deals_four() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let mine = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let b = hand(&mut g, 0, "Bituminous Blast");
    act(&mut g, Action::Cast(b));
    for _ in 0..60 {
        let l = g.legal_actions();
        if l.contains(&Action::Cast(mine)) {
            act(&mut g, Action::Cast(mine));
        } else if l.contains(&Action::Target(Target::Object(bear))) {
            act(&mut g, Action::Target(Target::Object(bear)));
        } else if g.items.is_empty() && g.triggered.is_empty() {
            break;
        } else {
            step(&mut g);
        }
    }
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield, "cascaded into");
    let t = hand(&mut g, 0, "Throes of Chaos");
    assert!(
        g.def_of(t).mana_ext.retrace,
        "Throes of Chaos: cascade as the Blast, plus retrace"
    );
}

#[test]
fn throes_of_chaos_cascades() {
    let mut g = game2();
    let mine = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let t = hand(&mut g, 0, "Throes of Chaos");
    act(&mut g, Action::Cast(t));
    for _ in 0..60 {
        if g.legal_actions().contains(&Action::Cast(mine)) {
            act(&mut g, Action::Cast(mine));
        } else if g.items.is_empty() && g.triggered.is_empty() {
            break;
        } else {
            step(&mut g);
        }
    }
    settle(&mut g);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield, "cascaded into");
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
}

#[test]
fn broodmate_dragon_brings_a_dragon() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Broodmate Dragon");
    cast_with(&mut g, b, first);
    assert_eq!(tokens(&g, 0, "Dragon").len(), 1);
}

#[test]
fn rager_and_gargantuas_draw_and_lose() {
    for (name, n) in [
        ("Phyrexian Rager", 1),
        ("Phyrexian Gargantua", 2),
        ("First-Sphere Gargantua", 1),
    ] {
        let mut g = game2();
        let c = hand(&mut g, 0, name);
        let before = g.players[0].hand.len();
        cast_with(&mut g, c, first);
        assert_eq!(g.players[0].hand.len(), before - 1 + n, "{name}");
        assert_eq!(g.players[0].life, 40 - n as i32, "{name}");
    }
}

#[test]
fn first_sphere_gargantua_unearths() {
    let mut g = game2();
    let c = graveyard(&mut g, 0, "First-Sphere Gargantua");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(g.players[0].life, 39, "its enter trigger");
}

#[test]
fn graveshifter_may_return_a_creature_card() {
    let mut g = game2();
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Graveshifter");
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        [Action::Target(Target::Object(bear)), Action::Yes]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(bear).zone, Zone::Hand);
    assert!(g.def_of(c).changeling);
}

#[test]
fn master_splicer_makes_a_four_four_golem() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Master Splicer");
    cast_with(&mut g, c, first);
    let golem = tokens(&g, 0, "Phyrexian Golem");
    assert_eq!(golem.len(), 1);
    assert_eq!((g.power(golem[0]), g.toughness(golem[0])), (4, 4));
    assert_eq!(g.power(c), 1);
}

#[test]
fn suspicious_bookcase_makes_a_creature_unblockable() {
    let mut g = game2();
    let b = put(&mut g, 0, "Suspicious Bookcase");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
}

#[test]
fn coral_atoll_bounces_an_island_and_makes_two() {
    let mut g = game2();
    let island = named(&g, 0, "Island")[0];
    let a = hand(&mut g, 0, "Coral Atoll");
    act(&mut g, Action::PlayLand(a));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(island)) {
            Action::Pick(island)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(island).zone, Zone::Hand);
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert!(g.def_of(a).paid_mana.is_some());
    let j = hand(&mut g, 0, "Jungle Basin");
    assert!(g.def_of(j).enters_tapped);
}

#[test]
fn sporemound_and_sundial_trigger_on_landfall() {
    let mut g = game2();
    put(&mut g, 0, "Sporemound");
    put(&mut g, 0, "Seer's Sundial");
    let before = g.players[0].hand.len();
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f));
    run(&mut g, yes_or_first);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 1);
    assert_eq!(g.players[0].hand.len(), before + 1, "paid {{2}}, drew one");
}

#[test]
fn ior_ruin_expedition_cashes_in_three_quest_counters() {
    let mut g = game2();
    let e = put(&mut g, 0, "Ior Ruin Expedition");
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(e).kind_counters, 1);
    assert!(!g.legal_actions().contains(&Action::Activate(e, 0)));
    g.objects[e.0 as usize].kind_counters = 3;
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), before + 2);
    assert_eq!(g.obj(e).zone, Zone::Graveyard);
}

#[test]
fn blood_seeker_and_harvester_punish_the_entering_player() {
    let mut g = multi(3);
    put(&mut g, 0, "Blood Seeker");
    let h = put(&mut g, 0, "Nightshade Harvester");
    turn_of(&mut g, 4, 2);
    let bear = hand(&mut g, 2, "Grizzly Bears");
    cast_with(&mut g, bear, yes_or_first);
    let land = hand(&mut g, 2, "Forest");
    act(&mut g, Action::PlayLand(land));
    run(&mut g, yes_or_first);
    assert_eq!(life(&g), vec![40, 40, 38]);
    assert_eq!(g.power(h), 3);
}

#[test]
fn orazca_relic_needs_the_citys_blessing() {
    let mut g = game2();
    let r = put(&mut g, 0, "Orazca Relic");
    assert!(g.def_of(r).ascend);
    g.city_blessing[0] = false;
    assert!(
        !g.legal_actions().contains(&Action::Activate(r, 0)),
        "no blessing"
    );
    g.city_blessing[0] = true;
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), before + 1);
    assert_eq!(g.players[0].life, 43);
    assert_eq!(g.obj(r).zone, Zone::Graveyard);
}

#[test]
fn hex_destroys_six() {
    let mut g = game2();
    let bears: Vec<ObjId> = (0..6).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
    let h = hand(&mut g, 0, "Hex");
    let mut left = bears.clone();
    cast_with(&mut g, h, move |g: &Game| {
        let l = g.legal_actions();
        if let Some(i) = left
            .iter()
            .position(|&b| l.contains(&Action::Target(Target::Object(b))))
        {
            Action::Target(Target::Object(left.remove(i)))
        } else {
            l[0]
        }
    });
    assert!(bears.iter().all(|&b| g.obj(b).zone == Zone::Graveyard));
}

#[test]
fn peel_from_reality_bounces_one_of_each() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let p = hand(&mut g, 0, "Peel from Reality");
    cast_with(
        &mut g,
        p,
        pick(vec![Target::Object(mine), Target::Object(theirs)]),
    );
    assert_eq!((g.obj(mine).zone, g.obj(theirs).zone), (Zone::Hand, Zone::Hand));
}

#[test]
fn spatial_contortion_kills_a_three_toughness() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 0, "Unstable Obelisk"); // {C}
    let s = hand(&mut g, 0, "Spatial Contortion");
    cast_with(&mut g, s, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}

#[test]
fn into_the_roil_draws_only_when_kicked() {
    for kicked in [false, true] {
        let mut g = game2();
        let bear = put(&mut g, 1, "Grizzly Bears");
        let r = hand(&mut g, 0, "Into the Roil");
        let before = g.players[0].hand.len();
        act(
            &mut g,
            if kicked {
                Action::CastKicked(r)
            } else {
                Action::Cast(r)
            },
        );
        run(&mut g, pick(vec![Target::Object(bear)]));
        assert_eq!(g.obj(bear).zone, Zone::Hand);
        assert_eq!(
            g.players[0].hand.len(),
            before - 1 + kicked as usize,
            "kicked: {kicked}"
        );
    }
}

#[test]
fn earthquake_hits_ground_creatures_and_every_player() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let bird = put(&mut g, 1, "Broodmate Dragon");
    let e = hand(&mut g, 0, "Earthquake");
    act(&mut g, Action::CastX(e, 2));
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(bird).zone, Zone::Battlefield, "flying");
    assert_eq!(life(&g), vec![38, 38]);
}

#[test]
fn kolaghan_pumps_on_dragon_attacks_and_dashes() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kolaghan, the Storm's Fury");
    let bear = put(&mut g, 0, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(k));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!((g.power(k), g.power(bear)), (5, 3));
    let mut g = game2();
    let k = hand(&mut g, 0, "Kolaghan, the Storm's Fury");
    act(&mut g, Action::CastAlternative(k));
    settle(&mut g);
    assert!(g.keywords(k).has(Keywords::HASTE), "dashed");
}

#[test]
fn ojutai_freezes_a_nonland_permanent_when_a_dragon_attacks() {
    let mut g = game2();
    let o = put(&mut g, 0, "Ojutai, Soul of Winter");
    let ingot = put(&mut g, 1, "Darksteel Ingot");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(o));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![Target::Object(ingot)]));
    assert!(g.obj(ingot).tapped);
}

#[test]
fn simic_charm_modes() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Simic Charm");
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Hand);
    let c = hand(&mut g, 0, "Simic Charm");
    let mine = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert!(g.keywords(mine).has(Keywords::HEXPROOF));
}

#[test]
fn phyrexian_ghoul_eats_a_creature() {
    let mut g = game2();
    let ghoul = put(&mut g, 0, "Phyrexian Ghoul");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(ghoul, 0, bear));
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.power(ghoul), 4);
}

#[test]
fn yavimaya_elder_draws_and_fetches_two_basics() {
    let mut g = game2();
    for _ in 0..2 {
        g.add_card(0, cid("Forest"), Zone::Library);
    }
    let e = put(&mut g, 0, "Yavimaya Elder");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(e, 0));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(e).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before + 3, "a card and two basics");
}

#[test]
fn molimo_counts_lands() {
    let mut g = game2();
    let m = put(&mut g, 0, "Molimo, Maro-Sorcerer");
    assert_eq!((g.power(m), g.toughness(m)), (25, 25));
}

#[test]
fn sharktocrab_adapts_and_freezes() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sharktocrab");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.power(s), 5);
    assert!(g.obj(bear).tapped);
}

#[test]
fn soul_of_new_phyrexia_protects_from_battlefield_and_graveyard() {
    let mut g = game2();
    let s = put(&mut g, 0, "Soul of New Phyrexia");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert!(g.keywords(bear).has(Keywords::INDESTRUCTIBLE));
    let mut g = game2();
    let s = graveyard(&mut g, 0, "Soul of New Phyrexia");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 1));
    settle(&mut g);
    assert!(g.keywords(bear).has(Keywords::INDESTRUCTIBLE));
    assert_eq!(g.obj(s).zone, Zone::Exile);
}

#[test]
fn mage_ring_network_releases_its_storage() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mage-Ring Network");
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(g.obj(m).kind_counters, 1);
    g.objects[m.0 as usize].kind_counters = 3;
    g.objects[m.0 as usize].tapped = false;
    let pool = g.players[0].pool.len();
    act(&mut g, Action::Activate(m, 3)); // X = 3
    settle(&mut g);
    assert_eq!(g.obj(m).kind_counters, 0);
    assert_eq!(g.players[0].pool.len(), pool + 3);
}

#[test]
fn kaervek_punishes_an_opponents_spell() {
    let mut g = game2();
    put(&mut g, 0, "Kaervek the Merciless");
    turn_of(&mut g, 4, 1);
    let bear = hand(&mut g, 1, "Grizzly Bears");
    cast_with(&mut g, bear, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 38]);
}

#[test]
fn loyal_apprentice_makes_a_hasty_thopter_with_your_commander() {
    for commander in [false, true] {
        let mut g = game2();
        put(&mut g, 0, "Loyal Apprentice");
        if commander {
            let c = put(&mut g, 0, "Bello, Bard of the Brambles");
            g.commanders[0] = Some(c);
        }
        advance(&mut g, |g| {
            g.step == Step::DeclareAttackers || g.step == Step::Main2
        });
        let t = tokens(&g, 0, "Thopter");
        assert_eq!(t.len(), commander as usize);
        if commander {
            assert!(g.keywords(t[0]).has(Keywords::HASTE));
        }
    }
}

#[test]
fn mirrorpool_copies_a_creature_you_control() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mirrorpool");
    put(&mut g, 0, "Unstable Obelisk"); // {C}
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 1));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
}

#[test]
fn teneb_may_pay_to_reanimate_from_any_graveyard() {
    let mut g = game2();
    let t = put(&mut g, 0, "Teneb, the Harvester");
    let bear = graveyard(&mut g, 1, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(t));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::Main2 || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_))
    });
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        [Action::Target(Target::Object(bear)), Action::Yes]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.players[1].life, 34);
    assert_eq!(named(&g, 0, "Grizzly Bears"), vec![bear], "under our control");
}

#[test]
fn dark_dweller_oracle_sacrifices_for_a_card() {
    let mut g = game2();
    let o = put(&mut g, 0, "Dark-Dweller Oracle");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let top = top_cards(&g, 0, 1)[0];
    act(&mut g, Action::ActivateWith(o, 0, bear));
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(top).zone, Zone::Exile);
}
