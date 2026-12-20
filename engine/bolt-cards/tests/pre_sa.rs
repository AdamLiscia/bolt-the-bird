//! NL Commander precons, lane SA. Scripts in src/scripts/pre_sa.rs. Helpers copied from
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

// Parked (need bolt-core pieces; see the lane report). Lane RD grew the token parks' tokens and
// scripted Regisaur Alpha, Thundering Spineback, Release the Dogs, Trudge Garden, Triplicate Titan. Commanders: Hakbal (each Merfolk explores;
// land from hand else draw), Sidar Jabari (eminence on an attack trigger), Kitt Kanto (tap two on
// each player's turn, reflexive goad), Dina (once-a-turn creature-sacrifice trigger; X = sacrificed
// power gain and counters), Zurgo Stormrender (token-leaves branch on "was attacking"), Ellivere
// (no Virtuous Role token: an Aura token with a static, out of lane RD's scope), Osgir (two token copies of an exiled artifact card), Pantlaza (discover
// the entering Dinosaur's toughness once a turn), Anikthea (3/3 Zombie copy of a graveyard
// enchantment). Political Puppets: Arbiter of Knollridge (life becomes the highest), Azorius
// Guildmage (no activated-only ability target), Champion's Helm (hexproof while legendary),
// Chromeshell Crab (exchange control when turned face up), Court Hussar ({W} spent check),
// Crescendo of War (strife-counter pump for attackers / your blockers), Death by Dragons (each
// player but the target creates; no 5/5 Dragon token), Fog Bank and Guard Gomazoa (combat damage
// to/by self prevention static), Goblin Cadets (opponent gains control on block), Gomazoa (tuck
// self and blocked creatures), Insurrection (steal all creatures), Jötun Grunt (graveyard
// cumulative upkeep), Lash Out, Pollen Lullaby, Scattering Stroke, Whirlpool Whelm (clash), Martyr's
// Bond (shared-type sacrifice), Murmurs from Beyond (opponent picks), Numot (pay, then up to two
// lands), Prison Term (moving the Aura on an opponent's creature entering), Punishing Fire (opponent
// gains life graveyard trigger), Ruhan (random opponent, must attack), Spell Crumple (counter to
// library bottom), Spurnmage Advocate (two cards from an opponent's graveyard), Trade Secrets
// (repeat loop chosen by the opponent). Other decks (their commanders are parked): Coralhelm
// Commander (level-up flying and lord), Kopala and Syr Elenora (target tax), Merfolk Cave-Diver and
// Nicanzil (explore triggers), Svyelun (conditional indestructible, ward grant), Thassa (devotion),
// Xolatoyac (flood counters), Zegana ("another creature with a +1/+1 counter" condition), Arvad (no
// legendary scope), Aryel (tap X Knights), Haakon (graveyard-only casting), Knights of the Black Rose
// (monarch-change trigger), Murderous Rider and Smitten Swordmaster (adventure), Bess, Camaraderie,
// Cabaretti Confluence, Crash the Party, False Floor, Indulge // Excess, Life of the Party, Phabine,
// Rumor Gatherer, Scepter of Celebration, Seize the Spotlight, Sizzling Soloist, Sylvan Offering,
// Vivien's Stampede, Zurzoth; Blight Mound and Feral Appetite (attacking-Pest scope), Blossoming
// Bogbeast, Creakwood Liege (no "other [color] creatures you control" lord scope; lane RD), Eccentric Pestfinder (prepared), Gorma, Gyome, Immoral
// Bargain and Eliminate the Competition (sacrifice X as a cost), Merchant of Venom, Mortality Spear
// (gained-life cost reduction), Ominous Harvest (gravestorm), Pest Rescuer, Ribtruss Roaster,
// Smothering Abomination (creature-only sacrifice trigger), Witherbloom Command; Bone Devourer, Commander's Insignia, Divine Visitation, Gix, Infantry
// Shield, Ironwill Forger, Legion Loyalty, Mindblade Render, Neriv, Redoubled Stormsinger,
// Tempt with Vengeance (lane RD: no X-count token effect for each accepting opponent; tempt_expand
// only rewrites a fixed-count CreateToken),
// Tocasia's Welcome (mana-value enter trigger), Within Range (per-defender life loss); Aura Gnarlid,
// Careful Cultivation, Celestial Archon and Eidolon of Countless Battles (bestow statics), Giant
// Inheritance, Gylwain and Syr Armont (no Royal/Sorcerer/Monster Role tokens), Knickknack Ouphe,
// Liberated Livestock, Ox Drover, Pollenbright Wings (enchanted combat-damage amount trigger), Siona,
// Snake Umbra and Verdant Embrace (granted triggers), Songbirds' Blessing, Spectral Steel, Tanglespan
// Lookout (Aura-enters trigger), Timber Paladin, Warbriar Blessing (enchanted creature fights);
// Battlemage's Bracers, Bosh (sacrificed artifact's mana value), Daretti, Excavation Technique
// (demonstrate), Reconstruct History, Ruin Grinder;
// Bellowing Aegisaur (counters on each other creature), Bronzebeak Foragers, Deathgorge Scavenger,
// Earthshaker Dreadmaw (draw per other Dinosaur), From the Rubble, Itzquinth, Marauding Raptor,
// Otepec Huntmaster, Rampaging Brontodon (pump per land), Raging Swordtooth (each other creature),
// Savage Stomp, Scion of
// Calamity, Shifting Ceratops (keyword choice), Sunfrill Imitator, Temple Altisaur, Wayta, Wrathful
// Raptors; Battle at the Helvault, Battle for Bretagard, Boon of the Spirit Realm, Cacophony
// Unleashed, Calix, Demon of Fate's Design, Extinguish All Hope (nonenchantment wrath), Love Song of
// Night and Day, Narci, Nessian Wanderer, Nyxborn Behemoth, Starfield of Nyx, The Binding of the
// Titans, The Eldest Reborn (opponents sacrifice creature-or-planeswalker without the discard), The
// Mending of Dominaria.
#[test]
fn every_lane_pre_sa_card_is_supported() {
    for &name in bolt_cards::scripts::PRE_SA_SCRIPTED {
        supported(name);
    }
}

