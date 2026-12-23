//! Push 4 core, lane bugs45: a card's other half (Adventure, Omen, split, Room) and its modal back face, cast
//! from the command zone and with permissions for a graveyard. Engine in bolt-core/src/game/w4c_bugs45.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{KARADOR_CAST, KESS_CAST, MAX_SEATS, PARAGON_CAST, YAWGMOTH_CAST};
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, LpPbWhy, ObjId, Pending, Step, Target, Zone,
};
use common::{act, obj, resolve_all};

/// A card and the action that casts its other half or face.
type Way = (&'static str, fn(ObjId) -> Action);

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

/// `game_with` with `leader` as the commander of players 0 and 2.
fn game_led_by(n: usize, k: usize, leader: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = [leader, "Ms. Bumbleflower"];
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

/// Whether any action now casts or plays `c`.
fn castable(g: &Game, c: ObjId) -> bool {
    g.legal_actions().iter().any(|a| {
        matches!(*a,
            Action::Cast(x)
            | Action::PlayLand(x)
            | Action::CastKicked(x)
            | Action::CastX(x, _)
            | Action::CastAlternative(x)
            | Action::CastFlashback(x)
            | Action::CastFromGraveyard(x)
            | Action::CastFromGraveyardAs(x, _)
            | Action::CastWith(x, _)
            | Action::CastModal(x, _) if x == c)
    })
}

/// The first of lane E's ways to cast `c` offered now.
fn way(g: &Game, c: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
}

fn use_way(g: &mut Game, c: ObjId) {
    let a = way(g, c).unwrap_or_else(|| panic!("no way to cast {c:?}: {:?}", g.legal_actions()));
    act(g, a);
}

/// `c` attacks seat `q` alone.
fn attack(g: &mut Game, c: ObjId, q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::PassPriority);
    }
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| match *a {
            Action::Attack(x) => x == c,
            Action::AttackPlayer(x, r) => x == c && r == q,
            _ => false,
        })
        .unwrap_or_else(|| panic!("{:?}", g.legal_actions()));
    act(g, a);
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
}

/// Passes to a cast window, answering any target asked for on the way with `want`.
fn to_window(g: &mut Game, want: Vec<Target>) {
    let mut f = pick(want);
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 100, "no window: {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            f(g)
        };
        act(g, a);
    }
}

fn next_turn(g: &mut Game) {
    let turn = g.turn;
    advance(g, |g| {
        g.turn > turn && g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
    });
}

fn target_player(q: usize) -> impl FnMut(&Game) -> Action {
    pick(vec![Target::Player(q)])
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.obj(x).tapped && g.def_of(x).types.land)
        .count()
}

/// Seat 0 kills `c`.
fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    let mut f = pick(vec![Target::Object(c)]);
    run(g, |g| if can(g, Action::Yes) { Action::Yes } else { f(g) });
}

/// Passes until something is asked, a window opens or the stack is empty.
fn until_asked(g: &mut Game) {
    while matches!(g.pending, Pending::Priority(_)) && !(g.items.is_empty() && g.triggered.is_empty()) {
        act(g, Action::PassPriority);
    }
}

const KNIGHT: &str = "Foulmire Knight // Profane Insight"; // {B}, {2}{B} instant
const BIRGI: &str = "Birgi, God of Storytelling // Harnfel, Horn of Bounty"; // {2}{R}, {4}{R} artifact

/// `p`'s cards in the open window, sorted.
fn offered(g: &Game) -> Vec<Action> {
    let mut v = g.legal_actions();
    v.retain(|a| *a != Action::PassPriority);
    v.sort_by_key(|a| format!("{a:?}"));
    v
}

fn sorted(mut v: Vec<Action>) -> Vec<Action> {
    v.sort_by_key(|a| format!("{a:?}"));
    v
}

/// Casts `name` (no targets) from seat 0's hand, up to the free-cast window it opens.
fn window_of(g: &mut Game, name: &str) {
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    until_asked(g);
    assert_eq!(g.pending, Pending::FreeCast(0), "{name}");
}

fn tap_out(g: &mut Game, p: usize) {
    for x in g.battlefield.clone() {
        if g.obj(x).controller == p && g.types_of(x).land {
            g.objects[x.0 as usize].tapped = true;
        }
    }
}

const HALVAR: &str = "Halvar, God of Battle // Sword of the Realms"; // {2}{W}{W}, {1}{W} Equipment

/// Lands tapped by casting with `a`, up to its targets.
fn pays(g: &Game, a: Action) -> usize {
    let mut h = g.clone();
    let before = tapped_lands(&h, 0);
    act(&mut h, a);
    let mut guard = 0;
    while matches!(h.pending, Pending::ChooseTarget(0)) {
        guard += 1;
        assert!(guard < 10);
        let first = h.legal_actions()[0];
        act(&mut h, first);
    }
    tapped_lands(&h, 0) - before
}

fn untap_lands(g: &mut Game) {
    for x in g.battlefield.clone() {
        if g.types_of(x).land {
            g.objects[x.0 as usize].tapped = false;
        }
    }
}

/// Muldrotha's numbers for `Action::CastFromGraveyardAs`.
const ARTIFACT: u8 = 0;
const CREATURE: u8 = 1;

// ----- 1. The command zone -----

const KELLAN: &str = "Kellan, the Fae-Blooded // Birthright Boon"; // {2}{R}; {1}{W}, a sorcery

