//! Push 4 core, lane bugs43: an activated ability is what it was as it was activated, whatever became of
//! its source; and Grip of Chaos's random targets (bolt-core/src/game/w4c_bugs43.rs).
//! Helpers copied from w4_c_bugs34.rs.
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

// ---- fault 1: the source is its own card again before its ability resolves ----

/// A walker of seat `q`'s, and `clone` (seat 0's) there as a copy of it with this loyalty.
fn copied_walker(n: usize, clone: &str, q: usize, walker: &str, loyalty: i32) -> (Game, ObjId) {
    supported(clone);
    supported(walker);
    let mut g = multi(n);
    let w = put(&mut g, q, walker);
    g.objects[w.0 as usize].loyalty = 3;
    let copy = cast(&mut g, clone, vec![Action::Pick(w)]);
    assert_eq!(g.def_of(copy).name, walker);
    g.objects[copy.0 as usize].loyalty = loyalty;
    (g, copy)
}

/// CR 113.7a: the ability is on the stack, whatever its source is now. The copy uses its last loyalty and
/// is a card with no loyalty abilities again before this one resolves.
#[test]
fn a_copied_walkers_last_loyalty_ability_resolves() {
    for n in [2, 4] {
        let q = far(&multi(n));
        for (clone, whose) in [("Spark Double", 0), ("Clever Impersonator", q)] {
            let (mut g, copy) = copied_walker(n, clone, whose, "Ob Nixilis Reignited", 3);
            let bears = put(&mut g, q, "Grizzly Bears");
            act(&mut g, Action::Loyalty(copy, 1));
            run(&mut g, prefer(vec![aim(bears)]));
            assert_eq!(zone(&g, copy), Zone::Graveyard);
            assert_eq!(g.def_of(copy).name, clone);
            assert_eq!(zone(&g, bears), Zone::Graveyard, "{clone}: \u{2212}3 destroys it");
        }
    }
}

/// The same with no target.
#[test]
fn a_copied_walkers_last_loyalty_makes_its_tokens() {
    for n in [2, 4] {
        let (mut g, copy) = copied_walker(n, "Spark Double", 0, "Elspeth Tirel", 2);
        act(&mut g, Action::Loyalty(copy, 1));
        settle(&mut g);
        assert_eq!(zone(&g, copy), Zone::Graveyard);
        let made = g.permanents(0).filter(|&x| g.is_token(x)).count();
        assert_eq!(made, 3);
    }
}

/// An ultimate with exactly that much loyalty: the emblem has the copied card's ability (CR 114.4).
#[test]
fn a_copied_walkers_last_ultimate_makes_a_working_emblem() {
    for n in [2, 4] {
        let q = far(&multi(n));
        let (mut g, copy) = copied_walker(n, "Spark Double", 0, "Venser, the Sojourner", 8);
        let theirs = put(&mut g, q, "Grizzly Bears");
        act(&mut g, Action::Loyalty(copy, 2));
        settle(&mut g);
        assert_eq!(zone(&g, copy), Zone::Graveyard);
        assert_eq!(g.emblems.len(), 1);
        cast(&mut g, "Opt", vec![aim(theirs)]);
        assert_eq!(zone(&g, theirs), Zone::Exile);
    }
}

/// An emblem a target gets: "Whenever a player draws a card, you lose 2 life."
#[test]
fn a_copied_ob_nixiliss_last_ultimate_works_too() {
    for n in [2, 4] {
        let q = far(&multi(n));
        let (mut g, copy) = copied_walker(n, "Spark Double", 0, "Ob Nixilis Reignited", 8);
        act(&mut g, Action::Loyalty(copy, 2));
        run(&mut g, prefer(vec![seat(q)]));
        assert_eq!(zone(&g, copy), Zone::Graveyard);
        cast(&mut g, "Divination", vec![]);
        assert_eq!(life(&g)[q], 40 - 4, "two cards drawn");
    }
}

