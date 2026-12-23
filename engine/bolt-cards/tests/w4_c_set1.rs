//! Cards push 4, lane set1. Scripts in src/scripts/w4_c_set1.rs. Helpers copied from tests/w3_c_h.rs.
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

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

#[test]
fn every_lane_w4_c_set1_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_SET1_SCRIPTED {
        supported(name);
    }
}

#[test]
fn celestial_archon_as_a_creature_and_bestowed() {
    let both = Keywords::FLYING.with(Keywords::FIRST_STRIKE);
    let mut g = game2();
    let c = hand(&mut g, 0, "Celestial Archon");
    cast_with(&mut g, c, first);
    assert!(g.types_of(c).creature && g.keywords(c).has(both));
    assert_eq!((g.power(c), g.toughness(c)), (4, 4), "no bonus for itself");
    assert_eq!(tapped_lands(&g, 0), 5);

    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Celestial Archon");
    act(&mut g, Action::CastAlternative(c));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(tapped_lands(&g, 0), 7);
    assert!(!g.types_of(c).creature, "an Aura while attached");
    assert_eq!((g.power(bears), g.toughness(bears)), (6, 6));
    assert!(g.keywords(bears).has(both));
    zap(&mut g, "Murder", bears, first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(g.types_of(c).creature, "a creature again");
    assert_eq!((g.power(c), g.toughness(c)), (4, 4));
}

/// Ruling: "an Aura spell with bestow still resolves if its target is illegal ... and enters the
/// battlefield as an enchantment creature."
#[test]
fn celestial_archon_enters_as_a_creature_if_its_target_is_gone() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Celestial Archon");
    act(&mut g, Action::CastAlternative(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(obj(bears)));
    }
    assert_eq!(g.obj(c).zone, Zone::Stack);
    zap(&mut g, "Murder", bears, first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(g.types_of(c).creature && g.obj(c).attached_to.is_none());
}

/// Resolves everything; each payment offered is answered with `pay`, and targets are chosen from
/// `want`. How often the payment was offered.
fn offers(g: &mut Game, pay: bool, want: &[Target]) -> usize {
    let mut offers = 0;
    run(g, |g: &Game| {
        if matches!(g.decision, Some(Decision::MayPay { .. })) {
            assert_eq!(g.pending, Pending::Decide(0), "the Bracers' controller pays");
            offers += 1;
            return if pay { Action::Yes } else { Action::No };
        }
        pick(want.to_vec())(g)
    });
    offers
}

/// Seat 0's `bracers`, already on `on`.
fn worn(g: &mut Game, bracers: &str, on: ObjId) -> ObjId {
    let b = put(g, 0, bracers);
    let zcc = g.obj(on).zcc;
    g.objects[b.0 as usize].attached_to = Some((on, zcc));
    b
}

#[test]
fn battlemages_bracers_gives_haste_and_may_copy_for_one() {
    for pay in [true, false] {
        let mut g = multi(4);
        let b = put(&mut g, 0, "Battlemage's Bracers");
        let f = put(&mut g, 0, "Thornwind Faeries");
        let other = put(&mut g, 0, "Thornwind Faeries");
        assert!(!g.keywords(f).has(Keywords::HASTE));
        act(&mut g, Action::Activate(b, 0));
        run(&mut g, pick(vec![obj(f)]));
        assert_eq!(g.obj(b).attached_to.map(|a| a.0), Some(f));
        assert!(g.keywords(f).has(Keywords::HASTE) && !g.keywords(other).has(Keywords::HASTE));
        assert_eq!(tapped_lands(&g, 0), 2, "equip");

        for (x, n) in [(other, 0), (f, 1)] {
            act(&mut g, Action::Activate(x, 0));
            act(&mut g, Action::Target(Target::Player(2)));
            assert_eq!(
                offers(&mut g, pay, &[Target::Player(3)]),
                n,
                "only the equipped one"
            );
        }
        if pay {
            assert_eq!(life(&g), [40, 40, 38, 39], "the copy had a new target");
            assert_eq!(tapped_lands(&g, 0), 3);
        } else {
            assert_eq!(life(&g), [40, 40, 38, 40], "no copy");
            assert_eq!(tapped_lands(&g, 0), 2);
        }
    }
}

const BRACERS: [&str; 2] = ["Battlemage's Bracers", "Illusionist's Bracers"];

/// Ruling (Illusionist's Bracers): "If the cost of an activated ability requires Illusionist's Bracers
/// or the equipped creature to be sacrificed, the ability won't be copied."
#[test]
fn bracers_copy_nothing_if_they_or_the_creature_were_sacrificed_as_the_cost() {
    for bracers in BRACERS {
        let mut g = multi(4);
        let f = put(&mut g, 0, "Mogg Fanatic");
        worn(&mut g, bracers, f);
        act(&mut g, Action::Activate(f, 0));
        act(&mut g, Action::Target(Target::Player(2)));
        assert_eq!(offers(&mut g, true, &[Target::Player(3)]), 0, "{bracers}");
        assert_eq!(life(&g), [40, 40, 39, 40], "{bracers}");

        // Arcbound Ravager sacrifices another artifact (a copy), then the Bracers (none).
        let mut g = multi(4);
        let r = put(&mut g, 0, "Arcbound Ravager");
        let had = g.obj(r).counters;
        plus(&mut g, r, 3 - had);
        let ring = put(&mut g, 0, "Sol Ring");
        let b = worn(&mut g, bracers, r);
        let asks = usize::from(bracers == "Battlemage's Bracers");
        act(&mut g, Action::ActivateWith(r, 0, ring));
        assert_eq!(offers(&mut g, true, &[]), asks, "{bracers}");
        assert_eq!(g.obj(r).counters, 5, "{bracers}: twice");
        act(&mut g, Action::ActivateWith(r, 0, b));
        assert_eq!(g.obj(b).zone, Zone::Graveyard);
        assert_eq!(offers(&mut g, true, &[]), 0, "{bracers}");
        assert_eq!(g.obj(r).counters, 6, "{bracers}: once");
    }
}

/// Ruling: if an opponent controls the equipped creature and activates its ability, "you will control
/// the copy of that ability".
#[test]
fn bracers_copy_an_opponents_activation_for_their_own_controller() {
    for bracers in BRACERS {
        let mut g = multi(4);
        let f = put(&mut g, 0, "Thornwind Faeries");
        worn(&mut g, bracers, f);
        g.objects[f.0 as usize].controller = 2;
        while g.pending != Pending::Priority(2) {
            act(&mut g, Action::PassPriority);
        }
        act(&mut g, Action::Activate(f, 0));
        act(&mut g, Action::Target(Target::Player(0)));
        let mut aimed = 0;
        run(&mut g, |g: &Game| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                assert_eq!(g.pending, Pending::ChooseTarget(0), "{bracers}");
                aimed += 1;
                return Action::Target(Target::Player(3));
            }
            assert_eq!(g.pending, Pending::Decide(0), "{bracers}");
            yes_or_first(g)
        });
        assert_eq!(aimed, 1, "{bracers}: one copy");
        assert_eq!(life(&g), [39, 40, 40, 39], "{bracers}");
    }
}

