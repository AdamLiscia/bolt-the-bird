//! Push 4 core, lane hidden3: the choices of a secret vote in progress are guessed by the search of
//! everyone but the voter (engine/bolt-core/src/game/w4c_hidden3.rs). Helpers copied from
//! tests/mp_md.rs.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::{
    Action, CommanderOptions, Decision, Event, Game, ObjId, Pending, PlayerId, SecretChoice, Step, Target,
    Zone,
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

/// What a secret round did: the events of the whole action, and the voters asked in order.
struct Round {
    events: Vec<Event>,
    asked: Vec<PlayerId>,
}

/// Plays `start` (a cast or activation), then passes until the stack is empty. Each secret choice
/// takes the next of `votes` (which must be asked of that seat); before it, the checks a later
/// voter relies on: the open vote names who voted and who waits, no event so far reveals a choice,
/// and nothing is revealed until the last. Anything else: `other`, else `No` if legal, else the
/// first legal action.
fn round(
    g: &mut Game,
    start: Action,
    votes: &[(PlayerId, Action)],
    other: &dyn Fn(&Game) -> Option<Action>,
) -> Round {
    let mut events = act(g, start);
    let mut asked = Vec::new();
    let mut it = votes.iter();
    for _ in 0..2000 {
        let asking = matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_));
        if g.items.is_empty() && g.triggered.is_empty() && !asking {
            break;
        }
        let a = match g.pending {
            Pending::Decide(p)
                if g.mpmd
                    .vote
                    .as_ref()
                    .is_some_and(|v| v.waiting().first() == Some(&p)) =>
            {
                let v = g.mpmd.vote.as_ref().unwrap();
                assert_eq!(v.voted(), asked, "the open vote: who has voted");
                assert!(
                    revealed(&events).is_empty(),
                    "nothing revealed before seat {p} votes"
                );
                asked.push(p);
                let &(who, a) = it.next().unwrap_or_else(|| panic!("no vote for seat {p}"));
                assert_eq!(who, p, "seat {p} asked, expected seat {who}");
                a
            }
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => other(g).unwrap_or_else(|| {
                let legal = g.legal_actions();
                if legal.contains(&Action::No) {
                    Action::No
                } else {
                    legal[0]
                }
            }),
        };
        events.extend(act(g, a));
    }
    assert!(it.next().is_none(), "unused votes");
    assert!(g.mpmd.vote.is_none(), "the vote is closed");
    Round { events, asked }
}

fn none(_: &Game) -> Option<Action> {
    None
}

/// Seat 0 casts `card`, and the first voters give `votes`; the next voter is asked.
fn mid_vote(base: &Game, card: ObjId, votes: &[(PlayerId, Action)]) -> Game {
    let mut g = base.clone();
    act(&mut g, Action::Cast(card));
    let mut it = votes.iter();
    for _ in 0..500 {
        let next = g.mpmd.vote.as_ref().and_then(|v| v.waiting().first().copied());
        let a = match g.pending {
            Pending::Decide(p) if next == Some(p) => match it.next() {
                Some(&(who, a)) => {
                    assert_eq!(who, p);
                    a
                }
                None => return g,
            },
            Pending::Priority(_) => Action::PassPriority,
            Pending::ChooseTarget(_) => Action::Target(Target::Player(1)),
            _ => g.legal_actions()[0],
        };
        act(&mut g, a);
    }
    panic!("no vote left to ask for");
}

fn choices(g: &Game) -> Vec<(PlayerId, SecretChoice)> {
    g.mpmd.vote.as_ref().expect("an open vote").choices.clone()
}

/// The card's own record says what the open vote says.
fn agree(g: &Game) {
    let all = choices(g);
    let players = || all.iter().map(|c| (c.0, player(c.1)));
    match all[0].1 {
        SecretChoice::Word("silence" | "snitch") => {
            let own: Vec<_> = all
                .iter()
                .map(|c| (c.0, c.1 == SecretChoice::Word("silence")))
                .collect();
            assert_eq!(g.lpo.dilemma, own);
        }
        SecretChoice::Word(_) => {
            let truth = all.iter().filter(|c| c.1 == SecretChoice::Word("truth")).count() as u32;
            assert_eq!(g.w3cg.votes, [truth, all.len() as u32 - truth]);
        }
        SecretChoice::Player(_) => match &g.lppb.pd_vote {
            Some(v) => {
                for (q, &n) in v.received.iter().enumerate() {
                    assert_eq!(players().filter(|c| c.1 == q).count(), n as usize);
                }
            }
            None => assert_eq!(g.mppb.votes, players().collect::<Vec<_>>()),
        },
        SecretChoice::Number(_) => {
            let own = &g.lppb.numbers.as_ref().expect("numbers").chosen;
            let own: Vec<_> = own.iter().map(|c| (c.0, SecretChoice::Number(c.1))).collect();
            assert_eq!(own, all);
        }
        SecretChoice::Object(c) => {
            assert!(
                matches!(&g.decision, Some(Decision::SecretlyChooseCreature { theirs: Some(t), .. }) if *t == c)
            );
        }
    }
}

