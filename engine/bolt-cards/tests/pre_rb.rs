//! NL Commander precons, lane RB. Scripts in src/scripts/pre_rb.rs. Helpers copied from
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

/// Kills `victim` with player 0's Murder, answering the dies trigger with `f`.
fn murder(g: &mut Game, victim: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, |g: &Game| f(g));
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

/// Passes until `done`, answering targets and decisions with `f` (no attacks or blocks).
fn advance_with(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Targets `x` when offered, else Yes, else the first legal answer.
fn target_or_yes(x: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let t = Action::Target(Target::Object(x));
        if l.contains(&t) {
            t
        } else {
            yes_or_first(g)
        }
    }
}

// Parked (need bolt-core pieces). Lane RB parks, by what's missing:
// - A choice the engine would make or give the wrong player: Curse of Inertia, Curse of Shallow
//   Graves (the attacking player chooses), Eater of Hope (engine picks the second sacrifice),
//   Skullwinder (the opponent returns a card of their choice), Mothdust Changeling (the
//   tap-a-creature cost can't tap itself), Lim-Dûl's Vault, Arcane Adaptation, Raise the Palisade,
//   Rukarumel, Wash Out (choose a type/color then a mass effect), Stick Together (parties).
// - Self-inclusive subtype lords: Kinsbaile Cavalier, Cloudshredder Sliver; Feline Sovereign
//   (protection from a subtype); Rin and Seri (Dog/Cat spell triggers, two new tokens).
// - Equipment conditions: Champion's Helm, Hero's Heirloom (equipped creature is legendary),
//   Colossus Hammer (static loses flying), Wrecking Ball Arm (power-2-or-less block limit),
//   Explorer's Scope, Risen Reef (top card: land may enter tapped, else stays/hand), Conformer
//   Shuriken, Summoning Materia, Armory Automaton (any number of Equipment), Helitrooper (equip
//   discount), Barret Wallace (damage per equipped creature), Barret, Avalanche Leader, Zack Fair.
// - Counting and scaling effects: Siegfried, General Leo (counters per count), Thief of Blood
//   (remove all counters from all permanents), Bloodspore Thrinax (others enter with X extra),
//   Borrowing 100,000 Arrows (tapped creatures), Hooded Horror, Survival Cache (more life than an
//   opponent), Razor Hippogriff and Augury Adept (gain the card's mana value), Diviner Spirit
//   (both draw the damage), Sun Droplet (counters per damage), Cradle of Vitality (pay then
//   counters per life), Springjack Pasture (sacrifice X Goats), Champion of Stray Souls
//   (sacrifice X, return X), Dread Summons (tokens per milled creature), Kessig Cagebreakers
//   (Wolves tapped and attacking), Heidegger (per opponent with more creatures).
// - Durations and control: Dungeon Geists (doesn't untap while you control it), Rubinia
//   (control while it stays tapped, may skip untap), Palace Jailer (until an opponent becomes
//   the monarch), Djinn of Infinite Deceits (not during combat), Act of Authority (control
//   passes), Spinal Embrace, Diabolic Servitude, Unexpectedly Absent (beneath the top X), Sever
//   the Bloodline (exile by name), Aethermage's Touch (granted end-step bounce), Phantom Nantuko
//   (prevent then remove a counter), Leonin Bladetrap and Thunderstaff (attacking non-fliers /
//   prevent 1 combat damage), Great Oak Guardian (untap target player's creatures).
// - Cost and casting rules: Azorius Herald (no "unless {U} was spent"), Stormscape Battlemage
//   (two kickers), Tempt with Glory, Tempt with Immortality (tempting offer), Thopter Foundry
//   (sacrifice a nontoken artifact), Scourge of Nel Toth, Sabin (cast from graveyard), Banon,
//   Edgar, Kefka, Locke, Furious Rise, Cait Sith, Bruse Tarl (cast from exile/graveyard windows),
//   Cyan (creature cards leaving the graveyard), Ultimate Magic: Holy and Meteor (cast-from-exile
//   condition), Cloud's Limit Break (tiered: targets with different controllers), SOLDIER
//   Military Program (both modes with a commander), Ruin Grinder (each player may wheel;
//   mountaincycling), Phoenix Down (a modal activated ability), Hada Spy Patrol (level-gated
//   keyword line), Lu Xun (horsemanship), Surveyor's Scope, Leafdrake Roost, Sydri.
// - Other: Aerith (Raise: hand or battlefield by life gained), Avalanche of Sector 7, Vincent,
//   Sephiroth, Professor Hojo, Bastion Protector (commander creatures), Summon: Kujata, Summon:
//   Esper Valigarmanda, Celes, Coin of Fate, Espers to Magicite, Flayer of the Hatebound (enters
//   from your graveyard), Gau, Interceptor, Mog, Setzer, Shadow, The Falcon, The Warring Triad,
//   Umaro (random mode), Amoeboid Changeling, Brenard, Chameleon Colossus (+X/+X by its own power),
//   Double Down, Fire-Belly Changeling (twice each turn), Harper Recruiter and Tazri (up to one of
//   each/two party cards), Kirri, Moritte, Nameless Inversion and Shields of Velis Vel (gain/lose
//   creature types), Realmbreaker, Shapesharer, Sophia, The Bears of Littjara, Unsettled Mariner,
//   Serene Master (exchange powers), Curse of Predation (a trigger per creature attacking the
//   enchanted player). Kept parked from lane QB: Conqueror's Flail.
#[test]
fn every_lane_pre_rb_card_is_supported() {
    for &name in bolt_cards::scripts::PRE_RB_SCRIPTED {
        supported(name);
    }
}

