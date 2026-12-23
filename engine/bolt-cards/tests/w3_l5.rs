//! Cards push 3, lane L5. Scripts in src/scripts/w3_l5.rs. Helpers copied from tests/w2_l8.rs
//! (and `step` / `attack` from tests/w2_l4.rs).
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn cast_x(g: &mut Game, card: ObjId, x: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastX(card, x));
    run(g, f);
}

#[test]
fn every_lane_w3_l5_card_is_supported() {
    // Caps: Meteor Blast (12 target slots, Firestorm's cap); Bladewing (combat damage to a
    // planeswalker isn't seen, players only, as Grateful Apparition).
    // Parked (each needs a bolt-core piece): Titania (no Forests-only play from graveyard),
    // Angrath's Marauders (no "source you control" doubler), Kaza (no next-spell discount by
    // Wizards), Rooftop Storm (no free Zombie spells), Pearl-Ear (no affinity for Auras, no
    // modified-target Aura cast trigger), Judgment of Alexander (no prevention-shield retaliation),
    // Ravnica at War (no exile-all-multicolored), Armory Mice (no celebration), Split Decision (no
    // vote), Valley Flamecaller (no +1 damage by subtype list), Great Hall of the Citadel (no
    // legendary-only restricted mana), Tatyova (no land-creature flying scope, no seven-lands
    // animate), Kaalia (no one-each-of-three-subtypes look pick), Cosmic Cube (no free cast by
    // attackers' greatest power), Mogg Salvage (no Island-and-Mountain free-cast condition),
    // Dazzling Sphinx (no exile-until-instant-or-sorcery from the damaged player), Svogthos (no
    // */* manland by graveyard creatures), Bathe in Light (no shares-a-color protection),
    // Melek (no cast from library top, no copy-on-cast-from-library), Padeem (no artifact
    // hexproof scope, no greatest-mana-value-artifact condition), Inspiring Refrain and Charnel
    // Serenade (no exile-with-time-counters on resolution), Szadek (no combat damage replacement),
    // Theoretical Duplication (no turn-long opponent-ETB copy trigger), Shigeki (no return-self
    // cost, no X-target Channel), Yasmin Khan (no "until your next end step" play window), The
    // Beamtown Bullies (no opponent-whose-turn reanimate under their control), Nikara (no
    // leaves-with-counters trigger, only dies), Skyfire Phoenix (no cast-your-commander trigger
    // from the graveyard), Diviner's Portent (no d20 plus hand size), Myth Unbound (no
    // per-command-zone-cast discount, no to-command-zone trigger), Sierra (no quest counters by
    // combat damage, no pump by quest counters on Food sacrifice), Cramped Vents (no Rooms),
    // Sigardian Zealot and Sigarda's Vanguard (no "creatures with different powers" choice),
    // Squee's Revenge (no choose-a-number coin flips), Blitzball Stadium (no support X, no
    // granted counter-kinds draw), Crown of Gondor (no monarch-on-legendary trigger, no
    // monarch equip discount), Proteus Staff (reveal-until is your library to hand or play, and
    // random bottom), Donatello (no extra Mutagen token replacement), Dream-Thief's Bandana (no
    // face-down exile of the damaged player's top card), Butch DeLoria (no pump per other Rogue
    // and/or Snake, no menace counter plus Rogue type), General Leo Cristophe (no counters per
    // creature you control), Vault 21 (no reveal-matching-mana-values chapter), Elixir of
    // Immortality (no shuffle-the-source-from-play into library), Garruk Relentless (no
    // transforming planeswalker), Olivia, Opulent Outlaw (no outlaw combat damage trigger, no
    // sacrifice-two-Treasures cost), Taunting Sliver (no granted Sliver ETB goad), Dusk Mangler
    // (no choose-one additional cost), Convergence of Dominion (no graveyard-ability discount),
    // Seeker of Slaanesh (no must-attack-with-one static for opponents), Elemental Mastery (no
    // granted tap ability with X by power), Grab the Prize (no discarded-nonland rider).
    // Token parks: Marneus Calgar ("2/2 white Astartes Warrior creature token with vigilance"),
    // Oath of Gideon ("1/1 white Kor Ally creature token", Creature - Kor Ally; also no extra
    // planeswalker loyalty).
    for name in bolt_cards::scripts::W3_L5_SCRIPTED {
        supported(name);
    }
}

#[test]
fn hatred_pays_x_life_for_plus_x() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Hatred");
    cast_x(&mut g, c, 3, pick(vec![Target::Object(b)]));
    assert_eq!(g.players[0].life, 37, "paid 3 life");
    assert_eq!(g.power(b), 5);
    assert_eq!(g.toughness(b), 2);
}

