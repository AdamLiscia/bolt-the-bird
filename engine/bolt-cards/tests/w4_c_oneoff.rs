//! Cards push 4, core lane oneoff. Scripts in src/scripts/w4_c_oneoff.rs, engine pieces in
//! bolt-core/src/game/w4c_oneoff.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

use bolt_core::{LpPbWhy, Outcome, W4cOneoffAsk};

#[test]
fn every_card_is_supported() {
    for name in NAMES {
        supported(name);
    }
    // Waiting for other push 4 lanes (claims kept):
    // Unholy Annex // Ritual Chamber: [needs:token=6/6 black Demon with flying] (lane tokens)
    // Gleaming Overseer: [needs:other] a bonus for Zombie tokens you control (lane p5)
    // Caesar, Legion's Emperor: [needs:multiplayer] who each token attacks (lane addcost)
    // Immobilizing Ink: [needs:other] giving the enchanted creature an activated ability (lane p2)
    // Chamber of Manipulation: [needs:other] giving the enchanted land an activated ability (lane p2)
}

const NAMES: &[&str] = &[
    "Strict Proctor",
    "Keen Duelist",
    "Sigarda's Splendor",
    "Tiller Engine",
    "Reverse the Sands",
    "Armory Automaton",
    "Joo Dee, One of Many",
    "Biovisionary",
    "Twilight Shepherd",
    "Sidequest: Card Collection // Magicked Card",
    "Ever-Watching Threshold",
    "Learn from the Past",
    "Fire-Belly Changeling",
    "Vault 75: Middle School",
    "Necron Monolith",
    "Kelsien, the Plague",
    "Curse of Fool's Wisdom",
];

fn deck(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn payer_asked(g: &Game) -> Option<usize> {
    match (&g.pending, &g.decision) {
        (&Pending::Decide(p), Some(Decision::MayPay { .. })) => Some(p),
        _ => None,
    }
}

/// Plays on, answering everything but attacks and blocks with `f`, until `done`.
fn play(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn to_main(turn: u32) -> impl Fn(&Game) -> bool {
    move |g: &Game| {
        g.turn == turn
            && g.step == Step::Main1
            && g.items.is_empty()
            && matches!(g.pending, Pending::Priority(p) if p == g.active)
    }
}

fn to_attack(g: &mut Game) {
    play(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)), first);
}

// ---- Strict Proctor ------------------------------------------------------------------------------

/// Casts `card` from seat 0's hand; each {2} is paid by the seats in `payers`. Who was asked.
fn cast_paying(g: &mut Game, card: ObjId, payers: &[usize]) -> Vec<usize> {
    let mut asked = Vec::new();
    cast_with(g, card, |g| match payer_asked(g) {
        Some(p) => {
            asked.push(p);
            if payers.contains(&p) {
                Action::Yes
            } else {
                Action::No
            }
        }
        None => first(g),
    });
    asked
}

#[test]
fn strict_proctor_counters_an_enters_trigger_unless_paid() {
    for (payers, drawn) in [(vec![], 0), (vec![0], 1)] {
        let mut g = game2();
        put(&mut g, 1, "Strict Proctor");
        let wall = hand(&mut g, 0, "Wall of Omens");
        let library = g.players[0].library.len();
        assert_eq!(
            cast_paying(&mut g, wall, &payers),
            [0],
            "its controller is asked, once"
        );
        assert_eq!(library - g.players[0].library.len(), drawn);
        assert_eq!(g.obj(wall).zone, Zone::Battlefield);
    }
}

#[test]
fn strict_proctor_asks_each_triggers_own_controller_at_four_seats() {
    let mut g = multi(4);
    put(&mut g, 1, "Strict Proctor");
    put(&mut g, 0, "Soul Warden");
    put(&mut g, 2, "Soul Warden");
    put(&mut g, 3, "Soul Warden");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let mut asked = cast_paying(&mut g, bears, &[2]);
    asked.sort_unstable();
    assert_eq!(asked, [0, 2, 3]);
    assert_eq!(life(&g), [40, 40, 41, 40], "only seat 2 paid");
}

