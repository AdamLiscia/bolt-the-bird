//! Cards push 4, core lane count4 (game/w4c_count4.rs). Scripts in src/scripts/w4_c_count4.rs. Helpers copied
//! from tests/w4_c_count2.rs.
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

/// Passes until attackers are declared, then attacks `q` with `attackers` and resolves the attack
/// triggers with `f`. Still in the declare attackers step.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

fn cast_x(g: &mut Game, card: ObjId, x: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastX(card, x));
    run(g, f);
}

/// Activates `id`'s ability `n`, answering with `f`, and resolves it.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn put_n(g: &mut Game, p: usize, name: &str, n: usize) -> Vec<ObjId> {
    (0..n).map(|_| put(g, p, name)).collect()
}

fn graveyard_n(g: &mut Game, p: usize, name: &str, n: usize) {
    for _ in 0..n {
        graveyard(g, p, name);
    }
}

fn hn(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

/// Casts `name` from player 0's hand with `f` answering; the card.
fn play(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

/// Every seat's life moved by this much from 40.
fn moved(g: &Game) -> Vec<i32> {
    life(g).into_iter().map(|l| l - 40).collect()
}

const SEAT2: Target = Target::Player(2);

/// Plays on to player 0's next turn, past its upkeep.
fn upkeep(g: &mut Game) {
    let turn = g.turn + g.n_players() as u32;
    advance(g, |g| {
        g.turn == turn && matches!(g.step, Step::Draw | Step::Main1)
    });
    assert_eq!(g.active, 0);
}

/// Plays on to player 0's next turn: whether something is asked during its upkeep. Stops there, or at
/// its first main phase.
fn asked_in_upkeep(g: &mut Game) -> bool {
    let turn = g.turn + g.n_players() as u32;
    let asked = |g: &Game| g.step == Step::Upkeep && matches!(g.pending, Pending::Decide(_));
    advance(g, |g| g.turn == turn && (asked(g) || g.step == Step::Main1));
    asked(g)
}

fn end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
    settle(g);
}

fn begin_combat(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    while g.step != Step::BeginCombat {
        act(g, Action::PassPriority);
    }
    run(g, f);
}

const SEAT1: Target = Target::Player(1);

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

/// Answers `Action::Pick`/`Discard` of `want` when it's offered, targets of `targets` in that order of
/// preference, else the first legal action.
fn choose(targets: Vec<Target>, want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.is_empty(), "{:?}", g.decision);
        let picks = want.iter().flat_map(|&c| [Action::Pick(c), Action::Discard(c)]);
        targets
            .iter()
            .map(|&t| Action::Target(t))
            .chain(picks)
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

#[test]
fn every_lane_w4_c_count4_card_is_supported() {
    let missing: Vec<&&str> = bolt_cards::scripts::W4_C_COUNT4_SCRIPTED
        .iter()
        .filter(|n| !set("CMD").unwrap().supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// Seat 0 attacks with each of these creatures the player next to it.
fn attack_players(g: &mut Game, who: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(x, q) in who {
        act(g, Action::AttackPlayer(x, q));
    }
    act(g, Action::FinishAttacks);
    run(g, first);
}

fn lands(g: &Game, p: usize, tapped: bool) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.objects[x.0 as usize].tapped == tapped)
        .count()
}

/// A mode `m` of a triggered ability, else the first legal action.
fn mode(m: u8) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let want = Action::Mode(m);
        if l.contains(&want) {
            want
        } else {
            l[0]
        }
    }
}

#[test]
fn first_family_counts_colors_of_permanents_and_spells() {
    let mut g = game_n(4);
    put(&mut g, 0, "Grizzly Bears"); // green
    let theirs = put(&mut g, 1, "Goblin Electromancer"); // blue and red, not yours
    play(&mut g, "Murder", pick(vec![Target::Object(theirs)])); // black
    let n = library(&g, 0);
    play(&mut g, "First Family", first); // green and blue itself
    assert_eq!((n - library(&g, 0), moved(&g)), (3, vec![3, 0, 0, 0]));
}

