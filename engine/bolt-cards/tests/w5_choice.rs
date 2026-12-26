//! Cards push 5, round 2, core lane choice: the cards its pieces unlock (src/scripts/w5_choice.rs).
//! Helpers copied from tests/w5_meta6.rs.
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

/// Player 0 with exactly these lands (no others), two seats unless `n`.
fn with_lands(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for l in lands {
        put(&mut g, 0, l);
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

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !tapped(g, x))
        .count()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

fn obj(x: ObjId) -> Target {
    Target::Object(x)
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

fn cast(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn can_activate(g: &Game, id: ObjId, n: usize) -> bool {
    g.legal_actions().contains(&Action::Activate(id, n))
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

/// Declares the attackers (at seat 1) and stops with priority in the declare attackers step.
fn attack(g: &mut Game, who: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, 1)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

// ---- converge ----

fn kind(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].kind_counters
}

fn lib(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// The first legal action that isn't `No`.
fn not_no(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter().copied().find(|&a| a != Action::No).unwrap_or(l[0])
}

/// Passes priority until `done`.
fn pass_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

fn is_pick(g: &Game, x: ObjId) -> bool {
    g.legal_actions().contains(&Action::Pick(x))
}

fn empty_hand(g: &mut Game, p: usize) {
    for c in g.players[p].hand.clone() {
        g.move_card(c, Zone::Library);
    }
}

fn decide_with(a: Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&a) {
            a
        } else {
            l[0]
        }
    }
}

/// Starts `p`'s turn `turn` and stops in their first main phase.
fn turn_of(g: &mut Game, turn: u32, p: usize) {
    g.start_turn(turn, p);
    while g.step != Step::Main1 || !matches!(g.pending, Pending::Priority(q) if q == p) {
        act(g, Action::PassPriority);
    }
}

fn keyword_modes(g: &Game) -> Vec<Action> {
    g.legal_actions()
}

// ---- Dahar Master ----

#[test]
fn dahar_master_sacrifices_a_nonland_permanent_then_deals_two() {
    let mut g = game_with(2, 2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let dahar = hand(&mut g, 0, "Dahar Master");
    act(&mut g, Action::Cast(dahar));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    assert!(lands.iter().all(|&l| !is_pick(&g, l)), "nonland");
    assert!(!is_pick(&g, dahar), "another");
    act(&mut g, Action::Pick(bears));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(life(&g)[1], 38);
}

#[test]
fn dahar_master_declined_deals_nothing() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Grizzly Bears");
    let dahar = hand(&mut g, 0, "Dahar Master");
    act(&mut g, Action::Cast(dahar));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::No);
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g)[1], 40);
}

// ---- Hungering Puppetbeast ----

#[test]
fn hungering_puppetbeast_makes_a_heartwood_and_gains_the_chosen_keyword() {
    let mut g = game_with(2, 2);
    let beast = hand(&mut g, 0, "Hungering Puppetbeast");
    cast(&mut g, beast, first);
    let wood = tokens(&g, 0, "Heartwood");
    assert_eq!(wood.len(), 1);
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(beast, 0, beast)),
        "another artifact"
    );
    act(&mut g, Action::ActivateWith(beast, 0, wood[0]));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(
        g.legal_actions(),
        vec![Action::Mode(0), Action::Mode(1), Action::Mode(2)]
    );
    act(&mut g, Action::Mode(2));
    run(&mut g, first);
    assert_eq!(counters(&g, beast), 1);
    assert!(g.keywords(beast).has(Keywords::HASTE));
    assert!(!g.keywords(beast).has(Keywords::TRAMPLE));
}

// ---- Clash of Elements ----

#[test]
fn clash_of_elements_owner_puts_it_on_top_and_takes_two_at_four_seats() {
    let mut g = game_with(4, 2);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let clash = hand(&mut g, 0, "Clash of Elements");
    act(&mut g, Action::Cast(clash));
    run(&mut g, |g: &Game| {
        if let Some(Decision::LpPbAsk { player, .. }) = &g.decision {
            assert_eq!(*player, 2, "its owner chooses");
            return Action::Yes;
        }
        pick(vec![obj(bears)])(g)
    });
    assert_eq!(zone(&g, bears), Zone::Library);
    assert_eq!(*g.players[2].library.last().unwrap(), bears);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn clash_of_elements_owner_declines_and_it_goes_to_the_bottom() {
    let mut g = game_with(4, 2);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let clash = hand(&mut g, 0, "Clash of Elements");
    act(&mut g, Action::Cast(clash));
    run(&mut g, |g: &Game| {
        if matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
            return Action::No;
        }
        pick(vec![obj(bears)])(g)
    });
    assert_eq!(g.players[2].library[0], bears);
    assert_eq!(life(&g), vec![40, 40, 40, 40]);
}