#[test]
fn two_strict_proctors_each_want_two() {
    let mut g = game2();
    put(&mut g, 0, "Strict Proctor");
    put(&mut g, 1, "Strict Proctor");
    let wall = hand(&mut g, 0, "Wall of Omens");
    let library = g.players[0].library.len();
    assert_eq!(cast_paying(&mut g, wall, &[0]), [0, 0]);
    assert_eq!(library - g.players[0].library.len(), 1);
    // Refusing the first counters it; the second Proctor's trigger then has nothing to counter.
    let wall = hand(&mut g, 0, "Wall of Omens");
    assert_eq!(cast_paying(&mut g, wall, &[]), [0]);
    assert_eq!(library - g.players[0].library.len(), 1);
}

#[test]
fn strict_proctor_sees_its_own_entering_and_each_doubled_trigger() {
    // It's on the battlefield as its entering makes Soul Warden trigger.
    let mut g = game2();
    put(&mut g, 0, "Soul Warden");
    let proctor = hand(&mut g, 0, "Strict Proctor");
    assert_eq!(cast_paying(&mut g, proctor, &[]), [0]);
    assert_eq!(life(&g)[0], 40);
    // Panharmonicon's second trigger is an ability of its own.
    put(&mut g, 0, "Panharmonicon");
    let wall = hand(&mut g, 0, "Wall of Omens");
    let library = g.players[0].library.len();
    let mut yes = true;
    let mut asked = 0;
    cast_with(&mut g, wall, |g| {
        if payer_asked(g).is_none() {
            return first(g);
        }
        asked += 1;
        if std::mem::take(&mut yes) {
            Action::Yes
        } else {
            Action::No
        }
    });
    assert_eq!(asked, 4, "two draws, two Soul Warden triggers");
    let gained = life(&g)[0] - 40;
    let drawn = (library - g.players[0].library.len()) as i32;
    assert_eq!(gained + drawn, 1, "the one paid for");
}

#[test]
fn strict_proctor_leaves_other_triggers_alone() {
    let mut g = game2();
    put(&mut g, 1, "Strict Proctor");
    put(&mut g, 0, "Psychosis Crawler");
    let c = hand(&mut g, 0, "Divination");
    assert!(cast_paying(&mut g, c, &[]).is_empty());
    assert_eq!(life(&g), [40, 38], "two draws");
    // A Saga's chapter is caused by its lore counter (CR 714.2b).
    let ring = put(&mut g, 1, "Sol Ring");
    let saga = hand(&mut g, 0, "Binding the Old Gods");
    act(&mut g, Action::Cast(saga));
    run(&mut g, |g| {
        assert_eq!(payer_asked(g), None);
        pick(vec![Target::Object(ring)])(g)
    });
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    // "You may pay {2}" of another card is still its own question.
    put(&mut g, 0, "Dawn of Hope");
    let library = g.players[0].library.len();
    put(&mut g, 0, "Soul Warden");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let asked = cast_paying(&mut g, bears, &[0]);
    assert_eq!(asked, [0, 0], "Proctor's, then Dawn of Hope's");
    assert_eq!(library - g.players[0].library.len(), 1);
}

#[test]
fn strict_proctor_counters_enters_tapped_and_modal_triggers() {
    let mut g = game2();
    put(&mut g, 1, "Strict Proctor");
    put(&mut g, 0, "Amulet of Vigor");
    put(&mut g, 0, "Tiller Engine");
    let land = hand(&mut g, 0, "Tranquil Cove");
    act(&mut g, Action::PlayLand(land));
    let mut asked = 0;
    run(&mut g, |g| {
        asked += payer_asked(g).is_some() as usize;
        no_or_first(g)
    });
    assert_eq!(asked, 3, "the Cove's life, the Amulet, the Engine");
    assert!(g.obj(land).tapped, "nothing untapped it");
    assert_eq!(life(&g)[0], 40);
}

