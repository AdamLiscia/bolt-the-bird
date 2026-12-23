//! Cards push 3, Standard lane S2. Scripts in src/scripts/w3_s2.rs. Helpers copied from tests/w2_l8.rs.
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

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| hand_len(g, p)).collect()
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Puts `n` Plains into `p`'s graveyard.
fn fill_graveyard(g: &mut Game, p: usize, n: usize) {
    for _ in 0..n {
        graveyard(g, p, "Plains");
    }
}

fn lands(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.types_of(x).land).count()
}

/// Answers `mode` when a mode is chosen, then each of `targets` once as it's offered, and stops
/// choosing optional targets once they are used up; `yes` answers yes-or-no questions.
fn aim(mode: Option<u8>, targets: Vec<Target>, yes: bool) -> impl FnMut(&Game) -> Action {
    let mut left = targets;
    move |g: &Game| {
        let l = g.legal_actions();
        if let Some(m) = mode {
            if l.contains(&Action::Mode(m)) {
                return Action::Mode(m);
            }
        }
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            if let Some(i) = left.iter().position(|&t| l.contains(&Action::Target(t))) {
                return Action::Target(left.remove(i));
            }
            if l.contains(&Action::No) {
                return Action::No;
            }
        }
        // A library search finds the first card offered.
        if let Some(&a) = l.iter().find(|a| matches!(a, Action::Pick(_))) {
            return a;
        }
        match yes {
            true if l.contains(&Action::Yes) => Action::Yes,
            false if l.contains(&Action::No) => Action::No,
            _ => l[0],
        }
    }
}

fn aim_at(targets: Vec<Target>) -> impl FnMut(&Game) -> Action {
    aim(None, targets, true)
}

/// Casts `name` from player 0's hand with `f`'s answers and resolves it all.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

/// Casts mode `m` of `name` at `targets`.
fn cast_mode(g: &mut Game, name: &str, m: u8, targets: Vec<Target>) -> ObjId {
    let c = hand(g, 0, name);
    act(g, Action::CastModal(c, m));
    run(g, aim_at(targets));
    c
}

fn to_attackers(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(0)) {
        act(g, Action::PassPriority);
    }
}

/// Player 0 attacks with `who`; the attack triggers resolve with `f`'s answers.
fn attack(g: &mut Game, who: &[ObjId], f: impl FnMut(&Game) -> Action) {
    to_attackers(g);
    for &x in who {
        act(g, Action::Attack(x));
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2);
}

/// Activates ability `n` of `id` with `f`'s answers and resolves it.
fn use_ability(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

/// The targets offered at the next target choice.
fn offered(g: &mut Game) -> Vec<ObjId> {
    let mut guard = 0;
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        guard += 1;
        assert!(guard < 50, "no target choice");
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    object_targets(g)
}

/// Goes through combat with no blocks until something has to be chosen.
fn to_choice(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_)) {
        guard += 1;
        assert!(guard < 100, "no choice");
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn in_graveyard(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Graveyard
}

const P0: Target = Target::Player(0);
const P1: Target = Target::Player(1);
const P2: Target = Target::Player(2);

#[test]
fn wesley_crusher_counters_and_bounces() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let div = hand(&mut g, 0, "Divination");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Cast(div));
    let wesley = hand(&mut g, 0, "Wesley Crusher, Starfleet Cadet");
    act(&mut g, Action::Cast(wesley));
    // Modes 1 and 2; "unless its controller pays" is declined.
    run(&mut g, aim(Some(0), vec![obj(div), obj(bears)], false));
    assert!(in_graveyard(&g, div), "countered");
    assert_eq!(hand_len(&g, 0), before - 1, "Divination drew nothing");
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(g.obj(angel).zone, Zone::Battlefield);
}

#[test]
fn wesley_crusher_makes_unblockable_and_loots_seat_2_of_4() {
    let mut g = game_n(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let before = hands(&g);
    let library = g.players[2].library.len();
    cast(
        &mut g,
        "Wesley Crusher, Starfleet Cadet",
        aim(Some(5), vec![obj(bears), P2], true),
    );
    assert!(g.keywords(bears).has(Keywords::UNBLOCKABLE));
    assert_eq!(hands(&g), before, "drew two, discarded two");
    assert_eq!(g.players[2].library.len(), library - 2);
    let graveyards: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    assert_eq!(graveyards, [0, 0, 2, 0]);
}

#[test]
fn wesley_crusher_bounces_only_mana_value_two_or_less() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let wesley = hand(&mut g, 0, "Wesley Crusher, Starfleet Cadet");
    act(&mut g, Action::Cast(wesley));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => Action::Mode(3),
        };
        act(&mut g, a);
    }
    let t = object_targets(&g);
    assert!(t.contains(&bears) && !t.contains(&angel));
}

#[test]
fn nivar_science_academy_triggers_only_when_it_enters_untapped() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Ni'Var Science Academy");
    act(&mut g, Action::PlayLand(a));
    run(&mut g, aim(Some(0), vec![obj(bears)], true));
    assert!(!g.obj(a).tapped);
    assert!(g.keywords(bears).has(Keywords::FLYING));

    let mut g = game2();
    let d = put(&mut g, 0, "Diviner of Victory // Unwind History");
    let a = hand(&mut g, 0, "Ni'Var Science Academy");
    act(&mut g, Action::PlayLand(a));
    run(&mut g, aim(Some(1), vec![], true));
    assert_eq!(g.power(d), 2, "surveilled");

    let mut g = game_with(2, 0);
    put(&mut g, 0, "Island");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Ni'Var Science Academy");
    act(&mut g, Action::PlayLand(a));
    assert!(g.obj(a).tapped, "one other land");
    assert!(g.items.is_empty() && g.triggered.is_empty(), "no trigger");
    settle(&mut g);
    assert!(!g.keywords(bears).has(Keywords::FLYING));
}

#[test]
fn de_evolve_shrinks_and_exiles_at_threshold() {
    let mut g = game_n(4);
    let bear = put(&mut g, 1, "Alpine Grizzly");
    cast(&mut g, "De-evolve", aim_at(vec![obj(bear)]));
    assert_eq!((g.power(bear), g.toughness(bear)), (0, 2));
    assert!(g.keywords(bear).has(Keywords::CANT_BLOCK));
    assert!(g.has_subtype(bear, "Salamander") && !g.has_subtype(bear, "Bear"));
    fill_graveyard(&mut g, 0, 6);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(bear).zone, Zone::Battlefield, "six cards");
    fill_graveyard(&mut g, 1, 7);
    turn_of(&mut g, 5, 2);
    assert_eq!(
        g.obj(bear).zone,
        Zone::Battlefield,
        "their graveyard doesn't count"
    );
    fill_graveyard(&mut g, 0, 1);
    turn_of(&mut g, 6, 3);
    assert_eq!(g.obj(bear).zone, Zone::Exile, "each upkeep, seat 3's too");
    assert_eq!(named(&g, 0, "De-evolve").len(), 0);
}

#[test]
fn jake_sisko_investigates_on_the_second_resolution() {
    let mut g = game2();
    put(&mut g, 0, "Jake Sisko, War Correspondent");
    let land = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(land));
    settle(&mut g);
    assert_eq!(life(&g), [41, 40]);
    assert_eq!(tokens(&g, 0, "Clue").len(), 0);
    for (n, clues) in [(42, 1), (43, 1)] {
        cast(&mut g, "Rampant Growth", aim_at(vec![]));
        assert_eq!(life(&g)[0], n);
        assert_eq!(tokens(&g, 0, "Clue").len(), clues, "only the second time");
    }
}

#[test]
fn dvana_tendi_untaps_another_permanent_and_surveils() {
    let mut g = game2();
    let tendi = put(&mut g, 0, "D'Vana Tendi, Optimistic Ensign");
    let diviner = put(&mut g, 0, "Diviner of Victory // Unwind History");
    let theirs = put(&mut g, 1, "Sol Ring");
    g.objects[theirs.0 as usize].tapped = true;
    act(&mut g, Action::Activate(tendi, 0));
    let t = object_targets(&g);
    assert!(t.contains(&theirs) && !t.contains(&tendi), "another, anyone's");
    act(&mut g, Action::Target(obj(theirs)));
    settle(&mut g);
    assert!(!g.obj(theirs).tapped && g.obj(tendi).tapped);
    assert_eq!(g.power(diviner), 1);
    use_ability(&mut g, tendi, 1, first);
    assert_eq!(g.power(diviner), 2, "surveilled");
}