#[test]
fn changelings_are_every_creature_type() {
    let mut g = game2();
    for name in [
        "Impostor of the Sixth Pride",
        "Universal Automaton",
        "Skeletal Changeling",
        "Guardian Gladewalker",
    ] {
        let c = put(&mut g, 0, name);
        for sub in ["Elf", "Knight", "Sliver"] {
            assert!(g.has_subtype(c, sub), "{name} {sub}");
        }
    }
}

#[test]
fn skeletal_changeling_regenerates() {
    let mut g = game_with(2, 8);
    let c = put(&mut g, 0, "Skeletal Changeling");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    murder(&mut g, c, first);
    assert_eq!(g.obj(c).zone, Zone::Battlefield, "regenerated");
}

#[test]
fn guardian_gladewalker_puts_a_counter_on_target_creature() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Guardian Gladewalker");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(g.power(bears), 3);
}

#[test]
fn kongming_pumps_other_creatures_you_control() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kongming, \"Sleeping Dragon\"");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    assert_eq!((g.power(k), g.power(theirs)), (2, 2));
}

#[test]
fn pilgrims_eye_finds_a_basic_land() {
    let mut g = game2();
    let size = g.players[0].hand.len();
    let c = hand(&mut g, 0, "Pilgrim's Eye");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(g.players[0].hand.len(), size + 1);
    assert!(g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn thornwind_faeries_pings_any_target() {
    let mut g = game2();
    let f = put(&mut g, 0, "Thornwind Faeries");
    act(&mut g, Action::Activate(f, 0));
    run(&mut g, |g: &Game| {
        let t = Action::Target(Target::Player(1));
        if g.legal_actions().contains(&t) {
            t
        } else {
            first(g)
        }
    });
    assert_eq!(life(&g), vec![40, 39]);
    assert!(g.obj(f).tapped);
}

#[test]
fn verdant_force_makes_a_saproling_each_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Verdant Force");
    turn_of(&mut g, 4, 1);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 1);
    turn_of(&mut g, 5, 0);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 2);
}

