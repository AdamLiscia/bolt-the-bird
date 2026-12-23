//! Push 4 core piece prevent2. Scripts in src/scripts/w4_c_prevent2.rs. Helpers copied from tests/w4_c_prevent.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::rng::Rng;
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

/// Seat 0's next attack: `attackers` at seat `q`, each blocked as in `blocks` (blocker, attacker), then
/// on to the second main phase. Triggers and decisions are answered with `f`.
fn fight(
    g: &mut Game,
    q: usize,
    attackers: &[ObjId],
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    declare(g, q, attackers);
    let mut left = blocks.to_vec();
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => match left.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            _ => f(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "every block was made");
}

fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// `p` casts Lightning Bolt at `t`: the active player, with an empty stack.
fn bolt(g: &mut Game, p: usize, t: Target) {
    put(g, p, "Mountain"); // other spells may have used the Mountains there are
    let card = hand(g, p, "Lightning Bolt");
    cast_with(g, card, pick(vec![t]));
}

/// The life seat `p` loses to `f`.
fn lost(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> i32 {
    let before = g.players[p].life;
    f(g);
    before - g.players[p].life
}

fn equip_to(g: &mut Game, gear: ObjId, on: ObjId) {
    act(g, Action::Activate(gear, 0));
    run(g, pick(vec![obj(on)]));
    let zcc = g.obj(on).zcc;
    assert_eq!(g.obj(gear).attached_to, Some((on, zcc)));
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// Passes until `p` has priority.
fn priority_to(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::Priority(p));
}

/// Casts `card` with `target`, and leaves it on the stack.
fn cast_only(g: &mut Game, cast: Action, target: Option<Target>) {
    act(g, cast);
    if let Some(t) = target {
        act(g, Action::Target(t));
    }
    assert!(!g.items.is_empty());
}

/// Chooses these targets in this order and then no more; the first legal answer to anything else.
fn only(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut left = want.into_iter();
    move |g: &Game| {
        let l = g.legal_actions();
        if !matches!(g.pending, Pending::ChooseTarget(_)) {
            return l[0];
        }
        match left.next() {
            Some(t) => {
                assert!(l.contains(&Action::Target(t)), "{t:?} isn't offered");
                Action::Target(t)
            }
            None => Action::No,
        }
    }
}

/// Activates the first ability of `id`, whatever is offered for its cost first.
fn activate(g: &mut Game, id: ObjId, f: impl FnMut(&Game) -> Action) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| match *a {
            Action::Activate(x, 0) | Action::ActivateWith(x, 0, _) => x == id,
            _ => false,
        })
        .expect("the ability can be activated");
    act(g, a);
    run(g, f);
}

/// Casts `card` with these mode pairs' number `mode`.
fn cast_mode(g: &mut Game, card: ObjId, mode: u8, want: Vec<Target>) {
    act(g, Action::CastModal(card, mode));
    run(g, only(want));
}

/// Deals 3 to `t` with seat `p`'s Lightning Bolt from an empty stack, whoever's turn it is.
fn bolt_from(g: &mut Game, p: usize, t: Target) {
    priority_to(g, p);
    bolt(g, p, t);
}

fn force(g: &mut Game, win: bool) {
    let want = usize::from(!win);
    let seed = (0..1000u64)
        .find(|&s| Rng::new(s).below(2) == want)
        .expect("a seed for this flip");
    g.w3cg_seed(seed);
}

#[test]
fn every_lane_w4_c_prevent2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_PREVENT2_SCRIPTED {
        supported(name);
    }
}

