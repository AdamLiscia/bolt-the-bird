//! Cards push 3, Standard lane S8. Scripts in src/scripts/w3_s8.rs. Helpers copied from tests/w2_l8.rs.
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
fn every_lane_w3_s8_card_is_supported() {
    // Parked, one line per card:
    // Seven of Nine, Unassimilated: [needs:count] needs discard unless — "unless you control five or more differently named lands"; also base 7/9 for good
    // Quark, Humble Proprietor: [needs:other] needs can't sacrifice — a static that stops you sacrificing Treasure tokens
    // Sulu, Space Swashbuckler: [needs:branch] needs condition — an Equipment or Spacecraft entered under your control this turn
    // Romulan Bird-of-Prey: [needs:other] needs condition — hexproof and a trigger only while this isn't a creature
    // Dominion Infiltration: [needs:copy] needs token copies with changelings — X target creatures, hasty changeling copies exiled at the next end step
    // Branching Timeline: [needs:count] needs differently named lands — reveal the top X, X the differently named lands you control (strange new worlds)
    // Live Long and Prosper: [needs:other] needs double life — double your life total; no maximum hand size until your next turn
    // U.S.S. Enterprise-D, Galaxy-Class: [needs:counters] needs trigger — charge counters put on this for the first time each turn
    // Brad Boimler, Eager Ensign: [needs:counters] needs counters plus one — a one-turn "that many plus one" for every kind of counter
    // Saavik, Stoic Student: [needs:count] needs count — creature types among your non-Borg creatures (federation)
    // Dominion Saboteur: [needs:copy] needs copy — enter as a nonlegendary copy with the copied permanent's counters
    // Erica Ortegas, Plucky Pilot: [needs:branch] needs delayed return — "if you do, return a land you control at the next end step"
    // Sylvia Tilly, Joy of Discovery: [needs:choice] needs combined cost — pay {1} and exile a graveyard card as one choice, then a reflexive counter
    // The Doctor, EMH: [needs:counters] needs counters on creatures with counters — a +1/+1 counter on each creature you control with any counter
    // Pet Sehlat: [needs:other] needs attack restriction — "can't attack alone"
    // Marooned: [needs:other] needs beam up — "can't be beamed up"
    // First Contact: [needs:branch] needs condition — this is the first spell you've cast this game
    // Bloodline Recollector // Ancestral Craving: [needs:branch] needs condition — three or more creatures died this turn
    // Avatar of Burgeoning Echoes: [needs:counters] needs counters per land — that many +1/+1 counters on a target creature
    // Garruk, Veiled Butcher: [needs:branch][needs:count][needs:multiplayer] −2's Beast only if you sacrificed; −3's card for each opponent who didn't discard two nonland cards; PumpUntilYourNextTurn lasts two turns, too short with 3+ players (the Beast exists now)
    // Repurposed Enforcer: [needs:count] needs empower X — empower Jace X, X the creatures you control
    // Extrapolate the Impossible: [needs:zone-cast] needs outside the game — cards you own from outside the game
    // Identity Echo: [needs:other] needs reveal until — a creature or planeswalker card onto the battlefield
    // Break Under Pressure: [needs:other] needs target player sacrifices — greatest mana value creature or planeswalker, by a target opponent
    // Flourishing Grapple: [needs:other] needs filter — a red or white creature or planeswalker
    // Grim Repriser: [needs:branch] needs condition — an opponent has been dealt noncombat damage this turn
    // Eye of Jace: [needs:other] needs condition — threshold checked only as the trigger resolves, after its surveil
    // Thalia, the Survivor: [needs:cost] needs tax — only opponents' noncreature spells cost {1} more
    // Danitha, Spear of Agony: [needs:other] needs trigger — you cast a spell that targets an opponent or their creature
    // Marwyn, the Clearcutter: [needs:cost] needs activation cost — sacrifice an artifact or land
    // Fblthp, Knows the Way: [needs:count] needs domain power — power equal to your basic land types (also X basics with different names)
    // Way of the Paradox: [needs:other] needs trigger — whenever you activate a loyalty ability
    // Surgical Precision: [needs:other] needs filter — a creature with toughness 4 or greater
    // Inside Information: [needs:cost] needs cast for life — play the exiled cards, paying life equal to mana value
    // An Unexpected Party // At the Door: [needs:zone-cast] needs adventure with X — the engine casts an Adventure half without an X
    // Rhovanion Rampager: [needs:choice] needs amass Army choice (engine picks first Army)
    // The Misty Mountains Cold: [needs:branch] needs sacrifice this, if you do — the Dragon only if the Saga was sacrificed
    // Dwalin, Weaponmaster: [needs:counters] needs hone counters — +1/+0 to the equipped creature for each
    // Great Ugly-Looking Goblin // Clap! Snap!: [needs:choice] needs amass Army choice (engine picks first Army)
    // Misty Mountains Raider: [needs:choice] needs amass Army choice (engine picks first Army)
    // The Chief Warg: [needs:other] needs trigger-only condition — "whenever you attack while you control" isn't checked again on resolution
    // Captain America, Super-Soldier: [needs:counters] needs shield counters — enters with one, and hexproof while it has one
    // Doctor Doom: [needs:other] indestructible as long as you control an artifact creature or a Plan, no such static condition (the Doombot token exists now)
    // Iron Man Armor: [needs:count] needs animate self — a 0/0 Construct Hero with flying and +1/+1 for each artifact you control
    // Loki, God of Mischief: [needs:other] needs trigger — a player or permanent becomes the target of an ability you control
    // Elektra, Daughter of the Hand: [needs:cost] needs sneak for creatures — entering tapped and attacking
    // The Astonishing Ant-Man: [needs:cost] needs activation cost — remove any number of +1/+1 counters
    // Scientist Supreme of A.I.M.: [needs:other] needs filter — an ability from an artifact source
    // Worlds Within Worlds: [needs:other] needs each player puts creatures — any number from hand, then the exiled cards to hands
    // Gleaming Bastion: [needs:branch] needs land condition — entered this turn or you control a basic land
    // Mockingbird, Ace Agent: [needs:other] needs trigger — you cast a spell that targets a creature you control
    // Attuma, Atlantean Warlord: [needs:other] needs trigger — Merfolk attack a player (once for each player, not planeswalkers)
    // Rewrite History: [needs:other] needs trigger — one or more creatures you control become tapped
    // Grim Reaper, Lethal Legionnaire: [needs:counters] needs finality counter — on a creature returned attacking
    // Whiplash, Vengeful Engineer: [needs:count] needs count — Equipment attached to the source
    // Loki Laufeyson: [needs:cost] needs power-up — an ability activated once, cheaper the turn it entered
    // Hellcat, Undying Vigilante: [needs:other] needs return without abilities — returns with a counter, loses all abilities, gains haste
    // She-Hulk, Jade Defender: [needs:cost] needs power-up — an ability activated once, cheaper the turn it entered
    // Spider-Man, To the Rescue: [needs:other] needs filter — a nonattacking creature
    // Villainous Hideout: [needs:other] needs connive target — target Villain connives
    // Aerial Doombot: [needs:cost] needs power-up — an ability activated once, cheaper the turn it entered
    // HULK SMASH!: [needs:cost] needs teamwork — tapping creatures with total power 4 as a cost
    // Vision of Love: [needs:choice] needs choice — sacrifice an artifact or discard a card
    // Powerful Broker: [needs:counters] needs another counter of each kind — on a target permanent or player
    // Test of Priorities: [needs:choice] needs surveil order choice
    // Rogue Artificial Intelligence: [needs:choice] needs surveil order choice
    // A.I.M. Synthoids: [needs:choice] needs surveil order choice
    for name in bolt_cards::scripts::W3_S8_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn t(id: ObjId) -> Vec<Target> {
    vec![Target::Object(id)]
}

/// Attacks the opponent with `attackers`, unblocked, answering with `f`, up to Main2.
fn attack_with(g: &mut Game, attackers: &[ObjId], f: impl Fn(&Game) -> Action) {
    let go = |g: &mut Game| {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    };
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        go(g);
    }
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        go(g);
    }
}

