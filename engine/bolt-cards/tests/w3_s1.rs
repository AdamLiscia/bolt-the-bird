//! Cards push 3, Standard lane S1. Scripts in src/scripts/w3_s1.rs. Helpers copied from tests/w2_l8.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.

#[test]
fn every_lane_w3_s1_card_is_supported() {
    // Parked, one line per card:
    // Captain Jean-Luc Picard: needs search to battlefield with charge counters — a Spacecraft card that enters with seven charge counters, and a "creature or Spacecraft spell" cast trigger
    // Death Is Irrelevant: needs assimilate — a creature card from any graveyard, +1/+1 counter, Borg artifact creature losing its other creature types
    // Captain Benjamin Sisko: needs dilemma — count of dilemmas faced this turn, and free casts capped by the number of Officers you control
    // Kai Winn, Faithless Leader: needs chosen card name — a trigger on opponents casting or activating the chosen name
    // Captain Jonathan Archer: needs token — Porthos, a legendary 1/1 green Dog creature (named Porthos); also X = creature types among non-Borg creatures you control
    // All Good Things...: needs linked exile — exile a card from hand with the Saga, then check a shared card type
    // Mirror Universe Intrusion: needs copy token with menace — and one for each creature an opponent controls
    // Conquest Mission: needs condition on resolution — a trigger that makes two tokens instead of one once it has six quest counters
    // Energize: needs beam me up — an alternative graveyard cost that returns a creature you control
    // Those Old Scientists: needs shuffle target cards into owners' libraries — chapter III's up to two target cards in graveyards
    // Exploratory Mission: needs exile until a nonland card playable this turn — then {R}{R} at five quest counters
    // Sarcophagus, Ship of the Dead: needs condition source isn't a creature — for its "whenever a creature dies" charge trigger
    // Hologram Stalker: needs token — Illusion, colorless, artifact creature, 3/3, no abilities; and a once-each-turn leaves-graveyard trigger on every turn
    // Seven of Nine: needs dilemma — a "whenever you face a dilemma" trigger
    // Sickbay: needs counters equal to life gained this turn — X = one plus the life you gained this turn on a target
    // Pure Energy: needs beam me up — an alternative graveyard cost that returns a creature you control
    // Melkotian Adjudicator: needs dilemma — a "whenever you face a dilemma" trigger
    // Eject the Warp Core: needs kicker sacrifice an artifact or creature — core has only "Kicker—Sacrifice a creature"
    // Stray from History: needs target filter creature and/or Spacecraft card — a graveyard filter by card type or subtype
    // I'm a Doctor, Not a . . .: needs target loses its other creature types — becomes a Doctor until end of turn
    // Darklight Phoenix: needs condition two or more creatures died this turn — only "a creature died" exists
    // Ajani Unrelenting: needs token — Cadet (Wizard Soldier), colorless, creature, 2/2, no abilities; and a "whenever you activate a loyalty ability" trigger
    // Cruel Calculations: needs cards milled this turn count — draw X, X the cards target player's library put into their graveyard this turn
    // Master of Barbs: needs batch trigger — "one or more opponents are dealt noncombat damage" (the engine's triggers once per opponent and per damage event)
    // Verdant Kraken: needs token — Forest Tentacle, green, land creature, 3/3, "{T}: Add {G}." from the Forest type
    // Tenured Tethermage: needs token — Heartwood, red and green, artifact, "{T}: Add {R} or {G}."
    // Jace, Reality Sculptor: needs empower Jace X — X the Islands you control; also exile all but the bottom card and a loyalty total condition
    // Heartwood Crafter // Soul Tether: needs restricted mana — "can't be spent to cast spells from your hand"
    // Hexhaven Dueling Arena: needs prepare a target creature — core prepares only the source
    // Tomik, Orzhov Lawmage: needs attack limit on planeswalkers — no more than one attacker per planeswalker
    // Pia, Determined Rebuilder: needs target gets +X/+0 per artifact — X the artifacts you control
    // Way of the Wildspeaker: needs token — Beast, green, creature, 4/4, trample
    // Sphinx's Approach: needs exile this spell and four named cards from your graveyard — then a Sphinx creature to the battlefield (core has the Dragon version only)
    // Living Library: needs owner shuffles target into library — without the Chaos Warp reveal
    for name in bolt_cards::scripts::W3_S1_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn at(x: ObjId) -> Target {
    Target::Object(x)
}

/// Casts `card` in mode `mode`, taking the targets in `want` when offered (else the first answer).
fn modal(g: &mut Game, card: ObjId, mode: u8, want: Vec<Target>) {
    act(g, Action::CastModal(card, mode));
    run(g, pick(want));
}

/// Answers a mode choice with `mode`, then like `pick`.
fn mode_pick(mode: usize, want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        let l = g.legal_actions();
        if l.iter().all(|a| matches!(a, Action::Mode(_))) {
            return Action::Mode(mode as u8);
        }
        p(g)
    }
}

