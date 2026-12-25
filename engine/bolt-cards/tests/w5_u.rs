//! Cards push 5, lane U: the next most-used Commander cards (pool round 3), src/scripts/w5_u.rs. Helpers from handoff/push4/test_helpers.rs.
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

// ---- Helpers of this lane ----

const W: [bool; 5] = [true, false, false, false, false];
const U: [bool; 5] = [false, true, false, false, false];
const B: [bool; 5] = [false, false, true, false, false];
const R: [bool; 5] = [false, false, false, true, false];
const G: [bool; 5] = [false, false, false, false, true];

/// Kills `victim` with player 0's Murder, then resolves the whole stack.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(obj(victim)));
    run(g, f);
}

/// Player 0's Lightning Bolt at `t`, then resolves the whole stack.
fn bolt(g: &mut Game, t: Target, f: impl FnMut(&Game) -> Action) {
    let b = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(b));
    act(g, Action::Target(t));
    run(g, f);
}

/// Declares `attackers` at player `q` (or at the only defender), then resolves the triggers.
fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

/// Through combat damage to the second main phase, no blocks, triggers answered with the first choice.
fn finish_combat(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
}

/// Activates ability `n` of `id`, choosing the first permanent to tap for its cost.
fn activate_tapping(g: &mut Game, id: ObjId, n: usize) {
    let a = *g
        .legal_actions()
        .iter()
        .find(|a| matches!(a, Action::ActivateWith(x, m, _) if *x == id && *m == n))
        .expect("activatable");
    act(g, a);
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

// ---- The cards ----

#[test]
fn sokkas_charge_gives_allies_double_strike_and_lifelink_on_your_turn() {
    supported("Sokka's Charge");
    let mut g = game2();
    put(&mut g, 0, "Sokka's Charge");
    let ally = put(&mut g, 0, "Katara, Heroic Healer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let k = Keywords::DOUBLE_STRIKE.with(Keywords::LIFELINK);
    assert!(g.keywords(ally).has(k));
    assert!(!g.keywords(bears).has(Keywords::DOUBLE_STRIKE), "not an Ally");
    turn_of(&mut g, 4, 1);
    assert!(
        !g.keywords(ally).has(Keywords::DOUBLE_STRIKE),
        "only during your turn"
    );
}

#[test]
fn wild_guess_discards_then_draws_two() {
    supported("Wild Guess");
    let mut g = game2();
    let c = hand(&mut g, 0, "Wild Guess");
    let x = hand(&mut g, 0, "Grizzly Bears");
    let n = g.players[0].hand.len();
    act(&mut g, Action::CastWith(c, x));
    settle(&mut g);
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), n - 2 + 2);
}

#[test]
fn lullmage_mentor_taps_seven_merfolk_to_counter_and_makes_a_merfolk() {
    supported("Lullmage Mentor");
    let mut g = game2();
    let m = put(&mut g, 0, "Lullmage Mentor");
    let mut folk: Vec<ObjId> = (0..5).map(|_| put(&mut g, 0, "Merfolk Mistbinder")).collect();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::ActivateWith(x, 0, _) if *x == m)),
        "six Merfolk aren't seven"
    );
    folk.push(put(&mut g, 0, "Merfolk Mistbinder"));
    activate_tapping(&mut g, m, 0);
    run(&mut g, yes_or_first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "countered");
    assert_eq!(
        folk.iter().filter(|&&x| g.obj(x).tapped).count() + g.obj(m).tapped as usize,
        7
    );
    let t = tokens(&g, 0, "Merfolk");
    assert_eq!(t.len(), 1);
    assert_eq!(g.colors_of(t[0]), U);
}

#[test]
fn goblin_assault_team_leaves_a_counter_when_it_dies() {
    supported("Goblin Assault Team");
    let mut g = game2();
    let team = put(&mut g, 0, "Goblin Assault Team");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Colossal Dreadmaw");
    bolt(&mut g, obj(team), first);
    assert_eq!(g.obj(team).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).counters, 1, "the only creature you control");
}

#[test]
fn miasmic_mummy_makes_each_player_discard() {
    supported("Miasmic Mummy");
    let mut g = multi(4);
    for p in 0..4 {
        hand(&mut g, p, "Grizzly Bears");
    }
    let c = hand(&mut g, 0, "Miasmic Mummy");
    let before = hands(&g);
    cast_with(&mut g, c, first);
    let after = hands(&g);
    assert_eq!(after[0], before[0] - 2, "the Mummy and a discard");
    for p in 1..4 {
        assert_eq!(after[p], before[p] - 1, "seat {p}");
    }
}

#[test]
fn celestial_unicorn_grows_on_life_gain() {
    supported("Celestial Unicorn");
    let mut g = game2();
    let u = put(&mut g, 0, "Celestial Unicorn");
    put(&mut g, 0, "Soul Warden");
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(u).counters, 1);
}

#[test]
fn goblin_boom_keg_sacrifices_itself_on_upkeep_and_deals_three() {
    supported("Goblin Boom Keg");
    let mut g = game2();
    let keg = put(&mut g, 0, "Goblin Boom Keg");
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(keg).zone, Zone::Battlefield, "your upkeep only");
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.obj(keg).zone, Zone::Graveyard);
    act(&mut g, Action::Target(Target::Player(1)));
    settle(&mut g);
    assert_eq!(life(&g), [40, 37]);
}

#[test]
fn allied_teamwork_makes_an_ally_and_pumps_allies() {
    supported("Allied Teamwork");
    let mut g = game2();
    let katara = put(&mut g, 0, "Katara, Heroic Healer");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Allied Teamwork");
    cast_with(&mut g, c, first);
    let a = tokens(&g, 0, "Ally");
    assert_eq!(a.len(), 1);
    assert_eq!(g.colors_of(a[0]), W);
    assert_eq!((g.power(a[0]), g.toughness(a[0])), (2, 2));
    assert_eq!((g.power(katara), g.toughness(katara)), (3, 4));
    assert_eq!(g.power(bears), 2, "not an Ally");
}

#[test]
fn sneaking_guide_makes_a_small_creature_unblockable() {
    supported("Sneaking Guide");
    let mut g = game2();
    let guide = put(&mut g, 0, "Sneaking Guide");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let big = put(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::Activate(guide, 0));
    let offered = object_targets(&g);
    assert!(
        offered.contains(&bears) && !offered.contains(&big),
        "power 2 or less"
    );
    act(&mut g, Action::Target(obj(bears)));
    settle(&mut g);
    assert!(g.keywords(bears).has(Keywords::UNBLOCKABLE));
    assert!(g.obj(guide).tapped);
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(bears).has(Keywords::UNBLOCKABLE), "this turn");
}

