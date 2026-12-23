//! Cards push 3, lane L11. Scripts in src/scripts/w3_l11.rs. Helpers copied from
//! tests/w2_l8.rs.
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

fn attack_with(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

#[test]
fn the_eternity_elevator_stations_and_adds_x_of_one_color_at_twenty() {
    let mut g = game2();
    let e = put(&mut g, 0, "The Eternity Elevator");
    let bear = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(e, 0, bear));
    settle(&mut g);
    assert_eq!(g.obj(e).kind_counters, 2, "the tapped creature's power");
    assert!(g.obj(bear).tapped);
    g.objects[e.0 as usize].kind_counters = 19;
    assert!(
        !g.legal_actions().contains(&Action::Activate(e, 1)),
        "only at 20+"
    );
    g.objects[e.0 as usize].kind_counters = 20;
    act(&mut g, Action::Activate(e, 1));
    act(&mut g, Action::Mode(4));
    let green = bolt_core::ManaSource::of(&[bolt_core::Color::Green]);
    assert_eq!(g.players[0].pool, vec![green; 20]);
}

#[test]
fn den_of_the_bugbear_enters_tapped_and_attacks_with_a_goblin() {
    let mut g = game2();
    let first_den = hand(&mut g, 0, "Den of the Bugbear");
    act(&mut g, Action::PlayLand(first_den));
    settle(&mut g);
    assert!(g.obj(first_den).tapped, "two or more other lands");
    let den = put(&mut g, 0, "Den of the Bugbear");
    act(&mut g, Action::Activate(den, 0));
    settle(&mut g);
    g.objects[den.0 as usize].tapped = false;
    assert!(g.types_of(den).creature && g.types_of(den).land);
    assert_eq!((g.power(den), g.toughness(den)), (3, 2));
    attack_with(&mut g, &[den]);
    settle(&mut g);
    let goblins = tokens(&g, 0, "Goblin");
    assert_eq!(goblins.len(), 1);
    assert!(g.obj(goblins[0]).tapped);
    assert!(g.combat.as_ref().unwrap().attackers.contains(&goblins[0]));
}

#[test]
fn emeritus_of_abundance_regrows_and_reprepares_on_attack_with_eight_lands() {
    let mut g = game2();
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Emeritus of Abundance // Regrowth");
    cast_with(&mut g, e, first);
    assert!(g.is_prepared(e), "enters prepared");
    act(&mut g, Action::CastOmen(e));
    assert!(!g.is_prepared(e));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Hand);
    g.objects[e.0 as usize].since_turn = 0;
    attack_with(&mut g, &[e]);
    settle(&mut g);
    assert!(g.is_prepared(e), "eight or more lands");
}

#[test]
fn molten_tributary_enters_tapped_as_an_island_mountain() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Molten Tributary");
    act(&mut g, Action::PlayLand(m));
    settle(&mut g);
    assert!(g.obj(m).tapped);
    assert!(g.has_subtype(m, "Island") && g.has_subtype(m, "Mountain"));
}

#[test]
fn curate_surveils_two_then_draws() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Curate");
    let (hand_before, library_before) = (g.players[0].hand.len(), g.players[0].library.len());
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), hand_before, "Curate out, one card in");
    assert_eq!(
        g.players[0].library.len() + g.players[0].graveyard.len(),
        library_before - 1 + 1
    );
}

#[test]
fn fervent_denial_counters_a_spell_and_has_flashback() {
    let mut g = game2();
    let bear = hand(&mut g, 0, "Grizzly Bears");
    let f = hand(&mut g, 0, "Fervent Denial");
    act(&mut g, Action::Cast(bear));
    act(&mut g, Action::Cast(f));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(f).zone, Zone::Graveyard);
    assert!(g.def_of(f).flashback.is_some());
}

#[test]
fn lord_of_change_draws_three_and_has_ward() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Lord of Change");
    let before = g.players[0].hand.len();
    cast_with(&mut g, l, first);
    assert_eq!(g.players[0].hand.len(), before - 1 + 3);
    assert!(g.keywords(l).has(Keywords::FLYING));
    assert!(g.def_of(l).ward.is_some());
}

#[test]
fn hidden_cataract_sacrifices_to_discover_four() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hidden Cataract");
    let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(h).zone, Zone::Graveyard);
    assert_ne!(g.obj(bear).zone, Zone::Library, "discovered");
}

#[test]
fn inkwell_leviathan_has_trample_islandwalk_and_shroud() {
    let mut g = game2();
    let l = put(&mut g, 0, "Inkwell Leviathan");
    let k = g.keywords(l);
    assert!(k.has(Keywords::TRAMPLE) && k.has(Keywords::ISLANDWALK) && k.has(Keywords::SHROUD));
}

#[test]
fn dalek_squadron_has_myriad_and_menace() {
    let mut g = game2();
    let d = put(&mut g, 0, "Dalek Squadron");
    assert_eq!(g.def_of(d).mana_ext.myriad, 1);
    assert!(g.keywords(d).has(Keywords::MENACE));
}

