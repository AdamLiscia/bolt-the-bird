//! Cards push 4, engine lane replace2: Twinning Staff, Fear of Sleep Paralysis. Scripts:
//! src/scripts/w4_c_replace2.rs. Engine piece: bolt-core/src/game/w4c_replace2.rs. Helpers copied from
//! handoff/push4/test_helpers.rs.
//!
//! Parked:
// Loading Zone: [needs:other] core-w4-doublers, the one place that says how many counters are put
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

/// A seat that isn't next to seat 0: the only opponent, or seat 2 of four.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

// ---------------------------------------------------------------- Twinning Staff

/// Answers "choose a target" with each of `want` in turn; anything else with its first answer.
fn in_turn(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut want = want.into_iter();
    move |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            Action::Target(want.next().expect("no more targets than expected"))
        } else {
            first(g)
        }
    }
}

/// Seat 0 casts Lightning Bolt at seat 1 with `staffs` Staffs out, copies it with one of them, and
/// picks `copies` as the copies' targets.
fn bolt_copied(n: usize, staffs: usize, copies: &[usize]) -> Vec<i32> {
    let mut g = multi(n);
    let staff = (0..staffs).map(|_| put(&mut g, 0, "Twinning Staff")).last();
    let staff = staff.expect("a Staff");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    act(&mut g, Action::Activate(staff, 0));
    let mut left = copies.iter().map(|&q| Target::Player(q));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(Target::Object(bolt)));
    }
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            Action::Target(left.next().expect("no more copies than expected"))
        } else {
            first(g)
        }
    });
    assert_eq!(left.next(), None, "as many copies as expected");
    life(&g)
}

#[test]
fn twinning_staff_copies_a_spell_one_more_time() {
    supported("Twinning Staff");
    // Its own ability is a copy too: two copies, each with its own target.
    assert_eq!(bolt_copied(2, 1, &[1, 1]), [40, 31]);
    assert_eq!(bolt_copied(4, 1, &[2, 3]), [40, 37, 37, 37]);
    // Each Staff adds one.
    assert_eq!(bolt_copied(2, 2, &[1, 1, 1]), [40, 28]);
}

/// Storm copies are one event: with one spell before it, the storm copy and one more.
#[test]
fn twinning_staff_adds_one_copy_to_storm() {
    for n in [2, 4] {
        for (before, staff, want) in [(0, true, 1), (1, true, 3), (2, true, 4), (2, false, 3)] {
            let mut g = multi(n);
            if staff {
                put(&mut g, 0, "Twinning Staff");
            }
            put(&mut g, 1, "Twinning Staff"); // another player's adds nothing
            for _ in 0..before {
                let scour = hand(&mut g, 0, "Thought Scour");
                cast_with(&mut g, scour, pick(vec![Target::Player(1)]));
            }
            let vines = hand(&mut g, 0, "Sprouting Vines");
            let lands = g.players[0].hand.len() - 1;
            for _ in 0..5 {
                g.add_card(0, cid("Forest"), Zone::Library);
            }
            cast_with(&mut g, vines, |g: &Game| {
                let l = g.legal_actions();
                let land = |a: &&Action| matches!(a, Action::Pick(_));
                *l.iter().find(land).unwrap_or(&l[0])
            });
            assert_eq!(g.players[0].hand.len() - lands, want, "{before} spells before it");
        }
    }
}

