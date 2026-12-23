//! Cards push 4, core lane scales: every +1/+1 counter a permanent enters with is one event (CR
//! 122.6, 614.1c, 616.1), so each counter replacement applies once, to the total. Engine:
//! game/w4c_scales.rs and game/lp_hs.rs. Helpers copied from handoff/push4/test_helpers.rs and
//! tests/w3_c_h.rs (core lane H).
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
    Action, CommanderOptions, Decision, Event, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::obj;
use std::sync::{Arc, Mutex};

thread_local! {
    /// The sources of the abilities that triggered in this test, one entry for each time.
    static LOG: std::cell::RefCell<Vec<ObjId>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Applies `a`, noting what triggered.
fn act(g: &mut Game, a: Action) -> Vec<Event> {
    let events = common::act(g, a);
    LOG.with(|l| {
        l.borrow_mut().extend(events.iter().filter_map(|e| match e {
            Event::Triggered { source } => Some(*source),
            _ => None,
        }));
    });
    events
}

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

// ---- the table: every enters-with path ----

const V: &str = "Vampire Nighthawk";
const SCALES: &str = "Hardened Scales";
const GRUMGULLY: &str = "Grumgully, the Generous";
const MIMIC: &str = "Metallic Mimic";
const VORINCLEX: &str = "Vorinclex, Monstrous Raider";
const LAEZEL: &str = "Lae'zel, Vlaakith's Champion";
const SEASON: &str = "Doubling Season";

/// The opponent the tests point at: seat 2 at four seats, not the next one.
fn far(n: usize) -> usize {
    if n > 2 {
        2
    } else {
        1
    }
}

/// One way for a permanent to enter with +1/+1 counters of its own.
struct Path {
    name: &'static str,
    /// The +1/+1 counters it gives, before replacements.
    own: i32,
    /// A creature type the permanent has as it enters, for Metallic Mimic.
    subtype: &'static str,
    /// It's a Human as it enters, so Grumgully gives it nothing.
    human: bool,
    /// Seat 0 does it; the permanent that entered.
    play: fn(&mut Game) -> ObjId,
}

/// Picks the card named `name` if it's offered; else declines if that's offered; else the first.
fn pick_named(name: &'static str) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        g.legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Pick(c) if g.def_of(*c).name == name))
            .unwrap_or_else(|| no_or_first(g))
    }
}

/// On top of seat 0's library.
fn top(g: &mut Game, name: &str) -> ObjId {
    let c = g.add_card(0, cid(name), Zone::Library);
    g.players[0].library.retain(|&x| x != c);
    g.players[0].library.push(c);
    c
}

/// Seat 0's Lightning Bolt to the far opponent: three damage to them this turn.
fn bolt_far(g: &mut Game) {
    let q = far(g.n_players());
    untap_basics(g);
    let bolt = hand(g, 0, "Lightning Bolt");
    cast_with(g, bolt, pick(vec![Target::Player(q)]));
}

fn murder(g: &mut Game, c: ObjId) {
    zap(g, "Murder", c, first);
}

/// `spell` on seat 0's Vampire Nighthawk, which then dies.
fn dies_after(g: &mut Game, spell: &str) -> ObjId {
    let v = put(g, 0, V);
    zap(g, spell, v, first);
    murder(g, v);
    v
}

fn back_from_graveyard(g: &mut Game, spell: &str) -> ObjId {
    let v = graveyard(g, 0, V);
    zap(g, spell, v, first);
    v
}

