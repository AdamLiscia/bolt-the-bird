//! Cards push 4, core lane gaps7. Scripts in src/scripts/w4_c_gaps7.rs. Helpers copied from
//! tests/w4_c_fromexile.rs (core-w4-fromexile).
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::LpPbWhy;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Event, Game, Keywords, ObjId, Pending, Step, Target, Zone,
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

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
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

fn rad(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.t8.rad[p].0).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

/// The permanent whose controller is asked whether it enters untapped, and who that is.
fn asked(g: &Game) -> Option<(ObjId, usize)> {
    match g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4Bugs16EntersUntapped,
            source,
            player,
        }) => Some((source, player)),
        _ => None,
    }
}

/// Passes priority until `done`.
fn pass_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        act(g, Action::PassPriority);
    }
}

/// Passes until someone declares blockers; what can block what.
fn blocks(g: &mut Game) -> Vec<(ObjId, ObjId)> {
    pass_until(g, |g| matches!(g.pending, Pending::DeclareBlockers(_)));
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Block { blocker, attacker } => Some((blocker, attacker)),
            _ => None,
        })
        .collect()
}

/// (seats, an opponent of seat 0): two players and four.
const TABLES: [(usize, usize); 2] = [(2, 1), (4, 3)];

/// Puts a card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn exiled(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Exile)
}

/// The first of `want` that's legal now, else the first legal action.
fn prefer(g: &Game, want: &[Action]) -> Action {
    let l = g.legal_actions();
    want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
}

fn kill(g: &mut Game, c: ObjId, f: impl FnMut(&Game) -> Action) {
    zap(g, "Murder", c, f);
}

/// Seat 0 casts `card` with `how` and it resolves, up to the window of a free cast.
fn to_window(g: &mut Game, how: Action) {
    act(g, how);
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 50, "no window: {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

#[test]
fn the_cards_are_supported() {
    for name in bolt_cards::scripts::W4_C_GAPS7_SCRIPTED {
        supported(name);
    }
}

// ---- Psychic Battle ----

/// Resolves everything, answering with `f`; how many times `x` triggered.
fn count(g: &mut Game, x: ObjId, first_move: Vec<Action>, mut f: impl FnMut(&Game) -> Action) -> usize {
    let mut times = 0;
    let mut moves = first_move.into_iter();
    loop {
        let asked = matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        );
        let a = match moves.next() {
            Some(a) => a,
            None if asked => f(g),
            None if g.items.is_empty() => return times,
            None => Action::PassPriority,
        };
        let events = act(g, a);
        times += events
            .iter()
            .filter(|e| matches!(e, Event::Triggered { source } if *source == x))
            .count();
        assert!(times < 50);
    }
}

/// Who is asked for a new target now.
fn changer(g: &Game) -> Option<usize> {
    match (&g.decision, g.pending) {
        (Some(Decision::ChooseNewTarget { .. }), Pending::Decide(p)) => Some(p),
        _ => None,
    }
}