/// Every set of the modes with X = 3, at seat 2's flier and nonflier and seat 3.
#[test]
fn clan_defiance_does_any_of_the_three_with_the_same_x() {
    // Mode k is the set of bits k + 1.
    for k in 0..7u8 {
        let mut g = multi(4);
        let angel = put(&mut g, 2, "Serra Angel");
        let dino = put(&mut g, 2, "Colossal Dreadmaw");
        let c = hand(&mut g, 0, "Clan Defiance");
        act(&mut g, Action::CastModal(c, k));
        assert!(matches!(g.decision, Some(Decision::ChooseCastX { .. })));
        act(&mut g, Action::Amount(3));
        run(&mut g, |g: &Game| {
            let seen = object_targets(g);
            assert!(
                !(seen.contains(&angel) && seen.contains(&dino)),
                "one kind a slot"
            );
            pick(vec![obj(angel), obj(dino), Target::Player(3)])(g)
        });
        let m = k + 1;
        assert_eq!(g.obj(angel).damage, if m & 1 != 0 { 3 } else { 0 }, "{m}");
        assert_eq!(g.obj(dino).damage, if m & 2 != 0 { 3 } else { 0 }, "{m}");
        assert_eq!(life(&g), [40, 40, 40, if m & 4 != 0 { 37 } else { 40 }], "{m}");
        assert_eq!(tapped_lands(&g, 0), 5, "{{3}}{{R}}{{G}}, however many modes");
    }
}

