//! Push 4 core, lane freecast2: which halves and faces a card may be cast as when an effect lets it be
//! cast for its cost: cards exiled "you may play this turn", and the cast windows that are paid for.
//! Engine in bolt-core/src/game/w4c_freecast.rs; the rules are quoted in w4_c_freecast.rs.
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

// ----- Cards exiled to play -----

/// "Exile the top X cards of your library. Until the end of your next turn, you may play those cards."
#[test]
fn an_exiled_card_you_may_play_is_cast_as_any_half_or_face() {
    for n in [2, 4] {
        let mut g = multi(n);
        let birgi = library(&mut g, 0, BIRGI);
        let knight = library(&mut g, 0, KNIGHT);
        let keeper = library(&mut g, 0, "Bloodline Keeper // Lord of Lineage");
        let lava = hand(&mut g, 0, "Commune with Lava");
        act(&mut g, Action::CastX(lava, 3));
        settle(&mut g);
        assert_eq!(zone(&g, knight), Zone::Exile);
        assert_eq!(pays(&g, Action::Cast(knight)), 1);
        assert_eq!(pays(&g, Action::CastOmen(knight)), 3);
        assert_eq!(pays(&g, Action::Cast(birgi)), 3);
        assert_eq!(pays(&g, Action::CastModal(birgi, 1)), 5);
        assert!(can(&g, Action::Cast(keeper)) && !can(&g, Action::CastModal(keeper, 1)));
        act(&mut g, Action::CastModal(birgi, 1));
        settle(&mut g);
        assert!(zone(&g, birgi) == Zone::Battlefield && g.types_of(birgi).artifact);
        act(&mut g, Action::CastOmen(knight));
        settle(&mut g);
        // On an adventure now: not as an Adventure again (CR 716.3d).
        assert!(can(&g, Action::Cast(knight)) && !can(&g, Action::CastOmen(knight)));
        // The permission for the others ends with the next turn; the Adventure's doesn't.
        let turn = g.turn + n as u32 + 1;
        advance(&mut g, |g| {
            g.turn > turn && g.active == 0 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
        });
        assert!(!can(&g, Action::Cast(keeper)) && can(&g, Action::Cast(knight)));
    }
}

/// A half has its own timing: on another player's turn, the instant only.
#[test]
fn an_exiled_adventure_keeps_its_own_timing() {
    for n in [2, 4] {
        let mut g = multi(n);
        let knight = library(&mut g, 0, KNIGHT);
        let vanguard = library(&mut g, 0, "Stormkeld Vanguard // Bear Down"); // a sorcery
        put(&mut g, n - 1, "Sol Ring");
        let lava = hand(&mut g, 0, "Commune with Lava");
        advance(&mut g, |g| g.active == n - 1 && g.pending == Pending::Priority(0));
        untap_lands(&mut g);
        act(&mut g, Action::CastX(lava, 2));
        settle(&mut g);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        assert_eq!(g.active, n - 1);
        assert!(can(&g, Action::CastOmen(knight)) && !can(&g, Action::Cast(knight)));
        assert!(!can(&g, Action::CastOmen(vanguard)) && !can(&g, Action::Cast(vanguard)));
    }
}

/// Airbend: "its owner may cast it for {2} rather than its mana cost". CR 118.9: the alternative cost is
/// paid for the spell being cast, whichever half or face it is.
#[test]
fn an_airbent_card_costs_two_as_any_half_or_face() {
    for n in [2, 4] {
        let ways: [Way; 2] = [(BIRGI, |c| Action::CastModal(c, 1)), (KNIGHT, Action::CastOmen)];
        for (name, other) in ways {
            let mut g = multi(n);
            let c = put(&mut g, 0, name);
            let lesson = hand(&mut g, 0, "Airbending Lesson");
            act(&mut g, Action::Cast(lesson));
            act(&mut g, Action::Target(Target::Object(c)));
            settle(&mut g);
            g.players[0].pool.clear(); // Birgi's {R} for casting the Lesson
            assert_eq!(zone(&g, c), Zone::Exile);
            assert_eq!(pays(&g, Action::Cast(c)), 2, "{name}");
            assert_eq!(pays(&g, other(c)), 2, "{name}");
        }
    }
}

