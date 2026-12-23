//! Cards push 3, lane L15. Scripts in src/scripts/w3_l15.rs. Helpers copied from
//! tests/w2_l8.rs (from tests/trc_tb.rs).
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

#[test]
fn every_lane_w3_l15_card_is_supported() {
    // Parked (each needs a bolt-core piece or a new token): Devil's Play (Action::CastFlashback
    // casts at X 0, never through cast_maybe_x), Boggart Shenanigans (no "another Goblin you
    // control put into a graveyard from the battlefield", noncreature Goblins included), Lathiel
    // (no targeted distribute up to life gained), Gempalm Incinerator (no damage per Goblins on the
    // battlefield, anyone's), Phelia (no return-at-end-step with a counter if it came back under
    // you), Bishop of Binding (no pump by the exiled card's power), Goblin Piledriver (no pump per
    // other attacking Goblin), Ironheart (no "noncreature spells you cast have improvise"),
    // Amphibian Downpour (no storm copies of an Aura), Leaf-Crowned Elder (Descendants' Path shares
    // with any creature you control, not this one, and casts only creatures, not play), Bomat
    // Courier (no linked face-down exile pile to hand), Kudo (no base P/T + Bear static on every
    // other creature), Hellkite Igniter (no self pump per artifact you control), Scythe Specter (no
    // greatest-discarded-mana-value loss), Fallen Shinobi (no play-two-free from the damaged
    // player's top), Intet (no pay-then-face-down exile playable while it stays), Silverquill
    // Lecturer (no demonstrate), Dance with Calamity (no repeated exile under a total), Avatar of
    // Woe (no cost reduction for ten creature cards in all graveyards), Esix (no token replacement
    // with copies), Deploy to the Front (no tokens per creature on the battlefield), Catti-brie (no
    // counters per attached Equipment, no remove-all-counters cost), The Reaper (no take-once-each-
    // turn of an opponent's creature with a -1/-1 counter), Borderland Explorer (no each-player
    // discard-then-search), Acquired Mutation (rad counters from an Aura trigger go to the Aura
    // controller's opponent, not the enchanted attacker's defending player), Planar Chaos (no coin
    // flips per spell), Arlinn (no daybound, no flash-creatures-until-your-next-turn), Traverse
    // Eternity (no draw by greatest historic mana value), Zimone (no prime-lands check; Primo token
    // "Primo, the Indivisible", legendary 0/0 green and blue Fractal creature token, not grown),
    // Mask of the Schemer (no connive by combat damage dealt), Gavi (no free first cycling each
    // turn), Panther Habit (no damage-to-counters replacement on the equipped creature), Dark
    // Salvation (no -1/-1 per Zombie the target player controls), Departed Deckhand (no "can't be
    // blocked except by Spirits"), Azlask (no pump by experience counters, no granted annihilator),
    // Soul of Eternity (no encore), Gollum (no "dealt combat damage this game by Gollum" memory),
    // Anowon (no Rogue-batch combat damage mill-per-damage), Birth of the
    // Imperium (no draw per opponent with fewer creatures; token "2/2 white Astartes Warrior with
    // vigilance" not checked as grown), Fey Steed (YourCreatureTargetedByOpponent counts creature
    // spells, misses planeswalkers), Towering Titan (no counters by total toughness of others),
    // Bigger on the Inside (no granted mana-plus-cascade ability), Archivist of Gondor (no
    // commander-combat-damage trigger, no monarch's-end-step draw), Human Torch (no noncreature-
    // spell-this-turn combat check, no damage-mirroring), Notorious Throng (no tokens per damage to
    // opponents this turn), Extinction Event (no odd mana value filter), Xander's Pact (no cast
    // for life from opponents' exiled tops), Hatut Zeraze Strike Force (no copy per commander
    // cast), Silumgar Assassin (no megamorph, no greater-power can't-block), Cryptic Trilobite (no
    // ability-only {C}{C} from removing a counter), The Parting of the Ways (no time travel).
    for name in bolt_cards::scripts::W3_L15_SCRIPTED {
        supported(name);
    }
}

#[test]
fn fiery_confluence_two_pings_and_a_burn() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Fiery Confluence");
    act(&mut g, Action::CastModal(c, 1)); // 1 to each creature twice, 2 to each opponent
    settle(&mut g);
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 38]);
}

#[test]
fn riddles_in_the_dark_splits_four_cards() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Riddles in the Dark");
    let before = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    let after = hand_len(&g, 0) + g.players[0].graveyard.len();
    assert_eq!(
        after,
        before - 1 + 4 + 1,
        "four cards split, Riddles in the graveyard"
    );
}

#[test]
fn vampiric_dragon_grows_when_its_ping_kills() {
    let mut g = game2();
    let dragon = put(&mut g, 0, "Vampiric Dragon");
    let elf = put(&mut g, 1, "Llanowar Elves");
    act(&mut g, Action::Activate(dragon, 0));
    run(&mut g, pick(vec![Target::Object(elf)]));
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    assert_eq!(g.power(dragon), 6);
}

#[test]
fn venomcrawler_grows_when_another_creature_dies() {
    let mut g = game2();
    let v = put(&mut g, 0, "Venomcrawler");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![Target::Object(bear)]));
    assert_eq!(g.power(v), 3);
    assert!(g.keywords(v).has(Keywords::LIFELINK));
}

#[test]
fn skittering_invasion_makes_five_spawn() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Skittering Invasion");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 5);
}

