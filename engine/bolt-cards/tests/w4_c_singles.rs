//! Push 4 core, lane SINGLES. Scripts in src/scripts/w4_c_singles.rs, engine in bolt-core/src/game/w4c_singles.rs.
//! Helpers copied from tests/w3_s18.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Ability, CardDef, Effect, Trigger, W3cHEffect, W4cSinglesAsk, W4cSinglesEffect, When, Who};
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn t(id: ObjId) -> Vec<Target> {
    vec![Target::Object(id)]
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes to the declare attackers step, then attacks each `(creature, seat)`, stopping there.
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance_to_attacks(g);
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn advance_to_attacks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// `declare`, unblocked, answering with `f`, up to Main2.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    declare(g, attacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn murder(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
}

/// To the end step of seat 0's turn, everything there resolved.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
}

// ---------------------------------------------------------------- this lane's helpers

/// A creature that came in this turn (summoning sick).
fn fresh(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].since_turn = g.turn;
    id
}

fn has(g: &Game, id: ObjId, k: Keywords) -> bool {
    g.keywords(id).has(k)
}

/// Activates `id`'s one ability that's legal now, answering with `f`, and resolves everything.
fn use_it(g: &mut Game, id: ObjId, f: impl FnMut(&Game) -> Action) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if *x == id))
        .unwrap_or_else(|| panic!("no ability of {}", g.def_of(id).name));
    act(g, a);
    run(g, f);
}

/// The cards offered by `Pick` now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn blockers_step(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// The rest of combat with no more blocks, up to Main2.
fn finish_combat(g: &mut Game) {
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn block(blocker: ObjId, attacker: ObjId) -> Action {
    Action::Block { blocker, attacker }
}

/// Four seats in one combat, nobody with lands (but `k` of each).
fn four(k: usize) -> Game {
    let mut g = game_with(4, k);
    g.multi_combat = true;
    g
}

fn ok(g: &Game) {
    g.check_invariants().unwrap_or_else(|e| panic!("{e}"));
}

// ---------------------------------------------------------------- this lane's helpers

/// Sorted, for comparing.
fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort_unstable_by_key(|x| x.0);
    v
}

/// Answers targets with `want`, "you may" with yes, anything else with the first legal action.
fn yes_and(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if can(g, Action::Yes) {
            Action::Yes
        } else {
            p(g)
        }
    }
}

/// Passes until seat `p` is asked for a target.
fn until_target(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::ChooseTarget(p));
}

/// Destroys `victim` with Murder, wherever it goes.
fn kill(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_ne!(g.obj(victim).zone, Zone::Battlefield);
}

fn disenchant(g: &mut Game, victim: ObjId) {
    let c = hand(g, 0, "Disenchant");
    cast_with(g, c, pick(t(victim)));
    assert_ne!(g.obj(victim).zone, Zone::Battlefield);
}

// ---------------------------------------------------------------- finality counters (CR 122.1h)

fn finality(g: &Game, id: ObjId) -> bool {
    g.obj(id).finality
}

/// Bounces `id` with Unsummon and casts it again.
fn bounce_and_recast(g: &mut Game, id: ObjId) {
    let u = hand(g, 0, "Unsummon");
    cast_with(g, u, pick(t(id)));
    assert_eq!(g.obj(id).zone, Zone::Hand);
    cast_with(g, id, first);
    assert_eq!(g.obj(id).zone, Zone::Battlefield);
}

/// Seat 0's end step with Scavenger's Talent at level 3 and three Mind Stones, with `card` in the
/// graveyard; the stones are sacrificed and it returns.
fn talent_returns(card: &str) -> (Game, ObjId) {
    let mut g = game_n(4);
    let talent = put(&mut g, 0, "Scavenger's Talent");
    g.objects[talent.0 as usize].class_level = 3;
    for _ in 0..3 {
        put(&mut g, 0, "Mind Stone");
    }
    let c = graveyard(&mut g, 0, card);
    advance(&mut g, |g| matches!(g.decision, Some(Decision::LpPbAsk { .. })));
    run(&mut g, |g| {
        let mine = picks(g);
        mine.iter()
            .copied()
            .find(|&x| x == c || g.def_of(x).name == "Mind Stone")
            .map_or_else(|| first(g), Action::Pick)
    });
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(finality(&g, c));
    (g, c)
}

