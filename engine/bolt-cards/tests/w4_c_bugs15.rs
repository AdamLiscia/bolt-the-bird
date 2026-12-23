//! Push 4, lane bugs15: a spell cast with flashback is exiled whatever takes it off the stack
//! (CR 702.34a), and a copy of a spell that exiles itself leaves the original alone.
//! Helpers copied from tests/w4_c_small2.rs (core-w4-small2).
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{StackKind, MAX_SEATS};
use bolt_core::rng::Rng;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Outcome, Pending, Step, Target, Zone,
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

fn rad(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.t8.rad[p].0).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Passes priority until it's seat `q`'s, with something on the stack.
fn to_seat(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 50 && !g.items.is_empty(), "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// Seat 0 casts Commit on the spell `s` ("Put target spell or nonland permanent into its owner's
/// library second from the top.") and it resolves.
fn commit(g: &mut Game, s: ObjId) {
    respond(g, "Commit // Memory", s);
}

/// Seat 0 casts `name` on the spell `s`, and it resolves.
fn respond(g: &mut Game, name: &str, s: ObjId) {
    untap_basics(g);
    let c = hand(g, 0, name);
    to_seat(g, 0);
    act(g, Action::Cast(c));
    act(g, Action::Target(obj(s)));
    let mut guard = 0;
    while zone(g, c) == Zone::Stack {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

fn second_from_top(g: &Game, q: usize) -> Option<ObjId> {
    g.players[q].library.iter().rev().nth(1).copied()
}

/// Seat `q` casts Think Twice from their graveyard with flashback, on seat 0's turn.
fn flashback(g: &mut Game, q: usize) -> ObjId {
    let spell = graveyard(g, q, "Think Twice");
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
    act(g, Action::CastFlashback(spell));
    spell
}

/// Seat 0 casts Chemister's Insight with jump-start.
fn jump_start(g: &mut Game) -> ObjId {
    let spell = graveyard(g, 0, "Chemister's Insight");
    hand(g, 0, "Grizzly Bears");
    cast_another_way(g, spell);
    spell
}

/// Seat 0 casts `spell` the way that game/w3c_e.rs offers for it (X is 1), up to choosing its targets.
fn cast_another_way(g: &mut Game, spell: ObjId) {
    let way = g
        .legal_actions()
        .into_iter()
        .find(|a| format!("{a:?}").contains(&format!("{spell:?}")))
        .expect("a way to cast it is offered");
    act(g, way);
    let mut guard = 0;
    while zone(g, spell) != Zone::Stack || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let wanted = [Action::Cast(spell), Action::CastX(spell, 1)];
        let a = wanted.into_iter().find(|a| l.contains(a)).unwrap_or(l[0]);
        act(g, a);
    }
}

/// Seat 0 casts Think Twice with Torrential Gearhulk: "If that spell would be put into your graveyard,
/// exile it instead."
fn gearhulk(g: &mut Game) -> ObjId {
    let spell = graveyard(g, 0, "Think Twice");
    let hulk = hand(g, 0, "Torrential Gearhulk");
    act(g, Action::Cast(hulk));
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 50, "no window: {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    act(g, Action::Cast(spell));
    spell
}

/// CR 702.34a: "exile this card instead of putting it anywhere else any time it would leave the
/// stack".
#[test]
fn commit_exiles_a_spell_cast_with_flashback() {
    for (n, q) in [(2, 0), (2, 1), (4, 2)] {
        let mut g = multi(n);
        let library = g.players[q].library.clone();
        let spell = flashback(&mut g, q);
        commit(&mut g, spell);
        assert_eq!(zone(&g, spell), Zone::Exile);
        assert_eq!(
            g.players[q].library, library,
            "nothing went there, and nothing was drawn"
        );
        assert!(g.items.iter().all(|i| i.source != spell), "it left the stack");
    }
}

/// Jump-start says the same (CR 702.133a), and its casts are kept apart (game/w3c_e.rs).
#[test]
fn commit_exiles_a_spell_cast_with_jump_start() {
    let mut g = game2();
    let spell = jump_start(&mut g);
    commit(&mut g, spell);
    assert_eq!(zone(&g, spell), Zone::Exile);
}

/// Unchanged: a spell cast from hand, and one that is exiled only "if that spell would be put into your
/// graveyard" (Torrential Gearhulk), go into the library.
#[test]
fn commit_still_puts_other_spells_second_from_the_top() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        while g.pending != Pending::Priority(q) {
            act(&mut g, Action::PassPriority);
        }
        let spell = hand(&mut g, q, "Think Twice");
        act(&mut g, Action::Cast(spell));
        commit(&mut g, spell);
        assert_eq!(zone(&g, spell), Zone::Library);
        assert_eq!(second_from_top(&g, q), Some(spell));
    }
    let mut g = game2();
    let spell = gearhulk(&mut g);
    commit(&mut g, spell);
    assert_eq!(second_from_top(&g, 0), Some(spell));
}

