//! Push 4 core, lane bugs40: a copy of a spell is a target of its own (bolt-core/src/game/w4c_bugs40.rs).
//! Helpers copied from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{Chosen, StackItem, MAX_SEATS};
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
/// turn 3, every player with twelve of each basic land: enough for every spell a test casts in one
/// turn, however the generic mana is paid. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 12)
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

// ---- this lane's helpers ----

/// Answers with the first of `want` that's legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn aim(x: ObjId) -> Action {
    Action::Target(obj(x))
}

fn seat(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// Seat 0 casts `name` from hand (targets and choices from `want`), and everything resolves.
fn cast(g: &mut Game, name: &str, want: Vec<Action>) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, prefer(want));
    c
}

/// Seat 0 kills `c` with Murder; the triggers' choices come from `want`.
fn murder(g: &mut Game, c: ObjId, want: Vec<Action>) {
    let mut w = vec![aim(c)];
    w.extend(want);
    cast(g, "Murder", w);
}

/// Every creature dies at once.
fn wrath(g: &mut Game, want: Vec<Action>) {
    cast(g, "Day of Judgment", want);
}

/// A creature token of the pool's named `name`.
fn put_token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.name == name && d.types.creature)
        .unwrap_or_else(|| panic!("no {name} token"));
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn attach(g: &mut Game, a: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[a.0 as usize].attached_to = Some((to, zcc));
}

/// Goes to the declare attackers step and attacks with `who` (seat 1, or the last seat).
fn attack(g: &mut Game, who: &[ObjId], f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, 2)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn grave_len(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

/// Answers `want` in order, one each, and declines (or takes the first legal action) after that.
fn in_order(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut want = want.into_iter();
    move |g: &Game| match want.next() {
        Some(a) => {
            assert!(g.legal_actions().contains(&a), "{a:?} of {:?}", g.legal_actions());
            a
        }
        None => no_or_first(g),
    }
}

fn hurt(g: &mut Game, x: ObjId, counters: i32) {
    g.objects[x.0 as usize].counters = counters;
}

// ---- from lane bugs29's tests ----

/// The last opponent: seat 1 of 2, seat 2 of 4.
fn far(g: &Game) -> usize {
    g.n_players() / 2
}

/// Everyone passes until seat `p` has priority.
fn pass_to(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(p) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// Casts or activates with `a`, answering with `f` until someone has priority; nothing resolves.
fn announce(g: &mut Game, a: Action, mut f: impl FnMut(&Game) -> Action) {
    act(g, a);
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = f(g);
        act(g, a);
    }
}

/// Seat `q` casts `name` aimed at `x` in response.
fn respond(g: &mut Game, q: usize, name: &str, x: ObjId) -> ObjId {
    pass_to(g, q);
    let c = hand(g, q, name);
    announce(g, Action::Cast(c), prefer(vec![aim(x)]));
    c
}

fn library_len(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

/// Seat `p` casts Twincast on `spell`, and it resolves: the copy, aimed at `new`, is on the stack.
fn twincast(g: &mut Game, p: usize, spell: ObjId, new: Action) {
    use bolt_core::StackKind;
    let twin = respond(g, p, "Twincast", spell);
    let mut guard = 0;
    while zone(g, twin) == Zone::Stack || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => new,
        };
        act(g, a);
    }
    let copies = |g: &Game| g.items.iter().filter(|i| i.kind == StackKind::SpellCopy).count();
    assert_eq!(copies(g), 1);
}

// ---- lane bugs40's tests: a copy of a spell is a target of its own ----

/// Seat 0's Lightning Bolt aimed at the far opponent, and seat `p`'s copy of it aimed at `at`, both on
/// the stack: the copy on top, or the original.
fn bolt_and_copy(g: &mut Game, p: usize, at: Action, original_on_top: bool) -> ObjId {
    let q = far(g);
    let bolt = hand(g, 0, "Lightning Bolt");
    announce(g, Action::Cast(bolt), prefer(vec![seat(q)]));
    twincast(g, p, bolt, at);
    assert_eq!(g.items.len(), 2);
    if original_on_top {
        g.items.swap(0, 1);
    }
    bolt
}

