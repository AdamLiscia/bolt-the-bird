//! Push 3 core, lane J: sneak on permanent spells (bolt-core game/w3c_j.rs), and the cards of
//! src/scripts/w3_c_j.rs. Helpers copied from tests/w3_s18.rs.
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

#[test]
fn every_lane_w3_c_j_card_is_supported() {
    assert_eq!(bolt_cards::scripts::W3_C_J_SCRIPTED.len(), 24);
    for name in bolt_cards::scripts::W3_C_J_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- helpers

/// Declares these attacks (attacker, player) from player 0's main phase, then these blocks (blocker,
/// attacker), and stops with priority in the declare blockers step.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], blocks: &[(ObjId, ObjId)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    for &(c, q) in attacks {
        if g.multi_combat_now() {
            act(g, Action::AttackPlayer(c, q));
        } else {
            act(g, Action::Attack(c));
        }
    }
    act(g, Action::FinishAttacks);
    to_blocks(g, blocks);
}

fn to_blocks(g: &mut Game, blocks: &[(ObjId, ObjId)]) {
    let mut left = blocks.to_vec();
    let mut guard = 0;
    while !(g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0) && g.items.is_empty()) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => {
                let l = g.legal_actions();
                match left.iter().position(|&(b, a)| {
                    l.contains(&Action::Block {
                        blocker: b,
                        attacker: a,
                    })
                }) {
                    Some(i) => {
                        let (b, a) = left.remove(i);
                        Action::Block {
                            blocker: b,
                            attacker: a,
                        }
                    }
                    None => Action::FinishBlocks,
                }
            }
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "not blocked: {left:?}");
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Sneaks `card` in for `attacker` and resolves everything, answering with `f`.
fn sneak_with(g: &mut Game, card: ObjId, attacker: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastWith(card, attacker));
    run(g, f);
}

fn sneak(g: &mut Game, card: ObjId, attacker: ObjId) {
    sneak_with(g, card, attacker, first);
}

fn attacking(g: &Game, c: ObjId) -> bool {
    g.combat.as_ref().is_some_and(|k| k.attackers.contains(&c))
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// Passes to the second main phase, answering targets and decisions with `f`.
fn finish_combat(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !(g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.def_of(x).types.land && !g.obj(x).tapped)
        .count()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    put(g, p, name)
}

fn mode(i: u8) -> Action {
    Action::Mode(i)
}

/// Every seat attacked by one creature: `(creature for seat 1, 2, 3)`.
fn three_way() -> (Game, [ObjId; 3]) {
    let mut g = multi(4);
    let c = [
        ready(&mut g, 0, "Memnite"),
        ready(&mut g, 0, "Llanowar Elves"),
        ready(&mut g, 0, "Elvish Mystic"),
    ];
    (g, c)
}

// ---------------------------------------------------------------- the mechanic

#[test]
fn a_sneaked_creature_enters_tapped_attacking_and_unblocked() {
    let mut g = game2();
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let ninja = hand(&mut g, 0, "Foot Ninjas");
    attack(&mut g, &[(bear, 1)], &[]);
    let lands = untapped_lands(&g, 0);
    act(&mut g, Action::CastWith(ninja, bear));
    assert_eq!(zone(&g, bear), Zone::Hand, "returned as part of the cost");
    assert_eq!(zone(&g, ninja), Zone::Stack, "a spell that can be responded to");
    assert_eq!(untapped_lands(&g, 0), lands - 4, "{{3}}{{W/B}}");
    settle(&mut g);
    assert_eq!(zone(&g, ninja), Zone::Battlefield);
    assert!(g.obj(ninja).tapped && attacking(&g, ninja));
    assert_eq!(g.step, Step::DeclareBlockers);
    finish_combat(&mut g, first);
    assert_eq!(life(&g)[1], 35, "5 from Foot Ninjas and nothing from the bear");
}

#[test]
fn which_attacker_goes_back_is_the_players_choice() {
    let mut g = game2();
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let blocked = ready(&mut g, 0, "Memnite");
    let home = ready(&mut g, 0, "Bear Cub");
    let theirs = ready(&mut g, 1, "Savannah Lions");
    let ninja = hand(&mut g, 0, "Oroku Saki, Shredder Rising");
    attack(&mut g, &[(bear, 1), (elf, 1), (blocked, 1)], &[(theirs, blocked)]);
    assert!(can(&g, Action::CastWith(ninja, bear)));
    assert!(can(&g, Action::CastWith(ninja, elf)));
    assert!(!can(&g, Action::CastWith(ninja, blocked)), "it's blocked");
    assert!(!can(&g, Action::CastWith(ninja, home)), "it isn't attacking");
    assert!(!can(&g, Action::Cast(ninja)), "a creature spell otherwise");
    sneak(&mut g, ninja, elf);
    assert_eq!((zone(&g, elf), zone(&g, bear)), (Zone::Hand, Zone::Battlefield));
    finish_combat(&mut g, first);
    assert_eq!(life(&g)[1], 35, "2 from the bear, 3 from Oroku Saki");
}

#[test]
fn sneak_is_only_for_your_own_declare_blockers_step() {
    let mut g = game2();
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let ninja = hand(&mut g, 0, "Oroku Saki, Shredder Rising");
    let theirs = hand(&mut g, 1, "Oroku Saki, Shredder Rising");
    let offered = |g: &Game| {
        g.legal_actions()
            .into_iter()
            .any(|a| matches!(a, Action::CastWith(c, _) if c == ninja || c == theirs))
    };
    assert!(!offered(&g), "main phase");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(bear));
    act(&mut g, Action::FinishAttacks);
    while g.step == Step::DeclareAttackers {
        assert!(!offered(&g), "declare attackers step");
        act(&mut g, Action::PassPriority);
    }
    to_blocks(&mut g, &[]);
    assert!(can(&g, Action::CastWith(ninja, bear)));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    assert!(!offered(&g), "the defending player's own sneak card");
    act(&mut g, Action::PassPriority);
    assert_eq!(g.step, Step::CombatDamage);
    assert!(!offered(&g), "combat damage step");
}

#[test]
fn sneak_needs_its_mana() {
    let mut g = game_with(2, 1); // one of each basic: one {B}
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let cheap = hand(&mut g, 0, "Splinter, Hamato Yoshi"); // {B}
    let dear = hand(&mut g, 0, "Elektra, Daughter of the Hand"); // {1}{B}{B}
    attack(&mut g, &[(bear, 1)], &[]);
    assert!(can(&g, Action::CastWith(cheap, bear)));
    assert!(!can(&g, Action::CastWith(dear, bear)));
}

#[test]
fn a_countered_sneak_spell_leaves_the_attacker_in_hand() {
    let mut g = game2();
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let ninja = hand(&mut g, 0, "Foot Ninjas");
    let no = hand(&mut g, 1, "Counterspell");
    attack(&mut g, &[(bear, 1)], &[]);
    act(&mut g, Action::CastWith(ninja, bear));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(no));
    run(&mut g, pick(vec![obj(ninja)]));
    assert_eq!((zone(&g, ninja), zone(&g, bear)), (Zone::Graveyard, Zone::Hand));
    finish_combat(&mut g, first);
    assert_eq!(life(&g)[1], 40);
}

#[test]
fn it_attacks_the_player_the_returned_creature_was_attacking() {
    for seat in 1..4 {
        let (mut g, c) = three_way();
        let ninja = hand(&mut g, 0, "Foot Ninjas");
        attack(&mut g, &[(c[0], 1), (c[1], 2), (c[2], 3)], &[]);
        sneak(&mut g, ninja, c[seat - 1]);
        assert_eq!(g.defending_player(ninja), seat);
        finish_combat(&mut g, first);
        let mut want = [39, 39, 39];
        want[seat - 1] = 35;
        assert_eq!(life(&g)[1..], want[..], "returned the one attacking seat {seat}");
    }
}

/// Player `q`'s Ajani with 9 loyalty.
fn ajani(g: &mut Game, q: usize) -> ObjId {
    let w = put(g, q, "Ajani, Caller of the Pride");
    g.objects[w.0 as usize].loyalty = 9;
    w
}

fn attack_walker(g: &mut Game, c: ObjId, w: ObjId) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(g, Action::AttackPlaneswalker(c, w));
    act(g, Action::FinishAttacks);
    to_blocks(g, &[]);
}