/// `Effect::BounceSpellOrPermanent`.
#[test]
fn reprieve_exiles_a_spell_cast_with_flashback_or_jump_start() {
    for (n, q) in [(2, 0), (2, 1), (4, 2)] {
        let mut g = multi(n);
        let spell = flashback(&mut g, q);
        respond(&mut g, "Reprieve", spell);
        assert_eq!(zone(&g, spell), Zone::Exile);
        assert!(!g.players[q].hand.contains(&spell));
        assert_eq!(g.players[0].hand.len(), 1, "Reprieve drew a card");
        assert!(g.items.iter().all(|i| i.source != spell), "it left the stack");
    }
    let mut g = game2();
    let spell = jump_start(&mut g);
    respond(&mut g, "Reprieve", spell);
    assert_eq!(zone(&g, spell), Zone::Exile);
}

/// The copy resolves; the spell it copied is exiled instead of returned.
#[test]
fn narsets_reversal_copies_a_flashback_spell_and_exiles_it() {
    for (n, q) in [(2, 0), (2, 1), (4, 2)] {
        let mut g = multi(n);
        let spell = flashback(&mut g, q);
        respond(&mut g, "Narset's Reversal", spell);
        assert_eq!(zone(&g, spell), Zone::Exile);
        settle(&mut g);
        assert_eq!(zone(&g, spell), Zone::Exile);
        assert_eq!(g.players[0].hand.len(), 1, "only the copy drew a card");
        assert!(q == 0 || g.players[q].hand.is_empty());
    }
}

/// Unchanged: other spells, "would be put into your graveyard" ones too, and permanents go to the hand.
#[test]
fn bounce_still_returns_other_spells_and_permanents() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        while g.pending != Pending::Priority(q) {
            act(&mut g, Action::PassPriority);
        }
        let spell = hand(&mut g, q, "Think Twice");
        act(&mut g, Action::Cast(spell));
        respond(&mut g, "Reprieve", spell);
        assert_eq!(g.players[q].hand, vec![spell]);
    }
    let mut g = game2();
    let spell = gearhulk(&mut g);
    respond(&mut g, "Reprieve", spell);
    assert_eq!(zone(&g, spell), Zone::Hand);

    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    cast(&mut g, "Venser, Shaper Savant", pick(vec![obj(bear)]));
    assert_eq!(zone(&g, bear), Zone::Hand);
}

/// `GrowPcEffect::TuckSpell`. No card in the pool gives a creature or planeswalker spell flashback, so
/// the spell is marked here.
#[test]
fn subtlety_exiles_a_spell_cast_with_flashback_and_asks_nothing() {
    for (n, q) in [(2, 0), (2, 1), (4, 2)] {
        for marked in [true, false] {
            let mut g = multi(n);
            if q != 0 {
                turn_of(&mut g, 3 + q as u32, q);
            }
            let bear = hand(&mut g, q, "Grizzly Bears");
            act(&mut g, Action::Cast(bear));
            let item = g.items.iter_mut().find(|i| i.source == bear);
            item.expect("on the stack").flashback = marked;
            untap_basics(&mut g);
            let c = hand(&mut g, 0, "Subtlety");
            to_seat(&mut g, 0);
            let mut asked = false;
            cast_with(&mut g, c, |g| {
                asked |= matches!(g.decision, Some(Decision::Tuck { .. }));
                pick(vec![obj(bear)])(g)
            });
            assert_eq!(zone(&g, bear), if marked { Zone::Exile } else { Zone::Library });
            assert_eq!(asked, !marked, "top or bottom is only a choice for the library");
        }
    }
}

/// Seeds the game's coin so that the next flip is lost.
fn lose_next_flip(g: &mut Game) {
    let lost = |s: &u64| Rng::new(*s).below(2) == 1;
    g.w3cg_seed((0..1000).find(lost).expect("a seed"));
}

/// `W3cGEffect::ReturnTriggeringSpellToHand`.
#[test]
fn krark_exiles_a_spell_cast_with_flashback_or_jump_start_on_a_lost_flip() {
    for (n, q) in [(2, 0), (2, 1), (4, 2)] {
        let mut g = multi(n);
        put(&mut g, q, "Krark, the Thumbless");
        lose_next_flip(&mut g);
        let spell = flashback(&mut g, q);
        settle(&mut g);
        assert_eq!(zone(&g, spell), Zone::Exile);
        assert!(g.players[q].hand.is_empty(), "not returned, and it drew nothing");
    }
    let mut g = game2();
    put(&mut g, 0, "Krark, the Thumbless");
    lose_next_flip(&mut g);
    let spell = jump_start(&mut g);
    settle(&mut g);
    assert_eq!(zone(&g, spell), Zone::Exile);
    assert!(g.players[0].hand.is_empty(), "the Bears were the discard");

    // Unchanged: from hand, it goes back there.
    let mut g = game2();
    put(&mut g, 0, "Krark, the Thumbless");
    lose_next_flip(&mut g);
    let spell = cast(&mut g, "Think Twice", first);
    assert_eq!(g.players[0].hand, vec![spell]);
}