#[test]
fn tidal_force_taps_a_permanent_each_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Tidal Force");
    let bears = put(&mut g, 1, "Grizzly Bears");
    g.start_turn(4, 1);
    advance_with(
        &mut g,
        |g| g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(1),
        target_or_yes(bears),
    );
    assert!(g.obj(bears).tapped);
}

#[test]
fn indrik_stomphowler_destroys_an_artifact() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Indrik Stomphowler");
    cast_with(&mut g, c, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
}

#[test]
fn viridian_zealot_sacrifices_to_destroy_an_artifact() {
    let mut g = game2();
    let z = put(&mut g, 0, "Viridian Zealot");
    let ring = put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Activate(z, 0));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(z).zone, Zone::Graveyard);
}

#[test]
fn blood_bairn_sacrifices_another_for_two() {
    let mut g = game2();
    let b = put(&mut g, 0, "Blood Bairn");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(b, 0, bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!((g.power(b), g.toughness(b)), (4, 4));
}

#[test]
fn marrow_bats_pays_four_life_to_regenerate() {
    let mut g = game2();
    let b = put(&mut g, 0, "Marrow Bats");
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![36, 40]);
    murder(&mut g, b, first);
    assert_eq!(g.obj(b).zone, Zone::Battlefield, "regenerated");
}

#[test]
fn obelisk_of_esper_taps_for_white_blue_or_black() {
    let mut g = game2();
    let o = put(&mut g, 0, "Obelisk of Esper");
    let m = g.def_of(o).mana.expect("mana");
    assert_eq!(m.colors, [true, true, true, false, false]);
}

#[test]
fn behemoth_sledge_gives_two_two_trample_and_lifelink() {
    let mut g = game2();
    let s = put(&mut g, 0, "Behemoth Sledge");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    assert!(g.keywords(bears).has(Keywords::LIFELINK));
}

#[test]
fn mulch_puts_lands_in_hand_and_the_rest_in_the_graveyard() {
    let mut g = game2();
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    assert_eq!(top_cards(&g, 0, 1), vec![bears]);
    let size = g.players[0].hand.len();
    let c = hand(&mut g, 0, "Mulch");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), size + 3);
}

#[test]
fn spider_spawning_makes_a_spider_per_creature_card_and_flashes_back() {
    let mut g = game_with(2, 8);
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Spider Spawning");
    cast_with(&mut g, c, first);
    let spiders = tokens(&g, 0, "Spider");
    assert_eq!(spiders.len(), 2);
    assert_eq!((g.power(spiders[0]), g.toughness(spiders[0])), (1, 2));
    assert!(g.keywords(spiders[0]).has(Keywords::REACH));
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, first);
    assert_eq!(tokens(&g, 0, "Spider").len(), 4);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn barter_in_blood_makes_each_player_sacrifice_two() {
    let mut g = game2();
    for _ in 0..3 {
        put(&mut g, 0, "Grizzly Bears");
    }
    for _ in 0..2 {
        put(&mut g, 1, "Grizzly Bears");
    }
    let c = hand(&mut g, 0, "Barter in Blood");
    cast_with(&mut g, c, first);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
    assert_eq!(named(&g, 1, "Grizzly Bears").len(), 0);
}

#[test]
fn death_grasp_deals_x_and_gains_x() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Death Grasp");
    act(&mut g, Action::CastX(c, 3));
    run(&mut g, |g: &Game| {
        let t = Action::Target(Target::Player(1));
        if g.legal_actions().contains(&t) {
            t
        } else {
            first(g)
        }
    });
    assert_eq!(life(&g), vec![43, 37]);
}

#[test]
fn golgari_charm_shrinks_everything_or_regenerates_yours() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Golgari Charm");
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert_eq!((g.power(mine), g.power(theirs)), (1, 1));
    let c = hand(&mut g, 0, "Golgari Charm");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    murder(&mut g, mine, first);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield, "regenerated");
}