#[test]
fn arcbound_crusher_grows_on_any_artifact_and_has_modular() {
    supported("Arcbound Crusher");
    let mut g = game2();
    let c = hand(&mut g, 0, "Arcbound Crusher");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(c).counters, 1, "modular 1");
    let o = hand(&mut g, 0, "Ornithopter");
    cast_with(&mut g, o, first);
    assert_eq!(g.obj(c).counters, 2, "another artifact");
    murder(&mut g, c, pick(vec![obj(o)]));
    assert_eq!(g.obj(o).counters, 2, "its counters moved to an artifact creature");
}

#[test]
fn scout_the_borders_keeps_a_land_and_mills_the_rest() {
    supported("Scout the Borders");
    let mut g = game2();
    let c = hand(&mut g, 0, "Scout the Borders");
    let (h, gy) = (g.players[0].hand.len(), g.players[0].graveyard.len());
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(g.players[0].hand.len(), h - 1 + 1);
    assert_eq!(g.players[0].graveyard.len(), gy + 4 + 1);
}

#[test]
fn fountainport_bell_sets_up_a_land_then_cycles() {
    supported("Fountainport Bell");
    let mut g = game2();
    let c = hand(&mut g, 0, "Fountainport Bell");
    let lib = g.players[0].library.len();
    cast_with(&mut g, c, yes_or_first);
    assert_eq!(g.players[0].library.len(), lib, "on top, not drawn");
    let h = g.players[0].hand.len();
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), h + 1);
}

#[test]
fn inferno_hits_every_creature_and_every_player() {
    supported("Inferno");
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Inferno");
    cast_with(&mut g, c, first);
    assert_eq!(life(&g), [34, 34, 34, 34]);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

#[test]
fn katara_puts_a_counter_on_each_other_creature_you_control() {
    supported("Katara, Heroic Healer");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Katara, Heroic Healer");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(g.obj(c).counters, 0, "other");
    assert_eq!(g.obj(theirs).counters, 0, "yours");
}

#[test]
fn leather_armor_gives_toughness_and_equips_once_each_turn() {
    supported("Leather Armor");
    let mut g = game2();
    let armor = put(&mut g, 0, "Leather Armor");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::Activate(armor, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (2, 3));
    assert_eq!(g.toughness(other), 6);
    assert!(
        !g.legal_actions().contains(&Action::Activate(armor, 0)),
        "only once each turn"
    );
}

#[test]
fn mind_rot_makes_the_target_player_discard_two() {
    supported("Mind Rot");
    let mut g = multi(4);
    for _ in 0..3 {
        hand(&mut g, 2, "Grizzly Bears");
    }
    let c = hand(&mut g, 0, "Mind Rot");
    let before = hands(&g);
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    let after = hands(&g);
    assert_eq!(after[2], before[2] - 2, "the non-adjacent opponent");
    assert_eq!((after[1], after[3]), (before[1], before[3]));
}

#[test]
fn lightning_spear_pumps_and_sacrifices_for_three() {
    supported("Lightning Spear");
    let mut g = game2();
    let spear = put(&mut g, 0, "Lightning Spear");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(spear, 1));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 2));
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
    act(&mut g, Action::Activate(spear, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(g.obj(spear).zone, Zone::Graveyard);
    assert_eq!(life(&g), [40, 37]);
    assert_eq!(g.power(bears), 2);
}

#[test]
fn samuts_sprint_pumps_hastes_and_scries() {
    supported("Samut's Sprint");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Samut's Sprint");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 3));
    assert!(g.keywords(bears).has(Keywords::HASTE));
}

#[test]
fn furnace_of_rath_doubles_damage() {
    supported("Furnace of Rath");
    let mut g = game2();
    put(&mut g, 0, "Furnace of Rath");
    bolt(&mut g, Target::Player(1), first);
    assert_eq!(life(&g), [40, 34]);
}

#[test]
fn jeskai_barricade_may_return_another_creature() {
    supported("Jeskai Barricade");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Jeskai Barricade");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(obj(c))), "another");
        yes_or_first(g)
    });
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

#[test]
fn fogwells_gym_pings_for_red_and_rummages() {
    supported("Fogwell's Gym");
    let mut g = game2();
    let gym = put(&mut g, 0, "Fogwell's Gym");
    let x = hand(&mut g, 0, "Grizzly Bears");
    let h = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(gym, 0, x));
    settle(&mut g);
    assert_eq!(g.obj(x).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), h);
    assert!(g.obj(gym).tapped);
}

#[test]
fn fountain_of_youth_gains_one() {
    supported("Fountain of Youth");
    let mut g = game2();
    let f = put(&mut g, 0, "Fountain of Youth");
    act(&mut g, Action::Activate(f, 0));
    settle(&mut g);
    assert_eq!(life(&g), [41, 40]);
}

#[test]
fn freeze_in_place_taps_and_stuns_three_times() {
    supported("Freeze in Place");
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Freeze in Place");
    cast_with(&mut g, c, pick(vec![obj(theirs)]));
    assert!(g.obj(theirs).tapped);
    assert_eq!(g.obj(theirs).stun, 3);
}

#[test]
fn burrowguard_mentor_counts_your_creatures() {
    supported("Burrowguard Mentor");
    let mut g = game2();
    let m = put(&mut g, 0, "Burrowguard Mentor");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(m), g.toughness(m)), (2, 2));
}

#[test]
fn granite_grip_counts_mountains() {
    supported("Granite Grip");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Granite Grip");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (7, 2), "five Mountains");
}

#[test]
fn rotting_rats_makes_each_player_discard_and_unearths() {
    supported("Rotting Rats");
    let mut g = multi(4);
    for p in 0..4 {
        hand(&mut g, p, "Grizzly Bears");
    }
    let rats = graveyard(&mut g, 0, "Rotting Rats");
    let before = hands(&g);
    act(&mut g, Action::Activate(rats, 0));
    settle(&mut g);
    assert_eq!(g.obj(rats).zone, Zone::Battlefield);
    let after = hands(&g);
    for p in 0..4 {
        assert_eq!(after[p], before[p] - 1, "seat {p}");
    }
}

#[test]
fn guildpact_informant_proliferates_on_combat_damage() {
    supported("Guildpact Informant");
    let mut g = game2();
    let f = put(&mut g, 0, "Guildpact Informant");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].counters = 1;
    attack_with(&mut g, &[f], 1, first);
    advance(&mut g, |g| {
        matches!(g.pending, Pending::Decide(_)) || g.step == Step::Main2
    });
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(bears)) {
            Action::Pick(bears)
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(life(&g), [40, 39]);
    assert_eq!(g.obj(bears).counters, 2);
}