fn player(c: SecretChoice) -> PlayerId {
    match c {
        SecretChoice::Player(q) => q,
        _ => panic!("{c:?} isn't a player"),
    }
}

/// One card's vote with only the last voter left to ask, played two ways (`a` and `b`: each earlier
/// voter's two different choices), and what each earlier voter could have chosen.
///
/// - The guesses are the same for both: nothing of what was really chosen is left, in either place.
/// - Over the seeds, everything each voter could have chosen turns up about evenly, and nothing else.
/// - A voter's own choice is the real one in their own search.
/// - The search's vote ends with its guesses, not with the real choices.
fn guessed_from_everyone_else(
    base: &Game,
    card: ObjId,
    a: &[(PlayerId, Action)],
    b: &[(PlayerId, Action)],
    could: &dyn Fn(PlayerId) -> Vec<SecretChoice>,
) {
    let (ga, gb) = (mid_vote(base, card, a), mid_vote(base, card, b));
    let (real_a, real_b) = (choices(&ga), choices(&gb));
    assert!(real_a.len() == a.len() && real_a.iter().zip(&real_b).all(|(x, y)| x.1 != y.1));
    agree(&ga);
    agree(&gb);
    for viewer in 0..base.n_players() {
        let most = real_a.iter().map(|c| could(c.0).len()).max().unwrap();
        let seeds = if most > 10 { 600 } else { 200 };
        let mut seen: Vec<Vec<SecretChoice>> = vec![Vec::new(); real_a.len()];
        for seed in 0..seeds {
            let (mut ha, mut hb) = (ga.clone(), gb.clone());
            ha.determinize(viewer, seed);
            hb.determinize(viewer, seed);
            agree(&ha);
            agree(&hb);
            let (ca, cb) = (choices(&ha), choices(&hb));
            for i in 0..real_a.len() {
                assert_eq!((ca[i].0, cb[i].0), (real_a[i].0, real_a[i].0));
                if real_a[i].0 == viewer {
                    assert_eq!((ca[i].1, cb[i].1), (real_a[i].1, real_b[i].1), "their own");
                } else {
                    assert_eq!(ca[i].1, cb[i].1, "seat {viewer} knows seat {}'s", ca[i].0);
                    seen[i].push(ca[i].1);
                }
            }
            if seed < 5 {
                let last = ha.legal_actions()[0];
                let mut events = act(&mut ha, last);
                while ha.mpmd.vote.is_some() {
                    let next = ha.legal_actions()[0];
                    events.extend(act(&mut ha, next));
                }
                assert_eq!(revealed(&events)[..ca.len()], ca[..]);
            }
        }
        for (i, seen) in seen.iter().enumerate().filter(|(_, s)| !s.is_empty()) {
            let could = could(real_a[i].0);
            assert!(
                seen.iter().all(|c| could.contains(c)),
                "only what they could choose"
            );
            for c in &could {
                let n = seen.iter().filter(|x| *x == c).count();
                let even = seen.len() / could.len();
                assert!(
                    n > 0 && (most > 10 || n > even / 2),
                    "seat {viewer}: {c:?} {n} times"
                );
            }
        }
    }
}

#[test]
fn prisoners_dilemma_choices_are_guessed() {
    for seats in [3, 4] {
        let mut g = table(seats);
        let c = hand(&mut g, 0, "Prisoner's Dilemma");
        let word = |s: bool| if s { Action::Yes } else { Action::No };
        let votes = |s: bool| {
            (1..seats - 1)
                .map(|q| (q, word(s ^ (q == 2))))
                .collect::<Vec<_>>()
        };
        let could = |_: PlayerId| vec![SecretChoice::Word("silence"), SecretChoice::Word("snitch")];
        guessed_from_everyone_else(&g, c, &votes(true), &votes(false), &could);
    }
}

#[test]
fn mob_verdict_votes_are_guessed() {
    for seats in [3, 4] {
        let mut g = table(seats);
        let c = hand(&mut g, 0, "Mob Verdict");
        let votes = |by: usize| {
            (0..seats - 1)
                .map(|q| (q, Action::ChoosePlayer((q + by) % seats)))
                .collect::<Vec<_>>()
        };
        // "Another player".
        let could = |q: PlayerId| -> Vec<SecretChoice> {
            (0..seats).filter(|&x| x != q).map(SecretChoice::Player).collect()
        };
        guessed_from_everyone_else(&g, c, &votes(1), &votes(2), &could);
    }
}