/// A clone's copied "when this enters" triggers once the copy is chosen: cast (Phantasmal Image) and
/// put onto the battlefield (Synth Infiltrator, lane C's copies).
#[test]
fn strict_proctor_counters_a_clones_copied_enters_trigger() {
    for reanimated in [false, true] {
        for pays in [false, true] {
            let mut g = game2();
            put(&mut g, 1, "Strict Proctor");
            let wall = put(&mut g, 0, "Wall of Omens");
            let (clone, spell) = if reanimated {
                let c = graveyard(&mut g, 0, "Synth Infiltrator");
                (c, hand(&mut g, 0, "Reanimate"))
            } else {
                let c = hand(&mut g, 0, "Phantasmal Image");
                (c, c)
            };
            let library = g.players[0].library.len();
            let mut asked = 0;
            cast_with(&mut g, spell, |g| {
                if payer_asked(g).is_some() {
                    asked += 1;
                    return if pays { Action::Yes } else { Action::No };
                }
                match g.decision {
                    Some(Decision::EnterAsCopy { .. }) => Action::Pick(wall),
                    _ => pick(vec![Target::Object(clone)])(g),
                }
            });
            assert_eq!(g.def_of(clone).name, "Wall of Omens");
            assert_eq!(asked, 1, "reanimated: {reanimated}");
            assert_eq!(library - g.players[0].library.len(), pays as usize);
        }
    }
}

#[test]
fn strict_proctor_counters_without_asking_who_cannot_pay() {
    let mut g = multi(4);
    put(&mut g, 0, "Strict Proctor");
    put(&mut g, 2, "Soul Warden");
    for x in g.permanents(2).collect::<Vec<_>>() {
        g.objects[x.0 as usize].tapped = true;
    }
    let bears = hand(&mut g, 0, "Grizzly Bears");
    assert!(cast_paying(&mut g, bears, &[2]).is_empty());
    assert_eq!(life(&g)[2], 40);
}

// ---- the other cards -----------------------------------------------------------------------------

#[test]
fn keen_duelist_trades_top_cards_with_a_chosen_opponent() {
    for (n, foe) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        put(&mut g, 0, "Keen Duelist");
        let again = 3 + n as u32;
        play(&mut g, to_main(again - 1), first);
        // The last player before seat 0 has drawn: these stay on top until seat 0's upkeep.
        let mine = deck(&mut g, 0, "Shivan Dragon");
        let theirs = deck(&mut g, foe, "Lightning Bolt");
        play(&mut g, to_main(again), pick(vec![Target::Player(foe)]));
        let mut want = vec![40; n];
        (want[0], want[foe]) = (39, 34);
        assert_eq!(life(&g), want);
        assert_eq!((g.obj(mine).zone, g.obj(theirs).zone), (Zone::Hand, Zone::Hand));
    }
}

#[test]
fn sigardas_splendor_draws_while_your_life_has_not_dropped() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Sigarda's Splendor");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g)[0], 40, "it doesn't see itself cast");
    // Seat 0's library changes only by its draw step and the Splendor. (turn, life then, cards)
    for (turn, now, cards) in [(5, 40, 2), (7, 39, 1), (9, 39, 2), (11, 50, 2), (13, 49, 1)] {
        play(&mut g, to_main(turn - 1), first);
        g.players[0].life = now;
        let library = g.players[0].library.len();
        play(&mut g, to_main(turn), first);
        assert_eq!(library - g.players[0].library.len(), cards, "turn {turn}");
    }
    let white = hand(&mut g, 0, "Soul Warden");
    cast_with(&mut g, white, first);
    let blue = hand(&mut g, 0, "Divination");
    cast_with(&mut g, blue, first);
    assert_eq!(life(&g)[0], 50, "one white spell");
}

#[test]
fn tiller_engine_untaps_the_land_or_taps_something() {
    for (n, foe) in [(2, 1), (4, 2)] {
        for mode in [0, 1] {
            let mut g = multi(n);
            put(&mut g, 0, "Tiller Engine");
            let ring = put(&mut g, foe, "Sol Ring");
            let land = hand(&mut g, 0, "Tranquil Cove");
            act(&mut g, Action::PlayLand(land));
            run(&mut g, |g| {
                let l = g.legal_actions();
                if l.contains(&Action::Mode(mode)) {
                    Action::Mode(mode)
                } else {
                    pick(vec![Target::Object(ring)])(g)
                }
            });
            assert_eq!(g.obj(land).tapped, mode == 1);
            assert_eq!(g.obj(ring).tapped, mode == 1);
        }
    }
    // A land that enters untapped, and an opponent's tapped land, don't matter.
    let mut g = game2();
    put(&mut g, 1, "Tiller Engine");
    let land = hand(&mut g, 0, "Tranquil Cove");
    act(&mut g, Action::PlayLand(land));
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    let mut g = game2();
    put(&mut g, 0, "Tiller Engine");
    let land = hand(&mut g, 0, "Plains");
    act(&mut g, Action::PlayLand(land));
    assert!(g.items.is_empty());
}

