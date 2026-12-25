//! Cards push 5, lane AE: the cards it scripted (src/scripts/w5_ae.rs). Helpers from handoff/push4/test_helpers.rs.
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

const C: [bool; 5] = [false; 5];
const W: [bool; 5] = [true, false, false, false, false];
const U: [bool; 5] = [false, true, false, false, false];
const B: [bool; 5] = [false, false, true, false, false];
const R: [bool; 5] = [false, false, false, true, false];
const BG: [bool; 5] = [false, false, true, false, true];
const G: [bool; 5] = [false, false, false, false, true];
const UB: [bool; 5] = [false, true, true, false, false];

/// The card number of a grown token in the CMD pool, which lists every one in `GROWN_TOKENS` order.
fn grown(key: &str) -> usize {
    let set = set("CMD").unwrap();
    let keys = bolt_cards::scripts::GROWN_TOKENS;
    assert_eq!(set.grown_tokens.len(), keys.len(), "a row for each");
    let k = keys.iter().position(|&x| x == key);
    set.grown_tokens[k.unwrap_or_else(|| panic!("{key}"))]
}

/// A grown token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, key: &str) -> ObjId {
    let id = g.add_card(p, grown(key), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Kills `victim` with player 0's Murder, then resolves the whole stack.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(victim)));
    run(g, f);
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

/// Through combat damage to the second main phase, no blocks, triggers answered with the first choice.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
}

// ---- The grown tokens ----

/// A token as the card that makes it prints it.
struct Print {
    key: &'static str,
    /// A card in the pool that makes it, and the words of that card's text that describe it.
    maker: (&'static str, &'static str),
    name: &'static str,
    subtypes: &'static [&'static str],
    colors: [bool; 5],
    pt: (i32, i32),
    keywords: Keywords,
    artifact: bool,
}

// ---- Lane AE cards ----

/// To seat 0's end step, with the end-step triggers put on the stack (not yet resolved).
fn to_end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End
            && (!g.items.is_empty() || !g.triggered.is_empty() || g.pending != Pending::Priority(0))
    });
}

#[test]
fn dauthi_slayer_must_attack_and_has_shadow() {
    supported("Dauthi Slayer");
    let mut g = game2();
    let d = put(&mut g, 0, "Dauthi Slayer");
    assert!(g.keywords(d).has(Keywords::SHADOW));
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    assert!(
        !g.legal_actions().contains(&Action::FinishAttacks),
        "it attacks if able"
    );
    act(&mut g, Action::Attack(d));
    act(&mut g, Action::FinishAttacks);
    finish_combat(&mut g);
    assert_eq!(life(&g)[1], 38);
}

#[test]
fn abiding_grace_gains_life_or_returns_a_one_drop() {
    supported("Abiding Grace");
    let mut g = game2();
    put(&mut g, 0, "Abiding Grace");
    let elf = graveyard(&mut g, 0, "Llanowar Elves");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    to_end_step(&mut g);
    let mut offered = vec![];
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(1)) {
            return Action::Mode(1);
        }
        offered = object_targets(g);
        Action::Target(obj(elf))
    });
    assert_eq!(offered, vec![elf], "mana value exactly 1");
    assert_eq!(g.obj(elf).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);

    let mut g = game2();
    put(&mut g, 0, "Abiding Grace");
    to_end_step(&mut g);
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(0)) {
            Action::Mode(0)
        } else {
            l[0]
        }
    });
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn branchblight_stalker_gives_two_poison() {
    supported("Branchblight Stalker");
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let s = put(&mut g, 0, "Branchblight Stalker");
        attack_with(&mut g, &[s], q, first);
        finish_combat(&mut g);
        for p in 1..seats {
            let want = if p == q { 2 } else { 0 };
            assert_eq!(g.players[p].poison, want, "{seats} seats, player {p}");
        }
        assert_eq!(life(&g)[q], 37);
    }
}

#[test]
fn desecration_elemental_sacrifices_on_every_players_spell() {
    supported("Desecration Elemental");
    let mut g = multi(4);
    let e = put(&mut g, 0, "Desecration Elemental");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(e).has(Keywords::FEAR));
    // Seat 2 (not next to seat 0) casts a spell on its turn.
    turn_of(&mut g, 5, 2);
    let rite = hand(&mut g, 2, "Lightning Bolt");
    act(&mut g, Action::Cast(rite));
    act(&mut g, Action::Target(Target::Player(2)));
    let mut offered = vec![];
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bears)) {
            offered = l;
            Action::Pick(bears)
        } else {
            l[0]
        }
    });
    assert_eq!(
        offered,
        vec![Action::Pick(e), Action::Pick(bears)],
        "seat 0 chooses"
    );
    let left = [e, bears]
        .iter()
        .filter(|&&x| g.obj(x).zone == Zone::Battlefield)
        .count();
    assert_eq!(left, 1, "one of seat 0's creatures");
    // Its own controller's spell too.
    turn_of(&mut g, 7, 0);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    assert_eq!(g.obj(e).zone, Zone::Graveyard, "its own controller's spell too");
}

#[test]
fn syr_faren_pumps_another_attacker_by_its_power() {
    supported("Syr Faren, the Hengehammer");
    let mut g = game2();
    let faren = put(&mut g, 0, "Syr Faren, the Hengehammer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let idle = put(&mut g, 0, "Llanowar Elves");
    let mut offered = vec![];
    attack_with(&mut g, &[faren, bears], 1, |g| {
        offered = object_targets(g);
        Action::Target(obj(bears))
    });
    assert!(
        offered.contains(&bears) && !offered.contains(&faren) && !offered.contains(&idle),
        "{offered:?}"
    );
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
}

#[test]
fn jhessian_thief_has_prowess_and_draws_on_damage() {
    supported("Jhessian Thief");
    let mut g = multi(4);
    let thief = put(&mut g, 0, "Jhessian Thief");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(3)));
    settle(&mut g);
    assert_eq!(g.power(thief), 2, "prowess");
    let cards = g.players[0].hand.len();
    attack_with(&mut g, &[thief], 2, first);
    finish_combat(&mut g);
    assert_eq!(life(&g), vec![40, 40, 38, 37]);
    assert_eq!(g.players[0].hand.len(), cards + 1);
}

#[test]
fn writhing_necromass_costs_one_less_per_creature_card() {
    supported("Writhing Necromass");
    let mut g = game_with(2, 1); // five lands
    let n = hand(&mut g, 0, "Writhing Necromass");
    assert!(!g.legal_actions().contains(&Action::Cast(n)), "seven mana");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Llanowar Elves");
    graveyard(&mut g, 0, "Lightning Bolt"); // not a creature
    assert!(g.legal_actions().contains(&Action::Cast(n)), "five mana");
    cast_with(&mut g, n, first);
    assert_eq!(g.obj(n).zone, Zone::Battlefield);
    assert!(g.keywords(n).has(Keywords::DEATHTOUCH));
}