/// A game with that, the copy aimed at the far opponent's Serra Angel, so that what was hit tells which of them did.
fn bolts(n: usize, original_on_top: bool) -> (Game, ObjId, ObjId) {
    let mut g = multi(n);
    let q = far(&g);
    let angel = put(&mut g, q, "Serra Angel");
    let bolt = bolt_and_copy(&mut g, 0, aim(angel), original_on_top);
    (g, bolt, angel)
}

/// Whether the original hit (the far opponent), and whether the copy did (the Angel).
fn hits(g: &Game, angel: ObjId) -> (bool, bool) {
    (life(g)[far(g)] == 37, g.obj(angel).damage == 3)
}

/// The answer to "which one?": the copy, or the original.
fn which(g: &Game, copy: bool) -> Option<Action> {
    let Some(Decision::W3cPStackAbility { options, .. }) = &g.decision else {
        return None;
    };
    let kind = if copy {
        bolt_core::StackKind::SpellCopy
    } else {
        bolt_core::StackKind::Spell
    };
    let at = options.iter().position(|&n| g.items[n].kind == kind);
    Some(Action::Mode(at.expect("offered") as u8))
}

/// Seat `p` does `a`, which targets the copy of `spell` or `spell` itself. It's asked which.
fn at_one(g: &mut Game, p: usize, a: Action, spell: ObjId, copy: bool) {
    pass_to(g, p);
    let mut asked = false;
    announce(g, a, |g| {
        if let Some(a) = which(g, copy) {
            asked = true;
            return a;
        }
        let l = g.legal_actions();
        // One target's enough for "any number".
        let done = asked && l.contains(&Action::No);
        if done {
            Action::No
        } else if l.contains(&aim(spell)) {
            aim(spell)
        } else {
            l[0]
        }
    });
    assert!(asked, "which one wasn't asked");
}

/// Seat `p` casts `name` at the copy of `spell`, or at `spell` itself.
fn cast_at_one(g: &mut Game, p: usize, name: &str, spell: ObjId, copy: bool) -> ObjId {
    pass_to(g, p);
    let c = hand(g, p, name);
    at_one(g, p, Action::Cast(c), spell, copy);
    c
}

/// Two and four seats, the copy or the original on top, the copy or the original meant.
fn each_way(mut f: impl FnMut(usize, bool, bool)) {
    for n in [2, 4] {
        for original_on_top in [false, true] {
            for copy in [false, true] {
                f(n, original_on_top, copy);
            }
        }
    }
}

#[test]
fn a_counterspell_counters_the_one_it_targets() {
    each_way(|n, top, copy| {
        for name in ["Counterspell", "Voidslime", "Remand", "Mana Drain"] {
            let (mut g, bolt, angel) = bolts(n, top);
            let q = far(&g);
            cast_at_one(&mut g, q, name, bolt, copy);
            settle(&mut g);
            assert_eq!(hits(&g, angel), (copy, !copy), "{name} {top} {copy}");
            // Remand's card goes to its owner's hand; a copy goes nowhere (CR 707.10a).
            let returned = name == "Remand" && !copy;
            let at = if returned { Zone::Hand } else { Zone::Graveyard };
            assert_eq!(zone(&g, bolt), at, "{name}");
            assert_eq!(named_in(&g, "Lightning Bolt"), 1, "no card came of the copy");
        }
    });
}

/// The cards with this name in hands, graveyards, libraries, exile and on the battlefield.
fn named_in(g: &Game, name: &str) -> usize {
    let gone = |o: &&bolt_core::game::Object| o.zone != Zone::Gone;
    let objects = g.objects.iter().filter(gone);
    objects.filter(|o| g.defs[o.def].name == name).count()
}

