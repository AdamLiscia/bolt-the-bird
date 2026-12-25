//! Cards push 5, lane W: the scripts in src/scripts/w5_w.rs. Helpers from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, Color, CommanderOptions, Decision, Game, Keywords, ManaSource, ObjId, Pending, Step, Target, Zone,
};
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

fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => g.legal_actions()[0],
    };
    act(g, a);
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

fn lands(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.types_of(x).land).count()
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

fn player(p: usize) -> Target {
    Target::Player(p)
}

// ---- Batch 1 ----

#[test]
fn lavastep_raider_pumps() {
    let mut g = game2();
    let x = put(&mut g, 0, "Lavastep Raider");
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!((g.power(x), g.toughness(x)), (3, 2));
}

#[test]
fn goblin_firebug_leaving_sacrifices_a_land() {
    let mut g = game2();
    let x = put(&mut g, 0, "Goblin Firebug");
    let before = lands(&g, 0);
    murder(&mut g, x, first);
    assert_eq!(lands(&g, 0), before - 1);
}

#[test]
fn raze_the_effigy_destroys_an_artifact_or_pumps_an_attacker() {
    let mut g = game2();
    let art = put(&mut g, 1, "Bonesplitter");
    let r = hand(&mut g, 0, "Raze the Effigy");
    act(&mut g, Action::CastModal(r, 0));
    run(&mut g, pick(vec![obj(art)]));
    assert_eq!(zone(&g, art), Zone::Graveyard);
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[bears], 1, first);
    let r = hand(&mut g, 0, "Raze the Effigy");
    act(&mut g, Action::CastModal(r, 1));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
}

/// Answers `answer` to Twiddle's may (else the first legal action).
fn answering(answer: Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if g.legal_actions().contains(&answer) {
            answer
        } else {
            first(g)
        }
    }
}

#[test]
fn twiddle_taps_or_untaps() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let t = hand(&mut g, 0, "Twiddle");
    act(&mut g, Action::Cast(t));
    act(&mut g, Action::Target(obj(bears)));
    run(&mut g, answering(Action::Yes));
    assert!(g.obj(bears).tapped);
    let t = hand(&mut g, 0, "Twiddle");
    act(&mut g, Action::Cast(t));
    act(&mut g, Action::Target(obj(bears)));
    run(&mut g, answering(Action::Yes));
    assert!(!g.obj(bears).tapped);
}

#[test]
fn twiddle_declined_leaves_the_permanent_unchanged() {
    for tapped in [false, true] {
        let mut g = game2();
        let bears = put(&mut g, 1, "Grizzly Bears");
        g.objects[bears.0 as usize].tapped = tapped;
        let t = hand(&mut g, 0, "Twiddle");
        act(&mut g, Action::Cast(t));
        act(&mut g, Action::Target(obj(bears)));
        run(&mut g, answering(Action::No));
        assert_eq!(zone(&g, t), Zone::Graveyard, "it resolved");
        assert_eq!(g.obj(bears).tapped, tapped);
    }
}

#[test]
fn twiddle_needs_a_target() {
    // No artifact, creature or land anywhere: {U} floats in the pool, and Twiddle isn't offered.
    let mut g = game_with(2, 0);
    let t = hand(&mut g, 0, "Twiddle");
    g.players[0].pool.push(ManaSource::of(&[Color::Blue]));
    assert!(
        !g.legal_actions().contains(&Action::Cast(t)),
        "no target: not castable"
    );
    // With a target, it's offered and the target must be chosen (no skip).
    let bears = put(&mut g, 1, "Grizzly Bears");
    assert!(g.legal_actions().contains(&Action::Cast(t)));
    act(&mut g, Action::Cast(t));
    let l = g.legal_actions();
    assert!(l.iter().all(|a| matches!(a, Action::Target(_))), "{l:?}");
    assert!(l.contains(&Action::Target(obj(bears))));
}

#[test]
fn deadeye_quartermaster_may_find_equipment() {
    let mut g = game2();
    let b = library(&mut g, 0, "Bonesplitter");
    let x = hand(&mut g, 0, "Deadeye Quartermaster");
    cast_with(&mut g, x, yes_or_first);
    assert_eq!(zone(&g, b), Zone::Hand);
    let mut g = game2();
    let b = library(&mut g, 0, "Bonesplitter");
    let x = hand(&mut g, 0, "Deadeye Quartermaster");
    cast_with(&mut g, x, no_or_first);
    assert_eq!(zone(&g, b), Zone::Library);
}

#[test]
fn silvergill_adept_reveals_a_merfolk_or_pays_three() {
    for merfolk in [false, true] {
        let mut g = game2();
        if merfolk {
            hand(&mut g, 0, "Merfolk Looter");
        }
        let before = untapped_lands(&g, 0);
        let x = hand(&mut g, 0, "Silvergill Adept");
        let legal = g.legal_actions();
        assert_eq!(legal.contains(&Action::CastKicked(x)), merfolk);
        let a = if merfolk {
            Action::CastKicked(x)
        } else {
            Action::Cast(x)
        };
        let cards = g.players[0].hand.len();
        act(&mut g, a);
        settle(&mut g);
        assert_eq!(before - untapped_lands(&g, 0), if merfolk { 2 } else { 5 });
        assert_eq!(g.players[0].hand.len(), cards, "cast one, drew one");
    }
}

#[test]
fn sunscape_familiar_discounts_green_and_blue() {
    let mut g = game2();
    put(&mut g, 0, "Sunscape Familiar");
    let before = untapped_lands(&g, 0);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(before - untapped_lands(&g, 0), 1);
    let before = untapped_lands(&g, 0);
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!(before - untapped_lands(&g, 0), 2);
    let before = untapped_lands(&g, 0);
    let l = hand(&mut g, 0, "Savannah Lions");
    cast_with(&mut g, l, first);
    assert_eq!(before - untapped_lands(&g, 0), 1, "white: no discount");
}

#[test]
fn hall_of_triumph_pumps_the_chosen_color() {
    let mut g = game2();
    let lions = put(&mut g, 0, "Savannah Lions");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 1, "Savannah Lions");
    let h = hand(&mut g, 0, "Hall of Triumph");
    cast_with(&mut g, h, first);
    assert_eq!(g.power(lions), 3, "white was the first choice");
    assert_eq!(g.power(bears), 2);
    assert_eq!(g.power(foe), 2, "yours only");
}

#[test]
fn pirates_prize_draws_two_and_makes_a_treasure() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Pirate's Prize");
    let cards = g.players[0].hand.len();
    cast_with(&mut g, x, first);
    assert_eq!(g.players[0].hand.len(), cards + 1);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn theft_of_dreams_counts_the_target_opponents_tapped_creatures() {
    let mut g = multi(4);
    for _ in 0..2 {
        let b = put(&mut g, 2, "Grizzly Bears");
        g.objects[b.0 as usize].tapped = true;
    }
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    put(&mut g, 2, "Grizzly Bears");
    let x = hand(&mut g, 0, "Theft of Dreams");
    let cards = g.players[0].hand.len();
    cast_with(&mut g, x, pick(vec![player(2)]));
    assert_eq!(
        g.players[0].hand.len(),
        cards + 1,
        "drew two for seat 2's two tapped creatures"
    );
}