/// Casts mode `m` of `card`.
fn cast_mode(g: &mut Game, card: ObjId, m: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastModal(card, m));
    run(g, f);
}

/// Seat 0 kills `victim` with a Murder.
fn murder(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
}

/// A modal trigger's mode `m`, then the targets, else the first action.
fn mode_then(m: u8, want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(m)) {
            Action::Mode(m)
        } else {
            p(g)
        }
    }
}

#[test]
fn antagonist_incorporator_pays_one_for_a_borg_for_each_artifact_creature() {
    for pay in [true, false] {
        let mut g = game2();
        let a = put(&mut g, 0, "Antagonist Incorporator");
        let m = put(&mut g, 0, "Memnite");
        let b = put(&mut g, 0, "Grizzly Bears");
        attack_with(&mut g, &[a, m, b], if pay { yes_or_first } else { no_or_first });
        assert_eq!(
            tokens(&g, 0, "Borg").len(),
            if pay { 2 } else { 0 },
            "not the Bears"
        );
    }
}

#[test]
fn grand_nagus_zek_grows_with_treasures_and_makes_one_a_turn() {
    let mut g = game2();
    let z = put(&mut g, 0, "Grand Nagus Zek");
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    assert_eq!((g.power(z), g.toughness(z)), (1, 1));
    murder(&mut g, a);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert_eq!((g.power(z), g.toughness(z)), (2, 2));
    murder(&mut g, b);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "once each turn");
}