#[test]
fn clan_defiance_can_hit_a_planeswalker() {
    let mut g = multi(4);
    let jace = put(&mut g, 2, "Jace Beleren");
    g.objects[jace.0 as usize].loyalty = 5;
    let c = hand(&mut g, 0, "Clan Defiance");
    act(&mut g, Action::CastModal(c, 3));
    act(&mut g, Action::Amount(3));
    run(&mut g, pick(vec![obj(jace)]));
    assert_eq!(g.obj(jace).loyalty, 2);
    assert_eq!(life(&g), [40; 4]);
}

/// Seat 0's Grizzly Bears with `n` counters and its Mayael's Aria, at seat 0's next upkeep with the
/// trigger resolved (or the game over); the Bears.
fn aria(n: i32) -> (Game, ObjId, ObjId) {
    let mut g = multi(4);
    put(&mut g, 0, "Mayael's Aria");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let small = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    plus(&mut g, bears, n);
    plus(&mut g, theirs, 30); // never counts, and never gets a counter
    advance(&mut g, |g| (g.turn, g.active, g.step) == (6, 3, Step::Main1));
    assert_eq!(g.obj(bears).counters, n, "not in the other players' upkeeps");
    advance(&mut g, |g| {
        g.result.is_some() || (g.turn, g.active, g.step) == (7, 0, Step::Main1)
    });
    if g.result.is_none() {
        assert_eq!(g.obj(theirs).counters, 30);
    }
    (g, bears, small)
}

#[test]
fn mayaels_aria_checks_five_ten_and_twenty_in_a_row() {
    // Power 4: nothing at all.
    let (g, bears, small) = aria(2);
    assert_eq!((g.obj(bears).counters, g.obj(small).counters), (2, 0));
    assert_eq!(life(&g), [40; 4]);
    // Power 5: a counter on each of your creatures.
    let (g, bears, small) = aria(3);
    assert_eq!((g.obj(bears).counters, g.obj(small).counters), (4, 1));
    assert_eq!(life(&g), [40; 4]);
    // Power 9 becomes 10, which gains the life (ruling).
    let (g, bears, small) = aria(7);
    assert_eq!((g.obj(bears).counters, g.obj(small).counters), (8, 1));
    assert_eq!(life(&g), [50, 40, 40, 40]);
    assert_eq!(g.result, None);
    // Power 18 becomes 19: not enough to win.
    let (g, _, _) = aria(16);
    assert_eq!(g.result, None);
    assert_eq!(life(&g), [50, 40, 40, 40]);
    // Power 19 becomes 20: seat 0 beats all three.
    let (g, _, _) = aria(17);
    assert_eq!(g.result, Some(Outcome::Winner(0)));
}

#[test]
fn cloudshredder_sliver_gives_your_slivers_flying_and_haste() {
    let both = Keywords::FLYING.with(Keywords::HASTE);
    let mut g = game2();
    let c = put(&mut g, 0, "Cloudshredder Sliver");
    let sliver = put(&mut g, 0, "Sentinel Sliver");
    let moth = put(&mut g, 0, "Mothdust Changeling");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Sentinel Sliver");
    for x in [c, sliver, moth] {
        assert!(g.keywords(x).has(both), "{}", g.def_of(x).name);
    }
    for x in [bears, theirs] {
        assert!(!g.keywords(x).has(Keywords::FLYING) && !g.keywords(x).has(Keywords::HASTE));
    }
    zap(&mut g, "Murder", c, first);
    assert!(!g.keywords(sliver).has(Keywords::FLYING) && !g.keywords(sliver).has(Keywords::HASTE));
}