#[test]
fn counter_unless_is_about_the_one_it_targets() {
    each_way(|n, top, copy| {
        for pays in [false, true] {
            let (mut g, bolt, angel) = bolts(n, top);
            let q = far(&g);
            cast_at_one(&mut g, q, "Mana Leak", bolt, copy);
            let mut asked = 0;
            run(&mut g, |g| {
                assert!(matches!(g.decision, Some(Decision::PayOrCountered { .. })));
                assert_eq!(g.pending, Pending::Decide(0));
                asked += 1;
                if pays {
                    Action::Yes
                } else {
                    Action::No
                }
            });
            assert_eq!(asked, 1);
            let left = if pays { (true, true) } else { (copy, !copy) };
            assert_eq!(hits(&g, angel), left, "{top} {copy}");
            assert_eq!(zone(&g, bolt), Zone::Graveyard);
        }
    });
}

#[test]
fn a_copys_own_controller_pays_for_it() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let bolt = bolt_and_copy(&mut g, q, seat(0), false); // seat q's copy of seat 0's Bolt
        cast_at_one(&mut g, 0, "Mana Leak", bolt, true);
        run(&mut g, |g| {
            assert_eq!(g.pending, Pending::Decide(q));
            Action::No
        });
        assert_eq!((life(&g)[0], life(&g)[q]), (40, 37));
    }
}

/// "Its controller creates two Treasure tokens."
#[test]
fn a_copys_own_controller_is_its_controller() {
    for n in [2, 4] {
        for copy in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            let bolt = bolt_and_copy(&mut g, q, seat(0), false);
            cast_at_one(&mut g, 0, "An Offer You Can't Refuse", bolt, copy);
            settle(&mut g);
            let made = (tokens(&g, 0, "Treasure").len(), tokens(&g, q, "Treasure").len());
            assert_eq!(made, if copy { (0, 2) } else { (2, 0) });
        }
    }
}

#[test]
fn whirlwind_denial_asks_about_each_of_the_two() {
    for n in [2, 4] {
        for top in [false, true] {
            let (mut g, bolt, angel) = bolts(n, top);
            let q = far(&g);
            pass_to(&mut g, q);
            let denial = hand(&mut g, q, "Whirlwind Denial");
            announce(&mut g, Action::Cast(denial), first);
            // Paid for the one on top, not for the other.
            let mut answers = vec![Action::No, Action::Yes];
            run(&mut g, |_| answers.pop().expect("asked twice"));
            assert!(answers.is_empty());
            assert_eq!(hits(&g, angel), (top, !top));
            assert_eq!(zone(&g, bolt), Zone::Graveyard);
        }
    }
}

#[test]
fn a_copy_of_the_copy_is_made_from_it() {
    each_way(|n, top, copy| {
        let (mut g, bolt, angel) = bolts(n, top);
        let q = far(&g);
        let more = cast_at_one(&mut g, q, "Reverberate", bolt, copy);
        run(&mut g, prefer(vec![seat(0)])); // the new copy is seat q's
        assert_eq!((hits(&g, angel), life(&g)[0]), ((true, true), 37));
        assert_eq!(
            (zone(&g, bolt), zone(&g, more)),
            (Zone::Graveyard, Zone::Graveyard)
        );
    });
}

/// "Copy target instant or sorcery spell, then return it to its owner's hand."
#[test]
fn narsets_reversal_returns_the_one_it_copied() {
    each_way(|n, top, copy| {
        let (mut g, bolt, angel) = bolts(n, top);
        let q = far(&g);
        cast_at_one(&mut g, q, "Narset's Reversal", bolt, copy);
        run(&mut g, prefer(vec![seat(0)]));
        assert_eq!((hits(&g, angel), life(&g)[0]), ((copy, !copy), 37));
        assert_eq!(zone(&g, bolt), if copy { Zone::Graveyard } else { Zone::Hand });
        assert_eq!(named_in(&g, "Lightning Bolt"), 1);
    });
}

