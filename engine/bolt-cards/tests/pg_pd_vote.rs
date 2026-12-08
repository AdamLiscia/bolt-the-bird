//! Lane PD: voting (CR 701.38) for Adam's Chaos, asked as `Decision::LpPbAsk`. Engine pieces in
//! game/pd_vote.rs; scripts in scripts/pg_pd_vote.rs.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, LpPbWhy, ObjId, Pending, PlayerPurpose, Step, Target,
    Zone,
};
use common::{act, obj};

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
    advance(&mut g, |g| g.step == Step::Main1);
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

fn first(g: &Game) -> Action {
    *g.legal_actions()
        .first()
        .unwrap_or_else(|| panic!("{:?}", g.pending))
}

/// Passes (no attacks, no blocks, the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..5000 {
        if done(g) {
            return;
        }
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    panic!("never done: {:?} {:?}", g.pending, g.decision);
}

/// Passes priority until the stack is empty, answering questions with `f`.
fn settle(g: &mut Game, f: &mut dyn FnMut(&Game) -> Action) {
    for _ in 0..500 {
        let asking = matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_));
        if g.items.is_empty() && g.triggered.is_empty() && !asking {
            return;
        }
        let a = if asking { f(g) } else { Action::PassPriority };
        act(g, a);
    }
    panic!("didn't settle: {:?} {:?}", g.pending, g.decision);
}

/// Answers votes from `votes` (in the order asked, recording who was asked), the first legal
/// action to anything else.
fn voting<'a>(votes: &'a [Action], asked: &'a mut Vec<(usize, LpPbWhy)>) -> impl FnMut(&Game) -> Action + 'a {
    move |g: &Game| match &g.decision {
        Some(Decision::LpPbAsk { player, why, .. })
            if matches!(why, LpPbWhy::VoteRedhornOrMoria | LpPbWhy::SecretVotePlayer) =>
        {
            assert_eq!(g.pending, Pending::Decide(*player), "the voter decides");
            asked.push((*player, *why));
            votes[asked.len() - 1]
        }
        _ => first(g),
    }
}

#[test]
fn travel_through_caradhras_counts_each_players_vote() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let before: Vec<ObjId> = g.permanents(0).collect();
        let back = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
        let hand_before = g.players[0].hand.len();
        let t = hand(&mut g, 0, "Travel Through Caradhras");
        act(&mut g, Action::Cast(t));
        // Redhorn from all but the last voter, Mines of Moria from the last.
        let mut votes = vec![Action::Yes; seats];
        votes[seats - 1] = Action::No;
        let mut asked = Vec::new();
        settle(&mut g, &mut voting(&votes, &mut asked));
        let order: Vec<usize> = asked.iter().map(|a| a.0).collect();
        assert_eq!(
            order,
            (0..seats).collect::<Vec<_>>(),
            "starting with the caster, in turn order"
        );
        let new: Vec<ObjId> = g.permanents(0).filter(|x| !before.contains(x)).collect();
        assert_eq!(new.len(), seats - 1, "{seats} seats: a basic per Redhorn vote");
        assert!(new.iter().all(|&x| g.obj(x).tapped && g.types_of(x).land));
        assert_eq!(g.obj(back).zone, Zone::Hand, "a card back per Moria vote");
        assert_eq!(g.players[0].hand.len(), hand_before + 1);
        assert_eq!(g.obj(t).zone, Zone::Exile);
    }
}

#[test]
fn cirdan_secret_council_draws_per_vote_and_rewards_the_unvoted() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let c = hand(&mut g, 0, "Círdan the Shipwright");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let hands: Vec<usize> = (0..seats).map(|q| g.players[q].hand.len()).collect();
        act(&mut g, Action::Cast(c));
        // Everyone votes for seat 1.
        let votes = vec![Action::ChoosePlayer(1); seats];
        let mut asked = Vec::new();
        let mut f = voting(&votes, &mut asked);
        let mut put_asked = Vec::new();
        settle(&mut g, &mut |g: &Game| {
            if let Some(Decision::PermanentsFromHandUpTo { .. }) = g.decision {
                let Pending::Decide(q) = g.pending else {
                    unreachable!()
                };
                put_asked.push(q);
                return if q == 0 { Action::Pick(bears) } else { Action::No };
            }
            f(g)
        });
        drop(f);
        assert_eq!(asked.len(), seats, "every player votes");
        assert!(asked.iter().all(|a| a.1 == LpPbWhy::SecretVotePlayer));
        assert_eq!(
            g.players[1].hand.len(),
            hands[1] + seats,
            "{seats} seats: a card per vote"
        );
        assert_eq!(
            g.obj(bears).zone,
            Zone::Battlefield,
            "seat 0 got no votes: puts a permanent"
        );
        assert!(!put_asked.contains(&1), "seat 1 got votes");
        assert!(g.keywords(c).has(Keywords::VIGILANCE));
    }
}

#[test]
fn secret_vote_offers_every_player_including_yourself() {
    let mut g = table(4);
    let c = hand(&mut g, 0, "Círdan the Shipwright");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::LpPbAsk { .. })));
    let mut legal = g.legal_actions();
    legal.sort_by_key(|a| format!("{a:?}"));
    assert_eq!(legal, (0..4).map(Action::ChoosePlayer).collect::<Vec<_>>());
}

/// Mines of Moria: a card back for each vote, as many as the graveyard holds, and no stopping
/// early; the player chooses which.
#[test]
fn mines_of_moria_returns_are_mandatory() {
    for (cards, seats) in [(3, 2), (1, 4)] {
        let mut g = table(seats);
        let grave: Vec<ObjId> = (0..cards)
            .map(|_| g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard))
            .collect();
        let t = hand(&mut g, 0, "Travel Through Caradhras");
        act(&mut g, Action::Cast(t));
        let votes = vec![Action::No; seats]; // every vote Mines of Moria
        let mut asked = Vec::new();
        let mut vote = voting(&votes, &mut asked);
        let mut offered_no = false;
        settle(&mut g, &mut |g: &Game| {
            if let Some(Decision::GraveyardToHand { .. }) = g.decision {
                let legal = g.legal_actions();
                offered_no |= legal.contains(&Action::No);
                return legal[0];
            }
            vote(g)
        });
        drop(vote);
        assert!(!offered_no, "no stopping early");
        let back = grave.iter().filter(|&&c| g.obj(c).zone == Zone::Hand).count();
        assert_eq!(back, cards.min(seats), "{seats} votes, {cards} cards");
    }
}