#[test]
fn orcish_cannonade_burns_both_ways_and_draws() {
    supported("Orcish Cannonade");
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Orcish Cannonade");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(life(&g)[0], 37);
    assert_eq!(g.players[0].hand.len(), cards); // cast one, drew one
}

#[test]
fn stealth_mission_adds_two_counters_and_unblockable() {
    supported("Stealth Mission");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Stealth Mission");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&theirs), "yours only");
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!(g.obj(bears).counters, 2);
    assert!(g.keywords(bears).has(Keywords::UNBLOCKABLE));
    turn_of(&mut g, 5, 0);
    assert!(!g.keywords(bears).has(Keywords::UNBLOCKABLE), "this turn only");
    assert_eq!(g.power(bears), 4);
}

#[test]
fn fortifying_draught_counts_all_life_gained_this_turn() {
    supported("Fortifying Draught");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.life_gained_this_turn[0] += 3;
    let c = hand(&mut g, 0, "Fortifying Draught");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!(life(&g)[0], 42);
    assert_eq!((g.power(bears), g.toughness(bears)), (7, 7), "3 earlier plus 2");
}

#[test]
fn jade_avenger_gets_bushido_when_blocked() {
    supported("Jade Avenger");
    let mut g = game2();
    let jade = put(&mut g, 0, "Jade Avenger");
    let wall = put(&mut g, 1, "Grizzly Bears");
    attack_with(&mut g, &[jade], 1, first);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    act(
        &mut g,
        Action::Block {
            blocker: wall,
            attacker: jade,
        },
    );
    act(&mut g, Action::FinishBlocks);
    settle(&mut g);
    assert_eq!((g.power(jade), g.toughness(jade)), (4, 4));
    finish_combat(&mut g);
    assert_eq!(
        (g.obj(jade).zone, g.obj(wall).zone),
        (Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn qarsi_sadist_exploits_to_drain_a_far_opponent() {
    supported("Qarsi Sadist");
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let q = hand(&mut g, 0, "Qarsi Sadist");
    cast_with(&mut g, q, |g| {
        let l = g.legal_actions();
        for a in [
            Action::Yes,
            Action::Pick(bears),
            Action::Target(Target::Player(2)),
        ] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![42, 40, 38, 40]);
    // Declined: no drain.
    let mut g = game2();
    let q = hand(&mut g, 0, "Qarsi Sadist");
    cast_with(&mut g, q, no_or_first);
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn cobbled_wings_gives_flying() {
    supported("Cobbled Wings");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let w = hand(&mut g, 0, "Cobbled Wings");
    cast_with(&mut g, w, first);
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert!(g.keywords(bears).has(Keywords::FLYING));
}

#[test]
fn sluggishness_stops_blocks_and_comes_back() {
    supported("Sluggishness");
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let a = hand(&mut g, 0, "Sluggishness");
    act(&mut g, Action::Cast(a));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert!(g.keywords(bears).has(Keywords::CANT_BLOCK));
    murder(&mut g, bears, first);
    assert_eq!(g.obj(a).zone, Zone::Hand, "back to its owner's hand");
    assert!(g.players[0].hand.contains(&a));
}

#[test]
fn torch_fiend_sacrifices_to_destroy_an_artifact() {
    supported("Torch Fiend");
    let mut g = game2();
    let f = put(&mut g, 0, "Torch Fiend");
    let ring = put(&mut g, 1, "Sol Ring");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(f, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&ring) && !offered.contains(&bears));
    act(&mut g, Action::Target(obj(ring)));
    settle(&mut g);
    assert_eq!(
        (g.obj(f).zone, g.obj(ring).zone),
        (Zone::Graveyard, Zone::Graveyard)
    );
}

#[test]
fn leyline_of_vitality_toughens_and_may_gain() {
    supported("Leyline of Vitality");
    assert!(bolt_cards::set("CMD").unwrap().defs[cid("Leyline of Vitality")].leyline);
    let mut g = game2();
    put(&mut g, 0, "Leyline of Vitality");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.toughness(mine), g.toughness(theirs)), (3, 2));
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, yes_or_first);
    assert_eq!(life(&g)[0], 41);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, no_or_first);
    assert_eq!(life(&g)[0], 41, "declined");
}

#[test]
fn young_red_dragon_cant_block_and_makes_treasure_on_its_adventure() {
    supported("Young Red Dragon // Bathe in Gold");
    let mut g = game2();
    let d = hand(&mut g, 0, "Young Red Dragon // Bathe in Gold");
    act(&mut g, Action::CastOmen(d));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    let d2 = put(&mut g, 0, "Young Red Dragon // Bathe in Gold");
    assert!(g.def_of(d2).cant_block && g.keywords(d2).has(Keywords::FLYING));
}

#[test]
fn spire_owl_looks_at_four() {
    supported("Spire Owl");
    let mut g = game2();
    let top: Vec<ObjId> = g.players[0].library.iter().rev().take(4).copied().collect();
    let o = hand(&mut g, 0, "Spire Owl");
    cast_with(&mut g, o, first);
    assert_eq!(g.obj(o).zone, Zone::Battlefield);
    let now: Vec<ObjId> = g.players[0].library.iter().rev().take(4).copied().collect();
    let (mut a, mut b) = (top.clone(), now.clone());
    a.sort();
    b.sort();
    assert_eq!(a, b, "the same four cards, back on top");
}

#[test]
fn searing_spear_deals_three() {
    supported("Searing Spear");
    let mut g = multi(4);
    let s = hand(&mut g, 0, "Searing Spear");
    act(&mut g, Action::Cast(s));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
}

#[test]
fn demonic_vigor_returns_the_dead_creature_to_its_owners_hand() {
    supported("Demonic Vigor");
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let v = hand(&mut g, 0, "Demonic Vigor");
    act(&mut g, Action::Cast(v));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!(g.power(bears), 3);
    murder(&mut g, bears, first);
    assert!(g.players[1].hand.contains(&bears), "its owner's hand");
    assert_eq!(g.obj(v).zone, Zone::Graveyard);
}

#[test]
fn wild_field_scarecrow_finds_up_to_two_basics() {
    supported("Wild-Field Scarecrow");
    let mut g = game2();
    for _ in 0..3 {
        g.add_card(0, cid("Forest"), Zone::Library);
    }
    let s = put(&mut g, 0, "Wild-Field Scarecrow");
    assert!(g.keywords(s).has(Keywords::DEFENDER));
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before + 2);
}

#[test]
fn workhorse_enters_with_four_and_spends_them_for_colorless() {
    supported("Workhorse");
    let mut g = game2();
    let w = hand(&mut g, 0, "Workhorse");
    cast_with(&mut g, w, first);
    assert_eq!((g.obj(w).counters, g.power(w)), (4, 4));
    let pool = g.players[0].pool.len();
    act(&mut g, Action::Activate(w, 0));
    assert!(g.items.is_empty(), "a mana ability");
    assert_eq!((g.obj(w).counters, g.players[0].pool.len()), (3, pool + 1));
}