/// Puts `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Plays on to the next turn's first main phase.
fn next_turn(g: &mut Game) {
    let t = g.turn;
    advance(g, |g| g.turn > t && g.step == Step::Main1 && g.items.is_empty());
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

#[test]
fn janeway_and_other_creatures_explore() {
    let mut g = game2();
    on_top(&mut g, 0, "Plains");
    let j = hand(&mut g, 0, "Captain Kathryn Janeway");
    let h = hand_len(&g, 0);
    cast_with(&mut g, j, first);
    assert_eq!(hand_len(&g, 0), h, "Janeway explored a land into hand");
    assert_eq!(counters(&g, j), 0);
    on_top(&mut g, 0, "Divination");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(
        (counters(&g, b), counters(&g, j)),
        (1, 0),
        "the Bears explored, not Janeway"
    );
    for _ in 0..2 {
        let l = hand(&mut g, 0, "Plains");
        act(&mut g, Action::PlayLand(l));
    }
    let l = hand(&mut g, 0, "Plains");
    assert!(
        !g.legal_actions().contains(&Action::PlayLand(l)),
        "one additional land only"
    );
}

#[test]
fn troubling_tribbles_copies_itself_each_upkeep() {
    let mut g = game2();
    let t = put(&mut g, 0, "Troubling Tribbles");
    turn_of(&mut g, 4, 1);
    assert_eq!(
        named(&g, 0, "Troubling Tribbles").len(),
        1,
        "not on the opponent's upkeep"
    );
    turn_of(&mut g, 5, 0);
    assert_eq!(named(&g, 0, "Troubling Tribbles").len(), 2);
    assert!(!g.is_token(t));
    assert!(g.def_of(t).cant_block);
}

#[test]
fn tpol_stuns_up_to_one_or_counters_an_ability() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let t = hand(&mut g, 0, "Subcommander T'Pol");
    cast_with(&mut g, t, mode_pick(1, vec![at(b)]));
    assert!(g.obj(b).tapped);
    assert_eq!(g.obj(b).stun, 1);
    let mut g = game2();
    let s = put(&mut g, 0, "Tal Shiar Analyst");
    let t = hand(&mut g, 0, "Subcommander T'Pol");
    let before = life(&g)[1];
    act(&mut g, Action::Activate(s, 0));
    act(&mut g, Action::Cast(t));
    run(&mut g, mode_pick(0, vec![at(s)]));
    assert_eq!(life(&g)[1], before, "the ping was countered");
}

#[test]
fn encounter_the_unknown_exiles_two_or_shoots() {
    let mut g = game2();
    let a = on_top(&mut g, 0, "Plains");
    let b = on_top(&mut g, 0, "Divination");
    let c = hand(&mut g, 0, "Encounter the Unknown");
    modal(&mut g, c, 0, vec![]);
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Exile, Zone::Exile));
    assert!(g.legal_actions().contains(&Action::PlayLand(a)));
    turn_of(&mut g, 5, 0);
    assert!(
        g.legal_actions().contains(&Action::PlayLand(a)),
        "until the end of your next turn"
    );
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Encounter the Unknown");
    modal(&mut g, c, 1, vec![]);
    assert_eq!(life(&g), vec![38, 38]);
    assert_eq!(zone(&g, mine), Zone::Graveyard);
}