#[test]
fn unbreathing_horde_counts_zombies_and_loses_a_counter_for_damage() {
    let mut g = game2();
    put(&mut g, 0, "Diregraf Ghoul");
    put(&mut g, 1, "Diregraf Ghoul");
    graveyard(&mut g, 0, "Diregraf Ghoul");
    graveyard(&mut g, 0, "Grizzly Bears");
    let horde = hand(&mut g, 0, "Unbreathing Horde");
    cast_with(&mut g, horde, first);
    assert_eq!(g.obj(horde).counters, 2, "one on the battlefield, one card");
    bolt(&mut g, 0, obj(horde));
    assert_eq!((g.obj(horde).counters, g.obj(horde).damage), (1, 0));
    bolt(&mut g, 0, obj(horde));
    assert!(!alive(&g, horde), "a 0/0");
    // It's still in the graveyard as the cards there are counted.
    let again = g.add_card(0, cid("Reanimate"), Zone::Hand);
    cast_with(&mut g, again, only(vec![obj(horde)]));
    assert!(alive(&g, horde));
    assert_eq!(g.obj(horde).counters, 3, "itself too");
}

#[test]
fn unbreathing_horde_loses_a_counter_to_damage_that_cant_be_prevented() {
    let mut g = game2();
    let horde = put(&mut g, 0, "Unbreathing Horde");
    g.objects[horde.0 as usize].counters = 5;
    let joke = hand(&mut g, 0, "Impractical Joke");
    cast_with(&mut g, joke, only(vec![obj(horde)]));
    assert_eq!(
        (g.obj(horde).counters, g.obj(horde).damage),
        (4, 3),
        "dealt, and a counter gone"
    );
    bolt(&mut g, 0, obj(horde)); // still this turn
    assert!(!alive(&g, horde), "6 damage on a 3/3");
}

#[test]
fn phantom_nishoba_loses_a_counter_to_damage_that_cant_be_prevented() {
    let mut g = game2();
    let nishoba = put(&mut g, 0, "Phantom Nishoba");
    g.objects[nishoba.0 as usize].counters = 7;
    bolt(&mut g, 0, obj(nishoba));
    assert_eq!(
        (g.obj(nishoba).counters, g.obj(nishoba).damage),
        (6, 0),
        "prevented"
    );
    let joke = hand(&mut g, 0, "Impractical Joke");
    cast_with(&mut g, joke, only(vec![obj(nishoba)]));
    assert_eq!(
        (g.obj(nishoba).counters, g.obj(nishoba).damage),
        (5, 3),
        "dealt, and a counter gone"
    );
    bolt(&mut g, 0, obj(nishoba)); // still this turn
    assert!(!alive(&g, nishoba), "6 damage on a 4/4");
}

#[test]
fn sanwell_takes_no_damage_while_an_artifact_creature_attacks() {
    let mut g = multi(4);
    let sanwell = put(&mut g, 0, "Sanwell, Avenger Ace");
    let (memnite, bears) = (put(&mut g, 0, "Memnite"), put(&mut g, 0, "Grizzly Bears"));
    declare(&mut g, 2, &[bears]);
    bolt_from(&mut g, 0, Target::Player(1));
    assert!(alive(&g, sanwell));
    let mut h = g.clone();
    bolt(&mut h, 0, obj(sanwell));
    assert!(!alive(&h, sanwell), "Grizzly Bears isn't an artifact");
    turn_of(&mut g, 7, 0);
    declare(&mut g, 2, &[memnite]);
    priority_to(&mut g, 0);
    bolt(&mut g, 0, obj(sanwell));
    assert!(alive(&g, sanwell));
    advance(&mut g, |g| g.step == Step::Main2);
    bolt(&mut g, 0, obj(sanwell));
    assert!(!alive(&g, sanwell), "combat is over");
}