#[test]
fn a_noncreature_permanent_with_a_finality_counter_is_exiled() {
    // An artifact, destroyed; and beside it the same card without a counter.
    let mut g = game_n(4);
    for with in [true, false] {
        let ring = put(&mut g, 2, "Sol Ring");
        g.objects[ring.0 as usize].finality = with;
        disenchant(&mut g, ring);
        let zone = if with { Zone::Exile } else { Zone::Graveyard };
        assert_eq!(g.obj(ring).zone, zone);
        assert_eq!(g.players[2].graveyard.contains(&ring), !with);
    }
    // A creature as before, and it isn't "dies".
    let bears = put(&mut g, 1, "Grizzly Bears");
    g.objects[bears.0 as usize].finality = true;
    kill(&mut g, bears);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    ok(&g);
}

#[test]
fn a_god_returned_by_scavengers_talent_is_exiled_while_it_is_no_creature() {
    let (mut g, god) = talent_returns("Erebos, God of the Dead");
    assert!(!g.types_of(god).creature, "too little devotion to black");
    // The next time it's sacrificed itself, with two Mind Stones.
    for _ in 0..2 {
        put(&mut g, 0, "Mind Stone");
    }
    graveyard(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 7, 0);
    advance(&mut g, |g| {
        g.turn == 7 && matches!(g.decision, Some(Decision::LpPbAsk { .. }))
    });
    act(&mut g, Action::Pick(god));
    assert_eq!(g.obj(god).zone, Zone::Exile);
    ok(&g);
}

#[test]
fn a_card_scavengers_talent_returned_has_no_finality_counter_when_cast_again() {
    let (mut g, bears) = talent_returns("Grizzly Bears");
    turn_of(&mut g, 7, 0);
    bounce_and_recast(&mut g, bears);
    assert!(!finality(&g, bears));
    kill(&mut g, bears);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

#[test]
fn a_card_meathook_massacre_returned_has_no_finality_counter_when_cast_again() {
    let mut g = game2();
    put(&mut g, 0, "Meathook Massacre II");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, yes_and(t(bears)));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!(finality(&g, bears));
    bounce_and_recast(&mut g, bears);
    assert!(!finality(&g, bears));
}

#[test]
fn a_countered_graveyard_cast_leaves_no_finality_counter_for_the_next_one() {
    let mut g = game2();
    let vet = graveyard(&mut g, 0, "Hundred-Battle Veteran");
    let no = hand(&mut g, 0, "Counterspell");
    act(&mut g, Action::CastFromGraveyard(vet));
    cast_with(&mut g, no, pick(t(vet)));
    assert_eq!(g.obj(vet).zone, Zone::Graveyard);
    assert!(!g.obj(vet).enters_with_finality);
    // And one that resolves still gets it.
    act(&mut g, Action::CastFromGraveyard(vet));
    settle(&mut g);
    assert_eq!(g.obj(vet).zone, Zone::Battlefield);
    assert!(finality(&g, vet) && !g.obj(vet).enters_with_finality);
}

#[test]
fn every_lane_w4_c_singles_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_SINGLES_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- the lane's choices

fn asked(g: &Game) -> Option<W4cSinglesAsk> {
    match g.decision {
        Some(Decision::LaneW4cSingles(ask)) => Some(ask),
        _ => None,
    }
}

/// Resolves the top of the stack until this lane asks something, which it must.
fn until_asked(g: &mut Game) -> W4cSinglesAsk {
    let mut guard = 0;
    while asked(g).is_none() {
        guard += 1;
        assert!(guard < 200, "never asked: {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => first(g),
        };
        act(g, a);
    }
    // Each question: something to answer, every answer legal and leading somewhere.
    let answers = g.legal_actions();
    assert!(!answers.is_empty());
    for &a in &answers {
        assert!(matches!(a, Action::Pick(_) | Action::Discard(_) | Action::No));
        let mut h = g.clone();
        act(&mut h, a);
        assert!(h.is_over() || !h.legal_actions().is_empty(), "stuck after {a:?}");
        ok(&h);
    }
    asked(g).unwrap()
}

