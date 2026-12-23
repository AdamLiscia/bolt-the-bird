//! Cards push 4, engine lane fill4. Scripts in src/scripts/w4_c_fill4.rs. Helpers from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::scripts::W4_C_FILL4_SCRIPTED;
use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, LpPbWhy, ObjId, Pending, Step, Target, W4cFill4Ask,
    Zone,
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

fn table(n: usize, board: &[(usize, &str)]) -> (Game, Vec<ObjId>) {
    let mut g = multi(n);
    let ids = board.iter().map(|&(p, name)| put(&mut g, p, name)).collect();
    (g, ids)
}

/// Plays on until `done`, declaring as little as the rules allow and turning every offer down.
fn on_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?} on turn {}", g.pending, g.turn);
        let l = g.legal_actions();
        let a = [
            Action::FinishAttacks,
            Action::FinishBlocks,
            Action::PassPriority,
            Action::No,
        ]
        .into_iter()
        .find(|a| l.contains(a))
        .unwrap_or(l[0]);
        act(g, a);
    }
}

/// `turn_of`, declaring as little as the rules allow and turning every offer and payment down.
fn turn_of_no(g: &mut Game, turn: u32, q: usize) {
    on_until(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Seat `p` declares attackers on turn `turn`.
const BEAR: &str = "Runeclaw Bear";
const LIONS: &str = "Savannah Lions";
const TURTLE: &str = "Aegis Turtle";

// Colors as C.A.M.P.'s question and trigger have them.
const BLUE: u8 = 2;
const GREEN: u8 = 16;

/// `n` seats with only these permanents.
fn bare(n: usize, board: &[(usize, &str)]) -> (Game, Vec<ObjId>) {
    let mut g = game_with(n, 0);
    let ids = board.iter().map(|&(p, name)| put(&mut g, p, name)).collect();
    (g, ids)
}

fn attach(g: &mut Game, x: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[x.0 as usize].attached_to = Some((to, zcc));
}

fn attached(g: &Game, x: ObjId) -> Option<ObjId> {
    g.obj(x).attached_to.map(|a| a.0)
}

/// The question of this lane now asked: of whom, about what, which one.
fn asked(g: &Game) -> Option<(usize, ObjId, W4cFill4Ask)> {
    match g.decision {
        Some(Decision::LpPbAsk {
            source,
            player,
            why: LpPbWhy::W4cFill4Pick(ask),
        }) => Some((player, source, ask)),
        _ => None,
    }
}

/// Passes until seat `p` has priority.
fn priority_to(g: &mut Game, p: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(p) {
        guard += 1;
        assert!(guard < 10, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

#[test]
fn every_lane_w4_c_fill4_card_is_supported() {
    for name in W4_C_FILL4_SCRIPTED {
        supported(name);
    }
    // Exchange of Words: [needs:other] exchanging the text boxes of two creatures
}

/// Games of cards that pass through every hook (payments, mana abilities, lands that make two mana,
/// Auras and Equipment, deaths, blocks, copies) go the same way with the lane's flag on and off.
#[test]
fn games_without_the_lanes_cards_are_the_same() {
    let pool = [
        "Lightning Bolt",
        BEAR,
        LIONS,
        TURTLE,
        "Divination",
        "Murder",
        "Damnation",
        "Shivan Dragon",
        "Giant Growth",
        "Sol Ring",
        "Breeding Pool",
        "Simic Growth Chamber",
        "Yavimaya Coast",
        "Llanowar Elves",
        "Bonesplitter",
        "Rancor",
        "Wild Growth",
        "Clone",
        "Village Rites",
        "Swords to Plowshares",
        "Forest",
        "Swamp",
    ];
    let set = set("CMD").unwrap();
    let known: Vec<usize> = pool
        .iter()
        .filter_map(|n| set.index_of(n))
        .filter(|&d| set.supported[d])
        .collect();
    assert!(known.len() >= 16, "{} cards", known.len());
    for (seats, seed) in [(2, 1u64), (2, 2), (4, 3), (4, 4)] {
        let mut g = multi(seats);
        for p in 0..seats {
            for (i, &d) in known.iter().enumerate() {
                let zone = [Zone::Hand, Zone::Battlefield, Zone::Library][(i + p) % 3];
                let permanent = set.defs[d].types.is_permanent() && !set.defs[d].aura;
                let zone = if permanent { zone } else { Zone::Hand };
                g.add_card(p, d, zone);
            }
        }
        assert!(!g.w4cf4.on, "set only by the lane's own cards");
        let mut on = g.clone();
        on.w4cf4.on = true;
        let mut roll = seed;
        for _ in 0..500 {
            if g.is_over() {
                break;
            }
            let (a, b) = (g.legal_actions(), on.legal_actions());
            assert_eq!(a, b, "{seats} seats, seed {seed}");
            roll = roll
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let pick = a[(roll >> 33) as usize % a.len()];
            act(&mut g, pick);
            act(&mut on, pick);
            let state = |g: &Game| {
                let o: Vec<_> = g
                    .objects
                    .iter()
                    .map(|o| (o.zone, o.zcc, o.def, o.controller, o.tapped, o.attached_to))
                    .collect();
                (o, life(g), g.items.len(), g.triggered.len(), g.pending)
            };
            assert_eq!(
                state(&g),
                state(&on),
                "{seats} seats, seed {seed}, after {pick:?}"
            );
        }
        put(&mut g, 0, "C.A.M.P.");
        assert!(g.w4cf4.on);
    }
}

// ---- C.A.M.P. ----

#[test]
fn camp_fortifies_only_a_land_you_control() {
    // CR 702.67a: "Attach this Fortification to target land you control. Activate only as a sorcery."
    for n in [2, 4] {
        let (mut g, v) = bare(
            n,
            &[
                (0, "C.A.M.P."),
                (0, "Forest"),
                (0, "Plains"),
                (0, "Plains"),
                (0, BEAR),
                (n - 1, "Forest"),
            ],
        );
        act(&mut g, Action::Activate(v[0], 0));
        assert_eq!(object_targets(&g), [v[1], v[2], v[3]]);
        run(&mut g, pick(vec![obj(v[1])]));
        assert_eq!(attached(&g, v[0]), Some(v[1]));
        // Paying for it tapped the Forest before it was fortified: nothing triggered.
        assert_eq!(g.obj(v[4]).counters, 0);
        // Once the land is gone, the Fortification stays, unattached (CR 301.5c, 301.6, 704.5n).
        g.move_card(v[1], Zone::Graveyard);
        let ring = hand(&mut g, 0, "Memnite");
        act(&mut g, Action::Cast(ring));
        run(&mut g, first);
        assert_eq!((attached(&g, v[0]), g.obj(v[0]).zone), (None, Zone::Battlefield));
        // As a sorcery only: not with a spell on the stack.
        for _ in 0..3 {
            put(&mut g, 0, "Plains");
        }
        assert!(g.legal_actions().contains(&Action::Activate(v[0], 0)));
        let spell = hand(&mut g, 0, "Memnite");
        act(&mut g, Action::Cast(spell));
        assert!(!g.legal_actions().contains(&Action::Activate(v[0], 0)));
    }
}

#[test]
fn camp_counts_a_lands_mana_and_creates_junk_for_a_shared_color() {
    for n in [2, 4] {
        // (the land, the color it's tapped for, the creature, whether it shares a color)
        for (land, c, creature, shares) in [
            ("Forest", 4, BEAR, true),
            ("Forest", 4, LIONS, false),
            ("Plains", 0, LIONS, true),
            ("Darksteel Citadel", 5, BEAR, false),
            ("Darksteel Citadel", 5, "Memnite", false),
        ] {
            let (mut g, v) = bare(n, &[(0, "C.A.M.P."), (0, land), (0, creature), (n - 1, BEAR)]);
            g.manual_mana[0] = true;
            attach(&mut g, v[0], v[1]);
            act(&mut g, Action::TapForMana(v[1], c));
            assert_eq!(object_targets(&g), [v[2]], "a creature you control");
            run(&mut g, first);
            assert_eq!(g.obj(v[2]).counters, 1, "{land} and {creature}");
            assert_eq!(
                tokens(&g, 0, "Junk").len(),
                shares as usize,
                "{land} and {creature}"
            );
            assert_eq!(g.players[0].pool.len(), 1, "the mana is still there");
        }
    }
}

#[test]
fn camp_knows_the_color_a_payment_needed() {
    for n in [2, 4] {
        // {U} from a Forest Island is blue: no question.
        let (mut g, v) = bare(n, &[(0, "C.A.M.P."), (0, "Breeding Pool"), (0, BEAR)]);
        attach(&mut g, v[0], v[1]);
        let turtle = hand(&mut g, 0, TURTLE);
        act(&mut g, Action::Cast(turtle));
        assert_eq!(asked(&g), None);
        assert_eq!(object_targets(&g), [v[2]]);
        run(&mut g, first);
        assert_eq!(g.obj(v[2]).counters, 1);
        assert!(tokens(&g, 0, "Junk").is_empty(), "blue mana, a green creature");
        assert_eq!(g.obj(turtle).zone, Zone::Battlefield);
    }
}

#[test]
fn camp_asks_which_color_when_the_payment_leaves_it_open() {
    for n in [2, 4] {
        for (says, junk) in [(GREEN, 1), (BLUE, 0)] {
            // {1} from a Forest Island.
            let (mut g, v) = bare(n, &[(0, "C.A.M.P."), (0, "Breeding Pool"), (0, BEAR)]);
            attach(&mut g, v[0], v[1]);
            let ring = hand(&mut g, 0, "Sol Ring");
            act(&mut g, Action::Cast(ring));
            assert_eq!(asked(&g), Some((0, v[1], W4cFill4Ask::ManaColor)));
            assert_eq!(g.legal_actions(), [Action::Mode(BLUE), Action::Mode(GREEN)]);
            act(&mut g, Action::Mode(says));
            assert_eq!(
                g.obj(ring).zone,
                Zone::Stack,
                "it's put on the stack above the spell"
            );
            run(&mut g, first);
            assert_eq!(g.obj(v[2]).counters, 1);
            assert_eq!(tokens(&g, 0, "Junk").len(), junk);
            assert_eq!(g.obj(ring).zone, Zone::Battlefield);
        }
    }
}

/// Another ability that waits at the same moment keeps its own number, also one below zero: Minn's
/// trigger for an Illusion with power -1, sacrificed for the spell the fortified land paid for.
#[test]
fn camp_leaves_other_waiting_triggers_as_they_are() {
    for n in [2, 4] {
        let (mut g, v) = bare(
            n,
            &[
                (0, "C.A.M.P."),
                (0, "Swamp"),
                (0, "Minn, Wily Illusionist"),
                (0, "Dream Stalker"), // an Illusion, 1/5
            ],
        );
        attach(&mut g, v[0], v[1]);
        g.objects[v[3].0 as usize].counters = -2;
        assert_eq!(g.power(v[3]), -1);
        let bear = hand(&mut g, 0, BEAR);
        let rites = hand(&mut g, 0, "Village Rites");
        act(&mut g, Action::CastWith(rites, v[3]));
        run(&mut g, |g| {
            assert!(
                !g.legal_actions().contains(&Action::Pick(bear)),
                "mana value 2, power -1"
            );
            first(g)
        });
        assert_eq!(g.obj(v[3]).zone, Zone::Graveyard);
        assert_eq!(g.obj(bear).zone, Zone::Hand);
        assert_eq!(g.obj(v[2]).counters, 1, "C.A.M.P. triggered as well");
    }
}

#[test]
fn camp_two_lands_in_one_payment_settle_each_other() {
    // {G}{U} from two Forest Islands: once one is said to have made one color, the other made the other.
    let (mut g, v) = bare(
        2,
        &[
            (0, "C.A.M.P."),
            (0, "C.A.M.P."),
            (0, "Breeding Pool"),
            (0, "Breeding Pool"),
            (0, BEAR),
        ],
    );
    attach(&mut g, v[0], v[2]);
    attach(&mut g, v[1], v[3]);
    let spell = hand(&mut g, 0, "Growth Spiral");
    act(&mut g, Action::Cast(spell));
    assert!(
        matches!(asked(&g), Some((0, _, W4cFill4Ask::ManaColor))),
        "{:?}",
        g.decision
    );
    act(&mut g, Action::Mode(GREEN));
    assert_eq!(asked(&g), None, "the other one made the blue mana");
    run(&mut g, first);
    assert_eq!(g.obj(v[4]).counters, 2);
    assert_eq!(tokens(&g, 0, "Junk").len(), 1);
}

#[test]
fn camp_a_pain_land_that_did_no_damage_made_colorless_mana() {
    for n in [2, 4] {
        let (mut g, v) = bare(n, &[(0, "C.A.M.P."), (0, "Adarkar Wastes"), (0, LIONS)]);
        attach(&mut g, v[0], v[1]);
        let ring = hand(&mut g, 0, "Sol Ring");
        act(&mut g, Action::Cast(ring));
        assert_eq!(asked(&g), None);
        run(&mut g, first);
        assert_eq!((g.obj(v[2]).counters, life(&g)[0]), (1, 40));
        assert!(tokens(&g, 0, "Junk").is_empty());
        // {W}: it hurts, and the mana was white.
        let (mut g, v) = bare(n, &[(0, "C.A.M.P."), (0, "Adarkar Wastes"), (0, LIONS)]);
        attach(&mut g, v[0], v[1]);
        let other = hand(&mut g, 0, LIONS);
        act(&mut g, Action::Cast(other));
        run(&mut g, pick(vec![obj(v[2])]));
        assert_eq!((g.obj(v[2]).counters, life(&g)[0]), (1, 39));
        assert_eq!(tokens(&g, 0, "Junk").len(), 1);
    }
}

#[test]
fn camp_a_bounce_land_makes_both_colors() {
    for n in [2, 4] {
        for creature in [LIONS, TURTLE] {
            let (mut g, v) = bare(n, &[(0, "C.A.M.P."), (0, "Azorius Chancery"), (0, creature)]);
            attach(&mut g, v[0], v[1]);
            let ring = hand(&mut g, 0, "Sol Ring");
            act(&mut g, Action::Cast(ring));
            assert_eq!(asked(&g), None, "{{W}}{{U}}, whichever was spent");
            run(&mut g, first);
            assert_eq!(g.obj(v[2]).counters, 1);
            assert_eq!(tokens(&g, 0, "Junk").len(), 1, "{creature}");
        }
    }
}

#[test]
fn camp_a_mana_ability_an_aura_gives_the_land_counts() {
    // CR 106.12: to tap a permanent for mana is to activate a mana ability of it with {T} in its cost.
    for n in [2, 4] {
        for (c, junk) in [(1, 0), (4, 1)] {
            let (mut g, v) = bare(
                n,
                &[(0, "C.A.M.P."), (0, "Forest"), (0, "Gift of Paradise"), (0, BEAR)],
            );
            attach(&mut g, v[0], v[1]);
            attach(&mut g, v[2], v[1]);
            act(&mut g, Action::Activate(v[2], 0));
            act(&mut g, Action::Mode(c));
            assert_eq!(object_targets(&g), [v[3]], "{:?}", g.pending);
            run(&mut g, first);
            assert_eq!(g.obj(v[3]).counters, 1, "once, for two mana");
            assert_eq!(tokens(&g, 0, "Junk").len(), junk);
        }
    }
}

#[test]
fn camp_triggers_for_an_opponent_who_taps_the_land() {
    // Seat 2 has the land; C.A.M.P. and its trigger are seat 0's.
    let (mut g, v) = bare(4, &[(0, "C.A.M.P."), (2, "Forest"), (0, BEAR), (2, BEAR)]);
    g.manual_mana[2] = true;
    attach(&mut g, v[0], v[1]);
    priority_to(&mut g, 2);
    act(&mut g, Action::TapForMana(v[1], 4));
    assert_eq!(object_targets(&g), [v[2]], "{:?}", g.pending);
    run(&mut g, first);
    assert_eq!((g.obj(v[2]).counters, g.obj(v[3]).counters), (1, 0));
    assert_eq!((tokens(&g, 0, "Junk").len(), tokens(&g, 2, "Junk").len()), (1, 0));
}

#[test]
fn camp_leaves_other_lands_and_equipment_as_they_were() {
    for n in [2, 4] {
        let (mut g, v) = bare(
            n,
            &[
                (0, "C.A.M.P."),
                (0, "Forest"),
                (0, "Breeding Pool"),
                (0, "Azorius Chancery"),
                (0, BEAR),
                (0, "Bonesplitter"),
            ],
        );
        attach(&mut g, v[5], v[4]);
        // Unattached, and nothing is asked or triggers.
        for name in ["Sol Ring", TURTLE] {
            let c = hand(&mut g, 0, name);
            act(&mut g, Action::Cast(c));
            assert_eq!((g.pending, g.items.len()), (Pending::Priority(0), 1), "{name}");
            run(&mut g, first);
        }
        assert_eq!((g.obj(v[4]).counters, g.power(v[4])), (0, 4));
        assert_eq!(attached(&g, v[5]), Some(v[4]), "an Equipment stays on a creature");
        // And not on a land (CR 301.5).
        attach(&mut g, v[5], v[1]);
        act(&mut g, Action::PassPriority);
        assert_eq!(attached(&g, v[5]), None);
    }
}

// ---- Harold and Bob, First Numens ----

const HAROLD: &str = "Harold and Bob, First Numens";

/// `n` seats; seat 0 kills seat `q`'s Harold and Bob with Murder, answering with `f`.
fn killed(
    n: usize,
    q: usize,
    board: &[(usize, &str)],
    f: impl FnMut(&Game) -> Action,
) -> (Game, ObjId, Vec<ObjId>) {
    let (mut g, v) = bare(n, board);
    let harold = put(&mut g, q, HAROLD);
    for _ in 0..3 {
        put(&mut g, 0, "Swamp");
    }
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    act(&mut g, Action::Target(obj(harold)));
    run(&mut g, f);
    (g, harold, v)
}

#[test]
fn harold_and_bob_return_as_an_aura_on_a_forest_you_choose() {
    for n in [2, 4] {
        let q = n - 2; // seat 0's own, or seat 2's
        let board = [
            (q, "Forest"),
            (q, "Breeding Pool"),
            (q, "Plains"),
            (n - 1, "Forest"),
        ];
        let mut offered = Vec::new();
        let (mut g, harold, v) = killed(n, q, &board, |g| {
            // CR 303.4f: its controller chooses; only Forests they control.
            if asked(g).is_some() {
                offered = g.legal_actions();
                return offered[1];
            }
            first(g)
        });
        assert_eq!(offered, [Action::Pick(v[0]), Action::Pick(v[1])]);
        assert_eq!(
            (g.obj(harold).zone, g.obj(harold).controller),
            (Zone::Battlefield, q)
        );
        assert_eq!(attached(&g, harold), Some(v[1]));
        let t = g.types_of(harold);
        assert!(t.enchantment && t.legendary && !t.creature, "{t:?}");
        assert!(g.has_subtype(harold, "Aura") && !g.has_subtype(harold, "Treefolk"));
        assert_eq!(g.def_of(harold).name, HAROLD);
        assert_eq!(g.colors_of(harold), [false, false, false, false, true]);
        // "{T}: Add three mana of any one color. You get two rad counters."
        priority_to(&mut g, q);
        act(&mut g, Action::Activate(harold, 0));
        assert_eq!(g.legal_actions(), (0..5).map(Action::Mode).collect::<Vec<_>>());
        act(&mut g, Action::Mode(3));
        assert!(g.obj(v[1]).tapped && !g.obj(v[0]).tapped);
        assert_eq!(g.players[q].pool.len(), 3);
        assert!(g.players[q]
            .pool
            .iter()
            .all(|m| m.colors == [false, false, false, true, false]));
        let rad: Vec<i32> = (0..n).map(|p| g.t8.rad[p].0).collect();
        assert_eq!(rad, (0..n).map(|p| 2 * (p == q) as i32).collect::<Vec<_>>());
    }
}

#[test]
fn harold_and_bobs_rad_counters_mill() {
    // CR 729.1: they mill that many cards; for each nonland card milled this way, they lose 1 life and a
    // rad counter.
    let (mut g, harold, _) = killed(2, 0, &[(0, "Forest")], first);
    act(&mut g, Action::Activate(harold, 0));
    act(&mut g, Action::Mode(4));
    for _ in 0..2 {
        g.add_card(0, cid(BEAR), Zone::Library);
    }
    let own = g.add_card(0, cid("Island"), Zone::Library); // the turn's draw
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(own).zone, Zone::Hand);
    let bears = g.players[0]
        .graveyard
        .iter()
        .filter(|&&c| g.def_of(c).name == BEAR);
    assert_eq!(bears.count(), 2);
    assert_eq!((life(&g)[0], g.t8.rad[0].0), (38, 0));
}

#[test]
fn harold_and_bob_stay_in_the_graveyard_without_a_forest() {
    // CR 303.4g: "... If the Aura can't legally enchant ... it remains in its current zone".
    for n in [2, 4] {
        let (g, harold, _) = killed(n, n - 2, &[(n - 2, "Plains"), (n - 1, "Forest")], first);
        assert_eq!(g.obj(harold).zone, Zone::Graveyard);
        assert!(g.def_of(harold).types.creature, "the card it was");
        assert_eq!(asked(&g), None);
    }
}

#[test]
fn harold_and_bob_as_an_aura_need_a_forest_you_control() {
    for n in [2, 4] {
        let q = n - 2;
        let (mut g, harold, v) = killed(n, q, &[(q, "Forest"), (q, "Forest")], first);
        let on = attached(&g, harold).expect("attached");
        assert!(v.contains(&on));
        // Somebody else takes the land: CR 704.5m. It isn't a creature, so it doesn't return again,
        // though there's another Forest.
        g.objects[on.0 as usize].controller = n - 1;
        act(&mut g, Action::PassPriority);
        run(&mut g, first);
        assert_eq!(g.obj(harold).zone, Zone::Graveyard);
        assert!(
            g.def_of(harold).types.creature && !g.def_of(harold).aura,
            "its own card again"
        );
        // Cast or reanimated later, it's a 3/3 that returns once more.
        g.move_card(harold, Zone::Battlefield);
        assert_eq!((g.power(harold), g.toughness(harold)), (3, 3));
        g.move_card(harold, Zone::Graveyard);
        act(&mut g, Action::PassPriority);
        run(&mut g, first);
        assert_eq!(
            (g.obj(harold).zone, g.types_of(harold).creature),
            (Zone::Battlefield, false)
        );
    }
}

#[test]
fn harold_and_bob_dont_return_if_they_werent_a_creature() {
    // Song of the Dryads: "Enchanted permanent is a colorless Forest land."
    for n in [2, 4] {
        let (mut g, v) = bare(n, &[(0, HAROLD), (0, "Forest"), (n - 1, "Song of the Dryads")]);
        attach(&mut g, v[2], v[0]);
        assert!(!g.types_of(v[0]).creature);
        g.move_card(v[0], Zone::Graveyard);
        act(&mut g, Action::PassPriority);
        run(&mut g, first);
        assert_eq!(g.obj(v[0]).zone, Zone::Graveyard);
    }
}

#[test]
fn harold_and_bob_dont_return_from_elsewhere() {
    // CR 400.7: a card that left the graveyard before the trigger resolves is a new object.
    let (mut g, v) = bare(2, &[(0, HAROLD), (0, "Forest")]);
    g.move_card(v[0], Zone::Graveyard);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.items.len() + g.triggered.len(), 1);
    g.move_card(v[0], Zone::Exile);
    g.move_card(v[0], Zone::Graveyard);
    run(&mut g, first);
    assert_eq!(g.obj(v[0]).zone, Zone::Graveyard);
}

#[test]
fn a_copy_of_the_aura_is_the_creature_card() {
    // What the effect made of it isn't copiable (CR 707.2).
    let (mut g, harold, _) = killed(
        2,
        0,
        &[(0, "Forest"), (0, "Island"), (0, "Island"), (0, "Island")],
        first,
    );
    let copy = hand(&mut g, 0, "Copy Enchantment");
    let mut twins = Vec::new();
    cast_with(&mut g, copy, |g| {
        // The legend rule asks with both there.
        if g.obj(copy).zone == Zone::Battlefield && g.def_of(copy).name == HAROLD {
            twins.push((
                g.types_of(copy).creature,
                g.power(copy),
                g.types_of(harold).creature,
            ));
        }
        let l = g.legal_actions();
        let copies = [Action::Pick(harold), Action::Target(obj(harold)), Action::Yes];
        copies.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
    });
    assert_eq!(twins, [(true, 3, false)]);
}

#[test]
fn other_creatures_die_and_auras_stay_as_before() {
    for n in [2, 4] {
        let (mut g, v) = bare(
            n,
            &[(0, HAROLD), (0, "Forest"), (0, BEAR), (0, "Gift of Paradise")],
        );
        attach(&mut g, v[3], v[1]);
        g.move_card(v[2], Zone::Graveyard);
        act(&mut g, Action::PassPriority);
        assert!(g.items.is_empty() && g.triggered.is_empty());
        assert_eq!(attached(&g, v[3]), Some(v[1]));
        // Another land Aura doesn't mind whose land it is.
        g.objects[v[1].0 as usize].controller = 1;
        priority_to(&mut g, 1);
        assert_eq!(attached(&g, v[3]), Some(v[1]));
    }
}

// ---- Clara Oswald ----

const CLARA: &str = "Clara Oswald";
const DOCTOR: &str = "The Eighth Doctor";

/// A game as it's made, before anyone keeps a hand, with these commanders; the first player is seat
/// `first`.
fn new_game(commanders: &[&[&str]], first: usize) -> Game {
    let deck: Vec<usize> = (0..99)
        .map(|i| cid(["Plains", "Island", "Swamp", "Mountain", "Forest", BEAR, LIONS][i % 7]))
        .collect();
    let decks: Vec<&[usize]> = commanders.iter().map(|_| deck.as_slice()).collect();
    let cmd: Vec<Vec<usize>> = commanders
        .iter()
        .map(|c| c.iter().map(|&x| cid(x)).collect())
        .collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, first);
    g.auto_pass = false;
    g
}

fn hand_names(g: &Game, p: usize) -> Vec<String> {
    let hand = g.players[p].hand.iter();
    hand.map(|&c| g.def_of(c).name.clone()).collect()
}

const OTHER: &str = "Ms. Bumbleflower";
const RED: [bool; 5] = [false, false, false, true, false];

#[test]
fn clara_asks_her_color_before_the_hands_are_drawn() {
    // CR 903.4b: "The player reveals that choice as they put their commander into the command zone
    // before the game begins."
    for n in [2, 4] {
        for first in [0, 1] {
            let mut cmd: Vec<&[&str]> = vec![&[OTHER]; n];
            let without = new_game(&cmd, first);
            assert_eq!(
                without.pending,
                Pending::Mulligan(first),
                "no question without her"
            );
            cmd[n - 2] = &[CLARA];
            let mut g = new_game(&cmd, first);
            let clara = g.commanders[n - 2].expect("a commander");
            assert_eq!(g.decision, Some(Decision::ChooseColor { card: clara }));
            assert!((0..n).all(|p| g.players[p].hand.is_empty()));
            assert!((0..n).all(|p| g.players[p].library.len() == 99));
            assert_eq!(g.legal_actions(), (0..5).map(Action::Mode).collect::<Vec<_>>());
            act(&mut g, Action::Mode(3));
            assert_eq!(g.pending, Pending::Mulligan(first));
            for p in 0..n {
                assert_eq!(hand_names(&g, p), hand_names(&without, p), "the same deal");
                assert_eq!(g.players[p].library.len(), 92);
                assert!(g.players[p].hand.iter().all(|&c| g.obj(c).zone == Zone::Hand));
            }
            assert_eq!(g.colors_of(clara), RED);
            assert_eq!(g.def_of(clara).color_identity, RED);
            for _ in 0..n {
                act(&mut g, Action::Keep);
            }
            assert_eq!((g.turn, g.active), (1, first));
        }
    }
}

#[test]
fn each_clara_is_asked_about_in_turn_order() {
    // As a partner too: "Doctor's companion".
    let mut g = new_game(&[&[OTHER], &[CLARA], &[DOCTOR, CLARA], &[OTHER]], 2);
    let (one, two) = (g.commanders[1].unwrap(), g.partners[2].unwrap());
    assert_eq!(g.decision, Some(Decision::ChooseColor { card: two }));
    act(&mut g, Action::Mode(0));
    assert_eq!(g.decision, Some(Decision::ChooseColor { card: one }));
    act(&mut g, Action::Mode(4));
    assert_eq!(g.pending, Pending::Mulligan(2));
    assert_eq!(g.colors_of(two), [true, false, false, false, false]);
    assert_eq!(g.colors_of(one), [false, false, false, false, true]);
}

#[test]
fn clara_keeps_her_color_wherever_she_goes() {
    // CR 607.2p: "... continues to refer to that choice as the object changes zones during the game."
    let mut g = new_game(&[&[CLARA], &[OTHER]], 0);
    let clara = g.commanders[0].unwrap();
    act(&mut g, Action::Mode(3));
    act(&mut g, Action::Keep);
    act(&mut g, Action::Keep);
    for _ in 0..6 {
        put(&mut g, 0, "Island");
    }
    let tower = put(&mut g, 0, "Command Tower");
    let other = put(&mut g, 0, CLARA);
    assert_eq!(
        g.colors_of(other),
        [false; 5],
        "not a commander: no choice, no color"
    );
    g.move_card(other, Zone::Exile);
    g.start_turn(3, 0);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    // Her color is her owner's commander's color identity.
    g.manual_mana[0] = true;
    let l = g.legal_actions();
    let taps = |c| l.contains(&Action::TapForMana(tower, c));
    assert_eq!((0..5).filter(|&c| taps(c)).collect::<Vec<_>>(), [3]);
    g.manual_mana[0] = false;
    act(&mut g, Action::Cast(clara));
    run(&mut g, first);
    assert_eq!((g.obj(clara).zone, g.colors_of(clara)), (Zone::Battlefield, RED));
    for zone in [
        Zone::Hand,
        Zone::Battlefield,
        Zone::Exile,
        Zone::Battlefield,
        Zone::Graveyard,
    ] {
        g.move_card(clara, zone);
        assert_eq!(g.colors_of(clara), RED, "{zone:?}");
    }
}

/// A game at `n` seats after the mulligans, the last seat's commander a red Clara.
fn red_clara(n: usize) -> (Game, ObjId) {
    let mut cmd: Vec<&[&str]> = vec![&[OTHER]; n];
    cmd[n - 1] = &[CLARA];
    let mut g = new_game(&cmd, 0);
    let clara = g.commanders[n - 1].unwrap();
    act(&mut g, Action::Mode(3));
    for _ in 0..n {
        act(&mut g, Action::Keep);
    }
    (g, clara)
}

/// The games `viewer`'s search imagines. In each, Clara is one card, that one, and red; nothing else
/// is red because of her.
fn imagined_with_clara(g: &Game, viewer: usize, clara: ObjId) -> Vec<Game> {
    let world = |seed| {
        let mut h = g.clone();
        h.determinize(viewer, seed);
        let named = h.objects.iter().filter(|o| h.def_of(o.id).name == CLARA);
        assert_eq!(
            named.map(|o| o.id).collect::<Vec<_>>(),
            [clara],
            "seat {viewer}, seed {seed}"
        );
        assert_eq!(h.colors_of(clara), RED, "seat {viewer}, seed {seed}");
        assert_eq!(h.def_of(clara).color_identity, RED);
        let formed = h.objects.iter().filter(|o| o.w3cc.form > 0);
        assert_eq!(formed.map(|o| o.id).collect::<Vec<_>>(), [clara]);
        for q in &h.players {
            assert!(q.hand.iter().all(|&x| h.obj(x).zone == Zone::Hand));
            assert!(q.library.iter().all(|&x| h.obj(x).zone == Zone::Library));
        }
        h
    };
    (0..200).map(world).collect()
}

#[test]
fn a_hidden_clara_is_red_and_could_be_anywhere_in_a_search() {
    for n in [2, 4] {
        for place in [Zone::Hand, Zone::Library] {
            let ((mut g, clara), p) = (red_clara(n), n - 1);
            for _ in 0..30 {
                hand(&mut g, p, "Plains");
            }
            // Put there by hand: nobody saw where she went.
            g.command.retain(|&x| x != clara);
            g.objects[clara.0 as usize].zone = place;
            match place {
                Zone::Hand => g.players[p].hand.push(clara),
                _ => g.players[p].library.insert(50, clara),
            }
            let library_place = |h: &Game| h.players[p].library.iter().position(|&x| x == clara);
            let different = |worlds: &[Game]| {
                let places: std::collections::BTreeSet<_> = worlds.iter().filter_map(library_place).collect();
                places.len()
            };
            for viewer in 0..p {
                let worlds = imagined_with_clara(&g, viewer, clara);
                // A bit over a quarter of the hidden cards are in the hand, wherever she really is.
                let k = worlds.iter().filter(|h| h.obj(clara).zone == Zone::Hand).count();
                assert!(
                    (25..=90).contains(&k),
                    "{n} seats, seat {viewer}, really in {place:?}: in hand in {k} of 200"
                );
                assert!(different(&worlds) > 30, "{n} seats, really in {place:?}");
            }
            // Her owner sees their hand, but not their library's order.
            let worlds = imagined_with_clara(&g, p, clara);
            assert!(worlds.iter().all(|h| h.obj(clara).zone == place));
            if place == Zone::Library {
                assert!(different(&worlds) > 30, "{n} seats, her owner");
            }
        }
    }
}

#[test]
fn a_bounced_clara_that_stays_in_hand_is_red_there_in_a_search() {
    // CR 903.9b: her owner leaves her in the hand everyone saw her go to.
    for n in [2, 4] {
        let ((mut g, clara), p) = (red_clara(n), n - 1);
        g.commander_choice = true;
        g.move_card(clara, Zone::Battlefield);
        put(&mut g, 0, "Island");
        g.start_turn(n as u32 + 1, 0);
        advance(&mut g, |g| {
            g.step == Step::Main1 && g.pending == Pending::Priority(0)
        });
        let spell = hand(&mut g, 0, "Unsummon");
        act(&mut g, Action::Cast(spell));
        act(&mut g, Action::Target(obj(clara)));
        let mut guard = 0;
        while !matches!(g.decision, Some(Decision::CommanderToCommandZone { .. })) {
            guard += 1;
            assert!(guard < 10, "stuck at {:?}", g.pending);
            act(&mut g, Action::PassPriority);
        }
        assert_eq!(g.pending, Pending::Decide(p));
        act(&mut g, Action::No);
        assert_eq!((g.obj(clara).zone, g.colors_of(clara)), (Zone::Hand, RED));
        for viewer in 0..n {
            for h in imagined_with_clara(&g, viewer, clara) {
                assert_eq!(h.obj(clara).zone, Zone::Hand, "{n} seats, seat {viewer}");
            }
        }
    }
}

#[test]
fn a_copy_of_clara_has_no_color() {
    let mut g = new_game(&[&[CLARA], &[OTHER]], 0);
    let clara = g.commanders[0].unwrap();
    act(&mut g, Action::Mode(3));
    act(&mut g, Action::Keep);
    act(&mut g, Action::Keep);
    g.move_card(clara, Zone::Battlefield);
    for _ in 0..3 {
        put(&mut g, 0, "Island");
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(0)
    });
    let spell = hand(&mut g, 0, "Cackling Counterpart");
    act(&mut g, Action::Cast(spell));
    act(&mut g, Action::Target(obj(clara)));
    let mut colors = Vec::new();
    let mut guard = 0;
    while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let twins = named(&g, 0, CLARA).into_iter().filter(|&x| x != clara);
        colors.extend(twins.map(|x| g.colors_of(x)));
        let a = first(&g);
        let a = if g.legal_actions().contains(&Action::PassPriority) {
            Action::PassPriority
        } else {
            a
        };
        act(&mut g, a);
    }
    assert!(!colors.is_empty(), "the legend rule asked with both there");
    assert!(colors.iter().all(|&c| c == [false; 5]), "{colors:?}");
}

