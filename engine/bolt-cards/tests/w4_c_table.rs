//! Cards push 4 core, lane table (bolt-core game/w4c_table.rs). Scripts in src/scripts/w4_c_table.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::w4c_table::W4cTableAsk;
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

fn at(id: ObjId) -> Target {
    Target::Object(id)
}

/// Puts `name` on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Seat 0 attacks seat `q` with `attackers` (no blocks), to the second main phase.
fn swing(g: &mut Game, attackers: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let attack = if g.n_players() == 2 {
            Action::Attack(a)
        } else {
            Action::AttackPlayer(a, q)
        };
        act(g, attack);
    }
    act(g, Action::FinishAttacks);
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
}

/// Activates ability `n` of `id`, answering with `f`.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn attach(g: &mut Game, what: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[what.0 as usize].attached_to = Some((to, zcc));
}

fn exhaust_lands(g: &mut Game, p: usize) {
    let mine: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for x in mine {
        g.objects[x.0 as usize].tapped = true;
    }
}

/// This lane's question: every action offered is one the bots' encoder knows and the ask names.
fn asked(g: &Game) -> W4cTableAsk {
    let Some(Decision::LaneW4cTable(ask)) = g.decision else {
        panic!("not this lane's question: {:?} {:?}", g.pending, g.decision);
    };
    let l = g.legal_actions();
    assert!(!l.is_empty());
    for a in &l {
        let known = match ask {
            W4cTableAsk::CreatureOrLand
            | W4cTableAsk::DiscardColor
            | W4cTableAsk::ProtectionColor
            | W4cTableAsk::PermanentType => matches!(a, Action::Mode(_)),
            W4cTableAsk::PowerNumber | W4cTableAsk::JoinForces { .. } => matches!(a, Action::Amount(_)),
            W4cTableAsk::SearchLibraryToo
            | W4cTableAsk::PayAndSacrifice
            | W4cTableAsk::UntapLandsForNoSpells => matches!(a, Action::Yes | Action::No),
            W4cTableAsk::FromGraveyard => matches!(a, Action::Pick(_) | Action::No),
            W4cTableAsk::LandToMatch | W4cTableAsk::OntoBattlefield => matches!(a, Action::Pick(_)),
            W4cTableAsk::OpponentWithMoreLands | W4cTableAsk::WhoChoosesTarget => {
                matches!(a, Action::ChoosePlayer(_))
            }
        };
        assert!(known, "{ask:?} offers {a:?}");
    }
    ask
}

/// The cards or permanents offered now.
fn offered(g: &Game) -> Vec<ObjId> {
    let picks = g.legal_actions().into_iter().filter_map(|a| match a {
        Action::Pick(x) => Some(x),
        _ => None,
    });
    picks.collect()
}

/// Passes priority (no attacks or blocks; the first legal answer to anything else) until `done`.
fn until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    advance(g, done);
}

/// The same, until this lane asks something.
fn until_asked(g: &mut Game) {
    until(g, |g| matches!(g.decision, Some(Decision::LaneW4cTable(_))));
}

fn searching(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::Search { .. }))
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Seat 0 attacks seat `q` with `a`; its attack triggers are on the stack.
fn attack(g: &mut Game, a: ObjId, q: usize) {
    until(g, |g| {
        g.active == 0 && matches!(g.pending, Pending::DeclareAttackers(_))
    });
    let attack = if g.n_players() == 2 {
        Action::Attack(a)
    } else {
        Action::AttackPlayer(a, q)
    };
    act(g, attack);
    act(g, Action::FinishAttacks);
}

fn main2(g: &mut Game) {
    until(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)
    });
}

/// Seat 0 kills `x` with a Murder, up to the first question or priority with an empty stack.
fn murder(g: &mut Game, x: ObjId) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(at(x)));
    until(g, |g| {
        zone(g, m) == Zone::Graveyard
            && (!matches!(g.pending, Pending::Priority(_)) || g.items.is_empty() && g.triggered.is_empty())
    });
}

fn pays(g: &mut Game, q: usize, paid: u16, n: u8) {
    assert_eq!(g.pending, Pending::Decide(q));
    let W4cTableAsk::JoinForces { max, paid: so_far } = asked(g) else {
        panic!("{:?}", g.decision);
    };
    assert_eq!(so_far, paid);
    assert_eq!(g.legal_actions().len(), max as usize + 1);
    let before = tapped_lands(g, q);
    act(g, Action::Amount(n));
    assert_eq!(tapped_lands(g, q), before + n as usize);
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// The tops of four libraries: a nonland for seats 1 and 3, a land for seats 0 and 2.
fn tops(g: &mut Game) -> Vec<ObjId> {
    let names = ["Forest", "Grizzly Bears", "Island", "Sol Ring"];
    (0..4).map(|p| top(g, p, names[p])).collect()
}

#[test]
fn every_lane_w4_c_table_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_TABLE_SCRIPTED {
        supported(name);
    }
}

// ---- choose, then act on it ----