#[test]
fn continue_returns_up_to_four_creatures_that_died_this_turn() {
    for n in [4, 1, 0] {
        let mut g = multi(4);
        let old = graveyard(&mut g, 0, "Grizzly Bears");
        let mine: Vec<ObjId> = (0..5).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        let theirs = put(&mut g, 2, "Grizzly Bears");
        cast(&mut g, "Day of Judgment", first);
        assert!(mine.iter().all(|&x| g.obj(x).zone == Zone::Graveyard));
        put(&mut g, 0, "Soul Warden");
        untap_basics(&mut g);
        let c = hand(&mut g, 0, "Continue?");
        act(&mut g, Action::Cast(c));
        let offered = object_targets(&g);
        assert!(mine.iter().all(|x| offered.contains(x)));
        assert!(!offered.contains(&old), "not put there this turn");
        assert!(!offered.contains(&theirs), "not your graveyard");
        for &x in &mine[..n] {
            act(&mut g, Action::Target(obj(x)));
        }
        run(&mut g, no_or_first);
        for (i, &x) in mine.iter().enumerate() {
            let back = g.obj(x).zone == Zone::Battlefield;
            assert_eq!(back, i < n, "{i} of {n}");
            assert!(!back || (!g.obj(x).tapped && g.obj(x).controller == 0));
        }
        assert_eq!(life(&g), [40 + n as i32, 40, 40, 40], "Soul Warden saw each");
        assert_eq!(g.obj(c).zone, Zone::Graveyard);
    }
}

#[test]
fn mothdust_changeling_taps_any_of_your_creatures_even_itself() {
    let mut g = game2();
    // Both came this turn (ruling: neither needs to have been there).
    let moth = g.add_card(0, cid("Mothdust Changeling"), Zone::Battlefield);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Battlefield);
    for x in [moth, bears] {
        g.objects[x.0 as usize].since_turn = g.turn;
    }
    let tapped = put(&mut g, 0, "Grizzly Bears");
    g.objects[tapped.0 as usize].tapped = true;
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(can(&g, Action::ActivateWith(moth, 0, moth)));
    assert!(can(&g, Action::ActivateWith(moth, 0, bears)));
    assert!(!can(&g, Action::ActivateWith(moth, 0, tapped)));
    assert!(!can(&g, Action::ActivateWith(moth, 0, theirs)));
    assert!(!g.keywords(moth).has(Keywords::FLYING));
    act(&mut g, Action::ActivateWith(moth, 0, bears));
    assert!(g.obj(bears).tapped && !g.obj(moth).tapped, "a cost");
    run(&mut g, first);
    assert!(g.keywords(moth).has(Keywords::FLYING) && !g.keywords(bears).has(Keywords::FLYING));
    act(&mut g, Action::ActivateWith(moth, 0, moth));
    assert!(g.obj(moth).tapped);
    run(&mut g, first);
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(moth).has(Keywords::FLYING), "until end of turn");
}

/// Casts a Loaming Shaman for seat 0 and aims its trigger at seat `q` and `cards`; the trigger is on
/// the stack.
fn loam(g: &mut Game, q: usize, cards: &[ObjId]) {
    let s = hand(g, 0, "Loaming Shaman");
    act(g, Action::Cast(s));
    let mut guard = 0;
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    assert!(object_targets(g).is_empty(), "the player first");
    act(g, Action::Target(Target::Player(q)));
    for &c in cards {
        act(g, Action::Target(obj(c)));
    }
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::No);
    }
}

#[test]
fn loaming_shaman_shuffles_any_number_of_one_players_cards() {
    let mut g = multi(4);
    let theirs: Vec<ObjId> = (0..15).map(|_| graveyard(&mut g, 2, "Grizzly Bears")).collect();
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    let other = graveyard(&mut g, 1, "Grizzly Bears");
    let library = g.players[2].library.len();
    let mut start = g.clone();
    loam(&mut g, 2, &theirs[..13]);
    run(&mut g, first);
    for (i, &c) in theirs.iter().enumerate() {
        let to = if i < 13 { Zone::Library } else { Zone::Graveyard };
        assert_eq!(g.obj(c).zone, to, "{i}");
    }
    assert_eq!(g.players[2].library.len(), library + 13);
    assert!([mine, other].iter().all(|&c| g.obj(c).zone == Zone::Graveyard));

    // Only that player's cards can be chosen.
    let g = &mut start;
    let s = hand(g, 0, "Loaming Shaman");
    act(g, Action::Cast(s));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::PassPriority);
    }
    act(g, Action::Target(Target::Player(2)));
    let offered = object_targets(g);
    assert!(theirs.iter().all(|c| offered.contains(c)));
    assert!(!offered.contains(&mine) && !offered.contains(&other));
}

