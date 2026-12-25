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
    // Become Immense: [needs:choice] delve exiles engine-chosen graveyard cards.
    // Mascot Exhibition: [needs:token=2/1 white and black Inkling creature with flying] (the grown inkling is 1/1; Spirit and Elemental are grown).
    for name in bolt_cards::scripts::W5_AE_SCRIPTED {
        supported(name);
    }
}