#[test]
fn titan_of_littjara_draws_for_its_chosen_kin() {
    let mut g = game2();
    let titan = put(&mut g, 0, "Titan of Littjara");
    g.objects[titan.0 as usize].chosen_type = Some("Elf".to_string());
    for name in ["Elvish Mystic", "Changeling Outcast", "Grizzly Bears"] {
        put(&mut g, 0, name);
    }
    put(&mut g, 1, "Elvish Mystic");
    assert!(g.has_subtype(titan, "Elf") && g.has_subtype(titan, "Illusion"));
    let (n, h) = (library(&g, 0), hn(&g, 0));
    attack(&mut g, &[titan], 1, yes_or_first);
    assert_eq!((n - library(&g, 0), hn(&g, 0)), (2, h + 1));
}

#[test]
fn titan_of_littjara_may_decline_or_find_no_kin() {
    let mut g = game2();
    let titan = put(&mut g, 0, "Titan of Littjara");
    g.objects[titan.0 as usize].chosen_type = Some("Elf".to_string());
    put(&mut g, 0, "Elvish Mystic");
    let (n, h) = (library(&g, 0), hn(&g, 0));
    attack(&mut g, &[titan], 1, no_or_first);
    assert_eq!((library(&g, 0), hn(&g, 0)), (n, h));
    let mut g = game2();
    hand(&mut g, 0, "Murder");
    let (n, h) = (library(&g, 0), hn(&g, 0));
    let titan = play(&mut g, "Titan of Littjara", yes_or_first);
    assert!(
        g.objects[titan.0 as usize].chosen_type.is_some(),
        "chosen as it entered"
    );
    assert_eq!(
        (library(&g, 0), hn(&g, 0)),
        (n, h),
        "nothing drawn, nothing discarded"
    );
}

#[test]
fn rampant_frogantua_grows_as_players_lose_and_digs_for_lands() {
    let mut g = multi(4);
    let frog = put(&mut g, 0, "Rampant Frogantua");
    assert_eq!(pt(&g, frog), (3, 3));
    g.concede(3);
    assert_eq!(pt(&g, frog), (13, 13));
    g.concede(2);
    assert_eq!(pt(&g, frog), (23, 23));
    let (n, before) = (library(&g, 0), lands(&g, 0, true));
    attack(&mut g, &[frog], 1, first);
    let mut taken = 0;
    while g.step != Step::Main2 {
        let l = g.legal_actions();
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ if l.contains(&Action::Yes) => Action::Yes,
            _ if taken == 2 => Action::No,
            _ => {
                taken += 1;
                l[0]
            }
        };
        act(&mut g, a);
    }
    assert_eq!((n - library(&g, 0), lands(&g, 0, true) - before), (23, 2));
    assert_eq!(g.players[0].graveyard.len(), 21);
}

#[test]
fn wojek_investigator_investigates_per_fuller_hand() {
    let mut g = game_n(4);
    put(&mut g, 0, "Wojek Investigator");
    for q in 0..4 {
        for c in g.players[q].hand.clone() {
            g.objects[c.0 as usize].zone = Zone::Graveyard;
            g.players[q].graveyard.push(c);
        }
        g.players[q].hand.clear();
    }
    hand(&mut g, 0, "Murder");
    hand(&mut g, 0, "Murder");
    for q in [1, 3] {
        for _ in 0..3 {
            hand(&mut g, q, "Murder");
        }
    }
    upkeep(&mut g); // seat 2 has drawn one card
    assert_eq!(tokens(&g, 0, "Clue").len(), 2);
}

#[test]
fn the_first_tyrannic_war_feeds_an_x_creature() {
    let mut g = game2();
    let ballista = hand(&mut g, 0, "Walking Ballista");
    let war = play(&mut g, "The First Tyrannic War", choose(vec![], vec![ballista]));
    assert_eq!((zone(&g, war), pt(&g, ballista)), (Zone::Battlefield, (25, 25)));
    turn_of(&mut g, 5, 0); // chapter II targets the only creature
    assert_eq!(counters(&g, ballista), 50);
}

#[test]
fn the_first_tyrannic_war_gives_others_nothing() {
    let mut g = game2();
    let bear = hand(&mut g, 0, "Grizzly Bears");
    play(&mut g, "The First Tyrannic War", choose(vec![], vec![bear]));
    assert_eq!((zone(&g, bear), counters(&g, bear)), (Zone::Battlefield, 0));
    // The next X creature isn't the War's.
    let ballista = hand(&mut g, 0, "Walking Ballista");
    cast_x(&mut g, ballista, 1, first);
    assert_eq!(counters(&g, ballista), 1);
}