#[test]
fn it_attacks_the_planeswalker_the_returned_creature_was_attacking() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let bear = ready(&mut g, 0, "Runeclaw Bear");
        let ninja = hand(&mut g, 0, "Foot Ninjas");
        let w = ajani(&mut g, q);
        attack_walker(&mut g, bear, w);
        sneak(&mut g, ninja, bear);
        assert!(attacking(&g, ninja));
        assert_eq!(g.defending_player(ninja), q);
        finish_combat(&mut g, first);
        assert_eq!(g.obj(w).loyalty, 4);
        assert_eq!(life(&g)[q], 40, "{seats} seats: no damage to the player");
    }
}

#[test]
fn a_planeswalker_that_is_gone_leaves_it_tapped_and_not_attacking() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let bear = ready(&mut g, 0, "Runeclaw Bear");
        let ninja = hand(&mut g, 0, "Foot Ninjas");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        let w = ajani(&mut g, q);
        g.objects[w.0 as usize].loyalty = 3;
        attack_walker(&mut g, bear, w);
        act(&mut g, Action::CastWith(ninja, bear));
        act(&mut g, Action::Cast(bolt));
        run(&mut g, pick(vec![obj(w)]));
        assert_eq!(zone(&g, w), Zone::Graveyard);
        assert_eq!(zone(&g, ninja), Zone::Battlefield);
        assert!(g.obj(ninja).tapped && !attacking(&g, ninja));
        finish_combat(&mut g, first);
        assert_eq!(life(&g)[1..], vec![40; seats - 1][..]);
    }
}

#[test]
fn a_defending_player_who_left_leaves_it_tapped_and_not_attacking() {
    let (mut g, c) = three_way();
    let ninja = hand(&mut g, 0, "Foot Ninjas");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    g.players[2].life = 3;
    attack(&mut g, &[(c[0], 1), (c[1], 2), (c[2], 3)], &[]);
    act(&mut g, Action::CastWith(ninja, c[1]));
    act(&mut g, Action::Cast(bolt));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert!(g.has_left(2));
    assert_eq!(zone(&g, ninja), Zone::Battlefield);
    assert!(g.obj(ninja).tapped && !attacking(&g, ninja));
    finish_combat(&mut g, first);
    assert_eq!(
        (life(&g)[1], life(&g)[3]),
        (39, 39),
        "only the other two attackers"
    );
}

#[test]
fn ending_the_turn_exiles_the_sneak_spell() {
    // The step can't end with the spell on the stack; an effect that ends combat takes it along.
    let mut g = game2();
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let ninja = hand(&mut g, 0, "Foot Ninjas");
    let stop = hand(&mut g, 1, "Time Stop");
    attack(&mut g, &[(bear, 1)], &[]);
    act(&mut g, Action::CastWith(ninja, bear));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(stop));
    settle(&mut g);
    assert_eq!((zone(&g, ninja), zone(&g, bear)), (Zone::Exile, Zone::Hand));
    assert!(g.combat.as_ref().is_none_or(|c| c.attackers.is_empty()));
    assert_eq!(life(&g)[1], 40);
}

#[test]
fn cast_for_its_mana_cost_it_enters_untapped_and_not_attacking() {
    let mut g = game2();
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let ninja = hand(&mut g, 0, "Foot Ninjas");
    let before = (life(&g), untapped_lands(&g, 0));
    cast_with(&mut g, ninja, first);
    assert!(!g.obj(ninja).tapped);
    assert_eq!(life(&g), vec![before.0[0] + 3, 40]);
    assert_eq!(untapped_lands(&g, 0), before.1 - 6);
    attack(&mut g, &[(bear, 1)], &[]);
    assert!(!attacking(&g, ninja));
    // After combat it's cast normally too.
    let late = hand(&mut g, 0, "Foot Ninjas");
    finish_combat(&mut g, first);
    cast_with(&mut g, late, first);
    assert!(!g.obj(late).tapped);
}

#[test]
fn it_was_never_declared_as_an_attacker() {
    // Shredder's "enters or attacks" triggers once, for entering; no "attacks" trigger.
    let mut g = game2();
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let shredder = hand(&mut g, 0, "Shredder, Unrelenting");
    attack(&mut g, &[(bear, 1)], &[]);
    act(&mut g, Action::CastWith(shredder, bear));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert!(attacking(&g, shredder));
    act(&mut g, Action::Target(obj(elf)));
    assert_eq!(g.items.len(), 1, "one trigger");
    settle(&mut g);
    assert!(g.keywords(elf).has(Keywords::DEATHTOUCH));
    assert!(!g.attacked_creatures_this_turn.contains(&shredder));
}

#[test]
fn double_strike_makes_a_first_strike_step() {
    let mut g = game2();
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let leo = hand(&mut g, 0, "Leonardo, Sewer Samurai");
    attack(&mut g, &[(bear, 1)], &[]);
    sneak(&mut g, leo, bear);
    assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!((g.step, life(&g)[1]), (Step::FirstStrikeDamage, 37));
    finish_combat(&mut g, first);
    assert_eq!(life(&g)[1], 34);
}

#[test]
fn first_strike_deals_its_damage_once_and_first() {
    let mut g = game2();
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let cub = ready(&mut g, 0, "Bear Cub");
    let shark = hand(&mut g, 0, "Shark Shredder, Killer Clone"); // 4/4 first strike
    attack(&mut g, &[(bear, 1), (cub, 1)], &[]);
    sneak(&mut g, shark, bear);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert_eq!((g.step, life(&g)[1]), (Step::FirstStrikeDamage, 36));
    finish_combat(&mut g, first);
    assert_eq!(life(&g)[1], 34, "then the cub's 2");
}

#[test]
fn first_strike_gained_after_sneaking_in_counts() {
    // His sneak cost is paid from the Plains first, so five of them would leave no {W} for later.
    let mut g = game_with(2, 8);
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let leo = hand(&mut g, 0, "Leonardo, Leader in Blue"); // 2/1, +2/+0 when sneaked
    attack(&mut g, &[(bear, 1)], &[]);
    sneak(&mut g, leo, bear);
    act(&mut g, Action::Activate(leo, 0));
    settle(&mut g);
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!((g.step, life(&g)[1]), (Step::FirstStrikeDamage, 36));
    finish_combat(&mut g, first);
    assert_eq!(life(&g)[1], 36);
}

#[test]
fn the_same_card_sneaked_in_again_is_a_new_attacker() {
    // Seat 1's attacker is swapped for Splinter, Splinter for Foot Ninjas, then Splinter comes back in
    // for the one attacking seat 2: it attacks seat 2 only.
    let (mut g, c) = three_way();
    let splinter = hand(&mut g, 0, "Splinter, Hamato Yoshi"); // 1/3 menace
    let foot = hand(&mut g, 0, "Foot Ninjas"); // 5/5, 6/6 with Splinter
    attack(&mut g, &[(c[0], 1), (c[1], 2), (c[2], 3)], &[]);
    sneak(&mut g, splinter, c[0]);
    sneak(&mut g, foot, splinter);
    assert_eq!(zone(&g, splinter), Zone::Hand);
    sneak(&mut g, splinter, c[1]);
    assert_eq!((g.defending_player(foot), g.defending_player(splinter)), (1, 2));
    assert_eq!(g.combat.as_ref().unwrap().attackers.len(), 3);
    finish_combat(&mut g, first);
    assert_eq!(life(&g)[1..], [34, 39, 39]);
}

#[test]
fn a_copy_of_the_spell_enters_tapped_and_attacking_too() {
    // CR 707.10: the copy's sneak cost was paid too (f3's ruling).
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let bear = ready(&mut g, 0, "Runeclaw Bear");
        let engine = ready(&mut g, 0, "Lithoform Engine");
        let kunoichi = hand(&mut g, 0, "Turncoat Kunoichi"); // 3/2
        let a = ready(&mut g, q, "Colossal Dreadmaw");
        let b = ready(&mut g, q, "Serra Angel");
        attack(&mut g, &[(bear, q)], &[]);
        act(&mut g, Action::CastWith(kunoichi, bear));
        // {4}, {T}: Copy target permanent spell you control.
        act(&mut g, Action::Activate(engine, 2));
        let mut want = vec![a, b];
        run(&mut g, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(obj(kunoichi))) {
                return Action::Target(obj(kunoichi));
            }
            match want.iter().position(|&x| l.contains(&Action::Target(obj(x)))) {
                Some(i) => Action::Target(obj(want.remove(i))),
                None => l[0],
            }
        });
        let both = named(&g, 0, "Turncoat Kunoichi");
        assert_eq!(both.len(), 2);
        for &x in &both {
            assert!(g.obj(x).tapped && attacking(&g, x));
            assert_eq!(g.defending_player(x), q, "the player the bear was attacking");
            g.objects[x.0 as usize].damage = 5; // both die now
        }
        act(&mut g, Action::PassPriority);
        assert!(named(&g, 0, "Turncoat Kunoichi").is_empty());
        assert_eq!(
            (zone(&g, a), zone(&g, b)),
            (Zone::Exile, Zone::Exile),
            "both paid: for good"
        );
    }
}