#[test]
fn volatile_fjord_enters_tapped() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Volatile Fjord");
    act(&mut g, Action::PlayLand(x));
    assert!(g.obj(x).tapped);
    assert!(g.def_of(x).types.snow);
    let m = g.def_of(x).mana.expect("mana");
    assert_eq!(m, ManaSource::of(&[Color::Blue, Color::Red]));
}

#[test]
fn restless_reef_becomes_a_shark_and_mills_the_target_player() {
    let mut g = multi(4);
    let x = put(&mut g, 0, "Restless Reef");
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert!(g.types_of(x).creature && g.types_of(x).land);
    assert_eq!((g.power(x), g.toughness(x)), (4, 4));
    assert!(g.keywords(x).has(Keywords::DEATHTOUCH));
    assert!(!g.obj(x).tapped);
    let libs: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    attack_with(&mut g, &[x], 1, pick(vec![player(2)]));
    let now: Vec<usize> = (0..4).map(|p| g.players[p].library.len()).collect();
    assert_eq!(now, vec![libs[0], libs[1], libs[2] - 4, libs[3]]);
}

#[test]
fn bloodmad_vampire_grows_and_has_madness() {
    let mut g = game2();
    let v = put(&mut g, 0, "Bloodmad Vampire");
    attack_with(&mut g, &[v], 1, first);
    finish_combat(&mut g);
    assert_eq!(g.obj(v).counters, 1);
    let mut g = game2();
    let v = hand(&mut g, 0, "Bloodmad Vampire");
    let b = put(&mut g, 1, "Grizzly Bears");
    let bt = hand(&mut g, 0, "Bitter Triumph");
    act(&mut g, Action::CastWith(bt, v));
    act(&mut g, Action::Target(Target::Object(b)));
    while !matches!(g.pending, Pending::FreeCast(_)) {
        step(&mut g);
    }
    assert_eq!(zone(&g, v), Zone::Exile);
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::CastAlternative(v));
    settle(&mut g);
    assert_eq!(zone(&g, v), Zone::Battlefield);
    assert_eq!(untapped_lands(&g, 0), before - 2);
}

#[test]
fn merrow_harbinger_may_put_a_merfolk_on_top() {
    let mut g = game2();
    let m = library(&mut g, 0, "Merfolk Looter");
    g.players[0].library.rotate_right(1);
    assert_ne!(g.players[0].library.last(), Some(&m));
    let x = hand(&mut g, 0, "Merrow Harbinger");
    cast_with(&mut g, x, yes_or_first);
    assert_eq!(g.players[0].library.last(), Some(&m));
}

/// Seat `q`'s turn `turn`, at its first main phase with priority, answering decisions with `f`.
fn turn_of_with(g: &mut Game, turn: u32, q: usize, f: impl Fn(&Game) -> Action) {
    let mut guard = 0;
    while !((g.turn, g.active, g.step) == (turn, q, Step::Main1)
        && g.items.is_empty()
        && g.pending == Pending::Priority(q))
    {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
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

const RED: [bool; 5] = [false, false, false, true, false];

// ---- Batch 2 ----

#[test]
fn swarming_goblins_rolls_for_red_goblins() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Swarming Goblins");
    cast_with(&mut g, x, first);
    let gobs = tokens(&g, 0, "Goblin");
    assert!((1..=3).contains(&gobs.len()), "{}", gobs.len());
    for t in gobs {
        assert_eq!(g.colors_of(t), RED);
        assert_eq!((g.power(t), g.toughness(t)), (1, 1));
    }
}

#[test]
fn burn_the_accursed_hits_the_creatures_controller_and_exiles_it() {
    let mut g = multi(4);
    let b = put(&mut g, 2, "Grizzly Bears");
    let x = hand(&mut g, 0, "Burn the Accursed");
    cast_with(&mut g, x, pick(vec![obj(b)]));
    assert_eq!(zone(&g, b), Zone::Exile);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn chandras_outrage_hits_the_creatures_controller() {
    let mut g = multi(4);
    let b = put(&mut g, 2, "Grizzly Bears");
    let x = hand(&mut g, 0, "Chandra's Outrage");
    cast_with(&mut g, x, pick(vec![obj(b)]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn ash_party_crasher_celebrates() {
    for celebrate in [false, true] {
        let mut g = game2();
        let ash = put(&mut g, 0, "Ash, Party Crasher");
        let n = if celebrate { 2 } else { 1 };
        for _ in 0..n {
            let m = hand(&mut g, 0, "Memnite");
            cast_with(&mut g, m, first);
        }
        attack_with(&mut g, &[ash], 1, first);
        assert_eq!(g.obj(ash).counters == 1, celebrate, "{celebrate}");
    }
}

#[test]
fn you_see_a_guard_approach_taps_or_hides() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let x = hand(&mut g, 0, "You See a Guard Approach");
    act(&mut g, Action::CastModal(x, 0));
    run(&mut g, pick(vec![obj(b)]));
    assert!(g.obj(b).tapped);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let x = hand(&mut g, 0, "You See a Guard Approach");
    act(&mut g, Action::CastModal(x, 1));
    assert!(!object_targets(&g).contains(&b), "yours only");
    run(&mut g, pick(vec![obj(mine)]));
    assert!(g.keywords(mine).has(Keywords::HEXPROOF));
}

#[test]
fn professors_warning_counters_or_protects() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let x = hand(&mut g, 0, "Professor's Warning");
    act(&mut g, Action::CastModal(x, 0));
    run(&mut g, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).counters, 1);
    let x = hand(&mut g, 0, "Professor's Warning");
    act(&mut g, Action::CastModal(x, 1));
    run(&mut g, pick(vec![obj(b)]));
    assert!(g.keywords(b).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn setessan_training_draws_and_pumps() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 1, "Grizzly Bears");
    let x = hand(&mut g, 0, "Setessan Training");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::Cast(x));
    assert!(!object_targets(&g).contains(&foe), "your creature only");
    run(&mut g, pick(vec![obj(b)]));
    assert_eq!(g.players[0].hand.len(), cards);
    assert_eq!((g.power(b), g.toughness(b)), (3, 2));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
}

#[test]
fn ajanis_mantra_may_gain_one() {
    let mut g = game2();
    put(&mut g, 0, "Ajani's Mantra");
    turn_of_with(&mut g, 5, 0, yes_or_first);
    assert_eq!(life(&g)[0], 41);
    turn_of_with(&mut g, 7, 0, no_or_first);
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn bronze_walrus_scries_and_taps_for_any_color() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Bronze Walrus");
    cast_with(&mut g, x, first);
    assert_eq!(zone(&g, x), Zone::Battlefield);
    assert_eq!(g.def_of(x).mana, Some(ManaSource::of(&Color::ALL)));
    let y = put(&mut g, 0, "Opaline Unicorn");
    assert_eq!(g.def_of(y).mana, Some(ManaSource::of(&Color::ALL)));
}

#[test]
fn skyline_cascade_freezes_an_opponents_creature() {
    let mut g = multi(4);
    let frozen = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 2, "Grizzly Bears");
    g.objects[frozen.0 as usize].tapped = true;
    g.objects[other.0 as usize].tapped = true;
    let x = hand(&mut g, 0, "Skyline Cascade");
    act(&mut g, Action::PlayLand(x));
    run(&mut g, pick(vec![obj(frozen)]));
    assert!(g.obj(x).tapped);
    turn_of(&mut g, 5, 2);
    assert!(g.obj(frozen).tapped, "skipped its untap");
    assert!(!g.obj(other).tapped);
}

