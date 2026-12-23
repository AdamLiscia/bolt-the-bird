//! Cards push 3, Standard lane S6. Scripts in src/scripts/w3_s6.rs. Helpers copied from tests/w2_l8.rs.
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
fn every_lane_w3_s6_card_is_supported() {
    // Parked, one line per card:
    // Mr. Spock, Science Officer: needs draw replacement — every draw doubled (the engine's skips the first draw of each draw step)
    // Infinite Diversity: needs copy a card and cast the copies — X copies by creature types among non-Borg creatures
    // Peace in Our Time: needs may-draw then can't attack — each player's combat, with peace counters and a win at twelve
    // Lt. Cmdr. Geordi La Forge: needs counter doubling — charge counters on artifacts
    // Elim Garak, Simple Tailor: needs face a dilemma — no trigger for choosing modes
    // Brazen Bluff: needs exile-your-spell choice — the spell's controller may exile it, else a free noncreature cast from hand
    // Worf, Intelligence Contractor: needs added creature type until end of turn — "become Warriors in addition" on targets
    // MACO Strike Team: needs becomes-target trigger for permanents only — the engine's also fires for creature spells
    // The Inner Light: needs greatest-power amount — gain life equal to it
    // The Holodeck: needs play from outside the game — a permanent card, or from the graveyard, once each turn
    // 70,000 Light-Years from Home: needs controller's basic to hand — exile, then that player may search to hand
    // Cloak and Phaser: needs token — 2/2 black Romulan
    // Jett Reno, Problem Solver: needs face a dilemma — no trigger for choosing modes
    // In the Pale Moonlight: needs token — 2/2 black Romulan
    // Beckett Mariner, Impetuous Ensign: needs promotion counters — then-if three or more, remove them and deal damage
    // Species 8472: needs strange new worlds — life per differently named land; also can't be targeted by abilities of artifact sources
    // Lore, Positronic Provocateur: needs surveil order choice
    // Zero, Incorporeal Sensate: needs exile from hand, owner may play it — with a {2} tax
    // Pattern Buffer Preservation: needs beam me up — cast from the graveyard by returning a creature
    // Dominion Supervisor: needs any-counter static scope — trample for creatures with any kind of counter (the engine's counts +1/+1)
    // Return to the Light Realms: needs mass return — all nonland permanent cards from your graveyard
    // Ajani Resolute: needs emblem — "Creatures you control get +2/+2."
    // Variable Chaser // Arc of Fortune: needs each player may discard their hand — then draw seven
    // Picard, Leading by Example: [needs:other] last-known power once the source has left (PumpBySourcePower)
    // Hungering Puppetbeast: [needs:choice] trample, hexproof or haste, chosen as it resolves
    // Solarium Sentry: needs opponent-casts trigger by mana value — 2 or less
    // Gideon's Memorial: needs restricted mana — any color, planeswalker spells only
    // Tam, the Possibility: needs planeswalker type count — proliferate X times, and planeswalker spells cost {1} less
    // Recursive Recruitment: [needs:count][needs:branch] if cast from a graveyard, counters for every three cards in your graveyard
    // Woodwork Prodigy // Soul Tether: [needs:branch] "if this creature isn't prepared" condition
    // Teyo, Diamondblade Mage: needs counter by card type — +1/+1 if a creature, loyalty if a planeswalker
    // Ruric Thar, Magecrusher: needs hasn't-dealt-combat-damage state — the engine tracks any damage
    // Compel Brutality: needs planeswalker damage source — damage equal to its loyalty
    // Whiplash Wordsmith // Vicious Verse: needs noncombat-damage-this-turn condition — static on an opponent having been dealt some
    // Bilbo, Thief in the Night: needs cast from graveyard on attack — artifact, instant or sorcery, with a not-from-hand cost cut
    // Roads Go Ever, Ever On: needs exile-then-to-hand saga — Plains exiled with it, and a delayed pump per Plains
    // Head of the Hunt: needs dies replacement with reflexive token — "when you do, create a 2/2 green Wolf"
    // Getaway Barrel: needs random creature from the top thirteen — reveal, put one onto the battlefield at random
    // Chief Warg's Company: needs can't attack unless — two or more other Wolves
    // Dáin, Lord of the Iron Hills: needs storied — enduring story isn't tracked
    // Master's Councillors: needs static per large graveyard — +2/+0 for each graveyard with seven or more cards
    // Bifur, Melodic Rider: needs storied — enduring story isn't tracked
    // Moment of Glory: needs cast-from-graveyard rider — a counter on each other creature you control
    // Goblin Plate Mail: needs amass Army choice (engine picks first Army)
    // Tony Stark // The Invincible Iron Man: needs attach on putting from hand — an Equipment put onto the battlefield attaches to him
    // The Coming of Galactus: needs token — Galactus, legendary 16/16 black Elder Alien, flying, trample, "Whenever Galactus attacks, destroy target land."
    // Super-Soldier Serum: needs legendary in addition from an Aura — and attaching any number of target Equipment
    // Construct a Cosmic Cube: [needs:other] "When you do" only if it was sacrificed (Effect::Reflexive follows Effect::SacrificeSource even when the enchantment has already left)
    // Quicksilver, Brash Blur: needs power-up — and the opening-hand start
    // Ares, God of War: needs attacking-creature-dies trigger — return that card to its owner's hand
    // Winter Soldier, Icy Assassin: needs finality counter — return himself with one, then may attach an Equipment
    // Dark Fortress: needs conditional mana — entered this turn, or you control a basic land
    // Invisible Woman, Sue Storm: needs put-counters trigger — on other Heroes; also token, 0/4 colorless Wall with defender
    // Kid Loki: needs put-counters-this-turn state — hexproof for those creatures
    // Swordsman, Sharp Scoundrel: needs attach target Equipment to target creature — and connive for an attacking equipped creature
    // Iron Fist, Living Weapon: needs granted activated ability — until end of turn, on casting at your creature
    // Wonder Man, Hollywood Hero: needs power-up — and its additional activation
    // Reptil, Dinomorpher: needs replaced creature types — becomes a Dinosaur Hero (Human goes away)
    // Ant-Man, Colony Commander: needs put-counters trigger — on any creature
    // Killmonger, Scourge of Wakanda: needs graveyard creature-count static — two or more creature cards
    // Helicarrier Strike: needs teamwork — tapping creatures as an optional cost
    // Hawkeye's Bow: needs becomes-tapped trigger for the equipped creature — the engine's watches the source
    // Knight of Wundagore: needs put-counters trigger — on another creature
    // Undercover Skrull: needs graveyard creature-count static — two or more creature cards, and all creature types
    // Informed Inkwright: needs token — 1/1 white and black Inkling with flying (and repartee)
    // Ark of Hunger: needs mill then may play that card — from the graveyard this turn
    // Great Hall of the Biblioplex: needs land becomes a creature with a trigger — for good, only if it isn't one
    // Harsh Annotation: needs token — 1/1 white and black Inkling with flying (the engine's is 2/1)
    // Campus Composer // Aqueous Aria: needs token — 3/3 blue and red Elemental with flying
    // Muse Seeker: needs opus — discard unless five or more mana was spent on that spell
    // Tablet of Discovery: needs mill then may play that card — from the graveyard this turn
    // Molten Note: needs mana-spent amount — damage equal to the mana spent to cast it
    // Scolding Administrator: needs repartee — casting an instant or sorcery that targets a creature
    // Procrastinate: needs X stun counters — twice X on the target
    // Imperious Inkmage: needs surveil order choice
    // Visionary's Dance: needs token — 3/3 blue and red Elemental with flying
    // Donatello, Mutant Mechanic: needs artifact becomes a 0/0 creature for good — and moving counters from a dying artifact
    // The Last Ronin: needs attacks-alone trigger — for any creature you control, this turn
    // Turncoat Kunoichi: needs sneak — a sneaked permanent entering tapped and attacking
    // Renet, Temporal Apprentice: needs mass bounce by entered this turn — each other nonland permanent
    // Mutagen Man, Living Ooze: [needs:cost] activated abilities of artifact tokens cost {1} less
    // General Traag, Heart of Stone: needs may sacrifice another artifact — then a reflexive target
    // Michelangelo, Mutant BFF: [needs:other] creatures with counters can't be blocked by more than one creature (the engine's is for the source only)
    // Go Ninja Go: needs greatest-power amount — damage equal to it
    // Leonardo, Big Brother: needs sneak — a sneaked permanent entering tapped and attacking
    // Michelangelo, Game Master: needs disappear — a permanent left the battlefield under your control this turn
    // Moonshadow: needs permanent-cards-to-graveyard trigger — from anywhere, once per batch
    // Gloom Ripper: needs Elf count amount — battlefield plus graveyard, on both targets
    // Sapling Nursery: needs indestructible for Treefolk and Forests — permanents by subtype, until end of turn
    // Grub's Command: needs milled cards to hand — each Goblin card among the five
    // Thoughtweft Imbuer: needs attacks-alone trigger — for any creature you control
    // Vibrance: [needs:cost] colours-spent choice — castable only from a single-colour pool, so {R}{R}{G}{G} can't be paid to get both effects
    for name in bolt_cards::scripts::W3_S6_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Passes to this turn's declare attackers, attacks with `who`, and finishes the declaration.
fn attack(g: &mut Game, who: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    for &x in who {
        act(g, Action::Attack(x));
    }
    act(g, Action::FinishAttacks);
}

/// Casts a modal spell in mode `m`.
fn modal(g: &mut Game, card: ObjId, m: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastModal(card, m));
    run(g, f);
}

