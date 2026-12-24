//! Push 4 core, lane bugs36: rules about "creature spells", "noncreature spells with mana value 4 or
//! greater", "red spells" look at the half or face being cast, not at the card's front.
//! Engine in bolt-core/src/game/w4c_bugs36.rs. Helpers copied from w4_c_freecast.rs.
//!
//! The rules (Comprehensive Rules effective November 6, 2026):
//!
//! - 709.3a "Only the chosen half is evaluated to see if it can be cast." (a split card)
//! - 712.8c "Only the face that will be face up on the stack is evaluated to determine if it can be cast."
//! - 716.3a "When casting an adventurer card as an Adventure, only the alternative characteristics are
//!   evaluated to see if it can be cast." (721.3a says the same of an Omen.)
//! - 702.102b: a fused split spell has both halves' characteristics.
//! - 202.3e: on the stack, {X} is the number chosen for it.
//! - 708.4: a card cast face down is a 2/2 creature spell with no mana cost.
//! - 101.2: "can't" wins.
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
    Action, CommanderOptions, Decision, Game, Keywords, LpPbWhy, ObjId, Pending, Step, Target, Zone,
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
    // No opening hands or draw: each test deals its own.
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

// Fronts, then what differs from them.
const KNIGHT: &str = "Foulmire Knight // Profane Insight"; // creature {B}; instant {2}{B}
const BEANSTALK: &str = "Beanstalk Giant // Fertile Footsteps"; // creature {6}{G}; sorcery {2}{G}
const REALM: &str = "Realm-Cloaked Giant // Cast Off"; // creature {5}{W}{W}; sorcery {3}{W}{W}
const MANUAL: &str = "Monster Manual // Zoological Study"; // artifact {3}{G}; sorcery {2}{G}
const ARKENSTONE: &str = "The Arkenstone // Seek the Heart"; // artifact {5}; sorcery {2}{W}
const REGENT: &str = "Scavenger Regent"; // creature {3}{B}; an Omen, sorcery {X}{B}{B}
const TWINMAW: &str = "Twinmaw Stormbrood"; // creature {5}{W}; an Omen, sorcery {1}{R}
const BOOM: &str = "Boom // Bust"; // {1}{R}; {5}{R}
const FIRE: &str = "Fire // Ice"; // {1}{R}; {1}{U}
const WEAR: &str = "Wear // Tear"; // {1}{R}; {W}; fuse
const ARCADE: &str = "Secret Arcade // Dusty Parlor"; // Rooms: {4}{W}; {2}{W}
const EGON: &str = "Egon, God of Death // Throne of Death"; // creature {2}{B}; artifact {B}
const BIRGI: &str = "Birgi, God of Storytelling // Harnfel, Horn of Bounty"; // creature {2}{R}; artifact {4}{R}
const TERGRID: &str = "Tergrid, God of Fright // Tergrid's Lantern"; // creature {3}{B}{B}; artifact {3}{B}
const ARCHAIC: &str = "Wandering Archaic // Explore the Vastlands"; // creature {5}; sorcery {3}
const STUDIOUS: &str = "Studious First-Year // Rampant Growth"; // creature {G}; prepares sorcery {1}{G}

#[test]
fn the_cards_here_are_supported() {
    for name in [
        KNIGHT, BEANSTALK, REALM, MANUAL, ARKENSTONE, REGENT, TWINMAW, BOOM, FIRE, WEAR, ARCADE, EGON, BIRGI,
        TERGRID, ARCHAIC, STUDIOUS,
    ] {
        supported(name);
    }
}

/// A way to cast a card.
#[derive(Clone, Copy, Debug)]
enum Way {
    Front,
    Half,
    Back,
    Fused,
    /// Face down, or as a prototype.
    Alternative,
}
use Way::*;

fn by(c: ObjId, way: Way) -> Action {
    match way {
        Front => Action::Cast(c),
        Half => Action::CastOmen(c),
        Back => Action::CastModal(c, 1),
        Fused => Action::CastKicked(c),
        Alternative => Action::CastAlternative(c),
    }
}