#[test]
fn faerie_vandal_grows_on_the_second_draw_each_turn() {
    let mut g = game2();
    let f = put(&mut g, 0, "Faerie Vandal");
    // Turn 3's draw step was this turn's first card.
    let c = hand(&mut g, 0, "Curate");
    cast_with(&mut g, c, first);
    assert_eq!(g.power(f), 2, "the second card drawn this turn");
    let c2 = hand(&mut g, 0, "Curate");
    cast_with(&mut g, c2, first);
    assert_eq!(g.power(f), 2, "not the third");
}

#[test]
fn unflinching_courage_gives_two_two_trample_and_lifelink() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let u = hand(&mut g, 0, "Unflinching Courage");
    cast_with(&mut g, u, pick(vec![Target::Object(bear)]));
    assert_eq!((g.power(bear), g.toughness(bear)), (4, 4));
    let k = g.keywords(bear);
    assert!(k.has(Keywords::TRAMPLE) && k.has(Keywords::LIFELINK));
}

#[test]
fn viridian_longbow_grants_a_tap_ping() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let bow = put(&mut g, 0, "Viridian Longbow");
    let equip = g.def_of(bow).activated.len() - 1;
    act(&mut g, Action::Activate(bow, equip));
    act(&mut g, Action::Target(obj(bear)));
    settle(&mut g);
    act(&mut g, Action::Activate(bow, 0));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    assert_eq!(g.players[1].life, 39);
    assert!(g.obj(bear).tapped);
}

#[test]
fn chocobo_racetrack_makes_a_landfall_bird() {
    let mut g = game2();
    put(&mut g, 0, "Chocobo Racetrack");
    let land = hand(&mut g, 0, "Molten Tributary");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    let birds = tokens(&g, 0, "Bird");
    assert_eq!(birds.len(), 1);
    assert_eq!(g.colors_of(birds[0]), [false, false, false, false, true]);
    let land2 = hand(&mut g, 0, "Den of the Bugbear");
    g.players[0].lands_played = 0;
    act(&mut g, Action::PlayLand(land2));
    settle(&mut g);
    assert_eq!(g.power(birds[0]), 3, "the first Bird's landfall pump");
}

#[test]
fn every_lane_w3_l11_card_is_supported() {
    // Parked (each needs a bolt-core piece): Abomination of Llanowar (no Elf-cards-in-graveyard
    // count), Godo (no untap-all-Samurai), Rainbow Vale (no give-control-at-end-step mana
    // ability), Grim Servant (no devotion-bounded search), Planar Genesis (no land-else-card look),
    // Arabella (no count of creatures with power 2 or less), Unctus (no granted tapped trigger),
    // High Perfect Morcant (no each-opponent-blights), Traxos (an artifact creature spell would
    // trigger it twice), Vines of Vastwood (no "can't be targeted by the caster's opponents"),
    // Vastlands Scavenger (MillPutCreatures is "up to"; Bind to Life's put is mandatory), Nettle
    // Guard (no valiant), Curse of Chaos (no attacking-player trigger on a curse), Jace, Architect
    // of Thought (no piles), Hanna (no artifact-or-enchantment card filter), Creative Technique
    // (no demonstrate), Aether Snap (no remove-all-counters-everywhere / exile all tokens),
    // Epochrasite and Watcher of Hours (no suspend), Oros (no damage to each nonwhite creature),
    // Garna (no return-all-put-there-this-turn), Predators' Hour (no granted exile-play trigger),
    // Ixidron (no turn-face-down), Kathril (no keyword-counter loop), Grey Knight Paragon (no
    // destroy-else-exile by subtype), Gyrus (no attack-copy from graveyard),
    // Anikthea (no Zombie copy of an enchantment card), Watchful Radstag (no evolves
    // trigger), Shellshock (per-opponent X damage with Mutagen count), Callidus Assassin, Zygon
    // Infiltrator and Valki (no copy-with-rider / conditional copy), Fungal Reaches (no storage X
    // in any R/G combination), Mana Reflection (no mana doubling), Curzon Dax (no MV cap on
    // MayPutCreatureFromHand, no Klingon-or-Warrior death trigger), Rhonas (no power-4 attack/
    // block restriction), Tomb Fortress (no mill-then-reanimate), Batroc (no per-kick counters
    // and up-to-X ETB targets), Kadena (no face-down discount / face-down enters trigger), The
    // Master of Keys (no granted escape), Exterminate! (replicate by tapping a Dalek), Elder Arthur
    // Maxson (no granted training), Arco-Flagellant and Vanguard Suppressor (no squad), Bramble
    // Sovereign (no pay-to-copy-for-its-controller), Nymris (no first-spell-on-opponent's-turn
    // trigger), Priest of the Blessed Graf (no count of opponents with more lands), Jace, Vryn's
    // Prodigy (back face loyalty abilities), Mana Cannons (no X = the spell's colors), Hadana's
    // Climb (no transform on the target's counters), Dowsing Dagger (transform; "0/2 green Plant
    // creature token with defender" for the opponent).
    // Token parks: Roc Egg ("3/3 white Bird creature token with flying"), Brimaz ("1/1 white Cat
    // Soldier creature token with vigilance", attacking/blocking), Broodhatch Nantuko ("1/1 green
    // Insect creature token"; base Insect is colorless), Automated Assembly Line ("tapped 3/3
    // colorless Robot artifact creature token").
    for name in bolt_cards::scripts::W3_L11_SCRIPTED {
        supported(name);
    }
}
