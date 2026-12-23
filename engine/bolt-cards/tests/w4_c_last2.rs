//! Cards push 4, engine lane last2. Scripts in src/scripts/w4_c_last2.rs, engine in bolt-core
//! game/w4c_last2.rs and game/w4c_type.rs. Helpers copied from tests/w4_c_grist.rs.
#![allow(dead_code, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj};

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
    game_led_by(n, k, "Yargle, Glutton of Urborg")
}

/// `game_with`, with `first` as seat 0's commander.
fn game_led_by(n: usize, k: usize, first: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = [first, "Tuktuk the Explorer"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p.min(1)])]).collect();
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

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

const ARCHON: &str = "Harmonious Archon";
const GRAAZ: &str = "Graaz, Unstoppable Juggernaut";
const KUDO: &str = "Kudo, King Among Bears";
const BEARS: &str = "Grizzly Bears";

/// Seat `p` (with priority) casts `name` from hand at `at`, and everything resolves.
fn zap(g: &mut Game, p: usize, name: &str, at: Target) -> ObjId {
    let c = hand(g, p, name);
    cast_with(g, c, pick(vec![at]));
    c
}

fn untargeted(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = hand(g, p, name);
    cast_with(g, c, first);
    c
}

/// Seat 0 casts Mass Diminish on seat `q`.
fn diminish(g: &mut Game, q: usize) -> ObjId {
    zap(g, 0, "Mass Diminish", Target::Player(q))
}

fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let def = set("CMD")
        .unwrap()
        .defs
        .iter()
        .position(|d| d.token && d.name == name);
    let id = g.add_card(
        p,
        def.unwrap_or_else(|| panic!("no {name} token")),
        Zone::Battlefield,
    );
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn to_attacks(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
}

fn may_finish(g: &Game) -> bool {
    g.legal_actions().contains(&Action::FinishAttacks)
}

/// Declares these attacks (creature, seat) and goes on to the first blocks.
fn attack(g: &mut Game, who: &[(ObjId, usize)]) {
    to_attacks(g);
    for &(c, q) in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn to_blocks(g: &mut Game) {
    advance(g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
}

fn may_block(g: &Game, blocker: ObjId, attacker: ObjId) -> bool {
    g.legal_actions().contains(&Action::Block { blocker, attacker })
}

/// The activated abilities offered for `x` now.
fn abilities(g: &Game, x: ObjId) -> Vec<Action> {
    let of = |a: &Action| matches!(*a, Action::Activate(y, _) if y == x);
    g.legal_actions().into_iter().filter(of).collect()
}

#[test]
fn every_lane_w4_c_last2_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_LAST2_SCRIPTED {
        supported(name);
    }
}

// ---- Harmonious Archon ----

#[test]
fn harmonious_archon() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Yargle, Glutton of Urborg");
    let other_archon = put(&mut g, 1, "Archon of Cruelty");
    let outcast = put(&mut g, 1, "Changeling Outcast"); // an Archon too
    g.objects[mine.0 as usize].counters = 2;
    let archon = untargeted(&mut g, 0, ARCHON);
    assert_eq!(pt(&g, archon), (4, 5));
    assert_eq!(pt(&g, other_archon), (6, 6));
    assert_eq!(pt(&g, outcast), (1, 1));
    assert_eq!(pt(&g, mine), (5, 5), "its counters on top (CR 613.4c)");
    assert_eq!(pt(&g, theirs), (3, 3));
    let humans = tokens(&g, 0, "Human");
    assert_eq!(humans.len(), 2);
    assert!(humans.iter().all(|&h| pt(&g, h) == (3, 3)));
    // One that comes later too, and only while the Archon is there.
    let late = put(&mut g, 1, BEARS);
    assert_eq!(pt(&g, late), (3, 3));
    zap(&mut g, 0, "Murder", obj(archon));
    assert_eq!(pt(&g, late), (2, 2));
    assert_eq!(pt(&g, mine), (3, 3));
    assert_eq!(pt(&g, humans[0]), (1, 1));
}

#[test]
fn an_archon_without_abilities_sets_nothing() {
    // It only applies in layer 7b, after the ability is gone (CR 613.6).
    for aura in ["Lignify", "Minimus Containment", "In Too Deep"] {
        let mut g = game2();
        let bears = put(&mut g, 1, BEARS);
        let archon = put(&mut g, 1, ARCHON);
        assert_eq!(pt(&g, bears), (3, 3));
        zap(&mut g, 0, aura, obj(archon));
        assert_eq!(pt(&g, bears), (2, 2), "{aura}");
    }
}