/// Kills `x` with a Lightning Bolt from `p`.
fn bolt(g: &mut Game, p: usize, x: ObjId) {
    let b = hand(g, p, "Lightning Bolt");
    cast_with(g, b, pick(vec![Target::Object(x)]));
}

fn activate(g: &mut Game, x: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(x, n));
    run(g, f);
}

fn last(g: &Game) -> Action {
    *g.legal_actions().last().expect("a legal action")
}

#[test]
fn crystalline_entity_destroys_nonartifact_creatures_only_if_cast() {
    let mut g = game2();
    let (b, m) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Memnite"));
    put(&mut g, 1, "Crystalline Entity");
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Battlefield, "not cast");
    let c = hand(&mut g, 0, "Crystalline Entity");
    cast_with(&mut g, c, first);
    assert_eq!((zone(&g, b), zone(&g, m)), (Zone::Graveyard, Zone::Battlefield));
    assert_eq!(zone(&g, c), Zone::Battlefield);
}

#[test]
fn blastoneuron_copies_a_small_creature_card_and_drains() {
    let mut g = game2();
    let (b, big) = (
        graveyard(&mut g, 0, "Grizzly Bears"),
        graveyard(&mut g, 0, "Serra Angel"),
    );
    let c = hand(&mut g, 0, "Blastoneuron");
    act(&mut g, Action::Cast(c));
    let mut offered = vec![];
    run(&mut g, |g| {
        offered.extend(object_targets(g));
        first(g)
    });
    assert!(!offered.contains(&big), "mana value 5");
    assert_eq!(zone(&g, b), Zone::Exile);
    let t = tokens(&g, 0, "Grizzly Bears");
    assert_eq!(t.len(), 1);
    assert!(g.keywords(t[0]).has(Keywords::HASTE));
    assert_eq!(life(&g), vec![41, 39], "a card left your graveyard");
    advance(&mut g, |g| g.turn == 4);
    assert!(
        tokens(&g, 0, "Grizzly Bears").is_empty(),
        "sacrificed at the end step"
    );
}

#[test]
fn the_naked_time_fetches_a_mountain_then_grows_new_creatures_then_eats_a_land() {
    let mut g = game2();
    let m = g.add_card(0, cid("Mountain"), Zone::Library);
    let s = hand(&mut g, 0, "The Naked Time");
    cast_with(&mut g, s, yes_or_first);
    assert_eq!(zone(&g, m), Zone::Battlefield);
    assert!(g.obj(m).tapped);
    let before = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, before, first);
    assert_eq!(g.power(before), 2, "chapter II hasn't happened");
    turn_of(&mut g, 5, 0);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::HASTE));
    assert_eq!(g.power(before), 2);
    let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
    let n = lands(&g);
    turn_of(&mut g, 7, 0);
    assert_eq!(lands(&g), n - 1);
    assert_eq!(zone(&g, s), Zone::Graveyard);
    let late = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, late, first);
    assert_eq!(g.power(late), 2, "only that turn");
}

#[test]
fn amok_time_fights_gains_and_returns() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Serra Angel"), put(&mut g, 1, "Grizzly Bears"));
    let s = hand(&mut g, 0, "Amok Time");
    cast_with(&mut g, s, pick(vec![Target::Object(a), Target::Object(b)]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(g.obj(a).damage, 2);
    turn_of(&mut g, 5, 0);
    assert_eq!(life(&g)[0], 43);
    let dead = graveyard(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 7, 0);
    assert_eq!(zone(&g, dead), Zone::Hand);
}

#[test]
fn amok_time_works_with_no_opposing_creature() {
    let mut g = game2();
    let a = put(&mut g, 0, "Serra Angel");
    let s = hand(&mut g, 0, "Amok Time");
    cast_with(&mut g, s, first);
    assert_eq!(g.obj(a).damage, 0);
    assert_eq!(zone(&g, s), Zone::Battlefield);
}

#[test]
fn dal_rel_makes_mana_on_landfall_and_draws_for_a_land() {
    let mut g = game2();
    let d = put(&mut g, 0, "Dal R'El, Augment Orphan");
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    let pool = &g.players[0].pool;
    assert_eq!(pool.len(), 1);
    assert_eq!(pool[0].colors, [false, false, false, true, true]);
    let (h, n) = (hand_len(&g, 0), g.permanents(0).count());
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if *x == d))
        .expect("the draw ability");
    act(&mut g, a);
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), g.permanents(0).count()), (h + 1, n - 1));
}

#[test]
fn free_borg_revolutionaries_pump_the_team_and_landcycle() {
    let mut g = game2();
    let (b, o) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Free Borg Revolutionaries");
    cast_with(&mut g, c, first);
    assert_eq!((g.power(b), g.power(c), g.power(o)), (3, 5, 2));
    let mut g = game2();
    let f = g.add_card(0, cid("Forest"), Zone::Library);
    let c = hand(&mut g, 0, "Free Borg Revolutionaries");
    activate(&mut g, c, 0, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(f)) {
            Action::Pick(f)
        } else {
            l[0]
        }
    });
    assert_eq!((zone(&g, c), zone(&g, f)), (Zone::Graveyard, Zone::Hand));
}

#[test]
fn vexing_drone_taps_an_opposing_creature() {
    let mut g = game2();
    let (mine, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Vexing Drone");
    cast_with(&mut g, c, pick(vec![Target::Object(mine)]));
    assert_eq!((g.obj(mine).tapped, g.obj(b).tapped), (false, true));
}

#[test]
fn interstellar_effigy_bounces_an_opposing_creature() {
    let mut g = game2();
    let (mine, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Interstellar Effigy");
    cast_with(&mut g, c, pick(vec![Target::Object(mine)]));
    assert_eq!((zone(&g, mine), zone(&g, b)), (Zone::Battlefield, Zone::Hand));
}

#[test]
fn assault_drone_pumps_your_artifact_creatures() {
    let mut g = game2();
    let d = put(&mut g, 0, "Assault Drone");
    let (m, b, o) = (
        put(&mut g, 0, "Memnite"),
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 1, "Memnite"),
    );
    assert_eq!((g.power(d), g.power(m), g.toughness(m)), (3, 2, 1));
    assert_eq!((g.power(b), g.power(o)), (2, 1));
}

#[test]
fn captains_tutelage_pumps_and_gives_first_strike_for_the_turn() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Captain's Tutelage");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (4, 2));
    assert!(g.keywords(b).has(Keywords::FIRST_STRIKE));
    advance(&mut g, |g| g.turn == 4);
    assert!(!g.keywords(b).has(Keywords::FIRST_STRIKE));
    assert_eq!(g.power(b), 4);
}

#[test]
fn savvy_profiteer_taps_for_red_or_makes_treasure() {
    let mut g = game2();
    let c = put(&mut g, 0, "Savvy Profiteer");
    activate(&mut g, c, 0, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    let c = put(&mut g, 0, "Savvy Profiteer");
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(c, 3));
    assert_eq!(g.players[0].pool[0].colors, [false, false, false, true, false]);
}

#[test]
fn xenobotanist_taps_for_any_color() {
    let mut g = game2();
    let c = put(&mut g, 0, "Xenobotanist");
    g.manual_mana[0] = true;
    for k in 0..5 {
        assert!(g.legal_actions().contains(&Action::TapForMana(c, k)), "color {k}");
    }
}

#[test]
fn bajor_and_asgardian_citadel_are_gain_lands() {
    for name in ["Bajor", "Asgardian Citadel"] {
        let mut g = game2();
        let l = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(l));
        settle(&mut g);
        assert!(g.obj(l).tapped, "{name}");
        assert_eq!(life(&g)[0], 41, "{name}");
        g.objects[l.0 as usize].tapped = false;
        g.manual_mana[0] = true;
        let legal = g.legal_actions();
        let can: Vec<bool> = (0..5)
            .map(|k| legal.contains(&Action::TapForMana(l, k)))
            .collect();
        assert_eq!(can, [true, false, false, true, false], "{name}");
    }
}

