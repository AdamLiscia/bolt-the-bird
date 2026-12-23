//! Push 4 core, lane fill7: Queen Marchesa, Ian the Reckless, Shelinda and Kolvori. Scripts in
//! src/scripts/w4_c_fill7.rs, the engine's pieces in bolt-core/src/game/w4c_fill7.rs and lane cond's.
//! Helpers copied from tests/w4_c_cmdr1.rs.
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
    game_led_by(n, k, "Bello, Bard of the Brambles")
}

/// `game_with` with `leader` as seat 0's commander.
fn game_led_by(n: usize, k: usize, leader: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n)
        .map(|p| vec![cid(if p == 0 { leader } else { names[p % 2] })])
        .collect();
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

/// Passes until attackers are declared, then attacks `q` with `attackers` and resolves the attack
/// triggers with `f`. Still in the declare attackers step.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

fn cast_x(g: &mut Game, card: ObjId, x: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastX(card, x));
    run(g, f);
}

/// Activates `id`'s ability `n`, answering with `f`, and resolves it.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn put_n(g: &mut Game, p: usize, name: &str, n: usize) -> Vec<ObjId> {
    (0..n).map(|_| put(g, p, name)).collect()
}

/// `game_n` with `name` as seat 0's commander, in the command zone; the game and the commander.
fn game_as(n: usize, name: &str) -> (Game, ObjId) {
    let mut g = game_led_by(n, 5, name);
    g.multi_combat = n > 2;
    let c = g.commanders[0].expect("a commander");
    assert_eq!(g.obj(c).zone, Zone::Command);
    (g, c)
}

fn untap_all(g: &mut Game, p: usize) {
    for x in g.permanents(p).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = false;
    }
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// Casts `name` from the command zone for its mana value, then again for {2} more (CR 903.8).
/// It's on the battlefield afterwards, able to attack.
fn from_command_zone(n: usize, name: &str, mana_value: usize) -> (Game, ObjId) {
    let (mut g, c) = game_as(n, name);
    for tax in [0, 2] {
        untap_all(&mut g, 0);
        let before = untapped_lands(&g, 0);
        cast_with(&mut g, c, first);
        assert_eq!(g.obj(c).zone, Zone::Battlefield, "{name}");
        assert_eq!(before - untapped_lands(&g, 0), mana_value + tax, "{name}");
        if tax == 0 {
            g.move_card(c, Zone::Command);
            assert_eq!(g.obj(c).zone, Zone::Command, "{name}");
        }
    }
    untap_all(&mut g, 0);
    g.objects[c.0 as usize].since_turn = 0;
    (g, c)
}

/// Puts `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    assert_eq!(g.players[p].library.last(), Some(&c));
    c
}

/// A token for `p`, there since before this turn.
fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let s = set("CMD").unwrap();
    let def = (0..s.defs.len())
        .find(|&i| s.defs[i].token && s.defs[i].name == name)
        .unwrap_or_else(|| panic!("no {name} token"));
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// To the end step of the turn under way, its triggers on the stack or asking for targets.
fn to_end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

