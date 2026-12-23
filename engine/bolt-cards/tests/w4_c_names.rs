//! Push 4 core piece names. Scripts in src/scripts/w4_c_names.rs and scripts.rs; the rules are bolt-core
//! game/w4c_names.rs. Helpers copied from tests/w3_c_d.rs.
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
    if let Some(n) = g.def_of(id).loyalty {
        g.objects[id.0 as usize].loyalty = n;
    }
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

/// Passes until `done` (no blocks, and only the attacks it must make; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) if can(g, Action::FinishAttacks) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Seat `q`'s next turn, at its first main phase with priority: every turn before it is played
/// through, cleanup steps included.
fn turn_of(g: &mut Game, q: usize) {
    let now = g.turn;
    advance(g, |g| {
        g.turn > now
            && (g.active, g.step) == (q, Step::Main1)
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

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn lands_untapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && !g.obj(x).tapped)
        .count()
}

/// Equips `paper` to `host`; it's named as the card `named`, with creature type `sub`.
fn equip(g: &mut Game, paper: ObjId, host: ObjId, named: ObjId, sub: &str) {
    act(g, Action::Activate(paper, 0));
    run(g, |g| {
        let types = g.creature_type_options();
        if let Some(n) = types.iter().position(|t| t == sub) {
            Action::Mode(n as u8)
        } else if can(g, Action::Pick(named)) {
            Action::Pick(named)
        } else {
            Action::Target(obj(host))
        }
    });
}

#[test]
fn psychic_paper_names_the_creature_it_equips() {
    supported("Psychic Paper");
    let mut g = game_n(4);
    let elves = put(&mut g, 0, "Llanowar Elves");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 2, "Serra Angel");
    let paper = put(&mut g, 0, "Psychic Paper");
    let mana = lands_untapped(&g, 0);
    equip(&mut g, paper, elves, angel, "Angel");
    assert_eq!(mana - lands_untapped(&g, 0), 2);
    assert_eq!((g.name_of(elves), g.power(elves)), ("Serra Angel", 1));
    assert!(g.has_subtype(elves, "Angel") && !g.has_subtype(elves, "Elf"));
    assert!(g.keywords(elves).has(Keywords::UNBLOCKABLE) && !g.keywords(elves).has(Keywords::FLYING));
    // It moves: a new choice, and the Elves are themselves again.
    equip(&mut g, paper, bears, elves, "Druid");
    assert_eq!(
        (g.name_of(elves), g.name_of(bears)),
        ("Llanowar Elves", "Llanowar Elves")
    );
    assert!(g.has_subtype(elves, "Elf") && !g.has_subtype(elves, "Angel"));
    assert!(g.has_subtype(bears, "Druid") && !g.has_subtype(bears, "Bear"));
    assert!(!g.keywords(elves).has(Keywords::UNBLOCKABLE));
}

#[test]
fn psychic_paper_gives_ward_one() {
    let mut g = game_n(4);
    let elves = put(&mut g, 0, "Llanowar Elves");
    let paper = put(&mut g, 0, "Psychic Paper");
    equip(&mut g, paper, elves, elves, "Elf");
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    let mut target = Some(Action::Target(obj(elves)));
    run(&mut g, |g| match target.take() {
        Some(t) if can(g, t) => t,
        _ => no_or_first(g),
    });
    assert_eq!(g.obj(elves).zone, Zone::Battlefield, "{{1}} wasn't paid");
}

#[test]
fn two_papers_and_the_legend_rule() {
    let mut g = game_n(4);
    let a = put(&mut g, 0, "Bello, Bard of the Brambles");
    let b = put(&mut g, 0, "Ms. Bumbleflower");
    let bears = put(&mut g, 3, "Grizzly Bears");
    let (one, two) = (put(&mut g, 0, "Psychic Paper"), put(&mut g, 0, "Psychic Paper"));
    equip(&mut g, one, a, bears, "Bear");
    assert_eq!(named(&g, 0, "Grizzly Bears"), [a]);
    equip(&mut g, two, b, bears, "Bear");
    let left = [a, b]
        .iter()
        .filter(|&&x| g.obj(x).zone == Zone::Battlefield)
        .count();
    assert_eq!(left, 1);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

#[test]
fn witness_protection_names_the_creature() {
    let mut g = game_n(4);
    let angel = put(&mut g, 2, "Serra Angel");
    let aura = hand(&mut g, 0, "Witness Protection");
    cast_with(&mut g, aura, pick(vec![obj(angel)]));
    assert_eq!(
        (g.name_of(angel), g.power(angel)),
        ("Legitimate Businessperson", 1)
    );
    assert!(g.has_subtype(angel, "Citizen") && !g.has_subtype(angel, "Angel"));
    let disenchant = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, disenchant, pick(vec![obj(aura)]));
    assert_eq!(g.obj(aura).zone, Zone::Graveyard);
    assert_eq!((g.name_of(angel), g.power(angel)), ("Serra Angel", 4));
    assert!(g.has_subtype(angel, "Angel") && g.keywords(angel).has(Keywords::FLYING));
}

