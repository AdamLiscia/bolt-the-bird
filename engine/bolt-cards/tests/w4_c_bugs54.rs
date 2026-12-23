//! Push 4 core, lane bugs54: what becomes a target after a spell was cast (bolt-core/src/game/w4c_bugs54.rs).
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

// ---- from lane bugs40's tests ----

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

// ---- lane bugs54's tests ----

#[test]
fn the_cards_used_here_are_supported() {
    for name in [
        WITCH,
        FROGS,
        MAHA,
        "Bolt Bend",
        "Deflecting Swat",
        "Hex",
        "Goblin Sharpshooter",
        "Spellskite",
        "Kira, Great Glass-Spinner",
        "Grapeshot",
        "Super Combo",
        "Taigam, Master Opportunist",
        "Vibrant Outburst",
        "Surrak, Elusive Hunter",
        "Confusion in the Ranks",
        "Terror of the Peaks",
        "Hardbristle Bandit",
        "Siren Stormtamer",
        "Faerie Artisans",
    ] {
        supported(name);
    }
}

// ---- 1. a changed target becomes a target ----

/// Seat 0's Lightning Bolt aimed at `at`, on the stack.
fn bolt_at(g: &mut Game, at: Action) -> ObjId {
    pass_to(g, 0);
    let bolt = hand(g, 0, "Lightning Bolt");
    announce(g, Action::Cast(bolt), prefer(vec![at]));
    bolt
}

/// Everything resolves. New targets are chosen from `new` (else kept), and seat 0 pays for the ward of
/// `paid` only. The wards it was asked about, in order.
fn retarget_and_pay(g: &mut Game, new: &[ObjId], paid: &[&str]) -> Vec<&'static str> {
    let mut asked = Vec::new();
    run(g, |g| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::ChooseNewTarget { .. })) {
            let to = new.iter().map(|&x| aim(x)).find(|a| l.contains(a));
            return to.unwrap_or(Action::No);
        }
        let who = ward_asked(g);
        asked.push(who);
        if paid.contains(&who) {
            l.into_iter().find(|a| *a != Action::No).expect("it can be paid")
        } else {
            Action::No
        }
    });
    asked
}

#[test]
fn a_spell_turned_on_a_warded_creature_has_ward_to_pay() {
    for n in [2, 4] {
        for name in ["Bolt Bend", "Deflecting Swat"] {
            for pays in [false, true] {
                let mut g = multi(n);
                let q = far(&g);
                let frogs = put(&mut g, q, FROGS);
                let bolt = bolt_at(&mut g, seat(q));
                respond(&mut g, 0, name, bolt);
                let paid = if pays { vec![FROGS] } else { vec![] };
                let asked = retarget_and_pay(&mut g, &[frogs], &paid);
                assert_eq!(asked, [FROGS], "{n} seats, {name}");
                let hit = if pays { 3 } else { 0 };
                assert_eq!((g.obj(frogs).damage, life(&g)[q]), (hit, 40), "{name}");
                assert_eq!(zone(&g, bolt), Zone::Graveyard);
            }
        }
    }
}

/// CR 603.2e: it was the target already.
#[test]
fn a_target_thats_kept_isnt_a_new_one() {
    for n in [2, 4] {
        for pays in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            let frogs = put(&mut g, q, FROGS);
            let bolt = bolt_at(&mut g, aim(frogs));
            respond(&mut g, 0, "Deflecting Swat", bolt);
            let paid = if pays { vec![FROGS] } else { vec![] };
            let asked = retarget_and_pay(&mut g, &[], &paid);
            assert_eq!(
                asked,
                [FROGS],
                "for being targeted as the Bolt was cast, {n} seats"
            );
            assert_eq!(g.obj(frogs).damage, if pays { 3 } else { 0 });
        }
    }
}

/// The first one's ward trigger is still about the spell, whatever it targets now.
#[test]
fn turned_from_one_warded_creature_to_another() {
    for n in [2, 4] {
        for paid in [vec![], vec![FROGS], vec![MAHA], vec![FROGS, MAHA]] {
            let mut g = multi(n);
            let q = far(&g);
            let (frogs, maha) = (put(&mut g, q, FROGS), put(&mut g, q, MAHA));
            hand(&mut g, 0, "Plains");
            let bolt = bolt_at(&mut g, aim(frogs));
            respond(&mut g, 0, "Deflecting Swat", bolt);
            let asked = retarget_and_pay(&mut g, &[maha], &paid);
            // Maha's is on top; once the Bolt is countered, the other has nothing to ask for.
            let both = paid.contains(&MAHA);
            assert_eq!(
                asked,
                if both { vec![MAHA, FROGS] } else { vec![MAHA] },
                "{paid:?}"
            );
            let hit = if paid.len() == 2 { 3 } else { 0 };
            assert_eq!((g.obj(frogs).damage, g.obj(maha).damage), (0, hit), "{paid:?}");
        }
    }
}

