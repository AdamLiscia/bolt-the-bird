//! Cards push 5, core lane branch: the cards its pieces unlock (src/scripts/w5_branch.rs). Helpers
//! copied from tests/w5_post1.rs; tests/w5_core_branch.rs plays the pieces on made-up cards.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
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
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    assert_eq!(g.players[p].library.last(), Some(&c));
    c
}

/// Replaces `p`'s library with `n` copies of `name`.
fn library_of(g: &mut Game, p: usize, name: &str, n: usize) {
    for c in std::mem::take(&mut g.players[p].library) {
        g.objects[c.0 as usize].zone = Zone::Exile;
        g.exile.push(c);
    }
    for _ in 0..n {
        g.add_card(p, cid(name), Zone::Library);
    }
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

fn hand_size(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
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

/// Answers targets with the first offered of `want`, picks `chosen` when offered, else yes, else
/// the first legal action.
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| match t {
                Target::Object(x) if matches!(g.pending, Pending::Decide(_)) => Action::Pick(x),
                t => Action::Target(t),
            })
            .find(|a| l.contains(a))
            .unwrap_or_else(|| {
                if l.contains(&Action::Yes) {
                    Action::Yes
                } else {
                    l.iter()
                        .copied()
                        .find(|a| matches!(a, Action::Pick(_)))
                        .unwrap_or(l[0])
                }
            })
    }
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

/// Passes until `done` (no attacks or blocks; decisions answered with `f`).
fn advance_with(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    advance_with(g, done, first);
}

/// To the next player's turn (through this turn's end step).
fn end_turn(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    let t = g.turn;
    advance_with(g, |g| g.turn > t, f);
}

/// Passes to the declare-attackers step of this turn.
fn to_attacks(g: &mut Game) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
}

/// Whether `a` may attack now (at declare attackers).
fn may_attack(g: &Game, a: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|x| matches!(*x, Action::Attack(c) | Action::AttackPlayer(c, _) if c == a))
}