/// Until a commander's owner is asked about it (CR 903.9a).
fn to_commander_question(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.decision, Some(Decision::CommanderToCommandZone { .. })) {
        guard += 1;
        assert!(guard < 100, "not asked: {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// CR 716.3: "As a player plays an adventurer card, the player chooses whether they play the card normally or
/// as an Adventure." From the command zone too, each cast there adding {2} to the next (CR 903.8).
#[test]
fn a_commander_is_cast_as_its_adventure() {
    supported(KELLAN);
    for n in [2, 4] {
        let mut g = game_led_by(n, 5, KELLAN);
        let c = g.commanders[0].expect("a commander");
        assert_eq!(pays(&g, Action::Cast(c)), 3);
        assert_eq!(pays(&g, Action::CastOmen(c)), 2);
        act(&mut g, Action::CastOmen(c));
        to_commander_question(&mut g);
        act(&mut g, Action::No);
        assert_eq!(zone(&g, c), Zone::Exile);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        // From exile: no tax, and not as an Adventure again (CR 716.3d).
        assert_eq!(pays(&g, Action::Cast(c)), 3);
        assert!(!can(&g, Action::CastOmen(c)));
    }
}

#[test]
fn an_adventure_counts_for_the_commander_tax() {
    for n in [2, 4] {
        let mut g = game_led_by(n, 5, KELLAN);
        let c = g.commanders[0].expect("a commander");
        act(&mut g, Action::CastOmen(c));
        to_commander_question(&mut g);
        act(&mut g, Action::Yes);
        assert_eq!(zone(&g, c), Zone::Command);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        assert_eq!(pays(&g, Action::Cast(c)), 5);
        assert_eq!(pays(&g, Action::CastOmen(c)), 4);
    }
}

#[test]
fn a_commanders_adventure_keeps_its_timing_and_its_owner() {
    let mut g = game_led_by(4, 5, KELLAN);
    let (mine, other) = (g.commanders[0].unwrap(), g.commanders[2].unwrap());
    assert!(can(&g, Action::CastOmen(mine)) && !can(&g, Action::CastOmen(other)));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(!can(&g, Action::CastOmen(mine)), "a sorcery");
}

// ----- 2. Permissions for a graveyard -----

fn yawgmoth(n: usize) -> Game {
    let mut g = multi(n);
    let will = hand(&mut g, 0, "Yawgmoth's Will");
    act(&mut g, Action::Cast(will));
    settle(&mut g);
    untap_lands(&mut g);
    g
}

/// "Until end of turn, you may play lands and cast spells from your graveyard."
#[test]
fn yawgmoths_will_casts_any_half_or_face() {
    for n in [2, 4] {
        let mut g = yawgmoth(n);
        let knight = graveyard(&mut g, 0, KNIGHT);
        let birgi = graveyard(&mut g, 0, BIRGI);
        let split = graveyard(&mut g, 0, "Fire // Ice");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::CastFromGraveyardAs(knight, YAWGMOTH_CAST));
        assert_eq!(g.pending, Pending::FreeCast(0));
        assert_eq!(
            g.legal_actions().len(),
            2,
            "one of them, no way back: {:?}",
            g.legal_actions()
        );
        assert_eq!(
            offered(&g),
            sorted(vec![Action::Cast(knight), Action::CastOmen(knight)])
        );
        assert_eq!(pays(&g, Action::Cast(knight)), 1);
        assert_eq!(pays(&g, Action::CastOmen(knight)), 3);
        act(&mut g, Action::CastOmen(knight));
        settle(&mut g);
        assert_eq!(zone(&g, knight), Zone::Exile);
        assert!(can(&g, Action::Cast(knight)), "on an adventure");
        untap_lands(&mut g);
        act(&mut g, Action::CastFromGraveyardAs(split, YAWGMOTH_CAST));
        assert_eq!(
            offered(&g),
            sorted(vec![Action::Cast(split), Action::CastOmen(split)])
        );
        act(&mut g, Action::CastOmen(split));
        settle(&mut g);
        act(&mut g, Action::CastFromGraveyardAs(birgi, YAWGMOTH_CAST));
        assert_eq!(pays(&g, Action::CastModal(birgi, 1)), 5);
        act(&mut g, Action::CastModal(birgi, 1));
        settle(&mut g);
        assert!(zone(&g, birgi) == Zone::Battlefield && g.types_of(birgi).artifact);
        // Nothing to choose: cast at once.
        act(&mut g, Action::CastFromGraveyardAs(bears, YAWGMOTH_CAST));
        assert_eq!(zone(&g, bears), Zone::Stack);
    }
}

/// With a spell on the stack: the instant half, not the creature.
#[test]
fn a_half_in_the_graveyard_keeps_its_own_timing() {
    for n in [2, 4] {
        let mut g = yawgmoth(n);
        let knight = graveyard(&mut g, 0, KNIGHT);
        let vanguard = graveyard(&mut g, 0, "Stormkeld Vanguard // Bear Down"); // a sorcery
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(1)));
        assert_eq!(g.pending, Pending::Priority(0));
        assert!(!can(&g, Action::CastFromGraveyardAs(vanguard, YAWGMOTH_CAST)));
        act(&mut g, Action::CastFromGraveyardAs(knight, YAWGMOTH_CAST));
        assert_eq!(offered(&g), vec![Action::CastOmen(knight)]);
    }
}

