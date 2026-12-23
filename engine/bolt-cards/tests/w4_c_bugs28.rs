//! Cards push 4, lane bugs28: "this creature" is the object the ability came from (CR 400.7;
//! bolt-core game/w4c_bugs28.rs). Helpers copied from tests/w3_s18.rs.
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
    Action, CommanderOptions, Decision, Event, Game, Keywords, ObjId, Pending, PlayerId, SecretChoice, Step,
    Target, Zone,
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
    game_of(set("CMD").unwrap().defs.clone(), n, k)
}

/// `game_with` on the cards `defs`, the CMD pool's with some changed.
fn game_of(defs: std::sync::Arc<Vec<bolt_core::card::CardDef>>, n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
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

/// An ability of a permanent that does something to that permanent, and how to get it there.
struct Case {
    effect: &'static str,
    card: &'static str,
    /// What the permanent looks like before.
    before: fn(&mut Game, ObjId),
    /// Gets the ability onto the stack.
    start: fn(&mut Game, ObjId),
    how: Blink,
    /// Nothing in the game cares about a spell cast or another creature blinked.
    quiet: bool,
}

/// What exiles the permanent and returns it at once.
#[derive(Clone, Copy, PartialEq)]
enum Blink {
    Scrollshift,
    /// Lands: with a Plains as its other target.
    GhostlyFlicker,
    /// Planeswalkers: Displacer Kitten's trigger.
    Kitten,
}

fn nothing(_: &mut Game, _: ObjId) {}

/// Activates the ability of `id` that isn't a mana ability.
fn activate(g: &mut Game, id: ObjId) {
    let l = g.legal_actions();
    let a = l
        .iter()
        .copied()
        .find(|a| matches!(*a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if x == id))
        .unwrap_or_else(|| panic!("{} can't be activated: {l:?}", g.def_of(id).name));
    act(g, a);
}

fn play_land(g: &mut Game, name: &str) {
    let c = hand(g, 0, name);
    act(g, Action::PlayLand(c));
}

fn on_stack(g: &Game, id: ObjId) -> usize {
    g.items.iter().filter(|i| i.source == id).count()
}

/// Until an ability of `id` is on the stack and seat 0 has priority.
fn until_there(g: &mut Game, id: ObjId) {
    let mut guard = 0;
    while on_stack(g, id) == 0 || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 100, "{}: {:?}", g.def_of(id).name, g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Exiles `id` and returns it, with what's on the stack still there. It's tapped or not as before.
fn blink(g: &mut Game, id: ObjId, how: Blink) {
    let (zcc, tapped) = (g.obj(id).zcc, g.obj(id).tapped);
    let below = g.items.len();
    let mut want = vec![Target::Object(id)];
    if how == Blink::GhostlyFlicker {
        want.extend(named(g, 0, "Plains").into_iter().map(Target::Object));
    }
    if how == Blink::Kitten {
        put(g, 0, "Displacer Kitten");
    }
    let name = if how == Blink::GhostlyFlicker {
        "Ghostly Flicker"
    } else {
        "Scrollshift"
    };
    supported(name);
    let c = hand(g, 0, name);
    let mut f = pick(want);
    act(g, Action::Cast(c));
    let mut guard = 0;
    while g.items.len() > below || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 100, "{:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    assert_eq!(g.obj(id).zone, Zone::Battlefield);
    assert_ne!(g.obj(id).zcc, zcc, "a new object");
    g.objects[id.0 as usize].tapped = tapped;
}

/// Everything an ability of the table can change about its source.
fn look(g: &Game, id: ObjId) -> String {
    let o = g.obj(id);
    let creature = o.zone == Zone::Battlefield && g.types_of(id).creature;
    let size = if creature {
        (g.power(id), g.toughness(id))
    } else {
        (0, 0)
    };
    format!(
        "{:?} tapped {} creature {creature} {size:?} {:?} counters {} {} loyalty {} level {} attached {} shields {}",
        o.zone,
        o.tapped,
        g.keywords(id),
        o.counters,
        o.kind_counters,
        o.loyalty,
        o.class_level,
        o.attached_to.is_some(),
        o.regen_shields.1
    )
}

fn cases() -> Vec<Case> {
    let case = |effect, card, start: fn(&mut Game, ObjId)| Case {
        effect,
        card,
        before: nothing,
        start,
        how: Blink::Scrollshift,
        quiet: true,
    };
    vec![
        case("PumpSelf", "Furnace Whelp", activate),
        case("GrantSelf", "Gearseeker Serpent", activate),
        case("CrewedSelf", "Smuggler's Copter", |g, id| {
            put(g, 0, "Savannah Lions");
            activate(g, id);
        }),
        Case {
            before: |g, id| g.objects[id.0 as usize].tapped = true,
            ..case("UntapSelf", "Grim Monolith", activate)
        },
        case("Attach", "Bloodthirsty Blade", |g, id| {
            let q = g.n_players() - 1;
            put(g, q, "Grizzly Bears");
            activate(g, id);
        }),
        Case {
            how: Blink::GhostlyFlicker,
            ..case("SacrificeSource", "City of Traitors", |g, _| {
                play_land(g, "Forest")
            })
        },
        case("BounceSelf", "Wydwen, the Biting Gale", activate),
        Case {
            how: Blink::GhostlyFlicker,
            ..case("BecomeCreatureUntilEotWith", "Mutavault", activate)
        },
        case("ClassLevelUp", "Barbarian Class", activate),
        case("RegenerateSelf", "Troll Ascetic", activate),
        case("CountersSelfAmount", "Ageless Entity", |g, _| {
            play_land(g, "Radiant Fountain");
        }),
        case("TapSelf", "Seasoned Hallowblade", |g, id| {
            hand(g, 0, "Forest");
            activate(g, id);
        }),
        case("AdaptSelf", "Sharktocrab", activate),
        Case {
            before: |g, id| g.objects[id.0 as usize].counters = 3,
            ..case("DoubleCountersSelf", "Mossborn Hydra", |g, _| {
                play_land(g, "Forest")
            })
        },
        Case {
            before: |g, id| g.objects[id.0 as usize].loyalty = 3,
            how: Blink::Kitten,
            ..case("LoyaltySelf", "Nissa of Shadowed Boughs", |g, _| {
                play_land(g, "Forest")
            })
        },
    ]
}

/// The game with `case`'s permanent, and its ability on the stack if it was `started`.
fn begin(n: usize, case: &Case, started: bool) -> (Game, ObjId) {
    supported(case.card);
    let mut g = multi(n);
    let id = put(&mut g, 0, case.card);
    (case.before)(&mut g, id);
    if started {
        (case.start)(&mut g, id);
        until_there(&mut g, id);
        assert_eq!(on_stack(&g, id), 1, "{}", case.card);
    }
    (g, id)
}

/// CR 400.7: an ability that says "this creature" can't find the new object its source became after
/// it left and came back. That one looks as it does with no ability resolving at all.
#[test]
fn an_ability_about_its_source_does_nothing_to_the_new_object() {
    does_nothing_to_the_new_object(cases);
}

fn does_nothing_to_the_new_object(cases: fn() -> Vec<Case>) {
    for n in [2, 4] {
        for case in cases() {
            let (mut g, id) = begin(n, &case, true);
            blink(&mut g, id, case.how);
            assert_eq!(on_stack(&g, id), 1, "{}: still to resolve", case.card);
            settle(&mut g);
            let (mut h, there) = begin(n, &case, false);
            blink(&mut h, there, case.how);
            settle(&mut h);
            assert_eq!(
                look(&g, id),
                look(&h, there),
                "{n} seats: {} of {}",
                case.effect,
                case.card
            );
        }
    }
}

/// Nothing changes while the source stays: not with something else blinked in response, and not for
/// a source that was blinked before the ability was activated or triggered.
#[test]
fn an_ability_about_its_source_works_while_the_source_stays() {
    works_while_the_source_stays(cases);
}

fn works_while_the_source_stays(cases: fn() -> Vec<Case>) {
    for n in [2, 4] {
        for case in cases() {
            let what = format!("{n} seats: {} of {}", case.effect, case.card);
            let (g, id) = begin(n, &case, false);
            let before = look(&g, id);
            let (mut g, id) = begin(n, &case, true);
            settle(&mut g);
            let after = look(&g, id);
            assert_ne!(before, after, "{what}");

            if case.quiet {
                let (mut g, id) = begin(n, &case, true);
                let bears = put(&mut g, 0, "Grizzly Bears");
                blink(&mut g, bears, Blink::Scrollshift);
                settle(&mut g);
                assert_eq!(look(&g, id), after, "{what}, with the Bears blinked");
            }

            let (mut g, id) = begin(n, &case, false);
            blink(&mut g, id, case.how);
            g.objects[id.0 as usize].since_turn = 0;
            (case.before)(&mut g, id);
            (case.start)(&mut g, id);
            until_there(&mut g, id);
            settle(&mut g);
            assert_eq!(look(&g, id), after, "{what}, blinked before");
        }
    }
}

/// "You may sacrifice this enchantment. If you do": the new object can't be sacrificed for it, and
/// neither can one that has left.
#[test]
fn angelic_renewal_returns_nothing_once_it_has_left() {
    for n in [2, 4] {
        for (reply, returned) in [("", true), ("Scrollshift", false), ("Disenchant", false)] {
            let mut g = multi(n);
            supported("Angelic Renewal");
            let renewal = put(&mut g, 0, "Angelic Renewal");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let kill = hand(&mut g, 0, "Hero's Downfall");
            act(&mut g, Action::Cast(kill));
            let mut f = pick(vec![Target::Object(bears)]);
            let mut guard = 0;
            while on_stack(&g, renewal) == 0 || g.pending != Pending::Priority(0) {
                guard += 1;
                assert!(guard < 100, "{:?}", g.pending);
                let a = match g.pending {
                    Pending::Priority(_) => Action::PassPriority,
                    _ => f(&g),
                };
                act(&mut g, a);
            }
            assert_eq!(g.obj(bears).zone, Zone::Graveyard);
            if !reply.is_empty() {
                let c = hand(&mut g, 0, reply);
                act(&mut g, Action::Cast(c));
            }
            let mut f = pick(vec![Target::Object(renewal)]);
            run(&mut g, |g| {
                if g.legal_actions().contains(&Action::Yes) {
                    Action::Yes
                } else {
                    f(g)
                }
            });
            let want = |there: bool| if there { Zone::Battlefield } else { Zone::Graveyard };
            assert_eq!(g.obj(bears).zone, want(returned), "{n} seats, {reply}");
            assert_eq!(
                g.obj(renewal).zone,
                want(reply == "Scrollshift"),
                "{n} seats, {reply}"
            );
        }
    }
}

// ---- The same for the effects in the lanes' own files (lane bugs30) ----

fn lane_cases() -> Vec<Case> {
    let case = |effect, card, start: fn(&mut Game, ObjId)| Case {
        effect,
        card,
        before: nothing,
        start,
        how: Blink::Scrollshift,
        quiet: true,
    };
    vec![
        case("ReconfigureAttach", "Komainu Battle Armor", |g, id| {
            put(g, 0, "Savannah Lions");
            activate(g, id);
        }),
        case("PumpSelfBySacrificedPower", "Dina, Soul Steeper", |g, id| {
            put(g, 0, "Savannah Lions");
            activate(g, id);
        }),
        Case {
            quiet: false, // it triggers for Scrollshift too
            ..case("CountersSelfPerExtraColors", "Ramos, Dragon Engine", |g, _| {
                let c = hand(g, 0, "Wydwen, the Biting Gale"); // blue and black
                act(g, Action::Cast(c));
            })
        },
        case(
            "SacrificeAnotherArtifactElseTapLose",
            "Rust Elemental",
            |g, id| {
                advance(g, |g| on_stack(g, id) > 0 && g.pending == Pending::Priority(0));
            },
        ),
        Case {
            before: |g, id| g.objects[id.0 as usize].kind_counters = 1,
            how: Blink::GhostlyFlicker,
            ..case("KindCountersSelfX", "Blast Zone", |g, id| {
                let a = g
                    .legal_actions()
                    .into_iter()
                    .find(|a| matches!(*a, Action::ActivateX { id: x, x: 1, .. } if x == id))
                    .expect("Blast Zone with X = 1");
                act(g, a);
                g.objects[id.0 as usize].tapped = false; // its cost isn't what's compared
            })
        },
    ]
}

#[test]
fn a_lanes_ability_about_its_source_does_nothing_to_the_new_object() {
    does_nothing_to_the_new_object(lane_cases);
}

#[test]
fn a_lanes_ability_about_its_source_works_while_the_source_stays() {
    works_while_the_source_stays(lane_cases);
}

/// The rest of an ability that does more than change its source still happens: Rust Elemental's
/// controller loses the 4 life, whether or not it's there to be tapped.
#[test]
fn rust_elementals_controller_still_loses_life() {
    for n in [2, 4] {
        for blinked in [false, true] {
            let case = lane_cases()
                .into_iter()
                .find(|c| c.card == "Rust Elemental")
                .unwrap();
            let (mut g, id) = begin(n, &case, true);
            let before = life(&g)[0];
            if blinked {
                blink(&mut g, id, case.how);
            }
            settle(&mut g);
            assert_eq!(life(&g)[0], before - 4, "{n} seats, {blinked}");
            assert_eq!(g.obj(id).tapped, !blinked, "{n} seats");
        }
    }
}

/// "For as long as this creature remains on the battlefield" (CR 611.2b) is over before it starts
/// when Sower of Temptation has left: only the new one's own trigger takes a creature.
#[test]
fn a_blinked_sower_of_temptation_takes_one_creature() {
    for n in [2, 4] {
        for blinked in [false, true] {
            supported("Sower of Temptation");
            let mut g = multi(n);
            let q = n - 1;
            let first_one = put(&mut g, q, "Grizzly Bears");
            let second = put(&mut g, q, "Savannah Lions");
            let sower = hand(&mut g, 0, "Sower of Temptation");
            act(&mut g, Action::Cast(sower));
            let mut f = pick(vec![Target::Object(first_one)]);
            let mut guard = 0;
            while on_stack(&g, sower) == 0
                || g.obj(sower).zone != Zone::Battlefield
                || g.pending != Pending::Priority(0)
            {
                guard += 1;
                assert!(guard < 100, "{:?}", g.pending);
                let a = match g.pending {
                    Pending::Priority(_) => Action::PassPriority,
                    _ => f(&g),
                };
                act(&mut g, a);
            }
            if blinked {
                let c = hand(&mut g, 0, "Cloudshift");
                act(&mut g, Action::Cast(c));
                act(&mut g, Action::Target(Target::Object(sower)));
            }
            run(&mut g, pick(vec![Target::Object(second)]));
            let whose = |x: ObjId| g.obj(x).controller;
            assert_eq!(whose(first_one), if blinked { q } else { 0 }, "{n} seats");
            assert_eq!(whose(second), if blinked { 0 } else { q }, "{n} seats");
        }
    }
}

/// "Sacrifice it unless you pay {1}": the first land's trigger asks nothing about the new one, which
/// has its own.
#[test]
fn a_blinked_rupture_spire_is_paid_for_once() {
    for n in [2, 4] {
        for blinked in [false, true] {
            supported("Rupture Spire");
            let mut g = multi(n);
            let spire = hand(&mut g, 0, "Rupture Spire");
            act(&mut g, Action::PlayLand(spire));
            until_there(&mut g, spire);
            let mut want = vec![Target::Object(spire)];
            want.extend(named(&g, 0, "Plains").into_iter().map(Target::Object));
            if blinked {
                let c = hand(&mut g, 0, "Ghostly Flicker");
                act(&mut g, Action::Cast(c));
            }
            let mut asked = 0;
            let mut f = pick(want);
            run(&mut g, |g| {
                if matches!(g.decision, Some(Decision::PayUpkeep { .. })) {
                    asked += 1;
                    return Action::Yes;
                }
                f(g)
            });
            assert_eq!(asked, 1, "{n} seats, {blinked}");
            assert_eq!(g.obj(spire).zone, Zone::Battlefield, "{n} seats, {blinked}");
        }
    }
}

/// An ability is of the object that was there as it triggered (CR 603.2, 400.7), also when that one
/// leaves before the trigger is put on the stack: Ageless Entity sees the life gained by a spell
/// that then blinks it. (Cloudshift with "You gain 2 life" before its own text.)
#[test]
fn a_trigger_is_its_first_objects_when_it_leaves_before_the_stack() {
    for n in [2, 4] {
        for blinked in [false, true] {
            let mut defs = (*set("CMD").unwrap().defs).clone();
            let spell = defs[cid("Cloudshift")].spell.as_mut().unwrap();
            spell.effects.insert(
                0,
                bolt_core::effect::Effect::GainLife {
                    who: bolt_core::effect::Who::You,
                    n: 2,
                },
            );
            let mut g = game_of(std::sync::Arc::new(defs), n, 5);
            let entity = put(&mut g, 0, "Ageless Entity");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let c = hand(&mut g, 0, "Cloudshift");
            act(&mut g, Action::Cast(c));
            let at = if blinked { entity } else { bears };
            act(&mut g, Action::Target(Target::Object(at)));
            settle(&mut g);
            assert_eq!(life(&g)[0], 42, "{n} seats");
            assert_eq!(g.obj(entity).zone, Zone::Battlefield);
            let want = if blinked { 0 } else { 2 };
            assert_eq!(g.obj(entity).counters, want, "{n} seats, {blinked}");
        }
    }
}

// ---- Lane bugs39: what the source last was (CR 608.2h), and effects only partly about it ----

/// Answers a target or a choice of a permanent with the first of `want` offered, "yes" where that's
/// an answer, else "no", else the first legal action.
fn answer(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .flat_map(|&x| [Action::Target(Target::Object(x)), Action::Pick(x)])
            .chain([Action::Yes, Action::No])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// Seat 0 casts `name` and it resolves, with what was on the stack still there.
fn respond(g: &mut Game, name: &str, mut f: impl FnMut(&Game) -> Action) {
    supported(name);
    let below = g.items.len();
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    let mut guard = 0;
    while g.obj(c).zone != Zone::Graveyard || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 100, "{:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    assert!(g.items.len() >= below, "what was there is still to resolve");
}

/// `id` attacks seat 1 alone; its trigger is on the stack.
fn attack_with(g: &mut Game, id: ObjId) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let a = if g.n_players() == 2 {
        Action::Attack(id)
    } else {
        Action::AttackPlayer(id, 1)
    };
    act(g, a);
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
    let mut f = answer(vec![]);
    let mut guard = 0;
    while on_stack(g, id) == 0 || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 100, "{:?}", g.pending);
        let l = g.legal_actions();
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ if l.contains(&Action::Target(Target::Player(1))) => Action::Target(Target::Player(1)),
            _ => f(g),
        };
        act(g, a);
    }
}