/// `game_with(4, 5)` with some cards' definitions changed: pieces whose own cards still wait for
/// another lane are tried on a stand-in.
fn stand_in(name: &str, change: impl Fn(&mut CardDef)) -> Game {
    let mut g = four(5);
    let mut defs = (*g.defs).clone();
    change(&mut defs[cid(name)]);
    g.defs = std::sync::Arc::new(defs);
    g
}

fn gains(d: &mut CardDef, when: When, effects: Vec<Effect>) {
    d.triggers.push(Trigger {
        when,
        ability: Ability::new(vec![], effects),
    });
}

fn op(e: W4cSinglesEffect) -> Effect {
    Effect::LaneW4cSingles(e)
}

const DRAW: Effect = Effect::Draw { who: Who::You, n: 1 };

// ---------------------------------------------------------------- discards

#[test]
fn thirst_for_meaning_takes_two_cards_or_one_enchantment() {
    for enchantment in [true, false] {
        let mut g = game2();
        let song = hand(&mut g, 0, "Glorious Anthem");
        let ring = hand(&mut g, 0, "Sol Ring");
        let thirst = hand(&mut g, 0, "Thirst for Meaning");
        let n = hand_len(&g, 0) - 1;
        act(&mut g, Action::Cast(thirst));
        until_asked(&mut g);
        assert_eq!(hand_len(&g, 0), n + 3, "three drawn first");
        act(&mut g, Action::Discard(if enchantment { song } else { ring }));
        if !enchantment {
            assert!(asked(&g).is_some(), "a second card");
            act(&mut g, Action::Discard(song)); // the second may be an enchantment
        }
        assert!(asked(&g).is_none());
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), n + if enchantment { 2 } else { 1 });
        ok(&g);
    }
}

#[test]
fn alpharael_wants_an_artifact_and_has_deathtouch_on_your_turn() {
    let mut g = game2();
    let ring = hand(&mut g, 0, "Sol Ring");
    let a = hand(&mut g, 0, "Alpharael, Dreaming Acolyte");
    let n = hand_len(&g, 0) - 1;
    act(&mut g, Action::Cast(a));
    until_asked(&mut g);
    assert_eq!(hand_len(&g, 0), n + 2);
    act(&mut g, Action::Discard(ring));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1, "an artifact: only the one");
    assert!(has(&g, a, Keywords::DEATHTOUCH));
    turn_of(&mut g, 4, 1);
    assert!(!has(&g, a, Keywords::DEATHTOUCH));
}

// ---------------------------------------------------------------- the whole stack

#[test]
fn summary_dismissal_exiles_spells_and_counters_abilities() {
    let mut g = four(6);
    let ring = put(&mut g, 1, "Tormod's Crypt");
    let tyrant = hand(&mut g, 0, "Carnage Tyrant"); // can't be countered, but it can be exiled
    act(&mut g, Action::Cast(tyrant));
    act(&mut g, Action::PassPriority);
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(0)));
    let crypt = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == ring))
        .expect("the Crypt");
    act(&mut g, crypt);
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::Target(Target::Player(0)));
    }
    assert_eq!(g.items.len(), 3);
    let mine = graveyard(&mut g, 0, "Murder");
    let no = hand(&mut g, 1, "Summary Dismissal");
    act(&mut g, Action::Cast(no));
    settle(&mut g);
    assert_eq!(g.obj(tyrant).zone, Zone::Exile);
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
    assert_eq!(g.obj(no).zone, Zone::Graveyard, "not itself");
    assert_eq!(
        g.obj(mine).zone,
        Zone::Graveyard,
        "the Crypt's ability was countered"
    );
    assert_eq!(life(&g), vec![40; 4]);
    ok(&g);
}