/// The seat that brings the rule: the opponent at two seats, seat 2 at four.
fn foe(n: usize) -> usize {
    n / 2
}

/// Each card in seat 0's hand can be cast each way until `lock` happens; then only those marked `true`.
fn judge(g: &Game, lock: impl Fn(&mut Game), cases: &[(&str, Way, bool)]) {
    for &(name, way, allowed) in cases {
        let mut g = g.clone();
        let n = g.n_players();
        let c = hand(&mut g, 0, name);
        assert!(can(&g, by(c, way)), "{n} seats, {name} {way:?}: before");
        lock(&mut g);
        assert_eq!(g.pending, Pending::Priority(0));
        assert_eq!(can(&g, by(c, way)), allowed, "{n} seats, {name} {way:?}");
    }
}

#[test]
fn gaddock_teeg_looks_at_the_half_or_face_being_cast() {
    for n in [2, 4] {
        judge(
            &multi(n),
            |g| {
                put(g, foe(n), "Gaddock Teeg");
            },
            &[
                (REALM, Front, true),
                (REALM, Half, false),
                (BEANSTALK, Half, true),
                (BIRGI, Front, true),
                (BIRGI, Back, false),
                (EGON, Back, true),
                (REGENT, Front, true),
                (REGENT, Half, false), // {X}
                (BOOM, Front, true),   // 2, though the card is 8 (CR 709.3b)
                (BOOM, Half, false),
                (ARCADE, Front, false),
                (ARCADE, Half, true),
            ],
        );
    }
}

#[test]
fn void_winnower_looks_at_the_half_or_face_being_cast() {
    for n in [2, 4] {
        judge(
            &multi(n),
            |g| {
                put(g, foe(n), "Void Winnower");
            },
            &[
                (EGON, Front, true),
                (EGON, Back, true),
                (TERGRID, Front, true),
                (TERGRID, Back, false),
                (MANUAL, Front, false),
                (MANUAL, Half, true),
                (KNIGHT, Half, true),
                (ARCADE, Front, true), // 5, though the card is 8
                (ARCADE, Half, true),
                (BOOM, Front, false),
                (BOOM, Half, false),
            ],
        );
        // Its controller is free to cast.
        let mut g = multi(n);
        put(&mut g, 0, "Void Winnower");
        let c = hand(&mut g, 0, TERGRID);
        assert!(can(&g, Action::CastModal(c, 1)), "{n} seats");
    }
}

/// CR 202.3e: an X spell's mana value counts the X chosen for it, on a half too.
#[test]
fn void_winnower_and_sanctum_prelate_count_x() {
    let amounts = |g: &Game| -> Vec<u8> { (0..=4).filter(|&x| can(g, Action::Amount(x))).collect() };
    for n in [2, 4] {
        let mut g = multi(n);
        let front = hand(&mut g, 0, "Exsanguinate"); // {X}{B}{B}
        let regent = hand(&mut g, 0, REGENT); // Exude Toxin, {X}{B}{B}
        let mut free = g.clone();
        act(&mut free, Action::CastOmen(regent));
        assert_eq!(amounts(&free), [0, 1, 2, 3, 4], "{n} seats");

        let mut winnower = g.clone();
        put(&mut winnower, foe(n), "Void Winnower");
        assert!(can(&winnower, Action::CastX(front, 1)) && can(&winnower, Action::CastX(front, 3)));
        assert!(!can(&winnower, Action::CastX(front, 2)), "{n} seats: 4 is even");
        act(&mut winnower, Action::CastOmen(regent));
        assert_eq!(amounts(&winnower), [1, 3], "{n} seats");

        let prelate = put(&mut g, foe(n), "Sanctum Prelate");
        g.objects[prelate.0 as usize].chosen_number = Some(4);
        assert!(can(&g, Action::Cast(regent)), "{n} seats: a creature spell");
        assert!(can(&g, Action::CastX(front, 1)) && !can(&g, Action::CastX(front, 2)));
        act(&mut g, Action::CastOmen(regent));
        assert_eq!(amounts(&g), [0, 1, 3, 4], "{n} seats");
        act(&mut g, Action::Amount(3));
        assert_eq!(g.items.len(), 1, "{n} seats: it's cast");
    }
}

