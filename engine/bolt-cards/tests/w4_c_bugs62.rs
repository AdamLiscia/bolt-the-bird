//! Push 4 core, lane bugs62: a trigger on the stack stays the ability it was, though its source has turned
//! to its other face or become a copy of something else; an ability transforms its source only if that hasn't
//! transformed since; and a target that is one of two identical abilities is that one
//! (bolt-core/src/game/w4c_bugs62.rs).
//! Helpers copied from w4_c_bugs52.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::effect::{Ability, Effect, EmblemKind, When, Who};
use bolt_core::game::MAX_SEATS;
use bolt_core::game::{Chosen, StackItem, StackKind};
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
    game_seeded(n, k, 7)
}

fn game_seeded(n: usize, k: usize, seed: u64) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, seed, 0);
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

// ---- this lane's tests ----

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

fn library_len(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn which(g: &Game) -> Option<usize> {
    match &g.decision {
        Some(Decision::W3cPStackAbility { options, .. }) => Some(options.len()),
        _ => None,
    }
}

/// Answers with `f` (passing priority) until `done`.
fn run_until(g: &mut Game, mut f: impl FnMut(&Game) -> Action, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Seat 0 casts `clone` as a copy of `of`, and gets priority with it on the battlefield: its own
/// triggers are on the stack.
fn copying(g: &mut Game, clone: &str, of: ObjId, want: Vec<Action>) -> ObjId {
    supported(clone);
    let copy = hand(g, 0, clone);
    let mut w = vec![Action::Pick(of)];
    w.extend(want);
    let mut f = prefer(w);
    act(g, Action::Cast(copy));
    let mut guard = 0;
    while zone(g, copy) != Zone::Battlefield || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    assert_eq!(g.def_of(copy).name, g.def_of(of).name);
    copy
}

/// The top of the stack is a trigger of `x`'s, and seat 0 has priority.
fn on_top(g: &Game, x: ObjId) -> bool {
    let top = g.items.last();
    g.pending == Pending::Priority(0)
        && top.is_some_and(|i| i.source == x && matches!(i.kind, StackKind::Trigger(_)))
}

/// Seat 0 casts `spell` at `at` in response, and it alone resolves.
fn respond(g: &mut Game, spell: &str, at: ObjId) {
    supported(spell);
    let c = hand(g, 0, spell);
    act(g, Action::Cast(c));
    act(g, aim(at));
    run_until(g, first, |g| {
        zone(g, c) == Zone::Graveyard && g.pending == Pending::Priority(0)
    });
}

fn token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let def = g.defs.iter().position(|d| d.token && d.name == name);
    g.add_card(
        p,
        def.unwrap_or_else(|| panic!("no {name} token")),
        Zone::Battlefield,
    )
}

// ---- a trigger is the ability it was as it triggered (CR 113.7a) ----

/// Elvish Visionary's "draw a card" is on the stack as it becomes a copy of a creature with no abilities.
#[test]
fn a_trigger_resolves_though_its_source_became_a_vanilla_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let bears = put(&mut g, q, "Grizzly Bears");
        let elf = hand(&mut g, 0, "Elvish Visionary");
        act(&mut g, Action::Cast(elf));
        run_until(&mut g, first, |g| on_top(g, elf));
        respond(&mut g, "Mirrorweave", bears);
        assert_eq!(g.def_of(elf).name, "Grizzly Bears");
        assert!(on_top(&g, elf));
        let cards = hand_len(&g, 0);
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), cards + 1);
    }
}

/// The creature it became has a trigger in the same place: "you draw a card and you lose 1 life".
#[test]
fn a_trigger_isnt_the_one_its_source_has_now() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let rager = put(&mut g, q, "Phyrexian Rager");
        let elf = hand(&mut g, 0, "Elvish Visionary");
        act(&mut g, Action::Cast(elf));
        run_until(&mut g, first, |g| on_top(g, elf));
        respond(&mut g, "Mirrorweave", rager);
        assert_eq!(g.def_of(elf).name, "Phyrexian Rager");
        let cards = hand_len(&g, 0);
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), cards + 1);
        assert_eq!(life(&g)[0], 40);
    }
}

/// Soul Warden was Guide of Souls for a turn, and triggered as that. On its next turn it's itself again.
#[test]
fn a_former_copys_own_trigger_is_its_own_again() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let guide = put(&mut g, q, "Guide of Souls");
        let warden = put(&mut g, 0, "Soul Warden");
        cast(&mut g, "Mirrorweave", vec![aim(guide)]);
        assert_eq!(g.def_of(warden).name, "Guide of Souls");
        cast(&mut g, "Grizzly Bears", vec![]);
        assert_eq!((g.players[0].energy, life(&g)[0]), (1, 41));
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(g.def_of(warden).name, "Soul Warden");
        cast(&mut g, "Grizzly Bears", vec![]);
        assert_eq!((g.players[0].energy, life(&g)[0]), (1, 42), "only the life");
    }
}

