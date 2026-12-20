//! NL Commander precons, lane QB. Scripts in src/scripts/pre_qb.rs. Helpers copied from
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

// Parked (need bolt-core pieces; see the lane report). Kept parked from earlier lanes: Lethal
// Scheme, Sublime Epiphany, Syphon Mind, Midnight Clock, Curse of Vitality, Fell the Mighty,
// Magmaquake. Lane QB parks: Murderous Rider, Brazen Borrower, Picklock Prankster (the CMD rows
// lack the adventure half), Glen Elendra Liege (no other-creatures-of-a-color scope), Bloodsworn
// Steward and Dancer's Chakrams (no commander-creatures scope), Astrologian's Planisphere (third
// draw trigger), Blue Mage's Cane, Reaper's Scythe (soul counters per player who lost life),
// Ardbert (counters on each legendary creature), Estinien (second-main draw per player hit),
// Krile (return by matching mana value), Emet-Selch, Urianger, Torrential Gearhulk (no instant-only
// graveyard target), Observed Stasis, Eye of Nidhogg, Hildibrand (cast from graveyard as an
// adventure), Summon: Good King Mog XII, Alela, Blightwing Bandit, Nymris (no first-spell-on-an-
// opponent's-turn trigger), Fact or Fiction (opponent splits piles), Faerie Bladecrafter (gain X
// = its power), Halo Forager, Keep Watch (draw per attacking creature), Malleable Impostor,
// Misleading Signpost, Nettling Nuisance, Nightmare Unmaking, Oona, Quickling (return another or
// sacrifice), Shadow Puppeteers, Tegwyll's Scouring (flash by tapping three fliers), Theoretical
// Duplication, Thrilling Encore, Anowon (non-Vampire sacrifice), Bloodhusk Ritualist (discard per
// kick), Consuming Vapors (gain the sacrificed creature's toughness), Dark Impostor, Drana (-0/-X),
// Kheru Mind-Eater, Licia (cost per life gained), Mathas (bounty counters), Skeletal Scrying (exile
// X as a cost), Vein Drinker, Akoum Hellkite (Mountain-only 2 damage), Clan Defiance, Demanding
// Dragon (damage unless sacrifice), Dragonkin Berserker (boast), Dream Pillager, Flameblast Dragon
// (pay {X}{R} on attack), Foe-Razer Regent (whenever a creature you control fights), Harbinger of
// the Hunt (each other creature with flying), Hoard-Smelter Dragon, Hunter's Prowess, Loaming
// Shaman, Mordant Dragon, Provoke the Trolls, Sarkhan, the Dragonspeaker, Thundermaw Hellkite.
// Round 4 (afc Dungeons of Death, c16 Entropic Uprising, eoc Counter Intelligence, c16 Open
// Hostility, c21 Silverquill Statement, dsc Jump Scare!) parks: the dice cards (Arcane Endeavor,
// Grave Endeavor, Clay Golem, Component Pouch, Revivify), coin flips (Boompile), piles (Whims of
// the Fates), votes (Magister of Worth), Rooms, manifest and morph (Experimental Lab, Curator
// Beastie, Growing Dread, Kheru Spellsnatcher, Primordial Mist, Temur War Shaman, They Came from the
// Pipes, Whisperwood Elemental, Scroll of Fate, Trail of Mystery, Glitch Interpreter, Den Protector,
// Deathmist Raptor, Thelonite Hermit), Beanstalk Giant and Order // Chaos (the CMD rows lack the
// other half), undaunted (Curtains' Call, Divergent Transformations), sunburst (Etched Oracle,
// Pentad Prism, Lux Artillery, Solar Array), Hostage Taker, Extract Brain, Author of Shadows,
// Cunning Rhetoric, Spelltwine, Vanish into Memory, Rod of Absorption, Immovable Rod, Nihiloor,
// Phantom Steed, Minimus Containment, Necrotic Sliver (granted to all Slivers), Wand of Orcus,
// Frenzied Fugue, Gamekeeper, Goblin Spymaster, Grave Upheaval (permanent haste on reanimate),
// Guiltfeeder, Nath, Parting Thoughts (draw per counters), Volcanic Vision, Blood Tyrant, Aeon
// Chronicler, Devastation Tide (miracle), Cloud Key, Empowered Autogenerator, Insight Engine (draw
// per charge counter), Mindless Automaton (remove +1/+1 counters only), Moxite Refinery,
// Resourceful Defense, Patrolling Peacemaker (crime), Long-Range Sensor, Depthshaker Titan,
// Threefold Thunderhulk, Wake the Past, Brutal Hordechief, Charging Cinderhorn, Conqueror's
// Flail, Everlasting Torment, Grab the Reins (entwine), Korozda Guildmage, Lavalanche, Mentor of
// the Meek (power-at-most enter trigger), Primeval Protector (per opponent creature discount),
// Stalking Vengeance, Stonehoof Chieftain, Sunforger, Wight of Precinct Six, Wild Beastmaster,
// Wilderness Elemental, Bold Plagiarist, Boreas Charger, Combat Calligrapher, Deathbringer Liege
// (other-color scope), Elite Scaleguard (bolster), Fain, Felisa, Gideon, Champion of Justice,
// Guardian Archon, Incarnation Technique (demonstrate), Infernal Offering, Keen Duelist, Nils,
// Oreskos Explorer, Scholarship Sponsor, Spectral Searchlight, Study Hall, Teysa, Together
// Forever, Victory Chimes, Arixmethes, Disorienting Choice, Giggling Skitterspike, Kefnet,
// Kianne, Multani, Shigeki, Shriekwood Devourer, Skaab Ruinator, Trygon Predator ("that player"
// in multiplayer), Zimone's Hypothesis.
#[test]
fn every_lane_pre_qb_card_is_supported() {
    for &name in bolt_cards::scripts::PRE_QB_SCRIPTED {
        supported(name);
    }
}

