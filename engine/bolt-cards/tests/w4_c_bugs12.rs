//! Push 4, lane bugs12: rules fixes. Helpers copied from handoff/push4/test_helpers.rs.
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

/// Seat `p` attacks seat `q` with `c` at its next declare attackers step.
fn attack(g: &mut Game, p: usize, q: usize, c: ObjId) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(p));
    let a = if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    };
    act(g, a);
    act(g, Action::FinishAttacks);
}

/// Attaches `aura` to `to`.
fn attach(g: &mut Game, aura: ObjId, to: ObjId) {
    g.objects[aura.0 as usize].attached_to = Some((to, g.obj(to).zcc));
}

// ---------------------------------------------------------------- 1. Verity Circle

#[test]
fn verity_circle_sees_a_creature_tapped_by_an_ability_as_attackers_are_declared() {
    for n in [2, 4] {
        let mut g = multi(n);
        let circle = put(&mut g, 0, "Verity Circle");
        let attacker = put(&mut g, 1, "Grizzly Bears");
        let other = put(&mut g, 1, "Grizzly Bears");
        turn_of(&mut g, 4, 1);
        let before = g.players[0].hand.len();
        attack(&mut g, 1, 0, attacker);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        assert_eq!(g.step, Step::DeclareAttackers);
        assert!(g.obj(attacker).tapped);
        assert_eq!(g.players[0].hand.len(), before, "declared as an attacker");
        act(&mut g, Action::Activate(circle, 0));
        run(&mut g, |g: &Game| {
            let target = Action::Target(Target::Object(other));
            if g.legal_actions().contains(&target) {
                target
            } else {
                yes_or_first(g)
            }
        });
        assert!(g.obj(other).tapped);
        assert_eq!(g.players[0].hand.len(), before + 1, "tapped by an ability");
    }
}

#[test]
#[ignore = "needs core-w4-bugs13"]
fn verity_circle_sees_the_myr_that_myr_battlesphere_taps() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        put(&mut g, q, "Verity Circle");
        let myr = put(&mut g, 0, "Changeling Outcast"); // a Myr
        let sphere = put(&mut g, 0, "Myr Battlesphere");
        let before = g.players[q].hand.len();
        attack(&mut g, 0, q, sphere);
        run(&mut g, |g: &Game| {
            let pick = Action::Pick(myr);
            if g.legal_actions().contains(&pick) {
                pick
            } else {
                yes_or_first(g)
            }
        });
        assert!(g.obj(myr).tapped);
        assert_eq!(
            g.players[q].hand.len(),
            before + 1,
            "the Myr, not the Battlesphere"
        );
    }
}

// ---------------------------------------------------------------- 4. Alhammarret's Archive with dredge

/// Seat 0 casts Thought Scour at seat 1 with an Archive out and Life from the Loam in the graveyard.
/// `answers`: whether to dredge each time it's asked. Returns (times asked, cards gained in hand).
fn scour_with_archive(n: usize, answers: &[bool]) -> (usize, usize) {
    let mut g = multi(n);
    put(&mut g, 0, "Alhammarret's Archive");
    let loam = graveyard(&mut g, 0, "Life from the Loam");
    let before = g.players[0].hand.len();
    let scour = hand(&mut g, 0, "Thought Scour");
    let mut asked = 0;
    cast_with(&mut g, scour, |g: &Game| {
        if matches!(g.decision, Some(Decision::Dredge { .. })) {
            asked += 1;
            if answers.get(asked - 1) == Some(&true) {
                Action::Pick(loam)
            } else {
                Action::No
            }
        } else {
            pick(vec![Target::Player(1)])(g)
        }
    });
    (asked, g.players[0].hand.len() - before)
}

/// CR 614.5: each of the Archive's two draws may be dredged instead, but isn't doubled again.
#[test]
fn alhammarrets_archive_doubles_once_when_dredge_is_declined() {
    for n in [2, 4] {
        assert_eq!(
            scour_with_archive(n, &[]),
            (3, 2),
            "the draw, then each of the two"
        );
    }
}