fn next_upkeep(g: &mut Game, id: ObjId) {
    advance(g, |g| on_stack(g, id) > 0 && g.pending == Pending::Priority(0));
}

/// Seat 0 casts the permanent `name` and it resolves; its trigger for entering is on the stack.
fn enter(g: &mut Game, name: &str, mut f: impl FnMut(&Game) -> Action) -> ObjId {
    let id = hand(g, 0, name);
    act(g, Action::Cast(id));
    let mut guard = 0;
    while g.obj(id).zone != Zone::Battlefield || on_stack(g, id) == 0 || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 100, "{name}: {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    id
}

fn opponents_life(g: &Game) -> i32 {
    -life(g)[1..].iter().sum::<i32>()
}

fn opponents_milled(g: &Game) -> i32 {
    (1..g.n_players())
        .map(|q| g.players[q].graveyard.len() as i32)
        .sum()
}

/// An ability that counts something about its source.
struct LookUp {
    card: &'static str,
    /// +1/+1 counters on it: what tells the old object from the new one.
    counters: i32,
    start: fn(&mut Game, ObjId),
    /// What it counts.
    of: fn(&Game, ObjId) -> i32,
    /// What it does with that number.
    did: fn(&Game) -> i32,
    /// How much more it is if the source stays: the ability puts a counter on it first.
    grows: i32,
}