#[test]
fn taplands_enter_tapped_and_tap_for_two_colors() {
    for land in [
        "Cinder Barrens",
        "Urborg Volcano",
        "Forsaken Sanctuary",
        "Stone Quarry",
        "Shivan Oasis",
        "Timber Gorge",
    ] {
        let mut g = game2();
        let l = hand(&mut g, 0, land);
        act(&mut g, Action::PlayLand(l));
        settle(&mut g);
        assert!(g.obj(l).tapped, "{land}");
        let m = g.def_of(l).mana.expect(land);
        assert_eq!(m.colors.iter().filter(|&&c| c).count(), 2, "{land}");
    }
}

#[test]
fn kabira_crossroads_enters_tapped_and_gains_two() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Kabira Crossroads");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert_eq!(life(&g), vec![42, 40]);
}

#[test]
fn ambitions_cost_draws_three_and_loses_three() {
    let mut g = game2();
    let size = g.players[0].hand.len();
    let c = hand(&mut g, 0, "Ambition's Cost");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), size + 3);
    assert_eq!(life(&g), vec![37, 40]);
}

#[test]
fn furnace_whelp_firebreathes() {
    let mut g = game2();
    let w = put(&mut g, 0, "Furnace Whelp");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(g.power(w), 3);
    assert!(g.keywords(w).has(Keywords::FLYING));
}

#[test]
fn lingering_souls_makes_two_spirits_and_flashes_back() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Lingering Souls");
    cast_with(&mut g, s, first);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 2);
    assert!(tokens(&g, 0, "Spirit")
        .iter()
        .all(|&x| g.keywords(x).has(Keywords::FLYING)));
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    act(&mut g, Action::CastFlashback(s));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Spirit").len(), 4);
    assert_eq!(g.obj(s).zone, Zone::Exile);
}

#[test]
fn sweltering_suns_deals_three_to_each_creature_or_cycles() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Sweltering Suns");
    cast_with(&mut g, s, first);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    let s2 = hand(&mut g, 0, "Sweltering Suns");
    let size = g.players[0].hand.len();
    act(&mut g, Action::Activate(s2, 0));
    settle(&mut g);
    assert_eq!(g.obj(s2).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), size);
}