#[test]
fn sanwell_casts_an_artifact_creature_from_the_six() {
    let mut g = game2();
    let sanwell = put(&mut g, 0, "Sanwell, Avenger Ace");
    let copter = g.add_card(0, cid("Smuggler's Copter"), Zone::Library);
    let rock = g.add_card(0, cid("Sol Ring"), Zone::Library);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    declare(&mut g, 1, &[sanwell]);
    let mut offered = Vec::new();
    let mut guard = 0;
    while !g.items.is_empty() || !g.triggered.is_empty() || matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        let a = if matches!(g.pending, Pending::FreeCast(0)) {
            let l = g.legal_actions();
            if offered.is_empty() {
                offered.clone_from(&l);
            }
            *l.last().expect("an answer")
        } else {
            Action::PassPriority
        };
        act(&mut g, a);
    }
    assert!(offered.contains(&Action::PassPriority), "\"you may\"");
    assert!(offered.contains(&Action::Cast(copter)), "{offered:?}");
    assert_eq!(offered.len(), 2, "only the Vehicle");
    assert!(alive(&g, copter));
    for c in [rock, bears] {
        assert_eq!(g.obj(c).zone, Zone::Library, "back on the bottom");
    }
}

#[test]
fn angel_of_salvation_divides_five_among_any_targets() {
    let mut g = game_with(4, 6);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = hand(&mut g, 0, "Angel of Salvation");
    act(&mut g, Action::Cast(angel));
    let mut left = vec![obj(bears), Target::Player(0)].into_iter();
    run(&mut g, |g| match g.pending {
        Pending::Divide(_) => {
            assert_eq!(g.legal_actions(), [1, 2, 3, 4].map(Action::Amount));
            Action::Amount(4)
        }
        Pending::ChooseTarget(_) => left.next().map_or(Action::No, Action::Target),
        _ => first(g),
    });
    assert!(alive(&g, angel));
    bolt(&mut g, 0, obj(bears));
    assert_eq!(g.obj(bears).damage, 0);
    bolt(&mut g, 0, obj(bears));
    assert!(!alive(&g, bears), "1 of the 4 was left: 2 of the 3 are dealt");
    let you = |g: &mut Game| lost(g, 0, |g| bolt(g, 0, Target::Player(0)));
    assert_eq!(you(&mut g), 2, "the other 1 of the 5");
    assert_eq!(you(&mut g), 3, "used up");
}

#[test]
fn dromokas_command_silences_a_spell_and_makes_a_player_sacrifice() {
    let mut g = multi(4);
    let theirs = put(&mut g, 2, "Glorious Anthem");
    let other = put(&mut g, 2, "Intangible Virtue");
    let command = hand(&mut g, 0, "Dromoka's Command");
    let card = hand(&mut g, 0, "Lightning Bolt");
    cast_only(&mut g, Action::Cast(card), Some(Target::Player(1)));
    // Pair 0: the first two modes.
    act(&mut g, Action::CastModal(command, 0));
    let mut asked = 0;
    let mut targets = vec![obj(card), Target::Player(2)].into_iter();
    run(&mut g, |g| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(targets.next().expect("two targets")),
        Pending::Decide(p) => {
            assert_eq!(p, 2, "that player chooses");
            let l = g.legal_actions();
            assert_eq!(l.len(), 2, "{l:?}");
            asked += 1;
            Action::Pick(other)
        }
        _ => first(g),
    });
    assert_eq!(asked, 1);
    assert!(alive(&g, theirs) && !alive(&g, other));
    assert_eq!(life(&g), [40; 4], "the Bolt dealt no damage");
    let after = lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1)));
    assert_eq!(after, 3, "another spell");
}

#[test]
fn dromokas_command_puts_a_counter_then_fights() {
    let mut g = game2();
    let (mine, theirs) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    let command = hand(&mut g, 0, "Dromoka's Command");
    let modes = g.legal_actions();
    let pairs = modes
        .iter()
        .filter(|a| matches!(a, Action::CastModal(c, _) if *c == command));
    // No spell is on the stack: the three pairs without the first mode.
    assert_eq!(pairs.count(), 3);
    cast_mode(&mut g, command, 5, vec![obj(mine), obj(mine), obj(theirs)]);
    assert!(alive(&g, mine) && !alive(&g, theirs));
    assert_eq!((g.obj(mine).counters, g.obj(mine).damage), (1, 2));
}