#[test]
fn uss_discovery_discovers_on_entering_and_attacking() {
    let mut g = game2();
    let bears = top(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "U.S.S. Discovery, at Black Alert");
    cast_with(&mut g, s, yes_or_first);
    assert_ne!(g.obj(bears).zone, Zone::Library, "discovered");
    let mut g = game2();
    let s = put(&mut g, 0, "U.S.S. Discovery, at Black Alert");
    assert!(!g.types_of(s).creature);
    g.objects[s.0 as usize].kind_counters = 6;
    assert!(g.types_of(s).creature && g.keywords(s).has(Keywords::FLYING));
    let bears = top(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[s], yes_or_first);
    assert_ne!(g.obj(bears).zone, Zone::Library, "discovered");
}

#[test]
fn commander_raffi_musiker_exiles_and_gains_or_investigates_and_loses() {
    let mut g = game2();
    let card = graveyard(&mut g, 1, "Grizzly Bears");
    let r = hand(&mut g, 0, "Commander Raffi Musiker");
    cast_with(&mut g, r, mode_then(0, t(card)));
    assert_eq!(g.obj(card).zone, Zone::Exile);
    assert_eq!(life(&g)[0], 42);
    let mut g = game2();
    let r = hand(&mut g, 0, "Commander Raffi Musiker");
    cast_with(&mut g, r, mode_then(0, vec![]));
    assert_eq!(life(&g)[0], 42, "no card to exile");
    let mut g = game2();
    let r = hand(&mut g, 0, "Commander Raffi Musiker");
    cast_with(&mut g, r, mode_then(1, vec![]));
    assert_eq!((life(&g)[0], tokens(&g, 0, "Clue").len()), (38, 1));
}

#[test]
fn resistance_is_futile_destroys_nonartifacts_and_returns_small_artifact_creatures() {
    let mut g = game2();
    let m = put(&mut g, 1, "Memnite");
    let (b, b2) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Resistance Is Futile");
    act(&mut g, Action::CastModal(c, 0));
    let o = object_targets(&g);
    assert!(o.contains(&b) && o.contains(&b2) && !o.contains(&m));
    run(&mut g, pick(t(b)));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    let mut g = game2();
    let m = graveyard(&mut g, 0, "Memnite");
    let thopter = graveyard(&mut g, 0, "Ornithopter");
    let not: Vec<ObjId> = ["Solemn Simulacrum", "Grizzly Bears", "Sol Ring"]
        .into_iter()
        .map(|n| graveyard(&mut g, 0, n))
        .collect();
    let theirs = graveyard(&mut g, 1, "Memnite");
    let c = hand(&mut g, 0, "Resistance Is Futile");
    act(&mut g, Action::CastModal(c, 1));
    let o = object_targets(&g);
    assert!(o.contains(&m) && o.contains(&thopter) && !o.contains(&theirs));
    assert!(not.iter().all(|x| !o.contains(x)));
    run(&mut g, pick(t(m)));
    assert_eq!(g.obj(m).zone, Zone::Battlefield);
}

#[test]
fn red_alert_pumps_and_costs_two_less_while_attacked() {
    let mut g = game2();
    let (b, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Red Alert!");
    cast_with(&mut g, c, first);
    assert_eq!((g.power(b), g.toughness(b), g.power(theirs)), (4, 2, 2));
    // One Mountain: castable only while a creature attacks you.
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Mountain");
    let c = hand(&mut g, 0, "Red Alert!");
    assert!(!g.legal_actions().contains(&Action::Cast(c)));
    let a = put(&mut g, 1, "Grizzly Bears");
    g.start_turn(4, 1);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::FinishAttacks);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    assert!(g.legal_actions().contains(&Action::Cast(c)));
}

#[test]
fn phlox_draws_only_for_creatures_with_counters() {
    let mut g = game2();
    put(&mut g, 0, "Phlox, Unorthodox Doctor");
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    g.objects[a.0 as usize].counters = 1;
    let n = hand_len(&g, 0);
    attack_with(&mut g, &[a, b], first);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn isolinear_processor_casts_artifacts_only_and_loots() {
    let mut g = game_with(2, 0);
    let p = put(&mut g, 0, "Isolinear Processor");
    let ring = hand(&mut g, 0, "Sol Ring");
    assert!(g.legal_actions().contains(&Action::Cast(ring)));
    put(&mut g, 0, "Forest");
    let b = hand(&mut g, 0, "Grizzly Bears");
    assert!(
        !g.legal_actions().contains(&Action::Cast(b)),
        "not for a creature spell"
    );
    put(&mut g, 0, "Forest");
    assert!(g.legal_actions().contains(&Action::Cast(b)));
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(p, 0));
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), g.players[0].graveyard.len()), (n, 1));
}