#[test]
fn return_to_nature_exiles_a_graveyard_card() {
    let mut g = game2();
    let dead = graveyard(&mut g, 1, "Grizzly Bears");
    let r = hand(&mut g, 0, "Return to Nature");
    act(&mut g, Action::CastModal(r, 2));
    run(&mut g, pick(vec![Target::Object(dead)]));
    assert_eq!(g.obj(dead).zone, Zone::Exile);
}

#[test]
fn malakir_bloodwitch_drains_each_opponent_per_vampire() {
    let mut g = multi(3);
    put(&mut g, 0, "Dusk Legion Zealot");
    let w = hand(&mut g, 0, "Malakir Bloodwitch");
    cast_with(&mut g, w, first);
    assert_eq!(life(&g), vec![44, 38, 38], "two Vampires, two opponents");
    assert!(g.keywords(w).has(Keywords::FLYING));
}

#[test]
fn skeletal_vampire_makes_bats_and_sacrifices_them() {
    let mut g = game_with(2, 8);
    let v = hand(&mut g, 0, "Skeletal Vampire");
    cast_with(&mut g, v, first);
    let bats = tokens(&g, 0, "Bat");
    assert_eq!(bats.len(), 2);
    act(&mut g, Action::ActivateWith(v, 0, bats[0]));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Bat").len(), 3);
    let bat = tokens(&g, 0, "Bat")[0];
    act(&mut g, Action::ActivateWith(v, 1, bat));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Bat").len(), 2);
    murder(&mut g, v, first);
    assert_eq!(g.obj(v).zone, Zone::Battlefield, "regenerated");
}

#[test]
fn rakish_heir_grows_a_vampire_that_connects() {
    let mut g = game2();
    put(&mut g, 0, "Rakish Heir");
    let z = put(&mut g, 0, "Dusk Legion Zealot");
    attack(&mut g, z, 1);
    assert_eq!(g.power(z), 2);
    assert_eq!(life(&g)[1], 39);
}

#[test]
fn runehorn_hellkite_wheels_from_the_graveyard() {
    let mut g = game2();
    for _ in 0..10 {
        g.add_card(0, cid("Plains"), Zone::Library);
        g.add_card(1, cid("Plains"), Zone::Library);
    }
    let r = graveyard(&mut g, 0, "Runehorn Hellkite");
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!(g.obj(r).zone, Zone::Exile);
    assert_eq!(g.players[0].hand.len(), 7);
    assert_eq!(g.players[1].hand.len(), 7);
}

#[test]
fn unleash_fury_doubles_power() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let u = hand(&mut g, 0, "Unleash Fury");
    cast_with(&mut g, u, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 4);
    assert_eq!(g.toughness(b), 2);
}

#[test]
fn sages_nouliths_makes_a_cleric_hero_and_untaps_an_attacker() {
    let mut g = game2();
    let n = hand(&mut g, 0, "Sage's Nouliths");
    cast_with(&mut g, n, first);
    let hero = tokens(&g, 0, "Hero");
    assert_eq!(hero.len(), 1);
    assert_eq!(g.obj(n).attached_to.map(|a| a.0), Some(hero[0]));
    assert_eq!(g.power(hero[0]), 2);
    assert!(g.has_subtype(hero[0], "Cleric"));
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attach(&mut g, n, a);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::Attack(b));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![Target::Object(b)]));
    assert!(g.obj(a).tapped);
    assert!(!g.obj(b).tapped, "untapped by the Nouliths");
}