/// Hex keeps five of its targets, a warded one among them, and gets a new one.
#[test]
fn only_the_new_one_of_several_targets_has_ward() {
    for n in [2, 4] {
        for pays in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            let frogs = put(&mut g, q, FROGS);
            let bears: Vec<ObjId> = (0..5).map(|_| put(&mut g, q, "Grizzly Bears")).collect();
            let witch = put(&mut g, q, WITCH);
            let hex = hand(&mut g, 0, "Hex");
            let mut at = std::iter::once(frogs).chain(bears.iter().copied());
            announce(&mut g, Action::Cast(hex), |_| {
                aim(at.next().expect("six targets"))
            });
            assert_eq!(g.items.len(), 2);
            while g.items.len() > 1 || !matches!(g.pending, Pending::Priority(_)) {
                let a = match g.pending {
                    Pending::Priority(_) => Action::PassPriority,
                    _ => Action::Yes, // the Frogs' ward
                };
                act(&mut g, a);
            }
            respond(&mut g, 0, "Deflecting Swat", hex);
            let mut asked = 0;
            run(&mut g, |g| {
                if let Some(Decision::ChooseNewTarget { slot, .. }) = g.decision {
                    return if slot == 5 { aim(witch) } else { Action::No };
                }
                assert_eq!(ward_asked(g), WITCH);
                asked += 1;
                if pays {
                    Action::Yes
                } else {
                    Action::No
                }
            });
            assert_eq!(asked, 1, "{n} seats");
            let died = |x: ObjId| zone(&g, x) == Zone::Graveyard;
            assert_eq!((died(frogs), died(witch), died(bears[3])), (pays, pays, pays));
            assert!(!died(bears[4]));
        }
    }
}

#[test]
fn an_abilitys_changed_target_too() {
    for n in [2, 4] {
        for pays in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            let frogs = put(&mut g, q, FROGS);
            let goblin = put(&mut g, 0, "Goblin Sharpshooter");
            announce(&mut g, Action::Activate(goblin, 0), prefer(vec![seat(q)]));
            respond(&mut g, 0, "Deflecting Swat", goblin);
            let paid = if pays { vec![FROGS] } else { vec![] };
            assert_eq!(retarget_and_pay(&mut g, &[frogs], &paid), [FROGS], "{n} seats");
            assert_eq!((g.obj(frogs).damage, life(&g)[q]), (pays as i32, 40));
        }
    }
}

/// Every "becomes the target" is the same event: Kira counters the Bolt that Spellskite took.
#[test]
fn spellskite_under_kira() {
    for n in [2, 4] {
        for kira in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            let skite = put(&mut g, q, "Spellskite");
            if kira {
                put(&mut g, q, "Kira, Great Glass-Spinner");
            }
            let bolt = bolt_at(&mut g, seat(q));
            pass_to(&mut g, q);
            announce(&mut g, Action::Activate(skite, 0), prefer(vec![aim(bolt)]));
            let before = life(&g)[q]; // {U/P} may have been paid with life
            settle(&mut g);
            let hit = if kira { 0 } else { 3 };
            assert_eq!((g.obj(skite).damage, life(&g)[q]), (hit, before), "{n} seats");
        }
    }
}

/// Both have a ward trigger: the original for the creature it was cast at, its copy for the one it was
/// turned on. Each is about its own.
#[test]
fn a_copy_turned_on_a_warded_creature() {
    for n in [2, 4] {
        for paid in [vec![], vec![FROGS], vec![MAHA], vec![FROGS, MAHA]] {
            let mut g = multi(n);
            let q = far(&g);
            let (frogs, maha) = (put(&mut g, q, FROGS), put(&mut g, q, MAHA));
            hand(&mut g, 0, "Plains");
            let bolt = bolt_at(&mut g, aim(maha));
            twincast(&mut g, 0, bolt, seat(q));
            cast_at_one(&mut g, 0, "Bolt Bend", bolt, true);
            let asked = retarget_and_pay(&mut g, &[frogs], &paid);
            assert_eq!(asked, [FROGS, MAHA], "{n} seats, {paid:?}");
            let hit = [frogs, maha].map(|c| g.obj(c).damage == 3);
            assert_eq!(hit, [FROGS, MAHA].map(|c| paid.contains(&c)), "{paid:?}");
            assert_eq!(life(&g)[q], 40);
        }
    }
}