#[test]
fn a_commander_can_be_sneaked_in_from_the_command_zone() {
    // CR 118.9, 903.8 (f3's ruling).
    let mut g = game2();
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let boss = g.add_card(0, cid("Splinter, Hamato Yoshi"), Zone::Command);
    g.objects[boss.0 as usize].command_zone_casts = 1;
    attack(&mut g, &[(bear, 1)], &[]);
    let lands = untapped_lands(&g, 0);
    sneak(&mut g, boss, bear);
    assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
    assert_eq!(untapped_lands(&g, 0), lands - 3, "{{B}} and {{2}} of tax");
    assert!(g.obj(boss).tapped && attacking(&g, boss));
    let theirs = g.add_card(1, cid("Splinter, Hamato Yoshi"), Zone::Command);
    assert!(!can(&g, Action::CastWith(theirs, boss)), "not another player's");
}

#[test]
fn an_untapped_attacker_can_tap_for_mana_and_then_go_back() {
    // CR 601.2g-h: mana abilities come before the costs are paid.
    let mut g = game_with(2, 0);
    let elder = ready(&mut g, 0, "Faeburrow Elder"); // vigilance, taps for its colors
    let leo = hand(&mut g, 0, "Leonardo, Cutting Edge"); // sneak {W}
    let oroku = hand(&mut g, 0, "Oroku Saki, Shredder Rising"); // sneak {1}{B}
    attack(&mut g, &[(elder, 1)], &[]);
    assert!(!can(&g, Action::CastWith(oroku, elder)));
    sneak(&mut g, leo, elder);
    assert_eq!(zone(&g, elder), Zone::Hand);
    assert!(attacking(&g, leo));
}

#[test]
fn the_usual_locks_stop_a_sneak_cast() {
    for (lock, blocked) in [("Rule of Law", true), ("Grafdigger's Cage", false)] {
        let mut g = game2();
        let bear = ready(&mut g, 0, "Runeclaw Bear");
        let ninja = hand(&mut g, 0, "Foot Ninjas");
        let elf = hand(&mut g, 0, "Llanowar Elves");
        put(&mut g, 1, lock);
        cast_with(&mut g, elf, first);
        attack(&mut g, &[(bear, 1)], &[]);
        assert_eq!(can(&g, Action::CastWith(ninja, bear)), !blocked, "{lock}");
    }
}

#[test]
fn defiler_of_vigor_does_not_sell_the_sneak_cost() {
    let mut g = game2();
    put(&mut g, 0, "Defiler of Vigor");
    let mikey = hand(&mut g, 0, "Michelangelo, Improviser");
    assert!(can(&g, Action::Cast(mikey)));
    assert!(!can(&g, Action::CastAlternative(mikey)));
}

#[test]
fn existing_cards_are_unchanged() {
    // No other card carries a lane J piece, so nothing opens the lane's gate.
    let s = set("CMD").unwrap();
    for (i, d) in s.defs.iter().enumerate() {
        if bolt_cards::scripts::W3_C_J_SCRIPTED.contains(&d.name.as_str()) {
            continue;
        }
        assert_eq!(d.zones.w3c_j, bolt_core::W3cJExt::default(), "{i} {}", d.name);
        let text = format!("{d:?}");
        assert!(
            !text.contains("LaneW3cJ") && !text.contains("W3cJSneakPaid"),
            "{}",
            d.name
        );
    }
    // The Techniques that were there before cast as they did.
    let mut g = game2();
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let tech = hand(&mut g, 0, "New Generation's Technique");
    attack(&mut g, &[(elf, 1)], &[]);
    act(&mut g, Action::CastWith(tech, elf));
    settle(&mut g);
    assert_eq!((zone(&g, tech), zone(&g, elf)), (Zone::Graveyard, Zone::Hand));
    assert!(!g.w3cj.on && g.w3cj.casts.is_empty() && g.w3cj.casting.is_none());
}

// ---------------------------------------------------------------- the cards

#[test]
fn donatellos_technique_draws_two() {
    let mut g = game2();
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let (a, b) = (
        hand(&mut g, 0, "Donatello's Technique"),
        hand(&mut g, 0, "Donatello's Technique"),
    );
    let (h, lands) = (hand_len(&g, 0), untapped_lands(&g, 0));
    cast_with(&mut g, a, first);
    assert_eq!((hand_len(&g, 0), untapped_lands(&g, 0)), (h + 1, lands - 3));
    attack(&mut g, &[(elf, 1)], &[]);
    sneak(&mut g, b, elf);
    assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
    assert_eq!(
        (hand_len(&g, 0), untapped_lands(&g, 0)),
        (h + 3, lands - 4),
        "{{U}}; two cards and the elf"
    );
}

#[test]
fn jennikas_technique_hits_each_creature() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let elf = ready(&mut g, 0, "Llanowar Elves");
        let mine = ready(&mut g, 0, "Bear Cub");
        let theirs: Vec<ObjId> = (1..seats).map(|q| ready(&mut g, q, "Runeclaw Bear")).collect();
        let big = ready(&mut g, seats - 1, "Colossal Dreadmaw");
        let tech = hand(&mut g, 0, "Jennika's Technique");
        attack(&mut g, &[(elf, 1)], &[]);
        let lands = untapped_lands(&g, 0);
        sneak(&mut g, tech, elf);
        assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
        assert_eq!(untapped_lands(&g, 0), lands - 1);
        assert_eq!(zone(&g, elf), Zone::Hand);
        assert_eq!(zone(&g, mine), Zone::Graveyard);
        assert!(theirs.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
        assert_eq!((zone(&g, big), g.obj(big).damage), (Zone::Battlefield, 2));
    }
}

#[test]
fn karais_technique_chooses_one_or_both() {
    for m in 0..3u8 {
        let mut g = game2();
        let elf = ready(&mut g, 0, "Llanowar Elves");
        let mine = ready(&mut g, 0, "Bear Cub");
        let theirs = ready(&mut g, 1, "Runeclaw Bear");
        let tech = hand(&mut g, 0, "Karai's Technique");
        attack(&mut g, &[(elf, 1)], &[]);
        act(&mut g, Action::CastWith(tech, elf));
        // The new decision: legal_actions, then act.
        assert!(matches!(g.decision, Some(Decision::W3cJCastAs { card, .. }) if card == tech));
        assert_eq!(g.legal_actions(), vec![mode(0), mode(1), mode(2)]);
        assert_eq!(zone(&g, elf), Zone::Battlefield, "nothing paid yet");
        act(&mut g, mode(m));
        let mut n = 0;
        run(&mut g, |g| {
            // Targets come before costs: the attacker is still there to be chosen.
            assert!(can(g, Action::Target(obj(elf))));
            n += 1;
            let shrink = m == 1 || n == 2;
            Action::Target(obj(if shrink { theirs } else { mine }))
        });
        assert_eq!(n, if m == 2 { 2 } else { 1 });
        assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
        assert_eq!(g.power(mine), if m == 1 { 2 } else { 5 });
        assert_eq!(
            zone(&g, theirs),
            if m == 0 {
                Zone::Battlefield
            } else {
                Zone::Graveyard
            }
        );
        assert_eq!(zone(&g, elf), Zone::Hand);
    }
}

#[test]
fn karais_technique_can_name_the_same_creature_twice_and_its_mana_cost() {
    let mut g = game2();
    let mine = ready(&mut g, 0, "Bear Cub");
    let tech = hand(&mut g, 0, "Karai's Technique");
    let lands = untapped_lands(&g, 0);
    act(&mut g, Action::CastModal(tech, 2));
    run(&mut g, |_| Action::Target(obj(mine)));
    assert_eq!((g.power(mine), g.toughness(mine)), (2, 2));
    assert_eq!(untapped_lands(&g, 0), lands - 3);
    assert_eq!(life(&g), [40, 40]);
}

/// Player 0's library from the top: these, then Plains.
fn stack_library(g: &mut Game, names: &[&str]) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = names
        .iter()
        .rev()
        .map(|n| g.add_card(0, cid(n), Zone::Library))
        .collect();
    v.reverse();
    v
}