#[test]
fn form_a_posse_makes_x_mercenaries() {
    supported("Form a Posse");
    let mut g = game2();
    let f = hand(&mut g, 0, "Form a Posse");
    act(&mut g, Action::CastX(f, 3));
    settle(&mut g);
    let made = tokens(&g, 0, "Mercenary");
    assert_eq!(made.len(), 3);
    assert!(made
        .iter()
        .all(|&x| g.obj(x).def == grown("mercenary_1_1_red_pump") && g.colors_of(x) == R));
}

#[test]
fn dross_golem_costs_one_less_per_swamp() {
    supported("Dross Golem");
    let mut g = game_with(2, 1); // one Swamp among five lands
    let d = hand(&mut g, 0, "Dross Golem");
    assert!(
        g.legal_actions().contains(&Action::Cast(d)),
        "four with one Swamp"
    );
    for _ in 0..4 {
        put(&mut g, 0, "Swamp");
    }
    cast_with(&mut g, d, first);
    assert_eq!(g.obj(d).zone, Zone::Battlefield);
    assert!(g.keywords(d).has(Keywords::FEAR));
    let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    assert_eq!(tapped, 0, "five Swamps: free");
}

#[test]
fn birchlore_rangers_taps_two_elves_for_mana() {
    supported("Birchlore Rangers");
    let mut g = game2();
    let r = put(&mut g, 0, "Birchlore Rangers");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let l = g.legal_actions();
    assert!(!l.contains(&Action::ActivateWith(r, 0, bears)), "Elves only");
    let pool = g.players[0].pool.len();
    act(&mut g, Action::ActivateWith(r, 0, elf));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(r)) {
            Action::Pick(r)
        } else {
            l[0]
        }
    });
    assert!(g.obj(r).tapped && g.obj(elf).tapped && !g.obj(bears).tapped);
    assert_eq!(g.players[0].pool.len(), pool + 1);
    assert!(bolt_cards::set("CMD").unwrap().defs[cid("Birchlore Rangers")]
        .morph
        .is_some());
}

#[test]
fn birchlore_rangers_may_tap_a_summoning_sick_elf() {
    // The cost isn't the Elf's own {T} ability, so an Elf that entered this turn can pay it.
    let mut g = game2();
    let r = put(&mut g, 0, "Birchlore Rangers");
    let elf = g.add_card(0, cid("Llanowar Elves"), Zone::Battlefield);
    g.objects[elf.0 as usize].since_turn = g.turn;
    let other = g.add_card(0, cid("Llanowar Elves"), Zone::Battlefield);
    g.objects[other.0 as usize].since_turn = g.turn;
    let pool = g.players[0].pool.len();
    assert!(g.legal_actions().contains(&Action::ActivateWith(r, 0, elf)));
    act(&mut g, Action::ActivateWith(r, 0, elf));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(other)) {
            Action::Pick(other)
        } else {
            l[0]
        }
    });
    assert!(
        g.obj(elf).tapped && g.obj(other).tapped && !g.obj(r).tapped,
        "two sick Elves, not the Rangers"
    );
    assert_eq!(g.players[0].pool.len(), pool + 1);
}

#[test]
fn dynacharge_pumps_one_or_overloads_all() {
    supported("Dynacharge");
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let d = hand(&mut g, 0, "Dynacharge");
    act(&mut g, Action::Cast(d));
    assert!(!object_targets(&g).contains(&theirs));
    act(&mut g, Action::Target(obj(a)));
    settle(&mut g);
    assert_eq!((g.power(a), g.power(b)), (4, 2));
    let d = hand(&mut g, 0, "Dynacharge");
    act(&mut g, Action::CastKicked(d));
    settle(&mut g);
    assert_eq!((g.power(a), g.power(b), g.power(theirs)), (6, 4, 2));
}

#[test]
fn ritual_of_restoration_returns_an_artifact_card() {
    supported("Ritual of Restoration");
    let mut g = game2();
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let r = hand(&mut g, 0, "Ritual of Restoration");
    act(&mut g, Action::Cast(r));
    let offered = object_targets(&g);
    assert!(offered.contains(&ring) && !offered.contains(&bears));
    act(&mut g, Action::Target(obj(ring)));
    settle(&mut g);
    assert!(g.players[0].hand.contains(&ring));
}

#[test]
fn revive_returns_only_a_green_card() {
    supported("Revive");
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let r = hand(&mut g, 0, "Revive");
    act(&mut g, Action::Cast(r));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&bears) && !offered.contains(&bolt),
        "{offered:?}"
    );
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert!(g.players[0].hand.contains(&bears));
}

#[test]
fn dire_fleet_hoarder_leaves_a_treasure() {
    supported("Dire Fleet Hoarder");
    let mut g = game2();
    let h = put(&mut g, 0, "Dire Fleet Hoarder");
    murder(&mut g, h, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn trumpet_blast_pumps_every_attacker() {
    supported("Trumpet Blast");
    let mut g = multi(4);
    let a = put(&mut g, 0, "Grizzly Bears");
    let idle = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[a], 2, first);
    let t = hand(&mut g, 0, "Trumpet Blast");
    cast_with(&mut g, t, first);
    assert_eq!((g.power(a), g.power(idle)), (4, 2));
    finish_combat(&mut g);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
}

#[test]
fn rigging_runner_raids_for_a_counter() {
    supported("Rigging Runner");
    let mut g = game2();
    let r = hand(&mut g, 0, "Rigging Runner");
    cast_with(&mut g, r, first);
    assert_eq!(g.obj(r).counters, 0, "didn't attack");
    assert!(g.keywords(r).has(Keywords::FIRST_STRIKE));
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[bears], 1, first);
    finish_combat(&mut g);
    let r2 = hand(&mut g, 0, "Rigging Runner");
    cast_with(&mut g, r2, first);
    assert_eq!(g.obj(r2).counters, 1);
}

#[test]
fn reduce_to_memory_gives_the_spirit_to_the_exiled_permanents_controller() {
    supported("Reduce to Memory");
    let mut g = multi(4);
    let ring = put(&mut g, 2, "Sol Ring");
    let r = hand(&mut g, 0, "Reduce to Memory");
    act(&mut g, Action::Cast(r));
    act(&mut g, Action::Target(obj(ring)));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    let made = tokens(&g, 2, "Spirit");
    assert_eq!(made.len(), 1);
    assert_eq!(g.obj(made[0]).def, grown("spirit_3_2_red_white"));
    assert!((0..4)
        .filter(|&p| p != 2)
        .all(|p| tokens(&g, p, "Spirit").is_empty()));
}

#[test]
fn bellowing_crier_loots() {
    supported("Bellowing Crier");
    let mut g = game2();
    let c = hand(&mut g, 0, "Bellowing Crier");
    let cards = g.players[0].hand.len();
    let grave = g.players[0].graveyard.len();
    cast_with(&mut g, c, first);
    assert_eq!(
        g.players[0].hand.len(),
        cards - 1,
        "cast it, drew one, discarded one"
    );
    assert_eq!(g.players[0].graveyard.len(), grave + 1);
}