/// Zada's copies go straight onto the stack with their targets; the additional one chooses.
#[test]
fn twinning_staff_adds_a_copy_with_any_target_to_zadas() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Twinning Staff");
        let zada = put(&mut g, 0, "Zada, Hedron Grinder");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let lions = put(&mut g, 0, "Savannah Lions");
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        let growth = hand(&mut g, 0, "Giant Growth");
        cast_with(&mut g, growth, in_turn(vec![obj(zada), obj(theirs)]));
        assert_eq!((g.power(zada), g.power(bears), g.power(lions)), (6, 5, 5));
        assert_eq!(g.power(theirs), 5, "the additional copy");
        // No other creature it could target: no copy, so none more.
        let mut g = multi(n);
        put(&mut g, 0, "Twinning Staff");
        let zada = put(&mut g, 0, "Zada, Hedron Grinder");
        let growth = hand(&mut g, 0, "Giant Growth");
        cast_with(&mut g, growth, in_turn(vec![obj(zada)]));
        assert_eq!(g.power(zada), 6);
    }
}

/// Copies of permanent spells become tokens, and the additional copy has the same exception.
#[test]
fn twinning_staff_adds_a_copy_of_a_permanent_spell() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Twinning Staff");
        put(&mut g, 0, "The Sixth Doctor");
        let ring = hand(&mut g, 0, "Sol Ring");
        cast_with(&mut g, ring, first);
        assert_eq!(tokens(&g, 0, "Sol Ring").len(), 2);
        assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    }
}

/// Lithoform Engine's first ability copies an ability, not a spell.
#[test]
fn twinning_staff_doesnt_add_a_copy_of_an_ability() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Twinning Staff");
        let engine = put(&mut g, 0, "Lithoform Engine");
        let circle = put(&mut g, 0, "Verity Circle"); // "{4}{U}: Tap target creature without flying"
        let theirs: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
        act(&mut g, Action::Activate(circle, 0));
        act(&mut g, Action::Target(obj(theirs[0])));
        act(&mut g, Action::Activate(engine, 0));
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::Target(obj(circle)));
        }
        run(&mut g, |g: &Game| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                Action::Target(obj(theirs[1]))
            } else {
                no_or_first(g)
            }
        });
        let tapped: Vec<bool> = theirs.iter().map(|&x| g.obj(x).tapped).collect();
        assert_eq!(tapped, [true, true, false]);
        assert!(g.items.is_empty());
    }
}

// ---------------------------------------------------------------- Fear of Sleep Paralysis

/// `id` is tapped with `k` stun counters.
fn stun(g: &mut Game, id: ObjId, k: i32) {
    let o = &mut g.objects[id.0 as usize];
    (o.tapped, o.stun) = (true, k);
}

fn tapped_stun(g: &Game, id: ObjId) -> (bool, i32) {
    (g.obj(id).tapped, g.obj(id).stun)
}

#[test]
fn fear_of_sleep_paralysis_stuns_as_it_and_other_enchantments_enter() {
    supported("Fear of Sleep Paralysis");
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let bears = put(&mut g, q, "Grizzly Bears");
        let lions = put(&mut g, q, "Savannah Lions");
        let fear = hand(&mut g, 0, "Fear of Sleep Paralysis");
        cast_with(&mut g, fear, pick(vec![obj(bears)]));
        assert!(g.keywords(fear).has(Keywords::FLYING));
        assert_eq!(tapped_stun(&g, bears), (true, 1));
        let circle = hand(&mut g, 0, "Verity Circle");
        cast_with(&mut g, circle, pick(vec![obj(lions)]));
        assert_eq!(tapped_stun(&g, lions), (true, 1));
        assert_eq!(tapped_stun(&g, bears), (true, 1));
    }
}

/// Unlocking the first door as the Room enters isn't fully unlocking it; the enchantment entering is
/// the trigger there.
#[test]
fn fear_of_sleep_paralysis_triggers_as_a_room_is_fully_unlocked() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Fear of Sleep Paralysis");
        let bears = put(&mut g, far(n), "Grizzly Bears");
        let room = hand(&mut g, 0, "Walk-In Closet // Forgotten Cellar");
        cast_with(&mut g, room, pick(vec![obj(bears)]));
        assert_eq!(tapped_stun(&g, bears), (true, 1), "the Room entered");
        act(&mut g, Action::Activate(room, bolt_core::ROOM_UNLOCK + 1));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!(tapped_stun(&g, bears), (true, 2), "both doors");
    }
}