/// "Once during each of your turns, you may cast an instant or sorcery spell from your graveyard": the
/// Adventure is one, the creature isn't.
#[test]
fn kess_casts_the_adventure_of_a_creature_card() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Kess, Dissident Mage");
        let knight = graveyard(&mut g, 0, KNIGHT);
        let split = graveyard(&mut g, 0, "Fire // Ice");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        assert!(!can(&g, Action::CastFromGraveyardAs(bears, KESS_CAST)));
        let mut h = g.clone();
        act(&mut h, Action::CastFromGraveyardAs(split, KESS_CAST));
        assert_eq!(
            offered(&h),
            sorted(vec![Action::Cast(split), Action::CastOmen(split)])
        );
        act(&mut h, Action::CastOmen(split));
        settle(&mut h);
        assert_eq!(zone(&h, split), Zone::Exile, "Kess: exiled instead");
        assert!(!can(&h, Action::CastFromGraveyardAs(knight, KESS_CAST)), "once");
        act(&mut g, Action::CastFromGraveyardAs(knight, KESS_CAST));
        assert_eq!(offered(&g), vec![Action::CastOmen(knight)]);
        act(&mut g, Action::CastOmen(knight));
        settle(&mut g);
        assert_eq!(zone(&g, knight), Zone::Exile);
        assert!(!can(&g, Action::CastFromGraveyardAs(split, KESS_CAST)), "once");
    }
}

/// "You may play a land and cast a permanent spell of each permanent type": Halvar is a creature, Sword of
/// the Realms an artifact.
#[test]
fn muldrotha_casts_a_back_face_as_its_own_type() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Muldrotha, the Gravetide");
        let halvar = graveyard(&mut g, 0, HALVAR);
        let knight = graveyard(&mut g, 0, KNIGHT);
        let ring = graveyard(&mut g, 0, "Sol Ring");
        let mut h = g.clone();
        act(&mut h, Action::CastFromGraveyardAs(halvar, CREATURE));
        assert_eq!(zone(&h, halvar), Zone::Stack, "only the front is a creature");
        assert_eq!(tapped_lands(&h, 0), 4);
        act(&mut h, Action::PassPriority);
        settle(&mut h);
        assert!(!can(&h, Action::CastFromGraveyardAs(knight, CREATURE)), "used");
        act(&mut g, Action::CastFromGraveyardAs(halvar, ARTIFACT));
        assert_eq!(offered(&g), vec![Action::CastModal(halvar, 1)]);
        act(&mut g, Action::CastModal(halvar, 1));
        assert_eq!(tapped_lands(&g, 0), 2);
        settle(&mut g);
        assert!(g.has_subtype(halvar, "Equipment") && zone(&g, halvar) == Zone::Battlefield);
        assert!(!can(&g, Action::CastFromGraveyardAs(ring, ARTIFACT)), "used");
        // An Adventure isn't a permanent spell.
        act(&mut g, Action::CastFromGraveyardAs(knight, CREATURE));
        assert_eq!(zone(&g, knight), Zone::Stack);
    }
}

/// "... or cast a permanent spell with mana value 3 or less from your graveyard": the Sword's is 2,
/// Halvar's 4.
#[test]
fn serra_paragon_measures_the_face_being_cast() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Serra Paragon");
        let halvar = graveyard(&mut g, 0, HALVAR);
        let knight = graveyard(&mut g, 0, KNIGHT);
        let birgi = graveyard(&mut g, 0, BIRGI); // 3; the back 5
        act(&mut g.clone(), Action::CastFromGraveyardAs(birgi, PARAGON_CAST));
        let mut h = g.clone();
        act(&mut h, Action::CastFromGraveyardAs(knight, PARAGON_CAST));
        assert_eq!(zone(&h, knight), Zone::Stack, "the creature only");
        act(&mut g, Action::CastFromGraveyardAs(halvar, PARAGON_CAST));
        assert_eq!(offered(&g), vec![Action::CastModal(halvar, 1)]);
        act(&mut g, Action::CastModal(halvar, 1));
        settle(&mut g);
        assert!(g.has_subtype(halvar, "Equipment"));
        assert!(
            !can(&g, Action::CastFromGraveyardAs(knight, PARAGON_CAST)),
            "once"
        );
        // "When this permanent is put into a graveyard from the battlefield, exile it and you gain 2 life."
        let life = g.players[0].life;
        g.move_card(halvar, Zone::Graveyard);
        settle(&mut g);
        assert_eq!((zone(&g, halvar), g.players[0].life), (Zone::Exile, life + 2));
    }
}

/// "Once during each of your turns, you may cast a creature spell from your graveyard."
#[test]
fn karador_casts_creatures_only() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Karador, Ghost Chieftain");
        for name in [KNIGHT, BIRGI, HALVAR] {
            let c = graveyard(&mut g, 0, name);
            let mut h = g.clone();
            act(&mut h, Action::CastFromGraveyardAs(c, KARADOR_CAST));
            assert_eq!(zone(&h, c), Zone::Stack, "{name}: nothing to choose");
        }
        let split = graveyard(&mut g, 0, "Fire // Ice");
        assert!(!can(&g, Action::CastFromGraveyardAs(split, KARADOR_CAST)));
    }
}

/// "Choose target nonland permanent card in your graveyard. If you haven't cast a spell this turn, you may
/// cast that card. If you do, you can't cast additional spells this turn."
#[test]
fn conduit_of_worlds_casts_a_back_face() {
    for n in [2, 4] {
        let mut g = multi(n);
        let conduit = put(&mut g, 0, "Conduit of Worlds");
        let halvar = graveyard(&mut g, 0, HALVAR);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Activate(conduit, 0));
        run(&mut g, pick(vec![Target::Object(halvar)]));
        assert_eq!(pays(&g, Action::Cast(halvar)), 4);
        assert_eq!(pays(&g, Action::CastModal(halvar, 1)), 2);
        act(&mut g, Action::CastModal(halvar, 1));
        settle(&mut g);
        assert!(g.has_subtype(halvar, "Equipment") && !can(&g, Action::Cast(bolt)));
    }
}