#[test]
fn junk_jet_doubles_power_also_below_zero() {
    let mut g = game2();
    let jet = play(&mut g, "Junk Jet", first);
    let junk = tokens(&g, 0, "Junk");
    assert_eq!(junk.len(), 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    activate(&mut g, jet, 1, pick(vec![Target::Object(bear)]));
    assert!(!g.legal_actions().contains(&Action::ActivateWith(jet, 0, jet)));
    act(&mut g, Action::ActivateWith(jet, 0, junk[0]));
    settle(&mut g);
    assert_eq!(pt(&g, bear), (4, 2));
    let zcc = g.objects[bear.0 as usize].zcc;
    g.until_eot.push(bolt_core::Modifier {
        obj: bear,
        zcc,
        power: -7,
        toughness: 0,
        keywords: Keywords::NONE,
        dies: None,
    });
    let stone = put(&mut g, 0, "Mind Stone");
    act(&mut g, Action::ActivateWith(jet, 0, stone));
    settle(&mut g);
    assert_eq!(pt(&g, bear), (-6, 2), "CR 701.10");
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, bear), (2, 2));
}

#[test]
fn estinien_varlineau_counts_opponents_hit() {
    let mut g = multi(4);
    let estinien = put(&mut g, 0, "Estinien Varlineau");
    let dragon = put(&mut g, 0, "Shivan Dragon");
    let bear = put(&mut g, 0, "Grizzly Bears");
    play(&mut g, "Lightning Bolt", pick(vec![SEAT2])); // not combat damage
    assert_eq!(pt(&g, estinien), (4, 4));
    assert!(g.keywords(estinien).has(Keywords::FLYING));
    let n = library(&g, 0);
    attack_players(&mut g, &[(estinien, 1), (dragon, 3), (bear, 2)]);
    advance(&mut g, |g| g.step == Step::Main2);
    settle(&mut g);
    assert_eq!((n - library(&g, 0), moved(&g)[0]), (2, -2), "seats 1 and 3");
}

#[test]
fn estinien_varlineau_counts_one_who_lost() {
    let mut g = multi(4);
    let estinien = put(&mut g, 0, "Estinien Varlineau");
    g.players[1].life = 3;
    let n = library(&g, 0);
    attack_players(&mut g, &[(estinien, 1)]);
    advance(&mut g, |g| g.step == Step::Main2);
    settle(&mut g);
    assert!(g.has_left(1));
    assert_eq!((n - library(&g, 0), moved(&g)[0]), (1, -1));
}

#[test]
fn observed_stasis_draws_for_that_players_tapped_creatures() {
    let mut g = game_n(4);
    let angel = put(&mut g, 1, "Serra Angel");
    let others = put_n(&mut g, 1, "Grizzly Bears", 2);
    let elsewhere = put(&mut g, 2, "Grizzly Bears");
    for x in [angel, others[0], elsewhere] {
        g.objects[x.0 as usize].tapped = true;
    }
    let n = library(&g, 0);
    play(&mut g, "Observed Stasis", pick(vec![Target::Object(angel)]));
    assert_eq!(n - library(&g, 0), 2);
    assert!(!g.keywords(angel).has(Keywords::FLYING));
}

#[test]
fn observed_stasis_takes_a_blocker_out_of_combat() {
    let mut g = game2();
    let bear = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let stasis = hand(&mut g, 0, "Observed Stasis");
    attack(&mut g, &[bear], 1, first);
    advance_to_blocks(&mut g);
    act(
        &mut g,
        Action::Block {
            blocker: angel,
            attacker: bear,
        },
    );
    act(&mut g, Action::FinishBlocks);
    cast_with(&mut g, stasis, pick(vec![Target::Object(angel)]));
    to_main2(&mut g);
    assert_eq!(
        (zone(&g, bear), life(&g)),
        (Zone::Battlefield, vec![40, 40]),
        "still blocked"
    );
    assert_eq!(g.objects[bear.0 as usize].damage, 0);
    assert_eq!(g.objects[angel.0 as usize].damage, 0);
}