#[test]
fn cloistered_telepath_loots() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cloistered Telepath");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!((hand_len(&g, 0), g.players[0].graveyard.len()), (n - 1, 1));
}

#[test]
fn battle_scarred_survivalist_grows_once_a_turn() {
    let mut g = game2();
    let s = put(&mut g, 0, "Battle-Scarred Survivalist");
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    murder(&mut g, a);
    assert_eq!(counters(&g, s), 1);
    murder(&mut g, b);
    assert_eq!(counters(&g, s), 1, "once each turn");
}

#[test]
fn starfleet_security_investigates_only_on_your_turn() {
    let mut g = game2();
    let s = put(&mut g, 0, "Starfleet Security");
    murder(&mut g, s);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    let mut g = game2();
    let s = put(&mut g, 0, "Starfleet Security");
    turn_of(&mut g, 4, 1);
    let m = hand(&mut g, 1, "Murder");
    cast_with(&mut g, m, pick(t(s)));
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Clue").len(), 0);
}

#[test]
fn class_f_shuttlecraft_taps_for_any_color_and_stations_at_6() {
    let mut g = game_with(2, 0);
    let c = put(&mut g, 0, "Class-F Shuttlecraft");
    let elves = hand(&mut g, 0, "Llanowar Elves");
    assert!(g.legal_actions().contains(&Action::Cast(elves)));
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(c, 0, b));
    settle(&mut g);
    assert_eq!(g.obj(c).kind_counters, 2);
    assert!(!g.types_of(c).creature);
    g.objects[c.0 as usize].kind_counters = 6;
    assert!(g.types_of(c).creature);
    assert!(g.keywords(c).has(Keywords::FLYING) && g.keywords(c).has(Keywords::VIGILANCE));
}

#[test]
fn ferenginar_enters_tapped_and_gains_one() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Ferenginar");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert_eq!(life(&g)[0], 41);
    let mana = g.def_of(l).mana.expect("mana");
    assert_eq!(mana.colors, [false, false, true, false, true]);
}

#[test]
fn simulacrum_shaper_may_fetch_a_basic_and_draws_when_it_dies() {
    for yes in [true, false] {
        let mut g = game2();
        let s = hand(&mut g, 0, "Simulacrum Shaper");
        let old = named(&g, 0, "Plains");
        cast_with(&mut g, s, if yes { yes_or_first } else { no_or_first });
        let new: Vec<ObjId> = named(&g, 0, "Plains")
            .into_iter()
            .filter(|x| !old.contains(x))
            .collect();
        assert_eq!(new.len(), yes as usize);
        assert!(new.iter().all(|&l| g.obj(l).tapped));
        let h = hand_len(&g, 0);
        murder(&mut g, s);
        assert_eq!(hand_len(&g, 0), h + 1);
    }
}

#[test]
fn stinging_vitriol_burns_and_takes_a_nonland_card() {
    let mut g = game2();
    let (land, bears) = (hand(&mut g, 1, "Forest"), hand(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Stinging Vitriol");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![40, 38]);
    assert_eq!(
        (g.obj(land).zone, g.obj(bears).zone),
        (Zone::Hand, Zone::Graveyard)
    );
}

#[test]
fn lyra_grows_each_angel_on_life_gain() {
    let mut g = game2();
    let l = put(&mut g, 0, "Lyra, Archangel of Dawn");
    let (a, b) = (put(&mut g, 0, "Serra Angel"), put(&mut g, 0, "Grizzly Bears"));
    let theirs = put(&mut g, 1, "Serra Angel");
    let land = hand(&mut g, 0, "Ferenginar");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!([l, a, b, theirs].map(|x| counters(&g, x)), [1, 1, 0, 0]);
}

#[test]
fn karn_stops_enters_triggers_of_artifacts_and_creatures_but_not_lands() {
    let mut g = game2();
    put(&mut g, 0, "Karn, Argent Defender");
    let v = hand(&mut g, 0, "Elvish Visionary");
    let n = hand_len(&g, 0);
    cast_with(&mut g, v, first);
    assert_eq!(hand_len(&g, 0), n - 1, "no draw");
    let land = hand(&mut g, 0, "Ferenginar");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!(life(&g)[0], 41, "a land's trigger still works");
}

#[test]
fn stingerquill_voxmancer_is_prepared_at_your_upkeep_only() {
    let mut g = game2();
    let v = put(&mut g, 0, "Stingerquill Voxmancer // Vicious Verse");
    turn_of(&mut g, 4, 1);
    assert!(!g.is_prepared(v), "not at the opponent's upkeep");
    turn_of(&mut g, 5, 0);
    assert!(g.is_prepared(v));
    act(&mut g, Action::CastOmen(v));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 39]);
    assert!(!g.is_prepared(v));
    assert_eq!(g.obj(v).zone, Zone::Battlefield);
}

