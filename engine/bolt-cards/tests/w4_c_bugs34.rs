//! Push 4 core, lane bugs34: triggers no definition lists, and an ability's own source as its new
//! target (bolt-core/src/game/w4c_bugs34.rs).
//! Helpers copied from handoff/push4/test_helpers.rs.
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
use bolt_core::game::{StackItem, StackKind};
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

// ---- item 1: triggers no definition lists, during a cast ----

/// A walker of seat 0's, and Spark Double there as a copy of it with loyalty to spare.
fn copied_walker(n: usize, walker: &str, loyalty: i32) -> (Game, ObjId, ObjId) {
    let mut g = multi(n);
    let w = put(&mut g, 0, walker);
    g.objects[w.0 as usize].loyalty = 3;
    let copy = cast(&mut g, "Spark Double", vec![Action::Pick(w)]);
    assert_eq!(g.def_of(copy).name, walker);
    g.objects[copy.0 as usize].loyalty = loyalty;
    (g, w, copy)
}

/// CR 114.4: an emblem's ability works in the command zone; what made it doesn't matter any more.
/// Spark Double as Venser makes the emblem and leaves, a card with no triggers again: the next cast
/// crashed the game.
#[test]
fn a_copied_vensers_emblem_works_after_the_copy_left() {
    for n in [2, 4] {
        let (mut g, _, copy) = copied_walker(n, "Venser, the Sojourner", 9);
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        act(&mut g, Action::Loyalty(copy, 2));
        settle(&mut g);
        assert_eq!(g.emblems.len(), 1);
        cast(&mut g, "Opt", vec![aim(copy)]);
        assert_eq!(zone(&g, copy), Zone::Exile, "the emblem's first exile");
        assert_eq!(g.def_of(copy).name, "Spark Double");
        cast(&mut g, "Opt", vec![aim(theirs)]);
        assert_eq!(zone(&g, theirs), Zone::Exile, "it still works");
    }
}

/// The same for "whenever you cast a red spell".
#[test]
fn a_copied_chandras_emblem_works_after_the_copy_left() {
    for n in [2, 4] {
        let (mut g, _, copy) = copied_walker(n, "Chandra, Dressed to Kill", 8);
        act(&mut g, Action::Loyalty(copy, 2));
        settle(&mut g);
        cast(&mut g, "Vindicate", vec![aim(copy)]);
        assert_eq!(zone(&g, copy), Zone::Graveyard);
        cast(&mut g, "Shock", vec![seat(n - 1)]);
        assert_eq!(life(&g)[n - 1], 40 - 2 - 1, "Shock, and one mana spent");
    }
}

/// A trigger numbered far past any definition's (lanes P and F number their own so) that goes on the
/// stack as a spell is cast.
#[test]
fn a_trigger_with_a_number_of_its_own_survives_a_cast() {
    for n in [2, 4] {
        for (when, name) in [(When::YouCast, "Opt"), (When::YouCastCreature, "Grizzly Bears")] {
            for number in [1 << 24, 1 << 25] {
                let mut g = multi(n);
                let ring = put(&mut g, 0, "Sol Ring");
                let zcc = g.obj(ring).zcc;
                let gain = Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 5 }]);
                g.trigger_snapshots.push((ring, zcc, number, gain));
                let trigger = number;
                g.emblems.push((0, EmblemKind::Triggered { when, trigger }, ring));
                cast(&mut g, name, vec![]);
                assert_eq!(life(&g)[0], 45, "{name}");
            }
        }
    }
}

/// A modal one: its modes are asked for, not looked up in the definition.
#[test]
fn a_modal_trigger_with_a_number_of_its_own_offers_its_modes() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ring = put(&mut g, 0, "Sol Ring");
        let zcc = g.obj(ring).zcc;
        let gain = |n| Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n }]);
        let mut modal = Ability::new(vec![], vec![]);
        modal.modes = vec![gain(1), gain(7)];
        g.trigger_snapshots.push((ring, zcc, 1 << 24, modal));
        let opt = hand(&mut g, 0, "Opt");
        act(&mut g, Action::Cast(opt));
        let item = StackItem {
            source: ring,
            kind: StackKind::Trigger(1 << 24),
            source_zcc: Some(zcc),
            ..g.items[0].clone()
        };
        g.triggered.push(item);
        while g.decision != Some(Decision::ChooseMode) {
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
        act(&mut g, Action::Mode(1));
        settle(&mut g);
        assert_eq!(life(&g)[0], 47);
    }
}