#[test]
fn heart_shaped_herb_prevents_one_from_each_opponents_source() {
    let mut g = multi(4);
    put(&mut g, 0, "Heart-Shaped Herb");
    let two = [0, 1].map(|_| put(&mut g, 2, "Grizzly Bears"));
    let mine = lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0)));
    assert_eq!(mine, 3, "your own source");
    turn_of(&mut g, 5, 2);
    assert_eq!(lost(&mut g, 0, |g| bolt(g, 2, Target::Player(0))), 2);
    assert_eq!(lost(&mut g, 1, |g| bolt(g, 2, Target::Player(1))), 3, "not you");
    let combat = lost(&mut g, 0, |g| fight(g, 0, &two, &[], first));
    assert_eq!(combat, 2, "1 from each of the two");
}

#[test]
fn heart_shaped_herb_returns_the_sacrificed_card_to_its_owner() {
    let mut g = multi(4);
    let herb = put(&mut g, 0, "Heart-Shaped Herb");
    let bears = put(&mut g, 0, "Grizzly Bears");
    // Seat 0 controls it, seat 2 owns it.
    g.objects[bears.0 as usize].owner = 2;
    let mut no = g.clone();
    activate(&mut no, herb, no_or_first);
    assert!(alive(&no, bears) && no.monarch.map(|m| m.0) != Some(0), "you may");
    activate(&mut g, herb, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bears)) {
            Action::Pick(bears)
        } else {
            l[0]
        }
    });
    assert!(alive(&g, bears) && !alive(&g, herb));
    assert_eq!((g.obj(bears).controller, g.obj(bears).counters), (2, 3));
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
}

#[test]
fn heroic_sacrifice_moves_the_damage_and_hands_on_the_counters() {
    let mut g = multi(4);
    let (wall, bears) = (put(&mut g, 0, "Serra Angel"), put(&mut g, 0, "Grizzly Bears"));
    g.objects[wall.0 as usize].counters = 2; // 6/6
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let card = hand(&mut g, 0, "Heroic Sacrifice");
    cast_with(&mut g, card, only(vec![obj(wall)]));
    assert_eq!(lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))), 0);
    assert_eq!(g.obj(wall).damage, 3);
    bolt(&mut g, 0, obj(theirs));
    assert!(!alive(&g, theirs), "not yours");
    assert_eq!(lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1))), 3);
    let cards = g.players[0].hand.len();
    put(&mut g, 0, "Mountain");
    let last = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(last));
    let mut targets = vec![obj(bears), obj(bears)].into_iter();
    run(&mut g, |g| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(targets.next().expect("two")),
        _ => first(g),
    });
    assert!(!alive(&g, wall), "3 more to a 6/6");
    assert_eq!((g.obj(bears).damage, g.obj(bears).counters), (0, 2));
    assert_eq!(g.players[0].hand.len(), cards + 1, "drew a card");
    assert_eq!(lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))), 3, "it's gone");
}

#[test]
fn heroic_sacrifice_takes_combat_damage_meant_for_you() {
    let mut g = multi(4);
    let dino = put(&mut g, 0, "Colossal Dreadmaw");
    let attackers = [0, 1].map(|_| put(&mut g, 2, "Grizzly Bears"));
    turn_of(&mut g, 5, 2);
    declare(&mut g, 0, &attackers);
    priority_to(&mut g, 0);
    let card = hand(&mut g, 0, "Heroic Sacrifice");
    cast_with(&mut g, card, only(vec![obj(dino)]));
    let before = life(&g);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), before);
    assert_eq!(g.obj(dino).damage, 4);
}