fn look_ups() -> Vec<LookUp> {
    let power: fn(&Game, ObjId) -> i32 = |g, id| g.power(id);
    let counters: fn(&Game, ObjId) -> i32 = |g, id| g.obj(id).counters;
    let attack: fn(&mut Game, ObjId) = attack_with;
    vec![
        LookUp {
            card: "Marionette Master",
            counters: 5,
            start: |g, id| {
                let ring = put(g, 0, "Sol Ring");
                let c = hand(g, 0, "Disenchant");
                act(g, Action::Cast(c));
                act(g, Action::Target(Target::Object(ring)));
                until_there(g, id);
            },
            of: power,
            did: opponents_life,
            grows: 0,
        },
        LookUp {
            card: "Savannah Lions", // with Phenax's ability
            counters: 3,
            start: |g, id| {
                put(g, 0, "Phenax, God of Deception");
                activate(g, id);
                act(g, Action::Target(Target::Player(1)));
            },
            of: |g, id| g.toughness(id),
            did: opponents_milled,
            grows: 0,
        },
        LookUp {
            card: "Mycoloth",
            counters: 3,
            start: next_upkeep,
            of: counters,
            did: |g| tokens(g, 0, "Saproling").len() as i32,
            grows: 0,
        },
        LookUp {
            card: "Rampaging Aetherhood",
            counters: 3,
            start: next_upkeep,
            of: power,
            did: |g| g.players[0].energy as i32,
            grows: 0,
        },
        LookUp {
            card: "Krenko, Tin Street Kingpin",
            counters: 3,
            start: attack,
            of: power,
            did: |g| tokens(g, 0, "Goblin").len() as i32,
            grows: 1,
        },
        LookUp {
            card: "Anim Pakal, Thousandth Moon",
            counters: 3,
            start: attack,
            of: counters,
            did: |g| tokens(g, 0, "Gnome").len() as i32,
            grows: 1,
        },
        LookUp {
            card: "Cloud, Ex-SOLDIER", // two Treasures if its power is 7 or greater
            counters: 3,
            start: attack,
            of: |g, id| if g.power(id) >= 7 { 2 } else { 0 },
            did: |g| tokens(g, 0, "Treasure").len() as i32,
            grows: 0,
        },
        LookUp {
            card: "Veteran Ice Climber",
            counters: 3,
            start: attack,
            of: power,
            did: opponents_milled,
            grows: 0,
        },
    ]
}