#[test]
fn thancred_waters_guards_another_legend_and_toughens_on_noncreature_spells() {
    let mut g = game2();
    let legend = put(&mut g, 0, "Morska, Undersea Sleuth");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Thancred Waters");
    act(&mut g, Action::Cast(t));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        let o = object_targets(g);
        if !o.is_empty() {
            offered = o;
        }
        pick(vec![Target::Object(legend)])(g)
    });
    assert!(offered.contains(&legend));
    assert!(!offered.contains(&bear), "not legendary");
    assert!(!offered.contains(&t), "another");
    assert!(g.keywords(legend).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(t).has(Keywords::INDESTRUCTIBLE));
    let a = hand(&mut g, 0, "Ambition's Cost");
    cast_with(&mut g, a, first);
    assert!(g.keywords(t).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn wall_of_blossoms_draws_on_entry() {
    let mut g = game2();
    let size = g.players[0].hand.len();
    let w = hand(&mut g, 0, "Wall of Blossoms");
    cast_with(&mut g, w, first);
    assert_eq!(g.players[0].hand.len(), size + 1);
}

#[test]
fn bridges_enter_tapped_indestructible_two_colors() {
    for land in ["Rustvale Bridge", "Silverbluff Bridge"] {
        let mut g = game2();
        let l = hand(&mut g, 0, land);
        act(&mut g, Action::PlayLand(l));
        settle(&mut g);
        assert!(g.obj(l).tapped, "{land}");
        assert!(g.keywords(l).has(Keywords::INDESTRUCTIBLE), "{land}");
        let m = g.def_of(l).mana.expect(land);
        assert_eq!(m.colors.iter().filter(|&&c| c).count(), 2, "{land}");
    }
}

#[test]
fn doomed_necromancer_sacrifices_to_reanimate() {
    let mut g = game2();
    let n = put(&mut g, 0, "Doomed Necromancer");
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(n, 0));
    run(&mut g, pick(vec![Target::Object(dead)]));
    assert_eq!(g.obj(n).zone, Zone::Graveyard);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
}

#[test]
fn dauntless_escort_makes_your_team_indestructible() {
    let mut g = game2();
    let e = put(&mut g, 0, "Dauntless Escort");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert_eq!(g.obj(e).zone, Zone::Graveyard);
    assert!(g.keywords(b).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn bloodbraid_elf_cascades() {
    let mut g = game2();
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let e = hand(&mut g, 0, "Bloodbraid Elf");
    act(&mut g, Action::Cast(e));
    while !matches!(g.pending, Pending::FreeCast(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "cast free");
    assert_eq!(named(&g, 0, "Bloodbraid Elf").len(), 1);
}

#[test]
fn cackling_counterpart_copies_your_creature_and_flashes_back() {
    let mut g = game_with(2, 8);
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cackling Counterpart");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
    assert!(g.def_of(c).flashback.is_some());
    assert!(g.legal_actions().contains(&Action::CastFlashback(c)));
}

#[test]
fn enthusiastic_mechanaut_discounts_artifacts() {
    let mut g = game2();
    let m = put(&mut g, 0, "Enthusiastic Mechanaut");
    assert_eq!(g.def_of(m).lp_gu.artifact_spell_discount, 1);
    assert!(g.keywords(m).has(Keywords::FLYING));
}

#[test]
fn worm_harvest_makes_a_worm_per_land_card_in_your_graveyard() {
    let mut g = game2();
    graveyard(&mut g, 0, "Forest");
    graveyard(&mut g, 0, "Swamp");
    let w = hand(&mut g, 0, "Worm Harvest");
    cast_with(&mut g, w, first);
    assert_eq!(tokens(&g, 0, "Worm").len(), 2);
    assert!(g.def_of(w).mana_ext.retrace);
}

#[test]
fn debtors_knell_steals_a_creature_card_each_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Debtors' Knell");
    graveyard(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 5, 0);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
}

#[test]
fn ronom_unicorn_sacrifices_to_destroy_an_enchantment() {
    let mut g = game2();
    let u = put(&mut g, 0, "Ronom Unicorn");
    let e = put(&mut g, 1, "Search the Premises");
    act(&mut g, Action::Activate(u, 0));
    run(&mut g, pick(vec![Target::Object(e)]));
    assert_eq!(g.obj(u).zone, Zone::Graveyard);
    assert_eq!(g.obj(e).zone, Zone::Graveyard);
}

#[test]
fn obsessive_stitcher_loots_and_sacrifices_to_reanimate() {
    let mut g = game2();
    let s = put(&mut g, 0, "Obsessive Stitcher");
    let size = g.players[0].hand.len();
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), size);
    let mut g = game2();
    let s = put(&mut g, 0, "Obsessive Stitcher");
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(s, 1));
    run(&mut g, pick(vec![Target::Object(dead)]));
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
}