/// Seat 0 casts Reverse the Polarity in mode `m`.
fn reverse(g: &mut Game, m: u8) {
    let r = hand(g, 0, "Reverse the Polarity");
    act(g, Action::CastModal(r, m));
    settle(g);
    assert_eq!(g.obj(r).zone, Zone::Graveyard);
}

#[test]
fn reverse_the_polarity_counters_the_other_spells_that_can_be() {
    let mut g = game_with(2, 8);
    let tyrant = hand(&mut g, 0, "Carnage Tyrant");
    act(&mut g, Action::Cast(tyrant));
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    reverse(&mut g, 0);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40]);
    assert_eq!(g.obj(tyrant).zone, Zone::Battlefield, "it can't be countered");
}

#[test]
fn reverse_the_polarity_switches_every_creature_until_end_of_turn() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Wall of Omens"); // 0/4
    let theirs = put(&mut g, 1, "Aquamoeba"); // 1/3
    reverse(&mut g, 1);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard, "4/0: no toughness left");
    assert_eq!(pt(&g, theirs), (3, 1));
    let late = put(&mut g, 1, "Aquamoeba");
    assert_eq!(pt(&g, late), (1, 3), "it wasn't there");
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, theirs), (1, 3));
}

#[test]
fn reverse_the_polarity_makes_creatures_unblockable() {
    let mut g = game2();
    let elves = put(&mut g, 0, "Llanowar Elves");
    put(&mut g, 1, "Serra Angel");
    reverse(&mut g, 2);
    declare(&mut g, &[(elves, 1)]);
    finish_combat(&mut g);
    assert_eq!(life(&g)[1], 39);
}

// ---------------------------------------------------------------- lands from exile

#[test]
fn oblivion_sower_takes_the_lands_you_choose_from_that_player_only() {
    let mut g = game_with(4, 3);
    let old = g.add_card(2, cid("Command Tower"), Zone::Exile);
    let hidden = g.add_card(2, cid("Darksteel Citadel"), Zone::Exile);
    g.objects[hidden.0 as usize].face_down = true;
    let other = g.add_card(3, cid("Command Tower"), Zone::Exile);
    let spell = top(&mut g, 2, "Murder");
    let island = top(&mut g, 2, "Island");
    let sower = hand(&mut g, 0, "Oblivion Sower");
    act(&mut g, Action::Cast(sower));
    assert!(!can(&g, Action::Target(Target::Player(0))));
    act(&mut g, Action::Target(Target::Player(2)));
    assert_eq!(until_asked(&mut g), W4cSinglesAsk::ExiledLand { owner: 2 });
    let plains: Vec<ObjId> = picks(&g)
        .into_iter()
        .filter(|&x| x != old && x != island)
        .collect();
    assert_eq!(
        plains.len(),
        2,
        "four cards exiled: the Murder, the Island and two Plains"
    );
    assert!(picks(&g).contains(&old) && !picks(&g).contains(&hidden));
    assert!(!picks(&g).contains(&other) && !picks(&g).contains(&spell));
    act(&mut g, Action::Pick(old));
    assert_eq!(g.obj(old).zone, Zone::Exile, "all together, once chosen");
    act(&mut g, Action::Pick(island));
    act(&mut g, Action::No);
    for c in [old, island] {
        assert_eq!(
            (g.obj(c).zone, g.obj(c).controller, g.obj(c).owner),
            (Zone::Battlefield, 0, 2)
        );
    }
    assert_eq!(g.obj(plains[0]).zone, Zone::Exile);
    assert_eq!(g.obj(sower).zone, Zone::Stack, "the ability resolves first");
    settle(&mut g);
    assert_eq!(g.obj(sower).zone, Zone::Battlefield);
    ok(&g);
}

// ---------------------------------------------------------------- devour Food