// ----- 3. Haakon and Abandoned Sarcophagus, the top of the library, foretold cards -----

/// "You may cast Knight spells from your graveyard", "... spells that have a cycling ability": an Adventure
/// has only its own characteristics (CR 716.3a), so it's neither.
#[test]
fn haakon_casts_the_knight_and_not_its_adventure() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Haakon, Stromgald Scourge");
        let knight = graveyard(&mut g, 0, KNIGHT);
        assert!(can(&g, Action::Cast(knight)) && !can(&g, Action::CastOmen(knight)));
    }
}

/// "You may cast artifact spells and colorless spells from the top of your library": the Sword is one,
/// Halvar isn't (CR 712.8c: "Only the face that will be face up on the stack is evaluated").
#[test]
fn mystic_forge_casts_an_artifact_back_face() {
    for n in [2, 4] {
        let mut g = multi(n);
        let halvar = library(&mut g, 0, HALVAR);
        assert!(!can(&g, Action::CastModal(halvar, 1)));
        put(&mut g, 0, "Mystic Forge");
        assert!(!can(&g, Action::Cast(halvar)));
        assert_eq!(pays(&g, Action::CastModal(halvar, 1)), 2);
        act(&mut g, Action::CastModal(halvar, 1));
        settle(&mut g);
        assert!(g.has_subtype(halvar, "Equipment") && zone(&g, halvar) == Zone::Battlefield);
    }
}

/// "You may cast creature spells from the top of your library."
#[test]
fn garruks_horde_casts_the_creature_and_not_its_adventure() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Garruk's Horde");
        let knight = library(&mut g, 0, KNIGHT);
        assert!(can(&g, Action::Cast(knight)) && !can(&g, Action::CastOmen(knight)));
        let split = library(&mut g, 0, "Fire // Ice");
        assert!(!can(&g, Action::Cast(split)) && !can(&g, Action::CastOmen(split)));
    }
}

/// "You may play lands and cast spells with mana value 4 or greater from the top of your library": each half
/// of Fire // Ice is 2 (CR 709.3b), Birgi 3, Harnfel 5.
#[test]
fn glarb_measures_the_half_or_face_being_cast() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Glarb, Calamity's Augur");
        let split = library(&mut g, 0, "Fire // Ice");
        assert!(!can(&g, Action::Cast(split)) && !can(&g, Action::CastOmen(split)));
        let birgi = library(&mut g, 0, BIRGI);
        assert!(!can(&g, Action::Cast(birgi)) && can(&g, Action::CastModal(birgi, 1)));
        assert!(!can(&g, Action::Cast(split)), "not the top card any more");
    }
}

/// Bolas's Citadel: "pay life equal to its mana value rather than pay its mana cost", the half's.
#[test]
fn bolass_citadel_charges_the_life_of_the_half_or_face() {
    for n in [2, 4] {
        for (name, a, life) in [
            (KNIGHT, None, 1),
            (KNIGHT, Some(false), 3),
            ("Fire // Ice", None, 2),
            ("Fire // Ice", Some(false), 2),
            (BIRGI, None, 3),
            (BIRGI, Some(true), 5),
        ] {
            let mut g = multi(n);
            put(&mut g, 0, "Bolas's Citadel");
            let c = library(&mut g, 0, name);
            let a = match a {
                None => Action::Cast(c),
                Some(false) => Action::CastOmen(c),
                Some(true) => Action::CastModal(c, 1),
            };
            let before = g.players[0].life;
            let mut h = g.clone();
            h.players[0].life = life - 1;
            assert!(!can(&h, a), "{name}: CR 119.4");
            act(&mut g, a);
            let mut guard = 0;
            while matches!(
                g.pending,
                Pending::ChooseTarget(0) | Pending::Divide(0) | Pending::Decide(0)
            ) {
                guard += 1;
                assert!(guard < 20);
                let a = first(&g);
                act(&mut g, a);
            }
            assert_eq!(
                (g.players[0].life, tapped_lands(&g, 0)),
                (before - life, 0),
                "{name}"
            );
        }
    }
}

/// Oracle of Mul Daya: "You may play lands from the top of your library", a modal card's land back too; its
/// front isn't cast. Garruk's Horde the other way round.
#[test]
fn a_modal_land_on_top_is_played_only_where_lands_are() {
    for n in [2, 4] {
        let mut g = multi(n);
        let card = library(&mut g, 0, "Bala Ged Recovery // Bala Ged Sanctuary");
        graveyard(&mut g, 0, "Grizzly Bears");
        assert!(!can(&g, Action::PlayLand(card)));
        let mut h = g.clone();
        put(&mut h, 0, "Garruk's Horde");
        assert!(!can(&h, Action::PlayLand(card)) && !can(&h, Action::Cast(card)));
        put(&mut g, 0, "Oracle of Mul Daya");
        assert!(can(&g, Action::PlayLand(card)) && !can(&g, Action::Cast(card)));
        act(&mut g, Action::PlayLand(card));
        settle(&mut g);
        assert!(g.types_of(card).land && zone(&g, card) == Zone::Battlefield);
    }
}