#[test]
fn michelangelos_technique_puts_two_creatures_of_total_mana_value_six() {
    let mut g = game2();
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let tech = hand(&mut g, 0, "Michelangelo's Technique");
    let top = stack_library(
        &mut g,
        &[
            "Runeclaw Bear",
            "Serra Angel",
            "Sol Ring",
            "Colossal Dreadmaw",
            "Bear Cub",
            "Plains",
            "Plains",
            "Plains",
            "Memnite",
        ],
    );
    let size = g.players[0].library.len();
    attack(&mut g, &[(elf, 1)], &[]);
    act(&mut g, Action::CastWith(tech, elf));
    while g.decision.is_none() {
        act(&mut g, Action::PassPriority);
    }
    let picks = |v: &[ObjId]| {
        let mut l: Vec<Action> = v.iter().copied().map(Action::Pick).collect();
        l.push(Action::No);
        l
    };
    assert!(matches!(g.decision, Some(Decision::W3cJPick { .. })));
    assert_eq!(
        g.legal_actions(),
        picks(&[top[0], top[1], top[3], top[4]]),
        "the ninth card isn't seen"
    );
    act(&mut g, Action::Pick(top[0]));
    // 4 left: the other bear, not the Angel (5) or the Dreadmaw (6).
    assert_eq!(g.legal_actions(), picks(&[top[4]]));
    act(&mut g, Action::Pick(top[4]));
    settle(&mut g);
    assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
    assert_eq!(
        (zone(&g, top[0]), zone(&g, top[4])),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert!(!g.obj(top[0]).tapped && !attacking(&g, top[0]));
    let lib = &g.players[0].library;
    assert_eq!((lib.len(), *lib.last().unwrap()), (size - 2, top[8]));
    for x in [top[1], top[2], top[3], top[5], top[6], top[7]] {
        assert!(lib[..6].contains(&x), "on the bottom");
    }
}

#[test]
fn michelangelos_technique_may_take_none() {
    let mut g = game2();
    let tech = hand(&mut g, 0, "Michelangelo's Technique");
    let top = stack_library(&mut g, &["Runeclaw Bear", "Bear Cub"]);
    let size = g.players[0].library.len();
    cast_with(&mut g, tech, no_or_first);
    assert_eq!(g.players[0].library.len(), size);
    assert!(g.players[0].library[..8].contains(&top[0]) && g.players[0].library[..8].contains(&top[1]));
}

#[test]
fn raphaels_technique_asks_each_player_in_turn_order() {
    let mut g = multi(4);
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let tech = hand(&mut g, 0, "Raphael's Technique");
    for q in 1..4 {
        for _ in 0..3 {
            hand(&mut g, q, "Plains");
        }
    }
    let h: Vec<usize> = (0..4).map(|q| hand_len(&g, q)).collect();
    attack(&mut g, &[(elf, 2)], &[]);
    act(&mut g, Action::CastWith(tech, elf));
    let mut asked = Vec::new();
    run(&mut g, |g| {
        assert!(matches!(
            g.decision,
            Some(Decision::W3cJDiscardHandDraw { n: 7, .. })
        ));
        assert_eq!(g.legal_actions(), vec![Action::Yes, Action::No]);
        let Pending::Decide(q) = g.pending else {
            panic!("{:?}", g.pending)
        };
        // Nobody has discarded yet: all of them decide first.
        assert!((1..4).all(|x| hand_len(g, x) == h[x] && g.players[x].graveyard.is_empty()));
        asked.push(q);
        if q % 2 == 0 {
            Action::Yes
        } else {
            Action::No
        }
    });
    assert_eq!(asked, [0, 1, 2, 3]);
    assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
    assert_eq!(
        (0..4).map(|q| hand_len(&g, q)).collect::<Vec<_>>(),
        [7, h[1], 7, h[3]]
    );
    assert_eq!(
        zone(&g, elf),
        Zone::Graveyard,
        "discarded with the hand it went back to"
    );
    assert_eq!(g.players[2].graveyard.len(), h[2]);
}

#[test]
fn raphaels_technique_is_offered_with_an_empty_hand() {
    let mut g = game2();
    let tech = hand(&mut g, 0, "Raphael's Technique");
    cast_with(&mut g, tech, yes_or_first);
    assert_eq!((hand_len(&g, 0), hand_len(&g, 1)), (7, 7));
    assert_eq!(life(&g), [40, 40]);
}

#[test]
fn shredders_technique_costs_life_only_for_an_enchantment() {
    for (name, lost) in [("Runeclaw Bear", 0), ("Glorious Anthem", 2)] {
        let mut g = game2();
        let theirs = put(&mut g, 1, name);
        let tech = hand(&mut g, 0, "Shredder's Technique");
        cast_with(&mut g, tech, pick(vec![obj(theirs)]));
        assert_eq!(zone(&g, theirs), Zone::Graveyard);
        assert_eq!(life(&g), [40 - lost, 40], "{name}");
        let elf = ready(&mut g, 0, "Llanowar Elves");
        let again = put(&mut g, 1, name);
        let tech = hand(&mut g, 0, "Shredder's Technique");
        attack(&mut g, &[(elf, 1)], &[]);
        sneak_with(&mut g, tech, elf, pick(vec![obj(again)]));
        assert_eq!((zone(&g, again), zone(&g, elf)), (Zone::Graveyard, Zone::Hand));
        assert_eq!(life(&g), [40 - 2 * lost, 40], "{name}, sneaked");
    }
}

#[test]
fn shredders_technique_can_target_the_attacker_it_returns() {
    // It's the only target: chosen first, then returned, so the spell does nothing.
    let mut g = game2();
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let tech = hand(&mut g, 0, "Shredder's Technique");
    attack(&mut g, &[(elf, 1)], &[]);
    sneak_with(&mut g, tech, elf, pick(vec![obj(elf)]));
    assert_eq!((zone(&g, elf), zone(&g, tech)), (Zone::Hand, Zone::Graveyard));
}

#[test]
fn donatello_copies_an_artifact() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let elf = ready(&mut g, 0, "Llanowar Elves");
        let ring = put(&mut g, 0, "Sol Ring");
        let other = put(&mut g, q, "Sol Ring");
        let don = hand(&mut g, 0, "Donatello, Gadget Master");
        attack(&mut g, &[(elf, q)], &[]);
        sneak(&mut g, don, elf);
        assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
        finish_combat(&mut g, |g| {
            assert!(!object_targets(g).contains(&other), "an artifact you control");
            pick(vec![obj(ring)])(g)
        });
        assert_eq!(life(&g)[q], 37);
        assert_eq!(tokens(&g, 0, "Sol Ring").len(), 1);
    }
}

#[test]
fn elektra_destroys_a_small_creature() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let elf = ready(&mut g, 0, "Llanowar Elves");
        let small = ready(&mut g, q, "Runeclaw Bear");
        let big = ready(&mut g, q, "Serra Angel");
        let elektra = hand(&mut g, 0, "Elektra, Daughter of the Hand");
        attack(&mut g, &[(elf, q)], &[]);
        sneak_with(&mut g, elektra, elf, |g| {
            let t = object_targets(g);
            assert!(t.contains(&small) && !t.contains(&big) && !t.contains(&elektra));
            Action::Target(obj(small))
        });
        assert_eq!(
            (zone(&g, small), zone(&g, big)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
        finish_combat(&mut g, first);
        assert_eq!(life(&g)[q], 37);
    }
}

#[test]
fn foot_ninjas_gain_three_life() {
    // The mana-cost cast is checked in
    // `cast_for_its_mana_cost_it_enters_untapped_and_not_attacking`.
    let mut g = game2();
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let foot = hand(&mut g, 0, "Foot Ninjas");
    attack(&mut g, &[(elf, 1)], &[]);
    act(&mut g, Action::CastWith(foot, elf));
    assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
    settle(&mut g);
    assert_eq!(life(&g)[0], 43);
}

#[test]
fn karai_returns_a_creature_card_to_hand_or_battlefield() {
    for seats in [2, 4] {
        let q = seats / 2;
        let mut g = multi(seats);
        let elf = ready(&mut g, 0, "Llanowar Elves");
        let dead = graveyard(&mut g, 0, "Serra Angel");
        let theirs = graveyard(&mut g, q, "Serra Angel");
        let karai = hand(&mut g, 0, "Karai, Future of the Foot");
        attack(&mut g, &[(elf, q)], &[]);
        sneak(&mut g, karai, elf);
        assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
        let target = |g: &Game| {
            assert!(!object_targets(g).contains(&theirs), "your graveyard");
            pick(vec![obj(dead)])(g)
        };
        finish_combat(&mut g, target);
        assert_eq!(
            zone(&g, dead),
            Zone::Battlefield,
            "her sneak cost was paid this turn"
        );
        assert!(!g.obj(dead).tapped);
        // On a later turn: to hand.
        let turn = 3 + seats as u32;
        turn_of(&mut g, turn, 0);
        let dead = graveyard(&mut g, 0, "Runeclaw Bear");
        attack(&mut g, &[(karai, q)], &[]);
        finish_combat(&mut g, pick(vec![obj(dead)]));
        assert_eq!(zone(&g, dead), Zone::Hand, "not this turn");
    }
}