// ---- Wreck and Rebuild ----

#[test]
fn wreck_and_rebuild_mills_then_may_put_a_land_from_the_graveyard_tapped() {
    let mut g = game_with(2, 2);
    let forest = graveyard(&mut g, 0, "Forest");
    let w = hand(&mut g, 0, "Wreck and Rebuild");
    let gy = g.players[0].graveyard.len();
    act(&mut g, Action::CastModal(w, 1));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(forest)) {
            assert!(l.contains(&Action::No), "you may");
            return Action::Pick(forest);
        }
        l[0]
    });
    assert_eq!(zone(&g, forest), Zone::Battlefield);
    assert!(tapped(&g, forest));
    assert_eq!(
        g.players[0].graveyard.len(),
        gy - 1 + 5 + 1,
        "five milled, the spell, the land out"
    );
}

#[test]
fn wreck_and_rebuild_destroys_an_artifact_or_enchantment() {
    let mut g = game_with(2, 2);
    let ring = put(&mut g, 1, "Sol Ring");
    let w = hand(&mut g, 0, "Wreck and Rebuild");
    act(&mut g, Action::CastModal(w, 0));
    run(&mut g, pick(vec![obj(ring)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
}

// ---- Hunter's Axe ----

#[test]
fn hunters_axe_attacker_gains_trample_or_deathtouch() {
    let mut g = game_with(2, 2);
    let axe = put(&mut g, 0, "Hunter's Axe");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let zcc = g.objects[bears.0 as usize].zcc;
    g.objects[axe.0 as usize].attached_to = Some((bears, zcc));
    assert_eq!(g.power(bears), 4);
    attack(&mut g, &[bears]);
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
    act(&mut g, Action::Mode(1));
    run(&mut g, first);
    assert!(g.keywords(bears).has(Keywords::DEATHTOUCH));
    assert!(!g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn hunters_axe_gone_before_resolution_still_grants_the_attacker() {
    let mut g = game_with(2, 2);
    let axe = put(&mut g, 0, "Hunter's Axe");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let zcc = g.objects[bears.0 as usize].zcc;
    g.objects[axe.0 as usize].attached_to = Some((bears, zcc));
    attack(&mut g, &[bears]);
    assert!(!g.items.is_empty() || !g.triggered.is_empty());
    g.move_card(axe, Zone::Graveyard);
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    act(&mut g, Action::Mode(0));
    run(&mut g, first);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn hunters_axe_stolen_creature_asks_its_new_controller_at_four_seats() {
    let mut g = game_with(4, 2);
    let axe = put(&mut g, 1, "Hunter's Axe");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let zcc = g.objects[bears.0 as usize].zcc;
    g.objects[axe.0 as usize].attached_to = Some((bears, zcc));
    g.objects[bears.0 as usize].controller = 2; // stolen before seat 2's turn
    turn_of(&mut g, 4, 2);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(bears, 0));
    act(&mut g, Action::FinishAttacks);
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert!(
        matches!(g.decision, Some(Decision::LpPbAsk { player: 2, .. })),
        "the creature's controller"
    );
    act(&mut g, Action::Mode(0));
    run(&mut g, first);
    assert!(g.keywords(bears).has(Keywords::TRAMPLE));
}

#[test]
fn hunters_axe_attacker_without_abilities_does_not_trigger() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Dress Down");
    let axe = put(&mut g, 0, "Hunter's Axe");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let zcc = g.objects[bears.0 as usize].zcc;
    g.objects[axe.0 as usize].attached_to = Some((bears, zcc));
    attack(&mut g, &[bears]);
    run(&mut g, |g: &Game| {
        assert!(
            !matches!(g.decision, Some(Decision::LpPbAsk { .. })),
            "no granted trigger"
        );
        first(g)
    });
    assert!(!g.keywords(bears).has(Keywords::TRAMPLE));
    assert!(!g.keywords(bears).has(Keywords::DEATHTOUCH));
}

#[test]
fn hunters_axe_blinked_attacker_gets_nothing() {
    let mut g = game_with(2, 2);
    let axe = put(&mut g, 0, "Hunter's Axe");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let zcc = g.objects[bears.0 as usize].zcc;
    g.objects[axe.0 as usize].attached_to = Some((bears, zcc));
    attack(&mut g, &[bears]);
    pass_until(&mut g, |g| {
        !g.items.is_empty() && matches!(g.pending, Pending::Priority(0))
    });
    let shift = hand(&mut g, 0, "Cloudshift");
    act(&mut g, Action::Cast(shift));
    run(&mut g, |g: &Game| {
        assert!(
            !matches!(g.decision, Some(Decision::LpPbAsk { .. })),
            "a new object"
        );
        pick(vec![obj(bears)])(g)
    });
    assert_ne!(g.objects[bears.0 as usize].zcc, zcc);
    assert!(!g.keywords(bears).has(Keywords::TRAMPLE));
    assert!(!g.keywords(bears).has(Keywords::DEATHTOUCH));
}

// ---- Teval's Judgment ----

#[test]
fn tevals_judgment_offers_each_mode_once_each_turn() {
    let mut g = game_with(2, 3);
    put(&mut g, 0, "Teval's Judgment");
    // Eerie Gravestone's milled creature card leaves the graveyard for the hand.
    let stone = put(&mut g, 0, "Eerie Gravestone");
    let bears = lib(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(stone, 0));
    let mut seen = None;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::ChooseMode)) {
            seen = Some(l.clone());
            return Action::Mode(1);
        }
        if l.contains(&Action::Pick(bears)) {
            return Action::Pick(bears);
        }
        l[0]
    });
    assert_eq!(zone(&g, bears), Zone::Hand);
    assert_eq!(
        seen,
        Some(vec![Action::Mode(0), Action::Mode(1), Action::Mode(2)])
    );
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    // A second leave this turn: the Treasure mode isn't offered again.
    let forest = graveyard(&mut g, 0, "Forest");
    let w = hand(&mut g, 0, "Wreck and Rebuild");
    act(&mut g, Action::CastModal(w, 1));
    let mut again = None;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.decision, Some(Decision::ChooseMode)) {
            again = Some(l.clone());
            return Action::Mode(2);
        }
        if l.contains(&Action::Pick(forest)) {
            return Action::Pick(forest);
        }
        l[0]
    });
    assert_eq!(again, Some(vec![Action::Mode(0), Action::Mode(2)]));
    assert_eq!(tokens(&g, 0, "Zombie Druid").len(), 1);
}