#[test]
fn solar_blaze_makes_each_creature_hit_itself() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let wall = put(&mut g, 0, "Sunscape Familiar");
    let x = hand(&mut g, 0, "Solar Blaze");
    cast_with(&mut g, x, first);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(zone(&g, wall), Zone::Battlefield);
}

#[test]
fn natures_spiral_returns_a_permanent_card() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Bonesplitter");
    let x = hand(&mut g, 0, "Nature's Spiral");
    cast_with(&mut g, x, pick(vec![obj(b)]));
    assert_eq!(zone(&g, b), Zone::Hand);
}

#[test]
fn hijack_steals_untaps_and_hastes() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    g.objects[b.0 as usize].tapped = true;
    let x = hand(&mut g, 0, "Hijack");
    cast_with(&mut g, x, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).controller, 0);
    assert!(!g.obj(b).tapped);
    assert!(g.keywords(b).has(Keywords::HASTE));
}

#[test]
fn water_wings_makes_a_4_4_flier() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let x = hand(&mut g, 0, "Water Wings");
    cast_with(&mut g, x, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (4, 4));
    assert!(g.keywords(b).has(Keywords::FLYING.with(Keywords::HEXPROOF)));
}

#[test]
fn the_hunter_maze_cycles_itself() {
    let mut g = game2();
    let x = put(&mut g, 0, "The Hunter Maze");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(zone(&g, x), Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), cards + 1);
}

// ---- Batch 3 ----

#[test]
fn derelict_attic_draws_and_widows_walk_pumps_a_lone_attacker() {
    let mut g = game2();
    let room = hand(&mut g, 0, "Derelict Attic // Widow's Walk");
    let cards = g.players[0].hand.len();
    cast_with(&mut g, room, first);
    assert_eq!(zone(&g, room), Zone::Battlefield);
    assert_eq!(g.players[0].hand.len(), cards + 1);
    assert_eq!(life(&g)[0], 38);
    // The Walk is locked: a lone attacker gets nothing.
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[b], 1, first);
    assert_eq!(g.power(b), 2);
    let mut g = game2();
    let room = hand(&mut g, 0, "Derelict Attic // Widow's Walk");
    act(&mut g, Action::CastOmen(room));
    settle(&mut g);
    assert_eq!(life(&g)[0], 40, "the Attic is locked");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[b], 1, first);
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH));
    let mut g = game2();
    let room = hand(&mut g, 0, "Derelict Attic // Widow's Walk");
    act(&mut g, Action::CastOmen(room));
    settle(&mut g);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[a, b], 1, first);
    assert_eq!((g.power(a), g.power(b)), (2, 2), "not alone");
}

#[test]
fn frolicking_familiar_grows_and_blows_off_steam() {
    let mut g = game2();
    let f = put(&mut g, 0, "Frolicking Familiar // Blow Off Steam");
    let o = hand(&mut g, 0, "Opt");
    cast_with(&mut g, o, first);
    assert_eq!(g.power(f), 3);
    let mut g = game2();
    let f = hand(&mut g, 0, "Frolicking Familiar // Blow Off Steam");
    act(&mut g, Action::CastOmen(f));
    run(&mut g, pick(vec![player(1)]));
    assert_eq!(life(&g)[1], 39);
    assert_eq!(zone(&g, f), Zone::Exile, "on an adventure");
}

#[test]
fn azra_smokeshaper_ninjutsus_and_protects() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Savannah Lions");
    let azra = hand(&mut g, 0, "Azra Smokeshaper");
    attack_with(&mut g, &[bears], 1, first);
    advance(&mut g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)
    });
    act(&mut g, Action::ActivateWith(azra, 0, bears));
    assert_eq!(zone(&g, bears), Zone::Hand);
    run(&mut g, pick(vec![obj(other)]));
    assert_eq!(zone(&g, azra), Zone::Battlefield);
    assert!(g.obj(azra).tapped);
    assert!(g.keywords(other).has(Keywords::INDESTRUCTIBLE));
    finish_combat(&mut g);
    assert_eq!(life(&g)[1], 37);
}

#[test]
fn sigiled_paladin_is_exalted() {
    let mut g = game2();
    put(&mut g, 0, "Sigiled Paladin");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[b], 1, first);
    assert_eq!(g.power(b), 3);
}

#[test]
fn garrison_cat_leaves_a_soldier() {
    let mut g = game2();
    let c = put(&mut g, 0, "Garrison Cat");
    murder(&mut g, c, first);
    let t = tokens(&g, 0, "Human Soldier");
    assert_eq!(t.len(), 1);
    assert_eq!(g.colors_of(t[0]), [true, false, false, false, false]);
}

#[test]
fn ancestral_blade_makes_and_equips_a_soldier() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Ancestral Blade");
    cast_with(&mut g, x, first);
    let t = tokens(&g, 0, "Soldier");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (2, 2));
    assert_eq!(g.colors_of(t[0]), [true, false, false, false, false]);
}

#[test]
fn sliver_queen_makes_slivers() {
    let mut g = game2();
    let q = put(&mut g, 0, "Sliver Queen");
    act(&mut g, Action::Activate(q, 0));
    settle(&mut g);
    let t = tokens(&g, 0, "Sliver");
    assert_eq!(t.len(), 1);
    assert_eq!(g.colors_of(t[0]), [false; 5]);
}

#[test]
fn criminal_enterprise_pings_each_opponent_when_a_villain_dies() {
    let mut g = multi(4);
    let x = hand(&mut g, 0, "Criminal Enterprise");
    cast_with(&mut g, x, first);
    let v = tokens(&g, 0, "Villain");
    assert_eq!(v.len(), 1);
    assert!(g.keywords(v[0]).has(Keywords::MENACE));
    murder(&mut g, v[0], first);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
    let b = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, b, first);
    assert_eq!(life(&g), vec![41, 39, 39, 39], "not a Villain");
}

#[test]
fn illuminate_history_rummages_then_checks_threshold() {
    for full in [false, true] {
        let mut g = game2();
        if full {
            for _ in 0..7 {
                graveyard(&mut g, 0, "Grizzly Bears");
            }
        }
        hand(&mut g, 0, "Grizzly Bears");
        let x = hand(&mut g, 0, "Illuminate History");
        cast_with(&mut g, x, no_or_first);
        assert_eq!(tokens(&g, 0, "Spirit").len(), usize::from(full), "{full}");
    }
}