#[test]
fn a_chosen_archon_is_left_alone() {
    // Arcane Adaptation makes its controller's creatures Archons (layer 4, before 7b).
    for adaptation_first in [true, false] {
        let mut g = game2();
        let mine = put(&mut g, 0, BEARS);
        let theirs = put(&mut g, 1, BEARS);
        if !adaptation_first {
            put(&mut g, 1, ARCHON);
        }
        let a = put(&mut g, 0, "Arcane Adaptation");
        g.objects[a.0 as usize].chosen_type = Some("Archon".into());
        if adaptation_first {
            put(&mut g, 1, ARCHON);
        }
        assert!(g.has_subtype(mine, "Archon") && g.has_subtype(mine, "Bear"));
        assert_eq!(pt(&g, mine), (2, 2));
        assert_eq!(pt(&g, theirs), (3, 3));
    }
}

#[test]
fn an_archon_that_became_something_else() {
    // Lignify takes the creature types: a non-Archon, and Lignify's 0/4 or the 3/3, the newer.
    let mut g = game2();
    let cruelty = put(&mut g, 1, "Archon of Cruelty");
    let bears = put(&mut g, 1, BEARS);
    zap(&mut g, 0, "Lignify", obj(cruelty));
    put(&mut g, 0, ARCHON);
    assert_eq!(pt(&g, cruelty), (3, 3));
    zap(&mut g, 0, "Lignify", obj(bears));
    assert_eq!(pt(&g, bears), (0, 4));
}

#[test]
fn a_star_and_a_bonus_under_the_archon() {
    let mut g = game2();
    graveyard(&mut g, 1, "Murder");
    let goyf = put(&mut g, 0, "Tarmogoyf");
    let berserkers = [0, 0].map(|p| put(&mut g, p, "Boneclub Berserker"));
    let lone = put(&mut g, 1, "Boneclub Berserker");
    let colonies = [1, 1].map(|p| put(&mut g, p, "Rat Colony"));
    assert_eq!(pt(&g, berserkers[0]), (4, 4));
    put(&mut g, 0, ARCHON);
    assert_eq!(pt(&g, goyf), (3, 3), "the star is replaced");
    assert_eq!(pt(&g, berserkers[0]), (5, 3), "+2/+0 for the other one");
    assert_eq!(pt(&g, lone), (3, 3));
    assert_eq!(pt(&g, colonies[0]), (4, 3));
}

#[test]
fn archon_and_kudo_in_both_orders() {
    for archon_first in [true, false] {
        let mut g = game2();
        let elf = put(&mut g, 1, "Llanowar Elves");
        let names = if archon_first {
            [ARCHON, KUDO]
        } else {
            [KUDO, ARCHON]
        };
        let [a, b] = names.map(|n| put(&mut g, 0, n));
        let (archon, kudo) = if archon_first { (a, b) } else { (b, a) };
        assert_eq!(pt(&g, elf), if archon_first { (2, 2) } else { (3, 3) });
        assert!(g.has_subtype(elf, "Bear"));
        assert_eq!(pt(&g, archon), (2, 2), "Kudo's, still an Archon");
        assert_eq!(pt(&g, kudo), (3, 3));
    }
}

// ---- Mass Diminish ----

#[test]
fn mass_diminish_lasts_until_your_next_turn() {
    let mut g = game2();
    let mine = put(&mut g, 0, BEARS);
    let theirs = put(&mut g, 1, BEARS);
    g.objects[theirs.0 as usize].counters = 1;
    let c = diminish(&mut g, 1);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(pt(&g, theirs), (2, 2), "1/1 and its counter");
    assert_eq!(pt(&g, mine), (2, 2));
    let late = put(&mut g, 1, BEARS);
    assert_eq!(pt(&g, late), (2, 2), "not one of them (CR 611.2c)");
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, theirs), (2, 2));
    turn_of(&mut g, 5, 0);
    assert_eq!(pt(&g, theirs), (3, 3));
}