#[test]
fn sanctum_prelate_looks_at_the_half_or_face_being_cast() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, foe(n), "Sol Ring"); // for Wear
        put(&mut g, foe(n), "Virtue of Loyalty // Ardenvale Fealty"); // for Tear
        #[allow(clippy::type_complexity)]
        let numbers: [(u8, &[(&str, Way, bool)]); 5] = [
            (
                1,
                &[(KNIGHT, Front, true), (EGON, Back, false), (WEAR, Half, false)],
            ),
            (
                2,
                &[
                    (WEAR, Front, false),
                    (WEAR, Half, true),
                    (WEAR, Fused, true), // 3 (CR 702.102b)
                    (BOOM, Front, false),
                    (BOOM, Half, true),
                    (FIRE, Front, false),
                    (FIRE, Half, false),
                ],
            ),
            (
                3,
                &[
                    (WEAR, Front, true),
                    (WEAR, Half, true),
                    (WEAR, Fused, false),
                    (KNIGHT, Half, false),
                    (EGON, Front, true), // a creature spell
                    (ARCHAIC, Back, false),
                    (ARCADE, Front, true),
                    (ARCADE, Half, false),
                ],
            ),
            (
                5,
                &[(REALM, Half, false), (BIRGI, Back, false), (ARCHAIC, Front, true)],
            ),
            (
                8,
                &[(BOOM, Front, true), (BOOM, Half, true), (ARCADE, Front, true)],
            ),
        ];
        for (number, cases) in numbers {
            judge(
                &g,
                |g| {
                    let prelate = put(g, foe(n), "Sanctum Prelate");
                    g.objects[prelate.0 as usize].chosen_number = Some(number);
                },
                cases,
            );
        }
    }
}

/// "More than one noncreature spell each turn": the second one's half or face.
#[test]
fn deafening_silence_looks_at_the_half_or_face_being_cast() {
    for n in [2, 4] {
        judge(
            &multi(n),
            |g| {
                put(g, foe(n), "Deafening Silence");
                let ring = hand(g, 0, "Sol Ring");
                cast_with(g, ring, first);
            },
            &[
                (KNIGHT, Front, true),
                (KNIGHT, Half, false),
                (REGENT, Half, false),
                (EGON, Front, true),
                (EGON, Back, false),
                (BOOM, Half, false),
            ],
        );
    }
}

#[test]
fn ethersworn_canonist_looks_at_the_half_or_face_being_cast() {
    for n in [2, 4] {
        judge(
            &multi(n),
            |g| {
                put(g, foe(n), "Ethersworn Canonist");
                let elves = hand(g, 0, "Llanowar Elves");
                cast_with(g, elves, first);
            },
            &[
                (EGON, Front, false),
                (EGON, Back, true),
                (MANUAL, Front, true),
                (MANUAL, Half, false),
                (KNIGHT, Front, false),
                (KNIGHT, Half, false),
            ],
        );
    }
}

#[test]
fn nikya_and_grid_monitor_look_at_the_half_or_face_being_cast() {
    for n in [2, 4] {
        judge(
            &multi(n),
            |g| {
                put(g, 0, "Nikya of the Old Ways");
            },
            &[
                (KNIGHT, Front, true),
                (KNIGHT, Half, false),
                (EGON, Front, true),
                (EGON, Back, false),
                (BOOM, Front, false),
                (BOOM, Half, false),
            ],
        );
        judge(
            &multi(n),
            |g| {
                put(g, 0, "Grid Monitor");
            },
            &[
                (KNIGHT, Front, false),
                (KNIGHT, Half, true),
                (EGON, Front, false),
                (EGON, Back, true),
                (ARCHAIC, Front, false),
                (ARCHAIC, Back, true),
                (BOOM, Half, true),
            ],
        );
    }
}

