//! Push 4 core, lane LAST7: Wharf Infiltrator (scripts/w4_c_last7.rs) and Skeleton Crew
//! (scripts/w4_c_dmgdies.rs). Helpers copied from tests/w4_c_dmgdies.rs.
#![allow(dead_code, unused_imports)]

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
    // Empty hands: no discards in cleanup steps, and hand sizes count what a test did.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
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

/// Seat `q`'s turn `turn`, at its first main phase with priority, answering with `f`. Played through,
/// not `start_turn`, which skips the cleanup step's "until end of turn".
fn turn_with(g: &mut Game, turn: u32, q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 5000, "stuck at {:?}", g.pending);
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn turn_of(g: &mut Game, turn: u32, q: usize) {
    turn_with(g, turn, q, first);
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn plus(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters += n;
}

/// Passes to `step` of the active player's turn, answering everything with `f`; no attacks or blocks.
fn drive(g: &mut Game, step: Step, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != step || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Declares the attacks (creature, seat) and resolves what triggers, answering with `f`.
fn attack(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// `attack`, then the rest of combat with no blocks, to the second main phase.
fn combat(g: &mut Game, who: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    attack(g, who, &mut f);
    drive(g, Step::Main2, f);
}

/// Seat 0's basic lands untap, so that each spell a test casts can be paid for.
fn untap_basics(g: &mut Game) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, 0, land) {
            g.objects[id.0 as usize].tapped = false;
        }
    }
}

/// Seat 0 casts `spell` at `t` and everything resolves, answering with `f`.
fn zap(g: &mut Game, spell: &str, t: ObjId, mut f: impl FnMut(&Game) -> Action) {
    untap_basics(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(t)));
    run(g, &mut f);
}

/// Seat 0 casts `name` from hand; the permanent it became.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

/// `name`, owned by `owner` and controlled by `p`.
fn stolen(g: &mut Game, owner: usize, p: usize, name: &str) -> ObjId {
    let id = put(g, owner, name);
    g.objects[id.0 as usize].controller = p;
    id
}

/// `name` on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// `aura` or Equipment `name` of `p`, attached to `host`.
fn wear(g: &mut Game, p: usize, name: &str, host: ObjId) -> ObjId {
    let id = put(g, p, name);
    let zcc = g.obj(host).zcc;
    g.objects[id.0 as usize].attached_to = Some((host, zcc));
    id
}

/// Seat 0 casts Thought Scour: seat `p` mills two cards, then seat 0 draws one.
fn scour(g: &mut Game, p: usize, f: impl FnMut(&Game) -> Action) {
    untap_basics(g);
    let s = hand(g, 0, "Thought Scour");
    act(g, Action::Cast(s));
    act(g, Action::Target(Target::Player(p)));
    run(g, f);
}

/// Pays with `victim` for ability `n` of `id`, and resolves everything.
fn feed(g: &mut Game, id: ObjId, n: usize, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::ActivateWith(id, n, victim));
    run(g, f);
}

/// Whoever has priority taps `id` for mana, by hand.
fn tap(g: &mut Game, id: ObjId) {
    let p = g.obj(id).controller;
    g.manual_mana[p] = true;
    let l = g.legal_actions();
    let a = l
        .iter()
        .find(|a| matches!(a, Action::TapForMana(x, _) if *x == id));
    act(g, *a.unwrap_or_else(|| panic!("no mana from it: {l:?}")));
    g.manual_mana[p] = false;
}

/// A planeswalker of `p` with `loyalty` (put straight in it has none).
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