#[test]
fn mass_diminish_has_flashback() {
    let mut g = game2();
    let mine = put(&mut g, 0, BEARS);
    let c = graveyard(&mut g, 0, "Mass Diminish");
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, pick(vec![Target::Player(0)]));
    assert_eq!(pt(&g, mine), (1, 1), "any player, its caster too");
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn an_extra_turn_is_your_next_turn() {
    let mut g = game2();
    let theirs = put(&mut g, 1, BEARS);
    diminish(&mut g, 1);
    zap(&mut g, 0, "Time Warp", Target::Player(0));
    assert_eq!(pt(&g, theirs), (1, 1));
    turn_of(&mut g, 4, 0);
    assert_eq!(pt(&g, theirs), (2, 2));
}

#[test]
fn mass_diminish_stays_on_a_stolen_creature() {
    let mut g = game2();
    let theirs = put(&mut g, 1, BEARS);
    diminish(&mut g, 1);
    zap(&mut g, 0, "Control Magic", obj(theirs));
    assert_eq!(g.obj(theirs).controller, 0);
    assert_eq!(pt(&g, theirs), (1, 1));
    turn_of(&mut g, 5, 0);
    assert_eq!(pt(&g, theirs), (2, 2));
}

#[test]
fn archon_and_mass_diminish_in_both_orders() {
    let mut g = game2();
    let theirs = put(&mut g, 1, BEARS);
    put(&mut g, 0, ARCHON);
    diminish(&mut g, 1);
    assert_eq!(pt(&g, theirs), (1, 1), "the newer");
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, theirs), (1, 1));
    turn_of(&mut g, 5, 0);
    assert_eq!(pt(&g, theirs), (3, 3), "the Archon's again");

    let mut g = game2();
    let theirs = put(&mut g, 1, BEARS);
    diminish(&mut g, 1);
    let archon = put(&mut g, 0, ARCHON);
    assert_eq!(pt(&g, theirs), (3, 3), "the newer");
    zap(&mut g, 0, "Murder", obj(archon));
    assert_eq!(pt(&g, theirs), (1, 1), "still there under it");
}

#[test]
fn archon_and_mass_diminish_at_four_seats() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, BEARS)).collect();
    put(&mut g, 3, ARCHON);
    diminish(&mut g, 2);
    for (turn, q) in [(4, 1), (5, 2), (6, 3)] {
        turn_of(&mut g, turn, q);
        let now: Vec<_> = bears.iter().map(|&b| pt(&g, b)).collect();
        assert_eq!(now, [(3, 3), (3, 3), (1, 1), (3, 3)], "turn {turn}");
    }
    turn_of(&mut g, 7, 0);
    assert!(bears.iter().all(|&b| pt(&g, b) == (3, 3)));
}

#[test]
fn two_players_mass_diminishes_end_each_on_its_own() {
    let mut g = multi(4);
    let bears = put(&mut g, 2, BEARS);
    diminish(&mut g, 2);
    turn_of(&mut g, 4, 1);
    zap(&mut g, 1, "Mass Diminish", Target::Player(2));
    turn_of(&mut g, 7, 0);
    assert_eq!(pt(&g, bears), (1, 1), "seat 1's goes on");
    turn_of(&mut g, 8, 1);
    assert_eq!(pt(&g, bears), (2, 2));
}

#[test]
fn mass_diminish_of_a_player_who_left() {
    // CR 800.4m: until the turn they would have begun.
    let mut g = multi(4);
    let bears = put(&mut g, 2, BEARS);
    diminish(&mut g, 2);
    turn_of(&mut g, 4, 1);
    g.concede(0);
    settle(&mut g);
    turn_of(&mut g, 5, 2);
    assert_eq!(pt(&g, bears), (1, 1));
    turn_of(&mut g, 6, 3);
    assert_eq!(pt(&g, bears), (1, 1));
    turn_of(&mut g, 7, 1);
    assert_eq!(pt(&g, bears), (2, 2));
}

// ---- Flatline ----

#[test]
fn flatline_at_four_seats() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, BEARS)).collect();
    put(&mut g, 1, ARCHON);
    untargeted(&mut g, 0, "Flatline");
    let now: Vec<_> = bears.iter().map(|&b| pt(&g, b)).collect();
    assert_eq!(now, [(3, 3), (0, 1), (0, 1), (0, 1)]);
    let late = put(&mut g, 2, BEARS);
    assert_eq!(pt(&g, late), (3, 3));
    turn_of(&mut g, 4, 1);
    assert!(bears.iter().all(|&b| pt(&g, b) == (3, 3)), "until end of turn");
}