/// The permission is over, the card still in exile: neither half nor front.
#[test]
fn a_permission_that_ended_offers_no_half() {
    for n in [2, 4] {
        let mut g = multi(n);
        let knight = library(&mut g, 0, KNIGHT);
        let lava = hand(&mut g, 0, "Commune with Lava");
        act(&mut g, Action::CastX(lava, 1));
        settle(&mut g);
        assert!(can(&g, Action::CastOmen(knight)));
        let turn = g.turn + n as u32;
        advance(&mut g, |g| {
            g.turn > turn && g.active == 0 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
        });
        assert!(!can(&g, Action::Cast(knight)) && !can(&g, Action::CastOmen(knight)));
    }
}

// ----- Cast windows that are paid for -----

/// "You may cast target nonland permanent card from that player's graveyard".
#[test]
fn tinybones_casts_an_adventurer_card_either_way() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let tinybones = put(&mut g, 0, "Tinybones, the Pickpocket");
        let knight = graveyard(&mut g, q, KNIGHT);
        attack(&mut g, tinybones, q);
        to_window(&mut g, vec![Target::Object(knight)]);
        assert_eq!(
            offered(&g),
            sorted(vec![Action::Cast(knight), Action::CastOmen(knight)])
        );
        assert_eq!(pays(&g, Action::Cast(knight)), 1);
        assert_eq!(pays(&g, Action::CastOmen(knight)), 3);
        act(&mut g, Action::CastOmen(knight));
        settle(&mut g);
        assert_eq!(zone(&g, knight), Zone::Exile);
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.pending == Pending::Priority(0)
        });
        assert!(can(&g, Action::Cast(knight)), "whoever cast the Adventure");
    }
}

/// "You may cast target instant or sorcery card ... from your graveyard", for its cost.
#[test]
fn helmut_zemo_casts_either_half_of_a_split_card() {
    for n in [2, 4] {
        let mut g = multi(n);
        let zemo = put(&mut g, 0, "Helmut Zemo, Mastermind");
        g.objects[zemo.0 as usize].counters = 2; // power 4: the card's mana value (CR 709.4b)
        let split = graveyard(&mut g, 0, "Fire // Ice");
        attack(&mut g, zemo, n - 1);
        to_window(&mut g, vec![Target::Object(split)]);
        assert_eq!(
            offered(&g),
            sorted(vec![Action::Cast(split), Action::CastOmen(split)])
        );
        assert_eq!(pays(&g, Action::CastOmen(split)), 2);
    }
}

/// Paid for, so its {X} is chosen.
#[test]
fn a_paid_half_asks_for_its_x() {
    for n in [2, 4] {
        let mut g = multi(n);
        let zemo = put(&mut g, 0, "Helmut Zemo, Mastermind");
        g.objects[zemo.0 as usize].counters = 4; // power 6: the card's mana value
        let split = graveyard(&mut g, 0, "Expansion // Explosion");
        attack(&mut g, zemo, n - 1);
        to_window(&mut g, vec![Target::Object(split)]);
        act(&mut g, Action::CastOmen(split));
        assert!(
            matches!(g.decision, Some(Decision::ChooseCastX { .. })),
            "{:?}",
            g.pending
        );
        let before = tapped_lands(&g, 0);
        act(&mut g, Action::Amount(2));
        let mut guard = 0;
        while matches!(g.pending, Pending::ChooseTarget(0)) {
            guard += 1;
            assert!(guard < 10);
            let a = first(&g);
            act(&mut g, a);
        }
        assert_eq!(tapped_lands(&g, 0) - before, 6);
    }
}

/// Lier: "Each instant and sorcery card in your graveyard has flashback."
#[test]
fn a_way_from_the_graveyard_offers_both_halves() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Lier, Disciple of the Drowned");
        let split = graveyard(&mut g, 0, "Fire // Ice");
        let knight = graveyard(&mut g, 0, KNIGHT);
        assert!(way(&g, knight).is_none(), "a creature card there (CR 716.4)");
        use_way(&mut g, split);
        assert_eq!(g.pending, Pending::FreeCast(0));
        assert_eq!(
            offered(&g),
            sorted(vec![Action::Cast(split), Action::CastOmen(split)])
        );
        act(&mut g, Action::CastOmen(split));
        settle(&mut g);
        assert_eq!(zone(&g, split), Zone::Exile, "flashback");
    }
}

