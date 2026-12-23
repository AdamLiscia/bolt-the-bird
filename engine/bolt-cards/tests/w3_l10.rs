//! Cards push 3, lane L10. Scripts in src/scripts/w3_l10.rs. Helpers copied from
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.

#[test]
fn every_lane_w3_l10_card_is_supported() {
    // Parked (each needs a bolt-core piece or a new token): Stella Lee (no "cast three or more
    // spells this turn" activation condition), Tenza (no "as long as equipped is legendary/red"
    // static), Nalfeshnee (no permanent-spell copy gaining haste and end-step sacrifice), Silvan
    // Reveler (no discard-a-land-to-battlefield loot), Rune of Sustenance (no Equipment-grants-
    // lifelink branch), Lavabrink Venturer (no odd/even mana-value protection), Sorin, Imperious
    // Bloodlord (no may-sacrifice-a-Vampire reflexive, no Vampire-only put-from-hand), Coastline
    // Marauders (no encore, no pump per defender's land), Mirror of Life Trapping (no if-cast
    // exile-and-swap), Repulsive Mutation (no counter unless pays greatest power), Ob Nixilis,
    // Captive Kingpin (no "lose exactly 1 life" trigger), Synthetic Destiny (no delayed reveal
    // for that many creatures), Sidar Kondo (no flanking, no power-2 block restriction), Alms
    // Collector (no draw replacement), Nils (no per-player counter targets, no counter attack
    // tax), Heliod's Intervention (only "up to X" targets, no twice-X life), Drana, Kalastria
    // Bloodchief (no -0/-X slot with +X/+0 self), Seven of Nine (no reflexive on a nonland
    // discard), Teysa, Envoy of Ghosts (no protection from creatures on itself), Wreck and Rebuild
    // (no mill-then-land-from-graveyard), Grist (no non-battlefield creature type, no repeat-mill
    // loop), Fell Shepherd (no return of creatures died this turn), Doc Aurlock (no graveyard/exile
    // discount, no plot), Savai Thundermane (no "whenever you cycle a card"), Savvy Trader (no
    // exile-and-play-permanent-card, no not-from-hand discount), Jaya's Phoenix (no loyalty-ability
    // copy, no planeswalker-cast return), Desdemona (no granted escape), Soaring Thought-Thief (no
    // opponent-eight-in-graveyard static), Akki Battle Squad (no modified untap + extra combat),
    // Xathrid Demon (no sacrifice-other-then-lose-power upkeep), Gemcutter Buccaneer (no Treasures
    // as Equipment), Altar of the Goyf (no attacks-alone pump by card types),
    // Black Bolt (no "that player" for a self-targeted trigger in multiplayer), Kimahri (no
    // become-a-copy except), Anje Falkenrath (no "if it has madness" discard trigger), Gorgon
    // Recluse (no block-trigger end-of-combat destroy), Nightshade Assassin (no reveal X black
    // cards), Vexilus Praetor (no commanders-protection-from-everything), Skyclave Shade (no
    // landfall cast from graveyard), Trench Gorger (no exile-lands-set-base-P/T), Maestros
    // Confluence (monocolored isn't checked on graveyard cards), Celestial Crusader (no other-white-
    // creatures, anyone's, scope), Trap the Trespassers (no secret council), Diffusion Sliver (no
    // counter-the-targeting-spell-unless-pays), Hierophant Bio-Titan (no remove-counters cost
    // reduction), Prowling Geistcatcher (no exile-sacrificed, return-on-leave), Jocasta (no
    // commander damage or commander-attack graveyard triggers), Chant of Vitu-Ghazi (no prevent-
    // creature-damage-gain-that-much), Haunted One (no shares-a-creature-type pump), Curse of
    // Vengeance (no spite counters, no enchanted-player-loses trigger), Assemble the Entmoot (no
    // life-gained X/X Treefolk), The Indomitable (no cast from graveyard with three tapped
    // Pirates/Vehicles), Sibylline Soothsayer (no reveal-until-and-suspend), Peema Aether-Seer (no
    // energy by greatest power, no must-block).
    // Token parks: Thranduil, Sindarin Liege ("a 1/1 green Elf creature token"; Silvan Rally also
    // needs mill-four-pick-two-lands), Farid, Enterprising Salvager ("a colorless artifact token
    // named Scrap", no abilities; its modal activated ability not checked further).
    for name in bolt_cards::scripts::W3_L10_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Yes to any may, else the first target of `want` offered, else the first legal action.
fn yes_then(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut pick = pick(want);
    move |g: &Game| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            pick(g)
        }
    }
}