const BLOODLORD: Path = Path {
    name: "Bloodlord of Vaasgoth (bloodthirst 3)",
    own: 3,
    subtype: "Vampire",
    human: false,
    play: |g| {
        bolt_far(g);
        cast(g, "Bloodlord of Vaasgoth", first)
    },
};
const EVIL_REAWAKENED: Path = Path {
    name: "Evil Reawakened",
    own: 2,
    subtype: "Vampire",
    human: false,
    play: |g| back_from_graveyard(g, "Evil Reawakened"),
};
const UNDYING_MALICE: Path = Path {
    name: "Undying Malice",
    own: 1,
    subtype: "Vampire",
    human: false,
    play: |g| dies_after(g, "Undying Malice"),
};
const FEIGN_DEATH: Path = Path {
    name: "Feign Death",
    own: 1,
    subtype: "Vampire",
    human: false,
    play: |g| dies_after(g, "Feign Death"),
};
const PLANAR_INCISION: Path = Path {
    name: "Planar Incision",
    own: 1,
    subtype: "Vampire",
    human: false,
    play: |g| {
        let v = put(g, 0, V);
        zap(g, "Planar Incision", v, first);
        v
    },
};
const PARTING_GUST: Path = Path {
    name: "Parting Gust",
    own: 1,
    subtype: "Vampire",
    human: false,
    play: |g| {
        let v = put(g, 0, V);
        zap(g, "Parting Gust", v, first);
        drive(g, Step::End, first);
        v
    },
};
const SEMESTERS_END: Path = Path {
    name: "Semester's End",
    own: 1,
    subtype: "Vampire",
    human: false,
    play: |g| {
        let v = put(g, 0, V);
        zap(g, "Semester's End", v, no_or_first);
        drive(g, Step::End, first);
        v
    },
};
const GRAVE_BETRAYAL: Path = Path {
    name: "Grave Betrayal",
    own: 1,
    subtype: "Vampire",
    human: false,
    play: |g| {
        put(g, 0, "Grave Betrayal");
        let q = far(g.n_players());
        let v = put(g, q, V);
        murder(g, v);
        drive(g, Step::End, first);
        assert_eq!((o(g, v).controller, o(g, v).owner), (0, q));
        v
    },
};
const NEOFORM: Path = Path {
    name: "Neoform",
    own: 1,
    subtype: "Vampire",
    human: false,
    play: |g| {
        let bears = put(g, 0, "Grizzly Bears");
        let v = top(g, V);
        let neoform = hand(g, 0, "Neoform");
        act(g, Action::CastWith(neoform, bears));
        run(g, pick_named(V));
        v
    },
};
const TURNTIMBER: Path = Path {
    name: "Turntimber Symbiosis",
    own: 3,
    subtype: "Vampire",
    human: false,
    play: |g| {
        let v = top(g, V);
        cast(
            g,
            "Turntimber Symbiosis // Turntimber, Serpentine Wood",
            pick_named(V),
        );
        v
    },
};
const NISSA: Path = Path {
    name: "Nissa of Shadowed Boughs",
    own: 2,
    subtype: "Vampire",
    human: false,
    play: |g| {
        let nissa = put(g, 0, "Nissa of Shadowed Boughs");
        g.objects[nissa.0 as usize].loyalty = 9;
        let v = graveyard(g, 0, V);
        act(g, Action::Loyalty(nissa, 1));
        run(g, pick_named(V));
        v
    },
};
const UNDYING: Path = Path {
    name: "undying (Mikaeus, the Unhallowed)",
    own: 1,
    subtype: "Vampire",
    human: false,
    play: |g| {
        put(g, 0, "Mikaeus, the Unhallowed");
        let v = put(g, 0, V);
        murder(g, v);
        v
    },
};
const RIOT: Path = Path {
    name: "riot (Rhythm of the Wild)",
    own: 1,
    subtype: "Vampire",
    human: false,
    play: |g| {
        put(g, 0, "Rhythm of the Wild");
        cast(g, V, first)
    },
};
const RIOT_TWICE: Path = Path {
    name: "riot twice (Skarrgan Hellkite under Rhythm of the Wild)",
    own: 2,
    subtype: "Dragon",
    human: false,
    play: |g| {
        put(g, 0, "Rhythm of the Wild");
        cast(g, "Skarrgan Hellkite", first)
    },
};
const SPIDER_PUNK: Path = Path {
    name: "riot (Spider-Punk)",
    own: 1,
    subtype: "Spider",
    human: true,
    play: |g| cast(g, "Spider-Punk", first),
};
const CHAOS_IMPS: Path = Path {
    name: "unleash (Chaos Imps)",
    own: 1,
    subtype: "Imp",
    human: false,
    play: |g| cast(g, "Chaos Imps", yes_or_first),
};
const SPARK_DOUBLE: Path = Path {
    name: "Spark Double",
    own: 1,
    subtype: "Illusion",
    human: false,
    play: |g| {
        put(g, 0, "Serra Angel");
        let d = cast(g, "Spark Double", pick_named("Serra Angel"));
        assert_eq!(g.def_of(d).name, "Serra Angel");
        d
    },
};
const MIMEOPLASM: Path = Path {
    name: "The Mimeoplasm",
    own: 2,
    subtype: "Ooze",
    human: false,
    play: |g| {
        graveyard(g, 0, "Serra Angel");
        graveyard(g, far(g.n_players()), "Grizzly Bears");
        let m = cast(g, "The Mimeoplasm", |g: &Game| {
            let mut angel = pick_named("Serra Angel");
            match angel(g) {
                Action::Pick(c) if g.def_of(c).name == "Serra Angel" => Action::Pick(c),
                _ => pick_named("Grizzly Bears")(g),
            }
        });
        assert_eq!(g.def_of(m).name, "Serra Angel");
        m
    },
};
const INFERNAL_VESSEL: Path = Path {
    name: "Infernal Vessel",
    own: 2,
    subtype: "Cleric",
    human: true,
    play: |g| {
        let v = put(g, 0, "Infernal Vessel");
        murder(g, v);
        v
    },
};
const VALKYRIES_CALL: Path = Path {
    name: "Valkyrie's Call",
    own: 1,
    subtype: "Vampire",
    human: false,
    play: |g| {
        put(g, 0, "Valkyrie's Call");
        let v = put(g, 0, V);
        murder(g, v);
        v
    },
};
const INDORAPTOR: Path = Path {
    name: "Indoraptor (bloodthirst X)",
    own: 3,
    subtype: "Dinosaur",
    human: false,
    play: |g| {
        bolt_far(g);
        cast(g, "Indoraptor, the Perfect Hybrid", first)
    },
};
/// Two sacrifices to one devour: the first is a call of its own, and the second.
const MYCOLOTH: Path = Path {
    name: "devour 2 (Mycoloth, two creatures)",
    own: 4,
    subtype: "Fungus",
    human: false,
    play: |g| {
        put(g, 0, "Savannah Lions");
        put(g, 0, "Savannah Lions");
        let m = cast(g, "Mycoloth", pick_named("Savannah Lions"));
        assert!(named(g, 0, "Savannah Lions").is_empty());
        m
    },
};
/// A token with devour, made in an upkeep.
const BROODMOTHER: Path = Path {
    name: "devour 2 on a token (Dragon Broodmother)",
    own: 4,
    subtype: "Dragon",
    human: false,
    play: |g| {
        put(g, 0, "Dragon Broodmother");
        put(g, 0, "Savannah Lions");
        put(g, 0, "Savannah Lions");
        let turn = g.turn;
        let mut f = pick_named("Savannah Lions");
        let mut guard = 0;
        while !(g.turn == turn + 1 && g.step == Step::Draw) {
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
        tokens(g, 0, "Dragon")[0]
    },
};

// Paths that are one event already.
const PRISON_BREAK: Path = Path {
    name: "Prison Break",
    own: 1,
    subtype: "Vampire",
    human: false,
    play: |g| back_from_graveyard(g, "Prison Break"),
};
const COMMUNAL_BREWING: Path = Path {
    name: "Communal Brewing",
    own: 2,
    subtype: "Vampire",
    human: false,
    play: |g| {
        let b = put(g, 0, "Communal Brewing");
        g.objects[b.0 as usize].kind_counters = 2;
        cast(g, V, first)
    },
};
const BALLISTA: Path = Path {
    name: "Walking Ballista (X)",
    own: 2,
    subtype: "Construct",
    human: false,
    play: |g| {
        untap_basics(g);
        let c = hand(g, 0, "Walking Ballista");
        act(g, Action::CastX(c, 2));
        run(g, first);
        c
    },
};
const GHAVE: Path = Path {
    name: "Ghave, Guru of Spores (enters_counters)",
    own: 5,
    subtype: "Fungus",
    human: false,
    play: |g| cast(g, "Ghave, Guru of Spores", first),
};
const ALTERED_EGO: Path = Path {
    name: "Altered Ego (X, on a copy)",
    own: 2,
    subtype: "Shapeshifter",
    human: false,
    play: |g| {
        put(g, 0, "Serra Angel");
        untap_basics(g);
        let c = hand(g, 0, "Altered Ego");
        act(g, Action::CastX(c, 2));
        run(g, pick_named("Serra Angel"));
        assert_eq!(g.def_of(c).name, "Serra Angel");
        c
    },
};
const WOE_STRIDER: Path = Path {
    name: "escape (Woe Strider)",
    own: 2,
    subtype: "Horror",
    human: false,
    play: |g| {
        untap_basics(g);
        let c = graveyard(g, 0, "Woe Strider");
        for _ in 0..4 {
            graveyard(g, 0, "Plains");
        }
        act(g, Action::CastAlternative(c));
        run(g, first);
        c
    },
};

const WRONG_BEFORE: [&Path; 23] = [
    &BLOODLORD,
    &EVIL_REAWAKENED,
    &UNDYING_MALICE,
    &FEIGN_DEATH,
    &PLANAR_INCISION,
    &PARTING_GUST,
    &SEMESTERS_END,
    &GRAVE_BETRAYAL,
    &NEOFORM,
    &TURNTIMBER,
    &NISSA,
    &UNDYING,
    &RIOT,
    &RIOT_TWICE,
    &SPIDER_PUNK,
    &CHAOS_IMPS,
    &SPARK_DOUBLE,
    &MIMEOPLASM,
    &INFERNAL_VESSEL,
    &VALKYRIES_CALL,
    &INDORAPTOR,
    &MYCOLOTH,
    &BROODMOTHER,
];
const RIGHT_BEFORE: [&Path; 6] = [
    &PRISON_BREAK,
    &COMMUNAL_BREWING,
    &BALLISTA,
    &GHAVE,
    &ALTERED_EGO,
    &WOE_STRIDER,
];

/// The counters `path`'s permanent has, with `others` ((seat, card)) on the battlefield. A Metallic
/// Mimic has chosen the type that permanent enters with. Checks that seat 0 controls it.
fn counters_with(path: &Path, n: usize, others: &[(usize, &str)]) -> i32 {
    let mut g = game_with(n, 4);
    for &(p, name) in others {
        let h = put(&mut g, p, name);
        if name == MIMIC {
            g.objects[h.0 as usize].chosen_type = Some(path.subtype.to_string());
        }
    }
    let id = (path.play)(&mut g);
    assert_eq!(o(&g, id).zone, Zone::Battlefield, "{}", path.name);
    assert_eq!(o(&g, id).controller, 0, "{}", path.name);
    o(&g, id).counters
}

/// Nothing, Grumgully, Metallic Mimic, then both, each with the counters it adds to `path`.
fn helpers(path: &Path) -> Vec<(Vec<(usize, &'static str)>, i32)> {
    let grumgully = i32::from(!path.human);
    vec![
        (vec![], 0),
        (vec![(0, GRUMGULLY)], grumgully),
        (vec![(0, MIMIC)], 1),
        (vec![(0, GRUMGULLY), (0, MIMIC)], 1 + grumgully),
    ]
}

/// `path` with each helper and no counter modifier, then with Hardened Scales, which adds one in
/// all (CR 122.6: entering with counters is one event), at 2 and 4 seats.
fn check(path: &Path) {
    let mut wrong = Vec::new();
    for n in [2, 4] {
        for (with, extra) in helpers(path) {
            let total = path.own + extra;
            let mut seen = |others: Vec<(usize, &'static str)>, want: i32| {
                let got = counters_with(path, n, &others);
                if got != want {
                    wrong.push(format!("{n} seats, {others:?}: got {got}, want {want}"));
                }
            };
            seen(with.clone(), total);
            let mut scales = with.clone();
            scales.push((0, SCALES));
            seen(scales, total + 1);
        }
    }
    assert!(wrong.is_empty(), "{}\n{}", path.name, wrong.join("\n"));
}

macro_rules! paths {
    ($($test:ident: $path:ident,)*) => {
        $(#[test]
        fn $test() {
            check(&$path);
        })*
    };
}

paths! {
    bloodthirst_is_one_event: BLOODLORD,
    evil_reawakened_is_one_event: EVIL_REAWAKENED,
    undying_malice_is_one_event: UNDYING_MALICE,
    feign_death_is_one_event: FEIGN_DEATH,
    planar_incision_is_one_event: PLANAR_INCISION,
    parting_gust_is_one_event: PARTING_GUST,
    semesters_end_is_one_event: SEMESTERS_END,
    grave_betrayal_is_one_event: GRAVE_BETRAYAL,
    neoform_is_one_event: NEOFORM,
    turntimber_symbiosis_is_one_event: TURNTIMBER,
    nissa_of_shadowed_boughs_is_one_event: NISSA,
    undying_is_one_event: UNDYING,
    riot_is_one_event: RIOT,
    riot_twice_is_one_event: RIOT_TWICE,
    spider_punks_riot_is_one_event: SPIDER_PUNK,
    unleash_is_one_event: CHAOS_IMPS,
    spark_double_is_one_event: SPARK_DOUBLE,
    the_mimeoplasm_is_one_event: MIMEOPLASM,
    infernal_vessel_is_one_event: INFERNAL_VESSEL,
    valkyries_call_is_one_event: VALKYRIES_CALL,
    indoraptor_is_one_event: INDORAPTOR,
    devour_is_one_event: MYCOLOTH,
    a_tokens_devour_is_one_event: BROODMOTHER,
    prison_break_is_one_event: PRISON_BREAK,
    communal_brewing_is_one_event: COMMUNAL_BREWING,
    entering_with_x_is_one_event: BALLISTA,
    printed_counters_are_one_event: GHAVE,
    altered_ego_is_one_event: ALTERED_EGO,
    escape_is_one_event: WOE_STRIDER,
}

/// The case the lane exists for: 3 (bloodthirst) + 1 (Grumgully) + 1 (Hardened Scales), not 6.
#[test]
fn bloodlord_with_grumgully_under_hardened_scales_enters_with_five() {
    for n in [2, 4] {
        assert_eq!(counters_with(&BLOODLORD, n, &[(0, GRUMGULLY), (0, SCALES)]), 5);
    }
}

// ---- the other modifiers, alone and combined ----

/// Every counter modifier, and the engine's order when several apply: each "plus one", each
/// doubler, then Vorinclex (doubling for its controller, halving for an opponent, last).
#[test]
fn every_modifier_applies_once_to_the_total() {
    // (modifiers, plus, times, halves)
    type Mods = (&'static [(usize, &'static str)], i32, i32, u32);
    const MODS: [Mods; 17] = [
        (&[(0, "Kami of Whispered Hopes")], 1, 1, 0),
        (&[(0, "Yoshimaru, Beloved Companion")], 1, 1, 0),
        (&[(0, "Ozolith, the Shattered Spire")], 1, 1, 0),
        (&[(0, LAEZEL)], 1, 1, 0),
        (&[(0, SEASON)], 0, 2, 0),
        (&[(0, "Branching Evolution")], 0, 2, 0),
        (&[(0, "Corpsejack Menace")], 0, 2, 0),
        (&[(0, "The Earth Crystal")], 0, 2, 0),
        (&[(9, "Primal Vigor")], 0, 2, 0),
        (&[(0, VORINCLEX)], 0, 2, 0),
        (&[(9, VORINCLEX)], 0, 1, 1),
        (&[(0, SCALES), (0, SEASON)], 1, 2, 0),
        (&[(0, SCALES), (0, LAEZEL)], 2, 1, 0),
        (
            &[
                (0, SCALES),
                (0, LAEZEL),
                (0, "Branching Evolution"),
                (0, VORINCLEX),
            ],
            2,
            4,
            0,
        ),
        (&[(0, SCALES), (9, VORINCLEX)], 1, 1, 1),
        (&[(0, SCALES), (0, SEASON), (9, VORINCLEX)], 1, 2, 1),
        // An opponent's Hardened Scales and Doubling Season do nothing for seat 0's creature.
        (&[(9, SCALES), (9, SEASON), (9, LAEZEL)], 0, 1, 0),
    ];
    let mut wrong = Vec::new();
    for path in [&BLOODLORD, &RIOT, &MYCOLOTH, &GHAVE] {
        for n in [2, 4] {
            for (mods, plus, times, halves) in MODS {
                for (mut with, extra) in [helpers(path).swap_remove(0), helpers(path).swap_remove(3)] {
                    // Seat 9 stands for the far opponent.
                    with.extend(mods.iter().map(|&(p, c)| (if p == 9 { far(n) } else { p }, c)));
                    let want = ((path.own + extra + plus) * times) >> halves;
                    let got = counters_with(path, n, &with);
                    if got != want {
                        wrong.push(format!(
                            "{}, {n} seats, {with:?}: got {got}, want {want}",
                            path.name
                        ));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// An opponent's Vorinclex halves the total once, rounded down once (list b): 3 + 1 is 2, not
/// 1 + 0.
#[test]
fn an_opponents_vorinclex_halves_the_total_once() {
    let mut wrong = Vec::new();
    for path in WRONG_BEFORE.iter().chain(&RIGHT_BEFORE) {
        for n in [2, 4] {
            for (mut with, extra) in helpers(path) {
                with.push((far(n), VORINCLEX));
                let (got, want) = (counters_with(path, n, &with), (path.own + extra) / 2);
                if got != want {
                    wrong.push(format!(
                        "{}, {n} seats, {with:?}: got {got}, want {want}",
                        path.name
                    ));
                }
            }
        }
    }
    // No counters of its own, two helpers: 1 + 1 is one event as well.
    const PLAIN: Path = Path {
        name: "Vampire Nighthawk",
        own: 0,
        subtype: "Vampire",
        human: false,
        play: |g| cast(g, V, first),
    };
    for n in [2, 4] {
        let both = [(0, GRUMGULLY), (0, MIMIC), (far(n), VORINCLEX)];
        let got = counters_with(&PLAIN, n, &both);
        if got != 1 {
            wrong.push(format!("{n} seats, two helpers: got {got}, want 1"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

// ---- entering under another player's control ----

/// Seat 0 returns the far opponent's Vampire Nighthawk under its owner's control with a +1/+1
/// counter. No player is named as the one who puts it there, so that's the permanent's controller
/// (CR 122.6a): their modifiers count and seat 0's don't.
#[test]
fn the_permanents_controller_puts_the_counters_it_enters_with() {
    type Mods = (&'static [(bool, &'static str)], i32); // (theirs, card), counters
    const MODS: [Mods; 14] = [
        (&[], 1),
        (&[(true, SCALES)], 2),
        (&[(false, SCALES)], 1),
        (&[(true, GRUMGULLY), (true, SCALES)], 3),
        (&[(false, GRUMGULLY), (true, SCALES)], 2),
        (&[(true, SEASON)], 2),
        (&[(false, SEASON)], 1),
        (&[(true, LAEZEL)], 2),
        (&[(false, LAEZEL)], 1),
        (&[(true, GRUMGULLY), (true, LAEZEL)], 3),
        (&[(true, VORINCLEX)], 2),
        (&[(false, VORINCLEX)], 0),
        (&[(true, GRUMGULLY), (true, VORINCLEX)], 4),
        (&[(true, GRUMGULLY), (false, VORINCLEX)], 1),
    ];
    let mut wrong = Vec::new();
    for spell in ["Planar Incision", "Parting Gust", "Undying Malice", "Feign Death"] {
        for n in [2, 4] {
            let q = far(n);
            for (mods, want) in MODS {
                let mut g = game_with(n, 4);
                for &(theirs, name) in mods {
                    put(&mut g, if theirs { q } else { 0 }, name);
                }
                let v = put(&mut g, q, V);
                zap(&mut g, spell, v, first);
                match spell {
                    "Parting Gust" => drive(&mut g, Step::End, first),
                    "Planar Incision" => {}
                    _ => murder(&mut g, v),
                }
                assert_eq!((o(&g, v).zone, o(&g, v).controller), (Zone::Battlefield, q));
                let got = o(&g, v).counters;
                if got != want {
                    wrong.push(format!("{spell}, {n} seats, {mods:?}: got {got}, want {want}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// The other way round: the far opponent's creature enters under seat 0's control (Grave
/// Betrayal), so seat 0's modifiers count and its owner's don't.
#[test]
fn a_stolen_creature_uses_its_new_controllers_modifiers() {
    for n in [2, 4] {
        let q = far(n);
        for (mods, want) in [
            (vec![(0, GRUMGULLY), (0, SCALES)], 3),
            (vec![(0, GRUMGULLY), (q, SCALES)], 2),
            (vec![(q, GRUMGULLY), (0, SCALES)], 2),
            (vec![(0, GRUMGULLY), (0, LAEZEL)], 3),
            (vec![(0, GRUMGULLY), (q, LAEZEL)], 2),
            (vec![(0, GRUMGULLY), (0, VORINCLEX)], 4),
            (vec![(0, GRUMGULLY), (q, VORINCLEX)], 1),
        ] {
            assert_eq!(counters_with(&GRAVE_BETRAYAL, n, &mods), want, "{n} {mods:?}");
        }
    }
}

// ---- one entry at a time ----

/// Several creatures entering at once keep their own totals, though each one's counters come in
/// turns: Semester's End's counter as each returns, then riot's for the first and for the second.
#[test]
fn creatures_entering_together_each_have_their_own_total() {
    for n in [2, 4] {
        let mut g = game_with(n, 4);
        for name in [SCALES, GRUMGULLY, "Rhythm of the Wild"] {
            put(&mut g, 0, name);
        }
        let a = put(&mut g, 0, V);
        let b = put(&mut g, 0, "Serra Angel");
        untap_basics(&mut g);
        let s = hand(&mut g, 0, "Semester's End");
        act(&mut g, Action::Cast(s));
        act(&mut g, Action::Target(obj(a)));
        act(&mut g, Action::Target(obj(b)));
        run(&mut g, no_or_first);
        drive(&mut g, Step::End, first); // riot: the counter, for each
        for c in [a, b] {
            // Semester's End 1 + Grumgully 1 + riot 1 + Hardened Scales 1.
            assert_eq!(o(&g, c).counters, 4, "{n} seats, {}", g.def_of(c).name);
        }
    }
}

/// Counters put on it later the same turn are another event, with its own replacements.
#[test]
fn counters_put_on_it_later_are_a_new_event() {
    for n in [2, 4] {
        let mut g = game_with(n, 4);
        for name in [SCALES, GRUMGULLY] {
            put(&mut g, 0, name);
        }
        let b = (BALLISTA.play)(&mut g);
        assert_eq!(o(&g, b).counters, 4, "X 2, Grumgully 1, Hardened Scales 1");
        assert!(g.lphs.entries.is_empty(), "nothing is kept once it has entered");
        untap_basics(&mut g);
        activate(&mut g, b, 0, first); // {4}: Put a +1/+1 counter on this creature.
        assert_eq!(o(&g, b).counters, 6, "one more, plus one");
        untap_basics(&mut g);
        activate(&mut g, b, 0, first);
        assert_eq!(o(&g, b).counters, 8);
    }
}

/// A creature that leaves and comes back the same turn is a new object (CR 400.7) and starts
/// fresh: Hardened Scales applies to the new entry too.
#[test]
fn a_creature_that_comes_back_starts_fresh() {
    for n in [2, 4] {
        let mut g = game_with(n, 4);
        for name in [SCALES, GRUMGULLY] {
            put(&mut g, 0, name);
        }
        let v = put(&mut g, 0, V);
        for _ in 0..3 {
            zap(&mut g, "Planar Incision", v, first);
            assert_eq!(o(&g, v).counters, 3, "{n} seats");
            assert!(g.lphs.entries.is_empty());
        }
        zap(&mut g, "Undying Malice", v, first);
        murder(&mut g, v);
        assert_eq!(o(&g, v).counters, 3, "{n} seats");
        assert!(g.lphs.entries.is_empty());
    }
}

/// "If it's a Spirit, put a +1/+1 counter on it" (Essence Flux) and "If it's an Angel, put two"
/// (Defy Death) come after it entered: a second event, so Hardened Scales applies again.
#[test]
fn a_counter_put_on_after_it_entered_is_its_own_event() {
    for n in [2, 4] {
        for (helper, flux, defy) in [(false, 2, 3), (true, 4, 5)] {
            let mut g = game_with(n, 4);
            put(&mut g, 0, SCALES);
            if helper {
                put(&mut g, 0, GRUMGULLY);
            }
            let s = put(&mut g, 0, "Nether Traitor");
            zap(&mut g, "Essence Flux", s, first);
            assert_eq!(o(&g, s).counters, flux, "Essence Flux, {n} seats");
            let a = graveyard(&mut g, 0, "Serra Angel");
            zap(&mut g, "Defy Death", a, first);
            assert_eq!(o(&g, a).counters, defy, "Defy Death, {n} seats");
        }
    }
}

// ---- the same questions, in the same order; the same games without a modifier ----

/// Plays `f` and lists the decisions asked, in order.
fn asked(g: &mut Game, card: ObjId, mut f: impl FnMut(&Game) -> Action) -> Vec<String> {
    let mut list = Vec::new();
    act(g, Action::Cast(card));
    run(g, |g| {
        let d = format!("{:?}", g.decision);
        list.push(
            d.trim_start_matches("Some(")
                .chars()
                .take_while(|c| c.is_alphanumeric())
                .collect::<String>(),
        );
        f(g)
    });
    list
}

/// Riot, unleash, devour and Spark Double are asked when they were, whatever counters came before
/// them, with and without a modifier.
#[test]
fn the_questions_come_at_the_same_point_and_in_the_same_order() {
    for n in [2, 4] {
        for with in [
            vec![],
            vec![SCALES],
            vec![GRUMGULLY],
            vec![SCALES, GRUMGULLY, SEASON],
        ] {
            let table = |more: &[&str]| {
                let mut g = game_with(n, 4);
                for name in with.iter().chain(more) {
                    put(&mut g, 0, name);
                }
                g
            };
            let mut g = table(&["Rhythm of the Wild"]);
            let c = hand(&mut g, 0, "Skarrgan Hellkite");
            assert_eq!(asked(&mut g, c, first), ["Riot", "Riot"]);

            let mut g = table(&["Rhythm of the Wild"]);
            let c = hand(&mut g, 0, "Chaos Imps");
            assert_eq!(asked(&mut g, c, yes_or_first), ["Unleash", "Riot"]);

            let mut g = table(&["Rhythm of the Wild", "Savannah Lions", "Savannah Lions"]);
            let c = hand(&mut g, 0, "Mycoloth");
            let mut lions = pick_named("Savannah Lions");
            let list = asked(&mut g, c, |g| match g.decision {
                Some(Decision::Riot { .. }) => first(g),
                _ => lions(g),
            });
            let mut want = vec!["Riot", "Devour", "Devour"];
            if with.contains(&GRUMGULLY) {
                want.push("Devour"); // Grumgully could be sacrificed as well
            }
            assert_eq!(list, want);

            let mut g = table(&["Rhythm of the Wild", "Serra Angel"]);
            let c = hand(&mut g, 0, "Spark Double");
            let mut angel = pick_named("Serra Angel");
            let list = asked(&mut g, c, |g| match g.decision {
                Some(Decision::Riot { .. }) => first(g),
                _ => angel(g),
            });
            assert_eq!(list, ["EnterAsCopy", "Riot"]);
        }
    }
}

/// Random games on boards full of enters-with paths, one fingerprint per game over every legal
/// action, decision, event, life total and counter. Written to `CARGO_TARGET_TMPDIR`, so that two builds of
/// the engine can be compared game by game: with no modifier (set 0), with only modifiers that
/// treat a sum as the sum of its parts (set 1, the doublers), and with Hardened Scales and only
/// one-event paths (set 2), the games are those of the build before this lane. The "one or more
/// counters were put" triggers changed after that: sets 1 (none) and 3 (them, but never two sources
/// for one entry) are the games from before that change. Doubling a creature's own counters changed
/// last: only set 2 has such cards. By default one short game
/// per set and table size; `SCALES_SEEDS=6` plays six long ones, for comparing builds (about 8
/// minutes). Each game is announced (`--nocapture`) and has a time limit, on a thread of its own so
/// that an endless loop inside the engine fails with the seed and the last action too.
#[test]
fn random_games_and_their_fingerprints() {
    const AFFECTED: &[&str] = &[
        "Bloodlord of Vaasgoth",
        "Evil Reawakened",
        "Undying Malice",
        "Planar Incision",
        "Mycoloth",
        "Chaos Imps",
        "Spark Double",
        "Skarrgan Hellkite",
        "Feign Death",
        V,
        "Murder",
        "Lightning Bolt",
        "Serra Angel",
        "Walking Ballista",
        MIMIC,
    ];
    const ONE_EVENT: &[&str] = &[
        "Prison Break",
        "Ghave, Guru of Spores",
        "Walking Ballista",
        "Primordial Hydra",
        V,
        "Murder",
        "Lightning Bolt",
        "Serra Angel",
        "Mossborn Hydra",
        MIMIC,
    ];
    // Nothing here gives one entry counters from two sources.
    const ONE_SOURCE: &[&str] = &[
        "Evil Reawakened",
        "Undying Malice",
        "Planar Incision",
        "Feign Death",
        "Chaos Imps",
        "Walking Ballista",
        V,
        "Murder",
        "Lightning Bolt",
        "Serra Angel",
    ];
    type Cards = &'static [&'static str];
    let sets: [(Cards, Cards); 4] = [
        (
            AFFECTED,
            &[
                GRUMGULLY,
                "Rhythm of the Wild",
                "Mikaeus, the Unhallowed",
                "Grave Betrayal",
                "Simic Ascendancy",
                "Wildwood Scourge",
                "All Will Be One",
            ],
        ),
        (
            AFFECTED,
            &[
                GRUMGULLY,
                "Rhythm of the Wild",
                "Valkyrie's Call",
                SEASON,
                "Branching Evolution",
            ],
        ),
        (ONE_EVENT, &[GRUMGULLY, SCALES, "All Will Be One", LAEZEL]),
        (
            ONE_SOURCE,
            &[
                "All Will Be One",
                "Simic Ascendancy",
                "Shalai and Hallar",
                "Wildwood Scourge",
            ],
        ),
    ];
    let long = std::env::var("SCALES_SEEDS").ok();
    let seeds: u64 = long.as_ref().map_or(1, |s| s.parse().expect("a number"));
    let actions = if long.is_some() { 250 } else { 60 };
    let play_one =
        move |n: usize, seed: u64, hands: Cards, board: Cards, last: &Mutex<String>| -> (u64, usize) {
            let mut g = game_with(n, 4);
            g.auto_pass = true;
            for p in 0..n {
                for name in board {
                    put(&mut g, p, name);
                }
                for name in hands {
                    hand(&mut g, p, name);
                }
                graveyard(&mut g, p, "Grizzly Bears");
            }
            let mut hash = 0xcbf2_9ce4_8422_2325_u64;
            let mut add = |s: &str| {
                for b in s.bytes() {
                    hash = (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
                }
            };
            let mut rng = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
            let mut most = 0;
            for step in 0..actions {
                let l = g.legal_actions();
                if l.is_empty() {
                    break;
                }
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                // Spells twice as often as anything else.
                let casts: Vec<Action> = l
                    .iter()
                    .copied()
                    .filter(|a| matches!(a, Action::Cast(_) | Action::CastX(..)))
                    .collect();
                let from = if !casts.is_empty() && rng.is_multiple_of(3) {
                    &casts
                } else {
                    &l
                };
                let a = from[(rng >> 20) as usize % from.len()];
                add(&format!("{l:?}{:?}{:?}", g.decision, g.pending));
                *last.lock().unwrap() = format!("action {step}, turn {}: {a:?} at {:?}", g.turn, g.pending);
                let events = act(&mut g, a);
                let counters: Vec<i32> = g.battlefield.iter().map(|&x| g.obj(x).counters).collect();
                most = most.max(counters.iter().copied().max().unwrap_or(0) as usize);
                add(&format!("{events:?}{counters:?}{:?}", life(&g)));
            }
            (hash, most)
        };
    let game = |k: usize, n: usize, seed: u64| {
        let (hands, board) = sets[k];
        let start = std::time::Instant::now();
        println!("set {k}, {n} seats, seed {seed} ...");
        let last = Arc::new(Mutex::new(String::new()));
        let (done, result) = std::sync::mpsc::channel();
        let theirs = last.clone();
        std::thread::spawn(move || done.send(play_one(n, seed, hands, board, &theirs)));
        let played = result.recv_timeout(std::time::Duration::from_secs(300));
        let at = last.lock().map(|l| l.clone()).unwrap_or_default();
        let played = played.unwrap_or_else(|e| panic!("set {k}, {n} seats, seed {seed}: {e}, at {at}"));
        println!("  {:.1} s", start.elapsed().as_secs_f32());
        played
    };
    let mut out = String::new();
    for k in 0..sets.len() {
        let mut grown = 0;
        for n in [2, 4] {
            for seed in 1..=seeds {
                let (hash, most) = game(k, n, seed);
                if seed == 1 && (long.is_some() || (k, n) == (3, 2)) {
                    assert_eq!(game(k, n, seed).0, hash, "deterministic");
                }
                grown += usize::from(most > 1);
                out += &format!("set {k}, {n} seats, seed {seed}: {hash:016x} (most counters {most})\n");
            }
        }
        assert!(grown > 0, "set {k}: some creature entered with counters");
    }
    std::fs::write(
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("w4_c_scales_games.txt"),
        out,
    )
    .expect("written");
}

// ---- one entry, one "one or more counters were put" trigger (CR 122.6, 603.2c) ----

const ALL_WILL_BE_ONE: &str = "All Will Be One";

/// How many times `source` triggered since the log was last cleared.
fn triggered(source: ObjId) -> usize {
    LOG.with(|l| l.borrow().iter().filter(|&&s| s == source).count())
}

fn clear_log() {
    LOG.with(|l| l.borrow_mut().clear());
}

/// Life the opponents of seat 0 lost.
fn lost(g: &Game) -> i32 {
    (1..g.n_players()).map(|p| 40 - g.players[p].life).sum()
}

/// Each path with counters from Grumgully or Metallic Mimic too: All Will Be One, Shalai and
/// Hallar, Simic Ascendancy and Wildwood Scourge trigger once, with the total. The questions of
/// riot, unleash, devour, Spark Double and The Mimeoplasm come between the two sources.
#[test]
fn counters_from_two_sources_trigger_once_with_the_total() {
    let mut wrong = Vec::new();
    for path in WRONG_BEFORE.iter().chain(&RIGHT_BEFORE) {
        for n in [2, 4] {
            for scales in [false, true] {
                for watcher in [
                    ALL_WILL_BE_ONE,
                    "Shalai and Hallar",
                    "Simic Ascendancy",
                    "Wildwood Scourge",
                ] {
                    let mut g = game_with(n, 8);
                    let w = put(&mut g, 0, watcher);
                    if watcher == "Wildwood Scourge" {
                        plus(&mut g, w, 1); // a 0/0
                    }
                    if scales {
                        put(&mut g, 0, SCALES);
                    }
                    let m = put(&mut g, 0, MIMIC);
                    g.objects[m.0 as usize].chosen_type = Some(path.subtype.to_string());
                    // The damage a path's own Lightning Bolt deals isn't the watcher's.
                    let bolt = 3 * i32::from(path.name.contains("bloodthirst"));
                    clear_log();
                    let id = (path.play)(&mut g);
                    let total = path.own + 1 + i32::from(scales);
                    assert_eq!(o(&g, id).counters, total, "{}", path.name);
                    let (times, amount) = (
                        triggered(w),
                        match watcher {
                            "Simic Ascendancy" => o(&g, w).kind_counters,
                            "Wildwood Scourge" => o(&g, w).counters - 1,
                            _ => lost(&g) - bolt,
                        },
                    );
                    // Nissa's loyalty and the like aren't +1/+1 counters: only All Will Be One sees them.
                    let want = if watcher == "Wildwood Scourge" {
                        1 + i32::from(scales)
                    } else {
                        total
                    };
                    if (times, amount) != (1, want) {
                        wrong.push(format!(
                            "{}, {n} seats, {watcher}, scales {scales}: {times} times for {amount}, want once for {want}",
                            path.name
                        ));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// "Whenever one or more +1/+1 counters are put on this creature": once as it enters with two
/// sources' counters, and again for counters put on it later.
#[test]
fn a_creatures_own_counters_trigger_fires_once_as_it_enters() {
    // The other abilities that trigger on the way, as it enters and later: the Professor's
    // increment for casting Fleeting Flight. (The Oak's evolve doesn't trigger for its own small
    // Squirrel.) Last, the token
    // the counters trigger makes.
    for (name, extra, extra_later, token) in [
        ("Herd Baloth", 0, 0, "Beast"),
        ("Scurry Oak", 0, 0, "Squirrel"),
        ("Basking Broodscale", 0, 0, "Eldrazi Spawn"),
        ("Benthic Biomancer", 0, 0, ""),
        ("Sharktocrab", 0, 0, ""),
        ("Evolution Witness", 0, 0, ""),
        ("Pensive Professor", 0, 1, ""),
        ("Emperor of Bones", 0, 0, ""),
    ] {
        for n in [2, 4] {
            let mut g = game_with(n, 8);
            let m = put(&mut g, 0, MIMIC);
            let c = graveyard(&mut g, 0, name);
            let kind = g.def_of(c).subtypes[0].clone();
            g.objects[m.0 as usize].chosen_type = Some(kind);
            put(&mut g, far(n), "Serra Angel"); // for Sharktocrab
            graveyard(&mut g, 0, "Plains"); // for Evolution Witness
            clear_log();
            zap(&mut g, "Evil Reawakened", c, first);
            assert_eq!(o(&g, c).counters, 3, "{name}");
            let tokens = |g: &Game| {
                g.battlefield
                    .iter()
                    .filter(|&&x| g.def_of(x).name == token)
                    .count()
            };
            let made = usize::from(!token.is_empty());
            assert_eq!(triggered(c), 1 + extra, "{name}, {n} seats: one event");
            assert_eq!(tokens(&g), made, "{name}, {n} seats: one token");
            // A counter later is another event.
            clear_log();
            zap(&mut g, "Fleeting Flight", c, first);
            assert_eq!(triggered(c), 1 + extra_later, "{name}, {n} seats: later");
            assert_eq!(tokens(&g), 2 * made, "{name}, {n} seats: a second token");
        }
    }
}

/// The Great Goblin: "one or more counters on a Goblin, Orc, or Army you control".
#[test]
fn the_great_goblin_sees_one_event() {
    for n in [2, 4] {
        let mut g = game_with(n, 8);
        let gg = put(&mut g, 0, "The Great Goblin");
        let m = put(&mut g, 0, MIMIC);
        g.objects[m.0 as usize].chosen_type = Some("Goblin".to_string());
        let c = graveyard(&mut g, 0, "Skirk Prospector");
        clear_log();
        zap(&mut g, "Evil Reawakened", c, first);
        assert_eq!(o(&g, c).counters, 3);
        assert_eq!((triggered(gg), lost(&g)), (1, 2), "{n} seats");
    }
}

/// Two creatures entering together are two events, and two All Will Be One are two abilities:
/// each has its own trigger, though riot's counters come after both creatures entered.
#[test]
fn two_creatures_and_two_watchers_keep_separate_triggers() {
    for n in [2, 4] {
        for riot in [false, true] {
            let mut g = game_with(n, 8);
            let watchers = [put(&mut g, 0, ALL_WILL_BE_ONE), put(&mut g, 0, ALL_WILL_BE_ONE)];
            put(&mut g, 0, GRUMGULLY);
            if riot {
                put(&mut g, 0, "Rhythm of the Wild");
            }
            let a = put(&mut g, 0, V);
            let b = put(&mut g, 0, "Serra Angel");
            untap_basics(&mut g);
            let s = hand(&mut g, 0, "Semester's End");
            act(&mut g, Action::Cast(s));
            act(&mut g, Action::Target(obj(a)));
            act(&mut g, Action::Target(obj(b)));
            run(&mut g, no_or_first);
            clear_log();
            drive(&mut g, Step::End, first);
            let each = 2 + i32::from(riot);
            assert_eq!((o(&g, a).counters, o(&g, b).counters), (each, each));
            for w in watchers {
                assert_eq!(triggered(w), 2, "{n} seats, riot {riot}: one for each creature");
            }
            assert_eq!(lost(&g), 4 * each, "{n} seats, riot {riot}");
        }
    }
}

/// "For the first time each turn" (Danny Pink) and "this ability triggers only once each turn"
/// trigger once, as before; Fathom Mage once for each counter.
#[test]
fn first_time_each_turn_and_each_counter_triggers_are_as_before() {
    for n in [2, 4] {
        let mut g = game_with(n, 8);
        let danny = put(&mut g, 0, "Danny Pink");
        put(&mut g, 0, GRUMGULLY);
        clear_log();
        let v = (EVIL_REAWAKENED.play)(&mut g);
        assert_eq!((o(&g, v).counters, triggered(danny)), (3, 1));

        let mut g = game_with(n, 8);
        let m = put(&mut g, 0, MIMIC);
        g.objects[m.0 as usize].chosen_type = Some("Wizard".to_string());
        let mage = graveyard(&mut g, 0, "Fathom Mage");
        clear_log();
        zap(&mut g, "Evil Reawakened", mage, first);
        assert_eq!((o(&g, mage).counters, triggered(mage)), (3, 3));
    }
}

// ---- "double the number of +1/+1 counters" puts that many more (CR 701.10e) ----

const BRANCHING: &str = "Branching Evolution";
const ANTHEM: &str = "Dictate of Heliod"; // +2/+2: a 0/0 lives without counters

/// The permanents in play that change a doubling (true: an opponent's), and what 3 counters become.
const DOUBLED_FROM_3: &[(&[(bool, &str)], i32)] = &[
    (&[], 6),
    (&[(false, SCALES)], 3 + 4),
    (&[(false, "Kami of Whispered Hopes")], 3 + 4),
    (&[(false, LAEZEL)], 3 + 4),
    (&[(false, SCALES), (false, SCALES)], 3 + 5),
    (&[(false, BRANCHING)], 3 + 6),
    (&[(false, SEASON)], 3 + 6),
    (&[(false, VORINCLEX)], 3 + 6),
    (&[(false, SCALES), (false, BRANCHING)], 3 + 8), // the plus-one first
    (&[(true, VORINCLEX)], 3 + 1),
    (&[(false, SCALES), (true, VORINCLEX)], 3 + 2),
    (&[(true, SCALES)], 6),
    (&[(true, BRANCHING)], 6),
    (&[(true, SEASON)], 6),
];

/// What makes a creature double its counters.
type SetOff = fn(&mut Game);

/// The creatures that double their own counters, each with what sets it off. Voracious Hydra's is
/// an enters trigger: `voracious_hydra_doubles_what_it_entered_with`.
const DOUBLES_ITSELF: &[(&str, SetOff)] = &[
    ("Mossborn Hydra", |g| {
        let land = hand(g, 0, "Plains");
        act(g, Action::PlayLand(land));
        settle(g);
    }),
    ("Primordial Hydra", |g| {
        let next = 3 + g.n_players() as u32;
        turn_of(g, next, 0);
    }),
    ("Sisterhood of Karn", |g| {
        let f = graveyard(g, 0, "Faithless Looting");
        act(g, Action::CastFlashback(f));
        settle(g);
    }),
];

/// `name` in play at `n` seats with `start` counters among `others`, after it doubled them.
fn doubled(n: usize, name: &str, set_off: SetOff, start: i32, others: &[(bool, &str)]) -> (Game, ObjId) {
    let mut g = game_with(n, 8);
    for p in 0..n {
        put(&mut g, p, "Plains"); // no one runs out
    }
    for &(theirs, other) in others {
        put(&mut g, if theirs { far(n) } else { 0 }, other);
    }
    let c = put(&mut g, 0, name);
    plus(&mut g, c, start);
    clear_log();
    set_off(&mut g);
    assert_eq!(o(&g, c).zone, Zone::Battlefield, "{name}");
    (g, c)
}

#[test]
fn doubling_its_own_counters_puts_that_many_more_on_it() {
    let mut wrong = Vec::new();
    for &(name, set_off) in DOUBLES_ITSELF {
        for n in [2, 4] {
            for &(others, want) in DOUBLED_FROM_3 {
                let (g, c) = doubled(n, name, set_off, 3, others);
                let got = o(&g, c).counters;
                if got != want {
                    wrong.push(format!("{name}, {n} seats, {others:?}: {got}, not {want}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// No counters: none are put, so no "that many plus one" and no trigger. -1/-1 counters (kept as a
/// negative count) aren't doubled either.
#[test]
fn doubling_no_counters_does_nothing() {
    for &(name, set_off) in DOUBLES_ITSELF {
        for n in [2, 4] {
            for start in [0, -1] {
                let board = [
                    (false, ANTHEM),
                    (false, SCALES),
                    (false, SEASON),
                    (false, LAEZEL),
                    (false, ALL_WILL_BE_ONE),
                ];
                let (g, c) = doubled(n, name, set_off, start, &board);
                assert_eq!(o(&g, c).counters, start, "{name}, {n} seats");
                assert_eq!(triggered(c), 1, "{name}, {n} seats: its own ability");
                assert_eq!(lost(&g), 0, "{name}, {n} seats: All Will Be One");
            }
        }
    }
}

/// The counters doubling puts are counters put: All Will Be One and Simic Ascendancy see them once.
#[test]
fn doubling_triggers_counters_put_once() {
    for &(name, set_off) in DOUBLES_ITSELF {
        for n in [2, 4] {
            let board = [(false, SCALES), (false, ALL_WILL_BE_ONE)];
            let (g, c) = doubled(n, name, set_off, 3, &board);
            assert_eq!((o(&g, c).counters, lost(&g)), (7, 4), "{name}, {n} seats");
            let board = [(false, SCALES), (false, "Simic Ascendancy")];
            let (g, _) = doubled(n, name, set_off, 3, &board);
            let ascendancy = named(&g, 0, "Simic Ascendancy")[0];
            assert_eq!(o(&g, ascendancy).kind_counters, 4, "{name}, {n} seats");
            assert_eq!(triggered(ascendancy), 1, "{name}, {n} seats");
        }
    }
}

/// X counters as it enters, one event; then its trigger's doubling, another.
#[test]
fn voracious_hydra_doubles_what_it_entered_with() {
    for n in [2, 4] {
        for (x, others, want) in [
            (3, vec![], 6),
            (3, vec![(false, SCALES)], 4 + 5),
            (3, vec![(false, BRANCHING)], 6 + 12),
            (3, vec![(false, SEASON)], 6 + 12),
            (3, vec![(false, SCALES), (false, BRANCHING)], 8 + 18),
            (6, vec![(true, VORINCLEX)], 3 + 1),
            (0, vec![], 0),
            (0, vec![(false, SCALES), (false, SEASON)], 0),
        ] {
            let mut g = game_with(n, 8);
            for &(theirs, other) in &others {
                put(&mut g, if theirs { far(n) } else { 0 }, other);
            }
            let c = hand(&mut g, 0, "Voracious Hydra");
            act(&mut g, Action::CastX(c, x));
            settle(&mut g); // the first mode doubles
            assert_eq!(o(&g, c).zone, Zone::Battlefield);
            assert_eq!(o(&g, c).counters, want, "{n} seats, X = {x}, {others:?}");
        }
    }
}

/// "On each creature you control" already put the counters: one event for each creature that has
/// some, none for the others, and an opponent's stay as they are.
#[test]
fn doubling_each_of_your_creatures_was_right() {
    type Way = (&'static str, fn(&mut Game, ObjId, usize));
    let ways: [Way; 2] = [
        ("Kalonian Hydra", |g, c, q| attack(g, &[(c, q)], first)),
        ("Bristly Bill, Spine Sower", |g, c, _| activate(g, c, 0, first)),
    ];
    for (name, set_off) in ways {
        for n in [2, 4] {
            for (others, want) in [
                (vec![], [8, 4, 0, -1]),
                (vec![SCALES], [9, 5, 0, -1]),
                (vec![SEASON], [12, 6, 0, -1]),
                (vec![SCALES, BRANCHING], [14, 8, 0, -1]),
            ] {
                let mut g = multi(n);
                for other in &others {
                    put(&mut g, 0, other);
                }
                let c = put(&mut g, 0, name);
                let mine = [c, put(&mut g, 0, V), put(&mut g, 0, V), put(&mut g, 0, V)];
                for (id, k) in mine.into_iter().zip([4, 2, 0, -1]) {
                    plus(&mut g, id, k);
                }
                let theirs = put(&mut g, far(n), V);
                plus(&mut g, theirs, 3);
                set_off(&mut g, c, far(n));
                assert_eq!(
                    mine.map(|id| o(&g, id).counters),
                    want,
                    "{name}, {n} seats, {others:?}"
                );
                assert_eq!(o(&g, theirs).counters, 3);
            }
        }
    }
}

#[test]
fn every_lane_w4_c_scales_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_SCALES_SCRIPTED {
        supported(name);
    }
    for path in ["Hardened Scales", VORINCLEX, LAEZEL, SEASON, GRUMGULLY, MIMIC] {
        supported(path);
    }
}