#[test]
fn spock_takes_a_noncreature_nonland_card() {
    let mut g = game2();
    let bolt = top(&mut g, 0, "Lightning Bolt");
    let bears = top(&mut g, 0, "Grizzly Bears");
    let library = g.players[0].library.len();
    let mut taken = false;
    cast(&mut g, "Spock, Always Your Friend", |g| {
        let l = g.legal_actions();
        if !taken && l.contains(&Action::Pick(bolt)) {
            assert!(!l.contains(&Action::Pick(bears)), "noncreature");
            taken = true;
            return Action::Pick(bolt);
        }
        l[0]
    });
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
    assert_eq!(g.obj(bears).zone, Zone::Library);
    assert_eq!(g.players[0].library.len(), library - 1);
}

#[test]
fn type_2_phaser_stuns_and_equips() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Serra Angel");
    let other = put(&mut g, 1, "Grizzly Bears");
    let phaser = hand(&mut g, 0, "Type-2 Phaser");
    act(&mut g, Action::Cast(phaser));
    assert_eq!(offered(&mut g), [theirs, other], "an opponent controls");
    run(&mut g, aim_at(vec![obj(theirs)]));
    assert!(g.obj(theirs).tapped && !g.obj(other).tapped);
    assert_eq!(g.obj(theirs).stun, 1);
    use_ability(&mut g, phaser, 0, aim_at(vec![obj(mine)]));
    assert_eq!((g.power(mine), g.toughness(mine)), (5, 2));
}

#[test]
fn command_decision_destroys_the_strong_or_draws() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let ancients = put(&mut g, 1, "Shivan Dragon");
    let c = hand(&mut g, 0, "Command Decision");
    act(&mut g, Action::CastModal(c, 0));
    let t = object_targets(&g);
    assert!(t.contains(&angel) && t.contains(&ancients) && !t.contains(&bears));
    run(&mut g, aim_at(vec![obj(angel)]));
    assert!(in_graveyard(&g, angel));
    let n = hand_len(&g, 0);
    cast_mode(&mut g, "Command Decision", 1, vec![]);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn set_phasers_stuns_or_kills_an_attacker() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let other = put(&mut g, 1, "Serra Angel");
    cast_mode(&mut g, "Set Phasers to . . .", 0, vec![obj(angel)]);
    assert!(g.obj(angel).tapped && g.obj(angel).stun == 1 && !g.obj(other).tapped);
    let c = hand(&mut g, 0, "Set Phasers to . . .");
    assert!(
        !g.legal_actions().contains(&Action::CastModal(c, 1)),
        "nothing is attacking"
    );
    attack(&mut g, &[bears], first);
    act(&mut g, Action::CastModal(c, 1));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert_eq!(object_targets(&g), [bears], "the attacker only");
    }
    run(&mut g, aim_at(vec![obj(bears)]));
    assert!(in_graveyard(&g, bears));
}

#[test]
fn fugitive_listener_and_rank_rat_make_each_opponent_of_4_discard() {
    for name in ["Fugitive Listener", "Rank Rat"] {
        let mut g = game_n(4);
        let before = hands(&g);
        cast(&mut g, name, first);
        assert_eq!(
            hands(&g),
            [before[0], before[1] - 1, before[2] - 1, before[3] - 1],
            "{name}"
        );
    }
}

#[test]
fn tal_shiar_operative_gives_deathtouch_or_surveils() {
    let mut g = game2();
    let spy = put(&mut g, 0, "Tal Shiar Operative");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    attack(&mut g, &[spy], aim(Some(0), vec![obj(theirs), obj(bears)], true));
    assert!(g.keywords(bears).has(Keywords::DEATHTOUCH), "one you control");
    assert!(!g.keywords(theirs).has(Keywords::DEATHTOUCH));

    let mut g = game2();
    let spy = put(&mut g, 0, "Tal Shiar Operative");
    let diviner = put(&mut g, 0, "Diviner of Victory // Unwind History");
    attack(&mut g, &[spy], aim(Some(1), vec![], true));
    assert_eq!(g.power(diviner), 2, "surveilled");
    assert!(!g.keywords(spy).has(Keywords::DEATHTOUCH));
}

#[test]
fn perils_of_the_past_pumps_or_destroys_an_artifact() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 1, "Sol Ring");
    let stone = put(&mut g, 1, "Mind Stone");
    cast_mode(&mut g, "Perils of the Past", 0, vec![obj(bears)]);
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 4));
    let c = hand(&mut g, 0, "Perils of the Past");
    act(&mut g, Action::CastModal(c, 1));
    assert_eq!(object_targets(&g), [ring, stone], "artifacts only");
    run(&mut g, aim_at(vec![obj(ring)]));
    assert!(in_graveyard(&g, ring));
}

#[test]
fn moopsy_gains_reach_until_end_of_turn() {
    let mut g = game2();
    let m = put(&mut g, 0, "Moopsy");
    assert!(g.keywords(m).has(Keywords::DEATHTOUCH) && !g.keywords(m).has(Keywords::REACH));
    use_ability(&mut g, m, 0, first);
    assert!(g.keywords(m).has(Keywords::REACH));
    advance(&mut g, |g| g.turn == 4);
    assert!(!g.keywords(m).has(Keywords::REACH));
}

#[test]
fn tea_earl_grey_hot_draws_then_burns_seat_2_of_4_or_heals() {
    let mut g = game_n(4);
    let n = hand_len(&g, 0);
    let tea = cast(&mut g, "Tea, Earl Grey, Hot", first);
    assert_eq!(hand_len(&g, 0), n + 1);
    act(&mut g, Action::Activate(tea, 0));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Target(P2)) && !l.contains(&Action::Target(P0)));
    run(&mut g, aim_at(vec![P2]));
    assert_eq!(life(&g), [40, 40, 38, 40]);
    assert!(in_graveyard(&g, tea));
    let tea = put(&mut g, 0, "Tea, Earl Grey, Hot");
    use_ability(&mut g, tea, 1, first);
    assert_eq!(life(&g), [43, 40, 38, 40]);
    assert!(in_graveyard(&g, tea));
}

#[test]
fn qonos_enters_tapped_and_gains_a_life() {
    let mut g = game2();
    let q = hand(&mut g, 0, "Qo'noS");
    act(&mut g, Action::PlayLand(q));
    settle(&mut g);
    assert!(g.obj(q).tapped);
    assert_eq!(life(&g), [41, 40]);
    g.objects[q.0 as usize].tapped = false;
    g.manual_mana[0] = true;
    let l = g.legal_actions();
    let makes: Vec<u8> = (0..6)
        .filter(|&c| l.contains(&Action::TapForMana(q, c)))
        .collect();
    assert_eq!(makes, [2, 3], "black or red");
}

#[test]
fn diviner_of_victory_bounces_surveils_and_grows() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let cub = put(&mut g, 1, "Bear Cub");
    let angel = put(&mut g, 1, "Serra Angel");
    let d = cast(&mut g, "Diviner of Victory // Unwind History", first);
    assert!(g.is_prepared(d));
    assert_eq!(g.power(d), 1);
    act(&mut g, Action::CastOmen(d));
    assert!(!g.is_prepared(d));
    let t = offered(&mut g);
    assert!(t.contains(&bears) && t.contains(&cub));
    assert!(!t.contains(&mine) && !t.contains(&angel));
    run(&mut g, aim_at(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!((g.power(d), g.toughness(d)), (2, 2), "the surveil");
}

#[test]
fn mind_meanderer_fights_and_is_vigilant_with_a_jace() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let m = cast(&mut g, "Mind Meanderer", aim_at(vec![obj(bears)]));
    assert!(in_graveyard(&g, bears));
    assert_eq!(g.obj(m).damage, 2);
    assert!(g.keywords(m).has(Keywords::FLYING) && !g.keywords(m).has(Keywords::VIGILANCE));
    let jace = put(&mut g, 0, "Jace Beleren");
    g.objects[jace.0 as usize].loyalty = 3;
    assert!(g.keywords(m).has(Keywords::VIGILANCE));
    let angel = put(&mut g, 1, "Serra Angel");
    let m = cast(&mut g, "Mind Meanderer", aim_at(vec![]));
    assert_eq!((g.obj(m).damage, g.obj(angel).damage), (0, 0), "up to one");
}