/// "Whenever you attack, you may pay {E}{E}{E}. When you do, ...": the second trigger is Guide of Souls's too.
#[test]
fn what_the_trigger_makes_happen_is_its_own_too() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let guide = put(&mut g, 0, "Guide of Souls");
        g.players[0].energy = 3;
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        let attack = if g.multi_combat {
            Action::AttackPlayer(guide, 2)
        } else {
            Action::Attack(guide)
        };
        act(&mut g, attack);
        act(&mut g, Action::FinishAttacks);
        assert!(on_top(&g, guide));
        respond(&mut g, "Mirrorweave", bears);
        assert_eq!(g.def_of(guide).name, "Grizzly Bears");
        run(&mut g, prefer(vec![Action::Yes, aim(guide)]));
        assert_eq!(g.players[0].energy, 0);
        assert_eq!(g.obj(guide).counters, 2);
    }
}

/// Rona's back face: "Whenever a source deals damage to Rona, that source's controller exiles a card from
/// their hand at random." She dies in response, and is Rona, Herald of Invasion in the graveyard.
#[test]
fn a_back_faces_trigger_resolves_though_it_has_left() {
    let name = "Rona, Herald of Invasion // Rona, Tolarian Obliterator";
    supported(name);
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let rona = put(&mut g, 0, name);
        act(&mut g, Action::Activate(rona, 1));
        settle(&mut g);
        assert!(g.obj(rona).transformed);
        hand(&mut g, q, "Grizzly Bears");
        let bolt = hand(&mut g, q, "Lightning Bolt");
        pass_to(&mut g, q);
        act(&mut g, Action::Cast(bolt));
        act(&mut g, aim(rona));
        run_until(&mut g, first, |g| on_top(g, rona));
        respond(&mut g, "Murder", rona);
        assert_eq!(zone(&g, rona), Zone::Graveyard);
        assert!(!g.obj(rona).transformed);
        let cards = [hand_len(&g, q), g.exile.len()];
        run(&mut g, no_or_first);
        assert_eq!([hand_len(&g, q), g.exile.len()], [cards[0] - 1, cards[1] + 1]);
    }
}

/// Two Clues sacrificed: both triggers say "transform this creature". The second isn't the back face's
/// "+1/+1", and doesn't turn it over again.
#[test]
fn daring_sleuths_second_trigger_does_nothing() {
    let name = "Daring Sleuth // Bearer of Overwhelming Truths";
    supported(name);
    for n in [2, 4] {
        let mut g = multi(n);
        let sleuth = put(&mut g, 0, name);
        let clues = [token(&mut g, 0, "Clue"), token(&mut g, 0, "Clue")];
        for c in clues {
            act(&mut g, Action::Activate(c, 0));
        }
        assert_eq!(g.items.iter().filter(|i| i.source == sleuth).count(), 2);
        settle(&mut g);
        assert!(g.obj(sleuth).transformed);
        assert_eq!((g.power(sleuth), g.toughness(sleuth)), (3, 2));
    }
}

// ---- CR 701.27g: "the permanent does so only if it hasn't transformed or converted since the ability was
// put onto the stack" ----

/// Docent of Perfection, two spells cast before either trigger resolves, three Wizards.
#[test]
fn docents_second_trigger_leaves_it_transformed() {
    let name = "Docent of Perfection // Final Iteration";
    supported(name);
    for n in [2, 4] {
        let mut g = multi(n);
        let docent = put(&mut g, 0, name);
        for _ in 0..3 {
            token(&mut g, 0, "Human Wizard");
        }
        let opts = [hand(&mut g, 0, "Opt"), hand(&mut g, 0, "Opt")];
        for c in opts {
            act(&mut g, Action::Cast(c));
        }
        assert_eq!(g.items.iter().filter(|i| i.source == docent).count(), 2);
        settle(&mut g);
        assert!(g.obj(docent).transformed);
        assert_eq!(tokens(&g, 0, "Human Wizard").len(), 5);
        cast(&mut g, "Opt", vec![]);
        assert!(g.obj(docent).transformed);
        assert_eq!(tokens(&g, 0, "Human Wizard").len(), 6);
    }
}