#[test]
fn hapatra_stuns_up_to_one_creature_for_each_opponent_and_untaps() {
    let mut g = multi(4);
    let c: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let second = put(&mut g, 1, "Grizzly Bears");
    let h = hand(&mut g, 0, "Hapatra, the Desert Frost");
    cast_with(
        &mut g,
        h,
        pick(c.iter().skip(1).map(|&x| Target::Object(x)).collect()),
    );
    for p in 1..4 {
        let o = &g.objects[c[p].0 as usize];
        assert!(o.tapped && o.stun == 1, "seat {p}");
    }
    assert!(!g.obj(c[0]).tapped && !g.obj(second).tapped);
    g.objects[c[0].0 as usize].tapped = true;
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, pick(t(c[0])));
    assert!(!g.obj(c[0]).tapped);
}

#[test]
fn blossom_blessed_angel_enters_prepared_with_seed_suture() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Blossom-Blessed Angel // Seed Suture");
    cast_with(&mut g, a, first);
    assert!(g.is_prepared(a));
    act(&mut g, Action::CastOmen(a));
    run(&mut g, pick(t(b)));
    assert_eq!((counters(&g, b), life(&g)[0]), (1, 41));
    assert!(!g.is_prepared(a) && g.obj(a).zone == Zone::Battlefield);
}

#[test]
fn last_gasp_shrinks_by_three() {
    let mut g = game2();
    let a = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Last Gasp");
    cast_with(&mut g, c, pick(t(a)));
    assert_eq!((g.power(a), g.toughness(a)), (1, 1));
}

#[test]
fn artifist_acumen_grants_first_strike_and_draws() {
    let mut g = game2();
    let (b, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Artifist Acumen");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert!(g.keywords(b).has(Keywords::FIRST_STRIKE) && !g.keywords(theirs).has(Keywords::FIRST_STRIKE));
    assert_eq!(hand_len(&g, 0), n, "-1 cast, +1 drawn");
}

#[test]
fn skilled_battlecarver_strikes_first_on_your_turn_and_pumps() {
    let mut g = game2();
    let s = put(&mut g, 0, "Skilled Battlecarver");
    assert!(g.keywords(s).has(Keywords::FIRST_STRIKE));
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!((g.power(s), g.toughness(s)), (3, 1));
    // Played through to the opponent's turn: the pump has worn off too.
    advance(&mut g, |g| {
        g.step == Step::Upkeep && g.pending == Pending::Priority(1)
    });
    assert!(!g.keywords(s).has(Keywords::FIRST_STRIKE));
    assert_eq!(g.power(s), 2);
}

#[test]
fn something_worth_saving_mills_four_and_may_take_a_permanent_card() {
    for take in [true, false] {
        let mut g = game2();
        let bears = top(&mut g, 0, "Grizzly Bears");
        let shock = top(&mut g, 0, "Shock");
        let c = hand(&mut g, 0, "Something Worth Saving");
        let n = hand_len(&g, 0);
        cast_with(&mut g, c, |g| {
            let l = g.legal_actions();
            assert!(!l.contains(&Action::Pick(shock)), "not a permanent card");
            if take && l.contains(&Action::Pick(bears)) {
                Action::Pick(bears)
            } else {
                *l.iter().find(|a| !matches!(a, Action::Pick(_))).unwrap()
            }
        });
        assert_eq!(g.obj(bears).zone == Zone::Hand, take);
        assert_eq!(g.obj(shock).zone, Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), n - 1 + take as usize);
        assert_eq!(
            g.players[0].graveyard.len(),
            5 - take as usize,
            "four milled and the spell"
        );
        assert_eq!(life(&g)[0], 41);
    }
}

#[test]
fn keeper_of_the_quiet_hour_empowers_jace_two() {
    let mut g = game2();
    for loyalty in [2, 4] {
        let k = hand(&mut g, 0, "Keeper of the Quiet Hour");
        cast_with(&mut g, k, first);
        let j: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
        assert_eq!(j.len(), 1);
        assert!(g.types_of(j[0]).planeswalker && g.has_subtype(j[0], "Jace"));
        assert_eq!(g.obj(j[0]).loyalty, loyalty);
    }
}