#[test]
fn seal_from_existence_exiles_an_opponents_nonland_permanent() {
    supported("Seal from Existence");
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Seal from Existence");
    cast_with(&mut g, c, pick(vec![obj(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
}

#[test]
fn barkform_harvester_tucks_a_graveyard_card() {
    supported("Barkform Harvester");
    let mut g = game2();
    let h = put(&mut g, 0, "Barkform Harvester");
    let card = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, pick(vec![obj(card)]));
    assert_eq!(g.obj(card).zone, Zone::Library);
    assert_eq!(*g.players[0].library.first().unwrap(), card, "on the bottom");
    assert!(!g.obj(h).tapped, "no tap");
}

#[test]
fn grafted_wargear_pumps_and_sacrifices_when_moved() {
    supported("Grafted Wargear");
    let mut g = game2();
    let w = put(&mut g, 0, "Grafted Wargear");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 4));
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, pick(vec![obj(other)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "unattached");
    assert_eq!(g.power(other), 9);
}

#[test]
fn slimefoot_makes_saprolings_and_drains_when_they_die() {
    supported("Slimefoot, the Stowaway");
    let mut g = multi(4);
    let s = put(&mut g, 0, "Slimefoot, the Stowaway");
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    let sap = tokens(&g, 0, "Saproling");
    assert_eq!(sap.len(), 1);
    assert_eq!(g.colors_of(sap[0]), G);
    bolt(&mut g, obj(sap[0]), first);
    assert_eq!(life(&g), [41, 39, 39, 39]);
    let bears = put(&mut g, 0, "Grizzly Bears");
    bolt(&mut g, obj(bears), first);
    assert_eq!(life(&g), [41, 39, 39, 39], "not a Saproling");
}

#[test]
fn brave_kin_duo_pumps_a_creature() {
    supported("Brave-Kin Duo");
    let mut g = game2();
    let duo = put(&mut g, 0, "Brave-Kin Duo");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(duo, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    assert!(g.obj(duo).tapped);
}

#[test]
fn triplicate_spirits_makes_three_white_fliers() {
    supported("Triplicate Spirits");
    let mut g = game2();
    let c = hand(&mut g, 0, "Triplicate Spirits");
    cast_with(&mut g, c, first);
    let sp = tokens(&g, 0, "Spirit");
    assert_eq!(sp.len(), 3);
    assert!(sp
        .iter()
        .all(|&x| g.colors_of(x) == W && g.keywords(x).has(Keywords::FLYING)));
}

#[test]
fn botanical_plaza_enters_tapped_and_cycles_itself() {
    supported("Botanical Plaza");
    let mut g = game2();
    let p = hand(&mut g, 0, "Botanical Plaza");
    act(&mut g, Action::PlayLand(p));
    settle(&mut g);
    assert!(g.obj(p).tapped);
    let q = put(&mut g, 0, "Botanical Plaza");
    let h = g.players[0].hand.len();
    act(&mut g, Action::Activate(q, 0));
    settle(&mut g);
    assert_eq!(g.obj(q).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), h + 1);
}

#[test]
fn bumbleflowers_sharepot_makes_food_and_destroys_a_nonland_permanent() {
    supported("Bumbleflower's Sharepot");
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Bumbleflower's Sharepot");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![obj(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn rampaging_ceratops_needs_three_blockers() {
    supported("Rampaging Ceratops");
    let mut g = game2();
    let c = put(&mut g, 0, "Rampaging Ceratops");
    assert_eq!(g.def_of(c).mana_ext.min_blockers, 3);
}

#[test]
fn regal_bunnicorn_counts_your_nonland_permanents() {
    supported("Regal Bunnicorn");
    let mut g = game2();
    let b = put(&mut g, 0, "Regal Bunnicorn");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 1, "Grizzly Bears");
    assert_eq!(
        (g.power(b), g.toughness(b)),
        (3, 3),
        "itself, the Bears and the Ring; not lands"
    );
}

#[test]
fn sunshower_druid_grows_a_creature_and_gains_one() {
    supported("Sunshower Druid");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Sunshower Druid");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).counters, 1);
    assert_eq!(life(&g), [41, 40]);
}

#[test]
fn cradle_of_the_accursed_sacrifices_for_a_zombie() {
    supported("Cradle of the Accursed");
    let mut g = game2();
    let c = put(&mut g, 0, "Cradle of the Accursed");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1);
    assert_eq!((g.power(z[0]), g.colors_of(z[0])), (2, B));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn undying_rage_pumps_stops_blocking_and_comes_back() {
    supported("Undying Rage");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Undying Rage");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
    assert!(g.keywords(bears).has(Keywords::CANT_BLOCK));
    murder(&mut g, bears, first);
    assert_eq!(g.obj(c).zone, Zone::Hand);
}

#[test]
fn balduvian_rage_pumps_an_attacker_and_draws_next_upkeep() {
    supported("Balduvian Rage");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Balduvian Rage");
    attack_with(&mut g, &[bears], 1, first);
    act(&mut g, Action::CastX(c, 3));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 2));
    turn_of(&mut g, 4, 1);
    assert_eq!(
        g.players[0].hand.len(),
        7 + 1,
        "discarded to seven, then the next upkeep's draw"
    );
}

#[test]
fn captains_claws_makes_an_attacking_kor_ally() {
    supported("Captain's Claws");
    let mut g = game2();
    let claws = put(&mut g, 0, "Captain's Claws");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(claws, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(g.power(bears), 3);
    attack_with(&mut g, &[bears], 1, first);
    let k = tokens(&g, 0, "Kor Ally");
    assert_eq!(k.len(), 1);
    assert!(g.obj(k[0]).tapped && g.colors_of(k[0]) == W);
    finish_combat(&mut g);
    assert_eq!(life(&g), [40, 36]);
}

#[test]
fn cleansing_wildfire_destroys_a_land_they_may_replace_and_draws() {
    supported("Cleansing Wildfire");
    let mut g = game2();
    let forest = named(&g, 1, "Forest")[0];
    let lands = g.permanents(1).count();
    let c = hand(&mut g, 0, "Cleansing Wildfire");
    let h = g.players[0].hand.len();
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(forest))) {
            Action::Target(obj(forest))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(forest).zone, Zone::Graveyard);
    assert_eq!(g.permanents(1).count(), lands, "a basic in its place");
    assert_eq!(g.players[0].hand.len(), h - 1 + 1);
}

#[test]
fn eye_of_vecna_draws_on_entry_and_for_two_each_upkeep() {
    supported("Eye of Vecna");
    let mut g = game2();
    let c = hand(&mut g, 0, "Eye of Vecna");
    let h = g.players[0].hand.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), h);
    assert_eq!(life(&g), [38, 40]);
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| {
        g.active == 0 && matches!(g.pending, Pending::Decide(_))
    });
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert_eq!(life(&g), [36, 40], "paid {{2}}");
}

