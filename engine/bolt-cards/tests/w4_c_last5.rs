//! Cards push 4, lane last5. Scripts in src/scripts/w4_c_last5.rs. Helpers copied from
//! tests/w4_c_phases.rs.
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
use common::act;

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

fn tgt(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

/// Attacks player `q` with `who` in the next combat of this turn; stops after the declaration.
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat && g.n_players() > 2 {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

/// The phases from here to the end of this turn, shown by their steps with a stop; nobody attacks.
fn phases(g: &mut Game) -> Vec<Step> {
    let turn = g.turn;
    let mut v = vec![g.step];
    let mut guard = 0;
    while g.turn == turn {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        let before = g.step;
        act(g, a);
        if g.turn == turn && g.step != before {
            v.push(g.step);
        }
    }
    v.retain(|s| {
        matches!(
            s,
            Step::Upkeep | Step::Draw | Step::Main1 | Step::BeginCombat | Step::Main2 | Step::End
        )
    });
    v
}

fn on_field(g: &Game, x: ObjId) -> bool {
    g.battlefield.contains(&x)
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.obj(x).tapped
}

fn tap(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].tapped = true;
}

fn equip(g: &mut Game, gear: ObjId, to: ObjId) {
    let zcc = g.obj(to).zcc;
    g.objects[gear.0 as usize].attached_to = Some((to, zcc));
}

/// Passes until a target is asked for.
fn to_target(g: &mut Game) {
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::PassPriority);
    }
}

/// Answers `Yes`, else picks `x`, else the first legal action.
fn yes_and_pick(x: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let want = [Action::Yes, Action::Pick(x)];
        want.into_iter().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

/// Seat 0 destroys `x`, an artifact or enchantment.
fn disenchant(g: &mut Game, x: ObjId) {
    let answer = hand(g, 0, "Disenchant");
    cast_with(g, answer, pick(vec![Target::Object(x)]));
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
}

#[test]
fn every_lane_w4_c_last5_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_LAST5_SCRIPTED {
        supported(name);
    }
}

fn double_strikers(g: &Game, who: &[ObjId]) -> Vec<bool> {
    let has = |&x: &ObjId| g.keywords(x).has(Keywords::DOUBLE_STRIKE);
    who.iter().map(has).collect()
}

/// Seat 0's planeswalker, with this loyalty.
fn walker(g: &mut Game, name: &str, loyalty: i32) -> ObjId {
    let w = put(g, 0, name);
    g.objects[w.0 as usize].loyalty = loyalty;
    w
}

#[test]
fn silverblade_paladin_gives_its_pair_double_strike() {
    for n in [2, 4] {
        let far = n / 2;
        let mut g = multi(n);
        let bear = put(&mut g, 0, "Grizzly Bears");
        let other = put(&mut g, 0, "Savannah Lions");
        let theirs = put(&mut g, far, "Grizzly Bears");
        let paladin = hand(&mut g, 0, "Silverblade Paladin");
        cast_with(&mut g, paladin, yes_and_pick(bear));
        assert_eq!(g.paired_partner(paladin), Some(bear));
        let all = [paladin, bear, other, theirs];
        assert_eq!(double_strikers(&g, &all), [true, true, false, false]);
        let before = life(&g);
        attack(&mut g, &[bear, other], far);
        advance(&mut g, |g| g.step == Step::Main2);
        let mut want = before;
        want[far] -= 2 * 2 + 2;
        assert_eq!(life(&g), want, "{n} seats");
        // The pair ends with the Paladin.
        let kill = hand(&mut g, 0, "Hero's Downfall");
        cast_with(&mut g, kill, pick(vec![Target::Object(paladin)]));
        assert_eq!(double_strikers(&g, &[bear]), [false]);
    }
}

#[test]
fn silverblade_paladin_pairs_with_a_later_creature_or_not_at_all() {
    let mut g = multi(4);
    let paladin = put(&mut g, 0, "Silverblade Paladin");
    let no = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, no, no_or_first);
    assert_eq!(double_strikers(&g, &[paladin, no]), [false, false]);
    let yes = hand(&mut g, 0, "Savannah Lions");
    cast_with(&mut g, yes, yes_or_first);
    assert_eq!(double_strikers(&g, &[paladin, yes, no]), [true, true, false]);
}