#[test]
fn cirdans_votes_are_guessed() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let c = hand(&mut g, 0, "Círdan the Shipwright");
        let votes = |x: PlayerId| {
            (0..seats - 1)
                .map(|q| (q, Action::ChoosePlayer(x)))
                .collect::<Vec<_>>()
        };
        let could = |_: PlayerId| -> Vec<SecretChoice> { (0..seats).map(SecretChoice::Player).collect() };
        guessed_from_everyone_else(&g, c, &votes(1), &votes(0), &could);
    }
}

#[test]
fn truth_or_consequences_votes_are_guessed() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let c = hand(&mut g, 0, "Truth or Consequences");
        let votes = |m| (0..seats - 1).map(|q| (q, Action::Mode(m))).collect::<Vec<_>>();
        let could = |_: PlayerId| vec![SecretChoice::Word("truth"), SecretChoice::Word("consequences")];
        guessed_from_everyone_else(&g, c, &votes(0), &votes(1), &could);
    }
}

/// The range is the one the engine offers: 0 to one more than the highest life total (40 here).
#[test]
fn wheel_of_misfortune_numbers_are_guessed() {
    for seats in [2, 4] {
        let mut g = table(seats);
        g.players[1].life = 12;
        let c = hand(&mut g, 0, "Wheel of Misfortune");
        let votes = |n| (0..seats - 1).map(|q| (q, Action::Amount(n))).collect::<Vec<_>>();
        let asked = mid_vote(&g, c, &[]).legal_actions();
        let could = |_: PlayerId| {
            let number = |a: &Action| match *a {
                Action::Amount(n) => SecretChoice::Number(n),
                _ => panic!("{a:?}"),
            };
            asked.iter().map(number).collect::<Vec<_>>()
        };
        assert_eq!(could(0), (0..=41).map(SecretChoice::Number).collect::<Vec<_>>());
        guessed_from_everyone_else(&g, c, &votes(3), &votes(41), &could);
    }
}

#[test]
fn maliks_first_choice_is_guessed() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let theirs: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
        put(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Malik, Grim Manipulator");
        let could =
            |_: PlayerId| -> Vec<SecretChoice> { theirs.iter().copied().map(SecretChoice::Object).collect() };
        let votes = |i: usize| vec![(1, Action::Pick(theirs[i]))];
        guessed_from_everyone_else(&g, c, &votes(0), &votes(2), &could);
    }
}

/// The votes are guessed last: the cards and Stalking Leonin's opponent (lane hidden2) are guessed as
/// they would be without them.
#[test]
fn the_other_guesses_stay_the_same() {
    let mut g = table(4);
    for (p, name) in [(1, "Grizzly Bears"), (2, "Lightning Bolt"), (3, "Sol Ring")] {
        hand(&mut g, p, name);
    }
    let l = hand(&mut g, 0, "Stalking Leonin");
    round(&mut g, Action::Cast(l), &[(0, Action::ChoosePlayer(2))], &none);
    let c = hand(&mut g, 0, "Mob Verdict");
    let g = mid_vote(
        &g,
        c,
        &[(0, Action::ChoosePlayer(1)), (1, Action::ChoosePlayer(3))],
    );
    let mut without = g.clone();
    without.mpmd.vote = None;
    without.mppb.votes.clear();
    for viewer in 0..4 {
        for seed in 0..20 {
            let (mut a, mut b) = (g.clone(), without.clone());
            a.determinize(viewer, seed);
            b.determinize(viewer, seed);
            let defs = |g: &Game| g.objects.iter().map(|o| o.def).collect::<Vec<_>>();
            assert_eq!(defs(&a), defs(&b), "seat {viewer}, seed {seed}");
            assert_eq!(a.mppb.chosen, b.mppb.chosen, "seat {viewer}, seed {seed}");
        }
    }
}

/// Revealed, the votes are known: Círdan's count as he asks who puts a permanent onto the battlefield.
#[test]
fn revealed_votes_stay_as_they_are() {
    for seats in [2, 4] {
        let mut g = table(seats);
        hand(&mut g, 0, "Grizzly Bears");
        let c = hand(&mut g, 0, "Círdan the Shipwright");
        let votes: Vec<_> = (0..seats - 1).map(|q| (q, Action::ChoosePlayer(1))).collect();
        let mut g = mid_vote(&g, c, &votes);
        act(&mut g, Action::ChoosePlayer(1));
        assert!(g.mpmd.vote.is_none());
        assert_eq!(
            g.pending,
            Pending::Decide(0),
            "no votes, and a permanent card in hand"
        );
        for viewer in 0..seats {
            for seed in 0..20 {
                let mut h = g.clone();
                h.determinize(viewer, seed);
                assert_eq!(h.lppb.pd_result.received[1] as usize, seats);
                assert_eq!(h.lppb.pd_result.received, g.lppb.pd_result.received);
            }
        }
    }
}