#[test]
fn federation_outpost_triggers_only_untapped() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Federation Outpost");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, mode_pick(0, vec![]));
    assert!(!g.obj(l).tapped);
    assert_eq!(life(&g)[0], 42);
    let mut g = game_with(2, 0);
    let l = hand(&mut g, 0, "Federation Outpost");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert_eq!(life(&g)[0], 40, "no trigger when it enters tapped");
}

#[test]
fn test_of_conviction_grows_the_team_or_draws() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Test of Conviction");
    modal(&mut g, c, 0, vec![]);
    assert_eq!((g.power(a), g.power(b)), (3, 2));
    let c = hand(&mut g, 0, "Test of Conviction");
    let (h0, h1) = (hand_len(&g, 0), hand_len(&g, 1));
    modal(&mut g, c, 1, vec![Target::Player(1)]);
    assert_eq!((hand_len(&g, 0), hand_len(&g, 1)), (h0 + 1, h1 + 1));
}

#[test]
fn dghor_shrinks_the_others_or_makes_each_player_sacrifice() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let d = hand(&mut g, 0, "D'Ghor Bloodletter");
    cast_with(&mut g, d, mode_pick(0, vec![]));
    assert_eq!((g.power(a), g.power(b), g.power(d)), (1, 1, 2));
    let mut g = game2();
    let (_, b) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let d = hand(&mut g, 0, "D'Ghor Bloodletter");
    cast_with(&mut g, d, mode_pick(1, vec![]));
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(g.creatures(0).count(), 1, "one of my two");
}

#[test]
fn storied_veteran_comes_back_once() {
    let mut g = game2();
    let v = graveyard(&mut g, 0, "Storied Veteran");
    assert!(g.def_of(v).cant_block);
    act(&mut g, Action::CastFromGraveyard(v));
    settle(&mut g);
    assert_eq!(zone(&g, v), Zone::Battlefield);
    let c = hand(&mut g, 0, "Theorix Charm");
    modal(&mut g, c, 1, vec![at(v)]);
    assert_eq!(zone(&g, v), Zone::Exile, "the finality counter");
}

#[test]
fn test_of_courage_exiles_a_card_or_destroys_a_small_permanent() {
    let mut g = game2();
    let x = graveyard(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Test of Courage");
    modal(&mut g, c, 0, vec![at(x)]);
    assert_eq!(zone(&g, x), Zone::Exile);
    assert_eq!(life(&g)[0], 42);
    let (small, small2) = (put(&mut g, 1, "Manalith"), put(&mut g, 1, "Manalith"));
    let big = put(&mut g, 1, "Gilded Lotus");
    let c = hand(&mut g, 0, "Test of Courage");
    act(&mut g, Action::CastModal(c, 1));
    let t = object_targets(&g);
    assert!(
        t.contains(&small) && t.contains(&small2) && !t.contains(&big),
        "mana value 3 or less"
    );
    run(&mut g, pick(vec![at(small)]));
    assert_eq!(
        (zone(&g, small), zone(&g, big)),
        (Zone::Graveyard, Zone::Battlefield)
    );
}

#[test]
fn duras_sisters_leave_a_hasty_klingon() {
    let mut g = game2();
    let d = put(&mut g, 0, "The Duras Sisters");
    let c = hand(&mut g, 0, "Theorix Charm");
    modal(&mut g, c, 1, vec![at(d)]);
    let t = tokens(&g, 0, "Klingon Warrior");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (2, 1));
    assert!(g.keywords(t[0]).has(Keywords::HASTE));
}