/// `Effect::ExileSourceSpell` on a copy: the copy ceases to exist (CR 704.5e), and the original stays
/// on the stack until it resolves.
#[test]
fn a_copy_of_wisdom_of_ages_leaves_the_original_on_the_stack() {
    for (n, q) in [(2, 0), (2, 1), (4, 2)] {
        let mut g = multi(n);
        if q != 0 {
            turn_of(&mut g, 3 + q as u32, q);
        }
        let mine = graveyard(&mut g, 0, "Lightning Bolt");
        let wisdom = hand(&mut g, q, "Wisdom of Ages");
        act(&mut g, Action::Cast(wisdom));
        respond(&mut g, "Twincast", wisdom);
        assert_eq!((copies(&g), g.items.len()), (1, 2));
        let mut guard = 0;
        while copies(&g) > 0 {
            guard += 1;
            assert!(guard < 50, "stuck at {:?}", g.pending);
            act(&mut g, Action::PassPriority);
        }
        // The copy, seat 0's, has resolved.
        assert_eq!(zone(&g, mine), Zone::Hand);
        assert_eq!(
            zone(&g, wisdom),
            Zone::Stack,
            "the original is still a spell on the stack"
        );
        assert_eq!(g.items.len(), 1);
        assert!(!g.exile.contains(&wisdom));
        // Then the original.
        let theirs = graveyard(&mut g, q, "Lightning Bolt");
        settle(&mut g);
        assert_eq!(zone(&g, theirs), Zone::Hand);
        assert_eq!(zone(&g, wisdom), Zone::Exile);
        let exiled = g.exile.iter().filter(|&&c| g.def_of(c).name == "Wisdom of Ages");
        assert_eq!(exiled.count(), 1, "the copy isn't there");
    }
}

/// While the original waits below its resolved copy, it can still be answered.
#[test]
fn the_original_can_be_returned_after_its_copy_resolved() {
    let mut g = game2();
    let wisdom = hand(&mut g, 0, "Wisdom of Ages");
    act(&mut g, Action::Cast(wisdom));
    respond(&mut g, "Twincast", wisdom);
    let mut guard = 0;
    while g.items.len() > 1 {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(&mut g, Action::PassPriority);
    }
    respond(&mut g, "Reprieve", wisdom);
    assert_eq!(zone(&g, wisdom), Zone::Hand);
    assert!(g.items.is_empty());
}

fn copies(g: &Game) -> usize {
    g.items.iter().filter(|i| i.kind == StackKind::SpellCopy).count()
}

/// Seat `q` casts `name` in their main phase, and seat 0 copies it with Twincast. The spell and its
/// copy, seat 0's, are on the stack. Choices are answered with `f`.
fn copied(g: &mut Game, q: usize, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let spell = hand(g, q, name);
    cast_and_copy(g, spell, Action::Cast(spell), f);
    assert_eq!(g.items.len(), 2);
    spell
}

/// `copied` for a `spell` that's cast with `how`.
fn cast_and_copy(g: &mut Game, spell: ObjId, how: Action, mut f: impl FnMut(&Game) -> Action) {
    act(g, how);
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = f(g);
        act(g, a);
    }
    respond(g, "Twincast", spell);
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = f(g);
        act(g, a);
    }
    assert_eq!(copies(g), 1);
}

/// The copy resolves, and nothing else, answering with `f`. The spell it copied must be untouched.
fn copy_resolves(g: &mut Game, spell: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let zcc = o(g, spell).zcc;
    let mut guard = 0;
    while copies(g) > 0 || !(matches!(g.pending, Pending::Priority(_)) || g.result.is_some()) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    assert_eq!(
        (zone(g, spell), o(g, spell).zcc),
        (Zone::Stack, zcc),
        "the original stays"
    );
    assert_eq!(g.items.iter().filter(|i| i.source == spell).count(), 1);
}

/// An `n`-seat game at seat `q`'s first main phase.
fn main_of(n: usize, q: usize) -> Game {
    let mut g = multi(n);
    if q != 0 {
        turn_of(&mut g, 3 + q as u32, q);
    }
    g
}

fn seventh_from_top(g: &Game, q: usize) -> Option<ObjId> {
    g.players[q].library.iter().rev().nth(6).copied()
}

const APPROACH: &str = "Approach of the Second Sun";