// ---- Star Athlete ----

#[test]
fn star_athlete_controller_keeps_it_and_takes_five_at_four_seats() {
    let mut g = game_with(4, 2);
    let a = put(&mut g, 0, "Star Athlete");
    let bears = put(&mut g, 2, "Grizzly Bears");
    attack(&mut g, &[a]);
    run(&mut g, |g: &Game| {
        if let Some(Decision::LpPbAsk { player, .. }) = &g.decision {
            assert_eq!(*player, 2, "its controller chooses");
            return Action::No;
        }
        pick(vec![obj(bears)])(g)
    });
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(life(&g), vec![40, 40, 35, 40]);
}

#[test]
fn star_athlete_controller_sacrifices_it_instead() {
    let mut g = game_with(4, 2);
    let a = put(&mut g, 0, "Star Athlete");
    let bears = put(&mut g, 2, "Grizzly Bears");
    attack(&mut g, &[a]);
    run(&mut g, |g: &Game| {
        if matches!(g.decision, Some(Decision::LpPbAsk { .. })) {
            return Action::Yes;
        }
        pick(vec![obj(bears)])(g)
    });
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40, 40, 40]);
}

// ---- Gollum ----

#[test]
fn gollum_chooses_odd_or_even_as_it_enters() {
    let mut g = game_with(2, 2);
    let gollum = hand(&mut g, 0, "Gollum, Riddle Master");
    act(&mut g, Action::Cast(gollum));
    pass_until(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
    act(&mut g, Action::Mode(1));
    assert_eq!(g.objects[gollum.0 as usize].chosen_mode, Some(1));
}

#[test]
fn gollum_triggers_on_an_opponents_spell_of_the_chosen_quality_at_four_seats() {
    let mut g = game_with(4, 2);
    let gollum = put(&mut g, 0, "Gollum, Riddle Master");
    g.objects[gollum.0 as usize].chosen_mode = Some(1); // even
    turn_of(&mut g, 4, 2);
    let bears = hand(&mut g, 2, "Grizzly Bears"); // mana value 2
    act(&mut g, Action::Cast(bears));
    let mut modes = None;
    run(&mut g, |g: &Game| {
        if matches!(g.decision, Some(Decision::ChooseMode)) {
            modes = Some(g.legal_actions());
            return Action::Mode(1);
        }
        first(g)
    });
    assert_eq!(
        modes,
        Some(vec![Action::Mode(0), Action::Mode(1), Action::Mode(2)])
    );
    assert_eq!(life(&g), vec![42, 38, 38, 38]);
    // The drain mode has been chosen: not offered again.
    let bears2 = hand(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::Cast(bears2));
    let mut modes = None;
    run(&mut g, |g: &Game| {
        if matches!(g.decision, Some(Decision::ChooseMode)) {
            modes = Some(g.legal_actions());
            return Action::Mode(0);
        }
        first(g)
    });
    assert_eq!(modes, Some(vec![Action::Mode(0), Action::Mode(2)]));
    assert_eq!(counters(&g, gollum), 1);
}

#[test]
fn gollum_ignores_spells_of_the_other_quality() {
    let mut g = game_with(2, 2);
    let gollum = put(&mut g, 0, "Gollum, Riddle Master");
    g.objects[gollum.0 as usize].chosen_mode = Some(0); // odd
    turn_of(&mut g, 4, 1);
    let bears = hand(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    run(&mut g, |g: &Game| {
        assert!(!matches!(g.decision, Some(Decision::ChooseMode)), "even spell");
        first(g)
    });
    assert_eq!(counters(&g, gollum), 0);
}

// ---- Through the Forest Gate ----

#[test]
fn through_the_forest_gate_puts_any_number_of_lands_tapped() {
    let mut g = game_with(2, 2);
    let bears = lib(&mut g, 0, "Grizzly Bears");
    let forest = lib(&mut g, 0, "Forest");
    let gate = hand(&mut g, 0, "Through the Forest Gate");
    act(&mut g, Action::Cast(gate));
    let mut picked = 0;
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(bears)), "lands only");
        if l.contains(&Action::Pick(forest)) {
            picked += 1;
            return Action::Pick(forest);
        }
        if picked < 3 && l.iter().any(|a| matches!(a, Action::Pick(_))) {
            picked += 1;
            return *l.iter().find(|a| matches!(a, Action::Pick(_))).unwrap();
        }
        Action::No
    });
    assert_eq!(zone(&g, forest), Zone::Battlefield);
    assert!(tapped(&g, forest));
    assert_eq!(picked, 3);
    assert_eq!(zone(&g, bears), Zone::Library);
    assert_eq!(life(&g)[0], 48);
}