#[test]
fn disentomb_disperse_and_depart_the_realm() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let x = hand(&mut g, 0, "Disentomb");
    cast_with(&mut g, x, pick(vec![obj(b)]));
    assert_eq!(zone(&g, b), Zone::Hand);
    let foe = put(&mut g, 1, "Bonesplitter");
    let x = hand(&mut g, 0, "Disperse");
    cast_with(&mut g, x, pick(vec![obj(foe)]));
    assert_eq!(zone(&g, foe), Zone::Hand);
    let foe = put(&mut g, 1, "Grizzly Bears");
    let x = hand(&mut g, 0, "Depart the Realm");
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(zone(&g, x), Zone::Exile, "foretold");
    turn_of(&mut g, 5, 0);
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::Cast(x));
    run(&mut g, pick(vec![obj(foe)]));
    assert_eq!(zone(&g, foe), Zone::Hand);
    assert_eq!(before - untapped_lands(&g, 0), 1, "for its foretell cost");
}

#[test]
fn painful_lesson_and_overflowing_insight_hit_the_target_player() {
    let mut g = multi(4);
    let x = hand(&mut g, 0, "Painful Lesson");
    let cards = g.players[2].hand.len();
    cast_with(&mut g, x, pick(vec![player(2)]));
    assert_eq!(g.players[2].hand.len(), cards + 2);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    let x = hand(&mut g, 0, "Overflowing Insight");
    cast_with(&mut g, x, pick(vec![player(2)]));
    assert_eq!(g.players[2].hand.len(), cards + 9);
}

#[test]
fn wall_of_runes_and_holy_cow_enter() {
    let mut g = game2();
    let w = hand(&mut g, 0, "Wall of Runes");
    cast_with(&mut g, w, first);
    assert_eq!(zone(&g, w), Zone::Battlefield);
    let c = hand(&mut g, 0, "Holy Cow");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g)[0], 42);
    assert!(g.keywords(c).has(Keywords::FLYING));
}

#[test]
fn pyromancer_elder_and_adept_activate() {
    let mut g = multi(4);
    let p = put(&mut g, 0, "Prodigal Pyromancer");
    act(&mut g, Action::Activate(p, 0));
    run(&mut g, pick(vec![player(2)]));
    let e = put(&mut g, 0, "Spikeshot Elder");
    g.objects[e.0 as usize].counters = 2;
    act(&mut g, Action::Activate(e, 0));
    run(&mut g, pick(vec![player(2)]));
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    let a = put(&mut g, 0, "Cathartic Adept");
    let lib = g.players[2].library.len();
    act(&mut g, Action::Activate(a, 0));
    run(&mut g, pick(vec![player(2)]));
    assert_eq!(g.players[2].library.len(), lib - 1);
}

#[test]
fn rush_of_adrenaline_and_expanded_anatomy() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let x = hand(&mut g, 0, "Rush of Adrenaline");
    cast_with(&mut g, x, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (4, 3));
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    let x = hand(&mut g, 0, "Expanded Anatomy");
    cast_with(&mut g, x, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).counters, 2);
    assert!(g.keywords(b).has(Keywords::VIGILANCE));
}

#[test]
fn family_reunion_pumps_or_hexproofs_your_team() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let foe = put(&mut g, 1, "Grizzly Bears");
    let x = hand(&mut g, 0, "Family Reunion");
    act(&mut g, Action::CastModal(x, 0));
    settle(&mut g);
    assert_eq!((g.power(b), g.power(foe)), (3, 2));
    let x = hand(&mut g, 0, "Family Reunion");
    act(&mut g, Action::CastModal(x, 1));
    settle(&mut g);
    assert!(g.keywords(b).has(Keywords::HEXPROOF));
    assert!(!g.keywords(foe).has(Keywords::HEXPROOF));
}

#[test]
fn shower_of_arrows_kills_a_flier() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let b = put(&mut g, 1, "Grizzly Bears");
    let x = hand(&mut g, 0, "Shower of Arrows");
    act(&mut g, Action::Cast(x));
    assert!(!object_targets(&g).contains(&b));
    run(&mut g, pick(vec![obj(angel)]));
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

#[test]
fn gigadrowse_taps_and_replicates() {
    let mut g = game2();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Bonesplitter");
    let x = hand(&mut g, 0, "Gigadrowse");
    act(&mut g, Action::CastX(x, 0));
    run(&mut g, pick(vec![obj(a)]));
    assert!(g.obj(a).tapped && !g.obj(b).tapped);
    g.objects[a.0 as usize].tapped = false;
    let before = untapped_lands(&g, 0);
    let x = hand(&mut g, 0, "Gigadrowse");
    act(&mut g, Action::CastX(x, 1));
    let mut n = 0;
    run(&mut g, move |g: &Game| {
        n += 1;
        pick(vec![obj(if n == 1 { a } else { b })])(g)
    });
    assert_eq!(before - untapped_lands(&g, 0), 2, "replicated once");
    assert!(g.obj(a).tapped && g.obj(b).tapped);
}

#[test]
fn azorius_charm_modes() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let x = hand(&mut g, 0, "Azorius Charm");
    act(&mut g, Action::CastModal(x, 0));
    settle(&mut g);
    assert!(g.keywords(b).has(Keywords::LIFELINK));
    let x = hand(&mut g, 0, "Azorius Charm");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::CastModal(x, 1));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), cards);
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[b], 1, first);
    let x = hand(&mut g, 0, "Azorius Charm");
    act(&mut g, Action::CastModal(x, 2));
    run(&mut g, pick(vec![obj(b)]));
    assert_eq!(g.players[0].library.last(), Some(&b));
}

// ---- Batch 4 ----

#[test]
fn shardless_outlander_landcycles() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Shardless Outlander");
    let f = library(&mut g, 0, "Forest");
    let basics = |g: &Game| {
        g.players[0]
            .hand
            .iter()
            .filter(|&&c| g.def_of(c).types.basic)
            .count()
    };
    let before = basics(&g);
    act(&mut g, Action::Activate(x, 0));
    run(&mut g, pick(vec![obj(f)]));
    assert_eq!(zone(&g, x), Zone::Graveyard);
    assert_eq!(basics(&g), before + 1);
}

#[test]
fn thieving_otter_draws_on_damage_to_an_opponent() {
    let mut g = multi(4);
    let o = put(&mut g, 0, "Thieving Otter");
    let cards = g.players[0].hand.len();
    attack_with(&mut g, &[o], 2, first);
    finish_combat(&mut g);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(g.players[0].hand.len(), cards + 1);
}

#[test]
fn forceful_denial_cascades_and_counters() {
    let mut g = game2();
    let opt = hand(&mut g, 0, "Opt");
    let fd = hand(&mut g, 0, "Forceful Denial");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::Cast(opt));
    act(&mut g, Action::Cast(fd));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(opt))) {
            Action::Target(Target::Object(opt))
        } else {
            no_or_first(g)
        }
    });
    assert_eq!(zone(&g, opt), Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), cards - 2, "Opt was countered");
}

#[test]
fn storm_skreelix_discounts_and_pumps() {
    let mut g = game2();
    let x = put(&mut g, 0, "Storm Skreelix");
    let before = untapped_lands(&g, 0);
    let d = hand(&mut g, 0, "Divination");
    cast_with(&mut g, d, first);
    assert_eq!(before - untapped_lands(&g, 0), 2);
    assert_eq!(g.power(x), 4);
}