#[test]
fn cruel_revival_kills_and_returns_a_zombie() {
    let mut g = game2();
    let bear = put(&mut g, 1, "Grizzly Bears");
    let ghoul = graveyard(&mut g, 0, "Diregraf Ghoul");
    let c = hand(&mut g, 0, "Cruel Revival");
    cast_with(&mut g, c, pick(vec![Target::Object(bear), Target::Object(ghoul)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
    assert_eq!(g.obj(ghoul).zone, Zone::Hand);
}

#[test]
fn sarah_jane_smith_investigates_once_a_turn() {
    let mut g = game2();
    put(&mut g, 0, "Sarah Jane Smith");
    let a = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, a, first);
    let b = hand(&mut g, 0, "Mind Stone");
    cast_with(&mut g, b, first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn deepfire_elemental_destroys_mana_value_x() {
    let mut g = game2();
    let e = put(&mut g, 0, "Deepfire Elemental");
    let bear = put(&mut g, 1, "Grizzly Bears");
    act(
        &mut g,
        Action::ActivateX {
            id: e,
            n: 0,
            victim: None,
            x: 2,
        },
    );
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}

#[test]
fn root_elemental_unmorphs_and_puts_a_creature() {
    let mut g = game2();
    let r = hand(&mut g, 0, "Root Elemental");
    act(&mut g, Action::CastAlternative(r)); // face down for {3}
    run(&mut g, first);
    let bear = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(r, 0)); // turn it face up for {5}{G}{G}
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
    assert_eq!(g.power(r), 6);
}

#[test]
fn aeronaut_admiral_gives_vehicles_flying() {
    let mut g = game2();
    put(&mut g, 0, "Aeronaut Admiral");
    let v = put(&mut g, 0, "Cultivator's Caravan");
    assert!(g.keywords(v).has(Keywords::FLYING));
}

fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => first(g),
    };
    act(g, a);
}

/// Steps (first legal answers) until `p`'s free-cast window opens.
fn to_free_cast(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::FreeCast(p) {
        guard += 1;
        assert!(guard < 500, "no free cast at {:?} {:?}", g.pending, g.decision);
        step(g);
    }
}

#[test]
fn hormagaunt_horde_is_ravenous_and_returns_on_landfall() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Hormagaunt Horde");
    act(&mut g, Action::CastX(h, 2));
    settle(&mut g);
    assert_eq!(g.obj(h).counters, 2);
    let gy = graveyard(&mut g, 0, "Hormagaunt Horde");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(gy).zone, Zone::Hand, "paid {{2}}{{G}}");
}

#[test]
fn defacing_duskmage_is_prepared_by_an_opponents_second_draw() {
    let mut g = game2();
    let d = put(&mut g, 0, "Defacing Duskmage");
    assert!(!g.is_prepared(d));
    let skeins = hand(&mut g, 0, "Vision Skeins");
    cast_with(&mut g, skeins, first);
    assert!(g.is_prepared(d));
    let cards = hand_len(&g, 0);
    act(&mut g, Action::CastOmen(d));
    settle(&mut g);
    assert!(!g.is_prepared(d));
    assert_eq!(hand_len(&g, 0), cards + 2);
    assert_eq!(life(&g), vec![38, 38]);
}

#[test]
fn into_the_time_vortex_cascades_and_rebounds() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Into the Time Vortex");
    act(&mut g, Action::Cast(c));
    assert!(
        !g.triggered.is_empty() || g.items.len() > 1,
        "the cascade trigger"
    );
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Exile, "rebound");
}

#[test]
fn kona_puts_a_permanent_in_main_two_if_tapped() {
    let mut g = game2();
    let k = put(&mut g, 0, "Kona, Rescue Beastie");
    g.objects[k.0 as usize].tapped = true;
    let bear = hand(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| g.step == Step::Main2);
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bear)) {
            Action::Pick(bear)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(bear).zone, Zone::Battlefield);
}

#[test]
fn wrexial_casts_a_spell_from_the_damaged_players_graveyard() {
    let mut g = game2();
    let w = put(&mut g, 0, "Wrexial, the Risen Deep");
    let bolt = graveyard(&mut g, 1, "Lightning Bolt");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(w));
    act(&mut g, Action::FinishAttacks);
    to_free_cast(&mut g, 0);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 40 - 5 - 3);
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
}

#[test]
fn arcane_heist_casts_an_opponents_spell_and_ciphers() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let bolt = graveyard(&mut g, 1, "Lightning Bolt");
    let h = hand(&mut g, 0, "Arcane Heist");
    act(&mut g, Action::Cast(h));
    act(&mut g, Action::Target(Target::Object(bolt)));
    to_free_cast(&mut g, 0);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [
            Action::Target(Target::Player(1)),
            Action::Yes,
            Action::Pick(bear),
            Action::Target(Target::Object(bear)),
        ]
        .into_iter()
        .find(|a| l.contains(a))
        .unwrap_or(l[0])
    });
    assert_eq!(life(&g)[1], 37);
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
    assert_eq!(g.obj(h).zone, Zone::Exile, "encoded on the Bears");
}

#[test]
fn spelltithe_enforcer_taxes_an_opponents_spell_with_a_sacrifice() {
    let mut g = game2();
    put(&mut g, 0, "Spelltithe Enforcer");
    turn_of(&mut g, 4, 1);
    let before = g.permanents(1).count();
    let bear = hand(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Cast(bear));
    run(&mut g, no_or_first);
    assert_eq!(
        g.permanents(1).count(),
        before,
        "the Bears in, one permanent sacrificed"
    );
}