#[test]
fn karai_cast_for_her_mana_cost_returns_to_hand() {
    let mut g = game2();
    let karai = ready(&mut g, 0, "Karai, Future of the Foot");
    let dead = graveyard(&mut g, 0, "Serra Angel");
    attack(&mut g, &[(karai, 1)], &[]);
    finish_combat(&mut g, pick(vec![obj(dead)]));
    assert_eq!(zone(&g, dead), Zone::Hand);
    assert_eq!(life(&g), [40, 37]);
}

#[test]
fn leonardo_big_brother_counts_other_creatures() {
    let mut g = game2();
    let leo = hand(&mut g, 0, "Leonardo, Big Brother"); // 1/3
    assert_eq!(g.power(leo), 1);
    let elf = ready(&mut g, 0, "Llanowar Elves");
    ready(&mut g, 0, "Bear Cub");
    ready(&mut g, 0, "Memnite");
    ready(&mut g, 1, "Runeclaw Bear");
    attack(&mut g, &[(elf, 1)], &[]);
    sneak(&mut g, leo, elf);
    assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
    assert_eq!((g.power(leo), g.toughness(leo)), (3, 3));
    finish_combat(&mut g, first);
    assert_eq!(life(&g)[1], 37);
    let mut g = game2();
    let alone = ready(&mut g, 0, "Leonardo, Big Brother");
    assert_eq!((g.power(alone), g.toughness(alone)), (1, 3));
}

#[test]
fn leonardo_cutting_edge_grows_as_he_lifelinks() {
    let mut g = game2();
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let leo = hand(&mut g, 0, "Leonardo, Cutting Edge");
    attack(&mut g, &[(elf, 1)], &[]);
    sneak(&mut g, leo, elf);
    assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
    finish_combat(&mut g, first);
    assert_eq!((life(&g)[0], life(&g)[1]), (41, 39));
    assert_eq!((g.obj(leo).counters, g.power(leo)), (1, 2));
}

#[test]
fn leonardo_leader_in_blue_pumps_only_if_sneaked() {
    let mut g = game2();
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let theirs = ready(&mut g, 1, "Bear Cub");
    let leo = hand(&mut g, 0, "Leonardo, Leader in Blue");
    let plain = hand(&mut g, 0, "Leonardo, Leader in Blue");
    act(&mut g, Action::Cast(plain));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(zone(&g, plain), Zone::Battlefield);
    assert!(g.items.is_empty() && g.triggered.is_empty(), "it doesn't trigger");
    assert_eq!(g.power(bear), 2);
    g.objects[plain.0 as usize].damage = 1; // out of the way of the legend rule
    attack(&mut g, &[(bear, 1), (elf, 1)], &[]);
    sneak(&mut g, leo, elf);
    assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
    assert_eq!((g.power(bear), g.power(leo), g.power(theirs)), (4, 4, 2));
    finish_combat(&mut g, first);
    assert_eq!(life(&g)[1], 32);
}

#[test]
fn leonardo_leader_in_blue_blinked_in_response_was_still_sneaked() {
    // His sneak cost is paid from the Plains first, so five of them would leave no {W} for later.
    let mut g = game_with(2, 8);
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let leo = hand(&mut g, 0, "Leonardo, Leader in Blue");
    let blink = hand(&mut g, 0, "Cloudshift");
    attack(&mut g, &[(bear, 1), (elf, 1)], &[]);
    act(&mut g, Action::CastWith(leo, elf));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert_eq!(g.items.len(), 1, "his trigger");
    act(&mut g, Action::Cast(blink));
    run(&mut g, pick(vec![obj(leo)]));
    assert_eq!(
        g.power(bear),
        4,
        "the first Leonardo's trigger; the second one's doesn't trigger"
    );
    assert!(!attacking(&g, leo) && !g.obj(leo).tapped, "a new object");
}

#[test]
fn sewer_samurai_casts_small_creatures_from_the_graveyard() {
    let mut g = game2();
    let leo = ready(&mut g, 0, "Leonardo, Sewer Samurai");
    let lions = graveyard(&mut g, 0, "Savannah Lions"); // 2/1
    let bear = graveyard(&mut g, 0, "Runeclaw Bear"); // 2/2
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let theirs = graveyard(&mut g, 1, "Savannah Lions");
    let small = |c| Action::CastFromGraveyardAs(c, 13);
    assert!(can(&g, small(lions)));
    assert!(!can(&g, small(bear)) && !can(&g, small(ring)) && !can(&g, small(theirs)));
    let lands = untapped_lands(&g, 0);
    act(&mut g, small(lions));
    settle(&mut g);
    assert_eq!(zone(&g, lions), Zone::Battlefield);
    assert!(g.obj(lions).finality && !g.obj(lions).tapped);
    assert_eq!((untapped_lands(&g, 0), life(&g)[0]), (lands - 1, 40));
    // It would die: exiled instead.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![obj(lions)]));
    assert_eq!(zone(&g, lions), Zone::Exile);
    // Only at a creature's timing, and only during your turn.
    let again = graveyard(&mut g, 0, "Savannah Lions");
    attack(&mut g, &[(leo, 1)], &[]);
    assert!(!can(&g, small(again)));
    finish_combat(&mut g, first);
    assert_eq!(life(&g)[1], 34, "double strike");
    assert!(can(&g, small(again)));
    turn_of(&mut g, 4, 1);
    act(&mut g, Action::PassPriority);
    assert!(!can(&g, small(again)), "not your turn");
}

#[test]
fn sewer_samurai_countered_spell_keeps_no_finality() {
    let mut g = game2();
    ready(&mut g, 0, "Leonardo, Sewer Samurai");
    let lions = graveyard(&mut g, 0, "Savannah Lions");
    let no = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::CastFromGraveyardAs(lions, 13));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(no));
    run(&mut g, pick(vec![obj(lions)]));
    assert_eq!(zone(&g, lions), Zone::Graveyard);
    assert!(!g.obj(lions).enters_with_finality);
}

#[test]
fn sewer_samurai_asks_for_x_and_the_kicker() {
    let mut g = game2();
    ready(&mut g, 0, "Leonardo, Sewer Samurai");
    let walker = graveyard(&mut g, 0, "Hangarback Walker"); // {X}{X}, 0/0
    let goblin = graveyard(&mut g, 0, "Goblin Bushwhacker"); // {R}, kicker {R}
    act(&mut g, Action::CastFromGraveyardAs(walker, 13));
    assert_eq!(
        g.legal_actions(),
        (0..=12).map(mode).collect::<Vec<_>>(),
        "25 lands: X up to 12"
    );
    act(&mut g, mode(3));
    settle(&mut g);
    assert_eq!((g.obj(walker).counters, g.obj(walker).finality), (3, true));
    act(&mut g, Action::CastFromGraveyardAs(goblin, 13));
    assert_eq!(g.legal_actions(), vec![mode(0), mode(1)]);
    act(&mut g, mode(1));
    settle(&mut g);
    assert!(g.obj(goblin).kicked && g.obj(goblin).finality);
}

#[test]
fn sewer_samurai_sneaks_from_the_graveyard_too() {
    // Splinter (1/3) has sneak of his own, and Samurai lets him be cast from the graveyard.
    let mut g = game2();
    ready(&mut g, 0, "Leonardo, Sewer Samurai");
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let splinter = graveyard(&mut g, 0, "Splinter, Hamato Yoshi");
    let foot = graveyard(&mut g, 0, "Foot Ninjas"); // 5/5
    attack(&mut g, &[(elf, 1)], &[]);
    assert!(!can(&g, Action::CastWith(foot, elf)));
    sneak(&mut g, splinter, elf);
    assert!(g.obj(splinter).finality && g.obj(splinter).tapped && attacking(&g, splinter));
}