#[test]
fn andromedan_automatons_find_every_copy_or_none() {
    for take in [true, false] {
        let mut g = game2();
        for _ in 0..3 {
            on_top(&mut g, 0, "Andromedan Automatons");
        }
        let a = hand(&mut g, 0, "Andromedan Automatons");
        let h = hand_len(&g, 0);
        cast_with(&mut g, a, |g: &Game| {
            let l = g.legal_actions();
            if let Some(&p) = l.iter().find(|a| matches!(a, Action::Pick(_))) {
                return p;
            }
            if take {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(hand_len(&g, 0), h - 1 + if take { 3 } else { 0 });
    }
}

#[test]
fn prime_directive_counters_or_stuns() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Consider the Prime Directive");
    let h = hand_len(&g, 0);
    modal(&mut g, c, 1, vec![at(b)]);
    assert_eq!((g.obj(b).tapped, g.obj(b).stun, hand_len(&g, 0)), (true, 1, h));
    // The opponent has two of five lands left: they can't pay {3}.
    let mut g = game_with(2, 1);
    turn_of(&mut g, 4, 1);
    let x = hand(&mut g, 1, "Divination");
    let c = hand(&mut g, 0, "Consider the Prime Directive");
    act(&mut g, Action::Cast(x));
    act(&mut g, Action::PassPriority);
    let h = hand_len(&g, 1);
    modal(&mut g, c, 0, vec![at(x)]);
    assert_eq!(hand_len(&g, 1), h, "countered");
}

fn landcycles(name: &str) {
    let mut g = game2();
    on_top(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, name);
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        *l.iter().find(|a| matches!(a, Action::Pick(_))).unwrap_or(&l[0])
    });
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h, "itself out, a basic in");
}

#[test]
fn horta_landcycles() {
    landcycles("Horta");
    let mut g = game2();
    let h = put(&mut g, 0, "Horta");
    assert!(g.keywords(h).has(Keywords::TRAMPLE));
}

#[test]
fn tal_shiar_analyst_pings_and_untaps() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tal Shiar Analyst");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 39]);
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert!(g.obj(t).tapped, "a creature spell doesn't untap it");
    let c = hand(&mut g, 0, "Divination");
    cast_with(&mut g, c, first);
    assert!(!g.obj(t).tapped);
}

#[test]
fn cybernetic_specialist_surveils_and_tucks_a_card() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Cybernetic Specialist");
    act(&mut g, Action::Cast(c));
    let mut surveiled = false;
    run(&mut g, |g: &Game| {
        surveiled |= matches!(g.decision, Some(Decision::Surveil { .. }));
        g.legal_actions()[0]
    });
    assert!(surveiled);
    g.objects[c.0 as usize].since_turn = 0;
    let (x, y) = (
        graveyard(&mut g, 0, "Divination"),
        graveyard(&mut g, 0, "Divination"),
    );
    let theirs = graveyard(&mut g, 1, "Divination");
    act(&mut g, Action::Activate(c, 0));
    let t = object_targets(&g);
    assert!(t.contains(&y) && !t.contains(&theirs));
    run(&mut g, pick(vec![at(x)]));
    assert_eq!(g.players[0].library[0], x, "on the bottom");
}

#[test]
fn orion_enters_tapped_and_gains_a_life() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Orion");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert_eq!(life(&g)[0], 41);
}

#[test]
fn denzilore_grows_the_team_on_surveil() {
    let mut g = game2();
    let d = put(&mut g, 0, "Denzilore Fatehold");
    let (b, x) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let c = hand(&mut g, 0, "Cybernetic Specialist");
    cast_with(&mut g, c, first);
    assert_eq!((counters(&g, d), counters(&g, b), counters(&g, x)), (1, 1, 0));
    assert!(g.keywords(d).has(Keywords::FLASH) && g.keywords(d).has(Keywords::FLYING));
}

#[test]
fn lichs_relic_destroys_only_if_paid() {
    for pay in [true, false] {
        let mut g = game2();
        let b = put(&mut g, 1, "Grizzly Bears");
        let mine = put(&mut g, 0, "Grizzly Bears");
        let r = hand(&mut g, 0, "Lich's Relic");
        act(&mut g, Action::Cast(r));
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            let t = Action::Target(at(b));
            if l.contains(&t) {
                assert!(!l.contains(&Action::Target(at(mine))));
                t
            } else if pay {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(zone(&g, b) == Zone::Graveyard, pay);
        act(&mut g, Action::Activate(r, 0));
        run(&mut g, pick(vec![at(mine)]));
        assert_eq!((g.power(mine), g.toughness(mine)), (4, 3));
    }
}

#[test]
fn generous_revival_returns_a_small_creature_bigger() {
    let mut g = game2();
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    let big = graveyard(&mut g, 0, "Horta");
    let c = hand(&mut g, 0, "Generous Revival");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&big));
        g.legal_actions()[0]
    });
    assert_eq!((zone(&g, b), g.power(b)), (Zone::Battlefield, 3));
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, pick(vec![at(b)]));
    assert_eq!((g.power(b), zone(&g, c)), (3, Zone::Exile));
}