/// CR 702.143a: "They may cast that card after the current turn has ended by paying any foretell cost it has
/// rather than paying that spell's mana cost." Dream Devourer: "Its foretell cost is equal to its mana cost
/// reduced by {2}." Ethereal Valkyrie's ruling: "If you foretell a modal double-faced card, the foretell cost
/// will be based on the mana cost of the face you cast from exile." The same for a half.
#[test]
fn a_foretold_card_is_cast_as_any_half_or_face_for_its_foretell_cost() {
    // Less {2}: Birgi {R}, Harnfel {2}{R}; the Knight {B}, Profane Insight {B}; Boom {R}, Bust {3}{R}.
    let ways: [(Way, usize, usize); 3] = [
        ((BIRGI, |c| Action::CastModal(c, 1)), 1, 3),
        ((KNIGHT, Action::CastOmen), 1, 1),
        (("Boom // Bust", Action::CastOmen), 1, 4),
    ];
    for n in [2, 4] {
        for ((name, other), front, back) in ways {
            let mut g = multi(n);
            put(&mut g, 0, "Dream Devourer");
            let c = hand(&mut g, 0, name);
            let foretell = g
                .legal_actions()
                .into_iter()
                .find(|a| matches!(*a, Action::Activate(x, _) if x == c))
                .expect("foretell");
            act(&mut g, foretell);
            settle(&mut g);
            assert_eq!(zone(&g, c), Zone::Exile);
            assert!(!can(&g, Action::Cast(c)) && !can(&g, other(c)), "this turn");
            let turn = g.turn;
            advance(&mut g, |g| {
                g.turn > turn && g.active == 0 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
            });
            assert_eq!(pays(&g, Action::Cast(c)), front, "{name}");
            assert_eq!(pays(&g, other(c)), back, "{name}");
        }
    }
}

// ----- 4. Chandra, Dressed to Kill -----

/// "−7: Exile the top five cards of your library. You may cast red spells from among them this turn."
#[test]
fn chandras_ultimate_looks_at_the_color_of_the_half_being_cast() {
    for n in [2, 4] {
        let mut g = multi(n);
        let chandra = put(&mut g, 0, "Chandra, Dressed to Kill");
        g.objects[chandra.0 as usize].loyalty = 7;
        let split = library(&mut g, 0, "Fire // Ice");
        let birgi = library(&mut g, 0, BIRGI);
        let knight = library(&mut g, 0, KNIGHT);
        let land = library(&mut g, 0, "Valakut Awakening // Valakut Stoneforge");
        let forest = library(&mut g, 0, "Forest");
        act(&mut g, Action::Loyalty(chandra, 2));
        settle(&mut g);
        assert_eq!(zone(&g, split), Zone::Exile);
        assert!(
            can(&g, Action::Cast(split)) && !can(&g, Action::CastOmen(split)),
            "Ice is blue"
        );
        assert!(can(&g, Action::Cast(birgi)) && can(&g, Action::CastModal(birgi, 1)));
        assert!(!can(&g, Action::Cast(knight)) && !can(&g, Action::CastOmen(knight)));
        assert!(
            can(&g, Action::Cast(land)) && !can(&g, Action::PlayLand(land)),
            "cast, not played"
        );
        assert!(!can(&g, Action::PlayLand(forest)));
    }
}

/// "+1: Exile the top card of your library. If it's red, you may cast it this turn": the card is asked about
/// (CR 709.4b: a split card's colors are both halves'), so Ice too.
#[test]
fn chandras_plus_one_looks_at_the_color_of_the_card() {
    for n in [2, 4] {
        let mut g = multi(n);
        let chandra = put(&mut g, 0, "Chandra, Dressed to Kill");
        g.objects[chandra.0 as usize].loyalty = 3;
        let split = library(&mut g, 0, "Fire // Ice");
        act(&mut g, Action::Loyalty(chandra, 1));
        settle(&mut g);
        assert!(can(&g, Action::Cast(split)) && can(&g, Action::CastOmen(split)));
    }
}

// ----- 5. Lands from a graveyard -----
//
// CR 712.9: "A player playing a modal double-faced card or a copy of a modal double-faced card as a land
// chooses one of its faces that's a land before putting it onto the battlefield." So "you may play lands from
// your graveyard" covers a card that is only a sorcery there (CR 712.6a); the release notes of Zendikar Rising
// say so of Sejiri Shelter // Sejiri Glacier. It doesn't let the front be cast.

const BALA: &str = "Bala Ged Recovery // Bala Ged Sanctuary";

/// Crucible of Worlds: "You may play lands from your graveyard."
#[test]
fn crucible_plays_a_modal_cards_land_back() {
    for n in [2, 4] {
        let mut g = multi(n);
        let card = graveyard(&mut g, 0, BALA);
        let other = graveyard(&mut g, 0, BALA);
        let bolt = graveyard(&mut g, 0, "Lightning Bolt");
        assert!(!castable(&g, card));
        put(&mut g, 0, "Crucible of Worlds");
        assert!(can(&g, Action::PlayLand(card)) && !can(&g, Action::PlayLand(bolt)));
        assert!(!can(&g, Action::Cast(card)) && way(&g, card).is_none());
        // With your land plays, at the times you could play a land.
        let mut h = g.clone();
        advance(&mut h, |g| g.active == n - 1 && g.pending == Pending::Priority(0));
        assert!(!castable(&h, card));
        act(&mut g, Action::PlayLand(card));
        settle(&mut g);
        assert!(g.types_of(card).land && !g.types_of(card).sorcery);
        assert_eq!((zone(&g, card), g.obj(card).tapped), (Zone::Battlefield, true));
        assert!(!castable(&g, other), "one land a turn");
    }
}