/// CR 608.2h: an ability that asks something about its source uses what that object last was once it
/// has left, also when the card is back as a new object (CR 400.7), whose numbers aren't asked.
#[test]
fn a_look_up_uses_what_the_old_object_last_was() {
    for n in [2, 4] {
        for look in look_ups() {
            for blinked in [false, true] {
                let what = format!("{n} seats, blinked {blinked}: {}", look.card);
                supported(look.card);
                let mut g = multi(n);
                let id = put(&mut g, 0, look.card);
                g.objects[id.0 as usize].counters = look.counters;
                (look.start)(&mut g, id);
                assert_eq!(on_stack(&g, id), 1, "{what}");
                let mut want = (look.of)(&g, id);
                let before = (look.did)(&g);
                if blinked {
                    blink(&mut g, id, Blink::Scrollshift);
                    assert_ne!((look.of)(&g, id), want, "{what}: it would show");
                } else {
                    want += look.grows;
                }
                // Rampaging Aetherhood's energy isn't paid.
                run(&mut g, no_or_first);
                assert_eq!((look.did)(&g) - before, want, "{what}");
            }
        }
    }
}

/// "When this leaves the battlefield" is about the object that left (CR 603.10a), also when the card
/// is back before the trigger is put on the stack, as after any blink that returns it at once.
#[test]
fn a_leave_trigger_uses_what_left_after_a_blink() {
    for n in [2, 4] {
        for card in ["Rapacious Guest", "Ukkima, Stalking Shadow"] {
            supported(card);
            let mut g = multi(n);
            let id = put(&mut g, 0, card);
            g.objects[id.0 as usize].counters = 3;
            let before = opponents_life(&g);
            let c = hand(&mut g, 0, "Scrollshift");
            act(&mut g, Action::Cast(c));
            run(&mut g, |g| {
                let l = g.legal_actions();
                [Target::Object(id), Target::Player(1)]
                    .map(Action::Target)
                    .into_iter()
                    .find(|a| l.contains(a))
                    .unwrap_or(l[0])
            });
            assert_eq!(g.obj(id).zone, Zone::Battlefield);
            assert_eq!(g.power(id), 2, "a new one, without counters");
            assert_eq!(opponents_life(&g) - before, 5, "{n} seats: {card}");
        }
    }
}