#[test]
fn flametongue_kavu_deals_four_to_a_creature() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let k = hand(&mut g, 0, "Flametongue Kavu");
    cast_with(&mut g, k, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}

#[test]
fn journey_to_nowhere_exiles_until_it_leaves() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let j = hand(&mut g, 0, "Journey to Nowhere");
    cast_with(&mut g, j, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Exile);
    let j = named(&g, 0, "Journey to Nowhere")[0];
    let shatter = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, shatter, pick(vec![Target::Object(j)]));
    assert_eq!(
        named(&g, 1, "Grizzly Bears").len(),
        1,
        "back under its owner's control"
    );
}

#[test]
fn vision_skeins_each_player_draws_two() {
    let mut g = game2();
    let v = hand(&mut g, 0, "Vision Skeins");
    let (a, b) = (g.players[0].hand.len(), g.players[1].hand.len());
    cast_with(&mut g, v, first);
    assert_eq!(
        (g.players[0].hand.len(), g.players[1].hand.len()),
        (a - 1 + 2, b + 2)
    );
}

#[test]
fn perilous_research_draws_two_then_sacrifices_a_permanent() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Perilous Research");
    let before = g.permanents(0).count();
    let h = g.players[0].hand.len();
    cast_with(&mut g, p, first);
    assert_eq!(g.players[0].hand.len(), h - 1 + 2);
    assert_eq!(g.permanents(0).count(), before - 1);
}

#[test]
fn false_prophet_exiles_all_creatures_when_it_dies() {
    let mut g = game2();
    let fp = put(&mut g, 0, "False Prophet");
    let bear = put(&mut g, 1, "Grizzly Bears");
    murder(&mut g, fp, first);
    assert_eq!(g.obj(bear).zone, Zone::Exile);
}

#[test]
fn rapacious_one_makes_a_spawn_per_damage() {
    let mut g = game2();
    let r = put(&mut g, 0, "Rapacious One");
    attack(&mut g, r, 1);
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 5);
}

#[test]
fn breath_of_darigaaz_kicked_deals_four() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let b = hand(&mut g, 0, "Breath of Darigaaz");
    act(&mut g, Action::CastKicked(b));
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![36, 36]);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let b = hand(&mut g, 0, "Breath of Darigaaz");
    cast_with(&mut g, b, first);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield, "1 damage unkicked");
    assert_eq!(life(&g), vec![35, 35]);
}

#[test]
fn brion_flings_the_sacrificed_creatures_power() {
    let mut g = game2();
    let b = put(&mut g, 0, "Brion Stoutarm");
    let angel = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::ActivateWith(b, 0, angel));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 40 - 4);
    assert!(named(&g, 0, "Serra Angel").is_empty());
}