#[test]
fn tarmogoyf_counts_card_types_in_all_graveyards() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Tarmogoyf");
    cast_with(&mut g, t, first);
    assert_eq!((g.power(t), g.toughness(t)), (0, 1));
    graveyard(&mut g, 0, "Memnite"); // artifact, creature
    graveyard(&mut g, 1, "Lightning Bolt");
    graveyard(&mut g, 1, "Shock");
    graveyard(&mut g, 1, "Forest");
    assert_eq!((g.power(t), g.toughness(t)), (4, 5));
}

#[test]
fn kindred_judgment_spares_only_the_chosen_type() {
    let mut g = game2();
    let (b, e) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Llanowar Elves"));
    let c = hand(&mut g, 0, "Kindred Judgment");
    cast_with(&mut g, c, first);
    assert_eq!(
        (zone(&g, b), zone(&g, e)),
        (Zone::Battlefield, Zone::Graveyard),
        "Bear"
    );
    let mut g = game2();
    let (b, e) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Llanowar Elves"));
    let c = hand(&mut g, 0, "Kindred Judgment");
    cast_with(&mut g, c, last);
    assert_eq!(
        (zone(&g, b), zone(&g, e)),
        (Zone::Graveyard, Zone::Graveyard),
        "neither's type"
    );
}

#[test]
fn curse_marred_demon_tutors_then_discards_at_random() {
    let mut g = game2();
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let c = hand(&mut g, 0, "Curse-Marred Demon");
    let (h, gy) = (hand_len(&g, 0), g.players[0].graveyard.len());
    cast_with(&mut g, c, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bears)) {
            Action::Pick(bears)
        } else {
            l[0]
        }
    });
    assert_ne!(zone(&g, bears), Zone::Library, "found");
    assert_eq!(hand_len(&g, 0), h - 1, "Demon out, one found, one discarded");
    assert_eq!(g.players[0].graveyard.len(), gy + 1);
}

#[test]
fn perfected_theory_sets_base_power_and_toughness() {
    for (m, pt) in [(0, (1, 1)), (1, (4, 5))] {
        let mut g = game2();
        let b = put(&mut g, 1, "Grizzly Bears");
        let c = hand(&mut g, 0, "Perfected Theory");
        modal(&mut g, c, m, pick(vec![Target::Object(b)]));
        assert_eq!((g.power(b), g.toughness(b)), pt);
        advance(&mut g, |g| g.turn == 4);
        assert_eq!((g.power(b), g.toughness(b)), (2, 2));
    }
}

#[test]
fn fulminous_forte_sweeps_their_side_or_burns_one() {
    let mut g = game2();
    let (mine, e, b) = (
        put(&mut g, 0, "Llanowar Elves"),
        put(&mut g, 1, "Llanowar Elves"),
        put(&mut g, 1, "Grizzly Bears"),
    );
    let ajani = put(&mut g, 1, "Ajani Goldmane");
    g.objects[ajani.0 as usize].loyalty = 4;
    let c = hand(&mut g, 0, "Fulminous Forte");
    modal(&mut g, c, 0, first);
    assert_eq!(
        (zone(&g, mine), zone(&g, e)),
        (Zone::Battlefield, Zone::Graveyard)
    );
    assert_eq!((g.obj(b).damage, g.obj(ajani).loyalty), (1, 3));
    assert_eq!(life(&g), vec![40, 40]);
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Fulminous Forte");
    modal(&mut g, c, 1, pick(vec![Target::Object(angel)]));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

#[test]
fn saheeli_makes_one_thopter_a_turn() {
    let mut g = game2();
    put(&mut g, 0, "Saheeli, Consul of Oversight");
    for want in [1, 1] {
        let c = hand(&mut g, 0, "Preordain");
        cast_with(&mut g, c, first);
        assert_eq!(tokens(&g, 0, "Thopter").len(), want);
    }
    turn_of(&mut g, 5, 0);
    let c = hand(&mut g, 0, "Preordain");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Thopter").len(), 2, "a new turn");
}

#[test]
fn arni_loots_and_untaps_for_nontoken_creatures() {
    let mut g = game2();
    let a = put(&mut g, 0, "Arni, Humble Scribe");
    hand(&mut g, 0, "Forest");
    let h = hand_len(&g, 0);
    activate(&mut g, a, 0, first);
    assert_eq!((hand_len(&g, 0), g.players[0].graveyard.len()), (h, 1));
    assert!(g.obj(a).tapped);
    let f = hand(&mut g, 0, "Dragon Fodder");
    cast_with(&mut g, f, first);
    assert!(g.obj(a).tapped, "tokens don't untap her");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert!(!g.obj(a).tapped);
}

#[test]
fn yargle_is_a_plain_three_nine() {
    let mut g = game2();
    let y = hand(&mut g, 0, "Yargle, Goliath of Otaria");
    cast_with(&mut g, y, first);
    assert_eq!((g.power(y), g.toughness(y)), (3, 9));
}

#[test]
fn kiora_makes_dragons_on_entering_and_for_eight() {
    let mut g = game2();
    let k = hand(&mut g, 0, "Kiora of Fire and Ashes");
    cast_with(&mut g, k, first);
    let t = tokens(&g, 0, "Dragon");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.def_of(t[0]).colors[3]), (5, true));
    assert!(g.keywords(t[0]).has(Keywords::FLYING));
    activate(&mut g, k, 0, first);
    assert_eq!(tokens(&g, 0, "Dragon").len(), 2);
}

#[test]
fn winter_convokes_and_pumps_on_noncreature_spells() {
    let mut g = game_with(2, 0);
    let w = hand(&mut g, 0, "Winter, Team Player");
    assert!(!g.legal_actions().contains(&Action::Cast(w)));
    let b: Vec<ObjId> = (0..5).map(|_| put(&mut g, 0, "Memnite")).collect();
    assert!(!g.legal_actions().contains(&Action::Cast(w)), "no red source");
    put(&mut g, 0, "Mountain");
    cast_with(&mut g, w, first);
    assert_eq!(zone(&g, w), Zone::Battlefield);
    assert_eq!(b.iter().filter(|&&x| g.obj(x).tapped).count(), 4);
    let c = hand(&mut g, 0, "Memnite");
    cast_with(&mut g, c, first);
    assert_eq!(g.power(w), 3, "a creature spell");
    put(&mut g, 0, "Mountain");
    let o = put(&mut g, 1, "Grizzly Bears");
    let l = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, l, pick(vec![Target::Player(1)]));
    assert_eq!((g.power(w), g.toughness(w), g.power(o)), (4, 3, 2));
}

#[test]
fn mabel_puts_a_counter_on_a_creature_that_entered_this_turn() {
    let mut g = game2();
    let old = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Mabel, Valley Hero");
    cast_with(&mut g, m, pick(vec![Target::Object(old)]));
    assert_eq!((g.power(old), g.power(m)), (2, 2), "only Mabel entered this turn");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.power(m)), (3, 2));
}

#[test]
fn predictive_preparations_grows_one_or_two_and_flashes_back() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Serra Angel"));
    let c = hand(&mut g, 0, "Predictive Preparations");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(Target::Object(a)));
    assert!(!object_targets(&g).contains(&a), "two different creatures");
    act(&mut g, Action::Target(Target::Object(b)));
    settle(&mut g);
    assert_eq!((g.power(a), g.power(b)), (3, 5));
    act(&mut g, Action::CastFlashback(c));
    act(&mut g, Action::Target(Target::Object(a)));
    run(&mut g, |g| {
        *g.legal_actions()
            .iter()
            .find(|a| !matches!(a, Action::Target(_)))
            .expect("stop at one")
    });
    assert_eq!((g.power(a), g.power(b)), (4, 5));
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn mindseeker_oculus_empowers_jace() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Mindseeker Oculus");
    cast_with(&mut g, c, first);
    let j = tokens(&g, 0, "Jace");
    assert_eq!(j.len(), 1);
    assert_eq!(g.obj(j[0]).loyalty, 4);
    let c = hand(&mut g, 0, "Mindseeker Oculus");
    cast_with(&mut g, c, first);
    assert_eq!((tokens(&g, 0, "Jace").len(), g.obj(j[0]).loyalty), (1, 8));
}

#[test]
fn cast_away_doubt_draws_two_and_burns_everyone() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cast Away Doubt");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!((hand_len(&g, 0), life(&g)), (h + 1, vec![38, 38]));
}

#[test]
fn theoretical_necromancer_returns_another_creature_card() {
    let mut g = game2();
    let n = graveyard(&mut g, 0, "Theoretical Necromancer");
    assert!(
        !g.legal_actions().contains(&Action::Activate(n, 0)),
        "no other creature card"
    );
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    activate(&mut g, n, 0, first);
    assert_eq!((zone(&g, n), zone(&g, b)), (Zone::Exile, Zone::Hand));
}