/// Lithoform Engine: "Copy target instant or sorcery spell you control."
#[test]
fn whose_spell_it_is_goes_by_the_copys_controller() {
    for n in [2, 4] {
        for mine in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            let who = if mine { 0 } else { q };
            let engine = put(&mut g, who, "Lithoform Engine");
            let bolt = bolt_and_copy(&mut g, q, seat(0), false);
            pass_to(&mut g, who);
            // Only one of the two is theirs, so nothing is asked.
            let mut aimed = false;
            announce(&mut g, Action::Activate(engine, 1), |g| {
                assert!(g.decision.is_none(), "{:?}", g.decision);
                aimed = true;
                aim(bolt)
            });
            assert!(aimed);
            let other = if mine { seat(q) } else { seat(0) };
            run(&mut g, prefer(vec![other]));
            let lost = [40 - life(&g)[0], 40 - life(&g)[q]];
            assert_eq!(lost, if mine { [3, 6] } else { [6, 3] });
        }
    }
}

#[test]
fn changing_the_target_changes_that_ones() {
    each_way(|n, top, copy| {
        for name in ["Bolt Bend", "Deflecting Swat"] {
            let (mut g, bolt, angel) = bolts(n, top);
            let q = far(&g);
            cast_at_one(&mut g, q, name, bolt, copy);
            run(&mut g, prefer(vec![seat(0)]));
            assert_eq!(hits(&g, angel), (copy, !copy), "{name} {top} {copy}");
            assert_eq!(life(&g)[0], 37, "{name}");
        }
    });
}

/// Seat q's Counterspell, aimed at one of the two, is turned on the other.
#[test]
fn a_counterspell_can_be_turned_on_the_other_one() {
    each_way(|n, top, copy| {
        let (mut g, bolt, angel) = bolts(n, top);
        let q = far(&g);
        let counter = cast_at_one(&mut g, q, "Counterspell", bolt, copy);
        pass_to(&mut g, 0);
        let bend = hand(&mut g, 0, "Bolt Bend");
        announce(&mut g, Action::Cast(bend), prefer(vec![aim(counter)]));
        run(&mut g, |g| {
            assert!(g.legal_actions().contains(&aim(bolt)), "{:?}", g.decision);
            aim(bolt)
        });
        assert_eq!(hits(&g, angel), (!copy, copy), "{top} {copy}");
    });
}

/// Turned from something else on "it", it asks which.
#[test]
fn a_counterspell_turned_on_them_asks_which() {
    each_way(|n, top, copy| {
        let (mut g, bolt, angel) = bolts(n, top);
        let q = far(&g);
        let opt = respond(&mut g, 0, "Opt", bolt);
        let counter = respond(&mut g, q, "Counterspell", opt);
        pass_to(&mut g, 0);
        let bend = hand(&mut g, 0, "Bolt Bend");
        announce(&mut g, Action::Cast(bend), prefer(vec![aim(counter)]));
        let mut asked = false;
        run(&mut g, |g| match which(g, copy) {
            Some(a) => {
                asked = true;
                a
            }
            None => prefer(vec![aim(bolt)])(g),
        });
        assert!(asked);
        assert_eq!(hits(&g, angel), (copy, !copy), "{top} {copy}");
    });
}

#[test]
fn exile_target_spell_exiles_that_one() {
    each_way(|n, top, copy| {
        let (mut g, bolt, angel) = bolts(n, top);
        let q = far(&g);
        cast_at_one(&mut g, q, "Mindbreak Trap", bolt, copy);
        settle(&mut g);
        assert_eq!(hits(&g, angel), (copy, !copy), "{top} {copy}");
        assert_eq!(zone(&g, bolt), if copy { Zone::Graveyard } else { Zone::Exile });
        assert_eq!(named_in(&g, "Lightning Bolt"), 1);
    });
}

/// "Exile any number of target spells": the two are two targets (CR 115.3).
#[test]
fn both_can_be_targets_of_one_spell() {
    for n in [2, 4] {
        for top in [false, true] {
            let (mut g, bolt, angel) = bolts(n, top);
            let q = far(&g);
            pass_to(&mut g, q);
            let trap = hand(&mut g, q, "Mindbreak Trap");
            announce(&mut g, Action::Cast(trap), |g| {
                let l = g.legal_actions();
                let which = [aim(bolt), Action::Mode(0)].into_iter().find(|a| l.contains(a));
                which.unwrap_or(Action::No)
            });
            assert_eq!(g.items.last().unwrap().targets.len(), 2);
            settle(&mut g);
            assert_eq!(hits(&g, angel), (false, false));
            assert_eq!(zone(&g, bolt), Zone::Exile);
        }
    }
}