#[test]
fn clara_makes_your_doctors_triggers_trigger_twice() {
    for n in [2, 4] {
        let (mut g, _) = table(n, &[(0, CLARA)]);
        // Seat 0's Doctor mills three twice; another player's three once (at four seats, seat 2's).
        for (p, milled) in [(0, 6), (n - 1, 3)] {
            for _ in 0..8 {
                g.add_card(p, cid("Plains"), Zone::Library);
            }
            let doctor = hand(&mut g, p, DOCTOR);
            let there = g.players[p].graveyard.len();
            g.move_card(doctor, Zone::Battlefield);
            act(&mut g, Action::PassPriority);
            run(&mut g, first);
            assert_eq!(g.players[p].graveyard.len(), there + milled, "seat {p} of {n}");
        }
        // A creature that isn't a Doctor: once.
        let faeries = hand(&mut g, 0, "Elvish Visionary");
        let had = g.players[0].hand.len();
        g.move_card(faeries, Zone::Battlefield);
        act(&mut g, Action::PassPriority);
        run(&mut g, first);
        assert_eq!(g.players[0].hand.len(), had, "one card for the one put in play");
    }
}

#[test]
fn a_color_chosen_as_a_permanent_enters_is_still_its_own() {
    // The same question asked by another card, with Clara in the game.
    let (mut g, _) = table(2, &[(0, CLARA)]);
    let land = hand(&mut g, 0, "Thriving Isle");
    act(&mut g, Action::PlayLand(land));
    assert_eq!(g.decision, Some(Decision::ChooseColor { card: land }));
    act(&mut g, Action::Mode(0));
    assert_eq!(g.obj(land).chosen_color, Some(0));
    assert_eq!(g.pending, Pending::Priority(0));
}