#[test]
fn feasting_hobbit_devours_foods_and_not_creatures() {
    let mut g = four(5);
    for _ in 0..2 {
        let goose = hand(&mut g, 0, "Gilded Goose");
        cast_with(&mut g, goose, first);
    }
    let foods = tokens(&g, 0, "Food");
    assert_eq!(foods.len(), 2);
    let hobbit = hand(&mut g, 0, "Feasting Hobbit");
    act(&mut g, Action::Cast(hobbit));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::Devour { .. })));
    assert_eq!(sorted(picks(&g)), sorted(foods.clone()));
    assert!(can(&g, Action::No));
    act(&mut g, Action::Pick(foods[0]));
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(counters(&g, hobbit), 3);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    // Power 5: a Serra Angel (4/4) can't block it.
    let angel = put(&mut g, 1, "Serra Angel");
    let big = put(&mut g, 1, "Carnage Tyrant");
    turn_of(&mut g, 7, 0);
    declare(&mut g, &[(hobbit, 1)]);
    blockers_step(&mut g);
    assert!(!can(&g, block(angel, hobbit)) && can(&g, block(big, hobbit)));
}

#[test]
fn devour_still_offers_creatures_beside_feasting_hobbit() {
    let mut g = game_n(2);
    put(&mut g, 0, "Feasting Hobbit");
    let goose = hand(&mut g, 0, "Gilded Goose");
    cast_with(&mut g, goose, first);
    let m = hand(&mut g, 0, "Mycoloth");
    act(&mut g, Action::Cast(m));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::Devour { .. })));
    let offered = picks(&g);
    assert!(offered.contains(&goose));
    assert!(tokens(&g, 0, "Food").iter().all(|f| !offered.contains(f)));
}

#[test]
fn feasting_hobbit_without_a_food_asks_nothing() {
    let mut g = game2();
    put(&mut g, 0, "Llanowar Elves");
    let hobbit = hand(&mut g, 0, "Feasting Hobbit");
    act(&mut g, Action::Cast(hobbit));
    run(&mut g, |g: &Game| -> Action { panic!("asked {:?}", g.decision) });
    assert_eq!(pt(&g, hobbit), (2, 2));
}

// ---------------------------------------------------------------- switching power and toughness

#[test]
fn inversion_behemoth_switches_any_creatures_you_choose() {
    let mut g = four(5);
    let b = put(&mut g, 0, "Inversion Behemoth");
    let angel = put(&mut g, 2, "Serra Angel");
    let wall = put(&mut g, 1, "Wall of Omens"); // 0/4
    g.objects[wall.0 as usize].counters = 1; // 1/5
    until_target(&mut g, 0);
    act(&mut g, Action::Target(Target::Object(b)));
    act(&mut g, Action::Target(Target::Object(wall)));
    run(&mut g, |g| {
        let l = g.legal_actions();
        let done = l.iter().copied().find(|a| !matches!(a, Action::Target(_)));
        done.unwrap_or(l[0])
    });
    assert_eq!(pt(&g, b), (9, 2));
    assert_eq!(pt(&g, wall), (5, 1), "counters are applied before the switch");
    assert_eq!(pt(&g, angel), (4, 4));
    // A later +1/+1 counter still counts before it, and a pump of the power gives toughness.
    g.objects[wall.0 as usize].counters = 2;
    assert_eq!(pt(&g, wall), (6, 2));
    let growth = hand(&mut g, 0, "Giant Growth");
    cast_with(&mut g, growth, pick(t(b)));
    assert_eq!(pt(&g, b), (12, 5));
    turn_of(&mut g, 4, 1);
    assert_eq!((pt(&g, b), pt(&g, wall)), ((2, 9), (2, 6)));
    ok(&g);
}

#[test]
fn aquamoeba_switches_back_the_second_time() {
    let mut g = game2();
    let a = put(&mut g, 0, "Aquamoeba");
    for want in [(3, 1), (1, 3), (3, 1)] {
        hand(&mut g, 0, "Sol Ring");
        let n = hand_len(&g, 0);
        use_it(&mut g, a, first);
        assert_eq!(pt(&g, a), want);
        assert_eq!(hand_len(&g, 0), n - 1);
    }
    // The damage it has is lethal once its toughness is 1.
    use_it(&mut g, a, first);
    g.objects[a.0 as usize].damage = 2;
    hand(&mut g, 0, "Sol Ring");
    use_it(&mut g, a, first);
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
}