#[test]
fn puppet_strings_taps_or_untaps() {
    supported("Puppet Strings");
    let mut g = game2();
    let p = put(&mut g, 0, "Puppet Strings");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(p, 0));
    act(&mut g, Action::Target(obj(bears)));
    run(&mut g, yes_or_first);
    assert!(g.obj(bears).tapped);
}

#[test]
fn puppet_strings_may_leave_the_creature_as_it_is() {
    // The "may" is asked as it resolves: the opponent taps the target in response, and the player declines to
    // untap it.
    let mut g = game2();
    let p = put(&mut g, 0, "Puppet Strings");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(p, 0));
    act(&mut g, Action::Target(obj(bears)));
    g.objects[bears.0 as usize].tapped = true; // tapped in response
    let mut asked = false;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::May)) {
            asked = true;
            Action::No
        } else {
            first(g)
        }
    });
    assert!(asked, "the player is asked");
    assert!(g.obj(bears).tapped, "declined: still tapped");
    // An untapped one, declined, stays untapped.
    let mut g = game2();
    let p = put(&mut g, 0, "Puppet Strings");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(p, 0));
    act(&mut g, Action::Target(obj(bears)));
    run(&mut g, no_or_first);
    assert!(!g.obj(bears).tapped && g.obj(p).tapped);
}

#[test]
fn you_find_a_cursed_idol_has_three_modes() {
    supported("You Find a Cursed Idol");
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let anthem = put(&mut g, 1, "Glorious Anthem");
    let c = hand(&mut g, 0, "You Find a Cursed Idol");
    act(&mut g, Action::CastModal(c, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&ring) && !offered.contains(&anthem));
    act(&mut g, Action::Target(obj(ring)));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    let c = hand(&mut g, 0, "You Find a Cursed Idol");
    act(&mut g, Action::CastModal(c, 1));
    act(&mut g, Action::Target(obj(anthem)));
    settle(&mut g);
    assert_eq!(g.obj(anthem).zone, Zone::Graveyard);
    let c = hand(&mut g, 0, "You Find a Cursed Idol");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert!(g.venture[0].is_some(), "ventured");
}

#[test]
fn senseless_rage_pumps_and_has_madness() {
    supported("Senseless Rage");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Senseless Rage");
    act(&mut g, Action::Cast(a));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    assert!(bolt_cards::set("CMD").unwrap().defs[cid("Senseless Rage")]
        .mana_ext
        .madness
        .is_some());
}

#[test]
fn living_phone_finds_a_small_creature_when_it_dies() {
    supported("Living Phone");
    let mut g = game2();
    let elf = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
    let ph = put(&mut g, 0, "Living Phone");
    murder(&mut g, ph, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(elf)) {
            Action::Pick(elf)
        } else {
            l[0]
        }
    });
    assert!(g.players[0].hand.contains(&elf));
}

#[test]
fn join_the_dead_is_bigger_with_four_permanent_cards() {
    supported("Join the Dead");
    let mut g = game2();
    let colossus = put(&mut g, 1, "Serra Angel"); // 4/4
    let j = hand(&mut g, 0, "Join the Dead");
    act(&mut g, Action::Cast(j));
    act(&mut g, Action::Target(obj(colossus)));
    settle(&mut g);
    assert_eq!(g.obj(colossus).zone, Zone::Graveyard);
    // -10/-10 with four permanent cards: an 8/8 dies.
    let mut g = game2();
    let big = put(&mut g, 1, "Ulamog's Crusher");
    let j = hand(&mut g, 0, "Join the Dead");
    act(&mut g, Action::Cast(j));
    act(&mut g, Action::Target(obj(big)));
    settle(&mut g);
    assert_eq!(
        (g.obj(big).zone, g.power(big)),
        (Zone::Battlefield, 3),
        "-5/-5 only"
    );
    let mut g = game2();
    for c in ["Grizzly Bears", "Sol Ring", "Forest", "Glorious Anthem"] {
        graveyard(&mut g, 0, c);
    }
    graveyard(&mut g, 0, "Lightning Bolt");
    let big = put(&mut g, 1, "Ulamog's Crusher");
    let j = hand(&mut g, 0, "Join the Dead");
    act(&mut g, Action::Cast(j));
    act(&mut g, Action::Target(obj(big)));
    settle(&mut g);
    assert_eq!(g.obj(big).zone, Zone::Graveyard);
}

#[test]
fn ardent_electromancer_adds_red_per_party_member() {
    supported("Ardent Electromancer");
    let mut g = game2();
    put(&mut g, 0, "Jhessian Thief"); // a Rogue
    let e = hand(&mut g, 0, "Ardent Electromancer"); // a Wizard
    let before = g.players[0].pool.len();
    cast_with(&mut g, e, first);
    assert_eq!(g.players[0].pool.len(), before + 2);
}

#[test]
fn beast_of_burden_counts_every_creature() {
    supported("Beast of Burden");
    let mut g = game2();
    let b = put(&mut g, 0, "Beast of Burden");
    put(&mut g, 1, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
}

#[test]
fn avaricious_dragon_draws_extra_and_discards_at_end() {
    supported("Avaricious Dragon");
    let mut g = game2();
    put(&mut g, 0, "Avaricious Dragon");
    let theirs = g.players[1].hand.len();
    turn_of(&mut g, 4, 1);
    assert_eq!(g.players[1].hand.len(), theirs + 1, "not on an opponent's turn");
    turn_of(&mut g, 5, 0);
    assert_eq!(
        g.players[0].hand.len(),
        2,
        "discarded at its end step, then drew two"
    );
}

#[test]
fn bushmeat_poacher_gains_the_victims_toughness_and_draws() {
    supported("Bushmeat Poacher");
    let mut g = game2();
    let p = put(&mut g, 0, "Bushmeat Poacher");
    let angel = put(&mut g, 0, "Serra Angel");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(p, 0, angel));
    settle(&mut g);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    assert_eq!(life(&g)[0], 44);
    assert_eq!(g.players[0].hand.len(), cards + 1);
    assert!(g.obj(p).tapped);
}

#[test]
fn brotherhood_ambushers_has_freerunning() {
    supported("Brotherhood Ambushers");
    let def = &bolt_cards::set("CMD").unwrap().defs[cid("Brotherhood Ambushers")];
    assert_eq!(def.mana_ext.freerunning.map(|c| c.mana_value()), Some(4));
}