// ---- 2. copies that keep their targets ----

/// Pays or not, in this order. How often it was asked.
fn pay_in_order(g: &mut Game, pays: &[bool]) -> usize {
    let mut asked = 0;
    run(g, |g| {
        assert_eq!(ward_asked(g), FROGS);
        asked += 1;
        if pays[asked - 1] {
            Action::Yes
        } else {
            Action::No
        }
    });
    asked
}

/// Super Combo's replicated copy has no other targets to choose: it targets the Frogs, too.
#[test]
fn a_replicated_copy_with_no_choice_has_ward_to_pay() {
    for n in [2, 4] {
        for pays in [[false, false], [true, false], [false, true], [true, true]] {
            let mut g = multi(n);
            let q = far(&g);
            let elves = put(&mut g, 0, "Llanowar Elves");
            let frogs = put(&mut g, q, FROGS);
            let combo = hand(&mut g, 0, "Super Combo");
            announce(
                &mut g,
                Action::CastX(combo, 1),
                prefer(vec![aim(elves), aim(frogs)]),
            );
            assert_eq!(pay_in_order(&mut g, &pays), 2, "the spell's, then the copy's");
            let hits = pays.iter().filter(|&&b| b).count() as i32;
            assert_eq!(g.obj(frogs).damage, hits, "{n} seats, {pays:?}");
        }
    }
}

/// Taigam, Master Opportunist: "copy it, then exile the spell you cast with four time counters on it."
#[test]
fn taigams_copy_has_ward_to_pay() {
    for n in [2, 4] {
        for pays in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            put(&mut g, 0, "Taigam, Master Opportunist");
            let frogs = put(&mut g, q, FROGS);
            cast(&mut g, "Lightning Bolt", vec![seat(q)]);
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            announce(&mut g, Action::Cast(bolt), prefer(vec![aim(frogs)]));
            assert_eq!(pay_in_order(&mut g, &[true, pays]), 2, "{n} seats");
            assert_eq!(g.obj(frogs).damage, if pays { 3 } else { 0 });
            assert_eq!(zone(&g, bolt), Zone::Exile);
        }
    }
}

// ---- 3. Kira, Great Glass-Spinner ----

/// Kira counters the copy that targeted her creature, not the original or the copy above it.
#[test]
fn kira_counters_the_copy_it_triggered_on() {
    for n in [2, 4] {
        for elves_first in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            put(&mut g, q, "Kira, Great Glass-Spinner");
            let elves = put(&mut g, q, "Llanowar Elves");
            let angel = put(&mut g, 0, "Serra Angel");
            let at = if elves_first {
                [elves, angel]
            } else {
                [angel, elves]
            };
            storm_at(&mut g, &at);
            settle(&mut g);
            assert_eq!(zone(&g, elves), Zone::Battlefield, "{n} seats, {elves_first}");
            assert_eq!((g.obj(angel).damage, life(&g)[q]), (1, 40 - 6 - 1));
        }
    }
}

/// "For the first time each turn": the first copy is countered, the second isn't.
#[test]
fn kira_counters_only_the_first_of_two() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        put(&mut g, q, "Kira, Great Glass-Spinner");
        let angel = put(&mut g, q, "Serra Angel");
        storm_at(&mut g, &[angel, angel]);
        settle(&mut g);
        assert_eq!((g.obj(angel).damage, life(&g)[q]), (1, 40 - 6 - 1), "{n} seats");
    }
}

/// The copy was countered in response: there's nothing left for Kira's trigger.
#[test]
fn kira_leaves_the_others_alone_when_its_copy_is_gone() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        put(&mut g, q, "Kira, Great Glass-Spinner");
        let elves = put(&mut g, q, "Llanowar Elves");
        let angel = put(&mut g, 0, "Serra Angel");
        let shot = storm_at(&mut g, &[angel, elves]);
        cast_at_one(&mut g, q, "Counterspell", shot, true); // the topmost copy, the one at the Elves
        settle(&mut g);
        assert_eq!(zone(&g, elves), Zone::Battlefield);
        assert_eq!((g.obj(angel).damage, life(&g)[q]), (1, 40 - 6 - 1), "{n} seats");
    }
}