/// With loyalty to spare the copy stays, and nothing is different.
#[test]
fn a_copied_walker_that_stays_is_as_before() {
    for n in [2, 4] {
        let q = far(&multi(n));
        let (mut g, copy) = copied_walker(n, "Spark Double", 0, "Ob Nixilis Reignited", 5);
        let bears = put(&mut g, q, "Grizzly Bears");
        act(&mut g, Action::Loyalty(copy, 1));
        run(&mut g, prefer(vec![aim(bears)]));
        assert_eq!((zone(&g, bears), g.obj(copy).loyalty), (Zone::Graveyard, 2));
        assert_eq!(g.def_of(copy).name, "Ob Nixilis Reignited");
    }
}

/// A transformed walker is front face up again (CR 711.8) before her ultimate resolves.
#[test]
fn a_transformed_walkers_last_ultimate_works() {
    for n in [2, 4] {
        let mut g = multi(n);
        let l = put(
            &mut g,
            0,
            "Liliana, Heretical Healer // Liliana, Defiant Necromancer",
        );
        g.objects[l.0 as usize].transformed = true;
        g.objects[l.0 as usize].loyalty = 8;
        let bears = put(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Loyalty(l, 2));
        settle(&mut g);
        assert_eq!(zone(&g, l), Zone::Graveyard);
        murder(&mut g, bears, vec![]);
        assert_eq!(zone(&g, bears), Zone::Graveyard);
        end_step(&mut g);
        settle(&mut g);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
    }
}

/// "Sacrifice Saffi: When target creature is put into your graveyard this turn, return that card": the
/// delayed trigger is Saffi's, though the copy that made it was sacrificed for it.
#[test]
fn a_copied_saffis_delayed_trigger_happens() {
    for n in [2, 4] {
        let mut g = multi(n);
        let saffi = put(&mut g, 0, "Saffi Eriksdotter");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let copy = cast(&mut g, "Spark Double", vec![Action::Pick(saffi)]);
        assert_eq!(g.def_of(copy).name, "Saffi Eriksdotter");
        act(&mut g, Action::Activate(copy, 0));
        run(&mut g, prefer(vec![aim(bears)]));
        assert_eq!(zone(&g, copy), Zone::Graveyard);
        let before = g.obj(bears).zcc;
        murder(&mut g, bears, vec![]);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
        assert_eq!(g.obj(bears).zcc, before + 2, "it died and came back");
    }
}

/// "Whenever you gain life this turn": made by a copy that dies later in the turn.
#[test]
fn a_copied_vizkopa_guildmages_delayed_trigger_outlives_it() {
    for n in [2, 4] {
        let mut g = multi(n);
        let guildmage = put(&mut g, 0, "Vizkopa Guildmage");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let copy = cast(&mut g, "Spark Double", vec![Action::Pick(guildmage)]);
        act(&mut g, Action::Activate(copy, 1));
        settle(&mut g);
        murder(&mut g, copy, vec![]);
        assert_eq!(g.def_of(copy).name, "Spark Double");
        cast(&mut g, "Swords to Plowshares", vec![aim(bears)]);
        let mut want = vec![38; n];
        want[0] = 42;
        assert_eq!(life(&g), want);
    }
}

/// An ability with no trigger in it, its source sacrificed for it: as before.
#[test]
fn a_copied_selfless_spirits_ability_is_as_before() {
    for n in [2, 4] {
        let mut g = multi(n);
        let spirit = put(&mut g, 0, "Selfless Spirit");
        let copy = cast(&mut g, "Spark Double", vec![Action::Pick(spirit)]);
        act(&mut g, Action::Activate(copy, 0));
        settle(&mut g);
        assert_eq!(zone(&g, copy), Zone::Graveyard);
        murder(&mut g, spirit, vec![]);
        assert_eq!(zone(&g, spirit), Zone::Battlefield, "indestructible");
    }
}

// ---- fault 1b: the same number is another ability by the time the older one resolves ----