/// The copy is still a spell once the original has been countered.
#[test]
fn a_copy_left_alone_can_be_countered() {
    for n in [2, 4] {
        let (mut g, bolt, angel) = bolts(n, false);
        let q = far(&g);
        let first_one = cast_at_one(&mut g, q, "Counterspell", bolt, false);
        while zone(&g, first_one) == Zone::Stack {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!((zone(&g, bolt), g.items.len()), (Zone::Graveyard, 1));
        respond(&mut g, q, "Counterspell", bolt); // nothing to ask: there's only the copy
        settle(&mut g);
        assert_eq!(hits(&g, angel), (false, false));
        assert_eq!(zone(&g, bolt), Zone::Graveyard);
    }
}

/// The targeted copy resolved first: its Counterspell has no legal target, and the original isn't hit.
#[test]
fn a_counterspell_for_a_copy_thats_gone_does_nothing() {
    for n in [2, 4] {
        let (mut g, bolt, angel) = bolts(n, false);
        let q = far(&g);
        cast_at_one(&mut g, q, "Counterspell", bolt, true);
        cast_at_one(&mut g, q, "Counterspell", bolt, true);
        settle(&mut g);
        assert_eq!(hits(&g, angel), (true, false));
    }
}

/// A permanent spell's copy (CR 707.10f).
#[test]
fn a_creature_spells_copy_is_a_target_of_its_own() {
    for n in [2, 4] {
        for copy in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            let engine = put(&mut g, 0, "Lithoform Engine");
            let elves = hand(&mut g, 0, "Llanowar Elves");
            announce(&mut g, Action::Cast(elves), first);
            announce(&mut g, Action::Activate(engine, 2), prefer(vec![aim(elves)]));
            while g.items.last().is_some_and(|i| i.source == engine) {
                act(&mut g, Action::PassPriority);
            }
            assert_eq!(g.items.len(), 2);
            cast_at_one(&mut g, q, "Essence Scatter", elves, copy);
            settle(&mut g);
            let left = named(&g, 0, "Llanowar Elves");
            assert_eq!(left.len(), 1);
            assert_eq!(left[0] == elves, copy);
            let at = if copy { Zone::Battlefield } else { Zone::Graveyard };
            assert_eq!(zone(&g, elves), at);
        }
    }
}

/// Veil of Summer covers the copy its caster controls only; the other can be countered as it's meant.
#[test]
fn only_the_unprotected_one_is_countered() {
    for n in [2, 4] {
        for copy in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            let veil = hand(&mut g, q, "Veil of Summer");
            pass_to(&mut g, q);
            cast_with(&mut g, veil, first);
            let bolt = bolt_and_copy(&mut g, q, seat(0), false);
            cast_at_one(&mut g, 0, "Mana Leak", bolt, copy);
            run(&mut g, |_| Action::No);
            let lost = [40 - life(&g)[0], 40 - life(&g)[q]];
            assert_eq!(lost, if copy { [3, 3] } else { [3, 0] });
        }
    }
}

/// With no copy on the stack nothing is asked, as before.
#[test]
fn a_spell_alone_is_targeted_as_before() {
    for n in [2, 4] {
        for name in ["Counterspell", "Mana Leak", "Remand", "Bolt Bend"] {
            let mut g = multi(n);
            let q = far(&g);
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            announce(&mut g, Action::Cast(bolt), prefer(vec![seat(q)]));
            pass_to(&mut g, q);
            let c = hand(&mut g, q, name);
            act(&mut g, Action::Cast(c));
            assert_eq!(object_targets(&g), [bolt]);
            act(&mut g, aim(bolt));
            assert!(matches!(g.pending, Pending::Priority(_)), "{name}");
            assert!(g.items.last().unwrap().division.is_empty());
            run(&mut g, no_or_first);
            assert_eq!(life(&g)[q], 40, "{name}"); // countered, or turned on another player
        }
    }
}