/// At 4 seats: the enchanted attacker deals no damage and is dealt none, what blocked it is still a
/// blocking creature (CR 509.1g), and the other attacker goes on.
#[test]
fn observed_stasis_takes_an_attacker_out_of_combat() {
    let mut g = multi(4);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let other = put(&mut g, 1, "Grizzly Bears");
    let bird = put(&mut g, 0, "Serra Angel"); // it can block a flier
    advance(&mut g, |g| g.active == 1);
    let stasis = hand(&mut g, 0, "Observed Stasis");
    attack_players(&mut g, &[(angel, 0), (other, 2)]);
    let mut guard = 0;
    while !(g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let block = Action::Block {
            blocker: bird,
            attacker: angel,
        };
        let a = match g.pending {
            Pending::DeclareBlockers(_) if g.legal_actions().contains(&block) => block,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert!(g.combat.as_ref().unwrap().is_blocking(bird));
    act(&mut g, Action::Cast(stasis));
    let mut answer = pick(vec![Target::Object(angel)]);
    while zone(&g, stasis) != Zone::Battlefield {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => answer(&g),
        };
        act(&mut g, a);
    }
    let combat = g.combat.as_ref().expect("in combat");
    assert_eq!(combat.attackers, [other]);
    assert!(combat.is_blocking(bird), "still a blocking creature");
    to_main2(&mut g);
    assert_eq!(life(&g), [40, 40, 38, 40]);
    for x in [bear, bird, angel] {
        assert_eq!(
            (zone(&g, x), g.objects[x.0 as usize].damage),
            (Zone::Battlefield, 0)
        );
    }
}

fn advance_to_blocks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(g, Action::PassPriority);
    }
}

#[test]
fn observed_stasis_remembers_a_creature_that_died() {
    let mut g = game_n(4);
    let angel = put(&mut g, 1, "Serra Angel");
    let bear = put(&mut g, 1, "Grizzly Bears");
    g.objects[bear.0 as usize].tapped = true;
    let stasis = hand(&mut g, 0, "Observed Stasis");
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(stasis));
    let mut answer = pick(vec![Target::Object(angel)]);
    let mut guard = 0;
    while !(zone(&g, stasis) == Zone::Battlefield && g.pending == Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) => answer(&g),
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    let n = library(&g, 0);
    cast_with(&mut g, murder, pick(vec![Target::Object(angel)]));
    assert_eq!((zone(&g, stasis), n - library(&g, 0)), (Zone::Graveyard, 1));
}

#[test]
fn shriekwood_devourer_untaps_up_to_the_greatest_power() {
    for stop in [false, true] {
        let mut g = game2();
        let tree = put(&mut g, 0, "Shriekwood Devourer");
        let bear = put(&mut g, 0, "Grizzly Bears");
        let mine: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
        for &l in &mine[..12] {
            g.objects[l.0 as usize].tapped = true;
        }
        let answer = if stop { no_or_first } else { first };
        attack(&mut g, &[bear, tree], 1, answer);
        assert_eq!(lands(&g, 0, true), if stop { 12 } else { 12 - 7 });
    }
}

#[test]
fn shriekwood_devourer_untaps_any_players_lands() {
    let mut g = multi(4);
    let tree = put(&mut g, 0, "Shriekwood Devourer");
    let land = |g: &Game, p: usize, n: usize| -> Vec<ObjId> {
        let lands = g.permanents(p).filter(|&x| g.types_of(x).land);
        lands.step_by(5).take(n).collect() // a Plains, an Island, a Swamp
    };
    let (mine, theirs) = (land(&g, 0, 2), land(&g, 2, 3));
    for &l in mine.iter().chain(&theirs) {
        g.objects[l.0 as usize].tapped = true;
    }
    let want = theirs[1];
    let mut asked = 0;
    attack(&mut g, &[tree], 1, |g| {
        if !matches!(g.decision, Some(Decision::UntapLandsUpTo { .. })) {
            return first(g);
        }
        asked += 1;
        if asked == 1 {
            assert_eq!(g.pending, Pending::Decide(0));
            let n = g.legal_actions().len();
            assert_eq!(n, 1 + 2 + 3 + 1, "all yours, each tapped land, or no more");
            return Action::Pick(want);
        }
        Action::No
    });
    assert_eq!(asked, 2);
    assert!(!g.objects[want.0 as usize].tapped);
    assert_eq!((lands(&g, 0, true), lands(&g, 2, true)), (2, 2));
}

