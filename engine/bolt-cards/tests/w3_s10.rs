//! Cards push 3, Standard lane S10. Scripts in src/scripts/w3_s10.rs. Helpers copied from
//! tests/w2_l8.rs.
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

/// Names each of `want` that's offered, then finishes choosing targets (`No`) where that's legal.
fn only(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .chain([Action::No])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// One game step: a pass, no attacks or blocks, else the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => g.legal_actions()[0],
    };
    act(g, a);
}

#[test]
fn every_lane_w3_s10_card_is_supported() {
    for name in bolt_cards::scripts::W3_S10_SCRIPTED {
        supported(name);
    }
    // Supported without a script (keywords only).
    for name in ["Leonin Skyhunter", "Fire Elemental", "Magnigoth Sentry"] {
        supported(name);
    }
    // Parked: what each card needs from bolt-core.
    // Deepchannel Duelist: needs a lord scope that counts changelings — Scope::OtherYourSubtype reads has_base_subtype, so changelings miss the bonus
    // Wanderwine Farewell: needs a 1/1 white and blue Merfolk token, one per permanent returned — no such token (key would be merfolk_1_1_white_blue)
    // Bristlebane Outrider: needs a "creature entered this turn" static condition — no StaticCondition for another creature entering under your control this turn
    // Reluctant Dounguard: needs a -1/-1 counter trigger condition — no Condition for the source having a -1/-1 counter as another creature enters
    // Gravelgill Scoundrel: needs a "you may tap another untapped creature" effect — no Decision to pick the creature to tap on resolution
}
#[test]
fn nightmare_sower_shrinks_a_creature_only_on_an_opponents_turn() {
    let mut g = game2();
    put(&mut g, 0, "Nightmare Sower");
    let b = put(&mut g, 1, "Grizzly Bears");
    let o = hand(&mut g, 0, "Opt");
    cast_with(&mut g, o, only(vec![obj(b)]));
    assert_eq!(pt(&g, b), (2, 2), "your own turn: nothing");
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    let o = hand(&mut g, 0, "Opt");
    cast_with(&mut g, o, only(vec![obj(b)]));
    assert_eq!(pt(&g, b), (1, 1));
    assert_eq!(g.obj(b).counters, -1);
}

#[test]
fn impolite_entrance_gives_trample_and_haste_and_draws() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Impolite Entrance");
    let l = lib(&g, 0);
    cast_with(&mut g, c, only(vec![obj(b)]));
    assert!(g.keywords(b).has(Keywords::TRAMPLE) && g.keywords(b).has(Keywords::HASTE));
    assert_eq!(lib(&g, 0), l - 1);
}

#[test]
fn twinflame_travelers_doubles_another_elementals_triggers_only() {
    let mut g = game2();
    put(&mut g, 0, "Twinflame Travelers");
    let m = hand(&mut g, 0, "Mulldrifter");
    let l = lib(&g, 0);
    act(&mut g, Action::Cast(m));
    settle(&mut g);
    assert_eq!(lib(&g, 0), l - 4, "draw two, twice");
    let b = hand(&mut g, 0, "Elvish Visionary");
    let l = lib(&g, 0);
    act(&mut g, Action::Cast(b));
    settle(&mut g);
    assert_eq!(lib(&g, 0), l - 1, "not an Elemental: once");
}

#[test]
fn bile_vial_boggart_leaves_a_minus_counter_as_it_dies() {
    let mut g = game2();
    let b = put(&mut g, 0, "Bile-Vial Boggart");
    let x = put(&mut g, 1, "Colossal Dreadmaw");
    let bolt = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(b)));
    run(&mut g, only(vec![obj(x)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(pt(&g, x), (5, 5));
}

#[test]
fn cinder_strike_deals_two_or_four_with_blight() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Colossal Dreadmaw");
    let x = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Cinder Strike");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, only(vec![obj(x)]));
    assert_eq!(g.obj(x).zone, Zone::Battlefield, "2 damage isn't enough");
    assert_eq!(g.obj(mine).counters, 0);
    let mut g = game2();
    let mine = put(&mut g, 0, "Colossal Dreadmaw");
    let x = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Cinder Strike");
    assert!(
        !g.legal_actions().contains(&Action::CastModal(c, 1)),
        "4 damage only with the blight"
    );
    act(&mut g, Action::CastWith(c, mine));
    run(&mut g, only(vec![obj(x)]));
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).counters, -1);
}
