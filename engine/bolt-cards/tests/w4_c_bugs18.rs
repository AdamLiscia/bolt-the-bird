//! Push 4, lane bugs18: permanents that leave together see each other leave (CR 603.10a), in
//! the effects older than lane mass. Helpers copied from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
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

/// The seat pointed at: the only opponent, or seat 2 of four.
fn seat(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

fn player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// Casts seat 0's `spell` and resolves everything; every "target player" is `aim`. Returns how
/// many of those choices each seat made: one for each Blood Artist trigger.
fn wipe(g: &mut Game, spell: &str, aim: usize) -> Vec<usize> {
    supported(spell);
    let c = hand(g, 0, spell);
    act(g, Action::Cast(c));
    let mut asked = vec![0; g.n_players()];
    run(g, |g: &Game| match g.pending {
        Pending::ChooseTarget(p) => {
            asked[p] += 1;
            Action::Target(Target::Player(aim))
        }
        _ => first(g),
    });
    asked
}

/// `watcher` for seat `p` and the `others`, the watcher first (`early`) or last on the battlefield.
fn board(g: &mut Game, p: usize, watcher: &str, others: &[(usize, &str)], early: bool) -> ObjId {
    supported(watcher);
    let there = early.then(|| put(g, p, watcher));
    for &(q, name) in others {
        put(g, q, name);
    }
    there.unwrap_or_else(|| put(g, p, watcher))
}

const FROM: [bool; 2] = [true, false];

#[test]
fn a_blood_artist_sees_every_creature_a_wipe_destroys() {
    let wipes = [
        "Wrath of God",
        "Damnation",
        "Kirtar's Wrath",
        "Day of Judgment",
        "Supreme Verdict",
        "Vanquish the Horde",
        "Decree of Pain",
        "Fumigate",
        "Avenge",
        "Organic Extinction",
        "Akroma's Vengeance",
        "Winds of Rath",
        "Hour of Reckoning",
        "March of Souls",
        "Damning Verdict",
        "Death Begets Life",
        "Ondu Inversion // Ondu Skyruins",
        "Culling Ritual",
    ];
    for n in [2, 4] {
        let q = seat(n);
        for spell in wipes {
            for early in FROM {
                let mut g = multi(n);
                let bears = [(0, "Grizzly Bears"), (q, "Grizzly Bears"), (q, "Grizzly Bears")];
                let artist = board(&mut g, 0, "Blood Artist", &bears, early);
                let theirs = life(&g)[q];
                let asked = wipe(&mut g, spell, q);
                assert_eq!(g.obj(artist).zone, Zone::Graveyard, "{spell}");
                // Itself and the three others.
                assert_eq!(asked[0], 4, "{spell}, first: {early}, {n} seats");
                assert_eq!(life(&g)[q], theirs - 4, "{spell}, first: {early}, {n} seats");
            }
        }
    }
}

#[test]
fn an_opponents_blood_artist_sees_every_creature_of_theirs() {
    for n in [2, 4] {
        let q = seat(n);
        for spell in ["Plague Wind", "In Garruk's Wake", "Ruinous Ultimatum"] {
            for early in FROM {
                let mut g = multi(n);
                let bears = [(0, "Grizzly Bears"), (q, "Grizzly Bears"), (q, "Grizzly Bears")];
                board(&mut g, q, "Blood Artist", &bears, early);
                let asked = wipe(&mut g, spell, 0);
                assert_eq!(asked[q], 3, "{spell}, first: {early}, {n} seats");
                assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1);
            }
        }
    }
}

#[test]
fn a_disciple_of_the_vault_sees_every_artifact_destroyed_with_it() {
    for n in [2, 4] {
        let q = seat(n);
        for spell in ["Akroma's Vengeance", "Culling Ritual"] {
            for early in FROM {
                supported(spell);
                let mut g = multi(n);
                let rings = [(0, "Sol Ring"), (q, "Sol Ring")];
                board(&mut g, 0, "Disciple of the Vault", &rings, early);
                let c = hand(&mut g, 0, spell);
                act(&mut g, Action::Cast(c));
                let mut targets = 0;
                run(&mut g, |g: &Game| {
                    if matches!(g.pending, Pending::ChooseTarget(0)) {
                        targets += 1;
                        return player(q);
                    }
                    yes_or_first(g)
                });
                assert_eq!(targets, 2, "{spell}, first: {early}, {n} seats");
            }
        }
    }
}