#[test]
fn dominus_of_fealty_borrows_a_permanent_on_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Dominus of Fealty");
    let angel = put(&mut g, 1, "Serra Angel");
    g.objects[angel.0 as usize].tapped = true;
    g.start_turn(5, 0);
    let mut guard = 0;
    while g.step != Step::Main1 {
        guard += 1;
        assert!(guard < 500);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => {
                let l = g.legal_actions();
                if l.contains(&Action::Target(Target::Object(angel))) {
                    Action::Target(Target::Object(angel))
                } else {
                    yes_or_first(&g)
                }
            }
        };
        act(&mut g, a);
    }
    assert_eq!(g.obj(angel).controller, 0);
    assert!(!g.obj(angel).tapped);
    assert!(g.keywords(angel).has(Keywords::HASTE));
}

#[test]
fn beetleback_chief_makes_two_goblins() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Beetleback Chief");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Goblin").len(), 2);
}

#[test]
fn shadow_summoning_makes_two_tapped_spirits() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Shadow Summoning");
    cast_with(&mut g, c, first);
    let s = tokens(&g, 0, "Spirit");
    assert_eq!(s.len(), 2);
    assert!(s
        .iter()
        .all(|&x| g.obj(x).tapped && g.keywords(x).has(Keywords::FLYING)));
}

#[test]
fn vitu_ghazi_makes_a_saproling() {
    let mut g = game2();
    let v = put(&mut g, 0, "Vitu-Ghazi, the City-Tree");
    let n = g.def_of(v).activated.len() - 1;
    act(&mut g, Action::Activate(v, n));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 1);
}

#[test]
fn dispellers_capsule_destroys_an_artifact() {
    let mut g = game2();
    let c = put(&mut g, 0, "Dispeller's Capsule");
    let ring = put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn sanctum_gargoyle_returns_an_artifact_card() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Sanctum Gargoyle");
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(g.obj(ring).zone, Zone::Hand);
}

#[test]
fn quicksmith_genius_loots_when_an_artifact_enters() {
    let mut g = game2();
    put(&mut g, 0, "Quicksmith Genius");
    hand(&mut g, 0, "Plains");
    let ring = hand(&mut g, 0, "Sol Ring");
    let h = g.players[0].hand.len();
    cast_with(&mut g, ring, yes_or_first);
    assert_eq!(
        g.players[0].hand.len(),
        h - 1,
        "cast one, discarded one, drew one"
    );
    assert_eq!(g.players[0].graveyard.len(), 1);
}

#[test]
fn raging_regisaur_pings_on_attack() {
    let mut g = game2();
    let r = put(&mut g, 0, "Raging Regisaur");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let mut picked = false;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(r));
    act(&mut g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        let l = g.legal_actions();
        if !picked && l.contains(&Action::Target(Target::Player(1))) {
            picked = true;
            act(&mut g, Action::Target(Target::Player(1)));
        } else {
            step(&mut g);
        }
    }
    assert!(picked);
    assert_eq!(life(&g)[1], 40 - 1 - 4, "the ping and the hit (no blocks)");
    let _ = bear;
}

#[test]
fn majestic_heliopterus_gives_another_dinosaur_flying() {
    let mut g = game2();
    let h = put(&mut g, 0, "Majestic Heliopterus");
    let other = put(&mut g, 0, "Raging Regisaur");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(h));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![Target::Object(other)]));
    assert!(g.keywords(other).has(Keywords::FLYING));
}

#[test]
fn mindwrack_harpy_mills_each_player_three() {
    let mut g = game2();
    put(&mut g, 0, "Mindwrack Harpy");
    while g.step != Step::Main2 {
        step(&mut g);
    }
    assert_eq!(
        (g.players[0].graveyard.len(), g.players[1].graveyard.len()),
        (3, 3)
    );
}

#[test]
fn the_campuses_and_titans_grave_enter_tapped_and_dig() {
    for name in ["Witherbloom Campus", "Lorehold Campus", "Titan's Grave"] {
        let mut g = game2();
        let l = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(l));
        assert!(g.obj(l).tapped, "{name}");
        g.objects[l.0 as usize].tapped = false;
        let n = g.def_of(l).activated.len() - 1;
        act(&mut g, Action::Activate(l, n));
        settle(&mut g);
        assert!(g.obj(l).tapped, "{name}");
    }
}

#[test]
fn naya_panorama_fetches_a_tapped_basic() {
    let mut g = game2();
    let p = put(&mut g, 0, "Naya Panorama");
    for _ in 0..3 {
        g.add_card(0, cid("Forest"), Zone::Library);
    }
    let before = g.permanents(0).count();
    let n = g.def_of(p).activated.len() - 1;
    act(&mut g, Action::Activate(p, n));
    settle(&mut g);
    assert_eq!(g.obj(p).zone, Zone::Graveyard);
    assert_eq!(g.permanents(0).count(), before, "one land for another");
}