/// Mirage Mirror's ability is activated twice; the second makes it a Vizkopa Guildmage, whose first
/// ability is then activated above the first of the Mirror's. That one is still the Mirror's (CR 113.7a).
#[test]
fn an_ability_under_another_of_the_same_number_stays_itself() {
    for n in [2, 4] {
        supported("Mirage Mirror");
        let q = far(&multi(n));
        let mut g = multi(n);
        let mirror = put(&mut g, 0, "Mirage Mirror");
        let guildmage = put(&mut g, q, "Vizkopa Guildmage");
        let lions = put(&mut g, q, "Savannah Lions");
        let bears = put(&mut g, 0, "Grizzly Bears");
        for target in [lions, guildmage] {
            act(&mut g, Action::Activate(mirror, 0));
            act(&mut g, aim(target));
        }
        advance(&mut g, |g| {
            g.items.len() == 1 && g.pending == Pending::Priority(0)
        });
        assert_eq!(g.def_of(mirror).name, "Vizkopa Guildmage");
        act(&mut g, Action::Activate(mirror, 0));
        act(&mut g, aim(bears));
        assert_eq!(g.items.len(), 2);
        settle(&mut g);
        assert!(g.keywords(bears).has(Keywords::LIFELINK));
        assert!(!g.keywords(lions).has(Keywords::LIFELINK));
        assert_eq!(g.def_of(mirror).name, "Savannah Lions");
    }
}

/// The older one is a target of its own still: Stifle, aimed at it before the newer one was activated.
#[test]
fn it_is_still_what_stifle_was_aimed_at() {
    for n in [2, 4] {
        let q = far(&multi(n));
        let mut g = multi(n);
        let mirror = put(&mut g, 0, "Mirage Mirror");
        let guildmage = put(&mut g, q, "Vizkopa Guildmage");
        let lions = put(&mut g, q, "Savannah Lions");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let stifle = hand(&mut g, 0, "Stifle");
        act(&mut g, Action::Activate(mirror, 0));
        act(&mut g, aim(lions));
        act(&mut g, Action::Cast(stifle));
        act(&mut g, aim(mirror));
        advance(&mut g, |g| {
            g.items.len() == 2 && g.pending == Pending::Priority(0)
        });
        act(&mut g, Action::Activate(mirror, 0));
        act(&mut g, aim(guildmage));
        advance(&mut g, |g| {
            g.items.len() == 2 && g.pending == Pending::Priority(0)
        });
        assert_eq!(g.def_of(mirror).name, "Vizkopa Guildmage");
        act(&mut g, Action::Activate(mirror, 0));
        act(&mut g, aim(bears));
        settle(&mut g);
        assert!(g.keywords(bears).has(Keywords::LIFELINK), "not the newer one");
        assert_eq!(g.def_of(mirror).name, "Vizkopa Guildmage", "countered");
        assert_eq!(zone(&g, stifle), Zone::Graveyard);
    }
}

// ---- fault 2: Grip of Chaos ----

/// A game with this seed and Grip of Chaos out.
fn grip(n: usize, seed: u64) -> Game {
    supported("Grip of Chaos");
    let mut g = game_seeded(n, 12, seed);
    g.multi_combat = n > 2;
    put(&mut g, 0, "Grip of Chaos");
    g
}

/// CR 115.5: "A spell or ability on the stack is an illegal target for itself." The only other spell is
/// the one Counterspell has: it always keeps that.
#[test]
fn grip_of_chaos_never_turns_a_spell_on_itself() {
    for n in [2, 4] {
        for seed in 0..10 {
            let mut g = grip(n, seed);
            let q = far(&g);
            let whisper = hand(&mut g, 0, "Night's Whisper");
            let counter = hand(&mut g, q, "Counterspell");
            act(&mut g, Action::Cast(whisper));
            pass_to(&mut g, q);
            act(&mut g, Action::Cast(counter));
            act(&mut g, aim(whisper));
            advance(&mut g, |g| g.items.len() == 3);
            advance(&mut g, |g| g.items.len() == 2);
            let zcc = g.obj(whisper).zcc;
            assert_eq!(g.items[1].source, counter);
            assert_eq!(
                g.items[1].targets,
                vec![Chosen::Object(whisper, zcc)],
                "seed {seed}"
            );
        }
    }
}

