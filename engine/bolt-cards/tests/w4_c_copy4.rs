//! Cards push 4, core lane copy4: Mimic Vat, Haunting Imitation, Shadow Kin, Surge to Victory, Arcane
//! Artisan, Vesuvan Drifter, Unbound Flourishing, Ominous Harvest and Vizier of Many Faces. Scripts in src/scripts/w4_c_copy4.rs; the engine
//! piece is bolt-core/src/game/w4c_copy4.rs. Helpers copied from tests/w4_c_copy3.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::mana::ManaCost;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::act;
use std::sync::Arc;

fn obj(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    &g.objects[id.0 as usize]
}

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
    game_from(set("CMD").unwrap().defs.clone(), n, k)
}

fn game_from(defs: Arc<Vec<CardDef>>, n: usize, k: usize) -> Game {
    game_led(defs, n, k, "Bello, Bard of the Brambles")
}

/// With `leader` as the commander of seats 0 and 2.
fn game_led(defs: Arc<Vec<CardDef>>, n: usize, k: usize, leader: &str) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = [leader, "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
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
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::FreeCast(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::FreeCast(_) => f(g),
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

#[test]
fn every_core_lane_copy4_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_COPY4_SCRIPTED {
        supported(name);
    }
}

// ------------------------------------------------------------------------------------ helpers

fn on(id: ObjId) -> Target {
    Target::Object(id)
}

/// Attacks with `who`: seat 0's, at `q` (2 players: at the opponent).
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in who {
        let a = if g.n_players() > 2 {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// Answers `want` targets first, `Yes` to every yes/no, else the first legal action.
fn yes_pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            p(g)
        }
    }
}

fn to_step(g: &mut Game, step: Step) {
    advance(g, |g| g.step == step);
}

fn attackers(g: &Game) -> Vec<ObjId> {
    g.combat.as_ref().map(|c| c.attackers.clone()).unwrap_or_default()
}

fn has(g: &Game, id: ObjId, s: &str) -> bool {
    g.def_of(id).subtypes.iter().any(|x| x == s)
}

/// Casts `card` as a clone and copies `of`.
fn clone_of(g: &mut Game, card: ObjId, of: ObjId) {
    act(g, Action::Cast(card));
    run(g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(of)) {
            Action::Pick(of)
        } else {
            l[0]
        }
    });
}

// --------------------------------------------------------------------------- this lane's helpers

/// The number of the activated ability of `id` that `pick` picks.
fn ability(g: &Game, id: ObjId, pick: impl Fn(&bolt_core::Activated) -> bool) -> usize {
    let d = g.def_of(id);
    d.activated
        .iter()
        .position(pick)
        .unwrap_or_else(|| panic!("{}", d.name))
}

/// The number of `id`'s first activated ability with a target.
fn targeted(g: &Game, id: ObjId) -> usize {
    ability(g, id, |a| !a.ability.targets.is_empty())
}

/// Activates `id`'s first ability with a target, at `t`.
fn use_at(g: &mut Game, id: ObjId, t: Target) {
    let n = targeted(g, id);
    act(g, Action::Activate(id, n));
    act(g, Action::Target(t));
}

fn can_use(g: &Game, id: ObjId) -> bool {
    let n = targeted(g, id);
    g.legal_actions().contains(&Action::Activate(id, n))
}

fn counters(g: &mut Game, id: ObjId, n: i32) {
    g.objects[id.0 as usize].counters = n;
}

fn bolt(g: &mut Game, t: Target) -> ObjId {
    let c = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(c));
    act(g, Action::Target(t));
    c
}

const P0: Target = Target::Player(0);
const P1: Target = Target::Player(1);
const P2: Target = Target::Player(2);
const P3: Target = Target::Player(3);

/// Passes until `done`; attacks only if it must.
fn onward(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let l = g.legal_actions();
        let easy = [
            Action::FinishAttacks,
            Action::FinishBlocks,
            Action::PassPriority,
            Action::No,
        ];
        let a = easy.into_iter().find(|a| l.contains(a)).unwrap_or(l[0]);
        act(g, a);
    }
}

fn exiled(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Exile);
    g.objects[id.0 as usize].playable = Some((p, u32::MAX));
    id
}

/// Every answer offered for this lane's question is an action clients know.
fn known(g: &Game) {
    assert!(
        matches!(g.decision, Some(Decision::W4cCopy4Ask(_))),
        "{:?}",
        g.decision
    );
    let l = g.legal_actions();
    assert!(!l.is_empty());
    for a in l {
        match a {
            Action::Pick(_) | Action::No => {}
            other => panic!("{other:?} isn't an answer to {:?}", g.decision),
        }
    }
}