/// Ruling (2017-04-18): "A copy of a spell isn't cast, so it won't count as the first nor as the second
/// Approach of the Second Sun." Here the copy would be the second.
#[test]
fn a_copy_of_approach_does_not_win_but_the_second_one_cast_does() {
    for n in [2, 4] {
        let mut g = multi(n);
        cast(&mut g, APPROACH, first);
        assert_eq!(life(&g)[0], 47);
        untap_basics(&mut g);
        let second = copied(&mut g, 0, APPROACH, first);
        copy_resolves(&mut g, second, first);
        assert_eq!(g.result, None, "{n} seats: a copy isn't cast from a hand");
        assert_eq!(life(&g)[0], 54, "it still gains 7 life");
        let mut guard = 0;
        while g.result.is_none() {
            guard += 1;
            assert!(guard < 20, "stuck at {:?}", g.pending);
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.result, Some(Outcome::Winner(0)), "{n} seats: the original");
    }
}

/// The same ruling: the copy doesn't count as the first one either. And (2017-04-18) "you'll lift up the
/// top six cards without looking at them and place Approach of the Second Sun just under them": the
/// original goes there as it resolves, not as its copy does.
#[test]
fn a_copy_of_approach_is_not_the_first_one_cast_and_leaves_the_original() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = main_of(n, q);
        let theirs = copied(&mut g, q, APPROACH, first);
        copy_resolves(&mut g, theirs, first);
        assert_eq!((life(&g)[0], life(&g)[q]), (47, 40), "the copy's controller");
        settle(&mut g);
        assert_eq!(life(&g)[q], 47);
        assert_eq!(seventh_from_top(&g, q), Some(theirs));
        // Seat 0 has cast none so far.
        turn_of(&mut g, 3 + n as u32, 0);
        let mine = cast(&mut g, APPROACH, first);
        assert_eq!(g.result, None);
        assert_eq!(life(&g)[0], 54);
        assert_eq!(seventh_from_top(&g, 0), Some(mine));
    }
}

/// Ruling of Distortion Strike (2010-06-15): "Rebound will have no effect on copies of spells because
/// you don't cast them from your hand." CR 702.88a.
#[test]
fn a_copy_does_not_rebound_and_the_original_does() {
    for (n, q) in [(2, 0), (2, 1), (4, 2)] {
        let mut g = main_of(n, q);
        let bear = put(&mut g, q, "Grizzly Bears");
        let strike = copied(&mut g, q, "Distortion Strike", pick(vec![obj(bear)]));
        copy_resolves(&mut g, strike, pick(vec![obj(bear)]));
        assert_eq!(g.power(bear), 3);
        settle(&mut g);
        assert_eq!(g.power(bear), 4);
        assert_eq!(zone(&g, strike), Zone::Exile, "rebound");
        let turn = g.turn;
        advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(_)));
        assert_eq!(
            (g.turn, g.active),
            (turn + n as u32, q),
            "its caster's next upkeep"
        );
        assert_eq!(g.step, Step::Upkeep);
        assert!(can(&g, Action::Cast(strike)));
    }
}

/// "Exile Pair o' Dice Lost.": each of them, as it resolves.
#[test]
fn a_copy_of_pair_o_dice_lost_returns_cards_and_leaves_the_original() {
    for (n, q) in [(2, 0), (2, 1), (4, 2)] {
        let mut g = main_of(n, q);
        let mine = graveyard(&mut g, 0, "Opt");
        // Any roll is at least 2.
        let take = |c: ObjId| {
            move |g: &Game| {
                let l = g.legal_actions();
                let wanted = [Action::Pick(c), Action::No];
                wanted.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
            }
        };
        let pair = copied(&mut g, q, "Pair o' Dice Lost", first);
        copy_resolves(&mut g, pair, take(mine));
        assert_eq!(zone(&g, mine), Zone::Hand);
        let theirs = graveyard(&mut g, q, "Opt");
        run(&mut g, take(theirs));
        assert_eq!(zone(&g, theirs), Zone::Hand);
        assert_eq!(zone(&g, pair), Zone::Exile);
    }
}

const DRAGONS: &str = "Dragon's Approach";

/// Ruling (2021-04-16): "if Dragon's Approach is a copy, you can still exile it along with four cards
/// named Dragon's Approach from your graveyard to search for a Dragon card. The exiled copy will then
/// cease to exist."
#[test]
fn a_copy_of_dragons_approach_finds_a_dragon_and_leaves_the_original() {
    for (n, q) in [(2, 0), (2, 1), (4, 2)] {
        let mut g = main_of(n, q);
        let four: Vec<ObjId> = (0..4).map(|_| graveyard(&mut g, 0, DRAGONS)).collect();
        g.add_card(0, cid("Shivan Dragon"), Zone::Library);
        let spell = copied(&mut g, q, DRAGONS, first);
        copy_resolves(&mut g, spell, yes_or_first);
        assert_eq!(named(&g, 0, "Shivan Dragon").len(), 1);
        assert!(four.iter().all(|&c| zone(&g, c) == Zone::Exile));
        for s in 0..n {
            assert_eq!(life(&g)[s], if s == 0 { 40 } else { 37 }, "seat {s} of {n}");
        }
        // The original has no four cards left to exile, so it isn't exiled either.
        run(&mut g, yes_or_first);
        assert_eq!(zone(&g, spell), Zone::Graveyard);
    }
}