// ---- Space Beleren ----

const BELEREN: &str = "Space Beleren";
const ALPHA: u8 = 0;
const BETA: u8 = 1;
const GAMMA: u8 = 2;

/// `n` seats with Space Beleren for seat 0, and seat 0 having just activated his ability number `k`.
/// Answers the sectors with `sector`; what else is asked is left. Returns the order they were asked.
fn beleren(
    n: usize,
    board: &[(usize, &str)],
    k: usize,
    sector: impl Fn(&[ObjId], ObjId) -> u8,
) -> (Game, ObjId, Vec<ObjId>, Vec<(usize, ObjId)>) {
    let (mut g, v) = table(n, board);
    let jace = put(&mut g, 0, BELEREN);
    g.objects[jace.0 as usize].loyalty = 7;
    act(&mut g, Action::Loyalty(jace, k));
    let mut order = Vec::new();
    while let Some((p, c, W4cFill4Ask::SectorOf)) = asked(&g) {
        assert_eq!(
            g.legal_actions(),
            [Action::Mode(0), Action::Mode(1), Action::Mode(2)]
        );
        order.push((p, c));
        act(&mut g, Action::Mode(sector(&v, c)));
    }
    (g, jace, v, order)
}

#[test]
fn space_sculptor_has_opponents_assign_first() {
    // CR 702.158c, 704.5u: players who control no permanent with space sculptor choose first.
    for n in [2, 4] {
        let last = n - 1;
        let board = [(0, BEAR), (last, BEAR), (0, LIONS), (1, TURTLE)];
        let (g, _, v, order) = beleren(n, &board, 0, |v, c| if c == v[0] { ALPHA } else { GAMMA });
        assert_eq!(order.len(), 4, "each once");
        let players: Vec<usize> = order.iter().map(|o| o.0).collect();
        assert_eq!(players, [1, last, 0, 0]);
        assert_eq!(g.w4c_fill4_sector(v[0]), Some(ALPHA));
        assert!(v[1..].iter().all(|&c| g.w4c_fill4_sector(c) == Some(GAMMA)));
    }
}