#[test]
fn alhammarrets_archive_doubles_once_when_one_of_its_draws_is_dredged() {
    for n in [2, 4] {
        // The Loam comes back instead of the first of the two; the other is one card, not two.
        assert_eq!(scour_with_archive(n, &[false, true]), (2, 2));
        // Dredged before the Archive could apply: no draw is left.
        assert_eq!(scour_with_archive(n, &[true]), (1, 1));
    }
}

#[test]
fn alhammarrets_archive_doubles_each_of_two_draws() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Alhammarret's Archive");
        graveyard(&mut g, 0, "Life from the Loam");
        let before = g.players[0].hand.len();
        for want in [4, 8] {
            let divination = hand(&mut g, 0, "Divination");
            cast_with(&mut g, divination, no_or_first);
            assert_eq!(g.players[0].hand.len(), before + want, "declined every time");
        }
    }
}

// ---------------------------------------------------------------- 5. Token copies: "those tokens plus ..."

/// Seat 0's tokens as it copies its Grizzly Bears, once or (kicked) five times:
/// (Bears, Squirrels, Foods).
fn copied(n: usize, kicked: bool, with: &[&str]) -> (usize, usize, usize) {
    let mut g = multi(n);
    for name in with {
        put(&mut g, 0, name);
    }
    put(&mut g, n - 1, "Peregrin Took"); // another player's doesn't apply
    let bears = put(&mut g, 0, "Grizzly Bears");
    let rite = hand(&mut g, 0, "Rite of Replication");
    let cast = if kicked {
        Action::CastKicked(rite)
    } else {
        Action::Cast(rite)
    };
    act(&mut g, cast);
    run(&mut g, pick(vec![Target::Object(bears)]));
    for q in 1..n {
        assert!(tokens(&g, q, "Food").is_empty() && tokens(&g, q, "Squirrel").is_empty());
    }
    let count = |name| tokens(&g, 0, name).len();
    (count("Grizzly Bears"), count("Squirrel"), count("Food"))
}

#[test]
fn token_copies_come_with_chatterfangs_and_peregrin_tooks_extras() {
    let both = ["Chatterfang, Squirrel General", "Peregrin Took"];
    for n in [2, 4] {
        assert_eq!(copied(n, false, &[]), (1, 0, 0));
        assert_eq!(copied(n, false, &both), (1, 1, 1));
        // One event: a Squirrel for each of the five, but one Food.
        assert_eq!(copied(n, true, &both), (5, 5, 1));
    }
}

#[test]
fn a_doubler_doesnt_double_chatterfangs_squirrels_twice_for_token_copies() {
    let with = ["Chatterfang, Squirrel General", "Parallel Lives"];
    for n in [2, 4] {
        assert_eq!(copied(n, false, &with), (2, 2, 0));
    }
}

#[test]
fn a_token_copy_of_peregrin_took_adds_nothing_to_its_own_creation() {
    for n in [2, 4] {
        let mut g = multi(n);
        let took = put(&mut g, n - 1, "Peregrin Took");
        let rite = hand(&mut g, 0, "Rite of Replication");
        cast_with(&mut g, rite, pick(vec![Target::Object(took)]));
        assert_eq!(tokens(&g, 0, "Peregrin Took").len(), 1);
        assert!(tokens(&g, 0, "Food").is_empty());
    }
}

// ---------------------------------------------------------------- 6. Surveil (already right: lane K)

/// CR 701.25a: the kept cards go back on top in any order. Fixed by lane K before this lane.
#[test]
fn surveil_asks_for_the_order_of_the_kept_cards() {
    for n in [2, 4] {
        for swap in [false, true] {
            let mut g = multi(n);
            let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
            let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
            let elves = g.add_card(0, cid("Llanowar Elves"), Zone::Library); // the top card
            let gaze = hand(&mut g, 0, "Otherworldly Gaze");
            act(&mut g, Action::Cast(gaze));
            advance(&mut g, |g| matches!(g.decision, Some(Decision::Surveil { .. })));
            for a in [Action::No, Action::Yes, Action::No] {
                act(&mut g, a); // the Ring to the graveyard
            }
            assert!(
                matches!(g.decision, Some(Decision::ScryOrder { .. })),
                "{:?}",
                g.decision
            );
            let (top, next) = if swap { (bears, elves) } else { (elves, bears) };
            act(&mut g, Action::Pick(top));
            settle(&mut g);
            assert_eq!(g.obj(ring).zone, Zone::Graveyard);
            assert!(g.players[0].library.ends_with(&[next, top]));
        }
    }
}