#[test]
fn winding_way_takes_the_chosen_type() {
    for (mode, kept) in [(0, [0, 2]), (1, [1, 2])] {
        let mut g = game_n(4);
        let names = ["Grizzly Bears", "Forest", "Dryad Arbor", "Sol Ring"];
        let cards = names.map(|n| top(&mut g, 0, n));
        let w = hand(&mut g, 0, "Winding Way");
        act(&mut g, Action::Cast(w));
        until_asked(&mut g);
        assert_eq!(asked(&g), W4cTableAsk::CreatureOrLand);
        assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
        assert!(
            cards.iter().all(|&c| zone(&g, c) == Zone::Library),
            "chosen first"
        );
        act(&mut g, Action::Mode(mode));
        for (i, &c) in cards.iter().enumerate() {
            let to = if kept.contains(&i) {
                Zone::Hand
            } else {
                Zone::Graveyard
            };
            assert_eq!(zone(&g, c), to, "{}", names[i]);
        }
    }
}

#[test]
fn expel_the_interlopers_destroys_by_power() {
    let mut g = game_n(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let dreadmaw = put(&mut g, 3, "Colossal Dreadmaw");
    let e = hand(&mut g, 0, "Expel the Interlopers");
    act(&mut g, Action::Cast(e));
    until_asked(&mut g);
    assert_eq!(asked(&g), W4cTableAsk::PowerNumber);
    assert_eq!(g.legal_actions().len(), 11, "0 to 10");
    act(&mut g, Action::Amount(2));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, dreadmaw), Zone::Graveyard);
    assert_eq!(zone(&g, elves), Zone::Battlefield);
}

#[test]
fn crosis_makes_the_player_it_hit_discard_a_color() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Crosis, the Purger");
    let black = hand(&mut g, 2, "Murder");
    let green = hand(&mut g, 2, "Grizzly Bears");
    let other = hand(&mut g, 1, "Murder");
    attack(&mut g, c, 2);
    until(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    let paid = tapped_lands(&g, 0);
    act(&mut g, Action::Yes);
    assert_eq!(tapped_lands(&g, 0), paid + 3);
    assert_eq!(asked(&g), W4cTableAsk::DiscardColor);
    assert_eq!(g.legal_actions().len(), 5);
    act(&mut g, Action::Mode(2));
    assert_eq!(zone(&g, black), Zone::Graveyard);
    assert_eq!(zone(&g, green), Zone::Hand);
    assert_eq!(zone(&g, other), Zone::Hand, "only the player it hit");
}

#[test]
fn creeping_renaissance_returns_a_permanent_type() {
    let mut g = game_n(2);
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let memnite = graveyard(&mut g, 0, "Memnite");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let murder = graveyard(&mut g, 0, "Murder");
    let theirs = graveyard(&mut g, 1, "Sol Ring");
    let r = hand(&mut g, 0, "Creeping Renaissance");
    act(&mut g, Action::Cast(r));
    until_asked(&mut g);
    assert_eq!(asked(&g), W4cTableAsk::PermanentType);
    assert_eq!(g.legal_actions().len(), 6);
    act(&mut g, Action::Mode(0));
    let zones = [memnite, ring, bears, murder, theirs].map(|c| zone(&g, c));
    let (h, y) = (Zone::Hand, Zone::Graveyard);
    assert_eq!(zones, [h, h, y, y, y]);
    act(&mut g, Action::CastFlashback(r));
    until_asked(&mut g);
    act(&mut g, Action::Mode(2));
    assert_eq!(zone(&g, bears), Zone::Hand);
    assert_eq!(zone(&g, r), Zone::Exile);
}

#[test]
fn brave_the_elements_protects_your_white_creatures() {
    let mut g = game_n(2);
    let angel = put(&mut g, 0, "Serra Angel");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let b = hand(&mut g, 0, "Brave the Elements");
    act(&mut g, Action::Cast(b));
    until_asked(&mut g);
    assert_eq!(asked(&g), W4cTableAsk::ProtectionColor);
    act(&mut g, Action::Mode(2));
    assert_eq!(g.protection(angel), [false, false, true, false, false]);
    assert_eq!(g.protection(bears), [false; 5]);
    assert_eq!(g.protection(theirs), [false; 5]);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.protection(angel), [false; 5], "until end of turn");
}

// ---- parley ----