/// Venser himself: as before.
#[test]
fn a_printed_vensers_emblem_is_as_before() {
    for n in [2, 4] {
        let mut g = multi(n);
        let v = put(&mut g, 0, "Venser, the Sojourner");
        g.objects[v.0 as usize].loyalty = 8;
        let theirs = put(&mut g, n - 1, "Grizzly Bears");
        act(&mut g, Action::Loyalty(v, 2));
        settle(&mut g);
        assert_eq!(zone(&g, v), Zone::Graveyard);
        let printed = EmblemKind::Triggered {
            when: When::YouCast,
            trigger: 0,
        };
        assert_eq!(g.emblems[0].1, printed);
        cast(&mut g, "Opt", vec![aim(theirs)]);
        assert_eq!(zone(&g, theirs), Zone::Exile);
    }
}

// ---- item 3: a waiting trigger with a number of its own, its source its own card again ----

/// CR 603.10a and 113.7a: the drain is the Guildmage's ability, resolved long ago; the copy that made it
/// dies in the same wipe as the card it triggers on.
#[test]
fn a_copied_guildmages_drain_happens_though_the_copy_died_too() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n - 1;
        put(&mut g, q, "Grizzly Bears"); // before the copy: it's put into the graveyard first
        let guildmage = put(&mut g, 0, "Duskmantle Guildmage");
        let copy = cast(&mut g, "Spark Double", vec![Action::Pick(guildmage)]);
        act(&mut g, Action::Activate(copy, 0));
        settle(&mut g);
        wrath(&mut g, vec![]);
        assert_eq!(zone(&g, copy), Zone::Graveyard);
        let mut lives = vec![40; n];
        lives[q] = 39;
        assert_eq!(life(&g), lives);
    }
}

/// `x`, enchanted with Security Bypass, tramples over a creature with deathtouch: it dies as its
/// "deals combat damage to a player" triggers, and still connives (CR 701.50b).
fn connives_as_it_dies(g: &mut Game, x: ObjId) {
    let q = far(g);
    let aura = put(g, 0, "Security Bypass");
    attach(g, aura, x);
    let blocker = put(g, q, "Vampire Nighthawk");
    attack(g, &[x], first);
    advance(g, |g| g.pending == Pending::DeclareBlockers(q));
    act(g, Action::Block { blocker, attacker: x });
    let (cards, life) = (library_len(g, 0), g.players[q].life);
    advance(g, |g| g.step == Step::Main2);
    assert_eq!(zone(g, x), Zone::Graveyard);
    assert!(g.players[q].life < life, "it trampled over");
    assert_eq!(library_len(g, 0), cards - 1, "it connived");
}

#[test]
fn a_dying_copys_granted_trigger_happens() {
    for n in [2, 4] {
        let mut g = multi(n);
        let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
        // The card itself, as before.
        connives_as_it_dies(&mut g, dreadmaw);

        let mut g = multi(n);
        let dreadmaw = put(&mut g, 0, "Colossal Dreadmaw");
        let copy = cast(&mut g, "Spark Double", vec![Action::Pick(dreadmaw)]);
        g.objects[copy.0 as usize].since_turn = 0;
        connives_as_it_dies(&mut g, copy);
    }
}

#[test]
fn a_dying_back_faces_granted_trigger_happens() {
    for n in [2, 4] {
        let mut g = multi(n);
        let hulk = put(&mut g, 0, "Jennifer Walters // The Sensational She-Hulk");
        g.objects[hulk.0 as usize].transformed = true;
        assert!(g.keywords(hulk).has(Keywords::TRAMPLE));
        connives_as_it_dies(&mut g, hulk);
    }
}

#[test]
fn a_dying_melded_permanents_granted_trigger_happens() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Titania, Voice of Gaea");
        put(&mut g, 0, "Argoth, Sanctum of Nature");
        for _ in 0..4 {
            graveyard(&mut g, 0, "Forest");
        }
        turn_of(&mut g, 3 + n as u32, 0);
        let melded = named(&g, 0, "Titania, Gaea Incarnate")[0];
        connives_as_it_dies(&mut g, melded);
    }
}

// ---- item 2: an ability's own source as its new target ----

/// Seat 0's `name` enters with its ability aimed at `at`; the last opponent's Deflecting Swat is
/// asking for a new target.
fn swat_the_trigger(g: &mut Game, name: &str, at: ObjId) -> ObjId {
    let q = far(g);
    let (c, swat) = (hand(g, 0, name), hand(g, q, "Deflecting Swat"));
    act(g, Action::Cast(c));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::PassPriority);
    }
    act(g, aim(at));
    pass_to(g, q);
    act(g, Action::Cast(swat));
    act(g, aim(c));
    to_new_target(g);
    c
}

fn to_new_target(g: &mut Game) {
    while !matches!(g.decision, Some(Decision::ChooseNewTarget { .. })) {
        act(g, Action::PassPriority);
    }
}