#[test]
fn deadly_derision_destroys_and_makes_a_treasure() {
    supported("Deadly Derision");
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Deadly Derision");
    cast_with(&mut g, c, pick(vec![obj(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn moonblade_shinobi_makes_a_flying_illusion_on_combat_damage() {
    supported("Moonblade Shinobi");
    let mut g = game2();
    let n = put(&mut g, 0, "Moonblade Shinobi");
    attack_with(&mut g, &[n], 1, first);
    finish_combat(&mut g);
    let i = tokens(&g, 0, "Illusion");
    assert_eq!(i.len(), 1);
    assert!(g.keywords(i[0]).has(Keywords::FLYING) && g.colors_of(i[0]) == U);
    assert_eq!((g.power(i[0]), g.toughness(i[0])), (1, 1));
}

#[test]
fn trapped_in_the_screen_exiles_an_opponents_artifact() {
    supported("Trapped in the Screen");
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let land = named(&g, 1, "Forest")[0];
    let c = hand(&mut g, 0, "Trapped in the Screen");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&land), "not a land");
        pick(vec![obj(ring)])(g)
    });
    assert_eq!(g.obj(ring).zone, Zone::Exile);
}

#[test]
fn psychic_strike_counters_and_mills_the_controller() {
    supported("Psychic Strike");
    let mut g = game2();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Psychic Strike");
    let lib = g.players[0].library.len();
    act(&mut g, Action::Cast(bears));
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.players[0].library.len(), lib - 2);
}

#[test]
fn hero_of_goma_fada_makes_your_creatures_indestructible() {
    supported("Hero of Goma Fada");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Hero of Goma Fada");
    cast_with(&mut g, c, first);
    assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(theirs).has(Keywords::INDESTRUCTIBLE));
    turn_of(&mut g, 4, 1);
    assert!(
        !g.keywords(bears).has(Keywords::INDESTRUCTIBLE),
        "until end of turn"
    );
}

#[test]
fn angelic_exaltation_pumps_a_lone_attacker() {
    supported("Angelic Exaltation");
    let mut g = game2();
    put(&mut g, 0, "Angelic Exaltation");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Colossal Dreadmaw");
    attack_with(&mut g, &[bears], 1, first);
    assert_eq!((g.power(bears), g.toughness(bears)), (5, 5), "three creatures");
}

#[test]
fn black_panther_counters_a_lone_attacker_only() {
    supported("Black Panther, Claws of Bast");
    let mut g = game2();
    put(&mut g, 0, "Black Panther, Claws of Bast");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[a], 1, first);
    assert_eq!(g.obj(a).counters, 1);
    turn_of(&mut g, 5, 0);
    attack_with(&mut g, &[a, b], 1, first);
    assert_eq!((g.obj(a).counters, g.obj(b).counters), (1, 0), "not alone");
}

#[test]
fn arterial_flow_drains_only_with_a_vampire() {
    supported("Arterial Flow");
    let mut g = multi(4);
    for p in 1..4 {
        hand(&mut g, p, "Grizzly Bears");
        hand(&mut g, p, "Grizzly Bears");
    }
    let before = hands(&g);
    let c = hand(&mut g, 0, "Arterial Flow");
    cast_with(&mut g, c, first);
    let after = hands(&g);
    for p in 1..4 {
        assert_eq!(after[p], before[p] - 2, "seat {p}");
    }
    assert_eq!(life(&g), [40, 40, 40, 40], "no Vampire");
}

#[test]
fn over_the_edge_explores_twice() {
    supported("Over the Edge");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Over the Edge");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(obj(bears))) {
            Action::Target(obj(bears))
        } else {
            yes_or_first(g)
        }
    });
    // The library is all Plains: each explore reveals a land and puts it into hand.
    assert_eq!(g.obj(bears).counters, 0);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn mizzium_skin_overloaded_covers_your_creatures() {
    supported("Mizzium Skin");
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Mizzium Skin");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    for x in [a, b] {
        assert_eq!(g.toughness(x), 3);
        assert!(g.keywords(x).has(Keywords::HEXPROOF));
    }
    assert_eq!(g.toughness(theirs), 2);
}

#[test]
fn deathspore_thallid_grows_spores_and_sacrifices_saprolings() {
    supported("Deathspore Thallid");
    let mut g = game2();
    let th = put(&mut g, 0, "Deathspore Thallid");
    g.objects[th.0 as usize].kind_counters = 3;
    act(&mut g, Action::Activate(th, 0));
    settle(&mut g);
    let sap = tokens(&g, 0, "Saproling");
    assert_eq!(sap.len(), 1);
    assert_eq!(g.obj(th).kind_counters, 0);
    let theirs = put(&mut g, 1, "Llanowar Elves");
    act(&mut g, Action::ActivateWith(th, 1, sap[0]));
    run(&mut g, pick(vec![obj(theirs)]));
    assert_ne!(g.obj(sap[0]).zone, Zone::Battlefield, "sacrificed");
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(th).kind_counters, 1, "a spore counter each upkeep");
}

#[test]
fn hells_caretaker_reanimates_only_in_your_upkeep() {
    supported("Hell's Caretaker");
    let mut g = game2();
    let h = put(&mut g, 0, "Hell's Caretaker");
    let fodder = put(&mut g, 0, "Llanowar Elves");
    let dead = graveyard(&mut g, 0, "Colossal Dreadmaw");
    assert!(
        !g.legal_actions()
            .iter()
            .any(|a| matches!(a, Action::ActivateWith(x, 0, _) if *x == h)),
        "main phase"
    );
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| {
        g.active == 0 && g.step == Step::Upkeep && matches!(g.pending, Pending::Priority(0))
    });
    act(&mut g, Action::ActivateWith(h, 0, fodder));
    run(&mut g, pick(vec![obj(dead)]));
    assert_eq!(g.obj(dead).zone, Zone::Battlefield);
    assert_eq!(g.obj(fodder).zone, Zone::Graveyard);
}

#[test]
fn electrickery_overloaded_pings_each_creature_you_dont_control() {
    supported("Electrickery");
    let mut g = game2();
    let mine = put(&mut g, 0, "Llanowar Elves");
    let a = put(&mut g, 1, "Llanowar Elves");
    let b = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Electrickery");
    act(&mut g, Action::CastAlternative(c));
    settle(&mut g);
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(g.obj(mine).zone, Zone::Battlefield);
}

#[test]
fn funeral_rites_draws_loses_and_mills() {
    supported("Funeral Rites");
    let mut g = game2();
    let c = hand(&mut g, 0, "Funeral Rites");
    let (h, lib) = (g.players[0].hand.len(), g.players[0].library.len());
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), h - 1 + 2);
    assert_eq!(g.players[0].library.len(), lib - 4);
    assert_eq!(life(&g), [38, 40]);
}

#[test]
fn altanak_draws_when_targeted_and_discards_for_a_land() {
    supported("Altanak, the Thrice-Called");
    let mut g = game2();
    let a = put(&mut g, 0, "Altanak, the Thrice-Called");
    let shock = hand(&mut g, 1, "Shock");
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| {
        g.step == Step::Main1 && matches!(g.pending, Pending::Priority(1))
    });
    let h = g.players[0].hand.len();
    act(&mut g, Action::Cast(shock));
    run(&mut g, pick(vec![obj(a)]));
    assert_eq!(g.players[0].hand.len(), h + 1);
    turn_of(&mut g, 5, 0);
    let card = hand(&mut g, 0, "Altanak, the Thrice-Called");
    let forest = graveyard(&mut g, 0, "Forest");
    act(&mut g, Action::Activate(card, 0));
    run(&mut g, pick(vec![obj(forest)]));
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
    assert!(g.obj(forest).tapped);
}