/// Passes priority until `q` has it.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// `attacker` of the active player attacks seat `q`, `blocker` blocks it, and combat ends.
fn fight(g: &mut Game, attacker: ObjId, q: usize, blocker: ObjId, mut f: impl FnMut(&Game) -> Action) {
    attack(g, &[(attacker, q)], &mut f);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let block = Action::Block { blocker, attacker };
        let a = match g.pending {
            Pending::DeclareBlockers(_) if can(g, block) => block,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    run(g, f);
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Does what it's asked with `card` (discards or picks it), says yes, else the first legal action.
fn yes_with(card: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        [Action::Discard(card), Action::Pick(card), Action::Yes]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

#[test]
fn both_cards_are_supported() {
    for name in bolt_cards::scripts::W4_C_LAST7_SCRIPTED {
        supported(name);
    }
    supported("Skeleton Crew");
}

// ---------------------------------------------------------------- Wharf Infiltrator

#[test]
fn wharf_infiltrator_has_skulk() {
    let mut g = game2();
    let w = put(&mut g, 0, "Wharf Infiltrator");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let elves = put(&mut g, 1, "Llanowar Elves");
    attack(&mut g, &[(w, 1)], first);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let block = |blocker| Action::Block { blocker, attacker: w };
    assert!(can(&g, block(elves)), "equal power");
    assert!(!can(&g, block(bears)), "greater power");
}

#[test]
fn wharf_infiltrator_loots_and_makes_a_horror_of_a_creature_card() {
    let mut g = multi(4);
    let w = put(&mut g, 0, "Wharf Infiltrator");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let n = hands(&g);
    combat(&mut g, &[(w, 2)], yes_with(bears));
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!(hands(&g), n, "one drawn, one discarded");
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    let made: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Eldrazi Horror").len()).collect();
    assert_eq!(made, vec![1, 0, 0, 0]);
    let horror = tokens(&g, 0, "Eldrazi Horror")[0];
    assert_eq!(pt(&g, horror), (3, 2));
    assert_eq!(g.colors_of(horror), [false; 5]);
}

#[test]
fn wharf_infiltrator_may_do_neither_and_ignores_other_cards() {
    let mut g = game2();
    let w = put(&mut g, 0, "Wharf Infiltrator");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let n = hands(&g);
    combat(&mut g, &[(w, 1)], no_or_first);
    assert_eq!((hands(&g), zone(&g, bears)), (n, Zone::Hand), "you may");
    // A land card, and another player's creature card, make nothing.
    let land = hand(&mut g, 0, "Plains");
    g.move_card(land, Zone::Graveyard);
    let theirs = hand(&mut g, 1, "Grizzly Bears");
    g.move_card(theirs, Zone::Graveyard);
    assert!(g.triggered.is_empty());
    // Yours, however it's discarded, but {2} isn't paid.
    g.move_card(bears, Zone::Graveyard);
    act(&mut g, Action::PassPriority);
    run(&mut g, no_or_first);
    assert!(tokens(&g, 0, "Eldrazi Horror").is_empty());
}

// ---------------------------------------------------------------- Skeleton Crew

#[test]
fn skeleton_crew_pumps_other_skeletons_and_pirates_once() {
    let mut g = multi(4);
    let crew = put(&mut g, 0, "Skeleton Crew");
    let skeleton = put(&mut g, 0, "Reassembling Skeleton");
    let pirate = put(&mut g, 0, "Siren Stormtamer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Reassembling Skeleton");
    assert_eq!(pt(&g, crew), (3, 3), "other");
    assert_eq!(pt(&g, skeleton), (2, 2));
    assert_eq!(pt(&g, pirate), (2, 2));
    assert_eq!(pt(&g, bears), (2, 2));
    assert_eq!(pt(&g, theirs), (1, 1), "you control");
    let second = put(&mut g, 0, "Skeleton Crew");
    assert_eq!(
        (pt(&g, crew), pt(&g, second)),
        ((4, 4), (4, 4)),
        "both types, once"
    );
}

#[test]
fn skeleton_crew_makes_one_token_when_creature_cards_leave_together() {
    let mut g = multi(4);
    put(&mut g, 0, "Skeleton Crew");
    for name in ["Grizzly Bears", "Llanowar Elves", "Divination"] {
        graveyard(&mut g, 0, name);
        graveyard(&mut g, 2, name);
    }
    let made = |g: &Game| -> Vec<usize> { (0..4).map(|p| tokens(g, p, "Skeleton Pirate").len()).collect() };
    let bog = hand(&mut g, 0, "Bojuka Bog");
    act(&mut g, Action::PlayLand(bog));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert!(g.players[2].graveyard.is_empty());
    assert_eq!(made(&g), vec![0; 4], "another player's graveyard");
    let turn = g.turn + 4;
    turn_of(&mut g, turn, 0);
    let bog = hand(&mut g, 0, "Bojuka Bog");
    act(&mut g, Action::PlayLand(bog));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert!(g.players[0].graveyard.is_empty());
    assert_eq!(made(&g), vec![1, 0, 0, 0], "one or more");
    let token = tokens(&g, 0, "Skeleton Pirate")[0];
    assert_eq!(pt(&g, token), (3, 3), "a 2/2, with the Crew's +1/+1");
    assert_eq!(g.colors_of(token), [false, false, true, false, false]);
    // A noncreature card alone.
    let sorcery = graveyard(&mut g, 0, "Divination");
    g.move_card(sorcery, Zone::Exile);
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert_eq!(made(&g), vec![1, 0, 0, 0]);
}

#[test]
fn skeleton_crew_returns_tapped_and_only_one_on_the_battlefield_sees_it() {
    for others in [0, 1] {
        let mut g = game2();
        for _ in 0..others {
            put(&mut g, 0, "Skeleton Crew");
        }
        let crew = graveyard(&mut g, 0, "Skeleton Crew");
        activate(&mut g, crew, 0, first);
        assert_eq!((zone(&g, crew), o(&g, crew).tapped), (Zone::Battlefield, true));
        assert_eq!(tokens(&g, 0, "Skeleton Pirate").len(), others);
    }
}
