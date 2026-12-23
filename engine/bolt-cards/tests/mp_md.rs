//! Lane MD: secret choices (CR 701.38c and every "secretly chooses" card; game/mp_md.rs). A later
//! voter decides with no earlier choice in the game's events or its open-vote record; after the last
//! choice every one is revealed together (`Event::SecretChoiceRevealed`, in voting order), before the
//! card's results, which are counted as before.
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

/// The reveal comes before the card's first damage.
fn revealed_before_damage(events: &[Event]) {
    let reveal = events
        .iter()
        .position(|e| matches!(e, Event::SecretChoiceRevealed { .. }));
    let damage = events.iter().position(|e| matches!(e, Event::Damage { .. }));
    if let (Some(r), Some(d)) = (reveal, damage) {
        assert!(r < d, "revealed, then counted");
    }
}

#[test]
fn prisoners_dilemma_hides_each_choice_until_all_are_made() {
    for seats in [3, 4] {
        let mut g = table(seats);
        let pd = hand(&mut g, 0, "Prisoner's Dilemma");
        let before = life(&g);
        // Seat 1 silence, the rest snitch: 12 to seat 1 only.
        let mut votes = vec![(1, Action::Yes)];
        votes.extend((2..seats).map(|q| (q, Action::No)));
        let r = round(&mut g, Action::Cast(pd), &votes, &none);
        assert_eq!(
            r.asked,
            (1..seats).collect::<Vec<_>>(),
            "each opponent, in turn order"
        );
        let mut want = vec![(1, SecretChoice::Word("silence"))];
        want.extend((2..seats).map(|q| (q, SecretChoice::Word("snitch"))));
        assert_eq!(revealed(&r.events), want, "{seats} seats: all revealed, in order");
        revealed_before_damage(&r.events);
        let now = life(&g);
        assert_eq!(now[1], before[1] - 12, "{seats} seats: silence among snitches");
        for q in 2..seats {
            assert_eq!(now[q], before[q], "snitch: no damage");
        }
    }
}

#[test]
fn prisoners_dilemma_all_silence_at_four_seats() {
    let mut g = table(4);
    let pd = hand(&mut g, 0, "Prisoner's Dilemma");
    let before = life(&g);
    let votes: Vec<(usize, Action)> = (1..4).map(|q| (q, Action::Yes)).collect();
    let r = round(&mut g, Action::Cast(pd), &votes, &none);
    assert_eq!(revealed(&r.events).len(), 3);
    let now = life(&g);
    for q in 1..4 {
        assert_eq!(now[q], before[q] - 4, "all silence: 4 each");
    }
}

#[test]
fn prisoners_dilemma_two_players_reveals_the_one_choice() {
    let mut g = table(2);
    let pd = hand(&mut g, 0, "Prisoner's Dilemma");
    let before = life(&g);
    let r = round(&mut g, Action::Cast(pd), &[(1, Action::No)], &none);
    assert_eq!(revealed(&r.events), vec![(1, SecretChoice::Word("snitch"))]);
    revealed_before_damage(&r.events);
    assert_eq!(life(&g)[1], before[1] - 8, "two players: snitch is 8, as before");
}