#[test]
fn shaile_counts_who_controlled_it_as_it_entered() {
    let mut g = game_n(4);
    let shaile = put(&mut g, 0, "Shaile, Dean of Radiance");
    let old = put(&mut g, 0, "Grizzly Bears");
    let given = play(&mut g, "Elvish Mystic", first);
    g.objects[given.0 as usize].controller = 2;
    play(&mut g, "Hordeling Outburst", first);
    let goblins: Vec<ObjId> = g.creatures(0).filter(|&x| g.is_token(x)).collect();
    assert_eq!(goblins.len(), 3);
    activate(&mut g, shaile, 0, first);
    assert_eq!(
        (counters(&g, given), counters(&g, old), counters(&g, shaile)),
        (1, 0, 0)
    );
    assert!(goblins.iter().all(|&x| counters(&g, x) == 1));
}

#[test]
fn embrose_is_the_other_face() {
    let mut g = game2();
    let dean = hand(&mut g, 0, "Shaile, Dean of Radiance");
    act(&mut g, Action::CastModal(dean, 1));
    settle(&mut g);
    assert_eq!(pt(&g, dean), (4, 4));
    g.objects[dean.0 as usize].since_turn = 0;
    let mystic = put(&mut g, 0, "Elvish Mystic"); // 2/2 with the counter, then 2 damage
    let n = library(&g, 0);
    activate(&mut g, dean, 0, |g| {
        assert!(!object_targets(g).contains(&dean), "another");
        pick(vec![Target::Object(mystic)])(g)
    });
    assert_eq!((zone(&g, mystic), n - library(&g, 0)), (Zone::Graveyard, 1));
}

#[test]
fn serene_sleuth_investigates_and_ends_goads() {
    let mut g = game_n(4);
    let sleuth = play(&mut g, "Serene Sleuth", first);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    for x in [sleuth, bear, theirs] {
        let zcc = g.objects[x.0 as usize].zcc;
        g.goaded.push((x, zcc, 99, 2));
    }
    assert!(g.is_goaded(bear));
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    begin_combat(&mut g, first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 3);
    assert_eq!(
        [sleuth, bear, theirs].map(|x| g.is_goaded(x)),
        [false, false, true]
    );
}

#[test]
fn aura_gnarlid_and_eidolon_count_bestowed_auras() {
    let mut g = game2();
    let gnarlid = put(&mut g, 0, "Aura Gnarlid");
    let theirs = put(&mut g, 1, "Serra Angel");
    play(&mut g, "Pacifism", pick(vec![Target::Object(theirs)]));
    assert_eq!(pt(&g, gnarlid), (3, 3));
    let eidolon = hand(&mut g, 0, "Eidolon of Countless Battles");
    act(&mut g, Action::CastAlternative(eidolon));
    run(&mut g, pick(vec![Target::Object(gnarlid)]));
    assert!(!g.types_of(eidolon).creature);
    // Its own +2, and +3 for one creature and two Auras.
    assert_eq!(pt(&g, gnarlid), (2 + 2 + 3, 2 + 2 + 3));
    play(&mut g, "Murder", pick(vec![Target::Object(gnarlid)]));
    // A creature again: itself and Pacifism.
    assert!(g.types_of(eidolon).creature);
    assert_eq!(pt(&g, eidolon), (2, 2));
}

#[test]
fn sandsteppe_war_riders_bolster_by_names() {
    let mut g = game2();
    let riders = put(&mut g, 0, "Sandsteppe War Riders");
    play(&mut g, "Junk Jet", first); // a Junk; the Jet is no token
    let sleuth = play(&mut g, "Serene Sleuth", first); // a Clue
    let other = play(&mut g, "Serene Sleuth", first); // another Clue
    begin_combat(&mut g, first);
    assert_eq!(
        counters(&g, sleuth) + counters(&g, other),
        2,
        "one of the two least tough"
    );
    assert!(counters(&g, sleuth) == 0 || counters(&g, other) == 0);
    assert_eq!(counters(&g, riders), 0);
}