/// Muldrotha: "you may play a land ... from your graveyard" once in each of your turns.
#[test]
fn muldrotha_plays_one_land_back() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Oracle of Mul Daya"); // an additional land
        put(&mut g, 0, "Muldrotha, the Gravetide");
        let card = graveyard(&mut g, 0, BALA);
        let other = graveyard(&mut g, 0, BALA);
        let forest = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(card));
        settle(&mut g);
        assert!(g.types_of(card).land && zone(&g, card) == Zone::Battlefield);
        assert!(!castable(&g, other) && can(&g, Action::PlayLand(forest)));
    }
}

/// Serra Paragon: "you may play a land from your graveyard or cast ..." once, with its rider.
#[test]
fn serra_paragon_plays_a_land_back() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Oracle of Mul Daya");
        put(&mut g, 0, "Serra Paragon");
        let card = graveyard(&mut g, 0, BALA);
        let other = graveyard(&mut g, 0, BALA);
        let ring = graveyard(&mut g, 0, "Sol Ring");
        assert!(can(&g, Action::CastFromGraveyardAs(ring, PARAGON_CAST)));
        act(&mut g, Action::PlayLand(card));
        settle(&mut g);
        assert!(g.types_of(card).land && zone(&g, card) == Zone::Battlefield);
        assert!(!castable(&g, other) && !castable(&g, ring), "once");
        let life = g.players[0].life;
        g.move_card(card, Zone::Graveyard);
        settle(&mut g);
        assert_eq!((zone(&g, card), g.players[0].life), (Zone::Exile, life + 2));
    }
}

/// Yawgmoth's Will: "you may play lands and cast spells from your graveyard", so either face.
#[test]
fn yawgmoths_will_plays_or_casts_a_modal_card() {
    for n in [2, 4] {
        let mut g = yawgmoth(n);
        let card = graveyard(&mut g, 0, BALA);
        graveyard(&mut g, 0, "Grizzly Bears");
        assert!(can(&g, Action::CastFromGraveyardAs(card, YAWGMOTH_CAST)));
        act(&mut g, Action::PlayLand(card));
        settle(&mut g);
        assert!(g.types_of(card).land && zone(&g, card) == Zone::Battlefield);
    }
}

/// Snapcaster Mage's flashback lets the sorcery be cast; it doesn't let the land be played.
#[test]
fn flashback_does_not_play_the_land_back() {
    for n in [2, 4] {
        let mut g = multi(n);
        let card = graveyard(&mut g, 0, BALA);
        graveyard(&mut g, 0, "Grizzly Bears");
        let mage = hand(&mut g, 0, "Snapcaster Mage");
        cast_with(&mut g, mage, pick(vec![Target::Object(card)]));
        assert!(castable(&g, card), "with flashback");
        assert!(!can(&g, Action::PlayLand(card)));
    }
}

/// Hedonist's Trove: "You may play lands from among cards exiled with this enchantment."
#[test]
fn hedonists_trove_plays_a_land_back() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let card = graveyard(&mut g, q, BALA);
        let trove = hand(&mut g, 0, "Hedonist's Trove");
        act(&mut g, Action::Cast(trove));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(zone(&g, card), Zone::Exile);
        act(&mut g, Action::PlayLand(card));
        settle(&mut g);
        assert!(g.types_of(card).land && zone(&g, card) == Zone::Battlefield);
        assert_eq!((g.obj(card).controller, g.obj(card).owner), (0, q));
    }
}

// ----- After the review -----

/// CR 702.143a: "They may cast that card after the current turn has ended": the foretold card isn't played as
/// its land back.
#[test]
fn a_foretold_modal_card_is_not_played_as_its_land() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Dream Devourer");
        graveyard(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, BALA);
        assert!(can(&g, Action::PlayLand(c)), "from hand");
        let foretell = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(*a, Action::Activate(x, _) if x == c))
            .expect("foretell");
        act(&mut g, foretell);
        settle(&mut g);
        assert_eq!(zone(&g, c), Zone::Exile);
        let turn = g.turn;
        advance(&mut g, |g| {
            g.turn > turn && g.active == 0 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
        });
        let forest = hand(&mut g, 0, "Forest");
        assert!(can(&g, Action::PlayLand(forest)), "a land play is left");
        assert!(!can(&g, Action::PlayLand(c)));
        assert_eq!(pays(&g, Action::Cast(c)), 1, "{{2}}{{G}} less {{2}}");
    }
}

/// Seat 0 casts with `a` a card that can be paid with life or mana: asked `life`, the answer is `yes`.
fn cast_asked(g: &mut Game, a: Action, life: i32, yes: bool) {
    act(g, a);
    assert_eq!(g.pending, Pending::Decide(0));
    assert_eq!(g.decision, Some(Decision::MayPayLife { life }));
    assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
    act(g, if yes { Action::Yes } else { Action::No });
    assert_eq!(g.pending, Pending::Priority(0), "CR 117.3c");
}

/// Seat 0 casts with `a`, and there's only one way to pay.
fn cast_unasked(g: &mut Game, a: Action) {
    act(g, a);
    assert_eq!((g.pending, &g.decision), (Pending::Priority(0), &None));
}