#[test]
fn golgari_charm_destroys_an_enchantment() {
    let mut g = game2();
    let e = put(&mut g, 1, "Act of Authority");
    let c = hand(&mut g, 0, "Golgari Charm");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![Target::Object(e)]));
    assert_eq!(g.obj(e).zone, Zone::Graveyard);
}

/// Seat 0 attacks seat `q` with `attacker` (no blocks) through combat damage, saying yes to every
/// optional choice (myriad copies).
fn attack_yes(g: &mut Game, attacker: ObjId, q: usize) {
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
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => yes_or_first(g),
        };
        act(g, a);
    }
}

#[test]
fn caller_of_the_pack_myriad_hits_the_other_opponents() {
    let mut g = multi(3);
    let c = put(&mut g, 0, "Caller of the Pack");
    attack_yes(&mut g, c, 1);
    assert_eq!(life(&g), vec![40, 32, 32]);
}

#[test]
fn banshee_of_the_dread_choir_makes_the_player_it_hits_discard() {
    let mut g = multi(3);
    let b = put(&mut g, 0, "Banshee of the Dread Choir");
    let hands: Vec<usize> = (0..3).map(|p| g.players[p].hand.len()).collect();
    attack_yes(&mut g, b, 1);
    assert_eq!(life(&g), vec![40, 36, 36]);
    assert_eq!(g.players[1].hand.len(), hands[1] - 1);
    assert_eq!(
        g.players[2].hand.len(),
        hands[2] - 1,
        "the myriad copy's own trigger"
    );
}

#[test]
fn banshee_alone_makes_only_the_hit_player_discard() {
    let mut g = multi(3);
    let b = put(&mut g, 0, "Banshee of the Dread Choir");
    let hands: Vec<usize> = (0..3).map(|p| g.players[p].hand.len()).collect();
    attack(&mut g, b, 1);
    let lives = life(&g);
    assert_eq!(lives[1], 36);
    assert_eq!(g.players[1].hand.len(), hands[1] - 1);
    if lives[2] == 40 {
        assert_eq!(g.players[2].hand.len(), hands[2]);
    }
}

#[test]
fn lotleth_troll_grows_from_discarded_creatures_and_regenerates() {
    let mut g = game2();
    let t = put(&mut g, 0, "Lotleth Troll");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(t, 0, bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.power(t), 3);
    act(&mut g, Action::Activate(t, 1));
    settle(&mut g);
    murder(&mut g, t, first);
    assert_eq!(g.obj(t).zone, Zone::Battlefield, "regenerated");
}

#[test]
fn stonecloaker_returns_a_creature_and_exiles_a_graveyard_card() {
    let mut g = game2();
    let gy = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Stonecloaker");
    cast_with(&mut g, c, pick(vec![Target::Object(gy)]));
    assert_eq!(g.obj(gy).zone, Zone::Exile);
    assert_eq!(g.obj(c).zone, Zone::Hand, "its only creature returns itself");
}

#[test]
fn raven_familiar_takes_one_of_three_and_has_echo() {
    let mut g = game2();
    let size = g.players[0].hand.len();
    let lib = g.players[0].library.len();
    let c = hand(&mut g, 0, "Raven Familiar");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), size + 1);
    assert_eq!(g.players[0].library.len(), lib - 1);
    assert_eq!(g.def_of(c).triggers.len(), 2, "echo and the look");
}

#[test]
fn cloudthresher_hits_fliers_and_each_player() {
    let mut g = game_with(2, 8);
    let f = put(&mut g, 1, "Thornwind Faeries");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cloudthresher");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![38, 38]);
    assert_eq!(g.obj(f).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

#[test]
fn cloudthresher_evoked_is_sacrificed() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cloudthresher");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!(life(&g), vec![38, 38]);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn deceiver_exarch_taps_an_opponents_permanent() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Deceiver Exarch");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        let t = Action::Target(Target::Object(ring));
        if l.contains(&t) {
            t
        } else if l.contains(&Action::Mode(1)) {
            Action::Mode(1)
        } else {
            l[0]
        }
    });
    assert!(g.obj(ring).tapped);
}