#[test]
fn michelangelo_puts_a_creature_and_or_a_land_in() {
    for (seats, q) in [(2, 1), (4, 2)] {
        for (creature, land) in [(true, true), (true, false), (false, true), (false, false)] {
            let mut g = multi(seats);
            let elf = ready(&mut g, 0, "Llanowar Elves");
            let mikey = hand(&mut g, 0, "Michelangelo, Improviser");
            let maw = hand(&mut g, 0, "Colossal Dreadmaw");
            let forest = hand(&mut g, 0, "Forest");
            let ring = hand(&mut g, 0, "Sol Ring");
            attack(&mut g, &[(elf, q)], &[]);
            sneak(&mut g, mikey, elf);
            assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
            let mut asked = 0;
            finish_combat(&mut g, |g| {
                asked += 1;
                let l = g.legal_actions();
                assert!(matches!(g.decision, Some(Decision::W3cJPick { .. })));
                assert!(l.contains(&Action::No) && !l.contains(&Action::Pick(ring)));
                assert_eq!(zone(g, maw), Zone::Hand, "both go in together");
                let (yes, card) = if asked == 1 {
                    (creature, maw)
                } else {
                    (land, forest)
                };
                assert!(l.contains(&Action::Pick(card)));
                if yes {
                    Action::Pick(card)
                } else {
                    Action::No
                }
            });
            assert_eq!(asked, 2);
            let at = |yes| if yes { Zone::Battlefield } else { Zone::Hand };
            assert_eq!((zone(&g, maw), zone(&g, forest)), (at(creature), at(land)));
            assert_eq!(life(&g)[q], 36);
        }
    }
}

#[test]
fn michelangelo_can_put_two_lands_in_if_one_is_a_creature() {
    let mut g = game2();
    let mikey = ready(&mut g, 0, "Michelangelo, Improviser");
    let arbor = hand(&mut g, 0, "Dryad Arbor");
    let forest = hand(&mut g, 0, "Forest");
    attack(&mut g, &[(mikey, 1)], &[]);
    finish_combat(&mut g, pick_cards(vec![arbor, forest]));
    assert_eq!(
        (zone(&g, arbor), zone(&g, forest)),
        (Zone::Battlefield, Zone::Battlefield)
    );
}

fn pick_cards(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&c| Action::Pick(c))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// Ninja Teen for player 0 at `level`.
fn ninja_teen(g: &mut Game, level: u8) -> ObjId {
    let teen = put(g, 0, "Ninja Teen");
    for n in 1..level {
        act(g, Action::Activate(teen, n as usize - 1));
        settle(g);
    }
    assert_eq!(g.class_level(teen), level);
    teen
}

#[test]
fn ninja_teen_drains_as_your_creatures_leave() {
    let mut g = multi(4);
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let theirs = ready(&mut g, 2, "Bear Cub");
    let (a, b) = (
        hand(&mut g, 0, "Lightning Bolt"),
        hand(&mut g, 0, "Lightning Bolt"),
    );
    ninja_teen(&mut g, 1);
    cast_with(&mut g, a, pick(vec![obj(theirs)]));
    assert_eq!(life(&g), [40; 4], "not yours");
    cast_with(&mut g, b, pick(vec![obj(elf)]));
    assert_eq!(life(&g), [40, 39, 39, 39]);
    assert_eq!(g.power(theirs), 2);
}

#[test]
fn ninja_teen_level_two_pumps_your_creatures() {
    let mut g = game2();
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let theirs = ready(&mut g, 1, "Bear Cub");
    let dead = graveyard(&mut g, 0, "Serra Angel");
    let teen = ninja_teen(&mut g, 1);
    assert_eq!(g.power(elf), 1);
    assert!(!can(&g, Action::Activate(teen, 1)), "one level at a time");
    act(&mut g, Action::Activate(teen, 0));
    settle(&mut g);
    assert_eq!((g.power(elf), g.toughness(elf), g.power(theirs)), (2, 1, 2));
    assert!(g.keywords(elf).has(Keywords::MENACE) && !g.keywords(theirs).has(Keywords::MENACE));
    attack(&mut g, &[(elf, 1)], &[]);
    assert!(!can(&g, Action::CastWith(dead, elf)), "not level 3 yet");
}

#[test]
fn ninja_teen_level_three_sneaks_creatures_out_of_the_graveyard() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let elf = ready(&mut g, 0, "Llanowar Elves");
        let angel = graveyard(&mut g, 0, "Serra Angel"); // 4/4, 5/4 with level 2
        let ring = graveyard(&mut g, 0, "Sol Ring");
        let theirs = graveyard(&mut g, q, "Serra Angel");
        let in_hand = hand(&mut g, 0, "Serra Angel");
        ninja_teen(&mut g, 3);
        assert!(!can(&g, Action::Cast(angel)));
        attack(&mut g, &[(elf, q)], &[]);
        for no in [ring, theirs, in_hand] {
            assert!(!can(&g, Action::CastWith(no, elf)));
        }
        let lands = untapped_lands(&g, 0);
        sneak(&mut g, angel, elf);
        assert_eq!(untapped_lands(&g, 0), lands - 4, "{{3}}{{B}}");
        assert!(g.obj(angel).tapped && attacking(&g, angel) && !g.obj(angel).finality);
        assert_eq!(life(&g)[q], 39, "the elf left");
        finish_combat(&mut g, first);
        assert_eq!(life(&g)[q], 34);
        // No life is paid for a sneak cost another card gives, either.
        assert_eq!(life(&g)[0], 40);
    }
}

#[test]
fn ninja_teen_offers_a_cards_own_sneak_cost_too() {
    let mut g = game2();
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let splinter = graveyard(&mut g, 0, "Splinter, Hamato Yoshi"); // sneak {B}
    ninja_teen(&mut g, 3);
    attack(&mut g, &[(elf, 1)], &[]);
    let lands = untapped_lands(&g, 0);
    act(&mut g, Action::CastWith(splinter, elf));
    assert_eq!(g.legal_actions(), vec![mode(0), mode(1)], "{{3}}{{B}} or {{B}}");
    let Some(Decision::W3cJCastAs { ways, .. }) = g.decision.clone() else {
        panic!("{:?}", g.decision)
    };
    assert_eq!(
        ways.iter()
            .map(|w| w.sneak.unwrap().mana_value())
            .collect::<Vec<_>>(),
        [4, 1]
    );
    act(&mut g, mode(1));
    settle(&mut g);
    assert_eq!(untapped_lands(&g, 0), lands - 1);
    assert!(attacking(&g, splinter));
    assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
}

#[test]
fn a_granted_sneak_is_not_evoke_and_can_be_kicked() {
    let mut g = game_with(2, 8);
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let drifter = graveyard(&mut g, 0, "Mulldrifter"); // evoke {2}{U}
    let goblin = graveyard(&mut g, 0, "Goblin Bushwhacker"); // kicker {R}
    ninja_teen(&mut g, 3);
    attack(&mut g, &[(elf, 1), (bear, 1)], &[]);
    let h = hand_len(&g, 0);
    sneak(&mut g, drifter, elf);
    assert_eq!(zone(&g, drifter), Zone::Battlefield, "not sacrificed");
    assert_eq!(hand_len(&g, 0), h + 3, "the elf and two cards");
    let lands = untapped_lands(&g, 0);
    act(&mut g, Action::CastWith(goblin, bear));
    assert_eq!(g.legal_actions(), vec![mode(0), mode(1)]);
    act(&mut g, mode(1));
    settle(&mut g);
    assert_eq!(untapped_lands(&g, 0), lands - 5, "{{3}}{{B}} and {{R}}");
    assert!(g.obj(goblin).kicked && attacking(&g, goblin));
}

#[test]
fn grafdiggers_cage_stops_ninja_teen() {
    let mut g = game2();
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    ninja_teen(&mut g, 3);
    put(&mut g, 1, "Grafdigger's Cage");
    attack(&mut g, &[(elf, 1)], &[]);
    assert!(!can(&g, Action::CastWith(angel, elf)));
}

#[test]
fn oroku_saki_draws_and_loses_one() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let elf = ready(&mut g, 0, "Llanowar Elves");
        let saki = hand(&mut g, 0, "Oroku Saki, Shredder Rising");
        attack(&mut g, &[(elf, q)], &[]);
        sneak(&mut g, saki, elf);
        assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
        let cards = hand_len(&g, 0);
        finish_combat(&mut g, first);
        assert_eq!(life(&g)[q], 37);
        assert_eq!((life(&g)[0], hand_len(&g, 0)), (39, cards + 1));
    }
}

#[test]
fn raphael_gives_attackers_double_strike() {
    let mut g = game2();
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let home = ready(&mut g, 0, "Bear Cub");
    let raph = hand(&mut g, 0, "Raphael, the Nightwatcher"); // 2/3
    attack(&mut g, &[(elf, 1), (bear, 1)], &[]);
    sneak(&mut g, raph, elf);
    assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
    assert!(g.keywords(bear).has(Keywords::DOUBLE_STRIKE) && g.keywords(raph).has(Keywords::DOUBLE_STRIKE));
    assert!(!g.keywords(home).has(Keywords::DOUBLE_STRIKE));
    finish_combat(&mut g, first);
    assert_eq!(life(&g)[1], 32, "2 and 2, twice");
}