/// The copy doesn't need the original: here that is in its owner's hand by then.
#[test]
fn a_copy_of_dragons_approach_works_after_the_original_is_gone() {
    let mut g = game2();
    for _ in 0..4 {
        graveyard(&mut g, 0, DRAGONS);
    }
    let spell = copied(&mut g, 0, DRAGONS, first);
    respond(&mut g, "Reprieve", spell);
    assert_eq!((zone(&g, spell), copies(&g)), (Zone::Hand, 1));
    g.add_card(0, cid("Shivan Dragon"), Zone::Library); // now, so that Reprieve didn't draw it
    run(&mut g, yes_or_first);
    assert_eq!(named(&g, 0, "Shivan Dragon").len(), 1);
    assert_eq!(zone(&g, spell), Zone::Hand);
}

/// Unchanged: declining exiles nothing, for a copy too.
#[test]
fn a_copy_of_dragons_approach_may_exile_nothing() {
    let mut g = game2();
    let four: Vec<ObjId> = (0..4).map(|_| graveyard(&mut g, 0, DRAGONS)).collect();
    let spell = copied(&mut g, 0, DRAGONS, first);
    copy_resolves(&mut g, spell, no_or_first);
    assert!(four.iter().all(|&c| zone(&g, c) == Zone::Graveyard));
    // The original then does it, and is exiled with them.
    g.add_card(0, cid("Shivan Dragon"), Zone::Library);
    run(&mut g, yes_or_first);
    assert_eq!(named(&g, 0, "Shivan Dragon").len(), 1);
    assert!(four.iter().all(|&c| zone(&g, c) == Zone::Exile));
    assert_eq!(zone(&g, spell), Zone::Exile);
}

/// Remand's ruling (2021-03-19): "If you target a card that was cast with flashback with Remand, the card
/// will still be exiled." Jump-start says the same (CR 702.133a).
#[test]
fn remand_exiles_a_spell_cast_with_any_flashback_or_jump_start() {
    for (n, q) in [(2, 0), (2, 1), (4, 2)] {
        let mut g = multi(n);
        let spell = flashback(&mut g, q);
        respond(&mut g, "Remand", spell);
        assert_eq!(zone(&g, spell), Zone::Exile);
        assert_eq!(g.players[0].hand.len(), 1, "Remand drew a card");
    }
    let mut g = game2();
    let spell = jump_start(&mut g);
    respond(&mut g, "Remand", spell);
    assert_eq!(zone(&g, spell), Zone::Exile);
    // Devil's Play: its flashback has an X, so game/w3c_e.rs handles it.
    let mut g = game2();
    let spell = graveyard(&mut g, 0, "Devil's Play");
    cast_another_way(&mut g, spell);
    respond(&mut g, "Remand", spell);
    assert_eq!(zone(&g, spell), Zone::Exile);
    assert_eq!(life(&g), vec![40, 40]);
}

/// Unchanged: other spells are returned, "would be put into your graveyard" ones too.
#[test]
fn remand_still_returns_other_spells() {
    for (n, q) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        while g.pending != Pending::Priority(q) {
            act(&mut g, Action::PassPriority);
        }
        let spell = hand(&mut g, q, "Think Twice");
        act(&mut g, Action::Cast(spell));
        respond(&mut g, "Remand", spell);
        assert_eq!(g.players[q].hand, vec![spell]);
    }
    let mut g = game2();
    let spell = gearhulk(&mut g);
    respond(&mut g, "Remand", spell);
    assert_eq!(zone(&g, spell), Zone::Hand);
}

// ---- What a copy doesn't take from the spell it copies: how that was cast, and with what mana ----
//
// Ruling of Bring to Light and Painful Truths (2015-08-25): "If a spell with a converge ability is
// copied, no mana was spent to cast the copy, so the number of colors of mana spent to cast the spell
// will be zero. The number of colors spent to cast the original spell is not copied."

const SEATS: [(usize, usize); 3] = [(2, 0), (2, 1), (4, 2)];