#[test]
fn charge_the_sanctum_pumps_all_or_one() {
    let mut g = game2();
    let (a, b, o) = (
        put(&mut g, 0, "Grizzly Bears"),
        put(&mut g, 0, "Serra Angel"),
        put(&mut g, 1, "Grizzly Bears"),
    );
    let c = hand(&mut g, 0, "Charge the Sanctum");
    modal(&mut g, c, 0, first);
    assert_eq!((g.power(a), g.power(b), g.power(o)), (4, 6, 2));
    let c = hand(&mut g, 0, "Charge the Sanctum");
    modal(&mut g, c, 1, pick(vec![Target::Object(o)]));
    assert_eq!((g.power(o), g.toughness(o), g.obj(o).counters), (5, 3, 1));
    assert!(g.keywords(o).has(Keywords::FIRST_STRIKE) && !g.keywords(a).has(Keywords::FIRST_STRIKE));
}

#[test]
fn gnashing_of_teeth_exiles_one_or_shrinks_a_side() {
    let mut g = game2();
    let (a, e) = (put(&mut g, 1, "Serra Angel"), put(&mut g, 1, "Llanowar Elves"));
    let mine = put(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Gnashing of Teeth");
    modal(&mut g, c, 0, pick(vec![Target::Object(a)]));
    assert_eq!(zone(&g, a), Zone::Exile);
    let c = hand(&mut g, 0, "Gnashing of Teeth");
    modal(&mut g, c, 1, pick(vec![Target::Player(1)]));
    assert_eq!(
        (zone(&g, e), zone(&g, mine)),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

#[test]
fn gandalf_divides_three_damage() {
    let mut g = game2();
    let (e, b) = (put(&mut g, 1, "Llanowar Elves"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Gandalf, Spark Starter");
    act(&mut g, Action::Cast(c));
    let mut want = vec![Target::Object(e), Target::Object(b), Target::Player(1)].into_iter();
    run(&mut g, |g| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(want.next().expect("three targets")),
        _ => first(g),
    });
    assert_eq!(zone(&g, e), Zone::Graveyard);
    assert_eq!((g.obj(b).damage, life(&g)[1]), (1, 39), "one each");
}

#[test]
fn gandalf_can_put_all_three_on_one_target() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Gandalf, Spark Starter");
    act(&mut g, Action::Cast(c));
    let mut picked = false;
    run(&mut g, |g| {
        let l = g.legal_actions();
        if !picked && matches!(g.pending, Pending::ChooseTarget(_)) {
            picked = true;
            return Action::Target(Target::Player(1));
        }
        *l.iter()
            .find(|a| !matches!(a, Action::Target(_)))
            .unwrap_or(&l[0])
    });
    assert_eq!(life(&g), vec![40, 37]);
}

#[test]
fn dwarven_mattock_attaches_to_a_dwarf_and_gives_ward() {
    let mut g = game2();
    let (d, b) = (
        put(&mut g, 0, "Magda, Brazen Outlaw"),
        put(&mut g, 0, "Grizzly Bears"),
    );
    let base = g.power(d);
    let m = hand(&mut g, 0, "Dwarven Mattock");
    cast_with(&mut g, m, pick(vec![Target::Object(b)]));
    assert_eq!(
        (g.power(d), g.power(b)),
        (base + 2, 2),
        "only a Dwarf is a target"
    );
    // Ward {1}: the opponent can't pay, so the Bolt is countered.
    for l in g
        .permanents(1)
        .filter(|&x| g.types_of(x).land)
        .collect::<Vec<_>>()
    {
        g.objects[l.0 as usize].tapped = g.def_of(l).name != "Mountain" || named(&g, 1, "Mountain")[0] != l;
    }
    act(&mut g, Action::PassPriority);
    let l = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(l));
    run(&mut g, pick(vec![Target::Object(d)]));
    assert_eq!((zone(&g, l), zone(&g, d)), (Zone::Graveyard, Zone::Battlefield));
    assert_eq!(g.obj(d).damage, 0);
}

#[test]
fn reverent_howl_draws_or_pumps() {
    let mut g = game2();
    let h = hand_len(&g, 1);
    let c = hand(&mut g, 0, "Reverent Howl");
    modal(&mut g, c, 0, pick(vec![Target::Player(1)]));
    assert_eq!((hand_len(&g, 1), life(&g)), (h + 2, vec![40, 38]));
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Reverent Howl");
    modal(&mut g, c, 1, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (4, 4));
    assert!(g.keywords(b).has(Keywords::LIFELINK));
}

#[test]
fn pinecone_strike_burns_smashes_or_both() {
    let setup = || {
        let mut g = game2();
        let b = put(&mut g, 1, "Grizzly Bears");
        let ring = put(&mut g, 1, "Sol Ring");
        let p = put(&mut g, 1, "Savvy Profiteer");
        let c = hand(&mut g, 0, "Pinecone Strike");
        act(&mut g, Action::PassPriority);
        activate(&mut g, p, 0, first);
        let t = tokens(&g, 1, "Treasure")[0];
        advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
        (g, b, ring, t, c)
    };
    let (mut g, b, _, t, c) = setup();
    modal(&mut g, c, 0, pick(vec![Target::Object(b)]));
    assert_eq!((zone(&g, b), zone(&g, t)), (Zone::Exile, Zone::Battlefield));
    let (mut g, b, ring, t, c) = setup();
    act(&mut g, Action::CastModal(c, 1));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert_eq!(object_targets(&g), vec![t], "artifact tokens only, not {ring:?}");
    }
    run(&mut g, first);
    assert!(!g.permanents(1).any(|x| x == t));
    assert_eq!(zone(&g, b), Zone::Battlefield);
    let (mut g, b, _, t, c) = setup();
    modal(&mut g, c, 2, pick(vec![Target::Object(b), Target::Object(t)]));
    assert_eq!(zone(&g, b), Zone::Exile);
    assert!(!g.permanents(1).any(|x| x == t));
}

#[test]
fn mirkwood_enters_tapped_and_grows_a_bear() {
    let mut g = game2();
    let m = hand(&mut g, 0, "Mirkwood");
    act(&mut g, Action::PlayLand(m));
    assert!(g.obj(m).tapped);
    g.objects[m.0 as usize].tapped = false;
    let e = put(&mut g, 0, "Llanowar Elves");
    assert!(
        !g.legal_actions().contains(&Action::Activate(m, 0)),
        "no Bear, Spider or Wolf"
    );
    let b = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    activate(&mut g, m, 0, pick(vec![Target::Object(e)]));
    assert_eq!((g.obj(b).counters, zone(&g, m)), (2, Zone::Graveyard));
}

#[test]
fn super_villain_lockup_exiles_a_tapped_creature_until_it_leaves() {
    let mut g = game2();
    let (up, b) = (put(&mut g, 1, "Serra Angel"), put(&mut g, 1, "Grizzly Bears"));
    g.objects[b.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Super Villain Lockup");
    cast_with(&mut g, c, pick(vec![Target::Object(up)]));
    assert_eq!((zone(&g, up), zone(&g, b)), (Zone::Battlefield, Zone::Exile));
    let n = hand(&mut g, 0, "Naturalize");
    cast_with(&mut g, n, pick(vec![Target::Object(c)]));
    assert_eq!(zone(&g, b), Zone::Battlefield);
}

#[test]
fn crossbones_hits_once_a_turn_for_another_villain() {
    let mut g = game2();
    let x = put(&mut g, 0, "Crossbones, Malicious Mercenary");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!((g.obj(x).counters, life(&g)[1]), (0, 40), "not a Villain");
    for _ in 0..2 {
        let v = hand(&mut g, 0, "Agents of HYDRA");
        cast_with(&mut g, v, first);
        assert_eq!((g.obj(x).counters, life(&g)), (1, vec![40, 38]));
    }
}

#[test]
fn wakandan_drone_flock_scries_two() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Wakandan Drone Flock");
    act(&mut g, Action::Cast(c));
    let mut asked = 0;
    let lib = g.players[0].library.len();
    run(&mut g, |g| {
        asked += 1;
        first(g)
    });
    assert!(asked >= 1, "the scry is a decision");
    assert_eq!(g.players[0].library.len(), lib);
}

#[test]
fn frozen_in_ice_taps_strips_abilities_and_keeps_it_tapped() {
    let mut g = game2();
    let a = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Frozen in Ice");
    cast_with(&mut g, c, pick(vec![Target::Object(a)]));
    assert!(g.obj(a).tapped);
    assert!(!g.keywords(a).has(Keywords::FLYING));
    assert_eq!((g.power(a), g.toughness(a)), (4, 4), "its size is unchanged");
    turn_of(&mut g, 4, 1);
    assert!(g.obj(a).tapped, "it doesn't untap");
    let n = hand(&mut g, 1, "Naturalize");
    cast_with(&mut g, n, pick(vec![Target::Object(c)]));
    assert!(g.keywords(a).has(Keywords::FLYING));
}

#[test]
fn agents_of_hydra_leaves_a_villain() {
    let mut g = game2();
    let a = put(&mut g, 0, "Agents of HYDRA");
    bolt(&mut g, 0, a);
    let t = tokens(&g, 0, "Villain");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (2, 1));
    assert!(g.keywords(t[0]).has(Keywords::MENACE));
}