#[test]
fn codie_looks_at_the_half_or_face_being_cast() {
    for n in [2, 4] {
        judge(
            &multi(n),
            |g| {
                put(g, 0, "Codie, Vociferous Codex");
            },
            &[
                (KNIGHT, Front, false),
                (KNIGHT, Half, true),
                (MANUAL, Half, true),
                (EGON, Back, false),
                (ARCHAIC, Front, false),
                (ARCHAIC, Back, true), // a sorcery
                (ARCADE, Front, false),
                (ARCADE, Half, false), // the right door is an enchantment spell
                (BOOM, Front, true),
            ],
        );
    }
}

#[test]
fn ranger_captain_looks_at_the_half_or_face_being_cast() {
    for n in [2, 4] {
        judge(
            &multi(n),
            |g| {
                let captain = put(g, foe(n), "Ranger-Captain of Eos");
                while g.pending != Pending::Priority(foe(n)) {
                    act(g, Action::PassPriority);
                }
                act(g, Action::Activate(captain, 0));
                run(g, first);
            },
            &[
                (KNIGHT, Front, true),
                (KNIGHT, Half, false),
                (EGON, Front, true),
                (EGON, Back, false),
            ],
        );
    }
}

#[test]
fn lavinia_looks_at_the_half_or_face_being_cast() {
    for n in [2, 4] {
        let mut g = game_with(n, 1); // five lands
        put(&mut g, 0, "Sol Ring");
        judge(
            &g,
            |g| {
                put(g, foe(n), "Lavinia, Azorius Renegade");
            },
            &[
                (BOOM, Front, true), // 2, though the card is 8
                (BOOM, Half, false), // 6
                (BIRGI, Back, true), // 5
                (BEANSTALK, Front, true),
            ],
        );
        // With four lands Harnfel is one too many; Birgi is a creature spell.
        let mut g = game_with(n, 0);
        for _ in 0..4 {
            put(&mut g, 0, "Mountain");
        }
        put(&mut g, 0, "Sol Ring");
        judge(
            &g,
            |g| {
                put(g, foe(n), "Lavinia, Azorius Renegade");
            },
            &[(BIRGI, Front, true), (BIRGI, Back, false)],
        );
    }
}

#[test]
fn single_combat_looks_at_the_half_or_face_being_cast() {
    for n in [2, 4] {
        judge(
            &multi(n),
            |g| {
                let combat = hand(g, 0, "Single Combat");
                cast_with(g, combat, first);
            },
            &[
                (KNIGHT, Front, false),
                (KNIGHT, Half, true),
                (EGON, Front, false),
                (EGON, Back, true),
            ],
        );
    }
}

/// CR 723.3c: a prepared creature's spell is a copy cast from exile.
#[test]
fn soulless_jailer_stops_a_prepared_creatures_spell() {
    for n in [2, 4] {
        let mut g = multi(n);
        let studious = hand(&mut g, 0, STUDIOUS);
        cast_with(&mut g, studious, first);
        assert!(can(&g, Action::CastOmen(studious)), "{n} seats");
        put(&mut g, foe(n), "Soulless Jailer");
        assert!(!can(&g, Action::CastOmen(studious)), "{n} seats");
        // From hand is fine.
        let knight = hand(&mut g, 0, KNIGHT);
        assert!(can(&g, Action::CastOmen(knight)), "{n} seats");
    }
}