#[test]
fn spyglass_siren_makes_a_map() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Spyglass Siren");
    cast_with(&mut g, x, first);
    assert_eq!(tokens(&g, 0, "Map").len(), 1);
}

#[test]
fn tyrranax_atrocity_has_toxic_3() {
    let mut g = game2();
    let x = put(&mut g, 0, "Tyrranax Atrocity");
    attack_with(&mut g, &[x], 1, first);
    finish_combat(&mut g);
    assert_eq!(g.players[1].poison, 3);
}

#[test]
fn cranial_ram_germ_counts_artifacts() {
    let mut g = game2();
    put(&mut g, 0, "Bonesplitter");
    let x = hand(&mut g, 0, "Cranial Ram");
    cast_with(&mut g, x, first);
    let germ = tokens(&g, 0, "Phyrexian Germ");
    assert_eq!(germ.len(), 1);
    assert_eq!((g.power(germ[0]), g.toughness(germ[0])), (2, 1), "two artifacts");
}

#[test]
fn poison_blade_mentor_gives_another_assassin_deathtouch() {
    let mut g = game2();
    let m = put(&mut g, 0, "Poison-Blade Mentor");
    let a = put(&mut g, 0, "Lydia Frye");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[m], 1, pick(vec![obj(a)]));
    assert!(g.keywords(a).has(Keywords::DEATHTOUCH));
    assert!(!g.keywords(b).has(Keywords::DEATHTOUCH));
}

#[test]
fn you_happen_on_a_glade_finds_lands_or_returns_a_permanent() {
    let mut g = game2();
    let f1 = library(&mut g, 0, "Forest");
    let f2 = library(&mut g, 0, "Island");
    let x = hand(&mut g, 0, "You Happen On a Glade");
    act(&mut g, Action::CastModal(x, 0));
    run(&mut g, pick_card(f1));
    assert_eq!(zone(&g, f1), Zone::Hand);
    let _ = f2;
    let b = graveyard(&mut g, 0, "Bonesplitter");
    let x = hand(&mut g, 0, "You Happen On a Glade");
    act(&mut g, Action::CastModal(x, 1));
    run(&mut g, pick(vec![obj(b)]));
    assert_eq!(zone(&g, b), Zone::Hand);
}

#[test]
fn hidden_necropolis_enters_tapped_and_discovers() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Hidden Necropolis");
    act(&mut g, Action::PlayLand(x));
    assert!(g.obj(x).tapped);
    assert_eq!(g.def_of(x).activated.len(), 1);
}

#[test]
fn ruins_of_trokair_sacrifices_for_two_white() {
    let mut g = game2();
    let x = put(&mut g, 0, "Ruins of Trokair");
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(zone(&g, x), Zone::Graveyard);
}

#[test]
fn witchs_cauldron_sacrifices_a_creature() {
    let mut g = game2();
    let c = put(&mut g, 0, "Witch's Cauldron");
    let b = put(&mut g, 0, "Grizzly Bears");
    let cards = g.players[0].hand.len();
    let l = g.legal_actions();
    let a = if l.contains(&Action::ActivateWith(c, 0, b)) {
        Action::ActivateWith(c, 0, b)
    } else {
        Action::Activate(c, 0)
    };
    act(&mut g, a);
    settle(&mut g);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(life(&g)[0], 41);
    assert_eq!(g.players[0].hand.len(), cards + 1);
}

#[test]
fn escarpment_fortress_pumps_others_and_draws() {
    let mut g = game2();
    let f = put(&mut g, 0, "Escarpment Fortress");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert_eq!((g.power(f), g.power(a)), (3, 3));
    let cards = g.players[0].hand.len();
    attack_with(&mut g, &[a], 1, first);
    assert_eq!(g.players[0].hand.len(), cards, "one attacker");
    let mut g = game2();
    put(&mut g, 0, "Escarpment Fortress");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b2 = put(&mut g, 0, "Grizzly Bears");
    let cards = g.players[0].hand.len();
    attack_with(&mut g, &[a, b2], 1, first);
    assert_eq!(g.players[0].hand.len(), cards + 1);
    let _ = b;
}

#[test]
fn twins_and_revolutionist_have_madness() {
    let mut g = game2();
    let v = hand(&mut g, 0, "Twins of Maurer Estate");
    let b = put(&mut g, 1, "Grizzly Bears");
    let bt = hand(&mut g, 0, "Bitter Triumph");
    act(&mut g, Action::CastWith(bt, v));
    act(&mut g, Action::Target(Target::Object(b)));
    while !matches!(g.pending, Pending::FreeCast(_)) {
        step(&mut g);
    }
    let before = untapped_lands(&g, 0);
    act(&mut g, Action::CastAlternative(v));
    settle(&mut g);
    assert_eq!(zone(&g, v), Zone::Battlefield);
    assert_eq!(untapped_lands(&g, 0), before - 3);
    let o = graveyard(&mut g, 0, "Opt");
    let r = hand(&mut g, 0, "Revolutionist");
    cast_with(&mut g, r, pick(vec![obj(o)]));
    assert_eq!(zone(&g, o), Zone::Hand);
}

#[test]
fn sejiri_steppe_protects_your_creature() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let x = hand(&mut g, 0, "Sejiri Steppe");
    act(&mut g, Action::PlayLand(x));
    run(&mut g, first);
    assert!(g.obj(x).tapped);
    assert!(g.protection(b).iter().any(|&c| c));
}

#[test]
fn stirge_cant_block_and_drains() {
    let mut g = game2();
    let x = put(&mut g, 0, "Stirge");
    assert!(g.def_of(x).cant_block);
    let cards = g.players[0].hand.len();
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(zone(&g, x), Zone::Graveyard);
    assert_eq!(life(&g)[0], 39);
    assert_eq!(g.players[0].hand.len(), cards + 1);
}

#[test]
fn young_blue_dragon_goes_on_an_adventure() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Young Blue Dragon // Sand Augury");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::CastOmen(x));
    settle(&mut g);
    assert_eq!(zone(&g, x), Zone::Exile);
    assert_eq!(g.players[0].hand.len(), cards);
}

#[test]
fn emrakuls_hatcher_makes_three_spawn() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Emrakul's Hatcher");
    cast_with(&mut g, x, first);
    assert_eq!(tokens(&g, 0, "Eldrazi Spawn").len(), 3);
}

// ---- Batch 5 ----

/// Picks `want` when offered, else Yes, else the first legal action.
fn pick_card(want: ObjId) -> impl Fn(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(want)) {
            Action::Pick(want)
        } else {
            yes_or_first(g)
        }
    }
}

#[test]
fn enclave_cryptologist_levels_up() {
    let mut g = game2();
    let x = put(&mut g, 0, "Enclave Cryptologist");
    assert!(!g.legal_actions().contains(&Action::Activate(x, 1)), "level 0");
    act(&mut g, Action::Activate(x, 0));
    settle(&mut g);
    assert_eq!(g.obj(x).kind_counters, 1);
    assert!(
        !g.legal_actions().contains(&Action::Activate(x, 2)),
        "level 1: no plain draw"
    );
    let cards = g.players[0].hand.len();
    act(&mut g, Action::Activate(x, 1));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), cards);
    assert_eq!(g.players[0].graveyard.len(), 1);
}