/// Mantle of the Ancients: "enchanted creature" is the one it last enchanted, not the one the card
/// enchants now that it's back.
#[test]
fn a_blinked_mantle_returns_equipment_to_the_creature_it_enchanted() {
    for n in [2, 4] {
        for reply in ["", "Scrollshift", "Disenchant"] {
            supported("Mantle of the Ancients");
            let mut g = multi(n);
            let lions = put(&mut g, 0, "Savannah Lions");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let boots = graveyard(&mut g, 0, "Swiftfoot Boots");
            let mantle = enter(&mut g, "Mantle of the Ancients", answer(vec![lions, boots]));
            assert_eq!(g.obj(mantle).attached_to.map(|a| a.0), Some(lions));
            if !reply.is_empty() {
                respond(&mut g, reply, answer(vec![mantle, bears]));
            }
            // The new Mantle's own trigger returns nothing.
            run(&mut g, answer(vec![]));
            let on = |x: ObjId| g.obj(x).attached_to.map(|a| a.0);
            assert_eq!(on(boots), Some(lions), "{n} seats, {reply}");
            let mantle_on = match reply {
                "" => Some(lions),
                "Scrollshift" => Some(bears),
                _ => None,
            };
            assert_eq!(on(mantle), mantle_on, "{n} seats, {reply}");
        }
    }
}