#[test]
fn wandering_fumarole_switches_only_while_its_own_creature() {
    let mut g = game2();
    let f = put(&mut g, 0, "Wandering Fumarole");
    assert!(!can(&g, Action::Activate(f, 1)));
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert_eq!(pt(&g, f), (1, 4));
    assert!(g.types_of(f).land && g.types_of(f).creature);
    act(&mut g, Action::Activate(f, 1));
    settle(&mut g);
    assert_eq!(pt(&g, f), (4, 1));
    act(&mut g, Action::Activate(f, 1));
    settle(&mut g);
    assert_eq!(pt(&g, f), (1, 4));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(f).creature);
}

// ---------------------------------------------------------------- Chandra

fn chandra(g: &mut Game, loyalty: i32) -> ObjId {
    let c = put(g, 0, "Chandra, Awakened Inferno");
    g.objects[c.0 as usize].loyalty = loyalty;
    c
}

#[test]
fn chandra_cant_be_countered_and_gives_each_opponent_an_emblem() {
    let mut g = game_with(4, 6);
    let c = hand(&mut g, 0, "Chandra, Awakened Inferno");
    act(&mut g, Action::Cast(c));
    let no = hand(&mut g, 0, "Counterspell");
    cast_with(&mut g, no, pick(t(c)));
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(g.obj(c).loyalty, 6);
    act(&mut g, Action::Loyalty(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).loyalty, 8);
    let before = life(&g);
    turn_of(&mut g, 4, 1);
    assert_eq!(life(&g), vec![before[0], before[1] - 1, before[2], before[3]]);
    g.move_card(c, Zone::Graveyard); // the emblems stay
    turn_of(&mut g, 7, 0);
    assert_eq!(
        life(&g),
        vec![before[0], before[1] - 1, before[2] - 1, before[3] - 1]
    );
}

#[test]
fn chandra_burns_each_creature_but_elementals() {
    let mut g = game_n(4);
    let c = chandra(&mut g, 6);
    let wall = put(&mut g, 0, "Aquamoeba"); // an Elemental, 1/3
    let elves = put(&mut g, 2, "Llanowar Elves");
    act(&mut g, Action::Loyalty(c, 1));
    settle(&mut g);
    assert_eq!(g.obj(c).loyalty, 3);
    assert_eq!((g.obj(wall).zone, g.obj(wall).damage), (Zone::Battlefield, 0));
    assert_eq!(g.obj(elves).zone, Zone::Graveyard);
}

/// Chandra's −X for `x` at `target`.
fn minus_x(g: &mut Game, c: ObjId, x: u8, target: ObjId) {
    act(g, Action::Loyalty(c, 2));
    act(g, Action::Amount(x));
    act(g, Action::Target(Target::Object(target)));
    settle(g);
}

#[test]
fn chandra_exiles_the_creature_or_planeswalker_she_kills() {
    // A creature that dies from it, and one that dies later in the turn.
    for x in [4, 1] {
        let mut g = game_n(4);
        let c = chandra(&mut g, 6);
        let angel = put(&mut g, 2, "Serra Angel");
        minus_x(&mut g, c, x, angel);
        assert_eq!(g.obj(c).loyalty, 6 - x as i32);
        if x == 1 {
            assert_eq!((g.obj(angel).zone, g.obj(angel).damage), (Zone::Battlefield, 1));
            kill(&mut g, angel);
        }
        assert_eq!(g.obj(angel).zone, Zone::Exile);
        ok(&g);
    }
    // A planeswalker.
    let mut g = game_n(4);
    let c = chandra(&mut g, 6);
    let jace = put(&mut g, 3, "Jace Beleren");
    g.objects[jace.0 as usize].loyalty = 3;
    minus_x(&mut g, c, 3, jace);
    assert_eq!(g.obj(jace).zone, Zone::Exile);
    // The next turn it dies as usual.
    let mut g = game_n(4);
    let c = chandra(&mut g, 6);
    let angel = put(&mut g, 2, "Serra Angel");
    minus_x(&mut g, c, 1, angel);
    turn_of(&mut g, 7, 0);
    kill(&mut g, angel);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
}