// ---------------------------------------------------------------- 7. "Enchant creature you control"

/// Every live Aura whose "enchant" says who controls the permanent; the last one, an opponent.
const AURAS: [&str; 20] = [
    "Aquitect's Defenses",
    "Breath of Fury",
    "Brilliant Wings",
    "Cartouche of Knowledge",
    "Cartouche of Solidarity",
    "Chains of Custody",
    "Dimensional Exile",
    "Emblem of the Warmind",
    "Endless Evil",
    "Faith Unbroken",
    "Hardlight Containment",
    "Kaya's Ghostform",
    "Mantle of the Ancients",
    "Mechanized Production",
    "Necrogen Communion",
    "Ossification",
    "Saving Grace",
    "Sheltered by Ghosts",
    "Super State",
    "Nurgle's Rot",
];

/// Seat 0's `name` on a permanent it can enchant, which `p` controls.
fn enchanted(g: &mut Game, name: &str, p: usize) -> (ObjId, ObjId) {
    let aura = put(g, 0, name);
    let filter = g.def_of(aura).spell.as_ref().expect("an Aura").targets[0];
    let on = if filter.creatures {
        "Grizzly Bears"
    } else if filter.artifacts {
        "Sol Ring"
    } else {
        "Plains"
    };
    let on = put(g, p, on);
    attach(g, aura, on);
    (aura, on)
}

/// CR 303.4c, 704.5m: the enchanted permanent changes control, to a seat that isn't next to its old
/// controller's.
#[test]
fn an_aura_leaves_when_its_permanent_no_longer_has_the_right_controller() {
    for n in [2, 4] {
        for name in AURAS {
            supported(name);
            let mut g = multi(n);
            let (from, to) = if name == "Nurgle's Rot" {
                (far(n), 0)
            } else {
                (0, far(n))
            };
            let (aura, on) = enchanted(&mut g, name, from);
            act(&mut g, Action::PassPriority);
            assert_eq!(g.obj(aura).zone, Zone::Battlefield, "{name}");
            g.objects[on.0 as usize].controller = to;
            act(&mut g, Action::PassPriority);
            assert_eq!(g.obj(aura).zone, Zone::Graveyard, "{name}");
            assert_eq!(g.obj(on).zone, Zone::Battlefield, "{name}");
        }
    }
}

#[test]
fn an_aura_leaves_when_its_own_controller_changes() {
    for n in [2, 4] {
        let mut g = multi(n);
        let (aura, on) = enchanted(&mut g, "Cartouche of Solidarity", 0);
        g.objects[aura.0 as usize].controller = far(n);
        act(&mut g, Action::PassPriority);
        assert_eq!(g.obj(aura).zone, Zone::Graveyard);
        assert_eq!(g.obj(on).zone, Zone::Battlefield);
    }
}

/// Homeward Path gives seat 2 its creature back from seat 0 (four seats: not neighbors).
#[test]
fn an_aura_leaves_when_homeward_path_gives_the_creature_back() {
    for n in [2, 4] {
        let mut g = multi(n);
        let path = put(&mut g, 0, "Homeward Path");
        let (aura, bears) = enchanted(&mut g, "Cartouche of Solidarity", far(n));
        g.objects[bears.0 as usize].controller = 0;
        // A creature that stays seat 0's keeps its own.
        let (kept, mine) = enchanted(&mut g, "Cartouche of Solidarity", 0);
        act(&mut g, Action::Activate(path, 0));
        settle(&mut g);
        assert_eq!(g.obj(bears).controller, far(n));
        assert_eq!(g.obj(aura).zone, Zone::Graveyard);
        assert_eq!((g.power(bears), g.power(mine)), (2, 3));
        assert_eq!(g.obj(kept).zone, Zone::Battlefield);
    }
}