#[test]
fn phabine_makes_citizens_for_lands_and_pumps_for_the_rest() {
    let mut g = multi(4);
    let p = put(&mut g, 0, "Phabine, Boss's Confidant");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let cards = tops(&mut g);
    until(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    let citizens = tokens(&g, 0, "Citizen");
    assert_eq!(citizens.len(), 2);
    assert_eq!((g.power(p), g.toughness(p)), (5, 8));
    assert_eq!((g.power(citizens[0]), g.toughness(citizens[0])), (3, 3));
    assert_eq!(g.power(theirs), 2);
    assert!(can(&g, Action::AttackPlayer(citizens[0], 1)), "haste");
    assert!(
        cards.iter().all(|&c| zone(&g, c) == Zone::Hand),
        "each player drew"
    );
}

#[test]
fn innocuous_researcher_investigates_and_gives_up_spells() {
    let mut g = multi(4);
    let r = put(&mut g, 0, "Innocuous Researcher");
    let cards = tops(&mut g);
    attack(&mut g, r, 1);
    main2(&mut g);
    assert_eq!(tokens(&g, 0, "Clue").len(), 2);
    assert!(cards.iter().all(|&c| zone(&g, c) == Zone::Hand));
    exhaust_lands(&mut g, 0);
    until_asked(&mut g);
    assert_eq!(asked(&g), W4cTableAsk::UntapLandsForNoSpells);
    act(&mut g, Action::Yes);
    assert_eq!(tapped_lands(&g, 0), 0);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    until(&mut g, |g| g.turn == 4 && g.pending == Pending::Priority(0));
    assert!(!can(&g, Action::Cast(bolt)));
    let theirs = hand(&mut g, 2, "Lightning Bolt");
    until(&mut g, |g| g.pending == Pending::Priority(2));
    assert!(can(&g, Action::Cast(theirs)), "only you");
    turn_of(&mut g, 7, 0);
    assert!(can(&g, Action::Cast(bolt)), "your next turn");
    until_asked(&mut g);
    act(&mut g, Action::No);
    let again = hand(&mut g, 0, "Lightning Bolt");
    until(&mut g, |g| g.pending == Pending::Priority(0));
    assert!(can(&g, Action::Cast(again)));
}

#[test]
fn storm_fleet_negotiator_makes_maps() {
    let mut g = multi(4);
    let n = put(&mut g, 0, "Storm Fleet Negotiator");
    let cards = tops(&mut g);
    attack(&mut g, n, 1);
    main2(&mut g);
    assert_eq!(tokens(&g, 0, "Map").len(), 2);
    assert!(cards.iter().all(|&c| zone(&g, c) == Zone::Hand));
}

#[test]
fn cutthroat_negotiator_makes_tapped_treasures() {
    let mut g = multi(4);
    let n = put(&mut g, 0, "Cutthroat Negotiator");
    let cards = tops(&mut g);
    attack(&mut g, n, 1);
    main2(&mut g);
    let treasures = tokens(&g, 0, "Treasure");
    assert_eq!(treasures.len(), 2);
    assert!(treasures.iter().all(|&t| g.obj(t).tapped));
    assert!(cards.iter().all(|&c| zone(&g, c) == Zone::Hand));
}

// ---- join forces ----

#[test]
fn mana_charged_dragon_gets_what_everyone_pays() {
    let mut g = multi(4);
    let d = put(&mut g, 0, "Mana-Charged Dragon");
    attack(&mut g, d, 1);
    until_asked(&mut g);
    pays(&mut g, 0, 0, 3);
    pays(&mut g, 1, 3, 0);
    pays(&mut g, 2, 3, 2);
    pays(&mut g, 3, 5, 1);
    assert_eq!((g.power(d), g.toughness(d)), (11, 5));
    main2(&mut g);
    assert_eq!(g.players[1].life, 29);
}

#[test]
fn mana_charged_dragon_blocks_and_you_still_start() {
    let mut g = multi(4);
    let d = put(&mut g, 0, "Mana-Charged Dragon");
    let bears = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    until(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(1)));
    act(&mut g, Action::AttackPlayer(bears, 0));
    act(&mut g, Action::FinishAttacks);
    until(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(0)));
    let block = Action::Block {
        blocker: d,
        attacker: bears,
    };
    act(&mut g, block);
    act(&mut g, Action::FinishBlocks);
    until_asked(&mut g);
    pays(&mut g, 0, 0, 2);
    pays(&mut g, 1, 2, 0);
    // A player who leaves pays nothing; the next one is asked.
    assert_eq!(g.pending, Pending::Decide(2));
    g.concede(2);
    pays(&mut g, 3, 2, 1);
    assert_eq!(g.power(d), 8);
}

#[test]
fn alliance_of_arms_gives_each_player_the_total() {
    let mut g = game_n(4);
    exhaust_lands(&mut g, 2);
    let a = hand(&mut g, 0, "Alliance of Arms");
    act(&mut g, Action::Cast(a));
    until_asked(&mut g);
    pays(&mut g, 0, 0, 1);
    pays(&mut g, 1, 1, 2);
    pays(&mut g, 3, 3, 0); // seat 2 has no mana: nothing to choose
    for p in 0..4 {
        assert_eq!(tokens(&g, p, "Soldier").len(), 3, "seat {p}");
    }
}

#[test]
fn shared_trauma_mills_everyone() {
    let mut g = game_n(4);
    let before: Vec<usize> = (0..4).map(|p| library(&g, p)).collect();
    let s = hand(&mut g, 0, "Shared Trauma");
    act(&mut g, Action::Cast(s));
    until_asked(&mut g);
    pays(&mut g, 0, 0, 2);
    pays(&mut g, 1, 2, 0);
    pays(&mut g, 2, 2, 0);
    pays(&mut g, 3, 2, 1);
    for p in 0..4 {
        assert_eq!(library(&g, p), before[p] - 3, "seat {p}");
    }
}