#[test]
fn shark_shredder_reanimates_from_that_players_graveyard_attacking_them() {
    for (seats, q) in [(2, 1), (4, 2)] {
        // A first striker still deals its damage in the regular step; so does a double striker, once.
        for (name, power) in [
            ("Runeclaw Bear", 2),
            ("Thalia, Guardian of Thraben", 2),
            ("Leonardo, Sewer Samurai", 3),
        ] {
            let mut g = multi(seats);
            let elf = ready(&mut g, 0, "Llanowar Elves");
            let dead = graveyard(&mut g, q, name);
            let mine = graveyard(&mut g, 0, "Serra Angel");
            let others: Vec<ObjId> = (1..seats)
                .filter(|&x| x != q)
                .map(|x| graveyard(&mut g, x, "Serra Angel"))
                .collect();
            let shark = hand(&mut g, 0, "Shark Shredder, Killer Clone");
            attack(&mut g, &[(elf, q)], &[]);
            sneak(&mut g, shark, elf);
            assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
            finish_combat(&mut g, |g| {
                let t = object_targets(g);
                assert!(
                    !t.contains(&mine) && others.iter().all(|x| !t.contains(x)),
                    "that player's"
                );
                pick(vec![obj(dead)])(g)
            });
            assert_eq!((zone(&g, dead), g.obj(dead).controller), (Zone::Battlefield, 0));
            assert!(g.obj(dead).tapped);
            assert_eq!(life(&g)[q], 40 - 4 - power, "{seats} seats, {name}");
        }
    }
}

#[test]
fn shark_shredder_may_choose_no_target() {
    let mut g = game2();
    let shark = ready(&mut g, 0, "Shark Shredder, Killer Clone");
    let dead = graveyard(&mut g, 1, "Runeclaw Bear");
    attack(&mut g, &[(shark, 1)], &[]);
    finish_combat(&mut g, |g| {
        let l = g.legal_actions();
        *l.iter()
            .find(|a| !matches!(a, Action::Target(_)))
            .expect("up to one")
    });
    assert_eq!(zone(&g, dead), Zone::Graveyard);
    assert_eq!(life(&g), [40, 36]);
}

#[test]
fn shark_shredder_in_the_regular_damage_step_is_too_late_for_its_creature() {
    // Raphael gives Shark Shredder double strike: the second trigger's creature attacks but deals none.
    let mut g = game2();
    let shark = ready(&mut g, 0, "Shark Shredder, Killer Clone");
    let raph = ready(&mut g, 0, "Raphael, the Nightwatcher");
    let a = graveyard(&mut g, 1, "Runeclaw Bear");
    let b = graveyard(&mut g, 1, "Bear Cub");
    attack(&mut g, &[(shark, 1)], &[]);
    finish_combat(&mut g, pick(vec![obj(a), obj(b)]));
    assert!(!g.obj(raph).tapped);
    assert_eq!((g.obj(a).controller, g.obj(b).controller), (0, 0));
    assert_eq!(
        life(&g)[1],
        40 - 4 - 4 - 2,
        "the shark twice, the first bear once"
    );
}

#[test]
fn shredder_unrelenting_gives_another_creature_deathtouch() {
    // Entering: `it_was_never_declared_as_an_attacker`. Attacking:
    let mut g = game2();
    let shredder = ready(&mut g, 0, "Shredder, Unrelenting");
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let theirs = ready(&mut g, 1, "Bear Cub");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(shredder));
    act(&mut g, Action::FinishAttacks);
    run(&mut g, |g| {
        assert_eq!(
            object_targets(g),
            [elf],
            "another creature you control, not {theirs:?}"
        );
        Action::Target(obj(elf))
    });
    assert!(g.keywords(elf).has(Keywords::DEATHTOUCH) && g.keywords(shredder).has(Keywords::DEATHTOUCH));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(elf).has(Keywords::DEATHTOUCH), "until end of turn");
}

#[test]
fn splinter_leads_other_ninjas() {
    let mut g = game2();
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let ninja = ready(&mut g, 0, "Oroku Saki, Shredder Rising"); // 3/1
    let theirs = ready(&mut g, 1, "Oroku Saki, Shredder Rising");
    let splinter = hand(&mut g, 0, "Splinter, Hamato Yoshi");
    attack(&mut g, &[(elf, 1)], &[]);
    sneak(&mut g, splinter, elf);
    assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
    assert!(g.keywords(splinter).has(Keywords::MENACE));
    assert_eq!(
        (
            g.power(splinter),
            g.power(ninja),
            g.toughness(ninja),
            g.power(theirs)
        ),
        (1, 4, 2, 3)
    );
}

#[test]
fn turncoat_kunoichi_exiles_until_she_leaves_or_for_good() {
    for sneaked in [false, true] {
        let mut g = multi(4);
        let elf = ready(&mut g, 0, "Llanowar Elves");
        let angel = ready(&mut g, 2, "Serra Angel");
        let fox = hand(&mut g, 0, "Turncoat Kunoichi");
        let murder = hand(&mut g, 0, "Murder");
        let choose = |g: &Game| {
            assert!(!object_targets(g).contains(&elf), "an opponent's");
            pick(vec![obj(angel)])(g)
        };
        if sneaked {
            attack(&mut g, &[(elf, 2)], &[]);
            sneak_with(&mut g, fox, elf, choose);
            assert_eq!(g.defending_player(fox), 2);
        } else {
            cast_with(&mut g, fox, choose);
        }
        assert_eq!(zone(&g, angel), Zone::Exile);
        assert_eq!(life(&g)[0], 40, "no life for the sneak cost");
        cast_with(&mut g, murder, pick(vec![obj(fox)]));
        assert_eq!(zone(&g, fox), Zone::Graveyard);
        assert_eq!(
            zone(&g, angel),
            if sneaked { Zone::Exile } else { Zone::Battlefield }
        );
    }
}

#[test]
fn turncoat_kunoichi_gone_before_her_trigger_resolves() {
    // Unsneaked: nothing is exiled (CR 610.3c). Sneaked: exiled all the same.
    for sneaked in [false, true] {
        let mut g = game2();
        let elf = ready(&mut g, 0, "Llanowar Elves");
        let angel = ready(&mut g, 1, "Serra Angel");
        let fox = hand(&mut g, 0, "Turncoat Kunoichi");
        let bounce = hand(&mut g, 0, "Unsummon");
        if sneaked {
            attack(&mut g, &[(elf, 1)], &[]);
            act(&mut g, Action::CastWith(fox, elf));
        } else {
            act(&mut g, Action::Cast(fox));
        }
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::PassPriority);
        act(&mut g, Action::Target(obj(angel)));
        act(&mut g, Action::Cast(bounce));
        run(&mut g, pick(vec![obj(fox)]));
        assert_eq!(zone(&g, fox), Zone::Hand);
        assert_eq!(
            zone(&g, angel),
            if sneaked { Zone::Exile } else { Zone::Battlefield }
        );
    }
}

#[test]
fn dark_leo_and_shredder_halve_life_with_five_ninjas() {
    for (seats, q) in [(2, 1), (4, 2)] {
        // With the token: four Ninjas, then five.
        for (others, left) in [(2, 39), (3, 19)] {
            let mut g = multi(seats);
            let elf = ready(&mut g, 0, "Llanowar Elves");
            for _ in 0..others {
                ready(&mut g, 0, "Foot Ninjas");
            }
            ready(&mut g, q, "Foot Ninjas"); // not yours: doesn't count
            let duo = hand(&mut g, 0, "Dark Leo & Shredder");
            attack(&mut g, &[(elf, q)], &[]);
            let lands = untapped_lands(&g, 0);
            sneak(&mut g, duo, elf);
            assert_eq!(untapped_lands(&g, 0), lands - 2, "{{W}}{{B}}");
            assert!(g.obj(duo).tapped && attacking(&g, duo));
            finish_combat(&mut g, first);
            let mut want = vec![40; seats];
            want[q] = left; // 39 loses 20: half, rounded up
            assert_eq!(life(&g), want, "{seats} seats, {others} other Ninjas");
            let made = tokens(&g, 0, "Ninja");
            assert_eq!(made.len(), 1);
            let t = made[0];
            assert_eq!((g.power(t), g.toughness(t)), (1, 1));
            assert_eq!(g.def_of(t).colors, [false, false, true, false, false]);
            assert!(!g.obj(t).tapped);
        }
    }
}