#[test]
fn every_lane_w4_c_fill7_card_is_supported() {
    let missing: Vec<&&str> = bolt_cards::scripts::W4_C_FILL7_SCRIPTED
        .iter()
        .filter(|n| !set("CMD").unwrap().supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// Everyone passes until the permanent spell `c` has resolved.
fn resolve_spell(g: &mut Game, c: ObjId) {
    while g.obj(c).zone == Zone::Stack {
        act(g, Action::PassPriority);
    }
}

/// Seat 0 has priority with a triggered ability on the stack.
fn trigger_waits(g: &Game) {
    assert_eq!(g.items.len(), 1, "the trigger is on the stack");
    assert_eq!(g.pending, Pending::Priority(0));
}

fn plus(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

// ---- Queen Marchesa ----

const MARCHESA: &str = "Queen Marchesa";

#[test]
fn queen_marchesa_makes_you_the_monarch() {
    for n in [2, 4] {
        let mut g = multi(n);
        let queen = hand(&mut g, 0, MARCHESA);
        cast_with(&mut g, queen, first);
        assert_eq!(g.monarch.map(|m| m.0), Some(0), "{n} seats");
        assert!(g.keywords(queen).has(Keywords::DEATHTOUCH.with(Keywords::HASTE)));
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(
            tokens(&g, 0, "Assassin").is_empty(),
            "you're the monarch, {n} seats"
        );
    }
}

#[test]
fn queen_marchesa_sends_an_assassin_while_an_opponent_reigns() {
    for n in [2, 4] {
        for monarch in [None, Some(n - 1)] {
            let mut g = multi(n);
            let queen = put(&mut g, 0, MARCHESA);
            g.monarch = monarch.map(|q| (q, queen));
            // Only at her controller's upkeep.
            turn_of(&mut g, 4, 1);
            assert!(tokens(&g, 0, "Assassin").is_empty());
            turn_of(&mut g, 3 + n as u32, 0);
            let made = tokens(&g, 0, "Assassin");
            assert_eq!(
                made.len(),
                usize::from(monarch.is_some()),
                "{monarch:?}, {n} seats"
            );
            for t in made {
                assert_eq!((g.power(t), g.toughness(t)), (1, 1));
                assert!(g.keywords(t).has(Keywords::DEATHTOUCH.with(Keywords::HASTE)));
            }
        }
    }
}

// ---- Ian the Reckless ----

const IAN: &str = "Ian the Reckless";

/// Aims at player `q`, and answers "you may" with `yes`.
fn at_player(q: usize, yes: bool) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let may = if yes { Action::Yes } else { Action::No };
        let aim = Action::Target(Target::Player(q));
        [may, aim].into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

#[test]
fn ian_burns_you_and_any_target_if_hes_modified_and_you_want() {
    for n in [2, 4] {
        for (counters, yes) in [(0, true), (1, true), (1, false)] {
            let mut g = multi(n);
            let ian = put(&mut g, 0, IAN);
            g.objects[ian.0 as usize].counters = counters;
            let before = life(&g);
            attack(&mut g, &[ian], 1, at_player(n - 1, yes));
            let hurt = if counters > 0 && yes { 3 } else { 0 };
            let now = life(&g);
            assert_eq!(before[0] - now[0], hurt, "you, {counters} {yes}, {n} seats");
            assert_eq!(
                before[n - 1] - now[n - 1],
                hurt,
                "the target, {counters} {yes}, {n} seats"
            );
        }
    }
}

#[test]
fn ian_burns_with_his_last_power_and_modification() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ian = put(&mut g, 0, IAN);
        g.objects[ian.0 as usize].counters = 2;
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let a = if g.multi_combat {
            Action::AttackPlayer(ian, 1)
        } else {
            Action::Attack(ian)
        };
        act(&mut g, a);
        act(&mut g, Action::FinishAttacks);
        act(&mut g, Action::Target(Target::Player(1)));
        trigger_waits(&g);
        let before = life(&g);
        let murder = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(murder));
        act(&mut g, Action::Target(Target::Object(ian)));
        run(&mut g, at_player(1, true));
        assert_eq!(g.obj(ian).zone, Zone::Graveyard);
        let now = life(&g);
        // CR 608.2h: 2/1 with two +1/+1 counters as he last was.
        assert_eq!((before[0] - now[0], before[1] - now[1]), (4, 4), "{n} seats");
    }
}

// ---- Shelinda, Yevon Acolyte ----

const SHELINDA: &str = "Shelinda, Yevon Acolyte";

#[test]
fn shelinda_grows_the_smaller_creature_or_herself() {
    for n in [2, 4] {
        let mut g = multi(n);
        let shelinda = hand(&mut g, 0, SHELINDA);
        cast_with(&mut g, shelinda, first);
        assert_eq!(plus(&g, shelinda), 0, "another creature");
        let memnite = hand(&mut g, 0, "Memnite");
        cast_with(&mut g, memnite, first);
        assert_eq!(
            (plus(&g, memnite), plus(&g, shelinda)),
            (1, 0),
            "1 < 2, {n} seats"
        );
        let bear = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, bear, first);
        assert_eq!(
            (plus(&g, bear), plus(&g, shelinda)),
            (0, 1),
            "2 isn't less, {n} seats"
        );
        let next = hand(&mut g, 0, "Grizzly Bears");
        cast_with(&mut g, next, first);
        assert_eq!((plus(&g, next), plus(&g, shelinda)), (1, 1), "2 < 3, {n} seats");
    }
}

/// Seat 0's `name` enters, and in response to Shelinda's trigger `spell` hits it or her.
fn in_response(n: usize, name: &str, spell: &str, her: bool) -> (Game, ObjId, ObjId) {
    let mut g = multi(n);
    let shelinda = put(&mut g, 0, SHELINDA);
    let c = hand(&mut g, 0, name);
    act(&mut g, Action::Cast(c));
    resolve_spell(&mut g, c);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    trigger_waits(&g);
    let s = hand(&mut g, 0, spell);
    act(&mut g, Action::Cast(s));
    act(
        &mut g,
        Action::Target(Target::Object(if her { shelinda } else { c })),
    );
    settle(&mut g);
    (g, shelinda, c)
}