/// Skyclave Apparition: the token is for the card the one that left exiled.
#[test]
fn a_blinked_skyclave_apparition_pays_for_what_the_first_one_exiled() {
    for n in [2, 4] {
        supported("Skyclave Apparition");
        let mut g = multi(n);
        let q = n - 1;
        let signet = put(&mut g, q, "Arcane Signet"); // mana value 2
        let lions = put(&mut g, q, "Savannah Lions"); // mana value 1
        let a = hand(&mut g, 0, "Skyclave Apparition");
        cast_with(&mut g, a, answer(vec![signet]));
        assert_eq!(g.obj(signet).zone, Zone::Exile);
        let sizes = |g: &Game| -> Vec<i32> {
            let made = tokens(g, q, "Illusion");
            made.into_iter().map(|x| g.power(x)).collect()
        };
        let c = hand(&mut g, 0, "Scrollshift");
        cast_with(&mut g, c, answer(vec![a, lions]));
        assert_eq!(g.obj(lions).zone, Zone::Exile, "{n} seats");
        assert_eq!(sizes(&g), [2], "{n} seats: for the Signet");
        let kill = hand(&mut g, 0, "Hero's Downfall");
        cast_with(&mut g, kill, answer(vec![a]));
        assert_eq!(sizes(&g), [2, 1], "{n} seats: for the Lions");
    }
}

/// Blinked in response to its first trigger, which still exiles something: the new Apparition
/// pays for what it exiled itself, and only for that.
#[test]
fn a_new_skyclave_apparition_isnt_linked_to_what_the_old_ones_trigger_exiled() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n - 1;
        let signet = put(&mut g, q, "Arcane Signet");
        let lions = put(&mut g, q, "Savannah Lions");
        let a = enter(&mut g, "Skyclave Apparition", answer(vec![signet]));
        respond(&mut g, "Scrollshift", answer(vec![a, lions]));
        run(&mut g, answer(vec![lions]));
        for x in [signet, lions] {
            assert_eq!(g.obj(x).zone, Zone::Exile, "{n} seats");
        }
        assert!(tokens(&g, q, "Illusion").is_empty(), "nothing exiled as it left");
        let kill = hand(&mut g, 0, "Hero's Downfall");
        cast_with(&mut g, kill, answer(vec![a]));
        let made = tokens(&g, q, "Illusion");
        assert_eq!(made.len(), 1, "{n} seats");
        assert_eq!(g.power(made[0]), 1, "{n} seats: for the Lions");
    }
}

/// CR 610.3c: "until this creature leaves the battlefield" exiles nothing once it has left, also
/// when the card is back: only the new one's own trigger exiles something.
#[test]
fn a_blinked_banisher_priest_exiles_one_creature() {
    for n in [2, 4] {
        for blinked in [false, true] {
            supported("Banisher Priest");
            let mut g = multi(n);
            let q = n - 1;
            let bears = put(&mut g, q, "Grizzly Bears");
            let lions = put(&mut g, q, "Savannah Lions");
            let priest = enter(&mut g, "Banisher Priest", answer(vec![bears]));
            if blinked {
                respond(&mut g, "Scrollshift", answer(vec![priest, lions]));
            }
            run(&mut g, answer(vec![lions]));
            let gone = |x: ObjId| g.obj(x).zone == Zone::Exile;
            assert_eq!((gone(bears), gone(lions)), (!blinked, blinked), "{n} seats");
        }
    }
}

/// Combat Celebrant: "untap all other creatures you control" untaps the one that's back too, which
/// isn't the exerted one.
#[test]
fn a_blinked_combat_celebrant_isnt_exerted() {
    for n in [2, 4] {
        for blinked in [false, true] {
            supported("Combat Celebrant");
            let mut g = multi(n);
            let c = put(&mut g, 0, "Combat Celebrant");
            let lions = put(&mut g, 0, "Savannah Lions");
            g.objects[lions.0 as usize].tapped = true;
            attack_with(&mut g, c);
            if blinked {
                blink(&mut g, c, Blink::Scrollshift);
                assert!(g.obj(c).tapped, "as `blink` leaves it");
            }
            run(&mut g, yes_or_first);
            assert!(!g.obj(lions).tapped, "{n} seats, {blinked}");
            assert_eq!(g.obj(c).tapped, !blinked, "{n} seats");
            assert_eq!(g.obj(c).skip_untap, !blinked, "{n} seats");
        }
    }
}

/// "Sacrifice a creature. If you can't, sacrifice this artifact", "sacrifice this unless you
/// sacrifice a land": the new object isn't the one to sacrifice.
#[test]
fn an_upkeep_sacrifice_doesnt_take_the_new_object() {
    for n in [2, 4] {
        for card in ["Eldrazi Monument", "The Gitrog Monster"] {
            for blinked in [false, true] {
                supported(card);
                let mut g = multi(n);
                let id = put(&mut g, 0, card);
                next_upkeep(&mut g, id);
                if card == "Eldrazi Monument" {
                    assert_eq!(g.creatures(0).count(), 0, "nothing else to sacrifice");
                }
                let lands = |g: &Game| g.permanents(0).filter(|&x| g.types_of(x).land).count();
                let before = lands(&g);
                if blinked {
                    blink(&mut g, id, Blink::Scrollshift);
                }
                run(&mut g, no_or_first);
                let want = if blinked {
                    Zone::Battlefield
                } else {
                    Zone::Graveyard
                };
                assert_eq!(g.obj(id).zone, want, "{n} seats: {card}");
                assert_eq!(lands(&g), before, "{n} seats: {card}");
            }
        }
    }
}