fn asks(g: &Game) -> bool {
    matches!(g.decision, Some(Decision::W4cCopy4Ask(_)))
}

/// Answers this lane's questions with `lane`, checking the answers offered, and the rest with `rest`.
fn with(
    mut lane: impl FnMut(&Game) -> Action,
    mut rest: impl FnMut(&Game) -> Action,
) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if asks(g) {
            known(g);
            lane(g)
        } else {
            rest(g)
        }
    }
}

fn never(g: &Game) -> Action {
    panic!("asked {:?}", g.decision)
}

/// The cards this lane's question offers.
fn picks(g: &Game) -> Vec<ObjId> {
    let l = g.legal_actions().into_iter();
    l.filter_map(|a| match a {
        Action::Pick(x) => Some(x),
        _ => None,
    })
    .collect()
}

fn name(g: &Game, id: ObjId) -> &str {
    g.def_of(id).name.as_str()
}

fn size(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

/// A planeswalker for `p` with this loyalty.
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

/// Passes until seat `q` has priority.
fn priority_of(g: &mut Game, q: usize) {
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && obj(g, x).tapped)
        .count()
}

fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

/// Casts whatever is offered for free, else answers with `rest`.
fn free(mut rest: impl FnMut(&Game) -> Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        if !matches!(g.pending, Pending::FreeCast(_)) {
            return rest(g);
        }
        let l = g.legal_actions();
        let cast = l.iter().copied().find(|a| *a != Action::PassPriority);
        cast.unwrap_or(l[0])
    }
}