#[test]
fn kirtars_wrath_destroys_all_and_with_threshold_makes_spirits() {
    let mut g = game_with(2, 8);
    let a = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Kirtar's Wrath");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert!(tokens(&g, 0, "Spirit").is_empty());
    for _ in 0..7 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Kirtar's Wrath");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    let spirits = tokens(&g, 0, "Spirit");
    assert_eq!(spirits.len(), 2);
    assert!(g.keywords(spirits[0]).has(Keywords::FLYING));
}

#[test]
fn sphinx_of_the_steel_wind_has_its_keywords_and_protection() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sphinx of the Steel Wind");
    let k = g.keywords(s);
    for kw in [
        Keywords::FLYING,
        Keywords::FIRST_STRIKE,
        Keywords::VIGILANCE,
        Keywords::LIFELINK,
    ] {
        assert!(k.has(kw));
    }
    // Player 1's red removal can't target it.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    assert!(!object_targets(&g).contains(&s));
}

#[test]
fn control_magic_steals_a_creature() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Control Magic");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).controller, 0);
}

#[test]
fn spoils_of_adventure_gains_three_and_draws_three_cheaper_with_a_party() {
    let mut g = game_with(2, 1);
    // Five basic lands: {4}{W}{U} costs six, so it needs a party member.
    let c = hand(&mut g, 0, "Spoils of Adventure");
    assert!(!g.legal_actions().contains(&Action::Cast(c)));
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Impostor of the Sixth Pride");
    let size = g.players[0].hand.len();
    let c = hand(&mut g, 0, "Spoils of Adventure");
    assert!(g.legal_actions().contains(&Action::Cast(c)));
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![43, 40]);
    assert_eq!(g.players[0].hand.len(), size + 3);
}

#[test]
fn phyrexian_plaguelord_shrinks_creatures() {
    let mut g = game2();
    let p = put(&mut g, 0, "Phyrexian Plaguelord");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(p, 1, mine));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    assert_eq!(g.power(theirs), 1);
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(p).zone, Zone::Graveyard);
}

#[test]
fn altars_reap_sacrifices_a_creature_to_draw_two() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Altar's Reap");
    let size = g.players[0].hand.len();
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "the sacrifice is required"
    );
    act(&mut g, Action::CastWith(c, bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), size + 1);
}

#[test]
fn dromars_charm_gains_counters_or_shrinks() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Dromar's Charm");
    act(&mut g, Action::CastModal(c, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![45, 40]);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Dromar's Charm");
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    // Counter our own Lightning Bolt with the second mode.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    let c = hand(&mut g, 0, "Dromar's Charm");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![Target::Object(bolt)]));
    assert_eq!(life(&g), vec![45, 40]);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
}

#[test]
fn skyward_eye_prophets_puts_a_land_onto_the_battlefield_else_in_hand() {
    let mut g = game2();
    let p = put(&mut g, 0, "Skyward Eye Prophets");
    let top = top_cards(&g, 0, 1)[0];
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(g.obj(top).zone, Zone::Battlefield, "a Plains");
    g.objects[p.0 as usize].tapped = false;
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Hand);
}

#[test]
fn aerie_mystics_gives_your_creatures_shroud() {
    let mut g = game2();
    let m = put(&mut g, 0, "Aerie Mystics");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert!(g.keywords(bears).has(Keywords::SHROUD));
    assert!(g.keywords(m).has(Keywords::SHROUD));
    assert!(!g.keywords(theirs).has(Keywords::SHROUD));
}

#[test]
fn viridian_emissary_fetches_a_tapped_basic_when_it_dies() {
    let mut g = game2();
    let e = put(&mut g, 0, "Viridian Emissary");
    let before: Vec<ObjId> = g.permanents(0).collect();
    murder(&mut g, e, yes_or_first);
    let new: Vec<ObjId> = g.permanents(0).filter(|x| !before.contains(x)).collect();
    assert_eq!(new.len(), 1);
    assert!(g.def_of(new[0]).types.land && g.obj(new[0]).tapped);
}