/// More cards than fit in 30 slots, and all of them (CR 107.1c).
#[test]
fn loaming_shaman_can_take_a_whole_big_graveyard() {
    let mut g = multi(4);
    let theirs: Vec<ObjId> = (0..100).map(|_| graveyard(&mut g, 2, "Grizzly Bears")).collect();
    let library = g.players[2].library.len();
    loam(&mut g, 2, &theirs);
    run(&mut g, first);
    assert!(g.players[2].graveyard.is_empty());
    assert_eq!(g.players[2].library.len(), library + 100);
}

/// Rulings: with no card chosen the player just shuffles; an illegal player means no effect.
#[test]
fn loaming_shaman_with_no_cards_or_no_player() {
    let mut g = multi(4);
    let card = graveyard(&mut g, 2, "Grizzly Bears");
    let before = g.players[2].library.clone();
    loam(&mut g, 2, &[]);
    run(&mut g, first);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    let after = g.players[2].library.clone();
    assert_eq!(after.len(), before.len());
    assert_ne!(after, before, "shuffled");

    let mut g = multi(4);
    let card = graveyard(&mut g, 2, "Grizzly Bears");
    let before = g.players[2].library.clone();
    loam(&mut g, 2, &[card]);
    put(&mut g, 2, "Spirit of the Hearth"); // "You have hexproof."
    run(&mut g, first);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert_eq!(g.players[2].library, before, "not shuffled");
}

#[test]
fn stalking_vengeance_uses_the_dead_creatures_last_known_power() {
    let mut g = multi(4);
    let sv = put(&mut g, 0, "Stalking Vengeance");
    let bears = put(&mut g, 0, "Grizzly Bears");
    plus(&mut g, bears, 3);
    zap(&mut g, "Murder", bears, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), [40, 40, 40, 35], "2 and three counters");
    // Not an opponent's creature.
    let theirs = put(&mut g, 2, "Grizzly Bears");
    zap(&mut g, "Murder", theirs, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), [40, 40, 40, 35]);
    // One you control but don't own.
    let stolen = put(&mut g, 2, "Colossal Dreadmaw");
    g.objects[stolen.0 as usize].controller = 0;
    zap(&mut g, "Murder", stolen, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), [40, 34, 40, 35]);
    // A planeswalker, but no creature, can be the target.
    let jace = put(&mut g, 2, "Jace Beleren");
    g.objects[jace.0 as usize].loyalty = 5;
    let bears = put(&mut g, 0, "Grizzly Bears");
    zap(&mut g, "Murder", bears, |g: &Game| {
        assert_eq!(object_targets(g), [jace]);
        Action::Target(obj(jace))
    });
    assert_eq!(g.obj(jace).loyalty, 3);
    // "Another": not its own death.
    zap(&mut g, "Murder", sv, pick(vec![Target::Player(3)]));
    assert_eq!(g.obj(sv).zone, Zone::Graveyard);
    assert_eq!(life(&g), [40, 34, 40, 35]);
}

/// They all die at once, Stalking Vengeance too: it still sees the others (CR 603.10a).
#[test]
fn stalking_vengeance_sees_creatures_that_die_with_it() {
    let mut g = multi(4);
    put(&mut g, 0, "Stalking Vengeance");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Colossal Dreadmaw");
    put(&mut g, 1, "Serra Angel");
    cast(&mut g, "Day of Judgment", pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), [40, 40, 40 - 2 - 6, 40]);
}