/// Bolas's Citadel ("If you cast a spell this way, pay life equal to its mana value rather than pay its mana
/// cost") and Garruk's Horde ("You may cast creature spells from the top of your library"): the player says
/// which one the spell is cast with.
#[test]
fn bolass_citadel_and_another_permission_leave_the_choice_to_the_player() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Bolas's Citadel");
        put(&mut g, 0, "Garruk's Horde");
        let c = library(&mut g, 0, "Colossal Dreadmaw"); // mana value 6
        let casts = g.legal_actions().into_iter().filter(|a| *a == Action::Cast(c));
        assert_eq!(casts.count(), 1, "one action, no new number");
        assert!(!g
            .legal_actions()
            .iter()
            .any(|a| matches!(*a, Action::CastFromGraveyardAs(..))));
        // For mana.
        let mut h = g.clone();
        cast_asked(&mut h, Action::Cast(c), 6, false);
        assert_eq!((h.players[0].life, tapped_lands(&h, 0)), (40, 6));
        // For life.
        let mut h = g.clone();
        cast_asked(&mut h, Action::Cast(c), 6, true);
        assert_eq!((h.players[0].life, tapped_lands(&h, 0)), (34, 0));
        settle(&mut h);
        assert_eq!(zone(&h, c), Zone::Battlefield);
        // The next top card is a new choice.
        let next = library(&mut h, 0, "Grizzly Bears");
        cast_asked(&mut h, Action::Cast(next), 2, false);
        assert_eq!((h.players[0].life, tapped_lands(&h, 0)), (34, 2));
        // CR 119.4: only life they have. Six is enough, five isn't.
        g.players[0].life = 6;
        let mut h = g.clone();
        cast_asked(&mut h, Action::Cast(c), 6, false);
        assert_eq!((h.players[0].life, tapped_lands(&h, 0)), (6, 6));
        g.players[0].life = 5;
        cast_unasked(&mut g, Action::Cast(c));
        assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (5, 6), "mana, not life");
        // No mana: life only.
        let mut g = multi(n);
        put(&mut g, 0, "Bolas's Citadel");
        put(&mut g, 0, "Garruk's Horde");
        let c = library(&mut g, 0, "Colossal Dreadmaw");
        tap_out(&mut g, 0);
        let mut h = g.clone();
        cast_unasked(&mut h, Action::Cast(c));
        assert_eq!(h.players[0].life, 34, "life, which is all they have");
        g.players[0].life = 5;
        assert!(!castable(&g, c));
    }
}

/// Only what both allow is asked about: Garruk's Horde the Knight but not its Adventure, Mystic Forge the
/// Sword but not Halvar. With one permission the plain action is that one's.
#[test]
fn the_choice_is_about_the_half_or_face_both_allow() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Bolas's Citadel");
        let mut h = g.clone();
        put(&mut h, 0, "Garruk's Horde");
        let knight = library(&mut h, 0, KNIGHT);
        let mut k = h.clone();
        cast_asked(&mut k, Action::Cast(knight), 1, false);
        assert_eq!((k.players[0].life, tapped_lands(&k, 0)), (40, 1));
        cast_unasked(&mut h, Action::CastOmen(knight));
        assert_eq!(
            (h.players[0].life, tapped_lands(&h, 0)),
            (37, 0),
            "Citadel's alone"
        );

        put(&mut g, 0, "Mystic Forge");
        let halvar = library(&mut g, 0, HALVAR);
        let mut k = g.clone();
        cast_asked(&mut k, Action::CastModal(halvar, 1), 2, false);
        assert_eq!((k.players[0].life, tapped_lands(&k, 0)), (40, 2));
        let mut k = g.clone();
        cast_asked(&mut k, Action::CastModal(halvar, 1), 2, true);
        assert_eq!((k.players[0].life, tapped_lands(&k, 0)), (38, 0));
        settle(&mut k);
        assert!(k.has_subtype(halvar, "Equipment"));
        cast_unasked(&mut g, Action::Cast(halvar));
        assert_eq!(
            (g.players[0].life, tapped_lands(&g, 0)),
            (36, 0),
            "Citadel's alone"
        );
    }
}

/// CR 118.9a: "Only one alternative cost can be applied to any one spell as it's being cast": life or evoke.
/// CR 107.3b: X is 0 without paying a cost that includes it.
#[test]
fn bolass_citadel_is_not_added_to_another_cost() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Bolas's Citadel");
        let bird = library(&mut g, 0, "Mulldrifter"); // mana value 5, evoke {2}{U}
        assert!(can(&g, Action::Cast(bird)) && !can(&g, Action::CastAlternative(bird)));
        let mut h = g.clone();
        put(&mut h, 0, "Garruk's Horde");
        cast_unasked(&mut h, Action::CastAlternative(bird));
        assert_eq!((h.players[0].life, tapped_lands(&h, 0)), (40, 3), "evoke only");
        let ballista = library(&mut g, 0, "Walking Ballista"); // {X}{X}
        let paid = |g: &Game| {
            g.legal_actions()
                .iter()
                .any(|a| matches!(*a, Action::CastX(c, x) if c == ballista && x > 0))
        };
        assert!(castable(&g, ballista) && !paid(&g));
        put(&mut g, 0, "Garruk's Horde");
        assert!(paid(&g));
        let mut h = g.clone();
        cast_asked(&mut h, Action::CastX(ballista, 0), 0, true);
        cast_unasked(&mut g, Action::CastX(ballista, 2));
        assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (40, 4));
    }
}

/// Thundermane Dragon: "If you cast a creature spell this way, it gains haste until end of turn."
#[test]
fn a_creature_cast_with_bolass_citadel_gets_no_haste_from_thundermane_dragon() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Bolas's Citadel");
        put(&mut g, 0, "Thundermane Dragon");
        let c = library(&mut g, 0, "Colossal Dreadmaw");
        let mut h = g.clone();
        cast_asked(&mut h, Action::Cast(c), 6, false);
        settle(&mut h);
        assert!(h.keywords(c).has(Keywords::HASTE));
        cast_asked(&mut g, Action::Cast(c), 6, true);
        settle(&mut g);
        assert!(zone(&g, c) == Zone::Battlefield && !g.keywords(c).has(Keywords::HASTE));
    }
}