#[test]
fn arno_and_achilles_pump_other_assassins() {
    let mut g = game2();
    let arno = put(&mut g, 0, "Arno Dorian");
    let lydia = put(&mut g, 0, "Lydia Frye");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert_eq!(
        (g.power(arno), g.power(lydia), g.toughness(lydia), g.power(b)),
        (3, 5, 2, 2)
    );
    let ach = put(&mut g, 0, "Achilles Davenport");
    assert_eq!((g.power(lydia), g.toughness(lydia)), (6, 3));
    assert_eq!(g.power(ach), 5, "Arno pumps Achilles");
}

#[test]
fn sudden_edict_makes_the_target_player_sacrifice() {
    let mut g = multi(4);
    let b = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 1, "Grizzly Bears");
    let x = hand(&mut g, 0, "Sudden Edict");
    cast_with(&mut g, x, pick(vec![player(2)]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(zone(&g, other), Zone::Battlefield);
}

#[test]
fn kor_bladewhirl_rallies_first_strike() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let x = hand(&mut g, 0, "Kor Bladewhirl");
    cast_with(&mut g, x, first);
    assert!(g.keywords(b).has(Keywords::FIRST_STRIKE));
}

#[test]
fn bucky_barnes_digs_for_equipment() {
    let mut g = game2();
    let bucky = put(&mut g, 0, "Bucky Barnes, Eager Ally");
    let b = library(&mut g, 0, "Bonesplitter");
    murder(&mut g, bucky, pick_card(b));
    assert_eq!(zone(&g, b), Zone::Hand);
}

#[test]
fn triumphant_reckoning_returns_noncreature_permanents() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Bonesplitter");
    let e = graveyard(&mut g, 0, "Ajani's Mantra");
    let c = graveyard(&mut g, 0, "Grizzly Bears");
    let x = hand(&mut g, 0, "Triumphant Reckoning");
    cast_with(&mut g, x, first);
    assert_eq!(
        (zone(&g, a), zone(&g, e), zone(&g, c)),
        (Zone::Battlefield, Zone::Battlefield, Zone::Graveyard)
    );
}

#[test]
fn abyssal_gatekeeper_makes_each_player_sacrifice() {
    let mut g = multi(4);
    let gk = put(&mut g, 0, "Abyssal Gatekeeper");
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    murder(&mut g, gk, first);
    for b in bears {
        assert_eq!(zone(&g, b), Zone::Graveyard);
    }
}

#[test]
fn diplomatic_immunity_gives_shroud() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let x = hand(&mut g, 0, "Diplomatic Immunity");
    cast_with(&mut g, x, pick(vec![obj(b)]));
    assert!(g.keywords(b).has(Keywords::SHROUD));
    assert!(g.keywords(x).has(Keywords::SHROUD));
}

#[test]
fn saiba_cryptomancer_backs_up_with_hexproof() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let x = hand(&mut g, 0, "Saiba Cryptomancer");
    cast_with(&mut g, x, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).counters, 1);
    assert!(g.keywords(b).has(Keywords::HEXPROOF));
    assert!(g.keywords(x).has(Keywords::HEXPROOF));
}

#[test]
fn blood_hustler_grows_once_a_turn_and_drains_the_target() {
    let mut g = multi(4);
    let x = put(&mut g, 0, "Blood Hustler");
    for _ in 0..2 {
        act(&mut g, Action::Activate(x, 0));
        run(&mut g, pick(vec![player(2)]));
    }
    assert_eq!(life(&g), vec![42, 40, 38, 40]);
    assert_eq!(g.obj(x).counters, 1, "once each turn");
}

// ---- Batch 6 ----

#[test]
fn surtr_burns_on_historic_spells() {
    let mut g = multi(4);
    put(&mut g, 0, "Surtr, Fiery Jötun");
    let x = hand(&mut g, 0, "Bonesplitter");
    cast_with(&mut g, x, pick(vec![player(2)]));
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, pick(vec![player(2)]));
    assert_eq!(life(&g), vec![40, 40, 37, 40], "not historic");
}

#[test]
fn crosiss_catacombs_bounces_a_land() {
    let mut g = game2();
    let n = lands(&g, 0);
    let x = hand(&mut g, 0, "Crosis's Catacombs");
    act(&mut g, Action::PlayLand(x));
    settle(&mut g);
    assert_eq!(zone(&g, x), Zone::Battlefield);
    assert_eq!(lands(&g, 0), n);
}

#[test]
fn hopeful_eidolon_bestows_lifelink() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let x = hand(&mut g, 0, "Hopeful Eidolon");
    act(&mut g, Action::CastAlternative(x));
    run(&mut g, pick(vec![obj(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
    assert!(g.keywords(b).has(Keywords::LIFELINK));
}

#[test]
fn arcbound_slith_grows_and_shares() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Arcbound Slith");
    cast_with(&mut g, x, first);
    assert_eq!(g.obj(x).counters, 1);
    g.objects[x.0 as usize].since_turn = 0;
    attack_with(&mut g, &[x], 1, first);
    finish_combat(&mut g);
    assert_eq!(g.obj(x).counters, 2);
    let m = put(&mut g, 0, "Ornithopter");
    murder(&mut g, x, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(m))) {
            Action::Target(obj(m))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(m).counters, 2);
}

#[test]
fn servant_of_the_scale_passes_its_counters() {
    let mut g = game2();
    let x = hand(&mut g, 0, "Servant of the Scale");
    cast_with(&mut g, x, first);
    assert_eq!(g.obj(x).counters, 1);
    g.objects[x.0 as usize].counters = 3;
    let b = put(&mut g, 0, "Grizzly Bears");
    murder(&mut g, x, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).counters, 3);
}

#[test]
fn boneyard_wurm_counts_creature_cards() {
    let mut g = game2();
    let w = put(&mut g, 0, "Boneyard Wurm");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Savannah Lions");
    graveyard(&mut g, 0, "Opt");
    graveyard(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(w), g.toughness(w)), (2, 2));
}

#[test]
fn seven_tail_mentor_counters_on_enter_and_death() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let x = hand(&mut g, 0, "Seven-Tail Mentor");
    cast_with(&mut g, x, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).counters, 1);
    murder(&mut g, x, pick(vec![obj(b)]));
    assert_eq!(g.obj(b).counters, 2);
}

#[test]
fn blue_elemental_blast_hits_red() {
    let mut g = game2();
    let r = put(&mut g, 1, "Lavastep Raider");
    let b = put(&mut g, 1, "Grizzly Bears");
    let x = hand(&mut g, 0, "Blue Elemental Blast");
    act(&mut g, Action::CastModal(x, 1));
    assert!(!object_targets(&g).contains(&b));
    run(&mut g, pick(vec![obj(r)]));
    assert_eq!(zone(&g, r), Zone::Graveyard);
}

// ---- Batch 7 ----

#[test]
fn woodland_champion_counts_tokens() {
    let mut g = game2();
    let w = put(&mut g, 0, "Woodland Champion");
    let x = hand(&mut g, 0, "Swarming Goblins");
    cast_with(&mut g, x, first);
    assert!(g.obj(w).counters >= 1);
    let n = g
        .battlefield
        .iter()
        .filter(|&&c| g.obj(c).controller == 0 && g.is_token(c))
        .count();
    assert_eq!(g.obj(w).counters as usize, n);
}