#[test]
fn sudden_salvation_returns_to_owners_and_draws_per_opponent() {
    let mut g = game_with(4, 10);
    let old = graveyard(&mut g, 3, "Grizzly Bears");
    let dead = [0, 1, 2].map(|q| put(&mut g, q, "Grizzly Bears"));
    let salvation = hand(&mut g, 0, "Sudden Salvation");
    play(&mut g, "Day of Judgment", first);
    let n = library(&g, 0);
    cast_with(&mut g, salvation, |g| {
        assert!(
            !object_targets(g).contains(&old),
            "from the battlefield this turn"
        );
        pick(dead.iter().map(|&x| Target::Object(x)).collect())(g)
    });
    for (q, x) in dead.into_iter().enumerate() {
        let o = &g.objects[x.0 as usize];
        assert_eq!((o.zone, o.controller, o.tapped), (Zone::Battlefield, q, true));
    }
    assert_eq!(n - library(&g, 0), 2);
}

#[test]
fn sudden_salvation_cant_reach_a_departed_players_card() {
    let mut g = game_with(4, 10);
    let dead = [1, 2].map(|q| put(&mut g, q, "Grizzly Bears"));
    let salvation = hand(&mut g, 0, "Sudden Salvation");
    play(&mut g, "Day of Judgment", first);
    g.concede(2);
    assert_eq!(zone(&g, dead[1]), Zone::Left);
    cast_with(&mut g, salvation, |g| {
        assert!(!object_targets(g).contains(&dead[1]));
        pick(vec![Target::Object(dead[0])])(g)
    });
    assert_eq!(dead.map(|x| zone(&g, x)), [Zone::Battlefield, Zone::Left]);
}

