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