#[test]
fn shelinda_compares_what_left_as_it_last_was() {
    for n in [2, 4] {
        // The creature is gone: smaller, it would have got the counter; else she does.
        let (g, shelinda, c) = in_response(n, "Memnite", "Unsummon", false);
        assert_eq!((g.obj(c).zone, plus(&g, shelinda)), (Zone::Hand, 0), "{n} seats");
        let (g, shelinda, c) = in_response(n, "Grizzly Bears", "Unsummon", false);
        assert_eq!((g.obj(c).zone, plus(&g, shelinda)), (Zone::Hand, 1), "{n} seats");
        // She is gone, a 2/2 to the last.
        let (g, _, c) = in_response(n, "Memnite", "Murder", true);
        assert_eq!(plus(&g, c), 1, "{n} seats");
        let (g, _, c) = in_response(n, "Grizzly Bears", "Murder", true);
        assert_eq!(plus(&g, c), 0, "{n} seats");
        // Both as they are while it resolves: a 4/4 Memnite isn't smaller.
        let (g, shelinda, c) = in_response(n, "Memnite", "Giant Growth", false);
        assert_eq!((plus(&g, c), plus(&g, shelinda)), (0, 1), "{n} seats");
    }
}

// ---- Kolvori, God of Kinship // The Ringhart Crest ----

const KOLVORI: &str = "Kolvori, God of Kinship";

#[test]
fn kolvori_grows_with_three_legendary_creatures() {
    for n in [2, 4] {
        let mut g = multi(n);
        let kolvori = put(&mut g, 0, KOLVORI);
        put(&mut g, 0, "Ragavan, Nimble Pilferer");
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 1, "Baird, Steward of Argive");
        assert_eq!((g.power(kolvori), g.toughness(kolvori)), (2, 4), "two, {n} seats");
        assert!(!g.keywords(kolvori).has(Keywords::VIGILANCE));
        put(&mut g, 0, "Baird, Steward of Argive");
        assert_eq!(
            (g.power(kolvori), g.toughness(kolvori)),
            (6, 6),
            "three, {n} seats"
        );
        assert!(g.keywords(kolvori).has(Keywords::VIGILANCE));
    }
}

#[test]
fn kolvori_finds_a_legendary_creature_in_the_top_six() {
    for n in [2, 4] {
        for take in [true, false] {
            let mut g = multi(n);
            let kolvori = put(&mut g, 0, KOLVORI);
            // From the bottom up: the first is seventh from the top.
            let deep = on_top(&mut g, 0, "Ragavan, Nimble Pilferer");
            let baird = on_top(&mut g, 0, "Baird, Steward of Argive");
            for name in ["Grizzly Bears", "Bonesplitter", "Forest", "Serra Angel", "Shock"] {
                on_top(&mut g, 0, name);
            }
            act(&mut g, Action::Activate(kolvori, 0));
            let mut offered = Vec::new();
            run(&mut g, |g| {
                offered = g.legal_actions();
                if take {
                    Action::Pick(baird)
                } else {
                    Action::No
                }
            });
            offered.sort_by_key(|a| *a != Action::Pick(baird));
            assert_eq!(offered, vec![Action::Pick(baird), Action::No], "{n} seats");
            let zone = if take { Zone::Hand } else { Zone::Library };
            assert_eq!(g.obj(baird).zone, zone, "{n} seats");
            assert_eq!(g.players[0].library.last(), Some(&deep), "the rest went under it");
        }
    }
}