#[test]
fn multiply_by_zero_keeps_counters() {
    let mut g = game2();
    let (a, b) = (put(&mut g, 1, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    g.objects[b.0 as usize].counters = 1;
    for x in [a, b] {
        let c = hand(&mut g, 0, "Multiply by Zero");
        cast_with(&mut g, c, pick(vec![at(x)]));
    }
    assert_eq!(zone(&g, a), Zone::Graveyard);
    assert_eq!((g.power(b), g.toughness(b)), (1, 1));
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(b), 3);
}

#[test]
fn konstrari_charm_modes() {
    let mut g = game2();
    let bird = put(&mut g, 1, "Birds of Paradise");
    let c = hand(&mut g, 0, "Konstrari Charm");
    modal(&mut g, c, 0, vec![at(bird)]);
    assert_eq!(zone(&g, bird), Zone::Graveyard);
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Konstrari Charm");
    modal(&mut g, c, 1, vec![at(b)]);
    assert_eq!(g.power(b), 4);
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    let c = hand(&mut g, 0, "Konstrari Charm");
    act(&mut g, Action::CastModal(c, 2));
    let pool = g.players[0].pool.len();
    while !g.items.is_empty() {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.players[0].pool.len(), pool + 3, "three colorless mana");
}

#[test]
fn theorix_charm_modes() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Theorix Charm");
    modal(&mut g, c, 1, vec![at(b)]);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    let c = hand(&mut g, 0, "Theorix Charm");
    let (h, gy) = (hand_len(&g, 0), g.players[0].graveyard.len());
    modal(&mut g, c, 2, vec![]);
    assert_eq!((hand_len(&g, 0), g.players[0].graveyard.len()), (h, gy + 4));
    let x = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Theorix Charm");
    act(&mut g, Action::Cast(x));
    assert!(
        !g.legal_actions().contains(&Action::CastModal(c, 0)),
        "a creature spell is no target"
    );
}

#[test]
fn proft_draws_only_if_paid() {
    for pay in [true, false] {
        let mut g = game2();
        let p = put(&mut g, 0, "Proft, Consulting Detective");
        let c = hand(&mut g, 0, "Cybernetic Specialist");
        let h = hand_len(&g, 0);
        cast_with(&mut g, c, if pay { yes_or_first } else { no_or_first });
        assert_eq!(
            (counters(&g, p), hand_len(&g, 0)),
            if pay { (1, h) } else { (0, h - 1) }
        );
    }
}

#[test]
fn gallia_returns_by_exiling_another_creature_card() {
    let mut g = game2();
    let x = graveyard(&mut g, 0, "Gallia, Tragic Host");
    let offered = |g: &Game| {
        let l = g.legal_actions();
        l.iter()
            .any(|a| matches!(a, Action::Activate(y, _) | Action::ActivateWith(y, _, _) if *y == x))
    };
    assert!(!offered(&g), "not by exiling herself");
    let b = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(x, 0, b));
    settle(&mut g);
    assert_eq!((zone(&g, b), zone(&g, x)), (Zone::Exile, Zone::Battlefield));
    assert_eq!((g.obj(x).tapped, g.power(x)), (true, 3));
}