#[test]
fn twisted_fates_destroys_and_grows_the_team_of_seat_2_of_4() {
    let mut g = game_n(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let ring = put(&mut g, 1, "Sol Ring");
    let f = hand(&mut g, 0, "Twisted Fates");
    act(&mut g, Action::Cast(f));
    assert!(object_targets(&g).iter().all(|&x| !g.types_of(x).land), "nonland");
    run(&mut g, aim_at(vec![obj(ring), P2]));
    assert!(in_graveyard(&g, ring));
    let counters: Vec<i32> = bears.iter().map(|&b| g.obj(b).counters).collect();
    assert_eq!(counters, [0, 0, 1, 0]);
}

#[test]
fn ruric_thar_has_double_prowess_and_draws_when_targeted() {
    let mut g = game2();
    let r = put(&mut g, 0, "Ruric Thar, Biomagus");
    assert!(g.keywords(r).has(Keywords::FLYING));
    let n = hand_len(&g, 0);
    cast(&mut g, "Giant Growth", aim_at(vec![obj(r)]));
    assert_eq!((g.power(r), g.toughness(r)), (4 + 2 + 3, 6 + 2 + 3), "twice");
    assert_eq!(hand_len(&g, 0), n, "your own spell doesn't count");
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(bolt));
    run(&mut g, aim_at(vec![obj(r)]));
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(g.obj(r).damage, 3);
}

#[test]
fn yoshimaru_starts_a_fight_and_grows_the_nonlegendary() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Alpine Grizzly");
    let cub = put(&mut g, 0, "Bear Cub");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let y = hand(&mut g, 0, "Yoshimaru, Scrappy Stray");
    act(&mut g, Action::Cast(y));
    assert_eq!(offered(&mut g), [mine, cub], "another creature you control");
    run(&mut g, aim_at(vec![obj(mine), obj(theirs)]));
    assert!(in_graveyard(&g, mine) && in_graveyard(&g, theirs));
    act(&mut g, Action::Activate(y, 0));
    let bears = put(&mut g, 0, "Grizzly Bears");
    let t = object_targets(&g);
    assert!(
        t.contains(&cub) && t.contains(&bears) && !t.contains(&y),
        "nonlegendary"
    );
    run(&mut g, aim_at(vec![obj(cub)]));
    assert_eq!(g.obj(cub).counters, 1);

    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    cast(&mut g, "Yoshimaru, Scrappy Stray", aim_at(vec![obj(mine)]));
    assert_eq!((g.obj(mine).damage, g.obj(theirs).damage), (0, 0), "up to one");
}

#[test]
fn cryotheory_adept_has_prowess_and_stuns_from_the_graveyard() {
    let mut g = game2();
    let a = put(&mut g, 0, "Cryotheory Adept");
    cast(&mut g, "Divination", first);
    assert_eq!((g.power(a), g.toughness(a)), (3, 2));
    cast(&mut g, "Grizzly Bears", first);
    assert_eq!(g.power(a), 3, "not a creature spell");
    let dead = graveyard(&mut g, 0, "Cryotheory Adept");
    let angel = put(&mut g, 1, "Serra Angel");
    use_ability(&mut g, dead, 0, aim_at(vec![obj(angel)]));
    assert!(g.obj(angel).tapped && g.obj(angel).stun == 1);
    assert_eq!(g.obj(dead).zone, Zone::Exile);
    let dead = graveyard(&mut g, 0, "Cryotheory Adept");
    assert!(g.legal_actions().contains(&Action::Activate(dead, 0)));
    attack(&mut g, &[a], first);
    assert!(
        !g.legal_actions().contains(&Action::Activate(dead, 0)),
        "sorcery timing"
    );
}

#[test]
fn blazing_crescendo_lets_you_play_the_card_until_your_next_turn_of_4_ends() {
    let mut g = game_n(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let bolt = top(&mut g, 0, "Lightning Bolt");
    cast(&mut g, "Blazing Crescendo", aim_at(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 3));
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
    let can = |g: &Game| g.legal_actions().contains(&Action::Cast(bolt));
    assert!(can(&g), "this turn");
    for q in 1..4 {
        turn_of(&mut g, 3 + q as u32, q);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        assert!(can(&g), "seat {q}'s turn");
    }
    turn_of(&mut g, 7, 0);
    assert!(can(&g), "your next turn");
    turn_of(&mut g, 8, 1);
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert!(!can(&g), "no longer");
}

#[test]
fn tethermages_advantage_pumps_reach_and_untaps() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    cast(&mut g, "Tethermage's Advantage", aim_at(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    assert!(g.keywords(bears).has(Keywords::REACH) && !g.obj(bears).tapped);
}

#[test]
fn medics_kitesail_flies_and_gains_life_on_attack() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let kite = put(&mut g, 0, "Medic's Kitesail");
    use_ability(&mut g, kite, 0, aim_at(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 2));
    assert!(g.keywords(bears).has(Keywords::FLYING));
    attack(&mut g, &[bears, other], first);
    assert_eq!(life(&g), [41, 40], "the equipped one only");
}

#[test]
fn bejeweled_warg_hits_seat_2_of_4_for_a_counter_or_a_treasure() {
    for m in [0, 1] {
        let mut g = multi(4);
        let warg = put(&mut g, 0, "Bejeweled Warg");
        let bears = put(&mut g, 0, "Grizzly Bears");
        to_attackers(&mut g);
        act(&mut g, Action::AttackPlayer(warg, 2));
        act(&mut g, Action::FinishAttacks);
        to_choice(&mut g);
        run(&mut g, aim(Some(m), vec![obj(bears), obj(warg)], true));
        assert_eq!(life(&g), [40, 40, 37, 40]);
        let (counters, treasures) = if m == 0 { (1, 0) } else { (0, 1) };
        assert_eq!(g.obj(warg).counters, counters);
        assert_eq!(g.obj(bears).counters, 0, "a Wolf");
        assert_eq!(tokens(&g, 0, "Treasure").len(), treasures);
    }
}

#[test]
fn desolation_prowler_pays_life_once_a_turn() {
    let mut g = game2();
    let w = put(&mut g, 0, "Desolation Prowler");
    use_ability(&mut g, w, 0, first);
    assert_eq!(life(&g), [38, 40]);
    assert_eq!((g.power(w), g.toughness(w)), (4, 4));
    assert!(
        !g.legal_actions().contains(&Action::Activate(w, 0)),
        "once each turn"
    );
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    assert!(g.legal_actions().contains(&Action::Activate(w, 0)));
}

#[test]
fn nasty_little_rabbit_needs_power_four() {
    let mut g = game2();
    let r = put(&mut g, 0, "Nasty Little Rabbit");
    put(&mut g, 1, "Serra Angel");
    to_main2(&mut g);
    assert_eq!(g.obj(r).counters, 0, "theirs doesn't count");
    put(&mut g, 0, "Alpine Grizzly");
    turn_of(&mut g, 5, 0);
    to_main2(&mut g);
    assert_eq!(g.obj(r).counters, 1);
}

#[test]
fn dwarven_shortsword_arrives_on_a_dwarf() {
    let mut g = game2();
    let s = cast(&mut g, "Dwarven Shortsword", first);
    let t = tokens(&g, 0, "Dwarf");
    assert_eq!(t.len(), 1);
    let dwarf = t[0];
    assert_eq!(g.obj(s).attached_to.map(|a| a.0), Some(dwarf));
    assert_eq!((g.power(dwarf), g.toughness(dwarf)), (3, 4));
    assert_eq!(g.colors_of(dwarf), [false, false, false, true, false]);
    let bears = put(&mut g, 0, "Grizzly Bears");
    use_ability(&mut g, s, 0, aim_at(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 4));
    assert_eq!((g.power(dwarf), g.toughness(dwarf)), (2, 2));
}

#[test]
fn gollum_feeds_seat_2_of_4_then_comes_from_exile() {
    let mut g = game_n(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Gollum, Silent Slinker // Meager Meal");
    act(&mut g, Action::CastOmen(c));
    run(&mut g, aim_at(vec![P2, obj(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(life(&g), [40, 40, 42, 40]);
    assert_eq!(g.obj(c).zone, Zone::Exile);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(g.keywords(c).has(Keywords::MENACE));
    let c = hand(&mut g, 0, "Gollum, Silent Slinker // Meager Meal");
    act(&mut g, Action::CastOmen(c));
    run(&mut g, aim_at(vec![P0]));
    assert_eq!(life(&g), [42, 40, 42, 40], "no creature needed");
    assert_eq!(g.obj(bears).counters, 1);
}

#[test]
fn well_worn_spatula_gains_two_and_equips() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let s = cast(&mut g, "Well-Worn Spatula", first);
    assert_eq!(life(&g), [42, 40]);
    use_ability(&mut g, s, 0, aim_at(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
}

#[test]
fn captain_americas_shield_taps_a_creature_of_the_defending_seat_2_of_4() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let second = put(&mut g, 2, "Bear Cub");
    let s = put(&mut g, 0, "Captain America's Shield");
    assert!(g.keywords(s).has(Keywords::INDESTRUCTIBLE));
    use_ability(&mut g, s, 0, aim_at(vec![obj(bears[0])]));
    assert_eq!((g.power(bears[0]), g.toughness(bears[0])), (2, 10));
    to_attackers(&mut g);
    act(&mut g, Action::AttackPlayer(bears[0], 2));
    act(&mut g, Action::FinishAttacks);
    assert_eq!(offered(&mut g), [bears[2], second], "the defending player's only");
    run(&mut g, aim_at(vec![obj(bears[2])]));
    let tapped: Vec<bool> = bears.iter().map(|&b| g.obj(b).tapped).collect();
    assert_eq!(tapped, [false, false, true, false], "and vigilance");
}

#[test]
fn madame_masque_connives_and_makes_a_villain_on_the_second_draw() {
    let mut g = game2();
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let m = hand(&mut g, 0, "Madame Masque");
    act(&mut g, Action::Cast(m));
    run(&mut g, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|&a| a == Action::Discard(bolt) || a == Action::Pick(bolt))
            .unwrap_or(l[0])
    });
    assert!(in_graveyard(&g, bolt));
    assert_eq!(g.obj(m).counters, 1, "a nonland card");
    cast(&mut g, "Divination", first);
    cast(&mut g, "Divination", first);
    let t = tokens(&g, 0, "Villain");
    assert_eq!(t.len(), 1, "once, on the second draw");
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (2, 1));
    assert!(g.keywords(t[0]).has(Keywords::MENACE));
    assert_eq!(g.colors_of(t[0]), [false, false, true, false, false]);
}

#[test]
fn death_to_our_enemies_pays_out_on_the_fourth_plan_counter() {
    let mut g = game2();
    let plan = put(&mut g, 0, "Death to Our Enemies");
    let theirs = put(&mut g, 1, "Colossal Dreadmaw");
    cast(&mut g, "Grizzly Bears", first);
    assert_eq!(g.obj(plan).kind_counters, 0, "a creature spell");
    for n in 1..=3 {
        cast(&mut g, "Mishra's Bauble", first);
        assert_eq!(g.obj(plan).kind_counters, n);
    }
    let t = tokens(&g, 0, "Treasure");
    assert_eq!(t.len(), 3);
    assert!(t.iter().all(|&x| g.obj(x).tapped));
    let mut left = vec![P1, obj(theirs)];
    cast(&mut g, "Mishra's Bauble", |g| {
        let l = g.legal_actions();
        if let Pending::Divide(_) = g.pending {
            return if l.contains(&Action::Amount(1)) {
                Action::Amount(1)
            } else {
                l[0]
            };
        }
        match left.iter().position(|&t| l.contains(&Action::Target(t))) {
            Some(i) => Action::Target(left.remove(i)),
            None => l[0],
        }
    });
    assert!(in_graveyard(&g, plan), "sacrificed");
    assert_eq!(tokens(&g, 0, "Treasure").len(), 4);
    assert_eq!(life(&g)[1], 39, "1 to the player and 6 to the creature");
    assert!(in_graveyard(&g, theirs));
}

#[test]
fn hulkling_grows_for_bigger_creatures() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hulkling, Burgeoning Bruiser");
    cast(&mut g, "Grizzly Bears", first);
    assert_eq!(g.obj(h).counters, 0, "2/2 isn't bigger than 2/3");
    cast(&mut g, "Alpine Grizzly", first);
    assert_eq!(g.obj(h).counters, 1, "greater power");
    cast(&mut g, "Indomitable Ancients", first);
    assert_eq!(g.obj(h).counters, 2, "greater toughness");
}

#[test]
fn tigra_grows_on_each_life_gain() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tigra, Feline Fury");
    assert!(g.keywords(t).has(Keywords::FLASH) && g.keywords(t).has(Keywords::TRAMPLE));
    cast(&mut g, "Well-Worn Spatula", first);
    assert_eq!(g.obj(t).counters, 1);
    cast(&mut g, "Well-Worn Spatula", first);
    assert_eq!(g.obj(t).counters, 2);
    cast(&mut g, "Night's Whisper", first);
    assert_eq!(g.obj(t).counters, 2, "losing life isn't gaining");
}

#[test]
fn thor_odinson_has_double_prowess() {
    let mut g = game2();
    let t = put(&mut g, 0, "Thor Odinson");
    assert!(g.keywords(t).has(Keywords::FLYING) && g.keywords(t).has(Keywords::VIGILANCE));
    cast(&mut g, "Divination", first);
    assert_eq!((g.power(t), g.toughness(t)), (6, 6));
    cast(&mut g, "Memnite", first);
    assert_eq!((g.power(t), g.toughness(t)), (6, 6), "a creature spell");
}

#[test]
fn agents_of_shield_pump_a_lone_attacker() {
    let mut g = game2();
    put(&mut g, 0, "Agents of S.H.I.E.L.D.");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[bears], first);
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    let mut g = game2();
    let agents = put(&mut g, 0, "Agents of S.H.I.E.L.D.");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[bears, agents], first);
    assert_eq!((g.power(bears), g.power(agents)), (2, 2), "not alone");
}