#[test]
fn flatline_and_mass_diminish_in_both_orders() {
    for flatline_first in [true, false] {
        let mut g = game2();
        let theirs = put(&mut g, 1, BEARS);
        if flatline_first {
            untargeted(&mut g, 0, "Flatline");
            diminish(&mut g, 1);
        } else {
            diminish(&mut g, 1);
            untargeted(&mut g, 0, "Flatline");
        }
        assert_eq!(pt(&g, theirs), if flatline_first { (1, 1) } else { (0, 1) });
        turn_of(&mut g, 4, 1);
        assert_eq!(pt(&g, theirs), (1, 1), "Mass Diminish outlasts it");
    }
}

// ---- Graaz, Unstoppable Juggernaut ----

#[test]
fn graaz_makes_juggernauts_that_must_attack_past_walls() {
    let mut g = game2();
    let bears = put(&mut g, 0, BEARS);
    let wall = put(&mut g, 1, "Wall of Omens");
    let theirs = put(&mut g, 1, BEARS);
    let graaz = put(&mut g, 0, GRAAZ);
    assert_eq!(pt(&g, graaz), (7, 5));
    assert_eq!(pt(&g, bears), (5, 3));
    assert!(g.has_subtype(bears, "Juggernaut") && g.has_subtype(bears, "Bear"));
    assert_eq!(pt(&g, theirs), (2, 2));
    assert!(!g.has_subtype(theirs, "Juggernaut"));
    to_attacks(&mut g);
    assert!(!may_finish(&g));
    act(&mut g, Action::Attack(graaz));
    assert!(!may_finish(&g), "the Bears are a Juggernaut too");
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    to_blocks(&mut g);
    for a in [graaz, bears] {
        assert!(!may_block(&g, wall, a) && may_block(&g, theirs, a));
    }
    // Their own creatures needn't attack.
    turn_of(&mut g, 4, 1);
    to_attacks(&mut g);
    assert!(may_finish(&g));
}

#[test]
fn a_tapped_or_new_juggernaut_need_not_attack() {
    let mut g = game2();
    let graaz = put(&mut g, 0, GRAAZ);
    g.objects[graaz.0 as usize].tapped = true;
    untargeted(&mut g, 0, BEARS); // summoning sick
    advance(&mut g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
    assert!(g.step == Step::Main2 || may_finish(&g));
}

#[test]
fn graaz_without_his_abilities() {
    // The effect that starts in layer 4 goes on (CR 613.6); the two rules are gone.
    let mut g = game2();
    let bears = put(&mut g, 0, BEARS);
    let wall = put(&mut g, 1, "Wall of Omens");
    let graaz = put(&mut g, 0, GRAAZ);
    zap(&mut g, 0, "Lignify", obj(graaz));
    assert_eq!(pt(&g, graaz), (0, 4));
    assert_eq!(pt(&g, bears), (5, 3));
    to_attacks(&mut g);
    assert!(may_finish(&g));
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    to_blocks(&mut g);
    assert!(may_block(&g, wall, bears));
}

#[test]
fn graaz_changes_control() {
    let mut g = game2();
    let mine = put(&mut g, 0, BEARS);
    let theirs = put(&mut g, 1, BEARS);
    let graaz = put(&mut g, 1, GRAAZ);
    assert_eq!((pt(&g, mine), pt(&g, theirs)), ((2, 2), (5, 3)));
    zap(&mut g, 0, "Control Magic", obj(graaz));
    assert_eq!((pt(&g, mine), pt(&g, theirs)), ((5, 3), (2, 2)));
    assert!(g.has_subtype(mine, "Juggernaut") && !g.has_subtype(theirs, "Juggernaut"));
}

#[test]
fn archon_and_graaz_in_both_orders() {
    for archon_first in [true, false] {
        let mut g = game2();
        let bears = put(&mut g, 0, BEARS);
        let names = if archon_first {
            [ARCHON, GRAAZ]
        } else {
            [GRAAZ, ARCHON]
        };
        let [a, b] = names.map(|n| put(&mut g, 0, n));
        let (archon, graaz) = if archon_first { (a, b) } else { (b, a) };
        assert_eq!(pt(&g, bears), if archon_first { (5, 3) } else { (3, 3) });
        assert!(g.has_subtype(bears, "Juggernaut"));
        assert_eq!(pt(&g, archon), (5, 3));
        assert_eq!(pt(&g, graaz), (3, 3));
    }
}

#[test]
fn graaz_at_four_seats() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, BEARS)).collect();
    let wall = put(&mut g, 2, "Wall of Omens");
    let graaz = put(&mut g, 0, GRAAZ);
    assert_eq!(pt(&g, bears[0]), (5, 3));
    assert!((1..4).all(|p| pt(&g, bears[p]) == (2, 2)));
    to_attacks(&mut g);
    assert!(!may_finish(&g));
    act(&mut g, Action::AttackPlayer(graaz, 2));
    assert!(!may_finish(&g));
    act(&mut g, Action::AttackPlayer(bears[0], 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.pending == Pending::DeclareBlockers(2));
    assert!(!may_block(&g, wall, graaz) && may_block(&g, bears[2], graaz));
}