#[test]
fn ravos_pumps_others_and_regrows_a_creature_each_upkeep() {
    let mut g = game2();
    let r = put(&mut g, 0, "Ravos, Soultender");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(b), 3);
    assert_eq!(g.power(r), 2);
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(dead).zone, Zone::Hand);
}

#[test]
fn spellheart_chimera_counts_instants_and_sorceries() {
    let mut g = game2();
    let c = put(&mut g, 0, "Spellheart Chimera");
    assert_eq!(g.power(c), 0);
    graveyard(&mut g, 0, "Murder");
    graveyard(&mut g, 0, "Ambition's Cost");
    graveyard(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.power(c), 2);
    assert_eq!(g.toughness(c), 3);
}

#[test]
fn esper_panorama_fetches_a_basic_plains_island_or_swamp_tapped() {
    let mut g = game2();
    let p = put(&mut g, 0, "Esper Panorama");
    let before = g.permanents(0).count();
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(g.obj(p).zone, Zone::Graveyard);
    assert_eq!(g.permanents(0).count(), before);
    assert_eq!(
        g.permanents(0).filter(|&x| g.obj(x).tapped).count(),
        2,
        "one paid and the basic, tapped"
    );
}

#[test]
fn eternal_dragon_returns_only_during_your_upkeep_and_plainscycles() {
    let mut g = game2();
    let d = graveyard(&mut g, 0, "Eternal Dragon");
    assert!(!g.legal_actions().contains(&Action::Activate(d, 0)), "main phase");
    g.start_turn(5, 0);
    advance(&mut g, |g| {
        g.step == Step::Upkeep && matches!(g.pending, Pending::Priority(0))
    });
    act(&mut g, Action::Activate(d, 0));
    settle(&mut g);
    assert_eq!(g.obj(d).zone, Zone::Hand);
}

#[test]
fn greater_tanuki_channels_for_a_tapped_basic() {
    let mut g = game2();
    let lands = g.permanents(0).count();
    let t = hand(&mut g, 0, "Greater Tanuki");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
    assert_eq!(g.permanents(0).count(), lands + 1);
    let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    assert_eq!(tapped, 4, "three paid and the basic, tapped");
}

#[test]
fn glint_eye_nephilim_draws_per_damage_and_pumps_by_discarding() {
    let mut g = game2();
    let n = put(&mut g, 0, "Glint-Eye Nephilim");
    let junk = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(n, 0, junk));
    settle(&mut g);
    assert_eq!(g.obj(junk).zone, Zone::Graveyard);
    assert_eq!(g.power(n), 3);
    let size = g.players[0].hand.len();
    attack(&mut g, n, 1);
    assert_eq!(g.players[0].hand.len(), size + 3);
}

#[test]
fn evacuation_returns_all_creatures() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let e = hand(&mut g, 0, "Evacuation");
    cast_with(&mut g, e, first);
    assert_eq!(g.obj(a).zone, Zone::Hand);
    assert_eq!(g.obj(b).zone, Zone::Hand);
}

#[test]
fn lux_cannon_charges_then_destroys_a_permanent() {
    let mut g = game2();
    let c = put(&mut g, 0, "Lux Cannon");
    let e = put(&mut g, 1, "Search the Premises");
    for _ in 0..3 {
        g.objects[c.0 as usize].tapped = false;
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
    }
    assert_eq!(g.obj(c).kind_counters, 3);
    g.objects[c.0 as usize].tapped = false;
    act(&mut g, Action::Activate(c, 1));
    run(&mut g, pick(vec![Target::Object(e)]));
    assert_eq!(g.obj(e).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).kind_counters, 0);
}

#[test]
fn selesnya_guildmage_makes_saprolings_and_pumps() {
    let mut g = game_with(2, 8);
    let m = put(&mut g, 0, "Selesnya Guildmage");
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 1);
    act(&mut g, Action::Activate(m, 1));
    settle(&mut g);
    assert_eq!(g.power(m), 3);
}