#[test]
fn ravenhill_flock_grows_for_each_card_you_draw() {
    let mut g = game2();
    let r = put(&mut g, 0, "Ravenhill Flock");
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!(counters(&g, r), 2);
}

#[test]
fn old_thrush_gains_two_and_may_put_a_basic_on_top() {
    for yes in [true, false] {
        let mut g = game2();
        let f = top(&mut g, 0, "Forest");
        let o = top(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Old Thrush");
        cast_with(&mut g, c, |g| {
            if g.legal_actions().contains(&Action::Pick(f)) {
                Action::Pick(f)
            } else if yes {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(life(&g)[0], 42);
        let last = *g.players[0].library.last().unwrap();
        assert_eq!(last, if yes { f } else { o });
    }
}

#[test]
fn thorins_last_stand_pumps_or_destroys_and_gains() {
    let mut g = game2();
    let (b, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Thorin's Last Stand");
    cast_mode(&mut g, c, 0, first);
    assert_eq!((g.power(b), g.toughness(b), g.power(theirs)), (4, 3, 2));
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Thorin's Last Stand");
    cast_mode(&mut g, c, 1, pick(t(ring)));
    assert_eq!((g.obj(ring).zone, life(&g)[0]), (Zone::Graveyard, 42));
}

#[test]
fn crude_bent_blade_edicts_the_target_opponent_and_equips() {
    let mut g = multi(3);
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 2, "Grizzly Bears"));
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Crude Bent Blade");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(
        (g.obj(a).zone, g.obj(b).zone),
        (Zone::Battlefield, Zone::Graveyard)
    );
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(t(mine)));
    assert_eq!((g.power(mine), g.toughness(mine)), (4, 3));
}

#[test]
fn stony_voiced_goblins_make_each_opponent_discard() {
    let mut g = multi(3);
    for p in 0..3 {
        hand(&mut g, p, "Forest");
        hand(&mut g, p, "Grizzly Bears");
    }
    let before = [0, 1, 2].map(|p| hand_len(&g, p));
    let c = hand(&mut g, 0, "Stony-Voiced Goblins");
    cast_with(&mut g, c, first);
    let after = [0, 1, 2].map(|p| hand_len(&g, p));
    assert_eq!(after, [before[0], before[1] - 1, before[2] - 1]);
}

#[test]
fn smaug_the_great_calamity_spews_flame_from_an_adventure() {
    let mut g = game2();
    let a = put(&mut g, 1, "Serra Angel");
    let s = hand(&mut g, 0, "Smaug, the Great Calamity // Spew Flame");
    act(&mut g, Action::CastOmen(s));
    run(&mut g, pick(t(a)));
    assert_eq!((g.obj(a).zone, g.obj(s).zone), (Zone::Graveyard, Zone::Exile));
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Cast(s));
    settle(&mut g);
    assert_eq!(g.obj(s).zone, Zone::Battlefield);
    assert!(g.keywords(s).has(Keywords::FLYING));
}

#[test]
fn epic_fight_doubles_fights_or_both_with_the_same_creature() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Epic Fight");
    cast_mode(&mut g, c, 0, pick(t(b)));
    assert_eq!((g.power(b), g.toughness(b)), (4, 4));
    let mut g = game2();
    let (b, a) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Llanowar Elves"));
    let c = hand(&mut g, 0, "Epic Fight");
    cast_mode(&mut g, c, 1, pick(vec![Target::Object(b), Target::Object(a)]));
    assert_eq!(
        (g.obj(b).zone, g.obj(a).zone),
        (Zone::Battlefield, Zone::Graveyard)
    );
    // Both: the doubled creature may be the one that fights (a 4/4 beats a 3/3).
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let a = put(&mut g, 1, "Grizzly Bears");
    g.objects[a.0 as usize].counters = 1;
    let c = hand(&mut g, 0, "Epic Fight");
    cast_mode(&mut g, c, 2, pick(vec![Target::Object(b), Target::Object(a)]));
    assert_eq!(
        (g.obj(b).zone, g.obj(a).zone),
        (Zone::Battlefield, Zone::Graveyard)
    );
    assert_eq!((g.power(b), g.toughness(b), g.power(other)), (4, 4, 2));
    assert_eq!(g.obj(other).zone, Zone::Battlefield);
}

#[test]
fn kree_commandos_has_prowess() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kree Commandos");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!((g.power(k), g.toughness(k)), (2, 1), "a creature spell");
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!((g.power(k), g.toughness(k)), (3, 2));
}