/// CR 122.1d: an opponent's creature would lose a stun counter instead of untapping. It can't, so it
/// stays tapped. Its controller's own creatures are as ever.
#[test]
fn fear_of_sleep_paralysis_keeps_opponents_permanents_tapped() {
    for n in [2, 4] {
        for with_fear in [true, false] {
            let mut g = multi(n);
            let mut fear = None;
            if with_fear {
                fear = Some(put(&mut g, 0, "Fear of Sleep Paralysis"));
            }
            let q = far(n);
            let theirs = put(&mut g, q, "Grizzly Bears");
            let mine = put(&mut g, 0, "Grizzly Bears");
            stun(&mut g, theirs, 2);
            stun(&mut g, mine, 2);
            turn_of(&mut g, 3 + q as u32, q);
            assert_eq!(tapped_stun(&g, theirs), (true, if with_fear { 2 } else { 1 }));
            turn_of(&mut g, 3 + n as u32, 0);
            assert_eq!(tapped_stun(&g, mine), (true, 1));
            if let Some(fear) = fear {
                // Once it's gone the counters come off again.
                let swords = hand(&mut g, 0, "Swords to Plowshares");
                cast_with(&mut g, swords, pick(vec![obj(fear)]));
                assert_eq!(g.obj(fear).zone, Zone::Exile);
                turn_of(&mut g, (3 + n + q) as u32, q);
                assert_eq!(tapped_stun(&g, theirs), (true, 1));
            }
        }
    }
}

/// Each other player's untap step (Seedborn Muse) is no way around it.
#[test]
fn fear_of_sleep_paralysis_and_seedborn_muse() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Fear of Sleep Paralysis");
        let q = far(n);
        put(&mut g, q, "Seedborn Muse");
        let theirs = put(&mut g, q, "Grizzly Bears");
        stun(&mut g, theirs, 1);
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(tapped_stun(&g, theirs), (true, 1));
    }
}

/// "Remove all counters": the others go, the stun counters stay.
#[test]
fn fear_of_sleep_paralysis_and_vampire_hexmage() {
    for n in [2, 4] {
        for p in [0, far(n)] {
            let mut g = multi(n);
            put(&mut g, 0, "Fear of Sleep Paralysis");
            let bears = put(&mut g, p, "Grizzly Bears");
            stun(&mut g, bears, 2);
            g.objects[bears.0 as usize].counters = 3;
            let hexmage = put(&mut g, 0, "Vampire Hexmage");
            act(&mut g, Action::Activate(hexmage, 0));
            run(&mut g, pick(vec![obj(bears)]));
            assert_eq!(g.obj(bears).counters, 0);
            assert_eq!(g.obj(bears).stun, if p == 0 { 0 } else { 2 });
        }
    }
}

/// Moving a counter removes it: only the +1/+1 counter can be moved, so nothing is asked.
#[test]
fn fear_of_sleep_paralysis_and_nesting_grounds() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = 1;
        put(&mut g, 0, "Fear of Sleep Paralysis");
        let from = put(&mut g, q, "Grizzly Bears");
        let to = put(&mut g, q, "Savannah Lions");
        let grounds = put(&mut g, q, "Nesting Grounds");
        turn_of(&mut g, 4, q);
        stun(&mut g, from, 1);
        g.objects[from.0 as usize].counters = 1;
        act(&mut g, Action::Activate(grounds, 0));
        let mut targets = vec![obj(from), obj(to)].into_iter();
        run(&mut g, |g: &Game| {
            assert!(matches!(g.pending, Pending::ChooseTarget(_)), "{:?}", g.decision);
            Action::Target(targets.next().expect("two targets"))
        });
        assert_eq!((g.obj(from).counters, g.obj(from).stun), (0, 1));
        assert_eq!((g.obj(to).counters, g.obj(to).stun), (1, 0));
    }
}