// ---- radiance ----

#[test]
fn bathe_in_light_protects_what_shares_a_color() {
    let mut g = game_n(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 2, "Llanowar Elves");
    let boots = put(&mut g, 2, "Swiftfoot Boots");
    attach(&mut g, boots, elves); // hexproof doesn't matter: only the bears are targeted
    let hawk = put(&mut g, 3, "Vampire Nighthawk");
    let memnite = put(&mut g, 0, "Memnite");
    let b = hand(&mut g, 0, "Bathe in Light");
    act(&mut g, Action::Cast(b));
    act(&mut g, Action::Target(at(bears)));
    until_asked(&mut g);
    assert_eq!(asked(&g), W4cTableAsk::ProtectionColor);
    act(&mut g, Action::Mode(3));
    let red = [false, false, false, true, false];
    assert_eq!(g.protection(bears), red);
    assert_eq!(g.protection(elves), red);
    assert_eq!(g.protection(hawk), [false; 5]);
    assert_eq!(g.protection(memnite), [false; 5]);
}

#[test]
fn cleansing_beam_hits_what_shares_a_color() {
    let mut g = game_n(4);
    let memnites = [0, 1].map(|p| put(&mut g, p, "Memnite"));
    let bears = put(&mut g, 2, "Grizzly Bears");
    let elves = put(&mut g, 3, "Llanowar Elves");
    let hawk = put(&mut g, 1, "Vampire Nighthawk");
    let first = hand(&mut g, 0, "Cleansing Beam");
    cast_with(&mut g, first, pick(vec![at(memnites[0])]));
    assert_eq!(zone(&g, memnites[0]), Zone::Graveyard);
    assert_eq!(
        zone(&g, memnites[1]),
        Zone::Battlefield,
        "a colorless one shares none"
    );
    let second = hand(&mut g, 0, "Cleansing Beam");
    cast_with(&mut g, second, pick(vec![at(bears)]));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, elves), Zone::Graveyard);
    assert_eq!(zone(&g, hawk), Zone::Battlefield);
    turn_of(&mut g, 4, 1);
    assert_eq!(zone(&g, hawk), Zone::Battlefield);
}

#[test]
fn radiance_does_nothing_when_its_target_is_gone() {
    for name in ["Bathe in Light", "Cleansing Beam"] {
        let mut g = game_n(4);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let elves = put(&mut g, 2, "Llanowar Elves");
        let r = hand(&mut g, 0, name);
        act(&mut g, Action::Cast(r));
        act(&mut g, Action::Target(at(bears)));
        murder(&mut g, bears);
        assert!(g.decision.is_none() && g.items.is_empty(), "{name} asks nothing");
        assert_eq!(zone(&g, r), Zone::Graveyard);
        assert_eq!(zone(&g, elves), Zone::Battlefield);
        assert_eq!(g.protection(elves), [false; 5]);
    }
}

// ---- searches ----

#[test]
fn tower_winder_searches_graveyard_and_library() {
    let mut g = game_n(2);
    let tower = graveyard(&mut g, 0, "Command Tower");
    graveyard(&mut g, 0, "Sol Ring");
    let deeper = top(&mut g, 0, "Command Tower");
    let w = hand(&mut g, 0, "Tower Winder");
    act(&mut g, Action::Cast(w));
    until_asked(&mut g);
    assert_eq!(asked(&g), W4cTableAsk::SearchLibraryToo);
    act(&mut g, Action::No);
    assert_eq!(asked(&g), W4cTableAsk::FromGraveyard);
    assert_eq!(offered(&g), vec![tower]);
    act(&mut g, Action::Pick(tower));
    assert_eq!(zone(&g, tower), Zone::Hand);
    assert_eq!(
        g.players[0].library.last(),
        Some(&deeper),
        "no search, no shuffle"
    );
    let again = hand(&mut g, 0, "Tower Winder");
    act(&mut g, Action::Cast(again));
    until_asked(&mut g);
    act(&mut g, Action::Yes);
    assert!(searching(&g));
    assert_eq!(offered(&g), vec![deeper]);
    let rest = library_but(&g, deeper);
    act(&mut g, Action::Pick(deeper));
    assert_eq!(zone(&g, deeper), Zone::Hand);
    assert_ne!(g.players[0].library, rest, "shuffled");
    assert!(g.decision.is_none(), "one card in all");
}