/// Casts Reverse the Sands: each question's (receiver, whose totals are offered), answered by `f`.
fn sands(g: &mut Game, f: impl Fn(usize) -> usize) -> Vec<(usize, Vec<usize>)> {
    let c = hand(g, 0, "Reverse the Sands");
    let mut seen = Vec::new();
    cast_with(g, c, |g| {
        let Some(Decision::LpPbAsk { player, why, .. }) = g.decision else {
            panic!("asked {:?}", g.decision);
        };
        let LpPbWhy::W4cOneoffPick(W4cOneoffAsk::LifeTotalFor { receiver }) = why else {
            panic!("asked {why:?}");
        };
        assert_eq!((player, g.pending), (0, Pending::Decide(0)));
        let offered: Vec<usize> = g
            .legal_actions()
            .into_iter()
            .map(|a| match a {
                Action::ChoosePlayer(q) => q,
                a => panic!("offered {a:?}"),
            })
            .collect();
        seen.push((receiver, offered));
        Action::ChoosePlayer(f(receiver))
    });
    seen
}

fn set_life(g: &mut Game, life: &[i32]) {
    for (p, &n) in life.iter().enumerate() {
        g.players[p].life = n;
    }
}

#[test]
fn reverse_the_sands_offers_each_total_until_it_is_given() {
    let mut g = multi(4);
    set_life(&mut g, &[40, 10, 10, 25]);
    let seen = sands(&mut g, |r| [1, 0, 3, 9][r]);
    // Seats 1 and 2 have the same total, so it's offered once; the last player gets what's left.
    let want = vec![(0, vec![0, 1, 3]), (1, vec![0, 2, 3]), (2, vec![2, 3])];
    assert_eq!(seen, want);
    assert_eq!(life(&g), [10, 40, 25, 10]);
    // Giving everyone their own changes nothing ("any number of players").
    let mut g = multi(4);
    set_life(&mut g, &[7, 8, 9, 10]);
    sands(&mut g, |r| r);
    assert_eq!(life(&g), [7, 8, 9, 10]);
    // Two players: one question.
    let mut g = game2();
    set_life(&mut g, &[3, 30]);
    assert_eq!(sands(&mut g, |_| 1), [(0, vec![0, 1])]);
    assert_eq!(life(&g), [30, 3]);
    // Equal totals everywhere: nothing to ask.
    let mut g = multi(4);
    assert_eq!(sands(&mut g, |_| 0), []);
    assert_eq!(life(&g), [40; 4]);
}

#[test]
fn reverse_the_sands_gives_no_higher_total_to_who_cannot_gain_life() {
    // CR 119.7: with "players can't gain life" nobody can be given more, so all stay as they are.
    let mut g = game2();
    put(&mut g, 1, "Havoc Festival");
    set_life(&mut g, &[3, 30]);
    assert_eq!(sands(&mut g, |_| 1), []);
    assert_eq!(life(&g), [3, 30]);
}

#[test]
fn armory_automaton_takes_any_equipment_it_targets() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let mine = put(&mut g, 0, "Bonesplitter");
    let theirs = put(&mut g, 1, "Loxodon Warhammer");
    g.objects[theirs.0 as usize].attached_to = Some((bears, g.obj(bears).zcc));
    let c = hand(&mut g, 0, "Armory Automaton");
    let mut offered = Vec::new();
    cast_with(&mut g, c, |g| {
        let l = object_targets(g);
        match l.first() {
            Some(&x) => {
                offered.push(l.len());
                Action::Target(Target::Object(x))
            }
            None => yes_or_first(g),
        }
    });
    assert_eq!(offered, [2, 1]);
    for x in [mine, theirs] {
        assert_eq!(g.obj(x).attached_to.map(|e| e.0), Some(c));
    }
    assert_eq!(g.obj(theirs).controller, 1, "control doesn't change");
    assert_eq!((g.power(c), g.power(bears)), (7, 2));
}