/// "Enchant creature an opponent controls": another opponent's is still an opponent's.
#[test]
fn nurgles_rot_stays_when_another_opponent_takes_the_creature() {
    let mut g = multi(4);
    let (aura, bears) = enchanted(&mut g, "Nurgle's Rot", 1);
    g.objects[bears.0 as usize].controller = 3;
    act(&mut g, Action::PassPriority);
    assert_eq!(g.obj(aura).zone, Zone::Battlefield);
}

/// Kaya's Ghostform returns the creature while it's on it, and not once it has fallen off.
#[test]
fn kayas_ghostform_returns_nothing_after_the_creature_changed_control() {
    for n in [2, 4] {
        for taken in [false, true] {
            let mut g = multi(n);
            let (aura, bears) = enchanted(&mut g, "Kaya's Ghostform", 0);
            if taken {
                g.objects[bears.0 as usize].controller = far(n);
            }
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            cast_with(&mut g, bolt, pick(vec![Target::Object(bears)]));
            assert_eq!(g.obj(aura).zone, Zone::Graveyard);
            assert_eq!(g.obj(bears).zone == Zone::Battlefield, !taken);
        }
    }
}

/// CR 702.11: hexproof stops targeting; it doesn't remove an Aura that's there.
#[test]
fn an_opponents_aura_stays_on_a_creature_that_gains_hexproof() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        let (rot, bears) = enchanted(&mut g, "Nurgle's Rot", q);
        let wings = put(&mut g, q, "Brilliant Wings");
        attach(&mut g, wings, bears);
        act(&mut g, Action::PassPriority);
        assert!(g.keywords(bears).has(Keywords::HEXPROOF));
        assert_eq!(g.obj(rot).zone, Zone::Battlefield);
        assert_eq!(g.obj(wings).zone, Zone::Battlefield);
    }
}

/// CR 702.26g: the Aura phases out and in with the creature.
#[test]
fn a_creature_that_phases_out_keeps_its_aura() {
    for n in [2, 4] {
        let mut g = multi(n);
        let (aura, bears) = enchanted(&mut g, "Cartouche of Solidarity", 0);
        let slip = hand(&mut g, 0, "Slip Out the Back");
        cast_with(&mut g, slip, pick(vec![Target::Object(bears)]));
        assert!(!g.permanents(0).any(|x| x == bears || x == aura), "phased out");
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(g.permanents(0).any(|x| x == bears) && g.permanents(0).any(|x| x == aura));
        assert_eq!(g.obj(aura).attached_to.map(|e| e.0), Some(bears));
        assert_eq!(g.power(bears), 4, "a counter and the Cartouche");
    }
}

// ---------------------------------------------------------------- 8. Distributed counters

/// CR 614.1, 122.6: "that many plus one" once for each creature, however many it's given.
#[test]
fn distributed_counters_are_put_on_each_creature_at_once() {
    for n in [2, 4] {
        for (on_lions, lions_power, bears_power) in [(3, 6, 2), (2, 5, 4)] {
            let mut g = game_with(n, 0);
            for land in [
                "Snow-Covered Forest",
                "Snow-Covered Forest",
                "Snow-Covered Island",
                "Forest",
            ] {
                put(&mut g, 0, land);
            }
            put(&mut g, 0, "Hardened Scales");
            let lions = put(&mut g, 0, "Savannah Lions");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let blessing = hand(&mut g, 0, "Blessing of Frost");
            let before = g.players[0].hand.len();
            let mut picks = 0;
            cast_with(&mut g, blessing, |g: &Game| {
                assert_eq!(g.power(lions), 2, "none until all are distributed");
                picks += 1;
                Action::Pick(if picks <= on_lions { lions } else { bears })
            });
            assert_eq!(picks, 3, "three snow lands paid");
            assert_eq!((g.power(lions), g.power(bears)), (lions_power, bears_power));
            let big = [lions_power, bears_power].iter().filter(|&&p| p >= 4).count();
            assert_eq!(g.players[0].hand.len(), before - 1 + big);
        }
    }
}