/// A stun counter can't pay for a cost either: nothing can be removed from your own permanents while
/// another player has Fear of Sleep Paralysis. Other counters still can.
#[test]
fn fear_of_sleep_paralysis_and_costs_that_remove_counters() {
    for n in [2, 4] {
        for with_fear in [true, false] {
            let table = || {
                let mut g = multi(n);
                if with_fear {
                    put(&mut g, far(n), "Fear of Sleep Paralysis");
                }
                g
            };
            let legal = |g: &Game, a: Action| g.legal_actions().contains(&a);
            let counters = |g: &Game, x: ObjId| (g.obj(x).counters, g.obj(x).stun);

            // "Remove a counter from this creature".
            let mut g = table();
            let nuisance = put(&mut g, 0, "Flitterwing Nuisance");
            stun(&mut g, nuisance, 2);
            let a = Action::Activate(nuisance, 0);
            assert_eq!(legal(&g, a), !with_fear);
            g.objects[nuisance.0 as usize].counters = -1;
            act(&mut g, a);
            if with_fear {
                assert_eq!(counters(&g, nuisance), (0, 2), "the -1/-1 counter, unasked");
            } else {
                let kind = matches!(g.decision, Some(Decision::W3cPRemoveCounter { .. }));
                assert!(kind, "either counter: {:?}", g.decision);
            }

            // "Remove a counter from a permanent you control".
            let mut g = table();
            let scholar = put(&mut g, 0, "Scholar of New Horizons");
            let bears = put(&mut g, 0, "Grizzly Bears");
            stun(&mut g, bears, 1);
            let a = Action::ActivateWith(scholar, 0, bears);
            assert_eq!(legal(&g, a), !with_fear);
            if with_fear {
                g.objects[bears.0 as usize].counters = 1;
                act(&mut g, a);
                assert_eq!(counters(&g, bears), (0, 1));
            } else {
                act(&mut g, a);
                assert_eq!(counters(&g, bears), (0, 0));
            }

            // "Remove three counters from among other artifacts, creatures, and planeswalkers you
            // control".
            let mut g = table();
            let tekuthal = put(&mut g, 0, "Tekuthal, Inquiry Dominus");
            let bears = put(&mut g, 0, "Grizzly Bears");
            stun(&mut g, bears, 3);
            let a = Action::Activate(tekuthal, 0);
            assert_eq!(legal(&g, a), !with_fear);
            if with_fear {
                g.objects[bears.0 as usize].counters = 3;
            }
            act(&mut g, a);
            for _ in 0..3 {
                act(&mut g, Action::Pick(bears));
            }
            assert_eq!(counters(&g, bears), (0, if with_fear { 3 } else { 0 }));
            settle(&mut g);
            assert!(g.keywords(tekuthal).has(Keywords::INDESTRUCTIBLE));

            // "You may cast this card from your graveyard by removing six counters from among creatures
            // you control".
            let mut g = table();
            let wurm = graveyard(&mut g, 0, "Quilled Greatwurm");
            let bears = put(&mut g, 0, "Grizzly Bears");
            stun(&mut g, bears, 6);
            let a = Action::CastFromGraveyard(wurm);
            assert_eq!(legal(&g, a), !with_fear);
            if with_fear {
                g.objects[bears.0 as usize].counters = 6;
            }
            act(&mut g, a);
            let kind = if with_fear { 0 } else { 2 };
            let Some(Decision::RemoveCountersForCast { options, .. }) = &g.decision else {
                panic!("{:?}", g.decision)
            };
            assert_eq!(*options, [(bears, kind)]);
            settle(&mut g);
            assert_eq!(counters(&g, bears), (0, if with_fear { 6 } else { 0 }));
            assert_eq!(g.obj(wurm).zone, Zone::Battlefield);
        }
    }
}