#[test]
fn project_deathlok_soldier_returns_to_hand_from_the_graveyard() {
    let mut g = game2();
    let b = put(&mut g, 0, "Project Deathlok Soldier");
    assert!(
        !g.legal_actions().contains(&Action::Activate(b, 0)),
        "only from the graveyard"
    );
    let c = graveyard(&mut g, 0, "Project Deathlok Soldier");
    activate(&mut g, c, 0, first);
    assert_eq!(zone(&g, c), Zone::Hand);
}

#[test]
fn stark_industries_executive_makes_treasure() {
    let mut g = game2();
    let c = put(&mut g, 0, "Stark Industries Executive");
    activate(&mut g, c, 0, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert!(g.obj(c).tapped);
}

#[test]
fn decorum_dissertation_draws_for_a_player_and_comes_back() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Decorum Dissertation");
    let h = hand_len(&g, 1);
    cast_with(&mut g, c, pick(vec![Target::Player(1)]));
    assert_eq!((hand_len(&g, 1), life(&g)), (h + 2, vec![40, 38]));
    assert_eq!(zone(&g, c), Zone::Exile);
    g.start_turn(5, 0);
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Yes);
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 36], "a copy on the next first main phase");
}

#[test]
fn skycoach_conductor_blinks_a_non_pilot_once() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Skycoach Conductor // All Aboard");
    cast_with(&mut g, s, first);
    assert!(g.is_prepared(s));
    assert!(
        !g.legal_actions().contains(&Action::CastOmen(s)),
        "only a Pilot to target"
    );
    let d = put(&mut g, 0, "Vexing Drone");
    let b = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::CastOmen(s));
    run(&mut g, pick(vec![Target::Object(s), Target::Object(b)]));
    assert_eq!(zone(&g, d), Zone::Battlefield);
    assert!(g.obj(b).tapped, "the Drone entered again");
    assert!(!g.is_prepared(s));
}

#[test]
fn maelstrom_artisan_destroys_a_nonbasic_land() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Maelstrom Artisan // Rocket Volley");
    cast_with(&mut g, s, first);
    assert!(!g.legal_actions().contains(&Action::CastOmen(s)), "only basics");
    let t = put(&mut g, 1, "Command Tower");
    act(&mut g, Action::CastOmen(s));
    settle(&mut g);
    assert_eq!(zone(&g, t), Zone::Graveyard);
}

#[test]
fn foolish_fate_drains_only_after_life_gain() {
    for gained in [false, true] {
        let mut g = game2();
        let b = put(&mut g, 1, "Grizzly Bears");
        if gained {
            let l = hand(&mut g, 0, "Bajor");
            act(&mut g, Action::PlayLand(l));
            settle(&mut g);
        }
        let c = hand(&mut g, 0, "Foolish Fate");
        cast_with(&mut g, c, pick(vec![Target::Object(b)]));
        assert_eq!(zone(&g, b), Zone::Graveyard);
        assert_eq!(life(&g)[1], if gained { 37 } else { 40 });
    }
}

#[test]
fn blazing_firesinger_casts_seething_song() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Blazing Firesinger // Seething Song");
    cast_with(&mut g, s, first);
    act(&mut g, Action::CastOmen(s));
    settle(&mut g);
    let pool = &g.players[0].pool;
    assert_eq!(pool.len(), 5);
    assert!(pool
        .iter()
        .all(|m| m.colors == [false, false, false, true, false]));
    assert!(!g.is_prepared(s));
}

#[test]
fn pestbrood_sloth_leaves_two_pests_that_gain_life() {
    let mut g = game2();
    let s = put(&mut g, 0, "Pestbrood Sloth");
    g.objects[s.0 as usize].damage = 1;
    bolt(&mut g, 0, s);
    let t = tokens(&g, 0, "Pest");
    assert_eq!(t.len(), 2);
    for &x in &t {
        assert_eq!(g.def_of(x).colors, [false, false, true, false, true]);
        g.objects[x.0 as usize].since_turn = 0;
    }
    attack(&mut g, &[t[0]]);
    settle(&mut g);
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn cuboid_colony_increments_on_bigger_spells() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cuboid Colony");
    let o = hand(&mut g, 0, "Opt");
    cast_with(&mut g, o, first);
    assert_eq!(g.obj(c).counters, 0, "one mana isn't more than 1");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.obj(c).counters, 1);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.obj(c).counters, 1, "now 2/2");
}

#[test]
fn tam_becomes_prepared_on_landfall() {
    let mut g = game2();
    let t = hand(&mut g, 0, "Tam, Observant Sequencer // Deep Sight");
    cast_with(&mut g, t, first);
    assert!(!g.is_prepared(t));
    let l = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.is_prepared(t));
    let h = hand_len(&g, 0);
    act(&mut g, Action::CastOmen(t));
    settle(&mut g);
    assert_eq!((hand_len(&g, 0), life(&g)[0]), (h + 1, 41));
    assert!(!g.is_prepared(t));
}

#[test]
fn dig_site_inventory_grows_yours_and_flashes_back() {
    let mut g = game2();
    let (b, o) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Dig Site Inventory");
    cast_with(&mut g, c, pick(vec![Target::Object(o)]));
    assert_eq!((g.obj(b).counters, g.obj(o).counters), (1, 0));
    assert!(g.keywords(b).has(Keywords::VIGILANCE));
    act(&mut g, Action::CastFlashback(c));
    settle(&mut g);
    assert_eq!((g.obj(b).counters, zone(&g, c)), (2, Zone::Exile));
}

#[test]
fn shattered_acolyte_trades_for_an_artifact() {
    let mut g = game2();
    let a = put(&mut g, 0, "Shattered Acolyte");
    put(&mut g, 1, "Grizzly Bears");
    assert!(!g.legal_actions().contains(&Action::Activate(a, 0)));
    let r = put(&mut g, 1, "Sol Ring");
    activate(&mut g, a, 0, first);
    assert_eq!((zone(&g, a), zone(&g, r)), (Zone::Graveyard, Zone::Graveyard));
}

#[test]
fn masterful_flourish_saves_your_creature() {
    let mut g = game2();
    let (b, o) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Masterful Flourish");
    cast_with(&mut g, c, pick(vec![Target::Object(o)]));
    assert_eq!((g.power(b), g.power(o)), (3, 2));
    bolt(&mut g, 0, b);
    assert_eq!(zone(&g, b), Zone::Battlefield);
}

#[test]
fn goblin_glasswright_crafts_a_treasure_once() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Goblin Glasswright // Craft with Pride");
    cast_with(&mut g, s, first);
    act(&mut g, Action::CastOmen(s));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert!(!g.legal_actions().contains(&Action::CastOmen(s)));
}

#[test]
fn zealous_lorecaster_returns_an_instant_or_sorcery() {
    let mut g = game2();
    let (b, o) = (graveyard(&mut g, 0, "Grizzly Bears"), graveyard(&mut g, 0, "Opt"));
    let c = hand(&mut g, 0, "Zealous Lorecaster");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!((zone(&g, b), zone(&g, o)), (Zone::Graveyard, Zone::Hand));
}

#[test]
fn shopkeepers_bane_gains_two_on_attack() {
    let mut g = game2();
    let c = put(&mut g, 0, "Shopkeeper's Bane");
    attack(&mut g, &[c]);
    settle(&mut g);
    assert_eq!(life(&g), vec![42, 40]);
}

#[test]
fn cool_but_rude_rummages_burns_and_tutors() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cool but Rude");
    let b = put(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Forest");
    let h = hand_len(&g, 0);
    activate(&mut g, c, 0, first);
    assert_eq!(g.class_level(c), 2);
    attack(&mut g, &[b]);
    run(&mut g, yes_or_first);
    assert_eq!(hand_len(&g, 0), h, "one out, one in");
    assert_eq!(life(&g)[1], 38, "level 2 saw the discard");
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    activate(&mut g, c, 1, first);
    assert_eq!(g.class_level(c), 3);
    assert_eq!(hand_len(&g, 0), h, "one found, one discarded at random");
    assert_eq!(life(&g)[1], 38 - 2 - 2, "the Bears, then the random discard");
}