#[test]
fn a_new_creature_is_assigned_and_designations_end_with_beleren() {
    for n in [2, 4] {
        let (mut g, jace, v, _) = beleren(n, &[(0, BEAR)], 0, |_, _| BETA);
        run(&mut g, first);
        let new = g.add_card(n - 1, cid(BEAR), Zone::Hand);
        g.move_card(new, Zone::Battlefield);
        act(&mut g, Action::PassPriority);
        assert_eq!(
            asked(&g),
            Some((n - 1, new, W4cFill4Ask::SectorOf)),
            "only the new one"
        );
        act(&mut g, Action::Mode(GAMMA));
        assert_eq!(asked(&g), None);
        // CR 702.158b: "... until no player controls a permanent with space sculptor or an ability
        // whose source has space sculptor."
        g.move_card(jace, Zone::Graveyard);
        act(&mut g, Action::PassPriority);
        assert_eq!((g.w4c_fill4_sector(v[0]), g.w4c_fill4_sector(new)), (None, None));
        assert_eq!(asked(&g), None);
    }
}

#[test]
fn beleren_plus_one_keeps_blocks_within_a_sector() {
    for n in [2, 4] {
        let q = n / 2; // seat 1, or seat 2
        let board = [(0, BEAR), (0, BEAR), (q, BEAR), (q, BEAR)];
        let sector = |v: &[ObjId], c| if c == v[0] || c == v[2] { ALPHA } else { BETA };
        let (mut g, _, v, _) = beleren(n, &board, 0, sector);
        run(&mut g, first);
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
        for c in [v[0], v[1]] {
            act(
                &mut g,
                if n == 2 {
                    Action::Attack(c)
                } else {
                    Action::AttackPlayer(c, q)
                },
            );
        }
        act(&mut g, Action::FinishAttacks);
        while g.pending != Pending::DeclareBlockers(q) {
            let a = if matches!(g.pending, Pending::DeclareBlockers(_)) {
                Action::FinishBlocks
            } else {
                Action::PassPriority
            };
            act(&mut g, a);
        }
        let l = g.legal_actions();
        let blocks: Vec<(ObjId, ObjId)> = [v[2], v[3]]
            .into_iter()
            .flat_map(|b| [v[0], v[1]].map(|a| (b, a)))
            .filter(|&(blocker, attacker)| l.contains(&Action::Block { blocker, attacker }))
            .collect();
        assert_eq!(blocks, [(v[2], v[0]), (v[3], v[1])]);
    }
}