#[test]
fn atlantean_cavalry_grows_on_the_second_draw() {
    let mut g = game2();
    let c = put(&mut g, 0, "Atlantean Cavalry");
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(c).counters, 0, "one draw");
    cast(&mut g, "Divination", first);
    cast(&mut g, "Divination", first);
    assert_eq!(g.obj(c).counters, 1, "only the second card");
    assert!(g.keywords(c).has(Keywords::VIGILANCE));
}

#[test]
fn restorative_technique_ramps_seat_2_of_4() {
    let mut g = game_n(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let before: Vec<usize> = (0..4).map(|p| lands(&g, p)).collect();
    let mut searched = false;
    let mut f = aim_at(vec![P2, obj(bears)]);
    cast(&mut g, "Restorative Technique", |g| {
        if g.legal_actions().iter().any(|a| matches!(a, Action::Pick(_))) {
            assert_eq!(g.pending, Pending::Decide(2), "they search");
            searched = true;
        }
        f(g)
    });
    assert!(searched);
    assert_eq!(life(&g), [40, 40, 42, 40]);
    let after: Vec<usize> = (0..4).map(|p| lands(&g, p)).collect();
    assert_eq!(after, [before[0], before[1], before[2] + 1, before[3]]);
    let new = g.permanents(2).last().unwrap();
    assert!(g.types_of(new).land && g.obj(new).tapped);
    assert_eq!(g.obj(bears).counters, 1);
    cast(&mut g, "Restorative Technique", aim_at(vec![P2]));
    assert_eq!(g.obj(bears).counters, 1, "up to one");
    assert_eq!(life(&g), [40, 40, 44, 40]);
}

#[test]
fn herbie_draws_and_may_drop_a_land() {
    let mut g = game2();
    let land = hand(&mut g, 0, "Forest");
    let n = hand_len(&g, 0);
    cast(&mut g, "H.E.R.B.I.E. Scout Unit", |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(land)) {
            Action::Pick(land)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(land).zone, Zone::Battlefield);
    assert!(g.obj(land).tapped);
    assert_eq!(hand_len(&g, 0), n, "drew one, put one down");
    cast(&mut g, "H.E.R.B.I.E. Scout Unit", no_or_first);
    assert_eq!(hand_len(&g, 0), n + 1, "may");
}

#[test]
fn the_dawning_archaic_is_cheaper_and_recasts_a_spell() {
    let mut g = game_with(2, 1);
    let a = hand(&mut g, 0, "The Dawning Archaic");
    for _ in 0..4 {
        graveyard(&mut g, 0, "Divination");
    }
    assert!(
        !g.legal_actions().contains(&Action::Cast(a)),
        "costs 6 with 5 lands"
    );
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(a));
    settle(&mut g);
    assert!(g.keywords(a).has(Keywords::REACH));
    let theirs = graveyard(&mut g, 1, "Lightning Bolt");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    g.objects[a.0 as usize].since_turn = 0;
    to_attackers(&mut g);
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::FinishAttacks);
    let t = offered(&mut g);
    assert!(t.contains(&bolt) && !t.contains(&theirs) && !t.contains(&bears));
    let mut guard = 0;
    let mut cast_it = false;
    while !cast_it || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 60, "stuck at {:?} {:?}", g.pending, g.legal_actions());
        let l = g.legal_actions();
        let wants = [
            Action::Target(obj(bolt)),
            Action::Cast(bolt),
            Action::CastFromGraveyard(bolt),
            Action::Pick(bolt),
            Action::Target(P1),
        ];
        let a = wants.into_iter().find(|w| l.contains(w)).unwrap_or(l[0]);
        cast_it |= a == Action::Target(P1);
        act(&mut g, a);
    }
    assert_eq!(life(&g)[1], 37, "cast for free");
    assert_eq!(g.obj(bolt).zone, Zone::Exile);
}

