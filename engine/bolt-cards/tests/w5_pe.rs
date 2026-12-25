//! Cards push 5, lane PE: Commander precon cards (src/scripts/w5_pe.rs). Helpers from handoff/push4/test_helpers.rs.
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
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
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

// ---- Helpers of this lane ----

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Declares `attackers` at player `q` (or at the only defender), then resolves the triggers.
fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

/// Answers with the first of `want` that is legal now, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// The legal actions that activate an ability of `id`.
fn activations(g: &Game, id: ObjId) -> Vec<Action> {
    g.legal_actions()
        .into_iter()
        .filter(|a| match *a {
            Action::Activate(x, _) | Action::ActivateWith(x, _, _) => x == id,
            Action::ActivateX { id: x, .. } => x == id,
            _ => false,
        })
        .collect()
}

// ---- The cards ----

#[test]
fn scaretiller_returns_a_land_from_the_graveyard_when_it_attacks() {
    let mut g = game2();
    let s = put(&mut g, 0, "Scaretiller");
    let forest = graveyard(&mut g, 0, "Forest");
    attack_with(
        &mut g,
        &[s],
        1,
        prefer(vec![Action::Mode(1), Action::Target(obj(forest))]),
    );
    assert_eq!(zone(&g, forest), Zone::Battlefield);
    assert!(g.obj(forest).tapped, "it returns tapped");
    assert_eq!(g.obj(forest).controller, 0);
}

#[test]
fn scaretiller_may_put_a_land_from_hand_tapped() {
    let mut g = game2();
    let s = put(&mut g, 0, "Scaretiller");
    let island = hand(&mut g, 0, "Island");
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    attack_with(
        &mut g,
        &[s],
        1,
        prefer(vec![Action::Mode(0), Action::Pick(island), Action::Yes]),
    );
    assert_eq!(zone(&g, island), Zone::Battlefield);
    assert!(g.obj(island).tapped);
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands + 1);
    // Declining leaves the hand alone.
    let mut g = game2();
    let s = put(&mut g, 0, "Scaretiller");
    let island = hand(&mut g, 0, "Island");
    attack_with(&mut g, &[s], 1, prefer(vec![Action::Mode(0), Action::No]));
    assert_eq!(zone(&g, island), Zone::Hand);
}

#[test]
fn orims_thunder_kicked_deals_the_destroyed_permanents_mana_value() {
    let mut g = game2();
    let stone = put(&mut g, 1, "Mind Stone");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Orim's Thunder");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, pick(vec![obj(stone), obj(bears)]));
    assert_eq!(zone(&g, stone), Zone::Graveyard);
    assert_eq!(
        zone(&g, bears),
        Zone::Graveyard,
        "2 damage from Mind Stone's mana value"
    );
    // Unkicked: only the destroy.
    let mut g = game2();
    let stone = put(&mut g, 1, "Mind Stone");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Orim's Thunder");
    cast_with(&mut g, c, pick(vec![obj(stone)]));
    assert_eq!(zone(&g, stone), Zone::Graveyard);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(g.obj(bears).damage, 0);
}

#[test]
fn orims_thunder_kicked_one_damage_for_a_sol_ring_leaves_a_bear() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Orim's Thunder");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, pick(vec![obj(ring), obj(bears)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(g.obj(bears).damage, 1);
}

#[test]
fn ancient_excavation_draws_the_hand_size_then_discards_as_many() {
    let mut g = game2();
    for name in ["Grizzly Bears", "Sol Ring", "Murder"] {
        hand(&mut g, 0, name);
    }
    let c = hand(&mut g, 0, "Ancient Excavation");
    let h = hand_len(&g, 0) - 1;
    let (lib, yard) = (g.players[0].library.len(), g.players[0].graveyard.len());
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].library.len(), lib - h, "drew {h}");
    assert_eq!(hand_len(&g, 0), h, "and discarded {h}");
    assert_eq!(g.players[0].graveyard.len(), yard + h + 1);
}

#[test]
fn ancient_excavation_basic_landcycles() {
    let mut g = game2();
    g.players[0].library.clear();
    for _ in 0..3 {
        g.add_card(0, cid("Island"), Zone::Library);
    }
    let c = hand(&mut g, 0, "Ancient Excavation");
    let n = activations(&g, c);
    assert_eq!(n.len(), 1, "{n:?}");
    let before: Vec<ObjId> = g.players[0].hand.iter().copied().filter(|&x| x != c).collect();
    act(&mut g, n[0]);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    settle(&mut g);
    let new: Vec<ObjId> = g.players[0]
        .hand
        .iter()
        .copied()
        .filter(|x| !before.contains(x))
        .collect();
    assert_eq!(new.len(), 1);
    assert_eq!(g.def_of(new[0]).name, "Island");
    assert_eq!(g.players[0].library.len(), 2);
}