/// Seat 0 melds Brisela at the end of turn 3; the next turn of `foe` is locked.
#[test]
fn brisela_looks_at_the_half_or_face_being_cast() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Gisela, the Broken Blade");
        put(&mut g, 0, "Bruna, the Fading Light");
        advance(&mut g, |g| {
            !named(g, 0, "Brisela, Voice of Nightmares").is_empty()
        });
        let (q, turn) = (foe(n), 3 + foe(n) as u32);
        turn_of(&mut g, turn, q);
        for (name, way, allowed) in [
            (TERGRID, Front, true),
            (TERGRID, Back, true), // 4
            (BIRGI, Front, false),
            (BIRGI, Back, true), // 5
            (EGON, Back, false),
            (BEANSTALK, Front, true),
            (BEANSTALK, Half, false), // 3
            (BOOM, Front, false),     // 2, though the card is 8
            (BOOM, Half, true),
            (ARCADE, Front, true),
            (ARCADE, Half, false),
        ] {
            let mut g = g.clone();
            let c = hand(&mut g, q, name);
            assert_eq!(can(&g, by(c, way)), allowed, "{n} seats, {name} {way:?}");
        }
    }
}

/// CR 708.4: a face-down spell has no mana cost, so its mana value is 0. CR 719.3a: a prototyped spell
/// has its prototype's mana cost.
#[test]
fn void_winnower_looks_at_a_face_down_or_prototyped_spell() {
    for n in [2, 4] {
        judge(
            &multi(n),
            |g| {
                put(g, foe(n), "Void Winnower");
            },
            &[
                ("Grim Haruspex", Front, true), // {2}{B}
                ("Grim Haruspex", Alternative, false),
                ("Cradle Clearcutter", Front, false),      // {6}
                ("Cradle Clearcutter", Alternative, true), // {2}{G}
            ],
        );
    }
}

/// A window that lets a card be cast for free asks the same (CR 101.2).
#[test]
fn a_free_cast_is_judged_by_its_half_or_face_too() {
    for n in [2, 4] {
        for (lock, front, half) in [
            (None, true, true),
            (Some("Void Winnower"), true, true), // 1 and 3
            (Some("Nikya of the Old Ways"), true, false),
            (Some("Grid Monitor"), false, true),
        ] {
            let mut g = multi(n);
            let knight = hand(&mut g, 0, KNIGHT);
            let sram = hand(&mut g, 0, "Sram's Expertise");
            act(&mut g, Action::Cast(sram));
            if let Some(lock) = lock {
                put(&mut g, if lock == "Void Winnower" { foe(n) } else { 0 }, lock);
            }
            advance(&mut g, |g| g.pending == Pending::FreeCast(0));
            assert_eq!(can(&g, Action::Cast(knight)), front, "{n} seats, {lock:?}");
            assert_eq!(can(&g, Action::CastOmen(knight)), half, "{n} seats, {lock:?}");
        }
    }
}

/// Cards of one part are judged as before.
#[test]
fn a_card_of_one_part_is_judged_as_before() {
    for n in [2, 4] {
        for (lock, bears, wrath) in [
            ("Gaddock Teeg", true, false),
            ("Void Winnower", false, false),
            ("Grizzly Bears", true, true),
        ] {
            judge(
                &multi(n),
                |g| {
                    put(g, foe(n), lock);
                },
                &[
                    ("Grizzly Bears", Front, bears),
                    ("Wrath of God", Front, wrath),
                    ("Sol Ring", Front, true),
                    ("Divination", Front, true),
                    ("Serra Angel", Front, true),
                ],
            );
        }
    }
}

/// What was cast counts as the half it was cast as: Profane Insight is the turn's noncreature spell.
#[test]
fn deafening_silence_counts_the_half_that_was_cast() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, foe(n), "Deafening Silence");
        let ring = hand(&mut g, 0, "Sol Ring");
        let knights = [hand(&mut g, 0, KNIGHT), hand(&mut g, 0, KNIGHT)];
        let mut front = g.clone();
        act(&mut g, Action::CastOmen(knights[0]));
        run(&mut g, first);
        assert!(!can(&g, Action::Cast(ring)), "{n} seats");
        assert!(can(&g, Action::Cast(knights[1])) && !can(&g, Action::CastOmen(knights[1])));
        // Cast as the creature it doesn't count.
        cast_with(&mut front, knights[0], first);
        assert!(can(&front, Action::Cast(ring)) && can(&front, Action::CastOmen(knights[1])));
        cast_with(&mut front, ring, first);
        assert!(!can(&front, Action::CastOmen(knights[1])), "{n} seats");
    }
}