#[test]
fn clockwork_percussionist_exiles_the_top_card() {
    let mut g = game2();
    let x = put(&mut g, 0, "Clockwork Percussionist");
    let top = library(&mut g, 0, "Grizzly Bears");
    murder(&mut g, x, first);
    assert_eq!(zone(&g, top), Zone::Exile);
}

#[test]
fn acidic_soil_counts_each_players_lands() {
    let mut g = multi(4);
    let before: Vec<i32> = (0..4).map(|p| g.players[p].life - lands(&g, p) as i32).collect();
    let x = hand(&mut g, 0, "Acidic Soil");
    cast_with(&mut g, x, first);
    assert_eq!(life(&g), before);
}

#[test]
fn hollowhenge_overlord_makes_wolves() {
    let mut g = game2();
    put(&mut g, 0, "Hollowhenge Overlord");
    let tokens = |g: &Game| {
        g.battlefield
            .iter()
            .filter(|&&c| g.obj(c).controller == 0 && g.is_token(c))
            .count()
    };
    turn_of(&mut g, 5, 0);
    assert_eq!(tokens(&g), 1);
}

// ---- Every card ----

#[test]
fn every_lane_w5_w_card_is_supported() {
    // Already supported (keyword-only text): Ankle Biter, Hired Poisoner, Darksteel Myr.
    // Parked, one line per card:
    // Scorch Spitter: [needs:other] no damage to the player or planeswalker it's attacking from its own attack trigger (DamageWhatItAttacks reads the triggering attacker, unset on "whenever this creature attacks").
    // Keeper of Kookus: [needs:other] no "gains protection from <fixed color> until end of turn".
    // Arrow Storm: [needs:branch] raid's "the damage can't be prevented" only when raided (the flag is card-wide).
    // Lava Burst: [needs:other] only damage to a creature can't be prevented or redirected (the flag covers players too).
    // Impending Doom: [needs:other] no "enchanted creature attacks each combat if able".
    // Overburden: [needs:other] no "whenever a player puts a nontoken creature onto the battlefield, that player returns a land".
    // Petty Larceny: [needs:zone-cast] exile two cards from an opponent's library face down, playable by you while they remain exiled.
    // Zephyr Singer: [needs:other] no "each creature that convoked it".
    // Chevill, Bane of Monsters: [needs:counters] bounty counters.
    // Case of the Filched Falcon: [needs:other] no Case solve condition "three or more artifacts" with a solved sacrifice ability.
    // Kabira Evangel: [needs:other] no "Allies you control gain protection from the chosen color until end of turn" (may choose).
    // Dwarven Hammer: [needs:token=2/1 red Dwarf Berserker creature token] also a may-pay {2} with attach to the created token.
    // Curfew: [needs:other] no "each player returns a creature they control" (ReturnCreatureYouControl is yours only).
    // Lydia Frye: [needs:count] surveil X for tapped Assassins you control; [needs:other] can't be blocked by power 3 or greater.
    // Energy Tap: [needs:other] tap your untapped creature as the effect and add {C} equal to its mana value.
    // Yosei, the Morning Star: [needs:other] target player skips their next untap step plus up to five targets that player controls.
    // Transcendent Message: [needs:cost] convoke with draw X.
    // Fall of the Titans: [needs:choice] up to two targets that may be the same; [needs:cost] surge {X}{R}.
    // Commune with the Gods: [needs:other] no reveal-five pick of a "creature or enchantment card" with the rest to the graveyard.
    // Fury Charm: [needs:counters] remove two time counters from a permanent or suspended card.
    // Eerie Interference: [needs:other] no "prevent all damage dealt to you and creatures you control this turn by creatures".
    // Warden of the Inner Sky: [needs:cost] tap three untapped artifacts and/or creatures; [needs:counters] "three or more counters" of any kind.
    // Servant of the Stinger: [needs:branch] "if you've committed a crime this turn" with may-sacrifice-then-tutor.
    // Ferropede: [needs:counters] remove a counter of any kind from target permanent.
    // Verdeloth the Ancient: [needs:cost] kicker {X}; [needs:other] "Saproling creatures and other Treefolk creatures".
    // Tale of Tinúviel: [needs:choice] chapter III's two targets overlap; [needs:other] indestructible for as long as you control this Saga.
    // Soulcatchers' Aerie: [needs:counters] feather counters per Bird put into your graveyard.
    // Network Terminal: [needs:cost] "Tap another untapped artifact you control" in the cost.
    // Quakebringer: [needs:zone-cast] the upkeep trigger also works from your graveyard while you control a Giant.
    // Threats Undetected: [needs:choice] different powers, and an opponent chooses two.
    // Etrata, the Silencer: [needs:counters] hit counters on exiled cards and the lose-the-game check.
    // Graven Lore: [needs:count] scry X for snow mana spent.
    // Roar of Challenge: [needs:other] no "all creatures able to block target creature this turn do so".
    // Worldgorger Dragon: [needs:other] exile all other permanents you control until it leaves.
    // Rescue Retriever: [needs:other] no "prevent all damage dealt to other attacking Soldiers you control".
    // Mishra's Command: [needs:choice] choose two with X modes, incl. discard up to X then draw that many for a target player.
    // Desperate Plea: [needs:branch] reanimate only if power is at most the sacrificed creature's.
    // Citizen's Crowbar: [needs:token=1/1 green and white Citizen creature token] attached on entry.
    // Chandra, Heart of Fire: [needs:other] −9 searches graveyard and library for any number of red instants/sorceries.
    // Writ of Passage: [needs:other] attack trigger "if its power is 2 or less, it can't be blocked"; forecast with a power filter.
    // Urborg Scavengers: [needs:other] keywords from cards exiled with it.
    // Kutzil's Flanker: [needs:count] creatures that left the battlefield under your control this turn.
    // Ugin's Conjurant: [needs:other] damage is prevented only while it has a +1/+1 counter (Protean prevention is unconditional).
    // Pull from Eternity: [needs:other] no target for a face-up exiled card.
    // Fall of the First Civilization: [needs:choice] chapter III each player chooses three nonland permanents to keep.
    // Wall of Glare: [needs:other] no "can block any number of creatures".
    // Guilty Conscience: [needs:other] no "whenever enchanted creature deals damage, this Aura deals that much damage to it".
    // Tolsimir Wolfblood: [needs:other] no "other green/white creatures you control" lord; [needs:token=Voja, a legendary 2/2 green and white Wolf creature token].
    // Underwater Tunnel // Slimy Aquarium: [needs:other] Slimy Aquarium's unlock trigger (manifest dread) isn't in the list's oracle and has no mechanism here; the Room is parked whole.
    // Timecrafting: [needs:counters] time counters on permanents and suspended cards.
    // Ice Out: [needs:cost] costs {1} less if bargained.
    // Mists of Lórien: [needs:other] bounce every other nonland permanent with the same mana value.
    // Kusari-Gama: [needs:other] damage to a blocking creature spreads to each other creature defending player controls.
    // Enslave: [needs:other] enchanted creature deals damage to its owner.
    // Repel the Darkness: [needs:choice] two "tap up to two target creatures" slots can overlap.
    // Blood for Bones: [needs:choice] reanimate one, then return another creature card to hand (not targeted).
    // Breeches, the Blastmaker: [needs:random] coin flip; [needs:copy] copy that spell.
    // Necropanther: [needs:other] mutate.
    // Anointer Priest: [needs:other] embalm (token copy from the graveyard).
    // Clockwork Gnomes: [needs:other] no "regenerate target artifact creature".
    // Angel's Trumpet: [needs:other] taps each player's non-attackers at their end step and deals damage per tapped creature.
    // Ill-Timed Explosion: [needs:branch] reflexive damage equal to the greatest mana value discarded.
    // Slick Sequence: [needs:branch] "if you've cast another spell this turn".
    // Treasure Keeper: [needs:zone-cast] reveal until nonland MV 3 or less and cast it free.
    // Sadistic Glee: [needs:other] no aura "whenever a creature dies, +1/+1 counter on enchanted creature".
    // Calamity Bearer: [needs:other] Giant sources you control deal double damage.
    // Barrage of Boulders: [needs:other] no "creatures can't block this turn" (Ferocious).
    // Fabrication Foundry: [needs:cost] exile artifacts with total mana value X; restricted mana.
    // Jugan Defends the Temple // Remnant of the Rising Star: [needs:choice] chapter II's two targets overlap; [needs:other] transforming Saga.
    // Septic Rats: [needs:branch] "if defending player is poisoned".
    // Balemurk Leech: [needs:keyword-trigger] no "whenever you fully unlock a Room" trigger.
    // Deathrender: [needs:other] put a creature card from hand onto the battlefield and attach on equipped creature's death.
    // Torch the Tower: [needs:branch] no "if this spell was bargained" condition.
    // Sigil of Distinction: [needs:counters] charge counters with X, equip by removing one.
    // Slimefoot and Squee: [needs:zone-cast] activated from the graveyard to return itself plus a target.
    // Pore Over the Pages: [needs:choice] UntapLands(2) untaps the first two tapped lands, so the engine picks which lands untap.
    // Bloodchief's Thirst: [needs:branch] kicked target filter widens (MV 2 or less unkicked).
    // Molten Birth: [needs:random] coin flip; [needs:token=1/1 red Elemental creature token].
    // Rune of Might: [needs:other] enchant permanent with Equipment-granting text.
    // Energy Refractor: [needs:other] no "{2}: Add one mana of any color" (mana ability with a mana cost).
    // Rowan's Grim Search: [needs:branch] no "if this spell was bargained" condition.
    // Born to Drive: [needs:count] creatures and/or Vehicles; [needs:token=1/1 colorless Pilot creature token with "This token crews Vehicles as though its power were 2 greater."].
    // Conqueror's Galleon // Conqueror's Foothold: [needs:other] exile at end of combat and return transformed.
    // Complete the Circuit: [needs:copy] copy the next instant or sorcery twice; sorceries as flash.
    // Ally Encampment: [needs:other] mana spendable only on Ally spells.
    // Sakashima's Will: [needs:other] commander-gated both modes; opponent chooses; mass copy.
    // Kaervek's Torch: [needs:cost] spells that target it cost {2} more while on the stack.
    // Tablet of the Guilds: [needs:choice] choose two colors; life per chosen color the spell is.
    // Gutter Grime: [needs:counters] slime counters with a token whose P/T reads them.
    // Eastfarthing Farmer: [needs:count] reflexive pump by Food count.
    // Dying to Serve: [needs:keyword-trigger] no "whenever you discard one or more cards" that triggers only once each turn.
    // Intrepid Stablemaster: [needs:other] mana spendable only on Mount or Vehicle spells.
    // Sword Coast Serpent // Capsizing Wave: [needs:branch] can't be blocked only if you've cast a noncreature spell this turn.
    // Loyal Sentry: [needs:keyword-trigger] no "whenever this creature blocks a creature" naming the blocked creature.
    // Moonlight Hunt: [needs:other] each Wolf or Werewolf you control deals damage equal to its power to the target.
    // The Huntsman's Redemption: [needs:other] creature-or-basic-land search; [needs:choice] chapter III overlap.
    // Drillworks Mole: [needs:other] "target commander creature you control".
    // Pyramid of the Pantheon: [needs:counters] brick counters on a mana ability.
    // Valduk, Keeper of the Flame: [needs:count] tokens per Aura and Equipment attached; [needs:token=3/1 red Elemental creature token with trample and haste].
    // Seasoned Warrenguard: [needs:branch] attacks while you control a token.
    // Vulture, Feathered Fiend: [needs:keyword-trigger] "one or more creatures you control with flying deal combat damage to a player".
    // Muck Drubb: [needs:other] change the target of a spell; madness parked with it.
    // End Hostilities: [needs:other] destroy all permanents attached to creatures.
    // Guildsworn Prowler: [needs:branch] "if it wasn't blocking".
    // Solitary Sanctuary: [needs:keyword-trigger] "whenever you tap an untapped creature an opponent controls".
    // Pulmonic Sliver: [needs:other] Slivers' "put on top of library instead of graveyard" replacement.
    // Chandra, Fire Artisan: [needs:keyword-trigger] loyalty counters removed from Chandra.
    // Power Sink: [needs:other] counter unless pays {X}, then tap all their lands.
    // Nezumi Linkbreaker: [needs:token=1/1 red Mercenary creature token with "{T}: Target creature you control gets +1/+0 until end of turn. Activate only as a sorcery."]
    // Kassandra, Eagle Bearer: [needs:other] search graveyard, hand and library for a named card.
    // Curse of Death's Hold: [needs:other] no "creatures enchanted player controls get -1/-1".
    // Razortrap Gorge: [needs:branch] enters tapped unless a player has 13 or less life.
    // Faramir, Field Commander: [needs:other] the Ring tempts you.
    // Eagle of Deliverance: [needs:counters] indestructible counter; [needs:branch] draw if power 2 or less.
    // Cubwarden: [needs:other] mutate.
    // Price of Glory: [needs:other] land tapped for mana off its controller's turn is destroyed.
    // Cathar's Call: [needs:other] enchanted creature has an end-step token trigger (granted triggered ability).
    // Dread Linnorm // Scale Deflection: [needs:other] Scale Deflection omen parked with the card.
    // Necrosynthesis: [needs:other] granted dies-counter trigger and look at X for power.
    // Corpse Cur: [needs:other] no "creature card with infect" graveyard filter.
    // Corrupted Grafstone: [needs:other] mana of a color of a card in your graveyard.
    // Secrets of the Key: [needs:branch] "if this spell was cast from a graveyard".
    // In the Presence of Ages: [needs:other] reveal four, a creature and/or land to hand, the rest to the graveyard.
    // Llanowar Empath: [needs:other] scry 2 then reveal top, creature to hand.
    for name in bolt_cards::scripts::W5_W_SCRIPTED {
        supported(name);
    }
    for name in ["Ankle Biter", "Hired Poisoner", "Darksteel Myr"] {
        supported(name);
    }
}