#[test]
fn dark_leo_and_shredder_give_attacking_ninjas_deathtouch() {
    let mut g = game2();
    let duo = ready(&mut g, 0, "Dark Leo & Shredder");
    let foot = ready(&mut g, 0, "Foot Ninjas");
    let shape = ready(&mut g, 0, "Universal Automaton"); // changeling
    let bear = ready(&mut g, 0, "Runeclaw Bear");
    let home = ready(&mut g, 0, "Foot Ninjas");
    let maw = ready(&mut g, 1, "Colossal Dreadmaw"); // 6/6
    let touch = |g: &Game, c| g.keywords(c).has(Keywords::DEATHTOUCH);
    assert!(!touch(&g, duo) && !touch(&g, foot));
    let all = [(duo, 1), (foot, 1), (shape, 1), (bear, 1)];
    attack(&mut g, &all, &[(maw, shape)]);
    assert!(touch(&g, duo) && touch(&g, foot) && touch(&g, shape));
    assert!(!touch(&g, bear), "not a Ninja");
    assert!(!touch(&g, home), "not attacking");
    finish_combat(&mut g, first);
    assert_eq!(zone(&g, maw), Zone::Graveyard, "1 damage from the Automaton");
    assert!(!touch(&g, foot), "combat is over");
}

#[test]
fn a_first_strike_blocker_brought_back_attacks_in_the_regular_step() {
    // It dealt first-strike damage as a blocker and died; Shark Shredder's trigger brings it back as a
    // new creature, which hasn't dealt damage (CR 400.7, 510.4).
    let mut g = game2();
    let shark = ready(&mut g, 0, "Shark Shredder, Killer Clone");
    let mine = ready(&mut g, 0, "Thalia, Guardian of Thraben"); // 2/1 first strike
    let theirs = ready(&mut g, 1, "Thalia, Guardian of Thraben");
    attack(&mut g, &[(shark, 1), (mine, 1)], &[(theirs, mine)]);
    finish_combat(&mut g, pick(vec![obj(theirs)]));
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    assert_eq!(
        (zone(&g, theirs), g.obj(theirs).controller),
        (Zone::Battlefield, 0)
    );
    assert_eq!(life(&g), [40, 34], "4 from the shark, then 2");
}

#[test]
fn a_sneaked_creature_that_enters_as_a_copy_is_tapped_and_attacking() {
    // Ninja Teen lets Auton Soldier be sneaked in; what it copies is chosen as it enters (lane C).
    for (seats, q) in [(2, 1), (4, 2)] {
        for copies in [true, false] {
            let mut g = multi(seats);
            let elf = ready(&mut g, 0, "Llanowar Elves");
            let angel = ready(&mut g, q, "Serra Angel"); // 4/4
            let auton = graveyard(&mut g, 0, "Auton Soldier");
            ninja_teen(&mut g, 3);
            attack(&mut g, &[(elf, q)], &[]);
            let mut asked = 0;
            sneak_with(&mut g, auton, elf, |g| {
                asked += 1;
                assert!(matches!(g.decision, Some(Decision::EnterAsCopy { card }) if card == auton));
                if copies {
                    Action::Pick(angel)
                } else {
                    Action::No
                }
            });
            assert_eq!(asked, 1);
            if copies {
                assert_eq!(g.def_of(auton).name, "Serra Angel");
                assert!(g.obj(auton).tapped && attacking(&g, auton));
                assert_eq!(g.defending_player(auton), q);
                finish_combat(&mut g, first);
                assert_eq!(life(&g)[q], 34, "1 as the elf left, then 5");
            } else {
                assert_eq!(zone(&g, auton), Zone::Graveyard, "0/0");
            }
        }
    }
}

const SPIRIT: &str = "Ninja Turtle Spirit";

#[test]
fn the_last_ronins_technique_makes_three_attackers_if_sneaked() {
    let mut g = game2();
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let tech = hand(&mut g, 0, "The Last Ronin's Technique");
    let plain = hand(&mut g, 0, "The Last Ronin's Technique");
    // For its mana cost: untapped, and not attacking.
    let lands = untapped_lands(&g, 0);
    cast_with(&mut g, plain, first);
    assert_eq!(untapped_lands(&g, 0), lands - 4, "{{3}}{{W}}");
    let old = tokens(&g, 0, SPIRIT);
    assert_eq!(old.len(), 3);
    for &t in &old {
        assert!(!g.obj(t).tapped);
        assert_eq!((g.power(t), g.toughness(t)), (1, 1));
        assert_eq!(g.def_of(t).colors, [true, false, false, false, false]);
    }
    attack(&mut g, &[(elf, 1)], &[]);
    let lands = untapped_lands(&g, 0);
    act(&mut g, Action::CastWith(tech, elf));
    run(&mut g, |g| panic!("one thing to attack: {:?}", g.decision));
    assert_eq!(untapped_lands(&g, 0), lands - 2, "{{1}}{{W}}");
    assert_eq!((zone(&g, elf), zone(&g, tech)), (Zone::Hand, Zone::Graveyard));
    let all = tokens(&g, 0, SPIRIT);
    assert_eq!(all.len(), 6);
    for &t in &all {
        let new = !old.contains(&t);
        assert_eq!((g.obj(t).tapped, attacking(&g, t)), (new, new));
    }
    finish_combat(&mut g, first);
    assert_eq!(life(&g), [40, 37]);
}

#[test]
fn the_last_ronins_technique_lets_you_choose_what_each_attacks() {
    // CR 508.4: not only what the returned creature was attacking.
    let mut g = multi(4);
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let w = ajani(&mut g, 3);
    let mine = ajani(&mut g, 0);
    let tech = hand(&mut g, 0, "The Last Ronin's Technique");
    attack(&mut g, &[(elf, 1)], &[]);
    let answers = [Action::ChoosePlayer(1), Action::Pick(w), Action::ChoosePlayer(2)];
    let mut asked = 0;
    act(&mut g, Action::CastWith(tech, elf));
    run(&mut g, |g| {
        assert_eq!(
            g.legal_actions(),
            [
                Action::ChoosePlayer(1),
                Action::ChoosePlayer(2),
                Action::ChoosePlayer(3),
                Action::Pick(w)
            ],
            "not your own {mine:?}"
        );
        assert!(tokens(g, 0, SPIRIT).iter().all(|&t| g.obj(t).tapped));
        asked += 1;
        answers[asked - 1]
    });
    assert_eq!(asked, 3);
    let made = tokens(&g, 0, SPIRIT);
    assert!(made.iter().all(|&t| attacking(&g, t)));
    let mut at: Vec<usize> = made.iter().map(|&t| g.defending_player(t)).collect();
    at.sort_unstable();
    assert_eq!(at, [1, 2, 3]);
    finish_combat(&mut g, first);
    assert_eq!(life(&g), [40, 39, 39, 40]);
    assert_eq!(g.obj(w).loyalty, 8);
}

#[test]
fn the_last_ronins_technique_can_attack_a_planeswalker_with_two_players() {
    let mut g = game2();
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let w = ajani(&mut g, 1);
    let tech = hand(&mut g, 0, "The Last Ronin's Technique");
    attack(&mut g, &[(elf, 1)], &[]);
    let mut asked = 0;
    act(&mut g, Action::CastWith(tech, elf));
    run(&mut g, |g| {
        assert_eq!(g.legal_actions(), [Action::ChoosePlayer(1), Action::Pick(w)]);
        asked += 1;
        if asked == 1 {
            Action::ChoosePlayer(1)
        } else {
            Action::Pick(w)
        }
    });
    assert_eq!(asked, 3);
    finish_combat(&mut g, first);
    assert_eq!(life(&g), [40, 39]);
    assert_eq!(g.obj(w).loyalty, 7);
}

#[test]
fn a_copy_of_the_last_ronins_technique_counts_as_sneaked() {
    let mut g = game2();
    let elf = ready(&mut g, 0, "Llanowar Elves");
    let engine = ready(&mut g, 0, "Lithoform Engine");
    let tech = hand(&mut g, 0, "The Last Ronin's Technique");
    attack(&mut g, &[(elf, 1)], &[]);
    act(&mut g, Action::CastWith(tech, elf));
    // {3}, {T}: Copy target instant or sorcery spell you control.
    act(&mut g, Action::Activate(engine, 1));
    run(&mut g, pick(vec![obj(tech)]));
    let made = tokens(&g, 0, SPIRIT);
    assert_eq!(made.len(), 6);
    assert!(made.iter().all(|&t| g.obj(t).tapped && attacking(&g, t)));
    finish_combat(&mut g, first);
    assert_eq!(life(&g), [40, 34]);
}