#[test]
fn ethersworn_canonist_counts_the_half_that_was_cast() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, foe(n), "Ethersworn Canonist");
        let elves = hand(&mut g, 0, "Llanowar Elves");
        let ring = hand(&mut g, 0, "Sol Ring");
        let manual = hand(&mut g, 0, MANUAL);
        let mut front = g.clone();
        act(&mut g, Action::CastOmen(manual)); // a sorcery
        run(&mut g, first);
        assert!(!can(&g, Action::Cast(elves)), "{n} seats");
        assert!(can(&g, Action::Cast(ring)), "{n} seats");
        cast_with(&mut front, manual, first); // an artifact
        assert!(can(&front, Action::Cast(elves)), "{n} seats");
    }
}

/// How many of seat 0's lands are tapped to cast `c` (the first answer to anything asked on the way).
fn lands_to_cast(g: &Game, c: ObjId, way: Way) -> usize {
    let mut g = g.clone();
    act(&mut g, by(c, way));
    while matches!(
        g.pending,
        Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
    ) {
        let a = first(&g);
        act(&mut g, a);
    }
    assert!(g.items.iter().any(|i| i.source == c), "{:?}", g.pending);
    g.permanents(0)
        .filter(|&x| g.obj(x).tapped && g.def_of(x).types.land)
        .count()
}

/// With `permanents` on seat 0's side, each card costs so much, and without them so much.
fn price(n: usize, permanents: &[&str], cases: &[(&str, Way, usize, usize)]) {
    let mut g = multi(n);
    put(&mut g, foe(n), "Grizzly Bears"); // a target
    for &(name, way, without, with) in cases {
        let mut g = g.clone();
        let c = hand(&mut g, 0, name);
        assert_eq!(
            lands_to_cast(&g, c, way),
            without,
            "{n} seats, {name} {way:?}: before"
        );
        for x in permanents {
            put(&mut g, 0, x);
        }
        assert_eq!(
            lands_to_cast(&g, c, way),
            with,
            "{n} seats, {name} {way:?}: {permanents:?}"
        );
    }
}

/// "Red spells", "green spells": a half has the colors of its own mana cost.
#[test]
fn a_half_is_priced_by_its_own_colors() {
    for n in [2, 4] {
        price(
            n,
            &["Ruby Medallion"],
            &[
                (TWINMAW, Front, 6, 6), // white
                (TWINMAW, Half, 2, 1),  // red
                (FIRE, Front, 2, 1),
                (FIRE, Half, 2, 2),            // Ice is blue only
                ("Wrath of God", Front, 4, 4), // unchanged
                ("Goblin Warchief", Front, 3, 2),
            ],
        );
        price(
            n,
            &["Sapphire Medallion"],
            &[(FIRE, Front, 2, 2), (FIRE, Half, 2, 1), (TWINMAW, Half, 2, 2)],
        );
        price(
            n,
            &["Pearl Medallion"],
            &[(TWINMAW, Front, 6, 5), (TWINMAW, Half, 2, 2)],
        );
        price(
            n,
            &["Goblin Anarchomancer"],
            &[(TWINMAW, Front, 6, 6), (TWINMAW, Half, 2, 1)],
        );
        price(
            n,
            &["Nightscape Familiar"],
            &[(TWINMAW, Front, 6, 6), (TWINMAW, Half, 2, 1)],
        );
        price(
            n,
            &["Grand Arbiter Augustin IV"],
            &[
                (TWINMAW, Front, 6, 5),
                (TWINMAW, Half, 2, 2),
                (FIRE, Front, 2, 2),
                (FIRE, Half, 2, 1),
            ],
        );
        // Colorless spells: The Arkenstone is one, Seek the Heart is white.
        price(
            n,
            &["Ugin, the Ineffable"],
            &[(ARKENSTONE, Front, 5, 3), (ARKENSTONE, Half, 3, 3)],
        );
    }
}