#[test]
fn mob_verdict_hides_each_vote_until_all_are_cast() {
    for seats in [3, 4] {
        let mut g = table(seats);
        let mv = hand(&mut g, 0, "Mob Verdict");
        let before = life(&g);
        let h0 = g.players[0].hand.len();
        // Seat 0 votes for 1, seat 1 for 0, the rest for 1.
        let mut votes = vec![(0, Action::ChoosePlayer(1)), (1, Action::ChoosePlayer(0))];
        votes.extend((2..seats).map(|q| (q, Action::ChoosePlayer(1))));
        let r = round(&mut g, Action::Cast(mv), &votes, &none);
        assert_eq!(
            r.asked,
            (0..seats).collect::<Vec<_>>(),
            "you first, then turn order"
        );
        let want: Vec<(usize, SecretChoice)> = votes
            .iter()
            .map(|&(q, a)| match a {
                Action::ChoosePlayer(x) => (q, SecretChoice::Player(x)),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(revealed(&r.events), want);
        revealed_before_damage(&r.events);
        let k = (seats - 1) as i32; // votes for seat 1
        assert_eq!(life(&g)[1], before[1] - 2 * k, "{seats} seats: 2 per vote");
        assert_eq!(g.players[0].hand.len(), h0 - 1 + 1, "one vote for you: a card");
    }
}

#[test]
fn cirdan_hides_each_secret_council_vote() {
    for seats in [2, 3, 4] {
        let mut g = table(seats);
        let c = hand(&mut g, 0, "Círdan the Shipwright");
        let hands: Vec<usize> = (0..seats).map(|q| g.players[q].hand.len()).collect();
        let votes: Vec<(usize, Action)> = (0..seats).map(|q| (q, Action::ChoosePlayer(1))).collect();
        let r = round(&mut g, Action::Cast(c), &votes, &none);
        let want: Vec<(usize, SecretChoice)> = (0..seats).map(|q| (q, SecretChoice::Player(1))).collect();
        assert_eq!(revealed(&r.events), want, "{seats} seats");
        // The reveal comes before the draws.
        let reveal = r
            .events
            .iter()
            .position(|e| matches!(e, Event::SecretChoiceRevealed { .. }))
            .unwrap();
        assert!(!r.events[..reveal].iter().any(|e| matches!(e, Event::Drew { .. })));
        assert_eq!(g.players[1].hand.len(), hands[1] + seats, "a card per vote");
    }
}

#[test]
fn wheel_of_misfortune_hides_each_number() {
    for seats in [2, 3, 4] {
        let mut g = table(seats);
        let w = hand(&mut g, 0, "Wheel of Misfortune");
        let before = life(&g);
        // Seat 0 picks 3 (the highest), everyone else 0 (the lowest).
        let mut votes = vec![(0, Action::Amount(3))];
        votes.extend((1..seats).map(|q| (q, Action::Amount(0))));
        let r = round(&mut g, Action::Cast(w), &votes, &none);
        let mut want = vec![(0, SecretChoice::Number(3))];
        want.extend((1..seats).map(|q| (q, SecretChoice::Number(0))));
        assert_eq!(revealed(&r.events), want, "{seats} seats");
        revealed_before_damage(&r.events);
        assert_eq!(life(&g)[0], before[0] - 3, "the highest takes its damage");
        assert_eq!(g.players[0].hand.len(), 7, "not the lowest: a new seven");
    }
}

#[test]
fn malik_hides_the_first_choice_from_the_second_chooser() {
    for seats in [2, 3, 4] {
        let mut g = table(seats);
        let a = put(&mut g, 1, "Grizzly Bears");
        let b = put(&mut g, 1, "Grizzly Bears");
        put(&mut g, 1, "Grizzly Bears");
        let m = hand(&mut g, 0, "Malik, Grim Manipulator");
        let target = |g: &Game| {
            matches!(g.pending, Pending::ChooseTarget(_)).then_some(Action::Target(Target::Player(1)))
        };
        let votes = [(1, Action::Pick(a)), (0, Action::Pick(b))];
        let r = round(&mut g, Action::Cast(m), &votes, &target);
        assert_eq!(r.asked, vec![1, 0], "that player, then you");
        assert_eq!(
            revealed(&r.events),
            vec![(1, SecretChoice::Object(a)), (0, SecretChoice::Object(b))],
            "{seats} seats"
        );
        assert_eq!(g.obj(a).zone, Zone::Graveyard);
        assert_eq!(g.obj(b).zone, Zone::Graveyard);
        assert!(matches!(g.decision, None | Some(Decision::LpPbAsk { .. })));
    }
}

#[test]
fn stalking_leonin_keeps_its_choice_secret_until_the_ability_is_activated() {
    for seats in [3, 4] {
        let mut g = table(seats);
        g.multi_combat = true;
        let leonin = hand(&mut g, 0, "Stalking Leonin");
        let r = round(
            &mut g,
            Action::Cast(leonin),
            &[(0, Action::ChoosePlayer(2))],
            &none,
        );
        assert_eq!(r.asked, vec![0]);
        assert!(revealed(&r.events).is_empty(), "chosen, still secret");
        // Seat 2 attacks seat 0; the ability's cost reveals seat 2, and it exiles the attacker.
        let bear = put(&mut g, 2, "Grizzly Bears");
        g.start_turn(4, 2);
        let mut events = Vec::new();
        while !matches!(g.pending, Pending::DeclareAttackers(_)) {
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                _ => g.legal_actions()[0],
            };
            events.extend(act(&mut g, a));
        }
        act(&mut g, Action::AttackPlayer(bear, 0));
        act(&mut g, Action::FinishAttacks);
        while g.pending != Pending::Priority(0) || !g.items.is_empty() {
            events.extend(act(&mut g, Action::PassPriority));
        }
        assert!(revealed(&events).is_empty());
        let mut paid = act(&mut g, Action::Activate(leonin, 0));
        paid.extend(act(&mut g, Action::Target(Target::Object(bear))));
        assert_eq!(
            revealed(&paid),
            vec![(0, SecretChoice::Player(2))],
            "{seats} seats"
        );
        let r = round(&mut g, Action::PassPriority, &[], &none);
        assert!(revealed(&r.events).is_empty(), "once");
        assert_eq!(g.obj(bear).zone, Zone::Exile);
    }
}