// ---- batch 2 ----

/// The player a lane choice question is asked of.
fn asked(g: &Game) -> Option<usize> {
    match g.decision {
        Some(Decision::LpPbAsk { player, .. }) => Some(player),
        _ => None,
    }
}

fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn type_index(g: &Game, t: &str) -> u8 {
    g.w5cch.types.iter().position(|s| s == t).expect("type offered") as u8
}

fn lands_of(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.types_of(x).land).count()
}

#[test]
fn magus_of_the_balance_cuts_lands_hands_and_creatures_to_the_fewest() {
    let mut g = game_with(2, 0);
    for _ in 0..7 {
        put(&mut g, 0, "Plains");
    }
    for _ in 0..2 {
        put(&mut g, 1, "Plains");
    }
    let magus = put(&mut g, 0, "Magus of the Balance");
    let bears = put(&mut g, 0, "Grizzly Bears");
    empty_hand(&mut g, 1);
    assert!(hand_len(&g, 0) > 0);
    let mut keeps = 0;
    activate(&mut g, magus, 0, |g: &Game| {
        if asked(g).is_some() {
            assert_eq!(asked(g), Some(0), "only the player above the fewest keeps");
            keeps += 1;
        }
        first(g)
    });
    assert_eq!(keeps, 2, "two lands kept, nothing else to choose");
    assert_eq!(lands_of(&g, 0), 2);
    assert_eq!(lands_of(&g, 1), 2);
    assert_eq!(hand_len(&g, 0), 0);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, magus), Zone::Graveyard);
}

#[test]
fn infernal_offering_trades_with_the_chosen_opponent_at_four_seats() {
    let mut g = game_with(4, 2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 2, "Serra Angel");
    let other = put(&mut g, 1, "Serra Angel");
    let h = [hand_len(&g, 0), hand_len(&g, 1), hand_len(&g, 2)];
    let c = hand(&mut g, 0, "Infernal Offering");
    cast(&mut g, c, decide_with(Action::ChoosePlayer(2)));
    assert_eq!(hand_len(&g, 0), h[0] + 2);
    assert_eq!(hand_len(&g, 1), h[1]);
    assert_eq!(hand_len(&g, 2), h[2] + 2);
    assert_eq!(zone(&g, other), Zone::Battlefield);
    // Each returned their own creature card.
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(zone(&g, angel), Zone::Battlefield);
    assert_eq!(g.objects[angel.0 as usize].controller, 2);
}