// ---- ward: each of its triggers is about one entry on the stack (CR 702.21a) ----

/// Seat 0's Grapeshot, aimed at the far opponent, with a storm copy aimed at each of `at` (the first is
/// the lowest). The copies are on the stack, below the ward triggers they caused.
fn storm_at(g: &mut Game, at: &[ObjId]) -> ObjId {
    let q = far(g);
    for _ in at {
        cast(g, "Lightning Bolt", vec![seat(q)]); // for storm
    }
    let shot = hand(g, 0, "Grapeshot");
    announce(g, Action::Cast(shot), prefer(vec![seat(q)]));
    let mut left = at.iter().copied();
    let mut guard = 0;
    let copies = |g: &Game| {
        let copy = |i: &&StackItem| i.kind == bolt_core::StackKind::SpellCopy;
        g.items.iter().filter(copy).count()
    };
    while copies(g) < at.len() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => aim(left.next().expect("a target for each copy")),
        };
        act(g, a);
    }
    assert!(left.next().is_none());
    shot
}

const WITCH: &str = "Sedgemoor Witch"; // ward: pay 3 life
const FROGS: &str = "Punk Frogs"; // ward {3}
const MAHA: &str = "Maha, Its Feathers Night"; // ward: discard a card
const ULAMOG: &str = "Ulamog, the Defiler"; // ward: sacrifice two permanents

/// Whose ward seat 0 is asked to pay for.
fn ward_asked(g: &Game) -> &'static str {
    assert_eq!(g.pending, Pending::Decide(0));
    match g.decision {
        Some(Decision::PayWardLife { .. }) => WITCH,
        Some(Decision::PayWard { .. }) => FROGS,
        Some(Decision::PayWardDiscard { .. }) => MAHA,
        Some(Decision::PayWardSacrifice { .. }) => ULAMOG,
        _ => panic!("{:?}", g.decision),
    }
}

/// Everything resolves; seat 0 pays for the ward of `paid` only. The wards it was asked about.
fn pay_wards(g: &mut Game, paid: &[&str]) -> Vec<&'static str> {
    let mut asked = Vec::new();
    run(g, |g| {
        let who = ward_asked(g);
        if !asked.contains(&who) {
            asked.push(who);
        }
        if !paid.contains(&who) {
            return Action::No;
        }
        let pay = |a: &Action| *a != Action::No;
        g.legal_actions().into_iter().find(pay).expect("it can be paid")
    });
    asked
}

#[test]
fn the_ward_cards_used_here_are_supported() {
    for name in [WITCH, FROGS, MAHA, ULAMOG, "Grapeshot"] {
        supported(name);
    }
}

#[test]
fn each_ward_is_paid_for_its_own_copy() {
    for n in [2, 4] {
        for (a, b) in [
            (WITCH, FROGS),
            (FROGS, WITCH),
            (MAHA, ULAMOG),
            (ULAMOG, MAHA),
            (FROGS, MAHA),
            (ULAMOG, WITCH),
        ] {
            for paid in [vec![], vec![a], vec![b], vec![a, b]] {
                let mut g = multi(n);
                let q = far(&g);
                let (x, y) = (put(&mut g, q, a), put(&mut g, q, b));
                hand(&mut g, 0, "Plains");
                let shot = storm_at(&mut g, &[x, y]);
                let asked = pay_wards(&mut g, &paid);
                assert_eq!(asked.len(), 2, "{a}, {b}: {asked:?}");
                let hit = [x, y].map(|c| g.obj(c).damage == 1);
                let want = [a, b].map(|c| paid.contains(&c));
                assert_eq!(hit, want, "{n} seats, {a}, {b}, paid: {paid:?}");
                // The original isn't what either is about.
                assert_eq!(life(&g)[q], 40 - 6 - 1);
                assert_eq!(zone(&g, shot), Zone::Graveyard);
            }
        }
    }
}