/// "Artifact spells", "instant and sorcery spells", "enchantment spells".
#[test]
fn a_half_is_priced_by_its_own_types() {
    for n in [2, 4] {
        price(
            n,
            &["Etherium Sculptor"],
            &[
                (ARKENSTONE, Front, 5, 4),
                (ARKENSTONE, Half, 3, 3),
                (MANUAL, Front, 4, 3),
                (MANUAL, Half, 3, 3),
                ("Mind Stone", Front, 2, 1), // unchanged
            ],
        );
        price(
            n,
            &["Archmage of Runes"],
            &[
                (KNIGHT, Half, 3, 2),
                (BEANSTALK, Half, 3, 2),
                (BEANSTALK, Front, 7, 7),
                (FIRE, Front, 2, 1),
                (FIRE, Half, 2, 1),
            ],
        );
        price(
            n,
            &["Herald of the Pantheon"],
            &[(ARCADE, Front, 5, 4), (ARCADE, Half, 3, 2), (MANUAL, Half, 3, 3)],
        );
    }
}

/// "Spells you cast of the chosen type": an Adventure isn't a Giant.
#[test]
fn a_half_has_no_creature_type_for_gathering_stone() {
    for n in [2, 4] {
        let mut g = multi(n);
        let stone = put(&mut g, 0, "Gathering Stone");
        g.objects[stone.0 as usize].chosen_type = Some("Giant".into());
        let giant = hand(&mut g, 0, BEANSTALK);
        assert_eq!(lands_to_cast(&g, giant, Front), 6, "{n} seats");
        assert_eq!(lands_to_cast(&g, giant, Half), 3, "{n} seats");
    }
}

/// "Spells you cast that share a card type with the exiled card."
#[test]
fn semblance_anvil_compares_the_types_of_the_half() {
    for n in [2, 4] {
        for (imprinted, front, half) in [("Grizzly Bears", 5, 3), ("Divination", 7, 1)] {
            let mut g = multi(n);
            let anvil = put(&mut g, 0, "Semblance Anvil");
            let exiled = g.add_card(0, cid(imprinted), Zone::Exile);
            g.objects[anvil.0 as usize].hideaway = Some(exiled);
            let giant = hand(&mut g, 0, BEANSTALK);
            assert_eq!(lands_to_cast(&g, giant, Front), front, "{n} seats, {imprinted}");
            assert_eq!(lands_to_cast(&g, giant, Half), half, "{n} seats, {imprinted}");
        }
    }
}

/// Vizier of the Menagerie: "mana of any type to cast creature spells", so not for the Adventure.
#[test]
fn vizier_of_the_menagerie_doesnt_help_an_adventure() {
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        for _ in 0..7 {
            put(&mut g, 0, "Plains");
        }
        let giant = hand(&mut g, 0, BEANSTALK);
        assert!(!can(&g, Action::Cast(giant)) && !can(&g, Action::CastOmen(giant)));
        put(&mut g, 0, "Vizier of the Menagerie");
        assert!(can(&g, Action::Cast(giant)), "{n} seats");
        assert!(!can(&g, Action::CastOmen(giant)), "{n} seats");
    }
}

/// CR 719.3a, 719.3b: prototyped, Cradle Clearcutter is a green spell; else it's colorless.
#[test]
fn a_prototyped_spell_is_priced_by_its_own_colors() {
    for n in [2, 4] {
        price(
            n,
            &["Emerald Medallion"],
            &[
                ("Cradle Clearcutter", Front, 6, 6),
                ("Cradle Clearcutter", Alternative, 3, 2),
            ],
        );
        price(
            n,
            &["Ugin, the Ineffable"],
            &[
                ("Cradle Clearcutter", Front, 6, 4),
                ("Cradle Clearcutter", Alternative, 3, 3),
            ],
        );
    }
}