#[test]
fn grasping_dunes_puts_a_minus_counter() {
    supported("Grasping Dunes");
    let mut g = game2();
    let d = put(&mut g, 0, "Grasping Dunes");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    act(&mut g, Action::Activate(d, 0));
    run(&mut g, pick(vec![obj(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(d).zone, Zone::Graveyard);
}

#[test]
fn honored_heirloom_exiles_a_graveyard_card() {
    supported("Honored Heirloom");
    let mut g = game2();
    let h = put(&mut g, 0, "Honored Heirloom");
    let card = graveyard(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, pick(vec![obj(card)]));
    assert_eq!(g.obj(card).zone, Zone::Exile);
}

#[test]
fn tuktuk_rubblefort_gives_your_creatures_haste() {
    supported("Tuktuk Rubblefort");
    let mut g = game2();
    put(&mut g, 0, "Tuktuk Rubblefort");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(bears).has(Keywords::HASTE));
    assert!(!g.keywords(theirs).has(Keywords::HASTE));
}

#[test]
fn proud_pack_rhino_may_shield_a_permanent() {
    supported("Proud Pack-Rhino");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Proud Pack-Rhino");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(0)) {
            Action::Mode(0)
        } else if l.contains(&Action::Target(obj(bears))) {
            Action::Target(obj(bears))
        } else {
            yes_or_first(g)
        }
    });
    murder(&mut g, bears, first);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "the shield counter");
}