#[test]
fn two_copies_at_one_warded_creature() {
    for n in [2, 4] {
        for first_paid in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            let frogs = put(&mut g, q, FROGS);
            storm_at(&mut g, &[frogs, frogs]);
            let mut asked = 0;
            run(&mut g, |g| {
                assert_eq!(ward_asked(g), FROGS);
                asked += 1;
                if (asked == 1) == first_paid {
                    Action::Yes
                } else {
                    Action::No
                }
            });
            assert_eq!((asked, g.obj(frogs).damage), (2, 1), "{n} seats");
            assert_eq!(life(&g)[q], 40 - 6 - 1);
        }
    }
}

/// One of the copies is countered in response: its ward has nothing left to ask for.
#[test]
fn ward_for_a_copy_thats_gone_leaves_the_other_alone() {
    for n in [2, 4] {
        for lower_gone in [false, true] {
            for pays in [false, true] {
                let mut g = multi(n);
                let q = far(&g);
                let (x, y) = (put(&mut g, q, WITCH), put(&mut g, q, FROGS));
                let shot = storm_at(&mut g, &[x, y]);
                let (gone, left, name) = if lower_gone { (x, y, FROGS) } else { (y, x, WITCH) };
                pass_to(&mut g, q);
                let counter = hand(&mut g, q, "Counterspell");
                announce(&mut g, Action::Cast(counter), |g| {
                    let Some(Decision::W3cPStackAbility { options, .. }) = &g.decision else {
                        return aim(shot);
                    };
                    let at = |c: ObjId| Chosen::Object(c, g.obj(c).zcc);
                    let k = options.iter().position(|&n| g.items[n].targets == [at(gone)]);
                    Action::Mode(k.expect("offered") as u8)
                });
                let paid = if pays { vec![name] } else { vec![] };
                assert_eq!(pay_wards(&mut g, &paid), [name], "asked about the other one only");
                assert_eq!((g.obj(gone).damage, g.obj(left).damage), (0, pays as i32));
                assert_eq!(life(&g)[q], 40 - 6 - 1);
            }
        }
    }
}

/// The original is countered in response: the copies move down, and each ward still finds its own.
#[test]
fn ward_finds_its_copy_after_the_original_is_gone() {
    for n in [2, 4] {
        for name in ["Counterspell", "Mindbreak Trap"] {
            for paid in [WITCH, FROGS] {
                let mut g = multi(n);
                let q = far(&g);
                let (x, y) = (put(&mut g, q, WITCH), put(&mut g, q, FROGS));
                let shot = storm_at(&mut g, &[x, y]);
                cast_at_one(&mut g, q, name, shot, false);
                assert_eq!(pay_wards(&mut g, &[paid]).len(), 2);
                let hit = (g.obj(x).damage, g.obj(y).damage);
                assert_eq!(hit, if paid == WITCH { (1, 0) } else { (0, 1) }, "{name}");
                assert_eq!(life(&g)[q], 40 - 6, "{name}: the original was stopped");
            }
        }
    }
}

/// Grapeshot itself is aimed at the warded creature: ward is about the spell, not about its storm
/// trigger, which waits above it.
#[test]
fn ward_counters_the_spell_not_its_storm_trigger() {
    for n in [2, 4] {
        for pays in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            let frogs = put(&mut g, q, FROGS);
            cast(&mut g, "Lightning Bolt", vec![seat(q)]);
            let shot = hand(&mut g, 0, "Grapeshot");
            announce(&mut g, Action::Cast(shot), prefer(vec![aim(frogs)]));
            let mut asked = 0;
            run(&mut g, |g| {
                if g.decision.is_none() {
                    return seat(q); // the storm copy
                }
                assert_eq!(ward_asked(g), FROGS);
                asked += 1;
                if pays {
                    Action::Yes
                } else {
                    Action::No
                }
            });
            assert_eq!(asked, 1);
            assert_eq!(g.obj(frogs).damage, pays as i32, "{n} seats");
            assert_eq!(life(&g)[q], 40 - 3 - 1, "the storm copy was made");
            assert_eq!(zone(&g, shot), Zone::Graveyard);
        }
    }
}