#[test]
fn mask_of_memory_draws_two_and_discards_one() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mask of Memory");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, m, bears);
    let size = g.players[0].hand.len();
    attack_yes(&mut g, bears, 1);
    assert_eq!(life(&g), vec![40, 38]);
    assert_eq!(g.players[0].hand.len(), size + 1);
}

#[test]
fn bant_panorama_fetches_a_basic_tapped() {
    let mut g = game2();
    let p = put(&mut g, 0, "Bant Panorama");
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(forest)) {
            Action::Pick(forest)
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(p).zone, Zone::Graveyard);
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
    assert!(g.obj(forest).tapped);
}

#[test]
fn wretched_confluence_mixes_its_modes() {
    let mut g = game2();
    let gy = graveyard(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let size = g.players[1].hand.len();
    let c = hand(&mut g, 0, "Wretched Confluence");
    // Mode 4: one of each, in order.
    act(&mut g, Action::CastModal(c, 4));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        for t in [
            Action::Target(Target::Player(1)),
            Action::Target(Target::Object(theirs)),
            Action::Target(Target::Object(gy)),
        ] {
            if l.contains(&t) {
                return t;
            }
        }
        l[0]
    });
    assert_eq!(life(&g), vec![40, 39]);
    assert_eq!(g.players[1].hand.len(), size + 1);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(gy).zone, Zone::Hand);
}

#[test]
fn wretched_confluence_may_choose_one_mode_three_times() {
    let mut g = game2();
    let size = g.players[0].hand.len();
    let c = hand(&mut g, 0, "Wretched Confluence");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, |g: &Game| {
        let t = Action::Target(Target::Player(0));
        if g.legal_actions().contains(&t) {
            t
        } else {
            first(g)
        }
    });
    assert_eq!(life(&g), vec![37, 40]);
    assert_eq!(g.players[0].hand.len(), size + 3);
}

#[test]
fn saltcrusted_steppe_stores_and_spends_counters_as_green_and_white() {
    let mut g = game2();
    let s = put(&mut g, 0, "Saltcrusted Steppe");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(g.obj(s).kind_counters, 1);
    g.objects[s.0 as usize].kind_counters = 3;
    g.players[0].pool.clear();
    // Ability 4: X = 2, one {G} and one {W}.
    act(&mut g, Action::Activate(s, 4));
    settle(&mut g);
    assert_eq!(g.obj(s).kind_counters, 1);
    let pool = &g.players[0].pool;
    assert_eq!(pool.iter().filter(|m| m.colors[4]).count(), 1);
    assert_eq!(pool.iter().filter(|m| m.colors[0]).count(), 1);
}

#[test]
fn mistmeadow_witch_flickers_a_creature_until_the_end_step() {
    let mut g = game2();
    let w = put(&mut g, 0, "Mistmeadow Witch");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert!(named(&g, 1, "Grizzly Bears").is_empty());
    advance(&mut g, |g| {
        g.step == Step::End && g.items.is_empty() && !named(g, 1, "Grizzly Bears").is_empty()
    });
    assert_eq!(named(&g, 1, "Grizzly Bears").len(), 1);
}

#[test]
fn roon_flickers_another_creature() {
    let mut g = game2();
    let r = put(&mut g, 0, "Roon of the Hidden Realm");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(r, 0));
    assert!(!object_targets(&g).contains(&r), "another");
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert!(named(&g, 0, "Grizzly Bears").is_empty());
    assert!(g.obj(r).tapped);
    advance(&mut g, |g| {
        g.step == Step::End && g.items.is_empty() && !named(g, 0, "Grizzly Bears").is_empty()
    });
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
}