#[test]
fn armory_automaton_attacks_and_may_decline_at_four_seats() {
    for yes in [false, true] {
        let mut g = multi(4);
        let c = put(&mut g, 0, "Armory Automaton");
        let axe = put(&mut g, 3, "Bonesplitter");
        to_attack(&mut g);
        act(&mut g, Action::AttackPlayer(c, 2));
        act(&mut g, Action::FinishAttacks);
        run(&mut g, |g| match object_targets(g).first() {
            Some(&x) => Action::Target(Target::Object(x)),
            None if yes => yes_or_first(g),
            None => no_or_first(g),
        });
        assert_eq!(g.obj(axe).attached_to.map(|e| e.0), yes.then_some(c));
    }
}

#[test]
fn joo_dee_copies_herself_then_sacrifices_an_artifact_or_creature() {
    let mut g = game2();
    let joo = put(&mut g, 0, "Joo Dee, One of Many");
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Sol Ring");
    let activate = Action::Activate(joo, 0);
    act(&mut g, activate);
    let mut offered = Vec::new();
    run(&mut g, |g| {
        if let Some(Decision::SacrificeOneOf { cards }) = &g.decision {
            offered = cards.clone();
            return Action::Pick(joo);
        }
        first(g)
    });
    let copies = tokens(&g, 0, "Joo Dee, One of Many");
    assert_eq!(copies.len(), 1);
    assert!(offered.contains(&joo) && offered.contains(&ring) && offered.contains(&copies[0]));
    assert!(!offered.contains(&theirs) && offered.len() == 3);
    assert_eq!(g.obj(joo).zone, Zone::Graveyard);
    // Only as a sorcery.
    let mut g = game2();
    let joo = put(&mut g, 1, "Joo Dee, One of Many");
    act(&mut g, Action::PassPriority);
    assert!(!g.legal_actions().contains(&Action::Activate(joo, 0)));
}

#[test]
fn biovisionary_wins_with_four_at_any_end_step() {
    for (n, mine) in [(2, 3), (2, 4), (4, 4)] {
        let mut g = multi(n);
        for _ in 0..mine {
            put(&mut g, 0, "Biovisionary");
        }
        put(&mut g, 1, "Biovisionary"); // not yours
        play(&mut g, |g| g.is_over() || g.turn == 4, first);
        assert_eq!(g.result, (mine == 4).then_some(Outcome::Winner(0)));
    }
    // An opponent's end step too; the "if" is checked again as it resolves (CR 603.4).
    let mut g = game2();
    for _ in 0..4 {
        put(&mut g, 1, "Biovisionary");
    }
    play(&mut g, |g| g.step == Step::End && !g.items.is_empty(), first);
    let one = named(&g, 1, "Biovisionary")[0];
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    run(&mut g, pick(vec![Target::Object(one)]));
    assert!(!g.is_over());
}

#[test]
fn twilight_shepherd_returns_what_died_this_turn_and_persists() {
    let mut g = game_with(2, 9);
    let old = graveyard(&mut g, 0, "Divination");
    let (mine, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    for x in [mine, theirs] {
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![Target::Object(x)]));
    }
    let shepherd = hand(&mut g, 0, "Twilight Shepherd");
    cast_with(&mut g, shepherd, first);
    assert_eq!(g.obj(mine).zone, Zone::Hand);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(old).zone, Zone::Graveyard);
    assert_eq!(named_in_graveyard(&g, 0, "Murder"), 2, "not from the battlefield");
    let murder = hand(&mut g, 0, "Murder");
    cast_with(&mut g, murder, pick(vec![Target::Object(shepherd)]));
    let back = named(&g, 0, "Twilight Shepherd");
    assert_eq!(back.len(), 1);
    assert_eq!((g.obj(back[0]).counters, g.power(back[0])), (-1, 4));
}