#[test]
fn delivery_moogle_finds_a_cheap_artifact() {
    let mut g = game_n(2);
    let ring = graveyard(&mut g, 0, "Sol Ring");
    graveyard(&mut g, 0, "Blightsteel Colossus");
    let stone = top(&mut g, 0, "Mind Stone");
    top(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Delivery Moogle");
    act(&mut g, Action::Cast(m));
    until_asked(&mut g);
    act(&mut g, Action::Yes);
    assert_eq!(offered(&g), vec![stone]);
    act(&mut g, Action::No);
    assert_eq!(asked(&g), W4cTableAsk::FromGraveyard);
    assert_eq!(offered(&g), vec![ring]);
    act(&mut g, Action::Pick(ring));
    assert_eq!(zone(&g, ring), Zone::Hand);
    assert_eq!(zone(&g, stone), Zone::Library);
}

#[test]
fn the_five_doctors_go_to_hand_or_battlefield() {
    for kicked in [false, true] {
        let mut g = game_with(2, 6);
        let there = top(&mut g, 0, "The Sixth Doctor");
        let here = graveyard(&mut g, 0, "The Twelfth Doctor");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let d = hand(&mut g, 0, "The Five Doctors");
        act(
            &mut g,
            if kicked {
                Action::CastKicked(d)
            } else {
                Action::Cast(d)
            },
        );
        until_asked(&mut g);
        act(&mut g, Action::Yes);
        assert_eq!(offered(&g), vec![there]);
        let rest = library_but(&g, there);
        act(&mut g, Action::Pick(there));
        assert_eq!(asked(&g), W4cTableAsk::FromGraveyard);
        assert_ne!(library_but(&g, there), rest, "shuffled");
        assert_eq!(offered(&g), vec![here]);
        assert_eq!(zone(&g, there), Zone::Library, "all of them together");
        act(&mut g, Action::Pick(here));
        let to = if kicked { Zone::Battlefield } else { Zone::Hand };
        assert_eq!((zone(&g, there), zone(&g, here)), (to, to));
        assert_eq!(zone(&g, bears), Zone::Graveyard);
    }
}

/// Seat 0's library without `c`, in order.
fn library_but(g: &Game, c: ObjId) -> Vec<ObjId> {
    let mut v = g.players[0].library.clone();
    v.retain(|&x| x != c);
    v
}

/// Whether `c` keeps its identity in every one of 20 guesses of what seat `p` can't see.
fn kept_in_guesses(g: &Game, p: usize, c: ObjId) -> bool {
    (0..20).all(|seed| {
        let mut guess = g.clone();
        guess.determinize(p, seed);
        guess.obj(c).def == g.obj(c).def
    })
}

#[test]
fn found_cards_waiting_in_the_library_keep_their_identity_in_a_guess() {
    let mut g = game_with(4, 6);
    let [a, b] = ["The Sixth Doctor", "The Twelfth Doctor"].map(|n| top(&mut g, 0, n));
    let unseen = top(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "The Twelfth Doctor");
    let d = hand(&mut g, 0, "The Five Doctors");
    act(&mut g, Action::Cast(d));
    until_asked(&mut g);
    assert!(!kept_in_guesses(&g, 0, a), "nobody has seen it yet");
    act(&mut g, Action::Yes);
    act(&mut g, Action::Pick(a));
    assert!(searching(&g));
    assert_eq!(offered(&g), vec![b]);
    assert!(kept_in_guesses(&g, 0, a), "found, while still searching");
    act(&mut g, Action::Pick(b));
    assert_eq!(asked(&g), W4cTableAsk::FromGraveyard);
    for p in 0..4 {
        assert!(kept_in_guesses(&g, p, a) && kept_in_guesses(&g, p, b), "seat {p}");
        assert!(!kept_in_guesses(&g, p, unseen), "seat {p}");
    }
}

#[test]
fn an_opposition_agent_takes_what_is_found_in_the_library() {
    let mut g = game_with(4, 6);
    put(&mut g, 1, "Opposition Agent");
    let there = top(&mut g, 0, "The Sixth Doctor");
    let here = graveyard(&mut g, 0, "The Twelfth Doctor");
    let d = hand(&mut g, 0, "The Five Doctors");
    act(&mut g, Action::Cast(d));
    until_asked(&mut g);
    act(&mut g, Action::Yes);
    assert_eq!(offered(&g), vec![there]);
    act(&mut g, Action::Pick(there));
    assert_eq!(zone(&g, there), Zone::Exile);
    let whose = g.obj(there).playable.map(|p| p.0);
    assert_eq!(whose, Some(1), "the Agent's controller's");
    assert_eq!(asked(&g), W4cTableAsk::FromGraveyard);
    act(&mut g, Action::Pick(here));
    assert_eq!((zone(&g, there), zone(&g, here)), (Zone::Exile, Zone::Hand));

    let mut g = game_n(4);
    put(&mut g, 1, "Opposition Agent");
    let b = put(&mut g, 0, "Boreas Charger");
    put(&mut g, 2, "Forest");
    murder(&mut g, b);
    assert!(searching(&g));
    let c = offered(&g)[0];
    let cards = g.players[0].hand.len();
    act(&mut g, Action::Pick(c));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Exile);
    assert_eq!(g.players[0].hand.len(), cards);
}