#[test]
fn arcbound_mouser_enters_with_one_and_passes_it_on() {
    supported("Arcbound Mouser");
    let mut g = game2();
    let m = hand(&mut g, 0, "Arcbound Mouser");
    cast_with(&mut g, m, first);
    assert_eq!((g.obj(m).counters, g.power(m)), (1, 1));
    assert!(g.keywords(m).has(Keywords::LIFELINK));
    let golem = put(&mut g, 0, "Dross Golem");
    murder(&mut g, m, |g| {
        let l = g.legal_actions();
        for a in [Action::Yes, Action::Target(obj(golem))] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(g.obj(golem).counters, 1);
}

#[test]
fn persistent_petitioners_mill_one_or_twelve() {
    supported("Persistent Petitioners");
    let mut g = multi(4);
    let ps: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, "Persistent Petitioners")).collect();
    let lib = g.players[2].library.len();
    act(&mut g, Action::Activate(ps[0], 0));
    act(&mut g, Action::Target(Target::Player(2)));
    settle(&mut g);
    assert_eq!(g.players[2].library.len(), lib - 1);
    // Three untapped Advisors left: not enough for the twelve.
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::ActivateWith(_, 1, _))));
    let more = put(&mut g, 0, "Persistent Petitioners");
    act(&mut g, Action::ActivateWith(more, 1, ps[1]));
    run(&mut g, |g| {
        let l = g.legal_actions();
        for a in [
            Action::Target(Target::Player(2)),
            Action::Pick(ps[2]),
            Action::Pick(ps[3]),
            Action::Pick(more),
        ] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(g.players[2].library.len(), lib - 13);
    assert!(ps[1..].iter().all(|&x| g.obj(x).tapped) && g.obj(more).tapped);
}

#[test]
fn caustic_wasps_may_destroy_an_artifact_of_the_player_it_hit() {
    supported("Caustic Wasps");
    let mut g = multi(4);
    let w = put(&mut g, 0, "Caustic Wasps");
    let far = put(&mut g, 2, "Sol Ring");
    let near = put(&mut g, 1, "Sol Ring");
    attack_with(&mut g, &[w], 2, first);
    let mut offered = vec![];
    advance(&mut g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) || g.step == Step::Main2
    });
    run(&mut g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) {
            return Action::Yes;
        }
        offered = object_targets(g);
        Action::Target(obj(far))
    });
    assert!(offered.contains(&far) && !offered.contains(&near), "{offered:?}");
    finish_combat(&mut g);
    assert_eq!(life(&g)[2], 39);
    assert_eq!(g.obj(far).zone, Zone::Graveyard);
    assert_eq!(g.obj(near).zone, Zone::Battlefield);
}

#[test]
fn hall_enters_tapped_and_investigates() {
    supported("Hall");
    let mut g = game2();
    let h = hand(&mut g, 0, "Hall");
    act(&mut g, Action::PlayLand(h));
    settle(&mut g);
    assert!(g.obj(h).tapped);
    let h2 = put(&mut g, 0, "Hall");
    act(&mut g, Action::Activate(h2, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn stone_seeder_hierophant_untaps_on_landfall() {
    supported("Stone-Seeder Hierophant");
    let mut g = game2();
    let s = put(&mut g, 0, "Stone-Seeder Hierophant");
    let forest = named(&g, 0, "Forest")[0];
    g.objects[forest.0 as usize].tapped = true;
    act(&mut g, Action::Activate(s, 0));
    act(&mut g, Action::Target(obj(forest)));
    settle(&mut g);
    assert!(!g.obj(forest).tapped && g.obj(s).tapped);
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert!(!g.obj(s).tapped, "landfall");
}

#[test]
fn skyclave_shadowcat_grows_and_draws_for_countered_deaths() {
    supported("Skyclave Shadowcat");
    let mut g = game2();
    let cat = put(&mut g, 0, "Skyclave Shadowcat");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(cat, 0, bears));
    settle(&mut g);
    assert_eq!(g.obj(cat).counters, 1);
    let cards = g.players[0].hand.len();
    murder(&mut g, cat, first);
    assert_eq!(g.players[0].hand.len(), cards + 1, "drew one for the Shadowcat");
}

#[test]
fn eiganjo_exemplar_pumps_a_lone_samurai() {
    supported("Eiganjo Exemplar");
    let mut g = game2();
    let e = put(&mut g, 0, "Eiganjo Exemplar"); // a Samurai itself
    attack_with(&mut g, &[e], 1, first);
    assert_eq!((g.power(e), g.toughness(e)), (3, 2));
    let mut g = game2();
    let e = put(&mut g, 0, "Eiganjo Exemplar");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[e, bears], 1, first);
    assert_eq!(g.power(e), 2, "not alone");
}

#[test]
fn call_to_glory_untaps_and_pumps_samurai() {
    supported("Call to Glory");
    let mut g = game2();
    let sam = put(&mut g, 0, "Eiganjo Exemplar");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Call to Glory");
    cast_with(&mut g, c, first);
    assert!(!g.obj(bears).tapped);
    assert_eq!((g.power(sam), g.power(bears)), (3, 2));
}

#[test]
fn thrashing_wumpus_pings_everything() {
    supported("Thrashing Wumpus");
    let mut g = multi(4);
    let w = put(&mut g, 0, "Thrashing Wumpus");
    let elf = put(&mut g, 2, "Llanowar Elves");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![39, 39, 39, 39]);
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    assert_eq!(g.obj(w).damage, 1);
}

#[test]
fn elvish_lyrist_destroys_an_enchantment() {
    supported("Elvish Lyrist");
    let mut g = game2();
    let l = put(&mut g, 0, "Elvish Lyrist");
    let a = put(&mut g, 1, "Glorious Anthem");
    act(&mut g, Action::Activate(l, 0));
    act(&mut g, Action::Target(obj(a)));
    settle(&mut g);
    assert_eq!((g.obj(l).zone, g.obj(a).zone), (Zone::Graveyard, Zone::Graveyard));
}

#[test]
fn reito_sentinel_mills_three_and_tucks_a_card() {
    supported("Reito Sentinel");
    let mut g = multi(4);
    let lib = g.players[2].library.len();
    let r = hand(&mut g, 0, "Reito Sentinel");
    cast_with(&mut g, r, pick(vec![Target::Player(2)]));
    assert_eq!(g.players[2].library.len(), lib - 3);
    let card = g.players[2].graveyard[0];
    act(&mut g, Action::Activate(r, 0));
    act(&mut g, Action::Target(obj(card)));
    settle(&mut g);
    assert_eq!(g.players[2].library[0], card, "the bottom of its owner's library");
}

#[test]
fn sedraxis_specter_makes_the_player_it_hit_discard() {
    supported("Sedraxis Specter");
    let mut g = multi(4);
    for p in 1..4 {
        hand(&mut g, p, "Grizzly Bears");
    }
    let s = put(&mut g, 0, "Sedraxis Specter");
    attack_with(&mut g, &[s], 2, first);
    finish_combat(&mut g);
    assert_eq!(life(&g)[2], 37);
    let hands: Vec<usize> = (1..4).map(|p| g.players[p].hand.len()).collect();
    assert_eq!(hands[1] + 1, hands[0], "seat 2 discarded, {hands:?}");
    assert_eq!(hands[0], hands[2]);
    let def = &bolt_cards::set("CMD").unwrap().defs[cid("Sedraxis Specter")];
    assert!(def.activated.iter().any(|a| a.from_graveyard));
}