fn player(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

#[test]
fn psychic_battle_lets_the_greatest_mana_value_change_the_target() {
    for (n, q) in TABLES {
        for owner in [0, q] {
            for change in [true, false] {
                let mut g = game_n(n);
                let battle = put(&mut g, owner, "Psychic Battle");
                library(&mut g, 0, "Grizzly Bears");
                let maw = library(&mut g, q, "Colossal Dreadmaw");
                let bolt = hand(&mut g, 0, "Lightning Bolt");
                let before = life(&g);
                let mut asks = Vec::new();
                let moves = vec![Action::Cast(bolt), player(q)];
                let times = count(&mut g, battle, moves, |g| {
                    asks.push(changer(g));
                    if change {
                        player(0)
                    } else {
                        Action::No
                    }
                });
                // Changing it this way doesn't trigger it again.
                assert_eq!((times, asks), (1, vec![Some(q)]));
                let hit = if change { 0 } else { q };
                for p in 0..n {
                    assert_eq!(g.players[p].life, before[p] - if p == hit { 3 } else { 0 });
                }
                assert_eq!(zone(&g, maw), Zone::Library, "only revealed");
                assert!(g.w4g7_revealed().contains(&maw));
            }
        }
    }
}

#[test]
fn psychic_battle_changes_nothing_on_a_tie() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let battle = put(&mut g, 0, "Psychic Battle");
        let tops = [0, q].map(|p| library(&mut g, p, "Serra Angel"));
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let times = count(&mut g, battle, vec![Action::Cast(bolt), player(q)], |g| {
            panic!("asked {:?}", g.decision)
        });
        assert_eq!((times, g.players[q].life), (1, 37));
        // The revealed cards are known until the library is shuffled.
        assert!(tops.iter().all(|c| g.w4g7_revealed().contains(c)));
        untap_basics(&mut g);
        cast(&mut g, "Rampant Growth", first);
        let known = g.w4g7_revealed();
        assert!(!known.contains(&tops[0]) && known.contains(&tops[1]));
        // Without targets it doesn't trigger.
        let elves = hand(&mut g, 0, "Llanowar Elves");
        assert_eq!(count(&mut g, battle, vec![Action::Cast(elves)], first), 0);
    }
}

/// CR 115.7, 707.10c: choosing new targets for a spell, and targets for a copy, is choosing targets.
#[test]
fn psychic_battle_triggers_for_new_targets_and_copies() {
    for (n, q) in TABLES {
        for keep in [true, false] {
            let mut g = game_n(n);
            let battle = put(&mut g, q, "Psychic Battle");
            let bolt = hand(&mut g, 0, "Lightning Bolt");
            let swat = hand(&mut g, 0, "Deflecting Swat");
            // Every library has a Plains on top: a tie each time.
            let moves = vec![Action::Cast(bolt), player(q), Action::Cast(swat)];
            let times = count(&mut g, battle, moves, |g| match changer(g) {
                Some(p) => {
                    assert_eq!(p, 0, "the Swat's");
                    if keep {
                        Action::No
                    } else {
                        player(0)
                    }
                }
                None => prefer(g, &[Action::Target(obj(bolt))]),
            });
            assert_eq!(times, if keep { 2 } else { 3 });
            let hit = if keep { q } else { 0 };
            assert_eq!(g.players[hit].life, 37);
        }
        let mut g = game_n(n);
        let battle = put(&mut g, q, "Psychic Battle");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let copy = hand(&mut g, 0, "Reverberate");
        let moves = vec![Action::Cast(bolt), player(q), Action::Cast(copy)];
        let times = count(&mut g, battle, moves, |g| {
            prefer(g, &[Action::Target(obj(bolt)), player(q)])
        });
        assert_eq!((times, g.players[q].life), (3, 34));
    }
}

#[test]
fn psychic_battle_tells_two_activations_of_one_ability_apart() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let battle = put(&mut g, q, "Psychic Battle");
        let bears = put(&mut g, q, "Grizzly Bears");
        let ballista = put(&mut g, 0, "Walking Ballista");
        plus(&mut g, ballista, 3);
        library(&mut g, 0, "Colossal Dreadmaw");
        let shot = Action::Activate(ballista, 1);
        let moves = vec![shot, player(q), shot, Action::Target(obj(bears))];
        let mut asks = 0;
        let times = count(&mut g, battle, moves, |g| {
            assert_eq!(changer(g), Some(0));
            // The second activation's trigger resolves first: that one hits seat 0 instead.
            asks += 1;
            if asks == 1 {
                player(0)
            } else {
                Action::No
            }
        });
        assert_eq!(times, 2);
        assert_eq!((g.players[0].life, g.players[q].life), (39, 39));
        assert_eq!(o(&g, bears).damage, 0);
    }
}