#[test]
fn cool_but_rude_is_optional_and_quiet_at_level_one() {
    let mut g = game2();
    put(&mut g, 0, "Cool but Rude");
    let b = put(&mut g, 0, "Grizzly Bears");
    let f = hand(&mut g, 0, "Forest");
    let h = hand_len(&g, 0);
    attack(&mut g, &[b]);
    run(&mut g, no_or_first);
    assert_eq!((zone(&g, f), hand_len(&g, 0)), (Zone::Hand, h));
    let mut g = game2();
    put(&mut g, 0, "Cool but Rude");
    let b = put(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Forest");
    attack(&mut g, &[b]);
    run(&mut g, yes_or_first);
    assert_eq!(life(&g)[1], 40, "level 1 doesn't burn");
}

#[test]
fn raph_and_leo_untap_and_attack_again_once() {
    let mut g = game2();
    let r = put(&mut g, 0, "Raph & Leo, Sibling Rivals");
    let b = put(&mut g, 0, "Grizzly Bears");
    let idle = put(&mut g, 0, "Llanowar Elves");
    attack(&mut g, &[r, b]);
    run(&mut g, |g| {
        assert!(!object_targets(g).contains(&idle), "attackers only");
        first(g)
    });
    assert!(!g.obj(r).tapped && !g.obj(b).tapped);
    let after = |g: &Game| matches!(g.pending, Pending::DeclareAttackers(_));
    let mut n = 0;
    while !after(&g) {
        n += 1;
        assert!(n < 100, "a second combat");
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(life(&g)[1], 36);
    attack(&mut g, &[r, b]);
    settle(&mut g);
    assert!(g.obj(r).tapped, "not the first combat phase");
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], 32);
}

#[test]
fn dimensional_exile_enchants_your_basic_and_holds_a_creature() {
    let mut g = game2();
    let (b, tower) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 0, "Command Tower"));
    let c = hand(&mut g, 0, "Dimensional Exile");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(!offered.contains(&tower), "basics only");
    assert!(offered.iter().all(|&x| g.obj(x).controller == 0), "yours only");
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Exile);
    let n = hand(&mut g, 0, "Naturalize");
    cast_with(&mut g, n, pick(vec![Target::Object(c)]));
    assert_eq!(zone(&g, b), Zone::Battlefield);
}

#[test]
fn bespoke_bo_bounces_and_equips() {
    let mut g = game2();
    let (b, r) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Sol Ring"));
    let c = hand(&mut g, 0, "Bespoke Bō");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let t = object_targets(g);
        assert!(!t.contains(&c), "another permanent");
        if t.contains(&r) {
            Action::Target(Target::Object(r))
        } else {
            first(g)
        }
    });
    assert_eq!((zone(&g, r), zone(&g, c)), (Zone::Hand, Zone::Battlefield));
    activate(&mut g, c, 0, first);
    assert_eq!((g.power(b), g.toughness(b)), (4, 3));
    assert!(g.keywords(b).has(Keywords::VIGILANCE));
}

#[test]
fn dream_beavers_drain_and_scry() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Dream Beavers");
    let mut asked = 0;
    cast_with(&mut g, c, |g| {
        asked += 1;
        first(g)
    });
    assert_eq!((life(&g), asked), (vec![41, 39], 1));
}

#[test]
fn turtle_blimp_brings_a_mutant_to_crew_it() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Turtle Blimp");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Mutant");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.def_of(t[0]).colors[3]), (2, true));
    assert!(!g.types_of(c).creature);
    let crew = |g: &Game| {
        let l = g.legal_actions();
        l.into_iter()
            .find(|a| matches!(a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if *x == c))
    };
    let a = crew(&g).expect("the Mutant has power 2");
    act(&mut g, a);
    settle(&mut g);
    assert!(g.types_of(c).creature && g.obj(t[0]).tapped);
    let mut g = game2();
    let c = put(&mut g, 0, "Turtle Blimp");
    put(&mut g, 0, "Llanowar Elves");
    let l = g.legal_actions();
    assert!(
        !l.iter()
            .any(|a| matches!(a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if *x == c)),
        "power 1"
    );
}

#[test]
fn stockman_loots_and_islandcycles() {
    let mut g = game2();
    hand(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Stockman, Mad Fly-entist");
    let h = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!((hand_len(&g, 0), g.players[0].graveyard.len()), (h - 1, 1));
    let i = g.add_card(0, cid("Island"), Zone::Library);
    let c = hand(&mut g, 0, "Stockman, Mad Fly-entist");
    activate(&mut g, c, 0, first);
    assert_eq!(
        (zone(&g, c), zone(&g, i)),
        (Zone::Graveyard, Zone::Hand),
        "the only Island"
    );
}

#[test]
fn shredders_revenge_discards_or_draws() {
    let mut g = game2();
    for _ in 0..3 {
        hand(&mut g, 1, "Forest");
    }
    let h = hand_len(&g, 1);
    let c = hand(&mut g, 0, "Shredder's Revenge");
    modal(&mut g, c, 0, pick(vec![Target::Player(1)]));
    assert_eq!((hand_len(&g, 1), life(&g)[1]), (h - 2, 40));
    let c = hand(&mut g, 0, "Shredder's Revenge");
    modal(&mut g, c, 1, pick(vec![Target::Player(1)]));
    assert_eq!((hand_len(&g, 1), life(&g)[1]), (h, 38));
}

#[test]
fn mutant_town_musicians_grow_for_the_turn() {
    let mut g = game2();
    let m = put(&mut g, 0, "Mutant Town Musicians");
    let f = hand(&mut g, 0, "Dragon Fodder");
    cast_with(&mut g, f, first);
    assert_eq!((g.power(m), g.toughness(m)), (4, 4), "two Goblins");
    advance(&mut g, |g| g.turn == 4);
    assert_eq!(g.power(m), 2);
}

#[test]
fn foot_elite_helps_another_creature() {
    let mut g = game2();
    let (f, b) = (put(&mut g, 0, "Foot Elite"), put(&mut g, 0, "Grizzly Bears"));
    put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[f]);
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            assert_eq!(object_targets(g), vec![b]);
        }
        first(g)
    });
    assert_eq!((g.power(b), g.power(f)), (3, 2));
    assert!(g.keywords(b).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn encumbered_reejerey_sheds_a_counter_as_it_taps() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Encumbered Reejerey");
    cast_with(&mut g, c, first);
    assert_eq!((g.power(c), g.toughness(c)), (2, 1));
    g.objects[c.0 as usize].since_turn = 0;
    attack(&mut g, &[c]);
    settle(&mut g);
    assert_eq!((g.power(c), g.toughness(c)), (3, 2));
    g.objects[c.0 as usize].counters = 0;
    turn_of(&mut g, 5, 0);
    attack(&mut g, &[c]);
    settle(&mut g);
    assert_eq!((g.power(c), g.toughness(c)), (5, 4), "none to remove");
}

// ---- Four players (LANE.md rule 7): the choice points from seat 0 at seat 2. ----

/// Hand sizes.
fn hands(g: &Game) -> Vec<usize> {
    (0..g.players.len()).map(|p| hand_len(g, p)).collect()
}

/// `x`'s controllers' zones, in seat order.
fn zones(g: &Game, x: &[ObjId]) -> Vec<Zone> {
    x.iter().map(|&x| zone(g, x)).collect()
}

/// One `name` per seat.
fn each(g: &mut Game, name: &str) -> Vec<ObjId> {
    (0..4).map(|p| put(g, p, name)).collect()
}

const B: Zone = Zone::Battlefield;

#[test]
fn four_players_blastoneuron_drains_each_opponent_once() {
    let mut g = game_n(4);
    graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Blastoneuron");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
}

#[test]
fn four_players_dream_beavers_drain_each_opponent() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Dream Beavers");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
}

#[test]
fn four_players_crossbones_burns_each_opponent() {
    let mut g = game_n(4);
    put(&mut g, 0, "Crossbones, Malicious Mercenary");
    let theirs = g.add_card(2, cid("Agents of HYDRA"), Zone::Hand);
    let v = hand(&mut g, 0, "Agents of HYDRA");
    cast_with(&mut g, v, first);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
    turn_of(&mut g, 5, 2);
    cast_with(&mut g, theirs, first);
    assert_eq!(life(&g), vec![40, 38, 38, 38], "seat 2's Villain isn't yours");
}

#[test]
fn four_players_cast_away_doubt_burns_everyone_and_you_draw() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Cast Away Doubt");
    let mut h = hands(&g);
    cast_with(&mut g, c, first);
    h[0] += 1;
    assert_eq!((life(&g), hands(&g)), (vec![38; 4], h));
}

#[test]
fn four_players_fulminous_forte_sweeps_every_opponent() {
    let mut g = game_n(4);
    let e = each(&mut g, "Llanowar Elves");
    let c = hand(&mut g, 0, "Fulminous Forte");
    modal(&mut g, c, 0, first);
    let dead = Zone::Graveyard;
    assert_eq!(zones(&g, &e), vec![B, dead, dead, dead]);
    assert_eq!(life(&g), vec![40; 4]);
}