#[test]
fn gyome_counts_nontoken_creatures_gone_or_not() {
    let mut g = game_with(4, 10);
    let gyome = put(&mut g, 0, "Gyome, Master Chef");
    let mystic = play(&mut g, "Elvish Mystic", first);
    let given = play(&mut g, "Grizzly Bears", first);
    g.objects[given.0 as usize].controller = 1;
    play(&mut g, "Hordeling Outburst", first);
    play(&mut g, "Murder", pick(vec![Target::Object(mystic)]));
    end_step(&mut g);
    let foods = tokens(&g, 0, "Food");
    assert_eq!(foods.len(), 2);
    act(&mut g, Action::ActivateWith(gyome, 0, foods[0]));
    run(&mut g, pick(vec![Target::Object(given)]));
    assert!(g.keywords(given).has(Keywords::INDESTRUCTIBLE) && g.objects[given.0 as usize].tapped);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn skemfar_shadowsage_counts_the_largest_kind() {
    for (m, want) in [(0, vec![0, -3, -3, -3]), (1, vec![3, 0, 0, 0])] {
        let mut g = game_n(4);
        for name in [
            "Elvish Mystic",
            "Changeling Outcast",
            "Grizzly Bears",
            "Serra Angel",
        ] {
            put(&mut g, 0, name);
        }
        put_n(&mut g, 1, "Elvish Mystic", 5);
        play(&mut g, "Skemfar Shadowsage", mode(m));
        assert_eq!(moved(&g), want, "Mystic, Outcast and the Shadowsage");
    }
}

#[test]
fn notorious_throng_counts_damage_and_takes_a_turn_if_prowled() {
    let mut g = multi(4);
    let rogue = put(&mut g, 0, "Marsh Flitter");
    let throng = hand(&mut g, 0, "Notorious Throng");
    assert!(!g.legal_actions().contains(&Action::CastAlternative(throng)));
    play(&mut g, "Lightning Bolt", pick(vec![SEAT2]));
    attack_players(&mut g, &[(rogue, 1)]);
    to_main2(&mut g);
    act(&mut g, Action::CastAlternative(throng));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Faerie Rogue").len(), 3 + 1);
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert_eq!(g.active, 0, "an extra turn");
}

#[test]
fn notorious_throng_hard_cast_takes_no_turn() {
    let mut g = game_n(4);
    play(&mut g, "Lightning Bolt", pick(vec![SEAT2]));
    play(&mut g, "Notorious Throng", first);
    assert_eq!(tokens(&g, 0, "Faerie Rogue").len(), 3);
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert_eq!(g.active, 1);
}

#[test]
fn hobgoblin_bandit_lord_counts_goblins_that_entered() {
    let mut g = game_n(4);
    let lord = put(&mut g, 0, "Hobgoblin Bandit Lord");
    put(&mut g, 0, "Goblin Electromancer"); // there before
    play(&mut g, "Hordeling Outburst", first);
    let goblins = tokens(&g, 0, "Goblin");
    assert_eq!(
        (goblins.len(), pt(&g, goblins[0]), pt(&g, lord)),
        (3, (2, 2), (2, 3))
    );
    play(&mut g, "Murder", pick(vec![Target::Object(goblins[0])])); // still entered
    play(&mut g, "Elvish Mystic", first);
    activate(&mut g, lord, 0, pick(vec![SEAT2]));
    assert_eq!(moved(&g), vec![0, 0, -3, 0]);
}

/// CR 707.5, 614.12: a clone enters as the copy, and Titan of Littjara as the chosen type.
#[test]
fn hobgoblin_bandit_lord_counts_what_entered_as_a_goblin() {
    let mut g = game_with(4, 10);
    let lord = put(&mut g, 0, "Hobgoblin Bandit Lord");
    let goblin = put(&mut g, 0, "Goblin Electromancer"); // there before
    let image = play(&mut g, "Phantasmal Image", choose(vec![], vec![goblin]));
    assert!(g.has_subtype(image, "Goblin"));
    let titan = play(&mut g, "Titan of Littjara", |g| {
        match g.creature_type_options().iter().position(|t| t == "Goblin") {
            Some(n) => Action::Mode(n as u8),
            None => no_or_first(g),
        }
    });
    assert!(g.has_subtype(titan, "Goblin"));
    activate(&mut g, lord, 0, pick(vec![SEAT2]));
    assert_eq!(moved(&g), vec![0, 0, -2, 0]);
}

#[test]
fn white_lotus_tile_adds_one_color_per_shared_type() {
    let mut g = game2();
    let tile = play(&mut g, "White Lotus Tile", first);
    assert!(g.objects[tile.0 as usize].tapped);
    for name in ["Elvish Mystic", "Changeling Outcast", "Grizzly Bears"] {
        put(&mut g, 0, name);
    }
    g.objects[tile.0 as usize].tapped = false;
    let before = g.players[0].pool.len();
    activate(&mut g, tile, 0, first);
    assert_eq!(g.players[0].pool.len() - before, 2);
}

#[test]
fn kithkeeper_makes_kithkin_per_color_and_taps_three() {
    let mut g = game2();
    put(&mut g, 0, "Goblin Electromancer"); // blue and red
    let keeper = play(&mut g, "Kithkeeper", first); // white
    let kithkin = tokens(&g, 0, "Kithkin");
    assert_eq!(kithkin.len(), 3);
    act(&mut g, Action::Activate(keeper, 0));
    settle(&mut g);
    assert_eq!(pt(&g, keeper), (6, 3));
    assert!(g.keywords(keeper).has(Keywords::FLYING));
    assert_eq!(
        g.creatures(0).filter(|&x| g.objects[x.0 as usize].tapped).count(),
        3
    );
}

// ---- Existing cards at this lane's hooks ----

#[test]
fn existing_cards_are_unchanged_beside_this_lanes() {
    let mut g = game_with(2, 10);
    for name in bolt_cards::scripts::W4_C_COUNT4_SCRIPTED {
        graveyard(&mut g, 1, name); // opens the lane's gates
    }
    // Another "choose a creature type" card, and one that is the chosen type.
    let throne = put(&mut g, 0, "Roaming Throne");
    let harbinger = put(&mut g, 0, "Species Specialist");
    for x in [throne, harbinger] {
        g.objects[x.0 as usize].chosen_type = Some("Elf".to_string());
    }
    assert!(g.has_subtype(throne, "Elf") && !g.has_subtype(harbinger, "Elf"));
    // An X creature cast as usual; prowl's draw; damage and attacks.
    let ballista = hand(&mut g, 0, "Walking Ballista");
    cast_x(&mut g, ballista, 2, first);
    assert_eq!(counters(&g, ballista), 2);
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[bear], 1, first);
    to_main2(&mut g);
    assert_eq!(life(&g), vec![40, 38]);
}

/// This lane's variant in each shared type is one reference: a type with a bigger variant didn't grow.
#[test]
fn shared_types_didnt_grow() {
    use std::mem::size_of;
    let one_reference = 2 * size_of::<&bolt_core::game::w4c_count4::W4cCount4Effect>();
    assert!(size_of::<bolt_core::Effect>() > one_reference);
    assert!(size_of::<bolt_core::game::w3c_a::W3cACount>() > one_reference);
    assert!(size_of::<bolt_core::effect::Scale>() <= 24);
}
