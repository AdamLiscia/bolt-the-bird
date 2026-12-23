//! Push 4 core, lane votes: `Game::determinize` guesses the other players' secret choices, uniformly among
//! those they could have made, so a search doesn't know them (bolt-core/src/game/w4c_votes.rs). The viewer's
//! own choice and revealed ones stay.
//! Helpers copied from mp_md.rs.
#![allow(dead_code, clippy::needless_range_loop, clippy::type_complexity)]

mod common;

use bolt_cards::set;
use bolt_core::{
    Action, CommanderOptions, Event, Game, ObjId, Pending, PlayerId, SecretChoice, Step, Target, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool (99 Plains each) with `seats` players, at seat 0's first main
/// phase on turn 3; every seat has five of each basic.
fn table(seats: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let names = [
        "Bello, Bard of the Brambles",
        "Ms. Bumbleflower",
        "Glarb, Calamity's Augur",
        "Kaalia of the Vast",
    ];
    let cmds: Vec<usize> = names[..seats].iter().map(|n| cid(n)).collect();
    let mut g = if seats == 2 {
        Game::new_commander(
            set("CMD").unwrap().defs.clone(),
            [&plains, &plains],
            [cmds[0], cmds[1]],
            7,
            0,
        )
    } else {
        let decks: Vec<&[usize]> = vec![&plains; seats];
        let cm: Vec<&[usize]> = cmds.iter().map(std::slice::from_ref).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; bolt_core::game::MAX_SEATS],
        };
        Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cm, options, 7, 0)
    };
    g.auto_pass = false;
    for p in 0..seats {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 || !matches!(g.pending, Pending::Priority(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => g.legal_actions()[0],
        };
        act(&mut g, a);
    }
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn life(g: &Game) -> Vec<i32> {
    g.players.iter().map(|p| p.life).collect()
}

fn revealed(events: &[Event]) -> Vec<(PlayerId, SecretChoice)> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::SecretChoiceRevealed { player, choice, .. } => Some((player, choice)),
            _ => None,
        })
        .collect()
}

// ---- this lane's helpers ----

const SEEDS: u64 = 400;

/// Seat 0 casts `card`, and `votes` are made, in the order they are asked. The next player is asked now.
fn voting(g: &mut Game, card: &str, votes: &[(PlayerId, Action)]) {
    let c = hand(g, 0, card);
    act(g, Action::Cast(c));
    for &(p, a) in votes {
        to_question(g);
        assert_eq!(g.pending, Pending::Decide(p), "{card}: {:?}", g.decision);
        act(g, a);
    }
    to_question(g);
}