/// Of seat `q`'s lands, only these can be tapped for mana.
fn only_lands(g: &mut Game, q: usize, names: &[&str]) {
    let lands: Vec<ObjId> = g.permanents(q).filter(|&x| g.types_of(x).land).collect();
    for &x in &lands {
        g.objects[x.0 as usize].tapped = true;
    }
    for name in names {
        let x = lands
            .iter()
            .copied()
            .find(|&x| g.obj(x).tapped && g.def_of(x).name == *name)
            .expect("one more of these");
        g.objects[x.0 as usize].tapped = false;
    }
}

fn hand_len(g: &Game, q: usize) -> usize {
    g.players[q].hand.len()
}

/// The first of `want` that's legal now, else the first legal action.
fn prefer(g: &Game, want: &[Action]) -> Action {
    let l = g.legal_actions();
    want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
}

#[test]
fn a_copy_of_painful_truths_draws_nothing() {
    for (n, q) in SEATS {
        let mut g = main_of(n, q);
        only_lands(&mut g, q, &["Swamp", "Island", "Mountain"]);
        let truths = copied(&mut g, q, "Painful Truths", first);
        let (h0, hq) = (hand_len(&g, 0), hand_len(&g, q));
        copy_resolves(&mut g, truths, first);
        assert_eq!(hand_len(&g, 0), h0, "no colors");
        assert!(life(&g).iter().all(|&l| l == 40));
        settle(&mut g);
        assert_eq!((hand_len(&g, q), life(&g)[q]), (hq + 3, 37), "three colors");
    }
}

#[test]
fn a_copy_of_bring_to_light_finds_only_mana_value_zero() {
    for (n, q) in SEATS {
        let mut g = main_of(n, q);
        only_lands(&mut g, q, &["Plains", "Island", "Swamp", "Mountain", "Forest"]);
        let light = copied(&mut g, q, "Bring to Light", first);
        for p in [0, q] {
            g.add_card(p, cid("Ornithopter"), Zone::Library);
            g.add_card(p, cid("Grizzly Bears"), Zone::Library);
        }
        // The mana values offered by each search; nothing is taken.
        let mut offered: Vec<Vec<u32>> = Vec::new();
        let mut look = |g: &Game| {
            if matches!(g.decision, Some(Decision::Search { .. })) {
                let found = g.legal_actions().into_iter().filter_map(|a| match a {
                    Action::Pick(c) => Some(g.def_of(c).cost.mana_value()),
                    _ => None,
                });
                let mut found: Vec<u32> = found.collect();
                found.sort();
                found.dedup();
                offered.push(found);
            }
            prefer(g, &[Action::No])
        };
        copy_resolves(&mut g, light, &mut look);
        run(&mut g, &mut look);
        assert_eq!(offered, vec![vec![0], vec![0, 2]], "{n} seats, seat {q}");
    }
}

/// Ruling (2020-04-17): "If an effect copies the Mythos spell, no mana was spent to cast the copy, so the
/// copy won't receive the bonus."
#[test]
fn with_a_copy_of_mythos_of_snapdax_each_player_chooses() {
    fn creatures(g: &mut Game) {
        for p in 0..g.n_players() {
            put(g, p, "Grizzly Bears");
            put(g, p, "Savannah Lions");
        }
    }
    for (n, q) in SEATS {
        let mut g = main_of(n, q);
        only_lands(&mut g, q, &["Plains", "Plains", "Swamp", "Mountain"]);
        // Who chose, and whose permanent.
        let mut asked: Vec<(usize, usize)> = Vec::new();
        let mut note = |g: &Game| {
            if let Pending::Decide(p) = g.pending {
                match g.decision {
                    Some(Decision::KeepNonlandOfType { .. }) => asked.push((p, p)),
                    Some(Decision::KeepNonlandOfTypeFor { owner, .. }) => asked.push((p, owner)),
                    _ => {}
                }
            }
            first(g)
        };
        creatures(&mut g);
        let mythos = copied(&mut g, q, "Mythos of Snapdax", &mut note);
        copy_resolves(&mut g, mythos, &mut note);
        creatures(&mut g);
        run(&mut g, &mut note);
        // In turn order from the active player.
        let own = (0..n).map(|i| ((q + i) % n, (q + i) % n));
        let all = (0..n).map(|i| (q, (q + i) % n));
        assert_eq!(asked, own.chain(all).collect::<Vec<_>>());
    }
}