#[test]
fn giant_sized_flying_ant_taps_or_untaps_a_nonland_permanent() {
    for (mode, start) in [(0, false), (1, true)] {
        let mut g = game2();
        let ring = put(&mut g, 1, "Sol Ring");
        g.objects[ring.0 as usize].tapped = start;
        let a = hand(&mut g, 0, "Giant-Sized Flying Ant");
        cast_with(&mut g, a, |g| {
            assert!(object_targets(g).iter().all(|&x| !g.types_of(x).land));
            mode_then(mode, t(ring))(g)
        });
        assert_eq!(g.obj(ring).tapped, !start);
    }
}

#[test]
fn decoy_ploy_returns_a_villain_a_hero_or_both() {
    for (m, back) in [(0, [true, false]), (1, [false, true]), (2, [true, true])] {
        let mut g = game2();
        let v = graveyard(&mut g, 0, "Kree Commandos");
        let h = graveyard(&mut g, 0, "Hellcat, Undying Vigilante");
        let b = graveyard(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Decoy Ploy");
        cast_mode(&mut g, c, m, first);
        assert_eq!([v, h].map(|x| g.obj(x).zone == Zone::Hand), back, "mode {m}");
        assert_eq!(g.obj(b).zone, Zone::Graveyard);
    }
}

#[test]
fn roxxon_brutes_grows_a_creature_on_the_second_draw_and_landcycles() {
    let mut g = game2();
    put(&mut g, 0, "Roxxon Brutes");
    let b = put(&mut g, 0, "Grizzly Bears");
    // A first draw doesn't trigger it, a second does.
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(counters(&g, b), 0, "the draw step's card is the first");
    for grown in [1, 1] {
        let v = hand(&mut g, 0, "Elvish Visionary");
        cast_with(&mut g, v, pick(t(b)));
        assert_eq!(counters(&g, b), grown, "only the second card");
    }
    let r = hand(&mut g, 0, "Roxxon Brutes");
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!((g.obj(r).zone, hand_len(&g, 0)), (Zone::Graveyard, n));
}

#[test]
fn genesis_effect_burns_a_creature_and_trades_your_land_for_a_planet() {
    let mut g = game2();
    let (a, bears) = (put(&mut g, 1, "Serra Angel"), put(&mut g, 1, "Grizzly Bears"));
    let (mine, theirs) = (named(&g, 0, "Plains"), named(&g, 1, "Plains"));
    let c = hand(&mut g, 0, "Genesis Effect");
    act(&mut g, Action::Cast(c));
    assert!(object_targets(&g).contains(&bears));
    act(&mut g, Action::Target(Target::Object(a)));
    let lands = object_targets(&g);
    assert!(
        lands.contains(&mine[0]) && !lands.contains(&theirs[0]),
        "a land you control"
    );
    run(&mut g, pick(t(mine[0])));
    assert_eq!([a, mine[0]].map(|x| g.obj(x).zone), [Zone::Graveyard; 2]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    let planet = tokens(&g, 0, "New Planet");
    assert_eq!(planet.len(), 1);
    assert!(g.obj(planet[0]).tapped && g.types_of(planet[0]).land && g.has_subtype(planet[0], "Planet"));
    assert_eq!(g.def_of(planet[0]).mana.expect("mana").colors, [true; 5]);
    // Six damage, not destruction: a 7/7 lives, and the land still goes.
    let mut g = game2();
    let big = put(&mut g, 1, "Serra Angel");
    g.objects[big.0 as usize].counters = 3; // 7/7
    let land = named(&g, 0, "Island")[0];
    let c = hand(&mut g, 0, "Genesis Effect");
    cast_with(&mut g, c, pick(vec![Target::Object(big), Target::Object(land)]));
    assert_eq!(
        (g.obj(big).zone, g.obj(land).zone),
        (Zone::Battlefield, Zone::Graveyard)
    );
    assert_eq!(tokens(&g, 0, "New Planet").len(), 1);
}

#[test]
fn way_of_the_deathbringer_makes_jace_who_may_trade_a_creature_for_a_beast() {
    for (loyalty, sacrifice) in [(5, true), (5, false), (2, true)] {
        let mut g = game2();
        let w = hand(&mut g, 0, "Way of the Deathbringer");
        cast_with(&mut g, w, first);
        let j = g.permanents(0).find(|&x| g.is_token(x)).expect("Jace");
        assert!(g.types_of(j).planeswalker && g.has_subtype(j, "Jace"));
        assert_eq!(g.obj(j).loyalty, 5);
        g.objects[j.0 as usize].loyalty = loyalty;
        let (b, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
        // Jace's own two abilities, then the granted one.
        assert!(!g.legal_actions().contains(&Action::Loyalty(j, 3)));
        act(&mut g, Action::Loyalty(j, 2));
        assert_eq!(g.obj(j).loyalty, loyalty - 2);
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if sacrifice {
                *l.iter().find(|&&a| a != Action::No).expect("a creature")
            } else {
                assert!(l.contains(&Action::No), "you may");
                Action::No
            }
        });
        assert_eq!(g.obj(b).zone == Zone::Graveyard, sacrifice);
        assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
        let beast = tokens(&g, 0, "Beast");
        assert_eq!(beast.len(), sacrifice as usize);
        for x in beast {
            assert_eq!((g.power(x), g.toughness(x)), (4, 4));
            assert!(g.keywords(x).has(Keywords::TRAMPLE));
            assert_eq!(g.colors_of(x), [false, false, false, false, true]);
        }
    }
    // With no creature there's nothing to sacrifice, so no Beast.
    let mut g = game2();
    let w = hand(&mut g, 0, "Way of the Deathbringer");
    cast_with(&mut g, w, first);
    let j = g.permanents(0).find(|&x| g.is_token(x)).expect("Jace");
    act(&mut g, Action::Loyalty(j, 2));
    run(&mut g, yes_or_first);
    assert_eq!((g.obj(j).loyalty, tokens(&g, 0, "Beast").len()), (3, 0));
}

#[test]
fn way_of_the_deathbringer_gives_the_ability_to_your_planeswalkers_only() {
    let mut g = game2();
    put(&mut g, 0, "Way of the Deathbringer");
    let mine = put(&mut g, 0, "Ugin, the Spirit Dragon"); // three loyalty abilities of its own
    let theirs = put(&mut g, 1, "Ugin, the Spirit Dragon");
    g.objects[mine.0 as usize].loyalty = 7;
    g.objects[theirs.0 as usize].loyalty = 7;
    assert!(g.legal_actions().contains(&Action::Loyalty(mine, 3)));
    turn_of(&mut g, 4, 1);
    assert!(g.legal_actions().contains(&Action::Loyalty(theirs, 0)));
    assert!(!g.legal_actions().contains(&Action::Loyalty(theirs, 3)));
}

#[test]
fn black_panther_answers_another_nontoken_hero_with_a_soldier_or_a_pump() {
    for m in [0, 1] {
        let mut g = game2();
        let p = hand(&mut g, 0, "Black Panther, Vanguard");
        cast_with(&mut g, p, first);
        assert!(tokens(&g, 0, "Soldier").is_empty(), "another Hero, not itself");
        assert_eq!(g.power(p), 4);
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let b = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, b, mode_then(m, vec![]));
        assert_eq!((tokens(&g, 0, "Soldier").len(), g.power(p)), (0, 4), "not a Hero");
        let v = hand(&mut g, 0, "Agent Venom");
        cast_with(&mut g, v, mode_then(m, vec![]));
        let soldiers = tokens(&g, 0, "Soldier");
        assert_eq!(soldiers.len(), 1 - m as usize);
        for &x in &soldiers {
            assert_eq!((g.power(x), g.toughness(x)), (1, 1));
            assert_eq!(g.colors_of(x), [true, false, false, false, false]);
        }
        let up = m as i32;
        let pt = [p, b, v, theirs].map(|x| (g.power(x), g.toughness(x)));
        assert_eq!(pt, [(4 + up, 4 + up), (2 + up, 2 + up), (2 + up, 3 + up), (2, 2)]);
    }
}