#[test]
fn necrotic_hex_each_player_sacrifices_six_of_their_choice() {
    let mut g = game_with(2, 2);
    let mine = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Grizzly Bears")];
    let theirs: Vec<ObjId> = (0..7).map(|_| put(&mut g, 1, "Grizzly Bears")).collect();
    let c = hand(&mut g, 0, "Necrotic Hex");
    let mut asks = 0;
    cast(&mut g, c, |g: &Game| {
        if asked(g).is_some() {
            assert_eq!(asked(g), Some(1));
            asks += 1;
        }
        first(g)
    });
    assert_eq!(asks, 6);
    assert!(mine.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
    assert_eq!(
        theirs
            .iter()
            .filter(|&&x| zone(&g, x) == Zone::Battlefield)
            .count(),
        1
    );
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 6);
    assert!(z.iter().all(|&x| tapped(&g, x)));
}

#[test]
fn selective_obliteration_keeps_only_each_controllers_color() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Sol Ring");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let my_angel = put(&mut g, 0, "Serra Angel");
    let their_angel = put(&mut g, 1, "Serra Angel");
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Selective Obliteration");
    cast(&mut g, c, |g: &Game| match asked(g) {
        Some(0) => Action::Mode(4), // green
        Some(_) => Action::Mode(0), // white
        None => first(g),
    });
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(zone(&g, my_angel), Zone::Exile);
    assert_eq!(zone(&g, their_angel), Zone::Battlefield);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
}

#[test]
fn infernal_offering_only_players_who_sacrificed_draw() {
    let mut g = game_with(2, 2);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Sigarda, Host of Herons"); // your spells can't make them sacrifice
    let h = [hand_len(&g, 0), hand_len(&g, 1)];
    let c = hand(&mut g, 0, "Infernal Offering");
    cast(&mut g, c, decide_with(Action::ChoosePlayer(1)));
    assert_eq!(hand_len(&g, 0), h[0] + 2);
    assert_eq!(hand_len(&g, 1), h[1]);
}

#[test]
fn trade_secrets_offers_no_repeat_once_the_opponents_library_is_empty() {
    let mut g = game_with(2, 2);
    let lib1 = g.players[1].library.clone();
    for c in lib1.into_iter().skip(4) {
        g.move_card(c, Zone::Exile);
    }
    let c = hand(&mut g, 0, "Trade Secrets");
    let mut asks = 0;
    cast(&mut g, c, |g: &Game| match asked(g) {
        Some(1) => {
            asks += 1;
            if g.players[1].library.is_empty() {
                assert_eq!(g.legal_actions(), vec![Action::No]);
                return Action::No;
            }
            Action::Yes
        }
        Some(_) => Action::Amount(0),
        None => first(g),
    });
    assert_eq!(asks, 2);
    assert!(g.players[1].library.is_empty());
}

#[test]
fn trade_secrets_repeats_while_the_opponent_says_yes() {
    let mut g = game_with(2, 2);
    let h = [hand_len(&g, 0), hand_len(&g, 1)];
    let c = hand(&mut g, 0, "Trade Secrets");
    let mut rounds = 0;
    cast(&mut g, c, |g: &Game| match asked(g) {
        Some(0) => {
            assert_eq!(g.legal_actions(), (0..=4).map(Action::Amount).collect::<Vec<_>>());
            rounds += 1;
            Action::Amount(if rounds == 1 { 4 } else { 1 })
        }
        Some(_) => {
            if rounds == 1 {
                Action::Yes
            } else {
                Action::No
            }
        }
        None => first(g),
    });
    assert_eq!(rounds, 2);
    assert_eq!(hand_len(&g, 1), h[1] + 4);
    assert_eq!(hand_len(&g, 0), h[0] + 5);
}

#[test]
fn read_the_runes_discards_unless_a_permanent_is_sacrificed() {
    let mut g = game_with(2, 2);
    let ring = put(&mut g, 0, "Sol Ring");
    let h = hand_len(&g, 0);
    let c = hand(&mut g, 0, "Read the Runes");
    act(&mut g, Action::CastX(c, 2));
    let mut asks = 0;
    run(&mut g, |g: &Game| {
        if asked(g).is_some() {
            asks += 1;
            if asks == 1 {
                assert!(is_pick(g, ring), "a permanent to sacrifice");
                return Action::Pick(ring);
            }
            let card = g.players[0].hand[0];
            return Action::Pick(card);
        }
        first(g)
    });
    assert_eq!(asks, 2);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn dream_cache_puts_two_back_both_on_the_bottom() {
    let mut g = game_with(2, 2);
    let c = hand(&mut g, 0, "Dream Cache");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let angel = hand(&mut g, 0, "Serra Angel");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l == vec![Action::Yes, Action::No] {
            return Action::No; // the bottom
        }
        for x in [bears, angel] {
            if l.contains(&Action::Pick(x)) {
                return Action::Pick(x);
            }
        }
        l[0]
    });
    assert_eq!(hand_len(&g, 0), h - 1 + 3 - 2);
    let lib = &g.players[0].library;
    assert!(lib[..2].contains(&bears) && lib[..2].contains(&angel));
}