#[test]
fn cliffside_rescuer_protects_from_every_opponent_at_four_seats() {
    let mut g = multi(4);
    let rescuer = put(&mut g, 0, "Cliffside Rescuer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let blockers = [1, 2, 3].map(|q| put(&mut g, q, "Grizzly Bears"));
    let theirs = put(&mut g, 1, "Grizzly Bears");
    activate(&mut g, rescuer, only(vec![obj(bears)]));
    assert!(!alive(&g, rescuer));
    for q in 1..4 {
        priority_to(&mut g, q);
        let card = hand(&mut g, q, "Lightning Bolt");
        act(&mut g, Action::Cast(card));
        let offered = object_targets(&g);
        assert!(!offered.contains(&bears) && offered.contains(&theirs), "seat {q}");
        run(&mut g, pick(vec![Target::Player(0)]));
    }
    declare(&mut g, 2, &[bears]);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::DeclareBlockers(2)) || g.step == Step::Main2
    });
    let block = Action::Block {
        blocker: blockers[1],
        attacker: bears,
    };
    assert!(!g.legal_actions().contains(&block), "can't be blocked by them");
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[2].life, 38);
    // Your own spells can still target it.
    let card = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(card));
    assert!(object_targets(&g).contains(&bears));
    run(&mut g, pick(vec![Target::Player(3)]));
    // Until end of turn.
    turn_of(&mut g, 4, 1);
    bolt(&mut g, 1, obj(bears));
    assert!(!alive(&g, bears));
}

#[test]
fn druids_deliverance_prevents_combat_damage_to_you_only() {
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let attackers = [0, 1].map(|_| put(&mut g, 2, "Grizzly Bears"));
    turn_of(&mut g, 5, 2);
    let card = hand(&mut g, 0, "Druid's Deliverance");
    declare(&mut g, 0, &attackers);
    priority_to(&mut g, 0);
    cast_with(&mut g, card, first);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(0)));
    act(
        &mut g,
        Action::Block {
            blocker: bears,
            attacker: attackers[0],
        },
    );
    let before = life(&g);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), before, "the unblocked one's damage");
    assert!(!alive(&g, bears), "your creatures aren't protected");
    assert_eq!(
        lost(&mut g, 0, |g| bolt(g, 2, Target::Player(0))),
        3,
        "not combat damage"
    );
}

#[test]
fn impulsive_maneuvers_doubles_or_prevents_the_next_combat_damage() {
    for (win, dealt) in [(true, 4), (false, 0)] {
        let mut g = multi(4);
        put(&mut g, 1, "Impulsive Maneuvers");
        let bears = put(&mut g, 0, "Grizzly Bears");
        force(&mut g, win);
        let lost_now = lost(&mut g, 2, |g| fight(g, 2, &[bears], &[], first));
        assert_eq!(lost_now, dealt, "anyone's creature, won: {win}");
        // Its other damage this turn is as usual.
        let other = lost(&mut g, 3, |g| bolt(g, 0, Target::Player(3)));
        assert_eq!(other, 3);
    }
}

#[test]
fn impulsive_maneuvers_covers_one_damage_step() {
    for (win, dealt) in [(true, 6), (false, 2)] {
        let mut g = game2();
        put(&mut g, 0, "Impulsive Maneuvers");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let zcc = g.obj(bears).zcc;
        g.until_eot.push(bolt_core::Modifier {
            obj: bears,
            zcc,
            power: 0,
            toughness: 0,
            keywords: Keywords::DOUBLE_STRIKE,
            dies: None,
        });
        force(&mut g, win);
        let n = lost(&mut g, 1, |g| fight(g, 1, &[bears], &[], first));
        assert_eq!(n, dealt, "the first strike damage only, won: {win}");
    }
}