#[test]
fn immolating_souleater_pumps_for_red_or_life() {
    supported("Immolating Souleater");
    let mut g = game2();
    let s = put(&mut g, 0, "Immolating Souleater");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(g.power(s), 2);
}

#[test]
fn immolating_souleater_may_pay_two_life_instead_of_red() {
    let mut g = game2();
    let s = put(&mut g, 0, "Immolating Souleater");
    let life = g.players[0].life;
    act(&mut g, Action::Activate(s, 0));
    assert!(
        matches!(g.decision, Some(Decision::LpEcPipsAsLife { phyrexian: true, .. })),
        "{:?}",
        g.decision
    );
    act(&mut g, Action::Amount(1));
    settle(&mut g);
    assert_eq!((g.power(s), g.players[0].life), (2, life - 2));
    assert!(
        g.permanents(0)
            .filter(|&x| g.def_of(x).name == "Mountain")
            .all(|x| !g.obj(x).tapped),
        "no Mountain tapped"
    );
}

#[test]
fn winter_soldier_enters_tapped() {
    supported("Winter Soldier, Bucky Barnes");
    let mut g = game2();
    let w = hand(&mut g, 0, "Winter Soldier, Bucky Barnes");
    cast_with(&mut g, w, first);
    assert!(g.obj(w).tapped);
}

#[test]
fn unbender_tine_untaps_another_permanent() {
    supported("Unbender Tine");
    let mut g = game2();
    let t = put(&mut g, 0, "Unbender Tine");
    let bears = put(&mut g, 1, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    act(&mut g, Action::Activate(t, 0));
    assert!(!object_targets(&g).contains(&t), "another");
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert!(!g.obj(bears).tapped);
}

#[test]
fn crown_of_flames_pumps_and_returns() {
    supported("Crown of Flames");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Crown of Flames");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.power(bears), 3);
    act(&mut g, Action::Activate(c, 1));
    settle(&mut g);
    assert!(g.players[0].hand.contains(&c));
}

#[test]
fn goblin_tunneler_makes_a_small_creature_unblockable() {
    supported("Goblin Tunneler");
    let mut g = game2();
    let t = put(&mut g, 0, "Goblin Tunneler");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 0, "Serra Angel");
    act(&mut g, Action::Activate(t, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&bears) && !offered.contains(&angel));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert!(g.keywords(bears).has(Keywords::UNBLOCKABLE));
}

#[test]
fn hunt_the_weak_counters_then_fights() {
    supported("Hunt the Weak");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elf = put(&mut g, 1, "Llanowar Elves");
    let h = hand(&mut g, 0, "Hunt the Weak");
    act(&mut g, Action::Cast(h));
    act(&mut g, Action::Target(obj(bears)));
    act(&mut g, Action::Target(obj(elf)));
    settle(&mut g);
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).damage, 1);
}

#[test]
fn toils_of_night_and_day_taps_two_different_permanents() {
    supported("Toils of Night and Day");
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Serra Angel");
    let t = hand(&mut g, 0, "Toils of Night and Day");
    act(&mut g, Action::Cast(t));
    act(&mut g, Action::Target(obj(a)));
    assert!(!object_targets(&g).contains(&a), "another target");
    act(&mut g, Action::Target(obj(b)));
    run(&mut g, yes_or_first);
    assert!(g.obj(a).tapped && g.obj(b).tapped);
}

#[test]
fn toils_of_night_and_day_may_decline_one_of_the_two() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Serra Angel");
    let t = hand(&mut g, 0, "Toils of Night and Day");
    act(&mut g, Action::Cast(t));
    act(&mut g, Action::Target(obj(a)));
    act(&mut g, Action::Target(obj(b)));
    let mut answers = vec![Action::No, Action::Yes].into_iter();
    let mut asked = 0;
    run(&mut g, |g| {
        if matches!(g.decision, Some(Decision::May)) {
            asked += 1;
            answers.next().expect("two questions")
        } else {
            first(g)
        }
    });
    assert_eq!(asked, 2, "one question per target");
    assert!(
        !g.obj(a).tapped && g.obj(b).tapped,
        "No to the first, Yes to the second"
    );
}

#[test]
fn brimstone_roundup_makes_a_mercenary_on_the_second_spell() {
    supported("Brimstone Roundup");
    let mut g = game2();
    put(&mut g, 0, "Brimstone Roundup");
    for k in 0..2 {
        let b = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(b));
        act(&mut g, Action::Target(Target::Player(1)));
        settle(&mut g);
        assert_eq!(tokens(&g, 0, "Mercenary").len(), k);
    }
    let def = &bolt_cards::set("CMD").unwrap().defs[cid("Brimstone Roundup")];
    assert!(def.activated.iter().any(|a| a.plot));
}

#[test]
fn sphinx_of_lost_truths_discards_unless_kicked() {
    supported("Sphinx of Lost Truths");
    let mut g = game2();
    for _ in 0..3 {
        hand(&mut g, 0, "Grizzly Bears");
    }
    let s = hand(&mut g, 0, "Sphinx of Lost Truths");
    let cards = g.players[0].hand.len();
    cast_with(&mut g, s, first);
    assert_eq!(g.players[0].hand.len(), cards - 1, "drew three, discarded three");
    let s = hand(&mut g, 0, "Sphinx of Lost Truths");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::CastKicked(s));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), cards + 2, "kicked: kept all three");
}

#[test]
fn genasi_enforcers_pumps_only_its_namesakes() {
    supported("Genasi Enforcers");
    let mut g = game2();
    let a = put(&mut g, 0, "Genasi Enforcers");
    let b = put(&mut g, 0, "Genasi Enforcers");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert_eq!((g.power(a), g.power(b), g.power(bears)), (2, 2, 2));
    assert_eq!(
        bolt_cards::set("CMD").unwrap().defs[cid("Genasi Enforcers")]
            .mana_ext
            .myriad,
        1
    );
}

#[test]
fn genasi_enforcers_myriad_attacks_each_other_opponent_at_four_seats() {
    // Attacking seat 2 (not adjacent): myriad's copies attack seats 1 and 3, never seat 2 or its controller.
    let mut g = multi(4);
    let a = put(&mut g, 0, "Genasi Enforcers");
    let mut asked = Vec::new();
    attack_with(&mut g, &[a], 2, |g| {
        if let Some(Decision::MyriadCopy { to, .. }) = &g.decision {
            asked.push(*to);
        }
        yes_or_first(g)
    });
    asked.sort();
    assert_eq!(asked, vec![1, 3], "asked once per other opponent");
    let combat = g.combat.as_ref().expect("in combat");
    let on = |q: usize| combat.attacked.iter().filter(|e| e.1 == q && e.0 != a).count();
    assert_eq!(
        (on(0), on(1), on(2), on(3)),
        (0, 1, 0, 1),
        "{:?}",
        combat.attacked
    );
    assert_eq!(g.defending_player(a), 2);
    let copies = tokens(&g, 0, "Genasi Enforcers");
    assert_eq!(copies.len(), 2);
    // The copies are named Genasi Enforcers, so the pump reaches them.
    act(&mut g, Action::Activate(a, 0));
    settle(&mut g);
    assert!(copies.iter().all(|&c| g.power(c) == 2) && g.power(a) == 2);
}

