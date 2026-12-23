//! Push 4 core, lane turnorder: "each player" and "each opponent" go in turn order from the active player
//! (CR 101.4), not from the controller. Each card here is used by player 0 on another player's turn: at two
//! seats player 1's, at four seats player 2's.

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Event, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// An `n`-seat Commander game (99 Plains each), player 0 with ten of each basic land and Vedalken Orrery,
/// on another player's turn, player 0 with priority in its first main phase. Then every player gets two
/// Grizzly Bears and a Command Tower, and a third Grizzly Bears in the graveyard.
fn off_turn(n: usize) -> Game {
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
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for _ in 0..10 {
            put(&mut g, 0, land);
        }
    }
    put(&mut g, 0, "Vedalken Orrery");
    let active = n / 2;
    g.start_turn(3 + active as u32, active);
    while (g.step, g.pending) != (Step::Main1, Pending::Priority(0)) {
        act(&mut g, Action::PassPriority);
    }
    for p in 0..n {
        for name in ["Grizzly Bears", "Grizzly Bears", "Command Tower"] {
            put(&mut g, p, name);
        }
        g.add_card(p, cid("Grizzly Bears"), Zone::Graveyard);
    }
    assert_eq!(g.active, active);
    g
}

/// How player 0 uses the card.
#[derive(Clone, Copy, Debug)]
enum How {
    Cast,
    CastX(u8),
    Kicked,
    Mode(u8),
    /// It's on the battlefield: this ability.
    Activate(usize),
    /// It's on the battlefield and Murder destroys it.
    Dies,
    /// It's on the battlefield and this card is cast.
    With(&'static str),
}
use How::*;

/// What shows the order.
#[derive(Clone, Copy, Debug)]
enum See {
    Draws,
    Loses,
    /// Damage dealt to players.
    Hit,
    Poison,
    /// Whose cards go from here to there.
    Moves(Zone, Zone),
    /// Who gets a token, oldest first.
    Tokens,
    /// Who is asked this (the decision's name; empty: anything).
    Asked(&'static str),
}
use See::*;

/// What happened as the stack resolved: the events, and who was asked what.
#[derive(Default)]
struct Seen {
    events: Vec<Event>,
    asked: Vec<(usize, String)>,
}

/// The usual answer: a target, yes, one, else the first legal action.
fn usual(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .find(|a| matches!(a, Action::Target(_)))
        .or(l.iter().find(|a| **a == Action::Yes))
        .or(l.iter().find(|a| **a == Action::Amount(1)))
        .copied()
        .unwrap_or(l[0])
}

/// Notes who is asked something now, and what.
fn note(g: &Game, seen: &mut Seen) {
    if let (Pending::Decide(p), Some(d)) = (g.pending, &g.decision) {
        let d = format!("{d:?}");
        let name = d.split([' ', '(', '{']).next().unwrap_or_default();
        seen.asked.push((p, name.to_string()));
    }
}

/// Resolves everything on the stack with `f` answering, until `stop`.
fn resolve(g: &mut Game, seen: &mut Seen, f: impl Fn(&Game) -> Action, stop: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !stop(g)
        && (!g.items.is_empty() || !g.triggered.is_empty() || !matches!(g.pending, Pending::Priority(_)))
    {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.decision);
        note(g, seen);
        let a = match g.pending {
            Pending::Priority(_) | Pending::FreeCast(_) => Action::PassPriority,
            _ => f(g),
        };
        seen.events.extend(act(g, a));
    }
}

fn play(g: &mut Game, a: Action, f: impl Fn(&Game) -> Action) -> Seen {
    let mut seen = Seen {
        events: act(g, a),
        ..Seen::default()
    };
    resolve(g, &mut seen, f, |_| false);
    seen
}

fn hand(g: &mut Game, name: &str) -> ObjId {
    g.add_card(0, cid(name), Zone::Hand)
}

/// Player 0 uses `card`; the players in the order `see` shows them, neighbours that are the same once.
fn order(
    n: usize,
    card: &str,
    how: How,
    see: See,
    prepare: fn(&mut Game, ObjId),
    f: impl Fn(&Game) -> Action,
) -> Vec<usize> {
    let mut g = off_turn(n);
    let there = matches!(how, Activate(_) | Dies | With(_));
    let c = if there {
        put(&mut g, 0, card)
    } else {
        hand(&mut g, card)
    };
    prepare(&mut g, c);
    let old = g.objects.len();
    let murder = |g: &Game| {
        let t = Action::Target(Target::Object(c));
        if g.legal_actions().contains(&t) {
            t
        } else {
            f(g)
        }
    };
    let seen = match how {
        Cast => play(&mut g, Action::Cast(c), f),
        CastX(x) => play(&mut g, Action::CastX(c, x), f),
        Kicked => play(&mut g, Action::CastKicked(c), f),
        Mode(m) => play(&mut g, Action::CastModal(c, m), f),
        Activate(k) => play(&mut g, Action::Activate(c, k), f),
        Dies => {
            let m = hand(&mut g, "Murder");
            play(&mut g, Action::Cast(m), murder)
        }
        With(other) => {
            let o = hand(&mut g, other);
            play(&mut g, Action::Cast(o), f)
        }
    };
    let owner = |c: ObjId| g.objects[c.0 as usize].owner;
    let mut who: Vec<usize> = match see {
        Asked(what) => seen
            .asked
            .iter()
            .filter(|(_, d)| what.is_empty() || d == what)
            .map(|&(p, _)| p)
            .collect(),
        Tokens => (old..g.objects.len())
            .map(|i| ObjId(i as u32))
            .filter(|&x| g.battlefield.contains(&x) && g.is_token(x))
            .map(owner)
            .collect(),
        _ => seen
            .events
            .iter()
            .filter_map(|e| match (see, e) {
                (Draws, &Event::Drew { player, .. })
                | (Loses, &Event::LifeLost { player, .. })
                | (Poison, &Event::PoisonGained { player, .. }) => Some(player),
                (
                    Hit,
                    &Event::Damage {
                        target: Target::Player(q),
                        ..
                    },
                ) => Some(q),
                (Moves(a, b), &Event::Moved { card, from, to }) if (from, to) == (a, b) => Some(owner(card)),
                _ => None,
            })
            .collect(),
    };
    who.dedup();
    who
}

fn nothing(_: &mut Game, _: ObjId) {}

/// Every player in turn order from the active player.
fn everyone(n: usize) -> Vec<usize> {
    (0..n).map(|k| (n / 2 + k) % n).collect()
}

fn each_player(card: &str, how: How, see: See) {
    each_player_after(card, how, see, nothing);
}

fn each_player_after(card: &str, how: How, see: See, prepare: fn(&mut Game, ObjId)) {
    for n in [2, 4] {
        let who = order(n, card, how, see, prepare, usual);
        assert_eq!(who, everyone(n), "{card}, {n} seats");
    }
}

fn each_opponent(card: &str, how: How, see: See) {
    each_opponent_after(card, how, see, nothing);
}

/// What player 0 does besides isn't looked at.
fn each_opponent_after(card: &str, how: How, see: See, prepare: fn(&mut Game, ObjId)) {
    for n in [2, 4] {
        let mut who = order(n, card, how, see, prepare, usual);
        who.retain(|&q| q != 0);
        who.dedup();
        let want: Vec<usize> = everyone(n).into_iter().filter(|&q| q != 0).collect();
        assert_eq!(who, want, "{card}, {n} seats");
    }
}

const MILLS: See = Moves(Zone::Library, Zone::Graveyard);

// ---- Each player: engine pieces ----

#[test]
fn each_player_is_dealt_damage_or_loses_life() {
    each_player("Slagstorm", Mode(1), Hit);
    each_player("Squall Line", CastX(1), Hit);
    each_player("Biorhythm", Cast, Loses);
}

#[test]
fn each_player_draws() {
    each_player("Prosperity", CastX(1), Draws);
    each_player_after("Grothama, All-Devouring", Dies, Draws, |g, c| {
        g.objects[c.0 as usize].damage_by = (g.turn, [1; MAX_SEATS]);
    });
}

#[test]
fn each_player_draws_a_new_hand() {
    each_player("Wheel of Fortune", Cast, Draws);
    each_player("Whirlpool Warrior", Activate(0), Draws);
    each_player("Windfall", Cast, Draws);
    each_player("Winds of Change", Cast, Draws);
    each_player("Timetwister", Cast, Draws);
    each_player("Diminishing Returns", Cast, Moves(Zone::Hand, Zone::Library));
}

/// The payments start with you, as Minds Aglow says; the draws don't.
#[test]
fn join_forces_asks_you_first_and_then_goes_in_turn_order() {
    for n in [2, 4] {
        let you_first: Vec<usize> = (0..n).collect();
        for card in ["Minds Aglow", "Collective Voyage"] {
            let asked = order(n, card, Cast, Asked("PayAnyAmountForTokens"), nothing, usual);
            assert_eq!(asked, you_first, "{card}, {n} seats");
        }
    }
    each_player("Minds Aglow", Cast, Draws);
    each_player("Collective Voyage", Cast, Asked("BasicsTappedUpTo"));
}

/// Friends (`Yes`) draw; foes (`No`) are dealt damage.
#[test]
fn khorvaths_fury_friends_and_foes() {
    each_player("Khorvath's Fury", Cast, Draws);
    for n in [2, 4] {
        let foe = |g: &Game| {
            if g.legal_actions().contains(&Action::No) {
                Action::No
            } else {
                usual(g)
            }
        };
        let who = order(n, "Khorvath's Fury", Cast, Hit, nothing, foe);
        assert_eq!(who, everyone(n), "{n} seats");
    }
}

/// Death Cloud: each step from the active player; Dark Deal: the discards and the draws.
#[test]
fn death_cloud_and_dark_deal() {
    each_player("Death Cloud", CastX(1), Loses);
    each_player_after(
        "Dark Deal",
        Cast,
        Moves(Zone::Hand, Zone::Graveyard),
        two_cards_each,
    );
    each_player_after("Dark Deal", Cast, Draws, two_cards_each);
}

fn two_cards_each(g: &mut Game, _: ObjId) {
    for p in 0..g.n_players() {
        for _ in 0..2 {
            g.add_card(p, cid("Plains"), Zone::Hand);
        }
    }
}

#[test]
fn sire_of_insanity_discards_in_turn_order() {
    for n in [2, 4] {
        let mut g = off_turn(n);
        put(&mut g, 0, "Sire of Insanity");
        let mut seen = Seen::default();
        while g.step != Step::End {
            let a = match g.pending {
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => usual(&g),
            };
            act(&mut g, a);
        }
        resolve(&mut g, &mut seen, usual, |_| false);
        let owner = |c: ObjId| g.objects[c.0 as usize].owner;
        let mut who: Vec<usize> = seen
            .events
            .iter()
            .filter_map(|e| match *e {
                Event::Moved {
                    card,
                    from: Zone::Hand,
                    to: Zone::Graveyard,
                } => Some(owner(card)),
                _ => None,
            })
            .collect();
        who.dedup();
        assert_eq!(who, everyone(n), "{n} seats");
    }
}

#[test]
fn each_player_mills() {
    each_player("Extract from Darkness", Cast, MILLS);
    each_player("Breach the Multiverse", Cast, MILLS);
}

#[test]
fn each_player_sacrifices_or_makes_tokens() {
    each_player("Living Death", Cast, Moves(Zone::Battlefield, Zone::Graveyard));
    each_player("March of Souls", Cast, Tokens);
    each_player("Rendmaw, Creaking Nest", Cast, Tokens);
}

/// "Starting with you, each player may pay any amount of life"; then each player makes the tokens.
#[test]
fn plague_of_vermin_makes_the_rats_in_turn_order() {
    for n in [2, 4] {
        let pay = |g: &Game| {
            let once = |k: &bolt_core::game::grow13::G13Pick| k.paid[k.player] == 0;
            let first = g.lppb.g13.pick.as_ref().is_some_and(once);
            let a = Action::Mode(u8::from(first));
            if g.legal_actions().contains(&a) {
                a
            } else {
                usual(g)
            }
        };
        let who = order(n, "Plague of Vermin", Cast, Tokens, nothing, pay);
        assert_eq!(who, everyone(n), "{n} seats");
    }
}

#[test]
fn each_player_chooses() {
    each_player("Exhume", Cast, Asked("ExhumePick"));
    each_player("Single Combat", Cast, Asked("KeepOne"));
    each_player("Consuming Tide", Cast, Asked("KeepOne"));
    each_player("Kwain, Itinerant Meddler", Activate(0), Asked("MayDrawGainOne"));
    each_player("Wave of Vitriol", Cast, Asked("BasicsTappedUpTo"));
    let vastlands = "Wandering Archaic // Explore the Vastlands";
    each_player(vastlands, Mode(1), Asked("ExploreVastlands"));
}

/// The first questions of the resolution (then you choose what comes back).
#[test]
fn danse_macabre_asks_in_turn_order() {
    for n in [2, 4] {
        let who = order(n, "Danse Macabre", Cast, Asked("LaneW3cG"), nothing, usual);
        assert_eq!(who[..n], everyone(n), "{n} seats");
    }
}

/// Player 3 leaves while player 2 is choosing: players 0 and 1 are still asked, once each.
#[test]
fn danse_macabre_goes_on_when_a_player_leaves() {
    let mut g = off_turn(4);
    let c = hand(&mut g, "Danse Macabre");
    let mut seen = Seen {
        events: act(&mut g, Action::Cast(c)),
        ..Seen::default()
    };
    resolve(&mut g, &mut seen, usual, |g| g.pending == Pending::Decide(2));
    g.concede(3);
    resolve(&mut g, &mut seen, usual, |_| false);
    let asked: Vec<usize> = seen.asked.iter().map(|a| a.0).collect();
    assert_eq!(asked[..3], [2, 0, 1]);
    for p in [1, 2] {
        assert_eq!(g.creatures(p).count(), 1, "player {p} sacrificed one");
    }
}

// ---- Each player: scripts ----

#[test]
fn scripts_for_each_player_start_with_the_active_player() {
    each_player("Syr Konrad, the Grim", Activate(0), MILLS);
    each_player("Raul, Trouble Shooter", Activate(0), MILLS);
    each_player("Burning Inquiry", Cast, Draws);
    each_player("Vision Skeins", Cast, Draws);
    each_player("Friendly Teddy", Dies, Draws);
    each_player("Orzhov Guildmage", Activate(1), Loses);
    each_player("Risky Shortcut", Cast, Loses);
    each_player("Impossible Choice", Mode(1), Loses);
    each_player("Ichor Rats", Cast, Poison);
    each_player("Edge Rover", Dies, Tokens);
    each_player("Weird Harvest", CastX(1), Asked("Search"));
    each_player("Temple Bell", Activate(0), Draws);
    each_player("Mikokoro, Center of the Sea", Activate(0), Draws);
    each_player("Faerie Mastermind", Activate(0), Draws);
    each_player("Geier Reach Sanitarium", Activate(0), Draws);
}

/// Two seats: "Two target players each draw a card" is both players.
#[test]
fn gleaming_splendor_at_two_seats() {
    let who = order(2, "Gleaming Splendor", Activate(0), Draws, nothing, usual);
    assert_eq!(who, everyone(2));
}

// ---- Each opponent ----

#[test]
fn each_opponent_loses_life() {
    each_opponent("Zulaport Cutthroat", Dies, Loses);
    each_opponent("Soul-Shackled Zombie", Cast, Loses);
    each_opponent("Exsanguinate", CastX(1), Loses);
    each_opponent("Debt to the Deathless", CastX(1), Loses);
    each_opponent("Gray Merchant of Asphodel", Cast, Loses);
    each_opponent("Northern Air Temple", Cast, Loses);
    each_opponent("Blind Obedience", With("Sol Ring"), Loses);
    each_opponent_after("Ravenous Amulet", Activate(1), Loses, |g, c| {
        g.objects[c.0 as usize].soul = 2;
    });
    each_opponent_after("Feed the Infection", Cast, Loses, |g, _| {
        for p in 0..g.n_players() {
            g.players[p].poison = 3;
        }
    });
}

#[test]
fn each_opponent_is_dealt_damage() {
    each_opponent("Impact Tremors", With("Grizzly Bears"), Hit);
    each_opponent("End the Festivities", Cast, Hit);
    each_opponent("Ingenious Artillerist", With("Sol Ring"), Hit);
    each_opponent("The Destined Black Mage", With("Sol Ring"), Hit);
    each_opponent("Chandra's Ignition", Cast, Hit);
    each_opponent("Heartfire Hero", Dies, Hit);
    each_opponent_after("Cavalier of Flame", Dies, Hit, |g, _| {
        g.add_card(0, cid("Forest"), Zone::Graveyard);
    });
    each_opponent_after("Molten Psyche", Cast, Hit, |g, _| {
        for _ in 0..3 {
            put(g, 0, "Sol Ring");
        }
    });
}

#[test]
fn each_opponent_draws_mills_or_discards() {
    each_opponent("Cut a Deal", Cast, Draws);
    each_opponent("Consuming Aberration", With("Grizzly Bears"), MILLS);
    each_opponent("Mind Grind", CastX(1), MILLS);
    each_opponent("Folio of Fancies", Activate(1), MILLS);
    let discards = Moves(Zone::Hand, Zone::Graveyard);
    each_opponent_after("Myojin of Night's Reach", Activate(0), discards, |g, c| {
        g.objects[c.0 as usize].kind_counters = 1;
    });
}

#[test]
fn each_opponent_chooses() {
    each_opponent("Sheoldred's Edict", Mode(0), Asked(""));
    each_opponent("Soul Shatter", Cast, Asked(""));
    each_opponent("Vona's Hunger", Cast, Asked(""));
    each_opponent("Vraska's Fall", Cast, Asked(""));
    each_opponent("Winds of Abandon", Kicked, Asked("BasicsTappedUpTo"));
    each_opponent("Heartwood Storyteller", With("Sol Ring"), Asked("LpPbAsk"));
    each_opponent_after("Papalymo Totolymo", Activate(0), Asked(""), |g, _| {
        let x = hand(g, "Exsanguinate");
        play(g, Action::CastX(x, 1), usual);
        while g.pending != Pending::Priority(0) {
            act(g, Action::PassPriority);
        }
    });
}

/// Player 3 leaves while player 2 is choosing: player 1 is still asked.
#[test]
fn an_opponents_round_goes_on_when_one_leaves() {
    for card in ["Vraska's Fall", "Soul Shatter"] {
        let mut g = off_turn(4);
        let c = hand(&mut g, card);
        let mut seen = Seen {
            events: act(&mut g, Action::Cast(c)),
            ..Seen::default()
        };
        resolve(&mut g, &mut seen, usual, |g| g.pending == Pending::Decide(2));
        g.concede(3);
        resolve(&mut g, &mut seen, usual, |_| false);
        let asked: Vec<usize> = seen.asked.iter().map(|a| a.0).collect();
        assert_eq!(asked, [2, 1], "{card}");
    }
}

// ---- A choice, or an order, that still began with the controller ----

#[test]
fn deadly_brew_and_a_villainous_choice_start_with_the_active_player() {
    let picks = Asked("SacrificeCreatureOrPlaneswalkerEach");
    each_player("Deadly Brew", Cast, picks);
    each_opponent("Sycorax Commander", Cast, Asked("LpPbAsk"));
}

/// Nothing is sacrificed until everybody has chosen, and what you may return isn't your own pick.
#[test]
fn deadly_brew_sacrifices_together_on_another_players_turn() {
    for n in [2, 4] {
        let mut g = off_turn(n);
        let c = hand(&mut g, "Deadly Brew");
        let mut seen = Seen {
            events: act(&mut g, Action::Cast(c)),
            ..Seen::default()
        };
        let last = n / 2 - 1; // the player before the active player
        resolve(&mut g, &mut seen, usual, |g| {
            asked_now(g, "SacrificeCreatureOrPlaneswalkerEach") == Some(last)
        });
        for p in 0..n {
            assert_eq!(g.creatures(p).count(), 2, "{n} seats, player {p}: not yet");
        }
        resolve(&mut g, &mut seen, usual, |g| {
            asked_now(g, "ReturnAnotherPermanentCard").is_some()
        });
        assert_eq!(asked_now(&g, "ReturnAnotherPermanentCard"), Some(0), "{n} seats");
        for p in 0..n {
            assert_eq!(g.creatures(p).count(), 1, "{n} seats, player {p}");
        }
        let cards = g.legal_actions();
        let picks = cards.iter().filter(|a| matches!(a, Action::Pick(_))).count();
        assert_eq!(
            picks, 1,
            "{n} seats: the Bears that were there, not the ones sacrificed"
        );
    }
}

#[test]
fn counted_losses_and_damage_come_in_turn_order() {
    each_player("Shepherd of Rot", Activate(0), Loses);
    each_player("Deadly Tempest", Cast, Loses);
    each_player("Incite Rebellion", Cast, Hit);
    each_opponent("Flaming Tyrannosaurus", Dies, Hit);
    each_opponent("Blight Pile", Activate(0), Loses);
}

// ---- A player leaves in the middle of a round (CR 101.4, 800.4a) ----

/// Who is asked `what` now (the decision's name).
fn asked_now(g: &Game, what: &str) -> Option<usize> {
    let mut seen = Seen::default();
    note(g, &mut seen);
    seen.asked.pop().filter(|(_, d)| d == what).map(|(p, _)| p)
}

/// Four seats, player 2's turn; player 0 uses `card`. `who` concedes as `at` is asked `what`. The game after
/// it, and who was asked `what`, in order.
fn leaves(card: &str, how: How, what: &str, who: usize, at: usize) -> (Game, Vec<usize>) {
    let mut g = off_turn(4);
    let a = match how {
        Activate(k) => Action::Activate(put(&mut g, 0, card), k),
        Kicked => Action::CastKicked(hand(&mut g, card)),
        _ => Action::Cast(hand(&mut g, card)),
    };
    let mut seen = Seen {
        events: act(&mut g, a),
        ..Seen::default()
    };
    resolve(&mut g, &mut seen, usual, |g| asked_now(g, what) == Some(at));
    assert_eq!(
        asked_now(&g, what),
        Some(at),
        "{card}: player {at} is never asked"
    );
    g.concede(who);
    resolve(&mut g, &mut seen, usual, |_| false);
    let mut asked: Vec<usize> = seen
        .asked
        .into_iter()
        .filter(|(_, d)| d == what)
        .map(|(p, _)| p)
        .collect();
    asked.dedup();
    (g, asked)
}

/// The active player leaves while the next one chooses, or while choosing; so does the second player. Everyone
/// else is asked, once and in the same order, and the effect ends.
fn round_goes_on(card: &str, how: How, what: &str, all: &[usize], after: impl Fn(&Game, usize)) {
    for (who, at) in [(2, 3), (2, 2), (3, 3), (3, 2)] {
        let (g, asked) = leaves(card, how, what, who, at);
        let chose_before = (who, at) == (2, 3);
        let want: Vec<usize> = all
            .iter()
            .copied()
            .filter(|&q| q != who || chose_before)
            .collect();
        let case = format!("{card}: player {who} leaves as player {at} is asked");
        assert_eq!(asked, want, "{case}");
        assert!(!g.is_over() && g.resolving.is_none(), "{case}");
        assert_eq!(g.permanents(who).count(), 0, "{case}");
        for q in (0..4).filter(|&q| q != who) {
            after(&g, q);
        }
    }
}

const ALL: [usize; 4] = [2, 3, 0, 1];
const OPPONENTS: [usize; 3] = [2, 3, 1];

#[test]
fn kwains_round_goes_on() {
    let kwain = "Kwain, Itinerant Meddler";
    round_goes_on(kwain, Activate(0), "MayDrawGainOne", &ALL, |g, q| {
        assert_eq!(g.players[q].life, 41, "player {q} drew once");
    });
}

#[test]
fn single_combat_and_consuming_tide_go_on() {
    round_goes_on("Single Combat", Cast, "KeepOne", &ALL, |g, q| {
        assert_eq!(g.creatures(q).count(), 1, "player {q} kept one");
    });
    round_goes_on("Consuming Tide", Cast, "KeepOne", &ALL, |g, q| {
        let nonland = g.permanents(q).filter(|&x| !g.types_of(x).land).count();
        assert_eq!(nonland, 1, "player {q} kept one");
    });
}

/// With one creature or none each, nobody is asked: the round must still end after the active player left.
#[test]
fn single_combat_ends_without_a_question_when_the_active_player_has_left() {
    let mut g = off_turn(4);
    let c = hand(&mut g, "Single Combat");
    act(&mut g, Action::Cast(c));
    g.concede(2);
    for p in [0, 1, 3] {
        let bear = g.creatures(p).next().expect("a creature");
        g.move_card(bear, Zone::Exile);
    }
    let mut seen = Seen::default();
    resolve(&mut g, &mut seen, usual, |_| false);
    assert!(seen.asked.is_empty(), "{:?}", seen.asked);
    for p in [0, 1, 3] {
        assert_eq!(g.creatures(p).count(), 1, "player {p}");
    }
}

#[test]
fn exhumes_round_goes_on() {
    round_goes_on("Exhume", Cast, "ExhumePick", &ALL, |g, q| {
        assert_eq!(g.creatures(q).count(), 3, "player {q} returned one");
    });
}

#[test]
fn searches_for_basics_go_on() {
    let what = "BasicsTappedUpTo";
    round_goes_on("Wave of Vitriol", Cast, what, &ALL, |_, _| {});
    round_goes_on("Collective Voyage", Cast, what, &ALL, |_, _| {});
    round_goes_on("Winds of Abandon", Kicked, what, &OPPONENTS, |_, _| {});
}

/// What a round left undone isn't there for the next search.
#[test]
fn no_search_is_left_over() {
    for (who, at) in [(2, 3), (2, 2), (3, 3), (3, 2)] {
        let (g, _) = leaves("Winds of Abandon", Kicked, "BasicsTappedUpTo", who, at);
        assert!(
            g.basics_queue.is_empty(),
            "player {who} leaves as player {at} is asked"
        );
    }
}

#[test]
fn sacrifices_and_villainous_choices_go_on() {
    let brew = "SacrificeCreatureOrPlaneswalkerEach";
    round_goes_on("Deadly Brew", Cast, brew, &ALL, |g, q| {
        assert_eq!(g.creatures(q).count(), 1, "player {q} sacrificed one");
    });
    round_goes_on("Innocent Blood", Cast, "LpPbAsk", &ALL, |g, q| {
        assert_eq!(g.creatures(q).count(), 1, "player {q} sacrificed one");
    });
    round_goes_on("Sycorax Commander", Cast, "LpPbAsk", &OPPONENTS, |_, _| {});
}