#[test]
fn psychic_battle_sees_a_triggered_abilitys_target() {
    for (n, q) in TABLES {
        let mut g = game_n(n);
        let battle = put(&mut g, 0, "Psychic Battle");
        let bears = put(&mut g, q, "Grizzly Bears");
        library(&mut g, q, "Colossal Dreadmaw");
        let kavu = hand(&mut g, 0, "Flametongue Kavu");
        let times = count(&mut g, battle, vec![Action::Cast(kavu)], |g| {
            let target = if changer(g).is_some() { kavu } else { bears };
            prefer(g, &[Action::Target(obj(target))])
        });
        // The Kavu itself can become the target of its own ability.
        assert_eq!(times, 1);
        assert_eq!(zone(&g, bears), Zone::Battlefield);
        assert_eq!(zone(&g, kavu), Zone::Graveyard);
    }
}

// ---- Archelos ----

/// The permanents whose controller was asked how they enter; answers with `untapped`.
fn play(g: &mut Game, a: Action, untapped: bool, also: &[Action]) -> Vec<(ObjId, usize)> {
    let mut asks = Vec::new();
    act(g, a);
    run(g, |g| {
        if let Some(ask) = asked(g) {
            asks.push(ask);
            return if untapped { Action::Yes } else { Action::No };
        }
        prefer(g, also)
    });
    asks
}

#[test]
fn archelos_untapped_has_other_permanents_enter_untapped() {
    for (n, q) in TABLES {
        for owner in [0, q] {
            for untapped in [true, false] {
                let mut g = game_n(n);
                put(&mut g, owner, "Archelos, Lagoon Mystic");
                // "Enters tapped" is a replacement effect too: its controller chooses (CR 616.1).
                let bog = hand(&mut g, 0, "Bojuka Bog");
                let asks = play(&mut g, Action::PlayLand(bog), untapped, &[]);
                assert_eq!(asks, vec![(bog, 0)]);
                assert_eq!(o(&g, bog).tapped, !untapped);
                // Put onto the battlefield tapped by an effect: untapped, nothing to choose.
                let lands = |g: &Game| named(g, 0, "Plains");
                let before = lands(&g);
                let growth = hand(&mut g, 0, "Rampant Growth");
                assert!(play(&mut g, Action::Cast(growth), untapped, &[]).is_empty());
                let new: Vec<ObjId> = lands(&g).into_iter().filter(|c| !before.contains(c)).collect();
                assert_eq!(new.len(), 1);
                assert!(!o(&g, new[0]).tapped);
            }
        }
    }
}

#[test]
fn archelos_and_a_shock_land() {
    for (n, q) in TABLES {
        // Untapped: it enters untapped without the 2 life if its controller wants that.
        for untapped in [true, false] {
            let mut g = game_n(n);
            put(&mut g, q, "Archelos, Lagoon Mystic");
            let grave = hand(&mut g, 0, "Watery Grave");
            let asks = play(&mut g, Action::PlayLand(grave), untapped, &[]);
            assert_eq!(asks, vec![(grave, 0)]);
            assert_eq!(g.pending, Pending::Priority(0));
            assert_eq!((o(&g, grave).tapped, g.players[0].life), (!untapped, 40));
        }
        // Tapped: it enters tapped, paid for or not.
        for pays in [true, false] {
            let mut g = game_n(n);
            let archelos = put(&mut g, q, "Archelos, Lagoon Mystic");
            g.objects[archelos.0 as usize].tapped = true;
            let grave = hand(&mut g, 0, "Watery Grave");
            act(&mut g, Action::PlayLand(grave));
            assert!(matches!(g.decision, Some(Decision::ShockLand { .. })));
            act(&mut g, if pays { Action::Yes } else { Action::No });
            assert_eq!(g.pending, Pending::Priority(0));
            assert!(o(&g, grave).tapped);
        }
    }
}