// ---- Inkfathom Witch ----

#[test]
fn inkfathom_witch() {
    let mut g = game2();
    let [blocked, unblocked, home] = [0, 0, 0].map(|p| put(&mut g, p, BEARS));
    let elf = put(&mut g, 1, "Llanowar Elves");
    let witch = put(&mut g, 0, "Inkfathom Witch");
    assert!(g.keywords(witch).has(Keywords::FEAR));
    attack(&mut g, &[(blocked, 1), (unblocked, 1)]);
    // Before blocks nothing is unblocked (CR 509.1h).
    act(&mut g, Action::Activate(witch, 0));
    settle_stack(&mut g);
    assert_eq!(pt(&g, unblocked), (2, 2));
    to_blocks(&mut g);
    act(
        &mut g,
        Action::Block {
            blocker: elf,
            attacker: blocked,
        },
    );
    act(&mut g, Action::FinishBlocks);
    act(&mut g, Action::Activate(witch, 0));
    settle_stack(&mut g);
    assert_eq!(pt(&g, unblocked), (4, 1));
    for x in [blocked, home] {
        assert_eq!(pt(&g, x), (2, 2));
    }
    assert_eq!(pt(&g, elf), (1, 1));
    let before = life(&g)[1];
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g)[1], before - 4);
    assert_eq!(pt(&g, unblocked), (4, 1), "until end of turn");
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, unblocked), (2, 2));
}

/// Passes until the stack is empty, and no further.
fn settle_stack(g: &mut Game) {
    while !g.items.is_empty() {
        act(g, Action::PassPriority);
    }
}

#[test]
fn a_creature_whose_blocker_died_is_still_blocked() {
    let mut g = game2();
    let bears = put(&mut g, 0, BEARS);
    let elf = put(&mut g, 1, "Llanowar Elves");
    let witch = put(&mut g, 0, "Inkfathom Witch");
    attack(&mut g, &[(bears, 1)]);
    to_blocks(&mut g);
    act(
        &mut g,
        Action::Block {
            blocker: elf,
            attacker: bears,
        },
    );
    act(&mut g, Action::FinishBlocks);
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    while let Pending::ChooseTarget(_) = g.pending {
        act(&mut g, Action::Target(obj(elf)));
    }
    settle_stack(&mut g);
    assert_eq!(zone(&g, elf), Zone::Graveyard);
    act(&mut g, Action::Activate(witch, 0));
    settle_stack(&mut g);
    assert_eq!(pt(&g, bears), (2, 2));
}