#[test]
fn necrogenesis_exiles_a_creature_card_for_a_saproling() {
    let mut g = game2();
    let n = put(&mut g, 0, "Necrogenesis");
    let dead = graveyard(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(n, 0));
    run(&mut g, pick(vec![Target::Object(dead)]));
    assert_eq!(g.obj(dead).zone, Zone::Exile);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 1);
}

#[test]
fn murder_of_crows_loots_when_another_creature_dies() {
    let mut g = game2();
    put(&mut g, 0, "Murder of Crows");
    let b = put(&mut g, 1, "Grizzly Bears");
    let size = g.players[0].hand.len();
    murder(&mut g, b, yes_or_first);
    assert_eq!(g.players[0].hand.len(), size, "drew one, discarded one");
    assert!(g.players[0].graveyard.len() >= 2, "Murder and the discard");
}

#[test]
fn ankle_shanker_gives_the_team_first_strike_and_deathtouch() {
    let mut g = game2();
    let s = put(&mut g, 0, "Ankle Shanker");
    let b = put(&mut g, 0, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(s));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    let k = g.keywords(b);
    assert!(k.has(Keywords::FIRST_STRIKE) && k.has(Keywords::DEATHTOUCH));
}

#[test]
fn kilo_proliferates_when_it_becomes_tapped() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kilo, Apogee Mind");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 1;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(k));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick_then_yes(b));
    assert_eq!(g.obj(b).counters, 2);
}

#[test]
fn surge_conductor_proliferates_on_a_nontoken_artifact() {
    let mut g = game2();
    put(&mut g, 0, "Surge Conductor");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 1;
    let c = hand(&mut g, 0, "Lux Cannon");
    cast_with(&mut g, c, pick_then_yes(b));
    assert_eq!(g.obj(b).counters, 2);
}

#[test]
fn aether_gale_returns_six_nonland_permanents() {
    let mut g = game2();
    let mut v = Vec::new();
    for _ in 0..6 {
        v.push(put(&mut g, 1, "Grizzly Bears"));
    }
    let a = hand(&mut g, 0, "Aether Gale");
    act(&mut g, Action::Cast(a));
    let mut next = v.clone().into_iter();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        for x in next.by_ref() {
            if l.contains(&Action::Target(Target::Object(x))) {
                return Action::Target(Target::Object(x));
            }
        }
        l[0]
    });
    assert!(v.iter().all(|&x| g.obj(x).zone == Zone::Hand));
}

/// Proliferate's choice: pick `x`, then done.
fn pick_then_yes(x: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(x)) {
            Action::Pick(x)
        } else if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    }
}

#[test]
fn soul_guide_lantern_exiles_a_card_then_graveyards_or_cantrips() {
    let mut g = game2();
    let dead = graveyard(&mut g, 1, "Grizzly Bears");
    let other = graveyard(&mut g, 1, "Murder");
    let l = hand(&mut g, 0, "Soul-Guide Lantern");
    cast_with(&mut g, l, pick(vec![Target::Object(dead)]));
    assert_eq!(g.obj(dead).zone, Zone::Exile);
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(g.obj(other).zone, Zone::Exile);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
}

#[test]
fn abzan_charm_exiles_big_draws_or_distributes() {
    let mut g = game2();
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Murder of Crows");
    let c = hand(&mut g, 0, "Abzan Charm");
    act(&mut g, Action::CastModal(c, 0));
    assert!(!object_targets(&g).contains(&small), "power 2");
    run(&mut g, pick(vec![Target::Object(big)]));
    assert_eq!(g.obj(big).zone, Zone::Exile);
    let size = g.players[0].hand.len();
    let c = hand(&mut g, 0, "Abzan Charm");
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), size + 2);
    assert_eq!(life(&g)[0], 38);
}