#[test]
fn a_massacre_wurm_sees_every_creature_of_the_opponents() {
    for n in [2, 4] {
        let q = seat(n);
        for early in FROM {
            let mut g = multi(n);
            let bears = [
                (q, "Grizzly Bears"),
                (0, "Grizzly Bears"),
                (q, "Grizzly Bears"),
                (q, "Grizzly Bears"),
            ];
            board(&mut g, 0, "Massacre Wurm", &bears, early);
            let before = life(&g);
            wipe(&mut g, "Wrath of God", q);
            let after = life(&g);
            assert_eq!(after[q], before[q] - 6, "first: {early}, {n} seats");
            for p in (0..n).filter(|&p| p != q) {
                assert_eq!(after[p], before[p]);
            }
        }
    }
}

#[test]
fn a_blood_artist_in_a_combat_trade_sees_the_others_die() {
    for n in [2, 4] {
        let q = seat(n);
        for early in FROM {
            let mut g = multi(n);
            let artist = board(&mut g, 0, "Blood Artist", &[(0, "Grizzly Bears")], early);
            let mine = named(&g, 0, "Grizzly Bears")[0];
            let theirs = [put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Grizzly Bears")];
            advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
            for a in [artist, mine] {
                let attack = if n > 2 {
                    Action::AttackPlayer(a, q)
                } else {
                    Action::Attack(a)
                };
                act(&mut g, attack);
            }
            act(&mut g, Action::FinishAttacks);
            advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
            for (blocker, attacker) in [(theirs[0], artist), (theirs[1], mine)] {
                act(&mut g, Action::Block { blocker, attacker });
            }
            act(&mut g, Action::FinishBlocks);
            let mut drains = 0;
            let mut guard = 0;
            while g.step != Step::Main2 {
                guard += 1;
                assert!(guard < 200, "stuck at {:?}", g.pending);
                let a = match g.pending {
                    Pending::ChooseTarget(0) => {
                        drains += 1;
                        player(q)
                    }
                    Pending::Priority(_) => Action::PassPriority,
                    _ => first(&g),
                };
                act(&mut g, a);
            }
            // The Artist, and the two Bears that traded.
            assert_eq!(drains, 3, "first: {early}, {n} seats");
            assert_eq!(g.obj(theirs[0]).zone, Zone::Battlefield);
        }
    }
}

#[test]
fn what_leaves_with_it_is_seen_by_a_leaves_watcher() {
    // "Whenever Rat King or another nontoken creature you control leaves the battlefield, create a
    // 1/1 black Rat creature token." Exiled, returned to hand, shuffled into the library.
    let spells = [
        "Final Judgment",
        "Apocalypse",
        "Sunfall",
        "Ghostway",
        "Evacuation",
        "Coastal Breach",
        "River's Rebuke",
        "Warp World",
    ];
    for n in [2, 4] {
        for spell in spells {
            for early in FROM {
                let mut g = multi(n);
                let bears = [
                    (0, "Grizzly Bears"),
                    (seat(n), "Grizzly Bears"),
                    (0, "Grizzly Bears"),
                ];
                board(&mut g, 0, "Rat King, Pale Piper", &bears, early);
                wipe(&mut g, spell, 0);
                let rats = tokens(&g, 0, "Rat").len();
                assert_eq!(rats, 3, "{spell}, first: {early}, {n} seats");
            }
        }
    }
}

#[test]
fn what_is_saved_from_a_wipe_still_is() {
    // Day of Judgment, which allows regeneration.
    for n in [2, 4] {
        let q = seat(n);
        for early in FROM {
            let mut g = multi(n);
            let others = [
                (0, "Grizzly Bears"),
                (q, "Grizzly Bears"),
                (0, "Grizzly Bears"),
                (q, "Darksteel Colossus"),
                (q, "Grizzly Bears"),
            ];
            board(&mut g, 0, "Blood Artist", &others, early);
            let mine = named(&g, 0, "Grizzly Bears");
            let theirs = named(&g, q, "Grizzly Bears");
            let (shielded, armored, regenerates) = (mine[0], mine[1], theirs[0]);
            g.objects[shielded.0 as usize].shield_counters = 1;
            g.objects[regenerates.0 as usize].regen_shields = (g.turn, 1);
            let umbra = put(&mut g, 0, "Hyena Umbra");
            g.objects[umbra.0 as usize].attached_to = Some((armored, g.obj(armored).zcc));
            let asked = wipe(&mut g, "Day of Judgment", q);
            // The Artist and the one Bear that nothing saved.
            assert_eq!(asked[0], 2, "first: {early}, {n} seats");
            assert_eq!(named(&g, 0, "Grizzly Bears"), mine);
            assert_eq!(named(&g, q, "Grizzly Bears"), vec![regenerates]);
            assert_eq!(named(&g, q, "Darksteel Colossus").len(), 1);
            assert_eq!(g.obj(shielded).shield_counters, 0);
            assert!(g.obj(regenerates).tapped);
            assert_eq!(g.obj(umbra).zone, Zone::Graveyard, "destroyed instead");
        }
    }
}

/// Casts seat 0's `spell` at `at`, in this order and no others, and resolves everything; every
/// other "target player" is `aim`. Returns how many of those each seat chose.
fn aimed(g: &mut Game, spell: &str, at: &[ObjId], aim: usize) -> Vec<usize> {
    supported(spell);
    let c = hand(g, 0, spell);
    let mut at: Vec<ObjId> = at.iter().rev().copied().collect();
    let mut asked = vec![0; g.n_players()];
    cast_with(g, c, |g: &Game| {
        let legal = g.legal_actions();
        let Pending::ChooseTarget(p) = g.pending else {
            return first(g);
        };
        if legal.contains(&player(aim)) {
            asked[p] += 1;
            return player(aim);
        }
        match at.pop() {
            Some(x) => Action::Target(Target::Object(x)),
            None => Action::No,
        }
    });
    assert!(at.is_empty(), "{spell}: {at:?} not chosen");
    asked
}

#[test]
fn a_blood_artist_sees_the_other_targets_destroyed_with_it() {
    // "Destroy six target creatures." "Destroy up to three target creatures."
    for n in [2, 4] {
        let q = seat(n);
        for (spell, k) in [("Hex", 6), ("Armaggon, Future Shark", 3)] {
            for early in FROM {
                let mut g = multi(n);
                let artist = put(&mut g, 0, "Blood Artist");
                let mut at = vec![artist];
                for i in 1..k {
                    at.push(put(&mut g, [q, 0][i % 2], "Grizzly Bears"));
                }
                if !early {
                    at.rotate_left(1);
                }
                let asked = aimed(&mut g, spell, &at, q);
                for &x in &at {
                    assert_eq!(g.obj(x).zone, Zone::Graveyard, "{spell}");
                }
                assert_eq!(asked[0], k, "{spell}, first: {early}, {n} seats");
                assert_eq!(life(&g)[q], 40 - k as i32);
            }
        }
    }
}

#[test]
fn a_rat_king_sees_the_other_targets_leave_with_it() {
    for n in [2, 4] {
        let spells = ["Step Through", "Morningtide's Light", "Semester's End"];
        for spell in spells {
            for early in FROM {
                let mut g = multi(n);
                let mut at = vec![
                    put(&mut g, 0, "Rat King, Pale Piper"),
                    put(&mut g, 0, "Grizzly Bears"),
                ];
                if !early {
                    at.reverse();
                }
                aimed(&mut g, spell, &at, 0);
                let rats = tokens(&g, 0, "Rat").len();
                assert_eq!(rats, 2, "{spell}, first: {early}, {n} seats");
                if spell == "Step Through" {
                    continue;
                }
                // Both come back at the beginning of the end step.
                advance(&mut g, |g| g.step == Step::Cleanup);
                for &x in &at {
                    assert_eq!(g.obj(x).zone, Zone::Battlefield, "{spell}, {n} seats");
                }
            }
        }
    }
}

#[test]
fn modes_and_sentences_of_their_own_arent_one_instruction() {
    // Casualties of War: "Destroy target artifact." and "Destroy target creature." are two
    // instructions, followed in the order written (CR 608.2c, 700.2). Here only which cards say it as
    // one instruction.
    let flagged = |name: &str| {
        let set = set("CMD").unwrap();
        set.defs[cid(name)].mana_ext.w4c_bugs18.leaves_at_once
    };
    for name in [
        "Casualties of War",
        "Rain of Thorns",
        "Pyrrhic Strike",
        "Return to Dust",
    ] {
        supported(name);
        assert!(!flagged(name), "{name}");
    }
    for name in [
        "Hex",
        "Decimate",
        "Reckless Spite",
        "Boom // Bust",
        "Consign to Dust",
    ] {
        supported(name);
        assert!(flagged(name), "{name}");
    }
}