#[test]
fn become_immense_delves_the_cards_the_player_picks() {
    supported("Become Immense");
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let gy: Vec<ObjId> = (0..6).map(|_| graveyard(&mut g, 0, "Plains")).collect();
    let c = hand(&mut g, 0, "Become Immense");
    act(&mut g, Action::Cast(c));
    assert!(
        matches!(g.decision, Some(Decision::ChooseDelve { .. })),
        "{:?}",
        g.decision
    );
    act(&mut g, Action::Amount(5));
    assert!(
        matches!(g.decision, Some(Decision::EscapeExile { need: 5, .. })),
        "{:?}",
        g.decision
    );
    for k in 1..6 {
        act(&mut g, Action::Pick(gy[k]));
    }
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(g.obj(gy[0]).zone, Zone::Graveyard, "the one not picked stays");
    assert!(gy[1..].iter().all(|&x| g.obj(x).zone == Zone::Exile));
    assert_eq!((g.power(bears), g.toughness(bears)), (8, 8));
}

#[test]
fn unexpected_fangs_adds_a_counter_and_lifelink() {
    supported("Unexpected Fangs");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let f = hand(&mut g, 0, "Unexpected Fangs");
    act(&mut g, Action::Cast(f));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!(g.obj(bears).counters, 1);
    assert!(g.keywords(bears).has(Keywords::LIFELINK));
    turn_of(&mut g, 5, 0);
    assert!(g.keywords(bears).has(Keywords::LIFELINK), "a counter: it stays");
}

#[test]
fn courier_bat_returns_a_creature_only_after_life_gain() {
    supported("Courier Bat");
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let b = hand(&mut g, 0, "Courier Bat");
    cast_with(&mut g, b, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "no life gained");
    g.life_gained_this_turn[0] += 1;
    let b = hand(&mut g, 0, "Courier Bat");
    cast_with(&mut g, b, pick(vec![obj(bears)]));
    assert!(g.players[0].hand.contains(&bears));
}

#[test]
fn liberated_dwarf_helps_a_green_creature() {
    supported("Liberated Dwarf");
    let mut g = game2();
    let d = put(&mut g, 0, "Liberated Dwarf");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let red = put(&mut g, 0, "Torch Fiend");
    act(&mut g, Action::Activate(d, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&bears) && !offered.contains(&red));
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert_eq!(g.obj(d).zone, Zone::Graveyard);
    assert_eq!(g.power(bears), 3);
    assert!(g.keywords(bears).has(Keywords::FIRST_STRIKE));
}