#[test]
fn way_of_the_necromancer_adds_loyalty_on_deaths() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let w = hand(&mut g, 0, "Way of the Necromancer");
    cast_with(&mut g, w, first);
    let j = tokens(&g, 0, "Jace")[0];
    assert_eq!(g.obj(j).loyalty, 2);
    for (x, n) in [(theirs, 2), (b, 3)] {
        let c = hand(&mut g, 0, "Theorix Charm");
        modal(&mut g, c, 1, vec![at(x)]);
        assert_eq!(g.obj(j).loyalty, n);
    }
}

#[test]
fn ghalta_costs_less_and_shares_trample() {
    let mut g = game_with(2, 1);
    let c = hand(&mut g, 0, "Ghalta the Unstoppable");
    assert!(
        !g.legal_actions().contains(&Action::Cast(c)),
        "five lands for nine mana"
    );
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 2;
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert!(g.keywords(b).has(Keywords::TRAMPLE) && g.keywords(c).has(Keywords::TRAMPLE));
}

#[test]
fn campus_crier_empowers_from_the_graveyard() {
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Campus Crier");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(zone(&g, c), Zone::Exile);
    assert_eq!(g.obj(tokens(&g, 0, "Jace")[0]).loyalty, 2);
    let c = put(&mut g, 0, "Campus Crier");
    assert!(!g.legal_actions().contains(&Action::Activate(c, 0)));
}

#[test]
fn hortimancer_grows_on_life_and_has_ward() {
    let mut g = game2();
    let h = put(&mut g, 0, "Unflinching Hortimancer");
    assert!(g.def_of(h).ward.is_some());
    let l = hand(&mut g, 0, "Orion");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(counters(&g, h), 1);
}

#[test]
fn rampart_hunter_pumps_a_target() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let r = hand(&mut g, 0, "Rampart Hunter");
    cast_with(&mut g, r, pick(vec![at(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (4, 4));
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH));
    next_turn(&mut g);
    assert_eq!(g.power(b), 2);
    assert!(!g.keywords(b).has(Keywords::DEATHTOUCH));
}

#[test]
fn awaken_the_inferno_burns_and_grows() {
    landcycles("Awaken the Inferno");
    let mut g = game2();
    let (mine, x) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Horta"));
    let c = hand(&mut g, 0, "Awaken the Inferno");
    cast_with(&mut g, c, pick(vec![at(x), at(mine)]));
    assert_eq!((zone(&g, x), g.power(mine)), (Zone::Graveyard, 3));
    let mut g = game2();
    let x = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Awaken the Inferno");
    cast_with(&mut g, c, pick(vec![at(x)]));
    assert_eq!(zone(&g, x), Zone::Graveyard, "the second target is optional");
}

#[test]
fn tether_technician_discards_to_ping() {
    for take in [true, false] {
        let mut g = game2();
        hand(&mut g, 0, "Grizzly Bears");
        let t = hand(&mut g, 0, "Tether Technician");
        let h = hand_len(&g, 0);
        act(&mut g, Action::Cast(t));
        run(&mut g, |g: &Game| {
            let l = g.legal_actions();
            let p = Action::Target(Target::Player(1));
            if l.contains(&p) {
                p
            } else if take {
                *l.iter().find(|a| !matches!(a, Action::No)).unwrap()
            } else {
                no_or_first(g)
            }
        });
        let (n, damage) = if take { (2, 2) } else { (1, 0) };
        assert_eq!((hand_len(&g, 0), life(&g)[1]), (h - n, 40 - damage));
    }
}

#[test]
fn sureshot_sower_shoots_a_flier_from_hand() {
    let mut g = game2();
    let (bird, bird2) = (
        put(&mut g, 1, "Birds of Paradise"),
        put(&mut g, 1, "Birds of Paradise"),
    );
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sureshot Sower");
    act(&mut g, Action::Activate(c, 0));
    let t = object_targets(&g);
    assert!(t.contains(&bird2) && !t.contains(&b));
    run(&mut g, pick(vec![at(bird)]));
    assert_eq!((zone(&g, bird), zone(&g, c)), (Zone::Graveyard, Zone::Graveyard));
}