fn named_in_graveyard(g: &Game, p: usize, name: &str) -> usize {
    let cards = &g.players[p].graveyard;
    cards.iter().filter(|&&c| g.def_of(c).name == name).count()
}

#[test]
fn sidequest_card_collection_transforms_with_eight_cards_in_the_graveyard() {
    for (extra, turns) in [(5, false), (6, true)] {
        let mut g = game2();
        let bears = put(&mut g, 0, "Grizzly Bears");
        for _ in 0..extra {
            graveyard(&mut g, 0, "Plains");
        }
        let c = hand(&mut g, 0, "Sidequest: Card Collection // Magicked Card");
        let library = g.players[0].library.len();
        cast_with(&mut g, c, first);
        assert_eq!(library - g.players[0].library.len(), 3);
        assert_eq!(g.players[0].graveyard.len(), extra + 2);
        play(&mut g, |g| g.turn == 4, first);
        assert_eq!(g.def_of(c).name == "Magicked Card", turns);
        if turns {
            play(&mut g, to_main(5), first);
            assert!(!g.types_of(c).creature);
            let crew = g
                .legal_actions()
                .into_iter()
                .find(|a| matches!(*a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if x == c));
            act(&mut g, crew.expect("crew 1"));
            settle(&mut g);
            assert!(g.types_of(c).creature && g.obj(bears).tapped);
            assert_eq!((g.power(c), g.toughness(c)), (4, 4));
            assert!(g.keywords(c).has(Keywords::FLYING));
        }
    }
}

#[test]
fn ever_watching_threshold_draws_once_when_you_are_attacked() {
    // Seat 0 attacks; seat 2 has the Threshold. (what each of two creatures attacks, cards drawn)
    for (at, cards) in [([2, 2], 1), ([1, 2], 1), ([1, 3], 0)] {
        let mut g = multi(4);
        put(&mut g, 2, "Ever-Watching Threshold");
        let a = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears")];
        to_attack(&mut g);
        for (x, q) in a.into_iter().zip(at) {
            act(&mut g, Action::AttackPlayer(x, q));
        }
        let library = g.players[2].library.len();
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        assert_eq!(library - g.players[2].library.len(), cards, "{at:?}");
    }
    // Your planeswalker, at two and four seats; your own attack doesn't count.
    for n in [2, 4] {
        let foe = n / 2;
        let mut g = multi(n);
        put(&mut g, foe, "Ever-Watching Threshold");
        put(&mut g, 0, "Ever-Watching Threshold");
        let walker = put(&mut g, foe, "Jace Beleren");
        let bears = put(&mut g, 0, "Grizzly Bears");
        to_attack(&mut g);
        act(&mut g, Action::AttackPlaneswalker(bears, walker));
        let library: Vec<usize> = (0..n).map(|p| g.players[p].library.len()).collect();
        act(&mut g, Action::FinishAttacks);
        settle(&mut g);
        let drew: Vec<usize> = (0..n).map(|p| library[p] - g.players[p].library.len()).collect();
        let mut want = vec![0; n];
        want[foe] = 1;
        assert_eq!(drew, want);
    }
}

#[test]
fn learn_from_the_past_shuffles_the_chosen_graveyard_away() {
    for (n, foe) in [(2, 1), (4, 2), (4, 0)] {
        let mut g = multi(n);
        let cards: Vec<ObjId> = (0..n).map(|p| graveyard(&mut g, p, "Divination")).collect();
        let c = hand(&mut g, 0, "Learn from the Past");
        let total = |g: &Game| g.players[0].library.len() + g.players[0].hand.len();
        let before = total(&g);
        cast_with(&mut g, c, pick(vec![Target::Player(foe)]));
        for p in 0..n {
            assert_eq!(g.players[p].graveyard.contains(&cards[p]), p != foe, "seat {p}");
        }
        assert_eq!(g.obj(c).zone, Zone::Graveyard, "it was still on the stack");
        // The spell left the hand; its own graveyard's card joined the library.
        assert_eq!(total(&g), before - 1 + (foe == 0) as usize);
        assert_eq!(g.draws_this_turn[0], 1);
    }
}