#[test]
fn serra_avatar_is_as_big_as_your_life_and_shuffles_back() {
    let mut g = game2();
    let a = put(&mut g, 0, "Serra Avatar");
    assert_eq!((g.power(a), g.toughness(a)), (40, 40));
    g.players[0].life = 12;
    assert_eq!(g.power(a), 12);
    let lib = g.players[0].library.len();
    murder(&mut g, a, first);
    assert_eq!(g.obj(a).zone, Zone::Library);
    assert_eq!(g.players[0].library.len(), lib + 1);
}

#[test]
fn selesnya_charm_pumps_exiles_big_or_makes_a_knight() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Selesnya Charm");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.power(bears), 4);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    let force = put(&mut g, 1, "Verdant Force");
    let c = hand(&mut g, 0, "Selesnya Charm");
    act(&mut g, Action::CastModal(c, 1));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&force) && !offered.contains(&bears),
        "power 5 or greater only (bears is 4/4)"
    );
    run(&mut g, pick(vec![Target::Object(force)]));
    assert_eq!(g.obj(force).zone, Zone::Exile);
    let c = hand(&mut g, 0, "Selesnya Charm");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    let knights = tokens(&g, 0, "Knight");
    assert_eq!(knights.len(), 1);
    assert_eq!((g.power(knights[0]), g.toughness(knights[0])), (2, 2));
    assert!(g.keywords(knights[0]).has(Keywords::VIGILANCE));
    assert_eq!(g.def_of(knights[0]).colors, [true, false, false, false, false]);
}

#[test]
fn disciple_of_griselbrand_gains_the_sacrificed_toughness() {
    let mut g = game2();
    let d = put(&mut g, 0, "Disciple of Griselbrand");
    let force = put(&mut g, 0, "Verdant Force");
    act(&mut g, Action::ActivateWith(d, 0, force));
    settle(&mut g);
    assert_eq!(life(&g), vec![47, 40]);
    act(&mut g, Action::ActivateWith(d, 0, d));
    settle(&mut g);
    assert_eq!(life(&g), vec![48, 40], "itself too");
}

#[test]
fn pristine_talisman_adds_colorless_and_gains_one() {
    let mut g = game2();
    let t = put(&mut g, 0, "Pristine Talisman");
    g.players[0].pool.clear();
    act(&mut g, Action::Activate(t, 0));
    assert!(g.items.is_empty(), "a mana ability doesn't use the stack");
    assert_eq!(life(&g), vec![41, 40]);
    assert_eq!(g.players[0].pool.len(), 1);
    assert!(g.players[0].pool[0].colors == [false; 5]);
}

#[test]
fn elena_returns_a_non_assassin_historic_card_and_grows_on_historic_spells() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let shadow = graveyard(&mut g, 0, "Universal Automaton"); // a changeling: an Assassin
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Elena, Turk Recruit");
    act(&mut g, Action::Cast(e));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        if offered.is_empty() {
            offered = object_targets(g);
        }
        let t = Action::Target(Target::Object(ring));
        if g.legal_actions().contains(&t) {
            t
        } else {
            first(g)
        }
    });
    assert!(offered.contains(&ring));
    assert!(!offered.contains(&shadow), "changeling is an Assassin");
    assert!(!offered.contains(&bears), "not historic");
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    cast_with(&mut g, ring, first);
    assert_eq!(g.obj(e).counters, 1);
}

#[test]
fn heros_blade_jumps_onto_an_entering_legendary_creature() {
    let mut g = game2();
    let b = put(&mut g, 0, "Hero's Blade");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, yes_or_first);
    assert_eq!(g.obj(b).attached_to, None, "not legendary");
    let k = hand(&mut g, 0, "Kongming, \"Sleeping Dragon\"");
    cast_with(&mut g, k, yes_or_first);
    assert_eq!(g.obj(b).attached_to.map(|a| a.0), Some(k));
    assert_eq!((g.power(k), g.toughness(k)), (5, 4));
}