#[test]
fn darkblast_shrinks_a_creature() {
    supported("Darkblast");
    let mut g = game2();
    let theirs = put(&mut g, 1, "Llanowar Elves");
    let c = hand(&mut g, 0, "Darkblast");
    cast_with(&mut g, c, pick(vec![obj(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.def_of(c).zones.lpg_dredge, 3);
}

#[test]
fn brazen_collector_adds_red_when_it_attacks() {
    supported("Brazen Collector");
    let mut g = game2();
    let b = put(&mut g, 0, "Brazen Collector");
    let pool = g.players[0].pool.len();
    attack_with(&mut g, &[b], 1, first);
    assert_eq!(g.players[0].pool.len(), pool + 1);
}

#[test]
fn nightmare_lash_equips_for_life_and_counts_swamps() {
    supported("Nightmare Lash");
    let mut g = game2();
    let lash = put(&mut g, 0, "Nightmare Lash");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(lash, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!(life(&g), [37, 40]);
    assert_eq!((g.power(bears), g.toughness(bears)), (7, 7), "five Swamps");
}

#[test]
fn sinister_monolith_drains_each_opponent_at_combat() {
    supported("Sinister Monolith");
    let mut g = multi(4);
    let m = put(&mut g, 0, "Sinister Monolith");
    advance(&mut g, |g| g.players[0].life > 40 || g.step == Step::Main2);
    assert_eq!(life(&g), [41, 39, 39, 39]);
    turn_of(&mut g, 7, 0);
    let h = g.players[0].hand.len();
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), h + 2);
    assert_eq!(g.players[0].life, 41 - 2, "2 life paid");
    assert_eq!(g.obj(m).zone, Zone::Graveyard);
}

#[test]
fn towering_viewpoint_grants_flying() {
    supported("Towering Viewpoint");
    let mut g = game2();
    let t = put(&mut g, 0, "Towering Viewpoint");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert!(g.keywords(bears).has(Keywords::FLYING));
}

#[test]
fn tome_of_the_guildpact_draws_on_multicolored_spells() {
    supported("Tome of the Guildpact");
    let mut g = game2();
    put(&mut g, 0, "Tome of the Guildpact");
    let c = hand(&mut g, 0, "Mizzium Skin");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let h = g.players[0].hand.len();
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(g.players[0].hand.len(), h - 1, "mono-blue");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Terminate");
    let h = g.players[0].hand.len();
    cast_with(&mut g, m, pick(vec![obj(theirs)]));
    assert_eq!(g.players[0].hand.len(), h - 1 + 1, "a multicolored spell");
}

#[test]
fn void_snare_bounces_a_nonland_permanent() {
    supported("Void Snare");
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Void Snare");
    cast_with(&mut g, c, pick(vec![obj(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Hand);
}

#[test]
fn dissipate_exiles_the_spell_it_counters() {
    supported("Dissipate");
    let mut g = game2();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Dissipate");
    act(&mut g, Action::Cast(bears));
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Exile);
}

#[test]
fn return_from_the_wilds_makes_a_human_and_a_food() {
    supported("Return from the Wilds");
    let mut g = game2();
    let c = hand(&mut g, 0, "Return from the Wilds");
    act(&mut g, Action::CastModal(c, 2));
    settle(&mut g);
    let h = tokens(&g, 0, "Human");
    assert_eq!(h.len(), 1);
    assert_eq!((g.power(h[0]), g.colors_of(h[0])), (1, W));
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn citizen_v_grows_villains_when_you_gain_life() {
    supported("Citizen V, Helmut Zemo");
    let mut g = game2();
    let v = put(&mut g, 0, "Citizen V, Helmut Zemo");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Soul Warden");
    let h = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, h, first);
    assert_eq!(g.obj(v).counters, 1, "a Villain");
    assert_eq!(g.obj(bears).counters, 0);
}

#[test]
fn norns_wellspring_scries_collects_oil_and_draws() {
    supported("Norn's Wellspring");
    let mut g = game2();
    let w = put(&mut g, 0, "Norn's Wellspring");
    for _ in 0..2 {
        let bears = put(&mut g, 0, "Grizzly Bears");
        murder(&mut g, bears, yes_or_first);
    }
    assert_eq!(g.obj(w).kind_counters, 2);
    let h = g.players[0].hand.len();
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), h + 1);
    assert_eq!(g.obj(w).kind_counters, 0);
}

#[test]
fn go_blank_discards_two_and_exiles_their_graveyard() {
    supported("Go Blank");
    let mut g = multi(4);
    for _ in 0..3 {
        hand(&mut g, 2, "Grizzly Bears");
    }
    let old = graveyard(&mut g, 2, "Grizzly Bears");
    let mine = graveyard(&mut g, 0, "Grizzly Bears");
    let before = hands(&g);
    let c = hand(&mut g, 0, "Go Blank");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(hands(&g)[2], before[2] - 2);
    assert!(g.players[2].graveyard.is_empty(), "the discards too");
    assert_eq!(g.obj(old).zone, Zone::Exile);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
}

#[test]
fn malcolm_investigates_on_the_second_spell() {
    supported("Malcolm, the Eyes");
    let mut g = game2();
    put(&mut g, 0, "Malcolm, the Eyes");
    let a = hand(&mut g, 0, "Opt");
    cast_with(&mut g, a, first);
    assert!(tokens(&g, 0, "Clue").is_empty());
    let b = hand(&mut g, 0, "Opt");
    cast_with(&mut g, b, first);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn spider_food_destroys_a_flier_and_makes_food() {
    supported("Spider Food");
    let mut g = game2();
    let bird = put(&mut g, 1, "Ornithopter");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Spider Food");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&bears), "no flying");
        pick(vec![obj(bird)])(g)
    });
    assert_eq!(g.obj(bird).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn saproling_migration_makes_four_when_kicked() {
    supported("Saproling Migration");
    let mut g = game2();
    let c = hand(&mut g, 0, "Saproling Migration");
    act(&mut g, Action::CastKicked(c));
    settle(&mut g);
    let sap = tokens(&g, 0, "Saproling");
    assert_eq!(sap.len(), 4);
    assert_eq!(g.colors_of(sap[0]), G);
}

#[test]
fn sturmgeist_counts_your_hand_and_draws_on_damage() {
    supported("Sturmgeist");
    let mut g = game2();
    let s = put(&mut g, 0, "Sturmgeist");
    let h = g.players[0].hand.len() as i32;
    assert_eq!((g.power(s), g.toughness(s)), (h, h));
    attack_with(&mut g, &[s], 1, first);
    finish_combat(&mut g);
    assert_eq!(life(&g), [40, 40 - h]);
    assert_eq!(g.players[0].hand.len() as i32, h + 1);
}

#[test]
fn grizzly_fate_makes_four_bears_with_threshold() {
    supported("Grizzly Fate");
    let mut g = game2();
    let c = hand(&mut g, 0, "Grizzly Fate");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Bear").len(), 2);
    for _ in 0..7 {
        graveyard(&mut g, 0, "Grizzly Bears");
    }
    let c = hand(&mut g, 0, "Grizzly Fate");
    cast_with(&mut g, c, first);
    let bears = tokens(&g, 0, "Bear");
    assert_eq!(bears.len(), 6);
    assert_eq!((g.power(bears[0]), g.colors_of(bears[0])), (2, G));
}

#[test]
fn scrapyard_recombiner_sacrifices_an_artifact_to_tutor_a_construct() {
    supported("Scrapyard Recombiner");
    let mut g = game2();
    let r = hand(&mut g, 0, "Scrapyard Recombiner");
    cast_with(&mut g, r, first);
    assert_eq!(g.obj(r).counters, 2, "modular 2");
    let r = put(&mut g, 0, "Scrapyard Recombiner");
    g.objects[r.0 as usize].counters = 2;
    let ring = put(&mut g, 0, "Sol Ring");
    let h = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(r, 0, ring));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert!(g.obj(r).tapped);
    assert_eq!(g.players[0].hand.len(), h, "no Construct in a library of Plains");
}

#[test]
fn refuse_to_yield_pumps_and_untaps() {
    supported("Refuse to Yield");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Refuse to Yield");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 9));
    assert!(!g.obj(bears).tapped);
}

#[test]
fn luke_cage_makes_a_treasure_each_combat() {
    supported("Luke Cage, Hero for Hire");
    let mut g = game2();
    put(&mut g, 0, "Luke Cage, Hero for Hire");
    advance(&mut g, |g| {
        !tokens(g, 0, "Treasure").is_empty() || g.step == Step::Main2
    });
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn boomerang_returns_any_permanent() {
    supported("Boomerang");
    let mut g = game2();
    let forest = named(&g, 1, "Forest")[0];
    let c = hand(&mut g, 0, "Boomerang");
    cast_with(&mut g, c, pick(vec![obj(forest)]));
    assert_eq!(g.obj(forest).zone, Zone::Hand);
}

#[test]
fn rush_of_vitality_pumps_with_lifelink_and_indestructible() {
    supported("Rush of Vitality");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Rush of Vitality");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 2));
    assert!(g.keywords(bears).has(Keywords::LIFELINK) && g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn wall_of_tanglecord_gains_reach() {
    supported("Wall of Tanglecord");
    let mut g = game2();
    let w = put(&mut g, 0, "Wall of Tanglecord");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert!(g.keywords(w).has(Keywords::REACH));
}

#[test]
fn salvager_of_secrets_returns_an_instant() {
    supported("Salvager of Secrets");
    let mut g = game2();
    let card = graveyard(&mut g, 0, "Lightning Bolt");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Salvager of Secrets");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        assert!(!object_targets(g).contains(&bears), "not a creature card");
        pick(vec![obj(card)])(g)
    });
    assert_eq!(g.obj(card).zone, Zone::Hand);
}

#[test]
fn savage_punch_pumps_with_ferocious_then_fights() {
    supported("Savage Punch");
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Colossal Dreadmaw");
    let theirs = put(&mut g, 1, "Kyoshi Warriors");
    let c = hand(&mut g, 0, "Savage Punch");
    cast_with(&mut g, c, pick(vec![obj(mine), obj(theirs)]));
    assert_eq!((g.power(mine), g.toughness(mine)), (4, 4), "ferocious");
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
}

#[test]
fn blood_fountain_makes_blood_and_returns_two_creatures() {
    supported("Blood Fountain");
    let mut g = game2();
    let c = hand(&mut g, 0, "Blood Fountain");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Blood").len(), 1);
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Colossal Dreadmaw");
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![obj(a), obj(b)]));
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Hand, Zone::Hand));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn shao_jun_flies_on_your_turn_and_pings_by_tapping_artifacts() {
    supported("Shao Jun");
    let mut g = multi(4);
    let s = put(&mut g, 0, "Shao Jun");
    assert!(g.keywords(s).has(Keywords::FLYING) && g.keywords(s).has(Keywords::FIRST_STRIKE));
    let ring = put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Ornithopter");
    act(&mut g, Action::ActivateWith(s, 0, ring));
    settle(&mut g);
    assert_eq!(life(&g), [40, 39, 39, 39]);
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(s).has(Keywords::FLYING), "not your turn");
}

#[test]
fn mist_syndicate_naga_copies_itself_on_combat_damage() {
    supported("Mist-Syndicate Naga");
    let mut g = game2();
    let n = put(&mut g, 0, "Mist-Syndicate Naga");
    attack_with(&mut g, &[n], 1, first);
    finish_combat(&mut g);
    assert_eq!(tokens(&g, 0, "Mist-Syndicate Naga").len(), 1);
}