#[test]
fn psychic_paper_asks_again_for_a_land_that_is_a_creature_again() {
    let mut g = game_n(4);
    let vault = put(&mut g, 0, "Mutavault");
    let paper = put(&mut g, 0, "Psychic Paper");
    let (angel, bears) = (put(&mut g, 2, "Serra Angel"), put(&mut g, 3, "Grizzly Bears"));
    act(&mut g, Action::Activate(vault, 0));
    settle(&mut g);
    equip(&mut g, paper, vault, angel, "Angel");
    assert_eq!(g.name_of(vault), "Serra Angel");
    // It stops being a creature, and the Paper falls off.
    turn_of(&mut g, 0);
    assert_eq!((g.obj(paper).attached_to, g.name_of(vault)), (None, "Mutavault"));
    act(&mut g, Action::Activate(vault, 0));
    settle(&mut g);
    equip(&mut g, paper, vault, bears, "Bear");
    assert_eq!(g.name_of(vault), "Grizzly Bears");
    assert!(g.has_subtype(vault, "Bear") && !g.has_subtype(vault, "Angel"));
}

#[test]
fn black_mages_rod_adds_its_type_to_psychic_papers() {
    let mut g = game_n(4);
    let elves = put(&mut g, 0, "Llanowar Elves");
    let angel = put(&mut g, 2, "Serra Angel");
    let (paper, rod) = (
        put(&mut g, 0, "Psychic Paper"),
        put(&mut g, 0, "Black Mage's Rod"),
    );
    equip(&mut g, paper, elves, angel, "Angel");
    equip(&mut g, rod, elves, angel, "Angel");
    assert!(g.has_subtype(elves, "Angel") && g.has_subtype(elves, "Wizard"));
    assert!(!g.has_subtype(elves, "Elf"));
    assert_eq!(g.name_of(elves), "Serra Angel");
}

#[test]
fn psychic_paper_names_one_face_of_a_card() {
    let mut g = game_n(4);
    let elves = put(&mut g, 0, "Llanowar Elves");
    let ral = graveyard(&mut g, 2, "Ral, Monsoon Mage // Ral, Leyline Prodigy");
    let abbey = graveyard(&mut g, 3, "Westvale Abbey // Ormendahl, Profane Prince");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let paper = put(&mut g, 0, "Psychic Paper");
    equip(&mut g, paper, elves, ral, "Wizard");
    assert_eq!(g.name_of(elves), "Ral, Monsoon Mage");
    equip(&mut g, paper, bears, abbey, "Demon");
    assert_eq!(g.name_of(bears), "Ormendahl, Profane Prince");
}

#[test]
fn conceding_at_psychic_papers_question_leaves_the_others_choices_alone() {
    let mut g = game_n(4);
    turn_of(&mut g, 1);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let paper = put(&mut g, 1, "Psychic Paper");
    act(&mut g, Action::Activate(paper, 0));
    if can(&g, Action::Target(obj(bears))) {
        act(&mut g, Action::Target(obj(bears)));
    }
    while !can(&g, Action::Pick(bears)) {
        act(&mut g, Action::PassPriority);
    }
    g.concede(1);
    turn_of(&mut g, 2);
    // Seat 2's own Paper asks seat 2, for its own creature.
    let elves = put(&mut g, 2, "Llanowar Elves");
    let theirs = put(&mut g, 2, "Psychic Paper");
    equip(&mut g, theirs, elves, elves, "Druid");
    assert!(g.has_subtype(elves, "Druid") && !g.has_subtype(elves, "Elf"));
}