#[test]
fn another_players_witch_sees_every_unblocked_creature() {
    let mut g = multi(4);
    let [a, b, c] = [0, 0, 0].map(|p| put(&mut g, p, BEARS));
    let elf = put(&mut g, 1, "Llanowar Elves");
    let witch = put(&mut g, 3, "Inkfathom Witch");
    attack(&mut g, &[(a, 1), (b, 2), (c, 3)]);
    advance(&mut g, |g| g.pending == Pending::DeclareBlockers(1));
    act(
        &mut g,
        Action::Block {
            blocker: elf,
            attacker: a,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.pending == Pending::Priority(3));
    assert_eq!(g.step, Step::DeclareBlockers);
    act(&mut g, Action::Activate(witch, 0));
    settle_stack(&mut g);
    assert_eq!([a, b, c].map(|x| pt(&g, x)), [(2, 2), (4, 1), (4, 1)]);
}

// ---- The Flesh Is Weak ----

#[test]
fn the_flesh_is_weak() {
    let mut g = game2();
    let bears = put(&mut g, 0, BEARS);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, BEARS);
    let marked = put(&mut g, 1, BEARS);
    g.objects[marked.0 as usize].counters = 1;
    let flesh = untargeted(&mut g, 0, "The Flesh Is Weak");
    assert_eq!(zone(&g, elf), Zone::Graveyard, "-1/-1 before the counters come");
    assert_eq!(g.obj(bears).counters, 1);
    assert!(g.types_of(bears).artifact && g.types_of(bears).creature);
    assert_eq!(pt(&g, bears), (3, 3));
    assert_eq!(pt(&g, theirs), (1, 1), "anyone's");
    assert!(!g.types_of(marked).artifact, "only yours");
    assert_eq!(pt(&g, marked), (2, 2));
    let late = put(&mut g, 0, BEARS);
    assert_eq!(pt(&g, late), (1, 1), "no counter");
    // An artifact for whatever asks.
    let c = hand(&mut g, 0, "Disenchant");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&bears) && !offered.contains(&late));
    run(&mut g, pick(vec![obj(flesh)]));
    assert!(!g.types_of(bears).artifact);
    assert_eq!(pt(&g, bears), (3, 3));
    assert_eq!(pt(&g, theirs), (2, 2));
}

#[test]
fn the_flesh_is_weak_and_the_archon() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, BEARS)).collect();
    put(&mut g, 1, ARCHON);
    untargeted(&mut g, 0, "The Flesh Is Weak");
    let now: Vec<_> = bears.iter().map(|&b| pt(&g, b)).collect();
    assert_eq!(now, [(4, 4), (2, 2), (2, 2), (2, 2)]);
}

// ---- In Too Deep ----

#[test]
fn in_too_deep_on_a_creature() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let ring = put(&mut g, 1, "Sol Ring");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    let c = hand(&mut g, 0, "In Too Deep");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&angel) && !offered.contains(&ring));
    assert!(!offered.iter().any(|&x| g.types_of(x).land));
    act(&mut g, Action::Target(obj(angel)));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    assert!(!g.legal_actions().contains(&Action::Cast(bolt)), "split second");
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Battlefield);
    let t = g.types_of(angel);
    assert!(t.artifact && !t.creature);
    assert!(g.has_subtype(angel, "Clue") && !g.has_subtype(angel, "Angel"));
    assert_eq!(g.colors_of(angel), [false; 5]);
    assert_eq!(g.keywords(angel), Keywords::NONE);
    // Its controller uses it.
    assert!(abilities(&g, angel).is_empty());
    act(&mut g, Action::PassPriority);
    let use_it = abilities(&g, angel);
    assert_eq!(use_it.len(), 1);
    let n = g.players[1].hand.len();
    act(&mut g, use_it[0]);
    assert_eq!(zone(&g, angel), Zone::Graveyard, "a cost");
    settle_stack(&mut g);
    assert_eq!(g.players[1].hand.len(), n + 1);
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn in_too_deep_takes_every_other_ability() {
    let mut g = game_with(2, 8);
    let elf = put(&mut g, 0, "Llanowar Elves");
    let entity = put(&mut g, 0, "Mirror Entity");
    let walker = put(&mut g, 0, "Liliana, Death's Majesty");
    g.objects[walker.0 as usize].loyalty = 5;
    let c = zap(&mut g, 0, "In Too Deep", obj(elf));
    assert!(!g.mana_sources(0).iter().any(|s| s.0 == elf));
    zap(&mut g, 0, "In Too Deep", obj(entity));
    assert_eq!(abilities(&g, entity).len(), 1);
    assert!(!g.has_subtype(entity, "Elf"), "no changeling");
    zap(&mut g, 0, "Disenchant", obj(c));
    assert!(g.types_of(elf).creature && !g.types_of(elf).artifact);
    assert!(g.has_subtype(elf, "Elf") && !g.has_subtype(elf, "Clue"));
    zap(&mut g, 0, "In Too Deep", obj(walker));
    let t = g.types_of(walker);
    assert!(t.artifact && t.legendary && !t.planeswalker);
    assert_eq!(zone(&g, walker), Zone::Battlefield);
    let loyalty = |a: &Action| matches!(*a, Action::Loyalty(x, _) if x == walker);
    assert!(!g.legal_actions().iter().any(loyalty));
    assert_eq!(abilities(&g, walker).len(), 1);
}