#[test]
fn letter_of_acceptance_taps_for_any_color_and_cashes_in() {
    let mut g = game2();
    let m = put(&mut g, 0, "Letter of Acceptance");
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(m, 3));
    assert!(g.players[0].pool[0].colors[3]);
    let mut g = game2();
    let m = put(&mut g, 0, "Letter of Acceptance");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
}

#[test]
fn mystic_snake_counters_a_spell_on_the_stack() {
    let mut g = game2();
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let snake = hand(&mut g, 0, "Mystic Snake");
    act(&mut g, Action::Cast(bear));
    act(&mut g, Action::Cast(snake));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard, "countered");
    assert_eq!(g.obj(snake).zone, Zone::Battlefield);
}

#[test]
fn grazing_gladehart_may_gain_two_on_landfall() {
    let mut g = game2();
    put(&mut g, 0, "Grazing Gladehart");
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, yes_or_first);
    assert_eq!(g.players[0].life, 42);
}

#[test]
fn tower_of_fortunes_draws_four() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tower of Fortunes");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 4);
}

#[test]
fn impassioned_orator_gains_one_per_other_creature() {
    let mut g = game2();
    put(&mut g, 0, "Impassioned Orator");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.players[0].life, 41);
}

#[test]
fn ironclad_slayer_returns_an_aura() {
    let mut g = game2();
    let aura = graveyard(&mut g, 0, "Spectral Flight");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Ironclad Slayer");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&bear), "not a creature card");
        yes_or_first(g)
    });
    assert_eq!(g.obj(aura).zone, Zone::Hand);
}

#[test]
fn meteor_blast_hits_x_targets_for_four() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Meteor Blast");
    cast_x(&mut g, c, 2, pick(vec![Target::Object(b), Target::Player(1)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 36]);
}

#[test]
fn anjes_ravager_attacks_and_rummages_its_hand() {
    let mut g = game2();
    let r = put(&mut g, 0, "Anje's Ravager");
    let a = hand(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Grizzly Bears");
    attack(&mut g, r, 1);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), 3);
    assert!(g.defs[cid("Anje's Ravager")].must_attack);
    assert!(g.defs[cid("Anje's Ravager")].mana_ext.madness.is_some());
}

#[test]
fn chocobo_knights_doubles_strike_for_countered_creatures() {
    let mut g = game2();
    put(&mut g, 0, "Chocobo Knights");
    let b = put(&mut g, 0, "Grizzly Bears");
    let plain = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 1;
    attack(&mut g, b, 1);
    assert!(g.keywords(b).has(Keywords::DOUBLE_STRIKE));
    assert!(!g.keywords(plain).has(Keywords::DOUBLE_STRIKE));
    assert_eq!(life(&g)[1], 40 - 6, "a 3/3 double striker");
}

#[test]
fn tyrant_guard_is_ravenous_and_shields_countered_creatures() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Tyrant Guard");
    let n = hand_len(&g, 0);
    cast_x(&mut g, c, 5, first);
    assert_eq!(g.obj(c).counters, 5);
    assert_eq!(hand_len(&g, 0), n, "cast it, drew one");
    let b = put(&mut g, 0, "Grizzly Bears");
    let plain = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 1;
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    let k = g.keywords(b);
    assert!(k.has(Keywords::HEXPROOF) && k.has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(plain).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn bladewing_makes_a_zombie_knight_per_graveyard_creature() {
    let mut g = game2();
    let w = put(&mut g, 0, "Bladewing, Deathless Tyrant");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Grizzly Bears");
    attack(&mut g, w, 1);
    let z = tokens(&g, 0, "Zombie Knight");
    assert_eq!(z.len(), 2);
    assert!(g.keywords(z[0]).has(Keywords::MENACE));
    assert_eq!(g.power(z[0]), 2);
}

#[test]
fn embereth_shieldbreaker_adventure_destroys_an_artifact() {
    let mut g = game2();
    let a = put(&mut g, 1, "Letter of Acceptance");
    let c = hand(&mut g, 0, "Embereth Shieldbreaker // Battle Display");
    let legal = g.legal_actions();
    let omen = *legal
        .iter()
        .find(|x| matches!(x, Action::CastOmen(o) if *o == c))
        .expect("Battle Display is castable");
    act(&mut g, omen);
    run(&mut g, pick(vec![Target::Object(a)]));
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Exile, "on an adventure");
}

#[test]
fn aethersphere_harvester_gets_energy_and_buys_lifelink() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Aethersphere Harvester");
    cast_with(&mut g, h, first);
    assert_eq!(g.players[0].energy, 2);
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 1);
    assert!(g.keywords(h).has(Keywords::LIFELINK));
    assert!(g.keywords(h).has(Keywords::FLYING));
}