#[test]
fn manhole_cover_protects_and_cycles_for_a_player() {
    supported("Manhole Cover");
    let mut g = multi(4);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Manhole Cover");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
    let before = hands(&g);
    act(&mut g, Action::Activate(c, 0));
    run(&mut g, pick(vec![Target::Player(2)]));
    let after = hands(&g);
    assert_eq!(after[2], before[2] + 1, "the non-adjacent opponent");
    assert_eq!((after[0], after[1], after[3]), (before[0], before[1], before[3]));
}

#[test]
fn daily_bugle_newspaper_rummages_and_makes_a_treasure() {
    supported("Daily Bugle Newspaper");
    let mut g = game2();
    let n = put(&mut g, 0, "Daily Bugle Newspaper");
    let h = g.players[0].hand.len();
    act(&mut g, Action::Activate(n, 0));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), h);
    assert_eq!(g.players[0].graveyard.len(), 1);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn gideons_lawkeeper_taps_a_creature() {
    supported("Gideon's Lawkeeper");
    let mut g = game2();
    let l = put(&mut g, 0, "Gideon's Lawkeeper");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(l, 0));
    run(&mut g, pick(vec![obj(theirs)]));
    assert!(g.obj(theirs).tapped && g.obj(l).tapped);
}

#[test]
fn lingering_tormentor_persists_once() {
    supported("Lingering Tormentor");
    let mut g = game2();
    let t = put(&mut g, 0, "Lingering Tormentor");
    murder(&mut g, t, first);
    assert_eq!(g.obj(t).zone, Zone::Battlefield);
    assert_eq!((g.power(t), g.toughness(t)), (1, 1), "a -1/-1 counter");
    murder(&mut g, t, first);
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
}

#[test]
fn vadmir_grows_once_each_turn_and_gains_menace_and_lifelink() {
    supported("Vadmir, New Blood");
    let mut g = game2();
    let v = put(&mut g, 0, "Vadmir, New Blood");
    bolt(&mut g, Target::Player(1), first);
    bolt(&mut g, Target::Player(1), first);
    assert_eq!(g.obj(v).counters, 1, "once each turn");
    g.objects[v.0 as usize].counters = 4;
    assert!(g.keywords(v).has(Keywords::MENACE) && g.keywords(v).has(Keywords::LIFELINK));
}

#[test]
fn galadhrim_brigade_pumps_other_elves() {
    supported("Galadhrim Brigade");
    let mut g = game2();
    let b = put(&mut g, 0, "Galadhrim Brigade");
    let elf = put(&mut g, 0, "Llanowar Elves");
    let theirs = put(&mut g, 1, "Llanowar Elves");
    assert_eq!(g.power(elf), 2);
    assert_eq!(g.power(theirs), 1);
    assert_eq!(g.power(b), 2, "other");
}