#[test]
fn every_lane_w5_ae_card_is_supported() {
    // Already supported before this lane: Slippery Bogle, Grendel, Spawn of Knull, Healer's Flock, Boros Swiftblade,
    // Garruk's Gorehorn.
    // Parked, one line per card:
    // Ooze Flux: [needs:cost][needs:counters] remove one or more +1/+1 counters from among your creatures as a cost, X from the count.
    // Vengeful Tracker: [needs:other] no "whenever an opponent sacrifices an artifact" trigger.
    // Touch of Moonglove: [needs:other] delayed "whenever a creature dealt damage by that creature dies this turn" trigger.
    // Crown of Empires: [needs:branch] gain control instead if you control artifacts named Scepter and Throne of Empires.
    // Reap the Past: [needs:random][needs:count] X cards at random from your graveyard.
    // Mystic Skull // Mystic Monstrosity: [needs:other] back face's lands-have-"{T}: Add one mana of any color".
    // Lightmine Field: [needs:count] damage to each attacker equal to the number of attacking creatures.
    // Aura Thief: [needs:other] gain control of all enchantments.
    // Mysterious Limousine: [needs:other] exile until it leaves, returning each other card exiled with it, on enters or attacks.
    // Madblind Mountain: [needs:branch] activate only if you control two or more red permanents.
    // Distorted Curiosity: [needs:cost] corrupted reduction (an opponent with three or more poison counters).
    // Conifer Wurm: [needs:count] snow permanents you control.
    // Badlands Revival: [needs:choice] the creature-card and permanent-card slots can pick the same card.
    // Void Mirror: [needs:other] "no colored mana was spent" (only "no mana spent" exists).
    // Hellspur Brute: [needs:cost] affinity for outlaws (five subtypes).
    // Nullify: [needs:other] no "creature or Aura spell" target filter.
    // Magosi, the Waterveil: [needs:counters][needs:other] skip your next turn; eon counter as a cost.
    // Inexorable Blob: [needs:token=3/3 green Ooze creature] delirium attack trigger, token tapped and attacking.
    // Ensoul Artifact: [needs:other] enchanted artifact becomes a creature with base 5/5.
    // Avarice Amulet: [needs:other] granted upkeep draw; target opponent gains control of the Equipment.
    // Chandra's Fury: [needs:other] 1 damage to each creature the target player (or planeswalker's controller) controls.
    // Ferocious Tigorilla: [needs:counters] enters with your choice of a trample or menace counter.
    // Unstoppable Ash: [needs:other] champion a Treefolk or Warrior.
    // Nissa, Worldwaker: [needs:other] land becomes a 4/4 Elemental permanently; −7 any number of basics become creatures.
    // Send to Sleep: [needs:branch] spell mastery: those creatures don't untap next untap step.
    // Abominable Treefolk: [needs:count] P/T equal to snow permanents you control.
    // Frostpeak Yeti: [needs:cost] {S} snow mana.
    // Imodane, the Pyrohammer: [needs:other] single-creature-target instant/sorcery damage trigger.
    // Icebind Pillar: [needs:cost] {S} snow mana.
    // Merciless Resolve: [needs:cost] sacrifice a creature or land as an additional cost.
    // Mystery Key: [needs:branch] "sacrifice this Equipment. If you do, draw three cards."
    // Deathcult Rogue: [needs:other] can't be blocked except by Rogues.
    // Treetop Scout: [needs:other] can't be blocked except by creatures with flying.
    // Hexdrinker: [needs:other] level up with protection from instants / from everything by level.
    // Righteousness: [needs:other] no "target blocking creature" filter.
    // Cenn's Tactician: [needs:other] creatures with +1/+1 counters can block an additional creature.
    // Zoetic Glyph: [needs:other] enchanted artifact becomes a 5/4 Golem creature; discover 3 when it goes to the graveyard.
    // Stinging Lionfish: [needs:keyword-trigger] your first spell during each opponent's turn.
    // Curse of Leeches // Leeching Lurker: [needs:other] daybound/nightbound transform; attach to a player as it transforms.
    // Sakiko, Mother of Summer: [needs:other] the added {G} must last until end of turn (the pool empties each step).
    // Slime Against Humanity: [needs:token=0/0 green Ooze creature with trample] (ooze_x_x_green has no trample); count of Ooze or namesake cards in graveyard and exile.
    // Havengul Laboratory // Havengul Mystery: [needs:other] Clues-sacrificed-this-turn transform and linked return.
    // Tumbleweed Rising: [needs:token=X/X green Elemental creature] plot; X the greatest power among your creatures.
    // Patron of the Orochi: [needs:cost] snake offering; untap all Forests and green creatures once each turn.
    // Auditore Ambush: [needs:other] target player searches library and/or graveyard for a named card.
    // Lifespinner: [needs:cost][needs:other] sacrifice three Spirits; search for a legendary Spirit permanent card.
    // Essence Symbiote: [needs:keyword-trigger] mutate.
    // Glorfindel, Dauntless Rescuer: [needs:other] scry trigger modes: must be blocked / can't be blocked by more than one, this turn.
    // Halsin, Emerald Archdruid: [needs:other] target token becomes a 4/4 green Bear until end of turn.
    // Sabertooth Cobra: [needs:other] poison counter now and another next upkeep unless they pay {2}.
    // Boonweaver Giant: [needs:other] search graveyard, hand and/or library for an Aura and attach it.
    // Flesh Reaver: [needs:other] damage to a creature or opponent is dealt to you too (redirected source damage).
    // Akuta, Born of Ash: [needs:branch][needs:multiplayer] more cards in hand than each opponent; may sacrifice a Swamp to return from the graveyard.
    // Feywild Caretaker: [needs:token=1/1 blue Faerie Dragon creature with flying] initiative end-step token.
    // Fight to the Death: [needs:other] destroy all blocking and blocked creatures.
    // Nomads en-Kor: [needs:other] redirect the next 1 damage to another creature you control.
    // Tempting Licid: [needs:other] licid becomes an Aura; all creatures able to block enchanted creature do so.
    // Mouth of Ronom: [needs:cost] {S} snow mana.
    // Warchanter Skald: [needs:branch] becomes tapped while enchanted or equipped (dwarf_berserker_2_1_red grown).
    // Bronze Bombshell: [needs:other] when a non-owner controls it, they sacrifice it and take 7.
    // Lyev Decree: [needs:choice][needs:other] detain; the two "up to two" slots can pick the same creature.
    // Pikemen: [needs:other] banding.
    // Ghostly Keybearer: [needs:other] unlock a door of a Room.
    // Mindlink Mech: [needs:copy] becomes a copy of a creature that crewed it.
    // Comparative Analysis: [needs:cost] surge.
    // Parallel Thoughts: [needs:other] face-down exiled pile; draw replacement from the pile.
    // Nissa, Genesis Mage: [needs:other] up to two creatures and up to two lands; −10 any number of creature/land cards.
    // Raking Canopy: [needs:keyword-trigger] a creature with flying attacks you.
    // Fireglass Mentor: [needs:other] second main phase trigger; exile two, choose one to play this turn.
    // Narcolepsy: [needs:branch] intervening "if enchanted creature is untapped" at each upkeep.
    // Lucky Clover: [needs:copy][needs:keyword-trigger] copy each Adventure instant or sorcery you cast.
    // Haruspex: [needs:cost] remove X +1/+1 counters: add X mana of any one color.
    // Deep Goblin Skulltaker: [needs:branch] "if you descended this turn".
    // Ferocity of the Wilds: [needs:other] attacking non-Human creatures you control get +1/+0 and trample.
    // Hot Soup: [needs:keyword-trigger] whenever equipped creature is dealt damage, destroy it.
    // Fabrication Module: [needs:keyword-trigger] whenever you get one or more energy counters.
    // Ozox, the Clattering King: [needs:token=Jumblebones, legendary 2/1 black Skeleton creature with "can't block" and "When Jumblebones leaves the battlefield, return target card named Ozox, the Clattering King from your graveyard to your hand"].
    // Prowl, Stoic Strategist // Prowl, Pursuit Vehicle: [needs:other] More Than Meets the Eye, convert, living metal.
    // Intimidation Bolt: [needs:other] "other creatures can't attack this turn".
    // The Antiquities War: [needs:other] III: all artifacts you control (creatures too) become base 5/5 artifact creatures.
    // Rolling Stones: [needs:other] Walls attack as though they didn't have defender.
    // Abduction: [needs:other] return the dead creature under its owner's control (untapped).
    // Hide in Plain Sight: [needs:other] cloak.
    // Warrior en-Kor: [needs:other] redirect the next 1 damage to another creature you control.
    // Retribution of the Meek: [needs:other] "can't be regenerated" on the power-4 wipe.
    // Null Profusion: [needs:keyword-trigger] whenever you play a card (cast or land).
    // The Flame of Keld: [needs:other] III: red sources you control deal 2 more to any permanent or player this turn.
    // Byway Barterer: [needs:branch] expend 4: may discard your hand; if you do, draw two.
    // Contagion: [needs:counters] distribute two -2/-1 counters.
    // Catapult Fodder // Catapult Captain: [needs:count][needs:other] three creatures with toughness greater than power; transform.
    // Return from Extinction: [needs:other] two creature cards that share a creature type.
    // Storm the Festival: [needs:other] up to two permanent cards with mana value 5 or less from the top five onto the battlefield.
    // Grimdancer: [needs:counters] enters with your choice of two different keyword counters.
    // Fell Beast's Shriek: [needs:multiplayer][needs:other] each opponent chooses a creature to tap and goad; splice.
    // Harbin, Vanguard Aviator: [needs:keyword-trigger] whenever you attack with five or more Soldiers.
    // Feed the Pack: [needs:count] Wolves equal to the sacrificed creature's toughness.
    // Ephara's Radiance: [needs:other] enchanted creature has an activated ability.
    // Crovax, Ascendant Hero: [needs:other] colour-scoped lords (other white +1/+1, nonwhite -1/-1).
    // Assimilation Aegis: [needs:copy] equipped creature becomes a copy of the exiled card.
    // Fire Nation Sentinels: [needs:keyword-trigger] a nontoken creature an opponent controls dies.
    // Silvanus's Invoker: [needs:other] untap target land you control; it becomes an 8/8 trample haste Elemental until end of turn.
    // Bonds of Mortality: [needs:other] only creatures your opponents control lose hexproof and indestructible.
    // Sardian Cliffstomper: [needs:count][needs:branch] +X/+0 by Mountains on your turn with four or more.
    // Wirewood Savage: [needs:keyword-trigger] whenever any Beast enters.
    // Conductive Machete: [needs:other] manifest dread, then attach to that creature.
    // Pol Jamaar, Illusionist: [needs:other] draw per creature (not permanent) of the chosen type.
    // Mascot Exhibition: [needs:token=2/1 white and black Inkling creature with flying] (the grown inkling is 1/1; Spirit and Elemental are grown).
    for name in bolt_cards::scripts::W5_AE_SCRIPTED {
        supported(name);
    }
}