/// Hedonist's Trove: "You may cast spells from among cards exiled with this enchantment", at the spells' own
/// timing: on another player's turn the instant, not the creature.
#[test]
fn an_exiled_adventure_from_hedonists_trove_keeps_its_timing() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let knight = graveyard(&mut g, q, KNIGHT);
        let trove = hand(&mut g, 0, "Hedonist's Trove");
        act(&mut g, Action::Cast(trove));
        run(&mut g, pick(vec![Target::Player(q)]));
        assert_eq!(zone(&g, knight), Zone::Exile);
        untap_lands(&mut g);
        let mut h = g.clone();
        use_way(&mut h, knight);
        assert_eq!(
            offered(&h),
            sorted(vec![Action::Cast(knight), Action::CastOmen(knight)])
        );
        advance(&mut g, |g| g.active == q && g.pending == Pending::Priority(0));
        use_way(&mut g, knight);
        assert_eq!(offered(&g), vec![Action::CastOmen(knight)]);
    }
}

// ----- Miracle -----

/// Lorehold: "Each instant and sorcery card in your hand has miracle {2}."
#[test]
fn a_miracle_may_be_a_split_cards_right_half() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Lorehold, the Historian");
        advance(&mut g, |g| g.active == n - 1 && g.step == Step::Main2);
        untap_lands(&mut g);
        let split = library(&mut g, 0, "Fire // Ice");
        advance(&mut g, |g| {
            matches!(g.decision, Some(Decision::LpNsMiracleReveal { .. }))
        });
        act(&mut g, Action::Yes);
        advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
        assert_eq!(
            offered(&g),
            sorted(vec![Action::CastAlternative(split), Action::CastOmen(split)])
        );
        assert_eq!(pays(&g, Action::CastOmen(split)), 2);
        let before = hand_len(&g, 0);
        act(&mut g, Action::CastOmen(split));
        settle(&mut g);
        assert_eq!(zone(&g, split), Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), before, "Ice draws a card");
    }
}

/// CR 107.3b: an alternative cost with no {X}, so X is 0.
#[test]
fn a_miracle_half_with_x_has_x_0() {
    let mut g = multi(4);
    put(&mut g, 0, "Lorehold, the Historian");
    advance(&mut g, |g| g.active == 3 && g.step == Step::Main2);
    untap_lands(&mut g);
    let split = library(&mut g, 0, "Expansion // Explosion");
    advance(&mut g, |g| {
        matches!(g.decision, Some(Decision::LpNsMiracleReveal { .. }))
    });
    act(&mut g, Action::Yes);
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
    act(&mut g, Action::CastOmen(split));
    assert!(matches!(g.pending, Pending::ChooseTarget(0)), "X isn't asked");
}

// ----- Nahiri -----

/// "You may play that card this turn. You may cast Equipment spells this way without paying their mana
/// costs." Halvar's back face is an Equipment; Halvar isn't.
#[test]
fn nahiri_casts_an_equipment_back_face_free() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Nahiri, Forged in Fury");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let gear = put(&mut g, 0, "Bonesplitter");
        g.objects[gear.0 as usize].attached_to = Some((bears, g.obj(bears).zcc));
        let halvar = library(&mut g, 0, HALVAR);
        attack(&mut g, bears, n - 1);
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.pending == Pending::Priority(0)
        });
        assert_eq!(zone(&g, halvar), Zone::Exile);
        assert_eq!(pays(&g, Action::Cast(halvar)), 4);
        assert_eq!(pays(&g, Action::CastModal(halvar, 1)), 0);
        tap_out(&mut g, 0);
        assert!(!can(&g, Action::Cast(halvar)));
        act(&mut g, Action::CastModal(halvar, 1));
        settle(&mut g);
        assert!(zone(&g, halvar) == Zone::Battlefield && g.has_subtype(halvar, "Equipment"));
    }
}

// ----- The bots' search -----

/// Another player's search deals the caster's hidden hand anew, but not the cards of an open window
/// (`Game::determinize` pins them): every deal offers the same casts.
#[test]
fn a_search_keeps_the_cards_of_a_free_cast_window() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let unoffered = hand(&mut g, 0, "Shivan Dragon"); // 6
        for _ in 0..150 {
            library(&mut g, 0, "Serra Angel"); // 5
        }
        window_of(&mut g, "Sram's Expertise"); // 3 or less
        assert_eq!(offered(&g), vec![Action::Cast(bears)]);
        let mut redealt = false;
        for seed in 0..200 {
            let mut h = g.clone();
            h.determinize(1, seed);
            assert_eq!(h.def_of(bears).name, "Grizzly Bears");
            assert_eq!(offered(&h), offered(&g));
            redealt |= h.def_of(unoffered).name == "Serra Angel";
        }
        assert!(redealt, "the rest of the hand is dealt anew");
    }
}