#[test]
fn without_the_plus_one_sectors_dont_matter_to_blocks() {
    // Also the hook's unchanged case: "this turn" only.
    let sector = |v: &[ObjId], c| if c == v[0] { ALPHA } else { BETA };
    let (mut g, _, v, _) = beleren(2, &[(0, BEAR), (1, BEAR)], 0, sector);
    run(&mut g, first);
    turn_of(&mut g, 5, 0);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(v[0]));
    act(&mut g, Action::FinishAttacks);
    while g.pending != Pending::DeclareBlockers(1) {
        act(&mut g, Action::PassPriority);
    }
    let (blocker, attacker) = (v[1], v[0]);
    assert!(g.legal_actions().contains(&Action::Block { blocker, attacker }));
}

#[test]
fn beleren_minus_one_and_minus_five_act_on_one_sector() {
    for n in [2, 4] {
        for (k, ask) in [(1, W4cFill4Ask::CounterSector), (2, W4cFill4Ask::DestroySector)] {
            let board = [(0, BEAR), (0, BEAR), (n - 1, BEAR), (n - 1, BEAR)];
            let sector = |v: &[ObjId], c| if c == v[0] || c == v[2] { ALPHA } else { BETA };
            let (mut g, jace, v, _) = beleren(n, &board, k, sector);
            let mut seen = Vec::new();
            run(&mut g, |g| {
                seen.push(asked(g));
                Action::Mode(ALPHA)
            });
            assert_eq!(seen, [Some((0, jace, ask))]);
            for (i, &c) in v.iter().enumerate() {
                let hit = i % 2 == 0;
                if k == 1 {
                    assert_eq!(g.obj(c).counters, hit as i32, "{i}");
                } else {
                    assert_eq!(g.obj(c).zone == Zone::Graveyard, hit, "{i}");
                }
            }
        }
    }
}