#[test]
fn font_of_fertility_fetches_a_basic() {
    let mut g = game2();
    let f = put(&mut g, 0, "Font of Fertility");
    let before = g.permanents(0).count();
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert_eq!(g.obj(f).zone, Zone::Graveyard);
    assert_eq!(g.permanents(0).count(), before);
}

#[test]
fn omen_of_the_hunt_may_fetch_then_scries() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Omen of the Hunt");
    let before = g.permanents(0).count();
    cast_with(&mut g, o, yes_or_first);
    assert_eq!(g.permanents(0).count(), before + 2, "the Omen and a land");
    act(&mut g, Action::Activate(o, 0));
    settle(&mut g);
    assert_eq!(g.obj(o).zone, Zone::Graveyard);
}

#[test]
fn omen_of_the_sun_makes_two_soldiers_and_gains_two() {
    let mut g = game2();
    let o = hand(&mut g, 0, "Omen of the Sun");
    cast_with(&mut g, o, first);
    assert_eq!(tokens(&g, 0, "Human Soldier").len(), 2);
    assert_eq!(life(&g)[0], 42);
}

#[test]
fn cast_out_exiles_until_it_leaves() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Cast Out");
    cast_with(&mut g, c, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    let d = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, d, pick(vec![Target::Object(c)]));
    assert_eq!(named(&g, 1, "Sol Ring").len(), 1);
}

#[test]
fn herald_of_secret_streams_makes_countered_creatures_unblockable() {
    let mut g = game2();
    put(&mut g, 0, "Herald of Secret Streams");
    let bear = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.keywords(bear).has(Keywords::UNBLOCKABLE));
    g.objects[bear.0 as usize].counters = 1;
    assert!(g.keywords(bear).has(Keywords::UNBLOCKABLE));
}

#[test]
fn teachers_pest_gains_on_attack_and_returns_tapped() {
    let mut g = game2();
    let p = put(&mut g, 0, "Teacher's Pest");
    attack(&mut g, p, 1);
    assert_eq!(life(&g)[0], 41);
    let mut g = game2();
    let p = graveyard(&mut g, 0, "Teacher's Pest");
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!(g.obj(p).zone, Zone::Battlefield);
    assert!(g.obj(p).tapped);
}

#[test]
fn prosperous_partnership_makes_citizens_and_treasure() {
    let mut g = game2();
    let pp = hand(&mut g, 0, "Prosperous Partnership");
    cast_with(&mut g, pp, first);
    assert_eq!(tokens(&g, 0, "Citizen").len(), 2);
    put(&mut g, 0, "Grizzly Bears");
    let pp = named(&g, 0, "Prosperous Partnership")[0];
    let l = g.legal_actions();
    let a = *l
        .iter()
        .find(|a| matches!(a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if *x == pp))
        .expect("activatable");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn cabaretti_charm_burns_for_each_creature_you_control() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Cabaretti Charm");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(g.obj(angel).damage, 2);
    let c = hand(&mut g, 0, "Cabaretti Charm");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Citizen").len(), 2);
}

#[test]
fn march_of_the_multitudes_makes_x_lifelink_soldiers() {
    let mut g = game2();
    let m = hand(&mut g, 0, "March of the Multitudes");
    act(&mut g, Action::CastX(m, 3));
    settle(&mut g);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 3);
    assert!(g.keywords(s[0]).has(Keywords::LIFELINK));
}

#[test]
fn pia_nalaar_makes_a_thopter_and_stops_a_blocker() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Pia Nalaar");
    cast_with(&mut g, p, first);
    let thopter = tokens(&g, 0, "Thopter")[0];
    let pia = named(&g, 0, "Pia Nalaar")[0];
    act(&mut g, Action::Activate(pia, 0));
    run(&mut g, pick(vec![Target::Object(thopter)]));
    assert_eq!(g.power(thopter), 2);
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(pia, 1, thopter));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert!(g.keywords(bear).has(Keywords::CANT_BLOCK));
    assert!(tokens(&g, 0, "Thopter").is_empty());
}

#[test]
fn ranging_raptors_fetches_when_dealt_damage() {
    let mut g = game2();
    let r = put(&mut g, 0, "Ranging Raptors");
    let before = g.permanents(0).count();
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(r))) {
            Action::Target(Target::Object(r))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(r).zone, Zone::Graveyard, "3 damage to a 2/3");
    assert_eq!(g.permanents(0).count(), before, "a basic land in its place");
}