#[test]
fn the_ringhart_crest_pays_for_its_type_and_for_legendary_creatures() {
    for n in [2, 4] {
        let mut g = multi(n);
        let elf = hand(&mut g, 0, "Llanowar Elves");
        let bear = hand(&mut g, 0, "Grizzly Bears");
        let growth = hand(&mut g, 0, "Giant Growth");
        let legend = hand(&mut g, 0, KOLVORI);
        let crest = hand(&mut g, 0, KOLVORI);
        act(&mut g, Action::CastModal(crest, 1));
        run(&mut g, |g| match &g.decision {
            Some(Decision::ChooseCreatureType { options, .. }) => {
                let i = options.iter().position(|t| t == "Elf").expect("Elf");
                Action::Mode(i as u8)
            }
            _ => first(g),
        });
        assert_eq!(g.def_of(crest).name, "The Ringhart Crest");
        let castable = |g: &Game, c| g.legal_actions().contains(&Action::Cast(c));
        for x in g.permanents(0).filter(|&x| x != crest).collect::<Vec<_>>() {
            g.objects[x.0 as usize].tapped = true;
        }
        assert!(castable(&g, elf), "the chosen type, {n} seats");
        assert!(!castable(&g, growth), "not a creature spell, {n} seats");
        // Two Plains and a Forest: the Crest makes the fourth mana, or the second green.
        let plains = named(&g, 0, "Plains");
        let forest = named(&g, 0, "Forest");
        for x in [plains[0], plains[1]] {
            g.objects[x.0 as usize].tapped = false;
        }
        assert!(!castable(&g, bear), "another type, {n} seats");
        g.objects[forest[0].0 as usize].tapped = false;
        assert!(castable(&g, legend), "a legendary creature, {n} seats");
        act(&mut g, Action::Cast(legend));
        settle(&mut g);
        assert_eq!(g.obj(legend).zone, Zone::Battlefield);
        assert!(g.obj(crest).tapped, "{n} seats");
    }
}

/// The untapped permanents of seat 0 are now just these.
fn only_untapped(g: &mut Game, keep: &[ObjId]) {
    for x in g.permanents(0).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = !keep.contains(&x);
    }
}

/// Cast as its back face, Kolvori is an artifact spell: the Crest's mana isn't for it.
#[test]
fn the_ringhart_crest_doesnt_pay_for_another_crest() {
    for n in [2, 4] {
        let mut g = multi(n);
        let crest = hand(&mut g, 0, KOLVORI);
        act(&mut g, Action::CastModal(crest, 1));
        settle(&mut g);
        assert_eq!(g.def_of(crest).name, "The Ringhart Crest");
        let second = hand(&mut g, 0, KOLVORI);
        let as_crest = Action::CastModal(second, 1);
        let (plains, forest) = (named(&g, 0, "Plains"), named(&g, 0, "Forest"));
        only_untapped(&mut g, &[crest, plains[0]]);
        assert!(
            !g.legal_actions().contains(&as_crest),
            "{{1}}{{G}} with the Crest's {{G}}, {n} seats"
        );
        // The creature on the front may be paid for with it.
        only_untapped(&mut g, &[crest, plains[0], plains[1], forest[0]]);
        assert!(g.legal_actions().contains(&Action::Cast(second)), "{n} seats");
        // With lands alone the back is offered, and cast with the lands.
        only_untapped(&mut g, &[crest, plains[0], forest[0]]);
        assert!(g.legal_actions().contains(&as_crest), "{n} seats");
        assert!(!g.legal_actions().contains(&Action::Cast(second)), "{n} seats");
        act(&mut g, as_crest);
        assert_eq!(g.obj(second).zone, Zone::Stack);
        assert_eq!(g.def_of(second).name, "The Ringhart Crest");
        assert!(!g.obj(crest).tapped && g.obj(plains[0]).tapped && g.obj(forest[0]).tapped);
    }
}

/// The other way round: mana for artifact spells only pays for the back and not for the front.
#[test]
fn artifact_mana_pays_for_the_crest_and_not_for_kolvori() {
    for n in [2, 4] {
        let mut g = multi(n);
        let engineer = put(&mut g, 0, "Vedalken Engineer");
        let card = hand(&mut g, 0, KOLVORI);
        let as_crest = Action::CastModal(card, 1);
        let plains = named(&g, 0, "Plains");
        only_untapped(&mut g, &[engineer, plains[0], plains[1]]);
        assert!(!g.legal_actions().contains(&Action::Cast(card)), "{n} seats");
        only_untapped(&mut g, &[engineer]);
        assert!(g.legal_actions().contains(&as_crest), "{n} seats");
        act(&mut g, as_crest);
        assert_eq!(g.obj(card).zone, Zone::Stack);
        assert!(g.obj(engineer).tapped, "{n} seats");
    }
}

#[test]
fn a_game_without_these_cards_is_unchanged() {
    // An ordinary creature entering, attacking and dying triggers nothing of this lane's.
    for n in [2, 4] {
        let mut g = multi(n);
        g.monarch = Some((1, ObjId(0)));
        let bear = put(&mut g, 0, "Grizzly Bears");
        g.objects[bear.0 as usize].counters = 1;
        let memnite = hand(&mut g, 0, "Memnite");
        cast_with(&mut g, memnite, first);
        assert_eq!(plus(&g, memnite), 0);
        let before = life(&g);
        attack(&mut g, &[bear], 1, first);
        assert_eq!(life(&g), before, "{n} seats");
        assert!(g.items.is_empty());
    }
}