#[test]
fn celestial_archon_bestowed_then_a_creature_again() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Celestial Archon");
    act(&mut g, Action::CastAlternative(c));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(bears));
    assert_eq!((g.power(bears), g.toughness(bears)), (6, 6));
    let k = g.keywords(bears);
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::FIRST_STRIKE));
    assert!(!g.types_of(c).creature);
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![obj(bears)]));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert!(g.types_of(c).creature);
    assert_eq!((g.power(c), g.toughness(c)), (4, 4));
    let k = g.keywords(c);
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::FIRST_STRIKE));
}

#[test]
fn sever_the_bloodline_exiles_every_creature_of_that_name_and_flashes_back() {
    let mut g = game_with(2, 8);
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Sever the Bloodline");
    cast_with(&mut g, c, pick(vec![obj(a)]));
    assert_eq!([a, b, mine].map(|x| zone(&g, x)), [Zone::Exile; 3]);
    assert_eq!(zone(&g, elves), Zone::Battlefield);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, pick(vec![obj(elves)]));
    assert_eq!(zone(&g, elves), Zone::Exile);
    assert_eq!(zone(&g, c), Zone::Exile, "flashback exiles it");
}

#[test]
fn sai_makes_thopters_and_draws_for_two_named_artifacts() {
    let mut g = game2();
    let sai = put(&mut g, 0, "Sai, Master Thopterist");
    let ring = hand(&mut g, 0, "Sol Ring");
    cast_with(&mut g, ring, first);
    let thopters = tokens(&g, 0, "Thopter");
    assert_eq!(thopters.len(), 1);
    let t = thopters[0];
    assert_eq!((g.power(t), g.toughness(t)), (1, 1));
    assert!(g.keywords(t).has(Keywords::FLYING));
    assert!(g.types_of(t).artifact && g.types_of(t).creature);
    assert_eq!(g.colors_of(t), [false; 5]);
    // A creature spell that isn't an artifact makes nothing.
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert_eq!(tokens(&g, 0, "Thopter").len(), 1);
    // The player names both artifacts.
    let keep = put(&mut g, 0, "Mind Stone");
    let with_ring: Vec<Action> = activations(&g, sai)
        .into_iter()
        .filter(|a| matches!(a, Action::ActivateWith(_, _, v) if *v == ring))
        .collect();
    assert_eq!(with_ring.len(), 1, "{:?}", activations(&g, sai));
    let h = hand_len(&g, 0);
    act(&mut g, with_ring[0]);
    assert!(g.legal_actions().contains(&Action::Pick(keep)));
    act(&mut g, Action::Pick(t));
    settle(&mut g);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert!(tokens(&g, 0, "Thopter").is_empty());
    assert_eq!(zone(&g, keep), Zone::Battlefield);
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn phoenix_down_returns_a_small_creature_card_tapped() {
    let mut g = game2();
    let pd = put(&mut g, 0, "Phoenix Down");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Activate(pd, 0));
    assert_eq!(object_targets(&g), vec![bears], "mana value 4 or less");
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(zone(&g, pd), Zone::Exile, "exiled as the cost");
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert!(g.obj(bears).tapped);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

#[test]
fn phoenix_down_exiles_a_zombie() {
    let mut g = game2();
    let pd = put(&mut g, 0, "Phoenix Down");
    let z = put(&mut g, 1, "Gravecrawler");
    put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(pd, 1));
    assert_eq!(object_targets(&g), vec![z], "Skeletons, Spirits and Zombies only");
    run(&mut g, pick(vec![obj(z)]));
    assert_eq!(zone(&g, z), Zone::Exile);
}

#[test]
fn phthisis_destroys_and_its_controller_loses_power_plus_toughness_at_four_seats() {
    let mut g = multi(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let c = hand(&mut g, 0, "Phthisis");
    let before = life(&g);
    cast_with(&mut g, c, pick(vec![obj(angel)]));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
    let now = life(&g);
    assert_eq!(now[2], before[2] - 8, "4 + 4");
    for p in [0, 1, 3] {
        assert_eq!(now[p], before[p], "seat {p}");
    }
}

#[test]
fn phthisis_reads_the_controller_not_the_owner() {
    let mut g = multi(4);
    let angel = put(&mut g, 3, "Serra Angel");
    g.objects[angel.0 as usize].controller = 2;
    let c = hand(&mut g, 0, "Phthisis");
    let before = life(&g);
    cast_with(&mut g, c, pick(vec![obj(angel)]));
    let now = life(&g);
    assert_eq!((now[2], now[3]), (before[2] - 8, before[3]));
}

#[test]
fn phthisis_can_be_suspended() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Phthisis");
    let n = activations(&g, c);
    assert_eq!(n.len(), 1, "{n:?}");
    act(&mut g, n[0]);
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Exile);
    assert_eq!(g.obj(c).time_counters, 5);
}