/// Archelos and Spelunking in one game: a permanent that enters both ways is asked about once.
#[test]
fn archelos_and_spelunking_ask_one_question() {
    for (n, q) in TABLES {
        for owner in [0, q] {
            for untapped in [true, false] {
                let table = |tapped: bool| {
                    let mut g = game_n(n);
                    let archelos = put(&mut g, owner, "Archelos, Lagoon Mystic");
                    g.objects[archelos.0 as usize].tapped = tapped;
                    put(&mut g, 0, "Spelunking");
                    g
                };
                // Both have it enter untapped, the land itself (or nothing) tapped.
                let mut g = table(false);
                let bog = hand(&mut g, 0, "Bojuka Bog");
                let asks = play(&mut g, Action::PlayLand(bog), untapped, &[]);
                assert_eq!(asks, vec![(bog, 0)]);
                assert_eq!(o(&g, bog).tapped, !untapped);
                let mut g = table(false);
                let forest = hand(&mut g, 0, "Forest");
                assert!(play(&mut g, Action::PlayLand(forest), untapped, &[]).is_empty());
                assert!(!o(&g, forest).tapped);
                // Archelos has it enter tapped, Spelunking untapped; the land itself tapped too.
                for land in ["Forest", "Bojuka Bog", "Watery Grave"] {
                    let mut g = table(true);
                    let c = hand(&mut g, 0, land);
                    let asks = play(&mut g, Action::PlayLand(c), untapped, &[]);
                    assert_eq!(asks, vec![(c, 0)], "{land}");
                    assert_eq!(g.pending, Pending::Priority(0));
                    assert_eq!((o(&g, c).tapped, g.players[0].life), (!untapped, 40), "{land}");
                }
                // Vesuva: tapped by Archelos and as a copy; asked after what it copies.
                for tapped in [true, false] {
                    let mut g = table(tapped);
                    let vesuva = hand(&mut g, 0, "Vesuva");
                    let island = named(&g, 0, "Island")[0];
                    let play_it = Action::PlayLand(vesuva);
                    let asks = play(&mut g, play_it, untapped, &[Action::Pick(island)]);
                    assert_eq!(asks, vec![(vesuva, 0)]);
                    assert_eq!(g.def_of(vesuva).name, "Island");
                    assert_eq!(o(&g, vesuva).tapped, !untapped);
                }
                // Spelunking says nothing about a creature.
                let mut g = table(true);
                let bears = hand(&mut g, 0, "Grizzly Bears");
                assert!(play(&mut g, Action::Cast(bears), untapped, &[]).is_empty());
                assert!(o(&g, bears).tapped);
            }
        }
    }
}

/// An effect that puts a land there tapped has nothing to order (Farseek, Gerrard's Hourglass
/// Pendant), with Spelunking as with an untapped Archelos.
#[test]
fn a_land_returned_tapped_enters_untapped_without_a_question() {
    for (n, q) in TABLES {
        for (owner, name) in [(0, "Spelunking"), (q, "Archelos, Lagoon Mystic")] {
            let mut g = game_n(n);
            put(&mut g, owner, name);
            let pendant = put(&mut g, 0, "Gerrard's Hourglass Pendant");
            let forest = named(&g, 0, "Forest")[0];
            zap(&mut g, "Stone Rain", forest, first);
            assert_eq!(zone(&g, forest), Zone::Graveyard);
            untap_basics(&mut g);
            assert!(play(&mut g, Action::Activate(pendant, 0), false, &[]).is_empty());
            assert_eq!(zone(&g, forest), Zone::Battlefield);
            assert!(!o(&g, forest).tapped, "{name}");
        }
    }
}