#[test]
fn canoptek_wraith_fetches_basics_named_like_your_land() {
    for basic in [true, false] {
        let mut g = game_n(2);
        let w = put(&mut g, 0, "Canoptek Wraith");
        let tower = put(&mut g, 0, "Command Tower");
        let blocker = put(&mut g, 1, "Grizzly Bears");
        let islands = [0, 1, 2].map(|_| top(&mut g, 0, "Island"));
        let second = top(&mut g, 0, "Command Tower");
        attack(&mut g, w, 1);
        until(&mut g, |g| {
            assert!(
                !can(g, Action::Block { blocker, attacker: w }),
                "can't be blocked"
            );
            matches!(g.decision, Some(Decision::LaneW4cTable(_)))
        });
        assert_eq!(asked(&g), W4cTableAsk::PayAndSacrifice);
        act(&mut g, Action::Yes);
        assert_eq!(zone(&g, w), Zone::Graveyard);
        assert_eq!(asked(&g), W4cTableAsk::LandToMatch);
        let mine = named(&g, 0, "Island")[0];
        assert!(offered(&g).contains(&mine) && offered(&g).contains(&tower));
        act(&mut g, Action::Pick(if basic { mine } else { tower }));
        assert!(searching(&g));
        if basic {
            assert_eq!(offered(&g), islands.to_vec());
            act(&mut g, Action::Pick(islands[0]));
            act(&mut g, Action::Pick(islands[2]));
            let there = |c: ObjId| zone(&g, c) == Zone::Battlefield && g.obj(c).tapped;
            assert!(there(islands[0]) && there(islands[2]));
            assert_eq!(zone(&g, islands[1]), Zone::Library, "up to two");
        } else {
            assert_eq!(
                g.legal_actions(),
                vec![Action::No],
                "not a basic land: {second:?}"
            );
            act(&mut g, Action::No);
        }
        assert!(g.decision.is_none());
    }
}

#[test]
fn boreas_charger_catches_up_on_lands() {
    let mut g = game_n(4);
    let b = put(&mut g, 0, "Boreas Charger");
    put(&mut g, 1, "Forest");
    for _ in 0..3 {
        put(&mut g, 2, "Forest");
    }
    murder(&mut g, b);
    assert_eq!(asked(&g), W4cTableAsk::OpponentWithMoreLands);
    let players = vec![Action::ChoosePlayer(1), Action::ChoosePlayer(2)];
    assert_eq!(g.legal_actions(), players);
    let cards = g.players[0].hand.len();
    act(&mut g, Action::ChoosePlayer(2));
    for left in [3, 2, 1] {
        assert!(matches!(g.decision, Some(Decision::Search { left: n, .. }) if n == left));
        let c = offered(&g)[0];
        act(&mut g, Action::Pick(c));
    }
    assert_eq!(asked(&g), W4cTableAsk::OntoBattlefield);
    let found = offered(&g);
    assert_eq!(found.len(), 3);
    act(&mut g, Action::Pick(found[1]));
    assert_eq!(zone(&g, found[1]), Zone::Battlefield);
    assert!(g.obj(found[1]).tapped);
    assert_eq!((zone(&g, found[0]), zone(&g, found[2])), (Zone::Hand, Zone::Hand));
    assert_eq!(g.players[0].hand.len(), cards + 2);
}

#[test]
fn boreas_charger_is_its_last_controllers() {
    let mut g = game_n(2);
    let b = put(&mut g, 0, "Boreas Charger");
    g.objects[b.0 as usize].controller = 1;
    put(&mut g, 0, "Forest");
    murder(&mut g, b);
    assert!(searching(&g));
    assert_eq!(g.pending, Pending::Decide(1), "one land behind, one Plains");
    let c = offered(&g)[0];
    act(&mut g, Action::Pick(c));
    assert_eq!(zone(&g, c), Zone::Battlefield);
    assert_eq!(g.obj(c).controller, 1);
}

// ---- targets another player chooses ----

#[test]
fn bladegriff_prototype_lets_the_player_it_hit_choose() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Bladegriff Prototype");
    let rings: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Sol Ring")).collect();
    attack(&mut g, b, 2);
    until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.pending, Pending::ChooseTarget(2));
    assert_eq!(
        object_targets(&g),
        rings[1..].to_vec(),
        "your opponents' nonlands"
    );
    act(&mut g, Action::Target(at(rings[3])));
    main2(&mut g);
    let there: Vec<bool> = rings.iter().map(|&r| zone(&g, r) == Zone::Battlefield).collect();
    assert_eq!(there, vec![true, true, true, false]);
}

#[test]
fn bladegriff_prototype_has_another_opponent_choose_for_one_who_left() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Bladegriff Prototype");
    let ring = put(&mut g, 1, "Sol Ring");
    g.players[2].life = 3; // the hit kills seat 2
    attack(&mut g, b, 2);
    until_asked(&mut g);
    assert_eq!(asked(&g), W4cTableAsk::WhoChoosesTarget);
    assert_eq!(g.pending, Pending::Decide(0));
    let players = vec![Action::ChoosePlayer(1), Action::ChoosePlayer(3)];
    assert_eq!(g.legal_actions(), players);
    act(&mut g, Action::ChoosePlayer(3));
    assert_eq!(g.pending, Pending::ChooseTarget(3));
    g.concede(3); // and that one leaves while choosing: only seat 1 is left
    assert_eq!(g.pending, Pending::ChooseTarget(1));
    act(&mut g, Action::Target(at(ring)));
    main2(&mut g);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
}