#[test]
fn every_lane_w5_pe_card_is_supported() {
    // Parked, one line per card:
    // Together Forever: [needs:other] "when that creature dies this turn, return that card to its owner's hand" (the delayed dies trigger carries no card; Saffi's only fires for cards you own).
    // Duplicant: [needs:other] P/T and creature types of the last creature card exiled with it.
    // Rise from the Grave: [needs:other] reanimate from any graveyard as a black Zombie (ReanimateWithSubtype adds no colour).
    // Bonder's Ornament: [needs:branch] each player who controls a permanent named Bonder's Ornament draws.
    // Palace Jailer: [needs:other] exile until an opponent becomes the monarch.
    // Sylvan Offering: [needs:multiplayer][needs:token=X/X green Treefolk] the chosen opponent creates the X/X Treefolk and X 1/1 green Elf Warriors (MpPa has only draw and untap).
    // Find // Finality: [needs:choice] "you may put two +1/+1 counters on a creature you control", then all creatures get -4/-4.
    // Rampant Rejuvenator: [needs:count] up to X basic lands onto the battlefield untapped, X its last-known power.
    // Tocasia's Welcome: [needs:other] "one or more creatures you control with mana value 3 or less enter" that triggers only once each turn.
    // Deathmist Raptor: [needs:other] megamorph and "whenever a permanent you control is turned face up" from the graveyard, face up or face down.
    // Avatar of Slaughter: [needs:other] all creatures have double strike and attack each combat if able (no must-attack static).
    // Aethermage's Touch: [needs:other] the put creature gains "at the beginning of your end step, return this creature to its owner's hand"; rest on the bottom in any order.
    // Grave Upheaval: [needs:other] reanimate from any graveyard with haste for good (no lasting haste grant).
    // Curse of Bounty: [needs:multiplayer] untap all nonland permanents of you and of each opponent attacking the enchanted player.
    // Boreas Charger: [needs:count][needs:choice] choose an opponent with more lands, Plains by the difference, one to the battlefield and the rest to hand.
    // Nissa, Steward of Elements: [needs:count] enters with X loyalty; 0 compares mana value with its loyalty; -6 lands become 5/5 flying haste Elementals.
    // Rousing Refrain: [needs:count][needs:other] {R} per card in target opponent's hand kept until end of turn, then exiled with three time counters.
    // Misleading Signpost: [needs:other] reselect which player or permanent an attacking creature attacks.
    // Rikku, Resourceful Guardian: [needs:counters] "whenever you put one or more counters on a creature" unblockable by opponents' creatures; move a counter between targets.
    // Ultimate Magic: Holy: [needs:branch] "if this spell was cast from exile" for the damage prevention.
    // Summoning Materia: [needs:zone-cast] look at the top card any time; cast creature spells from the top while attached.
    // Coin of Fate: [needs:choice] an opponent chooses one of the two exiled cards.
    // Krile Baldesion: [needs:other] target creature card with mana value equal to the cast spell's, once each turn.
    // Legion Warboss: [needs:other][needs:keyword-trigger] the Goblin token attacks this combat if able; mentor.
    // Opportunistic Dragon: [needs:other] control while it remains, and that permanent loses all abilities and can't attack or block.
    // Kheru Spellsnatcher: [needs:zone-cast] cast the countered, exiled card free for as long as it remains exiled.
    // Demon of Fate's Design: [needs:cost] once each turn, cast an enchantment by paying life equal to its mana value; sacrifice another enchantment with its mana value as X.
    // Shared Trauma: [needs:other] join forces mill (only JoinForcesDraw and JoinForcesBasics exist).
    // Mana-Charged Dragon: [needs:other] join forces +X/+0 on attack or block.
    // Basandra, Battle Seraph: [needs:other] players (not only opponents) can't cast spells during combat; target creature attacks this turn if able.
    // Lazotep Quarry: [needs:cost] "{X}{2}, {T}, Sacrifice a Desert": an {X} ability is offered with no sacrifice victim (sacrifice_subtype is ignored for X costs).
    // Intet, the Dreamer: [needs:zone-cast] pay {2}{U}, exile the top card face down, play it free while Intet remains.
    // Sydri, Galvanic Genius: [needs:other] a noncreature artifact becomes a mana-value/mana-value creature until end of turn (only Karn's until-your-next-turn exists).
    // Surveyor's Scope: [needs:count] players who control at least two more lands than you.
    // Goblin Welder: [needs:other] simultaneous artifact swap, both targets in the same player's control and graveyard.
    // Siege Behemoth: [needs:other] while attacking, each creature you control may assign damage as though unblocked (only Zilortha's non-Human version).
    // Grave Sifter: [needs:choice][needs:multiplayer] each player chooses a creature type and returns any number of those cards.
    for name in bolt_cards::scripts::W5_PE_SCRIPTED {
        supported(name);
    }
}