// ---------------------------------------------------------------- 9. Two life-gain replacements (a listed cap)

/// CR 616.1: the player who would gain the life chooses which replacement applies first: 5 life is
/// (5 + 1) * 2 = 12 or 5 * 2 + 1 = 11. The engine always takes "plus 1" first, without asking. A listed
/// cap for now; a lane for asking comes later. It's about "plus 1" (Angel of Vitality, Cleric Class)
/// with "twice that much" (Alhammarret's Archive, Boon Reflection, Rhox Faithmender, The Wind
/// Crystal), and those with an opponent's "loses that much life instead" (Plague Drone, Tainted
/// Remedy), which always applies first.
#[test]
fn life_gain_plus_one_applies_before_twice_that_much() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Angel of Vitality");
        put(&mut g, 0, "Alhammarret's Archive");
        let tusk = hand(&mut g, 0, "Thragtusk"); // "you gain 5 life"
        cast_with(&mut g, tusk, first);
        assert_eq!(g.players[0].life, 52);
        put(&mut g, n - 1, "Plague Drone");
        let tusk = hand(&mut g, 0, "Thragtusk");
        cast_with(&mut g, tusk, first);
        assert_eq!(g.players[0].life, 47, "loses 5, not 6, 10 or 12");
    }
}

// ---------------------------------------------------------------- 10. The Golden Throne

/// Seat 0 would have lost: it's still in at 1 life, the Throne exiled, and nobody else is touched.
fn saved(g: &Game, throne: ObjId) {
    assert!(!g.is_over() && !g.players[0].lost && !g.has_left(0));
    assert_eq!(g.obj(throne).zone, Zone::Exile);
    let n = g.n_players();
    assert_eq!(
        life(g),
        (0..n).map(|p| if p == 0 { 1 } else { 40 }).collect::<Vec<_>>()
    );
}

#[test]
fn the_golden_throne_saves_you_from_an_unpaid_pact() {
    for n in [2, 4] {
        for with_throne in [true, false] {
            let mut g = multi(n);
            let pact = hand(&mut g, 0, "Summoner's Pact");
            cast_with(&mut g, pact, first);
            let throne = with_throne.then(|| put(&mut g, 0, "The Golden Throne"));
            advance(&mut g, |g| {
                matches!(g.decision, Some(Decision::PayOrLoseGame { .. }))
            });
            assert_eq!(g.active, 0);
            act(&mut g, Action::No);
            match throne {
                Some(throne) => saved(&g, throne),
                None => assert!(g.is_over() || g.has_left(0)),
            }
        }
    }
}

#[test]
fn the_golden_throne_saves_you_when_nine_lives_leaves() {
    for n in [2, 4] {
        let mut g = multi(n);
        let throne = put(&mut g, 0, "The Golden Throne");
        let lives = [put(&mut g, 0, "Nine Lives"), put(&mut g, 0, "Nine Lives")];
        let disenchant = hand(&mut g, 0, "Disenchant");
        cast_with(&mut g, disenchant, pick(vec![Target::Object(lives[0])]));
        saved(&g, throne);
        // It's gone: the next time is the last.
        let disenchant = hand(&mut g, 0, "Disenchant");
        act(&mut g, Action::Cast(disenchant));
        act(&mut g, Action::Target(Target::Object(lives[1])));
        while !g.is_over() && !g.has_left(0) {
            act(&mut g, Action::PassPriority);
        }
    }
}

#[test]
fn the_golden_throne_saves_you_from_out_of_the_tombs() {
    for n in [2, 4] {
        let mut g = multi(n);
        let throne = put(&mut g, 0, "The Golden Throne");
        put(&mut g, 0, "Out of the Tombs");
        let library = std::mem::take(&mut g.players[0].library);
        for c in library {
            g.objects[c.0 as usize].zone = Zone::Exile;
        }
        let scour = hand(&mut g, 0, "Thought Scour");
        cast_with(&mut g, scour, pick(vec![Target::Player(1)]));
        saved(&g, throne);
    }
}