/// The same where abilities are targets too: Disallow, aimed at the only ability there.
#[test]
fn grip_of_chaos_never_turns_disallow_on_itself() {
    for n in [2, 4] {
        for seed in 0..10 {
            let mut g = grip(n, seed);
            let guildmage = put(&mut g, 0, "Vizkopa Guildmage");
            let disallow = hand(&mut g, 0, "Disallow");
            act(&mut g, Action::Activate(guildmage, 1));
            act(&mut g, Action::Cast(disallow));
            act(&mut g, aim(guildmage));
            advance(&mut g, |g| g.items.len() == 3);
            settle(&mut g);
            assert!(g.delayed_this_turn.is_empty(), "countered, seed {seed}");
        }
    }
}

/// "Select from among all legal targets": two abilities of one permanent are two of them. Stifle, aimed at
/// the lower one, ends up countering each of them in some game.
#[test]
fn grip_of_chaos_can_pick_each_ability_of_one_source() {
    for n in [2, 4] {
        let mut left = Vec::new();
        for seed in 0..16 {
            let mut g = grip(n, seed);
            let q = far(&g);
            let guildmage = put(&mut g, 0, "Duskmantle Guildmage");
            let stifle = hand(&mut g, 0, "Stifle");
            act(&mut g, Action::Activate(guildmage, 0));
            act(&mut g, Action::Activate(guildmage, 1));
            act(&mut g, seat(q));
            advance(&mut g, |g| g.items.len() == 3);
            advance(&mut g, |g| {
                g.items.len() == 2 && g.pending == Pending::Priority(0)
            });
            act(&mut g, Action::Cast(stifle));
            act(&mut g, aim(guildmage));
            assert_eq!(which(&g), Some(2));
            act(&mut g, Action::Mode(1));
            advance(&mut g, |g| g.items.len() == 4);
            advance(&mut g, |g| g.items.len() == 1);
            assert_eq!(g.items[0].source, guildmage);
            left.push(g.items[0].kind);
        }
        for k in [0, 1] {
            assert!(left.contains(&StackKind::Activated(k)), "{k}: {left:?}");
        }
    }
}

/// Other spells: every legal target still comes up, the one it has too.
#[test]
fn grip_of_chaos_still_picks_among_all_the_others() {
    for n in [2, 4] {
        let mut picks = Vec::new();
        for seed in 0..40 {
            let mut g = grip(n, seed);
            let q = far(&g);
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            act(&mut g, Action::Cast(bolt));
            act(&mut g, seat(q));
            advance(&mut g, |g| g.items.len() == 2);
            advance(&mut g, |g| g.items.len() == 1);
            picks.push(g.items[0].targets[0]);
        }
        for p in 0..n {
            assert!(picks.contains(&Chosen::Player(p)), "seat {p}: {picks:?}");
        }
    }
}

// ---- fault 2b: "that permanent" isn't a target ----

/// Amulet of Vigor's trigger has no target (CR 115.10a): Grip of Chaos leaves it alone.
#[test]
fn grip_of_chaos_ignores_what_only_caused_a_trigger() {
    for n in [2, 4] {
        for seed in 0..4 {
            let mut g = grip(n, seed);
            supported("Dimir Guildgate");
            put(&mut g, 0, "Amulet of Vigor");
            let gate = hand(&mut g, 0, "Dimir Guildgate");
            act(&mut g, Action::PlayLand(gate));
            advance(&mut g, |g| !g.items.is_empty());
            assert_eq!(g.items.len(), 1, "only the Amulet's");
            settle(&mut g);
            assert!(!g.obj(gate).tapped);
        }
    }
}