/// A spell alone, and one turned on her creature.
#[test]
fn kira_and_a_spell_without_copies() {
    for n in [2, 4] {
        for bend in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            put(&mut g, q, "Kira, Great Glass-Spinner");
            let angel = put(&mut g, q, "Serra Angel");
            let bolt = bolt_at(&mut g, if bend { seat(q) } else { aim(angel) });
            if bend {
                respond(&mut g, 0, "Bolt Bend", bolt);
            }
            run(&mut g, prefer(vec![aim(angel)]));
            assert_eq!((g.obj(angel).damage, life(&g)[q]), (0, 40), "{n} seats");
            assert_eq!(zone(&g, bolt), Zone::Graveyard);
            // The second time this turn is let through.
            cast(&mut g, "Lightning Bolt", vec![aim(angel)]);
            assert_eq!(g.obj(angel).damage, 3);
        }
    }
}

// ---- 4. one spell, the same target twice ----

/// CR 601.2c: "The chosen objects and/or players each become a target of that spell." Vibrant Outburst's
/// two "target"s can both be the Frogs, and that's one event.
#[test]
fn ward_triggers_once_for_two_target_words() {
    for n in [2, 4] {
        for pays in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            let frogs = put(&mut g, q, FROGS);
            let burst = hand(&mut g, 0, "Vibrant Outburst");
            announce(&mut g, Action::Cast(burst), prefer(vec![aim(frogs)]));
            let spell = g.items.iter().find(|i| i.source == burst).expect("on the stack");
            assert_eq!(spell.targets, [Chosen::Object(frogs, g.obj(frogs).zcc); 2]);
            assert_eq!(g.items.len(), 2, "the spell and one ward trigger, {n} seats");
            let mut asked = 0;
            run(&mut g, |g| {
                assert_eq!(ward_asked(g), FROGS);
                asked += 1;
                if pays {
                    Action::Yes
                } else {
                    Action::No
                }
            });
            assert_eq!(asked, 1);
            let hit = if pays { 3 } else { 0 };
            assert_eq!((g.obj(frogs).damage, g.obj(frogs).tapped), (hit, pays));
        }
    }
}

/// Two targets, each with ward: one trigger each, as before.
#[test]
fn ward_of_each_of_two_different_targets() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let (frogs, maha) = (put(&mut g, q, FROGS), put(&mut g, q, MAHA));
        hand(&mut g, 0, "Plains");
        let burst = hand(&mut g, 0, "Vibrant Outburst");
        let mut at = [aim(frogs), aim(maha)].into_iter();
        announce(&mut g, Action::Cast(burst), |_| at.next().expect("two targets"));
        let mut asked = pay_wards(&mut g, &[FROGS, MAHA]);
        asked.sort_unstable();
        assert_eq!(asked, [MAHA, FROGS]);
        assert_eq!((g.obj(frogs).damage, g.obj(maha).tapped), (3, true), "{n} seats");
    }
}

/// "Whenever a creature you control [...] becomes the target of a spell or ability an opponent controls,
/// draw a card": once for each creature.
#[test]
fn surrak_draws_once_for_each_creature() {
    for n in [2, 4] {
        for both in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            put(&mut g, q, "Surrak, Elusive Hunter");
            let (a, b) = (put(&mut g, q, "Serra Angel"), put(&mut g, q, "Serra Angel"));
            let before = hand_len(&g, q);
            let burst = hand(&mut g, 0, "Vibrant Outburst");
            let mut at = [aim(a), aim(if both { b } else { a })].into_iter();
            announce(&mut g, Action::Cast(burst), |_| at.next().expect("two targets"));
            settle(&mut g);
            assert_eq!(hand_len(&g, q) - before, 1 + both as usize, "{n} seats");
        }
    }
}

// ---- 5. "that creature" isn't a target (CR 115.10a) ----