#[test]
fn germination_practicum_grows_the_team_every_turn() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let p = cast(&mut g, "Germination Practicum", first);
    assert_eq!((g.obj(mine).counters, g.obj(theirs).counters), (2, 0));
    assert_eq!(g.obj(p).zone, Zone::Exile);
    assert_eq!(g.paradigms.len(), 1);
    g.start_turn(5, 0);
    let mut guard = 0;
    while g.step != Step::BeginCombat {
        guard += 1;
        assert!(guard < 100);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => yes_or_first(&g),
        };
        act(&mut g, a);
    }
    assert_eq!(g.obj(mine).counters, 4, "a free copy at your first main phase");
}

#[test]
fn daydream_blinks_with_a_counter_and_flashes_back() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let cub = put(&mut g, 0, "Bear Cub");
    put(&mut g, 1, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Daydream");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), [bears, cub], "you control");
    run(&mut g, aim_at(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).counters, 1);
    assert!(!g.obj(bears).tapped, "a new object");
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, aim_at(vec![obj(bears)]));
    assert_eq!(g.obj(bears).counters, 1, "a new object again");
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn spiritcall_enthusiast_is_prepared_by_tokens() {
    let mut g = game2();
    let e = put(&mut g, 0, "Spiritcall Enthusiast // Scrollboost");
    assert!(!g.is_prepared(e), "doesn't enter prepared");
    let bears = cast(&mut g, "Grizzly Bears", first);
    assert!(!g.is_prepared(e), "not a token");
    cast(&mut g, "Dwarven Shortsword", first);
    assert!(g.is_prepared(e));
    for _ in 0..3 {
        put(&mut g, 0, "Plains");
    }
    act(&mut g, Action::CastOmen(e));
    run(&mut g, aim_at(vec![obj(bears), obj(e)]));
    assert!(!g.is_prepared(e));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    assert_eq!((g.power(e), g.toughness(e)), (5, 5));
}