/// One look at the graveyard answers for every permission open: each is offered for what it allows and no more.
#[test]
fn several_graveyard_permissions_each_offer_their_own() {
    for n in [2, 4] {
        let mut g = yawgmoth(n);
        put(&mut g, 0, "Muldrotha, the Gravetide");
        put(&mut g, 0, "Karador, Ghost Chieftain");
        let knight = graveyard(&mut g, 0, KNIGHT);
        let halvar = graveyard(&mut g, 0, HALVAR);
        let split = graveyard(&mut g, 0, "Fire // Ice");
        let tags = |g: &Game, c: ObjId| {
            let mut v: Vec<u8> = g
                .legal_actions()
                .into_iter()
                .filter_map(|a| match a {
                    Action::CastFromGraveyardAs(x, t) if x == c => Some(t),
                    _ => None,
                })
                .collect();
            v.sort_unstable();
            v
        };
        assert_eq!(tags(&g, knight), vec![CREATURE, KARADOR_CAST, YAWGMOTH_CAST]);
        assert_eq!(
            tags(&g, halvar),
            vec![ARTIFACT, CREATURE, KARADOR_CAST, YAWGMOTH_CAST]
        );
        assert_eq!(tags(&g, split), vec![YAWGMOTH_CAST]);
        // Two mana: the Sword and Ice, not Halvar.
        tap_out(&mut g, 0);
        for land in ["Plains", "Island"] {
            put(&mut g, 0, land);
        }
        assert_eq!(tags(&g, halvar), vec![ARTIFACT, YAWGMOTH_CAST]);
        assert_eq!(tags(&g, split), vec![YAWGMOTH_CAST]);
    }
}

/// Without a card that gives such a permission the lane's gates stay off, so nothing is scanned or copied.
#[test]
fn games_without_these_cards_do_not_look() {
    for n in [2, 4] {
        let mut g = multi(n);
        for name in [KNIGHT, BIRGI, "Fire // Ice"] {
            graveyard(&mut g, 0, name);
            library(&mut g, 0, name);
        }
        let gates = |g: &Game| format!("{:?}", g.w4b45);
        let off = "W4Bugs45State { grave: false, top: false, land_backs: false, life: None, asking: None }";
        assert_eq!(gates(&g), off);
        put(&mut g, 0, "Muldrotha, the Gravetide");
        put(&mut g, 0, "Mystic Forge");
        hand(&mut g, 0, BALA);
        assert_eq!(gates(&g), off.replace("false", "true"));
    }
}

/// Casts with `a` and answers with the first choice until seat 0 or another has priority.
fn announce(g: &mut Game, a: Action) {
    act(g, a);
    let mut guard = 0;
    while !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 20, "{:?}", g.pending);
        let a = first(g);
        act(g, a);
    }
}

/// CR 119.4 for both costs together. Bitter Triumph, {1}{B}: "As an additional cost to cast this spell, discard
/// a card or pay 3 life."
#[test]
fn bolass_citadels_life_and_the_spells_own_are_checked_together() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Bolas's Citadel");
        put(&mut g, n - 1, "Grizzly Bears");
        let forest = hand(&mut g, 0, "Forest");
        let c = library(&mut g, 0, "Bitter Triumph");
        g.players[0].life = 5; // 2 and 3
        assert!(can(&g, Action::Cast(c)) && can(&g, Action::CastWith(c, forest)));
        g.players[0].life = 4;
        assert!(!can(&g, Action::Cast(c)) && can(&g, Action::CastWith(c, forest)));
        g.players[0].life = 1;
        assert!(!castable(&g, c));
        g.players[0].life = 6;
        let mut h = g.clone();
        announce(&mut h, Action::Cast(c));
        assert_eq!((h.players[0].life, tapped_lands(&h, 0)), (1, 0));
        g.players[0].life = 4;
        announce(&mut g, Action::CastWith(c, forest));
        assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (2, 0));
        assert_eq!(zone(&g, forest), Zone::Graveyard);
    }
}

/// Toxic Deluge, {2}{B}: "As an additional cost to cast this spell, pay X life." That X isn't in its mana cost,
/// so it can be more than 0 (CR 107.3b), and no mana is paid.
#[test]
fn bolass_citadel_and_pay_x_life() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Bolas's Citadel");
        let c = library(&mut g, 0, "Toxic Deluge");
        g.players[0].life = 10;
        assert!(can(&g, Action::CastX(c, 7)) && !can(&g, Action::CastX(c, 8)));
        announce(&mut g, Action::CastX(c, 2));
        assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (5, 0));
    }
}

/// Redirect Lightning, {R}: "As an additional cost to cast this spell, pay 5 life or pay {2}."
#[test]
fn bolass_citadel_and_life_or_mana() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Bolas's Citadel");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        act(&mut g, Action::Target(Target::Player(n - 1)));
        assert_eq!(tapped_lands(&g, 0), 1);
        let c = library(&mut g, 0, "Redirect Lightning");
        g.players[0].life = 5;
        assert!(can(&g, Action::Cast(c)) && !can(&g, Action::CastAlternative(c)));
        g.players[0].life = 7;
        let mut h = g.clone();
        announce(&mut h, Action::CastAlternative(c));
        assert_eq!((h.players[0].life, tapped_lands(&h, 0)), (1, 1), "life twice");
        announce(&mut g, Action::Cast(c));
        assert_eq!((g.players[0].life, tapped_lands(&g, 0)), (6, 3), "and {{2}}");
    }
}