/// The rest of the ability still happens: Scavenging Ooze's controller gains the life.
#[test]
fn scavenging_ooze_gains_life_without_the_counter() {
    for n in [2, 4] {
        for blinked in [false, true] {
            supported("Scavenging Ooze");
            let mut g = multi(n);
            let ooze = put(&mut g, 0, "Scavenging Ooze");
            let bears = graveyard(&mut g, 1, "Grizzly Bears");
            activate(&mut g, ooze);
            act(&mut g, Action::Target(Target::Object(bears)));
            until_there(&mut g, ooze);
            if blinked {
                blink(&mut g, ooze, Blink::Scrollshift);
            }
            settle(&mut g);
            assert_eq!(g.obj(bears).zone, Zone::Exile);
            assert_eq!(life(&g)[0], 41, "{n} seats, {blinked}");
            assert_eq!(g.obj(ooze).counters, i32::from(!blinked), "{n} seats");
        }
    }
}

/// "If this is the first time this ability has resolved this turn" (Teething Wurmlet) counts for each
/// object on its own (CR 400.7): the old one's ability puts no counter on the new one and isn't
/// one of its times, and the new one's first time is its own.
#[test]
fn a_blinked_teething_wurmlet_counts_its_own_resolutions() {
    for n in [2, 4] {
        for (in_response, between) in [(false, false), (true, false), (false, true)] {
            let what = format!("{n} seats, in response {in_response}, between {between}");
            supported("Teething Wurmlet");
            let mut g = multi(n);
            let w = put(&mut g, 0, "Teething Wurmlet");
            let ring = hand(&mut g, 0, "Sol Ring");
            act(&mut g, Action::Cast(ring));
            while g.obj(ring).zone != Zone::Battlefield || g.pending != Pending::Priority(0) {
                act(&mut g, Action::PassPriority);
            }
            assert_eq!(on_stack(&g, w), 1, "{what}");
            if in_response {
                blink(&mut g, w, Blink::Scrollshift);
            }
            settle(&mut g);
            assert_eq!(life(&g)[0], 41, "{what}");
            assert_eq!(g.obj(w).counters, i32::from(!in_response), "{what}");
            if between {
                blink(&mut g, w, Blink::Scrollshift);
            }
            let ring = hand(&mut g, 0, "Sol Ring");
            cast_with(&mut g, ring, first);
            assert_eq!(life(&g)[0], 42, "{what}");
            assert_eq!(g.obj(w).counters, 1, "{what}");
        }
    }
}

/// "Return target creature card to the battlefield and attach this Equipment to it": the card
/// returns without the Equipment (CR 608.2c), and the new Equipment is attached by its own trigger.
#[test]
fn a_blinked_pre_war_formalwear_returns_both_creatures() {
    for n in [2, 4] {
        for reply in ["", "Scrollshift", "Disenchant"] {
            supported("Pre-War Formalwear");
            let mut g = multi(n);
            let bears = graveyard(&mut g, 0, "Grizzly Bears");
            let lions = graveyard(&mut g, 0, "Savannah Lions");
            let suit = enter(&mut g, "Pre-War Formalwear", answer(vec![bears]));
            if !reply.is_empty() {
                respond(&mut g, reply, answer(vec![suit, lions]));
            }
            run(&mut g, answer(vec![lions]));
            assert_eq!(g.obj(bears).zone, Zone::Battlefield, "{n} seats, {reply}");
            let (on, back) = match reply {
                "" => (Some(bears), false),
                "Scrollshift" => (Some(lions), true),
                _ => (None, false),
            };
            assert_eq!(g.obj(suit).attached_to.map(|a| a.0), on, "{n} seats, {reply}");
            assert_eq!(g.obj(lions).zone == Zone::Battlefield, back, "{n} seats, {reply}");
            assert_eq!(g.power(bears), if reply.is_empty() { 4 } else { 2 }, "{n} seats");
        }
    }
}

/// Fabricate (CR 702.123b): no counters can be put on the creature once it has left, so its
/// controller creates the Servos, without a choice; the new one's own trigger still asks.
#[test]
fn a_blinked_marionette_masters_first_fabricate_makes_servos() {
    for n in [2, 4] {
        supported("Marionette Master");
        let mut g = multi(n);
        let m = enter(&mut g, "Marionette Master", first);
        respond(&mut g, "Scrollshift", answer(vec![m]));
        let mut asked = 0;
        run(&mut g, |g| {
            asked += i32::from(matches!(g.decision, Some(Decision::Fabricate { .. })));
            yes_or_first(g)
        });
        assert_eq!(asked, 1, "{n} seats");
        assert_eq!(g.obj(m).counters, 3, "{n} seats: its own");
        assert_eq!(tokens(&g, 0, "Servo").len(), 3, "{n} seats: the first one's");
    }
}

/// CR 701.12a: nothing is exchanged when one side of it is gone (Tree of Perdition).
#[test]
fn a_blinked_tree_of_perdition_exchanges_nothing() {
    for n in [2, 4] {
        for blinked in [false, true] {
            supported("Tree of Perdition");
            let mut g = multi(n);
            let tree = put(&mut g, 0, "Tree of Perdition");
            let size = g.toughness(tree);
            activate(&mut g, tree);
            act(&mut g, Action::Target(Target::Player(1)));
            until_there(&mut g, tree);
            if blinked {
                blink(&mut g, tree, Blink::Scrollshift);
            }
            settle(&mut g);
            let want = if blinked { (40, size) } else { (size, 40) };
            assert_eq!((life(&g)[1], g.toughness(tree)), want, "{n} seats");
        }
    }
}