#[test]
fn shriekmaw_kills_a_nonblack_nonartifact_creature_even_when_evoked() {
    let mut g = game2();
    let black = put(&mut g, 1, "Dusk Legion Zealot");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Shriekmaw");
    act(&mut g, Action::CastAlternative(s));
    let mut offered = Vec::new();
    run(&mut g, |g: &Game| {
        let o = object_targets(g);
        if !o.is_empty() {
            offered = o;
        }
        pick(vec![Target::Object(bear)])(g)
    });
    assert!(!offered.contains(&black), "nonblack");
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(s).zone, Zone::Graveyard, "evoked: sacrificed");
    assert!(g.def_of(s).keywords.has(Keywords::FEAR));
}

#[test]
fn etherium_horn_sorcerer_bounces_itself() {
    let mut g = game2();
    let e = put(&mut g, 0, "Etherium-Horn Sorcerer");
    act(&mut g, Action::Activate(e, 0));
    settle(&mut g);
    assert_eq!(g.obj(e).zone, Zone::Hand);
}

#[test]
fn hunted_lammasu_gives_an_opponent_a_horror() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Hunted Lammasu");
    cast_with(&mut g, l, first);
    let h = tokens(&g, 1, "Horror");
    assert_eq!(h.len(), 1);
    assert_eq!((g.power(h[0]), g.toughness(h[0])), (4, 4));
    assert!(tokens(&g, 0, "Horror").is_empty());
}

#[test]
fn golem_foundry_charges_on_artifact_spells_and_makes_a_golem() {
    let mut g = game_with(2, 8);
    let f = put(&mut g, 0, "Golem Foundry");
    for _ in 0..3 {
        let c = hand(&mut g, 0, "Coretapper");
        cast_with(&mut g, c, yes_or_first);
    }
    assert_eq!(g.obj(f).kind_counters, 3);
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    let golem = tokens(&g, 0, "Golem");
    assert_eq!(golem.len(), 1);
    assert_eq!(g.power(golem[0]), 3);
    assert!(g.def_of(golem[0]).types.artifact);
}

#[test]
fn titan_forge_makes_a_nine_nine_golem() {
    let mut g = game2();
    let f = put(&mut g, 0, "Titan Forge");
    g.objects[f.0 as usize].kind_counters = 3;
    act(&mut g, Action::Activate(f, 1));
    settle(&mut g);
    let golem = tokens(&g, 0, "Golem");
    assert_eq!(golem.len(), 1);
    assert_eq!(g.power(golem[0]), 9);
    assert_eq!(g.obj(f).kind_counters, 0);
    g.objects[f.0 as usize].tapped = false;
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert_eq!(g.obj(f).kind_counters, 1);
}

#[test]
fn coretapper_charges_an_artifact() {
    let mut g = game2();
    let c = put(&mut g, 0, "Coretapper");
    let f = put(&mut g, 0, "Titan Forge");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(f)]));
    assert_eq!(g.obj(f).kind_counters, 1);
    act(&mut g, Action::Activate(c, 1));
    run(&mut g, pick(vec![Target::Object(f)]));
    assert_eq!(g.obj(f).kind_counters, 3);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn dungeon_map_ventures_at_sorcery_speed() {
    let mut g = game2();
    let m = put(&mut g, 0, "Dungeon Map");
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert!(g.venture[0].is_some());
    assert!(g.obj(m).tapped);
}

#[test]
fn curator_of_mysteries_scries_on_a_discard_and_cycles() {
    let mut g = game2();
    put(&mut g, 0, "Curator of Mysteries");
    let c = hand(&mut g, 0, "Curator of Mysteries");
    let size = g.players[0].hand.len();
    act(&mut g, Action::Activate(c, 0));
    let mut decided = false;
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::Decide(_)) {
            decided = true;
        }
        first(g)
    });
    assert!(decided, "scry 1");
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), size);
}

#[test]
fn thorough_investigation_investigates_on_attack_and_ventures_on_a_clue() {
    let mut g = game2();
    put(&mut g, 0, "Thorough Investigation");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, b, 1);
    let clue = tokens(&g, 0, "Clue");
    assert_eq!(clue.len(), 1);
    act(&mut g, Action::Activate(clue[0], 0));
    settle(&mut g);
    assert!(g.venture[0].is_some());
}