/// An activated one: Bloodline Keeper's "{B}: Transform this creature", twice.
#[test]
fn bloodline_keeper_turned_twice_in_response_turns_once() {
    let name = "Bloodline Keeper // Lord of Lineage";
    supported(name);
    for n in [2, 4] {
        let mut g = multi(n);
        let keeper = put(&mut g, 0, name);
        for _ in 0..4 {
            put(&mut g, 0, "Bloodghast");
        }
        act(&mut g, Action::Activate(keeper, 1));
        act(&mut g, Action::Activate(keeper, 1));
        settle(&mut g);
        assert_eq!(g.def_of(keeper).name, "Lord of Lineage");
    }
}

/// Brigid's trigger copied: the copy turns her, the trigger itself doesn't turn her back.
#[test]
fn a_copied_transform_trigger_turns_once() {
    let name = "Brigid, Clachan's Heart // Brigid, Doun's Mind";
    supported(name);
    supported("Strionic Resonator");
    for n in [2, 4] {
        let mut g = multi(n);
        let brigid = put(&mut g, 0, name);
        let resonator = put(&mut g, 0, "Strionic Resonator");
        advance(&mut g, |g| g.turn == 3 + n as u32 && on_top(g, brigid));
        act(&mut g, Action::Activate(resonator, 0));
        act(&mut g, aim(brigid));
        run(&mut g, yes_or_first);
        assert_eq!(g.def_of(brigid).name, "Brigid, Doun's Mind");
        assert!(tokens(&g, 0, "Kithkin").is_empty(), "she never turned back");
    }
}

/// Turned, and later turned again: each ability went on the stack after the last time.
#[test]
fn a_later_ability_turns_it_again() {
    let name = "Brigid, Clachan's Heart // Brigid, Doun's Mind";
    for n in [2, 4] {
        let mut g = multi(n);
        let brigid = put(&mut g, 0, name);
        let back = |g: &Game| g.obj(brigid).transformed;
        for (k, turned) in [(1, true), (2, false)] {
            advance(&mut g, |g| g.turn == 3 + k * n as u32 && on_top(g, brigid));
            run(&mut g, yes_or_first);
            assert_eq!(back(&g), turned);
        }
        assert_eq!(tokens(&g, 0, "Kithkin").len(), 1);
    }
}

// ---- one of two identical abilities ----

/// The far seat's Furnace Whelp ("{R}: This creature gets +1/+0"), activated twice, and seat 0's first
/// Stifle on it: the two are the same choice still.
fn twins(n: usize) -> (Game, ObjId) {
    supported("Furnace Whelp");
    supported("Stifle");
    let mut g = multi(n);
    let q = far(&g);
    let whelp = put(&mut g, q, "Furnace Whelp");
    pass_to(&mut g, q);
    act(&mut g, Action::Activate(whelp, 0));
    act(&mut g, Action::Activate(whelp, 0));
    pass_to(&mut g, 0);
    stifle(&mut g, whelp);
    assert_eq!(which(&g), None);
    (g, whelp)
}

fn stifle(g: &mut Game, at: ObjId) {
    let c = hand(g, 0, "Stifle");
    act(g, Action::Cast(c));
    act(g, aim(at));
}

#[test]
fn one_stifle_counters_one_of_two() {
    for n in [2, 4] {
        let (mut g, whelp) = twins(n);
        settle(&mut g);
        assert_eq!(g.power(whelp), 3);
    }
}

/// A second Stifle can be for the other one or the same one. Its target gone, the first does nothing
/// (CR 608.2b), and the other ability resolves.
#[test]
fn two_stifles_on_two_identical_abilities() {
    for n in [2, 4] {
        for (pick, power) in [(0, 3), (1, 2)] {
            let (mut g, whelp) = twins(n);
            stifle(&mut g, whelp);
            assert_eq!(which(&g), Some(2));
            act(&mut g, Action::Mode(pick));
            settle(&mut g);
            assert_eq!(g.power(whelp), power, "pick {pick}");
        }
    }
}

/// Stifle turned by Deflecting Swat on an ability above it, which resolves first: the identical one below
/// isn't its target.
#[test]
fn a_stifle_whose_target_has_resolved_does_nothing() {
    supported("Deflecting Swat");
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let whelp = put(&mut g, q, "Furnace Whelp");
        pass_to(&mut g, q);
        act(&mut g, Action::Activate(whelp, 0));
        pass_to(&mut g, 0);
        stifle(&mut g, whelp);
        let stifle = g.items.last().unwrap().source;
        pass_to(&mut g, q);
        act(&mut g, Action::Activate(whelp, 0));
        let swat = hand(&mut g, q, "Deflecting Swat");
        act(&mut g, Action::Cast(swat));
        act(&mut g, aim(stifle));
        run_until(&mut g, first, |g| {
            matches!(g.decision, Some(Decision::ChooseNewTarget { .. }))
        });
        act(&mut g, aim(whelp));
        settle(&mut g);
        assert_eq!(g.power(whelp), 4, "both resolved");
    }
}