/// Ruling (2023-07-28): "If you copy a spell that has an adamant ability, no mana was spent to cast the
/// copy at all, so that ability won't apply."
#[test]
fn a_copy_of_desecrate_reality_returns_nothing() {
    for (n, q) in SEATS {
        let mut g = main_of(n, q);
        for _ in 0..7 {
            put(&mut g, q, "Wastes");
        }
        only_lands(&mut g, q, &["Wastes"; 7]);
        // No targets ("up to one"), so that they can't stop the copy.
        let none = |g: &Game| prefer(g, &[Action::No]);
        let reality = copied(&mut g, q, "Desecrate Reality", none);
        let mine = graveyard(&mut g, 0, "Llanowar Elves");
        copy_resolves(&mut g, reality, |g| prefer(g, &[Action::Pick(mine), Action::No]));
        assert_eq!(zone(&g, mine), Zone::Graveyard);
        let theirs = graveyard(&mut g, q, "Llanowar Elves");
        run(&mut g, |g| prefer(g, &[Action::Pick(theirs), Action::No]));
        assert_eq!(zone(&g, theirs), Zone::Battlefield, "seven colorless mana");
        assert_eq!(zone(&g, mine), Zone::Graveyard);
    }
}

#[test]
fn a_copy_of_wurmquake_makes_a_0_0_wurm() {
    fn wurms(g: &Game, p: usize) -> Vec<(i32, i32)> {
        g.permanents(p)
            .filter(|&x| g.is_token(x))
            .map(|x| (g.power(x), g.toughness(x)))
            .collect()
    }
    for (n, q) in SEATS {
        let mut g = main_of(n, q);
        let quake = copied(&mut g, q, "Wurmquake", first);
        copy_resolves(&mut g, quake, first);
        assert!(
            wurms(&g, 0).is_empty(),
            "no mana was spent, so it's gone (CR 704.5f)"
        );
        settle(&mut g);
        assert_eq!(wurms(&g, q), vec![(6, 6)]);
    }
}

/// CR 707.10: "a copy of a spell isn't cast", so not from a hand either.
#[test]
fn a_copy_of_transpose_makes_no_wizard() {
    for (n, q) in SEATS {
        let mut g = main_of(n, q);
        let transpose = copied(&mut g, q, "Transpose", first);
        copy_resolves(&mut g, transpose, first);
        assert_eq!(life(&g)[0], 39, "it did resolve");
        assert!(tokens(&g, 0, "Wizard").is_empty());
        settle(&mut g);
        assert_eq!(tokens(&g, q, "Wizard").len(), 1);
    }
}

/// CR 707.10: nor from exile.
#[test]
fn a_copy_of_a_foretold_delayed_blast_fireball_deals_two() {
    for (n, q) in SEATS {
        let mut g = main_of(n, q);
        let fire = hand(&mut g, q, "Delayed Blast Fireball");
        act(&mut g, Action::Activate(fire, 0));
        settle(&mut g);
        assert_eq!(zone(&g, fire), Zone::Exile);
        turn_of(&mut g, (3 + q + n) as u32, q);
        cast_and_copy(&mut g, fire, Action::Cast(fire), first);
        copy_resolves(&mut g, fire, first);
        let mut left: Vec<i32> = (0..n).map(|p| if p == 0 { 40 } else { 38 }).collect();
        assert_eq!(life(&g), left);
        settle(&mut g);
        for (p, l) in left.iter_mut().enumerate() {
            *l -= if p == q { 0 } else { 5 };
        }
        assert_eq!(life(&g), left);
    }
}

/// CR 707.10: nor from a graveyard. Four cards ask for that.
#[test]
fn a_copy_of_ignite_the_future_does_not_play_for_free() {
    fn top(g: &Game, p: usize) -> ObjId {
        *g.players[p].library.last().expect("a card")
    }
    for (n, q) in SEATS {
        let mut g = main_of(n, q);
        let ignite = graveyard(&mut g, q, "Ignite the Future");
        cast_and_copy(&mut g, ignite, Action::CastFlashback(ignite), first);
        let mine = top(&g, 0);
        copy_resolves(&mut g, ignite, first);
        assert_eq!(zone(&g, mine), Zone::Exile);
        assert!(o(&g, mine).playable.is_some_and(|w| w.0 == 0));
        assert!(!o(&g, mine).cast_free);
        let theirs = top(&g, q);
        settle(&mut g);
        assert_eq!(zone(&g, theirs), Zone::Exile);
        assert!(o(&g, theirs).cast_free);
    }
}

#[test]
fn a_copy_of_plunder_the_trollshaws_draws_one() {
    for (n, q) in SEATS {
        let mut g = main_of(n, q);
        let plunder = graveyard(&mut g, q, "Plunder the Trollshaws");
        cast_and_copy(&mut g, plunder, Action::CastFlashback(plunder), first);
        let before = hand_len(&g, 0);
        copy_resolves(&mut g, plunder, first);
        assert_eq!(hand_len(&g, 0), before + 1);
        let before = hand_len(&g, q);
        settle(&mut g);
        assert_eq!(hand_len(&g, q), before + 2);
    }
}

