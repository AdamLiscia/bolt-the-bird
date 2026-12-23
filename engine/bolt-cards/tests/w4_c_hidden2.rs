//! Push 4 core, lane hidden2: Stalking Leonin's secretly chosen opponent is guessed by the search of
//! everyone who doesn't know it (engine/bolt-core/src/game/w4c_hidden2.rs). Helpers copied from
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

/// The opponent `viewer`'s search has for `leonin`, for each seed.
fn guesses(g: &Game, leonin: ObjId, viewer: usize, seeds: u64) -> Vec<PlayerId> {
    let zcc = g.obj(leonin).zcc;
    (0..seeds)
        .map(|seed| {
            let mut h = g.clone();
            h.determinize(viewer, seed);
            let of = |c: &&(ObjId, u32, PlayerId)| (c.0, c.1) == (leonin, zcc);
            let mine: Vec<_> = h.mppb.chosen.iter().filter(of).collect();
            assert_eq!(mine.len(), 1);
            mine[0].2
        })
        .collect()
}

/// Seat 0's Stalking Leonin, with `q` chosen.
fn leonin(g: &mut Game, q: PlayerId) -> ObjId {
    let c = hand(g, 0, "Stalking Leonin");
    round(g, Action::Cast(c), &[(0, Action::ChoosePlayer(q))], &none);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    c
}

/// "Secretly choose an opponent": to the others it may be any of them, each as likely, whoever it
/// really is; the player who chose knows.
#[test]
fn only_its_chooser_knows_stalking_leonins_opponent() {
    for seats in [3, 4] {
        for q in 1..seats {
            let mut g = table(seats);
            let c = leonin(&mut g, q);
            assert!(guesses(&g, c, 0, 30).iter().all(|&x| x == q), "seat 0 knows");
            for viewer in 1..seats {
                let all = guesses(&g, c, viewer, 300);
                assert_eq!(
                    all,
                    guesses(&g, c, viewer, 300),
                    "the same seeds, the same guesses"
                );
                for x in 1..seats {
                    let k = all.iter().filter(|&&y| y == x).count();
                    let even = 300 / (seats - 1);
                    assert!(
                        k > even / 2 && k < even * 2,
                        "{seats} seats, {q} chosen: seat {viewer} guesses {x} {k} times"
                    );
                }
                assert!(!all.contains(&0), "not an opponent of seat 0's");
            }
        }
    }
}

/// The guess comes after the cards': they are dealt as they would be without it.
#[test]
fn the_guess_leaves_the_rest_of_the_search_alone() {
    let mut g = table(4);
    for (p, name) in [(1, "Grizzly Bears"), (2, "Lightning Bolt"), (3, "Sol Ring")] {
        hand(&mut g, p, name);
    }
    leonin(&mut g, 2);
    let mut without = g.clone();
    without.mppb.chosen.clear();
    without.mppb.secrets.clear();
    for viewer in 0..4 {
        for seed in 0..10 {
            let (mut a, mut b) = (g.clone(), without.clone());
            a.determinize(viewer, seed);
            b.determinize(viewer, seed);
            let defs = |g: &Game| g.objects.iter().map(|o| o.def).collect::<Vec<_>>();
            assert_eq!(defs(&a), defs(&b), "seat {viewer}, seed {seed}");
        }
    }
}

/// Two players: the only opponent is no secret, and nothing is kept.
#[test]
fn two_players_have_nothing_to_guess() {
    let mut g = table(2);
    let c = hand(&mut g, 0, "Stalking Leonin");
    round(&mut g, Action::Cast(c), &[], &none);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(g.mppb.chosen.is_empty() && g.mppb.secrets.is_empty());
}

/// Seat 0's Leonin with `q` chosen, and seat 2's Bears attacking seat 0, who has priority.
fn attacked(seats: usize, q: PlayerId) -> (Game, ObjId, ObjId) {
    let mut g = table(seats);
    g.multi_combat = true;
    let c = leonin(&mut g, q);
    let bear = attack(&mut g, 0);
    (g, c, bear)
}

/// Plays on until seat 2's Bears attack `who`, who has priority.
fn attack(g: &mut Game, who: PlayerId) -> ObjId {
    let bear = put(g, 2, "Grizzly Bears");
    advance(g, |g| g.pending == Pending::DeclareAttackers(2));
    act(g, Action::AttackPlayer(bear, who));
    act(g, Action::FinishAttacks);
    advance(g, |g| g.pending == Pending::Priority(who));
    bear
}

/// Passes, with no attacks or blocks, until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => g.legal_actions()[0],
        };
        act(g, a);
    }
}