#[test]
fn chandras_elementals_attack_and_are_exiled() {
    for n in [2, 4] {
        let far = n / 2;
        let mut g = multi(n);
        let chandra = walker(&mut g, "Chandra, Flamecaller", 4);
        act(&mut g, Action::Loyalty(chandra, 0));
        settle(&mut g);
        assert_eq!(g.obj(chandra).loyalty, 5);
        let two = tokens(&g, 0, "Elemental");
        assert_eq!(two.len(), 2);
        assert!(two.iter().all(|&x| (g.power(x), g.toughness(x)) == (3, 1)));
        let before = life(&g);
        attack(&mut g, &two, far); // haste
        advance(&mut g, |g| g.step == Step::Main2);
        let mut want = before;
        want[far] -= 6;
        assert_eq!(life(&g), want, "{n} seats");
        assert_eq!(tokens(&g, 0, "Elemental").len(), 2);
        advance(&mut g, |g| g.step == Step::End);
        assert_eq!(g.active, 0);
        settle(&mut g);
        assert!(tokens(&g, 0, "Elemental").is_empty(), "{n} seats");
    }
}

#[test]
fn chandra_replaces_your_hand_with_one_card_more() {
    for held in [0, 3] {
        let mut g = multi(4);
        let chandra = walker(&mut g, "Chandra, Flamecaller", 4);
        g.players[0].hand.clear();
        let old: Vec<ObjId> = (0..held).map(|_| hand(&mut g, 0, "Grizzly Bears")).collect();
        let others: Vec<usize> = (1..4).map(|p| g.players[p].hand.len()).collect();
        act(&mut g, Action::Loyalty(chandra, 1));
        settle(&mut g);
        assert_eq!(g.obj(chandra).loyalty, 4);
        assert!(old.iter().all(|&c| g.obj(c).zone == Zone::Graveyard));
        assert_eq!(g.players[0].hand.len(), held + 1);
        let after: Vec<usize> = (1..4).map(|p| g.players[p].hand.len()).collect();
        assert_eq!(after, others);
    }
}

#[test]
fn chandra_burns_every_players_creatures_for_x() {
    for n in [2, 4] {
        let mut g = multi(n);
        let chandra = walker(&mut g, "Chandra, Flamecaller", 4);
        let bears: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let angel = put(&mut g, n - 1, "Serra Angel");
        let before = life(&g);
        act(&mut g, Action::Loyalty(chandra, 2));
        run(&mut g, |_| Action::Amount(2));
        assert_eq!(g.obj(chandra).loyalty, 2);
        assert!(bears.iter().all(|&b| !on_field(&g, b)), "{n} seats");
        assert_eq!((on_field(&g, angel), g.obj(angel).damage), (true, 2));
        assert_eq!(life(&g), before, "only creatures");
    }
}

#[test]
fn promise_of_power_draws_or_makes_a_demon_or_both() {
    for mode in 0..3 {
        let mut g = multi(4);
        g.players[0].hand.clear();
        for _ in 0..2 {
            hand(&mut g, 0, "Plains");
        }
        let before = life(&g);
        let promise = hand(&mut g, 0, "Promise of Power");
        act(&mut g, Action::CastModal(promise, mode)); // 2: entwined
        settle(&mut g);
        let draws = mode != 1;
        let cards = if draws { 7 } else { 2 };
        assert_eq!(g.players[0].hand.len(), cards, "mode {mode}");
        assert_eq!(g.players[0].life, before[0] - if draws { 5 } else { 0 });
        assert_eq!(life(&g)[1..], before[1..]);
        let demons = tokens(&g, 0, "Demon");
        assert_eq!(demons.len(), usize::from(mode != 0), "mode {mode}");
        for d in demons {
            let x = cards as i32;
            assert_eq!(
                (g.power(d), g.toughness(d)),
                (x, x),
                "mode {mode}: counted after the draw"
            );
            assert!(g.keywords(d).has(Keywords::FLYING));
            hand(&mut g, 0, "Plains");
            assert_eq!(g.power(d), x, "X doesn't change later");
        }
    }
}

#[test]
fn promise_of_powers_entwine_costs_four_more() {
    let mut g = game_with(4, 1); // five lands, one of them a Swamp
    for _ in 0..2 {
        put(&mut g, 0, "Swamp");
    }
    let promise = hand(&mut g, 0, "Promise of Power");
    let offered = |g: &Game| [0, 1, 2].map(|m| g.legal_actions().contains(&Action::CastModal(promise, m)));
    assert_eq!(offered(&g), [true, true, false], "seven lands");
    for _ in 0..2 {
        put(&mut g, 0, "Swamp");
    }
    assert_eq!(offered(&g), [true, true, true], "nine lands");
}