#[test]
fn fire_belly_changeling_pumps_twice_each_turn() {
    let mut g = game2();
    let c = put(&mut g, 0, "Fire-Belly Changeling");
    let other = put(&mut g, 0, "Fire-Belly Changeling");
    assert!(g.has_subtype(c, "Goblin"));
    let can = |g: &Game, x: ObjId| g.legal_actions().contains(&Action::Activate(x, 0));
    // Counted as it's activated, not as it resolves.
    for _ in 0..2 {
        assert!(can(&g, c));
        act(&mut g, Action::Activate(c, 0));
    }
    assert!(!can(&g, c) && can(&g, other));
    settle(&mut g);
    assert_eq!(g.power(c), 3);
    assert!(!can(&g, c));
    play(&mut g, to_main(5), first);
    assert!(can(&g, c));
    assert_eq!(g.power(c), 1);
}

#[test]
fn vault_75_exiles_the_big_and_grows_the_rest() {
    let mut g = game2();
    let big = [put(&mut g, 0, "Shivan Dragon"), put(&mut g, 1, "Shivan Dragon")];
    let (small, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Vault 75: Middle School");
    cast_with(&mut g, c, first);
    for x in big {
        assert_eq!(g.obj(x).zone, Zone::Exile);
    }
    play(&mut g, to_main(5), first);
    assert_eq!((g.power(small), g.power(theirs)), (3, 2));
    play(&mut g, to_main(7), first);
    assert_eq!((g.power(small), g.power(theirs)), (4, 2));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn necron_monolith_makes_a_warrior_for_each_creature_card_milled() {
    let mut g = multi(4);
    let ship = put(&mut g, 0, "Necron Monolith");
    for _ in 0..2 {
        put(&mut g, 0, "Grizzly Bears");
    }
    graveyard(&mut g, 0, "Grizzly Bears"); // not milled this way
    for name in ["Grizzly Bears", "Divination", "Soul Warden"] {
        deck(&mut g, 0, name);
    }
    let crew = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(x, _) | Action::ActivateWith(x, _, _) if x == ship));
    act(&mut g, crew.expect("crew 4"));
    settle(&mut g);
    to_attack(&mut g);
    act(&mut g, Action::AttackPlayer(ship, 2));
    act(&mut g, Action::FinishAttacks);
    settle(&mut g);
    assert_eq!(g.players[0].graveyard.len(), 4);
    assert_eq!(tokens(&g, 0, "Necron Warrior").len(), 2);
}

#[test]
fn kelsien_grows_when_the_creature_he_hit_dies_this_turn() {
    for (n, foe) in [(2, 1), (4, 2)] {
        let mut g = multi(n);
        let k = put(&mut g, 0, "Kelsien, the Plague");
        let second = put(&mut g, 0, "Grizzly Bears"); // yours: not a target
        let w = put(&mut g, foe, "Soul Warden");
        let bears = put(&mut g, foe, "Grizzly Bears");
        let before = (g.power(k), g.toughness(k));
        act(&mut g, Action::Activate(k, 0));
        let offered = object_targets(&g);
        assert!(offered.contains(&w) && offered.contains(&bears) && !offered.contains(&second));
        run(&mut g, pick(vec![Target::Object(w)]));
        assert_eq!(g.obj(w).zone, Zone::Graveyard);
        assert_eq!((g.power(k), g.toughness(k)), (before.0 + 1, before.1 + 1));
        // Another creature's death gives nothing.
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![Target::Object(bears)]));
        assert_eq!(g.power(k), before.0 + 1);
    }
}

#[test]
fn curse_of_fools_wisdom_drains_the_enchanted_players_draws() {
    for (n, foe) in [(2, 1), (4, 2)] {
        // Cast from exile for {3}{B} as it's discarded (madness), on `foe`.
        let mut g = multi(n);
        let curse = hand(&mut g, 0, "Curse of Fool's Wisdom");
        let thrill = hand(&mut g, 0, "Thrill of Possibility");
        act(&mut g, Action::CastWith(thrill, curse));
        assert_eq!(g.obj(curse).zone, Zone::Exile);
        play(&mut g, |g| matches!(g.pending, Pending::FreeCast(_)), first);
        act(&mut g, Action::CastAlternative(curse));
        run(&mut g, pick(vec![Target::Player(foe)]));
        assert_eq!(g.obj(curse).enchanted_player, Some(foe));
        assert_eq!(life(&g), vec![40; n], "seat 0's own draws don't count");
        // Its draw step.
        play(&mut g, to_main(3 + foe as u32), first);
        let mut want = vec![40; n];
        (want[0], want[foe]) = (42, 38);
        assert_eq!(life(&g), want);
    }
}