/// Passes, and targets seat `far` where a target is asked for, until a player has to choose.
fn to_question(g: &mut Game) {
    for _ in 0..100 {
        let a = match g.pending {
            Pending::Decide(_) => return,
            Pending::ChooseTarget(_) => Action::Target(Target::Player(far(g))),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    panic!("nobody is asked: {:?}", g.pending);
}

/// The last opponent: seat 1 of 2, seat 2 of 4.
fn far(g: &Game) -> usize {
    g.n_players() / 2
}

/// Every choice made so far in the open vote.
fn choices(g: &Game) -> Vec<(PlayerId, SecretChoice)> {
    g.mpmd.vote.as_ref().expect("an open vote").choices.clone()
}

fn guessed(g: &Game, viewer: PlayerId, seed: u64) -> Game {
    let mut d = g.clone();
    d.determinize(viewer, seed);
    d
}

/// The rest of the vote (its first legal answer each), until every vote is revealed: all of them.
fn finish(g: &mut Game) -> Vec<(PlayerId, SecretChoice)> {
    for _ in 0..100 {
        let a = match g.pending {
            Pending::Decide(_) => g.legal_actions()[0],
            _ => panic!("the vote isn't over: {:?}", g.pending),
        };
        let r = revealed(&act(g, a));
        if !r.is_empty() {
            return r;
        }
    }
    panic!("never revealed");
}

/// Over many seeds, for each viewer: their own choice in `made` (one each, in order) and nothing else about
/// it changes; each other player's is every one of `could` sometimes, about equally often, and nothing else.
/// What's counted is what is guessed: `counted` says what the card did with the revealed choices.
fn check(
    g: &Game,
    made: &[(PlayerId, SecretChoice)],
    could: &dyn Fn(PlayerId) -> Vec<SecretChoice>,
    counted: &dyn Fn(&Game, &[(PlayerId, SecretChoice)]),
) {
    assert_eq!(choices(g), made);
    for viewer in 0..g.n_players() {
        let mut seen: Vec<Vec<SecretChoice>> = vec![Vec::new(); made.len()];
        for seed in 0..SEEDS {
            let mut d = guessed(g, viewer, seed);
            assert_eq!((d.pending, d.legal_actions()), (g.pending, g.legal_actions()));
            let now = choices(&d);
            assert_eq!(now.len(), made.len());
            for (k, &(p, c)) in now.iter().enumerate() {
                assert_eq!(p, made[k].0);
                assert!(could(p).contains(&c), "seat {p} can't choose {c:?}");
                if p == viewer {
                    assert_eq!(c, made[k].1, "seat {viewer} knows its own");
                }
                seen[k].push(c);
            }
            let all = finish(&mut d);
            assert_eq!(all[..now.len()], now, "what's revealed is what was guessed");
            counted(&d, &all);
        }
        for (k, &(p, _)) in made.iter().enumerate() {
            let options = could(p);
            if p == viewer || options.len() > 10 {
                continue;
            }
            for o in &options {
                let n = seen[k].iter().filter(|c| *c == o).count();
                let fair = SEEDS as usize / options.len();
                assert!(
                    n > fair / 2 && n < fair * 2,
                    "seat {p}, {o:?}: {n} of {SEEDS}, {} options",
                    options.len()
                );
            }
        }
    }
}

fn player(q: PlayerId) -> SecretChoice {
    SecretChoice::Player(q)
}

/// Whose hidden cards are where, by definition.
fn cards(g: &Game) -> Vec<usize> {
    let zones = g.players.iter().flat_map(|p| p.hand.iter().chain(&p.library));
    zones.map(|&c| g.obj(c).def).collect()
}

/// Different cards on top of each library, so a redeal shows.
fn mixed(n: usize) -> Game {
    let mut g = table(n);
    for p in 0..n {
        for name in [
            "Grizzly Bears",
            "Opt",
            "Murder",
            "Lightning Bolt",
            "Forest",
            "Swamp",
        ] {
            g.add_card(p, cid(name), Zone::Library);
        }
    }
    g
}

// ---- votes and secret choices ----

/// Círdan: "each player secretly votes for a player". All but the last have voted for seat 0.
#[test]
fn cirdans_votes_are_guessed() {
    for n in [2, 4] {
        let mut g = table(n);
        let votes: Vec<_> = (0..n - 1).map(|q| (q, Action::ChoosePlayer(0))).collect();
        voting(&mut g, "Círdan the Shipwright", &votes);
        let made: Vec<_> = (0..n - 1).map(|q| (q, player(0))).collect();
        let hands: Vec<usize> = g.players.iter().map(|p| p.hand.len()).collect();
        let counted = |d: &Game, all: &[(PlayerId, SecretChoice)]| {
            for q in 0..n {
                let got = all.iter().filter(|v| v.1 == player(q)).count();
                assert_eq!(d.players[q].hand.len(), hands[q] + got, "a card for each vote");
            }
        };
        check(&g, &made, &|_| (0..n).map(player).collect(), &counted);
    }
}

/// Truth or Consequences: "You draw cards equal to the number of truth votes." Seat 0 has voted for truth,
/// the others but the last for consequences.
#[test]
fn truth_or_consequences_votes_are_guessed() {
    for n in [2, 4] {
        let mut g = table(n);
        let votes: Vec<_> = (0..n - 1).map(|q| (q, Action::Mode((q > 0) as u8))).collect();
        voting(&mut g, "Truth or Consequences", &votes);
        let (held, lives) = (g.players[0].hand.len(), life(&g).iter().sum::<i32>());
        for viewer in 0..n {
            let mut seen = vec![0; n + 1];
            for seed in 0..SEEDS {
                let mut d = guessed(&g, viewer, seed);
                assert_eq!(d.legal_actions(), [Action::Mode(0), Action::Mode(1)]);
                act(&mut d, Action::Mode(0)); // the last vote: truth
                let truth = d.players[0].hand.len() - held;
                let consequences = (lives - life(&d).iter().sum::<i32>()) / 3;
                assert_eq!(truth + consequences as usize, n, "every vote is counted once");
                seen[truth] += 1;
            }
            // The last vote and the viewer's own are certain; every other one is a coin.
            let own = (viewer == 0) as usize;
            let coins = (0..n - 1).filter(|q| *q != viewer).count();
            let (least, most) = (1 + own, 1 + own + coins);
            for (truth, k) in seen.iter().enumerate() {
                assert_eq!(
                    *k > 0,
                    (least..=most).contains(&truth),
                    "viewer {viewer}: {seen:?}"
                );
            }
            if coins == 1 {
                assert!(seen[least] > 40 && seen[most] > 40, "{seen:?}");
            }
        }
    }
}

/// Wheel of Misfortune: any number up to one above the highest life total. Seat 0 chose 3, the others 0.
#[test]
fn wheel_of_misfortunes_numbers_are_guessed() {
    for n in [2, 4] {
        let mut g = table(n);
        let mut votes = vec![(0, Action::Amount(3))];
        votes.extend((1..n - 1).map(|q| (q, Action::Amount(0))));
        voting(&mut g, "Wheel of Misfortune", &votes);
        let made: Vec<_> = (0..n - 1)
            .map(|q| (q, SecretChoice::Number(if q == 0 { 3 } else { 0 })))
            .collect();
        let before = life(&g);
        let counted = |d: &Game, all: &[(PlayerId, SecretChoice)]| {
            let number = |c: SecretChoice| match c {
                SecretChoice::Number(k) => k as i32,
                c => panic!("{c:?}"),
            };
            let top = all.iter().map(|v| number(v.1)).max().unwrap();
            for &(q, c) in all {
                let hit = if number(c) == top { top } else { 0 };
                assert_eq!(
                    d.players[q].life,
                    before[q] - hit,
                    "the highest is dealt that much"
                );
            }
        };
        let could = |_: PlayerId| -> Vec<SecretChoice> { (0..=41).map(SecretChoice::Number).collect() };
        check(&g, &made, &could, &counted);
        let last = |seed| choices(&guessed(&g, n - 1, seed))[0].1;
        let mut all: Vec<_> = (0..SEEDS).map(|s| format!("{:?}", last(s))).collect();
        all.sort();
        all.dedup();
        assert!(all.len() > 25, "{} different numbers of 42", all.len());
    }
}

/// Malik: the target opponent has chosen one of their three creatures, and you're asked. You don't know which.
#[test]
fn maliks_first_choice_is_guessed() {
    for n in [2, 4] {
        let mut g = table(n);
        let q = far(&g);
        let bears = [0; 3].map(|_| put(&mut g, q, "Grizzly Bears"));
        voting(&mut g, "Malik, Grim Manipulator", &[(q, Action::Pick(bears[1]))]);
        let object = SecretChoice::Object;
        let counted = |d: &Game, all: &[(PlayerId, SecretChoice)]| {
            for b in bears {
                let chosen = all.iter().any(|v| v.1 == object(b));
                assert_eq!(
                    d.obj(b).zone == Zone::Graveyard,
                    chosen,
                    "those chosen are sacrificed"
                );
            }
        };
        check(
            &g,
            &[(q, object(bears[1]))],
            &|_| bears.map(object).to_vec(),
            &counted,
        );
    }
}

/// Mob Verdict (more than two players): a vote for another player.
#[test]
fn mob_verdicts_votes_are_guessed() {
    let mut g = table(4);
    let votes = [
        (0, Action::ChoosePlayer(1)),
        (1, Action::ChoosePlayer(0)),
        (2, Action::ChoosePlayer(1)),
    ];
    voting(&mut g, "Mob Verdict", &votes);
    let before = life(&g);
    let counted = |d: &Game, all: &[(PlayerId, SecretChoice)]| {
        for q in 1..4 {
            let got = all.iter().filter(|v| v.1 == player(q)).count() as i32;
            assert_eq!(d.players[q].life, before[q] - 2 * got);
        }
    };
    let could = |p: PlayerId| -> Vec<SecretChoice> { (0..4).filter(|q| *q != p).map(player).collect() };
    check(
        &g,
        &[(0, player(1)), (1, player(0)), (2, player(1))],
        &could,
        &counted,
    );
}

/// Prisoner's Dilemma (more than one opponent).
#[test]
fn prisoners_dilemmas_choices_are_guessed() {
    let mut g = table(4);
    voting(
        &mut g,
        "Prisoner's Dilemma",
        &[(1, Action::Yes), (2, Action::Yes)],
    );
    let word = SecretChoice::Word;
    let before = life(&g);
    let counted = |d: &Game, all: &[(PlayerId, SecretChoice)]| {
        let silent = all.iter().filter(|v| v.1 == word("silence")).count();
        for &(q, c) in all {
            let hit = match silent {
                3 => 4,
                0 => 8,
                _ if c == word("silence") => 12,
                _ => 0,
            };
            assert_eq!(d.players[q].life, before[q] - hit);
        }
    };
    let could = |_: PlayerId| vec![word("silence"), word("snitch")];
    check(
        &g,
        &[(1, word("silence")), (2, word("silence"))],
        &could,
        &counted,
    );
}

/// Seat 0's Stalking Leonin has chosen seat 2, whose creature attacks seat 0.
fn leonin(n: usize) -> (Game, ObjId, ObjId) {
    let mut g = table(n);
    g.multi_combat = n > 2;
    let cat = hand(&mut g, 0, "Stalking Leonin");
    act(&mut g, Action::Cast(cat));
    let q = far(&g);
    while g.obj(cat).zone != Zone::Battlefield || !g.items.is_empty() || g.pending != Pending::Priority(0) {
        let a = match g.pending {
            Pending::Decide(_) => Action::ChoosePlayer(q),
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    let bear = put(&mut g, q, "Grizzly Bears");
    while !(g.active == q && matches!(g.pending, Pending::DeclareAttackers(_))) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => g.legal_actions()[0],
        };
        act(&mut g, a);
    }
    let attack = if g.multi_combat {
        Action::AttackPlayer(bear, 0)
    } else {
        Action::Attack(bear)
    };
    act(&mut g, attack);
    act(&mut g, Action::FinishAttacks);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    (g, cat, bear)
}

/// The player Stalking Leonin chose stays secret until its ability resolves: the others guess, seat 0 knows.
#[test]
fn stalking_leonins_choice_is_guessed() {
    for n in [2, 4] {
        let (g, cat, bear) = leonin(n);
        for viewer in 0..n {
            let mut exiled = 0;
            for seed in 0..SEEDS {
                let mut d = guessed(&g, viewer, seed);
                act(&mut d, Action::Activate(cat, 0));
                act(&mut d, Action::Target(Target::Object(bear)));
                while !d.items.is_empty() {
                    act(&mut d, Action::PassPriority);
                }
                exiled += (d.obj(bear).zone == Zone::Exile) as u64;
            }
            if n == 2 || viewer == 0 {
                assert_eq!(exiled, SEEDS, "{n} seats, viewer {viewer}");
            } else {
                // One of three opponents.
                assert!(
                    (SEEDS / 6..=SEEDS / 2).contains(&exiled),
                    "viewer {viewer}: {exiled} of {SEEDS}"
                );
            }
        }
    }
}

// ---- what stays ----

/// The guess is made after the cards are dealt again, and takes no random number if there's nothing to
/// guess: with no vote cast, or only the viewer's own, everything is as it was without this lane.
#[test]
fn nothing_else_changes() {
    for n in [2, 4] {
        for card in ["Círdan the Shipwright", "Truth or Consequences"] {
            let mut none = mixed(n);
            voting(&mut none, card, &[]);
            let mut one = none.clone();
            let vote = one.legal_actions()[1];
            act(&mut one, vote);
            for seed in 0..20 {
                let [a, b] = [&none, &one].map(|g| guessed(g, 0, seed));
                assert_eq!(cards(&a), cards(&b), "seat 0's own vote");
                assert_eq!(a.rng_state(), b.rng_state());
                let c = guessed(&one, 1, seed);
                assert_eq!(
                    cards(&c),
                    cards(&guessed(&none, 1, seed)),
                    "a guess, after the deal"
                );
            }
        }
    }
}

/// Once the votes are revealed and counted, no guess changes what they did.
#[test]
fn a_finished_vote_leaves_nothing_to_guess() {
    for n in [2, 4] {
        let mut g = mixed(n);
        voting(&mut g, "Truth or Consequences", &[]);
        for _ in 0..n {
            act(&mut g, Action::Mode(0));
        }
        assert!(g.mpmd.vote.is_none());
        let held = g.players[0].hand.len();
        for viewer in 0..n {
            for seed in 0..20 {
                let d = guessed(&g, viewer, seed);
                assert_eq!(d.players[0].hand.len(), held);
                assert_eq!(life(&d), life(&g));
                assert_eq!(
                    (d.pending, d.legal_actions().len()),
                    (g.pending, g.legal_actions().len())
                );
            }
        }
    }
}