/// Seat 0 declares `attackers` at seat `q` and is left with priority in the declare attackers
/// step, any attack triggers answered with `f` and resolved.
fn declare(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    to_attacks(g);
    for &a in attackers {
        let at = Action::AttackPlayer(a, q);
        act(g, if legal(g, at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat damage.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    declare(g, attackers, q, f);
    advance(g, |g| g.step == Step::Main2);
}

/// Casts `card` from hand, answering with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

fn cast(g: &mut Game, p: usize, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, p, name);
    cast_with(g, c, f);
    c
}

/// Player 0 casts Opt (scry 1, draw).
fn opt(g: &mut Game) {
    cast(g, 0, "Opt", first);
}

/// Player 0 casts Lightning Bolt at `t`.
fn bolt(g: &mut Game, t: Target) {
    cast(g, 0, "Lightning Bolt", pick(vec![t]));
}

// ---- what happened this turn ----

#[test]
fn miles_obrien_returns_and_draws_at_the_end_step() {
    supported("Miles O'Brien, Transporter Ops");
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    cast(
        &mut g,
        0,
        "Miles O'Brien, Transporter Ops",
        pick(vec![Target::Object(bear)]),
    );
    assert_eq!(zone(&g, bear), Zone::Hand);
    let lib = library(&g, 0);
    end_turn(&mut g, first);
    assert_eq!(library(&g, 0), lib - 1, "drawn at the end step");
    // Nothing returned: no draw.
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Miles O'Brien, Transporter Ops");
    let lib = library(&g, 0);
    end_turn(&mut g, first);
    assert_eq!(library(&g, 0), lib);
}

#[test]
fn sulu_draws_when_tapped_only_after_an_equipment_entered() {
    supported("Sulu, Space Swashbuckler");
    let mut g = game_with(2, 1);
    let sulu = put(&mut g, 0, "Sulu, Space Swashbuckler");
    let lib = library(&g, 0);
    attack_seat(&mut g, &[sulu], 1, first);
    assert_eq!(library(&g, 0), lib);
    let mut g = game_with(2, 1);
    let sulu = put(&mut g, 0, "Sulu, Space Swashbuckler");
    cast(&mut g, 0, "Adventuring Gear", first);
    let lib = library(&g, 0);
    attack_seat(&mut g, &[sulu], 1, first);
    assert_eq!(library(&g, 0), lib - 1);
}

#[test]
fn targ_wrangler_sacrifices_a_nonland_permanent_after_attacking() {
    supported("Targ Wrangler");
    let mut g = game_with(2, 1);
    let targ = put(&mut g, 0, "Targ Wrangler");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack_seat(&mut g, &[targ], 1, first);
    let mut offered = Vec::new();
    end_turn(&mut g, |g: &Game| {
        if let Some(Decision::SacrificeOneOf { cards }) = &g.decision {
            offered = cards.clone();
            return Action::Pick(bear);
        }
        first(g)
    });
    assert!(offered.contains(&targ) && offered.contains(&bear));
    assert!(offered.iter().all(|&c| !g.types_of(c).land), "nonland only");
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(zone(&g, targ), Zone::Battlefield);
    // Didn't attack: nothing.
    let mut g = game_with(2, 1);
    let targ = put(&mut g, 0, "Targ Wrangler");
    end_turn(&mut g, first);
    assert_eq!(zone(&g, targ), Zone::Battlefield);
}

#[test]
fn federation_field_medic_draws_only_with_a_counter_out() {
    supported("Federation Field Medic");
    let mode2 = |g: &Game| {
        if legal(g, Action::Mode(1)) {
            Action::Mode(1)
        } else {
            first(g)
        }
    };
    let mut g = game_with(2, 1);
    let lib = library(&g, 0);
    cast(&mut g, 0, "Federation Field Medic", mode2);
    assert_eq!(library(&g, 0), lib);
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].counters = 1;
    let lib = library(&g, 0);
    cast(&mut g, 0, "Federation Field Medic", mode2);
    assert_eq!(library(&g, 0), lib - 1);
}

#[test]
fn first_contact_gains_two_only_as_the_first_spell() {
    supported("First Contact");
    let mut g = game_with(2, 1);
    cast(&mut g, 0, "First Contact", first);
    assert_eq!(g.players[0].life, 42);
    let mut g = game_with(2, 1);
    hand(&mut g, 0, "First Contact"); // the lane's tracking is on before the first spell
    cast(&mut g, 0, "Opt", first);
    let fc = named_in_hand(&g, 0, "First Contact");
    cast_with(&mut g, fc, first);
    assert_eq!(g.players[0].life, 40);
}

fn named_in_hand(g: &Game, p: usize, name: &str) -> ObjId {
    *g.players[p]
        .hand
        .iter()
        .find(|&&c| g.def_of(c).name == name)
        .expect("in hand")
}

#[test]
fn proctor_of_potential_returns_with_finality_after_a_surveil() {
    supported("Proctor of Potential");
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Proctor of Potential");
    let dead = graveyard(&mut g, 0, "Proctor of Potential");
    assert!(!legal(&g, Action::Activate(dead, 0)));
    cast(&mut g, 0, "Grizzly Bears", first); // surveil 1
    assert!(legal(&g, Action::Activate(dead, 0)));
    act(&mut g, Action::Activate(dead, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, dead), Zone::Battlefield);
    assert!(g.objects[dead.0 as usize].finality);
}

/// The finality counter is on that object only: bounced and cast again, it's a new object with
/// none (CR 400.7).
#[test]
fn proctor_of_potential_recast_after_a_bounce_has_no_finality() {
    supported("Proctor of Potential");
    supported("Unsummon");
    let mut g = game_with(2, 3);
    put(&mut g, 0, "Proctor of Potential");
    let dead = graveyard(&mut g, 0, "Proctor of Potential");
    cast(&mut g, 0, "Grizzly Bears", first); // surveil 1
    act(&mut g, Action::Activate(dead, 0));
    run(&mut g, first);
    assert!(g.objects[dead.0 as usize].finality);
    cast(&mut g, 0, "Unsummon", pick(vec![Target::Object(dead)]));
    assert_eq!(zone(&g, dead), Zone::Hand);
    cast_with(&mut g, dead, first);
    assert_eq!(zone(&g, dead), Zone::Battlefield);
    assert!(!g.objects[dead.0 as usize].finality);
}

#[test]
fn desperate_futurescribe_pumps_or_counters() {
    supported("Desperate Futurescribe");
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Desperate Futurescribe");
    let bear = put(&mut g, 0, "Grizzly Bears");
    to_attacks(&mut g);
    assert_eq!((g.power(bear), counters(&g, bear)), (3, 0));
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Desperate Futurescribe");
    let bear = put(&mut g, 0, "Grizzly Bears");
    opt(&mut g);
    to_attacks(&mut g);
    assert_eq!((g.power(bear), counters(&g, bear)), (3, 1));
}

#[test]
fn surveillance_phantasm_attacks_after_a_scry() {
    supported("Surveillance Phantasm");
    let mut g = game_with(2, 1);
    let ph = put(&mut g, 0, "Surveillance Phantasm");
    to_attacks(&mut g);
    assert!(!may_attack(&g, ph));
    let mut g = game_with(2, 1);
    let ph = put(&mut g, 0, "Surveillance Phantasm");
    opt(&mut g);
    to_attacks(&mut g);
    assert!(may_attack(&g, ph));
}

#[test]
fn mechan_shieldmate_attacks_after_an_artifact_entered() {
    supported("Mechan Shieldmate");
    let mut g = game_with(2, 1);
    let m = put(&mut g, 0, "Mechan Shieldmate");
    to_attacks(&mut g);
    assert!(!may_attack(&g, m));
    let mut g = game_with(2, 1);
    let m = put(&mut g, 0, "Mechan Shieldmate");
    cast(&mut g, 0, "Sol Ring", first);
    to_attacks(&mut g);
    assert!(may_attack(&g, m));
}

#[test]
fn grim_repriser_returns_after_noncombat_damage_to_an_opponent() {
    supported("Grim Repriser");
    let mut g = game_with(4, 2);
    let dead = graveyard(&mut g, 0, "Grim Repriser");
    assert!(!legal(&g, Action::Activate(dead, 0)));
    bolt(&mut g, Target::Player(2));
    assert!(legal(&g, Action::Activate(dead, 0)));
    act(&mut g, Action::Activate(dead, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, dead), Zone::Battlefield);
    assert!(g.objects[dead.0 as usize].finality);
    // Damage to yourself isn't to an opponent.
    let mut g = game_with(2, 1);
    let dead = graveyard(&mut g, 0, "Grim Repriser");
    bolt(&mut g, Target::Player(0));
    assert!(!legal(&g, Action::Activate(dead, 0)));
}

#[test]
fn iron_man_scales_and_draws_after_an_artifact_entered() {
    supported("Iron Man, Master of Machines");
    let mut g = game_with(2, 1);
    let im = put(&mut g, 0, "Iron Man, Master of Machines");
    put(&mut g, 0, "Sol Ring");
    assert_eq!(g.power(im), 2);
    let lib = library(&g, 0);
    attack_seat(&mut g, &[im], 1, first);
    assert_eq!(library(&g, 0), lib);
    let mut g = game_with(2, 1);
    let im = put(&mut g, 0, "Iron Man, Master of Machines");
    cast(&mut g, 0, "Mind Stone", first);
    let lib = library(&g, 0);
    attack_seat(&mut g, &[im], 1, first);
    assert_eq!(library(&g, 0), lib - 1);
}

#[test]
fn ennis_flickers_and_grows_at_the_end_step() {
    supported("Ennis, Debate Moderator");
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let ennis = cast(
        &mut g,
        0,
        "Ennis, Debate Moderator",
        pick(vec![Target::Object(bear)]),
    );
    assert_eq!(zone(&g, bear), Zone::Exile);
    end_turn(&mut g, first);
    assert_eq!(counters(&g, ennis), 1);
    assert_eq!(named(&g, 0, "Grizzly Bears").len(), 1, "back at the end step");
    // Nothing exiled: no counter.
    let mut g = game_with(2, 1);
    let ennis = put(&mut g, 0, "Ennis, Debate Moderator");
    end_turn(&mut g, first);
    assert_eq!(counters(&g, ennis), 0);
}

#[test]
fn living_history_makes_a_spirit_and_pumps_after_a_card_left_the_graveyard() {
    supported("Living History");
    let mut g = game_with(2, 1);
    cast(&mut g, 0, "Living History", first);
    let spirit = tokens(&g, 0, "Spirit");
    assert_eq!(spirit.len(), 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack_seat(&mut g, &[bear], 1, first);
    assert_eq!(g.power(bear), 2);
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Living History");
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.graveyard_left_this_turn[0] = true;
    attack_seat(&mut g, &[bear], 1, pick(vec![Target::Object(bear)]));
    assert_eq!(g.power(bear), 4);
}

#[test]
fn primary_research_returns_and_draws_at_your_end_step() {
    supported("Primary Research");
    let mut g = game_with(2, 1);
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    cast(&mut g, 0, "Primary Research", pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    let lib = library(&g, 0);
    end_turn(&mut g, first);
    assert_eq!(library(&g, 0), lib - 1);
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Primary Research");
    let lib = library(&g, 0);
    end_turn(&mut g, first);
    assert_eq!(library(&g, 0), lib);
}

#[test]
fn west_wind_avatar_sacrifices_for_life_and_draws_on_disappear() {
    supported("West Wind Avatar");
    let mut g = game_with(2, 1);
    let w = put(&mut g, 0, "West Wind Avatar");
    let forest = named(&g, 0, "Forest")[0];
    let lib = library(&g, 0);
    attack_seat(&mut g, &[w], 1, pick(vec![Target::Object(forest)]));
    assert_eq!(zone(&g, forest), Zone::Graveyard);
    assert_eq!(g.players[0].life, 43);
    end_turn(&mut g, first);
    assert_eq!(library(&g, 0), lib - 1, "a permanent left: draw");
    // Declined: nothing.
    let mut g = game_with(2, 1);
    let w = put(&mut g, 0, "West Wind Avatar");
    let lib = library(&g, 0);
    attack_seat(&mut g, &[w], 1, no_or_first);
    assert_eq!(g.players[0].life, 40);
    end_turn(&mut g, no_or_first);
    assert_eq!(library(&g, 0), lib);
}

// ---- the source spell ----

#[test]
fn moment_of_glory_counts_others_only_from_the_graveyard() {
    supported("Moment of Glory");
    let mut g = game_with(2, 2);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Savannah Lions");
    let m = cast(&mut g, 0, "Moment of Glory", pick(vec![Target::Object(a)]));
    assert_eq!((counters(&g, a), counters(&g, b)), (1, 0));
    assert_eq!(zone(&g, m), Zone::Graveyard);
    act(&mut g, Action::CastFlashback(m));
    run(&mut g, pick(vec![Target::Object(a)]));
    assert_eq!((counters(&g, a), counters(&g, b)), (2, 1));
}

#[test]
fn antiquities_on_the_loose_counts_spirits_only_off_flashback() {
    supported("Antiquities on the Loose");
    // Six of each basic: the payer may spend Plains on generic mana, and flashback needs {W}{W}.
    let mut g = game_with(2, 6);
    let c = cast(&mut g, 0, "Antiquities on the Loose", first);
    let s = tokens(&g, 0, "Spirit");
    assert_eq!(s.len(), 2);
    assert!(s.iter().all(|&x| counters(&g, x) == 0));
    act(&mut g, Action::CastFlashback(c));
    run(&mut g, first);
    let s = tokens(&g, 0, "Spirit");
    assert_eq!(s.len(), 4);
    assert_eq!(s.iter().map(|&x| counters(&g, x)).sum::<i32>(), 4);
}

// ---- a target ----

/// Four seats: the draw goes to the non-adjacent controller.
#[test]
fn prophesied_end_gives_a_card_to_the_non_attacking_creatures_controller() {
    supported("Prophesied End");
    let mut g = game_with(4, 1);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let libs: Vec<usize> = (0..4).map(|p| library(&g, p)).collect();
    cast(&mut g, 0, "Prophesied End", pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    let now: Vec<usize> = (0..4).map(|p| library(&g, p)).collect();
    assert_eq!(now, vec![libs[0], libs[1], libs[2] - 1, libs[3]]);
}

#[test]
fn prophesied_end_on_an_attacker_draws_nothing() {
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let pe = hand(&mut g, 0, "Prophesied End");
    declare(&mut g, &[bear], 1, first);
    let lib = library(&g, 0);
    act(&mut g, Action::Cast(pe));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(library(&g, 0), lib);
}

#[test]
fn budding_insurgent_draws_for_a_legendary_enchantment() {
    supported("Budding Insurgent");
    let mut g = game_with(2, 1);
    let b = put(&mut g, 0, "Budding Insurgent");
    let bident = put(&mut g, 1, "Bident of Thassa");
    let lib = library(&g, 0);
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, pick(vec![Target::Object(bident)]));
    assert_eq!(zone(&g, bident), Zone::Graveyard);
    assert_eq!(library(&g, 0), lib - 1);
    let mut g = game_with(2, 1);
    let b = put(&mut g, 0, "Budding Insurgent");
    let ring = put(&mut g, 1, "Sol Ring");
    let lib = library(&g, 0);
    act(&mut g, Action::Activate(b, 0));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(library(&g, 0), lib);
}

#[test]
fn tainted_treats_makes_food_for_mana_value_four_or_less() {
    supported("Tainted Treats");
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 1, "Grizzly Bears");
    cast(&mut g, 0, "Tainted Treats", pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
    let mut g = game_with(2, 2);
    let maw = put(&mut g, 1, "Colossal Dreadmaw");
    cast(&mut g, 0, "Tainted Treats", pick(vec![Target::Object(maw)]));
    assert_eq!(zone(&g, maw), Zone::Graveyard);
    assert!(tokens(&g, 0, "Food").is_empty());
}

#[test]
fn seedship_impact_makes_a_lander_for_mana_value_two_or_less() {
    supported("Seedship Impact");
    let mut g = game_with(2, 1);
    let stone = put(&mut g, 1, "Mind Stone");
    cast(&mut g, 0, "Seedship Impact", pick(vec![Target::Object(stone)]));
    assert_eq!(tokens(&g, 0, "Lander").len(), 1);
    let mut g = game_with(2, 1);
    let hart = put(&mut g, 1, "Burnished Hart");
    cast(&mut g, 0, "Seedship Impact", pick(vec![Target::Object(hart)]));
    assert_eq!(zone(&g, hart), Zone::Graveyard);
    assert!(tokens(&g, 0, "Lander").is_empty());
}

#[test]
fn wakandan_royal_guard_doubles_for_another_hero() {
    supported("Wakandan Royal Guard");
    let mut g = game_with(2, 1);
    let hero = put(&mut g, 0, "Valeria Richards, Precocious");
    cast(
        &mut g,
        0,
        "Wakandan Royal Guard",
        pick(vec![Target::Object(hero)]),
    );
    assert_eq!(counters(&g, hero), 2);
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    cast(
        &mut g,
        0,
        "Wakandan Royal Guard",
        pick(vec![Target::Object(bear)]),
    );
    assert_eq!(counters(&g, bear), 1);
    // Itself (a Hero) isn't another Hero.
    let mut g = game_with(2, 1);
    let w = hand(&mut g, 0, "Wakandan Royal Guard");
    cast_with(&mut g, w, pick(vec![Target::Object(w)]));
    assert_eq!(counters(&g, w), 1);
}

#[test]
fn ingenious_leonin_gives_a_cat_first_strike() {
    supported("Ingenious Leonin");
    // Six of each basic: two activations, each needing {W} after the payer's generic picks.
    let mut g = game_with(2, 6);
    let leo = put(&mut g, 0, "Ingenious Leonin");
    let lions = put(&mut g, 0, "Savannah Lions");
    let bear = put(&mut g, 0, "Grizzly Bears");
    declare(&mut g, &[lions, bear], 1, first);
    act(&mut g, Action::Activate(leo, 0));
    run(&mut g, pick(vec![Target::Object(lions)]));
    assert_eq!(counters(&g, lions), 1);
    assert!(g.keywords(lions).has(Keywords::FIRST_STRIKE));
    act(&mut g, Action::Activate(leo, 0));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(counters(&g, bear), 1);
    assert!(!g.keywords(bear).has(Keywords::FIRST_STRIKE));
}

// ---- library and graveyard ----

#[test]
fn risen_reef_puts_a_land_onto_the_battlefield_tapped_or_into_hand() {
    supported("Risen Reef");
    let mut g = game_with(2, 1);
    let land = top(&mut g, 0, "Forest");
    cast(&mut g, 0, "Risen Reef", yes_or_first);
    assert_eq!(zone(&g, land), Zone::Battlefield);
    assert!(tapped(&g, land));
    let mut g = game_with(2, 1);
    let land = top(&mut g, 0, "Forest");
    cast(&mut g, 0, "Risen Reef", no_or_first);
    assert_eq!(zone(&g, land), Zone::Hand);
    let mut g = game_with(2, 1);
    let bear = top(&mut g, 0, "Grizzly Bears");
    cast(&mut g, 0, "Risen Reef", yes_or_first);
    assert_eq!(zone(&g, bear), Zone::Hand);
}

#[test]
fn matter_reshaper_puts_a_small_permanent_onto_the_battlefield() {
    supported("Matter Reshaper");
    let mut g = game_with(2, 1);
    let m = put(&mut g, 0, "Matter Reshaper");
    let ring = top(&mut g, 0, "Sol Ring");
    bolt(&mut g, Target::Object(m));
    assert_eq!(zone(&g, ring), Zone::Battlefield);
    let mut g = game_with(2, 1);
    let m = put(&mut g, 0, "Matter Reshaper");
    let maw = top(&mut g, 0, "Colossal Dreadmaw");
    bolt(&mut g, Target::Object(m));
    assert_eq!(zone(&g, maw), Zone::Hand);
}

#[test]
fn temporal_conqueror_returns_a_land_or_makes_a_treasure() {
    supported("Temporal Conqueror");
    let mut g = game_with(2, 1);
    let c = hand(&mut g, 0, "Temporal Conqueror");
    let h = hand_size(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(
        hand_size(&g, 0),
        h,
        "the Conqueror left, a milled Plains came back"
    );
    assert!(tokens(&g, 0, "Treasure").is_empty());
    let mut g = game_with(2, 1);
    library_of(&mut g, 0, "Grizzly Bears", 10);
    cast(&mut g, 0, "Temporal Conqueror", first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn roots_of_wisdom_returns_a_land_or_elf_else_draws() {
    supported("Roots of Wisdom");
    let mut g = game_with(2, 1);
    library_of(&mut g, 0, "Llanowar Elves", 10);
    let c = hand(&mut g, 0, "Roots of Wisdom");
    let h = hand_size(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_size(&g, 0), h, "Roots left, an Elf came back");
    assert!(g.players[0]
        .hand
        .iter()
        .any(|&c| g.def_of(c).name == "Llanowar Elves"));
    let mut g = game_with(2, 1);
    library_of(&mut g, 0, "Grizzly Bears", 10);
    let lib = library(&g, 0);
    cast(&mut g, 0, "Roots of Wisdom", first);
    assert_eq!(library(&g, 0), lib - 4, "mill three, then draw");
}

// ---- sacrifices ----

#[test]
fn entrust_the_spark_trades_a_planeswalker_for_one_from_the_library() {
    supported("Entrust the Spark");
    let mut g = game_with(2, 1);
    let ajani = put(&mut g, 0, "Ajani Goldmane");
    g.objects[ajani.0 as usize].loyalty = 4;
    let tamiyo = top(&mut g, 0, "Tamiyo, Field Researcher");
    cast(
        &mut g,
        0,
        "Entrust the Spark",
        pick(vec![Target::Object(ajani), Target::Object(tamiyo)]),
    );
    assert_eq!(zone(&g, ajani), Zone::Graveyard);
    assert_eq!(zone(&g, tamiyo), Zone::Battlefield);
    // No planeswalker: nothing is asked and nothing happens.
    let mut g = game_with(2, 1);
    let tamiyo = top(&mut g, 0, "Tamiyo, Field Researcher");
    let mut asked = false;
    cast(&mut g, 0, "Entrust the Spark", |g: &Game| {
        asked |= g.decision.is_some();
        first(g)
    });
    assert!(!asked);
    assert_eq!(zone(&g, tamiyo), Zone::Library);
}

#[test]
fn larval_scoutlander_sacrifices_a_land_for_two_basics() {
    supported("Larval Scoutlander");
    let mut g = game_with(2, 1);
    let island = named(&g, 0, "Island")[0];
    let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
    cast(
        &mut g,
        0,
        "Larval Scoutlander",
        pick(vec![Target::Object(island)]),
    );
    assert_eq!(zone(&g, island), Zone::Graveyard);
    assert_eq!(g.permanents(0).filter(|&x| g.types_of(x).land).count(), lands + 1);
}

/// Four seats: every opponent sacrifices.
#[test]
fn winter_sacrifices_and_each_opponent_sacrifices() {
    supported("Winter, Tormented Loner");
    let mut g = game_with(4, 1);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs: Vec<ObjId> = (1..4).map(|q| put(&mut g, q, "Grizzly Bears")).collect();
    let w = cast(
        &mut g,
        0,
        "Winter, Tormented Loner",
        pick(vec![Target::Object(mine)]),
    );
    assert_eq!(zone(&g, mine), Zone::Graveyard);
    assert!(theirs.iter().all(|&c| zone(&g, c) == Zone::Graveyard));
    assert_eq!(g.power(w), 1, "a creature card in your graveyard");
}

#[test]
fn general_traag_sacrifices_another_artifact_to_deal_four() {
    supported("General Traag, Heart of Stone");
    let mut g = game_with(2, 2);
    let ring = put(&mut g, 0, "Sol Ring");
    let maw = put(&mut g, 1, "Colossal Dreadmaw");
    cast(
        &mut g,
        0,
        "General Traag, Heart of Stone",
        pick(vec![Target::Object(ring), Target::Object(maw)]),
    );
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(g.objects[maw.0 as usize].damage, 4);
    // Nothing else: no question (Traag itself isn't "another").
    let mut g = game_with(2, 2);
    let mut asked = false;
    cast(&mut g, 0, "General Traag, Heart of Stone", |g: &Game| {
        asked |= g.decision.is_some();
        first(g)
    });
    assert!(!asked);
}

#[test]
fn gastal_blockbuster_sacrifices_a_vehicle_to_destroy_an_artifact() {
    supported("Gastal Blockbuster");
    let mut g = game_with(2, 1);
    let shredder = put(&mut g, 0, "Hedge Shredder");
    let ring = put(&mut g, 1, "Sol Ring");
    cast(
        &mut g,
        0,
        "Gastal Blockbuster",
        pick(vec![Target::Object(shredder), Target::Object(ring)]),
    );
    assert_eq!(zone(&g, shredder), Zone::Graveyard);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
}

#[test]
fn selfcraft_mechan_sacrifices_an_artifact_for_a_counter_and_a_card() {
    supported("Selfcraft Mechan");
    let mut g = game_with(2, 1);
    let ring = put(&mut g, 0, "Sol Ring");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lib = library(&g, 0);
    cast(
        &mut g,
        0,
        "Selfcraft Mechan",
        pick(vec![Target::Object(ring), Target::Object(bear)]),
    );
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(counters(&g, bear), 1);
    assert_eq!(library(&g, 0), lib - 1);
}

/// Four seats: each opponent loses the sacrificed creature's power.
#[test]
fn xathrid_demon_sacrifices_or_hurts_you() {
    supported("Xathrid Demon");
    let mut g = game_with(4, 1);
    let demon = put(&mut g, 0, "Xathrid Demon");
    let maw = put(&mut g, 0, "Colossal Dreadmaw");
    advance_with(
        &mut g,
        |g| g.turn > 3 && g.active == 0 && g.step == Step::Main1,
        pick(vec![Target::Object(maw)]),
    );
    assert_eq!(zone(&g, maw), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 34, 34, 34]);
    assert!(!tapped(&g, demon));
    let mut g = game_with(2, 1);
    let demon = put(&mut g, 0, "Xathrid Demon");
    advance(&mut g, |g| g.turn > 3 && g.active == 0 && g.step == Step::Main1);
    assert!(tapped(&g, demon));
    assert_eq!(life(&g), vec![33, 40]);
}

#[test]
fn gowron_draws_for_a_sacrificed_klingon() {
    supported("Gowron, Eager for Battle");
    let mut g = game_with(2, 1);
    let gowron = put(&mut g, 0, "Gowron, Eager for Battle");
    let worf = put(&mut g, 0, "Worf, Son of Mogh");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let lib = library(&g, 0);
    act(&mut g, Action::ActivateWith(gowron, 0, worf));
    run(&mut g, first);
    assert_eq!(zone(&g, worf), Zone::Graveyard);
    assert!(g.keywords(gowron).has(Keywords::TRAMPLE));
    assert_eq!((library(&g, 0), g.players[0].life), (lib - 1, 39));
    assert_eq!(counters(&g, gowron), 1, "another creature died");
    act(&mut g, Action::ActivateWith(gowron, 0, bear));
    run(&mut g, first);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!((library(&g, 0), g.players[0].life), (lib - 1, 39));
}

/// A changeling is every creature type, so it was a Klingon as it was sacrificed.
#[test]
fn gowron_draws_for_a_sacrificed_changeling() {
    supported("Gowron, Eager for Battle");
    let mut g = game_with(2, 1);
    let gowron = put(&mut g, 0, "Gowron, Eager for Battle");
    let entity = put(&mut g, 0, "Mirror Entity");
    let lib = library(&g, 0);
    act(&mut g, Action::ActivateWith(gowron, 0, entity));
    run(&mut g, first);
    assert_eq!(zone(&g, entity), Zone::Graveyard);
    assert_eq!((library(&g, 0), g.players[0].life), (lib - 1, 39));
}

#[test]
fn quickling_returns_another_creature_or_is_sacrificed() {
    supported("Quickling");
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let q = cast(&mut g, 0, "Quickling", pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Hand);
    assert_eq!(zone(&g, q), Zone::Battlefield);
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 0, "Grizzly Bears");
    let q = cast(&mut g, 0, "Quickling", no_or_first);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(zone(&g, q), Zone::Graveyard);
    // Nothing else to return: sacrificed without a question.
    let mut g = game_with(2, 1);
    let q = cast(&mut g, 0, "Quickling", yes_or_first);
    assert_eq!(zone(&g, q), Zone::Graveyard);
}

#[test]
fn demon_wall_attacks_with_a_counter() {
    supported("Demon Wall");
    let mut g = game_with(2, 2);
    let w = put(&mut g, 0, "Demon Wall");
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, first);
    assert_eq!(counters(&g, w), 2);
    to_attacks(&mut g);
    assert!(may_attack(&g, w));
    let mut g = game_with(2, 1);
    let w = put(&mut g, 0, "Demon Wall");
    to_attacks(&mut g);
    assert!(!may_attack(&g, w));
}

#[test]
fn hellish_sideswipe_draws_when_a_vehicle_was_sacrificed() {
    supported("Hellish Sideswipe");
    let mut g = game_with(2, 1);
    let shredder = put(&mut g, 0, "Hedge Shredder");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let lib = library(&g, 0);
    let c = hand(&mut g, 0, "Hellish Sideswipe");
    let with = Action::CastWith(c, shredder);
    assert!(legal(&g, with));
    act(&mut g, with);
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, shredder), Zone::Graveyard);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(library(&g, 0), lib - 1);
    let mut g = game_with(2, 1);
    let ring = put(&mut g, 0, "Sol Ring");
    let bear = put(&mut g, 1, "Grizzly Bears");
    let lib = library(&g, 0);
    let c = hand(&mut g, 0, "Hellish Sideswipe");
    act(&mut g, Action::CastWith(c, ring));
    run(&mut g, pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(library(&g, 0), lib);
}

#[test]
fn deathgorge_scavenger_gains_for_a_creature_card_or_grows_for_another() {
    supported("Deathgorge Scavenger");
    let mut g = game_with(2, 1);
    let bear = graveyard(&mut g, 1, "Grizzly Bears");
    cast(
        &mut g,
        0,
        "Deathgorge Scavenger",
        pick(vec![Target::Object(bear)]),
    );
    assert_eq!(zone(&g, bear), Zone::Exile);
    assert_eq!(g.players[0].life, 42);
    let mut g = game_with(2, 1);
    let bolt_card = graveyard(&mut g, 1, "Lightning Bolt");
    let d = cast(
        &mut g,
        0,
        "Deathgorge Scavenger",
        pick(vec![Target::Object(bolt_card)]),
    );
    assert_eq!(zone(&g, bolt_card), Zone::Exile);
    assert_eq!((g.players[0].life, g.power(d)), (40, 4));
}

#[test]
fn sold_out_makes_a_clue_for_a_damaged_creature() {
    supported("Sold Out");
    let mut g = game_with(2, 2);
    let maw = put(&mut g, 1, "Colossal Dreadmaw");
    bolt(&mut g, Target::Object(maw));
    cast(&mut g, 0, "Sold Out", pick(vec![Target::Object(maw)]));
    assert_eq!(zone(&g, maw), Zone::Exile);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 1, "Grizzly Bears");
    cast(&mut g, 0, "Sold Out", pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Exile);
    assert!(tokens(&g, 0, "Clue").is_empty());
}

/// Four seats: the undamaged creature's non-adjacent controller draws two.
#[test]
fn fallers_faithful_gives_two_cards_for_an_undamaged_creature() {
    supported("Faller's Faithful");
    let mut g = game_with(4, 1);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let libs: Vec<usize> = (0..4).map(|p| library(&g, p)).collect();
    cast(&mut g, 0, "Faller's Faithful", pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    let now: Vec<usize> = (0..4).map(|p| library(&g, p)).collect();
    assert_eq!(now, vec![libs[0], libs[1], libs[2] - 2, libs[3]]);
    let mut g = game_with(2, 2);
    let maw = put(&mut g, 1, "Colossal Dreadmaw");
    bolt(&mut g, Target::Object(maw));
    let lib = library(&g, 1);
    cast(&mut g, 0, "Faller's Faithful", pick(vec![Target::Object(maw)]));
    assert_eq!(zone(&g, maw), Zone::Graveyard);
    assert_eq!(library(&g, 1), lib);
}

#[test]
fn depressurize_destroys_only_at_zero_power() {
    supported("Depressurize");
    let mut g = game_with(2, 1);
    let bear = put(&mut g, 1, "Grizzly Bears");
    cast(&mut g, 0, "Depressurize", pick(vec![Target::Object(bear)]));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    let mut g = game_with(2, 1);
    let maw = put(&mut g, 1, "Colossal Dreadmaw");
    cast(&mut g, 0, "Depressurize", pick(vec![Target::Object(maw)]));
    assert_eq!(zone(&g, maw), Zone::Battlefield);
    assert_eq!(g.power(maw), 3);
}

#[test]
fn sound_the_trumpets_recruits_off_a_cheap_spell() {
    supported("Sound the Trumpets");
    for (spell, recruits) in [("Grizzly Bears", true), ("Colossal Dreadmaw", false)] {
        let mut g = game_with(2, 2);
        let theirs = g.add_card(1, cid(spell), Zone::Hand);
        let mine = hand(&mut g, 0, "Sound the Trumpets");
        // Seat 1 casts on its own turn; seat 0 answers.
        advance(&mut g, |g| {
            g.active == 1 && g.step == Step::Main1 && g.pending == Pending::Priority(1)
        });
        act(&mut g, Action::Cast(theirs));
        while g.pending != Pending::Priority(0) {
            let a = if matches!(g.pending, Pending::Priority(_)) {
                Action::PassPriority
            } else {
                first(&g)
            };
            act(&mut g, a);
        }
        let hand_before = hand_size(&g, 0);
        let gy_before = g.players[0].graveyard.len();
        act(&mut g, Action::Cast(mine));
        run(&mut g, pick(vec![Target::Object(theirs)]));
        assert_eq!(zone(&g, theirs), Zone::Graveyard, "{spell}");
        // Recruit draws then discards one: the hand is one smaller (Sound the Trumpets left it).
        assert_eq!(hand_size(&g, 0), hand_before - 1, "{spell}");
        // Sound the Trumpets, plus the discarded card if it recruited.
        let drew = g.players[0].graveyard.len() == gy_before + 2;
        assert_eq!(drew, recruits, "{spell}");
    }
}

#[test]
fn every_lane_w5_branch_card_is_supported() {
    for name in bolt_cards::scripts::W5_BRANCH_SCRIPTED {
        supported(name);
    }
    // Still parked (each needs more than these pieces):
    // H.M.S. Bounty, Unlikely Timeship: [needs:branch] extra turn if you control a Whale and haven't begun an
    // extra turn this game.
    // Peace in Our Time: [needs:branch] each player's beginning of combat: may draw, then can't attack, and a
    // peace counter.
    // Erica Ortegas, Plucky Pilot: [needs:branch] delayed return — "if you do, return a land you control at
    // the next end step".
    // Ebony Fly: [needs:branch] you may have the source become an X/X Insect artifact creature with flying, X
    // the roll (kept).
    // Lyra, Tolarian Archangel: [needs:branch] an end-step trigger only if you drew three or more cards this
    // turn, and "until end of turn, whenever Lyra deals combat damage to a player, draw two cards".
    // Padeem, Consul of Innovation: [needs:branch] greatest-mana-value artifact condition.
    // Vindictive Triumph: [needs:branch] exile then conditional return — by mana value, tapped under your
    // control, exiled at the next end step.
    // Trenzalore Clocktower: [needs:branch] twelve time counters; Time Lord condition.
    // Command the Stage: [needs:branch] "if an opponent was dealt noncombat damage last turn", and a counter
    // on each other Wizard token (the Cadet token now exists).
    // Kiora of Salt and Sand: [needs:branch] "if you've activated a loyalty ability this turn".
    // Seven of Nine, Tertiary Adjunct: [needs:branch] reflexive on a nonland discard; charge counters on up
    // to one artifact.
    // Teyo, Diamondblade Mage: [needs:branch] a loyalty counter on the target "if it's a planeswalker" (no
    // planeswalker check on a slot).
    // Will of the Sultai: [needs:branch] both modes if you control a commander as you cast it.
    // Will of the Temur: [needs:branch] both modes with a commander; copy except a 4/4 Dragon.
    // Grab the Prize: [needs:branch] no condition on the discarded card being a nonland card.
    // Thirst for Meaning: [needs:branch] discard two unless you discard an enchantment.
    // Part in Friendship: [needs:branch] reveal until a creature; battlefield if its mana value is at most
    // your lands, else hand.
    // Act of Authority: [needs:branch] if you do, its controller gains control of this.
    // Old Fat Spider Can't See Me: [needs:branch] saga duration — hexproof and damage prevention for as long
    // as the Saga remains.
    // Silvan Reveler: [needs:branch] "If you discard a land card this way, put it onto the battlefield
    // tapped"; may pay to return from graveyard on landfall.
    // The Black Arrow: [needs:branch] destroy it if a Dragon is dealt damage this way.
    // Vow to Erebor: [needs:branch] may attach an Equipment to the target if it's a Dwarf — a non-target
    // Equipment you choose.
    // Bruce Banner // The Incredible Hulk: [needs:branch] enrage extra combat if attacking — untap and an
    // additional combat phase after this phase.
    // Daredevil, Man Without Fear: [needs:branch] exile the top card on attack: +2/+1 only if it's a Hero,
    // playable this turn.
    // Origin of the Avengers: [needs:branch] put a Hero creature card with mana value 3 or less from hand,
    // else draw.
    // Evil's Thrall: [needs:branch] Villain-with-greater-mana-value check for "until the end of your next
    // turn" control.
    // Iron Lad, Diverging Destiny: [needs:branch] look at the top card any time; reveal it and draw if it's
    // an artifact card.
    // Savai Thundermane: [needs:branch] whenever you cycle, may pay {2}; reflexive damage and life.
    // Poison the Cup: [needs:branch] scry 2 if this spell was foretold.
    // K'un-Lun Warrior: [needs:branch] may sacrifice an artifact or discard a card — "If you do, draw a
    // card".
    // Joined Researchers // Secret Rendezvous: [needs:branch] cards-in-hand comparison condition: no "if an
    // opponent has more cards in hand than you".
    // Protection Racket: [needs:branch] each opponent may pay life.
    // Multiclass Baldric: [needs:branch] keywords by party roles; full-party prevention.
    // Tenza, Godo's Maul: [needs:branch] extra bonus if legendary, trample if red.
    // Elemental Mascot: [needs:branch] opus — an extra effect in the same trigger if five or more mana was
    // spent.
    // Follow the Lumarets: [needs:branch] may take two creature and/or land cards instead of one if you
    // gained life this turn.
    // Chrome Courier: [needs:branch] reveal two, one to hand and one to the graveyard, 3 life if an artifact
    // went to hand.
    // Akoum Hellkite: [needs:branch] landfall damage 2 instead of 1 if that land (the trigger's land, not a
    // slot) is a Mountain.
    // Provoke the Trolls: [needs:branch] +5/+0 only if a creature was dealt damage this way.
    // Technodrome: [needs:branch] already scripted by lane w5_post1 (its park is stale).
    // Courier of Comestibles: [needs:branch] search for a Food card, else create a Food token.
    // Fugitive Droid: [needs:branch] can't be blocked if an artifact entered under your control this turn;
    // counter a spell that targets an artifact or creature you control.
    // Koya, Death from Above: [needs:branch] an exiled card returns at the next end step unless you pay
    // {3}{B}.
    // Pizza Face, Gastromancer: [needs:branch] disappear — counters on a target that becomes a 0/0 Mutant
    // creature.
    // Manhole Missile: [needs:branch] may put a card from your hand on the bottom of your library; if you do,
    // draw.
    // Dose of Dawnglow: [needs:branch] conditional mandatory blight — no "blight N if it isn't your main
    // phase" on a spell.
    // Gutsplitter Gang: [needs:branch] a "may blight, else" branch: MayBlightThen only runs the "if you do".
    // Illusion Spinners: [needs:branch] flash if you control a Faerie — core has only the Human version.
    // Meanders Guide: [needs:branch] may tap another untapped Merfolk, then a reflexive return.
    // Marauding Raptor: [needs:branch] deals 2 damage to each other creature that enters; +2/+0 if a Dinosaur
    // was dealt damage this way.
    // Chaos Spewer: [needs:branch] "if you don't pay, blight 2" — a declined payment can only stop.
    // Combustion Man: [needs:branch] "unless its controller has it deal damage to them" — no Decision for the
    // target's controller to take the damage instead.
    // Unlucky Cabbage Merchant: [needs:branch] "if you search your library this way": nothing puts the source
    // on the bottom of the library only after the search is made.
    // Earth Rumble Wrestlers: [needs:branch] a "you control a land creature or a land entered this turn"
    // static condition.
    // Fire Nation Cadets: [needs:branch] "as long as a Lesson card is in your graveyard" — no such condition.
    // Rocket-Powered Goblin Glider: [needs:branch] an "if it was cast from your graveyard" condition for an
    // enters trigger.
    // Spider-Man 2099: [needs:branch] cast restriction by turn number — also needs "played a land or cast a
    // spell from outside your hand this turn".
    // Rhino, Barreling Brute: [needs:branch] condition on casting a spell with mana value 4 or greater this
    // turn — no such condition.
    // Sandman's Quicksand: [needs:branch] another effect if the mayhem cost was paid.
    // Wisecrack: [needs:branch] "if that creature is attacking" rider with damage to its controller — no such
    // condition or effect.
    // Doc Ock, Sinister Scientist: [needs:branch] already scripted by lane w5_post1 (its park is stale).
    // Skyward Spider: [needs:branch] "as long as it's modified" static condition — modified is only a scope
    // for your creatures.
    // Zero Point Ballad: [needs:branch] destroy all creatures with toughness X or less; if X is 6 or more,
    // return a creature card put into a graveyard this way.
    // Alpharael, Dreaming Acolyte: [needs:branch] discard two cards unless you discard an artifact card (only
    // the creature-card version exists).
    // Lithobraking: [needs:branch] may sacrifice an artifact as an effect — only artifact-or-creature exists.
    // Pulsar Squadron Ace: [needs:branch] a counter if no card was taken, with the rest on the bottom at
    // random — LookRest::GraveyardElseCounter only bins the rest.
    // Systems Override: [needs:branch] "if it's a Spacecraft, ten charge counters, removed at end step" — no
    // such effect.
    // Unravel: [needs:branch] mana spent compared with a target spell's mana value — no such condition.
    // Vaultguard Trooper: [needs:branch] "two or more tapped creatures" condition — and
    // discard-hand-then-draw-two.
    // Orbital Plunge: [needs:branch] excess damage rider on fixed damage — only DamageXExcessTokens checks
    // it.
    // Nibelheim Aflame: [needs:branch] power as damage to each other creature (only the version that also
    // hits opponents); also "if cast from a graveyard" discard and draw.
    // Summoner's Grimoire: [needs:branch] put a creature card from hand onto the battlefield, tapped and
    // attacking if it's an enchantment card.
    // Tellah, Great Sage: [needs:branch] riders on the mana spent to cast the triggering spell — no
    // four-or-more and eight-or-more steps in one trigger.
    // Vaan, Street Thief: [needs:branch] cast the exiled card or else create a Treasure; also a trigger on
    // casting a spell you don't own.
    // Venat, Heart of Hydaelyn // Hydaelyn, the Mothercrystal: [needs:branch] back: the target gains
    // indestructible until your next turn; "if that creature is legendary".
    // Eden, Seat of the Sanctum: [needs:branch] "you may sacrifice this land. When you do" reflexive trigger
    // — no effect makes the sacrifice optional before Reflexive.
    // Sidequest: Catch a Fish // Cooking Campsite: [needs:branch] look at the top card, you may take an
    // artifact or creature card; if you do, a Food and transform.
    // Sidequest: Hunt the Mark // Yiazmat, Ultimate Mark: [needs:branch] "a creature died under an opponent's
    // control" condition — only yours or anyone's.
    // The Emperor of Palamecia // The Lord Master of Hell: [needs:branch] four or more mana spent; back's
    // Starfall count.
    // The Final Days: [needs:branch] cast from a graveyard: X of them instead, X the creature cards in your
    // graveyard.
    // Ultros, Obnoxious Octopus: [needs:branch] noncreature-cast trigger with a mana-spent condition —
    // ManaSpentToCastAtLeast works only with every-spell triggers.
    // Retrieve the Esper: [needs:branch] counters on the token if cast from a graveyard.
    // Demonic Junker: [needs:branch] a rider on a creature you controlled being destroyed this way — no such
    // condition after destroying.
    // Guidelight Pathmaker: [needs:branch] search for an artifact card: onto the battlefield if its mana
    // value is 2 or less, otherwise to hand.
    // Finale of Revelation: [needs:branch] shuffle your graveyard into your library before the draw only if X
    // is 10 or more (draw X, untap up to five lands, no maximum hand size and the exile all exist).
    // Garna, Bloodfist of Keld: [needs:branch] whether the dying creature was attacking — no such condition.
    // Syncopate: [needs:branch] counter unless they pay {X}, then exile — CounterUnlessPaysX puts it into the
    // graveyard.
}

#[test]
fn only_lane_w5_branch_cards_use_the_branch_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_BRANCH_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_branch != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.mana_ext.w3c_d,
                    f.enters_counters,
                    f.lp_pb
                );
                s.contains("LaneW5cBranch") || s.contains("W5cBranch(")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane branch's pieces",
                d.name
            );
        }
    }
}