#[test]
fn goblin_chirurgeon_sacrifices_a_goblin_to_shield_a_creature() {
    let mut g = game2();
    let c = put(&mut g, 0, "Goblin Chirurgeon");
    let goblin = put(&mut g, 0, "Skirk Prospector");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(c, 0, goblin));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(goblin).zone, Zone::Graveyard);
    assert!(g.obj(bears).regen_shields.1 > 0, "a shield");
}

#[test]
fn might_of_the_meek_pumps_only_with_a_mouse_and_draws() {
    for mouse in [false, true] {
        let mut g = game2();
        if mouse {
            put(&mut g, 0, "Steelburr Champion");
        }
        let bears = put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Might of the Meek");
        let n = hand_len(&g, 0);
        cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
        assert!(g.keywords(bears).has(Keywords::TRAMPLE));
        assert_eq!(g.power(bears), if mouse { 3 } else { 2 });
        assert_eq!(hand_len(&g, 0), n, "cast one, drew one");
    }
}

#[test]
fn brilliant_wings_flies_and_moves_to_an_entering_creature() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let w = hand(&mut g, 0, "Brilliant Wings");
    cast_with(&mut g, w, pick(vec![Target::Object(a)]));
    assert!(g.keywords(a).has(Keywords::FLYING) && g.keywords(a).has(Keywords::HEXPROOF));
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, yes_then(vec![Target::Object(b)]));
    assert_eq!(g.obj(w).attached_to.map(|x| x.0), Some(b));
    assert!(g.keywords(b).has(Keywords::FLYING));
    assert!(!g.keywords(a).has(Keywords::FLYING));
}

#[test]
fn vat_of_rebirth_gathers_oil_and_reanimates() {
    let mut g = game2();
    let vat = put(&mut g, 0, "Vat of Rebirth");
    let seer = put(&mut g, 0, "Viscera Seer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(seer, 0, bears));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(vat).kind_counters, 1);
    assert!(
        !g.legal_actions().contains(&Action::Activate(vat, 0)),
        "one oil counter"
    );
    g.objects[vat.0 as usize].kind_counters = 4;
    act(&mut g, Action::Activate(vat, 0));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(vat).kind_counters, 0);
}

#[test]
fn lorien_revealed_draws_three_or_islandcycles() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Lórien Revealed");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n + 2);
    let c = hand(&mut g, 0, "Lórien Revealed");
    let island = g.add_card(0, cid("Island"), Zone::Library);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, yes_then(vec![Target::Object(island)]));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.obj(island).zone, Zone::Hand);
}

#[test]
fn pile_on_destroys_a_creature() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Pile On");
    cast_with(&mut g, c, pick(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

#[test]
fn angelic_chorus_gains_life_equal_to_toughness() {
    let mut g = game2();
    put(&mut g, 0, "Angelic Chorus");
    let before = life(&g)[0];
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(life(&g)[0], before + 2);
}

#[test]
fn myrsmith_pays_one_for_a_myr() {
    let mut g = game2();
    put(&mut g, 0, "Myrsmith");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, yes_or_first);
    assert_eq!(tokens(&g, 0, "Myr").len(), 1);
}

#[test]
fn patriot_pumps_and_shields_another_creature() {
    let mut g = game2();
    let p = put(&mut g, 0, "Patriot, Shield Wielder");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(p, 0));
    assert!(!object_targets(&g).contains(&p), "another");
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 4);
    assert!(g.keywords(b).has(Keywords::HEXPROOF));
}

#[test]
fn cave_of_temptation_sacrifices_for_two_counters() {
    let mut g = game2();
    let cave = put(&mut g, 0, "Cave of Temptation");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(cave, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).counters, 2);
    assert_eq!(g.obj(cave).zone, Zone::Graveyard);
}

#[test]
fn pre_war_formalwear_returns_and_suits_up_a_small_creature() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let f = hand(&mut g, 0, "Pre-War Formalwear");
    cast_with(&mut g, f, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
    assert_eq!(g.power(b), 4);
    assert!(g.keywords(b).has(Keywords::VIGILANCE));
}

#[test]
fn elder_owyn_lyons_returns_an_artifact_card() {
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let o = hand(&mut g, 0, "Elder Owyn Lyons");
    cast_with(&mut g, o, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Hand);
}

#[test]
fn deny_reality_bounces_a_permanent() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Deny Reality");
    cast_with(&mut g, c, yes_then(vec![Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Hand);
}