/// Treasure Map: nothing in its ability happens to the new one, which has no counters to turn over.
#[test]
fn a_blinked_treasure_map_gets_no_landmark_counter() {
    fn cases() -> Vec<Case> {
        vec![Case {
            effect: "LandmarkTransformTreasures",
            card: "Treasure Map // Treasure Cove",
            before: nothing,
            start: |g, id| {
                activate(g, id);
                g.objects[id.0 as usize].tapped = false; // its cost isn't what's compared
            },
            how: Blink::Scrollshift,
            quiet: true,
        }]
    }
    does_nothing_to_the_new_object(cases);
    works_while_the_source_stays(cases);
}

/// Scouring Swarm: "a copy of this creature" is a copy of what it last was once it has left (CR
/// 608.2h), also when that was a copy of a Swarm (CR 707.2) or a token.
#[test]
fn a_scouring_swarm_that_left_is_still_copied() {
    for n in [2, 4] {
        for (lands, what) in [(0, "itself"), (7, "itself"), (7, "a clone"), (7, "a token")] {
            let case = format!("{n} seats, {lands} lands, {what}");
            supported("Scouring Swarm");
            supported("Clever Impersonator");
            let mut g = multi(n);
            let orb = put(&mut g, 0, "Zuran Orb");
            for _ in 0..lands {
                graveyard(&mut g, 0, "Forest");
            }
            let swarm = put(
                &mut g,
                if what == "a clone" { n - 1 } else { 0 },
                "Scouring Swarm",
            );
            let leaves = match what {
                "a clone" => {
                    let c = hand(&mut g, 0, "Clever Impersonator");
                    cast_with(&mut g, c, answer(vec![swarm]));
                    c
                }
                "a token" => {
                    activate(&mut g, orb);
                    settle(&mut g);
                    tokens(&g, 0, "Scouring Swarm")[0]
                }
                _ => swarm,
            };
            assert_eq!(g.def_of(leaves).name, "Scouring Swarm", "{case}");
            activate(&mut g, orb);
            until_there(&mut g, leaves);
            respond(&mut g, "Hero's Downfall", answer(vec![leaves]));
            assert_ne!(g.obj(leaves).zone, Zone::Battlefield, "{case}");
            settle(&mut g);
            let made = tokens(&g, 0, "Scouring Swarm");
            // With the token, the first Swarm is still there and makes one of its own.
            let want = match (lands, what) {
                (0, _) => 0,
                (_, "a token") => 2,
                _ => 1,
            };
            assert_eq!(made.len(), want, "{case}");
            assert!(made.iter().all(|&x| g.obj(x).tapped), "{case}: tapped");
            let insects = tokens(&g, 0, "Insect").len();
            assert_eq!(insects, usize::from(lands == 0), "{case}");
        }
    }
}

/// Promise of Bunrei: "sacrifice this enchantment. If you do": the new object can't be sacrificed
/// for the old one's ability (CR 400.7), so there are no Spirits; nor can one that has left.
#[test]
fn a_blinked_promise_of_bunrei_isnt_sacrificed_for_spirits() {
    for n in [2, 4] {
        for (reply, spirits) in [("", 4), ("Scrollshift", 0), ("Disenchant", 0)] {
            supported("Promise of Bunrei");
            let mut g = multi(n);
            let promise = put(&mut g, 0, "Promise of Bunrei");
            let bears = put(&mut g, 0, "Grizzly Bears");
            respond(&mut g, "Hero's Downfall", answer(vec![bears]));
            until_there(&mut g, promise);
            match reply {
                "" => {}
                "Scrollshift" => blink(&mut g, promise, Blink::Scrollshift),
                _ => respond(&mut g, reply, answer(vec![promise])),
            }
            settle(&mut g);
            assert_eq!(tokens(&g, 0, "Spirit").len(), spirits, "{n} seats, {reply}");
            let there = g.obj(promise).zone == Zone::Battlefield;
            assert_eq!(there, reply == "Scrollshift", "{n} seats, {reply}");
        }
    }
}

/// CR 608.2h: "the effect uses the object's last known information", with what its own static
/// ability gave it: Serra Ascendant is 6/6 at 30 or more life, 1/1 below.
#[test]
fn a_creature_is_last_known_with_its_own_static_bonus() {
    for n in [2, 4] {
        for (start, size) in [(40, 6), (20, 1)] {
            supported("Serra Ascendant");
            supported("Momentous Fall");
            let mut g = multi(n);
            g.players[0].life = start;
            let serra = put(&mut g, 0, "Serra Ascendant");
            assert_eq!((g.power(serra), g.toughness(serra)), (size, size));
            let fall = hand(&mut g, 0, "Momentous Fall");
            let cards = g.players[0].hand.len() as i32 - 1;
            act(&mut g, Action::CastWith(fall, serra));
            settle(&mut g);
            assert_eq!(g.obj(serra).zone, Zone::Graveyard);
            let o = g.obj(serra);
            assert_eq!((o.last_power, o.last_toughness), (size, size), "{n} seats");
            let drawn = g.players[0].hand.len() as i32 - cards;
            assert_eq!((drawn, life(&g)[0] - start), (size, size), "{n} seats");
        }
    }
}