#[test]
fn four_players_gnashing_of_teeth_shrinks_only_the_target_players_creatures() {
    let mut g = game_n(4);
    let e = each(&mut g, "Llanowar Elves");
    let c = hand(&mut g, 0, "Gnashing of Teeth");
    modal(&mut g, c, 1, pick(vec![Target::Player(2)]));
    assert_eq!(zones(&g, &e), vec![B, B, Zone::Graveyard, B]);
}

#[test]
fn four_players_target_player_draws_two_and_loses_two() {
    for (name, mode) in [
        ("Reverent Howl", Some(0)),
        ("Decorum Dissertation", None),
        ("Shredder's Revenge", Some(1)),
    ] {
        let mut g = game_n(4);
        let mut h = hands(&g);
        let c = hand(&mut g, 0, name);
        match mode {
            Some(m) => modal(&mut g, c, m, pick(vec![Target::Player(2)])),
            None => cast_with(&mut g, c, pick(vec![Target::Player(2)])),
        }
        h[2] += 2;
        assert_eq!((life(&g), hands(&g)), (vec![40, 40, 38, 40], h), "{name}");
    }
}

#[test]
fn four_players_shredders_revenge_makes_the_target_player_discard() {
    let mut g = game_n(4);
    for p in 0..4 {
        for _ in 0..3 {
            hand(&mut g, p, "Forest");
        }
    }
    let mut h = hands(&g);
    let c = hand(&mut g, 0, "Shredder's Revenge");
    act(&mut g, Action::CastModal(c, 0));
    let mut target = pick(vec![Target::Player(2)]);
    run(&mut g, |g| {
        if g.legal_actions().iter().any(|a| matches!(a, Action::Discard(_))) {
            assert!(
                matches!(g.pending, Pending::Decide(2) | Pending::Discard(2)),
                "seat 2 chooses: {:?}",
                g.pending
            );
        }
        target(g)
    });
    h[2] -= 2;
    assert_eq!((hands(&g), life(&g)), (h, vec![40; 4]));
}

#[test]
fn four_players_cool_but_rude_burns_each_opponent_on_your_discard() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Cool but Rude");
    let b = put(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Forest");
    activate(&mut g, c, 0, first);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::AttackPlayer(b, 2));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, yes_or_first);
    assert_eq!(life(&g), vec![40, 38, 38, 38]);
}

#[test]
fn four_players_foolish_fate_drains_the_creatures_controller() {
    let mut g = game_n(4);
    let b = put(&mut g, 2, "Grizzly Bears");
    let l = hand(&mut g, 0, "Bajor");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    let c = hand(&mut g, 0, "Foolish Fate");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(life(&g), vec![41, 40, 37, 40]);
}

#[test]
fn four_players_tarmogoyf_counts_every_graveyard() {
    let mut g = game_n(4);
    let t = put(&mut g, 0, "Tarmogoyf");
    for (p, name) in ["Memnite", "Lightning Bolt", "Forest", "Opt"]
        .into_iter()
        .enumerate()
    {
        graveyard(&mut g, p, name);
    }
    assert_eq!(
        (g.power(t), g.toughness(t)),
        (4, 5),
        "artifact, creature, instant, land"
    );
    graveyard(&mut g, 3, "Divination");
    assert_eq!((g.power(t), g.toughness(t)), (5, 6));
}

#[test]
fn four_players_mass_destruction_reaches_every_seat() {
    let mut g = game_n(4);
    let b = each(&mut g, "Grizzly Bears");
    let m = put(&mut g, 2, "Memnite");
    let c = hand(&mut g, 0, "Crystalline Entity");
    cast_with(&mut g, c, first);
    assert_eq!(zones(&g, &b), vec![Zone::Graveyard; 4]);
    assert_eq!(zone(&g, m), B);
    let mut g = game_n(4);
    let b = each(&mut g, "Grizzly Bears");
    let e: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Llanowar Elves")).collect();
    let c = hand(&mut g, 0, "Kindred Judgment");
    cast_with(&mut g, c, first);
    assert_eq!(zones(&g, &b), vec![B; 4], "Bear");
    assert_eq!(zones(&g, &e), vec![Zone::Graveyard; 3]);
}

#[test]
fn four_players_opponents_creature_can_be_any_opponents() {
    // (card, what happened to seat 2's tapped creature)
    for name in [
        "Vexing Drone",
        "Interstellar Effigy",
        "Super Villain Lockup",
        "Dimensional Exile",
        "Amok Time",
    ] {
        let mut g = game_n(4);
        let b = each(&mut g, "Grizzly Bears");
        for &x in &b {
            g.objects[x.0 as usize].tapped = name == "Super Villain Lockup";
        }
        let c = hand(&mut g, 0, name);
        act(&mut g, Action::Cast(c));
        let mut offered = vec![];
        run(&mut g, |g| {
            let t = object_targets(g);
            offered.extend(t.iter().copied());
            if t.contains(&b[2]) {
                Action::Target(Target::Object(b[2]))
            } else {
                first(g)
            }
        });
        assert!([b[1], b[2], b[3]].iter().all(|x| offered.contains(x)), "{name}");
        let want = match name {
            "Vexing Drone" => B,
            "Interstellar Effigy" => Zone::Hand,
            "Amok Time" => Zone::Graveyard,
            _ => Zone::Exile,
        };
        assert_eq!(zone(&g, b[2]), want, "{name}");
        assert_eq!((zone(&g, b[1]), zone(&g, b[3])), (B, B), "{name}");
        if name == "Vexing Drone" {
            let tapped: Vec<bool> = b.iter().map(|&x| g.obj(x).tapped).collect();
            assert_eq!(tapped, [false, false, true, false]);
        }
        if name == "Interstellar Effigy" {
            assert!(g.players[2].hand.contains(&b[2]), "its owner's hand");
        }
    }
}

// ---- Second pass (review Z1) ----

/// Passes until the current turn is over and its cleanup step has happened.
fn end_turn(g: &mut Game) {
    let t = g.turn;
    advance(g, |g| g.turn > t);
}

#[test]
fn spatial_anomaly_deals_two_and_makes_a_tapped_planet() {
    let mut g = game2();
    let l = put(&mut g, 0, "Spatial Anomaly");
    let (mine, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let angel = put(&mut g, 1, "Serra Angel");
    act(&mut g, Action::Activate(l, 0));
    let offered = object_targets(&g);
    assert_eq!(offered.len(), 3, "any creature: {offered:?}");
    assert!(offered.contains(&mine) && offered.contains(&angel));
    act(&mut g, Action::Target(Target::Object(theirs)));
    assert_eq!(zone(&g, l), Zone::Graveyard, "sacrificed as a cost");
    settle(&mut g);
    assert_eq!(
        (zone(&g, theirs), zone(&g, mine)),
        (Zone::Graveyard, Zone::Battlefield)
    );
    let p = tokens(&g, 0, "New Planet");
    assert_eq!(p.len(), 1);
    assert!(g.obj(p[0]).tapped && g.def_of(p[0]).types.land && g.has_subtype(p[0], "Planet"));
}

#[test]
fn spatial_anomaly_taps_for_colorless() {
    let mut g = game2();
    let l = put(&mut g, 0, "Spatial Anomaly");
    g.manual_mana[0] = true;
    let taps: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::TapForMana(x, _) if *x == l))
        .collect();
    assert_eq!(taps.len(), 1, "one kind of mana: {taps:?}");
    act(&mut g, taps[0]);
    let pool = &g.players[0].pool;
    assert_eq!(pool.len(), 1);
    assert!(pool[0].colorless && pool[0].colors == [false; 5]);
}

/// Casts Craftwork Crusher and takes pair `m` of its modes, targeting `x`.
fn crusher(g: &mut Game, m: u8, x: Option<ObjId>) -> ObjId {
    let c = hand(g, 0, "Craftwork Crusher");
    let mut asked = 0;
    cast_with(g, c, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(m)) {
            asked += 1;
            assert_eq!(l.len(), 3, "three pairs: {l:?}");
            return Action::Mode(m);
        }
        x.map(|x| Action::Target(Target::Object(x)))
            .filter(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(asked, 1);
    c
}

#[test]
fn craftwork_crusher_chooses_two_different_modes() {
    for m in 0..3u8 {
        let mut g = game2();
        let angel = put(&mut g, 1, "Serra Angel");
        let cards = hand_len(&g, 0);
        let c = crusher(&mut g, m, Some(angel));
        assert!(g.keywords(c).has(Keywords::TRAMPLE));
        let hit = zone(&g, angel) == Zone::Graveyard;
        let cadets = tokens(&g, 0, "Cadet");
        let drew = hand_len(&g, 0) - cards;
        assert_eq!(
            (hit, cadets.len(), drew),
            [(true, 1, 0), (true, 0, 1), (false, 1, 1)][m as usize],
            "pair {m}"
        );
        for x in cadets {
            assert_eq!((g.power(x), g.toughness(x)), (2, 2));
            assert_eq!(g.def_of(x).colors, [false; 5]);
            assert!(g.has_subtype(x, "Wizard") && g.has_subtype(x, "Soldier"));
        }
    }
}

#[test]
fn craftwork_crusher_targets_any_creature_itself_included() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Craftwork Crusher");
    let mut offered = vec![];
    cast_with(&mut g, c, |g| {
        let l = g.legal_actions();
        offered.extend(object_targets(g));
        if l.contains(&Action::Mode(1)) {
            Action::Mode(1)
        } else {
            l[0]
        }
    });
    assert!(offered.contains(&mine) && offered.contains(&c), "{offered:?}");
    assert_eq!(offered.len(), 2, "creatures and planeswalkers only");
}