#[test]
fn mogg_assassin_flips_between_two_players_choices() {
    let mut g = game_n(4);
    let m = put(&mut g, 0, "Mogg Assassin");
    let (mut won, mut lost) = (0, 0);
    for _ in 0..40 {
        g.objects[m.0 as usize].tapped = false;
        let bears = put(&mut g, 2, "Grizzly Bears");
        let angel = put(&mut g, 0, "Serra Angel");
        act(&mut g, Action::Activate(m, 0));
        assert_eq!(g.pending, Pending::ChooseTarget(0));
        assert!(!object_targets(&g).contains(&angel) && object_targets(&g).contains(&bears));
        act(&mut g, Action::Target(at(bears)));
        assert_eq!(g.pending, Pending::ChooseTarget(2), "that opponent chooses");
        let offer = object_targets(&g);
        assert!(offer.contains(&angel) && offer.contains(&bears) && offer.contains(&m));
        act(&mut g, Action::Target(at(angel)));
        assert!(g.obj(m).tapped);
        settle(&mut g);
        let gone = [bears, angel].map(|x| zone(&g, x) == Zone::Graveyard);
        assert!(gone[0] != gone[1], "exactly one of them: {gone:?}");
        won += gone[0] as u32;
        lost += gone[1] as u32;
        if won > 0 && lost > 0 {
            return;
        }
    }
    panic!("won {won}, lost {lost}");
}

// ---- cards in graveyards can't be targets ----

#[test]
fn ground_seal_stops_graveyard_targets() {
    let mut g = game_n(4);
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let r = hand(&mut g, 0, "Regrowth");
    assert!(can(&g, Action::Cast(r)));
    let drawn = top(&mut g, 0, "Sol Ring");
    let seal = hand(&mut g, 0, "Ground Seal");
    cast_with(&mut g, seal, first);
    assert_eq!(zone(&g, drawn), Zone::Hand);
    assert!(!can(&g, Action::Cast(r)), "no legal target");
    let digger = hand(&mut g, 0, "Eternal Witness");
    cast_with(&mut g, digger, yes_or_first);
    assert_eq!(zone(&g, bears), Zone::Graveyard, "its trigger is removed");
    // One that is a target already is an illegal one as the spell resolves.
    let mut h = game_n(2);
    let bears = graveyard(&mut h, 0, "Grizzly Bears");
    let r = hand(&mut h, 0, "Regrowth");
    act(&mut h, Action::Cast(r));
    act(&mut h, Action::Target(at(bears)));
    put(&mut h, 1, "Ground Seal");
    settle(&mut h);
    assert_eq!(zone(&h, bears), Zone::Graveyard);
    assert_eq!(zone(&h, r), Zone::Graveyard);
}

/// "That card" in a graveyard isn't a target (CR 115.10a): discard triggers work as ever.
#[test]
fn guarded_graveyards_do_not_stop_abilities_about_that_card() {
    for guard in ["Ground Seal", "Dennick, Pious Apprentice"] {
        for (watcher, seat) in [("Waste Not", 0), ("Necropotence", 2)] {
            let mut g = game_n(4);
            put(&mut g, 1, guard);
            put(&mut g, seat, watcher);
            let r = hand(&mut g, 0, "Regrowth");
            graveyard(&mut g, 0, "Sol Ring");
            assert!(!can(&g, Action::Cast(r)), "{guard} guards");
            let bears: Vec<ObjId> = (1..4).map(|q| hand(&mut g, q, "Grizzly Bears")).collect();
            let syphon = hand(&mut g, 0, "Syphon Mind");
            cast_with(&mut g, syphon, |g: &Game| {
                let l = g.legal_actions();
                let bear = bears.iter().map(|&b| Action::Discard(b)).find(|a| l.contains(a));
                bear.unwrap_or(l[0])
            });
            let zones: Vec<Zone> = bears.iter().map(|&b| zone(&g, b)).collect();
            if watcher == "Waste Not" {
                assert_eq!(zones, [Zone::Graveyard; 3]);
                assert_eq!(tokens(&g, 0, "Zombie").len(), 3, "{guard}");
            } else {
                // Only seat 2's own discard.
                assert_eq!(zones, [Zone::Graveyard, Zone::Exile, Zone::Graveyard], "{guard}");
            }
        }
    }
}