fn untap(g: &mut Game, id: ObjId) {
    g.objects[id.0 as usize].tapped = false;
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Kessig Wolf Run with this X, at `t`.
fn wolf_run(g: &mut Game, id: ObjId, x: u8, t: ObjId) {
    let n = targeted(g, id);
    act(
        g,
        Action::ActivateX {
            id,
            n,
            victim: None,
            x,
        },
    );
    act(g, Action::Target(on(t)));
}

/// `Pick(c)` to this lane's question, `Yes` to every yes/no.
fn picking(c: ObjId) -> impl FnMut(&Game) -> Action {
    with(
        move |g| {
            assert!(picks(g).contains(&c), "{c:?} in {:?}", picks(g));
            Action::Pick(c)
        },
        yes_or_first,
    )
}

fn zone(g: &Game, id: ObjId) -> Zone {
    obj(g, id).zone
}

fn haste(g: &Game, id: ObjId) -> bool {
    g.keywords(id).has(Keywords::HASTE)
}

fn flies(g: &Game, id: ObjId) -> bool {
    g.keywords(id).has(Keywords::FLYING)
}

/// Plays on to seat 0's second main phase without blocks, answering with `f`.
fn connect(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !(g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

// ---------------------------------------------------------------------------------- Mimic Vat

#[test]
fn mimic_vat_imprints_a_creature_that_died_and_copies_it() {
    let mut g = game_n(4);
    let vat = put(&mut g, 0, "Mimic Vat");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let rager = put(&mut g, 2, "Phyrexian Rager");
    // With nothing exiled there's nothing to copy.
    act(&mut g, Action::Activate(vat, 0));
    run(&mut g, never);
    assert!(tokens(&g, 0, "Grizzly Bears").is_empty());
    untap(&mut g, vat);
    bolt(&mut g, on(bear));
    run(&mut g, yes_or_first);
    assert_eq!(zone(&g, bear), Zone::Exile);
    act(&mut g, Action::Activate(vat, 0));
    run(&mut g, never);
    let t = tokens(&g, 0, "Grizzly Bears");
    assert_eq!(t.len(), 1);
    assert!(haste(&g, t[0]));
    // "You may": the card exiled before stays.
    bolt(&mut g, on(rager));
    run(&mut g, no_or_first);
    assert_eq!((zone(&g, rager), zone(&g, bear)), (Zone::Graveyard, Zone::Exile));
    // The token is exiled at the beginning of the next end step.
    onward(&mut g, |g| g.turn == 4);
    assert!(tokens(&g, 0, "Grizzly Bears").is_empty());
    assert_eq!(zone(&g, bear), Zone::Exile);
}

#[test]
fn mimic_vat_returns_the_other_card_to_its_owners_graveyard() {
    let mut g = game_n(4);
    let vat = put(&mut g, 0, "Mimic Vat");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let rager = put(&mut g, 2, "Phyrexian Rager");
    for x in [bear, rager] {
        bolt(&mut g, on(x));
        run(&mut g, yes_or_first);
        assert_eq!(zone(&g, x), Zone::Exile);
    }
    assert!(g.players[1].graveyard.contains(&bear));
    act(&mut g, Action::Activate(vat, 0));
    run(&mut g, never);
    let t = tokens(&g, 0, "Phyrexian Rager");
    assert_eq!(t.len(), 1);
    assert_eq!(life(&g), [39, 40, 40, 40]); // it entered
                                            // A token that dies isn't offered.
    bolt(&mut g, on(t[0]));
    run(&mut g, never);
    assert_eq!(zone(&g, rager), Zone::Exile);
}

#[test]
fn mimic_vat_still_copies_its_card_once_its_gone() {
    let mut g = game_n(4);
    let vat = put(&mut g, 0, "Mimic Vat");
    let bear = put(&mut g, 1, "Grizzly Bears");
    bolt(&mut g, on(bear));
    run(&mut g, yes_or_first);
    act(&mut g, Action::Activate(vat, 0));
    let c = hand(&mut g, 0, "Disenchant");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(on(vat)));
    run(&mut g, never);
    assert_eq!(zone(&g, vat), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
}

#[test]
fn mimic_vat_doesnt_exile_a_card_that_left_the_graveyard() {
    let mut g = game_n(4);
    let vat = put(&mut g, 0, "Mimic Vat");
    let ooze = put(&mut g, 0, "Scavenging Ooze");
    let bear = put(&mut g, 1, "Grizzly Bears");
    bolt(&mut g, on(bear));
    while zone(&g, bear) != Zone::Graveyard {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), 1, "the imprint trigger");
    priority_of(&mut g, 0);
    use_at(&mut g, ooze, on(bear));
    run(&mut g, yes_or_first);
    assert_eq!(zone(&g, bear), Zone::Exile); // by the Ooze
    act(&mut g, Action::Activate(vat, 0));
    run(&mut g, never);
    assert!(tokens(&g, 0, "Grizzly Bears").is_empty());
}

#[test]
fn mimic_vat_exiles_both_cards_of_a_melded_creature_and_asks_which_to_copy() {
    let mut g = game_n(2);
    let vat = put(&mut g, 0, "Mimic Vat");
    let gisela = put(&mut g, 0, "Gisela, the Broken Blade");
    let bruna = put(&mut g, 0, "Bruna, the Fading Light");
    let brisela = "Brisela, Voice of Nightmares";
    advance(&mut g, |g| !named(g, 0, brisela).is_empty());
    turn_of(&mut g, 5, 0);
    let b = named(&g, 0, brisela)[0];
    let c = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(on(b)));
    run(&mut g, yes_or_first);
    assert_eq!((zone(&g, gisela), zone(&g, bruna)), (Zone::Exile, Zone::Exile));
    act(&mut g, Action::Activate(vat, 0));
    let mut asked = 0;
    let choose = |g: &Game| {
        asked += 1;
        assert_eq!(picks(g).len(), 2);
        Action::Pick(bruna)
    };
    run(&mut g, with(choose, never));
    assert_eq!(asked, 1);
    assert_eq!(tokens(&g, 0, "Bruna, the Fading Light").len(), 1);
    assert!(tokens(&g, 0, "Gisela, the Broken Blade").is_empty());
}

// ------------------------------------------------------------------------- Haunting Imitation

#[test]
fn haunting_imitation_copies_every_players_creature_card() {
    let mut g = game_n(4);
    let bear = library(&mut g, 1, "Grizzly Bears");
    let rager = library(&mut g, 3, "Phyrexian Rager");
    let c = hand(&mut g, 0, "Haunting Imitation");
    cast_with(&mut g, c, first);
    for name in ["Grizzly Bears", "Phyrexian Rager"] {
        let t = tokens(&g, 0, name);
        assert_eq!(t.len(), 1, "{name}");
        assert_eq!(size(&g, t[0]), (1, 1));
        assert!(flies(&g, t[0]) && has(&g, t[0], "Spirit"));
    }
    assert!(has(&g, tokens(&g, 0, "Grizzly Bears")[0], "Bear"));
    assert_eq!(life(&g), [39, 40, 40, 40]); // the Rager entered under seat 0's control
    for (q, x) in [(1, bear), (3, rager)] {
        assert_eq!(g.players[q].library.last(), Some(&x)); // the cards stay where they are
        assert_eq!(tokens(&g, q, name(&g, x)).len(), 0);
    }
    assert_eq!(zone(&g, c), Zone::Graveyard);
    // A copy of one of them is a 1/1 flying Spirit too (CR 707.2).
    let t = tokens(&g, 0, "Grizzly Bears")[0];
    let c = hand(&mut g, 0, "Cackling Counterpart");
    cast_with(&mut g, c, pick(vec![on(t)]));
    let copies = tokens(&g, 0, "Grizzly Bears");
    assert_eq!(copies.len(), 2);
    for x in copies {
        assert_eq!(size(&g, x), (1, 1));
        assert!(flies(&g, x) && has(&g, x, "Spirit") && has(&g, x, "Bear"));
    }
}

#[test]
fn haunting_imitation_returns_to_hand_without_a_creature_card() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Haunting Imitation");
    cast_with(&mut g, c, never);
    assert_eq!(zone(&g, c), Zone::Hand);
    // A copy of the spell returns nothing: the card is still to resolve.
    act(&mut g, Action::Cast(c));
    let t = hand(&mut g, 0, "Twincast");
    act(&mut g, Action::Cast(t));
    act(&mut g, Action::Target(on(c)));
    while zone(&g, t) == Zone::Stack || g.items.len() > 1 {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(zone(&g, c), Zone::Stack);
    library(&mut g, 2, "Grizzly Bears");
    run(&mut g, never);
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Grizzly Bears").len(), 1);
}

// --------------------------------------------------------------------------------- Shadow Kin

#[test]
fn shadow_kin_becomes_a_milled_creature_and_keeps_its_ability() {
    let mut g = game_n(4);
    let kin = put(&mut g, 0, "Shadow Kin");
    turn_of(&mut g, 6, 3);
    let bear = library(&mut g, 1, "Grizzly Bears");
    let rager = library(&mut g, 2, "Phyrexian Rager");
    library(&mut g, 0, "Sol Ring");
    let before: Vec<usize> = (0..4).map(|q| g.players[q].library.len()).collect();
    onward(&mut g, asks);
    assert_eq!((g.turn, g.pending), (7, Pending::Decide(0)));
    known(&g);
    let mut offered = picks(&g);
    offered.sort();
    assert_eq!(offered, [bear, rager]);
    act(&mut g, Action::Pick(rager));
    assert_eq!(name(&g, kin), "Phyrexian Rager");
    assert_eq!((zone(&g, rager), zone(&g, bear)), (Zone::Exile, Zone::Graveyard));
    let milled: Vec<usize> = (0..4).map(|q| before[q] - g.players[q].library.len()).collect();
    assert_eq!(milled, [3; 4]);
    assert_eq!(life(&g), [40; 4]); // it didn't enter
                                   // The copy still has the ability, for good; "you may".
    turn_of(&mut g, 10, 3);
    assert_eq!(name(&g, kin), "Phyrexian Rager");
    let bear = library(&mut g, 0, "Grizzly Bears");
    onward(&mut g, asks);
    assert_eq!((g.turn, picks(&g)), (11, vec![bear]));
    act(&mut g, Action::No);
    assert_eq!(
        (name(&g, kin), zone(&g, bear)),
        ("Phyrexian Rager", Zone::Graveyard)
    );
}

#[test]
fn shadow_kin_finds_milled_cards_that_were_exiled_instead() {
    // CR 701.17c, 406.7. Rest in Peace: every card. Seat 0's Leyline of the Void: its opponents'.
    for (other, own) in [
        ("Rest in Peace", Zone::Exile),
        ("Leyline of the Void", Zone::Graveyard),
    ] {
        let mut g = game_n(4);
        let kin = put(&mut g, 0, "Shadow Kin");
        put(&mut g, 0, other);
        turn_of(&mut g, 6, 3);
        let mine = library(&mut g, 0, "Fire Elemental");
        let theirs = library(&mut g, 2, "Grizzly Bears");
        library(&mut g, 3, "Sol Ring");
        onward(&mut g, asks);
        known(&g);
        assert_eq!((zone(&g, mine), zone(&g, theirs)), (own, Zone::Exile));
        let mut offered = picks(&g);
        offered.sort();
        assert_eq!(offered, [mine, theirs]);
        act(&mut g, Action::Pick(theirs));
        assert_eq!((name(&g, kin), zone(&g, theirs)), ("Grizzly Bears", Zone::Exile));
        // The copy has the ability, and so has what it becomes with it.
        for (turn, copy) in [(11, "Fire Elemental"), (15, "Phyrexian Rager")] {
            turn_of(&mut g, turn - 1, 3);
            let c = library(&mut g, 2, copy);
            onward(&mut g, asks);
            assert_eq!((g.turn, picks(&g)), (turn, vec![c]));
            act(&mut g, Action::Pick(c));
            assert_eq!(name(&g, kin), copy);
        }
    }
}

#[test]
fn shadow_kin_gone_still_mills_and_exiles() {
    let mut g = game_n(4);
    let kin = put(&mut g, 0, "Shadow Kin");
    turn_of(&mut g, 6, 3);
    let bear = library(&mut g, 1, "Grizzly Bears");
    onward(&mut g, |g| {
        g.turn == 7 && g.items.len() == 1 && g.pending == Pending::Priority(0)
    });
    bolt(&mut g, on(kin));
    run(&mut g, picking(bear));
    assert_eq!(zone(&g, bear), Zone::Exile);
    assert_eq!((name(&g, kin), zone(&g, kin)), ("Shadow Kin", Zone::Graveyard));
}

// --------------------------------------------------------------------------- Surge to Victory

/// Casts Surge to Victory on this card in seat 0's graveyard.
fn surge(g: &mut Game, card: ObjId) {
    let c = hand(g, 0, "Surge to Victory");
    act(g, Action::Cast(c));
    act(g, Action::Target(on(card)));
    run(g, never);
    assert_eq!(zone(g, card), Zone::Exile);
}

#[test]
fn surge_to_victory_copies_the_exiled_card_for_each_creature_that_connects() {
    let mut g = multi(4);
    let a = [0; 2].map(|_| put(&mut g, 0, "Grizzly Bears"));
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Lightning Bolt");
    surge(&mut g, b);
    assert_eq!((size(&g, a[0]), size(&g, theirs)), ((3, 2), (2, 2)));
    attack(&mut g, &a, 2);
    connect(&mut g, free(pick(vec![P3])));
    assert_eq!(life(&g), [40, 40, 34, 34]);
    assert_eq!(zone(&g, b), Zone::Exile);
    // Only this turn.
    turn_of(&mut g, 7, 0);
    assert_eq!(size(&g, a[0]), (2, 2));
    attack(&mut g, &a, 2);
    connect(&mut g, never);
    assert_eq!(life(&g), [40, 40, 30, 34]);
}

#[test]
fn two_surges_to_victory_each_copy_their_own_card_if_you_like() {
    let mut g = game_with(4, 10);
    g.multi_combat = true;
    let a = put(&mut g, 0, "Grizzly Bears");
    for name in ["Lightning Bolt", "Divination"] {
        let c = graveyard(&mut g, 0, name);
        surge(&mut g, c);
    }
    assert_eq!(size(&g, a), (6, 2));
    let cards = g.players[0].hand.len();
    let mut other = g.clone();
    attack(&mut g, &[a], 2);
    connect(&mut g, free(pick(vec![P3])));
    assert_eq!(life(&g), [40, 40, 34, 37]);
    assert_eq!(g.players[0].hand.len(), cards + 2);
    // "You may cast the copy."
    attack(&mut other, &[a], 2);
    let mut offered = 0;
    connect(&mut other, |g| {
        if !matches!(g.pending, Pending::FreeCast(0)) {
            return first(g);
        }
        offered += 1;
        Action::PassPriority
    });
    assert_eq!(offered, 2);
    assert_eq!(life(&other), [40, 40, 34, 40]);
    assert_eq!(other.players[0].hand.len(), cards);
}

// ----------------------------------------------------------------------------- Arcane Artisan

/// Activates Arcane Artisan at seat 2.
fn artisan(g: &mut Game, id: ObjId) {
    act(g, Action::Activate(id, 0));
    act(g, Action::Target(P2));
}

#[test]
fn arcane_artisan_the_target_player_chooses_and_gets_the_token() {
    let mut g = game_n(4);
    let a = put(&mut g, 0, "Arcane Artisan");
    let bear = hand(&mut g, 2, "Grizzly Bears");
    let ring = hand(&mut g, 2, "Sol Ring");
    let cards = g.players[2].hand.len();
    artisan(&mut g, a);
    let choose = |g: &Game| {
        assert_eq!(g.pending, Pending::Decide(2));
        assert_eq!(picks(g).len(), cards + 1); // the card just drawn too
        Action::Pick(bear)
    };
    run(&mut g, with(choose, never));
    assert_eq!(zone(&g, bear), Zone::Exile);
    let made: Vec<usize> = (0..4).map(|q| tokens(&g, q, "Grizzly Bears").len()).collect();
    assert_eq!(made, [0, 0, 1, 0]);
    // No token of a card that isn't a creature card.
    untap(&mut g, a);
    artisan(&mut g, a);
    run(&mut g, picking(ring));
    assert_eq!(zone(&g, ring), Zone::Exile);
    assert!(tokens(&g, 2, "Sol Ring").is_empty());
    // It stays while the Artisan does.
    turn_of(&mut g, 7, 0);
    assert_eq!(tokens(&g, 2, "Grizzly Bears").len(), 1);
    bolt(&mut g, on(a));
    run(&mut g, never);
    assert_eq!(tokens(&g, 2, "Grizzly Bears").len(), 1);
    onward(&mut g, |g| g.turn == 8);
    assert!(tokens(&g, 2, "Grizzly Bears").is_empty());
}

#[test]
fn arcane_artisan_gone_before_its_ability_resolves_still_exiles_the_token() {
    let mut g = game_n(4);
    let a = put(&mut g, 0, "Arcane Artisan");
    let bear = hand(&mut g, 2, "Grizzly Bears");
    artisan(&mut g, a);
    bolt(&mut g, on(a));
    run(&mut g, picking(bear));
    assert_eq!(zone(&g, a), Zone::Graveyard);
    assert_eq!(tokens(&g, 2, "Grizzly Bears").len(), 1);
    onward(&mut g, |g| g.turn == 4);
    assert!(tokens(&g, 2, "Grizzly Bears").is_empty());
}

#[test]
fn arcane_artisan_blinked_exiles_only_the_tokens_it_made_before() {
    let mut g = game_n(4);
    let a = put(&mut g, 0, "Arcane Artisan");
    let two = [0; 2].map(|_| hand(&mut g, 2, "Grizzly Bears"));
    artisan(&mut g, a);
    run(&mut g, picking(two[0]));
    let old = tokens(&g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cloudshift");
    cast_with(&mut g, c, pick(vec![on(a)]));
    assert_eq!(zone(&g, a), Zone::Battlefield);
    g.objects[a.0 as usize].since_turn = 0;
    artisan(&mut g, a);
    run(&mut g, picking(two[1]));
    assert_eq!(tokens(&g, 2, "Grizzly Bears").len(), 2);
    onward(&mut g, |g| g.turn == 4);
    let left = tokens(&g, 2, "Grizzly Bears");
    assert_eq!(left.len(), 1);
    assert!(!left.contains(&old[0]));
}

// ---------------------------------------------------------------------------- Vesuvan Drifter

#[test]
fn vesuvan_drifter_becomes_the_revealed_creature_each_combat() {
    let mut g = game_n(4);
    let d = put(&mut g, 0, "Vesuvan Drifter");
    let bear = library(&mut g, 0, "Grizzly Bears");
    onward(&mut g, |g| !g.items.is_empty());
    assert_eq!((g.turn, g.step), (3, Step::BeginCombat));
    run(&mut g, yes_or_first);
    assert_eq!((name(&g, d), size(&g, d)), ("Grizzly Bears", (2, 2)));
    assert!(flies(&g, d));
    assert_eq!(g.players[0].library.last(), Some(&bear));
    // Until end of turn. An opponent's combat counts too, and "you may".
    turn_of(&mut g, 4, 1);
    assert_eq!((name(&g, d), size(&g, d)), ("Vesuvan Drifter", (2, 4)));
    onward(&mut g, |g| !g.items.is_empty());
    run(&mut g, no_or_first);
    assert_eq!(name(&g, d), "Vesuvan Drifter");
    turn_of(&mut g, 5, 2);
    onward(&mut g, |g| !g.items.is_empty());
    run(&mut g, yes_or_first);
    assert_eq!(name(&g, d), "Grizzly Bears");
    // Not a creature card: nothing happens.
    turn_of(&mut g, 6, 3);
    library(&mut g, 0, "Sol Ring");
    onward(&mut g, |g| !g.items.is_empty());
    run(&mut g, yes_or_first);
    assert_eq!(name(&g, d), "Vesuvan Drifter");
}

#[test]
fn vesuvan_drifters_controller_sees_the_top_card() {
    let mut g = game_n(4);
    let bear = library(&mut g, 0, "Grizzly Bears");
    assert_eq!(g.w4copy4_sees_top(0), None);
    put(&mut g, 0, "Vesuvan Drifter");
    assert_eq!(g.w4copy4_sees_top(0), Some(bear));
    assert_eq!(g.w4copy4_sees_top(1), None);
    for seed in 0..8 {
        let mut guess = g.clone();
        guess.determinize(0, seed);
        assert_eq!(name(&guess, bear), "Grizzly Bears");
    }
    // Not while it's a copy of another card.
    onward(&mut g, |g| !g.items.is_empty());
    run(&mut g, yes_or_first);
    assert_eq!(g.w4copy4_sees_top(0), None);
}

// ------------------------------------------------------------------------ Unbound Flourishing

fn cast_x(g: &mut Game, card: &str, x: u8) -> ObjId {
    let c = hand(g, 0, card);
    act(g, Action::CastX(c, x));
    c
}

#[test]
fn unbound_flourishing_doubles_x_of_permanent_spells() {
    let mut g = game_with(4, 10);
    put(&mut g, 0, "Unbound Flourishing");
    let c = cast_x(&mut g, "Hangarback Walker", 2);
    let paid = tapped_lands(&g, 0);
    run(&mut g, never);
    assert_eq!(size(&g, c), (4, 4));
    assert_eq!((paid, tapped_lands(&g, 0)), (4, 4)); // no more mana
                                                     // Each doubles it.
    put(&mut g, 0, "Unbound Flourishing");
    let c = cast_x(&mut g, "Hangarback Walker", 1);
    run(&mut g, first);
    assert_eq!(size(&g, c), (4, 4));
}

#[test]
fn unbound_flourishing_copies_spells_and_abilities_with_x() {
    let mut g = game_with(4, 10);
    put(&mut g, 0, "Unbound Flourishing");
    cast_x(&mut g, "Devil's Play", 2);
    act(&mut g, Action::Target(P1));
    run(&mut g, pick(vec![P2]));
    assert_eq!(life(&g), [40, 38, 38, 40]);
    let w = put(&mut g, 0, "Kessig Wolf Run");
    let bear = put(&mut g, 0, "Grizzly Bears");
    wolf_run(&mut g, w, 1, bear);
    run(&mut g, first);
    assert_eq!(size(&g, bear), (4, 2));
    // Cycling with {X} is an activated ability.
    let c = hand(&mut g, 0, "Shark Typhoon");
    let cards = g.players[0].hand.len();
    let n = ability(&g, c, |a| a.mana.x > 0);
    act(
        &mut g,
        Action::ActivateX {
            id: c,
            n,
            victim: None,
            x: 1,
        },
    );
    run(&mut g, first);
    assert_eq!(g.players[0].hand.len(), cards + 1); // one card discarded, two drawn
}

#[test]
fn unbound_flourishing_ignores_other_spells_and_other_players() {
    let mut g = game_with(4, 10);
    put(&mut g, 1, "Unbound Flourishing");
    let c = cast_x(&mut g, "Hangarback Walker", 1);
    run(&mut g, never);
    assert_eq!(size(&g, c), (1, 1));
    cast_x(&mut g, "Devil's Play", 1);
    act(&mut g, Action::Target(P2));
    run(&mut g, never);
    put(&mut g, 0, "Unbound Flourishing");
    bolt(&mut g, P2);
    run(&mut g, never);
    assert_eq!(life(&g), [40, 40, 36, 40]);
}

// ------------------------------------------------------- Ominous Harvest, Vizier of Many Faces

#[test]
fn ominous_harvest_is_copied_for_each_permanent_that_died() {
    let mut g = game_n(4);
    let c = hand(&mut g, 0, "Ominous Harvest");
    for q in [1, 2] {
        let bear = put(&mut g, q, "Grizzly Bears");
        bolt(&mut g, on(bear));
        run(&mut g, never);
    }
    let cards: Vec<usize> = (0..4).map(|q| g.players[q].hand.len()).collect();
    act(&mut g, Action::Cast(c));
    act(&mut g, Action::Target(P1));
    run(&mut g, pick(vec![P2])); // two copies, each with a new target
    assert_eq!(life(&g), [40, 39, 38, 40]);
    let drawn: Vec<usize> = (1..4).map(|q| g.players[q].hand.len() - cards[q]).collect();
    assert_eq!(drawn, [1, 2, 0]);
}

#[test]
fn vizier_of_many_faces_embalmed_is_a_vizier_whatever_it_was() {
    let mut g = game_with(4, 10);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let fire = put(&mut g, 2, "Fire Elemental");
    let v = hand(&mut g, 0, "Vizier of Many Faces");
    clone_of(&mut g, v, bear);
    assert_eq!((name(&g, v), g.colors_of(v)[0]), ("Grizzly Bears", false)); // no exceptions
    assert!(!has(&g, v, "Zombie"));
    bolt(&mut g, on(v));
    run(&mut g, never);
    assert_eq!(
        (name(&g, v), zone(&g, v)),
        ("Vizier of Many Faces", Zone::Graveyard)
    );
    // The token enters as a copy of its own choice.
    act(&mut g, Action::Activate(v, 0));
    assert_eq!(zone(&g, v), Zone::Exile);
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(l.contains(&Action::Pick(bear)) && l.contains(&Action::No));
        Action::Pick(fire)
    });
    let t = tokens(&g, 0, "Fire Elemental");
    assert_eq!(t.len(), 1);
    let t = t[0];
    assert!(has(&g, t, "Zombie") && has(&g, t, "Elemental"));
    assert_eq!(g.colors_of(t), [true, false, false, false, false]);
    assert_eq!(g.def_of(t).cost, ManaCost::default());
    assert_eq!(size(&g, t), size(&g, fire));
    // A copy of that token is white, a Zombie and without a mana cost as well (CR 707.2): another
    // token, and a creature that enters as a copy.
    let c = hand(&mut g, 0, "Cackling Counterpart");
    cast_with(&mut g, c, pick(vec![on(t)]));
    let d = hand(&mut g, 0, "Spark Double");
    clone_of(&mut g, d, t);
    let all = named(&g, 0, "Fire Elemental");
    assert_eq!(all.len(), 3);
    assert!(all.contains(&t) && all.contains(&d));
    for x in all {
        assert!(has(&g, x, "Zombie") && has(&g, x, "Elemental"));
        assert_eq!(g.colors_of(x), [true, false, false, false, false]);
        assert_eq!(g.def_of(x).cost, ManaCost::default());
    }
}