#[test]
fn archelos_tapped_has_other_permanents_enter_tapped() {
    for (n, q) in TABLES {
        for owner in [0, q] {
            let mut g = game_n(n);
            let archelos = put(&mut g, owner, "Archelos, Lagoon Mystic");
            g.objects[archelos.0 as usize].tapped = true;
            let forest = hand(&mut g, 0, "Forest");
            assert!(play(&mut g, Action::PlayLand(forest), true, &[]).is_empty());
            assert!(o(&g, forest).tapped);
            let bears = cast(&mut g, "Grizzly Bears", first);
            let perfect = put(&mut g, 0, "Imperious Perfect");
            g.objects[perfect.0 as usize].tapped = false;
            activate(&mut g, perfect, 0, first);
            let token = tokens(&g, 0, "Elf Warrior");
            assert_eq!(token.len(), 1);
            for c in [bears, token[0]] {
                assert!(o(&g, c).tapped, "{}", g.def_of(c).name);
            }
            // Another effect has lands enter untapped: the player chooses.
            for untapped in [true, false] {
                let mut g = game_n(n);
                let archelos = put(&mut g, owner, "Archelos, Lagoon Mystic");
                g.objects[archelos.0 as usize].tapped = true;
                put(&mut g, 0, "Horizon Explorer");
                let forest = hand(&mut g, 0, "Forest");
                let asks = play(&mut g, Action::PlayLand(forest), untapped, &[]);
                assert_eq!(asks, vec![(forest, 0)]);
                assert_eq!(o(&g, forest).tapped, !untapped);
            }
        }
    }
}

/// Ruling: Archelos doesn't apply to what enters at the same time.
#[test]
fn archelos_leaves_what_enters_with_it_alone() {
    for (n, _) in TABLES {
        for both in [true, false] {
            let mut g = game_n(n);
            let archelos = put(&mut g, 0, "Archelos, Lagoon Mystic");
            let bears = put(&mut g, 0, "Grizzly Bears");
            let pendant = put(&mut g, 0, "Gerrard's Hourglass Pendant");
            if both {
                kill(&mut g, archelos, first);
            }
            kill(&mut g, bears, first);
            untap_basics(&mut g);
            activate(&mut g, pendant, 0, first);
            assert_eq!([archelos, bears].map(|c| zone(&g, c)), [Zone::Battlefield; 2]);
            // "Return to the battlefield tapped": only an Archelos already there undoes that.
            assert_eq!(o(&g, bears).tapped, both);
            assert_eq!(o(&g, archelos).tapped, both);
            let elves = cast(&mut g, "Llanowar Elves", first);
            assert_eq!(o(&g, elves).tapped, both);
        }
    }
}

// ---- Yavimaya Bloomsage ----

/// Seat 0's next main phase with Channel cast: its 5 Plains are its only untapped lands.
fn channel(n: usize) -> (Game, Action) {
    let mut g = game_n(n);
    let sage = put(&mut g, 0, "Yavimaya Bloomsage");
    let bears = put(&mut g, 0, "Grizzly Bears");
    plus(&mut g, bears, 4);
    drive(&mut g, Step::End, |g| prefer(g, &[Action::Target(obj(bears))]));
    assert_eq!((g.power(bears), g.is_prepared(sage)), (7, true));
    turn_of(&mut g, 3 + n as u32, 0);
    act(&mut g, Action::CastOmen(sage));
    settle(&mut g);
    assert!(!g.is_prepared(sage));
    let pay: Vec<Action> = g
        .legal_actions()
        .into_iter()
        .filter(|a| matches!(a, Action::TapForMana(_, 5)))
        .collect();
    assert_eq!(pay.len(), 1);
    only_basics(&mut g, 0, "Plains");
    (g, pay[0])
}

/// Only `p`'s lands named `name` are untapped.
fn only_basics(g: &mut Game, p: usize, name: &str) {
    for id in g.permanents(p).collect::<Vec<_>>() {
        if g.types_of(id).land {
            let other = g.def_of(id).name != name;
            g.objects[id.0 as usize].tapped = other;
        }
    }
}

