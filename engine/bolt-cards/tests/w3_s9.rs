//! Cards push 3, Standard lane S9. Scripts in src/scripts/w3_s9.rs. Helpers copied from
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Casts `name` (added to player 0's hand) at `want`, and resolves everything.
fn cast_at(g: &mut Game, name: &str, want: Vec<Target>) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    run(g, pick(want));
    c
}

/// Casts mode `m` of `name` (added to player 0's hand) at `want`, and resolves everything.
fn cast_mode(g: &mut Game, name: &str, m: u8, want: Vec<Target>) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::CastModal(c, m));
    run(g, pick(want));
    c
}

/// Whether `a` is legal now.
fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes to the next declare attackers step and attacks with `who`; attack triggers wait on the
/// stack.
fn attack(g: &mut Game, who: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in who {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// Finishes combat unblocked.
fn after_combat(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2);
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

#[test]
fn every_lane_w3_s9_card_is_supported() {
    // Already supported without a script (no rules text): Tyrox, Saurid Tyrant.
    supported("Tyrox, Saurid Tyrant");
    // Parked, one line per card in list order.
    // Nameless Inversion: needs lose creature types until end of turn — the +3/-3 exists, nothing removes all creature types
    // Barbed Bloodletter: needs wither until end of turn — wither is only a printed flag, it can't be granted
    // Brambleback Brute: needs choosing which counter to remove as a cost — the engine picks the kind for "Remove a counter from this creature"
    for name in bolt_cards::scripts::W3_S9_SCRIPTED {
        supported(name);
    }
}

#[test]
fn unwelcome_sprite_surveils_on_an_opponents_turn_only() {
    let mut g = game2();
    put(&mut g, 0, "Unwelcome Sprite");
    let face = Action::Target(Target::Player(1));
    let c = hand(&mut g, 0, "Lightning Bolt");
    let top = g.players[0].library.len();
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| if legal(g, face) { face } else { first(g) });
    assert_eq!(g.players[0].library.len(), top);
    assert_eq!(g.players[0].graveyard.len(), 1, "no surveil on your own turn");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    let c = hand(&mut g, 0, "Lightning Bolt");
    let before = g.players[0].library.len();
    act(&mut g, Action::Cast(c));
    let mut asked = 0;
    run(&mut g, |g: &Game| {
        if legal(g, face) {
            return face;
        }
        asked += 1;
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|a| matches!(a, Action::Pick(_)))
            .unwrap_or(l[0])
    });
    assert!(asked > 0, "surveil 2 asks");
    assert_eq!(
        g.players[0].library.len(),
        before - 2,
        "both cards were put into the graveyard"
    );
}

#[test]
fn giantfall_bites_or_destroys_an_artifact() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Giantfall");
    act(&mut g, Action::CastModal(c, 0));
    assert_eq!(object_targets(&g), vec![mine], "your creature first");
    run(&mut g, pick(vec![Target::Object(mine), Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield, "it isn't a fight");
    let mut g = game2();
    let a = put(&mut g, 1, "Manalith");
    cast_mode(&mut g, "Giantfall", 1, vec![Target::Object(a)]);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
}

#[test]
fn warren_torchmaster_blights_to_give_haste() {
    for yes in [true, false] {
        let mut g = game2();
        let t = put(&mut g, 0, "Warren Torchmaster");
        let b = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
        advance(&mut g, |g| !g.items.is_empty());
        run(&mut g, |g: &Game| {
            for a in [Action::Pick(t), Action::Target(Target::Object(b))] {
                if legal(g, a) && (yes || a != Action::Pick(t)) {
                    return a;
                }
            }
            no_or_first(g)
        });
        assert_eq!(g.keywords(b).has(Keywords::HASTE), yes);
        assert_eq!(g.power(t), if yes { 1 } else { 2 });
    }
}

#[test]
fn boggart_cursecrafter_pings_for_other_goblins_only() {
    let mut g = game2();
    put(&mut g, 0, "Boggart Cursecrafter");
    let gob = put(&mut g, 0, "Skirk Prospector");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Skirk Prospector");
    let before = life(&g)[1];
    cast_at(&mut g, "Lightning Bolt", vec![Target::Object(bear)]);
    cast_at(&mut g, "Lightning Bolt", vec![Target::Object(theirs)]);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(life(&g)[1], before);
    cast_at(&mut g, "Lightning Bolt", vec![Target::Object(gob)]);
    assert_eq!(life(&g)[1], before - 1);
}

#[test]
fn thoughtweft_lieutenant_pumps_for_itself_and_kithkin() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    cast_at(&mut g, "Thoughtweft Lieutenant", vec![Target::Object(b)]);
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    cast_at(&mut g, "Grizzly Bears", vec![Target::Object(b)]);
    assert_eq!(g.power(b), 3, "not a Kithkin");
    cast_at(&mut g, "Surly Farrier", vec![Target::Object(b)]);
    assert_eq!(g.power(b), 4);
}

#[test]
fn liminal_hold_exiles_until_it_leaves_and_gains_life() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let before = life(&g)[0];
    let c = cast_at(&mut g, "Liminal Hold", vec![Target::Object(b)]);
    assert_eq!(g.obj(b).zone, Zone::Exile);
    assert_eq!(life(&g)[0], before + 2);
    cast_at(&mut g, "Disenchant", vec![Target::Object(c)]);
    assert_eq!(named(&g, 1, "Grizzly Bears").len(), 1);
    // No target: the life still comes.
    let mut g = game2();
    let before = life(&g)[0];
    cast_at(&mut g, "Liminal Hold", vec![]);
    assert_eq!(life(&g)[0], before + 2);
}