#[test]
fn trained_pronghorn_takes_no_damage_after_a_discard() {
    let mut g = game2();
    let pronghorn = put(&mut g, 0, "Trained Pronghorn");
    let other = put(&mut g, 0, "Trained Pronghorn");
    hand(&mut g, 0, "Plains");
    let cards = g.players[0].hand.len();
    activate(&mut g, pronghorn, first);
    assert_eq!(g.players[0].hand.len(), cards - 1);
    bolt(&mut g, 0, obj(pronghorn));
    assert!(alive(&g, pronghorn));
    bolt(&mut g, 0, obj(other));
    assert!(!alive(&g, other));
    turn_of(&mut g, 4, 1);
    bolt(&mut g, 1, obj(pronghorn));
    assert!(!alive(&g, pronghorn), "that turn only");
}

#[test]
fn gatta_and_luzzu_turn_damage_into_counters() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let gatta = hand(&mut g, 0, "Gatta and Luzzu");
    cast_with(&mut g, gatta, only(vec![obj(bears)]));
    bolt(&mut g, 0, obj(bears));
    assert_eq!((g.obj(bears).damage, g.obj(bears).counters), (0, 3));
}

#[test]
fn mutational_advantage_guards_permanents_with_counters() {
    let mut g = game2();
    let (with, without) = (put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears"));
    g.objects[with.0 as usize].counters = 1;
    let card = hand(&mut g, 0, "Mutational Advantage");
    cast_with(&mut g, card, |g| {
        let l = g.legal_actions();
        l.iter()
            .copied()
            .find(|&a| a == Action::Pick(with))
            .unwrap_or(l[l.len() - 1])
    });
    let k = g.keywords(with);
    assert!(k.has(Keywords::HEXPROOF) && k.has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(without).has(Keywords::HEXPROOF));
    bolt(&mut g, 0, obj(with));
    assert_eq!(g.obj(with).damage, 0);
    bolt(&mut g, 0, obj(without));
    assert!(!alive(&g, without));
}

#[test]
fn thunderstaff_works_while_untapped() {
    for tapped in [false, true] {
        let mut g = multi(4);
        let staff = put(&mut g, 0, "Thunderstaff");
        let attackers = [0, 1].map(|_| put(&mut g, 2, "Grizzly Bears"));
        turn_of(&mut g, 5, 2);
        g.objects[staff.0 as usize].tapped = tapped;
        assert_eq!(lost(&mut g, 0, |g| bolt(g, 2, Target::Player(0))), 3, "a spell");
        let n = lost(&mut g, 0, |g| fight(g, 0, &attackers, &[], first));
        assert_eq!(n, if tapped { 4 } else { 2 });
    }
}

#[test]
fn valley_flamecaller_adds_one_for_its_four_types() {
    let mut g = game2();
    put(&mut g, 0, "Valley Flamecaller");
    let (mouse, bears) = (
        put(&mut g, 0, "Emberheart Challenger"),
        put(&mut g, 0, "Grizzly Bears"),
    );
    assert_eq!(lost(&mut g, 1, |g| bolt(g, 0, Target::Player(1))), 3);
    // The Mouse has prowess from the Bolt: 3 and 1 more.
    let n = lost(&mut g, 1, |g| fight(g, 1, &[mouse, bears], &[], first));
    assert_eq!(n, 4 + 2);
}

#[test]
fn anti_venom_returns_a_creature_only_if_cast_and_grows_from_damage() {
    let mut g = game_with(2, 6);
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let venom = hand(&mut g, 0, "Anti-Venom, Horrifying Healer");
    cast_with(&mut g, venom, pick(vec![obj(bears)]));
    assert!(alive(&g, bears));
    bolt(&mut g, 0, obj(venom));
    assert_eq!((g.obj(venom).damage, g.obj(venom).counters), (0, 3));
}

#[test]
fn with_great_power_takes_your_damage() {
    let mut g = game2();
    let angel = put(&mut g, 0, "Serra Angel");
    let aura = hand(&mut g, 0, "With Great Power . . .");
    cast_with(&mut g, aura, only(vec![obj(angel)]));
    assert_eq!((g.power(angel), g.toughness(angel)), (6, 6));
    assert_eq!(lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))), 0);
    assert_eq!(g.obj(angel).damage, 3);
}