#[test]
fn in_too_deep_on_a_clue() {
    let mut g = game2();
    put(&mut g, 0, "Hungry Lynx"); // another lane's Aura rule is on too
    let clue = token(&mut g, 0, "Clue");
    let c = zap(&mut g, 0, "In Too Deep", obj(clue));
    settle(&mut g);
    assert_eq!(g.obj(c).attached_to.map(|a| a.0), Some(clue));
    assert_eq!(abilities(&g, clue).len(), 1, "its own is lost");
}

#[test]
fn a_clue_after_the_abilities_were_lost() {
    // Polymorphist's Jest took them before In Too Deep gave this one (CR 613.7).
    let mut g = game_with(2, 8);
    let elf = put(&mut g, 0, "Llanowar Elves");
    zap(&mut g, 0, "Polymorphist's Jest", Target::Player(0));
    zap(&mut g, 0, "In Too Deep", obj(elf));
    assert_eq!(abilities(&g, elf).len(), 1);
    assert_eq!(g.colors_of(elf), [false; 5]);
}

#[test]
fn clue_and_treasure_the_newer_decides() {
    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    zap(&mut g, 0, "Minimus Containment", obj(elf));
    assert!(g.has_subtype(elf, "Treasure"));
    let deep = hand(&mut g, 0, "In Too Deep");
    assert!(
        !g.legal_actions().contains(&Action::Cast(deep)),
        "a Treasure isn't legal"
    );

    let mut g = game2();
    let elf = put(&mut g, 0, "Llanowar Elves");
    let deep = zap(&mut g, 0, "In Too Deep", obj(elf));
    zap(&mut g, 0, "Minimus Containment", obj(elf));
    assert!(g.has_subtype(elf, "Treasure") && !g.has_subtype(elf, "Clue"));
    assert_eq!(zone(&g, deep), Zone::Graveyard, "CR 704.5m");
}

// ---- Hungry Lynx ----

#[test]
fn hungry_lynx_at_four_seats() {
    let mut g = multi(4);
    let lynx = put(&mut g, 0, "Hungry Lynx");
    let cat = put(&mut g, 0, "Leonin Relic-Warder");
    let theirs = put(&mut g, 1, "Leonin Relic-Warder");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!((g.active, g.pending), (0, Pending::ChooseTarget(0)));
    let players = [1, 2, 3].map(|q| Action::Target(Target::Player(q)));
    assert_eq!(g.legal_actions(), players);
    act(&mut g, players[1]);
    settle_stack(&mut g);
    let rats = tokens(&g, 2, "Rat");
    assert_eq!(rats.len(), 1);
    assert_eq!(pt(&g, rats[0]), (1, 1));
    assert!(g.keywords(rats[0]).has(Keywords::DEATHTOUCH));
    assert_eq!(g.colors_of(rats[0]), [false, false, true, false, false]);
    // Not in another player's end step.
    turn_of(&mut g, 5, 2);
    assert_eq!((0..4).map(|p| tokens(&g, p, "Rat").len()).sum::<usize>(), 1);
    zap(&mut g, 2, "Murder", obj(rats[0]));
    assert_eq!([lynx, cat, theirs].map(|x| g.obj(x).counters), [1, 1, 0]);
}

#[test]
fn hungry_lynx_and_two_rats_at_once() {
    let mut g = game2();
    let lynx = put(&mut g, 0, "Hungry Lynx");
    let rats = [0, 1].map(|p| put(&mut g, p, "Rat Colony"));
    let bears = put(&mut g, 1, BEARS);
    for r in rats {
        g.objects[r.0 as usize].damage = 1;
    }
    zap(&mut g, 0, "Murder", obj(bears));
    assert!(rats.iter().all(|&r| zone(&g, r) == Zone::Graveyard));
    assert_eq!(g.obj(lynx).counters, 2, "a Rat each, anyone's; not the Bears");
}

#[test]
fn rats_cant_block_cats() {
    let mut g = game2();
    let lynx = put(&mut g, 0, "Hungry Lynx");
    let cat = put(&mut g, 0, "Leonin Relic-Warder");
    let bears = put(&mut g, 0, BEARS);
    let rat = put(&mut g, 1, "Rat Colony");
    attack(&mut g, &[(lynx, 1), (cat, 1), (bears, 1)]);
    to_blocks(&mut g);
    assert!(!may_block(&g, rat, lynx) && !may_block(&g, rat, cat));
    assert!(may_block(&g, rat, bears));
}