// ---------------------------------------------------------------- pieces of parked cards, on stand-ins

#[test]
fn an_aura_for_each_token_created() {
    let auras = |d: &mut CardDef| {
        let token = set("CMD")
            .unwrap()
            .defs
            .iter()
            .position(|d| d.token && d.name == "Soldier");
        let made = op(W4cSinglesEffect::TokenForAuras(token.unwrap()));
        gains(
            d,
            When::Dies,
            vec![made, made, op(W4cSinglesEffect::AurasForTokens)],
        );
    };
    let mut g = stand_in("Grizzly Bears", auras);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let rancor = hand(&mut g, 0, "Rancor");
    let armor = graveyard(&mut g, 0, "Ethereal Armor");
    graveyard(&mut g, 1, "Rancor");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(bears)));
    let W4cSinglesAsk::AuraFor { token, .. } = until_asked(&mut g) else {
        panic!("{:?}", g.decision);
    };
    assert_eq!(tokens(&g, 0, "Soldier").len(), 2, "both tokens first");
    assert_eq!(
        sorted(picks(&g)),
        sorted(vec![rancor, armor]),
        "your hand and graveyard"
    );
    act(&mut g, Action::Pick(rancor));
    assert_eq!(g.obj(rancor).attached_to.map(|a| a.0), Some(token));
    let Some(W4cSinglesAsk::AuraFor { token: second, .. }) = asked(&g) else {
        panic!("{:?}", g.decision);
    };
    assert_ne!(second, token);
    assert_eq!(picks(&g), vec![armor]);
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.obj(armor).zone, Zone::Graveyard);
    ok(&g);
}

#[test]
fn a_nonland_permanent_you_own_comes_back_from_anyone() {
    let back = |d: &mut CardDef| {
        let end = When::EndStep { your_turn_only: true };
        gains(d, end, vec![op(W4cSinglesEffect::MayReturnOwnedNonlandDraw)]);
    };
    let mut g = stand_in("Grizzly Bears", back);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let mine = put(&mut g, 0, "Sol Ring");
    g.objects[mine.0 as usize].controller = 2;
    let theirs = put(&mut g, 2, "Sol Ring");
    g.objects[theirs.0 as usize].controller = 0;
    let n = hand_len(&g, 0);
    assert_eq!(until_asked(&mut g), W4cSinglesAsk::ReturnOwned);
    assert_eq!(sorted(picks(&g)), sorted(vec![bears, mine]));
    act(&mut g, Action::Pick(mine));
    assert_eq!(g.obj(mine).zone, Zone::Hand);
    assert_eq!(hand_len(&g, 0), n + 2, "and a card");
    ok(&g);
}

#[test]
fn sacrificing_a_non_demon_creature_or_not() {
    for may in [true, false] {
        let gone = |d: &mut CardDef| {
            gains(
                d,
                When::Enters,
                vec![op(W4cSinglesEffect::SacrificeNonDemon { may }), DRAW],
            );
        };
        let mut g = stand_in("Grizzly Bears", gone);
        let elves = put(&mut g, 0, "Llanowar Elves");
        put(&mut g, 1, "Llanowar Elves");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Cast(bears));
        assert_eq!(until_asked(&mut g), W4cSinglesAsk::SacrificeNonDemon { may });
        assert_eq!(sorted(picks(&g)), sorted(vec![elves, bears]));
        assert_eq!(can(&g, Action::No), may);
        let n = hand_len(&g, 0);
        if may {
            let mut h = g.clone();
            act(&mut h, Action::No);
            settle(&mut h);
            assert_eq!(hand_len(&h, 0), n, "nothing sacrificed: the rest doesn't happen");
        }
        act(&mut g, Action::Pick(elves));
        settle(&mut g);
        assert_eq!(g.obj(elves).zone, Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), n + 1);
    }
}