/// "Reveal the player you chose: ..." is the ability's cost (CR 602.1a, 602.2b): public as it's
/// activated, before anyone can respond, and the search of every seat knows from then on.
#[test]
fn the_chosen_player_is_revealed_as_the_ability_is_activated() {
    for seats in [3, 4] {
        for q in [1, 2] {
            let (mut g, c, bear) = attacked(seats, q);
            let differs = |g: &Game| guesses(g, c, 1, 30).iter().any(|&x| x != q);
            assert!(differs(&g), "{seats} seats: still secret");
            let mut events = act(&mut g, Action::Activate(c, 0));
            events.extend(act(&mut g, Action::Target(Target::Object(bear))));
            assert_eq!(g.items.len(), 1, "on the stack");
            assert_eq!(
                revealed(&events),
                vec![(0, SecretChoice::Player(q))],
                "{seats} seats"
            );
            assert!(!differs(&g), "{seats} seats: revealed");
            let r = round(&mut g, Action::PassPriority, &[], &none);
            assert!(revealed(&r.events).is_empty(), "once");
            assert!(!differs(&g));
            let to = if q == 2 { Zone::Exile } else { Zone::Battlefield };
            assert_eq!(g.obj(bear).zone, to, "{seats} seats, {q} chosen");
        }
    }
}

/// CR 113.7a: "Once activated or triggered, an ability exists on the stack independently of its
/// source." The Leonin killed in response, the revealed choice still counts; and returned in response
/// with another player chosen, the first choice counts for the ability already on the stack.
#[test]
fn the_choice_counts_after_the_leonin_has_left() {
    for seats in [3, 4] {
        for q in [1, 2] {
            let to = if q == 2 { Zone::Exile } else { Zone::Battlefield };
            for (spell, votes) in [
                ("Lightning Bolt", vec![]),
                ("Cloudshift", vec![(0, Action::ChoosePlayer(3 - q))]),
            ] {
                let at = format!("{seats} seats, {q} chosen, {spell}");
                let (mut g, c, bear) = attacked(seats, q);
                let zcc = g.obj(c).zcc;
                act(&mut g, Action::Activate(c, 0));
                act(&mut g, Action::Target(Target::Object(bear)));
                let s = hand(&mut g, 0, spell);
                let target = |g: &Game| {
                    matches!(g.pending, Pending::ChooseTarget(_)).then_some(Action::Target(Target::Object(c)))
                };
                round(&mut g, Action::Cast(s), &votes, &target);
                assert_ne!(g.obj(c).zcc, zcc, "{at}: it left");
                assert_eq!(g.obj(bear).zone, to, "{at}");
                if spell == "Cloudshift" {
                    let all = guesses(&g, c, 1, 30);
                    assert!(all.iter().any(|&x| x != 3 - q), "{at}: a new secret");
                    assert!(guesses(&g, c, 0, 30).iter().all(|&x| x == 3 - q), "{at}");
                }
            }
        }
    }
}

/// "Reveal the player you chose" can't be paid without a player you chose (CR 602.2b, 118.3): not by a
/// Leonin whose choice hasn't been made, and not by a new controller, who chose nobody.
#[test]
fn only_the_player_who_chose_can_pay_for_the_ability() {
    for seats in [3, 4] {
        let (mut g, c, _) = attacked(seats, 2);
        let other = put(&mut g, 0, "Stalking Leonin"); // put there: nothing chosen
        let legal = g.legal_actions();
        assert!(legal.contains(&Action::Activate(c, 0)), "{seats} seats: chosen");
        assert!(
            !legal.contains(&Action::Activate(other, 0)),
            "{seats} seats: nobody chosen"
        );

        // Seat 1 takes it on turn 4, and is attacked on turn 5.
        let mut g = table(seats);
        g.multi_combat = true;
        let c = leonin(&mut g, 2);
        advance(&mut g, |g| {
            (g.turn, g.step, g.pending) == (4, Step::Main1, Pending::Priority(1)) && g.items.is_empty()
        });
        let steal = hand(&mut g, 1, "Control Magic");
        let target = |g: &Game| {
            matches!(g.pending, Pending::ChooseTarget(_)).then_some(Action::Target(Target::Object(c)))
        };
        round(&mut g, Action::Cast(steal), &[], &target);
        assert_eq!(g.obj(c).controller, 1);
        attack(&mut g, 1);
        let legal = g.legal_actions();
        assert!(
            !legal.contains(&Action::Activate(c, 0)),
            "{seats} seats: seat 0 chose, not seat 1"
        );
    }
    // Two players: the only opponent, as before.
    let mut g = table(2);
    let c = put(&mut g, 0, "Stalking Leonin");
    let bear = put(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert!(g.legal_actions().contains(&Action::Activate(c, 0)));
}