/// A seat 0 with only `k` Mountains and `permanents`.
fn mountains(n: usize, k: usize, permanents: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for _ in 0..k {
        put(&mut g, 0, "Mountain");
    }
    for x in permanents {
        put(&mut g, 0, x);
    }
    g
}

/// CR 601.2f: Harnfel, {4}{R}, costs {5}{R} with Thalia (a noncreature spell), {3}{R} with Etherium
/// Sculptor (an artifact spell); it's offered exactly when that can be paid.
#[test]
fn a_back_face_is_offered_for_what_it_costs() {
    for n in [2, 4] {
        let boards: [(&[&str], usize); 5] = [
            (&[], 5),
            (&["Thalia, Guardian of Thraben"], 6),
            (&["Etherium Sculptor"], 4),
            (&["Ruby Medallion", "Etherium Sculptor"], 3),
            (&["Goblin Electromancer"], 5), // not an instant or sorcery spell
        ];
        for (permanents, cost) in boards {
            let mut few = mountains(n, cost - 1, permanents);
            let birgi = hand(&mut few, 0, BIRGI);
            assert!(
                !can(&few, Action::CastModal(birgi, 1)),
                "{n} seats, {permanents:?}"
            );
            let mut g = mountains(n, cost, permanents);
            let birgi = hand(&mut g, 0, BIRGI);
            assert!(can(&g, Action::CastModal(birgi, 1)), "{n} seats, {permanents:?}");
            assert_eq!(lands_to_cast(&g, birgi, Back), cost, "{n} seats, {permanents:?}");
            act(&mut g, Action::CastModal(birgi, 1));
            run(&mut g, first);
            assert_eq!(zone(&g, birgi), Zone::Battlefield, "{n} seats, {permanents:?}");
            assert_eq!(g.def_of(birgi).name, "Harnfel, Horn of Bounty");
        }
    }
}

/// A permission to cast from the graveyard asks which half or face (game/w4c_bugs45.rs): only the ones
/// that can be cast, and a card none of which can isn't offered.
#[test]
fn void_winnower_looks_at_the_half_or_face_cast_from_a_graveyard() {
    use bolt_core::game::YAWGMOTH_CAST;
    for n in [2, 4] {
        let mut g = multi(n);
        let will = hand(&mut g, 0, "Yawgmoth's Will");
        cast_with(&mut g, will, first);
        for l in g.permanents(0).collect::<Vec<_>>() {
            g.objects[l.0 as usize].tapped = false;
        }
        put(&mut g, foe(n), "Void Winnower");
        for (name, front, other, front_ok, other_ok) in [
            (KNIGHT, Front, Half, true, true),    // 1; 3
            (MANUAL, Front, Half, false, true),   // 4; 3
            (TERGRID, Front, Back, true, false),  // 5; 4
            (TWINMAW, Front, Half, false, false), // 6; 2
        ] {
            let mut g = g.clone();
            let c = graveyard(&mut g, 0, name);
            let a = Action::CastFromGraveyardAs(c, YAWGMOTH_CAST);
            assert_eq!(can(&g, a), front_ok || other_ok, "{n} seats, {name}");
            if !front_ok && !other_ok {
                continue;
            }
            act(&mut g, a);
            if other_ok {
                assert_eq!(g.pending, Pending::FreeCast(0), "{n} seats, {name}");
                assert_eq!(can(&g, by(c, front)), front_ok, "{n} seats, {name}");
                assert!(can(&g, by(c, other)), "{n} seats, {name}");
            } else {
                assert_eq!(zone(&g, c), Zone::Stack, "{n} seats, {name}: nothing to choose");
                assert!(g.types_of(c).creature, "{n} seats, {name}");
            }
        }
    }
}