/// The dead creature deals the damage, so its lifelink and infect count (CR 702.15c, 702.90d).
#[test]
fn stalking_vengeance_keeps_the_dead_creatures_printed_lifelink_and_infect() {
    let mut g = multi(4);
    put(&mut g, 0, "Stalking Vengeance");
    let soldier = put(&mut g, 0, "Bishop's Soldier");
    zap(&mut g, "Murder", soldier, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g), [42, 40, 40, 38]);
    // A token, which is gone altogether.
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.types.creature && d.power == 3 && d.keywords.has(Keywords::LIFELINK))
        .expect("a 3-power token with lifelink");
    let token = g.add_card(0, def, Zone::Battlefield);
    zap(&mut g, "Murder", token, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), [45, 40, 37, 38]);
    // Infect: poison counters, no life lost.
    let corrupter = put(&mut g, 0, "Viridian Corrupter");
    zap(&mut g, "Murder", corrupter, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), [45, 40, 37, 38]);
    assert_eq!(g.players[1].poison, 2);
}

#[test]
fn gate_to_the_afterlife_gains_and_may_loot_for_each_nontoken_creature() {
    let mut g = multi(4);
    put(&mut g, 0, "Gate to the Afterlife");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 2, "Grizzly Bears");
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.types.creature)
        .expect("a creature token");
    g.add_card(0, def, Zone::Battlefield);
    hand(&mut g, 0, "Grizzly Bears");
    let mut asked = 0;
    cast(&mut g, "Day of Judgment", |g: &Game| {
        if matches!(g.decision, Some(Decision::May)) {
            asked += 1;
            return if asked == 1 { Action::Yes } else { Action::No };
        }
        first(g)
    });
    assert_eq!(asked, 2, "not for the token, nor an opponent's creature");
    assert_eq!(life(&g), [42, 40, 40, 40]);
    assert_eq!(hands(&g)[0], 1, "one card, then drew and discarded once");
    assert_eq!(
        g.players[0].graveyard.len(),
        4,
        "two Bears, the sorcery and the discard"
    );
}

/// Ruling: "If Gate to the Afterlife is put into a graveyard at the same time a nontoken creature you
/// control dies, its first ability triggers for that creature."
#[test]
fn gate_to_the_afterlife_sees_a_creature_that_dies_with_it() {
    let mut g = multi(4);
    let gate = put(&mut g, 0, "Gate to the Afterlife");
    put(&mut g, 0, "Grizzly Bears");
    cast(&mut g, "Akroma's Vengeance", no_or_first);
    assert_eq!(g.obj(gate).zone, Zone::Graveyard);
    assert_eq!(life(&g), [41, 40, 40, 40]);
}

#[test]
fn gate_to_the_afterlife_finds_the_gift_in_any_of_the_three_zones() {
    for (from, search_library) in [
        (Zone::Graveyard, false),
        (Zone::Hand, false),
        (Zone::Library, true),
        (Zone::Library, false),
    ] {
        let mut g = multi(4);
        let gate = put(&mut g, 0, "Gate to the Afterlife");
        let gift = g.add_card(0, cid("God-Pharaoh's Gift"), from);
        for _ in 0..5 {
            graveyard(&mut g, 0, "Grizzly Bears");
        }
        graveyard(&mut g, 2, "Grizzly Bears");
        assert!(!can(&g, Action::Activate(gate, 0)), "five creature cards");
        graveyard(&mut g, 0, "Grizzly Bears");
        let mut library = g.players[0].library.clone();
        act(&mut g, Action::Activate(gate, 0));
        assert_eq!(g.obj(gate).zone, Zone::Graveyard, "sacrificed");
        assert_eq!(tapped_lands(&g, 0), 2);
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Pick(gift)) {
                Action::Pick(gift)
            } else if l.contains(&Action::Yes) && search_library {
                Action::Yes
            } else {
                no_or_first(g)
            }
        });
        let found = from != Zone::Library || search_library;
        assert_eq!(g.obj(gift).zone == Zone::Battlefield, found, "{from:?}");
        if search_library {
            library.retain(|&c| c != gift);
            assert_eq!(g.players[0].library.len(), library.len());
            assert_ne!(g.players[0].library, library, "shuffled");
        } else {
            assert_eq!(g.players[0].library, library, "not searched, not shuffled");
        }
    }
}