// ---- The order of prevention and the rest (CR 616.1), at 2 and 4 seats ----

#[test]
fn preventing_one_comes_before_tripling() {
    for n in [2, 4] {
        for name in ["Heart-Shaped Herb", "Thunderstaff"] {
            let mut g = multi(n);
            put(&mut g, 0, name);
            put(&mut g, 1, "Fiery Emancipation"); // seat 1's damage is tripled
            let two = [0, 1].map(|_| put(&mut g, 1, "Grizzly Bears"));
            turn_of(&mut g, 4, 1);
            let spell = lost(&mut g, 0, |g| bolt(g, 1, Target::Player(0)));
            let want = if name == "Thunderstaff" { 9 } else { 6 };
            assert_eq!(spell, want, "{name}, {n} seats");
            let combat = lost(&mut g, 0, |g| fight(g, 0, &two, &[], first));
            assert_eq!(combat, 6, "{name}, {n} seats: (2 - 1) * 3 from each");
        }
    }
}

#[test]
fn angel_of_salvations_shields_come_before_tripling() {
    for n in [2, 4] {
        let mut g = game_with(n, 6);
        put(&mut g, 0, "Fiery Emancipation");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = hand(&mut g, 0, "Angel of Salvation");
        act(&mut g, Action::Cast(angel));
        let mut left = vec![obj(bears), Target::Player(0)].into_iter();
        run(&mut g, |g| match g.pending {
            Pending::Divide(_) => Action::Amount(4),
            Pending::ChooseTarget(_) => left.next().map_or(Action::No, Action::Target),
            _ => first(g),
        });
        bolt(&mut g, 0, obj(bears));
        assert_eq!(g.obj(bears).damage, 0, "{n} seats: 3 of the 4 used");
        let you = |g: &mut Game| lost(g, 0, |g| bolt(g, 0, Target::Player(0)));
        assert_eq!(you(&mut g), 6, "(3 - 1) * 3");
        assert_eq!(you(&mut g), 9, "used up");
    }
}

#[test]
fn heroic_sacrifice_ends_when_the_creature_is_a_land() {
    for n in [2, 4] {
        let mut g = multi(n);
        let angel = put(&mut g, 0, "Serra Angel");
        let card = hand(&mut g, 0, "Heroic Sacrifice");
        cast_with(&mut g, card, only(vec![obj(angel)]));
        assert_eq!(lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0))), 0);
        assert_eq!(g.obj(angel).damage, 3);
        // "Enchanted permanent is a colorless Forest land" (CR 614.9).
        let song = put(&mut g, 1, "Song of the Dryads");
        let zcc = g.obj(angel).zcc;
        g.objects[song.0 as usize].attached_to = Some((angel, zcc));
        let n_lost = lost(&mut g, 0, |g| bolt(g, 0, Target::Player(0)));
        assert_eq!(n_lost, 3, "{n} seats");
        assert_eq!(g.obj(angel).damage, 3);
    }
}

#[test]
fn gatta_and_luzzus_counters_come_before_other_prevention() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let blocker = put(&mut g, 1, "Grizzly Bears");
        let vines = hand(&mut g, 0, "Hindervines"); // prevents all this combat damage
        cast_with(&mut g, vines, first);
        let gatta = hand(&mut g, 0, "Gatta and Luzzu");
        cast_with(&mut g, gatta, only(vec![obj(bears)]));
        // As Spore Frog, which is looked at before everything else.
        g.combat_damage_prevented_turn = Some(g.turn);
        fight(&mut g, 1, &[bears], &[(blocker, bears)], first);
        assert_eq!((g.obj(bears).damage, g.obj(bears).counters), (0, 2), "{n} seats");
        assert_eq!((g.obj(blocker).damage, g.obj(blocker).counters), (0, 0));
    }
}