#[test]
fn black_panther_ignores_token_heroes_and_opponents_heroes() {
    let mut g = game2();
    put(&mut g, 0, "Black Panther, Vanguard");
    let theirs = put(&mut g, 1, "Agent Venom");
    let r = hand(&mut g, 0, "Rite of Replication");
    cast_with(&mut g, r, pick(t(theirs)));
    assert_eq!(tokens(&g, 0, "Agent Venom").len(), 1);
    assert!(tokens(&g, 0, "Soldier").is_empty(), "a token Hero");
    let mut g = game2();
    put(&mut g, 0, "Black Panther, Vanguard");
    turn_of(&mut g, 4, 1);
    let v = hand(&mut g, 1, "Agent Venom");
    cast_with(&mut g, v, first);
    assert_eq!(g.obj(v).zone, Zone::Battlefield);
    assert!(
        (0..2).all(|p| tokens(&g, p, "Soldier").is_empty()),
        "an opponent's Hero"
    );
}

/// "Target" twice without "another": one land creature may be both targets (CR 115.3).
#[test]
fn genesis_effect_takes_one_land_creature_for_both_targets() {
    let mut g = game2();
    let arbor = put(&mut g, 0, "Dryad Arbor");
    let c = hand(&mut g, 0, "Genesis Effect");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(arbor)));
    assert!(object_targets(&g).contains(&arbor), "offered for the land too");
    act(&mut g, Action::Target(Target::Object(arbor)));
    settle(&mut g);
    assert_eq!(g.obj(arbor).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "New Planet").len(), 1);
}