#[test]
fn proctors_gaze_bounces_and_ramps() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let n = lands(&g, 0);
    cast(&mut g, "Proctor's Gaze", aim_at(vec![obj(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    assert_eq!(lands(&g, 0), n + 1);
    let stone = put(&mut g, 1, "Mind Stone");
    cast(&mut g, "Proctor's Gaze", aim_at(vec![]));
    assert_eq!(lands(&g, 0), n + 2, "up to one target");
    assert_eq!(g.obj(stone).zone, Zone::Battlefield);
}

#[test]
fn interjection_pumps_with_first_strike() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    cast(&mut g, "Interjection", aim_at(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    assert!(g.keywords(bears).has(Keywords::FIRST_STRIKE));
}

#[test]
fn adventurous_eater_has_a_bite_once() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let e = cast(&mut g, "Adventurous Eater // Have a Bite", first);
    assert!(g.is_prepared(e));
    act(&mut g, Action::CastOmen(e));
    run(&mut g, aim_at(vec![obj(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(life(&g), [41, 40]);
    assert!(!g.legal_actions().contains(&Action::CastOmen(e)));
}

#[test]
fn sneering_shadewriter_drains_each_opponent_of_4() {
    let mut g = game_n(4);
    let s = cast(&mut g, "Sneering Shadewriter", first);
    assert_eq!(life(&g), [42, 38, 38, 38]);
    assert!(g.keywords(s).has(Keywords::FLYING));
}

#[test]
fn glorious_decay_has_three_modes() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let angel = put(&mut g, 1, "Serra Angel");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let bears = put(&mut g, 1, "Grizzly Bears");
    cast_mode(&mut g, "Glorious Decay", 0, vec![obj(ring)]);
    assert!(in_graveyard(&g, ring));
    let c = hand(&mut g, 0, "Glorious Decay");
    act(&mut g, Action::CastModal(c, 1));
    let t = object_targets(&g);
    assert!(t.contains(&angel) && t.contains(&dragon) && !t.contains(&bears));
    run(&mut g, aim_at(vec![obj(angel)]));
    assert!(in_graveyard(&g, angel));
    let n = hand_len(&g, 0);
    cast_mode(&mut g, "Glorious Decay", 2, vec![obj(angel)]);
    assert_eq!(g.obj(angel).zone, Zone::Exile);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn pursue_the_past_gains_and_may_rummage_for_two() {
    let mut g = game2();
    let n = hand_len(&g, 0);
    let c = cast(&mut g, "Pursue the Past", no_or_first);
    assert_eq!(life(&g), [42, 40]);
    assert_eq!(hand_len(&g, 0), n, "may");
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, yes_or_first);
    assert_eq!(life(&g), [44, 40]);
    assert_eq!(hand_len(&g, 0), n + 1, "one for two");
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn agent_bishop_grows_up_to_two_different_creatures() {
    let mut g = game2();
    let b = put(&mut g, 0, "Agent Bishop, Man in Black");
    let bears = put(&mut g, 0, "Grizzly Bears");
    offered(&mut g);
    assert_eq!(g.step, Step::BeginCombat);
    act(&mut g, Action::Target(obj(bears)));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert!(!object_targets(&g).contains(&bears), "two different ones");
    }
    run(&mut g, aim_at(vec![obj(b)]));
    assert_eq!((g.obj(b).counters, g.obj(bears).counters), (1, 1));
    turn_of(&mut g, 4, 1);
    to_main2(&mut g);
    assert_eq!(
        (g.obj(b).counters, g.obj(bears).counters),
        (1, 1),
        "your turn only"
    );
}

#[test]
fn metalhead_bounces_another_and_eats_artifacts() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let m = hand(&mut g, 0, "Metalhead");
    act(&mut g, Action::Cast(m));
    assert!(!offered(&mut g).contains(&m), "other");
    run(&mut g, aim_at(vec![obj(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    let can = |g: &Game, v| g.legal_actions().contains(&Action::ActivateWith(m, 0, v));
    assert!(!can(&g, m), "another artifact");
    let stone = put(&mut g, 0, "Mind Stone");
    assert!(can(&g, stone) && !can(&g, m));
    act(&mut g, Action::ActivateWith(m, 0, stone));
    settle(&mut g);
    assert!(in_graveyard(&g, stone));
    assert_eq!(g.obj(m).counters, 1);
    assert!(g.keywords(m).has(Keywords::MENACE) && g.keywords(m).has(Keywords::HASTE));
}

#[test]
fn grounded_for_life_is_cheaper_on_a_tapped_creature() {
    let mut g = game_with(2, 0);
    for _ in 0..2 {
        put(&mut g, 0, "Plains");
    }
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Grounded for Life");
    assert!(!g.legal_actions().contains(&Action::Cast(c)), "five mana");
    g.objects[bears.0 as usize].tapped = true;
    act(&mut g, Action::Cast(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        assert!(
            !object_targets(&g).contains(&angel),
            "can't afford the untapped one"
        );
    }
    run(&mut g, aim_at(vec![obj(bears)]));
    assert!(in_graveyard(&g, bears));
}

#[test]
fn donatello_draws_only_with_an_artifact() {
    let mut g = game2();
    put(&mut g, 1, "Sol Ring");
    let n = hand_len(&g, 0);
    cast(&mut g, "Donatello, Turtle Techie", first);
    assert_eq!(hand_len(&g, 0), n);
    let mut g = game2();
    put(&mut g, 0, "Sol Ring");
    cast(&mut g, "Donatello, Turtle Techie", first);
    assert_eq!(hand_len(&g, 0), n + 1);
}

#[test]
fn bot_bashing_time_exiles_what_would_die_this_turn() {
    let mut g = game2();
    let angel = put(&mut g, 1, "Serra Angel");
    let wall = put(&mut g, 1, "Indomitable Ancients");
    cast(&mut g, "Bot Bashing Time", aim_at(vec![obj(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Exile);
    cast(&mut g, "Bot Bashing Time", aim_at(vec![obj(wall)]));
    assert_eq!(g.obj(wall).damage, 6);
    cast(&mut g, "Murder", aim_at(vec![obj(wall)]));
    assert_eq!(g.obj(wall).zone, Zone::Exile, "later this turn");
}

#[test]
fn rock_soldiers_destroy_a_noncreature_artifact() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let memnite = put(&mut g, 1, "Memnite");
    let r = hand(&mut g, 0, "Rock Soldiers");
    act(&mut g, Action::Cast(r));
    assert_eq!(offered(&mut g), [ring]);
    run(&mut g, aim_at(vec![obj(ring)]));
    assert!(in_graveyard(&g, ring));
    assert_eq!(g.obj(memnite).zone, Zone::Battlefield);
    let ring = put(&mut g, 1, "Sol Ring");
    cast(&mut g, "Rock Soldiers", aim_at(vec![]));
    assert_eq!(g.obj(ring).zone, Zone::Battlefield, "up to one");
}

#[test]
fn mouser_mark_iii_needs_another_artifact_to_attack() {
    for artifact in [false, true] {
        let mut g = game2();
        let m = put(&mut g, 0, "Mouser Mark III");
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 1, "Sol Ring");
        if artifact {
            put(&mut g, 0, "Sol Ring");
        }
        to_attackers(&mut g);
        assert_eq!(g.legal_actions().contains(&Action::Attack(m)), artifact);
    }
}

#[test]
fn champions_of_the_shoal_exile_a_merfolk_stun_and_give_it_back() {
    let mut g = game2();
    let champion = hand(&mut g, 0, "Champions of the Shoal");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Cast(champion)) && !l.contains(&Action::CastWith(champion, bears)));
    let guard = hand(&mut g, 0, "Maritime Guard");
    let angel = put(&mut g, 1, "Serra Angel");
    act(&mut g, Action::CastWith(champion, guard));
    assert_eq!(g.obj(guard).zone, Zone::Exile);
    run(&mut g, aim_at(vec![obj(angel)]));
    assert_eq!(g.obj(angel).stun, 1, "enters");
    g.objects[champion.0 as usize].since_turn = 0;
    attack(&mut g, &[champion], aim_at(vec![obj(angel)]));
    assert_eq!(g.obj(angel).stun, 2, "becomes tapped");
    cast(&mut g, "Murder", aim_at(vec![obj(champion)]));
    assert_eq!(g.obj(guard).zone, Zone::Hand);
}

#[test]
fn brigids_command_copies_a_kithkin_and_gives_one_to_seat_2_of_4() {
    // The pairs in order: 1-2, 1-3, 1-4, 2-3, 2-4, 3-4.
    let mut g = game_n(4);
    let kithkin = put(&mut g, 0, "Mistmeadow Skulk");
    let other = put(&mut g, 0, "Augury Adept");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 2, "Augury Adept");
    let c = hand(&mut g, 0, "Brigid's Command");
    act(&mut g, Action::CastModal(c, 0));
    assert_eq!(object_targets(&g), [kithkin, other], "a Kithkin you control");
    run(&mut g, aim_at(vec![obj(kithkin), P2]));
    assert_eq!(tokens(&g, 0, "Mistmeadow Skulk").len(), 1);
    let made: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Kithkin").len()).collect();
    assert_eq!(made, [0, 0, 1, 0]);
    let t = tokens(&g, 2, "Kithkin")[0];
    assert_eq!(g.colors_of(t), [true, false, false, false, true]);
    assert_eq!((g.power(t), g.toughness(t)), (1, 1));
}

#[test]
fn brigids_command_pumps_and_fights_with_the_same_creature() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let cub = put(&mut g, 0, "Bear Cub");
    let angel = put(&mut g, 1, "Serra Angel");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let c = hand(&mut g, 0, "Brigid's Command");
    act(&mut g, Action::CastModal(c, 5));
    act(&mut g, Action::Target(obj(bears)));
    assert_eq!(object_targets(&g), [bears, cub], "one creature for both");
    act(&mut g, Action::Target(obj(bears)));
    assert_eq!(object_targets(&g), [angel, dragon]);
    run(&mut g, aim_at(vec![obj(angel)]));
    assert!(in_graveyard(&g, angel));
    assert_eq!((g.power(bears), g.obj(bears).damage), (5, 4));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

#[test]
fn syggs_command_reaches_seat_2_of_4() {
    let mut g = game_n(4);
    let guard = put(&mut g, 0, "Maritime Guard");
    let looter = put(&mut g, 0, "Merfolk Looter");
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Sygg's Command");
    act(&mut g, Action::CastModal(c, 0));
    assert_eq!(object_targets(&g), [guard, looter], "a Merfolk you control");
    run(&mut g, aim_at(vec![obj(guard), P2]));
    assert_eq!(tokens(&g, 0, "Maritime Guard").len(), 1);
    let linked: Vec<bool> = bears
        .iter()
        .map(|&x| g.keywords(x).has(Keywords::LIFELINK))
        .collect();
    assert_eq!(linked, [false, false, true, false]);
    let before = hands(&g);
    cast_mode(&mut g, "Sygg's Command", 5, vec![P2, obj(bears[3])]);
    assert_eq!(hands(&g), [before[0], before[1], before[2] + 1, before[3]]);
    assert!(g.obj(bears[3]).tapped && g.obj(bears[3]).stun == 1);
}

#[test]
fn pestered_wellguard_makes_a_faerie_when_tapped() {
    let mut g = game2();
    let w = put(&mut g, 0, "Pestered Wellguard");
    assert_eq!(tokens(&g, 0, "Faerie").len(), 0);
    attack(&mut g, &[w], first);
    let t = tokens(&g, 0, "Faerie");
    assert_eq!(t.len(), 1);
    assert_eq!((g.power(t[0]), g.toughness(t[0])), (1, 1));
    assert!(g.keywords(t[0]).has(Keywords::FLYING));
    assert_eq!(g.colors_of(t[0]), [false, true, true, false, false]);
}

#[test]
fn every_lane_w3_s2_card_is_supported() {
    // Parked, one line per card:
    // Excalbian Gamemaster: [needs:count] needs strange new worlds — counting differently named lands you control for an effect's X
    // Georgiou, Terran Emperor: [needs:other] needs can't-lose static — "You don't lose the game for having 0 or less life"
    // Dr. Joseph M'Benga: [needs:counters] needs counter doubling — doubling every kind of counter put on creatures you control
    // The Caretaker: [needs:keyword-trigger] needs dilemma — "if you faced a dilemma this turn" (choosing modes)
    // Overflow Submatrix: [needs:zone-cast] needs graveyard casting static — an artifact creature spell once each turn, entering with a finality counter
    // Lwaxana Troi, Charming Guest: [needs:copy] needs may-not-untap with trigger doubling — another creature's triggers doubled while this stays tapped
    // Captain Pike, Fullness of Time: [needs:count] needs strange new worlds — power and toughness equal to differently named lands
    // The City on the Edge of Forever: [needs:other] needs mass phasing — all artifacts and creatures, with a "Permanents can't phase in" token
    // Nog, Ambitious Cadet: [needs:other] needs level-up type changes — "If Nog is a Rogue, he becomes a Ferengi Scout ..." with gained abilities
    // Dr. McCoy, Surly Surgeon: [needs:other] needs destroy replacement — remove +1/+1 counters and heal damage instead of being destroyed
    // There's Coffee in that Nebula: [needs:zone-cast] needs beam me up — graveyard cast that also returns a creature you control
    // Ensign Pavel Chekov: [needs:count] needs strange new worlds — exiling X cards and playing a chosen land from each opponent's
    // V'Ger, the Intruder: [needs:other] needs look at target opponent's hand — and a mass -1/-0 until your next turn
    // Tell Me What You See: [needs:keyword-trigger] needs dilemma — "Whenever you face a dilemma"
    // Khaaaaaaaaaaaannn!: [needs:count] needs twice X damage — damage equal to twice the spell's X
    // Targ Wrangler: [needs:branch] needs source attacked this turn condition — and a sacrifice of a nonland permanent of your choice
    // U.S.S. Voyager, Lone Wanderer: [needs:other] needs reveal until N lands — two land cards onto the battlefield tapped, the rest on the bottom
    // Emergency Holographic Crew: [needs:choice] needs surveil order choice
    // Open Communications: [needs:zone-cast] needs beam me up — graveyard cast that also returns a creature you control
    // Astute Terraformer: [needs:count][needs:cost] needs strange new worlds — an ability costing {X} less for differently named lands
    // Overwrite the Multiverse: [needs:count] needs empower X — X the number of creatures exiled this way
    // Ingris Stingerquill: [needs:other] each attacking creature itself deals 1 damage to each opponent (the Cadet token now exists)
    // Garruk, Curse Breaker: [needs:other] needs delayed attack trigger until your next turn (the Beast token now exists)
    // Rise of the Deathbringer: [needs:count] needs lose life equal to cards drawn — after drawing the greatest power among your creatures
    // Pompous Battlemage // Improvised Act: [needs:keyword-trigger] needs prepare spell types fix — the copy of the spell half is cast as a creature spell, so prowess misses it
    // Entrust the Spark: [needs:branch] needs may sacrifice a planeswalker — and a planeswalker card search onto the battlefield
    // Vindictive Triumph: [needs:branch] needs exile then conditional return — by mana value, tapped under your control, exiled at the next end step
    // Lyra, Tolarian Archangel: [needs:branch][needs:other][needs:token=3/3 U Angel with flying] an end-step trigger only if you drew three or more cards this turn, and "until end of turn, whenever Lyra deals combat damage to a player, draw two cards"
    // Prophesied End: [needs:branch] needs if it wasn't attacking rider — its controller draws a card
    // Rewrite Regrets: [needs:other] needs planeswalker card graveyard filter — "creature or planeswalker card with mana value 6 or less"
    // Danitha, Sword of Hope: [needs:other] needs cast trigger on spells that target your creature — combined with Equipment spells, once each turn
    // Loot, the Anomaly: [needs:other] needs negative power combat damage — assigned as though it were positive
    // Winter, Tormented Loner: [needs:branch] needs may sacrifice a creature or planeswalker including itself — the core effect leaves the source out
    // Tetsuko Umezawa, Pursuer: [needs:other] needs opponent's small creature blocks trigger — power or toughness 1 or less, damage to its controller
    // Jiang Yanggu, Never Alone: [needs:other][needs:token=legendary 3/3 G Dog named Mowu] untap all tokens you control
    // Fateshaper Aspirant: [needs:other] needs legendary card graveyard filter — "target legendary card from your graveyard"
    // Surveillance Phantasm: [needs:branch] needs scried or surveilled this turn condition — attacking as though it didn't have defender
    // Wrath of the Bloodmane: [needs:cost] needs reduction if you control a legendary creature — {1} less
    // Thorin, Mountain-king: [needs:choice] needs attach any number of target Equipment — with a reflexive power-damage trigger
    // Most Decrepit Old Bird // Speak Secrets: [needs:choice] needs mill then take from among them — an instant or sorcery card into your hand
    // Supper for Spiders: [needs:other] needs mass reanimation as Food artifacts — creature cards put there from the battlefield this turn
    // Glamdring, Foe-hammer // Gleam of Death: [needs:cost] needs reduction by equipped creature's power — and mill then take all instants and sorceries
    // Bombur, Gentle Dreamer: [needs:keyword-trigger] needs storied — an enduring story designation
    // Fearsome Goblin Pair: [needs:choice] needs amass Army choice (engine picks first Army)
    // Vow to Erebor: [needs:branch] needs may attach an Equipment to the target if it's a Dwarf — a non-target Equipment you choose
    // Goblin-town Flunkies: [needs:choice] needs amass Army choice (engine picks first Army)
    // Tidings of War: [needs:choice] needs amass Army choice (engine picks first Army)
    // Bruce Banner // The Incredible Hulk: [needs:branch] needs enrage extra combat if attacking — untap and an additional combat phase after this phase
    // Mjölnir, Hammer of Thor: [needs:other] needs double damage by equipped creature — and equip worthy
    // Captain America, Wings of Freedom: [needs:count] needs pump other subtype by source's toughness — each other Hero +X/+X
    // Secret Invasion: [needs:copy] needs becomes a copy while an Aura remains — of the creature it exiled
    // Thunderbolts Conspiracy: [needs:other] needs return with a finality counter and an added type — a Villain that died comes back as a Hero too
    // Cloak and Dagger, Entwined: [needs:choice] needs exile from hand or the chosen creature — one choice across both, until it leaves
    // Storm, Windrider: [needs:other] needs fliers can't attack you or block static — and a trigger on the creatures a spell targets
    // Training Compound: [needs:branch] needs activate only if entered this turn or you control a basic land — on a colored mana ability
    // Super Intelligence: [needs:other] needs upkeep of enchanted creature's controller trigger — that player draws a card
    // Photon Blast Barrage: [needs:copy] needs copies may choose new targets
    // Bullseye, Death Dealer: [needs:cost] needs sacrifice an artifact or discard a nonland card — as a "you may" and as an activation cost
    // Panther Pounce: [needs:other] needs target player investigates — the core effect investigates for you only
    // HYDRA Infiltration: [needs:other] needs attacks alone trigger with a target — target opponent loses 1 life
    // Unliving Legionnaire: [needs:keyword-trigger] needs power-up — once only, reduced by its mana cost if it entered this turn
    // K'un-Lun Warrior: [needs:branch] needs may sacrifice an artifact or discard a card — "If you do, draw a card"
    // Exhibition Tidecaller: [needs:branch] needs opus — "that player mills ten cards instead" if five or more mana was spent
    // Pox Plague: [needs:count] needs each player loses, discards and sacrifices half — rounded down each time
    // Ambitious Augmenter: [needs:counters] needs moving its counters to a token as it dies — a Fractal with all of this creature's counters
    // Colorstorm Stallion: [needs:branch] needs opus — an extra effect in the same trigger if five or more mana was spent
    // Suspend Aggression: [needs:zone-cast] needs owner may play exiled cards — until the end of their next turn, for two different owners
    // Fractal Anomaly: [needs:count] needs token with counters per card drawn this turn
    // Arnyn, Deathbloom Botanist: [needs:other] needs your small creature dies trigger — power or toughness 1 or less
    // Rabid Attack: [needs:other] needs granting a dies trigger until end of turn — "When this creature dies, draw a card" to any number of targets
    // Impractical Joke: [needs:other] needs damage can't be prevented this turn
    // Emil, Vastlands Roamer: [needs:count] needs strange new worlds — a Fractal with X counters for differently named lands
    // Abigale, Poet Laureate // Heroic Stanza: [needs:keyword-trigger] needs prepare spell types fix — the copy of the spell half is cast as a creature spell, so she prepares herself again
    // Killian's Confidence: [needs:other] needs combat damage trigger from the graveyard — pay {W/B} to return this card to your hand
    // Spectacular Skywhale: [needs:branch] needs opus — three +1/+1 counters instead if five or more mana was spent
    // Skycoach Waypoint: [needs:other] needs target creature becomes prepared — the core effect prepares the source only
    // Deluge Virtuoso: [needs:branch] needs opus — +2/+2 instead if five or more mana was spent
    // Elemental Mascot: [needs:branch] needs opus — an extra effect in the same trigger if five or more mana was spent
    // Page, Loose Leaf: [needs:cost] needs grandeur — discard another card with this name as a cost
    // Broadcast Takeover: [needs:other] needs gain control of all opponents' artifacts until end of turn — with untap and haste
    // Donatello, Gadget Master: [needs:cost] needs sneak on a creature — enters tapped and attacking
    // Savanti Romero, Time's Exile: [needs:count] needs draw and lose X by counters — X the counters of every kind on this creature
    // Don & Leo, Problem Solvers: [needs:choice] needs two different up-to target words at the end step — skipping the artifact but not the creature
    // Leonardo, Leader in Blue: [needs:cost] needs sneak on a creature — enters tapped and attacking
    // Shredder's Armor: [needs:cost] needs equip by sacrificing another nonland permanent — of your choice, once each turn
    // Raphael, Most Attitude: [needs:zone-cast] needs play a card exiled with the source — one card, until end of turn
    // West Wind Avatar: [needs:branch] needs disappear — an end-step draw, and "sacrifice a token or a land"
    // Pizza Face, Gastromancer: [needs:branch] needs disappear — counters on a target that becomes a 0/0 Mutant creature
    // Foot Mystic: [needs:branch] needs disappear — "if a permanent left the battlefield under your control this turn" on an enters trigger
    // Rocksteady, Crash Courser: [needs:other] needs can't be blocked by more than one creature for a subtype — "Boars you control"
    // Curious Colossus: [needs:other] needs mass lose all abilities — each creature a player controls becomes a 1/1 Coward in addition
    // Celestial Reunion: [needs:cost] needs behold two creatures of a chosen type — an optional additional cost
    // Champion of the Path: [needs:other] needs entering creature deals damage equal to its power to each opponent
    // Kithkeeper: [needs:count] needs vivid tokens — X tokens for the colors among your permanents
    // The Ooze: [needs:counters] "a creature you control with a +1/+1 counter on it leaves" — the only such check (`leaves_if_had_counter`) accepts any kind of counter (the Mutagen token exists)
    // Ant-Man's Army: [needs:choice] Food-or-Treasure choice on resolution — the engine makes it when the trigger goes on the stack
    // Hunter's Axe: [needs:choice] keyword choice on resolution — the engine makes it when the trigger goes on the stack
    // Deanna Troi, Psychic Counsel: [needs:counters] other creatures you control enter with an additional +1/+1 counter — only the "non-[subtype]" form exists (other_non_subtype_enters_with_counter)
    for name in bolt_cards::scripts::W3_S2_SCRIPTED {
        supported(name);
    }
}

// ---- Token sweep Y3 ----

/// Plays on, with no attacks or blocks, to seat `q`'s turn `turn`, at its first main phase. Unlike
/// `turn_of` it plays the turns in between, so "until end of turn" really ends.
fn play_to(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// The only `name` token `p` controls.
fn token_of(g: &Game, p: usize, name: &str) -> ObjId {
    let t = tokens(g, p, name);
    assert_eq!(t.len(), 1, "one {name}");
    t[0]
}

/// Its power, toughness and colours.
fn looks(g: &Game, x: ObjId) -> (i32, i32, [bool; 5]) {
    (g.power(x), g.toughness(x), g.colors_of(x))
}

#[test]
fn way_of_the_healer_arms_jace_with_cadets() {
    let mut g = game2();
    cast(&mut g, "Way of the Healer", first);
    let j = token_of(&g, 0, "Jace");
    assert_eq!(g.obj(j).loyalty, 5);
    let mut surveilled = false;
    act(&mut g, Action::Loyalty(j, 2));
    run(&mut g, |g| {
        surveilled |= format!("{:?}", g.decision).contains("Surveil");
        first(g)
    });
    assert!(surveilled);
    assert_eq!(g.obj(j).loyalty, 3);
    let c = token_of(&g, 0, "Cadet");
    assert_eq!(looks(&g, c), (2, 2, [false; 5]));
    assert!(g.has_subtype(c, "Wizard") && g.has_subtype(c, "Soldier"));
}

#[test]
fn konstrari_improviser_casts_soul_tether_once() {
    let mut g = game2();
    let c = cast(&mut g, "Konstrari Improviser // Soul Tether", first);
    assert!(g.is_prepared(c));
    act(&mut g, Action::CastOmen(c));
    assert!(!g.is_prepared(c));
    settle(&mut g);
    let w = token_of(&g, 0, "Heartwood");
    assert!(g.types_of(w).artifact && !g.types_of(w).creature);
    assert_eq!(g.colors_of(w), [false, false, false, true, true]);
    assert!(!g.legal_actions().contains(&Action::CastOmen(c)));
}

#[test]
fn the_mountain_kings_return_recruits_returns_and_grows() {
    let mut g = game2();
    let land = hand(&mut g, 0, "Island");
    cast(&mut g, "The Mountain-king's Return", |g| {
        let l = g.legal_actions();
        *l.iter().find(|&&a| a == Action::Pick(land)).unwrap_or(&l[0])
    });
    assert!(in_graveyard(&g, land));
    assert!(tokens(&g, 0, "Human Soldier").is_empty(), "a land was discarded");

    let mut g = game2();
    let elf = hand(&mut g, 0, "Llanowar Elves");
    let saga = cast(&mut g, "The Mountain-king's Return", |g| {
        let l = g.legal_actions();
        *l.iter().find(|&&a| a == Action::Pick(elf)).unwrap_or(&l[0])
    });
    let soldier = token_of(&g, 0, "Human Soldier");
    assert_eq!(looks(&g, soldier), (1, 1, [true, false, false, false, false]));
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let theirs = graveyard(&mut g, 1, "Grizzly Bears");
    g.start_turn(5, 0);
    let o = offered(&mut g);
    assert!(o.contains(&bears) && o.contains(&elf));
    assert!(!o.contains(&angel) && !o.contains(&theirs));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!(in_graveyard(&g, elf));
    g.start_turn(7, 0);
    assert!(offered(&mut g).contains(&bears));
    assert!(
        g.legal_actions().iter().any(|a| !matches!(a, Action::Target(_))),
        "up to one"
    );
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
    assert!(in_graveyard(&g, saga));
}

#[test]
fn okoye_gives_attacking_tokens_first_strike() {
    let mut g = game2();
    cast(&mut g, "Okoye, Dora Milaje Leader", first);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 2);
    assert_eq!(looks(&g, s[0]), (1, 1, [true, false, false, false, false]));
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[s[0].0 as usize].since_turn = 0;
    let fs = |g: &Game, x: ObjId| g.keywords(x).has(Keywords::FIRST_STRIKE);
    assert!(!fs(&g, s[0]), "not attacking");
    attack(&mut g, &[s[0], bears], first);
    assert!(fs(&g, s[0]));
    assert!(!fs(&g, s[1]), "a token at home");
    assert!(!fs(&g, bears), "not a token");
}

#[test]
fn shield_deployment_drone_brings_a_white_soldier() {
    let mut g = game2();
    let c = cast(&mut g, "S.H.I.E.L.D. Deployment Drone", first);
    assert!(g.keywords(c).has(Keywords::FLYING));
    let s = token_of(&g, 0, "Soldier");
    assert_eq!(looks(&g, s), (1, 1, [true, false, false, false, false]));
}

#[test]
fn ravenous_robots_build_and_haste_tokens() {
    let mut g = game2();
    let r = put(&mut g, 0, "Ravenous Robots");
    let bears = cast(&mut g, "Grizzly Bears", first);
    assert!(tokens(&g, 0, "Robot").is_empty(), "not an artifact");
    cast(&mut g, "Sol Ring", first);
    let t = token_of(&g, 0, "Robot");
    assert_eq!(looks(&g, t), (1, 1, [false; 5]));
    assert!(g.types_of(t).artifact);
    let haste = |g: &Game, x: ObjId| g.keywords(x).has(Keywords::HASTE);
    assert!(!haste(&g, t));
    use_ability(&mut g, r, 0, first);
    assert!(g.obj(r).tapped);
    assert!(haste(&g, t) && !haste(&g, bears));
    play_to(&mut g, 4, 1);
    assert!(!haste(&g, t), "until end of turn");
}

// ---- Token lane T4 ----

#[test]
fn strife_scholar_awakens_two_spirits() {
    let mut g = game2();
    let c = cast(&mut g, "Strife Scholar // Awaken the Ages", first);
    assert!(g.is_prepared(c));
    act(&mut g, Action::CastOmen(c));
    run(&mut g, first);
    let s = tokens(&g, 0, "Spirit");
    assert_eq!(s.len(), 2);
    for x in s {
        assert_eq!(looks(&g, x), (2, 2, [true, false, false, true, false]));
    }
    assert!(!g.is_prepared(c));
    assert!(!g.legal_actions().contains(&Action::CastOmen(c)));
}

#[test]
fn strife_scholar_wards_for_two_life() {
    for pay in [true, false] {
        let mut g = game2();
        let c = put(&mut g, 0, "Strife Scholar // Awaken the Ages");
        turn_of(&mut g, 4, 1);
        let m = hand(&mut g, 1, "Murder");
        let mut asked = 0;
        cast_with(&mut g, m, |g| {
            if matches!(g.pending, Pending::ChooseTarget(_)) {
                return Action::Target(Target::Object(c));
            }
            assert_eq!(g.pending, Pending::Decide(1));
            asked += 1;
            if pay {
                Action::Yes
            } else {
                Action::No
            }
        });
        assert_eq!(asked, 1);
        assert_eq!(life(&g), vec![40, if pay { 38 } else { 40 }]);
        assert_eq!(in_graveyard(&g, c), pay);
    }
}

#[test]
fn mole_man_plays_graveyard_lands_and_makes_moloids() {
    let mut g = game2();
    put(&mut g, 0, "Mole Man, Moloid Master");
    let mine = graveyard(&mut g, 0, "Forest");
    let theirs = graveyard(&mut g, 1, "Forest");
    assert!(!g.legal_actions().contains(&Action::PlayLand(theirs)));
    act(&mut g, Action::PlayLand(mine));
    settle(&mut g);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
    let t = token_of(&g, 0, "Moloid");
    assert_eq!(looks(&g, t), (1, 1, [false, false, false, false, true]));
    assert!(g.has_subtype(t, "Minion"));
    let other = hand(&mut g, 0, "Forest");
    assert!(
        !g.legal_actions().contains(&Action::PlayLand(other)),
        "it was the land drop"
    );
    play_to(&mut g, 4, 1);
    let l = hand(&mut g, 1, "Forest");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Moloid").len(), 1);
    assert!(tokens(&g, 1, "Moloid").is_empty());
}

#[test]
fn falcon_brings_redwing() {
    let mut g = game2();
    let c = cast(&mut g, "Falcon, Winged Wonder", first);
    assert!(g.keywords(c).has(Keywords::FLYING));
    let t = token_of(&g, 0, "Redwing");
    assert_eq!(looks(&g, t), (1, 1, [false, true, false, false, false]));
    assert!(g.types_of(t).legendary && g.keywords(t).has(Keywords::FLYING));
    let top = top(&mut g, 0, "Grizzly Bears");
    play_to(&mut g, 4, 1);
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    assert_ne!(g.obj(top).zone, Zone::Library, "drawn");
    let next = *g.players[0].library.last().unwrap();
    attack(&mut g, &[t], first);
    assert_eq!(g.obj(next).zone, Zone::Graveyard, "surveilled");
}