// ---- cards that were here before -----------------------------------------------------------------

/// One existing card at each of the lane's hooks, in games without the lane's cards.
#[test]
fn other_cards_do_what_they_did() {
    // Entering, going on the stack, and "may pay" (zone_triggers, put_triggers_on_stack, push_item,
    // decide).
    for pays in [false, true] {
        let mut g = game2();
        put(&mut g, 0, "Soul Warden");
        put(&mut g, 0, "Dawn of Hope");
        let wall = hand(&mut g, 0, "Wall of Omens");
        let library = g.players[0].library.len();
        let asked = cast_paying(&mut g, wall, if pays { &[0] } else { &[] });
        assert_eq!(asked, [0], "Dawn of Hope");
        assert_eq!(library - g.players[0].library.len(), 1 + pays as usize);
        assert_eq!(life(&g)[0], 41);
        assert!(!g.w4c_oneoff.on && !g.w4c_oneoff.proctor);
    }
    // Entering tapped.
    let mut g = game2();
    put(&mut g, 0, "Amulet of Vigor");
    let land = hand(&mut g, 0, "Tranquil Cove");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert!(!g.obj(land).tapped);
    assert_eq!(life(&g)[0], 41);
    // Drawing.
    let mut g = multi(4);
    put(&mut g, 0, "Psychosis Crawler");
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), [40, 38, 38, 38]);
    // Attacking.
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let sword = put(&mut g, 0, "Sword of the Animist");
    g.objects[sword.0 as usize].attached_to = Some((bears, g.obj(bears).zcc));
    to_attack(&mut g);
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    assert_eq!(g.items.len(), 1);
    assert!(!g.w4c_oneoff.on);
    // Activating as often as the mana allows.
    let mut g = game2();
    let dragon = put(&mut g, 0, "Shivan Dragon");
    for _ in 0..4 {
        act(&mut g, Action::Activate(dragon, 0));
        settle(&mut g);
    }
    assert_eq!(g.power(dragon), 9);
}

/// Strict Proctor's two hooks that are a block, not one line (the top of `decide`, the end of
/// `put_triggers_on_stack`), without a Proctor: questions and stack order are the usual ones.
#[test]
fn without_a_proctor_triggers_and_payments_go_as_before() {
    let mut g = multi(4);
    put(&mut g, 2, "Soul Warden");
    put(&mut g, 0, "Dawn of Hope");
    put(&mut g, 0, "Soul Warden");
    let wall = hand(&mut g, 0, "Wall of Omens");
    act(&mut g, Action::Cast(wall));
    while g.obj(wall).zone == Zone::Stack {
        act(&mut g, Action::PassPriority);
    }
    // The active player's two triggers, then seat 2's above them (CR 603.3b), and nothing else.
    let who: Vec<usize> = g.items.iter().map(|i| i.controller).collect();
    assert_eq!(who, [0, 0, 2]);
    assert_eq!(g.pending, Pending::Priority(0));
    let mut asked = Vec::new();
    let library = g.players[0].library.len();
    run(&mut g, |g| {
        asked.push(payer_asked(g));
        assert_eq!(g.legal_actions(), [Action::Yes, Action::No]);
        Action::No
    });
    assert_eq!(asked, [Some(0)], "Dawn of Hope's own {2}, once");
    assert_eq!(library - g.players[0].library.len(), 1, "the Wall's card only");
    assert_eq!(life(&g), [41, 40, 41, 40]);
    assert!(!g.w4c_oneoff.on && !g.w4c_oneoff.proctor);
    // A triggered ability that asks for a target on its way to the stack.
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let saga = hand(&mut g, 0, "Binding the Old Gods");
    cast_with(&mut g, saga, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert!(!g.w4c_oneoff.proctor);
}