#[test]
fn mind_roots_steals_a_discarded_land_tapped() {
    let mut g = game_with(2, 2);
    empty_hand(&mut g, 1);
    let forest = hand(&mut g, 1, "Forest");
    let bears = hand(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Mind Roots");
    let mut target_p1 = true;
    cast(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if target_p1 && l.contains(&Action::Target(Target::Player(1))) {
            target_p1 = false;
            return Action::Target(Target::Player(1));
        }
        if asked(g) == Some(0) && l.contains(&Action::Pick(forest)) {
            assert!(!l.contains(&Action::Pick(bears)), "lands only");
            return Action::Pick(forest);
        }
        l[0]
    });
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, forest), Zone::Battlefield);
    assert_eq!(g.objects[forest.0 as usize].controller, 0);
    assert!(tapped(&g, forest));
}

#[test]
fn turtles_in_time_bounces_and_redraws_those_who_shuffle() {
    let mut g = game_with(2, 2);
    let bears = put(&mut g, 1, "Grizzly Bears");
    let old = graveyard(&mut g, 0, "Serra Angel");
    let h1 = hand_len(&g, 1);
    let c = hand(&mut g, 0, "Turtles in Time");
    cast(&mut g, c, |g: &Game| match asked(g) {
        Some(0) => Action::Yes,
        Some(_) => Action::No,
        None => first(g),
    });
    assert_eq!(zone(&g, bears), Zone::Hand);
    assert_eq!(hand_len(&g, 0), 7);
    assert_eq!(hand_len(&g, 1), h1 + 1);
    assert_eq!(zone(&g, old), Zone::Library);
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn raphaels_technique_each_player_may_discard_and_draw_seven() {
    let mut g = game_with(2, 2);
    let c = hand(&mut g, 0, "Raphael's Technique");
    let kept = hand(&mut g, 1, "Grizzly Bears");
    let h1 = hand_len(&g, 1);
    act(&mut g, Action::Cast(c));
    let gone: Vec<ObjId> = g.players[0].hand.clone();
    run(&mut g, |g: &Game| match asked(g) {
        Some(0) => Action::Yes,
        Some(_) => Action::No,
        None => first(g),
    });
    assert_eq!(hand_len(&g, 0), 7);
    assert!(gone.iter().all(|&x| zone(&g, x) == Zone::Graveyard));
    assert_eq!(hand_len(&g, 1), h1);
    assert_eq!(zone(&g, kept), Zone::Hand);
}

#[test]
fn wingnut_gains_the_chosen_keyword_when_another_creature_enters() {
    let mut g = game_with(2, 2);
    let wingnut = put(&mut g, 0, "Wingnut, Bat on the Belfry");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    let mut offered = None;
    run(&mut g, |g: &Game| {
        if asked(g).is_some() {
            offered = Some(g.legal_actions());
            return Action::Mode(2);
        }
        first(g)
    });
    assert_eq!(
        offered,
        Some(vec![Action::Mode(0), Action::Mode(1), Action::Mode(2)])
    );
    assert!(g.keywords(wingnut).has(Keywords::HASTE));
    assert!(!g.keywords(wingnut).has(Keywords::FLYING));
}

#[test]
fn harsh_mercy_destroys_creatures_of_no_chosen_type() {
    let mut g = game_with(2, 2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let their_bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Harsh Mercy");
    let mut order = Vec::new();
    cast(&mut g, c, |g: &Game| match asked(g) {
        Some(p) => {
            order.push(p);
            let none = (g.w5cch.types.len() - 1) as u8;
            Action::Mode(if p == 0 { type_index(g, "Bear") } else { none })
        }
        None => first(g),
    });
    assert_eq!(order, vec![0, 1]);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(zone(&g, their_bears), Zone::Battlefield);
    assert_eq!(zone(&g, angel), Zone::Graveyard);
}

#[test]
fn selfless_safewright_protects_other_permanents_of_the_chosen_type() {
    let mut g = game_with(2, 3);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let angel = put(&mut g, 0, "Serra Angel");
    let c = hand(&mut g, 0, "Selfless Safewright");
    cast(&mut g, c, |g: &Game| match asked(g) {
        Some(_) => Action::Mode(type_index(g, "Bear")),
        None => first(g),
    });
    assert!(g.keywords(bears).has(Keywords::HEXPROOF));
    assert!(g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(angel).has(Keywords::HEXPROOF));
}

#[test]
fn gravelgill_scoundrel_taps_another_to_become_unblockable() {
    let mut g = game_with(2, 2);
    let scoundrel = put(&mut g, 0, "Gravelgill Scoundrel");
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[scoundrel]);
    pass_until(&mut g, |g| asked(g).is_some());
    assert_eq!(picks(&g), vec![bears], "another untapped creature");
    act(&mut g, Action::Pick(bears));
    run(&mut g, first);
    assert!(tapped(&g, bears));
    assert!(g.keywords(scoundrel).has(Keywords::UNBLOCKABLE));
}

#[test]
fn shifting_ceratops_gains_the_chosen_keyword() {
    let mut g = game_with(2, 2);
    let c = put(&mut g, 0, "Shifting Ceratops");
    activate(&mut g, c, 0, decide_with(Action::Mode(1)));
    assert!(g.keywords(c).has(Keywords::TRAMPLE));
    assert!(!g.keywords(c).has(Keywords::REACH));
}

#[test]
fn winding_way_takes_the_chosen_type_and_mills_the_rest() {
    let mut g = game_with(2, 2);
    let island = lib(&mut g, 0, "Island");
    let angel = lib(&mut g, 0, "Serra Angel");
    let forest = lib(&mut g, 0, "Forest");
    let bears = lib(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Winding Way");
    cast(&mut g, c, decide_with(Action::Mode(0)));
    assert_eq!(zone(&g, bears), Zone::Hand);
    assert_eq!(zone(&g, angel), Zone::Hand);
    assert_eq!(zone(&g, forest), Zone::Graveyard);
    assert_eq!(zone(&g, island), Zone::Graveyard);
}

#[test]
fn vision_of_love_discards_to_draw_two() {
    let mut g = game_with(2, 2);
    let c = hand(&mut g, 0, "Vision of Love");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    cast(&mut g, c, decide_with(Action::Pick(bears)));
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h - 2 + 2);
}

#[test]
fn vision_of_love_declined_draws_nothing() {
    let mut g = game_with(2, 2);
    let c = hand(&mut g, 0, "Vision of Love");
    let h = hand_len(&g, 0);
    cast(&mut g, c, decide_with(Action::No));
    assert_eq!(hand_len(&g, 0), h - 1);
}

#[test]
fn rent_is_due_taps_two_to_draw() {
    let mut g = game_with(2, 2);
    let rent = put(&mut g, 0, "Rent Is Due");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| asked(g).is_some());
    let h = hand_len(&g, 0);
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        [a, b]
            .into_iter()
            .map(Action::Pick)
            .find(|x| l.contains(x))
            .unwrap_or(l[0])
    });
    assert!(tapped(&g, a) && tapped(&g, b));
    assert_eq!(hand_len(&g, 0), h + 1);
    assert_eq!(zone(&g, rent), Zone::Battlefield);
}