#[test]
fn twice_that_much_energy() {
    let twice = |d: &mut CardDef| d.lp_pb.w4c_singles.energy_doubled = true;
    let mut g = stand_in("Mind Stone", twice);
    for (n, want) in [(0, 2), (1, 4), (2, 8)] {
        for _ in 0..n.min(1) {
            put(&mut g, 0, "Mind Stone");
        }
        put(&mut g, 1, "Mind Stone"); // an opponent's does nothing for you
        g.players[0].energy = 0;
        let a = hand(&mut g, 0, "Attune with Aether");
        cast_with(&mut g, a, first);
        assert_eq!(g.players[0].energy, want);
    }
}

#[test]
fn an_x_x_token_for_the_energy_paid() {
    let refine = |d: &mut CardDef| {
        let defs = &set("CMD").unwrap().defs;
        let horror = defs
            .iter()
            .position(|d| d.token && d.name == "Horror" && d.power == 0);
        let pay = Effect::LaneW3cH(W3cHEffect::MayPayAnyEnergy { then: &[] });
        let token = op(W4cSinglesEffect::TokenXxEnergyPaid(horror.unwrap()));
        gains(d, When::Enters, vec![Effect::Energy(1), pay, token]);
    };
    let mut g = stand_in("Grizzly Bears", refine);
    g.players[0].energy = 3;
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    advance(&mut g, |g| matches!(g.decision, Some(Decision::LpPbAsk { .. })));
    let mut h = g.clone();
    act(&mut h, Action::No);
    settle(&mut h);
    assert!(tokens(&h, 0, "Horror").is_empty());
    act(&mut g, Action::Mode(3));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 1);
    let made = tokens(&g, 0, "Horror");
    assert_eq!(made.len(), 1);
    assert_eq!(pt(&g, made[0]), (3, 3));
}

#[test]
fn the_monarch_controls_the_enchanted_creature() {
    let realm = |d: &mut CardDef| {
        d.controls_enchanted = false;
        d.lp_pb.w4c_singles.monarch_controls_enchanted = true;
        gains(d, When::Enters, vec![Effect::BecomeMonarch]);
    };
    let mut g = stand_in("Control Magic", realm);
    let angel = put(&mut g, 1, "Serra Angel");
    let aura = hand(&mut g, 0, "Control Magic");
    cast_with(&mut g, aura, pick(t(angel)));
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    assert_eq!(g.obj(angel).controller, 0);
    // The monarch changes: so does who controls it, twice.
    for q in [2, 3] {
        g.monarch = Some((q, aura));
        turn_of(&mut g, if q == 2 { 4 } else { 5 }, q - 1);
        assert_eq!(g.monarch.map(|m| m.0), Some(q));
        assert_eq!(g.obj(angel).controller, q);
        assert_eq!(g.obj(aura).controller, 0);
    }
    // Without the Aura it goes back to who had it at first.
    turn_of(&mut g, 7, 0);
    disenchant(&mut g, aura);
    assert_eq!(g.obj(angel).controller, 1);
    ok(&g);
}

// ---------------------------------------------------------------- the hooks beside other cards

#[test]
fn existing_cards_are_unchanged_beside_this_lanes() {
    let mut g = game2();
    for c in ["Inversion Behemoth", "Feasting Hobbit"] {
        put(&mut g, 0, c);
    }
    let angel = put(&mut g, 1, "Serra Angel");
    let growth = hand(&mut g, 0, "Giant Growth");
    cast_with(&mut g, growth, pick(t(angel)));
    assert_eq!(pt(&g, angel), (7, 7));
    g.players[0].energy = 0;
    let a = hand(&mut g, 0, "Attune with Aether");
    cast_with(&mut g, a, first);
    assert_eq!(g.players[0].energy, 2);
    kill(&mut g, angel);
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
}