#[test]
fn dennick_guards_graveyards_then_investigates_from_the_other_side() {
    let mut g = game_with(4, 8);
    let front = put(&mut g, 2, "Dennick, Pious Apprentice");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let r = hand(&mut g, 0, "Regrowth");
    assert!(!can(&g, Action::Cast(r)), "anyone's spells");
    murder(&mut g, front);
    assert_eq!(zone(&g, front), Zone::Graveyard, "the front face dies");
    assert!(can(&g, Action::Cast(r)));

    let d = graveyard(&mut g, 0, "Dennick, Pious Apprentice");
    let l = g.legal_actions();
    let disturb = l
        .into_iter()
        .find(|a| matches!(a, Action::CastFromGraveyardAs(c, _) if *c == d));
    act(&mut g, disturb.expect("disturb"));
    settle(&mut g);
    assert_eq!(g.def_of(d).name, "Dennick, Pious Apparition");
    assert!(g.keywords(d).has(Keywords::FLYING));
    assert!(can(&g, Action::Cast(r)), "the back face doesn't guard {bears:?}");
    let prey: Vec<ObjId> = (0..3).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
    murder(&mut g, prey[0]);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1, "anyone's creature card");
    murder(&mut g, prey[1]);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1, "once each turn");
    turn_of(&mut g, 7, 0);
    murder(&mut g, prey[2]);
    assert_eq!(tokens(&g, 0, "Clue").len(), 2);
    murder(&mut g, d);
    assert_eq!(zone(&g, d), Zone::Exile);
}

// ---- as many targets as a count ----

#[test]
fn ravenous_gigantotherium_divides_its_power_and_is_hit_back() {
    let mut g = game_n(4);
    let memnite = put(&mut g, 0, "Memnite");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let elves = put(&mut g, 2, "Llanowar Elves");
    let dreadmaw = put(&mut g, 3, "Colossal Dreadmaw");
    let r = hand(&mut g, 0, "Ravenous Gigantotherium");
    act(&mut g, Action::Cast(r));
    until(&mut g, |g| matches!(g.decision, Some(Decision::Devour { .. })));
    act(&mut g, Action::Pick(memnite));
    until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.power(r), 6, "devour 3");
    for x in [bears, elves, dreadmaw] {
        act(&mut g, Action::Target(at(x)));
    }
    act(&mut g, Action::No);
    assert_eq!(g.pending, Pending::Divide(0));
    assert_eq!(g.legal_actions().len(), 4, "1 to 4: the others need 1 each");
    act(&mut g, Action::Amount(2));
    act(&mut g, Action::Amount(1));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, elves), Zone::Graveyard);
    assert_eq!(zone(&g, dreadmaw), Zone::Battlefield, "dealt 3");
    assert_eq!(zone(&g, r), Zone::Graveyard, "dealt 2, 1 and 6");
}

#[test]
fn ravenous_gigantotherium_has_at_most_its_power_in_targets() {
    let mut g = game_n(2);
    let elves: Vec<ObjId> = (0..4).map(|_| put(&mut g, 1, "Llanowar Elves")).collect();
    let r = hand(&mut g, 0, "Ravenous Gigantotherium");
    act(&mut g, Action::Cast(r));
    until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert!(can(&g, Action::No), "up to");
    for &x in &elves[..3] {
        act(&mut g, Action::Target(at(x)));
    }
    assert_eq!(g.legal_actions(), vec![Action::No], "X is 3");
    act(&mut g, Action::No);
    settle(&mut g);
    let dead = elves.iter().filter(|&&x| zone(&g, x) == Zone::Graveyard).count();
    assert_eq!(dead, 3);
    assert_eq!(zone(&g, r), Zone::Graveyard, "each dealt it 1");
}

#[test]
fn glissas_retriever_returns_a_card_for_each_corrupted_opponent() {
    let mut g = game_n(4);
    let x = put(&mut g, 0, "Glissa's Retriever");
    let cards = ["Grizzly Bears", "Sol Ring", "Forest"].map(|n| graveyard(&mut g, 0, n));
    let theirs = graveyard(&mut g, 1, "Sol Ring");
    for (p, n) in [(1, 3), (2, 2), (3, 5)] {
        g.players[p].poison = n;
    }
    murder(&mut g, x);
    assert_eq!(zone(&g, x), Zone::Exile);
    assert_eq!(g.pending, Pending::ChooseTarget(0));
    let offer = object_targets(&g);
    assert!(cards.iter().all(|c| offer.contains(c)) && !offer.contains(&theirs) && !offer.contains(&x));
    assert!(can(&g, Action::No), "up to");
    act(&mut g, Action::Target(at(cards[0])));
    act(&mut g, Action::Target(at(cards[2])));
    assert_eq!(g.legal_actions(), vec![Action::No], "X is 2");
    act(&mut g, Action::No);
    settle(&mut g);
    let zones = cards.map(|c| zone(&g, c));
    assert_eq!(zones, [Zone::Hand, Zone::Graveyard, Zone::Hand]);
}

#[test]
fn glissas_retriever_is_exiled_with_nobody_corrupted() {
    let mut g = game_n(2);
    let x = put(&mut g, 0, "Glissa's Retriever");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    murder(&mut g, x);
    assert_eq!(zone(&g, x), Zone::Exile);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert!(g.items.is_empty());
}