/// Activates `id`'s ability `n`, tapping the first offered permanents.
fn activate_tapping(g: &mut Game, id: ObjId, n: usize) {
    let a = *g
        .legal_actions()
        .iter()
        .find(|a| matches!(a, Action::ActivateWith(x, m, _) if *x == id && *m == n))
        .expect("activatable");
    act(g, a);
    settle(g);
}

#[test]
fn kumena_taps_merfolk_for_its_abilities() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kumena, Tyrant of Orazca");
    let m: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, "Merfolk Mistbinder")).collect();
    activate_tapping(&mut g, k, 0);
    assert!(g.keywords(k).has(Keywords::UNBLOCKABLE));
    assert!(!g.obj(k).tapped, "another Merfolk");
    let h = g.players[0].hand.len();
    activate_tapping(&mut g, k, 1);
    assert_eq!(g.players[0].hand.len(), h + 1);
    assert_eq!(
        m.iter().filter(|&&x| g.obj(x).tapped).count() + g.obj(k).tapped as usize,
        4
    );
    let mut g = game2();
    let k = put(&mut g, 0, "Kumena, Tyrant of Orazca");
    let m: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, "Merfolk Mistbinder")).collect();
    activate_tapping(&mut g, k, 2);
    assert_eq!(g.obj(k).counters, 1);
    assert_eq!(g.obj(m[0]).counters, 1);
}

// ---- Lane RD: lane SA's token parks ----

#[test]
fn regisaur_alpha_makes_a_trample_dinosaur_with_haste() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Regisaur Alpha");
    cast_with(&mut g, r, first);
    let alpha = named(&g, 0, "Regisaur Alpha")[0];
    let d = tokens(&g, 0, "Dinosaur");
    assert_eq!(d.len(), 1);
    assert_eq!((g.power(d[0]), g.toughness(d[0])), (3, 3));
    assert!(g.keywords(d[0]).has(Keywords::TRAMPLE));
    assert!(
        g.keywords(d[0]).has(Keywords::HASTE),
        "other Dinosaurs have haste"
    );
    assert!(!g.keywords(alpha).has(Keywords::HASTE), "other");
    assert_eq!(g.colors_of(d[0]), [false, false, false, false, true]);
}

#[test]
fn thundering_spineback_makes_dinosaurs_and_pumps_the_others() {
    let mut g = game2();
    let s = put(&mut g, 0, "Thundering Spineback");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    let d = tokens(&g, 0, "Dinosaur");
    assert_eq!(d.len(), 1);
    assert_eq!((g.power(d[0]), g.toughness(d[0])), (4, 4), "3/3 plus the lord");
    assert!(g.keywords(d[0]).has(Keywords::TRAMPLE));
    assert_eq!(g.power(s), 5, "other Dinosaurs");
}

#[test]
fn release_the_dogs_makes_four_white_dogs() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Release the Dogs");
    cast_with(&mut g, r, first);
    let d = tokens(&g, 0, "Dog");
    assert_eq!(d.len(), 4);
    assert_eq!((g.power(d[0]), g.toughness(d[0])), (1, 1));
    assert_eq!(g.colors_of(d[0]), [true, false, false, false, false]);
}

#[test]
fn trudge_garden_pays_two_for_a_fungus_beast_on_life_gain() {
    let mut g = game_with(2, 10);
    put(&mut g, 0, "Trudge Garden");
    let o = hand(&mut g, 0, "Omen of the Sun");
    cast_with(&mut g, o, yes_or_first);
    let b = tokens(&g, 0, "Fungus Beast");
    assert_eq!(b.len(), 1);
    assert_eq!((g.power(b[0]), g.toughness(b[0])), (4, 4));
    assert!(g.keywords(b[0]).has(Keywords::TRAMPLE));
    // Declined: no token.
    let o = hand(&mut g, 0, "Omen of the Sun");
    cast_with(&mut g, o, no_or_first);
    assert_eq!(tokens(&g, 0, "Fungus Beast").len(), 1);
}

#[test]
fn triplicate_titan_leaves_three_keyworded_golems() {
    let mut g = game2();
    let t = put(&mut g, 0, "Triplicate Titan");
    murder(&mut g, t, first);
    let golems = tokens(&g, 0, "Golem");
    assert_eq!(golems.len(), 3);
    for &x in &golems {
        assert_eq!((g.power(x), g.toughness(x)), (3, 3));
        assert!(g.types_of(x).artifact);
        assert_eq!(g.colors_of(x), [false; 5]);
    }
    for k in [Keywords::FLYING, Keywords::VIGILANCE, Keywords::TRAMPLE] {
        assert_eq!(golems.iter().filter(|&&x| g.keywords(x).has(k)).count(), 1);
    }
}