#[test]
fn heartstring_puller_brings_a_cadet() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Heartstring Puller");
    cast_with(&mut g, c, first);
    assert!(g.keywords(c).has(Keywords::TRAMPLE));
    let t = tokens(&g, 0, "Cadet");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (2, 2));
    assert_eq!(g.def_of(t[0]).colors, [false; 5]);
}

/// Casts Long Lake Nuisance, discarding `name`; how many Human Soldiers came.
fn nuisance(name: &str) -> Vec<[bool; 5]> {
    let mut g = game2();
    let c = hand(&mut g, 0, "Long Lake Nuisance");
    let x = hand(&mut g, 0, name);
    let cards = hand_len(&g, 0);
    act(&mut g, Action::Cast(c));
    let mut guard = 0;
    while !(g.items.is_empty() && g.triggered.is_empty() && matches!(g.pending, Pending::Priority(_))) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            [Action::Discard(x), Action::Pick(x)]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        };
        act(&mut g, a);
    }
    assert!(g.keywords(c).has(Keywords::FLYING));
    assert_eq!(zone(&g, x), Zone::Graveyard, "our choice was discarded");
    assert_eq!(hand_len(&g, 0), cards - 1, "cast one, drew one, discarded one");
    tokens(&g, 0, "Human Soldier")
        .iter()
        .map(|&t| g.def_of(t).colors)
        .collect()
}

#[test]
fn long_lake_nuisance_recruits_only_for_a_nonland_card() {
    assert_eq!(
        nuisance("Grizzly Bears"),
        vec![[true, false, false, false, false]]
    );
    assert!(nuisance("Island").is_empty());
}

#[test]
fn helicarrier_brings_two_white_soldiers_and_needs_six_power_to_crew() {
    let mut g = game2();
    let c = hand(&mut g, 0, "S.H.I.E.L.D. Helicarrier");
    cast_with(&mut g, c, first);
    let t = tokens(&g, 0, "Soldier");
    assert_eq!(t.len(), 2);
    for &x in &t {
        assert_eq!((g.power(x), g.toughness(x)), (1, 1));
        assert_eq!(g.def_of(x).colors, [true, false, false, false, false]);
    }
    assert!(g.keywords(c).has(Keywords::FLYING) && !g.types_of(c).creature);
    let crew = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) if *x == c))
    };
    assert!(crew(&g).is_none(), "two power");
    put(&mut g, 0, "Serra Angel");
    let a = crew(&g).expect("six power");
    act(&mut g, a);
    settle(&mut g);
    assert!(g.types_of(c).creature && g.types_of(c).artifact);
    assert_eq!((g.power(c), g.toughness(c)), (4, 5));
    end_turn(&mut g);
    assert!(!g.types_of(c).creature, "until end of turn");
}

#[test]
fn slithering_cryptid_brings_a_mutagen_that_grows_a_creature() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Slithering Cryptid");
    cast_with(&mut g, c, first);
    let m = tokens(&g, 0, "Mutagen");
    assert_eq!(m.len(), 1);
    assert!(g.types_of(m[0]).artifact);
    activate(&mut g, m[0], 0, pick(vec![Target::Object(c)]));
    assert_eq!((g.power(c), g.toughness(c)), (3, 4));
    assert!(tokens(&g, 0, "Mutagen").is_empty(), "sacrificed");
}

#[test]
fn moon_girl_grows_on_the_second_card_until_end_of_turn() {
    let mut g = game2();
    let m = put(&mut g, 0, "Moon Girl and Devil Dinosaur");
    g.objects[m.0 as usize].counters = 1;
    assert_eq!((g.power(m), g.toughness(m)), (3, 3), "one card drawn at most");
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!((g.power(m), g.toughness(m)), (7, 7), "base 6/6 and a counter");
    assert!(g.keywords(m).has(Keywords::TRAMPLE));
    for s in ["Human", "Dinosaur", "Hero"] {
        assert!(g.has_subtype(m, s), "{s}");
    }
    end_turn(&mut g);
    assert_eq!((g.power(m), g.toughness(m)), (3, 3));
    assert!(!g.keywords(m).has(Keywords::TRAMPLE));
}

#[test]
fn moon_girl_draws_for_your_first_artifact_each_turn() {
    let mut g = game2();
    put(&mut g, 0, "Moon Girl and Devil Dinosaur");
    let artifacts: Vec<ObjId> = (0..3).map(|_| hand(&mut g, 0, "Ornithopter")).collect();
    let n = hand_len(&g, 0);
    cast_with(&mut g, artifacts[0], first);
    assert_eq!(hand_len(&g, 0), n, "cast one, drew one");
    cast_with(&mut g, artifacts[1], first);
    assert_eq!(hand_len(&g, 0), n - 1, "only once each turn");
    end_turn(&mut g);
    turn_of(&mut g, 5, 0);
    let n = hand_len(&g, 0);
    cast_with(&mut g, artifacts[2], first);
    assert_eq!(hand_len(&g, 0), n, "again next turn");
}

/// Moment of Reckoning's mode with this many destroys and returns.
fn reckoning_mode(destroys: u8, returns: u8) -> u8 {
    let mut m = 0;
    for total in [4u8, 3, 2, 1, 0] {
        for d in (0..=total).rev() {
            if (d, total - d) == (destroys, returns) {
                return m;
            }
            m += 1;
        }
    }
    panic!("no such mode")
}

/// Answers targets in this order.
fn in_order(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    let mut want = want.into_iter();
    move |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            let a = Action::Target(Target::Object(want.next().expect("one more target")));
            assert!(g.legal_actions().contains(&a), "{a:?} isn't offered");
            a
        } else {
            first(g)
        }
    }
}

#[test]
fn moment_of_reckoning_mixes_destroys_and_returns() {
    let mut g = game2();
    let (a, ring) = (put(&mut g, 1, "Serra Angel"), put(&mut g, 1, "Sol Ring"));
    let (b, stone) = (
        graveyard(&mut g, 0, "Grizzly Bears"),
        graveyard(&mut g, 0, "Mind Stone"),
    );
    let land = graveyard(&mut g, 0, "Island");
    let spell = graveyard(&mut g, 0, "Opt");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Moment of Reckoning");
    let mut offered = vec![];
    let mut answer = in_order(vec![a, ring, b, stone]);
    modal(&mut g, c, reckoning_mode(2, 2), |g| {
        offered.extend(object_targets(g));
        answer(g)
    });
    for x in [a, ring] {
        assert_eq!(zone(&g, x), Zone::Graveyard);
    }
    for x in [b, stone] {
        assert_eq!(zone(&g, x), Zone::Battlefield);
        assert_eq!(g.obj(x).controller, 0);
    }
    for x in [land, spell, theirs] {
        assert!(
            !offered.contains(&x),
            "nonland permanent cards in your graveyard only"
        );
    }
    assert!(offered.iter().all(|&x| !g.def_of(x).types.land));
}

#[test]
fn moment_of_reckoning_takes_any_number_up_to_four() {
    let mut g = game2();
    let own = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Moment of Reckoning");
    let offered: Vec<u8> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::CastModal(x, m) if x == c => Some(m),
            _ => None,
        })
        .collect();
    // No cards in the graveyard: destroys only (all of them may name the same permanent), or none.
    let mut want: Vec<u8> = (0..=4).map(|d| reckoning_mode(d, 0)).collect();
    want.sort_unstable();
    assert_eq!(offered, want);
    modal(&mut g, c, reckoning_mode(0, 0), first);
    assert_eq!((zone(&g, own), zone(&g, c)), (Zone::Battlefield, Zone::Graveyard));
}

#[test]
fn moment_of_reckoning_may_name_one_target_twice() {
    let mut g = game2();
    // Blastoneuron sees cards leave its controller's graveyard: destroying the same permanent again
    // must do nothing, not move the card a second time.
    put(&mut g, 1, "Blastoneuron");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Moment of Reckoning");
    modal(&mut g, c, reckoning_mode(2, 0), in_order(vec![bear, bear]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40], "nothing left a graveyard");

    let mut g = game2();
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Moment of Reckoning");
    modal(&mut g, c, reckoning_mode(0, 2), in_order(vec![bear, bear]));
    assert_eq!(zone(&g, bear), Zone::Battlefield);
}