#[test]
fn rent_is_due_declined_is_sacrificed() {
    let mut g = game_with(2, 2);
    let rent = put(&mut g, 0, "Rent Is Due");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    advance(&mut g, |g| asked(g).is_some());
    let h = hand_len(&g, 0);
    run(&mut g, decide_with(Action::No));
    assert_eq!(zone(&g, rent), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h);
}

#[test]
fn borg_incursion_protects_artifact_creatures_from_the_chosen_color() {
    let mut g = game_with(2, 2);
    let c = hand(&mut g, 0, "Borg Incursion");
    cast(&mut g, c, decide_with(Action::Mode(3)));
    let borg = tokens(&g, 0, "Borg");
    assert_eq!(borg.len(), 2);
    for x in borg {
        assert!(g
            .protection_grants
            .iter()
            .any(|e| e.0 == x && e.2 == [false, false, false, true, false]));
    }
}

#[test]
fn eerie_gravestone_mills_four_and_may_take_a_creature() {
    let mut g = game_with(2, 2);
    let stone = put(&mut g, 0, "Eerie Gravestone");
    let bears = lib(&mut g, 0, "Grizzly Bears");
    lib(&mut g, 0, "Forest");
    activate(&mut g, stone, 0, |g: &Game| {
        if asked(g).is_some() {
            assert_eq!(picks(g), vec![bears]);
            return Action::Pick(bears);
        }
        first(g)
    });
    assert_eq!(zone(&g, bears), Zone::Hand);
    assert_eq!(zone(&g, stone), Zone::Graveyard);
}

#[test]
fn ambrosia_whiteheart_may_return_another_permanent() {
    let mut g = game_with(2, 2);
    let ring = put(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Ambrosia Whiteheart");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        if asked(g).is_some() {
            assert!(!is_pick(g, c), "another");
            return Action::Pick(ring);
        }
        first(g)
    });
    assert_eq!(zone(&g, ring), Zone::Hand);
    assert_eq!(zone(&g, c), Zone::Battlefield);
}