// ---------------------------------------------------------------------- existing cards unchanged

/// The same plays with and without a card of this lane in the game, over every hook: what each player
/// has after each.
fn a_game(extra: bool) -> (bool, Vec<String>) {
    let mut g = multi(4);
    if extra {
        library(&mut g, 1, "Mimic Vat");
    }
    let mut log = Vec::new();
    let mut note = |g: &Game| {
        let all: Vec<(i32, i32, i32, bool)> = (0..4)
            .flat_map(|q| g.permanents(q).collect::<Vec<_>>())
            .map(|x| (g.power(x), g.toughness(x), obj(g, x).counters, obj(g, x).tapped))
            .collect();
        let cards: Vec<(usize, usize)> = (0..4)
            .map(|q| (g.players[q].hand.len(), g.players[q].graveyard.len()))
            .collect();
        log.push(format!("{:?} {cards:?} {all:?}", life(g)));
    };
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Phyrexian Rager");
    // Permanent, instant and ability with {X}; a death; a creature that enters.
    let walker = cast_x(&mut g, "Hangarback Walker", 2);
    settle(&mut g);
    assert_eq!(size(&g, walker), (2, 2));
    note(&g);
    cast_x(&mut g, "Devil's Play", 2);
    act(&mut g, Action::Target(on(theirs)));
    settle(&mut g);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    note(&g);
    let w = put(&mut g, 0, "Kessig Wolf Run");
    wolf_run(&mut g, w, 1, bear);
    settle(&mut g);
    note(&g);
    let c = hand(&mut g, 0, "Phyrexian Rager");
    cast_with(&mut g, c, first);
    note(&g);
    // Combat damage to a player, then a turn around the table.
    attack(&mut g, &[bear], 2);
    connect(&mut g, first);
    note(&g);
    onward(&mut g, |g| g.turn == 7 && g.step == Step::Main1);
    note(&g);
    (g.w4copy4.on, log)
}

#[test]
fn existing_cards_play_the_same_at_every_hook() {
    let (without, with) = (a_game(false), a_game(true));
    assert!(!without.0 && with.0);
    assert_eq!(without.1, with.1);
    assert!(without.1[4].starts_with("[39, 40, 37, 40]"), "{}", without.1[4]);
}