/// CR 115.5: "A spell or ability on the stack is an illegal target for itself." The Kavu isn't its
/// ability (CR 113.7a), so it's a legal target for it.
#[test]
fn deflecting_swat_turns_flametongue_kavu_on_itself() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let bear = put(&mut g, q, "Grizzly Bears");
        let kavu = swat_the_trigger(&mut g, "Flametongue Kavu", bear);
        act(&mut g, aim(kavu));
        settle(&mut g);
        assert_eq!(
            (zone(&g, kavu), zone(&g, bear)),
            (Zone::Graveyard, Zone::Battlefield)
        );
    }
}

/// "Another target creature" still can't be the source.
#[test]
fn another_target_is_never_the_source() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let bear = put(&mut g, q, "Grizzly Bears");
        let other = put(&mut g, q, "Llanowar Elves");
        let hunter = swat_the_trigger(&mut g, "Fiend Hunter", bear);
        let offered = object_targets(&g);
        assert!(offered.contains(&other) && !offered.contains(&hunter));
    }
}

/// A copied ability may be aimed at its source too.
#[test]
fn a_copy_of_the_ability_may_hit_its_source() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let bear = put(&mut g, q, "Grizzly Bears");
        let resonator = put(&mut g, 0, "Strionic Resonator");
        let kavu = hand(&mut g, 0, "Flametongue Kavu");
        act(&mut g, Action::Cast(kavu));
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, aim(bear));
        act(&mut g, Action::Activate(resonator, 0));
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&aim(kavu)) && matches!(g.decision, Some(Decision::ChooseNewTarget { .. })) {
                aim(kavu)
            } else {
                first(g)
            }
        });
        assert_eq!(
            (zone(&g, kavu), zone(&g, bear)),
            (Zone::Graveyard, Zone::Graveyard)
        );
    }
}

/// CR 115.5 for a spell, and for an ability that targets abilities.
#[test]
fn nothing_on_the_stack_targets_itself() {
    for n in [2, 4] {
        // Voidslime can't be aimed at Voidslime.
        let mut g = multi(n);
        let q = far(&g);
        let looter = put(&mut g, 0, "Merfolk Looter");
        let second = put(&mut g, 0, "Merfolk Looter");
        act(&mut g, Action::Activate(looter, 0));
        act(&mut g, Action::Activate(second, 0));
        pass_to(&mut g, q);
        let (slime, swat) = (hand(&mut g, q, "Voidslime"), hand(&mut g, 0, "Deflecting Swat"));
        act(&mut g, Action::Cast(slime));
        act(&mut g, aim(looter));
        pass_to(&mut g, 0);
        act(&mut g, Action::Cast(swat));
        act(&mut g, aim(slime));
        to_new_target(&mut g);
        let offered = object_targets(&g);
        assert!(offered.contains(&second) && !offered.contains(&slime));

        // Adric's ability is an activated ability you control: not a target for itself.
        let mut g = multi(n);
        let looter = put(&mut g, 0, "Merfolk Looter");
        let second = put(&mut g, 0, "Merfolk Looter");
        let adric = put(&mut g, 0, "Adric, Mathematical Genius");
        let swat = hand(&mut g, q, "Deflecting Swat");
        act(&mut g, Action::Activate(looter, 0));
        act(&mut g, Action::Activate(second, 0));
        act(&mut g, Action::Activate(adric, 0));
        act(&mut g, aim(looter));
        pass_to(&mut g, q);
        act(&mut g, Action::Cast(swat));
        act(&mut g, aim(adric));
        to_new_target(&mut g);
        let offered = object_targets(&g);
        assert!(offered.contains(&second) && !offered.contains(&adric));
    }
}

/// "To this creature": Spellskite's own ability on the stack isn't Spellskite.
#[test]
fn spellskite_never_makes_an_ability_the_target() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(&g);
        let looter = put(&mut g, 0, "Merfolk Looter");
        let skite = put(&mut g, 0, "Spellskite");
        let slime = hand(&mut g, q, "Voidslime");
        let cards = library_len(&g, 0);
        act(&mut g, Action::Activate(looter, 0));
        pass_to(&mut g, q);
        act(&mut g, Action::Cast(slime));
        act(&mut g, aim(looter));
        pass_to(&mut g, 0);
        for at in [looter, slime] {
            act(&mut g, Action::Activate(skite, 0));
            run_choices(&mut g, at);
        }
        settle(&mut g);
        assert_eq!(
            library_len(&g, 0),
            cards,
            "Voidslime still countered the Looter's ability"
        );
    }
}

/// Answers the targets of what's being activated with `at` (or the first legal answer).
fn run_choices(g: &mut Game, at: ObjId) {
    while matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) {
        let a = prefer(vec![aim(at)])(g);
        act(g, a);
    }
}