#[test]
fn transwarp_hub_takes_up_to_two_milled_artifacts() {
    let mut g = game_with(2, 2);
    let r1 = lib(&mut g, 0, "Sol Ring");
    let bears = lib(&mut g, 0, "Grizzly Bears");
    let r2 = lib(&mut g, 0, "Sol Ring");
    let c = hand(&mut g, 0, "Transwarp Hub");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Pick(bears)));
        [r1, r2]
            .into_iter()
            .map(Action::Pick)
            .find(|x| l.contains(x))
            .unwrap_or(l[0])
    });
    assert_eq!(zone(&g, r1), Zone::Hand);
    assert_eq!(zone(&g, r2), Zone::Hand);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

#[test]
fn speak_secrets_mills_four_and_takes_an_instant_or_sorcery() {
    let mut g = game_with(2, 2);
    let bolt = lib(&mut g, 0, "Lightning Bolt");
    let bears = lib(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Most Decrepit Old Bird // Speak Secrets");
    act(&mut g, Action::CastOmen(c));
    run(&mut g, |g: &Game| {
        if asked(g).is_some() {
            assert_eq!(picks(g), vec![bolt]);
        }
        first(g)
    });
    assert_eq!(zone(&g, bolt), Zone::Hand);
    assert_eq!(zone(&g, bears), Zone::Graveyard);
}

#[test]
fn bind_to_life_puts_a_milled_creature_onto_the_battlefield() {
    let mut g = game_with(2, 3);
    let bears = lib(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Vastlands Scavenger // Bind to Life");
    cast(&mut g, c, first);
    act(&mut g, Action::CastOmen(c));
    run(&mut g, first);
    assert_eq!(zone(&g, bears), Zone::Battlefield);
    assert_eq!(g.objects[bears.0 as usize].controller, 0);
}

#[test]
fn crosis_paid_makes_the_damaged_player_discard_the_chosen_color_at_four_seats() {
    let mut g = game_with(4, 2);
    let crosis = put(&mut g, 0, "Crosis, the Purger");
    empty_hand(&mut g, 2);
    let bears = hand(&mut g, 2, "Grizzly Bears");
    let angel = hand(&mut g, 2, "Serra Angel");
    let other = hand(&mut g, 1, "Grizzly Bears");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(crosis, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        asked(g).is_some() || g.legal_actions().contains(&Action::Yes)
    });
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if asked(g).is_some() {
            return Action::Mode(4); // green
        }
        if l.contains(&Action::Yes) {
            return Action::Yes;
        }
        l[0]
    });
    assert_eq!(zone(&g, bears), Zone::Graveyard);
    assert_eq!(zone(&g, angel), Zone::Hand);
    assert_eq!(zone(&g, other), Zone::Hand);
}

#[test]
fn witherbloom_command_mills_a_player_then_returns_a_land_and_drains() {
    let mut g = game_with(2, 2);
    let forest = graveyard(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Witherbloom Command");
    let l1 = life(&g)[1];
    let lib1 = g.players[1].library.len();
    // Modes 0 and 3: mill (target player 1) and drain (target opponent 1).
    act(&mut g, Action::CastModal(c, 2));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Player(1))) {
            return Action::Target(Target::Player(1));
        }
        l[0]
    });
    assert_eq!(g.players[1].library.len(), lib1 - 3);
    assert_eq!(zone(&g, forest), Zone::Hand);
    assert_eq!(life(&g)[1], l1 - 2);
}

// ---- support ----

#[test]
fn every_lane_w5_choice_card_is_supported() {
    for name in bolt_cards::scripts::W5_CHOICE_SCRIPTED {
        supported(name);
    }
    // Parked ([needs:choice] for every one): each still needs a new Decision kind, an observation
    // change, or a piece too big for this lane.
}

/// Only this lane's cards use core lane choice's pieces.
#[test]
fn only_lane_w5_choice_cards_use_the_choice_pieces() {
    let cmd = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W5_CHOICE_SCRIPTED;
    for d in cmd.defs.iter() {
        let faces: Vec<&CardDef> = std::iter::once(d).chain(d.back.as_deref()).collect();
        let uses = faces.iter().any(|f| {
            f.lp_pb.w5c_choice != Default::default() || {
                let s = format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell,
                    f.kicked_spell,
                    f.modes,
                    f.triggers,
                    f.activated,
                    f.statics,
                    f.loyalty_abilities,
                    f.omen
                );
                s.contains("LaneW5cChoice")
            }
        });
        if uses {
            assert!(
                mine.contains(&d.name.as_str()),
                "{} uses lane choice's pieces",
                d.name
            );
        }
    }
}