/// Seat `far`'s Punk Frogs enter under seat 0's Confusion in the Ranks: "its controller chooses target
/// permanent another player controls". The Frogs are exchanged, but not a target.
#[test]
fn the_permanent_that_entered_isnt_a_target() {
    for n in [2, 4] {
        // At four seats the target may be a third player's, with a ward of its own.
        for theirs in [None, (n == 4).then_some(false), (n == 4).then_some(true)] {
            let mut g = multi(n);
            let q = far(&g);
            put(&mut g, 0, "Confusion in the Ranks");
            let other = match theirs {
                None => put(&mut g, 0, "Grizzly Bears"),
                Some(_) => put(&mut g, 1, WITCH),
            };
            let bandit = put(&mut g, 0, "Hardbristle Bandit"); // "Whenever you commit a crime, untap"
            turn_of(&mut g, 3 + q as u32, q);
            g.objects[bandit.0 as usize].tapped = true;
            let frogs = hand(&mut g, q, FROGS);
            act(&mut g, Action::Cast(frogs));
            let mut asked = 0;
            run(&mut g, |g| {
                if g.legal_actions().contains(&aim(other)) {
                    return aim(other);
                }
                assert_eq!(ward_asked(g), WITCH, "the Frogs aren't a target");
                asked += 1;
                if theirs == Some(true) {
                    Action::Yes
                } else {
                    Action::No
                }
            });
            assert_eq!(asked, theirs.is_some() as usize);
            // CR 700.13: a crime if the target is an opponent's.
            assert_eq!(g.obj(bandit).tapped, theirs.is_none(), "{n} seats, {theirs:?}");
            let was = if theirs.is_some() { 1 } else { 0 };
            let exchanged = theirs != Some(false);
            let now = (g.obj(frogs).controller, g.obj(other).controller);
            assert_eq!(
                now,
                if exchanged { (was, q) } else { (q, was) },
                "{n} seats, {theirs:?}"
            );
        }
    }
}

/// Terror of the Peaks: "this creature deals damage equal to that creature's power to any target". The
/// creature that entered isn't targeted, so Kira doesn't counter that; a real target of hers is.
#[test]
fn kira_and_that_creature() {
    for n in [2, 4] {
        for hers in [false, true] {
            let mut g = multi(n);
            let q = far(&g);
            put(&mut g, 0, "Terror of the Peaks");
            put(&mut g, if hers { q } else { 0 }, "Kira, Great Glass-Spinner");
            let angel = put(&mut g, q, "Serra Angel");
            let at = if hers { aim(angel) } else { seat(q) };
            cast(&mut g, "Grizzly Bears", vec![at]);
            let hit = if hers { 0 } else { 2 };
            assert_eq!((g.obj(angel).damage, 40 - life(&g)[q]), (0, hit), "{n} seats");
        }
    }
}

/// The creature that entered can be the real target, too: Kira then counters it.
#[test]
fn that_creature_can_be_the_target_as_well() {
    for n in [2, 4] {
        for kira in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Terror of the Peaks");
            if kira {
                put(&mut g, 0, "Kira, Great Glass-Spinner");
            }
            let bears = hand(&mut g, 0, "Grizzly Bears");
            cast_with(&mut g, bears, prefer(vec![aim(bears)]));
            let at = if kira { Zone::Battlefield } else { Zone::Graveyard };
            assert_eq!(zone(&g, bears), at, "{n} seats");
        }
    }
}

/// Siren Stormtamer: "Counter target spell or ability that targets you or a creature you control." Not for
/// the creature that entered; for the one targeted, yes.
#[test]
fn an_ability_doesnt_target_that_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        put(&mut g, 0, "Confusion in the Ranks");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let (mine, theirs) = (
            put(&mut g, 0, "Siren Stormtamer"),
            put(&mut g, q, "Siren Stormtamer"),
        );
        turn_of(&mut g, 3 + q as u32, q);
        let frogs = hand(&mut g, q, FROGS);
        act(&mut g, Action::Cast(frogs));
        let mut guard = 0;
        while g.pending != Pending::ChooseTarget(q) {
            guard += 1;
            assert!(guard < 50, "stuck at {:?}", g.pending);
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, aim(bears));
        pass_to(&mut g, q);
        assert!(
            !g.legal_actions().contains(&Action::Activate(theirs, 0)),
            "{n} seats"
        );
        pass_to(&mut g, 0);
        assert!(
            g.legal_actions().contains(&Action::Activate(mine, 0)),
            "{n} seats"
        );
        settle(&mut g);
        assert_eq!((g.obj(frogs).controller, g.obj(bears).controller), (0, q));
    }
}

/// Faerie Artisans: "Whenever a nontoken creature an opponent controls enters, create a token that's a copy
/// of that creature". It targets nothing, so it's no crime (CR 700.13).
#[test]
fn that_creature_of_an_opponent_is_no_crime() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        put(&mut g, 0, "Faerie Artisans");
        let bandit = put(&mut g, 0, "Hardbristle Bandit");
        turn_of(&mut g, 3 + q as u32, q);
        g.objects[bandit.0 as usize].tapped = true;
        let bears = hand(&mut g, q, "Grizzly Bears");
        cast_with(&mut g, bears, first);
        assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1, "{n} seats");
        assert!(g.obj(bandit).tapped, "no crime, {n} seats");
    }
}