#[test]
fn yavimaya_bloomsage_isnt_prepared_by_a_smaller_creature() {
    for (n, _) in TABLES {
        let mut g = game_n(n);
        let sage = put(&mut g, 0, "Yavimaya Bloomsage");
        plus(&mut g, sage, 3);
        drive(&mut g, Step::End, first);
        assert_eq!((g.power(sage), g.is_prepared(sage)), (6, false));
        turn_of(&mut g, 4, 1);
        assert_eq!(g.power(sage), 6, "only at your end step");
    }
}

#[test]
fn channel_turns_life_into_colorless_mana() {
    for (n, q) in TABLES {
        let (mut g, pay) = channel(n);
        // Any time the player has priority, on its own.
        act(&mut g, pay);
        assert_eq!((g.players[0].life, g.players[0].pool.len()), (39, 1));
        assert!(g.players[0].pool[0].colorless && g.players[0].pool[0].colors == [false; 5]);
        // Costs: that mana, five Plains, and life for the last two.
        let crusher = hand(&mut g, 0, "Ulamog's Crusher");
        act(&mut g, Action::Cast(crusher));
        assert_eq!((g.players[0].life, g.players[0].pool.len()), (37, 0));
        act(&mut g, Action::PassPriority);
        assert!(!g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::TapForMana(..))));
        settle(&mut g);
        assert_eq!(zone(&g, crusher), Zone::Battlefield);
        // It's colorless, and there has to be life to pay.
        let maw = hand(&mut g, 0, "Colossal Dreadmaw");
        assert!(!can(&g, Action::Cast(maw)));
        let next = hand(&mut g, 0, "Ulamog's Crusher");
        assert!(can(&g, Action::Cast(next)));
        g.players[0].life = 7;
        assert!(!can(&g, Action::Cast(next)));
        g.players[0].life = 37;
        // Until end of turn.
        turn_of(&mut g, 4 + n as u32, 1);
        assert!(!can(&g, pay));
        assert_eq!((g.players[0].life, g.players[q].life), (37, 40));
    }
}

/// CR 605.3a: also while a spell or ability asks for a payment.
#[test]
fn channel_pays_for_mana_leak() {
    for (n, q) in TABLES {
        let (mut g, _) = channel(n);
        only_basics(&mut g, 0, "none");
        let thopter = hand(&mut g, 0, "Ornithopter");
        let leak = hand(&mut g, q, "Mana Leak");
        act(&mut g, Action::Cast(thopter));
        pass_until(&mut g, |g| g.pending == Pending::Priority(q));
        act(&mut g, Action::Cast(leak));
        run(&mut g, |g| {
            prefer(g, &[Action::Target(obj(thopter)), Action::Yes])
        });
        assert_eq!((zone(&g, thopter), g.players[0].life), (Zone::Battlefield, 37));
    }
}

/// Cards that go through this lane's hooks do the same with and without a lane card in the game.
#[test]
fn other_cards_are_unchanged() {
    for (n, q) in TABLES {
        for lane in [false, true] {
            let mut g = game_n(n);
            if lane {
                hand(&mut g, q, "Archelos, Lagoon Mystic");
                hand(&mut g, q, "Psychic Battle");
            }
            assert_eq!((g.w4g7.archelos, g.w4g7.battle), (lane, lane));
            let bog = hand(&mut g, 0, "Bojuka Bog");
            assert!(play(&mut g, Action::PlayLand(bog), true, &[]).is_empty());
            assert!(o(&g, bog).tapped);
            let before = named(&g, 0, "Plains").len();
            cast(&mut g, "Rampant Growth", first);
            let new = *named(&g, 0, "Plains").last().expect("a Plains");
            assert_eq!(
                (named(&g, 0, "Plains").len(), o(&g, new).tapped),
                (before + 1, true)
            );
            let bears = cast(&mut g, "Grizzly Bears", first);
            assert!(!o(&g, bears).tapped);
            zap(&mut g, "Lightning Bolt", bears, first);
            assert_eq!(zone(&g, bears), Zone::Graveyard);
            assert_eq!(life(&g), vec![40; n]);
        }
    }
}