#[test]
fn silent_departure_bounces_and_flashes_back() {
    supported("Silent Departure");
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = graveyard(&mut g, 0, "Silent Departure");
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, pick(vec![obj(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn mark_of_mutiny_steals_grows_and_hastes() {
    supported("Mark of Mutiny");
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    g.objects[theirs.0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Mark of Mutiny");
    cast_with(&mut g, c, pick(vec![obj(theirs)]));
    assert_eq!(g.obj(theirs).controller, 0);
    assert_eq!(g.obj(theirs).counters, 1);
    assert!(!g.obj(theirs).tapped && g.keywords(theirs).has(Keywords::HASTE));
}

#[test]
fn strength_in_numbers_counts_attacking_creatures() {
    supported("Strength in Numbers");
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Strength in Numbers");
    attack_with(&mut g, &[a, b], 1, first);
    cast_with(&mut g, c, pick(vec![obj(a)]));
    assert_eq!((g.power(a), g.toughness(a)), (4, 4));
    assert!(g.keywords(a).has(Keywords::TRAMPLE));
}

#[test]
fn helm_of_the_gods_counts_enchantments() {
    supported("Helm of the Gods");
    let mut g = game2();
    let helm = put(&mut g, 0, "Helm of the Gods");
    let bears = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Furnace of Rath");
    put(&mut g, 0, "Angelic Exaltation");
    act(&mut g, Action::Activate(helm, 0));
    run(&mut g, pick(vec![obj(bears)]));
    assert_eq!((g.power(bears), g.toughness(bears)), (4, 4));
}

#[test]
fn pointed_discussion_draws_loses_and_makes_blood() {
    supported("Pointed Discussion");
    let mut g = game2();
    let c = hand(&mut g, 0, "Pointed Discussion");
    let h = g.players[0].hand.len();
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].hand.len(), h - 1 + 2);
    assert_eq!(life(&g), [38, 40]);
    assert_eq!(tokens(&g, 0, "Blood").len(), 1);
}

#[test]
fn infuse_with_vitality_returns_the_creature_tapped() {
    supported("Infuse with Vitality");
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Infuse with Vitality");
    cast_with(&mut g, c, pick(vec![obj(bears)]));
    assert!(g.keywords(bears).has(Keywords::DEATHTOUCH));
    assert_eq!(life(&g), [42, 40]);
    murder(&mut g, bears, first);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!(g.obj(bears).tapped);
}

#[test]
fn every_lane_w5_u_card_is_supported() {
    // Parked, one line per card:
    // Dimir Charm: [needs:other] no "look at the top three of target player's library, put one back, the rest into their graveyard".
    // Hostile Negotiations: [needs:other] two face-down piles, you turn one face up, an opponent picks.
    // White Widow, Yelena Belova: [needs:other] no combat-damage trigger for "a creature you control with deathtouch".
    // Conspiracy: [needs:other] no "creatures you control are the chosen type" in every zone.
    // The Birth of Meletis: [needs:token=0/4 colorless Wall artifact creature token with defender] wall_0_4_defender isn't an artifact.
    // Topplegeist: [needs:branch] no delirium condition for a triggered ability.
    // Historian's Boon: [needs:other] no "this or another nontoken enchantment you control enters" or "final chapter ability triggers" trigger.
    // Circular Logic: [needs:count][needs:madness] counter unless its controller pays {1} per card in your graveyard.
    // Norin, Swift Survivalist: [needs:zone-cast] exile a blocked creature, play it from exile this turn.
    // The Revelations of Ezio: [needs:other] chapter II's "whenever an Assassin you control attacks this turn" delayed trigger.
    // Azusa's Many Journeys // Likeness of the Seeker: [needs:other] a Saga that exiles itself and returns transformed.
    // Floodpits Drowner: [needs:other] shuffle this and target creature with a stun counter into their owners' libraries.
    // Roshan, Hidden Magister: [needs:other] creature type added in every zone, face-down menace, turned-face-up trigger.
    // Clever Conjurer: [needs:other] no "not named Clever Conjurer" target restriction.
    // Keen-Eyed Curator: [needs:count] card types among cards exiled with this creature.
    // The Aesir Escape Valhalla: [needs:other] the card exiled by chapter I isn't remembered by chapters II and III.
    // Moonmist: [needs:other] transform all Humans; prevent combat damage except by Werewolves and Wolves.
    // Ornery Goblin: [needs:other] "blocks or becomes blocked by a creature, deals 1 damage to that creature".
    // Kiora Bests the Sea God: [needs:token=8/8 blue Kraken creature token with hexproof] kraken_8 has no hexproof.
    // Goblin Traprunner: [needs:random] flip three coins.
    // Ordeal of Purphoros: [needs:other] no "when you sacrifice this Aura" trigger.
    // Goblin Warrens: [needs:cost] "sacrifice two Goblins": the engine would pick the second.
    // Crown of Fury: [needs:other] "other creatures that share a creature type with it".
    // Slagstone Refinery: [needs:other] nontoken artifact put into a graveyard or exile from the battlefield trigger.
    // Homing Sliver: [needs:zone-cast] granting slivercycling to Sliver cards in each hand.
    // Planar Disruption: [needs:other] enchant artifact, creature or planeswalker; can't attack or block and no activated abilities.
    // Liliana, Waker of the Dead: [needs:other] "each opponent who can't loses 3 life" and the emblem.
    // Ascendant Packleader: [needs:branch] enters with a counter if you control a permanent with mana value 4 or greater.
    // Nimbleclaw Adept: [needs:other] "two other target permanents": two slots that could pick the same one.
    // Abjure: [needs:cost] sacrifice a blue permanent as an additional cost.
    // Blightbeetle: [needs:counters] creatures your opponents control can't have +1/+1 counters put on them.
    // Jhoira's Timebug: [needs:counters] time counters on permanents and suspended cards.
    // Hunter's Blowgun: [needs:other] reach only when it isn't your turn.
    // Ill-Tempered Loner // Howlpack Avenger: [needs:other] daybound, and "is dealt damage, deals that much".
    // Instrument of the Bards: [needs:count] search for mana value equal to its harmony counters; legendary branch.
    // Mighty Servant of Leuk-o: [needs:other] "crewed by exactly two creatures".
    // Chimeric Mass: [needs:other] becomes a creature with P/T equal to its charge counters.
    // Remote Farm: [needs:counters] depletion counters.
    // Assassin Gauntlet: [needs:other] attach on entering, tap all of target opponent's creatures, granted loot trigger.
    // Sin Prodder: [needs:choice] any opponent may have you mill the card.
    // Arni Brokenbrow: [needs:other] boast.
    // Ramses, Assassin Lord: [needs:other] win when a player attacked by your Assassin loses.
    // Biting-Palm Ninja: [needs:counters] menace counter, removed for a reflexive hand-exile trigger.
    // Sporecrown Thallid: [needs:other] one bonus for each other Fungus or Saproling.
    // The Bath Song: [needs:other] chapter III "any number of target cards" from your graveyard.
    // Zuko, Firebending Master: [needs:counters] experience counters and firebending X.
    // Treasure Chest: [needs:random] roll a d20.
    // Jacob Frye: [needs:copy] exile a card and cast a copy.
    // Sardian Avenger: [needs:other] damage to the player whose artifact went to a graveyard.
    // Ashiok's Reaper: [needs:other] no "enchantment you control is put into a graveyard" trigger.
    // Osseous Sticktwister: [needs:branch] delirium trigger condition; each opponent's sacrifice-or-discard choice.
    // Don't Make a Sound: [needs:branch] surveil only if they pay.
    // Built to Smash: [needs:branch] trample only if it's an artifact creature.
    // Croaking Counterpart: [needs:copy] copy except a 1/1 green Frog.
    // Ravenloft Adventurer: [needs:other] hit counters replacement and the dungeon-completed attack trigger.
    // Vulpikeet: [needs:other] mutate.
    // Evie Frye: [needs:other] reflexive "when you discard a creature card this way" trigger.
    // Serra Redeemer: [needs:other] "another creature you control with power 2 or less enters" (the source is power 2).
    // Hanweir Militia Captain // Westvale Cult Leader: [needs:other] transforming upkeep trigger.
    // Another Chance: [needs:other] optional mill, then up to two creature cards back.
    // Hymn to Tourach: [needs:random] discards at random.
    // Dark Dabbling: [needs:branch] spell mastery regenerates each other creature you control.
    // Countervailing Winds: [needs:count] pay {1} for each card in your graveyard.
    // Apostle's Blessing: [needs:choice] protection from artifacts or a chosen color.
    // Once and Future: [needs:branch] adamant.
    // Heirloom Epic: [needs:cost] tap creatures to pay an ability's mana.
    // At Knifepoint: [needs:other] outlaws you control; Mercenary token with an activated ability.
    // Dreadhorde Arcanist: [needs:zone-cast] cast from graveyard with mana value up to its power.
    // Tomb of Horrors Adventurer: [needs:copy] copy your second spell each turn.
    // Fear, Fire, Foes!: [needs:other] damage can't be prevented; 1 to each other creature with the same controller.
    // Abzan Beastmaster: [needs:branch] no "control the creature with the greatest toughness" condition.
    // Echoing Courage: [needs:other] creatures with the same name.
    // Fire Servant: [needs:other] doubling only red instant and sorcery damage.
    // Byrke, Long Ear of the Law: [needs:counters] double the +1/+1 counters on an attacking creature you control.
    // Thermopod: [needs:cost] snow mana ({S}) in an activation cost.
    // Ward Sliver: [needs:choice] choose a color as it enters; all Slivers have protection from it.
    // Early Harvest: [needs:other] target player untaps all basic lands they control.
    // Cunning Evasion: [needs:other] "a creature you control becomes blocked" for any subtype.
    // Satsuki, the Living Lore: [needs:counters] lore counter on each Saga; up-to-one modal dies trigger.
    // Briber's Purse: [needs:other] "target creature can't attack or block this turn".
    // Giant Killer // Chop Down: [needs:other] the card data has no Chop Down half.
    // Throatseeker: [needs:other] lifelink for unblocked attacking Ninjas.
    // Soul-Scar Mage: [needs:other] noncombat damage to an opponent's creature becomes -1/-1 counters.
    // Baird, Argivian Recruiter: [needs:branch] "a creature with power greater than its base power".
    // Wingcrafter: [needs:other] soulbond.
    // Wall of Junk: [needs:other] return it to hand at end of combat after it blocks.
    // Bearscape: [needs:cost] exile two cards from your graveyard as a cost.
    // Scrying Sheets: [needs:branch] put the top card into hand only if it's snow.
    // Cone of Cold: [needs:random] roll a d20.
    // Shoulder to Shoulder: [needs:other] support 2.
    // Of One Mind: [needs:cost] costs {2} less with a Human and a non-Human creature.
    // Ertai's Scorn: [needs:cost] costs {U} less if an opponent cast two or more spells this turn.
    // Curse of Hospitality: [needs:zone-cast] the attacking player may play the exiled card, mana as any color.
    for name in bolt_cards::scripts::W5_U_SCRIPTED {
        supported(name);
    }
}