#[test]
fn a_copy_of_increasing_devotion_makes_five() {
    for (n, q) in SEATS {
        let mut g = main_of(n, q);
        let devotion = graveyard(&mut g, q, "Increasing Devotion");
        cast_and_copy(&mut g, devotion, Action::CastFlashback(devotion), first);
        copy_resolves(&mut g, devotion, first);
        assert_eq!(tokens(&g, 0, "Human").len(), 5);
        settle(&mut g);
        assert_eq!(tokens(&g, q, "Human").len(), if q == 0 { 15 } else { 10 });
    }
}

/// Seat 0's own, because it only copies "target instant or sorcery spell you control".
#[test]
fn a_copy_of_increasing_vengeance_copies_once() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(1)));
        // `No` keeps a copy's target.
        let want = [
            Action::Target(obj(bolt)),
            Action::Target(Target::Player(1)),
            Action::No,
        ];
        let vengeance = graveyard(&mut g, 0, "Increasing Vengeance");
        let how = Action::CastFlashback(vengeance);
        cast_and_copy(&mut g, vengeance, how, |g| prefer(g, &want));
        copy_resolves(&mut g, vengeance, |g| prefer(g, &want));
        assert_eq!(life(&g)[1], 37, "one copy of the Bolt");
        run(&mut g, |g| prefer(g, &want));
        assert_eq!(life(&g)[1], 28, "two more, and the Bolt itself");
    }
}

/// "... those that share a creature type with a creature that convoked this spell": the original still
/// knows them after its copy has resolved. The creature that shows it entered after the copy.
#[test]
fn a_copy_of_everything_comes_to_dust_does_not_erase_the_originals_convokers() {
    for (n, q) in SEATS {
        let mut g = main_of(n, q);
        for _ in 0..7 {
            put(&mut g, q, "Grizzly Bears");
        }
        only_lands(&mut g, q, &["Plains", "Plains", "Plains"]);
        let dust = copied(&mut g, q, "Everything Comes to Dust", first);
        copy_resolves(&mut g, dust, first);
        let bear = put(&mut g, 1, "Grizzly Bears");
        let maw = put(&mut g, 1, "Colossal Dreadmaw");
        settle(&mut g);
        assert_eq!(zone(&g, bear), Zone::Battlefield, "a Bear convoked it");
        assert_eq!(zone(&g, maw), Zone::Exile);
    }
}

/// CR 707.10: "If an effect of the copy refers to objects used to pay its costs, it uses the objects
/// used to pay the costs of the original spell or ability."
#[test]
fn a_copy_of_lethal_scheme_makes_the_originals_convokers_connive() {
    for (n, q) in SEATS {
        let mut g = main_of(n, q);
        let victim = put(&mut g, (q + 1) % n, "Llanowar Elves");
        let (a, b) = (put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Grizzly Bears"));
        only_lands(&mut g, q, &["Swamp", "Swamp"]);
        let (x, y) = (hand(&mut g, q, "Shock"), hand(&mut g, q, "Shock"));
        let at_victim = |g: &Game| prefer(g, &[Action::Target(obj(victim)), Action::No]);
        let scheme = copied(&mut g, q, "Lethal Scheme", at_victim);
        assert!(o(&g, a).tapped && o(&g, b).tapped, "they convoked it");
        let late = put(&mut g, q, "Grizzly Bears"); // didn't convoke it
        copy_resolves(&mut g, scheme, |g| prefer(g, &[Action::Pick(x), Action::Pick(y)]));
        assert_eq!(zone(&g, victim), Zone::Graveyard);
        assert_eq!([x, y].map(|c| zone(&g, c)), [Zone::Graveyard; 2]);
        assert_eq!([a, b, late].map(|c| o(&g, c).counters), [1, 1, 0]);
        settle(&mut g); // the original's target is gone
        assert_eq!([a, b, late].map(|c| o(&g, c).counters), [1, 1, 0]);
    }
}

/// CR 707.10: "If an effect of the copy refers to objects used to pay its costs, it uses the objects
/// used to pay the costs of the original spell or ability."
#[test]
fn a_copy_of_everything_comes_to_dust_spares_the_kin_of_the_originals_convokers() {
    for (n, q) in SEATS {
        let mut g = main_of(n, q);
        let bears: Vec<ObjId> = (0..7).map(|_| put(&mut g, q, "Grizzly Bears")).collect();
        only_lands(&mut g, q, &["Plains", "Plains", "Plains"]);
        let dust = copied(&mut g, q, "Everything Comes to Dust", first);
        let other = (q + 1) % n;
        let kin = put(&mut g, other, "Grizzly Bears");
        let maw = put(&mut g, other, "Colossal Dreadmaw");
        copy_resolves(&mut g, dust, first);
        assert!(bears.iter().all(|&c| zone(&g, c) == Zone::Battlefield));
        assert_eq!(zone(&g, kin), Zone::Battlefield, "a Bear, as those that convoked");
        assert_eq!(zone(&g, maw), Zone::Exile);
    }
}