#[test]
fn ferocity_of_the_hunt_returns_the_dead_creature_tapped() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let f = hand(&mut g, 0, "Ferocity of the Hunt");
    cast_with(&mut g, f, pick(vec![at(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 2));
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH));
    let c = hand(&mut g, 0, "Theorix Charm");
    modal(&mut g, c, 1, vec![at(b)]);
    assert_eq!(
        (zone(&g, b), g.obj(b).controller, g.obj(b).tapped),
        (Zone::Battlefield, 1, true)
    );
    assert_eq!(zone(&g, f), Zone::Graveyard);
}

// ---- 4 players ----

#[test]
fn encounter_the_unknown_four_players() {
    let mut g = game_n(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Encounter the Unknown");
    modal(&mut g, c, 1, vec![]);
    assert_eq!(life(&g), vec![38; 4]);
    assert!(bears.iter().all(|&b| zone(&g, b) == Zone::Graveyard));
    // The exiled cards last through the others' turns, to the end of my next one.
    let mut g = game_n(4);
    let a = on_top(&mut g, 0, "Plains");
    let c = hand(&mut g, 0, "Encounter the Unknown");
    modal(&mut g, c, 0, vec![]);
    for turn in 4..=7 {
        next_turn(&mut g);
        assert_eq!(g.turn, turn);
        assert_eq!(
            g.legal_actions().contains(&Action::PlayLand(a)),
            turn == 7,
            "turn {turn}"
        );
    }
    for _ in 0..4 {
        next_turn(&mut g);
    }
    assert!(
        !g.legal_actions().contains(&Action::PlayLand(a)),
        "the turn after next is too late"
    );
}

#[test]
fn test_of_conviction_four_players() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Test of Conviction");
    let before: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    modal(&mut g, c, 1, vec![Target::Player(2)]);
    let after: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(after, vec![before[0] + 1, before[1], before[2] + 1, before[3]]);
}

#[test]
fn dghor_four_players_each_sacrifice() {
    let mut g = game_n(4);
    for p in 0..4 {
        put(&mut g, p, "Grizzly Bears");
        put(&mut g, p, "Horta");
    }
    let d = hand(&mut g, 0, "D'Ghor Bloodletter");
    let mut askers = vec![];
    act(&mut g, Action::Cast(d));
    let mut choose = mode_pick(1, vec![]);
    run(&mut g, |g: &Game| {
        if let (Pending::Decide(p), false) = (&g.pending, g.legal_actions().contains(&Action::Mode(1))) {
            askers.push(*p);
        }
        choose(g)
    });
    assert_eq!(askers, vec![0, 1, 2, 3], "each player chooses their own");
    let left: Vec<usize> = (0..4).map(|p| g.creatures(p).count()).collect();
    assert_eq!(left, vec![2, 1, 1, 1]);
}

#[test]
fn tal_shiar_analyst_four_players() {
    let mut g = game_n(4);
    let t = put(&mut g, 0, "Tal Shiar Analyst");
    act(&mut g, Action::Activate(t, 0));
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
}

#[test]
fn lichs_relic_four_players_one_target_each() {
    let mut g = game_n(4);
    let all: Vec<(ObjId, ObjId)> = (0..4)
        .map(|p| (put(&mut g, p, "Grizzly Bears"), put(&mut g, p, "Horta")))
        .collect();
    let r = hand(&mut g, 0, "Lich's Relic");
    act(&mut g, Action::Cast(r));
    // Seats 2 and 1 lose their Horta; seat 3 is left alone ("up to one").
    let mut want = vec![all[2].1, all[1].1];
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            let t = object_targets(g);
            assert!(!t.contains(&all[0].0) && !t.contains(&all[0].1));
            if want.is_empty() {
                assert!(
                    t.iter().all(|x| *x == all[3].0 || *x == all[3].1),
                    "one for each player"
                );
                return Action::No;
            }
            return Action::Target(at(want.remove(0)));
        }
        if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    let left: Vec<usize> = (0..4).map(|p| g.creatures(p).count()).collect();
    assert_eq!(left, vec![2, 1, 1, 2]);
    assert_eq!(
        (zone(&g, all[2].1), zone(&g, all[2].0)),
        (Zone::Graveyard, Zone::Battlefield)
    );
}
